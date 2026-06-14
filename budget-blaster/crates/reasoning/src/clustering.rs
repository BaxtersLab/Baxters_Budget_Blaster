use core::types::{Money, Transaction};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct TransactionCluster {
    pub label: String,
    pub total_amount: Money,
    pub count: usize,
    pub is_recurring: bool,
    pub frequency: Option<&'static str>,
}

pub fn cluster_transactions(txns: &[Transaction]) -> Vec<TransactionCluster> {
    let mut groups: HashMap<String, Vec<&Transaction>> = HashMap::new();

    for txn in txns {
        let key = merchant_key(&txn.description);
        if !key.is_empty() {
            groups.entry(key).or_default().push(txn);
        }
    }

    let mut clusters: Vec<TransactionCluster> = groups
        .into_iter()
        .map(|(label, members)| {
            let total_amount: Money = members.iter().map(|t| t.amount).sum();
            let count = members.len();
            let is_recurring = amounts_are_similar(&members);
            let frequency = if is_recurring && count >= 2 {
                infer_frequency(&members)
            } else {
                None
            };
            TransactionCluster { label, total_amount, count, is_recurring, frequency }
        })
        .collect();

    // Sort by count descending, then label ascending for determinism
    clusters.sort_by(|a, b| b.count.cmp(&a.count).then(a.label.cmp(&b.label)));
    clusters
}

fn merchant_key(description: &str) -> String {
    let desc = description.trim().to_uppercase();
    desc.split_whitespace()
        .take(2)
        .collect::<Vec<_>>()
        .join(" ")
}

fn amounts_are_similar(txns: &[&Transaction]) -> bool {
    if txns.len() < 2 {
        return false;
    }
    let amounts: Vec<f64> = txns.iter().map(|t| t.amount.abs().cents() as f64).collect();
    let sum: f64 = amounts.iter().sum();
    let mean = sum / amounts.len() as f64;
    if mean < 0.5 {
        return false;
    }
    amounts.iter().all(|&a| (a - mean).abs() / mean < 0.20)
}

fn infer_frequency(txns: &[&Transaction]) -> Option<&'static str> {
    let mut day_numbers: Vec<u32> = txns
        .iter()
        .filter_map(|t| date_to_absolute_days(&t.date))
        .collect();
    day_numbers.sort();
    if day_numbers.len() < 2 {
        return None;
    }
    let gaps: Vec<u32> = day_numbers
        .windows(2)
        .map(|w| w[1].saturating_sub(w[0]))
        .collect();
    let avg_gap = gaps.iter().sum::<u32>() / gaps.len() as u32;
    if avg_gap >= 25 && avg_gap <= 35 {
        Some("monthly")
    } else if avg_gap >= 6 && avg_gap <= 8 {
        Some("weekly")
    } else {
        None
    }
}

fn date_to_absolute_days(date: &str) -> Option<u32> {
    let parts: Vec<&str> = date.splitn(3, '-').collect();
    if parts.len() != 3 {
        return None;
    }
    let y: u32 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    let d: u32 = parts[2].parse().ok()?;
    // Rough absolute day count (good enough for gap detection)
    Some(y * 365 + m * 30 + d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn txn(desc: &str, amount: f64, date: &str) -> Transaction {
        Transaction {
            description: desc.to_string(),
            amount: Money::from_dollars_f64(amount),
            date: date.to_string(),
        }
    }

    #[test]
    fn cluster_empty_transactions() {
        let clusters = cluster_transactions(&[]);
        assert!(clusters.is_empty());
    }

    #[test]
    fn cluster_groups_by_merchant() {
        let txns = vec![
            txn("KROGER #1042", -55.0, "2026-05-01"),
            txn("KROGER #1042", -62.0, "2026-06-01"),
            txn("NETFLIX", -15.99, "2026-05-15"),
        ];
        let clusters = cluster_transactions(&txns);
        assert_eq!(clusters.len(), 2);
        let kroger = clusters.iter().find(|c| c.label.starts_with("KROGER")).unwrap();
        assert_eq!(kroger.count, 2);
    }

    #[test]
    fn cluster_detects_monthly_recurring() {
        let txns = vec![
            txn("NETFLIX", -15.99, "2026-04-15"),
            txn("NETFLIX", -15.99, "2026-05-15"),
            txn("NETFLIX", -15.99, "2026-06-15"),
        ];
        let clusters = cluster_transactions(&txns);
        let netflix = clusters.iter().find(|c| c.label.starts_with("NETFLIX")).unwrap();
        assert!(netflix.is_recurring);
        assert_eq!(netflix.frequency, Some("monthly"));
    }

    #[test]
    fn cluster_detects_weekly_recurring() {
        let txns = vec![
            txn("COFFEE SHOP", -4.50, "2026-06-01"),
            txn("COFFEE SHOP", -4.50, "2026-06-08"),
            txn("COFFEE SHOP", -4.50, "2026-06-15"),
        ];
        let clusters = cluster_transactions(&txns);
        let coffee = clusters.iter().find(|c| c.label.starts_with("COFFEE")).unwrap();
        assert!(coffee.is_recurring);
        assert_eq!(coffee.frequency, Some("weekly"));
    }

    #[test]
    fn single_occurrence_not_recurring() {
        let txns = vec![txn("AMAZON", -29.99, "2026-06-01")];
        let clusters = cluster_transactions(&txns);
        let amazon = clusters.iter().find(|c| c.label.starts_with("AMAZON")).unwrap();
        assert!(!amazon.is_recurring);
        assert!(amazon.frequency.is_none());
    }

    #[test]
    fn varying_amounts_not_recurring() {
        // Amounts vary more than 20%
        let txns = vec![
            txn("GROCERY", -10.0, "2026-05-01"),
            txn("GROCERY", -50.0, "2026-06-01"),
        ];
        let clusters = cluster_transactions(&txns);
        let grocery = clusters.iter().find(|c| c.label.starts_with("GROCERY")).unwrap();
        assert!(!grocery.is_recurring);
    }
}
