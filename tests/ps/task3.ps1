. (Join-Path $PSScriptRoot "../lib.ps1")
$env:TASK_ACTMANY = '1000'   # the cards here gather many actions; the reminder (#90) is checked in tests/sh/task.sh
try {
. Task-Setup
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
} catch { Stopped $_ } finally { Done }
