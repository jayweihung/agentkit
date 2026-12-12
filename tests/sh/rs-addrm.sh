#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291): kit init leaves the very bytes bash leaves ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. Each step twice from the same state, through unix/kit: bash alone (KIT_RS=off)
# and with kit-rs (handed over first): their stdout, stderr, exit code and the whole state folder (kit's own, the sources and the
# home the tools read) the same, state.tsv's times aside (when each file was written). The next step goes on from bash's state.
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
F="$T/afake"; FB="$T/abin"; mkdir -p "$F" "$FB"
printf '#!/bin/sh\n"%s" "$@"; s=$?\n[ "$1" = --commit ] || echo "$s $1 $2" >> "%s"\nexit $s\n' "$RS" "$T/rs-exit" > "$F/kit-rs"
chmod +x "$F/kit-rs"; : > "$T/rs-exit"

# ---------- the state: two sources, a home with Claude's folder (no machine.yaml yet: kit init makes it) ----------
P="$T/astate"; S0="$T/astate0"; TS="$S0/src/team"; PS="$S0/src/plain"
mkdir -p "$TS/rules" "$TS/skills/s1" "$TS/skills/s2" "$TS/mcp" "$TS/agents" "$TS/plugins/p1/.claude-plugin" "$PS/rules" "$S0/conf" "$S0/home/.claude" "$S0/work/w1"
echo r1 > "$TS/rules/r1.md"; echo r2 > "$TS/rules/r2.md"; echo pr > "$PS/rules/pr.md"
for i in 1 2; do printf -- '---\nname: s%s\ndescription: d%s\n---\nbody\n' $i $i > "$TS/skills/s$i/SKILL.md"; done
printf 'command: node\nargs: [m.js]\n' > "$TS/mcp/m1.yaml"; echo '{"name": "p1"}' > "$TS/plugins/p1/.claude-plugin/plugin.json"
printf -- '---\nname: ag\nrules: [r1]\nskills: [s1]\n---\nbody\n' > "$TS/agents/ag.md"
printf 'name: team\nrequired:\n  rules: [r1]\n  tools:\n    deny: [WebFetch]\nrecommended:\n  rules: [r2]\n  skills: [s1]\n' > "$TS/kit.yaml"
printf 'name: plain\nrecommended:\n  rules: [pr, r2]\n' > "$PS/kit.yaml"
SR="$T/asr"; cp -R "$S0" "$SR"

# ---------- the steps: "ENV;ENV|ARGS" (CD=dir: run there, in the state; RM=f: a file of the state taken out) ----------
STEPS=(
"-|init"
"-|init|$P/nosuch"
"-|init|https://u:tok@example.com/x.git"
"-|init|HTTPS://tok@example.com/x.git|$P/src/team"
"-|init|$P/src/team|--approvals|x"
"-|init|-"
"CDPATH=/tmp|init|$P/src/team"
"-|init|$P/src/team|$P/src/plain"
"QUIET=1|init|$P/src/plain"
"CD=src|init|team|./plain"
"-|init|$P/src/team"
)
# (a run started with SIGPIPE ignored: bash then says "write error: Broken pipe" where src_dirs | head stops early; kit runs with it as usual)
SIGPIPE=; ! command -v perl >/dev/null 2>&1 || SIGPIPE="perl -e \$SIG{PIPE}=q(DEFAULT);exec(@ARGV)||die"
runk() { # runk MODE ENVS ARGS... : one step on a copy of $SR at $P (MODE b: bash alone; r: kit-rs), its out, err, code in $T/o.MODE, its state $T/s.MODE
    local m=$1 e=$2 ev=() x cd="$T" path="$F:$FB:$PATH"; shift 2
    [ "$e" = - ] || IFS=';' read -r -a ev <<< "$e"
    rm -rf "$P"; cp -R "$SR" "$P"
    for x in ${ev[@]+"${ev[@]}"}; do case $x in RM=*) rm -f "$P/${x#RM=}";; CD=*) cd="$P/${x#CD=}";; esac; done
    local ee=(); for x in ${ev[@]+"${ev[@]}"}; do case $x in RM=*|CD=*) ;; *) ee+=("$x");; esac; done
    ( cd "$cd" && env -u KIT_TAB -u HC_TERMINAL_ID ${ee[@]+"${ee[@]}"} HOME="$P/home" AGENTKIT_CONFIG="$P/conf" AGENTKIT_SOURCES="$P/kitsrc" PATH="$path" \
        KIT_RS=$( [ $m = b ] && echo off || echo "$F/kit-rs") $SIGPIPE "$KIT" "$@" > "$T/o.$m" 2> "$T/e.$m"; echo $? > "$T/c.$m" )
    # (state.tsv's times: when each file was written)
    [ ! -f "$P/conf/state.tsv" ] || { awk -F'\t' -v OFS='\t' '($1 == "ver" || $1 ~ /^dir:.*:ver$/) { split($3, a, " "); $3 = a[1] " T " a[3] } 1' "$P/conf/state.tsv" > "$T/st" && cat "$T/st" > "$P/conf/state.tsv"; }
    rm -rf "$T/s.$m"; mv "$P" "$T/s.$m"
}
nd=0; i=0
for st in "${STEPS[@]}"; do
    i=$((i + 1)); IFS='|' read -r -a a <<< "$st"; e=${a[0]}; a=("${a[@]:1}")
    runk b "$e" "${a[@]}"; k0=$(wc -l < "$T/rs-exit"); runk r "$e" "${a[@]}"
    tail -n +$((k0 + 1)) "$T/rs-exit" | grep -qE "^[0-9]+ ${a[0]}( |$)" || echo "  step $i ($st): not kit-rs's"
    if ! cmp -s "$T/o.b" "$T/o.r" || ! cmp -s "$T/e.b" "$T/e.r" || ! cmp -s "$T/c.b" "$T/c.r" || ! diff -r "$T/s.b" "$T/s.r" >/dev/null; then
        nd=$((nd + 1)); echo "  step $i differs ($st):"
        for x in o e c; do cmp -s "$T/$x.b" "$T/$x.r" || { echo "    $x: bash | kit-rs"; diff "$T/$x.b" "$T/$x.r" | head -n 8 | sed 's/^/      /'; }; done
        diff -r "$T/s.b" "$T/s.r" | head -n 10 | sed 's/^/    /'
    fi
    for x in ${e//;/ }; do case $x in RM=*) x=${x#*=}; [ ! -e "$SR/$x" ] || cp -p "$SR/$x" "$T/s.b/$x";; esac; done   # (not left for the next steps)
    rm -rf "$SR"; mv "$T/s.b" "$SR"
done
n3=$(awk '$1 == 3 || $1 == 4' "$T/rs-exit" | wc -l | tr -d ' ')
echo "kit-rs init: ${#STEPS[@]} steps against bash, $nd differ; kit-rs said 3 or 4 to $n3"
check "kit init: kit-rs the bytes bash leaves (out, err, exit, the state and the home; ${#STEPS[@]} steps, $nd differ)" '[ $nd = 0 ]'
check "kit-rs did them itself (but --approvals, a source -, CDPATH: bash's)" '[ "$n3" = 3 ] && [ "$(grep -cE "^[0-9]+ init( |$)" "$T/rs-exit")" = ${#STEPS[@]} ]'
check "kit init by kit-rs: what the source recommends added, its rule in CLAUDE.md, all seen" 'grep -q "^added: \[rule:r2, skill:s1\]$" "$SR/conf/machine.yaml" && grep -q "r1.md" "$SR/home/.claude/CLAUDE.md" && grep -q "^seen	agent:ag	1$" "$SR/conf/state.tsv"'
finish
