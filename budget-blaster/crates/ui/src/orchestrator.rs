use core::config::AppConfig;
use core::error::BudgetError;
use core::types::ReconcileResult;
use reasoning::ledger::LocalLedger;
use std::path::PathBuf;

#[derive(Debug)]
pub struct AccountRunResult {
    pub account_name: String,
    pub screenshot_path: PathBuf,
    pub result: Result<ReconcileResult, BudgetError>,
}

pub fn run_all_accounts(
    config: &AppConfig,
    ledger: &mut LocalLedger,
) -> Vec<AccountRunResult> {
    let enabled: Vec<_> = config
        .accounts
        .iter()
        .filter(|a| a.enabled)
        .collect();

    if enabled.is_empty() {
        eprintln!("[BB] step=orchestrator status=warn detail=no enabled accounts in config");
        return vec![];
    }

    core::log::budget_log("orchestrator", "start", Some(&format!("{} accounts", enabled.len())));

    let mut results = Vec::new();

    for account in &enabled {
        core::log::budget_log("orchestrator", "account", Some(&account.name));

        let screenshot = match sync::find_latest_screenshot(
            &config.paths.screenshot_dir,
            Some(&account.screenshot_prefix),
        ) {
            Some(p) => p,
            None => {
                core::log::budget_log(
                    "orchestrator",
                    "skip",
                    Some(&format!("{}: no screenshot found", account.name)),
                );
                results.push(AccountRunResult {
                    account_name: account.name.clone(),
                    screenshot_path: PathBuf::new(),
                    result: Err(BudgetError::IoError(format!(
                        "no screenshot found for prefix '{}'",
                        account.screenshot_prefix
                    ))),
                });
                continue;
            }
        };

        let run_result = crate::pipeline::run_pipeline(&screenshot, config, ledger);
        results.push(AccountRunResult {
            account_name: account.name.clone(),
            screenshot_path: screenshot,
            result: run_result,
        });
    }

    core::log::budget_log("orchestrator", "done", Some(&format!("{} processed", results.len())));
    results
}

pub fn print_orchestrator_summary(results: &[AccountRunResult]) {
    let ok = results.iter().filter(|r| r.result.is_ok()).count();
    let err = results.iter().filter(|r| r.result.is_err()).count();
    println!("--- Multi-Account Run: {} ok, {} error ---", ok, err);
    for r in results {
        match &r.result {
            Ok(rec) => {
                println!("  {} | ${:.2} | delta {:+.2} | {} | src: {}",
                    rec.account_name,
                    rec.balance.to_dollars_f64(),
                    rec.delta.to_dollars_f64(),
                    crate::pipeline::format_result_summary(rec).lines().next().unwrap_or(""),
                    r.screenshot_path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(),
                );
            }
            Err(e) => {
                println!("  {} | ERROR: {}", r.account_name, e);
            }
        }
    }
}
