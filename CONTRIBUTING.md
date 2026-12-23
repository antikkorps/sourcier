# Contributing to Sourcier

Thank you for your interest. Read the [README](README.md) and
[docs/SPEC.md](docs/SPEC.md) first: the spec says what is being built now,
and what is deliberately left for later.

## Taking part, for now

The project is at an early stage and participation is by invitation: issues,
pull requests and comments are open to collaborators only. To propose
something, contact the maintainer through their GitHub profile.

Once invited: open an issue that describes the change before writing it, and
accept the agreement below before your first pull request. A review or a
suggestion from an account that has not accepted the agreement is hidden and
not taken up.

## Licence and contributor agreement

Sourcier is dual-licensed: AGPL-3.0 for everyone, and a commercial licence
for use the AGPL does not allow (see the [README](README.md#license)). To
keep both possible, every contribution comes under the
[Contributor License Agreement](CLA.md): you keep your copyright and grant
the maintainer the right to distribute your work under any terms, the AGPL
and proprietary licences included. You accept it once, by ticking its box in
a pull request, and it covers your later contributions; the maintainer checks
the box before merging.

## How to work

The rules are in [AGENTS.md](AGENTS.md); they are the same for people and for
AI assistants. In short: tests first, small commits, one topic per pull
request into `main`, no dependency or borrowed code without saying so.

```bash
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

## AI-assisted contributions

Using an AI assistant is welcome. What we ask is the same as for any change:
you understand it and can explain it in your own words, you ran it, and you
checked that what the assistant produced can be contributed under the
agreement above.
