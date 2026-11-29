//! Main-thread cancelable progress window for one tracking pass.
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use windows_sys::Win32::Graphics::Gdi::UpdateWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, IsWindowEnabled, SetActiveWindow,
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, WindowsAndMessaging::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn template() -> Vec<u32> {
    let mut b = Vec::new();
    b.extend(0x80c8_08c0u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    for n in [0u16, 0, 0, 300, 90, 0, 0] {
        b.extend(n.to_le_bytes());
    }
    for n in wide("GlitchTrace — Track Animation") {
        b.extend(n.to_le_bytes());
    }
    b.extend(9u16.to_le_bytes());
    for n in wide("Segoe UI") {
        b.extend(n.to_le_bytes());
    }
    let mut t = vec![0u32; b.len().div_ceil(4)];
    unsafe {
        std::ptr::copy_nonoverlapping(b.as_ptr(), t.as_mut_ptr().cast(), b.len());
    }
    t
}
unsafe extern "system" fn proc(w: HWND, m: u32, wp: usize, lp: isize) -> isize {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        if m == WM_INITDIALOG {
            SetWindowLongPtrW(w, GWLP_USERDATA, lp);
            return 1;
        }
        if m == WM_CLOSE || m == WM_COMMAND && (wp & 0xffff) == 2 {
            let p = GetWindowLongPtrW(w, GWLP_USERDATA) as *const AtomicBool;
            if let Some(c) = p.as_ref() {
                c.store(true, Ordering::Relaxed);
            }
            return 1;
        }
        0
    }))
    .unwrap_or(0)
}
pub(crate) struct Progress {
    window: HWND,
    owner: HWND,
    enabled: bool,
    pub cancel: Arc<AtomicBool>,
    _template: Vec<u32>,
}
impl Progress {
    pub fn new(owner: HWND) -> Result<Self, String> {
        unsafe {
            let controls = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_PROGRESS_CLASS,
            };
            InitCommonControlsEx(&controls);
            let cancel = Arc::new(AtomicBool::new(false));
            let template = template();
            let w = CreateDialogIndirectParamW(
                GetModuleHandleW(std::ptr::null()),
                template.as_ptr().cast(),
                owner,
                Some(proc),
                Arc::as_ptr(&cancel) as isize,
            );
            if w.is_null() {
                return Err("Could not open tracking progress".into());
            }
            let mut r = RECT::default();
            GetClientRect(w, &mut r);
            let width = r.right;
            let height = r.bottom;
            for (class, title, id, x, y, ww, hh, style) in [
                (
                    "STATIC",
                    "Preparing upstream frames…",
                    100,
                    12,
                    10,
                    width - 24,
                    38,
                    0,
                ),
                ("msctls_progress32", "", 101, 12, 48, width - 24, 18, 0),
                (
                    "BUTTON",
                    "Cancel",
                    2,
                    width - 100,
                    height - 34,
                    86,
                    25,
                    WS_TABSTOP,
                ),
            ] {
                let c = CreateWindowExW(
                    0,
                    wide(class).as_ptr(),
                    wide(title).as_ptr(),
                    WS_CHILD | WS_VISIBLE | style,
                    x,
                    y,
                    ww,
                    hh,
                    w,
                    id as usize as _,
                    GetModuleHandleW(std::ptr::null()),
                    std::ptr::null(),
                );
                SendMessageW(c, WM_SETFONT, SendMessageW(w, WM_GETFONT, 0, 0) as usize, 1);
            }
            SendDlgItemMessageW(w, 101, PBM_SETRANGE32, 0, 10000);
            let enabled = !owner.is_null() && IsWindowEnabled(owner) != 0;
            if enabled {
                EnableWindow(owner, 0);
            }
            ShowWindow(w, SW_SHOW);
            UpdateWindow(w);
            Ok(Self {
                window: w,
                owner,
                enabled,
                cancel,
                _template: template,
            })
        }
    }
    pub fn pump(&self) -> bool {
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT {
                    PostQuitMessage(msg.wParam as i32);
                    self.cancel.store(true, Ordering::Relaxed);
                    break;
                }
                if IsDialogMessageW(self.window, &msg) == 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        !self.cancel.load(Ordering::Relaxed)
    }
    pub fn update(&self, done: usize, total: usize, tracks: usize) -> bool {
        unsafe {
            let t = format!(
                "Analyzing frame {done} / {total}   ·   {tracks} tracks\r\nCancel stops analysis without changing your project."
            );
            SetDlgItemTextW(self.window, 100, wide(&t).as_ptr());
            SendDlgItemMessageW(
                self.window,
                101,
                PBM_SETPOS,
                done.saturating_mul(10000) / total.max(1),
                0,
            );
        }
        self.pump()
    }
    pub fn saving(&self, tracks: usize) -> bool {
        unsafe {
            SetWindowTextW(self.window, wide("GlitchTrace — Save Animation").as_ptr());
            SetDlgItemTextW(self.window, 100, wide(&format!("Saving and verifying {tracks} tracks…\r\nCancel keeps the existing file unchanged.")).as_ptr());
            let bar = GetDlgItem(self.window, 101);
            let style = GetWindowLongPtrW(bar, GWL_STYLE);
            SetWindowLongPtrW(bar, GWL_STYLE, style | PBS_MARQUEE as isize);
            SendMessageW(bar, PBM_SETMARQUEE, 1, 30);
        }
        self.pump()
    }
}
impl Drop for Progress {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.window, GWLP_USERDATA, 0);
            // Re-enable owner before destroying the modal progress window so Windows
            // keeps After Effects in the foreground instead of activating another app.
            if self.enabled {
                EnableWindow(self.owner, 1);
            }
            DestroyWindow(self.window);
            if self.enabled {
                SetActiveWindow(self.owner);
            }
        }
    }
}
