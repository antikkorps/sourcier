use crate::{Error, ln_billionths};

/// `ln((2N + 2) / (2n + 1))` in billionths: never zero, so a clause found
/// always counts, and less the more passages hold it.
pub(crate) fn idf(passages: u64, holding: u64) -> Result<u64, Error> {
    ln_billionths(2 * u128::from(passages) + 2, 2 * u128::from(holding) + 1)
}

/// One clause's part of a passage's score, in billionths:
/// `idf × 44 f T / (20 f T + 6 T + 18 L N)`, rounded once, halves up, and one
/// at least. Asked only of a clause that occurs. `longer` scores the passage
/// one mean passage longer, `L N + T` for `L N`: the mean is the corpus's
/// own unit of length and need not be a whole number of words.
pub(crate) fn part(
    idf: u64,
    f: u64,
    len: u64,
    total: u64,
    passages: u64,
    longer: bool,
) -> Result<u64, Error> {
    let [idf, f, len, total, passages] = [idf, f, len, total, passages].map(u128::from);
    let over = || Error::Overflow;
    let ft = f.checked_mul(total).ok_or_else(over)?;
    let numerator = idf
        .checked_mul(44)
        .and_then(|x| x.checked_mul(ft))
        .ok_or_else(over)?;
    let denominator = ft
        .checked_mul(20)
        .and_then(|x| x.checked_add(total.checked_mul(6)?))
        .and_then(|x| {
            let length = len.checked_mul(passages)?;
            let length = length.checked_add(if longer { total } else { 0 })?;
            x.checked_add(length.checked_mul(18)?)
        })
        .ok_or_else(over)?;
    let rounded = numerator
        .checked_mul(2)
        .and_then(|x| x.checked_add(denominator))
        .ok_or_else(over)?
        / denominator.checked_mul(2).ok_or_else(over)?;
    // A clause that is found counts: where rounding would give nothing, one
    // billionth, so that a match is never scored as if it were none.
    u64::try_from(rounded.max(1)).map_err(|_| over())
}

#[cfg(test)]
mod tests {
    use super::part;

    #[test]
    fn a_longer_passage_by_one_mean_is_scored_as_one_of_that_length() {
        // 40 words in 10 passages: a mean of 4. A passage of 3 words scored
        // one mean longer is scored as a passage of 7.
        let (idf, total, passages) = (1_000_000_000, 40, 10);
        for f in [1, 2, 5] {
            let longer = part(idf, f, 3, total, passages, true).unwrap();
            assert_eq!(longer, part(idf, f, 7, total, passages, false).unwrap());
            assert!(longer < part(idf, f, 3, total, passages, false).unwrap());
        }
    }

    #[test]
    fn the_mean_need_not_be_a_whole_number_of_words() {
        // 7 words in 2 passages: `18 (L N + T)` in the divisor, not a
        // rounded length.
        let exact = (1_000_000_000_u128 * 44 * 7 * 2 + (20 * 7 + 6 * 7 + 18 * (3 * 2 + 7)))
            / (2 * (20 * 7 + 6 * 7 + 18 * (3 * 2 + 7)));
        assert_eq!(
            u128::from(part(1_000_000_000, 1, 3, 7, 2, true).unwrap()),
            exact
        );
    }
}
