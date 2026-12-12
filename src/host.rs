//! AE adapter: stable parameter names/IDs, row-stride-aware pixels, no scene edits.
#![allow(clippy::drop_non_drop, clippy::question_mark)]
use crate::core::{self, Settings};
use crate::frame::{Bounds, preview_axis, with_checkin};
use crate::pixels::{Format, InputPlan, PlanError, World, plan_input, read_canvas};
use crate::{
    clipboard::{copy_report, read_text},
    controls::{self, Value},
};
// These two lints originate in after-effects 0.4.0 define_effect expansion.
use after_effects as ae;
use std::sync::Mutex;
use std::time::Instant;

// Names are hashed by the binding into persisted parameter IDs. Do not rename/reorder.
use crate::{
    label_cache::LabelCache,
    params::Params,
    presets::{self, LabelContent, Preset},
};
mod arbitrary;
use crate::host_value::{FontData, LabelData, TemplateData};
use arbitrary::Pending;
fn font_data(p: &ae::Parameters<Params>) -> Result<FontData, ae::Error> {
    arbitrary::get(p)
}
fn template_data(p: &ae::Parameters<Params>) -> Result<TemplateData, ae::Error> {
    arbitrary::get(p)
}
fn label_data(p: &ae::Parameters<Params>) -> Result<LabelData, ae::Error> {
    arbitrary::get(p)
}
fn replace_label(p: &mut ae::Parameters<Params>, data: LabelData) -> Result<(), ae::Error> {
    Pending::new(data)?.apply(p)
}
#[derive(Default)]
struct Plugin {
    last: Mutex<String>,
    error: Mutex<String>,
    labels: Mutex<LabelCache>,
    nulls: Mutex<Option<std::sync::Arc<crate::win_nulls::Runner>>>,
}
ae::define_effect!(Plugin, (), Params);
fn host_message(out: &mut ae::OutData, text: &str) {
    crate::diagnostics::write_host_message(&mut out.as_mut().return_msg, text);
}
fn old_project_flags(changed: bool) -> ae::ParamFlag {
    if changed {
        ae::ParamFlag::USE_VALUE_FOR_OLD_PROJECTS
    } else {
        ae::ParamFlag::empty()
    }
}
fn float(
    p: &mut ae::Parameters<Params>,
    id: Params,
    name: &str,
    min: f32,
    max: f32,
    value: f64,
) -> Result<(), ae::Error> {
    let Some(Value::Number(default)) = controls::factory_value(id) else {
        return Err(ae::Error::InvalidParms);
    };
    p.add_with_flags(
        id,
        name,
        ae::FloatSliderDef::setup(|f| {
            f.set_valid_min(min);
            f.set_valid_max(max);
            let (lo, hi) = match id {
                Params::TextScale => (0.1, 5.),
                Params::BakeDistance => (1., 250.),
                Params::BakeMinFrames => (1., 15.),
                Params::TextOffset | Params::LabelOffsetX => (-100., 100.),
                Params::BorderWidth | Params::Blur => (0., 20.),
                Params::MarkerWidth | Params::LineWidth => (0., 10.),
                Params::MarkerSize => (0., 100.),
                Params::LabelPaddingX | Params::LabelPaddingY | Params::LabelRadius => (0., 50.),
                Params::MinRegionArea => (0., 1000.),
                Params::StabilizeDistance => (1., 200.),
                _ => (min, max),
            };
            f.set_slider_min(lo);
            f.set_slider_max(hi);
            f.set_default(default);
            f.set_value(value);
            f.set_precision(
                if matches!(
                    id,
                    Params::LabelMaxCount
                        | Params::MinRegionArea
                        | Params::BakeGap
                        | Params::BakeMinFrames
                ) {
                    0
                } else {
                    2
                },
            );
        }),
        old_project_flags(default != value) | ae::ParamFlag::SUPERVISE,
        ae::ParamUIFlags::empty(),
    )
}
fn check(
    p: &mut ae::Parameters<Params>,
    id: Params,
    name: &str,
    value: bool,
) -> Result<(), ae::Error> {
    let Some(Value::Toggle(default)) = controls::factory_value(id) else {
        return Err(ae::Error::InvalidParms);
    };
    p.add_with_flags(
        id,
        name,
        ae::CheckBoxDef::setup(|f| {
            f.set_default(default);
            f.set_value(value);
        }),
        old_project_flags(default != value) | ae::ParamFlag::SUPERVISE,
        ae::ParamUIFlags::empty(),
    )
}
fn color(
    p: &mut ae::Parameters<Params>,
    id: Params,
    name: &str,
    c: [u8; 3],
) -> Result<(), ae::Error> {
    let Some(Value::Color(default)) = controls::factory_value(id) else {
        return Err(ae::Error::InvalidParms);
    };
    let pixel = |c: [u8; 3]| ae::Pixel8 {
        red: c[0],
        green: c[1],
        blue: c[2],
        alpha: 255,
    };
    p.add_with_flags(
        id,
        name,
        ae::ColorDef::setup(|f| {
            f.set_default(pixel(default));
            f.set_value(pixel(c));
        }),
        old_project_flags(default != c),
        ae::ParamUIFlags::empty(),
    )
}
fn popup(
    p: &mut ae::Parameters<Params>,
    id: Params,
    name: &str,
    options: &[&str],
    value: i32,
) -> Result<(), ae::Error> {
    let Some(Value::Popup(default)) = controls::factory_value(id) else {
        return Err(ae::Error::InvalidParms);
    };
    p.add_with_flags(
        id,
        name,
        ae::PopupDef::setup(|f| {
            f.set_options(options);
            f.set_default(default);
            f.set_value(value);
        }),
        old_project_flags(default != value) | ae::ParamFlag::SUPERVISE,
        ae::ParamUIFlags::empty(),
    )
}
fn settings_values(p: &ae::Parameters<Params>) -> Result<Settings, ae::Error> {
    let f = |id| -> Result<f32, ae::Error> { Ok(p.get(id)?.as_float_slider()?.value() as f32) };
    let b = |id| -> Result<bool, ae::Error> { Ok(p.get(id)?.as_checkbox()?.value()) };
    let c = |id| -> Result<[f32; 4], ae::Error> {
        let v = p.get(id)?.as_color()?.value();
        Ok([
            v.red as f32 / 255.,
            v.green as f32 / 255.,
            v.blue as f32 / 255.,
            1.,
        ])
    };
    let pop = |id| -> Result<usize, ae::Error> {
        let n = p.get(id)?.as_popup()?.value();
        if n < 1 {
            return Err(ae::Error::InvalidParms);
        }
        Ok((n - 1) as usize)
    };
    Ok(Settings {
        key: c(Params::KeyColor)?,
        threshold: f(Params::Threshold)?,
        show_mask: b(Params::ShowMask)?,
        blur: f(Params::Blur)?,
        alpha_layer: b(Params::Alpha)?,
        quality: pop(Params::Quality)?,
        boxes: b(Params::Boxes)?,
        border: c(Params::BorderColor)?,
        border_width: f(Params::BorderWidth)?,
        fill: c(Params::FillColor)?,
        fill_opacity: f(Params::FillOpacity)? / 100.,
        gaps: b(Params::BoxGaps)?,
        gap_size: f(Params::BoxGapSize)? / 100.,
        text: b(Params::Text)?,
        text_color: c(Params::TextColor)?,
        text_scale: f(Params::TextScale)?,
        text_offset: f(Params::TextOffset)?,
        markers: b(Params::Markers)?,
        marker_type: pop(Params::MarkerType)?,
        marker_color: c(Params::MarkerColor)?,
        marker_size: f(Params::MarkerSize)?,
        marker_width: f(Params::MarkerWidth)?,
        connections: b(Params::Lines)?,
        line_color: c(Params::LineColor)?,
        line_opacity: f(Params::LineOpacity)? / 100.,
        line_width: f(Params::LineWidth)?,
        curvature: f(Params::Curvature)?,
        dashed: b(Params::Dashed)?,
        dash: f(Params::DashLength)?,
        gap: f(Params::GapLength)?,
        arrows: b(Params::Arrows)?,
        arrow_size: f(Params::ArrowSize)?,
        arrow_angle: f(Params::ArrowAngle)?,
        arrow_position: f(Params::ArrowPosition)? / 100.,
        arrow_filled: b(Params::ArrowFilled)?,
        scale: [1.; 2],
        origin: [0.; 2],
        custom_label: None,
        text_background: b(Params::LabelBackground)?,
        text_background_color: c(Params::LabelBackgroundColor)?,
        text_background_opacity: f(Params::LabelBackgroundOpacity)? / 100.,
        text_padding: [f(Params::LabelPaddingX)?, f(Params::LabelPaddingY)?],
        text_radius: f(Params::LabelRadius)?,
        typography: crate::typography::Typography {
            position: pop(Params::LabelPosition)?,
            align: pop(Params::LabelAlign)?,
            offset_x: f(Params::LabelOffsetX)?,
            keep_in_frame: b(Params::LabelKeepInFrame)?,
            avoid_overlap: b(Params::LabelAvoidOverlap)?,
            readout: pop(Params::LabelReadout)?,
            decimals: pop(Params::LabelDecimals)?,
            coordinate_step: f(Params::LabelCoordinateStep)?,
            style: pop(Params::LabelStyle)?,
            decoration: pop(Params::LabelDecoration)?,
            opacity: f(Params::LabelOpacity)? / 100.,
            style_width: f(Params::LabelStyleWidth)?,
            tracking: f(Params::LabelTracking)?,
            font: pop(Params::LabelFont)?,
            font_family: font_data(p)?.family,
            system_font: b(Params::SystemFont)?,
            bold: b(Params::LabelBold)?,
            max_labels: f(Params::LabelMaxCount)?.round() as usize,
        },
        stabilization: crate::temporal::Stabilization {
            enabled: b(Params::StabilizeEnabled)?,
            strength: f(Params::StabilizeStrength)? / 100.,
            frames: pop(Params::StabilizeFrames)? + 1,
            distance: f(Params::StabilizeDistance)?,
            scope: pop(Params::StabilizeScope)?,
        },
        min_region_area: f(Params::MinRegionArea)?,
        history: Vec::new(),
        motion: crate::motion::Motion {
            trails: b(Params::TrailsEnabled)?,
            frames: *[1, 2, 4, 8, 16]
                .get(pop(Params::TrailFrames)?)
                .ok_or(ae::Error::InvalidParms)?,
            width: f(Params::TrailWidth)?,
            opacity: f(Params::TrailOpacity)? / 100.,
            color: c(Params::TrailColor)?,
            fade: f(Params::TrailFade)?,
            style: pop(Params::TrailStyle)?,
            vectors: b(Params::VelocityVectors)?,
            vector_scale: f(Params::VelocityScale)?,
            speed_units: pop(Params::SpeedUnits)?,
        },
        export: crate::motion::ExportOptions {
            recent: pop(Params::ExportRange)? == 1,
            source: pop(Params::ExportSource)?,
            bake_range: pop(Params::BakeRange)?,
            bake_step: *[1, 2, 3, 5]
                .get(pop(Params::BakeStep)?)
                .ok_or(ae::Error::InvalidParms)?,
            max_gap: f(Params::BakeGap)?.round() as usize,
            min_frames: f(Params::BakeMinFrames)?.round() as usize,
            distance: f(Params::BakeDistance)?,
            predict: b(Params::BakePredict)?,
        },
        label_mode: pop(Params::LabelMode)?,
        custom_text: if pop(Params::LabelMode)? == 1 {
            label_data(p)?.text
        } else {
            String::new()
        },
        template: if pop(Params::LabelMode)? == 10 {
            Some(
                crate::analysis::compile_template(&template_data(p)?.text)
                    .map_err(|_| ae::Error::InvalidParms)?,
            )
        } else {
            None
        },
        dynamic_labels: Vec::new(),
        time: 0.,
        interval: 0.,
        frame: 0.,
        time_step_sign: 1.,
        required_history: 0,
    })
}
fn snapshot(p: &ae::Parameters<Params>) -> Result<Preset, ae::Error> {
    let mode = p.get(Params::LabelMode)?.as_popup()?.value();
    if mode < 1 {
        return Err(ae::Error::InvalidParms);
    }
    let label_content =
        LabelContent::from_index((mode - 1) as usize).ok_or(ae::Error::InvalidParms)?;
    Ok(Preset {
        settings: settings_values(p)?,
        label_content,
        custom_text: label_data(p)?.text,
        text_template: template_data(p)?.text,
        ..Preset::default()
    })
}
fn settings(
    p: &ae::Parameters<Params>,
    i: ae::InData,
    cache: &Mutex<LabelCache>,
) -> Result<Settings, ae::Error> {
    let mut s = settings_values(p)?;
    s.validate().map_err(|_| ae::Error::InvalidParms)?;
    // Text disabled or mask preview does not need a GDI mask.
    if s.text && !s.show_mask && s.label_mode == 1 {
        let text = &s.custom_text;
        let mut cache = cache.lock().map_err(|_| ae::Error::BadCallbackParameter)?;
        s.custom_label = Some(
            cache
                .get_or_try_insert_face(
                    text,
                    s.text_scale,
                    (s.typography.font as u32)
                        | (u32::from(s.typography.bold) << 2)
                        | ((s.typography.align as u32) << 3),
                    &s.typography.font_family,
                    || {
                        crate::win_text::rasterize_face(
                            text,
                            s.text_scale,
                            s.typography.font,
                            s.typography.bold,
                            s.typography.align,
                            &s.typography.font_family,
                        )
                    },
                )
                .map_err(|_| ae::Error::InvalidParms)?,
        );
    }
    if i.time_scale() == 0 {
        return Err(ae::Error::InvalidParms);
    }
    s.scale = preview(i)?.1;
    s.time = f64::from(i.current_time()) / f64::from(i.time_scale().max(1));
    s.time_step_sign = if i.time_step() < 0 { -1. } else { 1. };
    s.interval = (f64::from(i.time_step()) / f64::from(i.time_scale().max(1))).abs();
    s.frame = if i.time_step() != 0 {
        f64::from(i.current_time()) / f64::from(i.time_step()).abs()
    } else {
        0.
    };
    Ok(s)
}
fn apply_preset(p: &mut ae::Parameters<Params>, preset: &Preset) -> Result<(), ae::Error> {
    preset.validate().map_err(|_| ae::Error::InvalidParms)?;
    // USER_CHANGED_PARAM owns the actual writable array; checked-out values are read-only.
    if p.raw_params().is_empty() {
        return Err(ae::Error::BadCallbackParameter);
    }
    let before = snapshot(p)?; // Validate every target type before making any change.
    if preset.label_content == LabelContent::CustomText
        && preset.settings.text
        && !preset.settings.show_mask
    {
        crate::win_text::rasterize_face(
            &preset.custom_text,
            preset.settings.text_scale,
            preset.settings.typography.font,
            preset.settings.typography.bold,
            preset.settings.typography.align,
            &preset.settings.typography.font_family,
        )
        .map_err(|_| ae::Error::InvalidParms)?;
    }
    let font_replacement =
        if before.settings.typography.font_family != preset.settings.typography.font_family {
            Some(Pending::new(FontData {
                family: preset.settings.typography.font_family.clone(),
            })?)
        } else {
            None
        };
    let template_replacement = if before.text_template != preset.text_template {
        Some(Pending::new(TemplateData {
            schema: 1,
            text: preset.text_template.clone(),
        })?)
    } else {
        None
    };
    if before.custom_text != preset.custom_text {
        replace_label(
            p,
            LabelData {
                schema: 1,
                text: preset.custom_text.clone(),
            },
        )?;
    }
    if let Some(replacement) = template_replacement {
        replacement.apply(p)?;
    }
    if let Some(replacement) = font_replacement {
        replacement.apply(p)?;
    }
    for (id, value) in controls::changed_values(&before, preset) {
        let mut param = p.get_mut(id)?;
        match value {
            Value::Number(value) => {
                param.as_float_slider_mut()?.set_value(value);
            }
            Value::Toggle(value) => {
                param.as_checkbox_mut()?.set_value(value);
            }
            Value::Popup(value) => {
                param.as_popup_mut()?.set_value(value);
            }
            Value::Color(c) => {
                param.as_color_mut()?.set_value(ae::Pixel8 {
                    red: c[0],
                    green: c[1],
                    blue: c[2],
                    alpha: 255,
                });
            }
        }
        param.set_value_changed();
    }
    Ok(())
}
fn button(
    p: &mut ae::Parameters<Params>,
    id: Params,
    name: &str,
    label: &str,
) -> Result<(), ae::Error> {
    p.add(
        id,
        name,
        ae::ButtonDef::setup(|f| {
            f.set_label(label);
        }),
    )
}
fn hidden_legacy_button(
    p: &mut ae::Parameters<Params>,
    id: Params,
    name: &str,
) -> Result<(), ae::Error> {
    p.add_with_flags(
        id,
        name,
        ae::ButtonDef::setup(|f| {
            f.set_label(name);
        }),
        ae::ParamFlag::SUPERVISE,
        ae::ParamUIFlags::INVISIBLE,
    )
}
impl InputPlan {
    fn legacy(canvas: Bounds) -> Self {
        Self {
            id: 0,
            canvas,
            valid: canvas,
            expected: None,
        }
    }
}
struct FramePlan {
    settings: Settings,
    current: InputPlan,
    result: Bounds,
    history: Vec<InputPlan>,
}

// The SDK owns the plan, even when SmartRender is skipped. Do not take
// ownership or create an exclusive borrow just to inspect the plan.
unsafe extern "C" fn delete_plan(data: *mut std::ffi::c_void) {
    if !data.is_null() {
        // SAFETY: exactly one matching Box was transferred by publish_plan.
        // FramePlan consists only of owned Rust data with no host destructors.
        unsafe { drop(Box::from_raw(data.cast::<Option<FramePlan>>())) };
    }
}
fn publish_plan(extra: &mut ae::PreRenderExtra, plan: Option<FramePlan>) {
    let data = Box::into_raw(Box::new(plan));
    // SAFETY: the PreRender callback validated the writable output. Ownership
    // passes to AE only on success, after every fallible checkout has finished.
    unsafe {
        (*extra.as_mut().output).pre_render_data = data.cast();
        (*extra.as_mut().output).delete_pre_render_data_func = Some(delete_plan);
    }
}
fn poll_abort(i: ae::InData) -> Result<(), ae::Error> {
    // SAFETY: borrowed only during this command, invoked on the caller thread.
    let code = unsafe {
        let data = &*i.as_ptr();
        data.inter.abort.ok_or(ae::Error::InvalidCallback)?(data.effect_ref)
    };
    if code == 0 {
        Ok(())
    } else {
        Err(ae::Error::from(code))
    }
}

impl From<ae::Rect> for Bounds {
    fn from(r: ae::Rect) -> Self {
        Self {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        }
    }
}
impl From<Bounds> for ae::Rect {
    fn from(r: Bounds) -> Self {
        Self {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        }
    }
}

fn preview(i: ae::InData) -> Result<(Bounds, [f32; 2]), ae::Error> {
    let (x, y) = (i.downsample_x(), i.downsample_y());
    let (w, sx) = preview_axis(i.width(), x.num, x.den).ok_or(ae::Error::InvalidParms)?;
    let (h, sy) = preview_axis(i.height(), y.num, y.den).ok_or(ae::Error::InvalidParms)?;
    Ok((
        Bounds::from_size([0, 0], w, h).ok_or(ae::Error::InvalidParms)?,
        [sx, sy],
    ))
}

fn pre_render(
    p: &ae::Parameters<Params>,
    i: ae::InData,
    mut extra: ae::PreRenderExtra,
    cache: &Mutex<LabelCache>,
) -> Result<(), ae::Error> {
    let raw = extra.as_ref();
    if raw.input.is_null() || raw.output.is_null() || raw.cb.is_null() {
        return Err(ae::Error::BadCallbackParameter);
    }
    let depth = Format::from_depth(extra.bit_depth()).ok_or(ae::Error::BadCallbackParameter)?;
    let (base, _) = preview(i)?;
    if i.time_scale() == 0 {
        return Err(ae::Error::InvalidParms);
    }
    // SAFETY: command-owned, non-null callback table for this PreRender only.
    let checkout = unsafe { (*raw.cb).checkout_layer }.ok_or(ae::Error::InvalidCallback)?;
    let mut req = extra.output_request();
    let request = Bounds::from(ae::Rect::from(req.rect));
    // Detection is whole-frame even for alpha-only, field and tiny ROI requests.
    // Inherit preserve_rgb_of_zero_alpha from AE for every dependency.
    req.channel_mask = ae::sys::PF_ChannelMask_ARGB as _;
    req.field = ae::sys::PF_Field_FRAME;
    let mut query = |id, time, rect: Bounds| -> Result<_, ae::Error> {
        req.rect = ae::Rect::from(rect).into();
        // SAFETY: zero is valid for this POD, including reserved fields that
        // some hosts leave untouched. Only inspect the result after success.
        let mut result: ae::sys::PF_CheckoutResult = unsafe { std::mem::zeroed() };
        let code = unsafe {
            checkout(
                (*i.as_ptr()).effect_ref,
                0,
                id,
                &req,
                time,
                i.time_step(),
                i.time_scale(),
                &mut result,
            )
        };
        if code != 0 {
            return Err(ae::Error::from(code));
        }
        Ok(result)
    };
    let mut dependency = |slot, time| {
        plan_input(slot, base, request, depth, |id, rect| {
            let r = query(id, time, rect)?;
            let bounds = if rect.is_empty() {
                r.max_result_rect
            } else {
                r.result_rect
            };
            Ok(ae::Rect::from(bounds).into())
        })
        .map_err(|e| match e {
            PlanError::Slot => ae::Error::InvalidParms,
            PlanError::Dimensions => ae::Error::OutOfMemory,
            PlanError::Host(e) => e,
        })
    };
    let current = dependency(0, i.current_time())?;
    let result = current.canvas.intersection(request);
    extra.set_max_result_rect(current.canvas.into());
    extra.set_result_rect(result.into());
    if result.is_empty() {
        // Bounds-only requests never acquire temporal frames or rasterize text.
        publish_plan(&mut extra, None);
        return Ok(());
    }
    let mut s = settings(p, i, cache)?;
    s.origin = [current.canvas.left as f32, current.canvas.top as f32];
    s.validate().map_err(|_| ae::Error::InvalidParms)?;
    let mut history = Vec::new();
    for (n, time) in crate::temporal::sample_times(
        i.current_time(),
        i.time_step(),
        crate::analysis::history_count(&s),
    )
    .into_iter()
    .enumerate()
    {
        poll_abort(i)?;
        history.push(dependency(n + 1, time)?);
    }
    publish_plan(
        &mut extra,
        Some(FramePlan {
            settings: s,
            current,
            result,
            history,
        }),
    );
    Ok(())
}

// The pinned layer.bit_depth() unwraps unknown world flags and may silently
// fall back to 8. Use the SDK's raw format code and reject unknown/GPU layouts.
fn world_format(i: ae::InData, layer: &ae::Layer) -> Result<Format, ae::Error> {
    use ae::sys;
    let suite = unsafe {
        // SAFETY: the live AE context owns the basic suite and the SDK
        // name/version below match the requested table for this scope.
        crate::win_nulls::Lease::<sys::PF_WorldSuite2>::new(
            i.pica_basic_suite_ptr(),
            sys::kPFWorldSuite,
            sys::kPFWorldSuiteVersion2 as i32,
        )
    }
    .map_err(|_| ae::Error::InvalidCallback)?;
    let mut code = sys::PF_PixelFormat_INVALID;
    // SAFETY: WorldSuite2 is acquired for this command and the layer remains
    // checked out throughout the synchronous call. The lease releases on error.
    let result = unsafe {
        (*suite.ptr)
            .PF_GetPixelFormat
            .ok_or(ae::Error::InvalidCallback)?(layer.as_ptr(), &mut code)
    };
    if result != 0 {
        return Err(ae::Error::from(result));
    }
    match code {
        sys::PF_PixelFormat_ARGB32 => Ok(Format::Argb8),
        sys::PF_PixelFormat_ARGB64 => Ok(Format::Argb16),
        sys::PF_PixelFormat_ARGB128 => Ok(Format::ArgbFloat),
        _ => Err(ae::Error::BadCallbackParameter),
    }
}

fn layer_rect(layer: &ae::Layer) -> Result<Bounds, ae::Error> {
    // SAFETY: non-null Layer borrowed only within its checkout lifetime.
    let raw = unsafe { &*layer.as_ptr() };
    Bounds::from_size([raw.origin_x, raw.origin_y], raw.width, raw.height)
        .ok_or(ae::Error::BadCallbackParameter)
}
fn native_world(layer: &ae::Layer, format: Format, origin: [i32; 2]) -> Result<World, ae::Error> {
    // SAFETY: only copy the descriptor. Pixel access stays in the checkout scope.
    let raw = unsafe { &*layer.as_ptr() };
    World::new(
        raw.data.cast(),
        raw.width,
        raw.height,
        raw.rowbytes as isize,
        origin,
        format,
    )
    .ok_or(ae::Error::BadCallbackParameter)
}

fn read_pixels(
    i: ae::InData,
    plan: InputPlan,
    input: Option<&ae::Layer>,
    pixels: &mut Vec<core::Pixel>,
) -> Result<[usize; 2], ae::Error> {
    let world = if let Some(layer) = input
        && !plan.valid.is_empty()
        && !layer_rect(layer)?.is_empty()
    {
        let format = world_format(i, layer)?;
        if plan.expected.is_some_and(|expected| format != expected) {
            return Err(ae::Error::BadCallbackParameter);
        }
        let origin = if plan.expected.is_some() {
            [layer.origin().h, layer.origin().v]
        } else {
            [plan.canvas.left, plan.canvas.top]
        };
        Some(native_world(layer, format, origin)?)
    } else {
        None
    };
    poll_abort(i)?;
    // SAFETY: the checkout remains live during decoding. Only Rust-owned
    // storage is shared between successive samples in this one selector.
    unsafe {
        read_canvas(
            world.as_ref(),
            plan.valid,
            plan.canvas,
            pixels,
            || ae::Error::OutOfMemory,
            || poll_abort(i),
        )
    }
}
fn history_boxes(
    i: ae::InData,
    s: &Settings,
    plan: InputPlan,
    current: Bounds,
    input: Option<&ae::Layer>,
    pixels: &mut Vec<core::Pixel>,
) -> Result<Vec<core::Box2>, ae::Error> {
    let canvas = plan.canvas;
    if input.is_none() || canvas.is_empty() || plan.valid.is_empty() {
        return Ok(Vec::new());
    }
    let [w, h] = read_pixels(i, plan, input, pixels)?;
    let mut boxes = run_core(i, |poll| {
        let mut check = || poll();
        let mask = core::mask(pixels, w, h, s, &mut check)?;
        core::detect_min_area(
            &mask,
            w,
            h,
            s.quality,
            s.min_region_area * s.scale[0] * s.scale[1],
            &mut check,
        )
    })?;
    let dx = (i64::from(canvas.left) - i64::from(current.left)) as f32;
    let dy = (i64::from(canvas.top) - i64::from(current.top)) as f32;
    for b in &mut boxes {
        b.x0 += dx;
        b.x1 += dx;
        b.y0 += dy;
        b.y1 += dy;
    }
    Ok(boxes)
}
/// Parameter zero is checked out on the legacy render/export path. Checkin
/// is permitted to invalidate the entire mutable record. The binding's
/// checkin_param takes a shared reference and casts it to a writable pointer.
fn with_input_layer<T>(
    i: ae::InData,
    time: i32,
    step: i32,
    process: impl FnOnce(Option<&ae::Layer>) -> Result<T, ae::Error>,
) -> Result<T, ae::Error> {
    use ae::sys;
    // SAFETY: parameter storage and callback table live through both calls.
    // Zeroing the POD also initializes all unused bytes before submission.
    let mut param: sys::PF_ParamDef = unsafe { std::mem::zeroed() };
    param.param_type = sys::PF_Param_RESERVED;
    let data = unsafe { &*i.as_ptr() };
    let checkout = data
        .inter
        .checkout_param
        .ok_or(ae::Error::InvalidCallback)?;
    let checkin = data.inter.checkin_param.ok_or(ae::Error::InvalidCallback)?;
    let raw = std::ptr::from_mut(&mut param);
    let status = unsafe { checkout(data.effect_ref, 0, time, step, i.time_scale(), raw) };
    if status != 0 {
        return Err(ae::Error::from(status));
    }
    with_checkin(
        || {
            // SAFETY: only inspect the checked-out layer arm before checkin.
            if unsafe { (*raw).param_type } != sys::PF_Param_LAYER {
                return Err(ae::Error::InvalidParms);
            }
            let ptr = unsafe { &raw mut (*raw).u.ld };
            if unsafe { (*ptr).data.is_null() } {
                return process(None);
            }
            let layer = ae::Layer::from_raw(ptr, i.as_ptr(), None);
            process(Some(&layer))
        },
        || {
            // SAFETY: process and its layer borrow have ended, including on unwind.
            let code = unsafe { checkin(data.effect_ref, raw) };
            if code == 0 {
                Ok(())
            } else {
                Err(ae::Error::from(code))
            }
        },
    )
}

fn legacy_history(
    i: ae::InData,
    s: &mut Settings,
    current: Bounds,
    step: i32,
    pixels: &mut Vec<core::Pixel>,
) -> Result<(), ae::Error> {
    if crate::analysis::history_count(s) == 0 {
        return Ok(());
    }
    for time in
        crate::temporal::sample_times(i.current_time(), step, crate::analysis::history_count(s))
    {
        let boxes = with_input_layer(i, time, step, |input| {
            let Some(layer) = input else {
                return Ok(Vec::new());
            };
            let previous = layer_rect(layer)?;
            history_boxes(
                i,
                s,
                InputPlan::legacy(previous),
                current,
                Some(layer),
                pixels,
            )
        })?;
        s.history.push(boxes);
    }
    Ok(())
}
fn prepare_template_labels(
    s: &mut Settings,
    analysis: &crate::analysis::Analysis,
    cache: &Mutex<LabelCache>,
    i: ae::InData,
) -> Result<(), ae::Error> {
    if !crate::typography::system_labels(&s.typography, s.label_mode)
        || s.label_mode == 1
        || !s.text
        || s.typography.opacity == 0.
        || s.show_mask
    {
        return Ok(());
    }
    let key = (s.typography.font as u32)
        | (u32::from(s.typography.bold) << 2)
        | ((s.typography.align as u32) << 3);
    let mut seen = std::collections::HashSet::new();
    let mut bytes = 0usize;
    let mut labels = Vec::new();
    for text in analysis.texts.iter().take(s.typography.max_labels) {
        poll_abort(i)?;
        let label = {
            let mut cache = cache.lock().map_err(|_| ae::Error::BadCallbackParameter)?;
            cache
                .get_or_try_insert_face(text, s.text_scale, key, &s.typography.font_family, || {
                    crate::win_text::rasterize_face(
                        text,
                        s.text_scale,
                        s.typography.font,
                        s.typography.bold,
                        s.typography.align,
                        &s.typography.font_family,
                    )
                })
                .map_err(|_| ae::Error::InvalidParms)?
        };
        if seen.insert(std::sync::Arc::as_ptr(&label) as usize) {
            bytes = bytes
                .checked_add(label.alpha.len())
                .ok_or(ae::Error::OutOfMemory)?;
            if bytes > 32_000_000 {
                return Err(ae::Error::OutOfMemory);
            }
        }
        labels.push(label);
    }
    s.dynamic_labels = labels;
    Ok(())
}
fn sample_export(
    p: &ae::Parameters<Params>,
    i: ae::InData,
) -> Result<crate::coordinate_export::Export, String> {
    let sample = || -> Result<crate::coordinate_export::Export, ae::Error> {
        if i.time_scale() == 0 {
            return Err(ae::Error::InvalidParms);
        }
        let mut s = settings_values(p)?;
        s.scale = preview(i)?.1;
        let mut step = i.time_step();
        if step == 0 {
            step = i.local_time_step();
        }
        if step == 0 {
            let pf = ae::aegp::suites::PFInterface::new()?;
            let layer = pf.effect_layer(i.effect_ref())?;
            let layers = ae::aegp::suites::Layer::new()?;
            let comp = layers.layer_parent_comp(layer)?;
            let fps = ae::aegp::suites::Comp::new()?.comp_framerate(comp)?;
            let clock = i32::try_from(i.time_scale()).map_err(|_| ae::Error::InvalidParms)?;
            let next = i
                .current_time()
                .checked_add(clock)
                .or_else(|| i.current_time().checked_sub(clock))
                .ok_or(ae::Error::InvalidParms)?;
            let a =
                pf.convert_effect_to_comp_time(i.effect_ref(), i.current_time(), i.time_scale())?;
            let b = pf.convert_effect_to_comp_time(i.effect_ref(), next, i.time_scale())?;
            if a.scale == 0 || b.scale == 0 {
                return Err(ae::Error::InvalidParms);
            }
            let comp_delta =
                f64::from(b.value) / f64::from(b.scale) - f64::from(a.value) / f64::from(a.scale);
            let source_delta =
                (f64::from(next) - f64::from(i.current_time())) / f64::from(i.time_scale());
            step = crate::coordinate_export::derive_step(
                i.time_scale(),
                fps,
                source_delta,
                comp_delta,
            )
            .map_err(|_| ae::Error::InvalidParms)?;
        }
        s.time = f64::from(i.current_time()) / f64::from(i.time_scale());
        s.interval = (f64::from(step) / f64::from(i.time_scale())).abs();
        s.frame = f64::from(i.current_time()) / f64::from(step).abs();
        s.time_step_sign = if step < 0 { -1. } else { 1. };
        if s.export.recent {
            s.required_history = s.motion.frames;
        }
        let mut pixels = Vec::new();
        let (canvas, detected) = with_input_layer(i, i.current_time(), step, |input| {
            let layer = input.ok_or(ae::Error::InvalidParms)?;
            let canvas = layer_rect(layer)?;
            s.origin = [canvas.left as f32, canvas.top as f32];
            Ok((
                canvas,
                history_boxes(
                    i,
                    &s,
                    InputPlan::legacy(canvas),
                    canvas,
                    Some(layer),
                    &mut pixels,
                )?,
            ))
        })?;
        legacy_history(i, &mut s, canvas, step, &mut pixels)?;
        drop(pixels);
        let dimensions = canvas.dimensions().ok_or(ae::Error::OutOfMemory)?;
        let analysis = run_core(i, |poll| {
            crate::analysis::from_regions(detected, None, dimensions, &s, &mut || poll())
        })?;
        let mut data =
            crate::coordinate_export::build(&analysis, &s).map_err(|_| ae::Error::InvalidParms)?;
        if let Ok(pf) = ae::aegp::suites::PFInterface::new() {
            for region in &mut data.regions {
                for sample in &mut region.samples {
                    let ticks = sample.time * f64::from(i.time_scale());
                    if ticks.is_finite()
                        && ticks >= f64::from(i32::MIN)
                        && ticks <= f64::from(i32::MAX)
                        && let Ok(time) = pf.convert_effect_to_comp_time(
                            i.effect_ref(),
                            ticks.round() as i32,
                            i.time_scale(),
                        )
                        && time.scale > 0
                    {
                        sample.comp_time = Some(f64::from(time.value) / f64::from(time.scale));
                    }
                }
            }
        }
        Ok(data)
    };
    sample().map_err(|e|format!("Could not sample coordinates: {e:?}. Keep the source layer enabled and use the matching composition."))
}
fn create_nulls(
    p: &ae::Parameters<Params>,
    i: ae::InData,
    runner: std::sync::Arc<crate::win_nulls::Runner>,
) -> Result<(), String> {
    let utility = ae::aegp::suites::Utility::new().map_err(|e| format!("AE scripting: {e:?}"))?;
    if !utility
        .is_scripting_available()
        .map_err(|e| format!("AE scripting: {e:?}"))?
    {
        return Err("AE scripting is unavailable. Export JSX instead.".into());
    }
    // Project suites run only after this explicit UI action, never during rendering.
    let target = (|| -> Result<(i32, u32), ae::Error> {
        let layer = ae::aegp::suites::PFInterface::new()?.effect_layer(i.effect_ref())?;
        let layers = ae::aegp::suites::Layer::new()?;
        let layer_id = layers.layer_id(layer)?;
        let comp = layers.layer_parent_comp(layer)?;
        let item = ae::aegp::suites::Comp::new()?.item_from_comp(comp)?;
        Ok((ae::aegp::suites::Item::new()?.item_id(item)?, layer_id))
    })()
    .map_err(|e| format!("Could not locate the effect layer: {e:?}"))?;
    let data = sample_export(p, i)?;
    let script = crate::coordinate_export::jsx_for_layer(&data, target.0, target.1)?;
    runner.submit(script)
}
// Only USER_CHANGED_PARAM calls AEGP context suites; rendering never does.
fn export_current(
    p: &ae::Parameters<Params>,
    i: ae::InData,
    _cache: &Mutex<LabelCache>,
) -> Result<Option<String>, String> {
    let owner = ae::aegp::suites::Utility::new()
        .and_then(|u| u.main_hwnd())
        .unwrap_or(std::ptr::null_mut());
    let Some((path, format)) = crate::win_export::choose_with_owner(owner.cast())? else {
        return Ok(None);
    };
    let run = sample_export(p, i)?;
    crate::win_export::save(&path, format, &run)?;
    Ok(Some(format!(
        "Exported {} regions to {}. CSV/JSON use layer pixels; run JSX with the original layer selected to create Nulls. Recent-window indices are local to this export.",
        run.regions.len(),
        path.display()
    )))
}

fn render_worlds(
    i: ae::InData,
    s: &Settings,
    plan: InputPlan,
    request: Bounds,
    (input, output): (Option<&ae::Layer>, &mut ae::Layer),
    cache: &Mutex<LabelCache>,
    mut pixels: Vec<core::Pixel>,
) -> Result<String, ae::Error> {
    let started = Instant::now();
    if layer_rect(output)?.is_empty() {
        return Ok("Empty output world\r\n".into());
    }
    let format = world_format(i, output)?;
    if plan.expected.is_some_and(|expected| expected != format) {
        return Err(ae::Error::BadCallbackParameter);
    }
    let canvas = plan.canvas;
    let origin = if plan.expected.is_some() {
        [output.origin().h, output.origin().v]
    } else {
        [canvas.left, canvas.top]
    };
    let mut world = native_world(output, format, origin)?;
    let roi = request.intersection(world.bounds());
    if roi.is_empty() {
        return Ok("Empty output intersection\r\n".into());
    }
    let [w, h] = read_pixels(i, plan, input, &mut pixels)?;
    let mut frame = s.clone();
    let analysis = run_core(i, |poll| {
        crate::analysis::analyze(&pixels, w, h, &frame, &mut || poll())
    })?;
    prepare_template_labels(&mut frame, &analysis, cache, i)?;
    let rendered = run_core(i, |poll| {
        core::render_prepared_owned(pixels, w, h, &frame, &analysis, poll)
    })?;
    // SAFETY: AE grants exclusive output access until return. Input pixels
    // have already been copied. No pointer crosses a checkout/checkin pair.
    unsafe {
        world.write_from(roi, canvas, &rendered.pixels, || poll_abort(i))?;
    }
    Ok(format!(
        "{} CPU, {} bpc\r\nCanvas: {w}x{h} @ {}, {}\r\nOutput ROI: [{}, {}) x [{}, {})\r\nScale: {:.6} x {:.6}\r\nRegions: {}\r\nCurrent frame draw: {} ms\r\nTemporal samples: {} (current detection settings)\r\n",
        if plan.expected.is_some() {
            "SmartFX"
        } else {
            "Legacy"
        },
        format as i16,
        canvas.left,
        canvas.top,
        roi.left,
        roi.right,
        roi.top,
        roi.bottom,
        s.scale[0],
        s.scale[1],
        rendered.boxes.len(),
        started.elapsed().as_millis(),
        s.history.len()
    ))
}

fn run_core<T>(
    i: ae::InData,
    process: impl FnOnce(&mut dyn FnMut() -> bool) -> Result<T, core::RenderError>,
) -> Result<T, ae::Error> {
    let mut abort = None;
    process(&mut || match poll_abort(i) {
        Ok(()) => true,
        Err(e) => {
            abort = Some(e);
            false
        }
    })
    .map_err(|e| {
        abort.unwrap_or(match e {
            core::RenderError::Allocation => ae::Error::OutOfMemory,
            core::RenderError::Cancelled => ae::Error::InterruptCancel,
            core::RenderError::InvalidSettings => ae::Error::InvalidParms,
            core::RenderError::Dimensions => ae::Error::BadCallbackParameter,
        })
    })
}

fn smart_render(
    i: ae::InData,
    extra: ae::SmartRenderExtra,
    cache: &Mutex<LabelCache>,
) -> Result<String, ae::Error> {
    // SAFETY: command-owned descriptor, no access after selector returns.
    let raw = unsafe { extra.as_ref().input.as_ref() }.ok_or(ae::Error::BadCallbackParameter)?;
    let request = Bounds::from(ae::Rect::from(raw.output_request.rect));
    if request.is_empty() {
        return Ok("Bounds only\r\n".into());
    }
    // SAFETY: the pointer was created by publish_plan and remains owned
    // by the host up to delete_plan, which runs after this callback.
    let data = raw.pre_render_data.cast::<Option<FramePlan>>();
    if data.is_null() || !data.is_aligned() {
        return Err(ae::Error::BadCallbackParameter);
    }
    let plan = unsafe { &*data };
    let Some(plan) = plan else {
        return Ok("No pixels requested\r\n".into());
    };
    if Format::from_depth(raw.bitdepth) != plan.current.expected {
        return Err(ae::Error::BadCallbackParameter);
    }
    let roi = plan.result.intersection(request);
    if roi.is_empty() {
        return Ok("No pixels requested\r\n".into());
    }
    // Validate the entire pair before acquiring any pixels. A missing
    // checkin callback cannot be repaired after a successful checkout.
    let callbacks = unsafe { extra.as_ref().cb.as_ref() }.ok_or(ae::Error::BadCallbackParameter)?;
    if callbacks.checkout_layer_pixels.is_none()
        || callbacks.checkin_layer_pixels.is_none()
        || callbacks.checkout_output.is_none()
    {
        return Err(ae::Error::InvalidCallback);
    }
    let cb = extra.callbacks();
    let mut s = plan.settings.clone();
    // One allocation for history and the current frame. No global or TLS
    // cache, and no outstanding lease to drain at GlobalSetdown.
    let mut pixels = Vec::new();
    for &previous in &plan.history {
        poll_abort(i)?;
        if previous.valid.is_empty() {
            s.history.push(Vec::new());
            continue;
        }
        let layer = cb.checkout_layer_pixels(previous.id)?;
        let boxes = with_checkin(
            || {
                history_boxes(
                    i,
                    &s,
                    previous,
                    plan.current.canvas,
                    layer.as_ref(),
                    &mut pixels,
                )
            },
            || cb.checkin_layer_pixels(previous.id),
        )?;
        s.history.push(boxes);
    }
    poll_abort(i)?;
    let id = plan.current.id;
    let input = cb.checkout_layer_pixels(id)?;
    with_checkin(
        || match cb.checkout_output()? {
            Some(mut world) => render_worlds(
                i,
                &s,
                plan.current,
                roi,
                (input.as_ref(), &mut world),
                cache,
                pixels,
            ),
            None => Ok("No output world requested\r\n".into()),
        },
        || cb.checkin_layer_pixels(id),
    )
}

fn update_controls(p: &ae::Parameters<Params>, i: ae::InData) -> Result<(), ae::Error> {
    // Never check out parameters from UPDATE_PARAMS_UI. That selector supplies
    // a real parameter array; absent one, leave UI alone rather than recurse.
    if p.raw_params().is_empty() {
        return Ok(());
    }
    let snapshot = snapshot(p)?;
    let suite = ae::pf::suites::ParamUtils::new()?;
    for (id, _) in controls::values(&snapshot).into_iter().chain([
        (Params::EditLabel, Value::Toggle(false)),
        (Params::EditTemplate, Value::Toggle(false)),
        (Params::ChooseFont, Value::Toggle(false)),
    ]) {
        let index = p.index(id).ok_or(ae::Error::InvalidIndex)?;
        let original = p.raw_params().get(index).ok_or(ae::Error::InvalidIndex)?;
        let disabled = !controls::enabled(&snapshot, id);
        if original.ui_flags().contains(ae::ParamUIFlags::DISABLED) == disabled {
            continue;
        }
        let mut raw = *original.as_ref();
        let mut copy = ae::ParamDef::from_raw(i, &mut raw, Some(index as i32));
        copy.set_ui_flag(ae::ParamUIFlags::DISABLED, disabled);
        suite.update_param_ui(i.effect_ref(), index as i32, &copy)?;
    }
    Ok(())
}

impl Plugin {
    fn record_render(
        &self,
        result: Result<String, ae::Error>,
        started: Instant,
    ) -> Result<(), ae::Error> {
        match result {
            Ok(report) => {
                let report = format!(
                    "{report}Render total including temporal inputs: {} ms\r\n",
                    started.elapsed().as_millis()
                );
                if let Ok(mut last) = self.last.lock() {
                    *last = report;
                }
                // Keep the last failure for support even if the next tile succeeds.
                Ok(())
            }
            Err(error) => {
                if let Ok(mut last) = self.error.lock() {
                    *last = format!("Render: {error:?}");
                }
                Err(error)
            }
        }
    }
}

impl Plugin {
    fn register_params(p: &mut ae::Parameters<Params>) -> Result<(), ae::Error> {
        use Params::*;
        button(p, StyleEditor, "Appearance", "Open Style Studio...")?;
        p.add_group(BakeStart, BakeEnd, "Track Animation", false, |p| {
            button(p, BakeNulls, "Tracked AE Nulls", "Track & Create Nulls...")?;
            button(
                p,
                BakeExport,
                "Tracked Animation Data",
                "Track & Export Animation...",
            )?;
            popup(
                p,
                BakeRange,
                "Analyze Range",
                &["Work Area", "Layer In / Out"],
                1,
            )?;
            popup(
                p,
                BakeStep,
                "Keyframe Step",
                &[
                    "Every Frame",
                    "Every 2 Frames",
                    "Every 3 Frames",
                    "Every 5 Frames",
                ],
                1,
            )?;
            popup(
                p,
                ExportSource,
                "Coordinate Source",
                &["Displayed (Stabilized)", "Detected"],
                1,
            )?;
            float(p, BakeDistance, "Match Distance (px/frame)", 1., 2000., 80.)?;
            check(p, BakePredict, "Predict Motion", true)?;
            float(p, BakeGap, "Allowed Missing Frames", 0., 3., 0.)?;
            float(p, BakeMinFrames, "Minimum Track Samples", 1., 120., 1.)
        })?;
        p.add_group(DetectionStart, DetectionEnd, "Detection", false, |p| {
            color(p, KeyColor, "Key Color", [0, 255, 0])?;
            float(p, Threshold, "Threshold", 0., 100., 10.)?;
            check(p, ShowMask, "Show Mask", false)?;
            check(p, Alpha, "Graphics Only (Alpha)", false)?;
            float(p, Blur, "Blur Strength", 0., 100., 0.)?;
            popup(
                p,
                Quality,
                "Detection Quality",
                &["Extreme", "High", "Standard", "Medium", "Low", "Draft"],
                3,
            )?;
            float(p, MinRegionArea, "Minimum Region Area", 0., 1_000_000., 0.)
        })?;
        p.add_group(BoxStart, BoxEnd, "Bounding Boxes", false, |p| {
            check(p, Boxes, "Enable Bounding Boxes", true)?;
            color(p, BorderColor, "Border Color", [255; 3])?;
            float(p, BorderWidth, "Border Thickness", 0., 100., 1.)?;
            color(p, FillColor, "Fill Color", [0; 3])?;
            float(p, FillOpacity, "Fill Opacity", 0., 100., 0.)?;
            check(p, BoxGaps, "Enable Gaps", false)?;
            float(p, BoxGapSize, "Gap Size", 0., 100., 20.)
        })?;
        p.add_group(TextStart, TextEnd, "Text", false, |p| {
            check(p, Text, "Enable Text", true)?;
            popup(
                p,
                LabelMode,
                "Label Content",
                &[
                    "Coordinates",
                    "Custom Text",
                    "Center Coordinates",
                    "Dimensions",
                    "Region Index",
                    "Box Area (%)",
                    "Normalized Coordinates",
                    "Index + Size",
                    "Speed",
                    "Velocity XY",
                    "Text Template",
                    "Frame + Time",
                ],
                1,
            )?;
            arbitrary::register::<LabelData>(p, "Saved Custom Text")?;
            button(p, EditLabel, "Custom Text", "Edit Text...")?;
            arbitrary::register::<TemplateData>(p, "Saved Template")?;
            button(p, EditTemplate, "Text Template", "Edit Template...")?;
            arbitrary::register::<FontData>(p, "Saved Font")?;
            button(p, ChooseFont, "System Font", "Choose Installed Font...")?;
            check(p, SystemFont, "Use System Font for Data", false)?;
            color(p, TextColor, "Text Color", [255; 3])?;
            float(p, LabelOpacity, "Label Opacity", 0., 100., 100.)?;
            float(p, TextScale, "Font Scale", 0.1, 20., 1.)?;
            p.add_group(PlacementStart, PlacementEnd, "Placement", true, |p| {
                popup(
                    p,
                    LabelPosition,
                    "Label Position",
                    &[
                        "Above",
                        "Inside Top",
                        "Center",
                        "Inside Bottom",
                        "Below",
                        "Left",
                        "Right",
                    ],
                    1,
                )?;
                popup(
                    p,
                    LabelAlign,
                    "Horizontal Align",
                    &["Left", "Center", "Right"],
                    1,
                )?;
                float(p, LabelOffsetX, "Horizontal Offset", -2000., 2000., 0.)?;
                float(p, TextOffset, "Vertical Offset (Up)", -1000., 1000., 4.)?;
                check(p, LabelKeepInFrame, "Keep Labels in Frame", false)?;
                check(p, LabelAvoidOverlap, "Avoid Label Overlap", false)?;
                float(p, LabelMaxCount, "Maximum Labels", 1., 512., 512.)
            })?;
            p.add_group(DesignStart, DesignEnd, "Type and Style", true, |p| {
                popup(
                    p,
                    LabelFont,
                    "Text Font (Quick)",
                    &["Segoe UI", "Consolas", "Bahnschrift", "Arial"],
                    1,
                )?;
                check(p, LabelBold, "Bold Text", false)?;
                popup(
                    p,
                    LabelStyle,
                    "Glyph Style",
                    &["Solid", "Outline", "Dot Matrix", "Scanline"],
                    1,
                )?;
                popup(
                    p,
                    LabelDecoration,
                    "Decoration",
                    &[
                        "None",
                        "HUD Brackets",
                        "Underline",
                        "Leader Callout",
                        "Data Bars",
                    ],
                    1,
                )?;
                float(p, LabelStyleWidth, "Style Thickness", 0.25, 4., 1.)?;
                float(p, LabelTracking, "Data Letter Spacing", 0., 20., 0.)
            })?;
            p.add_group(ReadoutStart, ReadoutEnd, "Procedural Data", true, |p| {
                popup(
                    p,
                    LabelReadout,
                    "Data Format",
                    &[
                        "Top-left XY",
                        "Center XY",
                        "Width x Height",
                        "Region Index",
                        "Box Area (%)",
                        "Index + Size",
                        "Normalized XY",
                    ],
                    1,
                )?;
                popup(
                    p,
                    LabelDecimals,
                    "Number Precision",
                    &["Integer", "1 Decimal", "2 Decimals"],
                    1,
                )?;
                float(
                    p,
                    LabelCoordinateStep,
                    "Coordinate Step (0 = Off)",
                    0.,
                    1000.,
                    0.,
                )
            })?;
            p.add_group(LabelsStart, LabelsEnd, "Text Background", true, |p| {
                check(p, LabelBackground, "Enable Label Background", false)?;
                color(p, LabelBackgroundColor, "Background Color", [0; 3])?;
                float(
                    p,
                    LabelBackgroundOpacity,
                    "Background Opacity",
                    0.,
                    100.,
                    80.,
                )?;
                float(p, LabelPaddingX, "Horizontal Padding", 0., 1000., 4.)?;
                float(p, LabelPaddingY, "Vertical Padding", 0., 1000., 3.)?;
                float(p, LabelRadius, "Corner Radius", 0., 1000., 2.)
            })
        })?;
        p.add_group(MarkerStart, MarkerEnd, "Center Markers", true, |p| {
            check(p, Markers, "Enable Markers", true)?;
            popup(p, MarkerType, "Marker Type", &["Dot", "Plus", "Cross"], 2)?;
            color(p, MarkerColor, "Marker Color", [255; 3])?;
            float(p, MarkerSize, "Marker Size", 0., 1000., 8.)?;
            float(p, MarkerWidth, "Line Thickness", 0., 100., 1.)?;
            p.add_group(MotionStart, MotionEnd, "Motion and Trails", true, |p| {
                check(p, TrailsEnabled, "Enable Trails", false)?;
                popup(
                    p,
                    TrailFrames,
                    "Motion Window",
                    &["1 Frame", "2 Frames", "4 Frames", "8 Frames", "16 Frames"],
                    3,
                )?;
                popup(
                    p,
                    TrailStyle,
                    "Trail Style",
                    &["Solid", "Dashed", "Dots"],
                    1,
                )?;
                color(p, TrailColor, "Motion Color", [255; 3])?;
                float(p, TrailWidth, "Motion Thickness", 0., 20., 1.)?;
                float(p, TrailOpacity, "Motion Opacity", 0., 100., 50.)?;
                float(p, TrailFade, "Trail Fade", 0.25, 4., 1.5)?;
                check(p, VelocityVectors, "Show Velocity Vectors", false)?;
                float(p, VelocityScale, "Vector Scale (Seconds)", 0.01, 2., 0.25)?;
                popup(
                    p,
                    SpeedUnits,
                    "Speed Units",
                    &["Pixels / Second", "Pixels / Frame"],
                    1,
                )
            })
        })?;
        p.add_group(LineStart, LineEnd, "Connections", true, |p| {
            check(p, Lines, "Enable Connection Lines", true)?;
            color(p, LineColor, "Line Color", [255; 3])?;
            float(p, LineOpacity, "Line Opacity", 0., 100., 100.)?;
            float(p, LineWidth, "Line Thickness", 0., 100., 1.)?;
            float(p, Curvature, "Curvature", -1., 1., 0.5)?;
            check(p, Dashed, "Enable Dashed Lines", false)?;
            float(p, DashLength, "Dash Length", 0., 1000., 10.)?;
            float(p, GapLength, "Gap Length", 0., 1000., 5.)?;
            p.add_group(ArrowStart, ArrowEnd, "Arrows", true, |p| {
                check(p, Arrows, "Enable Arrows", false)?;
                float(p, ArrowSize, "Arrow Size", 0., 1000., 8.)?;
                float(p, ArrowAngle, "Arrow Angle", 1., 89., 30.)?;
                float(p, ArrowPosition, "Arrow Position", 0., 100., 50.)?;
                check(p, ArrowFilled, "Filled Arrows", true)
            })
        })?;
        p.add_group(
            StabilityStart,
            StabilityEnd,
            "Motion and Stabilization",
            true,
            |p| {
                check(p, StabilizeEnabled, "Enable Stabilization", false)?;
                float(p, StabilizeStrength, "Smoothing Amount", 0., 100., 70.)?;
                popup(
                    p,
                    StabilizeFrames,
                    "Previous Frames",
                    &["1", "2", "3", "4"],
                    2,
                )?;
                float(p, StabilizeDistance, "Match Distance", 1., 2000., 80.)?;
                popup(
                    p,
                    StabilizeScope,
                    "Apply Smoothing To",
                    &["Labels Only", "Labels + Markers", "All Graphics"],
                    1,
                )
            },
        )?;
        // These non-value group IDs are retained but no longer occupy the UI.
        // add_customized's internal map type is unused for these group placeholders.
        for (id, kind) in [
            (OutputStart, ae::ParamType::GroupStart),
            (OutputEnd, ae::ParamType::GroupEnd),
        ] {
            p.add_customized(id, "Output", ae::NullDef::new(), |param| {
                param.as_mut().param_type = kind.into();
                param.set_ui_flags(ae::ParamUIFlags::INVISIBLE);
                -1
            })?;
        }
        p.add_group(
            PresetsStart,
            PresetsEnd,
            "Settings and Diagnostics",
            false,
            |p| {
                button(p, CopySettings, "Current Settings", "Copy Current Settings")?;
                button(p, PasteSettings, "Clipboard Settings", "Paste Settings")?;
                button(p, ManagePresets, "Presets", "Manage Presets...")?;
                button(
                    p,
                    RestoreDefault,
                    "Common Default",
                    "Restore GlitchTrace Default",
                )?;
                hidden_legacy_button(p, SaveDefault, "Save as My Default")?;
                hidden_legacy_button(p, ApplyDefault, "Apply My Default")?;
                hidden_legacy_button(p, ClearDefault, "Clear My Default")?;
                p.add_group(ExportStart, ExportEnd, "Coordinate Export", true, |p| {
                    popup(
                        p,
                        ExportRange,
                        "Snapshot Range",
                        &["Current Frame", "Recent Motion Window"],
                        1,
                    )?;
                    button(
                        p,
                        CreateNulls,
                        "Snapshot AE Nulls",
                        "Create Snapshot Nulls...",
                    )?;
                    button(p, ExportCoordinates, "Coordinates", "Export Coordinates...")
                })?;
                button(p, Diagnostics, "Diagnostics", "Copy Diagnostic Report")
            },
        )?;
        Ok(())
    }
}
impl AdobePluginGlobal for Plugin {
    fn params_setup(
        &self,
        p: &mut ae::Parameters<Params>,
        _: ae::InData,
        _: ae::OutData,
    ) -> Result<(), ae::Error> {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| Self::register_params(p)))
            .unwrap_or(Err(ae::Error::InternalStructDamaged))
    }
    fn handle_command(
        &mut self,
        cmd: ae::Command,
        in_data: ae::InData,
        out: ae::OutData,
        p: &mut ae::Parameters<Params>,
    ) -> Result<(), ae::Error> {
        // The pinned entry macro converts caught panics to PF_Err_NONE.
        // Return an actual failure for errors inside our selector boundary,
        // never a partially rendered successful frame or raw panic text.
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.command(cmd, in_data, out, p)
        }))
        .unwrap_or_else(|_| {
            if let Ok(mut error) = self.error.lock() {
                *error = "Internal selector failure".into();
            }
            Err(ae::Error::InternalStructDamaged)
        })
    }
}
impl Plugin {
    fn command(
        &mut self,
        cmd: ae::Command,
        in_data: ae::InData,
        mut out: ae::OutData,
        p: &mut ae::Parameters<Params>,
    ) -> Result<(), ae::Error> {
        // Parameters::type_at unwraps missing indices in after-effects 0.4.0.
        if let ae::Command::UserChangedParam { param_index } = &cmd
            && (*param_index == 0 || *param_index >= p.raw_params().len())
        {
            return Err(ae::Error::InvalidIndex);
        }
        match cmd {
            ae::Command::QueryDynamicFlags => {
                let mode = p.get(Params::LabelMode)?.as_popup()?.value();
                let visible = p.get(Params::Text)?.as_checkbox()?.value()
                    && p.get(Params::LabelOpacity)?.as_float_slider()?.value() > 0.;
                let timed = visible
                    && (mode == 12
                        || mode == 11
                            && crate::templates::Template::parse(&template_data(p)?.text)
                                .map_err(|_| ae::Error::InvalidParms)?
                                .needs_time);
                out.set_out_flag(ae::OutFlags::NonParamVary, timed);
            }
            ae::Command::UpdateParamsUi => update_controls(p, in_data)?,
            ae::Command::About => host_message(
                &mut out,
                concat!(
                    "GlitchTrace ",
                    env!("GLITCHTRACE_DISPLAY_VERSION"),
                    "\rColor detection and procedural graphics.\rMade by Nasaat\rCPU SmartFX renderer; 8/16/32 bpc.\rNamed presets and common defaults. Host checks for this version are pending."
                ),
            ),
            ae::Command::Render {
                in_layer,
                mut out_layer,
            } => {
                let started = Instant::now();
                let result = (|| {
                    let mut s = settings(p, in_data, &self.labels)?;
                    let raw_in = unsafe { &*in_layer.as_ptr() };
                    let raw_out = unsafe { &*out_layer.as_ptr() };
                    if raw_in.width < 0
                        || raw_in.height < 0
                        || raw_in.width != raw_out.width
                        || raw_in.height != raw_out.height
                    {
                        return Err(ae::Error::BadCallbackParameter);
                    }
                    let canvas = Bounds::from_size([0, 0], raw_in.width, raw_in.height)
                        .ok_or(ae::Error::BadCallbackParameter)?;
                    let mut pixels = Vec::new();
                    legacy_history(in_data, &mut s, canvas, in_data.time_step(), &mut pixels)?;
                    render_worlds(
                        in_data,
                        &s,
                        InputPlan::legacy(canvas),
                        canvas,
                        (Some(&in_layer), &mut out_layer),
                        &self.labels,
                        pixels,
                    )
                })();
                self.record_render(result, started)?;
            }
            ae::Command::SmartPreRender { extra } => {
                if let Err(e) = pre_render(p, in_data, extra, &self.labels) {
                    if let Ok(mut error) = self.error.lock() {
                        *error = format!("SmartPreRender: {e:?}");
                    }
                    return Err(e);
                }
            }
            ae::Command::SmartRender { extra } => {
                let started = Instant::now();
                self.record_render(smart_render(in_data, extra, &self.labels), started)?;
            }
            ae::Command::ArbitraryCallback { extra } => arbitrary::dispatch(extra)?,
            ae::Command::GlobalSetup => {
                if let Ok(utility) = ae::aegp::suites::Utility::new()
                    && let Ok(id) = utility.register_with_aegp("Nasaat GlitchTrace")
                {
                    match crate::win_nulls::Runner::register(in_data.pica_basic_suite_ptr(), id) {
                        Ok(runner) => {
                            if let Ok(mut stored) = self.nulls.lock() {
                                *stored = Some(runner);
                            }
                        }
                        Err(e) => {
                            if let Ok(mut error) = self.error.lock() {
                                *error = e;
                            }
                        }
                    }
                }
            }
            ae::Command::GlobalSetdown => {
                if let Ok(stored) = self.nulls.lock()
                    && let Some(runner) = stored.as_ref()
                {
                    runner.stop();
                }
            }
            ae::Command::UserChangedParam { param_index }
                if p.type_at(param_index) == Params::ChooseFont =>
            {
                let mut preset = snapshot(p)?;
                let owner = ae::aegp::suites::Utility::new()
                    .and_then(|u| u.main_hwnd())
                    .unwrap_or(std::ptr::null_mut());
                let result = crate::win_font::choose(owner, &preset.settings.typography);
                match result {
                    Ok(Some((family, bold))) => {
                        preset.settings.typography.font_family = family;
                        preset.settings.typography.bold = bold;
                        preset.settings.typography.system_font = true;
                        apply_preset(p, &preset)?;
                        out.set_out_flag(ae::OutFlags::ForceRerender, true);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        host_message(&mut out, &e);
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                    }
                }
            }
            ae::Command::UserChangedParam { param_index }
                if matches!(
                    p.type_at(param_index),
                    Params::LabelFont | Params::LabelBold
                ) =>
            {
                let mut preset = snapshot(p)?;
                preset.settings.typography.system_font = true;
                if p.type_at(param_index) == Params::LabelFont {
                    preset.settings.typography.font_family.clear();
                }
                apply_preset(p, &preset)?;
                out.set_out_flag(ae::OutFlags::ForceRerender, true);
            }
            ae::Command::UserChangedParam { param_index }
                if p.type_at(param_index) == Params::StyleEditor =>
            {
                let owner = ae::aegp::suites::Utility::new()
                    .and_then(|u| u.main_hwnd())
                    .unwrap_or(std::ptr::null_mut());
                match crate::win_style::edit(snapshot(p)?, owner) {
                    Ok(Some(preset)) => {
                        apply_preset(p, &preset)?;
                        out.set_out_flag(ae::OutFlags::ForceRerender, true);
                    }
                    Ok(None) => {}
                    Err(e) => {
                        host_message(&mut out, &e);
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                    }
                }
            }
            ae::Command::UserChangedParam { param_index }
                if matches!(
                    p.type_at(param_index),
                    Params::BakeNulls | Params::BakeExport
                ) =>
            {
                let runner = self
                    .nulls
                    .lock()
                    .map_err(|_| ae::Error::BadCallbackParameter)?
                    .clone();
                let result = runner
                    .ok_or_else(|| "AE idle analysis is unavailable".to_owned())
                    .and_then(|runner| {
                        let preset =
                            snapshot(p).map_err(|e| format!("Read tracking settings: {e:?}"))?;
                        let indices = [
                            Params::KeyColor,
                            Params::Threshold,
                            Params::Blur,
                            Params::Quality,
                            Params::MinRegionArea,
                        ]
                        .map(|id| {
                            p.index(id)
                                .map(|n| n as i32)
                                .ok_or("Detection parameter unavailable")
                        });
                        let mut mapped = [0; 5];
                        for (dest, value) in mapped.iter_mut().zip(indices) {
                            *dest = value?;
                        }
                        let destination = if p.type_at(param_index) == Params::BakeExport {
                            crate::win_tracking::Destination::File
                        } else {
                            crate::win_tracking::Destination::Nulls
                        };
                        runner.submit_scan(crate::win_tracking::capture(
                            in_data,
                            runner.plugin_id(),
                            preset,
                            mapped,
                            destination,
                        )?)
                    });
                if let Err(e) = result {
                    host_message(&mut out, &e);
                    out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                }
            }
            ae::Command::UserChangedParam { param_index }
                if p.type_at(param_index) == Params::CreateNulls =>
            {
                let runner = self
                    .nulls
                    .lock()
                    .map_err(|_| ae::Error::BadCallbackParameter)?
                    .clone();
                let result = runner
                    .ok_or_else(|| {
                        "AE idle scripting is unavailable. Export JSX instead.".to_owned()
                    })
                    .and_then(|runner| create_nulls(p, in_data, runner));
                if let Err(e) = result {
                    host_message(&mut out, &e);
                    out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                }
            }
            ae::Command::UserChangedParam { param_index }
                if p.type_at(param_index) == Params::EditTemplate =>
            {
                let data = template_data(p)?;
                let scale = p.get(Params::TextScale)?.as_float_slider()?.value() as f32;
                let owner = ae::aegp::suites::Utility::new()
                    .and_then(|u| u.main_hwnd())
                    .unwrap_or(std::ptr::null_mut());
                match crate::win_text::edit_template_owned(&data.text, scale, owner.cast()) {
                    Ok(Some(text)) => {
                        Pending::new(TemplateData { schema: 1, text })?.apply(p)?;
                        let mut mode = p.get_mut(Params::LabelMode)?;
                        mode.as_popup_mut()?.set_value(11);
                        mode.set_value_changed();
                        out.set_out_flag(ae::OutFlags::ForceRerender, true);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        host_message(&mut out, &error);
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                    }
                }
            }
            ae::Command::UserChangedParam { param_index }
                if p.type_at(param_index) == Params::ExportCoordinates =>
            {
                match export_current(p, in_data, &self.labels) {
                    Ok(Some(message)) => host_message(&mut out, &message),
                    Ok(None) => {}
                    Err(error) => {
                        host_message(&mut out, &error);
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                    }
                }
            }
            ae::Command::UserChangedParam { param_index }
                if p.type_at(param_index) == Params::EditLabel =>
            {
                let data = label_data(p)?;
                let current = settings_values(p)?;
                let font_scale = current.text_scale;
                let owner = ae::aegp::suites::Utility::new()
                    .and_then(|u| u.main_hwnd())
                    .unwrap_or(std::ptr::null_mut());
                match crate::win_text::edit_for(
                    &data.text,
                    font_scale,
                    current.typography.font,
                    current.typography.bold,
                    current.typography.align,
                    &current.typography.font_family,
                    owner.cast(),
                ) {
                    Ok(Some(text)) => {
                        if let Err(error) = crate::win_text::rasterize_face(
                            &text,
                            font_scale,
                            current.typography.font,
                            current.typography.bold,
                            current.typography.align,
                            &current.typography.font_family,
                        ) {
                            host_message(&mut out, &error);
                            out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                            return Ok(());
                        }
                        replace_label(p, LabelData { schema: 1, text })?;
                        let mut mode = p.get_mut(Params::LabelMode)?;
                        mode.as_popup_mut()?.set_value(2);
                        mode.set_value_changed();
                        out.set_out_flag(ae::OutFlags::ForceRerender, true);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        host_message(&mut out, &error);
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                    }
                }
            }
            ae::Command::UserChangedParam { param_index }
                if matches!(
                    p.type_at(param_index),
                    Params::ManagePresets | Params::RestoreDefault | Params::PasteSettings
                ) =>
            {
                let action = p.type_at(param_index);
                let result: Result<Option<Preset>, String> = (|| match action {
                    Params::ManagePresets => {
                        let owner = ae::aegp::suites::Utility::new()
                            .and_then(|u| u.main_hwnd())
                            .unwrap_or(std::ptr::null_mut());
                        if owner.is_null() {
                            crate::win_presets::manage(
                                snapshot(p).map_err(|e| format!("Read current settings: {e:?}"))?,
                            )
                        } else {
                            crate::win_presets::manage_with_owner(
                                snapshot(p).map_err(|e| format!("Read current settings: {e:?}"))?,
                                owner.cast(),
                            )
                        }
                    }
                    Params::RestoreDefault => Ok(Some(Preset::default())),
                    Params::PasteSettings => Ok(Some(Preset::from_json(read_text()?.as_bytes())?)),
                    _ => unreachable!(),
                })();
                match result {
                    Ok(Some(preset)) => {
                        apply_preset(p, &preset)?;
                        out.set_out_flag(ae::OutFlags::ForceRerender, true);
                    }
                    Ok(None) => {}
                    Err(error) => {
                        host_message(&mut out, &error);
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                    }
                }
            }
            ae::Command::UserChangedParam { param_index }
                if matches!(
                    p.type_at(param_index),
                    Params::CopySettings
                        | Params::SaveDefault
                        | Params::ApplyDefault
                        | Params::ClearDefault
                ) =>
            {
                let action = p.type_at(param_index);
                let result: Result<String, String> = (|| match action {
                    Params::CopySettings => {
                        let preset = snapshot(p).map_err(|e| format!("Read settings: {e:?}"))?;
                        copy_report(&preset.to_json()?)?;
                        Ok("Current settings copied, including custom text. Paste into a message or a text file.".into())
                    }
                    Params::SaveDefault => {
                        let preset = snapshot(p).map_err(|e| format!("Read settings: {e:?}"))?;
                        presets::save(&presets::default_path()?, &preset)
                            .map_err(|e| e.to_string())?;
                        Ok("My Default saved for this Windows account. Use Apply My Default on any GlitchTrace instance. Factory Reset and existing projects retain their original defaults.".into())
                    }
                    Params::ApplyDefault => {
                        let preset = presets::load(&presets::default_path()?)
                            .map_err(|e| e.to_string())?
                            .ok_or("No My Default saved yet. Choose Save as My Default first.")?;
                        apply_preset(p, &preset).map_err(|e| format!("Apply settings: {e:?}"))?;
                        out.set_out_flag(ae::OutFlags::ForceRerender, true);
                        Ok("My Default applied at the current time. Use Undo to revert; animated controls can receive a keyframe.".into())
                    }
                    Params::ClearDefault => {
                        presets::clear(&presets::default_path()?).map_err(|e| e.to_string())?;
                        Ok("My Default cleared. Current effect settings are unchanged; AE Reset restores the original factory settings.".into())
                    }
                    _ => unreachable!(),
                })();
                match result {
                    Ok(message) => host_message(&mut out, &message),
                    Err(error) => {
                        host_message(
                            &mut out,
                            &format!("Could not complete settings action: {error}"),
                        );
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                    }
                }
            }
            ae::Command::UserChangedParam { param_index }
                if p.type_at(param_index) == Params::Diagnostics =>
            {
                let last = self
                    .last
                    .lock()
                    .map(|v| v.clone())
                    .unwrap_or_else(|_| "Render report unavailable\r\n".into());
                let error = self
                    .error
                    .lock()
                    .map(|v| v.clone())
                    .unwrap_or_else(|_| "Error report unavailable".into());
                let action = self
                    .nulls
                    .lock()
                    .ok()
                    .and_then(|r| r.as_ref().map(|r| r.status()))
                    .unwrap_or_else(|| "Null action unavailable".into());
                let scripting = match ae::aegp::suites::Utility::new()
                    .and_then(|u| u.is_scripting_available())
                {
                    Ok(true) => "available".into(),
                    Ok(false) => "disabled in AE Preferences".into(),
                    Err(e) => format!("unavailable ({e:?})"),
                };
                let profile = snapshot(p)
                    .map(|snap| {
                        crate::diagnostics::summarize_instance_settings(
                            &snap.settings,
                            snap.label_content,
                        )
                    })
                    .unwrap_or_else(|e| format!("unavailable ({e:?})"));
                let report = crate::diagnostics::format_effect_report(
                    env!("GLITCHTRACE_DISPLAY_VERSION"),
                    env!("GLITCHTRACE_BUILD_SHA"),
                    &format!("{:?}", in_data.application_id()),
                    &format!("{:?}", in_data.version()),
                    &scripting,
                    &action,
                    &profile,
                    &last,
                    &error,
                );
                match copy_report(&report) {
                    Ok(()) => host_message(
                        &mut out,
                        "Diagnostic report copied. Paste it into the chat.\rFor Windows/GPU details run glitchtrace-diagnostics.exe from the plugin folder.",
                    ),
                    Err(e) => {
                        let saved = crate::diagnostics::save_fallback_report("effect", &report);
                        let msg = match saved {
                            Ok(path) => format!(
                                "Clipboard busy ({e}); saved report to {}.\rRun glitchtrace-diagnostics.exe for GPU/AE install info.",
                                crate::diagnostics::redact_user_paths(&path.display().to_string())
                            ),
                            Err(write_err) => format!(
                                "Could not copy or save diagnostic report: {e}; {write_err}.\rRun glitchtrace-diagnostics.exe from the plugin folder."
                            ),
                        };
                        host_message(&mut out, &msg);
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
