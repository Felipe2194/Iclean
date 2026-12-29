@echo off
rem Compila iclean.exe e iclean-ventana.exe en la carpeta "listo" (o en la que se indique).
rem Necesita Blood 0.0.26 y Visual Studio Build Tools con C++, el SDK de Windows y Clang.
setlocal
set "SALIDA=%~1"
if "%SALIDA%"=="" set "SALIDA=%~dp0listo"
call "%~dp0entorno.cmd" || exit /b 1
if not exist "%SALIDA%" mkdir "%SALIDA%"
cd /d "%~dp0"
blood build iclean.ordenes.main -o "%SALIDA%\iclean.exe" || exit /b 1
blood build iclean.ventana.main -o "%SALIDA%\iclean-ventana.exe" || exit /b 1
