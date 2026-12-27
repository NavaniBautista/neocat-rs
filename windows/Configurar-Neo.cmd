@echo off
setlocal
set "NEO=%~dp0neo.exe"
set "PAQUETES=%~dp0paquetes-neo"
if not exist "%NEO%" goto fallo
if not exist "%PAQUETES%\engram_3.9.0_windows_amd64.zip" goto fallo
"%NEO%" instalar --automatico --desde "%PAQUETES%"
if errorlevel 1 goto fallo
if /i "%~1"=="--aplicar" goto aplicar
echo.
choice /C SN /N /M "Configurar Neo y Engram para tu cuenta de Windows? [S/N] "
if errorlevel 2 exit /b 0
if not errorlevel 1 exit /b 1
:aplicar
"%NEO%" instalar --automatico --desde "%PAQUETES%" --aplicar
if errorlevel 1 goto fallo
echo.
echo Abre neo.exe desde tu proyecto. Consulta LEEME.txt para usar tu modelo.
if /i "%~1"=="--aplicar" exit /b 0
pause
exit /b 0
:fallo
echo No pude preparar Neo. Extrae el ZIP completo y revisa el mensaje de arriba.
if /i "%~1"=="--aplicar" exit /b 1
pause
exit /b 1
