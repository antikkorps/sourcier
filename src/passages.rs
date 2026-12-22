use crate::Passage;

fn boundary(text: &str, limit: usize) -> usize {
    if text.len() <= limit {
        return text.len();
    }
    let end = text.floor_char_boundary(limit);
    let mut space = None;
    // A cut belongs before the whole whitespace run, never inside indentation.
    let mut followed_by_space = text[end..].starts_with(char::is_whitespace);
    for (i, ch) in text[..end].char_indices().rev() {
        if followed_by_space && !ch.is_whitespace() {
            let cut = i + ch.len_utf8();
            space.get_or_insert(cut);
            if matches!(ch, '.' | '?' | '!') {
                return cut;
            }
        }
        followed_by_space = ch.is_whitespace();
    }
    space.unwrap_or_else(|| hard_cut(text, end, limit))
}

fn hard_cut(text: &str, end: usize, limit: usize) -> usize {
    // Keep a fitting first word whole even if its indentation needs a piece.
    let indent = end - text[..end].trim_start().len();
    if indent > 0
        && indent < end
        && text
            .split_whitespace()
            .next()
            .is_some_and(|word| word.len() <= limit)
    {
        return indent;
    }
    end
}

pub fn split(body: &crate::text::Body, limit: usize) -> Vec<Passage> {
    let mut passages = Vec::new();
    for block in &body.blocks {
        let text = &body.text[block.range.clone()];
        let emit = |offset: usize, slice: &str| {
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
            split_prose(text, 0, limit, emit);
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
            split_prose(line, start, limit, &mut emit);
        } else {
            pending.get_or_insert(start);
            end = start + line.len();
        }
    }
    if let Some(first) = pending {
        emit(first, &text[first..end]);
    }
}

fn split_prose(text: &str, start: usize, limit: usize, mut emit: impl FnMut(usize, &str)) {
    let mut rest = text;
    while !rest.is_empty() {
        let count = boundary(rest, limit);
        let (piece, tail) = rest.split_at(count);
        emit(start + (text.len() - rest.len()), piece);
        // Indentation wider than the limit can occupy several pieces.
        rest = if piece.trim().is_empty() {
            tail
        } else {
            tail.trim_start()
        };
    }
}
