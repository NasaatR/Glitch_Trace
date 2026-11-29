# GlitchTrace v4.6.1

- **Export & readout fixes:** CSV numeric formatting now preserves full 6-decimal
  precision for fractional frame rates (23.976 / 29.97 fps) instead of truncating
  to 3 decimals via template formatting; procedural readouts normalize `-0.0` to
  `0.0`; Data Bars (`decoration == 4`) now hash the actual text for system-font,
  custom and template rasters.
- **Tracking & file safety:** `Range::new` rejects extreme timestamp overflow
  cleanly; `tracking::export` validates finite output coordinates and computes
  velocities in `f64`; animated detection sliders sampled via AEGP streams are
  clamped to declared slider bounds when finite; `presets::write_verified` and
  `installer/file_ops` use atomic counters for same-tick `.pending` / recovery
  names, and duplicate-AEX scanning bounds file reads to 64 MiB.
- **Performance (bit-identical output):** zero-blur `mask()` skips the full-frame
  `f32` distance buffer; `detect_min_area` checks the mask before `visited` with
  8-byte zero-skipping at Extreme quality; `Coverage` skips untouched pixels and
  hollow box interiors; `Tracker::push` associates over active tracks (`O(active)`)
  instead of all historical lifetimes; AE pixel marshalling uses clipped overlap
  rectangles with explicit null/stride checks and read-only input pointers.
- **Win32 UI & JSX hardening:** `Progress` re-enables its owner before closing to
  preserve AE window Z-order; `Edit Text`, `Edit Template` and export Save dialogs
  use explicit owner HWNDs and validate custom text against the active font face;
  `Style Studio` clamps slider endpoints, validates typed numbers before moving
  sliders, restores GDI fonts and wraps Win32 callbacks in `catch_unwind`;
  `import-nulls.jsx` accepts both 2- and 3-element spatial `Position` arrays.
- **Compatibility:** all 134 existing `Params` identities, 83 mapped settings,
  common factory defaults and installer AppId remain unchanged. Previously issued
  v4.6 GNU binaries remain immutable.

Close AE and run `GlitchTrace_v4.6.1_Setup.exe` over the previous version.
Actual Windows/AE execution and the reported post-create crash retest remain open;
GPU/MFR/reference acceptance remains staged. Made by Nasaat.

## Previous v4.6

- Track Animation > Track & Export Animation saves the selected Work Area or
  Layer In/Out as CSV, JSON or a self-contained AE Null JSX. It uses the same
  full-range analysis, tracking settings, every-frame/stride keys and lifetimes
  as direct Null creation. Analysis and file export do not create scene layers.
- CSV identifies composition time/frame and per-track In/Out; JSON includes the
  exact analysis range, frame duration and key stride. Coordinates remain in
  source-layer pixels, with raw detected velocity per composition second.
- Contested nearby matches are repaired before creating an unnecessary lifetime.
  Motion/area/overlap/distance gates remain; this is region association, not
  semantic recognition or a guarantee through merged blobs, occlusion or cuts.
- Candidate storage is reused. CSV/JSON/JSX file output is streamed, cancellable,
  flushed and exactly verified before replacing the destination. The minimal
  host payload borrows samples instead of cloning entire animation tracks.
- Exact final host JSX is now checked by the pinned Acorn ES3 gate in both build
  routes. All 133 issued parameter identities and common defaults are preserved;
  one export command is appended. Renderer, presets and installer identity stay.
