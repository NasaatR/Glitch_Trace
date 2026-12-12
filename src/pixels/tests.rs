use super::*;
use proptest::prelude::*;

#[test]
fn rejects_bad_depth_and_layout_before_access() {
    for invalid in [-1, 0, 1, 10, 15, 24, 64] {
        assert!(Format::from_depth(invalid).is_none());
    }
    let mut scratch = [0u8; 128];
    let ptr = scratch.as_mut_ptr();
    for depth in [8, 16, 32] {
        let f = Format::from_depth(depth).unwrap();
        let stride = 4 * f.bytes() as isize;
        assert!(World::new(ptr, 4, 2, stride - 1, [0; 2], f).is_none());
        assert!(World::new(ptr, 4, 2, 1 - stride, [0; 2], f).is_none());
        assert!(World::new(ptr, 4, 2, stride, [i32::MAX, 1], f).is_none());
        assert!(World::new(std::ptr::null_mut(), 4, 2, stride, [0; 2], f).is_none());
        let mut empty = World::new(std::ptr::null_mut(), 4, 0, 0, [0; 2], f).unwrap();
        let r = Bounds::from_size([0; 2], 4, 2).unwrap();
        // SAFETY: zero-height world has no dereferenceable bytes.
        unsafe {
            empty
                .read_into(r, r, &mut [], || -> Result<(), ()> { panic!() })
                .unwrap();
            empty
                .write_from(r, r, &[], || -> Result<(), ()> { panic!() })
                .unwrap();
        }
    }
}

#[test]
fn native_argb_order_rounding_and_hdr_are_explicit() {
    let source = [[-0.5, 0.5, 4.25, 0.25], [2., -3., 1., 0.]];
    let mut bytes = [0u8; 32];
    let r = Bounds::from_size([0; 2], 2, 1).unwrap();
    for format in [Format::Argb8, Format::Argb16, Format::ArgbFloat] {
        let mut world = World::new(bytes.as_mut_ptr(), 2, 1, 32, [0; 2], format).unwrap();
        // SAFETY: aligned or unaligned writes fit this private buffer.
        unsafe { world.write_from(r, r, &source, || Ok::<_, ()>(())).unwrap() };
        match format {
            Format::Argb8 => assert_eq!(&bytes[..8], &[64, 0, 128, 255, 0, 255, 0, 255]),
            Format::Argb16 => assert_eq!(
                &bytes[..16],
                &[8192u16, 0, 16384, 32768, 0, 32768, 0, 32768]
                    .map(u16::to_ne_bytes)
                    .concat()
            ),
            Format::ArgbFloat => assert_eq!(
                &bytes[..],
                &[0.25f32, -0.5, 0.5, 4.25, 0., 2., -3., 1.]
                    .map(f32::to_ne_bytes)
                    .concat()
            ),
        }
    }
}

#[test]
fn entire_integer_range_roundtrips_with_ae_white() {
    for (f, max) in [(Format::Argb8, 255u16), (Format::Argb16, 32768)] {
        let mut bytes = Vec::new();
        for n in 0..=max {
            for c in [max, n, max - n, n / 2] {
                bytes.extend_from_slice(&c.to_ne_bytes()[..f.bytes() / 4]);
            }
        }
        let original = bytes.clone();
        let world = World::new(
            bytes.as_mut_ptr(),
            i32::from(max) + 1,
            1,
            bytes.len() as isize,
            [-3, 5],
            f,
        )
        .unwrap();
        let r = world.bounds();
        let mut pixels = vec![[0.; 4]; max as usize + 1];
        // SAFETY: initialized full row, no access to bytes during IO.
        unsafe {
            world
                .read_into(r, r, &mut pixels, || Ok::<_, ()>(()))
                .unwrap()
        }
        assert_eq!(pixels[max as usize][0], 1.);
        assert_eq!(pixels[0][1], 1.);
        bytes.fill(0);
        // Recreate the pointer after mutating the allocation through its owner.
        let mut world = World::new(
            bytes.as_mut_ptr(),
            i32::from(max) + 1,
            1,
            bytes.len() as isize,
            [-3, 5],
            f,
        )
        .unwrap();
        unsafe { world.write_from(r, r, &pixels, || Ok::<_, ()>(())).unwrap() }
        assert_eq!(original, bytes);
    }
}

#[test]
fn polling_can_stop_before_the_first_or_a_later_row() {
    for stop in 1..=3 {
        let mut memory = [0xabu8; 132];
        let mut world = World::new(memory.as_mut_ptr(), 1, 33, 4, [12, -9], Format::Argb8).unwrap();
        let r = world.bounds();
        let mut count = 0;
        // SAFETY: exclusive writable allocation for 33 rows of one pixel.
        let result = unsafe {
            world.write_from(r, r, &[[1.; 4]; 33], || {
                count += 1;
                if count == stop { Err("abort") } else { Ok(()) }
            })
        };
        assert_eq!(result, Err("abort"));
        let untouched = 4 * 16 * (stop - 1);
        assert!(memory[..untouched].iter().all(|&b| b == 255));
        assert!(memory[untouched..].iter().all(|&b| b == 0xab));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(384))]
    #[test]
    fn clipped_unaligned_signed_worlds_match_independent_per_pixel_oracle(
        w in 1usize..28, h in 1usize..19, ox in -18i32..18, oy in -12i32..12,
        left in -14i32..15, top in -10i32..11, rw in 0i32..35, rh in 0i32..26,
        pad in 0usize..19, reverse in any::<bool>(), mode in 0usize..3,
    ) {
        let f = [Format::Argb8, Format::Argb16, Format::ArgbFloat][mode];
        let bpp = f.bytes();
        let stride = w*bpp + pad;
        let mut memory = vec![0xabu8; 3 + stride*h + 11];
        let row = |y| 3 + (if reverse { h-1-y } else { y })*stride;
        let mut world = World::new(memory.as_mut_ptr().wrapping_add(row(0)), w as i32, h as i32,
            if reverse { -(stride as isize) } else { stride as isize }, [ox, oy], f).unwrap();
        let request = Bounds::from_size([left,top], rw,rh).unwrap();
        let canvas = Bounds::from_size([-6,-5], 19, 13).unwrap();
        let src: Vec<_> = (0..247).map(|k| [(k%2) as f32, ((k/2)%2) as f32, 0., 1.]).collect();
        let mut decoded = vec![[-9.; 4]; 247];
        // SAFETY: row zero accounts for sign. Each row, pad and both guards
        // live in the same allocation. Both Rust pixel arrays are disjoint.
        unsafe {
            world.write_from(request, canvas, &src, || Ok::<_, ()>(())).unwrap();
            world.read_into(request, canvas, &mut decoded, || Ok::<_, ()>(())).unwrap();
        }
        let mut expected = vec![0xabu8; memory.len()];
        let mut expected_pixels = vec![[-9.; 4]; 247];
        for y in 0..h {
            for x in 0..w {
                let (lx,ly) = (ox+x as i32,oy+y as i32);
                if lx < left || lx >= left+rw || ly < top || ly >= top+rh { continue; }
                let at = row(y) + x*bpp;
                let [r,g,b,a] = if (-6..13).contains(&lx) && (-5..8).contains(&ly) {
                    let idx = ((ly+5)*19+lx+6) as usize;
                    expected_pixels[idx] = src[idx];
                    src[idx]
                } else { [0.;4] };
                let bytes = match f {
                    Format::Argb8 => [a,r,g,b].map(|v| (v*255.) as u8).to_vec(),
                    Format::Argb16 => [a,r,g,b].map(|v| ((v*32768.) as u16).to_ne_bytes()).concat(),
                    Format::ArgbFloat => [a,r,g,b].map(f32::to_ne_bytes).concat(),
                };
                expected[at..at+bpp].copy_from_slice(&bytes);
            }
        }
        prop_assert_eq!(memory, expected);
        prop_assert_eq!(decoded, expected_pixels);
    }
}

#[test]
fn bounds_only_and_missed_tiles_stop_before_expensive_or_temporal_work() {
    let base = Bounds::from_size([0, 0], 101, 57).unwrap();
    let upstream = Bounds::from_size([-3, 5], 30, 60).unwrap();
    for req in [
        Bounds::default(),
        Bounds::from_size([101, 0], 1, 1).unwrap(),
    ] {
        let mut calls = vec![];
        let p = plan_input(0, base, req, Format::Argb8, |id, rect| {
            calls.push((id, rect));
            Ok::<_, ()>(upstream)
        })
        .unwrap();
        assert_eq!(calls, [(1, Bounds::default())]);
        assert_eq!(p.canvas, Bounds::from_size([-3, 0], 104, 65).unwrap());
        assert!(p.valid.is_empty());
    }
}

#[test]
fn one_requested_pixel_needs_global_input_and_clips_the_result_to_its_canvas() {
    let base = Bounds::from_size([0, 0], 77, 29).unwrap();
    let smaller = Bounds::from_size([-9, 2], 36, 8).unwrap();
    let larger = Bounds::from_size([-22, 1], 40, 8).unwrap();
    let canvas = Bounds::from_size([-9, 0], 86, 29).unwrap();
    let req = Bounds::from_size([-1, 3], 1, 1).unwrap();
    let mut ids = std::collections::BTreeSet::new();
    for slot in 0..=crate::temporal::MAX_HISTORY {
        let p = plan_input(slot, base, req, Format::ArgbFloat, |id, rect| {
            assert!(id > 0 && ids.insert(id));
            if rect.is_empty() {
                Ok::<_, ()>(smaller)
            } else {
                assert_eq!(rect, canvas);
                Ok(larger)
            }
        })
        .unwrap();
        assert_eq!(p.expected, Some(Format::ArgbFloat));
        assert_eq!(p.canvas, canvas);
        assert_eq!(p.valid, Bounds::from_size([-9, 1], 27, 8).unwrap());
        assert_eq!(p.id as i32, *ids.last().unwrap());
    }
    assert_eq!(ids.len(), 34);
    let far = Bounds::from_size([300, 300], 4, 4).unwrap();
    let prev = plan_input(1, Bounds::default(), req, Format::Argb8, |_, _| {
        Ok::<_, ()>(far)
    })
    .unwrap();
    assert_eq!(
        prev.valid, far,
        "history is independent of the current output tile"
    );
}

#[test]
fn pre_render_propagates_errors_without_publishing_a_partial_job() {
    let b = Bounds::from_size([0, 0], 10, 10).unwrap();
    let mut calls = 0;
    for failure in [1, 2] {
        let result = plan_input(0, b, b, Format::Argb16, |id, _| {
            calls += 1;
            if id == failure { Err(id) } else { Ok(b) }
        });
        assert_eq!(result, Err(PlanError::Host(failure)));
    }
    assert_eq!(calls, 3);
    assert_eq!(
        plan_input(usize::MAX, b, b, Format::Argb8, |_, _| -> Result<_, ()> {
            panic!()
        }),
        Err(PlanError::Slot)
    );
    let huge = Bounds::from_size([i32::MIN, 0], 1, 1).unwrap();
    let result = plan_input(0, b, b, Format::Argb8, |id, _| {
        assert_eq!(id, 1);
        Ok::<_, ()>(huge)
    });
    assert_eq!(result, Err(PlanError::Dimensions));
}

#[test]
fn no_false_negatives_at_exact_eight_bit_picker_threshold() {
    let mut raw = [255u8; 4];
    let mut decoded = [[0.; 4]; 1];
    let mut s = crate::core::Settings {
        threshold: 0.,
        blur: 0.,
        ..Default::default()
    };
    for value in 0..=255u8 {
        raw[1] = value;
        let world = World::new(raw.as_mut_ptr(), 1, 1, 4, [0, 0], Format::Argb8).unwrap();
        let r = world.bounds();
        // SAFETY: single initialized ARGB pixel lives through the call.
        unsafe {
            world
                .read_into(r, r, &mut decoded, || Ok::<_, ()>(()))
                .unwrap()
        }
        s.key = [value as f32 / 255., 1., 1., 1.];
        assert_eq!(
            crate::core::mask(&decoded, 1, 1, &s, &mut || true).unwrap(),
            [1],
            "red={value}"
        );
    }
}

#[test]
fn separate_shifted_output_tiles_reconstruct_the_full_global_render_at_each_depth() {
    use crate::core::{Settings, render};
    let (w, h) = (55usize, 27usize);
    let base = Bounds::from_size([-7, 3], w as i32, h as i32).unwrap();
    let mut src = vec![[0.05, 0.12, 0., 0.4]; w * h];
    for y in 4..20 {
        src[y * w + 1..y * w + 11].fill([0., 0.5, 0., 0.5]);
        src[y * w + 41..y * w + 51].fill([0., 1., 0., 1.]);
    }
    let settings = Settings {
        quality: 0,
        blur: 1.5,
        threshold: 40.,
        scale: [0.5, 0.25],
        origin: [-7., 3.],
        text: false,
        ..Settings::legacy_v4()
    };
    for format in [Format::Argb8, Format::Argb16, Format::ArgbFloat] {
        let bpp = format.bytes();
        let stride = w * bpp;
        let mut reference = vec![0u8; stride * h];
        let mut full = World::new(
            reference.as_mut_ptr(),
            w as i32,
            h as i32,
            stride as isize,
            [-7, 3],
            format,
        )
        .unwrap();
        let all = render(&src, w, h, &settings, || true).unwrap();
        assert_eq!(all.boxes.len(), 2);
        // SAFETY: tightly packed full world, all requested pixels writable.
        unsafe {
            full.write_from(base, base, &all.pixels, || Ok::<_, ()>(()))
                .unwrap()
        }
        let mut assembled = vec![0xadu8; stride * h];
        for (start, width) in [(0usize, 15usize), (15, 19), (34, 21)] {
            let origin = [start as i32 - 7, 3];
            let request = Bounds::from_size(origin, width as i32, h as i32).unwrap();
            let plan = plan_input(0, base, request, format, |_, _| Ok::<_, ()>(base)).unwrap();
            let [cw, ch] = plan.canvas.dimensions().unwrap();
            let tile = render(&src, cw, ch, &settings, || true).unwrap();
            // The middle tile contains no source region. Its connecting line
            // still depends on both off-tile regions.
            assert_eq!(tile.boxes, all.boxes);
            let mut world = World::new(
                assembled.as_mut_ptr().wrapping_add(start * bpp),
                width as i32,
                h as i32,
                stride as isize,
                origin,
                format,
            )
            .unwrap();
            // SAFETY: tile width + offset fits each row of assembled.
            unsafe {
                world
                    .write_from(request, plan.canvas, &tile.pixels, || Ok::<_, ()>(()))
                    .unwrap()
            }
        }
        assert_eq!(assembled, reference);
    }
}
