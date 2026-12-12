//! Exercise the real Windows SDK layout and Rust binding in a Windows test
//! runner. Fake callbacks record IDs in fixed storage and never panic in C.
use super::*;
use crate::host_value::Value;
use ae::sys;
use std::{
    cell::Cell,
    ffi::{CStr, c_char, c_void},
};

thread_local! {
    static SUITES: Cell<i32> = const { Cell::new(0) };
    static HANDLES: Cell<i32> = const { Cell::new(0) };
    static LOCKS: Cell<i32> = const { Cell::new(0) };
}

unsafe extern "C" fn make(size: sys::A_HandleSize) -> sys::PF_Handle {
    HANDLES.set(HANDLES.get() + 1);
    Box::into_raw(Box::new(vec![0u8; size as usize])).cast()
}
unsafe extern "C" fn lock(h: sys::PF_Handle) -> *mut c_void {
    LOCKS.set(LOCKS.get() + 1);
    unsafe { (*h.cast::<Vec<u8>>()).as_mut_ptr().cast() }
}
unsafe extern "C" fn unlock(h: sys::PF_Handle) {
    // Relocate the payload at each unlock. Any retained data pointer dangles.
    let bytes = unsafe { &mut *h.cast::<Vec<u8>>() };
    *bytes = bytes.clone();
    LOCKS.set(LOCKS.get() - 1);
}
unsafe extern "C" fn size(h: sys::PF_Handle) -> sys::A_HandleSize {
    unsafe { (*h.cast::<Vec<u8>>()).len() as _ }
}
unsafe extern "C" fn dispose(h: sys::PF_Handle) {
    unsafe { drop(Box::from_raw(h.cast::<Vec<u8>>())) }
    HANDLES.set(HANDLES.get() - 1);
}
static HANDLES_API: sys::PF_HandleSuite1 = sys::PF_HandleSuite1 {
    host_new_handle: Some(make),
    host_lock_handle: Some(lock),
    host_unlock_handle: Some(unlock),
    host_dispose_handle: Some(dispose),
    host_get_handle_size: Some(size),
    host_resize_handle: None,
};

unsafe extern "C" fn get_format(
    world: *const sys::PF_EffectWorld,
    dst: *mut sys::PF_PixelFormat,
) -> i32 {
    // The test fixture uses tightly packed rows with three padding bytes.
    let stride = unsafe { (*world).rowbytes };
    let format = match stride {
        47 => sys::PF_PixelFormat_ARGB32,
        91 => sys::PF_PixelFormat_ARGB64,
        179 => sys::PF_PixelFormat_ARGB128,
        _ => sys::PF_PixelFormat_INVALID,
    };
    unsafe {
        dst.write(format);
    }
    0
}
static WORLD_API: sys::PF_WorldSuite2 = sys::PF_WorldSuite2 {
    PF_NewWorld: None,
    PF_DisposeWorld: None,
    PF_GetPixelFormat: Some(get_format),
};

unsafe extern "C" fn acquire(name: *const c_char, version: i32, out: *mut *const c_void) -> i32 {
    let name = unsafe { CStr::from_ptr(name).to_bytes_with_nul() };
    let ptr = if name == sys::kPFHandleSuite && version == sys::kPFHandleSuiteVersion1 as i32 {
        std::ptr::from_ref(&HANDLES_API).cast()
    } else if name == sys::kPFWorldSuite && version == sys::kPFWorldSuiteVersion2 as i32 {
        std::ptr::from_ref(&WORLD_API).cast()
    } else {
        return 1;
    };
    SUITES.set(SUITES.get() + 1);
    unsafe {
        out.write(ptr);
    }
    0
}
unsafe extern "C" fn release(_: *const c_char, _: i32) -> i32 {
    SUITES.set(SUITES.get() - 1);
    0
}
fn basic() -> sys::SPBasicSuite {
    let mut suite: sys::SPBasicSuite = unsafe { std::mem::zeroed() };
    suite.AcquireSuite = Some(acquire);
    suite.ReleaseSuite = Some(release);
    suite
}

#[derive(Default)]
struct Log {
    ids: [i32; 4],
    input: *mut sys::PF_EffectWorld,
    previous: *mut sys::PF_EffectWorld,
    abort_after_checkout: bool,
    output: *mut sys::PF_EffectWorld,
    expected: Option<Format>,
    output_error: i32,
    checkin_error: i32,
}
unsafe extern "C" fn keep(ctx: sys::PF_ProgPtr) -> i32 {
    // SAFETY: run() owns this callback context until SmartRender returns.
    let log = unsafe { &*ctx.cast::<Log>() };
    if log.abort_after_checkout && log.ids[0] != 0 {
        sys::PF_Interrupt_CANCEL
    } else {
        0
    }
}
unsafe extern "C" fn checkout(
    ctx: sys::PF_ProgPtr,
    id: i32,
    dst: *mut *mut sys::PF_EffectWorld,
) -> i32 {
    // SAFETY: ctx and dst are supplied by run() and the binding for this call.
    unsafe {
        let log = &mut *ctx.cast::<Log>();
        log.ids[0] = id;
        dst.write(if id == 4 { log.previous } else { log.input });
    }
    0
}
unsafe extern "C" fn output(ctx: sys::PF_ProgPtr, dst: *mut *mut sys::PF_EffectWorld) -> i32 {
    unsafe {
        let log = &mut *ctx.cast::<Log>();
        log.ids[1] += 1;
        dst.write(log.output);
        log.output_error
    }
}
unsafe extern "C" fn checkin(ctx: sys::PF_ProgPtr, id: i32) -> i32 {
    unsafe {
        let log = &mut *ctx.cast::<Log>();
        log.ids[2] = id;
        log.ids[3] += 1;
        log.checkin_error
    }
}

fn run(log: &mut Log, depth: i16, missing_checkin: bool, empty: bool) -> Result<String, ae::Error> {
    // SAFETY: the C records contain only integers, byte arrays, nullable
    // callbacks and pointers. All active fields are filled before use.
    let mut data: sys::PF_InData = unsafe { std::mem::zeroed() };
    let mut api = basic();
    let expected = log.expected.unwrap_or(Format::Argb8);
    let tile = !log.output.is_null();
    let history = !log.previous.is_null();
    data.pica_basicP = &mut api;
    data.effect_ref = std::ptr::from_mut(log).cast();
    data.inter.abort = Some(keep);
    let mut published: sys::PF_PreRenderOutput = unsafe { std::mem::zeroed() };
    let mut pre = sys::PF_PreRenderExtra {
        input: std::ptr::null_mut(),
        output: &mut published,
        cb: std::ptr::null_mut(),
    };
    let mut extra = ae::PreRenderExtra::from_raw(&data, &mut pre);
    let canvas = Bounds::from_size([-3, 1], 11, 7).unwrap();
    publish_plan(
        &mut extra,
        Some(FramePlan {
            settings: Settings {
                boxes: false,
                text: false,
                markers: false,
                connections: false,
                quality: 0,
                ..Settings::legacy_v4()
            },
            current: InputPlan {
                id: 2,
                canvas,
                valid: canvas,
                expected: Some(expected),
            },
            result: canvas,
            history: if history {
                vec![InputPlan {
                    id: 4,
                    canvas,
                    valid: canvas,
                    expected: Some(expected),
                }]
            } else {
                vec![]
            },
        }),
    );
    let mut input: sys::PF_SmartRenderInput = unsafe { std::mem::zeroed() };
    input.pre_render_data = published.pre_render_data;
    input.bitdepth = depth;
    if !empty {
        let request = if tile {
            Bounds::from_size([-2, 2], 7, 4).unwrap()
        } else {
            canvas
        };
        input.output_request.rect = ae::Rect::from(request).into();
    }
    let mut table = sys::PF_SmartRenderCallbacks {
        checkout_layer_pixels: Some(checkout),
        checkin_layer_pixels: if missing_checkin { None } else { Some(checkin) },
        checkout_output: Some(output),
    };
    let mut smart = sys::PF_SmartRenderExtra {
        input: &mut input,
        cb: &mut table,
    };
    let result = smart_render(
        ae::InData::from_raw(&data),
        ae::SmartRenderExtra::from_raw(&data, &mut smart),
        &Mutex::default(),
    );
    // Simulate host destruction once, including skipped and failed renders.
    unsafe { published.delete_pre_render_data_func.unwrap()(published.pre_render_data) }
    result
}

#[test]
fn no_world_still_checks_in_once_and_cleanup_errors_are_visible() {
    let mut log = Log::default();
    assert!(run(&mut log, 8, false, false).is_ok());
    assert_eq!(log.ids, [2, 1, 2, 1]);
    let mut failure = Log {
        checkin_error: sys::PF_Err_INVALID_CALLBACK as _,
        ..Default::default()
    };
    assert!(matches!(
        run(&mut failure, 8, false, false),
        Err(ae::Error::InvalidCallback)
    ));
    assert_eq!(failure.ids, [2, 1, 2, 1]);
}
#[test]
fn original_error_survives_a_failed_checkin() {
    let mut log = Log {
        output_error: sys::PF_Err_OUT_OF_MEMORY as _,
        checkin_error: sys::PF_Err_INVALID_CALLBACK as _,
        ..Default::default()
    };
    assert!(matches!(
        run(&mut log, 8, false, false),
        Err(ae::Error::OutOfMemory)
    ));
    assert_eq!(log.ids, [2, 1, 2, 1]);
}
#[test]
fn mismatches_and_empty_work_do_not_checkout() {
    let mut log = Log::default();
    assert!(matches!(
        run(&mut log, 16, false, false),
        Err(ae::Error::BadCallbackParameter)
    ));
    assert!(matches!(
        run(&mut log, 8, true, false),
        Err(ae::Error::InvalidCallback)
    ));
    assert!(run(&mut log, 8, true, true).is_ok());
    assert_eq!(log.ids, [0; 4]);
}

#[test]
fn actual_checkout_and_world_suite_respect_shifted_roi_and_padding() {
    for format in [Format::Argb8, Format::Argb16, Format::ArgbFloat] {
        let bpp = format as usize / 2;
        let stride = 11 * bpp + 3;
        let mut src = vec![0u8; 7 * stride + 1];
        let mut dst = vec![0xabu8; src.len()];
        let mut expected = dst.clone();
        let argb = match format {
            Format::Argb8 => vec![128, 2, 17, 20],
            Format::Argb16 => [16384u16, 500, 700, 4000].map(u16::to_ne_bytes).concat(),
            Format::ArgbFloat => [0.4f32, -2.5, 1.125, 37.].map(f32::to_ne_bytes).concat(),
        };
        for y in 0..7 {
            for x in 0..11 {
                let index = 1 + y * stride + x * bpp;
                src[index..index + bpp].copy_from_slice(&argb);
                if (1..5).contains(&y) && (1..8).contains(&x) {
                    expected[index..index + bpp].copy_from_slice(&argb);
                }
            }
        }
        let world = |bytes: &mut [u8]| {
            let mut raw: sys::PF_EffectWorld = unsafe { std::mem::zeroed() };
            raw.origin_x = -3;
            raw.origin_y = 1;
            raw.width = 11;
            raw.height = 7;
            raw.rowbytes = stride as i32;
            raw.data = bytes.as_mut_ptr().wrapping_add(1).cast();
            raw
        };
        let mut input = world(&mut src);
        let mut output = world(&mut dst);
        let mut log = Log {
            input: &mut input,
            output: &mut output,
            expected: Some(format),
            ..Default::default()
        };
        let result = run(&mut log, format as i16, false, false).unwrap();
        assert!(result.contains("SmartFX CPU"));
        assert_eq!(log.ids, [2, 1, 2, 1]);
        assert_eq!(dst, expected);
        assert_eq!(SUITES.get(), 0);
    }
}

#[test]
fn scan_relocate_flatten_unflatten_and_dispose_through_the_sdk_union() {
    let api = basic();
    let _suite = ae::PicaBasicSuite::from_sp_basic_suite_raw(&api);
    let call =
        |p: &mut sys::PF_ArbParamsExtra| arbitrary::dispatch(ae::ArbParamsExtra::from_raw(p));
    let value = LabelData {
        schema: 1,
        text: "Кадр 🌲".into(),
    };
    let mut json = value.print().unwrap();
    // A non-NUL terminated allocation makes an accidental CStr scan observable.
    json.pop();
    let json = json.into_boxed_slice();
    let mut h = std::ptr::null_mut();
    let mut extra: sys::PF_ArbParamsExtra = unsafe { std::mem::zeroed() };
    extra.id = LabelData::id();
    extra.which_function = sys::PF_Arbitrary_SCAN_FUNC;
    extra.u.scan_func_params.bufPC = json.as_ptr().cast();
    extra.u.scan_func_params.bytes_to_scanLu = (json.len() - 1) as _;
    extra.u.scan_func_params.arbPH = &raw mut h;
    assert!(call(&mut extra).is_err());
    assert!(h.is_null());
    extra.u.scan_func_params.bytes_to_scanLu = json.len() as _;
    call(&mut extra).unwrap();
    assert_eq!(HANDLES.get(), 1);

    let mut n = 0u32;
    extra.which_function = sys::PF_Arbitrary_FLAT_SIZE_FUNC;
    extra.u.flat_size_func_params.arbH = h;
    extra.u.flat_size_func_params.flat_data_sizePLu = &mut n;
    call(&mut extra).unwrap();
    let original = value.flat().unwrap();
    assert_eq!(n as usize, original.len());
    let mut bytes = vec![0xabu8; n as usize + 2];
    extra.which_function = sys::PF_Arbitrary_FLATTEN_FUNC;
    extra.u.flatten_func_params.arbH = h;
    extra.u.flatten_func_params.buf_sizeLu = n - 1;
    extra.u.flatten_func_params.flat_dataPV = bytes.as_mut_ptr().wrapping_add(1).cast();
    assert!(call(&mut extra).is_err());
    assert!(bytes.iter().all(|v| *v == 0xab));
    extra.u.flatten_func_params.buf_sizeLu = n;
    extra.u.flatten_func_params.flat_dataPV = bytes.as_mut_ptr().wrapping_add(1).cast();
    call(&mut extra).unwrap();
    assert_eq!(bytes[1..1 + n as usize], original);
    assert_eq!((bytes[0], bytes[1 + n as usize]), (0xab, 0xab));

    let mut second = std::ptr::null_mut();
    extra.which_function = sys::PF_Arbitrary_UNFLATTEN_FUNC;
    extra.u.unflatten_func_params.buf_sizeLu = n;
    extra.u.unflatten_func_params.flat_dataPV = bytes.as_ptr().wrapping_add(1).cast();
    extra.u.unflatten_func_params.arbPH = &mut second;
    call(&mut extra).unwrap();
    assert_ne!(h, second);
    let mut cmp = sys::PF_ArbCompare_LESS;
    extra.which_function = sys::PF_Arbitrary_COMPARE_FUNC;
    extra.u.compare_func_params.a_arbH = h;
    extra.u.compare_func_params.b_arbH = second;
    extra.u.compare_func_params.compareP = &mut cmp;
    call(&mut extra).unwrap();
    assert_eq!(cmp, sys::PF_ArbCompare_EQUAL);
    for handle in [h, second] {
        extra.which_function = sys::PF_Arbitrary_DISPOSE_FUNC;
        extra.u.dispose_func_params.arbH = handle;
        call(&mut extra).unwrap();
    }
    assert_eq!((SUITES.get(), HANDLES.get(), LOCKS.get()), (0, 0, 0));
}

#[test]
fn bounds_only_pre_render_never_needs_parameters_and_owns_its_plan_until_disposal() {
    unsafe extern "C" fn probe(
        ctx: sys::PF_ProgPtr,
        index: i32,
        id: i32,
        req: *const sys::PF_RenderRequest,
        time: i32,
        step: i32,
        scale: u32,
        out: *mut sys::PF_CheckoutResult,
    ) -> i32 {
        let request = unsafe { &*req };
        if index != 0
            || id != 1
            || (time, step, scale) != (30, -1, 25)
            || request.channel_mask != sys::PF_ChannelMask_ARGB
            || request.preserve_rgb_of_zero_alpha != 1
            || request.field != sys::PF_Field_FRAME
            || !Bounds::from(ae::Rect::from(request.rect)).is_empty()
        {
            return sys::PF_Err_INVALID_CALLBACK as _;
        }
        unsafe {
            *ctx.cast::<u32>() += 1;
            (*out).max_result_rect.left = -3;
            (*out).max_result_rect.top = -7;
            (*out).max_result_rect.right = 80;
            (*out).max_result_rect.bottom = 90;
        }
        0
    }

    let mut calls = 0u32;
    let mut data: sys::PF_InData = unsafe { std::mem::zeroed() };
    data.effect_ref = std::ptr::from_mut(&mut calls).cast();
    data.width = 1921;
    data.height = 1081;
    data.downsample_x = sys::PF_RationalScale { num: 1, den: 2 };
    data.downsample_y = sys::PF_RationalScale { num: 1, den: 4 };
    data.current_time = 30;
    data.time_step = -1;
    data.time_scale = 25;
    let mut input: sys::PF_PreRenderInput = unsafe { std::mem::zeroed() };
    input.bitdepth = 32;
    input.output_request.preserve_rgb_of_zero_alpha = 1;
    input.output_request.channel_mask = sys::PF_ChannelMask_ALPHA as _;
    input.output_request.field = sys::PF_Field_LOWER;
    let mut out: sys::PF_PreRenderOutput = unsafe { std::mem::zeroed() };
    let mut callbacks = sys::PF_PreRenderCallbacks {
        checkout_layer: Some(probe),
        GuidMixInPtr: None,
    };
    let mut raw = sys::PF_PreRenderExtra {
        input: &mut input,
        output: &mut out,
        cb: &mut callbacks,
    };
    pre_render(
        &ae::Parameters::new(),
        ae::InData::from_raw(&data),
        ae::PreRenderExtra::from_raw(&data, &mut raw),
        &Mutex::default(),
    )
    .unwrap();
    assert_eq!(calls, 1);
    assert_eq!(
        Bounds::from(ae::Rect::from(out.max_result_rect)),
        Bounds {
            left: -3,
            top: -7,
            right: 961,
            bottom: 271
        }
    );
    assert!(Bounds::from(ae::Rect::from(out.result_rect)).is_empty());
    assert!(!out.pre_render_data.is_null());
    // Simulate the SDK skipping SmartRender entirely.
    unsafe { out.delete_pre_render_data_func.unwrap()(out.pre_render_data) }
}

#[test]
fn legacy_param_uses_a_writable_checked_record_and_preserves_the_first_error() {
    unsafe extern "C" fn get(
        _: sys::PF_ProgPtr,
        _: i32,
        _: i32,
        _: i32,
        _: u32,
        p: *mut sys::PF_ParamDef,
    ) -> i32 {
        unsafe {
            (*p).param_type = sys::PF_Param_LAYER;
            (*p).u.ld.data = std::ptr::null_mut();
        }
        0
    }
    unsafe extern "C" fn put(ctx: sys::PF_ProgPtr, p: *mut sys::PF_ParamDef) -> i32 {
        unsafe {
            (*p).param_type = sys::PF_Param_RESERVED;
            *ctx.cast::<u32>() += 1;
        }
        sys::PF_Err_INVALID_CALLBACK as _
    }
    let mut calls = 0u32;
    let mut data: sys::PF_InData = unsafe { std::mem::zeroed() };
    data.effect_ref = std::ptr::from_mut(&mut calls).cast();
    data.inter.checkout_param = Some(get);
    data.inter.checkin_param = Some(put);
    let status = with_input_layer(ae::InData::from_raw(&data), 1, 1, |layer| {
        assert!(layer.is_none());
        Err::<(), _>(ae::Error::InterruptCancel)
    });
    assert!(matches!(status, Err(ae::Error::InterruptCancel)));
    assert_eq!(calls, 1);
}

#[test]
fn history_scratch_never_bleeds_into_missing_current_world_or_survives_cancellation() {
    // An entirely opaque previous world followed by a missing current frame
    // must write transparent black only inside the requested tile.
    let mut previous_bytes = vec![255u8; 47 * 7];
    let mut output_bytes = vec![0xabu8; 47 * 7];
    let world = |p: *mut u8| {
        let mut raw: sys::PF_EffectWorld = unsafe { std::mem::zeroed() };
        raw.origin_x = -3;
        raw.origin_y = 1;
        raw.width = 11;
        raw.height = 7;
        raw.rowbytes = 47;
        raw.data = p.cast();
        raw
    };
    let mut previous = world(previous_bytes.as_mut_ptr());
    let mut output = world(output_bytes.as_mut_ptr());
    let mut abort = Log {
        previous: &mut previous,
        output: &mut output,
        abort_after_checkout: true,
        checkin_error: sys::PF_Err_INVALID_CALLBACK as _,
        ..Default::default()
    };
    assert!(matches!(
        run(&mut abort, 8, false, false),
        Err(ae::Error::InterruptCancel)
    ));
    assert_eq!(abort.ids, [4, 0, 4, 1]);
    let mut log = Log {
        previous: &mut previous,
        output: &mut output,
        ..Default::default()
    };
    run(&mut log, 8, false, false).unwrap();
    assert_eq!(log.ids, [2, 1, 2, 2]);
    for (i, &byte) in output_bytes.iter().enumerate() {
        let visible = (1..5).contains(&(i / 47)) && (4..32).contains(&(i % 47));
        assert_eq!(byte, if visible { 0 } else { 0xab });
    }
    assert_eq!(SUITES.get(), 0);
}
