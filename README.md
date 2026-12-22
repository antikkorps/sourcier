# Sourcier

A *sourcier* is a dowser: someone who finds springs. This one finds sources on
the web and returns passages with where they come from.

**Early stage: nothing to use yet.** The repository starts empty on purpose;
the first pieces arrive with their tests.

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
