. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# ---------- kit hold KIND NAME [--off]: kit.ps1's own on Windows (kit.cmd does not hand it to kit-rs.exe; tests/rs-todo.txt [win-rest]) ----------
# The same words and state.tsv line as unix/kit's cmd_hold (tests/sh/hold.sh), which a kit sync typed then leaves alone.
function Held { @((ReadT "$H/.config/agentkit/state.tsv") -split "`n" | Where-Object { $_.StartsWith("held`t") }) }
Kit hold skill gerrit-review
Check 'hold: before kit init -> not_init, exit 1' { $rc -eq 1 -and $out.Contains('還沒設定：先打  kit init') }
Kit init $TEAM
Kit add skill gerrit-review
Kit hold skill gerrit-review
$h1 = @(Held)
Check 'hold: exit 0, says it is kept at this version, state.tsv has held<TAB>skill:NAME<TAB>when (epoch)' { $rc -eq 0 -and $out -ceq 'kit：skill gerrit-review 固定在這台現在用的這一版：kit sync 也不換它；要換：kit sync --only skill:gerrit-review' -and $h1.Count -eq 1 -and $h1[0] -cmatch '^held\tskill:gerrit-review\t[0-9]{10}$' }
[IO.File]::AppendAllText("$TEAM/skills/gerrit-review/SKILL.md", "held change`n")
Kit sync
Check 'hold: kit sync (typed) leaves the held skill as it was' { -not (ReadT "$H/.claude/skills/gerrit-review/SKILL.md").Contains('held change') }
Kit hold skill gerrit-review --off
$h2 = @(Held)
Check 'hold --off: exit 0, says kit sync brings the newest, the held line gone' { $rc -eq 0 -and $out -ceq 'kit：skill gerrit-review 不再固定，kit sync 會換成來源最新的' -and $h2.Count -eq 0 }
Kit sync
Check 'hold --off: kit sync brings it' { (ReadT "$H/.claude/skills/gerrit-review/SKILL.md").Contains('held change') }
$st = ReadT "$H/.config/agentkit/state.tsv"
Kit hold agent gerrit
$r1 = $rc; $o1 = $out
Kit hold skill gerrit-review --of
$r2 = $rc; $o2 = $out
Kit hold skill
$r3 = $rc
Kit hold skill nope
Check 'hold: a kind it does not take, a word not --off, no name -> usage, exit 1; one no source has -> 找不到; state.tsv untouched' { $r1 -eq 1 -and $o1.Contains('用法：kit hold rule|skill|mcp|plugin <名字> [--off]') -and $r2 -eq 1 -and $o2.Contains('用法：kit hold') -and $r3 -eq 1 -and $rc -eq 1 -and $out.Contains('找不到 skill:nope（打 kit list 看有哪些）') -and (ReadT "$H/.config/agentkit/state.tsv") -ceq $st }

} catch { Stopped $_ } finally { Done }
