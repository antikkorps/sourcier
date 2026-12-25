//! The passages that only name their page (rule A of #65), case by case.

use super::labels::marked;
use super::scan::index;
use super::{Page, Passage};
use crate::Accents;

fn page(url: &str, title: &str, texts: &[&str]) -> Page {
    let passage = |text: &&str| Passage {
        text: text.to_string(),
        start: 0,
        end: 0,
        preformatted: text.starts_with("    "),
    };
    Page {
        url: url.into(),
        title: title.into(),
        retrieved_at: 0,
        page_sha256: "0".repeat(64),
        passages: texts.iter().map(passage).collect(),
    }
}

/// The texts marked, in reading order.
fn names(pages: &[Page]) -> Vec<&str> {
    let index = index(pages, Accents::Fold).unwrap();
    let found = marked(pages, &index.read, |text| index.numbers(text), &index.same);
    let texts = pages
        .iter()
        .flat_map(|p| &p.passages)
        .map(|p| p.text.as_str());
    texts
        .zip(found)
        .filter(|(_, m)| *m)
        .map(|(t, _)| t)
        .collect()
}

const AMBER: &str = "https://stones.example/amber";
const INDIGO: &str = "https://stones.example/indigo";

#[test]
fn a_label_standing_alone_is_marked_and_a_sentence_about_it_is_not() {
    let pages = [page(
        AMBER,
        "Amber | Stones",
        &["Amber", "Amber melts at low heat."],
    )];
    assert_eq!(names(&pages), ["Amber"]);
}

#[test]
fn a_notice_around_two_labels_of_a_site_is_marked_on_both_pages() {
    let pages = [
        page(
            AMBER,
            "Amber",
            &["Amber", "Watch Amber", "Amber melts at low heat."],
        ),
        page(
            INDIGO,
            "Indigo",
            &["Indigo", "Watch Indigo", "Indigo dyes cloth."],
        ),
    ];
    assert_eq!(
        names(&pages),
        ["Amber", "Watch Amber", "Indigo", "Watch Indigo"]
    );
}

#[test]
fn the_same_label_twice_proves_nothing_nor_does_another_site() {
    // A mirror repeats a page: one label, however many pages.
    let mirror = [
        page(AMBER, "Amber", &["Amber", "Watch Amber"]),
        page(
            "https://stones.example/amber?view=plain",
            "Amber",
            &["Amber", "Watch Amber"],
        ),
    ];
    assert_eq!(names(&mirror), ["Amber", "Amber"]);
    let elsewhere = [
        page(AMBER, "Amber", &["Amber", "Watch Amber"]),
        page(
            "https://dyes.example/indigo",
            "Indigo",
            &["Indigo", "Watch Indigo"],
        ),
    ];
    assert_eq!(names(&elsewhere), ["Amber", "Indigo"]);
}

#[test]
fn a_site_is_its_scheme_host_and_port_whatever_the_port_s_writing() {
    let pages = [
        page(
            "HTTPS://Stones.Example:443/amber",
            "Amber",
            &["Amber", "Watch Amber"],
        ),
        page(
            "https://user@stones.example/indigo#top",
            "Indigo",
            &["Indigo", "Watch Indigo"],
        ),
        page(
            "http://stones.example/jade",
            "Jade",
            &["Jade", "Watch Jade"],
        ),
        page(
            "https://stones.example:8443/opal",
            "Opal",
            &["Opal", "Watch Opal"],
        ),
    ];
    let expected = [
        "Amber",
        "Watch Amber",
        "Indigo",
        "Watch Indigo",
        "Jade",
        "Opal",
    ];
    assert_eq!(names(&pages), expected);
}

#[test]
fn the_label_is_the_longest_passage_that_starts_the_title() {
    let pages = [page(
        AMBER,
        "Blue iris | Garden",
        &["Blue", "Blue iris", "Iris", "Garden"],
    )];
    assert_eq!(names(&pages), ["Blue iris"]);
    let by_words = [page(AMBER, "Bleu d'été", &["BLEU D’ETE."])];
    assert_eq!(names(&by_words), ["BLEU D’ETE."]);
}

#[test]
fn a_page_with_no_passage_starting_its_title_marks_nothing() {
    let pages = [
        page(AMBER, "Stones: Amber", &["Amber", "Watch Amber"]),
        page(INDIGO, "Indigo", &["Indigo", "Watch Indigo"]),
    ];
    assert_eq!(names(&pages), ["Indigo"]);
}

#[test]
fn a_label_said_twice_in_a_passage_or_in_preformatted_text_is_left() {
    let pages = [
        page(
            AMBER,
            "Amber",
            &["Amber", "Amber or amber", "    Watch Amber"],
        ),
        page(
            INDIGO,
            "Indigo",
            &["Indigo", "Indigo or indigo", "    Watch Indigo"],
        ),
    ];
    assert_eq!(names(&pages), ["Amber", "Indigo"]);
    let only_code = [page(AMBER, "    Amber", &["    Amber"])];
    assert_eq!(names(&only_code), [] as [&str; 0]);
}

#[test]
fn a_file_has_no_site_and_its_copy_of_a_text_protects_every_copy() {
    let file = [
        page(AMBER, "Amber", &["Amber", "Watch Amber"]),
        page(INDIGO, "Indigo", &["Indigo", "Watch Indigo"]),
        page("file:laws/notes.txt", "Indigo", &["Indigo", "Watch Amber"]),
    ];
    assert_eq!(names(&file), ["Amber", "Watch Indigo"]);
}

#[test]
fn a_text_is_marked_only_when_each_of_its_copies_is() {
    // "Amber" is the label of one page and a sentence of another.
    let pages = [
        page(AMBER, "Amber", &["Amber", "Watch Amber"]),
        page(INDIGO, "Indigo", &["Indigo", "Watch Indigo", "Amber"]),
    ];
    assert_eq!(names(&pages), ["Watch Amber", "Indigo", "Watch Indigo"]);
}
