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

/// Half-open rectangles in rendered layer coordinates. Empty rectangles are
/// canonicalized so an empty union cannot pull a translated layer back to (0,0).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    pub fn from_size([left, top]: [i32; 2], width: i32, height: i32) -> Option<Self> {
        if width < 0 || height < 0 {
            return None;
        }
        if width == 0 || height == 0 {
            return Some(Self::default());
        }
        Some(Self {
            left,
            top,
            right: left.checked_add(width)?,
            bottom: top.checked_add(height)?,
        })
    }
    pub fn is_empty(self) -> bool {
        self.left >= self.right || self.top >= self.bottom
    }
    pub fn intersection(self, other: Self) -> Self {
        let r = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        if r.is_empty() { Self::default() } else { r }
    }
    pub fn union(self, other: Self) -> Self {
        if other.is_empty() {
            return self;
        }
        if self.is_empty() {
            return other;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
    /// Native world dimensions and Rust allocation bounds must both fit.
    pub fn dimensions(self) -> Option<[usize; 2]> {
        if self.is_empty() {
            return Some([0, 0]);
        }
        let w = self.right.checked_sub(self.left)? as usize;
        let h = self.bottom.checked_sub(self.top)? as usize;
        std::alloc::Layout::array::<crate::core::Pixel>(w.checked_mul(h)?).ok()?;
        Some([w, h])
    }
}

/// Do the ceiling in integer arithmetic before converting scale to float.
/// A rounded-up f32 product can add a spurious column and shift edge sampling.
pub fn preview_axis(length: i32, numerator: i32, denominator: u32) -> Option<(i32, f32)> {
    let n = u32::try_from(numerator).ok()?;
    if length < 0 || n == 0 || n > denominator {
        return None;
    }
    let pixels = (length as u64 * u64::from(n)).div_ceil(u64::from(denominator));
    Some((i32::try_from(pixels).ok()?, n as f32 / denominator as f32))
}

/// Slot zero is the current frame. The first ID probes bounds only.
pub fn checkout_ids(slot: usize) -> Option<(i32, i32)> {
    if slot > crate::temporal::MAX_HISTORY {
        return None;
    }
    let bounds = 1 + 2 * slot as i32;
    Some((bounds, bounds + 1))
}
