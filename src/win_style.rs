//! Native modal Style Studio. Host mutations happen only after Apply returns.
use crate::{
    controls::{self, Value},
    core::{self, Box2},
    label_cache::LabelCache,
    presets::{LabelContent, Preset},
    style_editor::{self as model, Field, Kind},
    win_theme::{
        self, BG, ButtonKind, EDIT, EDIT_BORDER, ERROR_BG, ERROR_BORDER, ERROR_TEXT, PANEL,
        PANEL_BORDER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, VIEWPORT_BORDER, color, wide,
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
        Controls::Dialogs::*, Controls::*, Input::KeyboardAndMouse::EnableWindow,
        WindowsAndMessaging::*,
    },
};
struct Binding {
    field: Field,
    label_id: i32,
    id: i32,
    edit: i32,
}
struct State {
    draft: Preset,
    result: Option<Preset>,
    page: usize,
    children: Vec<HWND>,
    bindings: Vec<Binding>,
    cache: LabelCache,
    pixels: Vec<u8>,
    status: String,
    status_is_error: bool,
    sync: bool,
    brush: HBRUSH,
    panel: HBRUSH,
    edit: HBRUSH,
    title_font: HFONT,
    caption_font: HFONT,
}
impl Drop for State {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.brush);
            DeleteObject(self.panel);
            DeleteObject(self.edit);
            if !self.title_font.is_null() {
                DeleteObject(self.title_font);
            }
            if !self.caption_font.is_null() {
                DeleteObject(self.caption_font);
            }
        }
    }
}
unsafe fn scale(w: HWND) -> (f32, f32) {
    unsafe {
        let mut r = RECT::default();
        GetClientRect(w, &mut r);
        (r.right as f32 / 1000., r.bottom as f32 / 620.)
    }
}
unsafe fn rect(w: HWND, x: i32, y: i32, ww: i32, hh: i32) -> RECT {
    unsafe {
        let (a, b) = scale(w);
        RECT {
            left: (x as f32 * a) as i32,
            top: (y as f32 * b) as i32,
            right: ((x + ww) as f32 * a) as i32,
            bottom: ((y + hh) as f32 * b) as i32,
        }
    }
}
unsafe fn child(w: HWND, class: &str, title: &str, id: i32, r: [i32; 4], style: u32) -> HWND {
    unsafe {
        let r = rect(w, r[0], r[1], r[2], r[3]);
        let h = CreateWindowExW(
            0,
            wide(class).as_ptr(),
            wide(title).as_ptr(),
            WS_CHILD | WS_VISIBLE | style,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            w,
            id as usize as _,
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        );
        SendMessageW(h, WM_SETFONT, SendMessageW(w, WM_GETFONT, 0, 0) as usize, 1);
        h
    }
}
unsafe fn text(w: HWND, id: i32, s: &str) {
    unsafe {
        SetDlgItemTextW(w, id, wide(s).as_ptr());
    }
}
unsafe fn value_text(w: HWND, id: i32) -> String {
    unsafe {
        let mut v = [0u16; 128];
        let n = GetDlgItemTextW(w, id, v.as_mut_ptr(), v.len() as i32);
        String::from_utf16_lossy(&v[..n as usize])
    }
}
fn number(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}
unsafe fn sync_enabled(w: HWND, s: &State) {
    unsafe {
        for b in &s.bindings {
            let on = i32::from(controls::enabled(&s.draft, b.field.id));
            for id in [b.label_id, b.id] {
                let h = GetDlgItem(w, id);
                if !h.is_null() {
                    EnableWindow(h, on);
                }
            }
            if matches!(b.field.kind, Kind::Number(..)) {
                let h = GetDlgItem(w, b.edit);
                if !h.is_null() {
                    EnableWindow(h, on);
                }
            }
        }
    }
}
unsafe fn build(w: HWND, s: &mut State) {
    unsafe {
        s.sync = true;
        for h in s.children.drain(..) {
            DestroyWindow(h);
        }
        s.bindings.clear();
        for (i, field) in model::fields(s.page).into_iter().enumerate() {
            let y = 116 + i as i32 * 33;
            let label_id = 1000 + i as i32;
            let id = 300 + i as i32;
            let edit = 400 + i as i32;
            s.children.push(child(
                w,
                "STATIC",
                field.label,
                label_id,
                [582, y + 4, 148, 22],
                0,
            ));
            let v = model::get(&s.draft, field.id);
            match field.kind {
                Kind::Toggle => {
                    let h = child(
                        w,
                        "BUTTON",
                        "",
                        id,
                        [738, y + 2, 218, 24],
                        WS_TABSTOP | BS_AUTOCHECKBOX as u32,
                    );
                    SendMessageW(
                        h,
                        BM_SETCHECK,
                        usize::from(matches!(v, Value::Toggle(true))),
                        0,
                    );
                    s.children.push(h);
                }
                Kind::Choice(choices) => {
                    let h = child(
                        w,
                        "COMBOBOX",
                        "",
                        id,
                        [736, y, 222, 220],
                        WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
                    );
                    for c in choices {
                        SendMessageW(h, CB_ADDSTRING, 0, wide(c).as_ptr() as isize);
                    }
                    if let Value::Popup(v) = v {
                        SendMessageW(h, CB_SETCURSEL, (v - 1) as usize, 0);
                    }
                    s.children.push(h);
                }
                Kind::Number(lo, hi, step) => {
                    let h = child(
                        w,
                        "msctls_trackbar32",
                        "",
                        id,
                        [736, y, 142, 25],
                        WS_TABSTOP | TBS_NOTICKS,
                    );
                    SendMessageW(h, TBM_SETRANGEMIN, 0, 0);
                    SendMessageW(h, TBM_SETRANGEMAX, 0, ((hi - lo) / step).round() as isize);
                    if let Value::Number(v) = v {
                        SendMessageW(
                            h,
                            TBM_SETPOS,
                            1,
                            ((v.clamp(lo, hi) - lo) / step).round() as isize,
                        );
                    }
                    s.children.push(h);
                    s.children.push(child(
                        w,
                        "EDIT",
                        "",
                        edit,
                        [886, y + 1, 72, 23],
                        WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                    ));
                    if let Value::Number(v) = v {
                        text(w, edit, &number(v));
                    }
                }
                Kind::Color => {
                    let label = if let Value::Color(c) = v {
                        format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
                    } else {
                        String::new()
                    };
                    s.children.push(child(
                        w,
                        "BUTTON",
                        &label,
                        id,
                        [736, y, 222, 25],
                        WS_TABSTOP | BS_OWNERDRAW as u32,
                    ));
                }
            }
            s.bindings.push(Binding {
                field,
                label_id,
                id,
                edit,
            });
        }
        sync_enabled(w, s);
        s.sync = false;
        InvalidateRect(w, std::ptr::null(), 0);
    }
}
unsafe fn commit_edits(w: HWND, s: &mut State) -> Result<(), String> {
    unsafe {
        let mut candidate = s.draft.clone();
        for b in &s.bindings {
            if matches!(b.field.kind, Kind::Number(..)) {
                let value = value_text(w, b.edit)
                    .replace(',', ".")
                    .parse::<f64>()
                    .map_err(|_| format!("{}: enter a valid number", b.field.label))?;
                model::set(&mut candidate, b.field.id, Value::Number(value))
                    .map_err(|e| format!("{}: {e}", b.field.label))?;
            }
        }
        s.draft = candidate;
        Ok(())
    }
}
fn preview(s: &mut State) -> Result<(), String> {
    let mut settings = s.draft.settings.clone();
    settings.show_mask = false;
    settings.alpha_layer = false;
    settings.scale = [1.; 2];
    settings.origin = [0.; 2];
    settings.time = 1.;
    settings.frame = 25.;
    settings.interval = 0.04;
    settings.label_mode = s.draft.label_content.index();
    settings.custom_text = s.draft.custom_text.clone();
    settings.template = Some(crate::analysis::compile_template(&s.draft.text_template)?);
    settings.custom_label = None;
    settings.dynamic_labels.clear();
    let b = |x, y| Box2 {
        x0: x,
        y0: y,
        x1: x + 82.,
        y1: y + 62.,
    };
    let boxes = vec![b(110., 125.), b(335., 215.), b(480., 100.)];
    settings.history = (1..=16)
        .map(|age| {
            let n = age as f32;
            vec![
                b(110. - n * 4., 125. - n),
                b(335. + n * 3., 215. - n * 2.),
                b(480. - n * 2., 100. + n),
            ]
        })
        .collect();
    let a = crate::analysis::from_regions(boxes, None, [640, 400], &settings, &mut || true)
        .map_err(|e| format!("Preview: {e:?}"))?;
    if settings.text && crate::typography::system_labels(&settings.typography, settings.label_mode)
    {
        let t = &settings.typography;
        let key = t.font as u32 | ((t.bold as u32) << 2) | ((t.align as u32) << 3);
        for text in a.texts.iter().take(t.max_labels) {
            let raster = s.cache.get_or_try_insert_face(
                text,
                settings.text_scale,
                key,
                &t.font_family,
                || {
                    crate::win_text::rasterize_face(
                        text,
                        settings.text_scale,
                        t.font,
                        t.bold,
                        t.align,
                        &t.font_family,
                    )
                },
            )?;
            settings.dynamic_labels.push(raster);
        }
    }
    let mut input = vec![[0.035, 0.045, 0.055, 1.]; 640 * 400];
    for y in 0..400 {
        for x in 0..640 {
            if x % 40 == 0 || y % 40 == 0 {
                input[y * 640 + x] = [0.055, 0.065, 0.075, 1.];
            }
        }
    }
    let out = core::render_prepared(&input, 640, 400, &settings, &a, || true)
        .map_err(|e| format!("Preview: {e:?}"))?;
    s.pixels.clear();
    s.pixels.reserve(640 * 400 * 4);
    for p in out.pixels {
        s.pixels
            .extend([p[2], p[1], p[0], 1.].map(|v| (v.clamp(0., 1.) * 255.).round() as u8));
    }
    Ok(())
}
unsafe fn schedule(w: HWND) {
    unsafe {
        SetTimer(w, 22, 60, None);
    }
}
unsafe fn paint(w: HWND, s: &State, dc: HDC) {
    unsafe {
        let mut all = RECT::default();
        GetClientRect(w, &mut all);
        FillRect(dc, &all, s.brush);
        let base_font = SendMessageW(w, WM_GETFONT, 0, 0) as HGDIOBJ;
        let title_font = if s.title_font.is_null() {
            base_font
        } else {
            s.title_font as HGDIOBJ
        };
        let caption_font = if s.caption_font.is_null() {
            base_font
        } else {
            s.caption_font as HGDIOBJ
        };
        let old_font = SelectObject(dc, title_font);
        win_theme::draw_text(
            dc,
            rect(w, 26, 12, 460, 28),
            "GlitchTrace  /  Style Studio",
            TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(dc, caption_font);
        win_theme::draw_text(
            dc,
            rect(w, 660, 16, 314, 20),
            "Enter Apply  ·  Esc Cancel",
            TEXT_MUTED,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );
        win_theme::rounded_rect(
            dc,
            rect(w, 566, 86, 410, 444),
            12,
            PANEL,
            Some(PANEL_BORDER),
        );
        win_theme::rounded_rect(dc, rect(w, 24, 86, 526, 360), 12, PANEL, Some(PANEL_BORDER));
        let section = format!(
            "{}  ·  {} controls",
            model::PAGES[s.page].to_uppercase(),
            s.bindings.len()
        );
        win_theme::draw_text(
            dc,
            rect(w, 582, 92, 378, 16),
            &section,
            TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        let divider = rect(w, 580, 110, 382, 1);
        let div_brush = CreateSolidBrush(color(PANEL_BORDER));
        FillRect(dc, &divider, div_brush);
        DeleteObject(div_brush);
        let frame = rect(w, 30, 94, 514, 323);
        win_theme::rounded_rect(dc, frame, 6, BG, Some(VIEWPORT_BORDER));
        if !s.pixels.is_empty() {
            let r = rect(w, 31, 95, 512, 321);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: 640,
                    biHeight: -400,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..std::mem::zeroed()
                },
                ..std::mem::zeroed()
            };
            SetStretchBltMode(dc, HALFTONE);
            StretchDIBits(
                dc,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                0,
                0,
                640,
                400,
                s.pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
        win_theme::draw_text(
            dc,
            rect(w, 32, 424, 510, 16),
            "SAMPLE PREVIEW  ·  live core render  ·  commits only on Apply",
            TEXT_MUTED,
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        SelectObject(dc, base_font);
        let using_system = crate::typography::system_labels(
            &s.draft.settings.typography,
            s.draft.label_content.index(),
        );
        let font_line = if using_system {
            let family = if s.draft.settings.typography.font_family.is_empty() {
                ["Segoe UI", "Consolas", "Bahnschrift", "Arial"][s.draft.settings.typography.font]
            } else {
                &s.draft.settings.typography.font_family
            };
            let weight = if s.draft.settings.typography.bold {
                " Bold"
            } else {
                ""
            };
            format!("Font: {family}{weight}  ·  size follows Font Scale")
        } else {
            "Font: Built-in Pixel 5×7  ·  choose a font for system lettering".into()
        };
        win_theme::draw_text(
            dc,
            rect(w, 28, 454, 520, 20),
            &font_line,
            TEXT_SECONDARY,
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let status_rect = rect(w, 24, 532, 526, 46);
        if s.status_is_error {
            win_theme::rounded_rect(dc, status_rect, 8, ERROR_BG, Some(ERROR_BORDER));
            let mut inner = status_rect;
            InflateRect(&mut inner, -10, -6);
            win_theme::draw_text(dc, inner, &s.status, ERROR_TEXT, DT_WORDBREAK);
        } else {
            let mut inner = status_rect;
            inner.left += 4;
            inner.top += 4;
            win_theme::draw_text(dc, inner, &s.status, TEXT_MUTED, DT_WORDBREAK);
        }
        SelectObject(dc, caption_font);
        win_theme::draw_text(
            dc,
            rect(w, 28, 590, 350, 18),
            "Made by Nasaat",
            TEXT_MUTED,
            DT_SINGLELINE,
        );
        if !old_font.is_null() {
            SelectObject(dc, old_font);
        }
    }
}
unsafe fn choose_color(w: HWND, c: [u8; 3]) -> Result<Option<[u8; 3]>, String> {
    unsafe {
        let mut custom = [0u32; 16];
        let mut d = CHOOSECOLORW {
            lStructSize: std::mem::size_of::<CHOOSECOLORW>() as u32,
            hwndOwner: w,
            rgbResult: u32::from(c[0]) | u32::from(c[1]) << 8 | u32::from(c[2]) << 16,
            lpCustColors: custom.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..std::mem::zeroed()
        };
        if ChooseColorW(&mut d) != 0 {
            Ok(Some([
                d.rgbResult as u8,
                (d.rgbResult >> 8) as u8,
                (d.rgbResult >> 16) as u8,
            ]))
        } else {
            let e = CommDlgExtendedError();
            if e == 0 {
                Ok(None)
            } else {
                Err(format!("Color picker: {e}"))
            }
        }
    }
}
unsafe extern "system" fn proc(w: HWND, m: u32, wp: usize, lp: isize) -> isize {
    match catch_unwind(AssertUnwindSafe(|| unsafe { proc_inner(w, m, wp, lp) })) {
        Ok(value) => value,
        Err(_) => unsafe {
            EndDialog(w, 2);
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
            let controls = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            };
            InitCommonControlsEx(&controls);
            win_theme::apply_dark_chrome(w);
            let base_font = SendMessageW(w, WM_GETFONT, 0, 0) as HFONT;
            s.title_font = win_theme::derive_font(base_font, 4, FW_SEMIBOLD as i32);
            s.caption_font = win_theme::derive_font(base_font, -1, FW_NORMAL as i32);
            for (i, page) in model::PAGES.iter().enumerate() {
                child(
                    w,
                    "BUTTON",
                    page,
                    100 + i as i32,
                    [24 + i as i32 * 88, 48, 82, 28],
                    WS_TABSTOP | BS_OWNERDRAW as u32,
                );
            }
            for (id, title, r) in [
                (10, "Choose Font…", [24, 482, 168, 30]),
                (11, "Edit Text…", [202, 482, 168, 30]),
                (12, "Edit Template…", [380, 482, 170, 30]),
                (13, "Reset Look", [566, 550, 122, 32]),
                (1, "Apply", [796, 550, 86, 32]),
                (2, "Cancel", [890, 550, 86, 32]),
            ] {
                child(w, "BUTTON", title, id, r, WS_TABSTOP | BS_OWNERDRAW as u32);
            }
            build(w, &mut s);
            if let Err(e) = preview(&mut s) {
                s.status = e;
                s.status_is_error = true;
            }
            return 1;
        }
        let ptr = GetWindowLongPtrW(w, GWLP_USERDATA) as *const RefCell<State>;
        if ptr.is_null() {
            return 0;
        }
        let cell = &*ptr;
        // Modal pickers pump messages: release State before opening them so the
        // parent remains paintable and timer/nested notifications cannot alias it.
        if m == WM_COMMAND && (wp >> 16) as u32 == BN_CLICKED {
            let id = (wp & 0xffff) as i32;
            if (10..=12).contains(&id) {
                let draft = match cell.try_borrow() {
                    Ok(s) => s.draft.clone(),
                    Err(_) => return 0,
                };
                let result: Result<Option<Preset>, String> = match id {
                    10 => crate::win_font::choose(w, &draft.settings.typography).map(|choice| {
                        choice.map(|(family, bold)| {
                            let mut p = draft;
                            p.settings.typography.font_family = family;
                            p.settings.typography.bold = bold;
                            p.settings.typography.system_font = true;
                            p
                        })
                    }),
                    11 => {
                        let t = &draft.settings.typography;
                        crate::win_text::edit_for(
                            &draft.custom_text,
                            draft.settings.text_scale,
                            t.font,
                            t.bold,
                            t.align,
                            &t.font_family,
                            w.cast(),
                        )
                        .map(|choice| {
                            choice.map(|text| {
                                let mut p = draft;
                                p.custom_text = text;
                                p.label_content = LabelContent::CustomText;
                                p
                            })
                        })
                    }
                    _ => crate::win_text::edit_template_owned(
                        &draft.text_template,
                        draft.settings.text_scale,
                        w.cast(),
                    )
                    .map(|choice| {
                        choice.map(|text| {
                            let mut p = draft;
                            p.text_template = text;
                            p.label_content = LabelContent::Template;
                            p
                        })
                    }),
                };
                if let Ok(mut s) = cell.try_borrow_mut() {
                    match result {
                        Ok(Some(p)) => {
                            s.draft = p;
                            build(w, &mut s);
                            schedule(w);
                        }
                        Ok(None) => {}
                        Err(e) => {
                            s.status = e;
                            s.status_is_error = true;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                }
                return 1;
            }
            let field = if let Ok(s) = cell.try_borrow() {
                s.bindings
                    .iter()
                    .find(|b| b.id == id && matches!(b.field.kind, Kind::Color))
                    .map(|b| (b.field, model::get(&s.draft, b.field.id)))
            } else {
                None
            };
            if let Some((field, Value::Color(c))) = field {
                let result = choose_color(w, c);
                if let Ok(mut s) = cell.try_borrow_mut() {
                    match result {
                        Ok(Some(c)) => match model::set(&mut s.draft, field.id, Value::Color(c)) {
                            Ok(()) => {
                                text(w, id, &format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]));
                                schedule(w);
                            }
                            Err(e) => {
                                s.status = e;
                                s.status_is_error = true;
                            }
                        },
                        Ok(None) => {}
                        Err(e) => {
                            s.status = e;
                            s.status_is_error = true;
                        }
                    }
                    InvalidateRect(w, std::ptr::null(), 0);
                }
                return 1;
            }
        }
        let Ok(mut s) = cell.try_borrow_mut() else {
            return 0;
        };
        match m {
            WM_CLOSE => {
                EndDialog(w, 2);
                1
            }
            WM_ERASEBKGND => 1,
            WM_CTLCOLORDLG => s.brush as isize,
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let dc = wp as HDC;
                SetTextColor(dc, color(TEXT_SECONDARY));
                SetBkColor(dc, color(PANEL));
                s.panel as isize
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let dc = wp as HDC;
                SetTextColor(dc, color(TEXT_PRIMARY));
                SetBkColor(dc, color(EDIT));
                s.edit as isize
            }
            WM_DRAWITEM => {
                let d = &*(lp as *const DRAWITEMSTRUCT);
                let mut buf = [0u16; 128];
                let n = GetDlgItemTextW(w, d.CtlID as i32, buf.as_mut_ptr(), 128);
                let title = String::from_utf16_lossy(&buf[..n as usize]);
                if let Some(b) = s
                    .bindings
                    .iter()
                    .find(|b| b.id == d.CtlID as i32 && matches!(b.field.kind, Kind::Color))
                    && let Value::Color(c) = model::get(&s.draft, b.field.id)
                {
                    let disabled = d.itemState & ODS_DISABLED != 0;
                    let pressed = d.itemState & ODS_SELECTED != 0;
                    let fill = if disabled {
                        win_theme::BUTTON_DISABLED
                    } else if pressed {
                        win_theme::BUTTON_PRESSED
                    } else {
                        EDIT
                    };
                    let border = if disabled { PANEL_BORDER } else { EDIT_BORDER };
                    win_theme::rounded_rect(d.hDC, d.rcItem, 8, fill, Some(border));
                    let mut sw = d.rcItem;
                    sw.left += 8;
                    sw.right = sw.left + 24;
                    sw.top += 5;
                    sw.bottom -= 5;
                    let rgb = (u32::from(c[0]) << 16) | (u32::from(c[1]) << 8) | u32::from(c[2]);
                    win_theme::rounded_rect(d.hDC, sw, 4, rgb, Some(0x6b7788));
                    let mut text_rect = d.rcItem;
                    text_rect.left = sw.right + 6;
                    win_theme::draw_text(
                        d.hDC,
                        text_rect,
                        &title,
                        if disabled { TEXT_MUTED } else { TEXT_PRIMARY },
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                    if d.itemState & ODS_FOCUS != 0 && !disabled {
                        win_theme::draw_focus_ring(d.hDC, d.rcItem, 8);
                    }
                } else {
                    let kind = if (100..106).contains(&d.CtlID) {
                        ButtonKind::Tab {
                            active: d.CtlID as usize - 100 == s.page,
                        }
                    } else if d.CtlID == 1 {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    };
                    win_theme::draw_button(d.hDC, d.rcItem, &title, kind, d.itemState);
                }
                1
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(w, &mut ps);
                let mut r = RECT::default();
                GetClientRect(w, &mut r);
                let mem = CreateCompatibleDC(dc);
                let bitmap = CreateCompatibleBitmap(dc, r.right, r.bottom);
                if !mem.is_null() && !bitmap.is_null() {
                    let old = SelectObject(mem, bitmap);
                    paint(w, &s, mem);
                    BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
                    SelectObject(mem, old);
                } else {
                    paint(w, &s, dc);
                }
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                if !mem.is_null() {
                    DeleteDC(mem);
                }
                EndPaint(w, &ps);
                1
            }
            WM_TIMER if wp == 22 => {
                KillTimer(w, 22);
                match preview(&mut s) {
                    Ok(()) => {
                        s.status = "Sample preview updated. Apply commits only changed controls; Cancel leaves the effect untouched.".into();
                        s.status_is_error = false;
                    }
                    Err(e) => {
                        s.status = e;
                        s.status_is_error = true;
                    }
                }
                InvalidateRect(w, std::ptr::null(), 0);
                1
            }
            WM_HSCROLL => {
                if s.sync {
                    return 1;
                }
                let id = GetDlgCtrlID(lp as HWND);
                if let Some(b) = s.bindings.iter().find(|b| b.id == id)
                    && let Kind::Number(lo, hi, step) = b.field.kind
                {
                    let field = b.field;
                    let edit = b.edit;
                    let value = (lo + SendDlgItemMessageW(w, id, WM_USER, 0, 0) as f64 * step)
                        .clamp(lo, hi);
                    match model::set(&mut s.draft, field.id, Value::Number(value)) {
                        Ok(()) => {
                            s.sync = true;
                            text(w, edit, &number(value));
                            s.sync = false;
                            schedule(w);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_is_error = true;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    };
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
                    EndDialog(w, 2);
                    return 1;
                }
                if id == 1 {
                    match commit_edits(w, &mut s)
                        .and_then(|_| s.draft.validate())
                        .and_then(|_| preview(&mut s))
                    {
                        Ok(()) => {
                            s.result = Some(s.draft.clone());
                            EndDialog(w, 1);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_is_error = true;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                    return 1;
                }
                if (100..106).contains(&id) && notify == BN_CLICKED {
                    s.page = (id - 100) as usize;
                    build(w, &mut s);
                    return 1;
                }
                let mut error = None;
                if notify == BN_CLICKED && id == 13 {
                    if let Err(e) = model::reset_look(&mut s.draft) {
                        error = Some(e);
                    }
                    build(w, &mut s);
                    schedule(w);
                }
                if let Some(b) = s.bindings.iter().find(|b| b.id == id || b.edit == id) {
                    let field = b.field;
                    let edit = b.edit;
                    let control = b.id;
                    let value = match field.kind {
                        Kind::Toggle if id == control && notify == BN_CLICKED => Some(
                            Value::Toggle(SendDlgItemMessageW(w, id, BM_GETCHECK, 0, 0) != 0),
                        ),
                        Kind::Choice(_) if id == control && notify == CBN_SELCHANGE => Some(
                            Value::Popup(SendDlgItemMessageW(w, id, CB_GETCURSEL, 0, 0) as i32 + 1),
                        ),
                        Kind::Number(_, _, _) if id == edit && notify == EN_KILLFOCUS => {
                            match value_text(w, edit).replace(',', ".").parse::<f64>() {
                                Ok(v) => Some(Value::Number(v)),
                                Err(_) => {
                                    error = Some(
                                        "Enter a number; the previous valid value is retained."
                                            .into(),
                                    );
                                    s.sync = true;
                                    text(
                                        w,
                                        edit,
                                        &number(
                                            if let Value::Number(v) = model::get(&s.draft, field.id)
                                            {
                                                v
                                            } else {
                                                0.
                                            },
                                        ),
                                    );
                                    s.sync = false;
                                    None
                                }
                            }
                        }
                        _ => None,
                    };
                    if let Some(value) = value {
                        if let Err(e) = model::set(&mut s.draft, field.id, value) {
                            error = Some(e);
                            if let Value::Number(v) = model::get(&s.draft, field.id) {
                                s.sync = true;
                                text(w, edit, &number(v));
                                s.sync = false;
                            }
                        } else {
                            if let (Kind::Number(lo, hi, step), Value::Number(v)) =
                                (field.kind, value)
                            {
                                SendDlgItemMessageW(
                                    w,
                                    control,
                                    TBM_SETPOS,
                                    1,
                                    ((v.clamp(lo, hi) - lo) / step).round() as isize,
                                );
                            }
                            sync_enabled(w, &s);
                            schedule(w);
                        }
                    }
                }
                if let Some(e) = error {
                    s.status = e;
                    s.status_is_error = true;
                    InvalidateRect(w, std::ptr::null(), 0);
                }
                1
            }
            _ => 0,
        }
    }
}
pub(crate) fn edit(initial: Preset, owner: HWND) -> Result<Option<Preset>, String> {
    initial.validate()?;
    let state = RefCell::new(State {
        draft: initial,
        result: None,
        page: 0,
        children: Vec::new(),
        bindings: Vec::new(),
        cache: LabelCache::default(),
        pixels: Vec::new(),
        status:
            "Choose a page, drag a slider or enter an exact value. Preview uses a sample scene."
                .into(),
        status_is_error: false,
        sync: false,
        brush: unsafe { CreateSolidBrush(color(BG)) },
        panel: unsafe { CreateSolidBrush(color(PANEL)) },
        edit: unsafe { CreateSolidBrush(color(EDIT)) },
        title_font: std::ptr::null_mut(),
        caption_font: std::ptr::null_mut(),
    });
    let t = model::dialog_template();
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(std::ptr::null()),
            t.as_ptr().cast(),
            owner,
            Some(proc),
            &state as *const _ as isize,
        )
    };
    if result == -1 {
        return Err(format!("Could not open Style Studio ({})", unsafe {
            GetLastError()
        }));
    }
    Ok(state.into_inner().result.take())
}
