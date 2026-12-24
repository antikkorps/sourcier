use super::*;
use crate::{FetchLimits, Limits, Refusal, fetch};
struct Local(NetTransport, SocketAddr, usize, usize);
impl Transport for Local {
    type Error = NetError;
    fn resolve(&mut self, _: &str) -> Result<Vec<IpAddr>, NetError> {
        self.2 += 1;
        Ok(vec!["8.8.8.8".parse().unwrap()])
    }
    fn get(&mut self, mut r: Request) -> Result<Response, NetError> {
        assert_eq!(r.address.ip().to_string(), "8.8.8.8");
        self.3 += 1;
        r.address = self.1;
        self.0.get(r)
    }
}
fn limits(port: u16) -> FetchLimits {
    let mut limits = FetchLimits::new(
        Limits {
            page: 1024,
            url: 256,
            passage: 128,
            depth: 32,
            attributes: 128,
            links: 10000,
        },
        2,
    );
    limits.allowed.push(("http".into(), port));
    limits
}
#[test]
fn end_to_end() {
    let l = listen();
    let addr = l.local_addr().unwrap();
    let port = addr.port();
    let limits = limits(port);
    let mut t = Local(NetTransport::new(SECOND), addr, 0, 0);
    assert!(matches!(
        fetch(&format!("http://{addr}/"), 0, &limits, &mut t.0)
            .unwrap_err()
            .reason,
        Refusal::NonPublic
    ));
    let server = thread::spawn(move || {
        for path in ["/robots.txt", "/"] {
            let (mut s, _) = l.accept().unwrap();
            assert!(receive(&mut s).starts_with(format!("GET {path} ").as_bytes()));
            s.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 2\r\n\r\nok",
            )
            .unwrap();
        }
    });
    assert_eq!(
        fetch(&format!("http://pin.invalid:{port}/"), 0, &limits, &mut t)
            .unwrap()
            .bytes,
        b"ok"
    );
    server.join().unwrap();
    assert_eq!((t.2, t.3), (1, 2));
}
