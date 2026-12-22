use super::*;
fn read(data: &[u8], limit: usize) -> Result<Response, NetError> {
    let data = data.to_vec();
    let mut r = serve(move |mut s| {
        receive(&mut s);
        let _ = s.write_all(&data);
    });
    r.header_limit = limit;
    NetTransport::new(SECOND).get(r)
}
#[test]
fn headers() {
    let head=b"HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 103 Early Hints\r\n\r\nHTTP/1.1 302 Found\r\nLocation: /x\r\nX: a\r\nContent-Encoding: gzip\r\nX: \xff\r\n\r\n";
    let data = [head.as_slice(), b"abcd"].concat();
    assert_eq!(read(&data, head.len() - 1).unwrap_err(), HeadersTooLarge);
    let r = read(&data, head.len()).unwrap();
    assert_eq!(r.status, 302);
    assert_eq!(r.body, b"abc");
    assert!(r.cut);
    assert_eq!(r.headers.len(), 4);
    assert_eq!(
        r.headers
            .iter()
            .filter(|(k, _)| k == "x")
            .map(|(_, v)| v[0])
            .collect::<Vec<_>>(),
        [97, 255]
    );
    let many = format!("HTTP/1.1 200 OK\r\n{}\r\n", "X: a\r\n".repeat(129));
    assert_eq!(read(many.as_bytes(), 8192).unwrap_err(), HeadersTooLarge);
}
#[test]
fn framing() {
    for s in [
        "Content-Length: 3\r\n\r\nabcd",
        "Transfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n0\r\n",
        "\r\nabc",
    ] {
        let r = read(format!("HTTP/1.1 200 OK\r\n{s}").as_bytes(), 999).unwrap();
        assert_eq!(r.body, b"abc");
        assert!(!r.cut);
    }
}
#[test]
fn lengths() {
    for s in [
        "Content-Length: 4\r\n\r\nab",
        "Content-Length: 2\r\nContent-Length: 3\r\n\r\nabc",
        "Content-Length: 0\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n",
        " bad\r\n\r\n",
        "bogus\r\n\r\n",
    ] {
        assert_eq!(
            read(format!("HTTP/1.1 200 OK\r\n{s}").as_bytes(), 999).unwrap_err(),
            InvalidHttp,
            "{s}"
        );
    }
}
#[test]
fn malformed() {
    for c in [
        "zz\r\n",
        "fffffffffffffffffffff\r\n",
        "2\r\na",
        "1\r\na\r\n",
    ] {
        assert_eq!(
            read(
                format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{c}").as_bytes(),
                999
            )
            .unwrap_err(),
            InvalidHttp
        );
    }
    for b in [
        b"garbage".as_slice(),
        b"HTTP/1.1 101 Switching Protocols\r\n\r\nHTTP/1.1 200 OK\r\n\r\n",
    ] {
        assert_eq!(read(b, 999).unwrap_err(), InvalidHttp);
    }
}
#[test]
fn stop() {
    for end in ["4\r\nabcd", "3\r\nabc\r\n0\r\n"] {
        let r = serve(move |mut s| {
            receive(&mut s);
            write!(
                s,
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{end}"
            )
            .unwrap();
            thread::sleep(SECOND);
        });
        let got = NetTransport::new(Duration::from_millis(500))
            .get(r)
            .unwrap();
        assert_eq!(got.cut, end.starts_with('4'));
    }
}

#[test]
fn hostile() {
    let interim = "HTTP/1.1 103 Early Hints\r\n\r\n".repeat(3000);
    assert_eq!(
        read(interim.as_bytes(), 65536).unwrap_err(),
        HeadersTooLarge
    );
    for size in [8192, 16384, 32768] {
        let msg = format!("HTTP/1.1 200 OK\r\nX: {}\r\n\r\nok", "a".repeat(size));
        let r = read(msg.as_bytes(), 65536).unwrap();
        assert_eq!(r.headers[0].1.len(), size);
        assert_eq!(r.body, b"ok");
    }
    let same = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nContent-Length: 2\r\n\r\nok";
    assert_eq!(read(same, 999).unwrap().headers.len(), 2);
    for data in [
        "1;=x\r\na\r\n0\r\n",
        "1;x=\"broken\r\na\r\n0\r\n",
        "1\r\na!\n0\r\n",
    ] {
        let s = format!("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{data}");
        assert_eq!(read(s.as_bytes(), 999).unwrap_err(), InvalidHttp);
    }
}
#[test]
fn no_automatic_headers() {
    let l = listen();
    let mut r = request(l.local_addr().unwrap());
    r.headers = [("X-A", "a"), ("X-B", "b"), ("X-C", "c")];
    let h = thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let b = receive(&mut s);
        s.write_all(b"HTTP/1.1 404 Missing\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
        b
    });
    assert_eq!(NetTransport::new(SECOND).get(r).unwrap().status, 404);
    assert_eq!(h.join().unwrap().split(|b| *b == b'\n').count(), 7);
}

#[test]
fn bad_interim() {
    let b = b"HTTP/1.1x 103 Bad\r\n\r\nHTTP/1.1 200 OK\r\n\r\n";
    assert_eq!(read(b, 999).unwrap_err(), InvalidHttp);
}
