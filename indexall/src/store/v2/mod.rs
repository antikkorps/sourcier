//! Format 2 of the store's file (#87): what a search needs is written once,
//! at commit, and a search reads only what it asks for.
//!
//! Little-endian, in this order: a fixed header (`head`); one fixed row a
//! page; the passages by column (length in words, group of same texts) then
//! one fixed row each for what only a shown hit needs; the dictionary, one
//! fixed row a word in sorted order, then the words' letters; per word the
//! passages that hold it, then where in each; the texts, each once.
//!
//! Nothing read from the file is trusted: every read is bounded by its
//! section and every number by what it indexes.

mod at;
mod build;
#[cfg(test)]
mod damaged_tests;
mod head;
mod num;
mod open;
#[cfg(test)]
mod row_tests;
mod rows;
mod search;
mod shown;
#[cfg(test)]
mod tests;
mod verify;
mod work;
#[cfg(test)]
mod work_tests;

pub(crate) use build::encode;
pub(crate) use head::{HEAD, size};
pub(crate) use open::Indexed;
pub(crate) use verify::pages;
