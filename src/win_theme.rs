//! Shared native Win32 dark-theme palette, window chrome, hover animations, and owner-draw helpers.
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::atomic::{AtomicUsize, Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    UI::{
        Controls::{
            DRAWITEMSTRUCT, ODS_DISABLED, ODS_FOCUS, ODS_NOFOCUSRECT, ODS_SELECTED, WM_MOUSELEAVE,
        },
        Input::KeyboardAndMouse::{IsWindowEnabled, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent},
        WindowsAndMessaging::*,
    },
};

pub const BG: u32 = 0x15181d;
pub const PANEL: u32 = 0x1e222a;
pub const PANEL_BORDER: u32 = 0x2f3643;
pub const VIEWPORT_BORDER: u32 = 0x3b4454;
pub const EDIT: u32 = 0x262b35;
pub const EDIT_BORDER: u32 = 0x3b4454;
pub const BUTTON_HOVER: u32 = 0x303744;
pub const BUTTON_HOVER_BORDER: u32 = 0x526075;
pub const BUTTON_PRESSED: u32 = 0x384354;
pub const BUTTON_DISABLED: u32 = 0x1b1f27;
pub const TAB_HOVER: u32 = 0x262c37;
pub const TAB_HOVER_BORDER: u32 = 0x455063;
pub const ACCENT: u32 = 0x2d6da8;
pub const ACCENT_HOVER: u32 = 0x387ec0;
pub const ACCENT_PRESSED: u32 = 0x235687;
pub const ACCENT_BORDER: u32 = 0x4f95d6;
pub const ACCENT_HOVER_BORDER: u32 = 0x6ab0ef;
pub const ACCENT_GLOW: u32 = 0x7cc0fa;
pub const TEXT_PRIMARY: u32 = 0xeef2f7;
pub const TEXT_SECONDARY: u32 = 0xc6cfd9;
pub const TEXT_MUTED: u32 = 0x8b97a6;
pub const ERROR_BG: u32 = 0x361f24;
pub const ERROR_BORDER: u32 = 0x8c3c48;
pub const ERROR_TEXT: u32 = 0xffb8c2;

const HOVER_TIMER_ID: usize = 0x4754_0001;
const HOVER_FRAME_MS: u32 = 16;

// UTF-16 null-terminated property name "GlitchTrace.HoverAnim" (zero heap alloc per message).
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

static HAND_CURSOR: AtomicUsize = AtomicUsize::new(0);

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
        InflateRect(&mut r, -1, -1);
        let oldp = SelectObject(dc, GetStockObject(DC_PEN));
        let old_pen_color = SetDCPenColor(dc, color(ACCENT_GLOW));
        let oldb = SelectObject(dc, GetStockObject(NULL_BRUSH));
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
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
        let (hover, anim) = button_anim_state(d.hwndItem);
        draw_button_styled_inner(d.hDC, d.rcItem, title, kind, d.itemState, hover, anim, BG);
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
            rounded_rect(bdc, br, 10, fill, Some(border));
            if !disabled {
                match kind {
                    ButtonKind::Tab { active: true } => {
                        let bar = RECT {
                            left: br.left + 10,
                            top: br.bottom - 3,
                            right: br.right - 10,
                            bottom: br.bottom - 1,
                        };
                        fill_rect(bdc, bar, ACCENT_GLOW);
                    }
                    ButtonKind::Tab { active: false } if eased > 0.02 => {
                        let inset = 18 - (eased * 6.0).round() as i32;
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
            text_rect.top += press_offset;
            text_rect.bottom += press_offset;
            draw_text(
                bdc,
                text_rect,
                title,
                text_color,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            if focus_visible(state) {
                draw_focus_ring(bdc, br, 10);
            }
        });
    }
}

/// Draws an owner-draw color swatch button with smooth hover transitions, tactile press feedback, and focus-visible ring.
pub unsafe fn draw_color_button(d: &DRAWITEMSTRUCT, title: &str, rgb_bytes: [u8; 3]) {
    unsafe {
        let disabled = d.itemState & ODS_DISABLED != 0;
        let pressed = d.itemState & ODS_SELECTED != 0;
        let (hover, anim_enabled) = button_anim_state(d.hwndItem);
        let eased = if disabled { 0.0 } else { ease_out_cubic(hover) };
        let fill = if disabled {
            BUTTON_DISABLED
        } else if pressed {
            BUTTON_PRESSED
        } else {
            lerp_rgb(EDIT, BUTTON_HOVER, eased)
        };
        let border = if disabled {
            PANEL_BORDER
        } else if pressed {
            ACCENT_BORDER
        } else {
            lerp_rgb(EDIT_BORDER, BUTTON_HOVER_BORDER, eased)
        };
        let swatch_border = if disabled {
            PANEL_BORDER
        } else {
            lerp_rgb(0x6b7788, 0xa9b8cc, eased)
        };
        let press_offset = i32::from(pressed && !disabled && anim_enabled);
        let rgb = (u32::from(rgb_bytes[0]) << 16)
            | (u32::from(rgb_bytes[1]) << 8)
            | u32::from(rgb_bytes[2]);
        with_double_buffer(d.hDC, d.rcItem, PANEL, |bdc, br| {
            rounded_rect(bdc, br, 8, fill, Some(border));
            let mut sw = br;
            sw.left += 8;
            sw.right = sw.left + 24;
            sw.top += 5 + press_offset;
            sw.bottom = sw.bottom - 5 + press_offset;
            rounded_rect(bdc, sw, 4, rgb, Some(swatch_border));
            let mut text_rect = br;
            text_rect.left = sw.right + 6;
            text_rect.top += press_offset;
            text_rect.bottom += press_offset;
            draw_text(
                bdc,
                text_rect,
                title,
                if disabled { TEXT_MUTED } else { TEXT_PRIMARY },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            if focus_visible(d.itemState) {
                draw_focus_ring(bdc, br, 8);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_converts_to_win32_bgr_colorref() {
        assert_eq!(color(0x15181d), 0x001d_1815);
        assert_eq!(color(0x2d6da8), 0x00a8_6d2d);
        assert_eq!(color(0xffffff), 0x00ff_ffff);
        assert_eq!(color(0x000000), 0x0000_0000);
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
    fn offscreen_gdi_renders_double_buffered_buttons_tabs_swatches_and_long_text() {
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
            draw_color_button(&item, &long_label, [0x4f, 0x95, 0xd6]);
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
}
