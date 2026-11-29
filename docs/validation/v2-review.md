# GlitchTrace v2 — performance, versioning and delivery review

## Change

The next available M3 step measures CPU cost before GPU work. Gaussian mask
processing now accumulates adjacent pixels with the original kernel/order using
contiguous rows, clamped horizontal padding and a once-per-row vertical clamp.
Overlay composition/clear operates only on touched bounds. Zero-opacity fills do
not rasterize. No approximation, new detection policy, GPU flag or MFR flag added.

New mask tests compare exactly against the preceding scalar separable algorithm
for 240 combinations of dimensions, narrow rows, alpha/HDR input, thresholds and
radii 0 through 100. Cancellation is checked in both convolution passes. Four
full-render hashes/region counts match before/after in both benchmark runs.

## Measured CPU results

Five repetitions after warmup per scenario. Two before/after runs were retained;
the table uses confirmation-run medians. These synthetic Linux CPU measurements
are not AE timings, GPU measurements or original-reference comparison. The shared
host varies; full raw data and first-run results are in v2-performance.json.

| Scenario | Previous median | v2 median | Ratio |
|---|---:|---:|---:|
| 1080p, sparse graphics, blur off | 59.713 ms | 30.850 ms | 1.94x |
| 1080p, blur 8 | 185.610 ms | 40.365 ms | 4.60x |
| 4K, sparse graphics, blur off | 404.394 ms | 303.460 ms | 1.33x |
| 4K, blur 8 | 936.823 ms | 559.549 ms | 1.67x |

## Version mapping

Public display: GlitchTrace v2. Cargo/package: 2.0.0. PiPL: 2.0.0, Release, build 0.
Windows file/product version: 2.0.0.0. Cargo.toml drives Rust metadata and generated
installer/version.iss; the build checks synchronization. Setup and portable names:
GlitchTrace_v2_Setup.exe and GlitchTrace_v2_Portable.zip. About, diagnostic reports
and setup UI use v2. Older preview-named assets remain immutable history. The next
public version is v3. Version naming does not certify completion of AE acceptance.

## Checks and limitations

- 27 Linux Rust tests pass (25 inherited + scalar-oracle and blur cancellation).
- Format, Linux and Windows-target clippy with warnings denied pass.
- Windows tests compile; the target AEX/diagnostics link and native setup compile.
- Actual AEX exports, PiPL and numeric Windows/PiPL version are verified.
- The setup embeds the current AEX and notices; the ZIP is checked for matching
  bytes, CRC, unique names and no original reference/source/vendor/preferences.
- No test was executed inside Windows/AE. Actual GDI/dialog, installer lifecycle,
  save/reopen/undo/migration, ROI/HDR host acceptance, reference fidelity, GPU and
  MFR remain open. The environment's Wine server-socket restriction is unchanged.

AEX SHA-256:
`be9629fc902007e24c8bf8de32251ee684d9a5acae51e5e2494dabc23d89fe62`.
The package BUILD_REPORT records the source build ID. SHA256SUMS records final
setup/ZIP hashes; those files are not retroactively substituted under old versions.

## Use

Close AE, run GlitchTrace_v2_Setup.exe and approve the standard Windows administrator
prompt. Or extract GlitchTrace_v2_Portable.zip and run its same setup. Open
Effects > Nasaat > GlitchTrace. The shared installation folder, project settings,
parameter names/order and installer AppId are preserved. Actual Windows upgrade
and project migration still need host verification. No development stack/account
is required. Only product packages are created; no return/source archive.
