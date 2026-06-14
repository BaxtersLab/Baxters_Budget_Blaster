# Installation — Budget Blaster

Budget Blaster is a Windows-only, privacy-first financial snapshot tool.
It runs entirely locally. No internet connection required after initial build.

---

## Prerequisites

| Requirement       | Version  | Notes                                           |
|-------------------|----------|-------------------------------------------------|
| Rust toolchain    | 1.70+    | https://rustup.rs                               |
| GGUF model server | Any      | e.g. llama.cpp server, LM Studio, ollama        |
| Schedualizer      | Any      | Optional — only needed for sync                 |

---

## Build from Source

```powershell
git clone <repo>
cd budget-blaster
cargo build --release
```

The binary is produced at:
```
target\release\budget-blaster.exe
```

---

## Portable Layout (for distribution)

Copy these into a folder of your choice:

```
budget-blaster\
├── bin\
│   └── budget-blaster.exe      (from target\release\)
├── config\
│   └── config.json             (see below)
└── data\
    ├── screenshots\            (put your bank screenshots here)
    ├── cache\                  (auto-created, holds sync.log and cache files)
    └── ledger.json             (auto-created on first run)
```

---

## First-Time Setup

**1. Generate a default config:**
```powershell
.\bin\budget-blaster.exe --save-default-config
```
This writes `config.json` to the current directory. Move it to `config\`.

**2. Edit the config:**
- Set `endpoints.vision_ocr_url` to your GGUF server (e.g. `http://127.0.0.1:8080/v1/chat/completions`)
- Set `paths.screenshot_dir` to your screenshots folder
- Set `paths.ledger_path` to `data/ledger.json`
- Set `paths.cache_dir` to `data/cache`
- Configure your accounts in the `accounts` array (see example below)

**3. Run your first pipeline:**
```powershell
.\bin\budget-blaster.exe --config config\config.json --screenshot data\screenshots\checking_001.png
```

---

## Example config.json

```json
{
  "endpoints": {
    "vision_ocr_url": "http://127.0.0.1:8080/v1/chat/completions",
    "reconcile_url": "http://127.0.0.1:8082/reconcile",
    "schedualizer_url": "http://127.0.0.1:8083/sync",
    "remote_dexter_url": ""
  },
  "paths": {
    "ledger_path": "data/ledger.json",
    "cache_dir": "data/cache",
    "screenshot_dir": "data/screenshots"
  },
  "model": {
    "model_name": "local-model",
    "ocr_prompt": "Extract the account name, current balance, and any visible transactions from this screenshot. Return structured data."
  },
  "accounts": [
    {
      "name": "Checking",
      "screenshot_prefix": "checking",
      "enabled": true,
      "sync_enabled": true
    },
    {
      "name": "Savings",
      "screenshot_prefix": "savings",
      "enabled": true,
      "sync_enabled": true
    }
  ]
}
```

---

## Verify the Install

```powershell
.\bin\budget-blaster.exe --version
```
Should print: `budget-blaster 0.1.0`

```powershell
.\bin\budget-blaster.exe --help
```
Should print the full options list.

---

## Privacy

Budget Blaster makes no network calls outside `127.0.0.1` by default.
No data is sent to any external server. Your screenshots stay on your machine.
