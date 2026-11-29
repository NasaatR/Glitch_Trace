# GlitchTrace Preview 2 receiving-session review

## Outcome

Real Windows x64 AEX, diagnostics executable and native standalone setup compiled
from the receiving source. This is a preview, not accepted 100% plan completion.
The original public Preview 1 binaries are unchanged. No GitHub operation or
return/source archive was performed; the portable ZIP is a product package only.

## Implemented source

- Correct premultiplied-alpha key detection and zero-alpha hidden RGB handling.
- SmartFX bounds/full-input dependency, cropped output mapping using world origins,
  full-canvas detection and checked-out input cleanup with original-error precedence.
- Legacy 8/16 and SmartFX 8/16/32 bpc; HDR and negative float RGB are not clamped.
- Custom Unicode/multiline labels with native Windows edit/Apply/Cancel, schema-1
  arbitrary parameter persistence, long-line wrapping and GDI rasterization.
- Independently enabled label backgrounds, color/opacity, X/Y padding and radius;
  empty custom labels draw neither text nor backgrounds. Coordinates remain default.
- All existing parameter enum names/order retained; new controls appended.
- Windows PiPL cross encoder, actual target linking, dependency notices, standalone
  installer staging/backups/rollback and conservative payload removal.

## Exact checks

Rust 1.99.1; Windows target x86_64-pc-windows-gnu; MinGW GCC 13-posix.

| Check | Result |
|---|---|
| Rust format | Passed |
| Linux executed tests | 25 passed: 14 renderer, 4 labels, 3 ROI/cleanup, 2 installer file operations, 2 PiPL |
| Linux clippy, all targets, warnings denied | Passed |
| Windows-target clippy, all targets, warnings denied | Passed |
| Windows test executables | Compiled, not executed; includes native GDI Unicode test |
| Windows release DLL/diagnostics link | Passed |
| AEX PE x64/DLL/exports/PiPL | Passed |
| PiPL cross layout | Byte-identical to our own issued Preview 1 fixture |
| Dependency notices | Bundled from the exact 76 locked/vendored packages |
| Native standalone setup | Compiled; no Windows execution claim |
| Windows LoadLibrary / GDI / dialog / install lifecycle | Not run; Wine server socket is prohibited by the sandbox |
| After Effects execution / project migration / original-vs-new renders | Not run |
| GPU / MFR | Not implemented or advertised |

AEX SHA-256:
`39d626a175fcb9af683c8d3c1fea4698bad40f42330d2cb33de9b310a6693815`.
Source build ID and file checksums are in the delivered BUILD_REPORT/SHA256SUMS.
The setup embeds this AEX and the bundled notices. It requires no development
stack, account or activation on the user's PC.

## Installation scope

Close AE and run the standalone setup. Its shared MediaCore/GlitchTrace destination
matches the existing installer default. Files are staged and old payload files
are backed up before replacement. User project files/settings are untouched.
Run the copied Uninstall-GlitchTrace.exe to remove this payload; modified files,
other versions, backups and that local removal helper are retained. An existing
Inno registration/AppId is untouched. Clean standalone installs do not add an
Apps/Start entry or offer an alternate destination; the separate Inno route and
portable installation remain available.

File-operation tests cover clean installation, update backups, preservation of
user edits/other files, preflight failures and path traversal rejection. They do
not substitute for Windows locked-DLL/partial-commit rollback/upgrade tests.

## Remaining plan acceptance

Execute HOST_CHECKS in the user's actual Windows/AE build. Priorities: load/apply,
full/half/asymmetric preview and cropped ROI with preceding buffer expansion,
8/16/32 bpc/HDR/alpha, native text editor/DPI/empty/Cyrillic/long labels, Apply/Cancel,
undo/save/reopen, Preview 1 project migration and actual installation/recovery.
Then resolve reference defaults/detection/font/temporal differences, measure
performance, implement a suitable GPU path and audit/test MFR concurrency.
The native GDI/custom-data paths are implemented/compiled, not host accepted.
No request, test or capability is relabeled complete merely because it compiled.

The earlier offline-alpha reports describe the first source-only step before
Rust was installed. This review and the package BUILD_REPORT supersede their
then-current tool-availability statements.
