//! Experiment #65. All frames borrow the scan's existing word IDs.
use super::{HashMap, NOWHERE, Page, Scan, words};
use std::hash::Hash;

type Frame<'a> = (&'a [u32], &'a [u32]);

// A frame earns a mark only once a different label has used it.
struct Seen<'a> {
    label: &'a [u32],
    pending: Vec<usize>,
    shared: bool,
}

impl<'a> Seen<'a> {
    fn record(&mut self, label: &[u32], i: usize, marked: &mut [bool]) {
        if !self.shared && self.label != label {
            self.shared = true;
            for earlier in self.pending.drain(..) {
                marked[earlier] = true;
            }
        }
        if self.shared {
            marked[i] = true;
        } else {
            self.pending.push(i);
        }
    }
}

fn frame<'a>(line: &'a [u32], label: &[u32]) -> Option<Frame<'a>> {
    let mut positions = line
        .windows(label.len())
        .enumerate()
        .filter(|(_, slice)| *slice == label);
    let at = positions.next()?.0;
    positions
        .next()
        .is_none()
        .then(|| (&line[..at], &line[at + label.len()..]))
}

impl Scan {
    fn label<'a>(&'a self, page: &Page, lines: &'a [Vec<u32>]) -> Option<&'a [u32]> {
        let title: Vec<_> = words(&page.title, self.accents())
            .iter()
            .map(|w| self.known.get(w).copied().unwrap_or(NOWHERE))
            .collect();
        page.passages
            .iter()
            .zip(lines)
            .filter(|(p, line)| !p.preformatted && !line.is_empty() && title.starts_with(line))
            .map(|(_, line)| line.as_slice())
            .max_by_key(|line| line.len())
    }

    fn marks<O: Eq + Hash>(&self, origin: impl Fn(&str) -> Option<O>) -> Vec<bool> {
        let mut sites: HashMap<O, HashMap<Frame<'_>, Seen<'_>>> = HashMap::new();
        let mut marked = vec![false; self.read.len()];
        let mut next = 0;
        for page in &self.pages {
            let start = next;
            next += page.passages.len();
            let Some(site) = origin(&page.url) else {
                continue;
            };
            let lines = &self.read[start..next];
            let Some(label) = self.label(page, lines) else {
                continue;
            };
            let frames = sites.entry(site).or_default();
            mark_page(page, lines, label, start, frames, &mut marked);
        }
        marked
    }

    /// Opt in to #65 A. The caller supplies HTTP(S) origins since the
    /// index accepts arbitrary page identifiers and has no URL parser.
    pub fn experiment_65<O: Eq + Hash>(&mut self, origin: impl Fn(&str) -> Option<O>) {
        let mut marked = self.marks(origin);
        // Any counterexample protects the group, including in passage mode.
        for (i, &(first, _)) in self.same.iter().enumerate() {
            if !marked[i] {
                marked[first as usize] = false;
            }
        }
        for (i, &(first, _)) in self.same.iter().enumerate() {
            marked[i] = marked[first as usize];
        }
        self.marked = marked;
    }
}

fn mark_page<'a>(
    page: &Page,
    lines: &'a [Vec<u32>],
    label: &'a [u32],
    start: usize,
    frames: &mut HashMap<Frame<'a>, Seen<'a>>,
    marked: &mut [bool],
) {
    for (j, (passage, line)) in page.passages.iter().zip(lines).enumerate() {
        if passage.preformatted {
            continue;
        }
        if line == label {
            marked[start + j] = true;
        } else if let Some(key) = frame(line, label) {
            frames
                .entry(key)
                .or_insert_with(|| Seen {
                    label,
                    pending: Vec::new(),
                    shared: false,
                })
                .record(label, start + j, marked);
        }
    }
}
