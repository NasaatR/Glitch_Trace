//! Issued v4.7.5 disk and clipboard formats for the three invisible streams.
//! Store only bounded, relocatable bytes in AE handles, never a Rust String.
use crate::params::Params;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::hash::{Hash, Hasher};

pub(crate) const LIMIT: usize = 65_536;
pub(crate) const HEADER: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct FontData {
    pub family: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct LabelData {
    pub schema: u16,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct TemplateData {
    pub schema: u16,
    pub text: String,
}

impl Default for LabelData {
    fn default() -> Self {
        Self {
            schema: 1,
            text: crate::presets::factory().custom_text.clone(),
        }
    }
}
impl Default for TemplateData {
    fn default() -> Self {
        Self {
            schema: 1,
            text: crate::templates::DEFAULT.into(),
        }
    }
}

pub(crate) trait Value: Serialize + DeserializeOwned + Default + Ord {
    const PARAM: Params;
    fn valid(&self) -> bool;

    // Exactly after-effects 0.4.0 Parameters::param_id truncated to A_short.
    fn id() -> i16 {
        let mut h = hash32::Murmur3Hasher::default();
        format!("{:?}", Self::PARAM).hash(&mut h);
        h.finish() as i16
    }
    fn flat(&self) -> Option<Vec<u8>> {
        if !self.valid() {
            return None;
        }
        bincode::serde::encode_to_vec(self, bincode::config::legacy().with_limit::<LIMIT>()).ok()
    }
    fn unflatten(bytes: &[u8]) -> Option<Self> {
        if bytes.is_empty() || bytes.len() > LIMIT {
            return None;
        }
        let (v, used): (Self, _) = bincode::serde::decode_from_slice(
            bytes,
            bincode::config::legacy().with_limit::<LIMIT>(),
        )
        .ok()?;
        (used == bytes.len() && v.valid()).then_some(v)
    }
    fn scan(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > LIMIT {
            return None;
        }
        let text = bytes.strip_suffix(&[0]).unwrap_or(bytes);
        let v: Self = serde_json::from_slice(text).ok()?;
        v.valid().then_some(v)
    }
    fn print(&self) -> Option<Vec<u8>> {
        let mut data = serde_json::to_vec(self).ok()?;
        data.push(0);
        (data.len() <= LIMIT).then_some(data)
    }

    // Private in-memory envelope. Only flat() bytes go into an AEP.
    fn envelope(&self) -> Option<Vec<u8>> {
        let data = self.flat()?;
        let mut out = Vec::with_capacity(HEADER + data.len());
        out.extend_from_slice(b"GT");
        out.extend_from_slice(&Self::id().to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&data);
        Some(out)
    }
    fn payload_size(header: &[u8; HEADER]) -> Option<usize> {
        if header[..2] != *b"GT" || header[2..4] != Self::id().to_le_bytes() {
            return None;
        }
        let n = u32::from_le_bytes(header[4..].try_into().ok()?) as usize;
        (1..=LIMIT).contains(&n).then_some(n)
    }
}
impl Value for FontData {
    const PARAM: Params = Params::FontValue;
    fn valid(&self) -> bool {
        crate::typography::valid_family(&self.family)
    }
}
impl Value for LabelData {
    const PARAM: Params = Params::LabelValue;
    fn valid(&self) -> bool {
        self.schema == 1 && !self.text.contains('\0') && self.text.encode_utf16().count() <= 4096
    }
}
impl Value for TemplateData {
    const PARAM: Params = Params::TemplateValue;
    fn valid(&self) -> bool {
        self.schema == 1 && crate::templates::Template::parse(&self.text).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    #[test]
    fn issued_binary_layout_and_distinct_live_type_tags() {
        let label = LabelData {
            schema: 1,
            text: "AE".into(),
        };
        assert_eq!(label.flat().unwrap(), b"\x01\0\x02\0\0\0\0\0\0\0AE");
        let font = FontData {
            family: "AE".into(),
        };
        assert_eq!(font.flat().unwrap(), b"\x02\0\0\0\0\0\0\0AE");
        let legacy =
            bincode::serde::encode_to_vec(TemplateData::default(), bincode::config::legacy())
                .unwrap();
        assert_eq!(
            TemplateData::unflatten(&legacy),
            Some(TemplateData::default())
        );
        let mut ids = std::collections::BTreeSet::new();
        for id in [LabelData::id(), FontData::id(), TemplateData::id()] {
            assert!(ids.insert(id));
        }
        let encoded = label.envelope().unwrap();
        let header = encoded[..HEADER].try_into().unwrap();
        assert_eq!(
            LabelData::payload_size(header),
            Some(encoded.len() - HEADER)
        );
        assert_eq!(TemplateData::payload_size(header), None);
        assert_eq!(FontData::payload_size(header), None);
    }
    #[test]
    fn malformed_streams_fail_without_allocation_from_untrusted_lengths() {
        let flat = LabelData::default().flat().unwrap();
        for n in 0..flat.len() {
            assert!(LabelData::unflatten(&flat[..n]).is_none());
        }
        assert!(
            LabelData::unflatten(&[1, 0].into_iter().chain([255; 8]).collect::<Vec<_>>()).is_none()
        );
        assert!(LabelData::unflatten(&[flat, vec![1]].concat()).is_none());
        assert!(LabelData::scan(br#"{"schema":2,"text":"oops"}"#).is_none());
        assert!(LabelData::scan(br#"{"schema":1,"text":"a\u0000b"}"#).is_none());
        assert!(TemplateData::scan(br#"{"schema":1,"text":"{invalid}"}"#).is_none());
        assert!(
            FontData {
                family: "a".repeat(32)
            }
            .flat()
            .is_none()
        );
        assert!(
            LabelData {
                schema: 1,
                text: "😀".repeat(2049)
            }
            .flat()
            .is_none()
        );
        assert!(LabelData::scan(&vec![0; LIMIT + 1]).is_none());
    }
    proptest! {
        #[test]
        fn issued_text_and_binary_round_trip(text in "[^\\x00]{0,256}") {
            let v = LabelData { schema: 1, text };
            let data = v.print().unwrap();
            prop_assert_eq!(LabelData::scan(&data), Some(v.clone()));
            prop_assert_eq!(LabelData::scan(&data[..data.len()-1]), Some(v.clone()));
            let bytes = v.flat().unwrap();
            prop_assert_eq!(LabelData::unflatten(&bytes), Some(v));
        }
    }
}
