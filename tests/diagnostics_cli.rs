use std::{fs, path::PathBuf, process::Command};

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn cli_is_local_redacted_and_writes_only_on_explicit_save() {
    // Limit discovery to synthetic roots. No AE installation is required.
    let root = std::env::temp_dir().join(format!(
        "glitchtrace-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&root).unwrap();
    let _fixture = Fixture(root.clone());
    let local = root.join("SecretProfile");
    let plugins = local.join("Adobe/Common/Plug-ins/7.0/MediaCore");
    fs::create_dir_all(&plugins).unwrap();
    fs::write(plugins.join("GlitchTrace.aex"), b"fixture").unwrap();
    fs::write(plugins.join("GlitchTrace_old.aex"), b"fixture").unwrap();
    let directory = local.join("GlitchTrace/Diagnostics");
    let run = |args: &[&str]| {
        // On Windows x64, CreateProcessW copies ProgramW6432 over ProgramFiles
        // in child processes unless ProgramW6432 is removed or updated too.
        Command::new(env!("CARGO_BIN_EXE_glitchtrace-diagnostics"))
            .args(args)
            .env("ProgramFiles", &local)
            .env_remove("ProgramW6432")
            .env("LOCALAPPDATA", &local)
            .env_remove("APPDATA")
            .env("USERPROFILE", &root)
            .output()
            .unwrap()
    };
    assert!(run(&["--help"]).status.success());
    assert_eq!(run(&["--extra"]).status.code(), Some(2));
    assert_eq!(run(&["--stdout", "--help"]).status.code(), Some(2));
    let out = run(&["--stdout"]);
    assert!(out.status.success());
    let report = String::from_utf8(out.stdout).unwrap();
    assert!(
        report.contains("duplicate plugin risk"),
        "actual report:\n{report}"
    );
    assert!(!report.contains("SecretProfile"));
    assert!(!directory.exists());
    let saved = run(&[]);
    assert!(saved.status.success());
    assert!(!String::from_utf8_lossy(&saved.stdout).contains("SecretProfile"));
    let files: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1);
    let text = fs::read_to_string(&files[0]).unwrap();
    assert!(text.contains("duplicate plugin risk") && !text.contains("SecretProfile"));
}
