# Install kit for the current user only (no admin needed).
#   powershell -NoProfile -ExecutionPolicy Bypass -File windows\install.ps1
#   ... install.ps1 -Rev <commit>   that commit's files instead (kit self-update: what upstream has, not this clone's HEAD)
#   ... install.ps1 -Repo <clone>   of that clone, not the one this file is in (kit self-update runs the new version's own install.ps1)
#   ... install.ps1 -Quiet          kit self-update's way to run it: says nothing and leaves kit-rs.exe to kit self-update
# kit-rs.exe of the same commit goes there too, from ~/src/kit-rs.git: kit is kit-rs.exe only (#291, no kit.ps1 any more), so a kit
# whose kit-rs.exe broke is mended by running this again.
# Files go to %LOCALAPPDATA%\Programs\agentkit; that folder is added to the
# user's PATH so "kit" works in cmd, PowerShell and Git Bash (new windows).
# This file must stay UTF-8 with BOM (Windows PowerShell 5.1 reads it as ANSI otherwise).
param([switch]$Quiet, [string]$Rev, [string]$Repo)
$ErrorActionPreference = 'Stop'
function Say([string]$m) { if (-not $Quiet) { [Console]::Out.WriteLine($m) } }
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }

if (-not $Repo) { $Repo = Split-Path -Parent (Split-Path -Parent $PSCommandPath) }   # ($repo below: PowerShell's names ignore case)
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
    # Windows' own tar: one started from Git Bash has Git's GNU tar first on PATH, which reads C:\... as a remote host (#822)
    $bsd = if ($env:SystemRoot) { Join-Path $env:SystemRoot 'System32\tar.exe' }
    & $(if ($bsd -and (Test-Path $bsd)) { $bsd } else { 'tar' }) -x -f $tar -C $src
    if ($LASTEXITCODE -ne 0) { [Console]::Error.WriteLine('install: tar 解不開'); exit 1 }
    if (-not $Rev) { Say ("install: $repo 有還沒 commit 的改動，裝的是 commit 過的 " + (git -C $repo rev-parse --short=12 HEAD)) }
}
# kit-rs.exe (#291), as unix/install.sh: checked before anything of kit is changed. The one ~/src/kit-rs.git has of this very commit,
# on its kit-rs branch or a version's tag kit-rs-<commit>; its sha256 has to be the signed approved.txt's (machine.yaml has
# approvals:), else its SHA256SUMS'; then it has to say this commit itself. Wrong: stopped, kit left as it was. None of this
# commit: kit without it, said why. Put there again even when one is there already: that one may be what is broken
$rsNew = Join-Path $lib "kit-rs.new.$PID.exe"; $rsWhy = ''; $rsRec = ''; $rsOk = $false
function Stop-Rs([string]$m) { Remove-Item -LiteralPath $rsNew -Force -ErrorAction SilentlyContinue; if ($src -ne $repo) { Remove-Item -LiteralPath $src -Recurse -Force -ErrorAction SilentlyContinue }; [Console]::Error.WriteLine("install: ${m}。停在這裡，kit 沒有動"); exit 1 }
function Cmd-Line([string]$c) { # C run by cmd (its < and > keep the bytes; ssh-keygen misreads PowerShell's pipe), at most 60 s: its exit code, -1 when stopped
    $i = New-Object Diagnostics.ProcessStartInfo $env:ComSpec; $i.Arguments = '/d /s /c "' + $c + '"'; $i.UseShellExecute = $false; $i.CreateNoWindow = $true
    $p = [Diagnostics.Process]::Start($i); if ($p.WaitForExit(60000)) { return $p.ExitCode }; try { $p.Kill() } catch { }; -1
}
function Rs-Signed([string]$list, [string]$signers, [string]$conf) { # approved.txt's "name value" lines, its signature checked (as kit.ps1's Read-Approvals; no pull); @{}: not good
    $t = Join-Path ([IO.Path]::GetTempPath()) ('kit-appr-' + [guid]::NewGuid().ToString('N')); [void](New-Item -ItemType Directory -Path $t); $r = @{}; $l1 = [Text.Encoding]::GetEncoding(28591)
    try {
        foreach ($x in '', '.sig') { [IO.File]::WriteAllText("$t\f$x", $l1.GetString([IO.File]::ReadAllBytes("$list$x")).Replace("`r", ''), $l1) }
        if ((Cmd-Line "ssh-keygen -Y find-principals -s `"$t\f.sig`" -f `"$signers`" > `"$t\who`" 2>NUL") -ne 0) { return $r }
        $who = "$(Get-Content -LiteralPath "$t\who" -TotalCount 1)".Trim(); if ($who -notmatch '^[A-Za-z0-9@._+-]+\z') { return $r }
        if ((Cmd-Line "ssh-keygen -Y verify -f `"$signers`" -I `"$who`" -n agentkit -s `"$t\f.sig`" < `"$t\f`" > NUL 2>NUL") -ne 0) { return $r }
        $ser = ''; $v = @{}; foreach ($l in [IO.File]::ReadAllLines("$t\f")) { $w = @($l.Trim() -split '\s+'); if ($w[0] -ceq 'serial:' -and -not $ser) { $ser = "$($w[1])" } elseif ($w.Count -eq 2 -and -not $v.ContainsKey($w[0])) { $v[$w[0]] = $w[1] } }
        $old = ''; $st = Join-Path $conf 'state.tsv'; if (Test-Path -LiteralPath $st) { foreach ($l in [IO.File]::ReadAllLines($st)) { $w = $l.Split("`t"); if ($w.Count -ge 3 -and $w[0] -ceq 'approvals' -and $w[1] -ceq 'serial') { $old = $w[2]; break } } }
        if ($ser -match '^[0-9]+\z' -and ($old -notmatch '^[0-9]+\z' -or [decimal]$ser -ge [decimal]$old)) { $r = $v }
        return $r
    } catch { return @{} } finally { Remove-Item -LiteralPath $t -Recurse -Force -ErrorAction SilentlyContinue }
}
$rsC = if ($Rev) { $Rev } else { "$(git -C $repo rev-parse -q --verify HEAD 2>$null)".Trim() }
$rsSize = 0
if ($onWindows -and $rsC) {
    $h = if ($env:USERPROFILE) { $env:USERPROFILE } else { $env:HOME }; $g = "$h\src\kit-rs.git"; $f = 'kit-rs-windows-x86_64'; $c12 = $rsC.Substring(0, 12)
    $ErrorActionPreference = 'Continue'   # (git's own words on stderr are no error of this script)
    $ref = ''; foreach ($x in 'refs/heads/kit-rs', "refs/tags/kit-rs-$rsC") { if ("$(git "--git-dir=$g" show "${x}:COMMIT" 2>$null)".Trim() -ceq $rsC) { $ref = $x; break } }
    if ($ref) { $rsSize = [long]"0$(git "--git-dir=$g" cat-file -s "${ref}:$f" 2>$null)" }   # (kit.cmd's check, lib\kit-rs.size: -Quiet too, kit self-update places that very one next)
    $ErrorActionPreference = 'Stop'
}
if (-not $Quiet -and $onWindows -and $rsC) {
    $conf = if ($env:AGENTKIT_CONFIG) { $env:AGENTKIT_CONFIG } else { Join-Path $h '.config\agentkit' }; $my = Join-Path $conf 'machine.yaml'; $ap = ''; $sg = ''; $sap = ''; $ssg = ''
    if (Test-Path -LiteralPath $my -PathType Leaf) { foreach ($l in [IO.File]::ReadAllLines($my)) { $l = $l.Replace("`0", ''); if ($l -cmatch '^[^A-Za-z0-9#]*((?:self_update_)?(?:approvals|signers))["'']?\s*:(.*)\z') { # (indented, quoted, a space before the colon too; a value not plain or in quotes: not read, stopped)
        $k = $Matches[1]; $x = $Matches[2] -replace '\s+#.*\z', ''; $x = $x.Trim(); if ($x -match '^"([^"]*)"\z' -or $x -match "^'([^']*)'\z") { $x = $Matches[1] } elseif ($x -match '^[\[{"''|>&*]') { $x = '' }
        if (-not $x) { Stop-Rs "machine.yaml 的 $k 讀不出值（那一行寫壞了？）" }; if ($k -ceq 'approvals') { $ap = $x } elseif ($k -ceq 'signers') { $sg = $x } elseif ($k -ceq 'self_update_approvals') { $sap = $x } else { $ssg = $x } } } }
    if (-not $ap) { $ap = $sap; $sg = $ssg }   # (#370) kit itself only from signed versions, the sources as they are
    $ErrorActionPreference = 'Continue'
    $has = "$(git "--git-dir=$g" show refs/heads/kit-rs:COMMIT 2>$null)".Trim()
    if ($env:PROCESSOR_ARCHITECTURE -cne 'AMD64' -and $env:PROCESSOR_ARCHITEW6432 -cne 'AMD64') { $rsWhy = "這台（Windows $($env:PROCESSOR_ARCHITECTURE)）沒有 kit-rs" }
    elseif (-not $ref -and $has) { $rsWhy = "~/src/kit-rs.git 沒有這一版（$c12）的；它有的那一版這樣裝：install.ps1 -Rev $has" }
    elseif (-not $ref) { $rsWhy = '這台的 ~/src/kit-rs.git 沒有 kit-rs（CI 還沒放過）' }
    else {
        if ($ap) { $rsRec = '簽過的核准紀錄'
            $d = if ($ap -match '://' -or $ap -match '^[^/\\]*@[^/\\]*:' -or ($ap -notmatch '^[A-Za-z]:([\\/]|$)' -and $ap -match '^[^/\\:]+:')) { Join-Path $(if ($env:AGENTKIT_SOURCES) { $env:AGENTKIT_SOURCES } else { Join-Path $h 'agentkit' }) '.approvals' } else { $ap }
            $v = Rs-Signed (Join-Path $d 'approved.txt') $sg $conf; $want = if ($v['kit-rs'] -ceq $rsC) { "$($v[$f])" } else { '' }
        } else { $rsRec = 'SHA256SUMS'; $want = ''; foreach ($l in @(git "--git-dir=$g" show "${ref}:SHA256SUMS" 2>$null)) { $w = @("$l".Trim() -split '\s+'); if ($w.Count -ge 2 -and $w[1] -ceq $f) { $want = $w[0]; break } } }
        if (-not $want) { Stop-Rs "${rsRec}沒有這一版（$c12）的 ${f}，不放" }
        if ((Cmd-Line "git `"--git-dir=$g`" cat-file blob ${ref}:$f > `"$rsNew`" 2>NUL") -ne 0) { Stop-Rs "~/src/kit-rs.git 裡沒有 $f" }
        if ((Get-FileHash -Algorithm SHA256 -LiteralPath $rsNew).Hash.ToLowerInvariant() -cne $want) { Stop-Rs "$f 的 sha256 跟${rsRec}的不一樣，不放" }
        $s = ''; try { $s = "$(& $rsNew --commit 2>$null)".Trim() } catch { }; if ($s -cne $rsC) { Stop-Rs "$f 在這台跑不起來，或說它不是這一版" }
        # (the ones an earlier run moved aside: a running one stays; the next goes aside under a name of its own)
        Get-ChildItem -LiteralPath $lib -Filter 'kit-rs.old*.exe' -ErrorAction SilentlyContinue | ForEach-Object { Remove-Item -LiteralPath $_.FullName -Force -ErrorAction SilentlyContinue }
        $rsOk = $true
    }
    $ErrorActionPreference = 'Stop'
}
# (as unix/install.sh's KIT_NEEDS_RS: a kit already there is not changed into one that cannot run; -Quiet: kit self-update places it next)
$rsHas = $false; $x = Join-Path $lib 'kit-rs.exe'
if (-not $rsOk -and $rsC -and (Test-Path -LiteralPath $x)) { $ErrorActionPreference = 'Continue'; try { $rsHas = "$(& $x --commit 2>$null)".Trim() -ceq $rsC } catch { }; $ErrorActionPreference = 'Stop' }
if (-not ($rsOk -or $rsHas -or $Quiet) -and (Test-Path -LiteralPath (Join-Path $dest 'kit.cmd'))) {
    Stop-Rs "$(if ($rsWhy) { $rsWhy } else { '不知道是哪個 commit' })：沒有 kit-rs.exe，kit 不能用"
}
# kit-rs.exe first, before anything else of kit: in its place it has to run too, since antivirus may stop or take away a new one
# there (#830: Windows Defender, 3 times on 12/20). It does not: the one before back, kit as it was. One that runs cannot be
# written over, but can be renamed: moved aside, the new one in
if ($rsOk) {
    $dst = Join-Path $lib 'kit-rs.exe'; $aside = Join-Path $lib "kit-rs.old.$PID.$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()).exe"; $s = ''; $e = ''
    try { if (Test-Path -LiteralPath $dst) { Move-Item -LiteralPath $dst -Destination $aside }; Move-Item -LiteralPath $rsNew -Destination $dst } catch { $e = 'kit-rs.exe 沒換成（正在用）：關掉用到 kit 的程式再重跑' }
    if (-not $e) {
        $ErrorActionPreference = 'Continue'; try { $s = "$(& $dst --commit 2>$null)".Trim() } catch { $s = '' }; $ErrorActionPreference = 'Stop'
        if ($s -cne $rsC) { $e = '新的 kit-rs.exe 放上去後跑不起來（多半是防毒軟體擋了，看 Windows 安全性的保護歷程記錄；不要自己加排除或還原），換回原本的'; Remove-Item -LiteralPath $dst -Force -ErrorAction SilentlyContinue }
    }
    if ($e) { if ((Test-Path -LiteralPath $aside) -and -not (Test-Path -LiteralPath $dst)) { Move-Item -LiteralPath $aside -Destination $dst }; Stop-Rs $e }
    Remove-Item -LiteralPath $aside -Force -ErrorAction SilentlyContinue
}
# (an older kit's lib\kit.ps1 stays: hooks written by it may still name it; the next kit sync rewrites them and takes it away)
Copy-Item -LiteralPath (Join-Path $src 'VERSION') -Destination (Join-Path $lib 'VERSION') -Force
# (this version's own installer next to kit-rs.exe: kit.cmd says to run it with -Repo and -Rev when kit-rs.exe is gone or broken;
# the clone's own may be older, and self-update never moves the clone)
Copy-Item -LiteralPath (Join-Path $src 'windows\install.ps1') -Destination (Join-Path $lib 'install.ps1') -Force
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
# Git Bash (the shell Claude Code runs commands in on Windows) finds kit.exe by name, not kit.cmd: a sh kit for it, as kit.cmd:
# lib/kit-rs.exe (KIT_RS: that one) while it says the commit installed, else how to put it back (#291: no kit.ps1 any more)
$shKit = @'
#!/bin/sh
d=${0%/*}/lib; n=0
while :; do
x=${KIT_RS:-$d/kit-rs.exe}; r=$(cat "$d/.rev" 2>/dev/null)
if [ -n "$r" ]; then if [ "$("$x" --commit 2>/dev/null)" = "$r" ]; then   # (if, not and-or lists: tests/ps/code.ps1 keeps PowerShell 7 syntax out of this file)
    # KIT_RS_SH: the Windows pid of the first shell here. One run inside another (`eval '…'; pwd`, as Claude runs a command) has a
    # Windows parent already gone, so kit-rs.exe finds no agent above it; MSYS's /proc still has who started whom (#822)
    p=$$; while read -r q 2>/dev/null < "/proc/$p/ppid"; do if [ "$q" -gt 1 ]; then p=$q; else break; fi; done
    KIT_RS_SH=; read -r KIT_RS_SH 2>/dev/null < "/proc/$p/winpid"; export KIT_RS_SH
    unset KIT_RS_TOP; HOME=$USERPROFILE AGENTKIT_CONFIG=${AGENTKIT_CONFIG:-$USERPROFILE/.config/agentkit} KIT_RS_PS1=$(cygpath -w "$d/kit.ps1") exec "$x" "$@"
fi; fi
# (#1225) kit self-update writes .rev, then puts kit-rs.exe in: one run in between looks again, each second for KIT_RS_WAIT (3)
if [ "$n" -ge "${KIT_RS_WAIT:-3}" ]; then break; fi; n=$((n + 1)); sleep 1
done
m="少了這一版的 kit-rs.exe（不見了、壞了，或不是這一版）：跑  powershell -NoProfile -ExecutionPolicy Bypass -File \"$(cygpath -w "$d/install.ps1")\" -Repo \"$(cat "$d/.repo" 2>/dev/null)\" -Rev $r  裝回來；還是不行就找 kit 的負責格"
c=${AGENTKIT_CONFIG:-$USERPROFILE/.config/agentkit}
# (as unix/kit: git's commit-msg check lets the commit through, kept for kit task stopcheck; the status line says it; Codex's
# guard refuses only where there are tool limits it cannot check)
case ${1:-}:${2:-} in
task:check-commit)
    l=$(sed -n '/^[^#]/{p;q;}' "${3:-}" 2>/dev/null | tr '\t' ' '); t=$(git rev-parse --show-toplevel 2>/dev/null); if [ -z "$t" ]; then t=$(pwd); fi
    mkdir -p "$c" 2>/dev/null; w=${KIT_TAB:-${HC_TERMINAL_ID:-$USERNAME}}
    printf '%s\t%s\t%s\t%s\t%s\n' "$(date +%s)" "$t" "$l" "沒有這一版的 kit-rs.exe" "$w" >> "$c/unchecked-commits.tsv" 2>/dev/null
    echo "kit: ${m}；這次沒檢查任務，commit 放行" >&2; exit 0;;
statusline:*) echo "kit：$m"; exit 0;;
codex-guard:*)
    g=; if [ -n "${KIT_CODEX_ONLY:-}${KIT_CODEX_DENY:-}" ]; then g=1; elif [ -f "$c/machine.yaml" ]; then if [ ! -f "$c/ctx/required-deny.txt" ]; then g=1; elif [ -s "$c/ctx/required-deny.txt" ]; then g=1; fi; fi
    if [ -n "$g" ]; then echo '{"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": "kit 少了這一版的 kit-rs.exe（跑 kit version 看怎麼裝回來）；工具限制查不了，先不准"}}'; fi
    exit 0;;
esac
echo "kit: $m" >&2
exit 1
'@
Put-Same (Join-Path $dest 'kit') ((New-Object Text.UTF8Encoding $false).GetBytes(($shKit -replace "`r`n", "`n") + "`n"))
[IO.File]::WriteAllText((Join-Path $lib '.repo'), $repo, (New-Object Text.UTF8Encoding $false))   # where kit self-update pulls from
if (-not $Rev) { $Rev = "$(git -C $repo rev-parse -q --verify HEAD 2>$null)".Trim() }
$rf = Join-Path $lib '.rev'                # the commit installed (kit self-update)
if ($Rev) { [IO.File]::WriteAllText($rf, "$Rev`n", (New-Object Text.UTF8Encoding $false)) } elseif (Test-Path -LiteralPath $rf) { Remove-Item -LiteralPath $rf -Force }

$x = Join-Path $lib 'kit-rs.exe'   # (one there that runs and is this commit's, which kit self-update leaves: its own size, git may have another build)
if (-not $rsOk -and $rsSize -and (Test-Path -LiteralPath $x)) { $ErrorActionPreference = 'Continue'; try { if ("$(& $x --commit 2>$null)".Trim() -ceq $rsC) { $rsSize = (Get-Item -LiteralPath $x).Length } } catch { }; $ErrorActionPreference = 'Stop' }
if ($rsSize) { [IO.File]::WriteAllText((Join-Path $lib 'kit-rs.size'), "$rsC $rsSize`r`n", (New-Object Text.UTF8Encoding $false)) }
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
if ($rsOk) { Say "kit-rs 也放好了（sha256 對過${rsRec}）" } elseif ($rsWhy -and $rsHas) { Say "kit-rs 用這裡已有的這一版（例如自己編的），kit 可以用" } elseif ($rsWhy) { Say "沒放 kit-rs（${rsWhy}）" }
Say "kit $v 裝好了。下一步：kit init <團隊來源的網址>"
exit 0
