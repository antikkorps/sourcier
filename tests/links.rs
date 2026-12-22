use sourcier::*;
const PAGE: &str = "https://e.test/a/p#old";
const L: Limits = Limits {
    page: 4194304,
    url: 256,
    passage: 4,
    depth: 128,
    tag: 16384,
    links: 10000,
};
fn read(s: &str) -> Document {
    extract(s.as_bytes(), PAGE, 0, L).unwrap()
}

#[test]
fn words_only() {
    let html=b"<a href=x></a><a href=x> <br></a><a href=x><img alt=cat></a><a>words</a><button><a href=x>no</a></button><area href=x><link href=x><script>no</script><form>yes</form>";
    let d = extract(html, PAGE, 0, L).unwrap();
    assert_eq!(d.extracted_text, "words\nyes");
    assert!(d.links.is_empty());
    let d = extract_with_kind(
        b"[a](https://e.test) <a href=x>x</a>",
        PAGE,
        0,
        L,
        PageKind::Text,
        None,
    )
    .unwrap();
    assert!(d.links.is_empty());
    assert_eq!(d.links_too_long, 0);
}

#[test]
fn spans() {
    let d = read("Café <a href=x><p> Café <b>&amp;</b><br> X </p><pre>  B\n   C  </pre></a>z");
    let plain = read("Café <p> Café <b>&amp;</b><br> X </p><pre>  B\n   C  </pre>z");
    assert_eq!(d.extracted_text, plain.extracted_text);
    assert_eq!(format!("{:?}", d.passages), format!("{:?}", plain.passages));
    assert_eq!(d.links.len(), 1);
    let a = &d.links[0];
    assert_eq!(a.start, 6);
    assert_eq!(a.text, "Café & X\n  B\n   C");
    assert_eq!(d.extracted_text[a.start..a.end], a.text);
    let d = read("<pre>  <a href=x>  one  two  </a> z</pre>");
    assert_eq!(d.links[0].text, "one  two");
}

#[test]
fn targets() {
    let d = read(
        "<a href='#here'>self</a><a href='https://E.TEST:443/a/p'>self</a><a href='mailto:x'>mail</a><a href='http://['>bad</a><a href='https://user@a/'>user</a><a href='https://:pass@a/'>pass</a><a href='http://127.1:99/'>local</a><a href='?x&amp;y#x'>query</a>",
    );
    assert_eq!(d.links.len(), 2);
    assert_eq!(d.links[0].url, "http://127.0.0.1:99/");
    assert_eq!(d.links[1].url, "https://e.test/a/p?x&y");
}

#[test]
fn duplicates() {
    for (rel, flag) in [
        ("noFollow", true),
        ("other\tUGC", true),
        ("sponsored other", true),
        ("noreferrer nofollowed", false),
        ("ugc\u{a0}other", false),
    ] {
        let d = read(&format!("<a href=x rel='{rel}'>A</a><a href=x>A</a>"));
        assert_eq!(d.links.len(), 2);
        assert_eq!((d.links[0].nofollow, d.links[1].nofollow), (flag, false));
        assert_eq!((d.links[0].start, d.links[1].start), (0, 1));
        assert_eq!(d.links[0].url, d.links[1].url);
    }
}

#[test]
fn base() {
    let d = read(
        "<template><base href='/bad/'></template><base target=x><a href=x>X</a><base href='../ok/'><base href='/bad/'><a href='#f'>F</a>",
    );
    assert_eq!(d.links[0].url, "https://e.test/ok/x");
    assert_eq!(d.links[1].url, "https://e.test/ok/");
    for first in ["http://[", "data:,x", "javascript:x", ""] {
        let d = read(&format!(
            "<base href='{first}'><base href='/bad/'><a href=x>X</a>"
        ));
        assert_eq!(d.links[0].url, "https://e.test/a/x");
    }
    let d = extract(b"<a href=x>A</a><a href=https://b>B</a>", "opaque", 0, L).unwrap();
    assert_eq!(d.links.len(), 1);
    assert_eq!(d.links[0].url, "https://b/");
}

#[test]
fn bounds() {
    let b = b"<a href=x> </a><a href='mailto:a'>a</a><a href='mailto:a'>b</a>";
    for (links, e) in [
        (0, ExtractError::InvalidLimits),
        (1, ExtractError::TooManyLinks),
    ] {
        assert_eq!(extract(b, PAGE, 0, Limits { links, ..L }).unwrap_err(), e);
    }
    assert!(
        extract(b, PAGE, 0, Limits { links: 2, ..L })
            .unwrap()
            .links
            .is_empty()
    );
    let d=extract("<a href='/é'>x</a><a href='/é'>x</a><a href='https://user@e.test/long'>u</a><a href='/a#long'>a</a>".as_bytes(),"https://e.test/",0,Limits{url:16,..L}).unwrap();
    assert_eq!(d.links_too_long, 2);
    assert_eq!(d.links.len(), 1);
    assert_eq!(d.links[0].url, "https://e.test/a");
}

#[test]
fn legacy_query_and_label() {
    let d = extract_with_charset(
        b"<base href='?q=\xe9'><a href='#x'>\xe9</a>",
        PAGE,
        0,
        L,
        Some("latin1"),
    )
    .unwrap();
    assert_eq!(d.links[0].url, "https://e.test/a/p?q=%E9");
    assert_eq!(d.links[0].text, "é");
    assert_eq!(d.links[0].end, 2);
}

#[test]
fn indexes() {
    for size in [2500, 5000, 10000, 10001] {
        let html = "<li><a href='entry'>entry</a></li>".repeat(size);
        let result = extract(html.as_bytes(), PAGE, 0, Limits { passage: 240, ..L });
        if size > L.links {
            assert_eq!(result.unwrap_err(), ExtractError::TooManyLinks);
        } else {
            let d = result.unwrap();
            assert_eq!(d.links.len(), size);
            assert_eq!(d.links.last().unwrap().end, d.extracted_text.len());
        }
    }
}

#[test]
fn limit_counts_only_words() {
    let html = "<a href=x>X</a><a href=y> </a><a href=z><img alt=Y></a>tail";
    let d = extract(html.as_bytes(), PAGE, 0, Limits { links: 1, ..L }).unwrap();
    assert_eq!(d.links.len(), 1);
    assert_eq!(d.links[0].text, "X");
}
