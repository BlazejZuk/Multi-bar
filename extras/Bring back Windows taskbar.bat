@echo off
taskkill /f /im MultiBar.exe >nul 2>&1
"%~dp0MultiBar.exe" --restore
