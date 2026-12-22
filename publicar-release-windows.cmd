@echo off
setlocal
echo ========================================================
echo  Chess Review - Gera os pacotes Windows para teste local
echo ========================================================
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\publicar-release-windows.ps1"
set EXITCODE=%ERRORLEVEL%
echo.
pause
exit /b %EXITCODE%
