# GlitchTrace

Native After Effects CPU SmartFX plugin (`Effects > Nasaat > GlitchTrace`) that detects color regions and renders HUD bounding boxes, coordinate/template readouts, center markers, motion trails, curved connections, arrows, and full-range After Effects Null animations. Made by Nasaat.

Current source is **v4.6.2** (Style Studio UX overhaul, pure `R=G=B` dark monochrome dialogs, double-click slider resets, themed Color Picker, snapshot JSON workflows). Core, Windows native link, PE/PiPL, LoadLibrary, and installer packaging pass; **actual After Effects execution, the prior post-Null crash retest, GPU/MFR, and reference parity remain open** (see [Host Checks](docs/HOST_CHECKS.md) and [Reference Analysis](docs/REFERENCE_ANALYSIS.md)).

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
| **Style Studio & Presets** | Live 6-tab core preview (`Dark`/`Mid`/`Checker` backdrop, `Compare` toggle), Undo/Redo, 64 named presets (`Presets.json`), `MyDefault.json` promotion, immutable `GlitchTrace Default` |

---

## Style Studio, Snapshots & Shortcuts

At the top of Effect Controls, **Appearance > Open Style Studio...** opens a non-destructive dark monochrome (`R=G=B`) editor that commits changes only on **Apply**:

- **Control semantics:** 2–5 option choices use horizontal segmented controls; >5 option lists use dark-themed dropdowns; booleans use pill switches; continuous numbers pair custom dark sliders (with a default-position notch) and extended-range exact numeric inputs with units.
- **Double-click slider reset:** Double-click any slider track or thumb to restore its factory default without affecting double-click text selection in the paired numeric box; every control also exposes a keyboard/pointer **Reset** button (`R`), **Reset Page**, and **Reset Look**.
- **Color editing:** Clickable swatch + inline editable `#RRGGBB` / `R,G,B` field + per-row Reset + themed dark **Color Picker** (2D SV spectrum, hue bar, Before/After revert, quick swatches, and optional OS `System…` fallback).
- **JSON Snapshots & Defaults:** **Copy JSON** and **Paste JSON** exchange allowlisted schema-1 snapshots (`no paths or secrets`). **JSON / Defaults…** opens a selectable/editable JSON fallback modal with `.json` import/export, **Save Preset**, and **Set My Default** (`%LOCALAPPDATA%\Nasaat\GlitchTrace\MyDefault.json`).
- **Manage Presets:** Filterable list (`[Factory]`, `[Look]`, `[Default]`, `[Saved]` badges), 16-step Undo, **Set Default**, and JSON fallback under `%LOCALAPPDATA%\Nasaat\GlitchTrace\Presets.json`.

| Input | Action |
|---|---|
| Double-click slider track/thumb | Reset parameter to default |
| `Enter` in numeric / hex edit | Validate and update preview immediately (stays open) |
| `Ctrl+A` in any text/numeric field | Select all text |
| `Ctrl+Enter` / `Esc` | Apply & close / Cancel without mutating AE |
| Variable chips (Edit Template) | Insert `{index}`, `{x}`, `{y}`, `{cx}`, `{cy}`, `{width}`, `{height}`, `{area}`, `{speed:1}`, `{vx:1}`, `{vy:1}`, `{frame}`, `{time:2}` at cursor with live preview |

---

## Install & Update

Targets **Windows 10/11 x64** (`After Effects 25.6 / 26.x`). No Rust, Git, or SDK is needed to install.

1. Close After Effects and run `GlitchTrace_v4.6.2_Setup.exe` (or extract `GlitchTrace_v4.6.2_Portable.zip` and run its setup).
2. Setup updates `Program Files\Adobe\Common\Plug-ins\7.0\MediaCore\GlitchTrace`, retires older duplicate GlitchTrace copies, and preserves backups outside Adobe in `%ProgramData%\Nasaat\GlitchTrace\Recovery`.
3. In AE, apply **Effects > Nasaat > GlitchTrace**, set **Key Color**, toggle **Show Mask** to tune **Threshold**, then disable **Show Mask**.
4. For bug reports, click **Settings and Diagnostics > Copy Diagnostic Report** or run `glitchtrace-diagnostics.exe` (saves under `%LOCALAPPDATA%\GlitchTrace\Diagnostics`; zero telemetry or automatic uploads).

---

## Development & Verified Checks

Requires Rust (`1.88+`, locked `1.99.1`), Python 3.11+, Node.js (for Acorn ES3 JSX checks), and MSVC Build Tools + Inno Setup 6 (or MinGW-w64 for `tools/Build-Cross.py`).

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

- **Automated checks:** formatting, Clippy `-D warnings`, Rust core/Win32 GDI/HWND/concurrency tests, `tools/check_parameter_compat.py` (134 stable `Params` IDs, 83 mapped settings), `tools/release_version.py --check`, `tools/check_export_jsx.js`, `tools/check-es3.cjs` (Acorn 8.15.0 strict ES3), `tools/verify_pe.py`, `tools/check_windows_load.py`, and GitHub Actions `windows-2025` MSVC + Inno Setup 6 lifecycle validation.
- **Open gates:** Actual After Effects load/render/Undo/nine-Null crash retest, GPU (`CUDA` plan in [GPU Roadmap](docs/GPU_ROADMAP.md)), MFR, and reference visual parity remain host-unverified.
- **Documentation:** [Project State](PROJECT_STATE.md) · [Release Notes](docs/RELEASE_NOTES.md) · [Tracking Guide](docs/TRACKING.md) · [Host Checks](docs/HOST_CHECKS.md) · [Releasing](docs/RELEASING.md) · [Roadmap](docs/ROADMAP.md) · [Start Here](docs/START_HERE.md)
