@echo off
setlocal
rem Optional launcher: preserve the caller environment and let the EXE validate the selected DB.
if not exist "%~dp0BANDO-HUB.exe" (
    echo [ERROR] Extract the entire release ZIP before running.
    pause
    exit /b 1
)
start "" "%~dp0BANDO-HUB.exe"
exit /b %ERRORLEVEL%
