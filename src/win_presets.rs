//! Native modal preset manager. No AE callbacks occur in its window procedure.
use crate::{
    clipboard,
    preset_library::{self, Editor, FACTORY_NAME, MAX_NAME_UNITS, Store},
    presets::{self, Preset},
};
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
};
type H = *mut c_void;
const BUILTIN_COUNT: usize = 1 + crate::text_looks::NAMES.len();
use crate::dialog_template::{
    self, COPY, DELETE, DUPLICATE, IMPORT, LIST, NAME, RENAME, SAVE, STATUS, UNDO, UPDATE,
};
#[link(name = "user32")]
unsafe extern "system" {
    fn DialogBoxIndirectParamW(
        instance: H,
        template: *const c_void,
        owner: H,
        proc: Option<unsafe extern "system" fn(H, u32, usize, isize) -> isize>,
        param: isize,
    ) -> isize;
    fn GetActiveWindow() -> H;
    fn EndDialog(dialog: H, result: isize) -> i32;
    fn SetWindowLongPtrW(window: H, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(window: H, index: i32) -> isize;
    fn SendDlgItemMessageW(window: H, id: i32, message: u32, w: usize, l: isize) -> isize;
    fn SetDlgItemTextW(window: H, id: i32, text: *const u16) -> i32;
    fn GetDlgItemTextW(window: H, id: i32, text: *mut u16, max: i32) -> u32;
    fn GetDlgItem(window: H, id: i32) -> H;
    fn EnableWindow(window: H, enabled: i32) -> i32;
    fn GetFocus() -> H;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLastError() -> u32;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn text(window: H, id: i32, value: &str) {
    unsafe {
        SetDlgItemTextW(window, id, wide(value).as_ptr());
    }
}
fn name(window: H) -> String {
    let mut data = [0u16; MAX_NAME_UNITS + 1];
    let n = unsafe { GetDlgItemTextW(window, NAME, data.as_mut_ptr(), data.len() as i32) } as usize;
    String::from_utf16_lossy(&data[..n])
}
struct State {
    editor: Editor,
    current: Preset,
    result: Option<Preset>,
    error: Option<String>,
    status: String,
    initial_selected: Option<String>,
}
impl State {
    fn selected_id(&self, window: H) -> Option<String> {
        let index = unsafe { SendDlgItemMessageW(window, LIST, 0x0188, 0, 0) };
        if index < BUILTIN_COUNT as isize {
            None
        } else {
            self.editor
                .store
                .library
                .presets
                .get(index as usize - BUILTIN_COUNT)
                .map(|p| p.id.clone())
        }
    }
    fn selected(&self, window: H) -> Result<Preset, String> {
        let index = unsafe { SendDlgItemMessageW(window, LIST, 0x0188, 0, 0) };
        if index == 0 {
            return Ok(Preset::default());
        }
        if index < 0 {
            return Err("Select a preset first".into());
        }
        if index < BUILTIN_COUNT as isize {
            return crate::text_looks::apply(&self.current, index as usize - 1)
                .ok_or_else(|| "Invalid text look".into());
        }
        self.editor
            .store
            .library
            .presets
            .get(index as usize - BUILTIN_COUNT)
            .map(|p| p.preset.clone())
            .ok_or_else(|| "Select a preset first".into())
    }
    fn selection_changed(&self, window: H) {
        let id = self.selected_id(window);
        let selected = id
            .as_deref()
            .and_then(|id| self.editor.store.library.get(id).ok());
        text(
            window,
            NAME,
            selected
                .map(|p| p.name.clone())
                .unwrap_or_else(|| self.editor.store.library.next_name("Preset"))
                .as_str(),
        );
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
        }
        text(window, STATUS, &self.status);
    }
    fn refresh(&self, window: H, selected: Option<&str>) {
        unsafe {
            SendDlgItemMessageW(window, LIST, 0x0184, 0, 0);
        }
        let title = wide(FACTORY_NAME);
        unsafe {
            SendDlgItemMessageW(window, LIST, 0x0180, 0, title.as_ptr() as isize);
        }
        for title in crate::text_looks::NAMES {
            let title = wide(title);
            unsafe {
                SendDlgItemMessageW(window, LIST, 0x0180, 0, title.as_ptr() as isize);
            }
        }
        let mut index = 0;
        for (n, p) in self.editor.store.library.presets.iter().enumerate() {
            let title = wide(&p.name);
            unsafe {
                SendDlgItemMessageW(window, LIST, 0x0180, 0, title.as_ptr() as isize);
            }
            if Some(p.id.as_str()) == selected {
                index = n + BUILTIN_COUNT;
            }
        }
        unsafe {
            SendDlgItemMessageW(window, LIST, 0x0186, index, 0);
        }
        self.selection_changed(window);
    }
    fn action(&mut self, window: H, command: usize) -> Result<(), String> {
        let selected = self.selected_id(window);
        let title = name(window);
        let next = match command {
            SAVE => {
                let current = self.current.clone();
                let id = self.editor.change(|library| library.add(&title, current))?;
                self.status = "Saved the current effect settings.".into();
                Some(id)
            }
            UPDATE => {
                let id = selected.ok_or("Select one of your saved presets")?;
                let current = self.current.clone();
                self.editor.change(|library| library.update(&id, current))?;
                self.status =
                    "Updated from the current effect. Undo restores the previous preset.".into();
                Some(id)
            }
            RENAME => {
                let id = selected.ok_or("The common default cannot be renamed")?;
                self.editor.change(|library| library.rename(&id, &title))?;
                self.status = "Preset renamed.".into();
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
                Some(id)
            }
            DELETE => {
                let id = selected.ok_or("The common default cannot be deleted")?;
                self.editor.change(|library| library.remove(&id))?;
                self.status = "Preset removed. Undo restores it.".into();
                None
            }
            UNDO => {
                self.editor.undo()?;
                self.status = "Last preset change undone.".into();
                None
            }
            COPY => {
                clipboard::copy_report(&self.selected(window)?.to_json()?)?;
                self.status =
                    "Selected preset copied. Paste it into another instance or save it as text."
                        .into();
                selected
            }
            IMPORT => {
                let p = Preset::from_json(clipboard::read_text()?.as_bytes())?;
                let id = self.editor.change(|library| library.add(&title, p))?;
                self.status = "Imported clipboard settings. Apply uses the selected preset.".into();
                Some(id)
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
            SendDlgItemMessageW(window, NAME, 0x00c5, MAX_NAME_UNITS, 0);
            let state = &*(l as *const State);
            state.refresh(window, state.initial_selected.as_deref());
            return 1;
        }
        if message == 0x0010 {
            EndDialog(window, 0);
            return 1;
        }
        if message != 0x0111 {
            return 0;
        }
        let id = w & 0xffff;
        let notification = (w >> 16) & 0xffff;
        // SetDlgItemText synchronously sends edit notifications. Ignore these before
        // borrowing State so a nested window message cannot alias an active action.
        if id != 1 && id != 2 && id != LIST as usize && !(SAVE..=IMPORT).contains(&id) {
            return 0;
        }
        let ptr = GetWindowLongPtrW(window, -21) as *mut State;
        if ptr.is_null() {
            return 0;
        }
        let state = &mut *ptr;
        if id == 2 {
            EndDialog(window, 0);
            return 1;
        }
        if id == LIST as usize && notification == 1 {
            state.selection_changed(window);
            return 1;
        }
        let apply = id == 1 || (id == LIST as usize && notification == 2);
        if apply {
            if id == 1 && GetFocus() == GetDlgItem(window, NAME) {
                if let Err(e) = state.action(window, SAVE) {
                    state.status = e;
                    text(window, STATUS, &state.status);
                }
                return 1;
            }
            match state.selected(window).and_then(|p| {
                p.validate()?;
                Ok(p)
            }) {
                Ok(p) => {
                    state.result = Some(p);
                    EndDialog(window, 1);
                }
                Err(e) => {
                    state.status = e;
                    text(window, STATUS, &state.status);
                }
            }
            return 1;
        }
        if (SAVE..=IMPORT).contains(&id) {
            if let Err(e) = state.action(window, id) {
                state.status = e;
                text(window, STATUS, &state.status);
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
            EndDialog(window, 0);
            1
        },
    }
}
pub fn manage(current: Preset) -> Result<Option<Preset>, String> {
    current.validate()?;
    let legacy = presets::default_path()?;
    let store = Store::open(preset_library::path()?, Some(&legacy))?;
    let initial_selected = store
        .library
        .presets
        .iter()
        .find(|p| crate::controls::same_values(&p.preset, &current))
        .map(|p| p.id.clone());
    let status = store.notice.clone().unwrap_or_else(|| {
        "Text Looks change text only. Built-ins are read-only. Apply closes this window.".into()
    });
    let mut state = State {
        editor: Editor::new(store),
        current,
        result: None,
        error: None,
        status,
        initial_selected,
    };
    let template = dialog_template::presets();
    let result = unsafe {
        DialogBoxIndirectParamW(
            std::ptr::null_mut(),
            template.as_ptr().cast(),
            GetActiveWindow(),
            Some(dialog_proc),
            &mut state as *mut _ as isize,
        )
    };
    if result == -1 {
        return Err(format!("Could not open presets (Win32 {})", unsafe {
            GetLastError()
        }));
    }
    if let Some(error) = state.error {
        return Err(error);
    }
    Ok(state.result)
}
