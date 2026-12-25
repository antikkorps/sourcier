use crate::Error;

/// The unit of the intermediate steps: 10⁻¹⁵.
const UNIT: u128 = 1_000_000_000_000_000;
/// Billionths in a unit, to round the result.
const PER_BILLIONTH: u128 = 1_000_000;

/// Twice the sum of `z^j / j` for odd `j` up to 35, `z` in units: `ln((1 + z) / (1 - z))`.
/// Every division rounds down, in this order, so that every machine agrees.
fn series(z: u128) -> u128 {
    let (mut power, mut sum) = (z, z);
    for j in (3..=35).step_by(2) {
        power = power * z / UNIT * z / UNIT;
        sum += power / j;
    }
    2 * sum
}

/// The largest `e` with `q × 2^e <= p`, and that `q × 2^e`.
fn halvings(p: u128, q: u128) -> (u128, u128) {
    let (mut e, mut d) = (0, q);
    while let Some(next) = d.checked_mul(2).filter(|&next| next <= p) {
        (e, d) = (e + 1, next);
    }
    (e, d)
}

/// `ln(p / q)` in billionths, for `p >= q >= 1`, with no floating point
/// (docs/SPEC.md, "The same score on every machine").
pub fn ln_billionths(p: u128, q: u128) -> Result<u64, Error> {
    if q == 0 {
        return Err(Error::RatioByZero);
    }
    if p < q {
        return Err(Error::RatioUnderOne);
    }
    let (e, d) = halvings(p, q);
    let sum = p.checked_add(d).ok_or(Error::Overflow)?;
    let z = (p - d).checked_mul(UNIT).ok_or(Error::Overflow)? / sum;
    let total = e * series(UNIT / 3) + series(z);
    u64::try_from((total + PER_BILLIONTH / 2) / PER_BILLIONTH).map_err(|_| Error::Overflow)
}
