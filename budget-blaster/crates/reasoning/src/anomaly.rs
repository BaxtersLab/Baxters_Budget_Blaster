use core::types::{Confidence, Money};
use crate::rolling::rolling_avg_abs;

pub const LARGE_DELTA_MULTIPLIER: f64 = 3.0;
/// $500.00, expressed in cents.
pub const SUDDEN_DROP_THRESHOLD_CENTS: i64 = 50_000;
pub const MIN_HISTORY_FOR_ROLLING: usize = 3;
pub const LOW_CONFIDENCE_STREAK_LIMIT: u32 = 2;

pub fn detect_anomaly(
    delta: Money,
    confidence: &Confidence,
    recent_deltas: &[Money],
    consecutive_low: u32,
) -> Option<String> {
    // Low-confidence OCR streak
    if *confidence == Confidence::Low {
        let streak = consecutive_low + 1;
        if streak >= LOW_CONFIDENCE_STREAK_LIMIT {
            return Some(format!("low_confidence_streak:{}", streak));
        }
    }

    // Sudden large drop (regardless of history)
    if delta.cents() < -SUDDEN_DROP_THRESHOLD_CENTS {
        return Some(format!("sudden_drop:{:.2}", delta.to_dollars_f64()));
    }

    // Large delta relative to rolling history (averages are in cents)
    if recent_deltas.len() >= MIN_HISTORY_FOR_ROLLING {
        if let Some(avg_abs) = rolling_avg_abs(recent_deltas) {
            let delta_abs = delta.abs().cents() as f64;
            if avg_abs > 0.5 && delta_abs > LARGE_DELTA_MULTIPLIER * avg_abs {
                return Some(format!("large_delta_ratio:{:.1}x", delta_abs / avg_abs));
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(dollars: f64) -> Money {
        Money::from_dollars_f64(dollars)
    }

    #[test]
    fn no_anomaly_normal_delta() {
        let deltas = vec![m(50.0), m(-30.0), m(20.0), m(-10.0)];
        let result = detect_anomaly(m(40.0), &Confidence::High, &deltas, 0);
        assert!(result.is_none());
    }

    #[test]
    fn sudden_drop_detected() {
        let result = detect_anomaly(m(-600.0), &Confidence::High, &[], 0);
        assert!(result.is_some());
        assert!(result.unwrap().starts_with("sudden_drop"));
    }

    #[test]
    fn sudden_drop_at_threshold_not_triggered() {
        // Exactly at threshold is NOT a drop (must be strictly less)
        let result = detect_anomaly(m(-500.0), &Confidence::High, &[], 0);
        assert!(result.is_none());
    }

    #[test]
    fn large_delta_ratio_triggered() {
        // avg_abs = (10+10+10)/3 = 10; delta = 35 > 3*10 = 30 → anomaly
        let deltas = vec![m(10.0), m(-10.0), m(10.0)];
        let result = detect_anomaly(m(35.0), &Confidence::High, &deltas, 0);
        assert!(result.is_some());
        assert!(result.unwrap().starts_with("large_delta_ratio"));
    }

    #[test]
    fn large_delta_insufficient_history_no_anomaly() {
        // Only 2 items in history — below MIN_HISTORY_FOR_ROLLING
        let deltas = vec![m(10.0), m(-10.0)];
        let result = detect_anomaly(m(35.0), &Confidence::High, &deltas, 0);
        assert!(result.is_none());
    }

    #[test]
    fn low_confidence_streak_triggered() {
        // consecutive_low = 2, confidence = Low → streak = 3 >= 2 → anomaly
        let result = detect_anomaly(Money::ZERO, &Confidence::Low, &[], 2);
        assert!(result.is_some());
        assert!(result.unwrap().starts_with("low_confidence_streak"));
    }

    #[test]
    fn first_low_confidence_no_anomaly() {
        // consecutive_low = 0, confidence = Low → streak = 1 < 2 → no anomaly
        let result = detect_anomaly(Money::ZERO, &Confidence::Low, &[], 0);
        assert!(result.is_none());
    }

    #[test]
    fn no_anomaly_empty_delta_no_history() {
        let result = detect_anomaly(Money::ZERO, &Confidence::High, &[], 0);
        assert!(result.is_none());
    }
}
