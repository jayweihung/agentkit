. (Join-Path $PSScriptRoot "../lib.ps1")
$env:TASK_ACTMANY = '1000'   # the cards here gather many actions; the reminder (#90) is checked in tests/sh/task.sh
try {
# ---------- kit task: a task card the agents (and you) work on together (kit 0.23.0, kit api 1.28; 0.24.0, 1.29; 0.25.0, 1.30; 0.27.0, 1.32) ----------
# tests/sh/task.sh has the rest, with both kits (the same output)
. Task-Setup   # (the cards, the fake hc, J, Keys, Log, TabTask: tests/lib.ps1; tests/ps/task2.ps1, task3.ps1 have the rest, from its own cards)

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
# (#291) a hc.exe in a later PATH folder: the first folder's hc (the fake hc.cmd) is the one asked, as Windows looks (kit-rs.exe too)
if ($OnWindows) { $HX = Join-Path $T 'hcexe'; [void](New-Item -ItemType Directory -Force -Path $HX); Copy-Item (Join-Path $env:SystemRoot 'System32\whoami.exe') (Join-Path $HX 'hc.exe')
    $n0 = @(Log).Count; $env:PATH = $withHc + $sep + $HX; KitJ task say 1 'PATH 的順序' --json; $env:PATH = $noHc
    Check 'task say: the first PATH folder''s hc (a hc.cmd) before a hc.exe in a later one' { @(Log).Count -gt $n0 -and (@(Log) -join "`n").Contains('PATH 的順序') } }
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
Pop-Location
} catch { Stopped $_ } finally { Done }
