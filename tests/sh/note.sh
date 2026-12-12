#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# what this section needs that the old one-file run.sh had done before it
cd "$T"
mj() { python3 -c "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }
snap() { (cd "$1" && find . -type f -exec cksum {} + | LC_ALL=C sort -k3); }
at0() { sed -E 's/^  "at": [0-9]+,$/  "at": 0,/'; }
# ---------- kit note: an agent's one or two lines about where it is ----------
NT="$T/note"; mkdir -p "$NT/bin" "$NT/w"
printf '#!/bin/sh\n"$@"\n' > "$NT/bin/claude"; printf '#!/bin/sh\n"$@"\n' > "$NT/bin/codex"; chmod +x "$NT/bin/claude" "$NT/bin/codex"
note_sh() { ( cd "$NT/w" && AGENTKIT_CONFIG="$NT/conf" "$@" ); }
out=$(note_sh "$NT/bin/claude" "$KIT" note "改好 parser；下一步跑測試" 2>&1); rc=$?
check "note: written under the claude above it" '[ $rc -eq 0 ] && echo "$out" | grep -q 進度記下了 && [ -n "$(ls "$NT/conf/notes" | grep -E "^[0-9]+$")" ]'
out=$(note_sh "$NT/bin/codex" "$KIT" note --json "第一行
目標：修 #12" 2>/dev/null)
check "note --json: the codex above, its folder, two lines" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"tool\"]==\"codex\" and d[\"text\"]==\"第一行\\n目標：修 #12\" and d[\"dir\"].endswith(\"/note/w\") and d[\"at\"]>0"'
out=$(note_sh "$NT/bin/claude" sh -c "\"$KIT\" note \"一\" >/dev/null && \"$KIT\" note && \"$KIT\" note --pid \$PPID --json" 2>&1)
check "note: the agent reads its own back (text and --pid --json)" 'echo "$out" | grep -qx 一 && echo "$out" | grep -q "（剛剛）" && echo "$out" | tail -n 1 | mj /dev/stdin "assert d[\"text\"]==\"一\" and d[\"tool\"]==\"claude\""'
out=$(note_sh "$KIT" note --pid 1 --json 2>/dev/null)
check "note --pid --json: none -> text null" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"text\"] is None and d[\"pid\"]==1"'
out=$(note_sh "$KIT" note --history --json --dir "$NT/w" 2>/dev/null)
check "note --history --json: that folder, newest first, gone agents too" 'printf "%s" "$out" | mj /dev/stdin "n=d[\"notes\"]; assert len(n)==3 and n[0][\"text\"]==\"一\" and n[2][\"text\"].startswith(\"改好\")"'
out=$(note_sh "$KIT" note --history --dir "$NT/w" 2>&1)
check "note --history: for people, two lines indented" 'echo "$out" | grep -qx "  目標：修 #12"'
out=$(note_sh "$KIT" note --history --dir /nowhere 2>&1)
check "note --history: nothing there said so" 'echo "$out" | grep -q 還沒有人寫過進度'
out=$(note_sh "$NT/bin/claude" "$KIT" note "a
b
c" 2>&1); rc=$?
check "note: three lines refused" '[ $rc -ne 0 ] && echo "$out" | grep -q 最多兩行'
out=$(note_sh "$NT/bin/claude" "$KIT" note --json "$(printf "%01100d" 0)" 2>/dev/null); rc=$?
check "note: too long refused (code too-long)" '[ $rc -ne 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"too-long\""'
rm -f "$NT/na"; (cd "$NT/w" && AGENTKIT_CONFIG="$NT/conf" "$KIT" note x --json > "$NT/na" 2>/dev/null &)   # parent gone: nothing above
for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do [ -s "$NT/na" ] && break; sleep 0.25; done
check "note: no agent above -> no-agent" 'mj "$NT/na" "assert d[\"error\"][\"code\"]==\"no-agent\""'
sleep 30 & SP=$!
note_sh "$KIT" note --pid $SP "睡著的" >/dev/null 2>&1
printf 'old start\nclaude\n/x\n1\nold text\n' > "$NT/conf/notes/$SP"
out=$(note_sh "$KIT" note --pid $SP --json 2>/dev/null)
check "note: a reused pid (other start) is not shown" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"text\"] is None"'
kill $SP 2>/dev/null; wait $SP 2>/dev/null
note_sh "$NT/bin/claude" "$KIT" note "z" >/dev/null 2>&1
check "note: notes of gone processes cleared on the next write" '[ ! -e "$NT/conf/notes/$SP" ]'
# what bash said itself: kit-rs's own now, never given back (#357): a pid that is gone, a notes folder that cannot be made (a file there)
mkdir -p "$NT/cf2"; : > "$NT/cf2/notes"; : > "$NT/fall"
o1=$(KIT_RS_LOG=$NT/fall note_sh "$KIT" note --pid $SP "x" 2>&1); r1=$?; o2=$(cd "$NT/w" && KIT_RS_LOG=$NT/fall AGENTKIT_CONFIG="$NT/cf2" "$NT/bin/claude" "$KIT" note "x" 2>&1); r2=$?
check "note: a pid that is gone, a notes folder it cannot write: said by kit-rs, exit 1" '[ $r1 = 1 ] && echo "$o1" | grep -qF "沒有這個程序：$SP" && [ $r2 = 1 ] && echo "$o2" | grep -qF "寫不進 $NT/cf2/notes" && [ ! -s "$NT/fall" ]'
# Codex's sandbox: no ps, so the note goes under its thread; found for the Codex's pid through its newest rollout
TID=01a1d92c-3657-7dc0-8a16-10aed8cdcde4; mkdir -p "$NT/w2" "$HOME/.codex/sessions/2026/11/14"
rm -f "$NT/cx"; (cd "$NT/w2" && CODEX_THREAD_ID=$TID AGENTKIT_CONFIG="$NT/conf" "$KIT" note --json "沙箱裡寫的" > "$NT/cx" 2>/dev/null &)
for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do [ -s "$NT/cx" ] && break; sleep 0.25; done
check "note in Codex's sandbox (no agent found, CODEX_THREAD_ID): kept under its thread" 'mj "$NT/cx" "assert d[\"pid\"] is None and d[\"session\"]==\"$TID\" and d[\"tool\"]==\"codex\" and d[\"text\"]==\"沙箱裡寫的\"" && [ -f "$NT/conf/notes/codex-$TID" ]'
printf '{"type":"session_meta","payload":{"id":"%s","cwd":"%s"},"cwd":"%s"}\n' "$TID" "$NT/w2" "$NT/w2" > "$HOME/.codex/sessions/2026/11/14/rollout-2026-11-14T16-25-03-$TID.jsonl"
(cd "$NT/w2" && exec "$NT/bin/codex" sleep 30) & CXP=$!
sleep 0.5
cxo=$(note_sh "$KIT" note --pid $CXP --json 2>/dev/null)
check "note --pid of that Codex: its thread's note (newest rollout in its folder)" 'printf "%s" "$cxo" | mj /dev/stdin "assert d[\"pid\"]==$CXP and d[\"session\"]==\"$TID\" and d[\"text\"]==\"沙箱裡寫的\""'
out=$(note_sh "$KIT" note --history --json --dir "$NT/w2" 2>/dev/null)
check "note --history: a Codex thread's note has pid null and its session" 'printf "%s" "$out" | mj /dev/stdin "n=d[\"notes\"][0]; assert n[\"pid\"] is None and n[\"session\"]==\"$TID\""'
if [ -n "$PWSH" ]; then
    b=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note --pid $CXP --json 2>/dev/null)
    check "kit.ps1 note --pid of that Codex: the same JSON" '[ "$cxo" = "$b" ] && printf "%s" "$b" | mj /dev/stdin "assert d[\"session\"]==\"$TID\" and d[\"text\"]==\"沙箱裡寫的\""'
    a=$(note_sh "$KIT" note --history --json --dir "$NT/w2" 2>/dev/null); b=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note --history --json --dir "$NT/w2" 2>/dev/null)
    check "kit.ps1 note --history with a Codex thread: the same JSON" '[ "$a" = "$b" ]'
    rm -f "$NT/cx"; (cd "$NT/w2" && CODEX_THREAD_ID=$TID AGENTKIT_CONFIG="$NT/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note --json > "$NT/cx" 2>/dev/null &)
    for i in $(seq 1 40); do [ -s "$NT/cx" ] && break; sleep 0.25; done
    check "kit.ps1 in Codex's sandbox: reads its thread's note" 'mj "$NT/cx" "assert d[\"session\"]==\"$TID\" and d[\"text\"]==\"沙箱裡寫的\""'
fi
kill $CXP 2>/dev/null; wait $CXP 2>/dev/null
if [ -n "$PWSH" ]; then
    out=$(note_sh "$NT/bin/claude" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note --json "PS 寫的
第二行" 2>/dev/null)
    check "kit.ps1 note --json: the same fields" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"tool\"]==\"claude\" and d[\"text\"]==\"PS 寫的\\n第二行\" and d[\"dir\"].endswith(\"/note/w\")"'
    a=$(note_sh "$KIT" note --history --json --dir "$NT/w" 2>/dev/null); b=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note --history --json --dir "$NT/w" 2>/dev/null)
    check "kit.ps1 note --history --json: the same JSON as kit" '[ -n "$a" ] && [ "$a" = "$b" ]'
    a=$(note_sh "$KIT" note --pid 1 --json 2>/dev/null); b=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note --pid 1 --json 2>/dev/null)
    check "kit.ps1 note --pid --json: the same when there is none" '[ "$a" = "$b" ]'
    out=$(note_sh "$NT/bin/claude" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note "a
b
c" 2>&1); rc=$?
    check "kit.ps1 note: three lines refused" '[ $rc -ne 0 ] && echo "$out" | grep -q 最多兩行'
fi

# ---------- kit pending: what an agent or a service waits on its owner for (kind owner in status --json) ----------
PD="$NT/conf/notes/pending"
(cd "$NT/w" && exec "$NT/bin/claude" sleep 600) & CP=$!   # (stopped below: a busy machine can take more than 30 s to get there)
sleep 0.5
out=$(note_sh "$KIT" pending add --no-task t --pid $CP --id core-0001 "要你同意：裝伺服器的 core 0001" 2>&1); rc=$?
check "pending add --pid: kept under its id, tied to that agent" '[ $rc -eq 0 ] && echo "$out" | grep -qF "記下了：core-0001（等到了跑 kit pending done core-0001）" && [ "$(sed -n 2p "$PD/core-0001")" = "$CP" ]'
check "pending add: the agent's process and the ones above it (for finding its terminal)" '[ "$(sed -n 6p "$PD/core-0001" | cut -d" " -f1)" = "$CP" ] && [ "$(sed -n 6p "$PD/core-0001" | wc -w | tr -d " ")" -ge 2 ]'
note_sh "$KIT" pending add --no-task t --keep --id svc "服務在等你：換金鑰" >/dev/null 2>&1
check "pending add --keep: no agent (until kit pending done)" '[ -f "$PD/svc" ] && [ -z "$(sed -n 2p "$PD/svc")" ] && [ "$(sed -n 5p "$PD/svc")" = "服務在等你：換金鑰" ]'
note_sh "$NT/bin/claude" "$KIT" pending add --no-task t --id auto "等一下" >/dev/null 2>&1
check "pending add: tied to the agent above it (the claude that ran it)" 'case "$(sed -n 2p "$PD/auto")" in ""|*[!0-9]*) false;; esac'
sed -i.bak '4s/.*/1000/' "$PD/svc"; rm -f "$PD/svc.bak"
note_sh "$KIT" pending add --no-task t --keep --id svc "服務在等你：換金鑰（第二次）" >/dev/null 2>&1
snap "$NT/conf" > "$T/pd.snap"
out=$(AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json 2>/dev/null); rc=$?
check "status --json: owner items, the agent's gone one not listed, the same id again waits since the first time" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "p=d[\"pending\"]; assert [x[\"id\"] for x in p]==[\"core-0001\",\"svc\"], p; a,b=p; assert a[\"kind\"]==\"owner\" and a[\"pid\"]==$CP and a[\"what\"]==\"要你同意：裝伺服器的 core 0001\" and a[\"dir\"].endswith(\"/note/w\") and a[\"since\"]>1e12 and a[\"machine\"]; assert b[\"pid\"] is None and b[\"since\"]==1000000 and b[\"what\"].endswith(\"（第二次）\")"'
check "status --json: still writes nothing (the gone agent's item is left for kit pending)" 'snap "$NT/conf" | cmp -s - "$T/pd.snap"'
if [ -n "$PWSH" ]; then
    a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$NT/conf" kps status --json 2>/dev/null | at0)
    check "kit.ps1 status --json: the same owner items" '[ -n "$a" ] && [ "$a" = "$b" ]'
    a=$(note_sh "$KIT" pending 2>&1); b=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending 2>&1)
    check "kit.ps1 pending: the same list" '[ "$a" = "$b" ]'
    out=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending add --no-task t --keep --id ps1 "PS 記的" 2>&1); rc=$?
    check "kit.ps1 pending add: the same file kit reads" '[ $rc -eq 0 ] && echo "$out" | grep -qF "記下了：ps1" && AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "assert [x[\"what\"] for x in d[\"pending\"] if x[\"id\"]==\"ps1\"]==[\"PS 記的\"]"'
    out=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending done ps1 2>&1)
    check "kit.ps1 pending done" 'echo "$out" | grep -qF "拿掉了：ps1" && [ ! -e "$PD/ps1" ]'
    out=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending add --no-task t --id ../x y 2>&1); rc=$?
    check "kit.ps1 pending add: a bad id refused" '[ $rc -ne 0 ] && echo "$out" | grep -q 用法'
fi
out=$(note_sh "$KIT" pending 2>&1)
check "pending: lists what waits; the gone agent's item removed" 'echo "$out" | grep -E "core-0001：要你同意：裝伺服器的 core 0001（(剛剛|[0-9]+ 分鐘前)，" | grep -qF "/note/w）" && echo "$out" | grep -qF "svc：服務在等你：換金鑰（第二次）" && [ ! -e "$PD/auto" ]'
out=$(note_sh "$KIT" pending done svc 2>&1); o2=$(note_sh "$KIT" pending done svc 2>&1); rc=$?
check "pending done: removed; again: says there is none (not an error)" 'echo "$out" | grep -qF "拿掉了：svc" && [ ! -e "$PD/svc" ] && [ $rc -eq 0 ] && echo "$o2" | grep -qF "沒有 svc 這一項"'
out=$(note_sh "$KIT" pending add --no-task t --id ../x y 2>&1); rc=$?; o2=$(note_sh "$KIT" pending add --no-task t --keep --pid 1 y 2>&1); r2=$?
o3=$(note_sh "$KIT" pending add --no-task t --keep "$(printf "%0301d" 0)" 2>&1); r3=$?
check "pending add: a bad id, --keep with --pid, too long: refused" '[ $rc -ne 0 ] && echo "$out" | grep -q 用法 && [ $r2 -ne 0 ] && echo "$o2" | grep -q 用法 && [ $r3 -ne 0 ] && echo "$o3" | grep -q 太長'
pkill -P $CP 2>/dev/null; kill $CP 2>/dev/null; wait $CP 2>/dev/null
out=$(AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json 2>/dev/null)
check "status --json: the agent gone, its item not listed" 'echo "$out" | grep -qxF "  \"pending\": [],"'
out=$(note_sh "$KIT" pending 2>&1)
check "pending: nothing waits, said so" 'echo "$out" | grep -qF "沒有在等你的事" && [ -z "$(ls "$PD")" ]'

# a tab and its agent (kit 0.21.0, kit api 1.26): notes and waits carry them; a wait with an agent outlives the process
mkdir -p "$NT/conf/tabs/t7" "$NT/conf/tabs/t8"; printf 'agent\tqa\n' > "$NT/conf/tabs/t7/tab.tsv"; printf 'agent\tdev\n' > "$NT/conf/tabs/t8/tab.tsv"
out=$(note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" note --json "角色的進度" 2>/dev/null)
check "note: Herdr's terminal and its agent, in the note" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"tab\"]==\"t7\" and d[\"agent\"]==\"qa\""'
out=$(note_sh env KIT_TAB=t8 HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" note --json "x" 2>/dev/null)
check "note: kit open's tab first, and that tab's agent" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"tab\"]==\"t8\" and d[\"agent\"]==\"dev\""'
out=$(note_sh "$KIT" note --history --agent qa --json 2>/dev/null); o2=$(note_sh "$KIT" note --history --agent qa 2>&1)
check "note --history --agent: what that agent wrote, in any tab or folder" 'printf "%s" "$out" | mj /dev/stdin "n=d[\"notes\"]; assert d[\"agent\"]==\"qa\" and [x[\"text\"] for x in n]==[\"角色的進度\"] and n[0][\"tab\"]==\"t7\"" && echo "$o2" | grep -q "格子 t7，qa"'
note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" pending add --no-task t "要你同意：上線" --id r1 >/dev/null 2>&1
note_sh env HC_TERMINAL_ID=t9 "$NT/bin/claude" "$KIT" pending add --no-task t "要你同意：別的" --id r2 >/dev/null 2>&1
out=$(note_sh "$KIT" pending 2>&1); AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json > "$T/note-status.json" 2>/dev/null
check "pending: a wait with an agent stays when its process is gone; one without goes" 'echo "$out" | grep -q "^r1：要你同意：上線（.*，qa" && ! echo "$out" | grep -q "^r2" && mj "$T/note-status.json" "p=[x for x in d[\"pending\"] if x[\"id\"]==\"r1\"][0]; assert p[\"tab\"]==\"t7\" and p[\"agent\"]==\"qa\""'
if [ -n "$PWSH" ]; then
    a=$(note_sh "$KIT" note --history --agent qa --json 2>/dev/null); b=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note --history --agent qa --json 2>/dev/null)
    AGENTKIT_CONFIG="$NT/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" status --json > "$T/note-status-ps.json" 2>/dev/null
    check "kit.ps1 note --history --agent, status --json: the same tab and agent" '[ -n "$a" ] && [ "$a" = "$b" ] && mj "$T/note-status-ps.json" "p=[x for x in d[\"pending\"] if x[\"id\"]==\"r1\"][0]; assert p[\"tab\"]==\"t7\" and p[\"agent\"]==\"qa\""'
    out=$(note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note --json "PS 角色" 2>/dev/null)
    check "kit.ps1 note: Herdr's terminal and its agent" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"tab\"]==\"t7\" and d[\"agent\"]==\"qa\""'
fi
# choices and the owner's answer (kit 0.22.0, kit api 1.27): kept in decisions.log, told to the tab with hc send, removed
FHC="$NT/fakehc"; mkdir -p "$FHC"
printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\n' "$FHC" > "$FHC/hc"; chmod +x "$FHC/hc"
note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" pending add --no-task t "要你同意：上線哪一台" --id q1 --choice "正式站" --choice " 測試站 " >/dev/null 2>&1
out=$(note_sh "$KIT" pending 2>&1); AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json > "$T/note-q.json" 2>/dev/null
check "pending add --choice: listed, and choices in status --json ([] without)" 'echo "$out" | grep -qxF "  選項：正式站｜測試站" && [ "$(sed -n 9,10p "$PD/q1")" = "$(printf "正式站\n測試站")" ] && mj "$T/note-q.json" "p={x[\"id\"]: x for x in d[\"pending\"]}; assert p[\"q1\"][\"choices\"]==[\"正式站\",\"測試站\"] and p[\"r1\"][\"choices\"]==[], p"'
o1=$(note_sh "$KIT" pending add --no-task t --keep x --choice 1 --choice 2 --choice 3 --choice 4 --choice 5 --choice 6 --choice 7 2>&1); r1=$?
o2=$(note_sh "$KIT" pending add --no-task t --keep x --choice "$(printf "%081d" 0)" 2>&1); r2=$?
check "pending add --choice: more than 6, or one too long: refused" '[ $r1 -ne 0 ] && echo "$o1" | grep -q "最多 6 個" && [ $r2 -ne 0 ] && echo "$o2" | grep -q 太長'
out=$(note_sh env PATH="$FHC:$PATH" "$KIT" pending answer q1 正式站 --json 2>/dev/null); rc=$?
check "pending answer: decisions.log, hc send to its tab, the item removed, --json" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "u=d.pop(\"undo\"); f=d.pop(\"from\"); d.pop(\"host\"); d.pop(\"tab\"); assert u>1e12 and f==\"terminal\" and d=={\"id\":\"q1\",\"answer\":\"正式站\",\"sent\":True}, d" && [ "$(cat "$FHC/log")" = "send t7 [你的回答] 要你同意：上線哪一台：正式站" ] && [ "$(tail -n 1 "$NT/conf/decisions.log" | cut -f 2-4,6,7)" = "$(printf "q1\t要你同意：上線哪一台\t正式站\tt7\tqa")" ] && [ ! -e "$PD/q1" ]'
note_sh "$KIT" pending add --no-task t --keep --id q3 "要你同意：刪掉舊的" >/dev/null 2>&1
out=$(note_sh "$KIT" pending answer q3 --json -- -先不要 --json 2>/dev/null); rc=$?
check "pending answer ID -- TEXT (the phone app): the answer may start with -, sent false without a tab" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "u=d.pop(\"undo\"); f=d.pop(\"from\"); d.pop(\"host\"); d.pop(\"tab\"); assert u>1e12 and f==\"terminal\" and d=={\"id\":\"q3\",\"answer\":\"-先不要 --json\",\"sent\":False}, d" && [ "$(tail -n 1 "$NT/conf/decisions.log" | cut -f 2-4)" = "$(printf "q3\t要你同意：刪掉舊的\t-先不要 --json")" ] && [ ! -e "$PD/q3" ]'
out=$(note_sh "$KIT" pending answer q1 again --json 2>/dev/null); rc=$?
check "pending answer: an id not there: not_found" '[ $rc -ne 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\""'
note_sh "$KIT" pending add --no-task t --keep --id q5 "要你同意：長的" >/dev/null 2>&1
long=$(printf 'x%.0s' $(seq 301))
out=$(note_sh "$KIT" pending answer q5 "$long" --json 2>/dev/null); rc=$?
check "pending answer: longer than 300 bytes: too-long, the item kept" '[ $rc -ne 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"too-long\"" && [ -e "$PD/q5" ]'
if [ -n "$PWSH" ]; then
    out=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending answer q5 "$long" --json 2>/dev/null); rc=$?
    check "kit.ps1 pending answer: longer than 300 bytes: too-long" '[ $rc -ne 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"too-long\"" && [ -e "$PD/q5" ]'
fi
note_sh "$KIT" pending done q5 >/dev/null 2>&1
if [ -n "$PWSH" ]; then
    note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending add --no-task t "要你同意：哪一個" --id q2 --choice 甲 --choice 乙 >/dev/null 2>&1
    a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$NT/conf" kps status --json 2>/dev/null | at0)
    o1=$(note_sh "$KIT" pending 2>&1); o2=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending 2>&1)
    check "kit.ps1 pending add --choice: the same file, status --json and list" '[ "$(sed -n 9,10p "$PD/q2")" = "$(printf "甲\n乙")" ] && [ -n "$a" ] && [ "$a" = "$b" ] && [ "$o1" = "$o2" ] && echo "$o2" | grep -qxF "  選項：甲｜乙"'
    out=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending answer q2 都不要，先等等 --json 2>/dev/null); rc=$?
    check "kit.ps1 pending answer: hc fails: still kept in decisions.log and removed, sent false" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "u=d.pop(\"undo\"); f=d.pop(\"from\"); d.pop(\"host\"); d.pop(\"tab\"); assert u>1e12 and f==\"terminal\" and d=={\"id\":\"q2\",\"answer\":\"都不要，先等等\",\"sent\":False}, d" && [ "$(tail -n 1 "$NT/conf/decisions.log" | cut -f 2-4,6,7)" = "$(printf "q2\t要你同意：哪一個\t都不要，先等等\tt7\tqa")" ] && [ ! -e "$PD/q2" ]'
    note_sh "$KIT" pending add --no-task t --keep --id q4 "要你同意：刪掉" >/dev/null 2>&1
    out=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending answer q4 --json -- -先不要 --json 2>/dev/null); rc=$?
    check "kit.ps1 pending answer ID -- TEXT: the answer may start with -" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "u=d.pop(\"undo\"); f=d.pop(\"from\"); d.pop(\"host\"); d.pop(\"tab\"); assert u>1e12 and f==\"terminal\" and d=={\"id\":\"q4\",\"answer\":\"-先不要 --json\",\"sent\":False}, d" && [ ! -e "$PD/q4" ]'
    out=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending answer q2 x --json 2>/dev/null); rc=$?
    check "kit.ps1 pending answer: an id not there: not_found" '[ $rc -ne 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\""'
fi
# signed decisions (kit 0.28.0, kit api 1.34): pending add --sign, answer --sig, kit decisions verify. A P-256 key made
# with openssl signs like herdr-sign (DER, base64), so the openssl path is tested without the Secure Enclave; on the Mac
# herdr-sign's --test-key too. NOHS: PATH without herdr-sign (kit then verifies with openssl)
NOHS=$(printf '%s\n' "$PATH" | tr : '\n' | while IFS= read -r d; do [ -x "$d/herdr-sign" ] || printf '%s:' "$d"; done)
SPUB="$HOME/.config/herdr-app/sign/pub.txt"; DL="$NT/conf/decisions.log"
A0=$(date +%s); A1=$((A0 + 50)); A2=$((A0 + 200))   # (a signed answer more than 10 minutes off now is refused, #177)
check "openssl is here (the signature tests need it)" 'command -v openssl >/dev/null'
if command -v openssl >/dev/null; then
    openssl ecparam -name prime256v1 -genkey -noout -out "$T/sk.pem" 2>/dev/null
    pub=$(openssl ec -in "$T/sk.pem" -pubout -outform DER 2>/dev/null | tail -c 65 | openssl base64 -A)
    sgn() { printf 'herdr-decision-v1\n%s\n%s\n%s\n%s\n%s\n%s' "$@" | openssl dgst -sha256 -sign "$T/sk.pem" | openssl base64 -A; }
    note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" pending add --no-task t "要你同意：買 100 股" --id s1 --choice 買 --choice 不買 --sign >/dev/null 2>&1
    out=$(note_sh "$KIT" pending 2>&1); AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json > "$T/note-s.json" 2>/dev/null
    check "pending add --sign: a TAB sign line after the choices, sign in status --json (last; false without), said in the list" '[ "$(sed -n 9,11p "$PD/s1")" = "$(printf "買\n不買\n\tsign")" ] && mj "$T/note-s.json" "p={x[\"id\"]: x for x in d[\"pending\"]}; assert p[\"s1\"][\"sign\"] is True and p[\"s1\"][\"choices\"]==[\"買\",\"不買\"] and list(p[\"s1\"])[-15:]==[\"sign\",\"fyi\",\"say\",\"in\",\"blocking\",\"default\",\"auto_at\",\"pages\",\"steps\",\"check\",\"check_result\",\"then\",\"task_title\",\"task_channel\",\"no_task\"] and p[\"r1\"][\"sign\"] is False, p" && echo "$out" | grep -A2 "^s1：" | grep -qxF "  要按指紋簽（手機或 Mac）"'
    out=$(note_sh env PATH="$FHC:$PATH" "$KIT" pending answer s1 買 --json 2>/dev/null); rc=$?
    o2=$(note_sh "$KIT" pending answer s1 買 --at ${A0} --json 2>/dev/null); r2=$?
    check "pending answer of a --sign item without --sig: need-sig, the item kept, nothing sent; --at without --sig: usage" '[ $rc -ne 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"need-sig\" and \"指紋\" in d[\"error\"][\"message\"]" && [ -e "$PD/s1" ] && ! grep -q "買" "$FHC/log" && [ $r2 -ne 0 ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\""'
    note_sh "$KIT" pending sign-message s1 買 --at ${A0} --host mac1 > "$T/sm" 2>/dev/null; r1=$?
    out=$(note_sh "$KIT" pending sign-message s1 " 買 " --at ${A0} --host mac1 --json 2>/dev/null); rc=$?
    check "pending sign-message (kit api 1.35): the exact message to sign (no newline at the end); --json: message, at, host; the item kept" '[ $r1 -eq 0 ] && printf "herdr-decision-v1\ns1\n-\n要你同意：買 100 股\n買\n${A0}\nmac1" | cmp -s - "$T/sm" && [ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"message\":open(\"$T/sm\",encoding=\"utf-8\").read(),\"at\":${A0},\"host\":\"mac1\"}, d" && [ -e "$PD/s1" ]'
    sig=$(openssl dgst -sha256 -sign "$T/sk.pem" < "$T/sm" | openssl base64 -A)        # what herdr-sign signs: sign-message's output
    mkdir -p "${SPUB%/*}"; echo "$pub" > "$SPUB"     # the App's pub.txt: not trusted for an answer (an agent can write it, t1h)
    n0=$(wc -l < "$DL" 2>/dev/null || echo 0)
    o1=$(note_sh env PATH="$NOHS" "$KIT" pending answer s1 買 --sig "$sig" --at ${A0} --host mac1 --json 2>/dev/null); r1=$?
    o2=$(note_sh env PATH="$NOHS" "$KIT" pending answer s1 買 --sig AAAA --at ${A0} --host mac1 --json 2>/dev/null); r2=$?
    check "pending answer --sig (#177, t1h): only root's pinned key counts; none here: refused (no-pub), signed right with the App's pub.txt here or made up (AAAA); nothing kept" '[ -f /etc/herdr/decision-sign.pub ] || { [ $r1 -ne 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"no-pub\"" && [ $r2 -ne 0 ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"no-pub\"" && [ -e "$PD/s1" ] && [ "$(wc -l < "$DL" 2>/dev/null || echo 0)" = "$n0" ]; }'
    rm -f "$SPUB"; note_sh "$KIT" pending done s1 >/dev/null 2>&1
    printf '%s\ts1\t要你同意：買 100 股\t買\tmac1\tt7\t\t-\t%s\tterminal\t\n' "$A0" "$sig" >> "$DL"   # (as kit keeps a signed answer: what verify reads)
    TK2=$(note_sh "$KIT" task new "簽章測試" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    note_sh "$KIT" pending add --keep --id s2 --task "$TK2" --sign "要你同意：換金鑰" >/dev/null 2>&1
    TN2=$(AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "print([x[\"task\"] for x in d[\"pending\"] if x[\"id\"]==\"s2\"][0] or \"-\")")
    note_sh "$KIT" pending done s2 >/dev/null 2>&1
    printf '%s\ts2\t要你同意：換金鑰\t好\tmac1\t\t\t%s\t%s\tterminal\t\n' "$A1" "$TN2" "$(sgn s2 "$TN2" "要你同意：換金鑰" 好 ${A1} mac1)" >> "$DL"
    out=$(note_sh env PATH="$NOHS" "$KIT" decisions verify --pub "$pub" --json 2>/dev/null); rc=$?
    o2=$(note_sh env PATH="$NOHS" "$KIT" decisions verify --pub "$pub" 2>&1); r2=$?
    check "decisions verify (openssl): the signed lines only (one asked in a task: its number signed), all good: exit 0" '[ -n "$TK2" ] && [ "$TN2" = "$TK2" ] && [ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"pinned\":False,\"checked\":2,\"ok\":2,\"bad\":[]}, d" && [ $r2 -eq 0 ] && [ "$o2" = "簽過的決定 2 筆：對 2 筆" ]'
    other=$(openssl ecparam -name prime256v1 -genkey -noout 2>/dev/null | openssl ec -pubout -outform DER 2>/dev/null | tail -c 65 | openssl base64 -A)
    printf '%s\r\n\n%s\n' "$other" "$pub" > "$T/two.pub"   # two keys (the Mac's, the phone's), one a line: either one
    m3=$(note_sh env PATH="$NOHS" "$KIT" decisions verify --pub "@$T/two.pub" --json 2>/dev/null); rm3=$?
    check "decisions verify --pub @file with two keys, one a line (t1h): each line checked against both, all good" '[ $rm3 -eq 0 ] && printf "%s" "$m3" | mj /dev/stdin "assert d[\"checked\"]==2 and d[\"ok\"]==2, d"'
    cp "$DL" "$T/dl.good"
    tail -n 2 "$DL" | head -n 1 | sed "s/	買	mac1/	不買	mac1/" >> "$DL"
    printf '1765000100\ts3\t要你同意：下單\t下\tmac1\t\t\t-\t\n' >> "$DL"
    out=$(note_sh env PATH="$NOHS" "$KIT" decisions verify --pub "$pub" --json 2>/dev/null); rc=$?
    o2=$(note_sh env PATH="$NOHS" "$KIT" decisions verify --pub "$pub" 2>&1); r2=$?
    check "decisions verify: an answer changed: bad; no signature: missing; exit 1, each listed" '[ $rc -ne 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"checked\"]==4 and d[\"ok\"]==2 and [(x[\"id\"],x[\"why\"],x[\"answer\"],x[\"at\"],x[\"host\"]) for x in d[\"bad\"]]==[(\"s1\",\"bad\",\"不買\",${A0}000,\"mac1\"),(\"s3\",\"missing\",\"下\",1765000100000,\"mac1\")], d" && [ $r2 -ne 0 ] && echo "$o2" | grep -q "^簽章不對：s1（.*，mac1）要你同意：買 100 股 → 不買$" && echo "$o2" | grep -q "^沒有簽章：s3（" && echo "$o2" | grep -qxF "簽過的決定 4 筆：對 2 筆，不對或沒簽 2 筆"'
    o1=$(note_sh "$KIT" decisions verify --json 2>/dev/null); r1=$?
    o3=$(note_sh "$KIT" decisions verify --pub abc --json 2>/dev/null); r3=$?
    mkdir "$T/nov"; for x in bash cat git dirname readlink; do ln -s "$(command -v $x)" "$T/nov/$x"; done   # (what unix/kit finds kit-rs with; no herdr-sign, no openssl)
    o4=$(note_sh env PATH="$T/nov" /bin/bash "$KIT" decisions verify --pub "$pub" --json 2>/dev/null); r4=$?
    check "decisions verify: no key (no-pub), a bad key (usage), nothing to verify with (no-verifier): refused" '{ [ -f /etc/herdr/decision-sign.pub ] || { [ $r1 -ne 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"no-pub\""; }; } && [ $r3 -ne 0 ] && printf "%s" "$o3" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && [ $r4 -ne 0 ] && printf "%s" "$o4" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"no-verifier\" and \"這台不能驗\" in d[\"error\"][\"message\"]"'
    if [ -n "$PWSH" ]; then
        a=$(note_sh "$KIT" decisions verify --pub "$pub" --json 2>/dev/null); ra=$?; b=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" decisions verify --pub "$pub" --json 2>/dev/null); rb=$?
        o1=$(note_sh env PATH="$NOHS" "$KIT" decisions verify --pub "$pub" 2>&1); o2=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" decisions verify --pub "$pub" 2>&1)
        check "kit.ps1 decisions verify (.NET's ECDsa): the same JSON, text and exit" '[ $ra -ne 0 ] && [ $rb -ne 0 ] && [ -n "$a" ] && [ "$a" = "$b" ] && [ "$o1" = "$o2" ]'
        cp "$T/dl.good" "$DL"
        note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending add --no-task t "要你同意：買 100 股" --id s1 --choice 買 --choice 不買 --sign >/dev/null 2>&1
        a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$NT/conf" kps status --json 2>/dev/null | at0)
        o1=$(note_sh "$KIT" pending 2>&1); o2=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending 2>&1)
        out=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending answer s1 買 --json 2>/dev/null); rc=$?
        note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending sign-message s1 買 --at ${A0} --host mac1 > "$T/sm2" 2>/dev/null
        check "kit.ps1 pending sign-message: the same bytes" 'cmp -s "$T/sm" "$T/sm2"'
        # one check each, so a red says which part (12/7: the joined check went red once on home-ci with no clue)
        check "kit.ps1 pending add --sign: the same file" '[ "$(sed -n 9,11p "$PD/s1")" = "$(printf "買\n不買\n\tsign")" ]'
        check "kit.ps1 pending add --sign: the same status --json" '[ -n "$a" ] && [ "$a" = "$b" ]'; [ "$a" = "$b" ] || { printf '%s\n' "$a" > "$T/st.sh"; printf '%s\n' "$b" > "$T/st.ps"; diff "$T/st.sh" "$T/st.ps" | head -8 >&2; }
        check "kit.ps1 pending add --sign: the same list" '[ "$o1" = "$o2" ]'; [ "$o1" = "$o2" ] || { printf '%s\n' "$o1" > "$T/ls.sh"; printf '%s\n' "$o2" > "$T/ls.ps"; diff "$T/ls.sh" "$T/ls.ps" | head -8 >&2; }
        check "kit.ps1 pending answer --sign without --sig: need-sig" '[ $rc -ne 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"need-sig\""'
        o1=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending answer s1 買 --sig "$sig" --at ${A0} --host mac1 --json 2>/dev/null); r1=$?
        check "kit.ps1 pending answer --sig: only root's pinned key; none here: refused (no-pub)" '[ -f /etc/herdr/decision-sign.pub ] || { [ $r1 -ne 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"no-pub\""; }'
        cp "$T/dl.good" "$DL"; m4=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" decisions verify --pub "@$T/two.pub" --json 2>/dev/null)
        check "kit.ps1 decisions verify --pub @file with two keys: the same as kit" '[ -n "$m4" ] && [ "$m4" = "$m3" ]'
    fi
    if command -v herdr-sign >/dev/null 2>&1; then                     # the Mac: herdr-sign's software key, never the Secure Enclave
        herdr-sign --test-key "$T/hk" init >/dev/null 2>&1
        mkdir -p "$NT/conf2/notes"; cp -R "$NT/conf/tabs" "$NT/conf2/" 2>/dev/null
        h2() { ( cd "$NT/w" && AGENTKIT_CONFIG="$NT/conf2" "$@" ); }
        hs=$(dec() { printf 'herdr-decision-v1\nh1\n-\n要你同意：下單\n下\n%s\nmac1' "$A2"; }; dec | herdr-sign --test-key "$T/hk" sign 2>/dev/null)
        printf '%s\th1\t要你同意：下單\t下\tmac1\t\t\t-\t%s\tterminal\t\n%s\th1\t要你同意：下單\t不下\tmac1\t\t\t-\t%s\tterminal\t\n' "$A2" "$hs" "$A2" "$hs" > "$NT/conf2/decisions.log"
        o3=$(h2 "$KIT" decisions verify --pub "@$T/hk.pub" --json 2>/dev/null); r3=$?
        check "herdr-sign (--test-key): verify takes the right answer, not the changed one" '[ $r3 -ne 0 ] && printf "%s" "$o3" | mj /dev/stdin "assert d[\"checked\"]==2 and d[\"ok\"]==1 and [x[\"answer\"] for x in d[\"bad\"]]==[\"不下\"], d"'
    fi
fi
# ---------- 看就好 (--fyi) and taking an answer back within 10 seconds; note --page: agent-page's status.json from kit (kit 0.32.0, kit api 1.46) ----------
: > "$FHC/log"
note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" pending add --no-task t "看一下報告" --id f1 --keep --fyi >/dev/null 2>&1
o1=$(note_sh "$KIT" pending 2>&1); AGENTKIT_CONFIG="$NT/conf" "$KIT" status --json > "$T/note-f.json" 2>/dev/null
o2=$(note_sh "$KIT" pending add --no-task t --keep x --fyi --sign 2>&1); r2=$?
check "pending add --fyi: a TAB fyi line, fyi true in status --json (false without), 看就好 in the list; --fyi with --sign refused" '[ "$(sed -n 9p "$PD/f1")" = "$(printf "\tfyi")" ] && mj "$T/note-f.json" "p={x[\"id\"]: x for x in d[\"pending\"]}; assert p[\"f1\"][\"fyi\"] is True and p[\"r1\"][\"fyi\"] is False, p" && echo "$o1" | grep -A1 "^f1：" | grep -qxF "  看就好" && [ $r2 -ne 0 ]'
o1=$(note_sh env PATH="$FHC:$PATH" "$KIT" pending answer f1 看過了 --json 2>/dev/null)
o2=$(note_sh env PATH="$FHC:$PATH" "$KIT" pending undo f1 --json 2>/dev/null); r2=$?
o3=$(note_sh "$KIT" pending undo f1 2>&1); r3=$?
check "pending undo: within 10 s the item back, a 收回 line in decisions.log, the tab told; again: not_found" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"undo\"]>1e12" && [ $r2 -eq 0 ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"from\"]==\"terminal\" and [d[k] for k in (\"id\",\"undone\",\"sent\")]==[\"f1\",\"看過了\",True], d" && [ -f "$PD/f1" ] && [ "$(sed -n 9p "$PD/f1")" = "$(printf "\tfyi")" ] && [ "$(tail -n 2 "$NT/conf/decisions.log" | cut -f 2,4 | tr "\t\n" "|;")" = "f1|看過了;f1|收回：看過了;" ] && tail -n 1 "$FHC/log" | grep -qxF "send t7 [收回回答] 看一下報告：剛才回的「看過了」不算，題目回到等站長" && [ $r3 -ne 0 ] && echo "$o3" | grep -q "沒有剛回答的"'
note_sh "$KIT" pending answer f1 看過了 >/dev/null 2>&1; sed -i.bak 1s/.*/1000/ "$PD/.answered/f1"
o1=$(note_sh "$KIT" pending undo f1 --json 2>/dev/null); r1=$?
check "pending undo: after 10 s too-late, the item stays answered" '[ $r1 -ne 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"too-late\"" && [ ! -e "$PD/f1" ]'
# where an answer came from: --from (else KIT_ANSWER_FROM, else terminal), this machine, the tab it ran in; kit pending --json: answered
note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" pending add --no-task t "要你同意：換金鑰" --id k1 --keep >/dev/null 2>&1
o1=$(note_sh env HC_TERMINAL_ID=t3 "$KIT" pending answer k1 你自己決定 --from phone --json 2>/dev/null)
o2=$(note_sh "$KIT" pending answer k1 x --from fax 2>&1); r2=$?
note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" pending add --no-task t "要你同意：再一題" --id k2 --keep >/dev/null 2>&1
note_sh env KIT_ANSWER_FROM=desktop "$KIT" pending answer k2 好 >/dev/null 2>&1; o3=$(note_sh "$KIT" pending --json 2>/dev/null)
check "pending answer --from: kept in decisions.log (fields 10, 11; 8, 9 empty), events.tsv (from, host), --json; KIT_ANSWER_FROM; a bad one: usage; pending --json: answered, newest first" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"from\"]==\"phone\" and d[\"tab\"]==\"t3\" and d[\"host\"]" && [ "$(grep "	k1	" "$NT/conf/decisions.log" | cut -f 8-11)" = "$(printf "\t\tphone\tt3")" ] && grep "	ask	k1	answered	" "$NT/conf/notes/tasks/events.tsv" | cut -f 7,8 | grep -qx "t3	phone" && [ $r2 -ne 0 ] && echo "$o2" | grep -q "只能是 desktop" && printf "%s" "$o3" | mj /dev/stdin "a=d[\"answered\"]; assert [(x[\"id\"],x[\"from\"],x[\"by\"]) for x in a[:2]]==[(\"k2\",\"desktop\",None),(\"k1\",\"phone\",\"t3\")] and a[1][\"question\"]==\"要你同意：換金鑰\" and a[1][\"signed\"] is False and \"pending\" in d, a"'
# --say/--in: the exact sentence you type and where; --blocking: 卡住上線, listed first (kit 0.32.8, kit api 1.55)
note_sh "$KIT" pending add --no-task t --keep --id a0 "要你看：舊的" >/dev/null 2>&1; sed -i.bak 4s/.*/1000/ "$PD/a0"; rm -f "$PD/a0.bak"
note_sh "$KIT" pending add --no-task t --by-hand t --keep --id s1 "要你同意：推 ci" --say "允許 kit push" --in home/t2 --blocking >/dev/null 2>&1
note_sh "$KIT" pending add --no-task t --by-hand t --keep --id a2 "要你同意：第二個" --say "  好  " >/dev/null 2>&1
o1=$(note_sh "$KIT" pending 2>&1); o3=$(note_sh "$KIT" pending --json 2>/dev/null)
e1=$(note_sh "$KIT" pending add --no-task t --by-hand t --keep x --in t2 2>&1); r1=$?; e2=$(note_sh "$KIT" pending add --no-task t --by-hand t --keep x --say a --in a/b/c 2>&1); r2=$?
e3=$(note_sh "$KIT" pending add --no-task t --by-hand t --keep x --say "$(printf "%0301d" 0)" 2>&1); r3=$?
check "pending add --say --in --blocking: TAB lines, --json say/in/blocking (null, false without), 卡住上線 first then 不急 newest first, 到 <格> 打：; --in alone, a bad --in, a long --say: refused" '[ "$(sed -n 9,11p "$PD/s1")" = "$(printf "\tsay\t允許 kit push\n\tin\thome/t2\n\tblocking")" ] && printf "%s" "$o3" | mj /dev/stdin "p={x[\"id\"]: x for x in d[\"pending\"]}; assert [(p[k][\"say\"], p[k][\"in\"], p[k][\"blocking\"]) for k in (\"s1\",\"a2\",\"a0\")]==[(\"允許 kit push\",\"home/t2\",True),(\"好\",None,False),(None,None,False)], p" && [ "$(printf "%s\n" "$o1" | grep -v "^  " | sed "s/：.*//" | grep -E "^(【|s1$|a2$|a0$)" | tr "\n" " ")" = "【卡住上線】 s1 【不急】 a2 a0 " ] && printf "%s\n" "$o1" | grep -A1 "^s1：" | grep -qxF "  到 home/t2 打：允許 kit push" && printf "%s\n" "$o1" | grep -A1 "^a2：" | grep -qxF "  打：好" && [ $r1 -ne 0 ] && [ $r2 -ne 0 ] && echo "$e2" | grep -q "^kit: --in 只能是" && [ $r3 -ne 0 ] && echo "$e3" | grep -q 太長'
if [ -n "$PWSH" ]; then
    b=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending 2>&1)
    note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending add --no-task t --by-hand t --keep --id p1 "PS 卡住" --say "允許 kit push" --in home/t2 --blocking >/dev/null 2>&1
    e1=$(note_sh "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending add --no-task t --by-hand t --keep x --say a --in a/b/c 2>&1); r1=$?
    check "kit.ps1 pending --say --in --blocking: the same list, the same lines, a bad --in refused" '[ "$b" = "$o1" ] && [ "$(sed -n 9,11p "$PD/p1")" = "$(sed -n 9,11p "$PD/s1")" ] && [ $r1 -ne 0 ] && [ "$e1" = "$e2" ]'
    note_sh "$KIT" pending done p1 >/dev/null 2>&1
fi
for x in a0 s1 a2; do note_sh "$KIT" pending done $x >/dev/null 2>&1; done
AP="$HOME/.config/herdr-app/mods/agent-page"; mkdir -p "$AP"; : > "$AP/main.js"
note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" pending add --no-task t "要你看：第二題" --id f2 --keep >/dev/null 2>&1
mkdir -p "$AP/.pages/t9"; echo '{"title": "手寫的"}' > "$AP/.pages/t9/status.json"
note_sh env HC_TERMINAL_ID=t9 "$NT/bin/claude" "$KIT" note "手寫的不蓋掉" >/dev/null 2>&1
o1=$(note_sh env HC_TERMINAL_ID=t7 "$NT/bin/claude" "$KIT" note "做 page；下一步 驗證
目標：進度一份" 2>&1)
check "note: in a Herdr tab, agent-page's status.json written from kit (by kit, its pending items, the note in doing, the goal its title); one written by hand: left" '[ "$(cat "$AP/.pages/t9/status.json")" = "{\"title\": \"手寫的\"}" ] && mj "$AP/.pages/t7/status.json" "assert d[\"by\"]==\"kit\" and d[\"title\"]==\"目標：進度一份\" and d[\"doing\"][0][\"text\"]==\"做 page；下一步 驗證\" and \"kit pending answer f2 …\" in [w[\"cmd\"] for w in d[\"waiting\"]] and d[\"todo\"]==[] and d[\"done\"]==[] and d[\"updated\"][-3]==\":\", d"'
o1=$(note_sh env HC_TERMINAL_ID=t9 "$NT/bin/claude" "$KIT" note --page --json 2>/dev/null); r1=$?
o2=$(note_sh "$KIT" note --page --history 2>&1); r2=$?
check "note --page: forced over one written by hand; --page with --history: usage" '[ $r1 -eq 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d[\"file\"].endswith(\"/.pages/t9/status.json\")" && mj "$AP/.pages/t9/status.json" "assert d[\"by\"]==\"kit\" and d[\"waiting\"]==[]" && [ $r2 -ne 0 ]'
note_sh "$KIT" pending done f2 >/dev/null 2>&1
note_sh "$KIT" pending done r1 >/dev/null 2>&1
finish
