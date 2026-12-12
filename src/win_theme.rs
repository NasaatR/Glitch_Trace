//! Shared native Win32 strict R=G=B dark-theme palette, chrome, animations, and owner-draw helpers.
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::atomic::{AtomicUsize, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW},
    UI::{
        Controls::{
            DRAWITEMSTRUCT, ODS_COMBOBOXEDIT, ODS_DISABLED, ODS_FOCUS, ODS_NOFOCUSRECT,
            ODS_SELECTED, ODT_COMBOBOX, TBM_GETTOOLTIPS, TOOLTIPS_CLASSW, TTF_IDISHWND,
            TTF_SUBCLASS, TTM_ACTIVATE, TTM_ADDTOOLW, TTM_SETMAXTIPWIDTH, TTM_SETTIPBKCOLOR,
            TTM_SETTIPTEXTCOLOR, TTTOOLINFOW, WM_MOUSELEAVE,
        },
        Input::KeyboardAndMouse::{
            EnableWindow, GetCapture, GetDoubleClickTime, GetKeyState, IsWindowEnabled,
            ReleaseCapture, SetActiveWindow, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
            VK_CONTROL, VK_RETURN, VK_SHIFT,
        },
        WindowsAndMessaging::*,
    },
};

// Strictly neutral monochrome (R=G=B) surfaces, borders, and typography.
pub const BG: u32 = 0x121212;
pub const PANEL: u32 = 0x1b1b1b;
pub const PANEL_BORDER: u32 = 0x2c2c2c;
pub const VIEWPORT_BORDER: u32 = 0x383838;
pub const EDIT: u32 = 0x222222;
pub const EDIT_BORDER: u32 = 0x686868;
pub const BUTTON_HOVER: u32 = 0x2d2d2d;
pub const BUTTON_HOVER_BORDER: u32 = 0x888888;
pub const BUTTON_PRESSED: u32 = 0x363636;
pub const BUTTON_DISABLED: u32 = 0x171717;
pub const TAB_HOVER: u32 = 0x252525;
pub const TAB_HOVER_BORDER: u32 = 0x787878;
pub const SWATCH_BORDER: u32 = 0x6e6e6e;
pub const SWATCH_HOVER_BORDER: u32 = 0xaeaeae;
pub const TRACK_CHANNEL: u32 = 0x282828;
pub const TRACK_BORDER: u32 = 0x686868;
pub const TRACK_THUMB: u32 = 0xd6d6d6;
pub const TRACK_THUMB_HOVER: u32 = 0xf0f0f0;
pub const TRACK_THUMB_DISABLED: u32 = 0x525252;
pub const TEXT_PRIMARY: u32 = 0xf0f0f0;
pub const TEXT_SECONDARY: u32 = 0xc4c4c4;
pub const TEXT_MUTED: u32 = 0x969696;

// Functional accents and semantic status colors only (WCAG 2.2 AA >= 4.5:1 with TEXT_PRIMARY).
pub const ACCENT: u32 = 0x265e92;
pub const ACCENT_HOVER: u32 = 0x2e6da6;
pub const ACCENT_PRESSED: u32 = 0x1e4d78;
pub const ACCENT_BORDER: u32 = 0x5297d6;
pub const ACCENT_HOVER_BORDER: u32 = 0x73b4ee;
pub const ACCENT_GLOW: u32 = 0x7cc0fa;
pub const EXTENDED_FILL: u32 = 0xc98a2c;
pub const ERROR_BG: u32 = 0x331b1f;
pub const ERROR_BORDER: u32 = 0x8c3c48;
pub const ERROR_TEXT: u32 = 0xffb8c2;
pub const SUCCESS_BG: u32 = 0x182b20;
pub const SUCCESS_BORDER: u32 = 0x387550;
pub const SUCCESS_TEXT: u32 = 0xb4efc9;

const HOVER_TIMER_ID: usize = 0x4754_0001;
const HOVER_FRAME_MS: u32 = 16;
const TTM_POP: u32 = WM_USER + 28;
const TTS_ALWAYSTIP: u32 = 0x01;
const TTS_NOPREFIX: u32 = 0x02;
pub const WM_QUERYUISTATE: u32 = 0x0129;
pub const UISF_HIDEFOCUS: isize = 0x1;
pub const EM_SETSEL: u32 = 0x00B1;
pub const EM_GETMODIFY: u32 = 0x00B8;
pub const EM_SETMODIFY: u32 = 0x00B9;
pub const EM_REPLACESEL: u32 = 0x00C2;
pub const EM_SETLIMITTEXT: u32 = 0x00C5;
pub const EM_CANUNDO: u32 = 0x00C6;
pub const EM_SETCUEBANNER: u32 = 0x1501;
pub const ODT_LISTBOX: u32 = 2;
pub const SS_ENDELLIPSIS: u32 = 0x0000_4000;
pub const TBM_GETPOS: u32 = WM_USER;
const TBM_GETRANGEMIN_MSG: u32 = WM_USER + 1;
const TBM_GETRANGEMAX_MSG: u32 = WM_USER + 2;
const TBM_SETPOS_MSG: u32 = WM_USER + 5;
const TB_THUMBPOSITION_CODE: usize = 4;
const TB_ENDTRACK_CODE: usize = 8;

// UTF-16 null-terminated property names (zero heap alloc per message).
const HOVER_PROP: &[u16] = &[
    b'G' as u16,
    b'l' as u16,
    b'i' as u16,
    b't' as u16,
    b'c' as u16,
    b'h' as u16,
    b'T' as u16,
    b'r' as u16,
    b'a' as u16,
    b'c' as u16,
    b'e' as u16,
    b'.' as u16,
    b'H' as u16,
    b'o' as u16,
    b'v' as u16,
    b'e' as u16,
    b'r' as u16,
    b'A' as u16,
    b'n' as u16,
    b'i' as u16,
    b'm' as u16,
    0,
];
const EDIT_PROP: &[u16] = &[
    b'G' as u16,
    b'l' as u16,
    b'i' as u16,
    b't' as u16,
    b'c' as u16,
    b'h' as u16,
    b'T' as u16,
    b'r' as u16,
    b'a' as u16,
    b'c' as u16,
    b'e' as u16,
    b'.' as u16,
    b'E' as u16,
    b'd' as u16,
    b'i' as u16,
    b't' as u16,
    b'S' as u16,
    b'u' as u16,
    b'b' as u16,
    0,
];
const TRACK_PROP: &[u16] = &[
    b'G' as u16,
    b'l' as u16,
    b'i' as u16,
    b't' as u16,
    b'c' as u16,
    b'h' as u16,
    b'T' as u16,
    b'r' as u16,
    b'a' as u16,
    b'c' as u16,
    b'e' as u16,
    b'.' as u16,
    b'T' as u16,
    b'r' as u16,
    b'k' as u16,
    b'D' as u16,
    b'b' as u16,
    b'l' as u16,
    0,
];
const MODAL_PROP: &[u16] = &[
    b'G' as u16,
    b'l' as u16,
    b'i' as u16,
    b't' as u16,
    b'c' as u16,
    b'h' as u16,
    b'T' as u16,
    b'r' as u16,
    b'a' as u16,
    b'c' as u16,
    b'e' as u16,
    b'.' as u16,
    b'M' as u16,
    b'o' as u16,
    b'd' as u16,
    b'a' as u16,
    b'l' as u16,
    0,
];

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetTickCount64() -> u64;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Tab { active: bool },
}

struct ButtonAnim {
    orig_proc: WNDPROC,
    hovered: bool,
    tracking: bool,
    timer_active: bool,
    reduced_motion: bool,
    hover_progress: f32,
}

struct EditSub {
    orig_proc: WNDPROC,
    parent: HWND,
    enter_msg: u32,
    ctrl_id: i32,
    swallow_char: bool,
}

struct TrackDbl {
    orig_proc: WNDPROC,
    parent: HWND,
    ctrl_id: i32,
    reset_msg: u32,
    last_down: Option<(u64, i32, i32)>,
    suppress_lbuttonup: bool,
}

static HAND_CURSOR: AtomicUsize = AtomicUsize::new(0);
static SIZEWE_CURSOR: AtomicUsize = AtomicUsize::new(0);
static SET_WINDOW_THEME_PTR: AtomicUsize = AtomicUsize::new(usize::MAX);
static GET_DPI_FOR_WINDOW_PTR: AtomicUsize = AtomicUsize::new(usize::MAX);

unsafe fn hand_cursor() -> HCURSOR {
    let cached = HAND_CURSOR.load(Ordering::Relaxed);
    if cached != 0 {
        return cached as HCURSOR;
    }
    let cursor = unsafe { LoadCursorW(std::ptr::null_mut(), IDC_HAND) };
    if !cursor.is_null() {
        HAND_CURSOR.store(cursor as usize, Ordering::Relaxed);
    }
    cursor
}

/// Returns cached horizontal resize cursor (`IDC_SIZEWE`) without repeated Win32 cursor lookups.
pub unsafe fn sizewe_cursor() -> HCURSOR {
    let cached = SIZEWE_CURSOR.load(Ordering::Relaxed);
    if cached != 0 {
        return cached as HCURSOR;
    }
    let cursor = unsafe { LoadCursorW(std::ptr::null_mut(), IDC_SIZEWE) };
    if !cursor.is_null() {
        SIZEWE_CURSOR.store(cursor as usize, Ordering::Relaxed);
    }
    cursor
}

/// Returns the effective DPI for `hwnd` (`GetDpiForWindow` with GDI `LOGPIXELSX` fallback).
pub fn window_dpi(hwnd: HWND) -> i32 {
    unsafe {
        let mut raw = GET_DPI_FOR_WINDOW_PTR.load(Ordering::Relaxed);
        if raw == usize::MAX {
            let user32 = LoadLibraryW(wide("user32.dll").as_ptr());
            let resolved = if !user32.is_null() {
                GetProcAddress(user32, c"GetDpiForWindow".as_ptr().cast()).map_or(0, |f| f as usize)
            } else {
                0
            };
            GET_DPI_FOR_WINDOW_PTR.store(resolved, Ordering::Relaxed);
            raw = resolved;
        }
        if raw != 0 && !hwnd.is_null() {
            type GetDpiFn = unsafe extern "system" fn(HWND) -> u32;
            let func: GetDpiFn = std::mem::transmute(raw);
            let dpi = func(hwnd);
            if dpi >= 72 {
                return dpi as i32;
            }
        }
        let dc = GetDC(hwnd);
        let dpi = if !dc.is_null() {
            let d = GetDeviceCaps(dc, LOGPIXELSX as i32);
            ReleaseDC(hwnd, dc);
            d
        } else {
            96
        };
        if dpi >= 72 { dpi } else { 96 }
    }
}

/// Reusable offscreen GDI backbuffer cache so continuous drags/repaints avoid re-allocating multi-MB bitmaps.
#[derive(Default)]
pub struct PaintCache {
    hdc: HDC,
    bmp: HBITMAP,
    old_bmp: HGDIOBJ,
    w: i32,
    h: i32,
}

impl PaintCache {
    pub unsafe fn begin(&mut self, dc: HDC, w: i32, h: i32) -> Option<HDC> {
        unsafe {
            if dc.is_null() || w <= 0 || h <= 0 {
                return None;
            }
            if self.hdc.is_null() {
                self.hdc = CreateCompatibleDC(dc);
            }
            if self.hdc.is_null() {
                return None;
            }
            if self.bmp.is_null() || self.w != w || self.h != h {
                if !self.old_bmp.is_null() {
                    SelectObject(self.hdc, self.old_bmp);
                    self.old_bmp = std::ptr::null_mut();
                }
                if !self.bmp.is_null() {
                    DeleteObject(self.bmp);
                    self.bmp = std::ptr::null_mut();
                }
                let new_bmp = CreateCompatibleBitmap(dc, w, h);
                if new_bmp.is_null() {
                    self.w = 0;
                    self.h = 0;
                    return None;
                }
                self.old_bmp = SelectObject(self.hdc, new_bmp);
                self.bmp = new_bmp;
                self.w = w;
                self.h = h;
            }
            Some(self.hdc)
        }
    }

    pub unsafe fn blit(&self, dst: HDC, w: i32, h: i32) {
        unsafe {
            if !self.hdc.is_null() && !self.bmp.is_null() {
                BitBlt(dst, 0, 0, w, h, self.hdc, 0, 0, SRCCOPY);
            }
        }
    }
}

impl Drop for PaintCache {
    fn drop(&mut self) {
        unsafe {
            if !self.hdc.is_null() {
                if !self.old_bmp.is_null() {
                    SelectObject(self.hdc, self.old_bmp);
                }
                if !self.bmp.is_null() {
                    DeleteObject(self.bmp);
                }
                DeleteDC(self.hdc);
            }
        }
    }
}

/// Applies a Windows visual theme name (e.g. `"DarkMode_CFD"`, `"DarkMode_Explorer"`, `""`) via uxtheme if present.
pub unsafe fn apply_control_theme(hwnd: HWND, theme_name: &str) {
    unsafe {
        if hwnd.is_null() {
            return;
        }
        let mut raw = SET_WINDOW_THEME_PTR.load(Ordering::Relaxed);
        if raw == usize::MAX {
            let ux = LoadLibraryW(wide("uxtheme.dll").as_ptr());
            let resolved = if !ux.is_null() {
                GetProcAddress(ux, c"SetWindowTheme".as_ptr().cast()).map_or(0, |f| f as usize)
            } else {
                0
            };
            SET_WINDOW_THEME_PTR.store(resolved, Ordering::Relaxed);
            raw = resolved;
        }
        if raw != 0 {
            type SetThemeFn = unsafe extern "system" fn(HWND, *const u16, *const u16) -> i32;
            let func: SetThemeFn = std::mem::transmute(raw);
            let name = wide(theme_name);
            let _ = func(hwnd, name.as_ptr(), std::ptr::null());
        }
    }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Converts 0xRRGGBB to Win32 COLORREF (0x00BBGGRR).
pub const fn color(rgb: u32) -> u32 {
    ((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff)
}

/// Smooth ease-out cubic curve for UI micro-transitions.
pub fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    1.0 - inv * inv * inv
}

/// Linearly interpolates two 0xRRGGBB colors.
pub fn lerp_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let blend = |shift: u32| -> u32 {
        let ca = ((a >> shift) & 0xff) as f32;
        let cb = ((b >> shift) & 0xff) as f32;
        (ca + (cb - ca) * t).round().clamp(0.0, 255.0) as u32
    };
    (blend(16) << 16) | (blend(8) << 8) | blend(0)
}

/// Advances normalized hover progress one animation step, snapping immediately when reduced motion is active.
pub fn step_hover(current: f32, hovered: bool, reduced_motion: bool) -> (f32, bool) {
    let target = if hovered { 1.0 } else { 0.0 };
    if reduced_motion {
        return (target, false);
    }
    let delta = if hovered { 0.16 } else { -0.12 };
    let next = (current + delta).clamp(0.0, 1.0);
    if (next - target).abs() <= 0.001 {
        (target, false)
    } else {
        (next, true)
    }
}

/// Respects the Windows accessibility/visual-effects preference for client-area animations.
pub fn animations_enabled() -> bool {
    let mut enabled: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut enabled as *mut i32).cast(),
            0,
        )
    };
    ok == 0 || enabled != 0
}

/// True when a control should show a keyboard focus-visible ring (respects Win32 ODS_NOFOCUSRECT).
pub const fn focus_visible(state: u32) -> bool {
    (state & ODS_DISABLED) == 0 && (state & ODS_FOCUS) != 0 && (state & ODS_NOFOCUSRECT) == 0
}

/// Subclasses an owner-draw button to provide smooth hover transitions, pointer cursor, and flicker-free repainting.
pub unsafe fn attach_interactive_button(hwnd: HWND) {
    unsafe {
        if hwnd.is_null() || !GetPropW(hwnd, HOVER_PROP.as_ptr()).is_null() {
            return;
        }
        let state = Box::into_raw(Box::new(ButtonAnim {
            orig_proc: None,
            hovered: false,
            tracking: false,
            timer_active: false,
            reduced_motion: !animations_enabled(),
            hover_progress: 0.0,
        }));
        if SetPropW(hwnd, HOVER_PROP.as_ptr(), state.cast()) == 0 {
            drop(Box::from_raw(state));
            return;
        }
        let prev = SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            button_subclass_proc as *const () as usize as isize,
        );
        if prev == 0 {
            RemovePropW(hwnd, HOVER_PROP.as_ptr());
            drop(Box::from_raw(state));
            return;
        }
        (*state).orig_proc = Some(std::mem::transmute::<
            isize,
            unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
        >(prev));
    }
}

/// Subclasses an EDIT control for Ctrl+A select-all and Enter inline commit without closing modal dialogs.
pub unsafe fn attach_edit_enhancements(hwnd: HWND, parent: HWND, ctrl_id: i32, enter_msg: u32) {
    unsafe {
        if hwnd.is_null() || !GetPropW(hwnd, EDIT_PROP.as_ptr()).is_null() {
            return;
        }
        let state = Box::into_raw(Box::new(EditSub {
            orig_proc: None,
            parent,
            enter_msg,
            ctrl_id,
            swallow_char: false,
        }));
        if SetPropW(hwnd, EDIT_PROP.as_ptr(), state.cast()) == 0 {
            drop(Box::from_raw(state));
            return;
        }
        let prev = SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            edit_subclass_proc as *const () as usize as isize,
        );
        if prev == 0 {
            RemovePropW(hwnd, EDIT_PROP.as_ptr());
            drop(Box::from_raw(state));
            return;
        }
        (*state).orig_proc = Some(std::mem::transmute::<
            isize,
            unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
        >(prev));
    }
}

/// Subclasses a trackbar (`msctls_trackbar32`) to reset on double-click without mutating global class flags or triggering stale release/save races.
pub unsafe fn attach_trackbar_double_click(hwnd: HWND, parent: HWND, ctrl_id: i32, reset_msg: u32) {
    unsafe {
        if hwnd.is_null() || !GetPropW(hwnd, TRACK_PROP.as_ptr()).is_null() {
            return;
        }
        let state = Box::into_raw(Box::new(TrackDbl {
            orig_proc: None,
            parent,
            ctrl_id,
            reset_msg,
            last_down: None,
            suppress_lbuttonup: false,
        }));
        if SetPropW(hwnd, TRACK_PROP.as_ptr(), state.cast()) == 0 {
            drop(Box::from_raw(state));
            return;
        }
        let prev = SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            trackbar_subclass_proc as *const () as usize as isize,
        );
        if prev == 0 {
            RemovePropW(hwnd, TRACK_PROP.as_ptr());
            drop(Box::from_raw(state));
            return;
        }
        (*state).orig_proc = Some(std::mem::transmute::<
            isize,
            unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
        >(prev));
    }
}

/// Creates a dark-monochrome tooltip window owned by `parent`.
pub unsafe fn create_tooltip(parent: HWND) -> HWND {
    unsafe {
        let tip = CreateWindowExW(
            WS_EX_TOPMOST,
            TOOLTIPS_CLASSW,
            std::ptr::null(),
            WS_POPUP | TTS_ALWAYSTIP | TTS_NOPREFIX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            parent,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null(),
        );
        if !tip.is_null() {
            apply_control_theme(tip, "");
            SendMessageW(tip, TTM_SETTIPBKCOLOR, color(PANEL) as usize, 0);
            SendMessageW(tip, TTM_SETTIPTEXTCOLOR, color(TEXT_PRIMARY) as usize, 0);
            SendMessageW(tip, TTM_SETMAXTIPWIDTH, 0, 280);
            SendMessageW(tip, TTM_ACTIVATE, 1, 0);
        }
        tip
    }
}

/// Registers a tooltip string for a child control HWND.
pub unsafe fn add_tooltip(tip: HWND, ctrl: HWND, text: &str) {
    unsafe {
        if tip.is_null() || ctrl.is_null() {
            return;
        }
        let mut w = wide(text);
        let mut ti = TTTOOLINFOW {
            cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32,
            uFlags: TTF_IDISHWND | TTF_SUBCLASS,
            hwnd: ctrl,
            uId: ctrl as usize,
            lpszText: w.as_mut_ptr(),
            ..std::mem::zeroed()
        };
        SendMessageW(tip, TTM_ADDTOOLW, 0, (&mut ti as *mut TTTOOLINFOW) as isize);
    }
}

/// Returns (hover_progress, animations_enabled) for a subclassed button without extra syscalls.
unsafe fn button_anim_state(hwnd: HWND) -> (f32, bool) {
    unsafe {
        if hwnd.is_null() {
            return (0.0, animations_enabled());
        }
        let ptr = GetPropW(hwnd, HOVER_PROP.as_ptr()) as *const ButtonAnim;
        if ptr.is_null() {
            (0.0, animations_enabled())
        } else {
            ((*ptr).hover_progress, !(*ptr).reduced_motion)
        }
    }
}

unsafe extern "system" fn button_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    match catch_unwind(AssertUnwindSafe(|| unsafe {
        let ptr = GetPropW(hwnd, HOVER_PROP.as_ptr()) as *mut ButtonAnim;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let orig = (*ptr).orig_proc;
        match msg {
            WM_ERASEBKGND => return 1,
            WM_SETCURSOR => {
                if IsWindowEnabled(hwnd) != 0 {
                    let hand = hand_cursor();
                    if !hand.is_null() {
                        SetCursor(hand);
                        return 1;
                    }
                }
            }
            WM_SETTINGCHANGE => {
                (*ptr).reduced_motion = !animations_enabled();
            }
            WM_MOUSEMOVE => {
                if !(*ptr).tracking {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut tme) != 0 {
                        (*ptr).tracking = true;
                    }
                }
                if !(*ptr).hovered {
                    (*ptr).hovered = true;
                    (*ptr).reduced_motion = !animations_enabled();
                    if (*ptr).reduced_motion {
                        if (*ptr).timer_active {
                            KillTimer(hwnd, HOVER_TIMER_ID);
                            (*ptr).timer_active = false;
                        }
                        (*ptr).hover_progress = 1.0;
                    } else if !(*ptr).timer_active {
                        SetTimer(hwnd, HOVER_TIMER_ID, HOVER_FRAME_MS, None);
                        (*ptr).timer_active = true;
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            WM_MOUSELEAVE => {
                (*ptr).tracking = false;
                if (*ptr).hovered {
                    (*ptr).hovered = false;
                    (*ptr).reduced_motion = !animations_enabled();
                    if (*ptr).reduced_motion {
                        if (*ptr).timer_active {
                            KillTimer(hwnd, HOVER_TIMER_ID);
                            (*ptr).timer_active = false;
                        }
                        (*ptr).hover_progress = 0.0;
                    } else if !(*ptr).timer_active {
                        SetTimer(hwnd, HOVER_TIMER_ID, HOVER_FRAME_MS, None);
                        (*ptr).timer_active = true;
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            WM_ENABLE => {
                if wp == 0 {
                    (*ptr).hovered = false;
                    (*ptr).tracking = false;
                    (*ptr).hover_progress = 0.0;
                    if (*ptr).timer_active {
                        KillTimer(hwnd, HOVER_TIMER_ID);
                        (*ptr).timer_active = false;
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            WM_TIMER if wp == HOVER_TIMER_ID => {
                let (next, keep_going) =
                    step_hover((*ptr).hover_progress, (*ptr).hovered, (*ptr).reduced_motion);
                (*ptr).hover_progress = next;
                if !keep_going && (*ptr).timer_active {
                    KillTimer(hwnd, HOVER_TIMER_ID);
                    (*ptr).timer_active = false;
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                return 0;
            }
            WM_NCDESTROY => {
                if (*ptr).timer_active {
                    KillTimer(hwnd, HOVER_TIMER_ID);
                }
                RemovePropW(hwnd, HOVER_PROP.as_ptr());
                if let Some(f) = orig {
                    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, f as usize as isize);
                }
                drop(Box::from_raw(ptr));
                return if orig.is_some() {
                    CallWindowProcW(orig, hwnd, msg, wp, lp)
                } else {
                    DefWindowProcW(hwnd, msg, wp, lp)
                };
            }
            _ => {}
        }
        CallWindowProcW(orig, hwnd, msg, wp, lp)
    })) {
        Ok(res) => res,
        Err(_) => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

unsafe extern "system" fn edit_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    match catch_unwind(AssertUnwindSafe(|| unsafe {
        let ptr = GetPropW(hwnd, EDIT_PROP.as_ptr()) as *mut EditSub;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let orig = (*ptr).orig_proc;
        match msg {
            WM_GETDLGCODE => {
                let base = CallWindowProcW(orig, hwnd, msg, wp, lp);
                if (*ptr).enter_msg != 0 && lp != 0 {
                    let m = &*(lp as *const MSG);
                    if (m.message == WM_KEYDOWN || m.message == WM_CHAR)
                        && m.wParam == VK_RETURN as usize
                        && GetKeyState(VK_CONTROL as i32) >= 0
                    {
                        return base | DLGC_WANTMESSAGE as isize;
                    }
                }
                return base;
            }
            WM_KEYDOWN => {
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                if ctrl && (wp == b'A' as usize || wp == b'a' as usize) {
                    SendMessageW(hwnd, EM_SETSEL, 0, -1);
                    (*ptr).swallow_char = true;
                    return 0;
                }
                if wp == VK_RETURN as usize && (*ptr).enter_msg != 0 {
                    if ctrl {
                        PostMessageW((*ptr).parent, WM_COMMAND, 1, 0);
                        return 0;
                    }
                    (*ptr).swallow_char = true;
                    SendMessageW(
                        (*ptr).parent,
                        (*ptr).enter_msg,
                        (*ptr).ctrl_id as usize,
                        hwnd as isize,
                    );
                    return 0;
                }
            }
            WM_CHAR => {
                if (*ptr).swallow_char && (wp == 1 || wp == VK_RETURN as usize || wp == 10) {
                    (*ptr).swallow_char = false;
                    return 0;
                }
                (*ptr).swallow_char = false;
            }
            WM_NCDESTROY => {
                RemovePropW(hwnd, EDIT_PROP.as_ptr());
                if let Some(f) = orig {
                    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, f as usize as isize);
                }
                drop(Box::from_raw(ptr));
                return if orig.is_some() {
                    CallWindowProcW(orig, hwnd, msg, wp, lp)
                } else {
                    DefWindowProcW(hwnd, msg, wp, lp)
                };
            }
            _ => {}
        }
        CallWindowProcW(orig, hwnd, msg, wp, lp)
    })) {
        Ok(res) => res,
        Err(_) => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

pub fn is_double_click_within(
    prev: Option<(u64, i32, i32)>,
    now: u64,
    x: i32,
    y: i32,
    dbl_ms: u64,
    dx_max: i32,
    dy_max: i32,
) -> bool {
    let Some((pt, px, py)) = prev else {
        return false;
    };
    now.saturating_sub(pt) <= dbl_ms && (x - px).abs() <= dx_max && (y - py).abs() <= dy_max
}

unsafe fn fire_trackbar_reset(hwnd: HWND, state: *mut TrackDbl) {
    unsafe {
        (*state).suppress_lbuttonup = true;
        (*state).last_down = None;
        let tip = SendMessageW(hwnd, TBM_GETTOOLTIPS, 0, 0) as HWND;
        if !tip.is_null() {
            SendMessageW(tip, TTM_POP, 0, 0);
        }
        if GetCapture() == hwnd {
            ReleaseCapture();
        }
        SendMessageW(
            (*state).parent,
            (*state).reset_msg,
            (*state).ctrl_id as usize,
            hwnd as isize,
        );
    }
}

unsafe extern "system" fn trackbar_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    match catch_unwind(AssertUnwindSafe(|| unsafe {
        let ptr = GetPropW(hwnd, TRACK_PROP.as_ptr()) as *mut TrackDbl;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        let orig = (*ptr).orig_proc;
        match msg {
            WM_SETCURSOR => {
                if IsWindowEnabled(hwnd) != 0 {
                    let hand = hand_cursor();
                    if !hand.is_null() {
                        SetCursor(hand);
                        return 1;
                    }
                }
            }
            WM_LBUTTONDBLCLK => {
                if IsWindowEnabled(hwnd) != 0 {
                    fire_trackbar_reset(hwnd, ptr);
                    return 0;
                }
            }
            WM_LBUTTONDOWN => {
                if IsWindowEnabled(hwnd) != 0 {
                    if (wp & 0x0008) != 0 || GetKeyState(VK_CONTROL as i32) < 0 {
                        fire_trackbar_reset(hwnd, ptr);
                        return 0;
                    }
                    let x = (lp & 0xffff) as i16 as i32;
                    let y = ((lp >> 16) & 0xffff) as i16 as i32;
                    let now = GetTickCount64();
                    let dbl_ms = u64::from(GetDoubleClickTime().max(200));
                    let dx_max = (GetSystemMetrics(SM_CXDOUBLECLK) / 2).max(4);
                    let dy_max = (GetSystemMetrics(SM_CYDOUBLECLK) / 2).max(4);
                    if is_double_click_within((*ptr).last_down, now, x, y, dbl_ms, dx_max, dy_max) {
                        fire_trackbar_reset(hwnd, ptr);
                        return 0;
                    }
                    (*ptr).suppress_lbuttonup = false;
                    (*ptr).last_down = Some((now, x, y));
                }
            }
            WM_MOUSEMOVE => {
                if let Some((_, px, py)) = (*ptr).last_down {
                    let x = (lp & 0xffff) as i16 as i32;
                    let y = ((lp >> 16) & 0xffff) as i16 as i32;
                    let dx_max = (GetSystemMetrics(SM_CXDOUBLECLK) / 2).max(4);
                    let dy_max = (GetSystemMetrics(SM_CYDOUBLECLK) / 2).max(4);
                    if (x - px).abs() > dx_max || (y - py).abs() > dy_max {
                        (*ptr).last_down = None;
                    }
                }
            }
            WM_LBUTTONUP => {
                if (*ptr).suppress_lbuttonup {
                    (*ptr).suppress_lbuttonup = false;
                    return 0;
                }
            }
            WM_MOUSEWHEEL => {
                if IsWindowEnabled(hwnd) != 0 {
                    let delta = ((wp >> 16) as i16) as i32;
                    let shift = (wp & 0x0004) != 0 || GetKeyState(VK_SHIFT as i32) < 0;
                    let min = SendMessageW(hwnd, TBM_GETRANGEMIN_MSG, 0, 0) as i32;
                    let max = SendMessageW(hwnd, TBM_GETRANGEMAX_MSG, 0, 0) as i32;
                    let cur = SendMessageW(hwnd, TBM_GETPOS, 0, 0) as i32;
                    let step = if shift {
                        1
                    } else {
                        ((max - min) / 25).clamp(1, 10)
                    };
                    let dir = if delta > 0 {
                        1
                    } else if delta < 0 {
                        -1
                    } else {
                        0
                    };
                    if dir != 0 && max >= min {
                        let next = (cur + dir * step).clamp(min, max);
                        SendMessageW(hwnd, TBM_SETPOS_MSG, 1, next as isize);
                        SendMessageW(
                            (*ptr).parent,
                            WM_HSCROLL,
                            TB_THUMBPOSITION_CODE | ((next as usize) << 16),
                            hwnd as isize,
                        );
                        SendMessageW((*ptr).parent, WM_HSCROLL, TB_ENDTRACK_CODE, hwnd as isize);
                    }
                    return 0;
                }
            }
            WM_NCDESTROY => {
                RemovePropW(hwnd, TRACK_PROP.as_ptr());
                if let Some(f) = orig {
                    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, f as usize as isize);
                }
                drop(Box::from_raw(ptr));
                return if orig.is_some() {
                    CallWindowProcW(orig, hwnd, msg, wp, lp)
                } else {
                    DefWindowProcW(hwnd, msg, wp, lp)
                };
            }
            _ => {}
        }
        CallWindowProcW(orig, hwnd, msg, wp, lp)
    })) {
        Ok(res) => res,
        Err(_) => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

/// Applies Windows 10/11 dark titlebar and rounded corners when supported.
pub unsafe fn apply_dark_chrome(hwnd: HWND) {
    unsafe {
        let dark = 1i32;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&dark as *const i32).cast(),
            4,
        );
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&round as *const _ as *const c_void).cast(),
            4,
        );
    }
}

/// Fills a solid rectangle without allocating a temporary GDI brush.
pub unsafe fn fill_rect(dc: HDC, r: RECT, fill: u32) {
    unsafe {
        let old_bk = SetBkColor(dc, color(fill));
        ExtTextOutW(
            dc,
            0,
            0,
            ETO_OPAQUE,
            &r,
            std::ptr::null(),
            0,
            std::ptr::null(),
        );
        SetBkColor(dc, old_bk);
    }
}

pub unsafe fn rounded_rect(dc: HDC, r: RECT, radius: i32, fill: u32, border: Option<u32>) {
    unsafe {
        let oldb = SelectObject(dc, GetStockObject(DC_BRUSH));
        let old_brush_color = SetDCBrushColor(dc, color(fill));
        let (oldp, old_pen_color) = match border {
            Some(b) => {
                let oldp = SelectObject(dc, GetStockObject(DC_PEN));
                let old_c = SetDCPenColor(dc, color(b));
                (oldp, Some(old_c))
            }
            None => (SelectObject(dc, GetStockObject(NULL_PEN)), None),
        };
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SetDCBrushColor(dc, old_brush_color);
        if let Some(old_c) = old_pen_color {
            SetDCPenColor(dc, old_c);
        }
        SelectObject(dc, oldb);
        SelectObject(dc, oldp);
    }
}

pub unsafe fn draw_focus_ring(dc: HDC, mut r: RECT, radius: i32) {
    unsafe {
        if r.right - r.left < 6 || r.bottom - r.top < 6 {
            return;
        }
        InflateRect(&mut r, -1, -1);
        let oldp = SelectObject(dc, GetStockObject(DC_PEN));
        let old_pen_color = SetDCPenColor(dc, color(TEXT_PRIMARY));
        let oldb = SelectObject(dc, GetStockObject(NULL_BRUSH));
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        InflateRect(&mut r, -1, -1);
        SetDCPenColor(dc, color(BG));
        let inner_r = (radius - 2).max(2);
        RoundRect(dc, r.left, r.top, r.right, r.bottom, inner_r, inner_r);
        SetDCPenColor(dc, old_pen_color);
        SelectObject(dc, oldb);
        SelectObject(dc, oldp);
    }
}

pub unsafe fn draw_text(dc: HDC, mut r: RECT, s: &str, c: u32, flags: u32) {
    unsafe {
        SetTextColor(dc, color(c));
        SetBkMode(dc, TRANSPARENT as i32);
        let mut stack = [0u16; 128];
        let mut len = 0usize;
        let mut overflow = false;
        for u in s.encode_utf16() {
            if len < stack.len() {
                stack[len] = u;
                len += 1;
            } else {
                overflow = true;
                break;
            }
        }
        if !overflow {
            DrawTextW(
                dc,
                stack.as_mut_ptr(),
                len as i32,
                &mut r,
                flags | DT_NOPREFIX,
            );
        } else {
            let mut b = wide(s);
            DrawTextW(
                dc,
                b.as_mut_ptr(),
                b.len() as i32 - 1,
                &mut r,
                flags | DT_NOPREFIX,
            );
        }
    }
}

unsafe fn with_double_buffer(dc: HDC, r: RECT, surface_bg: u32, draw: impl FnOnce(HDC, RECT)) {
    unsafe {
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        if w <= 0 || h <= 0 {
            return;
        }
        let mem = CreateCompatibleDC(dc);
        let bmp = if !mem.is_null() {
            CreateCompatibleBitmap(dc, w, h)
        } else {
            std::ptr::null_mut()
        };
        if !mem.is_null() && !bmp.is_null() {
            let old_bmp = SelectObject(mem, bmp);
            let font = GetCurrentObject(dc, OBJ_FONT as u32);
            let old_font = if !font.is_null() {
                SelectObject(mem, font)
            } else {
                std::ptr::null_mut()
            };
            let local = RECT {
                left: 0,
                top: 0,
                right: w,
                bottom: h,
            };
            fill_rect(mem, local, surface_bg);
            draw(mem, local);
            BitBlt(dc, r.left, r.top, w, h, mem, 0, 0, SRCCOPY);
            if !old_font.is_null() {
                SelectObject(mem, old_font);
            }
            SelectObject(mem, old_bmp);
        } else {
            draw(dc, r);
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
    }
}

/// Draws an owner-draw button from a Win32 DRAWITEMSTRUCT with smooth hover & focus-visible states.
pub unsafe fn draw_button_item(d: &DRAWITEMSTRUCT, title: &str, kind: ButtonKind) {
    unsafe {
        draw_button_item_on(d, title, kind, BG);
    }
}

/// Draws an owner-draw button over a specific background color (avoiding corner halo artifacts inside panels).
pub unsafe fn draw_button_item_on(
    d: &DRAWITEMSTRUCT,
    title: &str,
    kind: ButtonKind,
    surface_bg: u32,
) {
    unsafe {
        let (hover, anim) = button_anim_state(d.hwndItem);
        draw_button_styled_inner(
            d.hDC,
            d.rcItem,
            title,
            kind,
            d.itemState,
            hover,
            anim,
            surface_bg,
        );
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn draw_button_styled_inner(
    dc: HDC,
    r: RECT,
    title: &str,
    kind: ButtonKind,
    state: u32,
    hover: f32,
    anim_enabled: bool,
    surface_bg: u32,
) {
    unsafe {
        let disabled = state & ODS_DISABLED != 0;
        let pressed = state & ODS_SELECTED != 0;
        let eased = if disabled { 0.0 } else { ease_out_cubic(hover) };
        let (fill, border, text_color) = if disabled {
            (BUTTON_DISABLED, PANEL_BORDER, TEXT_MUTED)
        } else {
            match kind {
                ButtonKind::Primary => (
                    if pressed {
                        ACCENT_PRESSED
                    } else {
                        lerp_rgb(ACCENT, ACCENT_HOVER, eased)
                    },
                    if pressed {
                        ACCENT_BORDER
                    } else {
                        lerp_rgb(ACCENT_BORDER, ACCENT_HOVER_BORDER, eased)
                    },
                    TEXT_PRIMARY,
                ),
                ButtonKind::Tab { active: true } => (
                    if pressed {
                        ACCENT_PRESSED
                    } else {
                        lerp_rgb(ACCENT, ACCENT_HOVER, eased * 0.65)
                    },
                    lerp_rgb(ACCENT_BORDER, ACCENT_HOVER_BORDER, eased * 0.65),
                    TEXT_PRIMARY,
                ),
                ButtonKind::Tab { active: false } => (
                    if pressed {
                        BUTTON_PRESSED
                    } else {
                        lerp_rgb(PANEL, TAB_HOVER, eased)
                    },
                    if pressed {
                        BUTTON_HOVER_BORDER
                    } else {
                        lerp_rgb(PANEL_BORDER, TAB_HOVER_BORDER, eased)
                    },
                    lerp_rgb(TEXT_SECONDARY, TEXT_PRIMARY, eased),
                ),
                ButtonKind::Secondary => (
                    if pressed {
                        BUTTON_PRESSED
                    } else {
                        lerp_rgb(EDIT, BUTTON_HOVER, eased)
                    },
                    if pressed {
                        ACCENT_BORDER
                    } else {
                        lerp_rgb(EDIT_BORDER, BUTTON_HOVER_BORDER, eased)
                    },
                    TEXT_PRIMARY,
                ),
            }
        };
        let press_offset = i32::from(pressed && !disabled && anim_enabled);
        with_double_buffer(dc, r, surface_bg, |bdc, br| {
            rounded_rect(bdc, br, 8, fill, Some(border));
            if !disabled {
                match kind {
                    ButtonKind::Tab { active: true } => {
                        let bar = RECT {
                            left: br.left + 8,
                            top: br.bottom - 3,
                            right: br.right - 8,
                            bottom: br.bottom - 1,
                        };
                        fill_rect(bdc, bar, ACCENT_GLOW);
                    }
                    ButtonKind::Tab { active: false } if eased > 0.02 => {
                        let inset = 16 - (eased * 6.0).round() as i32;
                        let bar = RECT {
                            left: (br.left + inset).min(br.right - 2),
                            top: br.bottom - 3,
                            right: (br.right - inset).max(br.left + 2),
                            bottom: br.bottom - 1,
                        };
                        let bar_color = lerp_rgb(TAB_HOVER, ACCENT_BORDER, eased * 0.85);
                        fill_rect(bdc, bar, bar_color);
                    }
                    _ => {}
                }
            }
            let mut text_rect = br;
            text_rect.left += 4;
            text_rect.right -= 4;
            text_rect.top += press_offset;
            text_rect.bottom += press_offset;
            draw_text(
                bdc,
                text_rect,
                title,
                text_color,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if focus_visible(state) {
                draw_focus_ring(bdc, br, 8);
            }
        });
    }
}

/// Draws an owner-draw pill toggle switch (`checked`) with strict monochrome off-track and functional accent on-track.
pub unsafe fn draw_switch_button(d: &DRAWITEMSTRUCT, checked: bool, surface_bg: u32) {
    unsafe {
        let disabled = d.itemState & ODS_DISABLED != 0;
        let pressed = d.itemState & ODS_SELECTED != 0;
        let (hover, anim_enabled) = button_anim_state(d.hwndItem);
        let eased = if disabled { 0.0 } else { ease_out_cubic(hover) };
        let press_offset = i32::from(pressed && !disabled && anim_enabled);
        let track_fill = if disabled {
            BUTTON_DISABLED
        } else if checked {
            lerp_rgb(ACCENT, ACCENT_HOVER, eased)
        } else {
            lerp_rgb(0x2b2b2b, 0x363636, eased)
        };
        let track_border = if disabled {
            PANEL_BORDER
        } else if checked {
            lerp_rgb(ACCENT_BORDER, ACCENT_HOVER_BORDER, eased)
        } else {
            lerp_rgb(EDIT_BORDER, BUTTON_HOVER_BORDER, eased)
        };
        let thumb_fill = if disabled {
            0x4f4f4f
        } else if checked {
            TEXT_PRIMARY
        } else {
            lerp_rgb(0xa8a8a8, 0xd8d8d8, eased)
        };
        let label = if checked { "On" } else { "Off" };
        let text_color = if disabled {
            TEXT_MUTED
        } else if checked {
            TEXT_PRIMARY
        } else {
            TEXT_SECONDARY
        };
        with_double_buffer(d.hDC, d.rcItem, surface_bg, |bdc, br| {
            let h = br.bottom - br.top;
            let track_h = 18.min(h - 4).max(12);
            let track_w = 34;
            let top = (h - track_h) / 2 + press_offset;
            let track = RECT {
                left: br.left + 2,
                top,
                right: br.left + 2 + track_w,
                bottom: top + track_h,
            };
            rounded_rect(bdc, track, track_h, track_fill, Some(track_border));
            let knob_d = (track_h - 4).max(8);
            let knob_x = if checked {
                track.right - knob_d - 2
            } else {
                track.left + 2
            };
            let knob = RECT {
                left: knob_x,
                top: track.top + 2,
                right: knob_x + knob_d,
                bottom: track.top + 2 + knob_d,
            };
            rounded_rect(bdc, knob, knob_d, thumb_fill, None);
            let text_rect = RECT {
                left: track.right + 8,
                top: br.top + press_offset,
                right: br.right - 2,
                bottom: br.bottom + press_offset,
            };
            draw_text(
                bdc,
                text_rect,
                label,
                text_color,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            if focus_visible(d.itemState) {
                draw_focus_ring(bdc, br, 6);
            }
        });
    }
}

/// Draws a single segment inside a unified horizontal segmented control.
pub unsafe fn draw_segmented_button(
    d: &DRAWITEMSTRUCT,
    title: &str,
    active: bool,
    surface_bg: u32,
) {
    unsafe {
        let disabled = d.itemState & ODS_DISABLED != 0;
        let pressed = d.itemState & ODS_SELECTED != 0;
        let (hover, anim_enabled) = button_anim_state(d.hwndItem);
        let eased = if disabled { 0.0 } else { ease_out_cubic(hover) };
        let press_offset = i32::from(pressed && !disabled && anim_enabled);
        let (fill, border, text_color) = if disabled {
            (
                if active { 0x262626 } else { BUTTON_DISABLED },
                PANEL_BORDER,
                TEXT_MUTED,
            )
        } else if active {
            (
                if pressed {
                    ACCENT_PRESSED
                } else {
                    lerp_rgb(ACCENT, ACCENT_HOVER, eased * 0.5)
                },
                ACCENT_BORDER,
                TEXT_PRIMARY,
            )
        } else {
            (
                if pressed {
                    BUTTON_PRESSED
                } else {
                    lerp_rgb(EDIT, BUTTON_HOVER, eased)
                },
                lerp_rgb(EDIT_BORDER, BUTTON_HOVER_BORDER, eased),
                lerp_rgb(TEXT_SECONDARY, TEXT_PRIMARY, eased),
            )
        };
        with_double_buffer(d.hDC, d.rcItem, surface_bg, |bdc, br| {
            rounded_rect(bdc, br, 6, fill, Some(border));
            let text_rect = RECT {
                left: br.left + 3,
                top: br.top + press_offset,
                right: br.right - 3,
                bottom: br.bottom + press_offset,
            };
            draw_text(
                bdc,
                text_rect,
                title,
                text_color,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if focus_visible(d.itemState) {
                draw_focus_ring(bdc, br, 6);
            }
        });
    }
}

/// Draws a compact `24x24` Reset icon button with a crisp GDI vector arrow (zero font/emoji dependency).
pub unsafe fn draw_reset_button(d: &DRAWITEMSTRUCT, modified: bool, surface_bg: u32) {
    unsafe {
        let disabled = d.itemState & ODS_DISABLED != 0;
        let pressed = d.itemState & ODS_SELECTED != 0;
        let (hover, anim_enabled) = button_anim_state(d.hwndItem);
        let eased = if disabled { 0.0 } else { ease_out_cubic(hover) };
        let press_offset = i32::from(pressed && !disabled && anim_enabled);
        let fill = if disabled {
            PANEL
        } else if pressed {
            BUTTON_PRESSED
        } else {
            lerp_rgb(EDIT, BUTTON_HOVER, eased)
        };
        let border = if disabled {
            PANEL_BORDER
        } else if pressed {
            ACCENT_BORDER
        } else if modified {
            lerp_rgb(0x525252, BUTTON_HOVER_BORDER, eased)
        } else {
            lerp_rgb(EDIT_BORDER, BUTTON_HOVER_BORDER, eased)
        };
        let glyph = if disabled {
            0x4c4c4c
        } else if modified {
            lerp_rgb(TEXT_SECONDARY, TEXT_PRIMARY, eased)
        } else {
            TEXT_MUTED
        };
        with_double_buffer(d.hDC, d.rcItem, surface_bg, |bdc, br| {
            rounded_rect(bdc, br, 6, fill, Some(border));
            let cx = (br.left + br.right) / 2;
            let cy = (br.top + br.bottom) / 2 + press_offset;
            let r = ((br.right - br.left).min(br.bottom - br.top) / 4).max(4);
            let oldp = SelectObject(bdc, GetStockObject(DC_PEN));
            let old_c = SetDCPenColor(bdc, color(glyph));
            // Counter-clockwise partial circle from 12 o'clock around to 10 o'clock.
            Arc(
                bdc,
                cx - r,
                cy - r,
                cx + r + 1,
                cy + r + 1,
                cx - r + 1,
                cy - r + 1,
                cx,
                cy - r,
            );
            // Small arrowhead pointing counter-clockwise at top-left.
            let ax = cx - r + 1;
            let ay = cy - r + 1;
            MoveToEx(bdc, ax, ay - 3, std::ptr::null_mut());
            LineTo(bdc, ax, ay + 1);
            LineTo(bdc, ax + 4, ay + 1);
            SetDCPenColor(bdc, old_c);
            SelectObject(bdc, oldp);
            if focus_visible(d.itemState) {
                draw_focus_ring(bdc, br, 6);
            }
        });
    }
}

/// Draws an owner-draw color swatch button (pure swatch, with optional compact label).
pub unsafe fn draw_color_swatch(d: &DRAWITEMSTRUCT, rgb_bytes: [u8; 3], surface_bg: u32) {
    unsafe {
        let disabled = d.itemState & ODS_DISABLED != 0;
        let pressed = d.itemState & ODS_SELECTED != 0;
        let (hover, anim_enabled) = button_anim_state(d.hwndItem);
        let eased = if disabled { 0.0 } else { ease_out_cubic(hover) };
        let border = if disabled {
            PANEL_BORDER
        } else if pressed {
            ACCENT_BORDER
        } else {
            lerp_rgb(SWATCH_BORDER, SWATCH_HOVER_BORDER, eased)
        };
        let press_offset = i32::from(pressed && !disabled && anim_enabled);
        let rgb = (u32::from(rgb_bytes[0]) << 16)
            | (u32::from(rgb_bytes[1]) << 8)
            | u32::from(rgb_bytes[2]);
        with_double_buffer(d.hDC, d.rcItem, surface_bg, |bdc, br| {
            rounded_rect(bdc, br, 7, EDIT, Some(border));
            let mut inner = br;
            inner.left += 3;
            inner.right -= 3;
            inner.top += 3 + press_offset;
            inner.bottom = inner.bottom - 3 + press_offset;
            rounded_rect(bdc, inner, 4, rgb, Some(PANEL_BORDER));
            if focus_visible(d.itemState) {
                draw_focus_ring(bdc, br, 7);
            }
        });
    }
}

/// Measures badge pill width cleanly using active DC font metrics so badges scale at any DPI.
unsafe fn draw_badge_pill(dc: HDC, br: RECT, badge: &str, fill: u32, fg: u32) -> i32 {
    unsafe {
        let mut calc = RECT::default();
        let mut w = wide(badge);
        DrawTextW(
            dc,
            w.as_mut_ptr(),
            w.len() as i32 - 1,
            &mut calc,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        let pill_w = (calc.right - calc.left + 14)
            .max(38)
            .min((br.right - br.left) / 2);
        let pill = RECT {
            left: (br.right - pill_w - 6).max(br.left + 4),
            top: br.top + 3,
            right: br.right - 6,
            bottom: br.bottom - 3,
        };
        rounded_rect(dc, pill, 6, fill, Some(PANEL_BORDER));
        draw_text(dc, pill, badge, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        pill_w + 12
    }
}

/// Draws a dark-themed owner-draw ComboBox (`ODT_COMBOBOX`) for both closed trigger and opened popup list items.
pub unsafe fn draw_combo_item(d: &DRAWITEMSTRUCT) {
    unsafe {
        draw_combo_item_badged(d, None, None);
    }
}

/// Draws a dark-themed owner-draw ComboBox row with optional right-aligned badge and override display title.
pub unsafe fn draw_combo_item_badged(
    d: &DRAWITEMSTRUCT,
    override_title: Option<&str>,
    badge: Option<&str>,
) {
    unsafe {
        if d.CtlType != ODT_COMBOBOX {
            return;
        }
        let disabled = (d.itemState & ODS_DISABLED) != 0;
        let selected = (d.itemState & ODS_SELECTED) != 0;
        let in_edit = (d.itemState & ODS_COMBOBOXEDIT) != 0;
        let fetched = if override_title.is_some() {
            String::new()
        } else if d.itemID != u32::MAX {
            let len = SendMessageW(d.hwndItem, CB_GETLBTEXTLEN, d.itemID as usize, 0);
            if len > 0 && len < 512 {
                let mut buf = vec![0u16; len as usize + 1];
                let got = SendMessageW(
                    d.hwndItem,
                    CB_GETLBTEXT,
                    d.itemID as usize,
                    buf.as_mut_ptr() as isize,
                );
                if got > 0 {
                    String::from_utf16_lossy(&buf[..got as usize])
                } else {
                    String::new()
                }
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        let title = override_title.unwrap_or(&fetched);
        let fill = if disabled {
            BUTTON_DISABLED
        } else if !in_edit && selected {
            ACCENT
        } else if in_edit {
            EDIT
        } else {
            PANEL
        };
        let fg = if disabled { TEXT_MUTED } else { TEXT_PRIMARY };
        fill_rect(d.hDC, d.rcItem, fill);
        let right_pad = if let Some(b) = badge {
            draw_badge_pill(
                d.hDC,
                d.rcItem,
                b,
                if !in_edit && selected {
                    ACCENT_PRESSED
                } else {
                    BG
                },
                if !in_edit && selected {
                    TEXT_PRIMARY
                } else {
                    TEXT_MUTED
                },
            )
        } else {
            8
        };
        let mut text_rect = d.rcItem;
        text_rect.left += 8;
        text_rect.right = (text_rect.right - right_pad).max(text_rect.left + 12);
        draw_text(
            d.hDC,
            text_rect,
            title,
            fg,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if focus_visible(d.itemState) {
            draw_focus_ring(d.hDC, d.rcItem, 4);
        }
    }
}

/// Draws a dark-themed owner-draw Listbox row (`[Factory]`, `[Look]`, `[Default]`, etc.).
pub unsafe fn draw_listbox_row(
    d: &DRAWITEMSTRUCT,
    title: &str,
    badge: Option<&str>,
    is_default: bool,
) {
    unsafe {
        let selected = (d.itemState & ODS_SELECTED) != 0;
        let disabled = (d.itemState & ODS_DISABLED) != 0;
        let fill = if selected { BUTTON_HOVER } else { EDIT };
        with_double_buffer(d.hDC, d.rcItem, EDIT, |bdc, br| {
            fill_rect(bdc, br, fill);
            let badge_w = if let Some(b) = badge {
                let (bg, fg) = if disabled {
                    (PANEL, TEXT_MUTED)
                } else if is_default {
                    (SUCCESS_BG, SUCCESS_TEXT)
                } else if b == "Motion" {
                    (0x193348, 0xa9dfff)
                } else if b == "Look" {
                    (0x352a46, 0xe2caff)
                } else {
                    (PANEL, TEXT_SECONDARY)
                };
                draw_badge_pill(bdc, br, b, bg, fg)
            } else {
                8
            };
            let text_rect = RECT {
                left: br.left + 10,
                top: br.top,
                right: (br.right - badge_w).max(br.left + 20),
                bottom: br.bottom,
            };
            draw_text(
                bdc,
                text_rect,
                title,
                if disabled {
                    TEXT_MUTED
                } else if selected {
                    ACCENT_GLOW
                } else {
                    TEXT_PRIMARY
                },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            if focus_visible(d.itemState) {
                draw_focus_ring(bdc, br, 4);
            }
        });
    }
}

/// Derives a Segoe UI font with custom pixel height and weight from an existing HFONT.
pub unsafe fn derive_font(base: HFONT, height_delta: i32, weight: i32) -> HFONT {
    unsafe {
        let mut lf: LOGFONTW = std::mem::zeroed();
        if !base.is_null()
            && GetObjectW(
                base,
                std::mem::size_of::<LOGFONTW>() as i32,
                (&mut lf as *mut LOGFONTW).cast(),
            ) != 0
        {
            if lf.lfHeight < 0 {
                lf.lfHeight -= height_delta;
            } else if lf.lfHeight > 0 {
                lf.lfHeight += height_delta;
            } else {
                lf.lfHeight = -(14 + height_delta);
            }
            lf.lfWeight = weight;
            lf.lfQuality = CLEARTYPE_QUALITY;
            CreateFontIndirectW(&lf)
        } else {
            std::ptr::null_mut()
        }
    }
}

/// Derives a DPI-matched Consolas monospace font scaled proportionally to `base`.
pub unsafe fn derive_mono_font(base: HFONT) -> HFONT {
    unsafe {
        let mut lf: LOGFONTW = std::mem::zeroed();
        if !base.is_null()
            && GetObjectW(
                base,
                std::mem::size_of::<LOGFONTW>() as i32,
                (&mut lf as *mut LOGFONTW).cast(),
            ) != 0
        {
            lf.lfWeight = FW_NORMAL as i32;
            lf.lfPitchAndFamily = FIXED_PITCH;
            lf.lfQuality = CLEARTYPE_QUALITY;
            lf.lfFaceName = [0; 32];
            for (dst, ch) in lf.lfFaceName.iter_mut().zip("Consolas".encode_utf16()) {
                *dst = ch;
            }
            CreateFontIndirectW(&lf)
        } else {
            CreateFontW(
                -14,
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                0,
                0,
                CLEARTYPE_QUALITY as u32,
                FIXED_PITCH as u32,
                wide("Consolas").as_ptr(),
            )
        }
    }
}

/// Measures single-line text pixel height for `hwnd`'s dialog font (scales cleanly across DPI).
pub unsafe fn font_line_height(hwnd: HWND) -> i32 {
    unsafe {
        let dc = GetDC(hwnd);
        if dc.is_null() {
            return 16;
        }
        let font = SendMessageW(hwnd, WM_GETFONT, 0, 0) as HGDIOBJ;
        let old = if !font.is_null() {
            SelectObject(dc, font)
        } else {
            std::ptr::null_mut()
        };
        let mut rc = RECT::default();
        let mut sample = [b'A' as u16, b'g' as u16, 0];
        DrawTextW(
            dc,
            sample.as_mut_ptr(),
            2,
            &mut rc,
            DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
        );
        if !old.is_null() {
            SelectObject(dc, old);
        }
        ReleaseDC(hwnd, dc);
        (rc.bottom - rc.top).max(12)
    }
}

/// Clamps `hwnd` dimensions to the nearest monitor's taskbar-free work area and centers it cleanly.
pub unsafe fn clamp_to_monitor_work_area(hwnd: HWND, margin: i32) {
    unsafe {
        if hwnd.is_null() {
            return;
        }
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr) == 0 {
            return;
        }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..std::mem::zeroed()
        };
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return;
        }
        let work = mi.rcWork;
        let max_w = (work.right - work.left - margin * 2).max(240);
        let max_h = (work.bottom - work.top - margin * 2).max(200);
        let cur_w = wr.right - wr.left;
        let cur_h = wr.bottom - wr.top;
        let new_w = cur_w.min(max_w);
        let new_h = cur_h.min(max_h);
        let new_x = (work.left + ((work.right - work.left) - new_w) / 2)
            .clamp(work.left, (work.right - new_w).max(work.left));
        let new_y = (work.top + ((work.bottom - work.top) - new_h) / 2)
            .clamp(work.top, (work.bottom - new_h).max(work.top));
        if new_w != cur_w || new_h != cur_h || wr.left != new_x || wr.top != new_y {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                new_x,
                new_y,
                new_w,
                new_h,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
}

/// True when `hwnd` is a Win32 `Edit` control.
pub unsafe fn is_edit_control(hwnd: HWND) -> bool {
    unsafe {
        if hwnd.is_null() {
            return false;
        }
        let mut cls = [0u16; 32];
        let n = GetClassNameW(hwnd, cls.as_mut_ptr(), cls.len() as i32);
        n > 0 && String::from_utf16_lossy(&cls[..n as usize]).eq_ignore_ascii_case("Edit")
    }
}

/// Ends a dialog launched either via `run_modal_dialog` or `DialogBoxIndirectParamW`.
pub unsafe fn end_modal_dialog(hwnd: HWND, code: isize) {
    unsafe {
        let ptr = GetPropW(hwnd, MODAL_PROP.as_ptr()) as *mut Option<isize>;
        if !ptr.is_null() {
            *ptr = Some(code);
            PostMessageW(hwnd, WM_NULL, 0, 0);
        } else {
            EndDialog(hwnd, code);
        }
    }
}

/// Runs a modal Win32 dialog with custom message pre-filtering (shortcuts/APG arrows) and safe owner Z-order restoration.
pub unsafe fn run_modal_dialog(
    template: &[u32],
    owner: HWND,
    proc: DLGPROC,
    param: isize,
    clamp_margin: Option<i32>,
    mut on_msg: impl FnMut(HWND, &MSG) -> bool,
) -> Result<isize, u32> {
    unsafe {
        let mut result: Option<isize> = None;
        let dlg = CreateDialogIndirectParamW(
            GetModuleHandleW(std::ptr::null()),
            template.as_ptr().cast(),
            owner,
            proc,
            param,
        );
        if dlg.is_null() {
            return Err(GetLastError());
        }
        struct ModalGuard {
            dlg: HWND,
            owner: HWND,
            re_enable_owner: bool,
        }
        impl Drop for ModalGuard {
            fn drop(&mut self) {
                unsafe {
                    if self.re_enable_owner && !self.owner.is_null() && IsWindow(self.owner) != 0 {
                        EnableWindow(self.owner, 1);
                    }
                    if !self.dlg.is_null() && IsWindow(self.dlg) != 0 {
                        RemovePropW(self.dlg, MODAL_PROP.as_ptr());
                        DestroyWindow(self.dlg);
                    }
                    if self.re_enable_owner && !self.owner.is_null() && IsWindow(self.owner) != 0 {
                        SetActiveWindow(self.owner);
                    }
                }
            }
        }
        let re_enable_owner = !owner.is_null() && IsWindowEnabled(owner) != 0;
        if re_enable_owner {
            EnableWindow(owner, 0);
        }
        let _guard = ModalGuard {
            dlg,
            owner,
            re_enable_owner,
        };
        SetPropW(
            dlg,
            MODAL_PROP.as_ptr(),
            (&mut result as *mut Option<isize>).cast(),
        );
        if let Some(margin) = clamp_margin {
            clamp_to_monitor_work_area(dlg, margin);
        }
        ShowWindow(dlg, SW_SHOW);
        UpdateWindow(dlg);
        let mut msg = MSG::default();
        while result.is_none() && IsWindow(dlg) != 0 {
            let ret = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
            if ret <= 0 {
                if ret == 0 {
                    PostQuitMessage(msg.wParam as i32);
                }
                break;
            }
            if msg.hwnd == dlg && msg.message == WM_NULL {
                continue;
            }
            if on_msg(dlg, &msg) {
                continue;
            }
            if IsDialogMessageW(dlg, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(result.unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_neutral(c: u32) -> bool {
        let r = (c >> 16) & 0xff;
        let g = (c >> 8) & 0xff;
        let b = c & 0xff;
        r == g && g == b
    }

    #[test]
    fn neutral_palette_is_strictly_achromatic_r_equals_g_equals_b() {
        for c in [
            BG,
            PANEL,
            PANEL_BORDER,
            VIEWPORT_BORDER,
            EDIT,
            EDIT_BORDER,
            BUTTON_HOVER,
            BUTTON_HOVER_BORDER,
            BUTTON_PRESSED,
            BUTTON_DISABLED,
            TAB_HOVER,
            TAB_HOVER_BORDER,
            SWATCH_BORDER,
            SWATCH_HOVER_BORDER,
            TRACK_CHANNEL,
            TRACK_BORDER,
            TRACK_THUMB,
            TRACK_THUMB_HOVER,
            TRACK_THUMB_DISABLED,
            TEXT_PRIMARY,
            TEXT_SECONDARY,
            TEXT_MUTED,
        ] {
            assert!(is_neutral(c), "non-monochrome neutral color: {c:#08x}");
        }
    }

    #[test]
    fn rgb_converts_to_win32_bgr_colorref() {
        assert_eq!(color(0x121212), 0x0012_1212);
        assert_eq!(color(0x2d6da8), 0x00a8_6d2d);
        assert_eq!(color(0xffffff), 0x00ff_ffff);
        assert_eq!(color(0x000000), 0x0000_0000);
    }

    #[test]
    fn double_click_detector_honors_time_and_radius() {
        assert!(is_double_click_within(
            Some((1000, 40, 12)),
            1250,
            42,
            13,
            500,
            4,
            4
        ));
        assert!(!is_double_click_within(
            Some((1000, 40, 12)),
            1600,
            40,
            12,
            500,
            4,
            4
        ));
        assert!(!is_double_click_within(
            Some((1000, 40, 12)),
            1100,
            50,
            12,
            500,
            4,
            4
        ));
        assert!(!is_double_click_within(None, 1100, 40, 12, 500, 4, 4));
    }

    #[test]
    fn ease_out_cubic_is_monotonic_and_clamped() {
        assert_eq!(ease_out_cubic(-1.0), 0.0);
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert!(ease_out_cubic(0.5) > 0.5);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(2.0), 1.0);
    }

    #[test]
    fn lerp_rgb_interpolates_channels_cleanly() {
        assert_eq!(lerp_rgb(0x000000, 0xffffff, 0.0), 0x000000);
        assert_eq!(lerp_rgb(0x000000, 0xffffff, 1.0), 0xffffff);
        assert_eq!(lerp_rgb(0x102030, 0x304050, 0.5), 0x203040);
    }

    #[test]
    fn step_hover_respects_reduced_motion_and_converges() {
        assert_eq!(step_hover(0.0, true, true), (1.0, false));
        assert_eq!(step_hover(1.0, false, true), (0.0, false));
        let mut p = 0.0;
        let mut steps = 0;
        loop {
            let (next, cont) = step_hover(p, true, false);
            p = next;
            steps += 1;
            if !cont {
                break;
            }
        }
        assert_eq!(p, 1.0);
        assert!((5..=10).contains(&steps));
    }

    #[test]
    fn focus_visible_honors_nofocusrect_and_disabled() {
        assert!(focus_visible(ODS_FOCUS));
        assert!(!focus_visible(ODS_FOCUS | ODS_NOFOCUSRECT));
        assert!(!focus_visible(ODS_FOCUS | ODS_DISABLED));
        assert!(!focus_visible(0));
    }

    #[test]
    fn offscreen_gdi_renders_double_buffered_controls_switches_segments_reset_and_long_text() {
        struct DibCanvas {
            dc: HDC,
            bitmap: HBITMAP,
            old: HGDIOBJ,
            bits: *mut u8,
            len: usize,
        }
        impl Drop for DibCanvas {
            fn drop(&mut self) {
                unsafe {
                    if !self.old.is_null() {
                        SelectObject(self.dc, self.old);
                    }
                    if !self.bitmap.is_null() {
                        DeleteObject(self.bitmap);
                    }
                    if !self.dc.is_null() {
                        DeleteDC(self.dc);
                    }
                }
            }
        }
        let (w, h) = (180i32, 36i32);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            bmiColors: [RGBQUAD::default(); 1],
        };
        let canvas = unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            assert!(!dc.is_null());
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(
                dc,
                &info,
                DIB_RGB_COLORS,
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            assert!(!bitmap.is_null() && !bits.is_null());
            let old = SelectObject(dc, bitmap);
            DibCanvas {
                dc,
                bitmap,
                old,
                bits: bits.cast(),
                len: (w * h * 4) as usize,
            }
        };
        let rect = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        let long_label = format!("Привет {}", "x".repeat(140));
        unsafe {
            draw_button_styled_inner(
                canvas.dc,
                rect,
                "Apply",
                ButtonKind::Primary,
                ODS_FOCUS,
                0.75,
                true,
                BG,
            );
            draw_button_styled_inner(
                canvas.dc,
                rect,
                "Active Tab",
                ButtonKind::Tab { active: true },
                0,
                0.5,
                true,
                BG,
            );
            draw_button_styled_inner(
                canvas.dc,
                rect,
                "Hover Tab",
                ButtonKind::Tab { active: false },
                ODS_SELECTED,
                0.8,
                true,
                BG,
            );
            let item = DRAWITEMSTRUCT {
                CtlType: 0,
                CtlID: 300,
                itemID: 0,
                itemAction: 0,
                itemState: ODS_FOCUS,
                hwndItem: std::ptr::null_mut(),
                hDC: canvas.dc,
                rcItem: rect,
                itemData: 0,
            };
            draw_color_swatch(&item, [0xff, 0xff, 0xff], PANEL);
            draw_switch_button(&item, true, PANEL);
            draw_switch_button(&item, false, PANEL);
            draw_segmented_button(&item, &long_label, true, PANEL);
            draw_reset_button(
                &DRAWITEMSTRUCT {
                    rcItem: RECT {
                        left: 0,
                        top: 0,
                        right: 24,
                        bottom: 24,
                    },
                    ..item
                },
                true,
                PANEL,
            );
            draw_listbox_row(&item, "Minimal HUD", Some("Look"), true);
            draw_combo_item_badged(
                &DRAWITEMSTRUCT {
                    CtlType: ODT_COMBOBOX,
                    itemState: ODS_COMBOBOXEDIT | ODS_FOCUS,
                    ..item
                },
                Some(&long_label),
                Some("Custom (12)"),
            );
            draw_combo_item_badged(
                &DRAWITEMSTRUCT {
                    CtlType: ODT_COMBOBOX,
                    itemState: ODS_SELECTED,
                    ..item
                },
                Some("Minimal HUD"),
                Some("Look"),
            );
            draw_button_styled_inner(
                canvas.dc,
                RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                },
                "Zero",
                ButtonKind::Secondary,
                0,
                0.0,
                false,
                BG,
            );
            GdiFlush();
            let pixels = std::slice::from_raw_parts(canvas.bits, canvas.len);
            assert!(pixels.iter().any(|&byte| byte != 0));
        }
    }

    #[test]
    fn real_win32_trackbar_double_click_resets_without_post_release_hscroll_and_preserves_edit_dblclick()
     {
        use windows_sys::Win32::{
            System::LibraryLoader::GetModuleHandleW,
            UI::Controls::{ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx},
        };
        const RESET_MSG: u32 = WM_APP + 50;
        const ENTER_MSG: u32 = WM_APP + 51;
        #[derive(Default)]
        struct Counters {
            resets: usize,
            enters: usize,
            hscrolls_after_reset: usize,
            orig_proc: WNDPROC,
        }
        unsafe extern "system" fn parent_proc(
            hwnd: HWND,
            msg: u32,
            wp: WPARAM,
            lp: LPARAM,
        ) -> LRESULT {
            unsafe {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Counters;
                if ptr.is_null() {
                    return DefWindowProcW(hwnd, msg, wp, lp);
                }
                match msg {
                    RESET_MSG => {
                        (*ptr).resets += 1;
                        (*ptr).hscrolls_after_reset = 0;
                        return 0;
                    }
                    ENTER_MSG => {
                        (*ptr).enters += 1;
                        return 0;
                    }
                    WM_HSCROLL if (*ptr).resets > 0 => {
                        (*ptr).hscrolls_after_reset += 1;
                    }
                    _ => {}
                }
                CallWindowProcW((*ptr).orig_proc, hwnd, msg, wp, lp)
            }
        }
        unsafe {
            let icc = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            };
            InitCommonControlsEx(&icc);
            let mut counters = Counters::default();
            let hinst = GetModuleHandleW(std::ptr::null());
            let parent = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                wide("GlitchTraceTestHost").as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                400,
                200,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            );
            assert!(!parent.is_null());
            SetWindowLongPtrW(
                parent,
                GWLP_USERDATA,
                (&mut counters as *mut Counters) as isize,
            );
            let prev = SetWindowLongPtrW(
                parent,
                GWLP_WNDPROC,
                parent_proc as *const () as usize as isize,
            );
            counters.orig_proc = Some(std::mem::transmute::<
                isize,
                unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
            >(prev));

            let trk = CreateWindowExW(
                0,
                wide("msctls_trackbar32").as_ptr(),
                wide("").as_ptr(),
                WS_CHILD | WS_VISIBLE,
                10,
                10,
                200,
                25,
                parent,
                300usize as _,
                hinst,
                std::ptr::null(),
            );
            assert!(!trk.is_null());
            attach_trackbar_double_click(trk, parent, 300, RESET_MSG);
            let tip = create_tooltip(parent);
            add_tooltip(tip, trk, "Double-click slider to reset");

            let edit = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                wide("12.5").as_ptr(),
                WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
                220,
                10,
                80,
                24,
                parent,
                400usize as _,
                hinst,
                std::ptr::null(),
            );
            assert!(!edit.is_null());
            attach_edit_enhancements(edit, parent, 400, ENTER_MSG);

            let pt = (15isize & 0xffff) | ((12isize & 0xffff) << 16);
            SendMessageW(trk, WM_LBUTTONDOWN, 1, pt);
            SendMessageW(trk, WM_LBUTTONUP, 0, pt);
            // Second click within double-click time triggers reset even without CS_DBLCLKS.
            SendMessageW(trk, WM_LBUTTONDOWN, 1, pt);
            SendMessageW(trk, WM_LBUTTONUP, 0, pt);
            assert_eq!(counters.resets, 1);
            assert_eq!(counters.hscrolls_after_reset, 0);

            // Explicit WM_LBUTTONDBLCLK also resets cleanly without emitting post-reset WM_HSCROLL.
            SendMessageW(trk, WM_LBUTTONDBLCLK, 1, pt);
            SendMessageW(trk, WM_LBUTTONUP, 0, pt);
            assert_eq!(counters.resets, 2);
            assert_eq!(counters.hscrolls_after_reset, 0);

            let mut probe = MSG {
                hwnd: edit,
                message: WM_KEYDOWN,
                wParam: VK_RETURN as usize,
                lParam: 0,
                time: 0,
                pt: POINT::default(),
            };
            let code = SendMessageW(
                edit,
                WM_GETDLGCODE,
                VK_RETURN as usize,
                (&mut probe as *mut MSG) as isize,
            );
            assert_ne!(code & DLGC_WANTMESSAGE as isize, 0);
            SendMessageW(edit, WM_KEYDOWN, VK_RETURN as usize, 0);
            assert_eq!(counters.enters, 1);

            // Double-click inside paired numeric edit stays normal text selection, never triggers reset/enter.
            SendMessageW(edit, WM_LBUTTONDBLCLK, 1, pt);
            assert_eq!(counters.resets, 2);
            assert_eq!(counters.enters, 1);

            // Drag move away clears pending double-click window so releasing and clicking elsewhere does not reset.
            let far_pt = (150isize & 0xffff) | ((12isize & 0xffff) << 16);
            SendMessageW(trk, WM_LBUTTONDOWN, 1, pt);
            SendMessageW(trk, WM_MOUSEMOVE, 1, far_pt);
            SendMessageW(trk, WM_LBUTTONUP, 0, far_pt);
            SendMessageW(trk, WM_LBUTTONDOWN, 1, far_pt);
            SendMessageW(trk, WM_LBUTTONUP, 0, far_pt);
            assert_eq!(counters.resets, 2);

            // Ctrl+Click resets immediately via MK_CONTROL without emitting post-reset WM_HSCROLL.
            SendMessageW(trk, WM_LBUTTONDOWN, 0x0008 | 1, pt);
            SendMessageW(trk, WM_LBUTTONUP, 0, pt);
            assert_eq!(counters.resets, 3);
            assert_eq!(counters.hscrolls_after_reset, 0);

            // Mouse wheel + Shift fine-adjust step deterministically within trackbar range.
            SendMessageW(trk, WM_USER + 7, 0, 0); // TBM_SETRANGEMIN = 0
            SendMessageW(trk, WM_USER + 8, 1, 100); // TBM_SETRANGEMAX = 100
            SendMessageW(trk, TBM_SETPOS_MSG, 1, 50);
            SendMessageW(trk, WM_MOUSEWHEEL, (120i16 as u16 as usize) << 16, 0);
            assert_eq!(SendMessageW(trk, TBM_GETPOS, 0, 0), 54);
            SendMessageW(
                trk,
                WM_MOUSEWHEEL,
                ((-120i16 as u16 as usize) << 16) | 0x0004, // MK_SHIFT -> fine 1-tick step
                0,
            );
            assert_eq!(SendMessageW(trk, TBM_GETPOS, 0, 0), 53);

            if !tip.is_null() {
                DestroyWindow(tip);
            }
            DestroyWindow(parent);
        }
    }

    #[test]
    fn wcag_aa_contrast_and_paint_cache_lifecycle_hold() {
        fn channel_lin(c: u8) -> f64 {
            let s = f64::from(c) / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        fn rel_lum(rgb: u32) -> f64 {
            let r = channel_lin(((rgb >> 16) & 0xff) as u8);
            let g = channel_lin(((rgb >> 8) & 0xff) as u8);
            let b = channel_lin((rgb & 0xff) as u8);
            0.2126 * r + 0.7152 * g + 0.0722 * b
        }
        fn contrast(a: u32, b: u32) -> f64 {
            let la = rel_lum(a);
            let lb = rel_lum(b);
            (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
        }

        // WCAG 2.2 AA text contrast >= 4.5:1 across all text and accent surfaces.
        for (name, fg, bg) in [
            ("TEXT_PRIMARY/BG", TEXT_PRIMARY, BG),
            ("TEXT_PRIMARY/PANEL", TEXT_PRIMARY, PANEL),
            ("TEXT_PRIMARY/EDIT", TEXT_PRIMARY, EDIT),
            ("TEXT_PRIMARY/ACCENT", TEXT_PRIMARY, ACCENT),
            ("TEXT_PRIMARY/ACCENT_HOVER", TEXT_PRIMARY, ACCENT_HOVER),
            ("TEXT_PRIMARY/ACCENT_PRESSED", TEXT_PRIMARY, ACCENT_PRESSED),
            ("TEXT_SECONDARY/PANEL", TEXT_SECONDARY, PANEL),
            ("TEXT_MUTED/BG", TEXT_MUTED, BG),
            ("TEXT_MUTED/PANEL", TEXT_MUTED, PANEL),
            ("TEXT_MUTED/EDIT", TEXT_MUTED, EDIT),
            ("TEXT_MUTED/BUTTON_HOVER", TEXT_MUTED, BUTTON_HOVER),
            ("ERROR_TEXT/ERROR_BG", ERROR_TEXT, ERROR_BG),
            ("SUCCESS_TEXT/SUCCESS_BG", SUCCESS_TEXT, SUCCESS_BG),
            ("EXTENDED_FILL/PANEL", EXTENDED_FILL, PANEL),
        ] {
            let cr = contrast(fg, bg);
            assert!(cr >= 4.5, "{name} contrast {cr:.2}:1 < 4.5:1");
        }

        // WCAG 2.2 SC 1.4.11 & 2.4.13 non-text control & focus indicator contrast >= 3.0:1.
        for (name, a, b) in [
            ("EDIT_BORDER/PANEL", EDIT_BORDER, PANEL),
            ("TRACK_BORDER/PANEL", TRACK_BORDER, PANEL),
            ("TAB_HOVER_BORDER/PANEL", TAB_HOVER_BORDER, PANEL),
            ("BUTTON_HOVER_BORDER/PANEL", BUTTON_HOVER_BORDER, PANEL),
            ("SWATCH_BORDER/PANEL", SWATCH_BORDER, PANEL),
            ("FOCUS_OUTER/ACCENT_HOVER", TEXT_PRIMARY, ACCENT_HOVER),
            ("FOCUS_OUTER/EDIT", TEXT_PRIMARY, EDIT),
            ("FOCUS_INNER/WHITE", BG, 0xffffff),
        ] {
            let cr = contrast(a, b);
            assert!(cr >= 3.0, "{name} non-text contrast {cr:.2}:1 < 3.0:1");
        }

        // PaintCache resizes cleanly and releases GDI handles on drop.
        unsafe {
            let dc = GetDC(std::ptr::null_mut());
            assert!(!dc.is_null());
            {
                let mut cache = PaintCache::default();
                let mem1 = cache.begin(dc, 120, 80);
                assert!(mem1.is_some());
                let mem2 = cache.begin(dc, 120, 80);
                assert_eq!(mem1, mem2);
                let mem3 = cache.begin(dc, 240, 140);
                assert!(mem3.is_some());
                assert_eq!(cache.w, 240);
                assert_eq!(cache.h, 140);
            }
            ReleaseDC(std::ptr::null_mut(), dc);
        }
        assert!(window_dpi(std::ptr::null_mut()) >= 72);
    }
}
