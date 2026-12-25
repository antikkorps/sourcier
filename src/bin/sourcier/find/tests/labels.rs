use super::*;

/// Two pages of a site, each under its name, with a notice around it and a
/// long line that sets the mean length of a passage.
fn named() -> Site {
    let long = "<p>The collection is open every day but the first Monday of a month.</p>";
    let page = |name: &str, says: &str| {
        format!(
            "<title>{name} | Stones</title><h1>{name}</h1><p>Watch {name}</p><p>{says}</p>{long}"
        )
    };
    // The links do not say the names: a line of a contents page names no
    // page of its own and is not what this rule demotes.
    let home = "<p><a href=/amber>First</a> <a href=/indigo>Second</a></p>".to_owned();
    let pages = [
        ("/", home),
        ("/amber", page("Amber", "Amber melts.")),
        ("/indigo", page("Indigo", "Indigo dyes.")),
    ];
    Site {
        pages: pages.into(),
        ..Site::default()
    }
}

fn first(out: &str) -> String {
    let line = out.lines().nth(1).expect("a hit");
    let from = line.find(r#""text":""#).expect("a text") + 8;
    line[from..from + line[from..].find('"').unwrap()].to_owned()
}

#[test]
fn asked_to_a_search_puts_the_sentence_before_the_page_s_name() {
    let (dir, mut s) = (store(), named());
    let read = find(
        "find|amber|--from|https://a.test/|--time|7",
        &dir,
        Some(&mut s),
    );
    assert_eq!(first(&read.out), "Amber");
    let kept = find("find|amber|--labels|keep", &dir, None);
    assert_eq!(kept.out, find("find|amber", &dir, None).out);
    let demoted = find("find|amber|--labels|demote", &dir, None);
    assert_eq!(first(&demoted.out), "Amber melts.");
    assert_eq!(demoted.out.lines().count(), kept.out.lines().count());
}
