@echo off
taskkill /f /im RustyBar.exe >nul 2>&1
"%~dp0RustyBar.exe" --restore
