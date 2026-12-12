. (Join-Path $PSScriptRoot "../lib.ps1")
$env:TASK_ACTMANY = '1000'   # the cards here gather many actions; the reminder (#90) is checked in tests/sh/task.sh
try {
# ---------- kit office: one sentence for the supervisor, a patrol of the stuck tasks (kit 0.26.0, kit api 1.31) ----------
# tests/sh/office.sh has the rest, with both kits (the same output)
Remove-Item env:HC_TERMINAL_ID, env:KIT_TAB -ErrorAction SilentlyContinue
$OF = Join-Path $T 'office'; $Wd = Join-Path $OF 'Office'; $TD = Join-Path $OF 'conf/notes/tasks'
[void](New-Item -ItemType Directory -Force -Path $Wd); & git -C $Wd init -q 2>$null
W "$OF/conf/tabs/t3/tab.tsv" "agent`tboss`n"; W "$OF/conf/tabs/t7/tab.tsv" "agent`tdev`n"
$FH = Join-Path $OF 'fakehc'
W "$FH/fake.ps1" "if (`$args -contains '--help') { [Console]::Out.WriteLine('--ttl'); exit 0 }; if (`$args[0] -ceq 'get') { [Console]::Out.WriteLine('{`"pid`": 1, `"status`": `"idle`"}'); exit 0 }; [IO.File]::AppendAllText((Join-Path `$env:FH 'log'), [regex]::new(' [0-2][0-9]:[0-5][0-9] ').Replace((`$args -join ' '), ' ', 1) + `"``n`"); if (`$args[0] -ceq 'put') { [Console]::Out.WriteLine('{`"path`": `"/in/' + `$args[1] + '/' + (Split-Path -Leaf `$args[2]) + '`"}') } else { [Console]::Out.WriteLine('{`"queued`":true}') }; exit 0`n"
if ($OnWindows) { W "$FH/bin/hc.cmd" "@`"$Exe`" -NoProfile -ExecutionPolicy Bypass -File `"$FH\fake.ps1`" %*`r`n" }
else { W "$FH/bin/hc" "#!/bin/sh`nexec '$Exe' -NoProfile -File '$FH/fake.ps1' `"`$@`"`n"; & chmod +x "$FH/bin/hc" }
$env:FH = $FH; $env:AGENTKIT_CONFIG = Join-Path $OF 'conf'; $noHc = $env:PATH; $withHc = (Join-Path $FH 'bin') + $sep + $env:PATH
function J { $j = $null; try { $j = $script:out | ConvertFrom-Json } catch { }; $j }
function Log { $f = Join-Path $FH 'log'; if (Test-Path -LiteralPath $f) { @((ReadT $f) -split "`n" | Where-Object { $_ }) } else { @() } }
function Lines([string]$n) { @((ReadT "$TD/$n.tsv").TrimEnd("`n").Split("`n") | ForEach-Object { , $_.Split("`t") }) }
$U = New-Object System.Text.UTF8Encoding $false
$S = '幫我把手機 App 的登入頁改成用指紋，然後順便檢查一下設定頁在小螢幕上的排版有沒有跑掉'
Push-Location $Wd

$env:PATH = $withHc; KitJ office say $S --json; $j = J; $env:PATH = $noHc
$l = Lines 1
Check 'office say: a task (title cut to 80 bytes, whole characters), the sentence its first reply, a notice; sent to the boss tab' { $rc -eq 0 -and $j.id -eq 1 -and $j.boss -ceq 'boss' -and $j.tab -ceq 't3' -and $j.sent -eq $true -and $l.Count -eq 3 -and $l[0][1] -ceq 'new' -and $l[0][5] -ceq 'office' -and $U.GetByteCount($l[0][4]) -le 80 -and $U.GetByteCount($l[0][4]) -gt 76 -and $S.StartsWith($l[0][4], [StringComparison]::Ordinal) -and $l[1][1] -ceq 'reply' -and $l[1][4] -ceq $S -and $l[2][1] -ceq 'notice' -and $l[2][4] -ceq '交給主管 boss（t3）' -and $l[2][5] -ceq 'boss' }
Check 'office say: hc gets [#channel #N] 新的一句話 and the office steps, keyed by the notice line' { @(Log).Count -eq 1 -and (@(Log)[0]) -cmatch '^send --json --queue --key task:1:[0-9]+:3 t3 ' -and (@(Log)[0]).EndsWith("t3 [#office #1] 新的一句話：$S。照辦公室流程：問清楚（kit pending add --task 1 --choice …）、寫目標和怎麼驗（kit task set 1 goal|verify …）、拆行動派工（kit task act 1 … --agent …；kit task say 1 --to …）。") }
Kit office say '短的' --channel home
Check 'office say: the boss tab not reached: said, kept, exit 0' { $rc -eq 0 -and $out.Contains("開了任務 #2：短的`n") -and $out.Contains('交給主管 boss（t3），沒送到') -and (Lines 2)[0][5] -ceq 'home' }
W "$OF/conf/office.conf" "# who is the boss`nboss=lead`r`n"
KitJ office say '沒有主管格' --json; $j = J
KitJ status --json; $st = J
Check 'office say: no tab bound to office.conf''s boss: a notice, not sent, exit 0; status --json: office' { $rc -eq 0 -and $j.id -eq 3 -and $j.boss -ceq 'lead' -and $null -eq $j.tab -and $j.sent -eq $false -and (Lines 3)[2][4] -ceq '還沒有主管格（office.conf 的 boss=）' -and $st.office.boss -ceq 'lead' -and $null -eq $st.office.tab -and $out.Contains("`"tasks`": [") -and $out.IndexOf('"office": {"boss": "lead", "tab": null},') -gt $out.IndexOf('"tasks": [') }
W "$OF/conf/office.conf" "boss=Lead`n"
KitJ office say x --json; $r1 = $rc; $j1 = J
KitJ office say ('0' * 301) --json; $r2 = $rc; $j2 = J
Kit office say x --channel Bad.Name; $r3 = $rc; $o3 = $out
Kit office say; $r4 = $rc
Check 'office say: a bad boss name, too long, a bad channel, nothing to say: refused, no task made' { $r1 -ne 0 -and $j1.error.code -ceq 'usage' -and $r2 -ne 0 -and $j2.error.code -ceq 'too-long' -and $r3 -ne 0 -and $o3.Contains('頻道名稱') -and $r4 -ne 0 -and -not (Test-Path -LiteralPath "$TD/4.tsv") }
Remove-Item -LiteralPath "$OF/conf/office.conf"
KitJ status --json; $st = J
Check 'status --json: no office.conf: boss and its bound tab' { $st.office.boss -ceq 'boss' -and $st.office.tab -ceq 't3' }

# patrol, on a fake clock: lines written 3 hours back
$now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds(); $o = $now - 10800
W "$TD/7.tsv" "$o`tnew`t`t`t卡住的`toffice`n$o`ttake`tdev`tt7`t`t`n$o`tact`t`t`t一`t|`n$o`tact`tdev`tt7`t二`t1|`n$o`tactdone`t`t`t一`t1`n$o`task`tdev`tt7`t要你決定`tq1`n"
W "$TD/8.tsv" "$o`tnew`t`t`t沒人接`t`n"
Kit pending add --no-task t --keep --id q1 '要你決定'   # (its ask line: in 7.tsv above)
$pf = Join-Path $OF 'conf/notes/pending/q1'; $pl = (ReadT $pf).Split("`n"); $pl[3] = "$o"; W $pf ($pl -join "`n")
KitJ office patrol --json; $j = J
Check 'office patrol --json: taken and quiet 2h (idle), an action whose after are done 2h (act); not a new one, nor one asked of you 1h ago (#335: it waits on you)' { $rc -eq 0 -and (@($j.stuck | ForEach-Object { "$($_.id):$($_.why):$($_.text)" }) -join ',') -ceq '7:idle:卡住的,7:act:二' -and $j.stuck[0].since -eq $o * 1000 }
Kit office patrol
Check 'office patrol: one line each' { $out -ceq "#7 很久沒有動靜（3 小時前起）：卡住的`n#7 等的行動都做完了還沒開始（3 小時前起）：二" }
# #286: patrol did not run for ~3 h (the Mac down): not counted, nothing stuck; the gap in down.tsv (as tests/sh/office.sh)
W "$OF/conf/patrol.beat" "$($o + 60)`n"; Kit office patrol; $dw = ReadT "$OF/conf/down.tsv"
Check 'office patrol: the hours patrol did not run are not counted: nothing stuck; down.tsv has the gap' { $out -ceq '（沒有卡住的任務）' -and $dw.Split("`t")[0] -ceq "$($o + 60)" }
Remove-Item -LiteralPath "$OF/conf/down.tsv", "$OF/conf/patrol.beat" -ErrorAction SilentlyContinue
KitJ office patrol --idle 600 --json; $j = J
Check 'office patrol --idle MIN: the idle window (an ask of you: not stuck, #335)' { $rc -eq 0 -and @($j.stuck).Count -eq 0 }
$env:PATH = $withHc; Kit office patrol --nudge --json; $j = J; $env:PATH = $noHc   # (Kit: stdout and stderr, only the JSON)
Check 'office patrol --nudge --json: only the JSON (stderr too); said to the takers through kit task say, a reply line each; ask (waits on you, #335): not stuck, not said' { @($j.stuck).Count -eq 2 -and @(Log).Count -eq 3 -and -not (@(Log) -join "`n").Contains('問的事還沒有回') -and (@(Log) -join "`n").Contains('t7 [#office #7] 巡邏：很久沒有動靜，現在卡在哪？') -and (@(Log) -join "`n").Contains('t7 [#office #7] 巡邏：等的行動都做完了還沒開始，現在卡在哪？') -and @(Lines 7 | Where-Object { $_[1] -ceq 'reply' -and $_[4].StartsWith('巡邏：', [StringComparison]::Ordinal) }).Count -eq 2 }
$env:PATH = $withHc; Kit office patrol --nudge; $env:PATH = $noHc
Check 'office patrol --nudge again within the idle window: still listed, not said again' { @($out.Split("`n") | Where-Object { $_.StartsWith('#7 ') }).Count -eq 2 -and @(Log).Count -eq 3 }
KitJ office patrol --idle x --json; $r1 = $rc; $j1 = J
Kit office patrol extra; $r2 = $rc
Check 'office patrol: --idle not digits, a word: refused' { $r1 -ne 0 -and $j1.error.code -ceq 'usage' -and $r2 -ne 0 }
Kit api
Check 'api: 1.69' { $out -ceq '1.69' }
$env:PATH = $withHc; Kit office say '登入頁改好了。'; $env:PATH = $noHc
Check 'office say: a sentence already ending in 。: no second 。' { (@(Log) -join "`n").Contains('] 新的一句話：登入頁改好了。照辦公室流程：') }
# patrol: a meeting waiting for replies (kit 0.27.0, kit api 1.32)
W "$TD/20.tsv" "$o`tnew`t`t`t開會的`toffice`n$o`tmeet`t`t`t用哪個？`tdev,boss`n$o`treply`tboss`tt3`t用 A`t`n"
KitJ office patrol --json; $j = J
Check 'office patrol: a meeting open the idle window with an agent not replied (meet)' { (@($j.stuck | Where-Object { $_.id -eq 20 } | ForEach-Object { "$($_.why):$($_.text):$($_.since)" }) -join ',') -ceq "meet:用哪個？:$($o * 1000)" }
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; Kit office patrol --nudge; $env:PATH = $noHc
Check 'office patrol --nudge: a meeting: a notice line, its question again to the agent not replied' { @(Log | Where-Object { $_.EndsWith('t7 [#office #20] 開會：用哪個？請用 kit task say 20 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。') }).Count -eq 1 -and @(Log | Where-Object { $_.Contains(' t3 ') }).Count -eq 0 -and (ReadT "$TD/20.tsv").EndsWith("`tnotice`t`t`t巡邏：會議等回覆，現在卡在哪？`tdev`n") -and $out.Contains('任務 #20 會議 #1 再問一次：用哪個？') }
# patrol: nudged twice in a row with nothing else on the card since: the third to the supervisor (kit 0.31.5, kit api 1.41)
$pn = "$o`treply`t`t`t巡邏：很久沒有動靜，現在卡在哪？`t`n"
W "$TD/21.tsv" ("$o`tnew`t`t`t沒人動`toffice`n$o`ttake`tdev`tt7`t`t`n" + $pn + "$o`treply`tdev`tt7`t在做`t`n" + $pn + $pn)
KitJ office patrol --json; $j = J; $s = @($j.stuck | Where-Object { $_.id -eq 21 })
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; Kit office patrol --nudge; $l1 = @(Log); Kit office patrol --nudge; $env:PATH = $noHc
Check 'office patrol: nudged twice in a row (a line from the taker starts over): nudged 2, escalated; --nudge: to the supervisor, not the taker; not again within the window' { $s.Count -eq 1 -and $s[0].why -ceq 'idle' -and $s[0].nudged -eq 2 -and $s[0].escalated -eq $true -and $l1.Count -eq 1 -and $l1[0].EndsWith('t3 [#office #21] 巡邏：#21 提醒 接的人 2 次都沒動（很久沒有動靜：沒人動），請改派或決定') -and @(Log).Count -eq 1 -and (Lines 21)[-1][5] -ceq 'boss' }
Pop-Location
# kit channel: a channel is a project, the repos it covers and its members (kit 0.30.0, kit api 1.37)
$CH = Join-Path $OF 'chan'; $CW = Join-Path $CH 'Quark.Tech'; [void](New-Item -ItemType Directory -Force -Path $CW); & git -C $CW init -q 2>$null
W "$CH/conf/office.conf" "boss=boss`r`n"; $env:AGENTKIT_CONFIG = Join-Path $CH 'conf'; Push-Location $CW
Kit channel set qt-app --repo qt-app --repo quark-tech --agent t7f --agent home/t1p; $o1 = $out; $r1 = $rc
KitJ channel join qt-app --agent dev --json; $j = J
Kit channel leave qt-app --agent home/t1p; Kit channel set herdr --repo herdr-jay --agent dev
Check 'channel set, join, leave: office.conf lines (the other lines kept, CRLF too), each member once' { $r1 -eq 0 -and $o1 -ceq '頻道 #qt-app：repo qt-app、quark-tech；成員 t7f、home/t1p' -and (@($j.agents) -join ',') -ceq 't7f,home/t1p,dev' -and (ReadT "$CH/conf/office.conf") -ceq "boss=boss`r`nchannel.qt-app.repos=qt-app,quark-tech`nchannel.qt-app.agents=t7f,dev`nchannel.herdr.repos=herdr-jay`nchannel.herdr.agents=dev`n" }
KitJ task new '在 quark-tech 開的' --json; $j = J
Check 'task new in a git repo a channel''s repos= has: that channel' { $j.channel -ceq 'qt-app' }
Kit task new '別的' --channel other
KitJ channel list --json; $c = @((J).channels)
Check 'channel list --json: by name, the ones only on tasks too, tasks by state' { (@($c | ForEach-Object { $_.name }) -join ',') -ceq 'herdr,other,qt-app' -and (@($c[2].PSObject.Properties.Name) -join ',') -ceq 'name,repos,agents,configured,tasks,lead,lead_tab' -and (@($c | ForEach-Object { $_.lead }) -join ',') -ceq 'dev,boss,t7f' -and (@($c[2].repos) -join ',') -ceq 'qt-app,quark-tech' -and (@($c[2].agents) -join ',') -ceq 't7f,dev' -and $c[2].configured -eq $true -and $c[2].tasks.new -eq 1 -and $c[2].tasks.done -eq 0 -and $c[1].configured -eq $false -and $c[1].tasks.new -eq 1 }
KitJ channel list --agent dev --json; $c = @((J).channels)
Check 'channel list --agent: the channels it is a member of (several)' { (@($c | ForEach-Object { $_.name }) -join ',') -ceq 'herdr,qt-app' }
KitJ channel leave nope --agent dev --json; $j = J; $r1 = $rc; Kit channel set Bad; $r2 = $rc
Check 'channel: leave a channel not set (not_found), a bad name: refused' { $r1 -ne 0 -and $j.error.code -ceq 'not_found' -and $r2 -ne 0 }
KitJ channel list --json; $cl = $out; KitJ status --json; $j = J
Check 'status --json: channels after office, each as kit channel list --json has it (kit 0.31.0, kit api 1.38)' { (',' + (@($j.PSObject.Properties.Name) -join ',') + ',').Contains(',office,channels,') -and (ConvertTo-Json -Compress -Depth 5 @($j.channels)) -ceq (ConvertTo-Json -Compress -Depth 5 @(($cl | ConvertFrom-Json).channels)) -and @($j.channels).Count -eq 3 }
# kit channel say|reply|show: talk in a channel, its lead answers, patrol chases what no one answered (kit 0.31.8, kit api 1.44)
Kit channel set herdr --lead boss; KitJ channel list --json; $c = @((J).channels)
Check 'channel set --lead alone: only the lead= line (repos, members kept); lead: set, else the first member, else the supervisor' { (ReadT "$CH/conf/office.conf").Contains("channel.herdr.repos=herdr-jay`nchannel.herdr.agents=dev`nchannel.herdr.lead=boss`n") -and (@($c | ForEach-Object { "$($_.name):$($_.lead)" }) -join ',') -ceq 'herdr:boss,other:boss,qt-app:t7f' }
W "$CH/conf/tabs/t9/tab.tsv" "agent`tt7f`n"; W "$CH/conf/tabs/t3/tab.tsv" "agent`tdev`n"; $CL = Join-Path $CH 'conf/notes/channels'
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; KitJ channel say qt-app '登入頁要用指紋嗎？' --json; $j1 = J; KitJ channel say herdr '誰管 herdr？' --json; $j2 = J; $env:PATH = $noHc
Check 'channel say: kept (you: no agent, no tab), sent to the lead''s tab; a lead with no tab: kept, sent false' { $j1.id -eq 1 -and $j1.lead -ceq 't7f' -and $j1.sent -eq $true -and (ReadT "$CL/qt-app.tsv").Contains("`tsay`t`t`t登入頁要用指紋嗎？`t`n") -and @(Log).Count -eq 1 -and (@(Log)[0]).EndsWith('chan:qt-app:1 t9 [#qt-app] 使用者 問：登入頁要用指紋嗎？（回：kit channel reply qt-app 1 ''…''）') -and $j2.lead -ceq 'boss' -and $j2.sent -eq $false }
$env:KIT_TAB = 't3'; $env:PATH = $withHc; Kit channel say qt-app 'dev 問'; $env:KIT_TAB = 't9'; KitJ channel reply qt-app 2 '用 A' --json; $j1 = J; KitJ channel reply qt-app 1 '要' --json; $j2 = J; $env:PATH = $noHc; Remove-Item env:KIT_TAB
KitJ channel show qt-app --json; $m = @((J).messages)
Check 'channel reply: linked (answered); an agent asked: told in its tab; you asked: not sent' { $j1.id -eq 3 -and $j1.reply_to -eq 2 -and $j1.tab -ceq 't3' -and $j1.sent -eq $true -and $null -eq $j2.tab -and $j2.sent -eq $false -and (@($m | ForEach-Object { "$($_.id):$($_.from):$($_.reply_to):$($_.answered)" }) -join ',') -ceq '1:::True,2:dev::True,3:t7f:2:False,4:t7f:1:False' -and (@(Log)[-1]).EndsWith('chan:qt-app:3 t3 [#qt-app] t7f 回你的 #2：用 A') }
Kit channel say qt-app '沒人回的'
$o = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 10800
foreach ($f in Get-ChildItem -LiteralPath $CL -File) { W $f.FullName ((@((ReadT $f.FullName).TrimEnd("`n").Split("`n") | ForEach-Object { "$o" + $_.Substring($_.IndexOf("`t")) }) -join "`n") + "`n") }
KitJ office patrol --json; $s = @((J).stuck | Where-Object { $_.why -ceq 'channel' })
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null; $env:PATH = $withHc; Kit office patrol --nudge; $env:PATH = $noHc
Check 'office patrol: unanswered channel questions (id null, channel, msg, lead); --nudge: the lead told, a nudge line' { (@($s | ForEach-Object { "$($_.channel):$($_.msg):$($_.lead):$($_.nudged):$($null -eq $_.id)" }) -join ',') -ceq 'herdr:1:boss:0:True,qt-app:5:t7f:0:True' -and @(Log | Where-Object { $_.EndsWith('--key chan:qt-app:5 --ttl 7200 t9 巡邏：#qt-app 的問題還沒回：沒人回的（回：kit channel reply qt-app 5 ''…''）') }).Count -eq 1 -and (ReadT "$CL/qt-app.tsv").EndsWith("`t5`n") }
W "$CW/design.html" "<h1>稿</h1>`n"; Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:KIT_TAB = 't3'; $env:PATH = $withHc; KitJ channel say qt-app '設計稿看一下' --file design.html --json; $js = J; $env:PATH = $noHc; Remove-Item env:KIT_TAB
KitJ channel show qt-app --json; $fm = @((J).messages)[-1]
Check 'channel say --file: each member (not itself) gets it over hc put, the sentence says where it landed; show --json files' { $js.sent -eq $true -and @(Log)[0] -ceq "put t9 $(Join-Path (Get-Location).ProviderPath 'design.html')" -and (@(Log)[1]).EndsWith("t9 [#qt-app] dev 問：設計稿看一下（附檔：/in/t9/design.html）（回：kit channel reply qt-app $($js.id) '…'）") -and @(Log).Count -eq 2 -and @($fm.files).Count -eq 1 -and $fm.files[0].name -ceq 'design.html' }
$env:KIT_TAB = 't9'; KitJ task new '做指紋登入' --channel qt-app --from-msg 5 --json; $j = J; Remove-Item env:KIT_TAB
Check 'task new --channel --from-msg: the message quoted first, the channel says 開成任務 #N' { (@($j.thread)[1]).text -ceq '「沒人回的」（#qt-app 的訊息 #5，使用者 說的）' -and (ReadT "$CL/qt-app.tsv").EndsWith("`treply`tt7f`tt9`t開成任務 #$($j.id)`t5`n") }
# ---------- office report: the supervisor's morning report kept in kit; office say --tab: the tab it was said from in the card's tabs (kit 0.32.0, kit api 1.46) ----------
$env:AGENTKIT_CONFIG = Join-Path $OF 'conf'
KitJ office report --json; $j0 = J
W "$OF/rep.txt" "早報`r`n昨天做完 3 件  `n`n"
$env:HC_TERMINAL_ID = 't3'; Kit office report --file (Join-Path $OF 'rep.txt'); $r1 = $rc; Remove-Item env:HC_TERMINAL_ID
KitJ office report --json; $j1 = J; Kit office report; $o1 = $out
Kit office report 'x' --file (Join-Path $OF 'rep.txt'); $r2 = $rc
Check 'office report: none yet all null; --file kept (trailing spaces, CR, blank lines off), --json text agent tab; read prints it; words and --file: usage' { $null -eq $j0.text -and $null -eq $j0.at -and $r1 -eq 0 -and $j1.text -ceq "早報`n昨天做完 3 件" -and $j1.agent -ceq 'boss' -and $j1.tab -ceq 't3' -and $j1.at -gt 1e12 -and $o1.Contains("早報`n昨天做完 3 件") -and $r2 -ne 0 }
KitJ office say --tab t7 '這格的事開成任務' --json; $j = J
KitJ task show $j.id --json; $c = J
Kit office say --tab 'a b' 'x'; $r3 = $rc
Check 'office say --tab: from in the JSON, the tab and its agent in the card (a from line), the state still new; a bad tab: usage' { $j.from -ceq 't7' -and (@($c.tabs) -join ',') -ceq 't7' -and (@($c.agents) -join ',') -ceq 'dev' -and $c.state -ceq 'new' -and (ReadT "$TD/$($j.id).tsv").Contains("`tfrom`tdev`tt7`t`t") -and $r3 -ne 0 }
# ---------- your channel question: delivered or not kept (to the supervisor at once when the lead did not get it); this tab's stopcheck lists it until answered (kit 0.32.0, kit api 1.46) ----------
$DC = Join-Path $OF 'deliver'; $env:AGENTKIT_CONFIG = Join-Path $DC 'conf'
W "$DC/conf/tabs/t7/tab.tsv" "agent`tdev`n"; W "$DC/conf/tabs/t3/tab.tsv" "agent`tboss`n"; W "$DC/conf/office.conf" "channel.qt.lead=dev`nchannel.qt2.lead=nobody`n"
Set-Content -LiteralPath (Join-Path $FH 'log') -Value $null
$env:PATH = $withHc; KitJ channel say qt2 '沒人管的?' --json; $j1 = J; Kit channel say qt2 '再問'; $o1 = $out; KitJ channel say qt '有人嗎' --for t9 --json; $j2 = J; $env:PATH = $noHc
KitJ channel show qt2 --json; $m = @((J).messages); KitJ channel show qt --json; $q = J
Check 'channel say from you: delivered kept; the lead has no tab: to the supervisor at once; show --json: delivered, for, lead_tab' { $j1.sent -eq $false -and $j1.delivered.to -ceq 'boss' -and $j1.delivered.tab -ceq 't3' -and $j1.delivered.state -ceq 'sent' -and $o1.Contains('記在 #qt2（訊息 #2），負責的是 nobody，沒送到，改送主管 boss（t3）') -and $j2.sent -eq $true -and $j2.delivered.tab -ceq 't7' -and (@($m[0].PSObject.Properties.Name) -join ',') -ceq 'id,from,tab,at,text,reply_to,answered,files,delivered,for' -and $m[0].delivered.state -ceq 'sent' -and $null -eq $m[0].for -and $q.lead_tab -ceq 't7' -and @($q.messages)[0].for -ceq 't9' -and @(Log | Where-Object { $_.Contains('chan:qt2:1 t3 [#qt2] 站長問：沒人管的?（負責的 nobody 沒收到') }).Count -eq 1 -and @(Log | Where-Object { $_.Contains('t7 [#qt] 使用者（代 t9） 問：有人嗎') }).Count -eq 1 }
$env:HC_TERMINAL_ID = 't3'; KitJ task stopcheck --json; $s1 = J; $env:HC_TERMINAL_ID = 't7'; Kit task stopcheck; $o2 = $out
Kit channel reply qt 1 '有'; Kit task stopcheck; $o3 = $out; Remove-Item env:HC_TERMINAL_ID
Check 'task stopcheck: your channel questions sent to this tab, not answered yet; answered: off' { (@($s1.left | ForEach-Object { "$($_.kind):$($_.channel):$($_.msg):$($null -eq $_.id)" }) -join ',') -ceq 'chan:qt2:1:True,chan:qt2:2:True' -and $o2 -ceq "頻道 #qt 站長問的還沒回（訊息 #1）：有人嗎（回：kit channel reply qt 1 '…'）" -and -not $o3 }
# ---------- office metrics: yesterday's numbers measured once into office-metrics.tsv (kit 0.32.3, kit api 1.52; tests/sh/office.sh has the rest, both kits) ----------
$MX = Join-Path $OF 'mx'; $env:AGENTKIT_CONFIG = Join-Path $MX 'conf'
$Y = [DateTimeOffset]::new([DateTime]::Today).ToUnixTimeSeconds() - 43200; $YD = [DateTime]::Today.AddDays(-1).ToString('yyyy-MM-dd')
W "$MX/conf/tabs/t2/tab.tsv" "agent`tdev`n"; W "$MX/conf/office.conf" "machine=mac`n"
W "$MX/conf/notes/tasks/1.tsv" "$Y`tnew`tdev`tt2`t做 A`tapp`n$($Y + 60)`treply`tdev`tt2`t我先做畫面`t`n$($Y + 90)`tact`tdev`tt2`t等 CI 綠`t|dev`n"
W "$MX/conf/office-sends.tsv" "$Y`tt2`town`n$Y`tt2`tdeny`n"
KitJ office metrics --json; $j = J; $m = @{}; foreach ($x in @($j.metrics)) { $m[$x.name] = $x }
Kit office metrics --days 0; $r1 = $rc; Kit office metrics; $n = @((ReadT "$MX/conf/office-metrics.tsv").TrimEnd("`n").Split("`n")).Count
Check 'office metrics: yesterday measured once (8 rows), send own/all, split talked after, an action that says 等 without --wait: missed by its agent; --days 0: usage' { $j.date -ceq $YD -and (@($j.metrics | ForEach-Object { $_.name }) -join ',') -ceq 'commit,send,split,flow,wait,ci' -and $m['send'].pct -eq 50 -and $m['split'].pct -eq 100 -and $m['wait'].pct -eq 0 -and $m['wait'].miss[0].who -ceq 'dev' -and $r1 -ne 0 -and $n -eq 8 }
# ---------- the office's goal numbers: a goal card over the max, closed by kit 2 hours back under; metrics shows them (kit 0.32.14, kit api 1.59; #79; tests/sh/task.sh compares both kits) ----------
$GL = Join-Path $OF 'goals'; $env:AGENTKIT_CONFIG = Join-Path $GL 'conf'; $TD = Join-Path $GL 'conf/notes/tasks'; $G0 = 1796692079
W "$GL/conf/tabs/t7/tab.tsv" "agent`tdev`n"; W "$GL/conf/office.conf" "machine=gm`ngoals=gm:$GL/goals.json`ngoal.merge_min=30 dev 合併到上線中位數（分）`ngoal.gone=5 dev 沒量到的`n"
W "$GL/goals.json" "{`"merge_min`": 59.9, `"gone`": null, `"at`": $G0}`n"
$env:KIT_NOW = "$G0"; Kit office patrol; $p1 = $out; KitJ office metrics --json; $m1 = J
W "$GL/goals.json" "{`"merge_min`": 12.5, `"at`": $($G0 + 600)}`n"
$env:KIT_NOW = "$($G0 + 600)"; Kit office patrol; $env:KIT_NOW = "$($G0 + 7000)"; Kit office patrol; $l1 = (Lines 1)[-1][1]
$env:KIT_NOW = "$($G0 + 7800)"; Kit office patrol; $p2 = $out; $l2 = (Lines 1)[-1]; KitJ office metrics --json; $m2 = J; Remove-Item env:KIT_NOW
Check 'goals: over the max: a goal card for its owner; metrics --json goals (null: not measured); 2 hours back under: kit marks it done with its --proof' { $p1.Contains('目標超標：合併到上線中位數（分） 59.9（上限 30）→ 開了任務 #1，負責 dev') -and (Lines 1)[1][4] -ceq '優先' -and (Lines 1)[1][5] -ceq 'level' -and (Lines 1)[2][5] -ceq 'goalcard' -and
    (@($m1.goals | ForEach-Object { "$($_.key)=$($_.value)/$($_.max)/$($_.ok)/$($_.owner)/$($_.card)/$($_.at)" }) -join ',') -ceq "merge_min=59.9/30/False/dev/1/${G0}000,gone=/5//dev//${G0}000" -and
    $l1 -cne 'done' -and $l2[1] -ceq 'done' -and $l2[6].StartsWith('合併到上線中位數（分） 從 ', [StringComparison]::Ordinal) -and $l2[6].Contains(' 起 ≤ 30（現在 12.5；') -and $p2.Contains('任務 #1 做完了') -and $null -eq $m2.goals[0].card -and $m2.goals[0].ok -eq $true }
Pop-Location
} catch { Stopped $_ } finally { Done }
