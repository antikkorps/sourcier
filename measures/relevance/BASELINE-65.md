# #65 — The default on a new snapshot, before any ranking code

What [the amendment](AMENDMENT-65.md) asks first: the three sites read
again, the default measured on them, its ranks kept here. No candidate
rule exists yet.

## Readings

Started 2026-12-25T19:37Z, `sourcier` at d885173 (main), by the commands of
#61: the same starting pages, `--pages 300 --budget-seconds 900` for
legislation.gov.uk, `--pages 60 --budget-seconds 600` for the two others,
other limits by default.

| Site | Summary line | On 2026-12-23 |
|---|---|---|
| legislation.gov.uk | `read 154 pages in 164 attempts (9 failed, 0 repeated, 0 without text); the time budget ran out.` | 155 pages in 165 attempts, the time budget ran out |
| conseil-constitutionnel.fr | `read 56 pages in 60 attempts (4 failed, 0 repeated, 0 without text); the page limit was reached.` | 56 pages in 60 attempts |
| service-public.gouv.fr | `read 56 pages in 60 attempts (4 failed, 0 repeated, 0 without text); the page limit was reached.` | 56 pages in 60 attempts |

No page and no store is kept here, as for #61.

## Measure

`measure.py questions.jsonl --judge quotation`, one hit per text (the
default since #64), any word, depth 100: [baseline-65.jsonl](baseline-65.jsonl).
`--judge quotation` is new: a question is judged when a passage of the
store still holds its quotation, whatever the bytes of its page
(`test_measure.py`).

- **No question is set aside**: the 45 quotations are all still passages of
  the stores.
- **88 of the 90 recorded ranks are the same**
  ([results-one-per-text.jsonl](results-one-per-text.jsonl)). Two moved by
  one place: sp-10's passage from 16 to 17, sp-12's page from 10 to 11.
- Passages in the first three: 23; in the first ten: 28. Pages in the first
  three: 39; in the first ten: 42 (43 recorded, sp-12's page being now at
  11).

## The bet, restated from here

sp-04 stands at rank 9 for its passage and 1 for its page, as recorded.
sp-02 at 7 and 2, uk-07 at 2 and 1. Which texts precede them was not looked
at. For rule A the bet is unchanged: sp-04 must reach rank 1 to 3, with no
loss in the 45 passage and the 45 page ranks of this file.
