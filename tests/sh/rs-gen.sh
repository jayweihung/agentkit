#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291): kit describe, kit new, kit tools leave the very bytes bash leaves ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. Each step twice from the same state, through unix/kit: bash alone (KIT_RS=off)
# and with kit-rs (handed over first): their stdout, stderr, exit code and the whole state folder (kit's own and the sources in
# it) the same. The next step goes on from bash's state. kit-rs's exit codes logged (a fake kit-rs in front of it).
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
chmod +x "$F/kit-rs" "$F/nulv" "$FB"/*; : > "$T/rs-exit"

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
"-|new|skill|x|--from|$T"
"-|new|mcp|x|--config|$T/none"
"-|new|mcp|--look"
"-|tools"
"KIT_OS=mac|tools"
"KIT_OS=windows|tools"
"RM=conf/machine.yaml|tools"
"NUL=1|tools"
)
runk() { # runk MODE I ENVS ARGS... : one step on a copy of $SR at $P (MODE b: bash alone; r: kit-rs), its out, err, code in $T/o.MODE, its state $T/s.MODE
    local m=$1 i=$2 e=$3 ev=() x cd="$T" path="$F:$FB:$PATH"; shift 3
    [ "$e" = - ] || IFS=';' read -r -a ev <<< "$e"
    rm -rf "$P"; cp -R "$SR" "$P"
    for x in ${ev[@]+"${ev[@]}"}; do case $x in
        RM=*) rm -f "$P/${x#RM=}";; PUT=*) : > "$P/${x#PUT=}";; CD=*) cd="$P/${x#CD=}";;
        BADZH=*) printf 'skill:s1\tdeadbeef0000\t舊的\r\nskill:s1\tbad\nrule:x\ty\n' > "$P/src/team/descriptions-zh.txt";;
        BADRULE=*) printf '# caf\351\n' > "$P/src/team/rules/latin1.md";;
        NUL=*) printf 'name: nulv\nbin: [nulv]\n' > "$P/src/team/tools/nulv.yaml"; cp "$F/nulv" "$FB/nulv";; esac; done
    local ee=(); for x in ${ev[@]+"${ev[@]}"}; do case $x in RM=*|PUT=*|CD=*|BADZH=*|BADRULE=*|NUL=*) ;; *) ee+=("$x");; esac; done
    ( cd "$cd" && env -u KIT_TAB -u HC_TERMINAL_ID ${ee[@]+"${ee[@]}"} AGENTKIT_CONFIG="$P/conf" PATH="$path" \
        KIT_RS=$( [ $m = b ] && echo off || echo "$F/kit-rs") "$KIT" "$@" > "$T/o.$m" 2> "$T/e.$m"; echo $? > "$T/c.$m" )
    rm -rf "$T/s.$m"; mv "$P" "$T/s.$m"
}
nd=0; i=0
for st in "${STEPS[@]}"; do
    i=$((i + 1)); IFS='|' read -r -a a <<< "$st"; e=${a[0]}; a=("${a[@]:1}")
    for x in "${!a[@]}"; do a[$x]=$(printf '%b' "${a[$x]}"); done   # (\t, \r in a step: the characters)
    runk b $i "$e" "${a[@]}"; k0=$(wc -l < "$T/rs-exit"); runk r $i "$e" "${a[@]}"
    tail -n +$((k0 + 1)) "$T/rs-exit" | grep -qE "^[0-9]+ ${a[0]}( |$)" || echo "  step $i ($st): not kit-rs's"
    if ! cmp -s "$T/o.b" "$T/o.r" || ! cmp -s "$T/e.b" "$T/e.r" || ! cmp -s "$T/c.b" "$T/c.r" || ! diff -r "$T/s.b" "$T/s.r" >/dev/null; then
        nd=$((nd + 1)); echo "  step $i differs ($st):"
        for x in o e c; do cmp -s "$T/$x.b" "$T/$x.r" || { echo "    $x: bash | kit-rs"; diff "$T/$x.b" "$T/$x.r" | head -n 8 | sed 's/^/      /'; }; done
        diff -r "$T/s.b" "$T/s.r" | head -n 10 | sed 's/^/    /'
    fi
    for x in ${e//;/ }; do case $x in RM=*|PUT=*) x=${x#*=}; cp -p "$SR/$x" "$T/s.b/$x";; BADRULE=*) rm "$T/s.b/src/team/rules/latin1.md";; esac; done   # (not left for the next steps)
    rm -f "$FB/nulv"; rm -rf "$SR"; mv "$T/s.b" "$SR"
done
nb=$(awk '$1 == 3' "$T/rs-exit" | wc -l | tr -d ' ')
echo "kit-rs describe, new, tools: ${#STEPS[@]} steps against bash, $nd differ; kit-rs said 3 to $nb"
check "kit describe, kit new, kit tools: kit-rs the bytes bash leaves (out, err, exit, the state; ${#STEPS[@]} steps, $nd differ)" '[ $nd = 0 ]'
check "kit-rs did them itself (but machine.yaml empty, a rule bash greps its way, --from, --config, --look, a --version with NUL)" '[ "$nb" = 5 ] && [ "$(grep -cE "^[0-9]+ (describe|new|tools)( |$)" "$T/rs-exit")" = ${#STEPS[@]} ]'
check "kit describe by kit-rs: written for this very description, sorted, the others kept" 'grep -q "^skill:s1	[0-9a-f]\{12\}	又一次$" "$SR/src/team/descriptions-zh.txt" && grep -q "^rule:x	y$" "$SR/src/team/descriptions-zh.txt" && [ "$(LC_ALL=C sort "$SR/src/team/descriptions-zh.txt")" = "$(cat "$SR/src/team/descriptions-zh.txt")" ]'
check "kit new by kit-rs: the skeletons where kit.yaml is, in the first source, in --to's" '[ -f "$SR/src/team/skills/fresh/SKILL.md" ] && [ -f "$SR/src/plain/rules/p2.md" ] && [ -f "$SR/work/withkit/skills/local/SKILL.md" ] && grep -q "^description: （這個 MCP 做什麼" "$SR/src/team/mcp/fresh.yaml"'
finish
