# Motion presets and CPU verification

Choose **Settings and Diagnostics → Manage Presets**, then search for **Motion**. Apply loads the full preset. Use **Apply Look** to preserve your existing detection settings. The six entries are read-only and occupy no personal slots. Duplicate an entry before editing it. The source also contains an importable pack at `assets/commercial-motion.json`. Importing the pack creates personal copies.

| Preset | Use | Treatment |
| --- | --- | --- |
| Subpixel Chrome Trace | Bright accents on products | Cool 0.75 px brackets, fine cyan trails over eight frames |
| Broadcast Clean Strobe | Broadcast IDs | Numbered white frames with amber markers and a four-sample dotted trail |
| Micro-Luma Echo | Pin lights and specular details | Restrained neutral dots, 16 samples, no text or boxes |
| Kinetic Edge Wire | Moving high-contrast shapes | Lime markers, speed readout and fine connecting arrows |
| Anamorphic Scan Drift | Wide compositions | Long horizontal dashes, four-frame stabilization and 16 sampled positions |
| Minimal Editorial Glitch | Editorial title layers | Open white brackets, small warm markers and a short dashed trace |

The names describe the graphic treatments. Motion follows detected regions. Strobe uses separated samples and never flashes the whole frame. The luminance-inspired treatment keys near white with the existing color-distance control. Select your Key Color and check Show Mask before judging a shot.

## Reproduction

Run `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`. Run `python tools/benchmark_uhd.py --rounds 3` for the release-mode CPU suite. Outputs go to target/uhd. Each round verifies the eight original extended cases, four additional 3840 × 2160 and 6144 × 3456 cases and the reference PPM. The motion driver discards one warmup, measures each stage separately, and checks every output. The mask and pixel hashes use the original FNV recurrence over integer samples and raw float bit patterns. Timings are wall-clock medians, with no machine-specific pass threshold.

For paired measurements, copy only examples/benchmark_motion.rs to the supplied 4.7.5 tree. Build the two release examples benchmark_motion and benchmark_core there. Add `--paired PATH/TO/BASE/target/release/examples` to alternate order across rounds. Use matching hardware, toolchains and load. R2 reference numbers from other machines are hash oracles only.

The temporal echo path associates tracks and composites their trails. The edge trace path finds eight-connected components of the threshold mask. Sorted candidates keep the original index tie break. Scanline spans preserve scan order and partial edge cells. Mask workers process disjoint bands. No persistent pool, host call on workers, new AE parameter or animation checkout was added.

## Host acceptance

Close After Effects before running the standalone x64 installer. In a disposable project check the six presets, Apply Look, undo, the factory reset, a saved personal library, and moving targets at 8/16/32 bpc. Repeat with an offset ROI, half-resolution preview and cancellation. Follow HOST_CHECKS.md for cleanup and the outstanding post-Null crash. The core suite cannot validate the AE lifecycle.
