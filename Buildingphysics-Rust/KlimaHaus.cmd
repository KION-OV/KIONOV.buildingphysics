@echo off
setlocal
set "KH_ARG=%~f1"
pushd "%~dp0"
set "KH_STUDY=..\..\output\KlimaHaus-Jahr\Haus-am-Hof.kionovbp"
if exist "..\..\output\KlimaHaus-Jahr\Haus-am-Hof-Bezugshoehe.kionovbp" set "KH_STUDY=..\..\output\KlimaHaus-Jahr\Haus-am-Hof-Bezugshoehe.kionovbp"
if exist "..\..\output\KlimaHaus-Jahr\Haus-am-Hof-Wohnen-Vier.kionovbp" set "KH_STUDY=..\..\output\KlimaHaus-Jahr\Haus-am-Hof-Wohnen-Vier.kionovbp"
if exist "..\..\output\KlimaHaus-Jahr\Haus-am-Hof-Wohnen-Vier-Excel.kionovbp" set "KH_STUDY=..\..\output\KlimaHaus-Jahr\Haus-am-Hof-Wohnen-Vier-Excel.kionovbp"
if defined KH_ARG set "KH_STUDY=%KH_ARG%"
if defined KH_ARG (
    start "" "KIONOV-buildingphysics.exe" "%KH_STUDY%" --klimahaus --de
) else if exist "%KH_STUDY%" (
    start "" "KIONOV-buildingphysics.exe" "%KH_STUDY%" --klimahaus --de
) else if exist "Beispiel\Bauteile.kionovbp" (
    start "" "KIONOV-buildingphysics.exe" "Beispiel\Bauteile.kionovbp" --klimahaus --kh-residential-example --de
) else (
    start "" "KIONOV-buildingphysics.exe" --klimahaus --de
)
popd
endlocal
