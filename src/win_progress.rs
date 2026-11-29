//! Main-thread cancelable progress window for one tracking pass.
use crate::win_theme::{self, ACCENT, BG, ButtonKind, EDIT, TEXT_PRIMARY, color, wide};
use std::{
    cell::Cell,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, HBRUSH, HDC, SetBkColor, SetTextColor, UpdateWindow,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, IsWindowEnabled, SetActiveWindow,
};
use windows_sys::Win32::{
    Foundation::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::*, WindowsAndMessaging::*},
};
struct DialogData {
    cancel: Arc<AtomicBool>,
    bg_brush: HBRUSH,
}
impl Drop for DialogData {
    fn drop(&mut self) {
        unsafe {
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
            }
        }
    }
}
fn template() -> Vec<u32> {
    let mut b = Vec::new();
    b.extend(0x80c8_08c0u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    for n in [0u16, 0, 0, 300, 92, 0, 0] {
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
            win_theme::apply_dark_chrome(w);
            return 1;
        }
        let p = GetWindowLongPtrW(w, GWLP_USERDATA) as *const DialogData;
        if let Some(data) = p.as_ref() {
            match m {
                WM_CTLCOLORDLG => return data.bg_brush as isize,
                WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                    let dc = wp as HDC;
                    SetTextColor(dc, color(TEXT_PRIMARY));
                    SetBkColor(dc, color(BG));
                    return data.bg_brush as isize;
                }
                WM_DRAWITEM => {
                    let d = &*(lp as *const DRAWITEMSTRUCT);
                    let mut buf = [0u16; 64];
                    let n = GetDlgItemTextW(w, d.CtlID as i32, buf.as_mut_ptr(), 64);
                    let title = String::from_utf16_lossy(&buf[..n as usize]);
                    win_theme::draw_button_item(d, &title, ButtonKind::Secondary);
                    return 1;
                }
                _ => {}
            }
            if m == WM_CLOSE || m == WM_COMMAND && (wp & 0xffff) == 2 {
                data.cancel.store(true, Ordering::Relaxed);
                let cancel_btn = GetDlgItem(w, 2);
                if !cancel_btn.is_null() {
                    EnableWindow(cancel_btn, 0);
                }
                SetDlgItemTextW(
                    w,
                    100,
                    wide("Canceling tracking…\r\nWaiting for the current frame to finish.")
                        .as_ptr(),
                );
                return 1;
            }
        }
        0
    }))
    .unwrap_or(0)
}
const PROGRESS_REFRESH_INTERVAL: Duration = Duration::from_millis(33);

fn should_refresh_progress(done: usize, total: usize, last: Option<Instant>, now: Instant) -> bool {
    done == 0
        || done >= total
        || last.is_none_or(|prev| now.saturating_duration_since(prev) >= PROGRESS_REFRESH_INTERVAL)
}

pub(crate) struct Progress {
    window: HWND,
    owner: HWND,
    enabled: bool,
    last_refresh: Cell<Option<Instant>>,
    last_pos: Cell<usize>,
    pub cancel: Arc<AtomicBool>,
    _data: Box<DialogData>,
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
            let data = Box::new(DialogData {
                cancel: Arc::clone(&cancel),
                bg_brush: CreateSolidBrush(color(BG)),
            });
            let template = template();
            let w = CreateDialogIndirectParamW(
                GetModuleHandleW(std::ptr::null()),
                template.as_ptr().cast(),
                owner,
                Some(proc),
                (&*data as *const DialogData) as isize,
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
                    14,
                    12,
                    width - 28,
                    38,
                    0,
                ),
                ("msctls_progress32", "", 101, 14, 52, width - 28, 16, 0),
                (
                    "BUTTON",
                    "Cancel",
                    2,
                    width - 102,
                    height - 36,
                    88,
                    26,
                    WS_TABSTOP | BS_OWNERDRAW as u32,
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
                if id == 2 {
                    win_theme::attach_interactive_button(c);
                }
            }
            let bar = GetDlgItem(w, 101);
            if !bar.is_null() {
                win_theme::apply_control_theme(bar, "");
            }
            SendDlgItemMessageW(w, 101, PBM_SETRANGE32, 0, 10000);
            SendDlgItemMessageW(w, 101, PBM_SETBARCOLOR, 0, color(ACCENT) as isize);
            SendDlgItemMessageW(w, 101, PBM_SETBKCOLOR, 0, color(EDIT) as isize);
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
                last_refresh: Cell::new(None),
                last_pos: Cell::new(usize::MAX),
                cancel,
                _data: data,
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
        let now = Instant::now();
        if should_refresh_progress(done, total, self.last_refresh.get(), now) {
            self.last_refresh.set(Some(now));
            unsafe {
                let pct = done.saturating_mul(100) / total.max(1);
                let t = format!(
                    "Analyzing frame {done} / {total} ({pct}%)   ·   {tracks} tracks\r\nCancel stops analysis without changing your project."
                );
                SetDlgItemTextW(self.window, 100, wide(&t).as_ptr());
                let pos = done.saturating_mul(10000) / total.max(1);
                if pos != self.last_pos.get() {
                    self.last_pos.set(pos);
                    SendDlgItemMessageW(self.window, 101, PBM_SETPOS, pos, 0);
                }
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_refresh_throttles_mid_range_and_always_shows_endpoints() {
        let t0 = Instant::now();
        assert!(should_refresh_progress(0, 100, None, t0));
        assert!(should_refresh_progress(0, 100, Some(t0), t0));
        assert!(!should_refresh_progress(
            5,
            100,
            Some(t0),
            t0 + Duration::from_millis(10)
        ));
        assert!(should_refresh_progress(
            5,
            100,
            Some(t0),
            t0 + PROGRESS_REFRESH_INTERVAL
        ));
        assert!(should_refresh_progress(100, 100, Some(t0), t0));
    }
}
