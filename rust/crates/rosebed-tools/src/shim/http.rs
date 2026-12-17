//! HTTP(S) downloads for the tools, backed by `ureq` (the Rust counterpart of
//! Zig's `std.http.Client`; Rust's std has no HTTP/TLS client).
//!
//! This keeps the shape of the Zig helper (`fetchAlloc(gpa, client, url)`):
//! GET the URL, follow redirects, fail unless the transfer succeeded, and
//! return the whole body.

#[derive(Debug)]
pub enum Error {
    HttpRequestFailed,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::HttpRequestFailed => write!(f, "HTTP request failed"),
        }
    }
}

impl std::error::Error for Error {}

/// Mirrors `std.http.Client` (a `ureq` agent with a connection pool).
pub struct Client {
    agent: ureq::Agent,
}

impl Client {
    pub fn init() -> Client {
        // native-tls is never picked as a default provider, so select it
        // explicitly (ureq's default provider is rustls).
        let config = ureq::config::Config::builder()
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::NativeTls)
                    .build(),
            )
            .build();
        Client {
            agent: config.new_agent(),
        }
    }

    /// Mirrors `Client.fetch`: follows redirects and treats a non-2xx status
    /// as an error (ureq reports 4xx/5xx responses as errors by default).
    pub fn fetch(&mut self, url: &str) -> Result<Vec<u8>, Error> {
        let mut response = self
            .agent
            .get(url)
            .call()
            .map_err(|_| Error::HttpRequestFailed)?;
        response
            .body_mut()
            .read_to_vec()
            .map_err(|_| Error::HttpRequestFailed)
    }
}

/// Port of the tools' `fetchAlloc`: collect the response body into memory.
pub fn fetch_alloc(client: &mut Client, url: &str) -> Result<Vec<u8>, Error> {
    client.fetch(url)
}

