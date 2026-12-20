//! Requests over the network, with `ureq`, and rustls for HTTPS.

use std::sync::Arc;
use std::time::Duration;

use ureq::tls::{TlsConfig, TlsProvider};

use crate::{Answer, Transport};

/// The most an answer may hold: far more than a note, enough for most
/// attachments, and a bound on what a node can make the client hold.
const MOST: u64 = 256 * 1024 * 1024;

/// Requests over HTTP and HTTPS, HTTPS checked against Mozilla's root
/// certificates. Redirects aren't followed: a node never sends one, and
/// following one could carry the token elsewhere.
pub struct Http {
    agent: ureq::Agent,
}

impl Http {
    pub fn new() -> Http {
        // Given to ureq outright, so no default a program installs for
        // itself takes its place.
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(crypto()))
            .build();
        let config = ureq::Agent::config_builder()
            .tls_config(tls)
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(60)))
            .build();
        Http { agent: config.into() }
    }
}

/// HTTPS's cryptography: AWS-LC, whose first offer is post-quantum key
/// exchange, X25519 with ML-KEM-768, so traffic recorded now can't be read
/// once quantum computers can break X25519 alone.
fn crypto() -> rustls::crypto::CryptoProvider {
    rustls::crypto::aws_lc_rs::default_provider()
}

impl Default for Http {
    fn default() -> Http {
        Http::new()
    }
}

impl Transport for Http {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Answer, String> {
        let mut request = self.agent.get(url);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        let mut response = request.call().map_err(|err| err.to_string())?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| Some((name.as_str().to_string(), value.to_str().ok()?.to_string())))
            .collect();
        let body = response.body_mut().with_config().limit(MOST).read_to_vec().map_err(|err| err.to_string())?;
        Ok(Answer { status, headers, body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_post_quantum_key_exchange_first() {
        assert_eq!(crypto().kx_groups[0].name(), rustls::NamedGroup::X25519MLKEM768);
    }
}
