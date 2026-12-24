fn check_limits(input: &str, expected: [usize; 10], allowed: &[(&str, u16)]) {
    let crate::Args::Fetch {
        limits: l,
        timeout,
        time,
        ..
    } = crate::args::parse(input.split_whitespace().map(Into::into)).unwrap()
    else {
        panic!()
    };
    let e = l.extract;
    assert_eq!(
        [
            e.page,
            e.url,
            e.passage,
            e.depth,
            e.attributes,
            l.redirects,
            l.robots,
            l.addresses,
            l.headers,
            timeout.as_secs() as usize
        ],
        expected
    );
    assert_eq!(
        l.allowed
            .iter()
            .map(|(s, p)| (s.as_str(), *p))
            .collect::<Vec<_>>(),
        allowed
    );
    assert_eq!(time, None);
}

#[test]
fn options() {
    check_limits(
        "fetch u",
        [4194304, 8192, 240, 128, 512, 5, 512000, 64, 65536, 15],
        &[("https", 443)],
    );
    check_limits(
        "fetch --page-bytes 1 --url-bytes 2 --passage-bytes 4 --depth 5 --tag-attributes 6 \
 --redirects 0 --robots-bytes 512001 --addresses 7 --header-bytes 8 --timeout-seconds 9 \
 --allowed https:443,http:8080 -- u",
        [1, 2, 4, 5, 6, 0, 512001, 7, 8, 9],
        &[("https", 443), ("http", 8080)],
    );
}

#[test]
fn invalid_options() {
    for input in [
        "fetch u --allowed http:65536",
        "fetch u --allowed ftp:80",
        "fetch u --time 9223372036854775808",
        "fetch u --addresses 0",
        "fetch u --passage-bytes 3",
        "fetch u --depth 9999999999999999999999",
        "fetch u --timeout-seconds 0",
        "extract f --time 0",
        "extract f --url u",
        "extract f --url u --time 0 --redirects 1",
        "fetch u --bogus 2",
        "fetch u another",
        "fetch u --allowed http:80,",
        "fetch u --time --depth 1",
    ] {
        assert!(
            crate::args::parse(input.split_whitespace().map(Into::into)).is_err(),
            "{input}"
        );
    }
}
