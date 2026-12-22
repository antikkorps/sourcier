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

pub fn split(body: &crate::text::Body, limit: usize) -> Vec<Passage> {
    let mut passages = Vec::new();
    for block in &body.blocks {
        let text = &body.text[block.range.clone()];
        let mut emit = |offset: usize, slice: &str| {
            let start = block.range.start + offset;
            passages.push(Passage {
                preformatted: block.preformatted,
                start,
                end: start + slice.len(),
                text: slice.to_owned(),
            });
        };
        if block.preformatted {
            split_pre(text, limit, emit);
        } else {
            let mut rest = text;
            while !rest.is_empty() {
                let count = boundary(rest, limit);
                emit(text.len() - rest.len(), &rest[..count]);
                rest = rest[count..].trim_start();
            }
        }
    }
    passages
}

fn split_pre(text: &str, limit: usize, mut emit: impl FnMut(usize, &str)) {
    let mut offset = 0;
    let mut pending: Option<usize> = None;
    let mut end = 0;
    for line in text.split('\n') {
        let start = offset;
        offset += line.len() + 1;
        if line.is_empty() {
            continue;
        }
        // Only commit intervening blank lines when the next line also fits.
        if let Some(first) = pending
            && start + line.len() - first > limit
        {
            emit(first, &text[first..end]);
            pending = None;
        }
        if line.len() > limit {
            split_line(line, start, limit, &mut emit);
        } else {
            pending.get_or_insert(start);
            end = start + line.len();
        }
    }
    if let Some(first) = pending {
        emit(first, &text[first..end]);
    }
}

fn split_line(mut line: &str, mut start: usize, limit: usize, mut emit: impl FnMut(usize, &str)) {
    while !line.is_empty() {
        let count = line.floor_char_boundary(limit);
        emit(start, &line[..count]);
        start += count;
        line = &line[count..];
    }
}
