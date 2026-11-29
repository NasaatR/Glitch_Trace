# Start here: continue GlitchTrace

Connected source integration (2026-11-29): Account A received the complete v4.6
source and is updating canonical main. Read PROJECT_STATE's integration section
before historical B notes below. No GitHub-only concurrent source edits existed
beyond the recorded d374160 base. Retained older helpers omitted from the archive
are not deletion requests. See validation/integration-2026-11-29.md for exact
source identity, adaptations and checks. Windows CI outputs are validation builds,
not reissued v4.6 packages. Actual AE crash/host acceptance remains open.


Current delivery: **v4.6 / 4.6.0**. Read PROJECT_STATE, TRACKING and active ROADMAP.
Full-range CSV/JSON/JSX complements animated Null creation. Contested associations
are repaired; exports are streamed, verified and cancellable. All 133 issued Params
stay stable; one command appended. Exact final host JSX is gated by bundled Acorn.
Actual Windows/AE execution and the prior crash retest remain open. CPU only.
Normal delivery is installer-only. Full handback only on explicit request.
Do not retry shared-folder writes or request browser credentials; Account B 1.3.0
uses B-owned recovery and direct downloads. Original private kit absence is not
intentional deletion. Historical notes below are context, not current capability.

## Select the access mode

If `OFFLINE_SESSION.json` exists, follow OFFLINE_WORK.md and the outer archive's
START_HERE. No GitHub connection is required; the connected-session steps below
are skipped. The user requests a return archive only when explicitly asked.

## Current receiving update

Current **v4.3 / 4.3.0** adds saved variable templates, 12 direct content choices,
shared motion trails/vectors/speed and on-demand coordinate export to CSV/JSON/AE
Null JSX. Graphics Only is directly in Detection; Output's empty header is hidden
while retaining its IDs/raw native types. Common user factory settings stay exact.
All 100 issued enum names/ordinals/disk IDs remain stable. Work is offline, with
no GitHub or automatic source-return archive.

Read PROJECT_STATE, v4.3-review and BUILD_REPORT. GPU is explicitly staged by the
user: CPU only now, CUDA/AE integration next; see GPU_ROADMAP.md. Current exports
cover the current/recent window, not a full shot. Native Windows/AE sampling/GDI/
UI/Null/cache/migration acceptance remains open. Full reference fidelity/GPU/MFR
are not complete. Sources/evidence/products persist individually; missing original
archive inputs are not intentional deletions. Fixes 4.3.1; compatible features 4.4.

## What this project is

Native Windows After Effects effect: color-region detection and procedural boxes,
coordinate labels, markers, curves, dashes and arrows. The user wants baseline
functional/visual behavior matching a specific supplied AEX, followed by richer
text and configurable text backgrounds. The current independent CPU preview is
not the completed baseline. Do not start a new scaffold or clone Tracery 2.

Canonical source: https://github.com/NasaatR/Glitch_Trace, default branch `main`.
Current published package: [1.0 Preview 1](https://github.com/NasaatR/Glitch_Trace/releases/tag/v1.0-preview.1).
Always read the actual remote head and state; these links are not a frozen head.

## Read in this order

1. Root `AGENTS.md`: stable project constraints, commands and identity.
2. `PROJECT_STATE.md`: current owner/status, checked work, gaps and next action.
3. `docs/HANDOFF_LOG.md`: the latest handback; use Git diffs for the actual changes.
4. `docs/ROADMAP.md`: milestone acceptance and priority. It is not a claim of work done.
5. `docs/REFERENCE_INPUTS.md` and `docs/REFERENCE_ANALYSIS.md`: exact reference and
   what can/cannot be established. Use `docs/reference_manifest.json` for inventory.
6. Only task-relevant source from the map below. Read `docs/RELEASING.md` before
   changing version/build/package/publication behavior.

No need to reread all files or run all unchanged checks merely because the account
changed. First verify access, head, local changes and the relevant prior evidence.

## Source map

| Path | Responsibility |
|---|---|
| `src/core.rs` | CPU mask, Gaussian, independent connected components, coverage/compositing, boxes, numeric font, curves, markers/arrows |
| `src/host.rs` | Persisted parameter enum, AE controls, input/output pixel conversion, cancellation, last-render/error report |
| `src/clipboard.rs` | Windows clipboard ownership and hidden-window fallback |
| `src/bin/glitchtrace-diagnostics.rs` | Explicit local Windows/GPU/AE environment report; no automatic upload |
| `src/lib.rs` | Pure core exports and Windows-only host module |
| `build.rs` | PiPL effect identity, native version, flags, panic guard and build SHA |
| `Cargo.toml`, `Cargo.lock` | Package version, exact dependency resolution and release settings |
| `.cargo/config.toml` | Windows MSVC static CRT flag; run Cargo from repo root |
| `tests/render.rs` | Renderer/tracking/compatibility tests; not AE or parity proof |
| `examples/render_fixture.rs` | Repeatable three-region PPM rendered by the real core |
| `installer/GlitchTrace.iss` | Installer identity, files, backup/update/uninstall behavior |
| `.github/workflows/windows.yml` | Windows tests/build/PE checks/install lifecycle/packages/first-release publication |
| `tools/Build-Windows.ps1` | Standalone Windows build/test/package path; no GitHub or Git required |
| `tools/Pack-Return.py` | Explicit-request offline source/output handback with change/deletion reports |
| `tools/verify_pe.py` | Static x64 DLL export and PiPL verification |
| `tools/check_windows_load.py` | Windows LoadLibrary/FreeLibrary only, no AE execution |
| `tools/collect_licenses.py` | License bundle from locked Cargo sources; explicit UTF-8 reads |
| `tools/analyze_reference.py` | Read-only metadata/UI/uniform/PiPL inventory of the external reference |
| `docs/HOST_CHECKS.md` | AE acceptance procedure and result expectations |
| `docs/RELEASE_NOTES.md`, `docs/INSTALL-NOTICE.txt` | User-facing release/installation facts; update when issuing binaries |

## First session after transfer

- Verify this account's GitHub connection can read the named repository; make
  actual authorized writes through a supported route. A permissions schema is
  not proof of successful publishing. Do not ask the user for tokens.
- Follow COORDINATION. Confirm the current head/state before continuing. A local
  scratch checkout from a previous chat is not assumed to exist.
- Identify whether AE is actually available. A GitHub/Adobe connector does not
  automatically expose the user's desktop. Complete independent source work
  while clearly labeling unavailable host checks.
- Start with roadmap M0: test the released effect in AE if possible, preserve the
  original error and fix any load/render regression first. If the reference is
  missing, it blocks comparative claims, not all independent implementation work.
- Report and preserve evidence in the repository before handing back.

## Suggested instruction for the other account

> Continue https://github.com/NasaatR/Glitch_Trace. Read the current main branch's
> AGENTS.md, docs/START_HERE.md, PROJECT_STATE.md and latest HANDOFF_LOG entry.
> Follow the sequential ownership protocol. First close the baseline gaps in
> ROADMAP.md; do not call Preview 1 a 100% clone. Then implement the previously
> requested arbitrary text/text-background features. Commit and push coherent
> checked units to main, verify the relevant CI/release, update state/log and
> hand back ready for the next account. Ask for missing reference evidence only
> where it blocks the dependent comparison, and keep progressing independently.
