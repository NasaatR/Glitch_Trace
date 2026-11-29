//! Portable label layout/style controls. Neutral values preserve the issued look.
use crate::core::Box2;
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Typography {
    pub position: usize,
    pub align: usize,
    pub offset_x: f32,
    pub keep_in_frame: bool,
    pub avoid_overlap: bool,
    pub readout: usize,
    pub decimals: usize,
    pub coordinate_step: f32,
    pub style: usize,
    pub decoration: usize,
    pub opacity: f32,
    pub style_width: f32,
    pub tracking: f32,
    pub font: usize,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub font_family: String,
    #[serde(skip_serializing_if = "is_false")]
    pub system_font: bool,
    pub bold: bool,
    pub max_labels: usize,
}
impl Default for Typography {
    fn default() -> Self {
        Self {
            position: 0,
            align: 0,
            offset_x: 0.,
            keep_in_frame: false,
            avoid_overlap: false,
            readout: 0,
            decimals: 0,
            coordinate_step: 0.,
            style: 0,
            decoration: 0,
            opacity: 1.,
            style_width: 1.,
            tracking: 0.,
            font: 0,
            font_family: String::new(),
            system_font: false,
            bold: false,
            max_labels: 512,
        }
    }
}
impl Typography {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
    pub fn valid(&self) -> bool {
        self.position <= 6
            && self.align <= 2
            && self.readout <= 6
            && self.decimals <= 2
            && self.style <= 3
            && self.decoration <= 4
            && self.font <= 3
            && valid_family(&self.font_family)
            && (1..=512).contains(&self.max_labels)
            && self.offset_x.is_finite()
            && (-2000. ..=2000.).contains(&self.offset_x)
            && self.coordinate_step.is_finite()
            && (0. ..=1000.).contains(&self.coordinate_step)
            && self.opacity.is_finite()
            && (0. ..=1.).contains(&self.opacity)
            && self.style_width.is_finite()
            && (0.25..=4.).contains(&self.style_width)
            && self.tracking.is_finite()
            && (0. ..=20.).contains(&self.tracking)
    }
}
pub fn readout(
    b: Box2,
    index: usize,
    scale: [f32; 2],
    origin: [f32; 2],
    canvas: [usize; 2],
    t: &Typography,
) -> String {
    let number = |v: f32| {
        let v = if t.coordinate_step > 0. {
            (v / t.coordinate_step).round() * t.coordinate_step
        } else {
            v
        };
        if t.decimals == 0 {
            format!("{}", v.round() as i32)
        } else {
            let text = format!("{:.*}", t.decimals, v);
            if text.starts_with('-') && text[1..].chars().all(|c| c == '0' || c == '.') {
                text[1..].into()
            } else {
                text
            }
        }
    };
    let (x, y) = ((b.x0 + origin[0]) / scale[0], (b.y0 + origin[1]) / scale[1]);
    let (w, h) = ((b.x1 - b.x0) / scale[0], (b.y1 - b.y0) / scale[1]);
    match t.readout {
        1 => format!("x:{} y:{}", number(x + w * 0.5), number(y + h * 0.5)),
        2 => format!("w:{} h:{}", number(w), number(h)),
        3 => format!("#{:03}", index + 1),
        4 => format!(
            "a:{:.1}%",
            100. * (b.x1 - b.x0) * (b.y1 - b.y0)
                / (canvas[0].max(1) as f32 * canvas[1].max(1) as f32)
        ),
        5 => format!("#{:03} {}x{}", index + 1, number(w), number(h)),
        6 => format!(
            "x:{:.2} y:{:.2}",
            (b.x0 + b.x1) * 0.5 / canvas[0].max(1) as f32,
            (b.y0 + b.y1) * 0.5 / canvas[1].max(1) as f32
        ),
        _ => format!("x:{} y:{}", number(x), number(y)),
    }
}
pub fn place(b: Box2, size: [f32; 2], scale: [f32; 2], offset_y: f32, t: &Typography) -> Box2 {
    let [w, h] = size;
    let mut x = match t.align {
        1 => (b.x0 + b.x1 - w) * 0.5,
        2 => b.x1 - w,
        _ => b.x0,
    };
    let y = match t.position {
        1 => b.y0,
        2 => (b.y0 + b.y1 - h) * 0.5,
        3 => b.y1 - h,
        4 => b.y1,
        5 | 6 => (b.y0 + b.y1 - h) * 0.5,
        _ => b.y0 - h,
    };
    if t.position == 5 {
        x = b.x0 - w;
    } else if t.position == 6 {
        x = b.x1;
    }
    let x = x + t.offset_x * scale[0];
    let y = if t.position == 0 {
        b.y0 - offset_y * scale[1] - h
    } else {
        y - offset_y * scale[1]
    };
    Box2 {
        x0: x,
        y0: y,
        x1: x + w,
        y1: y + h,
    }
}
pub fn inset_frame(mut b: Box2, canvas: [usize; 2], padding: [f32; 2]) -> Box2 {
    let w = b.x1 - b.x0;
    let h = b.y1 - b.y0;
    let x = b.x0.clamp(
        padding[0],
        (canvas[0] as f32 - w - padding[0]).max(padding[0]),
    );
    let y = b.y0.clamp(
        padding[1],
        (canvas[1] as f32 - h - padding[1]).max(padding[1]),
    );
    b.x0 = x;
    b.x1 = x + w;
    b.y0 = y;
    b.y1 = y + h;
    b
}

pub fn valid_family(s: &str) -> bool {
    s.encode_utf16().count() <= 31 && !s.chars().any(char::is_control)
}
fn is_false(v: &bool) -> bool {
    !*v
}
pub fn system_labels(t: &Typography, mode: usize) -> bool {
    t.system_font || matches!(mode, 1 | 10)
}
