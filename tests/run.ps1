# kit's end-to-end tests on Windows, in sections: the Rust runner (rs/tests/e2e: KIT_E2E, an exe of it built for this commit, e.g.
# cross-built on home-ci; else built here with cargo test --release --test e2e) with the arguments as they are. Neither there: red.
# Each section runs in a throwaway home folder of its own, so your real ~/.claude is never touched and several sections run at once.
#   powershell -NoProfile -ExecutionPolicy Bypass -File tests\run.ps1                 every section (-Jobs N: N at once; the default: one per core)
#   ... tests\run.ps1 <section>...       only those (-List: the sections)
#   ... tests\run.ps1 -Changed [<base>]  the sections that test what changed since <base> (default: where this branch
#                                        left master), uncommitted changes too; tests/sections.txt says which (-List too: only says
#                                        them and why, nothing run; here a file of 'rs/*' with no line of its own runs every section:
#                                        kit-rs.exe does all of kit)
# The first line is "kit.ps1: N 個 section…", the last always "kit.ps1: N passed, M failed" (the name kept: CI reads those lines).
# Works with Windows PowerShell 5.1 and PowerShell 7 (also on macOS/Linux).
[CmdletBinding(PositionalBinding = $false)]
param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Names = @(), [int]$Jobs = 0, [switch]$List, [switch]$Changed)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }
$Here = Split-Path -Parent $PSCommandPath
$Root = Split-Path -Parent $Here

# the Rust runner: KIT_E2E, else built here (cargo: built, then asked where it is, in JSON); the arguments handed over as they are
$E = $env:KIT_E2E
if (-not ($E -and (Test-Path -LiteralPath $E -PathType Leaf)) -and (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $E = $null; $env:KIT_COMMIT = @(& git -C $Root rev-parse HEAD)[0]
    $ErrorActionPreference = 'Continue'; Push-Location (Join-Path $Root 'rs')
    try {
        & cargo test --release --test e2e --no-run -q -j 2 2>&1 | ForEach-Object { [Console]::Error.WriteLine("$_") }
        if ($LASTEXITCODE -eq 0) { $E = @(& cargo test --release --test e2e --no-run -q -j 2 --message-format=json 2>$null | ForEach-Object { if ($_ -match '"name":"e2e"' -and $_ -match '"executable":"([^"]+)"') { $Matches[1].Replace('\\', '\') } }) | Select-Object -Last 1 }
    } finally { Pop-Location; $ErrorActionPreference = 'Stop' }
    if (-not $E) { [Console]::Error.WriteLine('kit.ps1: 測試的 runner 編不成（rs/tests/e2e）'); [Console]::WriteLine('kit.ps1: 0 passed, 1 failed'); exit 1 }
}
if (-not ($E -and (Test-Path -LiteralPath $E -PathType Leaf))) {
    [Console]::Error.WriteLine('kit.ps1: 沒有測試的 runner：KIT_E2E 沒給（或不是檔案），也沒有 cargo 可以編（rs/tests/e2e）')
    [Console]::WriteLine('kit.ps1: 0 passed, 1 failed'); exit 1
}
$a = @(); if ($Jobs -gt 0) { $a += @('-j', "$Jobs") }; if ($List) { $a += '--list' }; if ($Changed) { $a += '--changed' }; $a += $Names
Push-Location $Root
try { & $E @a; $rc = $LASTEXITCODE } finally { Pop-Location }
exit $rc
