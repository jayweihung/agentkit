# Install kit for the current user only (no admin needed).
#   powershell -NoProfile -ExecutionPolicy Bypass -File windows\install.ps1
#   ... install.ps1 -Rev <commit>   that commit's files instead (kit self-update: what upstream has, not this clone's HEAD)
# Files go to %LOCALAPPDATA%\Programs\agentkit; that folder is added to the
# user's PATH so "kit" works in cmd, PowerShell and Git Bash (new windows).
# This file must stay UTF-8 with BOM (Windows PowerShell 5.1 reads it as ANSI otherwise).
param([switch]$Quiet, [string]$Rev)
$ErrorActionPreference = 'Stop'
function Say([string]$m) { if (-not $Quiet) { [Console]::Out.WriteLine($m) } }
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }

$repo = Split-Path -Parent (Split-Path -Parent $PSCommandPath)
$onWindows = ($PSVersionTable.PSEdition -eq 'Desktop') -or ((Test-Path variable:IsWindows) -and $IsWindows)
$dest = if ($env:AGENTKIT_HOME) { $env:AGENTKIT_HOME }
        elseif ($onWindows) { Join-Path $env:LOCALAPPDATA 'Programs\agentkit' }
        else { Join-Path $env:HOME '.local/share/agentkit-ps' }
$lib = Join-Path $dest 'lib'

if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
    [Console]::Error.WriteLine('install: 找不到 git，請先裝 Git for Windows'); exit 1
}

New-Item -ItemType Directory -Force -Path $lib | Out-Null
# a clone with uncommitted edits (an agent is working in it, and kit self-update runs here too): install what is committed
$src = $repo
if ($Rev) {                                # that commit's files; the clone's folder and branch stay as they are
    $c = "$(git -C $repo rev-parse -q --verify "$Rev^{commit}" 2>$null)".Trim()
    if ($LASTEXITCODE -ne 0 -or -not $c) { [Console]::Error.WriteLine("install: $repo 裡找不到 commit $Rev"); exit 1 }
    $Rev = $c
}
if ($Rev -or (git -C $repo status --porcelain --untracked-files=no 2>$null | Select-Object -First 1)) {
    $src = Join-Path ([IO.Path]::GetTempPath()) ('kit-install-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $src | Out-Null
    $tar = Join-Path $src 'head.tar'
    git -C $repo archive -o $tar $(if ($Rev) { $Rev } else { 'HEAD' }) windows VERSION templates tools
    if ($LASTEXITCODE -ne 0) { [Console]::Error.WriteLine('install: git archive 失敗'); exit 1 }
    tar -x -f $tar -C $src
    if ($LASTEXITCODE -ne 0) { [Console]::Error.WriteLine('install: tar 解不開'); exit 1 }
    if (-not $Rev) { Say ("install: $repo 有還沒 commit 的改動，裝的是 commit 過的 " + (git -C $repo rev-parse --short=12 HEAD)) }
}
Copy-Item -LiteralPath (Join-Path $src 'windows\kit.ps1') -Destination (Join-Path $lib 'kit.ps1') -Force
Copy-Item -LiteralPath (Join-Path $src 'VERSION') -Destination (Join-Path $lib 'VERSION') -Force
New-Item -ItemType Directory -Force -Path (Join-Path $lib 'templates') | Out-Null
Copy-Item -Path (Join-Path $src 'templates\*') -Destination (Join-Path $lib 'templates') -Force
$tl = Join-Path $lib 'tools'; if (Test-Path -LiteralPath $tl) { Remove-Item -LiteralPath $tl -Recurse -Force }   # how kit installs node, python, git
New-Item -ItemType Directory -Force -Path $tl | Out-Null
Copy-Item -Path (Join-Path $src 'tools\*.yaml') -Destination $tl -Force
$old = Join-Path $lib 'herdr'   # panel files kit 0.2 kept in its own folder (nothing outside it is touched); can go after 0.4.0
if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old -Recurse -Force }
function Put-Same([string]$f, [byte[]]$b) { # F's bytes B: not written when they are already (cmd.exe and sh read a script
    # while it runs, from where they were: kit.cmd, the sh kit run by Claude's hooks during kit self-update), else a new file moved over
    if ((Test-Path -LiteralPath $f -PathType Leaf) -and [Convert]::ToBase64String([IO.File]::ReadAllBytes($f)) -ceq [Convert]::ToBase64String($b)) { return }
    [IO.File]::WriteAllBytes("$f.new", $b); Move-Item -LiteralPath "$f.new" -Destination $f -Force
}
Put-Same (Join-Path $dest 'kit.cmd') ([IO.File]::ReadAllBytes((Join-Path $src 'windows\kit.cmd')))
# Git Bash (the shell Claude Code runs commands in on Windows) finds kit.exe by name, not kit.cmd: a sh kit for it. What kit.cmd
# hands over (#291: kit task ... but stopcheck other than --json, pending, event, channel list|show|reply|set|join|leave|say, office
# mine|patrol|say|report|metrics, tab, agents, agent, check, push, describe, new, tools, files, used, outdated, list, list --json,
# statusline, subagent-hook, handoff-hook, sync --hook, note, context; the first word first, so a later word never matches):
# lib/kit-rs.exe of this commit, no PowerShell (as kit.cmd)
$shKit = @'
#!/bin/sh
d=${0%/*}/lib
h=; case ${1:-}${2:-} in *:*) ;; *)   # (a colon in the first two words: never handed over)
case ${1:-} in
task) case $#:${2:-}:${3:-} in 3:stopcheck:--json|3:stopcheck:--hook) h=1;; 1::|*:stopcheck:*) ;; *) h=1;; esac;;
event) case ${2:-} in ?*) h=1;; esac;;
sync) case $#:${2:-} in 2:--hook) h=1;; esac;;
list) case $#:${2:-} in 1:|*:--json) h=1;; esac;;
channel) case ${2:-} in list|show|reply|set|join|leave|say) h=1;; esac;;
office) case ${2:-} in mine|patrol|say|report|metrics) h=1;; esac;;
pending) case ${2:-} in ""|--json|add|done|answer|undo|notify|sign-message) h=1;; esac;;   # (answer, undo, notify, sign-message: kit.ps1's, its Pend-Far first)
tab|agents|agent|check|push|describe|new|tools|files|used|outdated|statusline|subagent-hook|handoff-hook|note|context|status|hold|decisions|approve|codex-guard) h=1;;
esac;; esac
case $h in 1)
    r=; if [ -z "${KIT_RS:-}${KIT_RS_CHECK:-}" ]; then if [ -f "$d/kit-rs.exe" ]; then r=$(cat "$d/.rev" 2>/dev/null); fi; fi   # (if, not and-or lists: tests/ps/code.ps1 keeps PowerShell 7 syntax out of this file)
    if [ -n "$r" ]; then if [ "$("$d/kit-rs.exe" --commit 2>/dev/null)" = "$r" ]; then
        unset KIT_RS_TOP; HOME=$USERPROFILE AGENTKIT_CONFIG=${AGENTKIT_CONFIG:-$USERPROFILE/.config/agentkit} KIT_RS_PS1=$(cygpath -w "$d/kit.ps1") "$d/kit-rs.exe" "$@"; c=$?; if [ $c != 3 ]; then exit $c; fi
    fi; fi;;
esac
exec powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$d/kit.ps1")" "$@"
'@
Put-Same (Join-Path $dest 'kit') ((New-Object Text.UTF8Encoding $false).GetBytes(($shKit -replace "`r`n", "`n") + "`n"))
[IO.File]::WriteAllText((Join-Path $lib '.repo'), $repo, (New-Object Text.UTF8Encoding $false))   # where kit self-update pulls from
if (-not $Rev) { $Rev = "$(git -C $repo rev-parse -q --verify HEAD 2>$null)".Trim() }
$rf = Join-Path $lib '.rev'                # the commit installed (kit self-update)
if ($Rev) { [IO.File]::WriteAllText($rf, "$Rev`n", (New-Object Text.UTF8Encoding $false)) } elseif (Test-Path -LiteralPath $rf) { Remove-Item -LiteralPath $rf -Force }

if ($onWindows) {
    # the raw value, so entries like %USERPROFILE%\bin stay as they are; written back as REG_EXPAND_SZ
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    if (-not $key) { $key = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment') }
    $p = [string]$key.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    $parts = @($p.Split(';') | Where-Object { $_ })
    if (@($parts | Where-Object { [Environment]::ExpandEnvironmentVariables($_).TrimEnd('\') -eq $dest.TrimEnd('\') }).Count -eq 0) {
        $key.SetValue('Path', (($parts + $dest) -join ';'), [Microsoft.Win32.RegistryValueKind]::ExpandString)
        # tell Windows the variables changed, so new terminals see the new PATH
        [Environment]::SetEnvironmentVariable('AGENTKIT_PATH_REFRESH', '1', 'User'); [Environment]::SetEnvironmentVariable('AGENTKIT_PATH_REFRESH', $null, 'User')
        Say "已把 $dest 加進你的 PATH，開新的終端機後生效"
    }
    $key.Close()
}
if ($src -ne $repo) { Remove-Item -LiteralPath $src -Recurse -Force -ErrorAction SilentlyContinue }
$v = ([IO.File]::ReadAllText((Join-Path $lib 'VERSION'))).Trim()
Say "kit $v 裝好了。下一步：kit init <團隊來源的網址>"
exit 0
