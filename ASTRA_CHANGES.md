# GlitchTrace v4.7.5 · Astra R1

**Source overlay for review · 12 December 2026 · Windows x64 CPU SmartFX**

This patch fixes unsafe native data handling, separates global detection from output tile writes, and reduces CPU and memory costs. All four benchmark scenes retain their output hashes. Native After Effects qualification is still open, including the reported crash after nine Nulls.

## Apply the patch

1. Start with a clean copy of the supplied `Glitch_Trace.zip`. Its SHA-256 is `4880ef766ae8f2243553712f1b921d4887cd2b5a45c6cdb7fcef4df968b954fe`. The archive contains 191 files at the repository root.
2. Extract `Glitch_Trace_astra_r1.zip` over that tree, beside `Cargo.toml`, preserving paths and replacing matching files. No deletions are required. The patch excludes executables, installers, compiled libraries, generated build reports, Cargo caches and unchanged sources. The nested `tools/es3/acorn/dist/acorn.js` is the required, pinned parser source.
3. Run the checks below. Keep the clean tree for A/B testing and rollback. Close After Effects before switching builds. Use a disposable project copy until migration and undo pass.

The overlay retains v4.7.5, match name `Nasaat GlitchTrace`, category, 134 parameter identities and ordinals, 83 settings, factory JSON, installer AppId, PiPL 13.28 and pinned SDK bindings. Assign a new coordinated release version before publishing any binaries. Do not overwrite an issued release.

## Audit findings and changes

| Priority | Risk in the supplied tree | Change and regression coverage |
|---|---|---|
| High | An opaque AE handle contained a Rust value with heap ownership. The 0.4.0 generic SCAN path treated input as an unbounded C string and FLATTEN inspected the other union arm. | `src/host/arbitrary.rs` and `src/host_value.rs` use a bounded, typed byte payload, scoped locks and explicit transfer. The disk format remains bincode legacy. PRINT and SCAN use JSON with bounded lengths. Tests exercise Unicode, bad tags, truncated, oversized and malicious lengths, malformed templates and legacy bytes. |
| High | A guessed depth, unchecked native stride or a checkout larger than its initialized rectangle can corrupt a row or read outside valid pixels. | `src/pixels.rs` validates layout and clips each row before access. SmartFX checks the WorldSuite2 format against the requested depth. The upstream tracker uses the same adapter. Tests include unaligned subworlds, reversed rows, odd padding, sentinel bytes and all legal integer levels. |
| High | Pixel checkouts, pre-render storage, legacy parameters, native script handles and callback returns have different ownership rules. | A single shared frame plan remains AE-owned until the delete callback. Checkouts use one matching cleanup, with primary error precedence. Output pointers are written without assuming prior initialization. Aliased script results are freed once, including on unwind. |
| High | Whole-frame detections and negative layer origins can shift or disappear when an output tile is treated as the analysis domain. | The render plan separates the maximum layer canvas, the valid dependency and the requested output. Synthetic checkout failures, independent input origins and a connecting line spanning three tiles are covered. |
| Medium | An 8-bit key and a pixel of the same color can differ by one rounding step at zero threshold. Blending over transparent pixels can reveal hidden HDR color. | Match the picker division exactly across all 256 values. Preserve untouched hidden RGB. Composite new coverage over transparent black when alpha is zero. |
| Medium | Float preview rounding can add an edge column. Intermediate timestamp overflow can drop a valid prior frame. | Integer ceiling per axis, wide signed time arithmetic, tests for reversed and static time, overflow and clipped bounds. |
| Medium | The archive omitted the diagnostics target and the parser used by both packaging scripts. Previous verification evidence could be overwritten. | Restore the CLI and exact Acorn 8.15.0 source. The build checks parser integrity, stages fresh JSX results separately and verifies native capabilities. License collection works from locked Cargo caches or versioned vendor directories. |

### Host and pixel contract

- **PreRender.** Probe the maximum bounds of each layer with a unique positive ID. Union those bounds with the independently downsampled source size. Request whole-frame ARGB for detection, including an alpha-only output request, and propagate AE's transparent-RGB request. An empty or missed tile returns bounds without fetching history or rasterizing text. The current frame and up to 16 historical frames use distinct probe and pixel IDs.
- **SmartRender.** Borrow immutable plan data without taking ownership. Check the callback pair before fetching pixels. Consume historical inputs one at a time, keeping each sample in the current canvas coordinate system. Check out the current layer before the output. Handle a successful null world explicitly. Never request a pixel ID twice. Missing or unknown CPU layouts fail without an 8-bit fallback. Whole-frame field dependencies avoid analyzing alternating lines in isolation. Interlaced host output still needs visual validation.
- **Coordinates.** Only valid checkout rows contribute to analysis. Missing input pixels start transparent. The writable span is clipped to the planned result, actual request and returned output world. Half-open bounds use rendered layer coordinates. Origins apply once, including for changing historical bounds. The legacy renderer retains its same-dimension, source-local convention. Global connections still require full analysis, even for one output pixel.
- **Channels.** Native ARGB maps to premultiplied RGBA. White is 255 or 32768 for the two integer formats. Integer outputs round and clamp. Float pass-through preserves negative and above-white RGB. Detection unassociates only positive finite alpha and ignores hidden colors. For an explicitly straight external source, use `core::premultiply_straight` once before analysis. The AE path assumes premultiplied input. HDR values alone cannot identify alpha association.
- **Appearance.** The existing rendered-pixel blur radius, quality sampling policy and scalar order of Gaussian taps are retained. Dimensions use exact rational ceiling. X and Y preview factors remain independent. Non-square pixel aspect, field ordering and preview-vs-full visual equivalence remain host checks.
- **Error handling.** Plugin-owned selector and registration panics become an SDK error. Checked polling runs on the caller thread. Unknown external pointers cannot be made safe by null checks alone. The adapter still depends on valid ABI entry records, correct allocation extents, callback lifetimes and the binding's outer entry macro. Rust allocation aborts and native access violations are outside the unwind guards.

## Performance

The no-blur x86-64 kernel handles four opaque RGBA pixels per group with baseline SSE instructions. Mixed-alpha groups, tails and other CPU architectures use the scalar comparison. The inclusive square-root test preserves threshold rounding. Gaussian passes traverse contiguous rows in fixed tap order. Coverage cleaning and compositing visit touched spans. The flood stack stores one index per pending sample and reserves growth fallibly.

The host hands its private decoded frame to the renderer after analysis. Reusing the frame avoids a second 126.6 MiB RGBA-f32 vector at 3840 × 2160. This is a buffer-size calculation. Peak memory still includes the mask, blur planes, coverage, region search and host allocations.

Rayon workers see slices of Rust data. They never call AE, GDI, UI, progress or cancellation APIs. At most one frame obtains a scoped pool with up to four workers. Other callers use the serial path. Pools are joined before return, including cancellation. The size thresholds are 262,144 pixels with blur and 2,073,600 without blur, with at least 16 rows. Small images, single-core environments and pool creation errors use the serial path. GPU, MFR and pixel-independence flags remain off.

### Paired CPU measurements

Linux x86-64, AMD EPYC 9V74, nine available logical CPUs, Rust 1.100.1, release profile, unchanged `benchmark_core` example. The base ran first, followed by R1. Each case used a warm-up and seven timed runs. The table shows medians in milliseconds. Each warm-up hash includes every output channel and box coordinate. Each case detected 15 regions.

| Case | Mask, base → R1 | Full render, base → R1 | Render speedup | Matching output hash |
|---|---:|---:|---:|---|
| 1920 × 1080, sparse | 4.279 → 1.663 | 13.580 → 8.849 | 1.53× | `ec4b117715335c8c` |
| 1920 × 1080, blur 8 | 18.313 → 6.512 | 27.327 → 13.905 | 1.97× | `54a5d636bb27c0c1` |
| 3840 × 2160, sparse | 16.275 → 6.274 | 89.765 → 79.143 | 1.13× | `e22afdf51e5198e0` |
| 3840 × 2160, blur 8 | 81.512 → 41.083 | 163.319 → 131.328 | 1.24× | `00134a8bfece6dda` |

These measurements exercise the borrowed pure-core API. They exclude AE checkouts, pixel conversion, project state, font rasterization and the host-only buffer reuse. Workload, thread scheduling and machine load affect timings. The independent `render_fixture` PPM also matched byte for byte, SHA-256 `7c98ec64400a99dc9aa3fbd9111aca65252602a666768ebd33efe21eb436be4a`. These fixtures do not establish parity for arbitrary projects.

## Verification record

| Check | Result in this workspace |
|---|---|
| Locked stable Rust tests on Linux x86-64 | 145 on the base, 173 on R1. All passed. Rust 1.100.1, edition 2024. |
| AddressSanitizer | 173 tests passed on Linux with nightly 1.102.0 (cb1dc3302), including randomized native buffer layouts and concurrent mask work. LeakSanitizer could not use process tracing in this environment. The successful address run disabled leak detection. |
| Windows-target Miri | Seven tests passed against synthetic SDK callback tables. Covered bounds-only PreRender, plan destruction, missing callbacks, negative origins, ROI and row padding at all depths, null worlds, error precedence, mutable legacy checkin and movable arbitrary handles. Miri interprets the Rust code. No AE process was involved. |
| Rust formatting and lint | Cargo formatting, standalone installer formatting and Clippy with warnings denied on Linux and Windows GNU targets. |
| Windows x64 cross-build | Linked the release AEX, diagnostic executable, test executables and standalone installer. Verified PE32+, `EffectMain`, registration, PiPL resource 16000, matching version, deep/float/SmartFX and temporal flags. Checked that unsupported GPU, MFR and pixel-independence flags remain off. |
| Build and compatibility | Six Python tests passed. Checked 134 released names and indices, 42 historical control contracts, version consistency, factory and preset tests. Exact notices for all 91 locked dependencies matched between registry and versioned-vendor collection. |
| JSX | 20 Node contract checks passed. Acorn ran seven self-tests and parsed the template plus four generated payloads as ES3. This validates syntax and simulated contracts only. |

The supplied archive contained the Acorn license, package file and provenance but omitted the parser. The restored Acorn 8.15.0 tarball matched `tools/es3/acorn/SOURCE.json` at SHA-256 `e46eae89bd9761f16d1d25563b837b55b4b78f3ece06ee0b9789cb2644f523b3`. Only its required JavaScript source is added. `src/bin/glitchtrace-diagnostics.rs` was also absent. The new implementation lists local installation and settings health, redacts user paths, and supports `--help` and `--stdout`. The effect report retains the last failure even after another tile succeeds. Both reports stay local.

### Reproduce

Run from the merged repository root with Python 3.11+, Node and Rust installed. The cross-build additionally needs MinGW-w64 GCC and windres. Set `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER` if the linker uses a different name. The script runs offline after dependencies have been fetched.

```sh
cargo fetch --locked
cargo fmt --all -- --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
python3 -m unittest discover -s tests -p 'test_*.py'
python3 tools/check_parameter_compat.py
python3 tools/release_version.py --check
rustup target add x86_64-pc-windows-gnu
python3 tools/Build-Cross.py
cargo run --locked --bin glitchtrace-diagnostics -- --stdout
cargo run --release --locked --example render_fixture -- target/preview.ppm
```

For the performance comparison, run the first line in the original tree and the second in the overlay. Keep the two trees as siblings. The comparison rejects missing or duplicate cases, changed dimensions, blur, repetitions, hashes or region counts, and non-positive or non-finite times.

```sh
cargo run --release --locked --example benchmark_core -- 7 > ../baseline.jsonl
cargo run --release --locked --example benchmark_core -- 7 > ../candidate.jsonl
python3 tools/compare_benchmarks.py ../baseline.jsonl ../candidate.jsonl
```

Optional dynamic checks used in this audit, on Linux with the nightly toolchain dated 2026-12-12 and the same Windows cross-build prerequisites, follow below. Enable leak detection separately on a machine that supports it.

```sh
rustup toolchain install nightly-2026-12-12 --profile minimal --component miri,rust-src
ASAN_OPTIONS=detect_leaks=0:halt_on_error=1 PROPTEST_CASES=1024 RUSTFLAGS="-Zsanitizer=address" \
  cargo +nightly-2026-12-12 test --locked --target x86_64-unknown-linux-gnu --tests
cargo +nightly-2026-12-12 miri setup --target x86_64-pc-windows-gnu
cargo +nightly-2026-12-12 miri test --locked --target x86_64-pc-windows-gnu --lib host::tests -- --test-threads=1
```

## Remaining release checks

The supplied crates use pre-generated 25.6 interfaces. Keep AE 2025 (25.6), 2026 (26.x) and 2027 (27.x) as **separate pending host targets**. Earlier 25.x builds also require explicit testing. No Windows native execution, LoadLibrary, MSVC, actual Inno install, Adobe render or reference-product comparison was available in this environment. A Wine attempt did not reach plug-in execution. The Linux benchmark does not predict AE frame rates.

Follow [the Windows and After Effects checklist](docs/HOST_CHECKS.md) before approving a release. Begin with the reported crash after nine Nulls. The response handle changes reduce an ownership risk, but the original failure has not been reproduced or confirmed fixed. Next, reopen a v4.7.5 AEP and round-trip the three custom streams, compare crops and alpha across bit depths, and exercise render cancellation, field rendering and host shutdown. The Windows suite mocks deliberately omit real Adobe memory pressure, GDI rendering and user interaction.

## Reviewed interfaces

- [SmartFX callbacks, request bounds and lifetimes](https://ae-plugins.docsforadobe.dev/smartfx/smartfx/)
- [PF_EffectWorld and rowbytes](https://ae-plugins.docsforadobe.dev/effect-basics/PF_EffectWorld/)
- [Resolution and pixel aspect ratio](https://ae-plugins.docsforadobe.dev/effect-details/pixel-aspect-ratio/)
- [Arbitrary data parameters](https://ae-plugins.docsforadobe.dev/effect-details/arbitrary-data-parameters/)
- The exact locked `after-effects` and `after-effects-sys` 0.4.0 sources, especially `plugin_base.rs`, `pf/parameters.rs`, `pf/render.rs`, `pf/interact_callbacks.rs` and `bindings_win.rs`.
