@echo off
setlocal
if not exist "%~dp0BANDO-HUB.exe" (
    echo [ERROR] Extract the entire FULL package before setting up a new database.
    pause
    exit /b 1
)
start "" /wait "%~dp0BANDO-HUB.exe" --initialize-bando-database
exit /b %ERRORLEVEL%
