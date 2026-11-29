use glitchtrace::{
    core::{LabelRaster, Settings},
    presets::{self, LabelContent, Preset},
};
use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
fn temp() -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    for _ in 0..64 {
        let p = std::env::temp_dir().join(format!(
            "GlitchTrace-preset-{}-{stamp}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&p) {
            Ok(()) => return p,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("create temp dir {}: {e}", p.display()),
        }
    }
    panic!("exhausted unique temp directory attempts");
}
#[test]
fn snapshot_roundtrip_preserves_controls_zeroes_and_unicode_but_excludes_render_context() {
    let preset = Preset {
        label_content: LabelContent::CustomText,
        custom_text: "Привет & hello\r\n\"quoted\" 🧩".into(),
        settings: Settings {
            fill_opacity: 0.,
            gap_size: 0.,
            text_offset: 0.,
            marker_size: 0.,
            line_opacity: 0.,
            arrow_position: 0.,
            text_background_opacity: 0.,
            text_padding: [0., 0.],
            text_radius: 0.,
            scale: [0.5, 0.25],
            origin: [-42., 17.],
            custom_label: Some(Arc::new(LabelRaster {
                width: 2,
                height: 2,
                alpha: vec![255; 4],
            })),
            ..Settings::default()
        },
        ..Preset::default()
    };
    let json = preset.to_json().unwrap();
    for key in ["\"scale\"", "\"origin\"", "\"custom_label\"", "\"alpha\""] {
        assert!(!json.contains(key), "{key}");
    }
    let restored = Preset::from_json(json.as_bytes()).unwrap();
    assert_eq!(restored.custom_text, preset.custom_text);
    assert_eq!(restored.label_content, LabelContent::CustomText);
    assert_eq!(restored.settings.scale, [1.; 2]);
    assert_eq!(restored.settings.origin, [0.; 2]);
    assert!(restored.settings.custom_label.is_none());
    assert_eq!(restored.to_json().unwrap(), json);
    assert_eq!(restored.settings.text_offset, 0.);
    assert_eq!(restored.settings.marker_size, 0.);
    assert_eq!(restored.settings.arrow_position, 0.);
    assert_eq!(restored.settings.text_background_opacity, 0.);
}
#[test]
fn invalid_unknown_truncated_oversized_and_nonfinite_snapshots_are_rejected() {
    let valid = Preset::default().to_json().unwrap();
    for (key, value) in [
        ("schema", serde_json::json!(2)),
        ("effect", serde_json::json!("Other plugin")),
        ("unknown", serde_json::json!(true)),
        ("label_content", serde_json::json!("unsupported")),
    ] {
        let mut object: serde_json::Value = serde_json::from_str(&valid).unwrap();
        object[key] = value;
        assert!(Preset::from_json(object.to_string().as_bytes()).is_err());
    }
    let mut object: serde_json::Value = serde_json::from_str(&valid).unwrap();
    object["settings"]
        .as_object_mut()
        .unwrap()
        .remove("threshold");
    assert!(Preset::from_json(object.to_string().as_bytes()).is_err());
    for n in [0, 1, valid.len() / 2, valid.len() - 1] {
        assert!(Preset::from_json(&valid.as_bytes()[..n]).is_err());
    }
    assert!(Preset::from_json(&vec![b' '; 128 * 1024 + 1]).is_err());
    for preset in [
        Preset {
            settings: Settings {
                threshold: f32::NAN,
                ..Settings::default()
            },
            ..Preset::default()
        },
        Preset {
            settings: Settings {
                key: [2., 0., 0., 1.],
                ..Settings::default()
            },
            ..Preset::default()
        },
        Preset {
            settings: Settings {
                text_offset: 1001.,
                ..Settings::default()
            },
            ..Preset::default()
        },
        Preset {
            settings: Settings {
                border_width: 101.,
                ..Settings::default()
            },
            ..Preset::default()
        },
        Preset {
            custom_text: "a\0b".into(),
            ..Preset::default()
        },
        Preset {
            custom_text: "🧩".repeat(2049),
            ..Preset::default()
        },
    ] {
        assert!(preset.to_json().is_err());
    }
    assert!(
        Preset {
            custom_text: "🧩".repeat(2048),
            ..Preset::default()
        }
        .to_json()
        .is_ok()
    );
}
#[test]
fn save_replace_load_and_clear_are_atomic_and_user_scoped() {
    let p = temp();
    let path = p.join("Nasaat/GlitchTrace/MyDefault.json");
    assert!(presets::load(&path).unwrap().is_none());
    presets::save(&path, &Preset::default()).unwrap();
    let old = fs::read(&path).unwrap();
    let invalid = Preset {
        schema: 999,
        ..Preset::default()
    };
    assert!(presets::save(&path, &invalid).is_err());
    assert_eq!(fs::read(&path).unwrap(), old);
    let next = Preset {
        custom_text: "Новый набор".into(),
        ..Preset::default()
    };
    presets::save(&path, &next).unwrap();
    assert_eq!(
        presets::load(&path).unwrap().unwrap().custom_text,
        next.custom_text
    );
    assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    presets::clear(&path).unwrap();
    presets::clear(&path).unwrap();
    assert!(presets::load(&path).unwrap().is_none());
    fs::remove_dir_all(p).unwrap();
}
#[test]
fn failed_commit_cleans_pending_files_and_corrupt_load_does_not_overwrite_data() {
    let p = temp();
    let blocked = p.join("MyDefault.json");
    fs::create_dir(&blocked).unwrap();
    assert!(presets::save(&blocked, &Preset::default()).is_err());
    assert_eq!(fs::read_dir(&p).unwrap().count(), 1);
    fs::remove_dir(&blocked).unwrap();
    fs::write(&blocked, b"user-corrupted file").unwrap();
    assert!(presets::load(&blocked).is_err());
    assert_eq!(fs::read(&blocked).unwrap(), b"user-corrupted file");
    fs::write(&blocked, vec![b'x'; 200_000]).unwrap();
    assert!(presets::load(&blocked).is_err());
    fs::remove_dir_all(p).unwrap();
}
#[test]
fn rapid_sequential_saves_never_collide_on_pending_names() {
    let p = temp();
    let path = p.join("MyDefault.json");
    let mut preset = Preset::default();
    for i in 0..20 {
        preset.custom_text = format!("save-{i}");
        presets::save(&path, &preset).unwrap();
    }
    assert_eq!(
        presets::load(&path).unwrap().unwrap().custom_text,
        "save-19"
    );
    assert_eq!(fs::read_dir(&p).unwrap().count(), 1);
    fs::remove_dir_all(p).unwrap();
}

#[test]
fn utf8_bom_snapshot_and_four_state_promote_to_default_roundtrip() {
    let base = std::env::temp_dir().join(format!("gt_wave2_presets_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let legacy = base.join("MyDefault.json");
    let lib_path = base.join("Presets.json");

    // 1. Empty store opens cleanly on factory baseline.
    let empty_store =
        glitchtrace::preset_library::Store::open(lib_path.clone(), Some(&legacy)).unwrap();
    assert!(empty_store.library.presets.is_empty());

    // 2. Custom edit -> BOM-prefixed JSON import parses cleanly.
    let mut edited = glitchtrace::presets::Preset {
        custom_text: "BOM Test".into(),
        ..Default::default()
    };
    glitchtrace::style_editor::set(
        &mut edited,
        glitchtrace::params::Params::LineWidth,
        glitchtrace::controls::Value::Number(14.25),
    )
    .unwrap();
    let mut bom_json = b"\xEF\xBB\xBF".to_vec();
    bom_json.extend_from_slice(edited.to_json().unwrap().as_bytes());
    let imported = glitchtrace::presets::Preset::from_json(&bom_json).unwrap();
    assert!(glitchtrace::controls::same_values(&edited, &imported));
    assert_eq!(imported.custom_text, "BOM Test");

    // 3. Promote imported snapshot to My Default, verify reload retains exact values.
    glitchtrace::presets::save(&legacy, &imported).unwrap();
    let loaded_def = glitchtrace::presets::load(&legacy).unwrap().unwrap();
    assert!(glitchtrace::controls::same_values(&edited, &loaded_def));

    // 4. Resetting clears override without corrupting user library.
    let mut editor = glitchtrace::preset_library::Editor::new(
        glitchtrace::preset_library::Store::open(lib_path.clone(), Some(&legacy)).unwrap(),
    );
    editor
        .change(|lib| lib.add("User Override", edited.clone()))
        .unwrap();
    glitchtrace::presets::clear(&legacy).unwrap();
    assert!(glitchtrace::presets::load(&legacy).unwrap().is_none());
    let reloaded = glitchtrace::preset_library::Store::open(lib_path, None).unwrap();
    assert_eq!(reloaded.library.presets.len(), 2);
    assert_eq!(reloaded.library.presets[1].name, "User Override");
    assert!(glitchtrace::controls::same_values(
        &reloaded.library.presets[1].preset,
        &edited
    ));

    let _ = std::fs::remove_dir_all(&base);
}
