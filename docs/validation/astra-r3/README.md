# CPU regression data

`baseline-motion.jsonl` was produced with the same motion driver and the original 4.7.5 runtime from W31. The eight pre-existing reference cases remain in `../astra-r2/r2.jsonl`. Keep both sets of reference values immutable. The four pilot files show the original and updated outputs for all cases. Their separate runs on a shared machine establish pixel equality. Their timings should not be used to predict throughput.

Run `python tools/benchmark_uhd.py --rounds 3` in the repository to verify every case and the PPM. See [Motion presets and CPU verification](../../MOTION_48.md) for paired timings. Each driver also checks consistency on repeats. The core suite includes 1080p and odd dimensions. The motion suite includes 3840 × 2160 and 6144 × 3456. The output hash combines packed sample bits and the ordered boxes. An exact hash match applies only to the tested cases.

The vendored Acorn 8.15.0 distribution required by the ES3 gate was missing from the input. It was restored at the path recorded by the project and checked against the existing SHA-256 values. Preserve `tools/es3/acorn/dist/acorn.js` in source exports.
