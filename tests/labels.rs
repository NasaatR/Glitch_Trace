use glitchtrace::core::*;
fn settings() -> Settings {
    Settings {
        quality: 0,
        boxes: false,
        markers: false,
        connections: false,
        text: true,
        alpha_layer: true,
        text_offset: 2.,
        custom_label: Some(std::sync::Arc::new(LabelRaster {
            width: 3,
            height: 2,
            alpha: vec![255; 6],
        })),
        ..Settings::legacy_v4()
    }
}
fn input() -> Vec<Pixel> {
    let mut p = vec![[0.; 4]; 32 * 24];
    for y in 12..16 {
        for x in 10..14 {
            p[y * 32 + x] = [0., 1., 0., 1.];
        }
    }
    p
}
#[test]
fn custom_raster_uses_its_own_size_and_alpha() {
    let o = render(&input(), 32, 24, &settings(), || true).unwrap();
    assert_eq!(o.pixels.iter().filter(|p| p[3] > 0.).count(), 6);
    assert_eq!(o.pixels[8 * 32 + 10], [1.; 4]);
    assert_eq!(o.pixels[10 * 32 + 10], [0.; 4]);
}
#[test]
fn background_fits_label_and_uses_independent_color_opacity_padding() {
    let s = Settings {
        text_background: true,
        text_background_color: [1., 0., 0., 1.],
        text_background_opacity: 0.5,
        text_padding: [2., 1.],
        text_radius: 0.,
        ..settings()
    };
    let o = render(&input(), 32, 24, &s, || true).unwrap();
    assert_eq!(o.pixels[7 * 32 + 8], [0.5, 0., 0., 0.5]);
    assert_eq!(o.pixels[6 * 32 + 8], [0.; 4]);
    assert_eq!(o.pixels[8 * 32 + 10], [1.; 4]);
    let disabled = Settings {
        text_background_opacity: 0.,
        ..s
    };
    assert_eq!(
        render(&input(), 32, 24, &disabled, || true).unwrap().pixels,
        render(&input(), 32, 24, &settings(), || true)
            .unwrap()
            .pixels
    );
}
#[test]
fn empty_custom_text_has_no_background_or_glyphs() {
    let s = Settings {
        text_background: true,
        custom_label: Some(std::sync::Arc::new(LabelRaster {
            width: 0,
            height: 0,
            alpha: vec![],
        })),
        ..settings()
    };
    assert!(
        render(&input(), 32, 24, &s, || true)
            .unwrap()
            .pixels
            .iter()
            .all(|p| *p == [0.; 4])
    );
}
#[test]
fn malformed_raster_is_rejected_before_drawing() {
    let s = Settings {
        custom_label: Some(std::sync::Arc::new(LabelRaster {
            width: usize::MAX,
            height: 2,
            alpha: vec![],
        })),
        ..settings()
    };
    assert_eq!(
        render(&input(), 32, 24, &s, || true).unwrap_err(),
        RenderError::InvalidSettings
    );
}
