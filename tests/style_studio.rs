use glitchtrace::{
    controls::{self, Value},
    params::Params,
    presets::{LabelContent, Preset},
    style_editor, typography,
};
#[test]
fn fonts_are_available_for_every_content_mode_and_copy_roundtrip_retains_family() {
    let mut p = Preset::default();
    for content in LabelContent::ALL {
        p.label_content = content;
        for id in [Params::LabelFont, Params::LabelBold, Params::ChooseFont] {
            assert!(controls::enabled(&p, id));
        }
    }
    p.settings.typography.font_family = "PT Sans Narrow".into();
    p.settings.typography.system_font = true;
    p.settings.typography.bold = true;
    let q = Preset::from_json(p.to_json().unwrap().as_bytes()).unwrap();
    assert_eq!(q.settings.typography, p.settings.typography);
    assert!(typography::system_labels(&q.settings.typography, 0));
    assert!(!typography::system_labels(
        &Preset::default().settings.typography,
        0
    ));
    for name in ["Bad\nFont", &"Ж".repeat(32), "Bad\0Font"] {
        p.settings.typography.font_family = name.into();
        assert!(p.validate().is_err());
    }
}
#[test]
fn appearance_edit_is_transactional_and_preserves_detection_and_raw_text() {
    let mut p = Preset::default();
    p.settings.threshold = 23.;
    p.custom_text = "My label".into();
    p.text_template = "{index}".into();
    let original = p.clone();
    style_editor::set(&mut p, Params::TextScale, Value::Number(3.5)).unwrap();
    style_editor::set(&mut p, Params::LabelBold, Value::Toggle(true)).unwrap();
    assert_eq!(p.settings.threshold, 23.);
    assert_eq!(p.custom_text, original.custom_text);
    assert_eq!(p.text_template, original.text_template);
    assert_eq!(original.settings.text_scale, 2.);
    let before = p.to_json().unwrap();
    assert!(style_editor::set(&mut p, Params::TextScale, Value::Number(f64::NAN)).is_err());
    assert_eq!(before, p.to_json().unwrap());
    assert!(style_editor::set(&mut p, Params::TextScale, Value::Number(25.)).is_err());
    assert_eq!(before, p.to_json().unwrap());
    style_editor::reset_look(&mut p).unwrap();
    assert_eq!(p.settings.threshold, 23.);
    assert_eq!(p.custom_text, "My label");
    assert!(!p.settings.typography.system_font);
    assert_eq!(p.settings.text_scale, 2.);
}
#[test]
fn all_editor_controls_accept_their_current_values_and_retained_zero_values() {
    let mut p = Preset::default();
    for page in 0..6 {
        let fields = style_editor::fields(page);
        assert!(fields.len() <= 12);
        for field in fields {
            let value = style_editor::get(&p, field.id);
            style_editor::set(&mut p, field.id, value).unwrap();
        }
    }
    for id in [
        Params::LabelOpacity,
        Params::FillOpacity,
        Params::LineWidth,
        Params::TrailOpacity,
        Params::LabelOffsetX,
    ] {
        style_editor::set(&mut p, id, Value::Number(0.)).unwrap();
        assert_eq!(style_editor::get(&p, id), Value::Number(0.));
    }
}
#[test]
fn new_actions_append_after_all_119_issued_parameter_ordinals() {
    let old: Vec<String> =
        serde_json::from_str(include_str!("fixtures/parameter_ids_v4_3.json")).unwrap();
    assert_eq!(old.len(), 119);
    assert_eq!(Params::FontValue as usize, old.len());
    use std::hash::{Hash, Hasher};
    let mut ids = std::collections::HashSet::new();
    for name in ["LabelValue", "TemplateValue", "FontValue"] {
        let mut h = hash32::Murmur3Hasher::default();
        name.hash(&mut h);
        assert!(ids.insert(h.finish() as i16));
    }
}
#[test]
fn glyph_cache_separates_font_names_without_hash_aliases() {
    use glitchtrace::{core::LabelRaster, label_cache::LabelCache};
    use std::sync::Arc;
    let mut cache = LabelCache::default();
    let make = || {
        Ok::<_, ()>(LabelRaster {
            width: 1,
            height: 1,
            alpha: vec![255],
        })
    };
    let a = cache
        .get_or_try_insert_face("42", 1., 0, "Arial", make)
        .unwrap();
    let b = cache
        .get_or_try_insert_face("42", 1., 0, "Consolas", make)
        .unwrap();
    let c = cache
        .get_or_try_insert_face("42", 1., 0, "Arial", make)
        .unwrap();
    assert!(!Arc::ptr_eq(&a, &b));
    assert!(Arc::ptr_eq(&a, &c));
}

#[test]
fn native_studio_template_is_aligned_complete_and_has_a_system_font() {
    let t = style_editor::dialog_template();
    let bytes: Vec<_> = t.iter().flat_map(|w| w.to_le_bytes()).collect();
    let word = |at| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
    let dword = |at| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!(word(8), 0);
    assert_eq!([word(10), word(12), word(14), word(16)], [0, 0, 700, 375]);
    assert!(dword(0) & 0x40 != 0);
    assert_eq!(word(18), 0);
    assert_eq!(word(20), 0);
    let words: Vec<_> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .collect();
    let title_end = words[11..].iter().position(|w| *w == 0).unwrap() + 11;
    assert_eq!(words[title_end + 1], 9);
    assert_eq!(
        String::from_utf16(
            &words[title_end + 2..]
                .iter()
                .copied()
                .take_while(|w| *w != 0)
                .collect::<Vec<_>>()
        )
        .unwrap(),
        "Segoe UI"
    );
}

#[test]
fn segmented_vs_dropdown_semantics_resets_history_and_arrow_controls_work() {
    use glitchtrace::style_editor::{ChoiceStyle, HistoryStack, Kind};

    let line_fields = style_editor::fields(4);
    assert!(line_fields.iter().any(|f| f.id == Params::ArrowAngle));
    assert!(line_fields.iter().any(|f| f.id == Params::ArrowFilled));

    let text_fields = style_editor::fields(0);
    let label_mode = text_fields
        .iter()
        .find(|f| f.id == Params::LabelMode)
        .unwrap();
    assert_eq!(label_mode.choice_style(), Some(ChoiceStyle::Dropdown));
    let label_align = text_fields
        .iter()
        .find(|f| f.id == Params::LabelAlign)
        .unwrap();
    assert_eq!(label_align.choice_style(), Some(ChoiceStyle::Segmented));

    let mut p = Preset::default();
    let prev = p.clone();
    style_editor::set(&mut p, Params::ArrowAngle, Value::Number(45.)).unwrap();
    style_editor::set(&mut p, Params::ArrowFilled, Value::Toggle(false)).unwrap();
    assert_eq!(
        style_editor::get(&p, Params::ArrowAngle),
        Value::Number(45.)
    );
    assert_eq!(
        style_editor::get(&p, Params::ArrowFilled),
        Value::Toggle(false)
    );
    let mut history = HistoryStack::new(16);
    history.record(prev.clone(), &p);
    let undone = history.undo(&p).unwrap();
    assert_eq!(
        style_editor::get(&undone, Params::ArrowAngle),
        style_editor::get(&prev, Params::ArrowAngle)
    );
    let redone = history.redo(&undone).unwrap();
    assert_eq!(
        style_editor::get(&redone, Params::ArrowAngle),
        Value::Number(45.)
    );

    style_editor::reset_field(&mut p, Params::ArrowAngle).unwrap();
    assert_eq!(
        style_editor::get(&p, Params::ArrowAngle),
        style_editor::get(&prev, Params::ArrowAngle)
    );
    assert_eq!(
        style_editor::get(&p, Params::ArrowFilled),
        Value::Toggle(false)
    );
    style_editor::reset_page(&mut p, 4).unwrap();
    assert_eq!(
        style_editor::get(&p, Params::ArrowFilled),
        style_editor::get(&prev, Params::ArrowFilled)
    );

    for page in 0..style_editor::PAGES.len() {
        for f in style_editor::fields(page) {
            if let Kind::Choice(opts) = f.kind {
                assert!(!opts.is_empty());
            }
        }
    }
}

#[test]
fn extreme_bounds_all_zeros_and_sub_hundredth_precision_roundtrip_safely() {
    use glitchtrace::{controls::Value, presets::Preset, style_editor};

    let mut min_preset = Preset::default();
    let mut max_preset = Preset::default();
    let mut zero_preset = Preset::default();

    for page in 0..style_editor::PAGES.len() {
        for field in style_editor::fields(page) {
            match field.kind {
                style_editor::Kind::Toggle => {
                    style_editor::set(&mut min_preset, field.id, Value::Toggle(false)).unwrap();
                    style_editor::set(&mut max_preset, field.id, Value::Toggle(true)).unwrap();
                    style_editor::set(&mut zero_preset, field.id, Value::Toggle(false)).unwrap();
                }
                style_editor::Kind::Number(_, _, _) => {
                    let (min, max) = style_editor::field_bounds(field.id).unwrap();
                    style_editor::set(&mut min_preset, field.id, Value::Number(min)).unwrap();
                    style_editor::set(&mut max_preset, field.id, Value::Number(max)).unwrap();
                    if min <= 0.0 && 0.0 <= max {
                        style_editor::set(&mut zero_preset, field.id, Value::Number(0.0)).unwrap();
                    }
                }
                style_editor::Kind::Choice(opts) => {
                    style_editor::set(&mut max_preset, field.id, Value::Popup(opts.len() as i32))
                        .unwrap();
                }
                style_editor::Kind::Color => {
                    style_editor::set(&mut min_preset, field.id, Value::Color([0, 0, 0])).unwrap();
                    style_editor::set(&mut max_preset, field.id, Value::Color([255, 255, 255]))
                        .unwrap();
                }
            }
        }
    }

    for candidate in [&min_preset, &max_preset, &zero_preset] {
        candidate.validate().unwrap();
        let json = candidate.to_json().unwrap();
        let back = Preset::from_json(json.as_bytes()).unwrap();
        assert!(glitchtrace::controls::same_values(candidate, &back));
    }

    // Sub-0.01 precision values remain exact across preset roundtrip.
    let mut fine = Preset::default();
    style_editor::set(
        &mut fine,
        glitchtrace::params::Params::TextScale,
        Value::Number(0.125),
    )
    .unwrap();
    style_editor::set(
        &mut fine,
        glitchtrace::params::Params::VelocityScale,
        Value::Number(0.015),
    )
    .unwrap();
    let fine_json = fine.to_json().unwrap();
    let fine_back = Preset::from_json(fine_json.as_bytes()).unwrap();
    assert_eq!(
        style_editor::get(&fine_back, glitchtrace::params::Params::TextScale),
        Value::Number(0.125)
    );
    match style_editor::get(&fine_back, glitchtrace::params::Params::VelocityScale) {
        Value::Number(v) => {
            assert!((v - 0.015).abs() < 1e-6);
            assert_eq!(style_editor::format_number(v), "0.015");
        }
        other => panic!("Unexpected VelocityScale value: {other:?}"),
    }
}
