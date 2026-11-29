# Build and release handoff

## Current v4.6 mapping

Cargo 4.6.0 drives v4.6, PiPL 4.6.0 Release build 0, Windows 4.6.0.0,
Inno 4.6.0 and GlitchTrace_v4.6 prefix. Issued bytes are immutable.
133 issued Params names/ordinals remain; one BakeExport command is appended.
83 mapped setting values, common factory, arbitrary schemas, AppId and updater
recovery are retained. Renderer remains CPU; GPU/MFR host gates remain open.

Track Animation adds full-range CSV/JSON/JSX and repairs contested associations.
Both build routes require Node for tools/check-es3.cjs (bundled Acorn 8.15.0,
ES3/script/allowReserved=never plus AST check), and execute the production fixture
plus Node contracts. This is build-time only; installers require no Node/Rust.
Syntax and cross-linking are separate from actual AE/Windows execution.
Normal delivery: installer only unless the user asks for other files. Save source
through B-owned recovery at meaningful milestones; full handback only on request.
No shared-folder retries/authentication; follow Account B playbook 1.3.0.

## Historical v4.2 mapping

v4.2 / 4.2.0 added typography/quick looks and bounded smoothing. 69 Linux tests,
9 neutral CPU comparisons and actual native cross-build/package checks passed.
New Windows/AE paths were unrun. Preserve its issued files, hashes and evidence.

## Historical v4.1 mapping

v4.1 / 4.1.0 set the common user-supplied factory preset and added named presets,
clipboard paste/common reset and 32-entry masks. 53 Linux tests and nine CPU
comparisons passed; actual cross-linked AEX/setup were packaged and saved with
all source identities. Windows/AE new paths remained unrun. Preserve issued bytes.

## Historical v4 mapping

v4 / 4.0.0 introduced Copy Current Settings, explicit Save/Apply/Clear My Default,
UI regrouping and an 8-entry/8 MB mask cache. Actual v4 AEX/setup were built and
inspected; Windows/AE acceptance remained open. Source persisted individually;
product-file persistence was blocked by quota in that turn. v4.1 adds the named
manager and leaves old MyDefault.json intact for import. Keep issued v4 bytes.

## Historical v3 mapping

v3 / Cargo 3.0.0 / PiPL Release 3.0.0 / Windows 3.0.0.0. Fixed the installer's
loadable backup duplication. User reports downloaded/installed/working. Keep its
exact bytes unchanged. Review and package hashes remain historical evidence.

## Historical v2 mapping

Public v2 / Cargo 2.0.0 / PiPL 2.0.0 Release build 0 / Windows 2.0.0.0.
CPU Gaussian/overlay optimizations and simple naming introduced; see v2-review
and v2-performance.json. Issued bytes are retained despite the known installer
backup bug. v3 fixes it; do not silently replace v2 assets.

## Historical local Preview 2 mapping

Cargo 1.0.0-preview.2; PiPL 1.0.0 Develop build 2; About 1.0 Preview 2; Inno
AppVersion 1.0.0.2. Cross-build output prefix: GlitchTrace_v1.0-preview.2_windows-x64.
`tools/Build-Cross.py` produces a real GNU Windows DLL and a standalone x64 setup
without Wine/GitHub. It retains installation path/backups and leaves existing
Inno registration unchanged. Clean standalone installs have a local removal helper,
not an Apps entry. The native Windows/Inno pipeline remains an alternative.

Current checks/limits are in the package BUILD_REPORT and preview2-review.md.
A cross-compiled installer is not an executed Windows installer. Windows/AE/UI/
project-migration checks remain open. Do not overwrite any delivered Preview 2
assets with a later MSVC/Inno/different-source rebuild; choose the next version.
No public Preview 2 release was made in the receiving account.

## Historical issued Preview 1 mapping

| Surface | Preview 1 value / location |
|---|---|
| Product display | GlitchTrace 1.0 Preview 1 |
| Cargo | `1.0.0-preview.1` in Cargo.toml; lock package entry in Cargo.lock |
| PiPL | 1.0.0, Develop, build 1 in build.rs |
| About text | Hardcoded display/capabilities in src/host.rs |
| Installer | AppVersion 1.0.0, DisplayVersion 1.0 Preview 1 in installer/GlitchTrace.iss |
| Release tag | `v1.0-preview.1` in .github/workflows/windows.yml |
| Asset prefix | `GlitchTrace_v1.0-preview.1_windows-x64` in installer/workflow |
| Release source | `fdb70d1a7f179a6fbf123194b35f45e6a0d39db1` |
| Release | https://github.com/NasaatR/Glitch_Trace/releases/tag/v1.0-preview.1 |

The current workflow **does not automatically issue the next version**. It builds
on a main push and skips publishing if `v1.0-preview.1` already exists. It can
therefore produce a new Actions artifact with an old label while leaving the
public installer unchanged. A successful run is not proof of a new user release.
Fix/update this mapping as one coherent task before the next binary delivery.

## Before the next binary

1. Inspect actual tags, releases, highest native version and the current main
   head. Choose a genuinely newer version preserving the existing mapping.
   A second preview may use Cargo 1.0.0-preview.2, PiPL Develop build 2 and
   tag/file labels v1.0-preview.2; validate ordering rather than assuming SemVer
   applies to every host/installer field. Do not renumber an existing download.
2. Update Cargo package/lock, PiPL, About, installer, all workflow artifact/tag/glob
   strings, release notes, install notice and affected README instructions.
   Keep historical evidence/log entries intact. Inventory with:

   ```sh
   rg -n '1\.0|preview\.1|Preview 1' Cargo.toml Cargo.lock build.rs src/host.rs installer .github/workflows docs README.md
   ```

3. Preserve match name/category, installer AppId, original notices and parameter
   IDs/indices. Explain/test any schema migration and prior-version recovery.
4. Run the relevant format/core/native/build checks from repo root. Inspect
   unfamiliar build scripts/dependency changes and primary API sources first.
5. Update publication logic if needed. Existing releases/assets must not be
   overwritten. A docs-only handover does not need a new product version.

## Standalone Windows build

`tools/Build-Windows.ps1` runs the build/tests/package/install lifecycle without
GitHub or Git. If vendor data is present, it resolves Cargo offline. See
OFFLINE_WORK.md for the actual Windows toolchain prerequisites and unavailable-
host behavior. A supplied ready setup has no such development prerequisites.
The GitHub workflow tests this same script against vendored dependency sources.

## Windows pipeline contract

`windows-2025` currently supplies Rust, Visual Studio/Windows SDK, Python and
Inno Setup 6. Recheck runner/tool availability if a build fails or targets change.
End users install the generated setup; they do not install Git/Rust/SDK tools.

The workflow checks formatting, nine current synthetic test cases, clippy, release
linking, x64 PE exports and PiPL, Windows LoadLibrary/FreeLibrary, license bundle,
installer compilation, silent install/reinstall with hash-verified backup, uninstall
with retained backup, portable package and SHA-256 sums, then uploads/publishes.
The Windows server runner has no AE. Its installer test is not a Windows 11 or
After Effects compatibility test. New host scenarios need separate evidence.

- Native files: `target/release/glitchtrace.dll` -> `dist/GlitchTrace.aex` and
  `target/release/glitchtrace-diagnostics.exe`.
- Static CRT is configured in `.cargo/config.toml`; Cargo must see the repo root.
- Dependency notices are read as UTF-8, not Windows' default code page. Do not
  remove the explicit encoding fix or license packaging checks.
- After each native command in a multi-command PowerShell step, preserve/check
  its exit code so a later successful command cannot hide its failure.
- Release CI has job-scoped contents write permission via GitHub's runner token;
  never request/paste a token in a conversation.

## Delivery verification

Verify the exact workflow head SHA, push/manual event, attempt and all relevant
steps. For a successful release verify tag target and assets, download/inspect
the archive, check digests/checksums, required docs/licenses, and absence of private
inputs, caches, PDBs and unrelated files. Check PE/PiPL for the packaged AEX itself.

Then update PROJECT_STATE and HANDOFF_LOG with links and verified limits. Keep
actual AE load/render/save/reopen/update and reference comparisons separate from
CI. If artifacts exist but release publication failed, say that explicitly and
finish publication through the authorized supported route; do not claim a remote
update from local output. Inspect uncertain side effects before retrying.
