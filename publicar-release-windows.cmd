@echo off
setlocal
echo ========================================================
echo  Chess Review - Gerador e Publicador Windows (1 clique)
echo ========================================================
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\publicar-release-windows.ps1" %*
set EXITCODE=%ERRORLEVEL%
echo.
pause
exit /b %EXITCODE%
