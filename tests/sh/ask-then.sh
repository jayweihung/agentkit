#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
cd "$T"
# ---------- kit pending add --then, Herdr's notice.kit-ask, the Stop hook on its last words (kit 0.32.34, kit api 1.63, #256) ----------
# jay 12/9: tabs ended on a bare 「還在等你：1. … 2. …」 and sat idle. A fake hc keeps what it was asked (log) and hc doc set's
# document (doc, on stdin). unix/kit, then kit.ps1 in the same account.
unset HC_TERMINAL_ID KIT_TAB CLAUDECODE
mj() { python3 -Ic "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }
FH="$T/fakehc"; mkdir -p "$FH/bin"
cat > "$FH/bin/hc" <<'SH'
#!/bin/sh
printf '%s\n' "$*" >> "$FH/log"
[ "$1" = doc ] && { cat >> "$FH/doc"; echo >> "$FH/doc"; }
exit 0
SH
chmod +x "$FH/bin/hc"; export FH PATH="$FH/bin:$PATH"
KC="$HOME/.config/agentkit"; PD="$KC/notes/pending"
c=$(kit task new "上線的卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
kit pending add "要你同意：上線新版" --id q1 --keep --choice 好 --task "$c" --then "新版會在 5 分鐘內上線" >/dev/null 2>&1; r1=$?
kit pending add --no-task t "要你看：沒寫按了之後" --id q2 --keep --choice 好 >/dev/null 2>&1
kit pending add --no-task t "看就好的事" --id q3 --keep --fyi >/dev/null 2>&1
kit pending add --no-task t "要你同意：$(printf '字%.0s' $(seq 1 90))" --id q4 --keep --choice 好 >/dev/null 2>&1
o1=$(kit pending 2>&1); kit pending --json > "$T/p.json" 2>/dev/null
e1=$(kit pending add --no-task t "x" --id q5 --keep --then "" 2>&1); r5=$?
check "pending add --then: kept with the question (a TAB then line), 按了之後 in kit pending, then in --json (null without); empty: usage" '[ $r1 -eq 0 ] && grep -qx "	then	新版會在 5 分鐘內上線" "$PD/q1" && printf "%s\n" "$o1" | grep -A3 "^q1：" | grep -qxF "  按了之後：新版會在 5 分鐘內上線" && mj "$T/p.json" "p={x[\"id\"]: x for x in d[\"pending\"]}; assert p[\"q1\"][\"then\"]==\"新版會在 5 分鐘內上線\" and p[\"q2\"][\"then\"] is None and list(p[\"q1\"])[-4]==\"then\", p" && [ $r5 -ne 0 ] && [ ! -e "$PD/q5" ]'
s1=$(mj "$T/p.json" "print([x[\"since\"] for x in d[\"pending\"] if x[\"id\"]==\"q1\"][0])")
cp "$FH/doc" "$T/doc1"
check "pending add: a question for jay writes Herdr's notice.kit-ask (on stdin: id@since, 有一件要你做, the question cut to 80, card, ask); --fyi: not" '[ "$(grep -c "^doc set notice.kit-ask -$" "$FH/log")" = 3 ] && python3 -Ic "
import json,sys
d=[json.loads(l) for l in open(sys.argv[1]) if l.strip()]
assert d[0]=={\"id\":\"q1@\"+sys.argv[2],\"title\":\"有一件要你做\",\"body\":\"#\"+sys.argv[3]+\" 上線的卡：要你同意：上線新版\",\"task\":int(sys.argv[3]),\"ask\":\"q1\"}, d[0]
assert d[1][\"ask\"]==\"q2\" and d[1][\"task\"] is None, d[1]
assert d[2][\"ask\"]==\"q4\" and len(d[2][\"body\"])==80 and d[2][\"body\"].endswith(\"字…\"), d[2]" "$FH/doc" "$s1" "$c"'
if [ -n "$PWSH" ]; then : > "$FH/log"; : > "$FH/doc"
    kps pending add --no-task t "要你同意：PS 上線" --id w1 --keep --choice 好 --then "PS 版會上線" >/dev/null 2>&1; o2=$(kps pending 2>&1); kps pending --json > "$T/pp.json" 2>/dev/null
    check "kit.ps1 pending add --then: the same line, field, kit pending line; the notice.kit-ask doc" 'grep -qx "	then	PS 版會上線" "$PD/w1" && printf "%s\n" "$o2" | grep -qxF "  按了之後：PS 版會上線" && mj "$T/pp.json" "p={x[\"id\"]: x for x in d[\"pending\"]}; assert p[\"w1\"][\"then\"]==\"PS 版會上線\" and p[\"q2\"][\"then\"] is None and p[\"q1\"][\"then\"]==\"新版會在 5 分鐘內上線\", p" && grep -qx "doc set notice.kit-ask -" "$FH/log" && mj "$FH/doc" "assert d[\"title\"]==\"有 4 件要你做\" and d[\"ask\"]==\"w1\" and d[\"body\"]==\"要你同意：PS 上線\" and d[\"task\"] is None and d[\"id\"].startswith(\"w1@\"), d"'
    kit pending done w1 >/dev/null 2>&1
fi
# #152 action 60: two or more asked in 10 minutes: 「有 N 件要你做」; the cards' machine's core (tasks=) and the asking tab's too. #295: kit pending notify
nt() { # nt KIT... : in a config of its own (tasks=cards1): a question kept here, one from another machine's tab; notify n1, --json, no such one
    : > "$FH/log"; : > "$FH/doc"; rm -rf "$T/ntc"; mkdir -p "$T/ntc"; printf 'machine=me1\ntasks=cards1\n' > "$T/ntc/office.conf"
    ( export AGENTKIT_CONFIG="$T/ntc" KIT_TASKS_HERE=1
      "$@" pending add --no-task t "要你同意：留在這台" --id n1 --keep --choice 好 >/dev/null 2>&1
      KIT_TAB=far1/t3 "$@" pending add --no-task t "要你同意：別台問的" --id n2 --keep --choice 好 >/dev/null 2>&1
      "$@" pending notify n1 2>&1; echo "rc=$?"; "$@" pending notify n1 --json 2>&1; "$@" pending notify nosuch >/dev/null 2>&1; echo "rc=$?" )
    grep "^doc set" "$FH/log"; python3 -Ic "import json,sys
for l in open(sys.argv[1]):
    if l.strip(): d=json.loads(l); print(d[\"title\"], d[\"ask\"], d[\"id\"].split(\"@\")[0])" "$FH/doc"; }
n1=$(nt kit)
check "pending add: 2 or more in 10 minutes 有 N 件要你做 (a --fyi not counted); tasks=: the cards' machine's core too, a far tab's: its machine's; notify ID: written again (#152 action 60, #295)" 'python3 -Ic "
import json,sys
d=[json.loads(l) for l in open(sys.argv[1]) if l.strip()]
assert [x[\"title\"] for x in d[:3]]==[\"有一件要你做\", \"有 2 件要你做\", \"有 3 件要你做\"], d" "$T/doc1" && [ "$n1" = "$(printf "%s\n" "再提醒一次了：n1" "rc=0" "{\"id\": \"n1\", \"notified\": true}" "rc=1" "doc set notice.kit-ask -" "doc set notice.kit-ask - --on cards1" "doc set notice.kit-ask -" "doc set notice.kit-ask - --on cards1" "doc set notice.kit-ask - --on far1" "doc set notice.kit-ask -" "doc set notice.kit-ask - --on cards1" "doc set notice.kit-ask -" "doc set notice.kit-ask - --on cards1" "有一件要你做 n1 n1" "有一件要你做 n1 n1" "有 2 件要你做 n2 n2" "有 2 件要你做 n2 n2" "有 2 件要你做 n2 n2" "有 2 件要你做 n1 n1" "有 2 件要你做 n1 n1" "有 2 件要你做 n1 n1" "有 2 件要你做 n1 n1")" ] || { printf "%s\n" "$n1" >&2; false; }'
if [ -n "$PWSH" ]; then n2=$(nt kps)
    check "kit.ps1 pending 有 N 件, tasks= and far tab cores, notify: the same" '[ "$n2" = "$n1" ] || { diff <(printf "%s\n" "$n1") <(printf "%s\n" "$n2") >&2; false; }'; fi

# the Stop hook: its last words (the transcript) name question ids, or ask jay with no question of this tab open
mkdir -p "$KC/tabs/t9"; printf 'agent\tops\n' > "$KC/tabs/t9/tab.tsv"
said() { python3 -Ic "import json,sys; print(json.dumps({'type':'assistant','message':{'content':[{'type':'text','text':sys.argv[1]}]}}, ensure_ascii=False, separators=(',', ':')))" "$1" > "$T/tr.jsonl"; }
hk() { hks "" "$@"; }
hks() { local x=$1; shift; echo "{\"session_id\":\"s\",\"transcript_path\":\"$T/tr.jsonl\"$x}" | ( HC_TERMINAL_ID=t9 "$@" task stopcheck --hook ) 2>/dev/null; }
IDS="站長看不懂只列題名：一次帶他做一件——這是什麼（白話）、在哪裡按什麼、按了之後會怎樣；其他的在『找我的』排好就好。"
ASK="要站長做的事掛成題目，App 才能帶他一題一題做：kit pending add \"<白話一句是什麼>\" --task <卡號> --then \"<按了之後會怎樣>\" --choice …（只能他手做的加 --by-hand）；回覆裡不要列題名，說『在找我的』就好。"
said "$(printf '做完了。\n還在等你：\n1. q1\n2. q2')"; h1=$(hk "$KIT"); h2=$(hk "$KIT")
said "還差一步：q4"; h3=$(hk "$KIT")
said "請在手機『找我的』最上面那題 q1 按『同意』，按了之後新版就會上線，大約五分鐘後可以看。"; h4=$(hk "$KIT")
said "版本 q10、q11 和 xq1 都測過了。"; h5=$(hk "$KIT")
check "stopcheck --hook: its last words name 2+ open questions, or one on a short line: blocked once (that message); one explained, ids only inside other words: not" 'printf "%s" "$h1" | mj /dev/stdin "assert d==dict(decision=\"block\", reason=sys.argv[3]), d" "$IDS" && [ -z "$h2" ] && printf "%s" "$h3" | mj /dev/stdin "assert d[\"reason\"]==sys.argv[3], d" "$IDS" && [ -z "$h4" ] && [ -z "$h5" ] && grep -q "^saidnudge	" "$KC/tabs/t9/tab.tsv"'
said "要你決定要不要上線 A 版，選好跟我說。"; a1=$(hks ', "stop_hook_active": true' "$KIT"); a2=$(hk "$KIT"); a3=$(hk "$KIT")
HC_TERMINAL_ID=t9 kit pending add --no-task t "要你決定：上線 A 版還是 B 版" --id q9 --keep --choice A --choice B >/dev/null 2>&1
said "要你決定要不要上線 B 版，在找我的。"; a4=$(hk "$KIT")
said "還在等你按 q1"; rm -f "$T/tr.jsonl"; a5=$(hk "$KIT")
check "stopcheck --hook: asks jay (要你決定) with no question of this tab open: blocked once, kit pending add --then; right after a block (stop_hook_active), a question of its own open, no transcript: not" '[ -z "$a1" ] && printf "%s" "$a2" | mj /dev/stdin "assert d==dict(decision=\"block\", reason=sys.argv[3]), d" "$ASK" && [ -z "$a3" ] && [ -z "$a4" ] && [ -z "$a5" ]'
if [ -n "$PWSH" ]; then kit pending done q9 >/dev/null 2>&1
    said "$(printf '還在等你：\n1. q1\n2. q2 \n')"; b1=$(hk "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1"); b2=$(hk "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    said "要你決定要不要上線 C 版。"; b3=$(hk "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    said "請在手機『找我的』最上面那題 q1 按『同意』，按了之後新版就會上線，大約五分鐘後可以看。"; b4=$(hk "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 stopcheck --hook: the same blocks, once a message" 'printf "%s" "$b1" | mj /dev/stdin "assert d==dict(decision=\"block\", reason=sys.argv[3]), d" "$IDS" && [ -z "$b2" ] && printf "%s" "$b3" | mj /dev/stdin "assert d[\"reason\"]==sys.argv[3], d" "$ASK" && [ -z "$b4" ]'
fi
# ---------- a question asking for a word (回『可以』) has that word as a button (#253) ----------
# jay 12/9: 「…回『可以』就做」 showed 做好了／你自己決定, not 可以.
kit pending add --no-task t "要你同意：重開網站，回『可以』就做" --id rw1 --keep --step "看說明頁" >/dev/null 2>&1
kit pending add --no-task t "要你決定：換不換，回「換」就換" --id rw2 --keep --choice 不換 >/dev/null 2>&1
kit pending add --no-task t "要你決定：已有那個字，回「好」" --id rw3 --keep --choice 好 --choice 不要 >/dev/null 2>&1
kit pending --json > "$T/rw.json" 2>/dev/null
check "pending add: the word a question asks for (回『可以』) is the first button, 做好了 not added; with --choice it comes first; already there: once" 'mj "$T/rw.json" "c={x[\"id\"]:x[\"choices\"] for x in d[\"pending\"]}
assert c[\"rw1\"]==[\"可以\"], c[\"rw1\"]
assert c[\"rw2\"]==[\"換\",\"不換\"], c[\"rw2\"]
assert c[\"rw3\"]==[\"好\",\"不要\"], c[\"rw3\"]"'
if [ -n "$PWSH" ]; then
    kps pending add --no-task t "要你同意：PS 重開，回『可以』就做" --id rw4 --keep --step "看說明頁" >/dev/null 2>&1
    kps pending add --no-task t "要你決定：PS 換不換，回「換」就換" --id rw5 --keep --choice 不換 >/dev/null 2>&1
    kps pending --json > "$T/rwp.json" 2>/dev/null
    check "kit.ps1 pending add: the same buttons" 'mj "$T/rwp.json" "c={x[\"id\"]:x[\"choices\"] for x in d[\"pending\"]}
assert c[\"rw4\"]==[\"可以\"], c[\"rw4\"]
assert c[\"rw5\"]==[\"換\",\"不換\"], c[\"rw5\"]"'
fi

finish
