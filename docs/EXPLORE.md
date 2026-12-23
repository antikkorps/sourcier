# Exploring from a page

With the library and the `net` feature, provide your existing `FetchLimits`,
a retrieval timestamp in UTC Unix seconds and a fresh transport.

```rust
use sourcier::{explore, Event, ExploreOptions, NetTransport};
use std::time::Duration;

let mut io = NetTransport::new(Duration::from_secs(15));
let mut options = ExploreOptions::new(limits, 20, Duration::from_secs(90));
options.depth = 2;
let report = explore(&["https://example.org/"], time, options, &mut io, |event| {
    match event {
        Event::Page(doc) => consume(doc),
        Event::Duplicate { url, first } => remember_alias(url, first),
        Event::Failure(error) => record_failure(error),
    }
})?;
```

The callback takes ownership. The explorer retains URL keys, digests and
their first URLs, per-host counts and timing, and bounded work queues.
It releases page bodies, links and DNS pins between candidates. Parsed
robots decisions last for one exploration.
The same bytes give just one document, even under different media types.
Links at every successfully extracted address still contribute candidates
because relative links depend on the final URL.

## Choosing the next page

```rust
let mut x = sourcier::Explorer::new(&starts, time, options, &mut io)?;
while let Some(id) = choose(x.pending()) {
    let Some(event) = x.step(id) else { break };
    consume_event(event);
}
let report = x.finish();
```

Here `choose` returns the ID of a pending candidate or ends the run.
Use `discard(id)` to free a slot. The URL can be discovered again.
An unknown or stale ID returns `None` without doing work. After a step,
`hops()` lists the page addresses it went through, redirects included. A redirect can
consume another pending URL. Inspect the pending list again after each step.
Automatic exploration uses the oldest ID first, seeds first at depth zero,
then links in document order. Both modes skip links marked nofollow, ugc
or sponsored unless `follow_marked` is set.

## Limits and the report

- Set a positive page budget. Pending capacity defaults to ten times that
  budget and must be at least as large. Automatic exploration never reads
  past the page budget, however much is pending. Each attempted candidate
  uses one slot including failures and duplicate content. Redirects use one
  host slot per distinct host in that page chain. Depth and per-host limits
  default to the largest usize. Zero depth means seeds only.
- Seeds, links, sitemap files and sitemap locations pass the URL checks
  before admission. Rejected occurrences spend no pending, page, host or
  file slot. The report counts disabled schemes in `scheme`, forbidden
  ports in `port` and invalid, overlong or credential-bearing inputs in
  `invalid_url`. A rejected sitemap file also counts in `maps_skipped`.
  A forbidden redirect still fails the attempt that discovered it.
- By default only hosts of admitted seeds are in scope. Use `Scope::Hosts`
  with exact host names or `Scope::Anywhere` to change this. Every hop,
  even a robots redirect, checks scope before DNS. Host identity ignores
  a final DNS dot, case and port. URL identity keeps nondefault ports,
  paths and queries, drops fragments and uses the stage 2 URL parser.
- `end` distinguishes exhaustion, the page limit with work pending, time
  and a caller stopping early. Depth and host limits prune locally.
  `pending` counts unique queued candidates. `overflow` counts occurrences
  refused for lack of room, which can include repeated URLs. Other counters
  separate depth, host quota, caller discards and exclusions. Counts cover
  discoveries only. An attempt interrupted by the deadline can have no event.
- All requests are serial. The minimum interval between starts on a host
  defaults to one second across schemes and ports. The longest applicable
  Crawl-delay can raise it, including before the first page after robots.
  Use unsigned seconds with optional decimal digits, rounded up to milliseconds.
  Malformed, overflowing or excessive delays (default ceiling 60 seconds)
  and HTTP 429 or 503 retire the host for the run. See `stopped` for reasons.
- `ExploreTransport::begin_page` starts each page or sitemap with a fresh
  allowance of 64 resolutions in NetTransport. Its constructor duration
  bounds that fetch including waits, robots and redirects. The absolute
  exploration deadline can only shorten it. Caller pauses use time too.
  Custom transports must enforce this deadline inside DNS and GET and
  implement monotonic time and waiting in the same clock domain.
  Existing single fetches require only `Transport`.

## Lifetime of robots decisions

The first fetch at an origin (scheme, host and effective port) reads its
`robots.txt`. A redirect of that file still governs the original origin.
Every later path and query is checked against the selected rules. The
delay continues to apply and sitemap declarations are processed once
when eligible. A failed robots read keeps the origin closed. A new page
still resolves and checks addresses afresh.

Decisions expire together when the explorer finishes or is dropped.
There is no timer or eviction during a run. Replacing a decision could
change permissions midway and retrying a failed file would contact a
site again after a refusal. Changes at a site become visible on the next
run. Keep runs within 24 hours to follow the caching guidance in
[RFC 9309 section 2.4](https://www.rfc-editor.org/rfc/rfc9309#section-2.4).

Without redirects or sitemaps there is at most one origin per attempted
page. With both enabled the bound is
`(attempts + maps) × (1 + fetch.redirects)`. Each page or sitemap hop
can introduce one origin. Redirects of robots files do not create more
entries. The retained path and sitemap text per origin fits within
`fetch.robots` bytes, plus the origin key, fixed decision data and
collection overhead. Failed reads retain only a denial.

## Sitemaps

Set `sitemaps` to positive file, byte-per-file and entry-per-file limits
to follow Sitemap declarations from seed robots files. Each file goes
through the fetch rules with an XML media check (application/xml or text/xml).
Locations enter at depth one after the seed's own links. Indexes use a
separate iterative queue and share the file limit. Compressed, truncated,
unavailable and invalid files count as skipped. Entries past the cap in a
valid file count separately. A cut file gives no estimate of unseen entries.

The reader accepts a UTF-8 subset with urlset/url/loc or sitemapindex/sitemap/loc,
the standard default namespace or none, optional XML 1.0 declaration,
comments, CDATA, numeric references and the five predefined entities.
It skips lastmod, changefreq and priority values. DTDs, custom entities,
namespace extensions and other unsupported structures reject the entire file.
