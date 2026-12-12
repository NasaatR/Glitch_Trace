"""Compare two benchmark_core JSONL captures after verifying output parity."""
import argparse
import json
import math
from pathlib import Path
import re

TIMES = ("mask_median_ms", "render_median_ms")
IDENTITY = ("width", "height", "blur", "repeats", "regions", "output_hash")


def load(path):
    cases = {}
    for line_no, line in enumerate(path.read_text(encoding="utf-8-sig").splitlines(), 1):
        if not line.strip():
            continue
        row = json.loads(line)
        if not isinstance(row, dict):
            raise ValueError(f"{path}:{line_no} expected a JSON object")
        name = row["case"]
        if not isinstance(name, str) or not name or name in cases:
            raise ValueError(f"{path}:{line_no} missing or duplicate case name")
        for key in ("width", "height", "repeats", "regions", "blur"):
            value = row[key]
            if type(value) is not int or value < (0 if key in ("regions", "blur") else 1):
                raise ValueError(f"{name} invalid {key}")
        for key in ("output_hash", "mask_hash"):
            if key == "mask_hash" and key not in row:
                continue
            if type(row[key]) is not str or not re.fullmatch(r"[a-f0-9]{16}", row[key]):
                raise ValueError(f"{name} invalid {key}")
        for key in TIMES:
            t = row[key]
            if type(t) not in (int, float) or not math.isfinite(t) or t <= 0:
                raise ValueError(f"{name} invalid {key}")
        cases[name] = row
    if not cases:
        raise ValueError(f"{path} contains no benchmarks")
    return cases


def compare(before, after):
    if before.keys() != after.keys():
        raise ValueError("Mismatched benchmark cases")
    lines = []
    for case, old in before.items():
        new = after[case]
        differences = [k for k in IDENTITY if old[k] != new[k]]
        if old.get("mask_hash") != new.get("mask_hash"):
            differences.append("mask_hash")
        if differences:
            raise ValueError(f"{case} mismatch in {', '.join(differences)}")
        changes = [f"{old[k]:.3f} -> {new[k]:.3f} ms ({old[k] / new[k]:.2f}x)" for k in TIMES]
        lines.append(f"{case} | mask {changes[0]} | render {changes[1]} | {old['output_hash']}")
    return lines


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    try:
        for report in compare(load(args.baseline), load(args.candidate)):
            print(report)
    except (OSError, ValueError, KeyError, OverflowError) as exc:
        parser.error(str(exc))
