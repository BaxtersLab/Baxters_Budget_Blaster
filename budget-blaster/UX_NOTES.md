# UX Notes — Phase 4 Track B

How to run Budget Blaster, what each flag does, and how to interpret output.

---

## CLI Reference

```
budget-blaster [OPTIONS]
```

| Flag                    | What it does                                                       |
|-------------------------|--------------------------------------------------------------------|
| `--screenshot <path>`   | One-shot: OCR the image, reconcile, sync, write sync.log, exit     |
| `--config <path>`       | Load config from a JSON file instead of built-in defaults          |
| `--save-default-config` | Write a populated `config.json` to disk and exit (safe to repeat)  |
| `--trigger <name>`      | Send a named trigger command to RemoteDexter (e.g. `run_manual_check`) |
| `--version` / `-v`      | Print version string and exit                                      |
| `--help` / `-h`         | Print this reference and exit                                      |
| *(no flags)*            | Server mode: listen on `127.0.0.1:8082`                            |

---

## Server Mode Endpoints

When started with no flags, Budget Blaster listens on `127.0.0.1:8082`.

| Method | Path         | What it does                                            |
|--------|--------------|---------------------------------------------------------|
| POST   | `/reconcile` | Accept `AccountBalance` JSON, reconcile, sync           |
| POST   | `/trigger`   | Find latest screenshot, run full pipeline               |
| GET    | `/`          | Status dashboard (HTML) showing accounts + last sync    |

---

## Common Workflows

### Daily one-shot (most common usage)

```
budget-blaster --screenshot path\to\screenshot.png
```

Expected stderr (success):
```
[BB] step=pipeline status=start
[BB] step=ingest status=start
[BB] step=ocr status=start
[BB] step=ocr status=ok
[BB] step=reconcile status=start
[BB] step=reconcile status=ok
[BB] step=sync status=start
[BB] step=sync status=ok
[BB] step=pipeline status=ok
```

Expected stdout (success):
```
Account: Checking | Balance: $1842.37 | Delta: -$128.13 | Alert: BalanceChange
Transactions: 3 items
```

### First-time setup

```
budget-blaster --save-default-config
```

This writes `config.json` to the current directory. Edit it to point at your GGUF
server, set your Schedualizer URL, and configure your account prefix.

### Using a custom config

```
budget-blaster --config C:\path\to\my\config.json --screenshot screenshot.png
```

### Starting server mode (for Schedualizer integration)

```
budget-blaster
```

Server runs until killed. Dashboard at `http://127.0.0.1:8082/`.

---

## Log Readability

Budget Blaster writes structured log lines to **stderr** in the format:
```
[BB] step=<step> status=<status> [detail=<detail>]
```

### Success run story
```
[BB] step=pipeline status=start
[BB] step=ingest status=start
[BB] step=ocr status=start
[BB] step=ocr status=ok
[BB] step=reconcile status=start
[BB] step=reconcile status=ok
[BB] step=sync status=start
[BB] step=sync status=ok
[BB] step=pipeline status=ok
```

### OCR failure story
```
[BB] step=pipeline status=start
[BB] step=ingest status=start
[BB] step=ocr status=start
[BB] step=ocr status=fail detail=ambiguous_data: model returned malformed data after retry
[BB] step=pipeline status=fail detail=ambiguous_data: model returned malformed data after retry
```
Followed by `Pipeline error: ...` on stderr and process exit code 1.

### Sync failure story (non-fatal)
```
...
[BB] step=sync status=start
[BB] step=sync status=fail detail=http_error: ...
[BB] step=pipeline status=ok
```
Sync failures are logged but do not abort the pipeline. The sync.log entry will show
`status=error`. The ledger is still updated.

---

## Sync Log (data/cache/sync.log)

Each pipeline run appends one line:
```
account=Checking delta=+0.00 alert=no_change status=skipped
```

Fields:
- `account` — sanitized account name (special chars replaced with `_`)
- `delta` — signed delta with 2 decimal places (`+0.00` or `-128.13`)
- `alert` — `balance_change`, `new_transactions`, or `no_change`
- `status` — `sent`, `skipped`, or `error`

**`skipped`** means no sync was needed (NoChange). The run still happened cleanly.
**`error`** means the Schedualizer push failed. Investigate connectivity.

---

## Config Validation Errors

| Error message                  | Cause                                | Fix                              |
|--------------------------------|--------------------------------------|----------------------------------|
| `vision_ocr_url is required`   | `endpoints.vision_ocr_url` is empty  | Set to your GGUF server URL      |
| `ledger_path is required`      | `paths.ledger_path` is empty         | Set to e.g. `data/ledger.json`   |
| `cache_dir is required`        | `paths.cache_dir` is empty           | Set to e.g. `data/cache`         |
| `unrecognized flag: --foo`     | Unknown CLI flag passed              | Check `--help`                   |
| `Failed to load config: ...`   | Config file missing or invalid JSON  | Check path and JSON syntax       |

---

## How to Know if Something Is Wrong

- **Exit code 1** — pipeline failed. Check stderr for the failing step.
- **`status=error` in sync.log** — Schedualizer unreachable. Sync was skipped.
- **`status=skipped` every day** — Either NoChange is genuine, or OCR is returning
  the same stale result. Verify the screenshot is actually fresh.
- **Unexpected new account in ledger** — A partial screenshot may have created a
  shadow entry. Inspect `data/ledger.json` and remove the bad entry manually.
- **GGUF server offline** — OCR step fails with `http_error: ...`. Start the GGUF
  server before running Budget Blaster.
