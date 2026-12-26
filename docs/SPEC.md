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

## Stage 1 — from a page's bytes to passages (done)

No network. The caller hands over a page it already has.

### Input

- the page's bytes (HTML),
- its URL,
- the time it was retrieved.

### Output

A document (URL, title, extracted text, `retrieved_at`, `page_sha256`) and its
passages, in the order of the page.

### Input, more precisely

- The caller gives five limits: the page, the URL and a passage, counted in
  bytes, the depth of nesting of elements, and the number of attributes of
  a single tag. Depth counts elements as the parser builds them, the ones it adds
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
   reading the rest of the page. A tag with more attributes than its limit
   is an error too, for the same reason: a tag costs the square of the
   number of its attributes to read. Its length is not what costs: a tag
   or a comment of any length within the page limit is read (a drawing or
   a form's state can fill tens of kilobytes of one attribute). Since the
   parser reports nothing until a tag ends, the attributes are counted
   beside it, where each starts, an attribute named twice counting twice;
   the count decides only this refusal, never what the text is. Text,
   however long, is not a tag and is never refused by this limit. A `<`
   followed by a letter does open a tag wherever it stands, as the standard
   says: left unescaped in prose (`a<b`), the words up to the next `>` are
   its attributes, and over the limit the page is refused. An empty page, or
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

## Stage 2a — the rules of fetching, without the network (done)

Fetching a page a stranger chose is the dangerous part of the tool: the
address may point inside the network of whoever runs it, the answer may be
huge, or redirect for ever. Stage 2a builds every rule that decides whether
and how a page may be fetched, against a **transport** that tests replace by
a fake. No socket is opened at this stage; the real transport is stage 2b.

### The transport

A trait with two operations, and nothing else:

- **resolve** a host name to its addresses;
- **get**: one request to one address already checked, for a host and a
  path, with the headers given; it returns a status, the response headers
  and at most a given number of bytes of body, and says whether the body was
  cut.

Everything else (which URL is acceptable, which address, whether to follow a
redirection, what `robots.txt` allows, which response is accepted) is
Sourcier's code, above the trait, and is what this stage tests. The
connection is made to the address that was checked, never to the name
resolved a second time.

### Input

A URL, the time, the limits (stage 1's, plus: the number of redirections,
the size of a `robots.txt`, the scheme and port pairs allowed, the number of
addresses a host may resolve to, by default 64, and the size of a response's
headers, by default 64 KiB), and a transport. A `robots.txt` limit under
512,000 bytes is an invalid limit: RFC 9309 asks for at least that much.

By default only `https` on port 443 is allowed. A page read over plain
`http` can be altered on its way by anyone between the site and the reader,
and a tool whose passages are meant to be trusted as "what the page said"
should not read one unless its caller asked for it: `http`, and any other
port, are allowed only when the caller's limits say so.

### Output

The bytes of the page, the URL they were finally read at, the chain of URLs
gone through, and the time: what stage 1 takes. A second function chains the
two stages and returns stage 1's document.

### Behaviour to pin down with tests

1. **The URL.** Only `https`, and `http` if the caller allowed it; no other
   scheme, ever. A host is required. A URL carrying
   a user name or a password is refused. A port outside the allowed list is
   refused. The URL is parsed once, by a parser that follows the browsers'
   rules, and every decision is taken on the parsed form: `http://2130706433/`,
   `http://0x7f.1/` and `http://127.1/` are all the loopback address.
2. **The address.** Every address the host resolves to must be a public one.
   Refused: loopback, private, link-local, carrier-grade NAT, unique local,
   unspecified, broadcast, multicast, documentation and reserved ranges, in
   IPv4 and IPv6, and an IPv6 address that carries one of them (IPv4-mapped,
   NAT64, 6to4). If **any** address of the host is refused, the fetch is
   refused: a name answering one public and one private address is an attack.
   A host that resolves to nothing is an error of its own. A host is resolved
   once per call: the page and its `robots.txt` go to the same checked
   address. What an address alone cannot tell (a NAT64 prefix chosen by a
   network, a subnet's broadcast address) is not caught here: the crate's
   documentation says so and advises egress controls where it is deployed.
3. **Redirections.** Followed by Sourcier, never by the transport, up to the
   limit. Each hop goes through rules 1, 2 and 5 again, as if it were the
   first. A redirection from `https` to `http` is refused, even when the
   caller allowed `http`. A loop is refused
   by the limit. A relative `Location` is resolved against the current URL;
   a missing or unparsable one is an error. A redirection to the same URL
   with another fragment is a loop like any other.
4. **The request.** `GET` only. Headers: a `User-Agent` naming the tool, its
   version and the repository's address; `Accept: text/html`;
   `Accept-Encoding: identity`, so that no compressed body has to be
   inflated. No cookie, no credential, no referrer, and nothing kept from
   one fetch to the next.
5. **`robots.txt`.** Before a page is requested, the `robots.txt` of its
   origin is fetched under the same rules (its own size limit; what is over
   the limit is ignored, not an error) and obeyed as RFC 9309 says: the
   group for `sourcier` if there is one, else the group for `*`; the longest
   matching rule wins, and `Allow` wins a tie; `*` and `$` in paths, matched
   without backtracking so that no pattern is slow to match. Its
   redirections have their own budget of five, and the rules found at the
   end apply to the origin asked. A line cut by the size limit is ignored;
   lines that are not UTF-8 are skipped. A status 4xx means there are no
   rules. Everything is disallowed on a status 5xx, an unreachable host, a
   refused redirection, a chain longer than the budget, or a 2xx other than
   200: where RFC 9309 leaves a choice, the stricter reading is taken. The
   same goes for a file that is not quite well formed: a rule whose path
   starts with `*` is read as if `/` came first, and a group addressed to
   `sourcier/1.0` or `Sourcier-bot` is not ours unless its product token,
   the letters, `-` and `_` it starts with, is `sourcier`. A site's
   `robots.txt` is fetched once per call, however many hops land on that
   origin. A page disallowed
   is an error that says so; it is not fetched.
6. **The response.** Only status 200 is a page. The `Content-Type` must be
   `text/html` or `application/xhtml+xml`; a `charset` other than UTF-8
   there is stage 1's `UnsupportedEncoding`. A body cut by the transport at
   the page limit is `PageTooLarge`: nothing is extracted from a part of a
   page. A `Content-Encoding` other than identity is refused. So is a
   header the decision depends on (`Content-Type`, `Content-Length`,
   `Content-Encoding`, `Transfer-Encoding`, `Location`) when it appears
   twice; headers nothing is decided on, repeated or not, are not looked
   at, since real servers repeat them. An empty parameter after a media
   type (`text/html;`) is ignored, and a comma is an ordinary character in
   a `Location`.
7. **Errors.** Each refusal has its own error, which says which rule
   refused and on which URL of the chain.
8. **Determinism.** With the same fake transport, the same call gives the
   same result and makes the same requests in the same order; a test
   compares the list of requests made.

### Shape of the code

The fake transport lives in the tests and records every call. A URL parser
that follows the browsers' rules is needed: propose it, with its licence and
its dependency graph checked against `deny.toml`, before adding it. Nothing
else should be needed; say so if you think otherwise. The classification of
addresses is a table in one place, with the range each line refuses named
beside it.

### Done when

Each numbered behaviour has its tests, written first; the pull request's
report under "Attack your own work" covers at least: every textual form of
a local address you could think of, a host with mixed addresses, redirection
chains (loop, downgrade, towards a private address, towards a refused port),
and `robots.txt` files that are huge, empty, not UTF-8, or written with
`CRLF`, a byte order mark, or rules in an unusual order.

## Stage 2b — the real transport (done)

Stage 2a decides; stage 2b only carries. It is one implementation of the
`Transport` trait that opens real connections, and it adds no rule about
which page may be read: every such rule stays above the trait, where stage
2a tested it. What this stage must guarantee is that the transport does
exactly what it was asked and nothing more, however the server behaves.

It lives behind a Cargo feature, `net`, off by default: who only extracts
passages from bytes they already hold compiles no HTTP client and no TLS.

### What it is built on

The maintainer's decisions:

- an HTTP client reduced to what is needed, with `rustls` for TLS. The
  client is `ureq`, at an exact version and without its default features:
  the plan proved the pinning of behaviour 1 below with it, and that proof
  stays in the suite as a test, since it rests on interfaces the client
  does not promise to keep;
- the certificate authorities are the list shipped by `webpki-roots`, so
  that the tool behaves the same on every machine. Its licence,
  CDLA-Permissive-2.0, is let in for that crate alone (`deny.toml`);
- the cryptography provider is `aws-lc-rs`, the one `rustls` is moving to
  (it marks `ring` as deprecated). It asks for a C compiler on the machine
  that builds. Client and provider add 25 packages on Linux, build
  dependencies included.

Any other dependency is proposed in the plan, with its licence and the
packages it brings, before it is added.

### Behaviour to pin down with tests

1. **Pinned.** `get` connects to the address of the request and to no other.
   It never resolves a name: a request for a host that does not resolve,
   with the address of the test server, succeeds. The name is used for three
   things only: the TLS server name, the check of the certificate, and the
   `Host` header.
2. **No way around.** No proxy, whatever the environment says
   (`HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY`, in either case): a test sets
   them and shows the connection still goes to the address asked. No
   connection kept or reused from one `get` to the next, no retry.
3. **TLS.** For `https`: TLS 1.2 at least, the certificate checked against
   the host name and the shipped authorities. No function, feature, variable
   or option turns the check off. Refused, each with a test: a certificate
   that is expired, not yet valid, for another name, self-signed, or signed
   by an authority that is not trusted. How the tests come by a trusted
   test authority without opening such a door in the public interface is
   for the plan to propose.
4. **Nothing done on its own.** A redirection is returned as the response it
   is. No cookie stored or sent, no credential, no referrer. The body is
   returned as received: nothing is inflated, even when the server sends a
   `Content-Encoding` nobody asked for. Only the framing of HTTP/1.1
   (`Content-Length`, chunked transfer) is undone. The request carries the
   headers of the `Request` and `Host`, and no other the client would add
   by habit.
5. **Headers as they came.** Every value of a header is returned, repeats
   included, the values of one name in the order received, as bytes: stage
   2a decides on them and must see what the server sent. The order between
   different names is not required.
6. **Bounded in size.** `header_limit` counts every byte from the first of
   the response to the blank line that ends its final head: status lines,
   line ends, and every interim (1xx) response before it, added up. Over
   it, or with more fields than the parser accepts, the error is headers
   too large. At most `limit` bytes of body are returned, and `cut` says
   whether there were more; the transport stops reading there, it does not
   drain the rest. Trailers are not read.
7. **Framing.** Nothing is returned from a part of a body. A length
   together with chunked transfer, lengths that disagree, a malformed
   chunk, an end before the declared length or before the last chunk: not
   HTTP. A body longer than its declared length is returned up to that
   length, not cut. A body that ends with the connection is accepted, over
   TLS only when the connection was closed properly: otherwise a cut could
   not be told from the end. A status 101 is not HTTP either: no upgrade
   was asked.
8. **A request that cannot be sent.** A control character, a space or a
   line end in the host or the path, a path that does not start with `/`,
   a scheme other than `http` or `https`, a header limit of zero: an error
   of its own, and nothing is written to the network.
9. **Bounded in time.** A transport is created for one call with a budget
   of time, measured on a monotonic clock. The budget covers everything it
   does from then on, across every `resolve` and `get`: once it is spent,
   whatever is in progress fails with an error that says so, and so does
   any later operation. A server that accepts and stays silent, that sends
   one byte now and then, or that never ends its headers or its body is
   cut by the budget, not by a timeout that each byte resets. If the
   system's name resolution cannot be interrupted, it runs in a thread
   that is abandoned when the budget runs out and whose late answer is
   dropped; a transport accepts a bounded number of resolutions. Nothing
   is shared between transports.
   A clock is read in two places only: this budget, and the dates of a
   certificate, which TLS checks against the time of the machine. Neither
   changes what a page yields: only whether the call succeeds.
10. **Resolution.** `resolve` returns every address the system's resolver
   gives, in its order, IPv4 and IPv6. It does not filter: that is rule 2 of
   stage 2a.
11. **Errors.** One error type, with a variant for each of: resolution,
   connection, TLS, the budget of time, headers too large, a response that
   is not HTTP, a request that cannot be sent. Its text is a sentence. No panic, whatever the server sends.

### Tests

No test leaves the machine. Tests of this stage talk to servers they start
themselves on the loopback address, written with the standard library, each
playing one behaviour (silent, slow, endless, lying about its length,
closing in the middle, answering garbage). They call the transport
directly, since stage 2a's rules would rightly refuse a loopback address.
One test goes through `fetch` end to end, over `http` with a caller's
limits that allow it, behind a wrapper of the tests that answers a public
address and maps it to the loopback server just before the real request;
another shows that without the wrapper `fetch` refuses the address.

The tests of TLS trust a test authority through a constructor that exists
only when the crate's own tests are compiled. Its certificates and keys are
fixtures committed with the script that made them, with fixed dates and a
test clock: nothing is generated when the tests run.

Tests that wait for a budget to run out use budgets of a fraction of a
second, and the whole suite stays under a few seconds.

An example, `examples/fetch.rs`, reads a URL given on the command line and
prints its passages. It is the only code that reaches the real network, it
is not run by the tests, and the pull request reports what it gave on a few
real pages.

### Done when

Each numbered behaviour has its tests, written first; CI builds and tests
with and without the feature; the pull request's report under "Attack your
own work" covers at least: each hostile server above, a response with
1xx statuses before the final one, header lines folded or without a colon,
a `Content-Length` larger and smaller than the body, a chunked body with a
huge or malformed chunk size, the proxy variables, and a count of the
connections and of the name resolutions made during one `fetch`.

## Refusals addressed to AI (done)

Decided by the maintainer on 2026-12-22: a site that refuses tools like
this one is obeyed, even when it does not name Sourcier. Many sites write
their refusal for the agents they know by name, or with a signal; a tool
that reads pages for a reasoning program is what they mean. This adds to
rule 5 of stage 2a and changes nothing else in it.

1. **Groups written for AI agents.** A closed list of product tokens, kept
   in one place in the code with the date it was last reviewed, names the
   agents that read pages for an AI model or for its user (the list is
   in "Decisions after the plan" below). When no group
   names `sourcier`, a path is allowed only if the group for `*` allows it
   and every group naming a token of the list allows it too. A group that
   names `sourcier` is the site speaking to us: it alone applies, as today.
2. **Content signals.** A `Content-Signal` line in the group that applies
   (`Content-Signal: search=yes, ai-input=no`) is read. `ai-input=no`: the
   page is not read. `search=no`: the page may be read but is reported as
   not to be kept in an index, for stage 4c to obey. `ai-train` is not
   looked at: Sourcier trains nothing. A signal that is absent says
   nothing. A value other than `yes` or `no` is read as `no`: the stricter
   reading, as everywhere in this file. With rule 1, the signals of the
   groups for listed agents count as well, the strictest winning.
3. **Its own error.** A page refused this way is an error that says so and
   says which group or signal refused, apart from an ordinary disallow.
4. **What code cannot read.** A refusal written only as a sentence, in a
   comment of `robots.txt` or in a site's terms, is not seen. The
   documentation says so, and that the choice of the sites a caller lets
   the tool read remains the caller's responsibility.

Done when each behaviour has its tests, written first, and the report under
"Attack your own work" covers at least: a site that allows `*` and refuses
one listed agent, the reverse, a group naming several agents at once, a
group for `sourcier` beside refusals for the others, signals repeated or
contradictory in one group, a signal in the group of a listed agent only,
odd case and spacing, and the cost on a `robots.txt` with thousands of
groups.

### Decisions after the plan

Taken on 2026-12-23, on the plan posted in issue 32.

1. **The list.** Each token was read on its owner's page that day:
   `GPTBot`, `OAI-SearchBot`, `ChatGPT-User` (OpenAI); `ClaudeBot`,
   `Claude-SearchBot`, `Claude-User` (Anthropic); `PerplexityBot`,
   `Perplexity-User`; `Google-Extended` and `Applebot-Extended`, which are
   tokens of control and crawl nothing themselves; `CCBot`; `Amazonbot`,
   `Amzn-SearchBot`, `Amzn-User`; `meta-externalagent`,
   `meta-externalfetcher`, `Meta-WebIndexer`. Three have no current owner
   page and stay: `anthropic-ai`, `cohere-ai`, `Bytespider`. The list is of
   what sites write to refuse AI agents, not of the agents that exist: a
   site that still writes one of these means it. Left out: ordinary search
   crawlers, agents that check advertisements or build link previews, and
   crawls a site's owner asks for. A token is matched as `sourcier` is.
2. **Groups.** Several groups for one token are merged, as RFC 9309 asks;
   then the strictest across `*` and the listed tokens wins. When an
   ordinary disallow of the group for `*` also applies, the ordinary error
   is the one returned; otherwise the first refusing token of the list is
   named.
3. **The signal's syntax**, as Cloudflare's documentation of its managed
   `robots.txt` shows it: `Content-Signal: search=yes, ai-train=no`, a
   line of its group that applies to all its paths. The field name and the
   keys ignore case; spaces are allowed around `,` and `=`. Only the value
   `yes`, in lower case, allows: an empty value, a bare key and `YES` are
   `no`. Unknown keys are ignored. Several lines or pairs for one key: any
   `no` wins. A line before the first `User-agent` line is read as if in
   the group for `*`.
4. **A signal ends its group for the lines that follow**, and nothing
   stage 2a refused becomes allowed by it: the reading of stage 2a, which
   did not know the line, is kept beside the new one and both must allow.
5. **Redirections.** A refusal by a listed group or by `ai-input=no` is
   checked at every hop. `search=no` is reported if any hop says it.
6. **The report.** `no_index` on the fetched page and on the document; the
   command line keeps its version 2 output and says it in one line on
   standard error.

## Stage 3a — pages that are not UTF-8 (done)

Until now a page that declares another encoding is refused. A large part of
the older web is written in one: this stage reads them, and changes nothing
for a page that is UTF-8.

### What decides the encoding

In this order, the first that applies:

1. a byte order mark at the start of the page: UTF-8, UTF-16 little endian
   or big endian;
2. the `charset` of the `Content-Type` header, when the page was fetched;
3. a `meta` declaration found in the first 1,024 bytes of the page, by
   either form (`charset`, or `http-equiv="Content-Type"`), as the prescan
   of the HTML standard finds it and with no departure from it: the aim is
   to decode the page as a browser does, so that the text extracted is the
   text a reader sees. What the prescan sees inside a script or a template
   counts; what it skips (a comment) does not. If the standard reads an
   encoding from a leading XML declaration, so does Sourcier;
4. otherwise UTF-8.

There is no guessing: no statistics on the bytes, nothing taken from the
machine's locale, and no fallback to a Western encoding as browsers do. A
page that declares nothing and is not valid UTF-8 is an error, as today.

### Behaviour to pin down with tests

1. **Labels.** A label names an encoding as the WHATWG Encoding Standard
   says (`latin1` and `iso-8859-1` are windows-1252, case and surrounding
   whitespace ignored). A label the standard does not know is
   `UnsupportedEncoding`. So is one it maps to its "replacement" encoding
   or to `x-user-defined`, and so is UTF-7, which the standard leaves out on
   purpose: each has been used to slip markup past a filter.
2. **Precedence and conflicts.** The order above, tested pairwise: a byte
   order mark wins over the header, the header over a `meta`. A `meta` that
   declares UTF-16 is read as declaring UTF-8, as the HTML standard asks:
   the bytes that spell the declaration are not UTF-16.
3. **Decoding.** The page is decoded as it is parsed. A byte sequence
   that is not valid in the encoding is an error, not a replacement
   character: nothing is extracted from a page partly misread. A byte
   order mark is not part of the text. The label decides: UTF-8 bytes
   declared as another encoding are read as declared. When a page has
   several faults, the error is the first one met in reading order.
4. **What does not change.** `page_sha256` is still computed on the bytes
   received. Offsets still point into the extracted text. Every behaviour
   of stage 1 holds on the decoded text; a UTF-8 page gives the same
   document as before, byte for byte, apart from the new field below.
5. **What is reported.** The document says which encoding was used, by its
   name in the standard, and what decided it (mark, header, `meta`, XML
   declaration or default).
6. **Bounded.** The page limit counts the bytes received. Decoding can
   grow them up to three times, which the documentation of the limit says, and the attribute, passage and depth
   limits apply to the decoded text. The time stays in proportion to the
   size of the page.
7. **Fetching.** Stage 2a no longer refuses a `charset` other than UTF-8 in
   the `Content-Type`: it hands the label to the extraction, which applies
   the rules above. A label that is not a valid token is an invalid
   header, even when a byte order mark would have won.

### Shape of the code

A decoder that follows the WHATWG Encoding Standard is needed: propose it
in the plan, with its licence and the packages it brings checked against
`deny.toml`. The public interface changes (the extraction has to be told
what the header declared): propose the change in the plan, and keep the
call for a caller that has only bytes as simple as it is today.

### Done when

Each numbered behaviour has its tests, written first, on small pages
written by hand and stored as bytes in the encoding they test (not
converted when the test runs); the report under "Attack your own work"
covers at least: every pair of conflicting declarations, a declaration past
the 1,024th byte, a declaration inside a comment or a script, labels with
odd case or spacing, UTF-7 and the replacement encodings, a page that
switches to malformed bytes halfway, and a UTF-16 page with and without its
mark.

## Preformatted text (done)

Found by reading real documentation pages: a code sample comes out on one
line, its line ends and its indentation collapsed like any other
whitespace. For code that is a loss of meaning (in Python the indentation
is the program), and a caller can no longer tell a sample from a sentence.

1. **Whitespace is kept inside `pre`.** Spaces, tabs and line ends are
   given as written, `<br>` being a line end. Line ends are normalised to
   one line feed. As HTML says, a line end right after the opening tag is
   not part of the text. Spaces and tabs at the end of a line, and the
   lines left empty at the start and at the end of the block, are removed;
   nothing else is. Only `pre` is preformatted: not the obsolete elements
   that behaved like it, nor what a style sheet would make so.
2. **Still one block.** A `pre` gives its text once, in document order,
   like any block; inline elements inside it (the `span` a highlighter
   adds, `code`) add and remove nothing. A block element inside it does not
   open a block of its own: its boundary becomes one line end where one is
   needed to keep two texts apart (`<pre>A<pre>B</pre>C</pre>` reads as
   three lines). A `pre` holding only whitespace gives no passage.
3. **Split at line ends.** A preformatted block longer than the passage
   limit is split between two lines; a single line longer than the limit is
   split as a block of prose is in stage 1 (at a sentence end where
   possible, otherwise at a space, inside a word only when one word is
   over the limit): most over-long lines are prose, a Markdown paragraph
   for one. Its last piece stays on its own.
   No line is cut when it fits. A passage never starts or ends with a line
   end, and none is empty: blank lines at a cut stay in the extracted text
   between two passages.
4. **Reported.** A passage says whether it is preformatted. Blocks are
   still separated by one newline in the extracted text, so the offsets,
   not the newlines, tell where a passage ends; rule 4 of stage 1 holds.
5. **Nothing else changes.** A page with no `pre` gives the same document
   as before, byte for byte, apart from the new field.

Done when each behaviour has its tests, written first, and the report under
"Attack your own work" covers at least: a sample indented with tabs and
with spaces, one wrapped in highlighter spans line by line, a `pre` inside
a list item and inside a table cell, nested `pre`, a `pre` never closed, a
one-megabyte line, and a block of only line ends.

## Stage 3b — plain text (done)

A page served as `text/plain` gives passages too.

1. **Fetching.** `text/plain` is accepted beside the two HTML types; the
   `Accept` header asks for both and says which is preferred:
   `text/html, text/plain;q=0.9`. Other text types stay refused.
2. **Encoding.** As stage 3a, without the `meta` and XML steps: a text has
   none.
3. **A text keeps its lines.** Nothing is parsed: `<b>` in a text file is
   the four characters. Line ends (CRLF, a lone CR, LF) become one line
   feed; spaces and tabs at the end of a line are removed; everything else
   in a line is kept as written, indentation included. A source file or a
   table served as text must not come out on one line.
4. **Paragraphs and passages.** A paragraph ends at a blank line, one that
   is empty or holds only whitespace; a run of blank lines counts as one.
   Paragraphs are separated by one newline in the extracted text, as
   blocks are. Each paragraph is a preformatted block: its passages say so
   and are split by the rules of "Preformatted text". The title is empty.
5. **Limits and errors.** The page limit, a NUL character and an empty page
   as in stage 1. A text of only blank lines gives no passage and no
   error. A zero limit is invalid whatever the kind; the depth and attribute
   limits are not applied to a text.
6. **The kind is reported.** The document says whether it was read as HTML
   or as text. Without a `Content-Type` (a caller that has only bytes), the
   caller says which; nothing is guessed from the bytes.

Done when each behaviour has its tests, written first, and the report under
"Attack your own work" covers at least: a text file full of tags, one with
no blank line at all, one of only blank lines, Windows and old Mac line
ends, and a 3 MiB single line.

## The command line (done)

Until now Sourcier is a library. A program gives its passages to callers
written in any language: this is how another tool takes them in.

1. **Two commands.** `sourcier fetch URL` reads a page on the network
   (stages 2 and 3). `sourcier extract FILE --url URL --time SECONDS` reads
   a page the caller already has, with no network at all. `fetch` takes the
   time from the clock of the machine unless `--time` is given: with the
   budget and the certificates, the third and last place a clock is read.
2. **Output.** JSON Lines on standard output, UTF-8, one object per line:
   first the document (`"type":"document"`: the URL, the chain of URLs gone
   through, the title, `retrieved_at`, `page_sha256`, the encoding and what
   decided it, the kind, and the length of the extracted text in bytes),
   then one line per passage (`"type":"passage"`: `start`, `end`, `before`,
   `text`, and whether it is preformatted), in the order of the page. Every
   line carries `"schema":"sourcier-v1"`. `before` holds the characters of
   the extracted text between the previous passage and this one (a space
   at a cut, a line end between blocks): a caller tells a cut from a new
   block. The document line also holds `after`, what follows the last
   passage (a trailing no-break space in a `pre`, or the whole text when
   there is no passage): every `before` and `text` put end to end, then
   `after`, give the extracted text back, which is not printed otherwise.
3. **A format that is kept.** The fields and their order are fixed and
   written in `docs/OUTPUT.md` with an example. Changing them means a new
   schema name, never a silent edit. The same input gives the same bytes on
   output; a test compares them to a file kept in the repository.
4. **Errors.** Everything is computed before the first byte is written,
   so nothing reaches standard output when the page fails: no partial
   result. A sentence on standard error, free of control characters
   whatever the URL holds, and an exit code that tells apart a wrong use
   of the command (2), a page that was not accepted (3: a rule refused it,
   or what came back is not a page Sourcier reads), a failure of the
   network (4), and anything else local (1: a file that cannot be read,
   the clock, a write that fails). A closed output pipe ends the program
   with code 1 without adding an error message.
5. **Limits.** Every limit of the library has an option and a default
   written in `docs/OUTPUT.md`; the defaults are the ones real pages
   pass: of twenty home pages of legal and public sites read on 2026-12-24,
   the tag with the most attributes has 15, and the default limit is 256
   attributes a tag. No option turns a rule off: no way to skip `robots.txt`, the
   address check or the certificate check.
6. **Nothing else.** No configuration file, no environment variable read,
   no colour, no progress display.
7. **A page that gives no passage is reported.** With no passage (no text,
   or spaces only), `fetch` and `extract` write the notice from
   `docs/OUTPUT.md` to standard error after any `search=no` notice and before
   standard output. The document line and success exit code stay the same.

How JSON is written (by hand or with a library) and how options are parsed
are proposed in the plan, with licences and packages. The program lives
behind a Cargo feature so that the library alone stays as small as it is.

Done when each behaviour has its tests, written first, `extract` being
tested by running the program on the pages of the repository, and the
report under "Attack your own work" covers at least: text holding quotes,
backslashes, control characters, line and paragraph separators (U+2028,
U+2029) and characters outside the basic plane, each read back by a JSON
parser; a closed output pipe; a file that does not exist or cannot be
read; options given twice or with no value.

## Stage 4 — finding pages

Sourcier reads a page it is given. This stage lets it find pages: first
around pages it already has, by following their links, then by keeping what
it read in an index that answers a query. One interface, "find", stands
above the ways of finding; the open web beyond what was explored is a later
way behind the same interface, and how it is reached is not decided.

Sourcier gives the means. Which link is worth following for a question, and
when to stop looking, is the caller's judgement: no part of this stage
ranks by a learned model or decides what is relevant to a question beyond
matching its words.

### Stage 4a — the links of a page (done)

1. **What a link is.** An `a` element with an `href`, in the body, that
   gives text. Its address is resolved against the page's URL, or against
   the page's `base` element if it has one (the first with an `href` in
   tree order, as the HTML standard says, for every link of the page), by
   the same parser as stage 2a. An anchor that gives no text, an image
   alone included, is no link: nothing is made up to stand for its text.
   `area`, `link`, forms, scripts and redirections written in the page are
   not links.
2. **What is reported.** For each link, in the order of the page: the
   resolved URL without its fragment, the text of the link as it sits in
   the extracted text with its offsets (one range from its first to its
   last character that is not whitespace, across blocks if need be, so
   that a caller sees the words around it), and whether the page asks not to follow it (`rel` holding
   `nofollow`, `ugc` or `sponsored`).
3. **What is left out.** A link whose address does not parse, has another
   scheme than `http` or `https`, carries a user name or a password, or points to the page itself (the same
   URL once the fragment is removed). The same address twice is reported
   twice: each has its own text.
4. **Bounded.** A limit on the number of links of a page, counted before
   anything is left out; over it is an error, like every limit. And the
   addresses reported, put together, may not be longer than the page
   limit: a long `base` under thousands of short links would otherwise
   make a small page cost the product of the two. An address longer than the URL limit is left
   out and counted.
5. **No judgement.** Nothing is fetched and no address is checked against
   the rules of stage 2a here: that happens when, and if, the link is
   followed.

The command line prints the links as lines of their own
(`"type":"link"`), after the passages, and the count of addresses left out
for their length on the document line: a new schema name, `sourcier-v2`, on
every line. A plain text has no links.

### Stage 4b — exploring from a page (done)

Given starting URLs, read them and the pages their links lead to, within
limits, and hand each document to the caller as it is read.

1. **Every page goes through every rule.** Each fetch is stage 2's, whole:
   address check, `robots.txt`, redirections, limits. Exploring adds no way
   around any of them.
2. **Scope.** The caller says where exploring may go: the hosts of the
   starting URLs only (the default), a list of hosts, or anywhere. And how
   far: a number of links away from a starting URL, a number of pages in
   all, a number of pages per host, and a budget of time for the whole
   exploration. Reaching a limit ends the exploration normally; the result
   says which limit ended it and how many links were left unread.
3. **Order.** Breadth first: the starting URLs in the order given, then
   their links in the order of the page, and so on. With the same fake
   transport the same exploration reads the same pages in the same order.
   A caller may instead drive it step by step: ask for the links of what
   was read, and say which to read next.
4. **Each page once.** A URL is read once per exploration, compared after
   the parser's normalisation and without its fragment. Two URLs that give
   the same bytes (`page_sha256`) are reported as the same page, once; the
   links of the second are still considered, since relative links resolve
   differently. Every attempt counts against the budgets, a failure and a
   duplicate included: one slot of the total per candidate, and one of a
   host's for each host its redirections visit.
5. **Polite.** No two requests to the same host closer than a delay, by
   default one second, and never several at once to one host. A
   `Crawl-delay` in the site's `robots.txt` group, if longer, replaces the
   default, up to a ceiling the caller sets; over the ceiling, or when the
   value cannot be read, the host is left alone and the result says why. A status 429 or 503 ends the exploration of that host: no
   retry. Links marked not to be followed are not followed unless the
   caller says so. Waiting is done through the transport, so that tests
   replace it and take no real time.
6. **Failures stay local.** A page that fails (refused by a rule, an
   error of the network, not HTML or text) is reported with its reason and
   the exploration goes on. Only an invalid limit or a spent budget ends
   it.
7. **Bounded in memory.** What is kept grows with the number of pages
   allowed, not with what the pages hold: a page handed to the caller is
   not kept. The candidates waiting to be read have a limit of their own,
   at least the page budget and by default ten times it; what does not fit
   is counted as left unread. The cap on name resolutions of stage 2b
   applies to each page read, not to the exploration.
8. **Sitemaps.** The `Sitemap` lines of a site's `robots.txt` name files
   that list its pages. When the caller asks for it, the exploration reads
   them, for the allowed hosts only, as starting points beside the URLs
   given: sitemap files and sitemap indexes, within limits of their own
   (how many files, their size, how many URLs each gives; over a limit the
   rest is left and counted). Each is fetched under every rule of stage 2.
   A compressed sitemap is not inflated: it is left and counted. A URL
   from a sitemap is a candidate like a link, one step away, and goes
   through every rule when it is read. How the XML is read (by hand for
   the two elements needed, or with a library) is proposed in the plan.

Done when each behaviour has its tests, written first, against a fake
transport holding a small site of pages written by hand, and the report
under "Attack your own work" covers at least: a site whose pages link to
each other in a loop, a page with ten thousand links, a calendar that
makes endless new URLs, links that differ only by fragment, case of the
host or a trailing dot, a redirection out of the allowed hosts, a
`Crawl-delay` of a year, and a host that answers 429 on its second page.

### Stage 4c — an index of what was read (after 4b; to be detailed)

The passages of the pages read are kept on disk; a query of words returns
the passages that hold them, ranked by a formula written in this document,
the same for every query, with no learned model.

Decided by the maintainer on 2026-12-23, after the probe of issue 26: **the
index is our own, in Rust, with no dependency.** We answer for our results
ourselves, and when they have to improve we work on them directly. The
probe measured SQLite with FTS5 and Tantivy; both work, and neither is
taken: Tantivy's scores move with the inner history of its index, which
the first rule of this document forbids, and SQLite brings foreign code
and a time that grows with how common a word is.

It is **a package of its own in this repository**, with no dependency: it
is given passages and returns passages, ranked, and knows nothing of the
network or of HTML, so that a caller can use it without the rest of
Sourcier. Its name is `indexall`.

What the plan of this stage starts from:

1. **The reference is a scan.** Reading every passage at each query and
   ranking on the fly gives the right answers with nothing to trust but the
   passages: 80 ms for a hundred thousand passages with a naive program.
   It is built first, and stays: whatever index comes after must return
   the same passages, in the same order, with the same scores, as the scan
   on the same input. That equality is the index's test.
2. **The formula is stated here before the code**: BM25 on the words of a
   passage, with its two constants, what counts as the length of a passage,
   and how a phrase is scored. A score can be recomputed by hand.
3. **Ties are broken by a rule of this document** (the order in which the
   passages were read), before the best are kept, never after.
4. **A word** is a run of letters and digits, in lower case; whether
   accents are kept or folded is a setting, the same for indexing and for
   the query, and its default is decided in the plan. No stemming.
5. **Writing is safe by construction**: one writer at a time, a second one
   refused with an error that says so; a write is whole or absent after
   the process is killed at any moment; a reader sees what was committed.
   These are tested as the probe tested them.
6. **Deterministic on disk**: the same passages read in the same order
   give the same files, byte for byte.
7. **Bounded**: a query has a limit on its bytes and on its words; a word
   held by most passages is answered within the stage's time rule or
   refused, not left to run ("The time rule", below).

#### The rules of the scan (first part of 4c; decided on the plan of issue 53)

**A word** is a maximal run of characters the Rust standard library calls
alphanumeric (Unicode 17.0.0: a build with another version is refused, not
read differently), each put in lower case by the library's full mapping,
with no locale. Everything else separates words: spaces, punctuation,
apostrophes straight or curly, hyphens, underscores. A combining mark
(U+0300 to U+036F) that follows a word's character stays in the word. So
`B2B` is one word, `3.14` two, `l'été` two, and a run of a script written
without spaces is one word: a known limit, not a choice. No stemming, no
list of ignored words.

**Accents** are a setting of the store, the same for its passages and for
every query. *Fold*, the default: a Latin letter with a diacritic, from
U+00C0 to U+017F, is read as its base letter; `æ` is `ae`, `œ` is `oe`,
`ß` is `ss`, `ø` is `o`, `đ` is `d`, `ł` is `l`, and so on by a table
written in the code; a combining mark after one of the letters `a` to `z`,
as read after folding, is dropped. Nothing else is folded: not another
script, and not a Latin letter outside that range. *Keep* compares the lower-cased characters
as they are.

**A query** is one string. A run between two double quotes is a phrase:
its words, in order and next to each other in one passage. A word outside
quotes is a clause of one word. The same clause written twice counts once.
A quote left open, a phrase with no word, and a query with no word are
errors. Nothing else is syntax: `?`, `*`, `AND` are a separator, a
separator and a word. *Any*, the default: a passage matches when it holds
at least one clause. *All*: when it holds every clause. A query has a
limit on its bytes and on its words (1,024 and 32 by default), checked
before anything else, on every word written: an error of syntax in a
query over a limit is the limit's error. A query is ranked by the rules it
was read by, or refused.

**The score** of a passage is the sum, over the clauses it holds, of

    idf × 2.2 f / (f + 1.2 (0.25 + 0.75 L / A))

where `f` is the number of times the clause occurs in the passage
(overlapping occurrences of a phrase each count), `L` the number of words
of the passage, `A` the mean of `L` over all the passages, and

    idf = ln(1 + (N − n + 0.5) / (n + 0.5)) = ln((2N + 2) / (2n + 1))

with `N` the number of passages and `n` the number of those that hold the
clause. This is BM25 with `k1 = 1.2` and `b = 0.75`, in the form whose idf
is never zero or negative: a clause found never lowers a score, and a word
every passage holds still counts, less than any rarer one.

**The same score on every machine.** No floating point. Scores are whole
numbers of billionths.

- `ln(p / q)`, for whole `p ≥ q ≥ 1`: let `e` be the largest whole number
  with `q × 2^e ≤ p` and `d = q × 2^e`. In units of 10⁻¹⁵, every division
  rounded down: `z = (p − d) / (p + d)`; `s` is the sum of `z^j / j` for
  odd `j` from 1 to 35, each power got from the one before by two
  multiplications by `z`; the result is `2s`, plus `e` times `ln 2`, which
  is the same sum with `z` set to 10¹⁵ / 3 rounded down. It is then rounded
  to billionths, halves up.
- A clause's part is `idf × 44 f T / (20 f T + 6 T + 18 L N)`, with `T` the
  sum of `L` over all the passages, rounded to billionths, halves up, once,
  and one billionth at least: a clause that is found counts, however
  common the word and however long the passage. Parts are added. A passage
  with no word counts in `N` and adds nothing to `T`.

By hand: four passages `comet comet sun`, `cloud lake sun`, `leaf road
sun`, `sea lake road`, the query `comet`. `N = 4`, `n = 1`, so idf is
`ln(10 / 3)`, 1,203,972,804 billionths. `f = 2`, `L = 3`, `T = 12`: the
factor is 1,056 / 768, that is 11 / 8. The first passage scores
1,655,462,606 billionths and is the only match. For `lake`, `n = 2`, idf
is `ln(10 / 5)`, 693,147,181; both matches have `f = 1` and `L = 3`, the
factor is 1, they tie, and the second passage comes before the fourth.

**Order.** Higher scores first; at equal scores, the passage read first.
Both are compared before any passage is dropped from the best kept, never
after. At most a given number of hits is returned, 100 at most by default.

**Limits** are the caller's, with defaults, as everywhere here: a query's
bytes and words, the hits asked for, a passage's bytes (240), the number of
passages a scan accepts (100,000) and the work of a search (below). Going over one is an error that names
the limit and the size.

**The store, as built.** One directory holds one file, `passages.bin`, and
a lock file, `writer.lock`. The file is in format 2 (decided on the plan of
issue 87): what a search needs is written once, at commit, and a search
reads only what it asks for. Numbers are little-endian; every row has a
fixed width, so any row is read alone by its number. In this order:

- a header of 120 bytes: the eight bytes `indexall`, the format's number on
  four bytes (2), the three numbers of the Unicode version, one byte for
  the accents setting; then on eight bytes each the number of pages, of
  passages, of distinct words and of words in all, a check value, and the
  size of each of the eight sections that follow;
- the pages, 96 bytes each: where its URL is among the texts, the lengths
  of its URL and title, the time it was read, the 64 characters of its
  hash, its first passage and how many it has;
- the passages by column: the number of words of each (four bytes), then
  for each the first passage with the same text and how many hold that
  text (four bytes each);
- the passages again, 33 bytes each, for what only a shown hit needs: its
  page, where its text is and its length, its start and end, and one byte
  that says whether it is preformatted;
- the dictionary, 28 bytes a word, the words sorted byte by byte: where
  the word's letters are and how many, where its lists are, how many
  passages hold it, and the size of each of its two lists; then the
  letters of all the words;
- the lists, per word: the passages that hold it, in reading order, each
  as its distance from the one before and the number of times it holds
  the word; then, for each of them, where the word is in the passage, each
  place as its distance from the one before. These numbers take seven
  bits a byte, low bits first, the high bit saying one more byte follows;
- the texts, each once: per page its URL, its title and its passages.

The check value is FNV-1a on 64 bits over the whole file, read with zeros
where the value stands: no single changed byte leaves it the same.

**Reading it.** Opening reads the header and checks, whatever the store's
size, that the file is this store's, in this format, written with this
Unicode version, that each section has the size its count gives and that
the file ends where the sections do. A search then reads the two columns
(once), the dictionary's rows it compares its words with, the lists of the
words it found, and the rows and texts of the hits it gives; a phrase is
answered from the places in the lists, without reading a text. The scores,
the order and the ties are those of reading every passage, to the
billionth: that reading stays in the code, as what the lists are tested
against and as how a file in format 1 is answered.

Every read is bounded by its section and every number by what it indexes:
a damaged file gives an error or an answer, never a panic and never a read
elsewhere. What opening does not see is seen where it is read: a URL, a
title or a passage over the reader's limits is refused by the search that
shows it or by `Scan::pages`, which reads every page; a writer, which
reads every page when it opens, refuses it at once. `Scan::verify` reads
the whole file and refuses it unless its check value is the one of its
bytes and its lists are, byte for byte, those a writer makes of its texts.
A writer checks the check value of the file it opens and keeps its pages;
it writes the lists again at each commit.

**Writing it.** A commit writes the whole store to `passages.tmp`, has it
reach the disk, then renames it over `passages.bin`: a reader sees the
store of before or the store of after, lists included, since they are in
the one file. The writer holds `writer.lock` for as long as it lives. A
page read again is put last in the reading order and the one it replaces
is dropped; since the whole file is written again, nothing is left to
recover. The size of the lists is known once they are built: a page whose
own rows and texts would pass the store's size is refused when it is
given, and a store whose lists pass it is refused by the commit, with
nothing written.

**The time rule** (decided on issue 76). What a search will read of the
lists is known before it reads them: the dictionary gives, per word, how
many passages hold it and the size of its list of places. The work of a
search is the number of passages in the lists of its words, plus, for the
words of a phrase, the bytes of their lists of places (a place is a byte,
or more). A word read twice is counted twice: the same clause given twice
is one clause, a word twice in a phrase is read twice. A phrase one of
whose words the store does not hold reads no list; nor does a search that
asks for every clause when the store does not hold one of them: it
answers nothing, whatever the limit. A search whose work passes the
caller's limit (10,000,000 by default) is refused before a list is read,
with an error that says the limit and the work; the query's own limits
and the number of hits are checked first. In format 2, with the other
defaults (32 words, 100,000 passages), no query of single words reaches
it: it bounds phrases of common words and callers who raise the other
limits. The lookups in the dictionary come before the refusal: a few rows
a word, each read for no more bytes than the word asked has, plus one. A
row whose list is not between two and ten bytes a passage, what two
numbers take, is refused as damaged: no row makes a search read what the
rule did not count, beyond that factor.

A store in format 1 is read whole when it is opened and every passage is
read at each search, whatever is asked: its work is the number of words
of all its passages, and a store past the limit refuses every search
until a commit writes it in format 2.

**Format 1.** A file written before format 2 (a header of 32 bytes, then
each page with its passages, texts preceded by their length) is still
read: whole, at opening, and searched by reading every passage. The next
commit writes format 2. A file with another format number, another Unicode
version, a size that does not match its content, or two pages with one URL
is refused with an error that says which.

#### The command (second part of 4c; decided on the plan of issue 58)

`sourcier find QUERY --store DIR [--from URL | --from-folder PATH --name NAME]`
joins the two halves.

1. **Reading, then asking.** With `--from`, pages are read from that URL
   by the exploration of stage 4b, each handed to the store as extraction
   gave it, and committed together at the end. Then the query is asked of
   the store as committed. Without `--from` the command touches no
   network; without it and without `--from-folder` (rule 9) it only asks.
2. **The reading does not look at the query.** Pages are tried oldest
   first: the starting page, its links in page order, then theirs. Which
   link is worth following for a question is not decided by this tool.
3. **What a site refuses or no longer serves is not kept.** A page read
   under `search=no` is not put in the store, and is taken out of it if an
   earlier run kept it. An address a run goes through, a redirect's
   middle included, loses what it had when the page moved (it is kept
   under where it is now), when it became the copy of a page already read
   in the run (kept under the first address), or when the site answers
   404 or 410. So does an address that leads to one the run already
   settled in one of these ways. Any other failure leaves it as it was,
   and so does leading to an address that only failed: tried is not
   settled. An address no run tries again keeps what it had: a known limit.
4. **Nothing is chosen silently.** The store's directory is given by the
   caller. One limit holds for a passage on both sides: the one extraction
   cuts by is the one the store accepts.
5. **A page that fails does not fail the reading**; it is said on standard
   error. A reading that gave no page fails, commits nothing, and leaves
   the store as it was. A store that refuses a page (a limit passed) stops
   the reading of a site the same way; in a folder it is one file not read
   (rule 9).
6. **Output**: its own schema, `sourcier-find-v2`, described in
   [the output document](OUTPUT.md): one line for the search, one per
   distinct text, with the score, the number of other passages that hold
   the same text, the page's URL, title, time and hash, and the passage's
   place in the page's text.
7. **A page that gives no passage counts as read.** Say so once on
   standard error without its URL. The reading summary counts such pages
   (no text, or spaces only) as `without text`, including zero. Previously
   stored passages from that page are removed. A reading with only such a
   page still commits and succeeds.
8. **One hit per distinct text** (issue 64). The same text is often in
   the store several times: a section is also on the page of its chapter,
   a notice repeats a sentence. Asked for ten passages, a caller got three
   or four different texts. A hit is therefore a text: the first passage
   read that holds it, with the count of the other passages whose text is
   the same byte for byte; nothing looser is the same. The passages of one
   text have one score, so the first read is the best placed. This is the
   output's business only: the store keeps every page whole, each one
   citable, and no score changes, since every passage still weighs in the
   weights. `--same-text all` gives every passage as before. Known limit: the
   place shown is the first read, whatever the page is worth. A page that
   copies another's text and is read before it is the one cited, the other
   being only counted; which page to trust is the caller's to decide, and
   a caller that decides it asks for every place. The cost is
   one table of the texts when the store is opened, in proportion to it.
9. **A folder of the machine is read like a site** (issue 74), with
   `--from-folder PATH --name NAME` in place of `--from`. Its regular files are read
   in the order of their paths, byte by byte: `.txt` and `.md` as literal
   text, `.html` and `.htm` as HTML, nothing else; PDF files are said,
   since reading PDFs is a later stage. No link is followed and no name
   starting with a dot is read; a file is read only if, once opened, it
   is still a regular file standing under the folder's real path as it
   was when the reading began, so
   nothing outside the folder is read even when the folder changes during
   the reading. The limits of a page hold for a file; `--pages` bounds the
   files tried when given, the time budget is checked before each file,
   and a walk that sees more than 100,000 entries is refused: the time is
   bounded. A file's address is `file:`, the name the reader gave the
   folder, and the file's path under it, never the folder's own path: the
   store says nothing of the machine and moves with its folders. The name
   is plain (letters, digits, `-`, `_`) so that no address can read as a
   path or as another name's. A store holds several folders, one a name,
   asked together: a question may find its first passage in one and its
   second in another. A whole reading makes the addresses under its name
   those of the folder given: a file gone leaves the store, and the other
   names and the pages of sites stay. A reading stopped
   by a bound, or that could not list a sub-folder, proves nothing gone
   and removes nothing. A file that fails, at extraction or at the store,
   is said without its name and stays as it was, as a page that only
   failed; the others are read. A file that is no longer there when its
   turn comes is gone like any other. A name that is not UTF-8, of a file
   or of a sub-folder, has no address and is not read. Nothing asks the network. Links between
   files are not followed and not kept in this part.

The program depends on `indexall`; the library does not.

Not in this part: several starting URLs, sitemaps, depth and per-host
bounds on the command line; a measure of the ranking on real sites.

## Stage 5 — PDF files (decided, not started; to be detailed before it is)

Decided by the maintainer on 2026-12-23, after the probe of issue 25: a
PDF that carries text is read, and one that cannot be read is named for
what it is, so that a caller can say it to a person in words instead of
returning nothing or wrong text. Reading text out of images is not done.

1. **What is read.** The text of each page, as written: a word cut at a
   line end stays cut. A file whose owner set permissions but no password
   to open it is read.
2. **What is named, each with its own error or report**: a page that is an
   image with no text; a page whose text cannot be trusted (text laid
   invisibly over a scan, a font with no usable mapping to characters,
   control or private-use characters in what comes out); a file behind a
   password; a damaged file. An empty result is none of these by itself.
3. **A file of mixed pages** gives the pages that are read and the list of
   those that are not, each with its reason.
4. **When in doubt, the page is withheld.** Quoting wrong text is worse
   than quoting none. The rule that decides is deterministic, reads what
   the file declares and what comes out, and uses no dictionary and no
   model. It is measured by two numbers on a set of real files kept by the
   maintainer: wrong text let through, which must be none, and readable
   text withheld.
5. **The reader.** `pdf-extract`, behind a feature of its own as the
   network is: it reads the ordinary output of LaTeX, which `lopdf` alone
   does not, and gives the position of each character. It bounds nothing
   itself, so it never runs in the caller's process: a separate process,
   stopped on a limit of time and of memory, and a limit on pages and on
   expanded size checked before it is asked to read.
6. **Not decided yet**: where a passage of a PDF sits (the page is part of
   it); reading order on several columns, which the probe did not score on
   real files; tables; right-to-left text; how the separate process is
   bounded on each platform.

What the probe found, to start the plan from: on thirteen real files, no
page that had to be withheld passed, and the rule as probed withheld a
third of the readable pages, among them every page of a LaTeX paper whose
text was right. That rule is not the one to build: it has to accept that
paper.

## Later stages (not to be started)

- **The open web**, behind the same "find" interface. How it is reached is
  not decided.
- **Other formats** after PDF. Their dependencies are the maintainer's
  decision.

## Out of scope

Ranking by a learned model, summarising, answering questions, judging
reliability, running scripts found in pages.
