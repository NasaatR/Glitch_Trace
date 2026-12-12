"""Build real Windows x64 binaries and an offline standalone setup from Linux.
Requires Rust + x86_64-pc-windows-gnu target, MinGW gcc/windres, Python 3.11+.
No Git, GitHub, Wine or credentials. Never implies Windows/AE execution.
"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import zipfile
from release_version import version_info, version_resource

ROOT = Path(__file__).resolve().parents[1]

def run(*args, env=None):
    print('+', ' '.join(map(str,args)), flush=True)
    subprocess.run(list(map(str,args)),cwd=ROOT,env=env,check=True)

def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

def main():
    os.chdir(ROOT)
    info=version_info()
    version=info['package'];prefix=info['prefix']
    run(sys.executable,'tools/release_version.py','--check')
    run(sys.executable,'tools/check_parameter_compat.py')
    run(sys.executable,'tests/test_build_checks.py')
    sources=sorted([ROOT/'Cargo.toml',ROOT/'Cargo.lock',ROOT/'build.rs',ROOT/'.cargo/config.toml',ROOT/'tools/release_version.py',ROOT/'tools/Build-Cross.py',
        ROOT/'installer/version.iss',ROOT/'installer/GlitchTrace.iss',ROOT/'tools/collect_licenses.py',ROOT/'tools/check_parameter_compat.py',ROOT/'tools/verify_pe.py',ROOT/'tools/check-es3.cjs',ROOT/'tools/es3/acorn/dist/acorn.js',ROOT/'examples/export_fixture.rs']+
        list((ROOT/'src').rglob('*.rs'))+list((ROOT/'build_support').rglob('*.rs'))+
        list((ROOT/'installer').glob('*.rs'))+
        [p for directory in ['licenses','assets'] for p in (ROOT/directory).rglob('*') if p.is_file()])
    source_hash=hashlib.sha256(''.join(p.relative_to(ROOT).as_posix()+':'+digest(p)+'\n' for p in sources).encode()).hexdigest()
    env=os.environ.copy();env['GLITCHTRACE_BUILD_SHA']='offline-source:'+source_hash[:20]
    env['GLITCHTRACE_DISPLAY_VERSION']=info['display']
    env.setdefault('CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER','x86_64-w64-mingw32-gcc')
    if not shutil.which(env['CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER']):raise SystemExit('MinGW linker unavailable.')
    if not shutil.which('node'):raise SystemExit('Node is required for the final ES3 host JSX gate.')
    target='x86_64-pc-windows-gnu'
    run('cargo','fmt','--all','--','--check',env=env)
    run('rustfmt','--edition','2024','--check','installer/standalone.rs',env=env)
    run('cargo','test','--locked','--offline',env=env)
    run('cargo','run','--quiet','--locked','--offline','--bin','glitchtrace-diagnostics','--','--help',env=env)
    jsx_status='not run'
    if shutil.which('node'):
        fixture=ROOT/'target/export-qa'
        run('cargo','run','--quiet','--locked','--offline','--example','export_fixture','--',fixture,env=env)
        checked=subprocess.check_output(['node','tools/check_export_jsx.js',str(fixture/'coordinates.jsx')],cwd=ROOT,env=env,text=True)
        result=json.loads(checked)
        (fixture/'jsx-contract.json').write_text(checked,encoding='utf-8')
        jsx_status=f'{result["checks"]} generated-JSX Node contract checks passed; not AE execution'
        syntax=subprocess.check_output(['node','tools/check-es3.cjs','assets/import-nulls.jsx',
            *[str(fixture/name) for name in ['coordinates.jsx','coordinates-direct.jsx','range.jsx','range-direct.jsx']]],cwd=ROOT,env=env,text=True)
        (fixture/'es3.json').write_text(syntax,encoding='utf-8')
    run('cargo','clippy','--locked','--offline','--all-targets','--','-D','warnings',env=env)
    run('cargo','clippy','--locked','--offline','--all-targets','--target',target,'--','-D','warnings',env=env)
    run('cargo','test','--locked','--offline','--target',target,'--no-run',env=env)
    run('cargo','build','--release','--locked','--offline','--target',target,env=env)
    dist=ROOT/'dist';dist.mkdir(exist_ok=True)
    shutil.copy2(ROOT/f'target/{target}/release/glitchtrace.dll',dist/'GlitchTrace.aex')
    shutil.copy2(ROOT/f'target/{target}/release/glitchtrace-diagnostics.exe',dist/'glitchtrace-diagnostics.exe')
    run(sys.executable,'tools/verify_pe.py',dist/'GlitchTrace.aex','--version',version,env=env)
    run(sys.executable,'tools/collect_licenses.py',env=env)
    for f in ['LICENSE','THIRD_PARTY_NOTICES.md','README.md']:
        shutil.copy2(ROOT/f,dist/f)
    if (dist/'docs').exists():shutil.rmtree(dist/'docs')
    shutil.copytree(ROOT/'docs',dist/'docs')
    (dist/'docs/validation').mkdir(parents=True, exist_ok=True)
    for name in ['jsx-contract.json', 'es3.json']:
        shutil.copy2(fixture/name, dist/'docs/validation'/('current-build-'+name))
    notice=(f'GlitchTrace {info["display"]}\n\nDouble-click {prefix}_Setup.exe.\n'
        'Close After Effects first. Approve the normal Windows administrator prompt.\n'
        'Open AE: Effects > Nasaat > GlitchTrace; set Key Color and Show Mask.\n'
        'Appearance > Open Style Studio opens a sample preview with six style pages.\n'
        'Track Animation > Track & Create Nulls analyzes Work Area or Layer In / Out.\n'
        'Default: every-frame keys, one Null per lifetime, trimmed to appearance/death.\n'
        'Track & Export Animation saves full Work Area/Layer InOut data as CSV/JSON/JSX.\n'
        'Saving is streamed, verified and cancellable before replacing the chosen file.\n'
        'Coordinate Export retains Current/Recent Snapshot Nulls. See TRACKING.md.\n'
        'Text > Choose Installed Font sets any available Windows font for all readouts.\n'
        'Text > Edit Text opens the Unicode text editor.\n'
        'Settings and Diagnostics > Copy Current Settings copies a portable snapshot.\n'
        'Manage Presets includes six Motion presets. See docs/MOTION_48.md.\n'
        'Manage Presets saves multiple named snapshots; Copy/Paste shares them.\n'
        'Restore GlitchTrace Default loads the supplied common white/40/Cross preset.\n'
        'The read-only GlitchTrace Default is also pinned in Manage Presets.\n'
        'New effects/Reset use common defaults; personal presets remain explicit.\n'
        'Text > Placement / Type and Style / Procedural Data control new label looks.\n'
        'Motion and Stabilization > Enable Stabilization opts into 1-4 previous inputs.\n'
        'Text > Label Content selects speed, dimensions or a variable template.\n'
        'Center Markers > Motion and Trails controls trails/vectors (up to 16 inputs).\n'
        'Settings and Diagnostics > Coordinate Export saves CSV/JSON/AE Null JSX.\n'
        'Graphics Only is directly in Detection. Renderer is CPU; GPU plan is included.\n'
        'Updates retire identified older copies and back up files outside Adobe.\n'
        'Recovery: %ProgramData%/Nasaat/GlitchTrace/Recovery (non-loadable .bak files).\n'
        'AE projects/settings are not modified. Close Adobe apps when prompted.\n'
        'Remove this payload with Uninstall-GlitchTrace.exe in the plugin folder.\n'
        'The standalone setup uses the default shared Adobe MediaCore folder.\n'
        'It leaves an existing Inno uninstall registration unchanged.\n\n'
        'Host validation: AE load/render, Windows GDI/dialog, install execution and upgrade\n'
        'are untested here. CPU 8/16/32 bpc; GPU/MFR are not implemented/advertised.\n'
        'This is not a claim of complete fidelity to the supplied reference.\n')
    (dist/'INSTALL_FIRST.txt').write_text(notice,encoding='utf-8')
    report={'schema_version':2,'package_version':version,'display_version':info['display'],'build_id':env['GLITCHTRACE_BUILD_SHA'],
        'source_sha256':source_hash,'build_host':sys.platform,'target':target,
        'toolchain':subprocess.check_output(['rustc','--version'],text=True).strip(),
        'source_checks':'format, Linux tests, Linux/Windows clippy passed; Windows tests compiled only',
        'jsx_contract':jsx_status,
        'jsx_syntax':'Acorn8.15.0 ecmaVersion3/script/allowReserved=never plus AST reserved identifiers; exact template + four production-generated payloads passed; not AE execution',
        'pe_pipl':'passed; cross encoder tested against own issued Windows PiPL',
        'windows_load':'not run: Linux cross-build session has no Windows/AE host',
        'installer':'standalone x64 update/duplicate retirement compiled; regression and rollback tests passed on Linux; Windows execution not run',
        'gdi_dialog':'Windows test compiled, not executed',
        'after_effects_execution':'v4.4 correct-Nulls-then-crash reported; v4.4.1 idle/memory guards retained; v4.6 upstream bake/export linked; actual AE retest unavailable',
        'reference_render_comparison':'not run',
        'parameter_compatibility':'134 issued names/ordinals/disk IDs retained; 83 mapped controls; common factory exact; AE migration unrun',
        'user_defaults':'bundled user-supplied common factory preset; 64 named local presets, clipboard import/export, bounded undo, legacy MyDefault import; personal presets explicitly applied',
        'label_cache':'32 immutable masks / 8000000 bytes; exact font-family/scale/bold/alignment keys; no GPU/MFR claim',
        'typography':'All 12 content modes support chosen system fonts/Bold; preserved default pixel look; native Style Studio sample preview with six pages; Windows UI execution unrun',
        'coordinate_export':'v4.6 full-range CSV/JSON/JSX; explicit comp-clock/lifetime/range metadata, streaming verified cancellable saves; contested association repair and reused candidate storage; idle-only mutations and native ownership retained; AE execution unrun',
        'stabilization':'shared stateless association; smoothing 1-4 frames, motion/trails/speed up to 16; hidden consumers skip history; dynamic source-time templates; Windows/AE execution unrun',
        'gpu_status':'CPU only; researched CUDA Driver API/AE route for RTX 5090; concrete implementation/qualification plan in docs/GPU_ROADMAP.md',
        'gpu_mfr':'not implemented or advertised'}
    (dist/'BUILD_REPORT.json').write_text(json.dumps(report,indent=2)+'\n')
    payload_files=[dist/'GlitchTrace.aex',dist/'glitchtrace-diagnostics.exe',dist/'LICENSE',
        dist/'THIRD_PARTY_NOTICES.md',dist/'README.md',dist/'INSTALL_FIRST.txt',dist/'BUILD_REPORT.json']
    payload_files += sorted(p for directory in ['docs','third-party-licenses'] for p in (dist/directory).rglob('*') if p.is_file())
    payload=ROOT/'target/install-payload.rs'
    payload.write_text('const FILES: &[(&str, &[u8])] = &[\n'+''.join(
        f'({json.dumps(p.relative_to(dist).as_posix(),ensure_ascii=False)}, include_bytes!({json.dumps(str(p.resolve()),ensure_ascii=False)})),\n'
        for p in payload_files)+'];\n')
    env['GLITCHTRACE_INSTALL_PAYLOAD']=str(payload)
    setup=dist/(prefix+'_Setup.exe')
    resource=ROOT/'target/setup-version.rc'
    resource.write_text(version_resource(info,'GlitchTrace Setup',setup.name,1),encoding='utf-8')
    resource_object=ROOT/'target/setup-version.o'
    run(env.get('GLITCHTRACE_WINDRES','x86_64-w64-mingw32-windres'),'-i',resource,'-o',resource_object,'-O','coff',env=env)
    run('rustc','--edition','2024','--target',target,'installer/standalone.rs','-D','warnings','-C','opt-level=s',
        '-C','panic=abort','-C','strip=debuginfo','-C','linker='+env['CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER'],
        '-C','link-arg='+str(resource_object),'-o',setup,env=env)
    portable=dist/(prefix+'_Portable.zip')
    with zipfile.ZipFile(portable,'w',zipfile.ZIP_DEFLATED,compresslevel=6,strict_timestamps=False) as z:
        for p in payload_files+[setup]:z.write(p,p.relative_to(dist).as_posix())
    sums=''.join(f'{digest(p)}  {p.name}\n' for p in [setup,portable,dist/'GlitchTrace.aex',dist/'glitchtrace-diagnostics.exe'])
    (dist/'SHA256SUMS.txt').write_text(sums)
    print(json.dumps({'setup':str(setup),'portable':str(portable),'report':str(dist/'BUILD_REPORT.json'),'aex_sha256':digest(dist/'GlitchTrace.aex')},indent=2))

if __name__=='__main__':main()
