#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
cd "$T"
# ---------- kit open --tab, kit add|rm --tab, kit tab: each terminal its own rules, skills, MCP, plugins (kit 0.17.0, kit api 1.22) ----------
# A program that shows terminals starts each through kit open with the terminal's id: the tab has its own copy of what
# its agent had (--agent) and what was added to it (kit add --tab); what the account or the folder already has is left
# out. unix/kit, then kit.ps1: the same files and JSON.
pj() { python3 -Ic "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }
run() { # run TAG COMMAND
    local tag=$1 k=$2
    S="$T/src-$tag"; H="$T/home-$tag"; W="$T/work-$tag"; FB="$T/fake-$tag"
    mkdir -p "$S/skills/ta" "$S/skills/tb" "$S/skills/tc" "$S/rules" "$S/mcp" "$S/agents" "$S/plugins/pa/.claude-plugin" "$H/.codex" "$W" "$FB"
    for n in ta tb tc; do printf -- '---\nname: %s\ndescription: skill %s\n---\n%s body\n' "$n" "$n" "$n" > "$S/skills/$n/SKILL.md"; done
    echo "Rule RA." > "$S/rules/ra.md"
    printf 'command: echo\nargs:\n  - ma\n' > "$S/mcp/ma.yaml"
    printf '{"name": "pa", "description": "p"}\n' > "$S/plugins/pa/.claude-plugin/plugin.json"
    printf -- '---\nname: hello\ndescription: h\nrules: [ra]\nskills: [ta]\nmcp: [ma]\ntools:\n  only: [Read]\n---\nYou are hello.\n' > "$S/agents/hello.md"
    printf '#!/bin/sh\nprintf "%%s|%%s|%%s\\n" "$KIT_TAB" "$$" "$*" > "%s/args"\n' "$FB" > "$FB/claude"; chmod +x "$FB/claude"
    (
    export HOME="$H"; TB="$H/.config/agentkit/tabs"
    $k init "$S" >/dev/null 2>&1; $k add skill tb >/dev/null 2>&1; $k add --dir "$W" skill tc >/dev/null 2>&1
    cd "$W"
    out=$(KIT_DRY_RUN=1 $k open claude --agent hello --tab t1 2>&1)
    check "$tag: open --agent --tab: the tab gets the agent's skill, rule, MCP; Claude reads them from it, memory in it" '[ -f "$TB/t1/.claude/skills/ta/SKILL.md" ] && grep -qx "Rule RA." "$TB/t1/rules/ra.md" && [ -f "$TB/t1/mcp/ma.yaml" ] && [ -f "$TB/t1/agent.md" ] && echo "$out" | grep -qx -- --add-dir && echo "$out" | grep -qxF "$TB/t1" && grep -q "Rule RA." "$TB/t1/run/prompt.md" && grep -q "You are hello." "$TB/t1/run/prompt.md" && echo "$out" | grep -qF "autoMemoryDirectory" && echo "$out" | grep -qF "$TB/t1/memory" && echo "$out" | grep -qx Read && grep -q "\"ma\"" "$TB/t1/run/mcp.json"'
    check "$tag: tab.tsv: the agent, the tool, the folder, what came from the agent" 'grep -qx "agent	hello" "$TB/t1/tab.tsv" && grep -qx "tool	claude" "$TB/t1/tab.tsv" && grep -q "^dir	" "$TB/t1/tab.tsv" && grep -qx "item	skill	ta	agent" "$TB/t1/tab.tsv" && grep -qx "item	mcp	ma	agent" "$TB/t1/tab.tsv"'
    a1=$($k add --tab t1 skill tb 2>&1); r1=$?; a2=$($k add --tab t1 skill tc 2>&1); r2=$?
    check "$tag: add --tab: not what the account has, nor the folder" '[ $r1 -ne 0 ] && echo "$a1" | grep -q "整個帳號已經有" && [ $r2 -ne 0 ] && echo "$a2" | grep -q "已經有 skill:tc" && ! grep -q "item	skill	tb" "$TB/t1/tab.tsv"'
    a3=$($k add --tab t1 plugin pa 2>&1)
    out=$(KIT_DRY_RUN=1 $k open claude --tab t1 2>&1)
    check "$tag: add --tab plugin: the tab's copy, --plugin-dir; said it needs a restart" '[ -f "$TB/t1/plugins/pa/.claude-plugin/plugin.json" ] && grep -qx "item	plugin	pa	tab" "$TB/t1/tab.tsv" && echo "$out" | grep -qx -- --plugin-dir && echo "$out" | grep -qxF "$TB/t1/plugins/pa" && echo "$a3" | grep -q "重開"'
    $k tab show t1 --json > "$T/$tag-show.json" 2>/dev/null
    check "$tag: tab show --json: the tab's (from, restart), the folder's, the account's" 'pj "$T/$tag-show.json" "
i={(x[\"kind\"],x[\"name\"]):x for x in d[\"items\"]}
assert d[\"tab\"]==\"t1\" and d[\"tool\"]==\"claude\" and d[\"agent\"]==\"hello\" and d[\"live\"] is False
assert i[(\"skill\",\"ta\")][\"from\"]==\"agent\" and i[(\"skill\",\"ta\")][\"restart\"] is False and i[(\"plugin\",\"pa\")][\"from\"]==\"tab\" and i[(\"plugin\",\"pa\")][\"restart\"] is True
assert d[\"folder\"][\"items\"]==[{\"kind\":\"skill\",\"name\":\"tc\"}] and {\"kind\":\"skill\",\"name\":\"tb\"} in d[\"account\"]"'
    $k add skill ta >/dev/null 2>&1; KIT_DRY_RUN=1 $k open claude --tab t1 >/dev/null 2>&1; $k tab show t1 --json > "$T/$tag-show2.json" 2>/dev/null
    check "$tag: the account gets the tab's skill too: the tab leaves its copy out (hidden/), says so" '[ ! -e "$TB/t1/.claude/skills/ta" ] && [ -f "$TB/t1/hidden/ta/SKILL.md" ] && pj "$T/$tag-show2.json" "assert [x[\"below\"] for x in d[\"items\"] if x[\"name\"]==\"ta\"]==[\"account\"]"'
    $k rm skill ta >/dev/null 2>&1; KIT_DRY_RUN=1 $k open claude --tab t1 >/dev/null 2>&1
    check "$tag: ... and takes it back when the account no longer has it" '[ -f "$TB/t1/.claude/skills/ta/SKILL.md" ] && [ ! -e "$TB/t1/hidden/ta" ]'
    $k rm --tab t1 plugin pa >/dev/null 2>&1
    check "$tag: rm --tab: the copy and the line go" '[ ! -e "$TB/t1/plugins/pa" ] && ! grep -q "item	plugin	pa" "$TB/t1/tab.tsv"'
    out=$(MYTAB=t2 KIT_DRY_RUN=1 $k open codex --tab-env MYTAB 2>&1)
    $k add --tab t2 skill ta >/dev/null 2>&1; out=$(MYTAB=t2 KIT_DRY_RUN=1 $k open codex --tab-env MYTAB -- resume x1 2>&1)
    check "$tag: a plain tab (--tab-env): starts empty; Codex gets its skill listed, the tool's own arguments after" 'grep -qx "agent	" "$TB/t2/tab.tsv" && grep -qx "item	skill	ta	tab" "$TB/t2/tab.tsv" && grep -qF "$TB/t2/.claude/skills/ta/SKILL.md" "$TB/t2/run/prompt.md" && echo "$out" | grep -q "^developer_instructions=" && [ "$(echo "$out" | grep -v "^tab=" | tail -2 | paste -sd " " -)" = "resume x1" ]'
    out=$(KIT_DRY_RUN=1 $k open omp --agent hello --tab t3 2>&1)
    check "$tag: omp: its skills folder is the tab's, the agent's tools" 'grep -qF "$TB/t3/.claude/skills" "$TB/t3/run/omp.yml" && echo "$out" | grep -qx -- --append-system-prompt && echo "$out" | grep -qx read'
    $k tab list --json > "$T/$tag-list.json" 2>/dev/null
    check "$tag: tab list --json: every tab, its agent, not running" 'pj "$T/$tag-list.json" "t={x[\"tab\"]:x for x in d[\"tabs\"]}; assert sorted(t)==[\"t1\",\"t2\",\"t3\"] and t[\"t1\"][\"agent\"]==\"hello\" and t[\"t2\"][\"agent\"] is None and t[\"t3\"][\"tool\"]==\"omp\" and not t[\"t1\"][\"live\"]"'
    PATH="$FB:$PATH" $k open claude --tab t9 -- --resume x2 >/dev/null 2>&1
    check "$tag: open runs the tool with KIT_TAB, the tab's arguments, its own last" 'IFS="|" read -r kt kp ka < "$FB/args" && [ "$kt" = t9 ] && case "$ka" in *"--add-dir $TB/t9 "*"--resume x2") true;; *) false;; esac'
    [ "$tag" = ps ] || check "$tag: the tool is kit's own process (exec): the tab's pid is the tool's" '[ "$(awk -F"\t" "\$1 == \"pid\" { print \$2 }" "$TB/t9/tab.tsv")" = "$(cut -d"|" -f2 "$FB/args")" ]'
    b1=$($k open claude --tab ../x 2>&1); r1=$?; b2=$($k open vim --tab t1 2>&1); r2=$?; b3=$($k add --tab nope skill ta 2>&1); r3=$?
    check "$tag: refused: a tab id with / or .., another tool, a tab that is not there" '[ $r1 -ne 0 ] && [ $r2 -ne 0 ] && [ $r3 -ne 0 ] && echo "$b3" | grep -q "沒有分頁 nope" && [ ! -e "$H/.config/agentkit/x" ]'
    $k tab rm t2 >/dev/null 2>&1; $k tab keep t1 >/dev/null 2>&1
    check "$tag: tab rm: that one; tab keep: the others not running go" '[ ! -e "$TB/t2" ] && [ ! -e "$TB/t3" ] && [ ! -e "$TB/t9" ] && [ -f "$TB/t1/tab.tsv" ]'
    # an agent with plugins (kit 0.19.0): kit open --tab and kit run bring them; agents --json, kit agent, kit check know the key
    printf -- '---\nname: pl\ndescription: p\nplugins: [pa]\n---\nYou are pl.\n' > "$S/agents/pl.md"
    out=$(KIT_DRY_RUN=1 $k open claude --agent pl --tab t4 2>&1)
    check "$tag: open --agent --tab: the agent's plugin, the tab's copy, --plugin-dir" '[ -f "$TB/t4/plugins/pa/.claude-plugin/plugin.json" ] && grep -qx "item	plugin	pa	agent" "$TB/t4/tab.tsv" && echo "$out" | grep -qx -- --plugin-dir && echo "$out" | grep -qxF "$TB/t4/plugins/pa"'
    out=$(KIT_DRY_RUN=1 $k run pl 2>&1)
    check "$tag: kit run: the agent's plugin from its source, --plugin-dir" 'echo "$out" | grep -qx -- --plugin-dir && echo "$out" | grep -qxF "$S/plugins/pa"'
    $k agents --json > "$T/$tag-agents.json" 2>/dev/null
    check "$tag: agents --json: the agent's plugins, the plugins there are" 'pj "$T/$tag-agents.json" "a={x[\"name\"]:x for x in d[\"agents\"]}; assert a[\"pl\"][\"plugins\"]==[\"pa\"] and a[\"hello\"][\"plugins\"]==[] and d[\"available\"][\"plugin\"]==[\"pa\"]"'
    $k agent pl rm plugin pa >/dev/null 2>&1; g1=$(grep "^plugins:" "$S/agents/pl.md"); $k agent pl add plugin pa >/dev/null 2>&1; g2=$(grep "^plugins:" "$S/agents/pl.md")
    b1=$($k agent pl add plugin nope 2>&1); r1=$?
    check "$tag: kit agent add|rm plugin: the plugins list; only a plugin a source has" '[ "$g1" = "plugins: []" ] && [ "$g2" = "plugins: [pa]" ] && [ $r1 -ne 0 ] && echo "$b1" | grep -q "找不到 plugin:nope"'
    printf -- '---\nname: pl\ndescription: p\nplugins: [nope]\n---\nYou are pl.\n' > "$S/agents/pl.md"
    b1=$($k check "$S" 2>&1)
    check "$tag: kit check: an agent's plugin no source has" 'echo "$b1" | grep -q "agents/pl.md: 找不到 plugin:nope"'
    rm -f "$S/agents/pl.md"; $k tab rm t4 >/dev/null 2>&1
    # kit tab bind (kit 0.21.0, kit api 1.26): a tab is an agent from now on; Claude's memory is the agent's, the tab's joins it
    mkdir -p "$TB/t1/memory" "$H/.config/agentkit/memory/hello"; echo tab > "$TB/t1/memory/a.md"; echo tab > "$TB/t1/memory/b.md"; echo agent > "$H/.config/agentkit/memory/hello/b.md"
    o1=$($k tab bind hello --tab t1 2>&1); r1=$?; o2=$($k tab bind nope --tab t1 2>&1); r2=$?; o3=$(unset HC_TERMINAL_ID KIT_TAB; $k tab bind hello 2>&1); r3=$?
    out=$(KIT_DRY_RUN=1 $k open claude --tab t1 2>&1); $k tab show t1 --json > "$T/$tag-bind.json" 2>/dev/null
    check "$tag: tab bind: the agent in tab.tsv and show --json (no role); its memory the agent's, the tab's added (the agent's own kept)" '[ $r1 -eq 0 ] && grep -qx "agent	hello" "$TB/t1/tab.tsv" && pj "$T/$tag-bind.json" "assert d[\"agent\"]==\"hello\" and \"role\" not in d" && echo "$out" | grep -qF "$H/.config/agentkit/memory/hello" && grep -qx tab "$H/.config/agentkit/memory/hello/a.md" && grep -qx agent "$H/.config/agentkit/memory/hello/b.md" && [ -f "$TB/t1/memory/a.md" ]'
    check "$tag: tab bind: refused for an agent kit does not have, or no tab known" '[ $r2 -ne 0 ] && echo "$o2" | grep -q "找不到 agent nope" && [ $r3 -ne 0 ] && echo "$o3" | grep -q "不知道是哪一格"'
    # kit tab resume (kit 0.32.7, kit api 1.54): only its shell left: the tab's Claude conversation typed back into it (a fake hc)
    HD="$T/hc-$tag"; mkdir -p "$HD"; printf '{"foreground":{"name":"zsh"}}\n' > "$HD/fg"; : > "$HD/log"
    printf '#!/bin/sh\ncase "$1" in get) [ ! -f "%s/gone" ] || exit 3; cat "%s/fg";; send) printf "%%s\\n" "$*" >> "%s/log"; printf "%%s" "${HC_TERMINAL_ID:-}" >> "%s/from";; esac\n' "$HD" "$HD" "$HD" "$HD" > "$HD/hc"; chmod +x "$HD/hc"
    KIT_DRY_RUN=1 $k open claude --tab t7 >/dev/null 2>&1; KIT_DRY_RUN=1 $k open codex --tab t8 >/dev/null 2>&1
    o1=$(PATH="$HD:$PATH" $k tab resume t7 --json 2>/dev/null)
    printf 'session\tabc-1\n' >> "$TB/t7/tab.tsv"; printf 'session\tx1\n' >> "$TB/t8/tab.tsv"
    o2=$(PATH="$HD:$PATH" HC_TERMINAL_ID=t99 $k tab resume t7 --json 2>/dev/null); r2=$?; l2=$(cat "$HD/log")
    printf '{"foreground":{"name":"claude"}}\n' > "$HD/fg"; o3=$(PATH="$HD:$PATH" $k tab resume t7 --json 2>/dev/null)
    : > "$HD/gone"; o4=$(PATH="$HD:$PATH" $k tab resume t7 --json 2>/dev/null); rm -f "$HD/gone"
    o5=$(PATH="$HD:$PATH" $k tab resume t8 --json 2>/dev/null); o6=$(PATH="$HD:$PATH" $k tab resume m1/t7 2>&1); r6=$?
    check "$tag: tab resume: only a shell left: cd <the folder it last ran in> && kit open claude --tab-env HC_TERMINAL_ID -- --resume <its session> typed there (hc send --force, sent as no tab even from one: hc would wrap it in <hc from=…>; #223: not wherever the shell is); the JSON" '[ $r2 -eq 0 ] && [ ! -s "$HD/from" ] && [ "$l2" = "send --force t7 cd '"'"'$(sed -n "s/^dir	//p" "$TB/t7/tab.tsv")'"'"' && kit open claude --tab-env HC_TERMINAL_ID -- --resume abc-1" ] && printf "%s" "$o2" | pj /dev/stdin "assert d[\"tab\"]==\"t7\" and d[\"tool\"]==\"claude\" and d[\"session\"]==\"abc-1\" and d[\"typed\"].startswith(\"cd \") and d[\"typed\"].endswith(\" && kit open claude --tab-env HC_TERMINAL_ID -- --resume abc-1\")"'
    check "$tag: tab resume refused, nothing typed: no session, not Claude (no_session); its agent runs (live); Herdr has no such tab (not_found); another machine's tab (usage)" 'printf "%s" "$o1" | pj /dev/stdin "assert d[\"error\"][\"code\"]==\"no_session\"" && printf "%s" "$o5" | pj /dev/stdin "assert d[\"error\"][\"code\"]==\"no_session\"" && printf "%s" "$o3" | pj /dev/stdin "assert d[\"error\"][\"code\"]==\"live\"" && printf "%s" "$o4" | pj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\"" && [ $r6 -ne 0 ] && echo "$o6" | grep -q "hc exec --on m1" && [ "$(cat "$HD/log")" = "$l2" ]'
    printf '{"argv":["/bin/zsh","-lic","x","/bin/zsh","kit","open","claude","--tab-env","HC_TERMINAL_ID","--","--resume","from-argv-1"],"foreground":{"name":"zsh","argv":["/bin/zsh","-li"]}}\n' > "$HD/fg"
    KIT_DRY_RUN=1 $k open claude --tab t9 >/dev/null 2>&1; : > "$HD/log"; o7=$(PATH="$HD:$PATH" $k tab resume t9 --json 2>/dev/null); l7=$(cat "$HD/log")
    check "$tag: tab resume, no session kept (kit 0.32.14): the --resume <id> the tab was started with (hc get --json argv) typed there" 'echo "$l7" | grep -q " && kit open claude --tab-env HC_TERMINAL_ID -- --resume from-argv-1$" && printf "%s" "$o7" | pj /dev/stdin "assert d[\"session\"]==\"from-argv-1\""'
    sed -i.bak "s|^dir	.*|dir	$HOME|" "$TB/t9/tab.tsv"; : > "$HD/log"; PATH="$HD:$PATH" $k tab resume t9 >/dev/null 2>&1; l8=$(cat "$HD/log")
    check "$tag: tab resume: the folder kit kept is the home folder (or gone): no cd, typed as before" '[ "$l8" = "send --force t9 kit open claude --tab-env HC_TERMINAL_ID -- --resume from-argv-1" ]'
    $k tab rm t7 t8 t9 >/dev/null 2>&1
    # kit agent NAME delete (kit 0.21.0): the file out of its source; git rm when git has it
    printf -- '---\nname: gone\ndescription: g\n---\nx\n' > "$S/agents/gone.md"; printf -- '---\nname: kept\ndescription: k\n---\nx\n' > "$S/agents/kept.md"
    o1=$($k agent gone delete 2>&1); r1=$?; o2=$($k agent nope delete 2>&1); r2=$?; o3=$($k agent ../hello delete 2>&1); r3=$?
    git -C "$S" init -q && git -C "$S" add agents/kept.md && git -C "$S" -c user.email=t@t -c user.name=t commit -qm k
    o4=$($k agent kept delete 2>&1); r4=$?
    check "$tag: agent delete: an untracked file goes; git rm when tracked; refused for none or a bad name" '[ $r1 -eq 0 ] && [ ! -e "$S/agents/gone.md" ] && [ $r2 -ne 0 ] && echo "$o2" | grep -q "找不到 agent nope" && [ $r3 -ne 0 ] && [ -f "$S/agents/hello.md" ] && [ $r4 -eq 0 ] && [ ! -e "$S/agents/kept.md" ] && git -C "$S" status --porcelain | grep -q "^D  agents/kept.md" && echo "$o4" | grep -q "kit push"'
    echo "$pass $fail" > "$T/sub"
    )
    read pass fail < "$T/sub"
}
run sh kit
[ -z "$PWSH" ] || run ps kps
finish
