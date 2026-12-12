#!/usr/bin/env bash
# kit task, continued from tests/sh/task11.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
shn() { sed -E 's/[0-9]{10}-(say|[0-9]+)-/T-\1-/g; s/[0-9]{2}:[0-9]{2}/HH:MM/g'; }   # a shot's time, a clock time: the same in each run
EO="$T/ev270"
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
# ---------- #79 action 29: more kinds of evidence in --proof (still a warning only) ----------
pv() { rm -rf "$EO"; mkdir -p "$EO/w" "$EO/home/.config/herdr-app/mods/agent-page/.pages/t1" "$EO/conf"; : > "$EO/home/.config/herdr-app/mods/agent-page/.pages/t1/1210-0000-證據頁.html"
    printf '1796700000\taccept-251\t驗收\t通過\tbox\tt1\tdev\t\t\tdesktop\t\n' > "$EO/conf/decisions.log"; printf '\211PNG\r\n\032\n\0\0\0\rIHDRxx' > "$EO/w/a.png"
    ( cd "$EO/w"; export AGENTKIT_CONFIG="$EO/conf" HOME="$EO/home" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB; export KIT_TAB=t1
      "$@" task new "證據" >/dev/null 2>&1; for i in 1 2 3 4 5 6 7 8 9; do "$@" task act 1 "第 $i 件" >/dev/null 2>&1; done; i=0
      for pf in "站長答 accept-251：通過" "看了 run 48309121273 全綠" "寫在 home:notes/x.md" "kit 0.32.43 出版了" "v1.2 released" "寫在說明頁 1210-0000-證據頁.html，請看" "kit 0.32.43 好了，答 accept-999" "做好了，沒問題"; do
          i=$((i + 1)); printf '%s ' "$("$@" task act 1 $i done --proof "$pf" 2>&1 | grep -c 提醒)"; done
      printf '%s\n' "$("$@" task act 1 9 done --proof "截了圖看過" --shot a.png 2>&1 | grep -c 提醒)" ) }
pv1=$(pv "$KIT")
check "--proof: an answered question's id, a GitHub run id, <machine>:<path>, a version and 出版/released, a page's file name, --shot are evidence; a version alone, an unanswered id, words: 提醒 (#79 action 29)" '[ "$pv1" = "0 0 0 0 0 0 1 1 0" ] || { printf "%s\n" "$pv1" >&2; false; }'
if [ -n "$PWSH" ]; then pv2=$(pv "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 --proof evidence: the same (#79 action 29)" '[ "$pv2" = "$pv1" ]'; fi
# ---------- #305: an hc with tiers: event and 標成做完了 notices --digest, a verdict, an answer, red --now; take/--off/done: hc label task=<cards> ----------
ET="$T/ev305"; mkdir -p "$ET/bin"
printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl --queue --digest --now K=V"; exit 0;; esac\ncase $1 in ls|get) echo "{}"; exit 0;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$ET" > "$ET/bin/hc"; chmod +x "$ET/bin/hc"
tr5() { rm -rf "$ET/w" "$ET/conf"; mkdir -p "$ET/w"; : > "$ET/log"
    ( cd "$ET/w"; export AGENTKIT_CONFIG="$ET/conf" PATH="$ET/bin:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      KIT_TAB=t1 "$@" task new "一" >/dev/null 2>&1; KIT_TAB=t1 "$@" task new "二" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task take 1 >/dev/null 2>&1; KIT_TAB=t1 "$@" task take 2 >/dev/null 2>&1; KIT_TAB=t1 "$@" task take 1 --off >/dev/null 2>&1
      KIT_TAB=t2 "$@" task act 2 "審" --wait review:abcdef1 >/dev/null 2>&1; KIT_TAB=t2 "$@" task act 2 "等綠" --wait ci:bcdef12 >/dev/null 2>&1
      KIT_TAB=t3 "$@" task act 2 "t3 寫的" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 2 3 done --proof "測過 #2" >/dev/null 2>&1
      "$@" event review abcdef1 ok >/dev/null 2>&1; "$@" event ci bcdef12 ok >/dev/null 2>&1; KIT_TAB=t1 "$@" task done 2 "下次早點" --proof "測過 #2" --all >/dev/null 2>&1 )
    grep -E "^(label|send)" "$ET/log" | sed -E "s/(--(digest|now|queue)) .*/\1/; s/^(send --json --(digest|now) t[0-9]+).*/\1/" | cut -d' ' -f1-4; }
o5=$(tr5 "$KIT")
check "an hc with tiers: 標成做完了 and event notices --digest, a review verdict --now; take, take --off, done: hc label <tab> task=<its cards, newest first> (#305)" '[ "$o5" = "$(printf "%s\n" "label t1 task=1" "label t1 task=2,1" "label t1 task=2" "send --json --digest" "send --json --now" "send --json --digest" "label t1 task=")" ] || { printf "%s\n" "$o5" >&2; false; }'
if [ -n "$PWSH" ]; then o6=$(tr5 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 tiers and labels: the same (#305)" '[ "$o6" = "$o5" ]'; fi
if [ -n "${KIT_RS:-}" ]; then   # (kit-rs: a meeting called --now, #305)
    mt=$( rm -rf "$ET/w" "$ET/conf"; mkdir -p "$ET/w" "$ET/conf/tabs/t2"; printf 'agent\trev\n' > "$ET/conf/tabs/t2/tab.tsv"; : > "$ET/log"
        cd "$ET/w"; export AGENTKIT_CONFIG="$ET/conf" PATH="$ET/bin:$PATH"; unset HC_TERMINAL_ID KIT_TAB
        KIT_TAB=t1 "$KIT" task new "定案" >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task meet 1 "用哪個做法" --with rev >/dev/null 2>&1; grep "^send" "$ET/log" | cut -d" " -f1-4 )
    check "kit task meet: the meeting's question --now (#305)" '[ "$mt" = "send --json --now t2" ]'; fi

# ---------- 0.32.42: --wait act:<card>#<action> met by that action done or dropped, not a reply (#152 action 49); --wait review:<a file> its sha256, the reviewer stuck: its review to reviewer.backup= (#275); a 要你按 whose only way is a page: refused (#152 action 48) ----------
EA="$T/ev49"; mkdir -p "$EA/bin"
printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\ncase $1 in ls) echo {}; exit;; get) [ "$2" = t2 ] && [ -f "%s/blocked" ] && s=blocked || s=idle; echo "{\\"pid\\": 1, \\"status\\": {\\"state\\": \\"$s\\"}, \\"foreground\\": {\\"name\\": \\"claude\\"}}"; exit;; esac\nprintf "%%s\\n" "$*" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$EA" "$EA" > "$EA/bin/hc"; chmod +x "$EA/bin/hc"
ea() { # ea KIT... : waits on another action; then a file sent for review; then pending adds whose only way is a page (each rc)
    rm -rf "$EA/w" "$EA/conf" "$EA/log"; mkdir -p "$EA/w"
    ( cd "$EA/w"; export AGENTKIT_CONFIG="$EA/conf" PATH="$EA/bin:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      KIT_TAB=t1 "$@" task new "首頁" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 "改手機" --agent t2 >/dev/null 2>&1
      KIT_TAB=t1 "$@" task new "別張" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 2 "等首頁改好" --wait act:1#1 >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 "看手機" --wait act:#1 >/dev/null 2>&1
      KIT_TAB=t1 "$@" task show 2 2>/dev/null | grep -c "等 #1 行動 1 做完"
      KIT_TAB=t2 "$@" task say 1 --kind reply "接了、在做" >/dev/null 2>&1
      echo "reply: $(cat "$AGENTKIT_CONFIG/notes/tasks/1.tsv" "$AGENTKIT_CONFIG/notes/tasks/2.tsv" | awk -F'\t' '$2 == "met"' | wc -l | tr -d ' ')"
      KIT_TAB=t2 "$@" task act 1 1 done --proof "做好了 https://example.com/m" >/dev/null 2>&1
      for i in 1 2; do awk -F'\t' -v i=$i '$2 == "met" { print i, $6 }' "$AGENTKIT_CONFIG/notes/tasks/$i.tsv"; done
      KIT_TAB=t1 "$@" task act 2 "x" --wait act:9#1 >/dev/null 2>&1 || echo "no card: refused"
      KIT_TAB=t1 "$@" task act 1 "第三" --agent t2 >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 2 "等第三" --wait act:1#3 >/dev/null 2>&1
      KIT_TAB=t2 "$@" task act 1 3 drop --why "首頁改版取消，這項併進別張卡一起做" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task act 2 "晚到的" --wait act:1#1 >/dev/null 2>&1
      awk -F'\t' '$2 == "met" { print 2, $6 }' "$AGENTKIT_CONFIG/notes/tasks/2.tsv"
      printf 'x' > a.html; KIT_TAB=t1 "$@" task new "審檔" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 3 "等審" --wait review:a.html >/dev/null 2>&1
      KIT_TAB=t1 "$@" task act 3 "等審 2" --wait review:nope.html >/dev/null 2>&1 || echo "no file: refused"
      h=$(printf 'x' | shasum -a 256 | cut -c1-64); grep -c "	set	.*	$h	sent$" "$AGENTKIT_CONFIG/notes/tasks/3.tsv"; grep -c "回「$h 給過」" "$AGENTKIT_CONFIG/notes/tasks/3.tsv"
      KIT_TAB=t9 "$@" task say 3 "給過" >/dev/null 2>&1; KIT_TAB=t9 "$@" task say 3 "${h:0:8} 給過" >/dev/null 2>&1; KIT_TAB=t9 "$@" task say 3 "$h 給過" >/dev/null 2>&1; awk -F'\t' '$2 == "met" { print 3, $6 }' "$AGENTKIT_CONFIG/notes/tasks/3.tsv"
      for x in "要你按：打開說明頁按裡面的鈕|" "要你按：打開說明頁按裡面的鈕|--by-hand|只有他的帳號能登" "要你按：打開說明頁按裡面的鈕|--step|按同意|--open|https://example.com/p.html" "要你同意：說明頁的做法|--choice|可以|--choice|不行" "要你看：說明頁的設計稿|"; do
          IFS='|' read -r t a b c d e <<< "$x"
          if o=$("$@" pending add --no-task t --keep "$t" --page https://example.com/p.html ${a:+"$a"} ${b:+"$b"} ${c:+"$c"} ${d:+"$d"} ${e:+"$e"} 2>&1); then printf 'ok '; else printf 'no '; fi; case $o in *"做成 --step"*) printf 'msg ';; esac
      done; echo )
}
ea1=$(ea "$KIT")
ea0=$(printf '%s\n' 1 "reply: 0" "1 2|done" "2 1|done" "no card: refused" "2 1|done" "2 2|drop" "2 3|done" "no file: refused" 1 1 "3 1|ok" "no msg ok ok ok ok ")
check "--wait act:<card>#<action> (act:#K this card): 等 #N 行動 k 做完; a reply does not meet it, its done (done) or drop (drop) does, one done before the wait now; no such action: refused; --wait review:<file>: its whole sha256 sent on the card, only a 給過 naming all 64 (not 8) passes; 要你按 with only a page: refused, --by-hand, --step --open, choices, 要你看: posted" 'same "$ea1" "$ea0"'
if [ -n "$PWSH" ]; then ea2=$(ea "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 act: waits, review:<file>, 要你按 with only a page: the same" 'same "$ea2" "$ea1"'; fi
eb() { # eb : reviewer=t2 stuck (hc: blocked): patrol gives its open action to reviewer.backup=t9, says so on the card; t2 back: told once
    rm -rf "$EA/w" "$EA/conf" "$EA/log" "$EA/blocked"; mkdir -p "$EA/w" "$EA/conf"; printf 'reviewer=t2\nreviewer.backup=t9\n' > "$EA/conf/office.conf"
    ( cd "$EA/w"; export AGENTKIT_CONFIG="$EA/conf" PATH="$EA/bin:$PATH" KIT_REVIEW_STUCK=0; unset HC_TERMINAL_ID KIT_TAB
      KIT_TAB=t1 "$KIT" task new "審 PR" >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task act 1 "請 t2 審 abc1234" --agent t2 >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task act 1 "自己的" >/dev/null 2>&1
      "$KIT" office patrol >/dev/null 2>&1; echo "live: $(grep -c '	give	' "$AGENTKIT_CONFIG/notes/tasks/1.tsv")"
      : > "$EA/blocked"; "$KIT" office patrol >/dev/null 2>&1; echo "first seen: $(grep -c '	give	' "$AGENTKIT_CONFIG/notes/tasks/1.tsv")"
      "$KIT" office patrol >/dev/null 2>&1; awk -F'\t' '$2 == "give" { print $6 } $2 == "notice" && index($5, "巡邏：審查格 t2") { print "notice" }' "$AGENTKIT_CONFIG/notes/tasks/1.tsv"
      "$KIT" office patrol >/dev/null 2>&1; echo "again: $(grep -c '	give	' "$AGENTKIT_CONFIG/notes/tasks/1.tsv")"
      rm -f "$EA/blocked"; "$KIT" office patrol >/dev/null 2>&1; "$KIT" office patrol >/dev/null 2>&1; grep -c "^send .*review-back.* t2 .*改給 t9：#1 行動 1" "$EA/log" )
}
ec() { # ec KIT... : a question on card 1 (title, channel) and one on no card: task_title, task_channel in kit pending --json (#283)
    rm -rf "$EA/w" "$EA/conf"; mkdir -p "$EA/w"
    ( cd "$EA/w"; export AGENTKIT_CONFIG="$EA/conf" PATH="$EA/bin:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      "$@" task new "手機上的卡" --channel ops >/dev/null 2>&1; "$@" task set 1 title "改過的卡名" >/dev/null 2>&1
      "$@" pending add --keep --id tt1 --task 1 "要你同意：看得到卡名" --choice 可以 --choice 不行 >/dev/null 2>&1; "$@" pending add --no-task t --keep --id tt2 "要你同意：沒有卡" --choice 可以 >/dev/null 2>&1
      "$@" pending --json 2>/dev/null | python3 -Ic "import json,sys;d=json.load(sys.stdin);print(sorted((p['id'],p['task'],p['task_title'],p['task_channel'],p['no_task']) for p in d['pending']))"
      o=$(HC_TERMINAL_ID=t9 "$@" pending add --keep --id tt3 "要你決定：哪張卡都不是" --choice 好 2>&1) && echo "no card: posted" || case $o in *"--task <卡號>"*"--no-task"*) echo "no card: refused";; *) echo "no card: other";; esac
      "$@" pending add --keep --id tt4 --task 1 --no-task "兩個都給" "要你決定：x" --choice 好 >/dev/null 2>&1 || echo "both: refused"
      "$@" pending add --keep --id tt5 "要你決定：腳本掛的（不在格裡）" --choice 好 >/dev/null 2>&1 && echo "script: posted"; "$@" pending done tt5 >/dev/null 2>&1
      o=$("$@" pending 2>/dev/null); printf '%s\n' "$o" | grep "^tt1："; printf '%s\n' "$o" | grep -x "  沒有卡：t" )
}
ec1=$(ec "$KIT")
check "pending --json: a question on a card has task_title, task_channel from it (the newest title); none: null (#283); a question for jay with no card (no --task, no taken card) from an agent's tab: refused (a script outside a tab: posted), says --task / --no-task; --no-task: posted, its why shown; both: refused; kit pending: #N 卡名： in front" '[ "$(printf "%s\n" "$ec1" | sed -n 1p)" = "[('"'"'tt1'"'"', 1, '"'"'改過的卡名'"'"', '"'"'ops'"'"', None), ('"'"'tt2'"'"', None, None, None, '"'"'t'"'"')]" ] && [ "$(printf "%s\n" "$ec1" | sed -n 2,4p)" = "$(printf "no card: refused\nboth: refused\nscript: posted")" ] && printf "%s\n" "$ec1" | grep -q "^tt1：#1 改過的卡名：要你同意：看得到卡名（" && printf "%s\n" "$ec1" | grep -qx "  沒有卡：t"'
if [ -n "$PWSH" ]; then ec2=$(ec "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 pending --json task_title, task_channel: the same (#283)" '[ "$ec2" = "$ec1" ]'; fi
eb1=$(eb)
check "reviewer= stuck past KIT_REVIEW_STUCK: patrol gives its open action (not others) to reviewer.backup=, a notice on the card, once; back live: told once (#275)" '[ "$eb1" = "$(printf "%s\n" "live: 0" "first seen: 0" "1|t9" "notice" "again: 1" 1)" ]'

# ---------- #152 action 59: a dropped action does not wake the ones --after it; it says who waits, act N K --after J re-points ----------
ed() { # ed KIT... : 3 after 1, 2 after 1; 1 dropped (no wake, the hint); 2 shown 在等；3 re-pointed to 4; 4 done wakes 3, not 2
    rm -rf "$EA/w" "$EA/conf" "$EA/log"; mkdir -p "$EA/w"
    ( cd "$EA/w"; export AGENTKIT_CONFIG="$EA/conf" PATH="$EA/bin:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      KIT_TAB=t1 "$@" task new "改接" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 "舊做法" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task act 1 "接著甲" --after 1 >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 "接著乙" --after 1 >/dev/null 2>&1
      KIT_TAB=t1 "$@" task act 1 1 drop --why "需求取消，站長說不要了，改用新做法" 2>&1
      KIT_TAB=t1 "$@" task show 1 2>/dev/null | grep '^行動 #2'
      KIT_TAB=t1 "$@" task act 1 "新做法" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 3 --after 4 2>&1; KIT_TAB=t1 "$@" task act 1 3 --after 3 2>&1; echo "rc=$?"
      : > "$EA/log"; KIT_TAB=t1 "$@" task act 1 4 done --proof "做好了 #12" 2>&1 | grep -c '輪到行動 #3'; grep -c '輪到你了' "$EA/log" ) 2>&1 | shn
}
ed1=$(ed "$KIT")
ed0=$(printf '%s\n' "  這張卡還沒人接：記成 t1 接（做它的行動）" "任務 #1 的行動 #1 收掉了（不做：需求取消，站長說不要了，改用新做法）：舊做法" "  行動 #2 在等 #1，#1 收掉了不會叫醒它：改接別的行動用 kit task act 1 2 --after <行動>" "  行動 #3 在等 #1，#1 收掉了不會叫醒它：改接別的行動用 kit task act 1 3 --after <行動>" \
    "行動 #2：接著甲（t1，等 #1，在等：#1 已取消，要改接）" "任務 #1 的行動 #3 改等 #4 做完：接著乙" "kit: 行動不能等自己（它是 #3）" "rc=1" 1 1)
check "a drop wakes no one --after it, says who waits and how to re-point; show: 在等：#1 已取消，要改接; act N K --after J re-points, J done wakes K (#152 action 59)" 'same "$ed1" "$ed0"'
if [ -n "$PWSH" ]; then ed2=$(ed "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 drop, after, re-point: the same (#152 action 59)" 'same "$ed2" "$ed1"'; fi

# ---------- #152 action 63: an action given to the owner is refused (kit pending add --task N); <machine>/<tab> that machine lacks, another has ----------
EO="$T/ev63"; mkdir -p "$EO/bin"
printf '#!/bin/sh\ncase "$1 $2" in "get far1/t3") exit 3;; "get t3") echo "{}"; exit 0;; "machine ls") echo "{\\"machines\\": []}"; exit 0;; esac\nexit 0\n' > "$EO/bin/hc"; chmod +x "$EO/bin/hc"
eo() { # eo KIT... : --agent jay, home/jay, 站長, far1/t3 (far1 has no t3, here has): each refused; K --agent jay too
    rm -rf "$EO/w" "$EO/conf"; mkdir -p "$EO/w"
    ( cd "$EO/w"; export AGENTKIT_CONFIG="$EO/conf" PATH="$EO/bin:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      KIT_TAB=t1 "$@" task new "派工" >/dev/null 2>&1
      for a in jay home/jay 站長 far1/t3; do KIT_TAB=t1 "$@" task act 1 "給 $a" --agent "$a" 2>&1; echo "rc=$?"; done
      KIT_TAB=t1 "$@" task act 1 "先開一件" >/dev/null 2>&1; KIT_TAB=t1 "$@" task act 1 1 --agent jay 2>&1; echo "rc=$?" )
}
eo1=$(eo "$KIT"); o='kit: 行動不能派給站長（%s）：要站長做的事掛成題目，kit pending add "…" --task 1\nrc=1\n'
eo0=$(printf "$o$o$o" jay home/jay 站長; printf '%s\n' "kit: 叫不到 far1/t3：這台的 hc 沒有這一格，是不是 t3？（別台的格子寫 機器/格子）" "rc=1"; printf "$o" jay)
check "--agent the owner (jay, <machine>/jay, 站長): refused, kit pending add --task N said; <machine>/<tab> that machine has not, here has: refused, the address said (#152 action 63)" '[ "$eo1" = "$eo0" ]'
if [ -n "$PWSH" ]; then eo2=$(eo "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 --agent the owner, a far tab its machine lacks: the same (#152 action 63)" '[ "$eo2" = "$eo1" ]'; fi

# ---------- #152 action 54 (kit-rs): --wait ci:next@<repo>, not pushed yet: met by the next ci result kit event gives with --repo <repo> ----------
if [ -n "${KIT_RS:-}" ]; then
    cn=$( rm -rf "$EA/w" "$EA/conf" "$EA/log"; mkdir -p "$EA/w"; cd "$EA/w"; export AGENTKIT_CONFIG="$EA/conf" PATH="$EA/bin:$PATH"; unset HC_TERMINAL_ID KIT_TAB
        mt() { awk -F'\t' '$2 == "met"' "$AGENTKIT_CONFIG/notes/tasks/1.tsv" | wc -l | tr -d ' '; }
        KIT_TAB=t1 "$KIT" task new "推之前" >/dev/null 2>&1; KIT_TAB=t1 "$KIT" task act 1 "等 kit 下一個的結果" --wait ci:next@agentkit >/dev/null 2>&1; echo "set: $?"
        KIT_TAB=t1 "$KIT" task act 1 "壞的" --wait ci:next@ >/dev/null 2>&1 || echo "empty: refused"
        KIT_TAB=t1 "$KIT" task act 1 "壞的" --wait "ci:next@a/b" >/dev/null 2>&1 || echo "slash: refused"
        "$KIT" event ci abcdef1 ok --repo agentkit2 >/dev/null 2>&1; echo "another repo: $(mt)"
        "$KIT" event ci abcdef1 ok >/dev/null 2>&1; echo "no --repo: $(mt)"
        "$KIT" event ci abcdef2 running --repo agentkit >/dev/null 2>&1; echo "running: $(mt)"
        "$KIT" event ci abcdef2 ok --repo agentkit >/dev/null 2>&1; awk -F'\t' '$2 == "met" { print $6 }' "$AGENTKIT_CONFIG/notes/tasks/1.tsv"
        "$KIT" event pr 5 merged --repo agentkit >/dev/null 2>&1 || echo "pr --repo: refused" )
    check "--wait ci:next@<repo> (#152 action 54): set with no sha; met only by kit event ci <sha> ok|fail --repo <that repo> (not another repo, not without --repo, not running); --repo only on ci" '[ "$cn" = "$(printf "%s\n" "set: 0" "empty: refused" "slash: refused" "another repo: 0" "no --repo: 0" "running: 0" "1|ok" "pr --repo: refused")" ] || { printf "%s\n" "$cn" >&2; false; }'
fi

finish
