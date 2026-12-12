//! Explicit, local-only support report. Never loads the AEX or starts AE.
use glitchtrace::diagnostics as diag;
use std::process::ExitCode;

#[cfg(windows)]
fn display_info() -> String {
    use windows_sys::Win32::{
        Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW},
        UI::HiDpi::GetDpiForSystem,
    };
    let mut adapters = std::collections::BTreeSet::new();
    for index in 0..64 {
        let mut d = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        // SAFETY: null selects adapter enumeration, d is a correctly sized
        // local output buffer. Do not collect device IDs or registry keys.
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), index, &mut d, 0) } == 0 {
            break;
        }
        let end = d
            .DeviceString
            .iter()
            .position(|&n| n == 0)
            .unwrap_or(d.DeviceString.len());
        if end > 0 {
            adapters.insert(String::from_utf16_lossy(&d.DeviceString[..end]));
        }
    }
    let devices = if adapters.is_empty() {
        "unavailable".into()
    } else {
        adapters.into_iter().collect::<Vec<_>>().join(", ")
    };
    // SAFETY: GetDpiForSystem takes no pointers.
    format!("System DPI: {}\r\nDisplay adapters: {devices}", unsafe {
        GetDpiForSystem()
    })
}

#[cfg(not(windows))]
fn display_info() -> String {
    "Display adapters and DPI: Windows only".into()
}

fn report() -> String {
    let roots = diag::default_adobe_plugin_roots();
    let installed = diag::format_installed_aex_summary(&diag::scan_installed_aex_in(&roots));
    let folders = roots
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(" | ");
    let folders = if folders.is_empty() {
        "none detected".into()
    } else {
        folders
    };
    let cores =
        std::thread::available_parallelism().map_or_else(|_| "unknown".into(), |n| n.to_string());
    let stores = diag::store_health_summary();
    diag::redact_user_paths(&format!(
        "GlitchTrace {} standalone diagnostics\r\nBuild: {}\r\nOS: {} / {}\r\nAvailable logical CPUs: {cores}\r\n{}\r\nStandard plugin folders: {folders}\r\nInstalled AEX scan: {installed}\r\nSettings store: {stores}\r\nCPU SmartFX, 8/16/32 bpc. GPU and MFR flags off.\r\nNo AE process queried. Include the effect diagnostic report for the last render.\r\n",
        env!("GLITCHTRACE_DISPLAY_VERSION"),
        env!("GLITCHTRACE_BUILD_SHA"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        display_info()
    ))
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next()) {
        (Some(arg), None) if arg == "--stdout" => println!("{}", report()),
        (Some(arg), None) if arg == "--help" || arg == "-h" => {
            println!(
                "glitchtrace-diagnostics [--stdout]\nDefault saves under %LOCALAPPDATA%\\GlitchTrace\\Diagnostics. --stdout prints only."
            );
        }
        (None, None) => match diag::save_fallback_report("system", &report()) {
            Ok(p) => println!(
                "Saved {}",
                diag::redact_user_paths(&p.display().to_string())
            ),
            Err(e) => {
                eprintln!(
                    "Could not save diagnostics: {}. Use --stdout.",
                    diag::redact_user_paths(&e)
                );
                return ExitCode::FAILURE;
            }
        },
        _ => {
            eprintln!("Usage: glitchtrace-diagnostics [--stdout | --help]");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
