. (Join-Path $PSScriptRoot "../lib.ps1")
try {
Kit init $TEAM
# #291 Windows C: list, list --json, push --to, pending add, office mine (kit status --with mine): done by kit-rs.exe on Windows
# (none given back to kit.ps1); pending add|done with the questions on office.conf's tasks= machine: kit.ps1's Pend-Far, Task-Far
# over hc exec (a fake hc here). Both: twice, kit.ps1 (KIT_RS=off) then kit-rs.exe, SETUP before each; both streams, rc and
# AFTER's the same, and kit-rs.exe's own (not a 3). Own: what kit.ps1 does not do (kit office mine here): kit-rs.exe's alone.
$script:Norm = $null
function Both([string]$label, [scriptblock]$setup, [scriptblock]$after) {
    $a = @($args); $keep = $script:RsExe
    if ($setup) { & $setup }; $script:RsExe = ''; $kr = $env:KIT_RS; $env:KIT_RS = 'off'; try { Kit @a } finally { $env:KIT_RS = $kr }; $po = $out; $pr = $rc; $pa = if ($after) { & $after } else { '' }
    if ($setup) { & $setup }; $script:RsExe = $keep; $own = Rs-Run $true $a; if (-not $own) { Kit @a }; $ro = $out; $rr = $rc; $ra = if ($after) { & $after } else { '' }
    if ($script:Norm) { $po = & $script:Norm $po; $ro = & $script:Norm $ro }
    $same = (Same-Out $po $ro) -and ($pr -eq $rr) -and ("$pa" -ceq "$ra") -and (-not $script:RsExe -or ($own -and $rr -ne 3))   # (Same-Out: 2>&1's order aside)
    Check "same: $label" { $same }
    if (-not $same) { [Console]::WriteLine("  ps($pr): $($po -replace "`n", '⏎')`n  rs($rr, own $own): $($ro -replace "`n", '⏎')`n  ps files: $("$pa" -replace "`n", '⏎')`n  rs files: $("$ra" -replace "`n", '⏎')") }
}
function Own([string]$label, [bool]$err, [scriptblock]$ok) { # kit-rs.exe ARGS alone (no kit.ps1 to compare with): not a 3, OK true of $out, $rc
    if (-not $script:RsExe) { return }
    $own = Rs-Run $err @($args)
    # (worked out here, not in Check's block: Check has an $ok of its own, which & $ok there would run)
    $good = $own -and $(try { [bool](& $ok) } catch { $false })
    Check "kit-rs.exe's own: $label" { $good }
    if (-not $good) { [Console]::WriteLine("  rs($rc, own $own): $($out -replace "`n", '⏎')") }
}
$C = Join-Path $H '.config/agentkit'; $TD = Join-Path $C 'notes/tasks'; $PD = Join-Path $C 'notes/pending'
# ---------- office mine (kit status --with mine): kit.ps1 has none here (it says to run it where the cards are) ----------
Own 'office mine --clear without a name: usage' $true { $rc -eq 1 -and $out.Contains('kit: 用法：kit office say') } office mine --clear
Own 'office mine --clear a bad name' $true { $rc -eq 1 -and $out.Contains('編號只能有英文字母、數字、: . _ -：a b') } office mine --clear 'a b'
Own 'office mine --bogus: usage, as JSON too' $false { $rc -eq 1 -and $out.StartsWith('{"error": {"code": "usage", "message": "用法：kit office say') } office mine --bogus --json
Own 'office mine --clear q1 --json' $false { $rc -eq 0 -and $out -ceq '{"cleared": "q1"}' -and (ReadT "$TD/mine-cleared.tsv") -cmatch "^[0-9]+`t`tq1`n\z" } office mine --clear q1 --json
Own 'office mine --clear q2' $true { $rc -eq 0 -and $out -ceq '清掉了：q2（kit office mine --cleared 看）' } office mine --clear q2
Own 'office mine --cleared --json' $false { $rc -eq 0 -and $out -cmatch '^\{"cleared": \[\{"id": "q2", "at": [0-9]+000, "tab": ""\}, \{"id": "q1", ' } office mine --cleared --json
[void](New-Item -ItemType Directory -Force -Path $PD)
W "$PD/exp1" "`n`n$T`n1700000000`n驗收：舊的`n`n`n`n通過`n要改`n`tdefault`t通過`n`tauto`t1700000000`n"
Own 'office mine --json: a --default whose time came answered first (kit-rs.exe pending answer), not listed' $false { $rc -eq 0 -and $out.StartsWith('{') -and -not $out.Contains('exp1') -and -not (Test-Path -LiteralPath "$PD/exp1") } office mine --json
Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB -ErrorAction SilentlyContinue
# a question's file, line 4 (since: the second it was asked) and 6 (up: the processes above kit, kit.ps1 one more powershell than
# kit-rs.exe run straight) left out; gone: '-'
function PendF([string]$id) { $f = Join-Path $PD $id; if (-not (Test-Path -LiteralPath $f)) { return '-' }; $l = @((ReadT $f).Split("`n")); for ($i = 0; $i -lt $l.Count; $i++) { if ($i -eq 3 -or $i -eq 5) { $l[$i] = '#' } }; $l -join "`n" }
$Gone = { Remove-Item -LiteralPath (Join-Path $PD 'k1'), (Join-Path $PD 'n1'), (Join-Path $PD 'p1') -ErrorAction SilentlyContinue }
# ---------- pending add here ----------
Both 'pending add --keep' $Gone { PendF 'k1' } pending add --keep --id k1 '要你同意：上線'
Both 'pending add, no agent above (Windows: kit-rs.exe looks itself)' $Gone { PendF 'n1' } pending add --id n1 '要你看：設定'
Both 'pending add --pid (this test''s own process: alive, its start, the ones above it)' $Gone { PendF 'p1' } pending add --pid "$PID" --id p1 --choice 好 --choice 不要 '要你按：選一個'
Both 'pending add --pid a process that is not there' $null { PendF 'p2' } pending add --pid 999999 --id p2 'x'
Both 'pending add: no words' $null $null pending add --id p3
Both 'pending add --keep --pid: usage' $null $null pending add --keep --pid "$PID" 'x'
Both 'pending add --task a card that is not there' $null $null pending add --task 77 'x'
# ---------- the questions on another machine (office.conf tasks=): sent there over hc exec ----------
$FH = Join-Path $T 'fakehc'
W "$FH/fake.ps1" "[IO.File]::AppendAllText((Join-Path `$env:FH 'log'), ((@(`$args) | ForEach-Object { [string]`$_ }) -join '|') + `"``n`", (New-Object Text.UTF8Encoding `$false)); if (`$env:FHRC) { [Console]::Error.WriteLine('no route'); exit [int]`$env:FHRC }; `$i = [array]::IndexOf(@(`$args), '--'); [Console]::Out.WriteLine('there: ' + ((@(`$args)[(`$i + 2)..(`$args.Count - 1)]) -join ' ')); exit 0`n"
if ($OnWindows) { W "$FH/bin/hc.cmd" "@`"$Exe`" -NoProfile -ExecutionPolicy Bypass -File `"$FH\fake.ps1`" %*`r`n" }
else { W "$FH/bin/hc" "#!/bin/sh`nexec '$Exe' -NoProfile -File '$FH/fake.ps1' `"`$@`"`n"; & chmod +x "$FH/bin/hc" }
$env:FH = $FH; $noHc = $env:PATH; $env:PATH = (Join-Path $FH 'bin') + $sep + $env:PATH
W "$C/office.conf" "tasks=mac`nmachine=winbox`n"
$Log = { $f = Join-Path $FH 'log'; $x = if (Test-Path -LiteralPath $f) { (ReadT $f) } else { '' }; Remove-Item -LiteralPath $f -ErrorAction SilentlyContinue; $x }
$Clear = { Remove-Item -LiteralPath (Join-Path $FH 'log') -ErrorAction SilentlyContinue; Remove-Item env:FHRC -ErrorAction SilentlyContinue }
# (the ones with words past ASCII: kit-rs.exe's alone, expected values written out. kit.ps1, frozen, hands pending to kit-rs.exe on
# Windows; its own Pend-Far gives hc's words past ASCII mangled (好 came out as ?n), so it is not compared there)
function OwnHc([string]$label, [scriptblock]$setup, [scriptblock]$ok) { # kit-rs.exe ARGS alone, SETUP first; OK of $out, $rc, $lg (hc's log)
    if (-not $script:RsExe) { return }
    & $setup; $own = Rs-Run $true @($args); $script:lg = & $Log
    $good = $own -and $(try { [bool](& $ok) } catch { $false })
    Check "kit-rs.exe's own: $label" { $good }
    if (-not $good) { [Console]::WriteLine("  rs($rc, own $own): $($out -replace "`n", '⏎')`n  hc log: $($script:lg -replace "`n", '⏎')") }
}
OwnHc 'pending add, the questions there: sent (--pid dropped, --in t3 and a page here made this machine''s)' $Clear { $rc -eq 0 -and $out -ceq ('there: pending add --id f1 --in winbox/t3 --page winbox:' + (Join-Path (Get-Location).ProviderPath 'pg.html') + ' --page https://x.example/a --choice 好 要你看：那邊') -and $script:lg.Contains('|--choice|好|要你看：那邊') -and -not (Test-Path -LiteralPath "$PD/f1") } pending add --id f1 --pid "$PID" --in t3 --page 'pg.html' --page 'https://x.example/a' --choice 好 '要你看：那邊'
OwnHc 'pending add -- words there' $Clear { $rc -eq 0 -and $out -ceq 'there: pending add --id f2 -開頭的話' -and $script:lg.Contains('|-開頭的話') } pending add --id f2 -- '-開頭的話'
Both 'pending add, a word without its value: said here' $Clear $Log pending add --id
Both 'pending done of one not here: sent' $Clear $Log pending done f1
OwnHc 'pending done of one kept here: done here' { & $Clear; W "$PD/h1" "`n`n`n1`n留在這台`n`n`n`n" } { $rc -eq 0 -and $out -ceq "拿掉了：h1`nthere: event ask h1 withdrawn --note 題目收掉了，沒回答（kit pending done，不是在格子裡收的：面板、手機或終端機）" -and -not (Test-Path -LiteralPath "$PD/h1") } pending done h1
Both 'pending done of a bad name: said here' $Clear $Log pending done '../x'
Both 'pending add, hc exec fails there: unreachable, nothing written' { & $Clear; $env:FHRC = '5' } $Log pending add --id f3 '要你看：連不到'
Remove-Item env:FHRC -ErrorAction SilentlyContinue
W "$C/office.conf" "tasks=mac`n"
Both 'pending add, tasks= without machine=: said' $Clear $Log pending add --id f4 'x'
$env:PATH = $noHc; Remove-Item -LiteralPath "$C/office.conf" -ErrorAction SilentlyContinue
# ---------- list, list --json, push ----------
Kit add skill gerrit-review; Kit add mcp gerrit
W "$TEAM/skills/quote/SKILL.md" "---`nname: quote`ndescription: 中文 `"引號`" \ 和`ttab`nrequires: [node>=18, python]`n---`nrun node x.mjs and pip install y`n"
W "$TEAM/skills/quote/package.json" "{`"dependencies`": {`"left-pad`": `"^1.3.0`"}, `"engines`": {`"node`": `">=20.1`"}}`n"
W "$TEAM/skills/quote/requirements.txt" "requests>=2.0`ngit+https://x/y`n"
W "$TEAM/rules/headed.md" "note`r`n# 標題 one`r`n"
W "$TEAM/plugins/pl/.claude-plugin/plugin.json" "{`"name`": `"pl`", `"description`": `"a \`"plugin\`" é`"}`n"
W "$TEAM/plugins/pl/skills/s1/SKILL.md" "---`nname: s1`ndescription: s`n---`n"
W "$TEAM/plugins/pl/commands/c1.md" "x`n"; W "$TEAM/plugins/pl/hooks/h.json" "{`"command`": `"node x.js`"}`n"
W "$TEAM/plugins/pl/.mcp.json" "{`"mcpServers`": {`"m1`": {}, `"m2`": {}}}`n"
W "$TEAM/descriptions-zh.txt" "skill:quote`tnothash`t不對的`n"
Both 'list' $null $null list
Both 'list --json' $null $null list --json
# (the list quoted: unquoted, PowerShell makes a,b,c an array and hands it on as "a b c")
Both 'list --json --fields summary,items.name,items.status' $null $null list --json --fields 'summary,items.name,items.status'
Both 'list --json --fields sources,blocked' $null $null list --json --fields 'sources,blocked'
Both 'list --json --fields bad' $null $null list --json --fields nope
Both 'list --json --pid x' $null $null list --json --pid x
Both 'list --json --bogus' $null $null list --json --bogus
$HD = Join-Path $T 'here'; W "$HD/CLAUDE.md" "# here rule`n"; W "$HD/.claude/skills/hs/SKILL.md" "---`nname: hs`ndescription: here skill`n---`n"
W "$HD/.mcp.json" "{`"mcpServers`": {`"hm`": {}}}`n"; W "$HD/AGENTS.md" "x`n"
Both 'list --json --dir' $null $null list --json --dir $HD
Both 'list --json --dir --pid (not an agent)' $null $null list --json --dir $HD --pid "$PID"
Both 'list --json --dir missing' $null $null list --json --dir (Join-Path $T 'nohere')
# a git source: version ids, a change kit push would send (dirty_since, changed)
& git -C $TEAM init -q; & git -C $TEAM add -A; & git -C $TEAM -c user.name=t -c user.email=t@t commit -qm init
W "$TEAM/rules/headed.md" "# 標題 two`n"
Both 'list --json (git source, a change)' $null $null list --json
Remove-Item -Recurse -Force (Join-Path $TEAM '.git'), "$TEAM/skills/quote", "$TEAM/rules/headed.md", "$TEAM/plugins", "$TEAM/descriptions-zh.txt"
Remove-Item -LiteralPath "$H/.config/agentkit/unsent.tsv" -ErrorAction SilentlyContinue

# ---------- push ----------
$P = Join-Path $T 'pushc'; $DAY = Get-Date -Format yyyyMMdd
function Fresh([string]$mode) { # a clone with origin (a bare repo), a rule changed and a file that is not an item
    Pop-Location -ErrorAction SilentlyContinue; Remove-Item -Recurse -Force $P -ErrorAction SilentlyContinue
    $script:W = Join-Path $P 'work'; $o = Join-Path $P 'remote/acme/team.git'
    & git -c init.defaultBranch=main init -q --bare $o; & git -c init.defaultBranch=main init -q $W
    W "$W/kit.yaml" ("name: team`n" + $(if ($mode) { "push: $mode`n" }))
    W "$W/rules/base.md" "Be kind.`n"
    & git -C $W config user.name tester; & git -C $W config user.email me@corp.example
    & git -C $W add -A; & git -C $W commit -qm init; & git -C $W remote add origin $o
    & git -C $W push -q origin main 2>$null; & git -C $W fetch -q origin 2>$null; & git -C $W remote set-head origin main
    W "$W/rules/base.md" "Be kind, always.`n"; W "$W/rules/new.md" "New.`n"; W "$W/notes.txt" "x`n"
    Push-Location $W
}
function Heads { "$(@(& git --git-dir=(Join-Path $P 'remote/acme/team.git') for-each-ref '--format=%(refname:short) %(subject)' refs/heads) -join ';') $(& git -C $W status --porcelain | Sort-Object)" }
Both 'push --dry-run' { Fresh '' } { Heads } push --dry-run
# (--json: the words on stderr, the JSON on stdout, in either order as PowerShell reads the two; the lines compared sorted)
$script:Norm = { param($x) (@($x -split "`n") | Sort-Object) -join "`n" }
Both 'push --dry-run --json' { Fresh '' } { Heads } push --dry-run --json
$script:Norm = $null
Both 'push (pr, no token, origin a folder)' { Fresh '' } { Heads } push
Both 'push --json (pr)' { Fresh '' } { Heads } push --json
Both 'push --to (a folder) --dry-run' { Fresh '' } { Heads } push --to "$P\work" --dry-run
Both 'push --to nope' { Fresh '' } $null push --to nope
Both 'push direct' { Fresh 'direct' } { Heads } push
Both 'push direct --json' { Fresh 'direct' } { Heads } push --json
Both 'push bad mode' { Fresh 'maybe' } $null push --dry-run
Both 'push nothing to send' { Fresh ''; & git -C $W checkout -q -- .; Remove-Item rules/new.md, notes.txt } { Heads } push
Both 'push --status' $null $null push --status
Both 'push --status --json' $null $null push --status --json
W "$W/rules/hook.md" "x`n"; W "$W/.git/hooks/pre-commit" "#!/bin/sh`necho no from the hook`nexit 1`n"
# (git's own "LF will be replaced by CRLF" warnings left out: Git for Windows says it at git add and, when the index entry is
# racily clean, at git commit again, as the clock goes; kit's words are the rest)
$script:Norm = { param($x) (@($x -split "`n") | Where-Object { $_ -notmatch "^kit:   warning: in the working copy of '.*', LF will be replaced by CRLF" }) -join "`n" }
Both 'push: a commit hook says no' { W "$W/rules/hook.md" "x`n" } { Heads } push
$script:Norm = $null
Pop-Location
# push --auto: each source through kit-rs.exe itself (no kit.ps1)
$env:KIT_PUSH_AUTO = '1'
if ($OnWindows -and $script:RsExe) { Check "kit-rs.exe's own: push --auto --force --json" { (Rs-Run $true @('push', '--auto', '--force', '--json')) -and $rc -eq 0 -and $out.Contains('"throttled": false') } }
Remove-Item env:KIT_PUSH_AUTO
} catch { Stopped $_ } finally { Done }
