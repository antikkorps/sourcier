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
#[test]
fn cycles_and_gzip() {
    for xml in [
        "<sitemapindex><sitemap><loc>https://a.test/m.xml</loc></sitemap></sitemapindex>",
        "<urlset/>",
    ] {
        let (_, r) = run(xml);
        assert_eq!((r.maps, r.maps_skipped), (1, 1));
    }
    let mut s = site();
    s.add(ROB, 200, "Sitemap: https://a.test/m.xml");
    s.add("a.test/m.xml", 200, "<urlset/>");
    let mut o = opts();
    o.sitemaps = Some(SitemapLimits {
        files: 2,
        bytes: 1024,
        entries: 1,
    });
    let file = s.routes.get_mut("a.test/m.xml").unwrap();
    file.headers
        .push(("Content-Encoding".into(), b"gzip".to_vec()));
    assert_eq!(s.run(o.clone()).maps_skipped, 1);
    let file = s.routes.get_mut("a.test/m.xml").unwrap();
    file.headers.pop();
    file.cut = true;
    assert_eq!(s.run(o).maps_skipped, 1);
}
#[test]
fn maps() {
    let mut s = site();
    s.add(ROB, 200, "Sitemap: https://a.test/i.xml");
    s.add(
        "a.test/i.xml",
        200,
        "<sitemapindex><sitemap><loc>https://a.test/m.xml</loc></sitemap></sitemapindex>",
    );
    s.add("a.test/m.xml",200,"<urlset xmlns='http://www.sitemaps.org/schemas/sitemap/0.9'><url><loc>https://a.test/p?a&amp;b</loc></url></urlset>");
    let mut o = opts();
    o.sitemaps = Some(SitemapLimits {
        files: 3,
        bytes: 1024,
        entries: 4,
    });
    let r = s.run(o);
    assert_eq!(r.maps, 2);
    assert_eq!(
        s.log
            .iter()
            .skip(1)
            .step_by(2)
            .map(|p| p.0.as_str())
            .collect::<Vec<_>>(),
        [
            "a.test/",
            "a.test/i.xml",
            "a.test/m.xml",
            "a.test/one",
            "a.test/two",
            "a.test/p?a&b",
            "a.test/three"
        ]
    );
}
