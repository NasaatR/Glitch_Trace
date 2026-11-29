//! Transactional update with non-loadable recovery files outside plugin search roots.
#[path = "identity.rs"]
mod identity;
#[cfg(test)]
pub use identity::fixture as test_plugin;
use std::{
    collections::HashSet,
    fs, io,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

fn safe_path(root: &Path, name: &str) -> io::Result<PathBuf> {
    let path = Path::new(name);
    if name.is_empty()
        || name.contains(['\\', ':', '\0'])
        || path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        || name.split('/').any(|s| s.ends_with(['.', ' ']))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid installer payload path",
        ));
    }
    Ok(root.join(path))
}
fn path_key(path: &Path) -> PathBuf {
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    }
    #[cfg(not(windows))]
    {
        path
    }
}
fn reparse(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}
fn reject_links(root: &Path, target: &Path) -> io::Result<()> {
    let mut p = target.to_path_buf();
    loop {
        match fs::symlink_metadata(&p) {
            Ok(meta) if reparse(&meta) => {
                return Err(io::Error::other(format!(
                    "Refusing to modify a linked installer path: {}",
                    p.display()
                )));
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        if p == root {
            return Ok(());
        }
        if !p.pop() || !p.starts_with(root) {
            return Err(io::Error::other("Installer path escaped its root"));
        }
    }
}
fn backed_up_path(root: &Path, name: &str) -> io::Result<PathBuf> {
    let mut path = safe_path(root, name)?;
    let mut file = path
        .file_name()
        .ok_or_else(|| io::Error::other("Missing backup filename"))?
        .to_os_string();
    file.push(".bak");
    path.set_file_name(file);
    Ok(path)
}
struct Stage {
    dir: PathBuf,
    pending: Vec<PathBuf>,
}
impl Drop for Stage {
    fn drop(&mut self) {
        for path in &self.pending {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir_all(self.dir.join("Stage"));
        let _ = fs::remove_dir(&self.dir); // Only succeeds if no recovery records remain.
    }
}
#[derive(Debug)]
pub struct InstallReport {
    pub updated_files: usize,
    pub retired_copies: usize,
    pub recovery: Option<PathBuf>,
}
struct Replacement {
    target: PathBuf,
    pending: PathBuf,
    previous: Option<PathBuf>,
}
struct Duplicate {
    target: PathBuf,
    parked: PathBuf,
    recovery: PathBuf,
}

fn duplicates(roots: &[PathBuf], active: &Path) -> io::Result<Vec<PathBuf>> {
    let active = path_key(active);
    let mut seen = HashSet::new();
    let mut stack = roots.to_vec();
    let mut result = Vec::new();
    while let Some(dir) = stack.pop() {
        if !dir.exists() {
            continue;
        }
        let metadata = fs::symlink_metadata(&dir)?;
        if reparse(&metadata) || !seen.insert(path_key(&dir)) {
            continue;
        }
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path)?;
            if reparse(&meta) {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if meta.is_file()
                && meta.len() <= 64 * 1024 * 1024
                && name.starts_with("glitchtrace")
                && name.ends_with(".aex")
                && path_key(&path) != active
                && identity::is_glitchtrace(&fs::read(&path)?)
            {
                result.push(path);
            }
        }
    }
    result.sort();
    Ok(result)
}
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use io::Write;
    fs::create_dir_all(
        path.parent()
            .ok_or_else(|| io::Error::other("Missing installer directory"))?,
    )?;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    if fs::read(path)?.as_slice() != bytes {
        return Err(io::Error::other("Installer byte verification failed"));
    }
    Ok(())
}
fn install_inner(
    root: &Path,
    recovery: &Path,
    search_roots: &[PathBuf],
    files: &[(&str, &[u8])],
    mut rename: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> io::Result<InstallReport> {
    let mut names = HashSet::new();
    for (name, data) in files {
        safe_path(root, name)?;
        if name.eq_ignore_ascii_case("GlitchTrace.aex") && !identity::is_glitchtrace(data) {
            return Err(io::Error::other("Payload is not the GlitchTrace effect"));
        }
        if !names.insert(name.to_lowercase()) {
            return Err(io::Error::other("Duplicate installer payload path"));
        }
    }
    fs::create_dir_all(root)?;
    fs::create_dir_all(recovery)?;
    let root = root.canonicalize()?;
    let recovery = recovery.canonicalize()?;
    let mut roots = search_roots.to_vec();
    roots.push(root.clone());
    if recovery.starts_with(&root)
        || roots
            .iter()
            .any(|p| p.exists() && path_key(&recovery).starts_with(path_key(p)))
    {
        return Err(io::Error::other(
            "Recovery/staging directory must be outside all plugin search folders",
        ));
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let id = format!(
        "{stamp}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let session = recovery.join(format!("Update-{id}"));
    fs::create_dir(&session)?;
    let mut stage = Stage {
        dir: session.clone(),
        pending: Vec::new(),
    };
    let mut plan = Vec::new();
    for (n, (name, data)) in files.iter().enumerate() {
        let target = safe_path(&root, name)?;
        reject_links(&root, &target)?;
        if target.is_dir() {
            return Err(io::Error::other(format!(
                "Target is a directory: {}",
                target.display()
            )));
        }
        if target.exists() {
            let existing = fs::read(&target)?;
            if name.eq_ignore_ascii_case("GlitchTrace.aex") && !identity::is_glitchtrace(&existing)
            {
                return Err(io::Error::other(
                    "A different plugin occupies GlitchTrace.aex; it was not replaced",
                ));
            }
            if existing.as_slice() == *data {
                continue;
            }
        }
        let staged = backed_up_path(&session.join("Stage"), name)?;
        write_new(&staged, data)?;
        let previous = if target.exists() {
            let backup = backed_up_path(&session.join("Previous"), name)?;
            write_new(&backup, &fs::read(&target)?)?;
            Some(backup)
        } else {
            None
        };
        let pending = target.with_file_name(format!(".GlitchTrace-{id}-{n}.pending"));
        stage.pending.push(pending.clone());
        write_new(&pending, data)?;
        plan.push(Replacement {
            target,
            pending,
            previous,
        });
    }
    // Identify only our persistent match name, including broken v1/v2 backup copies.
    let mut old = Vec::new();
    for (n, target) in duplicates(&roots, &root.join("GlitchTrace.aex"))?
        .into_iter()
        .enumerate()
    {
        let backup = session
            .join("Retired")
            .join(format!("Copy-{n}-GlitchTrace.aex.bak"));
        write_new(&backup, &fs::read(&target)?)?;
        let parked = target.with_file_name(format!(".GlitchTrace-{id}-{n}.retired"));
        if parked.exists() {
            return Err(io::Error::other("Retirement staging path already exists"));
        }
        old.push(Duplicate {
            target,
            parked,
            recovery: backup,
        });
    }
    let mut completed = 0usize;
    let mut retired = 0usize;
    let result = (|| {
        for replacement in &plan {
            rename(&replacement.pending, &replacement.target)?;
            completed += 1;
        }
        for duplicate in &old {
            rename(&duplicate.target, &duplicate.parked)?;
            retired += 1;
        }
        Ok::<(), io::Error>(())
    })();
    if let Err(original) = result {
        let mut errors = Vec::new();
        for old in old.iter().take(retired).rev() {
            if let Err(e) = fs::rename(&old.parked, &old.target) {
                errors.push(format!(
                    "{}: {e}; preserved in {}",
                    old.target.display(),
                    old.recovery.display()
                ));
            }
        }
        for replacement in plan.iter().take(completed).rev() {
            let restored = match &replacement.previous {
                Some(previous) => fs::copy(previous, &replacement.pending)
                    .and_then(|_| fs::rename(&replacement.pending, &replacement.target)),
                None => fs::remove_file(&replacement.target),
            };
            if let Err(e) = restored {
                errors.push(format!("{}: {e}", replacement.target.display()));
            }
        }
        return Err(io::Error::other(format!(
            "Update failed: {original}. Rollback: {}. Recovery: {}",
            if errors.is_empty() {
                "completed".into()
            } else {
                errors.join("; ")
            },
            session.display()
        )));
    }
    // Retired copies already have verified, non-loadable recovery files outside Adobe.
    for old in &old {
        let _ = fs::remove_file(&old.parked);
    }
    let has_recovery = !old.is_empty() || plan.iter().any(|p| p.previous.is_some());
    Ok(InstallReport {
        updated_files: plan.len(),
        retired_copies: old.len(),
        recovery: has_recovery.then_some(session),
    })
}
pub fn install(
    root: &Path,
    recovery: &Path,
    search_roots: &[PathBuf],
    files: &[(&str, &[u8])],
) -> io::Result<InstallReport> {
    install_inner(root, recovery, search_roots, files, |from, to| {
        fs::rename(from, to)
    })
}
pub fn uninstall(root: &Path, files: &[(&str, &[u8])]) -> io::Result<usize> {
    let mut kept = 0;
    for (name, data) in files {
        let target = safe_path(root, name)?;
        reject_links(root, &target)?;
        if !target.exists() {
            continue;
        }
        if fs::read(&target)?.as_slice() == *data {
            fs::remove_file(target)?;
        } else {
            kept += 1;
        }
    }
    Ok(kept)
}

#[cfg(test)]
mod fault_tests {
    use super::*;
    #[test]
    fn failed_replacement_or_retirement_restores_original_files() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        for fail_at in [2, 5] {
            let p = std::env::temp_dir().join(format!(
                "GlitchTrace-fault-{}-{fail_at}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let app = p.join("plugins/GlitchTrace");
            let recovery = p.join("recovery");
            fs::create_dir_all(app.join("Backups/old")).unwrap();
            let old = identity::fixture();
            let duplicate = app.join("Backups/old/GlitchTrace.aex");
            fs::write(app.join("GlitchTrace.aex"), &old).unwrap();
            fs::write(app.join("second.txt"), b"old-doc").unwrap();
            fs::write(&duplicate, &old).unwrap();
            let another = p.join("plugins/Other/GlitchTrace_old.aex");
            fs::create_dir_all(another.parent().unwrap()).unwrap();
            fs::write(&another, &old).unwrap();
            let mut newer = old.clone();
            newer.extend(b"version3");
            let mut calls = 0;
            let result = install_inner(
                &app,
                &recovery,
                &[p.join("plugins")],
                &[
                    ("GlitchTrace.aex", &newer),
                    ("second.txt", b"new-doc"),
                    ("third.txt", b"new"),
                ],
                |a, b| {
                    assert_eq!(a.parent(), b.parent());
                    calls += 1;
                    if calls == fail_at {
                        Err(io::Error::other("injected IO failure"))
                    } else {
                        fs::rename(a, b)
                    }
                },
            );
            let error = result.unwrap_err().to_string();
            assert!(error.contains("injected IO failure") && error.contains("Rollback: completed"));
            assert_eq!(fs::read(app.join("GlitchTrace.aex")).unwrap(), old);
            assert_eq!(fs::read(app.join("second.txt")).unwrap(), b"old-doc");
            assert_eq!(fs::read(&duplicate).unwrap(), old);
            assert_eq!(fs::read(&another).unwrap(), old);
            assert!(!app.join("third.txt").exists());
            fs::remove_dir_all(p).unwrap();
        }
    }
}
