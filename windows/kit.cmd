@echo off
rem kit for Windows: runs lib\kit-rs.exe (KIT_RS: that one) of the commit installed, without starting PowerShell (#291: kit is
rem kit-rs.exe only, no kit.ps1 any more). Not there, cut off, or of another commit: says how to put it back. Works from cmd and
rem PowerShell; Claude's, Codex's and omp's hooks and status line run this file.
setlocal
set "KIT_RS_X=%~dp0lib\kit-rs.exe"
if defined KIT_RS set "KIT_RS_X=%KIT_RS%"
set "KIT_RS_REV="
set "KIT_RS_HAS="
for /f "usebackq delims=" %%r in ("%~dp0lib\.rev") do if not defined KIT_RS_REV set "KIT_RS_REV=%%r"
if not defined KIT_RS_REV goto bad
if not exist "%KIT_RS_X%" goto bad
rem one cut off: cmd cannot start it, asks Windows' shell to, and waits for ever on a box nobody sees (#291). So its size first:
rem lib\kit-rs.size ("commit bytes", install.ps1's); another commit's, or none: not looked at
if not defined KIT_RS if exist "%~dp0lib\kit-rs.size" for /f "usebackq tokens=1,2" %%a in ("%~dp0lib\kit-rs.size") do if "%%a"=="%KIT_RS_REV%" for %%f in ("%KIT_RS_X%") do if not "%%~zf"=="%%b" goto bad
for /f "delims=" %%c in ('call "%KIT_RS_X%" --commit 2^>nul') do if not defined KIT_RS_HAS set "KIT_RS_HAS=%%c"
if not "%KIT_RS_HAS%"=="%KIT_RS_REV%" goto bad
set "HOME=%USERPROFILE%"
if not defined AGENTKIT_CONFIG set "AGENTKIT_CONFIG=%USERPROFILE%/.config/agentkit"
set "KIT_RS_TOP="
rem (kit-rs.exe reads lib\ from it: the name is kit.ps1's, gone)
set "KIT_RS_PS1=%~dp0lib\kit.ps1"
"%KIT_RS_X%" %*
exit /b %ERRORLEVEL%
:bad
set "KIT_RS_REPO="
for /f "usebackq delims=" %%r in ("%~dp0lib\.repo") do if not defined KIT_RS_REPO set "KIT_RS_REPO=%%r"
rem (its words in UTF-8: the console's code page for that line only)
set "KIT_RS_CP="
for /f "tokens=*" %%p in ('chcp') do for %%q in (%%p) do set "KIT_RS_CP=%%q"
chcp 65001 >nul 2>nul
>&2 echo kit: 少了這一版的 kit-rs.exe（不見了、壞了，或不是這一版）：跑  powershell -NoProfile -ExecutionPolicy Bypass -File "%KIT_RS_REPO%\windows\install.ps1"  裝回來；還是不行就找 kit 的負責格
if defined KIT_RS_CP chcp %KIT_RS_CP% >nul 2>nul
exit /b 1
