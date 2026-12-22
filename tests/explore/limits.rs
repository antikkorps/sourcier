use super::*;
#[test]
fn quota_does_not_starve_other_hosts() {
    let mut o = opts();
    o.pages = 2;
    o.per_host = 1;
    let mut s = site();
    let r = explore(&[A, "https://a.test/other", B], 0, o, &mut s, |_| {}).unwrap();
    assert_eq!(r.documents, 2);
    assert_eq!(s.dns, ["a.test", "b.test"]);
}
#[test]
fn redirect_chain() {
    let mut s = site();
    s.add("a.test/", 302, "https://b.test/x");
    s.add("b.test/x", 302, "https://a.test/one");
    let mut o = opts();
    o.per_host = 2;
    o.depth = 0;
    o.scope = Scope::Anywhere;
    let r = explore(
        &[A, "https://a.test/one", "https://b.test/x"],
        0,
        o,
        &mut s,
        |_| {},
    )
    .unwrap();
    assert_eq!((r.attempts, r.documents), (1, 1));
    assert_eq!(s.dns, ["a.test", "b.test"]);
    assert_eq!(s.log.last().unwrap().1, 2000);
}
#[test]
fn host_retired_on_second_request() {
    let mut s = site();
    s.add("a.test/", 429, "");
    let mut o = opts();
    o.pages = 2;
    let r = explore(&[A, "https://a.test/one", B], 0, o, &mut s, |_| {}).unwrap();
    assert_eq!(r.stopped["a.test"], Stop::Status(429));
    assert_eq!(r.documents, 1);
}
#[test]
fn many_links() {
    let mut s = site();
    let body = (0..10000)
        .map(|i| format!("<a href=/{i}>x</a>"))
        .collect::<String>();
    s.add("a.test/", 200, &body);
    let r = s.run(opts());
    assert_eq!((r.attempts, r.overflow, r.pending), (10, 9900, 91));
}
#[test]
fn calendar() {
    let mut s = site();
    for i in 0..20 {
        s.add(
            &format!("a.test/{i}"),
            200,
            &format!("<a href=/{}>next</a>", i + 1),
        );
    }
    let r = explore(&["https://a.test/0"], 0, opts(), &mut s, |_| {}).unwrap();
    assert_eq!((r.documents, r.pending, r.end), (10, 1, End::Pages));
}
#[test]
fn marked() {
    let mut s = site();
    let mut o = opts();
    o.follow_marked = true;
    s.run(o);
    assert!(s.log.iter().any(|(p, _)| p == "a.test/skip"));
}
#[test]
fn default_hosts_follow_admitted_seeds() {
    let mut o = opts();
    o.pages = 2;
    o.pending = 2;
    let r = explore(&[A, A, B], 0, o, &mut site(), |_| {}).unwrap();
    assert_eq!(r.documents, 2);
}
