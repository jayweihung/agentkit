#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291): Claude's status line and hooks (kit statusline, handoff-hook, subagent-hook) ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. Each step through unix/kit with kit-rs (it hands them over before bash
# reads the rest), under a process named claude; a fixed time (a fake date, KIT_RS_NOW). Its stdout, stderr, exit code and the
# whole state folder (the Claude process's pid made P) against what bash did there: the hooks write cards through kit task, which
# has no bash any more (#291), so tests/sh/rs-hooks-gold.txt keeps a sha256 of each, from when bash alone and kit-rs were checked
# the same byte for byte (KIT_RS_GOLD=make: written there).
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
# (handoff-hook, context: the status line first, as Claude runs it, for the numbers they read; PID: this Claude's pid)
cat > "$F/claude" <<'SH'
#!/bin/sh
cd "$T/wd" || exit 9
echo $$ > "$T/cpid"
case $1 in handoff-hook|context) "$KIT" statusline < "$IN" >/dev/null;; esac
for a in "$@"; do shift; [ "$a" = PID ] && a=$$; set -- "$@" "$a"; done
"$KIT" "$@" < "$IN"
SH
mkdir -p "$T/wd"; export T
chmod +x "$F/date" "$F/kit-rs" "$F/claude"; : > "$T/rs-exit"; export KIT

S0="$T/hstate0"; B0=1796700000; HT=$'\t'
mkdir -p "$S0/notes/tasks" "$S0/tabs/t7" "$S0/ctx" "$S0/home/.claude"
printf 'agent\tdev\n' > "$S0/tabs/t7/tab.tsv"; printf 'machine=hm\n' > "$S0/office.conf"
{ printf '%s\tnew\tdev\tt7\t卡\therdr\n' $B0; printf '%s\tact\tdev\tt7\t等子 agent\t|\n' $((B0 + 1)); printf '%s\twait\tdev\tt7\ton:subagent-a1b2\t1|\n' $((B0 + 2)); } > "$S0/notes/tasks/1.tsv"
printf '{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":1},"last_token_usage":{"total_tokens":220000},"model_context_window":258400}}}\n' > "$S0/rollout.jsonl"
mkdir -p "$S0/x/.codex/sessions"; cp "$S0/rollout.jsonl" "$S0/x/.codex/sessions/rollout-1.jsonl"
mkdir -p "$S0/home/.omp/agent/sessions"; printf '{}\n' > "$S0/home/.omp/agent/sessions/o.jsonl"

# kit status --json: channels, cards in them, a question, answers, relaunch and compact lists, sources (a clone, a URL)
mkdir -p "$S0/notes/pending" "$T/src1" "$T/srcs"; ( cd "$T/src1" && git init -q && GIT_AUTHOR_DATE="@1796700000 +0800" GIT_COMMITTER_DATE="@1796700000 +0800" git -c user.email=a@b -c user.name=a commit -q --allow-empty -m x ) 2>/dev/null   # (its commit fixed: status --json's, kept in rs-hooks-gold.txt)
printf 'machine=hm\nboss=boss\nchannel.herdr.repos=kit,herdr\nchannel.herdr.agents=dev,qa\nchannel.ops.lead=t7\nchannel.ops.lead=x\nchannel.a-b.agents=\n' > "$S0/office.conf"
printf 'agent\tboss\n' > "$S0/tabs/t7/tab.tsv"
{ printf '%s\tnew\t\t\t別的頻道\tnew-ch\n' $((B0 + 5)); printf '%s\tdone\t\t\t好了\t\t測過\n' $((B0 + 7)); } > "$S0/notes/tasks/2.tsv"
printf '%s\tnew\t\t\t沒頻道\t\n' $((B0 + 6)) > "$S0/notes/tasks/3.tsv"
printf '%s\n' "" "" "" "$B0" "要你同意：q1" "" "" dev > "$S0/notes/pending/q1"
printf '%s\tq9\t問題\t好\thm\tt7\tdev\t\t\tdesktop\n' $((B0 + 500)) > "$S0/decisions.log"
printf 'home/t3\tclaude\trule\t\nt9\tcodex\t\tskill\t999999\nt8\t\tclaude\tx\n' > "$S0/relaunch.tsv"
printf 't7\tsent\t%s\nt8\tdone\t%s\nbad\n' $((B0 + 2000)) $B0 > "$S0/compact.tsv"
mkdir -p "$T/src1/rules"; printf '# x\n' > "$T/src1/rules/x.md"; printf 'held\tskill:y\t1\nother\ta\tb\n' > "$S0/state.tsv"
printf 'sources:\n  - %s\n  - https://u:p@example.com/x/lib.git\nadded: []\n' "$T/src1" > "$S0/machine.yaml"
# sub-agents' transcripts (SubagentStop's agent_transcript_path): one waiting for its background command (paused), one that
# handed back with a command still running (done), one whose command's notice came (done)
TR="$T/tr"; mkdir -p "$TR"; A='{"type":"assistant","message":{"content":[{"type":"text","text":"x"}],"stop_reason":"end_turn"}}'
BG='{"type":"user","toolUseResult":{"stdout":"","backgroundTaskId":"bq1"}}'; AG='{"type":"user","toolUseResult":{"isAsync":true,"status":"async_launched","agentId":"ag2"}}'
printf '%s\n' "$BG" "$AG" '{"type":"user","message":{"content":"<task-id>bq1</task-id>\\n<status>completed</status>"}}' "$A" > "$TR/p.jsonl"
printf '%s\n' "$BG" '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t","name":"SubagentHandback","input":{}}]}}' '{"type":"user","message":{"content":[{"type":"tool_result"}]}}' > "$TR/h.jsonl"
printf '%s\n' "$BG" "$AG" '{"type":"user","message":{"content":"<task-id>bq1</task-id><status>failed</status> <task-id>ag2</task-id><status>completed</status>"}}' "$A" > "$TR/n.jsonl"
printf '%s\n' "$BG" '{"type":"user","message":{"content":"Successfully stopped task: bq1 <task-id>zz</task-id>"}}' "$A" > "$TR/s.jsonl"
{ printf '%s\tnew\tdev\tt7\t子 agent 的卡\therdr\n' $((B0 + 50)); for x in p1 h1 n1 s1; do printf '%s\tact\tdev\tt7\t等 %s\t|\n' $((B0 + 51)) $x; done
  k=0; for x in p1 h1 n1 s1; do k=$((k + 1)); printf '%s\twait\tdev\tt7\ton:subagent-%s\t%s|\n' $((B0 + 52)) $x $k; done; } > "$S0/notes/tasks/4.tsv"
mkdir -p "$S0/notes"; printf '%s\n' "" "claude	t7	dev" "/w d" $((B0 + 9)) "做了一件；下一步" "第二行" > "$S0/notes/999999"; printf 'task\t0012\n' >> "$S0/tabs/t7/tab.tsv"
printf '%s\n' '{"type":"assistant","message":{"model":"m","usage":{"input_tokens":5}}}' '{"type":"system","subtype":"compact_boundary","compactMetadata":{"postTokens":12345}}' \
    '{"type":"assistant","apiError":"usage_limit_reached","message":{"model":"<synthetic>"},"apiErrorParams":{"rate_limit_info":{"resetsAt":1794016800,"rateLimitType":"five_hour"}}}' > "$TR/c.jsonl"
# kit context's other ways: a Codex's rollout (its folder), a Claude's own transcript (sessions/<pid>.json), a detail kept a minute
CR="$S0/home/.codex/sessions/2026/12/10"; mkdir -p "$CR" "$S0/home/.claude/sessions" "$S0/home/.claude/projects/-p-q"
printf '%s\n' '{"type":"session_meta","payload":{"cwd":"/cx"},"cwd":"/cx"}' '{"type":"turn_context","payload":{"model":"gpt-6"}}' '{"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"total_tokens":120000},"model_context_window":258400}}}' > "$CR/rollout-2026-12-10-x.jsonl"
printf '{"sessionId":"s1","cwd":"/p q"}\n' > "$S0/home/.claude/sessions/1.json"
printf '%s\n' '{"type":"assistant","message":{"model":"claude-sonnet-4-5","usage":{"input_tokens":10,"cache_read_input_tokens":50000}}}' > "$S0/home/.claude/projects/-p-q/s1.jsonl"
mkdir -p "$S0/home/.config/herdr-app/mods/agent-page"   # (kit note's status.json: pages/<tab>)
printf 'Bash(git push:*)\nWrite\n' > "$S0/ctx/required-deny.txt"   # (kit sync keeps it for kit codex-guard)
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
    '|-|status --json'
    "$SL|-|context --pid PID --tool claude --dir /x"
    "$SL|{\"autoCompactWindow\": 300000}|context --pid PID"
    "{\"session_id\":\"c\",\"transcript_path\":\"$TR/c.jsonl\",\"model\":{\"id\":\"m\"},\"context_window\":{\"context_window_size\":200000,\"current_usage\":{\"input_tokens\":9000}}}|-|context --pid PID --tool claude-code"
    "$SL|-|context --pid PID --tool codex"
    "$SL|-|context --pid PID --tool claude --detail"
    '|-|context --pid 1x'
    '|-|context --pid PID --tool codex --dir /cx'
    '|-|context --pid 1 --tool claude --dir /x'
    '|-|setdetail'
    '|-|context --pid 1 --tool claude --detail'
    '|-|note --pid 999999 --json'
    '|-|note --json --pid 999998'
    '|-|note --pid 999999'
    '|-|note 做了第一件；下一步 跑測試'
    '|-|note 第二件 --task 1'
    '|-|note --json 第三件 --tab t7'
    '|-|note --page'
    '|-|note --page --json'
    '|-|note --json'
    '|-|note'
    '|-|note --history'
    '|-|note --history --json'
    '|-|note --history --agent boss --json'
    '|-|note --history --dir /nowhere'
    '|-|note --clear'
    '|-|note'
    '|-|note --task x hi'
    '|-|hold rule x'
    '|-|hold rule x --off'
    '|-|hold rule x'
    '|-|hold rule nope'
    '|-|hold bad x'
    '|-|status --json --lite --fields tasks,channels,office'
    '|-|status --json --fields self,approvals,pending,sources,answered,relaunch,compact'
    '|-|status --json --fields tasks, office'
    '|-|status --json --since-hash 0'
    '|-|status --json --with mine,mine'
    '|-|sethold 00:00-23:59 1-7'
    '|-|status --json --fields relaunch'
    '|-|sethold 09:00-09:01'
    '|-|status --json --fields relaunch'
    '|-|sethold bad'
    '|-|status --json --fields relaunch'
    '|-|status'
    '|-|status --json --fields nope'
    '|-|setappr'
    '|-|status --json --fields tasks'
    '{"tool_name":"Bash","tool_input":{"command":"ls && git push origin main"}}|-|codex-guard'
    '{"tool_name":"Bash","tool_input":{"command":"ls -la\ncd x"}}|-|codex-guard'
    '{"tool_name":"Bash","tool_input":{"command":"hc send t9 \"做好了\""}}|-|codex-guard'
    '{"tool_name":"apply_patch","tool_input":{"command":"*** Begin Patch\n*** Add File: a.txt\n+x\n*** End Patch"}}|-|codex-guard'
    '{"tool_name":"apply_patch","tool_input":{"command":"*** Begin Patch\n*** Update File: a.txt\n*** End Patch"}}|-|codex-guard'
    '{"tool_name":"Read","tool_input":{"path":"x"}}|-|codex-guard'
    '|-|rmdeny'
    '{"tool_name":"Bash","tool_input":{"command":"git push"}}|-|codex-guard'
    '{"agent_id":"A1B2","agent_type":"Explore"}|-|subagent-hook'
    "{\"agent_id\":\"p1\",\"agent_type\":\"x\",\"agent_transcript_path\":\"$TR/p.jsonl\"}|-|subagent-hook"
    "{\"agent_id\":\"h1\",\"agent_type\":\"x\",\"agent_transcript_path\":\"$TR/h.jsonl\"}|-|subagent-hook"
    "{\"agent_id\":\"n1\",\"agent_type\":\"x\",\"agent_transcript_path\":\"$TR/n.jsonl\"}|-|subagent-hook"
    "{\"agent_id\":\"s1\",\"agent_type\":\"x\",\"agent_transcript_path\":\"$TR/s.jsonl\"}|-|subagent-hook"
    '{"agent_id":"zz9","agent_type":"x"}|-|subagent-hook'
    '{"agent_type":"x"}|-|subagent-hook'
)
runh() { # runh b|r STEP_N STDIN SETTINGS ARGS... : one step in state folder $T/s<b|r>, its out, err, code in $T/<x>.<b|r>
    local w=$1 i=$2 in=$3 st=$4 S="$T/s$1"; shift 4
    [ "$st" = - ] && rm -f "$S/home/.claude/settings.json" || printf '%s\n' "$st" > "$S/home/.claude/settings.json"
    printf '%s' "$in" > "$T/in"
    ( export AGENTKIT_CONFIG="$S" HOME="$S/home" AGENTKIT_SOURCES="$T/srcs" IN="$T/in" PATH="$F:$PATH" KIT_RS_NOW=$((B0 + 100 * i)) HC_TERMINAL_ID=t7 KIT_TAB_PARENTS=0
      if [ $w = b ]; then export KIT_RS=off; else export KIT_RS="$F/kit-rs"; fi
      "$F/claude" "$@" > "$T/o.$w" 2> "$T/e.$w"; echo $? > "$T/c.$w"
      case $in in *"<hc from"*) sleep 2;; esac )   # (card_hc's kit task say: in the background)
    cp=$(cat "$T/cpid"); sed "s/\b$cp\b/P/g; s#$S/#S/#g" "$T/o.$w" > "$T/o.x" && mv "$T/o.x" "$T/o.$w"
    [ ! -f "$S/notes/$cp" ] || { sed '1s/.*/S/' "$S/notes/$cp" > "$S/notes/P"; rm -f "$S/notes/$cp"; }
    [ ! -f "$S/notes/history.tsv" ] || { sed "s/\t$cp\t/\tP\t/" "$S/notes/history.tsv" > "$S/h.x" && mv "$S/h.x" "$S/notes/history.tsv"; }
    sed 's/"at": [0-9]*/"at": 0/' "$S/ctx/claude-usage.json" > "$S/ctx/usage" 2>/dev/null; rm -f "$S/ctx/claude-usage.json"
    for f in "$S"/ctx/claude-[0-9]*.json; do [ -f "$f" ] && sed 's/"pid": [0-9]*/"pid": P/' "$f" > "$S/ctx/claude-P" && rm -f "$f"; done
    for f in "$S"/ctx/detail-[0-9]*.json; do [ -f "$f" ] && mv "$f" "$S/ctx/detail-P"; done
}
rm -rf "$T/sr"; cp -R "$S0" "$T/sr"
# gh FILE... : their bytes' sha256 (12), this run's folder T as "T", this machine's name as "H", status's user, hash (T in it), kit and api version as U, X, V; sd : the state folder's (each file's path and bytes)
gh() { perl -0777 -pe 's/\Q$ENV{T}\E/T/g; s/(?<![A-Za-z0-9.-])\Q$ENV{KH}\E(?![A-Za-z0-9.-])/H/g; s/"user": "[^"]*"/"user": "U"/g; s/"hash": "[0-9a-f]*"/"hash": "X"/g; s/^  "(kit|api)": "[0-9.]*",$/  "$1": "V",/mg' "$@" | { sha256sum 2>/dev/null || shasum -a 256; } | cut -c1-12; }
sd() { ( cd "$T/sr" && find . -type f | LC_ALL=C sort | while IFS= read -r x; do printf '%s\n' "$x"; gh "$x"; done ) | gh; }
KH=$(hostname -s 2>/dev/null || uname -n); export T KH; RG="$HERE/sh/rs-hooks-gold.txt"; : > "$T/hgold"
i=0
for st in "${STEPS[@]}"; do
    i=$((i + 1)); in=${st%|*|*}; r=${st#"$in|"}; s=${r%%|*}; a=${r#*|}
    case $a in setdetail) for x in sr; do printf '{"tool": "claude", "at": %s, "cats": []}\n' $((B0 + 100 * (i + 1) - 10)) > "$T/$x/ctx/detail-1.json"; done; continue;; esac
    case $a in rmdeny) rm -f "$T/sr/ctx/required-deny.txt"; continue;; esac
    case $a in setappr) for x in sr; do printf 'approvals: %s/nope\nsigners: %s/nope\n' "$T" "$T" >> "$T/$x/machine.yaml"; done; continue;; esac
    case $a in sethold*) for x in sr; do printf 'hold=%s\n' "${a#sethold }" >> "$T/$x/office.conf"; done; continue;; esac
    runh r $i "$in" "$s" $a
    printf '%s\tout %s err %s exit %s state %s\n' "$i" "$(gh "$T/o.r")" "$(gh "$T/e.r")" "$(cat "$T/c.r")" "$(sd)" >> "$T/hgold"
    cp "$T/o.r" "$T/out.$i"; cp "$T/sr/ctx/claude-P" "$T/kept.$i" 2>/dev/null
done
[ "${KIT_RS_GOLD:-}" != make ] || cp "$T/hgold" "$RG"
nc=$(wc -l < "$T/hgold" | tr -d ' '); gd=$(diff "$RG" "$T/hgold" 2>&1 | grep '^[<>]'); nd=$(printf '%s' "$gd" | grep -c '^>')
[ -z "$gd" ] || printf '%s\n' "$gd" | head -n 20 | sed 's/^/  /'
nrs=$(awk '$1 == 0 && $2 ~ /^(statusline|handoff-hook|subagent-hook|status)$/' "$T/rs-exit" | wc -l | tr -d ' '); nb=$(awk '$1 == 3' "$T/rs-exit" | wc -l | tr -d ' ')
echo "kit-rs hooks: ${#STEPS[@]} steps, $nc against the bytes bash left, $nd differ; kit-rs did $nrs, left $nb to bash (exit 3)"
check "statusline, handoff-hook, subagent-hook: kit-rs the bytes bash left: out, err, exit code, the state folder (rs-hooks-gold.txt; $nc steps, $nd differ)" '[ -f "$RG" ] && [ -z "$gd" ] && [ $nc -ge 70 ]'
check "kit-rs did them all itself (an omp session's handoff-hook, codex-guard with no required-deny.txt too) but status's usage (no --json, a block it does not have, a word too many) context and note but the panel's (approvals: kit-rs's since rs-lin9)" '[ "$nrs" -ge 44 ] && [ "$nb" = 5 ] && ! grep -q "^3 handoff-hook" "$T/rs-exit" && [ "$(grep -c "^0 codex-guard" "$T/rs-exit")" = 7 ] && ! grep -q "^3 codex-guard" "$T/rs-exit" && [ "$(grep -c "^3 status" "$T/rs-exit")" = 3 ] && [ "$(grep -c "^3 context" "$T/rs-exit")" = 2 ] && [ "$(grep -c "^0 context" "$T/rs-exit")" = 7 ] && [ "$(grep -c "^0 note" "$T/rs-exit")" -ge 15 ] && [ "$(grep -c "^0 subagent-hook" "$T/rs-exit")" = 7 ]'
check "context: the status line's numbers, the window settings.json sets, compacted since and stopped at the limit; note --pid --json: a note, its tab's card; none" 'o=$(cat "$T"/out.*); echo "$o" | grep -qxF "{\"tool\": \"claude\", \"used\": 339600, \"window\": 400000, \"pct\": 85, \"source\": \"statusline\", \"model\": \"claude-opus-5-5\"}" && echo "$o" | grep -qxF "{\"tool\": \"claude\", \"used\": 339600, \"window\": 300000, \"pct\": 100, \"source\": \"statusline\", \"model\": \"claude-opus-5-5\"}" && echo "$o" | grep -qxF "{\"tool\": \"claude\", \"used\": 12345, \"window\": 200000, \"pct\": 6, \"source\": \"compacted\", \"model\": \"m\", \"limit\": {\"until\": 1794016800000, \"kind\": \"five_hour\"}}" && echo "$o" | grep -qF "{\"pid\": 999999, \"session\": null, \"tool\": \"claude\", \"dir\": \"/w d\", \"at\": 1796700009, \"text\": \"做了一件；下一步\\n第二行\", \"tab\": \"t7\", \"agent\": \"dev\", \"task\": 12}" && echo "$o" | grep -qF "{\"pid\": 999998, \"session\": null, \"tool\": null"'
check "context: a Codex's rollout (Codex's way of counting), a Claude's own transcript, a detail kept a minute" 'o=$(cat "$T"/out.*); echo "$o" | grep -qxF "{\"tool\": \"codex\", \"used\": 120000, \"window\": 258400, \"pct\": 44, \"source\": \"rollout\", \"model\": \"gpt-6\"}" && echo "$o" | grep -qxF "{\"tool\": \"claude\", \"used\": 50010, \"window\": 200000, \"pct\": 25, \"source\": \"transcript\", \"model\": \"claude-sonnet-4-5\"}" && echo "$o" | grep -qF "\"cats\": []"'
check "hold: held kept in state.tsv, --off takes it out; an item no source has, a kind it has not: said" 'grep -q "^held	rule:x	1796" "$T/sr/state.tsv" && grep -q "^other	a	b$" "$T/sr/state.tsv" && [ "$(grep -c "^0 hold" "$T/rs-exit")" = 3 ] && [ "$(grep -c "^1 hold" "$T/rs-exit")" = 2 ]'
check "note: written (its file, history, the card's note line, the tab's status.json by kit), read back, the history, cleared" 'o=$(cat "$T"/out.*); grep -q "	note	boss	t7	第二件	$" "$T/sr/notes/tasks/1.tsv" && grep -q "第三件" "$T/sr/notes/history.tsv" && grep -qF "\"by\": \"kit\"" "$T/sr/home/.config/herdr-app/mods/agent-page/pages/t7/status.json" && echo "$o" | grep -qF "進度記下了" && echo "$o" | grep -qF "\"file\": \"S/home/.config/herdr-app/mods/agent-page/pages/t7/status.json\"" && echo "$o" | grep -qF "還沒寫過進度" && echo "$o" | grep -qF "\"notes\": [{\"pid\": P"'
check "status --json: the channels (conf and cards), sources, relaunch (a gone pid out), compact, answered, hold" 'o=$(cat "$T"/out.*); echo "$o" | grep -qF "{\"name\": \"herdr\", \"repos\": [\"kit\", \"herdr\"], \"agents\": [\"dev\", \"qa\"], \"configured\": true" && echo "$o" | grep -qF "\"name\": \"new-ch\"" && echo "$o" | grep -qF "\"source\": \"https://example.com/x/lib.git\"" && echo "$o" | grep -qF "{\"address\": \"home/t3\", \"tool\": \"claude\", \"what\": \"rule\"}" && ! echo "$o" | grep -qF "\"address\": \"t9\"" && echo "$o" | grep -qF "\"hold\": \"00:00-23:59 1-7\"" && echo "$o" | grep -qF "\"hash\": \"" && echo "$o" | grep -qF "\"mine\": {"'
check "statusline: the line, the numbers kept" 'grep -qF "Opus 5.5 · context 85%（339k / 400k）" "$T/out.1" && grep -qF "\"used\": 339600, \"window\": 400000, \"pct\": 85" "$T/kept.1"'
check "handoff-hook: told once at 80 %, a nudge for the user's words, Codex's rollout" 'grep -qF "context is 85% full" "$T/out.13" && [ ! -s "$T/out.14" ] && grep -qF "open a card for it first" "$T/out.15" && [ ! -s "$T/out.16" ] && grep -qF "context is 84% full (220k of 258k tokens)" "$T/out.17"'
check "handoff-hook: the hc messages naming a card kept on it (not a bad name, not one with no card)" 'grep -q "	hc	.*我做好了 第二行" "$T/sr/notes/tasks/1.tsv" && grep -q "	hc	.*另一則" "$T/sr/notes/tasks/1.tsv" && ! grep -q "不算\|沒標卡" "$T/sr/notes/tasks/1.tsv"'
check "codex-guard: tools.deny a piece at a time (git push after &&), Write: no new file; hc send with no card: sendcheck's deny; the rest: nothing" 'o=$(cat "$T"/out.*); echo "$o" | grep -qF "kit: Bash(git push:*) is not allowed (tools.deny)" && echo "$o" | grep -qF "kit: Write is not allowed (tools.deny)" && echo "$o" | grep -qF "hc send" && [ "$(echo "$o" | grep -c "permissionDecision")" -ge 3 ]'
# codex-guard: what Codex sent and kit cannot read (on purpose not as bash: it let it through): JSON broken or empty, no tool_name,
# tool_input.command missing, not a string or empty: said no to, why written; another tool: let through; a machine surely without
# tools.only and tools.deny: let through all the same (rules that cannot be read: no, as always)
cgr() { printf '%s' "$2" | ( export AGENTKIT_CONFIG="$1" HOME="$1/home" KIT_RS="$F/kit-rs" HC_TERMINAL_ID=t7; unset KIT_CODEX_ONLY KIT_CODEX_DENY; "$F/kit-rs" codex-guard 2>&1 ); }
mkdir -p "$T/cg0/home" "$T/cg1/home" "$T/cg1/ctx"; printf 'Bash(git push:*)\n' > "$T/cg1/ctx/required-deny.txt"; cgn=0; cgbad=""   # (cg1: a rule; cg0: none)
for x in '不是 JSON 物件|not json' '不是 JSON 物件|[]' '空的|' '沒有 tool_name|{}' '沒有 tool_name|{"tool_input":{"command":"git push"}}' '沒有 tool_name|{"tool_name":5,"tool_input":{"command":"git push"}}' \
    '沒有 tool_input.command|{"tool_name":"Bash","tool_input":{}}' 'tool_input.command 不是字串|{"tool_name":"Bash","tool_input":{"command":5}}' 'tool_input.command 不是字串|{"tool_name":"Bash","tool_input":{"command":null}}' \
    'tool_input.command 是空的|{"tool_name":"apply_patch","tool_input":{"command":""}}'; do
    o=$(cgr "$T/cg1" "${x#*|}"); [ "$o" = "{\"hookSpecificOutput\": {\"hookEventName\": \"PreToolUse\", \"permissionDecision\": \"deny\", \"permissionDecisionReason\": \"kit: codex-guard 讀不懂 Codex 送來的內容（${x%%|*}），不讓它執行\"}}" ] && cgn=$((cgn + 1)) || cgbad="$cgbad [${x%%|*}: $o]"
done
cg2=$(cgr "$T/cg1" '{"tool_name":"Read","tool_input":{"path":"x"}}'); cg3=$(cgr "$T/cg0" 'not json'); cg4=$(cgr "$T/cg1" '{"tool_name":"Bash","tool_input":{"command":"git status"}}')
check "codex-guard: not a JSON object ([] too), empty, {}, no tool_name or not a string, command missing, not a string (null too), empty: denied as 讀不懂 (each, the reason as it is); Read: let through; no rules here: not JSON let through; git status: not denied" '[ $cgn = 10 ] && [ -z "$cgbad" ] && [ -z "$cg2" ] && [ -z "$cg3" ] && ! echo "$cg4" | grep -q "\"deny\""'
check "subagent-hook: the action waiting on that sub-agent met" 'grep -q "	met	" "$T/sr/notes/tasks/1.tsv"'
check "subagent-hook: a sub-agent waiting for its own background work (no handback, a command not done): progress, its wait not met; handed back, or nothing still running: met (#152 action 70)" 'grep -q "	prog	.*	1|paused$" "$T/sr/notes/tasks/4.tsv" && ! grep -q "	met	.*	1|" "$T/sr/notes/tasks/4.tsv" && grep -q "	met	.*	2|done$" "$T/sr/notes/tasks/4.tsv" && grep -q "	met	.*	3|done$" "$T/sr/notes/tasks/4.tsv" && grep -q "	met	.*	4|done$" "$T/sr/notes/tasks/4.tsv" && grep -q "	on	subagent-p1	paused	" "$T/sr/notes/tasks/events.tsv"'
# (#152 action 76) handing back with a shell of its own (Bash run_in_background) still running, not named in the hand back: blocked,
# told its id and command; one done, stopped, or named: let go; paused (no hand back): not blocked
U='{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_9","name":"Bash","input":{"command":"until grep -q done /x/log; do sleep 30; done","run_in_background":true}}]}}'
V='{"type":"user","message":{"content":[{"tool_use_id":"toolu_9","type":"tool_result","content":"running"}]},"toolUseResult":{"stdout":"","backgroundTaskId":"bw7"}}'
HB() { printf '{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_z","name":"SubagentHandback","input":{"message":"%s"}}]}}' "$1"; }
printf '%s\n' "$U" "$V" "$(HB 做完了)" > "$TR/b1.jsonl"
printf '%s\n' "$U" "$V" '{"type":"user","message":{"content":"Successfully stopped task: bw7"}}' "$(HB 做完了)" > "$TR/b2.jsonl"
printf '%s\n' "$U" "$V" "$(HB "做完了；bw7 留著等 CI")" > "$TR/b3.jsonl"
printf '%s\n' "$U" "$V" "$A" > "$TR/b4.jsonl"
for x in b1 b2 b3 b4; do printf '{"agent_id":"%s","agent_type":"x","agent_transcript_path":"%s/%s.jsonl"}' "$x" "$TR" "$x" |
    ( cd "$T" && AGENTKIT_CONFIG="$T/sr" HOME="$T/sr/home" KIT_RS_SH=/nonexistent "$RS" subagent-hook ) > "$T/sb.$x" 2>&1; done
check "subagent-hook (#152 action 76): handed back with its background shell still running: blocked, its id and command said; stopped, or named in the hand back: let go; paused: not blocked" 'mj() { python3 -c "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }; mj "$T/sb.b1" "assert d[\"decision\"]==\"block\" and \"bw7（until grep -q done /x/log; do sleep 30;\" in d[\"reason\"] and \"TaskStop\" in d[\"reason\"], d" && [ ! -s "$T/sb.b2" ] && [ ! -s "$T/sb.b3" ] && [ ! -s "$T/sb.b4" ]'

# ---------- handoff-hook on an omp session with numbers (#291: omp_ctx is kit-rs's now): its last reply's usage, what came
# after it (text, an image), a contextSnapshot less a history rewrite with a model change, a compaction since; no models.db:
# kit's guess of the window. Bash's bytes from tests/gold/rs-hooks (KIT_GOLD=update: bash run and kept)
OM="$T/omp"; mkdir -p "$OM/agent/sessions"
printf '%s\n' '{"type":"session"}' '{"type":"message","message":{"role":"assistant","provider":"anthropic","model":"claude-opus-5-5","usage":{"input":800000,"cacheRead":20000,"cacheWrite":7},"stopReason":"stop"}}' \
    '{"type":"message","message":{"role":"toolResult","content":[{"type":"text","text":"ab \"c\" \\\\ d"},{"type":"image","data":"x"},{"type":"text","text":"e"}]},"details":{"text":"not sent"}}' > "$OM/agent/sessions/a.jsonl"
printf '%s\n' '{"type":"model_change","model":"anthropic/claude-sonnet-4-5"}' '{"type":"message","message":{"role":"assistant","contextSnapshot":{"promptTokens":171000},"historyRewriteTokensRemoved":5000,"stopReason":"stop"}}' \
    '{"type":"message","message":{"role":"assistant","usage":{"input":1},"stopReason":"aborted"}}' > "$OM/agent/sessions/b.jsonl"
printf '%s\n' '{"type":"message","message":{"role":"assistant","provider":"anthropic","model":"claude-x","usage":{"input":10},"stopReason":"stop"}}' '{"type":"compaction","tokensAfter":185000}' > "$OM/agent/sessions/c.jsonl"
oh() { # oh b|r SESSION : kit handoff-hook on that omp session, a state folder of its own
    local c="$T/oh-$1-$2"; rm -rf "$c"; mkdir -p "$c"
    printf '{"session_id":"om-%s","transcript_path":"%s/agent/sessions/%s.jsonl","prompt":"hi"}' "$2" "$OM" "$2" |
        ( cd "$T" && env -u HC_TERMINAL_ID -u KIT_TAB -u CLAUDECODE AGENTKIT_CONFIG="$c" PI_CODING_AGENT_DIR="$OM/agent" KIT_RS="$([ "$1" = b ] && echo off || echo "$F/kit-rs")" "$KIT" handoff-hook 2>&1; echo ".$?" )
}
# codex-guard with no required-deny.txt: the team's rules there but not read are denied, not let through: a source line
# machine.yaml has empty (- and - ""), machine.yaml with a yaml error, a source's kit.yaml or required-deny.txt there but not
# readable (a folder in its place: read fails, as when locked or no permission), a kit.yaml with a yaml error
cgr() { printf '%s' '{"tool_name":"Bash","tool_input":{"command":"git push origin main"}}' | AGENTKIT_CONFIG="$T/cg" "$F/kit-rs" codex-guard 2>&1; echo ".$?"; }
cgm() { rm -rf "$T/cg" "$T/cgs"; mkdir -p "$T/cg/ctx" "$T/cgs"; printf 'required:\n  tools:\n    deny:\n      - Bash(rm:*)\n' > "$T/cgs/kit.yaml"; printf 'sources:\n  - %s\n%sadded: []\n' "$T/cgs" "$1" > "$T/cg/machine.yaml"; }
cg=""
for y in '  -\n' '  - ""\n' 'not yaml here\n'; do cgm "$(printf "$y")
"; cg="$cg$(cgr)|"; done
cgm ""; rm -f "$T/cgs/kit.yaml"; mkdir "$T/cgs/kit.yaml"; cg="$cg$(cgr)|"
cgm ""; printf 'required:\n  oops\n bad: [\n' > "$T/cgs/kit.yaml"; cg="$cg$(cgr)|"
cgm ""; mkdir "$T/cg/ctx/required-deny.txt"; cg="$cg$(cgr)|"
cgm ""; c0=$(cgr)
CGD='{"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": "kit: the team'"'"'s tool rules (required.tools.deny: ctx/required-deny.txt, machine.yaml or a source'"'"'s kit.yaml) cannot be read, so nothing runs until it is fixed: run kit check"}}
.0|'
check "codex-guard, no required-deny.txt: an empty source line (- and - \"\"), machine.yaml or a kit.yaml with a yaml error, a kit.yaml or required-deny.txt there but not readable: denied, not let through; all read: let through" '[ "$cg" = "$CGD$CGD$CGD$CGD$CGD$CGD" ] && [ "$c0" = ".0" ] || { echo "got: $cg / $c0" >&2; false; }'
od=""; for x in a b c; do y=$(gold @omp oh b $x); z=$(oh r $x); [ "$y" = "$z" ] && [ -n "${z%.0}" ] || od="$od $x"; done
check "handoff-hook, omp sessions (usage and what came after, a snapshot less a rewrite, compacted): kit-rs the bytes bash printed, none left to bash" '[ -z "$od" ] && ! grep -q "^3 handoff-hook" "$T/rs-exit" || { echo "differ:$od" >&2; false; }'

finish
