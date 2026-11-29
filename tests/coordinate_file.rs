use glitchtrace::{
    coordinate_export,
    coordinate_file::{self, Format},
    core::{Box2, Settings},
    tracking::{self, Range, Tracker},
};
use std::{
    fs,
    io::ErrorKind,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        for _ in 0..64 {
            let path = std::env::temp_dir().join(format!(
                "GlitchTrace-export-test-{}-{stamp}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("create temp dir {}: {e}", path.display()),
            }
        }
        panic!("exhausted unique temp directory attempts");
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn data(frames: usize) -> coordinate_export::Export {
    let settings = Settings::default();
    let mut tracker = Tracker::new(settings.export.clone()).unwrap();
    for frame in 0..frames {
        tracker
            .push(
                frame as i64,
                frame as f64 / 25.,
                &[Box2 {
                    x0: frame as f32,
                    y0: 0.,
                    x1: frame as f32 + 2.,
                    y1: 2.,
                }],
                &mut || true,
            )
            .unwrap();
    }
    tracking::export(
        tracker.finish(),
        &Range::new(0., frames as f64 / 25., 1, 25).unwrap(),
        &settings,
    )
    .unwrap()
}
#[test]
fn every_format_is_verified_and_replaces_only_the_chosen_file() {
    let temp = Temp::new();
    let data = data(125);
    let path = temp.0.join("animation");
    for (format, expected) in [
        (Format::Csv, coordinate_export::csv(&data)),
        (Format::Json, coordinate_export::json(&data).unwrap()),
        (Format::Jsx, coordinate_export::jsx(&data).unwrap()),
    ] {
        fs::write(&path, b"previous export").unwrap();
        assert!(coordinate_file::save(&path, format, &data, &mut || true).unwrap());
        assert_eq!(fs::read(&path).unwrap(), expected.as_bytes());
        assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 1);
    }
}
#[test]
fn cancellation_during_write_and_verification_preserves_previous_bytes() {
    let temp = Temp::new();
    let data = data(2500);
    let path = temp.0.join("animation");
    for format in [Format::Csv, Format::Json, Format::Jsx] {
        let mut complete_calls = 0;
        assert!(
            coordinate_file::save(&path, format, &data, &mut || {
                complete_calls += 1;
                true
            })
            .unwrap()
        );
        for stop in [1, 2, 3, complete_calls - 1, complete_calls] {
            fs::write(&path, b"artist's existing export").unwrap();
            let mut calls = 0;
            assert!(
                !coordinate_file::save(&path, format, &data, &mut || {
                    calls += 1;
                    calls < stop
                })
                .unwrap(),
                "stop {stop}"
            );
            assert_eq!(fs::read(&path).unwrap(), b"artist's existing export");
            assert_eq!(fs::read_dir(&temp.0).unwrap().count(), 1);
        }
    }
}
#[test]
fn creation_error_does_not_report_a_saved_file() {
    let temp = Temp::new();
    let path = temp.0.join("missing/animation.csv");
    assert!(
        coordinate_file::save(&path, Format::Csv, &data(2), &mut || true)
            .unwrap_err()
            .contains("Create export")
    );
    assert!(!path.exists());
}
