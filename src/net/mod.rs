use crate::{Request, Response, Transport};
use NetError::*;
use std::{
    net::{IpAddr, ToSocketAddrs},
    sync::mpsc,
    time::{Duration, Instant},
};
mod chunk;
mod client;
mod socket;
#[cfg(test)]
mod tests;
mod wire;

/// The failed operation of a single network fetch.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum NetError {
    /// Lookup failed or the 64-call cap was reached.
    Resolution,
    /// The TCP connection could not be established.
    Connection,
    /// TLS negotiation or peer verification failed.
    Tls,
    /// The shared monotonic deadline passed.
    BudgetExpired,
    /// The response exceeded the byte or field count limit.
    HeadersTooLarge,
    /// The peer sent an invalid or incomplete HTTP response.
    InvalidHttp,
    /// The request could not be serialized safely.
    InvalidRequest,
}
impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Resolution => "Name resolution failed or reached its limit.",
            Connection => "The connection failed.",
            Tls => "The TLS handshake failed.",
            BudgetExpired => "The fetch exceeded its time budget.",
            HeadersTooLarge => "The response headers are too large.",
            InvalidHttp => "The HTTP response is invalid or incomplete.",
            InvalidRequest => "The request cannot be sent.",
        })
    }
}
impl std::error::Error for NetError {}

#[derive(Clone, Copy, Debug)]
struct Budget(Instant, Duration);
impl Budget {
    fn left(self) -> Result<Duration, NetError> {
        self.1
            .checked_sub(self.0.elapsed())
            .filter(|v| !v.is_zero())
            .ok_or(BudgetExpired)
    }
}

/// One fetch, including robots and redirects. Construct a fresh instance per call.
/// Direct calls to get bypass address policy. Use [crate::fetch] for untrusted URLs.
/// Each head permits 128 fields. All heads share the request's byte limit.
/// Chunk size lines, including extensions and CRLF, are limited to 8 KiB.
/// A system resolver thread may outlive its deadline. Late results are discarded.
pub struct NetTransport {
    budget: Budget,
    origin: Instant,
    per_page: Duration,
    remaining: u8,
    #[cfg(test)]
    fixture: bool,
}
impl NetTransport {
    /// Start the shared deadline now. At most 64 resolutions may be attempted.
    pub fn new(budget: Duration) -> Self {
        Self {
            budget: Budget(Instant::now(), budget),
            origin: Instant::now(),
            per_page: budget,
            remaining: 64,
            #[cfg(test)]
            fixture: false,
        }
    }
    #[cfg(test)]
    fn fixture() -> Self {
        Self {
            fixture: true,
            ..Self::new(Duration::from_secs(3))
        }
    }
    fn lookup(
        &mut self,
        job: impl FnOnce() -> Result<Vec<IpAddr>, NetError> + Send + 'static,
    ) -> Result<Vec<IpAddr>, NetError> {
        self.budget.left()?;
        self.remaining = self.remaining.checked_sub(1).ok_or(Resolution)?;
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .spawn(move || {
                let _ = tx.send(job());
            })
            .map_err(|_| Resolution)?;
        let result = rx.recv_timeout(self.budget.left()?).map_err(|e| match e {
            mpsc::RecvTimeoutError::Timeout => BudgetExpired,
            _ => Resolution,
        });
        self.budget.left()?;
        result?
    }
}
impl Transport for NetTransport {
    type Error = NetError;
    fn resolve(&mut self, host: &str) -> Result<Vec<IpAddr>, NetError> {
        let host = host.to_owned();
        self.lookup(move || {
            (host.as_str(), 0)
                .to_socket_addrs()
                .map(|a| a.map(|s| s.ip()).collect())
                .map_err(|_| Resolution)
        })
    }
    fn get(&mut self, r: Request) -> Result<Response, NetError> {
        self.budget.left()?;
        let result = client::get(self, r);
        self.budget.left()?;
        result
    }
}
mod explore;
