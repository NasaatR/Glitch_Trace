//! Native modal preset manager. No AE callbacks occur in its window procedure.
use crate::{
    clipboard,
    dialog_template::{
        self, APPLY_LOOK, COPY, DELETE, DUPLICATE, EXPORT_PACK, IMPORT, IMPORT_PACK, LIST, NAME,
        RENAME, SAVE, SEARCH, SET_DEFAULT, SNAPSHOT, STATUS, UNDO, UPDATE,
    },
    preset_library::{self, Editor, FACTORY_NAME, Library, MAX_NAME_UNITS, Store},
    presets::{self, Preset},
    style_editor,
    win_snapshot::SnapshotOutcome,
    win_theme::{
        self, BG, ButtonKind, EDIT, EM_SETCUEBANNER, ERROR_TEXT, ODT_LISTBOX, SUCCESS_TEXT,
        TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, color, wide,
    },
};
use std::{
    ffi::{OsString, c_void},
    fs,
    io::Read,
    os::windows::ffi::OsStringExt,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{CreateSolidBrush, DeleteObject, HBRUSH, HDC, SetBkColor, SetTextColor},
    UI::{
        Controls::{
            DRAWITEMSTRUCT,
            Dialogs::{
                CommDlgExtendedError, GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST,
                OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
            },
            MEASUREITEMSTRUCT,
        },
        Input::KeyboardAndMouse::{
            GetKeyState, SetFocus, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_RETURN,
        },
        WindowsAndMessaging::{
            BN_CLICKED, BS_OWNERDRAW, GWL_STYLE, GetDlgCtrlID, IDNO, IDYES, MB_ICONQUESTION,
            MB_YESNOCANCEL, MSG, MessageBoxW, PostMessageW, SendMessageW, WM_COMMAND,
            WM_CTLCOLORBTN, WM_CTLCOLORDLG, WM_CTLCOLOREDIT, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC,
            WM_DRAWITEM, WM_KEYDOWN, WM_MEASUREITEM,
        },
    },
};

type H = *mut c_void;

#[derive(Clone)]
enum RowKind {
    Factory,
    TextLook(usize),
    Motion(usize),
    User { id: String },
}

#[derive(Clone)]
struct Row {
    kind: RowKind,
    title: String,
    badge: &'static str,
    is_default: bool,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn GetActiveWindow() -> H;
    fn SetWindowLongPtrW(window: H, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(window: H, index: i32) -> isize;
    fn SendDlgItemMessageW(window: H, id: i32, message: u32, w: usize, l: isize) -> isize;
    fn SetDlgItemTextW(window: H, id: i32, text: *const u16) -> i32;
    fn GetDlgItemTextW(window: H, id: i32, text: *mut u16, max: i32) -> u32;
    fn GetDlgItem(window: H, id: i32) -> H;
    fn EnableWindow(window: H, enabled: i32) -> i32;
    fn GetFocus() -> H;
    fn InvalidateRect(window: H, rect: *const c_void, erase: i32) -> i32;
}

fn text(window: H, id: i32, value: &str) {
    unsafe {
        SetDlgItemTextW(window, id, wide(value).as_ptr());
    }
}

fn read_text(window: H, id: i32, cap: usize) -> String {
    let mut data = vec![0u16; cap + 1];
    let n = unsafe { GetDlgItemTextW(window, id, data.as_mut_ptr(), data.len() as i32) } as usize;
    String::from_utf16_lossy(&data[..n])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusTone {
    Info,
    Success,
    Error,
}

struct State {
    editor: Editor,
    current: Preset,
    my_default: Option<Preset>,
    result: Option<Preset>,
    error: Option<String>,
    status: String,
    status_tone: StatusTone,
    initial_selected: Option<String>,
    visible_rows: Vec<Row>,
    syncing: bool,
    bg_brush: HBRUSH,
    edit_brush: HBRUSH,
    status_hwnd: H,
    tooltip: HWND,
}

impl Drop for State {
    fn drop(&mut self) {
        unsafe {
            if !self.tooltip.is_null() {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.tooltip);
            }
            if !self.bg_brush.is_null() {
                DeleteObject(self.bg_brush);
            }
            if !self.edit_brush.is_null() {
                DeleteObject(self.edit_brush);
            }
        }
    }
}

unsafe fn choose_pack_path(owner: HWND, save: bool) -> Result<Option<PathBuf>, String> {
    unsafe {
        let filter = wide("GlitchTrace Preset Pack (*.json)\0*.json\0All files (*.*)\0*.*\0");
        let title = wide(if save {
            "Export GlitchTrace Preset Pack"
        } else {
            "Import GlitchTrace Preset Pack"
        });
        let ext = wide("json");
        let mut buf = vec![0u16; 4096];
        if save {
            let def = wide("GlitchTrace_PresetPack.json");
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
                Err(format!("Preset pack dialog failed ({err})"))
            };
        }
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Ok(Some(PathBuf::from(OsString::from_wide(&buf[..end]))))
    }
}

impl State {
    fn selected_row(&self, window: H) -> Option<&Row> {
        let index = unsafe { SendDlgItemMessageW(window, LIST, 0x0188, 0, 0) };
        if index < 0 {
            None
        } else {
            self.visible_rows.get(index as usize)
        }
    }

    fn selected_id(&self, window: H) -> Option<String> {
        match self.selected_row(window)?.kind {
            RowKind::User { ref id } => Some(id.clone()),
            _ => None,
        }
    }

    fn selected(&self, window: H) -> Result<Preset, String> {
        let Some(row) = self.selected_row(window) else {
            return Err("Select a preset first".into());
        };
        match row.kind {
            RowKind::Factory => Ok(Preset::default()),
            RowKind::Motion(i) => preset_library::commercial_motion()
                .get(i)
                .map(|p| p.preset.clone())
                .ok_or_else(|| "Invalid motion preset".into()),
            RowKind::TextLook(idx) => crate::text_looks::apply(&self.current, idx)
                .ok_or_else(|| "Invalid text look".into()),
            RowKind::User { ref id } => self
                .editor
                .store
                .library
                .get(id)
                .map(|p| p.preset.clone())
                .map_err(|_| "Select a preset first".into()),
        }
    }

    fn matches_default(&self, preset: &Preset) -> bool {
        self.my_default
            .as_ref()
            .is_some_and(|d| crate::controls::same_values(d, preset))
    }

    fn build_rows(&self, query: &str) -> Vec<Row> {
        let q = query.trim().to_lowercase();
        let matches = |title: &str, badge: &str| {
            q.is_empty() || title.to_lowercase().contains(&q) || badge.to_lowercase().contains(&q)
        };
        let mut out = Vec::new();
        let factory = Preset::default();
        let f_def = self.matches_default(&factory);
        let f_badge = if f_def { "Default*" } else { "Factory" };
        if matches(FACTORY_NAME, f_badge) {
            out.push(Row {
                kind: RowKind::Factory,
                title: FACTORY_NAME.into(),
                badge: f_badge,
                is_default: f_def,
            });
        }
        for (i, entry) in preset_library::commercial_motion().iter().enumerate() {
            let is_default = self.matches_default(&entry.preset);
            let badge = if is_default { "Motion*" } else { "Motion" };
            if matches(&entry.name, badge) {
                out.push(Row {
                    kind: RowKind::Motion(i),
                    title: entry.name.clone(),
                    badge,
                    is_default,
                });
            }
        }
        for (i, &title) in crate::text_looks::NAMES.iter().enumerate() {
            if matches(title, "Look") {
                out.push(Row {
                    kind: RowKind::TextLook(i),
                    title: title.into(),
                    badge: "Look",
                    is_default: false,
                });
            }
        }
        for p in &self.editor.store.library.presets {
            let is_def = self.matches_default(&p.preset);
            let badge = if is_def { "Default" } else { "Saved" };
            if matches(&p.name, badge) {
                out.push(Row {
                    kind: RowKind::User { id: p.id.clone() },
                    title: p.name.clone(),
                    badge,
                    is_default: is_def,
                });
            }
        }
        out
    }

    fn selection_changed(&mut self, window: H) {
        let id = self.selected_id(window);
        let selected = id
            .as_deref()
            .and_then(|id| self.editor.store.library.get(id).ok());
        self.syncing = true;
        text(
            window,
            NAME,
            selected
                .map(|p| p.name.clone())
                .unwrap_or_else(|| self.editor.store.library.next_name("Preset"))
                .as_str(),
        );
        self.syncing = false;
        for control in [UPDATE, RENAME, DELETE] {
            unsafe {
                EnableWindow(
                    GetDlgItem(window, control as i32),
                    i32::from(selected.is_some()),
                );
            }
        }
        unsafe {
            EnableWindow(
                GetDlgItem(window, UNDO as i32),
                i32::from(self.editor.can_undo()),
            );
            let has_sel = i32::from(self.selected_row(window).is_some());
            for control in [COPY, DUPLICATE, SET_DEFAULT, SNAPSHOT, APPLY_LOOK, 1] {
                EnableWindow(GetDlgItem(window, control as i32), has_sel);
            }
            let has_saved = i32::from(!self.editor.store.library.presets.is_empty());
            EnableWindow(GetDlgItem(window, EXPORT_PACK as i32), has_saved);
        }
        if self.visible_rows.is_empty() && !read_text(window, SEARCH, 64).trim().is_empty() {
            text(
                window,
                STATUS,
                "No matching presets. Clear filter to see all presets.",
            );
        } else {
            text(window, STATUS, &self.status);
        }
    }

    fn refresh(&mut self, window: H, selected: Option<&str>) {
        let query = read_text(window, SEARCH, 64);
        self.visible_rows = self.build_rows(&query);
        unsafe {
            SendDlgItemMessageW(window, LIST, 0x000b, 0, 0); // WM_SETREDRAW = FALSE
            SendDlgItemMessageW(window, LIST, 0x0184, 0, 0); // LB_RESETCONTENT
        }
        let mut index = 0;
        for (n, row) in self.visible_rows.iter().enumerate() {
            let title = wide(&row.title);
            unsafe {
                SendDlgItemMessageW(window, LIST, 0x0180, 0, title.as_ptr() as isize);
            }
            if let RowKind::User { ref id } = row.kind
                && Some(id.as_str()) == selected
            {
                index = n;
            }
        }
        unsafe {
            if !self.visible_rows.is_empty() {
                SendDlgItemMessageW(window, LIST, 0x0186, index, 0); // LB_SETCURSEL
            }
            SendDlgItemMessageW(window, LIST, 0x000b, 1, 0); // WM_SETREDRAW = TRUE
            let list = GetDlgItem(window, LIST);
            if !list.is_null() {
                InvalidateRect(list, std::ptr::null(), 1);
            }
        }
        self.selection_changed(window);
    }

    fn sync_after_snapshot(&mut self, saved_preset: bool) -> Result<(), String> {
        let def_path = presets::default_path().ok();
        let lib_path = if saved_preset {
            Some(preset_library::path()?)
        } else {
            None
        };
        self.sync_after_snapshot_in(saved_preset, def_path.as_deref(), lib_path.as_deref())
    }

    fn sync_after_snapshot_in(
        &mut self,
        saved_preset: bool,
        default_path: Option<&std::path::Path>,
        library_path: Option<&std::path::Path>,
    ) -> Result<(), String> {
        self.my_default = default_path.and_then(|p| presets::load(p).ok().flatten());
        if saved_preset && let Some(path) = library_path {
            let store = Store::open(path.to_path_buf(), None)?;
            self.editor = Editor::new(store);
        }
        Ok(())
    }

    fn resolve_snapshot_outcome(&self, outcome: SnapshotOutcome) -> Result<Preset, String> {
        match outcome {
            SnapshotOutcome::ReplaceAll(p) => Ok(p),
            SnapshotOutcome::ApplyLook(p) => style_editor::merge_appearance_look(&self.current, &p),
        }
    }

    fn action(&mut self, window: H, command: usize) -> Result<(), String> {
        let selected = self.selected_id(window);
        let title = read_text(window, NAME, MAX_NAME_UNITS);
        let next = match command {
            SAVE => {
                let current = self.current.clone();
                let id = self.editor.change(|library| library.add(&title, current))?;
                self.status = "Saved the current effect settings.".into();
                self.status_tone = StatusTone::Success;
                Some(id)
            }
            UPDATE => {
                let id = selected.ok_or("Select one of your saved presets")?;
                let current = self.current.clone();
                self.editor.change(|library| library.update(&id, current))?;
                self.status =
                    "Updated from the current effect. Undo restores the previous preset.".into();
                self.status_tone = StatusTone::Success;
                Some(id)
            }
            RENAME => {
                let id = selected.ok_or("The common default cannot be renamed")?;
                self.editor.change(|library| library.rename(&id, &title))?;
                self.status = "Preset renamed.".into();
                self.status_tone = StatusTone::Success;
                Some(id)
            }
            DUPLICATE => {
                let p = self.selected(window)?;
                let title = if self
                    .editor
                    .store
                    .library
                    .presets
                    .iter()
                    .any(|p| p.name.to_lowercase() == title.trim().to_lowercase())
                {
                    self.editor.store.library.next_name("Copy")
                } else {
                    title
                };
                let id = self.editor.change(|library| library.add(&title, p))?;
                self.status = "Copied the selected preset into a new saved preset.".into();
                self.status_tone = StatusTone::Success;
                Some(id)
            }
            DELETE => {
                let id = selected.ok_or("The common default cannot be deleted")?;
                self.editor.change(|library| library.remove(&id))?;
                self.status = "Preset removed. Undo restores it.".into();
                self.status_tone = StatusTone::Info;
                None
            }
            UNDO => {
                self.editor.undo()?;
                self.status = "Last preset change undone.".into();
                self.status_tone = StatusTone::Info;
                None
            }
            COPY => {
                let json = self.selected(window)?.to_json()?;
                match clipboard::copy_report(&json) {
                    Ok(()) => {
                        self.status =
                            "Selected preset copied. Paste into another instance or JSON…".into();
                        self.status_tone = StatusTone::Success;
                    }
                    Err(err) => {
                        let msg = format!("{err} — text selected; press Ctrl+C or Export.");
                        let session = crate::win_snapshot::open(
                            window as HWND,
                            json,
                            Some(&self.current),
                            Some((&msg, true)),
                        )?;
                        self.sync_after_snapshot(session.saved_preset)?;
                        if let Some(outcome) = session.outcome {
                            let p = self.resolve_snapshot_outcome(outcome)?;
                            let imported_name = self.editor.store.library.next_name("Imported");
                            let id = self.editor.change(|lib| lib.add(&imported_name, p))?;
                            self.status = "Saved edited JSON as a new preset.".into();
                            self.status_tone = StatusTone::Success;
                            self.refresh(window, Some(&id));
                            return Ok(());
                        }
                        if session.saved_preset {
                            self.status = "Saved preset from snapshot editor.".into();
                            self.status_tone = StatusTone::Success;
                        } else {
                            self.status = "Opened JSON fallback.".into();
                            self.status_tone = StatusTone::Info;
                        }
                    }
                }
                selected
            }
            IMPORT => {
                let p = match clipboard::read_text().and_then(|t| Preset::from_json(t.as_bytes())) {
                    Ok(p) => p,
                    Err(err) => {
                        let fallback = self
                            .selected(window)
                            .unwrap_or_else(|_| self.current.clone())
                            .to_json()?;
                        let session = crate::win_snapshot::open(
                            window as HWND,
                            fallback,
                            Some(&self.current),
                            Some((&err, true)),
                        )?;
                        self.sync_after_snapshot(session.saved_preset)?;
                        match session.outcome {
                            Some(outcome) => self.resolve_snapshot_outcome(outcome)?,
                            None => {
                                if session.saved_preset {
                                    self.status = "Saved preset from snapshot editor.".into();
                                    self.status_tone = StatusTone::Success;
                                }
                                self.refresh(window, selected.as_deref());
                                return Ok(());
                            }
                        }
                    }
                };
                let id = self.editor.change(|library| library.add(&title, p))?;
                self.status = "Imported settings. Apply uses the selected preset.".into();
                self.status_tone = StatusTone::Success;
                Some(id)
            }
            SET_DEFAULT => {
                let p = self.selected(window)?;
                let path = presets::default_path()?;
                presets::save(&path, &p).map_err(|e| e.to_string())?;
                self.my_default = Some(p);
                self.status = "Saved selected preset as My Default (MyDefault.json).".into();
                self.status_tone = StatusTone::Success;
                selected
            }
            SNAPSHOT => {
                let p = self.selected(window)?;
                let json = p.to_json()?;
                let session =
                    crate::win_snapshot::open(window as HWND, json, Some(&self.current), None)?;
                self.sync_after_snapshot(session.saved_preset)?;
                if let Some(outcome) = session.outcome {
                    let edited = self.resolve_snapshot_outcome(outcome)?;
                    let chosen = if self
                        .editor
                        .store
                        .library
                        .presets
                        .iter()
                        .any(|x| x.name.eq_ignore_ascii_case(title.trim()))
                    {
                        self.editor.store.library.next_name("Imported")
                    } else {
                        title
                    };
                    let id = self.editor.change(|library| library.add(&chosen, edited))?;
                    self.status = format!("Imported \"{chosen}\" from snapshot.");
                    self.status_tone = StatusTone::Success;
                    self.refresh(window, Some(&id));
                    return Ok(());
                }
                if session.saved_preset {
                    self.status = "Saved preset from snapshot editor.".into();
                    self.status_tone = StatusTone::Success;
                }
                selected
            }
            EXPORT_PACK => {
                let query = read_text(window, SEARCH, 64);
                let filtered_ids: Option<Vec<String>> = if query.trim().is_empty() {
                    None
                } else {
                    Some(
                        self.visible_rows
                            .iter()
                            .filter_map(|r| match &r.kind {
                                RowKind::User { id } => Some(id.clone()),
                                _ => None,
                            })
                            .collect(),
                    )
                };
                let pack = self
                    .editor
                    .store
                    .library
                    .pack_for_ids(filtered_ids.as_deref())?;
                let json = pack.to_pack_json()?;
                if let Some(path) = unsafe { choose_pack_path(window as HWND, true) }? {
                    presets::write_verified(&path, json.as_bytes()).map_err(|e| e.to_string())?;
                    self.status = format!(
                        "Exported {} preset(s) to {}.",
                        pack.presets.len(),
                        path.display()
                    );
                    self.status_tone = StatusTone::Success;
                }
                selected
            }
            IMPORT_PACK => {
                if let Some(path) = unsafe { choose_pack_path(window as HWND, false) }? {
                    let mut f = fs::File::open(&path).map_err(|e| e.to_string())?;
                    let mut bytes = Vec::new();
                    f.by_ref()
                        .take(1024 * 1024 + 1)
                        .read_to_end(&mut bytes)
                        .map_err(|e| e.to_string())?;
                    let pack = Library::from_pack_json(&bytes)?;
                    let replace = if self.editor.store.library.presets.is_empty() {
                        false
                    } else {
                        let prompt = format!(
                            "Import {} preset(s) from pack?\n\nYes = Merge with your {} saved presets (skips unchanged, renames conflicts)\nNo = Replace current preset library (Undo restores)\nCancel = Abort",
                            pack.presets.len(),
                            self.editor.store.library.presets.len()
                        );
                        let choice = unsafe {
                            MessageBoxW(
                                window as HWND,
                                wide(&prompt).as_ptr(),
                                wide("GlitchTrace — Import Preset Pack").as_ptr(),
                                MB_YESNOCANCEL | MB_ICONQUESTION,
                            )
                        };
                        if choice == IDYES {
                            false
                        } else if choice == IDNO {
                            true
                        } else {
                            return Ok(());
                        }
                    };
                    if replace {
                        let count = self.editor.change(|lib| lib.replace_pack(pack))?;
                        self.status = format!(
                            "Replaced library with {count} pack preset(s) (Undo restores)."
                        );
                    } else {
                        let stats = self.editor.change(|lib| lib.merge_pack(&pack))?;
                        self.status = stats.summary();
                    }
                    self.status_tone = StatusTone::Success;
                }
                None
            }
            _ => return Ok(()),
        };
        self.refresh(window, next.as_deref());
        Ok(())
    }
}

unsafe fn process(window: H, message: u32, w: usize, l: isize) -> isize {
    unsafe {
        if message == 0x0110 {
            SetWindowLongPtrW(window, -21, l);
            win_theme::apply_dark_chrome(window as HWND);
            for id in [
                1,
                2,
                SAVE as i32,
                UPDATE as i32,
                RENAME as i32,
                DUPLICATE as i32,
                DELETE as i32,
                UNDO as i32,
                COPY as i32,
                IMPORT as i32,
                SET_DEFAULT as i32,
                SNAPSHOT as i32,
                EXPORT_PACK as i32,
                IMPORT_PACK as i32,
                APPLY_LOOK as i32,
            ] {
                let btn = GetDlgItem(window, id);
                if !btn.is_null() {
                    let style = GetWindowLongPtrW(btn, GWL_STYLE);
                    SetWindowLongPtrW(btn, GWL_STYLE, (style & !0xf) | BS_OWNERDRAW as isize);
                    win_theme::attach_interactive_button(btn as HWND);
                }
            }
            let list = GetDlgItem(window, LIST);
            if !list.is_null() {
                win_theme::apply_control_theme(list as HWND, "DarkMode_Explorer");
            }
            let search = GetDlgItem(window, SEARCH);
            if !search.is_null() {
                win_theme::attach_edit_enhancements(search as HWND, window as HWND, SEARCH, 0);
                let cue = wide("Filter presets…");
                SendDlgItemMessageW(window, SEARCH, EM_SETCUEBANNER, 1, cue.as_ptr() as isize);
            }
            let name_hwnd = GetDlgItem(window, NAME);
            if !name_hwnd.is_null() {
                win_theme::attach_edit_enhancements(name_hwnd as HWND, window as HWND, NAME, 0);
            }
            SendDlgItemMessageW(window, NAME, 0x00c5, MAX_NAME_UNITS, 0);
            let state = &mut *(l as *mut State);
            state.status_hwnd = GetDlgItem(window, STATUS);
            state.tooltip = win_theme::create_tooltip(window as HWND);
            if !state.tooltip.is_null() {
                for (id, msg) in [
                    (
                        EXPORT_PACK as i32,
                        "Export saved (or filtered) presets as a portable .json pack",
                    ),
                    (
                        IMPORT_PACK as i32,
                        "Import a multi-preset .json pack (Merge or Replace, undoable)",
                    ),
                    (
                        APPLY_LOOK as i32,
                        "Apply visual style only — preserves Detection, Tracking & Text content",
                    ),
                    (
                        SET_DEFAULT as i32,
                        "Promote selected preset to My Default (MyDefault.json)",
                    ),
                    (
                        SNAPSHOT as i32,
                        "Open JSON snapshot editor & My Default promoter",
                    ),
                    (
                        1,
                        "Apply full selected preset to effect (Ctrl+Enter / Ctrl+S)",
                    ),
                ] {
                    let h = GetDlgItem(window, id);
                    if !h.is_null() {
                        win_theme::add_tooltip(state.tooltip, h, msg);
                    }
                }
            }
            let init_sel = state.initial_selected.clone();
            state.refresh(window, init_sel.as_deref());
            return 1;
        }
        if message == 0x0010 {
            win_theme::end_modal_dialog(window as HWND, 0);
            return 1;
        }
        if message == 0x0082 {
            SetWindowLongPtrW(window, -21, 0);
            return 0;
        }
        let ptr = GetWindowLongPtrW(window, -21) as *mut State;
        if ptr.is_null() {
            return 0;
        }
        match message {
            WM_CTLCOLORDLG => return (*ptr).bg_brush as isize,
            WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                let dc = w as HDC;
                let ctrl = l as H;
                let is_status = ctrl == (*ptr).status_hwnd;
                let text_color = if is_status {
                    match (*ptr).status_tone {
                        StatusTone::Error => ERROR_TEXT,
                        StatusTone::Success => SUCCESS_TEXT,
                        StatusTone::Info => TEXT_MUTED,
                    }
                } else {
                    TEXT_SECONDARY
                };
                SetTextColor(dc, color(text_color));
                SetBkColor(dc, color(BG));
                return (*ptr).bg_brush as isize;
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
                let dc = w as HDC;
                SetTextColor(dc, color(TEXT_PRIMARY));
                SetBkColor(dc, color(EDIT));
                return (*ptr).edit_brush as isize;
            }
            WM_MEASUREITEM => {
                let mis = &mut *(l as *mut MEASUREITEMSTRUCT);
                if mis.CtlType == ODT_LISTBOX {
                    mis.itemHeight =
                        (win_theme::font_line_height(window as HWND) + 6).max(22) as u32;
                    return 1;
                }
                return 0;
            }
            WM_DRAWITEM => {
                let d = &*(l as *const DRAWITEMSTRUCT);
                if d.CtlType == ODT_LISTBOX {
                    let state = &*ptr;
                    if let Some(row) = state.visible_rows.get(d.itemID as usize) {
                        win_theme::draw_listbox_row(d, &row.title, Some(row.badge), row.is_default);
                    }
                    return 1;
                }
                let mut buf = [0u16; 128];
                let n = GetDlgItemTextW(window, d.CtlID as i32, buf.as_mut_ptr(), 128);
                let title = String::from_utf16_lossy(&buf[..n as usize]);
                let kind = if d.CtlID == 1 {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                };
                win_theme::draw_button_item(d, &title, kind);
                return 1;
            }
            0x0111 => {}
            _ => return 0,
        }
        let id = w & 0xffff;
        let notification = (w >> 16) & 0xffff;
        if (*ptr).syncing {
            return 0;
        }
        if id != 1
            && id != 2
            && id != LIST as usize
            && id != SEARCH as usize
            && !(SAVE..=APPLY_LOOK).contains(&id)
        {
            return 0;
        }
        let state = &mut *ptr;
        if id == 2 {
            win_theme::end_modal_dialog(window as HWND, 0);
            return 1;
        }
        if id == SEARCH as usize && notification == 0x0300 {
            let keep = state.selected_id(window);
            state.refresh(window, keep.as_deref());
            return 1;
        }
        if id == LIST as usize && notification == 1 {
            state.selection_changed(window);
            return 1;
        }
        let apply = id == 1 || id == APPLY_LOOK || (id == LIST as usize && notification == 2);
        if apply {
            if id == 1
                && GetFocus() == GetDlgItem(window, NAME)
                && GetKeyState(VK_CONTROL as i32) >= 0
            {
                if let Err(e) = state.action(window, SAVE) {
                    state.status = e;
                    state.status_tone = StatusTone::Error;
                    text(window, STATUS, &state.status);
                    InvalidateRect(GetDlgItem(window, STATUS), std::ptr::null(), 1);
                }
                return 1;
            }
            let res = state.selected(window).and_then(|p| {
                p.validate()?;
                if id == APPLY_LOOK {
                    style_editor::merge_appearance_look(&state.current, &p)
                } else {
                    Ok(p)
                }
            });
            match res {
                Ok(p) => {
                    state.result = Some(p);
                    win_theme::end_modal_dialog(window as HWND, 1);
                }
                Err(e) => {
                    state.status = e;
                    state.status_tone = StatusTone::Error;
                    text(window, STATUS, &state.status);
                    InvalidateRect(GetDlgItem(window, STATUS), std::ptr::null(), 1);
                }
            }
            return 1;
        }
        if (SAVE..=IMPORT_PACK).contains(&id) {
            if let Err(e) = state.action(window, id) {
                state.status = e;
                state.status_tone = StatusTone::Error;
                text(window, STATUS, &state.status);
                InvalidateRect(GetDlgItem(window, STATUS), std::ptr::null(), 1);
            }
            return 1;
        }
        0
    }
}

unsafe extern "system" fn dialog_proc(window: H, message: u32, w: usize, l: isize) -> isize {
    match catch_unwind(AssertUnwindSafe(|| unsafe {
        process(window, message, w, l)
    })) {
        Ok(value) => value,
        Err(_) => unsafe {
            let p = GetWindowLongPtrW(window, -21) as *mut State;
            if !p.is_null() {
                (*p).error = Some(
                    "The preset window encountered an error. Reopen it to reload saved presets."
                        .into(),
                );
            }
            win_theme::end_modal_dialog(window as HWND, 0);
            1
        },
    }
}

unsafe fn handle_modal_key(dlg: HWND, msg: &MSG) -> bool {
    unsafe {
        if msg.message != WM_KEYDOWN {
            return false;
        }
        let wp = msg.wParam;
        let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
        let focus = GetFocus();
        let search = GetDlgItem(dlg, SEARCH);
        let list = GetDlgItem(dlg, LIST);

        if wp == VK_ESCAPE as usize {
            PostMessageW(dlg, WM_COMMAND, 2, 0);
            return true;
        }
        if (ctrl && wp == VK_RETURN as usize) || (ctrl && wp == b'S' as usize) {
            PostMessageW(dlg, WM_COMMAND, 1, 0);
            return true;
        }
        if ctrl && wp == b'F' as usize && !search.is_null() {
            SetFocus(search);
            SendMessageW(search, win_theme::EM_SETSEL, 0, -1);
            return true;
        }
        if ctrl && wp == b'Z' as usize {
            if win_theme::is_edit_control(focus)
                && SendMessageW(focus, win_theme::EM_CANUNDO, 0, 0) != 0
            {
                return false;
            }
            PostMessageW(dlg, WM_COMMAND, UNDO, 0);
            return true;
        }
        if (wp == VK_RETURN as usize || wp == VK_DOWN as usize)
            && !search.is_null()
            && focus == search
        {
            if !list.is_null() {
                SetFocus(list);
            }
            return true;
        }
        if wp == VK_RETURN as usize && !focus.is_null() && !win_theme::is_edit_control(focus) {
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
        false
    }
}

pub fn manage(current: Preset) -> Result<Option<Preset>, String> {
    manage_with_owner(current, unsafe { GetActiveWindow() } as HWND)
}

pub(crate) fn manage_with_owner(current: Preset, owner: HWND) -> Result<Option<Preset>, String> {
    current.validate()?;
    let legacy = presets::default_path()?;
    let my_default = presets::load(&legacy).ok().flatten();
    let store = Store::open(preset_library::path()?, Some(&legacy))?;
    let initial_selected = store
        .library
        .presets
        .iter()
        .find(|p| crate::controls::same_values(&p.preset, &current))
        .map(|p| p.id.clone());
    let status = store.notice.clone().unwrap_or_else(|| {
        "Ctrl+F Filter · Motion applies a full preset · Look changes text only.".into()
    });
    let mut state = State {
        editor: Editor::new(store),
        current,
        my_default,
        result: None,
        error: None,
        status,
        status_tone: StatusTone::Info,
        initial_selected,
        visible_rows: Vec::new(),
        syncing: false,
        bg_brush: unsafe { CreateSolidBrush(color(BG)) },
        edit_brush: unsafe { CreateSolidBrush(color(EDIT)) },
        status_hwnd: std::ptr::null_mut(),
        tooltip: std::ptr::null_mut(),
    };
    let template = dialog_template::presets();
    unsafe {
        win_theme::run_modal_dialog(
            &template,
            owner,
            Some(dialog_proc),
            &mut state as *mut _ as isize,
            Some(12),
            |dlg, msg| handle_modal_key(dlg, msg),
        )
        .map_err(|err| format!("Could not open presets ({err})"))?;
    }
    if let Some(error) = state.error.take() {
        return Err(error);
    }
    Ok(state.result.take())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn sync_after_snapshot_reloads_child_library_and_my_default() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "GlitchTrace-win-presets-{}-{stamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let lib_path = dir.join("Presets.json");
        let def_path = dir.join("MyDefault.json");

        let store = Store::open(lib_path.clone(), None).unwrap();
        let mut state = State {
            editor: Editor::new(store),
            current: Preset::default(),
            my_default: None,
            result: None,
            error: None,
            status: String::new(),
            status_tone: StatusTone::Info,
            initial_selected: None,
            visible_rows: Vec::new(),
            syncing: false,
            bg_brush: std::ptr::null_mut(),
            edit_brush: std::ptr::null_mut(),
            status_hwnd: std::ptr::null_mut(),
            tooltip: std::ptr::null_mut(),
        };

        // Simulate child Snapshot modal writing Presets.json and MyDefault.json.
        let mut child_editor = Editor::new(Store::open(lib_path.clone(), None).unwrap());
        let mut child_preset = Preset::default();
        child_preset.settings.border_width = 9.0;
        child_editor
            .change(|lib| lib.add("Snapshot Child", child_preset.clone()))
            .unwrap();
        presets::save(&def_path, &child_preset).unwrap();

        state
            .sync_after_snapshot_in(true, Some(&def_path), Some(&lib_path))
            .unwrap();
        assert_eq!(state.editor.store.library.presets.len(), 1);
        assert!(state.my_default.is_some());
        // Parent manager can continue mutating without "Presets changed in another window".
        state
            .editor
            .change(|lib| lib.add("Parent Followup", Preset::default()))
            .unwrap();
        assert_eq!(state.editor.store.library.presets.len(), 2);

        fs::remove_dir_all(dir).unwrap();
    }
}
