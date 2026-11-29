//! Windows-owned text input and Unicode rasterization. No AE/project APIs.
use crate::core::LabelRaster;
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
};
type H = *mut c_void;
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
    fn MessageBoxW(owner: H, text: *const u16, title: *const u16, flags: u32) -> i32;
    fn DialogBoxIndirectParamW(
        instance: H,
        template: *const c_void,
        owner: H,
        callback: Option<unsafe extern "system" fn(H, u32, usize, isize) -> isize>,
        param: isize,
    ) -> isize;
    fn EndDialog(dialog: H, result: isize) -> i32;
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
unsafe extern "system" fn dialog_proc(window: H, message: u32, w: usize, l: isize) -> isize {
    use crate::win_theme::{self, BG, ButtonKind, EDIT, TEXT_PRIMARY, TEXT_SECONDARY, color};
    use windows_sys::Win32::{
        Foundation::HWND,
        Graphics::Gdi::{HDC, SetBkColor, SetTextColor as GdiSetTextColor},
        UI::{
            Controls::DRAWITEMSTRUCT,
            WindowsAndMessaging::{
                BS_OWNERDRAW, GWL_STYLE, GetDlgItem, WM_CTLCOLORBTN, WM_CTLCOLORDLG,
                WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DRAWITEM,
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
            let state = &*(l as *const DialogState);
            SendDlgItemMessageW(window, 100, 0x00c5, 4096, 0); // EM_SETLIMITTEXT
            SetDlgItemTextW(window, 100, state.initial.as_ptr());
            return 1;
        }
        let pointer = GetWindowLongPtrW(window, -21) as *mut DialogState;
        if !pointer.is_null() {
            match message {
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
                _ => {}
            }
        }
        if message == 0x0111 {
            let id = w & 0xffff;
            if id == 1 {
                if !pointer.is_null() {
                    let mut buffer = [0u16; 4097];
                    let n = GetDlgItemTextW(window, 100, buffer.as_mut_ptr(), buffer.len() as i32)
                        as usize;
                    let candidate = String::from_utf16_lossy(&buffer[..n]);
                    if let Err(error) = if (*pointer).template {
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
                        MessageBoxW(
                            window,
                            wide(&error).as_ptr(),
                            wide("GlitchTrace — Text").as_ptr(),
                            0x30,
                        );
                        return 1; // Keep the draft/editor open; original parameter stays intact.
                    }
                    (*pointer).result = Some(candidate);
                }
                EndDialog(window, 1);
                return 1;
            }
            if id == 2 {
                EndDialog(window, 0);
                return 1;
            }
        }
        if message == 0x0010 {
            EndDialog(window, 0);
            return 1;
        }
        0
    })) {
        Ok(value) => value,
        Err(_) => unsafe {
            EndDialog(window, 0);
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
    word(&mut bytes, 4);
    for n in [0, 0, 300, 134] {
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
    item(
        &mut bytes,
        0x5000_0000,
        [8, 7, 284, 12],
        0xffff,
        0x0082,
        if template {
            "{index} {x} {y} {width} {height} {speed:1} {frame} {time:2}"
        } else {
            "Enter text. Line breaks and Cyrillic are supported."
        },
    );
    item(&mut bytes, 0x50a1_1044, [8, 23, 284, 78], 100, 0x0081, "");
    item(
        &mut bytes,
        0x5001_0001,
        [184, 110, 52, 16],
        1,
        0x0080,
        "Apply",
    );
    item(
        &mut bytes,
        0x5001_0000,
        [240, 110, 52, 16],
        2,
        0x0080,
        "Cancel",
    );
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
    let result = unsafe {
        DialogBoxIndirectParamW(
            std::ptr::null_mut(),
            aligned.as_ptr().cast(),
            owner,
            Some(dialog_proc),
            &mut state as *mut _ as isize,
        )
    };
    if result == -1 {
        Err(error("Open custom text editor"))
    } else {
        Ok(state.result.take())
    }
}
