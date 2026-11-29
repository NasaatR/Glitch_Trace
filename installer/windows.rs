//! Windows installer process guard and single-setup mutex. No process termination.
use std::{ffi::c_void, mem::size_of};
type H = *mut c_void;
#[repr(C)]
#[allow(dead_code)] // Every field is required by the documented PROCESSENTRY32W ABI.
struct ProcessEntry {
    size: u32,
    usage: u32,
    pid: u32,
    heap: usize,
    module: u32,
    threads: u32,
    parent: u32,
    priority: i32,
    flags: u32,
    name: [u16; 260],
}
const _: [(); 568] = [(); size_of::<ProcessEntry>()];
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> H;
    fn Process32FirstW(snapshot: H, entry: *mut ProcessEntry) -> i32;
    fn Process32NextW(snapshot: H, entry: *mut ProcessEntry) -> i32;
    fn CloseHandle(handle: H) -> i32;
    fn GetLastError() -> u32;
    fn SetLastError(error: u32);
    fn CreateMutexW(attributes: *const c_void, owner: i32, name: *const u16) -> H;
}
pub struct Handle(H);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn last_error(action: &str) -> String {
    format!("{action}: Win32 {}", unsafe { GetLastError() })
}
pub fn setup_lock() -> Result<Handle, String> {
    let name: Vec<u16> = "Local\\Nasaat.GlitchTrace.Setup"
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        SetLastError(0);
    }
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return Err(last_error("Could not acquire the setup lock"));
    }
    let already_exists = unsafe { GetLastError() } == 183;
    let lock = Handle(handle);
    if already_exists {
        return Err("Another GlitchTrace setup is running. Close it before trying again.".into());
    }
    Ok(lock)
}
pub fn running_hosts() -> Result<Vec<String>, String> {
    let handle = unsafe { CreateToolhelp32Snapshot(2, 0) };
    if handle as isize == -1 || handle.is_null() {
        return Err(last_error("Could not check running Adobe applications"));
    }
    let snapshot = Handle(handle);
    let mut entry: ProcessEntry = unsafe { std::mem::zeroed() };
    entry.size = size_of::<ProcessEntry>() as u32;
    let mut success = unsafe { Process32FirstW(snapshot.0, &mut entry) };
    let mut end_error = if success == 0 {
        unsafe { GetLastError() }
    } else {
        0
    };
    let mut found = Vec::new();
    while success != 0 {
        let n = entry
            .name
            .iter()
            .position(|v| *v == 0)
            .unwrap_or(entry.name.len());
        let name = String::from_utf16_lossy(&entry.name[..n]);
        if [
            "afterfx.exe",
            "aerender.exe",
            "adobe premiere pro.exe",
            "adobe media encoder.exe",
        ]
        .iter()
        .any(|v| name.eq_ignore_ascii_case(v))
        {
            found.push(name);
        }
        success = unsafe { Process32NextW(snapshot.0, &mut entry) };
        if success == 0 {
            end_error = unsafe { GetLastError() };
        }
    }
    if end_error != 18 {
        return Err(format!(
            "Could not complete the Adobe application check: Win32 {end_error}"
        ));
    }
    found.sort();
    found.dedup();
    Ok(found)
}
