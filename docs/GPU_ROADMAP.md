# GlitchTrace GPU implementation plan — 2026-11-05

## Current status and decision

**v4.3 renders on CPU.** No CUDA/DirectX renderer, GPU selector, GPU/MFR capability
flag or GPU acceleration claim is shipped. Diagnostics distinguish GPU hardware
information from the backend actually used. The receiving environment has neither
Windows/AE execution nor nvcc/nvidia-smi/libcuda/NVRTC, so GPU execution cannot be
validated here. A successful Windows CPU cross-link is not GPU execution.

For the user's Windows 11 / RTX 5090, choose **AE SmartFX CUDA + CUDA Driver API**
as the first backend. This is an architecture decision from the primary API and
hardware facts below, not a measured speedup. Keep CPU as the reference/fallback.

| Route | Decision | Reason |
|---|---|---|
| AE CUDA | First implementation | Matches the target NVIDIA hardware and AE GPU lifecycle |
| Standalone CUDA on CPU worlds | Benchmark prototype only | Whole-frame upload/readback may erase kernel gains |
| AE DirectX | Later separate target | Newer SDK capability/assets need an ABI/build audit beyond pinned bindings |
| OpenCL / Metal | Separate platform work | Do not imply cross-vendor/macOS support from a CUDA implementation |
| MFR | Separate acceptance gate | GPU code alone does not validate concurrent global/device/frame state |

## Primary facts checked

NVIDIA lists RTX 5090 as compute capability **12.0**. CUDA 12.8 release notes add
SM_120 compiler support. Include an appropriate native target plus portable PTX;
do not confuse consumer SM_120 with data-center SM_100 binaries. NVIDIA documents
PTX JIT checks for Blackwell compatibility.

AE's GPU build guide recommends CUDA Driver API and identifies CUDA 12.8 for
Windows x64 targets in the documented SDK. DirectX requires its own support flag
and runtime assets. GPU effect worlds cannot be treated as CPU pixel pointers:
during SMART_RENDER_GPU, LayerDef.data is null. Row stride/origin/HDR contracts
still apply. In PRE_RENDER, declare GPU_RENDER_POSSIBLE only for a supported,
complete path and obtain buffers/devices through AE's GPU API.

Sources, checked 2026-11-05:

- [NVIDIA compute capability table](https://developer.nvidia.com/cuda/gpus)
- [CUDA 12.8 release notes](https://docs.nvidia.com/cuda/archive/12.8.0/cuda-toolkit-release-notes/)
- [NVIDIA Blackwell compatibility](https://docs.nvidia.com/cuda/archive/12.8.0/blackwell-compatibility-guide/index.html)
- [AE GPU build instructions](https://ae-plugins.docsforadobe.dev/intro/gpu-build-instructions/)
- [AE world/rowbytes/GPU contracts](https://ae-plugins.docsforadobe.dev/effect-basics/PF_EffectWorld/)
- [AE SmartFX dependencies](https://ae-plugins.docsforadobe.dev/smartfx/smartfx/)

## Concrete implementation order

1. **Profile and freeze the CPU contract.** Keep premultiplied distance/alpha,
   Gaussian tap order/edge clamping, six sampling qualities, eight-connected
   components, 512 cap, minimum sampled area, ROI/origin, 8/16/HDR32, glyph coverage
   and procedural geometry as independent fixtures. Record copy/mask/CCL/motion/
   text/composition timings on actual AE clips, not just kernel timings.
2. **Audit binding/ABI and device lifecycle.** Compare pinned after-effects/sys
   0.4.0 with the target SDK. Implement GPU_DEVICE_SETUP/SETDOWN and GPU render
   callbacks, AE-provided context/stream/buffer acquisition, scoped context use,
   allocation budgets, synchronization, cancellation and error cleanup. Do not
   create a private untracked context for AE-owned buffers or enable MFR yet.
3. **Implement exact detection kernels.** Unpremultiply positive alpha, exclude
   hidden zero-alpha RGB, distance, separable Gaussian and cutoff. Follow with
   tiled eight-connected labeling/global boundary convergence and a deterministic
   sparse region reduction in CPU scan order. Read back sparse bounds rather than
   the full image; measure worst-case dense masks and convergence limits.
4. **Complete the compositor.** Generate curves/boxes/markers/trail primitives
   from the shared region/motion plan. Upload small geometry and cached Unicode
   glyph atlases; rasterize/composite against AE GPU input in float, preserving
   source HDR and output ROI. A partial detector that downloads/uploads full RGBA
   is not automatically a faster usable GPU renderer.
5. **Add the real selector.** Auto / CPU / GPU (CUDA), plus actual-backend status
   and fallback reason. Auto may choose CPU for unavailable/unsupported paths.
   Explicit GPU must report unsupported cases clearly. Decide CPU fallback during
   PRE_RENDER; do not silently change pointer domains in the middle of rendering.
6. **Qualify and package.** Build kernels with a compatible compiler; ship own
   PTX/cubin/assets, notices and a ready installer. Test native code and forced PTX
   JIT, device reset/failure, memory pressure, resize, missing GPU/driver, 8/16/32,
   HDR/negative/zero alpha, CPU-vs-GPU tolerance near threshold, ROI/row padding,
   all new text/motion modes, upstream edits/cache invalidation, frame ordering,
   repeated instances and cancellation. Benchmark complete AE frames at 1080p/4K
   with transfers/setup included. Promote only supported combinations.

## v4.3 preparation already implemented

The pure frame analysis is separate from drawing: one detected-region/motion plan
feeds labels, trails, vectors and exports. `analysis::from_regions` is the future
sparse-region backend boundary. Temporal association runs once per frame for all
consumers. Normal rendering releases the mask after detection; inactive/template
consumers do not fetch unnecessary historical frames. Glyph plans have explicit
8 MB persistent-cache and 32 MB per-frame unique-mask budgets. These are CPU
architecture/resource improvements, not an implemented GPU backend.

Full-shot persistent tracking, work-area export, GPU and MFR remain further work.
Current coordinate export covers the current frame or a bounded recent window.
