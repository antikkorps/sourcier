use super::*;

#[derive(Default)]
pub(super) struct Fake(
    pub Vec<Request>,
    pub Option<NetError>,
    pub Option<(&'static str, bool)>,
);
impl Transport for &mut Fake {
    type Error = NetError;
    fn resolve(&mut self, _: &str) -> Result<Vec<IpAddr>, NetError> {
        Ok(vec!["8.8.8.8".parse().unwrap()])
    }
    fn get(&mut self, r: Request) -> Result<Response, NetError> {
        let (status, key, value) = match r.path.as_str() {
            "/robots.txt" => (200, "X", ""),
            "/a" => (302, "Location", "/b"),
            "/b" => (200, "Content-Type", "text/plain; charset=latin1"),
            _ => panic!(),
        };
        let robots = r.path == "/robots.txt";
        let html = self.2.is_some() && r.path == "/b";
        self.0.push(r);
        if let Some(e) = self.1 {
            return Err(e);
        }
        let body = match (self.2, robots) {
            (Some((_, false)), true) => vec![],
            (Some((body, _)), false) => body.as_bytes().to_vec(),
            (_, true) => b"Content-Signal: search=no".to_vec(),
            (_, false) => vec![233],
        };
        let value = if html { "text/html" } else { value };
        Ok(Response {
            status,
            headers: vec![(key.into(), value.as_bytes().to_vec())],
            body,
            cut: false,
        })
    }
}
