use glitchtrace::frame::*;
use std::cell::Cell;

#[test]
fn roi_and_negative_origins_map_to_full_canvas() {
    let size = [10, 8];
    assert_eq!(source_index(size, [-4, -3], [-1, 1], 0, 0), Some(43));
    assert_eq!(source_index(size, [-4, -3], [-1, 1], 2, 1), Some(55));
    assert_eq!(source_index(size, [-4, -3], [-5, 0], 0, 0), None);
    assert_eq!(source_index(size, [-4, -3], [6, 0], 0, 0), None);
    assert_eq!(source_index(size, [-4, -3], [0, 5], 0, 0), None);
    assert_eq!(source_index(size, [0, 0], [0, 0], usize::MAX, 0), None);
    assert_eq!(
        source_index(size, [0, 0], [1, 0], i64::MAX as usize, 0),
        None
    );
}

#[test]
fn tiles_reconstruct_the_same_full_image() {
    let size = [7, 5];
    let source: Vec<_> = (0..35).collect();
    let mut reconstructed = vec![0; 35];
    for (x0, y0, w, h) in [(0, 0, 3, 2), (3, 0, 4, 2), (0, 2, 7, 3)] {
        for y in 0..h {
            for x in 0..w {
                let i = source_index(size, [-2, -1], [x0 - 2, y0 - 1], x, y).unwrap();
                reconstructed[i] = source[i];
            }
        }
    }
    assert_eq!(source, reconstructed);
}

#[test]
fn checkin_runs_on_success_failure_and_cancel_preserving_original_error() {
    for primary in [Ok(42), Err("render"), Err("cancelled")] {
        for cleanup in [Ok(()), Err("checkin")] {
            let called = Cell::new(false);
            let result = with_checkin(
                || primary,
                || {
                    called.set(true);
                    cleanup
                },
            );
            assert!(called.get());
            let expected = match primary {
                Err(e) => Err(e),
                Ok(v) => cleanup.map(|()| v),
            };
            assert_eq!(result, expected);
        }
    }
}

#[test]
fn overlap_rect_matches_source_index_for_every_pixel_and_boundary() {
    for canvas_size in [[0, 5], [5, 0], [10, 8], [1, 1]] {
        for canvas_origin in [[-4, -3], [0, 0], [3, -2]] {
            for world_size in [[0, 4], [4, 0], [6, 5], [14, 10]] {
                for world_origin in [[-8, -7], [-4, -3], [-1, 1], [5, 4], [20, 20]] {
                    let ov = overlap_rect(canvas_size, canvas_origin, world_size, world_origin);
                    for wy in 0..world_size[1] {
                        for wx in 0..world_size[0] {
                            let expected =
                                source_index(canvas_size, canvas_origin, world_origin, wx, wy);
                            let actual = ov.and_then(|o| {
                                (wx >= o.world_x
                                    && wx < o.world_x + o.width
                                    && wy >= o.world_y
                                    && wy < o.world_y + o.height)
                                    .then(|| {
                                        (o.canvas_y + (wy - o.world_y)) * canvas_size[0]
                                            + (o.canvas_x + (wx - o.world_x))
                                    })
                            });
                            assert_eq!(
                                actual, expected,
                                "canvas={canvas_size:?}@{canvas_origin:?} world={world_size:?}@{world_origin:?} pixel=({wx},{wy})"
                            );
                        }
                    }
                }
            }
        }
    }
    assert_eq!(
        overlap_rect([10, 10], [i32::MIN, 0], [10, 10], [i32::MAX, 0]),
        None
    );
    assert_eq!(
        overlap_rect([usize::MAX, 10], [0, 0], [10, 10], [0, 0]),
        None
    );
}

#[test]
fn checkin_runs_when_processing_panics() {
    let called = Cell::new(false);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        with_checkin(
            || -> Result<(), &'static str> { panic!("simulated render panic") },
            || {
                called.set(true);
                Ok(())
            },
        )
    }));
    assert!(outcome.is_err());
    assert!(called.get(), "checkin must still run while unwinding");
}

#[test]
fn checked_world_layout_rejects_negative_null_undersized_and_overflowing_worlds() {
    // Valid 8bpc (4B), 16bpc (8B), and 32fpc (16B) positive and negative strides.
    assert_eq!(
        checked_world_layout(16, 8, 64, 4, false),
        Some(WorldLayout {
            width: 16,
            height: 8,
            stride: 64
        })
    );
    assert_eq!(
        checked_world_layout(16, 8, -128, 8, false),
        Some(WorldLayout {
            width: 16,
            height: 8,
            stride: -128
        })
    );
    assert_eq!(
        checked_world_layout(16, 8, 256, 16, false),
        Some(WorldLayout {
            width: 16,
            height: 8,
            stride: 256
        })
    );
    // Empty world (0 width or 0 height) is normalized to empty layout even with null data.
    assert_eq!(
        checked_world_layout(0, 8, 0, 4, true),
        Some(WorldLayout {
            width: 0,
            height: 0,
            stride: 0
        })
    );
    // Negative C dimensions must be rejected instead of wrapping to huge usize.
    assert_eq!(checked_world_layout(-1, 8, 64, 4, false), None);
    assert_eq!(checked_world_layout(8, -1, 64, 4, false), None);
    assert_eq!(checked_world_layout(i32::MIN, 1, 64, 4, false), None);
    // Non-empty world with null data or zero/undersized stride must be rejected.
    assert_eq!(checked_world_layout(8, 8, 32, 4, true), None);
    assert_eq!(checked_world_layout(8, 8, 0, 4, false), None);
    assert_eq!(checked_world_layout(8, 8, 31, 4, false), None);
    assert_eq!(checked_world_layout(8, 8, -31, 4, false), None);
    assert_eq!(checked_world_layout(8, 8, 32, 0, false), None);
    // Overflowing total byte span or row byte offset must be rejected.
    assert_eq!(checked_world_layout(16, 8, isize::MAX, 4, false), None);
    assert_eq!(checked_world_layout(16, 8, isize::MIN, 4, false), None);
    assert_eq!(row_byte_offset(3, 64), Some(192));
    assert_eq!(row_byte_offset(3, -64), Some(-192));
    assert_eq!(row_byte_offset(usize::MAX, 4), None);
    assert_eq!(row_byte_offset(2, isize::MAX), None);
}
