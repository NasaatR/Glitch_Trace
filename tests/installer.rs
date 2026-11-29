#[path = "../installer/file_ops.rs"]
mod file_ops;
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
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
            "GlitchTrace-install-test-{}-{stamp}-{}",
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
fn setup() -> (PathBuf, PathBuf, PathBuf, Vec<PathBuf>) {
    let base = temp();
    let app = base.join("plugins/GlitchTrace");
    let recovery = base.join("recovery");
    let roots = vec![base.join("plugins")];
    (base, app, recovery, roots)
}
fn files_under(path: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if !path.exists() {
        return out;
    }
    for p in fs::read_dir(path).unwrap().map(|e| e.unwrap().path()) {
        if p.is_dir() {
            out.extend(files_under(&p));
        } else {
            out.push(p);
        }
    }
    out
}
#[test]
fn update_keeps_verified_nonloadable_backups_outside_adobe_and_preserves_user_edits() {
    let (base, app, recovery, roots) = setup();
    let old = file_ops::test_plugin();
    let mut new = old.clone();
    new.extend(b"v3");
    file_ops::install(
        &app,
        &recovery,
        &roots,
        &[("GlitchTrace.aex", &old), ("docs/help.txt", b"old")],
    )
    .unwrap();
    let report = file_ops::install(
        &app,
        &recovery,
        &roots,
        &[("GlitchTrace.aex", &new), ("docs/help.txt", b"new")],
    )
    .unwrap();
    assert_eq!(report.updated_files, 2);
    assert_eq!(report.retired_copies, 0);
    let backup = report.recovery.unwrap();
    assert!(!backup.starts_with(&roots[0]));
    assert_eq!(
        fs::read(backup.join("Previous/GlitchTrace.aex.bak")).unwrap(),
        old
    );
    assert!(
        !files_under(&recovery)
            .iter()
            .any(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("aex")))
    );
    assert_eq!(
        files_under(&roots[0])
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("aex")))
            .count(),
        1
    );
    fs::write(app.join("docs/help.txt"), b"user edit").unwrap();
    assert_eq!(
        file_ops::uninstall(
            &app,
            &[("GlitchTrace.aex", &new), ("docs/help.txt", b"new")]
        )
        .unwrap(),
        1
    );
    assert!(!app.join("GlitchTrace.aex").exists());
    assert_eq!(fs::read(app.join("docs/help.txt")).unwrap(), b"user edit");
    assert!(backup.join("Previous/GlitchTrace.aex.bak").exists());
    fs::remove_dir_all(base).unwrap();
}
#[test]
fn repairs_the_reported_v2_backup_and_old_copies_without_touching_other_effects() {
    let (base, app, recovery, mut roots) = setup();
    let old = file_ops::test_plugin();
    let mut new = old.clone();
    new.extend(b"v3");
    let screenshot = app.join("Backups/GlitchTrace-1793823851867863100/GlitchTrace.aex");
    let stale = app.join(".GlitchTrace-stage-old/GlitchTrace.aex");
    let specific =
        base.join("Adobe After Effects 2025/Support Files/Plug-ins/GlitchTrace/GlitchTrace.aex");
    roots.push(base.join("Adobe After Effects 2025/Support Files/Plug-ins"));
    for p in [&screenshot, &stale, &specific] {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, &old).unwrap();
    }
    let unrelated = app.join("GlitchTrace_other.aex");
    fs::write(&unrelated, b"different effect; not our PiPL").unwrap();
    fs::write(app.join("GlitchTrace.aex"), &old).unwrap();
    let report = file_ops::install(&app, &recovery, &roots, &[("GlitchTrace.aex", &new)]).unwrap();
    assert_eq!(report.retired_copies, 3);
    for p in [&screenshot, &stale, &specific] {
        assert!(!p.exists());
    }
    assert_eq!(
        fs::read(&unrelated).unwrap(),
        b"different effect; not our PiPL"
    );
    assert_eq!(fs::read(app.join("GlitchTrace.aex")).unwrap(), new);
    let backups = files_under(&report.recovery.unwrap());
    assert_eq!(backups.len(), 4);
    assert!(
        backups
            .iter()
            .all(|p| p.extension().is_some_and(|e| e == "bak"))
    );
    assert!(backups.iter().all(|p| fs::read(p).unwrap() == old));
    fs::remove_dir_all(base).unwrap();
}
#[test]
fn repeat_update_is_idempotent_and_recovery_cannot_be_inside_plugin_roots() {
    let (base, app, recovery, roots) = setup();
    let plugin = file_ops::test_plugin();
    file_ops::install(&app, &recovery, &roots, &[("GlitchTrace.aex", &plugin)]).unwrap();
    let again =
        file_ops::install(&app, &recovery, &roots, &[("GlitchTrace.aex", &plugin)]).unwrap();
    assert_eq!(again.updated_files, 0);
    assert_eq!(again.retired_copies, 0);
    assert!(again.recovery.is_none());
    assert!(
        file_ops::install(
            &app,
            &app.join("Backups"),
            &roots,
            &[("GlitchTrace.aex", &plugin)]
        )
        .is_err()
    );
    assert_eq!(fs::read(app.join("GlitchTrace.aex")).unwrap(), plugin);
    // Rapid sequential updates must generate unique recovery/staging IDs even within one clock tick.
    for i in 0u8..5 {
        let mut next = plugin.clone();
        next.push(i);
        file_ops::install(&app, &recovery, &roots, &[("GlitchTrace.aex", &next)]).unwrap();
    }
    fs::remove_dir_all(base).unwrap();
}
#[test]
fn invalid_destinations_payload_paths_and_foreign_target_preserve_existing_data() {
    let (base, app, recovery, roots) = setup();
    let plugin = file_ops::test_plugin();
    fs::create_dir_all(app.join("blocked")).unwrap();
    fs::write(app.join("GlitchTrace.aex"), &plugin).unwrap();
    let mut new = plugin.clone();
    new.extend(b"v3");
    assert!(
        file_ops::install(
            &app,
            &recovery,
            &roots,
            &[("GlitchTrace.aex", &new), ("blocked", b"bad")]
        )
        .is_err()
    );
    assert_eq!(fs::read(app.join("GlitchTrace.aex")).unwrap(), plugin);
    for name in ["../outside", r"..\outside", "C:outside", "bad.", "bad "] {
        assert!(file_ops::install(&app, &recovery, &roots, &[(name, b"bad")]).is_err());
    }
    assert!(file_ops::install(&app, &recovery, &roots, &[("x", b"a"), ("X", b"b")]).is_err());
    fs::write(app.join("GlitchTrace.aex"), b"foreign plugin").unwrap();
    assert!(file_ops::install(&app, &recovery, &roots, &[("GlitchTrace.aex", &new)]).is_err());
    assert_eq!(
        fs::read(app.join("GlitchTrace.aex")).unwrap(),
        b"foreign plugin"
    );
    fs::remove_dir_all(base).unwrap();
}
#[cfg(unix)]
#[test]
fn linked_paths_are_not_followed_or_modified() {
    use std::os::unix::fs::symlink;
    let (base, app, recovery, roots) = setup();
    let plugin = file_ops::test_plugin();
    fs::create_dir_all(&app).unwrap();
    let outside = base.join("outside.aex");
    fs::write(&outside, &plugin).unwrap();
    symlink(&outside, app.join("GlitchTrace.aex")).unwrap();
    assert!(file_ops::install(&app, &recovery, &roots, &[("GlitchTrace.aex", &plugin)]).is_err());
    assert_eq!(fs::read(outside).unwrap(), plugin);
    fs::remove_dir_all(base).unwrap();
}
