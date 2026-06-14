use core::error::BudgetError;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct CliArgs {
    pub screenshot: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub save_default_config: bool,
    pub trigger: Option<String>,
    pub run_all: bool,
    pub selftest: bool,
}

pub fn parse_args() -> Result<CliArgs, BudgetError> {
    let mut args = std::env::args().skip(1);
    let mut result = CliArgs {
        screenshot: None,
        config: None,
        save_default_config: false,
        trigger: None,
        run_all: false,
        selftest: false,
    };

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => {
                result.screenshot = args.next().map(PathBuf::from);
            }
            "--config" => {
                result.config = args.next().map(PathBuf::from);
            }
            "--save-default-config" => {
                result.save_default_config = true;
            }
            "--trigger" => {
                result.trigger = args.next();
            }
            "--run-all" => {
                result.run_all = true;
            }
            "--selftest" => {
                result.selftest = true;
            }
            "--version" | "-v" => {
                println!("budget-blaster {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--help" | "-h" => {
                print_help();
                std::process::exit(0);
            }
            unknown => {
                return Err(BudgetError::ParseError(format!(
                    "unrecognized flag: {}",
                    unknown
                )));
            }
        }
    }

    Ok(result)
}

fn print_help() {
    println!("budget-blaster {}", env!("CARGO_PKG_VERSION"));
    println!();
    println!("Usage: budget-blaster [OPTIONS]");
    println!();
    println!("Options:");
    println!("  --screenshot <path>      Run one-shot pipeline on a screenshot file");
    println!("  --config <path>          Load config from a JSON file");
    println!("  --save-default-config    Write default config.json and exit");
    println!("  --trigger <name>         Send trigger command to RemoteDexter");
    println!("  --run-all                Run pipeline for all enabled accounts in config");
    println!("  --selftest               Send a test image to the OCR endpoint; report if vision works");
    println!("  --version, -v            Print version and exit");
    println!("  --help, -h               Print this help and exit");
    println!();
    println!("Server mode (no flags): listens on the configured bind address");
    println!("  (server.bind_addr, default 127.0.0.1:8082; set 0.0.0.0:8082 for LAN)");
    println!("  POST /reconcile    Accept AccountBalance JSON, reconcile, sync");
    println!("  POST /receipt      Accept a pushed receipt image, OCR + run pipeline");
    println!("  POST /trigger      Find latest screenshot, run full pipeline");
    println!("  GET  /             Status dashboard");
    println!("  GET  /health       Lightweight reachability + config status");
    println!("  GET  /health/ocr   Deep OCR self-test (sends a test image)");
}
