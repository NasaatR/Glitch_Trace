use glitchtrace::core::*;
fn plain() -> Settings {
    Settings {
        quality: 0,
        boxes: false,
        text: false,
        markers: false,
        connections: false,
        ..Settings::legacy_v4()
    }
}
fn fixture() -> (Vec<Pixel>, usize, usize) {
    let (w, h) = (80, 60);
    let mut p = vec![[0., 0., 0., 1.]; w * h];
    for y in 20..30 {
        for x in 10..20 {
            p[y * w + x] = [0., 1., 0., 1.];
        }
    }
    for y in 35..45 {
        for x in 50..65 {
            p[y * w + x] = [0., 1., 0., 1.];
        }
    }
    (p, w, h)
}
#[test]
fn finds_two_regions_and_preserves_source() {
    let (p, w, h) = fixture();
    let o = render(&p, w, h, &plain(), || true).unwrap();
    assert_eq!(o.pixels, p);
    assert_eq!(
        o.boxes,
        vec![
            Box2 {
                x0: 10.,
                y0: 20.,
                x1: 20.,
                y1: 30.
            },
            Box2 {
                x0: 50.,
                y0: 35.,
                x1: 65.,
                y1: 45.
            }
        ]
    );
}
#[test]
fn mask_cutoff_blur_and_transparency() {
    let s = Settings {
        threshold: 20.,
        ..plain()
    };
    let p = vec![
        [0., 1., 0., 1.],
        [0., 0.95, 0., 1.],
        [0., 0.8, 0., 1.],
        [0., 1., 0., 0.],
    ];
    assert_eq!(mask(&p, 4, 1, &s, &mut || true).unwrap(), vec![1, 1, 0, 0]);
    let p = vec![[0., 1., 0., 1.]; 25];
    assert!(
        mask(&p, 5, 5, &Settings { blur: 2., ..s }, &mut || true)
            .unwrap()
            .iter()
            .all(|x| *x == 1)
    );
}
#[test]
fn key_color_detection_is_independent_of_premultiplied_opacity() {
    let s = Settings {
        threshold: 0.,
        ..plain()
    };
    let p = vec![
        [0., 1., 0., 1.],
        [0., 0.5, 0., 0.5],
        [0., 1. / 255., 0., 1. / 255.],
        [0., 1. / 32768., 0., 1. / 32768.],
        [0., 0., 0.5, 0.5],
        [0., 1., 0., 0.],
    ];
    assert_eq!(
        mask(&p, p.len(), 1, &s, &mut || true).unwrap(),
        vec![1, 1, 1, 1, 0, 0]
    );
}
#[test]
fn semitransparent_edges_keep_region_bounds_and_source_pixels() {
    let mut p = vec![[0.; 4]; 8 * 5];
    for y in 1..4 {
        for (x, alpha) in [(2, 0.25), (3, 1.), (4, 0.5)] {
            p[y * 8 + x] = [0., alpha, 0., alpha];
        }
    }
    let o = render(&p, 8, 5, &plain(), || true).unwrap();
    assert_eq!(o.pixels, p);
    assert_eq!(
        o.boxes,
        vec![Box2 {
            x0: 2.,
            y0: 1.,
            x1: 5.,
            y1: 4.
        }]
    );
}
#[test]
fn hidden_rgb_does_not_change_blurred_detection() {
    let s = Settings {
        threshold: 20.,
        blur: 1.,
        ..plain()
    };
    let mut a = vec![[0., 1., 0., 1.]; 11 * 11];
    let mut b = a.clone();
    for y in 4..7 {
        for x in 4..7 {
            a[y * 11 + x] = [0.; 4];
            b[y * 11 + x] = [0., 1., 0., 0.];
        }
    }
    let first = mask(&a, 11, 11, &s, &mut || true).unwrap();
    let second = mask(&b, 11, 11, &s, &mut || true).unwrap();
    assert!(first.contains(&1));
    assert!(first.contains(&0));
    assert_eq!(first, second);
}
#[test]
fn alpha_mode_and_union_opacity() {
    let (p, w, h) = fixture();
    let mut s = plain();
    s.alpha_layer = true;
    s.boxes = true;
    s.border_width = 0.;
    s.fill = [1., 0., 0., 1.];
    s.fill_opacity = 0.5;
    let o = render(&p, w, h, &s, || true).unwrap();
    assert_eq!(o.pixels[0], [0.; 4]);
    assert_eq!(o.pixels[25 * w + 15], [0.5, 0., 0., 0.5]);
}
#[test]
fn zero_settings_are_not_replaced() {
    let (p, w, h) = fixture();
    let s = Settings {
        alpha_layer: true,
        boxes: true,
        fill_opacity: 0.,
        border_width: 0.,
        markers: true,
        marker_size: 0.,
        marker_width: 0.,
        ..plain()
    };
    assert!(
        render(&p, w, h, &s, || true)
            .unwrap()
            .pixels
            .iter()
            .all(|p| *p == [0.; 4])
    );
}
#[test]
fn markers_lines_arrows_text_and_gaps_draw() {
    let (p, w, h) = fixture();
    let base = Settings {
        alpha_layer: true,
        ..plain()
    };
    for s in [
        Settings {
            markers: true,
            marker_type: 0,
            ..base.clone()
        },
        Settings {
            markers: true,
            marker_type: 1,
            ..base.clone()
        },
        Settings {
            markers: true,
            marker_type: 2,
            ..base.clone()
        },
        Settings {
            connections: true,
            ..base.clone()
        },
        Settings {
            connections: true,
            dashed: true,
            arrows: true,
            ..base.clone()
        },
        Settings {
            text: true,
            ..base.clone()
        },
        Settings {
            boxes: true,
            gaps: true,
            ..base.clone()
        },
    ] {
        let o = render(&p, w, h, &s, || true).unwrap();
        assert!(o.pixels.iter().any(|p| p[3] > 0.));
        assert!(
            o.pixels
                .iter()
                .all(|p| p.iter().all(|x| x.is_finite() && *x >= 0. && *x <= 1.))
        );
    }
}
#[test]
fn deterministic_empty_and_black_transparent() {
    let p = vec![[0.; 4]; 100];
    let s = Settings {
        key: [0., 0., 0., 1.],
        ..plain()
    };
    let a = render(&p, 10, 10, &s, || true).unwrap();
    assert!(a.boxes.is_empty());
    assert_eq!(a.pixels, p);
    let (p, w, h) = fixture();
    assert_eq!(
        render(&p, w, h, &s, || true).unwrap().pixels,
        render(&p, w, h, &s, || true).unwrap().pixels
    );
}
#[test]
fn bounds_invalid_values_and_cancel() {
    assert_eq!(
        render(&[], 0, 0, &plain(), || true).unwrap_err(),
        RenderError::Dimensions
    );
    assert_eq!(
        render(&[[0.; 4]], 2, 2, &plain(), || true).unwrap_err(),
        RenderError::Dimensions
    );
    let (p, w, h) = fixture();
    assert_eq!(
        render(
            &p,
            w,
            h,
            &Settings {
                blur: f32::NAN,
                ..plain()
            },
            || true
        )
        .unwrap_err(),
        RenderError::InvalidSettings
    );
    assert_eq!(
        render(&p, w, h, &plain(), || false).unwrap_err(),
        RenderError::Cancelled
    );
}
#[test]
fn connected_diagonal_and_region_cap() {
    let m = vec![1, 0, 0, 1];
    assert_eq!(detect(&m, 2, 2, 0, &mut || true).unwrap().len(), 1);
    let w = 100;
    let h = 100;
    let mut m = vec![0; w * h];
    for y in (0..h).step_by(3) {
        for x in (0..w).step_by(3) {
            m[y * w + x] = 1;
        }
    }
    assert_eq!(detect(&m, w, h, 0, &mut || true).unwrap().len(), 512);
}
#[test]
fn quality_modes_and_narrow_frames() {
    for q in 0..6 {
        let s = Settings {
            quality: q,
            ..plain()
        };
        let p = vec![[0., 1., 0., 1.]; 63];
        assert_eq!(render(&p, 1, 63, &s, || true).unwrap().boxes.len(), 1);
        assert_eq!(render(&p, 63, 1, &s, || true).unwrap().boxes.len(), 1);
    }
}

#[test]
fn float_source_preserves_hdr_negative_rgb_and_partial_alpha() {
    let p = vec![[4., -1., 2., 0.5]; 12];
    assert_eq!(render(&p, 4, 3, &plain(), || true).unwrap().pixels, p);
}

#[test]
fn overlays_composite_without_clipping_float_hdr() {
    let p = vec![[4., -1., 2., 1.]; 12];
    let s = Settings {
        key: [4., -1., 2., 1.],
        boxes: true,
        border_width: 0.,
        fill: [1., 0., 0., 1.],
        fill_opacity: 0.25,
        ..plain()
    };
    let o = render(&p, 4, 3, &s, || true).unwrap();
    assert_eq!(o.boxes.len(), 1);
    assert!(o.pixels.iter().all(|p| *p == [3.25, -0.75, 1.5, 1.]));
}

#[test]
fn large_hollow_box_border_with_gaps_matches_exact_edge_predicate() {
    let (w, h) = (64, 48);
    let mut p = vec![[0., 0., 0., 1.]; w * h];
    for y in 6..42 {
        for x in 8..56 {
            p[y * w + x] = [0., 1., 0., 1.];
        }
    }
    for gaps in [false, true] {
        for border_width in [1., 2.5, 4.] {
            let s = Settings {
                alpha_layer: true,
                boxes: true,
                border_width,
                gaps,
                gap_size: 0.3,
                ..plain()
            };
            let o = render(&p, w, h, &s, || true).unwrap();
            let b = o.boxes[0];
            let cx = (b.x0 + b.x1) * 0.5;
            let cy = (b.y0 + b.y1) * 0.5;
            let hgx = (b.x1 - b.x0) * s.gap_size * 0.5;
            let hgy = (b.y1 - b.y0) * s.gap_size * 0.5;
            for y in 0..h {
                for x in 0..w {
                    let fx = x as f32 + 0.5;
                    let fy = y as f32 + 0.5;
                    let inside = x >= b.x0.floor() as usize
                        && x < b.x1.ceil() as usize
                        && y >= b.y0.floor() as usize
                        && y < b.y1.ceil() as usize;
                    let vertical = (fx - b.x0).min(b.x1 - fx) < border_width;
                    let horizontal = (fy - b.y0).min(b.y1 - fy) < border_width;
                    let gapx = gaps && (fx - cx).abs() < hgx;
                    let gapy = gaps && (fy - cy).abs() < hgy;
                    let expected = if inside && ((horizontal && !gapx) || (vertical && !gapy)) {
                        1.
                    } else {
                        0.
                    };
                    assert_eq!(
                        o.pixels[y * w + x][3],
                        expected,
                        "gaps={gaps} bw={border_width} at ({x},{y})"
                    );
                }
            }
        }
    }
}

#[test]
fn nonfinite_and_extreme_float_pixels_do_not_poison_blur_or_opaque_overlays() {
    let (w, h) = (15, 15);
    let mut p = vec![[0., 1., 0., 1.]; w * h];
    // Inject NaN, +/-Inf, extreme HDR overflow, and subnormal-alpha division hazards.
    p[0] = [f32::NAN, 1., 0., 1.];
    p[1] = [f32::INFINITY, f32::NEG_INFINITY, 0., 1.];
    p[2] = [1e25, -1e25, 1e25, 1.];
    p[3] = [1., 1., 0., f32::MIN_POSITIVE * 0.5];

    // Both unblurred and blurred masks must remain healthy for clean neighboring pixels.
    for blur in [0., 2.] {
        let s = Settings {
            threshold: 20.,
            blur,
            ..plain()
        };
        let m = mask(&p, w, h, &s, &mut || true).unwrap();
        // Clean interior green block far from top-left anomalies must still match.
        assert_eq!(
            m[10 * w + 10],
            1,
            "blur={blur}: NaN/Inf in corner must not poison clean pixels"
        );
        // Directly corrupted NaN/Inf/extreme pixels must not falsely match key color.
        if blur == 0. {
            assert_eq!(m[0], 0);
            assert_eq!(m[1], 0);
            assert_eq!(m[2], 0);
        }
    }

    // Opaque overlay (fill_opacity = 1.0) over NaN/Inf background must replace with finite color.
    let mut q = vec![[0., 1., 0., 1.]; 8 * 8];
    q[3 * 8 + 3] = [f32::INFINITY, f32::NAN, f32::NEG_INFINITY, 1.];
    let s = Settings {
        boxes: true,
        border_width: 0.,
        fill: [1., 0.25, 0.5, 1.],
        fill_opacity: 1.,
        ..plain()
    };
    let out = render(&q, 8, 8, &s, || true).unwrap();
    assert_eq!(out.boxes.len(), 1);
    let covered = out.pixels[3 * 8 + 3];
    assert!(
        covered.iter().all(|c| c.is_finite()),
        "opaque overlay over Inf/NaN produced non-finite pixel: {covered:?}"
    );
    assert_eq!(covered, [1., 0.25, 0.5, 1.]);
}
