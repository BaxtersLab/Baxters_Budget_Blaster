use core::config::AppConfig;
use core::error::BudgetError;
use core::plugin::PluginRegistry;
use core::types::{AlertType, ReconcileResult};
use reasoning::ledger::LocalLedger;
use reasoning::reconcile::{reconcile, ReconcileInput};
use vision::ingest::ImageInput;
use std::path::Path;

pub fn run_pipeline(
    screenshot_path: &Path,
    config: &AppConfig,
    ledger: &mut LocalLedger,
) -> Result<ReconcileResult, BudgetError> {
    run_pipeline_with_plugins(screenshot_path, config, ledger, &PluginRegistry::default())
}

pub fn run_pipeline_with_plugins(
    screenshot_path: &Path,
    config: &AppConfig,
    ledger: &mut LocalLedger,
    plugins: &PluginRegistry,
) -> Result<ReconcileResult, BudgetError> {
    core::log::budget_log("ingest", "start", None);
    let image_input = ImageInput { path: screenshot_path.to_path_buf(), crop_rect: None };

    core::log::budget_log("ocr", "start", None);
    let account_balance = vision::run_ocr(&image_input, config).map_err(|e| {
        core::log::budget_log("ocr", "fail", Some(&e.to_string()));
        e
    })?;
    core::log::budget_log("ocr", "ok", None);

    if account_balance.account_name.trim().is_empty() {
        return Err(BudgetError::ParseError("account_name is empty".to_string()));
    }

    core::log::budget_log("reconcile", "start", None);
    let ledger_entry = reasoning::find_entry(ledger, &account_balance.account_name).cloned();
    let input = ReconcileInput { current: account_balance, ledger_entry };
    let result = reconcile(input);

    if let Some(anomaly) = &result.anomaly {
        core::log::budget_log("reconcile", "anomaly", Some(anomaly));
        plugins.fire_anomaly(&result.account_name, anomaly);
    }
    core::log::budget_log("reconcile", "ok", None);

    let date = core::date::current_date_string();
    sync::update_ledger_entry(ledger, &result, &date);
    sync::save_ledger(ledger, config)?;

    plugins.fire_post_pipeline(&result);

    let sync_status = if result.alert_type != AlertType::NoChange {
        core::log::budget_log("sync", "start", None);
        match sync::send_to_schedualizer(&result, config) {
            Ok(_) => {
                core::log::budget_log("sync", "ok", None);
                if !config.endpoints.remote_dexter_url.is_empty() {
                    let _ = sync::trigger_remote_dexter("run_manual_check", config);
                }
                "sent"
            }
            Err(e) => {
                core::log::budget_log("sync", "fail", Some(&e.to_string()));
                "error"
            }
        }
    } else {
        "skipped"
    };

    plugins.fire_sync(&result.account_name, sync_status);

    let _ = sync::append_sync_log(config, &sync::SyncLogEntry {
        account_name: result.account_name.clone(),
        delta: result.delta.to_dollars_f64(),
        alert_type: result.alert_type.clone(),
        sync_status: sync_status.to_string(),
    });

    let summary = format_result_summary(&result);
    let _ = sync::write_cache_entry(config, &result.account_name, &summary);

    Ok(result)
}

pub fn format_result_summary(result: &ReconcileResult) -> String {
    let delta_str = if result.delta.cents() >= 0 {
        format!("+${:.2}", result.delta.to_dollars_f64())
    } else {
        format!("-${:.2}", result.delta.abs().to_dollars_f64())
    };
    let alert_str = match result.alert_type {
        AlertType::BalanceChange => "BalanceChange",
        AlertType::NewTransactions => "NewTransactions",
        AlertType::NoChange => "NoChange",
    };
    let anomaly_str = result.anomaly.as_deref().unwrap_or("none");
    format!(
        "Account: {} | Balance: ${:.2} | Delta: {} | Alert: {} | Anomaly: {}\nTransactions: {} items",
        result.account_name,
        result.balance.to_dollars_f64(),
        delta_str,
        alert_str,
        anomaly_str,
        result.transactions.len()
    )
}

