. (Join-Path $PSScriptRoot "../lib.ps1")
$env:TASK_ACTMANY = '1000'   # the cards here gather many actions; the reminder (#90) is checked in tests/sh/task.sh
try {
. Task-Setup
# ---------- structured waits and one event inlet: kit task act --wait, kit event, patrol (kit 0.31.0, kit api 1.38) ----------
# tests/sh/task.sh has the rest, with both kits (the same output)
Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB -ErrorAction SilentlyContinue
W "$TK/conf/tabs/t6/tab.tsv" "agent`tci6`n"
Kit pending add --no-task t --keep --id a1 '要你同意：上線'; $env:PATH = $withHc; Kit pending answer a1 '好，上吧'; $env:PATH = $noHc   # (an ask event once, as tests/ps/task.ps1's: not unwired below)
KitJ task new '等事件' --json; $e = (J).id
$env:HC_TERMINAL_ID = 't6'; Kit task take $e
KitJ task act $e 'CI 綠了就合併' --wait ci:34F3AC7DEADBEEF --json; $j1 = J
Kit task act $e 'PR 合併後部署'; Kit task act $e 2 --wait pr:5550 --eta 5; $o2 = $out
$env:KIT_TAB = 't6'; Kit pending add --no-task t --keep --id q9 '要不要上線'; Remove-Item env:KIT_TAB   # (the question is there: a wait still to come, #188 lists one for no question; first: an ask: no one answers is refused, 0.32.40)
Kit task act $e '等回答' --wait ask:q9; Kit task act $e '等 qa 看完'
Kit task act $e '審查過了就發' --wait review:ABCDEF1234567 --eta 30
Kit task stopcheck; $o3 = $out; Remove-Item env:HC_TERMINAL_ID
$wl = @((ReadT "$TD/$e.tsv").Split("`n") | Where-Object { $_.Split("`t").Count -ge 6 -and $_.Split("`t")[1] -ceq 'wait' } | ForEach-Object { $c = $_.Split("`t"); $x = $c[5].Split('|'); "$($c[4]) $($x[0]):" + $(if ($x[1]) { [long]$x[1] - [long]$c[0] } else { 'none' }) })
Check 'task act --wait: a wait line (a sha in lowercase; eta: ci 40 minutes, --eta, ask none); K --wait on one there; stopcheck: a wait still to come does not block, 等 without --wait: told' { $j1.k -eq 1 -and $o2 -ceq "任務 #$e 的行動 #2 等 pr:5550，預計 5 分鐘內" -and ($wl -join ',') -ceq 'ci:34f3ac7deadbeef 1:2400,pr:5550 2:300,ask:q9 3:none,review:abcdef1234567 5:1800' -and $o3 -ceq "任務 #$e 還有：行動 #4 等 qa 看完（要等什麼就用 kit task act $e 4 --wait 種類:鍵 記下來，到了會叫醒你）" }
KitJ task show $e --json; $j = J; $w = $j.acts[0].wait
Check 'task show --json: an act''s wait: kind, key, since, eta, met, progress; none: null' { (Keys $j.acts[0]) -ceq 'k,text,agent,after,done,proof,at,wait,now' -and (Keys $w) -ceq 'kind,key,since,eta,met,progress' -and $null -eq $w.progress -and $w.kind -ceq 'ci' -and $w.key -ceq '34f3ac7deadbeef' -and ($w.eta - $w.since) -eq 2400000 -and $null -eq $w.met -and $null -eq $j.acts[2].wait.eta -and $null -eq $j.acts[3].wait }
# patrol: overdue, a time come, unwired (ask: kit pending answer above sent one)
$x = [long](@(Get-ChildItem -LiteralPath $TD -File | Where-Object { $_.Name -cmatch '^[0-9]+\.tsv\z' } | ForEach-Object { [long]$_.BaseName } | Sort-Object)[-1]) + 1
$p = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 3600; $q = $p + 600
W "$TD/$x.tsv" "$p`tnew`t`t`t巡邏等待`tweb`n$p`ttake`tci6`tt6`t`t`n$p`tact`tci6`tt6`t等 review`t|`n$p`twait`tci6`tt6`treview:1234567`t1|$q`n$p`tact`tci6`tt6`t到點`t|`n$p`twait`tci6`tt6`ttime:$q`t2|$q`n"
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; KitJ office patrol --json; $j = J; $env:PATH = $noHc
$od = @($j.stuck | Where-Object { $_.why -ceq 'overdue' })
Check 'office patrol --json: overdue (k, kind:key, minutes over), unwired; a time come: met, a notice, woken' { $od.Count -eq 1 -and $od[0].id -eq $x -and $od[0].since -eq ($q * 1000) -and $od[0].k -eq 1 -and $od[0].wait -ceq 'review:1234567' -and $od[0].over -eq 50 -and (@($j.unwired) -join ',') -ceq 'ci,pr,review' -and (ReadT "$TD/$x.tsv").Contains("`tmet`t`t`t`t2|time`n") -and (@(Log) -join "`n") -cmatch "t6 \[#web #$x\] 等的時間到了（[0-9]{2}:[0-9]{2}）→ 行動 #2：到點" }
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; Kit office patrol --nudge; Kit office patrol --nudge --idle 0; $env:PATH = $noHc
Check 'office patrol --nudge: an overdue wait said to whose it is, once a wait' { @(Log | Where-Object { $_.Contains('巡邏：等 review:1234567') }).Count -eq 1 -and @(Log | Where-Object { $_.EndsWith("t6 [#web #$x] 巡邏：等 review:1234567 過了預計時間（行動 #1），現在卡在哪？") }).Count -eq 1 }
# idle (kit 0.31.4): not when every action not done waits for its event (not met, not past its eta; ask:/on: with no eta too)
$y = $x + 1; $p = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 10800; $q = $p + 600; $r = $p + 14400
W "$TD/$y.tsv" "$p`tnew`t`t`t全在等`tweb`n$p`ttake`tci9`tt9`t`t`n$p`tact`tci9`tt9`t等簽`t|`n$p`twait`tci9`tt9`task:sign-accept`t1|`n$p`tact`tci9`tt9`t等部署`t|`n$p`twait`tci9`tt9`ton:y-deploy`t2|$r`n"
W "$TD/$($y + 1).tsv" "$p`tnew`t`t`t一個沒在等`tweb`n$p`ttake`tci9`tt9`t`t`n$p`tact`tci9`tt9`t等簽`t|`n$p`twait`tci9`tt9`task:sign-two`t1|`n$p`tact`tci9`tt9`t寫說明`t|`n"
W "$TD/$($y + 2).tsv" "$p`tnew`t`t`t等過頭`tweb`n$p`ttake`tci9`tt9`t`t`n$p`tact`tci9`tt9`t等升級`t|`n$p`twait`tci9`tt9`ton:y-late`t1|$q`n"
KitJ office patrol --json; $j = J
$wy = { param($k) (@($j.stuck | Where-Object { $_.why -ceq $k -and $_.id -ge $y -and $_.id -le $y + 2 } | ForEach-Object { [long]$_.id } | Sort-Object) -join ',') }
Check 'office patrol: idle not when every action not done waits (ask: no eta, on: before its eta); one not waiting: idle; past its eta: idle and overdue' { (& $wy 'idle') -ceq "$($y + 1),$($y + 2)" -and (& $wy 'overdue') -ceq "$($y + 2)" }
# kit event
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; KitJ event ci 34F3AC7DEADBEEF0011 ok --note '全綠' --json; $j = J; Kit event review abcdef1 ok; $o2 = $out; $env:PATH = $noHc
KitJ event pr 9999 merged --json; $j3 = J
$el = @((ReadT "$TD/events.tsv").TrimEnd("`n").Split("`n"))
Check 'event: kept, the wait met (a met line, a notice), woken; a shorter sha meets a longer wait; no match: matched []' { $j.key -ceq '34f3ac7deadbeef0011' -and @($j.matched).Count -eq 1 -and $j.matched[0].id -eq $e -and $j.matched[0].k -eq 1 -and $j.matched[0].agent -ceq 'ci6' -and $j.matched[0].tab -ceq 't6' -and $j.matched[0].sent -eq $true -and (ReadT "$TD/$e.tsv").Contains("`tmet`t`t`t全綠`t1|ok`n") -and (ReadT "$TD/$e.tsv").Contains("`tnotice`t`t`t事件：ci 34f3ac7 綠 → 叫醒 ci6（行動 1）`tci6`n") -and (@(Log) -join "`n").Contains("t6 [#my-repo #$e] 等的事到了：ci 34f3ac7 綠（全綠） → 行動 #1：CI 綠了就合併") -and $o2 -ceq "記下事件：review abcdef1 綠`n  任務 #$e 行動 #5（ci6）：審查過了就發（送給 t6）" -and @($j3.matched).Count -eq 0 -and $el[-1].Split("`t")[1] -ceq 'pr' -and $el[-3].Split("`t")[2] -ceq '34f3ac7deadbeef0011' }
KitJ task show $e --json; $j = J; $env:HC_TERMINAL_ID = 't6'; Kit task stopcheck; $o2 = $out; Remove-Item env:HC_TERMINAL_ID
Check 'task show --json: met at, result, note; stopcheck: a met wait blocks' { (Keys $j.acts[0].wait.met) -ceq 'at,result,note' -and $j.acts[0].wait.met.result -ceq 'ok' -and $j.acts[0].wait.met.note -ceq '全綠' -and $j.acts[0].done -eq $false -and $o2.Contains("任務 #$e 還有：行動 #1 CI 綠了就合併（等的 ci:34f3ac7deadbeef 到了：ok，全綠）") }
$env:KIT_TAB = 't6'; Kit pending add --no-task t --keep --id q9 '要不要上線'; Remove-Item env:KIT_TAB
$env:PATH = $withHc; Kit pending answer q9 '上線'; $env:PATH = $noHc
Check 'pending answer: the action waiting on it (--wait ask:ID): met, woken' { (ReadT "$TD/$e.tsv").Contains("`tmet`t`t`t上線`t3|answered`n") -and (@(Log) -join "`n").Contains("t6 [#my-repo #$e] 等的事到了：ask q9 answered（上線） → 行動 #3：等回答") }
$n0 = (ReadT "$TD/$e.tsv").Length; $n1 = (ReadT "$TD/events.tsv").Length; $bad = 0
foreach ($a in @(@('event', 'ci', '123abc', 'ok'), @('event', 'ci', 'zzzzzzz', 'ok'), @('event', 'time', '1700000000', 'ok'), @('event', 'ci', 'abcdef1', 'OK'), @('event', 'ci', 'abcdef1'), @('event', 'pr', '012', 'ok'), @('event', 'ask', '.x', 'answered'), @('event', 'ci', 'abcdef1', 'ok', 'extra'),
        @('task', 'act', "$e", 'x', '--wait', 'ci'), @('task', 'act', "$e", 'x', '--wait', 'foo:1'), @('task', 'act', "$e", 'x', '--wait', 'time:25:00'), @('task', 'act', "$e", 'x', '--wait', 'time:10:00', '--eta', '3'), @('task', 'act', "$e", 'x', '--eta', '3'), @('task', 'act', "$e", '1', 'done', '--wait', 'pr:1'), @('task', 'act', "$e", '9', '--wait', 'pr:1'))) {
    Kit @a; if ($rc -ne 0) { $bad++ }
}
KitJ event ci 12 ok --json; $j = J
Check 'event, --wait: bad keys, kinds, results, words, --eta: refused (usage), nothing written' { $bad -eq 15 -and $j.error.code -ceq 'usage' -and (ReadT "$TD/$e.tsv").Length -eq $n0 -and (ReadT "$TD/events.tsv").Length -eq $n1 }
$env:HC_TERMINAL_ID = 't6'; Kit task act $e '定時' --wait time:23:59; Remove-Item env:HC_TERMINAL_ID
$c = @((ReadT "$TD/$e.tsv").TrimEnd("`n").Split("`n"))[-1].Split("`t"); $k = [long]$c[4].Substring(5); $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
Check 'task act --wait time:HH:MM: the next one in unix seconds, its eta the time itself' { $c[1] -ceq 'wait' -and $k -gt $now -and $k -le $now + 86400 -and $c[5] -ceq "6|$k" }
# kit event, none waiting (kit 0.31.1): posted on the card it is about, else --channel's channel, else only kept
KitJ task new '事件沒人等' --json; $g = (J).id; $n0 = @((ReadT "$TD/$e.tsv").TrimEnd("`n").Split("`n")).Count
KitJ event ci 34f3ac7 fail --note '又紅了' --json; $j1 = J
KitJ event pr 77 ok --task $g --json; $j2 = J; Kit event pr 78 merged --note "合併了 Task: $g"; $o3 = $out
$TR = Join-Path $T 'trailer'; & git init -q $TR 2>$null; & git -C $TR -c user.name=t -c user.email=t@t commit -q --allow-empty -m "fix`n`nTask: $g" 2>$null
Push-Location $TR; KitJ event review (& git rev-parse HEAD) ok --json; $j4 = J; Pop-Location
KitJ event pr 79 closed --channel web --json; $j5 = J; $c5 = @(Get-ChildItem -LiteralPath $TD -File | Where-Object { $_.Name -cmatch '^[0-9]+\.tsv\z' } | ForEach-Object { [long]$_.BaseName } | Sort-Object)[-1]
KitJ event pr 80 ok --json; $j7 = J
$el = @((ReadT "$TD/$e.tsv").TrimEnd("`n").Split("`n")); $gl = ReadT "$TD/$g.tsv"; $cl = ReadT "$TD/$c5.tsv"
Check 'event none waiting: posted on the card it is about (a card that once waited, --task, Task: N in the note, the commit''s trailer; who took it woken, #257), else --channel, else null' { @($j1.matched).Count -eq 0 -and $j1.posted -ceq "card:$e" -and $el.Count -eq $n0 + 2 -and $el[-2].Split("`t")[4] -ceq '事件：ci 34f3ac7 紅（又紅了）— 沒有行動在等' -and $el[-1].Split("`t")[4] -ceq '叫醒 ci6：ci 34f3ac7 紅 沒有行動在等' -and $j2.posted -ceq "card:$g" -and $o3 -ceq "記下事件：pr 78 merged`n  沒有行動在等：記在任務 #$g" -and $j4.posted -ceq "card:$g" -and ([regex]::Matches($gl, "`tnotice`t")).Count -eq 3 -and $gl.Contains("`tnotice`t`t`t事件：pr 77 綠 — 沒有行動在等`t`n") -and $j5.posted -ceq 'channel:web' -and $cl.Contains("`treply`t`t`t事件：pr 79 closed — 沒有行動在等`t`n") -and $null -eq $j7.posted }
# a fail no one waits for, no card, --channel (kit 0.31.6): a new card there taken by the supervisor, the note its first line, an
# action for it; the same key again (fail, ok): that card, not a new one
W "$TK/conf/tabs/t3/tab.tsv" "agent`tboss`n"; Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; KitJ event ci 9a9a9a9 fail --note 'build 段壞了' --channel web --json; $j1 = J; $env:PATH = $noHc; $sl = @(Log) -join "`n"; Remove-Item -Recurse -Force "$TK/conf/tabs/t3"; $c = @(Get-ChildItem -LiteralPath $TD -File | Where-Object { $_.Name -cmatch '^[0-9]+\.tsv\z' } | ForEach-Object { [long]$_.BaseName } | Sort-Object)[-1]; $a = @(Get-ChildItem -LiteralPath $TD).Count
KitJ event ci 9a9a9a9ff fail --channel web --json; $j2 = J; KitJ event ci 9a9a9a9 ok --channel web --json; $j3 = J
KitJ task show $c --json; $j = J
Check 'event fail none waiting, no card, --channel: a card taken by the supervisor, its act, sent to its tab; the same key (fail, ok): posted on it (fail again: the supervisor woken, #257; ok: closed, #258)' { $sl.Contains(" t3 [#web #$c] 沒人在等的紅：CI 紅：9a9a9a9 build 段壞了。看誰該修、派下去（kit task act $c") -and $j1.posted -ceq "card:$c" -and $j1.opened -eq $true -and $j2.posted -ceq "card:$c" -and $j2.opened -eq $false -and $j3.posted -ceq "card:$c" -and $j3.opened -eq $false -and @(Get-ChildItem -LiteralPath $TD).Count -eq $a -and $j.title -ceq 'CI 紅：9a9a9a9 build 段壞了' -and $j.channel -ceq 'web' -and (@($j.agents) -join ',') -ceq 'boss' -and @($j.acts).Count -eq 1 -and $j.acts[0].text -ceq '看誰該修、派下去（CI 紅沒人在等）' -and $j.acts[0].agent -ceq 'boss' -and (@($j.thread | Where-Object { $_.kind -ceq 'reply' } | ForEach-Object { $_.text }) -join '|') -ceq 'build 段壞了' -and (@($j.thread | Where-Object { $_.kind -ceq 'notice' } | ForEach-Object { $_.text }) -join '|') -ceq '事件：ci 9a9a9a9 紅 — 沒有行動在等|叫醒 boss：ci 9a9a9a9 紅 沒有行動在等|事件：ci 9a9a9a9 綠 — 沒有行動在等' -and $j.state -ceq 'done' -and ([string]$j.proof).StartsWith('CI 9a9a9a9 綠 ') }
# ci progress (queued, running, merged): kept on the wait, not met, no one woken; on:<name> (kit 0.31.2, kit api 1.40)
KitJ task new '進度' --channel my-repo --json; $h = (J).id
$env:HC_TERMINAL_ID = 't6'; Kit task take $h; Kit task act $h 'CI 綠了就合併' --wait ci:7777AAA0; Kit task act $h '升級完就驗' --wait on:core-upgrade; Remove-Item env:HC_TERMINAL_ID
$n0 = @((ReadT "$TD/$h.tsv").TrimEnd("`n").Split("`n")).Count; Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; KitJ event ci 7777aaa0ff queued --note '排第 2，約 03:40' --json; $j1 = J; Kit event ci 7777aaa running --note '跑到 task 段'; $o2 = $out; $env:PATH = $noHc
KitJ event ci 8888bbb merged --note "Task: $h" --json; $j3 = J; Kit event ci 8888bbb queued; $o4 = $out
KitJ task show $h --json; $j = J; Kit task show $h; $o5 = $out; $hl = @((ReadT "$TD/$h.tsv").TrimEnd("`n").Split("`n"))
Check 'event ci queued|running|merged: progress on the wait (a prog line; not met, no notice, no one woken), the newest in show, not in the thread; none waiting: posted null' { @($j1.matched).Count -eq 1 -and $j1.matched[0].id -eq $h -and $j1.matched[0].k -eq 1 -and $j1.matched[0].tab -ceq 't6' -and $j1.matched[0].sent -eq $false -and $null -eq $j1.posted -and $o2 -ceq "記下事件：ci 7777aaa running`n  任務 #$h 行動 #1（ci6）：CI 綠了就合併（記下進度）" -and @(Log).Count -eq 0 -and $hl.Count -eq $n0 + 2 -and $hl[-1].Split("`t")[1] -ceq 'prog' -and $hl[-1].Split("`t")[5] -ceq '1|running' -and @($j3.matched).Count -eq 0 -and $null -eq $j3.posted -and $o4 -ceq "記下事件：ci 8888bbb queued`n  沒有行動在等：只記下來" -and $null -eq $j.acts[0].wait.met -and (Keys $j.acts[0].wait.progress) -ceq 'at,result,note' -and $j.acts[0].wait.progress.result -ceq 'running' -and $j.acts[0].wait.progress.note -ceq '跑到 task 段' -and $null -eq $j.acts[1].wait.progress -and @($j.thread | Where-Object { $_.kind -ceq 'prog' }).Count -eq 0 -and $o5.Contains("行動 #1：CI 綠了就合併（ci6，等 ci:7777aaa0（跑到 task 段；剛剛））") }
$x = [long](@(Get-ChildItem -LiteralPath $TD -File | Where-Object { $_.Name -cmatch '^[0-9]+\.tsv\z' } | ForEach-Object { [long]$_.BaseName } | Sort-Object)[-1]) + 1
$p = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 3600; $q = $p + 600; $r = $p + 3540
W "$TD/$x.tsv" "$p`tnew`t`t`t進度逾時`tweb`n$p`ttake`tci6`tt6`t`t`n$p`tact`tci6`tt6`t等 CI 一`t|`n$p`twait`tci6`tt6`tci:abcdef0`t1|$q`n$p`tact`tci6`tt6`t等 CI 二`t|`n$p`twait`tci6`tt6`tci:abcdef9`t2|$q`n$r`tprog`t`t`t`t1|running`n$r`tprog`t`t`t`t2|queued`n"
KitJ office patrol --json; $od = @((J).stuck | Where-Object { $_.why -ceq 'overdue' -and $_.id -eq $x })
Check 'patrol: running or queued starts the eta window again (not overdue yet, #188)' { $od.Count -eq 0 }
$env:HC_TERMINAL_ID = 't6'; Kit task act $h '部署完再測' --wait on:deploy-web --eta 5; $o1 = $out; Remove-Item env:HC_TERMINAL_ID
$wl = @((ReadT "$TD/$h.tsv").Split("`n") | Where-Object { $_.Split("`t").Count -ge 6 -and $_.Split("`t")[1] -ceq 'wait' } | Select-Object -Last 2 | ForEach-Object { $c = $_.Split("`t"); $y = $c[5].Split('|'); "$($c[4]) $($y[0]):" + $(if ($y[1]) { [long]$y[1] - [long]$c[0] } else { 'none' }) })
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; KitJ event on core-upgrade done --note '升好了' --json; $j2 = J; $env:PATH = $noHc
KitJ event on core done --json; $j3 = J; KitJ event on deploy done --json; $j4 = J
$n0 = (ReadT "$TD/$h.tsv").Length; $n1 = (ReadT "$TD/events.tsv").Length; $bad = 0
foreach ($a in @(@('event', 'on', 'Core', 'done'), @('event', 'on', 'a_b', 'done'), @('event', 'on', ('0' * 41), 'done'), @('task', 'act', "$h", 'x', '--wait', 'on:'), @('task', 'act', "$h", 'x', '--wait', 'on:a.b'))) { Kit @a; if ($rc -ne 0) { $bad++ } }
Check '--wait on:<name>: no eta by default; kit event on <name>: the whole name meets it (met, woken), a part does not; bad names refused' { $o1 -ceq "任務 #$h 記下行動 #3：部署完再測（等 on:deploy-web，預計 5 分鐘內）" -and ($wl -join ',') -ceq 'on:core-upgrade 2:none,on:deploy-web 3:300' -and @($j2.matched).Count -eq 1 -and $j2.matched[0].k -eq 2 -and $j2.matched[0].sent -eq $true -and (@(Log) -join "`n").Contains("t6 [#my-repo #$h] 等的事到了：on core-upgrade done（升好了） → 行動 #2：升級完就驗") -and @($j3.matched).Count -eq 0 -and $null -eq $j3.posted -and @($j4.matched).Count -eq 0 -and $bad -eq 5 -and (ReadT "$TD/$h.tsv").Length -eq $n0 -and (ReadT "$TD/events.tsv").Length -eq $n1 }
# an action given to this tab on a task another tab took: in its stopcheck too (kit 0.31.3)
W "$TK/conf/tabs/t11/tab.tsv" "agent`taa`n"; W "$TK/conf/tabs/t12/tab.tsv" "agent`tbe`n"
KitJ task new 'A 接的' --json; $x = (J).id; $env:HC_TERMINAL_ID = 't11'; Kit task take $x; Remove-Item env:HC_TERMINAL_ID
Kit task act $x '給 B 的' --agent be; Kit task act $x '先做'; Kit task act $x 'B 接著做' --agent t12 --after 2; Kit task act $x 'B 等 CI' --agent be --wait ci:abcdef1234
$env:HC_TERMINAL_ID = 't12'; Kit task act $x 'B 記的沒 --agent'
Kit task stopcheck; $o1 = $out; KitJ task stopcheck --json; $j = J
Remove-Item env:HC_TERMINAL_ID; Kit task act $x 1 done --proof 測過#1; $env:HC_TERMINAL_ID = 't12'; Kit task stopcheck; $o3 = $out
Remove-Item env:HC_TERMINAL_ID; $env:PATH = $withHc; Kit task act $x 2 done --proof 測過#1; $env:PATH = $noHc; $env:HC_TERMINAL_ID = 't12'; Kit task stopcheck; $o4 = $out
Remove-Item env:HC_TERMINAL_ID; Kit task act $x 3 done --proof 測過#1; $env:HC_TERMINAL_ID = 't12'; Kit task stopcheck; $o5 = $out; Remove-Item env:HC_TERMINAL_ID
Check 'task stopcheck: an action given to this tab (its agent, or its tab id) on a task another tab took; not when done, its after not done, waiting, or written by it with no --agent' { $o1 -ceq "任務 #$x 還有：行動 #1 給 B 的" -and @($j.left).Count -eq 1 -and $j.left[0].id -eq $x -and $j.left[0].k -eq 1 -and -not $o3 -and $o4 -ceq "任務 #$x 還有：行動 #3 B 接著做" -and -not $o5 }
# act N K --agent X: given to X (kit 0.32.7)
KitJ task new '改派' --json; $y = (J).id; Kit task act $y '修測試' --agent aa; Kit task act $y 1 --agent be; $o6 = $out; KitJ task show $y --json; $j6 = J
$env:HC_TERMINAL_ID = 't12'; Kit task stopcheck; $o7 = $out; $env:HC_TERMINAL_ID = 't11'; Kit task stopcheck; $o8 = $out; Remove-Item env:HC_TERMINAL_ID
Check 'task act N K --agent X: action K given to X (show, stopcheck: X has it, the old one not)' { $o6 -match "行動 #1 改給 be" -and $j6.acts[0].agent -ceq 'be' -and $o7 -match "#$y " -and $o8 -notmatch "#$y " }
Kit help
Check 'help: kit event, task act --wait' { $out -match '(?m)^  kit event ci\|scratch\|pr\|deploy\|review\|ask\|on ' -and $out -match '(?m)^  kit task act <編號> <行動編號> --wait ' }
# what you say on a card goes to the one who took it; the card waits for its answer (kit 0.31.9, kit api 1.45)
KitJ task new '問問看' --json; $u = (J).id
$env:HC_TERMINAL_ID = 't7'; Kit task take $u; Remove-Item env:HC_TERMINAL_ID
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null; $env:PATH = $withHc; KitJ task say $u '這個?' --json; $j1 = J; $env:PATH = $noHc
KitJ task show $u --json; $j2 = J
$env:HC_TERMINAL_ID = 't7'; Kit task say $u --kind reply '在看了'; Remove-Item env:HC_TERMINAL_ID
KitJ task show $u --json; $j3 = J
Check 'task say from you: to the one who took it, 站長問 and how to answer; the card asking until an agent answers' { $j1.asked -ceq 'dev' -and (@($j1.to) -join ',') -ceq 't7' -and (@(Log) -join "`n").Contains("[#my-repo #$u] 站長問：這個?（回：kit task say $u --kind reply '…'）") -and $j2.asking.to -ceq 'dev' -and (@($j2.thread | Where-Object { $_.text -ceq '這個?' }))[0].answered -eq $false -and $null -eq $j3.asking -and (@($j3.thread | Where-Object { $_.text -ceq '這個?' }))[0].answered -eq $true }
$q = if ($PSVersionTable.PSVersion -lt [version]'7.3') { '說 \"好\" 吧' } else { '說 "好" 吧' }   # (this test's own call of kit: PowerShell 5.1 needs the \ too)
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null; $env:PATH = $withHc; Kit task say $u $q; $env:PATH = $noHc
Check 'task say: a " in the words kept and reaches hc whole (PowerShell 5.1 cut it)' { (ReadT "$TD/$u.tsv").Contains("`t說 `"好`" 吧`t") -and (@(Log) -join "`n").Contains('站長問：說 "好" 吧（回：') }
Pop-Location
} catch { Stopped $_ } finally { Done }
