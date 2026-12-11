//! Host-independent buffer coordinates and checkout error precedence.
//! Origins are rendered-pixel coordinates, as in SmartFX EffectWorlds.

/// Locate an output pixel in a source canvas, including negative origins.
pub fn source_index(
    size: [usize; 2],
    source_origin: [i32; 2],
    output_origin: [i32; 2],
    x: usize,
    y: usize,
) -> Option<usize> {
    let sx = i64::try_from(x)
        .ok()?
        .checked_add(i64::from(output_origin[0]))?
        .checked_sub(i64::from(source_origin[0]))?;
    let sy = i64::try_from(y)
        .ok()?
        .checked_add(i64::from(output_origin[1]))?
        .checked_sub(i64::from(source_origin[1]))?;
    let sx = usize::try_from(sx).ok()?;
    let sy = usize::try_from(sy).ok()?;
    if sx >= size[0] || sy >= size[1] {
        return None;
    }
    sy.checked_mul(size[0])?.checked_add(sx)
}

/// Clipped overlap between a host world and the full analysis canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overlap {
    pub world_x: usize,
    pub world_y: usize,
    pub canvas_x: usize,
    pub canvas_y: usize,
    pub width: usize,
    pub height: usize,
}

/// Exact clipped rectangle where `world` overlaps `canvas`.
/// Matches `source_index(canvas_size, canvas_origin, world_origin, wx, wy)` for every pixel.
pub fn overlap_rect(
    canvas_size: [usize; 2],
    canvas_origin: [i32; 2],
    world_size: [usize; 2],
    world_origin: [i32; 2],
) -> Option<Overlap> {
    fn axis(
        canvas_len: usize,
        canvas_origin: i32,
        world_len: usize,
        world_origin: i32,
    ) -> Option<(usize, usize, usize)> {
        if canvas_len == 0 || world_len == 0 {
            return None;
        }
        let c0 = i64::from(canvas_origin);
        let c1 = c0.checked_add(i64::try_from(canvas_len).ok()?)?;
        let w0 = i64::from(world_origin);
        let w1 = w0.checked_add(i64::try_from(world_len).ok()?)?;
        let lo = c0.max(w0);
        let hi = c1.min(w1);
        if lo >= hi {
            return None;
        }
        Some((
            usize::try_from(lo - w0).ok()?,
            usize::try_from(lo - c0).ok()?,
            usize::try_from(hi - lo).ok()?,
        ))
    }
    let (world_x, canvas_x, width) = axis(
        canvas_size[0],
        canvas_origin[0],
        world_size[0],
        world_origin[0],
    )?;
    let (world_y, canvas_y, height) = axis(
        canvas_size[1],
        canvas_origin[1],
        world_size[1],
        world_origin[1],
    )?;
    Some(Overlap {
        world_x,
        world_y,
        canvas_x,
        canvas_y,
        width,
        height,
    })
}

/// Validated native EffectWorld dimensions and signed row stride.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldLayout {
    pub width: usize,
    pub height: usize,
    pub stride: isize,
}

/// Validate signed C dimensions and byte stride before raw pointer arithmetic.
/// Rejects negative dimensions, null data pointers on non-empty worlds,
/// undersized strides, and row offsets that could overflow `isize`.
pub fn checked_world_layout(
    raw_width: i32,
    raw_height: i32,
    stride: isize,
    bpp: usize,
    data_is_null: bool,
) -> Option<WorldLayout> {
    if raw_width < 0 || raw_height < 0 || bpp == 0 {
        return None;
    }
    let width = raw_width as usize;
    let height = raw_height as usize;
    if width == 0 || height == 0 {
        return Some(WorldLayout {
            width: 0,
            height: 0,
            stride: 0,
        });
    }
    if data_is_null || stride == 0 {
        return None;
    }
    let row_min = width.checked_mul(bpp)?;
    let abs_stride = stride.unsigned_abs();
    if abs_stride < row_min {
        return None;
    }
    let total_bytes = height.checked_mul(abs_stride)?;
    if total_bytes > isize::MAX as usize {
        return None;
    }
    let last_row = isize::try_from(height - 1).ok()?;
    last_row.checked_mul(stride)?;
    Some(WorldLayout {
        width,
        height,
        stride,
    })
}

/// Checked signed byte offset for row `y` with `stride`.
pub fn row_byte_offset(y: usize, stride: isize) -> Option<isize> {
    isize::try_from(y).ok()?.checked_mul(stride)
}

/// Always check in after processing, including across panics during unwinding.
/// Cleanup must never replace a primary render error.
pub fn with_checkin<T, E>(
    process: impl FnOnce() -> Result<T, E>,
    checkin: impl FnOnce() -> Result<(), E>,
) -> Result<T, E> {
    struct Guard<F: FnOnce() -> Result<(), E>, E>(Option<F>);
    impl<F: FnOnce() -> Result<(), E>, E> Drop for Guard<F, E> {
        fn drop(&mut self) {
            if let Some(f) = self.0.take() {
                let _ = f();
            }
        }
    }
    let mut guard = Guard(Some(checkin));
    let result = process();
    let cleanup = guard.0.take().map_or(Ok(()), |f| f());
    match result {
        Err(error) => Err(error),
        Ok(value) => cleanup.map(|()| value),
    }
}
