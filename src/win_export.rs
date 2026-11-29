//! Explicit UI-thread coordinate save dialog. Never called by rendering.
use crate::coordinate_export;
use std::{
    ffi::{OsString, c_void},
    os::windows::ffi::OsStringExt,
    path::PathBuf,
};
type H = *mut c_void;
#[repr(C)]
struct OpenFileName {
    size: u32,
    owner: H,
    instance: H,
    filter: *const u16,
    custom_filter: *mut u16,
    max_custom: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    extension: u16,
    default_ext: *const u16,
    data: isize,
    hook: H,
    template: *const u16,
    reserved: H,
    reserved_word: u32,
    flags_ex: u32,
}
const _: [(); 152] = [(); std::mem::size_of::<OpenFileName>()];
#[link(name = "comdlg32")]
unsafe extern "system" {
    fn GetSaveFileNameW(p: *mut OpenFileName) -> i32;
    fn CommDlgExtendedError() -> u32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetActiveWindow() -> H;
    fn MessageBoxW(owner: H, text: *const u16, title: *const u16, flags: u32) -> i32;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub use crate::coordinate_file::Format;
pub fn choose() -> Result<Option<(PathBuf, Format)>, String> {
    choose_for(false, std::ptr::null_mut())
}
pub(crate) fn choose_with_owner(owner: H) -> Result<Option<(PathBuf, Format)>, String> {
    choose_for(false, owner)
}
pub fn choose_animation() -> Result<Option<(PathBuf, Format)>, String> {
    choose_for(true, std::ptr::null_mut())
}
pub(crate) fn choose_animation_with_owner(owner: H) -> Result<Option<(PathBuf, Format)>, String> {
    choose_for(true, owner)
}
fn choose_for(animation: bool, owner: H) -> Result<Option<(PathBuf, Format)>, String> {
    let filter = wide(
        "CSV coordinates (*.csv)\0*.csv\0JSON data (*.json)\0*.json\0After Effects Nulls (*.jsx)\0*.jsx\0",
    );
    let title = wide(if animation {
        "Save GlitchTrace Tracked Animation — CSV / JSON / AE Nulls"
    } else {
        "Export GlitchTrace Coordinates — CSV / JSON / AE Nulls"
    });
    let mut filename = vec![0u16; 32768];
    let name = wide(if animation {
        "GlitchTrace_Animation"
    } else {
        "GlitchTrace_Coordinates"
    });
    filename[..name.len()].copy_from_slice(&name);
    let mut request: OpenFileName = unsafe { std::mem::zeroed() };
    request.size = 152;
    request.owner = if owner.is_null() {
        unsafe { GetActiveWindow() }
    } else {
        owner
    };
    request.filter = filter.as_ptr();
    request.filter_index = 1;
    request.file = filename.as_mut_ptr();
    request.max_file = filename.len() as u32;
    request.title = title.as_ptr();
    request.flags = 0x80000 | 0x800 | 0x8 | 0x2;
    if unsafe { GetSaveFileNameW(&mut request) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(None)
        } else {
            Err(format!("Could not open export dialog ({error})"))
        };
    }
    let end = filename
        .iter()
        .position(|n| *n == 0)
        .ok_or("Export filename is too long")?;
    let mut path = PathBuf::from(OsString::from_wide(&filename[..end]));
    let added_extension = path.extension().is_none();
    if added_extension {
        path.set_extension(match request.filter_index {
            2 => "json",
            3 => "jsx",
            _ => "csv",
        });
    }
    if added_extension
        && path.exists()
        && unsafe {
            MessageBoxW(
                request.owner,
                wide(&format!("Replace existing file?\n{}", path.display())).as_ptr(),
                title.as_ptr(),
                0x34,
            )
        } != 6
    {
        return Ok(None);
    }
    let format = match path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("csv") => Format::Csv,
        Some("json") => Format::Json,
        Some("jsx") => Format::Jsx,
        _ => return Err("Use .csv, .json or .jsx for the export file".into()),
    };
    Ok(Some((path, format)))
}
pub fn save(
    path: &std::path::Path,
    format: Format,
    data: &coordinate_export::Export,
) -> Result<(), String> {
    crate::coordinate_file::save(path, format, data, &mut || true).map(|_| ())
}
