//! Shared CPU world adapter. No Rust slice spans native padding, multiple
//! scanlines, or uninitialized output. No host pointer is sent to Rayon.
use crate::core::Pixel;
use crate::frame::{Bounds, checked_world_layout};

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
    /// The checkout must remain valid through each poll, with initialized,
    /// readable ARGB pixels in the valid rectangle, disjoint from dst. Data
    /// points at logical row zero even for a negative stride.
    pub(crate) unsafe fn read_into<E>(
        &self,
        valid: Bounds,
        canvas: Bounds,
        dst: &mut [Pixel],
        mut poll: impl FnMut() -> Result<(), E>,
    ) -> Result<(), E> {
        let area = self.bounds.intersection(valid).intersection(canvas);
        if area.is_empty() {
            return Ok(());
        }
        let width = (area.right - area.left) as usize;
        let pitch = (i64::from(canvas.right) - i64::from(canvas.left)) as usize;
        for (row, y) in (area.top..area.bottom).enumerate() {
            if row % 16 == 0 {
                poll()?;
            }
            let start = (i64::from(y) - i64::from(canvas.top)) as usize * pitch
                + (i64::from(area.left) - i64::from(canvas.left)) as usize;
            let out = &mut dst[start..start + width];
            // SAFETY: clipped initialized row only. u8 has no alignment requirement.
            let bytes = unsafe {
                std::slice::from_raw_parts(self.address(area.left, y), width * self.format.bytes())
            };
            match self.format {
                // Match the exact picker normalization. Multiplication by
                // a rounded reciprocal rejects some colors at threshold zero.
                Format::Argb8 => decode::<1>(bytes, out, |[v]| v as f32 / 255.),
                Format::Argb16 => {
                    decode::<2>(bytes, out, |v| u16::from_ne_bytes(v) as f32 * (1. / 32768.))
                }
                Format::ArgbFloat => decode::<4>(bytes, out, f32::from_ne_bytes),
            }
        }
        Ok(())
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
            // writable row. No references to uninitialized bytes are formed.
            unsafe {
                if skip != 0 {
                    ptr.write_bytes(0, skip);
                }
                if end < len {
                    ptr.add(end).write_bytes(0, len - end);
                }
                let dst = ptr.add(skip);
                match self.format {
                    Format::Argb8 => {
                        encode(dst, pixels, |v| (v.clamp(0., 1.) * 255.).round() as u8)
                    }
                    Format::Argb16 => {
                        encode(dst, pixels, |v| (v.clamp(0., 1.) * 32768.).round() as u16)
                    }
                    Format::ArgbFloat => encode(dst, pixels, |v| v),
                }
            }
        }
        Ok(())
    }
}

#[inline]
fn decode<const N: usize>(bytes: &[u8], dst: &mut [Pixel], component: impl Fn([u8; N]) -> f32) {
    let (channels, _) = bytes.as_chunks::<N>();
    let (pixels, _) = channels.as_chunks::<4>();
    debug_assert_eq!(pixels.len(), dst.len());
    for (out, &[a, r, g, b]) in dst.iter_mut().zip(pixels) {
        *out = [component(r), component(g), component(b), component(a)];
    }
}

// SAFETY: caller ensures room for pixels.len() native [T; 4] in this row.
// Only instantiated for the SDK channel types u8, u16 and f32.
#[inline]
unsafe fn encode<T: Copy>(dst: *mut u8, pixels: &[Pixel], component: impl Fn(f32) -> T) {
    for (x, &[r, g, b, a]) in pixels.iter().enumerate() {
        let argb = [component(a), component(r), component(g), component(b)];
        unsafe { dst.cast::<[T; 4]>().add(x).write_unaligned(argb) };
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
