# 서버 PC 업데이트

## 처음 한 번 (Python API → Rust API)

```powershell
winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install Rustlang.Rustup
& "$env:USERPROFILE\.cargo\bin\rustup.exe" default stable
cd <GoodMorNing 저장소 폴더>
git fetch origin
git switch main
git pull --ff-only origin main
.\.venv\Scripts\python.exe -m pip install -r backend\server\requirements-windows-lock.txt
docker start goodmorning-postgres
powershell -ExecutionPolicy Bypass -File backend\scripts\switch-to-rust.ps1
.\GoodMorning-Server.cmd status
```

## 이후

```powershell
cd <GoodMorNing 저장소 폴더>
.\GoodMorning-Server.cmd update
```
