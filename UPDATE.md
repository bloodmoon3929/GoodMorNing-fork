# 서버 PC 업데이트

## 처음 한 번 (폴더 구조 변경 반영)

```powershell
cd <GoodMorNing 저장소 폴더>
.\scripts\stop.ps1
git fetch origin
git switch main
git pull --ff-only origin main
.\.venv\Scripts\python.exe -m pip install -r backend\server\requirements-windows-lock.txt
docker start goodmorning-postgres
.\.venv\Scripts\python.exe backend\scripts\harden_database.py
.\GoodMorning-Server.cmd start
```

## 이후

```powershell
cd <GoodMorNing 저장소 폴더>
.\GoodMorning-Server.cmd update
```
