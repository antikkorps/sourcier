# #65 — Rule A measured: the first test fails, the default stays

Read by [the proposal](PROPOSAL-65.md) and [its amendment](AMENDMENT-65.md),
on the snapshot of [the baseline](BASELINE-65.md): the same three stores,
the same build, `find` with and without `--labels demote`
(`measure.py --judge quotation [--labels demote]`).

## Test 1

| | Default | Rule A |
|---|---|---|
| Passages in the first three | 23 | 23 |
| Passages in the first ten | 28 | 28 |
| Pages in the first three | 39 | 39 |
| Pages in the first ten | 42 | 42 |
| sp-04, passage rank | 9 | **9** |
| sp-02, passage rank | 7 | 7 |
| uk-07, passage rank | 2 | 2 |
| Losses among the 90 ranks | | 0 |
| Gains among the 90 ranks | | 0 |

The default on this build gives [the baseline file](baseline-65.jsonl) byte
for byte. Rule A: [rule-a-65.jsonl](rule-a-65.jsonl), the same 90 ranks.

**sp-04 does not reach the first three: test 1 fails.** The four tests must
pass for one candidate, so rule A is not adopted and the default ranking
stays, as fixed before the code. The prediction "sp-04 moves from 9 into
the first three" was the risky bet of the proposal, and it is lost. The
predictions of no loss, of sp-02 between 4 and 7 and of uk-07 at 2 hold.

## What the texts above sp-04 show

Looked at only after the ranks were read, as the proposal asks ("count
which texts above sp-04 were marked and which actually moved"). Eight
texts stand above the answer:

| Rank | Text | Marked |
|---|---|---|
| 1 | the page's title, alone | yes |
| 2 | "Vous recevrez un courriel dès que la page « … » sera mise à jour" | yes |
| 3 | "Allô Service Public 3939 est accessible de 2 façons :" | no |
| 4 | "Vous serez alerté(e) par courriel dès que la page « … »" | yes |
| 5 | "Ajoutez cette page à vos favoris et recevez un courriel dès que l'information « … »" | yes |
| 6 | a line of another page naming the service | no |
| 7 | "Allo Service Public", on the home page | no |
| 8 | a sentence of the page about telephone accessibility | no |

- **The rule finds what it was written to find**: the title and the three
  notices quoting it are marked, four texts of eight, and their scores
  drop.
- **None of them moves behind the answer.** The question is the title,
  word for word. A passage that repeats the title holds every word of the
  question; the answer holds a few. One mean passage of extra length does
  not outweigh that many more matching words.
- **Four texts above the answer are no label at all**: a list heading, a
  line of another page, a link on the home page, another sentence. The
  proposal needed six texts to fall behind; the rule could reach four at
  most.

So the bet failed twice over: the penalty is too small for a question made
of the title's words, and the label is not the only thing in the way.

## Tests 2, 3 and 4

Not run. They cannot change the decision, and the fourth site and the
opening budget would cost readings and hours for a rule already set aside.
The rule's mechanisms are tested case by case on invented pages
(`indexall/src/store/labels_tests.rs`, `indexall/tests/labels.rs`); the
twelve searches of [the synthetic set](independent-65/PREDICTIONS.md) were
not run against it.

## What is kept

The code of rule A is on the branch of this file, behind `--labels demote`
and `Scan::demoting_labels`, off by default. It is not proposed for merging.
What this measure leaves for #65: on the 45 questions, the two answers
still outside the first three are not held back by labels alone, and a
length penalty is the wrong lever when the question quotes the title. No
weight was tried after this reading, and none should be on these
questions.
