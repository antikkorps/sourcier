# Changelog

What a user or contributor would notice, newest first.

## Unreleased

- **A search has a limit of work**, `Limits::work` (10,000,000 by default):
  what it will read of the store's lists is known from the dictionary, and
  over the limit it is refused before it reads them, `Error::TooMuchWork`
  saying the limit and the work. The spec's promise that a common word is
  "answered within the time rule or refused, not left to run" now has its
  rule (#76). A caller that builds a `Limits` field by field has one more
  field to give.

- **A store is opened without being read.** `passages.bin` is written in
  format 2: beside the texts, a dictionary and, per word, the passages that
  hold it and where. Opening reads a header of 120 bytes whatever the
  store's size, and a search reads the lists of its words and the hits it
  gives; a phrase is answered from the lists. The hits, their scores and
  their order are unchanged. A store in format 1 is still read, and written
  in format 2 at its next commit (#87). What changes for a caller of
  `indexall`:
  - a hit owns what it shows: `Found` and `Counted` have no lifetime, and
    `Found::page` is a `Source` (URL, title, time, hash) without the page's
    other passages;
  - `Scan::pages` reads every page and returns a `Result`; `Scan::counts`
    gives the numbers of pages and passages from the header;
  - `Scan::verify` checks the whole file, which opening no longer does: a
    damaged file is refused there, or where a search reads the damage,
    never by a panic. A URL, a title or a passage over the reader's limits
    is refused when it is read, not at opening;
  - a commit builds the lists, so it takes longer and the file is about
    half as large again; a store whose lists pass its size limit is
    refused by `Writer::commit`, with nothing written.

- `Writer::remove` returns a `Result`: an empty address or one over the
  limit is refused as it is when a page is given, where it was taken in
  silence. A limit of zero that nothing could pass (`hits`, `query_bytes`,
  `query_words`, `passage_bytes`, `passages`, `url_bytes`) is refused when a
  store is opened, `Error::InvalidLimit` naming it, where every search then
  failed "between 1 and 0". A file holding a page twice says so, apart from
  a page with no passage (#76).

- A query over one of its limits is refused for that limit before anything
  else is looked at, as the spec says: `Scan::search` and
  `Scan::search_texts` no longer answer with the number of hits asked, nor
  `rank` with the accent rule, when the query is too long (#76).
- Two errors say what was wrong whoever asked: too many passages is no
  longer "for a scan" (a writer and `rank` refuse it too), and a logarithm
  of `p / 0` is `Error::RatioByZero`, not a ratio "under one". The README
  no longer says the question-and-site command is missing (#76).

- `indexall` no longer follows a pre-existing `passages.tmp` during a commit:
  a link to `passages.bin` cannot truncate the last committed state. New tests
  cover model-based writer histories, truncated files, mutations, hard links,
  symlinks and readers during an interrupted commit. A commit can also return
  an I/O error when it cannot clear a pre-existing scratch file.

- Store writer locks are released explicitly on drop, including failed opens
  after locking, so an inherited descriptor cannot leave a later writer busy.

- `indexall`'s cost example separates store preparation, repeated queries and
  fresh-process peak-memory measurements. `measures/cost/measure.py` drives
  synthetic ordinary and dense stores on Linux with the standard library.

- `find --from-folder PATH --name NAME` reads the files of a folder of the
  machine into the store, with no network: `.txt` and `.md` as text,
  `.html` and `.htm` as HTML, in the order of their paths. A file's address
  is `file:NAME/` and its path under the folder; the folder's own path is
  kept nowhere. A store holds several folders, one a name, beside any
  site, and a question is asked of all; a file that is gone leaves its
  name. `indexall` gains `Writer::urls`.

- `find` gives one hit per distinct text: a text the store holds several
  times (the same section on several pages, a sentence a page repeats)
  comes once, at the first passage read, with `also`, the number of other
  passages that hold it. `--hits` counts texts. `--same-text all` gives
  every passage as before. The output schema becomes `sourcier-find-v2`
  (`same_text` in the search line, `also` in each hit); scores are
  unchanged. `indexall` gains `Scan::search_texts`, `Each` and `Counted`.

- A tag is refused for its number of attributes, no longer for its length:
  `--tag-attributes` (256) replaces `--tag-bytes`, `Limits::attributes`
  replaces `Limits::tag`, and the error is `TooManyAttributes`. A page whose
  tag holds a long drawing or a form's state is now read (senat.fr was
  refused), a comment of any length too; a page written to be slow costs
  less than before.

- Participation is by invitation for now: issues, pull requests and comments
  are open to collaborators only (see CONTRIBUTING).

- `fetch` and `extract` report pages with no passage (no text, or spaces
  only) on standard error. `find` reports them during reading and counts
  them in its summary.

- A third command, `sourcier find QUERY --store DIR [--from URL]`: reads
pages from a starting URL into a store, then returns the best passages for
the query with the page each was read on, as JSON Lines in a new schema
(`sourcier-find-v1` at first, `sourcier-find-v2` since the entry above). See [the output document](docs/OUTPUT.md#finding-passages).
The message for an unknown command now names the three. `Explorer::hops`
lists the page addresses the last step went through.

- A second package, `indexall`, with no dependency: what a word is, how a
  query is read, and the score of a passage, as whole numbers so that every
  machine gives the same. It keeps pages and their passages in one file,
  written whole and renamed so that a write is whole or absent, with one
  writer at a time, and answers a query by reading every passage. See stage
  4c of [the spec](docs/SPEC.md).

- Merge adjacent HTML text fragments so long runs of line endings take less time and memory.

- CLI errors now identify the site's robots.txt as the source of AI refusals.

- Respect robots.txt refusals for AI agents and content signals. Report
  indexing restrictions through `no_index` and a CLI warning.

- Explore linked pages through `explore` or `Explorer`, with bounded queues,
  request pacing and optional sitemaps. Single fetches still use `Transport`.
  See [the exploration guide](docs/EXPLORE.md).

- Report HTML links and their text offsets on `Document`. Add `Limits.links`
  and `--links`. The CLI now writes [sourcier-v2](docs/OUTPUT.md), with
  link records after the passages and an overlong URL count. The combined
  size of reported URLs must fit within the page byte limit.

- Add the optional `cli` feature with `sourcier extract` and `sourcier fetch`
  and the reconstructible [sourcier-v1 JSON Lines format](docs/OUTPUT.md).

- Split oversized plain text and HTML `pre` lines at sentence or word
  boundaries when possible. Keep excess indentation in the extracted text
  without emitting whitespace-only passages.

- Fetch and extract plain text as preformatted paragraphs. Report the page
  kind on `FetchedPage` and `Document` and add `extract_with_kind`.

- Preserve indentation and line breaks in HTML `pre` blocks and report
  `Passage.preformatted` on every passage.

- Follow HTML encoding prescan rules for scripts, comments and XML declarations.
  Report XML declarations separately as `EncodingSource::Xml`.

- Read HTML in declared WHATWG encodings and report the chosen encoding
  and its source. Fetch passes the final HTTP charset to extraction.

- Fetch over HTTP or verified HTTPS with the optional `net` feature,
  `NetTransport` and the `fetch` example.

- Fetch pages through a caller-supplied transport with address checks,
  redirects, robots rules and response limits using `fetch` or `fetch_and_extract`.

- Try extraction on a saved HTML file with the `passages` example and
  follow the tested Rust example in the README.

- Require `Limits.tag` in bytes and return `TagTooLong` for oversized tags
  and comments, including their delimiters.

- Extract ordered UTF-8 passages, byte offsets and source metadata from HTML
  with byte limits and a SHA-256 fingerprint.
- Separate structural blocks, skip embedded content and form controls, and
  ignore empty encoding declarations.
- Require a nesting limit in `Limits.depth` and report excessive depth early.
  Extraction errors now implement `Display` and `std::error::Error`.

- Working rules, contributor agreement, CI and the specification of the
  first stage (`docs/SPEC.md`).

## 0.0.0

- The name, the licence and an empty crate.
