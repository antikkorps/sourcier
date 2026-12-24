use super::*;

const SECTION: &str = "<p>The council keeps a register of wells.</p>";

/// A section that is also on its chapter's page, twice on a notice.
fn repeating() -> Site {
    let home = "<p><a href=/part>Part</a> <a href=/chapter>Chapter</a> <a href=/notice>N</a></p>";
    let pages = [
        ("/", home.to_owned()),
        (
            "/part",
            format!("{SECTION}<p>Wells are counted yearly.</p>"),
        ),
        ("/chapter", SECTION.to_owned()),
        ("/notice", format!("{SECTION}<p>Other.</p>{SECTION}")),
    ];
    Site {
        pages: pages.into(),
        ..Site::default()
    }
}

fn lines(out: &str, key: &str) -> Vec<String> {
    let value = |line: &str| {
        let from = line.find(key).expect(key) + key.len();
        let rest = &line[from..];
        rest[..rest.find([',', '}']).unwrap()].to_owned()
    };
    out.lines().skip(1).map(value).collect()
}

#[test]
fn a_text_comes_once_with_the_count_of_its_other_places() {
    let (dir, mut s) = (store(), repeating());
    let ran = find(
        "find|register wells|--from|https://a.test/|--time|7",
        &dir,
        Some(&mut s),
    );
    assert!(
        ran.out
            .contains(r#""same_text":"one","pages":4,"passages":7,"hits":2}"#),
        "{}",
        ran.out
    );
    assert_eq!(lines(&ran.out, r#""also":"#), ["3", "0"]);
    assert_eq!(
        lines(&ran.out, r#""url":"#),
        [r#""https://a.test/part""#; 2]
    );
    assert_eq!(lines(&ran.out, r#""start":"#), ["0", "39"]);
}

#[test]
fn every_place_comes_when_asked_with_the_same_scores() {
    let (dir, mut s) = (store(), repeating());
    find(
        "find|register|--from|https://a.test/|--time|7",
        &dir,
        Some(&mut s),
    );
    let one = find("find|register wells", &dir, None);
    let all = find("find|register wells|--same-text|all", &dir, None);
    assert!(
        all.out
            .contains(r#""same_text":"all","pages":4,"passages":7,"hits":5}"#)
    );
    assert_eq!(lines(&all.out, r#""also":"#), ["3", "3", "3", "3", "0"]);
    assert_eq!(lines(&all.out, r#""rank":"#), ["1", "2", "3", "4", "5"]);
    let (once, each) = (
        lines(&one.out, r#""score":"#),
        lines(&all.out, r#""score":"#),
    );
    assert_eq!((&once[0], &once[1]), (&each[0], &each[4]));
    assert_eq!(
        each[..4],
        [
            each[0].clone(),
            each[0].clone(),
            each[0].clone(),
            each[0].clone()
        ]
    );
}

#[test]
fn hits_count_texts_so_a_repeated_one_hides_no_other() {
    let (dir, mut s) = (store(), repeating());
    find(
        "find|register|--from|https://a.test/|--time|7",
        &dir,
        Some(&mut s),
    );
    let two = find("find|register wells|--hits|2", &dir, None);
    assert_eq!(lines(&two.out, r#""start":"#), ["0", "39"]);
    let every = find("find|register wells|--hits|2|--same-text|all", &dir, None);
    assert_eq!(lines(&every.out, r#""also":"#), ["3", "3"]);
}
