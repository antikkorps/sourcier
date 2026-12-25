# #65 — Amendment to the first test, before any code

Written 2026-12-25T19:35Z, after the protocol of this folder was frozen (a54335b) and
before any ranking code, any reading of the sites for this trial and any
measure of a candidate. Decided by the maintainer. The frozen files are not
edited; where they differ, this file is what the decision follows.

## Why

Test 1 of [the proposal](PROPOSAL-65.md) allows a replacement snapshot only
if all 45 judgements are verified and the default reproduces the 90
recorded ranks. The stores of #61 were never kept (the repository keeps no
page and no store), so a replacement is the only way, and one fetch of the
38 pages behind the 45 questions, asking `find` nothing, shows that
condition cannot be met:

| Site | Pages whose bytes match the recorded hash |
|---|---|
| legislation.gov.uk | 24 of 24 |
| conseil-constitutionnel.fr | 0 of 7 (two fetches today are identical to each other: the pages changed since 2026-12-23) |
| service-public.gouv.fr | 0 of 7 (two fetches in a row already differ: the bytes change at every reading) |

[The measure](measure.py) calls a question stale when its page hash
differs. Every Service Public question would then be stale at any date,
sp-04 among them, which is the case rule A bets on; and changed pages move
the statistics of a store, so 90 identical ranks are not to be expected.
As frozen, test 1 would read "inconclusive" whatever the code.

## What changes in test 1

1. **A question is judged by its quotation, not by the hash of its page.**
   It is valid when the expected passage is in the store read again.
   Questions whose quotation is gone are set aside and listed, with the
   count that remains.
2. **A new baseline replaces "reproduce the 90 recorded ranks".** The
   default is measured on the new snapshot and its ranks are recorded and
   pushed before any ranking code. Default and candidate then run on the
   same bytes, and "no loss" is read between the two, on the questions that
   remain.
3. **The bet on sp-04 is restated from its new starting rank**, without
   looking at which texts precede it: it must reach rank 1 to 3. If it
   already stands there, or is set aside, test 1 cannot show a gain and
   the decision is inconclusive, as the proposal says for a missing input.

## What does not change

Tests 2, 3 and 4, their thresholds, and in test 1: zero losses, a missing
rank counted as 101, gains never cancelling losses, default grouping, any
clause and depth 100. The historical files of #61 stay as they are. No
tuning on any of these sets. If neither candidate passes, the default
stays.

## Order of work

1. This file, pushed alone.
2. The three sites read again by the commands of #61; the measure taught
   to judge by quotation, with its own tests; the default measured and its
   ranks pushed.
3. Tests of the rule on the invented pages, then the rule, on a branch.
4. The four tests read, failures published.
