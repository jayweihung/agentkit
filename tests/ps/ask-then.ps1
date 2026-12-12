. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# ---------- kit pending add --then, Herdr's notice.kit-ask, the Stop hook on its last words (kit 0.32.34, kit api 1.63, #256) ----------
# A fake hc that keeps hc doc set's document (on stdin). tests/sh/ask-then.sh has the rest, with both kits.
foreach ($v in 'HC_TERMINAL_ID', 'KIT_TAB', 'CLAUDECODE') { Remove-Item "env:$v" -ErrorAction SilentlyContinue }
$FH = Join-Path $T 'fakehc'; $KC = Join-Path $H '.config/agentkit'; $PD = Join-Path $KC 'notes/pending'
W "$FH/fake.ps1" @'
if ($args[0] -ne 'doc') { exit 0 }
[IO.File]::WriteAllText((Join-Path $env:FH 'doc'), [Console]::In.ReadToEnd())
exit 0
'@
# (Windows: only its first word; Windows PowerShell's -File takes the last one, "-", for a parameter's name and stops)
if ($OnWindows) { W "$FH/bin/hc.cmd" "@`"$Exe`" -NoProfile -ExecutionPolicy Bypass -File `"$FH\fake.ps1`" %1`r`n" }
else { W "$FH/bin/hc" "#!/bin/sh`nexec '$Exe' -NoProfile -File '$FH/fake.ps1' `"`$@`"`n"; & chmod +x "$FH/bin/hc" }
$env:FH = $FH; $env:PATH = (Join-Path $FH 'bin') + $sep + $env:PATH
Kit pending add --no-task t '要你同意：上線新版' --id q1 --keep --choice 好 --then '新版會在 5 分鐘內上線'; $r1 = $rc
Kit pending add --no-task t '要你看：沒寫按了之後' --id q2 --keep --choice 好
Kit pending; $o1 = $out
KitJ pending --json; $p = @{}; foreach ($x in @(($out | ConvertFrom-Json).pending)) { $p[$x.id] = $x }
Check 'pending add --then: a TAB then line, 按了之後 in kit pending, then in --json (null without)' { $r1 -eq 0 -and (ReadT "$PD/q1").Contains("`tthen`t新版會在 5 分鐘內上線`n") -and $o1.Contains('  按了之後：新版會在 5 分鐘內上線') -and $p['q1'].then -ceq '新版會在 5 分鐘內上線' -and $null -eq $p['q2'].then }
Check 'pending add: hc doc set notice.kit-ask (id@since, 有 2 件要你做: q1 was asked just before, the question, task, ask)' { $d = (ReadT "$FH/doc") | ConvertFrom-Json
    $d.id -ceq "q2@$($p['q2'].since)" -and $d.title -ceq '有 2 件要你做' -and $d.body -ceq '要你看：沒寫按了之後' -and $null -eq $d.task -and $d.ask -ceq 'q2' }
W "$KC/tabs/t9/tab.tsv" "agent`tops`n"
$tr = Join-Path $T 'tr.jsonl'
function Said([string]$s) { W $tr ('{"type":"assistant","message":{"content":[{"type":"text","text":' + ($s | ConvertTo-Json) + '}]}}' + "`n") }
function Hook { $env:HC_TERMINAL_ID = 't9'; try { $script:out = (('{"session_id":"s","transcript_path":' + ($tr | ConvertTo-Json) + '}') | & $Exe -NoProfile -ExecutionPolicy Bypass -File $Kit task stopcheck --hook 2>$null | ForEach-Object { "$_" }) -join "`n" } finally { Remove-Item env:HC_TERMINAL_ID }; $script:out }
Said "還在等你：`n1. q1`n2. q2"; $h1 = Hook; $h2 = Hook
Said '要你決定要不要上線 A 版。'; $h3 = Hook
Said '請在手機『找我的』最上面那題 q1 按『同意』，按了之後新版就會上線，大約五分鐘後可以看。'; $h4 = Hook
Check 'stopcheck --hook: question names listed: blocked once; asks jay with no question of this tab: blocked once; one explained: not' {
    ($h1 | ConvertFrom-Json).reason.StartsWith('站長看不懂只列題名：') -and -not $h2 -and ($h3 | ConvertFrom-Json).reason.StartsWith('要站長做的事掛成題目') -and -not $h4 }
} catch { Stopped $_ } finally { Done }
