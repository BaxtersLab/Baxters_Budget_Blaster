use core::config::AppConfig;
use core::date::current_date_string;
use reasoning::ledger::{LedgerEntry, LocalLedger};
use std::io::Write;

pub const KEEP_TRANSACTIONS: usize = 50;
pub const KEEP_DELTAS: usize = 90;

pub fn compact_entry(entry: &mut LedgerEntry) {
    if entry.last_transactions.len() > KEEP_TRANSACTIONS {
        entry.last_transactions.truncate(KEEP_TRANSACTIONS);
    }
    if entry.recent_deltas.len() > KEEP_DELTAS {
        entry.recent_deltas.truncate(KEEP_DELTAS);
    }
}

pub fn compact_ledger(ledger: &mut LocalLedger) {
    for entry in ledger.entries.iter_mut() {
        compact_entry(entry);
    }
}

pub fn archive_and_compact(ledger: &mut LocalLedger, config: &AppConfig) -> std::io::Result<()> {
    let archive_dir = std::path::Path::new(&config.paths.cache_dir).join("archive");
    std::fs::create_dir_all(&archive_dir)?;

    let date = current_date_string();
    let month_key = if date.len() >= 7 { &date[..7] } else { "unknown" };
    let archive_path = archive_dir.join(format!("{}.jsonl", month_key));

    let mut lines = String::new();
    for entry in &ledger.entries {
        let snapshot = serde_json::json!({
            "account": entry.account_name,
            "balance": entry.last_known_balance,
            "delta": entry.last_delta,
            "alert": entry.last_alert,
            "date": entry.last_updated,
            "compacted_at": date,
        });
        lines.push_str(&snapshot.to_string());
        lines.push('\n');
    }

    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&archive_path)?;
    file.write_all(lines.as_bytes())?;

    compact_ledger(ledger);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use reasoning::ledger::{LedgerEntry, LocalLedger};

    fn make_entry_with(name: &str, txn_count: usize, delta_count: usize) -> LedgerEntry {
        LedgerEntry {
            account_name: name.to_string(),
            last_known_balance: core::types::Money::from_dollars_f64(1000.0),
            last_transactions: (0..txn_count).map(|i| core::types::Transaction {
                description: format!("TXN {}", i),
                amount: core::types::Money::from_dollars_f64(-1.0),
                date: "2026-06-01".to_string(),
            }).collect(),
            last_updated: "2026-06-09".to_string(),
            last_delta: core::types::Money::ZERO,
            last_alert: "no_change".to_string(),
            recent_deltas: (0..delta_count as i64).map(core::types::Money::from_cents).collect(),
            consecutive_low_confidence: 0,
            last_anomaly: None,
        }
    }

    #[test]
    fn compact_entry_trims_transactions() {
        let mut entry = make_entry_with("Checking", 80, 0);
        compact_entry(&mut entry);
        assert_eq!(entry.last_transactions.len(), KEEP_TRANSACTIONS);
    }

    #[test]
    fn compact_entry_trims_deltas() {
        let mut entry = make_entry_with("Checking", 0, 120);
        compact_entry(&mut entry);
        assert_eq!(entry.recent_deltas.len(), KEEP_DELTAS);
    }

    #[test]
    fn compact_entry_preserves_under_limit() {
        let mut entry = make_entry_with("Checking", 10, 10);
        compact_entry(&mut entry);
        assert_eq!(entry.last_transactions.len(), 10);
        assert_eq!(entry.recent_deltas.len(), 10);
    }

    #[test]
    fn compact_ledger_affects_all_entries() {
        let mut ledger = LocalLedger {
            entries: vec![
                make_entry_with("Checking", 60, 100),
                make_entry_with("Savings", 0, 100),
            ],
        };
        compact_ledger(&mut ledger);
        assert_eq!(ledger.entries[0].last_transactions.len(), KEEP_TRANSACTIONS);
        assert_eq!(ledger.entries[0].recent_deltas.len(), KEEP_DELTAS);
        assert_eq!(ledger.entries[1].recent_deltas.len(), KEEP_DELTAS);
    }

    #[test]
    fn archive_and_compact_creates_archive_file() {
        let dir = std::env::temp_dir().join("bb_compact_test");
        std::fs::create_dir_all(&dir).unwrap();
        let mut cfg = AppConfig::default();
        cfg.paths.cache_dir = dir.to_str().unwrap().to_string();
        cfg.paths.ledger_path = dir.join("ledger.json").to_str().unwrap().to_string();

        let mut ledger = LocalLedger {
            entries: vec![make_entry_with("Checking", 5, 5)],
        };

        archive_and_compact(&mut ledger, &cfg).unwrap();

        let archive_dir = dir.join("archive");
        let found = std::fs::read_dir(&archive_dir)
            .unwrap()
            .any(|e| e.unwrap().file_name().to_string_lossy().ends_with(".jsonl"));
        assert!(found);

        std::fs::remove_dir_all(&dir).ok();
    }
}
