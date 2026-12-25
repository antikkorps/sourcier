#!/usr/bin/env python3
"""Measure indexall cost on Linux with only the Python standard library.

Preparation is a separate process. `series` measures repeated queries after one
Scan::open; `query-process` measures peak RSS of a fresh open + one query.
"""
import argparse
import json
import math
import os
import shutil
import subprocess
import sys
from pathlib import Path

from cost_process import ROOT, run_json

COMMON = " ".join(f"w{i}" for i in range(32))


def parse_args():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--example", type=Path, default=ROOT / "target/release/examples/cost")
    parser.add_argument("--sizes", type=int, nargs="+", default=[100000, 200000, 400000])
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--timeout", type=float, default=120.0)
    parser.add_argument("--corpus", choices=["ordinary", "dense", "both"], default="both")
    parser.add_argument("--output", type=Path, default=ROOT / "measures/cost/results.jsonl")
    parser.add_argument("--work-root", type=Path, default=Path("/tmp/opencode"))
    parser.add_argument("--overwrite", action="store_true")
    return parser.parse_args()


def query_specs(corpus):
    if corpus == "ordinary":
        return [
            ("single word", "w4999", "any", "passage"),
            ("every tenth", "sun", "any", "passage"),
            ("common word", "the", "any", "passage"),
            ("32 words", COMMON, "any", "passage"),
            ("phrase", '"the sun"', "any", "passage"),
            ("absent word", "nowhere", "any", "passage"),
            ("all", "the sun", "all", "passage"),
            ("distinct texts", "the", "any", "text"),
        ]
    return [
        ("dense any", COMMON, "any", "passage"),
        ("dense all", COMMON, "all", "passage"),
        ("dense texts any", COMMON, "any", "text"),
        ("dense texts all", COMMON, "all", "text"),
    ]


def base_record(kind, corpus, size, store_bytes, revision, spec, run, wall_us, rss):
    name, text, mode, each = spec or ("open", "", "open", "open")
    return {
        "kind": kind,
        "corpus": corpus,
        "size": size,
        "store_bytes": store_bytes,
        "revision": revision,
        "query": name,
        "text": text,
        "mode": mode,
        "each": each,
        "run": run,
        "wall_us": wall_us,
        "peak_rss_bytes": rss,
    }


def write_record(output, record):
    output.write(json.dumps(record, sort_keys=True) + "\n")
    output.flush()


def measure_open(args, corpus, size, directory, store_bytes, revision, output):
    for run in range(args.runs):
        measured, wall_us, rss = run_json([args.example, "open", directory], args.timeout)
        record = base_record(
            "open-process", corpus, size, store_bytes, revision, None,
            run, wall_us, rss,
        )
        record.update(measured[0])
        record["query_us"] = 0
        write_record(output, record)


def measure_series(args, corpus, size, directory, store_bytes, revision, specs, output):
    encoded = [f"{name}|{text}|{mode}|{each}" for name, text, mode, each in specs]
    measured, wall_us, rss = run_json(
        [args.example, "series", directory, str(args.runs), *encoded],
        args.timeout,
    )
    counts = [0] * len(specs)
    for item in measured:
        index = item["spec"]
        run = counts[index]
        counts[index] += 1
        record = base_record(
            "series", corpus, size, store_bytes, revision,
            specs[index], run, wall_us, rss,
        )
        record.update(item)
        write_record(output, record)


def measure_memory(args, corpus, size, directory, store_bytes, revision, specs, output):
    selected = [specs[0], specs[-1]] if len(specs) > 1 else specs
    for spec in selected:
        name, text, mode, each = spec
        for run in range(args.runs):
            measured, wall_us, rss = run_json(
                [args.example, "query", directory, text, mode, each],
                args.timeout,
            )
            record = base_record(
                "query-process", corpus, size, store_bytes, revision,
                spec, run, wall_us, rss,
            )
            record.update(measured[0])
            write_record(output, record)


def measure_size(args, corpus, size, revision, output):
    directory = args.work_root / f"indexall-cost-{os.getpid()}-{corpus}-{size}"
    if directory.exists():
        raise RuntimeError(f"refusing to reuse {directory}")
    directory.parent.mkdir(parents=True, exist_ok=True)
    try:
        measured, wall_us, rss = run_json(
            [args.example, "prepare", corpus, str(size), directory], args.timeout
        )
        store_bytes = (directory / "passages.bin").stat().st_size
        record = base_record(
            "prepare-process", corpus, size, store_bytes, revision, None,
            0, wall_us, rss,
        )
        record.update(measured[0])
        record.update(query="prepare", mode="prepare", each="prepare", query_us=0)
        write_record(output, record)
        specs = query_specs(corpus)
        measure_open(args, corpus, size, directory, store_bytes, revision, output)
        measure_series(args, corpus, size, directory, store_bytes, revision, specs, output)
        measure_memory(args, corpus, size, directory, store_bytes, revision, specs, output)
    finally:
        shutil.rmtree(directory, ignore_errors=True)


def main():
    args = parse_args()
    if not sys.platform.startswith("linux"):
        raise SystemExit("this measurement driver currently requires Linux ru_maxrss units")
    if (
        args.runs < 1
        or any(size < 1 for size in args.sizes)
        or not math.isfinite(args.timeout)
        or args.timeout <= 0
    ):
        raise SystemExit("sizes and runs must be positive; timeout must be finite and positive")
    if args.output.exists() and not args.overwrite:
        raise SystemExit(f"refusing to overwrite {args.output}; pass --overwrite")
    args.example = args.example.resolve()
    args.work_root = args.work_root.resolve()
    args.work_root.mkdir(parents=True, exist_ok=True)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    revision = subprocess.check_output(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
    ).strip()
    corpora = ["ordinary", "dense"] if args.corpus == "both" else [args.corpus]
    with args.output.open("w") as output:
        for corpus in corpora:
            for size in args.sizes:
                measure_size(args, corpus, size, revision, output)
    print(f"wrote {args.output}")


if __name__ == "__main__":
    main()
