use core::types::{Money, Transaction};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub account_name: String,
    pub last_known_balance: Money,
    pub last_transactions: Vec<Transaction>,
    pub last_updated: String,
    #[serde(default)]
    pub last_delta: Money,
    #[serde(default)]
    pub last_alert: String,
    #[serde(default)]
    pub recent_deltas: Vec<Money>,
    #[serde(default)]
    pub consecutive_low_confidence: u32,
    #[serde(default)]
    pub last_anomaly: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalLedger {
    pub entries: Vec<LedgerEntry>,
}

pub fn find_entry<'a>(ledger: &'a LocalLedger, account_name: &str) -> Option<&'a LedgerEntry> {
    let name_lower = account_name.to_lowercase();
    ledger
        .entries
        .iter()
        .find(|e| e.account_name.to_lowercase() == name_lower)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ledger() -> LocalLedger {
        LocalLedger {
            entries: vec![LedgerEntry {
                account_name: "Checking".to_string(),
                last_known_balance: Money::from_dollars_f64(1000.0),
                last_transactions: vec![],
                last_updated: "2026-06-09".to_string(),
                last_delta: Money::ZERO,
                last_alert: "no_change".to_string(),
                recent_deltas: vec![],
                consecutive_low_confidence: 0,
                last_anomaly: None,
            }],
        }
    }

    #[test]
    fn find_exact_match() {
        let l = make_ledger();
        assert!(find_entry(&l, "Checking").is_some());
    }

    #[test]
    fn find_case_insensitive() {
        let l = make_ledger();
        assert!(find_entry(&l, "checking").is_some());
        assert!(find_entry(&l, "CHECKING").is_some());
    }

    #[test]
    fn find_no_match() {
        let l = make_ledger();
        assert!(find_entry(&l, "Savings").is_none());
    }

    #[test]
    fn empty_ledger_roundtrip() {
        let l = LocalLedger { entries: vec![] };
        let json = serde_json::to_string(&l).unwrap();
        let back: LocalLedger = serde_json::from_str(&json).unwrap();
        assert!(back.entries.is_empty());
    }
}
