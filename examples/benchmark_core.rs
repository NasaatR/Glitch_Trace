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
    for (name, w, h, blur) in [
        ("1080p_sparse", 1920, 1080, 0.),
        ("1080p_blur8", 1920, 1080, 8.),
        ("4k_sparse", 3840, 2160, 0.),
        ("4k_blur8", 3840, 2160, 8.),
    ] {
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
        let s = Settings {
            blur,
            quality: 0,
            ..Settings::legacy_v4()
        };
        let warmup = render(&input, w, h, &s, || true).unwrap();
        let checksum = hash(&warmup);
        let regions = warmup.boxes.len();
        drop(warmup);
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
            "{{\"case\":\"{name}\",\"width\":{w},\"height\":{h},\"blur\":{blur},\"repeats\":{repeats},\"mask_median_ms\":{:.3},\"render_median_ms\":{:.3},\"regions\":{regions},\"output_hash\":\"{checksum:016x}\"}}",
            median(masks),
            median(renders)
        );
    }
}
