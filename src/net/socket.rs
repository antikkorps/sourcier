use super::*;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned, pki_types::ServerName};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    sync::Arc,
};

#[derive(Debug)]
struct Timed(TcpStream, Budget);
impl Timed {
    fn left(&self) -> io::Result<Duration> {
        self.1.left().map_err(|_| io::ErrorKind::TimedOut.into())
    }
}
impl Read for Timed {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        self.0.set_read_timeout(Some(self.left()?))?;
        self.0.read(out)
    }
}
impl Write for Timed {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.0.set_write_timeout(Some(self.left()?))?;
        self.0.write(data)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
pub(super) trait Stream: Read + Write + Send + Sync + std::fmt::Debug {}
impl Stream for Timed {}
impl Stream for StreamOwned<ClientConnection, Timed> {}

pub(super) fn open(
    address: SocketAddr,
    budget: Budget,
    tls: Option<&(ServerName<'static>, Arc<ClientConfig>)>,
) -> Result<Box<dyn Stream>, NetError> {
    let socket = TcpStream::connect_timeout(&address, budget.left()?).map_err(|_| Connection)?;
    let mut timed = Timed(socket, budget);
    let Some((name, cfg)) = tls else {
        return Ok(Box::new(timed));
    };
    let mut conn = ClientConnection::new(cfg.clone(), name.clone()).map_err(|_| Tls)?;
    conn.complete_io(&mut timed).map_err(|_| Tls)?;
    Ok(Box::new(StreamOwned::new(conn, timed)))
}

impl NetTransport {
    pub(super) fn config(&self) -> Result<Arc<ClientConfig>, NetError> {
        let builder = ClientConfig::builder_with_provider(
            rustls::crypto::aws_lc_rs::default_provider().into(),
        )
        .with_safe_default_protocol_versions()
        .map_err(|_| Tls)?;
        #[cfg(test)]
        if self.fixture {
            let mut roots = RootCertStore::empty();
            roots
                .add(include_bytes!("tests/fixtures/ca.der").as_slice().into())
                .map_err(|_| Tls)?;
            let mut config = builder.with_root_certificates(roots).with_no_client_auth();
            config.time_provider = Arc::new(Fixed);
            return Ok(Arc::new(config));
        }
        let roots = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        Ok(Arc::new(
            builder.with_root_certificates(roots).with_no_client_auth(),
        ))
    }
}
#[cfg(test)]
#[derive(Debug)]
struct Fixed;
#[cfg(test)]
impl rustls::time_provider::TimeProvider for Fixed {
    fn current_time(&self) -> Option<rustls::pki_types::UnixTime> {
        Some(rustls::pki_types::UnixTime::since_unix_epoch(
            Duration::from_secs(1800000000),
        ))
    }
}
