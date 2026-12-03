param([switch]$TunnelOnly,[switch]$ServerOnly,[switch]$SearchOnly)
# Stops what start.ps1/tunnel.ps1 started: the tunnel, the API (Rust, or the
# former Python uvicorn process), the AI worker and the search sandbox.
$ErrorActionPreference='Stop'
$projectRoot=Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
. (Join-Path $PSScriptRoot 'rust-common.ps1')
if(([int]$TunnelOnly.IsPresent+[int]$ServerOnly.IsPresent+[int]$SearchOnly.IsPresent) -gt 1){throw 'Choose one stop scope.'}
if (-not $TunnelOnly -and -not $SearchOnly -and (Test-DockerApi)) { Invoke-DockerApi @('stop') }
$names=if($SearchOnly){@('search')}elseif($TunnelOnly){@('tunnel')}elseif($ServerOnly){@('server','worker','search')}else{@('tunnel','server','worker','search')}
$markers=@{server=@('goodmorning-api','uvicorn');worker=@('server.ml_worker');search=@('uvicorn');tunnel=@('cloudflared')}
foreach($name in $names){
  $pidPath=Join-Path $projectRoot "logs\$name.pid"
  if(-not(Test-Path -LiteralPath $pidPath)){continue}
  $ownedId=[int](Get-Content -LiteralPath $pidPath)
  $process=Get-CimInstance Win32_Process -Filter "ProcessId=$ownedId"
  if(-not $process){Remove-Item -LiteralPath $pidPath -ErrorAction SilentlyContinue;continue}
  if(-not $process.CommandLine.Contains($projectRoot)){throw "PID $ownedId no longer belongs to this project."}
  if(-not($markers[$name] | Where-Object {$process.CommandLine.Contains($_)})){throw "Unexpected $name process."}
  # Windows venv python.exe launches a child interpreter. Stop only descendants
  # of the validated project process, so the listener is actually released.
  $snapshot=Get-CimInstance Win32_Process
  $descendants=[System.Collections.Generic.List[int]]::new()
  $parents=@($ownedId)
  while($parents.Count -gt 0){
    $children=@($snapshot | Where-Object {$_.ParentProcessId -in $parents} | ForEach-Object {[int]$_.ProcessId})
    foreach($childId in $children){$descendants.Add($childId)}
    $parents=$children
  }
  for($index=$descendants.Count-1;$index -ge 0;$index--){Stop-Process -Id $descendants[$index] -ErrorAction SilentlyContinue}
  Stop-Process -Id $ownedId -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $pidPath -ErrorAction SilentlyContinue
  Write-Output "Stopped $name ($ownedId)"
}

if(-not $TunnelOnly){
  & (Join-Path $projectRoot '.venv/Scripts/python.exe') (Join-Path $PSScriptRoot 'search_sandbox.py') stop
  if($LASTEXITCODE -ne 0){throw 'Isolated search shutdown failed.'}
}
