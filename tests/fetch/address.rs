use super::*;
const LOCAL: &[&str] = &[
    "2130706433",
    "0x7f000001",
    "017700000001",
    "127.0.1",
    "127。0。0。1",
    "[::ffff:127.0.0.1]",
    "[::127.0.0.1]",
    "0x7f.1",
    "127.1",
    "0177.0.1",
    "%31%32%37.1",
    "127.0.0.1.",
    "[::1]",
    "[::ffff:7f00:1]",
    "[64:ff9b::a00:1]",
    "[2002:c0a8:101::]",
    "[fc00::]",
    "[fe80::1]",
    "[2001:db8::1]",
    "[3fff:fff::]",
    "[2001:1::1]",
    "[ff02::1]",
    "[::]",
    "[64:ff9b:1::1]",
    "0",
    "10.255.255.255",
    "100.127.255.255",
    "169.254.1.1",
    "172.31.255.255",
    "192.0.0.9",
    "192.0.2.1",
    "192.88.99.1",
    "192.168.1.1",
    "198.19.255.255",
    "198.51.100.1",
    "203.0.113.1",
    "224.0.0.0",
    "255.255.255.255",
];
#[test]
fn addresses() {
    let mut f = Fake::default();
    for h in LOCAL {
        assert_eq!(
            reason(&format!("https://{h}"), &limits(), &mut f),
            NonPublic,
            "{h}"
        );
    }
    assert!(f.calls.is_empty());
    for h in [
        "8.8.8.8",
        "[2606:4700::1]",
        "[64:ff9b::808:808]",
        "[2002:808:808::]",
        "[::ffff:808:808]",
    ] {
        let mut f = fake(vec![reply(404), html()]);
        fetch(&format!("https://{h}"), 1, &limits(), &mut f).unwrap();
        assert_eq!(f.calls.len(), 2);
    }
}
#[test]
fn answers() {
    let mut f = Fake::default();
    let a = "1.1.1.1".parse().unwrap();
    let b = "::1".parse().unwrap();
    for (v, e) in [
        (vec![a, b], NonPublic),
        (vec![b, a], NonPublic),
        (vec![], Empty),
        (vec![a; 65], TooMany),
    ] {
        f.answers = Some(v);
        assert_eq!(reason(URL, &limits(), &mut f), e);
    }
    assert!(f.gets.is_empty());
}

#[test]
fn boundaries() {
    for (start, bits) in [
        ("0.0.0.0", 8),
        ("10.0.0.0", 8),
        ("100.64.0.0", 10),
        ("127.0.0.0", 8),
        ("169.254.0.0", 16),
        ("172.16.0.0", 12),
        ("192.0.0.0", 24),
        ("192.0.2.0", 24),
        ("192.88.99.0", 24),
        ("192.168.0.0", 16),
        ("198.18.0.0", 15),
        ("198.51.100.0", 24),
        ("203.0.113.0", 24),
        ("224.0.0.0", 3),
    ] {
        let lo = start.parse::<std::net::Ipv4Addr>().unwrap().to_bits();
        let hi = lo | (u32::MAX >> bits);
        for addr in [lo, hi, lo.wrapping_sub(1), hi.wrapping_add(1)] {
            let url = format!("https://{}", std::net::Ipv4Addr::from_bits(addr));
            let mut f = fake(vec![reply(404), html()]);
            let ok = fetch(&url, 0, &limits(), &mut f).is_ok();
            assert_eq!(
                ok,
                addr != 0 && addr != u32::MAX && !(lo..=hi).contains(&addr),
                "{url}"
            );
        }
    }
}
