use core::types::{AccountBalance, AlertType, Money, ReconcileResult};
use crate::ledger::LedgerEntry;

#[derive(Debug, Clone)]
pub struct ReconcileInput {
    pub current: AccountBalance,
    pub ledger_entry: Option<LedgerEntry>,
}

pub fn reconcile(input: ReconcileInput) -> ReconcileResult {
    let prior_balance = match &input.ledger_entry {
        Some(e) => e.last_known_balance,
        None => input.current.balance,
    };

    // Integer cents — the delta is exact, so no floating-point epsilon is needed.
    let delta = input.current.balance - prior_balance;

    let alert_type = if delta != Money::ZERO {
        AlertType::BalanceChange
    } else if !input.current.transactions.is_empty() {
        match &input.ledger_entry {
            None => AlertType::NewTransactions,
            Some(e) if e.last_transactions != input.current.transactions => {
                AlertType::NewTransactions
            }
            _ => AlertType::NoChange,
        }
    } else {
        AlertType::NoChange
    };

    let recent_deltas = input.ledger_entry.as_ref()
        .map(|e| e.recent_deltas.as_slice())
        .unwrap_or(&[]);
    let consecutive_low = input.ledger_entry.as_ref()
        .map(|e| e.consecutive_low_confidence)
        .unwrap_or(0);

    let anomaly = crate::anomaly::detect_anomaly(
        delta,
        &input.current.confidence,
        recent_deltas,
        consecutive_low,
    );

    ReconcileResult {
        account_name: input.current.account_name,
        balance: input.current.balance,
        transactions: input.current.transactions,
        delta,
        alert_type,
        confidence: input.current.confidence,
        anomaly,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::types::{Confidence, Transaction};
    use crate::ledger::LedgerEntry;

    fn balance(bal: f64, txns: Vec<Transaction>) -> AccountBalance {
        AccountBalance {
            account_name: "Checking".to_string(),
            balance: Money::from_dollars_f64(bal),
            transactions: txns,
            confidence: Confidence::High,
        }
    }

    fn entry(bal: f64, txns: Vec<Transaction>) -> LedgerEntry {
        LedgerEntry {
            account_name: "Checking".to_string(),
            last_known_balance: Money::from_dollars_f64(bal),
            last_transactions: txns,
            last_updated: "2026-06-09".to_string(),
            last_delta: Money::ZERO,
            last_alert: "no_change".to_string(),
            recent_deltas: vec![],
            consecutive_low_confidence: 0,
            last_anomaly: None,
        }
    }

    #[test]
    fn first_run_no_transactions_is_no_change() {
        let r = reconcile(ReconcileInput { current: balance(1000.0, vec![]), ledger_entry: None });
        assert_eq!(r.delta, Money::ZERO);
        assert_eq!(r.alert_type, AlertType::NoChange);
    }

    #[test]
    fn first_run_with_transactions_is_new_transactions() {
        let txn = Transaction { description: "Coffee".to_string(), amount: Money::from_dollars_f64(-4.5), date: "".to_string() };
        let r = reconcile(ReconcileInput { current: balance(1000.0, vec![txn]), ledger_entry: None });
        assert_eq!(r.alert_type, AlertType::NewTransactions);
    }

    #[test]
    fn balance_increase_is_balance_change() {
        let r = reconcile(ReconcileInput {
            current: balance(1050.0, vec![]),
            ledger_entry: Some(entry(1000.0, vec![])),
        });
        assert_eq!(r.delta, Money::from_dollars_f64(50.0));
        assert_eq!(r.alert_type, AlertType::BalanceChange);
    }

    #[test]
    fn balance_decrease_is_balance_change() {
        let r = reconcile(ReconcileInput {
            current: balance(950.0, vec![]),
            ledger_entry: Some(entry(1000.0, vec![])),
        });
        assert_eq!(r.delta, Money::from_dollars_f64(-50.0));
        assert_eq!(r.alert_type, AlertType::BalanceChange);
    }

    #[test]
    fn unchanged_is_no_change() {
        let txn = Transaction { description: "X".to_string(), amount: Money::from_dollars_f64(-1.0), date: "".to_string() };
        let r = reconcile(ReconcileInput {
            current: balance(1000.0, vec![txn.clone()]),
            ledger_entry: Some(entry(1000.0, vec![txn])),
        });
        assert_eq!(r.alert_type, AlertType::NoChange);
    }

    #[test]
    fn sub_epsilon_delta_is_no_change() {
        let r = reconcile(ReconcileInput {
            current: balance(1000.0005, vec![]),
            ledger_entry: Some(entry(1000.0, vec![])),
        });
        assert_eq!(r.delta, Money::ZERO);
        assert_eq!(r.alert_type, AlertType::NoChange);
    }
}
