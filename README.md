# GlitchTrace

Canonical source is at **v4.6.1** (building on the integrated Account B v4.6
source with bugfixes, CPU/tracking optimizations and Win32/JSX hardening).
See [release notes](docs/RELEASE_NOTES.md),
[integration record](docs/validation/integration-2026-11-29.md) and
[project state](PROJECT_STATE.md). Previously issued v4.6 GNU packages remain
immutable; the reported AE crash after Null creation still needs a real host retest.


## v4.6 animated Nulls and full-range export

Set Work Area around the animation, then **Track Animation > Track & Create
Nulls...**. Every detected comp frame gets a Position key by default. Each Null's
active In/Out follows its first/last detection. Work Area/Layer InOut ranges,
progress/cancel, key stride, prediction, gap tolerance and min samples are included.
One Undo removes the import. Repeat intentionally adds another set.

**Track & Export Animation...** saves the same selected range as CSV, JSON or AE
Null JSX. It includes comp clocks and lifetimes, repairs contested nearby matches,
and streams/validates the file with cancellation before replacing the destination.

[Tracking guide](docs/TRACKING.md) covers exact settings, transforms/remapping,
resource limits and snapshots. Actual Windows/AE execution and the prior post-
import crash retest remain open; renderer remains CPU. Older sections below
record previous features; snapshot Nulls now live under Coordinate Export.


Native After Effects effect that finds color regions and draws boxes, XY labels,
center markers, curved connections and arrows. Made by Nasaat.

**v4.6:** independent implementation of the supplied reference's exposed
feature set. Exact detection, appearance and performance parity have **not** been
verified. The user reports v3 working; v4.6 changes have not been exercised in After Effects. See
[reference analysis](docs/REFERENCE_ANALYSIS.md) for the evidence and gaps.

## Historical v4.4.1 crash correction

The user reports correct Null positions followed by an AE crash after the success
popup. v4.4 executed scene changes synchronously inside the effect button callback.
v4.4.1 queues owned script bytes and performs creation from an AEGP idle hook,
after the effect callback returns. No PF parameters/worlds/effect references are
retained. Pending/running guards prevent duplicate or recursive execution and
failed jobs are consumed without automatic retry. Shutdown cancels pending work.

The success popup is removed. Results/errors are retained in Copy Diagnostic Report;
only a failed queued operation reports a dialog. Native script response buffers
are copied while locked, null/empty buffers are handled explicitly and disposed
as raw AE byte handles. The pinned binding's unlocked string slices/destructor
are bypassed for this path. The shared import script, position mapping, Undo,
settings, fonts, render core and presets remain unchanged. Node/queue/memory checks
and a real Windows cross-build cannot establish that the user crash is gone;
actual AE retest remains open. See validation/v4.4.1-review.md.

## v4.4 Style Studio, system fonts and direct AE Nulls

At the top of Effect Controls, **Appearance > Open Style Studio...** opens a compact
native dark modal window. Six pages (Text, Plate, Boxes, Markers, Lines, Motion)
provide color swatches, sliders, exact numeric fields and a sample preview rendered
by the real core. This is a labeled sample scene, not the composition viewer.
Choose Font / Edit Text / Edit Template are directly accessible. Apply commits only
changed controls/text; Cancel and the close button leave the effect untouched.
Reset Look changes appearance controls, preserving detection and raw text.
Preview updates are debounced; controls and dialogs use keyboard navigation.
Window/buttons/cards use rounded corners. Windows visual/DPI acceptance is unrun.

**Text > Choose Installed Font...** opens the Windows font list for all readouts,
including coordinates, sizes and speed. **Type and Style > Text Font (Quick)** has
four quick choices; choosing a quick font or Bold enables system lettering for data.
**Use System Font for Data** returns numeric captions to the original pixel font
when disabled; Custom Text/Template always use system glyphs. The original default
look is preserved. Chosen family/Bold/scale are saved in projects, Copy/Paste and
presets. Font Scale controls size; named-face fallback follows Windows when a font
is missing. Italic/variable-weight controls are future work.

**Coordinate Export > Create Snapshot Nulls...** creates new 2D Nulls directly
in the effect layer's composition. **Snapshot Range** chooses Current Frame
(single sampled position) or Recent Motion Window (up to 16 previous samples plus
current). Persistent comp/layer IDs bind the exact source even with no selection
or a different active viewer. Source transforms are mapped by toComp. One Undo
group removes the new import; the action never replaces existing layers. This is
baked data: rerun after source/settings changes; a repeat creates a new set.
For time-remapped layers use full-range Track Animation, which records composition times.

CSV/JSON are interchange data for other tools. **Settings and Diagnostics >
Coordinate Export > Export Coordinates...** retains those formats and manual JSX.
The latter creates the same Nulls after File > Scripts > Run Script File with the
original source layer selected. Direct Create AE Nulls needs no intermediate file.
Both routes share one import implementation and bounded coordinate sampling.

The font controls were previously disabled for procedural data by the UI model;
that restriction is removed and data labels now have the matching GDI render path.
New source/host checks and actual binary hashes: validation/v4.4-review.md and
BUILD_REPORT.json. Current backend is CPU; GPU implementation remains staged.

## Continue development from another account

Read [Start here](docs/START_HERE.md) and [AGENTS.md](AGENTS.md), then the current
[project state](PROJECT_STATE.md) and [handoff log](docs/HANDOFF_LOG.md).
The [roadmap](docs/ROADMAP.md) separates baseline fidelity from later text/background
features. Use [sequential coordination](docs/COORDINATION.md); one account writes
at a time. Original reference/AE access must be supplied separately as described
in [reference inputs](docs/REFERENCE_INPUTS.md). Check [release instructions](docs/RELEASING.md)
before issuing another binary. The receiving session does not publish to GitHub.

For archive-only development, see [work without GitHub](docs/OFFLINE_WORK.md).
`tools/Build-Windows.ps1` builds/tests/packages on an available Windows build host;
the private transfer can include vendored dependencies. `tools/Pack-Return.py`
creates a reviewable return workspace only when the user explicitly asks.

## Download and install

The archive-only session supplies a Windows x64 standalone setup named
`GlitchTrace_v4.6_Setup.exe`. This setup was
cross-compiled from the current source. Actual Windows execution/AE acceptance
remain unrun; see the bundled `BUILD_REPORT.json`. The existing public v1-family
release is separate and is not an update of this source.

1. Close After Effects.
2. Run the v4.6 setup and approve the normal administrator prompt.
3. Setup updates the shared Adobe MediaCore/GlitchTrace installation and retires
   identified old copies, including the faulty v1/v2 `Backups` copies. Recovery
   files go outside Adobe, to `%ProgramData%\Nasaat\GlitchTrace\Recovery`.
4. Reopen AE and apply **Effects > Nasaat > GlitchTrace** to a footage/precomp layer.
5. Set **Key Color**, enable **Show Mask**, adjust **Threshold**, then disable it.
6. For custom text open **Text > Edit Text...**. Apply
   selects Custom Text mode. Background color/opacity/padding/radius are separate.

End users do not need Rust, Git, an SDK, a terminal, accounts or activation.
Windows may display an unknown-publisher prompt because the installer is unsigned.
Compare the download with `SHA256SUMS.txt`; code signing is not included.
The installer targets Windows 11 x64; AE 25.6 / 26.x are the initial host targets,
not a tested compatibility matrix. Intel/AMD x64 only; Windows ARM64 is unverified.

For an update, extract `GlitchTrace_v4.6_Portable.zip` and run its included setup;
this also cleans up older copies. Manual copying cannot run the cleanup. For a
manual portable installation use one `GlitchTrace` subfolder only, with no other
GlitchTrace AEX in Adobe plugin search folders. Keep the bundled licenses.

## Version and performance

Current release: **v4.6**, native/package **4.6.0**. Cargo.toml drives About,
reports, native versions, installer and filenames. Use patch updates for fixes
(4.4.1), minor updates for compatible features (4.5) and a major only for substantial
changes. Issued files stay immutable; never rename an old build as a new release.

v2 improves CPU Gaussian-mask processing and avoids full-frame overlay passes
where no graphics were drawn. Two before/after synthetic Linux benchmark runs
retained the same four full-output hashes. See docs/validation/v2-performance.json;
these are local CPU timings, not AE/GPU throughput or original-reference parity.

## Controls

| Group | Controls |
|---|---|
| Detection | Key Color, Threshold, Show Mask, Graphics Only (Alpha), blur, quality and minimum region area |
| Bounding boxes | Enable, border color/thickness, fill color/opacity, gaps and gap size |
| Text | 12 Label Content choices, Custom Text/Template editors, placement, alignment, layout, typography and looks |
| Center markers | Dot/Plus/Cross, color, size, thickness; Motion and Trails window/style/fade/vectors/units |
| Connections | Enable, color/opacity/thickness, curvature, dashed lines, dash/gap lengths |
| Arrows | Enable, size, angle, position, filled/outline |
| Text > Text Background | Enable, color/opacity, X/Y padding and corner radius |
| Motion and Stabilization | Enable, smoothing amount, previous frames, match distance, scope |
| Detection quick toggles | Show Mask, Graphics Only (Alpha), directly beside key/threshold |
| Settings and Diagnostics | Copy/Paste Settings, Manage Presets, Restore GlitchTrace Default, Coordinate Export, diagnostics |

Alpha Layer renders only graphics on transparency. Connections link successive
region centers and close the chain for three or more regions. Detection is
per-frame color segmentation; persistent object identities are not implemented.

Custom text is stored as versioned arbitrary parameter data in the AE project.
Coordinates remain the default for older projects. Long custom lines wrap at
1024 full-resolution pixels; very large labels have explicit bounds. All new
parameters are appended after the released parameters. Host save/reopen and
upgrade behavior must still be checked in AE. The reference's licensing/watermark is not part of this
independent product. The original effect and its saved projects are not replaced
or migrated.

## Settings, common default and named presets

**Settings and Diagnostics > Copy Current Settings** copies a schema-1 JSON
snapshot of this effect at the current time, including custom text and inactive
controls. **Paste Settings** validates that JSON before applying it. Snapshots
contain values, not keyframes, footage or raster data; animated controls may gain
or update a keyframe at the current time. Check host Undo before production use.

The common **GlitchTrace Default** is the user's supplied snapshot, bundled in
`assets/factory-default.json`: white key, threshold 40, quality index 0, white
4-pixel boxes with gaps, text scale 2, Cross markers size 15, dashed connections
and a black 80% text background. All other supplied fields are retained exactly.
New instances and AE Reset use this factory preset. **Restore GlitchTrace Default**
also applies it explicitly. This common preset is independent of personal files.

**Manage Presets...** offers up to 64 named presets for this Windows account:

- **Save Current** captures the effect values at the time the manager opened.
- **Update** replaces the selected personal preset with those current values.
- **Rename**, **Duplicate**, **Delete** and **Undo** manage the list. Undo retains
  up to 16 operations while the window is open, including deleted presets.
- **Copy Selected** copies a portable snapshot. **Paste as New** saves clipboard
  settings under the name field. Enter in the name field saves; double-clicking
  a list row or pressing Apply applies that row and closes the manager.
- **GlitchTrace Default** stays pinned first and cannot be overwritten, renamed
  or deleted. It can be copied, duplicated or applied.

Preset saves are immediate; Close does not discard explicit library operations.
The effect itself changes only on Apply. Preset-list Undo and AE effect Undo are
separate. The manager selects a matching saved preset when it opens.

The list is stored in `%LOCALAPPDATA%\Nasaat\GlitchTrace\Presets.json` using
verified atomic writes, a short OS file lock and stale-window detection. A valid
v4 `MyDefault.json` is imported as **My Default (v4)** if no list exists; the old
file is retained. Personal presets are applied explicitly. Installer updates and
removal do not touch them. Invalid data is reported and never silently replaced.

UI order: Detection, Bounding Boxes, Text/background, Center Markers/motion,
Connections/arrows, Motion and Stabilization, Settings and Diagnostics. All 100 previously issued enum names,
indices and disk IDs stay stable; new controls/groups append to the enum. The v4.1
common factory snapshot remains unchanged. Legacy values are retained for backfill,
but opening older projects with omitted defaults must still be checked in AE.
Do not claim unchanged old-project appearance from a source test alone.

Immutable custom-text masks now use up to **32 entries within the same 8 MB
budget**. Disabled text and Show Mask skip rasterization. Matching preset saves
skip rewriting unchanged bytes and do not consume Undo history. These are bounded
CPU/IO improvements; no measured AE speedup or GPU/MFR support is claimed.

## Text placement, procedural looks and stabilization (v4.2)

**Text > Placement**: Above, Inside Top, Center, Inside Bottom, Below, Left or
Right; Left/Center/Right alignment, Horizontal Offset and Vertical Offset (Up).
Positive vertical values move upward. Keep Labels in Frame accounts for the body,
background and accents. Avoid Label Overlap searches a bounded set of alternate
vertical positions; if none fits, the original position is retained. Maximum
Labels limits captions without removing boxes/markers. Large labels can still
exceed the canvas; no automatic font shrinking or object occlusion model is used.

**Type and Style**: Solid, Outline, Dot Matrix and Scanline glyph rendering;
None, HUD Brackets, Underline, Leader Callout or Data Bars decoration. Style
Thickness controls outline/dots/accents. Data Letter Spacing applies to procedural
readouts. Custom text supports Segoe UI, Consolas, Bahnschrift or Arial, Bold and
multiline alignment. Windows may substitute an unavailable font. Text color,
scale, opacity, background/padding/radius remain independently editable. Opacity
scales text/accents and background passes; it is not post-composite layer opacity.

**Procedural Data** provides Top-left XY, Center XY, Width x Height, Region Index,
Box Area (%), Index + Size and Normalized XY. Coordinates/sizes use layer units;
normalized positions and area use this render canvas. Precision and Coordinate
Step reduce readout chatter. Region Index is current scan order, not a persistent
object ID. Minimum Region Area filters small components before the 512-region
limit; with reduced detection quality, component area is estimated from samples.

Open **Manage Presets** for four read-only **Text Look** recipes: Minimal HUD,
Dot Data, Outline Callout and Terminal. They start from this effect's current
snapshot and change text appearance only, preserving detection and other graphics.
Apply writes only differing parameter values and only replaces changed custom
text. Matching values do not receive redundant change flags/keyframes. Built-in
common reset remains a separate row. Save/Update named presets to retain variants.

**Motion and Stabilization** is opt-in to retain the supplied common default:

- Enable it, choose Smoothing Amount, 1–4 Previous Frames and Match Distance in
  full-resolution pixels. Start with 2 frames and adjust for the actual motion.
- Labels Only, Labels + Markers or All Graphics chooses which geometry is smoothed.
  Coordinates in captions use that smoothed label geometry.
- Each render explicitly samples bounded earlier input times, associates nearby
  regions one-to-one and averages matched bounds. Missing frames/regions, large
  jumps or major size changes end a chain. It never invents disappeared regions.
- There is no hidden previous-render cache. Purging or requesting frames out of
  order uses the same declared inputs. Signed source time steps support reversal;
  complex time remapping and host cache invalidation still need AE acceptance.
- Extra source sampling/detection costs render time. This is bounded geometric
  smoothing, not optical-flow tracking or persistent IDs across a whole shot;
  crossings and similar neighboring objects can remain ambiguous.

Controls are grouped and greyed contextually without changing stored values.
Drag ranges focus on useful small adjustments while valid manual ranges remain.
Every new option is copied/pasted and saved in presets. Schema-1 snapshots without
new fields load neutral defaults; the supplied common snapshot still roundtrips
exactly. New Windows/AE functionality is implemented but not host-validated here.

## v4.3 templates, direct content, motion and coordinate export

**Label Content** now directly selects Coordinates, Custom Text, Center Coordinates,
Dimensions, Region Index, Box Area (%), Normalized Coordinates, Index + Size,
Speed, Velocity XY, Text Template or Frame + Time. The first two entries retain
their issued indices. Coordinates still honors the legacy Data Format control;
other direct choices select their own format. Old presets remain readable.

Choose **Text Template > Edit Template...**. It has its own saved text, independent
of Custom Text. Variables: `{index}`, `{x}`, `{y}`, `{cx}`, `{cy}`, `{width}`,
`{height}`, `{area}`, `{speed}`, `{vx}`, `{vy}`, `{frame}`, `{time}`. Use `:0`–`:3`
for decimal places, for example `R{index}  {width} x {height}  {speed:1} px/s`.
`{{` and `}}` are literal braces; line breaks and Cyrillic use Windows glyphs.
Unknown variables/braces are rejected while the draft remains open. Source and
expanded captions are bounded to 4096 UTF-16 units. A per-frame unique glyph-mask
budget prevents unbounded allocation across many distinct region labels.

Coordinates/sizes are layer pixels, `area` is bounding-box percentage of the render
canvas, and `index` is current scan order. `frame` uses the current PF source
sampling step; `time` is layer/source seconds, not composition timecode. Speed/
velocity use layer pixels per sampled source second, or per sampled frame when
Speed Units selects it. No measurement is shown as `--`; a measured stop is `0`.
Time-dependent captions declare dynamic cache flags even on static footage.

**Center Markers > Motion and Trails**: Solid/Dashed/Dots, 1/2/4/8/16-frame Motion
Window, color, width, opacity/fade, velocity vectors and vector scale in seconds.
Only required historical inputs are fetched. The same deterministic bounded
association feeds smoothing, trails, speed and captions. It ends at missing
regions/large jumps and does not leave a ghost after disappearance. Crossings can
be ambiguous; this is not persistent tracking across an entire shot. Extra frames
cost detection work. Invisible trails/vectors do not fetch unused history.

**Settings and Diagnostics > Coordinate Export** saves CSV, JSON or an AE Null
JSX using the native Save dialog. Choose Current Frame or Recent Motion Window,
and Displayed (Stabilized) or Detected geometry. The recent window is at most
16 samples into history; full-range CSV/JSON/JSX export and direct Nulls are under Track Animation. Native export
samples the selected effect's own input on demand and does not read another
instance's last-render cache. Source clocks are queried/calibrated without a
hardcoded 25 fps. CSV is UTF-8 with quoted text/formula protection; JSON retains
explicit units and missing measurements. Known composition timestamps are included.

For JSX, use **File > Scripts > Run Script File** with the original source layer
selected. The generated self-contained script maps layer centers through `toComp`
at each sample and creates 2D Nulls with linear position keys in one Undo group.
It rejects time-remapped source layers (bake remapping first) and removes created
Nulls if import fails. It never overwrites existing layers. This button saves a
script; it does not automatically modify the project. CSV/JSON retain source times.
Displayed coordinates refer to smoothed caption geometry; labels retain their
actual displayed text even when exporting detected geometry.

**Graphics Only (Alpha)** is in Detection beside Show Mask. The empty Output
header is hidden, with the original non-value group IDs/types retained. New knobs,
templates and content choices participate in Copy/Paste and named presets; the
common supplied factory snapshot remains unchanged. Frame analysis is shared
between drawing/font planning/export; normal rendering releases its mask after
detection. Disabled text avoids formatting inactive templates and rasterization.

**Renderer is CPU.** The researched CUDA implementation/qualification plan for
RTX 5090 is [GPU_ROADMAP.md](docs/GPU_ROADMAP.md). GPU selection/acceleration is a
separate next stage. Diagnostics state the actual backend; graphics-card hardware
information alone does not mean this effect is using it. New Windows/AE paths and
real AE/GPU throughput remain unverified here.

## Updates and recovery

Close Adobe applications and run the newer installer over the existing version.
v3 fixes the old installer's duplicate-effect bug: AE also scanned its backups.
Setup now keeps verified `.aex.bak` recovery files outside Adobe, under
`%ProgramData%\Nasaat\GlitchTrace\Recovery\Update-…`. It identifies old GlitchTrace
AEX files by their persistent PiPL identity in the standard shared MediaCore and
installed After Effects plugin folders. Identified copies are retired, including
old `Backups` and stale staging copies. Other effects are preserved. Custom plugin
locations outside these standard folders require separate inspection.

Unchanged payload files are skipped. Setup stops before replacement if backups or
verification fail, rolls back completed steps on reported write/retirement errors,
and displays the recovery location. It checks running Adobe hosts and prevents
concurrent setup instances; close the listed apps and click Retry. A Windows
execution check is still required for these guards and the update lifecycle.
Recovery files survive uninstall. To restore manually with AE closed, first move
the current binary out of all plugin folders, then copy one recovery file back as
`GlitchTrace.aex`. Never store `.aex` backups under a plugin search root. Project
schemas must also be compatible; a binary backup cannot undo saved project edits.

AE saves the effect's parameters with the project. Preserve parameter enum names
and order when extending the code; they define the binding's persisted IDs.
For the standalone build run `Uninstall-GlitchTrace.exe` in the plugin folder.
It removes only this payload's unchanged files and retains backups/user edits.
An existing Inno uninstall registration is left unchanged; standalone clean
installation does not add an Apps/Start-menu entry. The separate Inno build uses
its normal Apps/Start-menu uninstall route.

## Report a problem

- In the effect click **Diagnostics > Copy Diagnostic Report**, then paste the
  report into the chat or a [GitHub issue](https://github.com/NasaatR/Glitch_Trace/issues).
- For Windows, GPU driver and installed AE builds, run **GlitchTrace > Collect
  Diagnostics** from Start for an Inno installation, or run
  `glitchtrace-diagnostics.exe` directly from the plugin folder. It saves a local text report, opens it in Notepad and
  attempts to copy it. Reports are under `%LOCALAPPDATA%\GlitchTrace\Diagnostics`.
- Add exact steps, expected/actual results, AE build, and a screenshot if useful.
  An external Windows/GPU report does not include the plugin's in-memory error;
  include both reports when possible. Review them before sharing.

The effect has no network client, activation, telemetry or automatic upload.
Diagnostics queries local Windows hardware/AE version information on explicit
request. The last render/error report is in memory and can describe another
instance of the effect; capture it immediately after reproducing the issue.

## Development

The Windows target uses `after-effects` / `after-effects-sys` 0.4.0 (pre-generated
AE SDK 25.6 bindings) and `pipl` 0.1.1. Cargo.lock pins dependencies. No SDK archive
is distributed. Windows builds require Rust stable, Visual Studio C++ Build Tools
with Windows SDK, Python 3.11+, and Inno Setup 6. These are build prerequisites,
not installation prerequisites. GitHub Actions supplies the Windows build host.

```sh
cargo test --locked
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
```

On Windows the library output is `target/release/glitchtrace.dll`; packaging
renames it to `GlitchTrace.aex`, checks PE exports/PiPL, bundles dependency notices
and compiles the installer. Linux core builds remain host-independent. `python tools/Build-Cross.py` adds a
real Windows GNU target link, Windows PiPL resources, target clippy/test compilation,
license bundling and a native x64 standalone setup. It requires Rust with the
Windows GNU target and MinGW gcc/windres, not Wine, GitHub or a downloaded SDK.
The pinned PiPL crate selects resource format from the build host, so the cross
path includes a limited encoder tested byte-for-byte against our own Preview 1
Windows resource. This route does not run Windows/AE; it labels that distinction.

See [host checks](docs/HOST_CHECKS.md), [project state](PROJECT_STATE.md), and
[release notes](docs/RELEASE_NOTES.md). CPU rendering implements legacy 8/16 bpc and SmartFX 8/16/32 bpc with HDR RGB
preserved. GPU and MFR are not implemented or advertised. Large blur kernels and dense
regions can be slow. Output is clipped to the source layer bounds.
