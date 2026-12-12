//! Only owned/slice-based pixel data enters workers. No host pointers, suites,
//! UI, persistent thread pool or abort callback on a Rayon worker.
use super::{Color, Pixel, RenderError, Settings, checkpoint, zeros};
use rayon::{ThreadPool, ThreadPoolBuilder, prelude::*};
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_arch = "x86_64")]
mod avx2;

static BUSY: AtomicBool = AtomicBool::new(false);
struct Permit;
impl Drop for Permit {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

/// Gaussian RGB distance with clamped edges, in rendered pixels. Threshold
/// comparison deliberately retains sqrt rounding at the inclusive boundary.
pub fn mask(
    input: &[Pixel],
    w: usize,
    h: usize,
    s: &Settings,
    cb: &mut impl FnMut() -> bool,
) -> Result<Vec<u8>, RenderError> {
    s.validate()?;
    if w == 0 || h == 0 || w.checked_mul(h) != Some(input.len()) {
        return Err(RenderError::Dimensions);
    }
    let large = input.len() >= if s.blur > 0. { 512 * 512 } else { 1920 * 1080 };
    if large && h >= 16 && !BUSY.swap(true, Ordering::Acquire) {
        let _permit = Permit;
        let threads = std::thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4);
        if threads > 1 {
            // Scoped workers are joined before leaving the effect, even on
            // cancellation. A failed pool build has not yet started the job.
            if let Ok(result) = ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(|n| format!("GlitchTrace-{n}"))
                .build_scoped(
                    |worker| worker.run(),
                    |pool| compute(input, w, s, cb, Some(pool)),
                )
            {
                return result;
            }
        }
    }
    compute(input, w, s, cb, None)
}

/// Poll on the caller between bounded batches. Parallel jobs write disjoint
/// rows and always accumulate taps in increasing order, never parallel-reduce.
fn rows<T: Send>(
    output: &mut [T],
    w: usize,
    serial_rows: usize,
    pool: Option<&ThreadPool>,
    cb: &mut impl FnMut() -> bool,
    op: impl Fn(usize, &mut [T]) + Sync,
) -> Result<(), RenderError> {
    let count = if pool.is_some() {
        (524_288 / w).clamp(8, 256)
    } else {
        serial_rows
    };
    for (n, batch) in output.chunks_mut(w.saturating_mul(count)).enumerate() {
        checkpoint(cb)?;
        let run = |(offset, row): (usize, &mut [T])| op(n * count + offset, row);
        if let Some(pool) = pool {
            pool.install(|| batch.par_chunks_mut(w).enumerate().for_each(run));
        } else {
            batch.chunks_exact_mut(w).enumerate().for_each(run);
        }
    }
    Ok(())
}

#[inline]
fn squared(p: &Pixel, key: Color) -> f32 {
    let a = p[3];
    let (r, g, b) = if a == 1. {
        (p[0], p[1], p[2])
    } else {
        (p[0] / a, p[1] / a, p[2] / a)
    };
    let (x, y, z) = (r - key[0], g - key[1], b - key[2]);
    x * x + y * y + z * z
}

#[inline]
fn matches(p: &Pixel, key: Color, cutoff: f32) -> u8 {
    u8::from(p[3] > 0. && p[3].is_finite() && squared(p, key).sqrt() <= cutoff)
}

#[inline]
fn direct(src: &[Pixel], dst: &mut [u8], key: Color, cutoff: f32) {
    #[cfg(target_arch = "x86_64")]
    let (src, dst) = {
        use std::arch::x86_64::*;
        let (groups, tail) = src.as_chunks::<4>();
        let (out, rest) = dst.as_chunks_mut::<4>();
        // SAFETY: SSE/SSE2 are baseline x86-64. Each load is unaligned and
        // spans exactly one [f32; 4]. Mixed alpha groups use scalar division.
        unsafe {
            let one = _mm_set1_ps(1.);
            let limit = _mm_set1_ps(cutoff);
            let kr = _mm_set1_ps(key[0]);
            let kg = _mm_set1_ps(key[1]);
            let kb = _mm_set1_ps(key[2]);
            for (p, target) in groups.iter().zip(out) {
                let mut r = _mm_loadu_ps(p[0].as_ptr());
                let mut g = _mm_loadu_ps(p[1].as_ptr());
                let mut b = _mm_loadu_ps(p[2].as_ptr());
                let mut a = _mm_loadu_ps(p[3].as_ptr());
                _MM_TRANSPOSE4_PS(&mut r, &mut g, &mut b, &mut a);
                if _mm_movemask_ps(_mm_cmpeq_ps(a, one)) != 15 {
                    for (dst, pixel) in target.iter_mut().zip(p) {
                        *dst = matches(pixel, key, cutoff);
                    }
                    continue;
                }
                let x = _mm_sub_ps(r, kr);
                let y = _mm_sub_ps(g, kg);
                let z = _mm_sub_ps(b, kb);
                let d = _mm_add_ps(
                    _mm_add_ps(_mm_mul_ps(x, x), _mm_mul_ps(y, y)),
                    _mm_mul_ps(z, z),
                );
                let bits = _mm_movemask_ps(_mm_cmple_ps(_mm_sqrt_ps(d), limit)) as u8;
                *target = [bits & 1, (bits >> 1) & 1, (bits >> 2) & 1, bits >> 3];
            }
        }
        (tail, rest)
    };
    for (out, p) in dst.iter_mut().zip(src) {
        *out = matches(p, key, cutoff);
    }
}

#[inline]
fn add_tap(out: &mut [f32], src: &[f32], weight: f32) {
    for (d, &v) in out.iter_mut().zip(src) {
        *d += v * weight;
    }
}

fn gaussian(blur: f32, radius: usize) -> Vec<f32> {
    let sigma = blur.max(0.001);
    let r = radius as i32;
    let mut kernel: Vec<f32> = (-r..=r)
        .map(|x| (-(x * x) as f32 / (2. * sigma * sigma)).exp())
        .collect();
    let sum: f32 = kernel.iter().sum();
    for k in &mut kernel {
        *k /= sum;
    }

    kernel
}

#[inline]
fn blur_distance(p: &Pixel, key: Color, black: f32) -> f32 {
    if !p[3].is_finite() {
        2.
    } else if p[3] <= 0. {
        black
    } else {
        let v = squared(p, key).sqrt();
        if v.is_finite() { v.min(1.0e6) } else { 2. }
    }
}

fn compute(
    input: &[Pixel],
    w: usize,
    s: &Settings,
    cb: &mut impl FnMut() -> bool,
    pool: Option<&ThreadPool>,
) -> Result<Vec<u8>, RenderError> {
    #[cfg(target_arch = "x86_64")]
    // Tall, very narrow images with a wide halo get better cancellation
    // granularity from the original split passes.
    if w >= 8
        && (w >= 128 || s.blur <= 4. || input.len() <= 8 * w)
        && is_x86_feature_detected!("avx2")
    {
        // SAFETY: runtime detection also checks OS support for YMM state.
        // No AVX2 instruction is required by the baseline image.
        return unsafe { avx2::compute(input, w, s, cb, pool) };
    }
    compute_baseline(input, w, s, cb, pool)
}

// Kept independent for non-AVX2 machines and exact comparison tests.
fn compute_baseline(
    input: &[Pixel],
    w: usize,
    s: &Settings,
    cb: &mut impl FnMut() -> bool,
    pool: Option<&ThreadPool>,
) -> Result<Vec<u8>, RenderError> {
    let cutoff = s.threshold * 0.005;
    let key = s.key;
    let radius = s.blur.ceil() as usize;
    let mut out = zeros::<u8>(input.len())?;
    if radius == 0 {
        rows(&mut out, w, 32, pool, cb, |y, dst| {
            direct(&input[y * w..(y + 1) * w], dst, key, cutoff);
        })?;
        return Ok(out);
    }

    let h = input.len() / w;
    let mut distances = zeros::<f32>(input.len())?;
    let black = squared(&[0., 0., 0., 1.], key).sqrt().min(1.0e6);
    rows(&mut distances, w, 32, pool, cb, |y, dst| {
        for (d, p) in dst.iter_mut().zip(&input[y * w..(y + 1) * w]) {
            *d = blur_distance(p, key, black);
        }
    })?;
    let kernel = gaussian(s.blur, radius);
    let mut tmp = zeros::<f32>(input.len())?;
    rows(&mut tmp, w, 8, pool, cb, |y, dst| {
        let src = &distances[y * w..(y + 1) * w];
        for (k, &weight) in kernel.iter().enumerate() {
            let shift = k.abs_diff(radius).min(w);
            if k < radius {
                for d in &mut dst[..shift] {
                    *d += src[0] * weight;
                }
                add_tap(&mut dst[shift..], &src[..w - shift], weight);
            } else {
                add_tap(&mut dst[..w - shift], &src[shift..], weight);
                for d in &mut dst[w - shift..] {
                    *d += src[w - 1] * weight;
                }
            }
        }
    })?;
    rows(&mut distances, w, 8, pool, cb, |y, dst| {
        dst.fill(0.);
        for (k, &weight) in kernel.iter().enumerate() {
            let yy = (y + k).saturating_sub(radius).min(h - 1);
            add_tap(dst, &tmp[yy * w..(yy + 1) * w], weight);
        }
    })?;
    drop(tmp);
    rows(&mut out, w, 32, pool, cb, |y, dst| {
        let range = y * w..(y + 1) * w;
        for ((d, &v), p) in dst
            .iter_mut()
            .zip(&distances[range.clone()])
            .zip(&input[range])
        {
            *d = u8::from(v <= cutoff && p[3] > 0. && p[3].is_finite());
        }
    })?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, rc::Rc};

    #[test]
    fn disjoint_parallel_rows_match_serial_across_batches_and_poll_on_caller() {
        let (w, h) = (173, 521);
        let src: Vec<_> = (0..w * h)
            .map(|i| {
                let a = if i % 19 == 0 {
                    0.
                } else if i % 5 == 0 {
                    0.375
                } else {
                    1.
                };
                let v = ((i * 17 + i / w) % 29) as f32 / 31.;
                [v * a, a * 0.75, a * 0.5, a]
            })
            .collect();
        let caller = std::thread::current().id();
        ThreadPoolBuilder::new()
            .num_threads(3)
            .build_scoped(
                |worker| worker.run(),
                |pool| {
                    for blur in [0., 0.4, 1.25, 8.] {
                        let s = Settings {
                            blur,
                            threshold: 70.,
                            key: [0.5, 0.75, 0.5, 1.],
                            ..Settings::default()
                        };
                        let serial = compute(&src, w, &s, &mut || true, None).unwrap();
                        assert!(serial.contains(&0) && serial.contains(&1));
                        // Rc also prevents an accidental Send bound on the AE poll.
                        let calls = Rc::new(Cell::new(0));
                        let parallel = compute(
                            &src,
                            w,
                            &s,
                            &mut || {
                                assert_eq!(caller, std::thread::current().id());
                                calls.set(calls.get() + 1);
                                true
                            },
                            Some(pool),
                        )
                        .unwrap();
                        assert_eq!(parallel, serial);
                        assert!(calls.get() >= 3);
                        let mut n = 0;
                        let cancelled = compute(
                            &src,
                            w,
                            &s,
                            &mut || {
                                n += 1;
                                n < 2
                            },
                            Some(pool),
                        );
                        assert_eq!(cancelled, Err(RenderError::Cancelled));
                        assert_eq!(n, 2);
                    }
                },
            )
            .unwrap();
    }

    #[test]
    fn concurrent_frames_do_not_depend_on_the_internal_parallel_permit() {
        let (w, h) = (521, 505);
        let src: Vec<_> = (0..w * h)
            .map(|i| {
                if i % 37 < 18 {
                    [1.; 4]
                } else {
                    [0., 0., 0., 1.]
                }
            })
            .collect();
        let s = Settings {
            blur: 3.,
            threshold: 20.,
            key: [1.; 4],
            ..Settings::default()
        };
        let expected = compute(&src, w, &s, &mut || true, None).unwrap();
        let barrier = std::sync::Barrier::new(3);
        std::thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| {
                    barrier.wait();
                    assert_eq!(mask(&src, w, h, &s, &mut || true).unwrap(), expected);
                });
            }
        });
    }
}
