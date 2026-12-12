#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291): kit describe, kit new, kit tools leave the very bytes bash leaves ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. Each step twice from the same state, through unix/kit: bash alone (KIT_RS=off)
# and with kit-rs (handed over first): their stdout, stderr, exit code and the whole state folder (kit's own and the sources in
# it) the same. The next step goes on from bash's state. kit-rs's exit codes logged (a fake kit-rs in front of it).
# Bash's side of each step is kept in tests/gold/rs-gen/ (lib.sh's gold, #357), not run: its out, err, exit code and what it
# changed in the state (gtree's lines, git's own folders and outdated --diff's download left out); the next step goes on from
# kit-rs's state (the same as bash's when the step passed). KIT_GOLD=update makes it again (unix/kit changed since: red).
# a busy CI machine can take more than the default 5 s to answer node --version: bash and kit-rs then differ (as mcp.sh)
export KIT_PROBE_WAIT=30
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS

# ---------- the fakes: kit-rs that logs its exit code; programs kit tools looks at ----------
F="$T/gfake"; FB="$T/gbin"; mkdir -p "$F" "$FB"
printf '#!/bin/sh\n"%s" "$@"; s=$?\n[ "$1" = --commit ] || echo "$s $1 $2" >> "%s"\nexit $s\n' "$RS" "$T/rs-exit" > "$F/kit-rs"
printf '#!/bin/sh\necho "frob version 1.2.3 (build 7.8)"\n' > "$FB/frob"
printf '#!/bin/sh\necho "no number here" >&2\n' > "$FB/plainv"
printf '#!/bin/sh\necho "first 2\nthen v3.4.5-rc1"\n' > "$FB/twol"
printf '#!/bin/sh\nexit 0\n' > "$FB/brew"
printf '#!/bin/sh\nprintf "a\\0b 1.2\\n"\n' > "$F/nulv"
if /bin/date -d @0 +%s >/dev/null 2>&1; then DA='-d @$KIT_RS_NOW'; else DA='-r $KIT_RS_NOW'; fi
printf '#!/bin/sh\ncase "$1" in +*) [ -n "$KIT_RS_NOW" ] && exec /bin/date %s "$@";; esac\nexec /bin/date "$@"\n' "$DA" > "$F/date"
chmod +x "$F/kit-rs" "$F/nulv" "$F/date" "$FB"/*; : > "$T/rs-exit"
# kit tools' node, git and python: fakes of their own (not this machine's: the same in the gold)
TFB="$T/gtools"; mkdir -p "$TFB"; for x in "node v22.1.0" "git git version 2.40.1" "python3 Python 3.11.2" "python Python 3.11.2"; do printf '#!/bin/sh\necho "%s"\n' "${x#* }" > "$TFB/${x%% *}"; done
# (git's --version only: unix/kit asks git for its own commit (no unix/.rev, as in CI) before it hands kit tools to kit-rs)
printf '#!/bin/sh\n[ "$*" = --version ] && { echo "git version 2.40.1"; exit 0; }\nexec "%s" "$@"\n' "$(command -v git)" > "$TFB/git"; chmod +x "$TFB"/*

# ---------- the state: two sources (one with descriptions-zh.txt, tools), machine.yaml ----------
P="$T/gstate"; S0="$T/gstate0"; TS="$S0/src/team"; PS="$S0/src/plain"
mkdir -p "$TS/rules" "$TS/skills/s1" "$TS/skills/zh" "$TS/skills/crlf" "$TS/skills/nofm" "$TS/mcp" "$TS/agents" "$TS/plugins/pg/.claude-plugin" "$TS/tools" "$PS/rules" "$PS/skills/s1" "$PS/tools" "$S0/conf" "$S0/work/withkit"
printf '# Security rule  \r\n\nbody\n' > "$TS/rules/security.md"; printf 'no heading\n#notone\n' > "$TS/rules/plain.md"; printf '# 已經是中文\n' > "$TS/rules/cn.md"
printf '#   tabs\there \n' > "$TS/rules/tabby.md"
printf -- '---\nname: s1\ndescription: Does "one" thing\n---\nx\n' > "$TS/skills/s1/SKILL.md"
printf -- '---\nname: zh\ndescription: 中文的說明\n---\n' > "$TS/skills/zh/SKILL.md"
printf -- '---\r\nname: crlf\r\ndescription: CR LF one\r\n---\r\n' > "$TS/skills/crlf/SKILL.md"
printf 'name: nofm\ndescription: not front matter\n' > "$TS/skills/nofm/SKILL.md"
printf 'name: m1\ndescription: An MCP\ndescription: second\ncommand: x\n' > "$TS/mcp/m1.yaml"; printf 'command: y\n' > "$TS/mcp/m2.yaml"
printf -- '---\nname: helper\ndescription:\n  - first of a list\n  - second\n---\n' > "$TS/agents/helper.md"
printf '{"name": "pg", "description": "A \\"plugin\\" with a \\\\ and \\/ slash"}\n' > "$TS/plugins/pg/.claude-plugin/plugin.json"
printf 'name: team\n' > "$TS/kit.yaml"
printf -- '---\nname: s1\ndescription: the plain one\n---\n' > "$PS/skills/s1/SKILL.md"; printf '# Plain source rule\n' > "$PS/rules/p1.md"; printf 'name: plain\n' > "$PS/kit.yaml"
printf 'name: frob\ntitle: Frob\nbin: [frob]\ninstall:\n  mac: [brew frob]\n  linux: ["sh -c evil", brew frob]\n  windows: [winget Frob.Frob]\n' > "$TS/tools/frob.yaml"
printf 'name: plainv\nbin: [nothere, plainv]\ninstall:\n  linux: [pip plainv-pkg]\n  mac: [pip plainv-pkg]\n' > "$TS/tools/plainv.yaml"
printf 'name: twol\nbin: twol\ninstall:\n  linux: [scoop twol, apt twol]\n  mac: [scoop twol]\n' > "$TS/tools/twol.yaml"
printf 'name: x\n' > "$TS/tools/Bad_Name.yaml"; printf 'name: node\ninstall:\n  linux: [scoop node]\n' > "$PS/tools/node.yaml"
printf 'name: frob2\nbin: [frob]\n' > "$PS/tools/frob2.yaml"
printf 'name: here\n' > "$S0/work/withkit/kit.yaml"
printf 'sources:\n  - %s\n  - %s\n' "$P/src/team" "$P/src/plain" > "$S0/conf/machine.yaml"
# (kit files, kit used: a Claude with a sub-agent, turns and uses; Codex patches and uses; omp; a Claude only the daemon knows)
H="$S0/home"; HP="$P/home"; PT="$S0/work/pt"; PTP="$P/work/pt"; mkdir -p "$PT/sub" "$H/.claude/sessions" "$TS/plugins/pt/.claude-plugin" "$TS/plugins/pt/skills/pt-review"
printf '{"name":"pt"}\n' > "$TS/plugins/pt/.claude-plugin/plugin.json"; printf -- '---\nname: pt-review\ndescription: r\n---\nx\n' > "$TS/plugins/pt/skills/pt-review/SKILL.md"
for f in a b c d e f g old; do echo x > "$PT/$f.txt"; done
SID=0a1b2c3d-9999-4444-3333-444455556666; PD="$H/.claude/projects/$(printf '%s' "$PTP" | sed 's|[^A-Za-z0-9]|-|g')"; mkdir -p "$PD/$SID/subagents"
printf '{"pid":4242,"sessionId":"%s","cwd":"%s"}\n' "$SID" "$PTP" > "$H/.claude/sessions/4242.json"
cu() { printf '{"parentUuid":"p","isSidechain":false,"promptId":"i","type":"user","message":{"role":"user","content":%s},"uuid":"u","timestamp":"2026-11-13T%s"%s}\n' "$1" "$2" "${3:-}"; }
ca() { printf '{"parentUuid":"p","isSidechain":false,"message":{"content":[%s]},"type":"assistant","uuid":"u","timestamp":"2026-11-13T%s"}\n' "$1" "$2"; }
tu() { printf '{"type":"tool_use","id":"x","name":"%s","input":{"file_path":"%s"}}' "$1" "$2"; }
mu() { printf '{"type":"tool_use","id":"x","name":"mcp__%s","input":{}}' "$1"; }
{   ca "$(tu Read "$PTP/old.txt")" 00:30:00.000Z
    cu '"<system-reminder>\nSECRET\n</system-reminder>\n  第一個  問題\n\n請看 \"q\" 和 \\ 這個"' 01:00:00.500Z
    ca "$(tu Read "$PTP/a.txt"),$(tu Edit b.txt),{\"type\":\"tool_use\",\"id\":\"n\",\"name\":\"NotebookEdit\",\"input\":{\"notebook_path\":\"./sub/./nb.ipynb\"}}" 01:00:05.000Z
    cu '[{"tool_use_id":"x","type":"tool_result","content":[{"type":"text","text":"SECRET"}]}]' 01:00:06.000Z
    printf '{"type":"api-request","messages":[{"type":"assistant","content":[%s]}]}\n' "$(tu Write "$PTP/api.txt")"
    cu '"SECRET meta"' 01:20:00.000Z ',"isMeta":true'
    cu '"<command-name>/model</command-name>"' 01:25:00.000Z
    cu '[{"type":"text","text":"[Request interrupted by user]"}]' 01:26:00.000Z
    ca "$(tu Write c.txt)" 01:30:00.000Z
    cu '[{"type":"image","source":{"type":"base64","data":"AAAA"}},{"type":"text","text":"<hc from=\"home/t1p\">一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十</hc>"}]' 02:00:00.000+08:00
    ca "$(tu Edit "$PTP/a.txt"),$(tu Write "$PTP/gone.txt"),$(tu Read "$PTP/gone2.txt"),$(tu Write "~/x.txt")" 02:00:10.000Z
    cu '"x"' 03:00:00.000Z
    cu '"line1\u0007\n\n\tline2\b   end \u00e9\ud83d\ude00 第一第二第三第四第五第六第七第八第九第十"' 04:00:00.000Z
    cu '[{"type":"text","text":"Base directory for this skill: /h/.claude/skills/brainstorming/\n\n# B"}]' 04:00:01.000Z ',"isMeta":true'
    ca "$(mu kit-ping__ping),$(mu plugin_kit-mcp-ab12_srv__go),$(mu plugin_kit-mcp_two__go),$(tu Read d.txt)" 04:00:30.000Z
    printf 'not json at all\n\n'
} > "$PD/$SID.jsonl"
{   printf '{"isSidechain":true,"agentId":"y","type":"user","message":{"role":"user","content":"sub prompt"},"timestamp":"2026-11-13T01:10:00.000Z"}\n'
    printf '{"isSidechain":true,"message":{"content":[{"id":"s1","input":{"file_path":"%s/e.txt"},"name":"Read","type":"tool_use"}]},"type":"assistant","timestamp":"2026-11-13T01:10:00.000Z"}\n' "$PTP"
    printf '{"isSidechain":true,"agentId":"z","type":"user","message":{"role":"user","content":[{"type":"text","text":"Base directory for this skill: /h/.claude/plugins/cache/kit/pt/1.0/skills/pt-review\\n\\nx"}]},"isMeta":true,"timestamp":"2026-11-13T02:30:00.000Z"}\n'
    printf '{"isSidechain":true,"message":{"content":[%s]},"type":"assistant","timestamp":"2026-11-13T04:00:00.000Z"}\n' "$(tu Read "$PTP/f.txt")"
} > "$PD/$SID/subagents/agent-y.jsonl"
touch -d '2026-11-13 05:00' "$PD/$SID/subagents/agent-y.jsonl" 2>/dev/null || touch -t 202611130500 "$PD/$SID/subagents/agent-y.jsonl"
( cd "$PT" && git init -q && git add -A && GIT_AUTHOR_DATE="@1796700000 +0000" GIT_COMMITTER_DATE="@1796700000 +0000" git -c user.name=a -c user.email=a@a commit -qm x && git mv old.txt old2.txt && echo y >> b.txt && echo n > new.txt )
mkdir -p "$H/.codex/sessions/2026/11/13" "$PT/cx"; RO="$H/.codex/sessions/2026/11/13/rollout-2026-11-13T05-00-00-c9.jsonl"
{   printf '{"timestamp":"2026-11-13T05:00:00.000Z","type":"session_meta","payload":{"id":"c9","cwd":"%s/cx"}}\n' "$PTP"
    printf '{"timestamp":"2026-11-13T05:00:00.200Z","type":"event_msg","payload":{"type":"user_message","message":"<environment_context>SECRET</environment_context>","kind":"environment_context"}}\n'
    printf '{"timestamp":"2026-11-13T05:00:01.000Z","type":"event_msg","payload":{"type":"user_message","message":"fix it","images":[]}}\n'
    printf '{"timestamp":"2026-11-13T05:00:01.001Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","id":"m","content":[{"type":"text","text":"fix it"}]}}}\n'
    printf '{"type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"*** Begin Patch\\n*** Update File: a.txt\\n@@\\n-x\\n+SECRET\\n*** End Patch\\n","call_id":"c1"}}\n'
    printf '{"type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"{\\"command\\":[\\"apply_patch\\",\\"*** Begin Patch\\\\n*** Add File: %s/cx/new.txt\\\\n+x\\\\n*** Update File: sub/c.txt\\\\n*** Move to: sub/c2.txt\\\\n*** End Patch\\\\n\\"]}","call_id":"c2"}}\n' "$PTP"
    printf '{"type":"response_item","payload":{"type":"custom_tool_call","name":"exec","input":"cat /h/.codex/skills/pt-review/SKILL.md; wc /h/.agents/skills/foo/SKILL.md /h/skills/pt-review/SKILL.md","call_id":"c5"}}\n'
    printf '{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"FileChange","id":"e1","changes":{"%s/cx/nb.ipynb":{"type":"update","unified_diff":"\\"x\\":{\\"type\\":\\"add\\"} SECRET","move_path":null},"%s/cx/g.txt":{"type":"add","content":"SECRET"}},"status":"completed"}}}\n' "$PTP" "$PTP"
    printf '{"type":"event_msg","payload":{"type":"patch_apply_end","call_id":"c4","changes":{"%s/cx/d.txt":{"delete":{"content":"SECRET"}},"x":{"path":"%s/cx/p.txt","kind":{"type":"add"}},"y":{"move_path":"%s/cx/m.txt"}}}}\n' "$PTP" "$PTP" "$PTP"
    printf '{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"McpToolCall","id":"m1","server":"kit-ping","tool":"ping"}}}\n'
    printf '{"type":"event_msg","payload":{"type":"mcp_tool_call_end","call_id":"m2","invocation":{"server":"old-srv","tool":"t"}}}\n'
    printf '{"timestamp":"2026-11-13T05:10:00.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","id":"n","content":[{"type":"text","text":"再來\\n一個"}]}}}\n'
} > "$RO"
mkdir -p "$H/.omp/agent/sessions/z"; printf '{"type":"session","version":3,"id":"s8","cwd":"%s/om"}\n' "$PTP" > "$H/.omp/agent/sessions/z/s8.jsonl"
# (kit outdated: an author's repo here, a lock with each case; a source whose maintainers are others)
UP="$S0/up"; mkdir -p "$UP/skills/foo" "$UP/skills/bar"; echo v1 > "$UP/skills/foo/SKILL.md"; echo b1 > "$UP/skills/bar/SKILL.md"; echo MIT > "$UP/LICENSE"
gc() { GIT_AUTHOR_DATE="@1796700000 +0000" GIT_COMMITTER_DATE="@1796700000 +0000" git -C "$UP" -c user.name=a -c user.email=a@a "$@"; }   # (fixed: the same commits each run)
gc init -q; gc add -A; gc commit -qm v1; V1=$(gc rev-parse HEAD); gc tag v1tag
echo n > "$UP/notes.txt"; gc add -A; gc commit -qm notes; echo v2 >> "$UP/skills/foo/SKILL.md"; gc add -A; gc commit -qm v2; V3=$(gc rev-parse HEAD)
printf 'name: team\ncollect_sources: [file://%s/up, "file://%s/nothere/"]\n' "$P" "$P" > "$TS/kit.yaml"
{ printf '# name\turl\tpath\tref\tcommit\tlicense\tday\n'
  printf 'foo\tfile://%s/up\tskills/foo\t-\t%s\tMIT\t2026-01-01\n' "$P" "$V1"
  printf 'bar\t\tfile://%s/up\tskills/bar\t-\t%s\tMIT\t2026-01-01\n' "$P" "$V1"
  printf 'baz\tfile://%s/up.git\t./skills/bar\t-\t%s\tMIT\t2026-01-01\n' "$P" "$V3"
  printf 'tagged\tfile://%s/up\tskills/foo\tv1tag\t%s\tMIT\t2026-01-01\n' "$P" "$V1"
  printf 'whole\tfile://%s/up\t.\t-\t%s\tMIT\t2026-01-01\n' "$P" "$V1"
  printf 'gone\tfile://%s/nothere/x\tx\t-\tabc\tMIT\t2026-01-01\n' "$P"
  printf 'na\thttps://example.com/x/y\tx\t-\tabc\tMIT\t2026-01-01\n'
  printf 'evil\tfile://%s/up\tskills/foo\t-\t--output=%s/pwned-o\tMIT\t2026-01-01\n' "$P" "$P"   # (a commit git would take as an option: not asked)
  printf '\n'
  printf 'last\tfile://%s/up\tskills/foo\t-\t%s\tMIT\t2026-01-01' "$P" "$V1"; } > "$TS/third_party.lock"
printf 'name: plain\nmaintainers: [someone-else]\n' > "$PS/kit.yaml"; printf 'x\tfile://%s/up\tskills/foo\t-\t%s\n' "$P" "$V1" > "$PS/third_party.lock"
# (kit new --from: a skill folder with what kit takes and leaves; a rule, an MCP, an agent as files)
FX="$T/gfrom"; mkdir -p "$FX/sk/scripts/__pycache__" "$FX/sk/ref" "$FX/sk/.git" "$FX/plainsk" "$FX/files"
printf -- '---\nname: sk\ndescription: from a folder\n---\nRun scripts/go.sh\n' > "$FX/sk/SKILL.md"; echo r > "$FX/sk/ref/more.md"; echo s > "$FX/sk/scripts/go.sh"
echo c > "$FX/sk/scripts/__pycache__/x.pyc"; echo l > "$FX/sk/LICENSE"; echo r > "$FX/sk/README.md"; echo g > "$FX/sk/.git/HEAD"; echo d > "$FX/sk/data.json"
ln -s ref/more.md "$FX/sk/linked.md"; echo x > "$FX/sk/.DS_Store"
printf -- '---\nname: plainsk\ndescription: no scripts\n---\nx\n' > "$FX/plainsk/SKILL.md"; mkdir -p "$FX/plainsk/scripts"; echo s > "$FX/plainsk/scripts/a.sh"
printf '# A rule from a file\n' > "$FX/files/fr.md"; printf '# Another\n' > "$FX/files/fr2.md"; printf 'command: x\n' > "$FX/files/mm.yaml"; printf 'command: x\n' > "$FX/files/mm.txt"
ln -s fr.md "$FX/files/lk.md"
# (kit new mcp --config: pasted setups; a fake npm that says the newest versions)
printf '#!/bin/sh\n[ "$1" = view ] || exit 1\ncase $2 in *@^1) printf "%%s\\n" "r@1.2.0 '"'"'1.2.0'"'"'" "r@1.10.1 '"'"'1.10.1'"'"'" "r@1.10.1-rc.1 '"'"'1.10.1-rc.1'"'"'";; *@nope) ;; *) echo 9.8.7;; esac\n' > "$FB/npm"; chmod +x "$FB/npm"
MC="$T/gmcp"; mkdir -p "$MC"
printf '{"mcpServers": {"GitHub Server": {"command": "npx", "args": ["-y", "@acme/server-gh"], "env": {"GITHUB_TOKEN": "ghp_Zq7Lm2Xc9Vb4Nn8Kk3Jj6Hh1", "LOG": "info"}},\n "web": {"type": "http", "url": "https://mcp.example.com/mcp", "headers": {"Authorization": "Bearer tokVal-9f8e7d"}}}}\n' > "$MC/two.json"
printf '\xef\xbb\xbf# a comment\nclaude mcp add ranged -- npx -y rng-srv@^1\n' > "$MC/c1.txt"; printf 'claude mcp add gone -- npx -y gone-srv@nope\n' > "$MC/c2.txt"
printf '{"mcpServers": {"a": {"command": "x"}, ' > "$MC/bad.json"; printf '  \n# only\n' > "$MC/empty.txt"
printf '#!/bin/sh\nfor a; do u=$a; done\necho "$*" >> "%s/curl.log"\ncase $u in *pysrv*) echo '"'"'{"info": {"version": "3.1.4"}}'"'"';; *) exit 22;; esac\n' "$T" > "$FB/curl"; chmod +x "$FB/curl"
printf 'claude mcp add pyone -- uvx pysrv\n' > "$MC/py.txt"; printf 'claude mcp add pytwo -- uvx nopkg\n' > "$MC/py2.txt"
printf '[mcp_servers.tomly]\ncommand = "uvx"\nargs = ["tomly-srv==1.0.0"]\n' > "$MC/c4.toml"
SR="$T/gsr"; cp -R "$S0" "$SR"

# ---------- the steps: "ENV;ENV|ARGS" (CD=dir: run there, in the state; RM=f, PUT=f: a file of the state taken out, made empty) ----------
STEPS=(
"-|describe|--todo"
"-|describe|skill|s1|一個技能"
"-|describe|--todo"
"-|describe|skill|s1|  換成\t新的\r說明  "
"-|describe|rule|security|安全規則"
"-|describe|plugin|pg|外掛"
"-|describe|mcp|m1|MCP 的說明"
"-|describe|agent|helper|幫手"
"-|describe|skill|crlf|換行"
"-|describe|--todo"
"QUIET=1|describe|rule|tabby|有 tab"
"-|describe|rule|plain|沒有標題"
"-|describe|skill|nofm|x"
"-|describe|mcp|m2|x"
"-|describe|skill|nosuch|x"
"-|describe|frob|s1|x"
"-|describe|skill|s1|   "
"-|describe|skill|s1"
"-|describe"
"-|describe|--todo|x"
"PUT=src/team/rules/security.md|describe|--todo"
"BADRULE=1|describe|--todo"
"RM=conf/machine.yaml|describe|--todo"
"RM=conf/machine.yaml|describe|skill|s1|x"
"BADZH=1|describe|skill|s1|又一次"
"-|describe|--todo"
"-|new|skill|fresh"
"-|new|rule|fresh"
"-|new|mcp|fresh"
"-|new|agent|fresh"
"-|new|skill|fresh"
"-|new|skill|s1"
"-|new|rule|p1|--to|plain"
"-|new|rule|p2|--to|plain"
"-|new|rule|p3|--to|nosuch"
"-|new|rule|p4|--to|src/plain"
"-|new|rule|Bad"
"-|new|rule"
"-|new"
"-|new|rule|a|b"
"-|new|frob|a"
"-|new|rule|a|--to"
"-|new|rule|a|--from"
"-|new|rule|a|--force"
"CD=work/withkit|new|skill|local"
"RM=conf/machine.yaml|new|rule|x"
"-|new|skill|sk|--from|$FX/sk"
"-|new|skill|plainsk|--from|$FX/plainsk|--to|plain"
"-|new|skill|nosk|--from|$FX/files"
"-|new|rule|fr|--from|$FX/files/fr.md"
"-|new|rule|fr2|--from|$FX/files"
"-|new|mcp|mm|--from|$FX/files/mm.txt"
"-|new|mcp|mm|--from|$FX/files"
"-|new|agent|ag2|--from|$FX/files"
"-|new|rule|lk|--from|$FX/files/lk.md"
"-|new|rule|nf|--from|$FX/none"
"-|new|rule|url|--from|https://example.com/x.git"
"-|new|rule|em|--from|"
"-|new|mcp|x|--config|$T/none"
"-|new|mcp|--config|$MC/two.json|--look"
"-|new|mcp|github-server|--config|$MC/two.json|--look"
"-|new|mcp|github-server|--config|$MC/two.json"
"-|new|mcp|github-server|--config|$MC/two.json"
"-|new|mcp|github-server|--config|$MC/two.json|--look"
"-|new|mcp|web|--config|$MC/two.json|--to|plain"
"-|new|mcp|nope|--config|$MC/two.json|--look"
"-|new|mcp|--config|$MC/c1.txt"
"-|new|mcp|--config|$MC/c2.txt|--look"
"-|new|mcp|--config|$MC/c4.toml"
"-|new|mcp|--config|$MC/bad.json|--look"
"-|new|mcp|--config|$MC/empty.txt"
"-|new|mcp|Bad|--config|$MC/c4.toml|--look"
"-|new|mcp|x|--config|$MC/c4.toml|--to|nosuch|--look"
"-|new|rule|x|--config|$MC/c4.toml"
"KIT_PYPI_URL=http://PyPI.Test/pypi/|new|mcp|--config|$MC/py.txt|--look"
"KIT_PYPI_URL=http://pypi.test/pypi|new|mcp|--config|$MC/py2.txt|--look"
"KIT_PYPI_URL=http://pypi.test/pypi;ALLOW=1|new|mcp|--config|$MC/py.txt|--look"
"KIT_PYPI_URL=http://pypi.test/pypi;ALLOW=2|new|mcp|--config|$MC/py.txt"
"-|new|rule|x|--look"
"-|new|rule|x|--from|--look"
"-|new|mcp|--look"
"HOME=$HP|files|--pid|4242|--tool|claude|--dir|$PTP|--json"
"HOME=$HP|files|--pid|4242|--tool|claude|--dir|$PTP"
"HOME=$HP|files|--pid|4242|--tool|claude|--dir|$PTP|--git|--json"
"HOME=$HP;TAILN=7|files|--pid|4242|--tool|claude-code|--dir|$PTP|--json"
"HOME=$HP|used|--pid|4242|--tool|claude|--dir|$PTP|--json"
"HOME=$HP|used|--pid|4242|--tool|claude|--dir|$PTP"
"HOME=$HP|files|--pid|1|--tool|codex|--dir|$PTP/cx|--json"
"HOME=$HP|files|--pid|1|--tool|codex|--dir|$PTP/cx"
"HOME=$HP|used|--pid|1|--tool|codex|--dir|$PTP/cx|--json"
"HOME=$HP|files|--pid|1|--tool|codex|--dir|$PTP/sub|--git|--json"
"HOME=$HP|files|--pid|1|--tool|claude|--dir|$T|--json"
"HOME=$HP|used|--pid|1|--tool|claude|--dir|$T"
"HOME=$HP|files|--pid|1|--tool|vim|--dir|$PTP|--json"
"HOME=$HP|files|--pid|1|--tool|vim|--dir|$PTP"
"HOME=$HP|files|--json"
"HOME=$HP|files|--pid"
"HOME=$HP|files|--pid|1|--what|--json"
"HOME=$HP|used|--pid|x1"
"HOME=$HP|used|--pid|1|--git"
"HOME=$HP|files|--pid|1|--tool|omp|--dir|$PTP/om|--json"
"HOME=$HP;ROSTER=1|files|--pid|5555|--tool|claude|--json"
"KIT_RS_NOW=1796700000|outdated"
"KIT_RS_NOW=1796700000|outdated|--json"
"KIT_RS_NOW=1796700000|outdated|--json|--to|team"
"KIT_RS_NOW=1796700000|outdated|--to|plain"
"KIT_RS_NOW=1796700000|outdated|--to|plain|--json"
"KIT_RS_NOW=1796700000;QUIET=1|outdated"
"CD=work/withkit|outdated"
"RM=conf/machine.yaml;KIT_RS_NOW=1796700000|outdated|--json"
"RM=conf/machine.yaml|outdated"
"-|outdated|--to"
"-|outdated|--file|x"
"-|outdated|--bogus"
"-|outdated|--to|nosuch"
"-|outdated|--diff|foo"
"-|outdated|--diff|foo|--json"
"-|outdated|--diff|foo|--file|SKILL.md"
"-|outdated|--diff|foo|--file|SKILL.md|--json"
"-|outdated|--diff|whole"
"-|outdated|--diff|whole|--json"
"-|outdated|--diff|whole|--file|notes.txt|--json"
"-|outdated|--diff|tagged|--json"
"-|outdated|--diff|bar"
"-|outdated|--diff|last|--json"
"QUIET=1|outdated|--diff|foo"
"CD=work/withkit|outdated|--diff|foo"
"-|outdated|--diff|x|--to|plain"
"-|outdated|--diff|foo|--to|plain|--json"
"-|outdated|--diff|foo|--to|nosuch|--json"
"-|outdated|--diff|nosuch"
"RM=conf/machine.yaml|outdated|--diff|foo|--json"
"-|outdated|--diff|na|--json"
"-|outdated|--diff|evil"
"-|outdated|--diff|gone|--json"
"-|outdated|--diff|baz"
"-|outdated|--diff|foo|--file|../x|--json"
"-|outdated|--diff|foo|--file"
"-|list"
"RM=conf/machine.yaml|list"
"-|tools"
"KIT_OS=mac|tools"
"KIT_OS=windows|tools"
"RM=conf/machine.yaml|tools"
"NUL=1|tools"
"KIT_RS_NOW=1800000000|list|--json"
"KIT_RS_NOW=1800000000;GITHUB_TOKEN=tok|list|--json"
"KIT_RS_NOW=1800000000;GSRC=1|list|--json"
"KIT_RS_NOW=1800000000|list|--json|--fields|summary,items.name,items.version"
"KIT_RS_NOW=1800000000;BLK=1;SIGN=1;VERS=1|list|--json"
"KIT_RS_NOW=1800000600|list|--json|--tool|claude"
"KIT_RS_NOW=1800003000|list|--json"
"KIT_RS_NOW=1800000000;RM=conf/machine.yaml|list|--json"
"-|list|--json|--bogus"
"KIT_RS_NOW=1800000000;HERE=1|list|--json|--dir|$PTP"
"KIT_RS_NOW=1800000000|list|--json|--dir|$P/nothere|--fields|here,summary"
"HOME=$HP;KIT_RS_NOW=1800000000;CLSESS=1|list|--json|--pid|999999999|--tool|claude|--dir|$PTP"
"HOME=$HP;KIT_RS_NOW=1800000000;RUN=1|list|--json|--pid|$$|--tool|codex|--dir|$PTP/cx"
"HOME=$HP;KIT_RS_NOW=1800000000|list|--json|--pid|999999999|--tool|other|--fields|items.name,items.loaded,here"
"HOME=$HP;KIT_RS_NOW=1800000000|list|--json|--pid|999999999|--tool|pi"
"-|outdated|--diff|12"
)
# (a run started with SIGPIPE ignored: bash then says "write error: Broken pipe" where src_dirs | head stops early; kit runs with it as usual)
SIGPIPE=; ! command -v perl >/dev/null 2>&1 || SIGPIPE="perl -e \$SIG{PIPE}=q(DEFAULT);exec(@ARGV)||die"
# gsrc: (kit list --json) a third source, a git repo of its own: commits (two the same day, a message with a tab), changes not
# committed (a skill's new file, a new rule); a skill that needs programs and packages, an MCP with a package and a variable, a
# plugin with hooks, skills, commands, agents and MCP servers. Nothing of this run's paths in it: the same commits each run
gsrc() {
    local G="$P/src/gsrc"; [ -d "$G" ] && return
    mkdir -p "$G/rules" "$G/skills/gs" "$G/mcp" "$G/plugins/gp/.claude-plugin" "$G/plugins/gp/hooks" "$G/plugins/gp/skills/b" "$G/plugins/gp/skills/a" "$G/plugins/gp/commands" "$G/plugins/gp/agents"
    printf 'name: gsrc\npush: direct\nrequires:\n  gs: [plainv>=9]\n  gp: [python]\n' > "$G/kit.yaml"; printf '# G one\n' > "$G/rules/g1.md"
    printf -- '---\nname: gs\ndescription: G skill\nrequires: [git>=2.50, "frob >= 1.2", node>=16]\n---\nRun node --flag -x scripts/x.mjs, then python3 -m http.server\n' > "$G/skills/gs/SKILL.md"
    printf '{"name": "gs", "dependencies": {"left-pad": "^1.3.0"}, "engines": {"node": ">=18.2"}}\n' > "$G/skills/gs/package.json"; printf 'requests==2.31.0\n' > "$G/skills/gs/requirements.txt"
    printf 'command: npx\nargs:\n  - -y\n  - "@acme/gm@1.2.3"\nenv:\n  GM_TOKEN: ${GM_TOKEN}\nrequires: [twol>=1, Bad]\n' > "$G/mcp/gm.yaml"
    printf '{"name": "gp", "description": "G plugin"}\n' > "$G/plugins/gp/.claude-plugin/plugin.json"; printf '{"hooks": {"x": [{"command" : "node run.js"}]}}\n' > "$G/plugins/gp/hooks/h.json"
    printf '{"mcpServers": {"two": {}, "one": {}}}\n' > "$G/plugins/gp/.mcp.json"; printf 'c\n' > "$G/plugins/gp/commands/do.md"; printf 'a\n' > "$G/plugins/gp/agents/ag.md"
    for x in b a; do printf -- '---\nname: %s\ndescription: x\n---\n' $x > "$G/plugins/gp/skills/$x/SKILL.md"; done
    mkdir -p "$G/skills/pt-review"; printf -- '---\nname: pt-review\ndescription: reviews\n---\nx\n' > "$G/skills/pt-review/SKILL.md"
    gg() { GIT_AUTHOR_DATE="@1796700000 +0000" GIT_COMMITTER_DATE="@$1 +0000" git -C "$G" -c user.name=a -c user.email=a@a -c core.hooksPath=/dev/null "${@:2}"; }
    gg 1796700000 init -q; gg 1796700000 add -A; gg 1796700000 commit -qm "first one"
    echo more >> "$G/rules/g1.md"; echo more >> "$G/skills/gs/SKILL.md"; gg 1796700100 commit -qam "$(printf 'second\twith tab')"
    echo again >> "$G/skills/gs/SKILL.md"; gg 1796800000 commit -qam third
    printf 'x\n' > "$G/skills/gs/notes.md"; printf '# new one\n' > "$G/rules/new1.md"
    printf '  - %s\n' "$G" >> "$P/conf/machine.yaml"
}
# here: (kit list --json --dir) the work folder's own (.agentkit: kit's, a plugin two tools have) and what kit does not manage
# in it: rules, skills, MCP servers of each tool; one file with only kit's block
here() {
    local W="$P/work/pt"; mkdir -p "$W/.claude/rules" "$W/.claude/skills/ls1" "$W/.claude/skills/ls2" "$W/.agents/skills/as1" "$W/.omp/skills/os1" "$W/.codex"
    printf 'skill:s1\nskill:ls1\nplugin:pg\nmcp:m1\n' > "$W/.agentkit"; printf '# Here rule\nx\n' > "$W/CLAUDE.md"
    printf '<!-- agentkit:begin (managed by kit, do not edit) -->\nx\n<!-- agentkit:end -->\n\n' > "$W/AGENTS.md"; printf '# R one\n' > "$W/.claude/rules/r1.md"
    for x in .claude/skills/ls1 .claude/skills/ls2 .agents/skills/as1 .omp/skills/os1; do printf -- '---\nname: %s\ndescription: d %s\n---\n' "${x##*/}" "${x##*/}" > "$W/$x/SKILL.md"; done
    printf '# omp rules\n' > "$W/.omp/RULES.md"; printf '{"mcpServers": {"m1": {}, "m2": {}}}\n' > "$W/.mcp.json"; printf '{"mcpServers": {"o1": {}}}\n' > "$W/.claude/mcp.json"
    printf '[mcp_servers.cx1]\ncommand = "x"\n' > "$W/.codex/config.toml"
    printf 'dir:%s:plugin.claude\tpg\tx\ndir:%s:plugin.omp\tother\tx\ndir:%s:ver\tclaude:skill:s1\tffff0000 1800000000 m\n' "$W" "$W" "$W" >> "$P/conf/state.tsv"
    mkdir -p "$HOME/.claude/skills/us1" "$HOME/.agents/skills/kitone"; printf -- '---\nname: us1\ndescription: mine\n---\n' > "$HOME/.claude/skills/us1/SKILL.md"
    printf -- '---\nname: kitone\n---\n' > "$HOME/.agents/skills/kitone/SKILL.md"; printf 'skill\tkitone\th\n' >> "$P/conf/state.tsv"
}
runk() { # runk MODE I ENVS ARGS... : one step on a copy of $SR at $P (MODE b: bash alone; r: kit-rs), its out, err, code in $T/o.MODE, its state $T/s.MODE
    local m=$1 i=$2 e=$3 ev=() x cd="$T" path="$F:$FB:$PATH"; shift 3
    [ "$e" = - ] || IFS=';' read -r -a ev <<< "$e"
    rm -rf "$P"; cp -R "$SR" "$P"; case $1 in tools|list) path="$TFB:$path";; esac
    rm -rf "$P"/conf/cache/list-*   # (list --json worked out each step, both sides: cp -R's times leave a kept one good or not by chance)
    for x in ${ev[@]+"${ev[@]}"}; do case $x in
        RM=*) rm -f "$P/${x#RM=}";; PUT=*) : > "$P/${x#PUT=}";; CD=*) cd="$P/${x#CD=}";;
        BADZH=*) printf 'skill:s1\tdeadbeef0000\t舊的\r\nskill:s1\tbad\nrule:x\ty\n' > "$P/src/team/descriptions-zh.txt";;
        ALLOW=1) printf 'allowed_hosts: [other.example]\n' >> "$P/src/team/kit.yaml";; ALLOW=2) printf 'allowed_hosts: [Other.example, pypi.test]\n' >> "$P/src/team/kit.yaml";;
        ROSTER=*) mkdir -p "$P/home/.claude/daemon"; printf '{"workers":[{"pid":5555,"sessionId":"%s","cwd":"%s"}]}\n' "$SID" "$PTP" > "$P/home/.claude/daemon/roster.json";;
        BADRULE=*) printf '# caf\351\n' > "$P/src/team/rules/latin1.md";;
        NUL=*) printf 'name: nulv\nbin: [nulv]\n' > "$P/src/team/tools/nulv.yaml"; cp "$F/nulv" "$FB/nulv";;
        GSRC=*) gsrc;;
        HERE=*) here;;
        CLSESS=*) cp "$P/home/.claude/sessions/4242.json" "$P/home/.claude/sessions/999999999.json";;
        RUN=*) mkdir -p "$P/conf/run"; echo helper > "$P/conf/run/$$"; echo x > "$P/conf/run/999999"; echo y > "$P/conf/run/abc";;
        BLK=*) printf 'claude\tskill\ts1\taccount\t-\t%s\nomp\trule\trule\tfolder\t%s\t%s\ncodex\tmcp\tgone\tfolder\t%s\t%s\nclaude\t\tx\t\taccount\t-\t%s\ncodex\tskill\tlast\taccount\t-\t%s' \
                "$P/src/team/skills/s1" "$P/work" "$P/src/team/rules/security.md" "$P/work" "$P/nothere.toml" "$P/src/team" "$P/src/team" > "$P/conf/blocked.tsv";;
        SIGN=*) mkdir -p "$P/appr"; printf 'serial: 007\nskill-a abc123\n# c d\nbad one two\nfoo\tbar\r\nserial: 9\n' > "$P/appr/approved.txt"; printf 'sign\tapprovals\t%s\n' "$P/appr" >> "$P/conf/state.tsv";;
        VERS=*) printf 'ver\tcodex:skill:s1\tab 1900000000 m\nver\tcodex:skill:pt-review\tcd 1900000000 m\nver\tclaude:skill:pt-review\tef 1900000000 m\nver\tclaude:skill:s1\tabcd1234 1700000000 m\nver\tcodex:rule:security\t- 1700000001 =\nver\tomp:skill:s1\tx\nver\tclaude:agent:helper\tab 1 =\nheld\tskill:s1\t1\nseen\tskill:s1\t1\nseen\trule:security\t\nclaude_mcp\taccount\tplugin\n' >> "$P/conf/state.tsv";; esac; done
    # TAILN=N: KIT_CTX_TAIL the log's last N lines and 5 bytes (as tests/sh/files.sh), not a fixed count: the log holds $T, so a
    # fixed count cuts at another line where the temporary folder's name is longer (CI's /var/tmp/ci-tmpfs/qtmut-kit-<pid>). The same
    # count goes for the subagent's log: 7 lines hold four paths to its two, so it is read whole however long the folder
    local ee=(); for x in ${ev[@]+"${ev[@]}"}; do case $x in RM=*|PUT=*|CD=*|BADZH=*|BADRULE=*|NUL=*|ROSTER=*|ALLOW=*|GSRC=*|BLK=*|SIGN=*|VERS=*|HERE=*|CLSESS=*|RUN=*) ;;
        TAILN=*) ee+=("KIT_CTX_TAIL=$(( $(tail -n "${x#TAILN=}" "$P/home/.claude/projects/${PD##*/}/$SID.jsonl" | wc -c) + 5 ))");; *) ee+=("$x");; esac; done
    ( cd "$cd" && env -u KIT_TAB -u HC_TERMINAL_ID ${ee[@]+"${ee[@]}"} AGENTKIT_CONFIG="$P/conf" PATH="$path" \
        KIT_RS=$(case $m:$1 in b:files|b:used|b:outdated|b:list) echo off;; *) echo "$F/kit-rs";; esac) $SIGPIPE "$KIT" "$@" > "$T/o.$m" 2> "$T/e.$m"; echo $? > "$T/c.$m" )
    rm -rf "$T/s.$m"; mv "$P" "$T/s.$m"
}
GSUB+=(OUTD "$(printf '%s' "file://$P/up" | cksum | awk '{ print $1 }')" PDN "${PD##*/}")   # (PDN: Claude's folder for the work folder, named by its path)   # (outdated --diff's download, named by its URL's cksum)
gt() { gtree "$1" | grep -vE "^. ([^ ]*/)?\.git(/| |\$)|^. conf/cache/outdated/[^ /]+/|^. conf/cache/list-|^. conf/cache/used/|^. conf/run/$$( |\$)"; }   # (git's own folders, outdated --diff's download, list --json's cache (its name: the KIT_ variables, KIT_RS too), list --pid's (named by the log's path), this run's kit run marker: not kit's bytes)
side() { # side MODE I ENVS ARGS... : runk, then its out, err, exit code and what it changed (G0: the state before, gt's)
    local m=$1; runk "$@"; cat "$T/o.$m"; printf '\n@@err\n'; cat "$T/e.$m"; printf '\n@@rc %s\n@@state\n' "$(cat "$T/c.$m")"; diff <(printf '%s\n' "$G0") <(gt "$T/s.$m"); }
nd=0; i=0
for st in "${STEPS[@]}"; do
    i=$((i + 1)); IFS='|' read -r -a a <<< "$st"; e=${a[0]}; a=("${a[@]:1}")
    for x in "${!a[@]}"; do a[$x]=$(printf '%b' "${a[$x]}"); done   # (\t, \r in a step: the characters)
    G0=$(gt "$SR"); k0=$(wc -l < "$T/rs-exit"); RA=$(gold side b $i "$e" "${a[@]}")   # (bash's: gold)
    head -n "$k0" "$T/rs-exit" > "$T/rs-exit.n"; mv "$T/rs-exit.n" "$T/rs-exit"; RB=$(side r $i "$e" "${a[@]}")   # (KIT_GOLD=update's kit-rs: not counted)
    tail -n +$((k0 + 1)) "$T/rs-exit" | grep -qE "^[0-9]+ ${a[0]}( |$)" || echo "  step $i ($st): not kit-rs's"
    [ "$RA" = "$RB" ] || { nd=$((nd + 1)); echo "  step $i differs ($st): bash | kit-rs"; diff <(printf '%s\n' "$RA") <(printf '%s\n' "$RB") | head -n 20 | sed 's/^/    /'; }
    for x in ${e//;/ }; do case $x in RM=*|PUT=*) x=${x#*=}; cp -p "$SR/$x" "$T/s.r/$x";; BADRULE=*) rm "$T/s.r/src/team/rules/latin1.md";; ROSTER=*) rm -r "$T/s.r/home/.claude/daemon";; ALLOW=*) cp -p "$SR/src/team/kit.yaml" "$T/s.r/src/team/kit.yaml";; NUL=*) rm -f "$T/s.r/src/team/tools/nulv.yaml";; esac; done   # (not left for the next steps)
    rm -f "$FB/nulv"; rm -rf "$SR" "$T/s.b"; mv "$T/s.r" "$SR"
done
nb=$(awk '$1 == 3' "$T/rs-exit" | wc -l | tr -d ' ')
echo "kit-rs describe, new, tools, files, used, outdated, list: ${#STEPS[@]} steps against bash, $nd differ; kit-rs said 3 to $nb"
check "kit describe, new, tools, files, used, outdated, list: kit-rs the bytes bash leaves (out, err, exit, the state; ${#STEPS[@]} steps, $nd differ)" '[ $nd = 0 ]'
check "kit-rs did them itself (but files of omp, a Claude the daemon knows, list --json not set up, with words bash says no to, or the --pid of an omp, outdated --diff of a name awk takes for a number)" '[ "$nb" = 6 ] && [ "$(grep -cE "^[0-9]+ (describe|new|tools|files|used|outdated|list)( |$)" "$T/rs-exit")" = ${#STEPS[@]} ]'
check "kit describe by kit-rs: written for this very description, sorted, the others kept" 'grep -q "^skill:s1	[0-9a-f]\{12\}	又一次$" "$SR/src/team/descriptions-zh.txt" && grep -q "^rule:x	y$" "$SR/src/team/descriptions-zh.txt" && [ "$(LC_ALL=C sort "$SR/src/team/descriptions-zh.txt")" = "$(cat "$SR/src/team/descriptions-zh.txt")" ]'
check "kit new --from by kit-rs: a skill's .md and (named in it) scripts/, not LICENSE, README, .git, links, caches; its hash in state.tsv" '[ -f "$SR/src/team/skills/sk/ref/more.md" ] && [ -f "$SR/src/team/skills/sk/scripts/go.sh" ] && [ ! -e "$SR/src/team/skills/sk/LICENSE" ] && [ ! -e "$SR/src/team/skills/sk/linked.md" ] && [ ! -e "$SR/src/team/skills/sk/scripts/__pycache__" ] && [ ! -e "$SR/src/plain/skills/plainsk/scripts" ] && grep -q "^from	skill:sk@$P/src/team	[0-9]" "$SR/conf/state.tsv"'
check "kit new by kit-rs: the skeletons where kit.yaml is, in the first source, in --to's" '[ -f "$SR/src/team/skills/fresh/SKILL.md" ] && [ -f "$SR/src/plain/rules/p2.md" ] && [ -f "$SR/work/withkit/skills/local/SKILL.md" ] && grep -q "^description: （這個 MCP 做什麼" "$SR/src/team/mcp/fresh.yaml"'
NPY=4; [ $GOLD != read ] || NPY=2   # (bash's side read from the gold: kit-rs's two only)
check "kit new mcp --config by kit-rs, a pip package: PyPI asked at KIT_PYPI_URL (its host lower case), not when allowed_hosts leaves it out" '[ "$(grep -c "pysrv/json" "$T/curl.log")" = $NPY ] && grep -q "^-fsSL --max-time 20 http://PyPI.Test/pypi/pysrv/json$" "$T/curl.log" && grep -q "nopkg/json" "$T/curl.log"'
rm -rf "$P"; cp -R "$SR" "$P"; rm -rf "$P"/conf/cache/list-*
( cd "$T" && AGENTKIT_CONFIG="$P/conf" PATH="$F:$FB:$PATH" KIT_RS="$F/kit-rs" KIT_RS_NOW=1800000000 "$KIT" list --json >/dev/null 2>&1 )
w=$(ls "$P"/conf/cache/list-*.json.watch 2>/dev/null | head -n 1)
check "kit list --json by kit-rs: kept in conf/cache with what it read (.watch: the files' cksum, the sources and their git, PATH)" '[ -n "$w" ] && [ -s "${w%.watch}" ] && head -n 1 "$w" | grep -qE "^[0-9]+ [0-9]+$" && grep -qxF "r $P/src/gsrc/.git/HEAD" "$w" && grep -q "^0 /" "$w" && [ ! -e "${w%.watch}.lock" ]'
# kit files, kit used by kit-rs (the steps above: the same as bash): what they say
rm -rf "$P"; cp -R "$SR" "$P"
kr() { ( cd "$T" && HOME="$HP" AGENTKIT_CONFIG="$P/conf" PATH="$F:$FB:$PATH" KIT_RS="$F/kit-rs" "$KIT" "$@" 2>&1 ); }
x=$(kr files --pid 4242 --tool claude --dir "$PTP" --json); y=$(kr used --pid 4242 --tool claude --dir "$PTP" --json); z=$(kr files --pid 1 --tool codex --dir "$PTP/cx" --json)
check "kit files by kit-rs: turns newest first (a sub-agent's in the turn it ran in, one without files left out), their words cut at 30 (a low surrogate not counted)" 'printf "%s" "$x" | grep -qF "\"turns\": [{\"n\": 4, \"at\": \"2026-11-13T04:00:00Z\", \"text\": \"line1 line2 end \\u00e9\\ud83d\\ude00 第一第二第三第四第五第…\"" && printf "%s" "$x" | grep -qF "{\"n\": 2, \"at\": \"2026-11-12T18:00:00Z\", \"text\": \"hc home/t1p：一二三四五六七八九十一二三四五六七八…\""'
check "kit used by kit-rs: a plugin's skill, MCP servers (plugin_kit-mcp off)" 'printf "%s" "$y" | grep -qF "{\"name\": \"pt-review\", \"plugin\": \"pt\", \"count\": 1, \"turn\": 1}" && printf "%s" "$y" | grep -qF "{\"name\": \"srv\", \"count\": 1, \"turn\": 3}" && printf "%s" "$y" | grep -qF "{\"name\": \"two\","'
check "kit files (codex) by kit-rs: patches, FileChange items, patch_apply events" 'printf "%s" "$z" | grep -qF "$PTP/cx/m.txt" && printf "%s" "$z" | grep -qF "$PTP/cx/p.txt" && printf "%s" "$z" | grep -qF "\"path\": \"$PTP/cx/new.txt\", \"tag\": \"write\""'
w=$(kr outdated); oj=$(kr outdated --json)
check "kit outdated by kit-rs: new, changed elsewhere, a tag, gone (its .git off: allowed), not in collect_sources; the last line with no new line not read" 'printf "%s" "$w" | grep -q "^  foo：有新版本 " && printf "%s" "$w" | grep -q "^  bar：最新（原作者改的是 repo 裡別的地方" && printf "%s" "$w" | grep -q "^kit: baz：連不到 " && printf "%s" "$w" | grep -q "^  tagged：最新（" && printf "%s" "$w" | grep -q "^  whole：有新版本" && printf "%s" "$w" | grep -q "^kit: gone：連不到 " && printf "%s" "$w" | grep -qF "kit: na：example.com/x/y 已經不在 collect_sources" && ! printf "%s" "$w" | grep -q last && printf "%s" "$oj" | grep -qF "\"name\": \"na\", \"url\": \"https://example.com/x/y\", \"path\": \"x\", \"ref\": \"\", \"commit\": \"abc\", \"now\": \"\", \"state\": \"skipped\""'
check "kit outdated by kit-rs: a lock commit starting with - (git would take it as an option): not asked, said; --json: skipped" 'printf "%s" "$w" | grep -qF "kit: evil：third_party.lock 的網址或 commit 不能用" && printf "%s" "$oj" | grep -q "\"name\": \"evil\".*\"state\": \"skipped\"" && [ ! -e "$P/pwned-o" ]'
# ---------- kit new mcp --config without awk (kit-rs.exe: mcp.rs's paste, kit-rs mcp-paste) gives unix/mcp.awk's lines ----------
# made-up pastes (json: kit-rs json-awk's leaves; cmd; toml), names and pins, half of them well formed; each against awk
MA="$HERE/../unix/mcp.awk"; MP="$T/paste"; mkdir -p "$MP"; RANDOM=4242; pn=0; pd=0; py=0; px=0; pw=0
pk() { local a=("$@"); R=${a[RANDOM % ${#a[@]}]}; }   # (R: one of them; not in a $( ): RANDOM goes on here)
PJF=('"command": "npx"' '"command": "uvx"' '"command": ["npx", "-y", "x@^1"]' '"args": ["-y", "@scope/srv@^1.2", "--api-key", "AbC123xyzQwErTy12345XX"]'
    '"args": ["--from", "srv[x]==1.0", "srv"]' '"args": []' '"args": [null, 5, true, {"a": 1}]' '"env": {"API_KEY": "sk-abcdefgh12345", "bad key": "1", "B": "${X:-ghp_abcdefgh12345678}"}'
    '"headers": {"Authorization": "Bearer abc", "Cookie": "c=1", "X-Token": "zz"}' '"type": "http"' '"type": "bogus"' '"transport": "streamable-http"'
    '"url": "https://u:pw@h.io/a?token=AbC123xyzQwErTy12345&b=1#f"' '"serverUrl": "https://h/x"' '"disabled": true' '"description": "it'"'"'s \"q\" \\ x"'
    '"timeout": 5' '"x": {"a": 1}' '"env": {"N": "a\nb"}' '"description": "\u00e9\ud83d\ude00"' '"command": "C:\\bin\\NPX.CMD"' '"env": {}')
PT=(claude claude codex mcp mcp add add add-json -- -e --env FOO=bar API_KEY=sk-abcdefgh12345 -H --header '"Authorization: Bearer abc"' '"X-Api-Key: zzz"' -t --transport http sse stdio weird
    -s user --scope=project --client-id cid --client-secret --url 'https://h.io/mcp?token=AbC123xyzQwErTy12345' --bearer-token-env-var TOK npx -y '@scope/pkg@^1.2' pkg@latest uvx --from
    'srv[cli]==1.0' srv@2 node x.js "'quoted arg'" '"dq $HOME x"' '$env:PATH' '%APPDATA%' '${X:-y}' '$(rm)' 'a;b' '`x`' '\ ' my-srv My_Srv 'https://u:pw@h.io/x' --api-key
    AbC123xyzQwErTy12345XX 'C:\bin\claude.exe' /usr/bin/codex '$' '>' --weird --env=A=1 '"--header=X: y"' --transport=sse -p '--package=@a/b@1.2.3' '"unclosed' "'unclosed" '"a\"b"' 'x$' '$9')
PTL=('[mcp_servers.x]' '[mcp_servers."y z"]' 'command = "npx"' 'args = ["-y", "pkg@1.0.0", '"'x'"']' 'args = ["--api-key", "AbC123xyzQwErTy12345XX"]' 'env = { API_KEY = "sk-abcdefgh12345", B = "1" }'
    'url = "https://h/x"' 'env_vars = ["A", "B"]' 'http_headers = { Authorization = "Bearer x" }' 'env_http_headers = { X = "Y" }' 'bearer_token_env_var = "T"' 'enabled = false' 'startup_timeout_sec = 10'
    'mcp_servers.z.command = "uvx"' 'mcp_servers.z.args = ["srv==1.0"]' '[[x]]' 'a = """' 's = "unterminated' 'k = @' '[mcp_servers.x.env]' 'API_TOKEN = "ghp_abcdefgh12345678"' '# c'
    "x.y = 'lit\\n'" 'q = "\u00e9\t"' 'arr = [1, 2,' 't = { a = 1' '' '[mcp_servers.w]' "command = 'docker'" 'type = "http"' '[other]' '[mcp_servers.x' '= 1' 'url = "https://a:b@h/p"')
PKGS=('npx -y @scope/pkg@^1.2' 'npx pkg@latest --api-key AbC123xyzQwErTy12345XX' 'uvx srv@2' 'uvx --from srv[cli]==1.0 srv' 'node x.js' 'npx --package=@a/b next-bin' 'https://h.io/mcp?token=AbC123xyzQwErTy12345')
for i in $(seq 1 900); do
    good=$((RANDOM % 2)); in="$MP/in"
    case $((i % 3)) in
        0) form=json
           if [ $good = 1 ]; then
               pk npx uvx node; c=$R; pk '"-y", "pkg@^1.2", "--token", "AbC123xyzQwErTy12345XX"' '"--from", "srv==1.0", "srv"' '"@s/p@next"' '"x.js"'
               j="{\"mcpServers\": {\"x\": {\"command\": \"$c\", \"args\": [$R], \"env\": {\"API_KEY\": \"sk-abcdefgh12345\", \"B\": \"\${X:-ghp_abcdefgh12345678}\"}}}}"
           else
               sv=(); for k in 1 2; do o=""; for m in $(seq 1 $((1 + RANDOM % 5))); do pk "${PJF[@]}"; o="$o${o:+, }$R"; done; sv+=("{$o}"); done
               pk x my-srv 'My Srv' y_z; n1=$R; pk web x2; n2=$R
               case $((RANDOM % 3)) in 0) j=${sv[0]};; 1) j="{\"mcpServers\": {\"$n1\": ${sv[0]}, \"$n2\": ${sv[1]}}}";; *) j="{\"$n1\": ${sv[0]}}";; esac
           fi
           printf '%s\n' "$j" > "$MP/in.json"; "$RS" json-awk leaves "$MP/in.json" > "$in" 2>/dev/null || continue;;
        1) form=cmd; : > "$in"
           for k in $(seq 1 $((1 + RANDOM % 3))); do
               if [ $good = 1 ]; then
                   pk "${PKGS[@]}"; p1=$R; pk '-e API_KEY=sk-abcdefgh12345' '-e A=1 B=2' '-H "Authorization: Bearer abc"' '-t sse' '-s user' '--client-id cid' ''; o1=$R
                   pk "codex mcp add my-srv --env API_KEY=sk-abcdefgh12345 -- $p1" "claude mcp add My_Srv $o1 -- $p1" "claude mcp add My_Srv $o1 -- $p1"; l=$R
               else pk "claude mcp add" "codex mcp add" ""; l=$R; for m in $(seq 1 $((RANDOM % 9))); do pk "${PT[@]}"; l="$l $R"; done; fi
               pk $'\n' $' \\\n' $'^\n' $'\r\n' $'`\n'; printf '%s%s' "$l" "$R" >> "$in"
           done;;
        2) form=toml
           if [ $good = 1 ]; then
               pk npx uvx node; c=$R; pk '["-y", "pkg@^1"]' "['srv@2']" '["--api-key", "AbC123xyzQwErTy12345XX"]'; g=$R; pk "${PTL[@]}"
               printf '[mcp_servers.x]\ncommand = "%s"\nargs = %s\nenv = { API_KEY = "sk-abcdefgh12345" }\n%s\n' "$c" "$g" "$R" > "$in"
           else : > "$in"; for k in $(seq 1 $((1 + RANDOM % 8))); do pk "${PTL[@]}"; printf '%s\n' "$R" >> "$in"; done; fi;;
    esac
    pk "" "" x my-srv y-z Bad_N 9a; name=$R; pk "" "" 1.2.3; pin=$R
    a=$(LC_ALL=C awk -f "$MA" -v mode=$form -v name="$name" -v pin="$pin" "$in"; echo .); b=$("$RS" mcp-paste $form "$name" "$pin" "$in"; echo .)
    pn=$((pn + 1))
    if [ "$a" != "$b" ]; then pd=$((pd + 1)); [ $pd -gt 3 ] || { echo "  paste $form, name '$name', pin '$pin':"; sed 's/^/    /' "$in"; diff <(printf '%s\n' "$a") <(printf '%s\n' "$b") | head -n 8; }; fi
    case $a in *$'\nY\t'*) py=$((py + 1));; esac; case $a in *$'\nX\t'*) px=$((px + 1));; esac; case $a in *$'\nW\t套件'*) pw=$((pw + 1));; esac
done
check "kit-rs mcp-paste (kit new mcp --config on Windows) gives mcp.awk's lines: $pn pastes, $pd differ ($py with a yaml, $px a secret, $pw pinned)" '[ $pd = 0 ] && [ $py -ge 150 ] && [ $px -ge 100 ] && [ $pw -ge 5 ]'
finish
