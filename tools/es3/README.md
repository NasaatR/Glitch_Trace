# Final AE host JSX syntax gate

Acorn 8.15.0 is vendored from the previously verified official package, with MIT
license and package provenance. tools/check-es3.cjs parses only; no eval or scene
mutation. Options: ecmaVersion 3, script, allowReserved never, locations, plus an
AST reserved Identifier/bare property/member check. Legal quoted/bracket forms
and protectedRegion remain legal. Seven positive/negative self-tests are required.

Build-Cross.py and Build-Windows.ps1 gate assets/import-nulls.jsx and four exact
production-generated export_fixture host payloads. No host directives are present;
unresolved/unknown directives block the gate. The template is included into the
native AEX by Rust include_str, so the final packaged binary is separately checked
for that exact asset's presence. Reports retain file/hash/options/error locations.
Passing conservative syntax does not verify ExtendScript builtins, AE APIs,
expressions, Windows UI or host behavior. Node is a build prerequisite only.
