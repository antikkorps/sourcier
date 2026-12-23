use super::*;

fn file(body: &str) -> Response {
    Response {
        body: body.as_bytes().to_vec(),
        ..reply(200)
    }
}

fn blocked(body: &str, why: &str) {
    let mut f = fake(vec![file(body), html()]);
    let e = fetch(URL, 0, &limits(), &mut f).unwrap_err();
    assert_eq!(e.to_string(), format!("{URL} refuses AI agents: {why}"));
    assert_eq!(f.gets.len(), 1);
}

#[test]
fn listed_tokens() {
    for name in "GPTBot OAI-SearchBot ChatGPT-User ClaudeBot Claude-SearchBot Claude-User
        PerplexityBot Perplexity-User Google-Extended Applebot-Extended CCBot Amazonbot
        Amzn-SearchBot Amzn-User meta-externalagent meta-externalfetcher Meta-WebIndexer
        anthropic-ai cohere-ai Bytespider"
        .split_whitespace()
    {
        blocked(
            &format!(
                "User-agent: *\nAllow: /p\nUser-agent: {}/1.0\nDisallow: /",
                name.to_ascii_uppercase()
            ),
            &format!("group {name}"),
        );
    }
}

#[test]
fn independent_winners() {
    blocked(
        "User-agent: GPTBot\nUser-agent: ClaudeBot\nDisallow: /\nUser-agent: GPTBot\nAllow: /p",
        "group ClaudeBot",
    );
    for rules in [
        "User-agent: GPTBot\nDisallow: /\nUser-agent: gptbot2\nAllow: /",
        "User-agent: GPTBot-x\nUser-agent: GPTBot_x\nUser-agent: Applebot\nDisallow: /",
        "User-agent: GPTBot\nDisallow: /\nUser-agent: sourcier",
        "User-agent: sourcier\nAllow: /\nUser-agent: GPTBot\nDisallow: /",
    ] {
        fetch(URL, 0, &limits(), &mut fake(vec![file(rules), html()])).unwrap();
    }
}

#[test]
fn ordinary_denial_wins() {
    for rule in ["Allow: /p", "Disallow: /", "Content-Signal: ai-input=no"] {
        let r = file(&format!(
            "User-agent: *\nDisallow: /\nUser-agent: GPTBot\n{rule}"
        ));
        assert_eq!(
            reason(URL, &limits(), &mut fake(vec![r, html()])),
            Disallowed
        );
    }
}

#[test]
fn cached_redirect() {
    let mut f = fake(vec![
        file("User-agent: GPTBot\nDisallow: /q"),
        redirect("/q"),
        html(),
    ]);
    let e = fetch(URL, 0, &limits(), &mut f).unwrap_err();
    assert_eq!(e.url, "https://a.test/q");
    assert_eq!(f.gets.len(), 2);
}

#[test]
fn signals() {
    for s in [
        "AI-input = no , ai-input=yes",
        "ai-input",
        "ai-input=",
        "ai-input=maybe",
        "ai-input=YES",
        "ai-input=yes\nContent-Signal: ai-input=no",
    ] {
        blocked(
            &format!("User-agent: ClaudeBot\nConTent-Signal : search=yes, {s} # ignored"),
            "Content-Signal: ai-input=no in the group for ClaudeBot",
        );
    }
    blocked(
        "Content-Signal: ai-input=no",
        "Content-Signal: ai-input=no in the group for *",
    );
    blocked(
        "User-agent: sourcier\nContent-Signal: ai-input=no",
        "Content-Signal: ai-input=no in the group for sourcier",
    );
}

#[test]
fn signal_boundaries() {
    for rules in [
        "Content-Signal: ai-input=no, search=no\nUser-agent: sourcier",
        "User-agent: *\nContent-Signal: ai-input=yes, ai-train=no, use=reference, other",
        "User-agent: sourcier\nContent-Signal: search=yes\nUser-agent: GPTBot\nContent-Signal: ai-input=no,search=no",
        "User-agent: GPTBot\nContent-Signal: search=yes\nUser-agent: Other\nDisallow: /",
    ] {
        let p = fetch(URL, 0, &limits(), &mut fake(vec![file(rules), html()])).unwrap();
        assert!(!p.no_index);
    }
}

#[test]
fn no_index_across_hops() {
    for rules in [
        "Content-Signal: search",
        "User-agent: GPTBot\nContent-Signal: SEARCH = ,search=yes",
        "User-agent: *\nContent-Signal: search=no",
    ] {
        for (a, b) in [(file(rules), reply(404)), (reply(404), file(rules))] {
            let mut f = fake(vec![a, redirect("//b.test/q"), b, html()]);
            let p = fetch(URL, 0, &limits(), &mut f.clone()).unwrap();
            let d = fetch_and_extract(URL, 0, &limits(), &mut f).unwrap();
            assert!(p.no_index);
            assert!(d.no_index);
        }
    }
}

#[test]
fn extension_cannot_lift_existing_denial() {
    let rules = "User-agent: *\nContent-Signal: search=yes\nUser-agent: other\nDisallow: /";
    assert_eq!(
        reason(URL, &limits(), &mut fake(vec![file(rules), html()])),
        Disallowed
    );
}

#[test]
fn first_refusal_in_table_order() {
    for (first, second) in [("ClaudeBot", "GPTBot"), ("GPTBot", "ClaudeBot")] {
        blocked(
            &format!("User-agent: {first}\nDisallow: /\nUser-agent: {second}\nDisallow: /"),
            "group GPTBot",
        );
    }
}
