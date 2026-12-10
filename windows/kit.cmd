@echo off
rem kit for Windows: runs lib\kit.ps1 (kept out of PATH so PowerShell never runs the .ps1 directly). Works from cmd and PowerShell.
rem kit task list --json, kit task stopcheck --json, kit pending --json (#291): lib\kit-rs.exe of this commit (kit self-update
rem put it there) without starting PowerShell, as kit.ps1 hands them over; not there, not this commit's, or it said 3: kit.ps1
setlocal
if defined KIT_RS goto ps
if defined KIT_RS_CHECK goto ps
if /i not "%~1"=="task" if /i not "%~1"=="pending" goto ps
if not exist "%~dp0lib\kit-rs.exe" goto ps
set "KIT_RS_ARGS=%~1 %~2"
if "%~1"=="task" set "KIT_RS_ARGS=%~1 %~2 %~3"
if not "%KIT_RS_ARGS%"=="task list --json" if not "%KIT_RS_ARGS%"=="task stopcheck --json" if not "%KIT_RS_ARGS%"=="pending --json" goto ps
if "%~1"=="task" (if not "%~4"=="" goto ps) else (if not "%~3"=="" goto ps)
set "KIT_RS_REV="
set "KIT_RS_HAS="
for /f "usebackq delims=" %%r in ("%~dp0lib\.rev") do if not defined KIT_RS_REV set "KIT_RS_REV=%%r"
for /f "delims=" %%c in ('call "%~dp0lib\kit-rs.exe" --commit 2^>nul') do if not defined KIT_RS_HAS set "KIT_RS_HAS=%%c"
if not defined KIT_RS_REV goto ps
if not "%KIT_RS_HAS%"=="%KIT_RS_REV%" goto ps
set "HOME=%USERPROFILE%"
if not defined AGENTKIT_CONFIG set "AGENTKIT_CONFIG=%USERPROFILE%/.config/agentkit"
set "KIT_RS_TOP="
"%~dp0lib\kit-rs.exe" %*
if not "%ERRORLEVEL%"=="3" exit /b %ERRORLEVEL%
:ps
endlocal
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0lib\kit.ps1" %*
exit /b %ERRORLEVEL%
