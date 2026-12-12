. (Join-Path $PSScriptRoot "../lib.ps1")
try {
Kit init $TEAM
# check, agent, describe, new, push --status, channel say --file, tab resume (#291, kit.cmd hands them to kit-rs.exe): each
# twice, kit.ps1 (KIT_RS=off: it hands them over too) then kit-rs.exe (KIT_RS set; it saying 3: kit.ps1 again), SETUP before each; both streams, rc and AFTER's the same
function Both([string]$label, [scriptblock]$setup, [scriptblock]$after) {
    $a = @($args); $keep = $script:RsExe
    if ($setup) { & $setup }; $script:RsExe = ''; $kr = $env:KIT_RS; $env:KIT_RS = 'off'; try { Kit @a } finally { $env:KIT_RS = $kr }; $po = $out; $pr = $rc; $pa = if ($after) { & $after } else { '' }
    if ($setup) { & $setup }; $script:RsExe = $keep; if (-not (Rs-Run $true $a)) { Kit @a }; $ro = $out; $rr = $rc; $ra = if ($after) { & $after } else { '' }
    # (stdout and stderr in one, 2>&1: which comes first is the pipes' timing, not kit's; their lines compared as a set, each
    # stream's bytes and order in BothBytes)
    $ln = { param($s) (@("$s" -split "`n") | Sort-Object -CaseSensitive) -join "`n" }
    $same = ($po -ceq $ro -or (& $ln $po) -ceq (& $ln $ro)) -and ($pr -eq $rr) -and ("$pa" -ceq "$ra")
    Check "same: $label" { $same }
    if (-not $same) { [Console]::WriteLine("  ps($pr): $($po -replace "`n", '⏎')`n  rs($rr): $($ro -replace "`n", '⏎')`n  ps files: $("$pa" -replace "`n", '⏎')`n  rs files: $("$ra" -replace "`n", '⏎')") }
}
function BothBytes([string]$label) { # Windows, kit-rs.exe there: stdout and stderr redirected to files the same bytes (UTF-8, no BOM, as kit.ps1's [Console]::OutputEncoding)
    if (-not ($OnWindows -and $script:RsExe)) { return }
    $q = (@($args) | ForEach-Object { '"' + $_ + '"' }) -join ' '; $d = Join-Path $T 'bytes'; [void](New-Item -ItemType Directory -Force -Path $d)
    $kr = $env:KIT_RS; $env:KIT_RS = 'off'
    try { & cmd /c "`"`"$Exe`" -NoProfile -ExecutionPolicy Bypass -File `"$Kit`" $q >`"$d\p.out`" 2>`"$d\p.err`"`""; $pr = $LASTEXITCODE } finally { $env:KIT_RS = $kr }
    $keep = @{}; foreach ($k in 'HOME', 'AGENTKIT_CONFIG', 'KIT_RS_PS1') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }
    $env:HOME = $env:USERPROFILE; if (-not $env:AGENTKIT_CONFIG) { $env:AGENTKIT_CONFIG = Join-Path $env:HOME '.config/agentkit' }; $env:KIT_RS_PS1 = $Kit
    try { & cmd /c "`"`"$($script:RsExe)`" $q >`"$d\r.out`" 2>`"$d\r.err`"`""; $rr = $LASTEXITCODE } finally { foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) } }
    # (line ends aside: kit.ps1's WriteLine ends a line with CR LF, kit-rs.exe with LF in places; nothing reads them: tests/rs-todo.txt [win-crlf])
    $lf = { param($f) $b = [IO.File]::ReadAllBytes($f); $o = New-Object Collections.Generic.List[byte]; for ($i = 0; $i -lt $b.Length; $i++) { if (-not ($b[$i] -eq 13 -and $i + 1 -lt $b.Length -and $b[$i + 1] -eq 10)) { $o.Add($b[$i]) } }; [Convert]::ToBase64String($o.ToArray()) }
    $same = $pr -eq $rr -and (& $lf "$d\p.out") -ceq (& $lf "$d\r.out") -and (& $lf "$d\p.err") -ceq (& $lf "$d\r.err")
    Check "same bytes, redirected: $label" { $same }
    if (-not $same) { foreach ($x in 'p.out', 'r.out', 'p.err', 'r.err') { $b = [IO.File]::ReadAllBytes("$d\$x"); [Console]::WriteLine("  $x ($(if ($x[0] -eq 'p') { $pr } else { $rr })): $([BitConverter]::ToString($b[0..([Math]::Min(48, $b.Length) - 1)]))") } }
}
# ---------- check ----------
$CK = Join-Path $T 'ck'
W "$CK/kit.yaml" "name: ck`ncontent_hosts: [gitea.example]`nallowed_hosts: [gitea.example]`nrequired:`n  rules: [nope]`n"
W "$CK/skills/a1/SKILL.md" "no header`n"
W "$CK/skills/a2/SKILL.md" "---`nname: other`ndescription: x`n---`nsee https://evil.example/x and http://gitea.example/ok`n"
W "$CK/skills/gerrit-review/SKILL.md" "---`nname: gerrit-review`ndescription: dup`n---`nx`n"
W "$CK/agents/bot.md" "---`nname: bot`ndescription: b`nskills: [nope, a2]`n---`nhi`n"
W "$CK/mcp/m.yaml" "command: npx`nargs: [git+https://gitea.example/x.git]`n"
W "$CK/mcp/m2.yaml" "command: uvx`nargs: [--index-url, `"https://PyPI.corp.example/simple`", srv]`n"
W "$CK/mcp/Bad_N.yaml" "type: weird`n"
W "$CK/mcp/m3.yaml" "command: npx`nargs: [-y, 'pkg@^1', --api-key, AbC123xyzQ]`nenv:`n  API_TOKEN: ghp_abcdefgh12345678`n  HOME_DIR: `${HOME}/x`nnot_secret: [args[4]]`n"
W "$CK/rules/empty.md" ''
W "$CK/.gitmodules" "x`n"
[IO.File]::WriteAllBytes("$CK/skills/a2/bin.dat", [byte[]]@(0, 1, 2))
W "$H/.config/agentkit/private-words.txt" "secretword`n"
W "$CK/rules/pw.md" "has SecretWord in it`nand https://other.example/y`n"
Both 'check DIR, many problems' $null $null check $CK
# mcp/*.yaml read without awk (mcp.rs: mcp.awk's yaml mode), kit-rs.exe's own, not kit.ps1's after a 3
if ($script:RsExe) { Check "kit-rs's own: check DIR with mcp/*.yaml" { Rs-Run $true @('check', $CK) } }
Push-Location $CK; Both 'check (here)' $null $null check; Pop-Location
Both 'check, the sources' $null $null check
Both 'check DIR --ci' $null $null check $CK --ci
Both 'check a missing folder' $null $null check (Join-Path $T 'nope')
Both 'check a relative folder' $null $null check ck
Push-Location $T; Both 'check a relative folder (from its parent)' $null $null check ck; Pop-Location
Remove-Item -LiteralPath "$H/.config/agentkit/private-words.txt"
$CB = Join-Path $T 'cb'; W "$CB/kit.yaml" "name: cb`ncontent_hosts: [gitea.example]`n"; W "$CB/skills/b1/SKILL.md" "no header`n"; W "$CB/rules/r.md" "see https://evil.example/x`n"
BothBytes 'check a folder with problems' check $CB
BothBytes 'check a folder without problems' check $TP
BothBytes 'agent: no such agent' agent nope add skill x
BothBytes 'describe --todo' describe --todo
BothBytes 'push --status' push --status
# ---------- agent ----------
$G = "$TEAM/agents/gerrit.md"; $g0 = ReadT $G
$rg = { W $G $g0 }; $rd = { ReadT $G }
Both 'agent add skill (written)' $rg $rd agent gerrit add skill gerrit-workflow
Both 'agent rm skill' $rg $rd agent gerrit rm skill gerrit-review
Both 'agent add skill: one it has' $rg $rd agent gerrit add skill gerrit-review
Both 'agent rm skill: one it has not' $rg $rd agent gerrit rm skill nope
Both 'agent add skill: none in the sources' $rg $rd agent gerrit add skill nope
Both 'agent add: a bad kind' $rg $rd agent gerrit add thing x
Both 'agent: no such agent' $rg $rd agent nope add skill x
Both 'agent: usage' $rg $rd agent gerrit add
Both 'agent: no header' { W $G "just text`n" } $rd agent gerrit add skill gerrit-workflow
Both 'agent delete (git rm or not)' $rg { Test-Path $G } agent gerrit delete
Both 'agent delete: bad name' $rg $rd agent Bad_N delete
W $G $g0
# ---------- describe ----------
$DZ = "$TP/descriptions-zh.txt"; $zrm = { Remove-Item -LiteralPath $DZ -ErrorAction SilentlyContinue }; $zread = { if (Test-Path $DZ) { ReadT $DZ } }
Both 'describe --todo' $zrm $null describe --todo
Both 'describe (written)' $zrm $zread describe skill gerrit-workflow "上游`t的`n說明"
Both 'describe: none' $zrm $zread describe skill nope x
Both 'describe: no text' $zrm $zread describe skill gerrit-workflow
Both 'describe: usage' $zrm $zread describe
Both 'describe --todo --json' $zrm $null describe --todo --json
# ---------- new ----------
$NW = Join-Path $T 'nw'; W "$NW/kit.yaml" "name: nw`n"
$rn = { if (Test-Path "$NW/skills") { Remove-Item -Recurse -Force "$NW/skills" }; if (Test-Path "$NW/mcp") { Remove-Item -Recurse -Force "$NW/mcp" }; if (Test-Path "$NW/rules") { Remove-Item -Recurse -Force "$NW/rules" }; if (Test-Path "$NW/agents") { Remove-Item -Recurse -Force "$NW/agents" }; $s = Join-Path $H '.config/agentkit/state.tsv'; if (Test-Path $s) { W $s (((ReadT $s) -split "`n" | Where-Object { $_ -and -not $_.StartsWith("from`t") }) -join "`n") } }
$ls = { @(Get-ChildItem -LiteralPath $NW -Recurse -File | ForEach-Object { $_.FullName.Substring($NW.Length) + ' ' + (ReadT $_.FullName) }) -join '|' }
Push-Location $NW
foreach ($k in 'skill', 'rule', 'mcp', 'agent') { Both "new $k" $rn $ls new $k zz }
Both 'new: bad name' $rn $ls new skill Bad_N
Both 'new: a name a source has' $rn $ls new skill gerrit-review
Both 'new: usage' $rn $ls new
Both 'new --to nowhere' $rn $ls new skill zz --to nowhere
Both 'new --to team (a source)' $null $null new skill gerrit-review --to team
$FR = Join-Path $T 'fr'; W "$FR/SKILL.md" "---`nname: zz`ndescription: from`n---`nrun scripts/a.sh`n"; W "$FR/scripts/a.sh" "echo`n"; W "$FR/README.md" "r`n"
Both 'new --from' $rn $ls new skill zz --from $FR
Both 'new --from (relative)' $rn $ls new skill zz --from ..\fr
Both 'new --from: missing' $rn $ls new skill zz --from (Join-Path $T 'nofr')
Both 'new --from: a file for a rule' { & $rn; W "$T/r.md" "# r`nrule`n" } $ls new rule zz --from (Join-Path $T 'r.md')
Pop-Location
# ---------- push --status ----------
Both 'push --status: none' $null $null push --status
Both 'push --status --json: none' $null $null push --status --json
Both 'push --to nowhere' $null $null push --to nowhere --dry-run
Both 'push --status --bg' $null $null push --status --bg
Both 'push --bg' $null $null push --bg
# the Stop hook's push --auto --bg (kit.ps1's Push-AutoBg starts it): its words in push/auto.log, kit-rs.exe's own on Windows
if ($OnWindows) {
    $PS = Join-Path $H '.config/agentkit/push'
    $plog = { if (Test-Path -LiteralPath "$PS/auto.log") { (ReadT "$PS/auto.log") -replace '(?m)^== \d{4}-\d\d-\d\d \d\d:\d\d:\d\d$', '== T' } else { 'none' } }
    Both 'push --auto --bg: auto.log' { Remove-Item -LiteralPath "$PS/auto.stamp", "$PS/auto.log" -ErrorAction SilentlyContinue } $plog push --auto --bg
    Both 'push --auto --bg: throttled, in auto.log' { Remove-Item -LiteralPath "$PS/auto.log" -ErrorAction SilentlyContinue } $plog push --auto --bg
    Both 'push --auto --bg --json' { Remove-Item -LiteralPath "$PS/auto.stamp", "$PS/auto.log" -ErrorAction SilentlyContinue } $plog push --auto --bg --json
    Both 'push --auto --bg: a log past 100 kB goes to auto.log.old' { Remove-Item -LiteralPath "$PS/auto.stamp", "$PS/auto.log.old" -ErrorAction SilentlyContinue; W "$PS/auto.log" ('x' * 100001) } { "$(& $plog)|$((Get-Item -LiteralPath "$PS/auto.log.old").Length)" } push --auto --bg
    if ($script:RsExe) { Check "kit-rs's own: push --auto --bg" { Rs-Run $true @('push', '--auto', '--bg') } }
}
Both 'push --status --to a folder' $null $null push --status --to $TEAM
Both 'push --status --to a folder\' $null $null push --status --to "$TEAM\"
# ---------- channel say --file ----------
Push-Location $T
W "$T/f.txt" "x`n"
Both 'channel say --file: missing' $null $null channel say qt 'hi' --file nofile.txt
Both 'channel say --file: a folder' $null $null channel say qt 'hi' --file ck
Pop-Location
# ---------- tab resume ----------
Both 'tab resume: usage' $null $null tab resume
Both 'tab resume: no such tab' $null $null tab resume t77
Both 'tab resume: --json no such tab' $null $null tab resume t77 --json
BothBytes 'tab resume: --json no such tab (its JSON on stdout, the words on stderr, each in its order)' tab resume t77 --json
Both 'tab resume: far' $null $null tab resume m/t1
} catch { Stopped $_ } finally { Done }
