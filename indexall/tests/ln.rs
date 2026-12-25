use indexall::ln_billionths;

#[test]
fn the_values_of_the_spec() {
    assert_eq!(ln_billionths(10, 3), Ok(1_203_972_804));
    assert_eq!(ln_billionths(10, 5), Ok(693_147_181));
    assert_eq!(ln_billionths(2, 1), Ok(693_147_181));
    assert_eq!(ln_billionths(7, 7), Ok(0));
}

#[test]
fn within_one_billionth_of_double_precision_on_a_grid() {
    for n_total in [1_u128, 2, 3, 10, 999, 100_000, 3_000_000, 4_000_000_000] {
        for n in [0_u128, 1, 2, n_total / 3, n_total / 2, n_total - 1, n_total] {
            if n > n_total {
                continue;
            }
            let (p, q) = (2 * n_total + 2, 2 * n + 1);
            let exact = ((p as f64) / (q as f64)).ln() * 1e9;
            let got = ln_billionths(p, q).unwrap() as f64;
            assert!(
                (got - exact).abs() <= 1.0,
                "ln({p}/{q}): {got} against {exact}"
            );
        }
    }
}

#[test]
fn a_ratio_under_one_or_a_zero_is_refused() {
    assert!(ln_billionths(3, 10).is_err());
    assert!(ln_billionths(3, 0).is_err());
}

#[test]
fn the_errors_say_what_was_wrong_whoever_asked() {
    // A logarithm of nothing is not "under one"; and a count of passages
    // is refused by a writer and by a ranking too, not only "for a scan".
    let zero = indexall::ln_billionths(3, 0).unwrap_err().to_string();
    assert!(
        !zero.contains("under one") && zero.contains("zero"),
        "{zero}"
    );
    let under = indexall::ln_billionths(3, 10).unwrap_err().to_string();
    assert!(under.contains("under one"), "{under}");
    let many = indexall::Error::TooManyPassages {
        limit: 2,
        passages: 3,
    }
    .to_string();
    assert_eq!(many, "3 passages, over the limit of 2");
}
