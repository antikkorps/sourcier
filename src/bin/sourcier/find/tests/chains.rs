//! Every address a reading goes through on its way to a page stops holding
//! a page of its own, not only the first and the last.
use super::stale::{reread_from, urls, with};
use super::*;

const OLD: &str = "<p>The old village hall was founded late.</p>";

/// `/brask` now leads to `/hall`, kept by the first reading, which leads on.
fn through_hall(s: &mut Site, end: &str) {
    s.pages.insert("/", HOME.into());
    s.pages.insert("/brask", "->/hall".into());
    s.pages.insert("/hall", "->/end".into());
    s.pages.insert("/end", end.into());
}

#[test]
fn the_middle_of_a_chain_goes_out_with_its_ends() {
    let (_, ran) = reread_from(with("/hall", OLD), |s| {
        through_hall(s, "<p>A new village.</p>")
    });
    assert_eq!(
        urls(&ran),
        ["https://a.test/end", "https://a.test/varnelle"]
    );
    assert!(ran.out.contains(r#""pages":3,"#), "{}", ran.out);
}

#[test]
fn under_search_no_a_chain_leaves_nothing_behind() {
    let (_, ran) = reread_from(with("/hall", OLD), |s| {
        through_hall(s, "<p>A new village.</p>");
        s.robots = "Content-Signal: search=no";
    });
    assert!(
        ran.out.contains(r#""pages":0,"passages":0,"hits":0}"#),
        "{}",
        ran.out
    );
}

#[test]
fn a_chain_that_ends_on_a_copy_or_on_a_page_that_is_gone_goes_out_whole() {
    for end in [VARNELLE, "!404", "!410"] {
        let (_, ran) = reread_from(with("/hall", OLD), |s| through_hall(s, end));
        assert_eq!(urls(&ran), ["https://a.test/varnelle"], "{end}");
        assert!(ran.out.contains(r#""pages":2,"#), "{end} {}", ran.out);
    }
}

#[test]
fn a_chain_that_only_failed_keeps_what_was_there() {
    let (_, ran) = reread_from(with("/hall", OLD), |s| through_hall(s, "!500"));
    assert!(ran.out.contains(r#""pages":4,"#), "{}", ran.out);
}

#[test]
fn an_address_that_now_leads_to_a_page_already_read_goes_out() {
    let (_, ran) = reread_from(with("/hall", OLD), |s| {
        s.pages.insert("/hall", "->/varnelle".into());
    });
    assert!(ran.err.contains("(1 failed, 0 repeated)"), "{}", ran.err);
    assert_eq!(
        urls(&ran),
        ["https://a.test/brask", "https://a.test/varnelle"]
    );
    assert!(ran.out.contains(r#""pages":3,"#), "{}", ran.out);
}
