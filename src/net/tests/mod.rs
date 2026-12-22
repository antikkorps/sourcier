mod deadline;
use super::*;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    thread,
    time::Instant,
};
mod integration;
mod tls;
mod wire;
const SECOND: Duration = Duration::from_secs(2);
pub(super) fn request(address: SocketAddr) -> Request {
    Request {
        address,
        scheme: "http".into(),
        host: "pin.invalid".into(),
        path: "/probe?q".into(),
        headers: [
            ("User-Agent", "probe"),
            ("Accept", "text/html"),
            ("Accept-Encoding", "identity"),
        ],
        limit: 3,
        header_limit: 65536,
    }
}
fn receive(s: &mut impl Read) -> Vec<u8> {
    let mut data = vec![];
    while !data.ends_with(b"\r\n\r\n") {
        let mut b = [0];
        s.read_exact(&mut b).unwrap();
        data.push(b[0]);
        assert!(data.len() < 8192);
    }
    data
}
fn listen() -> TcpListener {
    TcpListener::bind("127.0.0.1:0").unwrap()
}
fn serve(f: impl FnOnce(TcpStream) + Send + 'static) -> Request {
    let l = listen();
    let r = request(l.local_addr().unwrap());
    thread::spawn(move || {
        let (s, _) = l.accept().unwrap();
        f(s)
    });
    r
}
#[test]
fn invalid_before_connect() {
    let l = listen();
    let mut r = request(l.local_addr().unwrap());
    let mut t = NetTransport::new(SECOND);
    for bad in ["", "a b", "a\r", "a\n", "a\0", "a\x7f", "a@b"] {
        r.host = bad.into();
        assert_eq!(t.get(r.clone()).unwrap_err(), InvalidRequest);
    }
    r.host = "pin.invalid".into();
    for bad in ["", "x", "/a b", "/x\n", "/x\r", "/\x01"] {
        r.path = bad.into();
        assert_eq!(t.get(r.clone()).unwrap_err(), InvalidRequest);
    }
    r.path = "/".into();
    r.scheme = "ftp".into();
    assert_eq!(t.get(r.clone()).unwrap_err(), InvalidRequest);
    r.scheme = "http".into();
    r.header_limit = 0;
    assert_eq!(t.get(r).unwrap_err(), InvalidRequest);
    l.set_nonblocking(true).unwrap();
    assert!(l.accept().is_err());
}
#[test]
fn resolution() {
    let mut t = NetTransport::new(SECOND);
    let ips: Vec<IpAddr> = vec!["::1".parse().unwrap(), "127.0.0.1".parse().unwrap()];
    let expected = ips.clone();
    assert_eq!(t.lookup(move || Ok(ips)).unwrap(), expected);
    for _ in 1..64 {
        assert_eq!(t.resolve("127.0.0.1").unwrap(), expected[1..]);
    }
    assert_eq!(t.resolve("127.0.0.1"), Err(Resolution));
}
#[test]
fn budget() {
    let before = Instant::now();
    let mut t = NetTransport::new(Duration::from_millis(40));
    assert!(t.budget.left().is_ok());
    let start = Instant::now();
    assert_eq!(
        t.lookup(|| {
            thread::sleep(SECOND);
            Ok(vec![])
        }),
        Err(BudgetExpired)
    );
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(before.elapsed() >= Duration::from_millis(40));
    assert_eq!(t.resolve("127.0.0.1"), Err(BudgetExpired));
    assert_eq!(
        t.get(request(listen().local_addr().unwrap())).unwrap_err(),
        BudgetExpired
    );
}
#[test]
fn slow() {
    for data in [
        b"".as_slice(),
        b"H",
        b"HTTP/1.1 200 OK\r\nX: ",
        b"HTTP/1.1 200 OK\r\n\r\n",
    ] {
        let mut r = serve(move |mut s| {
            receive(&mut s);
            let _ = s.write_all(data);
            for _ in 0..100 {
                thread::sleep(Duration::from_millis(10));
                if !data.is_empty() && s.write_all(b"T").is_err() {
                    break;
                }
            }
        });
        r.limit = 999;
        let mut t = NetTransport::new(Duration::from_millis(100));
        let start = Instant::now();
        assert_eq!(t.get(r).unwrap_err(), BudgetExpired);
        assert!(start.elapsed() < Duration::from_millis(700));
    }
}
#[test]
fn errors() {
    for e in [
        Resolution,
        Connection,
        Tls,
        BudgetExpired,
        HeadersTooLarge,
        InvalidHttp,
        InvalidRequest,
    ] {
        assert!(e.to_string().ends_with('.'));
    }
    let r = request(listen().local_addr().unwrap());
    assert_eq!(NetTransport::new(SECOND).get(r).unwrap_err(), Connection);
}

#[test]
fn unsafe_fields() {
    let l = listen();
    for pair in [
        ("Host", "other.invalid"),
        ("X", "a\r\nb"),
        ("Bad Field", "test"),
    ] {
        let mut r = request(l.local_addr().unwrap());
        r.headers[0] = pair;
        assert_eq!(
            NetTransport::new(SECOND).get(r).unwrap_err(),
            InvalidRequest
        );
    }
    l.set_nonblocking(true).unwrap();
    assert!(l.accept().is_err());
}

#[test]
fn ascii_only_before_connect() {
    let listener = listen();
    let mut net = NetTransport::new(Duration::from_millis(300));
    for (host, path) in [("pin.invalid", "/é"), ("é.invalid", "/")] {
        let mut r = request(listener.local_addr().unwrap());
        r.host = host.into();
        r.path = path.into();
        assert_eq!(net.get(r).unwrap_err(), InvalidRequest);
    }
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
