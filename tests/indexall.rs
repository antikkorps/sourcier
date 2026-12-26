//! What Sourcier reads goes into `indexall` as it is: this is the handoff a
//! later stage will wire, held here by a test. The library itself does not
//! depend on `indexall`.

use indexall::{Match, Page, Passage, Scan, Settings, Writer};
use sourcier::{Document, Limits, extract};

fn read(html: &str, url: &str) -> Document {
    let limits = Limits {
        page: html.len(),
        url: 64,
        passage: 40,
        depth: 64,
        attributes: 1024,
        links: 100,
    };
    extract(html.as_bytes(), url, 1_700_000_000, limits).unwrap()
}

/// A document's page for the index: every field as extraction gave it.
fn page(doc: &Document) -> Page {
    let passage = |p: &sourcier::Passage| Passage {
        text: p.text.clone(),
        start: p.start as u64,
        end: p.end as u64,
        preformatted: p.preformatted,
    };
    Page {
        url: doc.url.clone(),
        title: doc.title.clone(),
        retrieved_at: doc.retrieved_at,
        page_sha256: doc.page_sha256.clone(),
        passages: doc.passages.iter().map(passage).collect(),
    }
}

/// A document goes in whole, or out when its site said not to index it.
fn hand_over(writer: &mut Writer, doc: &Document) {
    if doc.no_index {
        writer.remove(&doc.url).unwrap();
    } else {
        writer.replace(page(doc)).unwrap();
    }
}

fn store() -> std::path::PathBuf {
    // A directory of this run alone: never one that was already there.
    let dir = std::env::temp_dir().join(format!("sourcier-indexall-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("a directory nobody has yet");
    dir
}

#[test]
fn a_document_is_found_by_its_passages_with_where_they_sit() {
    let html = "<title>Varnelle</title><p>Varnelle was founded in 1432 on the river.</p>\
                <pre>line one\n  line two</pre><p>Its guild of masons is the oldest.</p>";
    let (first, other) = (
        read(html, "https://a.test/varnelle"),
        read("<p>Brask is a village.</p>", "https://a.test/brask"),
    );
    let dir = store();
    let mut writer = Writer::open(&dir, &Settings::default()).unwrap();
    hand_over(&mut writer, &first);
    hand_over(&mut writer, &other);
    writer.commit().unwrap();

    let scan = Scan::open(&dir, indexall::Limits::default()).unwrap();
    let found = scan
        .search("In what year was Varnelle founded?", Match::Any, 1)
        .unwrap();
    let (hit, from) = (&found[0].passage, &found[0].page);
    // A hit shows its page's address and title; the page's other passages
    // are read with the pages.
    let pages = scan.pages().unwrap();
    let kept = pages.iter().find(|p| p.url == from.url).unwrap();
    assert_eq!(
        (from.url.as_str(), from.title.as_str()),
        ("https://a.test/varnelle", "Varnelle")
    );
    assert_eq!(
        (from.retrieved_at, &from.page_sha256),
        (1_700_000_000, &first.page_sha256)
    );
    // Each passage kept is the slice of the extracted text its offsets name.
    for p in &kept.passages {
        assert_eq!(
            p.text,
            first.extracted_text[p.start as usize..p.end as usize]
        );
    }
    assert!(hit.text.contains("1432"));
    assert!(
        kept.passages
            .iter()
            .any(|p| p.preformatted && p.text.contains("  line two"))
    );

    // The page read again, its site now refusing to be indexed: it goes out, text and all.
    let refused = Document {
        no_index: true,
        ..read(html, "https://a.test/varnelle")
    };
    hand_over(&mut writer, &refused);
    writer.commit().unwrap();
    let scan = Scan::open(&dir, indexall::Limits::default()).unwrap();
    assert_eq!(
        scan.pages()
            .unwrap()
            .iter()
            .map(|p| p.url.as_str())
            .collect::<Vec<_>>(),
        ["https://a.test/brask"]
    );
    assert_eq!(
        scan.search("Varnelle 1432 masons", Match::Any, 5).unwrap(),
        []
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
