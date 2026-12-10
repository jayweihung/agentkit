. (Join-Path $PSScriptRoot "../lib.ps1")
$env:TASK_ACTMANY = '1000'   # the cards here gather many actions; the reminder (#90) is checked in tests/sh/task.sh
try {
# ---------- kit task: a task card the agents (and you) work on together (kit 0.23.0, kit api 1.28; 0.24.0, 1.29; 0.25.0, 1.30; 0.27.0, 1.32) ----------
# tests/sh/task.sh has the rest, with both kits (the same output)
Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB -ErrorAction SilentlyContinue
$TK = Join-Path $T 'task'; $Wd = Join-Path $TK 'My.Repo'; $TD = Join-Path $TK 'conf/notes/tasks'
[void](New-Item -ItemType Directory -Force -Path $Wd); & git -C $Wd init -q 2>$null
W "$TK/conf/tabs/t7/tab.tsv" "agent`tdev`n"; W "$TK/conf/tabs/t8/tab.tsv" "agent`tqa`n"
$FH = Join-Path $TK 'fakehc'
W "$FH/fake.ps1" "if (`$args -contains '--help') { [Console]::Out.WriteLine('--ttl'); exit 0 }; [IO.File]::AppendAllText((Join-Path `$env:FH 'log'), [regex]::new(' [0-2][0-9]:[0-5][0-9] ').Replace((`$args -join ' '), ' ', 1) + `"``n`"); [Console]::Out.WriteLine('{`"queued`":true}'); exit 0`n"
if ($OnWindows) { W "$FH/bin/hc.cmd" "@`"$Exe`" -NoProfile -ExecutionPolicy Bypass -File `"$FH\fake.ps1`" %*`r`n" }
else { W "$FH/bin/hc" "#!/bin/sh`nexec '$Exe' -NoProfile -File '$FH/fake.ps1' `"`$@`"`n"; & chmod +x "$FH/bin/hc" }
$env:FH = $FH; $env:AGENTKIT_CONFIG = Join-Path $TK 'conf'; $noHc = $env:PATH; $withHc = (Join-Path $FH 'bin') + $sep + $env:PATH
function J { $j = $null; try { $j = $script:out | ConvertFrom-Json } catch { }; $j }
function Keys($o) { @($o.PSObject.Properties | ForEach-Object { $_.Name }) -join ',' }
function Log { $f = Join-Path $FH 'log'; if (Test-Path -LiteralPath $f) { @((ReadT $f) -split "`n" | Where-Object { $_ }) } else { @() } }
function TabTask([string]$t) { foreach ($l in (ReadT "$TK/conf/tabs/$t/tab.tsv") -split "`n") { $c = $l.Split("`t"); if ($c[0] -ceq 'task') { return $c[1] } }; '' }
$card = 'id,title,channel,state,agents,tabs,since,at,last,said,pages,private,asks,acts,meets,asking,shas,stuck,stuck_you,for_you,for_you_why'
Push-Location $Wd

Kit task new '修 parser 的 bug'; $o1 = $out; $r1 = $rc
KitJ task new --json '寫 README'; $j = J
Check 'task new: numbered 1 then 2, the channel from the git repo name' { $r1 -eq 0 -and $o1 -ceq '開了任務 #1：修 parser 的 bug' -and $j.id -eq 2 -and $j.channel -ceq 'my-repo' -and $j.state -ceq 'new' -and $null -eq $j.last -and @($j.thread).Count -eq 1 -and (ReadT "$TD/1.tsv").Split("`t")[1] -ceq 'new' }
KitJ task list --json; $j = J
Check 'task list --json: newest first, the card fields' { (@($j.tasks | ForEach-Object { $_.id }) -join ',') -ceq '2,1' -and (Keys $j.tasks[0]) -ceq $card }
KitJ task show 1 --json; $j = J
Check 'task show --json: the card, goal, verify, why, bounds, thread' { (Keys $j) -ceq "$card,goal,goal_card,proof,verify,why,bounds,thread,shots" -and (Keys $j.thread[0]) -ceq 'at,kind,agent,tab,text,extra' }
Kit task set 1 state review; $r1 = $rc; $o1 = $out
Kit task set 1 state bogus; $r2 = $rc; $o2 = $out
Kit task set 1 goal ('0' * 1501); $r3 = $rc; $o3 = $out
KitJ task show x --json; $r4 = $rc; $j4 = J
KitJ task show 99 --json; $r5 = $rc; $j5 = J
Check 'task set: a state; a wrong state, too long, a bad number, one not there: refused' { $r1 -eq 0 -and $o1 -ceq '任務 #1 的 state 改成：review' -and $r2 -ne 0 -and $o2.Contains('狀態只能是') -and $r3 -ne 0 -and $o3.Contains('太長') -and $r4 -ne 0 -and $j4.error.code -ceq 'usage' -and $r5 -ne 0 -and $j5.error.code -ceq 'not_found' }
$env:HC_TERMINAL_ID = 't7'; Kit task take 1; $r1 = $rc; Remove-Item env:HC_TERMINAL_ID
Kit task take 1; $r2 = $rc; $o2 = $out
KitJ task show 1 --json; $j = J
Kit task set 1 why '使用者卡住'; Kit task set 1 bounds '不改畫面'; KitJ task show 1 --json; $j = J; Kit task show 1
Check 'task set why, bounds: in show --json, after 目標 in show (kit 0.31.7, kit api 1.43)' { $j.why -ceq '使用者卡住' -and $j.bounds -ceq '不改畫面' -and $out.Contains("為什麼：使用者卡住`n邊界：不改畫面") }
Check 'task take: the tab and its agent have it, tab.tsv says task 1; outside a tab: refused' { $r1 -eq 0 -and (TabTask 't7') -ceq '1' -and $r2 -ne 0 -and $o2.Contains('不知道是哪一格') -and (@($j.agents) -join ',') -ceq 'dev' -and (@($j.tabs) -join ',') -ceq 't7' }
$env:PATH = $withHc; KitJ task say 1 '看一下 #12' --json; $j = J; $env:PATH = $noHc
Check 'task say: written first, then sent to the tab that took it, [#channel #N] in front, this line as hc''s key' { $j.sent -eq $true -and (@($j.to) -join ',') -ceq 't7' -and (@(Log) -join "`n").Contains('t7 [#my-repo #1] 站長問：看一下 #12（回：kit task say 1 --kind reply') -and (@(Log) -join "`n") -cmatch '--key task:1:[0-9]+:[0-9]+ t7 \[' -and ((ReadT "$TD/1.tsv").TrimEnd("`n").Split("`n")[-1]).Contains("`treply`t`t`t看一下 #12`t") }
$n = @(Log).Count
$env:PATH = $withHc; KitJ task say 1 '只記下來' --kind notice --json; $j1 = J; $env:PATH = $noHc
KitJ task say 1 'hc 不在' --json; $j2 = J
Check 'task say: notice only kept; a send that fails: sent false, the line kept' { $j1.sent -eq $false -and @(Log).Count -eq $n -and $j2.sent -eq $false -and (ReadT "$TD/1.tsv").Contains('hc 不在') }
$env:PATH = $withHc; KitJ task say 1 'qa 看一下' --to qa --json; $j = J; $env:PATH = $noHc
Check 'task say --to: only that agent''s bound tab' { $j.sent -eq $true -and (@($j.to) -join ',') -ceq 't8' -and (@(Log)[-1]).Contains('t8 [#my-repo #1] 站長問：qa 看一下（回：') }
Kit task new '私事' --private --to qa --channel home
Kit task say 3 '秘密'
KitJ status --json; $j = J
Check 'status --json: tasks not done, a private one''s title hidden and no last' { (@($j.tasks | ForEach-Object { $_.id }) -join ',') -ceq '3,2,1' -and $j.tasks[0].title -ceq '（私人）' -and $null -eq $j.tasks[0].last -and $j.tasks[0].private -eq $true -and (TabTask 't8') -ceq '3' -and $j.tasks[2].last.text -ceq 'qa 看一下' }
KitJ task list --find parser --json; $j = J
Check 'task list --find' { (@($j.tasks | ForEach-Object { $_.id }) -join ',') -ceq '1' }
Kit task done 2 '早點寫測試' --proof 測過#1; $r1 = $rc
Kit task list; $o2 = $out
KitJ status --json; $j = J
Check 'task done: gone from list and status, what to do better kept' { $r1 -eq 0 -and -not ($o2 -match '(?m)^(.*】)?#2 ') -and $o2 -match '(?m)^【你開的】#1 \[review\] 修 parser 的 bug（#my-repo，dev，' -and (@($j.tasks | ForEach-Object { $_.id }) -join ',') -ceq '3,1' -and (ReadT "$TD/2.tsv").Contains("`tdone`t`t`t早點寫測試`t") }
Kit task show 2
Check 'task show: for people' { $out -ceq "#2 寫 README`n狀態：done　頻道：#my-repo　接的：還沒有人`n下次怎麼改：早點寫測試`n驗證過：測過#1" }
# ---------- things attached to a task (kit 0.24.0, kit api 1.29): kit note, kit pending; done lets the tabs go ----------
$env:CODEX_THREAD_ID = 'th1'; $env:HC_TERMINAL_ID = 't7'
KitJ note --json '改好了'; $j1 = J
KitJ note --json --task 3 '第二件'; $j2 = J
Remove-Item env:HC_TERMINAL_ID
KitJ note --json '沒有格子'; $j3 = J
Kit note --task 99 x; $r4 = $rc; $o4 = $out
Remove-Item env:CODEX_THREAD_ID
Check 'note: the tab''s task, or --task: a note line there; --json: task at the end; a task not there: refused' { (Keys $j1).EndsWith(',tab,agent,task') -and $j1.task -eq 1 -and $j2.task -eq 3 -and $null -eq $j3.task -and (ReadT "$TD/1.tsv").Contains("`tnote`tdev`tt7`t改好了`t") -and (ReadT "$TD/3.tsv").Contains("`tnote`tdev`tt7`t第二件`t") -and $r4 -ne 0 -and $o4.Contains('沒有任務 #99') }
$env:HC_TERMINAL_ID = 't7'
Kit pending add --no-task t --keep --id a1 '要你同意：上線'
Kit pending add --keep --id a2 --task 3 '要你看：私事'
Remove-Item env:HC_TERMINAL_ID
Kit pending add --no-task t --keep --id a3 '沒有任務的'
KitJ status --json; $j = J
$p = @{}; foreach ($x in @($j.pending)) { $p[$x.id] = $x }; $t = @{}; foreach ($x in @($j.tasks)) { $t[[string]$x.id] = $x }
Check 'pending add: the tab''s task, or --task: an ask line; status --json: pending task at the end, the cards'' asks' { (ReadT "$TD/1.tsv").Contains("`task`tdev`tt7`t要你同意：上線`ta1`n") -and (Keys $p['a1']).EndsWith(',choices,task,sign,fyi,say,in,blocking,default,auto_at,pages,steps,check,check_result,then,task_title,task_channel,no_task') -and $p['a1'].task -eq 1 -and $p['a2'].task -eq 3 -and $null -eq $p['a3'].task -and (@($t['1'].asks) -join ',') -ceq 'a1' -and (@($t['3'].asks) -join ',') -ceq 'a2' }
Kit pending add --keep --id v1 --task 3 '驗收：一'; Kit pending add --keep --id v2 --task 3 '驗收：二'; $o6 = $out; $r6 = $rc
Kit pending add --keep --id v3 --task 3 '要你按：信任資料夾'; Kit pending add --keep --id v4 --task 3 '要你按：信任資料夾（另一格）'; $o7 = $out
Kit pending add --keep --id v5 --task 3 '要你同意：別的事'
$pd = Join-Path $TK 'conf/notes/pending'
Kit pending add --no-task t --keep --id s1 '要你同意：我不能審自己的 PR'; $r8 = $rc; Kit pending add --no-task t --keep --id s2 '驗收：不能審自己的 PR 不再掛給你'; $r9 = $rc
Check 'pending add: asking jay because a cell can''t review its own PR: refused; an acceptance ask that only names it: posted (#224)' { $r8 -ne 0 -and -not (Test-Path -LiteralPath (Join-Path $pd 's1')) -and $r9 -eq 0 -and (Test-Path -LiteralPath (Join-Path $pd 's2')) }
KitJ task new '做完又加' --json; $dq = ($out | ConvertFrom-Json).id; Kit task done $dq 'x' --proof '#1'; Kit task act $dq '還有一件'; $d1 = $out; KitJ task show $dq --json; $d2 = $out | ConvertFrom-Json
Check 'task act on a card already done: back to doing, said on the card and to the caller (#223)' { $d2.state -ceq 'doing' -and $d1.Contains('改回 doing') -and (ReadT (Join-Path $TD "$dq.tsv")).Contains('改回 doing') }
Kit task say $dq --to dev1 --to dev2 '兩格一起'
Check 'task say --to twice: one line on the card for both (0.32.40, t1d6; was refused)' { $rc -eq 0 -and (ReadT (Join-Path $TD "$dq.tsv")).Contains("`t兩格一起`tdev1,dev2") }
Check 'pending add: a second ask with the same label (before ：) on the same card is not asked, the first named; another label is (#152)' { (Test-Path -LiteralPath (Join-Path $pd 'v1')) -and -not (Test-Path -LiteralPath (Join-Path $pd 'v2')) -and $r6 -eq 0 -and $o6.Contains('#3 已經有一題「驗收」v1') -and (Test-Path -LiteralPath (Join-Path $pd 'v3')) -and -not (Test-Path -LiteralPath (Join-Path $pd 'v4')) -and $o7.Contains('「要你按」v3') -and (Test-Path -LiteralPath (Join-Path $pd 'v5')) }
foreach ($v in 'v1', 'v3', 'v5') { Kit pending done $v }
$env:PATH = $withHc; Kit pending answer a1 '好，上吧'; $r1 = $rc; $env:PATH = $noHc
Kit pending done a2
KitJ task show 1 --json; $j1 = J; KitJ task show 3 --json; $j3 = J
Check 'pending answer: an answer line in the task; answered, done: not in asks' { $r1 -eq 0 -and (ReadT "$TD/1.tsv").Contains("`t好，上吧`ta1`n") -and @($j1.asks).Count -eq 0 -and @($j3.asks).Count -eq 0 }
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; Kit task say 1 '再一次'; Kit task say 1 '再一次'; $env:PATH = $noHc
Check 'task say: the same words twice: two keys, both sent' { $l = @(Log | Where-Object { $_.Contains('t7 [#my-repo #1] 站長問：再一次（') }); $l.Count -eq 2 -and $l[0].Split(' ')[4] -cne $l[1].Split(' ')[4] }
Kit task done 3 '先寫測試' --proof 測過#1
Check 'task done: the tabs that took it no longer say it in tab.tsv' { (TabTask 't8') -ceq '' -and (TabTask 't7') -ceq '1' }
# ---------- actions on a task, woken when what they wait for is done (kit 0.25.0, kit api 1.30) ----------
KitJ task act 1 '寫測試' --agent qa --json; $j1 = J
$env:HC_TERMINAL_ID = 't7'; Kit task act 1 '上線' --after 1; $o2 = $out; Remove-Item env:HC_TERMINAL_ID
KitJ task act 1 x --after 3 --json; $r3 = $rc; $j3 = J
KitJ task act 1 x --after 9 --json; $r4 = $rc; $j4 = J
Kit task act 1 x --agent Bad; $r5 = $rc
KitJ task act 1 5 done --proof 測過#1 --json; $r6 = $rc; $j6 = J
Check 'task act: numbered in the task, an act line; waiting on itself, on one not there, a bad agent, a K not there: refused' { $j1.id -eq 1 -and $j1.k -eq 1 -and $o2 -ceq '任務 #1 記下行動 #2：上線（等 #1 做完）' -and (ReadT "$TD/1.tsv").Contains("`tact`tdev`tt7`t上線`t1|`n") -and (ReadT "$TD/1.tsv").Contains("`tact`t`t`t寫測試`t|qa`n") -and $r3 -ne 0 -and $j3.error.code -ceq 'usage' -and $r4 -ne 0 -and $j4.error.code -ceq 'not_found' -and $r5 -ne 0 -and $r6 -ne 0 -and $j6.error.code -ceq 'not_found' }
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; KitJ task act 1 1 done --proof 測過#1 --json; $j = J; $env:PATH = $noHc
KitJ task act 1 1 done --proof 測過#1 --json; $r2 = $rc; $j2 = J
Check 'task act K done: wakes the one that waited, in its own tab over hc; a notice line; twice: exists' { $j.k -eq 1 -and @($j.woken).Count -eq 1 -and $j.woken[0].k -eq 2 -and $j.woken[0].tab -ceq 't7' -and $j.woken[0].agent -ceq 'dev' -and $j.woken[0].sent -eq $true -and (@(Log) -join "`n").Contains('t7 [#my-repo #1] 輪到你了：上線（等的 #1 做完了）') -and (ReadT "$TD/1.tsv").Contains("`t叫醒 dev 做行動 #2：上線`tdev`n") -and $r2 -ne 0 -and $j2.error.code -ceq 'exists' }
KitJ task show 1 --json; $j = J
Check 'task show --json: acts after asks' { (Keys $j) -ceq "$card,goal,goal_card,proof,verify,why,bounds,thread,shots" -and (Keys $j.acts[0]) -ceq 'k,text,agent,after,done,proof,at,wait,now' -and (@($j.acts | ForEach-Object { $_.done }) -join ',') -ceq 'True,False' -and (@($j.acts[1].after) -join ',') -ceq '1' -and $j.acts[0].agent -ceq 'qa' }
# ---------- meetings on a task (kit 0.27.0, kit api 1.32) ----------
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; KitJ task meet 1 --with 'qa,dev,nobody,qa' '用 A 還是 B？' --json; $j = J; $env:PATH = $noHc
Check 'task meet: a meet line (the agents each once), the question to each agent tab over hc; no tab: not sent' { $j.id -eq 1 -and $j.meet -eq 1 -and (@($j.sent | ForEach-Object { "$($_.agent):$($_.tab):$($_.sent)" }) -join ',') -ceq 'qa:t8:True,dev:t7:True,nobody::False' -and (ReadT "$TD/1.tsv").Contains("`tmeet`t`t`t用 A 還是 B？`tqa,dev,nobody`n") -and @(Log | Where-Object { $_.EndsWith('t8 [#my-repo #1] 開會：用 A 還是 B？請用 kit task say 1 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。') }).Count -eq 1 -and @(Log).Count -eq 2 }
$env:HC_TERMINAL_ID = 't8'; Kit task say 1 '選 A'; Kit task say 1 '真的選 A'; Remove-Item env:HC_TERMINAL_ID
KitJ task show 1 --json; $j = J
Check 'task show --json: meets after acts, replies' { (Keys $j) -ceq "$card,goal,goal_card,proof,verify,why,bounds,thread,shots" -and (Keys $j.meets[0]) -ceq 'm,topic,with,open,at,replies,step,members,options,conclusion' -and $j.meets[0].replies -eq 1 -and $j.meets[0].open -eq $true -and (@($j.meets[0].with) -join ',') -ceq 'qa,dev,nobody' }
Kit task meet 1 --close '選 A'; $o1 = $out
KitJ task meet 1 --close '再一次' --json; $r2 = $rc; $j2 = J
Kit task show 1; $o3 = $out
Check 'task meet --close: a meetend line, then none open: not_found; show for people' { $o1 -ceq '任務 #1 會議 #1 的結論：選 A' -and (ReadT "$TD/1.tsv").Contains("`tmeetend`t`t`t選 A`t1`n") -and $r2 -ne 0 -and $j2.error.code -ceq 'not_found' -and $o3.Contains('會議 #1：用 A 還是 B？（qa、dev、nobody；回了 1/3；已結論）') }
KitJ task meet 1 --with Bad x --json; $r1 = $rc; $j1 = J
Kit task meet 1 --with 'a,b,c,d,e,f,g' x; $r2 = $rc; $o2 = $out
KitJ task meet 1 --with a ('0' * 1501) --json; $r3 = $rc; $j3 = J
Kit task meet 1 x; $r4 = $rc
Check 'task meet: a bad agent, 7 agents, too long, no --with: refused' { $r1 -ne 0 -and $j1.error.code -ceq 'usage' -and $r2 -ne 0 -and $o2.Contains('1 到 6 個') -and $r3 -ne 0 -and $j3.error.code -ceq 'too-long' -and $r4 -ne 0 }
# ---------- signed decisions (kit 0.28.0, kit api 1.34): pending add --sign, answer --sig, kit decisions verify ----------
# tests/sh/note.sh has the rest (keys made with openssl, herdr-sign --test-key); here a fixed P-256 public key and its
# signature (DER, made with openssl; r and s both 33 bytes) of s1's message: herdr-decision-v1, s1, -, the question, 買, 1765000000, mac1
Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB, env:CODEX_THREAD_ID -ErrorAction SilentlyContinue
$spub = 'BCr68IH9reNoM5LoYHqp0riE0WxIOBhgmKMsQCS53RJpUCsCI9f01kNL86AtzYZBnT3rdcNN2mkJGDHUB9G7uA4='
$ssig = 'MEYCIQCbit6UHyiup6VWWseZbB4d1wNW8oFiqYqHGruGuROMHAIhAOMvNO2zz3uGoMv85uyVpGfdWLK20a4tFBFHGzVysvIK'
$PF = Join-Path $TK 'conf/notes/pending/s1'; $DL = Join-Path $TK 'conf/decisions.log'
Kit pending add --no-task t --keep --id s1 --sign '要你同意：買 100 股'
KitJ status --json; $j = J; $p = @($j.pending | Where-Object { $_.id -ceq 's1' })
Kit pending; $o1 = $out
KitJ pending answer s1 買 --json; $r2 = $rc; $j2 = J
Check 'pending add --sign: a TAB sign line, sign true in status --json (before fyi, last), said in the list; no --sig: need-sig, kept' { (ReadT $PF).Contains("`n`tsign`n") -and $p[0].sign -eq $true -and (Keys $p[0]).EndsWith(',task,sign,fyi,say,in,blocking,default,auto_at,pages,steps,check,check_result,then,task_title,task_channel,no_task') -and $o1.Contains('  要按指紋簽（手機或 Mac）') -and $r2 -ne 0 -and $j2.error.code -ceq 'need-sig' -and (Test-Path -LiteralPath $PF) }
KitJ pending sign-message s1 ' 買 ' --at 1765000000 --host mac1 --json; $r1 = $rc; $j1 = J
Check 'pending sign-message (kit api 1.35): the message herdr-sign signs, the time and host it was built with; the item kept' { $r1 -eq 0 -and $j1.message -ceq "herdr-decision-v1`ns1`n-`n要你同意：買 100 股`n買`n1765000000`nmac1" -and $j1.at -eq 1765000000 -and $j1.host -ceq 'mac1' -and (Test-Path -LiteralPath $PF) }
W "$H/.config/herdr-app/sign/pub.txt" "$spub`n"
KitJ pending answer s1 不買 --sig $ssig --at 1765000000 --host mac1 --json; $r1 = $rc; $j1 = J
KitJ pending answer s1 買 --at 1765000000 --json; $r3 = $rc; $j3 = J
KitJ pending answer s1 買 --sig $ssig --at 1765000000 --host mac1 --json; $r2 = $rc; $j2 = J   # (no root-pinned key here: no-pub, #177)
KitJ pending answer s1 買 --sig AAAA --at ([DateTimeOffset]::UtcNow.ToUnixTimeSeconds()) --host mac1 --json; $r4 = $rc; $j4 = J
$n0 = (Test-Path -LiteralPath $DL) -and (ReadT $DL).Contains("`ts1`t")   # (none of them kept)
Kit pending done s1
[IO.File]::AppendAllText($DL, "1765000000`ts1`t要你同意：買 100 股`t買`tmac1`t`t`t-`t$ssig`tterminal`t`n", $U8)   # (what kit keeps for it: the lines decisions verify reads)
$last = @((ReadT $DL).TrimEnd("`n").Split("`n"))[-1]
Check 'pending answer --sig (#177, t1h): only root''s pinned key counts, pub.txt not; none here: a wrong one, the right one, a made-up one (AAAA) all refused (no-pub), nothing kept; --at without --sig: usage' { $pn = (-not $OnWindows) -and (Test-Path -LiteralPath '/etc/herdr/decision-sign.pub'); ($pn -or ($r1 -ne 0 -and $j1.error.code -ceq 'no-pub' -and $r2 -ne 0 -and $j2.error.code -ceq 'no-pub' -and $r4 -ne 0 -and $j4.error.code -ceq 'no-pub')) -and $r3 -ne 0 -and $j3.error.code -ceq 'usage' -and -not $n0 -and $last.StartsWith("1765000000`ts1`t要你同意：買 100 股`t買`tmac1`t") -and $last.EndsWith("`t-`t$ssig`tterminal`t") -and -not (Test-Path -LiteralPath $PF) }
KitJ decisions verify --pub $spub --json; $r1 = $rc; $j1 = J
Kit decisions verify; $r3 = $rc; $o3 = $out
[IO.File]::AppendAllText($DL, $last.Replace("`t買`t", "`t不買`t") + "`n1765000001`ts2`t要你同意：換金鑰`t好`tmac1`t`t`t-`t`n", $U8)
KitJ decisions verify --pub "@$H/.config/herdr-app/sign/pub.txt" --json; $r2 = $rc; $j2 = J
Kit decisions verify --pub $spub; $o4 = $out
KitJ decisions verify --pub 'xyz' --json; $r5 = $rc; $j5 = J
Check 'decisions verify: good: exit 0 (no --pub: pub.txt, said not pinned); an answer changed: bad, no signature: missing, exit 1; a bad key: usage' { $r1 -eq 0 -and $j1.checked -eq 1 -and $j1.ok -eq 1 -and @($j1.bad).Count -eq 0 -and $j1.pinned -eq $false -and (($r3 -eq 0 -and $o3.Contains('沒有釘住') -and $o3.Contains('簽過的決定 1 筆：對 1 筆')) -or (-not $OnWindows -and (Test-Path -LiteralPath '/etc/herdr/decision-sign.pub'))) -and $r2 -eq 1 -and $j2.checked -eq 3 -and $j2.ok -eq 1 -and (@($j2.bad | ForEach-Object { "$($_.id):$($_.why):$($_.answer)" }) -join ',') -ceq 's1:bad:不買,s2:missing:好' -and $j2.bad[0].at -eq 1765000000000 -and $o4.Contains('簽章不對：s1（') -and $o4.Contains('沒有簽章：s2（') -and $o4.Contains('簽過的決定 3 筆：對 1 筆，不對或沒簽 2 筆') -and $r5 -ne 0 -and $j5.error.code -ceq 'usage' }
# ---------- structured waits and one event inlet: kit task act --wait, kit event, patrol (kit 0.31.0, kit api 1.38) ----------
# tests/sh/task.sh has the rest, with both kits (the same output)
Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB -ErrorAction SilentlyContinue
W "$TK/conf/tabs/t6/tab.tsv" "agent`tci6`n"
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
# ---------- pending --fyi, an answer taken back within 10 seconds; the 3 shas on a card; a meeting's step, options, members (kit 0.32.0, kit api 1.46) ----------
$DL = Join-Path $TK 'conf/decisions.log'; $AF = Join-Path $TK 'conf/notes/pending/.answered/f1'
Kit pending add --no-task t --keep --id f1 --fyi '看一下早報'; $o0 = $out
Kit pending add --no-task t --keep --id f2 --fyi --sign '兩個都給'; $r1 = $rc
KitJ status --json; $p = @((J).pending | Where-Object { $_.id -ceq 'f1' })
Kit pending; $o1 = $out
KitJ pending answer f1 看過了 --json; $j2 = J
KitJ pending undo f1 --json; $r3 = $rc; $j3 = J
Check 'pending add --fyi: a TAB fyi line, fyi true, 看就好 in the list (not with --sign); answer --json undo 10 s on; undo: back, 收回 in decisions.log' { (ReadT (Join-Path $TK 'conf/notes/pending/f1')).Contains("`n`tfyi`n") -and $r1 -ne 0 -and $p[0].fyi -eq $true -and $o1.Contains('  看就好') -and $j2.undo -gt 1e12 -and $r3 -eq 0 -and $j3.undone -ceq '看過了' -and (Test-Path -LiteralPath (Join-Path $TK 'conf/notes/pending/f1')) -and -not (Test-Path -LiteralPath $AF) -and (@((ReadT $DL).TrimEnd("`n").Split("`n"))[-2..-1] | ForEach-Object { $_.Split("`t")[3] }) -join '|' -ceq '看過了|收回：看過了' }
KitJ pending answer f1 好 --json
$l = @((ReadT $AF).Split("`n")); $l[0] = [string]([DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 11); W $AF ($l -join "`n")
KitJ pending undo f1 --json; $r4 = $rc; $j4 = J
KitJ pending undo nope --json; $r5 = $rc; $j5 = J
Check 'pending undo: after 10 s too-late; none answered: not_found' { $r4 -ne 0 -and $j4.error.code -ceq 'too-late' -and $r5 -ne 0 -and $j5.error.code -ceq 'not_found' }
KitJ task new '送審' --json; $u = (J).id
Kit task set $u sent ABCDEF1; Kit task set $u reviewed abcdef1234; KitJ task show $u --json; $j1 = J
Kit task set $u live 1234567; KitJ task show $u --json; $j2 = J; Kit task show $u; $o2 = $out
Kit task set $u live xyz; $r3 = $rc; Kit task set $u sent a b; $r4 = $rc
Check 'task set sent|reviewed|live: shas on the card (lowercase), ok when sent and reviewed agree, same when all three; 送審 line; not hex: usage' { $j1.shas.sent -ceq 'abcdef1' -and $j1.shas.reviewed -ceq 'abcdef1234' -and @($j1.shas.live).Count -eq 0 -and $j1.shas.ok -eq $true -and $j1.shas.same -eq $false -and $j2.shas.same -eq $false -and $o2.Contains('送審：abcdef1　審查 OK：abcdef1　實際裝的：') -and $o2.Contains(' 1234567（回報）（送審和審查一樣；') -and $j2.shas.live[0].machine -and $j2.shas.live[0].sha -ceq '1234567' -and $r3 -ne 0 -and $r4 -ne 0 }
$env:HC_TERMINAL_ID = 't7'; Kit task meet $u --with 'dev,qa' '用哪個？'; Kit task say $u --kind reply '我選 A'; Remove-Item env:HC_TERMINAL_ID
Kit task meet $u --step 2 --option 'A：改 parser' --option 'B：重寫' --recommend 1; $r1 = $rc
Kit task meet $u --recommend 3; $r2 = $rc; Kit task meet $u --step 5; $r3 = $rc
KitJ task show $u --json; $m = @((J).meets)[0]; Kit task show $u; $o4 = $out
Check 'task meet --step --option --recommend: on the open meeting; meets step, members (replied, its text), options, conclusion; text shows them' { $r1 -eq 0 -and $r2 -ne 0 -and $r3 -ne 0 -and $m.step -eq 2 -and (@($m.members | ForEach-Object { "$($_.agent):$($_.replied):$($_.text)" }) -join '|') -ceq 'dev:True:我選 A|qa:False:' -and (@($m.options | ForEach-Object { "$($_.n):$($_.text):$($_.recommended)" }) -join '|') -ceq '1:A：改 parser:True|2:B：重寫:False' -and $null -eq $m.conclusion -and $o4.Contains('（dev、qa；回了 1/2；第 2 步）') -and $o4.Contains('  做法 1：A：改 parser（主管建議）') }
# ---------- #234 screenshots on a card: act K done --shot, say --shot, kit task shot; #261 --wait ci:<sha>@next (kit 0.32.37, kit api 1.66) ----------
# tests/sh/task.sh has the rest (each refusal, far cards, a rerun queued), with both kits (the same output)
Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB -ErrorAction SilentlyContinue
KitJ task new '附圖' --json; $u = (J).id; Kit task act $u '改畫面'
$img = Join-Path $TK 'shot a.png'; [IO.File]::WriteAllBytes($img, [byte[]](0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x41, 0x42)); W (Join-Path $TK 'bad.png') 'not an image'
Kit task act $u 1 done --proof '看了 /etc/hosts' --shot $img; $r1 = $rc
Kit task say $u '畫面' --shot (Join-Path $TK 'bad.png'); $r2 = $rc; $o2 = $out
Kit task say $u '畫面' --shot $img; $r3 = $rc
KitJ task show $u --json; $j = J; $nm = [string]@($j.shots)[0].name
KitJ task shot $u $nm; $b = $out; KitJ task shot $u $nm --path; $pa = $out
Kit task shot $u '../1.tsv'; $r4 = $rc; Kit task show $u; $o5 = $out
Check '#234 act K done --shot, say --shot: kept under <N>.shots, shots in show --json (act null for a say); not an image: usage; task shot: base64 of the bytes, --path; a traversal: refused; show lists 截圖：' { $r1 -eq 0 -and $r2 -ne 0 -and $o2.Contains('--shot 不是圖檔') -and $r3 -eq 0 -and @($j.shots).Count -eq 2 -and $nm -cmatch '^[0-9]{10}-1-shot_a\.png\z' -and @($j.shots)[0].act -eq 1 -and $null -eq @($j.shots)[1].act -and @($j.shots)[1].bytes -eq 10 -and (Keys @($j.shots)[0]) -ceq 'name,at,act,by,bytes' -and [Convert]::FromBase64String($b.Trim()).Length -eq 10 -and (Test-Path -LiteralPath $pa.Trim() -PathType Leaf) -and $r4 -ne 0 -and $o5.Contains("  截圖：$nm") }
Kit event ci abc1234 fail; Kit task act $u '等下一次' --wait ci:abc1234@next; $o6 = $out
$m1 = @((ReadT "$TD/$u.tsv").Split("`n") | Where-Object { $_.Split("`t").Count -ge 6 -and $_.Split("`t")[1] -ceq 'met' }).Count
Kit event ci abc1234 ok
$m2 = @((ReadT "$TD/$u.tsv").Split("`n") | Where-Object { $c = $_.Split("`t"); $c.Count -ge 6 -and $c[1] -ceq 'met' -and $c[5] -ceq '2|ok' }).Count
Check '#261 --wait ci:<sha>@next: the red before not counted; met by the next result' { $o6.Contains('等下一次結果（之前的不算）') -and $m1 -eq 0 -and $m2 -eq 1 }
# ---------- #259: jay's 通過 on a card's 驗收 closes it, its open actions not his moved to 「#N 的後續：…」; patrol asks the tab of an old 要你做 with no way to do it (kit 0.32.39) ----------
# tests/sh/task.sh has the rest (要改, a card with nothing open, takers, owners told, each kind of question), with both kits (the same output)
Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB -ErrorAction SilentlyContinue
KitJ task new '要驗收的卡' --channel ops --json; $u = (J).id
$env:PATH = $withHc; Kit task act $u '部署' --agent dev --wait ci:def5678; $env:PATH = $noHc
Kit task act $u '站長自己看'; Kit pending add --keep --id va --task $u '驗收：要驗收的卡' --choice 通過 --choice 要改
$env:PATH = $withHc; Kit pending answer va 通過; $o1 = $out; $env:PATH = $noHc
KitJ task show $u --json; $j1 = J; $m = $u + 1; KitJ task show $m --json; $j2 = J
$j2a = @($j2.acts); $j2s = "title=$($j2.title) for_you=$($j2.for_you) acts=$($j2a.Count) agent=$(if ($j2a.Count) { $j2a[0].agent }) wait=$(if ($j2a.Count) { $j2a[0].wait.key })"   # (split: Windows PowerShell 5.1 went red here with one check for all)
Check '#259 驗收 通過: said where the open action went, the card done' { $o1.Contains("#$u 站長驗收通過，收卡了；還沒做完的 1 項搬到 #$m") -and $j1.state -ceq 'done' }
Check '#259 驗收 通過: 「#N 的後續：…」 in the same channel, not for jay' { $j2s -and $j2.title -ceq "#$u 的後續：要驗收的卡" -and $j2.channel -ceq 'ops' -and $j2.for_you -ceq 'none' }
Check '#259 驗收 通過: dev''s open action moved with its wait (jay''s not moved)' { $j2s -and $j2a.Count -eq 1 -and $j2a[0].agent -ceq 'dev' -and $j2a[0].wait.key -ceq 'def5678' }
$pd = Join-Path $TK 'conf/notes/pending'; $old = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 90000
W "$pd/ho" "`n`n`n$old`n要你做：把金鑰放進去`n`nt7`n`n做好了`n"; W "$pd/hl" "`n`n`n$old`n要你做：打開 https://x.example/a`n`nt7`n`n做好了`n"
$env:PATH = $withHc; Kit office patrol; $o2 = $out; Kit office patrol; $o3 = $out; $env:PATH = $noHc
Check '#259 patrol: an old 要你做 with no way to do it: its tab told once a day; one with a link: not' { $o2.Contains('題目 ho 沒寫怎麼做：提醒了 t7') -and -not $o2.Contains('題目 hl') -and -not $o3.Contains('沒寫怎麼做') -and @(Log | Where-Object { $_.Contains('題目 ho『要你做：把金鑰放進去』站長不知道怎麼做') }).Count -eq 1 }
# ---------- 0.32.42: a question on card N carries that card's title and channel in kit pending --json (#283) ----------
KitJ task new '手機上的卡' --channel ops --json; $u = (J).id
Kit pending add --keep --id tt283 --task $u '要你同意：手機上看得到卡名' --choice 可以 --choice 不行
KitJ pending --json; $p283 = @((J).pending | Where-Object { $_.id -ceq 'tt283' })
Check '#283 pending --json: task_title and task_channel from its card' { $p283.Count -eq 1 -and $p283[0].task -eq $u -and $p283[0].task_title -ceq '手機上的卡' -and $p283[0].task_channel -ceq 'ops' }
$env:HC_TERMINAL_ID = 't9'; Kit pending add --keep --id nt1 '要你決定：沒說哪張卡' --choice 好; $r1 = $rc; $o1 = $out; Remove-Item env:HC_TERMINAL_ID   # (only a cell must say which card)
Kit pending add --keep --id nt2 --no-task '整台機器的事' '要你決定：整台的' --choice 好; $r2 = $rc
Kit pending; $o3 = $out
Check 'pending add for jay with no card: refused (--task / --no-task); --task: posted, #N 卡名： in kit pending; --no-task: posted, its why shown' { $r1 -ne 0 -and $o1.Contains('--task <卡號>') -and -not (Test-Path -LiteralPath (Join-Path $TK 'conf/notes/pending/nt1')) -and $r2 -eq 0 -and $o3.Contains("tt283：#$u 手機上的卡：要你同意：手機上看得到卡名（") -and $o3.Contains('  沒有卡：整台機器的事') }
Pop-Location
} finally { Done }
