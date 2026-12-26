use indexall::{Accents, Error, Limits, Match, Page, Passage, Scan, Settings, Writer};
use std::path::Path;

mod common;
use common::{TestDir, dir, page};

fn committed(pages: &[Page]) -> TestDir {
    let d = dir();
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    for p in pages {
        w.replace(p.clone()).unwrap();
    }
    w.commit().unwrap();
    d
}
fn urls(scan: &Scan) -> Vec<&str> {
    scan.pages().iter().map(|p| p.url.as_str()).collect()
}
fn open(d: &Path) -> Scan {
    Scan::open(d, Limits::default()).unwrap()
}

#[test]
fn what_is_committed_is_read_back_and_found_with_its_page() {
    let (a, b) = (
        page("https://a.test/", &["comet comet sun", "cloud lake sun"]),
        page("https://b.test/", &["leaf road sun", "sea lake road"]),
    );
    let scan = open(&committed(&[a.clone(), b.clone()]));
    assert_eq!(scan.pages(), [a.clone(), b.clone()]);
    let found = scan.search("comet", Match::Any, 3).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].page, found[0].passage, found[0].score),
        (&a, &a.passages[0], 1_655_462_606)
    );
    let lake = scan.search("lake", Match::Any, 1).unwrap();
    assert_eq!(
        (lake[0].page.url.as_str(), lake[0].passage.text.as_str()),
        ("https://a.test/", "cloud lake sun")
    );
}

#[test]
fn nothing_committed_is_no_store_and_an_empty_commit_is_an_empty_one() {
    let d = dir();
    assert_eq!(
        Scan::open(&d, Limits::default()).err(),
        Some(Error::NoStore)
    );
    Writer::open(&d, &Settings::default())
        .unwrap()
        .commit()
        .unwrap();
    assert_eq!(open(&d).search("sun", Match::Any, 3).unwrap(), []);
}

#[test]
fn a_page_read_again_replaces_its_passages_and_goes_last() {
    let d = committed(&[
        page("a", &["one"]),
        page("b", &["two"]),
        page("c", &["three"]),
    ]);
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    w.replace(page("a", &["uno", "eins"])).unwrap();
    w.commit().unwrap();
    let scan = open(&d);
    assert_eq!(urls(&scan), ["b", "c", "a"]);
    assert_eq!(scan.search("one", Match::Any, 3).unwrap(), []);
    assert_eq!(scan.search("eins", Match::Any, 3).unwrap().len(), 1);
    // A page with no passage left, and a removal, take the page out.
    w.replace(page("b", &[])).unwrap();
    w.remove("c").unwrap();
    w.remove("never there").unwrap();
    w.commit().unwrap();
    assert_eq!(urls(&open(&d)), ["a"]);
}

#[test]
fn nothing_is_seen_before_commit_and_a_dropped_writer_leaves_nothing() {
    let d = committed(&[page("a", &["one"])]);
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    w.replace(page("b", &["two"])).unwrap();
    assert_eq!(urls(&open(&d)), ["a"]);
    drop(w);
    assert_eq!(urls(&open(&d)), ["a"]);
    assert_eq!(
        std::fs::read_dir(&d).unwrap().count(),
        2,
        "the file and the lock, no scratch"
    );
}

#[test]
fn a_reader_keeps_the_state_it_opened_and_a_new_one_sees_the_next() {
    let d = committed(&[page("a", &["one"])]);
    let before = open(&d);
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    w.replace(page("b", &["two"])).unwrap();
    w.commit().unwrap();
    assert_eq!(urls(&before), ["a"]);
    assert_eq!(urls(&open(&d)), ["a", "b"]);
}

#[test]
fn a_second_writer_is_refused_until_the_first_is_gone() {
    let d = dir();
    let first = Writer::open(&d, &Settings::default()).unwrap();
    assert_eq!(
        Writer::open(&d, &Settings::default()).err(),
        Some(Error::WriterBusy)
    );
    drop(first);
    Writer::open(&d, &Settings::default()).unwrap();
}

#[test]
fn the_same_pages_in_the_same_order_give_the_same_bytes() {
    let pages = [page("a", &["one", "two"]), page("b", &["été"])];
    let (x, y) = (committed(&pages), committed(&pages));
    let bytes = |d: &Path| std::fs::read(d.join("passages.bin")).unwrap();
    assert_eq!(bytes(&x), bytes(&y));
    // Another history with the same live pages in the same order: the same file.
    let z = committed(&[page("b", &["old"]), page("a", &["one", "two"])]);
    let mut w = Writer::open(&z, &Settings::default()).unwrap();
    w.replace(page("b", &["été"])).unwrap();
    w.commit().unwrap();
    assert_eq!(bytes(&x), bytes(&z));
    assert_ne!(
        bytes(&x),
        bytes(&committed(&[pages[1].clone(), pages[0].clone()]))
    );
}

#[test]
fn the_accent_rule_is_the_stores_and_cannot_be_changed_after() {
    let d = dir();
    let keep = Settings {
        accents: Accents::Keep,
        ..Settings::default()
    };
    let mut w = Writer::open(&d, &keep).unwrap();
    w.replace(page("a", &["ÉTÉ en ville"])).unwrap();
    w.replace(page("b", &["ete en mer"])).unwrap();
    w.commit().unwrap();
    drop(w);
    let scan = open(&d);
    assert_eq!(scan.accents(), Accents::Keep);
    assert_eq!(scan.search("été", Match::Any, 3).unwrap().len(), 1);
    assert_eq!(
        Writer::open(&d, &Settings::default()).err(),
        Some(Error::AccentsDiffer)
    );
    assert_eq!(
        open(&committed(&[page("a", &["ÉTÉ"])]))
            .search("ete", Match::Any, 3)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_page_that_cannot_be_kept_is_refused_with_the_reason() {
    let writer_dir = dir();
    let mut w = Writer::open(&writer_dir, &Settings::default()).unwrap();
    let mut bad = |change: &dyn Fn(&mut Page)| {
        let mut p = page("a", &["one", "two"]);
        change(&mut p);
        matches!(w.replace(p), Err(Error::InvalidPage(_)))
    };
    assert!(bad(&|p| p.url.clear()));
    assert!(bad(&|p| p.page_sha256.pop().map(|_| ()).unwrap()));
    assert!(bad(&|p| p.page_sha256 = "A".repeat(64)));
    assert!(bad(&|p| p.page_sha256 = "g".repeat(64)));
    assert!(bad(&|p| p.passages[0].text.clear()));
    assert!(bad(&|p| {
        p.passages[0].text.clear();
        p.passages[0].end = p.passages[0].start;
    }));
    assert!(bad(&|p| p.passages[0].end += 1));
    assert!(bad(&|p| p.passages.swap(0, 1)));
    assert!(bad(&|p| p.passages[1].start = p.passages[0].end - 1));
    assert!(!bad(&|_| ()));
}

#[test]
fn limits_hold_on_the_way_in_and_on_the_way_back() {
    let s = |limits: Limits| Settings {
        limits,
        ..Settings::default()
    };
    let tight = Limits {
        url_bytes: 3,
        title_bytes: 4,
        passage_bytes: 5,
        passages: 2,
        ..Limits::default()
    };
    let writer_dir = dir();
    let mut w = Writer::open(&writer_dir, &s(tight)).unwrap();
    let with = |url: &str, title: &str, texts: &[&str]| Page {
        title: title.into(),
        ..page(url, texts)
    };
    assert_eq!(
        w.replace(with("abcd", "", &["x"])),
        Err(Error::UrlTooLong { limit: 3, bytes: 4 })
    );
    assert_eq!(
        w.replace(with("abc", "title", &["x"])),
        Err(Error::TitleTooLong { limit: 4, bytes: 5 })
    );
    assert_eq!(
        w.replace(with("abc", "titl", &["sixsix"])),
        Err(Error::PassageTooLong {
            limit: 5,
            bytes: 6,
            passage: 0
        })
    );
    w.replace(with("abc", "titl", &["fivef", "x"])).unwrap();
    assert_eq!(
        w.replace(with("d", "", &["y"])),
        Err(Error::TooManyPassages {
            limit: 2,
            passages: 3
        })
    );
    // A store written under wider limits is refused by a reader with narrower ones.
    let d = committed(&[page("a", &["one", "two", "three"])]);
    let narrow = Limits {
        passages: 2,
        ..Limits::default()
    };
    assert_eq!(
        Scan::open(&d, narrow).err(),
        Some(Error::TooManyPassages {
            limit: 2,
            passages: 3
        })
    );
    let size = std::fs::metadata(d.join("passages.bin")).unwrap().len() as usize;
    let small = Limits {
        store_bytes: size - 1,
        ..Limits::default()
    };
    assert_eq!(
        Scan::open(&d, small).err(),
        Some(Error::StoreTooLarge {
            limit: size - 1,
            bytes: size
        })
    );
    assert!(
        Scan::open(
            &d,
            Limits {
                store_bytes: size,
                ..Limits::default()
            }
        )
        .is_ok()
    );
}

#[test]
fn a_file_that_is_cut_or_altered_is_refused_not_half_read() {
    let d = committed(&[page("https://a.test/", &["one", "two"])]);
    let file = d.join("passages.bin");
    let good = std::fs::read(&file).unwrap();
    let check = |bytes: Vec<u8>| {
        std::fs::write(&file, bytes).unwrap();
        Scan::open(&d, Limits::default()).err()
    };
    for cut in [0, 7, 20, good.len() / 2, good.len() - 1] {
        assert!(
            matches!(check(good[..cut].to_vec()), Some(Error::Corrupt(_))),
            "cut at {cut}"
        );
    }
    assert!(matches!(
        check([good.clone(), vec![0]].concat()),
        Some(Error::Corrupt(_))
    ));
    let altered = |at: usize, to: u8| {
        let mut b = good.clone();
        b[at] = to;
        b
    };
    assert!(matches!(check(altered(0, b'x')), Some(Error::Corrupt(_))));
    assert_eq!(
        check(altered(8, 9)),
        Some(Error::UnsupportedFormat { found: 9 })
    );
    assert_eq!(
        check(altered(12, 16)),
        Some(Error::UnicodeVersion { stored: (16, 0, 0) })
    );
    assert!(
        matches!(check(altered(15, 7)), Some(Error::Corrupt(_))),
        "an accent rule that does not exist"
    );
    assert_eq!(check(good.clone()), None);
}

#[test]
fn a_write_interrupted_at_any_point_leaves_the_old_state_or_the_new() {
    let new =
        std::fs::read(committed(&[page("a", &["one"]), page("b", &["two"])]).join("passages.bin"))
            .unwrap();
    // Killed while the scratch file was half written, before anything was ever committed.
    let d = dir();
    std::fs::write(d.join("passages.tmp"), &new[..new.len() / 2]).unwrap();
    assert_eq!(
        Scan::open(&d, Limits::default()).err(),
        Some(Error::NoStore)
    );
    // Killed after the scratch file was whole and before the rename: the old state.
    let d = committed(&[page("a", &["one"])]);
    std::fs::write(d.join("passages.tmp"), &new).unwrap();
    assert_eq!(urls(&open(&d)), ["a"]);
    // The next writer clears the scratch file and goes on from the old state.
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    assert!(!d.join("passages.tmp").exists());
    w.replace(page("c", &["three"])).unwrap();
    w.commit().unwrap();
    assert_eq!(urls(&open(&d)), ["a", "c"]);
    // Killed just after the rename: the new state, whole.
    std::fs::write(d.join("passages.tmp"), &new).unwrap();
    std::fs::rename(d.join("passages.tmp"), d.join("passages.bin")).unwrap();
    assert_eq!(urls(&open(&d)), ["a", "b"]);
}

#[test]
fn passage_fields_come_back_as_given() {
    let mut p = page("https://a.test/x?y=1", &["zéro", "pre\n  formatted"]);
    p.title = "Un titre — long".into();
    p.retrieved_at = -5;
    p.passages[1].preformatted = true;
    assert_eq!(open(&committed(&[p.clone()])).pages(), [p]);
    let _ = Passage {
        text: String::new(),
        start: 0,
        end: 0,
        preformatted: false,
    };
}

#[test]
fn a_file_lying_about_its_counts_is_refused_before_anything_is_reserved() {
    let d = committed(&[page("https://a.test/", &["one", "two"])]);
    let file = d.join("passages.bin");
    let good = std::fs::read(&file).unwrap();
    let with = |at: usize, bytes: &[u8]| {
        let mut b = good.clone();
        b[at..at + bytes.len()].copy_from_slice(bytes);
        std::fs::write(&file, b).unwrap();
        Scan::open(&d, Limits::default()).err()
    };
    // The header's count of passages, one more and one less than the file holds.
    assert!(matches!(
        with(24, &3_u64.to_le_bytes()),
        Some(Error::Corrupt(_))
    ));
    assert!(matches!(
        with(24, &1_u64.to_le_bytes()),
        Some(Error::Corrupt(_))
    ));
    // A page announcing four thousand million passages: refused, not allocated.
    let count = 32 + 4 + "https://a.test/".len() + 4 + "Title of https://a.test/".len() + 8 + 64;
    assert_eq!(good[count..count + 4], 2_u32.to_le_bytes());
    assert!(matches!(
        with(count, &u32::MAX.to_le_bytes()),
        Some(Error::Corrupt(_))
    ));
}

#[test]
fn a_reader_with_narrower_limits_refuses_what_is_over_them() {
    let p = Page {
        title: "a long title".into(),
        ..page("https://a.test/", &["short", "a longer passage"])
    };
    let d = committed(&[p]);
    let narrow = |limits: Limits| Scan::open(&d, limits).err();
    assert_eq!(
        narrow(Limits {
            url_bytes: 14,
            ..Limits::default()
        }),
        Some(Error::UrlTooLong {
            limit: 14,
            bytes: 15
        })
    );
    assert_eq!(
        narrow(Limits {
            title_bytes: 11,
            ..Limits::default()
        }),
        Some(Error::TitleTooLong {
            limit: 11,
            bytes: 12
        })
    );
    assert_eq!(
        narrow(Limits {
            passage_bytes: 15,
            ..Limits::default()
        }),
        Some(Error::PassageTooLong {
            limit: 15,
            bytes: 16,
            passage: 1
        })
    );
    assert_eq!(
        narrow(Limits {
            url_bytes: 15,
            title_bytes: 12,
            passage_bytes: 16,
            ..Limits::default()
        }),
        None
    );
}

#[test]
fn a_page_that_would_pass_the_stores_size_is_refused_when_given_and_nothing_changes() {
    let d = committed(&[page("a", &["one"])]);
    let size = std::fs::metadata(d.join("passages.bin")).unwrap().len() as usize;
    let limits = Limits {
        store_bytes: size,
        ..Limits::default()
    };
    let mut w = Writer::open(
        &d,
        &Settings {
            limits,
            ..Settings::default()
        },
    )
    .unwrap();
    // Refused before anything is built or written: no file over the limit ever exists.
    let over = w.replace(page("b", &["two"]));
    assert!(
        matches!(over, Err(Error::StoreTooLarge { limit, bytes }) if limit == size && bytes > size)
    );
    // The same page read again at the same size still fits, and is committed.
    w.replace(page("a", &["uno"])).unwrap();
    w.commit().unwrap();
    assert_eq!(urls(&open(&d)), ["a"]);
    assert_eq!(
        std::fs::metadata(d.join("passages.bin")).unwrap().len() as usize,
        size
    );
}

#[test]
fn a_page_replaced_is_not_counted_twice_and_a_url_is_compared_whole() {
    let limits = Limits {
        passages: 3,
        ..Limits::default()
    };
    let writer_dir = dir();
    let mut w = Writer::open(
        &writer_dir,
        &Settings {
            limits,
            ..Settings::default()
        },
    )
    .unwrap();
    w.replace(page("a", &["one", "two"])).unwrap();
    w.replace(page("ab", &["three"])).unwrap();
    // Two passages replace two: still three in all, at the limit.
    w.replace(page("a", &["uno", "dos"])).unwrap();
    // Removing "a" leaves "ab".
    w.remove("a").unwrap();
    w.replace(page("c", &["x", "y"])).unwrap();
    assert_eq!(
        w.replace(page("d", &["z"])),
        Err(Error::TooManyPassages {
            limit: 3,
            passages: 4
        })
    );
}

#[test]
fn a_store_answers_exactly_as_the_passages_ranked_one_by_one() {
    // The words are read once when the store is opened: nothing may differ
    // from reading every passage again at each query.
    let texts: Vec<String> = (0..300)
        .map(|i| {
            format!(
                "the {} of ÉTÉ {} la la {}",
                ["sun", "lake", "river"][i % 3],
                i % 7,
                "pad ".repeat(i % 5)
            )
        })
        .collect();
    let pages: Vec<Page> = texts
        .chunks(4)
        .enumerate()
        .map(|(i, c)| {
            page(
                &format!("p{i}"),
                &c.iter().map(String::as_str).collect::<Vec<_>>(),
            )
        })
        .collect();
    let scan = open(&committed(&pages));
    let all: Vec<&str> = texts.iter().map(String::as_str).collect();
    let s = Settings::default();
    for (text, mode) in [
        ("sun", Match::Any),
        ("the sun of été", Match::Any),
        ("lake 3", Match::All),
        ("\"la la\"", Match::Any),
        ("\"of été 6\" river", Match::Any),
        ("nowhere", Match::Any),
        ("nowhere sun", Match::All),
        ("\"sun nowhere\"", Match::Any),
    ] {
        let expected = indexall::rank(
            &all,
            &indexall::Query::parse(text, mode, &s).unwrap(),
            20,
            &s,
        )
        .unwrap();
        let found = scan.search(text, mode, 20).unwrap();
        let got: Vec<(&str, u64)> = found
            .iter()
            .map(|f| (f.passage.text.as_str(), f.score))
            .collect();
        let want: Vec<(&str, u64)> = expected.iter().map(|h| (all[h.passage], h.score)).collect();
        assert_eq!(got, want, "{text}");
    }
    assert_eq!(
        scan.search("sun", Match::Any, 0).err(),
        Some(Error::HitsOutOfRange {
            limit: 100,
            asked: 0
        })
    );
}

#[test]
fn a_writer_too_refuses_a_file_over_its_size_limit() {
    let d = committed(&[page("a", &["one"])]);
    let size = std::fs::metadata(d.join("passages.bin")).unwrap().len() as usize;
    let s = |store_bytes| Settings {
        limits: Limits {
            store_bytes,
            ..Limits::default()
        },
        ..Settings::default()
    };
    assert_eq!(
        Writer::open(&d, &s(size - 1)).err(),
        Some(Error::StoreTooLarge {
            limit: size - 1,
            bytes: size
        })
    );
    assert!(Writer::open(&d, &s(size)).is_ok());
    // The size named is the file's own, not the limit plus one.
    let narrow = Limits {
        store_bytes: size - 20,
        ..Limits::default()
    };
    let over = Some(Error::StoreTooLarge {
        limit: size - 20,
        bytes: size,
    });
    assert_eq!(Scan::open(&d, narrow).err(), over);
    assert_eq!(
        Writer::open(
            &d,
            &Settings {
                limits: narrow,
                ..Settings::default()
            }
        )
        .err(),
        over
    );
}

#[test]
fn a_file_well_formed_and_impossible_is_refused_by_the_reader_and_by_the_writer() {
    let d = committed(&[page("a", &["one"]), page("b", &["two"])]);
    let file = d.join("passages.bin");
    let good = std::fs::read(&file).unwrap();
    let at = |needle: &[u8]| {
        good.windows(needle.len())
            .position(|w| w == needle)
            .unwrap()
    };
    let refused = |change: &dyn Fn(&mut Vec<u8>)| {
        let mut bytes = good.clone();
        change(&mut bytes);
        std::fs::write(&file, bytes).unwrap();
        let scan = matches!(
            Scan::open(&d, Limits::default()).err(),
            Some(Error::Corrupt(_))
        );
        let writer = matches!(
            Writer::open(&d, &Settings::default()).err(),
            Some(Error::Corrupt(_))
        );
        (scan, writer)
    };
    // The second page given the first one's URL: a removal would leave one behind.
    let second_url = at(b"\x01\0\0\0b") + 4;
    assert_eq!(refused(&|b| b[second_url] = b'a'), (true, true));
    // And said for what it is: one message a fault, not two faults in one (#76).
    let twice = Some(Error::Corrupt("a page kept twice"));
    assert_eq!(Scan::open(&d, Limits::default()).err(), twice);
    // A digest that is not hexadecimal.
    let digest = at(b"0123456789abcdef");
    assert_eq!(refused(&|b| b[digest] = b'g'), (true, true));
    // A passage whose offsets do not span its text, and one flagged neither yes nor no.
    let passage = at(b"\x03\0\0\0one") - 17;
    assert_eq!(good[passage + 8..passage + 16], 3_u64.to_le_bytes());
    assert_eq!(refused(&|b| b[passage + 8] = 2), (true, true));
    assert_eq!(refused(&|b| b[passage + 16] = 2), (true, true));
    assert_eq!(refused(&|_| ()), (false, false));
    // A page kept with no passage at all.
    let d = committed(&[page("a", &["one"])]);
    let file = d.join("passages.bin");
    let mut bytes = std::fs::read(&file).unwrap();
    let count = bytes
        .windows(7)
        .position(|w| w == b"\x03\0\0\0one")
        .unwrap()
        - 17
        - 4;
    assert_eq!(bytes[count..count + 4], 1_u32.to_le_bytes());
    bytes.truncate(count);
    bytes.extend(0_u32.to_le_bytes());
    bytes[24..32].copy_from_slice(&0_u64.to_le_bytes());
    std::fs::write(&file, bytes).unwrap();
    // One page against a total of no passage: refused on the counts, before the page is read.
    let counts = Some(Error::Corrupt("more pages than passages"));
    assert_eq!(Scan::open(&d, Limits::default()).err(), counts);
    assert_eq!(Writer::open(&d, &Settings::default()).err(), counts);
}

#[test]
fn a_group_of_passages_over_what_the_file_announces_is_refused_before_it_is_read() {
    let d = committed(&[page("a", &["x", "y"])]);
    let file = d.join("passages.bin");
    let mut bytes = std::fs::read(&file).unwrap();
    // The file says one passage in all, the page says two, and the second is malformed.
    bytes[24..32].copy_from_slice(&1_u64.to_le_bytes());
    let flag = bytes.len() - (4 + 1) - 1;
    assert_eq!(bytes[flag], 0);
    bytes[flag] = 2;
    std::fs::write(&file, bytes).unwrap();
    let limits = Limits {
        passages: 1,
        ..Limits::default()
    };
    let counted = Some(Error::Corrupt(
        "a page holds more passages than the file announces",
    ));
    assert_eq!(Scan::open(&d, limits).err(), counted);
    assert_eq!(
        Writer::open(
            &d,
            &Settings {
                limits,
                ..Settings::default()
            }
        )
        .err(),
        counted
    );
    // What counts is what is left of the total once the pages before are read.
    let d = committed(&[page("a", &["x"]), page("b", &["y", "z"])]);
    let file = d.join("passages.bin");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[24..32].copy_from_slice(&2_u64.to_le_bytes());
    let flag = bytes.len() - (4 + 1) - 1;
    bytes[flag] = 2;
    std::fs::write(&file, bytes).unwrap();
    assert_eq!(Scan::open(&d, Limits::default()).err(), counted);
    // More pages than passages cannot be: every page kept has one at least.
    let d = committed(&[page("a", &["x"]), page("b", &["y"])]);
    let file = d.join("passages.bin");
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[24..32].copy_from_slice(&1_u64.to_le_bytes());
    std::fs::write(&file, bytes).unwrap();
    let pages = Some(Error::Corrupt("more pages than passages"));
    assert_eq!(Scan::open(&d, Limits::default()).err(), pages);
}

#[test]
fn a_store_whose_limit_cannot_hold_an_empty_file_is_refused_at_once() {
    let s = |store_bytes| Settings {
        limits: Limits {
            store_bytes,
            ..Limits::default()
        },
        ..Settings::default()
    };
    for too_small in [0, 31] {
        // A place that does not exist yet: refused before anything is made there.
        let parent = dir();
        let d = parent.join("not made");
        assert_eq!(
            Writer::open(&d, &s(too_small)).err(),
            Some(Error::StoreTooLarge {
                limit: too_small,
                bytes: 32
            })
        );
        assert!(!d.exists());
    }
    let d = dir();
    Writer::open(&d, &s(32)).unwrap().commit().unwrap();
    assert_eq!(std::fs::metadata(d.join("passages.bin")).unwrap().len(), 32);
    assert!(Scan::open(&d, s(32).limits).is_ok() && Writer::open(&d, &s(32)).is_ok());
}

#[test]
fn a_passage_too_long_is_named_by_its_place_in_its_page_whoever_finds_it() {
    let pages = [page("a", &["x", "w"]), page("b", &["y", "longer"])];
    let d = committed(&pages);
    let limits = Limits {
        passage_bytes: 5,
        ..Limits::default()
    };
    let named = Some(Error::PassageTooLong {
        limit: 5,
        bytes: 6,
        passage: 1,
    });
    assert_eq!(Scan::open(&d, limits).err(), named);
    assert_eq!(
        Writer::open(
            &d,
            &Settings {
                limits,
                ..Settings::default()
            }
        )
        .err(),
        named
    );
    let writer_dir = dir();
    let mut w = Writer::open(
        &writer_dir,
        &Settings {
            limits,
            ..Settings::default()
        },
    )
    .unwrap();
    assert_eq!(w.replace(pages[1].clone()).err(), named);
}

#[test]
fn a_search_over_a_query_limit_says_so_before_it_looks_at_the_hits() {
    // docs/SPEC.md, "A query": its limits are checked before anything else.
    let d = committed(&[page("u", &["comet sun"])]);
    let scan = open(&d);
    let long = "comet ".repeat(200);
    let found = scan.search(&long, Match::Any, 0).err();
    assert_eq!(
        found,
        Some(Error::QueryTooLong {
            limit: 1024,
            bytes: 1200
        })
    );
    let many = "a ".repeat(40);
    let found = scan.search(many.trim(), Match::Any, 0).err();
    assert_eq!(
        found,
        Some(Error::TooManyWords {
            limit: 32,
            words: 40
        })
    );
}

#[test]
fn removing_a_page_asks_of_its_address_what_keeping_one_does() {
    // #76: a removal is given an address like any other call, so it is
    // bounded and refused like one, and says so.
    let d = dir();
    let mut w = Writer::open(&d, &Settings::default()).unwrap();
    w.replace(page("a", &["kept"])).unwrap();
    assert_eq!(w.remove(""), Err(Error::InvalidPage("its URL is empty")));
    let long = "u".repeat(Limits::default().url_bytes + 1);
    assert_eq!(
        w.remove(&long),
        Err(Error::UrlTooLong {
            limit: 8192,
            bytes: 8193
        })
    );
    assert_eq!(w.remove("never there"), Ok(()));
    assert_eq!(w.remove("a"), Ok(()));
    w.commit().unwrap();
    assert!(urls(&open(&d)).is_empty());
}

#[test]
fn a_limit_of_zero_that_would_refuse_everything_is_refused_when_the_store_opens() {
    // #76: with `hits: 0` every search failed, "between 1 and 0". The
    // limit is what is wrong, and is named where it is given.
    let d = committed(&[page("u", &["comet sun"])]);
    type Set = fn(&mut Limits);
    let fields: [(&str, Set); 6] = [
        ("hits", |l| l.hits = 0),
        ("query_bytes", |l| l.query_bytes = 0),
        ("query_words", |l| l.query_words = 0),
        ("passage_bytes", |l| l.passage_bytes = 0),
        ("passages", |l| l.passages = 0),
        ("url_bytes", |l| l.url_bytes = 0),
    ];
    for (name, zero) in fields {
        let mut limits = Limits::default();
        zero(&mut limits);
        let wrong = Error::InvalidLimit(name);
        assert_eq!(Scan::open(&d, limits).err(), Some(wrong.clone()), "{name}");
        let settings = Settings {
            limits,
            ..Settings::default()
        };
        assert_eq!(
            Writer::open(&d, &settings).err(),
            Some(wrong.clone()),
            "{name}"
        );
        let said = format!("the limit {name} is zero: nothing would pass it");
        assert_eq!(wrong.to_string(), said);
    }
    // A title may be empty, so its limit may be zero.
    let limits = Limits {
        title_bytes: 0,
        ..Limits::default()
    };
    // The page of this store has a title: it is the title that is refused.
    let refused = Scan::open(&d, limits).err();
    assert!(
        matches!(refused, Some(Error::TitleTooLong { limit: 0, .. })),
        "{refused:?}"
    );
}
