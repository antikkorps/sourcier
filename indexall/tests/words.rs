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
    // Outside the letters a to z nothing is folded: the mark stays, after a
    // Greek letter as after a Latin one the table does not hold.
    assert_eq!(fold("α\u{301}β"), ["α\u{301}β"]);
    assert_eq!(fold("\u{1EA1}\u{301}"), ["\u{1EA1}\u{301}"]);
    // A mark with nothing before it starts no word.
    assert_eq!(fold("\u{301} a"), ["a"]);
}

#[test]
fn each_letter_of_the_folded_range_reads_as_the_chart_says() {
    // Written from the Unicode chart, apart from the table in the code.
    let expected = [
        ("ÀÁÂÃÄÅ", "a"),
        ("Æ", "ae"),
        ("Ç", "c"),
        ("ÈÉÊË", "e"),
        ("ÌÍÎÏ", "i"),
        ("Ð", "d"),
        ("Ñ", "n"),
        ("ÒÓÔÕÖ", "o"),
        ("Ø", "o"),
        ("ÙÚÛÜ", "u"),
        ("Ý", "y"),
        ("Þ", "th"),
        ("ß", "ss"),
        ("àáâãäå", "a"),
        ("æ", "ae"),
        ("ç", "c"),
        ("èéêë", "e"),
        ("ìíîï", "i"),
        ("ð", "d"),
        ("ñ", "n"),
        ("òóôõö", "o"),
        ("ø", "o"),
        ("ùúûü", "u"),
        ("ý", "y"),
        ("þ", "th"),
        ("ÿ", "y"),
        ("ĀāĂăĄą", "a"),
        ("ĆćĈĉĊċČč", "c"),
        ("ĎďĐđ", "d"),
        ("ĒēĔĕĖėĘęĚě", "e"),
        ("ĜĝĞğĠġĢģ", "g"),
        ("ĤĥĦħ", "h"),
        ("ĨĩĪīĬĭĮįİı", "i"),
        ("Ĳĳ", "ij"),
        ("Ĵĵ", "j"),
        ("Ķķĸ", "k"),
        ("ĹĺĻļĽľĿŀŁł", "l"),
        ("ŃńŅņŇňŉ", "n"),
        ("Ŋŋ", "ng"),
        ("ŌōŎŏŐő", "o"),
        ("Œœ", "oe"),
        ("ŔŕŖŗŘř", "r"),
        ("ŚśŜŝŞşŠš", "s"),
        ("ŢţŤťŦŧ", "t"),
        ("ŨũŪūŬŭŮůŰűŲų", "u"),
        ("Ŵŵ", "w"),
        ("Ŷŷ", "y"),
        ("Ÿ", "y"),
        ("ŹźŻżŽž", "z"),
        ("ſ", "s"),
    ];
    let mut next = 0x00C0_u32;
    for (letters, read) in expected {
        for c in letters.chars() {
            // Every letter of the range is listed, in order: none is skipped.
            while !char::from_u32(next).unwrap().is_alphabetic() {
                next += 1;
            }
            assert_eq!(c as u32, next, "{c} is out of place");
            assert_eq!(fold(&c.to_string()), [read], "U+{next:04X} {c}");
            next += 1;
        }
    }
    assert_eq!(next, 0x0180);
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
