. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# ---------- is Claude saving its transcript? (kit sync --hook under a fake claude started with a chosen environment) ----------
$FC = Join-Path $T 'fake-claude'; $TH = Join-Path $T 'tch'
[void](New-Item -ItemType Directory -Force -Path $FC, (Join-Path $TH '.claude'))
if ($OnWindows) { Copy-Item (Join-Path $env:SystemRoot 'System32\cmd.exe') (Join-Path $FC 'claude.exe') }
elseif ($IsMacOS) {   # ps -E shows no environment of Apple's own programs (bash, sh): a tiny one of our own
    W "$FC/c.c" "#include <stdlib.h>`nint main(int c, char **v) { return system(v[1]) == 0 ? 0 : 1; }`n"
    & xcode-select -p *> $null; if ($LASTEXITCODE -eq 0) { & cc -o "$FC/claude" "$FC/c.c" 2>$null }
} else { & ln -s (Get-Command bash).Source "$FC/claude" }
$env:KIT_RS_PS1 = $Kit   # (kit-rs.exe run by the fake claude below as kit.cmd runs it: kit's folder)
function TC([hashtable]$envs, [switch]$HookChild) { # kit sync --hook run by the fake claude started with $envs; output in $script:out
    $names = 'CLAUDE_CODE_CHILD_SESSION', 'CLAUDE_CODE_FORCE_SESSION_PERSISTENCE', 'KIT_TRANSCRIPT_CHECK'
    $keep = @{}; foreach ($v in $names + 'HOME', 'USERPROFILE') { $keep[$v] = [Environment]::GetEnvironmentVariable($v) }
    foreach ($v in $names) { [Environment]::SetEnvironmentVariable($v, $null) }
    $env:HOME = $TH; $env:USERPROFILE = $TH; if ($OnWindows) { [void](New-Item -ItemType Directory -Force -Path (Join-Path $TH 'AppData\Local')) }
    foreach ($k in $envs.Keys) { [Environment]::SetEnvironmentVariable($k, $envs[$k]) }
    $o = Join-Path $T 'tc.out'; Remove-Item -LiteralPath $o -ErrorAction SilentlyContinue
    try {   # -HookChild: the hook's own environment has CHILD_SESSION=1 (Claude gives it to every hook)
        $kc = if ($HookChild) { "`"$Exe`" -NoProfile -ExecutionPolicy Bypass -Command `"`$env:CLAUDE_CODE_CHILD_SESSION='1'; & '$($script:RsExe)' sync --hook`"" }
              else { "`"$($script:RsExe)`" sync --hook" }
        if ($OnWindows) { Start-Process -FilePath (Join-Path $FC 'claude.exe') -ArgumentList "/d /c `"$kc > `"$o`"`"" -Wait -NoNewWindow }
        elseif ($IsMacOS) { & "$FC/claude" ($kc.Replace('$', '\$') + " > '$o'") }
        else { & "$FC/claude" -c ($kc.Replace('$', '\$') + " > '$o'; :") }
    } finally { foreach ($v in $keep.Keys) { [Environment]::SetEnvironmentVariable($v, $keep[$v]) } }
    $script:out = if (Test-Path -LiteralPath $o) { (ReadT $o).Trim() } else { '' }
}
if ((Test-Path (Join-Path $FC 'claude')) -or (Test-Path (Join-Path $FC 'claude.exe'))) {
    TC @{}; Check 'transcript: a normal claude: nothing said' { $out -eq '' }
    TC @{ CLAUDE_CODE_CHILD_SESSION = '1' }; W "$T/tc.json" $out
    Check 'transcript: claude started with CHILD_SESSION=1: warned, as JSON for Claude' { (JGet "$T/tc.json" 'hookSpecificOutput.hookEventName') -eq '"SessionStart"' -and (JGet "$T/tc.json" 'systemMessage').Contains('/resume') }
    TC @{ CLAUDE_CODE_CHILD_SESSION = '1'; CLAUDE_CODE_FORCE_SESSION_PERSISTENCE = '1' }
    Check 'transcript: ... and FORCE_SESSION_PERSISTENCE=1 too: nothing said' { $out -eq '' }
    TC @{} -HookChild; Check "transcript: the hook's own CHILD_SESSION=1 (Claude gives it to every hook) is not looked at" { $out -eq '' }
    TC @{ CLAUDE_CODE_CHILD_SESSION = '1'; KIT_TRANSCRIPT_CHECK = '0' }; Check 'transcript: KIT_TRANSCRIPT_CHECK=0: nothing said' { $out -eq '' }
    W "$TH/.claude/settings.json" '{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"~/.claude/hooks/transcript-check.sh"}]}]}}'
    TC @{ CLAUDE_CODE_CHILD_SESSION = '1' }; Check 'transcript: your own transcript-check hook: kit says nothing (no second warning)' { $out -eq '' }
    # the session Claude gives the hook (stdin) goes in the tab.tsv of the tab this claude is (the tab's pid: the kit
    # waiting for it, here this test), for kit tab resume; a claude whose tab's pid is another's writes nothing
    $TT = Join-Path $TH '.config/agentkit/tabs/t5'; [void](New-Item -ItemType Directory -Force -Path $TT)
    function TS([string]$sid, [string]$tp, [switch]$nest) {
        W "$TT/tab.tsv" "tool`tclaude`npid`t$tp`n"
        $keep = @{}; foreach ($v in 'HOME', 'USERPROFILE', 'KIT_TAB', 'CLAUDE_CODE_CHILD_SESSION') { $keep[$v] = [Environment]::GetEnvironmentVariable($v) }
        $env:HOME = $TH; $env:USERPROFILE = $TH; $env:KIT_TAB = 't5'; $env:CLAUDE_CODE_CHILD_SESSION = $null
        $kc = "`"$($script:RsExe)`" sync --hook"; $j = "{`"session_id`":`"$sid`",`"source`":`"startup`"}"
        try {
            if ($OnWindows -and $nest) { W "$FC/inner.cmd" "@echo $j| $kc`r`n"; Start-Process -FilePath (Join-Path $FC 'claude.exe') -ArgumentList "/d /c `"`"$(Join-Path $FC 'claude.exe')`" /d /c `"$(Join-Path $FC 'inner.cmd')`"`"" -Wait -NoNewWindow }   # a claude under a claude: one that started itself again (#223)
            elseif ($OnWindows) { Start-Process -FilePath (Join-Path $FC 'claude.exe') -ArgumentList "/d /c `"echo $j| $kc`"" -Wait -NoNewWindow }
            elseif ($IsMacOS) { & "$FC/claude" "printf '%s' '$j' | $kc" *> $null }
            else { & "$FC/claude" -c "printf '%s' '$j' | $kc; :" *> $null }
        } finally { foreach ($v in $keep.Keys) { [Environment]::SetEnvironmentVariable($v, $keep[$v]) } }
        $l = @((ReadT "$TT/tab.tsv") -split "`n" | Where-Object { $_ -match "^session`t" }); if ($l.Count) { $l[0].Split("`t")[1].Trim() } else { '' }
    }
    $g1 = TS 's-1' "$PID"; $g2 = TS 's-2' '1'
    Check 'transcript: sync --hook notes Claude''s session in its tab''s tab.tsv (kit tab resume); not for a claude that is not the tab''s' { $g1 -ceq 's-1' -and $g2 -eq '' }
    if ($OnWindows) { $g3 = TS 's-3' "$PID" -nest; Check 'transcript: sync --hook under a claude that started itself again (two claudes in a row): the session noted still (#223)' { $g3 -ceq 's-3' } }   # (elsewhere: tests/sh/transcript.sh)
} else { [Console]::WriteLine('(transcript check: skipped, no C compiler on this Mac)') }

} catch { Stopped $_ } finally { Done }
