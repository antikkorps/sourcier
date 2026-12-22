# Sourcier — specification

Sourcier finds sources on the web and returns passages with where they come
from. This document says what is built, stage by stage. Only the current
stage is to be built; later stages are listed so that today's code does not
close a door, not to be started early.

## The contract

Whatever stage is reached, a caller receives **passages**. A passage is a
piece of text that was read on a page, with enough to find it again and to
check it has not changed:

| Field | Meaning |
|---|---|
| `url` | where the page was read |
| `title` | the page's title, empty if it has none |
| `text` | the passage, as plain text |
| `start`, `end` | where the passage sits in the page's extracted text (byte offsets, `end` excluded) |
| `retrieved_at` | when the page was read (UTC, to the second) |
| `page_sha256` | SHA-256 of the page's bytes as received, in lowercase hexadecimal |

A caller that keeps a passage can later fetch the page again and see, from
`page_sha256`, whether it still reads the same.

Sourcier says nothing about whether a page is right or trustworthy. It
reports what a page says and where; judging is the caller's work.

## Rules that hold at every stage

- **Deterministic.** The same bytes, URL and time give the same passages,
  byte for byte. No random choice, no iteration over an unordered collection
  on an output path, no dependence on the machine's locale or clock (the time
  is an argument).
- **No language model**, no external AI service, no pretrained model.
- **No test reaches the network.**
- **A page is data.** Nothing in a page is executed or obeyed: no scripts, no
  redirections written in the page, no instructions.
- **Bounded.** Every input has a size limit; going over it is an error, not a
  truncation done in silence.
- **Errors are values.** Library code returns `Result` with an error type that
  says what went wrong; it does not panic on bad input and does not print.

## Stage 1 — from a page's bytes to passages (current)

No network. The caller hands over a page it already has.

### Input

- the page's bytes (HTML),
- its URL,
- the time it was retrieved.

### Output

A document (URL, title, extracted text, `retrieved_at`, `page_sha256`) and its
passages, in the order of the page.

### Behaviour to pin down with tests

1. **Text extraction.** The extracted text holds what a reader sees: the text
   of the body, without tags. `script`, `style`, `noscript`, `template` and
   comments give no text. Character references (`&amp;`, `&#233;`) are
   decoded. Runs of whitespace collapse to one space inside a block; blocks
   are separated by one newline.
2. **Title.** The content of `<title>`, trimmed, whitespace collapsed; empty
   if missing.
3. **Passages.** One passage per block of text (paragraph, heading, list
   item, table cell, block quote). A block with no text gives no passage. A
   block longer than a limit given by the caller is split at sentence ends
   where possible, otherwise at a space, never inside a word, and never inside
   a character.
4. **Offsets.** For every passage, `extracted_text[start..end] == text`.
5. **Fingerprint.** `page_sha256` is computed on the bytes received, before
   any decoding. Two pages that differ by one byte have different
   fingerprints; the same bytes always give the same one.
6. **Encoding.** UTF-8 is read as such. Another encoding declared in the page
   is an explicit error at this stage (decoding it is a later stage); invalid
   UTF-8 is an error, not a silent replacement.
7. **Limits.** A page over the size limit is an error. A page that is not
   HTML at all (empty, binary) gives an error or no passage, as the tests
   decide and document.
8. **Malformed HTML.** Unclosed tags and stray closing tags do not make the
   library fail: what a browser would show as text is still extracted.
9. **Determinism.** Running twice on the same input gives equal output; a
   test compares the serialised forms.

Test pages are small HTML files under `tests/pages/`, written by hand for the
test. No page copied from a real site.

### Shape of the code

A library crate. Public functions take the inputs above and return
`Result`. How the HTML is parsed is left to the implementer, with this
constraint: a parsing dependency must be under a licence listed in
`deny.toml`, and is named and justified in the pull request. Writing a full
HTML parser by hand is not asked.

### Done when

Each numbered behaviour has at least one test that failed before its code
was written; `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`
and `cargo test` pass; the public items are documented.

## Later stages (not to be started)

- **Stage 2 — fetching a page.** Only `http` and `https`; no address inside a
  private or local network; a size limit and a timeout; a plain user agent
  that names the tool; the site's `robots.txt` is respected; no cookies, no
  login, no way around a paywall. The fetcher sits behind a trait so that
  tests use a fake one.
- **Stage 3 — other encodings and formats** (declared encodings, plain text,
  PDF).
- **Stage 4 — finding pages for a query.** Its scope is not decided.

## Out of scope

Ranking by a learned model, summarising, answering questions, judging
reliability, running scripts found in pages.
