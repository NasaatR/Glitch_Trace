//! Host-free preset window template and control identifiers.
pub const LIST: i32 = 100;
pub const NAME: i32 = 101;
pub const STATUS: i32 = 102;
pub const SEARCH: i32 = 103;
pub const SAVE: usize = 110;
pub const UPDATE: usize = 111;
pub const RENAME: usize = 112;
pub const DUPLICATE: usize = 113;
pub const DELETE: usize = 114;
pub const UNDO: usize = 115;
pub const COPY: usize = 116;
pub const IMPORT: usize = 117;
pub const SET_DEFAULT: usize = 118;
pub const SNAPSHOT: usize = 119;
pub const EXPORT_PACK: usize = 120;
pub const IMPORT_PACK: usize = 121;
pub const APPLY_LOOK: usize = 122;

pub fn presets() -> Vec<u32> {
    fn word(b: &mut Vec<u8>, v: u16) {
        b.extend(v.to_le_bytes());
    }
    fn dword(b: &mut Vec<u8>, v: u32) {
        b.extend(v.to_le_bytes());
    }
    fn string(b: &mut Vec<u8>, v: &str) {
        for n in v.encode_utf16().chain(Some(0)) {
            word(b, n);
        }
    }
    fn item(b: &mut Vec<u8>, style: u32, rect: [u16; 4], id: u16, class: u16, title: &str) {
        while !b.len().is_multiple_of(4) {
            b.push(0);
        }
        dword(b, style);
        dword(b, 0);
        for v in rect {
            word(b, v);
        }
        word(b, id);
        word(b, 0xffff);
        word(b, class);
        string(b, title);
        word(b, 0);
    }
    let mut b = Vec::new();
    dword(&mut b, 0x80c8_08c0);
    dword(&mut b, 0);
    word(&mut b, 21);
    for v in [0, 0, 376, 252] {
        word(&mut b, v);
    }
    word(&mut b, 0);
    word(&mut b, 0);
    string(&mut b, "GlitchTrace — Presets");
    word(&mut b, 9);
    string(&mut b, "Segoe UI");
    item(
        &mut b,
        0x5000_0000,
        [8, 7, 360, 11],
        0xffff,
        0x0082,
        "Filter presets, save current effect, export/import packs, or set My Default.",
    );
    item(
        &mut b,
        0x5081_0080,
        [8, 22, 166, 14],
        SEARCH as u16,
        0x0081,
        "",
    );
    // LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT | WS_BORDER | WS_VSCROLL | WS_TABSTOP
    item(
        &mut b,
        0x50a1_0151,
        [8, 40, 166, 180],
        LIST as u16,
        0x0083,
        "",
    );
    item(
        &mut b,
        0x5000_0000,
        [184, 20, 184, 11],
        0xffff,
        0x0082,
        "Preset name (Enter saves)",
    );
    item(
        &mut b,
        0x5081_0080,
        [184, 34, 184, 15],
        NAME as u16,
        0x0081,
        "",
    );
    for (id, title, x, y, width) in [
        (SAVE, "Save Current", 184, 56, 88),
        (UPDATE, "Update", 280, 56, 88),
        (RENAME, "Rename", 184, 78, 88),
        (DUPLICATE, "Duplicate", 280, 78, 88),
        (DELETE, "Delete", 184, 100, 88),
        (UNDO, "Undo", 280, 100, 88),
        (COPY, "Copy Selected", 184, 122, 88),
        (IMPORT, "Paste as New", 280, 122, 88),
        (SET_DEFAULT, "Set Default", 184, 144, 88),
        (SNAPSHOT, "JSON…", 280, 144, 88),
        (EXPORT_PACK, "Export Pack…", 184, 166, 88),
        (IMPORT_PACK, "Import Pack…", 280, 166, 88),
    ] {
        item(
            &mut b,
            0x5001_0000,
            [x, y, width, 18],
            id as u16,
            0x0080,
            title,
        );
    }
    item(
        &mut b,
        0x5000_0000,
        [184, 190, 184, 30],
        STATUS as u16,
        0x0082,
        "",
    );
    item(&mut b, 0x5001_0001, [184, 226, 58, 18], 1, 0x0080, "Apply");
    item(
        &mut b,
        0x5001_0000,
        [246, 226, 66, 18],
        APPLY_LOOK as u16,
        0x0080,
        "Apply Look",
    );
    item(&mut b, 0x5001_0000, [316, 226, 52, 18], 2, 0x0080, "Close");
    let mut aligned = vec![0u32; b.len().div_ceil(4)];
    unsafe {
        std::ptr::copy_nonoverlapping(b.as_ptr(), aligned.as_mut_ptr().cast::<u8>(), b.len());
    }
    aligned
}
