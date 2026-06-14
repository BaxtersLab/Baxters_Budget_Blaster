use std::io::Write;
use crate::types::ReconcileResult;

pub trait BudgetPlugin: Send + Sync {
    fn name(&self) -> &'static str;
    fn on_post_pipeline(&self, _result: &ReconcileResult) {}
    fn on_anomaly(&self, _account: &str, _description: &str) {}
    fn on_sync(&self, _account: &str, _status: &str) {}
}

pub struct PluginRegistry {
    plugins: Vec<Box<dyn BudgetPlugin>>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        PluginRegistry { plugins: vec![] }
    }

    pub fn with_plugins(plugins: Vec<Box<dyn BudgetPlugin>>) -> Self {
        PluginRegistry { plugins }
    }

    pub fn register(&mut self, plugin: Box<dyn BudgetPlugin>) {
        self.plugins.push(plugin);
    }

    pub fn fire_post_pipeline(&self, result: &ReconcileResult) {
        for p in &self.plugins {
            p.on_post_pipeline(result);
        }
    }

    pub fn fire_anomaly(&self, account: &str, description: &str) {
        for p in &self.plugins {
            p.on_anomaly(account, description);
        }
    }

    pub fn fire_sync(&self, account: &str, status: &str) {
        for p in &self.plugins {
            p.on_sync(account, status);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub struct LoggingPlugin;

impl BudgetPlugin for LoggingPlugin {
    fn name(&self) -> &'static str {
        "logging"
    }

    fn on_post_pipeline(&self, result: &ReconcileResult) {
        let _ = writeln!(
            std::io::stderr(),
            "[plugin:logging] account={} balance={:.2} delta={:.2}",
            result.account_name,
            result.balance.to_dollars_f64(),
            result.delta.to_dollars_f64()
        );
    }

    fn on_anomaly(&self, account: &str, description: &str) {
        let _ = writeln!(
            std::io::stderr(),
            "[plugin:logging] anomaly account={} description={}",
            account, description
        );
    }

    fn on_sync(&self, account: &str, status: &str) {
        let _ = writeln!(
            std::io::stderr(),
            "[plugin:logging] sync account={} status={}",
            account, status
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{AlertType, Confidence, Money, ReconcileResult};

    fn dummy_result() -> ReconcileResult {
        ReconcileResult {
            account_name: "Checking".to_string(),
            balance: Money::from_dollars_f64(1000.0),
            transactions: vec![],
            delta: Money::ZERO,
            alert_type: AlertType::NoChange,
            confidence: Confidence::High,
            anomaly: None,
        }
    }

    #[test]
    fn empty_registry_fires_without_panic() {
        let reg = PluginRegistry::new();
        reg.fire_post_pipeline(&dummy_result());
        reg.fire_anomaly("Checking", "large_delta");
        reg.fire_sync("Checking", "sent");
    }

    #[test]
    fn logging_plugin_fires_without_panic() {
        let mut reg = PluginRegistry::new();
        reg.register(Box::new(LoggingPlugin));
        reg.fire_post_pipeline(&dummy_result());
        reg.fire_anomaly("Checking", "sudden_drop:-600.00");
        reg.fire_sync("Checking", "sent");
    }

    #[test]
    fn registry_is_empty_when_new() {
        let reg = PluginRegistry::new();
        assert!(reg.is_empty());
    }

    #[test]
    fn registry_not_empty_after_register() {
        let mut reg = PluginRegistry::new();
        reg.register(Box::new(LoggingPlugin));
        assert!(!reg.is_empty());
    }
}
