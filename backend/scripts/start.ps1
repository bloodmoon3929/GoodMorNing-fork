param([int]$Port = 8787, [switch]$Foreground)
# Starts PostgreSQL (Docker), the isolated search sandbox, the Rust API
# (backend/api/target/release/goodmorning-api.exe, rebuilt when its sources
# are newer) on 127.0.0.1:$Port and the Python AI worker (server.ml_worker).
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'rust-common.ps1')
$projectRoot = Get-ProjectRoot
Set-Location $projectRoot
$pythonPath = Join-Path $projectRoot '.venv\Scripts\python.exe'
if (-not (Test-Path -LiteralPath $pythonPath)) { throw 'Python environment missing.' }
$logsPath = Join-Path $projectRoot 'logs'
New-Item -ItemType Directory -Path $logsPath -Force | Out-Null
. (Join-Path $PSScriptRoot 'docker-path.ps1')
docker start goodmorning-postgres | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'PostgreSQL is not available. Start Docker Desktop, then run backend\scripts\setup-postgres.ps1.' }
& (Join-Path $PSScriptRoot 'start-search.ps1')
$apiExe = Update-RustBinary

$running = $null
try { $running = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/health" -TimeoutSec 2 } catch { $running = $null }
if ($running) {
  if ($running.engine -eq 'goodmorning-rust-v2') { Write-Output "Already running: http://127.0.0.1:$Port"; exit 0 }
  throw "Port $Port is occupied by another service."
}

function Test-OwnedProcess([string]$name, [string]$marker) {
  $pidPath = Join-Path $logsPath "$name.pid"
  if (-not (Test-Path -LiteralPath $pidPath)) { return $false }
  $process = Get-CimInstance Win32_Process -Filter "ProcessId=$([int](Get-Content -LiteralPath $pidPath))"
  return [bool]($process -and $process.CommandLine.Contains($marker))
}

$env:GOODMORNING_V2_DATABASE_URL = Get-DatabaseUrl -Role api
$env:GOODMORNING_V2_LISTEN = "127.0.0.1:$Port"
$env:GOODMORNING_DATA = Join-Path $projectRoot 'data'
try {
  if (-not (Test-OwnedProcess 'worker' 'server.ml_worker')) {
    $worker = Start-Process -FilePath $pythonPath -ArgumentList @('-m', 'server.ml_worker') -WorkingDirectory (Join-Path $projectRoot 'backend') -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $logsPath 'worker.out.log') -RedirectStandardError (Join-Path $logsPath 'worker.err.log')
    $worker.Id | Set-Content -LiteralPath (Join-Path $logsPath 'worker.pid')
    Write-Output "AI worker PID: $($worker.Id)"
  }
  if ($Foreground -and -not (Test-DockerApi)) {
    & $apiExe
    exit $LASTEXITCODE
  }
  if (Test-DockerApi) {
    Invoke-DockerApi @('start', '--port', [string]$Port)
  } else {
    $serverProcess = Start-Process -FilePath $apiExe -WorkingDirectory $projectRoot -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $logsPath 'server.out.log') -RedirectStandardError (Join-Path $logsPath 'server.err.log')
    $serverProcess.Id | Set-Content -LiteralPath (Join-Path $logsPath 'server.pid')
  }
} finally {
  # Child processes keep their copy; the URL does not stay in this shell.
  Remove-Item Env:GOODMORNING_V2_DATABASE_URL -ErrorAction SilentlyContinue
}
if (-not (Test-DockerApi)) { Write-Output "Server PID: $($serverProcess.Id)" }
Write-Output "http://127.0.0.1:$Port"
