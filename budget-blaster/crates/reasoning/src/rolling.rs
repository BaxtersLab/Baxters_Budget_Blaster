use core::types::Money;

pub const MAX_DELTA_HISTORY: usize = 90;

pub fn push_delta(deltas: &mut Vec<Money>, delta: Money) {
    deltas.insert(0, delta);
    if deltas.len() > MAX_DELTA_HISTORY {
        deltas.truncate(MAX_DELTA_HISTORY);
    }
}

/// Average of the absolute deltas, expressed in cents (as f64 so the caller can
/// compute ratios without integer-division loss).
pub fn rolling_avg_abs(deltas: &[Money]) -> Option<f64> {
    if deltas.is_empty() {
        return None;
    }
    let sum: i64 = deltas.iter().map(|d| d.abs().cents()).sum();
    Some(sum as f64 / deltas.len() as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_delta_prepends() {
        let mut v = vec![Money::from_cents(1000), Money::from_cents(2000)];
        push_delta(&mut v, Money::from_cents(500));
        assert_eq!(v[0], Money::from_cents(500));
        assert_eq!(v[1], Money::from_cents(1000));
        assert_eq!(v[2], Money::from_cents(2000));
    }

    #[test]
    fn push_delta_caps_at_max() {
        let mut v: Vec<Money> = (0..MAX_DELTA_HISTORY as i64).map(Money::from_cents).collect();
        push_delta(&mut v, Money::from_cents(99900));
        assert_eq!(v.len(), MAX_DELTA_HISTORY);
        assert_eq!(v[0], Money::from_cents(99900));
    }

    #[test]
    fn rolling_avg_abs_empty_returns_none() {
        assert!(rolling_avg_abs(&[]).is_none());
    }

    #[test]
    fn rolling_avg_abs_symmetric() {
        // 100, -100, 50, -50 dollars → avg abs of 75.00 → 7500 cents
        let deltas = vec![
            Money::from_dollars_f64(100.0),
            Money::from_dollars_f64(-100.0),
            Money::from_dollars_f64(50.0),
            Money::from_dollars_f64(-50.0),
        ];
        let avg = rolling_avg_abs(&deltas).unwrap();
        assert!((avg - 7500.0).abs() < 0.001);
    }

    #[test]
    fn rolling_avg_abs_single() {
        let avg = rolling_avg_abs(&[Money::from_dollars_f64(42.0)]).unwrap();
        assert!((avg - 4200.0).abs() < 0.001);
    }
}
