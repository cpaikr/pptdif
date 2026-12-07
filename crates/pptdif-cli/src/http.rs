//! Bounded GETs of release files from GitHub, shared by the update check
//! and `pptdif upgrade`.

use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GetError {
    /// No response: DNS, connection, TLS, timeout, or a refused redirect.
    Request,
    Status(u16),
    TooLarge,
    Interrupted,
}

/// GETs `url`, following GitHub's redirect to its asset host, within
/// `timeout` overall and reading at most `max_bytes`; `None` when the server
/// answers 404. Only a debug build's local test origin passes
/// `https_only: false`.
pub fn get(url: &str, https_only: bool, timeout: Duration, max_bytes: u64) -> Result<Option<Vec<u8>>, GetError> {
    let tls = ureq::tls::TlsConfig::builder()
        // The operating system's trust store, so TLS-inspecting proxies
        // trusted there work too.
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    let agent = ureq::Agent::config_builder()
        .user_agent(concat!("pptdif/", env!("CARGO_PKG_VERSION")))
        // Never follow a redirect off TLS.
        .https_only(https_only)
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .tls_config(tls)
        .build()
        .new_agent();
    let mut response = agent.get(url).call().map_err(|_| GetError::Request)?;
    match response.status().as_u16() {
        404 => Ok(None),
        200..=299 => response.body_mut().with_config().limit(max_bytes).read_to_vec().map(Some).map_err(|error| {
            if matches!(error, ureq::Error::BodyExceedsLimit(_)) { GetError::TooLarge } else { GetError::Interrupted }
        }),
        status => Err(GetError::Status(status)),
    }
}
