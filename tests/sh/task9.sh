#!/usr/bin/env bash
# kit task, continued from tests/sh/task8.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
# ---------- an action whose after are done but that waits for its own event (ask, ci): not 等的行動都做完了還沒開始 (#152-12 was, waiting for jay's 放行) ----------
WA="$T/waitact"
wa() { # wa KIT... : a card, action 1 done, action 2 after it waiting ask:x; patrol --json's act lines for it
    rm -rf "$WA"; mkdir -p "$WA/conf" "$WA/w"
    ( cd "$WA/w"; export AGENTKIT_CONFIG="$WA/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID; "$@" task new "等放行" >/dev/null 2>&1; "$@" task act 1 "先審" >/dev/null 2>&1
      "$@" pending add --no-task t "放行嗎" --id x --keep >/dev/null 2>&1; "$@" task act 1 "放行後推" --after 1 --wait ask:x >/dev/null 2>&1; "$@" task act 1 1 done --proof "#1 審過" >/dev/null 2>&1
      "$@" office patrol --json --idle 0 2>/dev/null ) | mj /dev/stdin "print([s[\"why\"] for s in d[\"stuck\"] if s[\"why\"] == \"act\"])"
}
wa1=$(wa "$KIT")
check "office patrol: an action whose after are done but waits for its own event: not said to be waiting to start" '[ "$wa1" = "[]" ]'
if [ -n "$PWSH" ]; then wa2=$(wa "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 office patrol: the same" '[ "$wa2" = "[]" ]'; fi
aw() { # aw KIT... : action 1 waits ask:t9 (a tab), action 2 ask:qid (a pending question here); what the fake hc took
    rm -rf "$WA"; mkdir -p "$WA/conf" "$WA/w"; : > "$FHC/log"
    ( cd "$WA/w"; export AGENTKIT_CONFIG="$WA/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID; "$@" task new "等人回" >/dev/null 2>&1; "$@" pending add --no-task t "要你定" --id qid >/dev/null 2>&1
      "$@" task act 1 "等 t9 說用哪個" --wait ask:t9 >/dev/null 2>&1; "$@" task act 1 "等站長" --wait ask:qid >/dev/null 2>&1 ); cat "$FHC/log"
}
aw1=$(aw "$KIT")
check "task act --wait ask:<tab>: that tab told who waits for its reply and how to answer; ask:<a pending question>: no one" '[ "$(printf "%s\n" "$aw1" | grep -c 在等你回)" = 1 ] && printf "%s" "$aw1" | grep -q "t9 .*在等你回（行動 #1）：等 t9 說用哪個（回答時：kit task say 1 --kind reply --answers 1 "'
if [ -n "$PWSH" ]; then aw2=$(aw "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 task act --wait ask:<tab>: the same" 'same "$(printf "%s\n" "$aw1" | grep 在等你回)" "$(printf "%s\n" "$aw2" | grep 在等你回)"'; fi
pe() { # pe KIT... : ci abcdef1 green, then a card's action 1 waits ci:abcdef1, action 2 ci:1234567 (never sent); what act said, then the met lines
    rm -rf "$WA"; mkdir -p "$WA/conf" "$WA/w"
    ( cd "$WA/w"; export AGENTKIT_CONFIG="$WA/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID; "$@" task new "等 CI" >/dev/null 2>&1; "$@" event ci abcdef1 ok >/dev/null 2>&1
      "$@" task act 1 "綠了推" --wait ci:abcdef1 2>/dev/null; "$@" task act 1 "還沒跑的" --wait ci:1234567 2>/dev/null ); cut -f2,5,6 "$WA"/conf/notes/tasks/1.tsv | grep '^met'
}
pe1=$(pe "$KIT")
check "task act --wait ci:<sha> whose result came before: met now, said (not waited on forever); one never sent: waits" 'printf "%s" "$pe1" | grep -q "^任務 #1 記下行動 #1：綠了推（等 ci:abcdef1；已經綠了（[0-9][0-9]:[0-9][0-9]），不用等，現在就做）$" && [ "$(printf "%s\n" "$pe1" | grep -c "^met")" = 1 ] && printf "%s" "$pe1" | grep -q "^met	設等待前就到了：ci abcdef1 綠（[0-9:]*）	1|ok$"'
if [ -n "$PWSH" ]; then pe2=$(pe "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 task act --wait ci:<sha> already come: the same" '[ "$(printf "%s" "$pe1" | sed -E "s/[0-9]{2}:[0-9]{2}/HH:MM/g")" = "$(printf "%s" "$pe2" | sed -E "s/[0-9]{2}:[0-9]{2}/HH:MM/g")" ]'; fi
kc() { # kc KIT... : check-commit with KIT_CI=1 from tab t3 in a git repo; kit-ci.log's line without its time
    rm -rf "$WA"; mkdir -p "$WA/conf" "$WA/w"; git -C "$WA/w" init -q; printf '# a comment\nfix x\n\nno Task line\n' > "$WA/m"
    ( cd "$WA/w"; export AGENTKIT_CONFIG="$WA/conf" KIT_CI=1 KIT_TAB=t3; unset HC_TERMINAL_ID; "$@" task check-commit "$WA/m" >/dev/null 2>&1; echo "rc=$?" ); cut -f2- "$WA/conf/kit-ci.log" 2>/dev/null
}
kc1=$(kc "$KIT")
check "task check-commit, KIT_CI=1: let through, the use kept in kit-ci.log (tab, user@host, repo, subject; t1h 385)" '[ "$kc1" = "rc=0
t3	$(id -un)@$(hostname -s 2>/dev/null || uname -n)	$(cd "$WA/w" && git rev-parse --show-toplevel)	fix x" ]'
if [ -n "$PWSH" ]; then kc2=$(kc "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 check-commit, KIT_CI=1: the same" '[ "$kc2" = "$kc1" ]'; fi
sx() { # sx KIT... : action 1 waits ci:abcdef1 (main), action 2 scratch:abcdef1; a scratch green, then main's; each act's met lines as they came
    rm -rf "$WA"; mkdir -p "$WA/conf" "$WA/w"
    ( cd "$WA/w"; export AGENTKIT_CONFIG="$WA/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID; "$@" task new "等 main" >/dev/null 2>&1
      "$@" task act 1 "main 綠了才收" --wait ci:abcdef1 >/dev/null 2>&1; "$@" task act 1 "試跑綠了就推" --wait scratch:abcdef1 >/dev/null 2>&1
      "$@" event scratch abcdef1 ok --note 試跑 >/dev/null 2>&1; echo "after scratch: $(cut -f2,6 "$WA/conf/notes/tasks/1.tsv" | grep -c '^met')"
      "$@" event ci abcdef1 ok --note main >/dev/null 2>&1; echo "after ci: $(cut -f2,6 "$WA/conf/notes/tasks/1.tsv" | grep '^met' | cut -f2 | tr '\n' ' ')" )
}
sx1=$(sx "$KIT")
check "event scratch <sha>: wakes scratch:<sha> only; ci:<sha> (main) waits for main's (t1d6, #152)" '[ "$sx1" = "after scratch: 1
after ci: 2|ok 1|ok " ]'
if [ -n "$PWSH" ]; then sx2=$(sx "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 event scratch: the same" '[ "$sx2" = "$sx1" ]'; fi
an() { # an KIT... : actions 1 and 2 wait ask:t9; t9 replies with progress, then --answers 2; the met and prog lines (kind, k|result)
    rm -rf "$WA"; mkdir -p "$WA/conf" "$WA/w"
    ( cd "$WA/w"; export AGENTKIT_CONFIG="$WA/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID; "$@" task new "等 t9" >/dev/null 2>&1
      "$@" task act 1 "上線了才驗" --wait ask:t9 >/dev/null 2>&1; "$@" task act 1 "欄位定了才寫" --wait ask:t9 >/dev/null 2>&1
      KIT_TAB=t9 "$@" task say 1 --kind reply "合併了、等部署，上線我叫你" >/dev/null 2>&1; KIT_TAB=t9 "$@" task say 1 --kind reply --answers 2 "欄位定了：a、b" >/dev/null 2>&1
      KIT_TAB=t9 "$@" task say 1 --kind reply --answers 2x "x" >/dev/null 2>&1; echo "bad=$?" ); cut -f2,6 "$WA/conf/notes/tasks/1.tsv" | grep -E '^(met|prog)'
}
an1=$(an "$KIT")
check "task say --kind reply: progress on the ask:<tab> waits (no one woken); --answers K: only K met; --answers not numbers: usage (t1d6, #152)" '[ "$an1" = "bad=1
prog	1|progress
prog	2|progress
met	2|answered" ]'
if [ -n "$PWSH" ]; then an2=$(an "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 task say --answers: the same" '[ "$an2" = "$an1" ]'; fi
# ---------- #257 #258: 「等 t2 審」 adds t2's action; ask:<cell> shows its last word and is met when its action is done; an event no action waits for wakes who took the card; event cards closed when their PR merged ----------
EK="$T/ev257"
e7() { # e7 KIT... : say, ask, an event no one waits for, event cards; what each printed, the cards' lines (kind, text, extra, proof) and what the fake hc took
    rm -rf "$EK"; mkdir -p "$EK/conf/tabs/t2" "$EK/w"; printf 'agent\trev\n' > "$EK/conf/tabs/t2/tab.tsv"; : > "$FHC/log"
    ( cd "$EK/w"; export AGENTKIT_CONFIG="$EK/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      KIT_TAB=t1 "$@" task new "改 parser" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task say 1 "PR #5 開了，等 t2 審" 2>&1; KIT_TAB=t1 "$@" task say 1 "等 t2 回" 2>&1; KIT_TAB=t2 "$@" task say 1 "請 t2 自己看" 2>&1
      KIT_TAB=t1 "$@" task say 1 --kind notice "請 home/t3 看" 2>&1; KIT_TAB=t1 "$@" task say 1 --json "給 home/t3 審" 2>/dev/null
      KIT_TAB=t1 "$@" task act 1 "合併" --wait ask:t2 >/dev/null 2>&1; KIT_TAB=t2 "$@" task act 1 1 done --proof "#5 審過" >/dev/null 2>&1
      KIT_TAB=t2 "$@" task take 1 >/dev/null 2>&1; : > "$FHC/log"
      "$@" event pr 7 stale --task 1 --note "12 小時沒動；審查 home/t5" 2>&1; "$@" event pr 7 stale --task 1 --note "12 小時沒動；審查 home/t5" 2>&1; cp "$FHC/log" "$EK/hc"
      "$@" event ci abc1234 fail --channel ops --pr 9 2>&1; "$@" event pr 9 merged 2>&1
      "$@" event pr 11 merged >/dev/null 2>&1; "$@" event ci 2222bbb fail --channel ops --pr 11 2>&1
      "$@" event ci 3333ccc fail --channel ops >/dev/null 2>&1; printf '%s\tci\t3333ccc\tok\t\t\t\n' "$(date +%s)" >> "$EK/conf/notes/tasks/events.tsv"
      "$@" office patrol 2>&1 | grep 自動收 ) | sed -E 's/[0-9]{2}:[0-9]{2}/HH:MM/g'
    for f in 1 2 3 4; do echo "#$f"; cut -f2,5,6,7 "$EK/conf/notes/tasks/$f.tsv" | grep -E '^(act|met|done|actdone)' | sed -E 's/[0-9]{2}:[0-9]{2}/HH:MM/g'; done; echo "hc:"; cat "$EK/hc"
}
e71=$(e7 "$KIT")
check "task say 「等 t2 審」「給 home/t3 審」: an action for that cell (one line said, JSON auto_act); not again while it has one, not the speaker, not a notice (#257)" '[ "$(printf "%s\n" "$e71" | grep -c "^（已補給 t2 的行動 #1）$")" = 1 ] && printf "%s" "$e71" | grep -q "\"auto_act\": {\"agent\": \"home/t3\", \"k\": 2}" && [ "$(printf "%s\n" "$e71" | sed -n "/^#1$/,/^#2$/p" | grep "^act[^d]")" = "$(printf "act\tPR #5 開了，等 t2 審\t|t2\nact\t給 home/t3 審\t|home/t3\nact\t合併\t|")" ]'
check "task act K done: an action waiting ask:<the owner of K> not met by it (#152 action 64: only its reply)" '! printf "%s\n" "$e71" | sed -n "/^#1$/,/^#2$/p" | grep -q "^met	"'
check "event no action waits for: who took the card and the cell in a pr event note woken, once in 2 hours (#257)" '[ "$(printf "%s\n" "$e71" | grep -c "^  叫醒 ")" = 2 ] && printf "%s\n" "$e71" | grep -q "^  叫醒 rev（送給 t2）$" && [ "$(printf "%s\n" "$e71" | sed -n "/^hc:$/,\$p" | grep -c "卡上沒有行動在等它")" = 2 ] && printf "%s\n" "$e71" | grep -q " home/t5 \[#1\] 事件：pr 7 stale（12 小時沒動；審查 home/t5），卡上沒有行動在等它。"'
check "event cards: PR merged later, merged before it opened (not handed to the supervisor), CI green found by patrol: done with 自動收 proof (#258)" 'printf "%s\n" "$e71" | grep -q "^  任務 #2 收了：PR #9 merged HH:MM（自動收）$" && printf "%s\n" "$e71" | grep -q "^  沒有行動在等：開了任務 #3，PR 已經合併了，收了：PR #11 merged HH:MM（自動收）$" && printf "%s\n" "$e71" | grep -q "^任務 #4 自動收了：CI 3333ccc 綠 HH:MM（自動收）$" && [ "$(printf "%s\n" "$e71" | sed -n "/^#3$/,/^#4$/p" | grep -c "^act[^d]")" = 0 ] && [ "$(printf "%s\n" "$e71" | grep -c "^done	自動收		")" = 3 ]'
if [ -n "$PWSH" ]; then e72=$(e7 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 #257 #258 say, ask done, event wake, event cards: the same" 'same "$e71" "$e72"'; fi
# #152 action 71 (kit-rs): 「請 t2 …」 said, then the same tab gives t2 an action itself: the one kit added from the words dropped
# (not one another tab gives, not one that waits for something)
if [ -n "${KIT_RS:-}" ]; then
    rm -rf "$EK"; mkdir -p "$EK/conf/tabs/t2" "$EK/w"; printf 'agent\trev\n' > "$EK/conf/tabs/t2/tab.tsv"
    e73=$( cd "$EK/w"; export AGENTKIT_CONFIG="$EK/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB
        KIT_TAB=t1 "$KIT" task new "改 parser" >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task say 1 "v2 好了，請 t2 再看一次" >/dev/null 2>&1
        KIT_TAB=t1 "$KIT" task act 1 "再審 v2" --agent t2 2>&1; KIT_TAB=t1 "$KIT" task say 1 "請 t2 看 PR #6" >/dev/null 2>&1
        KIT_TAB=t3 "$KIT" task act 1 "t3 給的" --agent t2 >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task say 1 "請 t4 看 PR #7" >/dev/null 2>&1
        KIT_TAB=t1 "$KIT" task act 1 4 --wait on:x >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task act 1 "看 PR #7" --agent t4 >/dev/null 2>&1
        cut -f2,5,6,7 "$AGENTKIT_CONFIG/notes/tasks/1.tsv" | grep -E '^(act|actdone)' )
    check "said 「請 t2 …」, then the same tab gives t2 one: kit's own from the words dropped, said so (#152 action 71)" 'printf "%s\n" "$e73" | grep -q "^（行動 #1 是 kit 從你剛說的話補給 t2 的，跟這項重複：收掉了）$" && printf "%s\n" "$e73" | grep -q "^actdone	v2 好了，請 t2 再看一次	1	不做：跟行動 #2 重複（kit 從說的話自動補的）$"'
    check "not dropped: one another tab gives, one that waits for something (#152 action 71)" '[ "$(printf "%s\n" "$e73" | grep -c "^actdone")" = 1 ] || { printf "%s\n" "$e73" >&2; false; }'
fi
ad() { # ad KIT... : t1's action 1 waits ask:home/t2 since 2 hours ago; t2 said something an hour ago (41 characters); the card's stuck, that action's since minus now (s)
    rm -rf "$EK"; mkdir -p "$EK/conf/notes/tasks" "$EK/w"; n=$(date +%s)
    printf '%s\tnew\t\tt1\t等審\t\n%s\tact\t\tt1\t合併\t|\n%s\twait\t\tt1\task:home/t2\t1|\n%s\treply\trev\tt2\t一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十多\t\n' $((n - 7300)) $((n - 7300)) $((n - 7200)) $((n - 3600)) > "$EK/conf/notes/tasks/1.tsv"
    ( cd "$EK/w"; export AGENTKIT_CONFIG="$EK/conf"; unset HC_TERMINAL_ID KIT_TAB; "$@" task show 1 --json 2>/dev/null ) | mj /dev/stdin "print(d[\"stuck\"]); print(d[\"acts\"][0][\"now\"][\"since\"] // 1000 - $n)"
}
x=$(( $(date +%s) - 3600 )); hm=$(date -d "@$x" +%H:%M 2>/dev/null || date -r "$x" +%H:%M)
ad1=$(ad "$KIT")
check "ask:<cell> that said something on the card since: its time and first 40 characters, stuck from then (#257)" '[ "$ad1" = "行動 #1 等 home/t2 回（t1，home/t2 $hm 回了：一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十…）
-3600" ]'
if [ -n "$PWSH" ]; then ad2=$(ad "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 ask:<cell> its last word: the same" '[ "$ad2" = "$ad1" ]'; fi

finish
