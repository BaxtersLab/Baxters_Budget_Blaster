use core::config::AppConfig;
use serde_json::json;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct HealthStatus {
    pub ocr_reachable: bool,
    pub schedualizer_reachable: bool,
    pub remote_dexter_reachable: bool,
    pub ledger_writable: bool,
    pub config_valid: bool,
    pub overall: &'static str,
}

impl HealthStatus {
    pub fn to_json(&self) -> String {
        json!({
            "ocr_reachable": self.ocr_reachable,
            "schedualizer_reachable": self.schedualizer_reachable,
            "remote_dexter_reachable": self.remote_dexter_reachable,
            "ledger_writable": self.ledger_writable,
            "config_valid": self.config_valid,
            "overall": self.overall,
        })
        .to_string()
    }
}

pub fn check_health(config: &AppConfig) -> HealthStatus {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap_or_else(|_| reqwest::blocking::Client::new());

    let ocr_reachable = probe_url(&client, &config.endpoints.vision_ocr_url);
    let schedualizer_reachable = probe_url(&client, &config.endpoints.schedualizer_url);
    let remote_dexter_reachable = if config.endpoints.remote_dexter_url.is_empty() {
        true
    } else {
        probe_url(&client, &config.endpoints.remote_dexter_url)
    };

    let ledger_writable = check_ledger_writable(config);
    let config_valid = !config.endpoints.vision_ocr_url.is_empty()
        && !config.endpoints.schedualizer_url.is_empty()
        && !config.paths.ledger_path.is_empty();

    let overall = compute_overall(ocr_reachable, ledger_writable, config_valid);

    HealthStatus {
        ocr_reachable,
        schedualizer_reachable,
        remote_dexter_reachable,
        ledger_writable,
        config_valid,
        overall,
    }
}

fn probe_url(client: &reqwest::blocking::Client, url: &str) -> bool {
    if url.is_empty() {
        return false;
    }
    // Use the origin (scheme + host + port) to avoid side effects on API paths
    let origin = extract_origin(url);
    client.get(&origin).send().is_ok()
}

fn extract_origin(url: &str) -> String {
    // "http://127.0.0.1:8080/v1/chat" → "http://127.0.0.1:8080/"
    if let Some(after_scheme) = url.find("://") {
        let rest = &url[after_scheme + 3..];
        if let Some(path_start) = rest.find('/') {
            return format!("{}://{}/", &url[..after_scheme], &rest[..path_start]);
        }
    }
    url.to_string()
}

fn check_ledger_writable(config: &AppConfig) -> bool {
    let cache_dir = std::path::Path::new(&config.paths.cache_dir);
    if !cache_dir.exists() {
        return std::fs::create_dir_all(cache_dir).is_ok();
    }
    let probe = cache_dir.join(".health_probe");
    if std::fs::write(&probe, b"ok").is_ok() {
        std::fs::remove_file(probe).ok();
        true
    } else {
        false
    }
}

fn compute_overall(ocr: bool, writable: bool, cfg_valid: bool) -> &'static str {
    if !ocr || !writable || !cfg_valid {
        "unhealthy"
    } else {
        "healthy"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_origin_full_path() {
        assert_eq!(
            extract_origin("http://127.0.0.1:8080/v1/chat/completions"),
            "http://127.0.0.1:8080/"
        );
    }

    #[test]
    fn extract_origin_root() {
        assert_eq!(
            extract_origin("http://127.0.0.1:8080/"),
            "http://127.0.0.1:8080/"
        );
    }

    #[test]
    fn health_to_json_contains_overall() {
        let status = HealthStatus {
            ocr_reachable: true,
            schedualizer_reachable: false,
            remote_dexter_reachable: true,
            ledger_writable: true,
            config_valid: true,
            overall: "degraded",
        };
        let json = status.to_json();
        assert!(json.contains("\"overall\":\"degraded\""));
        assert!(json.contains("\"ocr_reachable\":true"));
        assert!(json.contains("\"schedualizer_reachable\":false"));
    }

    #[test]
    fn compute_overall_all_good() {
        assert_eq!(compute_overall(true, true, true), "healthy");
    }

    #[test]
    fn compute_overall_ocr_down() {
        assert_eq!(compute_overall(false, true, true), "unhealthy");
    }

    #[test]
    fn compute_overall_ledger_not_writable() {
        assert_eq!(compute_overall(true, false, true), "unhealthy");
    }

    #[test]
    fn ledger_writable_temp_dir() {
        let dir = std::env::temp_dir().join("bb_health_test");
        std::fs::create_dir_all(&dir).unwrap();
        let mut cfg = AppConfig::default();
        cfg.paths.cache_dir = dir.to_str().unwrap().to_string();
        assert!(check_ledger_writable(&cfg));
        std::fs::remove_dir_all(&dir).ok();
    }
}
