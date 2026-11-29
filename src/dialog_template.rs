//! Host-free preset window template and control identifiers.
pub const LIST: i32 = 100;
pub const NAME: i32 = 101;
pub const STATUS: i32 = 102;
pub const SAVE: usize = 110;
pub const UPDATE: usize = 111;
pub const RENAME: usize = 112;
pub const DUPLICATE: usize = 113;
pub const DELETE: usize = 114;
pub const UNDO: usize = 115;
pub const COPY: usize = 116;
pub const IMPORT: usize = 117;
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
    word(&mut b, 15);
    for v in [0, 0, 350, 222] {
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
        [8, 7, 334, 12],
        0xffff,
        0x0082,
        "Choose a saved preset or save the current effect.",
    );
    item(
        &mut b,
        0x50a1_0101,
        [8, 24, 160, 166],
        LIST as u16,
        0x0083,
        "",
    );
    item(
        &mut b,
        0x5000_0000,
        [178, 22, 164, 12],
        0xffff,
        0x0082,
        "Preset name (Enter saves)",
    );
    item(
        &mut b,
        0x5081_0080,
        [178, 36, 164, 15],
        NAME as u16,
        0x0081,
        "",
    );
    for (id, title, x, y, width) in [
        (SAVE, "Save Current", 178, 60, 78),
        (UPDATE, "Update", 264, 60, 78),
        (RENAME, "Rename", 178, 84, 78),
        (DUPLICATE, "Duplicate", 264, 84, 78),
        (DELETE, "Delete", 178, 108, 78),
        (UNDO, "Undo", 264, 108, 78),
        (COPY, "Copy Selected", 178, 132, 78),
        (IMPORT, "Paste as New", 264, 132, 78),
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
        [178, 158, 164, 34],
        STATUS as u16,
        0x0082,
        "",
    );
    item(&mut b, 0x5001_0001, [178, 198, 78, 18], 1, 0x0080, "Apply");
    item(&mut b, 0x5001_0000, [264, 198, 78, 18], 2, 0x0080, "Close");
    let mut aligned = vec![0u32; b.len().div_ceil(4)];
    unsafe {
        std::ptr::copy_nonoverlapping(b.as_ptr(), aligned.as_mut_ptr().cast::<u8>(), b.len());
    }
    aligned
}
