@echo off
rem Just double-click. "install.cmd uninstall" reverts everything.
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0install.ps1" %*
pause
