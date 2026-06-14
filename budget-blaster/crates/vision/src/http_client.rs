use std::sync::OnceLock;
use std::time::Duration;

static CLIENT: OnceLock<reqwest::blocking::Client> = OnceLock::new();

/// Shared blocking HTTP client for vision OCR calls.
///
/// OCR runs against a local GGUF vision model, which can take a while to encode
/// the image and generate a response. The timeout is generous to allow slow
/// local inference, but finite so a hung model can never stall the server's
/// request loop forever.
pub fn http_client() -> &'static reqwest::blocking::Client {
    CLIENT.get_or_init(|| {
        reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(180))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new())
    })
}
