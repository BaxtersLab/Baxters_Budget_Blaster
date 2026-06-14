use core::config::AppConfig;
use core::error::BudgetError;
use core::types::{ReconcileResult, SyncPayload, SyncResponse};

pub fn send_to_schedualizer(
    result: &ReconcileResult,
    config: &AppConfig,
) -> Result<SyncResponse, BudgetError> {
    let payload = SyncPayload {
        account_name: result.account_name.clone(),
        balance: result.balance,
        transactions: result.transactions.clone(),
        delta: result.delta,
        alert_type: result.alert_type.clone(),
        note: None,
        anomaly: result.anomaly.clone(),
    };

    let body = serde_json::to_string(&payload)
        .map_err(|e| BudgetError::ParseError(e.to_string()))?;

    let response_text = crate::http_client::http_client()
        .post(&config.endpoints.schedualizer_url)
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .map_err(|e| BudgetError::HttpError(e.to_string()))?
        .text()
        .map_err(|e| BudgetError::HttpError(e.to_string()))?;

    serde_json::from_str(&response_text).map_err(|e| BudgetError::ParseError(e.to_string()))
}
