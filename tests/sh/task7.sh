#!/usr/bin/env bash
# kit task, continued from tests/sh/task6.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
# ---------- #185: act --agent to a tab running only a shell: refused; the last action done: who took the card told to close it ----------
FH5="$TK/fhc5"; mkdir -p "$FH5"
printf '#!/bin/sh\ncase "$*" in "get t81 --json") echo "{\\"foreground\\":{\\"name\\":\\"bash\\"}}"; exit 0;; "get t82 --json"|"get t83 --json") echo "{\\"foreground\\":{\\"name\\":\\"2.1.0\\"}}"; exit 0;; *--help) echo "--ttl"; exit 0;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$FH5" > "$FH5/hc"; chmod +x "$FH5/hc"
story185() { # story185 KIT... : what act --agent to a shell tab / an agent tab said, then the last action done by another tab and by the taker
    local x y o out=""; t5() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" PATH="$FH5:$PATH" "$@" ); }
    x=$(t5 "$@" task new "185 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    o=$(t5 "$@" task act "$x" "給 shell" --agent t81 2>&1); out="shell: $? $o"
    o=$(t5 "$@" task act "$x" "給 agent" --agent t82 >/dev/null 2>&1); out="$out
agent: $?"
    ( export HC_TERMINAL_ID=t82; t5 "$@" task take "$x" ) >/dev/null 2>&1
    t5 "$@" task act "$x" 1 --agent t83 >/dev/null 2>&1; : > "$FH5/log"
    o=$(HC_TERMINAL_ID=t83 t5 "$@" task act "$x" 1 done --proof 測過#1 2>&1); out="$out
other: $o
$(sed -n 's/.* t82 \(\[.*\)/\1/p' "$FH5/log")"
    y=$(t5 "$@" task new "185 卡二" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    ( export HC_TERMINAL_ID=t82; t5 "$@" task take "$y"; t5 "$@" task act "$y" "自己的" ) >/dev/null 2>&1
    o=$(HC_TERMINAL_ID=t82 t5 "$@" task act "$y" 1 done --proof 測過#1 2>&1); out="$out
self: $o"
    printf '%s\n' "$out" | sed -E "s/\[#[a-z0-9-]+ #/[#ch #/g; s/任務 #$x /任務 #N /g; s/ #$x\]/ #N]/g; s/task done $x /task done N /g; s/任務 #$y /任務 #M /g; s/task done $y /task done M /g"
}
st=$(story185 "$KIT")
check "act --agent to a tab running only a shell: refused (an agent's tab: fine); the last action done: the tab that took the card told over hc to close it or add the next, or told here when it is the one marking it (#185)" '[ "$st" = "$(printf "%s\n" "shell: 1 kit: t81 那格沒有 agent 在跑（只有 shell），派了沒人做：改派別格，或先在那格開 agent" "agent: 0" "other: 任務 #N 的行動 #1 做完了：給 agent" "  行動都做完了：告訴接卡的 t82（送給 t82）" "[#ch #N] 行動都做完了（最後一項 #1：給 agent）：照卡上的驗證驗過就 kit task done N \"下次怎麼改\" --proof \"…\"，還有事就加下一項" "self: 任務 #M 的行動 #1 做完了：自己的" "  行動都做完了：照卡上的驗證驗過就 kit task done M \"下次怎麼改\" --proof \"…\"，還有事就加下一項")" ] || { printf "%s\n" "$st" >&2; false; }'
if [ -n "$PWSH" ]; then
    ps=$(story185 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 act --agent to a shell tab, the last action done: the same" 'same "$ps" "$st"'
fi
# ---------- #188: stopcheck: an ask: no one answers listed; what came first; a CI wait still queued not overdue; a wait set again after it came: a notice ----------
story188() { # story188 KIT... : stopcheck as t82 at each step, the notice (C5: the config, a copy made before)
    local x o out=""; t5() { ( cd "$W" && AGENTKIT_CONFIG="$C5" PATH="$FH5:$PATH" "$@" ); }
    x=$(t5 "$@" task new "188 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    ( export HC_TERMINAL_ID=t82; t5 "$@" task take "$x"
      t5 "$@" pending add --no-task t "會撤掉的題" --id no-such-q --keep; t5 "$@" task act "$x" "等沒有的題" --wait ask:no-such-q; t5 "$@" pending done no-such-q; t5 "$@" task act "$x" "等 dev 回" --wait ask:dev
      t5 "$@" task act "$x" "等 CI" --wait ci:abcdef1; t5 "$@" task act "$x" "等排隊的 CI" --wait ci:bcdef12 --eta 1 ) >/dev/null 2>&1
    python3 - "$C5/notes/tasks/$x.tsv" <<'PY'
import sys,time
p=sys.argv[1]; L=open(p,encoding='utf-8').read().split('\n'); t=int(time.time())
for i,l in enumerate(L):
    c=l.split('\t')
    if len(c)>5 and c[1]=='wait' and c[4]=='ci:bcdef12': c[0]=str(t-7200); c[5]='4|'+str(t-7140); L[i]='\t'.join(c)
open(p,'w',encoding='utf-8').write('\n'.join(L))
PY
    out="1: $(HC_TERMINAL_ID=t82 t5 "$@" task stopcheck 2>&1)"
    t5 "$@" event ci bcdef12 queued >/dev/null 2>&1; t5 "$@" event ci abcdef1 ok >/dev/null 2>&1
    out="$out
2: $(HC_TERMINAL_ID=t82 t5 "$@" task stopcheck 2>&1)"
    HC_TERMINAL_ID=t82 t5 "$@" task act "$x" 3 --wait ci:cdef123 >/dev/null 2>&1
    out="$out
3: $(HC_TERMINAL_ID=t82 t5 "$@" task stopcheck 2>&1)
$(grep "	notice	" "$C5/notes/tasks/$x.tsv" | cut -f5 | grep 改等)"
    printf '%s\n' "$out" | sed -E "s/任務 #$x /任務 #N /g; s/task act $x /task act N /g"
}
rm -rf "$TK/conf188"; cp -R "$TK/conf" "$TK/conf188"
st=$(C5="$TK/conf" story188 "$KIT")
check "stopcheck: an ask: that is no question, tab or agent listed (ask:dev, an agent: not); a CI wait past its eta: listed, once CI says queued: not; what came listed first; a wait set again after it came: a notice on the card (#188)" '[ "$st" = "$(printf "%s\n" "1: 任務 #N 還有：行動 #1 等沒有的題（等的 ask:no-such-q 不是待答題，也不是哪一格或 agent：等不到。做完就標 done，還要等就改等別的）" "任務 #N 還有：行動 #4 等排隊的 CI（等的 ci:bcdef12 過了預計時間還沒到）" "2: 先做（等的到了）：任務 #N 還有：行動 #3 等 CI（等的 ci:abcdef1 到了：ok）" "任務 #N 還有：行動 #1 等沒有的題（等的 ask:no-such-q 不是待答題，也不是哪一格或 agent：等不到。做完就標 done，還要等就改等別的）" "3: 任務 #N 還有：行動 #1 等沒有的題（等的 ask:no-such-q 不是待答題，也不是哪一格或 agent：等不到。做完就標 done，還要等就改等別的）" "行動 #3 等的 ci:abcdef1 到了，改等 ci:cdef123")" ] || { printf "%s\n" "$st" >&2; false; }'
if [ -n "$PWSH" ]; then
    ps=$(C5="$TK/conf188" story188 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 stopcheck for #188: the same" 'same "$ps" "$st"'
fi
# kit event ci|scratch OLD merged --into NEW: the branch rebased or force-pushed, who waits for OLD waits for NEW (#188 point 2, app-ci 436)
storyinto() { # storyinto KIT... : what the event said, the wait after, NEW green met, --into misused
    local x o out=""; t5() { ( cd "$W" && AGENTKIT_CONFIG="$C5" PATH="$FH5:$PATH" "$@" ); }
    x=$(t5 "$@" task new "into 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    ( export HC_TERMINAL_ID=t82; t5 "$@" task take "$x"; t5 "$@" task act "$x" "等 land" --wait ci:1111aaa ) >/dev/null 2>&1
    o=$(t5 "$@" event ci 1111aaa merged --into 2222bbb 2>&1); out="into: $? $o
$(t5 "$@" task show "$x" --json 2>/dev/null | mj /dev/stdin "print(d[\"acts\"][0][\"wait\"][\"key\"])")
$(grep "	notice	" "$C5/notes/tasks/$x.tsv" | cut -f5 | grep 換成)"
    t5 "$@" event ci 2222bbb ok >/dev/null 2>&1; out="$out
met: $(t5 "$@" task show "$x" --json 2>/dev/null | mj /dev/stdin "print(d[\"acts\"][0][\"wait\"][\"met\"][\"result\"])")"
    t5 "$@" event ci 3333ccc ok --into 4444ddd >/dev/null 2>&1; o=$?; t5 "$@" event pr 5 merged --into 4444ddd >/dev/null 2>&1; out="$out
misused: $o $?"
    printf '%s\n' "$out" | sed -E "s/任務 #$x /任務 #N /g"
}
rm -rf "$TK/confin"; cp -R "$TK/conf" "$TK/confin"
st=$(C5="$TK/conf" storyinto "$KIT")
check "event ci OLD merged --into NEW: each action waiting ci:OLD waits ci:NEW now (a notice on the card), NEW green meets it; --into only on ci/scratch merged (#188)" '[ "$st" = "$(printf "%s\n" "into: 0 記下事件：ci 1111aaa merged" "  任務 #N 行動 #1（t82）：等 land→ 改等 ci 2222bbb" "2222bbb" "行動 #1 等的 ci:1111aaa 換成 2222bbb（rebase 或 force push），改等 ci:2222bbb" "met: ok" "misused: 1 1")" ] || { printf "%s\n" "$st" >&2; false; }'
if [ -n "$PWSH" ]; then
    ps=$(C5="$TK/confin" storyinto "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 event --into: the same" 'same "$ps" "$st"'
fi
# the card's stuck line in words, as the Kit panel's waitText (#171: it showed ci:<sha>)
storystk() { # storystk KIT... : the stuck line of a card waiting ci:<long sha>, one waiting ask:<a tab>, one waiting for its action 1
    local x y z; t5() { ( cd "$W" && AGENTKIT_CONFIG="$C5" PATH="$FH5:$PATH" "$@" ); }
    x=$(t5 "$@" task new "stk 一" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); t5 "$@" task act "$x" "等 CI" --agent t82 --wait ci:9e8d7c6b5a493827 >/dev/null 2>&1
    y=$(t5 "$@" task new "stk 二" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); t5 "$@" task act "$y" "等 t82" --agent t82 --wait ask:t82 >/dev/null 2>&1
    z=$(t5 "$@" task new "stk 三" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); t5 "$@" task act "$z" "先" --agent t82 --wait ci:1234567 >/dev/null 2>&1; t5 "$@" task act "$z" "後" --agent t82 --after 1 >/dev/null 2>&1; t5 "$@" task act "$z" 1 done --proof 測過#1 >/dev/null 2>&1
    for n in $x $y $z; do t5 "$@" task show "$n" --json 2>/dev/null | mj /dev/stdin "print(d[\"stuck\"].split(\"（\")[0])"; done
}
rm -rf "$TK/confstk"; cp -R "$TK/conf" "$TK/confstk"
st=$(C5="$TK/conf" storystk "$KIT")
check "task show --json stuck: the wait in words (等 CI <7>, 等 <tab> 回), not kind:key (#171)" '[ "$st" = "$(printf "%s\n" "行動 #1 等 CI 9e8d7c6" "行動 #1 等 t82 回" "行動 #2 還沒動")" ] || { printf "%s\n" "$st" >&2; false; }'
if [ -n "$PWSH" ]; then
    ps=$(C5="$TK/confstk" storystk "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 stuck in words: the same" 'same "$ps" "$st"'
fi

finish
