. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# ---------- kit open --tab, kit add|rm --tab, kit tab (kit 0.17.0, kit api 1.22) ----------
# What Windows does its own way: no exec (kit starts the tool and waits), the tool found as a .cmd, the memory folder
# passed through Windows' quoting. tests/sh/tabs.sh has the rest, with both kits.
Set-Home (Join-Path $T 'home-tabs')
$S = Join-Path $T 'src-tabs'; $Wk = Join-Path $T 'work tabs'; $FB = Join-Path $T 'fake-tabs'
foreach ($n in 'ta', 'tb') { W "$S/skills/$n/SKILL.md" "---`nname: $n`ndescription: skill $n`n---`n$n body`n" }
W "$S/rules/ra.md" "Rule RA.`n"
W "$S/mcp/ma.yaml" "command: echo`nargs:`n  - ma`n"
W "$S/agents/hello.md" "---`nname: hello`ndescription: h`nrules: [ra]`nskills: [ta]`nmcp: [ma]`n---`nYou are hello.`n"
[void](New-Item -ItemType Directory -Force -Path $Wk, "$H/.codex")
# the fake Claude writes its KIT_TAB and every argument on a line of its own
W "$FB/fake.ps1" "[IO.File]::WriteAllText('$FB/args', ((@(`$env:KIT_TAB) + `$args) -join `"``n`"))`nexit 3`n"
# (Windows: an exe, as the real claude.exe, its arguments split by the C runtime's rules: kit-rs.exe starts it itself; a .cmd
# through powershell -File would take the quotes out of --settings' JSON)
if ($OnWindows) { Add-Type -OutputType ConsoleApplication -OutputAssembly "$FB\claude.exe" -TypeDefinition "public static class FakeClaude { public static int Main(string[] a) { var l = new System.Collections.Generic.List<string>(); l.Add(System.Environment.GetEnvironmentVariable(`"KIT_TAB`")); l.AddRange(a); System.IO.File.WriteAllText(@`"$FB\args`", string.Join(`"\n`", l)); return 3; } }" }
else { W "$FB/claude" "#!/bin/sh`nexec '$Exe' -NoProfile -File '$FB/fake.ps1' `"`$@`"`n"; & chmod +x "$FB/claude" }
Kit init $S; Kit add skill tb
$TB = Join-Path $H '.config/agentkit/tabs'
Push-Location $Wk
try {
    $saved = $env:PATH; $env:PATH = $FB + $sep + $env:PATH; $env:MYTAB = 't1'
    Kit open claude --agent hello --tab-env MYTAB -- --resume x1
    $env:PATH = $saved; Remove-Item env:MYTAB
    $a = @((ReadT "$FB/args") -split "`n")
    $i = [array]::IndexOf($a, '--settings')
    Check 'tabs: open: the tool''s exit code; KIT_TAB; the tab''s folder (--add-dir); the tool''s own last' { $rc -eq 3 -and $a[0] -ceq 't1' -and $a -ccontains (Join-Path $TB 't1') -and $a[-2] -ceq '--resume' -and $a[-1] -ceq 'x1' }
    Check 'tabs: Claude''s memory in the tab, the JSON whole through Windows'' quoting' { $i -gt 0 -and (($a[$i + 1] | ConvertFrom-Json).autoMemoryDirectory.Replace('/', '\') -ceq (Join-Path $TB 't1/memory').Replace('/', '\')) }   # (kit-rs.exe writes t1/memory: / or \ alike to Windows)
    Check 'tabs: the agent''s skill, rule, MCP copied into the tab' { (Test-Path (Join-Path $TB 't1/.claude/skills/ta/SKILL.md')) -and (Test-Path (Join-Path $TB 't1/rules/ra.md')) -and (Test-Path (Join-Path $TB 't1/mcp/ma.yaml')) }
    Kit add --tab t1 skill tb; $r1 = $rc; $o1 = $out
    Kit add --tab t1 skill ta
    Check 'tabs: add --tab: not one the account has; one it already has: said' { $r1 -ne 0 -and $o1 -match '整個帳號已經有' -and $rc -eq 0 -and $out -match '已經有' }
    KitJ tab show t1 --json
    $d = $out | ConvertFrom-Json
    $show = { $rc -eq 0 -and $d.agent -ceq 'hello' -and -not $d.live -and @($d.items).Count -eq 3 -and @($d.account | Where-Object { $_.name -ceq 'tb' }).Count -eq 1 }
    Check 'tabs: tab show --json: the agent''s items, the account''s; not running' $show
    if (-not (& $show)) { [Console]::WriteLine("  tab show t1 --json: rc=$rc $out") }   # it failed once on a busy CI: which part
    # a pid Windows gave to another process since (here: this test's own) is not the tab's tool: its start time differs
    $tf = Join-Path $TB 't1/tab.tsv'; $own = $(if ($OnWindows) { (Get-Process -Id $PID).StartTime.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ') } else { ("$(& ps -o lstart= -p $PID)" -replace '\s+', ' ').Trim() })   # kit's Proc-Start
    $base = ((ReadT $tf) -split "`n" | Where-Object { $_ -and $_ -notmatch '^(pid|start)\t' }) -join "`n"
    W $tf "$base`npid`t$PID`nstart`t1`n"; KitJ tab show t1 --json; $l1 = ($out | ConvertFrom-Json).live
    W $tf "$base`npid`t$PID`nstart`t$own`n"; KitJ tab show t1 --json; $l2 = ($out | ConvertFrom-Json).live
    W $tf "$base`npid`t$PID`n"; KitJ tab show t1 --json; $l3 = ($out | ConvertFrom-Json).live
    Check 'tabs: live: the pid and its start time (a pid given to a new process is not running; a tab from before 0.18.1, no start: the pid alone)' { -not $l1 -and $l2 -and $l3 }
    W $tf "$base`n"
    # kit tab resume (#223): the line typed into a Windows tab's shell (Windows PowerShell 5.1: no &&) goes to the folder
    # it last ran in, then on to Claude only if that worked; a fake hc keeps what it was sent
    $FH = Join-Path $T 'fakehc-tabs'; $Dq = Join-Path $T ("it's " + [char]0x2019 + 'here' + [char]0x201A); [void](New-Item -ItemType Directory -Force -Path $Dq)
    W "$FH/fake.ps1" "if (`$args[0] -ceq 'get') { [Console]::Out.WriteLine('{`"foreground`":{`"name`":`"powershell.exe`"}}') } elseif (`$args[0] -ceq 'send') { [IO.File]::WriteAllText('$FH/sent', [string]`$args[-1]); [IO.File]::WriteAllText('$FH/from', [string]`$env:HC_TERMINAL_ID) }`nexit 0`n"
    if ($OnWindows) { W "$FH/bin/hc.cmd" "@`"$Exe`" -NoProfile -ExecutionPolicy Bypass -File `"$FH\fake.ps1`" %*`r`n" }
    else { W "$FH/bin/hc" "#!/bin/sh`nexec '$Exe' -NoProfile -File '$FH/fake.ps1' `"`$@`"`n"; & chmod +x "$FH/bin/hc" }
    W "$TB/t2/tab.tsv" "tool`tclaude`nsession`tabc-1`ndir`t$Dq`n"
    $saved = $env:PATH; $env:PATH = (Join-Path $FH 'bin') + $sep + $env:PATH
    $env:HC_TERMINAL_ID = 't99'; Kit tab resume t2; $env:PATH = $saved; $s2 = ReadT "$FH/sent"; $f2 = ReadT "$FH/from"; $h2 = $env:HC_TERMINAL_ID; Remove-Item env:HC_TERMINAL_ID
    $pe = $null; $ast = [Management.Automation.Language.Parser]::ParseInput($s2, [ref]$null, [ref]$pe)
    $sl = @($ast.FindAll({ param($x) $x -is [Management.Automation.Language.CommandAst] -and $x.GetCommandName() -ceq 'Set-Location' }, $true))   # (its folder, as PowerShell reads it: ' and ‘ ’ ‚ ‛ doubled)
    $want = if ($OnWindows) { "Set-Location -LiteralPath '$($Dq -replace '[''\u2018-\u201B]', '$0$0')'; if (`$?) { kit open claude --tab-env HC_TERMINAL_ID -- --resume abc-1 }" } else { "cd '$($Dq.Replace("'", "'\''"))' $(([string][char]38) * 2) kit open claude --tab-env HC_TERMINAL_ID -- --resume abc-1" }
    Check 'tabs: tab resume: in the folder it last ran in, Claude only if that worked; on Windows a line its PowerShell parses; sent as no tab, or hc wraps it in <hc from=…> (#223)' { $rc -eq 0 -and $s2 -ceq $want -and $f2 -eq '' -and $h2 -ceq 't99' -and (-not $OnWindows -or (@($pe).Count -eq 0 -and $sl.Count -eq 1 -and $sl[0].CommandElements[2].Value -ceq $Dq)) }
    if ($s2 -cne $want -or ($OnWindows -and @($pe).Count)) { [Console]::WriteLine("  sent: $s2 / parse errors: $(@($pe) -join '; ')") }
    # a tab's folder that is a link (#291): kit open --tab and kit add --tab stop, the tool not started, nothing written
    # through it (551d811: a second Is-Link in kit.ps1 took the path for an item, these checks did nothing)
    $EL = Join-Path $T 'elsewhere-tab'; W "$EL/tab.tsv" "agent`t`nmade`t1`n"; $TL = Join-Path $TB 'tl'
    [void](New-Item -ItemType $(if ($OnWindows) { 'Junction' } else { 'SymbolicLink' }) -Path $TL -Target $EL)
    Remove-Item -LiteralPath "$FB/args" -ErrorAction SilentlyContinue
    $saved = $env:PATH; $env:PATH = $FB + $sep + $env:PATH; Kit open claude --agent hello --tab tl; $env:PATH = $saved; $ro = $rc; $oo = $out
    Kit add --tab tl skill tb
    Check 'tabs: a tab folder that is a link: open --tab and add --tab refused, said why; the tool not started, nothing written through it' { $ro -ne 0 -and $oo -match '是連結' -and -not (Test-Path "$FB/args") -and $rc -ne 0 -and $out -match '是連結' -and (ReadT "$EL/tab.tsv") -ceq "agent`t`nmade`t1`n" -and @(Get-ChildItem -LiteralPath $EL -Force).Count -eq 1 }
    if ($ro -eq 0 -or $oo -notmatch '是連結' -or $out -notmatch '是連結') { [Console]::WriteLine("  open --tab tl: rc=$ro $oo / add --tab tl: rc=$rc $out") }
    if (Test-Path -LiteralPath $TL) { [IO.Directory]::Delete($TL) }   # (the link only)
    Kit tab rm t1
    Check 'tabs: tab rm: its folder goes' { $rc -eq 0 -and -not (Test-Path (Join-Path $TB 't1')) }
} finally { Pop-Location }
} catch { Stopped $_ } finally { Done }
