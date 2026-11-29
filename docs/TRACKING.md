# Track animation into AE Nulls — v4.6

1. Set Key Color / Threshold; check Show Mask to see detected regions.
2. Set Work Area around the animation (AE B / N), or choose Analyze Range > Layer
   In / Out. Both ranges clip to the source layer and comp duration.
3. Choose **Track Animation > Track & Create Nulls...** near the top of Effect
   Controls. No manual export, source selection or script import is needed.
4. Wait for progress. Cancel / Escape discards analysis without creating layers.
   Button cancellation can wait for the current upstream frame; Escape is also
   checked by the synchronous render callback.
5. Each object lifetime gets a 2D GlitchTrace_### Null. Default: a Position key
   at every detected composition frame. In/Out starts at first detection and
   ends one frame after the last, clipped to range. A one-frame object has one
   key and one-frame lifetime. One Undo removes the import. Repeat adds a new set.

| Control | Meaning / default |
|---|---|
| Analyze Range | Work Area (default) or Layer In / Out |
| Keyframe Step | Every Frame; 2/3/5 reduce saved keys, while all frames are still analyzed and first/last keys retained |
| Coordinate Source | Displayed (Stabilized) follows optional label smoothing; Detected uses raw centers. Shared with snapshot exports |
| Match Distance (px/frame) | 80 layer pixels per frame around predicted position. Raise for fast motion; lower for crowded objects |
| Predict Motion | On: constant-velocity estimate from last two detections |
| Allowed Missing Frames | 0: disappearance ends the track. Optional1–3 bridge brief gaps, interpolating actual observations |
| Minimum Track Samples | 1: retain single-frame objects. Raise to reject short tracks; counts detections, not missing frames |

IDs are deterministic and persist within this analysis. Distance and area gates,
velocity prediction and overlap preference make one-to-one associations. A new
appearance after an expired lifetime gets a new ID. This is color-region matching,
not optical flow/semantic recognition: merged/occluded/identical crossing blobs
or cuts can still change identity. Split Work Area at cuts and filter noise with
Minimum Region Area. Visual render labels/trails keep their bounded/stateless IDs.

Native sampling renders upstream of this exact effect, excluding its graphics,
using full-resolution rational comp frame times. Animated Key Color, Threshold,
Blur, Quality and Minimum Region Area are sampled each frame; other settings are
captured at the click. Signed rowbytes/origins and premultiplied8/16/32bpc worlds
are supported; only valid receipt pixels are read. One pixel buffer is reused,
with sparse observations retained instead of frame histories.

Receipts are checked in before the next frame. Owned native options/streams are
disposed before scene mutation; no borrowed PF pointers survive the effect
callback. Source/project IDs and change timestamp are validated before analysis
and again before mutation. All imports execute from AEGP idle, retaining v4.4.1
callback/module guards and locked native script response copies. Success is silent;
Copy Diagnostic Report includes the last result. No automatic retry on failure.

source.toComp is evaluated at each sample time: animated transforms/parenting,
stretch/reversal and full-bake remapping carry explicit comp times. A3D source maps
to projected2D Nulls. Keys are linear. Null layers remain listed in the timeline,
but their active In/Out follows detection lifetime. Rerun after source edits.

Limits:30000 frames,4096 total lifetimes,one million observations,32 million pixels
per frame,128MiB generated script. Bake-cap errors abort without partial import.
Existing detection remains capped at512 regions/frame. Shorten range/increase
Minimum Region Area for analysis caps; key stride reduces script size. Minimum
sample filtering occurs after analysis.

Settings and Diagnostics > Coordinate Export retains Current Frame / Recent Motion
Window (up to16 prior inputs), CSV/JSON/manual JSX and Create Snapshot Nulls. Those
are still snapshots; imports now trim to their sampled lifetime too. Legacy data
without complete comp clocks still guards Time Remapping. For full animation use
Track Animation. Full-range interchange is available through Track & Export Animation below.

Portable/Node tests and a real Windows x64 build establish source/contract/link
validity. Native render, progress/cancel, remap/transform projection, host Undo
and the earlier post-create crash need actual Windows/AE checks in HOST_CHECKS.
No Windows/AE execution is claimed in this build session. Renderer remains CPU.

## Full-range file export — v4.6

Use **Track Animation > Track & Export Animation...** after setting Analyze Range,
Keyframe Step and the other tracking controls. Analysis runs first; then a native
Save dialog offers CSV, JSON and AE Null JSX. Cancel discards this result. No scene
layers are created by exporting a file. To create Nulls immediately use the
existing Track & Create Nulls button instead. Use the original source layer when
running a saved JSX through File > Scripts > Run Script File.

Both actions use the same association, filters, comp frame clock and per-object
lifetimes. Keyframe Step controls file samples too; endpoints and original In/Out
are retained. Default Every Frame exports every detected frame. Missing frames
remain missing samples; allowed gaps are not invented detections. Smoothing is
optional via Coordinate Source; velocity uses raw detected movement, measured in
layer pixels per composition second. Layer transforms/projection are applied by
the Null importer, not baked into CSV/JSON layer coordinates.

Full-range CSV uses comp_time/comp_frame plus in_time/out_time. Legacy snapshot
CSV keeps its issued source_time/source_frame columns. JSON adds analysis_range
with first_frame, frame_count, frame_duration, end_time and sample_step; empty
speed is distinct from zero. Full-range comp-clock exports support remapped
sources; legacy snapshot guards remain where the comp clock is incomplete.

CSV/JSON/JSX saving streams to a same-directory pending file, flushes it and checks
it exactly against a second serialization, then replaces the chosen destination.
Cancel during writing/verification preserves an existing destination; no output
is reported saved before successful replacement. A cleanup failure is reported.
JSX retains its 128 MiB cap. CSV/JSON need space for a full pending file but do not
keep a complete output string/readback in memory. The in-memory observations and
all existing analysis caps still apply. No automatic retry or resume is offered.

Nearby contested matches now use deterministic alternating-path repair to retain
as many admissible existing tracks as possible. Greedy choices are kept where
there is no conflict. Motion/size/distance gates still apply; ambiguous merges,
identical crossings and cuts still need review. This does not add visual shot IDs.
