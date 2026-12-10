#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291): Claude's status line and hooks (kit statusline, handoff-hook, subagent-hook) ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. Each step twice from the same state: bash alone (KIT_RS=off), then
# kit-rs through unix/kit (it hands them over before bash reads the rest), under a process named claude; a fixed time (a fake
# date, KIT_RS_NOW). Its stdout, stderr, exit code and the whole state folder compared (the Claude process's pid made P).
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS

F="$T/hfake"; mkdir -p "$F"
if /bin/date -d @0 +%s >/dev/null 2>&1; then DA='-d @$KIT_RS_NOW'; else DA='-r $KIT_RS_NOW'; fi
printf '#!/bin/sh\ncase "$1" in +*) [ -n "$KIT_RS_NOW" ] && exec /bin/date %s "$@";; esac\nexec /bin/date "$@"\n' "$DA" > "$F/date"
printf '#!/bin/sh\n"%s" "$@"; s=$?\n[ "$1" = --commit ] || echo "$s $1" >> "%s"\nexit $s\n' "$RS" "$T/rs-exit" > "$F/kit-rs"
# the Claude above kit: kit ARGS < $IN, from the state's folder
# (handoff-hook: the status line first, as Claude runs it, for the numbers it reads)
printf '#!/bin/sh\ncd "$AGENTKIT_CONFIG" || exit 9\n[ "$1" != handoff-hook ] || "$KIT" statusline < "$IN" >/dev/null\n"$KIT" "$@" < "$IN"\n' > "$F/claude"
chmod +x "$F/date" "$F/kit-rs" "$F/claude"; : > "$T/rs-exit"; export KIT

S0="$T/hstate0"; B0=1796700000; HT=$'\t'
mkdir -p "$S0/notes/tasks" "$S0/tabs/t7" "$S0/ctx" "$S0/home/.claude"
printf 'agent\tdev\n' > "$S0/tabs/t7/tab.tsv"; printf 'machine=hm\n' > "$S0/office.conf"
{ printf '%s\tnew\tdev\tt7\t卡\therdr\n' $B0; printf '%s\tact\tdev\tt7\t等子 agent\t|\n' $((B0 + 1)); printf '%s\twait\tdev\tt7\ton:subagent-a1b2\t1|\n' $((B0 + 2)); } > "$S0/notes/tasks/1.tsv"
printf '{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":1},"last_token_usage":{"total_tokens":220000},"model_context_window":258400}}}\n' > "$S0/rollout.jsonl"
mkdir -p "$S0/x/.codex/sessions"; cp "$S0/rollout.jsonl" "$S0/x/.codex/sessions/rollout-1.jsonl"
mkdir -p "$S0/home/.omp/agent/sessions"; printf '{}\n' > "$S0/home/.omp/agent/sessions/o.jsonl"

SL='{"session_id":"abc-1","transcript_path":"/t/x.jsonl","cwd":"/w","model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"workspace":{"project_dir":"/p d"},"context_window":{"context_window_size":400000,"current_usage":{"input_tokens":2,"output_tokens":9,"cache_creation_input_tokens":1146,"cache_read_input_tokens":338452},"used_percentage":84.9},"rate_limits":{"five_hour":{"used_percentage":40.6,"resets_at":1794700000},"seven_day":{"used_percentage":100}}}'
STEPS=(   # what is on stdin | settings.json (- none) | the command and its words
    "$SL|-|statusline"
    "$SL|{\"autoCompactWindow\": 1000000}|statusline"
    "$SL|{\"modelSettings\": {\"claude-opus-5-5\": {\"autoCompactWindow\": \"200000\"}}, \"autoCompactWindow\": 1000000}|statusline"
    "$SL|{\"modelSettings\": {\"claude-opus-5-5\": {\"autoCompactWindow\": \"auto\"}}}|statusline"
    "$SL|{\"modelSettings\": {\"claude-opus-5-5\": {\"autoCompactWindow\": {\"x\": 1}}}, \"autoCompactWindow\": 300000}|statusline"
    '{"model":{"id":"m"},"context_window":{"current_usage":null,"context_window_size":200000}}|-|statusline'
    '{"model":{"id":"m"},"context_window":{"current_usage":{"input_tokens":5000},"context_window_size":200000}}|-|statusline'
    '{"session_id":"q\\"x","model" : { "id" : "m\\\\1", "display_name":"名字"},"context_window":{"used_percentage":3}}|-|statusline'
    '{}|-|statusline'
    'not json at all|-|statusline'
    '|-|statusline'
    '{"rate_limits": {"five_hour": {"resets_at": 5}}, "used_percentage": 7}|-|statusline'
    "$SL|-|handoff-hook"
    "$SL|{\"autoCompactWindow\": 1000000}|handoff-hook"
    '{"session_id":"s-9","prompt":"hi"}|-|handoff-hook'
    '{"session_id":"s-9","prompt":"[#x] 不是新事"}|-|handoff-hook'
    "{\"session_id\":\"cx-1\",\"transcript_path\":\"$S0/x/.codex/sessions/rollout-1.jsonl\",\"prompt\":\"hi\"}|-|handoff-hook"
    "{\"session_id\":\"cx-2\",\"transcript_path\":\"$S0/no/sessions/a/rollout-2.jsonl\",\"prompt\":\"hi\"}|-|handoff-hook"
    "{\"session_id\":\"om-1\",\"transcript_path\":\"$S0/home/.omp/agent/sessions/o.jsonl\",\"prompt\":\"hi\"}|-|handoff-hook"
    '{"session_id":"h-1","prompt":"<hc from=\"t9\">[#herdr #1] 我做好了\n第二行</hc> <hc from=\"bad name\">[#x #1] 不算</hc><hc from=\"t3\">沒標卡</hc>"}|-|handoff-hook'
    '{"session_id":"h-2","prompt":"x <hc from=\"home/t2\">[#ops #1] 另一則\t</hc>"}|-|handoff-hook'
    '{"agent_id":"A1B2","agent_type":"Explore"}|-|subagent-hook'
    '{"agent_id":"zz9","agent_type":"x"}|-|subagent-hook'
    '{"agent_type":"x"}|-|subagent-hook'
)
runh() { # runh b|r STEP_N STDIN SETTINGS ARGS... : one step in state folder $T/s<b|r>, its out, err, code in $T/<x>.<b|r>
    local w=$1 i=$2 in=$3 st=$4 S="$T/s$1"; shift 4
    [ "$st" = - ] && rm -f "$S/home/.claude/settings.json" || printf '%s\n' "$st" > "$S/home/.claude/settings.json"
    printf '%s' "$in" > "$T/in"
    ( export AGENTKIT_CONFIG="$S" HOME="$S/home" IN="$T/in" PATH="$F:$PATH" KIT_RS_NOW=$((B0 + 100 * i)) HC_TERMINAL_ID=t7 KIT_TAB_PARENTS=0
      if [ $w = b ]; then export KIT_RS=off; else export KIT_RS="$F/kit-rs"; fi
      "$F/claude" "$@" > "$T/o.$w" 2> "$T/e.$w"; echo $? > "$T/c.$w"
      case $in in *"<hc from"*) sleep 2;; esac )   # (card_hc's kit task say: in the background)
    sed 's/"at": [0-9]*/"at": 0/' "$S/ctx/claude-usage.json" > "$S/ctx/usage" 2>/dev/null; rm -f "$S/ctx/claude-usage.json"
    for f in "$S"/ctx/claude-[0-9]*.json; do [ -f "$f" ] && sed 's/"pid": [0-9]*/"pid": P/' "$f" > "$S/ctx/claude-P" && rm -f "$f"; done
}
rm -rf "$T/sb" "$T/sr"; cp -R "$S0" "$T/sb"; cp -R "$S0" "$T/sr"
i=0; nc=0; nd=0
for st in "${STEPS[@]}"; do
    i=$((i + 1)); in=${st%|*|*}; r=${st#"$in|"}; s=${r%%|*}; a=${r#*|}
    runh b $i "$in" "$s" $a; runh r $i "$in" "$s" $a
    for x in o e c; do nc=$((nc + 1)); cmp -s "$T/$x.b" "$T/$x.r" || { nd=$((nd + 1)); echo "  step $i ($a $in): $x differs"; diff "$T/$x.b" "$T/$x.r" | head -6; }; done
    nc=$((nc + 1)); d=$(diff -r "$T/sb" "$T/sr" 2>&1) || { nd=$((nd + 1)); echo "  step $i ($a $in): state differs"; printf '%s\n' "$d" | head -12; rm -rf "$T/sr"; cp -R "$T/sb" "$T/sr"; }
    cp "$T/o.b" "$T/out.$i"; cp "$T/sr/ctx/claude-P" "$T/kept.$i" 2>/dev/null
done
nrs=$(awk '$1 == 0 && $2 ~ /^(statusline|handoff-hook|subagent-hook)$/' "$T/rs-exit" | wc -l | tr -d ' '); nb=$(awk '$1 == 3' "$T/rs-exit" | wc -l | tr -d ' ')
echo "kit-rs hooks: ${#STEPS[@]} steps, $nc compared, $nd differ; kit-rs did $nrs, left $nb to bash (exit 3)"
check "statusline, handoff-hook, subagent-hook: kit-rs the same bytes as bash: out, err, exit code, the state folder ($nc compared, $nd differ)" '[ $nd = 0 ] && [ $nc -ge 90 ]'
check "kit-rs did them all itself but the omp session's handoff-hook" '[ "$nrs" -ge $(( ${#STEPS[@]} - 1 )) ] && [ "$nb" = 1 ] && grep -q "^3 handoff-hook" "$T/rs-exit" && [ "$(grep -c "^0 subagent-hook" "$T/rs-exit")" = 3 ]'
check "statusline: the line, the numbers kept" 'grep -qF "Opus 5.5 · context 85%（339k / 400k）" "$T/out.1" && grep -qF "\"used\": 339600, \"window\": 400000, \"pct\": 85" "$T/kept.1"'
check "handoff-hook: told once at 80 %, a nudge for the user's words, Codex's rollout" 'grep -qF "context is 85% full" "$T/out.13" && [ ! -s "$T/out.14" ] && grep -qF "open a card for it first" "$T/out.15" && [ ! -s "$T/out.16" ] && grep -qF "context is 84% full (220k of 258k tokens)" "$T/out.17"'
check "handoff-hook: the hc messages naming a card kept on it (not a bad name, not one with no card)" 'grep -q "	hc	.*我做好了 第二行" "$T/sr/notes/tasks/1.tsv" && grep -q "	hc	.*另一則" "$T/sr/notes/tasks/1.tsv" && ! grep -q "不算\|沒標卡" "$T/sr/notes/tasks/1.tsv"'
check "subagent-hook: the action waiting on that sub-agent met" 'grep -q "	met	" "$T/sr/notes/tasks/1.tsv"'
finish
