use super::{Refusal::*, *};
use std::collections::BTreeMap;
use url::{Host, Position, Url};

pub(super) fn fail<E>(url: &str, reason: Refusal<E>) -> FetchError<E> {
    FetchError {
        url: url.into(),
        reason,
    }
}
pub(super) use super::target::parse;
use super::target::redirect;
/// Fetch using a caller-supplied transport. Each call owns its address pins.
pub fn fetch<T: Transport>(
    url: &str,
    time: i64,
    l: &FetchLimits,
    f: &mut T,
) -> Result<FetchedPage, FetchError<T::Error>> {
    valid(l).map_err(|e| fail("<input>", Extract(e)))?;
    let u = parse(url, None, l.extract.url)?;
    let (u, r, chain) = read(u, l, f, &mut (), &mut robots::Files::new(), None)?;
    page(u, r, chain, time, l)
}
pub(super) fn valid(l: &FetchLimits) -> Result<(), ExtractError> {
    if l.robots < 512000 || l.headers == 0 || l.addresses == 0 {
        return Err(ExtractError::InvalidLimits);
    }
    crate::input::validate_limits(l.extract)
}
pub(super) trait Gate<T: Transport> {
    fn visit(&mut self, _: &T, _: &Url, _: bool) -> Result<(), Refusal<T::Error>> {
        Ok(())
    }
    fn rules(&mut self, _: &Url, _: &mut robots::Rules) -> Result<(), Refusal<T::Error>> {
        Ok(())
    }
    fn send(&mut self, t: &mut T, req: Request) -> Result<Response, Refusal<T::Error>> {
        t.get(req).map_err(Get)
    }
}
impl<T: Transport> Gate<T> for () {}
pub(super) fn read<T: Transport>(
    u: Url,
    l: &FetchLimits,
    f: &mut T,
    gate: &mut dyn Gate<T>,
    files: &mut robots::Files,
    map: Option<usize>,
) -> Result<(Url, Response, Vec<String>), FetchError<T::Error>> {
    let mut session = Session {
        f,
        l,
        gate,
        map,
        pins: BTreeMap::new(),
        files,
    };
    let mut chain = Vec::new();
    let (u, r) = session.follow(u, Some(&mut chain))?;
    Ok((u, r, chain))
}
pub(super) fn page<E>(
    u: Url,
    r: Response,
    chain: Vec<String>,
    time: i64,
    l: &FetchLimits,
) -> Result<FetchedPage, FetchError<E>> {
    let (kind, charset) = headers::page(&r, l.extract.page).map_err(|e| fail(u.as_str(), e))?;
    Ok(FetchedPage {
        kind,
        charset: charset.map(str::to_owned),
        url: u.into(),
        bytes: r.body,
        chain,
        retrieved_at: time,
    })
}
struct Session<'a, T: Transport> {
    gate: &'a mut dyn Gate<T>,
    map: Option<usize>,
    f: &'a mut T,
    l: &'a FetchLimits,
    pins: BTreeMap<String, IpAddr>,
    files: &'a mut robots::Files,
}
impl<'a, T: Transport> Session<'a, T> {
    fn port(&self, u: &Url) -> Result<u16, Refusal<T::Error>> {
        if !matches!(u.scheme(), "https" | "http")
            || !self.l.allowed.iter().any(|(s, _)| s == u.scheme())
        {
            return Err(Scheme);
        }
        let port = u.port_or_known_default().ok_or(Port)?;
        if !self
            .l
            .allowed
            .iter()
            .any(|(s, p)| s == u.scheme() && *p == port)
        {
            return Err(Port);
        }
        Ok(port)
    }
    fn pin(&mut self, u: &Url) -> Result<SocketAddr, Refusal<T::Error>> {
        let port = self.port(u)?;
        let host = u.host_str().ok_or(InvalidUrl)?;
        if let Some(ip) = self.pins.get(host) {
            return Ok(SocketAddr::new(*ip, port));
        }
        let ips = match u.host().ok_or(InvalidUrl)? {
            Host::Domain(name) => self.f.resolve(name).map_err(Resolve)?,
            Host::Ipv4(v) => vec![v.into()],
            Host::Ipv6(v) => vec![v.into()],
        };
        if ips.len() > self.l.addresses {
            return Err(TooMany);
        }
        if !ips.iter().copied().all(address::public) {
            return Err(NonPublic);
        }
        let ip = *ips.first().ok_or(Empty)?;
        self.pins.insert(host.into(), ip);
        Ok(SocketAddr::new(ip, port))
    }
    fn follow(
        &mut self,
        mut u: Url,
        mut chain: Option<&mut Vec<String>>,
    ) -> Result<(Url, Response), FetchError<T::Error>> {
        let mut left = if chain.is_some() { self.l.redirects } else { 5 };
        loop {
            let r = self.hop(&u, chain.as_deref_mut())?;
            let location =
                headers::validate(&r, self.l.headers).map_err(|e| fail(u.as_str(), e))?;
            if !matches!(r.status, 301 | 302 | 303 | 307 | 308) {
                return Ok((u, r));
            }
            u = redirect(&u, location, &mut left, self.l.extract.url)?;
        }
    }
    fn hop(
        &mut self,
        u: &Url,
        mut chain: Option<&mut Vec<String>>,
    ) -> Result<Response, FetchError<T::Error>> {
        self.gate
            .visit(self.f, u, chain.is_some())
            .map_err(|e| fail(u.as_str(), e))?;
        let address = self.pin(u).map_err(|e| fail(u.as_str(), e))?;
        let limit = if let Some(c) = chain.as_mut() {
            c.push(u.to_string());
            self.permit(u).map_err(|e| fail(u.as_str(), e))?;
            self.map.unwrap_or(self.l.extract.page)
        } else {
            self.l.robots
        };
        let mut req = request(u, address, limit, self.l.headers);
        if chain.is_some() && self.map.is_some() {
            req.headers[1].1 = "application/xml, text/xml";
        }
        self.gate.send(self.f, req).map_err(|e| fail(u.as_str(), e))
    }
    fn permit(&mut self, u: &Url) -> Result<(), Refusal<T::Error>> {
        // A redirected file governs the requesting origin, not its final URL.
        let origin = &u[..Position::BeforePath];
        if !self.files.contains_key(origin) {
            // A failed read leaves a denial in place for the rest of the run.
            self.files.insert(origin.to_owned(), None);
            let rules = self.robots_file(u)?;
            self.files.insert(origin.to_owned(), Some(rules));
        }
        let rules = self
            .files
            .get_mut(origin)
            .and_then(Option::as_mut)
            .ok_or(Disallowed)?;
        self.gate.rules(u, rules)?;
        if rules.allowed(&u[Position::BeforePath..]) {
            Ok(())
        } else {
            Err(Disallowed)
        }
    }
    fn robots_file(&mut self, u: &Url) -> Result<robots::Rules, Refusal<T::Error>> {
        let start =
            parse("/robots.txt", Some(u), self.l.extract.url).map_err(|e| Robots(Box::new(e)))?;
        let (end, r) = self.follow(start, None).map_err(|e| Robots(Box::new(e)))?;
        match r.status {
            400..=499 => Ok(robots::Rules::default()),
            200 => Ok(robots::rules(robots::complete_lines(&r, self.l.robots))),
            s => Err(Robots(Box::new(fail(end.as_str(), Status(s))))),
        }
    }
}
fn request(u: &Url, address: SocketAddr, limit: usize, header_limit: usize) -> Request {
    Request {
        address,
        scheme: u.scheme().into(),
        host: u.host_str().unwrap_or_default().into(),
        path: u[Position::BeforePath..].into(),
        limit,
        header_limit,
        headers: [
            (
                "User-Agent",
                concat!(
                    "sourcier/",
                    env!("CARGO_PKG_VERSION"),
                    " (+",
                    env!("CARGO_PKG_REPOSITORY"),
                    ")"
                ),
            ),
            ("Accept", "text/html, text/plain;q=0.9"),
            ("Accept-Encoding", "identity"),
        ],
    }
}
