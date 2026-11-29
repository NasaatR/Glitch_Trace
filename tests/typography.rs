use glitchtrace::{
    controls::{self, Value},
    core::{self, Box2, Settings},
    params::Params,
    presets::{LabelContent, Preset},
    typography::{self, Typography},
};
fn b() -> Box2 {
    Box2 {
        x0: 50.,
        y0: 40.,
        x1: 100.,
        y1: 80.,
    }
}
#[test]
fn placement_alignment_offsets_and_asymmetric_preview_scale_have_defined_anchors() {
    for (position, y) in [
        (0, 30.),
        (1, 40.),
        (2, 55.),
        (3, 70.),
        (4, 80.),
        (5, 55.),
        (6, 55.),
    ] {
        let t = Typography {
            position,
            ..Typography::default()
        };
        let p = typography::place(b(), [20., 10.], [1.; 2], 0., &t);
        assert_eq!(p.y0, y);
        if position == 5 {
            assert_eq!(p.x0, 30.);
        } else if position == 6 {
            assert_eq!(p.x0, 100.);
        }
    }
    for (align, x) in [(0, 50.), (1, 65.), (2, 80.)] {
        let t = Typography {
            align,
            offset_x: 4.,
            ..Typography::default()
        };
        let p = typography::place(b(), [20., 10.], [0.5, 0.25], 8., &t);
        assert_eq!([p.x0, p.y0], [x + 2., 28.]);
    }
    let kept = typography::inset_frame(
        Box2 {
            x0: -10.,
            y0: -10.,
            x1: 30.,
            y1: 10.,
        },
        [80, 50],
        [4., 3.],
    );
    assert_eq!([kept.x0, kept.y0], [4., 3.]);
}
#[test]
fn procedural_readouts_use_layer_units_quantization_precision_and_separate_indices() {
    let read = |t: &Typography| typography::readout(b(), 2, [0.5; 2], [10., 20.], [200, 100], t);
    assert_eq!(read(&Typography::default()), "x:120 y:120");
    assert_eq!(
        read(&Typography {
            readout: 2,
            ..Typography::default()
        }),
        "w:100 h:80"
    );
    assert_eq!(
        read(&Typography {
            readout: 3,
            ..Typography::default()
        }),
        "#003"
    );
    assert_eq!(
        read(&Typography {
            readout: 5,
            ..Typography::default()
        }),
        "#003 100x80"
    );
    assert_eq!(
        read(&Typography {
            coordinate_step: 50.,
            decimals: 1,
            ..Typography::default()
        }),
        "x:100.0 y:100.0"
    );
    assert_eq!(
        read(&Typography {
            readout: 4,
            ..Typography::default()
        }),
        "a:10.0%"
    );
}
fn scene() -> (Vec<core::Pixel>, Settings) {
    let mut pixels = vec![[0.; 4]; 160 * 100];
    for (x0, y0) in [(15, 30), (85, 65)] {
        for y in y0..y0 + 8 {
            for x in x0..x0 + 10 {
                pixels[y * 160 + x] = [0., 1., 0., 1.];
            }
        }
    }
    let s = Settings {
        text: true,
        alpha_layer: true,
        boxes: false,
        markers: false,
        connections: false,
        quality: 0,
        ..Settings::legacy_v4()
    };
    (pixels, s)
}
#[test]
fn all_glyph_styles_and_decorations_produce_deterministic_distinct_rendered_output() {
    let (pixels, mut s) = scene();
    let mut images = Vec::new();
    s.text_scale = 2.;
    for style in 0..4 {
        s.typography.style = style;
        let a = core::render(&pixels, 160, 100, &s, || true).unwrap();
        assert!(a.pixels.iter().any(|p| p[3] > 0.));
        assert_eq!(
            a.pixels,
            core::render(&pixels, 160, 100, &s, || true).unwrap().pixels
        );
        assert!(!images.contains(&a.pixels));
        images.push(a.pixels);
    }
    s.typography.style = 0;
    let base = core::render(&pixels, 160, 100, &s, || true).unwrap().pixels;
    for decoration in 1..5 {
        s.typography.decoration = decoration;
        let a = core::render(&pixels, 160, 100, &s, || true).unwrap();
        assert_ne!(a.pixels, base);
    }
}
#[test]
fn opacity_and_label_limit_affect_only_labels_and_keep_detected_regions() {
    let (pixels, mut s) = scene();
    s.typography.max_labels = 1;
    s.typography.opacity = 0.5;
    s.text_background = true;
    let out = core::render(&pixels, 160, 100, &s, || true).unwrap();
    assert_eq!(out.boxes.len(), 2);
    assert!(out.pixels.iter().all(|p| p[3] <= 0.75));
    s.typography.opacity = 0.;
    assert!(
        core::render(&pixels, 160, 100, &s, || true)
            .unwrap()
            .pixels
            .iter()
            .all(|p| p[3] == 0.)
    );
}
#[test]
fn area_filter_rejects_specks_before_the_region_cap_and_honors_preview_area() {
    let mut mask = vec![0; 20 * 20];
    mask[0] = 1;
    for y in 10..13 {
        for x in 10..13 {
            mask[y * 20 + x] = 1;
        }
    }
    assert_eq!(
        core::detect_min_area(&mask, 20, 20, 0, 4., &mut || true)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        core::detect(&mask, 20, 20, 0, &mut || true).unwrap().len(),
        2
    );
    let (pixels, mut s) = scene();
    s.min_region_area = 100.;
    assert!(
        core::render(&pixels, 160, 100, &s, || true)
            .unwrap()
            .boxes
            .is_empty()
    );
    s.scale = [0.5; 2];
    assert_eq!(
        core::render(&pixels, 160, 100, &s, || true)
            .unwrap()
            .boxes
            .len(),
        2
    );
}
#[test]
fn presets_roundtrip_new_controls_while_old_schema_and_common_default_remain_compatible() {
    let mut p = Preset::default();
    p.settings.typography = Typography {
        style: 2,
        position: 4,
        readout: 5,
        font: 1,
        bold: true,
        keep_in_frame: true,
        ..Typography::default()
    };
    p.settings.stabilization.enabled = true;
    p.settings.min_region_area = 25.;
    p.settings.history = vec![vec![b()]];
    let json = p.to_json().unwrap();
    assert!(!json.contains("history"));
    let decoded = Preset::from_json(json.as_bytes()).unwrap();
    assert_eq!(decoded.settings.typography, p.settings.typography);
    assert_eq!(decoded.settings.stabilization, p.settings.stabilization);
    assert_eq!(controls::values(&decoded), controls::values(&p));
    assert_eq!(
        controls::values(&p)
            .into_iter()
            .find(|(id, _)| *id == Params::LabelStyle)
            .unwrap()
            .1,
        Value::Popup(3)
    );
    let old = Preset::from_json(include_bytes!("../assets/factory-default.json")).unwrap();
    assert!(old.settings.typography.is_default());
    p.settings.typography.max_labels = 0;
    assert!(p.to_json().is_err());
}
#[test]
fn contextual_controls_keep_values_while_disabling_irrelevant_parameters() {
    let mut p = Preset::default();
    let before = p.to_json().unwrap();
    assert!(controls::enabled(&p, Params::LabelFont));
    assert!(controls::enabled(&p, Params::LabelReadout));
    assert!(!controls::enabled(&p, Params::StabilizeFrames));
    assert_eq!(before, p.to_json().unwrap());
    p.label_content = LabelContent::CustomText;
    assert!(controls::enabled(&p, Params::LabelFont));
    assert!(!controls::enabled(&p, Params::LabelTracking));
    p.settings.text = false;
    assert!(!controls::enabled(&p, Params::LabelOpacity));
}
#[test]
fn keep_in_frame_reveals_top_edge_labels_and_overlap_layout_is_repeatable() {
    let (pixels, mut s) = scene();
    s.text_offset = 80.;
    let clipped = core::render(&pixels, 160, 100, &s, || true).unwrap();
    assert!(clipped.pixels.iter().all(|p| p[3] == 0.));
    s.typography.keep_in_frame = true;
    s.typography.avoid_overlap = true;
    let a = core::render(&pixels, 160, 100, &s, || true).unwrap();
    assert!(a.pixels.iter().any(|p| p[3] > 0.));
    assert_eq!(
        a.pixels,
        core::render(&pixels, 160, 100, &s, || true).unwrap().pixels
    );
}
#[test]
fn temporal_scope_can_stabilize_all_graphics_without_replacing_raw_label_only_regions() {
    let (pixels, mut s) = scene();
    s.stabilization.enabled = true;
    s.stabilization.strength = 1.;
    s.stabilization.frames = 1;
    s.history = vec![vec![
        Box2 {
            x0: 11.,
            y0: 30.,
            x1: 21.,
            y1: 38.,
        },
        Box2 {
            x0: 81.,
            y0: 65.,
            x1: 91.,
            y1: 73.,
        },
    ]];
    let labels = core::render(&pixels, 160, 100, &s, || true).unwrap();
    assert_eq!(labels.boxes[0].x0, 15.);
    s.stabilization.scope = 2;
    let all = core::render(&pixels, 160, 100, &s, || true).unwrap();
    assert_eq!(all.boxes[0].x0, 13.);
}
#[test]
fn quick_looks_preserve_detection_graphics_custom_text_and_unchanged_parameter_streams() {
    let mut current = Preset::default();
    current.settings.threshold = 17.;
    current.settings.border_width = 7.;
    current.custom_text = "Мой текст".into();
    current.label_content = LabelContent::CustomText;
    assert!(controls::changed_values(&current, &current).is_empty());
    for index in 0..4 {
        let look = glitchtrace::text_looks::apply(&current, index).unwrap();
        look.validate().unwrap();
        assert_eq!(look.settings.threshold, 17.);
        assert_eq!(look.settings.border_width, 7.);
        assert_eq!(look.custom_text, current.custom_text);
        assert_eq!(look.label_content, current.label_content);
        let changed = controls::changed_values(&current, &look);
        assert!(!changed.iter().any(|(id, _)| matches!(
            id,
            Params::Threshold
                | Params::BorderWidth
                | Params::Lines
                | Params::Markers
                | Params::KeyColor
        )));
        assert!(!changed.is_empty());
    }
    assert!(glitchtrace::text_looks::apply(&current, 4).is_none());
}
#[test]
fn procedural_readout_normalizes_negative_zero_and_raster_data_bars_hash_label_text() {
    let tiny_neg = Box2 {
        x0: -0.0004,
        y0: -0.0004,
        x1: 10.,
        y1: 10.,
    };
    let text = typography::readout(
        tiny_neg,
        0,
        [1.; 2],
        [0.; 2],
        [100, 100],
        &Typography {
            decimals: 2,
            ..Typography::default()
        },
    );
    assert_eq!(text, "x:0.00 y:0.00");

    let (pixels, mut s) = scene();
    let raster = std::sync::Arc::new(core::LabelRaster {
        width: 16,
        height: 8,
        alpha: vec![255; 16 * 8],
    });
    s.typography.decoration = 4;
    s.label_mode = 1;
    s.custom_label = Some(raster);
    s.custom_text = "ALPHA".into();
    let a = core::render(&pixels, 160, 100, &s, || true).unwrap().pixels;
    s.custom_text = "OMEGA".into();
    let b = core::render(&pixels, 160, 100, &s, || true).unwrap().pixels;
    assert_ne!(a, b);
}
