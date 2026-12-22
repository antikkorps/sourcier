use super::*;
use rustls::{ClientConfig, pki_types::ServerName};
use std::{io::Read, net::SocketAddr, sync::Arc};
use ureq::{
    Agent, Error,
    config::Config,
    http::Uri,
    unversioned::{
        resolver::{ResolvedSocketAddrs, Resolver},
        transport::{ConnectionDetails, Connector, NextTimeout},
    },
};

#[derive(Debug)]
struct Pin(SocketAddr);
impl Resolver for Pin {
    fn resolve(&self, _: &Uri, _: &Config, _: NextTimeout) -> Result<ResolvedSocketAddrs, Error> {
        let mut out = self.empty();
        out.push(self.0);
        Ok(out)
    }
}
#[derive(Debug)]
struct Dial {
    budget: Budget,
    limit: usize,
    tls: Option<(ServerName<'static>, Arc<ClientConfig>)>,
}
impl Connector<()> for Dial {
    type Out = wire::Wire;
    fn connect(&self, d: &ConnectionDetails, _: Option<()>) -> Result<Option<Self::Out>, Error> {
        let peer = d.addrs.first().ok_or(Error::Other(Box::new(Connection)))?;
        let stream = socket::open(*peer, self.budget, self.tls.as_ref()).map_err(other)?;
        Ok(Some(wire::Wire::new(
            stream,
            self.limit,
            self.tls.is_some(),
        )))
    }
}
pub(super) fn other(e: NetError) -> Error {
    Error::Other(Box::new(e))
}
fn classify(e: Error) -> NetError {
    match e {
        Error::Other(e) => e.downcast_ref().copied().unwrap_or(InvalidHttp),
        Error::LargeResponseHeader(..) => HeadersTooLarge,
        Error::Timeout(_) => BudgetExpired,
        _ => InvalidHttp,
    }
}
fn uri(r: &Request) -> Result<Uri, NetError> {
    let default = match r.scheme.as_str() {
        "http" => 80,
        "https" => 443,
        _ => return Err(InvalidRequest),
    };
    if r.header_limit == 0
        || r.host.is_empty()
        || !r.path.starts_with('/')
        || r.host.contains(['@', '/', '?', '#', '\\'])
        || r.path.contains('#')
        || r.host
            .bytes()
            .chain(r.path.bytes())
            .any(|b| !b.is_ascii() || b.is_ascii_control() || b == b' ')
    {
        return Err(InvalidRequest);
    }
    authority_uri(r, default)
}
fn authority_uri(r: &Request, default: u16) -> Result<Uri, NetError> {
    let port = r.address.port();
    let authority = if port == default {
        r.host.clone()
    } else {
        format!("{}:{port}", r.host)
    };
    let uri = Uri::builder()
        .scheme(r.scheme.as_str())
        .authority(authority)
        .path_and_query(r.path.as_str())
        .build()
        .map_err(|_| InvalidRequest)?;
    if uri.host() != Some(&r.host) {
        return Err(InvalidRequest);
    }
    Ok(uri)
}
pub(super) fn get(t: &NetTransport, r: Request) -> Result<Response, NetError> {
    let uri = uri(&r)?;
    for (name, value) in r.headers {
        if name.eq_ignore_ascii_case("host")
            || ureq::http::HeaderName::from_bytes(name.as_bytes()).is_err()
            || ureq::http::HeaderValue::from_bytes(value.as_bytes()).is_err()
        {
            return Err(InvalidRequest);
        }
    }
    let agent = build(dial(t, &r)?, r.address);
    let mut req = agent.get(uri);
    for (name, value) in r.headers {
        req = req.header(name, value);
    }
    response(req.call().map_err(classify)?, r.limit)
}
fn dial(t: &NetTransport, r: &Request) -> Result<Dial, NetError> {
    let tls = if r.scheme == "https" {
        let host = r.host.trim_start_matches('[').trim_end_matches(']');
        Some((
            ServerName::try_from(host.to_owned()).map_err(|_| InvalidRequest)?,
            t.config()?,
        ))
    } else {
        None
    };
    Ok(Dial {
        budget: t.budget,
        limit: r.header_limit,
        tls,
    })
}
fn build(dial: Dial, address: SocketAddr) -> Agent {
    use ureq::config::AutoHeaderValue;
    let config = Agent::config_builder()
        .user_agent(AutoHeaderValue::None)
        .accept(AutoHeaderValue::None)
        .accept_encoding(AutoHeaderValue::None)
        .proxy(None)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        .max_response_header_size(dial.limit)
        .build();
    Agent::with_parts(config, dial, Pin(address))
}
fn response(
    mut response: ureq::http::Response<ureq::Body>,
    limit: usize,
) -> Result<Response, NetError> {
    let headers = response
        .headers()
        .iter()
        .map(|(k, v)| (k.to_string(), v.as_bytes().to_vec()))
        .collect();
    let mut body = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take((limit as u64).saturating_add(1))
        .read_to_end(&mut body)
        .map_err(|_| InvalidHttp)?;
    let cut = body.len() > limit;
    body.truncate(limit);
    Ok(Response {
        status: response.status().as_u16(),
        headers,
        body,
        cut,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fragment() {
        let mut r = crate::net::tests::request("127.0.0.1:80".parse().unwrap());
        r.path = "/a#b".into();
        assert_eq!(uri(&r), Err(InvalidRequest));
        r.path = "/a%23b".into();
        assert_eq!(uri(&r).unwrap().path(), "/a%23b");
    }
}
