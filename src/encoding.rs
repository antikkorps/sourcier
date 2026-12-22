use crate::ExtractError;
use encoding_rs::{DecoderResult, Encoding, UTF_8, UTF_16BE, UTF_16LE, X_USER_DEFINED};

/// The declaration that determined how the page was read.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EncodingSource {
    /// Byte order mark at offset zero.
    Mark,
    /// HTTP Content-Type charset.
    Header,
    /// HTML meta declaration in the first 1024 bytes.
    Meta,
    /// Leading XML declaration identified by its UTF-16 prefix or encoding label.
    Xml,
    /// No declaration, so UTF-8 was required.
    Default,
}

/// Character encoding used to read the page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EncodingInfo {
    /// Canonical WHATWG name.
    pub name: &'static str,
    /// Winning source.
    pub source: EncodingSource,
}

pub fn select<'a>(
    bytes: &'a [u8],
    header: Option<&str>,
    kind: crate::PageKind,
) -> Result<(&'static Encoding, EncodingSource, &'a [u8]), ExtractError> {
    use EncodingSource::*;
    if let Some((codec, n)) = Encoding::for_bom(bytes) {
        return Ok((codec, Mark, &bytes[n..]));
    }
    let (label, source) = if let Some(value) = header {
        (value.as_bytes(), Header)
    } else if kind == crate::PageKind::Text {
        return Ok((UTF_8, Default, bytes));
    } else if bytes.starts_with(b"<\0?\0x\0") {
        return Ok((UTF_16LE, Xml, bytes));
    } else if bytes.starts_with(b"\0<\0?\0x") {
        return Ok((UTF_16BE, Xml, bytes));
    } else if let Some(declaration) = crate::prescan::label(&bytes[..bytes.len().min(1024)]) {
        declaration
    } else {
        return Ok((UTF_8, Default, bytes));
    };
    let mut codec = Encoding::for_label_no_replacement(label)
        .filter(|&enc| enc != X_USER_DEFINED)
        .ok_or(ExtractError::UnsupportedEncoding)?;
    if matches!(source, Meta | Xml) && (codec == UTF_16LE || codec == UTF_16BE) {
        codec = UTF_8;
    }
    Ok((codec, source, bytes))
}

// Feed valid prefixes first so an oversized tag or deep tree can stop decoding.
pub fn decode(
    mut bytes: &[u8],
    codec: &'static Encoding,
    mut consume: impl FnMut(&[u8]) -> Result<(), ExtractError>,
) -> Result<(), ExtractError> {
    if codec == UTF_8 {
        return consume(bytes);
    }
    let mut decoder = codec.new_decoder_without_bom_handling();
    let mut buffer = [0; 4096];
    loop {
        let (status, read, written) =
            decoder.decode_to_utf8_without_replacement(bytes, &mut buffer, true);
        consume(&buffer[..written])?;
        bytes = &bytes[read..];
        match status {
            DecoderResult::InputEmpty => return Ok(()),
            DecoderResult::Malformed(..) => return Err(ExtractError::InvalidByteSequence),
            DecoderResult::OutputFull => {}
        }
    }
}
