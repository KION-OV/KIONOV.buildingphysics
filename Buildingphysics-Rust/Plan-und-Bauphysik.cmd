@echo off
setlocal
rem Windows demo. Use one persistent local copy and never overwrite an edited plan.
set "work=%~dp0Arbeit"
set "file=%~dp0Arbeit\Bibliothek.kplan"
set "lang=--de"
if /I "%~1"=="--it" set "lang=--it"
if not exist "%~dp0KIONOV-PlanReader.exe" goto error
if not exist "%~dp0KIONOV-buildingphysics.exe" goto error
if not exist "%work%\." mkdir "%work%"
if not exist "%work%\." goto error
if not exist "%file%" (
    copy /b /-y "%~dp0Beispiel\Plan\Bauteile.kplan" "%file%" <nul >nul
    if errorlevel 1 goto error
)
start "KIONOV.plan" "%~dp0KIONOV-PlanReader.exe" "%file%"
if errorlevel 1 goto error
"%~dp0KIONOV-buildingphysics.exe" --plan-bz "%file%" --components %lang%
exit /b %errorlevel%
:error
echo Das Beispiel erfordert das ganze Windows-Paket und einen beschreibbaren Ordner.
echo Per avviare l'esempio serve il pacchetto completo in una cartella scrivibile.
pause
exit /b 1
