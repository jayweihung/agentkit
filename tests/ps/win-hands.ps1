. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# ---------- kit-rs.exe (#291): the four that say what Windows hands to kit-rs.exe say the same ----------
# kit.cmd (cmd.exe runs it), kit.ps1's Rs-Hands, tests/lib.ps1's (the tests run kit-rs.exe where kit.cmd would) and the sh kit
# windows/install.ps1 writes for Git Bash, each run on the same words: one left behind when the others hand a command over is
# a kit.ps1 or kit-rs.exe that the tests never compared. Words with a colon, empty or quoted are not here (cmd.exe cannot tell
# them apart; the sh kit hands nothing with a colon). handoff-hook, codex-guard: all of them (omp's and Codex's hooks run kit.ps1,
# which hands them over before it reads stdin). Git Bash not installed: the sh kit's part skipped.
$Src = $Repo   # (tests/lib.ps1's: the repo)
function Ast-Fn([string]$f, [string]$name) {
    $tk = $null; $er = $null; $ast = [Management.Automation.Language.Parser]::ParseFile((Resolve-Path $f).Path, [ref]$tk, [ref]$er)
    $fn = @($ast.FindAll({ param($n) $n -is [Management.Automation.Language.FunctionDefinitionAst] -and $n.Name -ceq $name }, $true))
    if ($fn.Count -ne 1) { return '' }; $fn[0].Extent.Text -replace "`r`n", "`n"
}
$kitFn = Ast-Fn (Join-Path $Src 'windows/kit.ps1') 'Rs-Hands'
Check 'kit.ps1 and tests/lib.ps1: one Rs-Hands each, the same text' { $kitFn -and $kitFn -ceq (Ast-Fn (Join-Path $Src 'tests/lib.ps1') 'Rs-Hands') }
Invoke-Expression ($kitFn -creplace '^function Rs-Hands', 'function Kit-Hands')

$cl = [IO.File]::ReadAllLines((Join-Path $Src 'windows/kit.cmd')); $i0 = -1; $i1 = -1
for ($i = 0; $i -lt $cl.Count; $i++) { if ($i0 -lt 0 -and $cl[$i] -match '^if "%~1"==') { $i0 = $i }; if ($i0 -ge 0 -and $cl[$i] -ceq 'goto ps') { $i1 = $i; break } }
$cmdF = Join-Path $T 'hands.cmd'
[IO.File]::WriteAllText($cmdF, ((@('@echo off') + $cl[$i0..$i1] + @(':rs', 'echo rs', 'exit /b 0', ':ps', 'echo ps', 'exit /b 0')) -join "`r`n") + "`r`n", (New-Object Text.ASCIIEncoding))
$il = [IO.File]::ReadAllLines((Join-Path $Src 'windows/install.ps1')); $j0 = -1; $j1 = -1
for ($i = 0; $i -lt $il.Count; $i++) { if ($j0 -lt 0 -and $il[$i].StartsWith('h=; case ')) { $j0 = $i }; if ($j0 -ge 0 -and $il[$i] -ceq 'esac;; esac') { $j1 = $i; break } }
$shF = Join-Path $T 'hands.sh'
[IO.File]::WriteAllText($shF, ((@($il[$j0..$j1]) + @('echo "h=$h"')) -join "`n") + "`n", (New-Object Text.UTF8Encoding $false))
$gb = if ($env:ProgramFiles) { Join-Path $env:ProgramFiles 'Git\bin\bash.exe' } else { '' }
$hasSh = $gb -and (Test-Path -LiteralPath $gb)
Check 'kit.cmd and install.ps1: the hand-over lines found' { $i0 -ge 0 -and $i1 -gt $i0 -and $j0 -ge 0 -and $j1 -gt $j0 }

function Cmd-Hands([string[]]$w) { "$(& cmd.exe /d /c $cmdF @w)".Trim() -ceq 'rs' }
function Sh-Hands([string[]]$w) { "$(& $gb ($shF -replace '\\', '/') @w)".Trim() -ceq 'h=1' }
$words = @('task', 'task say', 'task new x', 'task stopcheck', 'task stopcheck --json', 'task stopcheck --json x', 'task stopcheck --hook',
    'pending', 'pending --json', 'pending add x', 'pending done x', 'pending answer x y', 'pending undo x', 'pending notify', 'pending sign-message x', 'event', 'event on', 'channel', 'channel list', 'channel show', 'channel reply',
    'channel set', 'channel join', 'channel leave', 'channel say', 'channel new', 'office', 'office mine', 'office patrol', 'office say',
    'office report', 'office metrics', 'office open', 'tab', 'tab list', 'tab rm', 'tab resume', 'agents', 'agent x', 'check', 'push', 'push --status',
    'describe x', 'new skill', 'tools', 'files', 'used', 'outdated', 'statusline', 'subagent-hook', 'note', 'context --pid', 'list',
    'list --json', 'list x', 'list --json x', 'sync', 'sync --hook', 'sync --hook x', 'sync x', 'add note', 'add task', 'rm tab', 'init',
    'run', 'open', 'self-update', 'Task say', 'LIST', 'status', 'hold x', 'decisions verify', 'approve', 'codex-guard', 'handoff-hook',
    'ls', 'ls --json', 'compact', 'usage', 'diff', 'update x', 'collect x', 'ci-template', 'api', 'version', '--version', 'help', '-h', '--help', 'pending list', 'pending --lines', 'pending x', 'task stopcheck --hook --json', 'install-deps', 'install-tool x', 'place', 'export-self', 'uninstall')
$bad = New-Object System.Collections.Generic.List[string]; $got = New-Object 'System.Collections.Generic.Dictionary[string,bool]' ([StringComparer]::Ordinal)   # (not @{}: its keys ignore case, Task say was task say)
foreach ($s in $words) {
    $w = [string[]]@($s -split ' ')
    $k = [bool](Kit-Hands $w); $c = Cmd-Hands $w; $got[$s] = $k
    $sh = if ($hasSh) { Sh-Hands $w } else { $k }
    if ($k -ne [bool](Rs-Hands $w) -or $k -ne $c -or $k -ne $sh) { $bad.Add("$s (kit.ps1 $k, kit.cmd $c, sh $sh)") }
}
if ($bad.Count) { [Console]::WriteLine("  [win-hands] not the same: $($bad -join '; ')") }
Check "kit.cmd, kit.ps1, tests/lib.ps1$(if ($hasSh) { ', the sh kit' }) hand over the same ($($words.Count) commands)" { $bad.Count -eq 0 }
Check 'which: task (all of stopcheck too), pending, event, list, channel, office with any words, ls, sync, init, add, rm, self-update, tab, agent, check, push, describe, new, compact, usage, diff, update, collect, ci-template, api, version, help, run, open, place, export-self, uninstall, install-tool, install-deps yes; Task, task alone, LIST no (#291 D2)' {
    $got['task say'] -and $got['pending add x'] -and $got['pending done x'] -and $got['pending'] -and $got['list --json'] -and $got['sync --hook'] -and $got['channel list'] -and $got['channel say'] -and $got['office report'] -and $got['tab rm'] -and $got['tab resume'] -and
    $got['agent x'] -and $got['check'] -and $got['push'] -and $got['push --status'] -and $got['describe x'] -and $got['new skill'] -and $got['task stopcheck --json'] -and
    $got['pending answer x y'] -and $got['pending undo x'] -and $got['pending notify'] -and $got['pending sign-message x'] -and
    $got['sync'] -and $got['sync --hook x'] -and $got['add note'] -and $got['rm tab'] -and $got['init'] -and $got['self-update'] -and
    $got['task stopcheck'] -and $got['task stopcheck --json x'] -and $got['task stopcheck --hook --json'] -and $got['list x'] -and $got['office open'] -and $got['channel'] -and $got['event'] -and $got['pending x'] -and $got['pending --lines'] -and
    $got['ls --json'] -and $got['compact'] -and $got['usage'] -and $got['diff'] -and $got['update x'] -and $got['collect x'] -and $got['ci-template'] -and $got['api'] -and $got['version'] -and $got['--version'] -and $got['help'] -and $got['-h'] -and $got['--help'] -and
    $got['run'] -and $got['open'] -and $got['place'] -and $got['export-self'] -and $got['uninstall'] -and $got['install-tool x'] -and $got['install-deps'] -and
    -not ($got['Task say'] -or $got['task'] -or $got['LIST'])
}
Check "handoff-hook, codex-guard: kit.cmd$(if ($hasSh) { ', the sh kit' }) and kit.ps1 (omp's and Codex's hooks run it) hand them over" { foreach ($w in 'handoff-hook', 'codex-guard') { if (-not ((Cmd-Hands @($w)) -and [bool](Kit-Hands @($w)) -and (-not $hasSh -or (Sh-Hands @($w))))) { return $false } }; $true }
Check 'status, hold, decisions, approve, task stopcheck --hook handed over (#291 action 174 A)' { $got['status'] -and $got['hold x'] -and $got['decisions verify'] -and $got['approve'] -and $got['task stopcheck --hook'] }

} catch { Stopped $_ } finally { Done }
