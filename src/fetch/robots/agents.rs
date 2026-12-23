// Reviewed 2026-12-23. Keep the wildcard first for ordinary disallow precedence.
pub(super) const AGENTS: &[&str] = &[
    "*",
    // https://developers.openai.com/api/docs/bots
    "GPTBot",        // training
    "OAI-SearchBot", // search
    "ChatGPT-User",  // user requests
    // https://support.claude.com/en/articles/8896518
    "ClaudeBot",        // training
    "Claude-SearchBot", // search
    "Claude-User",      // user requests
    // https://docs.perplexity.ai/guides/bots
    "PerplexityBot",   // search
    "Perplexity-User", // user requests
    // https://developers.google.com/search/docs/crawling-indexing/google-common-crawlers
    "Google-Extended", // training control
    // https://support.apple.com/en-us/119829
    "Applebot-Extended", // training control
    // https://commoncrawl.org/ccbot
    "CCBot", // public crawl corpus
    // https://developer.amazon.com/amazonbot
    "Amazonbot",      // training
    "Amzn-SearchBot", // search
    "Amzn-User",      // user requests
    // https://developers.facebook.com/docs/sharing/webmasters/web-crawlers/
    "meta-externalagent",   // training and indexing
    "meta-externalfetcher", // user requests
    "Meta-WebIndexer",      // AI search
    // No current owner page. Sites still use these to refuse AI crawling.
    "anthropic-ai",
    "cohere-ai",
    "Bytespider",
    "sourcier",
];

pub(super) const OURS: u32 = 1 << (AGENTS.len() - 1);
pub(super) const LEGACY: u32 = 1 << AGENTS.len();

pub(super) fn mask(name: &str) -> u32 {
    if name == "*" {
        return 1;
    }
    let token = name
        .split(|c: char| !c.is_ascii_alphabetic() && c != '-' && c != '_')
        .next()
        .unwrap_or_default();
    AGENTS
        .iter()
        .position(|a| a.eq_ignore_ascii_case(token))
        .map_or(0, |i| 1 << i)
}

#[derive(Default)]
pub(super) struct Groups {
    pub current: u32,
    seen: bool,
    after_rule: bool,
    input: u32,
    search: u32,
}

impl Groups {
    pub fn agent(&mut self, bit: u32) {
        if self.after_rule {
            self.current = 0;
        }
        self.current |= bit;
        self.seen = true;
        self.after_rule = false;
    }

    pub fn rule(&mut self) {
        self.after_rule = true;
    }

    pub fn signal(&mut self, line: &str) {
        self.rule();
        let group = if self.seen { self.current } else { 1 };
        for pair in line.split(',') {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            if value.trim() == "yes" {
                continue;
            }
            if key.trim().eq_ignore_ascii_case("ai-input") {
                self.input |= group;
            }
            if key.trim().eq_ignore_ascii_case("search") {
                self.search |= group;
            }
        }
    }

    pub fn no_index(&self, active: u32) -> bool {
        self.search & active != 0
    }
    pub fn refusal(&self, active: u32) -> Option<&'static str> {
        AGENTS
            .get((self.input & active).trailing_zeros() as usize)
            .copied()
    }
}
