# GlitchTrace v4.8 (4.8.0)

Six read-only Motion presets, scanline component tracing, indexed temporal association, sparse graphics coverage and bounded UHD band dispatch. [Preset guide and benchmark instructions](MOTION_48.md). Existing settings, parameter IDs, installer identity and factory defaults are retained. The standalone build is unsigned. Windows installation, AE rendering and post-Null crash acceptance remain open.

## Previous v4.7.5

- **Documentation, Badges & Test Isolation (`README.md`, `tests/presets.rs`):** Added CI/version/platform/license badges, refined `README.md` feature/snapshot/shortcut tables, clarified Inno Setup **Windows 11 x64** (`MinVersion=10.0.22000`) vs manual `Portable.zip` `.aex` (**Windows 10/11 x64**) targets, documented offline preview rendering (`examples/render_fixture.rs`), and updated `tests/presets.rs` BOM roundtrip test to use the atomic `temp()` directory helper.
- **Compatibility:** Preserved all 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId`. Previously issued `v4.6`–`v4.7.4` artifacts remain immutable.

Close AE and run `GlitchTrace_v4.7.5_Setup.exe` over the previous version. Actual Windows/AE execution and the reported post-create crash retest remain open; GPU/MFR/reference acceptance remain staged. Made by Nasaat.

## Previous v4.7.4

- **Nested Snapshot & Tab-Switch Edge Fixes (`src/win_presets.rs`, `src/win_snapshot.rs`, `src/win_style.rs`):** Synchronized **Manage Presets** (`Editor`/`Store` + `MyDefault` badges) when saving presets or changing `MyDefault.json` inside nested **Settings Snapshot** dialogs so subsequent preset edits never hit stale optimistic-lock errors; updated `Ctrl+Tab` / tab switches after unblurred inline numeric edits to schedule a fresh preview and exit `Original` compare mode automatically.
- **Strict PE `PiPL -> 16000` Hierarchy Verification & Docs (`tools/verify_pe.py`, `README.md`):** Enforced exact `PiPL -> 16000` Windows PE resource ordering (rejecting inverted `16000 -> PiPL` layouts) in `tools/verify_pe.py`, and clarified manual `GlitchTrace_v4.7.4_Portable.zip` extraction vs `GlitchTrace_v4.7.4_Setup.exe` in `README.md`.
- **Compatibility:** Preserved all 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId`. Previously issued `v4.6`–`v4.7.3` artifacts remain immutable.

Close AE and run `GlitchTrace_v4.7.4_Setup.exe` over the previous version. Actual Windows/AE execution and the reported post-create crash retest remain open; GPU/MFR/reference acceptance remain staged. Made by Nasaat.

## Previous v4.7.3

- **Non-Destructive Snapshot Merge, Live Categorized Diff & Default Clearing (`src/style_editor.rs`, `src/win_snapshot.rs`, `src/win_style.rs`, `src/win_presets.rs`):** Added categorized live diff reporting (`Text`, `Plate`, `Boxes`, `Markers`, `Lines`, `Motion`, `Detection`, `Tracking`) in **Settings Snapshot**, added **Apply Look** (`merge_appearance_look`) to transfer visual styling across tabs while preserving Detection, Stabilization, Tracking/Export, and active Custom/Template text, and added **Clear Default** (`MyDefault.json`) alongside **Set Default** / **Load Default** with live file-presence states.
- **Portable Multi-Preset Packs (`src/preset_library.rs`, `src/dialog_template.rs`, `src/win_presets.rs`):** Added **Export Pack…** (exports all or search-filtered saved presets as schema-1 `.json` packs via verified atomic writes), **Import Pack…** (supports UTF-8 BOMs, Merge with identical-skip & collision renaming vs Replace, and 1-click **Undo**), and **Apply Look** directly inside **Manage Presets**.
- **Style Studio Sample Scenes & Shortcut Ergonomics (`src/style_editor.rs`, `src/win_style.rs`):** Added **Scene** switcher (`Trio` / `Cluster` / `Edges`, shortcut `M`) to test label overlap, arrows, and edge clamping live, `B` backdrop cycling, `Ctrl+Shift+C` / `Ctrl+Shift+V` JSON snapshot hotkeys anywhere, APG `Home`/`End` navigation on tabs/segments, and a themed dark **`? Shortcuts`** dialog (`F1` / `?`).
- **Sanitized Diagnostics & Host Hardening (`src/diagnostics.rs`, `src/host.rs`, `src/bin/glitchtrace-diagnostics.rs`):** Unified sanitized diagnostics with Windows username/profile path redaction, `MyDefault.json`/`Presets.json` store health checks, active `.aex` duplicate scanning across MediaCore & After Effects folders, AE scripting availability + non-secret instance profile in **Copy Diagnostic Report**, automatic fallback `.txt` save when clipboard is busy, system DPI reporting in `glitchtrace-diagnostics.exe`, and zero-denominator downsample & optional owner HWND hardening in `src/host.rs`.
- **Compatibility:** Preserved all 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId`. Previously issued `v4.6`–`v4.7.2` artifacts remain immutable.

Close AE and run `GlitchTrace_v4.7.3_Setup.exe` over the previous version. Actual Windows/AE execution and the reported post-create crash retest remain open; GPU/MFR/reference acceptance remain staged. Made by Nasaat.

## Previous v4.7.2

- **Performance & GDI / Buffer Lifecycle (`src/win_theme.rs`, `src/style_editor.rs`, `src/win_style.rs`, `src/win_color.rs`, `src/win_snapshot.rs`, `src/win_text.rs`):** Added reusable `PaintCache` offscreen GDI backbuffers, cached `IDC_SIZEWE` cursor (`sizewe_cursor`), zero-allocation `composite_split_preview_into` and reused preview pixel buffers (`Draft`/`Original` skip 1 MB clones; drag skips unchanged percentage text updates), precomputed pure-hue SV gradient rendering in Color Picker, and explicit `WM_NCDESTROY` `GWLP_USERDATA` cleanup across all modal dialogs.
- **WCAG 2.2 AA Contrast, Focus & Reflow (`src/win_theme.rs`, `src/win_style.rs`, `src/win_presets.rs`, `src/host.rs`):** Enforced >= 4.5:1 text contrast across all accent hover/pressed/muted states (`ACCENT_HOVER`, `TEXT_MUTED`) and >= 3.0:1 non-text control borders (`EDIT_BORDER`, `TRACK_BORDER`, `TAB_HOVER_BORDER`); upgraded `draw_focus_ring` to a dual-contrast 2px perimeter (`#F0F0F0` + `#121212`); added trackbar keyboard focus rings (`CDDS_POSTPAINT` + `WM_QUERYUISTATE`), live accessible UIA names on switches/swatches/reset buttons, preserved focus across tab/undo/reset rebuilds, restricted numeric `Up`/`Down` interception to numeric boxes so Color Hex fields keep cursor navigation, focused invalid fields on `Apply` errors, added DPI-scaled `WM_GETMINMAXINFO` / `WM_DPICHANGED` font refresh / non-clipping `WM_MEASUREITEM` rows, OS double-click split timing, `Ctrl+Enter`/`Ctrl+S` quick-apply in Manage Presets, and explicit AE owner HWND in `Params::ManagePresets`.
- **Compatibility & Docs:** Preserved all 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId`; updated `README.md` with clear snapshot copy/paste & promotion workflow. Previously issued `v4.6` / `v4.6.1` / `v4.6.2` / `v4.7` / `v4.7.1` artifacts remain immutable.

Close AE and run `GlitchTrace_v4.7.2_Setup.exe` over the previous version. Actual Windows/AE execution and the reported post-create crash retest remain open; GPU/MFR/reference acceptance remain staged. Made by Nasaat.

## Previous v4.7.1

- **Interactive Split A/B Preview Wipe:** Replaced binary `\` Before/After Compare toggle with a 3-mode cycler (`Draft` -> `Split` -> `Original` with synced button state), draggable crisp `R=G=B` `#F0F0F0`/`#121212` split divider & center grip pill, `ORIG` / `DRAFT` viewport tags, `[` / `]` keyboard nudge (`Shift` for 15% steps), double-click 50% reset, `IDC_SIZEWE` hover cursor, and cached original snapshots that stay split live as you adjust sliders or switch presets.
- **Precision Numeric Stepping & Validation Integrity:** Fixed `EN_KILLFOCUS` so invalid or out-of-range typed numbers stay visible and preserve `EM_GETMODIFY` instead of silently reverting before `Apply`; added `Up`/`Down` arrow stepping in Studio numeric fields (`Alt` 0.1× fine, `Shift` 10× coarse) and `ID_R`/`ID_G`/`ID_B` fields (`±1`, `Shift ±10`) in Color Picker; accepted unit suffixes (`px`/`%`/`x`/`s`/`deg`) and comma decimals (`1,25x`) plus `#RRGGBBAA` / `0xRRGGBBAA` hex tokens.
- **Workflow Accelerators & BOM Hardening:** Added `Alt+Left`/`Alt+Right` quick preset auditioning (`WM_SYSKEYDOWN`-aware), `Ctrl+Tab`/`Ctrl+Shift+Tab` tab cycling, `Presets.json` UTF-8 BOM tolerance (`preset_library::Store::open`), and native dark tooltip coverage on Color Picker controls.
- **Compatibility:** Preserved all 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId`. Previously issued `v4.6` / `v4.6.1` / `v4.6.2` / `v4.7` artifacts remain immutable.

Close AE and run `GlitchTrace_v4.7.1_Setup.exe` over the previous version. Actual Windows/AE execution and the reported post-create crash retest remain open; GPU/MFR/reference acceptance remain staged. Made by Nasaat.

## Previous v4.7

- **In-Studio Preset Switcher & Quick Text Looks Bar:** Added a compact `[Preset ▼][‹][›][Presets…]` bar in Style Studio with owner-draw right-aligned badges (`Factory`, `Default`, `Look`, `Saved`, `Custom (N)`), instant single-click prev/next auditioning, non-destructive `TextLook` layering (keeps detection, boxes, markers, lines, and custom text intact), `HistoryStack` undo recording, and an always-synced `Custom` indicator whenever edits diverge.
- **Power-User Keyboard Navigation & Slider Accelerators:** Switched native Win32 dialogs (`Style Studio`, `Manage Presets`, `Color Picker`, `Settings Snapshot`, `Edit Text/Template`) to custom modal message routing (`run_modal_dialog`) supporting `Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` undo/redo, `Ctrl+1..6` tab switching, `\` Before/After Compare toggle, `Ctrl+Enter` / `Ctrl+S` Apply anywhere, `Esc` dropdown-safe cancellation, `Left`/`Right` WAI-ARIA arrow navigation on tabs/segmented controls/backdrops, `Ctrl+F` search focus in Manage Presets, `Enter` in Snapshot preset name saving instead of closing, **`Ctrl+Click` slider reset**, drag-isolated double-click detection, and natural **`Mouse Wheel` + `Shift+Wheel` single-tick fine precision** without clobbering out-of-rail extended values.
- **Settings Precision, Color Inputs & High-DPI Layout Hardening:** Fixed Style Studio numeric commits using `EM_GETMODIFY` so untouched sub-0.01 values (e.g. `0.125`, `0.015`) retain 3-decimal precision without truncation or phantom undo records; normalized `-0` to `0` and validated explicit per-control bounds (`field_bounds`); added live `HSV` readout, CSS `rgb(...)` / `rgba(...)` / `0xRRGGBB` / `0..1` float triplet parsing, and `Alt+R` / `Ctrl+R` revert in Color Picker; stripped UTF-8 BOMs in `Preset::from_json` and added live schema-1 diff count validation in Snapshot; made Style Studio resizable/maximizable (`WM_GETMINMAXINFO`, `WM_DPICHANGED`, `WM_SIZE`) and DPI/work-area clamped with DPI-measured pill badges and list row heights.
- **Compatibility:** Preserved all 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId`. Previously issued v4.6 / v4.6.1 / v4.6.2 artifacts remain immutable.

Close AE and run `GlitchTrace_v4.7_Setup.exe` over the previous version. Actual Windows/AE execution and the reported post-create crash retest remain open; GPU/MFR/reference acceptance remain staged. Made by Nasaat.

## Previous v4.6.2

- **Strict R=G=B Dark Monochrome Win32 UI:** Eliminated all blue/slate tints from Win32 neutral surfaces, borders, text, and preview backdrops across Style Studio, Manage Presets, Edit Text/Template, Progress, Color Picker, and Snapshot dialogs; enabled `DarkMode_CFD`/`DarkMode_Explorer` control themes and owner-draw dark dropdowns/listboxes/progress bars.
- **Control Semantics & Ergonomics:** Replaced 2–5 option dropdowns in Style Studio with horizontal segmented controls (`Alignment`, `Glyph style`, `Accent`, `Shape`, `Trail style`, `Motion window`, `Speed units`), kept dropdowns for >5 option lists (`Label content`, `Position`), converted toggles to dark pill switches, added unit badges, and exposed `Arrow angle` and `Filled arrows` on the Lines tab.
- **Double-Click Slider Reset & Inline Edit UX:** Added `WM_LBUTTONDBLCLK` and double-click-radius reset on every Style Studio slider (with tooltip hint, default-position notch, accessible per-row `R` reset button, stale `WM_LBUTTONUP`/timer race suppression, and preserved double-click number selection inside paired edit inputs). Fixed `Enter` inside inline numeric/hex edits so it commits & previews without closing the dialog (`Ctrl+Enter` applies & closes; `Ctrl+A` selects all).
- **Themed Color Picker & Snapshot JSON Workflows:** Replaced OS white `ChooseColorW` as primary picker with a dark `R=G=B` Color Picker (2D SV spectrum, hue bar, Before/After revert, inline Hex/RGB inputs, quick swatches, plus optional OS `System…` fallback). Added **Copy JSON**, **Paste JSON**, **JSON / Defaults…** modal (selectable fallback, `.json` import/export, **Save Preset**, **Set/Load My Default**), **Undo/Redo**, **Compare** original toggle, **Dark/Mid/Checker** preview backdrops, and **Pixel 5×7** font reset in Style Studio; added Search filter, `Set Default`, and `JSON…` to Manage Presets; added variable insert chips, live sample preview, and inline validation banner to `Edit Template` / `Edit Text`.
- **Compatibility:** Preserved all 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId`. Previously issued v4.6 GNU binaries remain immutable.

Close AE and run `GlitchTrace_v4.6.2_Setup.exe` over the previous version. Actual Windows/AE execution and the reported post-create crash retest remain open; GPU/MFR/reference acceptance remain staged. Made by Nasaat.

## Previous v4.6.1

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
