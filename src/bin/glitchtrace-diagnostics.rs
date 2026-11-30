#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use std::{
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn output(program: &str, args: &[&str]) -> String {
    let mut c = Command::new(program);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    match c.output() {
        Ok(v) if v.status.success() => String::from_utf8_lossy(&v.stdout)
            .trim()
            .chars()
            .take(6000)
            .collect(),
        Ok(v) => format!(
            "Query failed ({}): {}",
            v.status,
            String::from_utf8_lossy(&v.stderr)
                .chars()
                .take(500)
                .collect::<String>()
        ),
        Err(e) => format!("Query unavailable: {e}"),
    }
}

fn system_dpi() -> String {
    #[cfg(windows)]
    unsafe {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetDpiForSystem() -> u32;
        }
        let dpi = GetDpiForSystem();
        if dpi > 0 {
            let pct = (dpi * 100 + 48) / 96;
            return format!("{dpi} DPI ({pct}%)");
        }
    }
    "unavailable".into()
}

fn main() {
    let result = collect();
    if let Err(e) = result {
        notify(&format!("Could not save diagnostic report: {e}"));
    }
}

fn collect() -> Result<(), Box<dyn std::error::Error>> {
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let os = glitchtrace::diagnostics::redact_user_paths(&output("cmd.exe", &["/c", "ver"]));
    let gpu = glitchtrace::diagnostics::redact_user_paths(&output(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-CimInstance Win32_VideoController | Select-Object Name,DriverVersion,AdapterRAM | ConvertTo-Json -Compress",
        ],
    ));
    let ae = glitchtrace::diagnostics::redact_user_paths(&output(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-ChildItem -LiteralPath ($env:ProgramFiles + '\\Adobe') -Directory -Filter 'Adobe After Effects*' -ErrorAction SilentlyContinue | ForEach-Object { $f = Join-Path $_.FullName 'Support Files\\AfterFX.exe'; if (Test-Path -LiteralPath $f) { [pscustomobject]@{Name=$_.Name;Version=[Diagnostics.FileVersionInfo]::GetVersionInfo($f).FileVersion} } } | ConvertTo-Json -Compress",
        ],
    ));
    let dpi = system_dpi();
    let store = glitchtrace::diagnostics::store_health_summary();
    let aex = glitchtrace::diagnostics::format_installed_aex_summary(
        &glitchtrace::diagnostics::scan_installed_aex_in(
            &glitchtrace::diagnostics::default_adobe_plugin_roots(),
        ),
    );
    let report = format!(
        "GlitchTrace {}\r\nBuild: {}\r\nReport UTC Unix time: {stamp}\r\nOS: {os}\r\nSystem DPI: {dpi}\r\nGPU: {gpu}\r\nAE installations: {ae}\r\nInstalled AEX scan: {aex}\r\nSettings store: {store}\r\nRenderer: CPU (GPU is environment information only)\r\n\r\nIssue: [describe]\r\nSteps to reproduce: [describe]\r\nExpected / actual: [describe]\r\n\r\nPaste the effect's Copy Diagnostic Report output here too.\r\nNo project content, license keys, username, or full personal file paths are intentionally collected.\r\nReview the report before sharing. Nothing is uploaded automatically.\r\n",
        env!("GLITCHTRACE_DISPLAY_VERSION"),
        env!("GLITCHTRACE_BUILD_SHA")
    );
    let path = glitchtrace::diagnostics::save_fallback_report("system", &report)
        .map_err(std::io::Error::other)?;
    let copied = glitchtrace::clipboard::copy_report(&report).is_ok();
    // Notepad is also an editable fallback when the clipboard is busy.
    Command::new("notepad.exe").arg(&path).spawn()?;
    notify(if copied {
        "Report saved and copied to the clipboard. Review it in Notepad before sharing."
    } else {
        "Report saved and opened in Notepad. Copy it from there before sharing."
    });
    Ok(())
}

fn notify(text: &str) {
    #[cfg(windows)]
    unsafe {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MessageBoxW(
                owner: *mut std::ffi::c_void,
                text: *const u16,
                title: *const u16,
                flags: u32,
            ) -> i32;
        }
        let t: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        let title: Vec<u16> = "GlitchTrace Diagnostics"
            .encode_utf16()
            .chain(Some(0))
            .collect();
        MessageBoxW(std::ptr::null_mut(), t.as_ptr(), title.as_ptr(), 0x40);
    }
    #[cfg(not(windows))]
    eprintln!("{text}");
}
