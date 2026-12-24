# Results

Measured on 2026-12-23 with `main` at 5795951, on the three stores of issue
61, after the predictions were pushed (commit 709aa76). `results.jsonl` holds
one line per question.

| Site | Kind | Questions | Passage in first 3 | in first 10 | Page in first 3 | in first 10 | Repeated texts in the first ten (median) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| legislation.gov.uk | close | 8 | 7 | 7 | 8 | 8 | 7 |
| legislation.gov.uk | plain | 7 | 0 | 0 | 4 | 6 | 6 |
| conseil-constitutionnel.fr | close | 8 | 8 | 8 | 8 | 8 | 0.5 |
| conseil-constitutionnel.fr | plain | 7 | 1 | 2 | 5 | 7 | 1 |
| service-public.gouv.fr | close | 8 | 5 | 6 | 8 | 8 | 4.5 |
| service-public.gouv.fr | plain | 7 | 0 | 2 | 4 | 5 | 3 |
| **All** | close | 24 | 20 | 21 | 24 | 24 | |
| **All** | plain | 21 | 1 | 4 | 13 | 18 | |

No question was stale.

## Against the predictions

1. Close questions find their passage: **held** (20 of 24 in the first 3,
   at least 17 expected; 21 in the first 10, at least 20 expected).
2. Plain questions mostly do not: **held**, and by more than expected (1 of
   21 in the first 3, 4 in the first 10; at most 7 and 10 expected).
3. The page comes more often than the passage for plain questions: **held**
   (18 of 21 in the first 10, at least 12 expected).
4. Repeated texts on legislation.gov.uk and not elsewhere: **failed**. Held
   for legislation.gov.uk (medians 7 and 6). Failed for the two others:
   0.5 and 1 on conseil-constitutionnel.fr where 0 was expected, 4.5 and 3
   on service-public.gouv.fr where at most 1 was expected.
5. Close questions do worst on legislation.gov.uk: **failed**. They do
   worst on service-public.gouv.fr (5 of 8 against 7 of 8).
6. Most plain misses come from words absent from the passage: **held** (16
   of the 17 plain questions whose passage is not in the first 10).

## The misses, by cause

Twenty-four questions do not have their passage in the first 3.

**The words of the question are not in the passage** (16, all plain): the
words that carry the question are other words than the passage's. `deleted`
against `erase`, `legal` against `lawful`, `leak` against `personal data
breach`, `chef de l'État` against `Président de la République`, `mort`
against `décès`, `arrangement` against `conciliateur de justice`. Two of
them are word forms rather than other words (`risks` and `assess` against
`risk` and `assessment`). What a question and its passage do share is then
a word common on the site (`Conseil constitutionnel`, `data`) or a single
word (`proche`, `photo`, `decision`). The tool matches words as written, by
design; these are counted, not corrected.

**A common word outweighs the rare one** (2, plain): `innocent` is in the
passage, which comes at rank 10 behind passages holding `n'ai pas été`;
`garder` and `retraité` are in the passage, at rank 9 behind `faut-il` and
`une fois`.

**A shorter line with the same words comes first** (3 close, 1 plain; cause
not in the list of the protocol): a heading or a line of a list, made of the
question's words and nothing else, outranks the sentence that answers.
`Quel est le montant du prêt ?` comes before the amount of the stamp
(rank 12); the title of the page, then every sentence of the page's
furniture that quotes the title, come before the sentence saying what the
service is (rank 65); a provision of 18 words holding the same list of
words comes before the definition of 33 words (rank 17). The plain one is
`What counts as personal data?`: the definition holds `personal data` once,
as do many passages of the Act (`Regulation 13 (personal data) is amended
as follows.`). Of the first hundred hits, 97 hold the two words, 90 are
shorter than the definition, and they are 33 different texts.

Corrected on 2026-12-24: this last question was first filed under a cause
of its own, "the passage is cut in two", the definition being said to be
stored without the term it defines. That was wrong. The passage is whole in
the store (`(2)“Personal data” means any information relating to…`) and a
query with the words of the definition finds it at rank 1; the cut was an
artefact of the way the store's text was read by hand when the questions
were written. No figure of the table changes.

**The same text repeated fills the first ranks** (1 close, and it worsens
the others): a sentence present three times on the page takes ranks 1 to
3, and the expected one is fourth.

**Another passage holds more of the question's words** (1, plain): rank 8.

## What was not expected

- Repeats are not only the same section on several pages of
  legislation.gov.uk. On service-public.gouv.fr the same sentence is
  several times *in one page* (one copy for each situation the notice
  covers), and a title comes twice.
- An expected page is almost always in the first ten (42 of 45), even when
  its passage is not. On legislation.gov.uk this is lenient: the page of a
  whole Part holds most sections and counts as an expected page.

## Limits

Forty-five questions, written by the one who built the tool. One reading
of each site. The causes are sorted by reading each miss, not by a rule.
The four plain questions found in the first ten each share a distinctive
word with their passage (`peine`, `innocent`, `nuit`, `garder`): a plain
question is found when it happens to use a word of the text. Staleness is
only seen on a page that comes back among the hundred hits; the measure
here ran on the stores the questions were written from, where no page can
have changed.

## After one hit per distinct text (#64)

The same 45 questions on the same three stores, with `find` giving one hit
per distinct text. Predictions were written on the issue before the code;
results are in `results-one-per-text.jsonl`.

| Site | Passage in the first 3, before → after | In the first 10 | Repeats in ten (median) |
|---|---|---|---|
| legislation.gov.uk | 7 → 8 | 7 → 8 | 7 and 6 → 0 |
| conseil-constitutionnel.fr | 9 → 9 | 10 → 10 | 0.5 and 1 → 0 |
| service-public.gouv.fr | 5 → 6 | 8 → 10 | 4.5 and 3 → 0 |

| # | Prediction | Result |
|---|---|---|
| 1 | No question has a worse passage rank | holds: none, and no page rank is worse |
| 2 | Repeats in the first ten are 0 for every question | holds |
| 3 | First 10: 8, 10 and 10; first 3: 8, 9 and 6 | holds |
| 4 | uk-07 17 → 2, uk-12 36 → 14, uk-15 47 → 20, sp-02 12 → 7, sp-04 65 → 9, sp-05 4 → 2, sp-09 8 → 6, sp-10 26 → 16 | holds, each rank |
| 5 | Of the 14 not found in the first 100, at most 2 enter the first ten | holds: none; five enter the first 100 (cc-09 80, cc-11 95, cc-15 81, sp-14 55, sp-15 46) |
| 6 | `--same-text all` reproduces the recorded results line for line | holds: the file is identical byte for byte |

The nine questions still outside the first hundred, and the plain questions
in general (1 of 21 in the first three, 4 in the first ten), are the ranking's business (#65).

Cost, on the three stores (14,976, 17,799 and 41,281 passages), release
build, five runs each: the time of one query is unchanged within its noise
(0.02 to 0.04 s, 0.02 to 0.03 s, 0.07 to 0.08 s; before: 0.02 to 0.03 s,
0.02 s, 0.06 to 0.09 s); peak memory goes from 9.0 to 9.8 MB, 8.5 to 8.9 MB
and 16.4 to 17.6 MB, in proportion to the store.

