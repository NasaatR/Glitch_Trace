use glitchtrace::{
    preset_library::{Editor, FACTORY_NAME, Library, MAX_PRESETS, Store},
    presets::{self, Preset},
};
use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    sync::{
        Arc, Barrier,
        atomic::{AtomicU64, Ordering},
    },
    thread,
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
            "GlitchTrace-library-{}-{stamp}-{}",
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
fn named_presets_support_unicode_update_rename_duplicate_delete_and_undo() {
    let dir = temp();
    let path = dir.join("Presets.json");
    let mut editor = Editor::new(Store::open(path.clone(), None).unwrap());
    let current = Preset {
        custom_text: "Кириллица\nLABEL".into(),
        ..Preset::default()
    };
    let id = editor
        .change(|l| l.add(" Мой стиль ", current.clone()))
        .unwrap();
    assert_eq!(editor.store.library.get(&id).unwrap().name, "Мой стиль");
    assert!(
        editor
            .change(|l| l.add("МОЙ СТИЛЬ", Preset::default()))
            .is_err()
    );
    editor.change(|l| l.rename(&id, "Другой стиль")).unwrap();
    let changed = Preset {
        custom_text: "Новый текст".into(),
        ..Preset::default()
    };
    editor.change(|l| l.update(&id, changed)).unwrap();
    let clone = editor.store.library.get(&id).unwrap().preset.clone();
    let duplicate = editor.change(|l| l.add("Копия", clone)).unwrap();
    assert_ne!(id, duplicate);
    editor.change(|l| l.remove(&id)).unwrap();
    assert!(editor.store.library.get(&id).is_err());
    editor.undo().unwrap();
    assert_eq!(
        editor.store.library.get(&id).unwrap().preset.custom_text,
        "Новый текст"
    );
    let reopened = Store::open(path, None).unwrap();
    assert_eq!(reopened.library.presets.len(), 2);
    assert_eq!(
        reopened.library.get(&duplicate).unwrap().preset.custom_text,
        "Новый текст"
    );
    assert_eq!(
        Preset::default().to_json().unwrap(),
        presets::factory().to_json().unwrap()
    );
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn built_in_default_is_reserved_and_invalid_changes_leave_the_previous_file() {
    let dir = temp();
    let path = dir.join("Presets.json");
    let mut editor = Editor::new(Store::open(path.clone(), None).unwrap());
    let id = editor.change(|l| l.add("A", Preset::default())).unwrap();
    let before = fs::read(&path).unwrap();
    for name in [
        FACTORY_NAME,
        "glitchtrace default",
        "  ",
        "bad\0name",
        "line\nbreak",
    ] {
        assert!(editor.change(|l| l.add(name, Preset::default())).is_err());
    }
    assert!(editor.change(|l| l.rename(&id, FACTORY_NAME)).is_err());
    assert!(
        editor
            .change(|l| l.update(
                &id,
                Preset {
                    schema: 999,
                    ..Preset::default()
                }
            ))
            .is_err()
    );
    assert_eq!(fs::read(path).unwrap(), before);
    assert_eq!(editor.store.library.presets.len(), 1);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn stale_windows_cannot_overwrite_each_other_and_undo_honors_the_same_guard() {
    let dir = temp();
    let path = dir.join("Presets.json");
    let mut first = Editor::new(Store::open(path.clone(), None).unwrap());
    let mut stale = Editor::new(Store::open(path.clone(), None).unwrap());
    first.change(|l| l.add("first", Preset::default())).unwrap();
    assert!(
        stale
            .change(|l| l.add("stale", Preset::default()))
            .unwrap_err()
            .contains("another window")
    );
    let mut third = Editor::new(Store::open(path.clone(), None).unwrap());
    third.change(|l| l.add("third", Preset::default())).unwrap();
    assert!(first.undo().unwrap_err().contains("another window"));
    assert!(first.can_undo());
    assert_eq!(Store::open(path, None).unwrap().library.presets.len(), 2);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn migrates_v4_default_without_deleting_it_and_does_not_reimport_after_clear() {
    let dir = temp();
    let path = dir.join("Presets.json");
    let legacy = dir.join("MyDefault.json");
    presets::save(
        &legacy,
        &Preset {
            settings: glitchtrace::core::Settings::legacy_v4(),
            ..Preset::default()
        },
    )
    .unwrap();
    let old = fs::read(&legacy).unwrap();
    let store = Store::open(path.clone(), Some(&legacy)).unwrap();
    assert_eq!(store.library.presets.len(), 1);
    assert_eq!(
        store.library.presets[0].preset.settings.key,
        [0., 1., 0., 1.]
    );
    assert!(store.notice.is_some());
    let mut editor = Editor::new(store);
    editor
        .change(|l| {
            l.presets.clear();
            Ok(())
        })
        .unwrap();
    assert!(
        Store::open(path, Some(&legacy))
            .unwrap()
            .library
            .presets
            .is_empty()
    );
    assert_eq!(fs::read(legacy).unwrap(), old);
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn corrupt_oversized_and_duplicate_libraries_are_rejected_without_data_loss() {
    let dir = temp();
    let path = dir.join("Presets.json");
    fs::write(&path, b"broken").unwrap();
    assert!(Store::open(path.clone(), None).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"broken");
    fs::write(&path, vec![b'x'; 1024 * 1024 + 1]).unwrap();
    assert!(Store::open(path.clone(), None).is_err());
    let mut lib = Library::default();
    lib.add("A", Preset::default()).unwrap();
    let mut other = lib.presets[0].clone();
    other.id = "p-duplicate".into();
    lib.presets.push(other);
    assert!(lib.validate().is_err());
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn capacity_and_failed_commit_preserve_memory_disk_and_undo_history() {
    let mut lib = Library::default();
    for n in 0..MAX_PRESETS {
        lib.add(&format!("Preset {n}"), Preset::default()).unwrap();
    }
    assert!(lib.add("One more", Preset::default()).is_err());
    let dir = temp();
    let path = dir.join("Presets.json");
    let mut editor = Editor::new(Store::open(path.clone(), None).unwrap());
    fs::create_dir(&path).unwrap();
    assert!(
        editor
            .change(|l| l.add("blocked", Preset::default()))
            .is_err()
    );
    assert!(editor.store.library.presets.is_empty() && !editor.can_undo());
    assert!(path.is_dir());
    assert!(!fs::read_dir(&dir).unwrap().any(|e| {
        e.unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".pending")
    }));
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn unchanged_update_does_not_consume_undo_or_rewrite_the_library() {
    let dir = temp();
    let path = dir.join("Presets.json");
    let mut editor = Editor::new(Store::open(path.clone(), None).unwrap());
    let id = editor.change(|l| l.add("A", Preset::default())).unwrap();
    let before = fs::read(&path).unwrap();
    editor.change(|l| l.update(&id, Preset::default())).unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    editor.undo().unwrap();
    assert!(editor.store.library.presets.is_empty());
    assert!(!editor.can_undo());
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn concurrent_preset_stores_in_one_process_never_collide() {
    const THREADS: usize = 8;
    const ITERATIONS: usize = 16;
    let barrier = Arc::new(Barrier::new(THREADS));
    let handles: Vec<_> = (0..THREADS)
        .map(|tid| {
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                for step in 0..ITERATIONS {
                    let dir = temp();
                    let path = dir.join("Presets.json");
                    let mut editor = Editor::new(Store::open(path.clone(), None).unwrap());
                    let id = editor
                        .change(|l| l.add(&format!("T{tid}-{step}"), Preset::default()))
                        .unwrap();
                    assert_eq!(Store::open(path, None).unwrap().library.presets.len(), 1);
                    assert!(editor.store.library.get(&id).is_ok());
                    fs::remove_dir_all(dir).unwrap();
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
}

#[test]
fn utf8_bom_prefixed_presets_json_loads_cleanly() {
    let dir = temp();
    let path = dir.join("Presets.json");
    let mut editor = Editor::new(Store::open(path.clone(), None).unwrap());
    editor
        .change(|l| l.add("BomLook", Preset::default()))
        .unwrap();
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(&fs::read(&path).unwrap());
    fs::write(&path, bytes).unwrap();

    let reloaded = Store::open(path, None).unwrap();
    assert_eq!(reloaded.library.presets.len(), 1);
    assert_eq!(reloaded.library.presets[0].name, "BomLook");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn preset_packs_support_filtered_export_bom_merge_rename_replace_and_undo() {
    let dir = temp();
    let path = dir.join("Presets.json");
    let mut editor = Editor::new(Store::open(path.clone(), None).unwrap());

    let mut neon = Preset {
        custom_text: "NEON".into(),
        ..Preset::default()
    };
    neon.settings.border_width = 6.0;
    let id_neon = editor.change(|l| l.add("Neon HUD", neon.clone())).unwrap();
    let mut retro = Preset::default();
    retro.settings.text_scale = 3.5;
    editor
        .change(|l| l.add("Retro CRT", retro.clone()))
        .unwrap();

    // Filtered export emits only the selected IDs and tolerates UTF-8 BOM on import.
    let subset = editor
        .store
        .library
        .pack_for_ids(Some(std::slice::from_ref(&id_neon)))
        .unwrap();
    assert_eq!(subset.presets.len(), 1);
    let mut pack_bytes = vec![0xEF, 0xBB, 0xBF];
    pack_bytes.extend_from_slice(subset.to_pack_json().unwrap().as_bytes());
    let parsed_pack = Library::from_pack_json(&pack_bytes).unwrap();
    assert_eq!(parsed_pack.presets[0].name, "Neon HUD");

    // Merge into a store that already has matching + conflicting entries:
    let mut dest = Editor::new(Store::open(dir.join("Dest.json"), None).unwrap());
    dest.change(|l| l.add("Neon HUD", neon.clone())).unwrap();
    let mut diff_retro = Preset::default();
    diff_retro.settings.text_scale = 1.25;
    dest.change(|l| l.add("Retro CRT", diff_retro)).unwrap();

    let full_pack_json = editor.store.library.to_pack_json().unwrap();
    let full_pack = Library::from_pack_json(full_pack_json.as_bytes()).unwrap();
    let stats = dest.change(|l| l.merge_pack(&full_pack)).unwrap();
    assert_eq!(stats.skipped_identical, 1);
    assert_eq!(stats.renamed, 1);
    assert_eq!(stats.added, 1);
    assert_eq!(dest.store.library.presets.len(), 3);
    assert!(
        dest.store
            .library
            .presets
            .iter()
            .any(|p| p.name == "Retro CRT (2)")
    );

    // Undo reverts the entire pack merge cleanly in one step.
    dest.undo().unwrap();
    assert_eq!(dest.store.library.presets.len(), 2);

    // Replace pack overwrites library cleanly and can also be undone in one step.
    let count = dest
        .change(|l| l.replace_pack(parsed_pack.clone()))
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(dest.store.library.presets.len(), 1);
    dest.undo().unwrap();
    assert_eq!(dest.store.library.presets.len(), 2);

    // Capacity boundary: 63 existing + 2-preset pack adds 1 and reports 1 truncated; 64 existing rejects new adds cleanly.
    let mut near_full = Library::default();
    for i in 0..MAX_PRESETS - 1 {
        near_full
            .add(&format!("Slot {i}"), Preset::default())
            .unwrap();
    }
    let stats = near_full.merge_pack(&full_pack).unwrap();
    assert_eq!(stats.added, 1);
    assert_eq!(stats.truncated, 1);
    assert_eq!(near_full.presets.len(), MAX_PRESETS);
    // Merging again skips already-identical Neon HUD and rejects Retro CRT at the 64-preset cap.
    assert!(near_full.merge_pack(&full_pack).is_err());

    fs::remove_dir_all(dir).unwrap();
}
