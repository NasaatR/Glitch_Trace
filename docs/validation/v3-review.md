# GlitchTrace v3 — updater regression and delivery review

## Report and cause

The user installed v2 and supplied After Effects' duplicate-effect warning. It
named the active MediaCore/GlitchTrace/GlitchTrace.aex and our installer's own
Backups/GlitchTrace-1793823851867863100/GlitchTrace.aex. Storing an AEX backup
inside the plugin tree let AE discover the second effect. This was our updater
regression. The screenshot establishes the prior install/scan failure, without
establishing rendering, save/reopen or corrected v3 acceptance.

## Correction

- New recovery files live outside Adobe, in
  `%ProgramData%\Nasaat\GlitchTrace\Recovery\Update-…`; AEX snapshots end `.aex.bak`.
  All snapshots are byte-verified before modifying installed files.
- Old GlitchTrace-named AEX candidates must contain the exact persistent PiPL
  match name in a valid x64 PE DLL. Scanning never loads candidate code. It
  covers standard shared MediaCore and installed AE plugin roots, including
  faulty Backups and stale stage folders. Other effects are preserved. Custom
  plugin roots outside these locations need separate inspection.
- Verified non-loadable `.pending` files share the target directory, allowing
  same-volume replacement even if ProgramData and Program Files differ in drive.
  Old duplicates are parked with a non-loadable suffix before final cleanup.
  Completed replacements/retirements roll back on reported transaction errors;
  recovery records survive. Power-loss recovery is not claimed to be automatic.
- Repeat install skips identical payload files. Native setup enumerates running
  Adobe hosts and offers Retry/Cancel without terminating processes; a named
  mutex prevents concurrent setup instances. Native runtime execution is unrun.
- Optional Inno source moves recovery outside Adobe and cleans its known owned
  legacy backup/stage folders. Inno was not compiled/executed in this session.

No renderer behavior, parameter identity/order, schema 1 text storage, match name,
category or installer AppId was changed. v2 CPU optimizations are retained.

## Executed checks

32 Linux Rust tests passed: 2 blur, 3 frame, 7 installer, 4 labels, 14 render,
2 PiPL. The installer set includes exact reported layout, per-AE/stale copies,
foreign identity preservation, external non-loadable snapshots, idempotence,
preflight rejection, symlink refusal and injected replacement/retirement errors.
The rollback test verifies same-parent renames and restoration of old files/copies.

Format, Linux and Windows-target clippy with warnings denied passed. Windows
integration tests compiled; actual x64 AEX/diagnostics linked and standalone
setup compiled with warnings denied. AEX PE exports/PiPL/native 3.0.0 metadata
passed structural checks. Setup version is 3.0.0.0. Product ZIP entries are unique,
CRC checked and byte-matched to the setup payload; the exact built AEX is embedded
in the setup. No private reference, extracted original assets, source/vendor or
preferences are product payloads.

Real own v1, v2 and v3 AEX files passed identity checks; the private reference was
rejected. Actual v2/v3 bytes passed a Linux filesystem update simulation using
the reported folder layout plus stale stage and per-AE copies: one new active
AEX, three copies retired, four exact external `.bak` snapshots. Reinstall changed
zero files; removal retained recovery. See v3-upgrade.json for exact AEX hashes.
This is filesystem evidence on Linux, not an executed Windows installer.

## Version and delivery

Public v3 / Cargo 3.0.0 / PiPL 3.0.0 Release build 0 / Windows 3.0.0.0. Cargo is
authoritative; generated installer metadata and package names are synchronized.
GlitchTrace_v3_Setup.exe and GlitchTrace_v3_Portable.zip are fresh builds; issued
v1/preview/v2 files remain unchanged. Setup/ZIP hashes are in SHA256SUMS.txt.
AEX SHA-256: `fc771b096e660392f5e61c4dda1ff6033fc8fceef6e1954806f70bd003d2123e`.

Short workspace-only sandbox exports are supplied for direct downloading instead
of native Library page URLs. Canonical artifacts/source are saved separately.
Client-side download behavior was not exercised here. No source-return archive
or GitHub operation is performed.

## Remaining verification

Actual v3 Windows installation/update/rollback/removal, running-host/mutex guards,
AE startup without duplicates, render/ROI/HDR, GDI/editor, save/reopen/undo and old
project migration are unrun. Wine's required server socket remains prohibited;
no repeated bypass attempt was made. Exact reference fidelity and GPU/MFR remain
open. This release is not a claim of 100% plan completion or baseline acceptance.

Close Adobe applications, run the v3 setup over the old version and reopen AE.
The reported backups are cleaned automatically; manual deletion is unnecessary.
Continue docs/HOST_CHECKS.md and fix observed host failures before acceptance.
