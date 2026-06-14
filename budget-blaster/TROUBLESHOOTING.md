# Troubleshooting — Budget Blaster

Diagnosis guide for common problems.

---

## Problem: Pipeline exits with "ambiguous_data"

**Symptom:**
```
[BB] step=ocr status=fail detail=ambiguous_data: model returned malformed data after retry
Pipeline error: ambiguous_data: model returned malformed data after retry
```

**Causes and fixes:**

| Cause                              | Fix                                                      |
|------------------------------------|----------------------------------------------------------|
| Screenshot is blurry or partial    | Retake the screenshot — full page, full account name     |
| GGUF model is wrong version        | Use a vision-capable model (e.g., LLaVA, Qwen-VL)       |
| Model is not producing JSON        | Check GGUF server logs for context-length issues         |
| Screenshot format unsupported      | Use PNG or JPEG only                                     |
| Account name is truncated          | Scroll up so the full account name is visible            |

---

## Problem: "http_error: connection refused" at OCR step

**Symptom:**
```
[BB] step=ocr status=fail detail=http_error: error sending request: connection refused
```

**Cause:** The GGUF server is not running.

**Fix:** Start the GGUF server before running Budget Blaster:
```powershell
# Example for llama.cpp server
.\llama-server.exe -m model.gguf --port 8080
```
Then retry.

---

## Problem: "status=error" in sync.log every run

**Symptom:**
```
account=Checking delta=-50.00 alert=balance_change status=error
```

**Cause:** Schedualizer is offline or the sync URL is wrong.

**Fixes:**
1. Start the Schedualizer app if it should be running.
2. Check `config.json` → `endpoints.schedualizer_url` is correct.
3. If you don't need sync, this is safe to ignore — the pipeline still completes and the ledger is updated.

---

## Problem: Unexpected account entry in ledger

**Symptom:** `data/ledger.json` contains an account like `"Checki"` or `"SAVINGS ACCT"` that doesn't match your configured account name.

**Cause:** A partial or unusual screenshot created a shadow ledger entry.

**Fix:**
1. Open `data/ledger.json` in a text editor.
2. Delete the unexpected entry from the `"entries"` array.
3. Save the file.
4. Re-run with a clean, complete screenshot.

---

## Problem: "no enabled accounts in config" when using --run-all

**Symptom:**
```
[BB] step=orchestrator status=warn detail=no enabled accounts in config
```

**Cause:** Either the `accounts` array in `config.json` is empty, or all accounts have `"enabled": false`.

**Fix:** Add at least one account entry with `"enabled": true` to your `config.json`. See [INSTALL.md](INSTALL.md) for an example.

---

## Problem: --run-all skips an account with "no screenshot found"

**Symptom:**
```
[BB] step=orchestrator status=skip detail=Checking: no screenshot found
```

**Cause:** No image file in `screenshot_dir` starts with the account's `screenshot_prefix`.

**Fix:**
1. Check `config.json` → `paths.screenshot_dir` points to the right folder.
2. Check `config.json` → `accounts[].screenshot_prefix` matches the start of your screenshot filenames.
   - Example: prefix `"checking"` matches `checking_20260609.png`
   - It does NOT match `bank_checking.png` (prefix must be at the start)

---

## Problem: Dashboard shows "No accounts yet"

**Cause:** Budget Blaster server is running but no pipeline has been run yet, or the ledger is empty.

**Fix:** Run one pipeline cycle first:
```powershell
.\bin\budget-blaster.exe --config config\config.json --screenshot data\screenshots\latest.png
```
Then reload the dashboard at `http://127.0.0.1:8082/`.

---

## Problem: "Run Now" button in dashboard does nothing

**Cause:** The dashboard "Run Now" button POSTs to `/trigger`, which finds the latest screenshot in `screenshot_dir`. If no screenshot is present, it returns 404.

**Fix:** Ensure there is at least one `.png` or `.jpg` file in `screenshot_dir` with the right account prefix.

---

## Problem: Config error on startup

| Error                          | Cause                             | Fix                                    |
|--------------------------------|-----------------------------------|----------------------------------------|
| `vision_ocr_url is required`   | URL field is empty string         | Set to your GGUF URL                   |
| `ledger_path is required`      | Path field is empty string        | Set to `data/ledger.json`              |
| `cache_dir is required`        | Path field is empty string        | Set to `data/cache`                    |
| `Failed to load config: ...`   | File missing or bad JSON          | Check path; run --save-default-config  |
| `unrecognized flag: --foo`     | Unknown CLI flag                  | Run --help to see valid flags          |

---

## Checking the Audit Trail

To diagnose a specific day's run:
```powershell
Get-Content data\cache\sync.log
```

Each line is one pipeline run:
```
account=Checking delta=-50.00 alert=balance_change status=sent
```

If you see `status=error`, the sync push failed but the ledger was updated. If you see exit code 1, check stderr for the failing step.
