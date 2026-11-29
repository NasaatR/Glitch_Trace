//! Windows-owned text input, template chip editor, inline validation, and Unicode rasterization. No AE/project APIs.
use crate::core::{Box2, LabelRaster};
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
};
type H = *mut c_void;

const TEMPLATE_CHIPS: [&str; 13] = [
    "{index}",
    "{x}",
    "{y}",
    "{cx}",
    "{cy}",
    "{width}",
    "{height}",
    "{area}",
    "{speed:1}",
    "{vx:1}",
    "{vy:1}",
    "{frame}",
    "{time:2}",
];
const ID_CHIP_BASE: usize = 200;

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}
#[repr(C)]
struct BitmapInfo {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    bit_count: u16,
    compression: u32,
    image_size: u32,
    xppm: i32,
    yppm: i32,
    used: u32,
    important: u32,
    colors: [u32; 1],
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: H) -> H;
    fn DeleteDC(dc: H) -> i32;
    fn DeleteObject(object: H) -> i32;
    fn SelectObject(dc: H, object: H) -> H;
    fn CreateFontW(
        height: i32,
        width: i32,
        angle: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strikeout: u32,
        charset: u32,
        output: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        name: *const u16,
    ) -> H;
    fn CreateDIBSection(
        dc: H,
        info: *const BitmapInfo,
        usage: u32,
        bits: *mut *mut c_void,
        section: H,
        offset: u32,
    ) -> H;
    fn SetTextColor(dc: H, color: u32) -> u32;
    fn SetBkMode(dc: H, mode: i32) -> i32;
    fn GdiFlush() -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn DrawTextW(dc: H, text: *const u16, length: i32, rect: *mut Rect, format: u32) -> i32;
    fn GetActiveWindow() -> H;
    fn SetWindowLongPtrW(window: H, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(window: H, index: i32) -> isize;
    fn SetDlgItemTextW(dialog: H, id: i32, value: *const u16) -> i32;
    fn GetDlgItemTextW(dialog: H, id: i32, value: *mut u16, max: i32) -> u32;
    fn SendDlgItemMessageW(dialog: H, id: i32, message: u32, w: usize, l: isize) -> isize;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLastError() -> u32;
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}
fn error(action: &str) -> String {
    format!("{action} failed (Win32 {})", unsafe { GetLastError() })
}

struct Drawing {
    dc: H,
    bitmap: H,
    font: H,
    old_bitmap: H,
    old_font: H,
}
impl Drop for Drawing {
    fn drop(&mut self) {
        unsafe {
            if !self.old_bitmap.is_null() {
                SelectObject(self.dc, self.old_bitmap);
            }
            if !self.old_font.is_null() {
                SelectObject(self.dc, self.old_font);
            }
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}
pub fn rasterize(text: &str, font_scale: f32) -> Result<LabelRaster, String> {
    rasterize_styled(text, font_scale, 0, false, 0)
}
pub fn rasterize_styled(
    text: &str,
    font_scale: f32,
    font: usize,
    bold: bool,
    align: usize,
) -> Result<LabelRaster, String> {
    rasterize_face(text, font_scale, font, bold, align, "")
}
pub fn rasterize_face(
    text: &str,
    font_scale: f32,
    font: usize,
    bold: bool,
    align: usize,
    family: &str,
) -> Result<LabelRaster, String> {
    if !crate::typography::valid_family(family) {
        return Err("Font family is too long or invalid".into());
    }
    if font > 3 || align > 2 {
        return Err("Invalid font/alignment".into());
    }

    if text.is_empty() {
        return Ok(LabelRaster {
            width: 0,
            height: 0,
            alpha: Vec::new(),
        });
    }
    if !font_scale.is_finite()
        || !(0.1..=20.).contains(&font_scale)
        || text.encode_utf16().count() > 4096
    {
        return Err("Label exceeds the supported text/font limits".into());
    }
    // Normalize line endings; explicit newlines remain multiline, '&' is literal.
    let text = wide(&text.replace("\r\n", "\n").replace('\r', "\n"));
    unsafe {
        let mut d = Drawing {
            dc: CreateCompatibleDC(std::ptr::null_mut()),
            bitmap: std::ptr::null_mut(),
            font: std::ptr::null_mut(),
            old_bitmap: std::ptr::null_mut(),
            old_font: std::ptr::null_mut(),
        };
        if d.dc.is_null() {
            return Err(error("Create text DC"));
        }
        d.font = CreateFontW(
            -(14. * font_scale).round().max(1.) as i32,
            0,
            0,
            0,
            if bold { 700 } else { 400 },
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            wide(if family.is_empty() {
                ["Segoe UI", "Consolas", "Bahnschrift", "Arial"][font]
            } else {
                family
            })
            .as_ptr(),
        );
        if d.font.is_null() {
            return Err(error("Create font"));
        }
        d.old_font = SelectObject(d.dc, d.font);
        let mut rect = Rect {
            right: 1024,
            ..Rect::default()
        };
        let flags = 0x0800 | 0x0040 | 0x0010 | align as u32; // DT_NOPREFIX | DT_EXPANDTABS | DT_WORDBREAK
        if DrawTextW(
            d.dc,
            text.as_ptr(),
            text.len() as i32 - 1,
            &mut rect,
            flags | 0x0400,
        ) == 0
        {
            return Err(error("Measure label"));
        }
        let (w, h) = (
            rect.right.max(1) as usize + 2,
            rect.bottom.max(1) as usize + 2,
        );
        if w > 8192 || h > 4096 || w * h > 8_000_000 {
            return Err("Label is too large; shorten it or reduce Font Scale".into());
        }
        let info = BitmapInfo {
            size: 40,
            width: w as i32,
            height: -(h as i32),
            planes: 1,
            bit_count: 32,
            compression: 0,
            image_size: 0,
            xppm: 0,
            yppm: 0,
            used: 0,
            important: 0,
            colors: [0],
        };
        let mut bits = std::ptr::null_mut();
        d.bitmap = CreateDIBSection(d.dc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
        if d.bitmap.is_null() || bits.is_null() {
            return Err(error("Allocate label bitmap"));
        }
        d.old_bitmap = SelectObject(d.dc, d.bitmap);
        std::ptr::write_bytes(bits.cast::<u8>(), 0, w * h * 4);
        SetTextColor(d.dc, 0x00ff_ffff);
        SetBkMode(d.dc, 1);
        rect = Rect {
            right: w as i32,
            bottom: h as i32,
            ..Rect::default()
        };
        if DrawTextW(d.dc, text.as_ptr(), text.len() as i32 - 1, &mut rect, flags) == 0 {
            return Err(error("Draw label"));
        }
        GdiFlush();
        let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), w * h * 4);
        let alpha = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[0].max(p[1]).max(p[2]))
            .collect();
        Ok(LabelRaster {
            width: w,
            height: h,
            alpha,
        })
    }
}

struct DialogState {
    initial: Vec<u16>,
    result: Option<String>,
    font_scale: f32,
    font: usize,
    bold: bool,
    align: usize,
    family: String,
    template: bool,
    status: String,
    status_is_error: bool,
    bg_brush: windows_sys::Win32::Graphics::Gdi::HBRUSH,
    edit_brush: windows_sys::Win32::Graphics::Gdi::HBRUSH,
}

impl Drop for DialogState {
    fn drop(&mut self) {
        unsafe {
            if !self.bg_brush.is_null() {
                windows_sys::Win32::Graphics::Gdi::DeleteObject(self.bg_brush);
            }
            if !self.edit_brush.is_null() {
                windows_sys::Win32::Graphics::Gdi::DeleteObject(self.edit_brush);
            }
        }
    }
}

fn format_template_preview(candidate: &str) -> Result<String, String> {
    let parsed = crate::templates::Template::parse(candidate)?;
    let ctx = crate::templates::Context {
        bounds: Box2 {
            x0: 110.0,
            y0: 125.0,
            x1: 192.0,
            y1: 187.0,
        },
        index: 0,
        scale: [1.0, 1.0],
        origin: [0.0, 0.0],
        canvas: [640, 400],
        velocity: Some([40.0, -14.0]),
        frame: 25.0,
        time: 1.0,
        decimals: 1,
    };
    let expanded = parsed.format(&ctx)?;
    Ok(format!("Preview: {}", expanded.replace('\n', " ↵ ")))
}

fn validate_live(state: &mut DialogState, candidate: &str) -> bool {
    if state.template {
        match format_template_preview(candidate) {
            Ok(preview) => {
                state.status = preview;
                state.status_is_error = false;
                true
            }
            Err(err) => {
                state.status = err;
                state.status_is_error = true;
                false
            }
        }
    } else {
        let lines = candidate
            .lines()
            .count()
            .max(usize::from(!candidate.is_empty()));
        let chars = candidate.chars().count();
        state.status = format!("{chars} chars · {lines} line(s) · Ctrl+A selects all");
        state.status_is_error = false;
        true
    }
}

unsafe fn read_candidate(window: H) -> String {
    unsafe {
        let mut buffer = [0u16; 4097];
        let n = GetDlgItemTextW(window, 100, buffer.as_mut_ptr(), buffer.len() as i32) as usize;
        String::from_utf16_lossy(&buffer[..n])
    }
}

unsafe extern "system" fn dialog_proc(window: H, message: u32, w: usize, l: isize) -> isize {
    use crate::win_theme::{
        self, BG, ButtonKind, EDIT, EM_REPLACESEL, ERROR_BG, ERROR_BORDER, ERROR_TEXT, PANEL,
        PANEL_BORDER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, color,
    };
    use windows_sys::Win32::{
        Foundation::{HWND, RECT},
        Graphics::Gdi::{
            BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DT_END_ELLIPSIS,
            DT_LEFT, DT_VCENTER, DT_WORDBREAK, DeleteDC, DeleteObject as GdiDeleteObject, FillRect,
            HDC, InvalidateRect, PAINTSTRUCT, SRCCOPY, SelectObject as GdiSelectObject, SetBkColor,
            SetTextColor as GdiSetTextColor,
        },
        UI::{
            Controls::DRAWITEMSTRUCT,
            Input::KeyboardAndMouse::SetFocus,
            WindowsAndMessaging::{
                BS_OWNERDRAW, EN_CHANGE, GWL_STYLE, GetClientRect, GetDlgItem, WM_CTLCOLORBTN,
                WM_CTLCOLORDLG, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DRAWITEM, WM_ERASEBKGND,
                WM_PAINT,
            },
        },
    };
    // No AE callbacks are made from this window procedure.
    match catch_unwind(AssertUnwindSafe(|| unsafe {
        if message == 0x0110 {
            SetWindowLongPtrW(window, -21, l);
            win_theme::apply_dark_chrome(window as HWND);
            for id in [1, 2] {
                let btn = GetDlgItem(window as HWND, id);
                if !btn.is_null() {
                    let style = GetWindowLongPtrW(btn.cast(), GWL_STYLE);
                    SetWindowLongPtrW(
                        btn.cast(),
                        GWL_STYLE,
                        (style & !0xf) | BS_OWNERDRAW as isize,
                    );
                    win_theme::attach_interactive_button(btn);
                }
            }
            for idx in 0..TEMPLATE_CHIPS.len() {
                let chip = GetDlgItem(window as HWND, (ID_CHIP_BASE + idx) as i32);
                if !chip.is_null() {
                    let style = GetWindowLongPtrW(chip.cast(), GWL_STYLE);
                    SetWindowLongPtrW(
                        chip.cast(),
                        GWL_STYLE,
                        (style & !0xf) | BS_OWNERDRAW as isize,
                    );
                    win_theme::attach_interactive_button(chip);
                }
            }
            let edit = GetDlgItem(window as HWND, 100);
            if !edit.is_null() {
                win_theme::apply_control_theme(edit, "DarkMode_Explorer");
                win_theme::attach_edit_enhancements(edit, window as HWND, 100, 0);
            }
            let state = &mut *(l as *mut DialogState);
            SendDlgItemMessageW(window, 100, 0x00c5, 4096, 0); // EM_SETLIMITTEXT
            SetDlgItemTextW(window, 100, state.initial.as_ptr());
            let initial_str = read_candidate(window);
            validate_live(state, &initial_str);
            return 1;
        }
        let pointer = GetWindowLongPtrW(window, -21) as *mut DialogState;
        if !pointer.is_null() {
            match message {
                WM_ERASEBKGND => return 1,
                WM_CTLCOLORDLG => return (*pointer).bg_brush as isize,
                WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                    let dc = w as HDC;
                    GdiSetTextColor(dc, color(TEXT_SECONDARY));
                    SetBkColor(dc, color(BG));
                    return (*pointer).bg_brush as isize;
                }
                WM_CTLCOLOREDIT => {
                    let dc = w as HDC;
                    GdiSetTextColor(dc, color(TEXT_PRIMARY));
                    SetBkColor(dc, color(EDIT));
                    return (*pointer).edit_brush as isize;
                }
                WM_DRAWITEM => {
                    let d = &*(l as *const DRAWITEMSTRUCT);
                    let mut buf = [0u16; 64];
                    let n = GetDlgItemTextW(window, d.CtlID as i32, buf.as_mut_ptr(), 64);
                    let title = String::from_utf16_lossy(&buf[..n as usize]);
                    let kind = if d.CtlID == 1 {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    };
                    win_theme::draw_button_item(d, &title, kind);
                    return 1;
                }
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(window as HWND, &mut ps);
                    let mut r = RECT::default();
                    GetClientRect(window as HWND, &mut r);
                    let mem = CreateCompatibleDC(dc);
                    let bmp = CreateCompatibleBitmap(dc, r.right, r.bottom);
                    let draw = |target_dc: HDC| {
                        FillRect(target_dc, &r, (*pointer).bg_brush);
                        let (sx, sy) = if (*pointer).template {
                            (r.right as f32 / 340.0, r.bottom as f32 / 206.0)
                        } else {
                            (r.right as f32 / 320.0, r.bottom as f32 / 166.0)
                        };
                        let sr = |x: i32, y: i32, ww: i32, hh: i32| RECT {
                            left: (x as f32 * sx) as i32,
                            top: (y as f32 * sy) as i32,
                            right: ((x + ww) as f32 * sx) as i32,
                            bottom: ((y + hh) as f32 * sy) as i32,
                        };
                        let status_rc = if (*pointer).template {
                            sr(8, 138, 324, 32)
                        } else {
                            sr(8, 108, 304, 24)
                        };
                        let (s_bg, s_border, s_fg) = if (*pointer).status_is_error {
                            (ERROR_BG, ERROR_BORDER, ERROR_TEXT)
                        } else {
                            (PANEL, PANEL_BORDER, TEXT_MUTED)
                        };
                        win_theme::rounded_rect(target_dc, status_rc, 6, s_bg, Some(s_border));
                        let mut inner = status_rc;
                        inner.left += 8;
                        inner.right -= 8;
                        inner.top += 3;
                        inner.bottom -= 3;
                        win_theme::draw_text(
                            target_dc,
                            inner,
                            &(*pointer).status,
                            s_fg,
                            DT_LEFT | DT_VCENTER | DT_WORDBREAK | DT_END_ELLIPSIS,
                        );
                    };
                    if !mem.is_null() && !bmp.is_null() {
                        let old = GdiSelectObject(mem, bmp.cast());
                        draw(mem);
                        BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
                        GdiSelectObject(mem, old);
                    } else {
                        draw(dc);
                    }
                    if !bmp.is_null() {
                        GdiDeleteObject(bmp.cast());
                    }
                    if !mem.is_null() {
                        DeleteDC(mem);
                    }
                    windows_sys::Win32::Graphics::Gdi::EndPaint(window as HWND, &ps);
                    return 1;
                }
                _ => {}
            }
        }
        if message == 0x0111 {
            let id = w & 0xffff;
            let notify = (w >> 16) as u32;
            if id == 100 && notify == EN_CHANGE && !pointer.is_null() {
                let candidate = read_candidate(window);
                validate_live(&mut *pointer, &candidate);
                InvalidateRect(window as HWND, std::ptr::null(), 0);
                return 1;
            }
            if (ID_CHIP_BASE..ID_CHIP_BASE + TEMPLATE_CHIPS.len()).contains(&id)
                && !pointer.is_null()
            {
                let token = TEMPLATE_CHIPS[id - ID_CHIP_BASE];
                let wtok = wide(token);
                SendDlgItemMessageW(window, 100, EM_REPLACESEL, 1, wtok.as_ptr() as isize);
                let edit = GetDlgItem(window as HWND, 100);
                if !edit.is_null() {
                    SetFocus(edit);
                }
                let candidate = read_candidate(window);
                validate_live(&mut *pointer, &candidate);
                InvalidateRect(window as HWND, std::ptr::null(), 0);
                return 1;
            }
            if id == 1 {
                if !pointer.is_null() {
                    let candidate = read_candidate(window);
                    if let Err(err) = if (*pointer).template {
                        crate::templates::Template::parse(&candidate).map(|_| ())
                    } else {
                        rasterize_face(
                            &candidate,
                            (*pointer).font_scale,
                            (*pointer).font,
                            (*pointer).bold,
                            (*pointer).align,
                            &(*pointer).family,
                        )
                        .map(|_| ())
                    } {
                        (*pointer).status = err;
                        (*pointer).status_is_error = true;
                        InvalidateRect(window as HWND, std::ptr::null(), 0);
                        return 1; // Keep editor open with inline error banner; original parameter intact.
                    }
                    (*pointer).result = Some(candidate);
                }
                win_theme::end_modal_dialog(window as HWND, 1);
                return 1;
            }
            if id == 2 {
                win_theme::end_modal_dialog(window as HWND, 0);
                return 1;
            }
        }
        if message == 0x0010 {
            win_theme::end_modal_dialog(window as HWND, 0);
            return 1;
        }
        0
    })) {
        Ok(value) => value,
        Err(_) => unsafe {
            win_theme::end_modal_dialog(window as windows_sys::Win32::Foundation::HWND, 0);
            1
        },
    }
}

pub fn edit(initial: &str, font_scale: f32) -> Result<Option<String>, String> {
    edit_inner(
        initial,
        font_scale,
        0,
        false,
        0,
        "",
        false,
        std::ptr::null_mut(),
    )
}
pub(crate) fn edit_for(
    initial: &str,
    font_scale: f32,
    font: usize,
    bold: bool,
    align: usize,
    family: &str,
    owner: H,
) -> Result<Option<String>, String> {
    edit_inner(initial, font_scale, font, bold, align, family, false, owner)
}
pub fn edit_template(initial: &str, font_scale: f32) -> Result<Option<String>, String> {
    edit_inner(
        initial,
        font_scale,
        0,
        false,
        0,
        "",
        true,
        std::ptr::null_mut(),
    )
}
pub(crate) fn edit_template_owned(
    initial: &str,
    font_scale: f32,
    owner: H,
) -> Result<Option<String>, String> {
    edit_inner(initial, font_scale, 0, false, 0, "", true, owner)
}
#[allow(clippy::too_many_arguments)]
fn edit_inner(
    initial: &str,
    font_scale: f32,
    font: usize,
    bold: bool,
    align: usize,
    family: &str,
    template: bool,
    owner: H,
) -> Result<Option<String>, String> {
    // DLGTEMPLATE and DLGITEMTEMPLATE are DWORD aligned; field words are LE.
    fn word(b: &mut Vec<u8>, n: u16) {
        b.extend(n.to_le_bytes());
    }
    fn dword(b: &mut Vec<u8>, n: u32) {
        b.extend(n.to_le_bytes());
    }
    fn text(b: &mut Vec<u8>, value: &str) {
        for n in value.encode_utf16().chain(Some(0)) {
            word(b, n);
        }
    }
    fn item(b: &mut Vec<u8>, style: u32, rect: [u16; 4], id: u16, class: u16, title: &str) {
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
        dword(b, style);
        dword(b, 0);
        for n in rect {
            word(b, n);
        }
        word(b, id);
        word(b, 0xffff);
        word(b, class);
        text(b, title);
        word(b, 0);
    }
    let mut bytes = Vec::new();
    dword(&mut bytes, 0x80c8_00c0);
    dword(&mut bytes, 0);
    let item_count = if template {
        4 + TEMPLATE_CHIPS.len() as u16
    } else {
        4
    };
    word(&mut bytes, item_count);
    let (dw, dh) = if template { (340, 206) } else { (320, 166) };
    for n in [0, 0, dw, dh] {
        word(&mut bytes, n);
    }
    word(&mut bytes, 0);
    word(&mut bytes, 0);
    text(
        &mut bytes,
        if template {
            "GlitchTrace — Text Template"
        } else {
            "GlitchTrace — Custom Text"
        },
    );
    word(&mut bytes, 9);
    text(&mut bytes, "Segoe UI");
    if template {
        item(
            &mut bytes,
            0x5000_0000,
            [8, 7, 324, 12],
            0xffff,
            0x0082,
            "Click variable to insert ({{ and }} for literal braces):",
        );
        for (i, chip) in TEMPLATE_CHIPS.iter().enumerate() {
            let (x, y, ww) = if i < 7 {
                (8 + i as u16 * 46, 22, 44)
            } else {
                (8 + (i as u16 - 7) * 54, 40, 52)
            };
            item(
                &mut bytes,
                0x5001_0000,
                [x, y, ww, 15],
                (ID_CHIP_BASE + i) as u16,
                0x0080,
                chip,
            );
        }
        item(&mut bytes, 0x50a1_1044, [8, 60, 324, 72], 100, 0x0081, "");
        item(
            &mut bytes,
            0x5001_0001,
            [218, 178, 56, 18],
            1,
            0x0080,
            "Apply",
        );
        item(
            &mut bytes,
            0x5001_0000,
            [278, 178, 56, 18],
            2,
            0x0080,
            "Cancel",
        );
    } else {
        item(
            &mut bytes,
            0x5000_0000,
            [8, 7, 304, 12],
            0xffff,
            0x0082,
            "Enter text. Line breaks and Cyrillic are supported.",
        );
        item(&mut bytes, 0x50a1_1044, [8, 22, 304, 80], 100, 0x0081, "");
        item(
            &mut bytes,
            0x5001_0001,
            [200, 140, 54, 18],
            1,
            0x0080,
            "Apply",
        );
        item(
            &mut bytes,
            0x5001_0000,
            [258, 140, 54, 18],
            2,
            0x0080,
            "Cancel",
        );
    }
    // Vec<u32> guarantees native DWORD alignment for the template pointer.
    let mut aligned = vec![0u32; bytes.len().div_ceil(4)];
    unsafe {
        std::ptr::copy_nonoverlapping(
            bytes.as_ptr(),
            aligned.as_mut_ptr().cast::<u8>(),
            bytes.len(),
        );
    }
    let mut state = DialogState {
        initial: wide(initial),
        result: None,
        font_scale,
        font,
        bold,
        align,
        family: family.into(),
        template,
        status: String::new(),
        status_is_error: false,
        bg_brush: unsafe {
            windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(crate::win_theme::color(
                crate::win_theme::BG,
            ))
        },
        edit_brush: unsafe {
            windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(crate::win_theme::color(
                crate::win_theme::EDIT,
            ))
        },
    };
    let owner = if owner.is_null() {
        unsafe { GetActiveWindow() }
    } else {
        owner
    };
    unsafe {
        crate::win_theme::run_modal_dialog(
            &aligned,
            owner as _,
            Some(dialog_proc),
            &mut state as *mut _ as isize,
            Some(12),
            |dlg, msg| {
                use windows_sys::Win32::UI::{
                    Input::KeyboardAndMouse::{
                        GetFocus, GetKeyState, VK_CONTROL, VK_ESCAPE, VK_RETURN,
                    },
                    WindowsAndMessaging::{
                        BN_CLICKED, BS_OWNERDRAW, GWL_STYLE, GetDlgCtrlID, PostMessageW,
                        SendMessageW, WM_COMMAND, WM_KEYDOWN,
                    },
                };
                if msg.message != WM_KEYDOWN {
                    return false;
                }
                let wp = msg.wParam;
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                let focus = GetFocus();
                if wp == VK_ESCAPE as usize {
                    PostMessageW(dlg, WM_COMMAND, 2, 0);
                    return true;
                }
                if (ctrl && wp == VK_RETURN as usize) || (ctrl && wp == b'S' as usize) {
                    PostMessageW(dlg, WM_COMMAND, 1, 0);
                    return true;
                }
                if wp == VK_RETURN as usize
                    && !ctrl
                    && !focus.is_null()
                    && !crate::win_theme::is_edit_control(focus)
                {
                    let style = GetWindowLongPtrW(focus.cast(), GWL_STYLE);
                    if (style & 0xf) == BS_OWNERDRAW as isize {
                        let cid = GetDlgCtrlID(focus);
                        SendMessageW(
                            dlg,
                            WM_COMMAND,
                            (cid as usize) | ((BN_CLICKED as usize) << 16),
                            focus as isize,
                        );
                        return true;
                    }
                }
                false
            },
        )
        .map_err(|err| format!("Open custom text editor failed (Win32 {err})"))?;
    }
    Ok(state.result.take())
}
