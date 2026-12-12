#!/usr/bin/env bash
# kit task, continued from tests/sh/task10.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
# ---------- #259: jay's 通過 on a card's 驗收 closes it, its open actions not his moved to 「#N 的後續：…」; 要改 leaves it; patrol asks the tab of an old 要你做 with no way to do it for one, once a day (kit 0.32.39) ----------
AC="$T/ac259"
ac() { # ac KIT... : card 1 (actions: done, dev's waiting ci, t1's after it, jay's), card 2 (all done), card 3: 驗收 answered 通過, 通過, 要改; then the patrol over old 要你做 questions
    rm -rf "$AC"; mkdir -p "$AC/conf/notes/pending" "$AC/conf/tabs/t7" "$AC/w"; printf 'agent\tdev\n' > "$AC/conf/tabs/t7/tab.tsv"; n=$(date +%s)
    ( cd "$AC/w"; export AGENTKIT_CONFIG="$AC/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      KIT_TAB=t1 "$@" task new --channel ops "修好登入頁的錯字，順便把按鈕顏色和間距都調整成新的設計稿再上線" >/dev/null 2>&1; KIT_TAB=t1 "$@" task take 1 >/dev/null 2>&1
      KIT_TAB=t1 "$@" task act 1 "改錯字" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 1 done --proof "#3 過" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task act 1 "部署" --agent dev --wait ci:abc1234 >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 "寫說明" --after 2 >/dev/null 2>&1
      "$@" task act 1 "站長自己看" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task new --channel ops "全做完了" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 2 "做" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 2 1 done --proof "#4 過" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task new --channel ops "要改的" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 3 "還在做" --agent dev >/dev/null 2>&1
      for i in 1 2 3; do KIT_TAB=t1 "$@" pending add --keep --id v$i --task $i "驗收：第 $i 張" --choice 通過 --choice 要改 >/dev/null 2>&1; done
      : > "$FHC/log"
      "$@" pending answer v1 通過 --from desktop 2>&1; "$@" pending answer v2 通過 2>&1; "$@" pending answer v3 要改 2>&1
      for i in 1 2 3 4; do "$@" task show $i --json 2>/dev/null | mj /dev/stdin "print('#%d %s %s %s %s | %s' % (d['id'], d['title'], d['channel'], d['state'], d['for_you'], ' '.join('%d:%s:%s:%s:%s' % (a['k'], a['text'], a['agent'], ','.join(map(str, a['after'])), a['wait'] and a['wait']['kind'] + ':' + a['wait']['key']) for a in d['acts'] if not a['done'])))"; done
      for i in 1 2 4; do awk -F'\t' -v i=$i '$2 == "notice" && ($5 ~ /^站長驗收通過/ || $5 ~ /^從 #/) { print "#" i " " $5 }' "$AC/conf/notes/tasks/$i.tsv"; done; grep "	done	" "$AC/conf/notes/tasks/1.tsv" | cut -f5,7
      grep "	take	" "$AC/conf/notes/tasks/4.tsv" | cut -f4; grep "^task	" "$AC/conf/tabs/t1/tab.tsv" 2>/dev/null
      grep -F "站長驗收通過 #1" "$FHC/log" | sed -E 's/.* (t[0-9]+) \[/\1 [/'
      # B: questions kept by hand (add refuses a 要你做 with no way to do it); h1 told, h6 (an agent, no tab) told to its tab, the rest not
      q() { printf '\n\n\n%s\n%s\n\n%s\n%s\n做好了\n%s' "$1" "$2" "$3" "$4" "${5:-}" > "$AC/conf/notes/pending/$6"; }
      q $((n - 90000)) "要你做：把金鑰放進去" t7 "" "" h1; q $((n - 90000)) "要你做：打開 https://x.example/a 按同意" t7 "" "" h2
      q $((n - 90000)) "要你做：按一下" t7 "" "$(printf '\tstep\t打開\t\t\thttps://x.example/b')" h3; q $((n - 3600)) "要你做：剛掛的" t7 "" "" h4
      q $((n - 90000)) "要你同意：舊的" t7 "" "" h5; q $((n - 90000)) "要你做：沒有格只有名字的題目，字很多很多很多很多很多很多很多很多很多很多很多很多很多很多很多" "" dev "" h6
      : > "$FHC/log"; "$@" office patrol 2>&1 | grep 沒寫怎麼做; "$@" office patrol 2>&1 | grep 沒寫怎麼做; grep -F 站長不知道怎麼做 "$FHC/log" | sed 's/.* t7 /t7 /'
      "$@" pending done h1 >/dev/null 2>&1; "$@" office patrol >/dev/null 2>&1; ls "$AC/conf/notes/stuck" | grep howto ) 2>&1
}
ac1=$(ac "$KIT")
check "#259 驗收 通過: the card done (proof 站長驗收通過 + its id), the open actions not jay's on #4 「#1 的後續：<30 characters>」 (channel, takers, owner, after, wait kept), not for jay, each owner told; no open action: closed; 要改: left; patrol: an old 要你做 with no step, page, link: the tab that asked (an agent: its tab) told once a day, not a new one, one with a link or a step, another label; its mark gone with it" 'same "$ac1" "$(cat <<EOF
#1 站長驗收通過，收卡了；還沒做完的 2 項搬到 #4
記下了你的回答：v1（已告訴 t1）
#2 站長驗收通過，收卡了
記下了你的回答：v2（已告訴 t1）
記下了你的回答：v3（已告訴 t1）
#1 修好登入頁的錯字，順便把按鈕顏色和間距都調整成新的設計稿再上線 ops done none | 2:部署:dev::ci:abc1234 3:寫說明:None:2:None 4:站長自己看:None::None
#2 全做完了 ops done none | 
#3 要改的 ops new none | 1:還在做:dev::None
#4 #1 的後續：修好登入頁的錯字，順便把按鈕顏色和間距都調整成新的設計稿再上 ops doing none | 1:部署:dev::ci:abc1234 2:寫說明:None:1:None
#1 站長驗收通過，這張收了；還沒做完的 2 項搬到 #4
#2 站長驗收通過，這張收了
#4 從 #1 搬過來：站長驗收通過 v1，那張收了
站長驗收通過	站長驗收通過：v1（#1 的驗收題）
t1
task	4
t7 [#ops #4] 站長驗收通過 #1，那張收了；你還沒做完的行動搬到 #4（#2→#1），之後用 kit task act 4 <新編號> …
t1 [#ops #4] 站長驗收通過 #1，那張收了；你還沒做完的行動搬到 #4（#3→#2），之後用 kit task act 4 <新編號> …
題目 h1 沒寫怎麼做：提醒了 t7
題目 h6 沒寫怎麼做：提醒了 t7
t7 題目 h1『要你做：把金鑰放進去』站長不知道怎麼做：補一個按了就打開的連結或步驟（kit pending add --id h1 … --step/--open），不用他做了就 kit pending done h1
t7 題目 h6『要你做：沒有格只有名字的題目，字很多很多很多很多很多很多很多很多很多很多很多很多』站長不知道怎麼做：補一個按了就打開的連結或步驟（kit pending add --id h6 … --step/--open），不用他做了就 kit pending done h6
howto-h6
EOF
)"'
if [ -n "$PWSH" ]; then ac2=$(ac "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 #259 驗收 通過 moves and closes, patrol asks for a way to do an old 要你做: the same" 'same "$ac1" "$ac2"'; fi
# ---------- #152 action 58: 驗收 通過: the action that waited for it (--wait ask:<its id>, or 驗收 in its words) done with the card, not
# moved; nothing else left: no 後續 card ----------
A8="$T/ac58"; rm -rf "$A8"; mkdir -p "$A8/conf/notes/pending" "$A8/w"
a8=$( cd "$A8/w"; export AGENTKIT_CONFIG="$A8/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB
    KIT_TAB=t1 "$KIT" task new --channel ops "有別的事" >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task take 1 >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task act 1 "寫說明" >/dev/null 2>&1   # (taken: its 後續 card taken by the same, doing)
    KIT_TAB=t1 "$KIT" task new --channel ops "只等驗收" >/dev/null 2>&1
    for i in 1 2; do KIT_TAB=t1 "$KIT" pending add --keep --id w$i --task $i "驗收：第 $i 張" --choice 通過 --choice 要改 >/dev/null 2>&1
        KIT_TAB=t1 "$KIT" task act $i "等站長按" --wait ask:w$i >/dev/null 2>&1; done
    KIT_TAB=t1 "$KIT" task act 1 "站長驗收後上線說明" >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task act 1 "站長驗收 w1 通過後：收回權限" --wait ask:w1 >/dev/null 2>&1
    "$KIT" pending answer w1 通過 >/dev/null 2>&1; "$KIT" pending answer w2 通過 >/dev/null 2>&1
    for i in 1 2 3; do "$KIT" task show $i --json 2>/dev/null | mj /dev/stdin "print('#%d %s %s | %s' % (d['id'], d['title'], d['state'], ' '.join('%d:%s:%s' % (a['k'], a['text'], bool(a['done'])) for a in d['acts'])))"; done )
check "#152 action 58 驗收 通過: an action that only waits for it (等站長按, ask:<id>) done with the card; one with something to do after it (驗收後…, 通過後：…, even waiting for ask:<id>) moved, its wait met; a card with nothing else: no 後續 card (t1h's review)" '[ "$a8" = "$(printf "#1 有別的事 done | 1:寫說明:False 2:等站長按:True 3:站長驗收後上線說明:False 4:站長驗收 w1 通過後：收回權限:False\n#2 只等驗收 done | 1:等站長按:True\n#3 #1 的後續：有別的事 doing | 1:寫說明:False 2:站長驗收後上線說明:False 3:站長驗收 w1 通過後：收回權限:False")" ] || { printf "%s\n" "$a8"; false; }'
# ---------- ask:<cell> met only by its reply that answers the action (--answers K) or is to the one waiting (--to), not by it closing its own actions (#152 action 64) ----------
EO="$T/ev270"
e8() { rm -rf "$EO"; mkdir -p "$EO/w"
    ( cd "$EO/w"; export AGENTKIT_CONFIG="$EO/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB; f="$EO/conf/notes/tasks/1.tsv"
      mt() { printf '%s: ' "$1"; awk -F'\t' '$2 == "met" { printf "%s ", $6 }' "$f"; echo; }
      KIT_TAB=t1 "$@" task new "首頁" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task act 1 "改手機" --agent t2 >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 "看手機" --wait ask:t2 >/dev/null 2>&1
      KIT_TAB=t1 "$@" task act 1 "看平板" --wait ask:t2 >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 "看桌機" --agent t3 --wait ask:t2 >/dev/null 2>&1
      KIT_TAB=t2 "$@" task act 1 1 done --proof "做好了" >/dev/null 2>&1; mt done
      KIT_TAB=t2 "$@" task say 1 "還在改" >/dev/null 2>&1; mt progress
      KIT_TAB=t2 "$@" task say 1 "手機好了" --answers 2 >/dev/null 2>&1; mt answers
      KIT_TAB=t2 "$@" task say 1 "桌機好了" --to home/t3 >/dev/null 2>&1; mt to-owner
      KIT_TAB=t2 "$@" task say 1 "平板也好了" --to t1 >/dev/null 2>&1; mt to-waiter
      printf 'machine=mac1\n' >> "$EO/conf/office.conf"   # ask:<this machine by office.conf's name>/t2 is t2 here (#152)
      KIT_TAB=t1 "$@" task act 1 "看手錶" --wait ask:mac1/t2 >/dev/null 2>&1; KIT_TAB=t2 "$@" task say 1 "手錶好了" --answers 5 >/dev/null 2>&1; mt alias ) }
o8=$(e8 "$KIT")
check "ask:<cell>: not met by that cell closing its own action, nor a reply with neither --answers nor --to; met by --answers K, --to the action's owner or who set the wait (#152 action 64); ask:<this machine>/<tab> is that tab" '[ "$o8" = "$(printf "%s\n" "done: " "progress: " "answers: 2|answered " "to-owner: 2|answered 4|answered " "to-waiter: 2|answered 4|answered 3|answered " "alias: 2|answered 4|answered 3|answered 5|answered ")" ] || { printf "%s\n" "$o8" >&2; false; }'
if [ -n "$PWSH" ]; then o9=$(e8 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 ask:<cell> met only by its reply: the same" '[ "$o9" = "$o8" ]'
fi
# ---------- #152 action 65: the same ask:<cell> set again within the hour: not told again; set again after its answer: said ----------
e9() { rm -rf "$EO"; mkdir -p "$EO/w"; : > "$FHC/log"
    ( cd "$EO/w"; export AGENTKIT_CONFIG="$EO/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      KIT_TAB=t1 "$@" task new "首頁" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task act 1 "看手機" --wait ask:t2 >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 1 --wait ask:t2 >/dev/null 2>&1; grep -c "在等你回" "$FHC/log"
      KIT_TAB=t2 "$@" task say 1 "好了" --answers 1 >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 1 --wait ask:t2 2>&1 | grep -c "；它剛回過，要等的是哪件？改用 --wait act:#k 或 time:"
      KIT_TAB=t1 "$@" task act 1 1 --wait ask:t2 2>&1 | grep -c "它剛回過"; grep -c "在等你回" "$FHC/log" ) }
oa=$(e9 "$KIT")
check "ask:<cell> set again within the hour: told once; set again after its answer: 它剛回過 said once (#152 action 65)" '[ "$oa" = "$(printf "%s\n" 1 1 0 1)" ] || { printf "%s\n" "$oa" >&2; false; }'
if [ -n "$PWSH" ]; then ob=$(e9 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 ask:<cell> set again: the same (#152 action 65)" '[ "$ob" = "$oa" ]'; fi

finish
