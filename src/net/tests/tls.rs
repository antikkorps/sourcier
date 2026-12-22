use super::*;
use rustls::{ServerConfig, ServerConnection, StreamOwned, pki_types::PrivatePkcs8KeyDer};
const OK: &[u8] = include_bytes!("fixtures/ok.der");
fn server(cert: &'static [u8], s: TcpStream) -> StreamOwned<ServerConnection, TcpStream> {
    let key = PrivatePkcs8KeyDer::from(include_bytes!("fixtures/key.der").as_slice());
    let cfg =
        ServerConfig::builder_with_provider(rustls::crypto::aws_lc_rs::default_provider().into())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.into()], key.into())
            .unwrap();
    StreamOwned::new(ServerConnection::new(cfg.into()).unwrap(), s)
}
fn tls(cert: &'static [u8], clean: bool) -> Request {
    let mut r = serve(move |s| {
        let mut s = server(cert, s);
        if s.conn.complete_io(&mut s.sock).is_err() {
            return;
        }
        receive(&mut s);
        s.write_all(b"HTTP/1.1 200 OK\r\n\r\nok").unwrap();
        if clean {
            s.conn.send_close_notify();
            s.flush().unwrap();
        }
    });
    r.scheme = "https".into();
    r
}
#[test]
fn certificates() {
    let mut t = NetTransport::fixture();
    assert_eq!(t.get(tls(OK, true)).unwrap().body, b"ok");
    assert_eq!(t.get(tls(OK, false)).unwrap_err(), InvalidHttp);
    for cert in [
        include_bytes!("fixtures/past.der").as_slice(),
        include_bytes!("fixtures/future.der"),
        include_bytes!("fixtures/self.der"),
        include_bytes!("fixtures/other.der"),
    ] {
        assert_eq!(t.get(tls(cert, true)).unwrap_err(), Tls);
    }
    let mut r = tls(OK, true);
    r.host = "wrong.invalid".into();
    assert_eq!(t.get(r).unwrap_err(), Tls);
    assert_eq!(
        NetTransport::new(SECOND).get(tls(OK, true)).unwrap_err(),
        Tls
    );
}
fn once(l: TcpListener, https: bool, close: bool, t: &mut NetTransport) {
    let address = l.local_addr().unwrap();
    let mut r = request(address);
    if https {
        r.scheme = "https".into();
    }
    let handle = thread::spawn(move || verify(l, https, close, address));
    let result = t.get(r);
    if close {
        assert!(result.is_err())
    } else {
        assert_eq!(result.unwrap().body, b"ok");
    }
    let l = handle.join().unwrap();
    l.set_nonblocking(true).unwrap();
    assert!(l.accept().is_err());
}
#[test]
fn pin() {
    if std::env::var_os("SOURCIER_PIN_CHILD").is_some() {
        let mut t = NetTransport::fixture();
        for https in [true, false] {
            let a = listen();
            let b = TcpListener::bind(("127.0.0.2", a.local_addr().unwrap().port())).unwrap();
            once(a, https, false, &mut t);
            once(b, https, false, &mut t);
        }
        once(listen(), true, true, &mut t);
        return;
    }
    let proxy = listen();
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    for k in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
        let v = format!("http://{}", proxy.local_addr().unwrap());
        cmd.env(k, &v).env(k.to_lowercase(), v);
    }
    let result = cmd
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .env("SOURCIER_PIN_CHILD", "1")
        .args(["--exact", "net::tests::tls::pin"])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    proxy.set_nonblocking(true).unwrap();
    assert!(proxy.accept().is_err());
}

fn verify(l: TcpListener, https: bool, close: bool, address: SocketAddr) -> TcpListener {
    let (s, _) = l.accept().unwrap();
    let bytes = if https {
        let mut s = server(OK, s);
        let b = receive(&mut s);
        assert_eq!(s.conn.server_name(), Some("pin.invalid"));
        if !close {
            s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                .unwrap();
        }
        b
    } else {
        let mut s = s;
        let b = receive(&mut s);
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
            .unwrap();
        b
    };
    assert_eq!(bytes,format!("GET /probe?q HTTP/1.1\r\nhost: pin.invalid:{}\r\nuser-agent: probe\r\naccept: text/html\r\naccept-encoding: identity\r\n\r\n",address.port()).as_bytes());
    l
}
