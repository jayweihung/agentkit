. (Join-Path $PSScriptRoot "../lib.ps1")
try {
Kit init $TEAM
# #291 action 174 A: status, hold, decisions, approve, task stopcheck --hook, handoff-hook, codex-guard, done by kit-rs.exe on
# Windows (none of them given back to kit.ps1): each twice, kit.ps1 (KIT_RS=off) then kit-rs.exe, SETUP before each; both
# streams, rc and AFTER's the same. NORM: what is not the same from one second to the next ("at") made the same first.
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
# the hooks Codex and omp run (kit.ps1 itself: it hands them to kit-rs.exe before it reads stdin), IN on stdin: kit.ps1's own
# (KIT_RS=off) and through Rs-Hands to kit-rs.exe (KIT_RS set)
function BothIn([string]$label, [string]$in, [scriptblock]$setup, [scriptblock]$after) {
    $a = @($args)
    $run = { param($rs) $kr = $env:KIT_RS; if (-not $rs) { $env:KIT_RS = 'off' }
        try { $o = (($in | & $Exe -NoProfile -ExecutionPolicy Bypass -File $Kit @a 2>&1 | ForEach-Object { "$_" }) -join "`n"); @($o, $LASTEXITCODE) } finally { $env:KIT_RS = $kr } }
    if ($setup) { & $setup }; $p = & $run $false; $pa = if ($after) { & $after } else { '' }
    if ($setup) { & $setup }; $r = & $run ([bool]$script:RsExe); $ra = if ($after) { & $after } else { '' }
    $own = $true   # (kit-rs.exe's own, as kit.cmd runs it: not a 3)
    if ($script:RsExe) { if ($setup) { & $setup }; $keep = @{}; foreach ($k in 'HOME', 'KIT_RS_PS1') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }; $env:HOME = $env:USERPROFILE; $env:KIT_RS_PS1 = $Kit
        try { $do = (($in | & $script:RsExe @a 2>&1 | ForEach-Object { "$_" }) -join "`n"); $dc = $LASTEXITCODE; $own = $dc -ne 3 } finally { foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) } } }
    $same = (Same-Out $p[0] $r[0]) -and ($p[1] -eq $r[1]) -and ("$pa" -ceq "$ra") -and $own
    Check "same (stdin): $label" { $same }
    if (-not $same) { [Console]::WriteLine("  ps($($p[1])): $($p[0] -replace "`n", '⏎')`n  rs($($r[1])): $($r[0] -replace "`n", '⏎')`n  ps files: $("$pa" -replace "`n", '⏎')`n  rs files: $("$ra" -replace "`n", '⏎')`n  kit-rs.exe itself ($dc): $("$do" -replace "`n", '⏎')") }
}
$C = Join-Path $H '.config/agentkit'
# ---------- status ----------
$script:Norm = { param($x) $x -replace '"at": [0-9]+(,?)$', '"at": T$1' -replace '(?m)^  "at": [0-9]+,', '  "at": T,' }
Both 'status --json' $null $null status --json
Both 'status --json --lite --fields self,tasks,pending' $null $null status --json --lite --fields 'self,tasks,pending'
Both 'status --json --fields sources,approvals' $null $null status --json --fields 'sources,approvals'
Both 'status --json --with patrol' $null $null status --json --with patrol --fields self
$nm = $script:Norm; $script:Norm = { param($x) (@($x -split "`n") | Sort-Object) -join "`n" }   # (an error: its line on stderr and its JSON on stdout, in either order as PowerShell reads them)
foreach ($w in @(@('status'), @('status', '--fields'), @('status', '--json', '--fields', 'nope'), @('status', '--json', '--with', 'x'), @('status', '--json', '--with'), @('status', '--json', '--since-hash'), @('status', '--json', '--bogus'))) { Both "usage: $($w -join ' ')" $null $null @w }
$script:Norm = $nm
Both 'status --since-hash: another' $null $null status --json --since-hash abc
KitJ status --json --since-hash x; $hh = ''; if ($out -match '"hash": "([0-9a-f]+)"') { $hh = $Matches[1] }   # (x, not '': Windows PowerShell drops an empty word it hands a program)
Check 'status --since-hash: a hash to give back (test setup)' { $hh -match '^[0-9a-f]{16}$' }
Both 'status --since-hash: the same' $null $null status --json --since-hash $hh
$ct = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
$rl = { W "$C/relaunch.tsv" "home/t1`tclaude`tplugin x`t$PID`nhome/t2`tcodex`trule y`t999999`nhome/t3`tomp`tthree`nhome/t4`tclaude`tno pid`t`n"; W "$C/compact.tsv" "home/t1`tqueued`t$ct`nhome/t2`tdone`t1`n" }
Both 'status: relaunch, compact' $rl $null status --json --fields 'relaunch,compact'
$oc = "$C/office.conf"; $o0 = if (Test-Path $oc) { ReadT $oc } else { $null }
Both 'status: hold= all day' { & $rl; W $oc "hold=00:00-23:59 1-7`n" } $null status --json --fields relaunch
Both 'status: hold= not read' { W $oc "hold=soon`n" } $null status --json --fields relaunch
if ($null -ne $o0) { W $oc $o0 } else { Remove-Item -LiteralPath $oc }
# approvals (machine.yaml approvals=, signers=): a list not signed, then one signed with ssh-keygen (where it is)
$MY = "$C/machine.yaml"; $m0 = ReadT $MY; $AP = Join-Path $T 'appr'
W "$AP/approved.txt" "serial: 7`nteam 0123456789abcdef0123456789abcdef01234567`n# x y`n"
W $MY ($m0 + "approvals: $AP`nsigners: $AP/signers`n")
Both 'status: approvals, no signature' $null $null status --json
$skg = Get-Command ssh-keygen -CommandType Application -ErrorAction SilentlyContinue
if ($skg) {
    & $skg.Source -q -t ed25519 -N '""' -f "$AP/key" 2>$null | Out-Null; if (-not (Test-Path "$AP/key")) { & $skg.Source -q -t ed25519 -N '' -f "$AP/key" | Out-Null }
    W "$AP/signers" ("tester " + (ReadT "$AP/key.pub").Trim() + "`n")
    & cmd /d /c "`"$($skg.Source)`" -Y sign -f `"$AP\key`" -n agentkit `"$AP\approved.txt`" 2>NUL" | Out-Null
    Check 'approvals signed (test setup)' { Test-Path "$AP/approved.txt.sig" }
    Both 'status: approvals, signed' $null $null status --json
    W "$AP/approved.txt" "serial: 8`nteam 0123456789abcdef0123456789abcdef01234567`n"
    Both 'status: approvals, changed after it was signed' $null $null status --json
    # a folder with & and a blank (cmd would cut ssh-keygen's words there): signed again there, kit-rs.exe's own (kit.ps1's
    # Ssh-Keygen quotes only a word with a blank: not compared)
    $AQ = Join-Path $T 'a & b'; [void](New-Item -ItemType Directory -Force -Path $AQ)
    foreach ($x in 'key', 'key.pub', 'signers') { Copy-Item -LiteralPath "$AP/$x" -Destination "$AQ/$x" }
    W "$AQ/signers" ("tester " + (ReadT "$AQ/key.pub").Trim() + "`n"); W "$AQ/approved.txt" "serial: 9`nteam 0123456789abcdef0123456789abcdef01234567`n"
    & cmd /d /c "`"$($skg.Source)`" -Y sign -f `"$AQ\key`" -n agentkit `"$AQ\approved.txt`" 2>NUL" | Out-Null
    W $MY ($m0 + "approvals: '$AQ'`nsigners: '$AQ\signers'`n")
    if ($script:RsExe) { $null = Rs-Run $false @('status', '--json', '--fields', 'approvals'); Check 'status: approvals in a folder with & and a blank: valid (kit-rs.exe)' { $out.Contains('"approvals": {"serial": 9, "used": ') -and $out.Contains('"valid": true}') } }
}
W $MY $m0
$script:Norm = $null
# ---------- hold ----------
$ST = "$C/state.tsv"; $s0 = ReadT $ST
$sread = { (ReadT $ST) -replace "(?m)^(held`t[^`t]*`t)[0-9]+$", '$1T' }
$srs = { W $ST $s0 }
Both 'hold skill' $srs $sread hold skill gerrit-workflow
Both 'hold rule --off' { W $ST ($s0 + "held`trule:security`t5`n") } $sread hold rule security --off
foreach ($w in @(@('hold'), @('hold', 'skill'), @('hold', 'skill', ''), @('hold', 'thing', 'x'), @('hold', 'skill', 'x', '--of'), @('hold', 'skill', 'nope'), @('hold', 'skill', '..\x'), @('hold', 'skill', 'gerrit-workflow.'))) { Both "hold: $($w -join ' ')" $srs $sread @w }
Both 'hold: no machine.yaml' { & $srs; Move-Item -LiteralPath $MY "$MY.x" } { $r = & $sread; Move-Item -LiteralPath "$MY.x" $MY; $r } hold skill gerrit-workflow
W $ST $s0
# ---------- decisions verify ----------
$spub = 'BCr68IH9reNoM5LoYHqp0riE0WxIOBhgmKMsQCS53RJpUCsCI9f01kNL86AtzYZBnT3rdcNN2mkJGDHUB9G7uA4='
$ssig = 'MEYCIQCbit6UHyiup6VWWseZbB4d1wNW8oFiqYqHGruGuROMHAIhAOMvNO2zz3uGoMv85uyVpGfdWLK20a4tFBFHGzVysvIK'
$DL = "$C/decisions.log"
W $DL ("1765000000`ts1`t要你同意：買 100 股`t買`tmac1`t`t`t-`t$ssig`tterminal`t`n" + "1765000001`ts2`tq2`t不買`tmac1`t`t`t-`t$ssig`tterminal`t`n" + "1765000002`ts3`tq3`t好`tmac1`t`t`t-`t`tterminal`t`n" + "1765000003`ts4`tq4`t好`tmac1`t`t`t-`tAAAA`tterminal`t`n" + "1765000004`ts5`tq5`t好`tmac1`t`t`t-`tMEQCIA==`tterminal`t`nnot a decision`n")
Both 'decisions verify --pub' $null $null decisions verify --pub $spub
Both 'decisions verify --pub --json' $null $null decisions verify --pub $spub --json
Both 'decisions verify: no key' $null $null decisions verify
W "$H/.config/herdr-app/sign/pub.txt" "$spub`r`n"
Both 'decisions verify: pub.txt (not pinned)' $null $null decisions verify --json
Both 'decisions verify --pub @file' $null $null decisions verify --pub "@$H/.config/herdr-app/sign/pub.txt"
$k2 = 'B' + ('A' * 86) + '='
Both 'decisions verify: a key not on the curve' $null $null decisions verify --pub $k2 --json
$script:Norm = { param($x) (@($x -split "`n") | Sort-Object) -join "`n" }
foreach ($w in @(@('decisions'), @('decisions', 'x'), @('decisions', 'verify', '--bogus'), @('decisions', 'verify', '--pub'), @('decisions', 'verify', '--pub', 'xyz', '--json'), @('decisions', 'verify', '--pub', '@nofile', '--json'), @('decisions', 'verify', '--pub', 'B*'))) { Both "decisions: $($w -join ' ')" $null $null @w }
$script:Norm = $null
W $DL "1765000000`ts1`t要你同意：買 100 股`t買`tmac1`t`t`t-`t$ssig`tterminal`t`n"
Both 'decisions verify: all good' $null $null decisions verify --pub $spub
Remove-Item -LiteralPath $DL
Both 'decisions verify: none' $null $null decisions verify --pub $spub
# ---------- pending answer 做好了 with a --check (Windows PowerShell runs it, 10 s at most) ----------
$PDR = "$C/notes/pending"
$pc = { param($c) { Remove-Item -Recurse -Force -LiteralPath $PDR -ErrorAction SilentlyContinue; Remove-Item -LiteralPath "$C/decisions.log" -ErrorAction SilentlyContinue
    W "$PDR/ck" "`n`n`n1765000000`n要你做：裝好它`n`nt8`nqa`n做好了`n`tcheck`t$c`n`tcheckwhat`t裝好了`n" }.GetNewClosure() }
$pcr = { $f = "$PDR/ck"; "$(if (Test-Path $f) { (ReadT $f) -replace "(`tcheckres`t[a-z]+`t)[0-9]+", '$1T' } else { 'gone' })|$(if (Test-Path "$C/decisions.log") { ((ReadT "$C/decisions.log") -split "`t")[1..3] -join ',' })" }
Both 'pending answer 做好了: the check passes' (& $pc 'exit 0') $pcr pending answer ck 做好了
Both 'pending answer 做好了: the check says why not' (& $pc 'Write-Output "還沒裝"; exit 3') $pcr pending answer ck 做好了 --json
Both 'pending answer 做好了: a check that shows progress first: why is its last line, not PowerShell''s CLIXML' (& $pc 'Write-Progress -Activity a -Status b; Write-Output "還沒裝"; exit 3') $pcr pending answer ck 做好了 --json
if ($script:RsExe) { & (& $pc 'Write-Progress -Activity a -Status b; Write-Output "還沒裝"; exit 3'); [void](Rs-Run $true @('pending', 'answer', 'ck', '做好了', '--json'))
    Check 'pending answer 做好了: progress in the check, why says 還沒裝 (kit-rs.exe)' { $out.Contains('還沒裝') -and -not $out.Contains('<Objs') } }
Both 'pending answer 做好了: a check past 10 s' (& $pc 'Start-Sleep 20') $pcr pending answer ck 做好了
Remove-Item -Recurse -Force -LiteralPath $PDR -ErrorAction SilentlyContinue
# ---------- approve (kit.ps1 has none: Windows never signs) ----------
Both 'approve' $null $null approve
Both 'approve x --yes' $null $null approve x --yes
# ---------- task stopcheck --hook ----------
$TD = "$C/notes/tasks"; $TB = "$C/tabs/t9"
$sk = { Remove-Item -Recurse -Force -LiteralPath $TD, $TB -ErrorAction SilentlyContinue; W "$TB/tab.tsv" "agent`tdev`n"
    W "$TD/1.tsv" "1765000000`tnew`tdev`tt9`t做一件事`tqa`n1765000001`ttake`tdev`tt9`t`t`n1765000002`tact`tdev`tt9`t寫測試`t`n" }
$tread = { ((ReadT "$TB/tab.tsv") -replace "(?m)^(stopat`t)[0-9]+$", '$1T') }
$env:HC_TERMINAL_ID = 't9'
try {
    BothIn 'stopcheck --hook: an action left (blocked)' '{}' $sk $tread task stopcheck --hook
    BothIn 'stopcheck --hook: blocked once' '{}' { & $sk; W "$TB/tab.tsv" "agent`tdev`nstopcheck`t1:act:1`n" } $tread task stopcheck --hook
    BothIn 'stopcheck --hook: stop_hook_active' '{"stop_hook_active": true}' $sk $tread task stopcheck --hook
    BothIn 'stopcheck --hook: nothing left' '{}' { & $sk; Remove-Item -Recurse -Force -LiteralPath $TD } $tread task stopcheck --hook
    # its last words name two questions (Said-Nudge): the transcript
    $TR = Join-Path $T 'tr.jsonl'; W $TR ('{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"還在等你：q-one 和 q-two"}]}}' + "`n")
    $pq = { & $sk; Remove-Item -Recurse -Force -LiteralPath $TD; foreach ($q in 'q-one', 'q-two') { W "$C/notes/pending/$q" "`n`n`n1765000000`n要你同意：$q`n`nt8`nqa`n" } }
    $sn = { "$(& $tread)|$(if (Test-Path "$C/notes/pending/q-one") { 'q' })" }
    BothIn 'stopcheck --hook: question names (Said-Nudge)' ('{"transcript_path": ' + ($TR | ConvertTo-Json) + '}') $pq $sn task stopcheck --hook
    BothIn 'stopcheck --hook: Said-Nudge once' ('{"transcript_path": ' + ($TR | ConvertTo-Json) + '}') { & $pq; $h1 = [BitConverter]::ToString([Security.Cryptography.SHA1]::Create().ComputeHash($U8.GetBytes('還在等你：q-one 和 q-two'))).Replace('-', '').Substring(0, 16); W "$TB/tab.tsv" "agent`tdev`nsaidnudge`t$h1`n" } $sn task stopcheck --hook
    Remove-Item -Recurse -Force -LiteralPath "$C/notes/pending" -ErrorAction SilentlyContinue
    # a --default whose time came: answered (Pend-Expire), quietly
    $px = { & $sk; Remove-Item -Recurse -Force -LiteralPath $TD; W "$C/notes/pending/old" "`n`n`n1765000000`n要你同意：old`n`nt8`nqa`n`tdefault`t好`n`tauto`t1765000100`n" }
    $pr = { "$(& $tread)|$(Test-Path "$C/notes/pending/old")|$(if (Test-Path "$C/decisions.log") { ((ReadT "$C/decisions.log") -split "`t")[1..3] -join ',' })" }
    BothIn 'stopcheck --hook: a --default whose time came' '{}' { & $px; Remove-Item -LiteralPath "$C/decisions.log" -ErrorAction SilentlyContinue } $pr task stopcheck --hook
} finally { Remove-Item env:HC_TERMINAL_ID -ErrorAction SilentlyContinue }
Remove-Item -Recurse -Force -LiteralPath $TD, $TB, "$C/notes/pending" -ErrorAction SilentlyContinue
# ---------- handoff-hook: omp's and Codex's sessions (they run kit.ps1) ----------
$OS = "$H/.omp/agent/sessions/x/2026-12-12T10-00-00-000Z_s1.jsonl"
W $OS ('{"type":"session","cwd":"C:/x"}' + "`n" + '{"type":"message","message":{"role":"assistant","provider":"anthropic","model":"claude-sonnet-4","usage":{"input":160000,"cacheRead":5000,"cacheWrite":0},"stopReason":"stop"}}' + "`n" + '{"type":"message","message":{"role":"toolResult","content":[{"type":"text","text":"' + ('x' * 4000) + '"},{"type":"image","data":"zz"}]},"details":{"text":"' + ('y' * 900) + '"}}' + "`n")
$CX = "$H/.codex/sessions/2026/12/12/rollout-2026-12-12T10-00-00-s2.jsonl"
W $CX ('{"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"total_tokens":190000},"model_context_window":200000}}}' + "`n")
$mk = { Remove-Item -LiteralPath "$C/ctx/handoff-s1", "$C/ctx/handoff-s2" -ErrorAction SilentlyContinue }
$mr = { "$(if (Test-Path "$C/ctx/handoff-s1") { ReadT "$C/ctx/handoff-s1" })|$(if (Test-Path "$C/ctx/handoff-s2") { ReadT "$C/ctx/handoff-s2" })" }
$hin = { param($id, $f) '{"session_id":"' + $id + '","transcript_path":' + ($f | ConvertTo-Json) + ',"prompt":"[x] go on"}' }
BothIn 'handoff-hook: omp, 85%' (& $hin 's1' $OS) $mk $mr handoff-hook
BothIn 'handoff-hook: omp, told already' (& $hin 's1' $OS) { & $mk; W "$C/ctx/handoff-s1" "80`n" } $mr handoff-hook
BothIn 'handoff-hook: omp, / in its path' (& $hin 's1' ($OS -replace '\\', '/')) $mk $mr handoff-hook
BothIn 'handoff-hook: Codex, 95%' (& $hin 's2' $CX) $mk $mr handoff-hook
BothIn 'handoff-hook: Codex, below 80 (its mark gone)' (& $hin 's2' $CX) { & $mk; W "$C/ctx/handoff-s2" "90`n"; W $CX ('{"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"total_tokens":1000},"model_context_window":200000}}}' + "`n") } $mr handoff-hook
BothIn 'handoff-hook: no file' (& $hin 's1' "$H/.omp/agent/sessions/none.jsonl") $mk $mr handoff-hook
# ---------- codex-guard ----------
$cg = { param($t, $c) '{"tool_name":"' + $t + '","tool_input":{"command":' + ($c | ConvertTo-Json) + '}}' }
$rd = "$C/ctx/required-deny.txt"
BothIn 'codex-guard: required-deny.txt' (& $cg 'Bash' 'ls && git push origin') { W $rd "Bash(git push:*)`n" } $null codex-guard
BothIn 'codex-guard: from the sources (kit.yaml)' (& $cg 'Bash' 'ls') { Remove-Item -LiteralPath $rd -ErrorAction SilentlyContinue } $null codex-guard
$env:KIT_CODEX_DENY = 'Bash(rm:*)'; $env:KIT_CODEX_ONLY = 'Bash,Edit'
try {
    BothIn 'codex-guard: KIT_CODEX_DENY' (& $cg 'Bash' 'rm -rf x') $null $null codex-guard
    BothIn 'codex-guard: KIT_CODEX_ONLY, a new file' (& $cg 'apply_patch' "*** Begin Patch`n*** Add File: a") $null $null codex-guard
    BothIn 'codex-guard: allowed' (& $cg 'Bash' 'git status') $null $null codex-guard
} finally { Remove-Item env:KIT_CODEX_DENY, env:KIT_CODEX_ONLY }
BothIn 'codex-guard: another tool' (& $cg 'Read' 'x') $null $null codex-guard
# the team's rules there but not read: kit-rs.exe says no (kit.ps1 let it through: not compared). IN to kit-rs.exe as kit.cmd runs it
function RsIn([string]$in) { $keep = @{}; foreach ($k in 'HOME', 'KIT_RS_PS1') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }; $env:HOME = $env:USERPROFILE; $env:KIT_RS_PS1 = $Kit
    try { (($in | & $script:RsExe @args 2>&1 | ForEach-Object { "$_" }) -join "`n") } finally { foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) } } }
if ($script:RsExe) {
    $ls = (& $cg 'Bash' 'ls'); $no = '"permissionDecision": "deny", "permissionDecisionReason": "kit: the team''s tool rules'
    Remove-Item -LiteralPath $rd -ErrorAction SilentlyContinue
    Check 'codex-guard: the sources read, nothing denied (kit-rs.exe)' { -not (RsIn $ls codex-guard).Contains('"deny"') }
    # what Codex sent and kit cannot read (on purpose not as kit.ps1: it let it through): denied as 讀不懂, each; another tool: let
    # through; a machine surely without tools.only and tools.deny: let through all the same
    $cgno = '"permissionDecision": "deny", "permissionDecisionReason": "kit: codex-guard 讀不懂 Codex 送來的內容（'
    foreach ($x in @(@('不是 JSON 物件', 'not json'), @('不是 JSON 物件', '[]'), @('沒有 tool_name', '{}'), @('沒有 tool_name', '{"tool_input":{"command":"git push"}}'),
            @('沒有 tool_name', '{"tool_name":5,"tool_input":{"command":"git push"}}'), @('沒有 tool_input.command', '{"tool_name":"Bash","tool_input":{}}'),
            @('tool_input.command 不是字串', '{"tool_name":"Bash","tool_input":{"command":5}}'), @('tool_input.command 不是字串', '{"tool_name":"Bash","tool_input":{"command":null}}'),
            @('tool_input.command 是空的', '{"tool_name":"apply_patch","tool_input":{"command":""}}'))) {
        $w = $x[0]; $o = RsIn $x[1] codex-guard
        Check "codex-guard: $w ($($x[1])): denied (kit-rs.exe)" { $o.Contains("$cgno$w），不讓它執行") }
    }
    Check 'codex-guard: another tool (Read): let through (kit-rs.exe)' { -not (RsIn '{"tool_name":"Read","tool_input":{"path":"x"}}' codex-guard).Contains('"deny"') }
    $c0 = $env:AGENTKIT_CONFIG; $e0 = Join-Path $T 'cg0'; [void](New-Item -ItemType Directory -Force -Path $e0)
    try { $env:AGENTKIT_CONFIG = $e0; Check 'codex-guard: no tools.only, no tools.deny here: not JSON let through (kit-rs.exe)' { -not (RsIn 'not json' codex-guard).Contains('"deny"') } } finally { $env:AGENTKIT_CONFIG = $c0 }
    # a UTF-8 BOM in front, its bytes written as they are (PowerShell's pipe would choose its own): read past it, as kit.ps1's
    # Read-Stdin (before, codex-guard and sendcheck read nothing and let it all through)
    function RsBytes([byte[]]$b) { # kit-rs.exe ARGS with exactly these bytes on stdin: from a file through cmd's < (a Process's StandardInput writer
        # adds its own UTF-8 BOM when the console's input is UTF-8, before or after what is written)
        $f = Join-Path $T 'stdin.bin'; [IO.File]::WriteAllBytes($f, $b); $q = (@($args) | ForEach-Object { '"' + $_ + '"' }) -join ' '
        $keep = @{}; foreach ($k in 'HOME', 'KIT_RS_PS1') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }; $env:HOME = $env:USERPROFILE; $env:KIT_RS_PS1 = $Kit
        try { $o = & cmd /c "`"`"$($script:RsExe)`" $q <`"$f`" 2>nul`""; ((@($o) | ForEach-Object { "$_" }) -join "`n") } finally { foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) } } }
    $bomOf = { param($s) [byte[]](@(0xEF, 0xBB, 0xBF) + [Text.Encoding]::UTF8.GetBytes($s)) }
    W $rd "Bash(git push:*)`n"
    $o = RsBytes (& $bomOf '{"tool_name":"Bash","tool_input":{"command":"ls && git push origin"}}') codex-guard
    Check 'codex-guard: a BOM in front, git push: denied by tools.deny, not as 讀不懂 (kit-rs.exe)' { $o.Contains('kit: Bash(git push:*) is not allowed (tools.deny)') }
    $o = RsBytes (& $bomOf '{"tool_name":"Bash","tool_input":{"command":"git status"}}') codex-guard
    Check 'codex-guard: a BOM in front, git status: not denied (kit-rs.exe)' { -not $o.Contains('"deny"') }
    Remove-Item -LiteralPath $rd
    foreach ($m in '--deny', '--hook') {
        $o = RsBytes (& $bomOf '{"tool_name":"Bash","tool_input":{"command":"claude plugin install foo"}}') task sendcheck $m
        Check "task sendcheck $m`: a BOM in front, claude plugin install: denied (kit-rs.exe)" { $o.Contains('"deny"') }
    }
    $m1 = ReadT $MY; W $MY ($m1 + "not yaml here`n")
    Check 'codex-guard: machine.yaml with an error: denied' { (RsIn $ls codex-guard).Contains($no) }
    W $MY $m1; $ky0 = ReadT "$TEAM/kit.yaml"; W "$TEAM/kit.yaml" ($ky0 + "  oops`n bad: [`n")
    Check 'codex-guard: a source''s kit.yaml with an error: denied' { (RsIn $ls codex-guard).Contains($no) }
    W "$TEAM/kit.yaml" $ky0
    $lk = [IO.File]::Open("$TEAM/kit.yaml", 'Open', 'Read', 'None')
    try { Check 'codex-guard: a source''s kit.yaml it cannot read (locked): denied' { (RsIn $ls codex-guard).Contains($no) } } finally { $lk.Close() }
    W $rd "Bash(git push:*)`n"; $lk = [IO.File]::Open($rd, 'Open', 'Read', 'None')
    try { Check 'codex-guard: ctx/required-deny.txt it cannot read (locked): denied' { (RsIn $ls codex-guard).Contains($no) } } finally { $lk.Close() }
    Remove-Item -LiteralPath $rd
}
} catch { Stopped $_ } finally { Done }
