. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# kit init, sync, add, rm (#291: kit.cmd hands them to kit-rs.exe, which gives none back): each twice from the same home (and
# folder with its own), kit.ps1 (KIT_RS=off) then kit-rs.exe; both streams, rc and every file there the same (a ver line's
# time and a backup's name aside: the clock moved). KIT_RS_LOG: what kit-rs.exe would have given back, said
$H0 = Join-Path $T 'home0'; Copy-Item -LiteralPath $H -Destination $H0 -Recurse
function Fresh { Remove-Item -LiteralPath $H -Recurse -Force; Copy-Item -LiteralPath $script:Base -Destination $H -Recurse
    if ($script:FP) { Remove-Item -LiteralPath $script:FP -Recurse -Force -ErrorAction SilentlyContinue; Copy-Item -LiteralPath "$($script:FP).0" -Destination $script:FP -Recurse } }
function Tree { # every file under the home (and the folder with its own): its path and lines (CR shown), a folder its path
    $dirs = @($H); if ($script:FP -and (Test-Path -LiteralPath $script:FP)) { $dirs += $script:FP }
    @(foreach ($top in $dirs) { Get-ChildItem -LiteralPath $top -Recurse -Force | Where-Object { -not $_.FullName.StartsWith((Join-Path $H 'AppData')) } | Sort-Object FullName | ForEach-Object {
        $r = $_.FullName.Substring($T.Length)
        if ($_.PSIsContainer) { "d $r" } else { $b = [IO.File]::ReadAllBytes($_.FullName); $i = 0; foreach ($l in (([Text.Encoding]::UTF8.GetString($b) -replace "`r", '<CR>') -split "`n")) { $i++; "f $r ${i}: " + ($l -creplace '^((?:dir:[^\t]*:)?ver\t[^\t]*\t[0-9a-f]+) [0-9]{10} ', '$1 <T> ') } }
    } }) -join "`n" -creplace '[0-9]{8}-[0-9]{6}', '<D>'
}
function Both([string]$label) {
    $a = @($args); $keep = $script:RsExe
    Fresh; $script:RsExe = ''; $kr = $env:KIT_RS; $env:KIT_RS = 'off'; try { Kit @a } finally { $env:KIT_RS = $kr }; $po = $out -creplace '[0-9]{8}-[0-9]{6}', '<D>'; $pr = $rc; $pa = Tree
    $lg = Join-Path $T 'rs.log'; Remove-Item -LiteralPath $lg -ErrorAction SilentlyContinue; $env:KIT_RS_LOG = $lg
    Fresh; $script:RsExe = $keep; if (-not (Rs-Run $true $a)) { $script:NotRs += $label; Kit @a }; $ro = $out -creplace '[0-9]{8}-[0-9]{6}', '<D>'; $rr = $rc; $ra = Tree
    Remove-Item env:KIT_RS_LOG; if (Test-Path -LiteralPath $lg) { $script:NotRs += "$label (given back)"; [Console]::WriteLine("  rs log: $((ReadT $lg) -replace "`n", ' | ')") }
    $same = (Same-Out $po $ro) -and ($pr -eq $rr) -and ($pa -ceq $ra)   # (Same-Out: 2>&1's order aside)
    Check "same: $label" { $same }
    if (-not $same) {
        [Console]::WriteLine("  ps($pr): $($po -replace "`n", '<NL>')`n  rs($rr): $($ro -replace "`n", '<NL>')")
        $x = @($pa -split "`n"); $y = @($ra -split "`n")
        foreach ($l in $x) { if ($y -cnotcontains $l) { [Console]::WriteLine("  ps only: $($l.Substring(0, [Math]::Min(400, $l.Length)))") } }
        foreach ($l in $y) { if ($x -cnotcontains $l) { [Console]::WriteLine("  rs only: $($l.Substring(0, [Math]::Min(400, $l.Length)))") } }
    }
}
$script:Base = $H0; $script:FP = ''; $script:NotRs = @()
Both 'init' init $TEAM
Both 'init: no such folder' init (Join-Path $T 'nope')
# (kit.ps1's own init with no folder fails on a null path; kit.cmd hands init to kit-rs.exe, so kit-rs.exe's is checked alone)
Fresh; if (Rs-Run $true @('init')) { Check 'init: usage (kit-rs.exe)' { $rc -eq 1 -and $out -ceq 'kit: 用法：kit init <網址或資料夾> [更多來源...] [--approvals <repo> --signers <檔>]' } }
elseif ($OnWindows -and $script:RsExe) { Check 'init: usage: done by kit-rs.exe (not said 3)' { $false } }
Fresh; $kr = $env:KIT_RS; $env:KIT_RS = 'off'; $keep = $script:RsExe; $script:RsExe = ''; Kit init $TEAM; $env:KIT_RS = $kr; $script:RsExe = $keep; $H1 = Join-Path $T 'home1'; Copy-Item -LiteralPath $H -Destination $H1 -Recurse; $script:Base = $H1
Both 'sync' sync
Both 'add skill' add skill gerrit-review
Both 'add mcp' add mcp gerrit
Both 'rm skill' rm skill gerrit-workflow
Both 'rm rule: required' rm rule security
Both 'rm mcp' rm mcp gerrit
Both 'add rule' add rule gerrit-flow
Both 'add: unknown' add skill nope
Both 'add: bad kind' add thing x
Both 'sync --dry-run' sync --dry-run
Both 'sync --only' sync --only skill:gerrit-workflow
Both 'sync --only: none' sync --only skill:nope
Both 'sync: usage' sync --bogus
[IO.File]::AppendAllText("$H1/.claude/skills/gerrit-workflow/SKILL.md", "my change`n")
Both 'sync: a hand edit kept' sync
Both 'sync --force: a hand edit backed up' sync --force
# Codex and omp here too, and a folder with its own (kit add --dir)
$script:Base = $H0; Fresh; W "$H/.codex/config.toml" "model = `"gpt-5`"`n"; W "$H/.omp/agent/x" ''
$kr = $env:KIT_RS; $env:KIT_RS = 'off'; $keep = $script:RsExe; $script:RsExe = ''; Kit init $TEAM; $env:KIT_RS = $kr; $script:RsExe = $keep
$H2 = Join-Path $T 'home2'; Copy-Item -LiteralPath $H -Destination $H2 -Recurse; $script:Base = $H2
$script:FP = Join-Path $T 'fproj'; W "$($script:FP).0/CLAUDE.md" "# my notes`n"
Both 'codex, omp: sync' sync
Both 'codex, omp: add mcp' add mcp gerrit
Both 'add --dir skill' add --dir $script:FP skill gerrit-review
Both 'add --dir rule' add --dir $script:FP rule gerrit-flow
Both 'add --dir mcp' add --dir $script:FP mcp gerrit
Both 'add --dir: the home' add --dir $H skill gerrit-review
# machine.yaml with a UTF-8 BOM and approvals: its first line (PowerShell 5's Set-Content -Encoding UTF8): still read, not taken as
# none. Approvals only matter for a source that is a URL (a folder here is used as it is, bash's and kit-rs's alike), so one is
# added; the approvals repo is not there: kit-rs.exe stops before fetching it, on approvals (taken as none it would say it cannot
# clone nourl.git). kit.ps1, frozen, not compared (on Windows kit.cmd hands sync to kit-rs.exe)
$H3 = Join-Path $T 'home3'; Copy-Item -LiteralPath $H1 -Destination $H3 -Recurse; $m = Join-Path $H3 '.config/agentkit/machine.yaml'; $tu = $T -replace '\\', '/'
$y = [IO.File]::ReadAllText($m) -creplace '(?m)^(sources:[^\r\n]*)', "`$1`n  - file:///$tu/nourl.git"
[IO.File]::WriteAllText($m, "approvals: file:///$tu/noappr.git`nsigners: $tu/nosigners`n" + $y, (New-Object Text.UTF8Encoding $true))
$script:Base = $H3; $script:FP = ''; Fresh
if (Rs-Run $true @('sync')) { Check 'sync by kit-rs.exe: machine.yaml with a BOM, approvals: its first line: stopped on approvals, not as if there were none' { $rc -ne 0 -and $out.Contains('核准') -and -not (Test-Path -LiteralPath "$H/agentkit/nourl") } }
elseif ($OnWindows -and $script:RsExe) { Check 'sync by kit-rs.exe: machine.yaml with a BOM: done by kit-rs.exe (not said 3)' { $false } }
# approvals quoted (install.ps1 finds it so; yaml reads "approvals" as another key) and a source that is a URL: kit-rs.exe stops before
# fetching it, not as if there were no approvals (kit.ps1, frozen, not compared: on Windows kit.cmd hands sync to kit-rs.exe)
$H4 = Join-Path $T 'home4'; Copy-Item -LiteralPath $H1 -Destination $H4 -Recurse; $m = Join-Path $H4 '.config/agentkit/machine.yaml'
$y = [IO.File]::ReadAllText($m) -creplace '(?m)^(sources:[^\r\n]*)', "`$1`n  - file:///$tu/nourl.git"
[IO.File]::WriteAllText($m, "`"approvals`": file:///$tu/noappr.git`nsigners: $tu/nosigners`n" + $y, (New-Object Text.UTF8Encoding $false))
$script:Base = $H4; Fresh
if (Rs-Run $true @('sync')) { Check 'sync by kit-rs.exe: approvals quoted: stopped (approvals not read), not as if there were none' { $rc -eq 1 -and $out.Contains('approvals 讀不出值') } }
elseif ($OnWindows -and $script:RsExe) { Check 'sync by kit-rs.exe: approvals quoted: done by kit-rs.exe (not said 3)' { $false } }
if ($OnWindows -and $script:RsExe) { Check "kit-rs.exe did every one itself (none said 3, none given back to kit.ps1)$(if ($script:NotRs.Count) { ': not ' + ($script:NotRs -join ', ') })" { $script:NotRs.Count -eq 0 } }
} catch { Stopped $_ } finally { Done }
