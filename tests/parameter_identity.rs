use glitchtrace::params::Params;
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
};
#[test]
fn reordered_controls_keep_all_57_issued_disk_ids() {
    let expected: BTreeMap<String, i32> =
        serde_json::from_str(include_str!("fixtures/parameter_ids_v3.json")).unwrap();
    let previous = [
        Params::KeyColor,
        Params::Threshold,
        Params::ShowMask,
        Params::Blur,
        Params::Alpha,
        Params::Quality,
        Params::BoxStart,
        Params::Boxes,
        Params::BorderColor,
        Params::BorderWidth,
        Params::FillColor,
        Params::FillOpacity,
        Params::BoxGaps,
        Params::BoxGapSize,
        Params::BoxEnd,
        Params::TextStart,
        Params::Text,
        Params::TextColor,
        Params::TextScale,
        Params::TextOffset,
        Params::TextEnd,
        Params::MarkerStart,
        Params::Markers,
        Params::MarkerType,
        Params::MarkerColor,
        Params::MarkerSize,
        Params::MarkerWidth,
        Params::MarkerEnd,
        Params::LineStart,
        Params::Lines,
        Params::LineColor,
        Params::LineOpacity,
        Params::LineWidth,
        Params::Curvature,
        Params::Dashed,
        Params::DashLength,
        Params::GapLength,
        Params::LineEnd,
        Params::ArrowStart,
        Params::Arrows,
        Params::ArrowSize,
        Params::ArrowAngle,
        Params::ArrowPosition,
        Params::ArrowFilled,
        Params::ArrowEnd,
        Params::Diagnostics,
        Params::LabelsStart,
        Params::LabelMode,
        Params::LabelValue,
        Params::EditLabel,
        Params::LabelBackground,
        Params::LabelBackgroundColor,
        Params::LabelBackgroundOpacity,
        Params::LabelPaddingX,
        Params::LabelPaddingY,
        Params::LabelRadius,
        Params::LabelsEnd,
    ];
    assert_eq!(previous.len(), expected.len());
    for param in previous {
        let name = format!("{param:?}");
        let mut hasher = hash32::Murmur3Hasher::default();
        name.hash(&mut hasher);
        assert_eq!(
            expected.get(&name),
            Some(&(hasher.finish() as i32)),
            "{name}"
        );
    }
}

#[test]
fn all_100_v4_2_names_hashes_and_enum_indices_remain_stable() {
    let expected: BTreeMap<String, i32> =
        serde_json::from_str(include_str!("fixtures/parameter_ids_v4_2.json")).unwrap();
    let previous = [
        Params::KeyColor,
        Params::Threshold,
        Params::ShowMask,
        Params::Blur,
        Params::Alpha,
        Params::Quality,
        Params::BoxStart,
        Params::Boxes,
        Params::BorderColor,
        Params::BorderWidth,
        Params::FillColor,
        Params::FillOpacity,
        Params::BoxGaps,
        Params::BoxGapSize,
        Params::BoxEnd,
        Params::TextStart,
        Params::Text,
        Params::TextColor,
        Params::TextScale,
        Params::TextOffset,
        Params::TextEnd,
        Params::MarkerStart,
        Params::Markers,
        Params::MarkerType,
        Params::MarkerColor,
        Params::MarkerSize,
        Params::MarkerWidth,
        Params::MarkerEnd,
        Params::LineStart,
        Params::Lines,
        Params::LineColor,
        Params::LineOpacity,
        Params::LineWidth,
        Params::Curvature,
        Params::Dashed,
        Params::DashLength,
        Params::GapLength,
        Params::LineEnd,
        Params::ArrowStart,
        Params::Arrows,
        Params::ArrowSize,
        Params::ArrowAngle,
        Params::ArrowPosition,
        Params::ArrowFilled,
        Params::ArrowEnd,
        Params::Diagnostics,
        Params::LabelsStart,
        Params::LabelMode,
        Params::LabelValue,
        Params::EditLabel,
        Params::LabelBackground,
        Params::LabelBackgroundColor,
        Params::LabelBackgroundOpacity,
        Params::LabelPaddingX,
        Params::LabelPaddingY,
        Params::LabelRadius,
        Params::LabelsEnd,
        Params::DetectionStart,
        Params::DetectionEnd,
        Params::OutputStart,
        Params::OutputEnd,
        Params::PresetsStart,
        Params::PresetsEnd,
        Params::CopySettings,
        Params::SaveDefault,
        Params::ApplyDefault,
        Params::ClearDefault,
        Params::ManagePresets,
        Params::RestoreDefault,
        Params::PasteSettings,
        Params::LabelPosition,
        Params::LabelAlign,
        Params::LabelOffsetX,
        Params::LabelKeepInFrame,
        Params::LabelAvoidOverlap,
        Params::LabelReadout,
        Params::LabelDecimals,
        Params::LabelCoordinateStep,
        Params::LabelStyle,
        Params::LabelDecoration,
        Params::LabelOpacity,
        Params::LabelStyleWidth,
        Params::LabelTracking,
        Params::LabelFont,
        Params::LabelBold,
        Params::LabelMaxCount,
        Params::StabilizeEnabled,
        Params::StabilizeStrength,
        Params::StabilizeFrames,
        Params::StabilizeDistance,
        Params::StabilizeScope,
        Params::MinRegionArea,
        Params::PlacementStart,
        Params::PlacementEnd,
        Params::DesignStart,
        Params::DesignEnd,
        Params::ReadoutStart,
        Params::ReadoutEnd,
        Params::StabilityStart,
        Params::StabilityEnd,
    ];
    assert_eq!(previous.len(), expected.len());
    for (index, param) in previous.into_iter().enumerate() {
        assert_eq!(param as usize, index, "released enum order changed");
        let name = format!("{param:?}");
        let mut hasher = hash32::Murmur3Hasher::default();
        name.hash(&mut hasher);
        assert_eq!(
            expected.get(&name),
            Some(&(hasher.finish() as i32)),
            "{name}"
        );
    }
}

#[test]
fn the_two_arbitrary_stream_callbacks_have_distinct_16_bit_dispatch_ids() {
    let id = |name: &str| {
        let mut h = hash32::Murmur3Hasher::default();
        name.hash(&mut h);
        h.finish() as i16
    };
    assert_ne!(id("LabelValue"), id("TemplateValue"));
}
