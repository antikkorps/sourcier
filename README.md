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

- under the [GNU Affero General Public License v3.0](LICENSE) (`AGPL-3.0-only`):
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
