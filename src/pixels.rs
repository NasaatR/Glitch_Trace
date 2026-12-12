//! Shared CPU world adapter. Slices cover a single clipped span. Native
//! output is write-only MaybeUninit storage. No host pointer goes to Rayon.
use crate::core::Pixel;
use crate::frame::{Bounds, checked_world_layout};
use std::mem::MaybeUninit;

#[cfg(target_arch = "x86_64")]
mod x86;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i16)]
pub(crate) enum Format {
    Argb8 = 8,
    Argb16 = 16,
    ArgbFloat = 32,
}
impl Format {
    pub(crate) fn from_depth(depth: i16) -> Option<Self> {
        match depth {
            8 => Some(Self::Argb8),
            16 => Some(Self::Argb16),
            32 => Some(Self::ArgbFloat),
            _ => None,
        }
    }
    fn bytes(self) -> usize {
        self as usize / 2
    }
}

/// Addresses may be unaligned, including the first pixel of a subworld.
/// The checked metadata does not by itself establish pointer validity.
pub(crate) struct World {
    data: *mut u8,
    stride: isize,
    format: Format,
    bounds: Bounds,
}
impl World {
    pub(crate) fn new(
        data: *mut u8,
        width: i32,
        height: i32,
        stride: isize,
        origin: [i32; 2],
        format: Format,
    ) -> Option<Self> {
        checked_world_layout(width, height, stride, format.bytes(), data.is_null())?;
        let bounds = Bounds::from_size(origin, width, height)?;
        Some(Self {
            data,
            stride,
            bounds,
            format,
        })
    }

    pub(crate) fn bounds(&self) -> Bounds {
        self.bounds
    }

    // Only called inside a nonempty intersection. The validated absolute stride
    // covers the row, and height * abs(stride) fits in isize.
    fn address(&self, x: i32, y: i32) -> *mut u8 {
        debug_assert!((self.bounds.left..self.bounds.right).contains(&x));
        debug_assert!((self.bounds.top..self.bounds.bottom).contains(&y));
        self.data
            .wrapping_offset((y - self.bounds.top) as isize * self.stride)
            .wrapping_add((x - self.bounds.left) as usize * self.format.bytes())
    }

    /// # Safety
    /// The host grants exclusive writable access to the requested pixels for
    /// the duration of this call. Data must remain valid across poll calls.
    pub(crate) unsafe fn write_from<E>(
        &mut self,
        request: Bounds,
        canvas: Bounds,
        src: &[Pixel],
        mut poll: impl FnMut() -> Result<(), E>,
    ) -> Result<(), E> {
        let area = self.bounds.intersection(request);
        let visible = area.intersection(canvas);
        let pitch = (i64::from(canvas.right) - i64::from(canvas.left)) as usize;
        let bpp = self.format.bytes();
        for (row, y) in (area.top..area.bottom).enumerate() {
            if row % 16 == 0 {
                poll()?;
            }
            let ptr = self.address(area.left, y);
            let len = (area.right - area.left) as usize * bpp;
            if !(visible.top..visible.bottom).contains(&y) {
                // SAFETY: this is exactly the requested part of a validated row.
                unsafe { ptr.write_bytes(0, len) };
                continue;
            }
            let width = (visible.right - visible.left) as usize;
            let start = (i64::from(y) - i64::from(canvas.top)) as usize * pitch
                + (i64::from(visible.left) - i64::from(canvas.left)) as usize;
            let pixels = &src[start..start + width];
            let skip = (visible.left - area.left) as usize * bpp;
            let end = skip + width * bpp;
            // SAFETY: disjoint prefix, visible pixels and suffix in this one
            // writable row. Output remains write-only throughout.
            unsafe {
                if skip != 0 {
                    ptr.write_bytes(0, skip);
                }
                if end < len {
                    ptr.add(end).write_bytes(0, len - end);
                }
                let dst = std::slice::from_raw_parts_mut(
                    ptr.add(skip).cast::<MaybeUninit<u8>>(),
                    width * bpp,
                );
                encode_row(self.format, pixels, dst);
            }
        }
        Ok(())
    }
}

/// Decode straight into a private, reusable allocation. The destination stays
/// empty if allocation or polling fails. A checkout can be smaller than its
/// planned valid rect, even if the plan originally spanned the whole canvas.
///
/// # Safety
/// The caller owns a live checkout through all polls. Only the intersection
/// of world, valid and canvas must be readable, initialized and disjoint from
/// dst. Data points to logical row zero even for negative strides.
pub(crate) unsafe fn read_canvas<E>(
    world: Option<&World>,
    valid: Bounds,
    canvas: Bounds,
    dst: &mut Vec<Pixel>,
    allocation_error: impl Fn() -> E,
    mut poll: impl FnMut() -> Result<(), E>,
) -> Result<[usize; 2], E> {
    dst.clear();
    let [w, h] = canvas.dimensions().ok_or_else(&allocation_error)?;
    let count = w * h;
    if count == 0 {
        return Ok([w, h]);
    }
    // Avoid copying stale bytes during growth or holding an unusually large
    // history allocation throughout a much smaller current-frame render.
    if dst.capacity() < count || dst.capacity() / 4 > count {
        *dst = Vec::new();
    }
    dst.try_reserve_exact(count)
        .map_err(|_| allocation_error())?;
    let area = world.map_or_else(Bounds::default, |src| {
        src.bounds.intersection(valid).intersection(canvas)
    });
    let rows = dst.spare_capacity_mut()[..count].chunks_exact_mut(w);
    let zero = MaybeUninit::new([0.; 4]);
    for (n, row) in rows.enumerate() {
        if n % 16 == 0 {
            poll()?;
        }
        let y = canvas.top + n as i32;
        let Some(src) = world.filter(|_| (area.top..area.bottom).contains(&y)) else {
            row.fill(zero);
            continue;
        };
        let left = (area.left - canvas.left) as usize;
        let width = (area.right - area.left) as usize;
        let (prefix, rest) = row.split_at_mut(left);
        let (visible, suffix) = rest.split_at_mut(width);
        prefix.fill(zero);
        suffix.fill(zero);
        // SAFETY: exactly one clipped, initialized span. Never include padding.
        let bytes = unsafe {
            std::slice::from_raw_parts(src.address(area.left, y), width * src.format.bytes())
        };
        decode_row(src.format, bytes, visible);
    }
    // SAFETY: dimensions() checked the product. Every complete row was either
    // cleared or partitioned into two cleared margins and a fully decoded span.
    // Early return/unwind above cannot publish any uninitialized Pixel.
    unsafe { dst.set_len(count) };
    Ok([w, h])
}

// Dispatch at row granularity. SIMD and scalar kernels consume exact spans,
// including any short tail. No reference is formed to an unwritten Pixel.
fn decode_row(format: Format, bytes: &[u8], dst: &mut [MaybeUninit<Pixel>]) {
    assert_eq!(bytes.len(), dst.len() * format.bytes());
    #[cfg(target_arch = "x86_64")]
    {
        if dst.len() >= 2 && is_x86_feature_detected!("avx2") {
            // SAFETY: CPU and OS support AVX2 and the lengths agree.
            return unsafe { x86::decode_avx2(format, bytes, dst) };
        }
        x86::decode_sse2(format, bytes, dst);
    }
    #[cfg(not(target_arch = "x86_64"))]
    decode_scalar(format, bytes, dst);
}

fn encode_row(format: Format, pixels: &[Pixel], dst: &mut [MaybeUninit<u8>]) {
    assert_eq!(dst.len(), pixels.len() * format.bytes());
    #[cfg(target_arch = "x86_64")]
    {
        if pixels.len() >= 2 && is_x86_feature_detected!("avx2") {
            // SAFETY: as for decode_row. dst refers only to the visible span.
            return unsafe { x86::encode_avx2(format, pixels, dst) };
        }
        x86::encode_sse2(format, pixels, dst);
    }
    #[cfg(not(target_arch = "x86_64"))]
    encode_scalar(format, pixels, dst);
}

#[inline]
fn decode_scalar(format: Format, bytes: &[u8], dst: &mut [MaybeUninit<Pixel>]) {
    #[inline]
    fn decode<const N: usize>(
        bytes: &[u8],
        dst: &mut [MaybeUninit<Pixel>],
        component: impl Fn([u8; N]) -> f32,
    ) {
        let (channels, _) = bytes.as_chunks::<N>();
        let (pixels, _) = channels.as_chunks::<4>();
        assert_eq!(pixels.len(), dst.len());
        for (out, &[a, r, g, b]) in dst.iter_mut().zip(pixels) {
            out.write([component(r), component(g), component(b), component(a)]);
        }
    }
    match format {
        Format::Argb8 => decode(bytes, dst, |[v]| v as f32 / 255.),
        Format::Argb16 => decode(bytes, dst, |v| u16::from_ne_bytes(v) as f32 * (1. / 32768.)),
        Format::ArgbFloat => decode(bytes, dst, f32::from_ne_bytes),
    }
}

#[inline]
fn encode_scalar(format: Format, pixels: &[Pixel], dst: &mut [MaybeUninit<u8>]) {
    #[inline]
    fn encode<const N: usize>(
        pixels: &[Pixel],
        dst: &mut [MaybeUninit<u8>],
        component: impl Fn(f32) -> [u8; N],
    ) {
        let (channels, _) = dst.as_chunks_mut::<N>();
        let (out, _) = channels.as_chunks_mut::<4>();
        assert_eq!(out.len(), pixels.len());
        for (d, &[r, g, b, a]) in out.iter_mut().zip(pixels) {
            *d = [a, r, g, b].map(|v| component(v).map(MaybeUninit::new));
        }
    }
    match format {
        Format::Argb8 => encode(pixels, dst, |v| [(v.clamp(0., 1.) * 255.).round() as u8]),
        Format::Argb16 => encode(pixels, dst, |v| {
            ((v.clamp(0., 1.) * 32768.).round() as u16).to_ne_bytes()
        }),
        Format::ArgbFloat => encode(pixels, dst, f32::to_ne_bytes),
    }
}

#[cfg(test)]
mod tests;

/// Only checked geometry and IDs survive PreRender. A zero-sized probe is
/// independent of the output tile. Current and temporal inputs each reserve
/// two unique IDs. Only the second may be used for a pixel checkout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InputPlan {
    pub id: u32,
    pub canvas: Bounds,
    pub valid: Bounds,
    pub expected: Option<Format>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum PlanError<E> {
    Slot,
    Dimensions,
    Host(E),
}

pub(crate) fn plan_input<E>(
    slot: usize,
    base: Bounds,
    request: Bounds,
    depth: Format,
    mut query: impl FnMut(i32, Bounds) -> Result<Bounds, E>,
) -> Result<InputPlan, PlanError<E>> {
    let (probe, id) = crate::frame::checkout_ids(slot).ok_or(PlanError::Slot)?;
    let canvas = base.union(query(probe, Bounds::default()).map_err(PlanError::Host)?);
    let valid = if canvas.is_empty() || (slot == 0 && canvas.intersection(request).is_empty()) {
        Bounds::default()
    } else {
        canvas.dimensions().ok_or(PlanError::Dimensions)?;
        canvas.intersection(query(id, canvas).map_err(PlanError::Host)?)
    };
    Ok(InputPlan {
        id: id as u32,
        canvas,
        valid,
        expected: Some(depth),
    })
}

#[cfg(test)]
mod bench;
