@echo off
rem Builds MultiBar.exe and the test helpers with Visual Studio 2022 (C++ desktop tools).
setlocal
cd /d "%~dp0"
set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
for /f "usebackq delims=" %%i in (`"%VSWHERE%" -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VS=%%i"
if not defined VS echo Visual Studio C++ tools not found.& exit /b 1
call "%VS%\VC\Auxiliary\Build\vcvars64.bat" >nul || exit /b 1
if not exist build\msvc mkdir build\msvc
rc /nologo /i src /fo build\msvc\app.res src\app.rc || exit /b 1
set LIBS=user32.lib gdi32.lib advapi32.lib shell32.lib gdiplus.lib dwmapi.lib comctl32.lib shcore.lib ole32.lib oleaut32.lib shlwapi.lib uuid.lib propsys.lib comdlg32.lib mfuuid.lib windowscodecs.lib
cl /nologo /std:c++17 /EHsc /O2 /MT /W3 /utf-8 /D_CRT_SECURE_NO_WARNINGS /MP /Fobuild\msvc\ src\*.cpp build\msvc\app.res /Fe:MultiBar.exe /link /SUBSYSTEM:WINDOWS /MANIFEST:NO %LIBS% || exit /b 1
rem Everything but main, for helpers that need most of it
if exist build\msvc\all.lib del build\msvc\all.lib
set OBJS=
for %%f in (src\*.cpp) do if /i not "%%~nf"=="main" call set "OBJS=%%OBJS%% build\msvc\%%~nf.obj"
lib /nologo /out:build\msvc\all.lib %OBJS% || exit /b 1
cl /nologo /std:c++17 /EHsc /MT /utf-8 /DUNICODE /D_UNICODE /Fobuild\msvc\ test\probe.cpp /Fe:build\msvc\probe.exe /link user32.lib || exit /b 1
cl /nologo /std:c++17 /EHsc /MT /utf-8 /DUNICODE /D_UNICODE /Fobuild\msvc\ test\testapp.cpp /Fe:build\msvc\testapp.exe /link /SUBSYSTEM:WINDOWS user32.lib gdi32.lib ole32.lib shell32.lib || exit /b 1
cl /nologo /std:c++17 /EHsc /MT /utf-8 /DUNICODE /D_UNICODE /D_CRT_SECURE_NO_WARNINGS /Fobuild\msvc\ test\pctest.cpp /Fe:build\msvc\pctest.exe /link user32.lib gdi32.lib ole32.lib shell32.lib dwmapi.lib uuid.lib || exit /b 1
cl /nologo /std:c++17 /EHsc /MT /utf-8 /DUNICODE /D_UNICODE /Fobuild\msvc\ test\space.cpp /Fe:build\msvc\space.exe /link user32.lib || exit /b 1
cl /nologo /std:c++17 /EHsc /MT /utf-8 /D_CRT_SECURE_NO_WARNINGS /Fobuild\msvc\ test\jumplists.cpp build\msvc\all.lib /Fe:build\msvc\jumplists.exe /link %LIBS% || exit /b 1
cl /nologo /std:c++17 /EHsc /MT /utf-8 /D_CRT_SECURE_NO_WARNINGS /Fobuild\msvc\teststatus.obj test\status.cpp build\msvc\all.lib /Fe:build\msvc\status.exe /link %LIBS% || exit /b 1
cl /nologo /std:c++17 /EHsc /MT /utf-8 /D_CRT_SECURE_NO_WARNINGS /Fobuild\msvc\testmixer.obj test\mixer.cpp /Fe:build\msvc\mixer.exe /link %LIBS% || exit /b 1
cl /nologo /std:c++17 /EHsc /MT /utf-8 /D_CRT_SECURE_NO_WARNINGS /Fobuild\msvc\ test\extras.cpp build\msvc\all.lib /Fe:build\msvc\extras.exe /link %LIBS% || exit /b 1
cl /nologo /std:c++17 /EHsc /MT /utf-8 /D_CRT_SECURE_NO_WARNINGS /Fobuild\msvc\testpictures.obj test\pictures.cpp build\msvc\all.lib /Fe:build\msvc\pictures.exe /link %LIBS% || exit /b 1
echo Built MultiBar.exe
