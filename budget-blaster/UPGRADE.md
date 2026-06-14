# Upgrade Guide — Budget Blaster

How to upgrade Budget Blaster when a new version is available.

---

## General Upgrade Steps

1. **Back up your data folder:**
   ```powershell
   Copy-Item -Recurse data data_backup_$(Get-Date -Format yyyyMMdd)
   ```

2. **Build the new binary:**
   ```powershell
   cargo build --release
   ```
   Or replace `bin\budget-blaster.exe` with the new pre-built binary.

3. **Test with your existing config:**
   ```powershell
   .\bin\budget-blaster.exe --config config\config.json --version
   ```

4. **Run a test pipeline:**
   ```powershell
   .\bin\budget-blaster.exe --config config\config.json --screenshot data\screenshots\latest.png
   ```

---

## Ledger Backwards Compatibility

The `data/ledger.json` format is versioned through serde `#[serde(default)]` on all
new fields. This means:

- Old ledger files (missing new fields) load cleanly — new fields get default values.
- You do not need to migrate or recreate `ledger.json` between versions.

**If you see unexpected behavior after upgrading:** inspect `data/ledger.json` and
compare the fields against the current `LedgerEntry` struct. Add any missing fields
with safe defaults and re-run.

---

## Config Backwards Compatibility

New config fields are added with `#[serde(default)]`. This means:

- Old `config.json` files (missing new fields) load cleanly.
- New fields get sane defaults (e.g., `sync_enabled: true`).

After a major upgrade, regenerate the default config to see all available fields:
```powershell
.\bin\budget-blaster.exe --save-default-config
```
Then merge your existing values into the new template.

---

## sync.log Compatibility

`sync.log` is append-only. New fields will appear in new log lines — old lines are
never modified. You can safely keep the same `sync.log` across upgrades.

---

## Phase-to-Phase Change Notes

### Phase 5 changes (current)

**New config fields:**
- `accounts[].sync_enabled` (default: `true`) — per-account sync toggle

**New CLI flag:**
- `--run-all` — process all enabled accounts in one invocation

**New ledger fields** (backwards-compat, serde default):
- `last_delta` — last balance change amount
- `last_alert` — last alert type string

**Sync payload:**
- `SyncPayload.note` — optional freeform note field (omitted if null)
- `SyncResponse.expected_balance` — Schedualizer can optionally return expected balance
- `SyncResponse.bills_due` — Schedualizer can optionally return bill reminders

**HTTP client:**
- `reqwest::blocking::Client` is now reused across calls via `OnceLock` (no user-visible change)

**Dashboard:**
- New columns: Delta, Alert
- Per-account transaction detail sections
- "Run Now" button per account
- Last 10 sync log lines shown (previously only last 1)
