"""Reproduce the locked R2 cases, motion tests and reference PPM. No host required."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import statistics
import subprocess
from compare_benchmarks import compare, load

ROOT = Path(__file__).resolve().parents[1]
GOLD = ROOT / 'docs/validation'
FIXTURE = '7c98ec64400a99dc9aa3fbd9111aca65252602a666768ebd33efe21eb436be4a'
CASES = {
    'core': ('benchmark_core', ['7', '--extended'], GOLD / 'astra-r2/r2.jsonl'),
    'motion': ('benchmark_motion', ['3'], GOLD / 'astra-r3/baseline-motion.jsonl'),
}


def capture(directory, output, group):
    program, args, reference = CASES[group]
    exe = directory / (program + ('.exe' if os.name == 'nt' else ''))
    with output.open('wb') as stream:
        subprocess.run([exe, *args], stdout=stream, cwd=ROOT, check=True)
    data = load(output)
    compare(load(reference), data)
    if group == 'motion':
        for name, row in data.items():
            for key in ['detect_median_ms'] + (['temporal_median_ms'] if 'echo' in name else []):
                if not math.isfinite(row[key]) or row[key] <= 0:
                    raise ValueError(f'Invalid {key} in {name}')
    return data


def aggregate(rounds, path):
    rows = {}
    for case, first in rounds[0].items():
        row = dict(first)
        for key, value in first.items():
            if key.endswith('_ms') and value is not None:
                row[key] = statistics.median(r[case][key] for r in rounds)
        rows[case] = row
    path.write_text(''.join(json.dumps(r) + '\n' for r in rows.values()), encoding='utf8')
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--paired', type=Path, help='Baseline release/examples directory built with the same drivers')
    parser.add_argument('--rounds', type=int, default=1, choices=range(1, 21))
    parser.add_argument('--out', type=Path, default=ROOT/'target/uhd')
    opts = parser.parse_args()
    opts.out.mkdir(exist_ok=True, parents=True)
    subprocess.run(['cargo', 'build', '--locked', '--release', '--example', 'benchmark_core',
                    '--example', 'benchmark_motion', '--example', 'render_fixture'], cwd=ROOT, check=True)
    path = Path(os.environ.get('CARGO_TARGET_DIR', ROOT/'target')) / 'release/examples'
    ppm = opts.out/'fixture.ppm'
    subprocess.run([path / ('render_fixture.exe' if os.name == 'nt' else 'render_fixture'), ppm], cwd=ROOT, check=True)
    if hashlib.sha256(ppm.read_bytes()).hexdigest() != FIXTURE:
        raise ValueError('Reference PPM mismatch')
    dirs = {'current': path}
    if opts.paired:
        dirs['original'] = opts.paired.resolve()
    for group in CASES:
        samples = {name: [] for name in dirs}
        for i in range(opts.rounds):
            for name in (list(dirs) if i % 2 else list(reversed(dirs))):
                print(group, i + 1, name, flush=True)
                samples[name].append(capture(dirs[name], opts.out / f'{group}-{name}-{i+1}.jsonl', group))
        merged = {name: aggregate(data, opts.out / f'{group}-{name}.jsonl') for name, data in samples.items()}
        if opts.paired:
            print(*compare(merged['original'], merged['current']), sep='\n', flush=True)
    print('Exact PPM and 12 mask, region-count and output-hash checks passed.')


if __name__ == '__main__':
    main()
