# Sourcier on the command line

Build with `cargo build --features cli`. The binary is `target/debug/sourcier`.
The feature includes `net`. Only `fetch` uses the network. Building the
library with its default features builds neither the program nor the real
transport.

```sh
sourcier extract FILE --url URL --time SECONDS [--kind html|text]
sourcier fetch URL [--time SECONDS]
```

`extract` reads a file and carries its nonempty source URL verbatim. It
defaults to HTML regardless of the filename. Use `--kind text` for literal
text. There is no stdin mode. `fetch` uses the final response's media type
and charset, follows the library's redirect policy and obeys robots.txt.

Time is a signed 64-bit count of UTC seconds since the Unix epoch. Only
`fetch` can omit it, in which case the program reads the clock once for the
timestamp. Supplying it never changes the TLS clock or fetch budget.

## Worked example

Run from the repository root with the program on your path.

```sh
sourcier extract tests/pages/demo.html --url https://example.org/a --time 1700000000
```

The file contains these UTF-8 bytes with one LF after A and no trailing LF.

```html
<title>Demo</title><p>Café</p><pre>A
B</pre>
```

Standard output is exactly the following, including a final LF.

```jsonl
{"schema":"sourcier-v1","type":"document","url":"https://example.org/a","chain":["https://example.org/a"],"title":"Demo","retrieved_at":1700000000,"page_sha256":"d0514fabb0b23c2cdc2e6198ad56e872845253904d706d58c9cfe6016f883971","encoding":"UTF-8","encoding_source":"default","kind":"html","text_bytes":9,"after":""}
{"schema":"sourcier-v1","type":"passage","start":0,"end":5,"before":"","text":"Café","preformatted":false}
{"schema":"sourcier-v1","type":"passage","start":6,"end":9,"before":"\n","text":"A\nB","preformatted":true}
```

## Reading sourcier-v1

Read one UTF-8 JSON object per LF, without a BOM or extra spacing. There is
exactly one document followed by zero or more passages in reading order.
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
  separates the two blocks. The result is nine bytes.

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
| `--page-bytes` | 4194304 | Raw input, from examples/fetch.rs. Decoding can triple this. |
| `--url-bytes` | 8192 | URL length, from the fetch example |
| `--passage-bytes` | 240 | UTF-8 length, at least 4, from the fetch example |
| `--depth` | 128 | HTML element nesting including implicit elements, from the fetch example |
| `--tag-bytes` | 16384 | One decoded tag or comment. The spec's 15-page check found two failures at 4096 and none at 16384. |

Depth and tag limits must be valid even for text, where they do not apply.
The following options apply only to `fetch`.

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

## Exit status

| Code | Meaning |
| ---: | --- |
| 0 | Success |
| 1 | File, clock or output failure |
| 2 | Incorrect command, argument, input URL syntax or limit |
| 3 | The page was not accepted. This includes policy refusals, size limits, unacceptable status, media type, headers or encoding, and invalid page bytes. |
| 4 | Network failure, including empty resolution, DNS, connection, TLS, timeout or malformed HTTP framing |

Robots failures use the underlying cause. An unsendable request and
oversized response headers count as 3 even when detected by the transport.
All page processing finishes before output starts. Earlier failures leave
stdout empty. A write failure can leave a prefix already delivered.
Usage errors name the offending option and give the permitted range for
invalid numeric values. Errors print one sentence on stderr except for a closed pipe, which exits
silently with code 1.
