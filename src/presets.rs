//! Portable settings snapshots and explicit user-default IO, never called by rendering.
use crate::core::Settings;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
const MAX_BYTES: u64 = 128 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelContent {
    Coordinates,
    CustomText,
    CenterCoordinates,
    Dimensions,
    RegionIndex,
    BoxArea,
    NormalizedCoordinates,
    IndexSize,
    Speed,
    Velocity,
    Template,
    FrameTime,
}
impl LabelContent {
    pub const ALL: [Self; 12] = [
        Self::Coordinates,
        Self::CustomText,
        Self::CenterCoordinates,
        Self::Dimensions,
        Self::RegionIndex,
        Self::BoxArea,
        Self::NormalizedCoordinates,
        Self::IndexSize,
        Self::Speed,
        Self::Velocity,
        Self::Template,
        Self::FrameTime,
    ];
    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|v| *v == self)
            .expect("all content modes listed")
    }
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub schema: u16,
    pub effect: String,
    pub version: String,
    pub settings: Settings,
    pub label_content: LabelContent,
    pub custom_text: String,
    #[serde(
        default = "crate::templates::default_source",
        skip_serializing_if = "crate::templates::is_default_source"
    )]
    pub text_template: String,
}
pub fn factory() -> &'static Preset {
    static FACTORY: std::sync::OnceLock<Preset> = std::sync::OnceLock::new();
    FACTORY.get_or_init(|| {
        let mut preset = Preset::from_json(include_bytes!("../assets/factory-default.json"))
            .expect("bundled factory settings must validate");
        preset.version = env!("CARGO_PKG_VERSION").into();
        preset
    })
}
impl Default for Preset {
    fn default() -> Self {
        factory().clone()
    }
}
impl Preset {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != 1
            || self.effect != "Nasaat GlitchTrace"
            || self.version.is_empty()
            || self.version.len() > 64
        {
            return Err("Unsupported GlitchTrace settings format".into());
        }
        self.settings.validate().map_err(|e| e.to_string())?;
        crate::templates::Template::parse(&self.text_template)?;
        let s = &self.settings;
        if [
            s.key,
            s.border,
            s.fill,
            s.text_color,
            s.marker_color,
            s.line_color,
            s.text_background_color,
        ]
        .iter()
        .flatten()
        .any(|v| !(0. ..=1.).contains(v))
            || [
                s.key,
                s.border,
                s.fill,
                s.text_color,
                s.marker_color,
                s.line_color,
                s.text_background_color,
            ]
            .iter()
            .any(|c| c[3] != 1.)
            || s.border_width > 100.
            || s.marker_width > 100.
            || s.line_width > 100.
            || !(-1000. ..=1000.).contains(&s.text_offset)
            || self.custom_text.contains('\0')
            || self.custom_text.encode_utf16().count() > 4096
        {
            return Err("Settings exceed the supported control or text limits".into());
        }
        Ok(())
    }
    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Settings file is too large".into());
        }
        let clean = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        let mut result: Self =
            serde_json::from_slice(clean).map_err(|e| format!("Invalid settings: {e}"))?;
        result.validate()?;
        result.settings.label_mode = result.label_content.index();
        result.settings.custom_text = result.custom_text.clone();
        result.settings.template = if result.label_content == LabelContent::Template {
            Some(std::sync::Arc::new(crate::templates::Template::parse(
                &result.text_template,
            )?))
        } else {
            None
        };
        Ok(result)
    }
}
pub fn default_path() -> Result<PathBuf, String> {
    Ok(PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or("Windows user data folder is unavailable")?,
    )
    .join("Nasaat/GlitchTrace/MyDefault.json"))
}
pub fn load(path: &Path) -> io::Result<Option<Preset>> {
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    Preset::from_json(&bytes)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
pub fn save(path: &Path, preset: &Preset) -> io::Result<()> {
    let bytes = preset
        .to_json()
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    write_verified(path, bytes.as_bytes())
}
pub(crate) fn write_verified(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing settings directory"))?;
    fs::create_dir_all(parent)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let pending = parent.join(format!(
        ".MyDefault-{}-{stamp}-{}.pending",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut created = false;
    let result = (|| {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)?;
        created = true;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        if fs::read(&pending)? != bytes {
            return Err(io::Error::other("Settings verification failed"));
        }
        fs::rename(&pending, path)
    })();
    if result.is_err() && created {
        let _ = fs::remove_file(pending);
    }
    result
}
pub fn clear(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
