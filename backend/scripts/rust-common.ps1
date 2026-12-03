# Shared helpers for the Rust API on the Windows server PC (dot-source this file).
# Database URLs are built from the ignored data/*.key files and never printed.
$script:GoodMorningScripts = $PSScriptRoot
$script:GoodMorningRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
$script:ApiProject = Join-Path $script:GoodMorningRoot 'backend\api'
$script:ApiExe = Join-Path $script:ApiProject 'target\release\goodmorning-api.exe'

function Get-ProjectRoot { return $script:GoodMorningRoot }

function Get-ApiExe { return $script:ApiExe }

function Test-DockerApi {
  $marker = Join-Path $script:GoodMorningRoot 'data\api-runtime.txt'
  return (Test-Path -LiteralPath $marker) -and ((Get-Content -LiteralPath $marker -Raw).Trim() -eq 'docker')
}

function Invoke-DockerApi([string[]]$Arguments) {
  & (Join-Path $script:GoodMorningRoot '.venv\Scripts\python.exe') (Join-Path $script:GoodMorningScripts 'docker_api.py') @Arguments
  if ($LASTEXITCODE -ne 0) { throw 'Docker API operation failed.' }
}

function Use-Cargo {
  $cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
  if ((Test-Path -LiteralPath $cargoBin) -and -not ($env:PATH -split ';' -contains $cargoBin)) { $env:PATH = "$cargoBin;$env:PATH" }
  if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Rust (cargo) is not installed. Install it from https://rustup.rs and retry.' }
}

# True when the release binary is missing or older than any Rust source.
function Test-RustBinaryStale {
  if (-not (Test-Path -LiteralPath $script:ApiExe)) { return $true }
  $built = (Get-Item -LiteralPath $script:ApiExe).LastWriteTimeUtc
  $sources = @(Get-ChildItem -LiteralPath (Join-Path $script:ApiProject 'src') -Recurse -File)
  $sources += Get-Item -LiteralPath (Join-Path $script:ApiProject 'Cargo.toml'), (Join-Path $script:ApiProject 'Cargo.lock')
  return [bool]($sources | Where-Object { $_.LastWriteTimeUtc -gt $built } | Select-Object -First 1)
}

# Builds backend/api in release mode when needed (or always with -Force); returns the exe path.
function Update-RustBinary([switch]$Force) {
  if (Test-DockerApi) {
    Invoke-DockerApi @('build') | Out-Host
    return 'docker'
  }
  if ($Force -or (Test-RustBinaryStale)) {
    Use-Cargo
    Push-Location $script:ApiProject
    try {
      & cargo build --release --locked | Out-Host
      if ($LASTEXITCODE -ne 0) { throw 'cargo build --release failed.' }
    } finally { Pop-Location }
  }
  return $script:ApiExe
}

function Read-KeyFile([string]$name) {
  $path = Join-Path $script:GoodMorningRoot "data\$name"
  if (-not (Test-Path -LiteralPath $path)) { throw "data\$name is missing. Run backend\scripts\switch-to-rust.ps1 (or setup-postgres.ps1) first." }
  return (Get-Content -LiteralPath $path -Raw).Trim()
}

# api: Rust API and AI worker role on goodmorning_v2; admin: owner of goodmorning_v2
# (migrate, import); legacy: owner of the old Python database goodmorning.
function Get-DatabaseUrl([ValidateSet('api', 'admin', 'legacy')][string]$Role) {
  $port = if ($env:GOODMORNING_DATABASE_PORT) { $env:GOODMORNING_DATABASE_PORT } else { '55432' }
  switch ($Role) {
    'api' { $user = 'goodmorning_v2_api'; $key = 'postgres-v2-api.key'; $database = 'goodmorning_v2' }
    'admin' { $user = 'goodmorning'; $key = 'postgres.key'; $database = 'goodmorning_v2' }
    'legacy' { $user = 'goodmorning'; $key = 'postgres.key'; $database = 'goodmorning' }
  }
  $password = [Uri]::EscapeDataString((Read-KeyFile $key))
  return "postgres://${user}:$password@127.0.0.1:$port/$database"
}

# Runs goodmorning-api with the given database role; the URL only lives in
# this process's environment while the command runs.
function Invoke-RustApi([ValidateSet('api', 'admin')][string]$Role, [string[]]$Arguments) {
  if (Test-DockerApi) {
    if ($Role -ne 'admin') { throw 'Use start.ps1 for the Docker API runtime.' }
    Invoke-DockerApi $Arguments
    return
  }
  $env:GOODMORNING_V2_DATABASE_URL = Get-DatabaseUrl -Role $Role
  $env:GOODMORNING_DATA = Join-Path $script:GoodMorningRoot 'data'
  Push-Location $script:GoodMorningRoot
  try {
    & $script:ApiExe @Arguments
    if ($LASTEXITCODE -ne 0) { throw "goodmorning-api $($Arguments[0]) failed." }
  } finally {
    Pop-Location
    Remove-Item Env:GOODMORNING_V2_DATABASE_URL -ErrorAction SilentlyContinue
  }
}

function Invoke-V2Database([string[]]$Arguments) {
  $python = Join-Path $script:GoodMorningRoot '.venv\Scripts\python.exe'
  $output = & $python (Join-Path $script:GoodMorningScripts 'v2_database.py') @Arguments
  if ($LASTEXITCODE -ne 0) { throw "v2 database step failed: $output" }
  return $output
}
