use indexall::{Accents, words};

fn fold(text: &str) -> Vec<String> {
    words(text, Accents::Fold)
}
fn keep(text: &str) -> Vec<String> {
    words(text, Accents::Keep)
}

#[test]
fn letters_and_digits_make_words_and_everything_else_parts_them() {
    assert_eq!(
        fold("B2B alpha-42, 3.14 snake_case"),
        ["b2b", "alpha", "42", "3", "14", "snake", "case"]
    );
    assert_eq!(
        fold("L'été l\u{2019}hiver O'Neil?"),
        ["l", "ete", "l", "hiver", "o", "neil"]
    );
    assert_eq!(fold("  \t\n"), Vec::<String>::new());
    assert_eq!(fold("x² ΑΘΉΝΑ Москва"), ["x²", "αθήνα", "москва"]);
}

#[test]
fn a_script_without_spaces_gives_one_word_per_run() {
    assert_eq!(fold("東京大学 中文没有空格"), ["東京大学", "中文没有空格"]);
}

#[test]
fn folding_reads_a_latin_letter_with_its_accent_as_the_letter() {
    assert_eq!(
        fold("CAFÉ café cafe ÉTAT État"),
        ["cafe", "cafe", "cafe", "etat", "etat"]
    );
    assert_eq!(
        fold("Œuvre æther Straße Ørsted Łódź đak"),
        ["oeuvre", "aether", "strasse", "orsted", "lodz", "dak"]
    );
    assert_eq!(keep("CAFÉ Œuvre Straße"), ["café", "œuvre", "straße"]);
}

#[test]
fn a_combining_mark_stays_in_its_word_and_is_dropped_when_folding_latin() {
    let decomposed = "e\u{301}te\u{301} cafe\u{301}";
    assert_eq!(fold(decomposed), ["ete", "cafe"]);
    assert_eq!(keep(decomposed), ["e\u{301}te\u{301}", "cafe\u{301}"]);
    // Outside Latin nothing is folded: the mark stays.
    assert_eq!(fold("α\u{301}β"), ["α\u{301}β"]);
    // A mark with nothing before it starts no word.
    assert_eq!(fold("\u{301} a"), ["a"]);
}

#[test]
fn the_whole_folded_range_reads_as_ascii_letters() {
    for code in 0x00C0..=0x017F_u32 {
        let c = char::from_u32(code).unwrap();
        if !c.is_alphabetic() {
            continue; // the multiplication and division signs
        }
        let read = fold(&c.to_string()).concat();
        assert!(
            !read.is_empty() && read.bytes().all(|b| b.is_ascii_lowercase()),
            "U+{code:04X} {c} read as {read:?}"
        );
    }
}

#[test]
fn lower_case_uses_the_full_mapping() {
    assert_eq!(keep("İ"), ["i\u{307}"]);
    assert_eq!(fold("İstanbul"), ["istanbul"]);
}

#[test]
fn the_unicode_version_is_the_one_the_rules_name() {
    assert_eq!(char::UNICODE_VERSION, (17, 0, 0));
}
