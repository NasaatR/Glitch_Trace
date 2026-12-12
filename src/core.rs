//! Independent CPU reference renderer. Input/output are premultiplied RGBA.
//! No host calls, network access, image assets or original binary code.
use std::sync::Arc;

pub type Pixel = [f32; 4];
pub type Color = [f32; 4];
#[derive(Clone, Debug)]
pub struct LabelRaster {
    pub width: usize,
    pub height: usize,
    pub alpha: Vec<u8>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box2 {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}
impl Box2 {
    pub fn center(self) -> [f32; 2] {
        [(self.x0 + self.x1) * 0.5, (self.y0 + self.y1) * 0.5]
    }
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub key: Color,
    pub threshold: f32,
    pub show_mask: bool,
    pub blur: f32,
    pub alpha_layer: bool,
    pub quality: usize,
    pub boxes: bool,
    pub border: Color,
    pub border_width: f32,
    pub fill: Color,
    pub fill_opacity: f32,
    pub gaps: bool,
    pub gap_size: f32,
    pub text: bool,
    pub text_color: Color,
    pub text_scale: f32,
    pub text_offset: f32,
    pub markers: bool,
    pub marker_type: usize,
    pub marker_color: Color,
    pub marker_size: f32,
    pub marker_width: f32,
    pub connections: bool,
    pub line_color: Color,
    pub line_opacity: f32,
    pub line_width: f32,
    pub curvature: f32,
    pub dashed: bool,
    pub dash: f32,
    pub gap: f32,
    pub arrows: bool,
    pub arrow_size: f32,
    pub arrow_angle: f32,
    pub arrow_position: f32,
    pub arrow_filled: bool,
    /// Render pixels per full-resolution pixel. Independent X/Y preview scales.
    #[serde(skip, default = "unit_scale")]
    pub scale: [f32; 2],
    /// Canvas origin in rendered layer pixels (SmartFX may check out an offset world).
    #[serde(skip)]
    pub origin: [f32; 2],
    #[serde(skip)]
    pub custom_label: Option<Arc<LabelRaster>>,
    pub text_background: bool,
    pub text_background_color: Color,
    pub text_background_opacity: f32,
    pub text_padding: [f32; 2],
    pub text_radius: f32,
    #[serde(
        default,
        skip_serializing_if = "crate::typography::Typography::is_default"
    )]
    pub typography: crate::typography::Typography,
    #[serde(
        default,
        skip_serializing_if = "crate::temporal::Stabilization::is_default"
    )]
    pub stabilization: crate::temporal::Stabilization,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_region_area: f32,
    #[serde(skip)]
    pub history: Vec<Vec<Box2>>,
    #[serde(default, skip_serializing_if = "crate::motion::Motion::is_default")]
    pub motion: crate::motion::Motion,
    #[serde(
        default,
        skip_serializing_if = "crate::motion::ExportOptions::is_default"
    )]
    pub export: crate::motion::ExportOptions,
    #[serde(skip)]
    pub label_mode: usize,
    #[serde(skip)]
    pub custom_text: String,
    #[serde(skip)]
    pub template: Option<Arc<crate::templates::Template>>,
    #[serde(skip)]
    pub dynamic_labels: Vec<Arc<LabelRaster>>,
    #[serde(skip)]
    pub time: f64,
    #[serde(skip)]
    pub interval: f64,
    #[serde(skip)]
    pub frame: f64,
    #[serde(skip, default = "unit_time_sign")]
    pub time_step_sign: f64,
    #[serde(skip)]
    pub required_history: usize,
}
fn is_zero(v: &f32) -> bool {
    *v == 0.
}
fn unit_time_sign() -> f64 {
    1.
}
fn unit_scale() -> [f32; 2] {
    [1.; 2]
}
impl Default for Settings {
    fn default() -> Self {
        crate::presets::factory().settings.clone()
    }
}
impl Settings {
    /// Issued v4 values for legacy backfill and historical regression fixtures.
    pub fn legacy_v4() -> Self {
        Self {
            key: [0., 1., 0., 1.],
            threshold: 10.,
            show_mask: false,
            blur: 0.,
            alpha_layer: false,
            quality: 2,
            boxes: true,
            border: [1.; 4],
            border_width: 1.,
            fill: [0., 0., 0., 1.],
            fill_opacity: 0.,
            gaps: false,
            gap_size: 0.2,
            text: true,
            text_color: [1.; 4],
            text_scale: 1.,
            text_offset: 4.,
            markers: true,
            marker_type: 1,
            marker_color: [1.; 4],
            marker_size: 8.,
            marker_width: 1.,
            connections: true,
            line_color: [1.; 4],
            line_opacity: 1.,
            line_width: 1.,
            curvature: 0.5,
            dashed: false,
            dash: 10.,
            gap: 5.,
            arrows: false,
            arrow_size: 8.,
            arrow_angle: 30.,
            arrow_position: 0.5,
            arrow_filled: true,
            scale: [1.; 2],
            origin: [0.; 2],
            custom_label: None,
            text_background: false,
            text_background_color: [0., 0., 0., 1.],
            text_background_opacity: 0.8,
            text_padding: [4., 3.],
            text_radius: 2.,
            typography: crate::typography::Typography::default(),
            stabilization: crate::temporal::Stabilization::default(),
            min_region_area: 0.,
            history: Vec::new(),
            motion: crate::motion::Motion::default(),
            export: crate::motion::ExportOptions::default(),
            label_mode: 0,
            custom_text: String::new(),
            template: None,
            dynamic_labels: Vec::new(),
            time: 0.,
            interval: 0.,
            frame: 0.,
            time_step_sign: 1.,
            required_history: 0,
        }
    }
}
impl Settings {
    pub fn validate(&self) -> Result<(), RenderError> {
        if self.required_history > crate::temporal::MAX_HISTORY
            || !self.motion.valid()
            || !self.export.valid()
            || self.label_mode >= 12
            || ![self.time, self.interval, self.frame, self.time_step_sign]
                .iter()
                .all(|v| v.is_finite())
            || self.interval < 0.
            || self.time_step_sign.abs() != 1.
        {
            return Err(RenderError::InvalidSettings);
        }
        if !self.typography.valid()
            || !self.stabilization.valid()
            || !self.min_region_area.is_finite()
            || !(0. ..=1_000_000.).contains(&self.min_region_area)
        {
            return Err(RenderError::InvalidSettings);
        }
        let numbers = [
            self.threshold,
            self.blur,
            self.border_width,
            self.fill_opacity,
            self.gap_size,
            self.text_scale,
            self.text_offset,
            self.marker_size,
            self.marker_width,
            self.line_opacity,
            self.line_width,
            self.curvature,
            self.dash,
            self.gap,
            self.arrow_size,
            self.arrow_angle,
            self.arrow_position,
            self.scale[0],
            self.scale[1],
            self.origin[0],
            self.origin[1],
            self.text_background_opacity,
            self.text_padding[0],
            self.text_padding[1],
            self.text_radius,
        ];
        if numbers
            .iter()
            .chain(self.key.iter())
            .chain(self.border.iter())
            .chain(self.fill.iter())
            .chain(self.text_color.iter())
            .chain(self.marker_color.iter())
            .chain(self.line_color.iter())
            .chain(self.text_background_color.iter())
            .any(|v| !v.is_finite())
        {
            return Err(RenderError::InvalidSettings);
        }
        if !(0. ..=100.).contains(&self.threshold)
            || !(0. ..=100.).contains(&self.blur)
            || !(0. ..=1.).contains(&self.fill_opacity)
            || !(0. ..=1.).contains(&self.gap_size)
            || !(0. ..=1.).contains(&self.line_opacity)
            || !(-1. ..=1.).contains(&self.curvature)
            || !(0. ..=1.).contains(&self.arrow_position)
            || !(0. ..=1.).contains(&self.text_background_opacity)
            || self.text_padding.iter().any(|v| *v < 0. || *v > 1000.)
            || !(0. ..=1000.).contains(&self.text_radius)
            || !(1. ..=89.).contains(&self.arrow_angle)
            || !(0.1..=20.).contains(&self.text_scale)
            || self.quality > 5
            || self.marker_type > 2
            || self.scale.iter().any(|x| *x <= 0. || *x > 1.)
            || [
                self.border_width,
                self.marker_size,
                self.marker_width,
                self.line_width,
                self.dash,
                self.gap,
                self.arrow_size,
            ]
            .iter()
            .any(|x| *x < 0. || *x > 1000.)
        {
            return Err(RenderError::InvalidSettings);
        }
        if self.dynamic_labels.len() > 512 {
            return Err(RenderError::InvalidSettings);
        }
        let mut bytes = 0usize;
        let mut seen = std::collections::HashSet::new();
        for label in self.custom_label.iter().chain(self.dynamic_labels.iter()) {
            if label.width.checked_mul(label.height) != Some(label.alpha.len())
                || label.width > 8192
                || label.height > 4096
            {
                return Err(RenderError::InvalidSettings);
            }
            if seen.insert(Arc::as_ptr(label) as usize) {
                bytes = bytes
                    .checked_add(label.alpha.len())
                    .ok_or(RenderError::Allocation)?;
            }
            if bytes > 32_000_000 {
                return Err(RenderError::InvalidSettings);
            }
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderError {
    Dimensions,
    InvalidSettings,
    Cancelled,
    Allocation,
}
impl std::fmt::Display for RenderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for RenderError {}
fn zeros<T: Default + Clone>(n: usize) -> Result<Vec<T>, RenderError> {
    let mut v = Vec::new();
    v.try_reserve_exact(n)
        .map_err(|_| RenderError::Allocation)?;
    v.resize(n, T::default());
    Ok(v)
}
fn checkpoint(cb: &mut impl FnMut() -> bool) -> Result<(), RenderError> {
    if cb() {
        Ok(())
    } else {
        Err(RenderError::Cancelled)
    }
}
mod mask;
pub use mask::mask;

/// Convert a known straight RGBA source once, before analysis. AE worlds are
/// already premultiplied. Never guess association from HDR channel values.
pub fn premultiply_straight([r, g, b, a]: Pixel) -> Pixel {
    if a == 0. {
        [0.; 4]
    } else {
        [r * a, g * a, b * a, a]
    }
}
/// Eight-connected components in scan order. At most 512 visible boxes.
/// Quality sampling is an independent policy; the original CPU policy is unknown.
pub fn detect(
    m: &[u8],
    w: usize,
    h: usize,
    quality: usize,
    cb: &mut impl FnMut() -> bool,
) -> Result<Vec<Box2>, RenderError> {
    detect_min_area(m, w, h, quality, 0., cb)
}
pub fn detect_min_area(
    m: &[u8],
    w: usize,
    h: usize,
    quality: usize,
    min_area: f32,
    cb: &mut impl FnMut() -> bool,
) -> Result<Vec<Box2>, RenderError> {
    if !min_area.is_finite() || min_area < 0. {
        return Err(RenderError::InvalidSettings);
    }
    if w.checked_mul(h) != Some(m.len()) || w == 0 || h == 0 || quality > 5 {
        return Err(RenderError::Dimensions);
    }
    let step = [1, 2, 3, 4, 6, 8][quality];
    let gw = w.div_ceil(step);
    let gh = h.div_ceil(step);
    let mut visited = zeros::<u8>(gw * gh)?;
    // Visit maximal horizontal spans, never an entire stack of individual
    // pixels. Claim each span on discovery so adjacent rows cannot queue
    // the same run twice. The outer loop still determines component order.
    let mut stack = Vec::<(usize, usize, usize)>::new();
    let mut until_poll = 4096usize;
    let claim = |visited: &mut [u8], x: usize, y: usize, cb: &mut _| -> Result<_, RenderError> {
        let row = &m[y * step * w..];
        let mut lo = x;
        let mut hi = x + 1;
        while lo > 0 && row[(lo - 1) * step] != 0 {
            lo -= 1;
            if (x - lo).is_multiple_of(4096) {
                checkpoint(cb)?;
            }
        }
        while hi < gw && row[hi * step] != 0 {
            hi += 1;
            if (hi - x).is_multiple_of(4096) {
                checkpoint(cb)?;
            }
        }
        visited[y * gw + lo..y * gw + hi].fill(1);
        Ok((lo, hi, y))
    };
    let mut boxes = Vec::new();
    for gy in 0..gh {
        checkpoint(cb)?;
        let m_row = &m[(gy * step) * w..];
        let v_row_off = gy * gw;
        let mut gx = 0;
        while gx < gw {
            if step == 1 {
                while gx + 8 <= gw && u64::from_ne_bytes(m_row[gx..gx + 8].try_into().unwrap()) == 0
                {
                    gx += 8;
                }
                if gx >= gw {
                    break;
                }
            }
            if m_row[gx * step] == 0 {
                gx += 1;
                continue;
            }
            let idx = v_row_off + gx;
            if visited[idx] != 0 {
                gx += 1;
                continue;
            }
            let seed = claim(&mut visited, gx, gy, cb)?;
            stack.try_reserve(1).map_err(|_| RenderError::Allocation)?;
            stack.push(seed);
            let (mut xmin, mut xmax, mut ymin, mut ymax) = (gx, gx, gy, gy);
            let mut count = 0usize;
            gx = seed.1;
            while let Some((lo, hi, y)) = stack.pop() {
                count += hi - lo;
                if hi - lo >= until_poll {
                    checkpoint(cb)?;
                    until_poll = 4096;
                } else {
                    until_poll -= hi - lo;
                }
                xmin = xmin.min(lo);
                xmax = xmax.max(hi - 1);
                ymin = ymin.min(y);
                ymax = ymax.max(y);
                // One sample beyond each end preserves diagonal connectivity
                // even at the last truncated preview cell.
                for yy in [y.wrapping_sub(1), y + 1] {
                    if yy >= gh {
                        continue;
                    }
                    let row = &m[yy * step * w..];
                    let mut x = lo.saturating_sub(1);
                    let end = (hi + 1).min(gw);
                    while x < end {
                        if visited[yy * gw + x] != 0 || row[x * step] == 0 {
                            x += 1;
                            continue;
                        }
                        let run = claim(&mut visited, x, yy, cb)?;
                        stack.try_reserve(1).map_err(|_| RenderError::Allocation)?;
                        stack.push(run);
                        x = run.1;
                    }
                }
            }
            if (count as f32 * (step * step) as f32) < min_area {
                continue;
            }
            boxes.push(Box2 {
                x0: (xmin * step) as f32,
                y0: (ymin * step) as f32,
                x1: ((xmax + 1) * step).min(w) as f32,
                y1: ((ymax + 1) * step).min(h) as f32,
            });
            if boxes.len() == 512 {
                return Ok(boxes);
            }
        }
    }
    Ok(boxes)
}
// A canvas may have just a few mark/label rows. Reserve fallibly once,
// then initialize a packed scanline only on its first use. Reuse those
// scanlines for all subsequent passes within this render.
#[derive(Clone, Copy)]
struct CoverageRow {
    base: usize,
    dirty: u64,
}
impl CoverageRow {
    fn spans(self, block: usize, w: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
        let mut bits = self.dirty;
        std::iter::from_fn(move || {
            if bits == 0 {
                return None;
            }
            let first = bits.trailing_zeros();
            let end = first + (bits >> first).trailing_ones();
            bits &= u64::MAX.checked_shl(end).unwrap_or(0);
            Some(first as usize * block..(end as usize * block).min(w))
        })
    }
}
struct Coverage {
    w: usize,
    h: usize,
    block: usize,
    a: Vec<f32>,
    rows: Vec<Option<CoverageRow>>,
}
impl Coverage {
    fn new(w: usize, h: usize) -> Result<Self, RenderError> {
        let mut a = Vec::new();
        a.try_reserve_exact(w.checked_mul(h).ok_or(RenderError::Dimensions)?)
            .map_err(|_| RenderError::Allocation)?;
        Ok(Self {
            w,
            h,
            a,
            block: w.div_ceil(64).max(16),
            rows: zeros(h)?,
        })
    }
    fn clear(&mut self) {
        for row in self.rows.iter_mut().flatten() {
            for span in row.spans(self.block, self.w) {
                self.a[row.base + span.start..row.base + span.end].fill(0.);
            }
            row.dirty = 0;
        }
    }
    fn region(&mut self, b: Box2, mut f: impl FnMut(f32, f32) -> f32) {
        let x0 = (b.x0.floor() as i32).max(0);
        let x1 = (b.x1.ceil() as i32).min(self.w as i32);
        let y0 = (b.y0.floor() as i32).max(0);
        let y1 = (b.y1.ceil() as i32).min(self.h as i32);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let (ux0, uy0, ux1, uy1) = (x0 as usize, y0 as usize, x1 as usize, y1 as usize);
        let touched =
            (u64::MAX << (ux0 / self.block)) & (u64::MAX >> (63 - (ux1 - 1) / self.block));
        for y in uy0..uy1 {
            let slot = self.rows[y].get_or_insert_with(|| {
                let base = self.a.len();
                // Each of h rows can grow a by w only once. The reservation
                // above covers even a dense overlay, independent of draw order.
                self.a.resize(base + self.w, 0.);
                CoverageRow { base, dirty: 0 }
            });
            slot.dirty |= touched;
            let fy = y as f32 + 0.5;
            let row = &mut self.a[slot.base + ux0..slot.base + ux1];
            for (dx, dst) in row.iter_mut().enumerate() {
                let val = f((ux0 + dx) as f32 + 0.5, fy);
                if val > *dst {
                    *dst = val.min(1.);
                }
            }
        }
    }
    fn rect(&mut self, b: Box2) {
        self.region(b, |x, y| {
            ((x - b.x0).min(b.x1 - x).min(y - b.y0).min(b.y1 - y) + 0.5).clamp(0., 1.)
        });
    }
    fn segment(&mut self, a: [f32; 2], b: [f32; 2], r: f32, dash: Option<(f32, f32, f32)>) {
        if r <= 0. {
            return;
        }
        let vx = b[0] - a[0];
        let vy = b[1] - a[1];
        let ll = vx * vx + vy * vy;
        let len = ll.sqrt();
        self.region(
            Box2 {
                x0: a[0].min(b[0]) - r - 1.,
                y0: a[1].min(b[1]) - r - 1.,
                x1: a[0].max(b[0]) + r + 1.,
                y1: a[1].max(b[1]) + r + 1.,
            },
            |x, y| {
                let t = if ll > 0. {
                    ((x - a[0]) * vx + (y - a[1]) * vy) / ll
                } else {
                    0.
                };
                let t = t.clamp(0., 1.);
                if let Some((on, off, start)) = dash
                    && (on <= 0. || (on + off > 0. && (start + t * len) % (on + off) > on))
                {
                    return 0.;
                }
                let dist = ((x - a[0] - t * vx).powi(2) + (y - a[1] - t * vy).powi(2)).sqrt();
                (r + 0.5 - dist).clamp(0., 1.)
            },
        );
    }
    fn triangle(&mut self, a: [f32; 2], b: [f32; 2], c: [f32; 2]) {
        fn edge(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
            (p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0])
        }
        let area = edge(a, b, c);
        if area.abs() < 0.001 {
            return;
        }
        self.region(
            Box2 {
                x0: a[0].min(b[0]).min(c[0]) - 1.,
                y0: a[1].min(b[1]).min(c[1]) - 1.,
                x1: a[0].max(b[0]).max(c[0]) + 1.,
                y1: a[1].max(b[1]).max(c[1]) + 1.,
            },
            |x, y| {
                let mut n = 0.;
                for ox in [-0.25, 0.25] {
                    for oy in [-0.25, 0.25] {
                        let p = [x + ox, y + oy];
                        let u = edge(a, b, p) / area;
                        let v = edge(b, c, p) / area;
                        let w = edge(c, a, p) / area;
                        if u >= 0. && v >= 0. && w >= 0. {
                            n += 0.25;
                        }
                    }
                }
                n
            },
        );
    }
    fn composite(&self, out: &mut [Pixel], color: Color, opacity: f32) {
        if opacity <= 0. || color[3] <= 0. {
            return;
        }
        let (cr, cg, cb, ca) = (color[0], color[1], color[2], color[3]);
        for (y, &slot) in self.rows.iter().enumerate() {
            let Some(row) = slot else {
                continue;
            };
            let base = row.base;
            for span in row.spans(self.block, self.w) {
                let (x0, x1) = (span.start, span.end);
                let range = y * self.w + x0..y * self.w + x1;
                for (p, &cov) in out[range].iter_mut().zip(&self.a[base + x0..base + x1]) {
                    if cov <= 0. {
                        continue;
                    }
                    let a = (cov * ca * opacity).clamp(0., 1.);
                    let inv = 1. - a;
                    if a <= 0. {
                        continue;
                    }
                    if inv <= 0. {
                        // Opaque coverage replaces non-finite 32fpc source pixels cleanly
                        // instead of producing Inf * 0.0 = NaN.
                        p[0] = cr;
                        p[1] = cg;
                        p[2] = cb;
                        p[3] = 1.;
                    } else if p[3] == 0. {
                        // Preserve untouched hidden RGB, but never reveal it through
                        // a partially covered overlay on a transparent pixel.
                        *p = [cr * a, cg * a, cb * a, a];
                    } else {
                        p[0] = cr * a + p[0] * inv;
                        p[1] = cg * a + p[1] * inv;
                        p[2] = cb * a + p[2] * inv;
                        p[3] = a + p[3] * inv;
                    }
                }
            }
        }
    }
}
fn point(a: [f32; 2], b: [f32; 2], c: [f32; 2], t: f32) -> [f32; 2] {
    let u = 1. - t;
    [
        u * u * a[0] + 2. * u * t * b[0] + t * t * c[0],
        u * u * a[1] + 2. * u * t * b[1] + t * t * c[1],
    ]
}
fn connection(c: &mut Coverage, a: [f32; 2], b: [f32; 2], s: &Settings) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = dx.hypot(dy);
    if len < 0.001 {
        return;
    }
    let control = [
        (a[0] + b[0]) * 0.5 - dy * s.curvature,
        (a[1] + b[1]) * 0.5 + dx * s.curvature,
    ];
    let scale = (s.scale[0] + s.scale[1]) * 0.5;
    let samples = ((len * (1. + s.curvature.abs()) / 2.).ceil() as usize).clamp(16, 2048);
    let mut previous = a;
    let mut traveled = 0.;
    for i in 1..=samples {
        let next = point(a, control, b, i as f32 / samples as f32);
        let dash = s
            .dashed
            .then_some((s.dash * scale, s.gap * scale, traveled));
        c.segment(previous, next, s.line_width * scale, dash);
        traveled += (next[0] - previous[0]).hypot(next[1] - previous[1]);
        previous = next;
    }
    if s.arrows && s.arrow_size > 0. {
        let t = s.arrow_position;
        let p = point(a, control, b, t);
        let vx = 2. * ((1. - t) * (control[0] - a[0]) + t * (b[0] - control[0]));
        let vy = 2. * ((1. - t) * (control[1] - a[1]) + t * (b[1] - control[1]));
        let angle = vy.atan2(vx);
        let spread = s.arrow_angle.to_radians();
        let size = s.arrow_size * scale;
        let left = [
            p[0] - size * (angle - spread).cos(),
            p[1] - size * (angle - spread).sin(),
        ];
        let right = [
            p[0] - size * (angle + spread).cos(),
            p[1] - size * (angle + spread).sin(),
        ];
        if s.arrow_filled {
            c.triangle(p, left, right)
        } else {
            c.segment(left, p, s.line_width * scale, None);
            c.segment(p, right, s.line_width * scale, None);
        }
    }
}
// Small original 5x7 numeric font. No external or extracted font atlas.
fn glyph(ch: char) -> [u8; 7] {
    match ch {
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        'x' => [0, 0, 17, 10, 4, 10, 17],
        'y' => [0, 0, 17, 17, 15, 1, 14],
        ':' => [0, 4, 4, 0, 4, 4, 0],
        '-' => [0, 0, 0, 14, 0, 0, 0],
        'w' | 'W' => [0, 0, 17, 17, 21, 21, 10],
        'h' | 'H' => [16, 16, 30, 17, 17, 17, 17],
        'a' | 'A' => [0, 0, 14, 1, 15, 17, 15],
        '#' => [10, 10, 31, 10, 31, 10, 10],
        '%' => [25, 25, 2, 4, 8, 19, 19],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 18, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        c if c.is_ascii_lowercase() => glyph(c.to_ascii_uppercase()),
        _ => [0; 7],
    }
}
struct LabelLayout {
    bounds: Box2,
    region: Box2,
    text: String,
    index: usize,
    raster: Option<Arc<LabelRaster>>,
    rows: Vec<Vec<char>>,
}
fn label_padding(s: &Settings) -> [f32; 2] {
    let outline = if s.typography.style == 1 {
        s.typography.style_width
    } else {
        0.
    };
    let accent = if s.typography.decoration > 0 {
        s.typography.style_width
    } else {
        0.
    };
    let pads = if s.text_background || s.typography.decoration > 0 {
        s.text_padding
    } else {
        [0.; 2]
    };
    [
        (pads[0] + outline + accent) * s.scale[0],
        (pads[1]
            + outline
            + accent
            + if s.typography.decoration == 4 {
                12.
            } else {
                0.
            })
            * s.scale[1],
    ]
}
fn visual_bounds(b: Box2, s: &Settings) -> Box2 {
    let pads = label_padding(s);
    Box2 {
        x0: b.x0 - pads[0],
        y0: b.y0 - pads[1],
        x1: b.x1 + pads[0],
        y1: b.y1 + pads[1],
    }
}
fn padded(b: Box2, s: &Settings) -> Box2 {
    Box2 {
        x0: b.x0 - s.text_padding[0] * s.scale[0],
        x1: b.x1 + s.text_padding[0] * s.scale[0],
        y0: b.y0 - s.text_padding[1] * s.scale[1],
        y1: b.y1 + s.text_padding[1] * s.scale[1],
    }
}
fn intersects(a: Box2, b: Box2) -> bool {
    a.x0 < b.x1 && a.x1 > b.x0 && a.y0 < b.y1 && a.y1 > b.y0
}
fn make_label(b: Box2, index: usize, text: &str, s: &Settings, w: usize, h: usize) -> LabelLayout {
    let raster = s
        .dynamic_labels
        .get(index)
        .cloned()
        .or_else(|| s.custom_label.clone());
    let text = text.to_string();
    let rows = if raster.is_some() {
        Vec::new()
    } else {
        text.replace("\r\n", "\n")
            .replace('\r', "\n")
            .split('\n')
            .map(|s| s.chars().collect::<Vec<_>>())
            .collect::<Vec<_>>()
    };
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let size = match &raster {
        Some(label) => [
            label.width as f32 * s.scale[0],
            label.height as f32 * s.scale[1],
        ],
        None => [
            ((columns as f32 * (6. + s.typography.tracking) - 1. - s.typography.tracking)
                * s.text_scale
                * s.scale[0])
                .max(0.),
            if columns == 0 {
                0.
            } else {
                (7. + (rows.len() - 1) as f32 * 9.) * s.text_scale * s.scale[1]
            },
        ],
    };
    let mut bounds = crate::typography::place(b, size, s.scale, s.text_offset, &s.typography);
    if s.typography.keep_in_frame {
        bounds = crate::typography::inset_frame(bounds, [w, h], label_padding(s));
    }
    LabelLayout {
        bounds,
        region: b,
        text,
        index,
        raster,
        rows,
    }
}
fn glyph_alpha(l: &LabelLayout, s: &Settings, x: f32, y: f32) -> f32 {
    if x < l.bounds.x0 || x >= l.bounds.x1 || y < l.bounds.y0 || y >= l.bounds.y1 {
        return 0.;
    }
    if let Some(raster) = &l.raster {
        let xx = ((x - l.bounds.x0) / s.scale[0]).floor() as usize;
        let yy = ((y - l.bounds.y0) / s.scale[1]).floor() as usize;
        return raster
            .alpha
            .get(yy * raster.width + xx)
            .filter(|_| xx < raster.width && yy < raster.height)
            .map_or(0., |a| *a as f32 / 255.);
    }
    let fx = (x - l.bounds.x0) / (s.text_scale * s.scale[0]);
    let fy = (y - l.bounds.y0) / (s.text_scale * s.scale[1]);
    let advance = 6. + s.typography.tracking;
    let index = (fx / advance).floor() as usize;
    let col = (fx - index as f32 * advance).floor() as usize;
    let line = (fy / 9.).floor() as usize;
    let row = (fy - line as f32 * 9.).floor() as usize;
    if col >= 5 || row >= 7 {
        return 0.;
    }
    let bits = l
        .rows
        .get(line)
        .and_then(|line| line.get(index))
        .map_or([0; 7], |c| glyph(*c));
    f32::from(u8::from(bits[row] & (1 << (4 - col)) != 0))
}
fn draw_label(c: &mut Coverage, l: &LabelLayout, s: &Settings) {
    if l.bounds.x0 >= l.bounds.x1 || l.bounds.y0 >= l.bounds.y1 {
        return;
    }
    if s.typography.style == 0 {
        if l.raster.is_some() {
            c.region(l.bounds, |x, y| glyph_alpha(l, s, x, y));
            return;
        }
        let sx = s.text_scale * s.scale[0];
        let sy = s.text_scale * s.scale[1];
        for (line, text) in l.rows.iter().enumerate() {
            for (i, ch) in text.iter().enumerate() {
                for (row, bits) in glyph(*ch).iter().enumerate() {
                    for col in 0..5 {
                        if bits & (1 << (4 - col)) != 0 {
                            let x0 = l.bounds.x0
                                + (i as f32 * (6. + s.typography.tracking) + col as f32) * sx;
                            let y0 = l.bounds.y0 + (line * 9 + row) as f32 * sy;
                            c.rect(Box2 {
                                x0,
                                y0,
                                x1: x0 + sx,
                                y1: y0 + sy,
                            });
                        }
                    }
                }
            }
        }
        return;
    }
    let radius = s.typography.style_width;
    let bounds = if s.typography.style == 1 {
        Box2 {
            x0: l.bounds.x0 - radius * s.scale[0],
            y0: l.bounds.y0 - radius * s.scale[1],
            x1: l.bounds.x1 + radius * s.scale[0],
            y1: l.bounds.y1 + radius * s.scale[1],
        }
    } else {
        l.bounds
    };
    c.region(bounds, |x, y| match s.typography.style {
        1 => {
            let mut outer = glyph_alpha(l, s, x, y);
            for [dx, dy] in [
                [1., 0.],
                [-1., 0.],
                [0., 1.],
                [0., -1.],
                [0.707, 0.707],
                [-0.707, 0.707],
                [0.707, -0.707],
                [-0.707, -0.707],
            ] {
                outer = outer.max(glyph_alpha(
                    l,
                    s,
                    x + dx * radius * s.scale[0],
                    y + dy * radius * s.scale[1],
                ));
            }
            (outer - glyph_alpha(l, s, x, y)).max(0.)
        }
        2 => {
            let pitch = s.text_scale.max(1.);
            let fx = (x - l.bounds.x0) / s.scale[0];
            let fy = (y - l.bounds.y0) / s.scale[1];
            let cx = (fx / pitch).floor() * pitch + pitch * 0.5;
            let cy = (fy / pitch).floor() * pitch + pitch * 0.5;
            let alpha = glyph_alpha(
                l,
                s,
                l.bounds.x0 + cx * s.scale[0],
                l.bounds.y0 + cy * s.scale[1],
            );
            let r = pitch * (0.3 + 0.08 * radius).min(0.49);
            alpha
                * (0.5 + (r - (fx - cx).hypot(fy - cy)) * s.scale[0].min(s.scale[1])).clamp(0., 1.)
        }
        _ => {
            let period = (2. * s.text_scale).max(2.);
            let row = ((y - l.bounds.y0) / s.scale[1]).rem_euclid(period);
            glyph_alpha(l, s, x, y) * if row < period * 0.5 { 1. } else { 0.15 }
        }
    });
}
fn decoration(c: &mut Coverage, l: &LabelLayout, s: &Settings) {
    if s.typography.decoration == 0 || l.bounds.x0 >= l.bounds.x1 || l.bounds.y0 >= l.bounds.y1 {
        return;
    }
    let b = padded(l.bounds, s);
    let unit = (s.scale[0] + s.scale[1]) * 0.5;
    let stroke = s.typography.style_width * unit;
    match s.typography.decoration {
        1 => {
            let length = (6. * s.text_scale * unit).min((b.x1 - b.x0).min(b.y1 - b.y0) * 0.4);
            for (x, y, dx, dy) in [
                (b.x0, b.y0, 1., 1.),
                (b.x1, b.y0, -1., 1.),
                (b.x0, b.y1, 1., -1.),
                (b.x1, b.y1, -1., -1.),
            ] {
                c.segment([x, y], [x + dx * length, y], stroke, None);
                c.segment([x, y], [x, y + dy * length], stroke, None);
            }
        }
        2 => c.segment([b.x0, b.y1], [b.x1, b.y1], stroke, None),
        3 => {
            let a = l.region.center();
            let center = [(b.x0 + b.x1) * 0.5, (b.y0 + b.y1) * 0.5];
            let edge = [if a[0] < center[0] { b.x0 } else { b.x1 }, center[1]];
            c.segment(a, [a[0], edge[1]], stroke, None);
            c.segment([a[0], edge[1]], edge, stroke, None);
        }
        _ => {
            // Geometry-derived data bars, stable for identical readouts and frame order.
            let mut hash = (l.index as u32).wrapping_add(0x9e3779b9);
            for byte in l.text.bytes() {
                hash = (hash ^ u32::from(byte)).wrapping_mul(16777619);
            }
            for n in 0..16 {
                let x = b.x0 + (b.x1 - b.x0) * n as f32 / 16.;
                let height = (2. + ((hash >> (n % 16)) & 7) as f32) * unit;
                c.segment(
                    [x, b.y1 + 2. * unit],
                    [x, b.y1 + 2. * unit + height],
                    stroke,
                    None,
                );
            }
        }
    }
}
#[derive(Debug)]
pub struct Output {
    pub pixels: Vec<Pixel>,
    pub boxes: Vec<Box2>,
}
pub fn render(
    input: &[Pixel],
    w: usize,
    h: usize,
    s: &Settings,
    mut cb: impl FnMut() -> bool,
) -> Result<Output, RenderError> {
    let analysis = crate::analysis::analyze(input, w, h, s, &mut cb)?;
    render_prepared(input, w, h, s, &analysis, cb)
}
pub fn render_prepared(
    input: &[Pixel],
    w: usize,
    h: usize,
    s: &Settings,
    analysis: &crate::analysis::Analysis,
    cb: impl FnMut() -> bool,
) -> Result<Output, RenderError> {
    render_buffer(std::borrow::Cow::Borrowed(input), w, h, s, analysis, cb)
}

/// Consume a private decoded frame after analysis. Never alias AE's input.
pub fn render_prepared_owned(
    input: Vec<Pixel>,
    w: usize,
    h: usize,
    s: &Settings,
    analysis: &crate::analysis::Analysis,
    cb: impl FnMut() -> bool,
) -> Result<Output, RenderError> {
    render_buffer(std::borrow::Cow::Owned(input), w, h, s, analysis, cb)
}

fn render_buffer(
    input: std::borrow::Cow<'_, [Pixel]>,
    w: usize,
    h: usize,
    s: &Settings,
    analysis: &crate::analysis::Analysis,
    mut cb: impl FnMut() -> bool,
) -> Result<Output, RenderError> {
    s.validate()?;
    let count = analysis.detected.len();
    if w == 0
        || h == 0
        || w.checked_mul(h) != Some(input.len())
        || analysis.dimensions != [w, h]
        || count > 512
        || count != analysis.stable.len()
        || count != analysis.texts.len()
        || !analysis.tracks.is_empty() && analysis.tracks.len() != count
        || analysis
            .mask
            .as_ref()
            .is_some_and(|m| m.len() != input.len())
        || s.show_mask && !s.alpha_layer && analysis.mask.is_none()
    {
        return Err(RenderError::Dimensions);
    }
    checkpoint(&mut cb)?;
    let stable = &analysis.stable;
    let boxes = if s.stabilization.enabled && s.stabilization.scope == 2 {
        stable.clone()
    } else {
        analysis.detected.clone()
    };
    // A borrowed preview builds its replacement directly. A private AE
    // decode is overwritten in place. Both paths poll between bounded spans.
    let mut out = match input {
        std::borrow::Cow::Owned(v) => v,
        std::borrow::Cow::Borrowed(src) => {
            let mut v = Vec::new();
            v.try_reserve_exact(src.len())
                .map_err(|_| RenderError::Allocation)?;
            if !s.alpha_layer && !s.show_mask {
                v.extend_from_slice(src);
            }
            v
        }
    };
    const BATCH: usize = 262_144;
    if s.alpha_layer {
        if out.is_empty() {
            out.resize(w * h, [0.; 4]);
        } else {
            for part in out.chunks_mut(BATCH) {
                checkpoint(&mut cb)?;
                part.fill([0.; 4]);
            }
        }
    } else if s.show_mask {
        let mask = analysis.mask.as_ref().ok_or(RenderError::Dimensions)?;
        let grayscale = |&v: &u8| {
            let v = f32::from(v);
            [v, v, v, 1.]
        };
        if out.is_empty() {
            for part in mask.chunks(BATCH) {
                checkpoint(&mut cb)?;
                out.extend(part.iter().map(grayscale));
            }
        } else {
            for (dst, src) in out.chunks_mut(BATCH).zip(mask.chunks(BATCH)) {
                checkpoint(&mut cb)?;
                for (pixel, v) in dst.iter_mut().zip(src) {
                    *pixel = grayscale(v);
                }
            }
        }
    }
    let draw_trails = s.motion.trails
        && s.motion.opacity > 0.
        && s.motion.width > 0.
        && !analysis.tracks.is_empty();
    let draw_vectors = s.motion.vectors
        && s.motion.opacity > 0.
        && s.motion.width > 0.
        && !analysis.tracks.is_empty();
    let draw_boxes = s.boxes && !boxes.is_empty();
    let draw_connections = s.connections && boxes.len() > 1 && s.line_opacity > 0.;
    let draw_markers = s.markers && !boxes.is_empty();
    let draw_text = s.text && s.typography.opacity > 0. && !stable.is_empty();
    if !(draw_trails || draw_vectors || draw_boxes || draw_connections || draw_markers || draw_text)
    {
        checkpoint(&mut cb)?;
        return Ok(Output { pixels: out, boxes });
    }
    let mut c = Coverage::new(w, h)?;
    let scale = (s.scale[0] + s.scale[1]) * 0.5;
    if draw_trails {
        for age in (1..=s.motion.frames).rev() {
            checkpoint(&mut cb)?;
            for (index, track) in analysis.tracks.iter().enumerate() {
                if let Some(pair) = track.boxes.get(age - 1..=age) {
                    let a = if age == 1 && s.stabilization.enabled && s.stabilization.scope >= 1 {
                        stable[index].center()
                    } else {
                        pair[0].center()
                    };
                    let b = pair[1].center();
                    if s.motion.style != 2 {
                        c.segment(
                            a,
                            b,
                            s.motion.width * scale,
                            if s.motion.style == 1 {
                                Some((6. * scale, 4. * scale, 0.))
                            } else {
                                None
                            },
                        );
                    }
                    if s.motion.style == 2 {
                        let r = s.motion.width * scale;
                        c.region(
                            Box2 {
                                x0: b[0] - r - 1.,
                                y0: b[1] - r - 1.,
                                x1: b[0] + r + 1.,
                                y1: b[1] + r + 1.,
                            },
                            |x, y| (r + 0.5 - (x - b[0]).hypot(y - b[1])).clamp(0., 1.),
                        );
                    }
                }
            }
            let fade =
                ((s.motion.frames - age + 1) as f32 / s.motion.frames as f32).powf(s.motion.fade);
            c.composite(&mut out, s.motion.color, s.motion.opacity * fade);
            c.clear();
        }
    }
    if draw_vectors {
        for (index, track) in analysis.tracks.iter().enumerate() {
            checkpoint(&mut cb)?;
            if let Some(v) = track.velocity(s.scale, s.interval, s.motion.frames) {
                let a = if s.stabilization.enabled && s.stabilization.scope >= 1 {
                    stable[index].center()
                } else {
                    track.boxes[0].center()
                };
                let dx = v[0] * s.motion.vector_scale * s.scale[0];
                let dy = v[1] * s.motion.vector_scale * s.scale[1];
                let len = dx.hypot(dy);
                if len > 0.01 {
                    let limit = (2000. * scale / len).min(1.);
                    let b = [a[0] + dx * limit, a[1] + dy * limit];
                    c.segment(a, b, s.motion.width * scale, None);
                    let angle = dy.atan2(dx);
                    let size = (8. * scale).min(len * 0.4);
                    for turn in [-0.5f32, 0.5] {
                        c.segment(
                            b,
                            [
                                b[0] - size * (angle + turn).cos(),
                                b[1] - size * (angle + turn).sin(),
                            ],
                            s.motion.width * scale,
                            None,
                        );
                    }
                }
            }
        }
        c.composite(&mut out, s.motion.color, s.motion.opacity);
        c.clear();
    }
    if draw_boxes {
        if s.fill_opacity > 0. && s.fill[3] > 0. {
            for b in &boxes {
                checkpoint(&mut cb)?;
                c.rect(*b);
            }
            c.composite(&mut out, s.fill, s.fill_opacity);
            c.clear();
        }
        let r = s.border_width * scale;
        if r > 0. {
            for b in &boxes {
                checkpoint(&mut cb)?;
                let cx = (b.x0 + b.x1) * 0.5;
                let cy = (b.y0 + b.y1) * 0.5;
                let half_gap_x = (b.x1 - b.x0) * s.gap_size * 0.5;
                let half_gap_y = (b.y1 - b.y0) * s.gap_size * 0.5;
                let paint = |x: f32, y: f32| {
                    let vertical = (x - b.x0).min(b.x1 - x) < r;
                    let horizontal = (y - b.y0).min(b.y1 - y) < r;
                    let gapx = s.gaps && (x - cx).abs() < half_gap_x;
                    let gapy = s.gaps && (y - cy).abs() < half_gap_y;
                    if (horizontal && !gapx) || (vertical && !gapy) {
                        1.
                    } else {
                        0.
                    }
                };
                if b.x1 - b.x0 > 2. * r + 2. && b.y1 - b.y0 > 2. * r + 2. {
                    for strip in [
                        Box2 { y1: b.y0 + r, ..*b },
                        Box2 { y0: b.y1 - r, ..*b },
                        Box2 { x1: b.x0 + r, ..*b },
                        Box2 { x0: b.x1 - r, ..*b },
                    ] {
                        c.region(strip, paint);
                    }
                } else {
                    c.region(*b, paint);
                }
            }
            c.composite(&mut out, s.border, 1.);
            c.clear();
        }
    }
    if draw_connections {
        for pair in boxes.windows(2) {
            checkpoint(&mut cb)?;
            connection(&mut c, pair[0].center(), pair[1].center(), s);
        }
        if boxes.len() > 2 {
            connection(
                &mut c,
                boxes[boxes.len() - 1].center(),
                boxes[0].center(),
                s,
            );
        }
        c.composite(&mut out, s.line_color, s.line_opacity);
        c.clear();
    }
    if draw_markers {
        let marker_boxes = if s.stabilization.enabled && s.stabilization.scope >= 1 {
            stable
        } else {
            &boxes
        };
        for b in marker_boxes {
            checkpoint(&mut cb)?;
            let p = b.center();
            let size = s.marker_size * scale;
            if size <= 0. {
                continue;
            }
            let r = s.marker_width * scale;
            let half = size * 0.5;
            match s.marker_type {
                0 => c.region(
                    Box2 {
                        x0: p[0] - size - 1.,
                        y0: p[1] - size - 1.,
                        x1: p[0] + size + 1.,
                        y1: p[1] + size + 1.,
                    },
                    |x, y| (size + 0.5 - (x - p[0]).hypot(y - p[1])).clamp(0., 1.),
                ),
                1 => {
                    c.segment([p[0] - half, p[1]], [p[0] + half, p[1]], r, None);
                    c.segment([p[0], p[1] - half], [p[0], p[1] + half], r, None);
                }
                _ => {
                    c.segment(
                        [p[0] - half, p[1] - half],
                        [p[0] + half, p[1] + half],
                        r,
                        None,
                    );
                    c.segment(
                        [p[0] - half, p[1] + half],
                        [p[0] + half, p[1] - half],
                        r,
                        None,
                    );
                }
            }
        }
        c.composite(&mut out, s.marker_color, 1.);
        c.clear();
    }
    if draw_text {
        let mut layouts = Vec::new();
        for (index, b) in stable.iter().take(s.typography.max_labels).enumerate() {
            checkpoint(&mut cb)?;
            let mut layout = make_label(*b, index, &analysis.texts[index], s, w, h);
            if s.typography.avoid_overlap {
                let initial = layout.bounds;
                let stride = (initial.y1 - initial.y0)
                    + 2. * s.text_padding[1] * s.scale[1]
                    + 2. * s.scale[1];
                for trial in 0..17 {
                    let shift = if trial == 0 {
                        0.
                    } else {
                        ((trial + 1) / 2) as f32 * stride * if trial % 2 == 1 { -1. } else { 1. }
                    };
                    let mut candidate = Box2 {
                        y0: initial.y0 + shift,
                        y1: initial.y1 + shift,
                        ..initial
                    };
                    if s.typography.keep_in_frame {
                        candidate =
                            crate::typography::inset_frame(candidate, [w, h], label_padding(s));
                    }
                    layout.bounds = candidate;
                    if !layouts.iter().any(|other: &LabelLayout| {
                        intersects(
                            visual_bounds(layout.bounds, s),
                            visual_bounds(other.bounds, s),
                        )
                    }) {
                        break;
                    }
                    layout.bounds = initial;
                }
            }
            layouts.push(layout);
        }
        if s.text_background {
            for layout in &layouts {
                checkpoint(&mut cb)?;
                let bounds = padded(layout.bounds, s);
                if layout.bounds.x0 >= layout.bounds.x1 || layout.bounds.y0 >= layout.bounds.y1 {
                    continue;
                }
                let cx = (bounds.x0 + bounds.x1) * 0.5;
                let cy = (bounds.y0 + bounds.y1) * 0.5;
                let hx = (bounds.x1 - bounds.x0) * 0.5 / s.scale[0];
                let hy = (bounds.y1 - bounds.y0) * 0.5 / s.scale[1];
                let radius = s.text_radius.min(hx).min(hy);
                c.region(bounds, |x, y| {
                    let qx = ((x - cx) / s.scale[0]).abs() - hx + radius;
                    let qy = ((y - cy) / s.scale[1]).abs() - hy + radius;
                    let distance = qx.max(0.).hypot(qy.max(0.)) + qx.max(qy).min(0.) - radius;
                    (0.5 - distance * s.scale[0].min(s.scale[1])).clamp(0., 1.)
                });
            }
            c.composite(
                &mut out,
                s.text_background_color,
                s.text_background_opacity * s.typography.opacity,
            );
            c.clear();
        }
        for layout in &layouts {
            checkpoint(&mut cb)?;
            draw_label(&mut c, layout, s);
            decoration(&mut c, layout, s);
        }
        c.composite(&mut out, s.text_color, s.typography.opacity);
    }
    checkpoint(&mut cb)?;
    Ok(Output { pixels: out, boxes })
}

#[cfg(test)]
mod coverage_tests {
    use super::*;

    #[test]
    fn coverage_allocates_rows_once_and_clears_gaps_in_nonmonotonic_draw_order() {
        let mut c = Coverage::new(32, 100).unwrap();
        let pointer = c.a.as_ptr();
        assert!(c.a.is_empty());
        let mark = |x: f32, y: f32| Box2 {
            x0: x,
            x1: x + 1.,
            y0: y,
            y1: y + 1.,
        };
        let mut output = vec![[0.; 4]; 3200];
        for (x, y) in [(25., 97.), (6., 12.), (3., 97.), (5., 12.)] {
            c.region(mark(x, y), |_, _| 1.);
        }
        assert_eq!(c.a.len(), 64);
        c.composite(&mut output, [1.; 4], 1.);
        assert_eq!(output.iter().filter(|p| p[3] != 0.).count(), 4);
        assert_eq!(output[97 * 32 + 25], [1.; 4]);
        assert_eq!(output[12 * 32 + 5], [1.; 4]);
        c.clear();
        output.fill([0.; 4]);
        for x in [0., 31.] {
            c.region(mark(x, 97.), |_, _| 0.5);
        }
        c.composite(&mut output, [1.; 4], 1.);
        assert_eq!(output.iter().filter(|p| p[3] != 0.).count(), 2);
        assert_eq!(output[97 * 32 + 25], [0.; 4]);
        assert_eq!(output[97 * 32], [0.5; 4]);
        assert_eq!(c.a.len(), 64);
        c.clear();
        c.region(
            Box2 {
                x0: 0.,
                x1: 32.,
                y0: 0.,
                y1: 100.,
            },
            |_, _| 1.,
        );
        assert_eq!(c.a.len(), 3200);
        assert_eq!(c.a.as_ptr(), pointer);
        assert!(c.a.iter().all(|v| *v == 1.));
    }
}
