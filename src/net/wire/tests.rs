use super::*;
use std::io::Cursor;
impl socket::Stream for Cursor<Vec<u8>> {}

fn wire(bytes: Vec<u8>) -> Wire {
    Wire::new(Box::new(Cursor::new(bytes)), 65536, false)
}

#[test]
fn delimiter() {
    let mut input =
        wire(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n1\r\na!\n0\r\n".to_vec());
    for _ in 0..3 {
        assert_eq!(input.advance(), Ok(true));
        let n = input.buffers.input().len();
        input.buffers.input_consume(n);
    }
    assert_eq!(input.advance(), Err(InvalidHttp));
}

#[test]
fn field_count() {
    for (n, result) in [(128, Ok(true)), (129, Err(HeadersTooLarge))] {
        let data = format!("HTTP/1.1 200 OK\r\n{}\r\n", "X: a\r\n".repeat(n));
        assert_eq!(wire(data.into_bytes()).advance(), result);
    }
}

#[test]
fn excess_field_is_rejected_before_parsing() {
    let data = format!(
        "HTTP/1.1 200 OK\r\n{}malformed\r\n\r\n",
        "X: a\r\n".repeat(128)
    );
    assert_eq!(wire(data.into_bytes()).advance(), Err(HeadersTooLarge));
}
