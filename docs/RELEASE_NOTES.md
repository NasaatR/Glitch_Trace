# GlitchTrace v4.6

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

Close AE and run GlitchTrace_v4.6_Setup.exe over the previous version.
The build is real; Windows/AE execution and the reported post-create crash retest
remain open. GPU/MFR/reference acceptance remains staged. Made by Nasaat.
