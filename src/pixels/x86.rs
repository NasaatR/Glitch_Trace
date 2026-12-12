//! Little-endian native ARGB scanlines. The only possible alignment of the
//! host span is one byte. All transfers stay within the current row.
use super::{Format, MaybeUninit, Pixel, decode_scalar, encode_scalar};
use std::arch::x86_64::*;

const RGBA: i32 = 0b00_11_10_01;
const ARGB: i32 = 0b10_01_00_11;

#[inline]
pub(super) fn decode_sse2(format: Format, src: &[u8], dst: &mut [MaybeUninit<Pixel>]) {
    let n = dst.len();
    let bpp = format.bytes();
    assert_eq!(src.len(), n * bpp);
    let mut i = 0;
    // SAFETY: SSE2 is baseline on x86-64. The loop guards cover a complete
    // 16-byte source block and exactly 4/2/1 output Pixels, respectively.
    unsafe {
        let out = dst.as_mut_ptr().cast::<f32>();
        let zero = _mm_setzero_si128();
        match format {
            Format::Argb8 => {
                let scale = _mm_set1_ps(255.);
                while i + 4 <= n {
                    let v = _mm_loadu_si128(src.as_ptr().add(i * 4).cast());
                    let v = _mm_or_si128(_mm_srli_epi32::<8>(v), _mm_slli_epi32::<24>(v));
                    for (j, pair) in [_mm_unpacklo_epi8(v, zero), _mm_unpackhi_epi8(v, zero)]
                        .into_iter()
                        .enumerate()
                    {
                        let lo = _mm_cvtepi32_ps(_mm_unpacklo_epi16(pair, zero));
                        let hi = _mm_cvtepi32_ps(_mm_unpackhi_epi16(pair, zero));
                        _mm_storeu_ps(out.add(i * 4 + j * 8), _mm_div_ps(lo, scale));
                        _mm_storeu_ps(out.add(i * 4 + j * 8 + 4), _mm_div_ps(hi, scale));
                    }
                    i += 4;
                }
            }
            Format::Argb16 => {
                let scale = _mm_set1_ps(1. / 32768.);
                while i + 2 <= n {
                    let v = _mm_loadu_si128(src.as_ptr().add(i * 8).cast());
                    let v = _mm_shufflehi_epi16::<RGBA>(_mm_shufflelo_epi16::<RGBA>(v));
                    let lo = _mm_cvtepi32_ps(_mm_unpacklo_epi16(v, zero));
                    let hi = _mm_cvtepi32_ps(_mm_unpackhi_epi16(v, zero));
                    _mm_storeu_ps(out.add(i * 4), _mm_mul_ps(lo, scale));
                    _mm_storeu_ps(out.add(i * 4 + 4), _mm_mul_ps(hi, scale));
                    i += 2;
                }
            }
            Format::ArgbFloat => {
                for (bytes, d) in src.as_chunks::<16>().0.iter().zip(dst) {
                    let v = _mm_loadu_ps(bytes.as_ptr().cast());
                    _mm_storeu_ps(d.as_mut_ptr().cast(), _mm_shuffle_ps::<RGBA>(v, v));
                }
                return;
            }
        }
    }
    decode_scalar(format, &src[i * bpp..], &mut dst[i..]);
}

#[target_feature(enable = "avx2")]
pub(super) fn decode_avx2(format: Format, src: &[u8], dst: &mut [MaybeUninit<Pixel>]) {
    let n = dst.len() & !1;
    let bpp = format.bytes();
    assert_eq!(src.len(), dst.len() * bpp);
    // SAFETY: two pixels per iteration. Exactly 8, 16 or 32 bytes are read.
    // The widening instructions zero-extend even 16-bpc super-white samples.
    unsafe {
        for (pair, out) in src.chunks_exact(2 * bpp).zip(dst.as_chunks_mut::<2>().0) {
            let p = pair.as_ptr();
            let v = match format {
                Format::Argb8 => {
                    let v = _mm256_cvtepu8_epi32(_mm_loadl_epi64(p.cast()));
                    _mm256_div_ps(_mm256_cvtepi32_ps(v), _mm256_set1_ps(255.))
                }
                Format::Argb16 => {
                    let v = _mm256_cvtepu16_epi32(_mm_loadu_si128(p.cast()));
                    _mm256_mul_ps(_mm256_cvtepi32_ps(v), _mm256_set1_ps(1. / 32768.))
                }
                Format::ArgbFloat => _mm256_loadu_ps(p.cast()),
            };
            _mm256_storeu_ps(out.as_mut_ptr().cast(), _mm256_permute_ps::<RGBA>(v));
        }
    }
    decode_scalar(format, &src[n * bpp..], &mut dst[n..]);
}

// Clamp with zero as the second MAX operand so unordered inputs become
// zero, like Rust's saturating float-to-integer cast. For nonnegative x,
// round(x) = (trunc(2*x) + 1) >> 1. Scaling by two is exact here. Adding
// 0.5 in float would move the predecessor of 0.5 over the tie.
#[inline]
fn quantize(p: &Pixel, double_scale: f32) -> __m128i {
    // SAFETY: one complete Pixel, baseline SSE2.
    unsafe {
        let v = _mm_loadu_ps(p.as_ptr());
        let v = _mm_min_ps(_mm_max_ps(v, _mm_setzero_ps()), _mm_set1_ps(1.));
        let v = _mm_mul_ps(_mm_shuffle_ps::<ARGB>(v, v), _mm_set1_ps(double_scale));
        _mm_srli_epi32::<1>(_mm_add_epi32(_mm_cvttps_epi32(v), _mm_set1_epi32(1)))
    }
}

#[inline]
pub(super) fn encode_sse2(format: Format, src: &[Pixel], dst: &mut [MaybeUninit<u8>]) {
    let bpp = format.bytes();
    assert_eq!(dst.len(), src.len() * bpp);
    let n = src.len() / (16 / bpp) * (16 / bpp);
    // SAFETY: each output chunk holds exactly one unaligned 16-byte store.
    unsafe {
        match format {
            Format::Argb8 => {
                for (p, d) in src
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst.as_chunks_mut::<16>().0)
                {
                    let q = |i| quantize(&p[i], 510.);
                    let lo = _mm_packs_epi32(q(0), q(1));
                    let hi = _mm_packs_epi32(q(2), q(3));
                    _mm_storeu_si128(d.as_mut_ptr().cast(), _mm_packus_epi16(lo, hi));
                }
            }
            Format::Argb16 => {
                // Bias around signed packing to keep AE white (32768) exact.
                for (p, d) in src
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(dst.as_chunks_mut::<16>().0)
                {
                    let q = |i| _mm_sub_epi32(quantize(&p[i], 65536.), _mm_set1_epi32(32768));
                    let pair = _mm_xor_si128(_mm_packs_epi32(q(0), q(1)), _mm_set1_epi16(i16::MIN));
                    _mm_storeu_si128(d.as_mut_ptr().cast(), pair);
                }
            }
            Format::ArgbFloat => {
                for (p, d) in src.iter().zip(dst.as_chunks_mut::<16>().0) {
                    let v = _mm_loadu_ps(p.as_ptr());
                    _mm_storeu_ps(d.as_mut_ptr().cast(), _mm_shuffle_ps::<ARGB>(v, v));
                }
                return;
            }
        }
    }
    encode_scalar(format, &src[n..], &mut dst[n * bpp..]);
}

#[inline]
#[target_feature(enable = "avx2")]
fn quantize_pair(p: &[Pixel], double_scale: f32) -> __m256i {
    assert!(p.len() >= 2);
    // SAFETY: the two consecutive Pixels cover the full unaligned load.
    let v = unsafe { _mm256_loadu_ps(p.as_ptr().cast()) };
    let v = _mm256_min_ps(_mm256_max_ps(v, _mm256_setzero_ps()), _mm256_set1_ps(1.));
    let v = _mm256_mul_ps(_mm256_permute_ps::<ARGB>(v), _mm256_set1_ps(double_scale));
    _mm256_srli_epi32::<1>(_mm256_add_epi32(
        _mm256_cvttps_epi32(v),
        _mm256_set1_epi32(1),
    ))
}

#[target_feature(enable = "avx2")]
pub(super) fn encode_avx2(format: Format, src: &[Pixel], dst: &mut [MaybeUninit<u8>]) {
    let bpp = format.bytes();
    assert_eq!(dst.len(), src.len() * bpp);
    let n = src.len() / (32 / bpp) * (32 / bpp);
    // SAFETY: each full output chunk holds one unaligned 32-byte store.
    // Packs work within 128-bit lanes. Interleave even/odd pixels afterwards.
    unsafe {
        match format {
            Format::Argb8 => {
                let order = _mm256_setr_epi32(0, 4, 1, 5, 2, 6, 3, 7);
                for (p, d) in src
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .zip(dst.as_chunks_mut::<32>().0)
                {
                    let lo =
                        _mm256_packs_epi32(quantize_pair(p, 510.), quantize_pair(&p[2..], 510.));
                    let hi = _mm256_packs_epi32(
                        quantize_pair(&p[4..], 510.),
                        quantize_pair(&p[6..], 510.),
                    );
                    let v = _mm256_permutevar8x32_epi32(_mm256_packus_epi16(lo, hi), order);
                    _mm256_storeu_si256(d.as_mut_ptr().cast(), v);
                }
            }
            Format::Argb16 => {
                for (p, d) in src
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(dst.as_chunks_mut::<32>().0)
                {
                    let v = _mm256_packus_epi32(
                        quantize_pair(p, 65536.),
                        quantize_pair(&p[2..], 65536.),
                    );
                    _mm256_storeu_si256(d.as_mut_ptr().cast(), _mm256_permute4x64_epi64::<0xd8>(v));
                }
            }
            Format::ArgbFloat => {
                for (p, d) in src
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .zip(dst.as_chunks_mut::<32>().0)
                {
                    let v = _mm256_loadu_ps(p.as_ptr().cast());
                    _mm256_storeu_ps(d.as_mut_ptr().cast(), _mm256_permute_ps::<ARGB>(v));
                }
            }
        }
    }
    encode_sse2(format, &src[n..], &mut dst[n * bpp..]);
}
