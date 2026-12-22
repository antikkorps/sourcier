use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use ureq::{
    Error,
    unversioned::transport::{Buffers, LazyBuffers, NextTimeout, Transport as Io},
};
type Input = BufReader<Box<dyn socket::Stream>>;
#[derive(Debug)]
enum State {
    Head(usize),
    Plain,
    Size,
    Data(u64),
    Delimiter,
    Done,
}
#[derive(Debug)]
pub(super) struct Wire {
    input: Input,
    buffers: LazyBuffers,
    state: State,
    tls: bool,
}
impl Wire {
    pub(super) fn new(stream: Box<dyn socket::Stream>, limit: usize, tls: bool) -> Self {
        Self {
            input: BufReader::new(stream),
            buffers: LazyBuffers::new(8192, 16384),
            state: State::Head(limit),
            tls,
        }
    }
    fn append(&mut self, mut data: &[u8]) {
        while !data.is_empty() {
            let out = self.buffers.input_append_buf();
            let n = out.len().min(data.len());
            out[..n].copy_from_slice(&data[..n]);
            self.buffers.input_appended(n);
            data = &data[n..];
        }
    }
    fn head(&mut self, mut left: usize) -> Result<(), NetError> {
        loop {
            let mut head = vec![];
            let status = line(&mut self.input, &mut left, &mut head)?;
            let code = status.split(|b| *b == b' ').nth(1).ok_or(InvalidHttp)?;
            if !matches!(status.get(..8), Some(b"HTTP/1.1" | b"HTTP/1.0"))
                || code.len() != 3
                || !code.iter().all(u8::is_ascii_digit)
                || code == b"101"
            {
                return Err(InvalidHttp);
            }
            let interim = code[0] == b'1';
            let chunked = fields(&mut self.input, &mut left, &mut head)?;
            if !interim {
                self.state = if chunked { State::Size } else { State::Plain };
                self.buffers = LazyBuffers::new(head.len().max(8192), 16384);
                self.append(&head);
                return Ok(());
            }
        }
    }
    // Feed the HTTP decoder only through the last size line. Waiting for
    // trailers would let a peer hold a completed response open indefinitely.
    fn size(&mut self) -> Result<(), NetError> {
        let mut data = vec![];
        let line = line(&mut self.input, &mut 8192, &mut data).map_err(|_| InvalidHttp)?;
        let digits = line.split(|b| *b == b';').next().ok_or(InvalidHttp)?;
        if !digits.iter().all(u8::is_ascii_hexdigit) {
            return Err(InvalidHttp);
        }
        let n = u64::from_str_radix(std::str::from_utf8(digits).map_err(|_| InvalidHttp)?, 16)
            .map_err(|_| InvalidHttp)?;
        if n == 0 {
            self.state = State::Done;
            self.append(b"0\r\n\r\n");
        } else {
            self.state = State::Data(n);
            self.append(format!("{n:x}\r\n").as_bytes());
        }
        Ok(())
    }
    fn advance(&mut self) -> Result<bool, NetError> {
        match self.state {
            State::Head(left) => self.head(left)?,
            State::Size => self.size()?,
            State::Done => return Ok(false),
            State::Delimiter => {
                let mut buf = [0; 2];
                self.input.read_exact(&mut buf).map_err(|_| InvalidHttp)?;
                if buf != *b"\r\n" {
                    return Err(InvalidHttp);
                }
                self.append(&buf);
                self.state = State::Size;
            }
            State::Plain | State::Data(_) => {
                let out = self.buffers.input_append_buf();
                let len = match self.state {
                    State::Data(n) => n.min(out.len() as u64) as usize,
                    _ => out.len(),
                };
                let n = self.input.read(&mut out[..len]).map_err(|_| InvalidHttp)?;
                if let State::Data(left) = &mut self.state {
                    if n == 0 {
                        return Err(InvalidHttp);
                    }
                    *left -= n as u64;
                    if *left == 0 {
                        self.state = State::Delimiter;
                    }
                }
                self.buffers.input_appended(n);
                return Ok(n > 0);
            }
        }
        Ok(true)
    }
}
impl Io for Wire {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }
    fn transmit_output(&mut self, n: usize, _: NextTimeout) -> Result<(), Error> {
        let stream = self.input.get_mut();
        stream.write_all(&self.buffers.output()[..n])?;
        stream.flush()?;
        Ok(())
    }
    fn await_input(&mut self, _: NextTimeout) -> Result<bool, Error> {
        self.advance().map_err(client::other)
    }
    fn is_open(&mut self) -> bool {
        false
    }
    fn is_tls(&self) -> bool {
        self.tls
    }
}
fn line<'a>(
    input: &mut Input,
    left: &mut usize,
    data: &'a mut Vec<u8>,
) -> Result<&'a [u8], NetError> {
    let start = data.len();
    let n = input
        .take((*left as u64).saturating_add(1))
        .read_until(b'\n', data)
        .map_err(|_| InvalidHttp)?;
    *left = left.checked_sub(n).ok_or(HeadersTooLarge)?;
    data[start..].strip_suffix(b"\r\n").ok_or(InvalidHttp)
}
fn fields(input: &mut Input, left: &mut usize, data: &mut Vec<u8>) -> Result<bool, NetError> {
    let mut chunked = false;
    let mut length = None;
    for i in 0..=128 {
        let field = line(input, left, data)?;
        if field.is_empty() {
            return Ok(chunked);
        }
        if i == 128 {
            return Err(HeadersTooLarge);
        }
        let colon = field.iter().position(|b| *b == b':').ok_or(InvalidHttp)?;
        let key = &field[..colon];
        let value = field[colon + 1..].trim_ascii();
        ureq::http::HeaderName::from_bytes(key).map_err(|_| InvalidHttp)?;
        ureq::http::HeaderValue::from_bytes(value).map_err(|_| InvalidHttp)?;
        if key.eq_ignore_ascii_case(b"content-length") {
            let n = std::str::from_utf8(value)
                .map_err(|_| InvalidHttp)?
                .parse::<u64>()
                .map_err(|_| InvalidHttp)?;
            if chunked
                || !value.iter().all(u8::is_ascii_digit)
                || length.replace(n).is_some_and(|v| v != n)
            {
                return Err(InvalidHttp);
            }
        }
        if key.eq_ignore_ascii_case(b"transfer-encoding") {
            if chunked || length.is_some() || !value.eq_ignore_ascii_case(b"chunked") {
                return Err(InvalidHttp);
            }
            chunked = true;
        }
    }
    Err(HeadersTooLarge)
}
