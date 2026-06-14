# Budget Blaster — Maintenance Guide (Phase 6)

This document describes ongoing maintenance procedures, diagnostic tools,
and zero-drift best practices for Budget Blaster.

---

## System Health Check

Budget Blaster exposes a `/health` JSON endpoint (GET `http://127.0.0.1:8082/health`)
when running in server mode. The response includes:

```json
{
  "ocr_reachable": true,
  "schedualizer_reachable": true,
  "remote_dexter_reachable": true,
  "ledger_writable": true,
  "config_valid": true,
  "overall": "healthy"
}
```

**`overall` values:**
- `"healthy"` — OCR up, ledger writable, config valid
- `"unhealthy"` — OCR down, ledger unwritable, or config missing required fields
- `"degraded"` — Schedualizer or RemoteDexter unreachable but core functions OK

The dashboard at `http://127.0.0.1:8082/` shows the health indicator automatically
(updates via fetch on page load — no page reload required).

---

## Anomaly Detection

The anomaly engine runs on every reconcile. Detected anomalies are:

| Code | Trigger | Threshold |
|------|---------|-----------|
| `sudden_drop:<amount>` | delta < -$500 | Hard-coded $500 |
| `large_delta_ratio:<N>x` | delta > 3× rolling average | Requires ≥3 delta history |
| `low_confidence_streak:<N>` | OCR confidence = Low for N consecutive runs | Threshold: 2 runs |

When an anomaly fires:
1. The `reconcile` log line gains `anomaly=<code>`
2. The `ReconcileResult.anomaly` field is populated
3. The sync payload to Schedualizer includes `anomaly=<code>`
4. Registered plugins receive `on_anomaly(account, code)` event
5. The dashboard account row shows a yellow `!` badge (hover for code)

**No automatic action is taken** — anomaly detection is observational only.
You review and decide what (if anything) to do.

---

## Ledger Compaction & Archival

The ledger (`data/ledger.json`) stores the rolling delta history per account.
By default, the last 90 deltas and 50 transactions are kept per account.

To compact and archive:

```rust
// In code (e.g., a scheduled maintenance script):
sync::archive_and_compact(&mut ledger, &config)?;
sync::save_ledger(&ledger, &config)?;
```

The `archive_and_compact` function:
1. Appends a snapshot of all accounts to `data/cache/archive/YYYY-MM.jsonl`
2. Truncates `recent_deltas` to 90 entries and `last_transactions` to 50 entries

Archive files are plain JSON-lines format — one snapshot per line, human-readable.

**When to compact:** Monthly, or when `data/ledger.json` grows past ~1 MB.
The CLI does not yet have a `--compact` flag; add it to `args.rs` when needed.

---

## Plugin System

Budget Blaster supports compile-time plugins via `core::plugin::BudgetPlugin`.

**Built-in plugin:** `core::plugin::LoggingPlugin` — logs all pipeline events to stderr.

**To add a custom plugin:**

1. Implement `BudgetPlugin` in your code:

```rust
use core::plugin::BudgetPlugin;
use core::types::ReconcileResult;

struct MyAlertPlugin;

impl BudgetPlugin for MyAlertPlugin {
    fn name(&self) -> &'static str { "my_alert" }

    fn on_anomaly(&self, account: &str, description: &str) {
        eprintln!("ALERT: {} anomaly on {}", description, account);
    }
}
```

2. Wire it into the pipeline in `crates/ui/src/pipeline.rs` or `main.rs`:

```rust
let mut plugins = core::plugin::PluginRegistry::new();
plugins.register(Box::new(MyAlertPlugin));
crate::pipeline::run_pipeline_with_plugins(path, config, ledger, &plugins)?;
```

All plugin calls are synchronous and fire on the main thread. Keep them fast.

---

## Transaction Clustering

The `reasoning::clustering::cluster_transactions(txns)` function groups
transactions by merchant (first 2 words of description) and detects recurring
patterns:

- **Monthly** — same-amount transactions ~30 days apart
- **Weekly** — same-amount transactions ~7 days apart

Results are available per-account for inspection. They are not yet surfaced
in the dashboard or sync payload. To add: call `cluster_transactions` in
`pipeline.rs` after reconcile and serialize the result to the cache.

---

## 30-Day Simulation Test

To verify zero drift over a simulated 30-day period:

```bash
cargo test -- rolling clustering anomaly --nocapture
```

These tests exercise the rolling delta engine, clustering, and anomaly rules
against crafted data sets. They are deterministic and should always pass.

For a live simulation:
1. Create 30 screenshots with known balances (or mock OCR in tests).
2. Run `cargo test multi_account_ledger_roundtrip` — confirms ledger isolation.
3. Run `compact_ledger_affects_all_entries` — confirms compaction doesn't corrupt.

---

## Zero-Drift Checklist

Run this before any release or after a long idle period:

- [ ] `cargo build` — zero warnings
- [ ] `cargo test` — all tests green (target: 109+)
- [ ] `data/ledger.json` — valid JSON, no truncated entries
- [ ] `data/cache/sync.log` — last 10 lines look correct
- [ ] `/health` → `"overall":"healthy"` (when server running)
- [ ] Screenshot prefix matches account name in config
- [ ] `data/cache/archive/` exists if compaction has been run

---

## Known Operational Gaps (from Phase 4–6 audit)

| Gap | Risk | Mitigation |
|-----|------|------------|
| Partial account name (e.g., "Checki") creates shadow ledger entry | Low (single user) | Take full-page screenshots |
| No `--compact` CLI flag | Low | Call `archive_and_compact` programmatically |
| Two simultaneous instances race on `ledger.tmp` | Low (desktop tool) | Run one instance at a time |
| RemoteDexter sync failures are silently swallowed | Low | Check `sync.log` for `status=error` |
| No confidence threshold gate (low-conf flows through) | Medium | Watch for `low_confidence_streak` anomaly |

---

## File Map

```
budget-blaster/
├── crates/
│   ├── core/src/
│   │   ├── config.rs      — AppConfig, EndpointConfig, AccountConfig
│   │   ├── date.rs        — YYYY-MM-DD from SystemTime (no external crates)
│   │   ├── error.rs       — BudgetError enum
│   │   ├── log.rs         — budget_log(step, status, detail)
│   │   ├── plugin.rs      — BudgetPlugin trait, PluginRegistry, LoggingPlugin
│   │   └── types.rs       — AccountBalance, ReconcileResult, SyncPayload, ...
│   ├── reasoning/src/
│   │   ├── anomaly.rs     — detect_anomaly(delta, confidence, history, streak)
│   │   ├── clustering.rs  — cluster_transactions(txns) → Vec<TransactionCluster>
│   │   ├── ledger.rs      — LedgerEntry, LocalLedger, find_entry
│   │   ├── reconcile.rs   — reconcile(ReconcileInput) → ReconcileResult
│   │   └── rolling.rs     — push_delta, rolling_avg_abs
│   ├── sync/src/
│   │   ├── cache.rs       — ensure_cache_dir, write_cache_entry
│   │   ├── compaction.rs  — compact_ledger, archive_and_compact
│   │   ├── health.rs      — check_health → HealthStatus, /health JSON
│   │   ├── http_client.rs — OnceLock<reqwest::blocking::Client>
│   │   ├── ledger_store.rs — load/save/update_ledger_entry
│   │   ├── remote_dexter.rs — trigger_remote_dexter, trigger_account
│   │   ├── schedualizer_client.rs — send_to_schedualizer
│   │   ├── server.rs      — start_server, build_dashboard_html, /health
│   │   └── sync_log.rs    — append_sync_log
│   ├── vision/src/        — OCR pipeline (GGUF/llama.cpp)
│   └── ui/src/
│       ├── args.rs        — CLI arg parsing
│       ├── main.rs        — entry point
│       ├── orchestrator.rs — --run-all multi-account loop
│       └── pipeline.rs    — run_pipeline, run_pipeline_with_plugins
└── data/
    ├── ledger.json        — persistent account state
    └── cache/
        ├── sync.log       — append-only sync audit trail
        └── archive/       — monthly JSON-lines snapshots (post-compaction)
```

---

## Version History

| Phase | Tracks | Key Additions |
|-------|--------|---------------|
| 4 | A–D | Scenario gauntlet, UX hardening, date fix, guardrail audit |
| 5 | A–F | Multi-account orchestration, OnceLock HTTP client, dashboard v2, packaging docs |
| 6 | A–F | Anomaly detection, clustering, compaction, health, plugin architecture |
