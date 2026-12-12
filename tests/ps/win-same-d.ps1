. (Join-Path $PSScriptRoot "../lib.ps1")
try {
Kit init $TEAM
# #291 Windows D1: tab, agents, agent, describe, new (mcp --config too), tools, outdated, channel's words: kit-rs.exe's alone on
# Windows (kit.ps1 goes): what it says checked against what is written here, never a 3. What bash reads in its own way (a \ in a
# name, a folder where a file goes): kit-rs.exe says it does not take it (exit 1, the code in its words), nothing written.
# (Windows without kit-rs.exe of this commit, KIT_RS: red, not skipped: kit.cmd has nothing else for these once kit.ps1 goes)
if ($OnWindows) { Check 'kit-rs.exe of this commit there (KIT_RS)' { [bool]$script:RsExe } }
function Own([string]$label, [bool]$err, [scriptblock]$ok) { # kit-rs.exe ARGS alone: not a 3, OK true of $out, $rc
    if (-not $script:RsExe) { return }
    Rs-Run $err @($args); $own = $true
    $good = $own -and $rc -ne 3 -and [bool](& $ok)
    Check "kit-rs.exe's own: $label" { $good }
    if (-not $good) { [Console]::WriteLine("  rs($rc, own $own): $($out -replace "`n", '⏎')") }
}
function Odd([string]$code) { $rc -eq 1 -and $out.Contains("看不懂這個輸入（$code），什麼都沒改") }
$C = Join-Path $H '.config/agentkit'
$Api = '"api": "[0-9]+\.[0-9]+"'
$Ver = [regex]::Escape($KitVer)
# ---------- tab: KIT_VERSION and KIT_API without a unix/kit (kit.ps1's folder, KIT_API built in) ----------
Own 'tab list --json, none' $false { $rc -eq 0 -and $out -cmatch "^\{`"kit`": `"$Ver`", $Api, `"tabs`": \[\]\}$" } tab list --json
$PJ = Join-Path $T 'proj'; W "$PJ/.agentkit" "skill:gerrit-workflow`n"; [void](New-Item -ItemType Directory -Force -Path "$PJ/sub")
W "$C/tabs/t5/tab.tsv" "tool`tclaude`nagent`tgerrit`ndir`t$PJ\sub`nmade`t1700000000`npid`t999999`nitem`tskill`tgerrit-review`tagent`n"
Own 'tab list --json, one' $false { $rc -eq 0 -and $out.Contains('{"tab": "t5", "tool": "claude", "agent": "gerrit", "dir": ') -and $out.Contains('"made": 1700000000, "live": false, "items": 1}') } tab list --json
Own 'tab list (text)' $true { $rc -eq 0 -and $out -ceq "t5`tclaude`tgerrit`t$PJ\sub`t1 項（沒在跑）" } tab list
Own 'tab show --json: the folder''s own found above its folder (a Windows path)' $false {
    $rc -eq 0 -and $out -cmatch "^\{`"kit`": `"$Ver`", $Api, `"tab`": `"t5`"" -and $out -cmatch '"folder": \{"dir": "[^"]*\\\\proj", "items": \[\{"kind": "skill", "name": "gerrit-workflow"\}\]\}' } tab show t5 --json
Own 'tab show (text)' $true { $rc -eq 0 -and $out -cmatch '(?m)^.*\\proj 的（kit add --dir 改）：$' -and $out.Contains("  skill:gerrit-workflow") -and $out.Contains('分頁 t5：claude，從 agent gerrit 開，在 ') } tab show t5
W "$C/tabs/t6/tab.tsv" "tool`tcodex`ndir`t$T\nowhere`n"
Own 'tab show: its folder gone, no folder''s own' $false { $rc -eq 0 -and $out.Contains('"folder": {"dir": null, "items": []}') } tab show t6 --json
Own 'tab list a word it does not take' $true { $rc -eq 1 -and $out.StartsWith('kit: 用法：kit tab ') } tab list --bogus
Own 'tab bind a \ in the agent''s name' $true { $rc -eq 1 -and $out -ceq 'kit: 找不到 agent a\b（打 kit agents 看有哪些）' -and -not (Test-Path -LiteralPath "$C/tabs/t9") } tab bind 'a\b' --tab t9
$keep = $env:AGENTKIT_CONFIG; $env:AGENTKIT_CONFIG = Join-Path $T 'noinit'
Own 'tab list, kit not set up' $true { $rc -eq 1 -and $out -ceq 'kit: 還沒設定：先打  kit init <網址或資料夾>' } tab list
Own 'tab list --json, kit not set up' $false { $rc -eq 1 -and $out -ceq '{"error": {"code": "not_init", "message": "還沒設定：先打  kit init <網址或資料夾>"}}' } tab list --json
if ($null -eq $keep) { Remove-Item env:AGENTKIT_CONFIG } else { $env:AGENTKIT_CONFIG = $keep }
# ---------- agents, agent ----------
# (the odd inputs below: kit-rs.exe's own words since agents, describe and new are kit-rs's alone (d702df4f: their bash went, so no
# fallback code is said for them any more), exit 1, nothing written)
Own 'agents --json' $false { $rc -eq 0 -and $out -cmatch "^\{`n  `"kit`": `"$Ver`",`n  `"tools`": \[`"claude`"" -and $out.Contains('{"name": "gerrit", "description": "Gerrit helper", "source": "team"') } agents --json
Own 'agents --open --json' $false { $rc -eq 0 -and $out.StartsWith('{') } agents --open --json
$G = "$TEAM/agents/gerrit.md"; $g0 = ReadT $G
Own 'agent add skill: a \ in its name, not taken' $true { $rc -eq 1 -and $out -ceq 'kit: 找不到 skill:x\y（kit 的來源裡沒有）' -and (ReadT $G) -ceq $g0 } agent gerrit add skill 'x\y'
Own 'agent add skill (written)' $true { $rc -eq 0 -and $out.Contains('agent gerrit：加上 skill:gerrit-workflow') -and (ReadT $G).Contains('skills: [gerrit-review, gerrit-workflow]') } agent gerrit add skill gerrit-workflow
W $G $g0
# ---------- describe ----------
$DZ = "$TEAM/descriptions-zh.txt"
Own 'describe (written)' $true { $rc -eq 0 -and $out.StartsWith('已寫好 skill:gerrit-review 的中文說明') -and (ReadT $DZ) -cmatch "^skill:gerrit-review`t[^`t]+`t審查一個變更`n\z" } describe skill gerrit-review '審查一個變更'
Remove-Item -LiteralPath $DZ; [void](New-Item -ItemType Directory -Path $DZ)
Own 'describe: descriptions-zh.txt a folder, not taken' $true { $rc -eq 1 -and $out.StartsWith('kit: ') -and $out.EndsWith('\descriptions-zh.txt 不是檔案，或讀不到') -and @(Get-ChildItem -LiteralPath $DZ).Count -eq 0 } describe skill gerrit-review 'x'
Remove-Item -LiteralPath $DZ
Own 'describe --todo' $true { $rc -eq 0 -and $out.Contains("skill:gerrit-review`treview a change") } describe --todo
# ---------- new mcp --config (mcp.awk's reading in kit-rs.exe) ----------
$hdr = '# 用 kit new mcp --config 從貼上的設定建立。${名字} 是環境變數：值不放在這裡，每台電腦自己設定。'
W "$T/p.json" '{"mcpServers": {"zz": {"command": "npx", "args": ["-y", "@scope/pkg@1.2.3"], "env": {"API_KEY": "sk-abcdefgh12345"}}}}'
$zy = "$hdr`n# 要先設定的環境變數：API_KEY`ncommand: npx`nargs:`n  - -y`n  - `"@scope/pkg@1.2.3`"`nenv:`n  API_KEY: `${API_KEY}`n"
Own 'new mcp --config --look (JSON)' $false { $rc -eq 0 -and $out.StartsWith('{"name": "zz", "source": "team", ') -and $out.Contains('"exists": false, "type": "stdio", "yaml": "' + $zy.Replace('\', '\\').Replace('"', '\"').Replace("`n", '\n') + '"') -and
    $out.Contains('"secrets": [{"where": "env.API_KEY", "var": "API_KEY"}], "vars": ["API_KEY"], "requires": ["node"], "packages": [{"kind": "npm", "package": "@scope/pkg", "version": "1.2.3", "bad": ""}], "warnings": []}') -and -not (Test-Path -LiteralPath "$TEAM/mcp/zz.yaml") } new mcp --config "$T/p.json" --to team --look
Own 'new mcp --config (JSON, written)' $true { $rc -eq 0 -and $out.Contains('（在 team）') -and $out.Contains('  env.API_KEY 像是密碼或 token：檔案裡寫成 ${API_KEY}（值沒有寫進去）') -and
    $out.Contains('  套件 @scope/pkg 固定在 1.2.3 版。') -and (ReadT "$TEAM/mcp/zz.yaml") -ceq $zy } new mcp --config "$T/p.json" --to team
Own 'new mcp --config: one already there' $true { $rc -eq 1 -and $out.Contains('已經有 mcp:zz') } new mcp --config "$T/p.json" --to team
Remove-Item -LiteralPath "$TEAM/mcp/zz.yaml"
W "$T/p.txt" "claude mcp add yy -e TOKEN=ghp_abcdefgh12345678 -- uvx yy-server==0.3.0`n"
Own 'new mcp --config (claude mcp add, written)' $true { $rc -eq 0 -and (ReadT "$TEAM/mcp/yy.yaml") -ceq "$hdr`n# 要先設定的環境變數：TOKEN`ncommand: uvx`nargs:`n  - yy-server==0.3.0`nenv:`n  TOKEN: `${TOKEN}`n" } new mcp --config "$T/p.txt" --to team
Remove-Item -LiteralPath "$TEAM/mcp/yy.yaml"
W "$T/p.toml" "[mcp_servers.ww]`nurl = `"https://h.example/mcp`"`nbearer_token_env_var = `"WW_TOKEN`"`n"
Own 'new mcp --config (config.toml, --look)' $false { $rc -eq 0 -and $out.Contains('"name": "ww"') -and $out.Contains('"type": "http"') -and $out.Contains('headers:\n  Authorization: \"Bearer ${WW_TOKEN}\"\n') } new mcp --config "$T/p.toml" --to team --look
W "$T/bad.toml" "[[x]]`n"
Own 'new mcp --config: a config.toml it cannot read' $true { $rc -eq 1 -and $out -ceq 'kit: config.toml 的 [[ ]] kit 看不懂' -and -not (Test-Path -LiteralPath "$TEAM/mcp/x.yaml") } new mcp --config "$T/bad.toml" --to team
Own 'new: --look taken as --from''s value, not taken' $false { $rc -eq 1 -and $out -ceq '{"error": {"code": "usage", "message": "--look 前面那個選項少了它的值"}}' -and -not (Test-Path -LiteralPath "$TEAM/skills/zz") } new skill zz --from --look
# ---------- tools (Windows' recipes, --version read) ----------
$FB = Join-Path $T 'fakebin'; W "$FB/frob.cmd" "@echo frob version 2.5.1`r`n"
W "$TEAM/tools/frob.yaml" "name: frob`ninstall:`n  windows: [winget Frob.Frob, scoop frob]`n  linux: [apt frob]`n"
W "$TEAM/tools/nofrob.yaml" "name: nofrob`ninstall:`n  linux: [apt nofrob]`n"
$p0 = $env:PATH; $env:PATH = $FB + $sep + $env:PATH
Own 'tools' $true { $rc -eq 0 -and $out -cmatch '(?m)^frob     2\.5\.1        (winget install --id Frob\.Frob -e --scope user --accept-source-agreements --accept-package-agreements|scoop install frob|（這台沒有可以用的安裝方式）)$' -and
    $out -cmatch '(?m)^nofrob   （沒有）         （這台沒有可以用的安裝方式）$' -and $out -cmatch '(?m)^git +' -and $out -cmatch '(?m)^node +' } tools
$env:PATH = $p0
# ---------- outdated ----------
Own 'outdated --json' $false { $rc -eq 0 -and $out -cmatch "^\{`n  `"kit`": `"$Ver`",`n  $Api,`n  `"at`": [0-9]+,`n  `"skills`": \[\]`n\}$" } outdated --json
Own 'outdated --diff of one never collected' $true { $rc -eq 1 -and $out -ceq 'kit: 沒有收過 nope（來源的 third_party.lock 裡沒有它）' } outdated --diff nope
Own 'outdated --diff --json of one never collected' $false { $rc -eq 1 -and $out -ceq '{"error": {"code": "not_found", "message": "沒有收過 nope（來源的 third_party.lock 裡沒有它）"}}' } outdated --diff nope --json
Own 'outdated --diff: a \ in the name, not taken' $true { Odd 'outdated-odd' } outdated --diff 'a\b'
# ---------- channel: words it does not take ----------
Own 'channel show: no channel, its usage' $true { $rc -eq 1 -and $out.Contains('用法：kit channel list') } channel show
Own 'channel reply: an option it does not take, its usage' $true { $rc -eq 1 -and $out.Contains('用法：kit channel list') } channel reply --bogus x y z
} catch { Stopped $_ } finally { Done }
