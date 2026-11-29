//! Windows PiPL encoding for cross-compilation. Mirrors the pinned pipl 0.1.1
//! property layout; rejects new unsupported properties rather than losing them.
use pipl::{Property, pf_version};

pub fn encode(properties: &[Property]) -> Vec<u8> {
    fn string(value: &str, pascal: bool) -> Vec<u8> {
        assert!(value.len() < 256);
        let mut b = Vec::new();
        if pascal {
            b.push(value.len() as u8);
        }
        b.extend(value.as_bytes());
        if !pascal {
            b.push(0);
        }
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
        b
    }
    let mut out = vec![1, 0];
    out.extend(0u32.to_le_bytes());
    out.extend((properties.len() as u32).to_le_bytes());
    for prop in properties {
        let (key, data): (&[u8; 4], Vec<u8>) = match prop {
            Property::Kind(pipl::PIPLType::AEEffect) => (b"kind", b"TKFe".to_vec()),
            Property::Name(s) => (b"name", string(s, true)),
            Property::Category(s) => (b"catg", string(s, true)),
            Property::CodeWin64X86(s) => (b"8664", string(s, false)),
            Property::AE_PiPL_Version { major, minor } => {
                (b"ePVR", [major.to_le_bytes(), minor.to_le_bytes()].concat())
            }
            Property::AE_Effect_Spec_Version { major, minor } => {
                (b"eSVR", [major.to_le_bytes(), minor.to_le_bytes()].concat())
            }
            Property::AE_Effect_Version {
                version,
                subversion,
                bugversion,
                stage,
                build,
            } => (
                b"eVER",
                pf_version(*version, *subversion, *bugversion, *stage, *build)
                    .to_le_bytes()
                    .to_vec(),
            ),
            Property::AE_Effect_Info_Flags(v) => (b"eINF", v.to_le_bytes().to_vec()),
            Property::AE_Effect_Global_OutFlags(v) => (b"eGLO", v.bits().to_le_bytes().to_vec()),
            Property::AE_Effect_Global_OutFlags_2(v) => (b"eGL2", v.bits().to_le_bytes().to_vec()),
            Property::AE_Effect_Match_Name(s) => (b"eMNA", string(s, true)),
            Property::AE_Reserved_Info(v) => (b"aeFL", v.to_le_bytes().to_vec()),
            Property::AE_Effect_Support_URL(s) => (b"eURL", string(s, true)),
            other => panic!("Unsupported Windows PiPL property: {other:?}"),
        };
        out.extend(b"MIB8");
        out.extend(key.iter().rev());
        out.extend(0u32.to_le_bytes());
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
    }
    out
}
