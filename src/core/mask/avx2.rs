//! Vector lanes are independent pixels, never taps of one pixel. Preserve
//! the ordered scalar multiply/add chain (including the initial +0) and sqrt.
use super::{
    Color, Pixel, RenderError, Settings, ThreadPool, blur_distance, checkpoint, gaussian, matches,
    squared, zeros,
};
use rayon::prelude::*;
use std::arch::x86_64::*;
use std::mem::MaybeUninit;

const TILE: usize = 512;
const MAX_RADIUS: usize = 100; // Settings::validate

/// # Safety
/// Caller has verified AVX2. All jobs complete inside the scoped pool.
pub(super) unsafe fn compute(
    input: &[Pixel],
    w: usize,
    s: &Settings,
    cb: &mut impl FnMut() -> bool,
    pool: Option<&ThreadPool>,
) -> Result<Vec<u8>, RenderError> {
    let key = s.key;
    let cutoff = s.threshold * 0.005;
    let radius = s.blur.ceil() as usize;
    if radius == 0 {
        // A direct comparison has no neighbors. Consecutive rows can share
        // a vector and a job, which also removes a separate tail per row.
        let batch = if pool.is_some() {
            // Larger contiguous jobs amortize scoped dispatch on UHD frames.
            if w >= 3072 {
                1 << 21
            } else {
                w.saturating_mul(256).min(1 << 20)
            }
        } else {
            w.saturating_mul(32).min(1 << 18)
        };
        let mut out = Vec::new();
        out.try_reserve_exact(input.len())
            .map_err(|_| RenderError::Allocation)?;
        let uninit = &mut out.spare_capacity_mut()[..input.len()];
        for (src, dst) in input.chunks(batch).zip(uninit.chunks_mut(batch)) {
            checkpoint(cb)?;
            if let Some(pool) = pool {
                pool.install(|| {
                    let chunk = if w >= 3072 { 32_768 } else { 16_384 };
                    src.par_chunks(chunk)
                        .zip_eq(dst.par_chunks_mut(chunk))
                        .for_each(|(p, d)| {
                            // SAFETY: same runtime capability on all scoped workers.
                            unsafe { direct_row(p, d, key, cutoff) }
                        });
                });
            } else {
                // SAFETY: AVX2 was checked before entering compute.
                unsafe { direct_row(src, dst, key, cutoff) };
            }
        }
        // SAFETY: identical lengths and chunk sizes, including the final
        // short batch. direct_row writes all bytes. All jobs have joined.
        // On cancellation or unwind the length is still zero.
        unsafe { out.set_len(input.len()) };
        return Ok(out);
    }
    let mut out = zeros::<u8>(input.len())?;
    let kernel = gaussian(s.blur, radius);
    let job = Blur {
        input,
        w,
        key,
        cutoff,
        kernel: &kernel,
        black: squared(&[0., 0., 0., 1.], key).sqrt().min(1.0e6),
    };

    // Reuse one private band per participant for all tiles and batches.
    // No persistent pools, TLS, locks, AE handles or teardown hooks.
    let workers = pool.map_or(1, ThreadPool::current_num_threads);
    let band = if pool.is_some() {
        (262_144 / w).clamp(4, 64)
    } else {
        (65_536 / w).clamp(4, 32)
    };
    // Amortize overlapping rows for large radii on smaller images. Cap
    // growth by the amount of work between caller-thread cancellation polls.
    let budget = if pool.is_some() { 262_144 } else { 131_072 };
    let band = band.max((2 * radius).min(budget / w)).min(input.len() / w);
    // Round down to evenly populated waves instead of leaving one worker
    // with an entire final band. A larger band amortizes the overlapping
    // halo at 4K/6K. Bound both scratch and work between caller polls.
    let rows = input.len() / w;
    let band = if workers > 1 && (3072..=16_384).contains(&w) && rows >= 512 {
        let target = (524_288 / w)
            .clamp(4, 128)
            .min((4_194_304 / (w * radius)).max(band));
        let waves = rows.div_ceil(workers * target);
        rows.div_ceil(workers * waves)
    } else {
        band
    };
    let tile = w.min(TILE);
    let per_band = (band + radius * 2) * tile;
    let mut scratch = zeros::<f32>(workers * per_band)?;
    let stride = band * w;
    for (i, batch) in out.chunks_mut(stride * workers).enumerate() {
        checkpoint(cb)?;
        let first = i * workers * band;
        if let Some(pool) = pool {
            pool.install(|| {
                batch
                    .par_chunks_mut(stride)
                    .zip(scratch.par_chunks_mut(per_band))
                    .enumerate()
                    .for_each(|(j, (dst, buf))| {
                        // SAFETY: as for direct_row. Each job owns both spans.
                        unsafe { job.band(first + j * band, dst, buf) }
                    });
            });
        } else {
            // SAFETY: AVX2 was checked before entering compute.
            unsafe { job.band(first, batch, &mut scratch) };
        }
    }
    Ok(out)
}

// Transpose two 4x4 blocks in the two 128-bit lanes. Reorder only the
// resulting distances, after normalization and arithmetic.
#[inline]
#[target_feature(enable = "avx2")]
fn distances<const BLUR: bool>(p: &[Pixel; 8], key: Color, black: f32) -> __m256 {
    let ptr = p.as_ptr().cast::<f32>();
    // SAFETY: 32 consecutive floats. All loads are unaligned.
    let (a, b, c, d) = unsafe {
        (
            _mm256_loadu_ps(ptr),
            _mm256_loadu_ps(ptr.add(8)),
            _mm256_loadu_ps(ptr.add(16)),
            _mm256_loadu_ps(ptr.add(24)),
        )
    };
    let ab0 = _mm256_unpacklo_ps(a, b);
    let ab1 = _mm256_unpackhi_ps(a, b);
    let cd0 = _mm256_unpacklo_ps(c, d);
    let cd1 = _mm256_unpackhi_ps(c, d);
    let mut r = _mm256_shuffle_ps::<0x44>(ab0, cd0);
    let mut g = _mm256_shuffle_ps::<0xee>(ab0, cd0);
    let mut b = _mm256_shuffle_ps::<0x44>(ab1, cd1);
    let alpha = _mm256_shuffle_ps::<0xee>(ab1, cd1);
    let one = _mm256_set1_ps(1.);
    let opaque = _mm256_movemask_ps(_mm256_cmp_ps::<_CMP_EQ_OQ>(alpha, one)) == 255;
    let max = _mm256_set1_ps(f32::MAX);
    let mut valid = _mm256_setzero_ps();
    if !opaque {
        valid = _mm256_and_ps(
            _mm256_cmp_ps::<_CMP_GT_OQ>(alpha, _mm256_setzero_ps()),
            _mm256_cmp_ps::<_CMP_LE_OQ>(alpha, max),
        );
        // Do not divide hidden channels by zero, negative or invalid alpha.
        let denom = _mm256_blendv_ps(one, alpha, valid);
        r = _mm256_div_ps(_mm256_and_ps(valid, r), denom);
        g = _mm256_div_ps(_mm256_and_ps(valid, g), denom);
        b = _mm256_div_ps(_mm256_and_ps(valid, b), denom);
    }
    let x = _mm256_sub_ps(r, _mm256_set1_ps(key[0]));
    let y = _mm256_sub_ps(g, _mm256_set1_ps(key[1]));
    let z = _mm256_sub_ps(b, _mm256_set1_ps(key[2]));
    let xy = _mm256_add_ps(_mm256_mul_ps(x, x), _mm256_mul_ps(y, y));
    let mut v = _mm256_sqrt_ps(_mm256_add_ps(xy, _mm256_mul_ps(z, z)));
    let invalid = _mm256_set1_ps(2.); // larger than any legal direct cutoff
    if BLUR {
        let finite = _mm256_cmp_ps::<_CMP_LE_OQ>(v, max);
        v = _mm256_blendv_ps(invalid, _mm256_min_ps(v, _mm256_set1_ps(1.0e6)), finite);
    }
    if !opaque {
        let fallback = if BLUR {
            let abs = _mm256_andnot_ps(_mm256_set1_ps(-0.), alpha);
            _mm256_blendv_ps(
                invalid,
                _mm256_set1_ps(black),
                _mm256_cmp_ps::<_CMP_LE_OQ>(abs, max),
            )
        } else {
            invalid
        };
        v = _mm256_blendv_ps(fallback, v, valid);
    }
    _mm256_permutevar8x32_ps(v, _mm256_setr_epi32(0, 4, 1, 5, 2, 6, 3, 7))
}

#[target_feature(enable = "avx2")]
fn direct_row(input: &[Pixel], dst: &mut [MaybeUninit<u8>], key: Color, cutoff: f32) {
    assert_eq!(input.len(), dst.len());
    let (blocks, tail) = input.as_chunks::<8>();
    let (target, rest) = dst.as_chunks_mut::<8>();
    let limit = _mm256_set1_ps(cutoff);
    for (p, d) in blocks.iter().zip(target) {
        let cmp = _mm256_castps_si256(_mm256_cmp_ps::<_CMP_LE_OQ>(
            distances::<false>(p, key, 0.),
            limit,
        ));
        let words = _mm_packs_epi32(
            _mm256_castsi256_si128(cmp),
            _mm256_extracti128_si256::<1>(cmp),
        );
        let bytes = _mm_and_si128(_mm_packs_epi16(words, words), _mm_set1_epi8(1));
        *d = _mm_cvtsi128_si64(bytes).to_ne_bytes().map(MaybeUninit::new);
    }
    for (p, d) in tail.iter().zip(rest) {
        d.write(matches(p, key, cutoff));
    }
}

#[target_feature(enable = "avx2")]
fn distance_row(input: &[Pixel], dst: &mut [f32], key: Color, black: f32) {
    let (blocks, tail) = input.as_chunks::<8>();
    let (target, rest) = dst.as_chunks_mut::<8>();
    for (p, d) in blocks.iter().zip(target) {
        // SAFETY: one output array is exactly eight floats.
        unsafe { _mm256_storeu_ps(d.as_mut_ptr(), distances::<true>(p, key, black)) };
    }
    for (p, d) in tail.iter().zip(rest) {
        *d = blur_distance(p, key, black);
    }
}

// One kernel for both axes. The caller has already replicated edge
// samples. Four accumulators hide add latency without regrouping any taps.
#[target_feature(enable = "avx2")]
fn convolve(src: &[f32], dst: &mut [f32], kernel: &[f32], step: usize) {
    assert!(!kernel.is_empty() && step != 0 && dst.len() <= src.len());
    assert!(kernel.len() - 1 <= (src.len() - dst.len()) / step);
    let mut x = 0;
    // SAFETY: the checks above cover the last tap at the last output lane.
    // Every load stays in src, all stores stay in the disjoint dst.
    unsafe {
        while x + 32 <= dst.len() {
            let mut sum = [_mm256_setzero_ps(); 4];
            for (k, &weight) in kernel.iter().enumerate() {
                let v = _mm256_set1_ps(weight);
                let p = src.as_ptr().add(x + k * step);
                for (j, a) in sum.iter_mut().enumerate() {
                    *a = _mm256_add_ps(*a, _mm256_mul_ps(_mm256_loadu_ps(p.add(j * 8)), v));
                }
            }
            for (j, a) in sum.into_iter().enumerate() {
                _mm256_storeu_ps(dst.as_mut_ptr().add(x + j * 8), a);
            }
            x += 32;
        }
        while x + 8 <= dst.len() {
            let mut sum = _mm256_setzero_ps();
            for (k, &weight) in kernel.iter().enumerate() {
                let v = _mm256_loadu_ps(src.as_ptr().add(x + k * step));
                sum = _mm256_add_ps(sum, _mm256_mul_ps(v, _mm256_set1_ps(weight)));
            }
            _mm256_storeu_ps(dst.as_mut_ptr().add(x), sum);
            x += 8;
        }
    }
    while x < dst.len() {
        let mut sum = 0.;
        for (k, &weight) in kernel.iter().enumerate() {
            sum += src[x + k * step] * weight;
        }
        dst[x] = sum;
        x += 1;
    }
}

struct Blur<'a> {
    input: &'a [Pixel],
    w: usize,
    key: Color,
    cutoff: f32,
    black: f32,
    kernel: &'a [f32],
}
impl Blur<'_> {
    #[target_feature(enable = "avx2")]
    fn band(&self, first: usize, output: &mut [u8], buf: &mut [f32]) {
        let w = self.w;
        let h = self.input.len() / w;
        let height = output.len() / w;
        let r = self.kernel.len() / 2;
        let mut line = [0f32; TILE + 2 * MAX_RADIUS];
        let stride = w.min(TILE);
        for x in (0..w).step_by(TILE) {
            let width = (w - x).min(TILE);
            let start = x.saturating_sub(r);
            let end = (x + width + r).min(w);
            let left = r.saturating_sub(x);
            let right = left + end - start;
            let top = r.saturating_sub(first);
            let bottom = height + 2 * r - (first + height + r).saturating_sub(h);
            for row in top..bottom {
                let y = first + row - r;
                let src = &self.input[y * w + start..y * w + end];
                distance_row(src, &mut line[left..right], self.key, self.black);
                let (l, rhs) = (line[left], line[right - 1]);
                line[..left].fill(l);
                line[right..width + 2 * r].fill(rhs);
                convolve(
                    &line[..width + 2 * r],
                    &mut buf[row * stride..row * stride + width],
                    self.kernel,
                    1,
                );
            }
            for row in 0..top {
                buf.copy_within(top * stride..top * stride + width, row * stride);
            }
            for row in bottom..height + 2 * r {
                buf.copy_within(
                    (bottom - 1) * stride..(bottom - 1) * stride + width,
                    row * stride,
                );
            }
            for (row, dst) in output.chunks_exact_mut(w).enumerate() {
                convolve(
                    &buf[row * stride..],
                    &mut line[..width],
                    self.kernel,
                    stride,
                );
                let pos = (first + row) * w + x;
                for ((d, &v), p) in dst[x..x + width]
                    .iter_mut()
                    .zip(&line)
                    .zip(&self.input[pos..])
                {
                    *d = u8::from(v <= self.cutoff && p[3] > 0. && p[3].is_finite());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::mask::{compute_baseline, matches};
    use proptest::prelude::*;

    #[test]
    fn intermediate_taps_match_scalar_bits_for_both_axes_and_all_tail_sizes() {
        if !is_x86_feature_detected!("avx2") {
            return;
        }
        let mut state = 0x1290_534bu32;
        for radius in [1, 2, 8, 17, 100] {
            let kernel = gaussian(radius as f32 - 0.125, radius);
            for n in [1, 7, 8, 9, 15, 19, 31, 32, 33, 39, 63, 64, 65, 511, 512] {
                for step in [1, n + 3] {
                    let src: Vec<_> = (0..n + 2 * radius * step)
                        .map(|_| {
                            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                            (state & 0x00ff_ffff) as f32 / 173.37
                        })
                        .collect();
                    let mut got = vec![f32::NAN; n];
                    // SAFETY: above AVX2 check. Last tap ends at the slice boundary.
                    unsafe { convolve(&src, &mut got, &kernel, step) };
                    for (x, v) in got.iter().enumerate() {
                        let mut expected = 0f32;
                        for (k, &a) in kernel.iter().enumerate() {
                            expected += src[x + k * step] * a;
                        }
                        assert_eq!(
                            v.to_bits(),
                            expected.to_bits(),
                            "r={radius}, x={x}, n={n}, step={step}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn threshold_is_inclusive_even_at_adjacent_floats() {
        if !is_x86_feature_detected!("avx2") {
            return;
        }
        let key = [0., 1., 0., 1.];
        for i in 0..=100 {
            let cutoff = i as f32 * 0.005;
            let src: Vec<_> = (0..67)
                .map(|j| {
                    let v = [cutoff.next_down(), cutoff, cutoff.next_up()][j % 3];
                    let a = if j >= 32 && j % 2 == 0 { 0.5 } else { 1. };
                    [v * a, a, 0., a]
                })
                .collect();
            let mut out = vec![MaybeUninit::new(0x99); src.len()];
            // SAFETY: feature checked once for the test.
            unsafe { direct_row(&src, &mut out, key, cutoff) };
            // SAFETY: every byte was initialized with a sentinel.
            let out: Vec<_> = out.iter().map(|b| unsafe { b.assume_init() }).collect();
            assert_eq!(
                out,
                src.iter()
                    .map(|p| matches(p, key, cutoff))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn band_halos_match_the_original_across_seams_and_maximum_radius() {
        if !is_x86_feature_detected!("avx2") {
            return;
        }
        for (w, h, blur) in [
            (8, 1, 100.),
            (31, 13, 16.75),
            (511, 34, 2.7),
            (513, 67, 8.),
            (1041, 71, 4.1),
            (517, 5, 100.),
        ] {
            let input: Vec<Pixel> = (0..w * h)
                .map(|i| {
                    let a = match i % 113 {
                        31 => 0.,
                        35 => -0.5,
                        68 => f32::NAN,
                        71 => f32::INFINITY,
                        74 => f32::NEG_INFINITY,
                        _ if i % 7 == 0 => 0.3125,
                        _ => 1.,
                    };
                    let delta = ((i % w / 9 + i / w / 7) % 4) as f32 / 11.;
                    [a * delta, a, a * delta, a]
                })
                .collect();
            let s = Settings {
                blur,
                threshold: 48.,
                ..Settings::legacy_v4()
            };
            let baseline = compute_baseline(&input, w, &s, &mut || true, None).unwrap();
            // SAFETY: AVX2 explicitly checked above.
            let actual = unsafe { compute(&input, w, &s, &mut || true, None) }.unwrap();
            assert_eq!(baseline, actual, "{w}x{h} r={blur}");
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(160))]
        #[test]
        fn arbitrary_bits_in_alpha_and_hdr_match_r1_before_filtering(
            channels in prop::collection::vec(any::<[u32;4]>(),8..96),
            keybits in any::<[u16;3]>(),
        ) {
            if is_x86_feature_detected!("avx2") {
                let key = [keybits[0] as f32 / 32768.,keybits[1] as f32 / 32768.,keybits[2] as f32 /32768.,1.];
                let black = squared(&[0.,0.,0.,1.],key).sqrt().min(1.0e6);
                let mut src: Vec<_> = channels.iter().map(|c|c.map(f32::from_bits)).collect();
                src.extend([[f32::MAX,0.,0.,1.],[f32::NEG_INFINITY,1.,2.,-0.],[8e7,0.,0.,1.],[1.,0.,0.,f32::NAN],
                    [0.,1.,0.,f32::INFINITY],[1.,0.,2.,f32::NEG_INFINITY],[2.,-3.,0.,0.1],[f32::NAN,0.,1.,0.5]]);
                let mut dst = vec![0.;src.len()];
                // SAFETY: AVX2 explicitly checked above.
                unsafe { distance_row(&src,&mut dst,key,black) };
                for (p,d) in src.iter().zip(dst) {
                    prop_assert_eq!(d.to_bits(),blur_distance(p,key,black).to_bits());
                }
            }
        }
    }
}
