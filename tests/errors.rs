use sourcier::ExtractError::*;

#[test]
fn errors_explain_the_failure() {
    let errors: &[&dyn std::error::Error] = &[
        &InvalidLimits,
        &EmptyUrl,
        &UrlTooLong,
        &PageTooLarge,
        &TooDeep,
        &TooManyAttributes,
        &InvalidPage,
        &UnsupportedEncoding,
        &InvalidUtf8,
        &InvalidByteSequence,
    ];
    let messages: std::collections::BTreeSet<_> = errors.iter().map(ToString::to_string).collect();
    assert!(messages.iter().all(|s| !s.trim().is_empty()));
    assert_eq!(messages.len(), errors.len());
}
