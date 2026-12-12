@echo off
rem kit for Windows: runs lib\kit.ps1 (kept out of PATH so PowerShell never runs the .ps1 directly). Works from cmd and PowerShell.
rem kit task list|show|mine|act|say|set|new ..., kit task stopcheck --json, kit pending --json, kit pending add|done ...,
rem kit event ..., kit channel list|show ..., kit statusline, subagent-hook, handoff-hook, kit sync --hook, kit task sendcheck, kit note,
rem kit context (#291; Claude's status line and hooks run this file, as kit.ps1 hands them over): lib\kit-rs.exe of this commit (kit
rem self-update put it there) without starting PowerShell; not there, not this commit's, or it said 3: kit.ps1 (handoff-hook: only an
rem omp session's says 3, and omp runs kit.ps1 itself)
setlocal
if defined KIT_RS goto ps
if defined KIT_RS_CHECK goto ps
if not exist "%~dp0lib\kit-rs.exe" goto ps
if "%~1"=="statusline" goto rs
if "%~1"=="subagent-hook" goto rs
if "%~1"=="handoff-hook" goto rs
if "%~1"=="sync" if "%~2"=="--hook" if "%~3"=="" goto rs
if "%~1"=="task" if "%~2"=="sendcheck" goto rs
if "%~1"=="note" goto rs
if "%~1"=="context" goto rs
if "%~1"=="task" if "%~2"=="list" goto rs
if "%~1"=="task" if "%~2"=="show" goto rs
if "%~1"=="task" if "%~2"=="mine" goto rs
if "%~1"=="task" if "%~2"=="act" goto rs
if "%~1"=="task" if "%~2"=="say" goto rs
if "%~1"=="task" if "%~2"=="set" goto rs
if "%~1"=="task" if "%~2"=="new" goto rs
if "%~1"=="pending" if "%~2"=="add" goto rs
if "%~1"=="pending" if "%~2"=="done" goto rs
if "%~1"=="event" if not "%~2"=="" goto rs
if "%~1"=="channel" if "%~2"=="list" goto rs
if "%~1"=="channel" if "%~2"=="show" goto rs
if "%~1"=="task" if "%~2"=="stopcheck" if "%~3"=="--json" if "%~4"=="" goto rs
if "%~1"=="pending" if "%~2"=="--json" if "%~3"=="" goto rs
goto ps
:rs
set "KIT_RS_REV="
set "KIT_RS_HAS="
for /f "usebackq delims=" %%r in ("%~dp0lib\.rev") do if not defined KIT_RS_REV set "KIT_RS_REV=%%r"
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
