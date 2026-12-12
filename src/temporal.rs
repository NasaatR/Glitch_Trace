//! Stateless bounded temporal association shared by smoothing, trails and export.
use crate::core::{Box2, RenderError};
use serde::{Deserialize, Serialize};
pub const MAX_HISTORY: usize = 16;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stabilization {
    pub enabled: bool,
    pub strength: f32,
    pub frames: usize,
    pub distance: f32,
    pub scope: usize,
}
impl Default for Stabilization {
    fn default() -> Self {
        Self {
            enabled: false,
            strength: 0.7,
            frames: 2,
            distance: 80.,
            scope: 0,
        }
    }
}
impl Stabilization {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn valid(&self) -> bool {
        self.strength.is_finite()
            && (0. ..=1.).contains(&self.strength)
            && (1..=4).contains(&self.frames)
            && self.distance.is_finite()
            && (1. ..=2000.).contains(&self.distance)
            && self.scope <= 2
    }
}
pub fn sample_times(current: i32, step: i32, frames: usize) -> Vec<i32> {
    if step == 0 {
        return Vec::new();
    }
    (1..=frames.min(MAX_HISTORY))
        .map_while(|n| i32::try_from(i64::from(current) - i64::from(step) * n as i64).ok())
        .collect()
}
#[derive(Clone, Debug)]
pub struct Track {
    pub boxes: Vec<Box2>,
}
impl Track {
    /// Layer pixels per sampled source second, or None without a measured interval.
    pub fn velocity(&self, scale: [f32; 2], interval: f64, frames: usize) -> Option<[f32; 2]> {
        if !interval.is_finite()
            || interval <= 0.
            || scale.iter().any(|v| !v.is_finite() || *v <= 0.)
        {
            return None;
        }
        let end = frames.min(self.boxes.len().checked_sub(1)?);
        if end == 0 {
            return None;
        }
        let current = self.boxes[0].center();
        let previous = self.boxes[end].center();
        let elapsed = interval * end as f64;
        let v = [
            ((f64::from(current[0]) - f64::from(previous[0])) / f64::from(scale[0]) / elapsed)
                as f32,
            ((f64::from(current[1]) - f64::from(previous[1])) / f64::from(scale[1]) / elapsed)
                as f32,
        ];
        v.iter().all(|v| v.is_finite()).then_some(v)
    }
}
fn valid(current: &[Box2], history: &[Vec<Box2>], distance: f32, scale: [f32; 2]) -> bool {
    current.len() <= 512
        && history.len() <= MAX_HISTORY
        && distance.is_finite()
        && (1. ..=2000.).contains(&distance)
        && scale.iter().all(|v| v.is_finite() && *v > 0.)
        && history.iter().all(|b| b.len() <= 512)
        && current.iter().chain(history.iter().flatten()).all(|b| {
            [b.x0, b.y0, b.x1, b.y1].iter().all(|v| v.is_finite()) && b.x1 > b.x0 && b.y1 > b.y0
        })
}
fn area(b: Box2) -> f32 {
    (b.x1 - b.x0) * (b.y1 - b.y0)
}
pub fn trace(
    current: &[Box2],
    history: &[Vec<Box2>],
    distance: f32,
    scale: [f32; 2],
    cb: &mut impl FnMut() -> bool,
) -> Result<Vec<Track>, RenderError> {
    if !valid(current, history, distance, scale) {
        return Err(RenderError::InvalidSettings);
    }
    let mut tracks = current
        .iter()
        .map(|b| {
            let mut boxes = Vec::with_capacity(history.len() + 1);
            boxes.push(*b);
            Track { boxes }
        })
        .collect::<Vec<_>>();
    let mut active = vec![true; current.len()];
    let limit = distance * distance;
    let mut candidates = Vec::new();
    let mut proposed = vec![None; current.len()];
    let mut owners = Vec::new();
    for previous in history {
        if !cb() {
            return Err(RenderError::Cancelled);
        }
        proposed.fill(None);
        owners.clear();
        owners.resize(previous.len(), None::<(usize, f32)>);
        candidates.clear();
        candidates.extend(
            previous
                .iter()
                .enumerate()
                .map(|(j, &p)| (p.center(), area(p), j)),
        );
        // Partition on the exact rounded x contribution. Sorting by x alone
        // must never change the original source-index tie rule.
        let indexed = current.len() >= 32 && previous.len() >= 32;
        if indexed {
            candidates.sort_unstable_by(|a, b| a.0[0].total_cmp(&b.0[0]));
        }
        for (i, t) in tracks.iter().enumerate() {
            if i % 32 == 0 && !cb() {
                return Err(RenderError::Cancelled);
            }
            if !active[i] {
                continue;
            }
            let b = *t
                .boxes
                .last()
                .expect("a track starts at the current region");
            let c = b.center();
            let mut best = None;
            let extent = area(b);
            let x2 = |x: f32| ((c[0] - x) / scale[0]).powi(2);
            let start = if indexed {
                candidates.partition_point(|(pc, _, _)| pc[0] < c[0] && x2(pc[0]) > limit)
            } else {
                0
            };
            for &(pc, size, j) in &candidates[start..] {
                let dx = x2(pc[0]);
                if indexed && pc[0] > c[0] && dx > limit {
                    break;
                }
                if !(0.25..=4.).contains(&(size / extent)) {
                    continue;
                }
                let d = dx + ((c[1] - pc[1]) / scale[1]).powi(2);
                if d <= limit && best.is_none_or(|(old, cost)| d < cost || (d == cost && j < old)) {
                    best = Some((j, d));
                }
            }
            if let Some((j, cost)) = best {
                proposed[i] = Some(j);
                if owners[j].is_none_or(|(_, old)| cost < old) {
                    owners[j] = Some((i, cost));
                }
            }
        }
        for (i, next) in proposed.iter().copied().enumerate() {
            match next.filter(|j| owners[*j].is_some_and(|(owner, _)| owner == i)) {
                Some(j) => tracks[i].boxes.push(previous[j]),
                None => active[i] = false,
            }
        }
        if active.iter().all(|a| !*a) {
            break;
        }
    }
    Ok(tracks)
}
pub fn smooth(tracks: &[Track], s: &Stabilization) -> Vec<Box2> {
    tracks
        .iter()
        .filter_map(|t| {
            let b = *t.boxes.first()?;
            if !s.enabled || s.strength == 0. {
                return Some(b);
            }
            let mut sum = [b.x0, b.y0, b.x1, b.y1];
            let mut weight = 1.;
            for (age, past) in t.boxes.iter().skip(1).take(s.frames).enumerate() {
                let a = 1. / (age + 1) as f32;
                for (v, b) in sum.iter_mut().zip([past.x0, past.y0, past.x1, past.y1]) {
                    *v += b * a;
                }
                weight += a;
            }
            let blend = |k, v| v + (sum[k] / weight - v) * s.strength;
            Some(Box2 {
                x0: blend(0, b.x0),
                y0: blend(1, b.y0),
                x1: blend(2, b.x1),
                y1: blend(3, b.y1),
            })
        })
        .collect()
}
pub fn stabilize(
    current: &[Box2],
    history: &[Vec<Box2>],
    s: &Stabilization,
    scale: [f32; 2],
    cb: &mut impl FnMut() -> bool,
) -> Result<Vec<Box2>, RenderError> {
    if !s.valid() || !valid(current, history, s.distance, scale) {
        return Err(RenderError::InvalidSettings);
    }
    if !s.enabled || s.strength == 0. || history.is_empty() {
        return Ok(current.to_vec());
    }
    Ok(smooth(
        &trace(
            current,
            &history[..history.len().min(s.frames)],
            s.distance,
            scale,
            cb,
        )?,
        s,
    ))
}
