. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# #291: Windows' safety checks of kit-rs.exe's own, kept when kit.ps1 and the sections that compared with it (win-same-a,
# win-sync) went: codex-guard (Codex's PreToolUse hook), task sendcheck's BOM, approvals in machine.yaml; and kit.cmd's
# codex-guard when there is no kit-rs.exe of the commit installed
if (-not $script:RsExe) { Check 'kit-rs.exe there (KIT_RS)' { $false }; return }
Kit init $TEAM
$C = Join-Path $H '.config/agentkit'; $MY = "$C/machine.yaml"
function RsIn([string]$in) { Rs-Run $true @($args) $in; $script:out }   # kit-rs.exe ARGS, IN on stdin, as kit.cmd runs it
$cg = { param($t, $c) '{"tool_name":"' + $t + '","tool_input":{"command":' + ($c | ConvertTo-Json) + '}}' }
$rd = "$C/ctx/required-deny.txt"
# ---------- codex-guard: the team's rules ----------
W $rd "Bash(git push:*)`n"
Check 'codex-guard: required-deny.txt: git push denied' { (RsIn (& $cg 'Bash' 'ls && git push origin') codex-guard).Contains('kit: Bash(git push:*) is not allowed (tools.deny)') }
Remove-Item -LiteralPath $rd
Check 'codex-guard: from the sources (kit.yaml): ls let through' { -not (RsIn (& $cg 'Bash' 'ls') codex-guard).Contains('"deny"') }
$env:KIT_CODEX_DENY = 'Bash(rm:*)'; $env:KIT_CODEX_ONLY = 'Bash,Edit'
try {
    Check 'codex-guard: KIT_CODEX_DENY: rm denied' { (RsIn (& $cg 'Bash' 'rm -rf x') codex-guard).Contains('"deny"') }
    Check 'codex-guard: KIT_CODEX_ONLY: a new file (Write, not in it) denied' { (RsIn (& $cg 'apply_patch' "*** Begin Patch`n*** Add File: a") codex-guard).Contains('"deny"') }
    Check 'codex-guard: KIT_CODEX_ONLY, KIT_CODEX_DENY: git status let through' { -not (RsIn (& $cg 'Bash' 'git status') codex-guard).Contains('"deny"') }
} finally { Remove-Item env:KIT_CODEX_DENY, env:KIT_CODEX_ONLY }
Check 'codex-guard: another tool (Read) let through' { -not (RsIn (& $cg 'Read' 'x') codex-guard).Contains('"deny"') }
# ---------- codex-guard: what Codex sent and kit cannot read: denied as 讀不懂, each; a machine without tools.only, tools.deny: let through ----------
$ls = (& $cg 'Bash' 'ls'); $no = '"permissionDecision": "deny", "permissionDecisionReason": "kit: the team''s tool rules'
$cgno = '"permissionDecision": "deny", "permissionDecisionReason": "kit: codex-guard 讀不懂 Codex 送來的內容（'
foreach ($x in @(@('不是 JSON 物件', 'not json'), @('不是 JSON 物件', '[]'), @('沒有 tool_name', '{}'), @('沒有 tool_name', '{"tool_input":{"command":"git push"}}'),
        @('沒有 tool_name', '{"tool_name":5,"tool_input":{"command":"git push"}}'), @('沒有 tool_input.command', '{"tool_name":"Bash","tool_input":{}}'),
        @('tool_input.command 不是字串', '{"tool_name":"Bash","tool_input":{"command":5}}'), @('tool_input.command 不是字串', '{"tool_name":"Bash","tool_input":{"command":null}}'),
        @('tool_input.command 是空的', '{"tool_name":"apply_patch","tool_input":{"command":""}}'))) {
    $w = $x[0]; $o = RsIn $x[1] codex-guard
    Check "codex-guard: $w ($($x[1])): denied" { $o.Contains("$cgno$w），不讓它執行") }
}
Check 'codex-guard: another tool (Read, its input not a command): let through' { -not (RsIn '{"tool_name":"Read","tool_input":{"path":"x"}}' codex-guard).Contains('"deny"') }
$c0 = $env:AGENTKIT_CONFIG; $e0 = Join-Path $T 'cg0'; [void](New-Item -ItemType Directory -Force -Path $e0)
try { $env:AGENTKIT_CONFIG = $e0; Check 'codex-guard: no tools.only, no tools.deny here: not JSON let through' { -not (RsIn 'not json' codex-guard).Contains('"deny"') } } finally { $env:AGENTKIT_CONFIG = $c0 }
# ---------- a UTF-8 BOM in front (Windows PowerShell's pipe writes one): read past it ----------
function RsBytes([byte[]]$b) { # kit-rs.exe ARGS with exactly these bytes on stdin: from a file through cmd's < (a Process's StandardInput writer
    # adds its own UTF-8 BOM when the console's input is UTF-8, before or after what is written)
    $f = Join-Path $T 'stdin.bin'; [IO.File]::WriteAllBytes($f, $b); $q = (@($args) | ForEach-Object { '"' + $_ + '"' }) -join ' '
    $keep = @{}; foreach ($k in 'HOME', 'KIT_RS_PS1') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }; $env:HOME = $env:USERPROFILE; $env:KIT_RS_PS1 = $Kit
    try { $o = & cmd /c "`"`"$($script:RsExe)`" $q <`"$f`" 2>nul`""; ((@($o) | ForEach-Object { "$_" }) -join "`n") } finally { foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) } } }
$bomOf = { param($s) [byte[]](@(0xEF, 0xBB, 0xBF) + [Text.Encoding]::UTF8.GetBytes($s)) }
if ($OnWindows) {
    W $rd "Bash(git push:*)`n"
    $o = RsBytes (& $bomOf '{"tool_name":"Bash","tool_input":{"command":"ls && git push origin"}}') codex-guard
    Check 'codex-guard: a BOM in front, git push: denied by tools.deny, not as 讀不懂' { $o.Contains('kit: Bash(git push:*) is not allowed (tools.deny)') }
    $o = RsBytes (& $bomOf '{"tool_name":"Bash","tool_input":{"command":"git status"}}') codex-guard
    Check 'codex-guard: a BOM in front, git status: not denied' { -not $o.Contains('"deny"') }
    Remove-Item -LiteralPath $rd
    foreach ($m in '--deny', '--hook') {
        $o = RsBytes (& $bomOf '{"tool_name":"Bash","tool_input":{"command":"claude plugin install foo"}}') task sendcheck $m
        Check "task sendcheck $m`: a BOM in front, claude plugin install: denied" { $o.Contains('"deny"') }
    }
}
# ---------- the team's rules there but not read: denied ----------
$m1 = ReadT $MY; W $MY ($m1 + "not yaml here`n")
Check 'codex-guard: machine.yaml with an error: denied' { (RsIn $ls codex-guard).Contains($no) }
W $MY $m1; $ky0 = ReadT "$TEAM/kit.yaml"; W "$TEAM/kit.yaml" ($ky0 + "  oops`n bad: [`n")
Check 'codex-guard: a source''s kit.yaml with an error: denied' { (RsIn $ls codex-guard).Contains($no) }
W "$TEAM/kit.yaml" $ky0
if ($OnWindows) {   # (a file opened with no sharing: Windows' lock)
    $lk = [IO.File]::Open("$TEAM/kit.yaml", 'Open', 'Read', 'None')
    try { Check 'codex-guard: a source''s kit.yaml it cannot read (locked): denied' { (RsIn $ls codex-guard).Contains($no) } } finally { $lk.Close() }
    W $rd "Bash(git push:*)`n"; $lk = [IO.File]::Open($rd, 'Open', 'Read', 'None')
    try { Check 'codex-guard: ctx/required-deny.txt it cannot read (locked): denied' { (RsIn $ls codex-guard).Contains($no) } } finally { $lk.Close() }
    Remove-Item -LiteralPath $rd
}
# ---------- approvals in machine.yaml (a source that is a URL: kit-rs.exe stops before fetching it, not as if there were none) ----------
$tu = $T -replace '\\', '/'; $y = [IO.File]::ReadAllText($MY) -creplace '(?m)^(sources:[^\r\n]*)', "`$1`n  - file:///$tu/nourl.git"
# a UTF-8 BOM in front (PowerShell 5's Set-Content -Encoding UTF8): its first line still read
[IO.File]::WriteAllText($MY, "approvals: file:///$tu/noappr.git`nsigners: $tu/nosigners`n" + $y, (New-Object Text.UTF8Encoding $true))
Kit sync
Check 'sync: machine.yaml with a BOM, approvals its first line: stopped on approvals, not as if there were none' { $rc -ne 0 -and $out.Contains('核准') -and -not (Test-Path -LiteralPath "$H/agentkit/nourl") }
# approvals quoted (install.ps1 finds it so; yaml reads "approvals" as another key): stopped, not read
[IO.File]::WriteAllText($MY, "`"approvals`": file:///$tu/noappr.git`nsigners: $tu/nosigners`n" + $y, $U8)
Kit sync
Check 'sync: approvals quoted: stopped (approvals not read), not as if there were none' { $rc -eq 1 -and $out.Contains('approvals 讀不出值') }
W $MY $m1
# ---------- kit.cmd with no kit-rs.exe of the commit installed: Codex's guard refuses only where there are tool limits ----------
if ($OnWindows) {
    $kd = Join-Path $T 'kc'; [void](New-Item -ItemType Directory -Force -Path "$kd/lib", "$kd/cfg")
    Copy-Item -LiteralPath (Join-Path $Repo 'windows/kit.cmd') -Destination "$kd/kit.cmd"; W "$kd/lib/.rev" "0000000000000000000000000000000000000000`n"
    $kr = $env:KIT_RS; $c0 = $env:AGENTKIT_CONFIG; Remove-Item env:KIT_RS -ErrorAction SilentlyContinue; $env:AGENTKIT_CONFIG = "$kd/cfg"
    try {
        $o = "$('{}' | & "$kd/kit.cmd" codex-guard 2>$null)"; $r = $LASTEXITCODE
        Check 'kit.cmd without kit-rs.exe: codex-guard, no machine.yaml: nothing said, let through' { $r -eq 0 -and $o.Trim() -ceq '' }
        W "$kd/cfg/machine.yaml" "sources: []`n"
        $o = "$('{}' | & "$kd/kit.cmd" codex-guard 2>$null)"; $r = $LASTEXITCODE
        Check 'kit.cmd without kit-rs.exe: codex-guard, machine.yaml (the team''s rules not checkable): denied' { $r -eq 0 -and $o.Contains('"permissionDecision": "deny"') }
    } finally { $env:KIT_RS = $kr; $env:AGENTKIT_CONFIG = $c0 }
}
} catch { Stopped $_ } finally { Done }
