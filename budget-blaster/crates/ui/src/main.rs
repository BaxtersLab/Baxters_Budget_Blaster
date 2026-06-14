mod args;
mod orchestrator;
mod pipeline;

use core::config::AppConfig;
use std::path::Path;
use std::sync::{Arc, Mutex};

fn main() {
    let cli = match args::parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };

    let config = match &cli.config {
        Some(path) => AppConfig::from_file(path).unwrap_or_else(|e| {
            eprintln!("Failed to load config: {}", e);
            std::process::exit(1);
        }),
        None => AppConfig::default(),
    };

    if let Err(e) = config.validate() {
        eprintln!("Config error: {}", e);
        std::process::exit(1);
    }

    if cli.save_default_config {
        let path = Path::new("config.json");
        AppConfig::save_default(path).unwrap_or_else(|e| {
            eprintln!("Failed to save default config: {}", e);
            std::process::exit(1);
        });
        println!("Default config saved to config.json");
        return;
    }

    if let Err(e) = sync::ensure_cache_dir(&config) {
        eprintln!("Warning: could not create cache dir: {}", e);
    }

    if cli.selftest {
        let result = vision::run_ocr_selftest(&config);
        println!("OCR self-test: {} — {}", result.status.as_str(), result.detail);
        std::process::exit(if result.status == vision::OcrStatus::Functional { 0 } else { 1 });
    }

    if let Some(trigger_name) = &cli.trigger {
        core::log::budget_log("trigger", "start", Some(trigger_name));
        match sync::trigger_remote_dexter(trigger_name, &config) {
            Ok(()) => {
                core::log::budget_log("trigger", "ok", None);
            }
            Err(e) => {
                eprintln!("Trigger error: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    if cli.run_all {
        let mut ledger = sync::load_ledger(&config).unwrap_or_else(|e| {
            eprintln!("Warning: could not load ledger: {}", e);
            reasoning::ledger::LocalLedger { entries: vec![] }
        });
        let results = orchestrator::run_all_accounts(&config, &mut ledger);
        orchestrator::print_orchestrator_summary(&results);
        let any_err = results.iter().any(|r| r.result.is_err());
        if any_err {
            std::process::exit(1);
        }
        return;
    }

    if let Some(screenshot) = &cli.screenshot {
        let mut ledger = sync::load_ledger(&config).unwrap_or_else(|e| {
            eprintln!("Warning: could not load ledger: {}", e);
            reasoning::ledger::LocalLedger { entries: vec![] }
        });

        core::log::budget_log("pipeline", "start", None);
        match pipeline::run_pipeline(screenshot, &config, &mut ledger) {
            Ok(result) => {
                core::log::budget_log("pipeline", "ok", None);
                println!("{}", pipeline::format_result_summary(&result));
            }
            Err(e) => {
                core::log::budget_log("pipeline", "fail", Some(&e.to_string()));
                eprintln!("Pipeline error: {}", e);
                std::process::exit(1);
            }
        }
        return;
    }

    // Server / daily mode — listen for AccountBalance POSTs on port 8082
    let ledger = sync::load_ledger(&config).unwrap_or_else(|_| {
        reasoning::ledger::LocalLedger { entries: vec![] }
    });
    let config_arc = Arc::new(config);
    let ledger_arc = Arc::new(Mutex::new(ledger));

    core::log::budget_log("server", "start", Some(config_arc.server.bind_addr.as_str()));
    if let Err(e) = sync::start_server(config_arc, ledger_arc) {
        eprintln!("Server error: {}", e);
        std::process::exit(1);
    }
}
