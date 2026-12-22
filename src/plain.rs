use crate::{
    ExtractError, encoding,
    text::{Block, Body},
};
use encoding_rs::Encoding;

pub fn read(bytes: &[u8], codec: &'static Encoding) -> Result<Body, ExtractError> {
    // Assemble decoded chunks before splitting so CRLF can straddle a chunk.
    let mut decoded = String::new();
    encoding::decode(bytes, codec, |chunk| {
        decoded.push_str(crate::input::valid_text(chunk)?);
        Ok(())
    })?;
    Ok(paragraphs(&decoded))
}

fn paragraphs(decoded: &str) -> Body {
    let mut body = Body::default();
    let mut new_paragraph = true;
    for line in decoded.lines().flat_map(|line| line.split('\r')) {
        if line.trim().is_empty() {
            new_paragraph = true;
            continue;
        }
        if !body.text.is_empty() {
            body.text.push('\n');
        }
        let start = body.text.len();
        body.text.push_str(line.trim_end_matches([' ', '\t']));
        if let Some(block) = body.blocks.last_mut()
            && !new_paragraph
        {
            block.range.end = body.text.len();
        } else {
            body.blocks.push(Block {
                range: start..body.text.len(),
                preformatted: true,
            });
        }
        new_paragraph = false;
    }
    body
}
