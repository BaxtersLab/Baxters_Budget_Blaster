# Build Budget Blaster release binary and package as a portable ZIP.
# Run from the workspace root: .\build_release.ps1

param(
    [string]$OutputZip = "budget-blaster-windows-x64.zip"
)

$BinaryName = "budget-blaster"
$TargetBin  = "target\release\$BinaryName.exe"
$StageDir   = "dist"

Write-Host "Building release binary..." -ForegroundColor Cyan
cargo build --release
if ($LASTEXITCODE -ne 0) {
    Write-Host "cargo build --release failed." -ForegroundColor Red
    exit 1
}

if (-not (Test-Path $TargetBin)) {
    Write-Host "Binary not found at $TargetBin" -ForegroundColor Red
    exit 1
}

# Clean and recreate staging dir
Remove-Item -Recurse -Force $StageDir -ErrorAction SilentlyContinue
New-Item -ItemType Directory $StageDir | Out-Null

# Copy binary
Copy-Item $TargetBin "$StageDir\"
Write-Host "Copied binary -> $StageDir\$BinaryName.exe" -ForegroundColor Gray

# Generate default config
$ConfigDest = "$StageDir\config.json"
if (-not (Test-Path $ConfigDest)) {
    Push-Location $StageDir
    & ".\$BinaryName.exe" --save-default-config 2>$null
    Pop-Location
    if (Test-Path "$StageDir\config.json") {
        Write-Host "Generated default config.json" -ForegroundColor Gray
    }
}

# Write usage README
@"
Budget Blaster $((& "$StageDir\$BinaryName.exe" --version 2>$null))
====================================
Local Windows finance reconciliation tool.

USAGE
  budget-blaster.exe                       Start server on 127.0.0.1:8082
  budget-blaster.exe --screenshot <path>   One-shot pipeline on a screenshot
  budget-blaster.exe --save-default-config Write default config.json
  budget-blaster.exe --trigger <name>      Send trigger to RemoteDexter
  budget-blaster.exe --version             Show version
  budget-blaster.exe --help                Show all options

SERVER ENDPOINTS (http://127.0.0.1:8082)
  POST /reconcile   Send AccountBalance JSON to reconcile
  POST /trigger     Trigger pipeline from latest screenshot
  GET  /            Status dashboard

CONFIGURATION
  Edit config.json before first run.
  Key settings:
    endpoints.vision_ocr_url     Local GGUF server (default: 127.0.0.1:8080)
    endpoints.schedualizer_url   Schedualizer sync (default: 127.0.0.1:8083)
    paths.screenshot_dir         Where to look for screenshots
    accounts                     List of account name + screenshot_prefix pairs
"@ | Out-File -Encoding utf8 "$StageDir\README.txt"

Write-Host "Wrote README.txt" -ForegroundColor Gray

# Package ZIP
Compress-Archive -Path "$StageDir\*" -DestinationPath $OutputZip -Force
Write-Host ""
Write-Host "Done: $OutputZip" -ForegroundColor Green
Write-Host "Contents:"
Get-ChildItem $StageDir | ForEach-Object { Write-Host "  $_" -ForegroundColor Gray }
