@echo off
rem kit for Windows: runs lib\kit.ps1 (kept out of PATH so PowerShell never runs the .ps1 directly). Works from cmd and PowerShell.
rem kit with no word, kit task ..., kit event, list, ls, channel, office, pending with any words, kit tab, agents, agent, check, push,
rem describe, new, tools, files, used, outdated, statusline, subagent-hook, handoff-hook, codex-guard, sync, note, context, status, hold,
rem decisions, approve, init, add, rm, self-update, compact, usage, diff, update, collect, ci-template, api, version, help, run, open,
rem place, export-self, uninstall, install-tool, install-deps (#291; Claude's
rem status line and hooks run this file):
rem lib\kit-rs.exe of this commit (kit self-update put it there) without starting PowerShell; not there, not this commit's, or it
rem said 3: kit.ps1 (omp's and Codex's hooks run kit.ps1, which hands handoff-hook and codex-guard over the same way)
setlocal
if defined KIT_RS goto ps
if defined KIT_RS_CHECK goto ps
if not exist "%~dp0lib\kit-rs.exe" goto ps
if "%~1"=="" goto rs
if "%~1"=="task" if not "%~2"=="" goto rs
for %%c in (event list channel office pending) do if "%~1"=="%%c" goto rs
for %%c in (tab agents agent check push describe new tools files used outdated statusline subagent-hook handoff-hook note context status hold decisions approve codex-guard sync init add rm remove self-update ls compact usage diff update collect ci-template api version --version help -h --help run open place export-self uninstall install-tool install-deps) do if "%~1"=="%%c" goto rs
goto ps
:rs
set "KIT_RS_REV="
set "KIT_RS_HAS="
for /f "usebackq delims=" %%r in ("%~dp0lib\.rev") do if not defined KIT_RS_REV set "KIT_RS_REV=%%r"
rem one cut off: cmd cannot start it, asks Windows' shell to, and waits for ever on a box nobody sees (#291). So its size first:
rem lib\kit-rs.size ("commit bytes", install.ps1's); another commit's, or none: not looked at
if exist "%~dp0lib\kit-rs.size" for /f "usebackq tokens=1,2" %%a in ("%~dp0lib\kit-rs.size") do if "%%a"=="%KIT_RS_REV%" for %%f in ("%~dp0lib\kit-rs.exe") do if not "%%~zf"=="%%b" goto ps
for /f "delims=" %%c in ('call "%~dp0lib\kit-rs.exe" --commit 2^>nul') do if not defined KIT_RS_HAS set "KIT_RS_HAS=%%c"
if not defined KIT_RS_REV goto ps
if not "%KIT_RS_HAS%"=="%KIT_RS_REV%" goto ps
set "HOME=%USERPROFILE%"
if not defined AGENTKIT_CONFIG set "AGENTKIT_CONFIG=%USERPROFILE%/.config/agentkit"
set "KIT_RS_TOP="
set "KIT_RS_PS1=%~dp0lib\kit.ps1"
"%~dp0lib\kit-rs.exe" %*
if not "%ERRORLEVEL%"=="3" exit /b %ERRORLEVEL%
:ps
endlocal
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0lib\kit.ps1" %*
exit /b %ERRORLEVEL%
