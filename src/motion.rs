//! Portable motion appearance; off by default and independent of render order.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Motion {
    pub trails: bool,
    pub frames: usize,
    pub width: f32,
    pub opacity: f32,
    pub color: [f32; 4],
    pub fade: f32,
    pub style: usize,
    pub vectors: bool,
    pub vector_scale: f32,
    pub speed_units: usize,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            trails: false,
            frames: 4,
            width: 1.,
            opacity: 0.5,
            color: [1.; 4],
            fade: 1.5,
            style: 0,
            vectors: false,
            vector_scale: 0.25,
            speed_units: 0,
        }
    }
}
impl Motion {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn valid(&self) -> bool {
        matches!(self.frames, 1 | 2 | 4 | 8 | 16)
            && [self.width, self.opacity, self.fade, self.vector_scale]
                .iter()
                .all(|v| v.is_finite())
            && (0. ..=20.).contains(&self.width)
            && (0. ..=1.).contains(&self.opacity)
            && (0.25..=4.).contains(&self.fade)
            && (0.01..=2.).contains(&self.vector_scale)
            && self.style <= 2
            && self.speed_units <= 1
            && self
                .color
                .iter()
                .all(|v| v.is_finite() && (0. ..=1.).contains(v))
            && self.color[3] == 1.
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExportOptions {
    pub recent: bool,
    pub source: usize,
    pub bake_range: usize,
    pub bake_step: usize,
    pub max_gap: usize,
    pub min_frames: usize,
    pub distance: f32,
    pub predict: bool,
}
impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            recent: false,
            source: 0,
            bake_range: 0,
            bake_step: 1,
            max_gap: 0,
            min_frames: 1,
            distance: 80.,
            predict: true,
        }
    }
}
impl ExportOptions {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn valid(&self) -> bool {
        self.source <= 1
            && self.bake_range <= 1
            && matches!(self.bake_step, 1 | 2 | 3 | 5)
            && self.max_gap <= 3
            && (1..=120).contains(&self.min_frames)
            && self.distance.is_finite()
            && (1. ..=2000.).contains(&self.distance)
    }
}
