#!/usr/bin/env bash
# kit task, continued from tests/sh/task5.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
ev() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$@" ); }
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
# ---------- a reviewer's "<sha> 給過" on the card (say: reply, fyi, hc): the action waiting review:<sha> woken as kit event review would (#152 action 30) ----------
RV="$T/rvsay"
rvq() { # rvq KIT... : cards each with an action waiting review:abcdef1234, a reviewer says something; per card its met/reviewed lines, then what was said, then events.tsv
    rm -rf "$RV"; mkdir -p "$RV/conf/tabs/t31" "$RV/conf/tabs/t32" "$RV/w"; printf 'agent\trv\n' > "$RV/conf/tabs/t31/tab.tsv"; printf 'agent\trvw\n' > "$RV/conf/tabs/t32/tab.tsv"
    ( cd "$RV/w"; export AGENTKIT_CONFIG="$RV/conf" PATH="$FHC:$PATH"
      for i in 1 2 3 4 5 6 7 8; do HC_TERMINAL_ID=t31 "$@" task new "審查 $i" >/dev/null 2>&1; HC_TERMINAL_ID=t31 "$@" task take $i >/dev/null 2>&1; HC_TERMINAL_ID=t31 "$@" task act $i "等審查" --wait review:abcdef1234 >/dev/null 2>&1; done
      HC_TERMINAL_ID=t31 "$@" task act 3 "等另一個" --wait review:1234567aa >/dev/null 2>&1; HC_TERMINAL_ID=t31 "$@" task set 6 reviewed abcdef1234 >/dev/null 2>&1
      { HC_TERMINAL_ID=t32 "$@" task say 1 "abcdef12 給過，可以發"; HC_TERMINAL_ID=t32 "$@" task say 2 "ABCDEF12 要改：少了測試"
        HC_TERMINAL_ID=t32 "$@" task say 3 "abcdef12 和 1234567aa 都給過"; HC_TERMINAL_ID=t32 "$@" task say 4 "abcdef12 我看一下"; HC_TERMINAL_ID=t32 "$@" task say 4 "巡邏：等 review:abcdef1234 過了預計時間（行動 #1），現在卡在哪？"; HC_TERMINAL_ID=t32 "$@" task say 4 "abcdef12 可以合嗎？"
        HC_TERMINAL_ID=t31 "$@" task say 5 --kind hc --to rvw -- "[#x #5] abcdef1234 lgtm"; HC_TERMINAL_ID=t32 "$@" task say 6 "abcdef12 給過"
        HC_TERMINAL_ID=t32 "$@" task say 7 --kind notice "abcdef12 給過"; HC_TERMINAL_ID=t32 "$@" task say 8 --json "abcdef12 給過" | tr -d ' '
        HC_TERMINAL_ID=t32 "$@" task say 1 "abcdef12 給過"; } 2>/dev/null
      for i in 1 2 3 4 5 6 7 8; do awk -F'\t' -v i=$i '$2 == "met" { print i, "met", $6 } $2 == "set" && $6 == "reviewed" { split($5, a, " "); print i, "reviewed", a[1] }' "$AGENTKIT_CONFIG/notes/tasks/$i.tsv"; done
      cut -f2-5,8 "$AGENTKIT_CONFIG/notes/tasks/events.tsv" )
}
rv1=$(rvq "$KIT")
rv0=$(printf "%s\n" "記在任務 #1 了（送給 t31）" "記下審查：abcdef12 給過 → 叫醒 rv（行動 1）" "記在任務 #2 了（送給 t31）" "記下審查：abcdef12 要改 → 叫醒 rv（行動 1）" "（讀錯了、其實給過：被叫醒的格重新 kit task act 2 <行動> --wait review:abcdef12，審查的格再說一次「abcdef12 給過」）" "記在任務 #3 了（送給 t31）" "記在任務 #4 了（送給 t31）" "記在任務 #4 了（送給 t31）" "記在任務 #4 了（送給 t31）" "記在任務 #5 了" "記下審查：abcdef12 給過 → 叫醒 rv（行動 1）" "記在任務 #6 了（送給 t31）" "記在任務 #7 了" "{\"id\":8,\"kind\":\"reply\",\"sent\":true,\"to\":[\"t31\"],\"asked\":null,\"auto_act\":null}" "記在任務 #1 了（送給 t31）" "1 met 1|ok" "1 reviewed abcdef1234" "2 met 1|fail" "5 met 1|ok" "5 reviewed abcdef1234" "6 reviewed abcdef1234" "8 met 1|ok" "8 reviewed abcdef1234" "review	abcdef1234	ok	abcdef12 給過，可以發	rvw" "review	abcdef1234	fail	ABCDEF12 要改：少了測試	rvw" "review	abcdef1234	ok	[#x #5] abcdef1234 lgtm	rvw" "review	abcdef1234	ok	abcdef12 給過	rvw")
check "task say \"<sha> 給過\": the one action waiting review:<sha> woken (met, reviewed), \"要改\": fail; two shas, no verdict, kit's patrol (過了預計時間), a question (可以合嗎？), already reviewed, notice: nothing; kind hc too (from: who sent it); --json: no extra line" '[ "$rv1" = "$rv0" ]'
if [ -n "$PWSH" ]; then rv2=$(rvq "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 task say \"<sha> 給過\": the same" 'same "$rv2" "$rv1"'; fi
rvb() { # rvb KIT... : 「退一點，改好我就給過」, 「審過，退一點」 (#234: recorded ok, and nothing), 「b870cff 給過」: each card's met line
    rm -rf "$RV"; mkdir -p "$RV/w"
    ( cd "$RV/w"; export AGENTKIT_CONFIG="$RV/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      for i in 1 2 3; do KIT_TAB=t31 "$@" task new "審 $i" >/dev/null 2>&1; KIT_TAB=t31 "$@" task act $i "等審查" --wait review:$( [ $i = 3 ] && echo b870cff || echo abcdef1234 ) >/dev/null 2>&1; done
      KIT_TAB=t32 "$@" task say 1 "abcdef12 退一點，改好我就給過" >/dev/null 2>&1; KIT_TAB=t32 "$@" task say 2 "abcdef12 審過，退一點" >/dev/null 2>&1; KIT_TAB=t32 "$@" task say 3 "b870cff 給過" >/dev/null 2>&1
      for i in 1 2 3; do awk -F'\t' -v i=$i '$2 == "met" { print i, $6 }' "$AGENTKIT_CONFIG/notes/tasks/$i.tsv"; done )
}
rb1=$(rvb "$KIT")
check "review verdict: 「退一點，改好我就給過」 and 「審過，退一點」 fail, 「b870cff 給過」 ok (#234)" '[ "$rb1" = "$(printf "1 1|fail\n2 1|fail\n3 1|ok")" ]'
if [ -n "$PWSH" ]; then rb2=$(rvb "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 review verdict 退, 改好: the same (#234)" '[ "$rb2" = "$rb1" ]'; fi
# #152 (kit-rs): with office.conf reviewer= set, only a reviewer's verdict counts: reviewer=, reviewer.backup=, a cell given 「審…」
# here; not the one whose action waits for that review (even the backup: its author passing on 「t6 給過」), not anyone else
if [ -n "${KIT_RS:-}" ]; then
    rr=$( rm -rf "$RV"; mkdir -p "$RV/w" "$RV/conf"; printf 'reviewer=t6\nreviewer.backup=t3\n' > "$RV/conf/office.conf"
        cd "$RV/w"; export AGENTKIT_CONFIG="$RV/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB
        for i in 1 2; do KIT_TAB=t3 "$KIT" task new "PR $i" >/dev/null 2>&1; KIT_TAB=t3 "$KIT" task act $i "送審" --wait review:abcdef1234 >/dev/null 2>&1; done
        KIT_TAB=t3 "$KIT" task say 1 "t6 給過 abcdef12 新頭" 2>&1; KIT_TAB=t5 "$KIT" task say 1 "abcdef12 給過" >/dev/null 2>&1
        KIT_TAB=t3 "$KIT" task act 1 "審 abcdef12" --agent t4 >/dev/null 2>&1; KIT_TAB=t4 "$KIT" task say 1 "abcdef12 給過" 2>&1; KIT_TAB=t6 "$KIT" task say 2 "abcdef12 要改" 2>&1
        for i in 1 2; do awk -F'\t' -v i=$i '$2 == "met" { print i, $6 }' "$AGENTKIT_CONFIG/notes/tasks/$i.tsv"; done )
    check "reviewer= set: the author's 「t6 給過」 (it the backup too) and another cell's: not a verdict, said why; the cell given 「審…」 here, the reviewer: woken (#152)" '[ "$(printf "%s\n" "$rr" | grep -c "^沒記成審查：t3 不是審查的格")" = 1 ] && [ "$(printf "%s\n" "$rr" | grep "^[12] ")" = "$(printf "1 1|ok\n2 1|fail")" ] && printf "%s\n" "$rr" | grep -q "^記下審查：abcdef12 給過 → 叫醒 t3（行動 1）$" || { printf "%s\n" "$rr" >&2; false; }'
fi
rvc() { # rvc KIT... : 「<sha> 給過（…），對。不過請確認」 ok (#305: 不過 is "but"); 「<sha> 看了，還不過」 fail; a question, waited for, asked for,
    # 給過前, 不會給過: no verdict (t1h 12/11: a pass read wrong is worse)
    rm -rf "$RV"; mkdir -p "$RV/w"
    ( cd "$RV/w"; export AGENTKIT_CONFIG="$RV/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      for i in 1 2 3 4 5 6 7 8; do KIT_TAB=t31 "$@" task new "審 $i" >/dev/null 2>&1; KIT_TAB=t31 "$@" task act $i "等審查" --wait review:82571fa4cc >/dev/null 2>&1; done
      KIT_TAB=t32 "$@" task say 1 "#5792 新頭 82571fa4 給過（紀錄在檔裡），對。不過請確認 PR 已推到 82571fa4" >/dev/null 2>&1
      KIT_TAB=t32 "$@" task say 2 "82571fa4 看了，還不過" >/dev/null 2>&1
      KIT_TAB=t32 "$@" task say 3 "82571fa4 給過了嗎？" >/dev/null 2>&1; KIT_TAB=t32 "$@" task say 4 "等 t1h 給過 82571fa4 再合" >/dev/null 2>&1
      KIT_TAB=t32 "$@" task say 5 "請 t1h 給過 82571fa4" >/dev/null 2>&1; KIT_TAB=t32 "$@" task say 6 "82571fa4 給過前請先 rebase" >/dev/null 2>&1
      KIT_TAB=t32 "$@" task say 7 "不會給過 82571fa4" >/dev/null 2>&1; KIT_TAB=t32 "$@" task say 8 "82571fa4 給過的那版有 bug，要改" >/dev/null 2>&1
      for i in 1 2 3 4 5 6 7 8; do awk -F'\t' -v i=$i '$2 == "met" { print i, $6 }' "$AGENTKIT_CONFIG/notes/tasks/$i.tsv"; done )
}
rc1=$(rvc "$KIT")
check "review verdict: 「<sha> 給過…不過…」 ok, 「還不過」 fail; 給過了嗎？, 等…給過, 請…給過, 給過前, 不會給過: none; 給過的那版…要改: fail (#305)" '[ "$rc1" = "$(printf "1 1|ok\n2 1|fail\n8 1|fail")" ]'
if [ -n "$PWSH" ]; then rc2=$(rvc "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 review verdict 不過: the same (#305)" '[ "$rc2" = "$rc1" ]'; fi
# ---------- kit event ci … ok: the commit's Action: K marked done on its Task: card; kit task check-commit checks Action: (卡 #71 行動 16) ----------
AR="$T/actrepo"; git init -q "$AR"; F3="$TK/fhc3"; mkdir -p "$F3" "$TK/afar"; printf 'tasks=store\nmachine=far1\n' > "$TK/afar/office.conf"
printf '#!/bin/sh\nprintf "%%s\\n" "$*" >> "%s/log"\n' "$F3" > "$F3/hc"; chmod +x "$F3/hc"
acm() { git -C "$AR" -c user.name=t -c user.email=t@t commit -q --allow-empty -m "$1" && git -C "$AR" rev-parse HEAD; }
actstory() { # actstory KIT... : a card with actions 1-4 (3 done), check-commit, events; what each said, the card and the shas made x, s, c, r, u
    local x s c r u m o out=""; ar() { ( cd "$AR" && unset HC_TERMINAL_ID && AGENTKIT_CONFIG="$TK/conf" PATH="$FHC:$PATH" "$@" ); }
    x=$(ev "$@" task new "Action 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    for m in 一 二 三 四; do ev "$@" task act "$x" "$m" >/dev/null 2>&1; done; ev "$@" task act "$x" 3 done --proof "#1 測" >/dev/null 2>&1
    for m in "2, #1" 3 9 "2 abc"; do printf 'fix\n\nTask: %s\nAction: %s\n' "$x" "$m" > "$TK/am"; o=$(ev "$@" task check-commit "$TK/am" 2>&1); out="$out
check-commit $m: $? $o"; done
    s=$(acm "$(printf 'fix\n\nTask: %s\nAction: 2, 3' "$x")")
    o=$(ar "$@" event ci "$s" fail 2>&1); out="$out
fail: $? $o"
    o=$(ar "$@" event ci "$s" ok --task "$x" 2>&1); out="$out
ok: $? $o"
    u=1234abcd; o=$(ev "$@" event ci "$u" ok --task "$x" --action 1 2>&1); out="$out
--action: $? $o"
    c=$(acm "$(printf 'old\n\nTask: %s\nAction: 4' "$x")"); r=$(acm newest)
    o=$(ar "$@" event ci "$r" ok --covers "$c" 2>&1); out="$out
covers: $? $o"
    ev "$@" event ci "$u" ok --action 1x >/dev/null 2>&1; o=$?; ev "$@" event pr 5 ok --action 1 >/dev/null 2>&1; out="$out
bad --action: $o $?"
    : > "$F3/log"; ( cd "$AR" && PATH="$F3:$PATH" AGENTKIT_CONFIG="$TK/afar" "$@" event ci "$s" ok ) >/dev/null 2>&1; out="$out
far: $(sed -n 's/.* -- kit //p' "$F3/log")
$(grep "	actdone	" "$TD/$x.tsv" | cut -f5-7)"
    printf '%s\n' "$out" | sed -E "s/$s/S/g; s/任務(卡?) #$x([^0-9]|\$)/任務\1 #N\2/g; s/task show $x /task show N /; s/--task $x /--task N /; s/${s:0:7}/S/g; s/${c:0:7}/C/g; s/${r:0:7}/R/g; s/${u:0:7}/U/g"
}
st=$(actstory "$KIT")
check "event ci ok: the commit's Action: K (comma or space, # ok) done on its Task: card, --task N given too as app-ci does (proof: CI <sha> 全綠); fail, done ones, no such one: nothing; --action K; --covers: each one's own Task:, Action:; --action: ci only, digits and commas; cards on another machine: --task, --action passed on; check-commit: Action: not on the card, done, not a number: refused" '[ "$st" = "$(printf "%s\n" "" "check-commit 2, #1: 0 " "check-commit 3: 1 kit: 任務卡 #N 的行動 #3 已經做完了：改 commit 訊息的 Action: 那行" "check-commit 9: 1 kit: 任務卡 #N 沒有行動 #9：改 commit 訊息的 Action: 那行（kit task show N 看有哪些）" "check-commit 2 abc: 1 kit: Action: 那行只能寫任務卡 #N 的行動編號（1 到 4 位數字，用 , 或空白隔開，最多 10 個）：2 abc" "fail: 0 記下事件：ci S 紅" "  沒有行動在等：記在任務 #N" "ok: 0 記下事件：ci S 綠" "  任務 #N 行動 #2 做完了（commit 寫 Action: 2，CI 綠）" "--action: 0 記下事件：ci U 綠" "  任務 #N 行動 #1 做完了（commit 寫 Action: 1，CI 綠）" "covers: 0 記下事件：ci R 綠" "  任務 #N 行動 #4 做完了（commit 寫 Action: 4，CI 綠）" "bad --action: 1 1" "far: event ci S ok --task N --action 2,3" "三	3	#1 測" "二	2	CI S 全綠（commit 寫 Action: 2）" "一	1	CI U 全綠（commit 寫 Action: 1）" "四	4	CI R 全綠（一起測的 C 寫 Action: 4）")" ]'
if [ -n "$PWSH" ]; then
    ps=$(actstory "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 event ci ok, Action: K; check-commit Action:: the same" 'same "$ps" "$st"'
fi

finish
