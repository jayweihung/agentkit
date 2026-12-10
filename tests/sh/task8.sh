#!/usr/bin/env bash
# kit task, continued from tests/sh/task7.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
FH5="$TK/fhc5"; mkdir -p "$FH5"
printf '#!/bin/sh\ncase "$*" in "get t81 --json") echo "{\\"foreground\\":{\\"name\\":\\"bash\\"}}"; exit 0;; "get t82 --json"|"get t83 --json") echo "{\\"foreground\\":{\\"name\\":\\"2.1.0\\"}}"; exit 0;; *--help) echo "--ttl"; exit 0;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$FH5" > "$FH5/hc"; chmod +x "$FH5/hc"
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
# #193: a wait set again drops the old wait's wake still queued; a --kind fyi with no question says 不用回 (the reply check leaves it)
story193() { # story193 KIT... : the unqueue a new wait made, the fyi message sent
    local x; t5() { ( cd "$W" && AGENTKIT_CONFIG="$C5" PATH="$FH5:$PATH" "$@" ); }
    x=$(t5 "$@" task new "193 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    ( export HC_TERMINAL_ID=t82; t5 "$@" task take "$x"; t5 "$@" task act "$x" "等 land" --wait ci:5555aaa ) >/dev/null 2>&1
    t5 "$@" event ci 5555aaa fail >/dev/null 2>&1; : > "$FH5/log"
    HC_TERMINAL_ID=t82 t5 "$@" task act "$x" 1 --wait ci:6666bbb >/dev/null 2>&1; grep '^unqueue ' "$FH5/log" | sed "s/task:$x:/task:N:/"
    : > "$FH5/log"; HC_TERMINAL_ID=t83 t5 "$@" task say "$x" "做好了" --kind fyi >/dev/null 2>&1; HC_TERMINAL_ID=t83 t5 "$@" task say "$x" "這樣可以嗎？" --kind fyi >/dev/null 2>&1
    sed -n "s/.* t82 \[#[a-z0-9-]* #$x\] //p" "$FH5/log"
}
rm -rf "$TK/conf193"; cp -R "$TK/conf" "$TK/conf193"
st=$(C5="$TK/conf" story193 "$KIT")
check "act K --wait again: the old wait's wake still queued dropped (hc unqueue its event key); say --kind fyi with no question: （通知，不用回） at its end, one that asks: not (#193)" 'printf "%s\n" "$st" | grep -qx "unqueue t82 --key task:N:event:ci:5555aaa" && printf "%s\n" "$st" | grep -qx "做好了（通知，不用回）" && printf "%s\n" "$st" | grep -qx "這樣可以嗎？" || { printf "%s\n" "$st" >&2; false; }'
if [ -n "$PWSH" ]; then
    ps=$(C5="$TK/conf193" story193 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 wait again unqueues, fyi 不用回: the same" 'same "$(printf "%s\n" "$ps" | sort)" "$(printf "%s\n" "$st" | sort)"'
fi
storydrop() { # storydrop KIT... : drop refused (no --why, lazy, short, --why on a done), then a real one: what it said, who hc told; the report's dropped line
    local x f; t5() { ( cd "$W" && AGENTKIT_CONFIG="$C5" PATH="$FH5:$PATH" "$@" ); }
    x=$(t5 "$@" task new "drop 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    ( export HC_TERMINAL_ID=t82; t5 "$@" task take "$x"; HC_TERMINAL_ID=t83 t5 "$@" task act "$x" "寫 drop 文件" --agent t84 ) >/dev/null 2>&1
    export HC_TERMINAL_ID=t84
    t5 "$@" task act "$x" 1 drop >/dev/null 2>&1 && echo "no-why ok"
    t5 "$@" task act "$x" 1 drop --why "不做了，算了！" >/dev/null 2>&1 && echo "lazy ok"
    t5 "$@" task act "$x" 1 drop --why "沒必要" >/dev/null 2>&1 && echo "short ok"
    t5 "$@" task act "$x" 1 done --why "跟 #3 重複，那邊做了" >/dev/null 2>&1 && echo "done-why ok"
    : > "$FH5/log"
    t5 "$@" task act "$x" 1 drop --why "跟 #3 重複，那邊做了" 2>&1 | sed "s/#$x /#N /"
    sed -n "s/.* \(t8[0-9]\) \[#$x\] \(.*收掉不做\)/\1 \2/p" "$FH5/log" | sed "s/say $x /say N /" | sort
    t5 "$@" task act "$x" 1 drop --why "跟 #3 重複，那邊做了" >/dev/null 2>&1 && echo "again ok"
    f="$C5/notes/tasks/$x.tsv"; awk -F'\t' -v OFS='\t' '$2 == "actdone" { $1 -= 86400 } 1' "$f" > "$f.tmp" && mv "$f.tmp" "$f"
    t5 "$@" office report 2>/dev/null | sed -n "/^昨天收掉/,/^  #/p" | sed "s/#$x /#N /"
    t5 "$@" office report --json 2>/dev/null | mj /dev/stdin "print([(x[\"k\"],x[\"text\"],x[\"why\"],x[\"by\"]) for x in d[\"dropped\"]])"
    unset HC_TERMINAL_ID
}
rm -rf "$TK/confdrop"; cp -R "$TK/conf" "$TK/confdrop"
st=$(C5="$TK/conf" storydrop "$KIT")
check "act K drop --why: refused with no reason, a lazy or short one, --why on a done; a real one recorded as 不做：<why>, the writer and the taker told, again refused; the report lists it (#185)" 'same "$st" "  告訴 t83（送給 t83）
  告訴 t82（送給 t82）
任務 #N 的行動 #1 收掉了（不做：跟 #3 重複，那邊做了）：寫 drop 文件
  行動都做完了：告訴接卡的 t82（送給 t82）
t82 t84 把行動 #1 收掉不做：寫 drop 文件。原因：跟 #3 重複，那邊做了。不同意就在卡上說（kit task say N …），要做就再開一項
t83 t84 把行動 #1 收掉不做：寫 drop 文件。原因：跟 #3 重複，那邊做了。不同意就在卡上說（kit task say N …），要做就再開一項
昨天收掉沒做的行動（原因合不合理，不合理就重開）：
  #N 行動 1：寫 drop 文件（t84 收的；跟 #3 重複，那邊做了）
[(1, '\''寫 drop 文件'\'', '\''跟 #3 重複，那邊做了'\'', '\''t84'\'')]"'
if [ -n "$PWSH" ]; then
    ps=$(C5="$TK/confdrop" storydrop "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 drop --why: the same" 'same "$ps" "$st"'
fi
storydo() { # storydo KIT... : a 要你做 with steps and a check: its JSON, 做好了 refused while not done, a card action waiting on it; the patrol's check passes: answered from check, the action woken; pending done does not wake (withdrawn, 0.32.40)
    local x fl="$TK/do198-flag"; t5() { ( cd "$W" && AGENTKIT_CONFIG="$C5" PATH="$FH5:$PATH" HC_TERMINAL_ID=t82 "$@" ); }
    rm -f "$fl"; x=$(t5 "$@" task new "do 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    t5 "$@" task take "$x" >/dev/null 2>&1
    t5 "$@" pending add --by-hand t "要你做：建 flag" --id do198 --keep --task "$x" --step "到終端機貼上" --copy "touch flag" --note "建一個空檔" --step "看說明" --open "https://example.com/do.html" --check "test -f '$fl' || { echo 還沒有 flag 檔; exit 1; }" --check-what "flag 檔在不在" >/dev/null 2>&1
    t5 "$@" pending add --no-task t "請你看一下" --id do198b --keep >/dev/null 2>&1
    t5 "$@" pending add --no-task t "選一個" --id do198c --keep --choice A --choice B >/dev/null 2>&1
    t5 "$@" pending add --no-task t --by-hand t "x" --id do198d --keep --copy "y" >/dev/null 2>&1 || echo "copy-before-step refused"
    t5 "$@" pending add --no-task t "x" --id do198e --keep --check-what "y" >/dev/null 2>&1 || echo "check-what-alone refused"
    t5 "$@" task act "$x" "建好 flag 之後接著做" --wait ask:do198 >/dev/null 2>&1
    t5 "$@" pending --json 2>/dev/null | mj /dev/stdin "
for p in sorted([p for p in d['pending'] if p['id'].startswith('do198')], key=lambda p: p['id']):
    s = [(x['text'], x['copy'], x['note'], (x['open'] or {}).get('url')) for x in p['steps']]
    print(p['id'], p['choices'], s, p['check'], p['check_result'])"
    t5 "$@" pending answer do198 做好了 2>&1 >/dev/null; echo "rc=$?"
    t5 "$@" pending --json 2>/dev/null | mj /dev/stdin "print([(p['check_result']['state'], p['check_result']['why']) for p in d['pending'] if p['id'] == 'do198'])"
    : > "$fl"; : > "$FH5/log"
    KIT_PEND_CHECK_SEC=0 t5 "$@" office patrol 2>/dev/null | grep -o 'do198 檢查過了.*'
    tail -1 "$C5/decisions.log" | cut -f2,4,10
    sed -n "s/.* t82 \(\[kit 檢查過了\].*\)/\1/p" "$FH5/log"
    t5 "$@" task show "$x" --json 2>/dev/null | mj /dev/stdin "print([a['now']['state'] for a in d['acts']])"
    t5 "$@" task act "$x" "等 b" --wait ask:do198b >/dev/null 2>&1; t5 "$@" pending done do198b >/dev/null 2>&1
    t5 "$@" task show "$x" --json 2>/dev/null | mj /dev/stdin "print([a['now']['state'] for a in d['acts']])"
    t5 "$@" pending done do198c >/dev/null 2>&1
}
rm -rf "$TK/confdo"; cp -R "$TK/conf" "$TK/confdo"
st=$(C5="$TK/conf" storydo "$KIT")
check "pending add --step/--copy/--note/--open/--check: steps and check in its JSON, 做好了 its choice (要你做／請你 too, not one with choices); 做好了 checked first: refused with why while not done; the patrol runs the check: passed, answered 做好了 from check, the waiting action woken; pending done (taken back, not answered) does not wake: still waiting (#198; 0.32.40)" 'same "$st" "copy-before-step refused
check-what-alone refused
do198 ['\''做好了'\''] [('\''到終端機貼上'\'', '\''touch flag'\'', '\''建一個空檔'\'', None), ('\''看說明'\'', None, None, '\''https://example.com/do.html'\'')] flag 檔在不在 None
do198b ['\''做好了'\''] [] None None
do198c ['\''A'\'', '\''B'\''] [] None None
kit: 還沒好：還沒有 flag 檔（題目留著，好了再按一次）
rc=1
[('\''fail'\'', '\''還沒有 flag 檔'\'')]
do198 檢查過了（flag 檔在不在）：當成你答「做好了」
do198	做好了	check
[kit 檢查過了] 要你做：建 flag：做好了
['\''doing'\'']
['\''doing'\'', '\''waiting'\'']"'
if [ -n "$PWSH" ]; then
    ps=$(C5="$TK/confdo" storydo "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 pending steps, check, 做好了 checked, the patrol's check, done wakes: the same" 'same "$ps" "$st"'
fi
storytake() { # storytake KIT... : a card no one took: another tab marks t84's action done (no take); t84 waits on its action 2: takes it; what it said, the card's takers
    local x; t5() { ( cd "$W" && AGENTKIT_CONFIG="$C5" PATH="$FH5:$PATH" "$@" ); }
    x=$(HC_TERMINAL_ID=t83 t5 "$@" task new "take 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    ( export HC_TERMINAL_ID=t83; t5 "$@" task act "$x" "一" --agent t84; t5 "$@" task act "$x" "二" --agent t84; t5 "$@" task act "$x" "三" --agent t84 ) >/dev/null 2>&1
    HC_TERMINAL_ID=t83 t5 "$@" task act "$x" 1 done --proof "看了 https://example.com/1" 2>/dev/null | grep -c 這張卡還沒人接
    HC_TERMINAL_ID=t84 t5 "$@" task act "$x" 2 --wait on:take198 2>/dev/null | grep 這張卡還沒人接
    HC_TERMINAL_ID=t84 t5 "$@" task act "$x" 3 done --proof "看了 https://example.com/3" 2>/dev/null | grep -c 這張卡還沒人接
    t5 "$@" task show "$x" --json 2>/dev/null | mj /dev/stdin "print(d['state'], d['tabs'])"
}
rm -rf "$TK/conftake"; cp -R "$TK/conf" "$TK/conftake"
st=$(C5="$TK/conf" storytake "$KIT")
check "a card no one took: its action's own tab marking it done or waiting takes it (said once; another tab's done: not) (#198: #158 said 沒人接 while t1d did 8 of 10)" 'same "$st" "0
  這張卡還沒人接：記成 t84 接（做它的行動）
0
doing ['\''t84'\'']"'
if [ -n "$PWSH" ]; then
    ps=$(C5="$TK/conftake" storytake "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 a card no one took, its action's tab takes it: the same" 'same "$ps" "$st"'
fi

finish
