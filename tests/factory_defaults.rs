use glitchtrace::{
    controls::{self, Value},
    core::Settings,
    params::Params,
    presets::{self, LabelContent, Preset},
};
use std::collections::HashSet;
#[test]
fn common_default_is_exactly_the_user_snapshot_and_core_uses_it() {
    let requested: serde_json::Value =
        serde_json::from_slice(include_bytes!("../assets/factory-default.json")).unwrap();
    let live: serde_json::Value =
        serde_json::from_str(&Preset::default().to_json().unwrap()).unwrap();
    assert_eq!(live["settings"], requested["settings"]);
    assert_eq!(live["label_content"], requested["label_content"]);
    assert_eq!(live["custom_text"], requested["custom_text"]);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(
            &serde_json::to_string(&Settings::default()).unwrap()
        )
        .unwrap(),
        requested["settings"]
    );
    let p = presets::factory();
    assert_eq!(p.settings.key, [1.; 4]);
    assert_eq!(p.settings.threshold, 40.);
    assert_eq!(p.settings.quality, 0);
    assert_eq!(p.settings.border_width, 4.);
    assert!(p.settings.gaps);
    assert_eq!(p.settings.text_scale, 2.);
    assert_eq!(p.settings.marker_type, 2);
    assert_eq!(p.settings.marker_size, 15.);
    assert!(p.settings.dashed && p.settings.text_background);
    assert_eq!(p.label_content, LabelContent::Coordinates);
}
#[test]
fn native_defaults_and_apply_share_all_83_controls_with_correct_ui_units() {
    let p = Preset::default();
    let controls = controls::values(&p);
    assert_eq!(
        controls
            .iter()
            .map(|(id, _)| *id)
            .collect::<HashSet<_>>()
            .len(),
        83
    );
    for (id, value) in controls {
        assert_eq!(controls::factory_value(id), Some(value));
    }
    for (id, value) in [
        (Params::KeyColor, Value::Color([255; 3])),
        (Params::Threshold, Value::Number(40.)),
        (Params::Quality, Value::Popup(1)),
        (Params::BorderWidth, Value::Number(4.)),
        (Params::BoxGaps, Value::Toggle(true)),
        (Params::BoxGapSize, Value::Number(20.)),
        (Params::TextScale, Value::Number(2.)),
        (Params::MarkerType, Value::Popup(3)),
        (Params::MarkerSize, Value::Number(15.)),
        (Params::Dashed, Value::Toggle(true)),
        (Params::LabelBackground, Value::Toggle(true)),
        (Params::LabelBackgroundOpacity, Value::Number(80.)),
        (Params::LabelMode, Value::Popup(1)),
    ] {
        assert_eq!(controls::factory_value(id), Some(value), "{id:?}");
    }
    let legacy = Preset {
        settings: Settings::legacy_v4(),
        ..Preset::default()
    };
    let changed: HashSet<_> = controls::values(&legacy)
        .into_iter()
        .zip(controls::values(&p))
        .filter_map(|((id, old), (_, new))| (old != new).then_some(id))
        .collect();
    assert_eq!(
        changed,
        HashSet::from([
            Params::KeyColor,
            Params::Threshold,
            Params::Quality,
            Params::BorderWidth,
            Params::BoxGaps,
            Params::TextScale,
            Params::MarkerType,
            Params::MarkerSize,
            Params::Dashed,
            Params::LabelBackground
        ])
    );
}
#[test]
fn current_preset_matching_ignores_release_and_render_context_but_keeps_text() {
    let a = Preset::default();
    let mut b = a.clone();
    b.version = "4.0.0".into();
    b.settings.scale = [0.5, 0.5];
    b.settings.origin = [100., 200.];
    assert!(controls::same_values(&a, &b));
    b.custom_text = "Another label".into();
    assert!(!controls::same_values(&a, &b));
}
