use super::{Refusal::*, *};
use std::collections::BTreeMap;
use url::{Host, Position, Url};

fn fail<E>(url: &str, reason: Refusal<E>) -> FetchError<E> {
    FetchError {
        url: url.into(),
        reason,
    }
}
fn parse<E>(raw: &str, base: Option<&Url>, max: usize) -> Result<Url, FetchError<E>> {
    let context = base.map_or("<input>", Url::as_str);
    if raw.len() > max {
        return Err(fail(context, Extract(ExtractError::UrlTooLong)));
    }
    let mut u = Url::options().base_url(base).parse(raw).map_err(|_| {
        fail(
            context,
            if base.is_some() {
                InvalidLocation
            } else {
                InvalidUrl
            },
        )
    })?;
    if !u.username().is_empty() || u.password().is_some() {
        return Err(fail(context, Credentials));
    }
    if u.as_str().len() > max {
        return Err(fail(context, Extract(ExtractError::UrlTooLong)));
    }
    u.set_fragment(None);
    if base.is_some_and(|b| b.scheme() == "https") && u.scheme() == "http" {
        return Err(fail(u.as_str(), Downgrade));
    }
    Ok(u)
}
/// Fetch using a caller-supplied transport. Each call owns its address pins.
pub fn fetch<T: Transport>(
    url: &str,
    time: i64,
    l: &FetchLimits,
    f: &mut T,
) -> Result<FetchedPage, FetchError<T::Error>> {
    let mut session = Session::new(f, l);
    let mut chain = Vec::new();
    if l.robots < 512000
        || l.headers == 0
        || l.addresses == 0
        || crate::input::validate_limits(l.extract).is_err()
    {
        return Err(fail("<input>", Extract(ExtractError::InvalidLimits)));
    }
    let u = parse(url, None, l.extract.url)?;
    let (u, r) = session.follow(u, Some(&mut chain))?;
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
struct Session<'a, T> {
    f: &'a mut T,
    l: &'a FetchLimits,
    pins: BTreeMap<String, IpAddr>,
    files: BTreeMap<String, Vec<u8>>,
}
impl<'a, T: Transport> Session<'a, T> {
    fn new(f: &'a mut T, l: &'a FetchLimits) -> Self {
        Self {
            f,
            l,
            pins: BTreeMap::new(),
            files: BTreeMap::new(),
        }
    }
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
            let address = self.pin(&u).map_err(|e| fail(u.as_str(), e))?;
            let limit = if let Some(c) = &mut chain {
                c.push(u.to_string());
                self.permit(&u).map_err(|e| fail(u.as_str(), e))?;
                self.l.extract.page
            } else {
                self.l.robots
            };
            let req = request(&u, address, limit, self.l.headers);
            let r = self.f.get(req).map_err(|e| fail(u.as_str(), Get(e)))?;
            let location =
                headers::validate(&r, self.l.headers).map_err(|e| fail(u.as_str(), e))?;
            if !matches!(r.status, 301 | 302 | 303 | 307 | 308) {
                return Ok((u, r));
            }
            u = redirect(&u, location, &mut left, self.l.extract.url)?;
        }
    }
    fn permit(&mut self, u: &Url) -> Result<(), Refusal<T::Error>> {
        // A redirected file governs the requesting origin, not its final URL.
        let origin = &u[..Position::BeforePath];
        let data = if let Some(file) = self.files.get(origin) {
            file
        } else {
            let file = self.robots_file(u)?;
            self.files.entry(origin.to_owned()).or_insert(file)
        };
        if robots::allowed(data, &u[Position::BeforePath..]) {
            Ok(())
        } else {
            Err(Disallowed)
        }
    }
    fn robots_file(&mut self, u: &Url) -> Result<Vec<u8>, Refusal<T::Error>> {
        let start =
            parse("/robots.txt", Some(u), self.l.extract.url).map_err(|e| Robots(Box::new(e)))?;
        let (end, r) = self.follow(start, None).map_err(|e| Robots(Box::new(e)))?;
        match r.status {
            400..=499 => Ok(Vec::new()),
            200 => Ok(robots::complete_lines(&r, self.l.robots).to_vec()),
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

fn redirect<E>(
    u: &Url,
    location: Option<&str>,
    left: &mut usize,
    max: usize,
) -> Result<Url, FetchError<E>> {
    *left = left
        .checked_sub(1)
        .ok_or_else(|| fail(u.as_str(), RedirectLimit))?;
    let raw = location.ok_or_else(|| fail(u.as_str(), MissingLocation))?;
    if raw.is_empty() {
        return Err(fail(u.as_str(), InvalidLocation));
    }
    parse(raw, Some(u), max)
}
