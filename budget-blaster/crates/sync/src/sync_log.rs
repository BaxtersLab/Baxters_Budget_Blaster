use core::config::AppConfig;
use core::error::BudgetError;
use core::types::AlertType;
use crate::cache::sanitize;
use std::io::Write;

#[derive(Debug)]
pub struct SyncLogEntry {
    pub account_name: String,
    pub delta: f64,
    pub alert_type: AlertType,
    pub sync_status: String,
}

pub fn append_sync_log(config: &AppConfig, entry: &SyncLogEntry) -> Result<(), BudgetError> {
    let log_path = std::path::Path::new(&config.paths.cache_dir).join("sync.log");

    let delta_str = if entry.delta >= 0.0 {
        format!("+{:.2}", entry.delta)
    } else {
        format!("{:.2}", entry.delta)
    };

    let alert_str = match &entry.alert_type {
        AlertType::BalanceChange => "balance_change",
        AlertType::NewTransactions => "new_transactions",
        AlertType::NoChange => "no_change",
    };

    let line = format!(
        "account={} delta={} alert={} status={}\n",
        sanitize(&entry.account_name),
        delta_str,
        alert_str,
        entry.sync_status
    );

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|e| BudgetError::IoError(e.to_string()))?;

    file.write_all(line.as_bytes())
        .map_err(|e| BudgetError::IoError(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::config::AppConfig;
    use core::types::AlertType;
    use std::env::temp_dir;

    fn test_config(dir: &str) -> AppConfig {
        let mut cfg = AppConfig::default();
        cfg.paths.cache_dir = dir.to_string();
        cfg
    }

    #[test]
    fn appends_no_change_entry() {
        let dir = temp_dir().join("sync_log_test_no_change");
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = test_config(dir.to_str().unwrap());

        let entry = SyncLogEntry {
            account_name: "Checking".to_string(),
            delta: 0.0,
            alert_type: AlertType::NoChange,
            sync_status: "skipped".to_string(),
        };

        append_sync_log(&cfg, &entry).unwrap();
        let content = std::fs::read_to_string(dir.join("sync.log")).unwrap();
        assert!(content.contains("account=Checking"));
        assert!(content.contains("delta=+0.00"));
        assert!(content.contains("alert=no_change"));
        assert!(content.contains("status=skipped"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn appends_balance_change_with_negative_delta() {
        let dir = temp_dir().join("sync_log_test_neg_delta");
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = test_config(dir.to_str().unwrap());

        let entry = SyncLogEntry {
            account_name: "Savings".to_string(),
            delta: -50.0,
            alert_type: AlertType::BalanceChange,
            sync_status: "sent".to_string(),
        };

        append_sync_log(&cfg, &entry).unwrap();
        let content = std::fs::read_to_string(dir.join("sync.log")).unwrap();
        assert!(content.contains("delta=-50.00"));
        assert!(content.contains("alert=balance_change"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn appends_multiple_entries() {
        let dir = temp_dir().join("sync_log_test_multi");
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = test_config(dir.to_str().unwrap());

        for i in 0..3 {
            let entry = SyncLogEntry {
                account_name: format!("Acct{}", i),
                delta: i as f64,
                alert_type: AlertType::NoChange,
                sync_status: "skipped".to_string(),
            };
            append_sync_log(&cfg, &entry).unwrap();
        }

        let content = std::fs::read_to_string(dir.join("sync.log")).unwrap();
        assert_eq!(content.lines().count(), 3);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn sanitizes_special_chars_in_account_name() {
        let dir = temp_dir().join("sync_log_test_sanitize");
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = test_config(dir.to_str().unwrap());

        let entry = SyncLogEntry {
            account_name: "My/Account:Name".to_string(),
            delta: 0.0,
            alert_type: AlertType::NoChange,
            sync_status: "skipped".to_string(),
        };

        append_sync_log(&cfg, &entry).unwrap();
        let content = std::fs::read_to_string(dir.join("sync.log")).unwrap();
        assert!(content.contains("account=My_Account_Name"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
