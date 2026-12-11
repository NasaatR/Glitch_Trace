//! AE adapter: stable parameter names/IDs, row-stride-aware pixels, no scene edits.
#![allow(clippy::drop_non_drop, clippy::question_mark)]
use crate::core::{self, Settings};
use crate::frame::{
    WorldLayout, checked_world_layout, overlap_rect, row_byte_offset, with_checkin,
};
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
#[derive(Clone, Debug, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
struct LabelData {
    schema: u16,
    text: String,
}
impl Default for LabelData {
    fn default() -> Self {
        Self {
            schema: 1,
            text: presets::factory().custom_text.clone(),
        }
    }
}
impl ae::ArbitraryData<LabelData> for LabelData {
    fn interpolate(&self, other: &Self, t: f64) -> Self {
        if t >= 1. { other.clone() } else { self.clone() }
    }
}
#[derive(Clone, Debug, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
struct TemplateData {
    schema: u16,
    text: String,
}
impl Default for TemplateData {
    fn default() -> Self {
        Self {
            schema: 1,
            text: crate::templates::DEFAULT.into(),
        }
    }
}
impl ae::ArbitraryData<TemplateData> for TemplateData {
    fn interpolate(&self, other: &Self, t: f64) -> Self {
        if t >= 1. { other.clone() } else { self.clone() }
    }
}
#[derive(Clone, Debug, Default, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
struct FontData {
    family: String,
}
impl ae::ArbitraryData<FontData> for FontData {
    fn interpolate(&self, other: &Self, t: f64) -> Self {
        if t >= 1. { other.clone() } else { self.clone() }
    }
}
fn font_data(p: &ae::Parameters<Params>) -> Result<FontData, ae::Error> {
    let param = p.get(Params::FontValue)?;
    let data = param.as_arbitrary()?.value::<FontData>()?;
    if !crate::typography::valid_family(&data.family) {
        return Err(ae::Error::InvalidParms);
    }
    Ok(data.clone())
}
fn set_font_handle(
    p: &mut ae::Parameters<Params>,
    replacement: ae::Handle<FontData>,
) -> Result<(), ae::Error> {
    let mut param = p.get_mut(Params::FontValue)?;
    let old = unsafe { param.as_mut().u.arb_d.value };
    param.as_mut().u.arb_d.value = ae::Handle::into_raw(replacement);
    param.set_value_changed();
    if !old.is_null() {
        drop(ae::Handle::<FontData>::from_raw(old, true)?);
    }
    Ok(())
}
fn template_data(p: &ae::Parameters<Params>) -> Result<TemplateData, ae::Error> {
    let param = p.get(Params::TemplateValue)?;
    let arb = param.as_arbitrary()?;
    let value = arb.value::<TemplateData>()?;
    if value.schema != 1 {
        return Err(ae::Error::InvalidParms);
    }
    Ok(value.clone())
}
fn set_template_handle(
    p: &mut ae::Parameters<Params>,
    replacement: ae::Handle<TemplateData>,
) -> Result<(), ae::Error> {
    let mut param = p.get_mut(Params::TemplateValue)?;
    let old = unsafe { param.as_mut().u.arb_d.value };
    param.as_mut().u.arb_d.value = ae::Handle::into_raw(replacement);
    param.set_value_changed();
    if !old.is_null() {
        drop(ae::Handle::<TemplateData>::from_raw(old, true)?);
    }
    Ok(())
}
fn label_data(p: &ae::Parameters<Params>) -> Result<LabelData, ae::Error> {
    let param = p.get(Params::LabelValue)?;
    let arb = param.as_arbitrary()?;
    let lock = arb.value::<LabelData>()?;
    if lock.schema != 1 {
        return Err(ae::Error::InvalidParms);
    }
    Ok(lock.clone())
}
fn replace_label(p: &mut ae::Parameters<Params>, data: LabelData) -> Result<(), ae::Error> {
    // Allocate before changing the parameter, preserving the old text on failure.
    let replacement = ae::Handle::new(data)?;
    let mut param = p.get_mut(Params::LabelValue)?;
    let old = unsafe { param.as_mut().u.arb_d.value };
    param.as_mut().u.arb_d.value = ae::Handle::into_raw(replacement);
    param.set_value_changed();
    if !old.is_null() {
        drop(ae::Handle::<LabelData>::from_raw(old, true)?);
    }
    Ok(())
}
#[derive(Default)]
struct Plugin {
    last: Mutex<String>,
    error: Mutex<String>,
    labels: Mutex<LabelCache>,
    nulls: Mutex<Option<std::sync::Arc<crate::win_nulls::Runner>>>,
}
ae::define_effect!(Plugin, (), Params);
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
    // Text disabled or mask preview does not need a GDI mask.
    if s.text && !s.show_mask && p.get(Params::LabelMode)?.as_popup()?.value() == 2 {
        let text = label_data(p)?.text;
        let mut cache = cache.lock().map_err(|_| ae::Error::BadCallbackParameter)?;
        s.custom_label = Some(
            cache
                .get_or_try_insert_face(
                    &text,
                    s.text_scale,
                    (s.typography.font as u32)
                        | (u32::from(s.typography.bold) << 2)
                        | ((s.typography.align as u32) << 3),
                    &s.typography.font_family,
                    || {
                        crate::win_text::rasterize_face(
                            &text,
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
    let dx = i.downsample_x();
    let dy = i.downsample_y();
    if dx.den == 0 || dy.den == 0 || dx.num <= 0 || dy.num <= 0 {
        return Err(ae::Error::InvalidParms);
    }
    s.scale = [dx.num as f32 / dx.den as f32, dy.num as f32 / dy.den as f32];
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
            Some(ae::Handle::new(FontData {
                family: preset.settings.typography.font_family.clone(),
            })?)
        } else {
            None
        };
    let template_replacement = if before.text_template != preset.text_template {
        Some(ae::Handle::new(TemplateData {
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
        set_template_handle(p, replacement)?;
    }
    if let Some(replacement) = font_replacement {
        set_font_handle(p, replacement)?;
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
// All temporal data belongs to this pre-render. No hidden sequence/history cache.
struct HistoryRequest {
    id: u32,
    canvas: ae::Rect,
}
struct FramePlan {
    settings: Settings,
    canvas: ae::Rect,
    history: Vec<HistoryRequest>,
}
fn base_canvas(i: ae::InData, s: &Settings) -> ae::Rect {
    ae::Rect {
        left: 0,
        top: 0,
        right: (i.width().max(0) as f32 * s.scale[0]).ceil() as i32,
        bottom: (i.height().max(0) as f32 * s.scale[1]).ceil() as i32,
    }
}
fn pre_render(
    p: &ae::Parameters<Params>,
    i: ae::InData,
    mut extra: ae::PreRenderExtra,
    cache: &Mutex<LabelCache>,
) -> Result<(), ae::Error> {
    let mut s = settings(p, i, cache)?;
    s.validate().map_err(|_| ae::Error::InvalidParms)?;
    let cb = extra.callbacks();
    let mut req = extra.output_request();
    let output_request: ae::Rect = req.rect.into();
    req.channel_mask = ae::sys::PF_ChannelMask_ARGB as _;
    req.rect = ae::Rect::empty().into();
    let bounds = cb.checkout_layer(0, 0, &req, i.current_time(), i.time_step(), i.time_scale())?;
    let mut canvas = base_canvas(i, &s);
    let upstream: ae::Rect = bounds.max_result_rect.into();
    if !upstream.is_empty() {
        canvas.union(&upstream);
    }
    req.rect = canvas.into();
    cb.checkout_layer(0, 1, &req, i.current_time(), i.time_step(), i.time_scale())?;
    let mut history = Vec::new();
    if crate::analysis::history_count(&s) > 0 {
        for (n, time) in crate::temporal::sample_times(
            i.current_time(),
            i.time_step(),
            crate::analysis::history_count(&s),
        )
        .into_iter()
        .enumerate()
        {
            i.interact().abort()?;
            let bounds_id = 2 + n as i32 * 2;
            let pixel_id = bounds_id + 1;
            req.rect = ae::Rect::empty().into();
            let bounds =
                cb.checkout_layer(0, bounds_id, &req, time, i.time_step(), i.time_scale())?;
            let mut previous = base_canvas(i, &s);
            let upstream: ae::Rect = bounds.max_result_rect.into();
            if !upstream.is_empty() {
                previous.union(&upstream);
            }
            req.rect = previous.into();
            cb.checkout_layer(0, pixel_id, &req, time, i.time_step(), i.time_scale())?;
            history.push(HistoryRequest {
                id: pixel_id as u32,
                canvas: previous,
            });
        }
    }
    let result = ae::Rect {
        left: canvas.left.max(output_request.left),
        top: canvas.top.max(output_request.top),
        right: canvas.right.min(output_request.right),
        bottom: canvas.bottom.min(output_request.bottom),
    };
    extra.set_result_rect(if result.is_empty() {
        ae::Rect::empty()
    } else {
        result
    });
    extra.set_max_result_rect(canvas);
    s.origin = [canvas.left as f32, canvas.top as f32];
    extra.set_pre_render_data(FramePlan {
        settings: s,
        canvas,
        history,
    });
    Ok(())
}

fn world_layout(world: &ae::Layer, bpp: usize) -> Result<WorldLayout, ae::Error> {
    let raw = unsafe { &*world.as_ptr() };
    checked_world_layout(
        raw.width,
        raw.height,
        raw.rowbytes as isize,
        bpp,
        raw.data.is_null(),
    )
    .ok_or(ae::Error::BadCallbackParameter)
}

fn layer_rect(layer: &ae::Layer) -> Result<ae::Rect, ae::Error> {
    let raw = unsafe { &*layer.as_ptr() };
    if raw.width < 0 || raw.height < 0 {
        return Err(ae::Error::BadCallbackParameter);
    }
    let origin = layer.origin();
    Ok(ae::Rect {
        left: origin.h,
        top: origin.v,
        right: origin
            .h
            .checked_add(raw.width)
            .ok_or(ae::Error::InvalidParms)?,
        bottom: origin
            .v
            .checked_add(raw.height)
            .ok_or(ae::Error::InvalidParms)?,
    })
}

fn read_pixels(
    i: ae::InData,
    canvas: ae::Rect,
    input: Option<&ae::Layer>,
    smart: bool,
) -> Result<(usize, usize, Vec<core::Pixel>), ae::Error> {
    let w = usize::try_from(i64::from(canvas.right) - i64::from(canvas.left))
        .map_err(|_| ae::Error::BadCallbackParameter)?;
    let h = usize::try_from(i64::from(canvas.bottom) - i64::from(canvas.top))
        .map_err(|_| ae::Error::BadCallbackParameter)?;
    let depth = input.map_or(8, |world| world.bit_depth());
    if ![8, 16, 32].contains(&depth) {
        return Err(ae::Error::BadCallbackParameter);
    }
    let bpp = match depth {
        32 => 16usize,
        16 => 8,
        _ => 4,
    };
    let count = w.checked_mul(h).ok_or(ae::Error::OutOfMemory)?;
    let mut pixels = Vec::new();
    pixels
        .try_reserve_exact(count)
        .map_err(|_| ae::Error::OutOfMemory)?;
    pixels.resize(count, [0.; 4]);
    let origin = [canvas.left, canvas.top];
    if let Some(world) = input {
        let layout = world_layout(world, bpp)?;
        let (ww, wh, stride) = (layout.width, layout.height, layout.stride);
        if ww > 0 && wh > 0 {
            let data = unsafe { world.data_ptr() };
            let input_origin = if smart {
                [world.origin().h, world.origin().v]
            } else {
                origin
            };
            if let Some(ov) = overlap_rect([w, h], origin, [ww, wh], input_origin) {
                for dy in 0..ov.height {
                    if dy % 16 == 0 {
                        i.interact().abort()?;
                    }
                    let row_offset = row_byte_offset(ov.world_y + dy, stride)
                        .ok_or(ae::Error::BadCallbackParameter)?;
                    let src_row = unsafe { data.offset(row_offset) };
                    let dst_start = (ov.canvas_y + dy) * w + ov.canvas_x;
                    let dst_row = &mut pixels[dst_start..dst_start + ov.width];
                    match depth {
                        32 => {
                            let base = unsafe { src_row.cast::<ae::PixelF32>().add(ov.world_x) };
                            for (dx, dst) in dst_row.iter_mut().enumerate() {
                                let p = unsafe { std::ptr::read_unaligned(base.add(dx)) };
                                *dst = [p.red, p.green, p.blue, p.alpha];
                            }
                        }
                        16 => {
                            let k = 1. / 32768.;
                            let base = unsafe { src_row.cast::<ae::Pixel16>().add(ov.world_x) };
                            for (dx, dst) in dst_row.iter_mut().enumerate() {
                                let p = unsafe { std::ptr::read_unaligned(base.add(dx)) };
                                *dst = [
                                    p.red as f32 * k,
                                    p.green as f32 * k,
                                    p.blue as f32 * k,
                                    p.alpha as f32 * k,
                                ];
                            }
                        }
                        _ => {
                            let k = 1. / 255.;
                            let base = unsafe { src_row.cast::<ae::Pixel8>().add(ov.world_x) };
                            for (dx, dst) in dst_row.iter_mut().enumerate() {
                                let p = unsafe { std::ptr::read_unaligned(base.add(dx)) };
                                *dst = [
                                    p.red as f32 * k,
                                    p.green as f32 * k,
                                    p.blue as f32 * k,
                                    p.alpha as f32 * k,
                                ];
                            }
                        }
                    }
                }
            }
        }
    }
    Ok((w, h, pixels))
}
fn history_boxes(
    i: ae::InData,
    s: &Settings,
    canvas: ae::Rect,
    current: ae::Rect,
    input: Option<&ae::Layer>,
    smart: bool,
) -> Result<Vec<core::Box2>, ae::Error> {
    let (w, h, pixels) = read_pixels(i, canvas, input, smart)?;
    if pixels.is_empty() {
        return Ok(Vec::new());
    }
    let mut abort_error = None;
    let mut abort = || match i.interact().abort() {
        Ok(()) => true,
        Err(e) => {
            abort_error = Some(e);
            false
        }
    };
    let result = (|| {
        let mask = core::mask(&pixels, w, h, s, &mut abort)?;
        core::detect_min_area(
            &mask,
            w,
            h,
            s.quality,
            s.min_region_area * s.scale[0] * s.scale[1],
            &mut abort,
        )
    })();
    let mut boxes = result.map_err(|e| {
        abort_error.unwrap_or(match e {
            core::RenderError::Allocation => ae::Error::OutOfMemory,
            _ => ae::Error::BadCallbackParameter,
        })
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
fn legacy_history(
    i: ae::InData,
    s: &mut Settings,
    current: ae::Rect,
    step: i32,
) -> Result<(), ae::Error> {
    if crate::analysis::history_count(s) == 0 {
        return Ok(());
    }
    for time in
        crate::temporal::sample_times(i.current_time(), step, crate::analysis::history_count(s))
    {
        let param = i.interact().checkout_param(0, time, step, i.time_scale())?;
        let boxes = with_checkin(
            || {
                if unsafe { param.u.ld.data }.is_null() {
                    return Ok(Vec::new());
                }
                let layer = ae::Layer::from_raw(
                    unsafe { &param.u.ld as *const _ as *mut _ },
                    i.as_ptr(),
                    None,
                );
                let previous = layer_rect(&layer)?;
                history_boxes(i, s, previous, current, Some(&layer), true)
            },
            || i.interact().checkin_param(&param),
        )?;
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
        i.interact().abort()?;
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
    (||->Result<crate::coordinate_export::Export,ae::Error>{
        if i.time_scale()==0{return Err(ae::Error::InvalidParms);}
        let mut s=settings_values(p)?;
        let dx=i.downsample_x();let dy=i.downsample_y();
        if dx.den==0||dy.den==0||dx.num<=0||dy.num<=0{return Err(ae::Error::InvalidParms);}
        s.scale=[dx.num as f32/dx.den as f32,dy.num as f32/dy.den as f32];
        let mut step=i.time_step();if step==0{step=i.local_time_step();}
        if step==0{
            let pf=ae::aegp::suites::PFInterface::new()?;let layer=pf.effect_layer(i.effect_ref())?;
            let layers=ae::aegp::suites::Layer::new()?;let comp=layers.layer_parent_comp(layer)?;
            let fps=ae::aegp::suites::Comp::new()?.comp_framerate(comp)?;
            let clock=i32::try_from(i.time_scale()).map_err(|_|ae::Error::InvalidParms)?;
            let next=i.current_time().checked_add(clock).or_else(||i.current_time().checked_sub(clock)).ok_or(ae::Error::InvalidParms)?;
            let a=pf.convert_effect_to_comp_time(i.effect_ref(),i.current_time(),i.time_scale())?;
            let b=pf.convert_effect_to_comp_time(i.effect_ref(),next,i.time_scale())?;
            if a.scale==0||b.scale==0{return Err(ae::Error::InvalidParms);}
            let comp_delta=f64::from(b.value)/f64::from(b.scale)-f64::from(a.value)/f64::from(a.scale);
            let source_delta=(f64::from(next)-f64::from(i.current_time()))/f64::from(i.time_scale());
            step=crate::coordinate_export::derive_step(i.time_scale(),fps,source_delta,comp_delta).map_err(|_|ae::Error::InvalidParms)?;
        }
        s.time=f64::from(i.current_time())/f64::from(i.time_scale());s.interval=(f64::from(step)/f64::from(i.time_scale())).abs();s.frame=f64::from(i.current_time())/f64::from(step).abs();s.time_step_sign=if step<0{-1.}else{1.};
        if s.export.recent{s.required_history=s.motion.frames;}
        let param=i.interact().checkout_param(0,i.current_time(),step,i.time_scale())?;
        let (canvas,detected)=with_checkin(||{
            if unsafe{param.u.ld.data}.is_null(){return Err(ae::Error::InvalidParms);}
            let layer=ae::Layer::from_raw(unsafe{&param.u.ld as *const _ as *mut _},i.as_ptr(),None);
            let canvas=layer_rect(&layer)?;
            s.origin=[canvas.left as f32,canvas.top as f32];
            Ok((canvas,history_boxes(i,&s,canvas,canvas,Some(&layer),true)?))
        },||i.interact().checkin_param(&param))?;
        legacy_history(i,&mut s,canvas,step)?;
        let dimensions=[(i64::from(canvas.right)-i64::from(canvas.left)) as usize,(i64::from(canvas.bottom)-i64::from(canvas.top)) as usize];
        let analysis=crate::analysis::from_regions(detected,None,dimensions,&s,&mut||i.interact().abort().is_ok()).map_err(|_|ae::Error::BadCallbackParameter)?;
        let mut data=crate::coordinate_export::build(&analysis,&s).map_err(|_|ae::Error::InvalidParms)?;
        if let Ok(pf)=ae::aegp::suites::PFInterface::new(){for region in &mut data.regions{for sample in &mut region.samples{
            let ticks=sample.time*f64::from(i.time_scale());if ticks.is_finite()&&ticks>=f64::from(i32::MIN)&&ticks<=f64::from(i32::MAX)&&let Ok(time)=pf.convert_effect_to_comp_time(i.effect_ref(),ticks.round() as i32,i.time_scale())&&time.scale>0{sample.comp_time=Some(f64::from(time.value)/f64::from(time.scale));}
        }}}
        Ok(data)

    })().map_err(|e|format!("Could not sample coordinates: {e:?}. Keep the source layer enabled and use the matching composition."))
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
    canvas: ae::Rect,
    input: Option<&ae::Layer>,
    output: &mut ae::Layer,
    smart: bool,
    cache: &Mutex<LabelCache>,
) -> Result<String, ae::Error> {
    let started = Instant::now();
    let depth = output.bit_depth();
    if ![8, 16, 32].contains(&depth) || input.is_some_and(|world| world.bit_depth() != depth) {
        return Err(ae::Error::BadCallbackParameter);
    }
    let (w, h, pixels) = read_pixels(i, canvas, input, smart)?;
    let count = pixels.len();
    let origin = [canvas.left, canvas.top];
    let rendered = if count == 0 {
        None
    } else {
        let convert = |e, abort: Option<ae::Error>| {
            abort.unwrap_or(match e {
                core::RenderError::Allocation => ae::Error::OutOfMemory,
                _ => ae::Error::BadCallbackParameter,
            })
        };
        let mut frame = s.clone();
        let mut abort_error = None;
        let analysis =
            crate::analysis::analyze(&pixels, w, h, &frame, &mut || match i.interact().abort() {
                Ok(()) => true,
                Err(e) => {
                    abort_error = Some(e);
                    false
                }
            })
            .map_err(|e| convert(e, abort_error))?;
        prepare_template_labels(&mut frame, &analysis, cache, i)?;
        abort_error = None;
        Some(
            core::render_prepared(&pixels, w, h, &frame, &analysis, || {
                match i.interact().abort() {
                    Ok(()) => true,
                    Err(e) => {
                        abort_error = Some(e);
                        false
                    }
                }
            })
            .map_err(|e| convert(e, abort_error))?,
        )
    };
    let bpp = match depth {
        32 => 16usize,
        16 => 8,
        _ => 4,
    };
    let out_layout = world_layout(output, bpp)?;
    let (ow, oh, out_stride) = (out_layout.width, out_layout.height, out_layout.stride);
    if ow > 0 && oh > 0 {
        let out_data = unsafe { output.data_ptr_mut() };
        let output_origin = if smart {
            [output.origin().h, output.origin().v]
        } else {
            origin
        };
        let ov = rendered
            .as_ref()
            .and_then(|_| overlap_rect([w, h], origin, [ow, oh], output_origin));
        for y in 0..oh {
            if y % 16 == 0 {
                i.interact().abort()?;
            }
            let row_offset =
                row_byte_offset(y, out_stride).ok_or(ae::Error::BadCallbackParameter)?;
            let dst_row = unsafe { out_data.offset(row_offset) };
            let Some(ov) = ov.filter(|ov| y >= ov.world_y && y < ov.world_y + ov.height) else {
                unsafe { std::ptr::write_bytes(dst_row, 0, ow * bpp) };
                continue;
            };
            if ov.world_x > 0 {
                unsafe { std::ptr::write_bytes(dst_row, 0, ov.world_x * bpp) };
            }
            let tail = ow - (ov.world_x + ov.width);
            if tail > 0 {
                unsafe {
                    std::ptr::write_bytes(dst_row.add((ov.world_x + ov.width) * bpp), 0, tail * bpp)
                };
            }
            let src_start = (ov.canvas_y + (y - ov.world_y)) * w + ov.canvas_x;
            let src_row = &rendered.as_ref().expect("overlap implies rendered").pixels
                [src_start..src_start + ov.width];
            match depth {
                32 => {
                    let base = unsafe { dst_row.cast::<ae::PixelF32>().add(ov.world_x) };
                    for (dx, &v) in src_row.iter().enumerate() {
                        unsafe {
                            std::ptr::write_unaligned(
                                base.add(dx),
                                ae::PixelF32 {
                                    red: v[0],
                                    green: v[1],
                                    blue: v[2],
                                    alpha: v[3],
                                },
                            );
                        }
                    }
                }
                16 => {
                    let cv = |v: f32| (v.clamp(0., 1.) * 32768.).round() as u16;
                    let base = unsafe { dst_row.cast::<ae::Pixel16>().add(ov.world_x) };
                    for (dx, &v) in src_row.iter().enumerate() {
                        unsafe {
                            std::ptr::write_unaligned(
                                base.add(dx),
                                ae::Pixel16 {
                                    red: cv(v[0]),
                                    green: cv(v[1]),
                                    blue: cv(v[2]),
                                    alpha: cv(v[3]),
                                },
                            );
                        }
                    }
                }
                _ => {
                    let cv = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
                    let base = unsafe { dst_row.cast::<ae::Pixel8>().add(ov.world_x) };
                    for (dx, &v) in src_row.iter().enumerate() {
                        unsafe {
                            std::ptr::write_unaligned(
                                base.add(dx),
                                ae::Pixel8 {
                                    red: cv(v[0]),
                                    green: cv(v[1]),
                                    blue: cv(v[2]),
                                    alpha: cv(v[3]),
                                },
                            );
                        }
                    }
                }
            }
        }
    }
    Ok(format!(
        "Frame: {w}x{h}, {depth} bpc\r\nOrigin: {}, {}\r\nRegions: {}\r\nCurrent frame draw: {} ms\r\nTemporal samples: {} (current detection settings)\r\n",
        origin[0],
        origin[1],
        rendered.as_ref().map_or(0, |r| r.boxes.len()),
        started.elapsed().as_millis(),
        s.history.len()
    ))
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
                if let Ok(mut error) = self.error.lock() {
                    error.clear();
                }
                Ok(())
            }
            Err(error) => {
                if let Ok(mut last) = self.error.lock() {
                    *last = format!("src/host.rs render: {error:?}");
                }
                Err(error)
            }
        }
    }
}

impl AdobePluginGlobal for Plugin {
    fn params_setup(
        &self,
        p: &mut ae::Parameters<Params>,
        _: ae::InData,
        _: ae::OutData,
    ) -> Result<(), ae::Error> {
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
            let mut value = ae::ArbitraryDef::setup(|_| {});
            value.set_default(LabelData::default())?;
            value.set_value(LabelData::default())?;
            p.add_with_flags(
                LabelValue,
                "Saved Custom Text",
                value,
                ae::ParamFlag::CANNOT_TIME_VARY,
                ae::ParamUIFlags::INVISIBLE,
            )?;
            button(p, EditLabel, "Custom Text", "Edit Text...")?;
            let mut template = ae::ArbitraryDef::setup(|_| {});
            template.set_default(TemplateData::default())?;
            template.set_value(TemplateData::default())?;
            p.add_with_flags(
                TemplateValue,
                "Saved Template",
                template,
                ae::ParamFlag::CANNOT_TIME_VARY,
                ae::ParamUIFlags::INVISIBLE,
            )?;
            button(p, EditTemplate, "Text Template", "Edit Template...")?;
            let mut font = ae::ArbitraryDef::setup(|_| {});
            font.set_default(FontData::default())?;
            font.set_value(FontData::default())?;
            p.add_with_flags(
                FontValue,
                "Saved Font",
                font,
                ae::ParamFlag::CANNOT_TIME_VARY,
                ae::ParamUIFlags::INVISIBLE,
            )?;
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
    fn handle_command(
        &mut self,
        cmd: ae::Command,
        in_data: ae::InData,
        mut out: ae::OutData,
        p: &mut ae::Parameters<Params>,
    ) -> Result<(), ae::Error> {
        match cmd {
            ae::Command::QueryDynamicFlags=>{
                let mode=p.get(Params::LabelMode)?.as_popup()?.value();let visible=p.get(Params::Text)?.as_checkbox()?.value()&&p.get(Params::LabelOpacity)?.as_float_slider()?.value()>0.;
                let timed=visible&&(mode==12||mode==11&&crate::templates::Template::parse(&template_data(p)?.text).map_err(|_|ae::Error::InvalidParms)?.needs_time);out.set_out_flag(ae::OutFlags::NonParamVary,timed);
            }
            ae::Command::UpdateParamsUi=>update_controls(p,in_data)?,
            ae::Command::About=>out.set_return_msg(concat!("GlitchTrace ", env!("GLITCHTRACE_DISPLAY_VERSION"), "\rColor detection and procedural graphics.\rMade by Nasaat\rCPU SmartFX renderer; 8/16/32 bpc.\rNamed presets and common defaults. Host checks for this version are pending.")),
            ae::Command::Render{in_layer,mut out_layer}=>{
                let started=Instant::now();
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
                    let canvas = ae::Rect {left: 0, top: 0, right: raw_in.width, bottom: raw_in.height};
                    legacy_history(in_data,&mut s,canvas,in_data.time_step())?;
                    render_worlds(in_data, &s, canvas, Some(&in_layer), &mut out_layer, false,&self.labels)
                })();
                self.record_render(result,started)?;
            }
            ae::Command::SmartPreRender{extra} => pre_render(p, in_data, extra, &self.labels)?,
            ae::Command::SmartRender{extra} => {
                let started=Instant::now();
                let result = (|| {
                    let plan = extra.pre_render_data::<FramePlan>().ok_or(ae::Error::BadCallbackParameter)?;
                    let cb = extra.callbacks();
                    let mut s=plan.settings.clone();
                    for request in &plan.history {
                        let previous=cb.checkout_layer_pixels(request.id)?;
                        let boxes=with_checkin(||history_boxes(in_data,&s,request.canvas,plan.canvas,previous.as_ref(),true),||cb.checkin_layer_pixels(request.id))?;
                        s.history.push(boxes);
                    }
                    let input = cb.checkout_layer_pixels(1)?;
                    with_checkin(|| {
                        let mut output = cb.checkout_output()?;
                        match output.as_mut() {
                            Some(world) => render_worlds(in_data, &s, plan.canvas, input.as_ref(), world, true,&self.labels),
                            None => Ok("No output world requested\r\n".into()),
                        }
                    }, || cb.checkin_layer_pixels(1))
                })();
                self.record_render(result,started)?;
            }
            ae::Command::ArbitraryCallback{mut extra} => {
                extra.dispatch::<LabelData, Params>(Params::LabelValue)?;
                extra.dispatch::<TemplateData,Params>(Params::TemplateValue)?;
                extra.dispatch::<FontData,Params>(Params::FontValue)?;
            }
            ae::Command::GlobalSetup=>{
                if let Ok(utility)=ae::aegp::suites::Utility::new() && let Ok(id)=utility.register_with_aegp("Nasaat GlitchTrace"){
                    match crate::win_nulls::Runner::register(in_data.pica_basic_suite_ptr(),id){Ok(runner)=>{if let Ok(mut stored)=self.nulls.lock(){*stored=Some(runner);}},Err(e)=>{if let Ok(mut error)=self.error.lock(){*error=e;}}}
                }
            }
            ae::Command::GlobalSetdown=>{if let Ok(stored)=self.nulls.lock() && let Some(runner)=stored.as_ref(){runner.stop();}}
            ae::Command::UserChangedParam{param_index} if p.type_at(param_index)==Params::ChooseFont=>{
                let mut preset=snapshot(p)?;
                let owner=ae::aegp::suites::Utility::new().and_then(|u|u.main_hwnd()).unwrap_or(std::ptr::null_mut());
                let result=crate::win_font::choose(owner,&preset.settings.typography);
                match result {Ok(Some((family,bold)))=>{preset.settings.typography.font_family=family;preset.settings.typography.bold=bold;preset.settings.typography.system_font=true;apply_preset(p,&preset)?;out.set_out_flag(ae::OutFlags::ForceRerender,true);},Ok(None)=>{},Err(e)=>{out.set_return_msg(&e);out.set_out_flag(ae::OutFlags::DisplayErrorMessage,true);}}
            }
            ae::Command::UserChangedParam{param_index} if matches!(p.type_at(param_index),Params::LabelFont|Params::LabelBold)=>{
                let mut preset=snapshot(p)?;preset.settings.typography.system_font=true;
                if p.type_at(param_index)==Params::LabelFont{preset.settings.typography.font_family.clear();}
                apply_preset(p,&preset)?;out.set_out_flag(ae::OutFlags::ForceRerender,true);
            }
            ae::Command::UserChangedParam{param_index} if p.type_at(param_index)==Params::StyleEditor=>{
                let owner=ae::aegp::suites::Utility::new().and_then(|u|u.main_hwnd()).unwrap_or(std::ptr::null_mut());
                match crate::win_style::edit(snapshot(p)?,owner){Ok(Some(preset))=>{apply_preset(p,&preset)?;out.set_out_flag(ae::OutFlags::ForceRerender,true);},Ok(None)=>{},Err(e)=>{out.set_return_msg(&e);out.set_out_flag(ae::OutFlags::DisplayErrorMessage,true);}}
            }
            ae::Command::UserChangedParam{param_index} if matches!(p.type_at(param_index),Params::BakeNulls|Params::BakeExport)=>{
                let runner=self.nulls.lock().map_err(|_|ae::Error::BadCallbackParameter)?.clone();
                let result=runner.ok_or_else(||"AE idle analysis is unavailable".to_owned()).and_then(|runner|{
                    let preset=snapshot(p).map_err(|e|format!("Read tracking settings: {e:?}"))?;
                    let indices=[Params::KeyColor,Params::Threshold,Params::Blur,Params::Quality,Params::MinRegionArea].map(|id|p.index(id).map(|n|n as i32).ok_or("Detection parameter unavailable"));
                    let mut mapped=[0;5];for (dest,value) in mapped.iter_mut().zip(indices){*dest=value?;}
                    let destination=if p.type_at(param_index)==Params::BakeExport{crate::win_tracking::Destination::File}else{crate::win_tracking::Destination::Nulls};
                    runner.submit_scan(crate::win_tracking::capture(in_data,runner.plugin_id(),preset,mapped,destination)?)
                });
                if let Err(e)=result{out.set_return_msg(&e);out.set_out_flag(ae::OutFlags::DisplayErrorMessage,true);}
            }
            ae::Command::UserChangedParam{param_index} if p.type_at(param_index)==Params::CreateNulls=>{
                let runner=self.nulls.lock().map_err(|_|ae::Error::BadCallbackParameter)?.clone();
                let result=runner.ok_or_else(||"AE idle scripting is unavailable. Export JSX instead.".to_owned()).and_then(|runner|create_nulls(p,in_data,runner));
                if let Err(e)=result{out.set_return_msg(&e);out.set_out_flag(ae::OutFlags::DisplayErrorMessage,true);}
            }
            ae::Command::UserChangedParam{param_index} if p.type_at(param_index)==Params::EditTemplate=>{
                let data=template_data(p)?;let scale=p.get(Params::TextScale)?.as_float_slider()?.value() as f32;
                let owner=ae::aegp::suites::Utility::new().and_then(|u|u.main_hwnd()).unwrap_or(std::ptr::null_mut());
                match crate::win_text::edit_template_owned(&data.text,scale,owner.cast()){
                    Ok(Some(text))=>{set_template_handle(p,ae::Handle::new(TemplateData{schema:1,text})?)?;let mut mode=p.get_mut(Params::LabelMode)?;mode.as_popup_mut()?.set_value(11);mode.set_value_changed();out.set_out_flag(ae::OutFlags::ForceRerender,true);},
                    Ok(None)=>{},Err(error)=>{out.set_return_msg(&error);out.set_out_flag(ae::OutFlags::DisplayErrorMessage,true);}
                }
            }
            ae::Command::UserChangedParam{param_index} if p.type_at(param_index)==Params::ExportCoordinates=>{
                match export_current(p,in_data,&self.labels){Ok(Some(message))=>out.set_return_msg(&message),Ok(None)=>{},Err(error)=>{out.set_return_msg(&error);out.set_out_flag(ae::OutFlags::DisplayErrorMessage,true);}}
            }
            ae::Command::UserChangedParam{param_index} if p.type_at(param_index)==Params::EditLabel=>{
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
                        if let Err(error)=crate::win_text::rasterize_face(&text,font_scale,current.typography.font,current.typography.bold,current.typography.align,&current.typography.font_family){
                            out.set_return_msg(&error);out.set_out_flag(ae::OutFlags::DisplayErrorMessage,true);return Ok(());
                        }
                        replace_label(p, LabelData { schema: 1, text })?;
                        let mut mode = p.get_mut(Params::LabelMode)?;
                        mode.as_popup_mut()?.set_value(2);
                        mode.set_value_changed();
                        out.set_out_flag(ae::OutFlags::ForceRerender, true);
                    }
                    Ok(None) => {},
                    Err(error) => {
                        out.set_return_msg(&error);
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true);
                    }
                }
            }
            ae::Command::UserChangedParam{param_index} if matches!(p.type_at(param_index),Params::ManagePresets|Params::RestoreDefault|Params::PasteSettings)=>{
                let action=p.type_at(param_index);
                let result:Result<Option<Preset>,String>=(||{
                    match action {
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
                        Params::RestoreDefault=>Ok(Some(Preset::default())),
                        Params::PasteSettings=>Ok(Some(Preset::from_json(read_text()?.as_bytes())?)),
                        _=>unreachable!(),
                    }
                })();
                match result {
                    Ok(Some(preset))=>{
                        apply_preset(p,&preset)?;
                        out.set_out_flag(ae::OutFlags::ForceRerender,true);
                    }
                    Ok(None)=>{},
                    Err(error)=>{out.set_return_msg(&error);out.set_out_flag(ae::OutFlags::DisplayErrorMessage,true);}
                }
            }
            ae::Command::UserChangedParam{param_index} if matches!(p.type_at(param_index), Params::CopySettings | Params::SaveDefault | Params::ApplyDefault | Params::ClearDefault)=>{
                let action = p.type_at(param_index);
                let result: Result<String, String> = (|| {
                    match action {
                        Params::CopySettings => {
                            let preset = snapshot(p).map_err(|e| format!("Read settings: {e:?}"))?;
                            copy_report(&preset.to_json()?)?;
                            Ok("Current settings copied, including custom text. Paste into a message or a text file.".into())
                        }
                        Params::SaveDefault => {
                            let preset = snapshot(p).map_err(|e| format!("Read settings: {e:?}"))?;
                            presets::save(&presets::default_path()?, &preset).map_err(|e| e.to_string())?;
                            Ok("My Default saved for this Windows account. Use Apply My Default on any GlitchTrace instance. Factory Reset and existing projects retain their original defaults.".into())
                        }
                        Params::ApplyDefault => {
                            let preset = presets::load(&presets::default_path()?).map_err(|e| e.to_string())?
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
                    }
                })();
                match result {
                    Ok(message) => out.set_return_msg(&message),
                    Err(error) => { out.set_return_msg(&format!("Could not complete settings action: {error}")); out.set_out_flag(ae::OutFlags::DisplayErrorMessage, true); }
                }
            }
            ae::Command::UserChangedParam{param_index} if p.type_at(param_index)==Params::Diagnostics=>{
                let last=self.last.lock().map(|v|v.clone()).unwrap_or_else(|_|"Render report unavailable\r\n".into());
                let error=self.error.lock().map(|v|v.clone()).unwrap_or_else(|_|"Error report unavailable".into());
                let action=self.nulls.lock().ok().and_then(|r|r.as_ref().map(|r|r.status())).unwrap_or_else(||"Null action unavailable".into());
                let scripting=match ae::aegp::suites::Utility::new().and_then(|u|u.is_scripting_available()){
                    Ok(true)=>"available".into(),
                    Ok(false)=>"disabled in AE Preferences".into(),
                    Err(e)=>format!("unavailable ({e:?})"),
                };
                let profile=snapshot(p)
                    .map(|snap|crate::diagnostics::summarize_instance_settings(&snap.settings,snap.label_content))
                    .unwrap_or_else(|e|format!("unavailable ({e:?})"));
                let report=crate::diagnostics::format_effect_report(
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
                    Ok(())=>out.set_return_msg("Diagnostic report copied. Paste it into the chat.\rFor Windows/GPU details run glitchtrace-diagnostics.exe from the plugin folder."),
                    Err(e)=>{
                        let saved=crate::diagnostics::save_fallback_report("effect",&report);
                        let msg=match saved{
                            Ok(path)=>format!("Clipboard busy ({e}); saved report to {}.\rRun glitchtrace-diagnostics.exe for GPU/AE install info.",crate::diagnostics::redact_user_paths(&path.display().to_string())),
                            Err(write_err)=>format!("Could not copy or save diagnostic report: {e}; {write_err}.\rRun glitchtrace-diagnostics.exe from the plugin folder."),
                        };
                        out.set_return_msg(&msg);
                        out.set_out_flag(ae::OutFlags::DisplayErrorMessage,true);
                    }
                }
            }
            _=>{}
        }
        Ok(())
    }
}
