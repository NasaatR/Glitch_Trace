#[cfg(target_os = "windows")]
#[test]
fn gdi_rasterizes_cyrillic_multiline_and_empty_text() {
    use glitchtrace::win_text::rasterize;
    let one = rasterize("Привет & Nasaat", 1.).unwrap();
    assert!(one.width > 10 && one.height > 5);
    assert_eq!(one.alpha.len(), one.width * one.height);
    assert!(one.alpha.iter().any(|v| *v > 0));
    let multi = rasterize("Привет\nNasaat", 1.).unwrap();
    assert!(multi.height > one.height);
    assert!(rasterize("", 1.).unwrap().alpha.is_empty());
    assert!(rasterize("x", f32::NAN).is_err());
    assert!(rasterize(&"a".repeat(4097), 1.).is_err());
}
#[cfg(target_os = "windows")]
#[test]
fn styled_fonts_bold_and_multiline_alignment_rasterize_with_bounded_masks() {
    use glitchtrace::win_text::rasterize_styled;
    for font in 0..4 {
        for align in 0..3 {
            let raster = rasterize_styled("NASАAT\nПривет", 1., font, true, align).unwrap();
            assert!(raster.alpha.iter().any(|p| *p > 0));
            assert_eq!(raster.alpha.len(), raster.width * raster.height);
        }
    }
    assert!(rasterize_styled("X", 1., 4, false, 0).is_err());
}

#[cfg(target_os = "windows")]
#[test]
fn named_fonts_rasterize_data_labels_and_reject_invalid_families() {
    use glitchtrace::win_text::rasterize_face;
    for label in ["x:0 y:42", "v:250 px/s", "#1 70x50"] {
        let a = rasterize_face(label, 1., 0, false, 0, "Arial").unwrap();
        let b = rasterize_face(label, 1., 0, true, 0, "Consolas").unwrap();
        assert!(a.alpha.iter().any(|v| *v > 0));
        assert!(b.alpha.iter().any(|v| *v > 0));
        assert_ne!((a.width, a.height, a.alpha), (b.width, b.height, b.alpha));
    }
    assert!(rasterize_face("0", 1., 0, false, 0, "Bad\nFont").is_err());
}
