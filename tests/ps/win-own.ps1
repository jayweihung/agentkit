. (Join-Path $PSScriptRoot "../lib.ps1")
try {
# run, open, place, export-self, uninstall, install-tool, install-deps (#291): kit-rs.exe's own on Windows, kit.ps1 not asked.
# kit.cmd does not hand them over yet, so kit-rs.exe is called straight, its environment as kit.cmd sets it; what it says
# and writes checked against values written here. Windows with KIT_RS set only (fake claude, codex, npm, python, winget:
# .cmd files in a folder put first on PATH; nothing installed, the real PATH in the registry never touched).
if (-not ($OnWindows -and $script:RsExe)) { return }
function Own { # kit-rs.exe ARGS: both streams in $out, the exit code in $rc
    $keep = @{}; foreach ($k in 'HOME', 'AGENTKIT_CONFIG', 'KIT_RS_PS1', 'KIT_RS_TOP') { $keep[$k] = [Environment]::GetEnvironmentVariable($k) }
    $env:HOME = $env:USERPROFILE; if (-not $env:AGENTKIT_CONFIG) { $env:AGENTKIT_CONFIG = Join-Path $env:HOME '.config/agentkit' }; Remove-Item env:KIT_RS_TOP -ErrorAction SilentlyContinue; $env:KIT_RS_PS1 = $Kit
    try { $o = & $script:RsExe @args 2>&1 | ForEach-Object { "$_" }; $r = $LASTEXITCODE } finally { foreach ($k in $keep.Keys) { [Environment]::SetEnvironmentVariable($k, $keep[$k]) } }
    $script:out = @($o) -join "`n"; $script:rc = $r; $script:ls = @($o)
}
# main.rs hands these to their code on Windows only once their #[cfg(unix)] goes (#291): till then kit-rs.exe says 3 to them
Own install-tool
if ($rc -eq 3) { [Console]::WriteLine('skip: kit-rs.exe does not do run, open, export-self, uninstall, install-tool, install-deps yet (main.rs)'); return }
Kit init $TEAM
$KC = Join-Path $H '.config/agentkit'
$FB = Join-Path $T 'fakebin'; $env:PATH = $FB + $sep + $env:PATH
$env:TMPDIR = Join-Path $T 'tmp'; [void](New-Item -ItemType Directory -Force -Path $env:TMPDIR)   # (kit-run.* of its own: other sections run at the same time)

# ---------- place ----------
Own place
Check 'own: place: gone since 0.18.0, said, exit 1' { $rc -eq 1 -and $out -match 'kit place 拿掉了' }

# ---------- run, open ----------
W "$FB/claude.cmd" "@echo %*> `"$T\claude-args.txt`"`r`n@exit /b 7`r`n"
W "$FB/codex.cmd" "@exit /b 0`r`n"
$env:KIT_DRY_RUN = '1'
Own run gerrit
$tmp = if ($ls.Count -gt 0 -and $ls[-1] -like 'tmp=*') { $ls[-1].Substring(4) } else { '' }
# (a dry run keeps its folder to look at, without .kit-pid)
Check 'own: run AGENT (dry run): claude, its prompt file, MCP, tools.only and deny, its own temp folder' { $rc -eq 0 -and $ls[0] -ceq 'claude' -and $ls -ccontains '--append-system-prompt-file' -and $ls -ccontains '--mcp-config' -and $ls -ccontains 'Read,Grep,Glob' -and $ls -ccontains 'mcp__gerrit__submit_change' -and $tmp -like "$($env:TMPDIR)*kit-run.*" }
Check 'own: run (dry run): the skill copied, the rule and the agent in its prompt, the MCP in mcp.json' { (Test-Path -LiteralPath "$tmp/.claude/skills/gerrit-review/SKILL.md") -and (ReadT "$tmp/prompt.md") -match 'Only comment, never submit' -and (ReadT "$tmp/prompt.md") -match 'You are the Gerrit helper' -and (ReadT "$tmp/mcp.json") -match '"gerrit":\{"command":"uvx"' }
Own run gerrit --tool codex
$di = @($ls | Where-Object { $_ -like 'developer_instructions=*' })
Check 'own: run --tool codex (dry run): the instructions one argument with no blank, quote or new line (\uXXXX)' { $rc -eq 0 -and $ls -ccontains 'codex' -and $di.Count -eq 1 -and $di[0] -cnotmatch '\s' -and $di[0] -cmatch '\\u000A' -and @($ls | Where-Object { $_ -like 'mcp_servers.gerrit=*' }).Count -eq 1 }
Own run nope
Check 'own: run an agent no source has: said, exit 1' { $rc -eq 1 -and $out -match '找不到 agent nope' }
Own open claude --tab '../x'
Check 'own: open --tab with a bad name: said, exit 1, nothing made' { $rc -eq 1 -and -not (Test-Path -LiteralPath "$KC/x") }
Own open claude --agent gerrit --tab t5
$tt = "$KC/tabs/t5/tab.tsv"
Check 'own: open --agent --tab (dry run): the tab made from its agent, its tool, folder, pid and start' { $rc -eq 0 -and $ls[-1] -like 'tab=*t5' -and (ReadT $tt) -cmatch "(?m)^agent`tgerrit$" -and (ReadT $tt) -cmatch "(?m)^item`tskill`tgerrit-review`tagent$" -and (ReadT $tt) -cmatch "(?m)^tool`tclaude$" -and (ReadT $tt) -cmatch "(?m)^pid`t[0-9]+$" -and (ReadT $tt) -cmatch "(?m)^start`t20" -and $ls -ccontains '--settings' }
Remove-Item env:KIT_DRY_RUN
Own run gerrit
Check 'own: run AGENT: the tool waited for, its exit code back; its temp folder and marker gone' { $rc -eq 7 -and (ReadT "$T\claude-args.txt") -match '--append-system-prompt-file' -and @(Get-ChildItem -LiteralPath $env:TMPDIR -Directory -Filter 'kit-run.*' | Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName '.kit-pid') }).Count -eq 0 -and @(Get-ChildItem -LiteralPath "$KC/run" -File -ErrorAction SilentlyContinue).Count -eq 0 }
Remove-Item -LiteralPath "$T\claude-args.txt" -Force -ErrorAction SilentlyContinue
Own open claude --tab t5 -- --resume x
Check 'own: open --tab: the tool waited for (no exec on Windows), its arguments after --, KIT_TAB; the marker gone' { $rc -eq 7 -and (ReadT "$T\claude-args.txt") -match '--resume x' -and @(Get-ChildItem -LiteralPath "$KC/run" -File -ErrorAction SilentlyContinue).Count -eq 0 }
$p0 = $env:PATH; $env:PATH = $StubHc
try { Own open omp } finally { $env:PATH = $p0 }
Check 'own: open a tool not on PATH: said, exit 1' { $rc -eq 1 -and $out -match '找不到 omp' }

# ---------- export-self ----------
$FR = Join-Path $T 'fakerepo'
W "$FR/unix/kit" "#!/bin/sh`n"; W "$FR/windows/kit.ps1" "# kit`n"; W "$FR/README.md" "hello`n"; W "$FR/LICENSE" "MIT`n"
& git -C $FR init -q 2>$null; & git -C $FR add -A 2>$null; & git -C $FR -c user.name=t -c user.email=t@e.example commit -qm x 2>$null
$env:KIT_RS_LIB = Join-Path $FR 'lib'   # (kit's folder: the repo is the first one above it with unix/kit and windows/kit.ps1)
try {
    Own export-self "$T/exp" --version 1.2.3
    Check 'own: export-self: the tracked files (no LICENSE), INSTALL.md, VERSION; said' { $rc -eq 0 -and $out -match '已匯出 5 個檔案' -and (ReadT "$T/exp/VERSION") -ceq "1.2.3`n" -and (Test-Path -LiteralPath "$T/exp/unix/kit") -and (Test-Path -LiteralPath "$T/exp/INSTALL.md") -and -not (Test-Path -LiteralPath "$T/exp/LICENSE") }
    Own export-self "$T/exp"
    Check 'own: export-self to a folder with files: said, exit 1, nothing changed' { $rc -eq 1 -and $out -match '已經存在而且不是空的' -and (ReadT "$T/exp/VERSION") -ceq "1.2.3`n" }
    Own export-self "$T/exp3" --version 'a b'
    Check 'own: export-self --version with a blank: said, exit 1, no folder' { $rc -eq 1 -and $out -match '版本只能用' -and -not (Test-Path -LiteralPath "$T/exp3") }
    W "$FR/docs/x.md" ("see github" + ".com/x`n"); & git -C $FR add -A 2>$null; & git -C $FR -c user.name=t -c user.email=t@e.example commit -qm y 2>$null
    Own export-self "$T/exp2"
    Check 'own: export-self with a GitHub word: said where, exit 1, the folder taken away' { $rc -eq 1 -and $out -match 'docs/x.md:1: 有 GitHub 的字' -and $out -match '匯出失敗：1 個問題' -and -not (Test-Path -LiteralPath "$T/exp2") }

    # ---------- install-tool ----------
    $TL = Join-Path $T 'toollib'; $env:KIT_RS_LIB = $TL
    W "$TL/tools/fakeprog.yaml" "title: Fake Prog`nbin: [fakeprog]`ninstall:`n  windows: [winget Fake.Prog]`n"
    W "$FB/winget.cmd" "@exit /b 1`r`n"
    $env:KIT_DRY_RUN = '1'
    Own install-tool fakeprog
    Check 'own: install-tool (dry run): winget for this account' { $rc -eq 0 -and $out -ceq 'kit：執行 winget install --id Fake.Prog -e --scope user --accept-source-agreements --accept-package-agreements' }
    W "$FB/fakeprog.cmd" "@echo fakeprog version 1.2.3`r`n"
    Own install-tool fakeprog
    Check 'own: install-tool: the version there read from a .cmd (fakeprog --version)' { $rc -eq 0 -and $out -ceq 'kit：這台已經有 Fake Prog 1.2.3' }
    Own install-tool fakeprog --min 2
    Check 'own: install-tool --min above it (dry run): winget upgrade' { $rc -eq 0 -and $out -ceq 'kit：執行 winget upgrade --id Fake.Prog -e --accept-source-agreements --accept-package-agreements' }
    Remove-Item env:KIT_DRY_RUN; Remove-Item -LiteralPath "$FB/fakeprog.cmd" -Force
    Own install-tool fakeprog
    Check 'own: install-tool, winget failing both ways: said, exit 1' { $rc -eq 1 -and $out -match '改成一般安裝' -and $out -match '安裝失敗：Fake Prog 的每一種裝法都沒有成功（最後是 winget）' }
    Own install-tool nosuch
    Check 'own: install-tool with no recipe: said, exit 1' { $rc -eq 1 -and $out -match 'kit 不知道怎麼裝 nosuch' }
} finally { Remove-Item env:KIT_RS_LIB -ErrorAction SilentlyContinue; Remove-Item env:KIT_DRY_RUN -ErrorAction SilentlyContinue }

# ---------- install-deps ----------
# a fake npm: what npm ci would leave (a package with a bin); a fake python whose venv's python.exe is kit-rs.exe (it says 3 to -m pip)
W "$FB/npm.cmd" "@mkdir node_modules\left-pad-mcp 2>nul`r`n@echo {`"name`": `"left-pad-mcp`", `"bin`": `"cli.js`"}> node_modules\left-pad-mcp\package.json`r`n@echo x> node_modules\left-pad-mcp\cli.js`r`n@exit /b 0`r`n"
W "$FB/python.cmd" "@if `"%~1`"==`"-m`" if `"%~2`"==`"venv`" (mkdir `"%~3\Scripts`" & copy /y `"$($script:RsExe)`" `"%~3\Scripts\python.exe`" >nul & exit /b 0)`r`n@exit /b 1`r`n"
W "$TEAM/skills/dep-skill/SKILL.md" "---`nname: dep-skill`ndescription: d`n---`nx`n"
W "$TEAM/skills/dep-skill/package.json" "{`"name`": `"dep-skill`", `"dependencies`": {`"left-pad-mcp`": `"1.0.0`"}}`n"
W "$TEAM/skills/dep-bad/SKILL.md" "---`nname: dep-bad`ndescription: d`n---`nx`n"
W "$TEAM/skills/dep-bad/package.json" "{`"name`": `"dep-bad`", `"dependencies`": {`"x`": `"github:a/b`"}}`n"
W "$TEAM/skills/dep-py/SKILL.md" "---`nname: dep-py`ndescription: d`n---`nx`n"
W "$TEAM/skills/dep-py/requirements.txt" "requests==2.0`n"
W "$TEAM/mcp/padmcp.yaml" "command: npx`nargs: [-y, left-pad-mcp@1.0.0]`n"
Own install-deps dep-skill
Check 'own: install-deps SKILL: npm run in a folder of its own, swapped in, the files it was made from kept' { $rc -eq 0 -and $out -match 'dep-skill 的 npm 套件裝好了' -and (Test-Path -LiteralPath "$KC/deps/dep-skill/node_modules/left-pad-mcp/cli.js") -and (SameBytes "$TEAM/skills/dep-skill/package.json" "$KC/deps/dep-skill/.kit-src/package.json") -and @(Get-ChildItem -LiteralPath "$KC/deps" -Directory | Where-Object { $_.Name -like 'dep-skill.new.*' }).Count -eq 0 -and -not (Test-Path -LiteralPath "$KC/sync.lock") }
Own install-deps dep-skill
Check 'own: install-deps again: already there' { $rc -eq 0 -and $out -match 'dep-skill 的 npm 套件已經裝好了' }
Own install-deps dep-bad
Check 'own: install-deps, a package not from the registry: said, exit 1, nothing installed' { $rc -eq 1 -and $out -match 'kit 不裝這些 npm 套件' -and $out -match 'github:a/b' -and -not (Test-Path -LiteralPath "$KC/deps/dep-bad") }
Own install-deps dep-py
Check 'own: install-deps, pip failing: said, exit 1, the half-made venv taken away' { $rc -eq 1 -and $out -match '裝套件失敗' -and -not (Test-Path -LiteralPath "$KC/pydeps/dep-py") -and -not (Test-Path -LiteralPath "$KC/pydeps/dep-py.old") }
Own install-deps mcp padmcp
Check 'own: install-deps mcp NAME: its pinned package in mcp-deps, its program found (no awk)' { $rc -eq 0 -and $out -match 'mcp padmcp 的套件裝好了（left-pad-mcp 1.0.0）' -and (Test-Path -LiteralPath "$KC/mcp-deps/padmcp/node_modules/left-pad-mcp/cli.js") }
Own install-deps nope
Check 'own: install-deps, no such skill: said, exit 1' { $rc -eq 1 -and $out -match '找不到 skill nope' }

# ---------- uninstall (not --self: that changes this account's PATH in the registry) ----------
Own uninstall
Check 'own: uninstall: kit''s files out, yours kept' { $rc -eq 0 -and $out -match '已移除 kit 放進 Claude' -and -not (Test-Path -LiteralPath "$KC/machine.yaml") -and -not (Test-Path -LiteralPath "$KC/state.tsv") -and -not (Test-Path -LiteralPath "$KC/deps") -and (ReadT "$H/.claude/CLAUDE.md") -cmatch 'Be brief' -and (ReadT "$H/.claude/CLAUDE.md") -cnotmatch 'agentkit' -and (Test-Path -LiteralPath "$H/.claude/skills/my-own/SKILL.md") -and -not (Test-Path -LiteralPath "$H/.claude/skills/gerrit-review") }
if ($rc -ne 0) { [Console]::WriteLine("  uninstall said: $($out -replace "`n", '⏎')") }
} catch { Stopped $_ } finally { Done }
