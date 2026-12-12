. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# ---------- push: progress (kit push --status), sending leftovers (kit push --auto), from the Stop hook (#252) ----------
$D = Join-Path $T 'pushauto'; $DW = Join-Path $D 'work'; $R1 = Join-Path $D 'one.git'; $PST = Join-Path $H '.config/agentkit/push'
& git -c init.defaultBranch=main init -q --bare $R1; & git -c init.defaultBranch=main init -q $DW
W "$DW/kit.yaml" "name: work`npush: direct`n"; W "$DW/rules/mine.md" "Mine.`n"
& git -C $DW config user.name tester; & git -C $DW config user.email me@home.example; & git -C $DW config core.autocrlf false
& git -C $DW add -A; & git -C $DW commit -qm init; & git -C $DW remote add one $R1; & git -C $DW push -q one main 2>$null; & git -C $DW fetch -q one 2>$null
Kit init $DW
KitJ push --status --json
Check 'push --status: nothing sent yet: an empty list' { $rc -eq 0 -and $out -ceq '{"pushes": []}' }
# what --status makes of a push that runs, one quiet for a minute, one whose kit is gone, one done
$now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
$dp = Start-Process -FilePath $Exe -ArgumentList '-NoProfile -Command exit' -PassThru; $dp.WaitForExit(); $dead = $dp.Id
function St($n, $beat, $p, $done, $res) { W "$PST/$n.json" ('{"source": "' + $n + '", "dry_run": false, "step": 2, "of": 5, "text": "跑 kit check", "started": ' + $now + '000, "beat": ' + $beat + '000, "pid": ' + $p + ', "done": ' + $done + ', "result": ' + $res + "}`n") }
St 'a' $now $PID 'false' 'null'; St 'b' ($now - 60) $PID 'false' 'null'; St 'c' $now $dead 'false' 'null'; St 'd' ($now - 600) $dead 'true' '{"sent": true, "pr_url": null, "error": null}'
KitJ push --status --json
Check 'push --status: running, stalled by an old beat, stalled by a gone kit, done' { $rc -eq 0 -and $out.Contains("`"pid`": $PID, `"done`": false, `"result`": null, `"stalled`": false}, {`"source`": `"b`"") -and $out.Contains("`"beat`": $($now - 60)000, `"pid`": $PID, `"done`": false, `"result`": null, `"stalled`": true}") -and $out.Contains("`"pid`": $dead, `"done`": false, `"result`": null, `"stalled`": true}") -and $out.EndsWith('"error": null}, "stalled": false}]}') }
KitJ push --status --to a --json
Check 'push --status --to: that source only' { $out.StartsWith('{"pushes": [{"source": "a"') -and -not $out.Contains('"source": "b"') }
Kit push --status
Check 'push --status (for people): a line each, stalled said' { @($out -split "`n") -ccontains 'a：2/5 跑 kit check' -and $out.Contains('b：2/5 跑 kit check（卡住了') }
foreach ($x in 'a', 'b', 'c', 'd') { Remove-Item -Force "$PST/$x.json" }
# a push writes its progress: done, sent, every step
Push-Location $DW
W "$DW/rules/mine.md" "Mine, changed.`n"
Kit push --to work
KitJ push --status --to work --json
Check 'push: its progress says done and sent' { $out.StartsWith('{"pushes": [{"source": "work", "dry_run": false, "step": 5, "of": 5, "text": "送出了"') -and $out.EndsWith('"done": true, "result": {"sent": true, "pr_url": null, "error": null}, "stalled": false}]}') -and (& git --git-dir=$R1 rev-parse main) -eq (& git -C $DW rev-parse HEAD) }
# --auto: not a file changed in the last 10 minutes
W "$DW/rules/mine.md" "Mine, young.`n"; $h0 = & git -C $DW rev-parse HEAD
KitJ push --auto --json
Check 'push --auto: a file changed just now is left (someone may still be editing)' { $rc -eq 0 -and $out -ceq '{"throttled": false, "sources": [{"source": "work", "result": "skipped", "why": "rules/mine.md 10 分鐘內改過，可能還有人在改", "pr_url": null}]}' -and (& git -C $DW rev-parse HEAD) -eq $h0 }
KitJ push --auto --json
Check 'push --auto: at most every 10 minutes' { $rc -eq 0 -and $out -ceq '{"throttled": true, "sources": []}' }
function Old($f) { (Get-Item -LiteralPath $f).LastWriteTime = (Get-Date).AddHours(-1) }
Old "$DW/rules/mine.md"
# waiting for the owner to let a file through (the commit hook's ask): left, nothing approved
Kit pending add --no-task t '要你同意：放行 work 的 1 個檔案' --id allow-work
KitJ push --auto --force --json
Check "push --auto: a source waiting for the owner's 放行 is left" { $out.Contains('"result": "skipped", "why": "等站長放行檔案（kit pending 的 allow-work）"') -and (& git -C $DW rev-parse HEAD) -eq $h0 }
Kit pending done allow-work
# a commit hook saying no: left as it was, said why
$hk = Join-Path $DW '.git/hooks/pre-commit'
W $hk "#!/bin/sh`necho 'hook: ask the owner' >&2`nexit 1`n"; if (-not $OnWindows) { & chmod +x $hk }
KitJ push --auto --force --json
Check 'push --auto: a commit hook refusing: skipped, nothing committed or staged' { $out.Contains('"result": "skipped", "why": "commit 失敗') -and (& git -C $DW rev-parse HEAD) -eq $h0 -and -not (& git -C $DW diff --cached --name-only) }
KitJ push --status --to work --json
Check 'push --status: a push that stopped says why' { $out.Contains('"text": "沒送出"') -and $out.Contains('"done": true, "result": {"sent": false, "pr_url": null, "error": "commit 失敗') }
Remove-Item -Force $hk
# kit check saying no: left
W "$H/.config/agentkit/private-words.txt" "TopSecretName`n"; W "$DW/rules/mine.md" "TopSecretName`n"; Old "$DW/rules/mine.md"
KitJ push --auto --force --json
Check 'push --auto: kit check saying no: skipped, said why' { $out.Contains('"result": "skipped", "why": "kit check 有問題') -and (& git -C $DW rev-parse HEAD) -eq $h0 }
Remove-Item -Force "$H/.config/agentkit/private-words.txt"; W "$DW/rules/mine.md" "Mine, old.`n"; Old "$DW/rules/mine.md"
Kit push --auto --force
Check 'push --auto: an old clean change is sent' { $rc -eq 0 -and @($out -split "`n") -ccontains 'work：送出了' -and (& git --git-dir=$R1 rev-parse main) -eq (& git -C $DW rev-parse HEAD) -and (& git -C $DW log -1 --format=%s) -ceq 'kit: update rule:mine' }
# the Stop hook starts it in the background and never waits for it
W $hk "#!/bin/sh`nsleep 12`n"; if (-not $OnWindows) { & chmod +x $hk }
W "$DW/rules/mine.md" "Mine, from the hook.`n"; Old "$DW/rules/mine.md"; Remove-Item -Force "$PST/auto.stamp"
$env:KIT_PUSH_AUTO = '1'
$sw = [Diagnostics.Stopwatch]::StartNew(); $hout = ('{}' | & $Exe -NoProfile -ExecutionPolicy Bypass -File $Kit task stopcheck --hook 2>&1 | ForEach-Object { "$_" }) -join "`n"; $hrc = $LASTEXITCODE; $sw.Stop()
$env:KIT_PUSH_AUTO = '0'
$secs = $sw.Elapsed.TotalSeconds
Check 'stop hook: kit push --auto in the background, not waited for' { $hrc -eq 0 -and -not $hout -and $secs -lt 5 }
function ReadNow([string]$p) { try { ReadT $p } catch { '' } }   # (kit swaps the file in: for a moment it is not there, 12/12 win-build)
for ($i = 0; $i -lt 80 -and -not (ReadNow "$PST/work.json").Contains('"text": "commit"'); $i++) { Start-Sleep -Milliseconds 250 }
KitJ push --status --to work --json
Check "push --status: the hook's push, running at commit" { $out.Contains('"step": 4, "of": 5, "text": "commit"') -and $out.Contains('"done": false, "result": null, "stalled": false}') }
for ($i = 0; $i -lt 80 -and -not (ReadNow "$PST/auto.log").Contains('work：'); $i++) { Start-Sleep -Milliseconds 500 }   # (the line after the push is done)
Check 'stop hook: the push it started is sent, its log says so' { (ReadT "$PST/work.json").Contains('"sent": true') -and @((ReadT "$PST/auto.log") -split "`n") -ccontains 'work：送出了' -and (& git --git-dir=$R1 rev-parse main) -eq (& git -C $DW rev-parse HEAD) }
Remove-Item -Force $hk
Pop-Location

} catch { Stopped $_ } finally { Done }
