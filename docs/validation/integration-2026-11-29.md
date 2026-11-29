# Account A integration of the returned v4.6 source

Input archive: GlitchTrace-source-20261129T025024Z-B-21b193541ab9.zip.
SHA-256: 21b193541ab9a949226e332e1990a45e93da83f29326cf495951d2ce14e44644.
3538 manifest entries verified; archive paths/symlinks/duplicates inspected.
Original recorded repository source and current canonical main both resolve to
`d374160c0e6b58d8b74f5cb691933ce073464cfa`. No later G-only commits exist.
The private original ZIP is unavailable locally after maintenance; its canonical
source revision remains recoverable in Git. This is source integration, not B's
unavailable Git history being merged.

## Included and preserved

- Complete returned public project source, assets, lockfile, build/resource and
  installer code, dependency notices, tests, native/ES3 tools and relevant docs.
- All returned runtime/assets/build-support/installer files match the handback.
- Canonical-only `.gitignore`, archive tools/tests, reference inventory helper
  and legacy renderer example retained. Export omission is not a deletion request.
- Factory snapshot and 133 issued parameter identities preserved. Version 4.6.0.
- Private outer guidance, archive marker, user reference and dependency caches
  excluded from the public commit. Needed Rust packages are provisioned by CI.
- after-effects 0.4.0 vendor compared against the checksum-verified original crate:
  no modified dependency files that would be lost on registry provisioning.

## Integration adaptations

- Removed only the archive Cargo vendor override; retained Windows static CRT.
  The workflow vendors exact locked packages and applies its own temporary config.
- Windows artifacts include the commit SHA and are validation-only. Disabled
  automatic v4.6 release creation: B's already-issued GNU packages must not be
  replaced with changed MSVC outputs under the same product/version identity.
- Retained renderer fixture explicitly selects legacy synthetic settings, so its
  three green objects still work without changing the owner's white/40 factory.
- Connected mode/state takes precedence over historical B-only transfer notes.

## Evidence

Integrated Linux: 120 Rust tests passed; formatting/clippy; three Python archive
checks; version and parameter invariants; 19 production-generated JSX mock checks;
Acorn 8.15.0 strict ES3 with seven self-tests and five exact host source payloads.
The preserved three-region example also ran successfully. These are actual source
checks, not AE execution. Windows CI evidence is recorded after the pushed run.

The user-reported nine-Nulls-then-crash case remains unaccepted in AE. No GPU/MFR,
reference fidelity, Windows UI or AE success is inferred from this integration.
Existing 4.6 build hashes in the handback are historical evidence, not new MSVC
artifact hashes. No new stable-host or 100% completion claim is made.

First Windows run 46218896243 passed native tests, MSVC link, PE/load and
install/reinstall/uninstall checks, then failed only because cleanup attempted
to remove the directory already removed by Inno. Guarded that optional final
cleanup with Test-Path; original lifecycle assertions remain unchanged.
