# GlitchTrace v4 — settings, defaults, UI order and text-cache review

## User report and change

The user confirmed that the native file download succeeded and v3 works. This is
practical user feedback, without a detailed host/version/bit-depth matrix. It does
not validate v4. v4 adds Copy Current Settings plus an explicit Save/Apply/Clear
My Default workflow, regrouped native controls and immutable text-mask reuse.

Copy captures the selected instance at the UI current time, including inactive
controls and raw Unicode text. Schema-1 JSON excludes preview scale/origin, image
buffers and raster caches. It captures values, not animation curves or footage.
The same snapshot format is used for My Default. Save is verified/atomic under
LOCALAPPDATA; size/format/ranges/text are validated; failure preserves prior files.
Apply is only in USER_CHANGED_PARAM, validates target types/text raster before
editing, then marks all values changed. Undo/current-time keyframes need AE checks.

**My Default is explicit Save/Apply. Automatic application when adding the effect
is not implemented.** Factory Reset and new instances retain issued defaults.
Changing factory defaults may alter old projects with omitted default values;
unsafe writes from SequenceSetup, UpdateParamsUI or render were not introduced.
This tradeoff is stated in the native messages, install notice and README.

## UI compatibility

Detection → Bounding Boxes → Text (Text Background) → Center Markers → Connections
(Arrows) → Output → Settings and Diagnostics. All 57 issued persisted names/disk
IDs and 42 scalar factory contracts are frozen and checked. Pinned after-effects
0.4.0 hashes Debug names through Murmur3; enum names are preserved. UI registration
order is independent of disk identity. Text arbitrary-data schema remains 1.
The appropriate group-collapse PiPL/runtime flag is declared. Actual old-project
migration, animation and opened/narrow UI acceptance require host verification.

## Optimization

A bounded eight-entry / 8 MB LRU reuses immutable Unicode alpha masks keyed by
exact text/font scale; frame plans share Arc data. Text disabled/Show Mask skips
GDI rasterization. Cache failures do not poison other entries; evicted masks stay
valid for in-flight plans. Pure-core output is unchanged across eight comparisons
with the issued v3 source: blur off/on, Show Mask, graphics-only alpha, dashes,
arrows, fill, custom text/background. Full output vectors and region counts match.
See v4-render-comparison.json. No GDI/AE timing or GPU/MFR throughput claim.

## Executed checks

- 40 Linux Rust tests: the 32 prior cases plus 4 snapshot/default validation/IO,
  3 cache reuse/eviction/failure cases and 1 frozen persisted-identity test.
- Factory contract gate: all 57 prior names and 42 scalar contracts preserved.
- Format and Linux/Windows-target clippy with warnings denied passed.
- Windows test executables compiled; actual Windows x64 AEX/diagnostics/setup linked.
- Actual AEX x64 exports, registration/PiPL and native 4.0.0 metadata verified.
- Real v3 → v4 AEX Linux filesystem update: two old duplicate copies retired,
  three exact external .bak snapshots, one active AEX; repeat is a no-op and
  removal preserves recovery. This is not Windows installer execution.
- ZIP creation supports pre-1980 dependency-source timestamps; package CRC,
  unique entries, matching payload bytes, embedded AEX and setup's own native
  VERSIONINFO are inspected before delivery. SHA256SUMS records final products.

AEX SHA-256: `5aaae91a1eb3d5cbc7d75d621cd3e8fa0f9f2a285cbdbc332de34cf6d0463a5c`.
Build source ID: `offline-source:7f5a7ca1bf86b2738d80`.
Public v4 / Cargo 4.0.0 / PiPL Release 4.0.0 / Windows 4.0.0.0. Earlier issued
assets retain their exact bytes. No GitHub work or full source-return archive.

## Recovery and remaining checks

Source was restored from prior saved-file indices after scratch reset. Exact
76 dependencies were re-vendored; official Rust/MinGW tools restored. Previously
unchanged clipboard/license collector sources were reconstructed; standard license
texts omitted by crate packages were preserved from the issued v3 package. Current
source, metadata, fallback notices and build evidence are saved as individual files.
Private original-reference/preferences archive is unavailable in the restored
workspace; this does not block independent v4 work or authorize a parity claim.

Actual v4 Windows/AE actions, clipboard, native GDI, UI layout, Undo/keyframes,
old-project migration and installation acceptance are unrun. Use HOST_CHECKS v4.
Reference fidelity, automatic initialization and GPU/MFR remain open. No 100%
completion or accepted-baseline claim. Deliver native Library URLs, the route the
user confirmed works, rather than repeating failed sandbox download links.
