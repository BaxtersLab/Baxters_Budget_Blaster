use core::config::AppConfig;
use core::error::BudgetError;
use core::types::{AlertType, Confidence, ReconcileResult};
use reasoning::ledger::{LedgerEntry, LocalLedger};
use std::path::Path;

pub fn load_ledger(config: &AppConfig) -> Result<LocalLedger, BudgetError> {
    let path = Path::new(&config.paths.ledger_path);
    if !path.exists() {
        return Ok(LocalLedger { entries: vec![] });
    }
    let contents = std::fs::read_to_string(path)?;
    serde_json::from_str(&contents).map_err(|e| BudgetError::ParseError(e.to_string()))
}

pub fn save_ledger(ledger: &LocalLedger, config: &AppConfig) -> Result<(), BudgetError> {
    let path = Path::new(&config.paths.ledger_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(ledger)
        .map_err(|e| BudgetError::ParseError(e.to_string()))?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &json)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn update_ledger_entry(ledger: &mut LocalLedger, result: &ReconcileResult, date_string: &str) {
    let name_lower = result.account_name.to_lowercase();
    let alert_str = alert_to_str(&result.alert_type).to_string();
    let is_low_conf = result.confidence == Confidence::Low;

    if let Some(entry) = ledger
        .entries
        .iter_mut()
        .find(|e| e.account_name.to_lowercase() == name_lower)
    {
        entry.last_known_balance = result.balance;
        entry.last_transactions = result.transactions.clone();
        entry.last_updated = date_string.to_string();
        entry.last_delta = result.delta;
        entry.last_alert = alert_str;
        entry.last_anomaly = result.anomaly.clone();
        reasoning::rolling::push_delta(&mut entry.recent_deltas, result.delta);
        entry.consecutive_low_confidence = if is_low_conf {
            entry.consecutive_low_confidence + 1
        } else {
            0
        };
    } else {
        let mut recent_deltas = vec![];
        reasoning::rolling::push_delta(&mut recent_deltas, result.delta);
        ledger.entries.push(LedgerEntry {
            account_name: result.account_name.clone(),
            last_known_balance: result.balance,
            last_transactions: result.transactions.clone(),
            last_updated: date_string.to_string(),
            last_delta: result.delta,
            last_alert: alert_str,
            last_anomaly: result.anomaly.clone(),
            recent_deltas,
            consecutive_low_confidence: u32::from(is_low_conf),
        });
    }
}

fn alert_to_str(alert: &AlertType) -> &'static str {
    match alert {
        AlertType::BalanceChange => "balance_change",
        AlertType::NewTransactions => "new_transactions",
        AlertType::NoChange => "no_change",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::types::{AlertType, Money};
    use std::env::temp_dir;

    fn make_result(name: &str, balance: f64, delta: f64, alert: AlertType) -> ReconcileResult {
        ReconcileResult {
            account_name: name.to_string(),
            balance: Money::from_dollars_f64(balance),
            transactions: vec![],
            delta: Money::from_dollars_f64(delta),
            alert_type: alert,
            confidence: core::types::Confidence::High,
            anomaly: None,
        }
    }

    fn temp_config(dir_name: &str) -> AppConfig {
        let dir = temp_dir().join(dir_name);
        std::fs::create_dir_all(&dir).unwrap();
        let mut cfg = AppConfig::default();
        cfg.paths.ledger_path = dir.join("ledger.json").to_str().unwrap().to_string();
        cfg.paths.cache_dir = dir.to_str().unwrap().to_string();
        cfg
    }

    #[test]
    fn two_accounts_maintain_independent_entries() {
        let mut ledger = LocalLedger { entries: vec![] };
        update_ledger_entry(&mut ledger, &make_result("Checking", 1000.0, -50.0, AlertType::BalanceChange), "2026-06-09");
        update_ledger_entry(&mut ledger, &make_result("Savings", 5000.0, 100.0, AlertType::BalanceChange), "2026-06-09");

        assert_eq!(ledger.entries.len(), 2);
        let checking = ledger.entries.iter().find(|e| e.account_name == "Checking").unwrap();
        let savings = ledger.entries.iter().find(|e| e.account_name == "Savings").unwrap();
        assert_eq!(checking.last_known_balance, Money::from_dollars_f64(1000.0));
        assert_eq!(savings.last_known_balance, Money::from_dollars_f64(5000.0));
    }

    #[test]
    fn two_accounts_have_independent_deltas() {
        let mut ledger = LocalLedger { entries: vec![] };
        update_ledger_entry(&mut ledger, &make_result("Checking", 900.0, -100.0, AlertType::BalanceChange), "2026-06-09");
        update_ledger_entry(&mut ledger, &make_result("Savings", 5200.0, 200.0, AlertType::BalanceChange), "2026-06-09");

        let checking = ledger.entries.iter().find(|e| e.account_name == "Checking").unwrap();
        let savings = ledger.entries.iter().find(|e| e.account_name == "Savings").unwrap();
        assert_eq!(checking.last_delta, Money::from_dollars_f64(-100.0));
        assert_eq!(savings.last_delta, Money::from_dollars_f64(200.0));
    }

    #[test]
    fn two_accounts_have_independent_alerts() {
        let mut ledger = LocalLedger { entries: vec![] };
        update_ledger_entry(&mut ledger, &make_result("Checking", 1000.0, 0.0, AlertType::NewTransactions), "2026-06-09");
        update_ledger_entry(&mut ledger, &make_result("Savings", 5000.0, 0.0, AlertType::NoChange), "2026-06-09");

        let checking = ledger.entries.iter().find(|e| e.account_name == "Checking").unwrap();
        let savings = ledger.entries.iter().find(|e| e.account_name == "Savings").unwrap();
        assert_eq!(checking.last_alert, "new_transactions");
        assert_eq!(savings.last_alert, "no_change");
    }

    #[test]
    fn updating_one_account_does_not_touch_other() {
        let mut ledger = LocalLedger { entries: vec![] };
        update_ledger_entry(&mut ledger, &make_result("Checking", 1000.0, 0.0, AlertType::NoChange), "2026-06-08");
        update_ledger_entry(&mut ledger, &make_result("Savings", 5000.0, 0.0, AlertType::NoChange), "2026-06-08");

        // Update only Checking
        update_ledger_entry(&mut ledger, &make_result("Checking", 850.0, -150.0, AlertType::BalanceChange), "2026-06-09");

        let savings = ledger.entries.iter().find(|e| e.account_name == "Savings").unwrap();
        assert_eq!(savings.last_known_balance, Money::from_dollars_f64(5000.0));
        assert_eq!(savings.last_updated, "2026-06-08");
    }

    #[test]
    fn update_ledger_entry_accumulates_recent_deltas() {
        let mut ledger = LocalLedger { entries: vec![] };
        update_ledger_entry(&mut ledger, &make_result("Checking", 1000.0, -50.0, AlertType::BalanceChange), "2026-06-09");
        update_ledger_entry(&mut ledger, &make_result("Checking", 1020.0, 20.0, AlertType::BalanceChange), "2026-06-10");
        update_ledger_entry(&mut ledger, &make_result("Checking", 1010.0, -10.0, AlertType::BalanceChange), "2026-06-11");

        let entry = ledger.entries.iter().find(|e| e.account_name == "Checking").unwrap();
        assert_eq!(entry.recent_deltas.len(), 3);
        // Newest first
        assert_eq!(entry.recent_deltas[0], Money::from_dollars_f64(-10.0));
        assert_eq!(entry.recent_deltas[1], Money::from_dollars_f64(20.0));
        assert_eq!(entry.recent_deltas[2], Money::from_dollars_f64(-50.0));
    }

    #[test]
    fn update_ledger_entry_resets_consecutive_low_on_high_conf() {
        let mut ledger = LocalLedger { entries: vec![] };
        let mut low_result = make_result("Checking", 1000.0, 0.0, AlertType::NoChange);
        low_result.confidence = core::types::Confidence::Low;
        update_ledger_entry(&mut ledger, &low_result, "2026-06-09");
        update_ledger_entry(&mut ledger, &low_result, "2026-06-10");

        let high_result = make_result("Checking", 1000.0, 0.0, AlertType::NoChange);
        update_ledger_entry(&mut ledger, &high_result, "2026-06-11");

        let entry = ledger.entries.iter().find(|e| e.account_name == "Checking").unwrap();
        assert_eq!(entry.consecutive_low_confidence, 0);
    }

    #[test]
    fn multi_account_ledger_roundtrip() {
        let cfg = temp_config("ledger_multi_roundtrip");
        let mut ledger = LocalLedger { entries: vec![] };
        update_ledger_entry(&mut ledger, &make_result("Checking", 1000.0, -50.0, AlertType::BalanceChange), "2026-06-09");
        update_ledger_entry(&mut ledger, &make_result("Savings", 5000.0, 200.0, AlertType::BalanceChange), "2026-06-09");
        update_ledger_entry(&mut ledger, &make_result("Business", 12500.0, 0.0, AlertType::NoChange), "2026-06-09");

        save_ledger(&ledger, &cfg).unwrap();
        let loaded = load_ledger(&cfg).unwrap();

        assert_eq!(loaded.entries.len(), 3);
        let biz = loaded.entries.iter().find(|e| e.account_name == "Business").unwrap();
        assert_eq!(biz.last_alert, "no_change");
        assert_eq!(biz.last_delta, Money::ZERO);

        std::fs::remove_dir_all(temp_dir().join("ledger_multi_roundtrip")).ok();
    }
}
