use core::config::AppConfig;
use core::error::BudgetError;
use core::types::{AccountBalance, AlertType, ReconcileResult};
use reasoning::ledger::LocalLedger;
use reasoning::reconcile::{reconcile, ReconcileInput};
use crate::health::check_health;
use crate::ledger_store::{save_ledger, update_ledger_entry};
use crate::schedualizer_client::send_to_schedualizer;
use crate::sync_log::{append_sync_log, SyncLogEntry};
use base64::Engine;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

/// Number of worker threads serving the reconcile/receipt API. A small pool is
/// enough for a personal app and ensures a slow OCR call on one request can't
/// block /health or /dashboard on another.
const WORKER_THREADS: usize = 4;

pub fn start_server(
    config: Arc<AppConfig>,
    ledger: Arc<Mutex<LocalLedger>>,
) -> Result<(), BudgetError> {
    let server = Arc::new(
        tiny_http::Server::http(config.server.bind_addr.as_str())
            .map_err(|e| BudgetError::InternalError(e.to_string()))?,
    );

    let mut handles = Vec::with_capacity(WORKER_THREADS);
    for _ in 0..WORKER_THREADS {
        let server = Arc::clone(&server);
        let config = Arc::clone(&config);
        let ledger = Arc::clone(&ledger);
        handles.push(thread::spawn(move || loop {
            match server.recv() {
                Ok(request) => handle_request(request, &config, &ledger),
                Err(_) => break,
            }
        }));
    }

    for handle in handles {
        let _ = handle.join();
    }
    Ok(())
}

fn handle_request(
    request: tiny_http::Request,
    config: &AppConfig,
    ledger: &Arc<Mutex<LocalLedger>>,
) {
    let url = request.url().to_string();
    let is_post = *request.method() == tiny_http::Method::Post;
    let is_get = *request.method() == tiny_http::Method::Get;

    if is_post && url == "/reconcile" {
        handle_reconcile(request, config, ledger);
    } else if is_post && url == "/receipt" {
        handle_receipt(request, config, ledger);
    } else if is_post && url == "/trigger" {
        handle_trigger(request, config, ledger);
    } else if is_get && (url == "/" || url == "/dashboard") {
        handle_dashboard(request, config, ledger);
    } else if is_get && url == "/health" {
        handle_health(request, config);
    } else if is_get && url == "/health/ocr" {
        handle_ocr_selftest(request, config);
    } else {
        let _ = request.respond(error_response(404, r#"{"error":"not_found"}"#));
    }
}

/// Reconcile a freshly-read balance against the ledger, persist it, emit the
/// downstream sync, and append the sync log. Returns the reconcile result, or
/// `Err(())` if the ledger mutex was poisoned.
///
/// The ledger lock is released before the (network) sync so a slow Schedualizer
/// can never block other accounts or requests.
fn reconcile_and_emit(
    account_balance: AccountBalance,
    config: &AppConfig,
    ledger: &Arc<Mutex<LocalLedger>>,
) -> Result<ReconcileResult, ()> {
    let result = {
        let mut lock = ledger.lock().map_err(|_| ())?;
        let ledger_entry =
            reasoning::ledger::find_entry(&lock, &account_balance.account_name).cloned();
        let result = reconcile(ReconcileInput { current: account_balance, ledger_entry });
        let date = core::date::current_date_string();
        update_ledger_entry(&mut lock, &result, &date);
        let _ = save_ledger(&lock, config);
        result
    };

    let sync_status = run_sync(&result, config);

    let _ = append_sync_log(config, &SyncLogEntry {
        account_name: result.account_name.clone(),
        delta: result.delta.to_dollars_f64(),
        alert_type: result.alert_type.clone(),
        sync_status: sync_status.to_string(),
    });

    Ok(result)
}

/// Serialize a reconcile outcome into the HTTP response, or a 500 if the ledger
/// lock was poisoned.
fn respond_with_reconcile(request: tiny_http::Request, result: Result<ReconcileResult, ()>) {
    match result {
        Ok(r) => {
            let json = serde_json::to_string(&r).unwrap_or_else(|_| "{}".to_string());
            let _ = request.respond(ok_json_response(&json));
        }
        Err(()) => {
            let _ = request.respond(error_response(500, r#"{"error":"ledger lock poisoned"}"#));
        }
    }
}

fn handle_reconcile(
    mut request: tiny_http::Request,
    config: &AppConfig,
    ledger: &Arc<Mutex<LocalLedger>>,
) {
    let mut body = String::new();
    if request.as_reader().read_to_string(&mut body).is_err() {
        let _ = request.respond(error_response(400, r#"{"error":"failed to read body"}"#));
        return;
    }

    let account_balance: AccountBalance = match serde_json::from_str(&body) {
        Ok(ab) => ab,
        Err(e) => {
            let msg = format!(r#"{{"error":"parse_error: {}"}}"#, e);
            let _ = request.respond(error_response(400, &msg));
            return;
        }
    };

    respond_with_reconcile(request, reconcile_and_emit(account_balance, config, ledger));
}

fn handle_trigger(
    mut request: tiny_http::Request,
    config: &AppConfig,
    ledger: &Arc<Mutex<LocalLedger>>,
) {
    let mut body = String::new();
    let _ = request.as_reader().read_to_string(&mut body);

    // Accept JSON body or HTML form-encoded body (from dashboard "Run Now" button)
    let (account_prefix, screenshot_override) = if body.trim_start().starts_with('{') {
        let v = serde_json::from_str::<serde_json::Value>(&body)
            .unwrap_or(serde_json::json!({}));
        (
            v.get("account").and_then(|a| a.as_str()).map(|s| s.to_lowercase()),
            v.get("screenshot").and_then(|s| s.as_str()).map(|s| s.to_string()),
        )
    } else {
        // form-encoded: "account=Checking"
        let account = body.split('&')
            .find_map(|pair| {
                let mut kv = pair.splitn(2, '=');
                if kv.next() == Some("account") { kv.next().map(|s| s.to_lowercase()) } else { None }
            });
        (account, None)
    };

    let screenshot_path = match screenshot_override {
        Some(p) => PathBuf::from(p),
        None => match find_latest_screenshot(&config.paths.screenshot_dir, account_prefix.as_deref()) {
            Some(p) => p,
            None => {
                let _ = request.respond(error_response(404, r#"{"error":"no_screenshot_found"}"#));
                return;
            }
        },
    };

    let image_input = vision::ingest::ImageInput { path: screenshot_path, crop_rect: None };
    let account_balance = match vision::run_ocr(&image_input, config) {
        Ok(ab) => ab,
        Err(e) => {
            let msg = format!(r#"{{"error":"{}"}}"#, e);
            let _ = request.respond(error_response(422, &msg));
            return;
        }
    };

    respond_with_reconcile(request, reconcile_and_emit(account_balance, config, ledger));
}

/// Accept a receipt image pushed from Schedualizer, persist it to the screenshot
/// directory, then run the full OCR -> reconcile -> sync pipeline on it.
///
/// Body: `{ "filename": string?, "image_base64": string, ... }`. Extra fields
/// (date, amount_hint, category) are accepted and ignored for v1.
fn handle_receipt(
    mut request: tiny_http::Request,
    config: &AppConfig,
    ledger: &Arc<Mutex<LocalLedger>>,
) {
    let mut body = String::new();
    if request.as_reader().read_to_string(&mut body).is_err() {
        let _ = request.respond(error_response(400, r#"{"error":"failed to read body"}"#));
        return;
    }

    let value: serde_json::Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(e) => {
            let msg = format!(r#"{{"error":"parse_error: {}"}}"#, e);
            let _ = request.respond(error_response(400, &msg));
            return;
        }
    };

    let image_b64 = match value.get("image_base64").and_then(|s| s.as_str()) {
        Some(s) if !s.is_empty() => s,
        _ => {
            let _ = request.respond(error_response(400, r#"{"error":"missing image_base64"}"#));
            return;
        }
    };

    let bytes = match base64::engine::general_purpose::STANDARD.decode(image_b64) {
        Ok(b) => b,
        Err(_) => {
            let _ = request.respond(error_response(400, r#"{"error":"invalid base64 image data"}"#));
            return;
        }
    };

    let filename = value.get("filename").and_then(|s| s.as_str()).unwrap_or("receipt.jpg");
    let saved_path = match save_receipt_image(&config.paths.screenshot_dir, filename, &bytes) {
        Ok(p) => p,
        Err(e) => {
            let msg = format!(r#"{{"error":"failed to save receipt: {}"}}"#, e);
            let _ = request.respond(error_response(500, &msg));
            return;
        }
    };

    let image_input = vision::ingest::ImageInput { path: saved_path, crop_rect: None };
    let account_balance = match vision::run_ocr(&image_input, config) {
        Ok(ab) => ab,
        Err(e) => {
            let msg = format!(r#"{{"error":"{}"}}"#, e);
            let _ = request.respond(error_response(422, &msg));
            return;
        }
    };

    respond_with_reconcile(request, reconcile_and_emit(account_balance, config, ledger));
}

/// Persist a decoded receipt image to the screenshot directory under a unique,
/// path-traversal-safe name with a valid image extension. Returns the saved path.
fn save_receipt_image(
    screenshot_dir: &str,
    filename: &str,
    bytes: &[u8],
) -> std::io::Result<PathBuf> {
    let dir = Path::new(screenshot_dir);
    std::fs::create_dir_all(dir)?;

    // Use only the file-name component so a malicious "filename" cannot escape
    // the screenshot directory.
    let base = Path::new(filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("receipt.jpg");

    let ext = match Path::new(base)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .as_deref()
    {
        Some("png") => "png",
        _ => "jpg",
    };
    let stem = Path::new(base).file_stem().and_then(|s| s.to_str()).unwrap_or("receipt");
    let stem = crate::cache::sanitize(stem);

    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let path = dir.join(format!("receipt_{}_{}.{}", ts, stem, ext));
    std::fs::write(&path, bytes)?;
    Ok(path)
}

fn handle_dashboard(
    request: tiny_http::Request,
    config: &AppConfig,
    ledger: &Arc<Mutex<LocalLedger>>,
) {
    let log_lines = last_sync_log_lines(config, 10);
    let html = match ledger.lock() {
        Ok(lock) => build_dashboard_html(&lock, &log_lines),
        Err(_) => build_dashboard_html(&LocalLedger { entries: vec![] }, &[]),
    };

    let response = tiny_http::Response::from_string(html)
        .with_header("Content-Type: text/html; charset=utf-8".parse::<tiny_http::Header>().unwrap());
    let _ = request.respond(response);
}

fn handle_health(request: tiny_http::Request, config: &AppConfig) {
    let status = check_health(config);
    let json = status.to_json();
    let _ = request.respond(ok_json_response(&json));
}

/// Deep OCR check: actually sends a test image to the vision endpoint. Kept off the
/// frequently-polled /health because it runs a real (slow) model inference.
fn handle_ocr_selftest(request: tiny_http::Request, config: &AppConfig) {
    let result = vision::run_ocr_selftest(config);
    let _ = request.respond(ok_json_response(&result.to_json()));
}

fn run_sync(result: &core::types::ReconcileResult, config: &AppConfig) -> &'static str {
    if result.alert_type != AlertType::NoChange {
        match send_to_schedualizer(result, config) {
            Ok(_) => "sent",
            Err(_) => "error",
        }
    } else {
        "skipped"
    }
}

pub fn find_latest_screenshot(screenshot_dir: &str, account_prefix: Option<&str>) -> Option<PathBuf> {
    let dir = Path::new(screenshot_dir);
    if !dir.exists() {
        return None;
    }
    let entries: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            let is_image = name.ends_with(".png") || name.ends_with(".jpg") || name.ends_with(".jpeg");
            if !is_image {
                return false;
            }
            match account_prefix {
                Some(prefix) => name.starts_with(prefix),
                None => true,
            }
        })
        .collect();

    entries.into_iter()
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path())
}

fn last_sync_log_lines(config: &AppConfig, n: usize) -> Vec<String> {
    let path = Path::new(&config.paths.cache_dir).join("sync.log");
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return vec![],
    };
    let all: Vec<_> = content.lines().filter(|l| !l.is_empty()).collect();
    let start = all.len().saturating_sub(n);
    all[start..].iter().rev().map(|s| s.to_string()).collect()
}

pub fn build_dashboard_html(ledger: &LocalLedger, sync_log_lines: &[String]) -> String {
    let mut account_rows = String::new();
    let mut detail_sections = String::new();

    for entry in &ledger.entries {
        let delta_class = if entry.last_delta.cents() < 0 {
            "neg"
        } else if entry.last_delta.cents() > 0 {
            "pos"
        } else {
            ""
        };
        let delta_str = if entry.last_delta.cents() >= 0 {
            format!("+${:.2}", entry.last_delta.to_dollars_f64())
        } else {
            format!("-${:.2}", entry.last_delta.abs().to_dollars_f64())
        };
        let alert_label = match entry.last_alert.as_str() {
            "balance_change" => "BalanceChange",
            "new_transactions" => "NewTransactions",
            _ => "NoChange",
        };
        let anomaly_badge = match &entry.last_anomaly {
            Some(a) => format!(" <span class=\"anomaly\" title=\"{}\">!</span>", a),
            None => String::new(),
        };
        account_rows.push_str(&format!(
            "<tr><td><a href=\"#{}\">{}{}</a></td><td>${:.2}</td><td class=\"{}\"><b>{}</b></td><td>{}</td><td>{}</td><td>{}</td></tr>\n",
            entry.account_name.replace(' ', "-"),
            entry.account_name,
            anomaly_badge,
            entry.last_known_balance.to_dollars_f64(),
            delta_class,
            delta_str,
            alert_label,
            entry.last_updated,
            entry.last_transactions.len(),
        ));

        let mut txn_rows = String::new();
        let show_txns: Vec<_> = entry.last_transactions.iter().take(10).collect();
        if show_txns.is_empty() {
            txn_rows = "<tr><td colspan=\"3\">No transactions.</td></tr>".to_string();
        } else {
            for t in &show_txns {
                let amt_class = if t.amount.cents() < 0 { "neg" } else { "pos" };
                txn_rows.push_str(&format!(
                    "<tr><td>{}</td><td class=\"{}\">{:.2}</td><td>{}</td></tr>\n",
                    t.description, amt_class, t.amount.to_dollars_f64(), t.date
                ));
            }
        }

        let run_now_form = format!(
            r#"<form method="post" action="/trigger" style="display:inline">
<input type="hidden" name="account" value="{}">
<button type="submit" class="btn">Run Now</button>
</form>"#,
            entry.account_name
        );

        detail_sections.push_str(&format!(
            r#"<section id="{anchor}">
<h3>{name} {run_now}</h3>
<table>
<tr><th>Description</th><th>Amount</th><th>Date</th></tr>
{txns}
</table>
</section>
"#,
            anchor = entry.account_name.replace(' ', "-"),
            name = entry.account_name,
            run_now = run_now_form,
            txns = txn_rows,
        ));
    }

    if account_rows.is_empty() {
        account_rows = "<tr><td colspan=\"6\">No accounts yet.</td></tr>\n".to_string();
    }

    let log_section = if sync_log_lines.is_empty() {
        "<p>No sync log entries yet.</p>".to_string()
    } else {
        let lines: String = sync_log_lines
            .iter()
            .map(|l| format!("{}\n", l))
            .collect();
        format!("<pre class=\"log\">{}</pre>", lines)
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head><meta charset="utf-8"><title>Budget Blaster</title>
<style>
*{{box-sizing:border-box}}
body{{font-family:monospace;padding:1.5em;background:#1a1a1a;color:#e0e0e0;max-width:960px;margin:0 auto}}
h1{{color:#7ec8e3;margin-bottom:0.25em}}
h2{{color:#a0c878;margin-top:1.5em;border-bottom:1px solid #333;padding-bottom:0.25em}}
h3{{color:#d4a;margin-top:1.2em}}
table{{border-collapse:collapse;width:100%;margin-top:0.5em;font-size:0.92em}}
th,td{{border:1px solid #444;padding:7px 11px;text-align:left}}
th{{background:#2a2a2a;color:#ccc}}
.neg{{color:#f87171}}.pos{{color:#4ade80}}
.anomaly{{color:#fbbf24;font-weight:bold;cursor:help;margin-left:4px}}
.log{{background:#111;border:1px solid #333;padding:1em;word-break:break-all;font-size:0.87em;max-height:300px;overflow-y:auto}}
.btn{{background:#2e4a6e;color:#7ec8e3;border:1px solid #3a6b9a;padding:3px 10px;cursor:pointer;font-family:monospace;border-radius:3px}}
.btn:hover{{background:#3a6b9a}}
section{{margin-top:1.5em;padding:1em;background:#1f1f1f;border:1px solid #2e2e2e;border-radius:4px}}
#health-bar{{font-size:0.85em;color:#888;margin-top:0.25em;min-height:1.2em}}
</style></head>
<body>
<h1>Budget Blaster</h1>
<div id="health-bar">checking system health...</div>
<script>
fetch('/health').then(function(r){{return r.json()}}).then(function(h){{
  var c=h.overall==='healthy'?'#4ade80':h.overall==='degraded'?'#facc15':'#f87171';
  document.getElementById('health-bar').style.color=c;
  document.getElementById('health-bar').textContent=
    'system:'+h.overall+' | ocr:'+(h.ocr_reachable?'up':'DOWN')+
    ' | sync:'+(h.schedualizer_reachable?'up':'DOWN')+
    ' | ledger:'+(h.ledger_writable?'ok':'LOCKED');
}}).catch(function(){{document.getElementById('health-bar').textContent='health check unavailable';}});
</script>
<div style="margin-top:0.5em">
<button class="btn" onclick="testOcr()">Test OCR</button>
<span id="ocr-result" style="margin-left:8px;font-size:0.85em;color:#888"></span>
</div>
<script>
function testOcr(){{
  var el=document.getElementById('ocr-result'); el.textContent='testing OCR (runs the model)...';
  fetch('/health/ocr').then(function(r){{return r.json()}}).then(function(j){{
    var c=j.ocr==='functional'?'#4ade80':j.ocr==='reachable'?'#facc15':'#f87171';
    el.style.color=c; el.textContent='OCR: '+j.ocr+' - '+j.detail;
  }}).catch(function(){{el.textContent='OCR test failed';}});
}}
</script>
<h2>Accounts</h2>
<table>
<tr><th>Account</th><th>Balance</th><th>Delta</th><th>Alert</th><th>Updated</th><th>Txns</th></tr>
{account_rows}</table>
<h2>Account Details</h2>
{detail_sections}
<h2>Recent Sync Activity</h2>
{log_section}
</body></html>"#,
        account_rows = account_rows,
        detail_sections = detail_sections,
        log_section = log_section,
    )
}

fn ok_json_response(json: &str) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    tiny_http::Response::from_string(json)
        .with_header("Content-Type: application/json".parse::<tiny_http::Header>().unwrap())
}

fn error_response(code: u16, body: &str) -> tiny_http::Response<std::io::Cursor<Vec<u8>>> {
    tiny_http::Response::from_string(body)
        .with_status_code(code)
        .with_header("Content-Type: application/json".parse::<tiny_http::Header>().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::types::Money;
    use reasoning::ledger::{LedgerEntry, LocalLedger};
    use std::env::temp_dir;

    #[test]
    fn find_latest_screenshot_empty_dir_returns_none() {
        let dir = temp_dir().join("bb_ss_empty");
        std::fs::create_dir_all(&dir).unwrap();
        assert!(find_latest_screenshot(dir.to_str().unwrap(), None).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn find_latest_screenshot_nonexistent_dir_returns_none() {
        assert!(find_latest_screenshot("/nonexistent/path/zzz_bb", None).is_none());
    }

    #[test]
    fn find_latest_screenshot_finds_png() {
        let dir = temp_dir().join("bb_ss_png");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("checking_001.png"), b"fake").unwrap();
        assert!(find_latest_screenshot(dir.to_str().unwrap(), None).is_some());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn find_latest_screenshot_ignores_non_images() {
        let dir = temp_dir().join("bb_ss_noimg");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("data.txt"), b"x").unwrap();
        assert!(find_latest_screenshot(dir.to_str().unwrap(), None).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn find_latest_screenshot_filters_by_prefix() {
        let dir = temp_dir().join("bb_ss_filter");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("checking_001.png"), b"c").unwrap();
        std::fs::write(dir.join("savings_001.png"), b"s").unwrap();
        let result = find_latest_screenshot(dir.to_str().unwrap(), Some("savings"));
        assert!(result.is_some());
        let name = result.unwrap().file_name().unwrap().to_string_lossy().to_string();
        assert!(name.starts_with("savings"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn find_latest_screenshot_prefix_no_match_returns_none() {
        let dir = temp_dir().join("bb_ss_nomatch");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("checking_001.png"), b"c").unwrap();
        let result = find_latest_screenshot(dir.to_str().unwrap(), Some("savings"));
        assert!(result.is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    fn make_entry(name: &str, balance: f64, delta: f64, alert: &str) -> LedgerEntry {
        LedgerEntry {
            account_name: name.to_string(),
            last_known_balance: Money::from_dollars_f64(balance),
            last_transactions: vec![],
            last_updated: "2026-06-09".to_string(),
            last_delta: Money::from_dollars_f64(delta),
            last_alert: alert.to_string(),
            recent_deltas: vec![],
            consecutive_low_confidence: 0,
            last_anomaly: None,
        }
    }

    #[test]
    fn dashboard_html_contains_account() {
        let ledger = LocalLedger { entries: vec![make_entry("Checking", 1000.0, -50.0, "balance_change")] };
        let html = build_dashboard_html(&ledger, &[]);
        assert!(html.contains("Checking"));
        assert!(html.contains("1000.00"));
        assert!(html.contains("No sync log entries yet."));
    }

    #[test]
    fn dashboard_html_shows_delta_and_alert() {
        let ledger = LocalLedger { entries: vec![make_entry("Checking", 1000.0, -50.0, "balance_change")] };
        let html = build_dashboard_html(&ledger, &[]);
        assert!(html.contains("BalanceChange"));
        assert!(html.contains("-$50.00"));
    }

    #[test]
    fn dashboard_html_shows_log_lines() {
        let ledger = LocalLedger { entries: vec![] };
        let lines = vec!["account=X delta=+50.00 alert=balance_change status=sent".to_string()];
        let html = build_dashboard_html(&ledger, &lines);
        assert!(html.contains("balance_change"));
        assert!(html.contains("status=sent"));
    }

    #[test]
    fn dashboard_html_empty_ledger_shows_placeholder() {
        let ledger = LocalLedger { entries: vec![] };
        let html = build_dashboard_html(&ledger, &[]);
        assert!(html.contains("No accounts yet."));
    }

    #[test]
    fn dashboard_html_is_valid_html() {
        let ledger = LocalLedger { entries: vec![] };
        let html = build_dashboard_html(&ledger, &[]);
        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(html.contains("</html>"));
    }

    #[test]
    fn dashboard_html_shows_anomaly_badge_when_present() {
        let mut entry = make_entry("Checking", 1000.0, -600.0, "balance_change");
        entry.last_anomaly = Some("sudden_drop:-600.00".to_string());
        let ledger = LocalLedger { entries: vec![entry] };
        let html = build_dashboard_html(&ledger, &[]);
        assert!(html.contains("class=\"anomaly\""));
        assert!(html.contains("sudden_drop"));
    }

    #[test]
    fn dashboard_html_no_anomaly_badge_when_none() {
        let ledger = LocalLedger { entries: vec![make_entry("Checking", 1000.0, 0.0, "no_change")] };
        let html = build_dashboard_html(&ledger, &[]);
        assert!(!html.contains("class=\"anomaly\""));
    }

    #[test]
    fn dashboard_html_contains_health_bar() {
        let ledger = LocalLedger { entries: vec![] };
        let html = build_dashboard_html(&ledger, &[]);
        assert!(html.contains("health-bar"));
        assert!(html.contains("/health"));
    }
}
