//! Host-free Style Studio controls and transaction model.
use crate::{
    controls::{self, Value},
    params::Params,
    presets::{LabelContent, Preset},
};
#[derive(Clone, Copy)]
pub enum Kind {
    Toggle,
    Number(f64, f64, f64),
    Choice(&'static [&'static str]),
    Color,
}
#[derive(Clone, Copy)]
pub struct Field {
    pub id: Params,
    pub label: &'static str,
    pub kind: Kind,
}
pub const PAGES: [&str; 6] = ["Text", "Plate", "Boxes", "Markers", "Lines", "Motion"];
pub fn fields(page: usize) -> Vec<Field> {
    use Kind::*;
    use Params::*;
    let data: &[(Params, &str, Kind)] = match page {
        0 => &[
            (Text, "Show labels", Toggle),
            (
                LabelMode,
                "Label content",
                Choice(&[
                    "Coordinates",
                    "Custom Text",
                    "Center XY",
                    "Dimensions",
                    "Region Index",
                    "Area (%)",
                    "Normalized XY",
                    "Index + Size",
                    "Speed",
                    "Velocity XY",
                    "Template",
                    "Frame + Time",
                ]),
            ),
            (TextScale, "Font scale", Number(0.1, 5., 0.1)),
            (LabelOpacity, "Opacity (%)", Number(0., 100., 1.)),
            (
                LabelPosition,
                "Position",
                Choice(&[
                    "Above",
                    "Inside top",
                    "Center",
                    "Inside bottom",
                    "Below",
                    "Left",
                    "Right",
                ]),
            ),
            (
                LabelAlign,
                "Alignment",
                Choice(&["Left", "Center", "Right"]),
            ),
            (LabelOffsetX, "Offset X", Number(-100., 100., 1.)),
            (TextOffset, "Offset Y (up)", Number(-100., 100., 1.)),
            (LabelBold, "Bold", Toggle),
            (LabelKeepInFrame, "Keep in frame", Toggle),
            (LabelAvoidOverlap, "Avoid overlap", Toggle),
            (TextColor, "Text color", Color),
        ],
        1 => &[
            (LabelBackground, "Show plate", Toggle),
            (LabelBackgroundColor, "Plate color", Color),
            (LabelBackgroundOpacity, "Opacity (%)", Number(0., 100., 1.)),
            (LabelPaddingX, "Padding X", Number(0., 50., 0.5)),
            (LabelPaddingY, "Padding Y", Number(0., 50., 0.5)),
            (LabelRadius, "Corner radius", Number(0., 50., 0.5)),
            (
                LabelStyle,
                "Glyph style",
                Choice(&["Solid", "Outline", "Dot Matrix", "Scanline"]),
            ),
            (
                LabelDecoration,
                "Accent",
                Choice(&["None", "HUD brackets", "Underline", "Callout", "Data bars"]),
            ),
            (LabelStyleWidth, "Style thickness", Number(0.25, 4., 0.05)),
            (LabelTracking, "Pixel font spacing", Number(0., 20., 0.5)),
        ],
        2 => &[
            (Boxes, "Show boxes", Toggle),
            (BorderColor, "Border color", Color),
            (BorderWidth, "Border width", Number(0., 20., 0.5)),
            (FillColor, "Fill color", Color),
            (FillOpacity, "Fill opacity (%)", Number(0., 100., 1.)),
            (BoxGaps, "Corner gaps", Toggle),
            (BoxGapSize, "Gap size (%)", Number(0., 100., 1.)),
        ],
        3 => &[
            (Markers, "Show markers", Toggle),
            (MarkerType, "Shape", Choice(&["Dot", "Plus", "Cross"])),
            (MarkerColor, "Marker color", Color),
            (MarkerSize, "Size", Number(0., 100., 1.)),
            (MarkerWidth, "Thickness", Number(0., 10., 0.25)),
        ],
        4 => &[
            (Lines, "Show connections", Toggle),
            (LineColor, "Line color", Color),
            (LineOpacity, "Opacity (%)", Number(0., 100., 1.)),
            (LineWidth, "Thickness", Number(0., 10., 0.25)),
            (Curvature, "Curvature", Number(-1., 1., 0.01)),
            (Dashed, "Dashed", Toggle),
            (DashLength, "Dash length", Number(0., 100., 1.)),
            (GapLength, "Gap length", Number(0., 100., 1.)),
            (Arrows, "Arrowheads", Toggle),
            (ArrowSize, "Arrow size", Number(0., 50., 1.)),
        ],
        _ => &[
            (TrailsEnabled, "Show trails", Toggle),
            (
                TrailStyle,
                "Trail style",
                Choice(&["Solid", "Dashed", "Dots"]),
            ),
            (
                TrailFrames,
                "Motion window",
                Choice(&["1 frame", "2 frames", "4 frames", "8 frames", "16 frames"]),
            ),
            (TrailColor, "Motion color", Color),
            (TrailWidth, "Thickness", Number(0., 20., 0.5)),
            (TrailOpacity, "Opacity (%)", Number(0., 100., 1.)),
            (TrailFade, "Fade", Number(0.25, 4., 0.05)),
            (VelocityVectors, "Velocity vectors", Toggle),
            (VelocityScale, "Vector seconds", Number(0.01, 2., 0.01)),
            (
                SpeedUnits,
                "Speed units",
                Choice(&["Pixels / second", "Pixels / frame"]),
            ),
        ],
    };
    data.iter()
        .map(|(id, label, kind)| Field {
            id: *id,
            label,
            kind: *kind,
        })
        .collect()
}
pub fn get(p: &Preset, id: Params) -> Value {
    controls::values(p)
        .into_iter()
        .find(|(k, _)| *k == id)
        .expect("editor control is registered")
        .1
}
pub fn set(p: &mut Preset, id: Params, value: Value) -> Result<(), String> {
    let mut next = p.clone();
    let s = &mut next.settings;
    use Params::*;
    match value {
        Value::Toggle(v) => match id {
            Text => s.text = v,
            Boxes => s.boxes = v,
            Markers => s.markers = v,
            Lines => s.connections = v,
            BoxGaps => s.gaps = v,
            Dashed => s.dashed = v,
            Arrows => s.arrows = v,
            LabelBackground => s.text_background = v,
            LabelBold => {
                s.typography.bold = v;
                s.typography.system_font = true;
            }
            LabelKeepInFrame => s.typography.keep_in_frame = v,
            LabelAvoidOverlap => s.typography.avoid_overlap = v,
            TrailsEnabled => s.motion.trails = v,
            VelocityVectors => s.motion.vectors = v,
            _ => return Err("Unsupported toggle".into()),
        },
        Value::Number(v) => {
            if !v.is_finite() {
                return Err("Enter a finite number".into());
            }
            let v = v as f32;
            match id {
                TextScale => s.text_scale = v,
                LabelOpacity => s.typography.opacity = v / 100.,
                TextOffset => s.text_offset = v,
                LabelOffsetX => s.typography.offset_x = v,
                LabelBackgroundOpacity => s.text_background_opacity = v / 100.,
                LabelPaddingX => s.text_padding[0] = v,
                LabelPaddingY => s.text_padding[1] = v,
                LabelRadius => s.text_radius = v,
                LabelStyleWidth => s.typography.style_width = v,
                LabelTracking => s.typography.tracking = v,
                BorderWidth => s.border_width = v,
                FillOpacity => s.fill_opacity = v / 100.,
                BoxGapSize => s.gap_size = v / 100.,
                MarkerSize => s.marker_size = v,
                MarkerWidth => s.marker_width = v,
                LineOpacity => s.line_opacity = v / 100.,
                LineWidth => s.line_width = v,
                Curvature => s.curvature = v,
                DashLength => s.dash = v,
                GapLength => s.gap = v,
                ArrowSize => s.arrow_size = v,
                TrailWidth => s.motion.width = v,
                TrailOpacity => s.motion.opacity = v / 100.,
                TrailFade => s.motion.fade = v,
                VelocityScale => s.motion.vector_scale = v,
                _ => return Err("Unsupported number".into()),
            }
        }
        Value::Popup(v) => {
            let v = usize::try_from(v - 1).map_err(|_| "Invalid option")?;
            match id {
                LabelMode => {
                    next.label_content = LabelContent::from_index(v).ok_or("Invalid content")?
                }
                LabelPosition => s.typography.position = v,
                LabelAlign => s.typography.align = v,
                LabelStyle => s.typography.style = v,
                LabelDecoration => s.typography.decoration = v,
                MarkerType => s.marker_type = v,
                TrailStyle => s.motion.style = v,
                TrailFrames => {
                    s.motion.frames = *[1, 2, 4, 8, 16].get(v).ok_or("Invalid motion window")?
                }
                SpeedUnits => s.motion.speed_units = v,
                _ => return Err("Unsupported option".into()),
            }
        }
        Value::Color(c) => {
            let c = [
                f32::from(c[0]) / 255.,
                f32::from(c[1]) / 255.,
                f32::from(c[2]) / 255.,
                1.,
            ];
            match id {
                TextColor => s.text_color = c,
                LabelBackgroundColor => s.text_background_color = c,
                BorderColor => s.border = c,
                FillColor => s.fill = c,
                MarkerColor => s.marker_color = c,
                LineColor => s.line_color = c,
                TrailColor => s.motion.color = c,
                _ => return Err("Unsupported color".into()),
            }
        }
    }
    next.validate()?;
    *p = next;
    Ok(())
}
pub fn reset_look(p: &mut Preset) -> Result<(), String> {
    let factory = Preset::default();
    for page in 0..6 {
        for f in fields(page) {
            set(p, f.id, get(&factory, f.id))?;
        }
    }
    p.settings.typography.font_family.clear();
    p.settings.typography.system_font = false;
    Ok(())
}

pub fn dialog_template() -> Vec<u32> {
    let mut b = Vec::<u8>::new();
    b.extend(0x80c8_08c0u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    for n in [0u16, 0, 650, 365, 0, 0] {
        b.extend(n.to_le_bytes());
    }
    for s in ["GlitchTrace — Style Studio"] {
        for v in s.encode_utf16().chain(Some(0)) {
            b.extend(v.to_le_bytes());
        }
    }
    b.extend(9u16.to_le_bytes());
    for v in "Segoe UI".encode_utf16().chain(Some(0)) {
        b.extend(v.to_le_bytes());
    }
    let mut out = vec![0u32; b.len().div_ceil(4)];
    unsafe {
        std::ptr::copy_nonoverlapping(b.as_ptr(), out.as_mut_ptr().cast(), b.len());
    }
    out
}
