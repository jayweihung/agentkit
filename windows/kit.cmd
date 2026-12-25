@echo off
rem kit for Windows: runs lib\kit-rs.exe (KIT_RS: that one) of the commit installed, without starting PowerShell (#291: kit is
rem kit-rs.exe only, no kit.ps1 any more). Not there, cut off, or of another commit: says how to put it back. Works from cmd and
rem PowerShell; Claude's, Codex's and omp's hooks and status line run this file.
setlocal
set "KIT_RS_X=%~dp0lib\kit-rs.exe"
if defined KIT_RS set "KIT_RS_X=%KIT_RS%"
set "KIT_RS_N=0"
if not defined KIT_RS_WAIT set "KIT_RS_WAIT=3"
:look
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
rem (Git Bash's kit sets it: not one an outer Git Bash left)
set "KIT_RS_SH="
rem (kit-rs.exe reads lib\ from it: the name is kit.ps1's, gone)
set "KIT_RS_PS1=%~dp0lib\kit.ps1"
"%KIT_RS_X%" %*
exit /b %ERRORLEVEL%
:bad
rem (#1225) kit self-update writes .rev, then puts kit-rs.exe in: one run in between looks again, each second for KIT_RS_WAIT (3)
if %KIT_RS_N% GEQ %KIT_RS_WAIT% goto gone
set /a KIT_RS_N+=1
"%SystemRoot%\System32\ping.exe" -n 2 127.0.0.1 >nul 2>nul
goto look
:gone
set "KIT_RS_REPO="
for /f "usebackq delims=" %%r in ("%~dp0lib\.repo") do if not defined KIT_RS_REPO set "KIT_RS_REPO=%%r"
rem (its words in UTF-8: the console's code page for that line only)
set "KIT_RS_CP="
for /f "tokens=*" %%p in ('chcp') do for %%q in (%%p) do set "KIT_RS_CP=%%q"
chcp 65001 >nul 2>nul
rem (as unix/kit: git's commit-msg check lets the commit through, the status line says it, Codex's guard refuses only where
rem there are tool limits it cannot check; shortcut: the commit is not kept in unchecked-commits.tsv here, Git Bash's kit does)
set "KIT_RS_RC=1"
if /i "%~1"=="statusline" goto badline
if /i "%~1"=="codex-guard" goto badguard
if /i not "%~1"=="task" goto badsay
if /i not "%~2"=="check-commit" goto badsay
>&2 echo kit: 少了這一版的 kit-rs.exe（不見了、壞了，或不是這一版）：跑  powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0lib\install.ps1" -Repo "%KIT_RS_REPO%" -Rev %KIT_RS_REV%  裝回來；還是不行就找 kit 的負責格；這次沒檢查任務，commit 放行
set "KIT_RS_RC=0"
goto badend
:badline
echo kit：少了這一版的 kit-rs.exe（不見了、壞了，或不是這一版）：跑  powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0lib\install.ps1" -Repo "%KIT_RS_REPO%" -Rev %KIT_RS_REV%  裝回來；還是不行就找 kit 的負責格
set "KIT_RS_RC=0"
goto badend
:badguard
set "KIT_RS_RC=0"
set "KIT_RS_C=%AGENTKIT_CONFIG%"
if not defined KIT_RS_C set "KIT_RS_C=%USERPROFILE%\.config\agentkit"
set "KIT_RS_DENY="
if defined KIT_CODEX_ONLY set "KIT_RS_DENY=1"
if defined KIT_CODEX_DENY set "KIT_RS_DENY=1"
if exist "%KIT_RS_C%\machine.yaml" if not exist "%KIT_RS_C%\ctx\required-deny.txt" set "KIT_RS_DENY=1"
if exist "%KIT_RS_C%\machine.yaml" if exist "%KIT_RS_C%\ctx\required-deny.txt" for %%f in ("%KIT_RS_C%\ctx\required-deny.txt") do if not "%%~zf"=="0" set "KIT_RS_DENY=1"
if defined KIT_RS_DENY echo {"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": "kit 少了這一版的 kit-rs.exe（跑 kit version 看怎麼裝回來）；工具限制查不了，先不准"}}
goto badend
:badsay
>&2 echo kit: 少了這一版的 kit-rs.exe（不見了、壞了，或不是這一版）：跑  powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0lib\install.ps1" -Repo "%KIT_RS_REPO%" -Rev %KIT_RS_REV%  裝回來；還是不行就找 kit 的負責格
:badend
if defined KIT_RS_CP chcp %KIT_RS_CP% >nul 2>nul
exit /b %KIT_RS_RC%
