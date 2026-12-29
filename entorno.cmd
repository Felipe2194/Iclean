@echo off
rem Carga el entorno de Visual Studio que tenga C++, y avisa si falta.
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not exist "%VSWHERE%" (echo Falta Visual Studio Build Tools. & exit /b 1)
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Llvm.Clang -property installationPath`) do set "VSRAIZ=%%i"
if not defined VSRAIZ (echo Falta el componente Clang en Visual Studio Build Tools. & exit /b 1)
call "%VSRAIZ%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
set "PATH=%VSRAIZ%\VC\Tools\Llvm\x64\bin;%LOCALAPPDATA%\Programs\Blood\bin;%PATH%"
exit /b 0
