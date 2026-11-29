//! Windows x64 fallback installer; no shell, development stack or online service.
#![windows_subsystem = "windows"]
mod file_ops;
mod windows;
use std::{ffi::c_void, path::PathBuf};
include!(env!("GLITCHTRACE_INSTALL_PAYLOAD"));
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(window: *mut c_void, text: *const u16, title: *const u16, flags: u32) -> i32;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn IsUserAnAdmin() -> i32;
    fn ShellExecuteW(
        window: *mut c_void,
        verb: *const u16,
        file: *const u16,
        args: *const u16,
        dir: *const u16,
        show: i32,
    ) -> isize;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn message(text: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide(&format!(
                "GlitchTrace {} — Made by Nasaat",
                env!("GLITCHTRACE_DISPLAY_VERSION")
            ))
            .as_ptr(),
            flags,
        )
    }
}
fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let exe = std::env::current_exe()?;
    let remove = args.iter().any(|s| s == "--uninstall")
        || exe
            .file_name()
            .is_some_and(|n| n == "Uninstall-GlitchTrace.exe");
    let program_files =
        PathBuf::from(std::env::var_os("ProgramFiles").ok_or("Program Files folder unavailable")?);
    let root = program_files.join("Adobe/Common/Plug-ins/7.0/MediaCore/GlitchTrace");
    let elevated = args.iter().any(|s| s == "--elevated");
    if !elevated {
        let action = if remove {
            "Remove this installed version"
        } else {
            "Install/update GlitchTrace"
        };
        if message(
            &format!(
                "{action} {}?\n\nClose After Effects before continuing.\n\nFolder:\n{}\n\nCPU SmartFX, 8/16/32 bpc and custom labels.\nHost validation: not yet verified inside After Effects.\nExisting files are backed up; AE projects/settings are not modified.",
                env!("GLITCHTRACE_DISPLAY_VERSION"),
                root.display()
            ),
            0x21,
        ) != 1
        {
            return Ok(());
        }
    }
    if unsafe { IsUserAnAdmin() } == 0 {
        let parameters = if remove {
            "--elevated --uninstall"
        } else {
            "--elevated"
        };
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                wide("runas").as_ptr(),
                wide(&exe.to_string_lossy()).as_ptr(),
                wide(parameters).as_ptr(),
                std::ptr::null(),
                1,
            )
        };
        if result <= 32 {
            return Err(format!("Administrator permission was not granted (code {result}). No installation performed.").into());
        }
        return Ok(());
    }
    let _lock = windows::setup_lock()?;
    loop {
        let hosts = windows::running_hosts()?;
        if hosts.is_empty() {
            break;
        }
        if message(
            &format!(
                "Save your work and close these Adobe applications before updating:\n\n{}\n\nThen click Retry. No applications will be closed automatically.",
                hosts.join("\n")
            ),
            0x35,
        ) != 4
        {
            return Ok(());
        }
    }
    if remove {
        let kept = file_ops::uninstall(&root, FILES)?;
        message(
            &format!(
                "GlitchTrace files removed.\n{kept} modified/different-version files were kept in:\n{}\n\nRecovery files remain in:\n%ProgramData%\\Nasaat\\GlitchTrace\\Recovery",
                root.display()
            ),
            0x40,
        );
    } else {
        let recovery =
            PathBuf::from(std::env::var_os("ProgramData").ok_or("ProgramData folder unavailable")?)
                .join("Nasaat/GlitchTrace/Recovery");
        let mut search_roots = vec![
            root.parent()
                .ok_or("Missing MediaCore folder")?
                .to_path_buf(),
        ];
        let adobe = program_files.join("Adobe");
        if adobe.is_dir() {
            for entry in std::fs::read_dir(adobe)? {
                let entry = entry?;
                if entry.file_type()?.is_dir()
                    && entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with("Adobe After Effects")
                {
                    for suffix in ["Support Files/Plug-ins", "SupportFiles/Plug-ins"] {
                        let path = entry.path().join(suffix);
                        if path.is_dir() {
                            search_roots.push(path);
                        }
                    }
                }
            }
        }
        let report = file_ops::install(&root, &recovery, &search_roots, FILES)?;
        // Optional local removal entry; never alter the existing Inno AppId/registry.
        let removal = root.join("Uninstall-GlitchTrace.exe");
        if exe != removal {
            if let Err(error) = std::fs::copy(&exe, &removal) {
                message(
                    &format!(
                        "Plugin installed, but the local removal helper could not be copied: {error}.\nKeep this setup and run it with --uninstall to remove this version."
                    ),
                    0x30,
                );
            }
        }
        let recovery_note = report
            .recovery
            .map(|p| format!("Recovery files: {}", p.display()))
            .unwrap_or_else(|| "No earlier files needed backup.".into());
        message(
            &format!(
                "GlitchTrace updated.\n\nFiles updated: {}\nOld plugin copies retired: {}\n{}\n\nOpen After Effects → Effects → Nasaat → GlitchTrace.\nText: Edit Text / Placement / Type and Style.\nMotion: trails / velocity. Label Content: direct readouts / templates.\nCoordinate Export: CSV / JSON / AE Nulls. Renderer: CPU.\nSettings and Diagnostics → Manage Presets / Restore GlitchTrace Default.\n\nRemoval: Uninstall-GlitchTrace.exe in the plugin folder.\nMade by Nasaat",
                report.updated_files, report.retired_copies, recovery_note
            ),
            0x40,
        );
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        message(
            &format!(
                "Could not complete setup:\n{error}\n\nClose After Effects and check folder access before retrying."
            ),
            0x10,
        );
    }
}
