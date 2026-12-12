# After Effects acceptance

## Astra R1 qualification on Windows x64

Run each row on a disposable project copy and capture the exact AEX SHA-256, AE build, Windows build, project working space, pixel aspect ratio and render settings. Keep the known-good plug-in available for comparison. Load only one plug-in with this match name per AE process.

| Host | Evidence before release | Current status |
|---|---|---|
| AE 2025, 25.6 | SDK baseline. Verify discovery, old AEP streams, frame comparisons and the Null regression. Test other 25.x builds separately. | Pending |
| AE 2026, 26.x | Repeat on the production patch level. Check interactive preview, queued render, cache invalidation and cancellation. | Pending |
| AE 2027, 27.x | Check actual SDK and suite availability on the target build. Repeat all tests before adding a compatibility claim. | Pending |

1. **Start with the nine-Null crash.** Use a disposable comp with nine separated regions. Create the Nulls once, wait through several idle cycles and verify nine layers, one undo step, no second submission, no modal success loop and no crash on Undo, Redo, project close or exit. Capture crash logs and the last report on failure. Repeat with scripting disabled and while cancelling a full-range job.
2. **Check project persistence.** In an issued v4.7.5 project use separate instances with Cyrillic, emoji, multiline labels, a template and an installed font. Reopen, duplicate, copy/paste, reset, undo and save a new copy. Compare exported settings and each resulting string. Reopen that copy in a separate session of the issued build. Check the parameter UI and defaults after each step.
3. **Compare the same frame at 8, 16 and 32 bpc.** Include exact 8-bit picker values with threshold zero, 16-bit white at 32768, float negatives and HDR values above one. Check straight and premultiplied interpretations of the same source, fractional alpha edges and a downstream effect that requests RGB at zero alpha. Untouched RGB must survive. A translucent overlay must not expose hidden color.
4. **Compare full renders with crops at the same scale.** Use a 1921 × 1081 comp with an upstream expanding effect and a translated input. Put two detected regions on opposite sides of a narrow ROI. The connection across the middle must match the full render. Exercise disjoint requests, a one-pixel border, negative origins, animated origin changes and an adjustment layer with no input. Repeat for full, half, quarter and asymmetric X/Y resolution. Check upper/lower fields and alpha-only requests separately.
5. **Check the render lifecycle.** Scrub forward and backward across the layer in-point while using 16 history frames. Compare cold-cache frames in shuffled order with sequential renders. Cancel during blur, during a history checkout and during output. Force a bounds-only query, then unload. Monitor outstanding receipts, process memory, worker count and errors after repeated cycles.
6. **Check both build routes.** Run the Windows test suite including the synthetic callback tests, LoadLibrary check and installer lifecycle. In AE compare preview and render queue output with host MFR enabled and disabled. The plug-in keeps MFR and GPU capability flags off. Record failures separately from cross-link results.


## v4.6 full-range bake/export — native host checks pending

- Retest nine-region post-create crash first: silent success,diagnostic status,
  no reentrant duplicates,idle stability and shutdown guards.
- Five-second Work Area at25fps:125 frames,first/last keys,per-object In/Out,last
  detection+one frame,single-frame objects,reappearance. Layer trims/29.97fps,
  gaps0–3,min samples,stride2/3/5 preserving endpoints,detection quality1–6.
- Separate crossing blobs,noise,abrupt motion,merges/splits/cuts; no perfect ID
  guarantee. Upstream image excludes this effect's overlays and retains prior effects.
- Animated key/threshold/blur/quality/min area; transparent/partial worlds,origins,
  signed rowbytes,8/16/32bpc/HDR; animated/parented/3D transforms,reverse/stretch/remap.
- Cancel/Escape during frames/render/final serialization:no scene changes,checked-
  in receipts,restored owner/focus. Stale/deleted source rejection before idle.
- Undo/Redo,rollback,repeat,caps,old projects/defaults/presets/fonts/Style Studio,
  queued/running shutdown,DPI. Snapshot imports trim; legacy remap guard stays.

- Full-range Export Animation: CSV/JSON/JSX clocks, stride/endpoints, raw speed
  units, appearance/death boundaries and selected source for manual JSX. No new
  layers from Save/Cancel. Cancel writing/verification preserves prior bytes;
  disk-full/locked path failures show an error without claiming Saved.
- Nearby contested targets: no gratuitous third Null where two admissible
  previous tracks can continue; still inspect merged/occluded regions manually.


Status: **user reports v3 working; v4 not run in After Effects here**. v3 fixed the
reported duplicate-backup installer layout. The user has not supplied a detailed
AE version/bit-depth/render/migration matrix.
Automated core tests and Windows builds do not establish host acceptance.
Run on a saved copy of a project. Record AE version/build, Windows build, GPU
and driver, color space, preview resolution and bit depth.

1. Close AE, install the setup, reopen AE and find Effects > Nasaat > GlitchTrace.
   About should show GlitchTrace v4 and Made by Nasaat.
2. In a 640x360 composition, precompose two separated green shapes on an opaque
   black background. Apply the effect to the precomp. Set Key Color green,
   Detection Quality Extreme and Threshold 10. Show Mask should isolate them;
   disable it and expect two frames and XY labels.
   Also test a green shape over transparency, with opacity changed **inside the
   precomp** to 100%, 50% and 25%, leaving the outer effect layer at 100%.
   Keep Blur Strength 0. The shape's bounds should remain the same at all three
   opacities. An opaque black precomp background would composite the green before
   detection and is not equivalent to this transparent-input check. With all
   graphics disabled, output must retain the source opacity and RGB. This is a
   pending AE regression check for the built alpha fix. Its pure-core
   regression tests passed; this is not yet a passed AE test.
3. Toggle each of boxes/text/markers/connections independently. Set opacity,
   thickness and fill to 0 and verify zero remains zero. Test Dot, Plus, Cross,
   gaps, negative/zero/positive curvature, dashes and filled/outlined arrows at
   start/middle/end. With >=3 regions verify the closing connection.
4. Alpha Layer: only the graphics should remain over AE's checkerboard. Check
   semitransparent edges over bright and dark backgrounds for dark fringes.
5. Switch the project to 16 bpc; compare detection/appearance. Switch to 32 bpc and test HDR/negative RGB; the new SmartFX adapter must
   preserve float values without integer clamps. Test ROI/full renders against
   one another, including preceding buffer expansion and negative origins. This
   path is compiled and core-checked, not yet verified in AE.
6. Test full/half/quarter and asymmetric preview resolution, objects against each
   layer edge, empty/transparent footage, very small layers and cropped bounds.
   Output is intentionally limited to source bounds; outside labels can clip.
7. Save/reopen, duplicate instances with different settings, undo parameter
   changes, scrub out of order and render the same frames twice. Capture ordering
   or coordinate differences. MFR support is not advertised.
8. Try large blur values, 4K, dense regions and >512 separated regions. Cancel
   during processing. AE should remain usable; record render times and any error.
9. Click Copy Diagnostic Report immediately after reproducing a problem. Paste
   it into text. Verify version/build, frame dimensions, depth and original error.
   Separately run glitchtrace-diagnostics.exe from the installed plugin folder.
   The standalone setup has no Start menu entry.
10. Close Adobe apps and run v4 over v3 (and the earlier faulty v2 layout), including a reproduction with
    GlitchTrace/Backups/GlitchTrace-1793823851867863100/GlitchTrace.aex. Confirm
    one active GlitchTrace AEX and no duplicate warning on AE startup. Recovery
    must be outside Adobe under ProgramData/Nasaat/GlitchTrace/Recovery, with
    .aex.bak files matching the prior AEX. Repeat install: unchanged files skipped,
    no new duplicates. Test a per-AE copy as well. Other effects must survive.
    Check clean install separately, then removal with edited documents retained.

For side-by-side parity testing use the exact supplied reference SHA described
in REFERENCE_ANALYSIS.md. Do not compare against Tracery 2 or another release and
attribute differences to this reference without recording that change of input.

11. Text > Edit Text / Text Background: Edit Text, apply/cancel/Escape/close, empty text,
    Cyrillic, multiline, ampersands, long lines, font scale extremes. Check the
    independently enabled background, 0/100 opacity, X/Y padding and radius.
    Toggle Coordinates/Custom Text, duplicate instances, undo, save/reopen,
    render out of order. Load a Preview 1 project and confirm old controls and
    coordinates/default appearance are preserved. Check dialog keyboard/DPI.
12. Standalone setup: clean install, prior Inno Preview 1 update, repeat install,
    AE/Premiere/Media Encoder open (Retry/Cancel, no forced termination), two
    concurrent setup instances, blocked AEX, backup/rollback and uninstall with
    modified documents. Recovery must remain outside every plugin search root.
    The standalone helper does not replace the prior Inno uninstall registration
    or add an Apps entry. Linux transaction tests and compilation do not pass
    these Windows lifecycle checks.

13. For the retained v2 performance change compare blur off/8/100, zero-opacity fills,
    distant/overlapping boxes and labels, masks, alpha, HDR and cancellation.
    Measure on fixed real AE inputs/hardware; synthetic Linux timings do not
    establish AE/GPU throughput. About/reports/file properties should show v4/4.0.0.

14. v4 settings actions: vary every control including zero opacity/width/offset,
    coordinates/custom mode, hidden stored Cyrillic/multiline text. Copy Current
    Settings must describe the selected instance at the UI current time (not a
    global last-render instance), with no pixels/paths/footage or animation curves.
    Text disabled or mask preview must not force GDI rasterization for Copy.
15. Save as My Default; change values and Apply My Default. Check every scalar,
    color, popup, toggle and text. Undo should restore the preceding values. With
    stopwatches on, check current-time keyframe behavior. Restart AE and apply to
    another instance: the saved preset survives, applied explicitly by the button.
    New instances/AE Reset intentionally retain factory values; no automatic user
    default application is claimed. Clear removes only the saved default file.
16. Corrupt/truncate/oversize MyDefault.json or make it unwritable. Show an action
    error, retain existing values and don't erase the previous file on failed Save.
    An invalid oversized text raster must fail before Apply changes any parameter.
17. Open an actual v3 project saved before v4, with all factory values plus a second
    effect containing non-defaults/keyframes/custom text. Verify values, ordering,
    curves/text and visual output after regrouping. Save/reopen, duplicate and Undo.
    Exercise full/half/quarter, text resize/recolor/disable, mask mode and cache
    eviction with >8 different labels. No shared mask may be mutated across frames.

## v4.1 common defaults and preset acceptance

Not run in this receiving Linux environment. Record AE/Windows versions, depth,
preview scale and exact setup/AEX hashes with results.

- Add a fresh effect and press AE Reset: copy settings and compare all fields
  with assets/factory-default.json, excluding release-version metadata.
- Alter values, then Restore GlitchTrace Default; repeat through the pinned
  manager row. Verify the full snapshot, raw text, effect Undo and animated keys.
- Save at least three presets, Unicode names/text, close/reopen AE, Update,
  Rename, Duplicate, Delete/Undo, keyboard Enter/list double-click, Cancel/Close,
  high DPI, narrow Effect Controls. Built-in edit/delete must stay disabled.
- Copy Selected/Paste as New and Copy Current/Paste Settings across instances;
  invalid JSON, wrong effect, oversized/invalid clipboard and unavailable clipboard
  must report an error without altering settings or existing preset files.
- Two manager windows: stale saves/Undo fail clearly and preserve newer data.
  Matching updates should not consume Undo. File-access errors retain prior data.
- Existing v4 MyDefault imports as its own row, with original bytes retained.
  An intentionally empty saved list must not reimport it on the next open.
- Open v3/v4 projects with every old default untouched, omitted values,
  non-defaults, animation, label data and expressions. Compare explicit values
  and renders before/after. USE_VALUE_FOR_OLD_PROJECTS alone is not acceptance.
- Install v4.1 over the real previous install, repeat, check one active GlitchTrace
  AEX and external recovery. User-data presets must survive updates/removal.

## v4.2 typography and temporal acceptance

Not executed in this Linux receiving session. Use the exact final AEX/setup hash
and record Windows/AE build, depth, preview scale, render order and source.

- Seven positions, three alignments, offset signs, 0/100 opacity, all styles and
  accents, 4 fonts/Bold/Cyrillic/multiline, frame boundaries, overlap cases,
  style thickness, large text, all readouts/precision/coordinate steps, max labels
  and minimum area at full/half/quarter and asymmetric scale.
- Manage Presets: four built-in Text Looks preserve detector/graphics/custom text.
  Apply to animated/expressed controls: only differing values should change.
  Reopen/import v4/v4.1 named presets and common JSON; common default stays exact.
- Toggle Text/Custom/Boxes/Gaps/Markers/Lines/Dashed/Arrows/Stabilization and
  scrub animated switches. Contextual UI must retain values and avoid recursion.
  Verify the smaller drag ranges and larger manual entries at high DPI.
- Stabilization scopes/strength/history/distance: stationary jitter, continuous
  motion, occlusion, splits/merges/crossings, appearance/disappearance and cuts.
  Record bounded association failures honestly; no persistent-ID claim.
- Render first/middle/end/negative times, reversed and remapped layers. Purge RAM,
  render shuffled/repeated frames, duplicate instances with different settings.
  Compare outputs. Edit an earlier upstream frame/parameter and confirm dependent
  cached frames invalidate. Static sources and held frames must stay deterministic.
- SmartFX full-frame input plus narrow output ROI, negative/changing upstream
  origins, expanded bounds, 8/16/HDR32; legacy path; missing source, no output,
  cancellation and checkout/checkin error precedence. No old frame is retained.
- Time 1080p/4K/dense clips with smoothing off/1/2/4 inputs; record AE throughput
  and memory. No measured acceleration or GPU/MFR claim follows from cross-build.

## v4.3 template, export and motion acceptance

Not executed here. Record exact setup/AEX hash, AE/Windows build, source, depth,
preview scale and frame order. Node JSX checks are contract simulations only.

- All 12 Label Content choices; old first two and legacy Data Format projects;
  independent custom/template text; variables, :0–:3 precision, Cyrillic, multiline,
  literal braces, invalid drafts, expanded-size bounds and glyph-budget errors.
- Static footage with {frame}/{time}: scrub/purge/cache; dynamic flag invalidation,
  source reversal/remapping, non-integral times, zero step and duplicated instances.
- Trail modes/fade/color/width/opacity, velocity vectors/scale, speed px/s vs px/frame,
  stop vs missing measurement, 1/2/4/8/16 frames, cuts/disappearance/crossings, quality,
  minimum area, smoothing scopes, hidden consumers, cancellation and 4K memory.
- Native export Save dialog: all three formats, Unicode paths, missing extensions,
  overwrite prompts after auto-extension, cancellation, locked files and write errors.
  Reconcile current/recent detected/displayed values with the rendered effect;
  validate negative/changing input origins, full/half/asymmetric preview scaling.
- UI event clocks: time_step/local_time_step zero, composition rate/stretch/reverse,
  fallback conversion calibration and composition timestamp metadata. No guessed FPS.
- Import actual generated JSX with the matching source layer selected: 2D/3D,
  parent/scale/rotation/pixel aspect, forward/reverse stretch and trims, sorted keys,
  comp-time metadata, no selection/remap guards, Undo and error rollback. Existing
  layers must be unchanged. Test CSV in Excel and JSON/CSV missing/zero values.
- Reopen v4.1/v4.2 projects/presets with old values/keys/expressions; hidden Output
  groups must not appear and Graphics Only must retain its original value/ID.
  Roundtrip new text/template arbitrary streams, Copy/Paste/defaults/named presets.
- Installer upgrade/repeat/duplicate cleanup on Windows; actual LoadLibrary and
  new OS imports; native GDI/dialog stress. GPU remains off; follow GPU_ROADMAP.


## v4.4 fonts, Style Studio and direct Null creation

- Open old v4.3 projects and older snapshots: all parameter values/raw text retained;
  common defaults exact and original pixel data labels unchanged until font action.
- Every Label Content (coordinates/speed/index/size/etc): Choose Installed Font and
  four quick families/Bold work; family saves/reopens/Copy/Paste/named presets.
  System Font for Data off restores pixel appearance. Missing fonts use Windows
  fallback; test Cyrillic/multiline, long text and memory/cancellation boundaries.
- Top-level Studio: all six pages, sliders and exact fields (zero/negative/decimal),
  color/font pickers, text/template dialogs, tab/keyboard/focus, dark rounded paint,
  100/150/200% DPI/narrow displays. Parent remains paintable while pickers are open.
  Sample preview is explicitly separate from the composition. Apply commits entered
  fields (including keyboard Apply); Cancel/close leaves every value unchanged;
  Reset Look preserves detection/raw text; one native parameter action is undoable.
- Create AE Nulls: known source/comp IDs resolve with no selected layers and with a
  different active viewer. Current Frame creates one sample; Recent Motion Window
  creates sorted keys up to 16 previous frames. Test transforms/parents/3D source,
  upstream effects/origins, stretch/reversal, time mapping, missing/cut regions.
  Undo removes the new set, repeat creates a new set, failures remove partial new
  layers, existing layers remain. Remapped source is refused before mutation.
- Manual JSX still works from file with original layer selected. Test unavailable
  scripting/registration feedback and native sampling/save error cleanup. No hidden
  auto scene mutation occurs from render, preview, font or preset operations.


## v4.4.1 Create AE Nulls crash regression

- Preserve/save a project copy. Reproduce the user's nine-region input with the
  same AE version/source, then verify the new build reports 4.4.1. One click must
  create one correctly positioned set after the effect callback, without a success
  popup, crash or repeat creation during later idle/renders/scrubbing.
- Test current/recent modes, transforms, unrelated active viewer, Undo/Redo, repeat
  explicit click and quick double click while queued. Pending/running clicks must
  not enqueue a second job; one Undo removes one new set. Manual JSX unchanged.
- Force missing layer/time-remap/script failure: partial new layers rollback,
  failure reports once, subsequent idle does not retry. Queue then close project/
  delete target/shutdown: no stale effect/world pointer use or unrelated mutation.
- Copy Diagnostic Report includes the last Null action/result/error. Confirm the
  installed module and collect AE crash dump/stack if the failure persists; a last
  RenderThreadExecutor log line alone does not establish root cause.
