//! Scalar separable oracle for the issued renderer's Gaussian/color contract.
use glitchtrace::core::*;
fn scalar_mask(input: &[Pixel], w: usize, h: usize, s: &Settings) -> Vec<u8> {
    let mut d: Vec<_> = input
        .iter()
        .map(|p| {
            let rgb = if p[3] > 0. {
                [p[0] / p[3], p[1] / p[3], p[2] / p[3]]
            } else {
                [0.; 3]
            };
            ((rgb[0] - s.key[0]).powi(2)
                + (rgb[1] - s.key[1]).powi(2)
                + (rgb[2] - s.key[2]).powi(2))
            .sqrt()
        })
        .collect();
    let radius = s.blur.ceil() as i32;
    if radius > 0 {
        let sigma = s.blur.max(0.001);
        let mut kernel: Vec<f32> = (-radius..=radius)
            .map(|x| (-(x * x) as f32 / (2. * sigma * sigma)).exp())
            .collect();
        let sum: f32 = kernel.iter().sum();
        for v in &mut kernel {
            *v /= sum;
        }
        let mut tmp = vec![0.; w * h];
        for y in 0..h {
            for x in 0..w {
                tmp[y * w + x] = kernel
                    .iter()
                    .enumerate()
                    .map(|(k, a)| {
                        let xx = (x as i32 + k as i32 - radius).clamp(0, w as i32 - 1) as usize;
                        d[y * w + xx] * a
                    })
                    .sum();
            }
        }
        for y in 0..h {
            for x in 0..w {
                d[y * w + x] = kernel
                    .iter()
                    .enumerate()
                    .map(|(k, a)| {
                        let yy = (y as i32 + k as i32 - radius).clamp(0, h as i32 - 1) as usize;
                        tmp[yy * w + x] * a
                    })
                    .sum();
            }
        }
    }
    d.iter()
        .zip(input)
        .map(|(v, p)| u8::from(*v <= s.threshold * 0.005 && p[3] > 0.))
        .collect()
}
#[test]
fn optimized_gaussian_preserves_masks_for_edges_tails_alpha_and_large_radii() {
    for (w, h) in [(1, 1), (1, 19), (23, 1), (3, 5), (31, 17)] {
        let mut seed = 42u32;
        let pixels: Vec<Pixel> = (0..w * h)
            .map(|i| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let alpha = if i % 7 == 0 {
                    0.
                } else {
                    ((seed >> 24) as f32 + 1.) / 256.
                };
                if i % 3 != 0 {
                    [0., alpha, 0., alpha]
                } else {
                    [alpha * 1.5, alpha * 0.1, -alpha * 0.2, alpha]
                }
            })
            .collect();
        for blur in [0., 0.01, 0.5, 1., 1.25, 2.75, 8., 100.] {
            for threshold in [0., 1., 10., 33., 65., 100.] {
                let s = Settings {
                    blur,
                    threshold,
                    ..Settings::legacy_v4()
                };
                assert_eq!(
                    mask(&pixels, w, h, &s, &mut || true).unwrap(),
                    scalar_mask(&pixels, w, h, &s),
                    "{w}x{h}, blur {blur}, threshold {threshold}"
                );
            }
        }
    }
}
#[test]
fn blur_cancellation_is_honored_in_both_convolution_passes() {
    let p = vec![[0., 1., 0., 1.]; 64 * 96];
    let s = Settings {
        blur: 20.,
        ..Settings::legacy_v4()
    };
    for stop in [6, 18] {
        let mut calls = 0;
        let result = mask(&p, 64, 96, &s, &mut || {
            calls += 1;
            calls < stop
        });
        assert_eq!(result.unwrap_err(), RenderError::Cancelled);
        assert_eq!(calls, stop);
    }
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(64))]
    #[test]
    fn seeded_mixed_alpha_images_match_the_independent_scalar_oracle(
        w in 128usize..545, h in 1usize..22, mut seed in proptest::prelude::any::<u32>(),
        blur_quarters in 1u32..45, threshold in 0u8..=100,
    ) {
        let s = Settings {
            key: [0.125,0.875,0.25,1.],
            threshold: threshold as f32,
            blur: blur_quarters as f32 * 0.25,
            ..Settings::legacy_v4()
        };
        let src: Vec<Pixel> = (0..w*h).map(|i| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let alpha = [1.,0.875,1.,0.5,0.25,0.,1.,0.125][(seed>>29) as usize];
            let dx = ((i%w / 23 + i/w / 5)%4) as f32 * 0.125;
            let noise = ((seed>>16)&255) as f32 / 1024. - 0.125;
            [(0.125-dx)*alpha, (0.875+noise)*alpha, (0.25+dx)*alpha,alpha]
        }).collect();
        let actual = mask(&src,w,h,&s,&mut ||true).unwrap();
        proptest::prop_assert_eq!(actual,scalar_mask(&src,w,h,&s));
    }
}
