use glitchtrace::{
    core::{Box2, RenderError},
    temporal::{Stabilization, sample_times, stabilize},
};
fn box_at(x: f32) -> Box2 {
    Box2 {
        x0: x,
        y0: 20.,
        x1: x + 10.,
        y1: 30.,
    }
}
fn active() -> Stabilization {
    Stabilization {
        enabled: true,
        strength: 1.,
        ..Stabilization::default()
    }
}
#[test]
fn bounded_history_reduces_jitter_and_is_independent_of_other_render_requests() {
    let frames = [
        vec![box_at(10.)],
        vec![box_at(14.)],
        vec![box_at(10.)],
        vec![box_at(14.)],
    ];
    let run = |n: usize| {
        stabilize(
            &frames[n],
            &[frames[n - 1].clone()],
            &active(),
            [1.; 2],
            &mut || true,
        )
        .unwrap()
    };
    let a = run(3);
    let _ = run(1);
    assert_eq!(a, run(3));
    assert_eq!(a[0].x0, 12.);
    assert!((a[0].x0 - 10.).abs() < (frames[3][0].x0 - 10.).abs());
}
#[test]
fn large_jumps_missing_regions_and_size_changes_do_not_create_ghosts() {
    let current = [box_at(100.)];
    let previous = vec![box_at(0.)];
    assert_eq!(
        stabilize(&current, &[previous], &active(), [1.; 2], &mut || true).unwrap(),
        current
    );
    assert!(
        stabilize(&[], &[vec![box_at(0.)]], &active(), [1.; 2], &mut || true)
            .unwrap()
            .is_empty()
    );
    let tiny = Box2 {
        x0: 100.,
        y0: 20.,
        x1: 101.,
        y1: 21.,
    };
    assert_eq!(
        stabilize(&current, &[vec![tiny]], &active(), [1.; 2], &mut || true).unwrap(),
        current
    );
    // A missing intermediate frame ends the chain; older geometry cannot revive it.
    assert_eq!(
        stabilize(
            &current,
            &[vec![], vec![box_at(98.)]],
            &active(),
            [1.; 2],
            &mut || true
        )
        .unwrap(),
        current
    );
}
#[test]
fn associations_are_one_to_one_and_distance_uses_full_resolution_pixels() {
    let out = stabilize(
        &[box_at(10.), box_at(11.)],
        &[vec![box_at(9.)]],
        &active(),
        [1.; 2],
        &mut || true,
    )
    .unwrap();
    assert_eq!(out[0].x0, 9.5);
    assert_eq!(out[1].x0, 11.);
    let cfg = Stabilization {
        distance: 5.,
        ..active()
    };
    assert_eq!(
        stabilize(
            &[box_at(10.)],
            &[vec![box_at(6.)]],
            &cfg,
            [0.5; 2],
            &mut || true
        )
        .unwrap()[0]
            .x0,
        10.
    );
}
#[test]
fn disabled_zero_strength_cancellation_and_limits_are_explicit() {
    let boxes = [box_at(2.)];
    let history = [vec![box_at(0.)]];
    for s in [
        Stabilization::default(),
        Stabilization {
            strength: 0.,
            ..active()
        },
    ] {
        assert_eq!(
            stabilize(&boxes, &history, &s, [1.; 2], &mut || true).unwrap(),
            boxes
        );
    }
    assert_eq!(
        stabilize(&boxes, &history, &active(), [1.; 2], &mut || false).unwrap_err(),
        RenderError::Cancelled
    );
    assert!(
        stabilize(&vec![box_at(0.); 513], &[], &active(), [1.; 2], &mut || {
            true
        })
        .is_err()
    );
    assert!(
        stabilize(
            &boxes,
            &history,
            &Stabilization {
                distance: f32::NAN,
                ..active()
            },
            [1.; 2],
            &mut || true
        )
        .is_err()
    );
}
#[test]
fn sample_times_handle_start_static_reverse_and_overflow_without_duplicate_requests() {
    assert_eq!(sample_times(30, 10, 4), vec![20, 10, 0, -10]);
    assert_eq!(sample_times(30, -10, 2), vec![40, 50]);
    assert_eq!(sample_times(0, 10, 2), vec![-10, -20]);
    assert!(sample_times(10, 0, 4).is_empty());
    assert!(sample_times(10, i32::MIN, 4).is_empty());
    assert_eq!(sample_times(i32::MAX, 1, 99).len(), 16);
}
