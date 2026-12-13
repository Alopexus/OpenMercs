@echo off
rem Run in a Visual Studio Developer Command Prompt, from a source package.
cd /d "%~dp0"
if not exist build mkdir build
cd build
cl /nologo /O2 /MT /D_CRT_SECURE_NO_WARNINGS /I"..\libsmacker" "..\smacker_helper.c" "..\libsmacker\smacker.c" "..\libsmacker\smk_hufftree.c" "..\libsmacker\smk_bitstream.c" /Fe:"..\..\mercs-smacker.exe"
exit /b %errorlevel%
