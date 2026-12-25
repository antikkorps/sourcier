# Cost of `indexall`

This folder keeps a reproducible synthetic speed and peak-memory baseline for
stores larger than the disk-backed tests. It does not change ranking code and
does not reach the network.

## Protocol

The release example has four measurement modes:

- `prepare CORPUS SIZE DIR` creates and commits a fresh store in its own
  process, reporting `commit_us`; the driver records a `prepare-process` row;
- `series DIR REPEATS SPEC...` opens once and measures repeated queries, for
  query time without repeatedly paying `Scan::open`;
- `query DIR QUERY MODE EACH` opens and performs one query in a fresh process,
  for per-process peak RSS;
- `open DIR` is the open-only baseline.

The `series` repeats are consecutive samples in one process, in fixed query
order, without a warm-up or interleaving. They are not independent fresh-process
runs; cache and order effects remain part of this protocol. The `open` and
`query` processes are independent.

`CORPUS` is `ordinary` or `dense`. Ordinary passages contain 23 words normally
(`the` plus 22 generated words), and 24 every tenth passage (`the sun` plus 22).
Dense passages contain the same 32 words `w0` through
`w31` in every passage, plus a suffix from `x0` through `x6`. Both corpora use
one page and one passage per page. The example sets the passage-count limit to
1,000,000 and the store-file limit to 1 GiB; the default 240-byte passage limit
applies.

Build once, then run the driver:

```bash
cargo build --release -p indexall --example cost
python3 measures/cost/measure.py \
  --sizes 100000 200000 400000 --runs 5 --corpus both \
  --output /tmp/opencode/cost-results.jsonl
```

To regenerate the committed raw file, use `--output
measures/cost/results.jsonl --overwrite`. The driver refuses to overwrite an
existing file without that flag. Temporary stores are PID-scoped below
`/tmp/opencode` and are removed after each size.

The driver uses only the Python standard library and Linux `os.wait4`:
`ru_maxrss` is converted from KiB to bytes. There is no portable standard-
library Rust peak-RSS API, so the driver currently requires Linux. Each child
has a finite, positive `--timeout` (120 seconds by default), and
stdout/stderr go to temporary files so a large series cannot fill a pipe and
deadlock the driver. It records
`commit_us`, `open_us`, `query_us`, wall time, hit count, checksum, file size,
revision and peak RSS. `series` wall time and RSS describe the whole series
process; use `query-process` records for fresh-open + one-query memory
measurements. Those fresh-process records cover the first and last query spec
of each corpus (ordinary `single word` and `distinct texts`; dense `dense any`
and `dense texts all`), not every query/mode combination.

All queries scan every passage. Labels such as `single word`, `common word` and
`absent word` describe the synthetic text, not selectivity; their costs are
similar because ranking reads the whole store. The peak-RSS driver is verified
on Linux only; macOS is not supported by this driver.

See [RESULTS.md](RESULTS.md) for the five-run tables and measurement notes,
and `results.jsonl` for every raw record.
