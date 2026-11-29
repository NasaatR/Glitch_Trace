//! Render actual CPU label variants to PPM for visual inspection, without AE/GDI.
use glitchtrace::core::{Settings, render};
use std::{fs, io::Write, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = PathBuf::from(std::env::args_os().nth(1).ok_or("Output folder required")?);
    fs::create_dir_all(&directory)?;
    let (w, h) = (512, 288);
    let mut pixels = vec![[0.025, 0.03, 0.04, 1.]; w * h];
    for (x0, y0, x1, y1) in [(48, 84, 156, 152), (302, 170, 428, 228)] {
        for y in y0..y1 {
            for x in x0..x1 {
                pixels[y * w + x] = [0.96, 0.96, 0.96, 1.];
            }
        }
    }
    for (name, style, decoration, readout) in [
        ("Classic", 0, 0, 0),
        ("HUD", 0, 1, 5),
        ("Outline", 1, 1, 2),
        ("Dot_Matrix", 2, 4, 3),
        ("Scanline", 3, 2, 1),
        ("Callout", 0, 3, 6),
    ] {
        let mut s = Settings::default();
        s.typography.style = style;
        s.typography.decoration = decoration;
        s.typography.readout = readout;
        s.typography.keep_in_frame = true;
        if decoration == 3 {
            s.typography.offset_x = 50.;
            s.text_offset = 32.;
        }
        let out = render(&pixels, w, h, &s, || true)?;
        assert_eq!(out.boxes.len(), 2, "Preview input must detect both regions");
        let mut file = fs::File::create(directory.join(format!("{name}.ppm")))?;
        write!(file, "P6\n{w} {h}\n255\n")?;
        for p in out.pixels {
            file.write_all(&[p[0], p[1], p[2]].map(|v| (v.clamp(0., 1.) * 255.).round() as u8))?;
        }
    }
    Ok(())
}
