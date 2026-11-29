//! Explicit Unicode clipboard writes with an owned, hidden window and RAII cleanup.
pub fn copy_report(text: &str) -> Result<(), String> {
    if text.contains('\0') {
        return Err("Clipboard text contains a null character".into());
    }
    #[cfg(windows)]
    {
        windows::copy(text)
    }
    #[cfg(not(windows))]
    {
        Err("Clipboard is available on Windows only".into())
    }
}
/// Explicit user action only; never reads clipboard data while rendering.
pub fn read_text() -> Result<String, String> {
    #[cfg(windows)]
    {
        windows::read()
    }
    #[cfg(not(windows))]
    {
        Err("Clipboard is available on Windows only".into())
    }
}
#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    type H = *mut c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: H,
            menu: H,
            instance: H,
            param: H,
        ) -> H;
        fn DestroyWindow(window: H) -> i32;
        fn OpenClipboard(owner: H) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, data: H) -> H;
        fn GetClipboardData(format: u32) -> H;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, size: usize) -> H;
        fn GlobalFree(memory: H) -> H;
        fn GlobalLock(memory: H) -> H;
        fn GlobalUnlock(memory: H) -> i32;
        fn GlobalSize(memory: H) -> usize;
        fn GetLastError() -> u32;
    }
    struct Window(H);
    impl Drop for Window {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }
    struct Clipboard;
    impl Drop for Clipboard {
        fn drop(&mut self) {
            unsafe {
                CloseClipboard();
            }
        }
    }
    struct Memory(H);
    impl Drop for Memory {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    GlobalFree(self.0);
                }
            }
        }
    }
    fn error(action: &str) -> String {
        format!("{action} failed (Win32 {})", unsafe { GetLastError() })
    }
    pub fn copy(text: &str) -> Result<(), String> {
        let data: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        let bytes = data
            .len()
            .checked_mul(2)
            .ok_or("Clipboard text is too large")?;
        let class: Vec<u16> = "STATIC".encode_utf16().chain(Some(0)).collect();
        unsafe {
            let window = Window(CreateWindowExW(
                0,
                class.as_ptr(),
                std::ptr::null(),
                0,
                0,
                0,
                0,
                0,
                -3isize as H,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            ));
            if window.0.is_null() {
                return Err(error("Create clipboard owner"));
            }
            let mut memory = Memory(GlobalAlloc(2, bytes));
            if memory.0.is_null() {
                return Err(error("Allocate clipboard data"));
            }
            let ptr = GlobalLock(memory.0);
            if ptr.is_null() {
                return Err(error("Lock clipboard data"));
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast::<u16>(), data.len());
            GlobalUnlock(memory.0);
            if OpenClipboard(window.0) == 0 {
                return Err(error("Open clipboard; try Copy again"));
            }
            let _clipboard = Clipboard;
            if EmptyClipboard() == 0 {
                return Err(error("Empty clipboard"));
            }
            if SetClipboardData(13, memory.0).is_null() {
                return Err(error("Copy Unicode text"));
            }
            memory.0 = std::ptr::null_mut(); // Ownership transferred to Windows.
        }
        Ok(())
    }
    pub fn read() -> Result<String, String> {
        unsafe {
            // Read-only access does not call EmptyClipboard or change its owner.
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return Err(error("Open clipboard; try Paste again"));
            }
            let _clipboard = Clipboard;
            let memory = GetClipboardData(13);
            if memory.is_null() {
                return Err("Copy a GlitchTrace settings snapshot first".into());
            }
            let bytes = GlobalSize(memory);
            if !(2..=512 * 1024).contains(&bytes) || !bytes.is_multiple_of(2) {
                return Err("Clipboard text is empty, invalid or too large for settings".into());
            }
            let ptr = GlobalLock(memory);
            if ptr.is_null() {
                return Err(error("Read clipboard text"));
            }
            let words = std::slice::from_raw_parts(ptr.cast::<u16>(), bytes / 2);
            let result = match words.iter().position(|n| *n == 0) {
                Some(end) => String::from_utf16(&words[..end])
                    .map_err(|_| "Clipboard text is not valid Unicode".to_string()),
                None => Err("Clipboard text is not terminated".into()),
            };
            GlobalUnlock(memory);
            result
        }
    }
}
