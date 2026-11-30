//! Themed pure R=G=B dark monochrome Color Picker dialog with 2D SV spectrum, Hue bar, Hex/RGB edits, and quick swatches.
use crate::{
    style_editor::{format_hex, hsv_to_rgb, parse_hex_or_rgb, rgb_to_hsv},
    win_theme::{
        self, BG, ButtonKind, EDIT, PANEL_BORDER, PaintCache, TEXT_MUTED, TEXT_PRIMARY,
        TEXT_SECONDARY, VIEWPORT_BORDER, color, wide,
    },
};
use std::{
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{
            DRAWITEMSTRUCT,
            Dialogs::{CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW},
        },
        Input::KeyboardAndMouse::{
            GetCapture, GetFocus, GetKeyState, ReleaseCapture, SetCapture, VK_CONTROL, VK_DOWN,
            VK_ESCAPE, VK_MENU, VK_RETURN, VK_SHIFT, VK_UP,
        },
        WindowsAndMessaging::*,
    },
};

const WM_APP_COMMIT_EDIT: u32 = WM_APP + 101;
const WM_APP_STEP_RGB: u32 = WM_APP + 102;
const ID_HEX: i32 = 100;
const ID_R: i32 = 101;
const ID_G: i32 = 102;
const ID_B: i32 = 103;
const ID_SYS: i32 = 110;
const ID_REVERT: i32 = 111;

const QUICK_SWATCHES: [[u8; 3]; 12] = [
    [255, 255, 255],
    [200, 200, 200],
    [128, 128, 128],
    [48, 48, 48],
    [0, 0, 0],
    [0, 255, 0],
    [0, 229, 255],
    [45, 109, 168],
    [255, 179, 0],
    [255, 69, 58],
    [255, 45, 85],
    [168, 255, 0],
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragMode {
    None,
    Sv,
    Hue,
}

struct State {
    initial: [u8; 3],
    current: [u8; 3],
    h: f32,
    s: f32,
    v: f32,
    result: Option<[u8; 3]>,
    anchor: Option<RECT>,
    drag: DragMode,
    sync: bool,
    sv_bits: Vec<u8>,
    sv_hue: f32,
    hue_bits: Vec<u8>,
    bg_brush: HBRUSH,
    edit_brush: HBRUSH,
    caption_font: HFONT,
    tooltip: HWND,
    paint_cache: PaintCache,
}

impl Drop for State {
    fn drop(&mut self) {
        unsafe {
            if !self.tooltip.is_null() {
                DestroyWindow(self.tooltip);
            }
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
            }
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush);
            }
            if !self.caption_font.is_null() {
                DeleteObject(self.caption_font);
            }
        }
    }
}

fn render_sv_bgra(hue: f32, w: usize, h: usize, out: &mut Vec<u8>) {
    out.resize(w * h * 4, 255);
    let pure = hsv_to_rgb(hue, 1.0, 1.0);
    let (hr, hg, hb) = (
        f32::from(pure[0]) / 255.0,
        f32::from(pure[1]) / 255.0,
        f32::from(pure[2]) / 255.0,
    );
    let h_denom = h.saturating_sub(1).max(1) as f32;
    let w_denom = w.saturating_sub(1).max(1) as f32;
    for y in 0..h {
        let val = (1.0 - (y as f32 / h_denom)) * 255.0;
        let row = &mut out[y * w * 4..(y + 1) * w * 4];
        for (x, px) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let sat = x as f32 / w_denom;
            let base = 1.0 - sat;
            px[0] = (val * (base + sat * hb)).round().clamp(0.0, 255.0) as u8;
            px[1] = (val * (base + sat * hg)).round().clamp(0.0, 255.0) as u8;
            px[2] = (val * (base + sat * hr)).round().clamp(0.0, 255.0) as u8;
            px[3] = 255;
        }
    }
}

fn render_hue_bgra(w: usize, h: usize, out: &mut Vec<u8>) {
    out.clear();
    out.resize(w * h * 4, 255);
    for y in 0..h {
        let hue = (y as f32 / (h.saturating_sub(1).max(1)) as f32) * 359.99;
        let [r, g, b] = hsv_to_rgb(hue, 1.0, 1.0);
        for x in 0..w {
            let idx = (y * w + x) * 4;
            out[idx] = b;
            out[idx + 1] = g;
            out[idx + 2] = r;
            out[idx + 3] = 255;
        }
    }
}

unsafe fn scale_rect_win(w: HWND, x: i32, y: i32, ww: i32, hh: i32) -> RECT {
    unsafe {
        let mut r = RECT::default();
        GetClientRect(w, &mut r);
        let sx = r.right as f32 / 360.0;
        let sy = r.bottom as f32 / 320.0;
        RECT {
            left: (x as f32 * sx) as i32,
            top: (y as f32 * sy) as i32,
            right: ((x + ww) as f32 * sx) as i32,
            bottom: ((y + hh) as f32 * sy) as i32,
        }
    }
}

unsafe fn sv_rect(w: HWND) -> RECT {
    unsafe { scale_rect_win(w, 14, 34, 192, 192) }
}

unsafe fn hue_rect(w: HWND) -> RECT {
    unsafe { scale_rect_win(w, 214, 34, 20, 192) }
}

unsafe fn before_swatch_rect(w: HWND) -> RECT {
    unsafe { scale_rect_win(w, 246, 34, 48, 28) }
}

unsafe fn after_swatch_rect(w: HWND) -> RECT {
    unsafe { scale_rect_win(w, 298, 34, 48, 28) }
}

unsafe fn quick_swatch_rect(w: HWND, idx: usize) -> RECT {
    unsafe { scale_rect_win(w, 14 + idx as i32 * 28, 238, 24, 24) }
}

unsafe fn child(w: HWND, class: &str, title: &str, id: i32, r: [i32; 4], style: u32) -> HWND {
    unsafe {
        let rc = scale_rect_win(w, r[0], r[1], r[2], r[3]);
        let h = CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(title).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            rc.left,
            rc.top,
            rc.right - rc.left,
            rc.bottom - rc.top,
            w,
            id as usize as _,
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        );
        SendMessageW(h, WM_SETFONT, SendMessageW(w, WM_GETFONT, 0, 0) as usize, 1);
        h
    }
}

unsafe fn sync_edits_except(w: HWND, s: &mut State, skip_id: Option<i32>) {
    unsafe {
        s.sync = true;
        if skip_id != Some(ID_HEX) {
            SetDlgItemTextW(w, ID_HEX, wide(&format_hex(s.current)).as_ptr());
        }
        if skip_id != Some(ID_R) {
            SetDlgItemTextW(w, ID_R, wide(&s.current[0].to_string()).as_ptr());
        }
        if skip_id != Some(ID_G) {
            SetDlgItemTextW(w, ID_G, wide(&s.current[1].to_string()).as_ptr());
        }
        if skip_id != Some(ID_B) {
            SetDlgItemTextW(w, ID_B, wide(&s.current[2].to_string()).as_ptr());
        }
        s.sync = false;
    }
}

unsafe fn sync_edits(w: HWND, s: &mut State) {
    unsafe {
        sync_edits_except(w, s, None);
    }
}

unsafe fn read_edit_string(w: HWND, id: i32) -> String {
    unsafe {
        let mut buf = [0u16; 64];
        let n = GetDlgItemTextW(w, id, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

fn set_rgb(s: &mut State, rgb: [u8; 3]) {
    s.current = rgb;
    let (h, sat, val) = rgb_to_hsv(rgb);
    if sat > 0.001 {
        s.h = h;
    }
    s.s = sat;
    s.v = val;
    if (s.sv_hue - s.h).abs() > 0.25 || s.sv_bits.is_empty() {
        s.sv_hue = s.h;
        render_sv_bgra(s.h, 192, 192, &mut s.sv_bits);
    }
}

fn update_from_sv_point(s: &mut State, r: RECT, x: i32, y: i32) {
    let rw = (r.right - r.left).max(1) as f32;
    let rh = (r.bottom - r.top).max(1) as f32;
    s.s = ((x - r.left) as f32 / rw).clamp(0.0, 1.0);
    s.v = (1.0 - (y - r.top) as f32 / rh).clamp(0.0, 1.0);
    s.current = hsv_to_rgb(s.h, s.s, s.v);
}

fn update_from_hue_point(s: &mut State, r: RECT, y: i32) {
    let rh = (r.bottom - r.top).max(1) as f32;
    s.h = (((y - r.top) as f32 / rh) * 359.99).clamp(0.0, 359.99);
    s.current = hsv_to_rgb(s.h, s.s, s.v);
    s.sv_hue = s.h;
    render_sv_bgra(s.h, 192, 192, &mut s.sv_bits);
}

unsafe fn preview_typing_field(w: HWND, s: &mut State, id: i32) {
    unsafe {
        if id == ID_HEX {
            if let Some(rgb) = parse_hex_or_rgb(&read_edit_string(w, ID_HEX)) {
                set_rgb(s, rgb);
                sync_edits_except(w, s, Some(ID_HEX));
                InvalidateRect(w, std::ptr::null(), 0);
            }
        } else if (ID_R..=ID_B).contains(&id) {
            let mut rgb = s.current;
            let idx = (id - ID_R) as usize;
            if let Ok(v) = read_edit_string(w, id).trim().parse::<u16>()
                && v <= 255
            {
                rgb[idx] = v as u8;
                set_rgb(s, rgb);
                sync_edits_except(w, s, Some(id));
                InvalidateRect(w, std::ptr::null(), 0);
            }
        }
    }
}

unsafe fn commit_text_field(w: HWND, s: &mut State, id: i32) {
    unsafe {
        if id == ID_HEX {
            if let Some(rgb) = parse_hex_or_rgb(&read_edit_string(w, ID_HEX)) {
                set_rgb(s, rgb);
                sync_edits(w, s);
                InvalidateRect(w, std::ptr::null(), 0);
            } else {
                sync_edits(w, s);
            }
        } else if (ID_R..=ID_B).contains(&id) {
            let mut rgb = s.current;
            let idx = (id - ID_R) as usize;
            if let Ok(v) = read_edit_string(w, id).trim().parse::<u16>() {
                rgb[idx] = v.min(255) as u8;
                set_rgb(s, rgb);
            }
            sync_edits(w, s);
            InvalidateRect(w, std::ptr::null(), 0);
        }
    }
}

unsafe fn position_near_anchor(w: HWND, anchor: Option<RECT>) {
    unsafe {
        let Some(a) = anchor else {
            return;
        };
        let mut wr = RECT::default();
        GetWindowRect(w, &mut wr);
        let ww = wr.right - wr.left;
        let wh = wr.bottom - wr.top;
        let mon = MonitorFromRect(&a, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..std::mem::zeroed()
        };
        if GetMonitorInfoW(mon, &mut mi) == 0 {
            return;
        }
        let work = mi.rcWork;
        let mut x = a.left - ww - 8;
        if x < work.left {
            x = a.right + 8;
        }
        x = x.clamp(work.left, (work.right - ww).max(work.left));
        let y = a.top.clamp(work.top, (work.bottom - wh).max(work.top));
        SetWindowPos(
            w,
            std::ptr::null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER,
        );
    }
}

unsafe fn paint(w: HWND, s: &State, dc: HDC) {
    unsafe {
        let mut all = RECT::default();
        GetClientRect(w, &mut all);
        FillRect(dc, &all, s.bg_brush);
        let base_font = SendMessageW(w, WM_GETFONT, 0, 0) as HGDIOBJ;
        let caption_font = if s.caption_font.is_null() {
            base_font
        } else {
            s.caption_font as HGDIOBJ
        };
        let old_font = SelectObject(dc, base_font);
        win_theme::draw_text(
            dc,
            scale_rect_win(w, 14, 8, 180, 20),
            "Color Picker",
            TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(dc, caption_font);
        win_theme::draw_text(
            dc,
            scale_rect_win(w, 186, 8, 160, 20),
            "Esc Cancel  ·  Enter Apply",
            TEXT_MUTED,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        // 2D SV spectrum
        let sv = sv_rect(w);
        let mut sv_frame = sv;
        InflateRect(&mut sv_frame, 1, 1);
        win_theme::rounded_rect(dc, sv_frame, 4, BG, Some(VIEWPORT_BORDER));
        let sv_info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 192,
                biHeight: -192,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..std::mem::zeroed()
            },
            ..std::mem::zeroed()
        };
        SetStretchBltMode(dc, COLORONCOLOR);
        StretchDIBits(
            dc,
            sv.left,
            sv.top,
            sv.right - sv.left,
            sv.bottom - sv.top,
            0,
            0,
            192,
            192,
            s.sv_bits.as_ptr().cast(),
            &sv_info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        let cx = sv.left + ((sv.right - sv.left) as f32 * s.s).round() as i32;
        let cy = sv.top + ((sv.bottom - sv.top) as f32 * (1.0 - s.v)).round() as i32;
        let oldb = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let oldp = SelectObject(dc, GetStockObject(DC_PEN));
        let old_pc = SetDCPenColor(dc, color(0x000000));
        Ellipse(dc, cx - 6, cy - 6, cx + 6, cy + 6);
        SetDCPenColor(dc, color(0xffffff));
        Ellipse(dc, cx - 5, cy - 5, cx + 5, cy + 5);
        SetDCPenColor(dc, old_pc);
        SelectObject(dc, oldp);
        SelectObject(dc, oldb);

        // Hue bar
        let hue = hue_rect(w);
        let mut hue_frame = hue;
        InflateRect(&mut hue_frame, 1, 1);
        win_theme::rounded_rect(dc, hue_frame, 4, BG, Some(VIEWPORT_BORDER));
        StretchDIBits(
            dc,
            hue.left,
            hue.top,
            hue.right - hue.left,
            hue.bottom - hue.top,
            0,
            0,
            20,
            192,
            s.hue_bits.as_ptr().cast(),
            &BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: 20,
                    biHeight: -192,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                },
                ..std::mem::zeroed()
            },
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        let hy = hue.top + ((hue.bottom - hue.top) as f32 * (s.h / 360.0)).round() as i32;
        let indicator = RECT {
            left: hue.left - 2,
            top: hy - 2,
            right: hue.right + 2,
            bottom: hy + 2,
        };
        win_theme::rounded_rect(dc, indicator, 2, TEXT_PRIMARY, Some(BG));

        // Before / After swatches
        let pack = |c: [u8; 3]| (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
        let br = before_swatch_rect(w);
        let ar = after_swatch_rect(w);
        win_theme::rounded_rect(dc, br, 6, pack(s.initial), Some(PANEL_BORDER));
        win_theme::rounded_rect(dc, ar, 6, pack(s.current), Some(VIEWPORT_BORDER));
        win_theme::draw_text(
            dc,
            scale_rect_win(w, 246, 64, 48, 14),
            "Before",
            TEXT_MUTED,
            DT_CENTER | DT_SINGLELINE,
        );
        win_theme::draw_text(
            dc,
            scale_rect_win(w, 298, 64, 48, 14),
            "New",
            TEXT_SECONDARY,
            DT_CENTER | DT_SINGLELINE,
        );

        // Quick swatches
        for (i, &c) in QUICK_SWATCHES.iter().enumerate() {
            let sr = quick_swatch_rect(w, i);
            let border = if c == s.current {
                TEXT_PRIMARY
            } else {
                PANEL_BORDER
            };
            win_theme::rounded_rect(dc, sr, 5, pack(c), Some(border));
        }

        let hsv_line = format!(
            "HSV  {}°  {}%  {}%  ·  Before reverts",
            s.h.round() as i32,
            (s.s * 100.0).round() as i32,
            (s.v * 100.0).round() as i32
        );
        win_theme::draw_text(
            dc,
            scale_rect_win(w, 14, 276, 180, 28),
            &hsv_line,
            TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        if !old_font.is_null() {
            SelectObject(dc, old_font);
        }
    }
}

unsafe fn open_system_picker(w: HWND, c: [u8; 3]) -> Option<[u8; 3]> {
    unsafe {
        let mut custom = [0u32; 16];
        let mut d = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: w,
            rgbResult: u32::from(c[0]) | (u32::from(c[1]) << 8) | (u32::from(c[2]) << 16),
            lpCustColors: custom.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..std::mem::zeroed()
        };
        if ChooseColorW(&mut d) != 0 {
            Some([
                d.rgbResult as u8,
                (d.rgbResult >> 8) as u8,
                (d.rgbResult >> 16) as u8,
            ])
        } else {
            None
        }
    }
}

unsafe extern "system" fn proc(w: HWND, m: u32, wp: usize, lp: isize) -> isize {
    match catch_unwind(AssertUnwindSafe(|| unsafe { proc_inner(w, m, wp, lp) })) {
        Ok(v) => v,
        Err(_) => unsafe {
            win_theme::end_modal_dialog(w, 2);
            1
        },
    }
}

unsafe fn proc_inner(w: HWND, m: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        if m == WM_INITDIALOG {
            SetWindowLongPtrW(w, GWLP_USERDATA, lp);
            let cell = &*(lp as *const RefCell<State>);
            let Ok(mut s) = cell.try_borrow_mut() else {
                return 0;
            };
            win_theme::apply_dark_chrome(w);
            let base_font = SendMessageW(w, WM_GETFONT, 0, 0) as HFONT;
            s.caption_font = win_theme::derive_font(base_font, -1, FW_NORMAL as i32);
            for (title, y) in [("Hex", 84), ("R", 112), ("G", 138), ("B", 164)] {
                child(w, "STATIC", title, 0xffff, [246, y + 3, 28, 18], 0);
            }
            for (id, y) in [(ID_HEX, 84), (ID_R, 112), (ID_G, 138), (ID_B, 164)] {
                let e = child(
                    w,
                    "EDIT",
                    "",
                    id,
                    [276, y, 70, 21],
                    WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                );
                win_theme::attach_edit_enhancements(e, w, id, WM_APP_COMMIT_EDIT);
            }
            for (id, title, r) in [
                (ID_SYS, "System…", [246, 196, 100, 26]),
                (1, "Apply", [200, 276, 70, 28]),
                (2, "Cancel", [276, 276, 70, 28]),
            ] {
                let b = child(w, "BUTTON", title, id, r, WS_TABSTOP | BS_OWNERDRAW as u32);
                win_theme::attach_interactive_button(b);
            }
            s.tooltip = win_theme::create_tooltip(w);
            if !s.tooltip.is_null() {
                for (id, msg) in [
                    (ID_HEX, "Hex / RGB color (#RRGGBB, #RRGGBBAA, rgb(), R,G,B)"),
                    (ID_R, "Red channel 0-255 (Up/Down ±1 · Shift ±10)"),
                    (ID_G, "Green channel 0-255 (Up/Down ±1 · Shift ±10)"),
                    (ID_B, "Blue channel 0-255 (Up/Down ±1 · Shift ±10)"),
                    (ID_SYS, "Open standard Windows color dialog"),
                    (1, "Apply color (Enter / Ctrl+Enter)"),
                    (2, "Cancel (Esc)"),
                ] {
                    let h = GetDlgItem(w, id);
                    if !h.is_null() {
                        win_theme::add_tooltip(s.tooltip, h, msg);
                    }
                }
            }
            let init = s.initial;
            set_rgb(&mut s, init);
            render_hue_bgra(20, 192, &mut s.hue_bits);
            sync_edits(w, &mut s);
            position_near_anchor(w, s.anchor);
            return 1;
        }
        let ptr = GetWindowLongPtrW(w, GWLP_USERDATA) as *const RefCell<State>;
        if ptr.is_null() {
            return 0;
        }
        let cell = &*ptr;
        if m == WM_COMMAND && (wp >> 16) as u32 == BN_CLICKED && (wp & 0xffff) as i32 == ID_SYS {
            let cur = match cell.try_borrow() {
                Ok(s) => s.current,
                Err(_) => return 1,
            };
            if let Some(chosen) = open_system_picker(w, cur)
                && let Ok(mut s) = cell.try_borrow_mut()
            {
                set_rgb(&mut s, chosen);
                sync_edits(w, &mut s);
                InvalidateRect(w, std::ptr::null(), 0);
            }
            return 1;
        }
        let Ok(mut s) = cell.try_borrow_mut() else {
            return 0;
        };
        match m {
            WM_CLOSE => {
                win_theme::end_modal_dialog(w, 2);
                1
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(w, GWLP_USERDATA, 0);
                0
            }
            WM_ERASEBKGND => 1,
            WM_CTLCOLORDLG => s.bg_brush as isize,
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let dc = wp as HDC;
                SetTextColor(dc, color(TEXT_SECONDARY));
                SetBkColor(dc, color(BG));
                s.bg_brush as isize
            }
            WM_CTLCOLOREDIT => {
                let dc = wp as HDC;
                SetTextColor(dc, color(TEXT_PRIMARY));
                SetBkColor(dc, color(EDIT));
                s.edit_brush as isize
            }
            WM_DRAWITEM => {
                let d = &*(lp as *const DRAWITEMSTRUCT);
                let mut buf = [0u16; 64];
                let n = GetDlgItemTextW(w, d.CtlID as i32, buf.as_mut_ptr(), 64);
                let title = String::from_utf16_lossy(&buf[..n as usize]);
                let kind = if d.CtlID == 1 {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                };
                win_theme::draw_button_item(d, &title, kind);
                1
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(w, &mut ps);
                let mut r = RECT::default();
                GetClientRect(w, &mut r);
                if let Some(mem) = s.paint_cache.begin(dc, r.right, r.bottom) {
                    paint(w, &s, mem);
                    s.paint_cache.blit(dc, r.right, r.bottom);
                } else {
                    paint(w, &s, dc);
                }
                EndPaint(w, &ps);
                1
            }
            WM_LBUTTONDOWN => {
                let pt = POINT {
                    x: (lp & 0xffff) as i16 as i32,
                    y: ((lp >> 16) & 0xffff) as i16 as i32,
                };
                let sv = sv_rect(w);
                let hue = hue_rect(w);
                if PtInRect(&sv, pt) != 0 {
                    s.drag = DragMode::Sv;
                    SetCapture(w);
                    update_from_sv_point(&mut s, sv, pt.x, pt.y);
                    sync_edits(w, &mut s);
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }
                if PtInRect(&hue, pt) != 0 {
                    s.drag = DragMode::Hue;
                    SetCapture(w);
                    update_from_hue_point(&mut s, hue, pt.y);
                    sync_edits(w, &mut s);
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }
                let br = before_swatch_rect(w);
                if PtInRect(&br, pt) != 0 {
                    let init = s.initial;
                    set_rgb(&mut s, init);
                    sync_edits(w, &mut s);
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }
                for (i, &c) in QUICK_SWATCHES.iter().enumerate() {
                    let sr = quick_swatch_rect(w, i);
                    if PtInRect(&sr, pt) != 0 {
                        set_rgb(&mut s, c);
                        sync_edits(w, &mut s);
                        InvalidateRect(w, std::ptr::null(), 0);
                        return 1;
                    }
                }
                0
            }
            WM_MOUSEMOVE => {
                if s.drag != DragMode::None {
                    let x = (lp & 0xffff) as i16 as i32;
                    let y = ((lp >> 16) & 0xffff) as i16 as i32;
                    match s.drag {
                        DragMode::Sv => update_from_sv_point(&mut s, sv_rect(w), x, y),
                        DragMode::Hue => update_from_hue_point(&mut s, hue_rect(w), y),
                        DragMode::None => {}
                    }
                    sync_edits(w, &mut s);
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }
                0
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if s.drag != DragMode::None {
                    s.drag = DragMode::None;
                    if GetCapture() == w {
                        ReleaseCapture();
                    }
                    return 1;
                }
                0
            }
            WM_APP_COMMIT_EDIT => {
                commit_text_field(w, &mut s, wp as i32);
                1
            }
            WM_APP_STEP_RGB => {
                let id = wp as i32;
                if (ID_R..=ID_B).contains(&id) {
                    let idx = (id - ID_R) as usize;
                    let delta = if (lp & 1) != 0 { 1 } else { -1 };
                    let step = if (lp & 2) != 0 { 10 } else { 1 };
                    let mut rgb = s.current;
                    let base = read_edit_string(w, id)
                        .trim()
                        .parse::<i32>()
                        .unwrap_or(rgb[idx] as i32)
                        .clamp(0, 255);
                    rgb[idx] = (base + delta * step).clamp(0, 255) as u8;
                    set_rgb(&mut s, rgb);
                    sync_edits(w, &mut s);
                    InvalidateRect(w, std::ptr::null(), 0);
                }
                1
            }
            WM_COMMAND => {
                let id = (wp & 0xffff) as i32;
                let notify = (wp >> 16) as u32;
                if s.sync {
                    return 1;
                }
                if id == 2 {
                    win_theme::end_modal_dialog(w, 2);
                    return 1;
                }
                if id == ID_REVERT {
                    let init = s.initial;
                    set_rgb(&mut s, init);
                    sync_edits(w, &mut s);
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }
                if id == 1 {
                    let focus = GetFocus();
                    for eid in [ID_HEX, ID_R, ID_G, ID_B] {
                        if !focus.is_null() && focus == GetDlgItem(w, eid) {
                            commit_text_field(w, &mut s, eid);
                        }
                    }
                    s.result = Some(s.current);
                    win_theme::end_modal_dialog(w, 1);
                    return 1;
                }
                if notify == EN_CHANGE && (ID_HEX..=ID_B).contains(&id) {
                    preview_typing_field(w, &mut s, id);
                    return 1;
                }
                if notify == EN_KILLFOCUS && (ID_HEX..=ID_B).contains(&id) {
                    commit_text_field(w, &mut s, id);
                    return 1;
                }
                0
            }
            _ => 0,
        }
    }
}

fn dialog_template() -> Vec<u32> {
    let mut b = Vec::<u8>::new();
    b.extend(0x80c8_08c0u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    for n in [0u16, 0, 234, 194, 0, 0] {
        b.extend(n.to_le_bytes());
    }
    for v in "GlitchTrace — Color".encode_utf16().chain(Some(0)) {
        b.extend(v.to_le_bytes());
    }
    b.extend(9u16.to_le_bytes());
    for v in "Segoe UI".encode_utf16().chain(Some(0)) {
        b.extend(v.to_le_bytes());
    }
    let mut out = vec![0u32; b.len().div_ceil(4)];
    unsafe {
        std::ptr::copy_nonoverlapping(b.as_ptr(), out.as_mut_ptr().cast(), b.len());
    }
    out
}

unsafe fn handle_modal_key(dlg: HWND, msg: &MSG) -> bool {
    unsafe {
        if msg.message != WM_KEYDOWN && msg.message != WM_SYSKEYDOWN {
            return false;
        }
        let wp = msg.wParam;
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        let alt = GetKeyState(VK_MENU as i32) < 0;
        if wp == VK_ESCAPE as usize {
            PostMessageW(dlg, WM_COMMAND, 2, 0);
            return true;
        }
        if (ctrl || alt) && wp == b'R' as usize {
            PostMessageW(dlg, WM_COMMAND, ID_REVERT as usize, 0);
            return true;
        }
        if !ctrl && !alt && (wp == VK_UP as usize || wp == VK_DOWN as usize) {
            let focus = GetFocus();
            if !focus.is_null() {
                let cid = GetDlgCtrlID(focus);
                if (ID_R..=ID_B).contains(&cid) {
                    let shift = GetKeyState(VK_SHIFT as i32) < 0;
                    let flags = (if wp == VK_UP as usize { 1isize } else { 0 })
                        | (if shift { 2 } else { 0 });
                    PostMessageW(dlg, WM_APP_STEP_RGB, cid as usize, flags);
                    return true;
                }
            }
        }
        if wp == VK_RETURN as usize {
            if ctrl {
                PostMessageW(dlg, WM_COMMAND, 1, 0);
                return true;
            }
            let focus = GetFocus();
            if !focus.is_null() && !win_theme::is_edit_control(focus) {
                let style = GetWindowLongPtrW(focus, GWL_STYLE);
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
        }
        false
    }
}

pub(crate) fn pick(
    owner: HWND,
    anchor: Option<RECT>,
    initial: [u8; 3],
) -> Result<Option<[u8; 3]>, String> {
    let clamp = if anchor.is_some() { None } else { Some(12) };
    let state = RefCell::new(State {
        initial,
        current: initial,
        h: 0.0,
        s: 0.0,
        v: 1.0,
        result: None,
        anchor,
        drag: DragMode::None,
        sync: false,
        sv_bits: Vec::new(),
        sv_hue: -1.0,
        hue_bits: Vec::new(),
        bg_brush: unsafe { CreateSolidBrush(color(BG)) },
        edit_brush: unsafe { CreateSolidBrush(color(EDIT)) },
        caption_font: std::ptr::null_mut(),
        tooltip: std::ptr::null_mut(),
        paint_cache: PaintCache::default(),
    });
    let t = dialog_template();
    unsafe {
        win_theme::run_modal_dialog(
            &t,
            owner,
            Some(proc),
            &state as *const _ as isize,
            clamp,
            |dlg, msg| handle_modal_key(dlg, msg),
        )
        .map_err(|err| format!("Could not open color picker (Win32 {err})"))?;
    }
    Ok(state.into_inner().result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectrum_and_hue_bgra_render_full_range() {
        let mut sv = Vec::new();
        let mut hue = Vec::new();
        render_sv_bgra(120.0, 32, 32, &mut sv);
        render_hue_bgra(8, 32, &mut hue);
        assert_eq!(sv.len(), 32 * 32 * 4);
        assert_eq!(hue.len(), 8 * 32 * 4);
        // Top-left SV is white, top-right is pure green (BGRA: 0, 255, 0, 255), bottom-left is black.
        assert_eq!(&sv[0..4], &[255, 255, 255, 255]);
        let tr = 31 * 4;
        assert_eq!(&sv[tr..tr + 4], &[0, 255, 0, 255]);
        let bl = 31 * 32 * 4;
        assert_eq!(&sv[bl..bl + 4], &[0, 0, 0, 255]);

        // Precomputed hue optimization matches hsv_to_rgb within 1 LSB across hues & samples.
        for hue in [0.0f32, 42.5, 180.0, 275.0, 330.0] {
            render_sv_bgra(hue, 16, 16, &mut sv);
            for y in [0usize, 5, 11, 15] {
                let val = 1.0 - (y as f32 / 15.0);
                for x in [0usize, 4, 10, 15] {
                    let sat = x as f32 / 15.0;
                    let [r, g, b] = hsv_to_rgb(hue, sat, val);
                    let idx = (y * 16 + x) * 4;
                    assert!(sv[idx].abs_diff(b) <= 1);
                    assert!(sv[idx + 1].abs_diff(g) <= 1);
                    assert!(sv[idx + 2].abs_diff(r) <= 1);
                    assert_eq!(sv[idx + 3], 255);
                }
            }
        }
    }
}
