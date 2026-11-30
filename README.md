# GlitchTrace

Native After Effects CPU SmartFX plugin (`Effects > Nasaat > GlitchTrace`) that detects color regions and renders HUD bounding boxes, coordinate/template readouts, center markers, motion trails, curved connections, arrows, and full-range After Effects Null animations. Made by Nasaat.

Current source is **v4.7.2** (WCAG 2.2 AA contrast & dual-contrast focus rings, cached offscreen GDI `PaintCache`, zero-allocation Split A/B wipe & preview buffers, keyboard trackbar/focus preservation, DPI-aware reflow, and explicit `WM_NCDESTROY` cleanup on top of `v4.7.1`). Core, Windows native link, PE/PiPL, LoadLibrary, and installer packaging pass; **actual After Effects execution, the prior post-Null crash retest, GPU/MFR, and reference parity remain open** (see [Host Checks](docs/HOST_CHECKS.md) and [Reference Analysis](docs/REFERENCE_ANALYSIS.md)).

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
| **Style Studio & Presets** | Live 6-tab core preview (`Dark`/`Mid`/`Checker` backdrop, `Draft`/`Split`/`Original` A/B wipe), Undo/Redo, 64 named presets (`Presets.json`), `MyDefault.json` promotion, immutable `GlitchTrace Default` |

---

## Style Studio & Accessibility

At the top of Effect Controls, **Appearance > Open Style Studio...** opens a non-destructive, strictly monochrome (`R=G=B`), WCAG 2.2 AA accessible, resizable, DPI-aware editor that commits to AE only on **Apply**:

- **Preset Switcher bar (`[Preset ▼][‹][›][Presets…]`):** Audition Factory, My Default, Text Looks, or saved presets live with right-aligned badges, `‹`/`›` or `Alt+Left`/`Alt+Right` stepping, automatic `Custom` dirty-state sync, and undoable history.
- **Control semantics & precision:** 2–5 option choices use segmented controls; >5 options use dark dropdowns; booleans use pill switches; numbers pair custom dark sliders (default notches, `NM_CUSTOMDRAW` keyboard focus rings) with 3-decimal boxes accepting units (`px`/`%`/`x`/`s`/`deg`), comma decimals, and `Up`/`Down` stepping (`Alt` 0.1×, `Shift` 10×). Invalid inputs stay visible and block `Apply`/tab switching until corrected.
- **Interactive Split A/B Wipe:** Cycle `Compare` (`Draft` → `Split` → `Original`) via button or `\`, drag the `R=G=B` wipe handle live across edits or presets, nudge with `[` / `]` (`Shift` 15%), or double-click the preview to reset to 50%.
- **Slider resets & Color Picker:** Double-click or **`Ctrl+Click`** any slider to reset (without disrupting double-click text selection in paired numeric edits); **`Wheel`** / **`Shift+Wheel`** scrubs coarse or single-tick fine steps; every row has an accessible **Reset** button. Color swatches open a dark **Color Picker** (2D SV spectrum, hue bar, live `HSV`, `Up`/`Down` ±1 / `Shift` ±10 RGB, `#RRGGBBAA`/`0x`/`rgb()`/`rgba()`/`0..1` float parsing, Before/After `Alt+R` revert, and OS `System…` fallback).

---

## Settings Snapshot Copy / Paste & Defaults Workflow

Exchange looks cleanly across comps, machines, or chats using **allowlisted schema-1 UTF-8 JSON** (`no local paths, keys, or secrets`; UTF-8 BOM tolerated on JSON snapshots and `Presets.json`):

1. **Copy:** Click **Copy Current Settings** in Effect Controls or **Copy JSON** inside Style Studio to copy the current parameter snapshot to the Windows clipboard.
2. **Paste & Preview:** Click **Paste Settings** in Effect Controls or **Paste JSON** in Style Studio to parse and preview immediately (or open **JSON / Defaults…** automatically with live error diagnostics if clipboard JSON is invalid or malformed).
3. **Edit, Save & Promote Default:** Open **JSON / Defaults…** (or **Manage Presets > JSON…**) for live schema-1 diff counts, `.json` file **Import / Export**, **Save Preset** (`%LOCALAPPDATA%\Nasaat\GlitchTrace\Presets.json`), and **Set My Default** (`%LOCALAPPDATA%\Nasaat\GlitchTrace\MyDefault.json`). Bundled `GlitchTrace Default` and AE Factory Reset always remain immutable.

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
| `Ctrl+Tab` / `Ctrl+1..6` / `Left`/`Right` | Cycle Style Studio tabs or step segmented/backdrop groups |
| `\` · `[` / `]` · Dbl-click preview | Cycle `Draft` → `Split` → `Original` · Nudge wipe · Reset split to 50% |
| `Ctrl+F` (Manage Presets) | Focus search filter (`[Factory]`, `[Look]`, `[Default]`, `[Saved]`) |
| `Ctrl+Enter` or `Ctrl+S` / `Esc` | Apply & close / Cancel without mutating AE (closes open dropdowns first) |
| `Ctrl+A` / Variable chips (`Edit Template`) | Select all text / insert `{index}`, `{cx}`, `{speed:1}`, `{frame}`, `{time:2}`, etc. |

---

## Install & Update

Targets **Windows 10/11 x64** (`After Effects 25.6 / 26.x`). No Rust, Git, or SDK is needed to install.

1. Close After Effects and run `GlitchTrace_v4.7.2_Setup.exe` (or extract `GlitchTrace_v4.7.2_Portable.zip` and run its setup).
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

- **Automated checks:** formatting, Clippy `-D warnings`, Rust core/Win32 GDI/HWND/WCAG/concurrency tests, `tools/check_parameter_compat.py` (134 stable `Params` IDs, 83 mapped settings), `tools/release_version.py --check`, `tools/check_export_jsx.js`, `tools/check-es3.cjs` (Acorn 8.15.0 strict ES3), `tools/verify_pe.py`, `tools/check_windows_load.py`, and GitHub Actions `windows-2025` MSVC + Inno Setup 6 lifecycle validation.
- **Open gates:** Actual After Effects load/render/Undo/nine-Null crash retest, GPU (`CUDA` plan in [GPU Roadmap](docs/GPU_ROADMAP.md)), MFR, and reference visual parity remain host-unverified.
- **Documentation:** [Project State](PROJECT_STATE.md) · [Release Notes](docs/RELEASE_NOTES.md) · [Tracking Guide](docs/TRACKING.md) · [Host Checks](docs/HOST_CHECKS.md) · [Releasing](docs/RELEASING.md) · [Roadmap](docs/ROADMAP.md) · [Start Here](docs/START_HERE.md)
