. (Join-Path $PSScriptRoot "../lib.ps1")
try {
Kit init $TEAM
# check, agent, describe, new, push --status, channel say --file, tab resume (#291, kit.cmd hands them to kit-rs.exe): each
# twice, kit.ps1 (KIT_RS=off: it hands them over too) then kit-rs.exe (KIT_RS set; it saying 3: kit.ps1 again), SETUP before each; both streams, rc and AFTER's the same
function Both([string]$label, [scriptblock]$setup, [scriptblock]$after) {
    $a = @($args); $keep = $script:RsExe
    if ($setup) { & $setup }; $script:RsExe = ''; $kr = $env:KIT_RS; $env:KIT_RS = 'off'; try { Kit @a } finally { $env:KIT_RS = $kr }; $po = $out; $pr = $rc; $pa = if ($after) { & $after } else { '' }
    if ($setup) { & $setup }; $script:RsExe = $keep; if (-not (Rs-Run $true $a)) { Kit @a }; $ro = $out; $rr = $rc; $ra = if ($after) { & $after } else { '' }
    $same = ($po -ceq $ro) -and ($pr -eq $rr) -and ("$pa" -ceq "$ra")
    Check "same: $label" { $same }
    if (-not $same) { [Console]::WriteLine("  ps($pr): $($po -replace "`n", '⏎')`n  rs($rr): $($ro -replace "`n", '⏎')`n  ps files: $("$pa" -replace "`n", '⏎')`n  rs files: $("$ra" -replace "`n", '⏎')") }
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
W "$CK/rules/empty.md" ''
W "$CK/.gitmodules" "x`n"
[IO.File]::WriteAllBytes("$CK/skills/a2/bin.dat", [byte[]]@(0, 1, 2))
W "$H/.config/agentkit/private-words.txt" "secretword`n"
W "$CK/rules/pw.md" "has SecretWord in it`nand https://other.example/y`n"
Both 'check DIR, many problems' $null $null check $CK
Push-Location $CK; Both 'check (here)' $null $null check; Pop-Location
Both 'check, the sources' $null $null check
Both 'check DIR --ci' $null $null check $CK --ci
Both 'check a missing folder' $null $null check (Join-Path $T 'nope')
Both 'check a relative folder' $null $null check ck
Push-Location $T; Both 'check a relative folder (from its parent)' $null $null check ck; Pop-Location
Remove-Item -LiteralPath "$H/.config/agentkit/private-words.txt"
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
Both 'tab resume: far' $null $null tab resume m/t1
} catch { Stopped $_ } finally { Done }
