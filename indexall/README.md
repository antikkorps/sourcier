# indexall

Keeps passages and ranks them for a query of words, by rules written down
in [the spec](../docs/SPEC.md) (stage 4c). No dependency: the standard
library only, no `unsafe`.

For now it ranks passages handed to it, by reading every one:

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
