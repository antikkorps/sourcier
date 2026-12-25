# A fourth site for #65 · Python Package Index

Six project pages, selected before searching. PyPI combines a shared layout,
project-specific installation commands and explanations written by different
authors. In particular, a line that differs only by a project name can be
the answer. Six projects on one template are a small transfer check.

[Questions and source hashes](questions.jsonl) were fixed from the output
of the existing `examples/passages` extractor at d885173, in reading order.
No search or scoring was used. The four close and two plain questions
refer to the project descriptions of Requests, Flask, Click, Rich, pytest
and Black respectively. Credit the project authors on the linked PyPI pages.
Judge the specific facts requested. For the two definitions require the
HTTP library and WSGI framework descriptions respectively.

## Predictions before any run

Compare first matching passage rank with d885173. A smaller rank is better.
Count anything beyond 100 as 101, including two misses as a tie.

| ID | A · labels | B · universal text | Reason |
|---|---|---|---|
| py-01 | Better | Tie | The short Requests heading competes with the definition. |
| py-02 | Better | Tie | Flask has a standalone name and a long definition. |
| py-03 | Tie | Tie | The useful pip command matches a template. I expect its terms together to keep it ahead even with A. |
| py-04 | Tie | Tie | The question omits the names of the systems. |
| py-05 | Tie | Tie | The author calls add-ons plugins. |
| py-06 | Tie | Tie | Jupyter and Notebooks identify the installation advice. |

Predict zero page rank changes for both candidates. A is predicted to
pass the fourth-site test, B to fail it with six ties. In particular,
a drop on py-03 disqualifies A even if both definitions improve.

## Reproduction

The working snapshot is outside Git in /workspace/pypi-65, lowercase
project names with .html suffix. Read the six raw responses in question
order, using the final URL (capital F for Flask), UTC time and SHA-256
in each row. Verify all six hashes before scoring. Use Sourcier HTML
extraction, 240-byte passages, and one shared store with the original
HTTPS URLs, titles, offsets and preformatted flags. A folder import would
change the origin and disable both rules. Do not query each page separately.

For each build run the existing measure.py from measures/relevance with
the local file described below, --store py=STORE, its own --bin and a separate
--out. Use defaults including one hit per text. If any bytes change,
report a separate replication and keep the frozen comparison inconclusive.

Unlike the short extracts in #61, PyPI answer keys in Git are hashes
only. Each expected_sha256 fixes the original answer substring (UTF-8,
case and punctuation preserved, no trailing newline). Use the private
questions file with the same rows and the single original substring
in expected instead of its digest. Verify each digest before measuring.
Keep that file and the six responses outside Git.
