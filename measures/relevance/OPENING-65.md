# #65 · Opening cost and scaling

## Opening-time budget for either candidate

**At most 1.20 times the baseline median wall time for Scan::open on
each store** (20% overhead). This is an acceptance limit, not a measured
time. Compare release builds against d885173 on the same idle machine,
same bytes, same limits, warm filesystem cache. For each of the three #61
stores do five warm-ups per build then 30 timed opens per build in rotating
order. Time from entry through return of the usable scan including decoding
and indexing. Drop each scan outside the timer. Exclude process startup,
writing and searching. Report medians in ms, ratios, p95 and peak RSS.
Do not substitute the historical whole-query timings. If only fresh stores
exist, publish their sizes and label the budget check a replication.

## Growth beyond the original stores

Let N count passages, W count input bytes including titles and URLs,
and G count distinct (origin, text) pairs, at most N. With hash tables
and bounded passage length, expect O(W + N) additional time for either
rule. B visits each occurrence once and resolves groups in another pass,
with O(G + N) extra space. A needs linear sequence matching and hashing
of frames, with O(W + N) extra space. Avoid comparing every pair of
pages or copying a title for each passage. These are expected costs,
not worst-case guarantees against collisions or memory pressure.

Use the 41,281-passage #61 store at 1, 2, 5 and 10 copies (41,281,
82,562, 206,405 and 412,810 passages). Preserve order within each copy.
Use distinct URL paths on one origin. Test two series separately.

- **Repeated** — preserve titles and texts so the same groups grow.
- **Distinct** — prepend the copy number and a space to every title
  and passage, recalculating offsets. This separates groups across copies
  and keeps title prefixes aligned. Use identical input for all builds.

Use the library harness for all sizes. The default 100,000 passages
would reject 5× and 10×. Set the same benchmark-only limits on all builds
(500,000 passages, 2 GiB store, 256-byte passages, 66,000-byte titles and
16,384-byte URLs). No change to shipped limits. Record actual file bytes,
passage and group counts, median ms, ns per passage, p95 and peak RSS.

For each series require median time at each larger size divided by its
1× median to be at most 1.25 times the copy count (2.5×, 6.25×, 12.5×).
Also require candidate/default ≤ 1.20 at **each** size. The first limit
catches shared slowdowns that a relative comparison could hide. Predict
roughly tenfold time at 10×. Report the two memory curves separately.
