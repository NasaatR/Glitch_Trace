use glitchtrace::{
    analysis, coordinate_export as export,
    core::{Box2, Settings},
};
fn make() -> export::Export {
    let mut s = Settings {
        origin: [-10., 20.],
        scale: [0.5; 2],
        interval: 0.04,
        time: 1.,
        frame: 25.,
        label_mode: 1,
        custom_text: "=TEST,\"Привет\"\nsecond".into(),
        history: vec![vec![Box2 {
            x0: 10.,
            y0: 10.,
            x1: 20.,
            y1: 20.,
        }]],
        ..Settings::legacy_v4()
    };
    s.motion.vectors = true;
    s.export.recent = true;
    let a = analysis::from_regions(
        vec![Box2 {
            x0: 20.,
            y0: 10.,
            x1: 30.,
            y1: 20.,
        }],
        None,
        [100, 100],
        &s,
        &mut || true,
    )
    .unwrap();
    export::build(&a, &s).unwrap()
}
#[test]
fn exports_keep_layer_units_origins_recent_order_and_missing_vs_zero_velocity() {
    let data = make();
    let samples = &data.regions[0].samples;
    assert_eq!(samples.len(), 2);
    assert_eq!(
        [samples[0].x, samples[0].y, samples[0].cx, samples[0].cy],
        [20., 60., 30., 70.]
    );
    assert_eq!(samples[0].speed, Some(500.));
    assert_eq!(samples[0].vy, Some(0.));
    assert!(samples[1].speed.is_none());
    assert_eq!(samples[1].time, 0.96);
    let json = export::json(&data).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(value["regions"][0]["samples"][0]["vy"], 0.);
    assert!(value["regions"][0]["samples"][1]["speed"].is_null());
}
#[test]
fn csv_is_utf8_excel_safe_and_quotes_unicode_commas_newlines_and_formulas() {
    let csv = export::csv(&make());
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.contains("\"'=TEST,\"\"Привет\"\"\nsecond\""));
    assert!(csv.contains(",500,500,0,"));
}
#[test]
fn jsx_is_self_contained_minimal_ascii_and_does_not_embed_label_code() {
    let jsx = export::jsx(&make()).unwrap();
    assert!(jsx.is_ascii());
    assert!(!jsx.contains("/*GLITCHTRACE_DATA*/{}"));
    assert!(!jsx.contains("=TEST"));
    assert!(jsx.contains("toComp"));
    assert!(jsx.contains("setValuesAtTimes"));
    assert!(jsx.contains("created[i].remove()"));
}
#[test]
fn clock_calibration_honors_rate_stretch_reverse_and_rejects_guesses() {
    assert_eq!(export::derive_step(6000, 25., 1., 1.).unwrap(), 240);
    assert_eq!(export::derive_step(6000, 25., 1., 2.).unwrap(), 120);
    assert_eq!(export::derive_step(6000, 25., 1., -2.).unwrap(), -120);
    for args in [
        (0, 25., 1., 1.),
        (6000, 0., 1., 1.),
        (6000, 25., 1., 0.),
        (1, 1000., 1., 1.),
        (6000, f64::NAN, 1., 1.),
    ] {
        assert!(export::derive_step(args.0, args.1, args.2, args.3).is_err());
    }
}
#[test]
fn reverse_samples_increase_source_time_and_nonfinite_coordinates_are_rejected() {
    let mut s = Settings {
        interval: 0.04,
        time: 1.,
        time_step_sign: -1.,
        history: vec![vec![Box2 {
            x0: 10.,
            y0: 10.,
            x1: 20.,
            y1: 20.,
        }]],
        ..Settings::legacy_v4()
    };
    s.motion.vectors = true;
    s.export.recent = true;
    let a = analysis::from_regions(
        vec![Box2 {
            x0: 20.,
            y0: 10.,
            x1: 30.,
            y1: 20.,
        }],
        None,
        [100, 100],
        &s,
        &mut || true,
    )
    .unwrap();
    assert_eq!(
        export::build(&a, &s).unwrap().regions[0].samples[1].time,
        1.04
    );
    s.scale = [1e-40; 2];
    assert!(export::build(&a, &s).is_err());
}
#[test]
fn csv_preserves_six_decimal_ntsc_clocks_and_normalizes_negative_zero() {
    let mut s = Settings {
        time: 1001. / 30000.,
        interval: 1001. / 30000.,
        frame: 1.,
        origin: [-1e-9, 0.],
        ..Settings::legacy_v4()
    };
    s.export.recent = false;
    let a = analysis::from_regions(
        vec![Box2 {
            x0: 0.,
            y0: 0.,
            x1: 10.123456,
            y1: 20.,
        }],
        None,
        [100, 100],
        &s,
        &mut || true,
    )
    .unwrap();
    let csv = export::csv(&export::build(&a, &s).unwrap());
    let row = csv.lines().nth(1).unwrap();
    assert!(row.starts_with("1,0.033367,1,0,0,"), "{row}");
    assert!(!row.contains(",-0,"), "{row}");
    assert!(row.contains(",10.123456,"), "{row}");
}
