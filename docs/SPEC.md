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
  says what went wrong (it implements `Display` and `std::error::Error`); it
  does not panic on bad input and does not print.
- **Time is bounded too.** The work grows in proportion to the size of the
  page, whatever its shape: a page written to be slow to read (nested
  thousands deep, for instance) is refused early rather than read slowly.

## Stage 1 — from a page's bytes to passages (current)

No network. The caller hands over a page it already has.

### Input

- the page's bytes (HTML),
- its URL,
- the time it was retrieved.

### Output

A document (URL, title, extracted text, `retrieved_at`, `page_sha256`) and its
passages, in the order of the page.

### Input, more precisely

- Sizes are counted in bytes. The caller gives five limits: the page, the
  URL, a passage, the depth of nesting of elements, and a single tag or
  comment. Depth counts elements as the parser builds them, the ones it adds
  itself included: `html` is at depth 1, so a paragraph directly in the body
  is at depth 3. A limit of zero, or a
  passage limit under 4 bytes (the longest character), is an error.
- The URL is an opaque, non-empty string at this stage: it is carried, not
  parsed.
- The time is a number of seconds since the Unix epoch, UTC.

### Behaviour to pin down with tests

1. **Text extraction.** The extracted text holds the text of the body in
   document order, without tags; no style sheet or layout is taken into
   account. These give no text: comments, `head`, `script`, `style`,
   `noscript`, `template`; a `title` wherever it sits; embedded content
   (`svg`, `math`, `iframe`, `object`, `canvas`, `audio`, `video`); form
   controls (`button`, `select`, `datalist`, `textarea`). Character references (`&amp;`, `&#233;`) are decoded. Runs
   of whitespace collapse to one space inside a block, and `<br>` counts as
   whitespace; blocks are separated by one newline.
2. **Title.** The content of `<title>`, trimmed, whitespace collapsed; empty
   if missing.
3. **Passages.** One passage per block of text. These elements open a
   block: `address`, `article`, `aside`, `blockquote`, `caption`, `dd`,
   `details`, `dialog`, `div`, `dl`, `dt`, `fieldset`, `figcaption`,
   `figure`, `footer`, `form`, `h1` to `h6`, `header`, `hgroup`, `hr`, `li`,
   `main`, `nav`, `ol`, `p`, `pre`, `section`, `summary`, `table`, `tbody`,
   `td`, `tfoot`, `th`, `thead`, `tr`, `ul`. Every other element is inline:
   its text joins the block around it, and nothing is added between two
   inline elements, so `<b>a</b><i>b</i>` reads `ab`. Two words that a
   browser shows on separate lines are never joined into one. Text of the
   body that sits in no block forms a block of its own. A block inside a block gives its text once: the
   outer block's own text is split around it. A block with no text gives no
   passage. A block longer than the passage limit is split at a sentence end
   where possible (`.`, `?` or `!` followed by whitespace or by the end of
   the block), otherwise at a space. A single word longer than the limit is
   split inside the word, at a character boundary: this is the only case
   where a word is cut. No passage is ever longer than the limit, and no
   character is ever cut.
4. **Offsets.** For every passage, `extracted_text[start..end] == text`.
5. **Fingerprint.** `page_sha256` is computed on the bytes received, before
   any decoding. Two pages that differ by one byte have different
   fingerprints; the same bytes always give the same one.
6. **Encoding.** UTF-8 is read as such; a UTF-8 byte order mark is accepted
   and is not part of the extracted text. An encoding other than UTF-8
   declared in the page, by either form of `meta` (`charset`, or
   `http-equiv="Content-Type"`), or by a UTF-16 byte order mark, is an
   explicit error at this stage (decoding it is a later stage). A
   declaration that names no encoding (`charset=""`) is ignored. Invalid
   UTF-8 is an error, not a silent replacement.
7. **Limits.** A page or a URL over its limit is an error, and each error
   is told apart from the others by the error returned. A page whose
   elements nest deeper than the depth limit is an error, returned without
   reading the rest of the page. A single tag or comment longer than its
   limit is an error too, for the same reason: a tag holding thousands of
   attributes costs the square of their number to read. Since only the
   parser knows where a tag ends, the length may be measured as the bytes
   handed to the parser while it reports nothing back; text, however long,
   is not a tag and is never refused by this limit. An empty page, or
   one holding a NUL byte, is an error. Valid UTF-8 with no tag at all is
   read as body text.
8. **Malformed HTML.** Unclosed tags and stray closing tags do not make the
   library fail: what a browser would show as text is still extracted.
9. **Determinism.** Running twice on the same input gives equal output; a
   test compares the serialised forms.

Not looked at in this stage: the `hidden` attribute and anything a style
sheet would hide.

A behaviour that an earlier one already satisfies (4, 8 and 9 may be) gets
its test all the same; since that test cannot fail first, it is checked by
breaking the code on purpose and restoring it, and the pull request says so.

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
