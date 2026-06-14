Regression Test Fixtures
========================

This folder pairs real screenshots with expected OCR output.

Layout:
  test-fixtures/
    screenshots/   -- input PNG or JPG files
    expected/      -- expected JSON output (one per screenshot)

Naming convention:
  screenshots/checking_1000.png
  expected/checking_1000.json

Expected JSON format:
{
  "account_name": "Checking",
  "balance": 1000.00,
  "transactions": [
    { "description": "Coffee", "amount": -4.50, "date": "2026-06-09" }
  ],
  "confidence": "high"
}

To run a manual regression check:
  budget-blaster --screenshot test-fixtures/screenshots/checking_1000.png

Compare the printed output against the corresponding expected JSON.
Automation: future tooling can diff the structured output against expected/*.json.
