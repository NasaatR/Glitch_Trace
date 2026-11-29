//! System font picker; no host, file or project mutation.
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::LOGFONTW,
    UI::Controls::Dialogs::{
        CF_FORCEFONTEXIST, CF_INITTOLOGFONTSTRUCT, CF_NOSIZESEL, CF_NOVERTFONTS, CF_SCREENFONTS,
        CHOOSEFONTW, ChooseFontW, CommDlgExtendedError,
    },
};
pub fn choose(
    owner: HWND,
    t: &crate::typography::Typography,
) -> Result<Option<(String, bool)>, String> {
    let mut font = LOGFONTW {
        lfHeight: -20,
        lfWeight: if t.bold { 700 } else { 400 },
        lfCharSet: 1,
        ..unsafe { std::mem::zeroed() }
    };
    let family = if t.font_family.is_empty() {
        ["Segoe UI", "Consolas", "Bahnschrift", "Arial"][t.font]
    } else {
        &t.font_family
    };
    for (dest, value) in font.lfFaceName.iter_mut().zip(family.encode_utf16()) {
        *dest = value;
    }
    let mut dialog = CHOOSEFONTW {
        lStructSize: std::mem::size_of::<CHOOSEFONTW>() as u32,
        hwndOwner: owner,
        lpLogFont: &mut font,
        Flags: CF_INITTOLOGFONTSTRUCT
            | CF_SCREENFONTS
            | CF_FORCEFONTEXIST
            | CF_NOSIZESEL
            | CF_NOVERTFONTS,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe { ChooseFontW(&mut dialog) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(None)
        } else {
            Err(format!("Could not open font picker ({error})"))
        };
    }
    if font.lfItalic != 0 {
        return Err(
            "Choose a regular or bold face. Italic font styles are not supported yet.".into(),
        );
    }
    let end = font.lfFaceName.iter().position(|x| *x == 0).unwrap_or(32);
    let name = String::from_utf16(&font.lfFaceName[..end]).map_err(|_| "Invalid font family")?;
    if name.is_empty() || !crate::typography::valid_family(&name) {
        return Err("Invalid font family".into());
    }
    Ok(Some((name, font.lfWeight >= 600)))
}
