//! Coordinate-only interchange and a self-contained AE Null baking script.
use crate::{
    analysis::Analysis,
    core::{Box2, Settings},
};
use serde::Serialize;
#[derive(Clone, Debug, Serialize)]
pub struct Sample {
    pub time: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comp_time: Option<f64>,
    pub frame: f64,
    pub x: f32,
    pub y: f32,
    pub cx: f32,
    pub cy: f32,
    pub width: f32,
    pub height: f32,
    pub speed: Option<f32>,
    pub vx: Option<f32>,
    pub vy: Option<f32>,
    pub text: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct Region {
    pub index: usize,
    pub samples: Vec<Sample>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_time: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out_time: Option<f64>,
}
#[derive(Serialize)]
pub struct AnalysisRange {
    pub first_frame: i64,
    pub frame_count: usize,
    pub frame_duration: f64,
    pub end_time: f64,
    pub sample_step: usize,
}
#[derive(Serialize)]
pub struct Export {
    pub schema: u16,
    pub effect: &'static str,
    pub version: &'static str,
    pub coordinate_space: &'static str,
    pub time_space: &'static str,
    pub velocity_units: &'static str,
    pub association: &'static str,
    pub source: &'static str,
    pub regions: Vec<Region>,
    pub comp_time_complete: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analysis_range: Option<AnalysisRange>,
}
fn sample(
    b: Box2,
    _index: usize,
    age: usize,
    s: &Settings,
    text: String,
    velocity: Option<[f32; 2]>,
) -> Sample {
    let x = (b.x0 + s.origin[0]) / s.scale[0];
    let y = (b.y0 + s.origin[1]) / s.scale[1];
    let width = (b.x1 - b.x0) / s.scale[0];
    let height = (b.y1 - b.y0) / s.scale[1];
    let direction = if s.interval > 0. {
        s.time_step_sign
    } else {
        1.
    };
    Sample {
        time: s.time - age as f64 * s.interval * direction,
        comp_time: None,
        frame: s.frame - age as f64 * direction,
        x,
        y,
        cx: x + width * 0.5,
        cy: y + height * 0.5,
        width,
        height,
        speed: velocity.map(|v| v[0].hypot(v[1])),
        vx: velocity.map(|v| v[0]),
        vy: velocity.map(|v| v[1]),
        text,
    }
}
pub fn build(analysis: &Analysis, s: &Settings) -> Result<Export, String> {
    s.validate().map_err(|e| e.to_string())?;
    if analysis.detected.len() != analysis.stable.len()
        || analysis.texts.len() != analysis.stable.len()
    {
        return Err("Invalid coordinate analysis".into());
    }
    let mut regions = Vec::new();
    for (index, b) in analysis.detected.iter().enumerate() {
        let b = if s.export.source == 0 {
            analysis.stable[index]
        } else {
            *b
        };
        let track = analysis.tracks.get(index);
        let velocity = track.and_then(|t| t.velocity(s.scale, s.interval, s.motion.frames));
        let mut samples = vec![sample(
            b,
            index,
            0,
            s,
            analysis.texts[index].clone(),
            velocity,
        )];
        if s.export.recent
            && let Some(track) = track
        {
            for (age, b) in track.boxes.iter().enumerate().skip(1).take(s.motion.frames) {
                samples.push(sample(*b, index, age, s, String::new(), None));
            }
        }
        if samples.iter().any(|s| {
            ![s.time, s.frame].iter().all(|n| n.is_finite())
                || ![s.x, s.y, s.cx, s.cy, s.width, s.height]
                    .iter()
                    .all(|n| n.is_finite())
                || [s.speed, s.vx, s.vy]
                    .iter()
                    .flatten()
                    .any(|n| !n.is_finite())
        }) {
            return Err("Export coordinates are outside the supported numeric range".into());
        }
        regions.push(Region {
            index: index + 1,
            samples,
            in_time: None,
            out_time: None,
        });
    }
    Ok(Export {
        analysis_range: None,
        comp_time_complete: false,
        schema: 1,
        effect: "Nasaat GlitchTrace",
        version: env!("CARGO_PKG_VERSION"),
        coordinate_space: "layer pixels; center is cx/cy; includes input origin and preview scaling",
        time_space: "layer/source seconds (not composition seconds)",
        velocity_units: "layer pixels per sampled source second",
        association: "indices anchored to current frame; bounded recent association, not persistent shot IDs",
        source: if s.export.source == 0 {
            "displayed (stabilized)"
        } else {
            "detected"
        },
        regions,
    })
}
fn cell(text: &str) -> String {
    let prefix = if text.starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{}{}\"", prefix, text.replace('"', "\"\""))
}
fn numeric(v: f64) -> String {
    let text = format!("{v:.6}");
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".into()
    } else {
        trimmed.into()
    }
}
pub fn csv(data: &Export) -> String {
    let mut bytes = Vec::new();
    write_csv(data, &mut bytes).expect("Writing CSV to memory cannot fail");
    String::from_utf8(bytes).expect("CSV is UTF-8")
}
pub fn write_csv(data: &Export, writer: &mut dyn std::io::Write) -> std::io::Result<()> {
    // Preserve the issued snapshot columns. Full-range exports explicitly use
    // composition clocks and include the original appearance/death boundaries.
    let full = data.analysis_range.is_some();
    writer.write_all(if full {
        "\u{feff}index,comp_time,comp_frame,x,y,cx,cy,width,height,speed_layer_px_per_comp_second,vx,vy,label,in_time,out_time\r\n"
    } else {
        "\u{feff}index,source_time,source_frame,x,y,cx,cy,width,height,speed_px_per_second,vx,vy,label\r\n"
    }.as_bytes())?;
    for region in &data.regions {
        for s in &region.samples {
            let mut row = vec![region.index.to_string(), numeric(s.time), numeric(s.frame)];
            row.extend([s.x, s.y, s.cx, s.cy, s.width, s.height].map(|v| numeric(f64::from(v))));
            row.extend(
                [s.speed, s.vx, s.vy].map(|v| v.map_or(String::new(), |v| numeric(f64::from(v)))),
            );
            row.push(cell(&s.text));
            if full {
                row.extend(
                    [region.in_time, region.out_time].map(|v| v.map_or(String::new(), numeric)),
                );
            }
            writer.write_all(row.join(",").as_bytes())?;
            writer.write_all(b"\r\n")?;
        }
    }
    Ok(())
}
pub fn json(data: &Export) -> Result<String, String> {
    serde_json::to_string_pretty(data).map_err(|e| e.to_string())
}
/// Serialize the exact minimal host payload without cloning all track samples.
/// The writer is bounded and can supply cancellation/backpressure for file IO.
pub fn write_jsx(
    data: &Export,
    target: Option<(i32, u32)>,
    writer: &mut dyn std::io::Write,
) -> Result<(), String> {
    use serde::ser::SerializeSeq;
    use std::io::{self, Write};
    if target.is_some_and(|(comp, _)| comp < 0) {
        return Err("Invalid AE target identity".into());
    }
    #[derive(Serialize)]
    struct Point {
        time: f64,
        comp_time: Option<f64>,
        cx: f32,
        cy: f32,
    }
    struct Points<'a>(&'a [Sample]);
    impl Serialize for Points<'_> {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
            for s in self.0 {
                seq.serialize_element(&Point {
                    time: s.time,
                    comp_time: s.comp_time,
                    cx: s.cx,
                    cy: s.cy,
                })?;
            }
            seq.end()
        }
    }
    #[derive(Serialize)]
    struct Line<'a> {
        index: usize,
        in_time: Option<f64>,
        out_time: Option<f64>,
        samples: Points<'a>,
    }
    struct Lines<'a>(&'a [Region]);
    impl Serialize for Lines<'_> {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
            for r in self.0 {
                seq.serialize_element(&Line {
                    index: r.index,
                    in_time: r.in_time,
                    out_time: r.out_time,
                    samples: Points(&r.samples),
                })?;
            }
            seq.end()
        }
    }
    #[derive(Serialize)]
    struct Payload<'a> {
        version: &'a str,
        comp_time_complete: bool,
        regions: Lines<'a>,
    }
    struct Ascii;
    impl serde_json::ser::Formatter for Ascii {
        fn write_string_fragment<W: Write + ?Sized>(
            &mut self,
            writer: &mut W,
            fragment: &str,
        ) -> io::Result<()> {
            if fragment.is_ascii() {
                return writer.write_all(fragment.as_bytes());
            }
            for c in fragment.chars() {
                if c.is_ascii() {
                    writer.write_all(&[c as u8])?;
                } else {
                    for unit in c.encode_utf16(&mut [0; 2]) {
                        write!(writer, "\\u{unit:04x}")?;
                    }
                }
            }
            Ok(())
        }
    }
    struct Limited<'a> {
        writer: &'a mut dyn Write,
        count: usize,
    }
    impl Write for Limited<'_> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if bytes.len() > (128 * 1024 * 1024usize).saturating_sub(self.count) {
                return Err(io::Error::other(
                    "Animation JSX exceeds 128 MiB. Increase Keyframe Step or shorten the range.",
                ));
            }
            let count = self.writer.write(bytes)?;
            self.count += count;
            Ok(count)
        }
        fn flush(&mut self) -> io::Result<()> {
            self.writer.flush()
        }
    }
    let mut writer = Limited { writer, count: 0 };
    let template = include_str!("../assets/import-nulls.jsx");
    let (prefix, suffix) = template
        .split_once("/*GLITCHTRACE_DATA*/{}")
        .ok_or("Missing JSX data marker")?;
    let (middle, end) = suffix
        .split_once("/*GLITCHTRACE_TARGET*/null")
        .ok_or("Missing JSX target marker")?;
    let payload = Payload {
        version: data.version,
        comp_time_complete: data.comp_time_complete,
        regions: Lines(&data.regions),
    };
    (|| -> Result<(), Box<dyn std::error::Error>> {
        writer.write_all(prefix.as_bytes())?;
        payload.serialize(&mut serde_json::Serializer::with_formatter(
            &mut writer,
            Ascii,
        ))?;
        writer.write_all(middle.as_bytes())?;
        if let Some((comp, layer)) = target {
            #[derive(Serialize)]
            struct Target {
                comp: i32,
                layer: u32,
            }
            serde_json::to_writer(&mut writer, &Target { comp, layer })?;
        } else {
            writer.write_all(b"/*GLITCHTRACE_TARGET*/null")?;
        }
        writer.write_all(end.as_bytes())?;
        Ok(())
    })()
    .map_err(|e| e.to_string())
}
pub fn jsx(data: &Export) -> Result<String, String> {
    let mut bytes = Vec::new();
    write_jsx(data, None, &mut bytes)?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

/// Calibrate the UI clock using AE's effect-to-composition conversion, not a guessed FPS.
pub fn derive_step(
    scale: u32,
    fps: f64,
    source_delta: f64,
    comp_delta: f64,
) -> Result<i32, String> {
    if scale == 0
        || ![fps, source_delta, comp_delta]
            .iter()
            .all(|v| v.is_finite())
        || fps <= 0.
        || source_delta == 0.
        || comp_delta == 0.
    {
        return Err("AE did not provide a valid frame clock".into());
    }
    let ticks = f64::from(scale) * source_delta / (fps * comp_delta);
    if !ticks.is_finite() || ticks.abs() < 0.5 || ticks.abs() > f64::from(i32::MAX) {
        return Err("Frame clock is outside the supported sampling range".into());
    }
    Ok(ticks.round() as i32)
}

/// Direct UI action binds by persistent comp/layer IDs; no selection changes.
pub fn jsx_for_layer(data: &Export, comp: i32, layer: u32) -> Result<String, String> {
    let mut bytes = Vec::new();
    write_jsx(data, Some((comp, layer)), &mut bytes)?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}
