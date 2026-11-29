use glitchtrace::{
    core::{Box2, Settings},
    motion::ExportOptions,
    tracking::{self, Range, Tracker},
};
fn b(x: f32) -> Box2 {
    Box2 {
        x0: x,
        y0: 0.,
        x1: x + 2.,
        y1: 2.,
    }
}
fn add(t: &mut Tracker, f: i64, r: &[Box2]) {
    t.push(f, f as f64 / 25., r, &mut || true).unwrap();
}
#[test]
fn birth_death_reappearance_have_separate_trimmed_lifetimes() {
    let mut t = Tracker::new(ExportOptions::default()).unwrap();
    add(&mut t, 0, &[]);
    add(&mut t, 1, &[b(10.)]);
    add(&mut t, 2, &[b(11.)]);
    add(&mut t, 3, &[]);
    add(&mut t, 4, &[b(12.)]);
    let tracks = t.finish();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0].samples.len(), 2);
    assert_eq!(tracks[1].id, 2);
    let d = tracking::export(
        tracks,
        &Range::new(0., 0.24, 1, 25).unwrap(),
        &Settings::default(),
    )
    .unwrap();
    assert_eq!(d.regions[0].in_time, Some(0.04));
    assert_eq!(d.regions[0].out_time, Some(0.12));
    assert_eq!(d.regions[1].out_time, Some(0.20));
    assert!(d.comp_time_complete);
}
#[test]
fn gap_tolerance_preserves_id_without_inventing_detections() {
    let mut t = Tracker::new(ExportOptions {
        max_gap: 1,
        ..Default::default()
    })
    .unwrap();
    add(&mut t, 0, &[b(0.)]);
    add(&mut t, 1, &[]);
    add(&mut t, 2, &[b(2.)]);
    add(&mut t, 3, &[]);
    add(&mut t, 4, &[]);
    add(&mut t, 5, &[b(5.)]);
    let d = t.finish();
    assert_eq!(d.len(), 2);
    assert_eq!(
        d[0].samples.iter().map(|s| s.frame).collect::<Vec<_>>(),
        [0, 2]
    );
}
#[test]
fn prediction_keeps_separate_crossing_objects() {
    let mut t = Tracker::new(ExportOptions::default()).unwrap();
    for (f, x) in [0., 2., 4., 6., 8.].into_iter().enumerate() {
        let mut r = [b(x), b(10. - x)];
        r.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        add(&mut t, f as i64, &r);
    }
    let d = t.finish();
    assert_eq!(d.len(), 2);
    assert_eq!(
        d[0].samples.iter().map(|s| s.bounds.x0).collect::<Vec<_>>(),
        [0., 2., 4., 6., 8.]
    );
    assert_eq!(d[1].samples.last().unwrap().bounds.x0, 2.);
}
#[test]
fn nearby_objects_use_alternative_matches_before_splitting_a_lifetime() {
    let mut t = Tracker::new(ExportOptions {
        distance: 5.,
        ..Default::default()
    })
    .unwrap();
    add(&mut t, 0, &[b(0.), b(4.)]);
    // The closest edge is 0 -> 1, but only the first track can reach -4.
    // Taking the closest edge greedily unnecessarily creates a third Null.
    add(&mut t, 1, &[b(1.), b(-4.)]);
    let tracks = t.finish();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0].samples[1].bounds.x0, -4.);
    assert_eq!(tracks[1].samples[1].bounds.x0, 1.);
}
#[test]
fn distance_and_area_gates_reject_unrelated_matches() {
    let mut t = Tracker::new(ExportOptions {
        distance: 5.,
        ..Default::default()
    })
    .unwrap();
    add(&mut t, 0, &[b(0.)]);
    add(&mut t, 1, &[b(40.)]);
    let mut large = b(40.);
    large.x1 += 30.;
    add(&mut t, 2, &[large]);
    assert_eq!(t.finish().len(), 3);
}
#[test]
fn rational_frame_clock_and_exclusive_end() {
    let r = Range::new(0.045, 0.199, 1, 25).unwrap();
    assert_eq!((r.first, r.count), (2, 3));
    assert_eq!(r.stamp(2), (4, 4, 0.16));
    let n = Range::new(0., 10., 1001, 30000).unwrap();
    assert_eq!(n.count, 300);
    assert_eq!(n.stamp(299).1, 299299);
    assert!(n.stamp(299).2 < 10.);
    for (a, b, v, s) in [
        (0., 0., 1, 25),
        (-1., 2., 1, 25),
        (0., f64::NAN, 1, 25),
        (0., 1., 0, 25),
        (0., 1., 1, 0),
        (0., 2000., 1, 25),
    ] {
        assert!(Range::new(a, b, v, s).is_err());
    }
}
#[test]
fn stride_keeps_endpoints_and_original_lifetime() {
    let mut s = Settings::default();
    s.export.bake_step = 3;
    let mut t = Tracker::new(s.export.clone()).unwrap();
    for f in 3..11 {
        add(&mut t, f, &[b(f as f32)]);
    }
    let d = tracking::export(t.finish(), &Range::new(0., 1., 1, 25).unwrap(), &s).unwrap();
    let r = &d.regions[0];
    assert_eq!(
        r.samples.iter().map(|s| s.frame as i64).collect::<Vec<_>>(),
        [3, 6, 9, 10]
    );
    assert_eq!(r.in_time, Some(0.12));
    assert_eq!(r.out_time, Some(0.44));
    assert!(r.samples.iter().all(|s| s.comp_time == Some(s.time)));
    assert_eq!(r.samples[1].speed, Some(25.));
}
#[test]
fn minimum_samples_and_single_frame_trim() {
    let mut t = Tracker::new(ExportOptions {
        min_frames: 2,
        ..Default::default()
    })
    .unwrap();
    add(&mut t, 0, &[b(0.)]);
    add(&mut t, 1, &[]);
    assert!(t.finish().is_empty());
    let mut t = Tracker::new(ExportOptions::default()).unwrap();
    add(&mut t, 4, &[b(0.)]);
    let d = tracking::export(
        t.finish(),
        &Range::new(0., 0.175, 1, 25).unwrap(),
        &Settings::default(),
    )
    .unwrap();
    assert_eq!(d.regions[0].out_time, Some(0.175));
}
#[test]
fn invalid_frame_order_nonfinite_boxes_and_cancel_reject() {
    let mut t = Tracker::new(ExportOptions::default()).unwrap();
    assert!(t.push(0, 0., &[b(0.)], &mut || false).is_err());
    assert_eq!(t.track_count(), 0);
    add(&mut t, 0, &[b(0.)]);
    assert!(t.push(0, 0., &[], &mut || true).is_err());
    assert!(t.push(1, 0., &[], &mut || true).is_err());
    assert!(t.push(1, 0.04, &[b(f32::NAN)], &mut || true).is_err());
    assert!(t.push(1, 0.04, &vec![b(0.); 513], &mut || true).is_err());
}
#[test]
fn all_125_keys_of_five_second_animation_are_deterministic() {
    let run = || {
        let mut t = Tracker::new(ExportOptions::default()).unwrap();
        for f in 0..125 {
            add(&mut t, f, &[b(f as f32), b(200. - f as f32)]);
        }
        tracking::export(
            t.finish(),
            &Range::new(0., 5., 1, 25).unwrap(),
            &Settings::default(),
        )
        .unwrap()
    };
    let d = run();
    assert_eq!(d.regions[0].samples.len(), 125);
    assert_eq!(d.regions[0].out_time, Some(5.));
    assert_eq!(
        glitchtrace::coordinate_export::json(&d).unwrap(),
        glitchtrace::coordinate_export::json(&run()).unwrap()
    );
}
#[test]
fn lifetime_cap_rejects_instead_of_exporting_partial_data() {
    let mut t = Tracker::new(ExportOptions::default()).unwrap();
    for f in 0..4096 {
        add(&mut t, f * 2, &[b(0.)]);
    }
    assert!(
        t.push(8192, 8192. / 25., &[b(0.)], &mut || true)
            .unwrap_err()
            .contains("4096")
    );
}
#[test]
fn animation_csv_json_keep_comp_clock_lifetimes_and_stride_metadata() {
    let mut settings = Settings::default();
    settings.export.bake_step = 3;
    let mut tracker = Tracker::new(settings.export.clone()).unwrap();
    for frame in 2..10 {
        add(&mut tracker, frame, &[b(frame as f32)]);
    }
    let data = tracking::export(
        tracker.finish(),
        &Range::new(0., 0.4, 1, 25).unwrap(),
        &settings,
    )
    .unwrap();
    let value: serde_json::Value =
        serde_json::from_str(&glitchtrace::coordinate_export::json(&data).unwrap()).unwrap();
    assert_eq!(value["analysis_range"]["sample_step"], 3);
    assert_eq!(value["analysis_range"]["frame_count"], 10);
    assert_eq!(value["regions"][0]["in_time"], 0.08);
    assert_eq!(value["regions"][0]["out_time"], 0.4);
    let csv = glitchtrace::coordinate_export::csv(&data);
    let lines: Vec<_> = csv.lines().collect();
    assert!(lines[0].starts_with("\u{feff}index,comp_time,comp_frame,"));
    assert!(lines[0].ends_with(",in_time,out_time"));
    assert_eq!(lines.len(), data.regions[0].samples.len() + 1);
    assert!(lines[1..].iter().all(|line| line.ends_with(",0.08,0.4")));
    settings.export.bake_step = 0;
    assert!(tracking::export(vec![], &Range::new(0., 1., 1, 25).unwrap(), &settings).is_err());
}
#[test]
fn extreme_range_timestamps_and_nonfinite_export_values_are_rejected() {
    assert!(Range::new(1e300, 2e300, 1, 25).is_err());
    assert!(Range::new(0., 1e300, 1, 25).is_err());
    let track = tracking::Track {
        id: 1,
        samples: vec![tracking::Observation {
            frame: 0,
            time: 0.,
            bounds: Box2 {
                x0: f32::NAN,
                y0: 0.,
                x1: 2.,
                y1: 2.,
            },
        }],
    };
    assert!(
        tracking::export(
            vec![track],
            &Range::new(0., 1., 1, 25).unwrap(),
            &Settings::default(),
        )
        .is_err()
    );
}
#[test]
fn active_slot_association_matches_after_many_expired_lifetimes() {
    let mut t = Tracker::new(ExportOptions {
        distance: 5.,
        ..Default::default()
    })
    .unwrap();
    // Create 500 expired tracks before running the contested two-object repair case.
    for k in 0..500 {
        let f = k * 3;
        add(&mut t, f, &[b(500.)]);
        add(&mut t, f + 1, &[]);
    }
    add(&mut t, 1500, &[b(0.), b(4.)]);
    add(&mut t, 1501, &[b(1.), b(-4.)]);
    let tracks = t.finish();
    assert_eq!(tracks.len(), 502);
    assert_eq!(tracks[500].samples.len(), 2);
    assert_eq!(tracks[500].samples[1].bounds.x0, -4.);
    assert_eq!(tracks[501].samples.len(), 2);
    assert_eq!(tracks[501].samples[1].bounds.x0, 1.);
}
