# GoodMorning 서버 관리 (Windows)
# 더블클릭: 저장소 루트의 GoodMorning-Server.cmd (이 파일은 backend/scripts)
# 명령으로: powershell -ExecutionPolicy Bypass -File backend\scripts\control.ps1 [status|start|stop|restart|update|backup|export-studies|logs|link|autostart-on|autostart-off]
param([string]$Action = 'menu', [int]$Port = 8787)
$ErrorActionPreference = 'Stop'
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}
$projectRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
Set-Location $projectRoot
$python = Join-Path $projectRoot '.venv\Scripts\python.exe'
$logs = Join-Path $projectRoot 'logs'
$pagesUrl = 'https://niraaah.github.io/GoodMorNing/'
$taskName = 'GoodMorning Server'
. (Join-Path $PSScriptRoot 'rust-common.ps1')

function Say([string]$text, [string]$color = 'Gray') { Write-Host $text -ForegroundColor $color }
function Ok([string]$text) { Say "  [OK] $text" 'Green' }
function Bad([string]$text) { Say "  [--] $text" 'Yellow' }

function Use-Docker {
  try { . (Join-Path $PSScriptRoot 'docker-path.ps1'); return $true } catch { return $false }
}

function Get-TunnelUrl {
  $pidPath = Join-Path $logs 'tunnel.pid'
  $errPath = Join-Path $logs 'tunnel.err.log'
  if (-not (Test-Path -LiteralPath $pidPath)) { return $null }
  $id = [int](Get-Content -LiteralPath $pidPath)
  if (-not (Get-Process -Id $id -ErrorAction SilentlyContinue)) { return $null }
  $log = Get-Content -LiteralPath $errPath -Raw -ErrorAction SilentlyContinue
  $found = [regex]::Matches([string]$log, 'https://[a-z0-9-]+\.trycloudflare\.com')
  if ($found.Count -eq 0) { return 'starting' }
  return $found[$found.Count - 1].Value
}

function Get-Status {
  $status = [ordered]@{ Docker = $false; Database = $false; Api = $false; Engine = ''; Worker = $false; Tunnel = $null; Pages = $null }
  if (Use-Docker) {
    docker version --format '{{.Server.Version}}' 2>$null | Out-Null
    $status.Docker = ($LASTEXITCODE -eq 0)
    if ($status.Docker) {
      $running = docker inspect -f '{{.State.Running}}' goodmorning-postgres 2>$null
      $status.Database = ($running -eq 'true')
    }
  }
  try {
    $health = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/health" -TimeoutSec 3
    $status.Api = $true
    $status.Engine = [string]$health.engine
    $status.Worker = ($health.worker_ready -eq $true)
  } catch {}
  $status.Tunnel = Get-TunnelUrl
  try {
    $config = Invoke-RestMethod -Uri ($pagesUrl + 'runtime-config.json?v=' + [DateTime]::UtcNow.Ticks) -TimeoutSec 8
    $status.Pages = [string]$config.apiBase
  } catch {}
  return $status
}

function Show-Status {
  $s = Get-Status
  Say ''
  Say '  굿모닝 서버 상태' 'Cyan'
  if ($s.Docker) { Ok 'Docker Desktop 실행 중' } else { Bad 'Docker Desktop 꺼짐' }
  if ($s.Database) { Ok 'DB(PostgreSQL) 실행 중' } else { Bad 'DB 꺼짐' }
  if ($s.Api) { Ok "API(Rust) 실행 중 (http://127.0.0.1:$Port, 엔진 $($s.Engine))" } else { Bad 'API(Rust) 꺼짐' }
  if ($s.Worker) { Ok 'AI 워커(Python) 준비됨' } elseif ($s.Api) { Bad 'AI 워커(Python) 응답 없음 - 스티커 만들기가 멈춰 있어요' } else { Bad 'AI 워커(Python) 꺼짐' }
  if ($s.Tunnel -and $s.Tunnel -ne 'starting') { Ok "외부 연결(터널) $($s.Tunnel)" }
  elseif ($s.Tunnel -eq 'starting') { Bad '외부 연결(터널) 주소 받는 중' }
  else { Bad '외부 연결(터널) 꺼짐 - Pages에서 서버에 접속할 수 없어요' }
  if ($s.Pages) {
    if ($s.Tunnel -and $s.Pages -eq $s.Tunnel) { Ok 'Pages가 이 서버 주소를 쓰는 중' }
    else { Bad "Pages가 다른 주소를 가리켜요: $($s.Pages)  ->  [7] 주소 다시 연결" }
  } else { Bad 'Pages 연결 설정을 읽지 못했어요' }
  $branch = git rev-parse --abbrev-ref HEAD 2>$null
  $commit = git log -1 --format='%h %s' 2>$null
  Say "  코드: $branch / $commit" 'DarkGray'
  return $s
}

function Wait-Docker {
  if (-not (Use-Docker)) { throw 'Docker Desktop이 설치되어 있지 않아요.' }
  docker version --format '{{.Server.Version}}' 2>$null | Out-Null
  if ($LASTEXITCODE -eq 0) { return }
  $desktop = @(
    (Join-Path $env:ProgramFiles 'Docker\Docker\Docker Desktop.exe'),
    (Join-Path $env:LOCALAPPDATA 'Programs\DockerDesktop\Docker Desktop.exe')
  ) | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
  if (-not $desktop) { throw 'Docker Desktop 실행 파일을 찾지 못했어요. 직접 켜 주세요.' }
  Say '  Docker Desktop을 켜는 중이에요(최대 2분)...'
  Start-Process -FilePath $desktop | Out-Null
  for ($i = 0; $i -lt 60; $i++) {
    Start-Sleep -Seconds 2
    docker version --format '{{.Server.Version}}' 2>$null | Out-Null
    if ($LASTEXITCODE -eq 0) { return }
  }
  throw 'Docker Desktop이 준비되지 않았어요.'
}

function Wait-Api {
  for ($i = 0; $i -lt 90; $i++) {
    try {
      $health = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/api/health" -TimeoutSec 2
      if ($health.engine) { return $true }
    } catch {}
    Start-Sleep -Seconds 2
  }
  return $false
}

function Start-Tunnel {
  if (Get-TunnelUrl) { Ok '외부 연결은 이미 켜져 있어요.'; return }
  try {
    & (Join-Path $PSScriptRoot 'tunnel.ps1') -Port $Port
  } catch {
    Bad "외부 연결 또는 Pages 주소 갱신 실패: $($_.Exception.Message)"
    Say '  Pages 주소 갱신은 niraaah/GoodMorNing 저장소의 Actions 변수 권한이 필요해요(gh auth login).' 'DarkGray'
  }
}

function Start-All {
  if (-not (Test-Path -LiteralPath $python)) { throw 'Python 환경(.venv)이 없어요. 처음 한 번 backend\scripts\setup.ps1 을 실행해 주세요.' }
  Wait-Docker
  Say '  DB·검색·API(Rust)·AI 워커를 켜는 중... (코드가 바뀌었으면 Rust 빌드부터 해요)'
  & (Join-Path $PSScriptRoot 'start.ps1') -Port $Port
  if (-not (Wait-Api)) { throw "API가 응답하지 않아요. [6] 로그를 확인해 주세요." }
  Ok 'API 준비됨'
  Start-Tunnel
}

function Stop-All([switch]$KeepTunnel) {
  if ($KeepTunnel) { & (Join-Path $PSScriptRoot 'stop.ps1') -ServerOnly }
  else { & (Join-Path $PSScriptRoot 'stop.ps1') }
  Ok '정지했어요. (DB 컨테이너는 데이터 보존을 위해 계속 켜 둡니다)'
}

function Restart-Api {
  # The tunnel keeps pointing at the same port, so its address (and Pages) stay valid.
  Stop-All -KeepTunnel
  & (Join-Path $PSScriptRoot 'start.ps1') -Port $Port
  if (Wait-Api) { Ok 'API를 다시 켰어요.' } else { throw 'API가 응답하지 않아요. [6] 로그를 확인해 주세요.' }
  if (-not (Get-TunnelUrl)) { Start-Tunnel }
}

function Update-Server {
  $dirty = git status --porcelain --untracked-files=no
  if ($dirty) { throw "이 PC에서 고친 파일이 있어 업데이트를 멈췄어요:`n$dirty" }
  Say '  최신 코드를 받는 중...'
  git fetch --quiet
  if ($LASTEXITCODE -ne 0) { throw 'git fetch 실패' }
  $behind = git rev-list --count 'HEAD..@{u}'
  if ($LASTEXITCODE -ne 0) { throw '현재 브랜치에 연결된 원격 브랜치가 없어요.' }
  if ([int]$behind -eq 0) { Ok '이미 최신이에요.'; return }
  git pull --ff-only --quiet
  if ($LASTEXITCODE -ne 0) { throw 'git pull 실패 (자동 병합 불가). 직접 확인해 주세요.' }
  Ok "코드 $behind 개 커밋 반영"
  Say '  Rust API 빌드 중 (cargo build --release)...'
  Update-RustBinary -Force | Out-Null
  Say '  Python 패키지 확인 중...'
  & $python -m pip install --quiet -r backend\server\requirements-windows-lock.txt
  if ($LASTEXITCODE -ne 0) { throw '패키지 설치 실패' }
  Wait-Docker
  Say '  서버를 잠시 멈추고 DB 백업·검증 후 마이그레이션을 적용해요...'
  Stop-All -KeepTunnel
  $archive = Invoke-V2Database @('backup')
  Ok "백업 저장·목록 확인: $archive"
  Invoke-RustApi -Role admin -Arguments @('migrate')
  Invoke-V2Database @('grant') | Out-Null
  & $python backend\scripts\search_sandbox.py build
  if ($LASTEXITCODE -ne 0) { Bad '검색 컨테이너 다시 만들기 실패 - 이전 이미지로 켜요.' }
  & (Join-Path $PSScriptRoot 'start.ps1') -Port $Port
  if (Wait-Api) { Ok '업데이트 완료, 서버 다시 켜짐' } else { throw 'API가 응답하지 않아요. [6] 로그를 확인해 주세요.' }
  if (-not (Get-TunnelUrl)) { Start-Tunnel }
}

function Backup-Database {
  Wait-Docker
  $archive = Get-Item -LiteralPath ([string](Invoke-V2Database @('backup'))).Trim()
  Ok "백업 저장: $($archive.FullName)"
  # Keep the 15 newest v2 backups.
  Get-ChildItem -LiteralPath $archive.DirectoryName -Filter 'goodmorning_v2-*.dump' |
    Sort-Object LastWriteTime -Descending | Select-Object -Skip 15 | Remove-Item -Force
}

function Show-Logs {
  foreach ($name in @('server.err.log', 'worker.err.log', 'tunnel.err.log')) {
    $path = Join-Path $logs $name
    Say "  --- $name (마지막 25줄) ---" 'Cyan'
    if (Test-Path -LiteralPath $path) { Get-Content -LiteralPath $path -Tail 25 } else { Say '  (없음)' }
  }
}

function Relink-Pages {
  $url = Get-TunnelUrl
  if (-not $url -or $url -eq 'starting') { throw '외부 연결이 꺼져 있어요. [1] 켜기를 먼저 실행해 주세요.' }
  & (Join-Path $PSScriptRoot 'publish_connection.ps1') -ServerAddress $url
  Ok 'Pages 재배포를 시작했어요. 1~2분 뒤 반영돼요.'
}

function Set-Autostart([bool]$enabled) {
  if (-not $enabled) {
    Unregister-ScheduledTask -TaskName $taskName -Confirm:$false -ErrorAction SilentlyContinue
    Ok '로그인 시 자동 켜기를 껐어요.'
    return
  }
  $argument = "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$PSCommandPath`" -Action start"
  $taskAction = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument $argument -WorkingDirectory $projectRoot
  $trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
  $trigger.Delay = 'PT1M'
  Register-ScheduledTask -TaskName $taskName -Action $taskAction -Trigger $trigger -Description 'GoodMorning API, DB and tunnel' -Force | Out-Null
  Ok '이 계정으로 로그인하면 1분 뒤 서버가 자동으로 켜져요.'
}

function Invoke-Action([string]$name) {
  switch ($name) {
    'status' { Show-Status | Out-Null }
    'start' { Start-All }
    'stop' { Stop-All }
    'restart' { Restart-Api }
    'update' { Update-Server }
    'backup' { Backup-Database }
    'export-studies' {
      $studyPath = Invoke-V2Database @('export-studies')
      Ok "측정 기록 저장: $studyPath"
    }
    'logs' { Show-Logs }
    'link' { Relink-Pages }
    'autostart-on' { Set-Autostart $true }
    'autostart-off' { Set-Autostart $false }
    default { throw "알 수 없는 명령: $name" }
  }
}

if ($Action -ne 'menu') {
  Invoke-Action $Action
  exit 0
}

$menu = [ordered]@{
  '1' = @('start', '전체 켜기 (Docker -> DB -> 검색 -> API(Rust)·AI 워커 -> 외부 연결 -> Pages 주소)')
  '2' = @('stop', '전체 끄기')
  '3' = @('restart', 'API·AI 워커만 다시 켜기 (외부 주소 유지)')
  '4' = @('update', '최신 코드로 업데이트 (받기 -> Rust 빌드 -> 패키지 -> DB 백업 -> 마이그레이션 -> 재시작)')
  '5' = @('backup', 'DB 백업만 (goodmorning_v2)')
  '6' = @('logs', '최근 오류 로그 보기')
  '7' = @('link', 'Pages에 지금 서버 주소 다시 연결')
  '8' = @('autostart-on', '로그인 시 자동 켜기')
  '9' = @('autostart-off', '자동 켜기 끄기')
  '10' = @('export-studies', '측정 기록 내보내기 (JSONL)')
}
while ($true) {
  Clear-Host
  Say '=============================================' 'Cyan'
  Say '            굿모닝 서버 관리' 'Cyan'
  Say '=============================================' 'Cyan'
  Show-Status | Out-Null
  Say ''
  foreach ($key in $menu.Keys) { Say "  [$key] $($menu[$key][1])" 'White' }
  Say '  [P] 사이트 열기   [L] 로그 폴더 열기   [R] 새로고침   [0] 닫기' 'White'
  $choice = (Read-Host '  선택').Trim().ToUpper()
  if ($choice -eq '0') { break }
  if ($choice -eq 'R' -or $choice -eq '') { continue }
  if ($choice -eq 'P') { Start-Process $pagesUrl; continue }
  if ($choice -eq 'L') { New-Item -ItemType Directory -Path $logs -Force | Out-Null; Start-Process $logs; continue }
  if (-not $menu.Contains($choice)) { continue }
  try { Invoke-Action $menu[$choice][0] } catch { Say "  [실패] $($_.Exception.Message)" 'Red' }
  Read-Host '  계속하려면 Enter' | Out-Null
}
