//! Numbers as the file writes them: fixed-width in the rows, short in the
//! lists, where most are small.

use crate::Error;

pub(crate) fn le32(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

pub(crate) fn le64(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().expect("eight bytes"))
}

/// Seven bits a byte, low bits first, the high bit saying one more follows.
pub(crate) fn put(out: &mut Vec<u8>, mut n: u32) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

/// What is left of a list being read.
pub(crate) struct Short<'a>(pub &'a [u8]);

impl Short<'_> {
    /// The next number, or why the list cannot be read: it never reads past
    /// the list, and never gives a number the writer could not have put.
    pub(crate) fn next(&mut self) -> Result<u32, Error> {
        let mut n = 0_u32;
        for shift in [0, 7, 14, 21, 28] {
            let Some((&byte, rest)) = self.0.split_first() else {
                return Err(Error::Corrupt("a list ends before its content does"));
            };
            self.0 = rest;
            let low = u32::from(byte & 0x7f);
            if shift == 28 && low > 0x0f {
                break;
            }
            n |= low << shift;
            if byte & 0x80 == 0 {
                return Ok(n);
            }
        }
        Err(Error::Corrupt("a number of a list is too large"))
    }
}

/// A check value over bytes (FNV-1a, 64 bits): each step is one-to-one on
/// its state, so no single changed byte leaves it the same.
pub(crate) fn check(parts: &[&[u8]]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for byte in parts.iter().flat_map(|p| p.iter()) {
        h = (h ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
