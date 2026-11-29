//! One-click typography recipes. Preserve detection, boxes, markers and connections.
use crate::{presets::Preset, typography::Typography};
pub const NAMES: [&str; 4] = [
    "Text Look: Minimal HUD",
    "Text Look: Dot Data",
    "Text Look: Outline Callout",
    "Text Look: Terminal",
];
pub fn apply(current: &Preset, index: usize) -> Option<Preset> {
    let mut p = current.clone();
    if p.label_content == crate::presets::LabelContent::Coordinates {
        p.label_content = match index {
            0 => crate::presets::LabelContent::IndexSize,
            1 => crate::presets::LabelContent::RegionIndex,
            2 => crate::presets::LabelContent::Dimensions,
            _ => crate::presets::LabelContent::Coordinates,
        };
    }
    let s = &mut p.settings;
    let t = Typography {
        keep_in_frame: true,
        ..Typography::default()
    };
    s.typography = match index {
        0 => Typography {
            decoration: 1,
            tracking: 1.,
            readout: 5,
            ..t
        },
        1 => Typography {
            style: 2,
            decoration: 4,
            readout: 3,
            ..t
        },
        2 => Typography {
            style: 1,
            decoration: 3,
            position: 6,
            offset_x: 24.,
            readout: 2,
            ..t
        },
        3 => Typography {
            decoration: 2,
            font: 1,
            bold: true,
            tracking: 0.5,
            ..t
        },
        _ => return None,
    };
    s.text = true;
    s.text_scale = if index == 1 { 3. } else { 2. };
    s.text_offset = if index == 2 { 0. } else { 4. };
    s.text_background = index >= 2;
    s.text_background_opacity = if index == 2 { 0.6 } else { 0.85 };
    Some(p)
}
