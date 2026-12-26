# indexall

Keeps passages and ranks them for a query of words, by rules written down
in [the spec](../docs/SPEC.md) (stage 4c). No dependency: the standard
library only, no `unsafe`.

Pages go in through a `Writer` and are found through a `Scan`:

```rust
use indexall::{Limits, Match, Page, Passage, Scan, Settings, Writer};

# // A directory of this run alone: never one that was already there.
# let dir = std::env::temp_dir().join(format!("indexall-readme-{}", std::process::id()));
# std::fs::create_dir(&dir).expect("a directory nobody has yet");
let mut writer = Writer::open(&dir, &Settings::default())?; // `dir`: where the store is kept
writer.replace(Page {
    url: "https://example.invalid/varnelle".into(),
    title: "Varnelle".into(),
    retrieved_at: 1_700_000_000,
    page_sha256: "0".repeat(64),
    passages: vec![Passage { text: "Varnelle was founded in 1432.".into(), start: 0, end: 29, preformatted: false }],
})?;
writer.commit()?; // whole or absent, whatever happens to the process

let scan = Scan::open(&dir, Limits::default())?;
let found = scan.search("In what year was Varnelle founded?", Match::Any, 3)?;
assert_eq!(found[0].page.title, "Varnelle");
# std::fs::remove_dir_all(&dir).unwrap();
# Ok::<(), indexall::Error>(())
```

A writer is opened with `Settings`, the accent rule and the limits: the
first commit fixes the store's rule, and a store written under the other
is refused. A reader is opened with `Limits` only and takes the store's
rule. A `Page` is trusted: the store checks its shape (address, digest's
form, passages in order and as long as their offsets say) and cannot check
that the digest and the offsets are those of the page that was read.

Opening a store reads a header, whatever the store's size; a search reads
the lists of its words and the hits it gives. `Scan::pages` reads every
page, and `Scan::verify` checks the whole file, which opening does not.

The ranking alone, on passages handed to it:

```rust
use indexall::{Match, Query, Settings, rank};

let settings = Settings::default();
let passages = ["comet comet sun", "cloud lake sun", "leaf road sun", "sea lake road"];
let query = Query::parse("comet", Match::Any, &settings)?;
let hits = rank(&passages, &query, 3, &settings)?;
assert_eq!((hits[0].passage, hits[0].score), (0, 1_655_462_606)); // billionths
# Ok::<(), indexall::Error>(())
```

A score is a whole number of billionths, computed without floating point:
the same on every machine. Equal scores keep the order the passages were
given in.
