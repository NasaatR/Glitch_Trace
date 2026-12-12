//! Opt-in CPU benchmark for the exact row kernels. No SDK objects or files.
//! cargo test --release --locked --lib pixels::bench -- --ignored --nocapture
use super::*;
use std::{hint::black_box, time::Instant};

fn measure(mut run: impl FnMut(), n: usize) -> f64 {
    run();
    let mut samples: Vec<_> = (0..n)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1000.
        })
        .collect();
    samples.sort_by(f64::total_cmp);
    samples[n / 2]
}
fn hash(words: impl Iterator<Item = u32>) -> u64 {
    words.fold(0xcbf29ce484222325u64, |acc, v| {
        (acc ^ u64::from(v)).wrapping_mul(0x100000001b3)
    })
}

#[test]
#[ignore = "release throughput and parity benchmark, 4K working set"]
fn full_frame_io() {
    let n = 7;
    let (w, h) = (3840, 2160);
    for f in [Format::Argb8, Format::Argb16, Format::ArgbFloat] {
        let stride = w * f.bytes();
        let mut bytes = vec![0u8; stride * h + 1];
        // Nonuniform native channels. Include super-white 16-bpc input and
        // signed finite HDR for float. The source starts one byte off alignment.
        for (i, p) in bytes[1..].chunks_exact_mut(f.bytes() / 4).enumerate() {
            let v = (i as u32).wrapping_mul(2_654_435_761);
            match f {
                Format::Argb8 => p[0] = (v >> 24) as u8,
                Format::Argb16 => p.copy_from_slice(&((v >> 16) as u16).to_ne_bytes()),
                Format::ArgbFloat => p.copy_from_slice(&((v as i32) as f32 / 1.0e9).to_ne_bytes()),
            }
        }
        let mut rgba = vec![MaybeUninit::new([0.; 4]); w * h];
        let mut output = vec![MaybeUninit::new(0u8); stride * h + 1];
        let mut reference = None;
        for (name, decode, encode) in [
            (
                "scalar",
                decode_scalar as fn(Format, &[u8], &mut [MaybeUninit<Pixel>]),
                encode_scalar as fn(Format, &[Pixel], &mut [MaybeUninit<u8>]),
            ),
            #[cfg(target_arch = "x86_64")]
            ("sse2", x86::decode_sse2, x86::encode_sse2),
            ("dispatch", decode_row, encode_row),
        ] {
            let read = measure(
                || {
                    for (src, dst) in bytes[1..]
                        .chunks_exact(stride)
                        .zip(rgba.chunks_exact_mut(w))
                    {
                        decode(f, black_box(src), dst);
                    }
                    black_box(&rgba);
                },
                n,
            );
            // SAFETY: all slots have an initial value and the decode has
            // completed. The resulting copy is made outside the timed section.
            let pixels: Vec<_> = rgba.iter().map(|p| unsafe { p.assume_init() }).collect();
            let write = measure(
                || {
                    for (src, dst) in pixels
                        .chunks_exact(w)
                        .zip(output[1..].chunks_exact_mut(stride))
                    {
                        encode(f, black_box(src), dst);
                    }
                    black_box(&output);
                },
                n,
            );
            let d = hash(pixels.iter().flatten().map(|v| v.to_bits()));
            // SAFETY: the whole output allocation was initialized above.
            let e = hash(
                output[1..]
                    .iter()
                    .map(|v| u32::from(unsafe { v.assume_init() })),
            );
            assert_eq!(*(reference.get_or_insert((d, e))), (d, e));
            println!(
                "{f:?} {name} decode {read:.3} ms encode {write:.3} ms hash {d:016x}/{e:016x}"
            );
        }
        drop((rgba, output));
        let world = World::new(
            bytes.as_mut_ptr().wrapping_add(1),
            w as i32,
            h as i32,
            stride as isize,
            [0, 0],
            f,
        )
        .unwrap();
        let r = world.bounds();
        let mut dst = vec![[0.; 4]; w * h];
        for preclear in [true, false] {
            let ms = measure(
                || {
                    // Isolate exactly one redundant pass on resident storage.
                    if preclear {
                        dst.fill([0.; 4]);
                        black_box(&dst);
                    }
                    // SAFETY: bytes is a live, initialized world disjoint from dst.
                    unsafe {
                        read_canvas(Some(&world), r, r, &mut dst, || (), || Ok(())).unwrap();
                    }
                    black_box(&dst);
                },
                n,
            );
            assert_eq!(
                hash(dst.iter().flatten().map(|v| v.to_bits())),
                reference.unwrap().0
            );
            println!("{f:?} read_canvas preclear={preclear} {ms:.3} ms");
        }
    }
}
