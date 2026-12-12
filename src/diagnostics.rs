//! Sanitized diagnostics formatting, install/store health checks, and atomic fallback report saving.
use crate::{
    core::Settings,
    preset_library::{self, Store},
    presets::{self, LabelContent},
};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledAex {
    pub path: String,
    pub bytes: u64,
}

/// PF_OutData has a fixed-size C string. Clear stale bytes and truncate
/// only on UTF-8 boundaries, including after a prior longer message.
#[cfg(any(windows, test))]
pub(crate) fn write_host_message(out: &mut [std::ffi::c_char], text: &str) {
    out.fill(0);
    let mut end = text.len().min(out.len().saturating_sub(1));
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    for (dst, b) in out.iter_mut().zip(text[..end].bytes()) {
        *dst = if b == 0 { b' ' } else { b } as _;
    }
}

/// Redacts Windows user-profile path prefixes (`C:\Users\<name>\...`) so reports never leak usernames.
pub fn redact_user_paths(raw: &str) -> String {
    let mut out = raw.to_owned();
    for (var, placeholder) in [
        ("LOCALAPPDATA", "%LOCALAPPDATA%"),
        ("APPDATA", "%APPDATA%"),
        ("USERPROFILE", "%USERPROFILE%"),
    ] {
        if let Some(val) = std::env::var_os(var).and_then(|v| v.into_string().ok())
            && !val.is_empty()
        {
            out = replace_case_insensitive(&out, &val, placeholder);
            let fwd = val.replace('\\', "/");
            if fwd != val {
                out = replace_case_insensitive(&out, &fwd, placeholder);
            }
        }
    }
    redact_users_segment(&out)
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_owned();
    }
    let lower_h = haystack.to_ascii_lowercase();
    let lower_n = needle.to_ascii_lowercase();
    if lower_h.len() != haystack.len() {
        // Fallback if case folding shifted byte length in non-ASCII regions.
        return haystack.replace(needle, replacement);
    }
    let mut out = String::with_capacity(haystack.len());
    let mut pos = 0;
    while let Some(rel) = lower_h[pos..].find(&lower_n) {
        let start = pos + rel;
        out.push_str(&haystack[pos..start]);
        out.push_str(replacement);
        pos = start + needle.len();
    }
    out.push_str(&haystack[pos..]);
    out
}

fn redact_users_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while !rest.is_empty() {
        let lower = rest.to_ascii_lowercase();
        let next = [lower.find(":\\users\\"), lower.find(":/users/")]
            .into_iter()
            .flatten()
            .min();
        if let Some(idx) = next {
            let after = idx + ":/users/".len();
            if idx > 0
                && rest.as_bytes()[idx - 1].is_ascii_alphabetic()
                && rest.is_char_boundary(idx - 1)
            {
                out.push_str(&rest[..idx - 1]);
                out.push_str("%USERPROFILE%");
                let after_users = &rest[after..];
                let sep = after_users.find(['\\', '/']);
                rest = match sep {
                    Some(end) => &after_users[end..],
                    None => "",
                };
                continue;
            }
            out.push_str(&rest[..after]);
            rest = &rest[after..];
            continue;
        }
        out.push_str(rest);
        break;
    }
    out
}

/// Checks `MyDefault.json` and `Presets.json` readability and schema-1 validity without leaking user strings.
pub fn store_health_summary_in(my_default: Option<&Path>, presets_lib: Option<&Path>) -> String {
    let default_status = match my_default {
        None => "MyDefault.json: path unavailable".into(),
        Some(path) => match fs::metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "MyDefault.json: absent".into(),
            Err(e) => format!(
                "MyDefault.json: error ({})",
                redact_user_paths(&e.to_string())
            ),
            Ok(meta) => match presets::load(path) {
                Ok(Some(_)) => format!("MyDefault.json: ok ({} bytes)", meta.len()),
                Ok(None) => "MyDefault.json: absent".into(),
                Err(e) => format!(
                    "MyDefault.json: invalid ({})",
                    redact_user_paths(&e.to_string())
                ),
            },
        },
    };
    let lib_status = match presets_lib {
        None => "Presets.json: path unavailable".into(),
        Some(path) => match fs::metadata(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "Presets.json: absent".into(),
            Err(e) => format!(
                "Presets.json: error ({})",
                redact_user_paths(&e.to_string())
            ),
            Ok(meta) => match Store::open(path.to_path_buf(), None) {
                Ok(store) => format!(
                    "Presets.json: ok ({} presets, {} bytes)",
                    store.library.presets.len(),
                    meta.len()
                ),
                Err(e) => format!("Presets.json: invalid ({})", redact_user_paths(&e)),
            },
        },
    };
    format!("{default_status}; {lib_status}")
}

pub fn store_health_summary() -> String {
    let def = presets::default_path().ok();
    let lib = preset_library::path().ok();
    store_health_summary_in(def.as_deref(), lib.as_deref())
}

fn collect_aex_recursive(dir: &Path, depth: usize, out: &mut Vec<InstalledAex>) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_dir() {
            collect_aex_recursive(&path, depth + 1, out);
        } else if ft.is_file() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if name.contains("glitchtrace") && name.ends_with(".aex") {
                let bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
                out.push(InstalledAex {
                    path: redact_user_paths(&path.display().to_string()),
                    bytes,
                });
            }
        }
    }
}

pub fn scan_installed_aex_in(roots: &[PathBuf]) -> Vec<InstalledAex> {
    let mut found = Vec::new();
    for root in roots {
        if root.is_dir() {
            collect_aex_recursive(root, 0, &mut found);
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found.dedup_by(|a, b| a.path.eq_ignore_ascii_case(&b.path));
    found
}

pub fn default_adobe_plugin_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(pf) = std::env::var_os("ProgramFiles").or_else(|| std::env::var_os("ProgramW6432"))
    {
        let pf = PathBuf::from(pf);
        let mediacore = pf.join("Adobe/Common/Plug-ins/7.0/MediaCore");
        if mediacore.is_dir() {
            roots.push(mediacore);
        }
        let adobe = pf.join("Adobe");
        if let Ok(entries) = fs::read_dir(adobe) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("adobe after effects") {
                    let plugins = entry.path().join("Support Files/Plug-ins");
                    if plugins.is_dir() {
                        roots.push(plugins);
                    }
                }
            }
        }
    }
    roots
}

pub fn format_installed_aex_summary(found: &[InstalledAex]) -> String {
    match found.len() {
        0 => "none detected in standard Adobe MediaCore/AE folders".into(),
        1 => format!("1 active ({}, {} bytes)", found[0].path, found[0].bytes),
        n => {
            let list = found
                .iter()
                .map(|a| format!("{} ({} bytes)", a.path, a.bytes))
                .collect::<Vec<_>>()
                .join(" | ");
            format!("WARNING {n} active .aex copies (duplicate plugin risk): {list}")
        }
    }
}

/// Formats a compact, secret-free numeric/enum summary of the active instance settings.
pub fn summarize_instance_settings(s: &Settings, label_content: LabelContent) -> String {
    let q = ["Extreme", "High", "Standard", "Medium", "Low", "Draft"]
        .get(s.quality)
        .copied()
        .unwrap_or("?");
    format!(
        "label_mode={:?}, system_font={}, quality={q}, threshold={:.1}, blur={:.1}, min_area={:.0}, show_mask={}, alpha_only={}, stabilize={}({}f), trails={}({}f), bake_range={}, bake_step={}f",
        label_content,
        s.typography.system_font,
        s.threshold,
        s.blur,
        s.min_region_area,
        s.show_mask,
        s.alpha_layer,
        s.stabilization.enabled,
        s.stabilization.frames,
        s.motion.trails,
        s.motion.frames,
        if s.export.bake_range == 0 {
            "WorkArea"
        } else {
            "LayerInOut"
        },
        s.export.bake_step,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn format_effect_report(
    display_version: &str,
    build_sha: &str,
    host_id: &str,
    api_version: &str,
    scripting_status: &str,
    null_action: &str,
    instance_profile: &str,
    last_render: &str,
    last_error: &str,
) -> String {
    let store = store_health_summary();
    let aex = format_installed_aex_summary(&scan_installed_aex_in(&default_adobe_plugin_roots()));
    let clean_error = if last_error.is_empty() {
        "none".to_owned()
    } else {
        redact_user_paths(last_error)
    };
    let clean_action = redact_user_paths(null_action);
    let last_render = redact_user_paths(last_render);
    let build_sha = redact_user_paths(build_sha);
    format!(
        "GlitchTrace {display_version}\r\n\
Build: {build_sha}\r\n\
OS: {} / {}\r\n\
Host ID: {host_id}\r\n\
AE effect API: {api_version}\r\n\
AE scripting: {scripting_status}\r\n\
Renderer capabilities: CPU / SmartFX / 8-16-32 bpc / GPU backend not implemented / MFR not advertised\r\n\
Active instance profile (no paths/custom text): {instance_profile}\r\n\
Settings store: {store}\r\n\
Installed AEX scan: {aex}\r\n\
Latest successful process-wide render (may belong to another instance):\r\n\
{last_render}\
Last recorded error: {clean_error}\r\n\
Last Create AE Nulls action: {clean_action}\r\n\r\n\
Reproduction: [describe the steps]\r\n\
Expected / actual: [describe]\r\n\
AE version/build: [Help > About After Effects]\r\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
    )
}

pub fn diagnostics_dir() -> Result<PathBuf, String> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable")?)
            .join("GlitchTrace")
            .join("Diagnostics"),
    )
}

pub fn save_report_in(dir: &Path, prefix: &str, report: &str) -> Result<PathBuf, String> {
    if prefix.len() > 48
        || !prefix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err("Invalid diagnostic report prefix".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id();
    for _ in 0..64 {
        let seq = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = if prefix.is_empty() {
            format!("GlitchTrace-{stamp}-{pid}-{seq}.txt")
        } else {
            format!("GlitchTrace-{prefix}-{stamp}-{pid}-{seq}.txt")
        };
        let path = dir.join(name);
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                if let Err(e) = f.write_all(report.as_bytes()).and_then(|_| f.sync_all()) {
                    drop(f);
                    let _ = fs::remove_file(&path);
                    return Err(e.to_string());
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Could not allocate a unique diagnostic file name".into())
}

pub fn save_fallback_report(prefix: &str, report: &str) -> Result<PathBuf, String> {
    let dir = diagnostics_dir()?;
    save_report_in(&dir, prefix, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::Preset;

    fn temp_dir(tag: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        for _ in 0..64 {
            let p = std::env::temp_dir().join(format!(
                "GlitchTrace-diag-{tag}-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            if fs::create_dir(&p).is_ok() {
                return p;
            }
        }
        panic!("exhausted temp dir attempts");
    }

    #[test]
    fn fixed_host_messages_are_nul_terminated_and_utf8_safe() {
        let mut buf = [1; 256];
        for text in [
            "x".repeat(252) + "🔥",
            "Щ".repeat(200),
            "a\0b".into(),
            String::new(),
        ] {
            write_host_message(&mut buf, &text);
            let stop = buf.iter().position(|&b| b == 0).unwrap();
            let bytes: Vec<_> = buf[..stop].iter().map(|&b| b as u8).collect();
            let shown = std::str::from_utf8(&bytes).unwrap();
            assert!(text.replace('\0', " ").starts_with(shown));
            assert!(stop >= text.len().min(255).saturating_sub(3));
            assert!(buf[stop..].iter().all(|&b| b == 0));
        }
    }

    #[test]
    fn diagnostic_prefix_cannot_escape_directory() {
        let dir = temp_dir("prefix");
        assert!(save_report_in(&dir, "../bad", "x").is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn redacts_windows_usernames_and_checks_store_and_duplicate_aex() {
        let input = r"Saved to C:\Users\NasaatArtist\AppData\Local\Nasaat\GlitchTrace\Presets.json and c:/users/Alice/Desktop/shot.aep";
        let clean = redact_user_paths(input);
        assert!(!clean.contains("NasaatArtist"));
        assert!(!clean.contains("Alice"));
        assert!(clean.contains("%USERPROFILE%"));

        // Non-ASCII byte boundary immediately before :\users\ and mixed slashes never panic.
        let tricky = "é:\\users\\ignored and d:/users/Bob/file.txt and e:\\users\\Eve\\a.txt";
        let tricky_clean = redact_user_paths(tricky);
        assert!(!tricky_clean.contains("Bob"));
        assert!(!tricky_clean.contains("Eve"));

        let dir = temp_dir("store");
        let def = dir.join("MyDefault.json");
        let lib = dir.join("Presets.json");
        let absent = store_health_summary_in(Some(&def), Some(&lib));
        assert!(absent.contains("MyDefault.json: absent"));
        assert!(absent.contains("Presets.json: absent"));

        presets::save(&def, &Preset::default()).unwrap();
        fs::write(&lib, b"{broken").unwrap();
        let mixed = store_health_summary_in(Some(&def), Some(&lib));
        assert!(mixed.contains("MyDefault.json: ok ("));
        assert!(mixed.contains("Presets.json: invalid"));

        let root_a = dir.join("MediaCore/GlitchTrace");
        let root_b = dir.join("AE2026/Plug-ins");
        fs::create_dir_all(&root_a).unwrap();
        fs::create_dir_all(&root_b).unwrap();
        fs::write(root_a.join("GlitchTrace.aex"), b"aex1").unwrap();
        fs::write(root_a.join("GlitchTrace.aex.disabled-1.bak"), b"bak").unwrap();
        fs::write(root_b.join("GlitchTrace-legacy.aex"), b"aex2").unwrap();
        let found = scan_installed_aex_in(&[dir.join("MediaCore"), dir.join("AE2026")]);
        assert_eq!(found.len(), 2);
        let summary = format_installed_aex_summary(&found);
        assert!(summary.contains("WARNING 2 active .aex copies"));

        let p1 = save_report_in(&dir, "effect", "hello").unwrap();
        let p2 = save_report_in(&dir, "effect", "world").unwrap();
        assert_ne!(p1, p2);
        assert_eq!(fs::read_to_string(&p1).unwrap(), "hello");
        assert_eq!(fs::read_to_string(&p2).unwrap(), "world");

        let profile =
            summarize_instance_settings(&Preset::default().settings, LabelContent::CustomText);
        assert!(profile.contains("label_mode=CustomText"));
        assert!(!profile.contains("Привет"));

        let report = format_effect_report(
            "v4.7.3",
            "abc123",
            "FXEM",
            "13.28",
            "available",
            r"Saved to C:\Users\NasaatArtist\Desktop\out.jsx",
            &profile,
            "Frame: 1920x1080, 8 bpc\r\n",
            r"C:\Users\SecretUser\file.aep missing",
        );
        assert!(report.contains("AE scripting: available"));
        assert!(report.contains("Active instance profile"));
        assert!(!report.contains("NasaatArtist"));
        assert!(!report.contains("SecretUser"));

        fs::remove_dir_all(dir).unwrap();
    }
}
