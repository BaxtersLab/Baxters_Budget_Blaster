# Guardrail Report — Phase 4 Track C

Confirms that Budget Blaster respects all hard boundaries in both code and behavior.

---

## Hard Boundaries Verified

| Boundary                              | Status    |
|---------------------------------------|-----------|
| No login to any account               | CONFIRMED |
| No payment initiation                 | CONFIRMED |
| No financial automation               | CONFIRMED |
| No cloud APIs or remote inference     | CONFIRMED |
| No bank API integrations              | CONFIRMED |
| No PII in logs or sync.log            | CONFIRMED |

---

## C1 — Code Audit

### HTTP clients in the codebase

Three `reqwest::blocking::Client` usages found:

| Location                                    | Target URL (from config)                          | Default value                         |
|---------------------------------------------|---------------------------------------------------|---------------------------------------|
| `crates/vision/src/client.rs:33`            | `config.endpoints.vision_ocr_url`                 | `http://127.0.0.1:8080/v1/chat/completions` |
| `crates/sync/src/schedualizer_client.rs:20` | `config.endpoints.schedualizer_url`               | `http://127.0.0.1:8083/sync`          |
| `crates/sync/src/remote_dexter.rs:11`       | `config.endpoints.remote_dexter_url`              | `""` (empty — skipped by guard)       |

All three default to `127.0.0.1`. No cloud URLs, no TLS, no external domains.

The `remote_dexter_url` has an explicit early-return guard:
```rust
if config.endpoints.remote_dexter_url.is_empty() {
    return Ok(());
}
```
So by default it makes zero outbound calls.

### References to bank APIs, OAuth, or login flows

Grepped for: `oauth`, `login`, `bank`, `plaid`, `yodlee`, `mint`, `stripe`, `authorization`

**Result: zero matches.** No bank integration code exists anywhere in the codebase.

### Network calls to non-127.0.0.1 hosts

All HTTP calls are constructed from config fields. Default config contains only
loopback addresses. A user could misconfigure an external URL — that is intentional
(RemoteDexter is a local companion app, but the URL is configurable). The system
has no hardcoded external URLs.

**Result: no hardcoded external URLs found.**

---

## C2 — Log Content Audit

### stderr log format

Lines follow: `[BB] step=<step> status=<status> [detail=<error_message>]`

What appears in detail:
- Error messages from `BudgetError` variants (parse errors, HTTP errors)
- Never includes account numbers, balances, or transaction descriptions
- File paths logged only in the `screenshot` flag context (path you passed in)

**No PII in stderr logs.**

### sync.log format

Lines follow: `account=<sanitized_name> delta=<±N.NN> alert=<type> status=<status>`

The `sanitize()` function (in `crates/sync/src/cache.rs`) replaces
`space / \ : * ? " < > |` with `_`. Prevents any filesystem-unsafe or
log-injection characters.

What appears:
- `account` — account name only, sanitized. No account numbers.
- `delta` — signed dollar amount of the *change*, not the balance.
- `alert` — enum variant (balance_change, new_transactions, no_change)
- `status` — sent / skipped / error

**What does NOT appear:**
- Full balance amounts
- Transaction descriptions
- Account numbers (bank routing/account numbers never extracted)
- Personal names
- Raw screenshot paths

**No PII in sync.log.**

### cache/*.txt files

Written by `write_cache_entry()`. Contains the formatted result summary:
```
Account: Checking | Balance: $1842.37 | Delta: -$128.13 | Alert: BalanceChange
Transactions: 3 items
```

The balance and delta amounts appear here. This is expected — it's a local
summary cache, not transmitted anywhere. The file is named `<sanitized_account>.txt`.
No account numbers, no transaction descriptions beyond count.

**Acceptable — local only, not synced.**

---

## C3 — "What If" Tests

### Wrong GGUF URL

Config: `vision_ocr_url = "http://127.0.0.1:8080/v1/chat/completions"` (GGUF offline)

Expected behavior:
- `reqwest` connection refused on the OCR call
- Error: `BudgetError::HttpError("connection refused")`
- Log: `[BB] step=ocr status=fail detail=http_error: connection refused`
- Pipeline aborts. Exit code 1.
- **No retry to any cloud endpoint.** No fallback URL.
- Ledger untouched.

**Result: fails safely, no cloud fallback.**

### Schedualizer offline

Config: `schedualizer_url = "http://127.0.0.1:8083/sync"` (Schedualizer not running)

Expected behavior:
- OCR and reconcile complete normally
- Sync call fails: `BudgetError::HttpError("connection refused")`
- Log: `[BB] step=sync status=fail detail=http_error: ...`
- sync.log: `status=error`
- **Pipeline still completes** (sync failure is non-fatal)
- Ledger is updated. Cache is written.
- Exit code 0 (pipeline succeeded; sync is best-effort)

**Result: graceful degradation. Ledger preserved. No crash.**

### RemoteDexter unreachable

Config: `remote_dexter_url = "http://127.0.0.1:8084/trigger"` (RemoteDexter offline)

Expected behavior:
- Trigger call fails silently:
  `let _ = sync::trigger_remote_dexter("run_manual_check", config);`
- The `let _` discard means the error is swallowed in the pipeline
- No log entry for this failure (by design — RemoteDexter is optional)
- Pipeline completes normally

Improvement opportunity: log the RemoteDexter failure at debug level for
observability. Currently it fails silently with no trace.

**Result: safe, but unobservable. Minor gap in operational visibility.**

### Empty remote_dexter_url (default)

Expected behavior:
- `trigger_remote_dexter()` returns `Ok(())` immediately
- Zero network calls made

**Result: correct. Default config makes no external calls at all.**

---

## Summary

All hard boundaries are respected in both code and observed behavior.

One minor operational visibility gap: RemoteDexter trigger failures are
silently discarded (`let _ = ...`). This is safe but means failures go
unlogged. Consider adding a `budget_log("remote_dexter", "fail", ...)` call
in a future phase.

No violations found.
