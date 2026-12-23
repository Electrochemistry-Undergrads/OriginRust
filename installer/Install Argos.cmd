@echo off
rem Double-click to install or update Argos. See README.md in this folder.
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" -PauseAtEnd %* & exit /b
