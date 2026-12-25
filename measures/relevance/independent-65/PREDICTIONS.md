# Independent cases for #65

Written by hand before implementation, scoring or inspection of new hits.
Nine invented pages, twelve information needs, no text or queries from #61.
This is a controlled test of mechanisms. The same author chose the examples
and predictions. Three garden cases share one structure, so the total cannot
estimate how often an improvement will occur on the web.

Use [pages](pages.jsonl) as the complete input, one fresh store per host,
in file order. Each string is a whole ordinary passage. Join strings with
one LF for byte offsets, use the SHA-256 of those UTF-8 bytes for each page
and timestamp 0. No fetching. Use default settings, any clause, one hit per
text, depth 100. In [questions](questions.jsonl) search only the literal
query. Intent explains the judgement. Match expected text exactly, accepting
any page holding it. Record the first rank or a miss. These are store inputs,
not the page-hash format of the #61 runner.

## Predicted passage ranks

A and B are the separate rules in [the proposal](../PROPOSAL-65.md).
All three columns are predictions, including the unchanged default.

| ID | Default | A · title | B · universal text | Reason |
|---|---:|---:|---:|---|
| g1 | 4 | 1 | 4 | Flowering time follows a label and two variable notices. |
| g2 | 4 | 1 | 4 | Same pattern for habitat. |
| g3 | 4 | 1 | 4 | Same pattern for sunlight. |
| g4 | 1 | 1 | 1 | Unique booking passage. |
| m1 | 4 | 4 | 2 | Two links fall behind. The one-word link still wins. |
| m2 | 1 | 1 | 2 | A universal safety rule loses to a rental notice under B. |
| m3 | 1 | 1 | 1 | Only the visit passage matches. |
| m4 | 1 | 1 | 1 | Even a demoted contact link remains searchable. |
| r1 | 1 | 2 | 1 | The title gives the platform number. A favours the works notice. |
| r2 | 2 | 2 | 2 | Three copies across only two pages. |
| r3 | 2 | 2 | 2 | Repeats on one page only. |
| r4 | 1 | 1 | 1 | A unique answer survives a missing query word. |
| **First** | **6** | **8** | **5** | Count out of 12 |
| **First three** | **8** | **11** | **9** | Count out of 12 |

For the competing texts each matching word occurs once. The shorter
passage wins until the extra mean length reverses that order. Check
the individual reversals, including the two harms, even if totals agree.
Report by site and retain the original predictions after any failure.
Do not adjust either rule on these cases.
