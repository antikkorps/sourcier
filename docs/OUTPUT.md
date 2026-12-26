# Sourcier on the command line

Build with `cargo build --features cli`. The binary is `target/debug/sourcier`.
The feature includes `net`. Only `fetch`, and `find` when given `--from`, use
the network. Building the
library with its default features builds neither the program nor the real
transport.

```sh
sourcier extract FILE --url URL --time SECONDS [--kind html|text]
sourcier fetch URL [--time SECONDS]
sourcier find QUERY --store DIR [--from URL | --from-folder PATH --name NAME] [--time SECONDS]
```

`extract` reads a file and carries its nonempty source URL verbatim. It
defaults to HTML regardless of the filename. Use `--kind text` for literal
text. There is no stdin mode. `fetch` uses the final response's media type
and charset, follows the library's redirect policy and obeys robots.txt.

Time is a signed 64-bit count of UTC seconds since the Unix epoch. `fetch`
and `find` can omit it. A command that reads the network then reads the
clock once for the timestamp; `find` without `--from` needs no time. Supplying it never changes the TLS clock or fetch budget.

## Worked example

Run from the repository root with the program on your path.

```sh
sourcier extract tests/pages/link.html --url https://example.org/a --time 0
```

The file contains these UTF-8 bytes with no trailing LF.

```html
<a href="/b#x" rel="UGC"><p>Café</p><p>B</p></a>
```

Standard output includes a final LF.

```jsonl
{"schema":"sourcier-v2","type":"document","url":"https://example.org/a","chain":["https://example.org/a"],"title":"","retrieved_at":0,"page_sha256":"8348abd3c87db64f95ef5452f758b02e0182da2162534b9e62c2c84f0e53d1b3","encoding":"UTF-8","encoding_source":"default","kind":"html","text_bytes":7,"after":"","links_too_long":0}
{"schema":"sourcier-v2","type":"passage","start":0,"end":5,"before":"","text":"Café","preformatted":false}
{"schema":"sourcier-v2","type":"passage","start":6,"end":7,"before":"\n","text":"B","preformatted":false}
{"schema":"sourcier-v2","type":"link","url":"https://example.org/b","start":0,"end":7,"text":"Café\nB","nofollow":true}
```

When a page gives no passage (no text, or spaces only), `fetch` and
`extract` write this sentence to standard error before writing the document.
It follows the `search=no` sentence when both apply. Standard output and
the success exit code are unchanged.

```text
sourcier: the page holds no text. Its content may be put in by a script, which this tool does not run.
```

## Changes from sourcier-v1

Every line now carries `sourcier-v2`, even for pages without links. The
document gains a final integer field, `links_too_long`. Passage fields
keep their order. Link records follow all passages in document order.
Only passages and the document's `after` contribute to reconstruction.

## Reading sourcier-v2

Read one UTF-8 JSON object per LF, without a BOM or extra spacing. There is
exactly one document followed by zero or more passages in reading order,
then zero or more links.
Every key shown above is required, in that order. Changing the fields or
their order requires a new schema. The same bytes, metadata, chain and limits
give the same output.

* `url` is the final URL. `chain` lists canonical page URLs from first to
  last, including both endpoints and excluding robots requests. A file has
  a single entry equal to its URL. `title` is empty when absent.
* `retrieved_at` is the integer timestamp. `page_sha256` is the lowercase
  hexadecimal SHA-256 of the original bytes, before decoding.
* `encoding` is the canonical WHATWG name. `encoding_source` is `mark`,
  `header`, `meta`, `xml` or `default`. The `kind` is `html` or `text`.
* `start` (inclusive) and `end` (exclusive) are integer byte offsets into
  the extracted UTF-8 text. The slice is `text`. The boolean `preformatted`
  is true for plain text and HTML preformatted blocks.
* To rebuild the extracted text, append each passage's `before` and `text`
  in order, then append the document's `after` once. Check that the byte
  length equals `text_bytes`. Each `before` spans the gap from the preceding
  end (initially zero) to the current start. `after` holds the remainder,
  including any trailing nonbreaking spaces. With no passages it contains
  all extracted text. In the example Café takes five bytes, then a newline
  separates the two blocks and B takes one byte. The result is seven bytes.

### Links

Each HTML body anchor with an href and extracted words can give one link.
`start` and `end` enclose its first through last non-whitespace characters,
even inside `pre`. The UTF-8 slice is exactly `text`, including internal
block separators and spaces across passage cuts. Empty, whitespace-only
and image-only anchors (even with alt text) give no link. Plain text gives
no links, including Markdown.

Resolve against the final page URL. The first HTML `base` with an href in
document tree order applies even to earlier links. A failed parse or a
`data:` or `javascript:` base falls back to the page and later bases are
ignored. An opaque file identifier still allows absolute URLs.

`url` is an absolute HTTP(S) URL without its fragment. Omit unresolvable
targets, credentials, other schemes and the page itself after fragment
removal. Preserve repeated occurrences. Count each remaining URL exceeding
`--url-bytes` after serialization in `links_too_long` and omit it.
`nofollow` is true for any whole `nofollow`, `ugc` or `sponsored` token in
`rel`, ignoring ASCII case and splitting on ASCII whitespace. Destinations
are neither fetched nor checked for reachability or safety.

### String encoding

Strings escape quotes and backslashes, use short JSON escapes for backspace,
tab, LF, form feed and CR, and lowercase four-digit Unicode escapes for
remaining C0 controls, U+2028 and U+2029. Other characters stay literal.

## Limits

Options take separate values, once each, before or after the operand.
Use `--` before a final operand starting with two hyphens. Numeric limits
are positive decimal integers fitting the platform's unsigned pointer size,
except that zero page redirects is valid. Unknown or repeated options fail.
No settings come from configuration files or environment variables.

| Option | Default | Meaning and source |
| --- | ---: | --- |
| `--page-bytes` | 4194304 | Raw input and, separately, total link URL bytes. The default comes from examples/fetch.rs. Decoding can triple the input size. |
| `--url-bytes` | 8192 | URL length, from the fetch example |
| `--passage-bytes` | 240 | UTF-8 length, at least 4, from the fetch example |
| `--depth` | 128 | HTML element nesting including implicit elements, from the fetch example |
| `--tag-attributes` | 256 | Attributes of one tag, counted where each starts. Of twenty home pages read on 2026-12-24 the largest count is 15. A page of 4 MB made of tags of 256 attributes reads in 0.6 s; the length of a tag is bounded by the page only. |
| `--links` | 10000 | Text-bearing anchors with href, before filtering, including duplicates. |

The default accommodates the largest of the 2,500, 5,000 and 10,000-entry
synthetic indexes in `tests/links.rs`. Entry 10,001 fails the page (exit 3).

Each reported URL also counts toward a separate total capped at
`--page-bytes`. Count the serialized URL after resolution and fragment
removal, once per occurrence. Skipped URLs contribute nothing. An exact
fit succeeds. The first overflow stops resolution and fails the page
with exit 3 and empty stdout. The error names the limit exceeded.

Depth, attribute and link limits must be valid even for text, where they do not apply.
The following options apply to `fetch`, and to the reading of `find`.

| Option | Default | Meaning and source |
| --- | ---: | --- |
| `--redirects` | 5 | Page redirects, from the fetch example |
| `--timeout-seconds` | 15 | Shared transport budget, from the fetch example |
| `--robots-bytes` | 512000 | Per robots file, also the minimum, from FetchLimits::new |
| `--addresses` | 64 | Answers per host, from FetchLimits::new |
| `--header-bytes` | 65536 | Response headers including interim responses, from FetchLimits::new |
| `--allowed` | `https:443` | Scheme and port pairs, from FetchLimits::new |

`--allowed https:443,http:80` replaces the list. Use lowercase http or https
and ports 1 through 65535, separated by commas without spaces. HTTP is off
by default because an intermediary can change the page in transit. Allowing
HTTP still forbids HTTPS downgrades. No option bypasses address checks,
robots rules, certificate checks or fixed transport caps.

## Finding passages

`find` asks a store of passages a query of words and prints the best
passages with the page each was read on. The store is a directory, named
with `--store`: it is created if nothing is there, and is never chosen or
emptied for you.

```sh
sourcier find "founded 1432" --store ./records --from https://example.org/ --pages 20
sourcier find "founded 1432" --store ./records
```

With `--from`, pages are read first, from that URL: the pages of its host
only, the starting page then its links in page order, then theirs, whatever
the query. Each page read is kept whole under its final URL, in place of
what an earlier run kept there. A page whose site says `search=no` is not
kept, and is taken out if it was. So is what a site no longer serves at an
address this run went through: a page that moved leaves its old address
and every address the redirects passed by, a page that became the copy of
another one read in this run is kept under the first address only, and a
page answered by 404 or 410 goes out, with the addresses that led to it. A
page that only failed (another status, the network) stays as it was, and
so does an address that leads to it. The pages
of a run are committed together, before the query is asked: all of them or
none. Without `--from` nothing uses the network.

With `--from-folder`, the files of a folder of the machine are read
instead, and nothing uses the network:

```sh
sourcier find "founded 1432" --store ./records --from-folder ./texts --name laws
```

Files whose names end in `.txt` or `.md` are read as literal text (Markdown
keeps its signs), `.html` and `.htm` as HTML; any other file is not read,
and PDF files are said so once. Sub-folders are read too. Links are never
followed and names starting with a dot are left alone. A file is read only
if, once opened, it is still a regular file standing under the folder as
it was when the reading began: a folder rewritten during the reading, or
replaced by a link, cannot make another file be read. (Where the system
gives no identity to compare, outside Unix, only the kind and the place
are checked.) A file or sub-folder whose name is not UTF-8 has no address
and is not read. Files
are read in the order of their paths, byte by byte, each within the limits
of a page: all of them, unless `--pages` bounds their number or
`--budget-seconds` runs out, and the summary then says how many are left.

A folder is read under a name, given with `--name`: 1 to 64 letters,
digits, `-` or `_`, the first a letter or a digit. A file's address in the store, the `url` of its hits,
is `file:`, that name, and the file's path under the folder with `/`
between names, as written: `file:laws/part-3/a.txt`. The folder's own path
is kept nowhere, so a store moves with its folders and says nothing of
the machine. A store holds as many folders as names, and a question is
asked of all of them at once. A run makes the addresses under its name
those of the folder given, and touches no other name; the name is the
reader's to keep the same from one run to the next. A file read again
replaces what was kept. A file that is gone leaves the store
when the reading was whole: not stopped by a bound, and no sub-folder
closed to it (said as `a sub-folder was not read`); a folder emptied of
its files empties its name in the store. A file that cannot be read (not
valid UTF-8, over a limit of extraction or of the store) is said on
standard error without its name and stays as the store had it, with the
time it was last read; a file that is no longer there when its turn comes
leaves like one that was gone before. The pages of sites in the same store are not
touched. A whole reading of the same folder with the same `--time` gives the same
store, byte for byte; after a reading that stopped early, the next whole one gives it
again. A folder of more than 100,000 entries is refused; a run that read
no file and found none gone says its summary, then fails and changes
nothing. The summary reads
`read 4 files (1 PDF and 1 other not read, 0 failed, 0 without text); none left.`

Known limit: a file replaced by a named pipe in the instant between the
check and the opening would make the reading wait. Nothing is read from
it; closing that instant needs a dependency this program does not have.

An address that this run did not try keeps what it had: a page no link
leads to any more is not found out. When no page at all is read, nothing
changes, the starting page's own removal included.

The query is then asked of everything the store holds, earlier runs
included. Words are runs of letters and digits, each letter put in lower
case on its own (so `Σ` is `σ`, never the final `ς`); the accents of Latin
letters from U+00C0 to U+017F do not count (`é` is `e`; other scripts keep
their marks); words between double quotes must follow each
other. The rules and
the score are in [the spec](SPEC.md), stage 4c.

```jsonl
{"schema":"sourcier-find-v2","type":"search","query":"founded 1432","match":"any","same_text":"one","pages":3,"passages":5,"hits":2}
{"schema":"sourcier-find-v2","type":"hit","rank":1,"score":1694571732,"also":0,"url":"https://a.test/varnelle","title":"Varnelle","retrieved_at":7,"page_sha256":"32aea0ab7ace7b649b958fca6501cf370c2d430fc66aa988359d3acc5d7b58bd","start":0,"end":42,"preformatted":false,"text":"Varnelle was founded in 1432 on the river."}
```

One `search` line, then one `hit` line per distinct text, best first. Every
key shown is required, in that order, and strings are written as in
`sourcier-v2`. `pages` and `passages` count what the store holds; `hits`
counts the lines that follow, and none is not a failure.

A text that the store holds several times (a section that is also on its
chapter's page, a sentence a page repeats) comes once: the hit is the first
passage read with that text, and `also` counts the other passages whose
text is the same byte for byte, on other pages or further down the same
one. `--hits` then counts texts. With `--same-text all` every passage comes
on its own line, as `sourcier-find-v1` gave them, each with the `also`
of its text, which the option does not change; `same_text` in the `search` line says which was asked (`one` or
`all`). Scores do not depend on it. The place shown is the first one read,
not a better one: a caller that weighs pages against each other, or must
know every page that holds a text, asks for `all`; it gets them within
`--hits`, so at most 100 lines, and `also` says when there are more. Only the text is compared: the other
places may differ in `preformatted`, as they do in page and offsets.
`sourcier-find-v1` had neither key. `score` is a
whole number of billionths: higher is better, and equal scores keep the
order in which the passages were read. `start` and `end` are byte offsets
in the page's extracted text, as in `sourcier-v2`.

During a reading, standard error gets one sentence per page that could not
be read or that gave no passage (no text, or spaces only), without its URL.
The summary shows the count of pages with no passage as `without text`,
even when it is zero:

```text
sourcier: a page was not read: the request returned HTTP status 404.
sourcier: a page holds no text.
sourcier: read 2 pages in 3 attempts (1 failed, 0 repeated, 1 without text); no link left to follow.
```

Pages with no passage count as read. A previously stored page that now
gives no passage leaves the store. A reading with only one page and no
passage still commits and succeeds.

A page that fails does not fail the command. The command fails when no
page at all could be read, with that page's code; nothing is committed
then, and what the store held stands.

| Option | Default | Meaning |
| --- | ---: | --- |
| `--store` | required | The directory of the store |
| `--from` | none | Where the reading of a site starts. Without it or `--from-folder` nothing is read. |
| `--from-folder` | none | A folder of the machine whose files are read; not with `--from`. |
| `--name` | required with `--from-folder` | The name its files are kept under: 1 to 64 letters, digits, `-` or `_`, the first a letter or a digit |
| `--pages` | 20 | Page attempts in one reading of a site, failures included. For a folder: the files tried, every one when not given |
| `--budget-seconds` | 120 | The whole reading, waits included; for a folder, no file is begun after it |
| `--hits` | 10 | Hits returned, from 1 to 100: distinct texts, or passages with `--same-text all` |
| `--same-text` | `one` | `one`: a text the store holds several times comes once, with the count of its other places. `all`: every passage comes. |
| `--match` | `any` | `any`: a passage holds at least one word or phrase of the query. `all`: every one. |

The limits of `fetch` apply to the reading. `--passage-bytes` and
`--url-bytes` are also the store's: a store that holds a longer passage or
URL than the limit given is refused (exit 3). Requests to one host are a
second apart at least, more if its robots file asks.

Exit codes are those below. A query with no word or an unclosed quote is 2.
A `--from` that is no URL is 2; one whose scheme or port is not allowed, or
that carries a username or a password, is 3. A store that was never committed to, that was written under the other
accent rule, or whose file cannot be read is 1. So is, for a reading, a
store another writer holds; asking alone takes no lock and answers from
the last committed state, which is always whole.

## Exit status

| Code | Meaning |
| ---: | --- |
| 0 | Success |
| 1 | File, clock, output or store failure |
| 2 | Incorrect command, argument, input URL syntax or limit |
| 3 | The page was not accepted. This includes policy refusals, size limits, unacceptable status, media type, headers or encoding, and invalid page bytes. Also a store or a search over one of the store's limits: a search whose work passes the limit is refused before it reads the store's lists. |
| 4 | Network failure, including empty resolution, DNS, connection, TLS, timeout or malformed HTTP framing |

Robots failures use the underlying cause. An unsendable request and
oversized response headers count as 3 even when detected by the transport.
All page processing finishes before output starts. Earlier failures leave
stdout empty. A write failure can leave a prefix already delivered.
Usage errors name the offending option and give the permitted range for
invalid numeric values. Errors print one sentence on stderr except for a closed output pipe,
which exits with code 1 without adding an error sentence. Notices written
before output can still appear.
