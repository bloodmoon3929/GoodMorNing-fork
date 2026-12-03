@echo off
rem Double-click to open the GoodMorning server control menu.
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0backend\scripts\control.ps1" %*
