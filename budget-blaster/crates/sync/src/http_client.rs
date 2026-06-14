use std::sync::OnceLock;
use std::time::Duration;

static CLIENT: OnceLock<reqwest::blocking::Client> = OnceLock::new();

/// Shared blocking HTTP client for outbound sync calls (Schedualizer, RemoteDexter).
///
/// These are small local-network POSTs that should complete quickly; a short
/// timeout prevents a missing or unresponsive peer from stalling a pipeline run.
pub fn http_client() -> &'static reqwest::blocking::Client {
    CLIENT.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new())
    })
}
