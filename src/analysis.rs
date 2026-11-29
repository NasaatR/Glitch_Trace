//! One frame analysis shared by drawing, template layout, motion and exports.
use crate::{
    core::{self, Box2, RenderError, Settings},
    templates::{Context, Template},
    temporal::{self, Track},
};
pub struct Analysis {
    pub dimensions: [usize; 2],
    pub detected: Vec<Box2>,
    pub stable: Vec<Box2>,
    pub tracks: Vec<Track>,
    pub texts: Vec<String>,
    pub mask: Option<Vec<u8>>,
}
pub fn motion_readout(s: &Settings) -> bool {
    s.text
        && s.typography.opacity > 0.
        && (matches!(s.label_mode, 8 | 9)
            || s.label_mode == 10 && s.template.as_ref().is_some_and(|t| t.needs_motion))
}
pub fn history_count(s: &Settings) -> usize {
    let mut count = if s.stabilization.enabled
        && s.stabilization.strength > 0.
        && !s.show_mask
        && (s.text && s.typography.opacity > 0.
            || s.stabilization.scope >= 1 && s.markers
            || s.stabilization.scope == 2 && (s.boxes || s.connections))
    {
        s.stabilization.frames
    } else {
        0
    };
    if s.motion.trails && s.motion.opacity > 0. && s.motion.width > 0.
        || s.motion.vectors && s.motion.opacity > 0. && s.motion.width > 0.
        || motion_readout(s)
    {
        count = count.max(s.motion.frames);
    }
    count.max(s.required_history)
}
pub fn varies_with_time(s: &Settings) -> bool {
    s.text
        && s.typography.opacity > 0.
        && (s.label_mode == 11
            || s.label_mode == 10 && s.template.as_ref().is_some_and(|t| t.needs_time))
}
pub fn context(
    index: usize,
    b: Box2,
    track: Option<&Track>,
    s: &Settings,
    w: usize,
    h: usize,
) -> Context {
    let interval = if s.motion.speed_units == 1 {
        1.
    } else {
        s.interval
    };
    Context {
        bounds: b,
        index,
        scale: s.scale,
        origin: s.origin,
        canvas: [w, h],
        velocity: track.and_then(|t| t.velocity(s.scale, interval, s.motion.frames)),
        frame: s.frame,
        time: s.time,
        decimals: s.typography.decimals,
    }
}
pub fn text_for(
    index: usize,
    b: Box2,
    track: Option<&Track>,
    s: &Settings,
    w: usize,
    h: usize,
) -> Result<String, RenderError> {
    let ctx = context(index, b, track, s, w, h);
    let text = match s.label_mode {
        1 => s.custom_text.clone(),
        2..=7 => {
            let mut t = s.typography.clone();
            t.readout = match s.label_mode {
                2 => 1,
                3 => 2,
                4 => 3,
                5 => 4,
                6 => 6,
                _ => 5,
            };
            crate::typography::readout(b, index, s.scale, s.origin, [w, h], &t)
        }
        8 => format!(
            "v:{} {}",
            ctx.velocity
                .map_or("--".into(), |v| crate::templates::number(
                    f64::from(v[0].hypot(v[1])),
                    ctx.decimals
                )),
            if s.motion.speed_units == 0 {
                "px/s"
            } else {
                "px/f"
            }
        ),
        9 => format!(
            "vx:{} vy:{}",
            ctx.velocity
                .map_or("--".into(), |v| crate::templates::number(
                    f64::from(v[0]),
                    ctx.decimals
                )),
            ctx.velocity
                .map_or("--".into(), |v| crate::templates::number(
                    f64::from(v[1]),
                    ctx.decimals
                ))
        ),
        10 => s
            .template
            .as_ref()
            .ok_or(RenderError::InvalidSettings)?
            .format(&ctx)
            .map_err(|_| RenderError::InvalidSettings)?,
        11 => format!(
            "f:{} t:{}s",
            crate::templates::number(s.frame, 0),
            crate::templates::number(s.time, 2)
        ),
        _ => crate::typography::readout(b, index, s.scale, s.origin, [w, h], &s.typography),
    };
    Ok(text)
}
pub fn analyze(
    input: &[core::Pixel],
    w: usize,
    h: usize,
    s: &Settings,
    cb: &mut impl FnMut() -> bool,
) -> Result<Analysis, RenderError> {
    let mask = core::mask(input, w, h, s, cb)?;
    let detected = core::detect_min_area(
        &mask,
        w,
        h,
        s.quality,
        s.min_region_area * s.scale[0] * s.scale[1],
        cb,
    )?;
    from_regions(
        detected,
        if s.show_mask && !s.alpha_layer {
            Some(mask)
        } else {
            None
        },
        [w, h],
        s,
        cb,
    )
}
pub fn from_regions(
    detected: Vec<Box2>,
    mask: Option<Vec<u8>>,
    dimensions: [usize; 2],
    s: &Settings,
    cb: &mut impl FnMut() -> bool,
) -> Result<Analysis, RenderError> {
    let [w, h] = dimensions;
    s.validate()?;
    if dimensions[0] == 0
        || dimensions[1] == 0
        || dimensions[0].checked_mul(dimensions[1]).is_none()
        || detected.len() > 512
        || detected.iter().any(|b| {
            ![b.x0, b.y0, b.x1, b.y1].iter().all(|v| v.is_finite()) || b.x1 <= b.x0 || b.y1 <= b.y0
        })
    {
        return Err(RenderError::InvalidSettings);
    }
    let need_motion = history_count(s) > 0;
    let tracks = if need_motion {
        temporal::trace(&detected, &s.history, s.stabilization.distance, s.scale, cb)?
    } else {
        Vec::new()
    };
    let stable = if s.stabilization.enabled && s.stabilization.strength > 0. && !tracks.is_empty() {
        temporal::smooth(&tracks, &s.stabilization)
    } else {
        detected.clone()
    };
    let mut texts = Vec::with_capacity(stable.len());
    for (index, b) in stable.iter().enumerate() {
        if !cb() {
            return Err(RenderError::Cancelled);
        }
        texts.push(if s.text && s.typography.opacity > 0. {
            text_for(index, *b, tracks.get(index), s, w, h)?
        } else {
            String::new()
        });
    }
    Ok(Analysis {
        dimensions: [w, h],
        detected,
        stable,
        tracks,
        texts,
        mask,
    })
}
pub fn compile_template(source: &str) -> Result<std::sync::Arc<Template>, String> {
    Template::parse(source).map(std::sync::Arc::new)
}
