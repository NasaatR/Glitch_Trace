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
            let mut pixels = Vec::new();
            read_canvas(Some(&empty), r, r, &mut pixels, || (), || Ok(())).unwrap();
            assert_eq!(pixels, [[0.; 4]; 8]);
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
            read_canvas(Some(&world), r, r, &mut pixels, || (), || Ok(())).unwrap();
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
            read_canvas(Some(&world), request, canvas, &mut decoded, || (), || Ok(())).unwrap();
        }
        let mut expected = vec![0xabu8; memory.len()];
        let mut expected_pixels = vec![[0.; 4]; 247];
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
    let mut decoded = vec![[0.; 4]; 1];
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
            read_canvas(Some(&world), r, r, &mut decoded, || (), || Ok(())).unwrap();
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

fn row_parity(format: Format, native: &[u8], pixels: &[Pixel]) {
    let n = pixels.len();
    assert_eq!(native.len(), n * format.bytes());
    let mut reference = vec![MaybeUninit::new([0.; 4]); n];
    decode_scalar(format, native, &mut reference);
    let mut expected = vec![MaybeUninit::new(0xab); native.len() + 17];
    encode_scalar(format, pixels, &mut expected[3..3 + native.len()]);
    let compare = |decode: fn(Format, &[u8], &mut [MaybeUninit<Pixel>]),
                   encode: fn(Format, &[Pixel], &mut [MaybeUninit<u8>])| {
        let mut got = vec![MaybeUninit::new([-99.; 4]); n + 2];
        decode(format, native, &mut got[1..=n]);
        // SAFETY: all slots (including guards) have an initial sentinel.
        let bits = |p: &MaybeUninit<Pixel>| unsafe { p.assume_init() }.map(f32::to_bits);
        assert_eq!(bits(&got[0]), [(-99f32).to_bits(); 4]);
        assert_eq!(bits(&got[n + 1]), bits(&got[0]));
        for (i, (a, b)) in reference.iter().zip(&got[1..]).enumerate() {
            assert_eq!(bits(a), bits(b), "decode {format:?}, pixel {i}");
        }
        let mut actual = vec![MaybeUninit::new(0xab); native.len() + 17];
        encode(format, pixels, &mut actual[3..3 + native.len()]);
        for (i, (a, b)) in expected.iter().zip(&actual).enumerate() {
            // SAFETY: same initial sentinel on all bytes, including guards.
            unsafe {
                assert_eq!(
                    a.assume_init(),
                    b.assume_init(),
                    "encode {format:?}, byte {i}"
                )
            };
        }
    };
    compare(decode_row, encode_row);
    #[cfg(target_arch = "x86_64")]
    compare(x86::decode_sse2, x86::encode_sse2);
}

#[test]
fn integer_simd_covers_every_code_and_both_neighbors_of_every_half_step() {
    for (format, white, max) in [
        (Format::Argb8, 255., 255u16),
        (Format::Argb16, 32768., 65535),
    ] {
        let mut native = vec![0x11];
        let mut src = Vec::new();
        for v in 0..=max {
            for c in [v, v.rotate_left(5), !v, v.wrapping_mul(71)] {
                native.extend_from_slice(&c.to_le_bytes()[..format.bytes() / 4]);
            }
            let t = (v as f32 + 0.5) / white;
            src.push([t.next_down(), t, t.next_up(), v as f32 / white]);
        }
        row_parity(format, &native[1..], &src);
    }
}

#[test]
fn pixel_kernels_preserve_float_bits_and_integer_saturation_on_short_odd_rows() {
    let special = [
        f32::from_bits(0x7f801234),
        f32::from_bits(0xffc56789),
        f32::INFINITY,
        f32::NEG_INFINITY,
        -0.,
        0.,
        1.,
        -2.,
        1.5,
        32768.,
        f32::from_bits(1),
        f32::MAX,
        0.5,
        (0.5f32 / 32768.).next_down(),
        (0.5f32 / 255.).next_down(),
    ];
    let pixels: Vec<Pixel> = (0..35)
        .map(|i| std::array::from_fn(|c| special[(i * 4 + c) % special.len()]))
        .collect();
    let mut native = vec![0x77];
    for v in pixels.iter().flatten() {
        native.extend_from_slice(&v.to_ne_bytes());
    }
    for f in [Format::Argb8, Format::Argb16, Format::ArgbFloat] {
        for n in 0..=pixels.len() {
            row_parity(f, &native[1..1 + n * f.bytes()], &pixels[..n]);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn arbitrary_channel_bits_match_scalar_with_unaligned_rows(
        words in prop::collection::vec(any::<[u32;4]>(),1..130),
        skew in 0usize..32
    ) {
        let pixels: Vec<_> = words.iter().map(|p|p.map(f32::from_bits)).collect();
        let mut native = vec![0x57;skew];
        for v in words.iter().flatten() {
            native.extend_from_slice(&v.to_ne_bytes());
        }
        for f in [Format::Argb8, Format::Argb16, Format::ArgbFloat] {
            row_parity(f,&native[skew..skew+words.len()*f.bytes()],&pixels);
        }
    }
}

#[test]
fn clipped_reuse_clears_stale_margins_and_only_publishes_complete_frames() {
    let canvas = Bounds::from_size([-3, -5], 17, 35).unwrap();
    let mut bytes = vec![255u8; 11 * 33 * 4];
    let world = World::new(bytes.as_mut_ptr(), 11, 33, 44, [-1, -4], Format::Argb8).unwrap();
    let mut dst = vec![[f32::NAN; 4]; 17 * 35];
    let ptr = dst.as_ptr();
    for stop in 1..=3 {
        let mut calls = 0;
        // SAFETY: live disjoint, initialized world on every poll.
        let err = unsafe {
            read_canvas(
                Some(&world),
                canvas,
                canvas,
                &mut dst,
                || "oom",
                || {
                    calls += 1;
                    if calls == stop { Err("stop") } else { Ok(()) }
                },
            )
        };
        assert_eq!(err, Err("stop"));
        assert!(dst.is_empty());
    }
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut calls = 0;
        unsafe {
            read_canvas(
                Some(&world),
                canvas,
                canvas,
                &mut dst,
                || (),
                || {
                    calls += 1;
                    assert!(calls < 2);
                    Ok(())
                },
            )
        }
    }));
    assert!(panic.is_err() && dst.is_empty());
    for src in [Some(&world), None, Some(&world)] {
        // The plan covers the canvas, the real world is inset on all sides.
        unsafe {
            read_canvas(src, canvas, canvas, &mut dst, || (), || Ok(())).unwrap();
        }
        assert_eq!(ptr, dst.as_ptr());
        for (i, p) in dst.iter().enumerate() {
            let covered =
                src.is_some() && (2..13).contains(&(i % 17)) && (1..34).contains(&(i / 17));
            assert_eq!(*p, [if covered { 1. } else { 0. }; 4]);
        }
    }
    let huge = Bounds {
        left: i32::MIN,
        right: i32::MAX,
        top: 1,
        bottom: 2,
    };
    let err = unsafe { read_canvas(None, canvas, huge, &mut dst, || "oom", || panic!()) };
    assert_eq!(err, Err("oom"));
    assert!(dst.is_empty());
}

#[test]
fn only_the_valid_subrectangle_needs_initialized_native_memory() {
    // Miri can catch a vector overread even when the extra bytes would fit in
    // the same allocation. Both guard rows and all padding stay uninitialized.
    let canvas = Bounds::from_size([-3, 4], 23, 5).unwrap();
    let valid = Bounds::from_size([-1, 5], 19, 3).unwrap();
    let mut dst = Vec::new();
    let src: Vec<_> = (0..115)
        .map(|i| [(i % 2) as f32, ((i / 2) % 2) as f32, 0., 1.])
        .collect();
    for f in [Format::Argb8, Format::Argb16, Format::ArgbFloat] {
        let stride = 23 * f.bytes() + 7;
        let mut bytes = vec![MaybeUninit::<u8>::uninit(); 5 * stride + 1];
        let mut world = World::new(
            bytes.as_mut_ptr().wrapping_add(1 + 4 * stride).cast(),
            23,
            5,
            -(stride as isize),
            [-3, 4],
            f,
        )
        .unwrap();
        // SAFETY: the writer has exclusive access to this private allocation.
        // On success exactly the requested span on each visible row is readable.
        unsafe {
            world
                .write_from(valid, canvas, &src, || Ok::<_, ()>(()))
                .unwrap();
            read_canvas(Some(&world), valid, canvas, &mut dst, || (), || Ok(())).unwrap();
        }
        for (i, p) in dst.iter().enumerate() {
            let covered = (1..4).contains(&(i / 23)) && (2..21).contains(&(i % 23));
            assert_eq!(*p, if covered { src[i] } else { [0.; 4] });
        }
    }
}
