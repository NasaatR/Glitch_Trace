//! Repeatable CPU-only benchmark; never an AE/GPU performance claim.
use glitchtrace::core::*;
use std::{hint::black_box, time::Instant};
fn hash(out: &Output) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for v in out
        .pixels
        .iter()
        .flatten()
        .map(|v| v.to_bits())
        .chain(out.boxes.iter().flat_map(|b| {
            [
                b.x0.to_bits(),
                b.y0.to_bits(),
                b.x1.to_bits(),
                b.y1.to_bits(),
            ]
        }))
    {
        h ^= u64::from(v);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}
fn main() {
    let repeats = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(5)
        .clamp(1, 31);
    // Keep the original four rows and schema by default. For a paired
    // extended run, use this same driver against the earlier core too.
    let extended = std::env::args().any(|a| a == "--extended");
    let mut cases = vec![
        ("1080p_sparse", 1920, 1080, 0.),
        ("1080p_blur8", 1920, 1080, 8.),
        ("4k_sparse", 3840, 2160, 0.),
        ("4k_blur8", 3840, 2160, 8.),
    ];
    if extended {
        cases.extend([
            ("odd_mixed", 1931, 1087, 0.),
            ("odd_mixed_blur8", 1931, 1087, 8.),
            ("edge_mixed_blur24", 1031, 517, 24.),
            ("edge_mixed_blur100", 519, 137, 100.),
        ]);
    }
    for (name, w, h, blur) in cases {
        let mut input = vec![[0.025, 0.025, 0.025, 1.]; w * h];
        for row in 0..3 {
            for col in 0..5 {
                let x0 = w * (col + 1) / 7;
                let y0 = h * (row + 1) / 5;
                for y in y0..(y0 + h / 25) {
                    for x in x0..(x0 + w / 30) {
                        input[y * w + x] = [0., 1., 0., 1.];
                    }
                }
            }
        }
        let mixed = name.contains("mixed");
        if mixed {
            for (i, p) in input.iter_mut().enumerate() {
                let (x, y) = (i % w, i / w);
                let a = [0.75, 1., 0.125, 0.5, 1., 0.25, 1.][(x + 3 * y) % 7];
                if (x < w / 3 && y < h / 2) || (x >= w * 3 / 4 && y >= h / 2) {
                    *p = [0., 1., 0., 1.];
                } else if (x + 5 * y) % 137 == 0 {
                    *p = [-0.5, 1.75, 2., 1.];
                }
                *p = if (x + 7 * y) % 181 == 0 {
                    [3., -0.1, 2., 0.]
                } else {
                    p.map(|c| c * a)
                };
            }
        }
        let s = Settings {
            threshold: if mixed { 70. } else { 10. },
            blur,
            quality: 0,
            ..Settings::legacy_v4()
        };
        let warmup = render(&input, w, h, &s, || true).unwrap();
        let checksum = hash(&warmup);
        let regions = warmup.boxes.len();
        drop(warmup);
        let extra = if extended {
            let hash = mask(&input, w, h, &s, &mut || true)
                .unwrap()
                .iter()
                .fold(0xcbf29ce484222325u64, |acc, &v| {
                    (acc ^ u64::from(v)).wrapping_mul(0x100000001b3)
                });
            format!(r#","mask_hash":"{hash:016x}""#)
        } else {
            String::new()
        };
        let mut masks = Vec::new();
        let mut renders = Vec::new();
        for _ in 0..repeats {
            let start = Instant::now();
            black_box(mask(black_box(&input), w, h, &s, &mut || true).unwrap());
            masks.push(start.elapsed().as_secs_f64() * 1000.);
            let start = Instant::now();
            black_box(render(black_box(&input), w, h, &s, || true).unwrap());
            renders.push(start.elapsed().as_secs_f64() * 1000.);
        }
        println!(
            "{{\"case\":\"{name}\",\"width\":{w},\"height\":{h},\"blur\":{blur},\"repeats\":{repeats},\"mask_median_ms\":{:.3},\"render_median_ms\":{:.3},\"regions\":{regions},\"output_hash\":\"{checksum:016x}\"{extra}}}",
            median(masks),
            median(renders)
        );
    }
}
