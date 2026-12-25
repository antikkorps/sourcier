use crate::{Error, ln_billionths};

/// `ln((2N + 2) / (2n + 1))` in billionths: never zero, so a clause found
/// always counts, and less the more passages hold it.
pub(crate) fn idf(passages: u64, holding: u64) -> Result<u64, Error> {
    ln_billionths(2 * u128::from(passages) + 2, 2 * u128::from(holding) + 1)
}

/// One clause's part of a passage's score, in billionths:
/// `idf × 44 f T / (20 f T + 6 T + 18 L N)`, rounded once, halves up, and one
/// at least. Asked only of a clause that occurs.
pub(crate) fn part(
    idf: u64,
    f: u64,
    len: u64,
    total: u64,
    passages: u64,
    marked: bool,
) -> Result<u64, Error> {
    let [idf, f, len, total, passages] = [idf, f, len, total, passages].map(u128::from);
    let over = || Error::Overflow;
    let ft = f.checked_mul(total).ok_or_else(over)?;
    let numerator = idf
        .checked_mul(44)
        .and_then(|x| x.checked_mul(ft))
        .ok_or_else(over)?;
    // Adding the exact mean T/N to L adds 18T, without rounding the mean.
    let denominator = ft
        .checked_mul(20)
        .and_then(|x| x.checked_add(total.checked_mul(if marked { 24 } else { 6 })?))
        .and_then(|x| x.checked_add(len.checked_mul(passages)?.checked_mul(18)?))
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
