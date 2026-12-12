//! Independent oracles for the host-independent parts of the SmartFX path.
use glitchtrace::{
    analysis,
    core::{self, Box2, Pixel, RenderError, Settings},
    frame::{Bounds, preview_axis},
    temporal::{self, Track},
};
use proptest::prelude::*;

fn scalar(p: Pixel, key: Pixel, cutoff: f32) -> u8 {
    if !p[3].is_finite() || p[3] <= 0. {
        return 0;
    }
    let distance = (0..3)
        .map(|i| (p[i] / p[3] - key[i]).powi(2))
        .sum::<f32>()
        .sqrt();
    u8::from(distance <= cutoff)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn exact_rational_preview_has_no_extra_edge(
        n in 1..=i32::MAX, denom in 1..=u32::MAX, len in 0..=i32::MAX
    ) {
        let v = preview_axis(len, n, denom);
        if n as u32 > denom {
            prop_assert!(v.is_none());
        } else {
            let (size, scale) = v.unwrap();
            let pixels = i128::from(len) * i128::from(n);
            let d = i128::from(denom);
            prop_assert!((i128::from(size)-1)*d < pixels && pixels <= i128::from(size)*d);
            prop_assert!(scale > 0. && scale <= 1.);
        }
    }

    #[test]
    fn temporal_sampling_checks_final_timestamps_in_both_directions(
        start in any::<i32>(), step in any::<i32>(), n in 0usize..40
    ) {
        let expected: Vec<_> = (1..=n.min(16)).filter(|_| step!=0)
            .map(|k| i64::from(start) - k as i64 * i64::from(step))
            .take_while(|t| (i64::from(i32::MIN)..=i64::from(i32::MAX)).contains(t))
            .map(|t| t as i32).collect();
        prop_assert_eq!(temporal::sample_times(start,step,n),expected);
    }

    #[test]
    fn direct_mask_matches_scalar_including_mixed_groups_and_tails(
        channels in prop::collection::vec((-32i16..96,-32i16..96,-32i16..96,0u8..10), 1..100),
        threshold in 0u8..=100, opaque in any::<bool>(), k in 0u8..32
    ) {
        let key = [k as f32 / 32., 0.5, 0.75, 1.];
        let s = Settings { blur:0., key, threshold: threshold as f32, ..Settings::default() };
        let mut input: Vec<_> = channels.into_iter().map(|(r,g,b,a)| {
            let alpha = if opaque {1.} else {match a {
                0 => 0., 1 => f32::NAN, 2 => f32::INFINITY, 3 => -0.5, 4 => 0.25, 5 => 0.0625, _ => 1.,
            }};
            [r as f32 / 64.,g as f32 / 64.,b as f32 / 64.,alpha]
        }).collect();
        input.extend([key,[key[0]+s.threshold*0.005,0.5,0.75,1.],[f32::NAN,0.,0.,1.],[f32::INFINITY,0.,0.,1.]]);
        let reference: Vec<_> = input.iter().map(|&p|scalar(p,key,s.threshold*0.005)).collect();
        let actual = core::mask(&input,input.len(),1,&s,&mut ||true).unwrap();
        prop_assert_eq!(actual,reference);
    }

    #[test]
    fn translated_half_open_clips_match_point_membership(
        a in -90i32..90, b in -90i32..90, w in 0i32..95, h in 0i32..95,
        x in -120i32..120, y in -120i32..120
    ) {
        let frame = Bounds::from_size([a,b],w,h).unwrap();
        let tile = Bounds::from_size([-3,-7],51,31).unwrap();
        let clipped = frame.intersection(tile);
        let member = |r:Bounds| (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y);
        prop_assert_eq!(member(clipped),member(frame)&&member(tile));
        prop_assert_eq!(clipped,tile.intersection(frame));
        prop_assert_eq!(frame.union(tile),tile.union(frame));
        prop_assert_eq!(frame.union(tile).intersection(frame),frame);
    }
}

#[test]
fn rejects_impossible_geometry_before_traversing_pixels() {
    for args in [(10, 0, 1), (10, 1, 0), (10, -1, 2), (10, 3, 2), (-1, 1, 2)] {
        assert!(preview_axis(args.0, args.1, args.2).is_none());
    }
    assert_eq!(preview_axis(13, 7, 13).unwrap().0, 7);
    assert_eq!(preview_axis(1921, 1, 2).unwrap().0, 961);
    assert_eq!(preview_axis(1081, 1, 4).unwrap().0, 271);
    assert_eq!(
        temporal::sample_times(i32::MAX, 1_500_000_000, 4),
        [647_483_647, -852_516_353]
    );
    assert!(Bounds::from_size([i32::MAX, 0], 1, 1).is_none());
    for (w, h) in [(0, 1), (1, 0), (usize::MAX, 2)] {
        assert_eq!(
            core::mask(&[], w, h, &Settings::default(), &mut || panic!()),
            Err(RenderError::Dimensions)
        );
    }
}

#[test]
fn straight_input_is_associated_once_and_never_guessed_from_hdr() {
    let key = [1.5, -0.25, 0.125, 1.];
    let reference = core::premultiply_straight([1.5, -0.25, 0.125, 0.25]);
    assert_eq!(reference, [0.375, -0.0625, 0.03125, 0.25]);
    assert_eq!(
        core::premultiply_straight([f32::INFINITY, 1., 1., 0.]),
        [0.; 4]
    );
    let s = Settings {
        key,
        threshold: 0.,
        blur: 0.,
        ..Settings::default()
    };
    assert_eq!(
        core::mask(
            &[
                key,
                reference,
                [1.5, -0.25, 0.125, 0.25],
                [1.5, -0.25, 0.125, 0.]
            ],
            4,
            1,
            &s,
            &mut || true
        )
        .unwrap(),
        [1, 1, 0, 0]
    );
}

#[test]
fn partial_graphics_over_transparent_source_do_not_expose_hidden_hdr() {
    let s = Settings {
        boxes: true,
        border_width: 0.,
        fill: [0.5, 0.25, 1., 1.],
        fill_opacity: 0.5,
        text: false,
        connections: false,
        markers: false,
        show_mask: false,
        alpha_layer: false,
        ..Settings::legacy_v4()
    };
    let region = Box2 {
        x0: 2.,
        x1: 8.,
        y0: 2.,
        y1: 8.,
    };
    let frame = analysis::from_regions(vec![region], None, [10, 10], &s, &mut || true).unwrap();
    let src = vec![[100., -3., 5., 0.]; 100];
    let result = core::render_prepared(&src, 10, 10, &s, &frame, || true).unwrap();
    assert_eq!(result.pixels[0], src[0]);
    assert_eq!(result.pixels[55], [0.25, 0.125, 0.5, 0.5]);
}

#[test]
fn owned_buffer_is_reused_and_matches_the_borrowed_api_in_every_mode() {
    for (show_mask, alpha_layer) in [(true, false), (false, true), (false, false), (true, true)] {
        let s = Settings {
            show_mask,
            alpha_layer,
            key: [1.; 4],
            quality: 0,
            blur: 0.,
            ..Settings::default()
        };
        let mut pixels = vec![[0.125, 0.25, 0., 0.5]; 35 * 29];
        for y in 4..20 {
            pixels[y * 35 + 4..y * 35 + 15].fill([1.; 4]);
        }
        let mut analysis = analysis::analyze(&pixels, 35, 29, &s, &mut || true).unwrap();
        assert_eq!(analysis.detected.len(), 1);
        let expected = core::render_prepared(&pixels, 35, 29, &s, &analysis, || true).unwrap();
        let pointer = pixels.as_ptr();
        let actual = core::render_prepared_owned(pixels, 35, 29, &s, &analysis, || true).unwrap();
        assert_eq!(actual.pixels.as_ptr(), pointer);
        assert_eq!(actual.pixels, expected.pixels);
        assert_eq!(actual.boxes, expected.boxes);
        assert!(matches!(
            core::render_prepared(&actual.pixels, 35, 29, &s, &analysis, || false),
            Err(RenderError::Cancelled)
        ));
        analysis.tracks = vec![Track { boxes: vec![] }; 2];
        assert!(matches!(
            core::render_prepared_owned(actual.pixels, 35, 29, &s, &analysis, || true),
            Err(RenderError::Dimensions)
        ));
    }
}
