@echo off
rem Compiles the REAL firmware (..\cnc_mcu\cnc_mcu.ino) against a fake Arduino.h and runs checks.
rem Needs the MSVC Build Tools (you already have them: Rust on Windows uses their linker).
rem Adjust the vcvars64.bat path if your Visual Studio is installed somewhere else.
cd /d "%~dp0"
call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
cl /nologo /EHsc /std:c++17 /W3 /wd4244 /wd4267 /I mock /I ..\cnc_mcu /TP test_main.cpp /Fe:fwtest.exe /Fo:fwtest.obj || exit /b 1
.\fwtest.exe
