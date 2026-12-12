# GlitchTrace project state

## 2026-12-12 · Astra R3 integrated & Windows x64 MSVC verified (v4.8.0)

The supplied W31 snapshot (`0687382` base, archive SHA-256 `9385faec309036d4110a885adcfea29b4f5dd406c0c2062657d0723451323a61`) advances version cleanly to `4.8.0` (`v4.8`, package prefix `GlitchTrace_v4.8`, Windows `4.8.0.0`, PiPL `4.8.0 Release build 0`). The 134 released parameter identities, 83 mapped settings, factory preset, Inno `AppId`, and all previously issued assets (`v4.6`–`v4.7.5`, `v4.7.5-astra-r1`, `v4.7.5-astra-r2`) remain intact. R3 adds six read-only commercial Motion presets (`assets/commercial-motion.json` + semantic dark-theme badges with zero left accent bars), indexed temporal matching, scanline 8-neighbor component tracing, sparse row-span coverage, and balanced UHD AVX2 work distribution. See [motion and CPU checks](docs/MOTION_48.md) and [validation data](docs/validation/astra-r3/).

Native Windows x64 MSVC (`rustc 1.100.1`, Intel Core i9-14900KF) verification passed: **213/213 Rust tests** (+1 opt-in 4K pixel I/O release benchmark `pixels::bench::full_frame_io` passed; 62 unit + 151 integration across 26 non-empty suites), release `--test blur` (3/3) & `--test round3` (4/4), `cargo fmt --all -- --check`, `rustfmt --edition 2024 --check installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings` (0 warnings), `tools/release_version.py --check`, 134-param compat check, 7/7 Python tests (`test_build_checks.py` + `test_handoff_pack.py`), 20 JSX Node contracts + Acorn 8.15.0 ES3 (7 self-tests + 5 payloads), release MSVC `GlitchTrace.aex` (`2,067,968` bytes) + `verify_pe.py --version 4.8.0` + `check_windows_load.py` (`LoadLibraryW`/`FreeLibrary`), `glitchtrace-diagnostics.exe --help`, `collect_licenses.py` (91 locked crates), exact `render_fixture` PPM SHA-256 (`7c98ec64400a99dc9aa3fbd9111aca65252602a666768ebd33efe21eb436be4a`), and 3-round alternating paired R2→R3 `tools/benchmark_uhd.py` (12/12 mask hashes, region counts, and output hashes 100% bit-exact: `4k_temporal_echo` association `5.963 -> 0.522 ms` `11.43x` / full render `36.239 -> 30.887 ms` `1.17x`, `4k_edge_trace` detect `26.595 -> 7.256 ms` `3.67x` / render `69.176 -> 39.480 ms` `1.75x`, `6k_temporal_echo` association `5.939 -> 0.541 ms` `10.99x` / render `73.846 -> 67.609 ms` `1.09x`, `6k_edge_trace` detect `67.851 -> 19.152 ms` `3.54x` / render `180.544 -> 102.743 ms` `1.76x`, `odd_mixed_blur8` render `1.60x`, `odd_mixed` render `1.54x`). Native MSVC artifacts staged into `D:\YandexDisk\GitHub\Glitch_Trace\v4.8.0\`.

Next action is native host acceptance with a disposable AE project ([docs/HOST_CHECKS.md](docs/HOST_CHECKS.md)), starting with the previously reported post-Null crash. Check preset application, project reload, cancellation and repeated unload. No live After Effects execution is claimed. Ready for the next session. Owner none.

## 2026-12-12 · Astra R2 integrated & Windows x64 MSVC verified (on v4.7.5)

The supplied R2 archive (`cb9a974` base) has SHA-256 `e305e5bafd3efe374c7ab6eab99b5cdf0ba79fe136a6ae19accba16f18a0743f`. Release numbering (`4.7.5`), installer identity, 134 parameter identities, 83 settings and factory JSON remain unchanged, and issued `v4.6`–`v4.7.5` plus `v4.7.5-astra-r1` assets remain immutable. [The Round 2 report](ASTRA_CHANGES_R2.md) records the source recovery, exact pixel contract, performance, reproducible checks and open host gates.

SmartFX, legacy, sampling and tracking now initialize only visible pixels and transparent margins (`pixels::read_canvas`). Decoded storage stays local to a single command (zero globals/TLS/host caches, nothing new for `GlobalSetdown`). The new x86-64 SSE2 and runtime-gated AVX2 conversions preserve exact integer ties-away rounding and float bits. Runtime AVX2 masks use ordered taps and bounded tile scratch. Graphics coverage initializes occupied rows on demand.

Native Windows x64 MSVC (`rustc 1.100.1`, i9-14900KF) verification passed: **209/209 Rust tests** (+1 opt-in 4K I/O microbenchmark passed separately; 62 unit + 147 integration across 25 non-empty suites, preserving the Windows x64 `ProgramW6432` fix in `tests/diagnostics_cli.rs`), release `--lib` and `--test blur`, `cargo fmt`, `rustfmt installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings`, release MSVC `.aex` link + `verify_pe.py --version 4.7.5` + `check_windows_load.py` (`LoadLibraryW`/`FreeLibrary`), 7/7 Python build/handoff checks, 134-param compat check, 20 JSX Node contracts + Acorn 8.15.0 ES3, exact `render_fixture` PPM SHA-256 (`7c98ec64400a99dc9aa3fbd9111aca65252602a666768ebd33efe21eb436be4a`), 4K pixel SIMD + preclear microbenchmark (Argb8 encode `5.23x`, Argb16 encode `5.03x`, preclear elimination `1.77x`–`2.08x`, bit-exact hashes), and 6-round alternating paired R1→R2 `benchmark_core -- 7 --extended` (all 8 mask + output hashes and region counts bit-exact: `1080p_sparse` `1.06x`/`1.06x`, `1080p_blur8` `2.87x`/`1.51x`, `4k_sparse` `1.18x`/`1.09x`, `4k_blur8` `3.36x` mask / `1.51x` render, `odd_mixed` `1.37x`/`1.00x`, `odd_mixed_blur8` `2.71x`/`1.24x`, `edge_mixed_blur24` `1.76x`/`1.24x`, `edge_mixed_blur100` `2.05x`/`1.72x`).

**Next action** — Run the [host acceptance matrix](docs/HOST_CHECKS.md) on a disposable Windows After Effects project (AE 25.6 / 26.x / 27.x), starting with the unresolved nine-Null crash, cancellation, and repeated unload/reload. No live After Effects execution is claimed. Assign a fresh version number before publishing a formal user release. No active owner. Ready for the next session.

## 2026-12-12 · Astra R1 integrated & Windows x64 MSVC verified (on v4.7.5)

The supplied 191-file archive (`575f1f4`) is the base. This integration preserves release numbering (`4.7.5`), installer identity, 134 parameter identities, 83 settings and factory JSON unchanged. Issued `v4.6`–`v4.7.5` assets remain immutable. See [ASTRA_CHANGES.md](ASTRA_CHANGES.md) for the audit, performance data, reproducible commands and unresolved risks.

R1 updates SmartFX checkouts, typed arbitrary stream serialization (`src/host/arbitrary.rs`, `src/host_value.rs`), native pixel access (`src/pixels.rs`), caller-thread cancellation, SSE/Rayon CPU mask processing (`src/core/mask.rs`), in-place owned-buffer render reuse, and standalone diagnostics (`src/bin/glitchtrace-diagnostics.rs`). Integration fixed `tests/diagnostics_cli.rs` on Windows x64 by removing inherited `ProgramW6432`/`APPDATA` so `CreateProcessW` does not overwrite `ProgramFiles` in child test runs.

Native Windows x64 MSVC (`rustc 1.100.1`) verification passed: **197/197 Rust tests** (51 unit including 7 synthetic Windows SDK SmartFX/Arbitrary/PreRender/SmartRender tests and Win32 HWND/GDI tests + 146 integration), `cargo fmt`, `rustfmt installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings`, release MSVC `.aex` link + `verify_pe.py --version 4.7.5` + `check_windows_load.py` (`LoadLibraryW`/`FreeLibrary`), `collect_licenses.py` (91 locked deps), 6/6 Python build/handoff checks, 134-param compat check, 20 JSX Node contracts + Acorn 8.15.0 ES3, exact `render_fixture` PPM SHA-256 (`7c98ec64400a99dc9aa3fbd9111aca65252602a666768ebd33efe21eb436be4a`), and paired Windows MSVC `benchmark_core -- 7` (all 4 output hashes unchanged: 1080p sparse `2.35x` mask / `1.24x` render, 1080p blur 8 `2.30x` / `1.57x`, 4K sparse `2.88x` / `1.26x`, 4K blur 8 `2.34x` / `1.64x`).

**Next action** — Retest the post-nine-Null crash in a disposable Windows AE 25.6 project, then run the saved-project and 25.6/26.x/27.x [acceptance matrix](docs/HOST_CHECKS.md). No live After Effects execution is claimed. Assign a fresh version number before publishing a formal user release. Session ready for handback. No active owner.

## v4.7.5 Wave 5 (README Polish, OS-Target Accuracy & Test Hygiene) — 2026-11-30 (Antigravity)

Compatible Wave 5 final documentation, badge, OS-target accuracy, and test-isolation polish building cleanly on `v4.7.4` (`645e0a6`, CI run `46348486621`).
Version advances cleanly to `4.7.5` (`v4.7.5`, package prefix `GlitchTrace_v4.7.5`, Windows `4.7.5.0`, PiPL `4.7.5 Release build 0`); all previously issued `v4.6`, `v4.6.1`, `v4.6.2`, `v4.7`, `v4.7.1`, `v4.7.2`, `v4.7.3`, and `v4.7.4` artifacts remain immutable. All 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId` remain unchanged.

### Wave 5 upgrades
- **Documentation, Badges & OS-Target Accuracy (`README.md`, `docs/RELEASE_NOTES.md`, `docs/INSTALL-NOTICE.txt`):**
  added CI/version/platform/host/license badges to `README.md`, clarified Inno Setup **Windows 11 x64** (`MinVersion=10.0.22000`) vs manual `Portable.zip` `.aex` (**Windows 10/11 x64**) with bundled `LICENSE` + `third-party-licenses`, refined `README.md` intro prose, and documented offline CPU preview rendering (`cargo run --example render_fixture -- target/preview.ppm`).
- **Test Isolation (`tests/presets.rs`):**
  replaced process-ID static temp directory (`gt_wave2_presets_<pid>`) in `utf8_bom_snapshot_and_four_state_promote_to_default_roundtrip` with the module's atomic `temp()` helper (`AtomicU64` + `AlreadyExists` retry) and strict cleanup.

### Checks & open host gates
- Local Windows x64 (`1.99.1-x86_64-pc-windows-gnu` + WinLibs MinGW-w64): **159 Rust tests** (27 unit + 132 integration across 23 non-empty suites), `cargo fmt --all -- --check`, `rustfmt --edition 2024 --check installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings`, `tools/release_version.py --check`, `tools/check_parameter_compat.py`, 3 `tests/test_handoff_pack.py` checks, `cargo run --example render_fixture -- target/preview.ppm`, 20 generated-JSX Node contracts (`docs/validation/v4.7.5-jsx-contract.json`), Acorn 8.15.0 ES3 validation (`docs/validation/v4.7.5-es3.json`), release DLL link (`glitchtrace.dll` 3,366,661 bytes, SHA-256 `75779dbcf1ddd0426bf8eb85d29e8e6b2290d1d37e963bce4f294e2ba4123127`; `glitchtrace-diagnostics.exe` 1,838,631 bytes, SHA-256 `5f524a02ba9d45877c8800374d1029faff56b371c7acbef3ef7197aed57e12e3`), `tools/verify_pe.py --version 4.7.5`, and `tools/check_windows_load.py` passed.
- Remote Windows CI validation (`windows-2025` MSVC + Inno Setup 6) & `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.5` sync: passed (`46349231279` on commit `dce4a9ef3650ad50734d1e9635408753f3072b06`, 3m41s, `https://github.com/NasaatR/Glitch_Trace/actions/runs/46349231279`).
- Synced & locally re-verified `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.5`:
  - `GlitchTrace_v4.7.5_Setup.exe`: SHA-256 `398c3c4efd3bdcf9ed46478e08b9bae5381a5e43e630219334993ec5aaa2e2ce` (2,866,181 bytes)
  - `GlitchTrace_v4.7.5_Portable.zip`: SHA-256 `14ba9add54053006dd0d8c66313e478a662e668d6aa38a3ba5d354ea8b16b1f0` (1,445,780 bytes)
  - MSVC `GlitchTrace.aex`: SHA-256 `3764bae7fbeca89d780250a011f02af2090e8774c50c7fd5968c6d606b07af29` (1,614,848 bytes; local `verify_pe.py --version 4.7.5` and `check_windows_load.py` passed)
  - `glitchtrace-diagnostics.exe`: SHA-256 `725c090e43e35adb83cad013202b54b882fdf5d067a009a357f832fc0d35738e` (601,088 bytes)
- Actual After Effects execution, nine-Null crash retest, GPU/MFR, and reference parity remain OPEN.

## v4.7.4 Wave 5 (Final Polish, Zero-Warning Lint/Build & Release Lock) — 2026-11-30 (Antigravity)

Compatible Wave 5 final polish, edge-bug fixes, strict PE resource hierarchy lock, and documentation sync building cleanly on `v4.7.3` (`9ad2c86`, CI run `46345626387`).
Version advances cleanly to `4.7.4` (`v4.7.4`, package prefix `GlitchTrace_v4.7.4`, Windows `4.7.4.0`, PiPL `4.7.4 Release build 0`); all previously issued `v4.6`, `v4.6.1`, `v4.6.2`, `v4.7`, `v4.7.1`, `v4.7.2`, and `v4.7.3` artifacts remain immutable. All 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId` remain unchanged.

### Wave 5 upgrades
- **Nested Snapshot & Tab-Switch Edge Fixes (`src/win_presets.rs`, `src/win_snapshot.rs`, `src/win_style.rs`):**
  returned `SnapshotSession { outcome, saved_preset }` from `win_snapshot::open` and added `sync_after_snapshot` / `sync_after_snapshot_in` in **Manage Presets** (`src/win_presets.rs`) so presets saved or `MyDefault.json` updates inside nested **Settings Snapshot** dialogs reload `Editor`/`Store` cleanly without triggering stale optimistic-concurrency errors; changed `commit_all_edits` in `src/win_style.rs` to return `Result<bool, String>` so `Ctrl+Tab` (`WM_APP_TAB_STEP`) and tab clicks (`ID_TAB_BASE`) automatically exit `Original` compare mode and schedule a live preview update when committing unblurred modified edits; extracted shared `resolve_snapshot_outcome` helpers.
- **Strict PE `PiPL -> 16000` Hierarchy Check & Docs (`tools/verify_pe.py`, `README.md`, `docs/RELEASE_NOTES.md`, `docs/INSTALL-NOTICE.txt`):**
  tightened `tools/verify_pe.py` to strictly require `PiPL -> 16000` PE resource ordering (rejecting inverted `16000 -> PiPL` layouts) and updated `README.md` to accurately distinguish `GlitchTrace_v4.7.4_Setup.exe` from manual `GlitchTrace_v4.7.4_Portable.zip` extraction.

### Checks & open host gates
- Local Windows x64 (`1.99.1-x86_64-pc-windows-gnu` + WinLibs MinGW-w64): **159 Rust tests** (27 unit + 132 integration across 23 non-empty suites, adding `parses_crlf_and_bom_snapshots_cleanly`, `sync_after_snapshot_reloads_child_library_and_my_default`, and `WM_APP_TAB_STEP` commit-and-exit-`Original` HWND assertions), `cargo fmt --all -- --check`, `rustfmt --edition 2024 --check installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings`, `tools/release_version.py --check`, `tools/check_parameter_compat.py`, 3 `tests/test_handoff_pack.py` checks, 20 generated-JSX Node contracts (`docs/validation/v4.7.4-jsx-contract.json`), Acorn 8.15.0 ES3 validation (`docs/validation/v4.7.4-es3.json`), release DLL link (`glitchtrace.dll` 3,366,721 bytes, SHA-256 `f4f361c8d595c2d997077b732899a2c651da20b6a33a8ac0cf7537670768c5a9`; `glitchtrace-diagnostics.exe` 1,838,554 bytes, SHA-256 `487dfff1b4ad369aa8e65544f0ea1e0b5b5309e448d7b245eb0c64cc05cceba9`), `tools/verify_pe.py --version 4.7.4` (`PIPL -> 16000 -> 1033`), and `tools/check_windows_load.py` passed.
- Remote Windows CI validation (`windows-2025` MSVC + Inno Setup 6) & `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.4` sync: passed (`46348486621` on commit `9551abf6e9d38e80390f045d7960a4429b7440f6`, 2m53s, `https://github.com/NasaatR/Glitch_Trace/actions/runs/46348486621`).
- Synced & locally re-verified `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.4`:
  - `GlitchTrace_v4.7.4_Setup.exe`: SHA-256 `f58bce5b68b455979ce95cf7c3d5f84cca6ea06501c4531db97e0335896c7445` (2,864,595 bytes)
  - `GlitchTrace_v4.7.4_Portable.zip`: SHA-256 `70e2122933ff4336ac71a1937fbf52a7d65f7392e4e60e024e858331d396aad3` (1,442,767 bytes)
  - MSVC `GlitchTrace.aex`: SHA-256 `98be520bbfdd4fa9269865d584fac283a923948b57d3d64c92e61483c9fce56e` (1,614,848 bytes; local `verify_pe.py --version 4.7.4` and `check_windows_load.py` passed)
  - `glitchtrace-diagnostics.exe`: SHA-256 `675d60f6c809bfeaa03627781bddd5715a2e2d9bce86d13cc40a68410baae6c0` (601,088 bytes)
- Actual After Effects execution, nine-Null crash retest, GPU/MFR, and reference parity remain OPEN.

## v4.7.3 Wave 4 (Snapshot Merge, Preset Packs, Scenes & Sanitized Diagnostics) — 2026-11-30 (Antigravity)

Compatible Wave 4 power-workflow, snapshot merge/diff, diagnostics hardening, and documentation upgrade building cleanly on `v4.7.2` (`7ce3742`, CI run `46328640615`).
Version advances cleanly to `4.7.3` (`v4.7.3`, package prefix `GlitchTrace_v4.7.3`, Windows `4.7.3.0`, PiPL `4.7.3 Release build 0`); all previously issued `v4.6`, `v4.6.1`, `v4.6.2`, `v4.7`, `v4.7.1`, and `v4.7.2` artifacts remain immutable. All 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId` remain unchanged.

### Wave 4 upgrades
- **Non-Destructive Snapshot Merge, Categorized Diff & Default Clearing (`src/style_editor.rs`, `src/win_snapshot.rs`, `src/win_style.rs`, `src/win_presets.rs`):**
  added categorized `DiffSummary` (`Text`, `Plate`, `Boxes`, `Markers`, `Lines`, `Motion`, `Detection`, `Tracking`) and `preset_diff_summary`, non-destructive `merge_appearance_look` (**Apply Look**) transferring visual styling across tabs while preserving Detection, Stabilization, Tracking/Export, and active `LabelContent`/Custom/Template text, `SnapshotOutcome { ReplaceAll, ApplyLook }`, and **Clear Default** (`MyDefault.json`) alongside live `MyDefault.json` file-presence states and tooltips in **Settings Snapshot**.
- **Portable Multi-Preset Packs & Presets Ergonomics (`src/preset_library.rs`, `src/dialog_template.rs`, `src/win_presets.rs`):**
  added `Library::pack_for_ids`, `to_pack_json`, `from_pack_json` (UTF-8 BOM-safe), `merge_pack` (identical skip + collision rename + 64-cap enforcement), `replace_pack`, `unique_pack_name`, and `PackImportStats`; exposed **Export Pack…** (filtered or full), **Import Pack…** (Merge vs Replace, 1-click **Undo**), and **Apply Look** in `Manage Presets` (`376x252`, `21` items); fixed `Ctrl+Enter` inside the preset `NAME` edit to apply instead of saving.
- **Style Studio Sample Scenes & Shortcut Ergonomics (`src/style_editor.rs`, `src/win_style.rs`):**
  added `PreviewScene` (`Trio` / `Cluster` / `Edges`, button & hotkey `M`), backdrop hotkey `B` (`WM_APP_CYCLE_BG`), `Ctrl+Shift+C` / `Ctrl+Shift+V` JSON snapshot hotkeys anywhere, APG `Home`/`End` navigation across tabs/backdrops/segmented controls, and a themed dark **`? Shortcuts`** dialog (`F1` / `?` via `open_shortcuts_modal`).
- **Sanitized Diagnostics & Host Hardening (`src/diagnostics.rs`, `src/lib.rs`, `src/host.rs`, `src/bin/glitchtrace-diagnostics.rs`):**
  unified diagnostics formatting with UTF-8-safe Windows username/profile path redaction (`redact_user_paths`), `MyDefault.json`/`Presets.json` store health audit (`store_health_summary_in`), duplicate active `.aex` scan across MediaCore & After Effects folders (`scan_installed_aex_in`), AE scripting availability + secret-free instance profile (`summarize_instance_settings`) in `Copy Diagnostic Report`, atomic `.txt` fallback save (`save_fallback_report`) when clipboard is busy, `GetDpiForSystem` DPI reporting in `glitchtrace-diagnostics.exe`, and zero-denominator downsample (`dx.den == 0 || dy.den == 0 || dx.num <= 0 || dy.num <= 0`) + optional AE owner HWND fallback hardening in `src/host.rs`.

### Checks & open host gates
- Local Windows x64 (`1.99.1-x86_64-pc-windows-gnu` + WinLibs MinGW-w64): **157 Rust tests** (25 unit + 132 integration across 23 non-empty suites), `cargo fmt --all -- --check`, `rustfmt --edition 2024 --check installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings`, `tools/release_version.py --check`, `tools/check_parameter_compat.py`, 3 `tests/test_handoff_pack.py` checks, 20 generated-JSX Node contracts (`docs/validation/v4.7.3-jsx-contract.json`), Acorn 8.15.0 ES3 validation (`docs/validation/v4.7.3-es3.json`), release DLL link (`glitchtrace.dll` 3,365,483 bytes, SHA-256 `d3d83bb8127c501ecc468f1f9918921a35f1670f2597a745860e4c384706771d`; `glitchtrace-diagnostics.exe` 1,836,920 bytes, SHA-256 `c7789790dbde1c8358044f18cf5640c91f4aa149e4dac6f990dec6f2d94f00f1`), `tools/verify_pe.py --version 4.7.3`, and `tools/check_windows_load.py` passed.
- Remote Windows CI validation (`windows-2025` MSVC + Inno Setup 6) & `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.3` sync: passed (`46345626387` on commit `3c536aa88c7344e4090685c4ed77f70a16a23df8`, 3m39s, `https://github.com/NasaatR/Glitch_Trace/actions/runs/46345626387`).
- Synced & locally re-verified `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.3`:
  - `GlitchTrace_v4.7.3_Setup.exe`: SHA-256 `245a8accbddb2cf1ebb85edf903fefa9b3c99988972e77b1ef2bda475da677ea` (2,862,449 bytes)
  - `GlitchTrace_v4.7.3_Portable.zip`: SHA-256 `863b9f30948f15648a8831a20f1755d0538eb25b38a9c84c3ee538019aa866af` (1,439,081 bytes)
  - MSVC `GlitchTrace.aex`: SHA-256 `d13f11b0b0bc535ed11fb9dbc5c3ac614c97b64be4e68c94c1fe9e23d4f01273` (1,613,312 bytes; local `verify_pe.py --version 4.7.3` and `check_windows_load.py` passed)
  - `glitchtrace-diagnostics.exe`: SHA-256 `0178354f04db390bd7109a739ae2a0ef5cd3b89e8c031e05e40ddbdcfd148e7c` (601,088 bytes)
- Actual After Effects execution, nine-Null crash retest, GPU/MFR, and reference parity remain OPEN.

## v4.7.2 Wave 3 (Performance, GDI Lifecycle, WCAG 2.2 AA & Docs Sync) — 2026-11-30 (Antigravity)

Compatible Wave 3 final polish, accessibility, lifecycle, and documentation pass building cleanly on `v4.7.1` (`d6743e8`, CI run `46327215812`).
Version advances cleanly to `4.7.2` (`v4.7.2`, package prefix `GlitchTrace_v4.7.2`, Windows `4.7.2.0`, PiPL `4.7.2 Release build 0`); all previously issued `v4.6`, `v4.6.1`, `v4.6.2`, `v4.7`, and `v4.7.1` artifacts remain immutable. All 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId` remain unchanged.

### Wave 3 upgrades
- **Performance & GDI / Buffer Lifecycle (`src/win_theme.rs`, `src/style_editor.rs`, `src/win_style.rs`, `src/win_color.rs`, `src/win_snapshot.rs`, `src/win_text.rs`, `src/win_presets.rs`):**
  added reusable offscreen GDI `PaintCache` across `Style Studio`, `Color Picker`, `Settings Snapshot`, and `Edit Text/Template` (deleting GDI handles cleanly on `Drop`); cached `IDC_SIZEWE` split cursor (`sizewe_cursor`); added zero-allocation `composite_split_preview_into` and reused preview pixel buffers (`Draft`/`Original` skip 1 MB clones; Split drag skips redundant `SetDlgItemTextW` when integer `%` is unchanged); precomputed pure-hue gradient interpolation in `render_sv_bgra`; added explicit `WM_NCDESTROY` `GWLP_USERDATA` / `-21` clearing across all modal dialogs.
- **WCAG 2.2 AA Contrast, Focus Appearance & Reflow (`src/win_theme.rs`, `src/win_style.rs`, `src/win_presets.rs`, `src/host.rs`):**
  verified & updated theme tokens (`ACCENT` `0x265E92`, `ACCENT_HOVER` `0x2E6DA6` `4.78:1`, `TEXT_MUTED` `0x969696` `>= 4.66:1`, `EDIT_BORDER` / `TRACK_BORDER` `0x686868` `3.09:1`, `TAB_HOVER_BORDER` `0x787878`, `BUTTON_HOVER_BORDER` `0x888888`) with an automated WCAG 2.2 AA contrast invariant test while keeping all neutrals strictly `R=G=B`; upgraded `draw_focus_ring` to a dual-contrast 2px perimeter (`#F0F0F0` + `#121212`); added trackbar keyboard focus rings (`CDDS_POSTPAINT` + `WM_QUERYUISTATE`); added descriptive UIA window titles on toggles, swatches, and reset buttons; preserved focus across dynamic `build()` rebuilds (`Ctrl+Tab`/`Undo`/`Redo`/`Reset`); tagged numeric `EDIT` boxes (`GWLP_USERDATA == 1`) so Color Hex fields keep `Up`/`Down` cursor navigation; focused & selected invalid edits on `Apply` errors; added DPI-scaled `WM_GETMINMAXINFO` (`window_dpi`), `WM_DPICHANGED` font refresh, non-clipping `WM_MEASUREITEM`, OS `GetDoubleClickTime`/`SM_CXDOUBLECLK` split reset timing, `Ctrl+Enter`/`Ctrl+S` quick-apply in Manage Presets, and explicit AE main owner HWND in `Params::ManagePresets`.
- **Documentation & Checks:**
  streamlined `README.md` with clear **Settings Snapshot Copy / Paste & Defaults Workflow** and updated `docs/RELEASE_NOTES.md`, `docs/INSTALL-NOTICE.txt`, `.github/workflows/windows.yml`, and `installer/version.iss`.

### Checks & open host gates
- Local Windows x64 (`1.99.1-x86_64-pc-windows-gnu` + WinLibs MinGW-w64): **154 Rust tests** (23 unit + 131 integration across 23 non-empty suites, including automated WCAG 2.2 AA luminance/contrast + `PaintCache` test, `render_sv_bgra` hue parity test, `composite_split_preview_into` buffer reuse test, and live HWND accessible title/`GWLP_USERDATA`/`WM_GETMINMAXINFO` checks), `cargo fmt --all -- --check`, `rustfmt --edition 2024 --check installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings`, `tools/release_version.py --check`, `tools/check_parameter_compat.py`, 3 `tests/test_handoff_pack.py` checks, 20 generated-JSX Node contracts (`docs/validation/v4.7.2-jsx-contract.json`), Acorn 8.15.0 ES3 validation (`docs/validation/v4.7.2-es3.json`), release DLL link (3,277,785 bytes, SHA-256 `59a4d47a7d0d44a61952f697f980e1f8a1cb1b7ac605314b2745dda89d9f5de8`), `tools/verify_pe.py --version 4.7.2`, and `tools/check_windows_load.py` passed.
- Remote Windows CI validation (`windows-2025` MSVC + Inno Setup 6) & `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.2` sync: passed (`46328640615` on commit `1bad6b02889f1d8f6a2ed68a3aa9a1fc95d7ad85`, 2m26s, `https://github.com/NasaatR/Glitch_Trace/actions/runs/46328640615`).
- Synced & locally re-verified `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.2`:
  - `GlitchTrace_v4.7.2_Setup.exe`: SHA-256 `2c1b359068a5e9fcb31b02eac4b635c92a06df692bf4e94d78815403ee7c308d` (2,780,374 bytes)
  - `GlitchTrace_v4.7.2_Portable.zip`: SHA-256 `4e49b3a53b17ea37a82da404c04650f509cba4d154b2b066f75f8ae7342ceb40` (1,274,145 bytes)
  - MSVC `GlitchTrace.aex`: SHA-256 `f0277edacb2d624be4019447f050e80156bff1ca1f8dbaef0ae1908fe59d2d8f` (1,506,816 bytes; local `verify_pe.py --version 4.7.2` and `check_windows_load.py` passed)
  - `glitchtrace-diagnostics.exe`: SHA-256 `0423890fcdd567d5cde52ddddef6f6541cd50a1e12097acae367e304682d5084` (352,768 bytes)
- Actual After Effects execution, nine-Null crash retest, GPU/MFR, and reference parity remain OPEN.

## v4.7.1 Wave 2 (Split A/B Wipe, Stepping & Hardening) — 2026-11-30 (Antigravity)

Compatible Wave 2 UX & validation hardening release building cleanly on `v4.7` (`a0657b7`, CI run `46325698437`).
Version advances cleanly to `4.7.1` (`v4.7.1`, package prefix `GlitchTrace_v4.7.1`, Windows `4.7.1.0`, PiPL `4.7.1 Release build 0`); all previously issued `v4.6`, `v4.6.1`, `v4.6.2`, and `v4.7` artifacts remain immutable. All 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId` remain unchanged.

### Wave 2 upgrades (research-backed UX & edge-case hardening)
- **Interactive Split A/B Preview Wipe (`src/style_editor.rs`, `src/win_style.rs`):**
  replaced binary `\` Before/After toggle with a 3-way cycler (`CompareMode`: `Draft` -> `Split` -> `Original`, synced button title `Compare` / `Split XX%` / `Original`), cached original snapshot pixels across backdrop switches, strictly monochrome `R=G=B` `#F0F0F0`/`#121212` 2px split divider + center grip pill (`composite_split_preview`), crisp `ORIG` / `DRAFT` viewport tags, interactive click-and-drag wiping with `IDC_SIZEWE` hover cursor, double-click 50% reset, `[` / `]` keyboard nudge (`Shift` 15%), and live split persistence while scrubbing controls or auditioning presets.
- **Precision Numeric Stepping, Color Formats & Input Integrity (`src/style_editor.rs`, `src/win_style.rs`, `src/win_color.rs`):**
  fixed `commit_inline_edit` on `EN_KILLFOCUS` so out-of-range or invalid typed text stays visible and preserves `EM_GETMODIFY` so `Apply`/tab switching cannot silently discard errors; wired `parse_numeric_input` (accepts `px`/`%`/`x`/`s`/`deg` units, comma decimals, `-0` -> `0`) across inline and Apply-time commits; added `Up`/`Down` arrow stepping in Style Studio numeric boxes (`StepScale`: `Normal` 1×, `Alt` 0.1× fine via `WM_SYSKEYDOWN`, `Shift` 10× coarse) and Color Picker RGB fields (`±1`, `Shift ±10`); extended `parse_hex_or_rgb` with `#RRGGBBAA` / `RRGGBBAA` / `0xRRGGBBAA`; added native dark tooltips to Color Picker controls.
- **Workflow Accelerators & Preset BOM Hardening (`src/preset_library.rs`, `src/win_style.rs`):**
  added `Alt+Left`/`Alt+Right` preset & Text Look auditioning (`WM_SYSKEYDOWN`), `Ctrl+Tab`/`Ctrl+Shift+Tab` tab cycling (`WM_APP_TAB_STEP`), `scale_virtual_rect` bounds helper, and UTF-8 BOM tolerance in `preset_library::Store::open` (`Presets.json`).

### Checks & open host gates
- Local Windows x64 (`1.99.1-x86_64-pc-windows-gnu` + WinLibs MinGW-w64): **153 Rust tests** (22 unit + 131 integration tests across 23 non-empty suites, including headless Win32 `CreateDialogIndirectParamW` `EN_KILLFOCUS`/`EM_GETMODIFY`/Split Wipe HWND test and 4-area Wave 2 stress tests), `cargo fmt --all -- --check`, `rustfmt --edition 2024 --check installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings`, `tools/release_version.py --check`, `tools/check_parameter_compat.py`, 3 `tests/test_handoff_pack.py` checks, 20 generated-JSX Node contracts (`docs/validation/v4.7.1-jsx-contract.json`), Acorn 8.15.0 ES3 validation (`docs/validation/v4.7.1-es3.json`), release DLL link (3,269,687 bytes, SHA-256 `a64878e16365ed92ae3516946a7a46ba842c4a1fa0cd99693ecb107a6bcbe143`), `tools/verify_pe.py --version 4.7.1`, and `tools/check_windows_load.py` passed.
- Remote Windows CI validation (`windows-2025` MSVC + Inno Setup 6) & `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.1` sync: passed (`46327215812` on commit `94d05785b46050da6c6f46710f3522d03a28c5ff`, 3m11s, `https://github.com/NasaatR/Glitch_Trace/actions/runs/46327215812`).
- Synced & locally re-verified `D:\YandexDisk\GitHub\Glitch_Trace\v4.7.1`:
  - `GlitchTrace_v4.7.1_Setup.exe`: SHA-256 `28c3cfdf0edaf0064c76f38fb19bb66a7b73561fee9336b3be69ed256f7f3ecd` (2,776,534 bytes)
  - `GlitchTrace_v4.7.1_Portable.zip`: SHA-256 `12ef38ce73c181e843392cc84e9a95fcdeb280fc50432afc2e7c50752c8bbcda` (1,267,655 bytes)
  - MSVC `GlitchTrace.aex`: SHA-256 `53486d712f0e65c3f24e99b31537c09277f288105fafb09f6f0945d0b6cc91b2` (1,500,672 bytes; local `verify_pe.py --version 4.7.1` and `check_windows_load.py` passed)
  - `glitchtrace-diagnostics.exe`: SHA-256 `24fe9bf88e24e50c16defcaf12f2a03d5ac6ac4086fb836f754932f121a20e41` (352,768 bytes)
- Actual After Effects execution, nine-Null crash retest, GPU/MFR, and reference parity remain OPEN.

## v4.7 Wave 2 — Preset Switcher, power-user Win32 navigation, precision & high-DPI hardening — 2026-11-30 (Antigravity)

Compatible feature and UX hardening wave building on `v4.6.2` (`d41d862720c46b8bd79e62dfb3cebf06068c8594` / code `aaf841b733518925b73a480475e3c6e6453cae6b`).
Version advances cleanly to `4.7.0` (`v4.7`, package prefix `GlitchTrace_v4.7`, Windows `4.7.0.0`, PiPL `4.7.0 Release build 0`); all previously issued `v4.6`, `v4.6.1`, and `v4.6.2` artifacts remain immutable. All 134 `Params` names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId` remain unchanged.

### Wave 2 upgrades
- **In-Studio Preset Switcher & Quick Text Looks Bar (`src/style_editor.rs`, `src/win_style.rs`, `src/win_theme.rs`):**
  added `[Preset ▼][‹][›][Presets…]` directly inside Style Studio using host-free catalog orchestration (`PresetSource`, `PresetEntry`, `catalog`, `apply_catalog_entry`, `matching_catalog_index`, `step_catalog_index`), owner-draw right-aligned badges (`Factory`, `Default`, `Look`, `Saved`, `Custom (N)`), non-destructive `TextLook` layering (preserving detection/boxes/markers/lines/custom strings), `HistoryStack` undo recording, and live `Custom` dirty-state sync.
- **Power-User Keyboard Navigation & Slider Precision Accelerators (`src/win_theme.rs`, `src/win_style.rs`, `src/win_presets.rs`, `src/win_color.rs`, `src/win_snapshot.rs`, `src/win_text.rs`):**
  routed all five Win32 modals through `win_theme::run_modal_dialog` + `end_modal_dialog` (safe owner re-enable before window destruction and `SetActiveWindow` restore, plus `clamp_to_monitor_work_area`). Added `Ctrl+Z` / `Ctrl+Y` / `Ctrl+Shift+Z` undo/redo, `Ctrl+1..6` tab switching, `\` Before/After Compare toggle, `Ctrl+Enter` / `Ctrl+S` Apply anywhere, `Esc` dropdown-safe cancel, WAI-ARIA `Left`/`Right` arrows on tabs/backdrops/segmented groups, `Ctrl+F` search focus in Manage Presets, `Enter`-saves-preset inside Snapshot name input, `Ctrl+Click` slider reset (`MK_CONTROL` / `VK_CONTROL`), drag-distance clear on `WM_MOUSEMOVE` (preventing bogus post-drag resets), and natural `WM_MOUSEWHEEL` + `Shift+Wheel` single-tick fine adjust.
- **Settings Precision, Color Formats & High-DPI Layout Hardening (`src/presets.rs`, `src/style_editor.rs`, `src/win_style.rs`, `src/win_color.rs`, `src/win_presets.rs`, `src/win_snapshot.rs`):**
  stripped UTF-8 BOMs in `Preset::from_json`; switched Style Studio numeric commits to `EM_GETMODIFY` so untouched sub-0.01 precision values (`0.125`, `0.015`) stay exact without truncation or phantom undo records; added `field_bounds`, `format_number` (3-decimal trimming + `-0` normalization), and `preset_diff_count` + `page_diff_count` coverage for raw text/templates; added `HSV` readout, `Alt+R` / `Ctrl+R` revert, non-focus-stealing live `EN_CHANGE` validation, and CSS `0xRRGGBB` / `rgb(...)` / `rgba(...)` / `0..1` float triplet parsing in Color Picker; added live JSON validation + diff count and DPI-derived `Consolas` monospace font in Snapshot; fixed missing `DUPLICATE` disable and dynamic font-height `WM_MEASUREITEM` + DPI-measured `DrawTextW(DT_CALCRECT)` pills in Manage Presets; made Style Studio resizable/maximizable (`WS_THICKFRAME | WS_MAXIMIZEBOX`, `WM_GETMINMAXINFO`, `WM_DPICHANGED`, `WM_SIZE`).

### Checks & open host gates
- Local Windows x64 (`1.99.1-x86_64-pc-windows-gnu` + WinLibs MinGW-w64): **149 Rust tests** (20 unit + 129 integration tests across 22 suites, including real Win32 `msctls_trackbar32` drag isolation, `Ctrl+Click` reset, `WM_MOUSEWHEEL`/`Shift+Wheel`, `EDIT` `Enter`/`dblclick` HWND test, offscreen badged combo/listbox GDI test, extreme bounds / `0`/`false`/`-0` / sub-0.01 stress test, and UTF-8 BOM + 4-state `MyDefault`/`Presets` persistence test), `cargo fmt --all -- --check`, `rustfmt --edition 2024 --check installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings`, `tools/release_version.py --check`, `tools/check_parameter_compat.py`, 3 `tests/test_handoff_pack.py` checks, 20 generated-JSX Node contracts (`docs/validation/v4.7-jsx-contract.json`), Acorn 8.15.0 ES3 validation (`docs/validation/v4.7-es3.json`), release DLL link (3,254,572 bytes), `tools/verify_pe.py --version 4.7.0`, and `tools/check_windows_load.py` passed.
- Remote Windows CI (`windows-2025` MSVC + Inno Setup 6, run `46325698437` on commit `bcbebfd1c5db69de280c6713172b516297ca32cf`, `https://github.com/NasaatR/Glitch_Trace/actions/runs/46325698437`): passed (`vendored_offline_build`, `source_checks`, `pe_and_windows_load`, `jsx_syntax`, `installer_lifecycle`), producing artifact `GlitchTrace_v4.7-validation-bcbebfd1c5db69de280c6713172b516297ca32cf`.
- Synced & locally re-verified `D:\YandexDisk\GitHub\Glitch_Trace\v4.7`:
  - `GlitchTrace_v4.7_Setup.exe`: SHA-256 `b851b07a2475175c44c18247ec1791a2643cf525e34c739bdc2413ab6bf02916` (2,769,219 bytes)
  - `GlitchTrace_v4.7_Portable.zip`: SHA-256 `b1d867e4e7c7ab1a44e9bac21db6289f81db36029d3d37116acb365fe4d5bc57` (1,257,296 bytes)
  - MSVC `GlitchTrace.aex`: SHA-256 `b1320d188d6a3ccb1d9ca5b92eacb212788df420fff3b4aacbfbc68b5639406f` (1,486,336 bytes; local `verify_pe.py --version 4.7.0` and `check_windows_load.py` passed)
  - `glitchtrace-diagnostics.exe`: SHA-256 `8d4fc6f64bbb934c0047c7cf66d756826542c4bc336559be80fb6ece99328757` (352,768 bytes)
- Actual After Effects execution, nine-Null crash retest, GPU/MFR, and reference parity remain OPEN.

## v4.6.2 Style Studio UX, strict R=G=B monochrome & workflow upgrade — 2026-11-30 (Antigravity)

Win32 UI/UX standards upgrade on top of `v4.6.1` (`7bc1b7129c8f9c13443ecc0384c6f75e9541d6a3`).
Version advances cleanly to `4.6.2` (`v4.6.2`, Windows `4.6.2.0`, PiPL `4.6.2 Release build 0`);
all previously issued v4.6 GNU and v4.6.1 CI artifacts remain immutable. All 134 `Params`
names/ordinals/disk IDs, 83 mapped settings, `assets/factory-default.json`, and Inno `AppId`
remain unchanged.

### UI/UX & feature upgrades
- **Strict R=G=B monochrome theme (`src/win_theme.rs`, `src/win_progress.rs`, `src/win_style.rs`):**
  replaced all blue/slate-tinted neutrals with exact equal-channel grays (`#121212` canvas,
  `#1B1B1B` panel, `#222222` inputs, `#2C2C2C`–`#545454` borders, `#F0F0F0`/`#C4C4C4`/`#8E8E8E`
  text, neutral preview grids), verified by an automated `R==G==B` invariant test. Applied
  `DarkMode_CFD`/`DarkMode_Explorer` via `uxtheme.dll`, owner-draw dark combo/listbox popups,
  and unthemed dark `msctls_progress32` colors.
- **Control semantics & Style Studio layout (`src/style_editor.rs`, `src/win_style.rs`):**
  converted 2–5 option choices (`LabelAlign`, `LabelStyle`, `LabelDecoration`, `MarkerType`,
  `TrailStyle`, `TrailFrames`, `SpeedUnits`) to unified segmented controls, kept >5 options
  (`LabelMode`, `LabelPosition`) as owner-draw dark dropdowns, rendered toggles as pill switches,
  added explicit unit labels (`px`, `%`, `x`, `s`, `deg`), exposed `ArrowAngle` and `ArrowFilled`
  on the Lines tab, added `Pixel 5x7` font revert, `Compare` Original/Draft toggle, `Dark`/`Mid`/`Checker`
  preview backdrops, `Undo`/`Redo` stack (`HistoryStack`), `Reset Page`, and tab change dots.
- **Double-click slider reset & inline edit polish (`src/win_theme.rs`, `src/win_style.rs`):**
  subclassed `msctls_trackbar32` (`WM_LBUTTONDBLCLK` + double-click radius/time fallback without
  mutating global class styles in AE) with `NM_CUSTOMDRAW` dark track/default-notch/thumb painting,
  stale `WM_LBUTTONUP`/preview-timer race suppression, `TTM_POP`, discoverable tooltips, and a
  `24x24` keyboard/pointer Reset button (`R`) per row; preserved double-click text selection in
  paired numeric edits and made `Enter` commit & preview inline without closing the dialog
  (`Ctrl+Enter` applies & closes, `Ctrl+A` selects all).
- **Themed Color Picker & JSON Snapshot workflows (`src/win_color.rs`, `src/win_snapshot.rs`,
  `src/win_presets.rs`, `src/dialog_template.rs`, `src/win_text.rs`, `README.md`):**
  added pure `R=G=B` Color Picker (2D SV spectrum, Hue bar, Before/After revert, inline Hex/RGB,
  quick swatches, OS `System…` fallback) + inline Hex inputs on Style Studio color rows; added
  **Copy JSON**, **Paste JSON**, and **JSON / Defaults…** fallback modal (`.json` import/export,
  **Save Preset**, **Set/Load My Default**); added live **Filter**, owner-draw `[Factory]`/`[Look]`/`[Default]`/`[Saved]`
  badges, `Set Default`, and `JSON…` to Manage Presets; added variable insert chips, live sample
  expansion, and inline dark validation banner (removing OS `MessageBoxW`) to `Edit Template`/`Edit Text`;
  streamlined `README.md` (419 -> ~95 lines).

### Checks & open host gates
- Local Windows x64 (`1.99.1-x86_64-pc-windows-gnu` + WinLibs MinGW-w64):
  145 Rust tests (including real Win32 `msctls_trackbar32` double-click reset & `EDIT` `Enter`/`dblclick`
  HWND message test, offscreen GDI rendering, `R==G==B` palette invariant, and 8-thread `preset_library`
  concurrency), `cargo fmt --all -- --check`, `rustfmt --edition 2024 --check installer/standalone.rs`,
  `cargo clippy --locked --all-targets -- -D warnings` (host + GNU), `release_version.py --check`,
  `check_parameter_compat.py`, 3 Python handoff tests, 20 generated-JSX Node contracts, 7 Acorn ES3
  self-tests + 5 final JSX gates, release DLL link, PE/PiPL (`--version 4.6.2`), and Windows
  `LoadLibraryW`/`FreeLibrary` passed.
- Remote Windows CI (`windows-2025` MSVC + Inno Setup 6, run `46322039089` on commit
  `aaf841b733518925b73a480475e3c6e6453cae6b`, `https://github.com/NasaatR/Glitch_Trace/actions/runs/46322039089`):
  passed (`vendored_offline_build`, `source_checks`, `pe_and_windows_load`, `jsx_syntax`,
  `installer_lifecycle`), producing artifact `GlitchTrace_v4.6.2-validation-aaf841b733518925b73a480475e3c6e6453cae6b`.
- Synced & locally re-verified `D:\YandexDisk\GitHub\Glitch_Trace\v4.6.2`:
  - `GlitchTrace_v4.6.2_Setup.exe`: SHA-256 `892d7bf3cb02ca4c9d6722a767c52774b49466a445284820d3883015b29fec47` (2,752,291 bytes)
  - `GlitchTrace_v4.6.2_Portable.zip`: SHA-256 `9915f499ce6d8ea10326e48d64906ae15ca6d287551ff454f09e8cf9915c1db9` (1,231,815 bytes)
  - MSVC `GlitchTrace.aex`: SHA-256 `9a54047137ab538cd56d704dc4a185e08ae92db1c2d5bc0d8a2d76f44068ea66` (1,441,792 bytes; local `verify_pe.py --version 4.6.2` and `check_windows_load.py` passed)
  - `glitchtrace-diagnostics.exe`: SHA-256 `3a9925c967f4baa54c6e21b68d9b72e88e5b6741e09d107105bb50e1415c2436`
- Actual After Effects execution, nine-Null crash retest, GPU/MFR and reference comparison remain OPEN.

## v4.6.1 audit, bugfixes & optimizations — 2026-11-29 (Antigravity)

Autonomous native Windows audit and stabilization pass on top of integrated v4.6
(`91fe80f2dd5ec0665f9c40381b599831fb4ff82a`). Version advances cleanly to `4.6.1`
(`v4.6.1`, Windows `4.6.1.0`, PiPL `4.6.1 Release build 0`); previously issued
v4.6 GNU binaries remain immutable. All 134 existing `Params` names/ordinals/disk
IDs, 83 mapped settings, bundled factory defaults and installer AppId are preserved.

### Fixes & hardening
- **CSV precision (`src/coordinate_export.rs`):** fixed `numeric()` truncation to
  3 decimals caused by delegating to `templates::number(_, 6)` (which clamps to 3);
  now outputs full 6-decimal precision (preserving 23.976/29.97 fps comp clocks)
  with `-0` normalized to `0`.
- **Readouts & Data Bars (`src/typography.rs`, `src/core.rs`):** normalized `-0.0`
  in `typography::readout`, avoided `usize` canvas area multiplication overflow,
  and preserved `LabelLayout.text` for system/custom/template rasters so Data Bars
  (`decoration == 4`) hash the actual label text.
- **Tracking & file safety (`src/tracking.rs`, `src/presets.rs`, `installer/file_ops.rs`):**
  guarded `Range::new` against extreme float-to-`i64` overflow, added finiteness
  checks and `f64` velocity computation in `tracking::export`, added atomic sequence
  counters to same-tick `.pending` / recovery session names, and capped candidate
  duplicate AEX scan reads at 64 MiB.
- **Win32 UI, AE tracking & JSX (`src/win_progress.rs`, `src/win_text.rs`,
  `src/win_style.rs`, `src/win_export.rs`, `src/win_nulls.rs`, `src/win_tracking.rs`,
  `src/host.rs`, `assets/import-nulls.jsx`):** re-enable modal owner before
  `DestroyWindow` in `Progress::drop` (preserves AE Z-order); added `catch_unwind`
  guards to all Win32 dialog procs; validate `Edit Text` inside the dialog against
  the active font face/bold/align and pass explicit owner HWNDs; clamped Style
  Studio slider endpoints, fixed `EN_KILLFOCUS` validation/slider ordering,
  restored GDI font selection in `paint()`, and displayed built-in vs system font
  status accurately; clamped finite animated AEGP slider streams to declared bounds;
  widened `import-nulls.jsx` `Position` validation to accept both 2- and 3-element
  spatial arrays while emitting `[x, y]`.
- **Native Windows GNU PiPL build (`build.rs`):** fixed native `x86_64-pc-windows-gnu`
  builds where `HOST == TARGET` skipped `windres` + `rustc-link-arg-cdylib`, causing
  GNU `ld` to drop `winres`'s static resource archive and omit PiPL/`VERSIONINFO`.

### Performance (100% bit-exact output verified on `benchmark_core`)
- **`src/core.rs`:** zero-blur single-pass `mask()` without `Vec<f32>` distance
  allocation; `detect_min_area` checks mask before `visited` with 8-byte zero-skip
  at `step == 1`; lazy `Coverage` allocation, zero-skip `Coverage::composite`,
  slice-based `Coverage::region`, and 4-strip hollow box border rendering.
- **Local Windows x64 (`benchmark_core -- 5`, identical output hashes):**
  - `1080p_sparse` (`ec4b117715335c8c`): mask `7.685 -> 4.247 ms` (1.81x), render `28.767 -> 14.891 ms` (1.93x)
  - `1080p_blur8` (`54a5d636bb27c0c1`): mask `15.001 -> 13.512 ms` (1.11x), render `36.911 -> 24.708 ms` (1.49x)
  - `4k_sparse` (`e22afdf51e5198e0`): mask `32.078 -> 17.397 ms` (1.84x), render `116.723 -> 75.597 ms` (1.54x)
  - `4k_blur8` (`00134a8bfece6dda`): mask `61.151 -> 57.194 ms` (1.07x), render `146.269 -> 113.009 ms` (1.29x)
- **`src/tracking.rs`:** `Tracker::push` associates over active track slots
  (`O(active)`) rather than `self.tracks.len()` (up to 4096 historical tracks).
- **`src/frame.rs`, `src/host.rs`:** clipped `overlap_rect` helper eliminates
  per-pixel `source_index` calls, hoists bit-depth dispatch, checks null/stride
  bounds, and reads AE input worlds via immutable pointers (`read_unaligned`).

- **Win32 UI & GDI polish (`src/win_theme.rs`, `src/win_style.rs`, `src/win_presets.rs`, `src/win_progress.rs`, `src/win_text.rs`, `src/win_tracking.rs`):** shared dark Win32 theme, smooth hover micro-animations with `SPI_GETCLIENTAREAANIMATION` reduced-motion support, press feedback, keyboard focus-visible rings (`ODS_NOFOCUSRECT`), double-buffered owner-draw buttons/swatches, stock `DC_BRUSH`/`DC_PEN` & stack UTF-16 drawing, `WM_SETREDRAW` list batching, 33 ms progress UI throttling, hoisted `copy_pixels` bit-depth loops, and safe `WM_NCDESTROY` fallback.
- **Test & CI hardening (`tests/*.rs`, `src/coordinate_file.rs`, `src/preset_library.rs`, `installer/file_ops.rs`, `tools/Build-Windows.ps1`):** added monotonic `AtomicU64` + `AlreadyExists` retry to same-tick temp directories/files across tests (fixing `Os { code: 183 }` flakiness in parallel `tests/preset_library.rs`), added an 8-thread `Barrier`-synchronized concurrency regression test and offscreen Win32 GDI rendering test, and enforced `verify_pe.py --version` in `tools/Build-Windows.ps1`.

### Checks & open host gates
- Local Windows x64 (Rust `1.99.1-x86_64-pc-windows-gnu` + WinLibs MinGW-w64):
  137 Windows Rust tests (including 8-thread `preset_library` concurrency + offscreen GDI rendering + 100 parallel `--test-threads=16` stress runs), `cargo fmt --all -- --check`, `rustfmt --edition 2024 --check installer/standalone.rs`, `cargo clippy --locked --all-targets -- -D warnings`, `release_version.py --check`, `check_parameter_compat.py`, 3 Python handoff tests, 20 generated-JSX Node contract checks, 7 Acorn ES3 self-tests + 5 final JSX gates, release DLL link, PE/PiPL (`--version 4.6.1`), and real Windows `LoadLibraryW`/`FreeLibrary` passed.
- Windows CI (`windows-2025` MSVC + Inno Setup 6) passed on
  `6e3827ce3550ba4688194ff8c52cf0233d919a84`:
  https://github.com/NasaatR/Glitch_Trace/actions/runs/46296761250
  (137 Windows MSVC tests, fmt/clippy, vendored offline build, parameter/version,
  20 JSX contracts, Acorn ES3, MSVC AEX link/PE `--version 4.6.1`/LoadLibrary,
  Inno install/reinstall/backup/uninstall, portable packaging).
  - Setup SHA-256: `ba188ebebbb4c29e21c3c4a685d921e94bb736b74b6b633aea4606dfe7ff7278`
  - Portable SHA-256: `81c91f74b53de9a391f7839fd9eddad7711223c166751e4dfae413022072fc0a`
  - MSVC AEX SHA-256: `72e92be1bb3af2412c0fbabce8827c11372c8fbc1e2ca7fe7253869e864a7101`
  - Packaged MSVC AEX independently re-verified locally with `verify_pe.py --version 4.6.1`
    and Windows `LoadLibraryW`/`FreeLibrary`; artifacts synced to `D:\YandexDisk\GitHub\Glitch_Trace\v4.6.1`.
- Actual After Effects execution, nine-Null crash retest, GPU/MFR and reference
  comparison remain OPEN.

## Account A integration — 2026-11-29

The owner returned complete Account B source and explicitly requested GitHub update.
Input: GlitchTrace-source-20261129T025024Z-B-21b193541ab9.zip, SHA-256
21b193541ab9a949226e332e1990a45e93da83f29326cf495951d2ce14e44644.
All 3538 manifest file hashes passed before integration. Version remains 4.6.0.
Canonical pre-integration main: d374160c0e6b58d8b74f5cb691933ce073464cfa;
this matches the recorded source head of A's original offline kit. No later
GitHub-only commits existed. The private starting ZIP is no longer local, so this
is a reviewed source integration, not a claimed Git merge of B history.

Connected mode is active: root OFFLINE_SESSION.json/private guidance/reference and
vendor caches are not published. Canonical helpers absent from the export were
retained, not treated as deletions. Returned runtime/assets/installer source was
preserved byte-for-byte. Cargo registry provisioning and CI were adapted to the
connected checkout. The retained synthetic example uses explicit legacy settings
so the owner's new common factory default remains untouched.

Local integrated checks: 120 Rust tests, formatting, clippy, parameter compatibility,
version consistency, three request-only archive tests, 19 generated-JSX mock
contracts, seven ES3 parser self-tests and five exact template/generated JSX gates.
Windows validation passed on f6d1ecf4f55afb7db065bd203bb20f5019004bba:
122 Windows Rust tests, MSVC link, PE/LoadLibrary, installer install/reinstall/
uninstall and artifact packaging. Run: https://github.com/NasaatR/Glitch_Trace/actions/runs/46219212396.
This is not AE execution.
CI builds are clearly validation artifacts. Existing issued v4.6 GNU package bytes
are not replaced/released as a different MSVC build under that version.

Actual AE load/render, nine-Nulls-then-crash retest, source reference comparison,
GPU/MFR and host acceptance remain OPEN. Next: reproduce that crash in the actual
AE project before claiming the idle/EffectRef fixes resolved it. All B milestones,
factory settings, saved parameter IDs and remaining work are retained below.
See docs/validation/integration-2026-11-29.md for the integration record.


## Explicit handback — 2026-11-29 (Account B)

The owner requested full source/build/context for another account or AI to
integrate with GitHub and continue. The outer START_HERE.md, AGENT_HANDOFF.md and
BASELINE_AND_INTEGRATION.md are the current transfer entry points. Source comes
from the exact saved v4.6 archive 6d1d7caa7346897ecf7af8390d8d44da5d68bd7f64a7c1b1c78a06b7597aaa51.
Its entire manifest, all 76 vendored crates/3268 crate file hashes, matching issued
setup/portable/AEX, embedded template and runtime fingerprint were freshly checked.
Only this state, handoff log and OFFLINE_SESSION metadata change within project/;
no native code or released product bytes change and no rebuild is needed.
Account B v1.4.0 reference identity/version/scope was checked; private guidance
stays outside public source. Do not retry the known blocked shared route/auth.
No GitHub write/dispatch/fetch, publication or agent delegation occurred here.
Actual Windows/AE acceptance, prior crash retest, GPU/MFR/reference remain OPEN.
The original private source/reference kit is still absent, not deleted. Receiving
account must reconcile current GitHub edits and its own authority before writing.

## Current v4.6 — 2026-11-14 (Account B)

Continuing the exact restored v4.5 checkpoint, source ZIP SHA256
`d3079e660561376a43c5c6efb34ca256da5e5bca7d1568ea3a2c094c4d2058b2`.
Latest owner instruction: installer-only normal delivery; full handback only on
request. Do not retry Nasaat_Development shared writes or browser authentication.
Use Account B 1.3.0 and DEVELOPMENT_PLAYBOOK_B_v1.3.0 (identity/scope checked);
relevant 1.1–1.6,2,3,6.3–6.4,7–9.2 and bounded UX/owner preferences applied.
No GitHub operations/agents/publication. Preserve all issued snapshots and builds.

Implemented: full-range CSV/JSON/manual JSX through Track & Export Animation;
composition-clock/range/lifetime metadata, cancellable streaming verified saves,
borrowed minimal host serialization, candidate reuse and contested one-to-one
association repair. The reproduced two-object/three-track regression is covered.
All 133 issued Params names/ordinals remain; BakeExport is appended. All 83 mapped
values and exact user common factory remain. Native ownership/idle-only mutation,
old presets/fonts/Style Studio, renderer and installer identity stay unchanged.

Final evidence: 120 Linux Rust tests, 19 generated-JSX Node contracts, 5 exact
host-source ES3 checks, format and Linux/Windows clippy passed. Windows tests
compiled; real Windows x64 AEX/setup linked, PE/PiPL/version/253-entry package
verified. Real issued 4.5 -> 4.6 AEX duplicate-retirement/update/reinstall/uninstall
filesystem simulation passed on Linux (not Windows installation execution).
Runtime/build fingerprint: `0c65c139bf40b6178dc368fbfab637fab662840f9dcb93fa567ce456c30c16c1`.
AEX SHA256: `3de07c8ef45ab2e4f8cce186be3d25d7c386cacb1f84267bedb88479d80af24e`.
Setup SHA256: `6fce3bfce924733adc982635f3b1f855a8d9f4c759baf979780b3a0e94fc04db`.
Detailed evidence is beside source in docs/validation and the matching BUILD_REPORT.
The final build pipeline enforces Rust/native checks, production JSX contracts,
Acorn 8.15.0 strict ES3 on the exact template/four generated scripts and PE/PiPL.
Windows tests are compile-only in this Linux environment. Actual AE/Windows UI,
installation execution and the reported post-Null crash retest remain OPEN.
GPU/MFR/reference acceptance remains open. Source recovery is saved at milestones
in B-owned storage; no source-return package is given unless requested.

Next: actual AE retest of the user's nine-object project, full bake/export/Cancel/
Undo/lifetimes/remap and old-project migration. Then explicit update-existing Null
sets and path/ID review; keep artist edits and define partial recovery first.
The original private reference/preferences kit is still absent, not deleted.

## Previous v4.5 —2026-11-12

Implemented native upstream-only full-range analysis on AEGP idle, animated
input detection, rational comp clock, sparse deterministic IDs/prediction/area/
overlap gates, every-frame or stride keys, gap/min-length options, appearance/
death trims, progress/cancel and receipt/resource cleanup before script execution.
Per-key transform mapping avoids whole-track searches; Undo/rollback remains.

All124 issued Params names/ordinals preserved;9 appended Params and83 mapped
values. New modules:tracking,win_tracking,win_progress. Common factory, core and
updater source unchanged. Fonts/Style Studio preserved. GPU/MFR/reference parity
and actual Windows/AE acceptance remain open. Bake IDs do not replace stateless
visual label/trail IDs. Ambiguous merges/occlusion/cuts can still split identities.

All146 saved v4.4.1 sources were recovered/hash-verified after execution resets.
Early v4.5 WIP source was saved before final builds. Original private reference/
preferences kit remains absent, not deleted. No agents/GitHub/public uploads or
source-return archive. Next:actual AE full bake/Cancel/Undo/remap/transform check,
including the user's prior correct-nine-Nulls-then-crash project. See TRACKING,
HOST_CHECKS, BUILD_REPORT and v4.5-review; cross-build cannot establish host success.


## Goal and canonical source

User requested an independently editable native effect matching the functionality
of the supplied MyTracePlugin.aex, published as GlitchTrace in
https://github.com/NasaatR/Glitch_Trace. The current user authorizes adapting the internal work order to complete all
requests; independent SmartFX/text/background work now proceeds before host
baseline acceptance. All original parity/GPU/MFR goals remain in scope. Existing repository is public; preserve
visibility. Default branch: main. Initial repository base: eabdb4d9b5ee945801d61bec579940bf74eb5daa.

## Sequential session handoff

- Status: **v4.6.1 bugfixes, CPU/Win32 UI polish and CI stabilization green; actual AE/crash retest open**.
- Current route: originating account handles GitHub; receiving account works from a private archive without GitHub. One writer at a time.
- Observed source head before this documentation handoff:
  aff2c833adb03ec35cc0a71ecb654b2e1822cfc7.
- Start: if OFFLINE_SESSION.json exists, read the outer START_HERE and docs/OFFLINE_WORK.md first; otherwise use the connected route.
- Coordination: keep source/state/logs durable. Receiving account makes a return ZIP only on explicit user request; no automatic handback exports.
- Plan: docs/ROADMAP.md (M0-M5 baseline; M6 requested text/background; M7 expansion).
- Inputs: docs/REFERENCE_INPUTS.md. Original AEX is not in GitHub; the private archive includes it, preferences, Playbook and released installers. Verify its digest. Host/build access is not transferred.
- Release caution: docs/RELEASING.md. Current source maps v4.5; the public Preview 1 assets remain unchanged. No GitHub operation is performed here.

## Decisions

- Independent implementation; no reference binary, shader/atlas extraction or
  aescripts licensing code in the repository.
- Rust native AE effect via locked after-effects 0.4.0 / sys 0.4.0 and pipl 0.1.1.
- CPU 8/16/32-bpc SmartFX path now implemented; no GPU/MFR flags without their implementation/host acceptance.
- New effect identity: Nasaat GlitchTrace, Effects > Nasaat > GlitchTrace.
- Current product: GlitchTrace v4.6.1 / Cargo 4.6.1 / Windows numeric 4.6.1.0 / PiPL 4.6.1 Release build 0. Cargo.toml drives display/package metadata. Old issued assets remain immutable; future fixes use 4.6.x and compatible features 4.7+, not an automatic major increment.
- main push builds a Windows installer/portable ZIP and creates the first preview
  release only after checks. Published release assets are never overwritten.

## Implemented

All exposed detection/box/text/marker/connection/arrow control groups, transparency,
bounded region count, independent per-frame CPU detection, row-stride-aware AE
8/16/32-bpc adapter, SmartFX full-input/ROI mapping, custom Unicode labels, text backgrounds, cancellation, in-effect report copying, external environment
report collector, Windows installer with binary backup, package/license checks,
reference inventory and explicit parity matrix.

## Historical Preview 1 verification and remaining baseline acceptance

Nine synthetic renderer tests passed locally and on Windows. Windows native
adapter passed clippy and release compilation. Actual PE exports/PiPL and Windows
LoadLibrary/FreeLibrary passed. Installer build, silent installation, reinstall
with checksum-verified backup, uninstallation and retained backup passed on the
Windows Server 2025 runner. This is packaging validation, not a Windows 11/AE run.

Successful workflow: https://github.com/NasaatR/Glitch_Trace/actions/runs/41773124768
Release: https://github.com/NasaatR/Glitch_Trace/releases/tag/v1.0-preview.1
Release target: fdb70d1a7f179a6fbf123194b35f45e6a0d39db1.
Installer SHA-256: abf8a7fdca8feac9beb087a415565d379973822bd9c386d42abb940b3e863119.
Portable SHA-256: 8bf5c518b803872e0eac2fef09e08341f39d0695e49c8cc320ef44c73dbca26e.
Downloaded Actions artifact digests matched the release assets; internal checksums,
217 portable archive entries, documentation/licenses and actual AEX PE were checked.
No reference binary, caches, PDBs or build directories are published in the package.
The first packaging failure was fixed by explicit UTF-8 dependency manifest reads.

No actual AE host or original-vs-new renders are available in this session.
**The requested 100% parity goal is not complete.** Exact original CPU detection,
defaults/ranges, quality sampling and font metrics remain unknown. GPU/performance,
pixel and temporal parity are unverified. Original PiPL declares SmartFX, float
color and MFR; this preview is CPU 8/16 bpc and does not implement/advertise these
capabilities. See docs/REFERENCE_ANALYSIS.md and docs/HOST_CHECKS.md.

## Archive-only build support

Standalone Windows build/test/package script: tools/Build-Windows.ps1. Cargo source
can be vendored for a no-download build; a real Windows Rust/MSVC/Inno environment
is still required. The receiving agent must not relabel an old installer as a new
build if that environment is missing. Request-only return helper:
tools/Pack-Return.py. The same standalone pipeline passed Windows CI with vendored
dependencies and Cargo offline: format/core tests/clippy, target link, PE/PiPL,
LoadLibrary, setup/reinstall/backup/uninstall and package/report generation.
Validation source: f279674c38fa15b4a975745e41bf2649ac9f138f.
Workflow: https://github.com/NasaatR/Glitch_Trace/actions/runs/41883545388.
Three request-only archive tests also passed. Local empty-Cargo-home core tests
passed offline; all 76 vendor packages / 3220 dependency-file checksums verified.
The transfer's source files, private preferences/reference and package inventory
are recorded in its own manifest, not published together to GitHub. The existing
Preview 1 user release remains unchanged; this work adds build/handoff support.

## Current receiving implementation and evidence

Rust 1.99.1 and MinGW tools were obtained in the isolated build workspace; the
previous "Rust unavailable" note below is historical. Cargo dependencies remain
vendored/locked. `tools/Build-Cross.py` reproducibly runs format, Linux tests,
Linux/Windows clippy, Windows test compilation, actual release link/PE/PiPL,
license bundling, and standalone setup compilation. See its BUILD_REPORT.json
and docs/validation/v4-review.md for current checks/limits; v2-performance.json
records the retained CPU optimization evidence.

New code: src/frame.rs (ROI/error precedence), host SmartFX/float path, Windows
Unicode raster/dialog, project-stored LabelData schema 1, custom label/background
core paths, cross resource encoder, standalone setup/file transaction and tests.
Existing parameter enum names/order are preserved; all new parameters are appended.
The pure core retains no host/UI/IO calls. Windows/GDI tests compile but cannot run
here: Wine's server socket is prohibited. No developer Windows/AE execution
occurred; the user did install v2 and provided AE's duplicate-effect warning.
Global diagnostics are explicitly labeled process-wide; MFR remains disabled.

The standalone setup preserves the shared installation path, backs up files and
leaves any Inno registration/AppId untouched. Clean installs use a local removal
helper rather than an Apps/Start entry. It embeds the actual new AEX and notices;
no reference binary, extracted proprietary assets, SDK or credentials are included.
No public release/remote operation or return/source archive was created.

## Previous v2 improvement

The user requested the next planned improvement, working alternative download
links and simple version 2 naming instead of Preview suffixes. M3's available
CPU-measurement step identified Gaussian blur and full-frame graphic composition
as avoidable costs. v2 preserves the Gaussian kernel/order but uses contiguous
row accumulation and bounded overlay clears/composition. It does not add GPU/MFR.
Two before/after runs (five repetitions/scenario) retained identical full-output
hashes/counts across 1080p/4K with blur off/8. Timings vary on the shared Linux
host; these are not AE/reference performance claims. New tests cover 240 scalar
mask cases and cancellation in both blur passes; inherited tests remain.

Public v2 derives from native 2.0.0 in Cargo. A generated installer/version.iss,
About/diagnostics, PiPL, Windows VERSIONINFO, EXE title and short output names are
aligned. Old binaries are not renamed. Native Library file URLs and a product
ZIP will be provided as alternatives to the previously failing sandbox EXE link.
Only product installers/ZIP are created; no return/source archive is authorized.

## Previous v3 correction

The user installed v2 and supplied AE's exact duplicate warning: the active
GlitchTrace.aex and our own Backups/GlitchTrace-.../GlitchTrace.aex both loaded
from MediaCore. This was our installer regression, not an instruction to ask
the user to delete files manually. No render/save result was supplied.

v3 writes verified non-loadable recovery files outside Adobe in ProgramData;
identifies old AEX copies by exact PE/PiPL match name; retires copies in standard
MediaCore and installed AE plugin roots (including faulty Backups/staging);
keeps other effects; skips identical payload files; stages on the target volume;
rolls back completed replacements/retirements on reported IO errors. Native
setup checks running Adobe hosts and excludes another setup instance. Custom
plugin locations outside standard roots need separate inspection.

32 Linux tests, format and Linux/Windows clippy passed; Windows test executables
compiled; actual x64 AEX/diagnostics/setup built. Real v1/v2/v3 AEX identities
were recognized, foreign reference rejected; actual v2/v3 bytes passed a Linux
upgrade/repeat/removal simulation. This is not Windows/AE runtime acceptance.
Optional Inno source was updated but not compiled/executed. Renderer code remains
the optimized v2 implementation; native/version metadata advances to 3.0.0.

Canonical deliverables are saved separately. Provide short workspace download
copies through sandbox links to avoid an intermediate ChatGPT Library download
page. Do not promise client-side download behavior that was not observed. No
return/source archive is created. Preserve old binaries and history unchanged.

## Previous v4 work — 2026-11-05

User feedback: the native Library download links succeeded; v3 works. This is
user-reported practical acceptance, without an enumerated AE/version/bit-depth
matrix. Do not repeat failing direct sandbox links; deliver the same Library URL
route for v4. No GitHub or full source-return ZIP was requested.

Copy Current Settings captures all controls and raw custom text at the UI's
current time as schema-1 JSON, without GDI/raster/context data. Explicit per-user
Save/Apply/Clear My Default uses verified atomic same-directory file replacement
under LOCALAPPDATA. Apply occurs only in USER_CHANGED_PARAM, flags every changed
value and validates label size before modifying anything. Existing projects and
factory Reset/new-instance defaults are not changed. Automatic application when
adding a new effect is deliberately not implemented; don't imply otherwise.

UI registration is reordered while all 57 issued names/disk hashes and 42 scalar
factory contracts stay unchanged. Labels join Text; background/arrow subgroups
are nested logically. Group-collapse support is declared in PiPL/runtime flags.
No enum names or text schema were renamed. A frozen identity/default gate checks
this compatibility independently of registration order.

Custom-label masks are immutable Arc data, reused through a bounded 8-entry / 8 MB
LRU. Disabled text and mask preview skip rasterization; no disk/clipboard IO runs
on render paths. Old/new pure CPU output matches across eight synthetic cases,
including blur/masks/alpha/dashes/arrows/custom text/background. Cache reuse and
failure/eviction cases are tested. No AE timing or GPU/MFR speedup claim.

The prior scratch toolchain/cache was unavailable, so source was restored from
saved-file indices and the v3 product package. Missing unchanged clipboard and
license-collector sources were reconstructed and checked; license notices were
preserved from the issued v3 package for crates omitting license text. All exact
76 locked dependencies were re-vendored and official Rust/MinGW tools restored.
Current buildable source is persisted individually for continuation. Original
archive-only reference/preferences and some handoff/research helpers are absent;
never represent this incomplete archive recovery as an intentional file deletion.
The Windows LoadLibrary helper was reconstructed for the native build route.

## Previous v4.1 work — 2026-11-05

The user supplies a complete schema-1 snapshot and explicitly requests it as the
common factory default. It is bundled in assets/factory-default.json, used by core
and Preset defaults and one shared 42-control native mapping. Ten native factory
values change; old value fields/backfill and ranges/options remain. Factory Reset
and new instances are intended to use it, independent of personal files. All 67
issued Params names/indices/hashes are frozen; three new buttons append after them.

Manage Presets: 64 named snapshots, immediate save/update/rename/duplicate/delete,
16-step local Undo, copy/import and a pinned immutable common default. The selected
effect changes only after modal Apply returns into USER_CHANGED_PARAM. Direct Paste
and Restore use the same validated application path. Legacy v4 MyDefault imports
without deleting it. User JSON is bounded/validated; writes are atomic/verified,
OS-locked and guarded against stale windows. No-op saves skip IO/history.
Native message handling ignores nested edit notifications before borrowing state.
Text cache now holds 32 immutable entries under the same 8,000,000-byte maximum.
No new dependencies, GPU/MFR flags or renderer math were added.

53 Linux tests currently pass (including factory equality, preset lifecycle,
concurrent/stale writes, lock release, no-op Undo and dialog-template structure).
Final native pipeline/package hashes are recorded in v4.1-review/BUILD_REPORT.
Windows dialog/clipboard, AE Undo and omitted-default migration remain unrun.
The original private kit is still absent from this recovered workspace; this is
not authorization or evidence of deletion. No source-return archive was requested.

## Previous v4.2 work — 2026-11-05

User requests text alignment/positions, procedural stylish variants, stabilization
between frames, missing controls/convenience, continued improvements and proposals.
Implemented neutral optional Typography/Stabilization groups and minimum component
area. Registry maps all 64 native values; all 70 prior enum identities/indices stay
fixed, with new controls/groups appended. Supplied v4.1 common JSON is unchanged.

Text: 7 placements/3 alignments/XY, frame/overlap placement, max captions, 4 glyph
styles/5 accents/7 data formats, precision/coordinate steps, custom fonts/Bold,
opacity/thickness/tracking. Four virtual text-only looks in Manage Presets.
Named/copy/paste paths include every new field; old schema-1 JSON defaults neutral.
Changed-only application avoids rewriting matching values/custom text. UI disabling
uses copies of provided raw parameters, never parameter checkout from UI updates.
Narrower slider drag ranges retain old valid ranges. Cache keys include font/style.

Temporal: explicit 1–4 historical layer checkouts using signed source step; each
pre-render declares full prior bounds, smart render consumes/checks in one at a
time and normalizes origins. Legacy path uses explicit checkout/checkin with error
precedence. Current detection settings apply to every sample. Pure mutual-nearest
association, distance/area guards and weighted bounds smooth labels, labels+markers
or all graphics. No hidden history cache, extrapolated ghosts or persistent IDs.
Extra inputs cost CPU/time; crossings can be ambiguous. Off by default preserves
factory behavior. No new dependencies/GPU/MFR flags or reference-parity claim.

Current checks: 69 Linux tests pass in the final pipeline; Windows target
clippy passes, styled GDI tests compile-only. Nine neutral/default CPU comparisons
match frozen v4.1 exactly. Six actual CPU-rendered style variants visually inspected.
Final build/PE/PiPL/package hashes and executed counts live in v4.2-review/report.
Missing original private kit remains an absence, not a deletion. No return archive.

## Previous v4.3 work — 2026-11-05

User requests templates, coordinate export, trails/speed, direct Label Content
choices, easier Graphics Only, rechecking/optimization and thorough GPU research.
They explicitly permit a phased GPU implementation. Current backend remains CPU;
GPU_ROADMAP documents CUDA Driver API/AE/RTX 5090 integration/qualification.

Implemented 12 direct modes (first two stable), independent template schema/text,
13 bounded variables/precision/Unicode, one shared frame analysis and motion trace,
1–16-frame fading trails/vectors/speed, CSV/JSON/AE Null current/recent export,
source-clock calibration and composition timestamps. Template masks are bounded
and shared; normal masks release after detection; invisible consumers skip history.
Time content declares dynamic cache flags; others clear them. Exports never use
another instance's last-frame state. Generated JSX maps layer points via toComp,
bakes sorted keys, uses Undo and failure rollback. Time-remapped import is guarded.

All 100 previous enum names/ordinals/disk IDs remain; original Alpha value moves
into Detection. Output non-value raw group types/IDs stay present but invisible.
76 scalar widgets share preset/default/application mapping; both arbitrary streams
retain separate schemas and dispatch IDs. New fields default neutral in old JSON;
common supplied asset stays exact. Older plugins can reject extended presets.

86 Linux tests, format and Linux/Windows-target all-target clippy pass; Windows
tests compile-only. Actual AEX/setup link and PE/PiPL pass; final hashes are in
v4.3-review/BUILD_REPORT and V4_3_PACKAGE_CHECK. Actual v4.2 AEX upgrade simulation
passes on Linux. Three actual CPU trail/template/vector renders were inspected.
Nine neutral CPU comparisons match 4.2 exactly. Generated JSX passes seven Node
contract cases; this is not AE execution. CPU benchmarks are recorded without
an AE/GPU speedup claim. Original private kit is still absent, not deleted.
No GitHub, external-drive upload or automatic return/source archive.

## Previous v4.4 work — 2026-11-05

User reports disabled font/Bold controls and cannot find/understand Null export.
Root cause: UI model enabled font only for Custom/Template; procedural data used
pixel glyphs. Implemented all-mode installed family selection/quick fonts/Bold,
optional system data lettering, project arbitrary FontValue, preset persistence and
exact font-family cache keys. Original common/default pixel output is retained.

Implemented top-level Open Style Studio: compact native rounded dark modal window,
six appearance pages, sliders/exact fields/color swatches, actual-core sample
preview, debounced refresh, Apply/Cancel/Reset Look and font/text/template editors.
Draft transactions avoid AE mutation before Apply. Picker callbacks release state
borrows during nested modal message loops. Window/DPI/GDI execution is unrun.

Top-level Create AE Nulls with top-level range selection uses explicit UI-thread
AEGP scripting, registered only during GlobalSetup, persistent effect-layer/comp
identities, shared coordinate sampler/import script, transformed/sorted baked keys,
Undo and rollback. Current or recent window only; manual CSV/JSON/JSX remain.
All 119 issued ordinals/names remain; 5 parameters append, 77 scalar controls and
three distinct arbitrary streams. No GPU/MFR flag or source-return archive.

Checks/counts/hashes: v4.4-review, BUILD_REPORT and V4_4_PACKAGE_CHECK. Roadmap active
priorities include full-shot IDs, work-area export, speed coloring, Studio polish,
CUDA backend/actual selector and original reference/HDR/MFR acceptance.

## Previous v4.4.1 regression correction — 2026-11-05

User supplies three AE screenshots: success "Created 9 GlitchTrace Nulls", then
"Crash in progress" with last log RenderThreadExecutor 24 threads, then fatal
0::42. Correct positions and subsequent crash are user-observed v4.4 acceptance/
regression evidence. No dump/stack, full AE build or independent reproduction.
Do not attribute the last log line to CPU/MFR as a proven cause.

v4.4 scene changes ran synchronously inside USER_CHANGED_PARAM while the binding
retained effect/global/parameter context. Replaced with one owned script job and
AEGP idle execution; main-thread suite context is explicit, raw callbacks use
shared Arc lifetimes/reentrancy guards, no effect/frame/parameter pointers retained.
Shutdown cancels pending jobs; failed work is consumed and never auto-retried.
Success modal removed; action status lives in diagnostics, failure reports once.
Pinned execute_script also borrowed text after temporary locks and used generic
MemHandle<u8> cleanup; bypassed for null/zero-safe raw result byte ownership,
copy-while-locked and disposal on success/error. These are concrete unsafe paths;
exact attribution to this crash is an inference pending actual AE retest.

Core, parameter enum, common factory, coordinate DTO/import JSX, fonts/Studio and
installer transaction code are byte-identical to v4.4. No new parameters or flags.
Native build/queue/result memory/JSX checks and limits: v4.4.1-review/BUILD_REPORT.
Scratch reset was recovered from V4_4_SAVED_FILES: all 141 indexed source hashes
match before edits; 76 exact crates and official verified Rust/MinGW restored.
Original private reference/preferences kit is still absent, not intentionally deleted.
License collection now also handles standard versioned vendor directories.

## Next action

Run v4.5 HOST_CHECKS in actual Windows/AE,starting with the nine-region crash
project. Verify full-range keys/lifetimes,Cancel/no changes,Undo/Redo,animated
input detection,transforms/reversal/remap and shutdown. Capture AE version/dump/
stack if the crash persists. Preserve issued files/source identities; no source-
return archive without an explicit request.

## Historical first receiving step: alpha source work before Rust installation

- Read the supplied start/preferences/offline/plan documents; original AEX digest
  matches REFERENCE_INPUTS exactly. No remote access was used.
- Environment inspected: Linux x64; no cargo/rustc, Windows MSVC/Inno Setup or AE
  available. This is not a Windows build or host test environment.
- Fixed an inconsistency in the pure renderer's documented premultiplied-input
  contract: color-distance comparison now divides positive-alpha RGB by alpha;
  fully transparent hidden RGB is normalized to black for the distance blur and
  excluded from detection. Source pixels/compositing and persisted controls are
  unchanged. Opaque-input distance behavior is unchanged.
- Added three Rust regression cases: opacity-independent key detection (including
  8/16-bit alpha minima), semitransparent bounds/source preservation, and hidden
  RGB invariance under blur. They have **not run** in this environment.
- Python arithmetic reproduced the old formula's missed green pixels and the
  corrected expected mask. See docs/validation/offline-alpha-math.json and
  offline-alpha-review.md. This is supporting math, not a Rust/AE test result.
- No new installer/AEX, product version, reference parity claim or return archive.
  Existing released Preview 1 files are unchanged. Prior tests/build evidence
  describes the prior source only; it does not validate this edit.
