# GlitchTrace

[![Windows validation](https://github.com/NasaatR/Glitch_Trace/actions/workflows/windows.yml/badge.svg)](https://github.com/NasaatR/Glitch_Trace/actions/workflows/windows.yml)
![Version](https://img.shields.io/badge/version-v4.7.5-265E92)
![Platform](https://img.shields.io/badge/Setup-Windows%2011%20x64-1b1b1b)
![Host](https://img.shields.io/badge/After%20Effects-25.6%20%2F%2026.x-1b1b1b)
[![License: MIT](https://img.shields.io/badge/license-MIT-1b1b1b)](LICENSE)

Native After Effects CPU SmartFX plugin (`Effects > Nasaat > GlitchTrace`) that detects color regions and renders HUD bounding boxes, coordinate/template readouts, center markers, motion trails, curved connections, arrows, and full-range After Effects Null animations. Made by Nasaat.

This tree includes the **Astra R1 source patch for v4.7.5**. The project keeps the issued effect identity, controls, factory preset and release numbers. Read `ASTRA_CHANGES.md` in the source root for the audit, performance measurements and remaining host checks. Use a fresh release number before distributing binaries built from the patch.

The Windows x64 target uses the SDK 25.6 bindings. **After Effects 2025, 2026 and 2027 require separate host testing**. Earlier release CI and LoadLibrary results apply only to the builds they tested. The reported crash after creating nine Nulls remains open. See [Host Checks](docs/HOST_CHECKS.md) and [Reference Analysis](docs/REFERENCE_ANALYSIS.md).

---

## Features

| Area | Capabilities |
|---|---|
| **Detection** | Key Color, Threshold, Show Mask, Graphics Only (Alpha), Gaussian Blur, 6 Quality strides, Minimum Region Area |
| **Bounding Boxes** | Enable, border color/thickness, fill color/opacity, corner gaps & gap size |
| **Text & Plate** | 12 Label Content modes, Unicode Custom Text & live variable Templates, 7 placements, 3 alignments, 4 glyph styles, 5 HUD accents, installed Windows fonts + Bold, fitted Background Plate (color, opacity, X/Y padding, radius) |
| **Markers & Motion** | Dot/Plus/Cross markers, 1–16 frame fading Motion Trails (Solid/Dashed/Dots), velocity vectors, px/s or px/frame units |
| **Connections & Arrows** | Curvature (`-1..1`), dashed lines, dash/gap lengths, arrowheads (size, angle, position, filled/outline) |
| **Stabilization** | Opt-in 1–4 frame temporal smoothing over Labels Only, Labels + Markers, or All Graphics |
| **Track Animation** | Full Work Area or Layer In/Out analysis to **Track & Create Nulls...** or streamed CSV/JSON/JSX export; see [Tracking Guide](docs/TRACKING.md) |
| **Style Studio & Presets** | Live 6-tab core preview (`Dark`/`Mid`/`Checker` backdrop, `Trio`/`Cluster`/`Edges` sample scenes, `Draft`/`Split`/`Original` A/B wipe), Undo/Redo, 64 named presets (`Presets.json`), portable **Multi-Preset Packs**, `MyDefault.json` promotion/clearing, immutable `GlitchTrace Default` |

---

## Style Studio & Accessibility

At the top of Effect Controls, **Appearance > Open Style Studio...** opens a non-destructive, strictly monochrome (`R=G=B`), WCAG 2.2 AA accessible, resizable, DPI-aware editor that commits to AE only on **Apply**:

- **Preset Switcher bar (`[Preset ▼][‹][›][Presets…]`):** Audition Factory, My Default, Text Looks, or saved presets live with right-aligned badges, `‹`/`›` or `Alt+Left`/`Alt+Right` stepping, automatic `Custom` dirty-state sync, and undoable history.
- **Control semantics & precision:** 2–5 option choices use segmented controls; >5 options use dark dropdowns; booleans use pill switches; numbers pair custom dark sliders (default notches, `NM_CUSTOMDRAW` keyboard focus rings) with 3-decimal boxes accepting units (`px`/`%`/`x`/`s`/`deg`), comma decimals, and `Up`/`Down` stepping (`Alt` 0.1×, `Shift` 10×). Invalid inputs stay visible and block `Apply`/tab switching until corrected.
- **Interactive Split A/B Wipe & Sample Scenes:** Cycle `Compare` (`Draft` → `Split` → `Original`) via button or `\`, drag the `R=G=B` wipe handle live across edits or presets, nudge with `[` / `]` (`Shift` 15%), double-click the preview to reset to 50%, or switch `Scene: Trio / Cluster / Edges` (`M`) to check overlap and edge clamping.
- **Slider resets & Color Picker:** Double-click or **`Ctrl+Click`** any slider to reset (without disrupting double-click text selection in paired numeric edits); **`Wheel`** / **`Shift+Wheel`** scrubs coarse or single-tick fine steps; every row has an accessible **Reset** button. Color swatches open a dark **Color Picker** (2D SV spectrum, hue bar, live `HSV`, `Up`/`Down` ±1 / `Shift` ±10 RGB, `#RRGGBBAA`/`0x`/`rgb()`/`rgba()`/`0..1` float parsing, Before/After `Alt+R` revert, and OS `System…` fallback).

---

## Settings Snapshot, Defaults & Multi-Preset Packs

Exchange looks cleanly across comps, machines, or chats using **allowlisted schema-1 UTF-8 JSON** (`no local paths, keys, or secrets`; UTF-8 BOM tolerated on snapshots, `Presets.json`, and packs):

1. **Copy:** Click **Copy Current Settings** in Effect Controls or **Copy JSON** (`Ctrl+Shift+C`) in Style Studio to copy the current parameter snapshot to the Windows clipboard.
2. **Paste, Diff & Merge Look:** Click **Paste Settings** / **Paste JSON** (`Ctrl+Shift+V`), or open **JSON / Defaults…** for live categorized diff counts (`Text`, `Plate`, `Boxes`, `Markers`, `Lines`, `Motion`, `Detection`, `Tracking`), `.json` **Import / Export**, **Apply Look** (transfers visual HUD styling while keeping Detection, Tracking & Text content), or **Apply All**.
3. **Defaults Lifecycle:** In **JSON / Defaults…**, click **Set Default** to promote the validated snapshot to `%LOCALAPPDATA%\Nasaat\GlitchTrace\MyDefault.json`, **Load Default** to inspect/apply it, or **Clear Default** to remove `MyDefault.json`. Bundled `GlitchTrace Default` and AE Factory Reset always remain immutable.
4. **Portable Preset Packs:** In **Manage Presets…**, click **Export Pack…** (exports all or search-filtered custom presets to `.json`) or **Import Pack…** (UTF-8 BOM-safe; **Merge** skips identical presets and renames conflicts, or **Replace** swaps the library — both 1-click undoable with `Undo` / `Ctrl+Z`).

---

## Keyboard & Mouse Shortcuts

| Shortcut / Input | Action |
|---|---|
| Double-click / `Ctrl+Click` slider | Reset parameter to default (edit-box double-click still selects text) |
| Mouse Wheel / `Shift+Wheel` on slider | Coarse step / single-tick fine precision adjust |
| `Up`/`Down` in numeric / RGB boxes | Step value (`Alt` 0.1× fine, `Shift` 10× coarse in Studio; `Shift` ±10 in Color Picker) |
| `Enter` in numeric / hex edit | Validate and update preview immediately (stays open) |
| `Alt+Left` / `Alt+Right` | Audition previous / next preset or Text Look cleanly |
| `Ctrl+Z` / `Ctrl+Y` (`Ctrl+Shift+Z`) | Undo / Redo draft changes |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Copy / Paste schema-1 JSON snapshot anywhere in Studio |
| `Ctrl+Tab` / `Ctrl+1..6` / `Arrows` · `Home`/`End` | Switch Studio tabs or navigate segmented/backdrop groups |
| `\` · `[` / `]` · Dbl-click preview · `B` · `M` | Cycle Compare · Nudge wipe · Reset split 50% · Cycle Backdrop · Cycle Scene |
| `F1` / `?` (`? Shortcuts`) | Open Style Studio keyboard & mouse shortcut reference |
| `Ctrl+F` (Manage Presets) | Focus search filter (`[Factory]`, `[Look]`, `[Default]`, `[Saved]`) |
| `Ctrl+Enter` or `Ctrl+S` / `Esc` | Apply & close / Cancel without mutating AE (closes open dropdowns first) |
| `Ctrl+A` / Variable chips (`Edit Template`) | Select all text / insert `{index}`, `{cx}`, `{speed:1}`, `{frame}`, `{time:2}`, etc. |

---

## Install & Update

Setup targets **Windows 11 x64** (`10.0.22000+`, `After Effects 25.6 / 26.x`); manual extraction of `GlitchTrace.aex` from `Portable.zip` also supports **Windows 10 x64**. No Rust, Git, or SDK is needed to install.

1. Close After Effects and run `GlitchTrace_v4.7.5_Setup.exe` (or extract `GlitchTrace_v4.7.5_Portable.zip` and copy `GlitchTrace.aex` alongside `LICENSE` and `third-party-licenses` to `Program Files\Adobe\Common\Plug-ins\7.0\MediaCore\GlitchTrace`).
2. Setup updates `Program Files\Adobe\Common\Plug-ins\7.0\MediaCore\GlitchTrace`, retires older duplicate GlitchTrace copies, and preserves backups outside Adobe in `%ProgramData%\Nasaat\GlitchTrace\Recovery`.
3. In AE, apply **Effects > Nasaat > GlitchTrace**, set **Key Color**, toggle **Show Mask** to tune **Threshold**, then disable **Show Mask**.
4. For bug reports, click **Settings and Diagnostics > Copy Diagnostic Report** (auto-saves a fallback `.txt` if the clipboard is busy and reports AE scripting availability, active store health & duplicate `.aex` checks with redacted user paths) or run `glitchtrace-diagnostics.exe` (saves under `%LOCALAPPDATA%\GlitchTrace\Diagnostics`; zero telemetry or automatic uploads).

---

## Render and diagnostic behavior

- A small output ROI still needs the entire input for connected components, labels and connections. Empty bounds queries skip pixel work. Current and historical canvases may have different origins.
- The core reads premultiplied RGBA. For a known straight source outside AE, call `core::premultiply_straight` once. Do not convert an AE world a second time. Float HDR values can exceed alpha.
- The effect report includes depth, canvas dimensions, origin, output rectangle, preview scale, region count and timing. It retains the latest error across successful tiles. These render details are process-wide. The settings summary describes the selected instance.
- `glitchtrace-diagnostics.exe --stdout` prints a local report without writing a file. Run without options to save a report. Review paths and adapter names before sharing.

## Development and validation

Requires Rust (`1.88+` declared, CI selects `1.99.1`), Python 3.11+, Node.js (for Acorn ES3 JSX checks), and MSVC Build Tools + Inno Setup 6 (or MinGW-w64 for `tools/Build-Cross.py`). No binary screenshots are checked into Git; render an offline CPU preview PPM locally with `cargo run --example render_fixture -- target/preview.ppm`.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
python -m unittest discover -s tests -p "test_*.py"
cargo run --release --locked --example benchmark_core -- 7 > candidate.jsonl
```

Use the same benchmark command on the base tree and run `python tools/compare_benchmarks.py baseline.jsonl candidate.jsonl`. A changed output hash or region count fails the comparison. For a Linux cross-build install the Rust `x86_64-pc-windows-gnu` target and MinGW-w64 with `windres`. Run `cargo fetch --locked` once, then `python tools/Build-Cross.py` offline. Windows uses `tools/Build-Windows.ps1`.

- **Automated checks:** formatting, Clippy `-D warnings`, Rust core/Win32 GDI/HWND/WCAG/diagnostics/preset-pack tests, `tools/check_parameter_compat.py` (134 stable `Params` IDs, 83 mapped settings), `tools/release_version.py --check`, `tools/check_export_jsx.js`, `tools/check-es3.cjs` (Acorn 8.15.0 strict ES3), `tools/verify_pe.py`, `tools/check_windows_load.py`, and GitHub Actions `windows-2025` MSVC + Inno Setup 6 lifecycle validation.
- **Open gates:** Actual After Effects load/render/Undo/nine-Null crash retest, GPU (`CUDA` plan in [GPU Roadmap](docs/GPU_ROADMAP.md)), MFR, and reference visual parity remain host-unverified.
- **Documentation:** [Project State](PROJECT_STATE.md) · [Release Notes](docs/RELEASE_NOTES.md) · [Tracking Guide](docs/TRACKING.md) · [Host Checks](docs/HOST_CHECKS.md) · [Releasing](docs/RELEASING.md) · [Roadmap](docs/ROADMAP.md) · [Start Here](docs/START_HERE.md)
