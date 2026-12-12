"""Bundle notices from the exact locked vendored or cached dependencies, without network access."""
from pathlib import Path
import json, shutil, subprocess, tomllib
ROOT=Path(__file__).resolve().parents[1]
def main():
    if not __debug__:
        raise SystemExit('License checks require Python without -O.')
    # The connected build runs cargo fetch. A vendor directory is optional.
    cached = {}
    if not (ROOT/'vendor').is_dir():
        result = subprocess.check_output(
            ['cargo', 'metadata', '--format-version', '1', '--offline', '--locked'], cwd=ROOT)
        cached = {(p['name'], p['version'], p['source']): Path(p['manifest_path']).parent
                  for p in json.loads(result)['packages'] if p.get('source')}
    destination=ROOT/'dist/third-party-licenses'
    if destination.exists():shutil.rmtree(destination)
    count=0
    for package in tomllib.loads((ROOT/'Cargo.lock').read_text())['package']:
        if 'source' not in package:continue
        name,version=package['name'],package['version']
        source=cached.get((name,version,package['source']), ROOT/'vendor'/name)
        if not (source/'Cargo.toml').is_file():source=ROOT/'vendor'/f'{name}-{version}'
        metadata=tomllib.loads((source/'Cargo.toml').read_text(encoding='utf-8'))['package']
        if metadata['name']!=name or metadata['version']!=version:
            source=ROOT/'vendor'/f'{name}-{version}'
            metadata=tomllib.loads((source/'Cargo.toml').read_text(encoding='utf-8'))['package']
        assert metadata['name']==name and metadata['version']==version,(name,version)
        files={p for pattern in ['LICENSE*','LICENCE*','COPYING*','COPYRIGHT*','NOTICE*'] for p in source.glob(pattern) if p.is_file()}
        # This target-only dependency carries its complete license in AUTHORS.
        if name == 'r-efi' and (source/'AUTHORS').is_file():
            authors=source/'AUTHORS'
            assert 'Permission is hereby granted' in authors.read_text(encoding='utf-8')
            files.add(authors)
        if metadata.get('license-file'):
            explicit=(source/metadata['license-file']).resolve()
            assert explicit.is_relative_to(source.resolve()) and explicit.is_file(),explicit
            files.add(explicit)
        if not files:
            fallback=ROOT/'licenses/omitted-crate-notices'/f'{name}-{version}'
            notice=(fallback/'PACKAGE.txt').read_text(encoding='utf-8')
            assert notice.splitlines()[0] == f'{name}-{version}'
            assert f"License: {metadata.get('license')}" in notice
            files={p for p in fallback.iterdir() if p.is_file() and p.name.upper().startswith(('LICENSE','LICENCE','COPYING','COPYRIGHT','NOTICE'))}
        assert files,f'Missing license text for {name} {version}'
        out=destination/f'{name}-{version}';out.mkdir(parents=True)
        for p in sorted(files):shutil.copy2(p,out/p.name)
        (out/'PACKAGE.txt').write_text(f"{name} {version}\nLicense: {metadata.get('license','license-file')}\nRepository: {metadata.get('repository','not specified')}\n",encoding='utf-8')
        count+=1
    print(f'Bundled exact locked licenses for {count} dependencies.')
if __name__=='__main__':main()
