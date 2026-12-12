# GlitchTrace 4.7.5 · Astra Round 2

**Source overlay for the supplied Round 2 input, 2026-12-12.** Extract the ZIP at the repository root, next to Cargo.toml, with replacement enabled on a working copy. Keep the original ZIP for rollback. The archive contains only additions and changed files. There are no deletions, installers or replacement release binaries.

Input SHA-256 `e305e5bafd3efe374c7ab6eab99b5cdf0ba79fe136a6ae19accba16f18a0743f`. The Drive archive omitted two files named by the R1 build checks. The unmodified archive failed to compile the diagnostics CLI test. This overlay restores both files byte for byte from the saved R1 patch. The Windows-specific environment fix in the incoming diagnostics test is preserved.

| Restored R1 file | SHA-256 |
|---|---|
| `src/bin/glitchtrace-diagnostics.rs` | `0848e3d0b21b83b8fde262e1e34c2ab4c057fb109cb90afa36a7a8e4cd8d8d5b` |
| `tools/es3/acorn/dist/acorn.js` | `fdb08546776ec6228b03e8d02b40d4ab3255bae5f401adba7ff5dad927ac5c9c` |

## Compatibility

The Cargo manifest and lock, build script, PiPL encoder, `src/params.rs`, `src/controls.rs`, factory JSON and installer sources match the input byte for byte. GlitchTrace retains version 4.7.5, match name `Nasaat GlitchTrace`, category Nasaat, the 134 released parameter names and ordinals, 83 settings, effect entry points and host flags. No new dependency, parameter, global object, host callback, CPU baseline requirement or project migration was introduced. GPU, MFR and pixel independence remain disabled. The historical R1 Windows MSVC results in the project log apply only to R1.

## Changes and invariants

### World conversion

- `src/host.rs` and `src/win_tracking.rs` share `pixels::read_canvas`. It checks dimensions, clears the vector length, reserves fallibly, and writes the new image through `spare_capacity_mut`. Each row is partitioned into transparent margins and a decoded span. The span is the **actual world ∩ valid rectangle ∩ canvas**. A full checkout has no preclear. A smaller returned world, an empty checkout or a missing current frame cannot expose old content.
- A 3840 × 2160 canvas contains 8,294,400 RGBA-f32 pixels. Avoiding one full preclear removes **132,710,400 bytes (126.5625 MiB) of writes** per full decode. This is a traffic calculation. The decoded frame itself is still allocated. Page faults and operating-system zeroing remain possible.
- A successful read publishes the length once, after all rows complete. Cancellation or an unwind during filling leaves length zero. Polling remains on the host thread, including every 16 rows of the canvas. No Rust reference to a fully initialized pixel is formed before it exists. Output uses write-only `MaybeUninit<u8>` spans. Native padding, negative stride, origin and clipping rules remain intact.
- `src/pixels/x86.rs` uses x86-64 SSE2, runtime-gated AVX2, exact-width unaligned loads and stores, and shorter fallbacks for tails. Other architectures use scalar conversion. An 8-bit channel is divided by `255.0f32`. A 16-bit channel is zero-extended and multiplied by `1.0f32 / 32768.0`. Float paths only permute lanes, retaining signed zero, hidden RGB, HDR, infinities and NaN payloads.
- Integer encoding maps NaN to zero and clamps to the unit interval. For nonnegative scaled values `x`, `(trunc(2*x) + 1) >> 1` reproduces ties-away rounding. Doubling these scales is exact. This avoids the false tie from adding 0.5 to its immediate predecessor in float. SSE2 biases signed packing to retain 32768. AVX2 reorders packed 128-bit lanes before the store.

### Mask and scratch lifetime

- `src/core/mask.rs` dispatches once per mask using `is_x86_feature_detected!("avx2")`. The R1 kernel remains available for other CPUs, rows narrower than eight pixels and very narrow multirow images with disproportionately large halos. Only guarded functions carry the AVX2 target feature. Use the normal portable build flags.
- `src/core/mask/avx2.rs` handles opaque and mixed-alpha groups. It uses division for positive finite fractional alpha and handles transparent, negative and nonfinite alpha according to the original direct and blurred rules. Direct batches write every mask byte before publishing the vector. Comparisons keep the inclusive square root. Gaussian weights come from the same scalar generator. Each lane accumulates taps in increasing order with separate multiply and add operations. No reciprocal approximation, FMA, tap reassociation or reduction across lanes is used.
- Blurred AVX2 masks process 512-column tiles with replicated image edges. Bands read real neighboring samples across internal seams. The horizontal results feed a vertical pass, then the original alpha gate. The same allocation serves all tiles and batches. Band height increases for larger radii within a polling budget to reduce overlap. At 4K blur 8 with four workers, horizontal scratch is `4 × (64 + 16) × 512 × 4 = 655,360` bytes (640 KiB), replacing two 31.64 MiB intermediate planes. This excludes the input, output mask, short stack arrays, thread stacks and the rest of rendering.
- Pixel scratch is local to one SmartRender, legacy render, export sampling call or tracking job. Comparable frame sizes reuse capacity across historical samples and the current frame. Growth releases stale storage first, and a much smaller frame sheds oversized history capacity. Ownership passes to the existing in-place renderer. The effect stores no scratch in globals, TLS, host handles or the pre-render plan. Rayon still uses a scoped pool with at most four workers and serial fallback. Jobs join before the callback returns. Cancellation, early error and unwind drop the local owners. **GlobalSetdown has no new cache to reclaim.**
- `src/core.rs` reserves coverage capacity fallibly and initializes each occupied scanline only once, mapping it back to its original output row. Dirty spans are cleared between passes. A sparse overlay can touch fewer pages. The worst-case reserved size is unchanged.

## Measurements against R1

Linux x86-64, AMD EPYC 9V74, nine visible logical CPUs, Rust 1.100.1, release profile, runtime AVX2. Both cores ran the identical extended driver. Eight paired rounds alternated R1/R2 and R2/R1. Each process warmed each case and timed seven masks and seven borrowed-input renders. Values below are medians of the eight per-process medians in milliseconds. The extended mode checks a separate mask hash and the existing hash over every f32 output channel and box coordinate. The stored JSONL summaries can be checked with the included comparator. Host conversion, AE and native text work are outside these core timings.

| Case | Mask R1 → R2 (ms) | Mask speedup | Render R1 → R2 (ms) | Render speedup | Regions | Output hash |
|---|---:|---:|---:|---:|---:|---|
| `1080p_sparse` | 1.819 → 1.684 | 1.08× | 10.571 → 9.338 | 1.13× | 15 | `ec4b117715335c8c` |
| `1080p_blur8` | 8.313 → 5.034 | 1.65× | 18.405 → 13.279 | 1.39× | 15 | `54a5d636bb27c0c1` |
| `4k_sparse` | 6.143 → 5.487 | 1.12× | 81.734 → 83.883 | 0.97× | 15 | `e22afdf51e5198e0` |
| `4k_blur8` | 49.504 → 16.415 | 3.02× | 138.823 → 91.782 | 1.51× | 15 | `00134a8bfece6dda` |
| `odd_mixed` | 3.940 → 1.736 | 2.27× | 36.694 → 34.969 | 1.05× | 13 | `60482366e6927992` |
| `odd_mixed_blur8` | 11.293 → 5.286 | 2.14× | 46.769 → 37.233 | 1.26× | 12 | `957b319431f0e4f8` |
| `edge_mixed_blur24` | 4.881 → 2.743 | 1.78× | 10.893 → 6.936 | 1.57× | 2 | `6b9be68cb4326d71` |
| `edge_mixed_blur100` | 3.639 → 2.034 | 1.79× | 3.880 → 2.288 | 1.70× | 2 | `44e1ee5ae4c96bd5` |

All eight mask and output hashes and region counts matched across all rounds. Timings varied with load on the shared machine. The 4K blur-8 mask improved in all eight rounds. The 4K sparse full-render median increased by 2.6% despite the faster mask. R2 was quicker in five of those eight individual pairs, so this case shows no consistent full-render win. Retest it on the target workstation. The JSONL records include `rounds_ms` pairs in execution order, with mask first and full render second. Use the paired captures to assess variability, especially for the short cases.

The independent `render_fixture` PPM also matched the original byte for byte, SHA-256 `7c98ec64400a99dc9aa3fbd9111aca65252602a666768ebd33efe21eb436be4a`. These comparisons cover the listed fixtures. They do not measure AE playback or promise equivalent speed on every CPU.

### 4K native pixel microbenchmark

Seven timed iterations after warm-up, one thread, resident buffers, one-byte native misalignment. Scalar, forced SSE2 and dispatched AVX2 used the same data. The last column toggles just one full preclear before the same dispatched read on reused storage. Each value is in milliseconds. These are isolated R2 kernel comparisons, separate from the paired R1/R2 core runs.

| Format | Scalar decode / encode | SSE2 decode / encode | AVX2 decode / encode | Preclear + read → direct read |
|---|---:|---:|---:|---:|
| 8 bpc | 20.139 / 122.266 | 9.975 / 10.033 | 8.408 / 9.190 | 16.744 → 10.056 |
| 16 bpc | 10.583 / 114.172 | 10.072 / 10.337 | 9.400 / 9.079 | 17.568 → 10.698 |
| 32 fpc | 19.377 / 12.400 | 13.625 / 10.950 | 12.991 / 11.304 | 18.865 → 15.177 |

The decode and encode hash pairs matched for all three implementations. Float I/O is bandwidth-sensitive. In this measurement SSE2 encoded 32 fpc slightly faster than AVX2.

- 8 bpc decoded `56f2e44aaccdfea3`, encoded `bd254d03f0abcd4c`
- 16 bpc decoded `25656174ddd7c225`, encoded `33db55b4887740c0`
- 32 fpc decoded `a789165b84c0568f`, encoded `6bdfd9a9887e3696`

## Verification

| Check | Evidence |
|---|---|
| Linux stable | R1 after source restoration passed 173 tests. R2 passed **184 tests**. The opt-in 4K benchmark was run separately in release mode. Release unit and Gaussian integration tests passed. |
| Formatting and lint | Cargo fmt, standalone installer rustfmt and locked Clippy with warnings denied passed. Clippy covered all targets on Linux and the Windows GNU target. |
| Dynamic memory checks | Nightly 1.102.0 AddressSanitizer passed 184 Linux tests with leak scanning disabled. A separate LeakSanitizer attempt could not complete its process scan because this environment restricts ptrace. No LeakSanitizer pass is claimed. |
| Windows-target Miri | Eight synthetic AE SDK tests plus an uninitialized-padding test passed with both `-avx2` and `+avx2`. Additional AVX2 checks covered clipped buffer reuse, threshold neighbors and short rows with special float bits. Miri interprets the code against fake SDK callbacks. |
| Windows GNU cross-build | Linked the release x64 DLL and CLI. All 26 test executables compiled. Static PE verification passed for EffectMain, PluginDataEntryFunction2, PiPL 16000, version, match name and flags. |
| Compatibility and tooling | Seven Python tests, 134 issued parameters, 42 historical control contracts, version check, 20 simulated JSX contracts and Acorn 8.15.0 ES3 checks on the template and four generated scripts passed. |

The regression suite covers every integer input code, the neighboring floats around quantization half steps, arbitrary bit patterns, odd tails, clipped and reversed rows, uninitialized padding, stale history, cancellation and unwind. It compares horizontal and vertical tap results by f32 bits before thresholding, includes a separate scalar Gaussian oracle, and checks tile borders, large radii, parallel jobs, nonmonotonic coverage order and callback error precedence.

## Reproduce

Run from the merged repository root. The pixel benchmark is opt-in because it allocates several full-sized 4K buffers. Keep heavy processes idle while comparing timings. A Windows GNU cross-build requires the Rust target and MinGW-w64 compiler and resource tools.

```sh
cargo fmt --all -- --check
rustfmt --edition 2024 --check installer/standalone.rs
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
cargo test --locked --release --lib
cargo test --locked --release --test blur
cargo test --locked --release --lib pixels::bench -- --ignored --nocapture
cargo run --locked --release --example render_fixture -- target/preview.ppm
python3 -m unittest discover -s tests -p 'test_*.py'
python3 tools/check_parameter_compat.py
python3 tools/release_version.py --check
python3 tools/compare_benchmarks.py docs/validation/astra-r2/r1.jsonl docs/validation/astra-r2/r2.jsonl
```

For fresh comparisons, copy only the R2 `examples/benchmark_core.rs` driver into a separate R1 working tree. Run the following in the respective trees. Omitting `--extended` preserves the original four-case schema. The comparator rejects a missing counterpart or mismatched mask hash when extended data is present.

```sh
cargo run --locked --release --example benchmark_core -- 7 --extended > ../before.jsonl
cargo run --locked --release --example benchmark_core -- 7 --extended > ../after.jsonl
python3 tools/compare_benchmarks.py ../before.jsonl ../after.jsonl
```

Additional cross-target and dynamic checks used for this overlay follow below.

```sh
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo clippy --locked --all-targets --target x86_64-pc-windows-gnu -- -D warnings
cargo test --locked --target x86_64-pc-windows-gnu --no-run
cargo build --locked --release --target x86_64-pc-windows-gnu
python3 tools/verify_pe.py target/x86_64-pc-windows-gnu/release/glitchtrace.dll --version 4.7.5
ASAN_OPTIONS=detect_leaks=0:halt_on_error=1 PROPTEST_CASES=1024 RUSTFLAGS="-Zsanitizer=address" \
  cargo +nightly test --locked --target x86_64-unknown-linux-gnu --tests
for features in -avx2 +avx2; do
  MIRIFLAGS="-Ctarget-feature=$features" cargo +nightly miri test --locked \
    --target x86_64-pc-windows-gnu --lib -- host::tests pixels::tests::only_the_valid_subrectangle --test-threads=1
done
```

## Remaining host acceptance

No native Windows MSVC execution, LoadLibrary run or live After Effects render was available for R2. Run the Windows checks and [host matrix](docs/HOST_CHECKS.md) on a disposable project. Include the unresolved nine-Null crash, old-project streams, tiled and temporal frames, cancellation, repeated unload/reload and shutdown in AE 25.6, 26.x and 27.x. Keep issued assets immutable. Use a fresh coordinated version for any future binary release.
