# #65 — Which answers still come too late after #64?

**Decision proposed before code.** Keep the default for now. Compare two
rules separately on the [independent cases](independent-65/PREDICTIONS.md).
B is the simpler way to recognise fixed site furniture. A is the stronger
hypothesis for the one reported case involving variable notices.

| #61 case | Passage before → now | Page now | What remains to explain |
|---|---:|---:|---|
| uk-07 · law enforcement | 17 → 2 | 1 | A competing provision is a legitimate hit. Protect this result. |
| sp-02 · passport stamp | 12 → 7 | 2 | Four texts must move behind the answer. A loan subheading could escape both rules. |
| sp-04 · 3939 | 65 → 9 | 1 | Six texts must move. Are enough of them notices quoting the title? |

All 24 close answers are in the first ten. These two Service Public
answers alone miss the first three. The [recorded ranks](results-one-per-text.jsonl)
do not identify today's intervening texts. The original first hits are
clues. Neither rule supplies missing vocabulary for plain questions.
The goal is to improve passage rank without sacrificing useful short
answers or the ability to locate the page.

## What we can observe

In [the walker](../../src/text.rs), h1–h6, li and p all cause block
boundaries. A block keeps only a byte range and a preformatted flag.
[Splitting](../../src/passages.rs) looks for sentence ends when a block
exceeds the byte limit. A passage need not be a sentence.
[The store](../../indexall/src/store/mod.rs) keeps the page title separately
and each passage's text, offsets and preformatted flag. It cannot tell a
heading from a paragraph. Recovering tags would require another reading,
and a list item can itself state the law.

[The first reading of #61](https://github.com/antikkorps/sourcier/issues/61#issuecomment-8000980524)
also found contents entries. A section name on a contents page need not
match that page's title. This trial deliberately leaves those entries,
subheadings and competing legal provisions alone unless they independently
meet the rule below. A general change to BM25 length normalisation would
also affect every short answer.

## A · Page label and recurring notices

1. On each HTTP(S) page take the longest nonempty sequence of words that
   both forms a whole non-preformatted passage and starts the page title.
   Use the store's word comparison throughout, independently of the query.
   This allows a site name after the title. With no such passage, abstain.
2. Mark standalone occurrences of that sequence on the page. For a longer
   non-preformatted passage containing the sequence exactly once, take the
   words before and after it as an ordered pair. Mark that passage only if
   the same pair occurs with a **different** page label on another page
   of the same origin (scheme, host and effective port). Either side may
   be empty. Count distinct labels, so mirrors alone prove nothing.
3. For each byte-identical text, require **every** occurrence to be marked.
   An unmarked copy, including one in a local file, protects the whole
   group. Decide this over the complete store before selecting hits.
4. For a marked group use `L + A` in place of `L` in the
   [documented score](../../docs/SPEC.md), once. Equivalently add
   0.75 inside `0.25 + 0.75 L/A` before rounding. Keep the actual mean,
   document frequencies, occurrences, matching, integer precision and
   reading-order ties. One mean is the corpus's own unit of length. It
   removes the short-text advantage even for a very short label and still
   affects a long notice. This is a hypothesis, with no fitted weight.

For example, “Watch Amber” and “Watch Indigo” on pages named “Amber”
and “Indigo” give the same pair (“watch”, empty). “Amber melts at low
heat” gets no penalty from that pair. A repeated definition such as
“X is a mineral” could also match. A prefix like “The” can be mistaken
for a label. A site name before the title, or a notice with a varying
date, can defeat detection. Check these cases on invented pages first.

Keep #64's first citation and counts in both output modes where applicable.
Apply the score before the hit limit, including with `--same-text all`.
No store rewrite. This would change the score contract for page-aware
search. Before implementation agree on the scope in SPEC and OUTPUT,
including how to distinguish this ranking from the text-only Indexall API,
which lacks page context. Measure scan setup time and memory separately
from query time. Group by origin and word sequences without comparing
every pair of pages.

## B · Text present on every page of a site

During in-memory indexing in [Scan::open](../../indexall/src/store/scan.rs),
reuse the exact text groups from #64. Count distinct stored page URLs
per HTTP(S) origin and distinct pages per (origin, text group). Count a
group once per page even if it occurs ten times. Mark ordinary passages
present on **every stored page** of their origin, with at least two pages.
Abstain on files and preformatted occurrences. Apply A's steps 3 and 4
unchanged. No title access, sentence splitter, deletion or query-time
detection. Rebuild counts on each open so removal and replacement count.

The unit is the complete extracted passage, the closest existing unit to
a sentence. A repeated sentence embedded in a changing paragraph escapes
B. “Every” refers to the current snapshot, including pages without that
text. An unread URL or a page absent from the store cannot vote.

| Trade-off | A | B |
|---|---|---|
| Finds | Standalone names and notices with a changing name | Identical navigation, footers and notices even without titles |
| Misses | Unrelated boilerplate and labels absent from the title prefix | Changed names, punctuation, and even one missing copy |
| Can demote | An informative title or a templated definition | A rule or warning applicable everywhere, especially in small stores |
| Work at open | Tokenise titles, match label spans, group surrounding words | One counting pass over existing IDs, then resolve marks |
| Extra storage | Title tokens and distinct frames, up to the number of input words | Counters per origin and distinct origin/text pair, plus group flags |

Both preserve every citation. B can still matter after #64 because each
different navigation line occupies one rank. Both depend on snapshot
composition. Adding one unrelated page can unmark every B candidate.
Do not combine the rules in this trial.

## A · Original predictions against #64

Baseline at d885173 is [one hit per text](results-one-per-text.jsonl).
The original ranks 17, 12 and 65 have already become 2, 7 and 9.
Each cell gives the recorded count → predicted count on the same stores.

| Site and kind | n | Passage in 3 | Passage in 10 | Page in 3 | Page in 10 |
|---|---:|---:|---:|---:|---:|
| UK close | 8 | 8 → 8 | 8 → 8 | 8 → 8 | 8 → 8 |
| UK plain | 7 | 0 → 0 | 0 → 0 | 4 → 4 | 6 → 6 |
| Conseil close | 8 | 8 → 8 | 8 → 8 | 8 → 8 | 8 → 8 |
| Conseil plain | 7 | 1 → 1 | 2 → 2 | 7 → 7 | 7 → 7 |
| Service Public close | 8 | 6 → 7 | 8 → 8 | 8 → 8 | 8 → 8 |
| Service Public plain | 7 | 0 → 0 | 2 → 2 | 4 → 4 | 6 → 6 |
| **All** | **45** | **23 → 24** | **28 → 28** | **39 → 39** | **43 → 43** |

- **sp-04** moves from 9 into the first three. This is the risky bet.
  At least six preceding texts must fall behind the answer. The published
  ranks do not tell us whether six match the rule or lose enough score.
- **sp-02** stays between 4 and 7. A loan subheading can survive, and
  the answer lacks some question words. **uk-07** stays at 2. The shorter
  provision is a competing answer candidate even after this change.
- For each of the other 42 questions predict unchanged membership in
  the first three and ten for both passage and page. Predict unchanged
  page membership for the three named cases too. No repeat in any first
  ten under the default. No gain expected from missing vocabulary.

## B · Predictions against #64

Predict the baseline counts in every row above for B, including 23/45
in the first three and 28/45 in ten. Predict unchanged passage ranks
2, 7 and 9 respectively for uk-07, sp-02 and sp-04. The suspected lines
are specific to a provision, topic or page title. For the other 42 predict
unchanged passage and page membership at both cutoffs. Predict no page
cutoff changes for the three named cases and no duplicate in any first ten.

## Decision fixed before implementation

Evaluate A and B separately against d885173. All four tests must pass
for the same candidate. Use default grouping, any clause and depth 100
throughout. Count a missing rank as 101. A loss means even a one-place
drop in the first matching passage or page, including a fall past 100.
Gains never cancel losses.

1. **#61** — sp-04 must reach rank 1–3, with zero losses in 45 passage
   and 45 page comparisons. This implies at least 24 passages in three
   and 28 in ten on the original stores. Record which texts moved past
   sp-04. Run all versions on identical bytes. On a replacement snapshot
   require all 45 judgements verified and the baseline to reproduce the
   90 recorded ranks before using it for this decision.
2. **Synthetic** — at least 11 of 12 rows must match both predicted
   ranks exactly (default and candidate in the same row). Permit at most
   one loss, only the predicted 1 → 2 on r1 for A or m2 for B.
3. **[Fourth site](pypi-65/PREDICTIONS.md)** — require all six questions,
   at least one strictly better passage rank, zero passage or page losses.
   Six ties show no transfer. Report this small sample separately.
4. **Cost** — require the [opening budget](OPENING-65.md) of +20% on each historical store
   and on every scaled input, plus the 12.5× time limit at 10× and the intermediate limits.

Use the [#61 protocol](README.md) for stale pages. A missing input, stale
judgement, or incomplete timing series leaves the decision inconclusive.
Keep the default in that case and whenever neither passes. If both pass,
choose more improved passages on the fourth site, then lower worst
opening ratio, then B. Publish failures. No retuning on any of these sets.
