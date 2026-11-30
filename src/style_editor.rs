//! Host-free Style Studio controls, color conversions, undo/redo history, and transaction model.
use crate::{
    controls::{self, Value},
    params::Params,
    preset_library::{self, FACTORY_NAME, Library, Store},
    presets::{self, LabelContent, Preset},
    text_looks,
};

#[derive(Clone, Copy)]
pub enum Kind {
    Toggle,
    Number(f64, f64, f64),
    Choice(&'static [&'static str]),
    Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceStyle {
    Segmented,
    Dropdown,
}

#[derive(Clone, Copy)]
pub struct Field {
    pub id: Params,
    pub label: &'static str,
    pub kind: Kind,
}

impl Field {
    /// Interactive selection presentation chosen by cardinality: 2..=5 -> Segmented, >5 -> Dropdown.
    pub const fn choice_style(self) -> Option<ChoiceStyle> {
        match self.kind {
            Kind::Choice(choices) if choices.len() >= 2 && choices.len() <= 5 => {
                Some(ChoiceStyle::Segmented)
            }
            Kind::Choice(_) => Some(ChoiceStyle::Dropdown),
            _ => None,
        }
    }

    /// Visible unit string displayed alongside numeric fields.
    pub const fn unit(self) -> &'static str {
        use Params::*;
        match self.id {
            TextScale | TrailFade => "x",
            LabelOpacity
            | LabelBackgroundOpacity
            | FillOpacity
            | BoxGapSize
            | LineOpacity
            | TrailOpacity => "%",
            LabelOffsetX | TextOffset | LabelPaddingX | LabelPaddingY | LabelRadius
            | LabelStyleWidth | LabelTracking | BorderWidth | MarkerSize | MarkerWidth
            | LineWidth | DashLength | GapLength | ArrowSize | TrailWidth => "px",
            ArrowAngle => "deg",
            VelocityScale => "s",
            _ => "",
        }
    }

    /// Canonical factory default for this field.
    pub fn default_value(self) -> Value {
        controls::factory_value(self.id).unwrap_or_else(|| get(&Preset::default(), self.id))
    }

    /// True if `preset` differs from the bundled GlitchTrace Default on this field.
    pub fn is_modified(self, preset: &Preset) -> bool {
        let cur = get(preset, self.id);
        let def = self.default_value();
        match (cur, def) {
            (Value::Number(a), Value::Number(b)) => (a - b).abs() > 1e-4,
            _ => cur != def,
        }
    }

    /// Compact formatted default value for tooltips and status feedback.
    pub fn format_default(self) -> String {
        match self.default_value() {
            Value::Toggle(true) => "On".into(),
            Value::Toggle(false) => "Off".into(),
            Value::Number(v) => {
                let trimmed = format_number(v);
                let unit = self.unit();
                if unit.is_empty() {
                    trimmed
                } else {
                    format!("{trimmed}{unit}")
                }
            }
            Value::Popup(idx) => match self.kind {
                Kind::Choice(opts) => opts
                    .get((idx - 1).max(0) as usize)
                    .copied()
                    .unwrap_or("Default")
                    .to_owned(),
                _ => idx.to_string(),
            },
            Value::Color(c) => format_hex(c),
        }
    }
}

/// Canonical allowed domain bounds for numeric Style Studio controls (including extended range beyond slider rails).
pub const fn field_bounds(id: Params) -> Option<(f64, f64)> {
    use Params::*;
    match id {
        TextScale => Some((0.1, 20.0)),
        LabelOpacity
        | LabelBackgroundOpacity
        | FillOpacity
        | BoxGapSize
        | LineOpacity
        | TrailOpacity => Some((0.0, 100.0)),
        LabelOffsetX => Some((-2000.0, 2000.0)),
        TextOffset => Some((-1000.0, 1000.0)),
        LabelPaddingX | LabelPaddingY | LabelRadius | MarkerSize | DashLength | GapLength
        | ArrowSize => Some((0.0, 1000.0)),
        LabelStyleWidth | TrailFade => Some((0.25, 4.0)),
        LabelTracking | TrailWidth => Some((0.0, 20.0)),
        BorderWidth | MarkerWidth | LineWidth => Some((0.0, 100.0)),
        Curvature => Some((-1.0, 1.0)),
        ArrowAngle => Some((1.0, 89.0)),
        VelocityScale => Some((0.01, 2.0)),
        _ => None,
    }
}

/// Formats numbers up to 3 decimals without trailing zeros or `-0`.
pub fn format_number(v: f64) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    let s = format!("{v:.3}");
    let out = s.trim_end_matches('0').trim_end_matches('.');
    if out == "-0" || out.is_empty() {
        "0".to_owned()
    } else {
        out.to_owned()
    }
}

/// Parses exact numeric edits with optional unit suffix (`px`, `%`, `x`, `s`, `deg`) and comma decimal support.
pub fn parse_numeric_input(raw: &str, expected_unit: &str) -> Option<f64> {
    let mut s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if !expected_unit.is_empty() && s.len() > expected_unit.len() {
        let tail_idx = s.len() - expected_unit.len();
        if s.is_char_boundary(tail_idx) && s[tail_idx..].eq_ignore_ascii_case(expected_unit) {
            s = s[..tail_idx].trim_end();
        }
    }
    if s.is_empty() {
        return None;
    }
    let normalized = s.replace(',', ".");
    let v = normalized.parse::<f64>().ok()?;
    if !v.is_finite() {
        return None;
    }
    Some(if v == 0.0 { 0.0 } else { v })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepScale {
    Fine,
    Normal,
    Coarse,
}

/// Steps a numeric control cleanly by `delta` (`±1`), scaling `10x` for coarse (`Shift`) or `0.1x` for fine (`Alt`) within domain bounds.
pub fn step_numeric_value(
    id: Params,
    current: f64,
    range: (f64, f64),
    step: f64,
    delta: i32,
    scale: StepScale,
) -> f64 {
    let inc = match scale {
        StepScale::Fine => (step * 0.1).max(0.001),
        StepScale::Normal => step,
        StepScale::Coarse => step * 10.0,
    };
    let (min_b, max_b) = field_bounds(id).unwrap_or(range);
    let raw = (current + f64::from(delta) * inc).clamp(min_b, max_b);
    let precision = if inc < 0.09 { 1000.0 } else { 100.0 };
    let snapped = (raw * precision).round() / precision;
    let clamped = snapped.clamp(min_b, max_b);
    if clamped == 0.0 { 0.0 } else { clamped }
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
            (LabelOpacity, "Opacity", Number(0., 100., 1.)),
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
            (LabelBackgroundOpacity, "Opacity", Number(0., 100., 1.)),
            (LabelPaddingX, "Padding X", Number(0., 50., 0.5)),
            (LabelPaddingY, "Padding Y", Number(0., 50., 0.5)),
            (LabelRadius, "Corner radius", Number(0., 50., 0.5)),
            (
                LabelStyle,
                "Glyph style",
                Choice(&["Solid", "Outline", "Dots", "Scanline"]),
            ),
            (
                LabelDecoration,
                "Accent",
                Choice(&["None", "Brackets", "Line", "Callout", "Bars"]),
            ),
            (LabelStyleWidth, "Style thickness", Number(0.25, 4., 0.05)),
            (LabelTracking, "Letter spacing", Number(0., 20., 0.5)),
        ],
        2 => &[
            (Boxes, "Show boxes", Toggle),
            (BorderColor, "Border color", Color),
            (BorderWidth, "Border width", Number(0., 20., 0.5)),
            (FillColor, "Fill color", Color),
            (FillOpacity, "Fill opacity", Number(0., 100., 1.)),
            (BoxGaps, "Corner gaps", Toggle),
            (BoxGapSize, "Gap size", Number(0., 100., 1.)),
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
            (LineOpacity, "Opacity", Number(0., 100., 1.)),
            (LineWidth, "Thickness", Number(0., 10., 0.25)),
            (Curvature, "Curvature", Number(-1., 1., 0.01)),
            (Dashed, "Dashed", Toggle),
            (DashLength, "Dash length", Number(0., 100., 1.)),
            (GapLength, "Gap length", Number(0., 100., 1.)),
            (Arrows, "Arrowheads", Toggle),
            (ArrowSize, "Arrow size", Number(0., 50., 1.)),
            (ArrowAngle, "Arrow angle", Number(1., 89., 1.)),
            (ArrowFilled, "Filled arrows", Toggle),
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
                Choice(&["1f", "2f", "4f", "8f", "16f"]),
            ),
            (TrailColor, "Motion color", Color),
            (TrailWidth, "Thickness", Number(0., 20., 0.5)),
            (TrailOpacity, "Opacity", Number(0., 100., 1.)),
            (TrailFade, "Fade", Number(0.25, 4., 0.05)),
            (VelocityVectors, "Velocity vectors", Toggle),
            (VelocityScale, "Vector scale", Number(0.01, 2., 0.01)),
            (SpeedUnits, "Speed units", Choice(&["px / s", "px / f"])),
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
            ArrowFilled => s.arrow_filled = v,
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
            if let Some((lo, hi)) = field_bounds(id)
                && (v < lo || v > hi)
            {
                let unit = fields(0)
                    .into_iter()
                    .chain(fields(1))
                    .chain(fields(2))
                    .chain(fields(3))
                    .chain(fields(4))
                    .chain(fields(5))
                    .find(|f| f.id == id)
                    .map_or("", Field::unit);
                return Err(format!(
                    "Enter {}..={}{}",
                    format_number(lo),
                    format_number(hi),
                    unit
                ));
            }
            let v = if v == 0.0 { 0.0 } else { v as f32 };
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
                ArrowAngle => s.arrow_angle = v,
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

/// Resets a single parameter to its bundled GlitchTrace Default while preserving unrelated values.
pub fn reset_field(p: &mut Preset, id: Params) -> Result<(), String> {
    let factory = Preset::default();
    if id == Params::LabelBold {
        p.settings.typography.bold = factory.settings.typography.bold;
        p.validate()?;
        return Ok(());
    }
    set(p, id, get(&factory, id))
}

/// Resets all fields belonging to a single Style Studio page (`0..6`).
pub fn reset_page(p: &mut Preset, page: usize) -> Result<(), String> {
    let mut next = p.clone();
    for f in fields(page) {
        reset_field(&mut next, f.id)?;
    }
    if page == 0 {
        next.settings.typography.font_family.clear();
        next.settings.typography.system_font = false;
    }
    next.validate()?;
    *p = next;
    Ok(())
}

/// Resets all six appearance pages to GlitchTrace Default, preserving detection and custom/template raw text.
pub fn reset_look(p: &mut Preset) -> Result<(), String> {
    let factory = Preset::default();
    let mut next = p.clone();
    for page in 0..6 {
        for f in fields(page) {
            set(&mut next, f.id, get(&factory, f.id))?;
        }
    }
    next.settings.typography.font_family.clear();
    next.settings.typography.system_font = false;
    next.validate()?;
    *p = next;
    Ok(())
}

/// Reverts system font choice back to the built-in 5x7 pixel lettering.
pub fn reset_text_font(p: &mut Preset) {
    p.settings.typography.font_family.clear();
    p.settings.typography.system_font = false;
    p.settings.typography.bold = false;
}

/// Counts fields on `page` whose values differ between `a` and `b`.
pub fn page_diff_count(a: &Preset, b: &Preset, page: usize) -> usize {
    let mut count = fields(page)
        .into_iter()
        .filter(|f| match (get(a, f.id), get(b, f.id)) {
            (Value::Number(x), Value::Number(y)) => (x - y).abs() > 1e-4,
            (x, y) => x != y,
        })
        .count();
    if page == 0 {
        if a.settings.typography.font_family != b.settings.typography.font_family
            || a.settings.typography.system_font != b.settings.typography.system_font
        {
            count += 1;
        }
        if a.custom_text != b.custom_text {
            count += 1;
        }
        if a.text_template != b.text_template {
            count += 1;
        }
    }
    count
}

/// Categorized difference summary between two presets for pre-flight Snapshot previews.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiffSummary {
    pub total: usize,
    pub text: usize,
    pub plate: usize,
    pub boxes: usize,
    pub markers: usize,
    pub lines: usize,
    pub motion: usize,
    pub detection: usize,
    pub tracking: usize,
}

impl DiffSummary {
    pub fn format_compact(&self) -> String {
        if self.total == 0 {
            return "matches current".into();
        }
        let mut parts = Vec::new();
        for (name, count) in [
            ("Text", self.text),
            ("Plate", self.plate),
            ("Boxes", self.boxes),
            ("Markers", self.markers),
            ("Lines", self.lines),
            ("Motion", self.motion),
            ("Detection", self.detection),
            ("Tracking", self.tracking),
        ] {
            if count > 0 {
                parts.push(format!("{name}: {count}"));
            }
        }
        let word = if self.total == 1 { "field" } else { "fields" };
        if parts.is_empty() {
            format!("{} {word} changed", self.total)
        } else {
            format!("{} {word} changed ({})", self.total, parts.join(", "))
        }
    }
}

/// Computes categorized semantic differences between `a` and `b` matching `preset_diff_count`.
pub fn preset_diff_summary(a: &Preset, b: &Preset) -> DiffSummary {
    use Params::*;
    let mut out = DiffSummary::default();
    for ((id, x), (_, y)) in controls::values(a).into_iter().zip(controls::values(b)) {
        let differed = match (x, y) {
            (Value::Number(u), Value::Number(v)) => (u - v).abs() > 1e-4,
            (u, v) => u != v,
        };
        if !differed {
            continue;
        }
        out.total += 1;
        match id {
            Text | LabelMode | TextColor | TextScale | TextOffset | LabelPosition | LabelAlign
            | LabelOffsetX | LabelKeepInFrame | LabelAvoidOverlap | LabelReadout
            | LabelDecimals | LabelCoordinateStep | LabelOpacity | LabelFont | SystemFont
            | LabelBold | LabelMaxCount => out.text += 1,
            LabelBackground
            | LabelBackgroundColor
            | LabelBackgroundOpacity
            | LabelPaddingX
            | LabelPaddingY
            | LabelRadius
            | LabelStyle
            | LabelDecoration
            | LabelStyleWidth
            | LabelTracking => out.plate += 1,
            Boxes | BorderColor | BorderWidth | FillColor | FillOpacity | BoxGaps | BoxGapSize => {
                out.boxes += 1
            }
            Markers | MarkerType | MarkerColor | MarkerSize | MarkerWidth => out.markers += 1,
            Lines | LineColor | LineOpacity | LineWidth | Curvature | Dashed | DashLength
            | GapLength | Arrows | ArrowSize | ArrowAngle | ArrowPosition | ArrowFilled => {
                out.lines += 1
            }
            TrailsEnabled | TrailFrames | TrailStyle | TrailColor | TrailWidth | TrailOpacity
            | TrailFade | VelocityVectors | VelocityScale | SpeedUnits => out.motion += 1,
            KeyColor | Threshold | ShowMask | Alpha | Blur | Quality | MinRegionArea => {
                out.detection += 1
            }
            StabilizeEnabled | StabilizeStrength | StabilizeFrames | StabilizeDistance
            | StabilizeScope | BakeRange | BakeStep | BakeGap | BakeMinFrames | BakeDistance
            | BakePredict | ExportRange | ExportSource => out.tracking += 1,
            _ => out.text += 1,
        }
    }
    if a.custom_text != b.custom_text {
        out.total += 1;
        out.text += 1;
    }
    if a.text_template != b.text_template {
        out.total += 1;
        out.text += 1;
    }
    if a.settings.typography.font_family != b.settings.typography.font_family {
        out.total += 1;
        out.text += 1;
    }
    out
}

/// Transfers visual appearance across Text/Plate/Boxes/Markers/Lines/Motion from `incoming` onto `current`,
/// preserving Detection, Stabilization, Tracking/Export, and the active label content & raw text/template.
pub fn merge_appearance_look(current: &Preset, incoming: &Preset) -> Result<Preset, String> {
    current.validate()?;
    incoming.validate()?;
    let mut next = incoming.clone();
    next.settings.key = current.settings.key;
    next.settings.threshold = current.settings.threshold;
    next.settings.show_mask = current.settings.show_mask;
    next.settings.alpha_layer = current.settings.alpha_layer;
    next.settings.blur = current.settings.blur;
    next.settings.quality = current.settings.quality;
    next.settings.min_region_area = current.settings.min_region_area;
    next.settings.stabilization = current.settings.stabilization.clone();
    next.settings.export = current.settings.export.clone();
    next.label_content = current.label_content;
    next.custom_text = current.custom_text.clone();
    next.text_template = current.text_template.clone();
    next.settings.label_mode = current.settings.label_mode;
    next.settings.custom_text = current.settings.custom_text.clone();
    next.settings.template = current.settings.template.clone();
    next.validate()?;
    Ok(next)
}

/// Counts total semantic differences across all 83 controls and raw text/font properties.
pub fn preset_diff_count(a: &Preset, b: &Preset) -> usize {
    preset_diff_summary(a, b).total
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PresetSource {
    Factory,
    MyDefault,
    TextLook(usize),
    Saved { id: String },
}

#[derive(Clone, Debug)]
pub struct PresetEntry {
    pub source: PresetSource,
    pub name: String,
    pub badge: &'static str,
    pub preset: Option<Preset>,
}

/// Builds the ordered Style Studio preset catalog (`Factory`, `My Default`, `Text Looks`, and saved library).
pub fn catalog(my_default: Option<Preset>, library: &Library) -> Vec<PresetEntry> {
    let mut entries = vec![PresetEntry {
        source: PresetSource::Factory,
        name: FACTORY_NAME.into(),
        badge: "Factory",
        preset: Some(Preset::default()),
    }];
    if let Some(def) = my_default {
        entries.push(PresetEntry {
            source: PresetSource::MyDefault,
            name: "My Default".into(),
            badge: "Default",
            preset: Some(def),
        });
    }
    for (idx, &name) in text_looks::NAMES.iter().enumerate() {
        entries.push(PresetEntry {
            source: PresetSource::TextLook(idx),
            name: name.into(),
            badge: "Look",
            preset: None,
        });
    }
    for saved in &library.presets {
        entries.push(PresetEntry {
            source: PresetSource::Saved {
                id: saved.id.clone(),
            },
            name: saved.name.clone(),
            badge: "Saved",
            preset: Some(saved.preset.clone()),
        });
    }
    entries
}

/// Loads user `MyDefault.json` and `Presets.json` safely without throwing on absent files.
pub fn load_catalog() -> Vec<PresetEntry> {
    let my_default = presets::default_path()
        .ok()
        .and_then(|p| presets::load(&p).ok().flatten());
    let library = preset_library::path()
        .ok()
        .and_then(|p| Store::open(p, None).ok())
        .map(|s| s.library)
        .unwrap_or_default();
    catalog(my_default, &library)
}

/// Applies a catalog entry over `current` (`TextLook` preserves detection/geometry; others load the full snapshot).
pub fn apply_catalog_entry(entry: &PresetEntry, current: &Preset) -> Result<Preset, String> {
    match &entry.source {
        PresetSource::TextLook(idx) => {
            let next = text_looks::apply(current, *idx).ok_or("Invalid text look")?;
            next.validate()?;
            Ok(next)
        }
        _ => {
            let next = entry
                .preset
                .clone()
                .ok_or_else(|| "Preset payload is unavailable".to_owned())?;
            next.validate()?;
            Ok(next)
        }
    }
}

/// Finds the matching full-preset catalog index (Factory, My Default, or Saved) for `draft`.
pub fn matching_catalog_index(entries: &[PresetEntry], draft: &Preset) -> Option<usize> {
    entries.iter().position(|e| {
        e.preset
            .as_ref()
            .is_some_and(|p| controls::same_values(p, draft))
    })
}

/// Steps cleanly through catalog indices with wrap-around for Prev/Next audition buttons.
pub fn step_catalog_index(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let next = match current {
        Some(idx) => (idx as isize + delta).rem_euclid(len as isize) as usize,
        None => {
            if delta >= 0 {
                0
            } else {
                len - 1
            }
        }
    };
    Some(next)
}

pub fn format_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Parses `#RRGGBB`, `#RRGGBBAA`, `RRGGBB`, `0xRRGGBB`, `#RGB`, `RGB`, `rgb(r,g,b)`, `rgba(r,g,b,a)`, `R,G,B`, or float `0.0..=1.0` triplets into `[u8; 3]`.
pub fn parse_hex_or_rgb(raw: &str) -> Option<[u8; 3]> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let hex_cand = trimmed
        .strip_prefix('#')
        .or_else(|| trimmed.strip_prefix("0x"))
        .or_else(|| trimmed.strip_prefix("0X"));
    let hex = hex_cand.unwrap_or(trimmed);
    if (hex.len() == 6 || hex.len() == 8) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        return Some([r, g, b]);
    }
    if hex_cand.is_none_or(|_| trimmed.starts_with('#'))
        && hex.len() == 3
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        let mut out = [0u8; 3];
        for (i, ch) in hex.as_bytes().iter().enumerate() {
            let nib = u8::from_str_radix(std::str::from_utf8(&[*ch]).ok()?, 16).ok()?;
            out[i] = nib * 17;
        }
        return Some(out);
    }
    if !trimmed.starts_with('#') {
        let lower = trimmed.to_ascii_lowercase();
        if let Some(inner) = lower
            .strip_prefix("rgba(")
            .or_else(|| lower.strip_prefix("rgb("))
            .and_then(|s| s.strip_suffix(')'))
        {
            let parts: Vec<&str> = inner
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|p| !p.is_empty())
                .collect();
            let expect = if lower.starts_with("rgba(") { 4 } else { 3 };
            if parts.len() == expect {
                if expect == 4 {
                    let a = parts[3].parse::<f64>().ok()?;
                    if !a.is_finite() || a < 0.0 {
                        return None;
                    }
                }
                let r = parts[0].parse::<u8>().ok()?;
                let g = parts[1].parse::<u8>().ok()?;
                let b = parts[2].parse::<u8>().ok()?;
                return Some([r, g, b]);
            }
            return None;
        }
        let parts: Vec<&str> = trimmed
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() == 3 {
            if parts.iter().any(|p| p.contains('.')) {
                let mut out = [0u8; 3];
                for (i, part) in parts.iter().enumerate() {
                    let v = part.parse::<f64>().ok()?;
                    if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                        return None;
                    }
                    out[i] = (v * 255.0).round().clamp(0.0, 255.0) as u8;
                }
                return Some(out);
            }
            let r = parts[0].parse::<u8>().ok()?;
            let g = parts[1].parse::<u8>().ok()?;
            let b = parts[2].parse::<u8>().ok()?;
            return Some([r, g, b]);
        }
    }
    None
}

/// Converts sRGB `[0..255; 3]` to `(hue_deg [0..360), sat [0..1], val [0..1])`.
pub fn rgb_to_hsv(rgb: [u8; 3]) -> (f32, f32, f32) {
    let r = f32::from(rgb[0]) / 255.0;
    let g = f32::from(rgb[1]) / 255.0;
    let b = f32::from(rgb[2]) / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let v = max;
    let s = if max <= 0.0 { 0.0 } else { d / max };
    let mut h = if d <= 1e-6 {
        0.0
    } else if (max - r).abs() <= 1e-6 {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() <= 1e-6 {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    if h >= 360.0 {
        h -= 360.0;
    }
    (h, s, v)
}

/// Converts `(hue_deg, sat [0..1], val [0..1])` to sRGB `[0..255; 3]`.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (rp, gp, bp) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [
        ((rp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((gp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((bp + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

/// Bounded Undo / Redo snapshot history for Style Studio drafts.
pub struct HistoryStack {
    undo: Vec<Preset>,
    redo: Vec<Preset>,
    cap: usize,
}

impl HistoryStack {
    pub fn new(cap: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            cap: cap.max(1),
        }
    }

    pub fn record(&mut self, prev: Preset, next: &Preset) {
        if controls::same_values(&prev, next) {
            return;
        }
        if self.undo.len() >= self.cap {
            self.undo.remove(0);
        }
        self.undo.push(prev);
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self, current: &Preset) -> Option<Preset> {
        let prev = self.undo.pop()?;
        if self.redo.len() >= self.cap {
            self.redo.remove(0);
        }
        self.redo.push(current.clone());
        Some(prev)
    }

    pub fn redo(&mut self, current: &Preset) -> Option<Preset> {
        let next = self.redo.pop()?;
        if self.undo.len() >= self.cap {
            self.undo.remove(0);
        }
        self.undo.push(current.clone());
        Some(next)
    }
}

pub const VIRTUAL_W: f32 = 1080.0;
pub const VIRTUAL_H: f32 = 626.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewScene {
    Trio,
    Cluster,
    Edges,
}

impl PreviewScene {
    pub const fn cycle(self) -> Self {
        match self {
            Self::Trio => Self::Cluster,
            Self::Cluster => Self::Edges,
            Self::Edges => Self::Trio,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Trio => "Scene: Trio",
            Self::Cluster => "Scene: Cluster",
            Self::Edges => "Scene: Edges",
        }
    }

    /// Generates `(current_boxes, 16_frame_history)` on a `640x400` synthetic canvas.
    pub fn sample(self) -> (Vec<crate::core::Box2>, Vec<Vec<crate::core::Box2>>) {
        use crate::core::Box2;
        let mk = |x: f32, y: f32, w: f32, h: f32| Box2 {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
        };
        match self {
            Self::Trio => {
                let boxes = vec![
                    mk(110., 125., 82., 62.),
                    mk(335., 215., 82., 62.),
                    mk(480., 100., 82., 62.),
                ];
                let history = (1..=16)
                    .map(|age| {
                        let n = age as f32;
                        vec![
                            mk(110. - n * 4., 125. - n, 82., 62.),
                            mk(335. + n * 3., 215. - n * 2., 82., 62.),
                            mk(480. - n * 2., 100. + n, 82., 62.),
                        ]
                    })
                    .collect();
                (boxes, history)
            }
            Self::Cluster => {
                let boxes = vec![
                    mk(165., 108., 72., 52.),
                    mk(224., 136., 76., 54.),
                    mk(288., 116., 68., 48.),
                    mk(246., 212., 84., 56.),
                    mk(352., 196., 74., 52.),
                ];
                let history = (1..=16)
                    .map(|age| {
                        let n = age as f32;
                        vec![
                            mk(165. - n * 2.5, 108. + n * 0.8, 72., 52.),
                            mk(224. - n * 1.5, 136. - n * 1.4, 76., 54.),
                            mk(288. + n * 1.2, 116. + n * 1.1, 68., 48.),
                            mk(246. + n * 2.0, 212. - n * 0.9, 84., 56.),
                            mk(352. - n * 2.2, 196. - n * 1.6, 74., 52.),
                        ]
                    })
                    .collect();
                (boxes, history)
            }
            Self::Edges => {
                let boxes = vec![
                    mk(8., 10., 78., 54.),
                    mk(552., 12., 78., 54.),
                    mk(12., 330., 80., 56.),
                    mk(544., 326., 82., 58.),
                ];
                let history = (1..=16)
                    .map(|age| {
                        let n = age as f32;
                        vec![
                            mk(8. + n * 2., 10. + n * 1.2, 78., 54.),
                            mk(552. - n * 2., 12. + n * 1.5, 78., 54.),
                            mk(12. + n * 1.8, 330. - n * 1.2, 80., 56.),
                            mk(544. - n * 1.6, 326. - n * 1.4, 82., 58.),
                        ]
                    })
                    .collect();
                (boxes, history)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareMode {
    Draft,
    Split,
    Original,
}

impl CompareMode {
    pub const fn cycle(self) -> Self {
        match self {
            Self::Draft => Self::Split,
            Self::Split => Self::Original,
            Self::Original => Self::Draft,
        }
    }
}

/// Scales a virtual `1080x626` Style Studio `[x, y, w, h]` box cleanly into client `[left, top, right, bottom]` pixels.
pub fn scale_virtual_rect(client_w: i32, client_h: i32, r: [i32; 4]) -> [i32; 4] {
    let sx = client_w.max(1) as f32 / VIRTUAL_W;
    let sy = client_h.max(1) as f32 / VIRTUAL_H;
    let left = (r[0] as f32 * sx) as i32;
    let top = (r[1] as f32 * sy) as i32;
    let right = ((r[0] + r[2]) as f32 * sx) as i32;
    let bottom = ((r[1] + r[3]) as f32 * sy) as i32;
    [left, top, right.max(left + 1), bottom.max(top + 1)]
}

/// Composites an interactive A/B split-wipe BGRA buffer in place into `out`, avoiding 1 MB allocations during drags.
pub fn composite_split_preview_into(
    orig_bgra: &[u8],
    draft_bgra: &[u8],
    w: usize,
    h: usize,
    split_ratio: f32,
    out: &mut Vec<u8>,
) {
    let expected = w.saturating_mul(h).saturating_mul(4);
    if w == 0 || h == 0 || orig_bgra.len() != expected || draft_bgra.len() != expected {
        out.clear();
        out.extend_from_slice(draft_bgra);
        return;
    }
    let ratio = split_ratio.clamp(0.05, 0.95);
    let split_x = ((w as f32) * ratio).round() as usize;
    let split_x = split_x.clamp(1, w.saturating_sub(1));
    out.resize(expected, 0);
    let row_bytes = w * 4;
    let left_bytes = split_x * 4;
    for y in 0..h {
        let row = y * row_bytes;
        out[row..row + left_bytes].copy_from_slice(&orig_bgra[row..row + left_bytes]);
        out[row + left_bytes..row + row_bytes]
            .copy_from_slice(&draft_bgra[row + left_bytes..row + row_bytes]);
        let shadow_x = split_x.saturating_sub(1);
        let s_idx = row + shadow_x * 4;
        out[s_idx..s_idx + 4].copy_from_slice(&[0x12, 0x12, 0x12, 255]);
        let line_idx = row + split_x * 4;
        out[line_idx..line_idx + 4].copy_from_slice(&[0xf0, 0xf0, 0xf0, 255]);
    }
    // Center monochrome wipe grip pill
    let cy = h / 2;
    let y0 = cy.saturating_sub(14);
    let y1 = (cy + 15).min(h);
    let x0 = split_x.saturating_sub(4);
    let x1 = (split_x + 5).min(w);
    for y in y0..y1 {
        let border_y = y == y0 || y + 1 == y1;
        for x in x0..x1 {
            let border_x = x == x0 || x + 1 == x1;
            let px = (y * w + x) * 4;
            let val = if border_x || border_y { 0x12 } else { 0xf0 };
            out[px..px + 4].copy_from_slice(&[val, val, val, 255]);
        }
    }
}

/// Composites an interactive A/B split-wipe BGRA buffer (Original on left, Draft on right) with a crisp R=G=B divider.
pub fn composite_split_preview(
    orig_bgra: &[u8],
    draft_bgra: &[u8],
    w: usize,
    h: usize,
    split_ratio: f32,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(draft_bgra.len());
    composite_split_preview_into(orig_bgra, draft_bgra, w, h, split_ratio, &mut out);
    out
}

pub fn dialog_template() -> Vec<u32> {
    let mut b = Vec::<u8>::new();
    // WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MAXIMIZEBOX | DS_CENTER | DS_MODALFRAME | DS_SETFONT
    b.extend(0x80cd_08c0u32.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend(0u16.to_le_bytes());
    for n in [0u16, 0, 700, 375, 0, 0] {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_semantics_assign_segmented_for_2_to_5_and_dropdown_above_5() {
        let mut saw_segmented = false;
        let mut saw_dropdown = false;
        for page in 0..PAGES.len() {
            for f in fields(page) {
                if let Kind::Choice(opts) = f.kind {
                    let style = f.choice_style().unwrap();
                    if opts.len() <= 5 {
                        assert_eq!(style, ChoiceStyle::Segmented, "{}", f.label);
                        saw_segmented = true;
                    } else {
                        assert_eq!(style, ChoiceStyle::Dropdown, "{}", f.label);
                        saw_dropdown = true;
                    }
                }
            }
        }
        assert!(saw_segmented && saw_dropdown);
    }

    #[test]
    fn hex_and_rgb_parsing_and_hsv_roundtrip_work_across_formats() {
        assert_eq!(parse_hex_or_rgb("#ff8800"), Some([255, 136, 0]));
        assert_eq!(parse_hex_or_rgb("1a2b3c"), Some([0x1a, 0x2b, 0x3c]));
        assert_eq!(parse_hex_or_rgb("#0f8"), Some([0x00, 0xff, 0x88]));
        assert_eq!(parse_hex_or_rgb("12, 34, 56"), Some([12, 34, 56]));
        assert_eq!(parse_hex_or_rgb("256,0,0"), None);
        assert_eq!(parse_hex_or_rgb("#zz0000"), None);

        for c in [
            [255, 0, 0],
            [0, 255, 128],
            [45, 109, 168],
            [200, 200, 200],
            [0, 0, 0],
        ] {
            let (h, s, v) = rgb_to_hsv(c);
            let back = hsv_to_rgb(h, s, v);
            for i in 0..3 {
                assert!(
                    c[i].abs_diff(back[i]) <= 1,
                    "{c:?} -> ({h},{s},{v}) -> {back:?}"
                );
            }
        }
    }

    #[test]
    fn single_field_and_page_resets_and_history_stack_preserve_other_settings() {
        let mut p = Preset::default();
        let before = p.clone();
        set(&mut p, Params::BorderWidth, Value::Number(12.0)).unwrap();
        set(&mut p, Params::MarkerSize, Value::Number(42.0)).unwrap();
        assert_eq!(page_diff_count(&p, &before, 2), 1);
        assert_eq!(page_diff_count(&p, &before, 3), 1);

        reset_field(&mut p, Params::BorderWidth).unwrap();
        assert_eq!(
            get(&p, Params::BorderWidth),
            get(&before, Params::BorderWidth)
        );
        assert_eq!(get(&p, Params::MarkerSize), Value::Number(42.0));

        let mut stack = HistoryStack::new(8);
        let p0 = p.clone();
        set(&mut p, Params::LineWidth, Value::Number(6.5)).unwrap();
        stack.record(p0.clone(), &p);
        assert!(stack.can_undo() && !stack.can_redo());
        let u = stack.undo(&p).unwrap();
        assert_eq!(get(&u, Params::LineWidth), get(&p0, Params::LineWidth));
        assert!(stack.can_redo());
        let r = stack.redo(&u).unwrap();
        assert_eq!(get(&r, Params::LineWidth), Value::Number(6.5));
    }

    #[test]
    fn field_bounds_formatting_and_extended_color_inputs_are_exact() {
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_number(0.125), "0.125");
        assert_eq!(format_number(2.500), "2.5");

        assert_eq!(parse_hex_or_rgb("0x1a2b3c"), Some([0x1a, 0x2b, 0x3c]));
        assert_eq!(parse_hex_or_rgb("0XFF00AA"), Some([0xff, 0x00, 0xaa]));
        assert_eq!(parse_hex_or_rgb("rgb(10, 20, 30)"), Some([10, 20, 30]));
        assert_eq!(
            parse_hex_or_rgb("rgba(10, 20, 30, 0.5)"),
            Some([10, 20, 30])
        );
        assert_eq!(parse_hex_or_rgb("rgba(10, 20, 30, -0.1)"), None);
        assert_eq!(parse_hex_or_rgb("0.5, 0.0, 1.0"), Some([128, 0, 255]));
        assert_eq!(parse_hex_or_rgb("1.2, 0.0, 0.0"), None);

        let mut p = Preset::default();
        let mut checked_numeric = 0usize;
        for page in 0..PAGES.len() {
            for field in fields(page) {
                if let Kind::Number(_, _, _) = field.kind {
                    checked_numeric += 1;
                    let (min, max) = field_bounds(field.id)
                        .unwrap_or_else(|| panic!("Missing field_bounds for {:?}", field.id));
                    assert!(
                        set(&mut p, field.id, Value::Number(min)).is_ok(),
                        "min {min} failed for {:?}",
                        field.id
                    );
                    assert!(
                        set(&mut p, field.id, Value::Number(max)).is_ok(),
                        "max {max} failed for {:?}",
                        field.id
                    );
                    if min <= 0.0 && 0.0 <= max {
                        set(&mut p, field.id, Value::Number(-0.0)).unwrap();
                        if let Value::Number(stored) = get(&p, field.id) {
                            assert!(!stored.is_sign_negative(), "-0 leaked into {:?}", field.id);
                        }
                    }
                    let below = if min <= 0.0 { min - 1.0 } else { min - 0.01 };
                    assert!(set(&mut p, field.id, Value::Number(below)).is_err());
                    assert!(set(&mut p, field.id, Value::Number(max + 1.0)).is_err());
                    assert!(set(&mut p, field.id, Value::Number(f64::NAN)).is_err());
                }
            }
        }
        assert_eq!(checked_numeric, 26);
    }

    #[test]
    fn preset_catalog_switching_stepping_and_diff_counting_work_cleanly() {
        let mut lib = Library::default();
        let mut custom = Preset {
            custom_text: "WAVE2".into(),
            text_template: "{index}:{speed:1}".into(),
            ..Default::default()
        };
        set(&mut custom, Params::BorderWidth, Value::Number(24.0)).unwrap();
        let saved_id = lib.add("Neon Trace", custom.clone()).unwrap();

        let my_def = Preset::default();
        let entries = catalog(Some(my_def), &lib);
        assert_eq!(entries[0].badge, "Factory");
        assert_eq!(entries[1].badge, "Default");
        assert_eq!(entries[2].badge, "Look");
        assert_eq!(entries.last().unwrap().badge, "Saved");
        assert_eq!(
            entries.last().unwrap().source,
            PresetSource::Saved { id: saved_id }
        );

        let def = Preset::default();
        assert_eq!(matching_catalog_index(&entries, &def), Some(0));
        assert_eq!(preset_diff_count(&def, &custom), 3);
        assert!(page_diff_count(&def, &custom, 0) >= 2);

        let mut modified = custom.clone();
        set(&mut modified, Params::Boxes, Value::Toggle(false)).unwrap();
        assert_eq!(matching_catalog_index(&entries, &modified), None);

        // TextLook keeps geometry/detection + raw custom strings intact.
        let look = entries
            .iter()
            .find(|e| matches!(e.source, PresetSource::TextLook(_)))
            .unwrap();
        let looked = apply_catalog_entry(look, &modified).unwrap();
        assert_eq!(looked.custom_text, "WAVE2");
        assert_eq!(looked.text_template, "{index}:{speed:1}");
        assert_eq!(get(&looked, Params::Boxes), Value::Toggle(false));
        assert_eq!(get(&looked, Params::BorderWidth), Value::Number(24.0));

        assert_eq!(
            step_catalog_index(Some(0), entries.len(), -1),
            Some(entries.len() - 1)
        );
        assert_eq!(
            step_catalog_index(Some(entries.len() - 1), entries.len(), 1),
            Some(0)
        );
        assert_eq!(
            step_catalog_index(None, entries.len(), -1),
            Some(entries.len() - 1)
        );
        assert_eq!(step_catalog_index(None, entries.len(), 1), Some(0));
        assert_eq!(step_catalog_index(None, 0, 1), None);

        let tpl = dialog_template();
        let style = u32::from_le_bytes(tpl[0].to_le_bytes());
        assert_ne!(style & 0x0004_0000, 0); // WS_THICKFRAME
        assert_ne!(style & 0x0001_0000, 0); // WS_MAXIMIZEBOX
    }

    #[test]
    fn numeric_units_stepping_rgba8_split_wipe_and_responsive_scale_work_cleanly() {
        assert_eq!(parse_numeric_input("12.5px", "px"), Some(12.5));
        assert_eq!(parse_numeric_input(" 50 % ", "%"), Some(50.0));
        assert_eq!(parse_numeric_input("1,25x", "x"), Some(1.25));
        assert_eq!(parse_numeric_input("-0.0", "px"), Some(0.0));
        assert_eq!(parse_numeric_input("px", "px"), None);
        assert_eq!(parse_numeric_input("NaN", "px"), None);
        assert_eq!(parse_numeric_input("12em", "px"), None);

        // Stepping honors normal, fine (Alt), coarse (Shift), and extended domain bounds.
        assert_eq!(
            step_numeric_value(
                Params::TextScale,
                2.0,
                (0.1, 5.0),
                0.1,
                1,
                StepScale::Normal
            ),
            2.1
        );
        assert_eq!(
            step_numeric_value(
                Params::TextScale,
                2.0,
                (0.1, 5.0),
                0.1,
                1,
                StepScale::Coarse
            ),
            3.0
        );
        assert_eq!(
            step_numeric_value(Params::TextScale, 2.0, (0.1, 5.0), 0.1, -1, StepScale::Fine),
            1.99
        );
        assert_eq!(
            step_numeric_value(
                Params::TextScale,
                19.5,
                (0.1, 5.0),
                0.1,
                1,
                StepScale::Coarse
            ),
            20.0
        );

        assert_eq!(parse_hex_or_rgb("#11223380"), Some([0x11, 0x22, 0x33]));
        assert_eq!(parse_hex_or_rgb("0xAABBCCDD"), Some([0xaa, 0xbb, 0xcc]));
        assert_eq!(parse_hex_or_rgb("#112233ZZ"), None);

        assert_eq!(CompareMode::Draft.cycle(), CompareMode::Split);
        assert_eq!(CompareMode::Split.cycle(), CompareMode::Original);
        assert_eq!(CompareMode::Original.cycle(), CompareMode::Draft);

        let orig = [10u8, 10, 10, 255].repeat(40 * 40);
        let draft = [200u8, 200, 200, 255].repeat(40 * 40);
        let split = composite_split_preview(&orig, &draft, 40, 40, 0.5);
        assert_eq!(&split[0..4], &[10, 10, 10, 255]);
        assert_eq!(&split[39 * 4..39 * 4 + 4], &[200, 200, 200, 255]);
        // Top row divider at x=19/20 is strictly achromatic R=G=B (0x12 / 0xF0)
        assert_eq!(&split[19 * 4..19 * 4 + 4], &[0x12, 0x12, 0x12, 255]);
        assert_eq!(&split[20 * 4..20 * 4 + 4], &[0xf0, 0xf0, 0xf0, 255]);

        // Minimum, default, and maximized bounds keep controls strictly non-empty and inside client bounds.
        for (cw, ch) in [(760, 470), (1080, 626), (1920, 1080)] {
            for r in [
                [24, 46, 82, 28],
                [560, 46, 336, 28],
                [36, 120, 496, 310],
                [576, 126, 130, 20],
                [964, 552, 92, 34],
            ] {
                let [l, t, ri, b] = scale_virtual_rect(cw, ch, r);
                assert!(l >= 0 && t >= 0 && ri <= cw && b <= ch, "{cw}x{ch} {r:?}");
                assert!(ri - l >= 1 && b - t >= 1);
            }
        }
    }

    #[test]
    fn diff_summary_merge_look_and_preview_scenes_work_cleanly() {
        let mut current = Preset {
            label_content: LabelContent::CustomText,
            custom_text: "CAM_A".into(),
            text_template: "{index}:{cx}".into(),
            ..Default::default()
        };
        current.settings.threshold = 42.0;
        current.settings.key = [0.0, 0.5, 1.0, 1.0];
        current.settings.stabilization.enabled = true;
        current.settings.export.bake_step = 3;

        let mut incoming = Preset::default();
        set(&mut incoming, Params::BorderWidth, Value::Number(8.0)).unwrap();
        set(
            &mut incoming,
            Params::TextColor,
            Value::Color([255, 0, 128]),
        )
        .unwrap();
        set(&mut incoming, Params::TrailsEnabled, Value::Toggle(true)).unwrap();
        incoming.settings.threshold = 5.0;
        incoming.settings.key = [1.0, 0.0, 0.0, 1.0];
        incoming.label_content = LabelContent::Coordinates;
        incoming.custom_text = "OTHER".into();

        let summary = preset_diff_summary(&current, &incoming);
        assert!(summary.total >= 6);
        assert!(summary.detection >= 2);
        assert!(summary.boxes >= 1);
        assert!(summary.motion >= 1);
        assert!(summary.format_compact().contains("Detection:"));

        let merged = merge_appearance_look(&current, &incoming).unwrap();
        // Detection, Stabilization, Export, LabelContent & raw custom/template text preserved:
        assert_eq!(merged.settings.threshold, 42.0);
        assert_eq!(merged.settings.key, [0.0, 0.5, 1.0, 1.0]);
        assert!(merged.settings.stabilization.enabled);
        assert_eq!(merged.settings.export.bake_step, 3);
        assert_eq!(merged.label_content, LabelContent::CustomText);
        assert_eq!(merged.custom_text, "CAM_A");
        assert_eq!(merged.text_template, "{index}:{cx}");
        // Visual look transferred:
        assert_eq!(get(&merged, Params::BorderWidth), Value::Number(8.0));
        assert_eq!(get(&merged, Params::TextColor), Value::Color([255, 0, 128]));
        assert_eq!(get(&merged, Params::TrailsEnabled), Value::Toggle(true));

        let mut scene = PreviewScene::Trio;
        for expected in [3usize, 5, 4] {
            let (boxes, hist) = scene.sample();
            assert_eq!(boxes.len(), expected);
            assert_eq!(hist.len(), 16);
            assert!(hist.iter().all(|f| f.len() == expected));
            scene = scene.cycle();
        }
        assert_eq!(scene, PreviewScene::Trio);
    }
}
