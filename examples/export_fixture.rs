//! Generate real serializer output for the Node JSX contract harness.
use glitchtrace::{
    analysis, coordinate_export,
    core::{Box2, Settings},
};
use std::{fs, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Output directory required")?,
    );
    fs::create_dir_all(&dir)?;
    let b = |x, y| Box2 {
        x0: x,
        y0: y,
        x1: x + 10.,
        y1: y + 10.,
    };
    let mut s = Settings {
        label_mode: 1,
        custom_text: "=TEST,\"Привет\"\n\u{2028}\"; throw 'injected';".into(),
        history: vec![
            vec![b(10., 10.), b(60., 40.)],
            vec![b(0., 10.), b(50., 40.)],
        ],
        time: 1.,
        interval: 0.04,
        frame: 25.,
        ..Settings::legacy_v4()
    };
    s.motion.vectors = true;
    s.export.recent = true;
    let analysis = analysis::from_regions(
        vec![b(20., 10.), b(70., 40.)],
        None,
        [160, 90],
        &s,
        &mut || true,
    )?;
    let data = coordinate_export::build(&analysis, &s)?;
    fs::write(
        dir.join("coordinates.json"),
        coordinate_export::json(&data)?,
    )?;
    fs::write(dir.join("coordinates.csv"), coordinate_export::csv(&data))?;
    fs::write(dir.join("coordinates.jsx"), coordinate_export::jsx(&data)?)?;
    fs::write(
        dir.join("coordinates-direct.jsx"),
        coordinate_export::jsx_for_layer(&data, 42, 7)?,
    )?;
    let mut tracker = glitchtrace::tracking::Tracker::new(Default::default())?;
    for f in 0..125 {
        let mut regions = vec![b(f as f32, 5.)];
        if (10..30).contains(&f) || (60..80).contains(&f) {
            regions.push(b(100. + f as f32, 40.));
        }
        tracker.push(f, f as f64 / 25., &regions, &mut || true)?;
    }
    let range = glitchtrace::tracking::Range::new(0., 5., 1, 25)?;
    let mut data = glitchtrace::tracking::export(tracker.finish(), &range, &Settings::default())?;
    data.regions[0].index = 4096;
    fs::write(dir.join("range.json"), coordinate_export::json(&data)?)?;
    fs::write(dir.join("range.csv"), coordinate_export::csv(&data))?;
    fs::write(dir.join("range.jsx"), coordinate_export::jsx(&data)?)?;
    fs::write(
        dir.join("range-direct.jsx"),
        coordinate_export::jsx_for_layer(&data, 42, 7)?,
    )?;
    Ok(())
}
