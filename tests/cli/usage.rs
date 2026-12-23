use super::{failure, run};

fn check(cases: &[(&str, &str)]) {
    for (input, message) in cases {
        let out = run(&input.split_whitespace().collect::<Vec<_>>());
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            format!("sourcier: {message}.\n"),
            "{input}"
        );
        failure(out, 2);
    }
}

#[test]
fn numeric_bounds() {
    let passage = format!(
        "--passage-bytes must be an integer from 4 to {}",
        usize::MAX
    );
    let timeout = format!(
        "--timeout-seconds must be an integer from 1 to {}",
        usize::MAX
    );
    let robots = format!(
        "--robots-bytes must be an integer from 512000 to {}",
        usize::MAX
    );
    let time = format!(
        "--time must be an integer from {} to {}",
        i64::MIN,
        i64::MAX
    );
    check(&[
        ("fetch u --passage-bytes 3", passage.as_str()),
        ("fetch u --timeout-seconds 0", timeout.as_str()),
        ("fetch u --robots-bytes bad", robots.as_str()),
        ("fetch u --time 9223372036854775808", time.as_str()),
    ]);
}

#[test]
fn usage_messages() {
    check(&[
        ("fetch u --time 0 --time 1", "--time was given twice"),
        ("fetch u --depth", "--depth needs a value"),
        ("fetch u --time --depth 2", "--time needs a value"),
        ("fetch u --bogus", "unknown option --bogus"),
        ("fetch u --bad\x1b", r"unknown option --bad\u{1b}"),
        ("fetch u --kind html", "--kind is only valid for extract"),
        (
            "extract f --time 0 --url u --kind xml",
            "--kind must be html or text",
        ),
        (
            "fetch u --allowed http:0",
            "--allowed needs comma-separated http or https pairs with ports from 1 to 65535 (for example https:443)",
        ),
        ("extract f --time 0", "extract requires --url"),
        ("extract f --url u", "extract requires --time"),
        ("fetch", "fetch requires a URL"),
        ("extract", "extract requires a file"),
        ("fetch u v", "fetch accepts only one URL"),
        ("other", "expected the command fetch, extract or find"),
    ]);
}

#[test]
fn link_options() {
    let range = format!("--links must be an integer from 1 to {}", usize::MAX);
    check(&[
        ("fetch u --links 0", &range),
        (
            "extract file --links 1 --links 1",
            "--links was given twice",
        ),
    ]);
}
