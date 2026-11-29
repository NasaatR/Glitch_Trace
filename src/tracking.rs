//! Deterministic range association; sparse observations, no retained frame images.
use crate::{core::Box2, motion::ExportOptions};
use std::collections::HashMap;
pub const MAX_FRAMES: usize = 30000;
pub const MAX_TRACKS: usize = 4096;
pub const MAX_SAMPLES: usize = 1000000;
#[derive(Clone, Debug)]
pub struct Observation {
    pub frame: i64,
    pub time: f64,
    pub bounds: Box2,
}
#[derive(Clone, Debug)]
pub struct Track {
    pub id: usize,
    pub samples: Vec<Observation>,
}
pub struct Tracker {
    tracks: Vec<Track>,
    active: Vec<usize>,
    config: ExportOptions,
    last_frame: Option<i64>,
    last_time: Option<f64>,
    count: usize,
    candidates: Vec<(f32, usize, usize)>,
}
fn area(b: Box2) -> f32 {
    (b.x1 - b.x0) * (b.y1 - b.y0)
}
fn valid(b: Box2) -> bool {
    [b.x0, b.y0, b.x1, b.y1].iter().all(|v| v.is_finite())
        && b.x1 > b.x0
        && b.y1 > b.y0
        && area(b).is_finite()
        && b.center().iter().all(|v| v.is_finite())
}
fn iou(a: Box2, b: Box2) -> f32 {
    let c = (a.x1.min(b.x1) - a.x0.max(b.x0)).max(0.) * (a.y1.min(b.y1) - a.y0.max(b.y0)).max(0.);
    c / (area(a) + area(b) - c).max(0.0001)
}
/// Preserve the existing cost ordering, then repair contested matches along
/// alternating paths. A cheap shared candidate must not invent a new lifetime
/// while an admissible one-to-one assignment to existing tracks still exists.
fn associate(
    track_count: usize,
    region_count: usize,
    candidates: &mut [(f32, usize, usize)],
    keep: &mut impl FnMut() -> bool,
) -> Result<Vec<Option<usize>>, String> {
    candidates.sort_unstable_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    let mut matched = vec![None; track_count];
    let mut owners = vec![None; region_count];
    let mut count = 0;
    for (n, &(_, t, r)) in candidates.iter().enumerate() {
        if n % 256 == 0 && !keep() {
            return Err("Cancelled".into());
        }
        if matched[t].is_none() && owners[r].is_none() {
            matched[t] = Some(r);
            owners[r] = Some(t);
            count += 1;
        }
    }
    if count == region_count || candidates.iter().all(|&(_, t, _)| matched[t].is_some()) {
        return Ok(matched);
    }
    let mut neighbors = vec![vec![]; track_count];
    for &(_, t, r) in candidates.iter() {
        neighbors[t].push(r);
    }
    let mut seen = vec![false; track_count];
    let mut parent = vec![usize::MAX; region_count];
    let mut queue = Vec::with_capacity(track_count);
    for start in 0..track_count {
        if count == region_count {
            break;
        }
        if matched[start].is_some() || neighbors[start].is_empty() {
            continue;
        }
        seen.fill(false);
        parent.fill(usize::MAX);
        queue.clear();
        queue.push(start);
        seen[start] = true;
        let mut at = 0;
        let mut free = None;
        while at < queue.len() && free.is_none() {
            if !keep() {
                return Err("Cancelled".into());
            }
            let t = queue[at];
            at += 1;
            for &r in &neighbors[t] {
                if parent[r] != usize::MAX {
                    continue;
                }
                parent[r] = t;
                if let Some(owner) = owners[r] {
                    if !seen[owner] {
                        seen[owner] = true;
                        queue.push(owner);
                    }
                } else {
                    free = Some(r);
                    break;
                }
            }
        }
        if let Some(mut r) = free {
            loop {
                let t = parent[r];
                let previous = matched[t].replace(r);
                owners[r] = Some(t);
                if let Some(previous) = previous {
                    r = previous;
                } else {
                    break;
                }
            }
            count += 1;
        }
    }
    Ok(matched)
}
impl Tracker {
    pub fn new(config: ExportOptions) -> Result<Self, String> {
        if !config.valid() {
            return Err("Invalid tracking settings".into());
        }
        Ok(Self {
            tracks: vec![],
            active: vec![],
            config,
            last_frame: None,
            last_time: None,
            count: 0,
            candidates: vec![],
        })
    }
    pub fn push(
        &mut self,
        frame: i64,
        time: f64,
        regions: &[Box2],
        keep: &mut impl FnMut() -> bool,
    ) -> Result<(), String> {
        if frame < 0
            || !time.is_finite()
            || self.last_time.is_some_and(|t| time <= t)
            || self.last_frame.is_some_and(|f| frame <= f)
            || regions.len() > 512
            || regions.iter().any(|b| !valid(*b))
        {
            return Err("Invalid or unordered tracking frame".into());
        }
        if !keep() {
            return Err("Cancelled".into());
        }
        self.last_frame = Some(frame);
        self.last_time = Some(time);
        self.active.retain(|i| {
            frame - self.tracks[*i].samples.last().unwrap().frame <= self.config.max_gap as i64 + 1
        });
        let size = self.config.distance * (self.config.max_gap + 1) as f32;
        let cell = |p: [f32; 2]| ((p[0] / size).floor() as i32, (p[1] / size).floor() as i32);
        let features: Vec<_> = regions.iter().map(|b| (b.center(), area(*b))).collect();
        let mut grid = HashMap::<(i32, i32), Vec<usize>>::with_capacity(regions.len());
        for (i, (center, _)) in features.iter().enumerate() {
            grid.entry(cell(*center)).or_default().push(i);
        }
        self.candidates.clear();
        for (slot, &index) in self.active.iter().enumerate() {
            if !keep() {
                return Err("Cancelled".into());
            }
            let t = &self.tracks[index];
            let last = t.samples.last().unwrap();
            let dt = (frame - last.frame) as f32;
            let mut predicted = last.bounds;
            if self.config.predict && t.samples.len() > 1 {
                let prior = &t.samples[t.samples.len() - 2];
                let a = last.bounds.center();
                let b = prior.bounds.center();
                let step = (last.frame - prior.frame) as f32;
                let dx = (a[0] - b[0]) * dt / step;
                let dy = (a[1] - b[1]) * dt / step;
                predicted.x0 += dx;
                predicted.x1 += dx;
                predicted.y0 += dy;
                predicted.y1 += dy;
            }
            let p = predicted.center();
            let (cx, cy) = cell(p);
            let radius = self.config.distance * dt;
            for x in cx.saturating_sub(1)..=cx.saturating_add(1) {
                for y in cy.saturating_sub(1)..=cy.saturating_add(1) {
                    if let Some(list) = grid.get(&(x, y)) {
                        for &j in list {
                            let r = regions[j];
                            let ratio = features[j].1 / area(last.bounds);
                            if !(0.25..=4.).contains(&ratio) {
                                continue;
                            }
                            let q = features[j].0;
                            let d = (q[0] - p[0]).hypot(q[1] - p[1]);
                            if d <= radius {
                                self.candidates.push((
                                    d / radius
                                        + 0.15 * (1. - iou(predicted, r))
                                        + 0.1 * ratio.ln().abs(),
                                    slot,
                                    j,
                                ));
                            }
                        }
                    }
                }
            }
        }
        let matches = associate(self.active.len(), regions.len(), &mut self.candidates, keep)?;
        let mut used_r = vec![false; regions.len()];
        for (slot, matched) in matches.into_iter().enumerate() {
            if let Some(j) = matched {
                let i = self.active[slot];
                used_r[j] = true;
                self.tracks[i].samples.push(Observation {
                    frame,
                    time,
                    bounds: regions[j],
                });
                self.count += 1;
            }
        }
        for (j, b) in regions.iter().enumerate() {
            if !used_r[j] {
                if self.tracks.len() == MAX_TRACKS {
                    return Err("Tracking exceeds 4096 lifetimes. Shorten the range or increase Minimum Region Area.".into());
                }
                let id = self.tracks.len() + 1;
                self.active.push(self.tracks.len());
                self.tracks.push(Track {
                    id,
                    samples: vec![Observation {
                        frame,
                        time,
                        bounds: *b,
                    }],
                });
                self.count += 1;
            }
        }
        if self.count > MAX_SAMPLES {
            return Err(
                "Tracking exceeds one million observations. Shorten the analysis range.".into(),
            );
        }
        Ok(())
    }
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }
    pub fn finish(self) -> Vec<Track> {
        self.tracks
            .into_iter()
            .filter(|t| t.samples.len() >= self.config.min_frames)
            .collect()
    }
}
#[derive(Clone, Debug)]
pub struct Range {
    pub first: i64,
    pub count: usize,
    pub frame_ticks: i32,
    pub scale: u32,
    pub end: f64,
}
impl Range {
    pub fn new(start: f64, end: f64, frame_ticks: i32, scale: u32) -> Result<Self, String> {
        if !start.is_finite()
            || !end.is_finite()
            || start < 0.
            || end <= start
            || frame_ticks <= 0
            || scale == 0
        {
            return Err("The selected layer/work area has no valid frame range".into());
        }
        let dt = f64::from(frame_ticks) / f64::from(scale);
        let start_f = start / dt - 1e-8;
        let end_f = end / dt - 1e-8;
        if !start_f.is_finite() || !end_f.is_finite() || end_f > f64::from(i32::MAX) {
            return Err("Frame clock is outside AE's supported range".into());
        }
        let first = start_f.ceil() as i64;
        let last = end_f.ceil() as i64;
        let count = usize::try_from(last - first).map_err(|_| "Invalid frame range")?;
        if count == 0 || count > MAX_FRAMES {
            return Err("Choose a range containing 1–30000 composition frames".into());
        }
        if (last - 1)
            .checked_mul(i64::from(frame_ticks))
            .ok_or("Frame clock overflow")?
            > i64::from(i32::MAX)
        {
            return Err("Frame clock is outside AE's supported range".into());
        }
        Ok(Self {
            first,
            count,
            frame_ticks,
            scale,
            end,
        })
    }
    pub fn stamp(&self, n: usize) -> (i64, i32, f64) {
        let f = self.first + n as i64;
        let tick = (f * i64::from(self.frame_ticks)) as i32;
        (f, tick, f64::from(tick) / f64::from(self.scale))
    }
    pub fn duration(&self) -> f64 {
        f64::from(self.frame_ticks) / f64::from(self.scale)
    }
}
pub fn export(
    tracks: Vec<Track>,
    range: &Range,
    s: &crate::core::Settings,
) -> Result<crate::coordinate_export::Export, String> {
    use crate::coordinate_export::{AnalysisRange, Export, Region, Sample};
    s.validate().map_err(|e| e.to_string())?;
    let mut regions = vec![];
    for t in tracks {
        let first = t.samples.first().ok_or("Empty track")?;
        let last = t.samples.last().unwrap();
        let mut samples = vec![];
        for (n, v) in t.samples.iter().enumerate() {
            if n != 0
                && n + 1 != t.samples.len()
                && (v.frame - first.frame) % s.export.bake_step as i64 != 0
            {
                continue;
            }
            let b = if s.export.source == 0 && s.stabilization.enabled {
                let boxes = t.samples[..=n]
                    .iter()
                    .rev()
                    .take(s.stabilization.frames + 1)
                    .map(|o| o.bounds)
                    .collect();
                crate::temporal::smooth(&[crate::temporal::Track { boxes }], &s.stabilization)[0]
            } else {
                v.bounds
            };
            let c = b.center();
            let raw = v.bounds.center();
            let velocity = n.checked_sub(1).and_then(|i| {
                let prior = &t.samples[i];
                let q = prior.bounds.center();
                let dt = v.time - prior.time;
                if !dt.is_finite() || dt <= 0. {
                    return None;
                }
                let vx = ((f64::from(raw[0]) - f64::from(q[0])) / dt) as f32;
                let vy = ((f64::from(raw[1]) - f64::from(q[1])) / dt) as f32;
                (vx.is_finite() && vy.is_finite()).then_some([vx, vy])
            });
            let width = b.x1 - b.x0;
            let height = b.y1 - b.y0;
            let speed = velocity.map(|v| v[0].hypot(v[1]));
            if ![v.time, v.frame as f64].iter().all(|n| n.is_finite())
                || ![b.x0, b.y0, c[0], c[1], width, height]
                    .iter()
                    .all(|n| n.is_finite())
                || [speed, velocity.map(|v| v[0]), velocity.map(|v| v[1])]
                    .iter()
                    .flatten()
                    .any(|n| !n.is_finite())
            {
                return Err("Tracked coordinates are outside the supported numeric range".into());
            }
            samples.push(Sample {
                time: v.time,
                comp_time: Some(v.time),
                frame: v.frame as f64,
                x: b.x0,
                y: b.y0,
                cx: c[0],
                cy: c[1],
                width,
                height,
                speed,
                vx: velocity.map(|v| v[0]),
                vy: velocity.map(|v| v[1]),
                text: String::new(),
            });
        }
        regions.push(Region {
            index: t.id,
            samples,
            in_time: Some(first.time),
            out_time: Some((last.time + range.duration()).min(range.end)),
        });
    }
    Ok(Export {
        analysis_range: Some(AnalysisRange {
            first_frame: range.first,
            frame_count: range.count,
            frame_duration: range.duration(),
            end_time: range.end,
            sample_step: s.export.bake_step,
        }),
        schema: 1,
        effect: "Nasaat GlitchTrace",
        version: env!("CARGO_PKG_VERSION"),
        coordinate_space: "layer pixels",
        time_space: "composition seconds (full-range bake)",
        velocity_units: "layer pixels per composition second",
        association: "deterministic velocity/area/overlap gated association with one-to-one conflict repair; per-analysis IDs",
        source: if s.export.source == 0 {
            "displayed"
        } else {
            "detected"
        },
        regions,
        comp_time_complete: true,
    })
}

#[cfg(test)]
mod assignment_tests {
    use super::associate;
    fn maximum(edges: &[(f32, usize, usize)], track: usize, used: u16) -> usize {
        if track == 3 {
            return 0;
        }
        let mut best = maximum(edges, track + 1, used);
        for &(_, t, r) in edges {
            if t == track && used & (1 << r) == 0 {
                best = best.max(1 + maximum(edges, track + 1, used | (1 << r)));
            }
        }
        best
    }
    #[test]
    fn every_small_candidate_graph_preserves_the_maximum_number_of_lifetimes() {
        for graph in 0..512 {
            let mut edges = vec![];
            for t in 0..3 {
                for r in 0..3 {
                    if graph & (1 << (t * 3 + r)) != 0 {
                        edges.push((((t + r * 2) % 3) as f32, t, r));
                    }
                }
            }
            let expected = maximum(&edges, 0, 0);
            let result = associate(3, 3, &mut edges, &mut || true).unwrap();
            assert_eq!(result.iter().flatten().count(), expected, "graph {graph}");
            let mut used = [false; 3];
            for (t, r) in result.iter().enumerate() {
                if let Some(r) = r {
                    assert!(!used[*r]);
                    used[*r] = true;
                    assert!(edges.iter().any(|&(_, i, j)| i == t && j == *r));
                }
            }
            assert_eq!(result, associate(3, 3, &mut edges, &mut || true).unwrap());
        }
    }
    #[test]
    fn ambiguity_repair_can_be_cancelled_before_any_samples_are_committed() {
        let mut calls = 0;
        let mut edges = vec![(0., 0, 0), (0.5, 1, 0), (0.8, 0, 1)];
        let result = associate(2, 2, &mut edges, &mut || {
            calls += 1;
            calls < 2
        });
        assert_eq!(result.unwrap_err(), "Cancelled");
    }
}
