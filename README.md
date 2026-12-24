# Sourcier

A *sourcier* is a dowser: someone who finds springs. This one finds sources on
the web and returns passages with where they come from.

## What it does today

Given the address of a page, Sourcier checks that the site lets it in
(robots.txt, and the refusals sites address to AI), fetches the page over a
connection pinned to a public address, and cuts it into passages. The
passages come with the page's URL, the time it was read and the hash of its
bytes, and each says where it sits in the text, so that what is quoted
later can be traced to where it was read. From a starting page it can follow links across a
site, within bounds the caller sets.

A second package in this repository, [`indexall`](indexall/README.md), keeps
passages on disk and ranks them for a query of words, by a formula written
in [the spec](docs/SPEC.md) and computed in whole numbers: the same passages
and the same query give the same order and the same scores on every machine.

Not there yet: one command that takes a question and a site and returns the
best passages. The two halves exist; joining them is the next step. PDF
files are not read yet either.

## Use

The library can also [explore a site](docs/EXPLORE.md) from starting URLs,
streaming documents in breadth-first order or taking one step at a time.

For the command line, build with `cargo build --features cli`. See the
[commands and JSON Lines format](docs/OUTPUT.md) for examples and limits.
`sourcier find QUERY --store DIR --from URL` reads the pages of a site and
returns the passages that best match the query, each with its source.

Sourcier extracts passages from HTML or plain text you already have. Try the
example with a file path and its source URL. The URL is never fetched.

```bash
cargo run --quiet --example passages -- tests/pages/body.html https://example.org/article
```

The first two lines give the title and SHA-256 of the original bytes.
Each passage starts with `start..end`, a tab and the passage text.
Offsets count bytes in the extracted text, with the end excluded.

HTML documents also report `Document.links` in page order. For each link,
`&document.extracted_text[link.start..link.end]` equals `link.text`, even
across passages. Empty and image-only anchors have no words to judge by
and give no link. Plain text gives none. A positive `Limits.links` bounds
text-bearing anchors before URL filtering. `Document.links_too_long` counts
otherwise eligible URLs skipped for size. Treat destinations as untrusted.
Extraction never follows them. See [link rules](docs/OUTPUT.md#links).

For plain text use `extract_with_kind(bytes, url, time, limits, PageKind::Text, None)`.
Pass an unquoted charset in place of `None` if known. A byte order mark wins,
then the charset, then UTF-8. Markup and entities stay literal and the title
is empty. Depth and attribute limits must be positive but do not constrain text.

Every plain text passage is preformatted. CRLF, CR and LF become LF.
Form feed, vertical tab, U+0085, U+2028 and U+2029 stay inside lines.
Lines containing only Unicode whitespace (including empty lines) separate
paragraphs. Blank runs between paragraphs become one LF, and outer blank
lines disappear. Other lines lose only trailing ASCII spaces and tabs.
A file of blank lines gives no passages. Empty input and decoded NUL fail.

`fetch` requests `text/html, text/plain;q=0.9`. The final Content-Type
determines `FetchedPage.kind` and `Document.kind`. HTML and XHTML give
`PageKind::Html`, plain text gives `PageKind::Text`. Other types, including
`text/markdown`, are refused. Include `kind` in struct literals and
exhaustive patterns. The original extraction functions still read HTML.

In HTML only `pre` sets `Passage.preformatted`. The obsolete `listing`, `xmp`
and `plaintext` elements and CSS styling do not set it. A preformatted
passage can span several lines. It keeps indentation and internal spaces,
tabs and blank lines. Line endings and `br` become LF. Sourcier removes
trailing spaces and tabs from each line and empty lines at both ends.
Nested blocks share the same outer block, with a line break where needed
to separate their text.

Preformatted passages pack whole lines up to the byte limit. An oversized
line splits at a sentence end when possible, then at whitespace. Oversized
words split at UTF-8 character boundaries. The first piece keeps indentation
when it fits with the first word. Otherwise the passage starts at that word.
The last piece stays separate from the next line. No passage consists only
of whitespace. Indentation skipped at a cut and other whitespace
between pieces remain in the extracted text, so use the byte
offsets to locate a passage. Callers constructing `Passage` must supply the
new field. Exhaustive patterns must include it or use `..`.

For HTML the first available source wins: a leading UTF-8 or UTF-16 byte order mark,
the HTTP charset, the HTML prescan of the first 1,024 bytes,
then UTF-8. Sourcier uses WHATWG labels and rejects unsupported labels and
malformed sequences. The HTML prescan skips comments and sees declarations
inside scripts and templates. It checks UTF-16 XML prefixes before meta and
uses a leading XML encoding declaration as a fallback. Both XML cases are
reported as `EncodingSource::Xml`. During decoding and parsing the first
error in reading order wins, so a depth violation precedes a malformed tail.
Use `extract_with_charset(html, url, time, limits, Some("latin1"))` for an
unquoted HTTP label, or `extract` when you have only the bytes.
`fetch` preserves the final response label in `FetchedPage.charset`.
`Document.encoding` gives the canonical name and source. The page limit and
hash cover the original bytes. Passage sizes count decoded UTF-8.

In Rust, pass the retrieval time as UTC Unix seconds and choose limits
for your input. Sizes are in bytes; nesting depth, the attributes of a tag
and links are counts.

```rust
use sourcier::{extract, Limits};

let html = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pages/body.html"));
let limits = Limits {
    page: 4 * 1024 * 1024,
    url: 8192,
    passage: 240,
    depth: 128,
    attributes: 1024,
    links: 10000,
};
let doc = extract(html, "https://example.org/article", 1_700_000_000, limits)?;
assert_eq!(doc.passages[0].text, "Loose word now");
# Ok::<(), sourcier::ExtractError>(())
```

The last line lets the documentation test use `?` to propagate extraction
errors, and rustdoc hides it in the rendered crate documentation.

## Fetch policy

`fetch(url, time, &limits, &mut transport)` returns a complete page and
its redirect chain. `fetch_and_extract` feeds the final URL and bytes into
`extract`. Supply a `Transport` for resolution and single pinned GETs.
Start with
`FetchLimits::new(extraction_limits, max_redirects)` for HTTPS on port 443.
Enabling HTTP lets intermediaries alter the page.

Every host is resolved once per call. All answers must pass the public
address checks, and the first is pinned across robots and page requests.
Keep egress controls at deployment. Address checks alone cannot identify
a network-specific NAT64 prefix or a subnet's broadcast address.

Each call fetches robots.txt once per origin and checks the rules against
every page hop. A redirected robots file governs
the original origin. Four hundred series responses permit access. An
unreachable file, a refused redirect, more than five redirects, a server
error or a successful status other than 200 denies access. This deliberately
takes the stricter option where RFC 9309 allows a choice. The robots limit
is at least 512,000 bytes. Invalid UTF-8 lines and a trailing line cut by
the limit are ignored.

A group naming `sourcier` takes precedence. Otherwise the wildcard and
every [listed AI agent](src/fetch/robots/agents.rs) must permit the path.
Repeated groups merge per token. A `Content-Signal` starts a rule section
without lifting any existing path denial. Only the value `yes` permits
a stated use. A refusal of `ai-input` blocks the request. A refusal of
`search` on any hop sets `FetchedPage.no_index` and `Document.no_index`.
Use `FetchedPage::extract` to preserve this flag when extracting later.
The CLI warns on standard error and keeps the v2 JSON unchanged.

Sourcier cannot recognize refusals expressed only in prose, comments or
site terms. Callers remain responsible for choosing which sites to read.

Header accounting includes four bytes per field for a colon, space and
CRLF in addition to the name and value. The transport must bound input
while reading, preserve individual fields and never silently trim an
address list. No transport may redirect, re-resolve, decompress or add
credentials on its own.

## Real connections

Enable `net` to build the HTTP client and TLS. It is off by default.
Building AWS-LC needs a C compiler on Linux.

```bash
cargo run --features net --example fetch -- https://example.org/
```

Create one `NetTransport::new(Duration::from_secs(15))` per fetch. Its
monotonic budget starts at construction and covers resolution, robots,
redirects and every socket operation. Each system lookup runs on a separate
thread. A stuck lookup may outlive the call, and its result is discarded.
There are at most 64 lookups per transport. Limit concurrency at deployment.

Use `fetch` or `fetch_and_extract` for untrusted URLs. Direct `get` trusts
the supplied socket address. Each request opens one connection without
proxies or retries. HTTPS verifies the host and certificate dates with
the machine clock, TLS 1.2 or newer and the shipped webpki-roots list.
Update that list when refreshing dependencies.

The transport counts raw bytes across all response heads, including status
lines and blank lines. Each head allows 128 fields. Values of one name
retain their order. The client stops at the last chunk without processing
trailers. Chunk size lines including extensions are limited to 8192 bytes.
A TLS body delimited by EOF requires a close notification.

## Principles

- Deterministic code only: no language model anywhere in the tool.
- Every passage returned says where it comes from.
- Small and self-contained: two Rust packages, few dependencies, each one
  justified; `indexall` has none.

## Build

```bash
cargo test --workspace
```

Rust toolchain pinned in `rust-toolchain.toml`.

## License

Sourcier is dual-licensed:

- under the [GNU Affero General Public License v3.0](https://github.com/antikkorps/sourcier/blob/main/LICENSE) (`AGPL-3.0-only`):
  anyone may use, study, modify and share it; whoever distributes it, or lets
  users interact with a modified version over a network, must offer them its
  source under the same licence;
- under a commercial licence, for use that cannot follow the AGPL (a closed
  product or service). To ask for one, contact the maintainer through
  [GitHub](https://github.com/antikkorps).

The licence covers the code, not the name: a modified version must not be
presented as Sourcier.

Contributions come with the [contributor agreement](CLA.md) (version 1, a
draft awaiting legal review), so that both licences stay possible. See
[how to contribute](CONTRIBUTING.md).
