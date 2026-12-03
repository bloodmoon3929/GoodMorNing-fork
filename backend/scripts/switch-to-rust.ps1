# 한 번만 실행: Python API에서 Rust API로 운영을 옮깁니다.
# Python API 정지 -> 기존 DB(goodmorning) 백업 -> Rust 빌드 -> 새 DB(goodmorning_v2)와
# 권한 준비 -> 마이그레이션 -> 이전 연습(dry run) -> 이전 적용 -> 새 DB 백업 -> 켜기.
# 기존 DB는 지우지 않습니다. 비밀번호는 data/*.key에만 있고 화면에 나오지 않습니다.
# 사용: powershell -ExecutionPolicy Bypass -File backend\scripts\switch-to-rust.ps1
param([int]$Port = 8787, [switch]$Again)
$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}
. (Join-Path $PSScriptRoot 'rust-common.ps1')
$projectRoot = Get-ProjectRoot
Set-Location $projectRoot
$python = Join-Path $projectRoot '.venv\Scripts\python.exe'
$doneMarker = Join-Path $projectRoot 'data\rust-switch.done'

function Write-Step([string]$text) { Write-Host "== $text" -ForegroundColor Cyan }

if ((Test-Path -LiteralPath $doneMarker) -and -not $Again) {
  Write-Host '이미 Rust API로 전환했어요. 이후에는 GoodMorning-Server.cmd update 를 쓰세요.' -ForegroundColor Yellow
  exit 0
}
if (-not (Test-Path -LiteralPath $python)) { throw 'Python 환경(.venv)이 없어요. backend\scripts\setup.ps1 을 먼저 실행해 주세요.' }
if (-not (Test-Path -LiteralPath (Join-Path $projectRoot 'data\access.key'))) { throw 'data\access.key 가 없어요. 기존 서버 PC의 data 폴더에서 실행해 주세요.' }
if (-not (Test-DockerApi)) { Use-Cargo }
. (Join-Path $PSScriptRoot 'docker-path.ps1')
docker start goodmorning-postgres | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'goodmorning-postgres 컨테이너를 켜지 못했어요. Docker Desktop을 켜 주세요.' }
for ($i = 0; $i -lt 60; $i++) {
  docker exec goodmorning-postgres pg_isready -U goodmorning -d goodmorning -h 127.0.0.1 | Out-Null
  if ($LASTEXITCODE -eq 0) { break }
  Start-Sleep -Seconds 1
}

Write-Step '1/9 Python API·검색 정지'
& (Join-Path $PSScriptRoot 'stop.ps1') -ServerOnly

Write-Step '2/9 기존 DB(goodmorning) 백업·목록 확인'
$legacyBackup = Invoke-V2Database @('backup', '--database', 'goodmorning')
Write-Host "   $legacyBackup"

Write-Step '3/9 Rust API 빌드 (cargo build --release)'
Update-RustBinary -Force | Out-Null

Write-Step '4/9 새 DB(goodmorning_v2)와 실행 권한 준비'
Invoke-V2Database @('prepare') | Out-Host

Write-Step '5/9 마이그레이션과 권한 적용'
Invoke-RustApi -Role admin -Arguments @('migrate') | Out-Host
Invoke-V2Database @('grant') | Out-Host

$env:GOODMORNING_LEGACY_DATABASE_URL = Get-DatabaseUrl -Role legacy
try {
  Write-Step '6/9 이전 연습 (dry run, 아무것도 저장하지 않음)'
  Invoke-RustApi -Role admin -Arguments @('import-legacy') | Out-Host
  Write-Step '7/9 이전 적용 (--apply, 행 수가 모두 맞을 때만 저장)'
  Invoke-RustApi -Role admin -Arguments @('import-legacy', '--apply') | Out-Host
} finally {
  Remove-Item Env:GOODMORNING_LEGACY_DATABASE_URL -ErrorAction SilentlyContinue
}

Write-Step '8/9 새 DB 백업·목록 확인, 검색 컨테이너 다시 만들기'
$v2Backup = Invoke-V2Database @('backup')
Write-Host "   $v2Backup"
& $python (Join-Path $PSScriptRoot 'search_sandbox.py') build
if ($LASTEXITCODE -ne 0) { throw '검색 컨테이너를 다시 만들지 못했어요. backend\scripts\setup-search.ps1 을 확인해 주세요.' }
Set-Content -LiteralPath $doneMarker -Value (Get-Date -Format o)

Write-Step '9/9 Rust API·AI 워커·외부 연결 켜기'
& (Join-Path $PSScriptRoot 'control.ps1') -Action start -Port $Port
Write-Host '전환 완료. 기존 DB(goodmorning)와 백업 파일은 그대로 남겨 두었어요.' -ForegroundColor Green
