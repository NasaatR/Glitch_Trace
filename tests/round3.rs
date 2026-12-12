//! Independent, deliberately simple pixel and history oracles for the optimized paths.
use glitchtrace::{
    core::{self, Box2, RenderError},
    preset_library::{Library, commercial_motion},
    presets::Preset,
    temporal,
};
use proptest::prelude::*;

fn reference_regions(m: &[u8], w: usize, h: usize, step: usize, min_area: f32) -> Vec<Box2> {
    let mut src = m.to_vec();
    let mut out = vec![];
    for y in (0..h).step_by(step) {
        for x in (0..w).step_by(step) {
            if src[y * w + x] == 0 {
                continue;
            }
            let mut pending = vec![(x, y)];
            let (mut l, mut r, mut t, mut b, mut n) = (x, x, y, y, 0);
            while let Some((u, v)) = pending.pop() {
                if src[v * w + u] == 0 {
                    continue;
                }
                src[v * w + u] = 0;
                n += 1;
                l = l.min(u);
                r = r.max(u);
                t = t.min(v);
                b = b.max(v);
                for i in [u.wrapping_sub(step), u, u + step] {
                    for j in [v.wrapping_sub(step), v, v + step] {
                        if i < w && j < h && src[j * w + i] != 0 {
                            pending.push((i, j));
                        }
                    }
                }
            }
            if (n * step * step) as f32 >= min_area {
                out.push(Box2 {
                    x0: l as f32,
                    y0: t as f32,
                    x1: (r + step).min(w) as f32,
                    y1: (b + step).min(h) as f32,
                });
                if out.len() == 512 {
                    return out;
                }
            }
        }
    }
    out
}

fn reference_trace(input: &[Box2], prev: &[Box2], limit: f32, scale: [f32; 2]) -> Vec<Vec<Box2>> {
    let area = |b: &Box2| (b.x1 - b.x0) * (b.y1 - b.y0);
    let mut winners = vec![None; prev.len()];
    for (i, b) in input.iter().enumerate() {
        let c = b.center();
        let mut best = None;
        for (j, p) in prev.iter().enumerate() {
            if !(0.25..=4.).contains(&(area(p) / area(b))) {
                continue;
            }
            let q = p.center();
            let d = ((c[0] - q[0]) / scale[0]).powi(2) + ((c[1] - q[1]) / scale[1]).powi(2);
            if d <= limit * limit && best.is_none_or(|(_, cost)| d < cost) {
                best = Some((j, d));
            }
        }
        if let Some((j, d)) = best
            && winners[j].is_none_or(|(_, old)| d < old)
        {
            winners[j] = Some((i, d));
        }
    }
    let mut out = input.iter().map(|b| vec![*b]).collect::<Vec<_>>();
    for (j, v) in winners.into_iter().enumerate() {
        if let Some((i, _)) = v {
            out[i].push(prev[j]);
        }
    }
    out
}

proptest! {
 #![proptest_config(ProptestConfig::with_cases(160))]
 #[test]
 fn spans_match_flood_at_all_preview_scales(w in 1usize..99,h in 1usize..64,q in 0usize..6,area in 0u16..250,mut seed in any::<u32>()){
    let mask=(0..w*h).map(|_|{seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);(seed>>30) as u8}).collect::<Vec<_>>();
    prop_assert_eq!(core::detect_min_area(&mask,w,h,q,area as f32,&mut||true).unwrap(),reference_regions(&mask,w,h,[1,2,3,4,6,8][q],area as f32));
 }
 #[test]
 fn indexed_candidates_keep_distance_ratio_and_owner_priority(mut seed in any::<u32>(),n in 25usize..145,threshold in 1u8..100){
    let mut rect=|| {
        seed=seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let x=(seed%70) as f32-35.;
        let y=(seed>>20) as f32%60.;
        let width=(1+(seed>>16)%8) as f32;
        Box2{x0:x,y0:y,x1:x+width,y1:y+4.}
    };
    let current=(0..n).map(|_|rect()).collect::<Vec<_>>();
    let past=(0..n+7).map(|_|rect()).collect::<Vec<_>>();
    let scale=[0.35,0.67];
    let expected=reference_trace(&current,&past,threshold as f32,scale);
    let tracks=temporal::trace(&current,&[past],threshold as f32,scale,&mut||true).unwrap();
    prop_assert_eq!(tracks.into_iter().map(|t|t.boxes).collect::<Vec<_>>(),expected);
 }
}

#[test]
fn span_limit_diagonals_cancellation_and_exact_tie() {
    let mut m = vec![0; 128 * 128];
    for i in (0..128).step_by(3) {
        for j in (0..128).step_by(3) {
            m[i * 128 + j] = 1;
        }
    }
    let found = core::detect(&m, 128, 128, 0, &mut || true).unwrap();
    assert_eq!(found.len(), 512);
    assert_eq!(found, reference_regions(&m, 128, 128, 1, 0.));
    let mut calls = 0;
    assert_eq!(
        core::detect(&vec![1; 8193], 8193, 1, 0, &mut || {
            calls += 1;
            calls < 2
        }),
        Err(RenderError::Cancelled)
    );
    let bx = |x: f32| Box2 {
        x0: x,
        x1: x + 2.,
        y0: 0.,
        y1: 2.,
    };
    let mut previous = vec![bx(1.), bx(-1.)];
    previous.resize(48, bx(100.));
    let tracks = temporal::trace(&[bx(0.); 48], &[previous], 1., [1., 1.], &mut || true).unwrap();
    assert_eq!(tracks[0].boxes, vec![bx(0.), bx(1.)]);
    assert!(tracks[1..].iter().all(|t| t.boxes.len() == 1));
}

#[test]
fn six_motion_presets_roundtrip_render_distinct_and_leave_factory_alone() {
    let factory = Preset::default().to_json().unwrap();
    let pack = commercial_motion();
    assert_eq!(pack.len(), 6);
    let mut library = Library::default();
    let mut results = std::collections::HashSet::new();
    for p in pack {
        assert_eq!(p.preset.version, env!("CARGO_PKG_VERSION"));
        let mut copy = Preset::from_json(p.preset.to_json().unwrap().as_bytes()).unwrap();
        assert!(glitchtrace::controls::same_values(&copy, &p.preset));
        assert_eq!(p.preset.settings.label_mode, p.preset.label_content.index());
        assert!(copy.settings.motion.trails);
        let s = &mut copy.settings;
        s.interval = 0.04;
        let mut image = vec![[0., 0., 0., 1.]; 256 * 100];
        for y in 35..60 {
            for x in [80, 170] {
                image[y * 256 + x..y * 256 + x + 25].fill([1.; 4]);
            }
        }
        let boxes = core::render(&image, 256, 100, s, || true).unwrap().boxes;
        assert_eq!(boxes.len(), 2);
        s.history = (1..=s.motion.frames)
            .map(|i| {
                boxes
                    .iter()
                    .map(|b| Box2 {
                        x0: b.x0 - i as f32 * 3.,
                        x1: b.x1 - i as f32 * 3.,
                        ..*b
                    })
                    .collect()
            })
            .collect();
        let out = core::render(&image, 256, 100, s, || true).unwrap();
        assert!(
            results.insert(
                out.pixels
                    .iter()
                    .flatten()
                    .map(|p| p.to_bits())
                    .collect::<Vec<_>>()
            )
        );
    }
    let source =
        Library::from_pack_json(include_bytes!("../assets/commercial-motion.json")).unwrap();
    assert_eq!(library.merge_pack(&source).unwrap().added, 6);
    assert_eq!(library.merge_pack(&source).unwrap().skipped_identical, 6);
    assert_eq!(Preset::default().to_json().unwrap(), factory);
}
