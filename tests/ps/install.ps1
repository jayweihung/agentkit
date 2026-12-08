. (Join-Path $PSScriptRoot "../lib.ps1")
# install.ps1 adds its folder to the real user PATH (HKCU\Environment): put it back as it was, or every run leaves a
# Temp\kit-test.*\inst behind there (win-build had 18 of them, 11/29)
$pathKey = $null; $pathWas = $null; $pathKind = $null
if ($OnWindows) { $pathKey = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    if ($pathKey) { $pathWas = $pathKey.GetValue('Path', $null, [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
        if ($null -ne $pathWas) { $pathKind = $pathKey.GetValueKind('Path') } } }
try {
# what this section needs that the old one-file run.ps1 had done before it
$realKit = $Kit
$tmpl = (ReadT (Join-Path $Repo 'templates/gitea-kit-check.yaml')).Replace("`r", '').TrimEnd("`n")   # output lines are joined with LF
# ---------- install.ps1 ----------
$env:AGENTKIT_HOME = Join-Path $T 'inst'
& $Exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Repo 'windows/install.ps1') -Quiet
Remove-Item env:AGENTKIT_HOME
$Kit = Join-Path $T 'inst/lib/kit.ps1'
Kit ci-template
Check 'installed kit has the ci template' { $rc -eq 0 -and $out -ceq $tmpl }
# Claude Code runs commands in Git Bash on Windows, which finds kit.exe by name but not kit.cmd (win-trade/t5 had no kit, 12/8)
$gb = Join-Path $env:ProgramFiles 'Git\bin\bash.exe'
if ($OnWindows -and (Test-Path -LiteralPath $gb)) {
    $o = (& $gb -c 'export PATH=$(cygpath -u $1):$PATH; kit ci-template' _ (Join-Path $T 'inst') 2>&1 | ForEach-Object { "$_" }) -join "`n"; $grc = $LASTEXITCODE
    Check 'installed kit runs by name from Git Bash' { $grc -eq 0 -and $o -ceq $tmpl }
} else { Write-Host 'skip: no Git Bash here' }
# kit 0.2 kept panel files in its own lib: a new install takes them out; a panel installed in a screen program stays
W (Join-Path $T 'inst/lib/herdr/kit-panel/main.js') 'old'
$HA = Join-Path $T 'herdr-app'; W "$HA/mods/kit/main.js" 'old'; W "$HA/mods/kit/.kit-panel" ''
$env:AGENTKIT_HOME = Join-Path $T 'inst'; $env:HERDR_APP_HOME = $HA
& $Exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $Repo 'windows/install.ps1') -Quiet
Remove-Item env:AGENTKIT_HOME, env:HERDR_APP_HOME
Check "reinstall removes the panel files kit 0.2 left in its own folder" { -not (Test-Path (Join-Path $T 'inst/lib/herdr')) -and (Test-Path (Join-Path $T 'inst/lib/kit.ps1')) }
Check 'reinstall leaves a panel installed in a screen program alone' { (ReadT "$HA/mods/kit/main.js") -eq 'old' -and (Test-Path "$HA/mods/kit/.kit-panel") }
$Kit = $realKit
# a clone with uncommitted edits (an agent working in it): install.ps1 installs what is committed
$D = Join-Path $T 'dirty'
git clone -q $Repo $D 2>$null
if ($LASTEXITCODE -eq 0) {
    [IO.File]::AppendAllText((Join-Path $D 'windows/kit.ps1'), "`r`n# half-done edit`r`n")
    $env:AGENTKIT_HOME = Join-Path $T 'inst2'
    & $Exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $D 'windows/install.ps1') -Quiet
    Remove-Item env:AGENTKIT_HOME
    Check 'install.ps1 in a clone with uncommitted edits installs what is committed' { -not ((ReadT (Join-Path $T 'inst2/lib/kit.ps1')) -like '*half-done edit*') -and ((ReadT (Join-Path $D 'windows/kit.ps1')) -like '*half-done edit*') }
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
$v1 = "$(G -C $U rev-parse HEAD)"; $up = "$(G -C $U rev-parse --abbrev-ref '@{u}')"
$o = (& $Exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $T 'inst3/lib/kit.ps1') self-update 2>&1 | ForEach-Object { "$_" }) -join "`n"
Remove-Item env:AGENTKIT_HOME
Check 'self-update installs upstream''s commit, counts the clone''s own, leaves the clone alone' { (ReadT (Join-Path $T 'inst3/lib/VERSION')).Trim() -ceq '0.1.1' -and $o.Contains("已更新到 0.1.1（$(G -C $R rev-parse --short=12 HEAD)）") -and $o.Contains("     裝的是 $up 那一版；本機 clone 比它多 1 個 commit 沒裝") -and "$(G -C $U rev-parse HEAD)" -ceq $v1 -and (ReadT (Join-Path $T 'inst3/lib/.rev')).Trim() -ceq "$(G -C $R rev-parse HEAD)" }
if ($pathKey) { $now = [string]$pathKey.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    Check 'install.ps1 adds its folder to the user PATH' { $now -like "*$(Join-Path $T 'inst')*" } }

} finally {
    if ($pathKey) { if ($null -eq $pathWas) { $pathKey.DeleteValue('Path', $false) } else { $pathKey.SetValue('Path', $pathWas, $pathKind) }; $pathKey.Close() }
    Done }
