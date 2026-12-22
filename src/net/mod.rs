use crate::{Request, Response, Transport};
use NetError::*;
use std::{net::IpAddr, time::Duration};
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum NetError {
    Resolution,
    Connection,
    Tls,
    BudgetExpired,
    HeadersTooLarge,
    InvalidHttp,
    InvalidRequest,
}
impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for NetError {}
pub struct NetTransport;
impl NetTransport {
    pub fn new(_: Duration) -> Self {
        Self
    }
    fn lookup(
        &mut self,
        _: impl FnOnce() -> Vec<IpAddr> + Send + 'static,
    ) -> Result<Vec<IpAddr>, NetError> {
        Err(Resolution)
    }
    fn fixture() -> Self {
        Self
    }
}
impl Transport for NetTransport {
    type Error = NetError;
    fn resolve(&mut self, _: &str) -> Result<Vec<IpAddr>, NetError> {
        Err(Resolution)
    }
    fn get(&mut self, _: Request) -> Result<Response, NetError> {
        Err(Connection)
    }
}
#[cfg(test)]
mod tests;
