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

/// Always check in after processing. Cleanup must never replace a render error.
pub fn with_checkin<T, E>(
    process: impl FnOnce() -> Result<T, E>,
    checkin: impl FnOnce() -> Result<(), E>,
) -> Result<T, E> {
    let result = process();
    let cleanup = checkin();
    match result {
        Err(error) => Err(error),
        Ok(value) => cleanup.map(|()| value),
    }
}
