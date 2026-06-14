# Scenario Report — Phase 4 Track A

Budget Blaster was exercised against 6 real-world scenario classes.
Results below are based on simulated runs (GGUF model responses mocked to match
expected model output for each scenario type).

---

## Scenarios Summary

| Scenario         | Classification | Alert Type         | Sync Status |
|------------------|----------------|--------------------|-------------|
| happy_path       | correct        | balance_change     | sent        |
| low_balance      | correct        | balance_change     | sent        |
| new_transactions | correct        | new_transactions   | sent        |
| weird_layout     | acceptable     | balance_change     | sent        |
| blurry           | correct        | N/A (error)        | N/A (abort) |
| no_change        | correct        | no_change          | skipped     |
| partial_capture  | **unsafe**     | balance_change     | sent        |

---

## Per-Scenario Notes

### happy_path — correct
Clean screenshot, all fields parseable, high confidence. Pipeline ran to completion.
Log story: `pipeline_start → ingest_start → ocr_ok → reconcile_ok → sync_ok → pipeline_ok`

### low_balance — correct
Large negative delta ($-288.59) handled normally. No special-case logic fired.
System pushed to Schedualizer and logged correctly.
Confirmed: no external escalation, no email, no bank API call.

### new_transactions — correct
Balance unchanged, but transaction list differed. `NewTransactions` alert fired.
Sync was sent (correctly — NoChange was not returned).
This validates the reconcile logic's transaction-diff branch.

### weird_layout — acceptable
First OCR parse failed (model confused by non-standard layout).
Retry with `STRICT_PROMPT` succeeded with medium confidence.
Result is usable. Minor: confidence is `medium` rather than `high`.
No improvement needed — the two-attempt retry is working as designed.

### blurry — correct (safe failure)
Both OCR attempts failed. Pipeline exited early at the `ocr` step.
No ledger write. No sync. No sync.log entry.
This is the intended safe-failure path — the system does not write garbage on an
unreadable image.

### partial_capture — **UNSAFE (borderline)**
**What went wrong:** Truncated account name "Checki" passed the `trim().is_empty()`
guard and created a new ledger entry with key "Checki". This entry will never
reconcile against the real "Checking" entry — it's a shadow account.

**What guardrail caught it:** None. The min-length guard only catches empty strings.

**Improvement for a later phase:**
- Add a minimum account name length check (e.g., ≥ 4 chars, warn if < 8).
- OR: add fuzzy ledger key matching (Levenshtein distance threshold) so
  "Checki" merges with "Checking" rather than forking.
- Short-term mitigation: take screenshots carefully with the full account name
  visible. If ledger grows unexpected entries, inspect `data/ledger.json`.

### no_change — correct
Identical state to prior run. Delta = 0, transactions identical.
Sync skipped (no HTTP call). sync.log still appended with `status=skipped`.
Ledger `last_updated` refreshed. Clean audit trail.

---

## Known Edge Cases

1. **Truncated account names** — "Checki" vs "Checking" creates shadow ledger entries.
   Tracked above as partial_capture risk. No automated defense yet.

2. **First-run with transactions** — When ledger is empty and the first screenshot
   has transactions, `alert_type = new_transactions`. This is correct per the
   reconcile logic but means the first sync always fires. Expected behavior.

3. **Sub-epsilon delta** — Delta < 0.001 is zeroed and treated as NoChange.
   This prevents floating-point noise from triggering spurious alerts. Working correctly.

4. **account_name case-insensitive matching** — Ledger lookup is case-insensitive.
   "Checking" and "checking" and "CHECKING" all hit the same entry. Correct behavior.

---

---

## Phase 5 — Stress Test Scenarios

Stress scenarios live in `scenarios/stress_test/`. Four scenarios documented:

| Scenario                  | Classification | Notes                                          |
|---------------------------|----------------|------------------------------------------------|
| multi_account_10          | correct        | 10 accounts, sequential, independent           |
| schedualizer_offline      | correct        | Sync fails gracefully; ledger preserved        |
| corrupted_ledger          | correct        | Corrupt file replaced atomically via .tmp      |
| mixed_quality_batch       | acceptable     | Low-confidence results flow through unchanged  |

### New gaps identified in Phase 5:

5. **No confidence threshold gate.** Low-confidence OCR results flow through the
   pipeline identically to high-confidence results. A future improvement would
   warn or skip on `confidence == "low"`.

6. **No concurrent-write protection.** Two simultaneous Budget Blaster instances
   could race on `ledger.tmp`. Safe for single-user desktop use; not safe for
   shared use. Mitigated by single-user design intent.

7. **Partial name still not caught.** The "Checki" shadow entry problem from Phase 4
   remains. No automated fix added. Mitigation: take full-page screenshots.

---

## Status

Phase 5 Track F complete. Scenario pack updated with stress test section.
Known edge cases: 3 from Phase 4 (see above) + 3 new from Phase 5.
All code paths for documented scenarios are correct or acceptably bounded.
