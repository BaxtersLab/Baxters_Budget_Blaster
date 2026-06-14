use core::config::AppConfig;
use core::error::BudgetError;
use core::types::AccountBalance;
use crate::ingest::{detect_mime_type, load_image_bytes, ImageInput};
use crate::request::{build_ocr_request, STRICT_PROMPT};

pub fn run_ocr(input: &ImageInput, config: &AppConfig) -> Result<AccountBalance, BudgetError> {
    let bytes = load_image_bytes(input)?;
    let mime = detect_mime_type(input);

    match attempt_ocr(&bytes, &config.model.model_name, &config.model.ocr_prompt, &config.endpoints.vision_ocr_url, mime) {
        Ok(ab) => Ok(ab),
        Err(BudgetError::ParseError(_)) | Err(BudgetError::AmbiguousData(_)) => {
            attempt_ocr(&bytes, &config.model.model_name, STRICT_PROMPT, &config.endpoints.vision_ocr_url, mime)
                .map_err(|_| BudgetError::AmbiguousData("model returned malformed data after retry".to_string()))
        }
        Err(e) => Err(e),
    }
}

fn attempt_ocr(
    image_bytes: &[u8],
    model_name: &str,
    prompt: &str,
    url: &str,
    mime_type: &str,
) -> Result<AccountBalance, BudgetError> {
    let request = build_ocr_request(image_bytes, model_name, Some(prompt), mime_type);

    let body = serde_json::to_string(&request)
        .map_err(|e| BudgetError::ParseError(e.to_string()))?;

    let response_text = crate::http_client::http_client()
        .post(url)
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .map_err(|e| BudgetError::HttpError(e.to_string()))?
        .text()
        .map_err(|e| BudgetError::HttpError(e.to_string()))?;

    let value: serde_json::Value = serde_json::from_str(&response_text)
        .map_err(|e| BudgetError::ParseError(e.to_string()))?;

    if let Some(err_val) = value.get("error") {
        let msg = err_val.as_str().unwrap_or("unknown").to_string();
        return Err(match msg.as_str() {
            "unreadable_image" => BudgetError::UnreadableImage,
            "ambiguous_data" => BudgetError::AmbiguousData(msg),
            "unsupported_format" => BudgetError::UnsupportedFormat,
            _ => BudgetError::InternalError(msg),
        });
    }

    // Try direct AccountBalance parse first (non-GGUF endpoint)
    if let Ok(ab) = serde_json::from_value::<AccountBalance>(value.clone()) {
        return Ok(ab);
    }

    // Fall back to llama.cpp / GGUF chat completion format
    let content = extract_content_from_gguf(&value)?;
    parse_account_balance_from_content(&content)
}

fn extract_content_from_gguf(value: &serde_json::Value) -> Result<String, BudgetError> {
    value
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| BudgetError::ParseError(
            "GGUF response missing choices[0].message.content".to_string()
        ))
}

pub fn parse_account_balance_from_content(content: &str) -> Result<AccountBalance, BudgetError> {
    let json_str = strip_code_fences(content.trim());
    serde_json::from_str(json_str).map_err(|e| BudgetError::AmbiguousData(e.to_string()))
}

fn strip_code_fences(s: &str) -> &str {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix("```json") {
        if let Some(inner) = rest.strip_suffix("```") {
            return inner.trim();
        }
    }
    if let Some(rest) = s.strip_prefix("```") {
        if let Some(inner) = rest.strip_suffix("```") {
            return inner.trim();
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::types::Confidence;

    #[test]
    fn strip_json_code_fence() {
        let s = "```json\n{\"hello\":\"world\"}\n```";
        assert!(strip_code_fences(s).starts_with('{'));
    }

    #[test]
    fn strip_plain_code_fence() {
        let s = "```\n{\"hello\":\"world\"}\n```";
        assert!(strip_code_fences(s).starts_with('{'));
    }

    #[test]
    fn no_fence_passthrough() {
        let s = "{\"account_name\":\"Checking\"}";
        assert_eq!(strip_code_fences(s), s);
    }

    #[test]
    fn parse_valid_json_content() {
        let content = r#"{"account_name":"Checking","balance":1234.56,"transactions":[],"confidence":"high"}"#;
        let ab = parse_account_balance_from_content(content).unwrap();
        assert_eq!(ab.account_name, "Checking");
        assert_eq!(ab.balance.cents(), 123456);
        assert_eq!(ab.confidence, Confidence::High);
    }

    #[test]
    fn parse_with_json_code_fence() {
        let content = "```json\n{\"account_name\":\"Savings\",\"balance\":500.0,\"transactions\":[],\"confidence\":\"medium\"}\n```";
        let ab = parse_account_balance_from_content(content).unwrap();
        assert_eq!(ab.account_name, "Savings");
        assert_eq!(ab.balance.cents(), 50000);
    }

    #[test]
    fn parse_with_plain_code_fence() {
        let content = "```\n{\"account_name\":\"Business\",\"balance\":9999.0,\"transactions\":[],\"confidence\":\"low\"}\n```";
        let ab = parse_account_balance_from_content(content).unwrap();
        assert_eq!(ab.account_name, "Business");
    }

    #[test]
    fn parse_invalid_content_returns_ambiguous_data() {
        let result = parse_account_balance_from_content("not json at all");
        assert!(matches!(result, Err(BudgetError::AmbiguousData(_))));
    }

    #[test]
    fn extract_content_from_valid_gguf_response() {
        let v = serde_json::json!({
            "id": "abc",
            "choices": [{"index": 0, "message": {"role": "assistant", "content": "hello world"}}]
        });
        let content = extract_content_from_gguf(&v).unwrap();
        assert_eq!(content, "hello world");
    }

    #[test]
    fn extract_content_missing_choices_is_error() {
        let v = serde_json::json!({"model": "test"});
        assert!(extract_content_from_gguf(&v).is_err());
    }

    #[test]
    fn extract_content_empty_choices_is_error() {
        let v = serde_json::json!({"choices": []});
        assert!(extract_content_from_gguf(&v).is_err());
    }

    #[test]
    fn full_gguf_to_account_balance_roundtrip() {
        let json_content = r#"{"account_name":"Debit","balance":250.75,"transactions":[],"confidence":"high"}"#;
        let v = serde_json::json!({
            "choices": [{"message": {"content": json_content}}]
        });
        let content = extract_content_from_gguf(&v).unwrap();
        let ab = parse_account_balance_from_content(&content).unwrap();
        assert_eq!(ab.account_name, "Debit");
        assert_eq!(ab.balance.cents(), 25075);
    }

    #[test]
    fn full_gguf_to_account_balance_with_code_fence() {
        let json_content = "```json\n{\"account_name\":\"Credit\",\"balance\":1500.0,\"transactions\":[],\"confidence\":\"medium\"}\n```";
        let v = serde_json::json!({
            "choices": [{"message": {"content": json_content}}]
        });
        let content = extract_content_from_gguf(&v).unwrap();
        let ab = parse_account_balance_from_content(&content).unwrap();
        assert_eq!(ab.account_name, "Credit");
    }
}
