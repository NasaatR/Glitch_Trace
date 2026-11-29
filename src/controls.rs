//! One typed mapping for native defaults and preset application. No host or IO.
use crate::{
    params::Params,
    presets::{LabelContent, Preset},
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Toggle(bool),
    Color([u8; 3]),
    Popup(i32),
}
pub fn values(p: &Preset) -> [(Params, Value); 83] {
    use Params::*;
    use Value::*;
    let s = &p.settings;
    let t = &s.typography;
    let st = &s.stabilization;
    let m = &s.motion;
    let color =
        |v: [f32; 4]| Color([v[0], v[1], v[2]].map(|x| (x.clamp(0., 1.) * 255.).round() as u8));
    let number = |x: f32| Number(f64::from(x));
    [
        (BakeRange, Popup(s.export.bake_range as i32 + 1)),
        (
            BakeStep,
            Popup(
                [1, 2, 3, 5]
                    .iter()
                    .position(|v| *v == s.export.bake_step)
                    .unwrap_or(0) as i32
                    + 1,
            ),
        ),
        (BakeGap, Number(s.export.max_gap as f64)),
        (BakeMinFrames, Number(s.export.min_frames as f64)),
        (BakeDistance, number(s.export.distance)),
        (BakePredict, Toggle(s.export.predict)),
        (KeyColor, color(s.key)),
        (Threshold, number(s.threshold)),
        (ShowMask, Toggle(s.show_mask)),
        (Blur, number(s.blur)),
        (Alpha, Toggle(s.alpha_layer)),
        (Quality, Popup(s.quality as i32 + 1)),
        (Boxes, Toggle(s.boxes)),
        (BorderColor, color(s.border)),
        (BorderWidth, number(s.border_width)),
        (FillColor, color(s.fill)),
        (FillOpacity, number(s.fill_opacity * 100.)),
        (BoxGaps, Toggle(s.gaps)),
        (BoxGapSize, number(s.gap_size * 100.)),
        (Text, Toggle(s.text)),
        (TextColor, color(s.text_color)),
        (TextScale, number(s.text_scale)),
        (TextOffset, number(s.text_offset)),
        (Markers, Toggle(s.markers)),
        (MarkerType, Popup(s.marker_type as i32 + 1)),
        (MarkerColor, color(s.marker_color)),
        (MarkerSize, number(s.marker_size)),
        (MarkerWidth, number(s.marker_width)),
        (Lines, Toggle(s.connections)),
        (LineColor, color(s.line_color)),
        (LineOpacity, number(s.line_opacity * 100.)),
        (LineWidth, number(s.line_width)),
        (Curvature, number(s.curvature)),
        (Dashed, Toggle(s.dashed)),
        (DashLength, number(s.dash)),
        (GapLength, number(s.gap)),
        (Arrows, Toggle(s.arrows)),
        (ArrowSize, number(s.arrow_size)),
        (ArrowAngle, number(s.arrow_angle)),
        (ArrowPosition, number(s.arrow_position * 100.)),
        (ArrowFilled, Toggle(s.arrow_filled)),
        (LabelMode, Popup(p.label_content.index() as i32 + 1)),
        (LabelBackground, Toggle(s.text_background)),
        (LabelBackgroundColor, color(s.text_background_color)),
        (
            LabelBackgroundOpacity,
            number(s.text_background_opacity * 100.),
        ),
        (LabelPaddingX, number(s.text_padding[0])),
        (LabelPaddingY, number(s.text_padding[1])),
        (LabelRadius, number(s.text_radius)),
        (LabelPosition, Popup(t.position as i32 + 1)),
        (LabelAlign, Popup(t.align as i32 + 1)),
        (LabelOffsetX, number(t.offset_x)),
        (LabelKeepInFrame, Toggle(t.keep_in_frame)),
        (LabelAvoidOverlap, Toggle(t.avoid_overlap)),
        (LabelReadout, Popup(t.readout as i32 + 1)),
        (LabelDecimals, Popup(t.decimals as i32 + 1)),
        (LabelCoordinateStep, number(t.coordinate_step)),
        (LabelStyle, Popup(t.style as i32 + 1)),
        (LabelDecoration, Popup(t.decoration as i32 + 1)),
        (LabelOpacity, number(t.opacity * 100.)),
        (LabelStyleWidth, number(t.style_width)),
        (LabelTracking, number(t.tracking)),
        (LabelFont, Popup(t.font as i32 + 1)),
        (SystemFont, Toggle(t.system_font)),
        (LabelBold, Toggle(t.bold)),
        (LabelMaxCount, Number(t.max_labels as f64)),
        (StabilizeEnabled, Toggle(st.enabled)),
        (StabilizeStrength, number(st.strength * 100.)),
        (StabilizeFrames, Popup(st.frames as i32)),
        (StabilizeDistance, number(st.distance)),
        (StabilizeScope, Popup(st.scope as i32 + 1)),
        (MinRegionArea, number(s.min_region_area)),
        (TrailsEnabled, Toggle(m.trails)),
        (
            TrailFrames,
            Popup(
                [1, 2, 4, 8, 16]
                    .iter()
                    .position(|n| *n == m.frames)
                    .unwrap_or(0) as i32
                    + 1,
            ),
        ),
        (TrailWidth, number(m.width)),
        (TrailOpacity, number(m.opacity * 100.)),
        (TrailColor, color(m.color)),
        (TrailFade, number(m.fade)),
        (TrailStyle, Popup(m.style as i32 + 1)),
        (VelocityVectors, Toggle(m.vectors)),
        (VelocityScale, number(m.vector_scale)),
        (SpeedUnits, Popup(m.speed_units as i32 + 1)),
        (ExportRange, Popup(if s.export.recent { 2 } else { 1 })),
        (ExportSource, Popup(s.export.source as i32 + 1)),
    ]
}
pub fn factory_value(id: Params) -> Option<Value> {
    static VALUES: std::sync::OnceLock<[(Params, Value); 83]> = std::sync::OnceLock::new();
    VALUES
        .get_or_init(|| values(crate::presets::factory()))
        .iter()
        .find(|(key, _)| *key == id)
        .map(|(_, value)| *value)
}

/// UI semantics, independent of snapshot version and transient render context.
pub fn same_values(a: &Preset, b: &Preset) -> bool {
    a.custom_text == b.custom_text
        && a.text_template == b.text_template
        && a.settings.typography.font_family == b.settings.typography.font_family
        && values(a) == values(b)
}

/// Cosmetic UI state only. Values are retained when a group is disabled.
pub fn enabled(p: &Preset, id: Params) -> bool {
    use Params::*;
    let s = &p.settings;
    let t = &s.typography;
    let data = !matches!(
        p.label_content,
        LabelContent::CustomText | LabelContent::Template
    );

    let motion = s.motion.trails
        || s.motion.vectors
        || s.text
            && (matches!(
                p.label_content,
                LabelContent::Speed | LabelContent::Velocity
            ) || p.label_content == LabelContent::Template
                && crate::templates::Template::parse(&p.text_template)
                    .is_ok_and(|t| t.needs_motion));
    match id {
        BorderColor | BorderWidth | FillColor | FillOpacity | BoxGaps => s.boxes,
        BoxGapSize => s.boxes && s.gaps,
        EditLabel => s.text && p.label_content == LabelContent::CustomText,
        EditTemplate => s.text && p.label_content == LabelContent::Template,
        LabelFont | LabelBold | ChooseFont | SystemFont => s.text,
        LabelReadout => s.text && p.label_content == LabelContent::Coordinates,
        LabelTracking => s.text && data,
        LabelDecimals | LabelCoordinateStep => {
            s.text
                && (p.label_content == LabelContent::Template
                    || data
                        && (p.label_content != LabelContent::Coordinates
                            || matches!(t.readout, 0 | 1 | 2 | 5)))
        }
        TextColor | TextScale | TextOffset | LabelPosition | LabelAlign | LabelOffsetX
        | LabelKeepInFrame | LabelAvoidOverlap | LabelStyle | LabelDecoration | LabelOpacity
        | LabelMaxCount | LabelBackground => s.text,
        LabelStyleWidth => s.text && (t.style == 1 || t.style == 2 || t.decoration > 0),
        LabelBackgroundColor | LabelBackgroundOpacity | LabelPaddingX | LabelPaddingY => {
            s.text && (s.text_background || t.decoration > 0)
        }
        LabelRadius => s.text && s.text_background,
        MarkerType | MarkerColor | MarkerSize => s.markers,
        MarkerWidth => s.markers && s.marker_type != 0,
        LineColor | LineOpacity | LineWidth | Curvature | Dashed | Arrows => s.connections,
        DashLength | GapLength => s.connections && s.dashed,
        ArrowSize | ArrowAngle | ArrowPosition | ArrowFilled => s.connections && s.arrows,
        StabilizeStrength | StabilizeFrames | StabilizeScope => s.stabilization.enabled,
        StabilizeDistance => s.stabilization.enabled || motion,
        TrailFrames => motion,
        TrailWidth | TrailOpacity | TrailColor => s.motion.trails || s.motion.vectors,
        TrailFade | TrailStyle => s.motion.trails,
        VelocityScale => s.motion.vectors,
        SpeedUnits => {
            s.text
                && matches!(
                    p.label_content,
                    LabelContent::Speed | LabelContent::Velocity | LabelContent::Template
                )
        }
        _ => true,
    }
}

/// Only values which actually differ; applying a text look must not touch other streams.
pub fn changed_values(before: &Preset, after: &Preset) -> Vec<(Params, Value)> {
    values(before)
        .into_iter()
        .zip(values(after))
        .filter_map(|((_, old), (id, new))| (old != new).then_some((id, new)))
        .collect()
}
