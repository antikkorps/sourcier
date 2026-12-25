use super::*;

fn parsed(words: &str) -> Result<crate::find::Find, String> {
    match command(words.split_whitespace().map(Into::into)) {
        Ok(Command::Find(f)) => Ok(*f),
        Ok(Command::Page(_)) => panic!("{words}"),
        Err(message) => Err(message),
    }
}

#[test]
fn options_and_their_defaults() {
    let f = parsed("find q --store d").unwrap();
    assert_eq!(
        (f.query.as_str(), f.store.to_str(), f.from),
        ("q", Some("d"), None)
    );
    assert_eq!(
        (f.pages, f.hits, f.mode, f.time),
        (20, 10, indexall::Match::Any, None)
    );
    assert_eq!((f.budget.as_secs(), f.timeout.as_secs()), (120, 15));
    assert_eq!((f.limits.extract.passage, f.limits.redirects), (240, 5));
    let f = parsed(
        "find --store d --from u --pages 3 --hits 100 --match all --time -2 \
         --budget-seconds 9 --timeout-seconds 4 --passage-bytes 50 --redirects 0 q",
    )
    .unwrap();
    assert_eq!((f.from.as_deref(), f.pages, f.hits), (Some("u"), 3, 100));
    assert_eq!((f.mode, f.time), (indexall::Match::All, Some(-2)));
    assert_eq!((f.budget.as_secs(), f.timeout.as_secs()), (9, 4));
    assert_eq!((f.limits.extract.passage, f.limits.redirects), (50, 0));
}

#[test]
fn usage_errors() {
    let big = usize::MAX;
    for (input, message) in [
        ("find --store d", "find requires a query".to_owned()),
        ("find q", "find requires --store".into()),
        ("find q r --store d", "find accepts only one query".into()),
        (
            "find q --store d --hits 0",
            format!("--hits must be an integer from 1 to {big}"),
        ),
        (
            "find q --store d --hits 101",
            "--hits must be an integer from 1 to 100".into(),
        ),
        (
            "find q --store d --pages 0",
            format!("--pages must be an integer from 1 to {big}"),
        ),
        (
            "find q --store d --budget-seconds 0",
            format!("--budget-seconds must be an integer from 1 to {big}"),
        ),
        (
            "find q --store d --match some",
            "--match must be any or all".into(),
        ),
        (
            "find q --store d --url u",
            "--url is only valid for extract".into(),
        ),
        ("fetch u --store d", "--store is only valid for find".into()),
        ("extract f --hits 2", "--hits is only valid for find".into()),
        (
            "extract f --same-text all",
            "--same-text is only valid for find".into(),
        ),
        (
            "find q --store d --same-text some",
            "--same-text must be one or all".into(),
        ),
        (
            "extract f --labels demote",
            "--labels is only valid for find".into(),
        ),
        (
            "find q --store d --labels drop",
            "--labels must be keep or demote".into(),
        ),
        (
            "extract f --redirects 2",
            "--redirects is only valid for fetch".into(),
        ),
    ] {
        let got = command(input.split_whitespace().map(Into::into)).err();
        assert_eq!(got, Some(message), "{input}");
    }
    let empty = ["find", "q", "--store", "d", "--from", ""].map(Into::into);
    assert_eq!(
        command(empty.into_iter()).err().unwrap(),
        "--from must be nonempty"
    );
}
