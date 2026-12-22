# Sourcier

A *sourcier* is a dowser: someone who finds springs. This one finds sources on
the web and returns passages with where they come from.

## Use

Stage 1 extracts passages from UTF-8 HTML you already have. Try the
example with a file path and its source URL. The URL is never fetched.

```bash
cargo run --quiet --example passages -- tests/pages/body.html https://example.org/article
```

The first two lines give the title and SHA-256 of the original bytes.
Each remaining line gives `start..end`, a tab and the passage text.
Offsets count bytes in the extracted text, with the end excluded.

In Rust, pass the retrieval time as UTC Unix seconds and choose limits
for your input. All sizes except nesting depth are in bytes.

```rust
use sourcier::{extract, Limits};

let html = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pages/body.html"));
let limits = Limits {
    page: 4 * 1024 * 1024,
    url: 8192,
    passage: 240,
    depth: 128,
    tag: 1024,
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
This crate provides no network implementation. Start with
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

Header accounting includes four bytes per field for a colon, space and
CRLF in addition to the name and value. The transport must bound input
while reading, preserve individual fields and never silently trim an
address list. Configure the resolver with the same answer cap as the
fetch limits. No transport may redirect, re-resolve, decompress or add
credentials on its own.

## Principles

- Deterministic code only: no language model anywhere in the tool.
- Every passage returned says where it comes from.
- Small and self-contained: one Rust crate, few dependencies, each one justified.

## Build

```bash
cargo test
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

Contributions will need a contributor agreement, so that both licences stay
possible; it will be added before the first outside pull request is accepted.
