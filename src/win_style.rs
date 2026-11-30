//! Native modal Style Studio. Host mutations happen only after Apply returns.
use crate::{
    clipboard,
    controls::{self, Value},
    core::{self},
    label_cache::LabelCache,
    presets::{LabelContent, Preset},
    style_editor::{
        self as model, ChoiceStyle, CompareMode, Field, HistoryStack, Kind, PresetEntry,
        PreviewScene,
    },
    win_snapshot::SnapshotOutcome,
    win_theme::{
        self, ACCENT, ACCENT_BORDER, BG, BUTTON_DISABLED, ButtonKind, EDIT, EM_CANUNDO,
        EM_GETMODIFY, EM_SETMODIFY, EM_SETSEL, ERROR_BG, ERROR_BORDER, ERROR_TEXT, EXTENDED_FILL,
        PANEL, PANEL_BORDER, PaintCache, SS_ENDELLIPSIS, SUCCESS_BG, SUCCESS_BORDER, SUCCESS_TEXT,
        TBM_GETPOS, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, TRACK_BORDER, TRACK_CHANNEL,
        TRACK_THUMB, TRACK_THUMB_DISABLED, TRACK_THUMB_HOVER, UISF_HIDEFOCUS, VIEWPORT_BORDER,
        WM_QUERYUISTATE, color, wide,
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
            CDDS_ITEMPREPAINT, CDDS_POSTPAINT, CDDS_PREPAINT, CDIS_HOT, CDIS_SELECTED,
            CDRF_NOTIFYITEMDRAW, CDRF_NOTIFYPOSTPAINT, CDRF_SKIPDEFAULT, DRAWITEMSTRUCT,
            ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, MEASUREITEMSTRUCT,
            NM_CUSTOMDRAW, NMCUSTOMDRAW, NMHDR, ODT_COMBOBOX, TBCD_CHANNEL, TBCD_THUMB, TBCD_TICS,
            TBM_SETPOS, TBM_SETRANGEMAX, TBM_SETRANGEMIN, TBS_NOTICKS,
        },
        Input::KeyboardAndMouse::{
            EnableWindow, GetCapture, GetDoubleClickTime, GetFocus, GetKeyState, IsWindowEnabled,
            ReleaseCapture, SetCapture, SetFocus, VK_CONTROL, VK_DOWN, VK_END, VK_ESCAPE, VK_F1,
            VK_HOME, VK_LEFT, VK_MENU, VK_OEM_2, VK_OEM_4, VK_OEM_5, VK_OEM_6, VK_RETURN, VK_RIGHT,
            VK_SHIFT, VK_TAB, VK_UP,
        },
        WindowsAndMessaging::*,
    },
};

const VW: f32 = model::VIRTUAL_W;
const VH: f32 = model::VIRTUAL_H;

const WM_APP_TRACK_RESET: u32 = WM_APP + 201;
const WM_APP_EDIT_ENTER: u32 = WM_APP + 202;
const WM_APP_EDIT_STEP: u32 = WM_APP + 203;
const WM_APP_SPLIT_NUDGE: u32 = WM_APP + 204;
const WM_APP_TAB_STEP: u32 = WM_APP + 205;
const WM_APP_CYCLE_BG: u32 = WM_APP + 206;

const ID_APPLY: i32 = 1;
const ID_CANCEL: i32 = 2;
const ID_CHOOSE_FONT: i32 = 10;
const ID_EDIT_TEXT: i32 = 11;
const ID_EDIT_TEMPLATE: i32 = 12;
const ID_RESET_LOOK: i32 = 13;
const ID_PIXEL_FONT: i32 = 14;
const ID_COPY_JSON: i32 = 15;
const ID_PASTE_JSON: i32 = 16;
const ID_SNAPSHOT_DLG: i32 = 17;
const ID_UNDO: i32 = 18;
const ID_REDO: i32 = 19;
const ID_RESET_PAGE: i32 = 20;
const ID_COMPARE: i32 = 21;
const ID_PRESET_COMBO: i32 = 23;
const ID_PRESET_PREV: i32 = 24;
const ID_PRESET_NEXT: i32 = 25;
const ID_MANAGE_PRESETS: i32 = 26;
const ID_SCENE: i32 = 27;
const ID_HELP: i32 = 28;
const ID_BG_BASE: i32 = 50;
const ID_TAB_BASE: i32 = 100;

const PREVIEW_TIMER_ID: usize = 22;
const TB_ENDTRACK: u32 = 8;
const TB_THUMBTRACK: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StatusKind {
    Info,
    Success,
    Error,
}

struct Binding {
    field: Field,
    label_id: i32,
    id: i32,
    edit: i32,
    unit_id: i32,
    reset_id: i32,
    seg_count: usize,
}

fn seg_id(row: usize, idx: usize) -> i32 {
    700 + row as i32 * 8 + idx as i32
}

struct State {
    initial: Preset,
    draft: Preset,
    result: Option<Preset>,
    history: HistoryStack,
    drag_undo: Option<(i32, Preset)>,
    catalog: Vec<PresetEntry>,
    active_preset: Option<usize>,
    page: usize,
    backdrop: usize,
    scene: PreviewScene,
    compare_mode: CompareMode,
    split_ratio: f32,
    split_dragging: bool,
    last_split_click: Option<(std::time::Instant, i32)>,
    static_rects: Vec<(HWND, [i32; 4])>,
    dynamic_rects: Vec<(HWND, [i32; 4])>,
    bindings: Vec<Binding>,
    tooltip: HWND,
    cache: LabelCache,
    preview_bg: Vec<[f32; 4]>,
    preview_bg_mode: usize,
    orig_bg_mode: usize,
    orig_pixels: Vec<u8>,
    draft_pixels: Vec<u8>,
    pixels: Vec<u8>,
    status: String,
    status_kind: StatusKind,
    sync: bool,
    brush: HBRUSH,
    panel: HBRUSH,
    edit: HBRUSH,
    title_font: HFONT,
    caption_font: HFONT,
    paint_cache: PaintCache,
}

fn make_preview_bg(mode: usize) -> Vec<[f32; 4]> {
    let mut bg = vec![[0.04, 0.04, 0.04, 1.0]; 640 * 400];
    match mode {
        1 => {
            bg.fill([0.18, 0.18, 0.18, 1.0]);
            for y in 0..400 {
                if y % 40 == 0 {
                    bg[y * 640..(y + 1) * 640].fill([0.24, 0.24, 0.24, 1.0]);
                } else {
                    for x in (0..640).step_by(40) {
                        bg[y * 640 + x] = [0.24, 0.24, 0.24, 1.0];
                    }
                }
            }
        }
        2 => {
            for y in 0..400 {
                let ty = (y / 16) & 1;
                for x in 0..640 {
                    let tx = (x / 16) & 1;
                    let v = if (tx ^ ty) == 0 { 0.15 } else { 0.23 };
                    bg[y * 640 + x] = [v, v, v, 1.0];
                }
            }
        }
        _ => {
            for y in 0..400 {
                if y % 40 == 0 {
                    bg[y * 640..(y + 1) * 640].fill([0.075, 0.075, 0.075, 1.0]);
                } else {
                    for x in (0..640).step_by(40) {
                        bg[y * 640 + x] = [0.075, 0.075, 0.075, 1.0];
                    }
                }
            }
        }
    }
    bg
}

impl Drop for State {
    fn drop(&mut self) {
        unsafe {
            if !self.tooltip.is_null() {
                DestroyWindow(self.tooltip);
            }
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
        (r.right as f32 / VW, r.bottom as f32 / VH)
    }
}

fn scale_rect(sx: f32, sy: f32, x: i32, y: i32, ww: i32, hh: i32) -> RECT {
    RECT {
        left: (x as f32 * sx) as i32,
        top: (y as f32 * sy) as i32,
        right: ((x + ww) as f32 * sx) as i32,
        bottom: ((y + hh) as f32 * sy) as i32,
    }
}

unsafe fn rect(w: HWND, x: i32, y: i32, ww: i32, hh: i32) -> RECT {
    unsafe {
        let (a, b) = scale(w);
        scale_rect(a, b, x, y, ww, hh)
    }
}

unsafe fn viewport_rect(w: HWND) -> RECT {
    unsafe { rect(w, 36, 120, 496, 310) }
}

fn compare_button_title(mode: CompareMode, split_ratio: f32) -> String {
    match mode {
        CompareMode::Draft => "Compare".into(),
        CompareMode::Split => format!(
            "Split {}%",
            (split_ratio.clamp(0.05, 0.95) * 100.0).round() as i32
        ),
        CompareMode::Original => "Original".into(),
    }
}

unsafe fn sync_compare_ui(w: HWND, s: &State) {
    unsafe {
        let ctrl = GetDlgItem(w, ID_COMPARE);
        if !ctrl.is_null() {
            let label = compare_button_title(s.compare_mode, s.split_ratio);
            SetDlgItemTextW(w, ID_COMPARE, wide(&label).as_ptr());
            InvalidateRect(ctrl, std::ptr::null(), 0);
        }
    }
}

unsafe fn exit_original_compare(w: HWND, s: &mut State) {
    if s.compare_mode == CompareMode::Original {
        s.compare_mode = CompareMode::Draft;
        s.split_dragging = false;
        unsafe {
            sync_compare_ui(w, s);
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
        SendDlgItemMessageW(w, id, EM_SETMODIFY, 0, 0);
    }
}

unsafe fn value_text(w: HWND, id: i32) -> String {
    unsafe {
        let mut v = [0u16; 128];
        let n = GetDlgItemTextW(w, id, v.as_mut_ptr(), v.len() as i32);
        String::from_utf16_lossy(&v[..n as usize])
    }
}

unsafe fn add_static_ctrl(
    w: HWND,
    s: &mut State,
    class: &str,
    title: &str,
    id: i32,
    r: [i32; 4],
    style: u32,
) -> HWND {
    unsafe {
        let h = child(w, class, title, id, r, style);
        s.static_rects.push((h, r));
        h
    }
}

unsafe fn add_dynamic_ctrl(
    w: HWND,
    s: &mut State,
    class: &str,
    title: &str,
    id: i32,
    r: [i32; 4],
    style: u32,
) -> HWND {
    unsafe {
        let h = child(w, class, title, id, r, style);
        s.dynamic_rects.push((h, r));
        h
    }
}

unsafe fn reposition_layout(w: HWND, s: &State) {
    unsafe {
        let (sx, sy) = scale(w);
        for &(h, r) in s.static_rects.iter().chain(s.dynamic_rects.iter()) {
            if !h.is_null() && IsWindow(h) != 0 {
                let rc = scale_rect(sx, sy, r[0], r[1], r[2], r[3]);
                SetWindowPos(
                    h,
                    std::ptr::null_mut(),
                    rc.left,
                    rc.top,
                    (rc.right - rc.left).max(1),
                    (rc.bottom - rc.top).max(1),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }
}

unsafe fn sync_preset_match(w: HWND, s: &mut State, preserve_look: bool) {
    unsafe {
        if let Some(idx) = model::matching_catalog_index(&s.catalog, &s.draft) {
            s.active_preset = Some(idx);
        } else if !preserve_look {
            s.active_preset = None;
        }
        let combo = GetDlgItem(w, ID_PRESET_COMBO);
        if !combo.is_null() {
            let sel = s.active_preset.map_or(-1isize, |i| i as isize);
            SendMessageW(combo, CB_SETCURSEL, sel as usize, 0);
            InvalidateRect(combo, std::ptr::null(), 0);
        }
    }
}

unsafe fn refresh_presets(w: HWND, s: &mut State, preserve_look: bool) {
    unsafe {
        s.catalog = model::load_catalog();
        let combo = GetDlgItem(w, ID_PRESET_COMBO);
        if !combo.is_null() {
            SendMessageW(combo, WM_SETREDRAW, 0, 0);
            SendMessageW(combo, CB_RESETCONTENT, 0, 0);
            for entry in &s.catalog {
                SendMessageW(combo, CB_ADDSTRING, 0, wide(&entry.name).as_ptr() as isize);
            }
            SendMessageW(combo, WM_SETREDRAW, 1, 0);
        }
        sync_preset_match(w, s, preserve_look);
    }
}

unsafe fn sync_enabled(w: HWND, s: &State) {
    unsafe {
        for b in &s.bindings {
            let on = i32::from(controls::enabled(&s.draft, b.field.id));
            for id in [b.label_id, b.id] {
                let h = GetDlgItem(w, id);
                if !h.is_null() && IsWindowEnabled(h) != on {
                    EnableWindow(h, on);
                }
            }
            if matches!(b.field.kind, Kind::Number(..) | Kind::Color) {
                for id in [b.edit, b.unit_id] {
                    let h = GetDlgItem(w, id);
                    if !h.is_null() && IsWindowEnabled(h) != on {
                        EnableWindow(h, on);
                    }
                }
            }
            for k in 0..b.seg_count {
                let row = (b.id - 300) as usize;
                let h = GetDlgItem(w, seg_id(row, k));
                if !h.is_null() && IsWindowEnabled(h) != on {
                    EnableWindow(h, on);
                }
            }
            let modified = b.field.is_modified(&s.draft);
            let reset_on = i32::from(on != 0 && modified);
            let rh = GetDlgItem(w, b.reset_id);
            if !rh.is_null() && IsWindowEnabled(rh) != reset_on {
                EnableWindow(rh, reset_on);
                InvalidateRect(rh, std::ptr::null(), 0);
            }
        }
        let undo_h = GetDlgItem(w, ID_UNDO);
        if !undo_h.is_null() {
            EnableWindow(undo_h, i32::from(s.history.can_undo()));
        }
        let redo_h = GetDlgItem(w, ID_REDO);
        if !redo_h.is_null() {
            EnableWindow(redo_h, i32::from(s.history.can_redo()));
        }
        let page_mod = model::page_diff_count(&s.draft, &Preset::default(), s.page) > 0;
        let rp_h = GetDlgItem(w, ID_RESET_PAGE);
        if !rp_h.is_null() {
            EnableWindow(rp_h, i32::from(page_mod));
        }
        let pix_on = i32::from(
            s.draft.settings.typography.system_font
                || !s.draft.settings.typography.font_family.is_empty()
                || s.draft.settings.typography.bold,
        );
        let pix_h = GetDlgItem(w, ID_PIXEL_FONT);
        if !pix_h.is_null() {
            EnableWindow(pix_h, pix_on);
        }
        let has_catalog = i32::from(!s.catalog.is_empty());
        for id in [ID_PRESET_PREV, ID_PRESET_NEXT] {
            let h = GetDlgItem(w, id);
            if !h.is_null() {
                EnableWindow(h, has_catalog);
            }
        }
        for i in 0..model::PAGES.len() {
            let tab = GetDlgItem(w, ID_TAB_BASE + i as i32);
            if !tab.is_null() {
                InvalidateRect(tab, std::ptr::null(), 0);
            }
        }
    }
}

unsafe fn build(w: HWND, s: &mut State) {
    unsafe {
        let prev_focus = GetFocus();
        let prev_focus_id = if !prev_focus.is_null() && IsChild(w, prev_focus) != 0 {
            Some(GetDlgCtrlID(prev_focus))
        } else {
            None
        };
        s.sync = true;
        if !s.tooltip.is_null() {
            DestroyWindow(s.tooltip);
        }
        s.tooltip = win_theme::create_tooltip(w);
        for (h, _) in s.dynamic_rects.drain(..) {
            DestroyWindow(h);
        }
        s.bindings.clear();
        for (i, field) in model::fields(s.page).into_iter().enumerate() {
            let y = 126 + i as i32 * 33;
            let label_id = 1000 + i as i32;
            let id = 300 + i as i32;
            let edit = 400 + i as i32;
            let unit_id = 500 + i as i32;
            let reset_id = 600 + i as i32;
            let mut seg_count = 0;

            add_dynamic_ctrl(
                w,
                s,
                "STATIC",
                field.label,
                label_id,
                [576, y + 4, 130, 20],
                SS_ENDELLIPSIS,
            );

            let v = model::get(&s.draft, field.id);
            match field.kind {
                Kind::Toggle => {
                    let on = matches!(v, Value::Toggle(true));
                    let a11y_title = format!("{}: {}", field.label, if on { "On" } else { "Off" });
                    let h = add_dynamic_ctrl(
                        w,
                        s,
                        "BUTTON",
                        &a11y_title,
                        id,
                        [712, y + 1, 96, 24],
                        WS_TABSTOP | BS_OWNERDRAW as u32,
                    );
                    win_theme::attach_interactive_button(h);
                    win_theme::add_tooltip(
                        s.tooltip,
                        h,
                        &format!(
                            "Toggle {} (Default: {})",
                            field.label,
                            field.format_default()
                        ),
                    );
                }
                Kind::Choice(choices) => match field.choice_style() {
                    Some(ChoiceStyle::Segmented) => {
                        seg_count = choices.len();
                        let total_w = 302;
                        let gap = 3;
                        let count = choices.len() as i32;
                        let seg_w = (total_w - gap * (count - 1)) / count;
                        for (k, choice) in choices.iter().enumerate() {
                            let sx = 712 + k as i32 * (seg_w + gap);
                            let w_last = if k + 1 == choices.len() {
                                712 + total_w - sx
                            } else {
                                seg_w
                            };
                            let h = add_dynamic_ctrl(
                                w,
                                s,
                                "BUTTON",
                                choice,
                                seg_id(i, k),
                                [sx, y + 1, w_last, 24],
                                WS_TABSTOP | BS_OWNERDRAW as u32,
                            );
                            win_theme::attach_interactive_button(h);
                            win_theme::add_tooltip(
                                s.tooltip,
                                h,
                                &format!(
                                    "{}: {} (Default: {}) — Left/Right arrows switch",
                                    field.label,
                                    choice,
                                    field.format_default()
                                ),
                            );
                        }
                    }
                    _ => {
                        let h = add_dynamic_ctrl(
                            w,
                            s,
                            "COMBOBOX",
                            "",
                            id,
                            [712, y, 302, 240],
                            WS_TABSTOP
                                | WS_VSCROLL
                                | CBS_DROPDOWNLIST as u32
                                | CBS_OWNERDRAWFIXED as u32
                                | CBS_HASSTRINGS as u32,
                        );
                        win_theme::apply_control_theme(h, "DarkMode_CFD");
                        for c in choices {
                            SendMessageW(h, CB_ADDSTRING, 0, wide(c).as_ptr() as isize);
                        }
                        if let Value::Popup(v) = v {
                            SendMessageW(h, CB_SETCURSEL, (v - 1) as usize, 0);
                        }
                        win_theme::add_tooltip(
                            s.tooltip,
                            h,
                            &format!(
                                "Select {} (Default: {})",
                                field.label,
                                field.format_default()
                            ),
                        );
                    }
                },
                Kind::Number(lo, hi, step) => {
                    let h = add_dynamic_ctrl(
                        w,
                        s,
                        "msctls_trackbar32",
                        "",
                        id,
                        [712, y, 204, 25],
                        WS_TABSTOP | TBS_NOTICKS,
                    );
                    win_theme::apply_control_theme(h, "DarkMode_Explorer");
                    SendMessageW(h, TBM_SETRANGEMIN, 0, 0);
                    SendMessageW(h, TBM_SETRANGEMAX, 0, ((hi - lo) / step).round() as isize);
                    if let Value::Number(val) = v {
                        SendMessageW(
                            h,
                            TBM_SETPOS,
                            1,
                            ((val.clamp(lo, hi) - lo) / step).round() as isize,
                        );
                    }
                    win_theme::attach_trackbar_double_click(h, w, id, WM_APP_TRACK_RESET);
                    win_theme::add_tooltip(
                        s.tooltip,
                        h,
                        &format!(
                            "Double-click or Ctrl+click slider to reset {} to {} (Shift+Wheel for fine step)",
                            field.label,
                            field.format_default()
                        ),
                    );

                    let eh = add_dynamic_ctrl(
                        w,
                        s,
                        "EDIT",
                        "",
                        edit,
                        [922, y + 1, 62, 23],
                        WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                    );
                    SetWindowLongPtrW(eh, GWLP_USERDATA, 1);
                    win_theme::attach_edit_enhancements(eh, w, edit, WM_APP_EDIT_ENTER);
                    if let Value::Number(val) = v {
                        text(w, edit, &model::format_number(val));
                    }
                    win_theme::add_tooltip(
                        s.tooltip,
                        eh,
                        "Exact value (Enter previews; extended values beyond slider rail allowed)",
                    );

                    if !field.unit().is_empty() {
                        add_dynamic_ctrl(
                            w,
                            s,
                            "STATIC",
                            field.unit(),
                            unit_id,
                            [988, y + 4, 26, 18],
                            0,
                        );
                    }
                }
                Kind::Color => {
                    let hex = if let Value::Color(c) = v {
                        model::format_hex(c)
                    } else {
                        String::new()
                    };
                    let swatch_title = format!("{} color {}", field.label, hex);
                    let h = add_dynamic_ctrl(
                        w,
                        s,
                        "BUTTON",
                        &swatch_title,
                        id,
                        [712, y + 1, 46, 24],
                        WS_TABSTOP | BS_OWNERDRAW as u32,
                    );
                    win_theme::attach_interactive_button(h);
                    win_theme::add_tooltip(
                        s.tooltip,
                        h,
                        &format!(
                            "Click swatch to open themed Color Picker (Default: {})",
                            field.format_default()
                        ),
                    );

                    let eh = add_dynamic_ctrl(
                        w,
                        s,
                        "EDIT",
                        "",
                        edit,
                        [764, y + 1, 174, 23],
                        WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
                    );
                    text(w, edit, &hex);
                    win_theme::attach_edit_enhancements(eh, w, edit, WM_APP_EDIT_ENTER);
                    win_theme::add_tooltip(
                        s.tooltip,
                        eh,
                        "#RRGGBB, 0xRRGGBB, rgb(r,g,b), or R,G,B — press Enter to preview",
                    );

                    let ph = add_dynamic_ctrl(
                        w,
                        s,
                        "BUTTON",
                        "Pick…",
                        unit_id,
                        [944, y + 1, 70, 24],
                        WS_TABSTOP | BS_OWNERDRAW as u32,
                    );
                    win_theme::attach_interactive_button(ph);
                    win_theme::add_tooltip(s.tooltip, ph, "Open dark Color Picker");
                }
            }

            let reset_title = format!("Reset {}", field.label);
            let rh = add_dynamic_ctrl(
                w,
                s,
                "BUTTON",
                &reset_title,
                reset_id,
                [1020, y + 1, 24, 24],
                WS_TABSTOP | BS_OWNERDRAW as u32,
            );
            win_theme::attach_interactive_button(rh);
            win_theme::add_tooltip(
                s.tooltip,
                rh,
                &format!("Reset {} to {}", field.label, field.format_default()),
            );

            s.bindings.push(Binding {
                field,
                label_id,
                id,
                edit,
                unit_id,
                reset_id,
                seg_count,
            });
        }
        register_static_tooltips(w, s.tooltip);
        sync_enabled(w, s);
        s.sync = false;
        if IsWindowVisible(w) != 0
            && let Some(fid) = prev_focus_id
        {
            let cur = GetFocus();
            if cur.is_null() || cur == w {
                let target = GetDlgItem(w, fid);
                let fallback = GetDlgItem(w, ID_TAB_BASE + s.page as i32);
                if !target.is_null() && IsWindowEnabled(target) != 0 {
                    SetFocus(target);
                } else if !fallback.is_null() {
                    SetFocus(fallback);
                }
            }
        }
        InvalidateRect(w, std::ptr::null(), 0);
    }
}

unsafe fn register_static_tooltips(w: HWND, tip: HWND) {
    unsafe {
        for (id, msg) in [
            (
                ID_PRESET_COMBO,
                "Switch saved preset, My Default, or Text Look with live preview",
            ),
            (ID_PRESET_PREV, "Previous preset or look (Alt+Left)"),
            (ID_PRESET_NEXT, "Next preset or look (Alt+Right)"),
            (
                ID_MANAGE_PRESETS,
                "Open Manage Presets (save, rename, duplicate, Set Default)",
            ),
            (ID_PIXEL_FONT, "Revert to built-in 5x7 pixel font"),
            (ID_COPY_JSON, "Copy schema-1 JSON snapshot to clipboard"),
            (
                ID_PASTE_JSON,
                "Paste & preview JSON snapshot from clipboard",
            ),
            (
                ID_SNAPSHOT_DLG,
                "Open JSON snapshot editor, import/export & My Default promoter",
            ),
            (ID_UNDO, "Undo last edit in Style Studio (Ctrl+Z)"),
            (ID_REDO, "Redo undone edit in Style Studio (Ctrl+Y)"),
            (
                ID_RESET_PAGE,
                "Reset all controls on this tab to GlitchTrace Default",
            ),
            (
                ID_RESET_LOOK,
                "Reset all 6 appearance tabs to GlitchTrace Default",
            ),
            (
                ID_COMPARE,
                "Cycle preview compare mode: Draft / Split Wipe / Original (\\; [ ] nudges split)",
            ),
            (
                ID_SCENE,
                "Cycle synthetic preview scene: Trio / Cluster (overlap) / Edges (M)",
            ),
            (
                ID_HELP,
                "Open Style Studio keyboard & mouse shortcuts (? or F1)",
            ),
        ] {
            let h = GetDlgItem(w, id);
            if !h.is_null() {
                win_theme::add_tooltip(tip, h, msg);
            }
        }
    }
}

unsafe fn sync_binding_controls(w: HWND, s: &mut State, b_idx: usize) {
    unsafe {
        let b = &s.bindings[b_idx];
        let v = model::get(&s.draft, b.field.id);
        s.sync = true;
        match (b.field.kind, v) {
            (Kind::Number(lo, hi, step), Value::Number(val)) => {
                let h = GetDlgItem(w, b.id);
                if !h.is_null() {
                    SendMessageW(
                        h,
                        TBM_SETPOS,
                        1,
                        ((val.clamp(lo, hi) - lo) / step).round() as isize,
                    );
                    InvalidateRect(h, std::ptr::null(), 0);
                }
                text(w, b.edit, &model::format_number(val));
            }
            (Kind::Toggle, Value::Toggle(on)) => {
                let a11y_title = format!("{}: {}", b.field.label, if on { "On" } else { "Off" });
                SetDlgItemTextW(w, b.id, wide(&a11y_title).as_ptr());
                let h = GetDlgItem(w, b.id);
                if !h.is_null() {
                    InvalidateRect(h, std::ptr::null(), 0);
                }
            }
            (Kind::Choice(_), Value::Popup(idx)) => {
                if b.seg_count > 0 {
                    let row = (b.id - 300) as usize;
                    for k in 0..b.seg_count {
                        let sh = GetDlgItem(w, seg_id(row, k));
                        if !sh.is_null() {
                            InvalidateRect(sh, std::ptr::null(), 0);
                        }
                    }
                } else {
                    SendDlgItemMessageW(w, b.id, CB_SETCURSEL, (idx - 1) as usize, 0);
                }
            }
            (Kind::Color, Value::Color(c)) => {
                let hex = model::format_hex(c);
                let swatch_title = format!("{} color {hex}", b.field.label);
                SetDlgItemTextW(w, b.id, wide(&swatch_title).as_ptr());
                text(w, b.edit, &hex);
                let h = GetDlgItem(w, b.id);
                if !h.is_null() {
                    InvalidateRect(h, std::ptr::null(), 0);
                }
            }
            _ => {}
        }
        s.sync = false;
    }
}

unsafe fn commit_inline_edit(w: HWND, s: &mut State, edit_id: i32) -> Result<bool, String> {
    unsafe {
        let Some(b_idx) = s.bindings.iter().position(|b| b.edit == edit_id) else {
            return Ok(false);
        };
        let field = s.bindings[b_idx].field;
        let raw = value_text(w, edit_id);
        let parsed = match field.kind {
            Kind::Number(..) => {
                let v = model::parse_numeric_input(&raw, field.unit())
                    .ok_or_else(|| format!("{}: enter a valid number", field.label))?;
                Value::Number(v)
            }
            Kind::Color => {
                let c = model::parse_hex_or_rgb(&raw)
                    .ok_or_else(|| format!("{}: enter #RRGGBB, rgb(), or R,G,B", field.label))?;
                Value::Color(c)
            }
            _ => return Ok(false),
        };
        let prev = s.draft.clone();
        if let Err(e) = model::set(&mut s.draft, field.id, parsed) {
            // Preserve invalid text + EM_GETMODIFY so Apply/tab switches still block instead of silently reverting.
            return Err(format!("{}: {e}", field.label));
        }
        s.history.record(prev, &s.draft);
        if s.compare_mode == CompareMode::Original {
            s.compare_mode = CompareMode::Draft;
        }
        sync_binding_controls(w, s, b_idx);
        sync_preset_match(w, s, false);
        sync_enabled(w, s);
        Ok(true)
    }
}

unsafe fn focus_invalid_edit(w: HWND, eid: i32) {
    unsafe {
        if IsWindowVisible(w) != 0 {
            let eh = GetDlgItem(w, eid);
            if !eh.is_null() && IsWindowEnabled(eh) != 0 {
                SetFocus(eh);
                SendMessageW(eh, EM_SETSEL, 0, -1);
            }
        }
    }
}

unsafe fn commit_all_edits(w: HWND, s: &mut State) -> Result<bool, String> {
    unsafe {
        let prev = s.draft.clone();
        let mut candidate = s.draft.clone();
        let mut modified_edits = Vec::new();
        for b in &s.bindings {
            if !matches!(b.field.kind, Kind::Number(..) | Kind::Color) {
                continue;
            }
            if SendDlgItemMessageW(w, b.edit, EM_GETMODIFY, 0, 0) == 0 {
                continue;
            }
            let res: Result<(), String> = match b.field.kind {
                Kind::Number(..) => {
                    match model::parse_numeric_input(&value_text(w, b.edit), b.field.unit()) {
                        Some(value) => model::set(&mut candidate, b.field.id, Value::Number(value))
                            .map_err(|e| format!("{}: {e}", b.field.label)),
                        None => Err(format!("{}: enter a valid number", b.field.label)),
                    }
                }
                Kind::Color => match model::parse_hex_or_rgb(&value_text(w, b.edit)) {
                    Some(c) => model::set(&mut candidate, b.field.id, Value::Color(c))
                        .map_err(|e| format!("{}: {e}", b.field.label)),
                    None => Err(format!("{}: enter #RRGGBB, rgb(), or R,G,B", b.field.label)),
                },
                _ => Ok(()),
            };
            if let Err(err) = res {
                focus_invalid_edit(w, b.edit);
                return Err(err);
            }
            modified_edits.push(b.edit);
        }
        let changed = !modified_edits.is_empty();
        if changed {
            s.draft = candidate;
            s.history.record(prev, &s.draft);
            sync_preset_match(w, s, false);
            for eid in modified_edits {
                SendDlgItemMessageW(w, eid, EM_SETMODIFY, 0, 0);
            }
        }
        Ok(changed)
    }
}

fn resolve_snapshot_outcome(
    base: &Preset,
    outcome: SnapshotOutcome,
    replace_msg: &str,
) -> Result<(Preset, String), String> {
    match outcome {
        SnapshotOutcome::ReplaceAll(p) => Ok((p, replace_msg.to_owned())),
        SnapshotOutcome::ApplyLook(p) => model::merge_appearance_look(base, &p).map(|merged| {
            (
                merged,
                "Applied visual look from snapshot (Detection & Text preserved).".to_owned(),
            )
        }),
    }
}

fn render_snapshot_bgra(
    src: &Preset,
    scene: PreviewScene,
    preview_bg: &[[f32; 4]],
    cache: &mut LabelCache,
    pixels: &mut Vec<u8>,
) -> Result<(), String> {
    let mut settings = src.settings.clone();
    settings.show_mask = false;
    settings.alpha_layer = false;
    settings.scale = [1.; 2];
    settings.origin = [0.; 2];
    settings.time = 1.;
    settings.frame = 25.;
    settings.interval = 0.04;
    settings.label_mode = src.label_content.index();
    settings.custom_text = src.custom_text.clone();
    settings.template = Some(crate::analysis::compile_template(&src.text_template)?);
    settings.custom_label = None;
    settings.dynamic_labels.clear();
    let (boxes, history) = scene.sample();
    settings.history = history;
    let a = crate::analysis::from_regions(boxes, None, [640, 400], &settings, &mut || true)
        .map_err(|e| format!("Preview: {e:?}"))?;
    if settings.text && crate::typography::system_labels(&settings.typography, settings.label_mode)
    {
        let t = &settings.typography;
        let key = t.font as u32 | ((t.bold as u32) << 2) | ((t.align as u32) << 3);
        for text in a.texts.iter().take(t.max_labels) {
            let raster = cache.get_or_try_insert_face(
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
    let out = core::render_prepared(preview_bg, 640, 400, &settings, &a, || true)
        .map_err(|e| format!("Preview: {e:?}"))?;
    pixels.resize(out.pixels.len() * 4, 255);
    for (p, dst) in out
        .pixels
        .iter()
        .zip(pixels.as_chunks_mut::<4>().0.iter_mut())
    {
        dst[0] = (p[2].clamp(0., 1.) * 255.).round() as u8;
        dst[1] = (p[1].clamp(0., 1.) * 255.).round() as u8;
        dst[2] = (p[0].clamp(0., 1.) * 255.).round() as u8;
        dst[3] = 255;
    }
    Ok(())
}

fn active_display_pixels(s: &State) -> &[u8] {
    match s.compare_mode {
        CompareMode::Draft => &s.draft_pixels,
        CompareMode::Original => {
            if s.orig_pixels.is_empty() {
                &s.draft_pixels
            } else {
                &s.orig_pixels
            }
        }
        CompareMode::Split => &s.pixels,
    }
}

fn compose_display_pixels(s: &mut State) {
    if s.compare_mode == CompareMode::Split {
        model::composite_split_preview_into(
            &s.orig_pixels,
            &s.draft_pixels,
            640,
            400,
            s.split_ratio,
            &mut s.pixels,
        );
    }
}

fn preview(s: &mut State) -> Result<(), String> {
    if s.preview_bg_mode != s.backdrop {
        s.preview_bg = make_preview_bg(s.backdrop);
        s.preview_bg_mode = s.backdrop;
    }
    if s.compare_mode != CompareMode::Draft
        && (s.orig_pixels.is_empty() || s.orig_bg_mode != s.backdrop)
    {
        render_snapshot_bgra(
            &s.initial,
            s.scene,
            &s.preview_bg,
            &mut s.cache,
            &mut s.orig_pixels,
        )?;
        s.orig_bg_mode = s.backdrop;
    }
    if s.compare_mode != CompareMode::Original || s.draft_pixels.is_empty() {
        render_snapshot_bgra(
            &s.draft,
            s.scene,
            &s.preview_bg,
            &mut s.cache,
            &mut s.draft_pixels,
        )?;
    }
    compose_display_pixels(s);
    Ok(())
}

unsafe fn schedule(w: HWND) {
    unsafe {
        KillTimer(w, PREVIEW_TIMER_ID);
        SetTimer(w, PREVIEW_TIMER_ID, 50, None);
    }
}

unsafe fn draw_trackbar_custom(w: HWND, s: &State, nm: &mut NMCUSTOMDRAW) -> isize {
    unsafe {
        match nm.dwDrawStage {
            CDDS_PREPAINT => (CDRF_NOTIFYITEMDRAW | CDRF_NOTIFYPOSTPAINT) as isize,
            CDDS_POSTPAINT => {
                let ctrl = nm.hdr.hwndFrom;
                if IsWindowEnabled(ctrl) != 0
                    && GetFocus() == ctrl
                    && (SendMessageW(ctrl, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS) == 0
                {
                    let mut rc = RECT::default();
                    GetClientRect(ctrl, &mut rc);
                    win_theme::draw_focus_ring(nm.hdc, rc, 6);
                }
                CDRF_SKIPDEFAULT as isize
            }
            CDDS_ITEMPREPAINT => match nm.dwItemSpec as u32 {
                TBCD_TICS => CDRF_SKIPDEFAULT as isize,
                TBCD_CHANNEL => {
                    let ctrl = nm.hdr.hwndFrom;
                    let enabled = IsWindowEnabled(ctrl) != 0;
                    let cy = (nm.rc.top + nm.rc.bottom) / 2;
                    let bar = RECT {
                        left: nm.rc.left,
                        top: cy - 3,
                        right: nm.rc.right,
                        bottom: cy + 3,
                    };
                    win_theme::rounded_rect(
                        nm.hdc,
                        bar,
                        4,
                        TRACK_CHANNEL,
                        Some(if enabled { TRACK_BORDER } else { PANEL_BORDER }),
                    );
                    if let Some(b) = s.bindings.iter().find(|b| b.id == nm.hdr.idFrom as i32)
                        && let (Kind::Number(lo, hi, _), Value::Number(val)) =
                            (b.field.kind, model::get(&s.draft, b.field.id))
                    {
                        let span = (hi - lo).max(1e-6);
                        let norm = ((val - lo) / span).clamp(0.0, 1.0);
                        let extended = val < lo - 1e-4 || val > hi + 1e-4;
                        let bw = (bar.right - bar.left).max(1);
                        let fill_right = bar.left + (bw as f64 * norm).round() as i32;
                        if fill_right > bar.left + 2 {
                            let fill = RECT {
                                left: bar.left + 1,
                                top: bar.top + 1,
                                right: fill_right.min(bar.right - 1),
                                bottom: bar.bottom - 1,
                            };
                            let fill_col = if !enabled {
                                BUTTON_DISABLED
                            } else if extended {
                                EXTENDED_FILL
                            } else {
                                ACCENT
                            };
                            win_theme::rounded_rect(nm.hdc, fill, 2, fill_col, None);
                        }
                        if let Value::Number(def_val) = b.field.default_value() {
                            let def_norm = ((def_val - lo) / span).clamp(0.0, 1.0);
                            let dx = bar.left + (bw as f64 * def_norm).round() as i32;
                            let tick = RECT {
                                left: dx - 1,
                                top: bar.top - 2,
                                right: dx + 1,
                                bottom: bar.bottom + 2,
                            };
                            win_theme::fill_rect(
                                nm.hdc,
                                tick,
                                if enabled { TEXT_MUTED } else { PANEL_BORDER },
                            );
                        }
                    }
                    CDRF_SKIPDEFAULT as isize
                }
                TBCD_THUMB => {
                    let ctrl = nm.hdr.hwndFrom;
                    let enabled = IsWindowEnabled(ctrl) != 0;
                    let focused = GetFocus() == ctrl;
                    let hot = (nm.uItemState & (CDIS_HOT | CDIS_SELECTED)) != 0;
                    let mut tr = nm.rc;
                    let cx = (tr.left + tr.right) / 2;
                    let cy = (tr.top + tr.bottom) / 2;
                    let hw = ((tr.right - tr.left) / 2).clamp(5, 7);
                    let hh = ((tr.bottom - tr.top) / 2).clamp(7, 9);
                    tr = RECT {
                        left: cx - hw,
                        top: cy - hh,
                        right: cx + hw,
                        bottom: cy + hh,
                    };
                    let fill = if !enabled {
                        TRACK_THUMB_DISABLED
                    } else if hot {
                        TRACK_THUMB_HOVER
                    } else {
                        TRACK_THUMB
                    };
                    let border = if !enabled {
                        PANEL_BORDER
                    } else if focused || (nm.uItemState & CDIS_SELECTED) != 0 {
                        ACCENT_BORDER
                    } else {
                        BG
                    };
                    win_theme::rounded_rect(nm.hdc, tr, 6, fill, Some(border));
                    let _ = w;
                    CDRF_SKIPDEFAULT as isize
                }
                _ => 0,
            },
            _ => 0,
        }
    }
}

unsafe fn paint(w: HWND, s: &State, dc: HDC) {
    unsafe {
        let mut all = RECT::default();
        GetClientRect(w, &mut all);
        let (sx, sy) = (all.right as f32 / VW, all.bottom as f32 / VH);
        let sr = |x, y, ww, hh| scale_rect(sx, sy, x, y, ww, hh);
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
            sr(24, 10, 460, 28),
            "GlitchTrace  /  Style Studio",
            TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(dc, caption_font);
        win_theme::draw_text(
            dc,
            sr(600, 14, 456, 20),
            "Enter Edit  ·  Ctrl+Enter Apply  ·  Esc Cancel",
            TEXT_MUTED,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );

        // Preview card and Inspector card
        win_theme::rounded_rect(dc, sr(24, 84, 520, 372), 12, PANEL, Some(PANEL_BORDER));
        win_theme::rounded_rect(dc, sr(560, 84, 496, 456), 12, PANEL, Some(PANEL_BORDER));

        // Preview header inside Preview card
        let (preview_tag, tag_col) = match s.compare_mode {
            CompareMode::Draft => ("SAMPLE PREVIEW", TEXT_MUTED),
            CompareMode::Split => ("SPLIT COMPARE", EXTENDED_FILL),
            CompareMode::Original => ("ORIGINAL SNAPSHOT", EXTENDED_FILL),
        };
        win_theme::draw_text(
            dc,
            sr(36, 92, 126, 20),
            preview_tag,
            tag_col,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Preview viewport (exact 1.6:1 aspect ratio: 496 x 310)
        let frame = sr(35, 119, 498, 312);
        win_theme::rounded_rect(dc, frame, 6, BG, Some(VIEWPORT_BORDER));
        let disp = active_display_pixels(s);
        if !disp.is_empty() {
            let r = sr(36, 120, 496, 310);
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
                disp.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
        if s.compare_mode == CompareMode::Split {
            let orig_tag = sr(42, 126, 50, 18);
            win_theme::rounded_rect(dc, orig_tag, 4, BG, Some(PANEL_BORDER));
            win_theme::draw_text(
                dc,
                orig_tag,
                "ORIG",
                TEXT_SECONDARY,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            let draft_tag = sr(476, 126, 50, 18);
            win_theme::rounded_rect(dc, draft_tag, 4, BG, Some(PANEL_BORDER));
            win_theme::draw_text(
                dc,
                draft_tag,
                "DRAFT",
                TEXT_PRIMARY,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }

        let active_src = if s.compare_mode == CompareMode::Original {
            &s.initial
        } else {
            &s.draft
        };
        let using_system = crate::typography::system_labels(
            &active_src.settings.typography,
            active_src.label_content.index(),
        );
        let font_line = if using_system {
            let family = if active_src.settings.typography.font_family.is_empty() {
                ["Segoe UI", "Consolas", "Bahnschrift", "Arial"]
                    [active_src.settings.typography.font]
            } else {
                &active_src.settings.typography.font_family
            };
            let weight = if active_src.settings.typography.bold {
                " Bold"
            } else {
                ""
            };
            format!("Font: {family}{weight}  ·  commits only on Apply")
        } else {
            "Font: Built-in Pixel 5x7  ·  commits only on Apply".into()
        };
        win_theme::draw_text(
            dc,
            sr(36, 434, 496, 16),
            &font_line,
            TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        // Inspector header
        let mod_count = model::page_diff_count(&s.draft, &Preset::default(), s.page);
        let section = if mod_count > 0 {
            format!(
                "{}  ·  {} CONTROLS  ·  {} CUSTOM",
                model::PAGES[s.page].to_uppercase(),
                s.bindings.len(),
                mod_count
            )
        } else {
            format!(
                "{}  ·  {} CONTROLS",
                model::PAGES[s.page].to_uppercase(),
                s.bindings.len()
            )
        };
        win_theme::draw_text(
            dc,
            sr(576, 91, 212, 18),
            &section,
            TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        win_theme::draw_text(
            dc,
            sr(792, 91, 166, 18),
            "Dbl / Ctrl+click resets",
            TEXT_MUTED,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        win_theme::fill_rect(dc, sr(576, 117, 464, 1), PANEL_BORDER);

        // Status banner
        SelectObject(dc, base_font);
        let status_rect = sr(24, 544, 520, 44);
        let (s_bg, s_border, s_fg) = match s.status_kind {
            StatusKind::Info => (PANEL, PANEL_BORDER, TEXT_SECONDARY),
            StatusKind::Success => (SUCCESS_BG, SUCCESS_BORDER, SUCCESS_TEXT),
            StatusKind::Error => (ERROR_BG, ERROR_BORDER, ERROR_TEXT),
        };
        win_theme::rounded_rect(dc, status_rect, 8, s_bg, Some(s_border));
        let mut inner = status_rect;
        InflateRect(&mut inner, -10, -6);
        win_theme::draw_text(
            dc,
            inner,
            &s.status,
            s_fg,
            DT_LEFT | DT_VCENTER | DT_WORDBREAK | DT_END_ELLIPSIS,
        );

        SelectObject(dc, caption_font);
        win_theme::draw_text(
            dc,
            sr(28, 598, 350, 18),
            "Made by Nasaat",
            TEXT_MUTED,
            DT_SINGLELINE,
        );
        if !old_font.is_null() {
            SelectObject(dc, old_font);
        }
    }
}

unsafe extern "system" fn proc(w: HWND, m: u32, wp: usize, lp: isize) -> isize {
    match catch_unwind(AssertUnwindSafe(|| unsafe { proc_inner(w, m, wp, lp) })) {
        Ok(value) => value,
        Err(_) => unsafe {
            win_theme::end_modal_dialog(w, 2);
            1
        },
    }
}

unsafe fn apply_new_draft(
    w: HWND,
    s: &mut State,
    next: Preset,
    msg: String,
    kind: StatusKind,
    preserve_look: bool,
) {
    unsafe {
        let prev = s.draft.clone();
        s.history.record(prev, &next);
        s.draft = next;
        exit_original_compare(w, s);
        s.status = msg;
        s.status_kind = kind;
        sync_preset_match(w, s, preserve_look);
        build(w, s);
        schedule(w);
    }
}

unsafe fn apply_catalog_idx(w: HWND, s: &mut State, idx: usize) {
    unsafe {
        let Some(entry) = s.catalog.get(idx).cloned() else {
            return;
        };
        match model::apply_catalog_entry(&entry, &s.draft) {
            Ok(next) => {
                let is_look = matches!(entry.source, model::PresetSource::TextLook(_));
                if is_look {
                    s.active_preset = Some(idx);
                }
                let msg = if is_look {
                    format!("Applied {} (preserves detection & graphics).", entry.name)
                } else {
                    format!(
                        "Loaded {} [{}] — commits only on Apply.",
                        entry.name, entry.badge
                    )
                };
                apply_new_draft(w, s, next, msg, StatusKind::Success, is_look);
            }
            Err(e) => {
                s.status = e;
                s.status_kind = StatusKind::Error;
                InvalidateRect(w, std::ptr::null(), 0);
            }
        }
    }
}

unsafe fn proc_inner(w: HWND, m: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        if m == WM_INITDIALOG {
            SetWindowLongPtrW(w, GWLP_USERDATA, lp);
            let cell = &*(lp as *const RefCell<State>);
            let Ok(mut s_guard) = cell.try_borrow_mut() else {
                return 0;
            };
            let s = &mut *s_guard;
            let controls = INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_BAR_CLASSES,
            };
            InitCommonControlsEx(&controls);
            win_theme::apply_dark_chrome(w);
            win_theme::clamp_to_monitor_work_area(w, 12);
            let base_font = SendMessageW(w, WM_GETFONT, 0, 0) as HFONT;
            s.title_font = win_theme::derive_font(base_font, 4, FW_SEMIBOLD as i32);
            s.caption_font = win_theme::derive_font(base_font, -1, FW_NORMAL as i32);

            for (i, page) in model::PAGES.iter().enumerate() {
                let h = add_static_ctrl(
                    w,
                    s,
                    "BUTTON",
                    page,
                    ID_TAB_BASE + i as i32,
                    [24 + i as i32 * 88, 46, 82, 28],
                    WS_TABSTOP | BS_OWNERDRAW as u32,
                );
                win_theme::attach_interactive_button(h);
            }

            // Preset switcher strip aligned directly above Inspector card (`560..1056, y=46`)
            let pcombo = add_static_ctrl(
                w,
                s,
                "COMBOBOX",
                "",
                ID_PRESET_COMBO,
                [560, 46, 336, 260],
                WS_TABSTOP
                    | WS_VSCROLL
                    | CBS_DROPDOWNLIST as u32
                    | CBS_OWNERDRAWFIXED as u32
                    | CBS_HASSTRINGS as u32,
            );
            win_theme::apply_control_theme(pcombo, "DarkMode_CFD");
            for (id, title, r) in [
                (ID_PRESET_PREV, "‹", [902, 46, 28, 28]),
                (ID_PRESET_NEXT, "›", [934, 46, 28, 28]),
                (ID_MANAGE_PRESETS, "Presets…", [968, 46, 88, 28]),
            ] {
                let h = add_static_ctrl(
                    w,
                    s,
                    "BUTTON",
                    title,
                    id,
                    r,
                    WS_TABSTOP | BS_OWNERDRAW as u32,
                );
                win_theme::attach_interactive_button(h);
            }

            // Preview controls strip
            for (i, title) in ["Dark", "Mid", "Checker"].iter().enumerate() {
                let h = add_static_ctrl(
                    w,
                    s,
                    "BUTTON",
                    title,
                    ID_BG_BASE + i as i32,
                    [168 + i as i32 * 54, 90, 51, 22],
                    WS_TABSTOP | BS_OWNERDRAW as u32,
                );
                win_theme::attach_interactive_button(h);
            }
            let scene_btn = add_static_ctrl(
                w,
                s,
                "BUTTON",
                s.scene.label(),
                ID_SCENE,
                [335, 90, 102, 22],
                WS_TABSTOP | BS_OWNERDRAW as u32,
            );
            win_theme::attach_interactive_button(scene_btn);
            let cmp = add_static_ctrl(
                w,
                s,
                "BUTTON",
                "Compare",
                ID_COMPARE,
                [443, 90, 89, 22],
                WS_TABSTOP | BS_OWNERDRAW as u32,
            );
            win_theme::attach_interactive_button(cmp);

            // Inspector page reset
            let rp = add_static_ctrl(
                w,
                s,
                "BUTTON",
                "Reset Page",
                ID_RESET_PAGE,
                [964, 89, 80, 23],
                WS_TABSTOP | BS_OWNERDRAW as u32,
            );
            win_theme::attach_interactive_button(rp);

            // Left column toolbars + footer actions
            for (id, title, r) in [
                (ID_CHOOSE_FONT, "Choose Font…", [24, 466, 146, 30]),
                (ID_PIXEL_FONT, "Pixel 5×7", [176, 466, 96, 30]),
                (ID_EDIT_TEXT, "Edit Text…", [278, 466, 128, 30]),
                (ID_EDIT_TEMPLATE, "Edit Template…", [412, 466, 132, 30]),
                (ID_COPY_JSON, "Copy JSON", [24, 504, 108, 30]),
                (ID_PASTE_JSON, "Paste JSON", [138, 504, 108, 30]),
                (ID_SNAPSHOT_DLG, "JSON / Defaults…", [252, 504, 132, 30]),
                (ID_UNDO, "Undo", [390, 504, 74, 30]),
                (ID_REDO, "Redo", [470, 504, 74, 30]),
                (ID_RESET_LOOK, "Reset Look", [560, 552, 122, 34]),
                (ID_HELP, "? Shortcuts", [690, 552, 106, 34]),
                (ID_APPLY, "Apply", [864, 552, 92, 34]),
                (ID_CANCEL, "Cancel", [964, 552, 92, 34]),
            ] {
                let h = add_static_ctrl(
                    w,
                    s,
                    "BUTTON",
                    title,
                    id,
                    r,
                    WS_TABSTOP | BS_OWNERDRAW as u32,
                );
                win_theme::attach_interactive_button(h);
            }
            refresh_presets(w, s, false);
            build(w, s);
            if let Err(e) = preview(s) {
                s.status = e;
                s.status_kind = StatusKind::Error;
            }
            return 1;
        }
        let ptr = GetWindowLongPtrW(w, GWLP_USERDATA) as *const RefCell<State>;
        if ptr.is_null() {
            return 0;
        }
        let cell = &*ptr;

        // Release State before opening modal child pickers/editors so WM_PAINT remains safe.
        if m == WM_COMMAND && (wp >> 16) as u32 == BN_CLICKED {
            let id = (wp & 0xffff) as i32;
            if id == ID_HELP {
                let _ = open_shortcuts_modal(w);
                return 1;
            }
            if matches!(
                id,
                ID_CHOOSE_FONT
                    | ID_EDIT_TEXT
                    | ID_EDIT_TEMPLATE
                    | ID_SNAPSHOT_DLG
                    | ID_MANAGE_PRESETS
            ) {
                let draft = match cell.try_borrow() {
                    Ok(s) => s.draft.clone(),
                    Err(_) => return 0,
                };
                let result: Result<Option<(Preset, String)>, String> = match id {
                    ID_CHOOSE_FONT => {
                        crate::win_font::choose(w, &draft.settings.typography).map(|choice| {
                            choice.map(|(family, bold)| {
                                let mut p = draft;
                                p.settings.typography.font_family = family.clone();
                                p.settings.typography.bold = bold;
                                p.settings.typography.system_font = true;
                                (p, format!("Font set to {family}."))
                            })
                        })
                    }
                    ID_EDIT_TEXT => {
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
                                (p, "Custom text updated in draft.".into())
                            })
                        })
                    }
                    ID_EDIT_TEMPLATE => crate::win_text::edit_template_owned(
                        &draft.text_template,
                        draft.settings.text_scale,
                        w.cast(),
                    )
                    .map(|choice| {
                        choice.map(|text| {
                            let mut p = draft;
                            p.text_template = text;
                            p.label_content = LabelContent::Template;
                            (p, "Template updated in draft.".into())
                        })
                    }),
                    ID_MANAGE_PRESETS => {
                        crate::win_presets::manage_with_owner(draft, w).map(|choice| {
                            choice.map(|p| (p, "Loaded preset into Style Studio draft.".into()))
                        })
                    }
                    _ => draft.to_json().and_then(|json| {
                        crate::win_snapshot::open(w, json, Some(&draft), None).and_then(|session| {
                            match session.outcome {
                                Some(outcome) => resolve_snapshot_outcome(
                                    &draft,
                                    outcome,
                                    "Applied JSON snapshot to Style Studio draft.",
                                )
                                .map(Some),
                                None => Ok(None),
                            }
                        })
                    }),
                };
                if let Ok(mut s) = cell.try_borrow_mut() {
                    if matches!(id, ID_SNAPSHOT_DLG | ID_MANAGE_PRESETS) {
                        refresh_presets(w, &mut s, false);
                    }
                    match result {
                        Ok(Some((p, msg))) => {
                            apply_new_draft(w, &mut s, p, msg, StatusKind::Success, false);
                        }
                        Ok(None) => {}
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                }
                return 1;
            }

            if id == ID_PASTE_JSON {
                let draft = match cell.try_borrow() {
                    Ok(s) => s.draft.clone(),
                    Err(_) => return 0,
                };
                let mut opened_modal = false;
                let outcome = match clipboard::read_text()
                    .and_then(|txt| Preset::from_json(txt.as_bytes()))
                {
                    Ok(p) => Ok(Some((
                        p,
                        "Pasted schema-1 JSON snapshot from clipboard.".to_owned(),
                    ))),
                    Err(err) => {
                        opened_modal = true;
                        let fallback_json = draft.to_json().unwrap_or_default();
                        crate::win_snapshot::open(
                            w,
                            fallback_json,
                            Some(&draft),
                            Some((&err, true)),
                        )
                        .and_then(|session| match session.outcome {
                            Some(outcome) => resolve_snapshot_outcome(
                                &draft,
                                outcome,
                                "Applied JSON snapshot from editor.",
                            )
                            .map(Some),
                            None => Ok(None),
                        })
                    }
                };
                if let Ok(mut s) = cell.try_borrow_mut() {
                    if opened_modal {
                        refresh_presets(w, &mut s, false);
                    }
                    match outcome {
                        Ok(Some((p, msg))) => {
                            apply_new_draft(w, &mut s, p, msg, StatusKind::Success, false);
                        }
                        Ok(None) => {}
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                }
                return 1;
            }

            if id == ID_COPY_JSON {
                let snap = if let Ok(mut s) = cell.try_borrow_mut() {
                    commit_all_edits(w, &mut s).and_then(|_| s.draft.to_json())
                } else {
                    return 0;
                };
                match snap {
                    Ok(json) => match clipboard::copy_report(&json) {
                        Ok(()) => {
                            if let Ok(mut s) = cell.try_borrow_mut() {
                                s.status =
                                    "Copied schema-1 JSON snapshot (draft preview) to clipboard."
                                        .into();
                                s.status_kind = StatusKind::Success;
                                InvalidateRect(w, std::ptr::null(), 0);
                            }
                        }
                        Err(err) => {
                            let msg =
                                format!("{err} — select and press Ctrl+C or Export .json below.");
                            let res = crate::win_snapshot::open(w, json, None, Some((&msg, true)));
                            if let Ok(mut s) = cell.try_borrow_mut() {
                                refresh_presets(w, &mut s, false);
                                if let Ok(session) = res
                                    && let Some(outcome) = session.outcome
                                    && let Ok((p, apply_msg)) = resolve_snapshot_outcome(
                                        &s.draft,
                                        outcome,
                                        "Applied JSON snapshot from editor.",
                                    )
                                {
                                    apply_new_draft(
                                        w,
                                        &mut s,
                                        p,
                                        apply_msg,
                                        StatusKind::Success,
                                        false,
                                    );
                                }
                            }
                        }
                    },
                    Err(e) => {
                        if let Ok(mut s) = cell.try_borrow_mut() {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                }
                return 1;
            }

            let color_target = if let Ok(s) = cell.try_borrow() {
                s.bindings
                    .iter()
                    .enumerate()
                    .find(|(_, b)| {
                        matches!(b.field.kind, Kind::Color) && (b.id == id || b.unit_id == id)
                    })
                    .map(|(idx, b)| (idx, b.field, b.id, model::get(&s.draft, b.field.id)))
            } else {
                None
            };
            if let Some((b_idx, field, swatch_id, Value::Color(c))) = color_target {
                let mut anchor = RECT::default();
                let swatch_hwnd = GetDlgItem(w, swatch_id);
                let anchor_opt =
                    if !swatch_hwnd.is_null() && GetWindowRect(swatch_hwnd, &mut anchor) != 0 {
                        Some(anchor)
                    } else {
                        None
                    };
                let result = crate::win_color::pick(w, anchor_opt, c);
                if let Ok(mut s_guard) = cell.try_borrow_mut() {
                    let s = &mut *s_guard;
                    match result {
                        Ok(Some(chosen)) => {
                            let prev = s.draft.clone();
                            match model::set(&mut s.draft, field.id, Value::Color(chosen)) {
                                Ok(()) => {
                                    s.history.record(prev, &s.draft);
                                    exit_original_compare(w, s);
                                    sync_binding_controls(w, s, b_idx);
                                    sync_preset_match(w, s, false);
                                    sync_enabled(w, s);
                                    s.status = format!(
                                        "{} set to {}.",
                                        field.label,
                                        model::format_hex(chosen)
                                    );
                                    s.status_kind = StatusKind::Info;
                                    schedule(w);
                                }
                                Err(e) => {
                                    s.status = e;
                                    s.status_kind = StatusKind::Error;
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                        }
                    }
                    InvalidateRect(w, std::ptr::null(), 0);
                }
                return 1;
            }
        }

        let Ok(mut s_guard) = cell.try_borrow_mut() else {
            return 0;
        };
        let s = &mut *s_guard;
        match m {
            WM_CLOSE => {
                KillTimer(w, PREVIEW_TIMER_ID);
                win_theme::end_modal_dialog(w, 2);
                1
            }
            WM_DESTROY => {
                KillTimer(w, PREVIEW_TIMER_ID);
                0
            }
            WM_NCDESTROY => {
                KillTimer(w, PREVIEW_TIMER_ID);
                SetWindowLongPtrW(w, GWLP_USERDATA, 0);
                0
            }
            WM_GETMINMAXINFO => {
                let mmi = &mut *(lp as *mut MINMAXINFO);
                let dpi = win_theme::window_dpi(w);
                let mut min_w = (840 * dpi + 48) / 96;
                let mut min_h = (520 * dpi + 48) / 96;
                let mon = MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..std::mem::zeroed()
                };
                if GetMonitorInfoW(mon, &mut mi) != 0 {
                    let work_w = (mi.rcWork.right - mi.rcWork.left - 24).max(640);
                    let work_h = (mi.rcWork.bottom - mi.rcWork.top - 24).max(420);
                    min_w = min_w.min(work_w);
                    min_h = min_h.min(work_h);
                }
                mmi.ptMinTrackSize.x = min_w;
                mmi.ptMinTrackSize.y = min_h;
                1
            }
            WM_DPICHANGED => {
                let suggested = &*(lp as *const RECT);
                SetWindowPos(
                    w,
                    std::ptr::null_mut(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                let base_font = SendMessageW(w, WM_GETFONT, 0, 0) as HFONT;
                let next_title = win_theme::derive_font(base_font, 4, FW_SEMIBOLD as i32);
                if !next_title.is_null() {
                    if !s.title_font.is_null() {
                        DeleteObject(s.title_font);
                    }
                    s.title_font = next_title;
                }
                let next_caption = win_theme::derive_font(base_font, -1, FW_NORMAL as i32);
                if !next_caption.is_null() {
                    if !s.caption_font.is_null() {
                        DeleteObject(s.caption_font);
                    }
                    s.caption_font = next_caption;
                }
                reposition_layout(w, s);
                win_theme::clamp_to_monitor_work_area(w, 12);
                InvalidateRect(w, std::ptr::null(), 0);
                1
            }
            WM_SIZE => {
                reposition_layout(w, s);
                InvalidateRect(w, std::ptr::null(), 0);
                1
            }
            WM_SETCURSOR => {
                if (lp & 0xffff) as u32 == HTCLIENT && s.compare_mode == CompareMode::Split {
                    let mut pt = POINT::default();
                    if GetCursorPos(&mut pt) != 0 && ScreenToClient(w, &mut pt) != 0 {
                        let vp = viewport_rect(w);
                        if PtInRect(&vp, pt) != 0 {
                            let cur = win_theme::sizewe_cursor();
                            if !cur.is_null() {
                                SetCursor(cur);
                                return 1;
                            }
                        }
                    }
                }
                0
            }
            WM_LBUTTONDOWN => {
                if s.compare_mode == CompareMode::Split {
                    let x = (lp & 0xffff) as i16 as i32;
                    let y = ((lp >> 16) & 0xffff) as i16 as i32;
                    let vp = viewport_rect(w);
                    if PtInRect(&vp, POINT { x, y }) != 0 {
                        let now = std::time::Instant::now();
                        let dbl_ms = u128::from(GetDoubleClickTime().max(200));
                        let dbl_dx = (GetSystemMetrics(SM_CXDOUBLECLK) / 2).max(6);
                        let dbl = s.last_split_click.is_some_and(|(prev_t, prev_x)| {
                            now.saturating_duration_since(prev_t).as_millis() <= dbl_ms
                                && (x - prev_x).abs() <= dbl_dx
                        });
                        if dbl {
                            s.last_split_click = None;
                            s.split_dragging = false;
                            s.split_ratio = 0.5;
                            compose_display_pixels(s);
                            sync_compare_ui(w, s);
                            s.status = "Split wipe reset to 50%.".into();
                            s.status_kind = StatusKind::Info;
                            InvalidateRect(w, std::ptr::null(), 0);
                            return 1;
                        }
                        s.last_split_click = Some((now, x));
                        s.split_dragging = true;
                        SetCapture(w);
                        let span = (vp.right - vp.left).max(1) as f32;
                        s.split_ratio = ((x - vp.left) as f32 / span).clamp(0.05, 0.95);
                        compose_display_pixels(s);
                        sync_compare_ui(w, s);
                        s.status = format!(
                            "Split wipe at {}% (double-click resets to 50%).",
                            (s.split_ratio * 100.0).round() as i32
                        );
                        s.status_kind = StatusKind::Info;
                        InvalidateRect(w, std::ptr::null(), 0);
                        return 1;
                    }
                }
                0
            }
            WM_MOUSEMOVE => {
                if s.split_dragging && s.compare_mode == CompareMode::Split {
                    let x = (lp & 0xffff) as i16 as i32;
                    let vp = viewport_rect(w);
                    let span = (vp.right - vp.left).max(1) as f32;
                    let prev_pct = (s.split_ratio * 100.0).round() as i32;
                    s.split_ratio = ((x - vp.left) as f32 / span).clamp(0.05, 0.95);
                    compose_display_pixels(s);
                    let next_pct = (s.split_ratio * 100.0).round() as i32;
                    if next_pct != prev_pct {
                        sync_compare_ui(w, s);
                    }
                    InvalidateRect(w, &vp, 0);
                    return 1;
                }
                0
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if s.split_dragging {
                    s.split_dragging = false;
                    if GetCapture() == w {
                        ReleaseCapture();
                    }
                    s.status = format!(
                        "Split wipe at {}% ([ ] nudge · double-click resets to 50%).",
                        (s.split_ratio * 100.0).round() as i32
                    );
                    s.status_kind = StatusKind::Info;
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }
                0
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
            WM_MEASUREITEM => {
                let mis = &mut *(lp as *mut MEASUREITEMSTRUCT);
                let (_, sy) = scale(w);
                let min_h = (win_theme::font_line_height(w) + 6).max(20);
                mis.itemHeight = ((21.0 * sy).round() as i32).max(min_h) as u32;
                1
            }
            WM_NOTIFY => {
                let hdr = &*(lp as *const NMHDR);
                if hdr.code == NM_CUSTOMDRAW && s.bindings.iter().any(|b| b.id == hdr.idFrom as i32)
                {
                    let nm = &mut *(lp as *mut NMCUSTOMDRAW);
                    let res = draw_trackbar_custom(w, s, nm);
                    SetWindowLongPtrW(w, 0, res); // DWLP_MSGRESULT = 0
                    return 1;
                }
                0
            }
            WM_DRAWITEM => {
                let d = &*(lp as *const DRAWITEMSTRUCT);
                if d.CtlType == ODT_COMBOBOX {
                    if d.CtlID as i32 == ID_PRESET_COMBO {
                        if let Some(entry) = s.catalog.get(d.itemID as usize) {
                            win_theme::draw_combo_item_badged(
                                d,
                                Some(&entry.name),
                                Some(entry.badge),
                            );
                        } else if d.itemID == u32::MAX {
                            if let Some(entry) = s.active_preset.and_then(|i| s.catalog.get(i)) {
                                win_theme::draw_combo_item_badged(
                                    d,
                                    Some(&entry.name),
                                    Some(entry.badge),
                                );
                            } else {
                                win_theme::draw_combo_item_badged(
                                    d,
                                    Some("Custom (modified)"),
                                    Some("Custom"),
                                );
                            }
                        } else {
                            win_theme::draw_combo_item(d);
                        }
                    } else {
                        win_theme::draw_combo_item(d);
                    }
                    return 1;
                }
                let id = d.CtlID as i32;
                let mut buf = [0u16; 128];
                let n = GetDlgItemTextW(w, id, buf.as_mut_ptr(), 128);
                let title = String::from_utf16_lossy(&buf[..n as usize]);
                if let Some(b) = s.bindings.iter().find(|b| b.id == id) {
                    match b.field.kind {
                        Kind::Color => {
                            if let Value::Color(c) = model::get(&s.draft, b.field.id) {
                                win_theme::draw_color_swatch(d, c, PANEL);
                            }
                            return 1;
                        }
                        Kind::Toggle => {
                            let checked =
                                matches!(model::get(&s.draft, b.field.id), Value::Toggle(true));
                            win_theme::draw_switch_button(d, checked, PANEL);
                            return 1;
                        }
                        _ => {}
                    }
                }
                if let Some(b) = s.bindings.iter().find(|b| b.reset_id == id) {
                    win_theme::draw_reset_button(d, b.field.is_modified(&s.draft), PANEL);
                    return 1;
                }
                if id >= 700 {
                    for b in &s.bindings {
                        if b.seg_count > 0 {
                            let row = (b.id - 300) as usize;
                            let base = seg_id(row, 0);
                            if id >= base && id < base + b.seg_count as i32 {
                                let k = (id - base) as usize;
                                let active = matches!(
                                    model::get(&s.draft, b.field.id),
                                    Value::Popup(v) if (v - 1) as usize == k
                                );
                                win_theme::draw_segmented_button(d, &title, active, PANEL);
                                return 1;
                            }
                        }
                    }
                }
                if (ID_BG_BASE..ID_BG_BASE + 3).contains(&id) {
                    let active = (id - ID_BG_BASE) as usize == s.backdrop;
                    win_theme::draw_segmented_button(d, &title, active, PANEL);
                    return 1;
                }
                if id == ID_SCENE {
                    let active = s.scene != PreviewScene::Trio;
                    win_theme::draw_segmented_button(d, s.scene.label(), active, PANEL);
                    return 1;
                }
                if id == ID_COMPARE {
                    let active = s.compare_mode != CompareMode::Draft;
                    let label = compare_button_title(s.compare_mode, s.split_ratio);
                    win_theme::draw_segmented_button(d, &label, active, PANEL);
                    return 1;
                }
                let surface = if id == ID_RESET_PAGE { PANEL } else { BG };
                let kind = if (ID_TAB_BASE..ID_TAB_BASE + 6).contains(&id) {
                    let tab_idx = (id - ID_TAB_BASE) as usize;
                    let changed = model::page_diff_count(&s.draft, &s.initial, tab_idx) > 0;
                    let label = if changed {
                        format!("{} •", model::PAGES[tab_idx])
                    } else {
                        model::PAGES[tab_idx].to_owned()
                    };
                    win_theme::draw_button_item_on(
                        d,
                        &label,
                        ButtonKind::Tab {
                            active: tab_idx == s.page,
                        },
                        BG,
                    );
                    return 1;
                } else if id == ID_APPLY {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                };
                win_theme::draw_button_item_on(d, &title, kind, surface);
                1
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(w, &mut ps);
                let mut r = RECT::default();
                GetClientRect(w, &mut r);
                if let Some(mem) = s.paint_cache.begin(dc, r.right, r.bottom) {
                    paint(w, s, mem);
                    s.paint_cache.blit(dc, r.right, r.bottom);
                } else {
                    paint(w, s, dc);
                }
                EndPaint(w, &ps);
                1
            }
            WM_TIMER if wp == PREVIEW_TIMER_ID => {
                KillTimer(w, PREVIEW_TIMER_ID);
                if let Err(e) = preview(s) {
                    s.status = e;
                    s.status_kind = StatusKind::Error;
                }
                InvalidateRect(w, std::ptr::null(), 0);
                1
            }
            WM_APP_TRACK_RESET => {
                KillTimer(w, PREVIEW_TIMER_ID);
                let id = wp as i32;
                if let Some(b_idx) = s.bindings.iter().position(|b| b.id == id) {
                    let field = s.bindings[b_idx].field;
                    let prev = match s.drag_undo.take() {
                        Some((_, before_drag)) => before_drag,
                        None => s.draft.clone(),
                    };
                    match model::reset_field(&mut s.draft, field.id) {
                        Ok(()) => {
                            s.history.record(prev, &s.draft);
                            exit_original_compare(w, s);
                            sync_binding_controls(w, s, b_idx);
                            sync_preset_match(w, s, false);
                            sync_enabled(w, s);
                            s.status = format!(
                                "Reset {} to default ({}).",
                                field.label,
                                field.format_default()
                            );
                            s.status_kind = StatusKind::Info;
                            schedule(w);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                        }
                    }
                    InvalidateRect(w, std::ptr::null(), 0);
                }
                1
            }
            WM_APP_EDIT_ENTER => {
                let edit_id = wp as i32;
                match commit_inline_edit(w, s, edit_id) {
                    Ok(true) => {
                        sync_compare_ui(w, s);
                        s.status =
                            "Preview updated. Click Apply or press Ctrl+Enter to commit.".into();
                        s.status_kind = StatusKind::Info;
                        schedule(w);
                    }
                    Ok(false) => {}
                    Err(e) => {
                        s.status = e;
                        s.status_kind = StatusKind::Error;
                    }
                }
                InvalidateRect(w, std::ptr::null(), 0);
                1
            }
            WM_APP_EDIT_STEP => {
                let edit_id = wp as i32;
                let up = (lp & 1) != 0;
                let fine = (lp & 2) != 0;
                let coarse = (lp & 4) != 0;
                let delta = if up { 1 } else { -1 };
                if let Some(b_idx) = s.bindings.iter().position(|b| b.edit == edit_id)
                    && let Kind::Number(lo, hi, step) = s.bindings[b_idx].field.kind
                {
                    let field = s.bindings[b_idx].field;
                    let raw = value_text(w, edit_id);
                    let current =
                        model::parse_numeric_input(&raw, field.unit()).unwrap_or_else(|| {
                            match model::get(&s.draft, field.id) {
                                Value::Number(v) => v,
                                _ => lo,
                            }
                        });
                    let step_scale = if fine {
                        model::StepScale::Fine
                    } else if coarse {
                        model::StepScale::Coarse
                    } else {
                        model::StepScale::Normal
                    };
                    let next = model::step_numeric_value(
                        field.id,
                        current,
                        (lo, hi),
                        step,
                        delta,
                        step_scale,
                    );
                    let prev = s.draft.clone();
                    match model::set(&mut s.draft, field.id, Value::Number(next)) {
                        Ok(()) => {
                            s.history.record(prev, &s.draft);
                            exit_original_compare(w, s);
                            sync_binding_controls(w, s, b_idx);
                            sync_preset_match(w, s, false);
                            sync_enabled(w, s);
                            s.status = format!(
                                "{} = {}{}  (Up/Down step · Alt fine · Shift 10×)",
                                field.label,
                                model::format_number(next),
                                field.unit(),
                            );
                            s.status_kind = StatusKind::Info;
                            schedule(w);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                        }
                    }
                    InvalidateRect(w, std::ptr::null(), 0);
                }
                1
            }
            WM_APP_SPLIT_NUDGE => {
                let step = if (lp & 2) != 0 { 0.15f32 } else { 0.05f32 };
                let delta = if (lp & 1) != 0 { step } else { -step };
                s.split_ratio = (s.split_ratio + delta).clamp(0.05, 0.95);
                if s.compare_mode != CompareMode::Split {
                    s.compare_mode = CompareMode::Split;
                    if let Err(e) = preview(s) {
                        s.status = e;
                        s.status_kind = StatusKind::Error;
                        InvalidateRect(w, std::ptr::null(), 0);
                        return 1;
                    }
                } else {
                    compose_display_pixels(s);
                }
                sync_compare_ui(w, s);
                s.status = format!(
                    "Split wipe at {}% (drag preview, [ ] nudge, double-click resets to 50%).",
                    (s.split_ratio * 100.0).round() as i32
                );
                s.status_kind = StatusKind::Info;
                InvalidateRect(w, std::ptr::null(), 0);
                1
            }
            WM_APP_TAB_STEP => {
                let delta = if wp == 0 { -1isize } else { 1isize };
                let next_page =
                    (s.page as isize + delta).rem_euclid(model::PAGES.len() as isize) as usize;
                if next_page != s.page {
                    let committed = match commit_all_edits(w, s) {
                        Ok(changed) => changed,
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                            return 1;
                        }
                    };
                    if committed {
                        exit_original_compare(w, s);
                        schedule(w);
                    }
                    let focus = GetFocus();
                    let was_dynamic =
                        !focus.is_null() && IsChild(w, focus) != 0 && GetDlgCtrlID(focus) >= 300;
                    s.page = next_page;
                    build(w, s);
                    if was_dynamic && IsWindowVisible(w) != 0 {
                        let tab_h = GetDlgItem(w, ID_TAB_BASE + s.page as i32);
                        if !tab_h.is_null() {
                            SetFocus(tab_h);
                        }
                    }
                    InvalidateRect(w, std::ptr::null(), 0);
                }
                1
            }
            WM_APP_CYCLE_BG => {
                s.backdrop = (s.backdrop + 1) % 3;
                for i in 0..3 {
                    InvalidateRect(GetDlgItem(w, ID_BG_BASE + i), std::ptr::null(), 0);
                }
                if let Err(e) = preview(s) {
                    s.status = e;
                    s.status_kind = StatusKind::Error;
                } else {
                    let name = ["Dark", "Mid", "Checker"][s.backdrop];
                    s.status = format!("Preview backdrop: {name}.");
                    s.status_kind = StatusKind::Info;
                }
                InvalidateRect(w, std::ptr::null(), 0);
                1
            }
            WM_HSCROLL => {
                if s.sync {
                    return 1;
                }
                let id = GetDlgCtrlID(lp as HWND);
                let code = (wp & 0xffff) as u32;
                if let Some(b_idx) = s.bindings.iter().position(|b| b.id == id)
                    && let Kind::Number(lo, hi, step) = s.bindings[b_idx].field.kind
                {
                    let field = s.bindings[b_idx].field;
                    let edit = s.bindings[b_idx].edit;
                    if code == TB_THUMBTRACK && s.drag_undo.is_none() {
                        s.drag_undo = Some((id, s.draft.clone()));
                    }
                    let pos = SendDlgItemMessageW(w, id, TBM_GETPOS, 0, 0) as f64;
                    if code == TB_ENDTRACK
                        && s.drag_undo.is_none()
                        && let Value::Number(cur) = model::get(&s.draft, field.id)
                    {
                        let expected_pos = ((cur.clamp(lo, hi) - lo) / step).round();
                        if (cur < lo - 1e-4 || cur > hi + 1e-4) && (pos - expected_pos).abs() < 0.5
                        {
                            return 1;
                        }
                    }
                    let value = (lo + pos * step).clamp(lo, hi);
                    let prev = if code == TB_THUMBTRACK {
                        None
                    } else {
                        Some(
                            s.drag_undo
                                .take()
                                .filter(|(drag_id, _)| *drag_id == id)
                                .map(|(_, p)| p)
                                .unwrap_or_else(|| s.draft.clone()),
                        )
                    };
                    match model::set(&mut s.draft, field.id, Value::Number(value)) {
                        Ok(()) => {
                            if let Some(prev) = prev {
                                s.history.record(prev, &s.draft);
                            }
                            exit_original_compare(w, s);
                            s.sync = true;
                            text(w, edit, &model::format_number(value));
                            s.sync = false;
                            sync_preset_match(w, s, false);
                            if code == TB_ENDTRACK || code != TB_THUMBTRACK {
                                sync_enabled(w, s);
                            }
                            s.status = format!(
                                "{} = {}{}  (double-click or Ctrl+click slider to reset to {})",
                                field.label,
                                model::format_number(value),
                                field.unit(),
                                field.format_default()
                            );
                            s.status_kind = StatusKind::Info;
                            InvalidateRect(GetDlgItem(w, id), std::ptr::null(), 0);
                            schedule(w);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                }
                1
            }
            WM_COMMAND => {
                let id = (wp & 0xffff) as i32;
                let notify = (wp >> 16) as u32;
                if s.sync {
                    return 1;
                }
                if id == ID_CANCEL {
                    KillTimer(w, PREVIEW_TIMER_ID);
                    win_theme::end_modal_dialog(w, 2);
                    return 1;
                }
                if id == ID_APPLY {
                    match commit_all_edits(w, s)
                        .and_then(|_| s.draft.validate())
                        .and_then(|_| {
                            s.compare_mode = CompareMode::Draft;
                            s.split_dragging = false;
                            preview(s)
                        }) {
                        Ok(()) => {
                            KillTimer(w, PREVIEW_TIMER_ID);
                            s.result = Some(s.draft.clone());
                            win_theme::end_modal_dialog(w, 1);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                    return 1;
                }
                if id == ID_PRESET_COMBO && notify == CBN_SELCHANGE {
                    let sel = SendDlgItemMessageW(w, ID_PRESET_COMBO, CB_GETCURSEL, 0, 0);
                    if sel >= 0 {
                        apply_catalog_idx(w, s, sel as usize);
                    }
                    return 1;
                }
                if notify == BN_CLICKED && matches!(id, ID_PRESET_PREV | ID_PRESET_NEXT) {
                    let delta = if id == ID_PRESET_PREV { -1 } else { 1 };
                    if let Some(next_idx) =
                        model::step_catalog_index(s.active_preset, s.catalog.len(), delta)
                    {
                        apply_catalog_idx(w, s, next_idx);
                    }
                    return 1;
                }
                if (ID_TAB_BASE..ID_TAB_BASE + 6).contains(&id) && notify == BN_CLICKED {
                    let next_page = (id - ID_TAB_BASE) as usize;
                    if next_page != s.page {
                        let committed = match commit_all_edits(w, s) {
                            Ok(changed) => changed,
                            Err(e) => {
                                s.status = e;
                                s.status_kind = StatusKind::Error;
                                InvalidateRect(w, std::ptr::null(), 0);
                                return 1;
                            }
                        };
                        if committed {
                            exit_original_compare(w, s);
                            schedule(w);
                        }
                        s.page = next_page;
                        build(w, s);
                    }
                    return 1;
                }
                if (ID_BG_BASE..ID_BG_BASE + 3).contains(&id) && notify == BN_CLICKED {
                    s.backdrop = (id - ID_BG_BASE) as usize;
                    for i in 0..3 {
                        InvalidateRect(GetDlgItem(w, ID_BG_BASE + i), std::ptr::null(), 0);
                    }
                    if let Err(e) = preview(s) {
                        s.status = e;
                        s.status_kind = StatusKind::Error;
                    }
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }
                if id == ID_SCENE && notify == BN_CLICKED {
                    s.scene = s.scene.cycle();
                    s.orig_bg_mode = usize::MAX;
                    s.orig_pixels.clear();
                    let label = s.scene.label();
                    SetDlgItemTextW(w, ID_SCENE, wide(label).as_ptr());
                    InvalidateRect(GetDlgItem(w, ID_SCENE), std::ptr::null(), 0);
                    if let Err(e) = preview(s) {
                        s.status = e;
                        s.status_kind = StatusKind::Error;
                    } else {
                        s.status = match s.scene {
                            PreviewScene::Trio => "Preview scene: Trio (3 spaced targets).".into(),
                            PreviewScene::Cluster => {
                                "Preview scene: Cluster (5 overlapping targets — test Avoid overlap & Arrows)."
                                    .into()
                            }
                            PreviewScene::Edges => {
                                "Preview scene: Edges (4 border targets — test Keep in frame)."
                                    .into()
                            }
                        };
                        s.status_kind = StatusKind::Info;
                    }
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }
                if id == ID_COMPARE && notify == BN_CLICKED {
                    s.compare_mode = s.compare_mode.cycle();
                    s.split_dragging = false;
                    if let Err(e) = preview(s) {
                        s.status = e;
                        s.status_kind = StatusKind::Error;
                    } else {
                        sync_compare_ui(w, s);
                        s.status = match s.compare_mode {
                            CompareMode::Draft => "Returned to active Style Studio draft.".into(),
                            CompareMode::Split => format!(
                                "Split A/B Wipe at {}% — drag preview, [ ] nudge, double-click resets.",
                                (s.split_ratio * 100.0).round() as i32
                            ),
                            CompareMode::Original => {
                                "Showing original effect snapshot before Studio edits.".into()
                            }
                        };
                        s.status_kind = StatusKind::Info;
                    }
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }
                if notify == BN_CLICKED && id == ID_PIXEL_FONT {
                    let prev = s.draft.clone();
                    model::reset_text_font(&mut s.draft);
                    s.history.record(prev, &s.draft);
                    exit_original_compare(w, s);
                    sync_preset_match(w, s, false);
                    build(w, s);
                    s.status = "Switched back to built-in 5x7 pixel font.".into();
                    s.status_kind = StatusKind::Info;
                    schedule(w);
                    return 1;
                }
                if notify == BN_CLICKED && id == ID_UNDO {
                    let cur = s.draft.clone();
                    if let Some(prev) = s.history.undo(&cur) {
                        s.draft = prev;
                        exit_original_compare(w, s);
                        sync_preset_match(w, s, false);
                        build(w, s);
                        s.status = "Undid last edit.".into();
                        s.status_kind = StatusKind::Info;
                        schedule(w);
                    }
                    return 1;
                }
                if notify == BN_CLICKED && id == ID_REDO {
                    let cur = s.draft.clone();
                    if let Some(next) = s.history.redo(&cur) {
                        s.draft = next;
                        exit_original_compare(w, s);
                        sync_preset_match(w, s, false);
                        build(w, s);
                        s.status = "Redid edit.".into();
                        s.status_kind = StatusKind::Info;
                        schedule(w);
                    }
                    return 1;
                }
                if notify == BN_CLICKED && id == ID_RESET_PAGE {
                    let prev = s.draft.clone();
                    match model::reset_page(&mut s.draft, s.page) {
                        Ok(()) => {
                            s.history.record(prev, &s.draft);
                            exit_original_compare(w, s);
                            sync_preset_match(w, s, false);
                            build(w, s);
                            s.status = format!(
                                "Reset {} tab to GlitchTrace Default.",
                                model::PAGES[s.page]
                            );
                            s.status_kind = StatusKind::Info;
                            schedule(w);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                    return 1;
                }
                if notify == BN_CLICKED && id == ID_RESET_LOOK {
                    let prev = s.draft.clone();
                    match model::reset_look(&mut s.draft) {
                        Ok(()) => {
                            s.history.record(prev, &s.draft);
                            exit_original_compare(w, s);
                            sync_preset_match(w, s, false);
                            build(w, s);
                            s.status =
                                "Reset all 6 appearance pages to GlitchTrace Default.".into();
                            s.status_kind = StatusKind::Info;
                            schedule(w);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                    return 1;
                }

                // Per-row reset button
                if notify == BN_CLICKED
                    && let Some(b_idx) = s.bindings.iter().position(|b| b.reset_id == id)
                {
                    let field = s.bindings[b_idx].field;
                    let prev = s.draft.clone();
                    match model::reset_field(&mut s.draft, field.id) {
                        Ok(()) => {
                            s.history.record(prev, &s.draft);
                            exit_original_compare(w, s);
                            sync_binding_controls(w, s, b_idx);
                            sync_preset_match(w, s, false);
                            sync_enabled(w, s);
                            s.status = format!(
                                "Reset {} to default ({}).",
                                field.label,
                                field.format_default()
                            );
                            s.status_kind = StatusKind::Info;
                            schedule(w);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                        }
                    }
                    InvalidateRect(w, std::ptr::null(), 0);
                    return 1;
                }

                // Segmented control click
                if notify == BN_CLICKED && id >= 700 {
                    for b_idx in 0..s.bindings.len() {
                        let b = &s.bindings[b_idx];
                        if b.seg_count > 0 {
                            let row = (b.id - 300) as usize;
                            let base = seg_id(row, 0);
                            if id >= base && id < base + b.seg_count as i32 {
                                let k = (id - base) as usize;
                                let field = b.field;
                                let prev = s.draft.clone();
                                match model::set(&mut s.draft, field.id, Value::Popup(k as i32 + 1))
                                {
                                    Ok(()) => {
                                        s.history.record(prev, &s.draft);
                                        exit_original_compare(w, s);
                                        sync_binding_controls(w, s, b_idx);
                                        sync_preset_match(w, s, false);
                                        sync_enabled(w, s);
                                        s.status_kind = StatusKind::Info;
                                        schedule(w);
                                    }
                                    Err(e) => {
                                        s.status = e;
                                        s.status_kind = StatusKind::Error;
                                    }
                                }
                                InvalidateRect(w, std::ptr::null(), 0);
                                return 1;
                            }
                        }
                    }
                }

                if notify == EN_KILLFOCUS && s.bindings.iter().any(|b| b.edit == id) {
                    match commit_inline_edit(w, s, id) {
                        Ok(true) => {
                            sync_compare_ui(w, s);
                            s.status_kind = StatusKind::Info;
                            schedule(w);
                        }
                        Ok(false) => {}
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    }
                    return 1;
                }

                if let Some(b_idx) = s.bindings.iter().position(|b| b.id == id) {
                    let field = s.bindings[b_idx].field;
                    let value = match field.kind {
                        Kind::Toggle if notify == BN_CLICKED => {
                            let cur = matches!(model::get(&s.draft, field.id), Value::Toggle(true));
                            Some(Value::Toggle(!cur))
                        }
                        Kind::Choice(_)
                            if field.choice_style() == Some(ChoiceStyle::Dropdown)
                                && notify == CBN_SELCHANGE =>
                        {
                            Some(Value::Popup(
                                SendDlgItemMessageW(w, id, CB_GETCURSEL, 0, 0) as i32 + 1,
                            ))
                        }
                        _ => None,
                    };
                    if let Some(value) = value {
                        let prev = s.draft.clone();
                        match model::set(&mut s.draft, field.id, value) {
                            Ok(()) => {
                                s.history.record(prev, &s.draft);
                                exit_original_compare(w, s);
                                sync_binding_controls(w, s, b_idx);
                                sync_preset_match(w, s, false);
                                sync_enabled(w, s);
                                s.status_kind = StatusKind::Info;
                                schedule(w);
                            }
                            Err(e) => {
                                s.status = e;
                                s.status_kind = StatusKind::Error;
                            }
                        }
                        InvalidateRect(w, std::ptr::null(), 0);
                    }
                }
                1
            }
            _ => 0,
        }
    }
}

unsafe fn handle_modal_key(dlg: HWND, msg: &MSG) -> bool {
    unsafe {
        if msg.message != WM_KEYDOWN && msg.message != WM_SYSKEYDOWN {
            return false;
        }
        let wp = msg.wParam;
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        let alt = GetKeyState(VK_MENU as i32) < 0;
        let shift = GetKeyState(VK_SHIFT as i32) < 0;
        let focus = GetFocus();
        let in_edit = win_theme::is_edit_control(focus);

        if wp == VK_ESCAPE as usize && !alt {
            if !focus.is_null() && SendMessageW(focus, CB_GETDROPPEDSTATE, 0, 0) != 0 {
                return false;
            }
            PostMessageW(dlg, WM_COMMAND, ID_CANCEL as usize, 0);
            return true;
        }
        if !ctrl && alt && (wp == VK_LEFT as usize || wp == VK_RIGHT as usize) {
            let cmd = if wp == VK_LEFT as usize {
                ID_PRESET_PREV
            } else {
                ID_PRESET_NEXT
            };
            PostMessageW(dlg, WM_COMMAND, cmd as usize, 0);
            return true;
        }
        if ctrl && !alt && wp == VK_TAB as usize {
            PostMessageW(dlg, WM_APP_TAB_STEP, if shift { 0 } else { 1 }, 0);
            return true;
        }
        if in_edit
            && !ctrl
            && (wp == VK_UP as usize || wp == VK_DOWN as usize)
            && GetWindowLongPtrW(focus, GWLP_USERDATA) == 1
        {
            let cid = GetDlgCtrlID(focus);
            let flags = (if wp == VK_UP as usize { 1isize } else { 0 })
                | (if alt { 2 } else { 0 })
                | (if shift { 4 } else { 0 });
            PostMessageW(dlg, WM_APP_EDIT_STEP, cid as usize, flags);
            return true;
        }
        if wp == VK_RETURN as usize && !alt {
            if ctrl {
                PostMessageW(dlg, WM_COMMAND, ID_APPLY as usize, 0);
                return true;
            }
            if !in_edit && !focus.is_null() {
                let cid = GetDlgCtrlID(focus);
                let style = GetWindowLongPtrW(focus, GWL_STYLE);
                if (style & 0xf) == BS_OWNERDRAW as isize {
                    SendMessageW(
                        dlg,
                        WM_COMMAND,
                        (cid as usize) | ((BN_CLICKED as usize) << 16),
                        focus as isize,
                    );
                    return true;
                }
                if SendMessageW(focus, CB_GETDROPPEDSTATE, 0, 0) == 0 {
                    return true;
                }
            }
            return false;
        }
        if ctrl && !alt && wp == b'S' as usize {
            PostMessageW(dlg, WM_COMMAND, ID_APPLY as usize, 0);
            return true;
        }
        if ctrl && !alt && wp == b'Z' as usize {
            if in_edit && SendMessageW(focus, EM_CANUNDO, 0, 0) != 0 {
                return false;
            }
            let target = if shift { ID_REDO } else { ID_UNDO };
            PostMessageW(dlg, WM_COMMAND, target as usize, 0);
            return true;
        }
        if ctrl && !alt && wp == b'Y' as usize {
            PostMessageW(dlg, WM_COMMAND, ID_REDO as usize, 0);
            return true;
        }
        if ctrl && !alt && (b'1' as usize..=b'6' as usize).contains(&wp) {
            let tab = (wp - b'1' as usize) as i32;
            PostMessageW(dlg, WM_COMMAND, (ID_TAB_BASE + tab) as usize, 0);
            return true;
        }
        if !ctrl && !alt && wp == VK_F1 as usize {
            PostMessageW(dlg, WM_COMMAND, ID_HELP as usize, 0);
            return true;
        }
        if !ctrl && !alt && !in_edit && shift && wp == VK_OEM_2 as usize {
            PostMessageW(dlg, WM_COMMAND, ID_HELP as usize, 0);
            return true;
        }
        if ctrl && shift && !alt && wp == b'C' as usize {
            PostMessageW(dlg, WM_COMMAND, ID_COPY_JSON as usize, 0);
            return true;
        }
        if ctrl && shift && !alt && wp == b'V' as usize {
            PostMessageW(dlg, WM_COMMAND, ID_PASTE_JSON as usize, 0);
            return true;
        }
        if !ctrl && !alt && !in_edit && wp == b'B' as usize {
            PostMessageW(dlg, WM_APP_CYCLE_BG, 0, 0);
            return true;
        }
        if !ctrl && !alt && !in_edit && wp == b'M' as usize {
            PostMessageW(dlg, WM_COMMAND, ID_SCENE as usize, 0);
            return true;
        }
        if !ctrl && !alt && !in_edit && wp == VK_OEM_5 as usize {
            PostMessageW(dlg, WM_COMMAND, ID_COMPARE as usize, 0);
            return true;
        }
        if !ctrl && !alt && !in_edit && (wp == VK_OEM_4 as usize || wp == VK_OEM_6 as usize) {
            let flags =
                (if wp == VK_OEM_6 as usize { 1isize } else { 0 }) | (if shift { 2 } else { 0 });
            PostMessageW(dlg, WM_APP_SPLIT_NUDGE, 0, flags);
            return true;
        }
        if !ctrl
            && !alt
            && (wp == VK_LEFT as usize
                || wp == VK_RIGHT as usize
                || wp == VK_HOME as usize
                || wp == VK_END as usize)
            && !focus.is_null()
        {
            let cid = GetDlgCtrlID(focus);
            let jump_home = wp == VK_HOME as usize;
            let jump_end = wp == VK_END as usize;
            let delta = if wp == VK_LEFT as usize { -1 } else { 1 };
            if (ID_TAB_BASE..ID_TAB_BASE + 6).contains(&cid) {
                let next = if jump_home {
                    0
                } else if jump_end {
                    5
                } else {
                    (cid - ID_TAB_BASE + delta).rem_euclid(6)
                };
                let nid = ID_TAB_BASE + next;
                let nh = GetDlgItem(dlg, nid);
                if !nh.is_null() {
                    SetFocus(nh);
                    SendMessageW(
                        dlg,
                        WM_COMMAND,
                        (nid as usize) | ((BN_CLICKED as usize) << 16),
                        nh as isize,
                    );
                    return true;
                }
            } else if (ID_BG_BASE..ID_BG_BASE + 3).contains(&cid) {
                let next = if jump_home {
                    0
                } else if jump_end {
                    2
                } else {
                    (cid - ID_BG_BASE + delta).rem_euclid(3)
                };
                let nid = ID_BG_BASE + next;
                let nh = GetDlgItem(dlg, nid);
                if !nh.is_null() {
                    SetFocus(nh);
                    SendMessageW(
                        dlg,
                        WM_COMMAND,
                        (nid as usize) | ((BN_CLICKED as usize) << 16),
                        nh as isize,
                    );
                    return true;
                }
            } else if cid >= 700 {
                let row = (cid - 700) / 8;
                let k = (cid - 700) % 8;
                let base = 700 + row * 8;
                let count = (0..8)
                    .take_while(|n| !GetDlgItem(dlg, base + n).is_null())
                    .count() as i32;
                if count > 0 {
                    let next_k = if jump_home {
                        0
                    } else if jump_end {
                        count - 1
                    } else {
                        (k + delta).rem_euclid(count)
                    };
                    let nid = base + next_k;
                    let nh = GetDlgItem(dlg, nid);
                    if !nh.is_null() && IsWindowEnabled(nh) != 0 {
                        SetFocus(nh);
                        SendMessageW(
                            dlg,
                            WM_COMMAND,
                            (nid as usize) | ((BN_CLICKED as usize) << 16),
                            nh as isize,
                        );
                        return true;
                    }
                }
            }
        }
        false
    }
}

struct ShortcutsState {
    bg_brush: HBRUSH,
    paint_cache: PaintCache,
}

impl Drop for ShortcutsState {
    fn drop(&mut self) {
        unsafe {
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
            }
        }
    }
}

unsafe extern "system" fn shortcuts_proc(w: HWND, m: u32, wp: usize, lp: isize) -> isize {
    match catch_unwind(AssertUnwindSafe(|| unsafe {
        if m == WM_INITDIALOG {
            SetWindowLongPtrW(w, GWLP_USERDATA, lp);
            win_theme::apply_dark_chrome(w);
            let mut r = RECT::default();
            GetClientRect(w, &mut r);
            let sx = r.right as f32 / 520.0;
            let sy = r.bottom as f32 / 360.0;
            let btn = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                wide("Close").as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                (416.0 * sx) as i32,
                (316.0 * sy) as i32,
                (86.0 * sx) as i32,
                (28.0 * sy) as i32,
                w,
                2usize as _,
                GetModuleHandleW(std::ptr::null()),
                std::ptr::null(),
            );
            SendMessageW(
                btn,
                WM_SETFONT,
                SendMessageW(w, WM_GETFONT, 0, 0) as usize,
                1,
            );
            win_theme::attach_interactive_button(btn);
            return 1;
        }
        let ptr = GetWindowLongPtrW(w, GWLP_USERDATA) as *mut ShortcutsState;
        if ptr.is_null() {
            return 0;
        }
        let s = &mut *ptr;
        match m {
            WM_CLOSE => {
                win_theme::end_modal_dialog(w, 0);
                1
            }
            WM_NCDESTROY => {
                SetWindowLongPtrW(w, GWLP_USERDATA, 0);
                0
            }
            WM_ERASEBKGND => 1,
            WM_CTLCOLORDLG => s.bg_brush as isize,
            WM_DRAWITEM => {
                let d = &*(lp as *const DRAWITEMSTRUCT);
                win_theme::draw_button_item(d, "Close", ButtonKind::Primary);
                1
            }
            WM_COMMAND if (wp & 0xffff) == 2 || (wp & 0xffff) == 1 => {
                win_theme::end_modal_dialog(w, 0);
                1
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(w, &mut ps);
                let mut r = RECT::default();
                GetClientRect(w, &mut r);
                let draw = |target_dc: HDC| {
                    FillRect(target_dc, &r, s.bg_brush);
                    let (sx, sy) = (r.right as f32 / 520.0, r.bottom as f32 / 360.0);
                    let sr = |x: i32, y: i32, ww: i32, hh: i32| RECT {
                        left: (x as f32 * sx) as i32,
                        top: (y as f32 * sy) as i32,
                        right: ((x + ww) as f32 * sx) as i32,
                        bottom: ((y + hh) as f32 * sy) as i32,
                    };
                    let font = SendMessageW(w, WM_GETFONT, 0, 0) as HGDIOBJ;
                    let old = SelectObject(target_dc, font);
                    win_theme::draw_text(
                        target_dc,
                        sr(18, 12, 484, 22),
                        "GlitchTrace  /  Style Studio Shortcuts",
                        TEXT_PRIMARY,
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                    win_theme::rounded_rect(
                        target_dc,
                        sr(18, 40, 484, 264),
                        8,
                        PANEL,
                        Some(PANEL_BORDER),
                    );
                    let rows = [
                        ("Dbl / Ctrl+Click slider", "Reset parameter to default"),
                        ("Wheel / Shift+Wheel", "Coarse / 1-tick fine adjust"),
                        ("Up / Down in numeric", "Step (Alt 0.1×, Shift 10×)"),
                        ("Enter in edit box", "Commit & update preview"),
                        ("Alt+Left / Alt+Right", "Step presets & Text Looks"),
                        ("\\ · [ / ] · Dbl preview", "Compare / Wipe / Reset 50%"),
                        ("B · M", "Cycle Backdrop · Sample Scene"),
                        ("Ctrl+Shift+C / V", "Copy / Paste JSON Snapshot"),
                        ("Ctrl+Z / Ctrl+Y", "Undo / Redo Studio draft"),
                        ("Ctrl+1..6 · Ctrl+Tab", "Switch tabs (Home/End on tabs)"),
                        ("Ctrl+Enter / Ctrl+S", "Apply changes to After Effects"),
                        ("Esc / ? / F1", "Cancel / Open shortcuts"),
                    ];
                    for (i, (key, desc)) in rows.iter().enumerate() {
                        let y = 50 + i as i32 * 21;
                        win_theme::draw_text(
                            target_dc,
                            sr(30, y, 178, 18),
                            key,
                            TEXT_PRIMARY,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        win_theme::draw_text(
                            target_dc,
                            sr(214, y, 276, 18),
                            desc,
                            TEXT_SECONDARY,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }
                    if !old.is_null() {
                        SelectObject(target_dc, old);
                    }
                };
                if let Some(mem) = s.paint_cache.begin(dc, r.right, r.bottom) {
                    draw(mem);
                    s.paint_cache.blit(dc, r.right, r.bottom);
                } else {
                    draw(dc);
                }
                EndPaint(w, &ps);
                1
            }
            _ => 0,
        }
    })) {
        Ok(v) => v,
        Err(_) => unsafe {
            win_theme::end_modal_dialog(w, 0);
            1
        },
    }
}

fn open_shortcuts_modal(owner: HWND) -> Result<(), String> {
    let mut b = Vec::<u8>::new();
    b.extend(0x80c8_08c0u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    for n in [0u16, 0, 340, 224, 0, 0] {
        b.extend(n.to_le_bytes());
    }
    for v in "GlitchTrace — Shortcuts".encode_utf16().chain(Some(0)) {
        b.extend(v.to_le_bytes());
    }
    b.extend(9u16.to_le_bytes());
    for v in "Segoe UI".encode_utf16().chain(Some(0)) {
        b.extend(v.to_le_bytes());
    }
    let mut tmpl = vec![0u32; b.len().div_ceil(4)];
    unsafe {
        std::ptr::copy_nonoverlapping(b.as_ptr(), tmpl.as_mut_ptr().cast(), b.len());
    }
    let mut state = ShortcutsState {
        bg_brush: unsafe { CreateSolidBrush(color(BG)) },
        paint_cache: PaintCache::default(),
    };
    unsafe {
        win_theme::run_modal_dialog(
            &tmpl,
            owner,
            Some(shortcuts_proc),
            &mut state as *mut _ as isize,
            Some(12),
            |dlg, msg| {
                if msg.message == WM_KEYDOWN
                    && (msg.wParam == VK_ESCAPE as usize
                        || msg.wParam == VK_RETURN as usize
                        || msg.wParam == VK_F1 as usize)
                {
                    PostMessageW(dlg, WM_COMMAND, 2, 0);
                    return true;
                }
                false
            },
        )
        .map(|_| ())
        .map_err(|e| format!("Could not open shortcuts ({e})"))
    }
}

pub(crate) fn edit(initial: Preset, owner: HWND) -> Result<Option<Preset>, String> {
    initial.validate()?;
    let state = RefCell::new(State {
        initial: initial.clone(),
        draft: initial,
        result: None,
        history: HistoryStack::new(64),
        drag_undo: None,
        catalog: Vec::new(),
        active_preset: None,
        page: 0,
        backdrop: 0,
        scene: PreviewScene::Trio,
        compare_mode: CompareMode::Draft,
        split_ratio: 0.5,
        split_dragging: false,
        last_split_click: None,
        static_rects: Vec::new(),
        dynamic_rects: Vec::new(),
        bindings: Vec::new(),
        tooltip: std::ptr::null_mut(),
        cache: LabelCache::default(),
        preview_bg: make_preview_bg(0),
        preview_bg_mode: 0,
        orig_bg_mode: usize::MAX,
        orig_pixels: Vec::new(),
        draft_pixels: Vec::new(),
        pixels: Vec::new(),
        status:
            "Dbl/Ctrl+click slider · Up/Down numeric · Alt+←/→ Presets · Ctrl+Tab/1..6 · \\ Compare."
                .into(),
        status_kind: StatusKind::Info,
        sync: false,
        brush: unsafe { CreateSolidBrush(color(BG)) },
        panel: unsafe { CreateSolidBrush(color(PANEL)) },
        edit: unsafe { CreateSolidBrush(color(EDIT)) },
        title_font: std::ptr::null_mut(),
        caption_font: std::ptr::null_mut(),
        paint_cache: PaintCache::default(),
    });
    let t = model::dialog_template();
    unsafe {
        win_theme::run_modal_dialog(
            &t,
            owner,
            Some(proc),
            &state as *const _ as isize,
            Some(12),
            |dlg, msg| handle_modal_key(dlg, msg),
        )
        .map_err(|err| format!("Could not open Style Studio ({err})"))?;
    }
    Ok(state.into_inner().result.take())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hidden_dialog_template() -> Vec<u32> {
        let mut b = Vec::<u8>::new();
        // WS_POPUP | DS_SETFONT without WS_VISIBLE so headless HWND tests stay invisible.
        b.extend(0x8000_0040u32.to_le_bytes());
        b.extend(0u32.to_le_bytes());
        b.extend(0u16.to_le_bytes());
        for n in [0u16, 0, 540, 312, 0, 0] {
            b.extend(n.to_le_bytes());
        }
        for v in "GlitchTrace Test".encode_utf16().chain(Some(0)) {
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

    #[test]
    fn win_style_hwnd_preserves_invalid_edit_and_cycles_split_wipe() {
        let initial = Preset::default();
        let state = RefCell::new(State {
            initial: initial.clone(),
            draft: initial,
            result: None,
            history: HistoryStack::new(16),
            drag_undo: None,
            catalog: Vec::new(),
            active_preset: None,
            page: 0,
            backdrop: 0,
            scene: PreviewScene::Trio,
            compare_mode: CompareMode::Draft,
            split_ratio: 0.5,
            split_dragging: false,
            last_split_click: None,
            static_rects: Vec::new(),
            dynamic_rects: Vec::new(),
            bindings: Vec::new(),
            tooltip: std::ptr::null_mut(),
            cache: LabelCache::default(),
            preview_bg: make_preview_bg(0),
            preview_bg_mode: 0,
            orig_bg_mode: usize::MAX,
            orig_pixels: Vec::new(),
            draft_pixels: Vec::new(),
            pixels: Vec::new(),
            status: String::new(),
            status_kind: StatusKind::Info,
            sync: false,
            brush: unsafe { CreateSolidBrush(color(BG)) },
            panel: unsafe { CreateSolidBrush(color(PANEL)) },
            edit: unsafe { CreateSolidBrush(color(EDIT)) },
            title_font: std::ptr::null_mut(),
            caption_font: std::ptr::null_mut(),
            paint_cache: PaintCache::default(),
        });

        let tmpl = hidden_dialog_template();
        unsafe {
            let dlg = CreateDialogIndirectParamW(
                GetModuleHandleW(std::ptr::null()),
                tmpl.as_ptr().cast(),
                std::ptr::null_mut(),
                Some(proc),
                &state as *const _ as isize,
            );
            assert!(!dlg.is_null());

            let edit_id = {
                let s = state.borrow();
                s.bindings
                    .iter()
                    .find(|b| matches!(b.field.kind, Kind::Number(..)))
                    .expect("expected numeric binding on Boxes page")
                    .edit
            };
            let edit_hwnd = GetDlgItem(dlg, edit_id);
            assert!(!edit_hwnd.is_null());

            // Simulate user typing an out-of-range value then losing focus before clicking Apply.
            SetDlgItemTextW(dlg, edit_id, wide("99999").as_ptr());
            SendMessageW(edit_hwnd, EM_SETMODIFY, 1, 0);
            SendMessageW(
                dlg,
                WM_COMMAND,
                (edit_id as usize) | ((EN_KILLFOCUS as usize) << 16),
                edit_hwnd as isize,
            );
            assert_eq!(value_text(dlg, edit_id), "99999");
            assert_ne!(SendMessageW(edit_hwnd, EM_GETMODIFY, 0, 0), 0);
            assert_eq!(state.borrow().status_kind, StatusKind::Error);

            // Apply while invalid must still block rather than silently committing old draft.
            SendMessageW(dlg, WM_COMMAND, ID_APPLY as usize, 0);
            assert!(state.borrow().result.is_none());
            assert_eq!(state.borrow().status_kind, StatusKind::Error);

            // Valid unit-suffixed edit commits cleanly and Up/Down step increments it.
            let unit = state
                .borrow()
                .bindings
                .iter()
                .find(|b| b.edit == edit_id)
                .unwrap()
                .field
                .unit();
            let before_val = match model::get(
                &state.borrow().draft,
                state
                    .borrow()
                    .bindings
                    .iter()
                    .find(|b| b.edit == edit_id)
                    .unwrap()
                    .field
                    .id,
            ) {
                Value::Number(v) => v,
                _ => panic!("expected numeric value"),
            };
            let typed = if unit.is_empty() {
                "2".to_owned()
            } else {
                format!("2{unit}")
            };
            SetDlgItemTextW(dlg, edit_id, wide(&typed).as_ptr());
            SendMessageW(edit_hwnd, EM_SETMODIFY, 1, 0);
            SendMessageW(dlg, WM_APP_EDIT_ENTER, edit_id as usize, 0);
            assert_eq!(state.borrow().status_kind, StatusKind::Info);
            SendMessageW(dlg, WM_APP_EDIT_STEP, edit_id as usize, 1);
            let after_val = match model::get(
                &state.borrow().draft,
                state
                    .borrow()
                    .bindings
                    .iter()
                    .find(|b| b.edit == edit_id)
                    .unwrap()
                    .field
                    .id,
            ) {
                Value::Number(v) => v,
                _ => panic!("expected numeric value"),
            };
            assert_ne!(before_val, after_val);

            // Cycle Compare button: Draft -> Split -> nudge wipe -> Original -> Draft.
            SendMessageW(dlg, WM_COMMAND, ID_COMPARE as usize, 0);
            assert_eq!(state.borrow().compare_mode, CompareMode::Split);
            assert_eq!(state.borrow().pixels.len(), 640 * 400 * 4);
            SendMessageW(dlg, WM_APP_SPLIT_NUDGE, 0, 1);
            assert!((state.borrow().split_ratio - 0.55).abs() < 1e-5);
            SendMessageW(dlg, WM_COMMAND, ID_COMPARE as usize, 0);
            assert_eq!(state.borrow().compare_mode, CompareMode::Original);
            SendMessageW(dlg, WM_COMMAND, ID_COMPARE as usize, 0);
            assert_eq!(state.borrow().compare_mode, CompareMode::Draft);

            // Ctrl+Tab step commits pending modified edits, exits Original compare, and cycles pages.
            SendMessageW(dlg, WM_COMMAND, ID_COMPARE as usize, 0);
            SendMessageW(dlg, WM_COMMAND, ID_COMPARE as usize, 0);
            assert_eq!(state.borrow().compare_mode, CompareMode::Original);
            let pending_edit_id = state
                .borrow()
                .bindings
                .iter()
                .find(|b| matches!(b.field.kind, Kind::Number(..)))
                .unwrap()
                .edit;
            let pending_hwnd = GetDlgItem(dlg, pending_edit_id);
            let target_field = state
                .borrow()
                .bindings
                .iter()
                .find(|b| b.edit == pending_edit_id)
                .unwrap()
                .field;
            let pending_typed = if target_field.unit().is_empty() {
                "3.5".to_owned()
            } else {
                format!("3.5{}", target_field.unit())
            };
            SetDlgItemTextW(dlg, pending_edit_id, wide(&pending_typed).as_ptr());
            SendMessageW(pending_hwnd, EM_SETMODIFY, 1, 0);
            SendMessageW(dlg, WM_APP_TAB_STEP, 1, 0);
            assert_eq!(state.borrow().page, 1);
            assert_eq!(state.borrow().compare_mode, CompareMode::Draft);
            assert_eq!(
                model::get(&state.borrow().draft, target_field.id),
                Value::Number(3.5)
            );
            SendMessageW(dlg, WM_APP_TAB_STEP, 0, 0);
            assert_eq!(state.borrow().page, 0);

            // Scene switcher and backdrop cycling update state & preview pixels cleanly.
            SendMessageW(dlg, WM_COMMAND, ID_SCENE as usize, 0);
            assert_eq!(state.borrow().scene, PreviewScene::Cluster);
            assert_eq!(value_text(dlg, ID_SCENE), "Scene: Cluster");
            SendMessageW(dlg, WM_COMMAND, ID_SCENE as usize, 0);
            assert_eq!(state.borrow().scene, PreviewScene::Edges);
            SendMessageW(dlg, WM_COMMAND, ID_SCENE as usize, 0);
            assert_eq!(state.borrow().scene, PreviewScene::Trio);
            SendMessageW(dlg, WM_APP_CYCLE_BG, 0, 0);
            assert_eq!(state.borrow().backdrop, 1);
            assert_eq!(state.borrow().preview_bg_mode, 1);

            // Accessible control names & numeric GWLP_USERDATA tagging hold on live Win32 HWNDs.
            assert_eq!(
                GetWindowLongPtrW(GetDlgItem(dlg, edit_id), GWLP_USERDATA),
                1
            );
            let color_edit_id = state
                .borrow()
                .bindings
                .iter()
                .find(|b| matches!(b.field.kind, Kind::Color))
                .expect("expected color binding on Text page")
                .edit;
            assert_eq!(
                GetWindowLongPtrW(GetDlgItem(dlg, color_edit_id), GWLP_USERDATA),
                0
            );
            let (toggle_id, toggle_reset_id) = {
                let s = state.borrow();
                let b = s
                    .bindings
                    .iter()
                    .find(|b| matches!(b.field.kind, Kind::Toggle))
                    .expect("expected toggle binding");
                (b.id, b.reset_id)
            };
            assert!(value_text(dlg, toggle_id).contains(':'));
            assert!(value_text(dlg, toggle_reset_id).starts_with("Reset "));

            // MinTrackSize scales cleanly and stays non-degenerate.
            let mut mmi = MINMAXINFO::default();
            SendMessageW(
                dlg,
                WM_GETMINMAXINFO,
                0,
                (&mut mmi as *mut MINMAXINFO) as isize,
            );
            assert!(mmi.ptMinTrackSize.x >= 640 && mmi.ptMinTrackSize.y >= 420);

            DestroyWindow(dlg);
            assert_eq!(IsWindow(dlg), 0);
        }
    }
}
