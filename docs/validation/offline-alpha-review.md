# GlitchTrace offline alpha review — 2026-11-04

Source change prepared; no new binary release. M0 and reference acceptance remain
open. Work continues from the supplied archive without GitHub.

## Finding and correction

The core accepts premultiplied RGBA, while Key Color is an opaque RGB value.
Previously a half-opacity green input `[0, 0.5, 0, 0.5]` was compared directly
with `[0, 1, 0]`. Its computed distance was 0.5, above the default cutoff 0.05;
the same shape could lose detections or have smaller bounds at transparent edges.

`src/core.rs` now divides positive-alpha RGB by alpha before computing the key
color distance. RGB belonging to fully transparent pixels is normalized to black
for the distance blur, so invisible stored colors cannot change adjacent mask
pixels. Transparent pixels themselves remain excluded. The normalization changes
only detection: source image pixels are still passed through unchanged when the
graphics are disabled. Opaque distance calculations remain unchanged.

These choices follow GlitchTrace's input/color contract. Their equivalence to the
original effect has not been demonstrated; full reference parity is not claimed.

## Authored regression cases

| Case | Intended observation | Execution |
|---|---|---|
| Premultiplied green at opacity 1, 0.5, 1/255, 1/32768 | Same key detection; blue/zero-alpha excluded | Rust not run |
| Rectangle with semitransparent edges | Complete bounds and exact source pixels retained | Rust not run |
| Zero-alpha pixels with different stored RGB, blur enabled | Identical masks | Rust not run |

The suite contains 12 test functions after this edit (9 inherited + 3 new).
The supplied earlier nine-test Windows result does not validate the changed code.
A Python arithmetic counterexample ran successfully and is recorded separately in
`offline-alpha-math.json`; it evaluates formulas, not the Rust renderer.

## Environment and checks

Linux x64 was inspected. `cargo`, `rustc`, `rustfmt`, a Windows MSVC compiler,
Inno Setup and After Effects are unavailable. Therefore format, Rust tests,
clippy, release compilation, installer checks, AE rendering and reference
comparison are unrun. No new AEX/setup or product version was issued. Existing
Preview 1 binaries remain unchanged. Source hashes are recorded in
`offline-alpha-source.json` for these exact edits.

## Next action

1. Run `cargo fmt --all -- --check`, `cargo test --locked --offline`,
   `cargo clippy --locked --offline --all-targets -- -D warnings` and the release
   build using an available Rust toolchain. Fix any failure before packaging.
2. Before producing changed binaries, align a new version in Cargo/lock,
   PiPL/About, installer and package names. Current metadata still identifies
   the already-issued Preview 1 and must not label a new binary delivery.
3. On an actual Windows build host run
   `tools/Build-Windows.ps1 -Offline -RunInstallerChecks`. Deliver setup only
   after inspecting the generated report and package.
4. Execute `docs/HOST_CHECKS.md` in AE. For the opacity regression, use green
   shapes over transparency and vary opacity inside the precomp; apply GlitchTrace
   to its outer layer at 100% opacity. Compare 100%, 50%, 25%, full/half preview,
   8/16 bpc and source passthrough with all graphics off.

The uploaded offline kit plus the separately saved changed source/state files
recover this source milestone. No return archive has been created. Custom text
and text-background controls remain after baseline acceptance.
