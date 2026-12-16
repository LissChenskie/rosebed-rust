//! PORT-STUB: `std.http.Client` is not ported and Rust's std has no HTTP/TLS
//! client, so this wraps the platform `curl` executable. It keeps the shape of
//! the Zig helper (`fetchAlloc(gpa, client, url)`): GET the URL, fail unless the
//! transfer succeeded, and return the whole body.

use std::process::Command;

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

/// Mirrors `std.http.Client`.
pub struct Client;

impl Client {
    pub fn init() -> Client {
        Client
    }

    /// Mirrors `Client.fetch`: follows redirects and treats a non-2xx status
    /// as an error (`curl -f`).
    pub fn fetch(&mut self, url: &str) -> Result<Vec<u8>, Error> {
        let output = Command::new("curl")
            .args(["-fsSL", "--", url])
            .output()
            .map_err(|_| Error::HttpRequestFailed)?;
        if !output.status.success() {
            return Err(Error::HttpRequestFailed);
        }
        Ok(output.stdout)
    }
}

/// Port of the tools' `fetchAlloc`: collect the response body into memory.
pub fn fetch_alloc(client: &mut Client, url: &str) -> Result<Vec<u8>, Error> {
    client.fetch(url)
}
