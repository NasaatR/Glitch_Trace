#[test]
fn native_preset_dialog_has_all_controls_aligned_inside_the_window() {
    let bytes: Vec<u8> = glitchtrace::dialog_template::presets()
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let word = |p: usize| u16::from_le_bytes(bytes[p..p + 2].try_into().unwrap());
    let dword = |p: usize| u32::from_le_bytes(bytes[p..p + 4].try_into().unwrap());
    fn string_end(bytes: &[u8], mut p: usize) -> usize {
        loop {
            let n = u16::from_le_bytes(bytes[p..p + 2].try_into().unwrap());
            p += 2;
            if n == 0 {
                return p;
            }
        }
    }
    assert_eq!(word(8), 21);
    let width = word(14);
    let height = word(16);
    assert!(dword(0) & 0x40 != 0);
    let mut p = 22;
    p = string_end(&bytes, p);
    p += 2;
    p = string_end(&bytes, p);
    let mut ids = Vec::new();
    for _ in 0..word(8) {
        p = p.div_ceil(4) * 4;
        assert_eq!(p % 4, 0);
        let x = word(p + 8);
        let y = word(p + 10);
        let w = word(p + 12);
        let h = word(p + 14);
        let id = word(p + 16);
        assert!(
            w > 0 && h > 0 && x + w <= width && y + h <= height,
            "control {id}"
        );
        ids.push(id);
        assert_eq!(word(p + 18), 0xffff);
        assert!((0x80..=0x83).contains(&word(p + 20)));
        p = string_end(&bytes, p + 22);
        let extra = word(p);
        p += 2 + usize::from(extra);
    }
    assert!(bytes.len() - p < 4);
    for id in [
        1, 2, 100, 101, 102, 103, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122,
    ] {
        assert_eq!(ids.iter().filter(|v| **v == id).count(), 1, "id {id}");
    }
}
