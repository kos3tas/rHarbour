@echo off
rem Builds rHarbour (release) and copies it to bin\, where VS Code uses it.
rem Works from any folder.
setlocal
cd /d "%~dp0source\rharbour"
if errorlevel 1 exit /b 1
cargo build --release
if errorlevel 1 exit /b 1
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0tools\editors\install.ps1"
exit /b %errorlevel%
