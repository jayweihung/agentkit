# What every section of the Windows kit's tests (tests/ps/*.ps1) starts from: its own throwaway home folder (so your
# real ~/.claude is never touched, and sections can run at the same time), the helpers, the fixture sources and the
# user's own files. Dot-sourced by a section; tests/run.ps1 runs the sections.
# Works with Windows PowerShell 5.1 and PowerShell 7 (also on macOS/Linux).
$ErrorActionPreference = 'Continue'
Set-StrictMode -Version 2.0
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }
$OnWindows = ($PSVersionTable.PSEdition -eq 'Desktop') -or ((Test-Path variable:IsWindows) -and $IsWindows)
$Here = Split-Path -Parent $PSCommandPath   # tests/
$Repo = Split-Path -Parent $Here
$Kit = Join-Path $Repo 'windows/kit.ps1'   # (gone, #291: kit-rs.exe reads its folder from it, KIT_RS_PS1, as kit.cmd sets it)
$KitVer = ([IO.File]::ReadAllText((Join-Path $Repo 'VERSION'))).Trim()
$Exe = (Get-Process -Id $PID).Path
$U8 = New-Object System.Text.UTF8Encoding $false
$T = Join-Path ([IO.Path]::GetTempPath()) ('kit-test.' + [IO.Path]::GetRandomFileName())
[void](New-Item -ItemType Directory -Force -Path $T)
if (-not $OnWindows) { $T = "$(& /bin/sh -c 'cd "$1" && pwd -P' sh $T)".Trim() }   # links resolved, as kit names source folders (macOS: /var is /private/var)
$script:KitTestDir = Split-Path -Leaf $T   # (Check's file names: a test may set its own $T, t18 #152 saw System.Collections.Hashtable-1-o3.txt)
$script:pass = 0; $script:fail = 0

function W([string]$path, [string]$text) { [void](New-Item -ItemType Directory -Force -Path (Split-Path -Parent $path)); [IO.File]::WriteAllText($path, $text, $U8) }
function ReadT([string]$path) { [IO.File]::ReadAllText($path, $U8) }
# a python that runs (Windows' python3.exe in WindowsApps is the Store's stub: it only says "Python was not found", 9009)
function RealPy { @('python3', 'python') | Where-Object { (Get-Command $_ -CommandType Application -ErrorAction SilentlyContinue) -and "$(try { & $_ -c 'print(1)' 2>$null } catch { })".Trim() -eq '1' } | Select-Object -First 1 }
function Check([string]$name, [scriptblock]$test) {
    $ok = $false; try { $ok = [bool](& $test) } catch { $ok = $false }
    if ($ok) { $script:pass++; if ($env:KIT_TEST_STEPS) { [Console]::WriteLine("ok: $name") } } else {   # (KIT_TEST_STEPS=1: the e2e runner's --compare) $script:fail++; [Console]::WriteLine("FAIL: $name")
        # the values of the variables it reads, each cut to 400 characters (t18, #152: CI said FAIL and nothing else)
        foreach ($v in @($test.Ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.VariableExpressionAst] }, $true) | ForEach-Object { $_.VariablePath.UserPath -replace '^script:', '' } | Sort-Object -Unique)) {
            if ($v -in 'pass', 'fail', 'true', 'false', 'null', '_') { continue }
            $x = try { $o = Get-Variable -Name $v -Scope Script -ValueOnly -ErrorAction Stop; if ($null -eq $o) { '<null>' } elseif ($o -is [string]) { $o } else { ($o | ConvertTo-Json -Compress -Depth 4) } } catch { '<unset>' }
            $x = ([string]$x) -replace "`r?`n", '⏎'; [Console]::WriteLine("  `$$v=" + $x.Substring(0, [Math]::Min(400, $x.Length)))
            if ($x.Length -gt 400) {   # the whole value in a file kept after the run, its path said (t18 #152: #259's value cut, rerun by hand to see it)
                $vd = Join-Path ([IO.Path]::GetTempPath()) 'kit-test-vals'; $vf = Join-Path $vd ("$($script:KitTestDir)-$($script:fail)-$v.txt")
                try { [void](New-Item -ItemType Directory -Force -Path $vd); [IO.File]::WriteAllText($vf, ($x -replace '⏎', "`n"), $U8); [Console]::WriteLine("    （完整的值：$vf）") } catch { } }
        }
    }
}
function Set-Home([string]$h) {
    [void](New-Item -ItemType Directory -Force -Path $h)
    # without it Windows gives "" for LocalApplicationData and PowerShell writes its ModuleAnalysisCache under the current folder
    if ($OnWindows) { [void](New-Item -ItemType Directory -Force -Path (Join-Path $h 'AppData\Local')) }
    $env:HOME = $h; $env:USERPROFILE = $h; $script:H = $h
}
# kit-rs.exe (#291: kit is kit-rs.exe only): KIT_RS (CI hands the commit's), else the one cargo built in rs/; run as kit.cmd runs it
$script:RsExe = if ($env:KIT_RS -and $env:KIT_RS -cne 'off') { $env:KIT_RS } else { @('rs/target/release/kit-rs.exe', 'rs/target/release/kit-rs') | ForEach-Object { Join-Path $Repo $_ } | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1 }
function Rs-Run([bool]$err, $a, $in = $null) { # kit-rs.exe A (IN on its stdin), its env as kit.cmd sets it: out, rc set
    $a = @($a | ForEach-Object { [string]$_ })
    if (-not $script:RsExe) { $script:out = 'kit-rs.exe not found (KIT_RS)'; $script:rc = 127; return }
    $keep = @{}; foreach ($k in 'HOME', 'AGENTKIT_CONFIG', 'KIT_RS_TOP', 'KIT_RS_PS1') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }
    if ($OnWindows) { $env:HOME = $env:USERPROFILE }; if (-not $env:AGENTKIT_CONFIG) { $env:AGENTKIT_CONFIG = Join-Path $env:HOME '.config/agentkit' }; Remove-Item env:KIT_RS_TOP -ErrorAction SilentlyContinue; $env:KIT_RS_PS1 = $Kit
    try { $o = if ($null -ne $in) { if ($err) { $in | & $script:RsExe @a 2>&1 | ForEach-Object { "$_" } } else { $in | & $script:RsExe @a 2>$null | ForEach-Object { "$_" } } }
               elseif ($err) { & $script:RsExe @a 2>&1 | ForEach-Object { "$_" } } else { & $script:RsExe @a 2>$null | ForEach-Object { "$_" } }; $r = $LASTEXITCODE }
    finally { foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) } }
    $script:out = @($o) -join "`n"; $script:rc = $r
}
function Kit { Rs-Run $true $args }    # run kit in a new process; output (stdout+stderr) in $script:out, exit code in $script:rc
function KitJ { Rs-Run $false $args }  # kit's stdout only (what programs read), in $script:out; exit code in $script:rc
# JGet FILE A.B.C : the JSON text of that value in FILE, as it is written there; $null: no file, no such key
function JGet([string]$file, [string]$path) {
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { return $null }
    $s = ReadT $file; $i = 0
    $ws = { while ($script:ji -lt $s.Length -and " `t`r`n$([char]0xFEFF)".IndexOf($s[$script:ji]) -ge 0) { $script:ji++ } }
    $str = { $j = $script:ji + 1; while ($s[$j] -ne '"') { if ($s[$j] -eq '\') { $j++ }; $j++ }; $script:ji = $j + 1 }
    $val = { & $ws; $c = $s[$script:ji]   # past one value
        if ($c -eq '"') { & $str } elseif ($c -eq '{' -or $c -eq '[') { $d = 0
            do { $c = $s[$script:ji]; if ($c -eq '"') { & $str; continue }; if ($c -eq '{' -or $c -eq '[') { $d++ } elseif ($c -eq '}' -or $c -eq ']') { $d-- }; $script:ji++ } while ($d -gt 0)
        } else { while ($script:ji -lt $s.Length -and ",}] `t`r`n".IndexOf($s[$script:ji]) -lt 0) { $script:ji++ } } }
    $script:ji = 0
    foreach ($k in $path.Split('.')) {
        & $ws; if ($s[$script:ji] -ne '{') { return $null }; $script:ji++; $found = $false
        while ($true) { & $ws; if ($s[$script:ji] -eq '}') { return $null }
            $k0 = $script:ji; & $str; $key = $s.Substring($k0 + 1, $script:ji - $k0 - 2); & $ws; $script:ji++   # (the colon)
            if ($key -ceq $k) { $found = $true; break }
            & $val; & $ws; if ($s[$script:ji] -eq ',') { $script:ji++ } }
        if (-not $found) { return $null } }
    & $ws; $v0 = $script:ji; & $val; $s.Substring($v0, $script:ji - $v0)
}
function Flat([string]$s) { if ($null -eq $s) { return $null }; ($s -replace '\s', '') }
function Links-Follow { # a junction this account makes can be followed: not in a process from Windows' OpenSSH server, whose
    # RedirectionGuard refuses one a non-admin made ("untrusted mount point"); elsewhere always
    if (-not $OnWindows) { return $true }
    $l = Join-Path $T 'link-probe'; if (Test-Path -LiteralPath "$l.t") { return Test-Path -LiteralPath "$l/x" }
    W "$l.t/x" "x`n"; try { [void](New-Item -ItemType Junction -Path $l -Target "$l.t" -ErrorAction Stop); Test-Path -LiteralPath "$l/x" } catch { $false }
}
function SameBytes([string]$a, [string]$b) { [Convert]::ToBase64String([IO.File]::ReadAllBytes($a)) -ceq [Convert]::ToBase64String([IO.File]::ReadAllBytes($b)) }

foreach ($v in 'CLAUDE_CONFIG_DIR', 'AGENTKIT_CONFIG', 'AGENTKIT_SOURCES', 'CODEX_HOME', 'PI_CODING_AGENT_DIR', 'KIT_DRY_RUN', 'KIT_TAB', 'HC_TERMINAL_ID') { Remove-Item "env:$v" -ErrorAction SilentlyContinue }
$env:KIT_TRANSCRIPT_CHECK = '0'   # (kit sync --hook does not look at the Claude these tests may run in)
$env:KIT_PROC_TOP = "$PID"   # (kit's walk up the processes stops here: not at the agent these tests may run in; a test's own fake agent sits below)
$env:KIT_PUSH_AUTO = '0'   # (kit task stopcheck --hook does not send the sources these tests change: tests/ps/push-auto.ps1 turns it on)
# Codex/omp are only written when found; hide installed ones for the Claude-only part
$savedPath = $env:PATH
$sep = [IO.Path]::PathSeparator
$env:PATH = (@($env:PATH.Split($sep) | Where-Object { -not ((Test-Path (Join-Path $_ 'codex')) -or (Test-Path (Join-Path $_ 'codex.cmd')) -or (Test-Path (Join-Path $_ 'codex.exe')) -or (Test-Path (Join-Path $_ 'omp')) -or (Test-Path (Join-Path $_ 'omp.exe'))) })) -join $sep
# Herdr's hc here is never asked (kit add / rm / sync tell the open agents through it): this one knows of no terminal
$StubHc = Join-Path $T 'stubhc'
if ($OnWindows) { W "$StubHc/hc.cmd" "@exit /b 1`r`n" } else { W "$StubHc/hc" "#!/bin/sh`nexit 1`n"; & chmod +x "$StubHc/hc" }
$env:PATH = $StubHc + $sep + $env:PATH


# ---------- fixture sources ----------
$TP = Join-Path $T 'third-party'; $TEAM = Join-Path $T 'team'
W "$TP/skills/gerrit-workflow/SKILL.md" "---`nname: gerrit-workflow`ndescription: upstream`n---`nupstream body`n"
W "$TP/skills/gerrit-workflow/LICENSE" "Apache-2.0`n"
W "$TEAM/kit.yaml" @"
name: team
include: [$TP]
allowed_hosts: [gitea.example]
required:
  rules: [security]
  tools:
    deny: [mcp__gerrit__submit_change]
recommended:
  rules:  [coding-style]
  skills: [gerrit-workflow]
"@
W "$TEAM/rules/security.md" "Never paste secrets.`n"
W "$TEAM/rules/coding-style.md" "Use 4 spaces.`n"
W "$TEAM/rules/gerrit-flow.md" "Only comment, never submit.`n"
W "$TEAM/skills/gerrit-review/SKILL.md" "---`nname: gerrit-review`ndescription: review a change`n---`nhow to review`n"
W "$TEAM/mcp/gerrit.yaml" @'
name: gerrit
command: uvx
args: [--index-url, "https://pypi.example/simple", gerrit-mcp-server==1.0]
env:
  GERRIT_CONFIG: ${HOME}/.config/gerrit/gerrit_config.json   # expanded by Claude, not kit
'@
W "$TEAM/agents/gerrit.md" @'
---
name: gerrit
description: Gerrit helper
rules:  [gerrit-flow]
skills: [gerrit-review]
mcp:    [gerrit]
tools:
  only: [Read, Grep, Glob]
  deny: [mcp__gerrit__submit_change]
---
You are the Gerrit helper.
'@

# ---------- the user's own files, which kit must keep ----------
Set-Home (Join-Path $T 'home')
W "$H/.claude/skills/my-own/SKILL.md" "my own skill`n"
W "$H/.claude/CLAUDE.md" "# My notes`nBe brief.`n"
W "$H/.claude/settings.json" "{`n  `"model`": `"opus`",`n  `"permissions`": {`n    `"deny`": [`n      `"Bash(rm -rf:*)`"`n    ]`n  }`n}`n"
W "$H/.claude.json" "{`n  `"numStartups`": 5,`n  `"projects`": {`n    `"/x`": {`n      `"note`": `"中文 \`"q\`" <a&b>`"`n    }`n  }`n}"
Copy-Item "$H/.claude.json" "$T/claude.json.orig"
$settings = "$H/.claude/settings.json"

# what the sections before it left in the team source, for a section that starts later in the old one-file run
function Team-Later {
    [IO.File]::AppendAllText("$TEAM/skills/gerrit-review/SKILL.md", "team change`nteam change 2`nhook change`nsecond change`n")
    W "$TEAM/skills/team-build/SKILL.md" "---`nname: team-build`ndescription: b`n---`nx`n"
    W "$T/extra-src/rules/extra-rule.md" "Extra rule.`n"
    $ky = ReadT "$TEAM/kit.yaml"; W "$TEAM/kit.yaml" ($ky -replace '(?m)^include: \[(.*)\]', 'include: [$1, ../extra-src]')
}
# the end of a section (in its finally): PATH back, the temp folder gone, the line tests/run.ps1 adds up
# the kit task sections (tests/ps/task.ps1, task2.ps1, task3.ps1), dot-sourced (. Task-Setup: what it sets is the section's): each on cards of
# its own, so they run at the same time: in $T, two tabs (t7 dev, t8 qa), a git repo $Wd (the folder now), a fake hc $FH (its log),
# J, Keys, Log, TabTask, the card fields
function Task-Setup {
    Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB -ErrorAction SilentlyContinue
    $TK = Join-Path $T 'task'; $Wd = Join-Path $TK 'My.Repo'; $TD = Join-Path $TK 'conf/notes/tasks'
    [void](New-Item -ItemType Directory -Force -Path $Wd); & git -C $Wd init -q 2>$null
    W "$TK/conf/tabs/t7/tab.tsv" "agent`tdev`n"; W "$TK/conf/tabs/t8/tab.tsv" "agent`tqa`n"
    $FH = Join-Path $TK 'fakehc'
    # Windows: hc.cmd hands fake.ps1 its line as it got it (HC_RAW), split there as an exe's C runtime splits it (the real hc is
    # hc.exe). (#291: kit-rs.exe calls a .cmd as Rust does, a " inside an argument written "", cmd.exe's own way that keeps & | quoted;
    # powershell.exe -File splits that apart, an exe reads "" and kit.ps1's \" both as a ")
    W "$FH/fake.ps1" (((@'
$a = $args
if ($env:HC_RAW) { $a = @(); $s = $env:HC_RAW; $cur = $null; $q = $false; $i = 0
    while ($i -lt $s.Length) { $c = $s[$i]
        if ($c -eq '\') { $n = 0; while ($i -lt $s.Length -and $s[$i] -eq '\') { $n++; $i++ }
            if ($i -lt $s.Length -and $s[$i] -eq '"') { $cur = "$cur" + ('\' * [Math]::Floor($n / 2)); if ($n % 2) { $cur += '"'; $i++ } } else { $cur = "$cur" + ('\' * $n) }; continue }
        if ($c -eq '"') { if ($q -and $i + 1 -lt $s.Length -and $s[$i + 1] -eq '"') { $cur = "$cur" + '"'; $i += 2; continue }; $q = -not $q; $cur = "$cur"; $i++; continue }
        if (-not $q -and ($c -eq ' ' -or $c -eq "`t")) { if ($null -ne $cur) { $a += $cur; $cur = $null }; $i++; continue }
        $cur = "$cur" + $c; $i++ }
    if ($null -ne $cur) { $a += $cur } }
if ($a -contains '--help') { [Console]::Out.WriteLine('--ttl'); exit 0 }
[IO.File]::AppendAllText((Join-Path $env:FH 'log'), [regex]::new(' [0-2][0-9]:[0-5][0-9] ').Replace(($a -join ' '), ' ', 1) + "`n")
[Console]::Out.WriteLine('{"queued":true}'); exit 0
'@) -replace "`r", '') + "`n")
    if ($OnWindows) { W "$FH/bin/hc.cmd" "@set HC_RAW=%*`r`n@`"$Exe`" -NoProfile -ExecutionPolicy Bypass -File `"$FH\fake.ps1`" %*`r`n" }
    else { W "$FH/bin/hc" "#!/bin/sh`nexec '$Exe' -NoProfile -File '$FH/fake.ps1' `"`$@`"`n"; & chmod +x "$FH/bin/hc" }
    $env:FH = $FH; $env:AGENTKIT_CONFIG = Join-Path $TK 'conf'; $noHc = $env:PATH; $withHc = (Join-Path $FH 'bin') + $sep + $env:PATH
    function J { $j = $null; try { $j = $script:out | ConvertFrom-Json } catch { }; $j }
    function Keys($o) { @($o.PSObject.Properties | ForEach-Object { $_.Name }) -join ',' }
    function Log { $f = Join-Path $FH 'log'; if (Test-Path -LiteralPath $f) { @((ReadT $f) -split "`n" | Where-Object { $_ }) } else { @() } }
    function TabTask([string]$t) { foreach ($l in (ReadT "$TK/conf/tabs/$t/tab.tsv") -split "`n") { $c = $l.Split("`t"); if ($c[0] -ceq 'task') { return $c[1] } }; '' }
    $card = "id,title,channel,state,$(if ($script:RsExe) { 'level,' })agents,tabs," + 'since,at,last,said,pages,private,asks,acts,meets,asking,shas,stuck,stuck_you,for_you,for_you_why'
    Push-Location $Wd
}
# a section that stops halfway (an exception: StrictMode, a cmdlet's terminating error) is a FAIL, not an ok with fewer
# checks counted (12/12 win-build/t18: task3 stopped at its 9th-last check and still said ok, 8 checks never ran)
function Stopped($e) {
    $script:fail++
    [Console]::WriteLine("FAIL: section stopped before its end: $($e.Exception.Message) ($($e.InvocationInfo.ScriptName):$($e.InvocationInfo.ScriptLineNumber))")
}
function Done {
    $env:PATH = $savedPath
    Remove-Item -Recurse -Force $T -ErrorAction SilentlyContinue
    [Console]::WriteLine("kit.ps1: $($script:pass) passed, $($script:fail) failed")
    if ($script:fail -gt 0) { exit 1 }
    exit 0
}
