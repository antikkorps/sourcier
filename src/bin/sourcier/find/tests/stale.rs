//! What a site no longer serves at an address must not stay in the store
//! under it: a passage returned names a page where it can still be read.
use super::*;

/// The store after a first reading of the site, then a second of `later`.
pub fn reread(change: impl FnOnce(&mut Site)) -> (PathBuf, Ran) {
    reread_from(site(), change)
}

pub fn reread_from(mut first: Site, change: impl FnOnce(&mut Site)) -> (PathBuf, Ran) {
    let dir = store();
    let mut later = Site {
        pages: first.pages.clone(),
        ..Site::default()
    };
    find(READ, &dir, Some(&mut first));
    change(&mut later);
    let ran = find(
        "find|founded village|--from|https://a.test/|--time|9",
        &dir,
        Some(&mut later),
    );
    (dir, ran)
}

/// The site with one page more, linked from its home after the others.
pub fn with(path: &'static str, body: &str) -> Site {
    let mut s = site();
    let home = format!("{HOME}<p><a href={path}>more</a></p>");
    s.pages.insert("/", home);
    s.pages.insert(path, body.into());
    s
}

pub fn urls(ran: &Ran) -> Vec<&str> {
    let url = |line: &'static str| line.split(r#""url":""#).nth(1)?.split('"').next();
    let lines = ran
        .out
        .lines()
        .map(|l| -> &'static str { l.to_owned().leak() });
    lines.filter_map(url).collect()
}

#[test]
fn a_page_that_became_a_copy_of_another_goes_out() {
    let (_, ran) = reread(|s| {
        s.pages.insert("/brask", VARNELLE.into());
    });
    assert!(
        ran.out.contains(r#""pages":2,"passages":4,"hits":1}"#),
        "{}",
        ran.out
    );
    assert_eq!(urls(&ran), ["https://a.test/varnelle"]);
}

#[test]
fn a_page_that_moved_is_kept_under_its_new_address_only() {
    let (_, ran) = reread(|s| {
        s.pages.insert("/varnelle", "->/v2".into());
        s.pages.insert("/v2", VARNELLE.into());
    });
    assert!(
        ran.out.contains(r#""pages":3,"passages":5,"hits":2}"#),
        "{}",
        ran.out
    );
    assert_eq!(urls(&ran), ["https://a.test/brask", "https://a.test/v2"]);
}

#[test]
fn an_address_that_leads_to_a_page_already_read_does_not_take_it_out() {
    let (_, ran) = reread(|s| {
        let home = HOME.replace(
            "<p><a href=/brask>",
            "<p><a href=/alias>again</a></p><p><a href=/brask>",
        );
        s.pages.insert("/", home);
        s.pages.insert("/alias", "->/varnelle".into());
    });
    // The second way in is refused as already tried: nothing to drop for it.
    assert!(
        ran.err.contains("(1 failed, 0 repeated, 0 without text)"),
        "{}",
        ran.err
    );
    assert_eq!(
        urls(&ran),
        ["https://a.test/brask", "https://a.test/varnelle"]
    );
}

#[test]
fn a_page_the_site_says_is_gone_goes_out() {
    for gone in ["!404", "!410"] {
        let (_, ran) = reread(|s| {
            s.pages.insert("/varnelle", gone.into());
        });
        assert!(
            ran.out.contains(r#""pages":2,"passages":4,"hits":1}"#),
            "{gone} {}",
            ran.out
        );
        assert_eq!(urls(&ran), ["https://a.test/brask"]);
    }
}

#[test]
fn a_page_that_only_failed_stays() {
    for failed in ["!500", "!403"] {
        let (_, ran) = reread(|s| {
            s.pages.insert("/varnelle", failed.into());
        });
        assert!(
            ran.err.contains("(1 failed, 0 repeated, 0 without text)"),
            "{}",
            ran.err
        );
        assert!(
            ran.out.contains(r#""pages":3,"passages":5,"hits":2}"#),
            "{failed} {}",
            ran.out
        );
    }
}

#[test]
fn a_page_that_moved_onto_a_copy_goes_out_under_both_addresses() {
    let old = "<p>The old village hall was founded late.</p>";
    let (_, ran) = reread_from(with("/hall", old), |s| {
        s.pages.insert("/brask", "->/hall".into());
        s.pages.insert("/hall", VARNELLE.into());
    });
    assert!(
        ran.err.contains("(0 failed, 1 repeated, 0 without text)"),
        "{}",
        ran.err
    );
    assert_eq!(urls(&ran), ["https://a.test/varnelle"]);
}

#[test]
fn a_page_that_moved_to_one_that_is_gone_goes_out_under_both_addresses() {
    let old = "<p>The old village hall was founded late.</p>";
    let (_, ran) = reread_from(with("/hall", old), |s| {
        s.pages.insert("/brask", "->/hall".into());
        s.pages.insert("/hall", "!410".into());
        s.pages.insert("/", HOME.into());
    });
    assert_eq!(urls(&ran), ["https://a.test/varnelle"]);
}

#[test]
fn a_page_that_moved_under_search_no_leaves_nothing_behind() {
    let (_, ran) = reread(|s| {
        s.pages.insert("/varnelle", "->/v2".into());
        s.pages.insert("/v2", VARNELLE.into());
        s.robots = "Content-Signal: search=no";
    });
    assert!(
        ran.out.contains(r#""pages":0,"passages":0,"hits":0}"#),
        "{}",
        ran.out
    );
}

#[test]
fn a_copy_under_search_no_goes_out_too() {
    let (_, ran) = reread(|s| {
        s.pages.insert("/brask", VARNELLE.into());
        s.robots = "Content-Signal: search=no";
    });
    assert!(
        ran.out.contains(r#""pages":0,"passages":0,"hits":0}"#),
        "{}",
        ran.out
    );
}
