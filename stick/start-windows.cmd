@echo off
rem Starts DDayOS. Nothing is installed. Options: docs (no chat), cpu (do not use the graphics card)
title DDayOS
"%~dp0apps\win-x64\ddayos.exe" %*
if not errorlevel 1 exit /b 0
echo.
echo   Windows did not allow the main DDayOS program to run, or it is missing. Starting the simple version instead.
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0apps\shared\start.ps1" %*
if errorlevel 1 pause
