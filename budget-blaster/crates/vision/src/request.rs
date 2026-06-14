use base64::Engine;
use serde::Serialize;

pub const STRICT_PROMPT: &str =
    "Return ONLY a JSON object. No markdown. No code blocks. No explanation. \
     Required fields: \"account_name\" (string), \"balance\" (number), \
     \"transactions\" (array, each item has \"description\", \"amount\", \"date\"), \
     \"confidence\" (\"high\" or \"medium\" or \"low\"). \
     Example: {\"account_name\":\"Checking\",\"balance\":100.00,\"transactions\":[],\"confidence\":\"high\"}";

const DEFAULT_PROMPT: &str =
    "Extract the account name, current balance, and any visible transactions \
     from this screenshot. Return structured data.";

#[derive(Debug, Clone, Serialize)]
pub struct OcrRequest {
    pub model: String,
    pub messages: Vec<OcrMessage>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OcrMessage {
    pub role: String,
    pub content: Vec<OcrContent>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OcrContent {
    ImageUrl { image_url: ImageUrl },
    Text { text: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct ImageUrl {
    pub url: String,
}

pub fn build_ocr_request(
    image_bytes: &[u8],
    model_name: &str,
    prompt: Option<&str>,
    mime_type: &str,
) -> OcrRequest {
    let b64 = base64::engine::general_purpose::STANDARD.encode(image_bytes);
    let url = format!("data:{};base64,{}", mime_type, b64);
    let prompt_text = prompt.unwrap_or(DEFAULT_PROMPT).to_string();

    OcrRequest {
        model: model_name.to_string(),
        messages: vec![OcrMessage {
            role: "user".to_string(),
            content: vec![
                OcrContent::ImageUrl { image_url: ImageUrl { url } },
                OcrContent::Text { text: prompt_text },
            ],
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_uses_provided_mime_type() {
        let req = build_ocr_request(b"fake", "test-model", None, "image/jpeg");
        let content = &req.messages[0].content;
        if let OcrContent::ImageUrl { image_url } = &content[0] {
            assert!(image_url.url.starts_with("data:image/jpeg;base64,"));
        } else {
            panic!("first content item should be ImageUrl");
        }
    }

    #[test]
    fn request_uses_custom_prompt() {
        let req = build_ocr_request(b"x", "m", Some("my prompt"), "image/png");
        if let OcrContent::Text { text } = &req.messages[0].content[1] {
            assert_eq!(text, "my prompt");
        } else {
            panic!("second content item should be Text");
        }
    }

    #[test]
    fn strict_prompt_is_nonempty() {
        assert!(!STRICT_PROMPT.is_empty());
        assert!(STRICT_PROMPT.contains("JSON"));
    }
}
