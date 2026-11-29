//! Linux filesystem regression with actual released AEX inputs; never executes candidates.
#[path = "../installer/file_ops.rs"]
mod file_ops;
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
fn all(path: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in fs::read_dir(path).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            out.extend(all(&p));
        } else {
            out.push(p);
        }
    }
    out
}
fn main() {
    let a: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(a.len(), 2, "old AEX, new AEX required");
    let old = fs::read(&a[0]).unwrap();
    let new = fs::read(&a[1]).unwrap();
    assert_ne!(old, new);
    let root = std::env::temp_dir().join(format!(
        "GlitchTrace-real-upgrade-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let plugins = root.join("Adobe/MediaCore");
    let app = plugins.join("GlitchTrace");
    let recovery = root.join("ProgramData/Nasaat/GlitchTrace/Recovery");
    let backup = app.join("Backups/GlitchTrace-1793823851867863100/GlitchTrace.aex");
    let specific = root.join("Adobe/After Effects/Support Files/Plug-ins/GlitchTrace.aex");
    for p in [&app.join("GlitchTrace.aex"), &backup, &specific] {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, &old).unwrap();
    }
    let roots = [plugins.clone(), specific.parent().unwrap().to_path_buf()];
    let result = file_ops::install(&app, &recovery, &roots, &[("GlitchTrace.aex", &new)]).unwrap();
    assert_eq!(result.updated_files, 1);
    assert_eq!(result.retired_copies, 2);
    assert!(!backup.exists() && !specific.exists());
    assert_eq!(fs::read(app.join("GlitchTrace.aex")).unwrap(), new);
    let saved = all(&result.recovery.unwrap());
    assert_eq!(saved.len(), 3);
    assert!(
        saved
            .iter()
            .all(|p| p.extension().is_some_and(|v| v == "bak") && fs::read(p).unwrap() == old)
    );
    assert_eq!(
        all(&plugins)
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "aex"))
            .count(),
        1
    );
    let repeat = file_ops::install(&app, &recovery, &roots, &[("GlitchTrace.aex", &new)]).unwrap();
    assert_eq!(repeat.updated_files, 0);
    assert_eq!(repeat.retired_copies, 0);
    assert_eq!(
        file_ops::uninstall(&app, &[("GlitchTrace.aex", &new)]).unwrap(),
        0
    );
    assert!(saved.iter().all(|p| p.exists()));
    fs::remove_dir_all(root).unwrap();
    println!(
        "PASS: real prior -> current AEX update, 2 duplicates retired, 3 exact external .bak files, 1 active AEX, repeat no-op, uninstall retains recovery. Linux filesystem simulation only."
    );
}
