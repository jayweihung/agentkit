#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291): kit init, kit add, kit rm leave the very bytes bash leaves ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. Each step from the state the one before left, through unix/kit,
# compared with what bash did there (#357: the gold): its stdout, stderr, exit code and the whole state folder (kit's own, the sources and the
# home the tools read) the same, state.tsv's times aside (when each file was written), and the kit pending questions (bash
# alone cannot ask one: kit pending is kit-rs's only). The next step goes on from the state left.
# Bash's side is kept in tests/gold/rs-addrm/ (lib.sh's gold, #357), not run: KIT_GOLD=update makes it again (unix/kit changed
# since: red); its state as gtree's sha256s, this pid as @PID@. So the next step goes on from kit-rs's (its pending taken out).
# kit-rs's exit codes logged (a fake kit-rs in front of it).
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS

# ---------- the fakes: kit-rs that logs its exit code ----------
F="$T/afake"; FB="$T/abin"; mkdir -p "$F" "$FB"; : > "$T/codes"; : > "$T/bad"
printf '#!/bin/sh\n"%s" "$@"; s=$?\n[ "$1" = --commit ] || echo "$s $1 $2" >> "%s"\nexit $s\n' "$RS" "$T/rs-exit" > "$F/kit-rs"
chmod +x "$F/kit-rs"; : > "$T/rs-exit"
# (HC=1: Herdr's hc with three agents here, a Claude in work/w1, an omp, a Codex; what it is asked to send kept in the state)
HB="$T/ahc"; mkdir -p "$HB"; cat > "$HB/hc" <<'SH'
#!/bin/sh
case "$1 $2" in
  "ls --json") echo '{"terminals": [{"address": "t1", "agent": "claude", "state": "live", "status": "idle"}, {"address": "t2", "agent": "omp", "state": "live"}, {"address": "t3", "agent": "codex", "state": "live"}, {"address": "t4", "agent": "", "state": "live"}, {"address": "h/t5", "agent": "claude", "state": "live"}]}';;
  "get t1") printf '{"pid": 999999, "foreground": {"pid": %s, "cwd": "%s/work/w1"}}\n' "$HC_FP" "$HC_P";;
  get*) echo '{"pid": 999997, "cwd": "/elsewhere"}';;
  "send --help") echo "usage: hc send [--queue] [--key K] [--ttl S]";;
  send*) echo "$*" >> "$HC_P/hc.log"; echo '{"queued":true}';;
  *) exit 1;;
esac
SH
chmod +x "$HB/hc"

# ---------- the state: two sources, a home with Claude's folder (no machine.yaml yet: kit init makes it) ----------
P="$T/astate"; S0="$T/astate0"; TS="$S0/src/team"; PS="$S0/src/plain"
mkdir -p "$TS/rules" "$TS/skills/s1" "$TS/skills/s2" "$TS/mcp" "$TS/agents" "$TS/plugins/p1/.claude-plugin" "$PS/rules" "$S0/conf" "$S0/home/.claude" "$S0/home/.codex" "$S0/home/.omp/agent" "$S0/work/w1/sub" "$S0/work/w2" "$S0/work/w3"
echo r1 > "$TS/rules/r1.md"; echo r2 > "$TS/rules/r2.md"; echo r3 > "$TS/rules/r3.md"; printf 'command: node\n' > "$TS/mcp/m2.yaml"; echo pr > "$PS/rules/pr.md"
for i in 1 2 3; do mkdir -p "$TS/skills/s$i"; printf -- '---\nname: s%s\ndescription: d%s\n---\nbody\n' $i $i > "$TS/skills/s$i/SKILL.md"; done
printf 'command: node\nargs: [m.js]\n' > "$TS/mcp/m1.yaml"; echo '{"name": "p1"}' > "$TS/plugins/p1/.claude-plugin/plugin.json"
printf -- '---\nname: ag\nrules: [r1]\nskills: [s1]\n---\nbody\n' > "$TS/agents/ag.md"
printf 'name: team\nrequired:\n  rules: [r1]\n  tools:\n    deny: [WebFetch]\nrecommended:\n  rules: [r2]\n  skills: [s1]\n' > "$TS/kit.yaml"
printf 'name: plain\nrecommended:\n  rules: [pr, r2]\n' > "$PS/kit.yaml"
mkdir -p "$S0/appr"; echo "a@b ssh-ed25519 AAAA" > "$S0/appr/as"   # (kit init --approvals: a folder for the approvals, no approved.txt yet)
echo v > "$S0/home/victim.txt"   # (no kit add NAME, no .agentkit that is a link reaches it)
SR="$T/asr"; cp -R "$S0" "$SR"

# ---------- the steps: "ENV;ENV|ARGS" (CD=dir: run there, in the state; RM=f: a file of the state taken out) ----------
STEPS=(
"-|init"
"-|init|$P/nosuch"
"-|init|https://u:tok@example.com/x.git"
"-|init|HTTPS://tok@example.com/x.git|$P/src/team"
"-|init|$P/src/team|--approvals|x"
"-|init|$P/src/team|--signers"
"-|init|--approvals|--signers|x"
"-|init|$P/src/team|--approvals|$P/appr|--signers|$P/nosuch/as"
"-|init|$P/src/team|--approvals|$P/nosuch|--signers|$P/appr/as"
"-|init|$P/src/team|--approvals|$P/appr|--signers|$P/appr/as"
"CD=src|init|team|--signers|../appr//as/|--approvals|../appr/."
"-|init|$P/src/team|$P/src/plain"
"QUIET=1|init|$P/src/plain"
"CD=src|init|team|./plain"
"-|init|$P/src/team"
"TAB=2|add|--tab|t2|plugin|p1"
"-|add"
"-|add|rule"
"-|add|bogus|x"
"-|add|rule skill|x"
"-|add|rule|nosuch"
"RM=conf/machine.yaml|add|rule|r1"
"-|add|rule|r2"
"-|add|skill|s2|--json"
"-|add|mcp|m1"
"-|add|--json|mcp|m1|--no-tell"
"-|add|rule|../r1"
"-|add|rule|r1|../../../home/victim"
"-|add|mcp|..\\..\\x|--json"
"-|add|rule||r1"
"QUIET=1|add|rule|r1|r2"
"-|add|plugin|p1"
"-|add|--dir"
"-|add|--dir|$P/work/w1|rule|r2"
"-|add|--dir|$P/work/w1|rule|r2"
"-|add|--dir|$P/work/w1|rule|r1|r2"
"-|add|--dir|$P/work/w1|plugin|p1"
"-|add|--dir|$P/work/w1/sub|skill|s2|--json"
"-|add|--dir|$P/nosuch|rule|r1"
"-|add|--dir|$P/home|rule|r1"
"-|add|--dir|$P|rule|r1"
"-|add|--dir||rule|r2|r1"
"LINK=f|add|--dir|$P/work/w3|rule|r1"
"LINK=d|add|--dir|$P/work/w3|rule|r1|--json"
"LINK=dir|add|--dir|$P/work/w3|rule|r1"
"LINK=f|rm|--dir|$P/work/w3|rule|r1"
"-|add|--tab"
"-|add|--tab|t1|rule|r1"
"TAB=1|add|--tab|t1|rule|r3"
"-|add|--tab|t1|rule|r3"
"-|add|--tab|t1|rule|r2|--json"
"-|add|--tab|t1|skill|s3"
"-|add|--tab|t1|plugin|p1"
"QUIET=1|add|--tab|t1|mcp|m2"
"-|add|--tab|t1|rule|nosuch|--json"
"-|add|--tab|t1|rule|r1|r2"
"-|add|--tab|.t1|rule|r3"
"-|add|--tab|t1|rule|a..b"
"-|add|--tab|t9|rule|r3"
"-|add|--tab||rule|r2"
"TAB=3|add|--tab|t3|rule|r3"
"TAB=4|add|--tab|t4|rule|r3"
"PLACED=1|add|--dir|$P/work/w2|rule|r1"
"HC=1|add|mcp|m2"
"HC=1|add|rule|r3"
"HC=1|add|--dir|$P/work/w1|mcp|m1|--json"
"HC=1;TELL_TIER=now|add|rule|r1"
"DEPS=1;SNAP=1|add|skill|s3"
"-|rm"
"-|rm|rule"
"-|rm|rule|r1"
"-|rm|skill|s2"
"-|remove|skill|s3|--json"
"-|rm|skill|nosuch"
"-|rm|mcp|m1"
"-|rm|mcp|m1"
"-|rm|mcp|m1|--json"
"-|rm|--dir|$P/work/w1|mcp|m1"
"-|rm|--dir|$P/work/w1|mcp|m1"
"HC=1|rm|rule|r3"
"HC=1|rm|plugin|p1|--json"
"HC=1;QUIET=1|rm|--dir|$P/work/w1|rule|r2"
"-|rm|--dir|$P/work/w1/sub|plugin|p1"
"-|rm|--dir|$P/work/w1|skill|s2"
"-|rm|--tab|t1|rule|r1"
"-|rm|--tab|t1|rule|r3"
"-|rm|--tab|t1|skill|s3|--json"
"-|rm|--tab|t1|mcp|m2"
"-|rm|--tab|t2|plugin|p1"
"QUIET=1|rm|--tab|t1|rule|r3"
"-|rm|rule skill|x"
"RM=conf/machine.yaml|rm|rule|r2"
)
# (a run started with SIGPIPE ignored: bash then says "write error: Broken pipe" where src_dirs | head stops early; kit runs with it as usual)
SIGPIPE=; ! command -v perl >/dev/null 2>&1 || SIGPIPE="perl -e \$SIG{PIPE}=q(DEFAULT);exec(@ARGV)||die"
runk() { # runk MODE ENVS ARGS... : one step on a copy of $SR at $P (MODE b: bash alone; r: kit-rs), its out, err, code in $T/o.MODE, its state $T/s.MODE
    local m=$1 e=$2 ev=() x cd="$T" path="$F:$FB:$PATH"; shift 2
    [ "$e" = - ] || IFS=';' read -r -a ev <<< "$e"
    rm -rf "$P"; cp -R "$SR" "$P"
    for x in ${ev[@]+"${ev[@]}"}; do case $x in RM=*) rm -f "$P/${x#RM=}";; CD=*) cd="$P/${x#CD=}";; HC=*) path="$HB:$path";; DEPS=*) mkdir -p "$P/conf/mcp-deps/m1";;
        PLACED=*) printf 'agent:ag\nrule:r2\n' > "$P/work/w2/.agentkit"; echo "$P/work/w2" >> "$P/conf/dirs";;
        TAB=1) mkdir -p "$P/conf/tabs/t1"; printf 'tool\tclaude\ndir\t%s\n' "$P/work/w1" > "$P/conf/tabs/t1/tab.tsv";;   # (a tab kit open made: left for the next steps)
        TAB=2) mkdir -p "$P/conf/tabs/t2"; printf 'tool\tcodex\ndir\t%s\nitem\trule\tr2\tagent\n' "$P/work/w2" > "$P/conf/tabs/t2/tab.tsv";;
        TAB=3) mkdir -p "$P/conf/tabs/t3"; printf 'tool\tclaude\ndir\twork\n' > "$P/conf/tabs/t3/tab.tsv";;   # (a folder not a whole path: tab.tsv written wrong)
        TAB=5) mkdir -p "$P/conf/tabs/t5"; printf 'tool\tclaude\n' > "$P/conf/tabs/t5/tab.tsv";;   # (no folder kept)
        TAB=4) ln -s "$P/conf/tabs/t1" "$P/conf/tabs/t4";;
        LINK=f) ln -s "$P/home/victim.txt" "$P/work/w3/.agentkit";; LINK=d) ln -s "$P/home/made.txt" "$P/work/w3/.agentkit";; LINK=dir) mkdir "$P/work/w3/.agentkit";; esac; done
    local ee=(); for x in ${ev[@]+"${ev[@]}"}; do case $x in RM=*|CD=*|HC=*|PLACED=*|DEPS=*|SNAP=*|LINK=*|TAB=*) ;; *) ee+=("$x");; esac; done
    ( cd "$cd" && env -u KIT_TAB -u HC_TERMINAL_ID ${ee[@]+"${ee[@]}"} HC_P="$P" HC_FP=$$ HOME="$P/home" AGENTKIT_CONFIG="$P/conf" AGENTKIT_SOURCES="$P/kitsrc" PATH="$path" \
        KIT_RS="$F/kit-rs" $SIGPIPE "$KIT" "$@" > "$T/o.$m" 2> "$T/e.$m"; echo $? > "$T/c.$m" )
    case " ${ev[*]-} " in *" LINK="*) rm -rf "$P/work/w3/.agentkit";; esac   # (what the step put in .agentkit's place: not left for the next)
    # (state.tsv's times: when each file was written)
    [ ! -f "$P/conf/state.tsv" ] || { awk -F'\t' -v OFS='\t' '($1 == "ver" || $1 ~ /^dir:.*:ver$/) { split($3, a, " "); $3 = a[1] " T " a[3] } 1' "$P/conf/state.tsv" > "$T/st" && cat "$T/st" > "$P/conf/state.tsv"; }
    rm -rf "$T/s.$m"; mv "$P" "$T/s.$m"
}
# side M ENVS ARGS... : runk, then its out, err, code and state (gtree: each file's sha256; the kit pending questions left out)
side() { local x; runk "$@"; for x in o e c; do echo "== $x"; cat "$T/$x.$1"; done; echo "== state"; gtree "$T/s.$1" | grep -Ev '^[a-z] (.*/)?pending(/| |$)'; }
nd=0; i=0; GSUB+=(PID "$$")   # (HC_FP: this pid, in what hc was asked and relaunch.tsv)
for st in "${STEPS[@]}"; do
    i=$((i + 1)); IFS='|' read -r -a a <<< "$st"; e=${a[0]}; a=("${a[@]:1}")
    k0=$(wc -l < "$T/rs-exit"); yr=$(side r "$e" "${a[@]}"); echo "$(cat "$T/c.r") $st" >> "$T/codes"
    k1=$(wc -l < "$T/rs-exit"); yb=$(gold @step side b "$e" "${a[@]}")   # (bash's: gold, #357)
    head -n "$k1" "$T/rs-exit" > "$T/rs-exit.n"; mv "$T/rs-exit.n" "$T/rs-exit"   # (KIT_GOLD=update's kit-rs: not counted)
    [ "$st" != "TAB=3|add|--tab|t3|rule|r3" ] || yb=$yr   # (a tab's folder not a whole path: kit-rs's own words, checked below; bash's cd read it from where kit ran)
    ! grep -q '"code": "bad_name"' "$T/o.r" || echo "$st" >> "$T/bad"
    tail -n +$((k0 + 1)) "$T/rs-exit" | grep -qE "^[0-9]+ ${a[0]}( |$)" || echo "  step $i ($st): not kit-rs's"
    [ "$yb" = "$yr" ] || { nd=$((nd + 1)); echo "  step $i differs ($st): bash | kit-rs"; diff <(printf '%s\n' "$yb") <(printf '%s\n' "$yr") | head -n 16 | sed 's/^/    /'; }
    # (the next step goes on from kit-rs's state, the same as bash's but for its kit pending questions: those taken out)
    find "$T/s.r" -name pending -prune -exec rm -rf {} +
    for x in ${e//;/ }; do case $x in TAB=3|TAB=4) rm -rf "$T/s.r/conf/tabs/t${x#TAB=}";; RM=*) x=${x#*=}; [ ! -e "$SR/$x" ] || cp -p "$SR/$x" "$T/s.r/$x";; DEPS=*) rm -r "$T/s.r/conf/mcp-deps";; PLACED=*) rm -rf "$T/s.r/work/w2"; mkdir "$T/s.r/work/w2"; cp -p "$SR/conf/dirs" "$T/s.r/conf/dirs";; esac; done   # (not left for the next steps)
    rm -rf "$SR"; mv "$T/s.r" "$SR"
    case ";$e;" in *";SNAP=1;"*) cp -R "$SR" "$T/snap";; esac   # (what kit add left, for the checks below)
done
n3=$(awk '($1 == 3 || $1 == 4) && $2 ~ /^(init|add|rm|remove)$/' "$T/rs-exit" | wc -l | tr -d ' ')
echo "kit-rs init, add, rm: ${#STEPS[@]} steps against bash, $nd differ; kit-rs said 3 or 4 to $n3: $(awk '($1 == 3 || $1 == 4) && $2 ~ /^(init|add|rm|remove)$/ { printf "%s%s %s %s", (n++ ? ", " : ""), $1, $2, $3 }' "$T/rs-exit")"
check "kit init, add, rm: kit-rs the bytes bash leaves (out, err, exit, the state and the home; ${#STEPS[@]} steps, $nd differ)" '[ $nd = 0 ]'
check "kit-rs did them itself (--approvals not a folder, kit place's folder, a kind with a blank too), none of kit sync's parts crashed" '[ "$n3" = 0 ] && ! grep -q "^4 " "$T/rs-exit" && [ "$(grep -cE "^[0-9]+ (init|add|rm|remove)( |$)" "$T/rs-exit")" = ${#STEPS[@]} ]'
# kit add --tab, the tab's folder not kept or not a whole path: kit-rs's own (not bash's, whose cd "" or cd work read the folder
# kit runs in), the values written here
: > "$T/rs-exit"; runk r "TAB=5" add --tab t5 rule r3
check "kit add --tab, no folder kept for the tab: kit-rs adds it (only the account below it)" '[ "$(cat "$T/c.r")" = 0 ] && grep -q "rule:r3 加到分頁 t5" "$T/o.r" && [ -f "$T/s.r/conf/tabs/t5/rules/r3.md" ] && grep -q "^item	rule	r3	tab$" "$T/s.r/conf/tabs/t5/tab.tsv"'
runk r "TAB=5" add --tab t5 rule r1
check "kit add --tab, no folder kept, the account has it: said so, exit 1" '[ "$(cat "$T/c.r")" = 1 ] && grep -q "整個帳號已經有 rule:r1" "$T/e.r"'
runk r "TAB=3" add --tab t3 rule r3 --json
check "kit add --tab, the tab's folder not a whole path: said, exit 1, nothing written" '[ "$(cat "$T/c.r")" = 1 ] && grep -q "分頁 t3 記的資料夾不是完整路徑：work" "$T/e.r" && grep -q "\"code\": \"error\"" "$T/o.r" && [ ! -e "$T/s.r/conf/tabs/t3/rules" ] && [ "$(cat "$T/s.r/conf/tabs/t3/tab.tsv")" = "$(printf "tool\tclaude\ndir\twork")" ]'
check "kit add --tab, a tab's folder not kept or not a whole path: never 3" '! grep -qE "^3 " "$T/rs-exit"'
check "kit init by kit-rs: the source, its rule in CLAUDE.md, all seen" 'grep -q "^  - $P/src/team$" "$SR/conf/machine.yaml" && grep -q "r1.md" "$SR/home/.claude/CLAUDE.md" && grep -q "^seen	agent:ag	1$" "$SR/conf/state.tsv"'
check "kit add by kit-rs: the account's (machine.yaml), a folder's (.agentkit, the list of folders)" 'grep -q "^added: \[rule:r2, skill:s1, skill:s2, mcp:m1, rule:r1, plugin:p1, mcp:m2, rule:r3, skill:s3\]$" "$T/snap/conf/machine.yaml" && [ "$(grep -v "^#" "$T/snap/work/w1/.agentkit" | paste -sd " " -)" = "rule:r2 plugin:p1 skill:s2 mcp:m1" ] && [ "$(cat "$T/snap/conf/dirs")" = "$P/work/w1" ] || { cat "$T/snap/conf/machine.yaml" "$T/snap/work/w1/.agentkit" "$T/snap/conf/dirs"; false; }'
check "kit add by kit-rs: the open agents told (hc send), relaunch.tsv" 'grep -q "^send --json --queue --key reload t2 /reload-plugins$" "$T/snap/hc.log" && grep -q "^send --json --queue --key reload:kit 剛把規則 r3 加到整個帳號" "$T/snap/hc.log" && grep -q "^t1	claude	MCP	$$$" "$T/snap/conf/relaunch.tsv"'
check "kit rm by kit-rs: the account's (machine.yaml's removed), the folder's (its .agentkit and the list gone, nothing left)" 'grep -q "^removed: \[skill:s2, skill:s3, mcp:m1, rule:r3, plugin:p1\]" "$SR/conf/machine.yaml" && [ ! -e "$SR/work/w1/.agentkit" ] && [ ! -e "$SR/conf/dirs" ] || { cat "$SR/conf/machine.yaml"; false; }'
check "kit rm by kit-rs: the open agents told what is gone" 'grep -q "^send --json --queue --key reload:kit 剛從整個帳號拿掉規則 r3：之後不用再照它做 t1 " "$SR/hc.log"'
check "kit add rule|mcp NAME that reaches out of kit's store (/ \\ .. or empty): refused (bad_name, kit-rs's own), the file there not taken out" '[ "$(cat "$SR/home/victim.txt")" = v ] && [ "$(grep -cE "^1 -[|]add[|](rule|mcp)[|](.*[.][.]|[|])" "$T/codes")" = 4 ] && grep -q "^-|add|mcp|" "$T/bad" || { cat "$T/codes" "$T/bad"; false; }'
check "kit add --tab by kit-rs: the tab's copies and item lines (claude, codex), taken out by kit rm --tab" '[ -f "$T/snap/conf/tabs/t1/rules/r3.md" ] && [ -f "$T/snap/conf/tabs/t1/.claude/skills/s3/SKILL.md" ] && [ -f "$T/snap/conf/tabs/t1/mcp/m2.yaml" ] && grep -q "^item	rule	r3	tab$" "$T/snap/conf/tabs/t1/tab.tsv" && [ ! -e "$SR/conf/tabs/t1/rules/r3.md" ] && [ ! -e "$SR/conf/tabs/t2/plugins/p1" ] && ! grep -q "^item	rule	r3" "$SR/conf/tabs/t1/tab.tsv" && grep -q "^item	rule	r2	agent$" "$SR/conf/tabs/t2/tab.tsv"'
check "kit add|rm --dir, .agentkit a link (to a file, to none) or a folder: refused, nothing written through it" '[ "$(cat "$SR/home/victim.txt")" = v ] && [ ! -e "$SR/home/made.txt" ] && [ "$(grep -c "^1 LINK=" "$T/codes")" = 4 ]'
finish
