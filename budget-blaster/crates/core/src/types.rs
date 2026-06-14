use serde::{Deserialize, Serialize};

/// A monetary amount stored as an exact integer number of cents.
///
/// On the wire — OCR output, reconcile/sync payloads, and the ledger file — it is
/// represented as a decimal-dollars JSON number for compatibility with the vision
/// model, Schedualizer, and existing `ledger.json` files. Internally every
/// arithmetic operation is exact integer math, so balances never accumulate
/// floating-point drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Money(pub i64);

impl Money {
    pub const ZERO: Money = Money(0);

    pub fn from_cents(cents: i64) -> Money {
        Money(cents)
    }

    pub fn cents(self) -> i64 {
        self.0
    }

    /// Convert decimal dollars to cents, rounding to the nearest cent.
    pub fn from_dollars_f64(dollars: f64) -> Money {
        Money((dollars * 100.0).round() as i64)
    }

    pub fn to_dollars_f64(self) -> f64 {
        self.0 as f64 / 100.0
    }

    pub fn abs(self) -> Money {
        Money(self.0.abs())
    }
}

impl std::ops::Add for Money {
    type Output = Money;
    fn add(self, rhs: Money) -> Money {
        Money(self.0 + rhs.0)
    }
}

impl std::ops::Sub for Money {
    type Output = Money;
    fn sub(self, rhs: Money) -> Money {
        Money(self.0 - rhs.0)
    }
}

impl std::iter::Sum for Money {
    fn sum<I: Iterator<Item = Money>>(iter: I) -> Money {
        Money(iter.map(|m| m.0).sum())
    }
}

impl Serialize for Money {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.to_dollars_f64())
    }
}

impl<'de> Deserialize<'de> for Money {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Money, D::Error> {
        let dollars = f64::deserialize(deserializer)?;
        Ok(Money::from_dollars_f64(dollars))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertType {
    BalanceChange,
    NewTransactions,
    NoChange,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    pub description: String,
    pub amount: Money,
    pub date: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AccountBalance {
    pub account_name: String,
    pub balance: Money,
    pub transactions: Vec<Transaction>,
    pub confidence: Confidence,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReconcileResult {
    pub account_name: String,
    pub balance: Money,
    pub transactions: Vec<Transaction>,
    pub delta: Money,
    pub alert_type: AlertType,
    pub confidence: Confidence,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    pub anomaly: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncPayload {
    pub account_name: String,
    pub balance: Money,
    pub transactions: Vec<Transaction>,
    pub delta: Money,
    pub alert_type: AlertType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anomaly: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SyncResponse {
    pub status: String,
    pub schedule_update: Option<serde_json::Value>,
    pub expected_balance: Option<Money>,
    pub bills_due: Option<Vec<String>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_from_dollars_rounds_to_nearest_cent() {
        assert_eq!(Money::from_dollars_f64(12.34).cents(), 1234);
        assert_eq!(Money::from_dollars_f64(-4.50).cents(), -450);
        // Float noise just below a cent boundary still rounds correctly.
        assert_eq!(Money::from_dollars_f64(1000.0005).cents(), 100000);
        assert_eq!(Money::from_dollars_f64(0.005).cents(), 1);
    }

    #[test]
    fn money_serializes_as_decimal_dollars() {
        // Wire format must stay decimal so the OCR model / ledger files round-trip.
        assert_eq!(serde_json::to_string(&Money::from_cents(123456)).unwrap(), "1234.56");
        assert_eq!(serde_json::to_string(&Money::from_cents(-5000)).unwrap(), "-50.0");
        let back: Money = serde_json::from_str("1234.56").unwrap();
        assert_eq!(back.cents(), 123456);
    }

    #[test]
    fn money_arithmetic_is_exact() {
        // 0.1 + 0.2 == 0.3 exactly in cents (the classic float failure).
        let sum = Money::from_dollars_f64(0.1) + Money::from_dollars_f64(0.2);
        assert_eq!(sum, Money::from_dollars_f64(0.3));
        assert_eq!((Money::from_cents(95000) - Money::from_cents(100000)).cents(), -5000);
    }

    #[test]
    fn transaction_roundtrip() {
        let t = Transaction {
            description: "Coffee".to_string(),
            amount: Money::from_dollars_f64(-4.50),
            date: "2026-06-09".to_string(),
        };
        let json = serde_json::to_string(&t).unwrap();
        let back: Transaction = serde_json::from_str(&json).unwrap();
        assert_eq!(t, back);
    }

    #[test]
    fn account_balance_empty_transactions() {
        let ab = AccountBalance {
            account_name: "Checking".to_string(),
            balance: Money::from_dollars_f64(1000.0),
            transactions: vec![],
            confidence: Confidence::High,
        };
        let json = serde_json::to_string(&ab).unwrap();
        let back: AccountBalance = serde_json::from_str(&json).unwrap();
        assert_eq!(ab, back);
    }

    #[test]
    fn reconcile_result_negative_delta() {
        let r = ReconcileResult {
            account_name: "Checking".to_string(),
            balance: Money::from_dollars_f64(950.0),
            transactions: vec![],
            delta: Money::from_dollars_f64(-50.0),
            alert_type: AlertType::BalanceChange,
            confidence: Confidence::High,
            anomaly: None,
        };
        let json = serde_json::to_string(&r).unwrap();
        let back: ReconcileResult = serde_json::from_str(&json).unwrap();
        assert_eq!(r, back);
    }

    #[test]
    fn alert_type_serializes_snake_case() {
        let json = serde_json::to_string(&AlertType::BalanceChange).unwrap();
        assert_eq!(json, "\"balance_change\"");
        let json2 = serde_json::to_string(&AlertType::NoChange).unwrap();
        assert_eq!(json2, "\"no_change\"");
    }
}
