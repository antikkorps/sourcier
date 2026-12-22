use super::*;
fn run(xml: &str) -> (Site, Report) {
    let mut s = site();
    s.add(
        ROB,
        200,
        "Sitemap: https://a.test/m.xml\nSitemap: https://b.test/x.xml",
    );
    s.add("a.test/m.xml", 200, xml);
    let mut o = opts();
    o.sitemaps = Some(SitemapLimits {
        files: 2,
        bytes: 1024,
        entries: 1,
    });
    let r = s.run(o);
    (s, r)
}
#[test]
fn hostile() {
    for x in [
        "<!DOCTYPE urlset>",
        "<urlset><url><loc>&custom;</loc></url>",
        "<urlset><url></x>",
        "<urlset></urlset>",
        "<urlset><!----->",
    ] {
        let (s, r) = run(&format!(
            "{x}<url><loc>https://a.test/bad</loc></url></urlset>"
        ));
        assert_eq!(r.maps_skipped, 2);
        assert!(!s.log.iter().any(|(p, _)| p.contains("bad")));
    }
}
#[test]
fn cap() {
    let (s, r) = run(
        "<?xml version='1.0'?><urlset><!--ignore--><url><loc><![CDATA[https://a.test/x]]>&#49;</loc></url><url><loc>https://a.test/y</loc></url></urlset>",
    );
    assert_eq!(r.entries_skipped, 1);
    assert!(s.log.iter().any(|(p, _)| p == "a.test/x1"));
    assert!(!s.log.iter().any(|(p, _)| p == "a.test/y"));
}
