use core::config::AppConfig;
use core::error::BudgetError;

pub fn trigger_remote_dexter(trigger: &str, config: &AppConfig) -> Result<(), BudgetError> {
    if config.endpoints.remote_dexter_url.is_empty() {
        return Ok(());
    }

    let body = serde_json::json!({ "trigger": trigger }).to_string();

    crate::http_client::http_client()
        .post(&config.endpoints.remote_dexter_url)
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .map_err(|e| BudgetError::HttpError(e.to_string()))?;

    Ok(())
}

pub fn trigger_all_accounts(config: &AppConfig) -> Result<(), BudgetError> {
    trigger_remote_dexter("run_all_accounts", config)
}

pub fn trigger_account(name: &str, config: &AppConfig) -> Result<(), BudgetError> {
    if config.endpoints.remote_dexter_url.is_empty() {
        return Ok(());
    }

    let body = serde_json::json!({ "trigger": "run_account", "account": name }).to_string();

    crate::http_client::http_client()
        .post(&config.endpoints.remote_dexter_url)
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .map_err(|e| BudgetError::HttpError(e.to_string()))?;

    Ok(())
}
