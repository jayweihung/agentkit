#!/usr/bin/env bash
# kit task, continued from tests/sh/task4.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
s2c() { printf '{"tool_name":"Bash","tool_input":{"command":%s}}' "$(python3 -c 'import json,sys;print(json.dumps(sys.argv[1], ensure_ascii=False))' "$2")" | ( cd "$W" && HC_TERMINAL_ID=$1 AGENTKIT_CONFIG="$TK/conf" $3 task sendcheck ${4:---hook} ); }
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
# ---------- the office's goal numbers: office.conf's goals= and goal.<key>=; patrol opens a goal card over the max, kit closes it 2 hours back under; metrics shows them (kit 0.32.14, kit api 1.59; #79) ----------
GL="$T/goals"; GT="$GL/conf/notes/tasks"; G0=1796692079
gk() { local n=$1; shift; ( cd "$GL/w" && AGENTKIT_CONFIG="$GL/conf" KIT_NOW=$n "${GK[@]}" "$@" ); }
gseq() { # the same goal numbers, hour by hour, from a fresh office with kit GK
    rm -rf "$GL"; mkdir -p "$GL/conf/tabs/t7" "$GL/w"; printf 'agent\tdev\n' > "$GL/conf/tabs/t7/tab.tsv"
    printf 'machine=gm\ngoals=gm:%s\ngoal.merge_min=30 dev 合併到上線中位數（分）\ngoal.reruns=1 dev main CI 重跑（次）\ngoal.gone=5 dev 沒量到的\ngoal.bad=x dev 壞的\ngoals_channel=ops\n' "$GL/goals.json" > "$GL/conf/office.conf"
    printf '{"merge_min": 59.9, "reruns": 0, "gone": null, "at": %s}\n' $G0 > "$GL/goals.json"
    gm0=$(gk $G0 office metrics --json 2>/dev/null); p1=$(gk $G0 office patrol 2>&1); m1=$(gk $G0 office metrics --json 2>/dev/null); t1=$(gk $G0 office metrics 2>/dev/null); s1=$(gk $G0 task show 1 --json 2>/dev/null)
    printf '{"merge_min": 70, "reruns": 0, "at": %s}\n' $((G0 + 60)) > "$GL/goals.json"; gk $((G0 + 60)) office patrol >/dev/null 2>&1; v1=$(cut -f1,2 "$GL/conf/office-goals.tsv")
    gk $((G0 + 300)) office patrol >/dev/null 2>&1; n1=$(ls "$GT" | wc -l | tr -d ' '); v2=$(sed -n 2p "$GL/conf/office-goals.tsv" | cut -f1,2)
    printf '{"merge_min": 12.5, "reruns": 0, "at": %s}\n' $((G0 + 600)) > "$GL/goals.json"
    gk $((G0 + 600)) office patrol >/dev/null 2>&1; gk $((G0 + 7000)) office patrol >/dev/null 2>&1; d1=$(tail -n 1 "$GT/1.tsv" | cut -f2)
    p2=$(gk $((G0 + 7800)) office patrol 2>&1); d2=$(tail -n 1 "$GT/1.tsv" | cut -f2,5,7); m2=$(gk $((G0 + 7800)) office metrics --json 2>/dev/null)
    printf '{"merge_min": 31, "reruns": 0, "at": %s}\n' $((G0 + 8200)) > "$GL/goals.json"; gk $((G0 + 8200)) office patrol >/dev/null 2>&1; n2=$(ls "$GT" | wc -l | tr -d ' '); g3=$(cut -f2,5,6 "$GT/2.tsv"); gs=$(cat "$GL/conf/office-goals.tsv")
}
GK=("$KIT"); gseq
check "goals: patrol over the max: a card (goals_channel=) with kit task goal for its owner, said; ok, null, a bad line: none; read once in 5 minutes; still over: no second card" 'printf "%s\n" "$p1" | grep -qxF "目標超標：合併到上線中位數（分） 59.9（上限 30）→ 開了任務 #1，負責 dev" &&
    printf "%s" "$s1" | mj /dev/stdin "assert d[\"title\"]==\"目標超標：合併到上線中位數（分） 59.9（上限 30）\" and d[\"channel\"]==\"ops\" and d[\"goal_card\"][\"owner\"]==\"dev\" and d[\"goal_card\"][\"when\"]==\"合併到上線中位數（分） 連續 2 小時 ≤ 30\", d" &&
    [ "$v1" = "$(printf "at\t$G0\nmerge_min\t59.9\nreruns\t0\ngone\t")" ] && [ "$n1" = 1 ] && [ "$v2" = "$(printf "merge_min\t70")" ]'
check "goals: metrics --json: goals (key, label, value, max, ok, owner, card, at ms; null: not measured); none read yet: value null; text: the goals first" 'printf "%s" "$m1" | mj /dev/stdin "assert d[\"goals\"]==[{\"key\":\"merge_min\",\"label\":\"合併到上線中位數（分）\",\"value\":59.9,\"max\":30,\"ok\":False,\"owner\":\"dev\",\"card\":1,\"at\":${G0}000},{\"key\":\"reruns\",\"label\":\"main CI 重跑（次）\",\"value\":0,\"max\":1,\"ok\":True,\"owner\":\"dev\",\"card\":None,\"at\":${G0}000},{\"key\":\"gone\",\"label\":\"沒量到的\",\"value\":None,\"max\":5,\"ok\":None,\"owner\":\"dev\",\"card\":None,\"at\":${G0}000}], d" &&
    printf "%s" "$gm0" | mj /dev/stdin "assert [g[\"value\"] for g in d[\"goals\"]]==[None,None,None] and d[\"goals\"][0][\"at\"] is None" &&
    [ "$(printf "%s\n" "$t1" | head -n 4)" = "$(printf "目標數字（%s 量）\n合併到上線中位數（分）：59.9，上限 30，沒到，負責 dev，任務 #1\nmain CI 重跑（次）：0，上限 1，到了，負責 dev\n沒量到的：沒量到，上限 5，負責 dev" "$(date -r $G0 +%H:%M 2>/dev/null || date -d @$G0 +%H:%M)")" ]'
check "goals: back at or under the max 2 hours (not sooner): kit marks the card done (--proof since HH:MM, now), the goals card off; over again: a new card" '[ "$d1" != done ] && [ "$d2" = "$(printf "done\t目標數字回到上限內 2 小時，kit 自動結卡\t合併到上線中位數（分） 從 %s 起 ≤ 30（現在 12.5；%s）" "$(date -r $((G0 + 600)) +%H:%M 2>/dev/null || date -d @$((G0 + 600)) +%H:%M)" "$GL/conf/office-goals.tsv")" ] &&
    printf "%s\n" "$p2" | grep -q "任務 #1 做完了" && printf "%s" "$m2" | mj /dev/stdin "assert d[\"goals\"][0][\"card\"] is None and d[\"goals\"][0][\"ok\"] is True" && [ "$n2" = 2 ] && printf "%s\n" "$g3" | head -n 1 | grep -qxF "$(printf "new\t目標超標：合併到上線中位數（分） 31（上限 30）\tops")"'
if [ -n "$PWSH" ]; then
    for v in gm0 p1 m1 t1 v1 v2 n1 d1 p2 d2 m2 n2 g3 gs; do eval "b_$v=\$$v"; done
    GK=("$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1"); gseq; GK=("$KIT")
    check "kit.ps1 goals: the same cards, state file, patrol and metrics text and JSON" 'same "$gm0" "$b_gm0" && same "$p1" "$b_p1" && same "$m1" "$b_m1" && same "$t1" "$b_t1" && same "$v1" "$b_v1" && same "$v2" "$b_v2" && same "$n1" "$b_n1" && same "$d1" "$b_d1" && same "$p2" "$b_p2" && same "$d2" "$b_d2" && same "$m2" "$b_m2" && same "$n2" "$b_n2" && same "$g3" "$b_g3" && same "$gs" "$b_gs"'
fi
# ---------- an answer sent from another machine (KIT_TASKS_HERE on the cards' machine): its --from desktop/phone is whoever ran it there, kept as terminal; here: as given; kit's own --default: auto (#152 action 25) ----------
PF="$T/pfrom"
pfq() { # pfq KIT... : three questions answered (forwarded desktop, here phone, a --default due), decisions.log's from column
    rm -rf "$PF"; mkdir -p "$PF/conf" "$PF/w"; printf 'machine=pm\n' > "$PF/conf/office.conf"
    ( cd "$PF/w"; export AGENTKIT_CONFIG="$PF/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID   # (a fake hc: nothing sent for real)
      "$@" pending add --no-task t "轉送來的" --id fw1 --keep; "$@" pending add --no-task t "這台的" --id own1 --keep; "$@" pending add --no-task t "預設的" --id df1 --keep --choice 好 --default 好 --after 1m
      d=$(find "$PF/conf" -type f -name df1 | head -n 1); awk -F'\t' -v OFS='\t' '$2 == "auto" { $3 = 1 } 1' "$d" > "$d.x" && mv "$d.x" "$d"   # (its time already came)
      KIT_TASKS_HERE=1 "$@" pending answer fw1 --from desktop -- 好; "$@" pending answer own1 --from phone -- 好; KIT_TASKS_HERE=1 "$@" office patrol > "$PF/patrol" 2>&1 ) >/dev/null 2>&1
    cut -f2,10 "$PF/conf/decisions.log" 2>/dev/null | LC_ALL=C sort
    grep -qxF "df1 沒人按，時間到照預設答「好」" "$PF/patrol" && ! grep -q "記下了你的回答" "$PF/patrol" && echo said   # (only kit's line, not the answer's own)
}
pf1=$(pfq "$KIT")
check "pending answer sent from another machine: desktop kept as terminal; here: phone as given; a --default due in a kit sent from there: auto" '[ "$pf1" = "$(printf "df1\tauto\nfw1\tterminal\nown1\tphone\nsaid")" ]'
if [ -n "$PWSH" ]; then pf2=$(pfq "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 pending answer sent from another machine: the same" 'same "$pf2" "$pf1"'; fi
# ---------- sendcheck: hc send only where a command starts; in quotes, a heredoc's lines, a comment: not a send (#152 action 27) ----------
SC_HIT=('hc send t2 "x"' 'cd a && hc send t2 "x"' 'X=1 Y="a b" hc send t2 x' 'sudo hc send t2 x' 'echo $(hc send t2 x)' 'if x; then hc send t2 y; fi'
    'for i in 1; do hc send t2 y; done' $'git status\nhc send t2 y' $'cat <<EOF\nnot\nEOF\nhc send t2 y')
SC_MISS=('kit task act 3 2 done --proof "送出去了（hc send 回 queued）"' 'echo "說明 hc send x"' $'cat <<EOF\nhc send t2 x\nEOF' $'cat > f <<\'EOF\'\nhc send t2 x\nEOF' "echo 'a' # hc send t2 x")
scat() { local x o; sh_hit=; sh_miss=   # scat KIT...: the commands sendcheck took for a send that are not (a tab with no card: a send is refused)
    for x in "${SC_HIT[@]}"; do o=$(s2c t90 "$x" "$*"); case $o in *'"deny"'*) ;; *) sh_hit="$sh_hit [$x]";; esac; done
    for x in "${SC_MISS[@]}"; do o=$(s2c t90 "$x" "$*"); [ -z "$o" ] || sh_miss="$sh_miss [$x]"; done; }
scat "$KIT"
check "task sendcheck: hc send at the start, after && ; \$( newline then do, after X=1 sudo: refused (no card); in --proof \"…\", echo \"…\", a heredoc's lines, a comment: nothing" '[ -z "$sh_hit" ] && [ -z "$sh_miss" ]'
if [ -n "$PWSH" ]; then
    scat "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1"
    check "kit.ps1 task sendcheck: hc send where a command starts only: the same" '[ -z "$sh_hit" ] && [ -z "$sh_miss" ]'
fi

finish
