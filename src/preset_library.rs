//! Named per-user presets, optimistic concurrency and bounded undo. UI-thread IO only.
use crate::presets::{self, Preset};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashSet, VecDeque},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

pub const FACTORY_NAME: &str = "GlitchTrace Default";
pub const MAX_PRESETS: usize = 64;
pub const MAX_NAME_UNITS: usize = 64;
const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedPreset {
    pub id: String,
    pub name: String,
    pub preset: Preset,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub schema: u16,
    pub presets: Vec<NamedPreset>,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            schema: 1,
            presets: Vec::new(),
        }
    }
}

/// Read-only, embedded in the binary. Never seeds or consumes personal slots.
pub fn commercial_motion() -> &'static [NamedPreset] {
    static PACK: std::sync::OnceLock<Library> = std::sync::OnceLock::new();
    &PACK
        .get_or_init(|| {
            let mut pack =
                Library::from_pack_json(include_bytes!("../assets/commercial-motion.json"))
                    .expect("bundled motion presets must validate");
            for item in &mut pack.presets {
                // Restore transient label modes through the same parser as clipboard import.
                item.preset = Preset::from_json(item.preset.to_json().unwrap().as_bytes()).unwrap();
            }
            pack
        })
        .presets
}

fn checked_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty()
        || name.encode_utf16().count() > MAX_NAME_UNITS
        || name.chars().any(char::is_control)
        || name.eq_ignore_ascii_case(FACTORY_NAME)
    {
        return Err(
            "Use a preset name of 1–64 characters. The built-in default name is reserved.".into(),
        );
    }
    Ok(name.into())
}
impl Library {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != 1 || self.presets.len() > MAX_PRESETS {
            return Err("Unsupported or oversized preset library".into());
        }
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for p in &self.presets {
            if p.id.is_empty()
                || p.id.len() > 64
                || !p
                    .id
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
                || !ids.insert(&p.id)
                || checked_name(&p.name)? != p.name
                || !names.insert(p.name.to_lowercase())
            {
                return Err("Preset names and identifiers must be valid and unique".into());
            }
            p.preset.validate()?;
        }
        Ok(())
    }
    fn unique_name(&self, name: &str, except: Option<&str>) -> Result<String, String> {
        let name = checked_name(name)?;
        if self
            .presets
            .iter()
            .any(|p| Some(p.id.as_str()) != except && p.name.to_lowercase() == name.to_lowercase())
        {
            return Err("That name already exists. Choose another name or use Update.".into());
        }
        Ok(name)
    }
    pub fn next_name(&self, base: &str) -> String {
        for n in 1..=MAX_PRESETS + 1 {
            let candidate = format!("{base} {n}");
            if self.unique_name(&candidate, None).is_ok() {
                return candidate;
            }
        }
        "New preset".into()
    }
    pub fn add(&mut self, name: &str, preset: Preset) -> Result<String, String> {
        if self.presets.len() >= MAX_PRESETS {
            return Err(
                "The library holds up to 64 presets. Remove an unused preset first.".into(),
            );
        }
        let name = self.unique_name(name, None)?;
        preset.validate()?;
        static SERIAL: AtomicU64 = AtomicU64::new(0);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let id = format!("p-{stamp:x}-{:x}", SERIAL.fetch_add(1, Ordering::Relaxed));
        self.presets.push(NamedPreset {
            id: id.clone(),
            name,
            preset,
        });
        self.sort();
        Ok(id)
    }
    pub fn get(&self, id: &str) -> Result<&NamedPreset, String> {
        self.presets
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| "Select a saved preset first".into())
    }
    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        self.get(id)?;
        let name = self.unique_name(name, Some(id))?;
        self.presets
            .iter_mut()
            .find(|p| p.id == id)
            .expect("checked preset")
            .name = name;
        self.sort();
        Ok(())
    }
    pub fn update(&mut self, id: &str, preset: Preset) -> Result<(), String> {
        preset.validate()?;
        self.get(id)?;
        self.presets
            .iter_mut()
            .find(|p| p.id == id)
            .expect("checked preset")
            .preset = preset;
        Ok(())
    }
    pub fn remove(&mut self, id: &str) -> Result<(), String> {
        self.get(id)?;
        self.presets.retain(|p| p.id != id);
        Ok(())
    }
    fn sort(&mut self) {
        self.presets.sort_by_cached_key(|p| p.name.to_lowercase());
    }
    fn unique_pack_name(&self, base: &str) -> String {
        for n in 2..=MAX_PRESETS * 2 + 4 {
            let suffix = format!(" ({n})");
            let mut prefix = base.trim().to_string();
            while !prefix.is_empty()
                && prefix.encode_utf16().count() + suffix.encode_utf16().count() > MAX_NAME_UNITS
            {
                prefix.pop();
            }
            let candidate = format!("{}{suffix}", prefix.trim_end());
            if self.unique_name(&candidate, None).is_ok() {
                return candidate;
            }
        }
        self.next_name("Pack")
    }
    pub fn pack_for_ids(&self, ids: Option<&[String]>) -> Result<Self, String> {
        let presets = match ids {
            None => self.presets.clone(),
            Some(wanted) => self
                .presets
                .iter()
                .filter(|p| wanted.iter().any(|id| id == &p.id))
                .cloned()
                .collect(),
        };
        if presets.is_empty() {
            return Err("No saved presets to export in this pack.".into());
        }
        let pack = Self { schema: 1, presets };
        pack.validate()?;
        Ok(pack)
    }
    pub fn to_pack_json(&self) -> Result<String, String> {
        self.validate()?;
        if self.presets.is_empty() {
            return Err("Save at least one custom preset before exporting a pack.".into());
        }
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }
    pub fn from_pack_json(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Preset pack exceeds the 1 MiB storage limit.".into());
        }
        let clean = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        let mut pack: Self =
            serde_json::from_slice(clean).map_err(|e| format!("Invalid preset pack: {e}"))?;
        pack.validate()?;
        if pack.presets.is_empty() {
            return Err("The selected preset pack contains no presets.".into());
        }
        pack.sort();
        Ok(pack)
    }
    pub fn merge_pack(&mut self, pack: &Self) -> Result<PackImportStats, String> {
        pack.validate()?;
        let mut next = self.clone();
        let mut stats = PackImportStats::default();
        for entry in &pack.presets {
            let lower = entry.name.to_lowercase();
            if let Some(existing) = next.presets.iter().find(|p| p.name.to_lowercase() == lower) {
                if crate::controls::same_values(&existing.preset, &entry.preset) {
                    stats.skipped_identical += 1;
                    continue;
                }
                if next.presets.len() >= MAX_PRESETS {
                    stats.truncated += 1;
                    continue;
                }
                let renamed = next.unique_pack_name(&entry.name);
                next.add(&renamed, entry.preset.clone())?;
                stats.added += 1;
                stats.renamed += 1;
            } else {
                if next.presets.len() >= MAX_PRESETS {
                    stats.truncated += 1;
                    continue;
                }
                next.add(&entry.name, entry.preset.clone())?;
                stats.added += 1;
            }
        }
        if stats.added == 0 && stats.truncated > 0 {
            return Err(
                "Preset library already holds 64 presets. Delete unused presets or choose Replace."
                    .into(),
            );
        }
        next.validate()?;
        *self = next;
        Ok(stats)
    }
    pub fn replace_pack(&mut self, mut pack: Self) -> Result<usize, String> {
        pack.validate()?;
        pack.sort();
        let count = pack.presets.len();
        *self = pack;
        Ok(count)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PackImportStats {
    pub added: usize,
    pub skipped_identical: usize,
    pub renamed: usize,
    pub truncated: usize,
}

impl PackImportStats {
    pub fn summary(self) -> String {
        let mut parts = vec![format!("+{} added", self.added)];
        if self.renamed > 0 {
            parts.push(format!("{} renamed", self.renamed));
        }
        if self.skipped_identical > 0 {
            parts.push(format!("{} unchanged", self.skipped_identical));
        }
        if self.truncated > 0 {
            parts.push(format!("{} skipped (64 cap)", self.truncated));
        }
        format!("Imported pack: {} (Undo restores).", parts.join(", "))
    }
}
fn read_bytes(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let f = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut bytes = Vec::new();
    f.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Preset library is too large",
        ));
    }
    Ok(Some(bytes))
}
pub fn path() -> Result<PathBuf, String> {
    Ok(presets::default_path()?.with_file_name("Presets.json"))
}

struct FileLock {
    _file: fs::File,
}
impl FileLock {
    fn acquire(path: &Path) -> io::Result<Self> {
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        #[cfg(unix)]
        {
            use std::os::fd::AsRawFd;
            unsafe extern "C" {
                fn flock(fd: i32, operation: i32) -> i32;
            }
            if unsafe { flock(file.as_raw_fd(), 6) } != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        #[cfg(windows)]
        {
            use std::{ffi::c_void, os::windows::io::AsRawHandle};
            #[repr(C)]
            struct Overlapped {
                internal: usize,
                high: usize,
                offset: u32,
                offset_high: u32,
                event: *mut c_void,
            }
            const _: [(); 32] = [(); std::mem::size_of::<Overlapped>()];
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn LockFileEx(
                    file: *mut c_void,
                    flags: u32,
                    reserved: u32,
                    low: u32,
                    high: u32,
                    overlapped: *mut Overlapped,
                ) -> i32;
            }
            let mut overlap = Overlapped {
                internal: 0,
                high: 0,
                offset: 0,
                offset_high: 0,
                event: std::ptr::null_mut(),
            };
            if unsafe { LockFileEx(file.as_raw_handle(), 3, 0, 1, 0, &mut overlap) } == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Self { _file: file }) // Closing the handle releases the OS lock, including after process failure.
    }
}
pub struct Store {
    pub library: Library,
    path: PathBuf,
    expected: Option<Vec<u8>>,
    pub notice: Option<String>,
}
impl Store {
    pub fn open(path: PathBuf, legacy: Option<&Path>) -> Result<Self, String> {
        let expected = read_bytes(&path).map_err(|e| e.to_string())?;
        let mut notice = None;
        let library = if let Some(bytes) = &expected {
            let clean = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
            let mut lib: Library = serde_json::from_slice(clean)
                .map_err(|e| format!("Could not read presets: {e}"))?;
            lib.validate()?;
            lib.sort();
            lib
        } else {
            let mut lib = Library::default();
            if let Some(legacy) = legacy {
                match presets::load(legacy) {
                    Ok(Some(p)) => {
                        lib.add("My Default (v4)", p)?;
                        notice = Some(
                            "Imported your v4 My Default. The original file is retained.".into(),
                        );
                    }
                    Ok(None) => {}
                    Err(_) => {
                        notice = Some(
                            "The old My Default could not be imported. Its file is retained."
                                .into(),
                        )
                    }
                }
            }
            lib
        };
        Ok(Self {
            library,
            path,
            expected,
            notice,
        })
    }
    pub fn commit(&mut self, next: Library) -> Result<bool, String> {
        next.validate()?;
        let bytes = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("The preset library exceeds its storage limit. Shorten long text or remove an unused preset.".into());
        }
        let parent = self.path.parent().ok_or("Missing preset folder")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let _lock = FileLock::acquire(&parent.join(".GlitchTrace-presets.lock")).map_err(|e| {
            format!(
                "Could not lock the preset list: {e}. Check folder access and other preset windows."
            )
        })?;
        let current = read_bytes(&self.path).map_err(|e| e.to_string())?;
        if current != self.expected {
            return Err(
                "Presets changed in another window. Close and reopen this manager to reload them."
                    .into(),
            );
        }
        let changed = current.as_deref() != Some(bytes.as_slice());
        if changed {
            presets::write_verified(&self.path, &bytes).map_err(|e| e.to_string())?;
        }
        self.expected = Some(bytes);
        self.library = next;
        self.notice = None;
        Ok(changed)
    }
}
pub struct Editor {
    pub store: Store,
    history: VecDeque<Library>,
}
impl Editor {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            history: VecDeque::new(),
        }
    }
    pub fn change<T>(
        &mut self,
        change: impl FnOnce(&mut Library) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut next = self.store.library.clone();
        let result = change(&mut next)?;
        let previous = self.store.library.clone();
        if self.store.commit(next)? {
            if self.history.len() == 16 {
                self.history.pop_front();
            }
            self.history.push_back(previous);
        }
        Ok(result)
    }
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }
    pub fn undo(&mut self) -> Result<(), String> {
        let previous = self
            .history
            .back()
            .ok_or("No preset change to undo")?
            .clone();
        self.store.commit(previous)?;
        self.history.pop_back();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_lock_excludes_other_writers_and_releases_on_close() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "GlitchTrace-lock-{}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let first = FileLock::acquire(&path).unwrap();
        assert!(FileLock::acquire(&path).is_err());
        drop(first);
        let next = FileLock::acquire(&path).unwrap();
        drop(next);
        fs::remove_file(path).unwrap();
    }
}
