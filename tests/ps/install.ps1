. (Join-Path $PSScriptRoot "../lib.ps1")
# install.ps1 adds its folder to the real user PATH (HKCU\Environment): put it back as it was, or every run leaves a
# Temp\kit-test.*\inst behind there (win-build had 18 of them, 11/29)
# One at a time on a machine (two CI runs side by side, #314: the second kept the first one's Temp folder as 「as it was」): a lock file in
# the real Temp, held to this section's end; 10 minutes, then the section skipped
$pathKey = $null; $pathWas = $null; $pathKind = $null; $pathLock = $null
if ($OnWindows) { for ($i = 0; $i -lt 1200 -and -not $pathLock; $i++) { try { $pathLock = [IO.File]::Open((Join-Path ([IO.Path]::GetTempPath()) 'kit-test-userpath.lock'), 'OpenOrCreate', 'ReadWrite', 'None') } catch { Start-Sleep -Milliseconds 500 } } }
# not had in 10 minutes (another run of this section holds it): every install.ps1 here writes the user PATH, so none of it runs (#314:
# two runs side by side put back each other's PATH, a Temp\kit-test.*\inst left in it); said, not red
if ($OnWindows -and -not $pathLock) { [Console]::WriteLine('skip: install.ps1 (another run of this section holds kit-test-userpath.lock: the user PATH is not written without it)'); Done }
if ($OnWindows) { $pathKey = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    if ($pathKey) { $pathWas = $pathKey.GetValue('Path', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        if ($null -ne $pathWas) { $pathKind = $pathKey.GetValueKind('Path') } } }
try {
# what this section needs that the old one-file run.ps1 had done before it
$realKit = $Kit
function KitAt([string]$ps1) { # kit-rs.exe ARGS as the kit.cmd installed there runs it (KIT_RS_PS1: lib\kit.ps1, its folder): both streams
    $keep = @{}; foreach ($k in 'HOME', 'KIT_RS_PS1') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }
    if ($OnWindows) { $env:HOME = $env:USERPROFILE }; $env:KIT_RS_PS1 = $ps1
    try { (& $script:RsExe @args 2>&1 | ForEach-Object { "$_" }) -join "`n" } finally { foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) } }
}
$tmpl = (ReadT (Join-Path $Repo 'templates/gitea-kit-check.yaml')).Replace("`r", '').TrimEnd("`n")   # output lines are joined with LF
# ---------- install.ps1 ----------
$env:AGENTKIT_HOME = Join-Path $T 'inst'
& $Exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Repo 'windows/install.ps1') -Quiet
Remove-Item env:AGENTKIT_HOME
$Kit = Join-Path $T 'inst/lib/kit.ps1'   # (not there: kit-rs.exe's folder, as kit.cmd says it)
if ($OnWindows -and $script:RsExe) { Copy-Item -LiteralPath $script:RsExe -Destination (Join-Path $T 'inst/lib/kit-rs.exe') }   # (what kit self-update puts there next)
Kit ci-template
Check 'installed kit has the ci template' { $rc -eq 0 -and $out -ceq $tmpl }
# Claude Code runs commands in Git Bash on Windows, which finds kit.exe by name but not kit.cmd (win-trade/t5 had no kit, 12/8)
$gb = Join-Path $env:ProgramFiles 'Git\bin\bash.exe'
if ($OnWindows -and (Test-Path -LiteralPath $gb)) {
    $o = (& $gb -c 'export PATH=$(cygpath -u $1):$PATH; kit ci-template' _ (Join-Path $T 'inst') 2>&1 | ForEach-Object { "$_" }) -join "`n"; $grc = $LASTEXITCODE
    Check 'installed kit runs by name from Git Bash' { $grc -eq 0 -and $o -ceq $tmpl }
} else { Write-Host 'skip: no Git Bash here' }
# Claude's status line and hooks (#291): the installed kit.cmd, its path with / and not quoted, so that Claude runs it in Git Bash
# and in PowerShell (Windows without Git Bash) alike, what Claude hands over on stdin read
if ($OnWindows) {
    $h0 = $H; Set-Home (Join-Path $T 'homei'); Kit init $TEAM
    $slc = "$(JGet "$H/.claude/settings.json" 'statusLine.command')".Trim('"'); $kcm = (Join-Path $T 'inst/kit.cmd').Replace('\', '/')
    W "$T/sli.json" '{"model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"context_window":{"context_window_size":400000,"current_usage":{"input_tokens":2,"cache_creation_input_tokens":1146,"cache_read_input_tokens":138452},"used_percentage":34.9}}'
    $o1 = "$(Get-Content -Raw "$T/sli.json" | & $Exe -NoProfile -Command $slc 2>&1)".Trim()
    $plain = $kcm -cmatch '^[A-Za-z0-9:/._-]+\z'   # (other characters: powershell -File "…" as before)
    Check 'statusLine: the installed kit.cmd, not quoted (else powershell -File); PowerShell runs it, stdin read' { $(if ($plain) { $slc -ceq "$kcm statusline" } else { $slc.StartsWith('powershell ') }) -and $o1 -ceq 'Opus 5.5 · context 35%（139k / 400k）' }
    if (Test-Path -LiteralPath $gb) { $o2 = "$(& $gb -c "$slc < '$($T.Replace('\', '/'))/sli.json'" 2>&1)".Trim()
        Check 'statusLine: Git Bash runs it too, stdin read' { $o2 -ceq 'Opus 5.5 · context 35%（139k / 400k）' } }
    if ($plain) { Check 'hooks: Claude''s run the installed kit.cmd too' { (ReadT "$H/.claude/settings.json").Contains("`"$kcm handoff-hook`"") } }
    Set-Home $h0
    Check 'install.ps1 puts its own copy in lib (what kit.cmd says to run when kit-rs.exe is gone)' { (Test-Path -LiteralPath (Join-Path $T 'inst/lib/install.ps1')) -and (Get-FileHash (Join-Path $T 'inst/lib/install.ps1')).Hash -ceq (Get-FileHash (Join-Path $Repo 'windows/install.ps1')).Hash }
    # (#291: kit is kit-rs.exe only) none there: kit.cmd and Git Bash's kit say how to put it back, exit 1
    $ix = Join-Path $T 'inst/lib/kit-rs.exe'; Move-Item -LiteralPath $ix -Destination "$ix.away"
    $kr = $env:KIT_RS; Remove-Item env:KIT_RS -ErrorAction SilentlyContinue   # (kit.cmd and the sh kit run KIT_RS's when it is set: CI sets it)
    $o3 = "$(& (Join-Path $T 'inst\kit.cmd') version 2>&1)"; $c3 = $LASTEXITCODE
    Check 'kit.cmd without kit-rs.exe: says to run install.ps1 again, exit 1' { $c3 -eq 1 -and $o3.Contains('少了這一版的 kit-rs.exe') -and $o3.Contains((Join-Path $T 'inst\lib\install.ps1')) -and $o3.Contains(' -Rev ') }
    if (Test-Path -LiteralPath $gb) { $o4 = "$(& $gb -c 'export PATH=$(cygpath -u $1):$PATH; kit version' _ (Join-Path $T 'inst') 2>&1)"; $c4 = $LASTEXITCODE
        Check 'Git Bash''s kit without kit-rs.exe: the same, exit 1' { $c4 -eq 1 -and $o4.Contains('少了這一版的 kit-rs.exe') -and $o4.Contains('lib\install.ps1') -and $o4.Contains(' -Rev ') }
        # (as unix/kit) git's commit-msg check: the commit let through, kept in unchecked-commits.tsv for kit task stopcheck
        W "$T/cmsg" "x`n`nTask: 1`n"; $uc = Join-Path $(if ($env:AGENTKIT_CONFIG) { $env:AGENTKIT_CONFIG } else { Join-Path $H '.config/agentkit' }) 'unchecked-commits.tsv'; Remove-Item -LiteralPath $uc -ErrorAction SilentlyContinue
        $o5 = "$(& $gb -c 'export PATH=$(cygpath -u $1):$PATH; kit task check-commit "$2"' _ (Join-Path $T 'inst') "$T/cmsg" 2>&1)"; $c5 = $LASTEXITCODE
        Check 'Git Bash''s kit without kit-rs.exe: a commit let through, kept to be checked' { $c5 -eq 0 -and $o5.Contains('commit 放行') -and (Test-Path -LiteralPath $uc) } }
    $o6 = "$(& (Join-Path $T 'inst\kit.cmd') task check-commit "$T/cmsg" 2>&1)"; $c6 = $LASTEXITCODE
    Check 'kit.cmd without kit-rs.exe: a commit let through' { $c6 -eq 0 -and $o6.Contains('commit 放行') }
    $env:KIT_RS = $kr; Move-Item -LiteralPath "$ix.away" -Destination $ix
}
# kit 0.2 kept panel files in its own lib: a new install takes them out; a panel installed in a screen program stays
W (Join-Path $T 'inst/lib/herdr/kit-panel/main.js') 'old'; W (Join-Path $T 'inst/lib/kit.ps1') 'old'
$HA = Join-Path $T 'herdr-app'; W "$HA/mods/kit/main.js" 'old'; W "$HA/mods/kit/.kit-panel" ''
$env:AGENTKIT_HOME = Join-Path $T 'inst'; $env:HERDR_APP_HOME = $HA
& $Exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Repo 'windows/install.ps1') -Quiet
Remove-Item env:AGENTKIT_HOME, env:HERDR_APP_HOME
Check "reinstall removes the panel files kit 0.2 left in its own folder" { -not (Test-Path (Join-Path $T 'inst/lib/herdr')) }
Check 'reinstall leaves an old kit.ps1 (hooks may still name it) and places none' { (ReadT (Join-Path $T 'inst/lib/kit.ps1')) -ceq 'old' }
if ($OnWindows -and $script:RsExe) {   # the next kit sync rewrites the hooks (kit.cmd) and takes it away
    $h0 = $H; Set-Home (Join-Path $T 'homek'); Kit init $TEAM; Set-Home $h0
    Check 'kit sync (init) on Windows: lib\kit.ps1 an older kit left is taken away once the hooks run kit.cmd' { $rc -eq 0 -and -not (Test-Path (Join-Path $T 'inst/lib/kit.ps1')) -and (ReadT (Join-Path $T 'homek/.claude/settings.json')).Contains('kit.cmd') }
}
Check 'reinstall leaves a panel installed in a screen program alone' { (ReadT "$HA/mods/kit/main.js") -eq 'old' -and (Test-Path "$HA/mods/kit/.kit-panel") }
$Kit = $realKit
# a clone with uncommitted edits (an agent working in it): install.ps1 installs what is committed
$D = Join-Path $T 'dirty'
git clone -q $Repo $D 2>$null
if ($LASTEXITCODE -eq 0) {
    [IO.File]::AppendAllText((Join-Path $D 'templates/gitea-kit-check.yaml'), "`n# half-done edit`n")
    $env:AGENTKIT_HOME = Join-Path $T 'inst2'
    & $Exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $D 'windows/install.ps1') -Quiet
    Remove-Item env:AGENTKIT_HOME
    Check 'install.ps1 in a clone with uncommitted edits installs what is committed' { -not ((ReadT (Join-Path $T 'inst2/lib/templates/gitea-kit-check.yaml')) -like '*half-done edit*') -and ((ReadT (Join-Path $D 'templates/gitea-kit-check.yaml')) -like '*half-done edit*') }
} else { Write-Host 'skip: the repo is not a git clone here' }
# kit self-update (kit 0.31.1): what the clone's upstream has, not its HEAD (commits CI has not passed); the clone untouched
$R = Join-Path $T 'up'; $U = Join-Path $T 'dev'; [void](New-Item -ItemType Directory -Force -Path $R)
foreach ($d in 'windows', 'templates', 'tools', 'VERSION') { Copy-Item -Recurse -LiteralPath (Join-Path $Repo $d) -Destination $R }
function G { & git -c user.name=t -c user.email=t@t @args 2>$null }
G -C $R init -q; G -C $R add -A; G -C $R commit -qm v1; G clone -q $R $U
$env:AGENTKIT_HOME = Join-Path $T 'inst3'
& $Exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $U 'windows/install.ps1') -Quiet
W (Join-Path $R 'VERSION') "0.1.1`n"; G -C $R commit -qam v2
W (Join-Path $U 'VERSION') "9.9.9`n"; G -C $U commit -qam 'not pushed yet'
W (Join-Path $U 'windows/install.ps1') "exit 1`n"   # (the clone's own script, older than the version gone to: not the one run)
$v1 = "$(G -C $U rev-parse HEAD)"; $up = "$(G -C $U rev-parse --abbrev-ref '@{u}')"
$o = KitAt (Join-Path $T 'inst3/lib/kit.ps1') self-update
Remove-Item env:AGENTKIT_HOME; G -C $U checkout -q -- windows/install.ps1
Check 'self-update installs upstream''s commit, counts the clone''s own, leaves the clone alone' { (ReadT (Join-Path $T 'inst3/lib/VERSION')).Trim() -ceq '0.1.1' -and $o.Contains("已更新到 0.1.1（$(G -C $R rev-parse --short=12 HEAD)）") -and $o.Contains("     裝的是 $up 那一版；本機 clone 比它多 1 個 commit 沒裝") -and "$(G -C $U rev-parse HEAD)" -ceq $v1 -and (ReadT (Join-Path $T 'inst3/lib/.rev')).Trim() -ceq "$(G -C $R rev-parse HEAD)" }
# kit self-update's kit-rs.exe (#291, as unix/kit's rs_place): only ~/src/kit-rs.git's kit-rs of this commit, its sha256 the
# record's (here SHA256SUMS: no approvals) and it saying that commit itself; else none, and why
$pa = $env:PROCESSOR_ARCHITECTURE; if (-not $OnWindows) { $env:PROCESSOR_ARCHITECTURE = 'AMD64' }
Check 'self-update: no ~/src/kit-rs.git: no kit-rs.exe, why said' { -not (Test-Path (Join-Path $T 'inst3/lib/kit-rs.exe')) -and ($OnWindows -eq $false -or $o.Contains('kit：沒放 kit-rs（這台的 ~/src/kit-rs.git 沒有 kit-rs（CI 還沒放過））：kit 沒有它不能用')) }
function RsUp([string]$sum, [switch]$real) {   # upstream one commit on; ~/src/kit-rs.git's kit-rs built from it (a file that is no exe; -real: a small exe that says that commit, CR LF after it), SHA256SUMS: SUM ('' its real one)
    W (Join-Path $R 'VERSION') "0.1.$((Get-Random) % 1000 + 2)`n"; G -C $R commit -qam vx
    $kw = Join-Path $T "kw$(Get-Random)"; $kb = Join-Path $H 'src/kit-rs.git'; Remove-Item -Recurse -Force -LiteralPath $kb -ErrorAction SilentlyContinue
    W "$kw/COMMIT" "$(G -C $R rev-parse HEAD)`n"; W "$kw/kit-rs-windows-x86_64" "not an exe`n"
    if ($real) { $xe = Join-Path $T "says$(Get-Random).exe"; Add-Type -OutputType ConsoleApplication -OutputAssembly $xe -TypeDefinition "public class S$(Get-Random) { public static void Main() { System.Console.Write(`"$(G -C $R rev-parse HEAD)\r\n`"); } }"; Copy-Item -Force -LiteralPath $xe -Destination "$kw/kit-rs-windows-x86_64" }
    if (-not $sum) { $sum = ([BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([IO.File]::ReadAllBytes("$kw/kit-rs-windows-x86_64")))).Replace('-', '').ToLowerInvariant() }
    W "$kw/SHA256SUMS" "$sum  kit-rs-windows-x86_64`n"
    G init -q --bare $kb; G --git-dir=$kb --work-tree=$kw add -A; G --git-dir=$kb --work-tree=$kw commit -qm built; G --git-dir=$kb branch -f kit-rs HEAD
    $env:AGENTKIT_HOME = Join-Path $T 'inst3'
    $script:o = KitAt (Join-Path $T 'inst3/lib/kit.ps1') self-update
    Remove-Item env:AGENTKIT_HOME
}
function RsIns([string]$c) {   # install.ps1 run by hand (no -Quiet) at commit C: what it said, its exit code; kit's .rev before and after
    $env:AGENTKIT_HOME = Join-Path $T 'inst3'; $b = (ReadT (Join-Path $T 'inst3/lib/.rev')).Trim()
    $x = (& $Exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $U 'windows/install.ps1') -Rev $c 2>&1 | ForEach-Object { "$_" }) -join ''; $r = $LASTEXITCODE; Remove-Item env:AGENTKIT_HOME
    @{ out = $x; rc = $r; before = $b; after = (ReadT (Join-Path $T 'inst3/lib/.rev')).Trim() }
}
# (#291) self-update by kit-rs.exe too: the same words but for the version and commit each new upstream has (compared below)
if ($OnWindows -and $script:RsExe) { $script:RsSelf = $true; try {
    W (Join-Path $U 'windows/install.ps1') "exit 1`n"   # (as above)
    RsUp '' -real; $r0 = $o; $c0 = "$(G -C $R rev-parse HEAD)"; $p0 = Join-Path $T 'inst3/lib/kit-rs.exe'; $s0 = if (Test-Path -LiteralPath $p0) { "$(& $p0 --commit)".Trim() } else { '' }; RsUp '' -real; $s1 = "$(& $p0 --commit)".Trim(); $c1 = "$(G -C $R rev-parse HEAD)"
    G -C $U checkout -q -- windows/install.ps1
    RsUp ('0' * 64); $r1 = $o; RsUp ''; $r2 = $o } finally { $script:RsSelf = $false } }
RsUp ('0' * 64); $o1 = $o; $i1 = RsIns "$(G -C $R rev-parse HEAD)"; RsUp ''; $o2 = $o; $hc = "$(G -C $R rev-parse HEAD)"; $i2 = RsIns $hc; $i3 = RsIns $v1; $i4 = RsIns $hc
# machine.yaml's approvals written another way (a BOM, a space before the colon, indented, quoted): never taken as none
$ac = $env:AGENTKIT_CONFIG; $env:AGENTKIT_CONFIG = Join-Path $T 'apcfg'; [void](New-Item -ItemType Directory -Force -Path $env:AGENTKIT_CONFIG); $apBad = ''
foreach ($l in "$([char]0xFEFF)approvals: C:/none", 'approvals : C:/none', '  approvals: C:/none', '"approvals": C:/none', 'approvals:') {
    [IO.File]::WriteAllText((Join-Path $env:AGENTKIT_CONFIG 'machine.yaml'), "$l`nsigners: C:/none`n", (New-Object Text.UTF8Encoding $false)); $x = RsIns $hc
    if ($x.rc -ne 1 -or ($x.out -replace '\s', '') -notmatch '核准紀錄沒有這一版|讀不出值') { $apBad += " [$l] $($x.rc)" } }
if ($null -eq $ac) { Remove-Item env:AGENTKIT_CONFIG } else { $env:AGENTKIT_CONFIG = $ac }
if ($OnWindows -and $script:RsExe) {
    $nv = { param($x) $x -creplace '0\.1\.[0-9]+', 'V' -creplace '[0-9a-f]{40}', 'C' -creplace '[0-9a-f]{12}', 'C' }   # (40: the -Rev of the words saying how to put kit-rs.exe back)
    Check "self-update by kit-rs.exe: a kit-rs.exe of that commit is put in, over an older one too ($($r0 -replace '\s+', ' '))" { $r0.Contains('kit：kit-rs 放好了（kit-rs-windows-x86_64，sha256 對過SHA256SUMS）') -and $s0 -ceq $c0 -and $s1 -ceq $c1 -and $c0 -cne $c1 }
    $si = New-Object Diagnostics.ProcessStartInfo $script:RsExe, '--commit'; $si.UseShellExecute = $false; $si.RedirectStandardOutput = $true
    $p = [Diagnostics.Process]::Start($si); $x = $p.StandardOutput.ReadToEnd(); $p.WaitForExit()
    Check 'kit-rs.exe --commit: 40 letters and LF, no CR (an older kit-rs.exe, updating to it, takes only the LF off)' { $x -cmatch '\A[0-9a-f]{40}\n\z' }
    Check 'self-update by kit-rs.exe: the words kit.ps1 says (not placed, why), its old kit-rs.exe kept' { (& $nv $r1) -ceq (& $nv $o1) -and (& $nv $r2) -ceq (& $nv $o2) -and -not (Get-ChildItem (Join-Path $T 'inst3/lib') -Filter 'kit-rs.new*') }
}
if ($null -eq $pa) { Remove-Item env:PROCESSOR_ARCHITECTURE -ErrorAction SilentlyContinue } else { $env:PROCESSOR_ARCHITECTURE = $pa }
Check 'self-update: kit-rs whose sha256 is not SHA256SUMS'', or that does not run: not placed, why said' { $o1.Contains('kit：沒放 kit-rs（kit-rs-windows-x86_64 的 sha256 ') -and $o1.Contains(' 跟SHA256SUMS的 000000000000 不一樣）：kit 沒有它不能用') -and $o2.Contains('kit：沒放 kit-rs（kit-rs-windows-x86_64 在這台跑不起來，或說它不是這一版）：kit 沒有它不能用') -and -not (Get-ChildItem (Join-Path $T 'inst3/lib') -Filter 'kit-rs.new*') }   # (an older kit-rs.exe there stays: checked above)
if ($OnWindows) {   # a kit-rs.exe cut off: kit.cmd looks at its size (install.ps1's kit-rs.size) and does not start it (cmd waited for ever on a box nobody sees)
    $il = Join-Path $T 'inst3/lib'; $sz = (ReadT "$il/kit-rs.size").Trim(); $ir = (ReadT "$il/.rev").Trim()
    [IO.File]::WriteAllBytes("$il/kit-rs.exe", [byte[]]([IO.File]::ReadAllBytes($env:ComSpec)[0..999])); W "$il/kit-rs.size" "$ir 5000`r`n"
    $p = Start-Process -PassThru -WindowStyle Hidden $env:ComSpec "/d /c `"$((Join-Path $T 'inst3').Replace('/', '\'))\kit.cmd`" note --history"; $done = $p.WaitForExit(60000); if (-not $done) { & taskkill /T /F /PID $p.Id 2>&1 | Out-Null }
    Remove-Item -LiteralPath "$il/kit-rs.exe"
    Check 'install.ps1 writes kit-rs.size (commit, bytes), -Quiet too; kit.cmd does not start a kit-rs.exe cut off, and ends' { $sz -ceq "$hc 11" -and $done }
}
if ($OnWindows) {   # (one that is placed: needs a real kit-rs.exe of the commit, tried by hand: #291 act 216)
    Check 'install.ps1: kit-rs.exe whose sha256 is not SHA256SUMS'', or that does not run: stopped, kit as it was' { $i1.rc -eq 1 -and $i1.out.Replace(' ', '').Contains('跟SHA256SUMS的不一樣') -and $i2.rc -eq 1 -and $i2.after -ceq $i2.before -and -not (Test-Path (Join-Path $T 'inst3/lib/kit-rs.exe')) -and -not (Get-ChildItem (Join-Path $T 'inst3/lib') -Filter 'kit-rs.new*') }
    Check "install.ps1: approvals written another way are not taken as none:$apBad" { -not $apBad }
    Check 'install.ps1: no kit-rs.exe of this commit: stopped, kit as it was (#291: kit is kit-rs.exe only), which commit there is said' { $i3.rc -eq 1 -and $i3.after -ceq $i3.before -and $i3.out.Contains('kit 不能用') -and $i3.out.Contains("-Rev $hc") -and $i4.rc -eq 1 -and $i4.after -ceq $i4.before }
}
if ($OnWindows) {   # two kit self-update at once, after the checks above (its RsUp installs another commit) (12/13 win-build: four at once read, ran and took away each other's kit-rs.new.exe): one waits for the other (kit's lock), each its own kit-rs.new.PID.exe
    RsUp ''; $env:AGENTKIT_HOME = Join-Path $T 'inst3'; $ps1 = Join-Path $T 'inst3/lib/kit.ps1'; $keep = @{}; foreach ($k in 'HOME', 'KIT_RS_PS1') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }
    $env:HOME = $env:USERPROFILE; $env:KIT_RS_PS1 = $ps1   # (kit-rs.exe as kit.cmd runs it)
    $two = foreach ($n in 1, 2) {
        $a = @{ FilePath = $script:RsExe; ArgumentList = @('self-update') }
        $p = Start-Process -PassThru -NoNewWindow @a -RedirectStandardOutput "$T/two$n.out" -RedirectStandardError "$T/two$n.err"; $null = $p.Handle; $p }   # (Handle: its ExitCode kept)
    foreach ($p in $two) { if (-not $p.WaitForExit(180000)) { & taskkill /T /F /PID $p.Id 2>&1 | Out-Null } }
    foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) }; Remove-Item env:AGENTKIT_HOME
    $cf = if ($env:AGENTKIT_CONFIG) { $env:AGENTKIT_CONFIG } else { Join-Path $env:USERPROFILE '.config/agentkit' }   # (kit's own, as in this section: the test's home)
    $tw = foreach ($n in 1, 2) { (ReadT "$T/two$n.out") + (ReadT "$T/two$n.err") }
    Check 'self-update twice at once: each said why kit-rs is not placed (the file it ran was its own), none read away by the other; no kit-rs.new*, no sync.lock left' {
        @($tw | Where-Object { $_.Contains('kit：沒放 kit-rs（kit-rs-windows-x86_64 在這台跑不起來，或說它不是這一版）') -and -not $_.Contains('讀不了') -and -not $_.Contains('沒有這個檔') }).Count -eq 2 -and
        @($two | Where-Object { $_.ExitCode -eq 0 }).Count -eq 2 -and -not (Get-ChildItem (Join-Path $T 'inst3/lib') -Filter 'kit-rs.new*') -and -not (Test-Path (Join-Path $cf 'sync.lock')) -and -not (Test-Path (Join-Path $cf 'sync.lock.rs')) }
}
if ($pathKey) { $now = [string]$pathKey.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    Check 'install.ps1 adds its folder to the user PATH' { $now -like "*$(Join-Path $T 'inst')*" } }

} catch { Stopped $_ } finally {
    if ($pathKey) { if ($null -eq $pathWas) { $pathKey.DeleteValue('Path', $false) } else { $pathKey.SetValue('Path', $pathWas, $pathKind) }; $pathKey.Close() }
    if ($pathLock) { $pathLock.Dispose() }
    Done }
