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
