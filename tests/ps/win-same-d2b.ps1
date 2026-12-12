. (Join-Path $PSScriptRoot "../lib.ps1")
try {
Kit init $TEAM
# #291 Windows D2 (second half): compact, usage, ci-template, api, version, help, a command kit does not have, office's and
# channel's words it does not take, diff, update, collect, task stopcheck (text, --hook --json), ls, list's words, pending
# list|--lines|its words, event with none: kit-rs.exe's alone on Windows (kit.ps1 goes). Only kit-rs.exe is run here (never
# kit.ps1), what it says checked against what is written here, never a 3. Windows without kit-rs.exe of this commit (KIT_RS):
# red, not skipped: kit.cmd has nothing else for these once kit.ps1 goes.
if ($OnWindows) { Check 'kit-rs.exe of this commit there (KIT_RS)' { [bool]$script:RsExe } }
function Rs([bool]$err, $in) { # kit-rs.exe ARGS (kit.cmd's environment), IN on stdin when given: $out (stderr too: ERR), $rc
    $a = @($args | ForEach-Object { [string]$_ })
    $keep = @{}; foreach ($k in 'HOME', 'AGENTKIT_CONFIG', 'KIT_RS_TOP', 'KIT_RS_PS1') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }
    if ($OnWindows) { $env:HOME = $env:USERPROFILE }; if (-not $env:AGENTKIT_CONFIG) { $env:AGENTKIT_CONFIG = Join-Path $env:HOME '.config/agentkit' }; Remove-Item env:KIT_RS_TOP -ErrorAction SilentlyContinue; $env:KIT_RS_PS1 = $Kit
    try {
        $o = if ($null -ne $in) { if ($err) { $in | & $script:RsExe @a 2>&1 } else { $in | & $script:RsExe @a 2>$null } } elseif ($err) { & $script:RsExe @a 2>&1 } else { & $script:RsExe @a 2>$null }
        $script:rc = $LASTEXITCODE; $script:out = @($o | ForEach-Object { "$_" }) -join "`n"
    } finally { foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) } }
}
function Own([string]$label, [scriptblock]$ok) { # what Rs left: not a 3, OK true
    $good = $script:rc -ne 3 -and [bool](& $ok)
    Check "kit-rs.exe's own: $label" { $good }
    if (-not $good) { [Console]::WriteLine("  rs($($script:rc)): $($script:out -replace "`n", '⏎')") }
}
if ($script:RsExe) {
$C = Join-Path $H '.config/agentkit'
Push-Location $T
# ---------- compact ----------
Rs $true $null compact t3 queued
Own 'compact (written)' { $rc -eq 0 -and $out -ceq '' -and (ReadT "$C/compact.tsv") -cmatch "^t3`tqueued`t[0-9]+`n\z" }
Rs $true $null compact t3 bogus
Own 'compact: a state it does not take' { $rc -eq 1 -and $out -ceq 'kit: 用法：kit compact <位址> queued|sent|done|clear' -and (ReadT "$C/compact.tsv").StartsWith("t3`tqueued`t") }
# ---------- usage ----------
Rs $false $null usage
Own 'usage (JSON)' { $rc -eq 0 -and $out -cmatch '^\{"claude": .*, "codex": .*, "omp": .*\}$' }
Rs $true $null usage x
Own 'usage: a word it does not take' { $rc -eq 1 -and $out -ceq 'kit: 用法：kit usage' }
# ---------- ci-template ----------
$tpl = (ReadT (Join-Path $Repo 'templates/gitea-kit-check.yaml')) -replace "`r", ''
Rs $false $null ci-template
Own 'ci-template (printed)' { $rc -eq 0 -and $out -ceq $tpl.TrimEnd("`n") }
$cf = Join-Path $T 'ci\wf\kit-check.yaml'
Rs $true $null ci-template $cf
Own 'ci-template FILE (written, its folders made: a \ in the path)' { $rc -eq 0 -and $out -ceq "已寫到 $cf" -and ((ReadT $cf) -replace "`r", '') -ceq $tpl }
Rs $true $null ci-template $T
Own 'ci-template: a folder, not written' { $rc -eq 1 -and $out -ceq "kit: $T 是資料夾：要給檔名" }
# ---------- api, version, help, a command kit does not have ----------
Rs $true $null api
Own 'api' { $rc -eq 0 -and $out -ceq '1.69' }
foreach ($w in 'version', '--version') { Rs $true $null $w
    Own $w { $rc -eq 0 -and $out -cmatch ('^kit ' + [regex]::Escape($KitVer) + '( \([0-9a-f]{7}\))?$') } }
foreach ($w in @('help', '-h', '--help', $null)) { if ($null -eq $w) { Rs $true $null } else { Rs $true $null $w }
    Own "help ($(if ($w) { $w } else { 'no word' }))" { $rc -eq 0 -and $out.StartsWith("kit - 管理 AI 寫程式工具的 rule、skill、MCP 和 agent`n") -and $out -cmatch '(?m)^  kit api  ' } }
Rs $true $null nosuchcmd
Own 'a command kit does not have' { $rc -eq 1 -and $out -ceq 'kit: 沒有這個指令：nosuchcmd（打 kit help）' }
# ---------- office, channel: no word, or one they do not take ----------
$ouse = '用法：kit office say "一句話" [--channel 頻道] [--tab 格子] [--by-owner] [--json] | kit office report ["早報" | --file 檔案] [--json] | kit office patrol [--nudge] [--idle 分鐘] [--json] | kit office metrics [--days 天數] [--json] | kit office mine [--clear 編號 | --cleared] [--json]'
Rs $true $null office
Own 'office (no word): its usage' { $rc -eq 1 -and $out -ceq "kit: $ouse" }
Rs $false $null office bogus --json
Own 'office bogus --json: its usage as JSON' { $rc -eq 1 -and $out -ceq ('{"error": {"code": "usage", "message": "' + $ouse.Replace('"', '\"') + '"}}') }
Rs $true $null channel
Own 'channel (no word): its usage' { $rc -eq 1 -and $out.StartsWith('kit: 用法：kit channel list [--agent agent] [--json] | ') }
Rs $true $null channel bogus
Own 'channel bogus: its usage' { $rc -eq 1 -and $out.StartsWith('kit: 用法：kit channel list ') }
# ---------- ls, list's words ----------
Rs $true $null ls
Own 'ls: kit list' { $rc -eq 0 -and $out -cmatch '(?m)^R[ N] rule:security$' }
Rs $false $null ls --json
Own 'ls --json' { $rc -eq 0 -and $out.StartsWith('{') -and $out.Contains('"sources": [') }
Rs $true $null list x
Own 'list x: its usage' { $rc -eq 1 -and $out -ceq 'kit: 用法：kit list [--json [--dir 資料夾] [--pid 程式編號]]' }
# ---------- diff, update (git diff --no-index: Windows has no diff) ----------
$G = "$TEAM/skills/gerrit-review/SKILL.md"; $g0 = ReadT $G; $F = Join-Path $T 'from\gerrit-review'; W "$F/SKILL.md" $g0
Rs $true $null diff skill gerrit-review --from $F
Own 'diff: the same' { $rc -eq 0 -and $out -ceq '一樣，沒有要更新的' }
W "$F/SKILL.md" ($g0 + "d2b line`n")
Rs $true $null diff gerrit-review --from $F
Own 'diff: what changed (its kind found)' { $rc -eq 0 -and $out -cmatch '(?m)^\+d2b line$' -and (ReadT $G) -ceq $g0 }
Rs $true $null update gerrit-review --from $F
Own 'update: not brought in by kit new --from, not written' { $rc -eq 1 -and $out.Contains('skill:gerrit-review 不是這台用 kit new --from 帶進來的') -and (ReadT $G) -ceq $g0 }
Rs $true $null update gerrit-review --from $F --force
Own 'update --force (written, state.tsv''s from)' { $rc -eq 0 -and $out.StartsWith('已更新 skills/gerrit-review/SKILL.md（在 team）') -and (ReadT $G) -ceq ($g0 + "d2b line`n") -and (ReadT "$C/state.tsv").Contains("from`tskill:gerrit-review@") }
Rs $true $null update gerrit-review --from $F
Own 'update: the same now' { $rc -eq 0 -and $out -ceq '一樣，沒有要更新的' }
Rs $true $null diff gerrit-review
Own 'diff with no --from: its usage' { $rc -eq 1 -and $out -ceq 'kit: 用法：kit diff [種類] <名字> --from 本機資料夾 [--to 來源]' }
W $G $g0
# ---------- collect (a local repo plays the author) ----------
function FileUrl([string]$p) { $p = $p.Replace('\', '/'); if ($p.StartsWith('/')) { "file://$p" } else { "file:///$p" } }
$UP = Join-Path $T 'upstream'; $CO = Join-Path $T 'collector'
W "$UP/skills/foo/SKILL.md" "---`nname: foo`ndescription: Upstream foo.`n---`nfoo v1`n"; W "$UP/skills/foo/scripts/run.sh" "echo hi`n"
W "$UP/LICENSE" "MIT License`n`nPermission is hereby granted, free of charge, ...`n"
foreach ($g in @('init', '-q'), @('config', 'user.name', 'a'), @('config', 'user.email', 'a@a'), @('add', '-A'), @('commit', '-qm', 'v1')) { & git -C $UP @g 2>&1 | Out-Null }
W "$CO/kit.yaml" "name: collector`ncollect_sources: [$(FileUrl $UP)]`n"
Push-Location $CO
Rs $false $null collect (FileUrl $UP) --look
Own 'collect --look (JSON, nothing written)' { $rc -eq 0 -and $out.StartsWith('{"source": "collector", ') -and $out.Contains('"name": "foo"') -and $out.Contains('"license": "MIT"') -and -not (Test-Path -LiteralPath "$CO/skills") }
Rs $true $null collect (FileUrl $UP) --path skills/foo
$v1 = "$(& git -C $UP rev-parse HEAD)".Trim()
Own 'collect (the skill and its LICENSE copied, third_party.lock)' { $rc -eq 0 -and $out.Contains('已收 skill:foo') -and (ReadT "$CO/skills/foo/SKILL.md").Contains('foo v1') -and (ReadT "$CO/skills/foo/LICENSE").StartsWith('MIT License') -and
    (Test-Path -LiteralPath "$CO/skills/foo/scripts/run.sh") -and $out.Contains('scripts/run.sh') -and @((ReadT "$CO/third_party.lock") -split "`n" | Where-Object { $f = $_.Split("`t"); $f[0] -ceq 'foo' -and $f[4] -ceq $v1 -and $f[5] -ceq 'MIT' }).Count -eq 1 }
Rs $true $null collect --dates
Own 'collect --dates: none to ask' { $rc -eq 0 -and $out.Contains('補了 0 個日期') }
Rs $true $null collect nosuch
Own 'collect a name never collected' { $rc -eq 1 -and $out -ceq 'kit: collector 的 third_party.lock 裡沒有 nosuch（第一次收要給網址）' }
Pop-Location
# ---------- task stopcheck (text; --hook --json), pending's words, event with none ----------
. Task-Setup
KitJ task new 'd2b 卡' --json; $e = (J).id
$env:HC_TERMINAL_ID = 't7'; Kit task take $e; Kit task act $e '寫 d2b 測試'
Rs $true $null task stopcheck
Own 'task stopcheck (text)' { $rc -eq 0 -and $out -ceq "任務 #$e 還有：行動 #1 寫 d2b 測試" }
Rs $true $null task stopcheck --bogus
Own 'task stopcheck --bogus: kit task''s usage' { $rc -eq 1 -and $out.StartsWith('kit: 用法：kit task new ') }
Rs $true '{}' task stopcheck --hook --json
Own 'task stopcheck --hook --json: blocked once, as JSON' { $rc -eq 0 -and $out.StartsWith('{"decision": "block", "reason": "這格還有任務上的事沒做完：') -and $out.Contains("任務 #$e 還有：行動 #1 寫 d2b 測試") }
Remove-Item env:HC_TERMINAL_ID
Rs $true $null pending list
Own 'pending list' { $rc -eq 0 -and -not $out.Contains('用法') }
Rs $true $null pending --lines
Own 'pending --lines' { $rc -eq 0 -and $out -ceq '' }
Rs $true $null pending bogus
Own 'pending bogus: its usage' { $rc -eq 1 -and $out.StartsWith('kit: 用法：kit pending') }
Rs $true $null event
Own 'event with no words: its usage' { $rc -eq 1 -and $out.StartsWith('kit: 用法：kit event ci|scratch|pr|deploy|review|ask|on|act ') }
Pop-Location; Pop-Location
}
} catch { Stopped $_ } finally { Done }
