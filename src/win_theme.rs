//! Shared native Win32 dark-theme palette, window chrome, and owner-draw helpers.
use std::ffi::c_void;
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    UI::Controls::{ODS_DISABLED, ODS_FOCUS, ODS_SELECTED},
};

pub const BG: u32 = 0x15181d;
pub const PANEL: u32 = 0x1e222a;
pub const PANEL_BORDER: u32 = 0x2f3643;
pub const VIEWPORT_BORDER: u32 = 0x3b4454;
pub const EDIT: u32 = 0x262b35;
pub const EDIT_BORDER: u32 = 0x3b4454;
pub const BUTTON_PRESSED: u32 = 0x384354;
pub const BUTTON_DISABLED: u32 = 0x1b1f27;
pub const ACCENT: u32 = 0x2d6da8;
pub const ACCENT_PRESSED: u32 = 0x235687;
pub const ACCENT_BORDER: u32 = 0x4f95d6;
pub const TEXT_PRIMARY: u32 = 0xeef2f7;
pub const TEXT_SECONDARY: u32 = 0xc6cfd9;
pub const TEXT_MUTED: u32 = 0x8b97a6;
pub const ERROR_BG: u32 = 0x361f24;
pub const ERROR_BORDER: u32 = 0x8c3c48;
pub const ERROR_TEXT: u32 = 0xffb8c2;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Tab { active: bool },
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Converts 0xRRGGBB to Win32 COLORREF (0x00BBGGRR).
pub const fn color(rgb: u32) -> u32 {
    ((rgb & 0xff) << 16) | (rgb & 0xff00) | ((rgb >> 16) & 0xff)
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

pub unsafe fn rounded_rect(dc: HDC, r: RECT, radius: i32, fill: u32, border: Option<u32>) {
    unsafe {
        let brush = CreateSolidBrush(color(fill));
        let pen = match border {
            Some(b) => CreatePen(PS_SOLID, 1, color(b)),
            None => std::ptr::null_mut(),
        };
        let oldb = SelectObject(dc, brush);
        let oldp = if pen.is_null() {
            SelectObject(dc, GetStockObject(NULL_PEN))
        } else {
            SelectObject(dc, pen)
        };
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, oldb);
        SelectObject(dc, oldp);
        DeleteObject(brush);
        if !pen.is_null() {
            DeleteObject(pen);
        }
    }
}

pub unsafe fn draw_focus_ring(dc: HDC, mut r: RECT, radius: i32) {
    unsafe {
        InflateRect(&mut r, -1, -1);
        let pen = CreatePen(PS_SOLID, 1, color(ACCENT_BORDER));
        let oldp = SelectObject(dc, pen);
        let oldb = SelectObject(dc, GetStockObject(NULL_BRUSH));
        RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(dc, oldb);
        SelectObject(dc, oldp);
        DeleteObject(pen);
    }
}

pub unsafe fn draw_text(dc: HDC, mut r: RECT, s: &str, c: u32, flags: u32) {
    unsafe {
        SetTextColor(dc, color(c));
        SetBkMode(dc, TRANSPARENT as i32);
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

pub unsafe fn draw_button(dc: HDC, r: RECT, title: &str, kind: ButtonKind, state: u32) {
    unsafe {
        let disabled = state & ODS_DISABLED != 0;
        let pressed = state & ODS_SELECTED != 0;
        let focused = state & ODS_FOCUS != 0;
        let (fill, border, text_color) = if disabled {
            (BUTTON_DISABLED, PANEL_BORDER, TEXT_MUTED)
        } else {
            match kind {
                ButtonKind::Primary => (
                    if pressed { ACCENT_PRESSED } else { ACCENT },
                    ACCENT_BORDER,
                    TEXT_PRIMARY,
                ),
                ButtonKind::Tab { active: true } => (
                    if pressed { ACCENT_PRESSED } else { ACCENT },
                    ACCENT_BORDER,
                    TEXT_PRIMARY,
                ),
                ButtonKind::Tab { active: false } => (
                    if pressed { BUTTON_PRESSED } else { PANEL },
                    PANEL_BORDER,
                    TEXT_SECONDARY,
                ),
                ButtonKind::Secondary => (
                    if pressed { BUTTON_PRESSED } else { EDIT },
                    EDIT_BORDER,
                    TEXT_PRIMARY,
                ),
            }
        };
        rounded_rect(dc, r, 10, fill, Some(border));
        if matches!(kind, ButtonKind::Tab { active: true }) && !disabled {
            let bar = RECT {
                left: r.left + 10,
                top: r.bottom - 3,
                right: r.right - 10,
                bottom: r.bottom - 1,
            };
            let brush = CreateSolidBrush(color(0x7cc0fa));
            FillRect(dc, &bar, brush);
            DeleteObject(brush);
        }
        draw_text(
            dc,
            r,
            title,
            text_color,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        if focused && !disabled {
            draw_focus_ring(dc, r, 10);
        }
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
}
