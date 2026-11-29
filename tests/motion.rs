use glitchtrace::{
    analysis,
    core::{self, Box2, Settings},
    templates, temporal,
};
fn b(x: f32) -> Box2 {
    Box2 {
        x0: x,
        y0: 40.,
        x1: x + 10.,
        y1: 50.,
    }
}
fn scene() -> (Vec<core::Pixel>, Settings) {
    let mut p = vec![[0.; 4]; 120 * 100];
    for y in 40..50 {
        for x in 50..60 {
            p[y * 120 + x] = [0., 1., 0., 1.];
        }
    }
    let mut s = Settings {
        boxes: false,
        connections: false,
        markers: false,
        text: false,
        alpha_layer: true,
        quality: 0,
        history: vec![vec![b(40.)], vec![b(30.)], vec![b(20.)]],
        interval: 0.04,
        time: 1.,
        frame: 25.,
        ..Settings::legacy_v4()
    };
    s.motion.frames = 4;
    (p, s)
}
#[test]
fn motion_measurement_uses_actual_interval_and_full_resolution_scale() {
    let t = temporal::Track {
        boxes: vec![b(50.), b(40.), b(30.)],
    };
    assert_eq!(t.velocity([1.; 2], 0.04, 2), Some([250., 0.]));
    assert_eq!(t.velocity([0.5; 2], 0.04, 2), Some([500., 0.]));
    assert!(t.velocity([1.; 2], 0., 2).is_none());
    assert_eq!(
        temporal::Track {
            boxes: vec![b(10.), b(10.)]
        }
        .velocity([1.; 2], 0.04, 4),
        Some([0.; 2])
    );
}
#[test]
fn trails_draw_fading_solid_dashed_or_dots_without_ghost_regions() {
    let (p, mut s) = scene();
    s.motion.trails = true;
    let a = core::render(&p, 120, 100, &s, || true).unwrap();
    assert!(a.pixels[45 * 120 + 50][3] > a.pixels[45 * 120 + 30][3]);
    assert!(a.pixels[45 * 120 + 30][3] > 0.);
    let mut images = vec![a.pixels];
    for style in 1..=2 {
        s.motion.style = style;
        let out = core::render(&p, 120, 100, &s, || true).unwrap();
        assert!(!images.contains(&out.pixels));
        images.push(out.pixels);
    }
    assert!(
        core::render(&vec![[0.; 4]; p.len()], 120, 100, &s, || true)
            .unwrap()
            .pixels
            .iter()
            .all(|p| p[3] == 0.)
    );
    s.stabilization.distance = 5.;
    assert!(
        core::render(&p, 120, 100, &s, || true)
            .unwrap()
            .pixels
            .iter()
            .all(|p| p[3] == 0.)
    );
}
#[test]
fn vectors_and_speed_labels_share_traces_and_keep_missing_motion_explicit() {
    let (p, mut s) = scene();
    s.motion.vectors = true;
    s.text = true;
    s.label_mode = 8;
    let a = analysis::analyze(&p, 120, 100, &s, &mut || true).unwrap();
    assert_eq!(a.texts, ["v:250 px/s"]);
    assert_eq!(a.tracks[0].boxes.len(), 4);
    s.motion.speed_units = 1;
    assert_eq!(
        analysis::analyze(&p, 120, 100, &s, &mut || true)
            .unwrap()
            .texts,
        ["v:10 px/f"]
    );
    s.label_mode = 9;
    assert_eq!(
        analysis::analyze(&p, 120, 100, &s, &mut || true)
            .unwrap()
            .texts,
        ["vx:10 vy:0"]
    );
    s.history.clear();
    assert_eq!(
        analysis::analyze(&p, 120, 100, &s, &mut || true)
            .unwrap()
            .texts,
        ["vx:-- vy:--"]
    );
}
#[test]
fn disabled_consumers_skip_history_and_templates_request_only_their_dependencies() {
    let (p, mut s) = scene();
    assert_eq!(analysis::history_count(&s), 0);
    let a = analysis::analyze(&p, 120, 100, &s, &mut || true).unwrap();
    assert!(a.tracks.is_empty() && a.mask.is_none());
    s.text = true;
    s.label_mode = 10;
    s.template = Some(analysis::compile_template("R{index}").unwrap());
    assert_eq!(analysis::history_count(&s), 0);
    assert!(!analysis::varies_with_time(&s));
    s.template = Some(analysis::compile_template("v:{speed:1} t:{time}").unwrap());
    assert_eq!(analysis::history_count(&s), 4);
    assert!(analysis::varies_with_time(&s));
    let analyzed = analysis::analyze(&p, 120, 100, &s, &mut || true).unwrap();
    assert_eq!(analyzed.texts, ["v:250.0 t:1.00"]);
    assert_eq!(
        analyzed.texts[0],
        s.template
            .as_ref()
            .unwrap()
            .format(&analysis::context(
                0,
                b(50.),
                analyzed.tracks.first(),
                &s,
                120,
                100
            ))
            .unwrap()
    );
    s.label_mode = 11;
    s.template = None;
    assert!(analysis::varies_with_time(&s));
    assert_eq!(
        analysis::analyze(&p, 120, 100, &s, &mut || true)
            .unwrap()
            .texts,
        ["f:25 t:1.00s"]
    );
    let _ = templates::DEFAULT;
}
#[test]
fn prepared_analysis_renders_exactly_once_and_retains_mask_only_for_preview() {
    let (p, mut s) = scene();
    s.text = true;
    let a = analysis::analyze(&p, 120, 100, &s, &mut || true).unwrap();
    assert!(a.mask.is_none());
    assert_eq!(
        core::render_prepared(&p, 120, 100, &s, &a, || true)
            .unwrap()
            .pixels,
        core::render(&p, 120, 100, &s, || true).unwrap().pixels
    );
    s.show_mask = true;
    s.alpha_layer = false;
    let a = analysis::analyze(&p, 120, 100, &s, &mut || true).unwrap();
    assert!(a.mask.is_some());
    assert!(core::render_prepared(&p, 100, 120, &s, &a, || true).is_err());
}
#[test]
fn hidden_motion_skips_extra_frames_but_coordinate_exports_can_request_them() {
    let (_, mut s) = scene();
    s.motion.vectors = true;
    s.motion.opacity = 0.;
    assert_eq!(analysis::history_count(&s), 0);
    s.required_history = 16;
    assert_eq!(analysis::history_count(&s), 16);
}
#[test]
fn malformed_dynamic_glyphs_are_rejected_before_compositing() {
    let (p, mut s) = scene();
    s.dynamic_labels = vec![std::sync::Arc::new(core::LabelRaster {
        width: 3,
        height: 3,
        alpha: vec![255],
    })];
    assert!(core::render(&p, 120, 100, &s, || true).is_err());
}
