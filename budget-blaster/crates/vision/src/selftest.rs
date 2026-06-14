use core::config::AppConfig;
use core::types::AccountBalance;
use crate::http_client::http_client;
use crate::request::build_ocr_request;
use std::io::Cursor;

const SELFTEST_PROMPT: &str =
    "This is a blank test image. Reply with a short JSON object. This call only checks \
     that the vision endpoint accepts image input.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrStatus {
    /// The endpoint accepted the image and replied in the expected OCR protocol.
    Functional,
    /// The endpoint responded, but not in a recognizable OCR/vision shape.
    Reachable,
    /// Could not reach the endpoint at all.
    Unreachable,
}

impl OcrStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            OcrStatus::Functional => "functional",
            OcrStatus::Reachable => "reachable",
            OcrStatus::Unreachable => "unreachable",
        }
    }
}

#[derive(Debug, Clone)]
pub struct OcrSelfTest {
    pub status: OcrStatus,
    pub detail: String,
}

impl OcrSelfTest {
    pub fn to_json(&self) -> String {
        format!(
            "{{\"ocr\":\"{}\",\"detail\":{}}}",
            self.status.as_str(),
            serde_json::to_string(&self.detail).unwrap_or_else(|_| "\"\"".to_string())
        )
    }
}

/// Send a tiny generated image to the configured vision OCR endpoint and classify
/// whether the multimodal pipeline actually works — a deeper check than the bare
/// reachability probe in `health`.
///
/// NOTE: a `Functional` result means the endpoint accepts image input and replies in
/// protocol; it cannot prove the model truly "saw" the blank image. Confirm real
/// extraction with an actual screenshot. The endpoint must be backed by a multimodal
/// GGUF model with an mmproj projector — a text-only model cannot read screenshots.
pub fn run_ocr_selftest(config: &AppConfig) -> OcrSelfTest {
    let bytes = test_image_png();
    let request = build_ocr_request(&bytes, &config.model.model_name, Some(SELFTEST_PROMPT), "image/png");
    let body = match serde_json::to_string(&request) {
        Ok(b) => b,
        Err(e) => {
            return OcrSelfTest {
                status: OcrStatus::Unreachable,
                detail: format!("could not build request: {e}"),
            }
        }
    };

    let response = http_client()
        .post(&config.endpoints.vision_ocr_url)
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .and_then(|r| r.text());

    match response {
        Ok(text) => {
            let (status, detail) = classify_selftest(&text);
            OcrSelfTest { status, detail }
        }
        Err(e) => OcrSelfTest {
            status: OcrStatus::Unreachable,
            detail: format!("could not reach {}: {}", config.endpoints.vision_ocr_url, e),
        },
    }
}

/// Classify an OCR endpoint response body. Split out so it can be unit-tested
/// without a live server.
pub fn classify_selftest(body: &str) -> (OcrStatus, String) {
    let value: serde_json::Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => {
            let preview: String = body.chars().take(80).collect();
            return (OcrStatus::Reachable, format!("endpoint up but returned non-JSON: {preview}"));
        }
    };

    if let Some(err) = value.get("error").and_then(|e| e.as_str()) {
        return match err {
            "unreadable_image" | "ambiguous_data" | "unsupported_format" => (
                OcrStatus::Functional,
                format!("vision pipeline responded with '{err}' on the blank test image — endpoint is working"),
            ),
            other => (OcrStatus::Reachable, format!("endpoint returned error '{other}'")),
        };
    }

    if serde_json::from_value::<AccountBalance>(value.clone()).is_ok() {
        return (OcrStatus::Functional, "endpoint returned a structured AccountBalance".to_string());
    }

    let has_chat_content = value
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .is_some();

    if has_chat_content {
        (OcrStatus::Functional, "endpoint accepted the image and returned a chat completion".to_string())
    } else {
        (
            OcrStatus::Reachable,
            "endpoint responded but not in the expected OCR/vision format (is a multimodal model loaded?)".to_string(),
        )
    }
}

fn test_image_png() -> Vec<u8> {
    let img = image::RgbImage::from_pixel(8, 8, image::Rgb([255u8, 255, 255]));
    let dynimg = image::DynamicImage::ImageRgb8(img);
    let mut buf = Vec::new();
    let _ = dynimg.write_to(&mut Cursor::new(&mut buf), image::ImageFormat::Png);
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_chat_completion_is_functional() {
        let body = r#"{"choices":[{"message":{"content":"hello"}}]}"#;
        assert_eq!(classify_selftest(body).0, OcrStatus::Functional);
    }

    #[test]
    fn classify_account_balance_is_functional() {
        let body = r#"{"account_name":"Checking","balance":100.0,"transactions":[],"confidence":"high"}"#;
        assert_eq!(classify_selftest(body).0, OcrStatus::Functional);
    }

    #[test]
    fn classify_known_ocr_error_is_functional() {
        assert_eq!(classify_selftest(r#"{"error":"unreadable_image"}"#).0, OcrStatus::Functional);
    }

    #[test]
    fn classify_internal_error_is_reachable() {
        assert_eq!(classify_selftest(r#"{"error":"internal_error"}"#).0, OcrStatus::Reachable);
    }

    #[test]
    fn classify_non_json_is_reachable() {
        assert_eq!(classify_selftest("<html>502 Bad Gateway</html>").0, OcrStatus::Reachable);
    }

    #[test]
    fn classify_unexpected_json_is_reachable() {
        assert_eq!(classify_selftest(r#"{"foo":"bar"}"#).0, OcrStatus::Reachable);
    }

    #[test]
    fn generated_test_image_is_valid_png() {
        let bytes = test_image_png();
        assert!(bytes.len() > 8);
        assert_eq!(&bytes[0..4], &[0x89, 0x50, 0x4E, 0x47]); // PNG signature
    }
}
