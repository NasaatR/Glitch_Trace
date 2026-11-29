//! Themed pure R=G=B Settings Snapshot, JSON clipboard fallback, file import/export, and default promoter.
use crate::{
    clipboard,
    preset_library::{self, Editor, Store},
    presets::{self, Preset},
    style_editor,
    win_theme::{
        self, BG, ButtonKind, EDIT, EM_SETLIMITTEXT, EM_SETSEL, ERROR_BG, ERROR_BORDER, ERROR_TEXT,
        PANEL, PANEL_BORDER, SUCCESS_BG, SUCCESS_BORDER, SUCCESS_TEXT, TEXT_MUTED, TEXT_PRIMARY,
        TEXT_SECONDARY, color, wide,
    },
};
use std::{
    cell::RefCell,
    ffi::OsString,
    fs,
    io::Read,
    os::windows::ffi::OsStringExt,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::DRAWITEMSTRUCT,
        Controls::Dialogs::{
            CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST,
            OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
        },
        Input::KeyboardAndMouse::{
            GetFocus, GetKeyState, SetFocus, VK_CONTROL, VK_ESCAPE, VK_RETURN,
        },
        WindowsAndMessaging::*,
    },
};

const ID_JSON: i32 = 100;
const ID_NAME: i32 = 101;
const ID_COPY: i32 = 110;
const ID_SAVE_PRESET: i32 = 111;
const ID_SET_DEFAULT: i32 = 112;
const ID_LOAD_DEFAULT: i32 = 113;
const ID_EXPORT: i32 = 114;
const ID_IMPORT: i32 = 115;
const ID_CLOSE: i32 = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusKind {
    Info,
    Success,
    Error,
}

struct State {
    initial_json: String,
    initial_preset: Option<Preset>,
    initial_name: String,
    result: Option<Preset>,
    status: String,
    status_kind: StatusKind,
    bg_brush: HBRUSH,
    edit_brush: HBRUSH,
    mono_font: HFONT,
    caption_font: HFONT,
}

impl Drop for State {
    fn drop(&mut self) {
        unsafe {
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
            }
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush);
            }
            if !self.mono_font.is_null() {
                DeleteObject(self.mono_font);
            }
            if !self.caption_font.is_null() {
                DeleteObject(self.caption_font);
            }
        }
    }
}

unsafe fn scale_rect(w: HWND, x: i32, y: i32, ww: i32, hh: i32) -> RECT {
    unsafe {
        let mut r = RECT::default();
        GetClientRect(w, &mut r);
        let sx = r.right as f32 / 640.0;
        let sy = r.bottom as f32 / 460.0;
        RECT {
            left: (x as f32 * sx) as i32,
            top: (y as f32 * sy) as i32,
            right: ((x + ww) as f32 * sx) as i32,
            bottom: ((y + hh) as f32 * sy) as i32,
        }
    }
}

unsafe fn child(w: HWND, class: &str, title: &str, id: i32, r: [i32; 4], style: u32) -> HWND {
    unsafe {
        let rc = scale_rect(w, r[0], r[1], r[2], r[3]);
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

unsafe fn read_control_text(w: HWND, id: i32, cap: usize) -> String {
    unsafe {
        let h = GetDlgItem(w, id);
        if h.is_null() {
            return String::new();
        }
        let len = GetWindowTextLengthW(h).max(0) as usize;
        let take = len.min(cap);
        let mut buf = vec![0u16; take + 1];
        let n = GetDlgItemTextW(w, id, buf.as_mut_ptr(), buf.len() as i32) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}

fn parse_editor_json(raw: &str) -> Result<Preset, String> {
    let normalized = raw.replace("\r\n", "\n");
    Preset::from_json(normalized.as_bytes())
}

fn to_crlf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\n', "\r\n")
}

unsafe fn update_live_validation(w: HWND, s: &mut State) {
    let raw = unsafe { read_control_text(w, ID_JSON, 131072) };
    match parse_editor_json(&raw) {
        Ok(preset) => {
            s.status = match &s.initial_preset {
                Some(base) => match style_editor::preset_diff_count(base, &preset) {
                    0 => "Valid schema-1 JSON · matches opened snapshot.".into(),
                    1 => "Valid schema-1 JSON · 1 field changed vs opened snapshot.".into(),
                    n => format!("Valid schema-1 JSON · {n} fields changed vs opened snapshot."),
                },
                None => "Valid schema-1 JSON · ready to apply, save, or promote.".into(),
            };
            s.status_kind = StatusKind::Info;
        }
        Err(e) => {
            s.status = e;
            s.status_kind = StatusKind::Error;
        }
    }
    unsafe {
        let rc = scale_rect(w, 16, 376, 608, 36);
        InvalidateRect(w, &rc, 0);
    }
}

unsafe fn choose_json_path(owner: HWND, save: bool) -> Result<Option<PathBuf>, String> {
    unsafe {
        let filter = wide("GlitchTrace Settings (*.json)\0*.json\0All files (*.*)\0*.*\0");
        let title = wide(if save {
            "Export GlitchTrace Settings Snapshot"
        } else {
            "Import GlitchTrace Settings Snapshot"
        });
        let ext = wide("json");
        let mut buf = vec![0u16; 4096];
        if save {
            let def = wide("GlitchTrace_Snapshot.json");
            buf[..def.len()].copy_from_slice(&def);
        }
        let mut ofn: OPENFILENAMEW = std::mem::zeroed();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.nFilterIndex = 1;
        ofn.lpstrFile = buf.as_mut_ptr();
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.lpstrDefExt = ext.as_ptr();
        ofn.Flags = if save {
            OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        } else {
            OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR
        };
        let ok = if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        };
        if ok == 0 {
            let err = CommDlgExtendedError();
            return if err == 0 {
                Ok(None)
            } else {
                Err(format!("File dialog failed ({err})"))
            };
        }
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Ok(Some(PathBuf::from(OsString::from_wide(&buf[..end]))))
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
        let old = SelectObject(dc, base_font);
        win_theme::draw_text(
            dc,
            scale_rect(w, 16, 10, 320, 20),
            "GlitchTrace  /  Settings Snapshot & Defaults",
            TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(dc, caption_font);
        win_theme::draw_text(
            dc,
            scale_rect(w, 340, 10, 284, 20),
            "Schema 1 JSON  ·  No local paths or secrets",
            TEXT_MUTED,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
        );
        win_theme::rounded_rect(
            dc,
            scale_rect(w, 16, 36, 608, 294),
            10,
            PANEL,
            Some(PANEL_BORDER),
        );
        let status_rc = scale_rect(w, 16, 376, 608, 36);
        let (s_bg, s_border, s_fg) = match s.status_kind {
            StatusKind::Info => (PANEL, PANEL_BORDER, TEXT_SECONDARY),
            StatusKind::Success => (SUCCESS_BG, SUCCESS_BORDER, SUCCESS_TEXT),
            StatusKind::Error => (ERROR_BG, ERROR_BORDER, ERROR_TEXT),
        };
        win_theme::rounded_rect(dc, status_rc, 8, s_bg, Some(s_border));
        let mut inner = status_rc;
        InflateRect(&mut inner, -10, -4);
        win_theme::draw_text(
            dc,
            inner,
            &s.status,
            s_fg,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        if !old.is_null() {
            SelectObject(dc, old);
        }
    }
}

unsafe extern "system" fn proc(w: HWND, m: u32, wp: usize, lp: isize) -> isize {
    match catch_unwind(AssertUnwindSafe(|| unsafe { proc_inner(w, m, wp, lp) })) {
        Ok(v) => v,
        Err(_) => unsafe {
            win_theme::end_modal_dialog(w, 0);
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
            s.mono_font = win_theme::derive_mono_font(base_font);
            let json_edit = child(
                w,
                "EDIT",
                "",
                ID_JSON,
                [24, 44, 592, 278],
                WS_TABSTOP
                    | WS_BORDER
                    | WS_VSCROLL
                    | ES_MULTILINE as u32
                    | ES_AUTOVSCROLL as u32
                    | ES_WANTRETURN as u32,
            );
            if !s.mono_font.is_null() {
                SendMessageW(json_edit, WM_SETFONT, s.mono_font as usize, 1);
            }
            win_theme::apply_control_theme(json_edit, "DarkMode_Explorer");
            win_theme::attach_edit_enhancements(json_edit, w, ID_JSON, 0);
            SendMessageW(json_edit, EM_SETLIMITTEXT, 131072, 0);
            SetDlgItemTextW(w, ID_JSON, wide(&to_crlf(&s.initial_json)).as_ptr());

            child(w, "STATIC", "Preset name", 0xffff, [16, 344, 72, 20], 0);
            let name_edit = child(
                w,
                "EDIT",
                &s.initial_name,
                ID_NAME,
                [90, 340, 148, 22],
                WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32,
            );
            win_theme::attach_edit_enhancements(name_edit, w, ID_NAME, 0);
            SendMessageW(name_edit, EM_SETLIMITTEXT, 64, 0);

            for (id, title, r) in [
                (ID_SAVE_PRESET, "Save Preset", [244, 338, 92, 26]),
                (ID_SET_DEFAULT, "Set My Default", [342, 338, 102, 26]),
                (ID_LOAD_DEFAULT, "Load My Default", [450, 338, 108, 26]),
                (ID_COPY, "Copy JSON", [16, 420, 92, 28]),
                (ID_IMPORT, "Import .json…", [114, 420, 98, 28]),
                (ID_EXPORT, "Export .json…", [218, 420, 98, 28]),
                (1, "Apply Live", [432, 420, 102, 28]),
                (ID_CLOSE, "Close", [540, 420, 84, 28]),
            ] {
                let b = child(w, "BUTTON", title, id, r, WS_TABSTOP | BS_OWNERDRAW as u32);
                win_theme::attach_interactive_button(b);
            }
            return 1;
        }
        let ptr = GetWindowLongPtrW(w, GWLP_USERDATA) as *const RefCell<State>;
        if ptr.is_null() {
            return 0;
        }
        let cell = &*ptr;
        if m == WM_COMMAND && (wp >> 16) as u32 == BN_CLICKED {
            let id = (wp & 0xffff) as i32;
            if matches!(id, ID_IMPORT | ID_EXPORT) {
                let raw = read_control_text(w, ID_JSON, 131072);
                let result: Result<Option<(String, String)>, String> = if id == ID_EXPORT {
                    parse_editor_json(&raw).and_then(|preset| {
                        let Some(path) = choose_json_path(w, true)? else {
                            return Ok(None);
                        };
                        presets::save(&path, &preset).map_err(|e| e.to_string())?;
                        Ok(Some((
                            String::new(),
                            format!("Exported verified snapshot to {}.", path.display()),
                        )))
                    })
                } else {
                    match choose_json_path(w, false) {
                        Ok(Some(path)) => (|| {
                            let mut f = fs::File::open(&path).map_err(|e| e.to_string())?;
                            let mut bytes = Vec::new();
                            f.by_ref()
                                .take(128 * 1024 + 1)
                                .read_to_end(&mut bytes)
                                .map_err(|e| e.to_string())?;
                            let preset = Preset::from_json(&bytes)?;
                            let pretty = preset.to_json()?;
                            Ok(Some((
                                pretty,
                                format!("Loaded {} — click Apply Live to preview.", path.display()),
                            )))
                        })(),
                        Ok(None) => Ok(None),
                        Err(e) => Err(e),
                    }
                };
                if let Ok(mut s) = cell.try_borrow_mut() {
                    match result {
                        Ok(Some((new_json, msg))) => {
                            if !new_json.is_empty() {
                                SetDlgItemTextW(w, ID_JSON, wide(&to_crlf(&new_json)).as_ptr());
                            }
                            s.status = msg;
                            s.status_kind = StatusKind::Success;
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
        let Ok(mut s) = cell.try_borrow_mut() else {
            return 0;
        };
        match m {
            WM_CLOSE => {
                win_theme::end_modal_dialog(w, 0);
                1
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
                let mem = CreateCompatibleDC(dc);
                let bmp = CreateCompatibleBitmap(dc, r.right, r.bottom);
                if !mem.is_null() && !bmp.is_null() {
                    let old = SelectObject(mem, bmp);
                    paint(w, &s, mem);
                    BitBlt(dc, 0, 0, r.right, r.bottom, mem, 0, 0, SRCCOPY);
                    SelectObject(mem, old);
                } else {
                    paint(w, &s, dc);
                }
                if !bmp.is_null() {
                    DeleteObject(bmp);
                }
                if !mem.is_null() {
                    DeleteDC(mem);
                }
                EndPaint(w, &ps);
                1
            }
            WM_COMMAND => {
                let id = (wp & 0xffff) as i32;
                let notify = (wp >> 16) as u32;
                if id == ID_JSON && notify == EN_CHANGE {
                    update_live_validation(w, &mut s);
                    return 1;
                }
                if notify != BN_CLICKED {
                    return 0;
                }
                if id == ID_CLOSE {
                    win_theme::end_modal_dialog(w, 0);
                    return 1;
                }
                let raw = read_control_text(w, ID_JSON, 131072);
                match id {
                    1 => match parse_editor_json(&raw) {
                        Ok(preset) => {
                            s.result = Some(preset);
                            win_theme::end_modal_dialog(w, 1);
                        }
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                            InvalidateRect(w, std::ptr::null(), 0);
                        }
                    },
                    ID_COPY => match parse_editor_json(&raw).and_then(|p| p.to_json()) {
                        Ok(pretty) => match clipboard::copy_report(&pretty) {
                            Ok(()) => {
                                s.status =
                                    "Copied validated schema-1 JSON snapshot to clipboard.".into();
                                s.status_kind = StatusKind::Success;
                            }
                            Err(e) => {
                                SendDlgItemMessageW(w, ID_JSON, EM_SETSEL, 0, -1);
                                SetFocus(GetDlgItem(w, ID_JSON));
                                s.status =
                                    format!("{e} — text selected below; press Ctrl+C to copy.");
                                s.status_kind = StatusKind::Error;
                            }
                        },
                        Err(e) => {
                            s.status = e;
                            s.status_kind = StatusKind::Error;
                        }
                    },
                    ID_SAVE_PRESET => {
                        let name = read_control_text(w, ID_NAME, 128);
                        let res = (|| -> Result<String, String> {
                            let preset = parse_editor_json(&raw)?;
                            let legacy = presets::default_path()?;
                            let store = Store::open(preset_library::path()?, Some(&legacy))?;
                            let mut editor = Editor::new(store);
                            let chosen = if name.trim().is_empty() {
                                editor.store.library.next_name("Studio")
                            } else {
                                name.trim().to_owned()
                            };
                            editor.change(|lib| lib.add(&chosen, preset))?;
                            let next = editor.store.library.next_name("Studio");
                            SetDlgItemTextW(w, ID_NAME, wide(&next).as_ptr());
                            Ok(format!("Saved preset \"{chosen}\" to Presets.json."))
                        })();
                        match res {
                            Ok(msg) => {
                                s.status = msg;
                                s.status_kind = StatusKind::Success;
                            }
                            Err(e) => {
                                s.status = e;
                                s.status_kind = StatusKind::Error;
                            }
                        }
                    }
                    ID_SET_DEFAULT => {
                        let res = (|| -> Result<String, String> {
                            let preset = parse_editor_json(&raw)?;
                            let path = presets::default_path()?;
                            presets::save(&path, &preset).map_err(|e| e.to_string())?;
                            Ok("Saved validated snapshot as My Default (MyDefault.json).".into())
                        })();
                        match res {
                            Ok(msg) => {
                                s.status = msg;
                                s.status_kind = StatusKind::Success;
                            }
                            Err(e) => {
                                s.status = e;
                                s.status_kind = StatusKind::Error;
                            }
                        }
                    }
                    ID_LOAD_DEFAULT => {
                        let res = (|| -> Result<String, String> {
                            let path = presets::default_path()?;
                            let preset = presets::load(&path)
                                .map_err(|e| e.to_string())?
                                .ok_or("No My Default saved yet. Click Set My Default first.")?;
                            preset.to_json()
                        })();
                        match res {
                            Ok(pretty) => {
                                SetDlgItemTextW(w, ID_JSON, wide(&to_crlf(&pretty)).as_ptr());
                                s.status =
                                    "Loaded My Default — click Apply Live to preview it.".into();
                                s.status_kind = StatusKind::Success;
                            }
                            Err(e) => {
                                s.status = e;
                                s.status_kind = StatusKind::Error;
                            }
                        }
                    }
                    _ => return 0,
                }
                InvalidateRect(w, std::ptr::null(), 0);
                1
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
    for n in [0u16, 0, 416, 276, 0, 0] {
        b.extend(n.to_le_bytes());
    }
    for v in "GlitchTrace — Settings Snapshot"
        .encode_utf16()
        .chain(Some(0))
    {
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
        if msg.message != WM_KEYDOWN {
            return false;
        }
        let wp = msg.wParam;
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        let focus = GetFocus();
        if wp == VK_ESCAPE as usize {
            PostMessageW(dlg, WM_COMMAND, ID_CLOSE as usize, 0);
            return true;
        }
        if (ctrl && wp == VK_RETURN as usize) || (ctrl && wp == b'S' as usize) {
            PostMessageW(dlg, WM_COMMAND, 1, 0);
            return true;
        }
        if wp == VK_RETURN as usize && !ctrl {
            let name_hwnd = GetDlgItem(dlg, ID_NAME);
            if !name_hwnd.is_null() && focus == name_hwnd {
                PostMessageW(dlg, WM_COMMAND, ID_SAVE_PRESET as usize, 0);
                return true;
            }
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

pub(crate) fn open(
    owner: HWND,
    initial_json: String,
    initial_notice: Option<(&str, bool)>,
) -> Result<Option<Preset>, String> {
    let initial_preset = parse_editor_json(&initial_json).ok();
    let suggested_name = preset_library::path()
        .ok()
        .and_then(|p| Store::open(p, None).ok())
        .map(|s| s.library.next_name("Studio"))
        .unwrap_or_else(|| "Studio 1".into());
    let (status, status_kind) = match initial_notice {
        Some((msg, true)) => (msg.to_owned(), StatusKind::Error),
        Some((msg, false)) => (msg.to_owned(), StatusKind::Info),
        None => (
            "Edit or paste schema-1 JSON, copy, export/import .json, or promote to My Default."
                .into(),
            StatusKind::Info,
        ),
    };
    let state = RefCell::new(State {
        initial_json,
        initial_preset,
        initial_name: suggested_name,
        result: None,
        status,
        status_kind,
        bg_brush: unsafe { CreateSolidBrush(color(BG)) },
        edit_brush: unsafe { CreateSolidBrush(color(EDIT)) },
        mono_font: std::ptr::null_mut(),
        caption_font: std::ptr::null_mut(),
    });
    let t = dialog_template();
    unsafe {
        win_theme::run_modal_dialog(
            &t,
            owner,
            Some(proc),
            &state as *const _ as isize,
            Some(12),
            |dlg, msg| handle_modal_key(dlg, msg),
        )
        .map_err(|err| format!("Could not open snapshot dialog (Win32 {err})"))?;
    }
    Ok(state.into_inner().result.take())
}
