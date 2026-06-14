# Daily Use — Phase 4 Track D

How to use Budget Blaster as a daily financial tracking tool.

---

## Daily Workflow

1. Take a screenshot of your bank account (full page, account name visible).
2. Run:
   ```
   budget-blaster --screenshot C:\path\to\today_screenshot.png
   ```
3. Read the stdout summary line.
4. Done.

The whole thing takes under 10 seconds if the GGUF server is already running.

---

## What to Look At Each Day

### Stdout — the one-line summary
```
Account: Checking | Balance: $2064.50 | Delta: -$35.50 | Alert: BalanceChange
Transactions: 3 items
```

- **Balance** — what the bank reports right now
- **Delta** — how much the balance changed since last run (`+` is gain, `-` is spend)
- **Alert** — what triggered this run's status (see below)
- **Transactions** — count of transactions visible in the screenshot

### Alert meanings

| Alert             | Meaning                                        | Sync behavior       |
|-------------------|------------------------------------------------|---------------------|
| `BalanceChange`   | Balance moved — spending or deposit occurred   | Sent to Schedualizer|
| `NewTransactions` | Balance same, but new transactions appeared    | Sent to Schedualizer|
| `NoChange`        | Nothing changed since last run                 | Skipped (no sync)   |

### sync.log — the audit trail
Located at `data/cache/sync.log`. One line per run:
```
account=Checking delta=-35.50 alert=balance_change status=sent
account=Checking delta=+0.00 alert=new_transactions status=sent
account=Checking delta=+0.00 alert=no_change status=skipped
```
This is your compact daily history. You can see at a glance what happened each day.

---

## Multi-Day Dry Run Results

Simulated 4 consecutive daily runs:

| Day | Scenario         | Delta     | Alert             | Sync    |
|-----|------------------|-----------|-------------------|---------|
| 1   | First run        | +$0.00    | no_change         | skipped |
| 2   | Small spending   | -$35.50   | balance_change    | sent    |
| 3   | Statement posted | +$0.00    | new_transactions  | sent    |
| 4   | Quiet day        | +$0.00    | no_change         | skipped |

**Observations:**
- No log growth beyond 1 line/day. Stable.
- No weird state accumulation. Each run reads ledger, writes ledger, appends log.
- No-change runs are cheap — no HTTP calls, just a log line.
- The ledger file stays at 1 entry for a single account. Size is negligible.

---

## Interpreting "Something Went Wrong"

### "Pipeline error: ambiguous_data: ..."
The GGUF model couldn't read the screenshot. Both OCR attempts failed.
- Check the screenshot is clear and the full account name is visible.
- Restart the GGUF server if it's misbehaving.
- No data was written — safe to retry.

### "Pipeline error: http_error: connection refused" (at OCR step)
The GGUF server is not running. Start it before running Budget Blaster.

### `status=error` in sync.log
Schedualizer was offline when sync was attempted.
- Pipeline still completed — ledger is updated.
- The data was not sent to Schedualizer. You may want to resend manually.

### Unexpected account in ledger
Open `data/ledger.json`. If you see a shadow entry (e.g., `"Checki"` instead of
`"Checking"`), delete that entry and re-run with a complete screenshot.

### sync.log keeps showing `status=skipped`
Either nothing really changed (correct behavior), or the OCR is returning a stale
cached result. Verify your screenshot is fresh and different from the prior run.

---

## Maintenance

| Task                        | How often   | Command                                     |
|-----------------------------|-------------|---------------------------------------------|
| Run screenshot pipeline     | Daily       | `budget-blaster --screenshot <path>`        |
| Check audit log             | Weekly      | Read `data/cache/sync.log`                  |
| Inspect ledger              | Monthly     | Read `data/ledger.json`                     |
| Verify GGUF server is up    | As needed   | Check process or hit `http://127.0.0.1:8080`|
| Save/update config          | As needed   | `budget-blaster --save-default-config`      |

The sync.log grows by one line per day. After a year (~365 lines) it remains small
(under 20 KB). No rotation needed for normal use. If you want to archive it, just
rename the file — a new one will be created on the next run.

---

## Known Limits

- One account per pipeline run. To track multiple accounts, run multiple times
  with different screenshots (the ledger supports multiple account entries).
- OCR quality depends on the GGUF model and screenshot clarity. Take clean,
  full-page screenshots with the account name fully visible.
- The system never writes to your bank, initiates payments, or contacts any
  external service. It is read-only against your screenshots.
