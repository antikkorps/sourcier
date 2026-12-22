use super::*;

#[test]
fn across_calls() {
    let mut t = NetTransport::new(Duration::from_millis(120));
    t.resolve("127.0.0.1").unwrap();
    let mut r = serve(|_s| thread::sleep(SECOND));
    r.scheme = "https".into();
    assert_eq!(t.get(r).unwrap_err(), BudgetExpired);
    assert_eq!(t.resolve("127.0.0.1"), Err(BudgetExpired));
}

#[test]
fn second_get_uses_remaining_time() {
    let mut transport = NetTransport::new(Duration::from_millis(500));
    let first = serve(|mut s| {
        receive(&mut s);
        s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
    });
    assert_eq!(transport.get(first).unwrap().status, 200);
    let second = serve(|mut s| {
        receive(&mut s);
        thread::sleep(SECOND);
    });
    // Simulate time spent by the caller without slowing down the suite.
    transport.budget.0 = Instant::now() - Duration::from_millis(400);
    let start = Instant::now();
    assert_eq!(transport.get(second).unwrap_err(), BudgetExpired);
    assert!(
        start.elapsed() < Duration::from_millis(300),
        "second GET took {:?}",
        start.elapsed()
    );
}
