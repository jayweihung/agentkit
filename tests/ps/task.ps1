. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# ---------- kit task: a task card the agents (and you) work on together (kit 0.23.0, kit api 1.28) ----------
# tests/sh/task.sh has the rest, with both kits (the same output)
Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB -ErrorAction SilentlyContinue
$TK = Join-Path $T 'task'; $Wd = Join-Path $TK 'My.Repo'; $TD = Join-Path $TK 'conf/notes/tasks'
[void](New-Item -ItemType Directory -Force -Path $Wd); & git -C $Wd init -q 2>$null
W "$TK/conf/tabs/t7/tab.tsv" "agent`tdev`n"; W "$TK/conf/tabs/t8/tab.tsv" "agent`tqa`n"
$FH = Join-Path $TK 'fakehc'
W "$FH/fake.ps1" "[IO.File]::AppendAllText((Join-Path `$env:FH 'log'), (`$args -join ' ') + `"``n`"); [Console]::Out.WriteLine('{`"queued`":true}'); exit 0`n"
if ($OnWindows) { W "$FH/bin/hc.cmd" "@`"$Exe`" -NoProfile -ExecutionPolicy Bypass -File `"$FH\fake.ps1`" %*`r`n" }
else { W "$FH/bin/hc" "#!/bin/sh`nexec '$Exe' -NoProfile -File '$FH/fake.ps1' `"`$@`"`n"; & chmod +x "$FH/bin/hc" }
$env:FH = $FH; $env:AGENTKIT_CONFIG = Join-Path $TK 'conf'; $noHc = $env:PATH; $withHc = (Join-Path $FH 'bin') + $sep + $env:PATH
function J { $j = $null; try { $j = $script:out | ConvertFrom-Json } catch { }; $j }
function Keys($o) { @($o.PSObject.Properties | ForEach-Object { $_.Name }) -join ',' }
function Log { $f = Join-Path $FH 'log'; if (Test-Path -LiteralPath $f) { @((ReadT $f) -split "`n" | Where-Object { $_ }) } else { @() } }
function TabTask([string]$t) { foreach ($l in (ReadT "$TK/conf/tabs/$t/tab.tsv") -split "`n") { $c = $l.Split("`t"); if ($c[0] -ceq 'task') { return $c[1] } }; '' }
$card = 'id,title,channel,state,agents,tabs,since,at,last,private'
Push-Location $Wd

Kit task new '修 parser 的 bug'; $o1 = $out; $r1 = $rc
KitJ task new --json '寫 README'; $j = J
Check 'task new: numbered 1 then 2, the channel from the git repo name' { $r1 -eq 0 -and $o1 -ceq '開了任務 #1：修 parser 的 bug' -and $j.id -eq 2 -and $j.channel -ceq 'my-repo' -and $j.state -ceq 'new' -and $null -eq $j.last -and @($j.thread).Count -eq 1 -and (ReadT "$TD/1.tsv").Split("`t")[1] -ceq 'new' }
KitJ task list --json; $j = J
Check 'task list --json: newest first, the card fields' { (@($j.tasks | ForEach-Object { $_.id }) -join ',') -ceq '2,1' -and (Keys $j.tasks[0]) -ceq $card }
KitJ task show 1 --json; $j = J
Check 'task show --json: the card, goal, verify, thread' { (Keys $j) -ceq "$card,goal,verify,thread" -and (Keys $j.thread[0]) -ceq 'at,kind,agent,tab,text,extra' }
Kit task set 1 state review; $r1 = $rc; $o1 = $out
Kit task set 1 state bogus; $r2 = $rc; $o2 = $out
Kit task set 1 goal ('0' * 301); $r3 = $rc; $o3 = $out
KitJ task show x --json; $r4 = $rc; $j4 = J
KitJ task show 99 --json; $r5 = $rc; $j5 = J
Check 'task set: a state; a wrong state, too long, a bad number, one not there: refused' { $r1 -eq 0 -and $o1 -ceq '任務 #1 的 state 改成：review' -and $r2 -ne 0 -and $o2.Contains('狀態只能是') -and $r3 -ne 0 -and $o3.Contains('太長') -and $r4 -ne 0 -and $j4.error.code -ceq 'usage' -and $r5 -ne 0 -and $j5.error.code -ceq 'not_found' }
$env:HC_TERMINAL_ID = 't7'; Kit task take 1; $r1 = $rc; Remove-Item env:HC_TERMINAL_ID
Kit task take 1; $r2 = $rc; $o2 = $out
KitJ task show 1 --json; $j = J
Check 'task take: the tab and its agent have it, tab.tsv says task 1; outside a tab: refused' { $r1 -eq 0 -and (TabTask 't7') -ceq '1' -and $r2 -ne 0 -and $o2.Contains('不知道是哪一格') -and (@($j.agents) -join ',') -ceq 'dev' -and (@($j.tabs) -join ',') -ceq 't7' }
$env:PATH = $withHc; KitJ task say 1 '看一下 #12' --json; $j = J; $env:PATH = $noHc
Check 'task say: written first, then sent to the tab that took it, [#channel #N] in front' { $j.sent -eq $true -and (@($j.to) -join ',') -ceq 't7' -and (@(Log) -join "`n").Contains('t7 [#my-repo #1] 看一下 #12') -and ((ReadT "$TD/1.tsv").TrimEnd("`n").Split("`n")[-1]).Contains("`treply`t`t`t看一下 #12`t") }
$n = @(Log).Count
$env:PATH = $withHc; KitJ task say 1 '只記下來' --kind notice --json; $j1 = J; $env:PATH = $noHc
KitJ task say 1 'hc 不在' --json; $j2 = J
Check 'task say: notice only kept; a send that fails: sent false, the line kept' { $j1.sent -eq $false -and @(Log).Count -eq $n -and $j2.sent -eq $false -and (ReadT "$TD/1.tsv").Contains('hc 不在') }
$env:PATH = $withHc; KitJ task say 1 'qa 看一下' --to qa --json; $j = J; $env:PATH = $noHc
Check 'task say --to: only that agent''s bound tab' { $j.sent -eq $true -and (@($j.to) -join ',') -ceq 't8' -and (@(Log)[-1]).Contains('t8 [#my-repo #1] qa 看一下') }
Kit task new '私事' --private --to qa --channel home
Kit task say 3 '秘密'
KitJ status --json; $j = J
Check 'status --json: tasks not done, a private one''s title hidden and no last' { (@($j.tasks | ForEach-Object { $_.id }) -join ',') -ceq '3,2,1' -and $j.tasks[0].title -ceq '（私人）' -and $null -eq $j.tasks[0].last -and $j.tasks[0].private -eq $true -and (TabTask 't8') -ceq '3' -and $j.tasks[2].last.text -ceq 'qa 看一下' }
KitJ task list --find parser --json; $j = J
Check 'task list --find' { (@($j.tasks | ForEach-Object { $_.id }) -join ',') -ceq '1' }
Kit task done 2 '早點寫測試'; $r1 = $rc
Kit task list; $o2 = $out
KitJ status --json; $j = J
Check 'task done: gone from list and status, what to do better kept' { $r1 -eq 0 -and -not ($o2 -match '(?m)^#2 ') -and $o2 -match '(?m)^#1 \[review\] 修 parser 的 bug（#my-repo，dev，' -and (@($j.tasks | ForEach-Object { $_.id }) -join ',') -ceq '3,1' -and (ReadT "$TD/2.tsv").Contains("`tdone`t`t`t早點寫測試`t") }
Kit task show 2
Check 'task show: for people' { $out -ceq "#2 寫 README`n狀態：done　頻道：#my-repo　接的：還沒有人`n下次怎麼改：早點寫測試" }
Pop-Location
} finally { Done }
