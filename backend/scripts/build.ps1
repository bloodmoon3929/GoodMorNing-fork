$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
& (Join-Path $projectRoot '.venv\Scripts\python.exe') (Join-Path $PSScriptRoot 'bundle_flutter_samples.py')
if ($LASTEXITCODE -ne 0) { throw 'Static frontend preparation failed.' }
Set-Location (Join-Path $projectRoot 'frontend')
& (Join-Path $projectRoot 'tools\flutter\bin\flutter.bat') pub get
if ($LASTEXITCODE -ne 0) { throw 'Flutter dependency resolution failed.' }
& (Join-Path $projectRoot 'tools\flutter\bin\flutter.bat') build web --release
if ($LASTEXITCODE -ne 0) { throw 'Flutter build failed.' }
& (Join-Path $projectRoot '.venv\Scripts\python.exe') (Join-Path $PSScriptRoot 'finalize_web.py')
if ($LASTEXITCODE -ne 0) { throw 'Frontend versioning failed.' }
