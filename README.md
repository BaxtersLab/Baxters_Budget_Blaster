# Baxters Budget Blaster

A local Rust application that reads screenshots of bank/account-balance screens,
extracts structured financial data via a **local** GGUF vision model, reconciles it
against a local ledger, detects anomalies, and emits alerts to
[Baxters Schedule-izer](https://github.com/BaxtersLab/Baxters_Schedule-izer).

It never logs into any account, never initiates payments, never automates financial
actions, never calls remote APIs, and keeps no sensitive data beyond the current run's
working artifacts.

## How it works

```
screenshot ──▶ OCR (local GGUF vision model) ──▶ reconcile vs. ledger ──▶ emit alert
              :8080 /v1/chat/completions          (delta + anomaly)        :8083 Schedualizer
```

1. **Ingest** — load a screenshot (or accept a pushed receipt image).
2. **OCR** — send it to the vision endpoint and parse `{account_name, balance, transactions, confidence}`.
3. **Reconcile** — compare against the per-account ledger; compute the delta and alert type.
4. **Emit** — write the result to Schedule-izer and optionally trigger RemoteDexter.

Money is stored as **integer cents** end to end (exact; no floating-point drift), while
the JSON wire/ledger format stays decimal-dollars for compatibility.

## Requirements

The OCR endpoint **must** be backed by a multimodal GGUF model with an mmproj projector
(e.g. served by the gguf chatbox app on `:8080`) — a text-only model cannot read
screenshots. Verify with `--selftest` or `GET /health/ocr`.

## Crates

| Crate | Responsibility |
|---|---|
| `core` | Shared types (incl. the `Money` cents newtype), config, errors |
| `vision` | Screenshot ingest, OCR request/response, OCR self-test |
| `audio` | Audio-memo transcription request builder |
| `reasoning` | Reconciliation, anomaly detection, clustering (pure computation) |
| `sync` | HTTP server, ledger store, Schedualizer/RemoteDexter delivery, health |
| `ui` | CLI / orchestration binary |

## Building & running

```bash
cd budget-blaster
cargo build --release
cargo test                      # full workspace test suite

cargo run -- --save-default-config     # write a default config.json
cargo run -- --selftest                # check the OCR endpoint actually works
cargo run -- --screenshot path.png     # one-shot pipeline on one image
cargo run -- --run-all                 # run all enabled accounts
cargo run --                           # server mode (default)
```

### Server endpoints (default `127.0.0.1:8082`)

| Method / path | Purpose |
|---|---|
| `POST /reconcile` | Reconcile an `AccountBalance` JSON payload |
| `POST /receipt` | Accept a pushed receipt image, OCR + run the pipeline |
| `POST /trigger` | Find the latest screenshot and run the pipeline |
| `GET /` | Status dashboard (with a "Test OCR" button) |
| `GET /health` | Lightweight reachability + config status |
| `GET /health/ocr` | Deep OCR self-test (sends a test image; runs the model) |

Set `server.bind_addr = "0.0.0.0:8082"` in the config to let Schedule-izer push
receipts to it over the LAN (it binds to loopback by default).

## Hard boundaries

No account login · no payment initiation · no financial automation · no cloud APIs or
remote inference · no bank-API integrations.
