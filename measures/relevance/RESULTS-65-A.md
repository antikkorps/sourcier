# #65 A · Keep the current ranking

Protocol [a54335b](https://github.com/antikkorps/sourcier/commit/a54335bda2aafc5b474e702c5718c0e7eb793b06)
was pushed before implementation. Baseline d885173. The [four conditions](PROPOSAL-65.md)
are cumulative. **A fails on PyPI.** The missing historical stores also
leave the full comparison incomplete. No weight, threshold or question
was changed. B was not run.

## Fourth site

All six page hashes and all six private answer hashes matched. No stale
question. A dash means outside the first 100, counted as 101.

| Question | Passage, default → A | Page, default → A | Passage prediction |
|---|---:|---:|---|
| py-01 Requests | 3 → 3 | 1 → 1 | Improvement missed |
| py-02 Flask | 14 → 12 | 2 → 3 | Improvement held |
| py-03 Click | 1 → 3 | 1 → 3 | Tie missed |
| py-04 Rich | – → – | 1 → 1 | Tie held |
| py-05 pytest | – → – | 3 → 3 | Tie held |
| py-06 Black | 1 → 1 | 1 → 1 | Tie held |

One passage improved, one worsened and two page ranks worsened. Either
page loss alone fails the zero-loss condition. Flask's standalone name
lost its place, even though its definition rose. The useful installation
command for Click has the same surrounding words as commands for other
projects. Its score fell from 21,948,994,727 to 14,358,487,090 billionths.
Rich and pytest kept their commands at 15,627,711,574 and overtook Click.
The rule penalises a repeated instruction even when it answers the query.

## Synthetic cases

All **12/12** default and A rank pairs in the [prediction table](independent-65/PREDICTIONS.md)
held. Garden g1–g3 rose from fourth to first. Museum had no movement.
Rail r1 fell from first to second as predicted. Six first places became
eight, and eight passages in three became eleven. The controlled examples
showed the intended effect but did not predict the real installation loss.

## Limits

The original UK, Conseil and Service Public stores were unavailable.
No historical rank comparison, sp-04 gain, or [opening and scaling](OPENING-65.md)
pass is claimed. A fall from 40 to 41 would fail just like a fall from
1 to 2. Timing must include the call to experiment_65 after Scan::open
and before the scan is ready. This experiment makes no change to main.

## Reproduce the two offline comparisons

Use the original six HTML files and private-questions.jsonl outside Git as
described in the [PyPI protocol](pypi-65/PREDICTIONS.md). From the root
of the experiment branch, with a fresh worktree path, run

```sh
git worktree add --detach /tmp/base65 d885173
(cd /tmp/base65 && cargo build --features cli --bin sourcier)
cargo build --features cli --bin sourcier
cargo build --example store65
python3 measures/relevance/trial65.py /tmp/base65/target/debug/sourcier /workspace/pypi-65
```

The runner uses the existing measure.py query and judgement functions.
It checks the branch with A disabled against the baseline hit by hit
before reporting each comparison. The first 100 hits agreed on all 18
queries. [Recorded rows](results-65-A.jsonl) contain ranks and questions
only. To inspect one query on a prepared store, set
`SOURCIER_EXPERIMENT_65=A` for that invocation of `sourcier find`.
The trial does not change the stored bytes or the text-only rank API.
