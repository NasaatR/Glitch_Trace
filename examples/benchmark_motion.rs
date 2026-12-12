//! Profile real temporal association, component tracing, mask dispatch and full render separately.
//! Copy this driver unchanged to the original tree for an independent before/after comparison.
use glitchtrace::{core::*, temporal};
use std::{hint::black_box, time::Instant};

fn measure<T>(times: &mut Vec<f64>, f: impl FnOnce() -> T) -> T {
    let now = Instant::now();
    let result = black_box(f());
    times.push(now.elapsed().as_secs_f64() * 1000.);
    result
}
fn median(mut t: Vec<f64>) -> f64 {
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}
fn digest(values: impl Iterator<Item = u32>) -> String {
    let hash = values.fold(0xcbf29ce484222325_u64, |h, v| {
        (h ^ u64::from(v)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}")
}
fn coords(b: &Box2) -> [u32; 4] {
    [b.x0, b.y0, b.x1, b.y1].map(f32::to_bits)
}
fn run(w: usize, h: usize, edge: bool, repeats: usize) {
    let mut input = vec![[0.04, 0.07, 0.09, 1.]; w * h];
    let mut s = Settings {
        quality: 0,
        threshold: 40.,
        blur: if edge { 8. } else { 0. },
        text: false,
        connections: false,
        boxes: edge,
        markers: !edge,
        ..Settings::default()
    };
    if edge {
        // Dense stepped regions with row and tile crossings, holes and clipped edges.
        for (y, row) in input.chunks_exact_mut(w).enumerate() {
            for (x, p) in row.iter_mut().enumerate() {
                let a = if (x + 3 * y) % 23 == 0 { 0.5 } else { 1. };
                if ((x + (y / 17) % 19) % (w / 6) < w / 12)
                    && y % (h / 5) < h / 7
                    && (x + y) % 653 > 3
                {
                    *p = [a; 4];
                }
            }
        }
    } else {
        for i in 0..512 {
            let x = (2 * (i % 32) + 1) * w / 64;
            let y = (2 * (i / 32) + 1) * h / 32;
            for dy in 0..12 {
                input[(y + dy) * w + x..(y + dy) * w + x + 12].fill([1.; 4]);
            }
        }
        s.motion.trails = true;
        s.motion.frames = 16;
        s.motion.width = 1.25;
        s.motion.fade = 1.;
        s.stabilization.distance = 60.;
    }
    let initial = mask(&input, w, h, &s, &mut || true).unwrap();
    let regions = detect(&initial, w, h, 0, &mut || true).unwrap();
    if !edge {
        assert_eq!(regions.len(), 512);
        s.history = (1..=16)
            .map(|age| {
                regions
                    .iter()
                    .map(|b| {
                        let dx = age as f32 * 2.5;
                        Box2 {
                            x0: b.x0 - dx,
                            x1: b.x1 - dx,
                            y0: b.y0 + dx * 0.25,
                            y1: b.y1 + dx * 0.25,
                        }
                    })
                    .collect()
            })
            .collect();
    }
    let mut masks = Vec::new();
    let mut traces = Vec::new();
    let mut echoes = Vec::new();
    let mut renders = Vec::new();
    let mut expected = None;
    for i in 0..=repeats {
        let m = measure(&mut masks, || mask(&input, w, h, &s, &mut || true).unwrap());
        assert_eq!(m, initial);
        let b = measure(&mut traces, || detect(&m, w, h, 0, &mut || true).unwrap());
        assert_eq!(b, regions);
        if !edge {
            let tracks = measure(&mut echoes, || {
                temporal::trace(
                    &b,
                    &s.history,
                    s.stabilization.distance,
                    s.scale,
                    &mut || true,
                )
                .unwrap()
            });
            assert!(tracks.iter().all(|t| t.boxes.len() == 17));
        }
        let out = measure(&mut renders, || render(&input, w, h, &s, || true).unwrap());
        let hash = digest(
            out.pixels
                .iter()
                .flatten()
                .map(|v| v.to_bits())
                .chain(out.boxes.iter().flat_map(coords)),
        );
        if let Some(old) = expected.replace(hash.clone()) {
            assert_eq!(old, hash);
        }
        if i == 0 {
            masks.clear();
            traces.clear();
            echoes.clear();
            renders.clear();
        }
    }
    let name = if edge { "edge_trace" } else { "temporal_echo" };
    println!(
        "{}",
        serde_json::json!({"case":format!("{}k_{name}",if w==3840 {4} else {6}),"width":w,"height":h,"regions":regions.len(),"repeats":repeats,"blur":s.blur as u32,"mask_hash":digest(initial.iter().map(|&v|u32::from(v))),"output_hash":expected,"mask_median_ms":median(masks),"detect_median_ms":median(traces),"temporal_median_ms":(!edge).then(||median(echoes)),"render_median_ms":median(renders)})
    );
}
fn main() {
    let repeats = std::env::args()
        .nth(1)
        .map(|v| v.parse::<usize>().expect("positive repeats"))
        .unwrap_or(3)
        .clamp(1, 31);
    for (w, h) in [(3840, 2160), (6144, 3456)] {
        for edge in [false, true] {
            run(w, h, edge, repeats);
        }
    }
}
