#!/usr/bin/env bash
# kit task, continued from tests/sh/task9.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
# ---------- #259: for_you on each card (opened, ask, accept, none) in list/show --json and list's text; patrol closes an internal card whose actions all finished 2 hours ago ----------
FY="$T/fy259"
fy() { # fy KIT... : each card's for_you / for_you_why, list's text, then the patrol's auto-closes and each card's state and done line
    rm -rf "$FY"; mkdir -p "$FY/conf/notes/tasks" "$FY/w"; n=$(date +%s)
    ( cd "$FY/w"; export AGENTKIT_CONFIG="$FY/conf" PATH="$FHC:$PATH"; unset HC_TERMINAL_ID KIT_TAB
      KIT_TAB=t1 "$@" task new "內部修" >/dev/null 2>&1; "$@" task new "站長開的" >/dev/null 2>&1; KIT_TAB=t1 "$@" task new --by-owner "App 開的" >/dev/null 2>&1
      KIT_TAB=t1 "$@" office say --by-owner "手機說的" >/dev/null 2>&1
      KIT_TAB=t1 "$@" task new "要問" >/dev/null 2>&1; KIT_TAB=t1 "$@" pending add --keep --id q5 --task 5 "要不要上線" --choice 要 >/dev/null 2>&1
      KIT_TAB=t1 "$@" pending add --keep --id v5 --task 5 "驗收：看第五張" --choice 通過 >/dev/null 2>&1
      KIT_TAB=t1 "$@" task new "做好了" >/dev/null 2>&1; KIT_TAB=t1 "$@" pending add --keep --id v6 --task 6 "驗收：看一下" --choice 通過 --choice 要改 >/dev/null 2>&1
      KIT_TAB=t1 "$@" task new "只通知" >/dev/null 2>&1; KIT_TAB=t1 "$@" pending add --keep --fyi --id f7 --task 7 "知道一下" >/dev/null 2>&1
      "$@" event ci abc1234 fail --channel ops >/dev/null 2>&1
      "$@" task list --json 2>/dev/null | mj /dev/stdin "print(\" \".join(\"%d:%s:%s\" % (t[\"id\"], t[\"for_you\"], t[\"for_you_why\"]) for t in d[\"tasks\"]))"
      "$@" task show 5 --json 2>/dev/null | mj /dev/stdin "print(d[\"for_you\"], d[\"for_you_why\"], \",\".join([k for k in d if k!=\"level\"][18:21]))"
      "$@" task list 2>/dev/null | sed 's/（.*//'
      d() { printf '%s\tnew\t\tt1\t%s\t\n%s\ttake\t\tt1\t\t\n%s\tact\t\tt1\t修好\t|\n%s\tactdone\t\tt1\t修好\t1\t%s\n' $((n - 20000)) "$2" $((n - 20000)) $((n - 20000)) "$3" "$4" > "$FY/conf/notes/tasks/$1.tsv"; }
      d 11 "收這張" $((n - 7300)) "abc1234 CI 綠，跑了 tests/sh/task.sh 的這一段看到全過，一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十"
      printf '%s\tact\t\tt1\t再驗\t|\n%s\tactdone\t\tt1\t再驗\t2\t#7 合併\n' $((n - 9000)) $((n - 9000)) >> "$FY/conf/notes/tasks/11.tsv"
      d 12 "有驗證" $((n - 7300)) "#3 過"; printf '%s\tset\t\tt1\t跑 api.sh\tverify\n' $((n - 20000)) >> "$FY/conf/notes/tasks/12.tsv"
      d 13 "有題" $((n - 7300)) "#3 過"; KIT_TAB=t1 "$@" pending add --keep --fyi --id f13 --task 13 "順便說" >/dev/null 2>&1
      d 14 "才一小時" $((n - 3600)) "#3 過"
      d 15 "站長的" $((n - 7300)) "#3 過"; sed -i.b 's/\tnew\t\tt1\t/\tnew\t\t\t/' "$FY/conf/notes/tasks/15.tsv"; rm -f "$FY/conf/notes/tasks/15.tsv.b"
      : > "$FHC/log"; "$@" office patrol 2>&1 | grep 自動收; cp "$FHC/log" "$FY/hc"
      for f in 11 12 13 14 15; do printf '#%s ' "$f"; "$@" task show "$f" --json 2>/dev/null | mj /dev/stdin "print(d[\"state\"], d[\"proof\"])"; done
      grep "	done	" "$FY/conf/notes/tasks/11.tsv" | cut -f2,5,6 ) 2>&1
}
fy1=$(fy "$KIT")
check "for_you: an agent's card none, no tab/agent or --by-owner (task new, office say) opened, a question ask (counted, before 驗收), 驗收 accept, --fyi none, kit's event card none (#259)" '[ "$(printf "%s\n" "$fy1" | sed -n 1p)" = "8:none:不用你做事 7:none:不用你做事 6:accept:要你驗收 5:ask:有 1 題要你答 4:opened:你開的 3:opened:你開的 2:opened:你開的 1:none:不用你做事" ]'
check "task show --json: for_you, for_you_why after stuck_you (#259)" '[ "$(printf "%s\n" "$fy1" | sed -n 2p)" = "ask 有 1 題要你答 stuck_you,for_you,for_you_why" ]'
check "task list: a card for you starts with why (#259)" 'printf "%s\n" "$fy1" | grep -qx "【有 1 題要你答】#5 \[new\] 要問" && printf "%s\n" "$fy1" | grep -qx "【要你驗收】#6 \[new\] 做好了" && printf "%s\n" "$fy1" | grep -qx "【你開的】#2 \[new\] 站長開的" && printf "%s\n" "$fy1" | grep -qx "#1 \[new\] 內部修"'
check "patrol: a card not for you, every action done 2 hours, no verify: done with the actions' proofs (cut) and 內部卡做完自動收; not with verify, an open question, done an hour ago, or yours; no one woken (#259)" '[ "$(printf "%s\n" "$fy1" | grep -c 自動收了)" = 1 ] && printf "%s\n" "$fy1" | grep -qx "#11 done 自動收：行動都做完 2 小時，#1 abc1234 CI 綠，跑了 tests/sh/task.sh 的這一段看到全過，一二三四五六七八九十一二三四五六七八…；#2 #7 合併" && printf "%s\n" "$fy1" | grep -qx "#12 doing None" && printf "%s\n" "$fy1" | grep -qx "#13 doing None" && printf "%s\n" "$fy1" | grep -qx "#14 doing None" && printf "%s\n" "$fy1" | grep -qx "#15 doing None" && printf "%s\n" "$fy1" | grep -q "^done	內部卡做完自動收	$" && ! grep -q "#11" "$FY/hc"'
if [ -n "$PWSH" ]; then fy2=$(fy "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 #259 for_you, list text, patrol auto-close: the same" 'same "$fy1" "$fy2"'; fi
# ---------- #234 screenshots on a card (act K done --shot, say --shot, kit task shot; far cards: the bytes on hc exec's stdin); #261 --wait ci:<sha> on a rerun, ci:<sha>@next (kit 0.32.37, kit api 1.66) ----------
SS="$T/shots"; mkdir -p "$SS/img"
printf '\211PNG\r\n\032\nshot-one' > "$SS/img/a b.png"; printf 'GIF89a-two' > "$SS/img/c.GIF"; printf 'not an image' > "$SS/img/d.png"; printf 'x' > "$SS/img/e.txt"
{ printf '\211PNG\r\n\032\n'; head -c 5242880 /dev/zero; } > "$SS/img/big.png"
shn() { sed -E 's/[0-9]{10}-(say|[0-9]+)-/T-\1-/g; s/[0-9]{2}:[0-9]{2}/HH:MM/g'; }   # a shot's time, a clock time: the same in each run
sh1() { # sh1 KIT... : action 1 done with two shots, a say with one; refused (rc, message): not an image, a text file, too big, the same name twice, --shot on a new action; show text; shots; shot --base64 back to the bytes, --path; a traversal, a name not on the card
    rm -rf "$SS/c" "$SS/w"; mkdir -p "$SS/c/tabs/t4" "$SS/w"; printf 'agent\tdev\n' > "$SS/c/tabs/t4/tab.tsv"
    ( cd "$SS/w"; export AGENTKIT_CONFIG="$SS/c" KIT_TAB=t4; I="$SS/img"
      "$@" task new "附圖" >/dev/null 2>&1; "$@" task act 1 "改畫面" >/dev/null 2>&1; "$@" task act 1 "再看" >/dev/null 2>&1
      for f in d.png e.txt big.png; do "$@" task act 1 1 done --proof "看了 /etc/hosts" --shot "$I/$f" 2>&1 | sed "s|$I/||"; echo "rc=${PIPESTATUS[0]}"; done
      "$@" task say 1 "兩張" --shot "$I/a b.png" --shot "$I/a b.png" 2>&1 | sed "s|$I/||"; "$@" task act 1 "新的" --shot "$I/c.GIF" 2>&1; "$@" task act 1 2 --shot "$I/c.GIF" --wait time:23:59 2>&1
      "$@" task act 1 1 done --proof "看了 /etc/hosts" --shot "$I/a b.png" --shot "$I/c.GIF" 2>&1; "$@" task say 1 "畫面這樣" --shot "$I/a b.png" 2>&1
      "$@" task show 1 | grep -E '^行動 #1|截圖|畫面這樣'
      "$@" task show 1 --json | mj /dev/stdin "print([(s['name'], s['act'], s['by'], s['bytes'], s['at'] > 1e12) for s in d['shots']], [e['extra'] for e in d['thread'] if e['kind'] == 'shot'])"
      n=$("$@" task show 1 --json | mj /dev/stdin "print(d['shots'][0]['name'])")
      "$@" task shot 1 "$n" | base64 --decode | cmp - "$I/a b.png" && echo "base64 back"; "$@" task shot 1 "$n" --base64 | base64 --decode | cmp - "$I/a b.png" && echo "--base64 back"
      [ "$("$@" task shot 1 "$n" --path)" = "$SS/c/notes/tasks/1.shots/$n" ] && echo "--path here"
      "$@" task shot 1 ../1.tsv 2>&1; echo "rc=$?"; "$@" task shot 1 1-say-x.png 2>&1
    ) | shn
}
s1=$(sh1 "$KIT")
check "#234 --shot: refused (not an image, not png/jpg/webp/gif, over 5 MB, a name twice, not on a done or say); act K done and say keep each under <N>.shots with a shot line; show lists 截圖：; show --json shots; task shot --base64 (default) / --path; a traversal or a name not on the card: not_found" 'same "$s1" "$(cat <<EOF
kit: --shot 不是圖檔（內容不是 png、jpg、webp、gif）：d.png
rc=1
kit: --shot 只收 png、jpg、jpeg、webp、gif 圖檔：e.txt
rc=1
kit: --shot 的圖最多 5 MB：big.png（5242888 bytes）
rc=1
kit: --shot 同一個檔名給了兩次：a_b.png
kit: --shot 只給 kit task act N K done 和 kit task say
kit: --shot 只給 kit task act N K done 和 kit task say
  這張卡還沒人接：記成 dev 接（做它的行動）
任務 #1 的行動 #1 做完了：改畫面
記在任務 #1 了
行動 #1：改畫面（dev，做完了，驗證過：看了 /etc/hosts）
  截圖：T-1-a_b.png
  截圖：T-1-c.GIF
  剛剛 dev：畫面這樣
    截圖：T-say-a_b.png
[('"'"'T-1-a_b.png'"'"', 1, '"'"'dev'"'"', 16, True), ('"'"'T-1-c.GIF'"'"', 1, '"'"'dev'"'"', 10, True), ('"'"'T-say-a_b.png'"'"', None, '"'"'dev'"'"', 16, True)] ['"'"'1|16'"'"', '"'"'1|10'"'"', '"'"'|16'"'"']
base64 back
--base64 back
--path here
kit: 任務 #1 沒有這張截圖：../1.tsv
rc=1
kit: 任務 #1 沒有這張截圖：1-say-x.png
EOF
)" && [ "$(ls "$SS/c/notes/tasks/1.shots" | wc -l | tr -d " ")" = 3 ]'
if [ -n "$PWSH" ]; then s2=$(sh1 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 #234 --shot, shots, task shot: the same" 'same "$s1" "$s2"'; fi
FS="$SS/fhc"; mkdir -p "$FS" "$SS/far/tabs/t5"; printf 'agent\tdev5\n' > "$SS/far/tabs/t5/tab.tsv"; printf 'tasks=store\nmachine=far1\n' > "$SS/far/office.conf"
{   # a fake hc: exec --on store runs kit ($FARK: that kit) with the cards' config, its --env only; -i: what is piped in goes to it
    printf '#!/bin/sh\nprintf "%%s\\n" "$*" >> "%s/log"\n[ "$1" = exec ] || { echo "{\\"queued\\":true}"; exit 0; }\n' "$FS"
    printf 'shift 3; unset HC_TERMINAL_ID KIT_TAB KIT_AGENT KIT_TAB_TASK KIT_SHOT_IN; i=\n'
    printf 'while [ "$1" != -- ]; do case $1 in --env) export "$2"; shift 2;; -i) i=1; shift;; *) shift 2;; esac; done\n'
    printf 'shift 2; [ -n "$i" ] || exec </dev/null; cd / && AGENTKIT_CONFIG="%s" exec $FARK "$@"\n' "$SS/c"
} > "$FS/hc"; chmod +x "$FS/hc"
sh2() { # sh2 KIT... : (FARK: the cards' kit) from far1/t5: act 2 done with a shot and a say with one, sent to the cards; their files there, the bytes the same; task shot there, back here; nothing kept here
    rm -rf "$SS/c" "$SS/w"; mkdir -p "$SS/c" "$SS/w"; : > "$FS/log"; ( cd "$SS/w"; AGENTKIT_CONFIG="$SS/c" "$KIT" task new "遠端附圖" >/dev/null 2>&1; AGENTKIT_CONFIG="$SS/c" "$KIT" task act 1 "一" >/dev/null 2>&1; AGENTKIT_CONFIG="$SS/c" "$KIT" task act 1 "二" --agent far1/t5 >/dev/null 2>&1 )
    ( cd "$SS/w"; export AGENTKIT_CONFIG="$SS/far" HC_TERMINAL_ID=t5 PATH="$FS:$PATH"; I="$SS/img"
      "$@" task act 1 2 done --proof "看了 /etc/hosts" --shot "$I/a b.png" 2>&1; "$@" task say 1 "遠端的圖" --shot "$I/c.GIF" 2>&1
      "$@" task say 1 "不是圖" --shot "$I/d.png" 2>&1; echo "rc=$?"
      ls "$SS/c/notes/tasks/1.shots" | shn; for f in "$SS/c/notes/tasks/1.shots"/*; do case $f in *a_b.png) cmp "$f" "$I/a b.png" && echo "a same there";; *c.GIF) cmp "$f" "$I/c.GIF" && echo "c same there";; esac; done
      n=$(cd "$SS/c/notes/tasks/1.shots" && ls | head -n 1); "$@" task shot 1 "$n" | base64 --decode | cmp - "$I/a b.png" && echo "shot back here"
      grep -c -- "^exec --on store --timeout 60 -i --env KIT_TASKS_HERE=1 --env KIT_SHOT_IN=1 --env KIT_TAB=far1/t5 --env KIT_AGENT=dev5 -- kit task act --shot a_b.png 1 2 done --proof" "$FS/log"
      [ ! -d "$SS/far/notes" ] && echo "nothing here" ) | shn
}
f1=$(FARK="$KIT" sh2 "$KIT")
check "#234 far cards (tasks=): the image goes on hc exec -i (KIT_SHOT_IN=1) with its name, kept on the cards machine byte for byte; a non-image refused here; task shot comes back" 'same "$f1" "$(printf "  這張卡還沒人接：記成 dev5 接（做它的行動）\n任務 #1 的行動 #2 做完了：二\n記在任務 #1 了\nkit: --shot 不是圖檔（內容不是 png、jpg、webp、gif）：%s/img/d.png\nrc=1\nT-2-a_b.png\nT-say-c.GIF\na same there\nc same there\nshot back here\n1\nnothing here" "$SS")"'
if [ -n "$PWSH" ]; then f2=$(FARK="$PWSH -NoProfile -File $HERE/../windows/kit.ps1" sh2 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 #234 far cards: the same (kit.ps1 here and there)" 'same "$f1" "$f2"'; fi
rr() { # rr KIT... : abc1234 red, then queued again (a rerun): action 1 waits ci:abc1234; def5678 red: action 2 waits ci:def5678@next, action 3 ci:def5678 (said: @next); then both green
    rm -rf "$SS/c" "$SS/w"; mkdir -p "$SS/c" "$SS/w"
    ( cd "$SS/w"; export AGENTKIT_CONFIG="$SS/c"; "$@" task new "重跑" >/dev/null 2>&1
      "$@" event ci abc1234 fail >/dev/null 2>&1; "$@" event ci abc1234 queued >/dev/null 2>&1; "$@" event ci def5678 fail >/dev/null 2>&1
      "$@" task act 1 "等重跑" --wait ci:abc1234 2>&1; "$@" task act 1 "等下一次" --wait ci:def5678@next 2>&1; "$@" task act 1 "等舊的" --wait ci:def5678 2>&1
      "$@" task act 1 "壞的" --wait pr:3@next 2>&1; echo "rc=$?"
      cut -f2,5,6 "$SS/c/notes/tasks/1.tsv" | grep "^met" | sed "s/^/before: /"
      "$@" event ci abc1234 ok >/dev/null 2>&1; "$@" event ci def5678 ok >/dev/null 2>&1
      cut -f2,5,6 "$SS/c/notes/tasks/1.tsv" | grep "^met" ) | shn
}
r1=$(rr "$KIT")
check "#261 --wait ci:<sha>: its result, then queued again (a rerun): waits for the rerun; ci:<sha>@next: the old red not counted, met by the next result; a red without @next: met, says @next; @next only on ci, scratch" 'same "$r1" "$(cat <<EOF
任務 #1 記下行動 #1：等重跑（等 ci:abc1234，預計 40 分鐘內）
任務 #1 記下行動 #2：等下一次（等 ci:def5678，預計 40 分鐘內，等下一次結果（之前的不算））
任務 #1 記下行動 #3：等舊的（等 ci:def5678；已經紅了（HH:MM），不用等，現在就做（重跑同一個 sha：--wait ci:def5678@next 等下一次結果））
kit: 不對的鍵：pr:3@next（ci、scratch、review：7 到 40 位的 sha，或檔案的整串 sha256（64 位）；ci 還沒推：next@<repo>（英文字母、數字、. _ -）；pr、deploy：PR 號碼；ask：kit pending 的名字、agent、格子或 <機器>/<格>；on：小寫英文字母、數字、-，最多 40 個字；act：<卡>#<行動>（同一張卡 #<行動>）；time：HH:MM、明天 HH:MM、12/10 HH:MM、2026-12-10 HH:MM 或 Unix 秒）
rc=1
before: met	設等待前就到了：ci def5678 紅（HH:MM）	3|fail
met	設等待前就到了：ci def5678 紅（HH:MM）	3|fail
met		1|ok
met		2|ok
EOF
)"'
if [ -n "$PWSH" ]; then r2=$(rr "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 #261 rerun wait, @next: the same" 'same "$r1" "$r2"'; fi

finish
