. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# ---------- kit compact ADDRESS queued|sent|done|clear: kit.ps1's own on Windows (kit.cmd does not hand it to kit-rs.exe) ----------
# compact.tsv as unix/kit's cmd_compact writes it (tests/sh/compact.sh): "address TAB state TAB when (epoch)", LF, one row per
# agent (its last mark, at the end), rows older than 30 minutes dropped on the next write; kit status --json "compact" lists them.
$CF = "$H/.config/agentkit/compact.tsv"
function Rows { @((ReadT $CF) -split "`n" | Where-Object { $_ } | ForEach-Object { $f = $_.Split("`t"); "$($f[0])`t$($f[1])" + $(if ($f[2] -cmatch '^[0-9]{10}$') { '' } else { "`t?$($f[2])" }) }) }
Kit compact home/t1 queued
$r1 = $rc; $o1 = $out
Kit compact t2 sent
Kit compact home/t1 done
$rows = @(Rows)
Check 'compact: exit 0, says nothing; one row per agent (the last mark wins, moved to the end), LF only' { $r1 -eq 0 -and $o1 -ceq '' -and $rc -eq 0 -and ($rows -join '|') -ceq "t2`tsent|home/t1`tdone" -and -not (ReadT $CF).Contains("`r") }
KitJ status --json --fields compact
$j = $null; try { $j = $out | ConvertFrom-Json } catch { }
Check 'compact: kit status --json "compact" lists them, at as a number' { $j -and (@($j.compact | ForEach-Object { "$($_.address)=$($_.state)" }) -join ',') -ceq 't2=sent,home/t1=done' -and @($j.compact | Where-Object { $_.at -isnot [long] -and $_.at -isnot [int] }).Count -eq 0 }
[IO.File]::AppendAllText($CF, "old/t9`tdone`t1000`n", $U8)
Kit compact t2 clear
$rows = @(Rows)
KitJ status --json --fields compact
$j = $null; try { $j = $out | ConvertFrom-Json } catch { }
Check 'compact clear: the row gone; one older than 30 minutes dropped on that write, not listed' { ($rows -join '|') -ceq "home/t1`tdone" -and $j -and (@($j.compact | ForEach-Object { $_.address }) -join ',') -ceq 'home/t1' }
$before = ReadT $CF
Kit compact 'a b' done
$r1 = $rc; $o1 = $out
Kit compact t1 later
$r2 = $rc; $o2 = $out
Kit compact t1
Check 'compact: an address with a space, a state not one of the four, a word missing -> usage, exit 1; compact.tsv untouched' { $r1 -eq 1 -and $o1.Contains('用法：kit compact <位址> queued|sent|done|clear') -and $r2 -eq 1 -and $o2.Contains('用法：kit compact') -and $rc -eq 1 -and (ReadT $CF) -ceq $before }

} catch { Stopped $_ } finally { Done }
