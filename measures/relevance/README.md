# Relevance of `find`, measured once on three sites

Protocol: issue 61 and its comments, written before any result. This folder
holds what the protocol says the repository keeps.

- `questions.jsonl`: 45 questions, 15 a site, 8 *close* and 7 *plain* each.
  Each line has the question, its kind, the quotation that identifies an
  expected passage (several when several passages answer), and every page of
  the store that holds that text, with the hash of the page as read.
- `PREDICTIONS.md`: what was expected, pushed before the measure was run.
- `measure.py`: asks each question and reports the ranks. Python, standard
  library only; it is not part of the crate and nothing depends on it.

## How the questions were written

From the text of the pages read, without asking `find` a question. The pages
that hold each quotation were then listed by asking `find` for the quotation
itself (`--match all`), keeping the hits whose text holds the quotation as
written: every quotation is therefore the text of one passage, and the ranks
of those hits were not looked at.

Sources and dates of reading: legislation.gov.uk, Data Protection Act 2018,
2026-12-23T16:51Z (Open Government Licence v3.0); conseil-constitutionnel.fr,
2026-12-23T18:34Z (source: Conseil constitutionnel; texts quoted: Constitution
du 4 octobre 1958, Déclaration des droits de l'homme et du citoyen de 1789,
Préambule de la Constitution du 27 octobre 1946, Charte de l'environnement de
2004, and the site's own pages about the institution); service-public.gouv.fr,
2026-12-23T18:34Z (Licence Ouverte 2.0, Service Public / DILA). The
quotations are short extracts; no page and no store is kept here.

## Running it

The stores are rebuilt by the reading commands recorded in issue 61. A site
changes: a question whose page hash differs is reported as stale, not as a
miss.

```
python3 measure.py questions.jsonl --bin target/debug/sourcier \
  --store uk=STORE_UK --store cc=STORE_CC --store sp=STORE_SP \
  --same-text all --out results.jsonl
python3 measure.py questions.jsonl --bin target/debug/sourcier \
  --store uk=STORE_UK --store cc=STORE_CC --store sp=STORE_SP \
  --out results-one-per-text.jsonl
```

Since #64 `find` gives one hit per distinct text: `results.jsonl` is the
measure before it, which `--same-text all` reproduces byte for byte, and
`results-one-per-text.jsonl` the measure with the default. With one hit
per text a page that changed is only seen as stale when it is the place
shown: the other places of a text are no longer among the hits.

## Calibration of the program, before the measure

On the three made-up cases of `calibration.jsonl`, outside the 45 questions:
a sentence asked word for word comes at rank 1 with its page at rank 1, and
is reported as stale because its page hash is wrong on purpose; the same
question with a text no page holds is a miss; the query `data protection
officer` on the first store shows 7 repeated texts in the first ten, in
keeping with the contents page seen in four forms in issue 61, and the
query on the second store shows none.
