use crate::Passage;

fn boundary(text: &str, limit: usize) -> usize {
    if text.len() <= limit {
        return text.len();
    }
    let end = text.floor_char_boundary(limit);
    let mut space = None;
    for (i, &b) in text.as_bytes()[..=limit].iter().enumerate().rev() {
        if b == b' ' {
            space.get_or_insert(i);
            if text[..i].ends_with(['.', '?', '!']) {
                return i;
            }
        }
    }
    space.unwrap_or(end)
}

pub fn split(text: &str, limit: usize) -> Vec<Passage> {
    let mut passages = Vec::new();
    let mut base = 0;
    for block in text.split('\n') {
        let mut rest = block;
        while !rest.is_empty() {
            let count = boundary(rest, limit);
            let start = base + block.len() - rest.len();
            passages.push(Passage {
                start,
                end: start + count,
                text: rest[..count].to_owned(),
            });
            rest = rest[count..].trim_start();
        }
        base += block.len() + 1;
    }
    passages
}
