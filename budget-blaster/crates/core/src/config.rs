use crate::error::BudgetError;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountConfig {
    pub name: String,
    pub screenshot_prefix: String,
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub sync_enabled: bool,
}

fn default_true() -> bool { true }

impl Default for AccountConfig {
    fn default() -> Self {
        Self {
            name: "Checking".to_string(),
            screenshot_prefix: "checking".to_string(),
            enabled: true,
            sync_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndpointConfig {
    pub vision_ocr_url: String,
    pub reconcile_url: String,
    pub schedualizer_url: String,
    pub remote_dexter_url: String,
}

impl Default for EndpointConfig {
    fn default() -> Self {
        Self {
            vision_ocr_url: "http://127.0.0.1:8080/v1/chat/completions".to_string(),
            reconcile_url: "http://127.0.0.1:8082/reconcile".to_string(),
            schedualizer_url: "http://127.0.0.1:8083/sync".to_string(),
            remote_dexter_url: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathConfig {
    pub ledger_path: String,
    pub cache_dir: String,
    pub screenshot_dir: String,
}

impl Default for PathConfig {
    fn default() -> Self {
        Self {
            ledger_path: "data/ledger.json".to_string(),
            cache_dir: "data/cache".to_string(),
            screenshot_dir: "data/screenshots".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    /// Address the reconcile/receipt server binds to. Defaults to loopback so the
    /// app is local-only out of the box. Set to "0.0.0.0:8082" (or a specific LAN
    /// IP) to let Schedualizer push receipts to it from the phone.
    pub bind_addr: String,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self { bind_addr: "127.0.0.1:8082".to_string() }
    }
}

/// Vision model settings. `model_name` is passed through to the OCR endpoint.
///
/// IMPORTANT: that endpoint MUST be backed by a multimodal GGUF model with an mmproj
/// projector (e.g. served by the gguf chatbox app) — a text-only model cannot read
/// screenshots and OCR will silently fail. Verify the endpoint with
/// `budget-blaster --selftest` or `GET /health/ocr`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelConfig {
    pub model_name: String,
    pub ocr_prompt: String,
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            model_name: "local-model".to_string(),
            ocr_prompt: "Extract the account name, current balance, and any visible transactions from this screenshot. Return structured data.".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub endpoints: EndpointConfig,
    pub paths: PathConfig,
    pub model: ModelConfig,
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub accounts: Vec<AccountConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            endpoints: EndpointConfig::default(),
            paths: PathConfig::default(),
            model: ModelConfig::default(),
            server: ServerConfig::default(),
            accounts: vec![AccountConfig::default()],
        }
    }
}

impl AppConfig {
    pub fn validate(&self) -> Result<(), BudgetError> {
        if self.endpoints.vision_ocr_url.is_empty() {
            return Err(BudgetError::ParseError("vision_ocr_url is required".to_string()));
        }
        if self.paths.ledger_path.is_empty() {
            return Err(BudgetError::ParseError("ledger_path is required".to_string()));
        }
        if self.paths.cache_dir.is_empty() {
            return Err(BudgetError::ParseError("cache_dir is required".to_string()));
        }
        Ok(())
    }

    pub fn from_file(path: &Path) -> Result<AppConfig, BudgetError> {
        let contents = std::fs::read_to_string(path)?;
        serde_json::from_str(&contents)
            .map_err(|e| BudgetError::ParseError(e.to_string()))
    }

    pub fn save_default(path: &Path) -> Result<(), BudgetError> {
        let default = AppConfig::default();
        let json = serde_json::to_string_pretty(&default)
            .map_err(|e| BudgetError::ParseError(e.to_string()))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, json)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env::temp_dir;

    #[test]
    fn default_endpoints() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.endpoints.vision_ocr_url, "http://127.0.0.1:8080/v1/chat/completions");
        assert_eq!(cfg.endpoints.schedualizer_url, "http://127.0.0.1:8083/sync");
    }

    #[test]
    fn default_server_bind_is_loopback() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.server.bind_addr, "127.0.0.1:8082");
    }

    #[test]
    fn server_field_defaults_when_missing_from_json() {
        let json = r#"{
            "endpoints": {"vision_ocr_url":"http://x","reconcile_url":"http://x","schedualizer_url":"http://x","remote_dexter_url":""},
            "paths": {"ledger_path":"l","cache_dir":"c","screenshot_dir":"s"},
            "model": {"model_name":"m","ocr_prompt":"p"}
        }"#;
        let cfg: AppConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.server.bind_addr, "127.0.0.1:8082");
    }

    #[test]
    fn roundtrip_serialization() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        let back: AppConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(cfg.endpoints.vision_ocr_url, back.endpoints.vision_ocr_url);
    }

    #[test]
    fn from_file_missing_returns_io_error() {
        let path = temp_dir().join("nonexistent_config_12345.json");
        let result = AppConfig::from_file(&path);
        assert!(matches!(result, Err(BudgetError::IoError(_))));
    }

    #[test]
    fn from_file_malformed_returns_parse_error() {
        let path = temp_dir().join("bad_config_test.json");
        std::fs::write(&path, "not json").unwrap();
        let result = AppConfig::from_file(&path);
        std::fs::remove_file(&path).ok();
        assert!(matches!(result, Err(BudgetError::ParseError(_))));
    }

    #[test]
    fn save_default_roundtrip() {
        let path = temp_dir().join("default_config_test.json");
        AppConfig::save_default(&path).unwrap();
        let loaded = AppConfig::from_file(&path).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!(loaded.endpoints.vision_ocr_url, AppConfig::default().endpoints.vision_ocr_url);
    }

    #[test]
    fn default_config_validates_ok() {
        assert!(AppConfig::default().validate().is_ok());
    }

    #[test]
    fn empty_vision_url_fails_validation() {
        let mut cfg = AppConfig::default();
        cfg.endpoints.vision_ocr_url = String::new();
        assert!(matches!(cfg.validate(), Err(BudgetError::ParseError(_))));
    }

    #[test]
    fn empty_ledger_path_fails_validation() {
        let mut cfg = AppConfig::default();
        cfg.paths.ledger_path = String::new();
        assert!(matches!(cfg.validate(), Err(BudgetError::ParseError(_))));
    }

    #[test]
    fn default_config_has_example_account() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.accounts.len(), 1);
        assert_eq!(cfg.accounts[0].name, "Checking");
        assert!(cfg.accounts[0].enabled);
    }

    #[test]
    fn accounts_field_defaults_when_missing_from_json() {
        let json = r#"{
            "endpoints": {"vision_ocr_url":"http://x","reconcile_url":"http://x","schedualizer_url":"http://x","remote_dexter_url":""},
            "paths": {"ledger_path":"l","cache_dir":"c","screenshot_dir":"s"},
            "model": {"model_name":"m","ocr_prompt":"p"}
        }"#;
        let cfg: AppConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.accounts.is_empty());
    }

    #[test]
    fn account_config_serializes_and_deserializes() {
        let ac = AccountConfig {
            name: "Savings".to_string(),
            screenshot_prefix: "savings".to_string(),
            enabled: false,
            sync_enabled: false,
        };
        let json = serde_json::to_string(&ac).unwrap();
        let back: AccountConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back.name, "Savings");
        assert!(!back.enabled);
        assert!(!back.sync_enabled);
    }

    #[test]
    fn account_config_sync_enabled_defaults_true_when_missing() {
        let json = r#"{"name":"Checking","screenshot_prefix":"checking","enabled":true}"#;
        let ac: AccountConfig = serde_json::from_str(json).unwrap();
        assert!(ac.sync_enabled);
    }
}
