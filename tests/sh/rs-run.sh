#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291): kit run, kit open leave the very bytes bash leaves ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. Each step from the state the one before left, through unix/kit,
# which execs kit-rs, compared with what bash did there (#357: the gold): stdout, stderr, exit code, the whole state (kit's own, the sources, the home the tools
# read, TMPDIR's kit-run folders) and what the tool got (fake claude, codex, omp first on PATH: their arguments, environment,
# the files and folders the arguments name) the same. Pids, kit-run.XXXXXX, the tab's made and state.tsv's times aside.
# bash's side is gold (lib.sh): on Linux read from tests/gold/rs-run/Linux.txt, bash not run (KIT_GOLD=update makes it
# again); each step's kit is run with only the environment set here (env -i), so what the tool got is the same on every
# machine. The next step goes on from bash's state (gold read: kit-rs's, the same when nothing differs). kit-rs's
# inputs it does not take: its KIT_RS_LOG.
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS
LOG0=${KIT_RS_LOG:-}; unset KIT_RS_LOG
command -v perl >/dev/null 2>&1 || { echo "kit-rs run, open: no perl here: skipped"; finish; exit; }

# ---------- the fake tools: what they got, pids and kit-run.XXXXXX made the same ----------
FB="$T/rbin"; mkdir -p "$FB"
cat > "$FB/claude" <<'SH'
#!/bin/sh
[ "$*" = --version ] && { echo "9.9.9 (fake)"; exit 0; }   # (kit sync asks it, kit-rs's and bash's not alike)
{ echo "== ${0##*/} $#"
  for a in "$@"; do printf 'arg: %s\n' "$a"; done
  case " $* " in *" --append-system-prompt"*|*" developer_instructions="*)   # (kit sync's own calls, --version, plugin …: their arguments only)
      env | LC_ALL=C sort | grep -v -e '^KIT_RS=' -e '^KIT_RS_LOG=';; esac
  for a in "$@"; do
      if [ -f "$a" ]; then echo "-- file $a"; cat "$a"; echo "--"
      elif [ -d "$a" ]; then echo "-- dir $a"; ( cd "$a" && find . | LC_ALL=C sort | while IFS= read -r f; do printf '%s %s\n' "$(ls -ld "$f" | cut -c1-10)" "$f"; done ); fi
  done
  echo "-- run/"; ls "$AGENTKIT_CONFIG/run" 2>/dev/null
  for d in "$TMPDIR"/kit-run.*; do [ -f "$d/.kit-pid" ] && echo "kit-pid $(cat "$d/.kit-pid")"; done | perl -pe "s/\\b$PPID\\b/PPID/g" | LC_ALL=C sort
} | perl -pe "s/\\b$PPID\\b/PPID/g; s/\\b$$\\b/PID/g; s/kit-run\\.[A-Za-z0-9]{6}/kit-run.X/g" >> "$TOOL_LOG"
exit ${FAKE_RC:-0}
SH
chmod +x "$FB/claude"; cp "$FB/claude" "$FB/codex"; cp "$FB/claude" "$FB/omp"
NOC="$T/rbin2"; mkdir -p "$NOC"; cp "$FB/codex" "$FB/omp" "$NOC/"

# ---------- the state: a source, kit init'ed by bash at P, a rule for the account, a skill for work/w1 ----------
P="$T/rstate"; SR="$T/rsr"; TS="$P/src/team"
mkdir -p "$TS/rules" "$TS/skills/s1/__pycache__" "$TS/skills/s2" "$TS/mcp" "$TS/agents" "$TS/plugins/p1/.claude-plugin" "$P/conf" "$P/home/.claude" "$P/home/.codex" "$P/home/.omp/agent" "$P/work/w1" "$P/tmp/kit-run.dead1" "$P/tmp/kit-run.live1" "$P/tmp/real1" "$P/elsewhere"
echo "# r1" > "$TS/rules/r1.md"; echo "# r2" > "$TS/rules/r2.md"
printf -- '---\nname: s1\ndescription: "first skill"\n---\nbody\n' > "$TS/skills/s1/SKILL.md"; echo 'print(1)' > "$TS/skills/s1/run.py"; : > "$TS/skills/s1/__pycache__/x.pyc"; : > "$TS/skills/s1/a.pyc"; chmod g+w "$TS/skills/s1/run.py"
printf -- '---\nname: s2\ndescription: second\n---\n' > "$TS/skills/s2/SKILL.md"
printf 'command: node\nargs: [srv.js, "~/x"]\nenv:\n  TOKEN: ${TOKEN}\n  MODE: "a${B}c"\n' > "$TS/mcp/m1.yaml"
printf 'type: http\nurl: https://e.example/mcp\nheaders:\n  Authorization: "Bearer ${T}"\n  X-Lit: v\n' > "$TS/mcp/m2.yaml"; printf 'type: sse\nurl: https://e.example/s\n' > "$TS/mcp/m3.yaml"
echo '{"name": "p1"}' > "$TS/plugins/p1/.claude-plugin/plugin.json"
printf -- '---\nname: ag\ndescription: test agent\nrules: [r1, r2]\nskills: [s1, s2, nosuch]\nmcp: [m1, m2, m3, nom]\nplugins: [p1, nop]\ntools:\n  only: [Read, Bash, Grep]\n  deny: [WebFetch, "Bash(rm:*)", mcp__m1__drop, Foo(y)]\n---\nYou are ag. "quoted" \\ back\r\n\nlast\n' > "$TS/agents/ag.md"
printf -- '---\nname: plain\ndescription: nothing\n---\nplain body' > "$TS/agents/plain.md"
printf -- '---\nname: badhdr\nskills: [s1\n---\nx\n' > "$TS/agents/badhdr.md"
printf -- '---\nname: evil\nrules: [r1]\nskills: [s1, ../../elsewhere]\n---\nx\n' > "$TS/agents/evil.md"
printf -- '---\nname: glob\nskills: ["s*"]\n---\nx\n' > "$TS/agents/glob.md"
printf 'name: team\n' > "$TS/kit.yaml"
echo 999999 > "$P/tmp/kit-run.dead1/.kit-pid"; echo $$ > "$P/tmp/kit-run.live1/.kit-pid"; echo 999999 > "$P/tmp/real1/.kit-pid"; ln -s real1 "$P/tmp/kit-run.link1"
benv() { env -u KIT_TAB -u HC_TERMINAL_ID HOME="$P/home" AGENTKIT_CONFIG="$P/conf" AGENTKIT_SOURCES="$P/kitsrc" TMPDIR="$P/tmp" PATH="$FB:$PATH" KIT_RS="$RS" "$@"; }
( cd "$P" && benv "$KIT" init "$TS" && benv "$KIT" add rule r2 && benv "$KIT" add --dir "$P/work/w1" skill s2 ) > "$T/init.out" 2>&1 || { cat "$T/init.out"; echo "FAIL: the state for kit run, open"; fail=$((fail + 1)); finish; exit; }
mkdir -p "$P/conf/tabs/tb" "$P/elsewhere/tl"; printf 'agent\t\nmade\t1\nitem\trule\tr1\ttab\nitem\tskill\t../../../elsewhere\ttab\n' > "$P/conf/tabs/tb/tab.tsv"
printf 'agent\t\nmade\t1\n' > "$P/elsewhere/tl/tab.tsv"; : > "$P/tool.log"
rm -f "$P"/tmp/kit-codex.??????*; mv "$P" "$SR"   # (as norm below)

# ---------- the steps: "ENV;ENV|ARGS" (DRY=1: KIT_DRY_RUN; RC=n: the tool ends n; CD=dir: run there; RM=f: a file out;
# LINK=1: tabs/tl a link; LOCK=1: another kit's sync.lock; NOC=1: no claude on PATH) ----------
STEPS=(
"-|run"
"RM=conf/machine.yaml|run|ag"
"-|run|ag|--tool"
"-|run|ag|--tool|vim"
"-|run|../agents/ag"
"-|run|nosuch"
"DRY=1|run|ag"
"DRY=1|run|ag|--tool|codex|--foo"
"DRY=1|run|ag|--tool|omp"
"-|run|ag|--x|y"
"RC=3|run|ag|--tool|codex"
"-|run|ag|--tool|omp"
"-|run|plain"
"-|run|badhdr"
"-|run|evil"
"-|run|glob"
"KIT_LOCKED=1|run|plain|--tool|codex"
"-|open"
"-|open|vim"
"-|open|claude|--agent"
"-|open|claude|--tab|.x"
"-|open|claude|--tab|$(printf 'a%.0s' $(seq 65))"
"-|open|claude|--tab-env|1X"
"-|open|claude|--tab-env|NOPE_UNSET"
"-|open|claude|--agent|../a"
"-|open|claude"
"DRY=1|open|codex|--agent|ag|--|-x"
"-|open|claude|--tab|t1|--agent|ag|--|--resume|z"
"TABID=t1|open|claude|--tab-env|TABID"
"-|open|codex|--tab|t1"
"-|open|omp|--tab|t2|--agent|ag"
"CD=work/w1|open|claude|--tab|t3|--agent|ag"
"-|open|claude|--tab|t4|--agent|nosuch"
"LINK=1|open|claude|--tab|tl"
"DRY=1|open|omp|--tab|t5|--agent|ag"
"-|open|claude|--tab|t6|--agent|evil"
"-|open|claude|--tab|tb"
"NOC=1|open|claude|--tab|t7"
"LOCK=1|open|codex"
)
# (a run started with SIGPIPE ignored: bash then says "write error: Broken pipe"; kit runs with it as usual)
# (env -i: kit's own KIT_* of tests/lib.sh, a PATH of the system's; this pid in the state as @PID@)
# (named: not KIT_GOLD, KIT_TEST_KEEP, KIT_TEST_SIGINT, KIT_RS_BUILT, which differ from run to run and the tool logs its env;
# KIT_RS_AS_BASH as tests/run.sh sets it here)
KENV=(KIT_RS_AS_BASH=1); for x in KIT_TAB_PARENTS KIT_TRANSCRIPT_CHECK KIT_PROC_TOP KIT_PUSH_AUTO KIT_PS_RS; do [ -z "${!x+1}" ] || KENV+=("$x=${!x}"); done
SYSP="$T/stubhc:/usr/local/bin:/usr/bin:/bin"; GSUB+=(PID "$$"); U0=$(id -un)
SIGPIPE="perl -e \$SIG{PIPE}=q(DEFAULT);exec(@ARGV)||die"
norm() { # norm DIR : pids, kit-run.XXXXXX, times made the same, kit-codex.XXXXXX left out
    local d=$1 f
    for f in "$d"/conf/tabs/*/tab.tsv; do [ -f "$f" ] && [ ! -L "${f%/tab.tsv}" ] && perl -pi -e 's/^pid\t\d+$/pid\tPID/; s/^made\t\d+$/made\tT/' "$f"; done
    for f in "$d"/conf/run/*; do case ${f##*/} in PID.*) ;; *) [ -e "$f" ] && mv -f "$f" "$d/conf/run/PID.$(cat "$f")";; esac; done
    rm -f "$d"/tmp/kit-codex.??????*   # (bash's talk with codex app-server cut short (a SIGPIPE when the fake ends first) leaves these, by chance)
    for f in "$d"/tmp/kit-run.??????; do [ -e "$f" ] || continue; if [ -e "$d/tmp/kit-run.X" ]; then rm -rf "$f"; else mv "$f" "$d/tmp/kit-run.X"; fi; done
    [ ! -f "$d/conf/state.tsv" ] || { awk -F'\t' -v OFS='\t' '($1 == "ver" || $1 ~ /^dir:.*:ver$/) { split($3, a, " "); $3 = a[1] " T " a[3] } 1' "$d/conf/state.tsv" > "$T/st" && cat "$T/st" > "$d/conf/state.tsv"; }
    return 0
}
runk() { # runk MODE ENVS ARGS... : one step on a copy of $SR at $P (b: bash alone; r: kit-rs), its out, err, code in $T/o.MODE, its state $T/s.MODE
    local m=$1 e=$2 ev=() x cd="$P" path="$FB:$SYSP" ee=(); shift 2
    [ "$e" = - ] || IFS=';' read -r -a ev <<< "$e"
    rm -rf "$P"; cp -Rp "$SR" "$P"
    for x in ${ev[@]+"${ev[@]}"}; do case $x in
        RM=*) rm -f "$P/${x#RM=}";; CD=*) cd="$P/${x#CD=}";; DRY=*) ee+=(KIT_DRY_RUN=1);; RC=*) ee+=(FAKE_RC=${x#RC=});; NOC=*) path="$NOC:$SYSP";;
        LINK=*) ln -s ../../elsewhere/tl "$P/conf/tabs/tl";; LOCK=*) mkdir -p "$P/conf/sync.lock";;
        *) ee+=("$x");; esac; done
    : > "$T/fall"
    ( cd "$cd" && env -i ${KENV[@]+"${KENV[@]}"} ${ee[@]+"${ee[@]}"} LANG=C.UTF-8 USER="$U0" LOGNAME="$U0" HOME="$P/home" AGENTKIT_CONFIG="$P/conf" AGENTKIT_SOURCES="$P/kitsrc" TMPDIR="$P/tmp" TOOL_LOG="$P/tool.log" PATH="$path" \
        KIT_RS_LOG="$T/fall" KIT_RS="$RS" $SIGPIPE "$KIT" "$@" > "$T/o.$m" 2> "$T/e.$m" < /dev/null; echo $? > "$T/c.$m" )
    for x in o e; do perl -pi -e 's/kit-run\.[A-Za-z0-9]{6}/kit-run.X/g' "$T/$x.$m"; done
    norm "$P"; rm -rf "$T/s.$m"; mv "$P" "$T/s.$m"
    [ $m = b ] || cat "$T/fall" >> "$T/fall.all"
    [ $m = b ] || [ ! -s "$T/fall" ] || nf=$((nf + 1))
}
rpack() { local x; for x in o e c; do printf '@@ %s\n' "$x"; cat "$T/$x.$1"; printf '\n'; done; printf '@@ s\n'; gtree "$T/s.$1" | grep -Ev '^[a-z] (.*/)?pending(/| |$)'; }   # (a step as one text; kit pending's questions, with their time in them, left out)
bstep() { runk b "$@"; rpack b; }
nd=0; nf=0; i=0; : > "$T/fall.all"
for st in "${STEPS[@]}"; do
    i=$((i + 1)); IFS='|' read -r -a a <<< "$st"; e=${a[0]}; a=("${a[@]:1}")
    rm -rf "$T/s.b"; gold @step bstep "$e" "${a[@]}" > "$T/g.b"; runk r "$e" "${a[@]}"; rpack r > "$T/g.r"
    if ! cmp -s "$T/g.b" "$T/g.r"; then
        nd=$((nd + 1)); echo "  step $i differs ($st): bash | kit-rs"; diff "$T/g.b" "$T/g.r" | head -n 20 | sed 's/^/    /'
    fi
    m=r; [ ! -d "$T/s.b" ] || m=b   # (bash's state when bash ran)
    cp "$T/o.$m" "$T/o.$i"; cp "$T/e.$m" "$T/e.$i"; cp "$T/c.$m" "$T/c.$i"
    for x in ${e//;/ }; do case $x in RM=*) x=${x#*=}; [ ! -e "$SR/$x" ] || cp -p "$SR/$x" "$T/s.$m/$x";; LINK=*) rm -f "$T/s.$m/conf/tabs/tl";; LOCK=*) rmdir "$T/s.$m/conf/sync.lock";; esac; done   # (not left for the next steps)
    rm -rf "$SR"; mv "$T/s.$m" "$SR"; rm -rf "$T/s.b" "$T/s.r"
done
[ -z "$LOG0" ] || cat "$T/fall.all" >> "$LOG0"
echo "kit-rs run, open: ${#STEPS[@]} steps against bash's ($GOLD), $nd differ; not taken: $nf ($(cut -f1 "$T/fall.all" | sort | uniq -c | awk '{ printf "%s%s %s", (n++ ? ", " : ""), $2, $1 }'))"
check "kit run, open: kit-rs the bytes bash leaves (out, err, exit, the state, what the tool got; ${#STEPS[@]} steps, $nd differ)" '[ $nd = 0 ]'
check "kit-rs did them itself (a name with a wildcard, --tab-env of an unset variable, no claude on PATH too)" '[ "$nf" = 0 ] && [ "$("$RS" --commit)" = "$REV" ]'
check "kit run by kit-rs: Claude got the agent's prompt, rules, skills (no Python caches, not group-writable), MCP, plugins, limits; the folder gone after" 'grep -q "^arg: --append-system-prompt-file$" "$SR/tool.log" && grep -q "^You are ag" "$SR/tool.log" && grep -q "^-rw-r--r-- \./\.claude/skills/s1/run\.py$" "$SR/tool.log" && ! grep -q "x.pyc\|a.pyc" "$SR/tool.log" && grep -q "^arg: --disallowedTools$" "$SR/tool.log" && grep -q "^kit-pid PPID$" "$SR/tool.log" && [ ! -e "$SR/tmp/kit-run.dead1" ] && [ -d "$SR/tmp/kit-run.live1" ] && [ -L "$SR/tmp/kit-run.link1" ] || { grep -n "run.py\|kit-pid\|^== " "$SR/tool.log" | head -n 12; ls -la "$SR/tmp"; false; }'
check "kit run: the tool's exit code is kit's" '[ "$(cat "$T/c.11")" = 3 ]'
check "kit open --tab by kit-rs: the tool in kit's own process (the tab's pid), KIT_TAB, the tab's copies; a skill the folder has: hidden" 'grep -q "^KIT_TAB=t1$" "$SR/tool.log" && grep -q "^pid	PID$" "$SR/conf/tabs/t1/tab.tsv" && grep -q "^item	skill	s1	agent$" "$SR/conf/tabs/t1/tab.tsv" && [ -d "$SR/conf/tabs/t3/hidden/s2" ] && [ ! -e "$SR/conf/tabs/t3/.claude/skills/s2" ]'
check "kit run, open: a name out of its folder, a tab folder that is a link: refused, nothing outside written or taken" 'grep -q "名字不能是空的" "$T/e.5" && grep -q "名字不能是空的" "$T/e.15" && grep -q "名字不能是空的" "$T/e.36" && grep -q "名字不能是空的" "$T/e.37" && grep -q "是連結" "$T/e.34" && [ -f "$SR/elsewhere/tl/tab.tsv" ] && [ "$(cat "$SR/elsewhere/tl/tab.tsv")" = "$(printf "agent\t\nmade\t1")" ] && [ -d "$SR/elsewhere" ] || { for x in 5 15 34 36 37; do echo "  e.$x: $(head -c 300 "$T/e.$x")"; done; false; }'
finish
