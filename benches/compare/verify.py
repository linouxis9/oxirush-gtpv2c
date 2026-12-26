#!/usr/bin/env python3
"""Check all shared inputs before comparing the two programs."""

from collections import defaultdict
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
RUST = HERE.parent / "target/release/measure"
GO = HERE.parent / "target/release/go-gtp"


def output(*args):
    return subprocess.run(args, check=True, text=True, stdout=subprocess.PIPE).stdout.strip()


def fields(lines):
    # The canonical order within each field is the order of its occurrences.
    values = defaultdict(list)
    for line in lines.splitlines():
        key, value = line.split()
        values[key].append(value)
    return values


def compare(name):
    wire = output(RUST, "hex", name, "1")
    rust = fields(output(RUST, "verify", name, "1"))
    go = fields(output(GO, "verify", "1", wire))
    if not rust["sequence"] or rust["wire"] != [wire]:
        raise SystemExit(f"{name}: Rust did not read and reproduce the input")
    differences = [key for key in sorted(rust.keys() | go.keys()) if rust[key] != go[key]]
    if differences:
        raise SystemExit(f"{name}: outputs differ for {', '.join(differences)}")
    count = sum(map(len, rust.values())) - 1
    print(f"{name}: {count} field reads and {len(wire) // 2} encoded octets agree")


if __name__ == "__main__":
    for sample in ("echo", "csr", "csresp", "mbr", "go-gtp-csr"):
        compare(sample)
