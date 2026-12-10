#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
cd "$T"
export TASK_ACTMANY=1000   # the cards here gather many actions; the reminder (#90) has its own check, its own TASK_ACTMANY
mj() { python3 -c "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }
at0() { sed -E 's/^  "at": [0-9]+,$/  "at": 0,/'; }
# ---------- kit task: a task card the agents (and you) work on together (kit 0.23.0, kit api 1.28; 0.24.0, 1.29; 0.25.0, 1.30; 0.27.0, 1.32) ----------
unset HC_TERMINAL_ID KIT_TAB
TK="$T/task"; W="$TK/My.Repo"; mkdir -p "$W" "$TK/fakehc" "$TK/conf/tabs/t7" "$TK/conf/tabs/t8"
git -C "$W" init -q
printf 'agent\tdev\n' > "$TK/conf/tabs/t7/tab.tsv"; printf 'agent\tqa\n' > "$TK/conf/tabs/t8/tab.tsv"
FHC="$TK/fakehc"; printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\ncase $1 in ls) cat "$(dirname "$0")/ls.json" 2>/dev/null || echo {}; exit;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$FHC" > "$FHC/hc"; chmod +x "$FHC/hc"; : > "$FHC/log"
tk() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" task "$@" ); }
tp() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task "$@" ); }
TD="$TK/conf/notes/tasks"
CARD='["id","title","channel","state","agents","tabs","since","at","last","said","pages","private","asks","acts","meets","asking","shas","stuck","stuck_you","for_you","for_you_why"]'
MEET='["m","topic","with","open","at","replies","step","members","options","conclusion"]'
ACT='["k","text","agent","after","done","proof","at","wait","now"]'
EV='["at","kind","agent","tab","text","extra"]'

out=$(tk new "修 parser 的 bug" 2>&1); rc=$?
o2=$(tk new --json "寫 README" 2>/dev/null)
check "task new: numbered 1 then 2, a line in its file, the channel from the git repo's name" '[ $rc -eq 0 ] && [ "$out" = "開了任務 #1：修 parser 的 bug" ] && [ "$(cut -f2,5,6 "$TD/1.tsv")" = "$(printf "new\t修 parser 的 bug\tmy-repo")" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"id\"]==2 and d[\"title\"]==\"寫 README\" and d[\"channel\"]==\"my-repo\" and d[\"state\"]==\"new\" and d[\"since\"]>1e12 and d[\"last\"] is None and d[\"private\"] is False and [e[\"kind\"] for e in d[\"thread\"]]==[\"new\"]"'
out=$(tk list --json 2>/dev/null)
check "task list --json: newest first, the card fields" 'printf "%s" "$out" | mj /dev/stdin "t=d[\"tasks\"]; assert [x[\"id\"] for x in t]==[2,1] and all(list(x)==$CARD for x in t), t"'
out=$(tk show 1 --json 2>/dev/null)
check "task show --json: the card, goal, verify, why, bounds, thread" 'printf "%s" "$out" | mj /dev/stdin "assert list(d)==$CARD+[\"goal\",\"goal_card\",\"proof\",\"verify\",\"why\",\"bounds\",\"thread\",\"shots\"] and d[\"goal\"] is None and d[\"why\"] is None and list(d[\"thread\"][0])==$EV"'
o1=$(tk set 1 state review 2>&1); r1=$?
o2=$(tk set 1 state bogus 2>&1); r2=$?
o3=$(tk set 1 channel Bad.Name 2>&1); r3=$?
o4=$(tk set 1 goal "$(printf "%01501d" 0)" --json 2>&1); r4=$?
o5=$(tk set 1 color red 2>&1); r5=$?
check "task set: a state, a wrong state, channel name, too long, other fields refused" '[ $r1 -eq 0 ] && [ "$o1" = "任務 #1 的 state 改成：review" ] && [ $r2 -ne 0 ] && echo "$o2" | grep -q "狀態只能是" && [ $r3 -ne 0 ] && echo "$o3" | grep -q 頻道名稱 && [ $r4 -ne 0 ] && echo "$o4" | grep -q 用法 && [ $r5 -ne 0 ] && echo "$o5" | grep -q 用法'
o4=$(tk set 1 goal "$(printf "%01501d" 0)" 2>&1); r4=$?
tk set 1 goal "測試 都過" >/dev/null 2>&1; tk set 1 verify "跑 api.sh" >/dev/null 2>&1
# why, bounds: set like goal, shown after it (kit 0.31.7, kit api 1.43)
tk set 1 why "使用者卡住" >/dev/null 2>&1; tk set 1 bounds "不改畫面" >/dev/null 2>&1
check "task set why, bounds: in show --json, after 目標 in show" 'tk show 1 --json 2>/dev/null | mj /dev/stdin "assert d[\"why\"]==\"使用者卡住\" and d[\"bounds\"]==\"不改畫面\"" && tk show 1 2>/dev/null | grep -A2 "^目標：" | tail -n 2 | tr "\n" "|" | grep -qx "為什麼：使用者卡住|邊界：不改畫面|"'
o1=$(tk show x --json 2>/dev/null); r1=$?; o2=$(tk show 99 --json 2>/dev/null); r2=$?; o3=$(tk show 1 2 2>&1); r3=$?
check "task: too long (too-long), a bad number (usage), one not there (not_found)" '[ $r4 -ne 0 ] && echo "$o4" | grep -q 太長 && [ $r1 -ne 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && [ $r2 -ne 0 ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\"" && [ $r3 -ne 0 ]'
o1=$(HC_TERMINAL_ID=t7 tk take 1 2>&1); r1=$?; o2=$(tk take 1 2>&1); r2=$?
out=$(tk show 1 --json 2>/dev/null)
check "task take: the tab and its agent have it, tab.tsv says task 1; outside a tab: no_tab" '[ $r1 -eq 0 ] && [ "$(awk -F"\t" "\$1 == \"task\" { print \$2 }" "$TK/conf/tabs/t7/tab.tsv")" = 1 ] && [ $r2 -ne 0 ] && echo "$o2" | grep -q 不知道是哪一格 && printf "%s" "$out" | mj /dev/stdin "assert d[\"agents\"]==[\"dev\"] and d[\"tabs\"]==[\"t7\"] and d[\"state\"]==\"review\" and d[\"goal\"]==\"測試 都過\""'
HC_TERMINAL_ID=t7 tk take 2 >/dev/null 2>&1
check "task take: a new one becomes doing" 'tk show 2 --json 2>/dev/null | mj /dev/stdin "assert d[\"state\"]==\"doing\""'
out=$(PATH="$FHC:$PATH" tk say 1 "看一下 #12" --json 2>/dev/null); rc=$?
check "task say: written first (yours: extra whom it went to), then sent to the tab that took it with hc, [#channel #N] in front (yours: 站長問 and how to answer)" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":1,\"kind\":\"reply\",\"sent\":True,\"to\":[\"t7\"],\"asked\":\"dev\",\"auto_act\":None}, d" && [ "$(tail -n 1 "$TD/1.tsv" | cut -f2,5,6)" = "$(printf "reply\t看一下 #12\tdev")" ] && grep -qxE "send --json --queue --key task:1:[0-9]+:[0-9]+ t7 \[#my-repo #1\] 站長問：看一下 #12（回：kit task say 1 --kind reply '"'"'…'"'"'）" "$FHC/log"'
: > "$FHC/log"
out=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 tk say 1 "我改好了" --kind fyi --json 2>/dev/null)
o2=$(PATH="$FHC:$PATH" tk say 1 "只記下來" --kind notice --json 2>/dev/null)
check "task say: not to the tab that said it; notice: only kept" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"sent\"] is False and d[\"to\"]==[]" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"kind\"]==\"notice\" and d[\"sent\"] is False" && [ ! -s "$FHC/log" ] && [ "$(tail -n 1 "$TD/1.tsv" | cut -f2,5)" = "$(printf "notice\t只記下來")" ]'
out=$(tk say 1 "hc 不在" --json 2>"$TK/err"); rc=$?
check "task say: a send that fails: sent false, the line kept" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"sent\"] is False and d[\"to\"]==[]" && grep -q 沒送到 "$TK/err" && [ "$(tail -n 1 "$TD/1.tsv" | cut -f5)" = "hc 不在" ]'
out=$(PATH="$FHC:$PATH" tk say 1 "qa 看一下" --to qa --json 2>/dev/null)
o2=$(tk say 1 x --kind bad 2>&1); r2=$?; o3=$(tk say 1 2>&1); r3=$?
check "task say --to: only that agent's bound tab; a wrong kind or nothing to say: refused" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"to\"]==[\"t8\"] and d[\"sent\"] is True" && grep -qF " t8 [#my-repo #1] 站長問：qa 看一下（回：" "$FHC/log" && [ "$(wc -l < "$FHC/log" | tr -d " ")" = 1 ] && [ $r2 -ne 0 ] && [ $r3 -ne 0 ]'
out=$(tk new "私事" --private --to qa --channel home 2>&1)
tk say 3 "秘密" >/dev/null 2>&1
AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json > "$TK/st.json" 2>/dev/null
check "task new --to: that agent and its bound tab; status --json: a private one's title hidden, no last" '[ "$out" = "開了任務 #3：私事" ] && [ "$(awk -F"\t" "\$1 == \"task\" { print \$2 }" "$TK/conf/tabs/t8/tab.tsv")" = 3 ] && mj "$TK/st.json" "t=d[\"tasks\"]; assert [x[\"id\"] for x in t]==[3,2,1] and all(list(x)==$CARD for x in t); p=t[0]; assert p[\"title\"]==\"（私人）\" and p[\"last\"] is None and p[\"said\"] is None and p[\"private\"] is True and p[\"agents\"]==[\"qa\"] and p[\"tabs\"]==[\"t8\"] and p[\"channel\"]==\"home\"; assert t[2][\"last\"][\"text\"]==\"qa 看一下\" and t[2][\"last\"][\"extra\"]==\"qa\""'
check "task list --json: a private one in full (only status hides it)" 'tk list --json 2>/dev/null | mj /dev/stdin "assert d[\"tasks\"][0][\"title\"]==\"私事\""'
cp "$TD/2.tsv" "$TK/c2"; n0=$(date +%s); printf '%s\treply\tdev\tt7\t照做了\t\n%s\treply\t\thome/jay\t#5 CI 綠\t\n%s\treply\tdev\tt7\t巡邏：還在嗎\t\n' $n0 $n0 $n0 >> "$TD/2.tsv"
check "task list --json: said, the newest word of a tab (not a program's line like home/jay's, not the patrol); last stays the newest line" 'tk list --json 2>/dev/null | mj /dev/stdin "t=[x for x in d[\"tasks\"] if x[\"id\"]==2][0]; assert t[\"said\"][\"text\"]==\"照做了\" and t[\"said\"][\"tab\"]==\"t7\" and t[\"last\"][\"text\"]==\"巡邏：還在嗎\", t"'
cp "$TK/c2" "$TD/2.tsv"
# pages on a card and a question (#180): --page, and the ones its words name (說明頁 <name>); a far tab gets them by hc put
cp "$TD/2.tsv" "$TK/c2p"; PGD="$HOME/.config/herdr-app/mods/agent-page/.pages/t5"; mkdir -p "$PGD"; echo '<p>稿</p>' > "$PGD/1208-1950-三分頁設計稿.html"; echo x > "$W/草圖.html"
: > "$FHC/log"; o1=$(PATH="$FHC:$PATH" tk say 2 "看說明頁「1208-1950-三分頁設計稿」" --page 草圖.html --to far1/t5 --json 2>&1); r1=$?; e1=$(tk say 2 x --page nope.html 2>&1); r2=$?
check "task say --page: the card's pages (given, then named; each once), a far tab gets them by hc put; a file not there: not_found" '[ $r1 -eq 0 ] && tk show 2 --json 2>/dev/null | mj /dev/stdin "p=d[\"pages\"]; assert [(x[\"title\"], x[\"machine\"]) for x in p]==[(\"草圖\", None), (\"1208-1950-三分頁設計稿\", None)] and p[0][\"path\"].endswith(\"/My.Repo/草圖.html\"), p" && grep -q "^put far1/t5 .*草圖.html" "$FHC/log" && [ $r2 -ne 0 ] && case $e1 in *沒有這個檔*) true;; *) false;; esac'
( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" pending add --no-task t --keep --id pg1 "要你看：說明頁 1208-1950-三分頁設計稿" --page "far1:/home/x/稿.html" --page "https://example.com/d/mock/?v=2" ) >/dev/null 2>&1
check "pending add --page: pages in status --json (another machine's: <machine>:<path>; a web address: url, path null), and the named one" 'AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "p=[x for x in d[\"pending\"] if x[\"id\"]==\"pg1\"][0][\"pages\"]; assert [(x[\"title\"], x[\"machine\"], x[\"path\"], x[\"url\"]) for x in p][:2]==[(\"稿\", \"far1\", \"/home/x/稿.html\", None), (\"mock\", None, None, \"https://example.com/d/mock/?v=2\")] and p[2][\"title\"]==\"1208-1950-三分頁設計稿\", p"'
if [ -n "$PWSH" ]; then a=$(AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json --fields pending 2>/dev/null | grep -v '"at"'); b=$(AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" status --json --fields pending 2>/dev/null | grep -v '"at"')
    check "kit.ps1 status --json: the same pending pages (a file here, another machine's, a web address, a named one)" '[ -n "$a" ] && [ "$a" = "$b" ]'; fi
( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" pending done pg1 ) >/dev/null 2>&1
cp "$TK/c2p" "$TD/2.tsv"; : > "$FHC/log"
out=$(tk list --find parser --json 2>/dev/null); o2=$(tk list --find "看一下 #12" 2>&1)
check "task list --find: the title or anything said" 'printf "%s" "$out" | mj /dev/stdin "assert [x[\"id\"] for x in d[\"tasks\"]]==[1]" && echo "$o2" | grep -q "^【你開的】#1 \[review\] 修 parser 的 bug（#my-repo，dev，剛剛）$"'
o1=$(tk done 2 "早點寫測試" --proof 測過#1 2>&1); r1=$?
o2=$(tk list 2>&1); o3=$(tk list --all --json 2>/dev/null)
check "task done: kept with what to do better, gone from list and status, in list --all" '[ $r1 -eq 0 ] && [ "$(tail -n 1 "$TD/2.tsv" | cut -f2,5)" = "$(printf "done\t早點寫測試")" ] && ! echo "$o2" | grep -qE "^(.*】)?#2 " && echo "$o2" | grep -qE "^(.*】)?#3 " && printf "%s" "$o3" | mj /dev/stdin "assert [x[\"state\"] for x in d[\"tasks\"]]==[\"doing\",\"done\",\"review\"]" && AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "assert [x[\"id\"] for x in d[\"tasks\"]]==[3,1]"'
check "task done: the tabs that took it no longer say it in tab.tsv" '[ -z "$(awk -F"\t" "\$1 == \"task\" { print \$2 }" "$TK/conf/tabs/t7/tab.tsv")" ]'
out=$(tk show 2 2>&1)
check "task show: for people" '[ "$out" = "$(printf "#2 寫 README\n狀態：done　頻道：#my-repo　接的：dev\n下次怎麼改：早點寫測試\n驗證過：測過#1")" ]'
HC_TERMINAL_ID=t7 tk take 1 >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk take 1 --off >/dev/null 2>&1
check "task take --off: the tab let it go, tab.tsv no longer says it" 'tk show 1 --json 2>/dev/null | mj /dev/stdin "assert d[\"tabs\"]==[] and d[\"agents\"]==[]" && [ -z "$(awk -F"\t" "\$1 == \"task\" { print \$2 }" "$TK/conf/tabs/t7/tab.tsv")" ]'
check "task new --to: a take line for qa in its bound tab" '[ "$(grep -c "	take	qa	t8	" "$TD/3.tsv")" = 1 ]'
# ---------- things attached to a task (kit 0.24.0, kit api 1.29): kit note, kit pending; say: the same words twice ----------
HC_TERMINAL_ID=t7 tk take 1 >/dev/null 2>&1
ck() { ( cd "$W" && CODEX_THREAD_ID=th1 AGENTKIT_CONFIG="$TK/conf" "$KIT" "$@" ); }
out=$(HC_TERMINAL_ID=t7 ck note --json "改好了；下一步跑測試" 2>/dev/null)
o2=$(HC_TERMINAL_ID=t8 ck note --json --task 1 "第二件
目標：測試" 2>/dev/null)
o3=$(ck note --json "沒有格子" 2>/dev/null)
o4=$(ck note --task 99 x 2>&1); r4=$?; o5=$(ck note --task 1 2>&1); r5=$?
check "note: the tab's task, or --task: a note line there (two lines kept); --json: task at the end" 'printf "%s" "$out" | mj /dev/stdin "assert list(d)[-1]==\"task\" and d[\"task\"]==1" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"task\"]==1 and d[\"tab\"]==\"t8\"" && printf "%s" "$o3" | mj /dev/stdin "assert d[\"task\"] is None" && [ "$(grep -c "	note	" "$TD/1.tsv")" = 2 ] && ! grep -q "	note	" "$TD/3.tsv" && grep -q "	note	dev	t7	改好了；下一步跑測試	$" "$TD/1.tsv" && tk show 1 --json 2>/dev/null | mj /dev/stdin "assert d[\"thread\"][-1][\"text\"]==\"第二件\\n目標：測試\" and d[\"thread\"][-1][\"kind\"]==\"note\"" && [ $r4 -ne 0 ] && echo "$o4" | grep -q "沒有任務 #99" && [ $r5 -ne 0 ]'
check "note: history.tsv as before (7 fields)" '[ -z "$(awk -F"\t" "NF != 7" "$TK/conf/notes/history.tsv")" ]'
pk() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" pending "$@" ); }
HC_TERMINAL_ID=t7 pk add --no-task t --keep --id a1 "要你同意：上線" >/dev/null 2>&1
HC_TERMINAL_ID=t7 pk add --keep --id a2 --task 3 "要你看：私事" >/dev/null 2>&1
pk add --no-task t --keep --id a3 "沒有任務的" >/dev/null 2>&1
HC_TERMINAL_ID=t7 pk add --no-task t --keep --id a4 "等一下就拿掉" >/dev/null 2>&1
o4=$(pk add --keep --id a5 --task 99 x 2>&1); r4=$?
AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json > "$TK/st2.json" 2>/dev/null
check "pending add: the tab's task, or --task: an ask line; status --json: pending task (then sign) at the end, the cards' asks" '[ "$(grep "	ask	" "$TD/1.tsv" | cut -f2-6)" = "$(printf "ask	dev	t7	要你同意：上線	a1
ask	dev	t7	等一下就拿掉	a4")" ] && grep -q "	ask	dev	t7	要你看：私事	a2$" "$TD/3.tsv" && [ ! -f "$TK/conf/notes/pending/a5" ] && [ $r4 -ne 0 ] && mj "$TK/st2.json" "p={x[\"id\"]: x for x in d[\"pending\"]}; assert list(p[\"a1\"])[-16:]==[\"task\",\"sign\",\"fyi\",\"say\",\"in\",\"blocking\",\"default\",\"auto_at\",\"pages\",\"steps\",\"check\",\"check_result\",\"then\",\"task_title\",\"task_channel\",\"no_task\"] and p[\"a1\"][\"task\"]==1 and p[\"a2\"][\"task\"]==3 and p[\"a3\"][\"task\"] is None; t={x[\"id\"]: x for x in d[\"tasks\"]}; assert t[1][\"asks\"]==[\"a1\",\"a4\"] and t[3][\"asks\"]==[\"a2\"]"'
o5=$(pk add --keep --id v1 --task 3 "驗收：一" 2>&1); o6=$(pk add --keep --id v2 --task 3 "驗收：二" 2>&1); r6=$?
pk add --keep --id v3 --task 3 "要你按：信任資料夾" >/dev/null 2>&1; o7=$(pk add --keep --id v4 --task 3 "要你按：信任資料夾（另一格）" 2>&1)
pk add --keep --id v5 --task 3 "要你同意：別的事" >/dev/null 2>&1
check "pending add: a second ask with the same label (before ：) on the same card is not asked, the first named; another label is (#152)" '[ -f "$TK/conf/notes/pending/v1" ] && [ ! -e "$TK/conf/notes/pending/v2" ] && [ $r6 -eq 0 ] && echo "$o6" | grep -q "#3 已經有一題「驗收」v1" && [ -f "$TK/conf/notes/pending/v3" ] && [ ! -e "$TK/conf/notes/pending/v4" ] && echo "$o7" | grep -q "「要你按」v3" && [ -f "$TK/conf/notes/pending/v5" ]'
for v in v1 v3 v5; do pk done $v >/dev/null 2>&1; done
o1=$(PATH="$FHC:$PATH" pk answer a1 "好，上吧" 2>&1); r1=$?
pk done a4 >/dev/null 2>&1
# "later": kit keeps whole seconds, so a1 again in the second of its old ask line would still be that task's; wait past it
at=$(awk -F"\t" '$2 == "ask" && $6 == "a1" { t = $1 } END { print t + 0 }' "$TD/1.tsv"); while [ "$(date +%s)" -le "$at" ]; do sleep 0.2; done
pk add --no-task t --keep --id a1 "同一個名字，沒有任務" >/dev/null 2>&1
check "pending answer: an answer line in the task; answered, done: not in asks; the same id again later: not that task" '[ $r1 -eq 0 ] && grep -q "	answer	.*	好，上吧	a1$" "$TD/1.tsv" && tk show 1 --json 2>/dev/null | mj /dev/stdin "assert d[\"asks\"]==[]" && tk show 3 --json 2>/dev/null | mj /dev/stdin "assert d[\"asks\"]==[\"a2\"]" && AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "assert [x[\"task\"] for x in d[\"pending\"] if x[\"id\"]==\"a1\"]==[None]"'
: > "$FHC/log"; PATH="$FHC:$PATH" tk say 1 "再一次" >/dev/null 2>&1; PATH="$FHC:$PATH" tk say 1 "再一次" >/dev/null 2>&1
check "task say: the same words twice: two keys, both sent" '[ "$(grep -c " t7 \[#my-repo #1\] 站長問：再一次（" "$FHC/log")" = 2 ] && [ "$(cut -d" " -f5 "$FHC/log" | sort -u | wc -l | tr -d " ")" = 2 ]'
# ---------- actions on a task, woken when what they wait for is done (kit 0.25.0, kit api 1.30) ----------
o1=$(tk act 1 "寫測試" --agent qa --json 2>/dev/null)
o2=$(HC_TERMINAL_ID=t7 tk act 1 "改程式" 2>&1)
o3=$(HC_TERMINAL_ID=t7 tk act 1 "上線" --after 1 --after 2 --after 1 --json 2>/dev/null)
o4=$(tk act 1 "通知 qa" --agent qa --after 2 2>&1)
check "task act: numbered 1, 2, ... in the task, an act line (extra: after|agent)" 'printf "%s" "$o1" | mj /dev/stdin "assert d=={\"id\":1,\"k\":1}, d" && [ "$o2" = "任務 #1 記下行動 #2：改程式" ] && printf "%s" "$o3" | mj /dev/stdin "assert d[\"k\"]==3" && [ "$o4" = "任務 #1 記下行動 #4：通知 qa（等 #2 做完）" ] && [ "$(grep "	act	" "$TD/1.tsv" | cut -f2-6)" = "$(printf "act			寫測試	|qa\nact	dev	t7	改程式	|\nact	dev	t7	上線	1,2|\nact			通知 qa	2|qa")" ]'
e1=$(tk act 1 x --after 5 --json 2>/dev/null); r1=$?; e2=$(tk act 1 x --after 9 --json 2>/dev/null); r2=$?
e3=$(tk act 1 x --after 1x 2>&1); r3=$?; e4=$(tk act 1 x --agent Bad 2>&1); r4=$?; e5=$(tk act 1 9 done --proof 測過#1 --json 2>/dev/null); r5=$?
e6=$(tk act 1 "$(printf "%01501d" 0)" 2>&1); r6=$?; e7=$(tk act 1 2>&1); r7=$?; e8=$(tk act 1 1 done --proof 測過#1 --after 2 2>&1); r8=$?; e9=$(tk act x y --json 2>/dev/null); r9=$?
check "task act: waiting on itself, on one not there, bad numbers, a bad agent, too long, nothing: refused, nothing written" 'printf "%s" "$e1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\" and \"自己\" in d[\"error\"][\"message\"]" && printf "%s" "$e2" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\"" && [ $r1 -ne 0 ] && [ $r2 -ne 0 ] && [ $r3 -ne 0 ] && echo "$e3" | grep -q 只能是數字 && [ $r4 -ne 0 ] && echo "$e4" | grep -q "agent 名稱" && [ $r5 -ne 0 ] && printf "%s" "$e5" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\"" && [ $r6 -ne 0 ] && echo "$e6" | grep -q 太長 && [ $r7 -ne 0 ] && [ $r8 -ne 0 ] && [ $r9 -ne 0 ] && printf "%s" "$e9" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && [ "$(grep -c "	act	" "$TD/1.tsv")" = 4 ] && ! grep -q "	actdone	" "$TD/1.tsv"'
: > "$FHC/log"
out=$(PATH="$FHC:$PATH" tk act 1 1 done --proof 測過#1 --json 2>/dev/null)
check "task act K done: an actdone line; one that also waits for another not done is not woken; what is still queued for it dropped (hc unqueue)" 'printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":1,\"k\":1,\"woken\":[]}, d" && [ "$(grep -c "^send " "$FHC/log")" = 0 ] && grep -qx "unqueue t7 --key task:1:act:1" "$FHC/log" && [ "$(tail -n 1 "$TD/1.tsv" | cut -f2,5,6)" = "$(printf "actdone\t寫測試\t1")" ]'
out=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 tk act 1 2 done --proof 測過#1 --json 2>/dev/null)
check "task act K done: wakes each that waits only for done ones: its own tab, else the tab bound to its agent, over hc; a notice line each" 'printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":1,\"k\":2,\"woken\":[{\"k\":3,\"agent\":\"dev\",\"tab\":\"t7\",\"sent\":True},{\"k\":4,\"agent\":\"qa\",\"tab\":\"t8\",\"sent\":True}]}, d" && [ "$(grep -c "^send " "$FHC/log")" = 2 ] && grep -qxF "send --json --queue --key task:1:act:3 --ttl 21600 t7 [#my-repo #1] 輪到你了：上線（等的 #2 做完了）" "$FHC/log" && grep -qF " t8 [#my-repo #1] 輪到你了：通知 qa（等的 #2 做完了）" "$FHC/log" && grep -q "	notice	.*	叫醒 dev 做行動 #3：上線	dev$" "$TD/1.tsv" && grep -q "	notice	.*	叫醒 qa 做行動 #4：通知 qa	qa$" "$TD/1.tsv"'
o1=$(tk act 1 2 done --proof 測過#1 --json 2>/dev/null); r1=$?
tk act 1 "收尾" --agent nobody --after 3 >/dev/null 2>&1
o2=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 tk act 1 3 done --proof 測過#1 2>&1)
check "task act K done: twice: exists; woken with no tab: not sent, still noted" '[ $r1 -ne 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"exists\"" && [ "$o2" = "$(printf "任務 #1 的行動 #3 做完了：上線\n  輪到行動 #5（nobody）：收尾（沒送到）")" ] && [ "$(grep -c "^send " "$FHC/log")" = 2 ] && grep -q "	叫醒 nobody 做行動 #5：收尾	nobody$" "$TD/1.tsv"'
tk act 3 "私下做" >/dev/null 2>&1
check "task show --json, status --json: acts after asks (status: none for a private one)" 'tk show 1 --json 2>/dev/null | mj /dev/stdin "a=d[\"acts\"]; assert list(d)[12:14]==[\"asks\",\"acts\"] and all(list(x)==$ACT for x in a) and [x[\"done\"] for x in a]==[True,True,True,False,False] and a[2][\"after\"]==[1,2] and a[0][\"after\"]==[] and [x[\"agent\"] for x in a]==[\"qa\",\"dev\",\"dev\",\"qa\",\"nobody\"] and a[0][\"at\"]>1e12 and d[\"thread\"][-1][\"kind\"]==\"notice\"" && AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "t={x[\"id\"]: x for x in d[\"tasks\"]}; assert len(t[1][\"acts\"])==5 and t[3][\"acts\"]==[]" && tk show 3 --json 2>/dev/null | mj /dev/stdin "assert [x[\"text\"] for x in d[\"acts\"]]==[\"私下做\"] and d[\"acts\"][0][\"agent\"] is None"'
out=$(tk show 1 2>&1)
check "task show: the actions for people" 'echo "$out" | grep -qx "行動 #1：寫測試（qa，做完了，驗證過：測過#1）" && echo "$out" | grep -qx "行動 #3：上線（dev，等 #1、#2，做完了，驗證過：測過#1）" && echo "$out" | grep -qx "行動 #5：收尾（nobody，等 #3）"'
# ---------- meetings on a task (kit 0.27.0, kit api 1.32) ----------
: > "$FHC/log"
out=$(PATH="$FHC:$PATH" tk meet 1 --with qa,dev,nobody,qa "用 A 還是 B？" --json 2>/dev/null)
check "task meet: a meet line (extra: the agents, each once), the question to each agent's tab over hc with one key; no tab: not sent" 'printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":1,\"meet\":1,\"sent\":[{\"agent\":\"qa\",\"tab\":\"t8\",\"sent\":True},{\"agent\":\"dev\",\"tab\":\"t7\",\"sent\":True},{\"agent\":\"nobody\",\"tab\":None,\"sent\":False}]}, d" && [ "$(grep "	meet	" "$TD/1.tsv" | cut -f2,5,6)" = "$(printf "meet\t用 A 還是 B？\tqa,dev,nobody")" ] && [ "$(wc -l < "$FHC/log" | tr -d " ")" = 2 ] && grep -qxE "send --json --queue --key task:1:[0-9]+:[0-9]+ t8 \[#my-repo #1\] 開會：用 A 還是 B？請用 kit task say 1 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。" "$FHC/log" && grep -q " t7 \[#my-repo #1\] 開會：" "$FHC/log" && [ "$(cut -d" " -f5 "$FHC/log" | sort -u | wc -l | tr -d " ")" = 1 ]'
: > "$FHC/log"; out=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 tk meet 1 --with dev -- "-x 要不要" 2>&1)
check "task meet: not to the tab that runs it; after --: a topic starting with -; 。 added after the topic" '[ "$out" = "$(printf "任務 #1 開了會議 #2：-x 要不要\n  問 dev（沒送到）")" ] && [ ! -s "$FHC/log" ]'
HC_TERMINAL_ID=t8 tk say 1 "選 A" >/dev/null 2>&1; HC_TERMINAL_ID=t8 tk say 1 "真的選 A" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk say 1 "巡邏：不算" >/dev/null 2>&1
out=$(tk show 1 --json 2>/dev/null)
check "task show --json: meets after acts; replies: the agents asked that said a reply after it (each once; a patrol line not)" 'printf "%s" "$out" | mj /dev/stdin "m=d[\"meets\"]; assert list(d)[13:15]==[\"acts\",\"meets\"] and all(list(x)==$MEET for x in m) and m[0][\"at\"]>1e12 and [(x[\"m\"],x[\"topic\"],x[\"with\"],x[\"open\"],x[\"replies\"]) for x in m]==[(1,\"用 A 還是 B？\",[\"qa\",\"dev\",\"nobody\"],True,1),(2,\"-x 要不要\",[\"dev\"],True,0)], m"'
o1=$(tk meet 1 --close "選 A" 2>&1); o2=$(tk meet 1 --close --json -- "-第一個也結" 2>/dev/null); o3=$(tk meet 1 --close "沒有了" --json 2>/dev/null); r3=$?
check "task meet --close: the latest open meeting, a meetend line (extra: its number); none open: not_found" '[ "$o1" = "任務 #1 會議 #2 的結論：選 A" ] && printf "%s" "$o2" | mj /dev/stdin "assert d=={\"id\":1,\"meet\":1}, d" && [ $r3 -ne 0 ] && printf "%s" "$o3" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\"" && [ "$(grep "	meetend	" "$TD/1.tsv" | cut -f2,5,6)" = "$(printf "meetend\t選 A\t2\nmeetend\t-第一個也結\t1")" ]'
HC_TERMINAL_ID=t7 tk say 1 "晚到的看法" >/dev/null 2>&1
out=$(tk show 1 2>&1)
check "task show: the meetings for people (a reply after the conclusion: not counted)" 'echo "$out" | grep -qx "會議 #1：用 A 還是 B？（qa、dev、nobody；回了 1/3；已結論）" && echo "$out" | grep -qx "會議 #2：-x 要不要（dev；回了 0/1；已結論）"'
: > "$FHC/log"; out=$(PATH="$FHC:$PATH" tk meet 2 --with qa,mach/t9 "跨機器看稿" --json 2>/dev/null)
KIT_TAB=mach/t9 tk say 2 "看過了" --kind reply >/dev/null 2>&1
check "task meet: a tab on another machine (machine/tab) is asked, sent to it, and its reply counts" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"sent\"][1]==dict(agent=\"mach/t9\", tab=\"mach/t9\", sent=True), d" && grep -q "mach/t9" "$FHC/log" && tk show 2 2>&1 | grep -q "回了 1/2"'
tk meet 2 --close "看完" >/dev/null 2>&1
n0=$(wc -l < "$TD/1.tsv")
e1=$(tk meet 1 --with Bad x --json 2>/dev/null); r1=$?; e2=$(tk meet 1 --with "a,,b" x 2>&1); r2=$?; e3=$(tk meet 1 --with a,b,c,d,e,f,g x 2>&1); r3=$?
e4=$(tk meet 1 x 2>&1); r4=$?; e5=$(tk meet 1 --with a "$(printf "%01501d" 0)" --json 2>/dev/null); r5=$?; e6=$(tk meet 1 --with a 2>&1); r6=$?
e7=$(tk meet 1 --close --with a x 2>&1); r7=$?; e8=$(tk meet x --with a y --json 2>/dev/null); r8=$?; e9=$(tk meet 1 --close "$(printf "%01501d" 0)" --json 2>/dev/null); r9=$?
e10=$(tk meet 1 --with "a b" x 2>&1); r10=$?
check "task meet: a bad or empty agent name, 7 agents, no --with, too long, no topic, --close with --with, a bad number, a long conclusion: refused, nothing written" 'printf "%s" "$e1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\" and \"Bad\" in d[\"error\"][\"message\"]" && [ $r1 -ne 0 ] && [ $r2 -ne 0 ] && echo "$e2" | grep -q "agent 名稱" && [ $r3 -ne 0 ] && echo "$e3" | grep -q "1 到 6 個" && [ $r4 -ne 0 ] && echo "$e4" | grep -q 用法 && [ $r5 -ne 0 ] && printf "%s" "$e5" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"too-long\"" && [ $r6 -ne 0 ] && [ $r7 -ne 0 ] && [ $r8 -ne 0 ] && printf "%s" "$e8" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && [ $r9 -ne 0 ] && printf "%s" "$e9" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"too-long\"" && [ $r10 -ne 0 ] && [ "$(wc -l < "$TD/1.tsv")" = "$n0" ]'
tk meet 3 --with qa "私下開會" >/dev/null 2>&1
check "status --json: a private one's meets: []; show: there" 'AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "t={x[\"id\"]: x for x in d[\"tasks\"]}; assert t[3][\"meets\"]==[] and [x[\"m\"] for x in t[1][\"meets\"]]==[1,2]" && tk show 3 --json 2>/dev/null | mj /dev/stdin "assert [x[\"topic\"] for x in d[\"meets\"]]==[\"私下開會\"]"'
check "help: kit task meet" 'kit help 2>&1 | grep -q "^  kit task meet <編號> --with " && kit help 2>&1 | grep -q "^  kit task meet <編號> --close "'
check "api: 1.68" '[ "$(kit api)" = 1.68 ]'
if [ -n "$PWSH" ]; then
    for c in "list" "list --all" "list --json" "list --all --find parser --json" "show 1" "show 1 --json" "show 2" "show 3 --json" "act 1 2 done --proof 測過#1 --json" "act 1 7 done --proof 測過#1 --json" "act 1 x --after 6 --json" "act 1 x --after 9" "meet 1 --close x --json" "meet 1 --with Bad x" "meet 1 --with a,b,c,d,e,f,g x --json" "meet 1 --with a,,b x" "meet 1 x"; do
        # shellcheck disable=SC2086
        a=$(tk $c 2>&1); b=$(tp $c 2>&1)
        check "kit.ps1 task $c: the same as kit" '[ -n "$a" ] && same "$a" "$b"'
    done
    a=$(AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$TK/conf" kps status --json 2>/dev/null | at0)
    check "kit.ps1 status --json: the same tasks" '[ -n "$a" ] && same "$a" "$b"'
    a=$( ( cd "$W" && CODEX_THREAD_ID=th1 AGENTKIT_CONFIG="$TK/conf" "$KIT" note --json ) 2>/dev/null); b=$( ( cd "$W" && CODEX_THREAD_ID=th1 AGENTKIT_CONFIG="$TK/conf" kps note --json ) 2>/dev/null)
    check "kit.ps1 note --json: the same task (the tab's now)" '[ -n "$a" ] && same "$a" "$b"'
    out=$( ( cd "$W" && CODEX_THREAD_ID=th2 HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" kps note --json --task 1 "PS 的進度" ) 2>/dev/null)
    ( cd "$W" && HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" kps pending add --no-task t --keep --id p1 "PS 問的" ) >/dev/null 2>&1
    o2=$(tk show 3 --json 2>/dev/null)
    check "kit.ps1 note --task, pending add: a note line, an ask line (the tab's task), the same files kit reads" 'printf "%s" "$out" | mj /dev/stdin "assert list(d)[-1]==\"task\" and d[\"task\"]==1" && grep -q "	note	qa	t8	PS 的進度	$" "$TD/1.tsv" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"asks\"]==[\"a2\",\"p1\"]" && AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "assert [x[\"task\"] for x in d[\"pending\"] if x[\"id\"]==\"p1\"]==[3]"'
    ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" kps pending answer p1 "PS 答的" ) >/dev/null 2>&1
    check "kit.ps1 pending answer: an answer line, not in asks" 'grep -q "	answer	.*	PS 答的	p1$" "$TD/3.tsv" && tk show 3 --json 2>/dev/null | mj /dev/stdin "assert d[\"asks\"]==[\"a2\"]"'
    a=$(AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$TK/conf" kps status --json 2>/dev/null | at0)
    check "kit.ps1 status --json: the same pending task and asks" '[ -n "$a" ] && same "$a" "$b"'
    : > "$FHC/log"; PATH="$FHC:$PATH" tp say 1 "PS 再一次" >/dev/null 2>&1; PATH="$FHC:$PATH" tp say 1 "PS 再一次" >/dev/null 2>&1
    check "kit.ps1 task say: the same words twice: two keys" '[ "$(grep -c " t7 \[#my-repo #1\] 站長問：PS 再一次（" "$FHC/log")" = 2 ] && [ "$(cut -d" " -f5 "$FHC/log" | sort -u | wc -l | tr -d " ")" = 2 ] && grep -q "^send --json --queue --key task:1:[0-9]*:[0-9]* t7 " "$FHC/log"'
    out=$(tp new "PS 開的" --json 2>/dev/null)
    check "kit.ps1 task new: the next number, the channel from the repo" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"id\"]==4 and d[\"channel\"]==\"my-repo\" and d[\"title\"]==\"PS 開的\""'
    HC_TERMINAL_ID=t7 tp take 4 >/dev/null 2>&1
    out=$(PATH="$FHC:$PATH" tp say 4 "PS 說的" --json 2>/dev/null)
    check "kit.ps1 task take, say: sent to the tab with hc, the same file kit reads" 'printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":4,\"kind\":\"reply\",\"sent\":True,\"to\":[\"t7\"],\"asked\":\"dev\",\"auto_act\":None}, d" && grep -qF " t7 [#my-repo #4] 站長問：PS 說的（" "$FHC/log" && tk show 4 --json 2>/dev/null | mj /dev/stdin "assert d[\"last\"][\"text\"]==\"PS 說的\" and d[\"tabs\"]==[\"t7\"] and d[\"state\"]==\"doing\""'
    o1=$(tp say 4 x --json 2>/dev/null); o2=$(tp set 4 state bogus 2>&1); r2=$?; o3=$(tp show 99 --json 2>/dev/null); r3=$?
    check "kit.ps1 task: no hc: sent false; a wrong state, one not there: refused" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"sent\"] is False" && [ $r2 -ne 0 ] && echo "$o2" | grep -q 狀態只能是 && [ $r3 -ne 0 ] && printf "%s" "$o3" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\""'
    o1=$(tp act 4 "PS 一" --json 2>/dev/null); o2=$(HC_TERMINAL_ID=t8 tp act 4 "PS 二" --after 1 2>&1)
    : > "$FHC/log"; out=$(PATH="$FHC:$PATH" tp act 4 1 done --proof 測過#1 --json 2>/dev/null)
    check "kit.ps1 task act, K done: the same lines kit writes, wakes over hc" 'printf "%s" "$o1" | mj /dev/stdin "assert d=={\"id\":4,\"k\":1}" && [ "$o2" = "任務 #4 記下行動 #2：PS 二（等 #1 做完）" ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":4,\"k\":1,\"woken\":[{\"k\":2,\"agent\":\"qa\",\"tab\":\"t8\",\"sent\":True}]}, d" && grep -qxE "send --json --queue --key task:4:act:[0-9]+ --ttl 21600 t8 \[#my-repo #4\] 輪到你了：PS 二（等的 #1 做完了）" "$FHC/log" && [ "$(grep -E "	(act|actdone|notice)	" "$TD/4.tsv" | cut -f2-6)" = "$(printf "act			PS 一	|\nact	qa	t8	PS 二	1|\nactdone			PS 一	1\nnotice			叫醒 qa 做行動 #2：PS 二	qa")" ]'
    tk act 4 "同一句" >/dev/null 2>&1; tp act 4 "同一句" >/dev/null 2>&1
    tk act 4 "等三" --agent nobody --after 3 >/dev/null 2>&1; tp act 4 "等四" --agent nobody --after 4 >/dev/null 2>&1
    a=$(tk act 4 3 done --proof 測過#1 2>&1); b=$(tp act 4 4 done --proof 測過#1 2>&1)
    check "kit.ps1 task act K done: the same output as kit" '[ "$a" = "$(printf "任務 #4 的行動 #3 做完了：同一句\n  輪到行動 #5（nobody）：等三（沒送到）")" ] && [ "$b" = "$(printf "%s" "$a" | sed "s/#3/#4/; s/#5/#6/; s/等三/等四/")" ]'
    a=$(tk show 4 --json 2>/dev/null); b=$(tp show 4 --json 2>/dev/null); a2=$(tk show 4 2>&1); b2=$(tp show 4 2>&1)
    check "kit.ps1 task show: the same acts" '[ -n "$a" ] && same "$a" "$b" && same "$a2" "$b2" && printf "%s" "$a" | mj /dev/stdin "assert [x[\"done\"] for x in d[\"acts\"]]==[True,False,True,True,False,False]"'
    : > "$FHC/log"; out=$(PATH="$FHC:$PATH" tp meet 4 --with qa,dev,nobody "PS 開會？" --json 2>/dev/null)
    o2=$(HC_TERMINAL_ID=t7 tp meet 4 --with dev "PS 自己" 2>&1); HC_TERMINAL_ID=t8 tk say 4 "PS 的看法" >/dev/null 2>&1
    check "kit.ps1 task meet: the same lines and hc message kit writes" 'printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":4,\"meet\":1,\"sent\":[{\"agent\":\"qa\",\"tab\":\"t8\",\"sent\":True},{\"agent\":\"dev\",\"tab\":\"t7\",\"sent\":True},{\"agent\":\"nobody\",\"tab\":None,\"sent\":False}]}, d" && grep -qxE "send --json --queue --key task:4:[0-9]+:[0-9]+ t8 \[#my-repo #4\] 開會：PS 開會？請用 kit task say 4 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。" "$FHC/log" && [ "$(wc -l < "$FHC/log" | tr -d " ")" = 2 ] && [ "$o2" = "$(printf "任務 #4 開了會議 #2：PS 自己\n  問 dev（沒送到）")" ] && [ "$(grep "	meet	" "$TD/4.tsv" | cut -f2,5,6)" = "$(printf "meet\tPS 開會？\tqa,dev,nobody\nmeet\tPS 自己\tdev")" ]'
    a=$(tk show 4 --json 2>/dev/null); b=$(tp show 4 --json 2>/dev/null); a2=$(tk show 4 2>&1); b2=$(tp show 4 2>&1)
    check "kit.ps1 task show: the same meets" '[ -n "$a" ] && same "$a" "$b" && same "$a2" "$b2" && printf "%s" "$a" | mj /dev/stdin "assert [(x[\"open\"],x[\"replies\"]) for x in d[\"meets\"]]==[(True,1),(True,0)]"'
    a=$(tp meet 4 --close "PS 結論" --json 2>/dev/null); b=$(tp meet 4 --close "PS 先結" 2>&1); c=$(tp meet 4 --close x --json 2>/dev/null)
    check "kit.ps1 task meet --close: the latest open one, then the one before; none: not_found" 'printf "%s" "$a" | mj /dev/stdin "assert d=={\"id\":4,\"meet\":2}" && [ "$b" = "任務 #4 會議 #1 的結論：PS 先結" ] && printf "%s" "$c" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\"" && tk show 4 2>&1 | grep -qx "會議 #1：PS 開會？（qa、dev、nobody；回了 1/3；已結論）"'
    a=$(AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$TK/conf" kps status --json 2>/dev/null | at0)
    check "kit.ps1 status --json: the same meets (a private one: [])" '[ -n "$a" ] && same "$a" "$b"'
    same "$a" "$b" || { printf '%s\n' "$a" > "$TK/st-sh"; printf '%s\n' "$b" > "$TK/st-ps"; diff "$TK/st-sh" "$TK/st-ps" | head -n 12 | sed 's/^/  status sh<>ps: /'; }   # (red once on Linux, 12/8: the lines that differ, not the first 400 bytes)
    tp done 4 "PS 做完" --proof 測過#1 --all >/dev/null 2>&1   # (its actions not done: --all)
    a=$(tk show 4 2>&1); b=$(tp show 4 2>&1)
    check "kit.ps1 task done, show: the same" 'same "$a" "$b" && echo "$a" | grep -qx "下次怎麼改：PS 做完"'
fi
# a tab on another machine (kit-relay) marks done only an action given to it
fr=$(tk new "別台標做完" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$fr" "給別台" --agent mach/t9 >/dev/null 2>&1; tk act "$fr" "給 qa" --agent qa >/dev/null 2>&1
fo1=$(KIT_TAB=mach/t9 tk act "$fr" 2 done --proof 看過#1 --json 2>/dev/null); fr1=$?; fo2=$(KIT_TAB=mach/t9 tk act "$fr" 1 done --proof 看過#1 2>&1); fr2=$?
check "task act K done from another machine's tab: only an action given to it (else usage, nothing written)" '[ $fr1 -ne 0 ] && printf "%s" "$fo1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\" and \"只能標派給自己\" in d[\"error\"][\"message\"]" && [ $fr2 -eq 0 ] && [ "$(grep -c "	actdone	" "$TD/$fr.tsv")" = 1 ]'
tk act "$fr" "等別台回" --wait ask:mach/t9 >/dev/null 2>&1; fa=$?; ( cd "$W" && KIT_TAB=mach/t9 AGENTKIT_CONFIG="$TK/conf" "$KIT" task say "$fr" --kind reply --answers 3 "好了" ) >/dev/null 2>&1
check "--wait ask:<machine>/<tab>: taken; that tab's reply on the card answering it (--answers 3) meets it (answered)" '[ $fa -eq 0 ] && tk show "$fr" --json 2>/dev/null | mj /dev/stdin "w=d[\"acts\"][2][\"wait\"]; assert w[\"kind\"]==\"ask\" and w[\"key\"]==\"mach/t9\" and w[\"met\"][\"result\"]==\"answered\", w"'
# ---------- what is left for this tab before it stops; Claude's Stop hook (kit 0.27.1, kit api 1.34) ----------
mkdir -p "$TK/conf/tabs/t9"; printf 'agent\tops\n' > "$TK/conf/tabs/t9/tab.tsv"
n=$(tk new "收尾的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); m=$(tk new "沒接的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
tk act "$m" "沒接的行動" --agent ops >/dev/null 2>&1; printf 'task\t%s\n' "$m" >> "$TK/conf/tabs/t9/tab.tsv"
o1=$(HC_TERMINAL_ID=t9 tk stopcheck 2>&1); tk act "$m" 1 done --proof 測過#1 >/dev/null 2>&1   # (its --agent ops: listed on any card)
HC_TERMINAL_ID=t9 tk take "$n" >/dev/null 2>&1
tk act "$n" "給 ops" --agent ops >/dev/null 2>&1; HC_TERMINAL_ID=t9 tk act "$n" "自己記的" >/dev/null 2>&1; tk act "$n" "給別人" --agent qa >/dev/null 2>&1; tk act "$n" "還在等" --agent ops --after 1 >/dev/null 2>&1
tk meet "$n" --with ops,qa "選哪個？" >/dev/null 2>&1
o2=$(HC_TERMINAL_ID=t9 tk stopcheck 2>&1); r2=$?; o3=$(HC_TERMINAL_ID=t9 tk stopcheck --json 2>/dev/null); o4=$(tk stopcheck --json 2>/dev/null); r4=$?; o5=$(HC_TERMINAL_ID=t9 tk stopcheck x 2>&1); r5=$?
check "task stopcheck: the tab's tasks (taken, or tab.tsv's task): its agent's actions and its own with no --agent that can start, open meetings its agent has not replied to" '[ "$o1" = "任務 #$m 還有：行動 #1 沒接的行動" ] && [ $r2 -eq 0 ] && [ "$o2" = "$(printf "任務 #%s 還有：行動 #1 給 ops\n任務 #%s 還有：行動 #2 自己記的\n任務 #%s 會議 #1 等你回覆：選哪個？" $n $n $n)" ] && printf "%s" "$o3" | mj /dev/stdin "assert d=={\"left\":[{\"id\":$n,\"kind\":\"act\",\"k\":1,\"text\":\"給 ops\"},{\"id\":$n,\"kind\":\"act\",\"k\":2,\"text\":\"自己記的\"},{\"id\":$n,\"kind\":\"meet\",\"m\":1,\"text\":\"選哪個？\"}]}, d" && [ $r4 -eq 0 ] && [ "$o4" = "{\"left\": []}" ] && [ $r5 -ne 0 ]'
hk() { echo '{"session_id":"s","stop_hook_active":false}' | ( cd "$W" && HC_TERMINAL_ID=t9 AGENTKIT_CONFIG="$TK/conf" "$@" task stopcheck --hook ); }
h1=$(hk "$KIT" 2>/dev/null); r1=$?; h2=$(hk "$KIT" 2>/dev/null)
check "task stopcheck --hook: blocks the stop once (JSON decision block, the lines and what to do), not again for the same things left" '[ $r1 -eq 0 ] && printf "%s" "$h1" | mj /dev/stdin "assert d[\"decision\"]==\"block\" and d[\"reason\"]==\"這格還有任務上的事沒做完：任務 #$n 還有：行動 #1 給 ops；任務 #$n 還有：行動 #2 自己記的；任務 #$n 會議 #1 等你回覆：選哪個？做完用 kit task act N k done --proof \\\"跑了什麼、看到什麼\\\" 標掉（目標卡：做到完成條件，kit task done N … --proof …）；真的要等，用 kit task act N k --wait 種類:鍵 記下等什麼（ci:<sha>、pr:<號碼>、review:<sha>、ask:<題名或格>、time:<HH:MM>、on:subagent-<Agent 工具給的 agentId>（背景助手做完自動到）、on:<名字>（背景 shell 指令後面加 ; kit event on <名字> done）；到了 kit 叫醒你），等別人就用 kit task say N 說等誰，再停。不用等的事直接做，不要拿 time: 當佔位。\", d" && [ -z "$h2" ] && grep -qx "stopcheck	$n:act:1,$n:act:2,$n:meet:1" "$TK/conf/tabs/t9/tab.tsv"'
if [ -n "$PWSH" ]; then
    a=$(HC_TERMINAL_ID=t9 tp stopcheck 2>&1); b=$(HC_TERMINAL_ID=t9 tp stopcheck --json 2>/dev/null); c=$(hk "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" 2>/dev/null)
    check "kit.ps1 task stopcheck: the same; --hook: the same things left: not again (the same tab.tsv key)" 'same "$a" "$o2" && same "$b" "$o3" && [ -z "$c" ]'
fi
tk act "$n" 1 done --proof 測過#1 >/dev/null 2>&1
if [ -n "$PWSH" ]; then h3=$(hk "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" 2>/dev/null); else h3=$(hk "$KIT" 2>/dev/null); fi
h4=$(hk "$KIT" 2>/dev/null)
check "task stopcheck --hook: what is left changed (an action woken): blocks again, once" 'printf "%s" "$h3" | mj /dev/stdin "assert d[\"decision\"]==\"block\" and \"行動 #4 還在等\" in d[\"reason\"] and \"行動 #1 \" not in d[\"reason\"]" && [ -z "$h4" ]'
HC_TERMINAL_ID=t9 tk say "$n" "選 A" >/dev/null 2>&1; tk act "$n" 2 done --proof 測過#1 >/dev/null 2>&1; tk act "$n" 4 done --proof 測過#1 >/dev/null 2>&1
h5=$(hk "$KIT" 2>/dev/null); r5=$?
check "task stopcheck --hook: nothing left: no block, the key cleared" '[ $r5 -eq 0 ] && [ -z "$h5" ] && grep -qx "stopcheck	" "$TK/conf/tabs/t9/tab.tsv" && [ -z "$(HC_TERMINAL_ID=t9 tk stopcheck 2>&1)" ]'
printf '%s\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"做好了\n要不要合併？"}]}}' > "$TK/tr.jsonl"; : > "$FHC/log"
echo "{\"session_id\":\"s\",\"transcript_path\":\"$TK/tr.jsonl\"}" | ( cd "$W" && PATH="$FHC:$PATH" CLAUDECODE=1 HC_TERMINAL_ID=t9 AGENTKIT_CONFIG="$TK/conf" "$KIT" task stopcheck --hook ) >/dev/null 2>&1
check "task stopcheck --hook in Claude: what it last said (its transcript, the line that asks) kept on its terminal: hc report --said" 'grep -qx "report idle --app claude-code --said 要不要合併？" "$FHC/log"'
if [ -n "$PWSH" ]; then : > "$FHC/log"
    echo "{\"session_id\":\"s\",\"transcript_path\":\"$TK/tr.jsonl\"}" | ( cd "$W" && PATH="$FHC:$PATH" CLAUDECODE=1 HC_TERMINAL_ID=t9 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task stopcheck --hook ) >/dev/null 2>&1
    check "kit.ps1 task stopcheck --hook in Claude: the same hc report --said" 'grep -qx "report idle --app claude-code --said 要不要合併？" "$FHC/log"'
    printf '%s\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"好"}]}}' > "$TK/tr1.jsonl"; : > "$FHC/log"
    sd1=$(echo "{\"session_id\":\"s\",\"transcript_path\":\"$TK/tr1.jsonl\"}" | ( cd "$W" && PATH="$FHC:$PATH" CLAUDECODE=1 HC_TERMINAL_ID=t9 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task stopcheck --hook ) 2>&1)
    check "kit.ps1 task stopcheck --hook: Claude's last words one character: said, no error (a lone regex match has no Count, #171)" 'grep -qx "report idle --app claude-code --said 好" "$FHC/log" && ! printf "%s" "$sd1" | grep -q Count'
fi
g=$(tk new "給格子的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t9 tk take "$g" >/dev/null 2>&1; tk act "$g" "給這格的" --agent t9 >/dev/null 2>&1; o6=$(HC_TERMINAL_ID=t9 tk stopcheck 2>&1)
check "task stopcheck: an action given to the tab by its id (--agent t9) is the tab's too" 'printf "%s\n" "$o6" | grep -qx "任務 #$g 還有：行動 #1 給這格的"'
# ---------- --agent / --to a bare tab id hc here does not know: not taken, which machine has it (kit 0.32.2) ----------
RH="$TK/rhc"; mkdir -p "$RH"; printf '#!/bin/sh\ncase "$1 $2" in\n"machine ls") echo %s;;\n"get home/t77") echo "{}";;\n*) exit 3;;\nesac\n' "'{\"machines\":[{\"name\":\"off\",\"state\":\"disconnected\"},{\"name\":\"home\",\"state\":\"connected\"}]}'" > "$RH/hc"; chmod +x "$RH/hc"
q=$(tk new "叫得到嗎" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); nl=$(wc -l < "$TK/conf/notes/tasks/$q.tsv")
r1=$(PATH="$RH:$PATH" tk act "$q" "給別台的" --agent t77 2>&1); c1=$?; r2=$(PATH="$RH:$PATH" tk say "$q" "問" --to t78 2>&1); c2=$?
r3=$(PATH="$RH:$PATH" tk act "$q" "給這格" --agent t9 2>&1); c3=$?; r4=$(PATH="$RH:$PATH" tk act "$q" "給角色" --agent herdr-design 2>&1); c4=$?
check "task act/say: a bare tab id hc does not know is not taken (which connected machine has it); a tab here, a role name: taken" '[ $c1 -ne 0 ] && [ "$r1" = "kit: 叫不到 t77：這台的 hc 沒有這一格，是不是 home/t77？（別台的格子寫 機器/格子）" ] && [ $c2 -ne 0 ] && [ "$r2" = "kit: 叫不到 t78：這台的 hc 沒有這一格（別台的格子寫 機器/格子）" ] && [ $c3 -eq 0 ] && [ $c4 -eq 0 ] && [ $(wc -l < "$TK/conf/notes/tasks/$q.tsv") -eq $((nl + 2)) ]'
mkdir -p "$TK/conf/notes/pending"; : > "$TK/conf/notes/pending/t1d-26"   # (a question's name: one waiting here, 0.32.40)
r5=$(PATH="$RH:$PATH" tk act "$q" "等別台" --wait ask:t77 2>&1); c5=$?; r6=$(PATH="$RH:$PATH" tk act "$q" "等題" --wait ask:t1d-26 2>&1); c6=$?; r7=$(PATH="$RH:$PATH" tk act "$q" "等那台" --wait ask:home/t77 2>&1); c7=$?
check "task act --wait ask:<bare tab id> hc does not know: not taken (which machine has it); a pending's name, <machine>/<tab>: taken (kit 0.32.10)" '[ $c5 -ne 0 ] && [ "$r5" = "kit: 叫不到 ask:t77：這台的 hc 沒有這一格，是不是 home/t77？（別台的格子寫 ask:機器/格子）" ] && [ $c6 -eq 0 ] && [ $c7 -eq 0 ]'
if [ -n "$PWSH" ]; then p5=$(PATH="$RH:$PATH" tp act "$q" "等別台" --wait ask:t77 2>&1); d5=$?; check "kit.ps1 --wait ask:<bare tab id>: the same" '[ $d5 -ne 0 ] && same "$p5" "$r5"'; fi
mkdir -p "$TK/conf/notes/pending"; : > "$TK/conf/notes/pending/q-confirm-8"
k1=$(PATH="$RH:$PATH" tk act "$q" "等沒人送的" --wait ask:nobody-key 2>&1 >/dev/null); k2=$?; k3=$(PATH="$RH:$PATH" tk act "$q" "等掛的題" --wait ask:q-confirm-8 2>&1 >/dev/null); k4=$(PATH="$RH:$PATH" tk act "$q" "等這格" --wait ask:t9 2>&1 >/dev/null)
check "task act --wait ask:<key> not a pending here, not a tab or agent: refused (kit 0.32.40, t1j); a pending here, a tab: taken, no word (kit 0.32.10; the tab itself is told, 9858d8c)" '[ $k2 != 0 ] && [ "$k1" = "kit: ask:nobody-key 不是待答的題（kit pending），也不是叫得到的格或 agent：等不到。等站長答題先 kit pending add --id nobody-key 掛題；等別台的格寫 ask:機器/格子" ] && [ -z "$k3" ] && case $k4 in *提醒*|*等不到*) false;; esac'
if [ -n "$PWSH" ]; then j1=$(PATH="$RH:$PATH" tp act "$q" "PS 等沒人送的" --wait ask:nobody-key 2>&1 >/dev/null); j3=$(PATH="$RH:$PATH" tp act "$q" "PS 等掛的題" --wait ask:q-confirm-8 2>&1 >/dev/null); check "kit.ps1 --wait ask:<key> no one sends: the same" 'same "$j1" "$k1" && [ -z "$j3" ]'; fi
if [ -n "$PWSH" ]; then
    p1=$(PATH="$RH:$PATH" tp act "$q" "給別台的" --agent t77 2>&1); p2=$(PATH="$RH:$PATH" tp say "$q" "問" --to t78 2>&1)
    check "kit.ps1 task act/say: the same for a tab hc does not know" 'same "$p1" "$r1" && same "$p2" "$r2"'
fi
check "help: kit task stopcheck" 'kit help 2>&1 | grep -q "^  kit task stopcheck "'
# ---------- an action given to this tab on a task another tab took: in its stopcheck too (kit 0.31.3) ----------
mkdir -p "$TK/conf/tabs/t11" "$TK/conf/tabs/t12"; printf 'agent\taa\n' > "$TK/conf/tabs/t11/tab.tsv"; printf 'agent\tbe\n' > "$TK/conf/tabs/t12/tab.tsv"
x=$(tk new "A 接的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t11 tk take "$x" >/dev/null 2>&1
tk act "$x" "給 B 的" --agent be >/dev/null 2>&1; tk act "$x" "先做" >/dev/null 2>&1; tk act "$x" "B 接著做" --agent t12 --after 2 >/dev/null 2>&1
tk act "$x" "B 等 CI" --agent be --wait ci:abcdef1234 >/dev/null 2>&1; HC_TERMINAL_ID=t12 tk act "$x" "B 記的沒 --agent" >/dev/null 2>&1
sc() { HC_TERMINAL_ID=t12 tk stopcheck "$@"; }
o1=$(sc 2>&1); o2=$(sc --json 2>/dev/null); h1=$(echo '{}' | sc --hook 2>/dev/null)
check "task stopcheck: an action given to this tab (its agent, or its tab id) on a task another tab took; not one with its after not done, one waiting, one it wrote with no --agent; --hook blocks" '[ "$o1" = "任務 #$x 還有：行動 #1 給 B 的" ] && printf "%s" "$o2" | mj /dev/stdin "assert d==dict(left=[dict(id=$x,kind=\"act\",k=1,text=\"給 B 的\")]), d" && printf "%s" "$h1" | mj /dev/stdin "assert d[\"decision\"]==\"block\" and d[\"reason\"].startswith(\"這格還有任務上的事沒做完：任務 #$x 還有：行動 #1 給 B 的。做完用\"), d"'
if [ -n "$PWSH" ]; then a=$(HC_TERMINAL_ID=t12 tp stopcheck 2>&1); check "kit.ps1 task stopcheck: the same (another tab's task)" 'same "$a" "$o1"'; fi
tk act "$x" 1 done --proof 測過#1 >/dev/null 2>&1; o3=$(sc 2>&1); PATH="$FHC:$PATH" tk act "$x" 2 done --proof 測過#1 >/dev/null 2>&1; o4=$(sc 2>&1); tk act "$x" 3 done --proof 測過#1 >/dev/null 2>&1; o5=$(sc 2>&1)
check "task stopcheck (another tab's task): done: not listed; its after done: listed; nothing left but a wait: none" '[ -z "$o3" ] && [ "$o4" = "任務 #$x 還有：行動 #3 B 接著做" ] && [ -z "$o5" ]'
# ---------- an action given to a tab by its id: woken, patrol nudges go to that tab (kit 0.29.0, kit api 1.36) ----------
: > "$FHC/log"; g=$(tk new "等格子的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
tk act "$g" "先做" >/dev/null 2>&1; tk act "$g" "給 t9 的" --agent t9 --after 1 >/dev/null 2>&1; tk act "$g" "給遠端的" --agent far1/t5 --after 1 >/dev/null 2>&1
o1=$(tk act "$g" "壞的" --agent "far1/../x" 2>&1); r1=$?
out=$(PATH="$FHC:$PATH" tk act "$g" 1 done --proof 測過#1 --json 2>/dev/null)
check "task act --agent <tab id> or <machine>/<tab>: K done wakes that tab over hc; a bad one refused" '[ $r1 -ne 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"woken\"]==[{\"k\":2,\"agent\":\"t9\",\"tab\":\"t9\",\"sent\":True},{\"k\":3,\"agent\":\"far1/t5\",\"tab\":\"far1/t5\",\"sent\":True}], d" && grep -qF " t9 [#my-repo #$g] 輪到你了：給 t9 的" "$FHC/log" && grep -qF " far1/t5 [#my-repo #$g] 輪到你了：給遠端的" "$FHC/log"'
h=$(tk new "巡邏遠端" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$h" "前一步" >/dev/null 2>&1; tk act "$h" "卡住的" --agent far1/t5 --after 1 >/dev/null 2>&1; tk act "$h" 1 done --proof 測過#1 >/dev/null 2>&1
: > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" office patrol --nudge --idle 0 ) >/dev/null 2>&1
check "office patrol --nudge: an action waiting to start: said to whose it is (--agent far1/t5)" 'grep -qF " far1/t5 [#my-repo #$h] 巡邏：等的行動都做完了還沒開始，現在卡在哪？" "$FHC/log" && tail -n 1 "$TD/$h.tsv" | grep -q "	reply	.*	巡邏：等的行動都做完了還沒開始，現在卡在哪？	far1/t5$"'
if [ -n "$PWSH" ]; then
    : > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" kps office patrol --nudge --idle 0 ) >/dev/null 2>&1
    check "kit.ps1 office patrol --nudge: the same, to far1/t5" 'grep -qF " far1/t5 [#my-repo #$h] 巡邏：等的行動都做完了還沒開始，現在卡在哪？" "$FHC/log"'
fi
tk act "$g" 3 done --proof 測過#1 >/dev/null 2>&1; tk act "$h" 2 done --proof 測過#1 >/dev/null 2>&1   # (far1/t5's: would be in its stopcheck below too)
# ---------- the cards on another machine: office.conf tasks=, machine=; kit task there over hc exec (kit 0.29.0, kit api 1.36) ----------
FAR="$TK/far"; F2="$TK/fhc2"; mkdir -p "$FAR/tabs/t5" "$F2"; printf 'agent\tdev5\n' > "$FAR/tabs/t5/tab.tsv"; printf 'tasks=store\nmachine=far1\n' > "$FAR/office.conf"
{   # a fake hc: exec --on store runs kit with the card machine's config, its --env only (as a real one there would)
    printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\n' "$F2"
    printf '[ "$1" = exec ] || { echo "{\\"queued\\":true}"; exit 0; }\n'
    printf '[ "$3" = store ] || { echo "{\\"error\\":{\\"kind\\":\\"machine_unknown\\"}}" >&2; exit 4; }\n'
    printf 'shift 3; unset HC_TERMINAL_ID KIT_TAB KIT_AGENT KIT_TAB_TASK\n'
    printf 'while [ "$1" != -- ]; do [ "$1" = --env ] && export "$2"; shift 2; done\n'
    printf 'shift 2; cd / && PATH="%s:$PATH" AGENTKIT_CONFIG="%s" exec "%s" "$@"\n' "$FHC" "$TK/conf" "$KIT"
} > "$F2/hc"; chmod +x "$F2/hc"; : > "$F2/log"
fk() { ( cd "$W" && PATH="$F2:$PATH" HC_TERMINAL_ID=t5 AGENTKIT_CONFIG="$FAR" "$@" ); }
out=$(fk "$KIT" task new "遠端開的" --json 2>/dev/null); rc=$?
n=$(printf "%s" "$out" | mj /dev/stdin "print(d[\"id\"])" 2>/dev/null)
check "far task new: run on the tasks= machine with hc exec, as <machine>/<tab> and its agent; this folder's channel; nothing written here" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"title\"]==\"遠端開的\" and d[\"channel\"]==\"my-repo\" and d[\"thread\"][0][\"agent\"]==\"dev5\" and d[\"thread\"][0][\"tab\"]==\"far1/t5\", d" && grep -qx "exec --on store --timeout 60 --env KIT_TASKS_HERE=1 --env KIT_TAB=far1/t5 --env KIT_AGENT=dev5 --env KIT_REPO=my-repo -- kit task new 遠端開的 --json" "$F2/log" && [ ! -d "$FAR/notes/tasks" ]'
mkdir -p "$HOME/.local/bin"; cp "$F2/hc" "$HOME/.local/bin/hc"   # ssh without a login shell: no ~/.local/bin (nor the stub hc) on PATH
out=$( cd "$W" && PATH=/usr/bin:/bin HC_TERMINAL_ID=t5 AGENTKIT_CONFIG="$FAR" "$KIT" task show "$n" --json 2>&1 ); rm -f "$HOME/.local/bin/hc"
check "far: ~/.local/bin not on PATH (ssh, no login shell): kit still finds hc there" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"id\"]==$n, d"'
o1=$(fk "$KIT" task take "$n" 2>&1); r1=$?
check "far task take: the card says far1/t5 (dev5) took it, this tab.tsv here says task N, no tab made on the card machine" '[ $r1 -eq 0 ] && [ "$o1" = "接下任務 #$n（這格的 task 是 $n）" ] && grep -qx "task	$n" "$FAR/tabs/t5/tab.tsv" && tk show "$n" --json 2>/dev/null | mj /dev/stdin "assert d[\"agents\"]==[\"dev5\"] and d[\"tabs\"]==[\"far1/t5\"] and d[\"state\"]==\"doing\"" && [ ! -d "$TK/conf/tabs/far1" ]'
tk act "$n" "給 dev5" --agent dev5 >/dev/null 2>&1; tk act "$n" "給這格" --agent far1/t5 >/dev/null 2>&1; tk act "$n" "給別人" --agent qa >/dev/null 2>&1
o2=$(fk "$KIT" task stopcheck 2>&1); o3=$(fk "$KIT" task stopcheck --json 2>/dev/null)
h1=$(echo '{}' | fk "$KIT" task stopcheck --hook 2>/dev/null); h2=$(echo '{}' | fk "$KIT" task stopcheck --hook 2>/dev/null)
check "far task stopcheck: the actions given to its agent or to <machine>/<tab>; --hook blocks once (the key in this tab.tsv here)" '[ "$o2" = "$(printf "任務 #%s 還有：行動 #1 給 dev5\n任務 #%s 還有：行動 #2 給這格" $n $n)" ] && printf "%s" "$o3" | mj /dev/stdin "assert d==dict(left=[dict(id=$n,kind=\"act\",k=1,text=\"給 dev5\"),dict(id=$n,kind=\"act\",k=2,text=\"給這格\")]), d" && printf "%s" "$h1" | mj /dev/stdin "assert d[\"decision\"]==\"block\" and \"行動 #2 給這格\" in d[\"reason\"]" && [ -z "$h2" ] && grep -qx "stopcheck	$n:act:1,$n:act:2" "$FAR/tabs/t5/tab.tsv"'
out=$(fk "$KIT" task say "$n" "遠端的進度" --json 2>/dev/null); o4=$(fk "$KIT" task show 999 --json 2>/dev/null); r4=$?
check "far task say: the reply line as far1/t5 on the card; its error (not_found) comes back, exit 1" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"id\"]==$n and d[\"kind\"]==\"reply\"" && tail -n 1 "$TD/$n.tsv" | grep -q "	reply	dev5	far1/t5	遠端的進度	$" && [ $r4 -eq 1 ] && printf "%s" "$o4" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\""'
fk "$KIT" task done "$n" "下次早點說" --proof 測過#1 --all >/dev/null 2>&1
check "far task done: the card is done, this tab.tsv here has no task" 'tk show "$n" --json 2>/dev/null | mj /dev/stdin "assert d[\"state\"]==\"done\"" && grep -qx "task	" "$FAR/tabs/t5/tab.tsv"'
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"; : > "$FHC/log"
out=$(fk "$KIT" office say "遠端想到的" --json 2>/dev/null)
check "far office say: the card and the supervisor's tab on the tasks= machine (sent there)" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"boss\"]==\"boss\" and d[\"tab\"]==\"t3\" and d[\"sent\"] is True, d" && grep -qF " t3 [#my-repo #" "$FHC/log" && [ ! -d "$FAR/notes/tasks" ]'
printf 'tasks=nosuch\nmachine=far1\n' > "$FAR/office.conf"; a=$(ls "$TD" | wc -l)
o1=$(fk "$KIT" task say "$n" "到不了" 2>&1); r1=$?; o2=$(fk "$KIT" task list --json 2>/dev/null); r2=$?
printf 'tasks=store\n' > "$FAR/office.conf"; o3=$(fk "$KIT" task list 2>&1); r3=$?
check "far task: the machine unreachable: says so, exit non-zero (--json: unreachable), nothing written; no machine=: usage" '[ $r1 -ne 0 ] && echo "$o1" | grep -q "連不到放任務卡的 nosuch" && [ $r2 -ne 0 ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"unreachable\"" && [ "$(ls "$TD" | wc -l)" = "$a" ] && [ ! -d "$FAR/notes/tasks" ] && [ $r3 -ne 0 ] && echo "$o3" | grep -q "machine="'
if [ -n "$PWSH" ]; then
    printf 'tasks=store\nmachine=far1\n' > "$FAR/office.conf"; : > "$F2/log"; printf 'agent\tdev5\n' > "$FAR/tabs/t5/tab.tsv"
    PK=("$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    out=$(fk "${PK[@]}" task new "PS 遠端開的" --json 2>/dev/null); m=$(printf "%s" "$out" | mj /dev/stdin "print(d[\"id\"])" 2>/dev/null)
    o1=$(fk "${PK[@]}" task take "$m" 2>&1); tk act "$m" "給 PS 這格" --agent far1/t5 >/dev/null 2>&1
    o2=$(fk "${PK[@]}" task stopcheck 2>&1); fk "${PK[@]}" task say "$m" "PS 的進度" >/dev/null 2>&1
    check "kit.ps1 far task new, take, stopcheck, say: the same hc exec, lines on the card, this tab.tsv here" 'grep -qx "exec --on store --timeout 60 --env KIT_TASKS_HERE=1 --env KIT_TAB=far1/t5 --env KIT_AGENT=dev5 --env KIT_REPO=my-repo -- kit task new PS 遠端開的 --json" "$F2/log" && [ "$o1" = "接下任務 #$m（這格的 task 是 $m）" ] && grep -qx "task	$m" "$FAR/tabs/t5/tab.tsv" && [ "$o2" = "任務 #$m 還有：行動 #1 給 PS 這格" ] && tail -n 1 "$TD/$m.tsv" | grep -q "	reply	dev5	far1/t5	PS 的進度	$" && [ ! -d "$FAR/notes/tasks" ]'
    out=$(fk "${PK[@]}" office say "PS 遠端想到的" --json 2>/dev/null)
    printf 'tasks=nosuch\nmachine=far1\n' > "$FAR/office.conf"; o1=$(fk "${PK[@]}" task list --json 2>/dev/null); r1=$?
    printf 'tasks=store\nmachine=far1\n' > "$FAR/office.conf"; o3=$(fk "${PK[@]}" task show 999 --json 2>/dev/null); r3=$?
    check "kit.ps1 far office say; unreachable (exit non-zero, JSON unreachable); its error comes back (not_found, exit 1)" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"tab\"]==\"t3\"" && [ $r1 -ne 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"unreachable\"" && [ $r3 -eq 1 ] && printf "%s" "$o3" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\""'
fi
# ---------- kit pending on another machine: run where the cards are (tasks=): one list, one decisions.log, the answer told back over hc (kit 0.32.14; #152) ----------
printf 'tasks=store\nmachine=far1\n' > "$FAR/office.conf"; : > "$F2/log"; : > "$FHC/log"; printf 'agent\tdev5\n' > "$FAR/tabs/t5/tab.tsv"
pq=$(tk new "遠端的題目" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); PQ="$TK/conf/notes/pending"
o1=$(fk "$KIT" pending add --by-hand t "要你同意：遠端" --id fq1 --task "$pq" --pid $$ --choice 好 --choice 不要 --say 好 --in t5 2>&1); r1=$?
o2=$(fk "$KIT" pending 2>&1); o3=$(fk "$KIT" pending --json 2>/dev/null)
check "far pending add --task N: kept on the tasks= machine (an ask line on its card; far1/t5, dev5; --in t5: far1/t5; --pid not passed on: no program or folder there), nothing here; listed here from there (--json too)" '[ $r1 -eq 0 ] && [ -f "$PQ/fq1" ] && [ ! -e "$FAR/notes/pending/fq1" ] && grep -q "	ask	dev5	far1/t5	要你同意：遠端	fq1$" "$TD/$pq.tsv" && grep -qx "exec --on store .* -- kit pending add --by-hand t 要你同意：遠端 --id fq1 --task $pq --choice 好 --choice 不要 --say 好 --in far1/t5" "$F2/log" && echo "$o2" | grep -qx "fq1：#$pq 遠端的題目：要你同意：遠端（剛剛，dev5）" && printf "%s" "$o3" | mj /dev/stdin "x=[p for p in d[\"pending\"] if p[\"id\"]==\"fq1\"][0]; assert (x[\"tab\"],x[\"agent\"],x[\"task\"],x[\"pid\"],x[\"dir\"],x[\"up\"],x[\"in\"])==(\"far1/t5\",\"dev5\",$pq,None,None,[],\"far1/t5\"), x"'
( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" pending answer fq1 好 --from desktop ) >/dev/null 2>&1; o4=$(fk "$KIT" pending --json 2>/dev/null)
check "far pending answered on the tasks= machine: told to far1/t5 over hc there, on its card; gone from the list here; decisions.log there only" 'grep -qF "far1/t5 [你的回答] 要你同意：遠端：好" "$FHC/log" && grep -q "	answer	.*	好	fq1$" "$TD/$pq.tsv" && printf "%s" "$o4" | mj /dev/stdin "assert \"fq1\" not in [p[\"id\"] for p in d[\"pending\"]] and (d[\"answered\"][0][\"id\"],d[\"answered\"][0][\"tab\"])==(\"fq1\",\"far1/t5\"), d" && grep -q "	fq1	要你同意：遠端	好	" "$TK/conf/decisions.log" && [ ! -e "$FAR/decisions.log" ]'
fk "$KIT" pending add --no-task t "第二題" --id fq2 --keep >/dev/null 2>&1; fk "$KIT" pending add --no-task t "第三題" --id fq3 >/dev/null 2>&1; : > "$F2/log"
o5=$( cd "$W" && PATH="$F2:$PATH" HC_TERMINAL_ID=t5 KIT_ANSWER_FROM=phone AGENTKIT_CONFIG="$FAR" "$KIT" pending answer fq2 可以 --json 2>/dev/null); r5=$?
o6=$(fk "$KIT" pending undo fq2 --json 2>/dev/null); r6=$?; fk "$KIT" pending done fq3 >/dev/null 2>&1
check "far pending answer, undo, done: run on the tasks= machine (KIT_ANSWER_FROM passed on as --from, kept there as terminal: not that App; answered from far1/t5); nothing kept here" '[ $r5 -eq 0 ] && printf "%s" "$o5" | mj /dev/stdin "assert (d[\"id\"],d[\"from\"],d[\"tab\"])==(\"fq2\",\"terminal\",\"far1/t5\"), d" && grep -qx "exec --on store .* -- kit pending answer --from phone fq2 可以 --json" "$F2/log" && [ $r6 -eq 0 ] && printf "%s" "$o6" | mj /dev/stdin "assert d[\"undone\"]==\"可以\", d" && [ -f "$PQ/fq2" ] && [ ! -e "$PQ/fq3" ] && tail -n 1 "$TK/conf/decisions.log" | grep -q "	fq2	第二題	收回：可以	" && [ ! -d "$FAR/notes/pending" ]'
o7=$(fk "$KIT" pending add --no-task t "換真券商" --id real-fx --keep 2>&1); r7=$?; fk "$KIT" pending add --no-task t "要你簽：遠端" --id fq4 --keep --sign >/dev/null 2>&1
fk "$KIT" pending sign-message fq4 買 --at 1765000000 --host mac1 > "$TK/fsm" 2>/dev/null; ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" pending sign-message fq4 買 --at 1765000000 --host mac1 ) > "$TK/hsm" 2>/dev/null
o8=$(fk "$KIT" pending answer fq4 買 2>&1); r8=$?
check "far pending: the checks run there (real- needs --sign; a --sign one needs the Mac's signature); sign-message: the same bytes as there" '[ $r7 -ne 0 ] && echo "$o7" | grep -q "real- 開頭的題目要站長本人答" && [ ! -e "$PQ/real-fx" ] && [ -s "$TK/fsm" ] && cmp -s "$TK/fsm" "$TK/hsm" && [ $r8 -ne 0 ] && echo "$o8" | grep -q "要按指紋簽（手機或 Mac" && [ -f "$PQ/fq4" ]'
fk "$KIT" pending add --no-task t "驗收：遠端" --id fq5 --keep --choice 通過 --choice 要改 --default 通過 >/dev/null 2>&1; sed "s/^	auto	.*/	auto	1000/" "$PQ/fq5" > "$PQ/fq5.x" && mv "$PQ/fq5.x" "$PQ/fq5"
( cd "$W" && KIT_TASKS_HERE=1 AGENTKIT_CONFIG="$FAR" "$KIT" pending add --no-task t "這台自己的" --id own1 --keep ) >/dev/null 2>&1
echo '{}' | fk "$KIT" task stopcheck --hook >/dev/null 2>&1; o9=$(fk "$KIT" pending 2>&1)
fk "$KIT" pending done own1 >/dev/null 2>&1; mkdir -p "$TK/fh/.config/herdr-app/mods/agent-page" "$TK/fbin"; printf '#!/bin/sh\n"$@"\n' > "$TK/fbin/claude"; chmod +x "$TK/fbin/claude"   # (kit note needs an agent above it)
fk env HOME="$TK/fh" "$TK/fbin/claude" "$KIT" note --page >/dev/null 2>&1
check "far: stopcheck --hook here leaves a --default kept there (its patrol answers it); kit's own asks here: listed under this machine, done here; note --page: this tab's questions from there" '[ -f "$PQ/fq5" ] && echo "$o9" | grep -q "^fq5：驗收：遠端" && echo "$o9" | grep -qx "【這台（$(hostname -s 2>/dev/null || uname -n)）的】" && echo "$o9" | grep -q "^own1：這台自己的" && [ ! -e "$FAR/notes/pending/own1" ] && mj "$TK/fh/.config/herdr-app/mods/agent-page/pages/t5/status.json" "assert [w[\"cmd\"] for w in d[\"waiting\"]]==[\"kit pending answer fq5 …\",\"kit pending answer fq4 …\",\"kit pending answer fq2 …\"] and d[\"waiting\"][0][\"text\"]==\"驗收：遠端\", d"'
fn=$(tk new "遠端記進度" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); fo=$(fk "$TK/fbin/claude" "$KIT" note --task "$fn" "遠端的進度" 2>&1); fr=$?
check "far note --task N: the note line on the card there (as far1/t5), not \"no such task\" here (#152)" '[ $fr -eq 0 ] && grep -q "	note	[^	]*	far1/t5	遠端的進度	" "$TD/$fn.tsv" && ! printf "%s" "$fo" | grep -q "沒有任務"'
[ -z "$PWSH" ] || { fo=$(fk "$TK/fbin/claude" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" note --task "$fn" "PS 遠端的進度" 2>&1); fr=$?
    check "kit.ps1 far note --task N: the same" '[ $fr -eq 0 ] && grep -q "	note	[^	]*	far1/t5	PS 遠端的進度	" "$TD/$fn.tsv"'; }
if [ -n "$PWSH" ]; then
    : > "$F2/log"; : > "$FHC/log"
    o1=$(fk "${PK[@]}" pending add --by-hand t "PS 遠端" --id fp1 --task "$pq" --pid $$ --choice 好 --say 好 --in t5 2>&1); r1=$?; o2=$(fk "${PK[@]}" pending --json 2>/dev/null)
    ( cd "$W" && KIT_TASKS_HERE=1 AGENTKIT_CONFIG="$FAR" "$KIT" pending add --no-task t "這台自己的" --id own2 --keep ) >/dev/null 2>&1; o3=$(fk "${PK[@]}" pending 2>&1); fk "${PK[@]}" pending done own2 >/dev/null 2>&1
    o4=$( cd "$W" && PATH="$F2:$PATH" HC_TERMINAL_ID=t5 KIT_ANSWER_FROM=phone AGENTKIT_CONFIG="$FAR" "${PK[@]}" pending answer fp1 好 --json 2>/dev/null); r4=$?
    fk "${PK[@]}" pending sign-message fq4 買 --at 1765000000 --host mac1 > "$TK/psm" 2>/dev/null; o5=$(fk "${PK[@]}" pending add --no-task t "換真券商" --id real-fp --keep 2>&1); r5=$?
    mkdir -p "$TK/fh2/.config/herdr-app/mods/agent-page"; fk env HOME="$TK/fh2" "$TK/fbin/claude" "${PK[@]}" note --page >/dev/null 2>&1
    check "kit.ps1 far pending: add (--task, --in, --pid), list (--json; this machine's own), answer (--from), sign-message, the checks, note --page: the same, run on the tasks= machine" '[ $r1 -eq 0 ] && [ ! -e "$FAR/notes/pending/fp1" ] && grep -qx "exec --on store .* -- kit pending add --by-hand t PS 遠端 --id fp1 --task $pq --choice 好 --say 好 --in far1/t5" "$F2/log" && printf "%s" "$o2" | mj /dev/stdin "x=[p for p in d[\"pending\"] if p[\"id\"]==\"fp1\"][0]; assert (x[\"tab\"],x[\"agent\"],x[\"task\"],x[\"pid\"],x[\"dir\"],x[\"in\"])==(\"far1/t5\",\"dev5\",$pq,None,None,\"far1/t5\"), x" && echo "$o3" | grep -qx "fp1：#$pq 遠端的題目：PS 遠端（剛剛，dev5）" && echo "$o3" | grep -q "^own2：這台自己的" && [ ! -e "$FAR/notes/pending/own2" ] && [ $r4 -eq 0 ] && printf "%s" "$o4" | mj /dev/stdin "assert (d[\"id\"],d[\"from\"],d[\"tab\"])==(\"fp1\",\"terminal\",\"far1/t5\"), d" && [ ! -e "$PQ/fp1" ] && grep -qF "far1/t5 [你的回答] PS 遠端：好" "$FHC/log" && cmp -s "$TK/fsm" "$TK/psm" && [ $r5 -ne 0 ] && echo "$o5" | grep -q "real- 開頭的題目要站長本人答" && mj "$TK/fh2/.config/herdr-app/mods/agent-page/pages/t5/status.json" "assert [w[\"cmd\"] for w in d[\"waiting\"]]==[\"kit pending answer fq5 …\",\"kit pending answer fq4 …\",\"kit pending answer fq2 …\"], d"'
fi
for x in fq2 fq4 fq5; do ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" pending done $x ) >/dev/null 2>&1; done
# ---------- kit channel on another machine: run where the cards are; this folder's repo mapped to its channel there (kit 0.30.0, kit api 1.37) ----------
printf 'tasks=store\nmachine=far1\n' > "$FAR/office.conf"; : > "$F2/log"; printf 'agent\tdev5\n' > "$FAR/tabs/t5/tab.tsv"
o1=$(fk "$KIT" channel set mine --repo my-repo --agent far1/t5 2>&1); r1=$?; out=$(fk "$KIT" task new "遠端對到頻道" --json 2>/dev/null); o2=$(fk "$KIT" channel list --agent far1/t5 --json 2>/dev/null)
check "far channel set, list: run on the tasks= machine (its office.conf); far task new: this folder's repo (KIT_REPO) mapped to its channel there" '[ $r1 -eq 0 ] && grep -qx "channel.mine.repos=my-repo" "$TK/conf/office.conf" && ! grep -q "^channel" "$FAR/office.conf" && printf "%s" "$out" | mj /dev/stdin "assert d[\"channel\"]==\"mine\", d" && printf "%s" "$o2" | mj /dev/stdin "assert [c[\"name\"] for c in d[\"channels\"]]==[\"mine\"], d" && grep -q "^exec --on store .* --env KIT_REPO=my-repo -- kit channel set mine " "$F2/log"'
if [ -n "$PWSH" ]; then
    o1=$(fk "${PK[@]}" channel list --agent far1/t5 --json 2>/dev/null); o2=$(fk "${PK[@]}" task new "PS 遠端對到頻道" --json 2>/dev/null)
    check "kit.ps1 far channel list, task new: the same" 'printf "%s" "$o1" | mj /dev/stdin "assert [c[\"name\"] for c in d[\"channels\"]]==[\"mine\"], d" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"channel\"]==\"mine\", d"'
fi
# ---------- structured waits and one event inlet: kit task act --wait, kit event, patrol (kit 0.31.0, kit api 1.38) ----------
# (--channel my-repo: kit channel set above maps this repo to mine)
mkdir -p "$TK/conf/tabs/t6"; printf 'agent\tci6\n' > "$TK/conf/tabs/t6/tab.tsv"
ev() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$@" ); }
w6() { ( cd "$W" && HC_TERMINAL_ID=t6 AGENTKIT_CONFIG="$TK/conf" "$@" ); }
e=$(tk new "等事件" --channel my-repo --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); w6 "$KIT" task take "$e" >/dev/null 2>&1
o1=$(w6 "$KIT" task act "$e" "CI 綠了就合併" --wait ci:34F3AC7DEADBEEF --json 2>/dev/null)
o2=$(w6 "$KIT" task act "$e" "PR 合併後部署" 2>&1); o3=$(w6 "$KIT" task act "$e" 2 --wait pr:5550 --eta 5 2>&1)
( cd "$W" && KIT_TAB=t6 AGENTKIT_CONFIG="$TK/conf" "$KIT" pending add --no-task t --keep --id q9 "要不要上線" ) >/dev/null 2>&1   # (the question is there: a wait still to come, #188 lists one for no question; first: an ask: no one answers is refused, 0.32.40)
w6 "$KIT" task act "$e" "等回答" --wait ask:q9 >/dev/null 2>&1; w6 "$KIT" task act "$e" "等 qa 看完" >/dev/null 2>&1
w6 "$KIT" task act "$e" "審查過了就發" --wait review:ABCDEF1234567 --eta 30 >/dev/null 2>&1
ws=$(grep "	wait	" "$TD/$e.tsv" | cut -f5); wd=$(grep "	wait	" "$TD/$e.tsv" | awk -F'\t' '{ split($6, a, "|"); print a[1] ":" (a[2] == "" ? "none" : a[2] - $1) }')
check "task act --wait: a wait line (text kind:key, a sha in lowercase; extra k|eta: ci 40 minutes, --eta, ask none); K --wait on one there" 'printf "%s" "$o1" | mj /dev/stdin "assert d=={\"id\":$e,\"k\":1}, d" && [ "$o3" = "任務 #$e 的行動 #2 等 pr:5550，預計 5 分鐘內" ] && [ "$ws" = "$(printf "ci:34f3ac7deadbeef\npr:5550\nask:q9\nreview:abcdef1234567")" ] && [ "$wd" = "$(printf "1:2400\n2:300\n3:none\n5:1800")" ]'
out=$(tk show "$e" --json 2>/dev/null); o2=$(tk show "$e" 2>&1)
check "task show --json: an act's wait: kind, key, since, eta (ms), met null, progress; none: null; show: 等 kind:key" 'printf "%s" "$out" | mj /dev/stdin "a=d[\"acts\"]; w=a[0][\"wait\"]; assert all(list(x)==$ACT for x in a) and list(w)==[\"kind\",\"key\",\"since\",\"eta\",\"met\",\"progress\"] and w[\"kind\"]==\"ci\" and w[\"key\"]==\"34f3ac7deadbeef\" and w[\"eta\"]-w[\"since\"]==2400000 and w[\"met\"] is None and a[2][\"wait\"][\"eta\"] is None and a[3][\"wait\"] is None, a" && echo "$o2" | grep -qx "行動 #2：PR 合併後部署（ci6，等 pr:5550）"'
o1=$(w6 "$KIT" task stopcheck 2>&1); o2=$(w6 "$KIT" task stopcheck --json 2>/dev/null)
check "task stopcheck: waiting for an event still to come does not block; one with 等 and no --wait: told to record it" '[ "$o1" = "任務 #$e 還有：行動 #4 等 qa 看完（要等什麼就用 kit task act $e 4 --wait 種類:鍵 記下來，到了會叫醒你）" ] && printf "%s" "$o2" | mj /dev/stdin "assert d==dict(left=[dict(id=$e,kind=\"act\",k=4,text=\"等 qa 看完\")]), d"'
# patrol: a wait past its eta (overdue), a time come (met, woken), kinds never sent (unwired) (ask: kit pending answer above sent one)
x=$(( $(ls "$TD" | sed -n 's/^\([0-9]*\)\.tsv$/\1/p' | sort -n | tail -n 1) + 1 )); p=$(( $(date +%s) - 3600 )); q=$((p + 600))
printf '%s\tnew\t\t\t巡邏等待\tweb\n%s\ttake\tci6\tt6\t\t\n%s\tact\tci6\tt6\t等 review\t|\n%s\twait\tci6\tt6\treview:1234567\t1|%s\n%s\tact\tci6\tt6\t到點\t|\n%s\twait\tci6\tt6\ttime:%s\t2|%s\n' $p $p $p $p $q $p $p $q $q > "$TD/$x.tsv"
: > "$FHC/log"; out=$(PATH="$FHC:$PATH" ev "$KIT" office patrol --json 2>/dev/null)
check "office patrol --json: a wait past its eta: overdue (k, kind:key, minutes over); unwired: the kinds waited for that no event ever came for" 'printf "%s" "$out" | mj /dev/stdin "o=[s for s in d[\"stuck\"] if s[\"why\"]==\"overdue\"]; assert o==[{\"id\":$x,\"why\":\"overdue\",\"since\":${q}000,\"text\":\"等 review\",\"k\":1,\"wait\":\"review:1234567\",\"over\":50,\"nudged\":0,\"escalated\":False}] and d[\"unwired\"]==[\"ci\",\"pr\",\"review\"], d"'
check "office patrol: a time waited for came: a met line, a notice, woken over hc" '[ "$(grep "	met	" "$TD/$x.tsv" | cut -f2,5,6)" = "$(printf "met\t\t2|time")" ] && grep -qE "	notice	.*	事件：time [0-9]{2}:[0-9]{2} 到了 → 叫醒 ci6（行動 2）	ci6$" "$TD/$x.tsv" && grep -qE "^send --json --queue --key task:$x:act:[0-9]+ --ttl 21600 t6 \[#web #$x\] 等的時間到了（[0-9]{2}:[0-9]{2}）→ 行動 #2：到點$" "$FHC/log"'
: > "$FHC/log"; PATH="$FHC:$PATH" ev "$KIT" office patrol --nudge >/dev/null 2>&1; PATH="$FHC:$PATH" ev "$KIT" office patrol --nudge --idle 0 >/dev/null 2>&1; o2=$(ev "$KIT" office patrol 2>&1)
check "office patrol --nudge: an overdue wait said to whose it is, once a wait (again with --idle 0: not); the unwired kinds said" '[ "$(grep -c "巡邏：等 review:1234567" "$FHC/log")" = 1 ] && grep -qF " t6 [#web #$x] 巡邏：等 review:1234567 過了預計時間（行動 #1），現在卡在哪？" "$FHC/log" && ! grep -q "等的時間到了" "$FHC/log" && echo "$o2" | grep -qx "還沒接上的事件：ci、pr、review（有行動在等，kit event 卻從沒收過這種）"'
# idle (kit 0.31.4): not when every action not done waits for its event (not met, not past its eta; ask:/on: with no eta too)
y=$(( $(ls "$TD" | sed -n 's/^\([0-9]*\)\.tsv$/\1/p' | sort -n | tail -n 1) + 1 )); p=$(( $(date +%s) - 10800 )); q=$((p + 600)); r=$(( $(date +%s) + 3600 ))
printf '%s\tnew\t\t\t全在等\tweb\n%s\ttake\tci9\tt9\t\t\n%s\tact\tci9\tt9\t等簽\t|\n%s\twait\tci9\tt9\task:sign-accept\t1|\n%s\tact\tci9\tt9\t等部署\t|\n%s\twait\tci9\tt9\ton:y-deploy\t2|%s\n' $p $p $p $p $p $p $r > "$TD/$y.tsv"
printf '%s\tnew\t\t\t一個沒在等\tweb\n%s\ttake\tci9\tt9\t\t\n%s\tact\tci9\tt9\t等簽\t|\n%s\twait\tci9\tt9\task:sign-two\t1|\n%s\tact\tci9\tt9\t寫說明\t|\n' $p $p $p $p $p > "$TD/$((y + 1)).tsv"
printf '%s\tnew\t\t\t等過頭\tweb\n%s\ttake\tci9\tt9\t\t\n%s\tact\tci9\tt9\t等升級\t|\n%s\twait\tci9\tt9\ton:y-late\t1|%s\n' $p $p $p $p $q > "$TD/$((y + 2)).tsv"
out=$(ev "$KIT" office patrol --json 2>/dev/null)
check "office patrol: idle not when every action not done waits (ask: no eta, on: before its eta); one not waiting: idle; past its eta: idle and overdue" 'printf "%s" "$out" | mj /dev/stdin "w=lambda k: sorted(s[\"id\"] for s in d[\"stuck\"] if s[\"why\"]==k and $y<=s[\"id\"]<=$((y + 2))); assert w(\"idle\")==[$((y + 1)),$((y + 2))] and w(\"overdue\")==[$((y + 2))], d"'
# kit event: met, a line on the thread, woken; a sha either way a prefix
: > "$FHC/log"; out=$(PATH="$FHC:$PATH" ev "$KIT" event ci 34F3AC7DEADBEEF0011 ok --note "全綠" --json 2>/dev/null); rc=$?
check "event ci: kept in events.tsv; the wait it meets: a met line, a notice on the card, woken as an act done wakes (its tab), the act still open" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"kind\":\"ci\",\"key\":\"34f3ac7deadbeef0011\",\"result\":\"ok\",\"matched\":[{\"id\":$e,\"k\":1,\"agent\":\"ci6\",\"tab\":\"t6\",\"sent\":True}],\"posted\":None,\"opened\":False}, d" && [ "$(tail -n 1 "$TD/events.tsv" | cut -f2-5)" = "$(printf "ci\t34f3ac7deadbeef0011\tok\t全綠")" ] && [ "$(grep "	met	" "$TD/$e.tsv" | cut -f2,5,6)" = "$(printf "met\t全綠\t1|ok")" ] && tail -n 1 "$TD/$e.tsv" | grep -q "	notice			事件：ci 34f3ac7 綠 → 叫醒 ci6（行動 1）	ci6$" && grep -qxE "send --json --queue --key task:$e:event:ci:[0-9a-f]+ --ttl 21600 t6 \[#my-repo #$e\] 等的事到了：ci 34f3ac7 綠（全綠） → 行動 #1：CI 綠了就合併。做完了就標：kit task act $e 1 done --proof '"'"'ci 34f3ac7 綠：<看到什麼>'"'"'" "$FHC/log" && ! grep -q "	actdone	" "$TD/$e.tsv"'
o1=$(PATH="$FHC:$PATH" ev "$KIT" event review abcdef1 ok 2>&1); o2=$(ev "$KIT" event pr 9999 merged --json 2>/dev/null)
check "event: a shorter sha meets a longer wait (prefix either way); no match: kept, matched []" '[ "$o1" = "$(printf "記下事件：review abcdef1 綠\n  任務 #%s 行動 #5（ci6）：審查過了就發（送給 t6）" "$e")" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"matched\"]==[]" && [ "$(tail -n 1 "$TD/events.tsv" | cut -f2,3)" = "$(printf "pr\t9999")" ]'
# kit 0.32.5: pr blocked|stale (green but held, or idle): who waits is woken, the wait stays open; merged still meets it
pb=$(tk new "等合併" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); w6 "$KIT" task take "$pb" >/dev/null 2>&1; w6 "$KIT" task act "$pb" "合了就部署" --wait pr:6600 >/dev/null 2>&1
: > "$FHC/log"; ob=$(PATH="$FHC:$PATH" ev "$KIT" event pr 6600 blocked --note "全綠但被 do-not-auto-merge 擋著" --json 2>/dev/null)
sb=$(tk show "$pb" --json 2>/dev/null); PATH="$FHC:$PATH" ev "$KIT" event pr 6600 merged >/dev/null 2>&1; sm=$(tk show "$pb" --json 2>/dev/null)
check "event pr blocked: woken over hc with the note, the wait still open (progress, not met); merged then meets it" 'printf "%s" "$ob" | mj /dev/stdin "assert [m[\"k\"] for m in d[\"matched\"]]==[1], d" && grep -qF "全綠但被 do-not-auto-merge 擋著" "$FHC/log" && printf "%s" "$sb" | mj /dev/stdin "w=d[\"acts\"][0][\"wait\"]; assert w[\"met\"] is None and w[\"progress\"][\"result\"]==\"blocked\", w" && printf "%s" "$sm" | mj /dev/stdin "assert d[\"acts\"][0][\"wait\"][\"met\"][\"result\"]==\"merged\""'
pc=$(tk new "等 PR" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); w6 "$KIT" task take "$pc" >/dev/null 2>&1; w6 "$KIT" task act "$pc" "PR 好了就收" --wait pr:6610 >/dev/null 2>&1
: > "$FHC/log"; oc=$(PATH="$FHC:$PATH" ev "$KIT" event ci 6610abcdef0 ok --pr 6610 --note "#6610 CI 綠" --json 2>/dev/null); sc=$(tk show "$pc" --json 2>/dev/null); ev "$KIT" event pr 1 ok --pr 6610 >/dev/null 2>&1; rp=$?
check "event ci --pr N: who waits for pr:N is woken too, its wait stays open (progress); --pr on another kind: usage" 'printf "%s" "$oc" | mj /dev/stdin "assert [(m[\"id\"], m[\"k\"]) for m in d[\"matched\"]]==[($pc, 1)], d" && grep -qF "#6610 CI 綠" "$FHC/log" && printf "%s" "$sc" | mj /dev/stdin "w=d[\"acts\"][0][\"wait\"]; assert w[\"met\"] is None and w[\"progress\"][\"result\"]==\"ok\", w" && [ $rp -ne 0 ]'
pd=$(tk new "兩格同時" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); ( cd "$W" && KIT_TAB=t61 AGENTKIT_CONFIG="$TK/conf" "$KIT" task act "$pd" "dev61 寫的" ) >/dev/null 2>&1
: > "$FHC/log"; od=$( cd "$W" && PATH="$FHC:$PATH" KIT_TAB=t62 AGENTKIT_CONFIG="$TK/conf" "$KIT" task act "$pd" 1 done --proof 測過#1 2>&1 ); oe=$( cd "$W" && KIT_TAB=t61 AGENTKIT_CONFIG="$TK/conf" "$KIT" task act "$pd" "自己的" >/dev/null 2>&1; cd "$W" && KIT_TAB=t61 AGENTKIT_CONFIG="$TK/conf" "$KIT" task act "$pd" 2 done --proof 測過#1 2>&1 )
check "act K done on an action another tab wrote and touched minutes ago: said here, that tab told over hc; on its own: nothing" 'printf "%s" "$od" | grep -q "行動 #1 是 t61 寫的" && grep -qF "t61 [#$pd]" "$FHC/log" && grep -qF "把你寫的行動 #1 標成做完了" "$FHC/log" && ! printf "%s" "$oe" | grep -q "寫的，它"'
# kit 0.32.7: act N K --agent X gives action K to X: the card shows X, X is woken, stopcheck counts it for X not the old one
ra=$(tk new "改派" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$ra" "修測試" --agent dev >/dev/null 2>&1
: > "$FHC/log"; ro=$(PATH="$FHC:$PATH" tk act "$ra" 1 --agent qa --json 2>/dev/null); rs=$(tk show "$ra" --json 2>/dev/null)
r7=$( ( cd "$W" && HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task stopcheck ) 2>/dev/null); r8=$( ( cd "$W" && HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" "$KIT" task stopcheck ) 2>/dev/null)
tk act "$ra" 9 --agent qa >/dev/null 2>&1; rn=$?; tk act "$ra" 1 done --proof 測過#1 >/dev/null 2>&1; tk act "$ra" 1 --agent dev >/dev/null 2>&1; rd=$?
check "act N K --agent X: given to X (a give line), X woken over hc, stopcheck: X has it, the old one not; K missing: not found; done: refused" 'printf "%s" "$ro" | mj /dev/stdin "assert d[\"k\"]==1 and d[\"agent\"]==\"qa\", d" && printf "%s" "$rs" | mj /dev/stdin "assert d[\"acts\"][0][\"agent\"]==\"qa\", d" && grep -qE " t8 \[#([a-z0-9-]+ #)?$ra\] 行動 #1 改給你了：修測試" "$FHC/log" && grep -q "	give	" "$TD/$ra.tsv" && printf "%s" "$r8" | grep -q "#$ra" && ! printf "%s" "$r7" | grep -q "#$ra" && [ $rn -ne 0 ] && [ $rd -ne 0 ]'
out=$(tk show "$e" --json 2>/dev/null); o1=$(w6 "$KIT" task stopcheck 2>&1)
check "task show --json: met at, result, note; stopcheck: a met wait blocks (do the thing)" 'printf "%s" "$out" | mj /dev/stdin "a=d[\"acts\"]; m=a[0][\"wait\"][\"met\"]; assert list(m)==[\"at\",\"result\",\"note\"] and m[\"result\"]==\"ok\" and m[\"note\"]==\"全綠\" and a[4][\"wait\"][\"met\"][\"note\"] is None and a[0][\"done\"] is False" && printf "%s\n" "$o1" | grep -qx "先做（等的到了）：任務 #$e 還有：行動 #1 CI 綠了就合併（等的 ci:34f3ac7deadbeef 到了：ok，全綠）" && ! printf "%s\n" "$o1" | grep -q "任務 #$e 還有：行動 #2 "'
: > "$FHC/log"; ( cd "$W" && KIT_TAB=t6 AGENTKIT_CONFIG="$TK/conf" "$KIT" pending add --no-task t --keep --id q9 "要不要上線" ) >/dev/null 2>&1
( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" pending answer q9 上線 ) >/dev/null 2>&1
check "pending answer: an action waiting on it (--wait ask:ID): met (answered, the answer as note), woken" '[ "$(grep "	met	" "$TD/$e.tsv" | cut -f5,6 | tail -n 1)" = "$(printf "上線\t3|answered")" ] && grep -qF " t6 [#my-repo #$e] 等的事到了：ask q9 answered（上線） → 行動 #3：等回答" "$FHC/log"'
n0=$(wc -l < "$TD/$e.tsv"); n1=$(wc -l < "$TD/events.tsv")
b1=$(ev "$KIT" event ci 123abc ok --json 2>/dev/null); r1=$?; ev "$KIT" event ci zzzzzzz ok >/dev/null 2>&1; r2=$?; ev "$KIT" event time 1700000000 ok >/dev/null 2>&1; r3=$?
ev "$KIT" event ci abcdef1 OK >/dev/null 2>&1; r4=$?; ev "$KIT" event ci abcdef1 >/dev/null 2>&1; r5=$?; ev "$KIT" event pr 012 ok >/dev/null 2>&1; r6=$?
ev "$KIT" event ask .x answered >/dev/null 2>&1; r7=$?; ev "$KIT" event ci abcdef1 ok extra >/dev/null 2>&1; r8=$?; ev "$KIT" event ci abcdef1 ok --note "$(printf "%0301d" 0)" >/dev/null 2>&1; r9=$?
b2=$(tk act "$e" x --wait ci --json 2>/dev/null); s1=$?; tk act "$e" x --wait foo:1 >/dev/null 2>&1; s2=$?; tk act "$e" x --wait time:25:00 >/dev/null 2>&1; s3=$?
tk act "$e" x --wait time:10:00 --eta 3 >/dev/null 2>&1; s4=$?; tk act "$e" x --eta 3 >/dev/null 2>&1; s5=$?; tk act "$e" x --wait pr:1 --eta 0 >/dev/null 2>&1; s6=$?
tk act "$e" 1 done --proof 測過#1 --wait pr:1 >/dev/null 2>&1; s7=$?; tk act "$e" 9 --wait pr:1 >/dev/null 2>&1; s8=$?; tk act "$e" x --wait "ask:a b" >/dev/null 2>&1; s9=$?
check "event, --wait: a short or not-hex sha, kind time or unknown, a result not lowercase, missing or extra words, pr 012, ask .x, a long note; --wait no key, foo:, 25:00, time with --eta, --eta alone or 0, with done, on one not there: refused, nothing written" 'printf "%s" "$b1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && printf "%s" "$b2" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && [ $r1 -ne 0 ] && [ $r2 -ne 0 ] && [ $r3 -ne 0 ] && [ $r4 -ne 0 ] && [ $r5 -ne 0 ] && [ $r6 -ne 0 ] && [ $r7 -ne 0 ] && [ $r8 -ne 0 ] && [ $r9 -ne 0 ] && [ $s1 -ne 0 ] && [ $s2 -ne 0 ] && [ $s3 -ne 0 ] && [ $s4 -ne 0 ] && [ $s5 -ne 0 ] && [ $s6 -ne 0 ] && [ $s7 -ne 0 ] && [ $s8 -ne 0 ] && [ $s9 -ne 0 ] && [ "$(wc -l < "$TD/$e.tsv")" = "$n0" ] && [ "$(wc -l < "$TD/events.tsv")" = "$n1" ]'
w6 "$KIT" task act "$e" "定時" --wait time:23:59 >/dev/null 2>&1; t=$(tail -n 1 "$TD/$e.tsv"); now=$(date +%s)
check "task act --wait time:HH:MM: the next one (today or tomorrow) in unix seconds, its eta the time itself" 'k=$(printf "%s" "$t" | cut -f5); k=${k#time:}; [ "$k" -gt "$now" ] && [ "$k" -le $((now + 86400)) ] && [ "$(printf "%s" "$t" | cut -f6)" = "6|$k" ]'
: > "$F2/log"; o1=$(fk "$KIT" event pr 4242 merged --json 2>/dev/null); r1=$?
check "far event: run on the tasks= machine over hc exec, kept there (events.tsv), nothing here" '[ $r1 -eq 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d==dict(kind=\"pr\",key=\"4242\",result=\"merged\",matched=[],posted=None,opened=False), d" && grep -q "^exec --on store .* -- kit event pr 4242 merged --json$" "$F2/log" && [ "$(tail -n 1 "$TD/events.tsv" | cut -f2-4)" = "$(printf "pr\t4242\tmerged")" ] && [ ! -e "$FAR/notes/tasks/events.tsv" ]'
check "help: kit event, task act --wait" 'kit help 2>&1 | grep -q "^  kit event ci|scratch|pr|deploy|review|ask|on " && kit help 2>&1 | grep -q "^  kit task act <編號> <行動編號> --wait "'
# kit event, none waiting (kit 0.31.1): a notice on the card it is about (--task, "Task: N" in the note, the commit's Task:
# trailer in this folder's repo, the newest card that once waited for it), else a sentence in --channel's channel, else only kept
g=$(tk new "事件沒人等" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); n0=$(wc -l < "$TD/$e.tsv")
o1=$(ev "$KIT" event ci 34f3ac7 fail --note "又紅了" --json 2>/dev/null)          # action 1 of $e: met already
o2=$(ev "$KIT" event pr 77 ok --task "$g" --json 2>/dev/null); o3=$(ev "$KIT" event pr 78 merged --note "合併了 Task: $g" 2>&1)
TR="$T/trailer"; git init -q "$TR"; git -C "$TR" -c user.name=t -c user.email=t@t commit -q --allow-empty -m "$(printf 'fix\n\nTask: %s' "$g")"
o4=$( cd "$TR" && AGENTKIT_CONFIG="$TK/conf" "$KIT" event review "$(git -C "$TR" rev-parse HEAD)" ok --json 2>/dev/null)
o5=$(ev "$KIT" event pr 79 closed --channel web --json 2>/dev/null); c5=$(ls "$TD" | sed -n 's/^\([0-9]*\)\.tsv$/\1/p' | sort -n | tail -n 1)
o6=$(ev "$KIT" event pr 80 ok --task 99999 2>&1); o7=$(ev "$KIT" event pr 80 ok --json 2>/dev/null)
check "event none waiting: posted on the card it is about (--task, Task: N in the note, the commit's trailer, a card that once waited for it; who took it woken, #257), else --channel (kit office say), else null" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"matched\"]==[] and d[\"posted\"]==\"card:$e\", d" && [ "$(tail -n 2 "$TD/$e.tsv" | cut -f2,5)" = "$(printf "notice\t事件：ci 34f3ac7 紅（又紅了）— 沒有行動在等\nnotice\t叫醒 ci6：ci 34f3ac7 紅 沒有行動在等")" ] && [ "$(wc -l < "$TD/$e.tsv")" = $((n0 + 2)) ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"posted\"]==\"card:$g\", d" && [ "$o3" = "$(printf "記下事件：pr 78 merged\n  沒有行動在等：記在任務 #%s" "$g")" ] && printf "%s" "$o4" | mj /dev/stdin "assert d[\"posted\"]==\"card:$g\", d" && [ "$(grep -c "	notice	" "$TD/$g.tsv")" = 3 ] && grep -q "	notice			事件：pr 77 綠 — 沒有行動在等	$" "$TD/$g.tsv" && printf "%s" "$o5" | mj /dev/stdin "assert d[\"posted\"]==\"channel:web\", d" && [ "$(head -n 1 "$TD/$c5.tsv" | cut -f2,6)" = "$(printf "new\tweb")" ] && grep -q "	reply			事件：pr 79 closed — 沒有行動在等	$" "$TD/$c5.tsv" && [ "$o6" = "$(printf "記下事件：pr 80 綠\nkit: 沒有任務 #99999，改找別的\n  沒有行動在等，也找不到相關的任務：只記下來")" ] && printf "%s" "$o7" | mj /dev/stdin "assert d[\"posted\"] is None, d"'
# a fail no one waits for, no card, --channel (kit 0.31.6): a new card there taken by the supervisor (office.conf boss=), the note
# its first line, an action for it; the same key again (fail, ok): that card, not a new one
: > "$FHC/log"; o1=$(PATH="$FHC:$PATH" ev "$KIT" event ci 9a9a9a9 fail --note "build 段壞了" --channel web --json 2>/dev/null); c=$(ls "$TD" | sed -n 's/^\([0-9]*\)\.tsv$/\1/p' | sort -n | tail -n 1); a=$(ls "$TD" | wc -l)
o2=$(ev "$KIT" event ci 9a9a9a9ff fail --channel web --json 2>/dev/null); o3=$(ev "$KIT" event ci 9a9a9a9 ok --channel web --json 2>/dev/null)
out=$(tk show "$c" --json 2>/dev/null)
check "event fail none waiting, no card, --channel: a card taken by the supervisor, its act, sent to its tab; the same key (fail, ok): posted on it (fail again: the supervisor woken, #257; ok: closed, #258)" 'grep -qF " t3 [#web #$c] 沒人在等的紅：CI 紅：9a9a9a9 build 段壞了。看誰該修、派下去（kit task act $c" "$FHC/log" && printf "%s" "$o1" | mj /dev/stdin "assert d[\"posted\"]==\"card:$c\" and d[\"opened\"] is True, d" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"posted\"]==\"card:$c\" and d[\"opened\"] is False, d" && printf "%s" "$o3" | mj /dev/stdin "assert d[\"posted\"]==\"card:$c\" and d[\"opened\"] is False, d" && [ "$(ls "$TD" | wc -l)" = "$a" ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"title\"]==\"CI 紅：9a9a9a9 build 段壞了\" and d[\"channel\"]==\"web\" and d[\"agents\"]==[\"boss\"] and [(a[\"text\"], a[\"agent\"]) for a in d[\"acts\"]]==[(\"看誰該修、派下去（CI 紅沒人在等）\", \"boss\")] and [e[\"text\"] for e in d[\"thread\"] if e[\"kind\"]==\"reply\"]==[\"build 段壞了\"] and [e[\"text\"] for e in d[\"thread\"] if e[\"kind\"]==\"notice\"]==[\"事件：ci 9a9a9a9 紅 — 沒有行動在等\", \"叫醒 boss：ci 9a9a9a9 紅 沒有行動在等\", \"事件：ci 9a9a9a9 綠 — 沒有行動在等\"] and d[\"state\"]==\"done\" and d[\"proof\"].startswith(\"CI 9a9a9a9 綠 \"), d"'
# ci progress (queued, running, merged): kept on the wait, not met, no one woken; on:<name> (kit 0.31.2, kit api 1.40)
h=$(tk new "進度" --channel my-repo --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); w6 "$KIT" task take "$h" >/dev/null 2>&1
w6 "$KIT" task act "$h" "CI 綠了就合併" --wait ci:7777AAA0 >/dev/null 2>&1; w6 "$KIT" task act "$h" "升級完就驗" --wait on:core-upgrade >/dev/null 2>&1
n0=$(wc -l < "$TD/$h.tsv")
: > "$FHC/log"; o1=$(PATH="$FHC:$PATH" ev "$KIT" event ci 7777aaa0ff queued --note "排第 2，約 03:40" --json 2>/dev/null); o2=$(PATH="$FHC:$PATH" ev "$KIT" event ci 7777aaa running --note "跑到 task 段" 2>&1)
o3=$(ev "$KIT" event ci 8888bbb merged --note "Task: $h" --json 2>/dev/null); o4=$(ev "$KIT" event ci 8888bbb queued 2>&1)
out=$(tk show "$h" --json 2>/dev/null); o5=$(tk show "$h" 2>&1)
check "event ci queued|running|merged: progress on the wait it matches (a prog line; not met, no notice, no one woken); show: the newest after the wait, not in the thread; none waiting: only events.tsv, posted null" 'printf "%s" "$o1" | mj /dev/stdin "assert d==dict(kind=\"ci\",key=\"7777aaa0ff\",result=\"queued\",matched=[dict(id=$h,k=1,agent=\"ci6\",tab=\"t6\",sent=False)],posted=None,opened=False), d" && [ "$o2" = "$(printf "記下事件：ci 7777aaa running\n  任務 #%s 行動 #1（ci6）：CI 綠了就合併（記下進度）" "$h")" ] && [ ! -s "$FHC/log" ] && [ "$(grep "	prog	" "$TD/$h.tsv" | cut -f2,5,6)" = "$(printf "prog\t排第 2，約 03:40\t1|queued\nprog\t跑到 task 段\t1|running")" ] && [ "$(wc -l < "$TD/$h.tsv")" = $((n0 + 2)) ] && printf "%s" "$o3" | mj /dev/stdin "assert d[\"matched\"]==[] and d[\"posted\"] is None, d" && [ "$o4" = "$(printf "記下事件：ci 8888bbb queued\n  沒有行動在等：只記下來")" ] && [ "$(tail -n 1 "$TD/events.tsv" | cut -f2-4)" = "$(printf "ci\t8888bbb\tqueued")" ] && printf "%s" "$out" | mj /dev/stdin "a=d[\"acts\"]; w=a[0][\"wait\"]; p=w[\"progress\"]; assert w[\"met\"] is None and list(p)==[\"at\",\"result\",\"note\"] and p[\"result\"]==\"running\" and p[\"note\"]==\"跑到 task 段\" and p[\"at\"]>=w[\"since\"] and a[1][\"wait\"][\"progress\"] is None and \"prog\" not in [e[\"kind\"] for e in d[\"thread\"]], d" && echo "$o5" | grep -qx "行動 #1：CI 綠了就合併（ci6，等 ci:7777aaa0（跑到 task 段；剛剛））"'
x=$(( $(ls "$TD" | sed -n 's/^\([0-9]*\)\.tsv$/\1/p' | sort -n | tail -n 1) + 1 )); p=$(( $(date +%s) - 3600 )); q=$((p + 600)); r=$(( $(date +%s) - 60 ))
printf '%s\tnew\t\t\t進度逾時\tweb\n%s\ttake\tci6\tt6\t\t\n%s\tact\tci6\tt6\t等 CI 一\t|\n%s\twait\tci6\tt6\tci:abcdef0\t1|%s\n%s\tact\tci6\tt6\t等 CI 二\t|\n%s\twait\tci6\tt6\tci:abcdef9\t2|%s\n%s\tprog\t\t\t\t1|running\n%s\tprog\t\t\t\t2|queued\n' $p $p $p $p $q $p $p $q $r $r > "$TD/$x.tsv"
out=$(ev "$KIT" office patrol --json 2>/dev/null); o2=$(w6 "$KIT" task stopcheck 2>&1)
check "patrol: running or queued starts the eta window again (not overdue yet, #188: queued behind other runs is not late); stopcheck the same" 'printf "%s" "$out" | mj /dev/stdin "o=[s for s in d[\"stuck\"] if s[\"why\"]==\"overdue\" and s[\"id\"]==$x]; assert o==[], d" && ! printf "%s\n" "$o2" | grep -q "任務 #$x 還有："'
# kit 0.32.6: patrol: an action given to a name no agent answers (unreachable) or to a tab only running its shell (no_agent): listed,
# --nudge: to the supervisor; a reply from the one asked meets its ask:<it> wait on that card (answered, woken) (own config: no other card nudged)
FHG="$TK/fakehcg"; mkdir -p "$FHG" "$TK/cg/tabs/t3"; printf 'agent\tboss\n' > "$TK/cg/tabs/t3/tab.tsv"
printf '#!/bin/sh\ncase "$1 $2" in "get ghost-x") exit 3;; "get far-y") exit 5;; "get t55") echo "{\\"foreground\\":{\\"name\\":\\"zsh\\"}}"; exit 0;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$FHG" > "$FHG/hc"; chmod +x "$FHG/hc"; : > "$FHG/log"
kg() { ( cd "$W" && PATH="$FHG:$PATH" AGENTKIT_CONFIG="$TK/cg" "$@" ); }
ug=$(kg "$KIT" task new "叫不醒" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); kg "$KIT" task act "$ug" "給幽靈" --agent ghost-x >/dev/null 2>&1; printf '%s\tact\t\t\t給 shell 格\t|t55\n' "$(date +%s)" >> "$TK/cg/notes/tasks/$ug.tsv";   # (act --agent t55 is refused now, #185: an older card's)
 kg "$KIT" task act "$ug" "給連不上的" --agent far-y >/dev/null 2>&1
printf 'ghost-x\t%s\nt55\t%s\n' $(( $(date +%s) - 700 )) $(( $(date +%s) - 700 )) > "$TK/cg/notes/tasks/.notlive"   # (#249: not live for 10 minutes already)
kg "$KIT" pending add --no-task t --keep --id q249 "要你同意：x" >/dev/null 2>&1; kg "$KIT" task act "$ug" "等站長" --agent ghost-q --wait ask:q249 >/dev/null 2>&1
uo=$(kg "$KIT" office patrol --json 2>/dev/null); kg "$KIT" office patrol --nudge >/dev/null 2>&1
sed -i.bak '/^t55	/d' "$TK/cg/notes/tasks/.notlive"; u2=$(kg "$KIT" office patrol --json 2>/dev/null)
printf 'ghost-x\t%s\nt55\t%s\n' $(( $(date +%s) - 700 )) $(( $(date +%s) - 700 )) > "$TK/cg/notes/tasks/.notlive"   # (back as it was, for kit.ps1 below)
check "patrol (#249): a tab not live only since this patrol (it may be restarting): not listed yet; one waiting for jay's question (ask:<id>): not one to wake" 'printf "%s" "$u2" | mj /dev/stdin "w=sorted(s[\"why\"] for s in d[\"stuck\"] if s[\"id\"]==$ug); assert w==[\"unreachable\"], w" && printf "%s" "$uo" | mj /dev/stdin "assert not [s for s in d[\"stuck\"] if \"等站長\" in s[\"text\"]]"'
check "patrol: an action given to a name hc doesn't know (not_found): unreachable; hc can't tell (exit 5): not listed; to a tab only running its shell: no_agent; --nudge: to the supervisor" 'printf "%s" "$uo" | mj /dev/stdin "w=sorted((s[\"why\"],s[\"text\"]) for s in d[\"stuck\"]); assert w==[(\"no_agent\",\"給 shell 格\"),(\"unreachable\",\"給幽靈\")], w" && grep -qE " t3 \[#([a-z0-9-]+ #)?$ug\] 巡邏：行動 #1 派給的 ghost-x 叫不醒" "$FHG/log" && grep -qE " t3 \[#([a-z0-9-]+ #)?$ug\] 巡邏：行動 #2 派給的 t55 叫不醒" "$FHG/log"'
vg=$(kg "$KIT" task new "問 t56" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); ( cd "$W" && PATH="$FHG:$PATH" KIT_TAB=t6 AGENTKIT_CONFIG="$TK/cg" "$KIT" task act "$vg" "等 t56 回" --wait ask:t56 ) >/dev/null 2>&1
: > "$FHG/log"; ( cd "$W" && PATH="$FHG:$PATH" KIT_TAB=t56 AGENTKIT_CONFIG="$TK/cg" "$KIT" task say "$vg" --kind reply --answers 1 "可以，照做" ) >/dev/null 2>&1; vo=$(kg "$KIT" task show "$vg" --json 2>/dev/null)
check "task say --kind reply --answers K from the one an action asks (ask:<its tab>): that wait met (answered, its words), the action woken" 'printf "%s" "$vo" | mj /dev/stdin "m=d[\"acts\"][0][\"wait\"][\"met\"]; assert m[\"result\"]==\"answered\" and m[\"note\"]==\"可以，照做\", m" && grep -qF "等的事到了：ask t56" "$FHG/log"'
if [ -n "${PWSH:-}" ]; then
    kgp() { ( cd "$W" && PATH="$FHG:$PATH" AGENTKIT_CONFIG="$TK/cg" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" "$@" ); }
    up=$(kgp office patrol --json 2>/dev/null)
    check "kit.ps1 patrol: unreachable, no_agent the same" 'printf "%s" "$up" | mj /dev/stdin "w=sorted(s[\"why\"] for s in d[\"stuck\"] if s[\"id\"]==$ug); assert w==[\"no_agent\",\"unreachable\"], w"'
fi
o1=$(w6 "$KIT" task act "$h" "部署完再測" --wait on:deploy-web --eta 5 2>&1); wl=$(grep "	wait	" "$TD/$h.tsv" | tail -n 2 | awk -F'\t' '{ split($6, a, "|"); print $5 " " a[1] ":" (a[2] == "" ? "none" : a[2] - $1) }')
: > "$FHC/log"; o2=$(PATH="$FHC:$PATH" ev "$KIT" event on core-upgrade done --note "升好了" --json 2>/dev/null); o3=$(ev "$KIT" event on core done --json 2>/dev/null); o4=$(ev "$KIT" event on deploy done --json 2>/dev/null)
n0=$(wc -l < "$TD/$h.tsv"); n1=$(wc -l < "$TD/events.tsv")
ev "$KIT" event on Core done >/dev/null 2>&1; r1=$?; ev "$KIT" event on a_b done >/dev/null 2>&1; r2=$?; ev "$KIT" event on "$(printf "%041d" 0)" done >/dev/null 2>&1; r3=$?
w6 "$KIT" task act "$h" x --wait on: >/dev/null 2>&1; r4=$?; w6 "$KIT" task act "$h" x --wait on:a.b >/dev/null 2>&1; r5=$?
check "--wait on:<name>: no eta by default (--eta given: kept); kit event on <name>: the whole name meets it (met, woken); a part of it does not; bad names refused" '[ "$o1" = "任務 #$h 記下行動 #3：部署完再測（等 on:deploy-web，預計 5 分鐘內）" ] && [ "$wl" = "$(printf "on:core-upgrade 2:none\non:deploy-web 3:300")" ] && printf "%s" "$o2" | mj /dev/stdin "assert d==dict(kind=\"on\",key=\"core-upgrade\",result=\"done\",matched=[dict(id=$h,k=2,agent=\"ci6\",tab=\"t6\",sent=True)],posted=None,opened=False), d" && grep -qF " t6 [#my-repo #$h] 等的事到了：on core-upgrade done（升好了） → 行動 #2：升級完就驗" "$FHC/log" && printf "%s" "$o3" | mj /dev/stdin "assert d[\"matched\"]==[] and d[\"posted\"] is None, d" && printf "%s" "$o4" | mj /dev/stdin "assert d[\"matched\"]==[] and d[\"posted\"] is None, d" && [ $r1 -ne 0 ] && [ $r2 -ne 0 ] && [ $r3 -ne 0 ] && [ $r4 -ne 0 ] && [ $r5 -ne 0 ] && [ "$(wc -l < "$TD/$h.tsv")" = "$n0" ] && [ "$(wc -l < "$TD/events.tsv")" = "$n1" ]'
if [ -n "$PWSH" ]; then
    f=$(tk new "PS 等事件" --channel my-repo --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); w6 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task take "$f" >/dev/null 2>&1
    a1=$(w6 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task act "$f" "CI 綠了就合併" --wait ci:5555AAA0 2>&1); w6 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task act "$f" "等 qa 看完" >/dev/null 2>&1
    w6 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task act "$f" "等審查" >/dev/null 2>&1; a2=$(w6 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task act "$f" 3 --wait review:bbbbbbb --eta 30 --json 2>/dev/null)
    a3=$(w6 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task stopcheck 2>&1); b3=$(w6 "$KIT" task stopcheck 2>&1)
    : > "$FHC/log"; a4=$(PATH="$FHC:$PATH" ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" event ci 5555aaa0ff ok --note 綠 --json 2>/dev/null)
    a5=$(ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task show "$f" --json 2>/dev/null); b5=$(tk show "$f" --json 2>/dev/null); a6=$(ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task show "$f" 2>&1); b6=$(tk show "$f" 2>&1)
    check "kit.ps1 task act --wait, stopcheck, event: the same lines, output, wake" '[ "$a1" = "任務 #$f 記下行動 #1：CI 綠了就合併（等 ci:5555aaa0，預計 40 分鐘內）" ] && printf "%s" "$a2" | mj /dev/stdin "assert d=={\"id\":$f,\"k\":3}" && same "$a3" "$b3" && printf "%s\n" "$a3" | grep -qx "任務 #$f 還有：行動 #2 等 qa 看完（要等什麼就用 kit task act $f 2 --wait 種類:鍵 記下來，到了會叫醒你）" && ! printf "%s\n" "$a3" | grep -q "任務 #$f 還有：行動 #3 " && printf "%s" "$a4" | mj /dev/stdin "assert d==dict(kind=\"ci\",key=\"5555aaa0ff\",result=\"ok\",matched=[dict(id=$f,k=1,agent=\"ci6\",tab=\"t6\",sent=True)],posted=None,opened=False), d" && grep -qF " t6 [#my-repo #$f] 等的事到了：ci 5555aaa 綠（綠） → 行動 #1：CI 綠了就合併" "$FHC/log" && same "$a5" "$b5" && same "$a6" "$b6" && [ "$(grep -E "	(wait|met)	" "$TD/$f.tsv" | cut -f2,5)" = "$(printf "wait\tci:5555aaa0\nwait\treview:bbbbbbb\nmet\t綠")" ]'
    : > "$FHC/log"; a7=$(PATH="$FHC:$PATH" ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" event ci 7777aaa0 running --note "PS 在跑" --json 2>/dev/null)
    a8=$(ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task show "$h" --json 2>/dev/null); b8=$(tk show "$h" --json 2>/dev/null); a9=$(ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task show "$h" 2>&1); b9=$(tk show "$h" 2>&1)
    check "kit.ps1 event ci running: progress kept the same way (matched, nobody woken); task show (text, --json) the same" 'printf "%s" "$a7" | mj /dev/stdin "assert d==dict(kind=\"ci\",key=\"7777aaa0\",result=\"running\",matched=[dict(id=$h,k=1,agent=\"ci6\",tab=\"t6\",sent=False)],posted=None,opened=False), d" && [ ! -s "$FHC/log" ] && same "$a8" "$b8" && same "$a9" "$b9" && printf "%s\n" "$a9" | grep -qx "行動 #1：CI 綠了就合併（ci6，等 ci:7777aaa0（PS 在跑；剛剛））"'
    for c in "office patrol" "office patrol --json" "event on a_b done" "event ci 9999ccc queued" "task show $x" "event ci 12 ok --json" "event pr 012 ok" "event pr 80 ok" "event pr 81 ok --task $e" "event pr 82 ok --task x" "task act $e x --wait time:25:00 --json" "task act $e x --eta 3"; do
        # shellcheck disable=SC2086
        a=$(ev "$KIT" $c 2>&1 | grep -v "叫醒 \|kit: 沒送到"; echo "rc=${PIPESTATUS[0]}"); b=$(ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" $c 2>&1 | grep -v "叫醒 \|kit: 沒送到"; echo "rc=${PIPESTATUS[0]}")   # (who took the card is woken once in 2 hours, #257: the second run not)
        [ "$a" = "$b" ] || { echo "kit.ps1 $c differs (< kit, > kit.ps1):"; diff <(printf '%s\n' "$a") <(printf '%s\n' "$b") | head -20; } >&2
        check "kit.ps1 $c: the same as kit" 'same "$a" "$b"'
    done
fi
# ---------- what you say on a card goes to the one who took it (else the supervisor), the card waits for its answer; a tab on another machine answers with --on (kit 0.31.9, kit api 1.45) ----------
u=$(tk new "問問看" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); : > "$FHC/log"
o1=$(PATH="$FHC:$PATH" tk say "$u" "誰在看？" 2>&1); HC_TERMINAL_ID=t7 tk take "$u" >/dev/null 2>&1
out=$(PATH="$FHC:$PATH" tk say "$u" "這個?" --json 2>/dev/null); o2=$(tk show "$u" --json 2>/dev/null)
check "task say from you: to the one who took it (none: the supervisor), 站長問 and how to answer, asked; the card: asking (the oldest not answered), your lines answered false" '[ "$o1" = "記在任務 #$u 了，送給 boss 了，等 boss 回" ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":$u,\"kind\":\"reply\",\"sent\":True,\"to\":[\"t7\"],\"asked\":\"dev\",\"auto_act\":None}, d" && grep -qxE "send --json --queue --key task:$u:[0-9]+:2 t3 \[#mine #$u\] 站長問：誰在看？（回：kit task say $u --kind reply '"'"'…'"'"'）" "$FHC/log" && grep -qF " t7 [#mine #$u] 站長問：這個?（回：kit task say $u --kind reply" "$FHC/log" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"asking\"][\"to\"]==\"boss\" and d[\"asking\"][\"at\"]>1e12 and [(t[\"text\"],t.get(\"answered\")) for t in d[\"thread\"] if t[\"kind\"]==\"reply\"]==[(\"誰在看？\",False),(\"這個?\",False)], d" && [ "$(tail -n 1 "$TD/$u.tsv" | cut -f2-6)" = "$(printf "reply\t\t\t這個?\tdev")" ]'
HC_TERMINAL_ID=t7 tk say "$u" "巡邏：不算" >/dev/null 2>&1; o1=$(tk show "$u" --json 2>/dev/null)
HC_TERMINAL_ID=t7 tk say "$u" --kind reply "在看了" >/dev/null 2>&1; o2=$(tk show "$u" --json 2>/dev/null); o3=$(tk list --json 2>/dev/null)
check "task: a word from an agent answers your lines before it (a patrol line not): asking null, answered true" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"asking\"] is not None" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"asking\"] is None and [t.get(\"answered\") for t in d[\"thread\"] if t[\"text\"] in (\"誰在看？\",\"這個?\")]==[True,True] and all(\"answered\" not in t for t in d[\"thread\"] if t[\"agent\"])" && printf "%s" "$o3" | mj /dev/stdin "assert [t[\"asking\"] for t in d[\"tasks\"] if t[\"id\"]==$u]==[None]"'
printf 'machine=far1\n' > "$FAR/office.conf"; printf 'agent\tdev5\n' > "$FAR/tabs/t5/tab.tsv"; : > "$F2/log"; : > "$FHC/log"
out=$(fk "$KIT" task say "$u" --on store --kind reply "遠端回的" --json 2>/dev/null); rc=$?; e1=$(fk "$KIT" task say "$u" --on bad/x y 2>&1); r1=$?
printf 'machine=store\n' >> "$TK/conf/office.conf"
o2=$( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task meet "$u" --with far1/t5 "遠端看一下" 2>&1)
PATH="$FHC:$PATH" tk say "$u" --to far1/t5 "你那邊呢" >/dev/null 2>&1; o4=$(PATH="$FHC:$PATH" tk say "$u" --on store "這台就是" 2>&1)
grep -vx "machine=store" "$TK/conf/office.conf" > "$TK/x"; mv "$TK/x" "$TK/conf/office.conf"
check "task --on M: no tasks= here: run on M (hc exec) as <machine>/<tab>; a bad name: usage; to a tab on another machine, a meeting and your question say --on <this machine> in how to answer; --on this machine itself: here" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"id\"]==$u" && grep -q "^exec --on store --timeout 60 --env KIT_TASKS_HERE=1 --env KIT_TAB=far1/t5 --env KIT_AGENT=dev5 .*-- kit task say $u --kind reply 遠端回的 --json$" "$F2/log" && [ "$(grep -c "^exec" "$F2/log")" = 1 ] && grep -q "	reply	dev5	far1/t5	遠端回的	$" "$TD/$u.tsv" && [ $r1 -ne 0 ] && echo "$e1" | grep -q -- "--on 只能是" && grep -qF " far1/t5 [#mine #$u] 開會：遠端看一下。請用 kit task say $u --on store --kind reply 回你的看法" "$FHC/log" && grep -qF " far1/t5 [#mine #$u] 站長問：你那邊呢（回：kit task say $u --on store --kind reply '"'"'…'"'"'）" "$FHC/log" && [ "$o4" = "記在任務 #$u 了，送給 dev 了，等 dev 回" ]'
if [ -n "$PWSH" ]; then
    a=$(tk show "$u" --json 2>/dev/null); b=$(tp show "$u" --json 2>/dev/null); a2=$(tk list --json 2>/dev/null); b2=$(tp list --json 2>/dev/null)
    : > "$FHC/log"; : > "$F2/log"; o1=$(PATH="$FHC:$PATH" tp say "$u" "PS 問的" --json 2>/dev/null); o2=$(tp say "$u" "PS 沒送到" 2>/dev/null)
    o3=$(fk "${PK[@]}" task say "$u" --on store --kind reply "PS 遠端回的" 2>/dev/null)
    check "kit.ps1 task: the same asking, answered; your question sent the same way; --on M" '[ -n "$a" ] && same "$a" "$b" && same "$a2" "$b2" && printf "%s" "$o1" | mj /dev/stdin "assert d=={\"id\":$u,\"kind\":\"reply\",\"sent\":True,\"to\":[\"t7\"],\"asked\":\"dev\",\"auto_act\":None}, d" && grep -qF " t7 [#mine #$u] 站長問：PS 問的（回：kit task say $u --kind reply '"'"'…'"'"'）" "$FHC/log" && [ "$o2" = "記在任務 #$u 了，沒送到 dev（hc 沒收）" ] && grep -q "^exec --on store .*-- kit task say $u --kind reply PS 遠端回的$" "$F2/log" && grep -q "	reply	dev5	far1/t5	PS 遠端回的	$" "$TD/$u.tsv"'
    : > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -Command "\$PSNativeCommandArgumentPassing='Legacy'; & '$HERE/../windows/kit.ps1' task say $u '說 \"好\" 吧'" ) >/dev/null 2>&1
    check "kit.ps1 with legacy argument passing (PowerShell 5.1 does that): a \" in the words reaches hc whole" 'grep -qF " t7 [#mine #$u] 站長問：說 \"好\" 吧（回：" "$FHC/log"'
fi
# ---------- the 3 shas on a card (sent for review, reviewed OK, installed); a meeting's step, options, the one recommended, each member's reply (kit 0.32.0, kit api 1.46) ----------
v=$(tk new "送審看看" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
git -C "$W" -c user.name=t -c user.email=t@t commit -q --allow-empty -m x; h=$(git -C "$W" rev-parse HEAD)
ht=$(git -C "$W" rev-parse "HEAD^{tree}"); hn=$(hostname -s 2>/dev/null || uname -n)
o1=$(tk set "$v" sent 2>&1); r1=$?; o2=$(tk show "$v" --json 2>/dev/null)
tk set "$v" reviewed "${h:0:7}" >/dev/null 2>&1; o3=$(tk show "$v" --json 2>/dev/null); tk set "$v" live 0123abc >/dev/null 2>&1; o4=$(tk show "$v" 2>/dev/null)
o5=$(tk set "$v" live xyz 2>&1); r5=$?; o6=$(tk list --json 2>/dev/null); o7=$(tk set "$v" sent --machine m1 2>&1); r7=$?
check "task set sent|reviewed|live: none given: git HEAD here, a short one made whole, each with its tree; live: this machine's; ok when sent and reviewed agree; a bad sha, --machine not on live: usage" '[ $r1 -eq 0 ] && [ "$o1" = "任務 #$v 的 sent 改成：$h" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"shas\"]=={\"sent\":\"$h\",\"sent_tree\":\"$ht\",\"sent_kind\":\"git\",\"sent_how\":\"reported\",\"reviewed\":None,\"reviewed_tree\":None,\"reviewed_kind\":None,\"reviewed_how\":None,\"live\":[],\"ok\":False,\"same\":False}, d" && printf "%s" "$o3" | mj /dev/stdin "assert d[\"shas\"][\"reviewed\"]==\"$h\" and d[\"shas\"][\"reviewed_tree\"]==\"$ht\" and d[\"shas\"][\"ok\"] is True and d[\"shas\"][\"same\"] is False" && printf "%s\n" "$o4" | grep -qxF "送審：${h:0:7}　審查 OK：${h:0:7}　實際裝的：$hn 0123abc（回報）（送審和審查一樣；$hn 裝的不一樣）" && [ $r5 -ne 0 ] && echo "$o5" | grep -q "sha 只能是" && printf "%s" "$o6" | mj /dev/stdin "assert [t[\"shas\"][\"live\"] for t in d[\"tasks\"] if t[\"id\"]==$v]==[[{\"machine\":\"$hn\",\"kind\":\"git\",\"sha\":\"0123abc\",\"tree\":None,\"from\":None,\"how\":\"reported\",\"same\":False}]]" && [ $r7 -ne 0 ] && echo "$o7" | grep -q "只給 live"'
git -C "$W" -c user.name=t -c user.email=t@t commit -q --allow-empty -m patched; p=$(git -C "$W" rev-parse HEAD)
o1=$(tk set "$v" live "$p" --machine win 2>&1); tk set "$v" live --read "$W" >/dev/null 2>&1; o2=$(tk show "$v" --json 2>/dev/null); o3=$(tk show "$v" 2>/dev/null)
tk set "$v" live 0123abc --machine mac >/dev/null 2>&1; o4=$(tk show "$v" --json 2>/dev/null); o5=$(tk show "$v" 2>/dev/null)
u=$(tk new "舊的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); printf '%s\tset\t\t\t%s\tlive\n' "$(date +%s)" "$h" >> "$TD/$u.tsv"; o6=$(tk show "$u" --json 2>/dev/null)
check "live each machine its own; --read: kit reads the repo (how read); same by tree (another commit, the same tree: same), only the read ones count (a reported one not the same: named, shas.same still true); an old live line: machine null, reported" '[ "$o1" = "任務 #$v 的 live（win）改成：$p" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"shas\"][\"live\"]==[{\"machine\":\"$hn\",\"kind\":\"git\",\"sha\":\"$p\",\"tree\":\"$ht\",\"from\":None,\"how\":\"read\",\"same\":True},{\"machine\":\"win\",\"kind\":\"git\",\"sha\":\"$p\",\"tree\":\"$ht\",\"from\":None,\"how\":\"reported\",\"same\":True}] and d[\"shas\"][\"same\"] is True, d" && printf "%s\n" "$o3" | grep -qxF "送審：${h:0:7}　審查 OK：${h:0:7}　實際裝的：$hn ${p:0:7}、win ${p:0:7}（回報）（三個一樣）" && printf "%s" "$o4" | mj /dev/stdin "assert [(x[\"machine\"], x[\"same\"]) for x in d[\"shas\"][\"live\"]]==[(\"$hn\",True),(\"win\",True),(\"mac\",False)] and d[\"shas\"][\"same\"] is True, d" && printf "%s\n" "$o5" | grep -qF "（送審和審查一樣；mac 裝的不一樣）" && printf "%s" "$o6" | mj /dev/stdin "assert d[\"shas\"][\"live\"]==[{\"machine\":None,\"kind\":\"git\",\"sha\":\"$h\",\"tree\":None,\"from\":None,\"how\":\"reported\",\"same\":False}], d"'
printf 'x\n' > "$W/a.txt"; git -C "$W" add a.txt; git -C "$W" -c user.name=t -c user.email=t@t commit -q -m main; q=$(git -C "$W" rev-parse HEAD); qt=$(git -C "$W" rev-parse "HEAD^{tree}")
y=$(tk new "squash" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk set "$y" sent "$h" >/dev/null 2>&1; tk set "$y" reviewed "$h" >/dev/null 2>&1
tk set "$y" live "$q" --from "$h" --machine main >/dev/null 2>&1; tk set "$y" live "$q" --machine other >/dev/null 2>&1; o1=$(tk show "$y" --json 2>/dev/null); o2=$(tk set "$y" sent "$q" --from "$h" 2>&1); r2=$?
check "live --from: squashed into main (another commit, another tree): the PR head it came from compared, same; without --from: its own tree, not the same; --from not on live: usage" 'printf "%s" "$o1" | mj /dev/stdin "assert [(x[\"machine\"],x[\"sha\"],x[\"tree\"],x[\"from\"],x[\"same\"]) for x in d[\"shas\"][\"live\"]]==[(\"main\",\"$q\",\"$qt\",\"$h\",True),(\"other\",\"$q\",\"$qt\",None,False)] and d[\"shas\"][\"ok\"] is True, d" && [ $r2 -ne 0 ] && echo "$o2" | grep -q "只給 live"'
printf 'y\n' > "$W/b.txt"; fh=$( (sha256sum < "$W/a.txt" 2>/dev/null || shasum -a 256 < "$W/a.txt") | cut -c1-8)
z=$(tk new "主機腳本" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk set "$z" sent --file "$W/a.txt" >/dev/null 2>&1; tk set "$z" reviewed --file "$W/a.txt" >/dev/null 2>&1
o1=$(tk set "$z" live --file "$W/a.txt" --machine s1 2>&1); tk set "$z" live --file "$W/b.txt" --machine s2 >/dev/null 2>&1; tk set "$z" live "$h" --machine s3 >/dev/null 2>&1; tk set "$z" live --read "$W/a.txt" --machine s4 >/dev/null 2>&1
o2=$(tk show "$z" --json 2>/dev/null); o3=$(tk show "$z" 2>/dev/null); o4=$(tk set "$z" live --file "$W/nope" 2>&1); r4=$?; o5=$(tk set "$z" live "$h" --file "$W/a.txt" 2>&1); r5=$?
check "set --file, --read a file: a file installed (a host script): sha256 first 8, kind file; same by hash with a reviewed file; another hash: not the same; kinds differ: null; a file not there: not_found; --file and a sha: usage" '[ "$o1" = "任務 #$z 的 live（s1）改成：file:$fh" ] && printf "%s" "$o2" | mj /dev/stdin "s=d[\"shas\"]; assert (s[\"sent\"],s[\"sent_kind\"],s[\"reviewed_kind\"],s[\"ok\"])==(\"$fh\",\"file\",\"file\",True) and [(x[\"machine\"],x[\"kind\"],x[\"tree\"],x[\"same\"]) for x in s[\"live\"]]==[(\"s1\",\"file\",None,True),(\"s2\",\"file\",None,False),(\"s3\",\"git\",\"$ht\",None),(\"s4\",\"file\",None,True)] and s[\"live\"][0][\"sha\"]==\"$fh\" and [x[\"how\"] for x in s[\"live\"]]==[\"reported\",\"reported\",\"reported\",\"read\"] and s[\"same\"] is True, s" && printf "%s\n" "$o3" | grep -qF "實際裝的：s1 ${fh:0:7}（回報）、s2 " && printf "%s\n" "$o3" | grep -qF "；s2 、s3 裝的不一樣）" && [ $r4 -ne 0 ] && echo "$o4" | grep -q "沒有這個檔" && [ $r5 -ne 0 ]'
HC_TERMINAL_ID=t7 tk act "$v" "等審查" --wait review:abcdef12 >/dev/null 2>&1; tk set "$v" live abcdef12 >/dev/null 2>&1
( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" event review abcdef12 ok ) >/dev/null 2>&1; o1=$(tk show "$v" --json 2>/dev/null)
check "task act --wait review:<sha>: the sha sent; kit event review <sha> ok: the sha reviewed (no tree when git here does not know it: the shas compared)" 'printf "%s" "$o1" | mj /dev/stdin "s=d[\"shas\"]; assert (s[\"sent\"],s[\"sent_tree\"],s[\"reviewed\"],s[\"ok\"])==(\"abcdef12\",None,\"abcdef12\",True) and [x[\"same\"] for x in s[\"live\"] if x[\"machine\"]==\"$hn\"]==[True], s"'
HC_TERMINAL_ID=t7 tk meet "$v" --with dev,qa "A 還是 B？" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk say "$v" --kind reply "先 A" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk say "$v" --kind reply "A，改 parser" >/dev/null 2>&1
o1=$(tk meet "$v" --step 2 --option "A：改 parser" --option "B：重寫" --recommend 1 --json 2>/dev/null); r1=$?
o2=$(tk meet "$v" --recommend 3 2>&1); r2=$?; o3=$(tk meet "$v" --step 5 2>&1); r3=$?; o4=$(tk meet "$v" --step 3 "多的字" 2>&1); r4=$?
tk meet "$v" --step 3 >/dev/null 2>&1; o5=$(tk show "$v" --json 2>/dev/null); o6=$(tk show "$v" 2>/dev/null)
tk meet "$v" --close "選 A" >/dev/null 2>&1; o7=$(tk show "$v" --json 2>/dev/null); o8=$(tk meet "$v" --step 4 2>&1); r8=$?
check "task meet --step --option --recommend: on the open meeting; meets: step, members (replied, their last reply), options (recommended), conclusion; a bad one refused" '[ $r1 -eq 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d=={\"id\":$v,\"meet\":1}" && [ $r2 -ne 0 ] && echo "$o2" | grep -q "沒有做法 3" && [ $r3 -ne 0 ] && [ $r4 -ne 0 ] && printf "%s" "$o5" | mj /dev/stdin "m=d[\"meets\"][0]; assert m[\"step\"]==3 and [(x[\"agent\"],x[\"replied\"],x[\"text\"]) for x in m[\"members\"]]==[(\"dev\",True,\"A，改 parser\"),(\"qa\",False,None)] and m[\"members\"][0][\"at\"]>1e12 and m[\"members\"][1][\"at\"] is None and m[\"options\"]==[{\"n\":1,\"text\":\"A：改 parser\",\"recommended\":True},{\"n\":2,\"text\":\"B：重寫\",\"recommended\":False}] and m[\"conclusion\"] is None, m" && printf "%s\n" "$o6" | grep -qxF "  做法 1：A：改 parser（主管建議）" && printf "%s\n" "$o6" | grep -qF "回了 1/2；第 3 步）" && printf "%s" "$o7" | mj /dev/stdin "assert d[\"meets\"][0][\"conclusion\"]==\"選 A\"" && [ $r8 -ne 0 ] && echo "$o8" | grep -q "沒有開著的會議"'
HC_TERMINAL_ID=t7 tk take "$v" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk act "$v" "先做的" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk act "$v" "後面的" --after 2 >/dev/null 2>&1
o1=$(HC_TERMINAL_ID=t7 tk page 2>/dev/null | tr '\037' '|')
check "task page (kit note --page): this tab's actions with their state, done ones too" 'printf "%s\n" "$o1" | grep -q "^$v|1|doing|等審查|" && printf "%s\n" "$o1" | grep -q "^$v|2|doing|先做的|" && printf "%s\n" "$o1" | grep -q "^$v|3|todo|後面的|"'
if [ -n "$PWSH" ]; then
    a=$(tk show "$v" --json 2>/dev/null); b=$(tp show "$v" --json 2>/dev/null); a2=$(tk show "$v" 2>/dev/null); b2=$(tp show "$v" 2>/dev/null)
    tp set "$u" live "$p" --machine ps >/dev/null 2>&1; tp set "$u" sent "$h" >/dev/null 2>&1; tp set "$u" live 0123abc >/dev/null 2>&1; tp set "$u" live "$q" --from "$h" --machine sq >/dev/null 2>&1; tp set "$u" live --file "$W/a.txt" --machine fs >/dev/null 2>&1; tp set "$u" reviewed --file "$W/a.txt" >/dev/null 2>&1; tp set "$u" live --file "$W/a.txt" --machine fs >/dev/null 2>&1; tp set "$u" live --read "$W" --machine pr >/dev/null 2>&1; c2=$(tk show "$u" 2>/dev/null); e2=$(tp show "$u" 2>/dev/null) c=$(tk show "$u" --json 2>/dev/null); e=$(tp show "$u" --json 2>/dev/null)
    check "kit.ps1 task show: the same shas and meeting fields; set live --machine, sent: with the tree, as kit" '[ -n "$a" ] && same "$a" "$b" && same "$a2" "$b2" && same "$c" "$e" && same "$c2" "$e2" && printf "%s" "$c" | mj /dev/stdin "s=d[\"shas\"]; assert s[\"sent_tree\"]==\"$ht\" and [(x[\"machine\"],x[\"kind\"],x[\"sha\"],x[\"tree\"],x[\"from\"],x[\"same\"]) for x in s[\"live\"]]==[(None,\"git\",\"$h\",None,None,None),(\"ps\",\"git\",\"$p\",\"$ht\",None,None),(\"$hn\",\"git\",\"0123abc\",None,None,None),(\"sq\",\"git\",\"$q\",\"$qt\",\"$h\",None),(\"fs\",\"file\",\"$fh\",None,None,True),(\"pr\",\"git\",\"$q\",\"$qt\",None,None)] and s[\"live\"][-1][\"how\"]==\"read\" and s[\"reviewed_kind\"]==\"file\", s"'
fi
# ---------- queued messages: one key a thing (the newest replaces it), one message for the actions an event wakes in one tab, the time it was sent; dropped when done (kit 0.32.1, kit api 1.47) ----------
RH="$TK/rawhc"; mkdir -p "$RH"; printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\nprintf "%%s\\n" "$*" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$RH" > "$RH/hc"; chmod +x "$RH/hc"
m=$(tk new "排隊" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$m" >/dev/null 2>&1
tk act "$m" "合併" --agent dev --wait ci:aaaa1110 >/dev/null 2>&1; tk act "$m" "部署" --agent dev --wait ci:aaaa1110 >/dev/null 2>&1; tk act "$m" "通知" --agent qa --wait ci:aaaa1110 >/dev/null 2>&1
: > "$RH/log"; out=$( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event ci aaaa1110 fail --json 2>/dev/null )
check "event: the actions it wakes in one tab: one message (the key of the event, 6 hours at most), HH:MM in front; each still in matched" 'printf "%s" "$out" | mj /dev/stdin "assert [(x[\"k\"],x[\"tab\"],x[\"sent\"]) for x in d[\"matched\"]]==[(1,\"t7\",True),(2,\"t7\",True),(3,\"t8\",True)], d" && [ "$(grep -c "^send " "$RH/log")" = 2 ] && grep -qxE "send --json --queue --key task:$m:event:ci:aaaa1110 --ttl 21600 t7 [0-2][0-9]:[0-5][0-9] \[#tq #$m\] 等的事到了：ci aaaa111 紅 → 行動 #1：合併；#2：部署" "$RH/log" && grep -qE " t8 [0-2][0-9]:[0-5][0-9] \[#tq #$m\] 等的事到了：ci aaaa111 紅 → 行動 #3：通知$" "$RH/log" && grep -q "	notice		.*	事件：ci aaaa111 紅 → 叫醒 dev（行動 1、2）	dev$" "$TD/$m.tsv"'
: > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task act "$m" 1 done --proof 測過#1 ) >/dev/null 2>&1; o1=$(cat "$RH/log")
: > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task done "$m" "好" --proof 測過#1 --all ) >/dev/null 2>&1; o2=$(cat "$RH/log")
check "act done: its key dropped from the queue of each tab of the card (hc unqueue); card done: its patrol, actions, events" '! printf "%s\n" "$o1" | grep -q ":event:" && printf "%s\n" "$o1" | grep -qx "unqueue t7 --key task:$m:act:1" && printf "%s\n" "$o1" | grep -qx "unqueue t8 --key task:$m:act:1" && printf "%s\n" "$o2" | grep -qx "unqueue t7 --key task:$m:patrol" && printf "%s\n" "$o2" | grep -qx "unqueue t8 --key task:$m:act:3" && printf "%s\n" "$o2" | grep -qx "unqueue t7 --key task:$m:event:ci:aaaa1110"'
w9=$(tk new "兩個等" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$w9" >/dev/null 2>&1
tk act "$w9" "甲" --agent dev --wait ci:dddd4440 >/dev/null 2>&1; tk act "$w9" "乙" --agent dev --wait on:twokeys >/dev/null 2>&1
( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event ci dddd4440 ok; PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event on twokeys done ) >/dev/null 2>&1
: > "$RH/log"; e9=$( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task done "$w9" "好" --proof 測過#1 --all 2>&1 >/dev/null ); o9=$(cat "$RH/log")
check "card done, two waits (two event keys, one a line): each woken key dropped, no awk error (macOS awk: no newline in -v; #51 12/9)" 'printf "%s\n" "$o9" | grep -qx "unqueue t7 --key task:$w9:event:ci:dddd4440" && printf "%s\n" "$o9" | grep -qx "unqueue t7 --key task:$w9:event:on:twokeys" && case $e9 in *awk*) false;; *) true;; esac'
v=$(tk new "等完整 sha" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$v" >/dev/null 2>&1; tk act "$v" "合併" --agent dev --wait ci:cccc333 >/dev/null 2>&1
( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event ci cccc3330ffff fail ) >/dev/null 2>&1
: > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task act "$v" 1 done --proof 測過#1 ) >/dev/null 2>&1; o3=$(cat "$RH/log")
check "act done: the wake of what it waited for, still queued, dropped too (the key as the event had it: the whole sha); one another action not done still waits for: kept (above)" 'printf "%s\n" "$o3" | grep -qx "unqueue t7 --key task:$v:event:ci:cccc3330ffff"'
if [ -n "$PWSH" ]; then
    v=$(tk new "PS 等完整 sha" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$v" >/dev/null 2>&1; tk act "$v" "合併" --agent dev --wait ci:dddd444 >/dev/null 2>&1; tk act "$v" "部署" --agent dev --wait ci:dddd444 >/dev/null 2>&1
    ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event ci dddd4440ffff fail ) >/dev/null 2>&1
    : > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task act "$v" 1 done --proof 測過#1 ) >/dev/null 2>&1; p1=$(cat "$RH/log")
    : > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task act "$v" 2 done --proof 測過#1 ) >/dev/null 2>&1; p2=$(cat "$RH/log")
    check "kit.ps1 act done: the event's wake dropped once no action not done waits for it" '! printf "%s\n" "$p1" | grep -q ":event:" && printf "%s\n" "$p2" | grep -qx "unqueue t7 --key task:$v:event:ci:dddd4440ffff"'
fi
# a meeting closed (--close, or a split made by act --agent): its question still queued for the members dropped (t1cy, #140: ten split meetings closed at once still asked six tabs each)
mm=$(tk new "會議撤回" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); : > "$RH/log"
( cd "$W" && PATH="$RH:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task meet "$mm" --with dev,qa "誰做" ) >/dev/null 2>&1
mk=$(grep -o "^send .*--key task:$mm:[0-9]*:[0-9]*" "$RH/log" | head -n 1 | sed "s/.*--key //"); : > "$RH/log"
( cd "$W" && PATH="$RH:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task meet "$mm" --close "dev 做" ) >/dev/null 2>&1; o3=$(cat "$RH/log")
check "meet --close: the meeting's question still queued dropped (hc unqueue under the key it was sent with)" '[ -n "$mk" ] && printf "%s\n" "$o3" | grep -q "^unqueue [^ ]* --key $mk$"'
if [ -n "$PWSH" ]; then
    ( cd "$W" && PATH="$RH:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task meet "$mm" --with dev,qa "再問" ) >/dev/null 2>&1
    mk2=$(grep -o "^send .*--key task:$mm:[0-9]*:[0-9]*" "$RH/log" | tail -n 1 | sed "s/.*--key //"); : > "$RH/log"
    ( cd "$W" && PATH="$RH:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task meet "$mm" --close "qa 做" ) >/dev/null 2>&1; p3=$(cat "$RH/log")
    check "kit.ps1 meet --close: the same unqueue" '[ -n "$mk2" ] && [ "$mk2" != "$mk" ] && printf "%s\n" "$p3" | grep -q "^unqueue [^ ]* --key $mk2$"'
fi
n=$(tk new "沒動" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$n" >/dev/null 2>&1
awk -F'\t' -v o=$(( $(date +%s) - 10800 )) 'BEGIN { OFS = "\t" } { $1 = o } 1' "$TD/$n.tsv" > "$TK/x" && mv "$TK/x" "$TD/$n.tsv"
: > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" office patrol --nudge ) >/dev/null 2>&1
NH="$TK/nohc"; mkdir -p "$NH"; printf '#!/bin/sh\ncase "$*" in *--help) [ "$1" = send ] && exit 0; exit 2;; esac\nprintf "%%s\\n" "$*" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$NH" > "$NH/hc"; chmod +x "$NH/hc"
: > "$NH/log"; ( cd "$W" && PATH="$NH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task say "$n" "再一次" ) >/dev/null 2>&1; ( cd "$W" && PATH="$NH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task done "$n" "x" --proof 測過#1 ) >/dev/null 2>&1
check "patrol: task:N:patrol, the idle window as its ttl; an hc without --ttl, unqueue: neither used" 'grep -qE "^send --json --queue --key task:$n:patrol --ttl 7200 t7 [0-2][0-9]:[0-5][0-9] \[#tq #$n\] 巡邏：" "$RH/log" && ! grep -q -- "--ttl\|^unqueue" "$NH/log" && grep -q "^send --json --queue --key task:$n:" "$NH/log"'
if [ -n "$PWSH" ]; then
    k=$(tk new "PS 排隊" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$k" >/dev/null 2>&1
    tk act "$k" "合併" --agent dev --wait ci:bbbb2220 >/dev/null 2>&1; tk act "$k" "部署" --agent dev --wait ci:bbbb2220 >/dev/null 2>&1
    : > "$FHC/log"; a=$( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" event ci bbbb2220 fail --json 2>/dev/null ); a1=$(cat "$FHC/log")
    : > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task done "$k" "好" --proof 測過#1 --all ) >/dev/null 2>&1; a2=$(cat "$FHC/log")
    check "kit.ps1 event, task done: one message for the actions in one tab, the event's key; the card's keys dropped" 'printf "%s" "$a" | mj /dev/stdin "assert [x[\"k\"] for x in d[\"matched\"]]==[1,2], d" && printf "%s\n" "$a1" | grep -qxF "send --json --queue --key task:$k:event:ci:bbbb2220 --ttl 21600 t7 [#tq #$k] 等的事到了：ci bbbb222 紅 → 行動 #1：合併；#2：部署" && printf "%s\n" "$a2" | grep -qx "unqueue t7 --key task:$k:patrol" && printf "%s\n" "$a2" | grep -qx "unqueue t7 --key task:$k:act:2"'
fi
# ---------- act N K alone (digits only): an error, not a new action "K" (kit 0.32.1) ----------
g=$(tk new "數字" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$g" "一" >/dev/null 2>&1; n0=$(wc -l < "$TD/$g.tsv")
e1=$(tk act "$g" 1 2>&1); r1=$?; e2=$(tk act "$g" 7 2>&1); r2=$?
check "act N K (an action there): usage, says act N K done / --wait; digits not an action: usage; nothing written" '[ $r1 != 0 ] && [ $r2 != 0 ] && case $e1 in *"行動 #1 已經有了：要標做完用 kit task act $g 1 done"*) true;; *) false;; esac && case $e2 in *"只有數字（7）"*) true;; *) false;; esac && [ "$(wc -l < "$TD/$g.tsv")" = "$n0" ]'
if [ -n "$PWSH" ]; then
    a=$(tp act "$g" 1 2>&1); b=$(tp act "$g" 7 2>&1)
    check "kit.ps1 act N K alone: the same errors" 'same "$a" "$e1" && same "$b" "$e2" && [ "$(wc -l < "$TD/$g.tsv")" = "$n0" ]'
fi
# ---------- kit task check-commit: the commit message names a card not done (git's commit-msg hook; kit 0.32.1, api 1.49) ----------
c=$(tk new "commit 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); cc=$(tk show "$c" --json 2>/dev/null | mj /dev/stdin "print(d[\"channel\"])")   # (this repo's channel: my-repo, or one an earlier step set)
printf 'fix x\n\nTask: %s\n' "$c" > "$TK/m1"; printf 'fix x\n# Task: 1\n' > "$TK/m2"; printf "Merge branch 'x'\n" > "$TK/m3"; printf 'fix\n\nTask: 999\n' > "$TK/m4"
tk act "$c" "一步" >/dev/null 2>&1; tk act "$c" 1 done --proof "#1 測" >/dev/null 2>&1   # (an action done: its now says done, the card does not)
tk check-commit "$TK/m1" >/dev/null 2>&1; r1=$?; e2=$(tk check-commit "$TK/m2" 2>&1); r2=$?; tk check-commit "$TK/m3" >/dev/null 2>&1; r3=$?
e4=$(tk check-commit "$TK/m4" 2>&1); r4=$?; ( cd "$W" && KIT_CI=1 AGENTKIT_CONFIG="$TK/conf" "$KIT" task check-commit "$TK/m2" ) >/dev/null 2>&1; r5=$?
tk done "$c" "好" --proof 測過#1 >/dev/null 2>&1; e6=$(tk check-commit "$TK/m1" 2>&1); r6=$?; e7=$(tk check-commit 2>&1); r7=$?
check "task check-commit: Task: N of a card not done: ok; none (a comment not counted): refused, says how (this repo's channel); merge, KIT_CI=1: ok; no such card, a card done: refused" '[ $r1 = 0 ] && [ $r2 != 0 ] && case $e2 in *"沒有對到任務卡：先 kit task new \"…\" --channel $cc"*"Task: N"*) true;; *) false;; esac && [ $r3 = 0 ] && [ $r4 != 0 ] && case $e4 in *"#999 不存在"*) true;; *) false;; esac && [ $r5 = 0 ] && [ $r6 != 0 ] && case $e6 in *"已經做完了"*) true;; *) false;; esac && [ $r7 != 0 ]'
c5=$(tk new "commit 尾行" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); printf 'fix\n\nTask: %s\n\nCo-Authored-By: a <b@c>\n' "$c5" > "$TK/m5"
printf 'fix\n\nTask: %s\nCo-Authored-By: a <b@c>\n' "$c5" > "$TK/m6"; e5=$(tk check-commit "$TK/m5" 2>&1); r5=$?; tk check-commit "$TK/m6" >/dev/null 2>&1; r6=$?
check "task check-commit: Task: in its own paragraph (a blank line before Co-Authored-By) is no git trailer: refused, says put it in the last paragraph; with the trailers: ok (#211)" '[ $r5 != 0 ] && case $e5 in *"最後一段"*) true;; *) false;; esac && [ $r6 = 0 ]'
if [ -n "$PWSH" ]; then
    a=$(tp check-commit "$TK/m2" 2>&1); b=$(tp check-commit "$TK/m4" 2>&1); d=$(tp check-commit "$TK/m1" 2>&1); tp check-commit "$TK/m3" >/dev/null 2>&1; r=$?
    check "kit.ps1 task check-commit: the same" 'same "$a" "$e2" && same "$b" "$e4" && same "$d" "$e6" && [ $r = 0 ]'
    a=$(tp check-commit "$TK/m5" 2>&1); tp check-commit "$TK/m6" >/dev/null 2>&1; r=$?
    check "kit.ps1 task check-commit: Task: not a trailer: the same" 'same "$a" "$e5" && [ $r = 0 ]'
fi
# ---------- the cards a tab is on (kit task mine); its Stop hook: commits this round, no card; hc send names the card (kit task sendcheck: PreToolUse) (kit 0.32.1, api 1.50) ----------
mkdir -p "$TK/conf/tabs/t50" "$TK/conf/tabs/t51"; printf 'agent\tdev50\n' > "$TK/conf/tabs/t50/tab.tsv"; printf 'agent\tdev51\n' > "$TK/conf/tabs/t51/tab.tsv"
d=$(tk new "送卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); e=$(tk new "第二張" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
HC_TERMINAL_ID=t51 tk take "$d" >/dev/null 2>&1; dc=$(tk show "$d" --json 2>/dev/null | mj /dev/stdin "print(d[\"channel\"])")
m1=$(HC_TERMINAL_ID=t51 tk mine 2>&1); m0=$(HC_TERMINAL_ID=t50 tk mine 2>&1)
sk() { echo "$2" | ( cd "$W" && HC_TERMINAL_ID=$1 AGENTKIT_CONFIG="$TK/conf" "$KIT" task stopcheck --hook ); }
s1=$(sk t50 '{"stop_hook_active":false}'); sleep 1; git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "這格的"
git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "別格的" -m "Herdr: m/t3"
git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "對到卡的" -m "Task: $e"
s2=$(sk t50 '{"stop_hook_active":false}'); s3=$(sk t50 '{"stop_hook_active":false}')
git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "又一個"; s4=$(sk t50 '{"stop_hook_active":true}')
git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "有卡"; sk t51 '{}' >/dev/null; git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "有卡 2"; s5=$(sk t51 '{}')
check "task mine: the cards a tab is on (took, or an action of its own); stopcheck --hook: commits this round (one naming another tab, one with Task: N: not counted) and no card: blocks once; not again; stop_hook_active, a tab on a card: no block" '[ "$m1" = "$(printf "%s\t%s\t送卡" "$d" "$dc")" ] && [ -z "$m0" ] && [ -z "$s1" ] && printf "%s" "$s2" | mj /dev/stdin "assert d[\"decision\"]==\"block\" and \"這一輪 commit 了 1 個\" in d[\"reason\"] and \"kit task take N\" in d[\"reason\"], d" && [ -z "$s3" ] && [ -z "$s4" ] && [ -z "$s5" ]'
sc() { printf '{"tool_name":"Bash","tool_input":{"command":%s,"description":"送","timeout":5000}}' "$(python3 -c 'import json,sys;print(json.dumps(sys.argv[1], ensure_ascii=False))' "$2")" | ( cd "$W" && HC_TERMINAL_ID=$1 AGENTKIT_CONFIG="$TK/conf" ${3:-$KIT task sendcheck --hook} ); }
c1=$(sc t51 'cd x && hc send --key k t2 "請修 x"'); c2=$(sc t50 "hc send t2 '幫我改'"); c3=$(sc t51 'hc send t2 "[#'"$dc"'] 收到"'); c5=$(sc t51 'git status')
tk act "$e" "做第二張" --agent dev51 >/dev/null 2>&1; c6=$(sc t51 'hc send t2 "請修 x"'); c7=$(sc t51 'hc send t2 "#'"$e"' 請修"')
check "task sendcheck --hook: hc send, the tab on one card: [#channel #N] put in front (updatedInput, the rest of the input kept); none: refused, take or open one; several: refused, listed; [#channel], #N, not hc send: nothing" 'printf "%s" "$c1" | mj /dev/stdin "o=d[\"hookSpecificOutput\"]; assert o[\"updatedInput\"]=={\"command\": \"cd x && hc send --key k t2 \\\"[#$dc #$d] 請修 x\\\"\", \"description\": \"送\", \"timeout\": 5000}, o" &&
    printf "%s" "$c2" | mj /dev/stdin "o=d[\"hookSpecificOutput\"]; assert o[\"permissionDecision\"]==\"deny\" and \"kit task take N\" in o[\"permissionDecisionReason\"]" && [ -z "$c3" ] && [ -z "$c5" ] &&
    printf "%s" "$c6" | mj /dev/stdin "r=d[\"hookSpecificOutput\"][\"permissionDecisionReason\"]; assert \"#$d 送卡\" in r and \"#$e 第二張\" in r, r" && [ -z "$c7" ]'
check "task sendcheck --hook: each tab's hc send logged for kit office metrics (own, auto: kit put it in front, deny; not hc send: nothing)" '[ "$(cut -f2,3 "$TK/conf/office-sends.tsv")" = "$(printf "t51\tauto\nt50\tdeny\nt51\town\nt51\tdeny\nt51\town")" ]'
tk act "$e" 1 done --proof 測過#1 >/dev/null 2>&1; c8=$(sc t51 'hc send t2 "請修 x"' "$KIT codex-guard")
check "codex-guard: hc send, one card: refused, told what to put in front (Codex cannot change the command)" 'printf "%s" "$c8" | mj /dev/stdin "r=d[\"hookSpecificOutput\"][\"permissionDecisionReason\"]; assert \"[#$dc #$d]\" in r, r"'
hv() { KIT_UNAME=${2:-Darwin} sc t51 "$1"; }   # #286: a heavy job on the Mac without the lock and the efficiency cores
h1=$(hv 'cargo build -j 2'); h2=$(hv 'cd x && node tests/kit/run.js'); h3=$(hv 'lockf -k ~/.cache/qt-app/mac-heavy.lock cargo build'); h4=$(hv 'lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b cargo build -j 2'); h5=$(hv 'grep -n "cargo build" x'); h6=$(hv 'cargo build' Linux)
check "task sendcheck --hook on macOS: cargo build, node tests/, the lock without taskpolicy -b: refused, told the lock and taskpolicy -b; with both, named in a string, on Linux: nothing (#286)" 'for x in "$h1" "$h2" "$h3"; do printf "%s" "$x" | mj /dev/stdin "o=d[\"hookSpecificOutput\"]; assert o[\"permissionDecision\"]==\"deny\" and \"taskpolicy -b\" in o[\"permissionDecisionReason\"]" || exit 1; done; [ -z "$h4" ] && [ -z "$h5" ] && [ -z "$h6" ]'
i1=$(sc t51 'cd /tmp && claude plugin install pyright-lsp@claude-plugins-official'); i2=$(sc t51 'claude mcp add x -- npx y'); i5=$(sc t51 'claude plugin marketplace add foo/bar'); i3=$(sc t51 'grep -n "claude plugin install" ~/.claude/x.log'); i4=$(sc t51 'omp skill install z' "$KIT codex-guard")
check "task sendcheck --hook, codex-guard: claude plugin install, claude mcp add, omp skill install run as a command: refused, told the kit way; named inside a string (grep): nothing (#246)" 'for x in "$i1" "$i2" "$i4" "$i5"; do printf "%s" "$x" | mj /dev/stdin "o=d[\"hookSpecificOutput\"]; assert o[\"permissionDecision\"]==\"deny\" and \"kit collect\" in o[\"permissionDecisionReason\"]" || exit 1; done && [ -z "$i3" ]'
if [ -n "$PWSH" ]; then
    j1=$(sc t51 'cd /tmp && claude plugin install pyright-lsp@claude-plugins-official' "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 task sendcheck --hook"); j3=$(sc t51 'grep -n "claude plugin install" ~/.claude/x.log' "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 task sendcheck --hook")
    check "kit.ps1 task sendcheck --hook: a plugin install refused the same, one named in a string: nothing (#246)" 'same "$j1" "$i1" && [ -z "$j3" ]'
fi
if [ -n "$PWSH" ]; then
    a=$(HC_TERMINAL_ID=t51 tp mine 2>&1); b=$(sc t51 'cd x && hc send --key k t2 "請修 x"' "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 task sendcheck --hook"); f=$(sc t50 "hc send t2 '幫我改'" "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 task sendcheck --hook")
    g=$(sc t51 'hc send t2 "請修 x"' "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 codex-guard")
    mkdir -p "$TK/conf/tabs/t52"; printf 'agent\tdev52\n' > "$TK/conf/tabs/t52/tab.tsv"; pk() { echo '{}' | ( cd "$W" && HC_TERMINAL_ID=t52 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task stopcheck --hook ); }
    p1=$(pk); sleep 1; git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "這格的"; p2=$(pk); p3=$(pk)
    check "kit.ps1 task mine, sendcheck, codex-guard, stopcheck --hook (commits, no card): the same; each send logged the same" 'same "$a" "$m1" && same "$b" "$c1" && same "$f" "$c2" && same "$g" "$c8" && [ -z "$p1" ] && same "$p2" "$s2" && [ -z "$p3" ] && [ "$(tail -n 3 "$TK/conf/office-sends.tsv" | cut -f2,3)" = "$(printf "t51\tauto\nt50\tdeny\nt51\tdeny")" ]'
fi
# ---------- split work: kit task take (or new) in a channel with other members asks them who does what (a meeting 分工), the channel told; the taker's stopcheck until it closes, the others' until they answer; no one in ten minutes: closed; office report: yesterday's answered / all (kit 0.32.1, api 1.51) ----------
for x in 60 61 62; do mkdir -p "$TK/conf/tabs/t$x"; printf 'agent\tdev%s\n' "$x" > "$TK/conf/tabs/t$x/tab.tsv"; done
printf 'channel.split.agents=dev60,dev61,dev62\nchannel.solo.agents=dev60\n' >> "$TK/conf/office.conf"
f=$(tk new "分工卡" --channel split --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); : > "$FHC/log"
o1=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t60 tk take "$f" 2>&1); PATH="$FHC:$PATH" HC_TERMINAL_ID=t60 tk take "$f" >/dev/null 2>&1
sq() { ( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=$1 AGENTKIT_CONFIG="$TK/conf" "$KIT" task stopcheck ${2:+"$2"} ) 2>/dev/null; }
q0=$(sq t60 --json); q1=$(sq t61); q2=$(sq t62 --json)
check "task new --channel with no tab: no meeting; task take in a channel with others: a meeting 分工 due, opened at the taker's stopcheck with them (not itself), the channel told; taken again: not again; stopcheck: the taker closes it, the others answer (#140)" 'printf "%s\n" "$o1" | grep -qxF "這一輪停下來時還沒派人，就在 #split 開分工會議（問 dev61、dev62）；先派好（kit task act $f \"…\" --agent …）就不開會，只在 #split 說誰做什麼" && [ "$(grep -c "	splitdue	" "$TD/$f.tsv")" = 1 ] &&
    [ "$(awk -F"\t" "\$2 == \"meet\"" "$TD/$f.tsv" | cut -f4,5,6)" = "$(printf "t60\t分工\tdev61,dev62")" ] && grep -qF "t61 [#split #$f] 開會：分工。" "$FHC/log" && grep -qF " t62 [#split #$f] 開會：分工。" "$FHC/log" && ! grep -qF " t60 " "$FHC/log" &&
    [ "$(cut -f2,5 "$TK/conf/notes/channels/split.tsv")" = "$(printf "say\t[#split #$f] 開工：分工卡。請回自己接哪塊：kit task act $f \"…\" --agent <你>，或 kit task say $f --kind reply 回意見")" ] &&
    printf "%s" "$q0" | mj /dev/stdin "assert d[\"left\"]==[{\"id\": $f, \"kind\": \"split\", \"m\": 1, \"channel\": \"split\"}], d" && [ "$q1" = "#split #$f 在問分工，回一句：kit task act $f \"…\" --agent <你> 接一塊，或 kit task say $f --kind reply '"'"'…'"'"'" ] &&
    printf "%s" "$q2" | mj /dev/stdin "assert d[\"left\"]==[{\"id\": $f, \"kind\": \"splitq\", \"m\": 1, \"channel\": \"split\"}], d"'
HC_TERMINAL_ID=t61 tk act "$f" "做前端" --agent dev61 >/dev/null 2>&1; q1=$(sq t61); q2=$(sq t62)
HC_TERMINAL_ID=t60 tk meet "$f" --close "dev61 做前端" >/dev/null 2>&1; q0=$(sq t60); q2b=$(sq t62)
check "split work: an action of its own answers it; the taker closes it: the channel hears who does what, no one is asked any more" '! printf "%s" "$q1" | grep -q 在問分工 && [ -n "$q2" ] && [ -z "$q0" ] && [ -z "$q2b" ] && [ "$(tail -n 1 "$TK/conf/notes/channels/split.tsv" | cut -f2,5,6)" = "$(printf "reply\t分工：dev61 做前端\t1")" ]'
g=$(tk new "沒人理" --channel split --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t60 tk take "$g" >/dev/null 2>&1
h=$(tk new "自己一人" --channel solo --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t60 tk take "$h" >/dev/null 2>&1
sq t60 >/dev/null   # (the taker stops: g's meeting opened)
python3 - "$TD/$g.tsv" <<'EOF'
import sys; p = sys.argv[1]; L = open(p).read().split('\n')
open(p, 'w').write('\n'.join(str(int(l.split('\t')[0]) - 700) + l[l.index('\t'):] if l else l for l in L))
EOF
q2=$(sq t62); q0=$(sq t60 --json)
check "split work: no one answered in ten minutes: closed 沒人回，照原計畫 (any stopcheck), the channel told; a channel with only this agent: no meeting" '[ -z "$q2" ] && printf "%s" "$q0" | mj /dev/stdin "assert d[\"left\"]==[], d" && [ "$(tail -n 1 "$TD/$g.tsv" | cut -f2,5,6)" = "$(printf "meetend\t沒人回，照原計畫\t1")" ] && [ "$(tail -n 1 "$TK/conf/notes/channels/split.tsv" | cut -f2,5)" = "$(printf "reply\t分工：沒人回，照原計畫")" ] && ! grep -q "	meet	" "$TD/$h.tsv"'
go=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t60 tk take "$g" 2>&1)
check "split work: a card whose meeting already closed, taken again: no second meeting" '! printf "%s" "$go" | grep -q 分工會議 && [ "$(grep -c "	meet	" "$TD/$g.tsv")" = 1 ]'
ev "$KIT" event ci abcabc1 fail --note "沒人等的紅" --channel split >/dev/null 2>&1; ge=$(ls "$TD" | sed -n 's/^\([0-9]*\)\.tsv$/\1/p' | sort -n | tail -n 1)
gk=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t60 tk take "$ge" 2>&1)
check "split work: a card an event opened (a red no one waited for), taken in a channel with others: no meeting (the supervisor decides who)" 'grep -q "	set	.*	event$" "$TD/$ge.tsv" && ! printf "%s" "$gk" | grep -q 分工會議 && ! grep -q "	meet	" "$TD/$ge.tsv"'
a=$(tk new "派工收會" --channel split --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); PATH="$FHC:$PATH" HC_TERMINAL_ID=t60 tk take "$a" >/dev/null 2>&1
ao=$(HC_TERMINAL_ID=t60 tk act "$a" "做後端" --agent dev62 2>&1); q0=$(sq t60); q2=$(sq t62)
check "split work: the taker hands a piece out (act --agent) before it stops: no meeting, no one asked; at its stop the channel hears who does what (#140)" '! printf "%s\n" "$ao" | grep -q 分工會議 && ! grep -q "	meet	" "$TD/$a.tsv" &&
    [ "$(tail -n 1 "$TK/conf/notes/channels/split.tsv" | cut -f2,5)" = "$(printf "say\t[#split #$a] 開工：派工收會。分工：做後端（dev62）")" ] && ! printf "%s" "$q0$q2" | grep -qE "#$a (先在|在問分工)"'
tk act "$a" 1 done --proof 測過#1 >/dev/null 2>&1   # (its action for dev62 would stay in t62's stopcheck below)
b=$(tk new "先派了" --channel split --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$b" "修紅的測試" --agent dev61 >/dev/null 2>&1
bo=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t60 tk take "$b" 2>&1)
check "split work: an action already names who does it (act --agent before take): take opens no meeting" '! printf "%s" "$bo" | grep -q 分工會議 && ! grep -q "	meet	" "$TD/$b.tsv"'
tk act "$b" 1 done --proof 測過#1 >/dev/null 2>&1
python3 - "$TD/$f.tsv" "$TD/$g.tsv" <<'EOF'
import sys, time, datetime
y = int(time.mktime(datetime.date.today().timetuple())) - 43200
for p in sys.argv[1:]:
    L = open(p).read().split('\n'); open(p, 'w').write('\n'.join(str(y) + l[l.index('\t'):] if l else l for l in L))
EOF
r1=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" office report --json 2>/dev/null); r2=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" office report 2>/dev/null)
check "office report: yesterday's split-work meetings, the ones answered / all" 'printf "%s" "$r1" | mj /dev/stdin "assert d[\"split\"]=={\"talked\": 1, \"all\": 2}, d" && printf "%s\n" "$r2" | grep -qxF "昨天開工的卡有講分工：1/2"'
if [ -n "$PWSH" ]; then
    i=$(tk new "PS 分工" --channel split --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); po=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t60 tp take "$i" 2>&1)
    pq0=$(HC_TERMINAL_ID=t60 tp stopcheck --json 2>/dev/null); pq1=$(HC_TERMINAL_ID=t61 tp stopcheck 2>/dev/null)
    px=$(python3 - "$TD/$i.tsv" <<'EOF'
import sys, time, datetime; p = sys.argv[1]; L = open(p).read().split('\n')
open(p, 'w').write('\n'.join(str(int(l.split('\t')[0]) - 700) + l[l.index('\t'):] if l else l for l in L))
print(3 if int(L[0].split('\t')[0]) - 700 < time.mktime(datetime.date.today().timetuple()) else 2)   # (run in the first 12 minutes after midnight: it falls on yesterday)
EOF
)
    pq2=$(HC_TERMINAL_ID=t62 tp stopcheck 2>/dev/null); pr=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office report --json 2>/dev/null)
    check "kit.ps1 split work: take makes it due, the taker's stopcheck opens it (taker, asked), closed after ten minutes, office report: the same" 'printf "%s\n" "$po" | grep -qxF "這一輪停下來時還沒派人，就在 #split 開分工會議（問 dev61、dev62）；先派好（kit task act $i \"…\" --agent …）就不開會，只在 #split 說誰做什麼" &&
        printf "%s" "$pq0" | mj /dev/stdin "assert d[\"left\"]==[{\"id\": $i, \"kind\": \"split\", \"m\": 1, \"channel\": \"split\"}], d" && printf "%s\n" "$pq1" | grep -qxF "#split #$i 在問分工，回一句：kit task act $i \"…\" --agent <你> 接一塊，或 kit task say $i --kind reply '"'"'…'"'"'" &&
        [ -z "$pq2" ] && [ "$(tail -n 1 "$TD/$i.tsv" | cut -f2,5,6)" = "$(printf "meetend\t沒人回，照原計畫\t1")" ] && [ "$(tail -n 1 "$TK/conf/notes/channels/split.tsv" | cut -f2,5)" = "$(printf "reply\t分工：沒人回，照原計畫")" ] && printf "%s" "$pr" | mj /dev/stdin "assert d[\"split\"]=={\"talked\": 1, \"all\": $px}, d"'
    i=$(tk new "PS 派工" --channel split --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); PATH="$FHC:$PATH" HC_TERMINAL_ID=t60 tp take "$i" >/dev/null 2>&1
    po=$(HC_TERMINAL_ID=t60 tp act "$i" "做後端" --agent dev62 2>&1); HC_TERMINAL_ID=t60 tp stopcheck >/dev/null 2>&1
    check "kit.ps1 split work: act --agent before the taker stops: no meeting; at its stop the channel hears who does what" '! printf "%s\n" "$po" | grep -q 分工會議 && ! grep -q "	meet	" "$TD/$i.tsv" && [ "$(tail -n 1 "$TK/conf/notes/channels/split.tsv" | cut -f2,5)" = "$(printf "say\t[#split #$i] 開工：PS 派工。分工：做後端（dev62）")" ]'
fi
# ---------- --proof on a done; the goal card: kit task goal, stopcheck, patrol goal_overdue (kit 0.32.7, kit api 1.56) ----------
q=$(tk new "目標卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$q" "驗一下" >/dev/null 2>&1; l0=$(wc -l < "$TD/$q.tsv")
e1=$(tk act "$q" 1 done --json 2>/dev/null); r1=$?; e2=$(tk done "$q" "好" --proof " " 2>&1); r2=$?; e3=$(tk act "$q" "x" --proof y 2>&1); r3=$?; l1=$(wc -l < "$TD/$q.tsv")
o1=$(tk act "$q" 1 done --proof "跑了 a，看到 b #1" --json 2>/dev/null); o2=$(tk show "$q" --json 2>/dev/null); o3=$(tk show "$q" 2>&1)
check "task act K done, task done: --proof needed (usage, says how; nothing written), kept as the line's 7th column; show: proof" '[ $r1 -ne 0 ] && printf "%s" "$e1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\" and \"標做完要附驗證\" in d[\"error\"][\"message\"], d" &&
    [ $r2 -ne 0 ] && case $e2 in *"標做完要附驗證：--proof \"跑了什麼、看到什麼\""*) true;; *) false;; esac && [ $r3 -ne 0 ] && [ "$l0" = "$l1" ] &&
    [ "$(tail -n 1 "$TD/$q.tsv" | cut -f2,6,7)" = "$(printf "actdone\t1\t跑了 a，看到 b #1")" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"acts\"][0][\"proof\"]==\"跑了 a，看到 b #1\" and d[\"proof\"] is None and d[\"goal_card\"] is None, d" &&
    printf "%s\n" "$o3" | grep -qxF "行動 #1：驗一下（你，做完了，驗證過：跑了 a，看到 b #1）"'
o4=$(tk goal "$q" --owner dev60 --due "2026-12-31 09:30" --when "全部上線" 2>&1); tk goal "$q" --owner dev60 --due "2026-02-30 10:00" --when x >/dev/null 2>&1; r5=$?
tk goal "$q" --owner dev60 --due 9:30 --when x >/dev/null 2>&1; r6=$?; tk goal "$q" --due 10:00 --when x >/dev/null 2>&1; r7=$?
o5=$(tk show "$q" --json 2>/dev/null); o6=$(tk show "$q" 2>&1); s1=$(HC_TERMINAL_ID=t60 tk stopcheck 2>&1); s2=$(HC_TERMINAL_ID=t60 tk stopcheck --json 2>/dev/null); s3=$(HC_TERMINAL_ID=t61 tk stopcheck 2>&1)
HC_TERMINAL_ID=t60 tk act "$q" "等 CI" --wait ci:abcdef12 >/dev/null 2>&1; s4=$(HC_TERMINAL_ID=t60 tk stopcheck 2>&1)
check "task goal: a set goalcard line; show: 目標卡, goal_card {owner, due ms, when}; a bad --due, none: usage; stopcheck: its owner has it, another not; an action of its own waiting: not" '[ "$o4" = "任務 #$q 的目標卡：負責 dev60，期限 2026-12-31 09:30，完成條件 全部上線" ] && [ $r5 -ne 0 ] && [ $r6 -ne 0 ] && [ $r7 -ne 0 ] &&
    printf "%s" "$o5" | mj /dev/stdin "import time; g=d[\"goal_card\"]; assert g=={\"owner\":\"dev60\",\"due\":int(time.mktime((2026,12,31,9,30,0,0,0,-1)))*1000,\"when\":\"全部上線\"}, g" &&
    printf "%s\n" "$o6" | grep -qxF "目標卡：負責 dev60，期限 2026-12-31 09:30，完成條件 全部上線" && printf "%s\n" "$s1" | grep -qxF "目標卡 #$q 還沒達成：全部上線（期限 2026-12-31 09:30）" &&
    printf "%s" "$s2" | mj /dev/stdin "assert [x for x in d[\"left\"] if x[\"kind\"]==\"goal\"]==[{\"id\": $q, \"kind\": \"goal\", \"text\": \"全部上線\"}], d" && ! printf "%s" "$s3" | grep -q "目標卡" && ! printf "%s" "$s4" | grep -q "目標卡"'
GC="$TK/goalconf"; mkdir -p "$GC"; gk() { ( cd "$W" && unset HC_TERMINAL_ID KIT_TAB && AGENTKIT_CONFIG="$GC" "$KIT" "$@" ); }   # (its own config: nothing before it matters)
gq=$(gk task new "目標卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); printf '%s\tset\t\t\tdev|1999999999|2033-05-18 11:33|全部上線\tgoalcard\n' "$(date +%s)" >> "$GC/notes/tasks/$gq.tsv"
gk pending add --keep --id g0 --task "$gq" "要你同意：別的事" >/dev/null 2>&1; gk task new "別張" >/dev/null 2>&1
gk pending add --keep --id g1 --task "$gq" "要你看：擋住目標的" >/dev/null 2>&1; g2=$(gk pending 2>&1); g3=$(gk pending --json 2>/dev/null)
g4=$(gk pending add --keep --id sr1 --task "$gq" "要你同意：我不能審自己的 PR，等你放行" 2>&1); r8=$?
gk pending add --keep --id sr2 --task "$gq" "驗收：『不能審自己的 PR』不再掛給你" --choice 通過 --choice 要改 >/dev/null 2>&1; r9=$?
dq=$(gk task new "做完又加" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); gk task done "$dq" "x" --proof "#1" >/dev/null 2>&1; d1=$(gk task act "$dq" "還有一件" 2>&1); d2=$(gk task show "$dq" --json 2>/dev/null)
check "task act on a card already done: back to doing, said on the card and to the caller (#223)" 'printf "%s" "$d2" | mj /dev/stdin "assert d[\"state\"]==\"doing\"" && echo "$d1" | grep -q "改回 doing" && grep -q "改回 doing" "$GC/notes/tasks/$dq.tsv"'
tt=$(gk task say "$dq" --to dev1 --to dev2 "兩格一起" 2>&1); r10=$?
check "task say --to twice: one line on the card for both (0.32.40, t1d6; was refused)" '[ $r10 -eq 0 ] && grep -q "	兩格一起	dev1,dev2" "$GC/notes/tasks/$dq.tsv"'
n0=$(date +%s); for x in "queued — 沒有行動在等" "running — 沒有行動在等" "紅 — 沒有行動在等" "綠 → 叫醒 t1（行動 1）"; do printf '%s\tnotice\thome/x\t\t事件：ci abc1234 %s\t\n' "$n0" "$x" >> "$GC/notes/tasks/$dq.tsv"; done
f1=$(gk task show "$dq" --json 2>/dev/null); f2=$(gk task show "$dq" 2>/dev/null)
sq=$(gk task new "誰的事" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); gk task act "$sq" "等 CI" --agent dev7 --wait ci:abc1234 >/dev/null 2>&1; y1=$(gk task show "$sq" --json 2>/dev/null)
gk pending add --no-task t --keep --id yq1 "要你同意：試" >/dev/null 2>&1; gk task act "$sq" 1 --wait ask:yq1 >/dev/null 2>&1; y2=$(gk task show "$sq" --json 2>/dev/null)
sr=$(gk task new "你的事" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); gk task act "$sr" "你來做" >/dev/null 2>&1; y3=$(gk task show "$sr" --json 2>/dev/null)
check "task show --json stuck_you: an action waiting for CI is not on you; one waiting for your question (kit pending), or one nobody has, is (#240: 等 CI showed as 卡在)" 'printf "%s" "$y1" | mj /dev/stdin "assert d[\"stuck\"].startswith(\"行動 #1 等\") and d[\"stuck_you\"] is False, d[\"stuck\"]" && printf "%s" "$y2" | mj /dev/stdin "assert d[\"stuck_you\"] is True, d[\"stuck\"]" && printf "%s" "$y3" | mj /dev/stdin "assert d[\"stuck_you\"] is True, d[\"stuck\"]"'
b1=$(gk pending add --no-task t --keep --id b152a "要你做：在 App 按一鍵授權" 2>&1); rb1=$?; gk pending add --no-task t --keep --id b152b "要你做：在 App 按一鍵授權" --step "開 home/t2 給的連結，按同意" >/dev/null 2>&1; rb2=$?; gk pending add --no-task t --keep --id b152c "要你做：開 https://example.com/ok 按同意" >/dev/null 2>&1; rb3=$?
check "pending add 要你做 with no way to do it (no --step, --say, page or link): refused, says how; with a step or a link: posted (#152: 在 App 按一鍵 was a link and a page)" '[ $rb1 -ne 0 ] && echo "$b1" | grep -q "要寫怎麼做" && [ ! -e "$GC/notes/pending/b152a" ] && [ $rb2 -eq 0 ] && [ $rb3 -eq 0 ]'
h1=$(gk pending add --no-task t --keep --id h248a "要你做：建金鑰" --step "開 home 終端機" --copy "kit key link" --step "瀏覽器按同意" --step "60 秒內把那行貼回" 2>&1); rh1=$?
h2=$(gk pending add --no-task t --keep --id h248b "要你做：授權交易測試" --step "打開這個網址按同意" --open "https://example.test/ok" 2>&1); rh2=$?
h3=$(gk pending add --no-task t --keep --id h248c "要你做：改 BIOS" --by-hand "要人在主機前" --step "開機按 F2" --step "改 C-state" --step "存檔重開" 2>&1); rh3=$?
h4=$(gk pending add --no-task t --keep --id h248d "要你同意：推 ci" --say "允許 kit push" 2>&1); rh4=$?
check "pending add by jay's hands: more than 2 steps, a command for him to paste (--copy, --say), a paste back against the clock: refused, says one link or button / --by-hand; one link: posted; --by-hand: posted (#248)" '[ $rh1 -ne 0 ] && case $h1 in *"3 步"*"要他貼指令"*"要他限時貼回"*"--by-hand"*) true;; *) false;; esac && [ $rh2 = 0 ] && [ $rh3 = 0 ] && [ $rh4 -ne 0 ] && [ -e "$GC/notes/pending/h248b" ] && [ ! -e "$GC/notes/pending/h248a" ]'
if [ -n "$PWSH" ]; then
    gp() { ( cd "$W" && unset HC_TERMINAL_ID KIT_TAB && AGENTKIT_CONFIG="$GC" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" "$@" ); }
    p1=$(gp pending add --no-task t --keep --id h248p "要你做：建金鑰" --step "開 home 終端機" --copy "kit key link" --step "瀏覽器按同意" --step "60 秒內把那行貼回" 2>&1); rp1=$?
    gp pending add --no-task t --keep --id h248q "要你做：改 BIOS" --by-hand "要人在主機前" --step "a" --step "b" --step "c" >/dev/null 2>&1; rp2=$?
    check "kit.ps1 pending add by jay's hands: the same (#248)" 'same "$p1" "$h1" && [ $rp1 -ne 0 ] && [ $rp2 = 0 ]'
fi
gk pending add --no-task t --keep --id w251a "要你同意：a" >/dev/null 2>&1; gk pending done w251a >/dev/null 2>&1; w1=$(tail -n 1 "$GC/notes/tasks/events.tsv")
gk pending add --no-task t --keep --id w251b "要你同意：b" >/dev/null 2>&1; ( cd "$W" && KIT_TAB=t77 AGENTKIT_CONFIG="$GC" "$KIT" pending done w251b ) >/dev/null 2>&1; w2=$(tail -n 1 "$GC/notes/tasks/events.tsv")
check "pending done: the event says who closed it: the tab (KIT_TAB / HC_TERMINAL_ID) and agent, else not in a tab (the panel, the phone, a terminal) (#251)" 'case $w1 in *w251a*withdrawn*"不是在格子裡收的"*) true;; *) false;; esac && case $w2 in *w251b*withdrawn*"t77"*) true;; *) false;; esac'
cq=$(gk task new "收卡帶走題" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); gk pending add --keep --id c152a --task "$cq" "要你同意：舊題" >/dev/null 2>&1; gk pending add --keep --id c152v --task "$cq" "驗收：做好了" --choice 通過 --choice 要改 >/dev/null 2>&1
printf '%s\treply\t\t\t帳務也要對好\t\n' "$(date +%s)" >> "$GC/notes/tasks/$cq.tsv"
d1=$(gk task done "$cq" "x" --proof "#1" 2>&1); rd1=$?; e1=$( [ -e "$GC/notes/pending/c152a" ] && echo y ); d2=$(gk task done "$cq" "x" --proof "#1 對帳過" --met 2>&1); rd2=$?
check "task done: jay's own 也要 on the card listed, refused without --met (#152: 帳務也要對好 left out of 完成條件); with it: done, its open questions go with it, its 驗收 stays" '[ $rd1 -ne 0 ] && echo "$d1" | grep -q "站長在卡上要求過：「帳務也要對好」" && [ "$e1" = y ] && [ $rd2 -eq 0 ] && echo "$d2" | grep -q "跟著收了：c152a" && [ ! -e "$GC/notes/pending/c152a" ] && [ -e "$GC/notes/pending/c152v" ]'
gk pending add --no-task t --keep --id a152a "要你同意：甲" >/dev/null 2>&1; a1=$( ( cd "$W" && AGENTKIT_CONFIG="$GC" KIT_TAB=t77 "$KIT" pending add --no-task t --keep --id a152b "要你同意：乙" ) 2>&1); a2=$( ( cd "$W" && AGENTKIT_CONFIG="$GC" KIT_TAB=t77 "$KIT" pending add --no-task t --keep --id a152c "要你同意：丙" ) 2>&1)
check "pending add: only the one added said, not the tab's other questions (0.32.40, t1d6: looked like an error; the same thing twice: --replaces)" '[ "$a1" = "記下了：a152b（等到了跑 kit pending done a152b）" ] && [ "$a2" = "記下了：a152c（等到了跑 kit pending done a152c）" ]'
check "task show: event notices of one CI run (事件：ci <sha> …): queued and running told again later go, its results (紅, 綠) stay (#171)" 'printf "%s" "$f1" | mj /dev/stdin "e=[x[\"text\"] for x in d[\"thread\"] if x[\"text\"].startswith(\"事件：ci abc1234\")]; assert e==[\"事件：ci abc1234 紅 — 沒有行動在等\",\"事件：ci abc1234 綠 → 叫醒 t1（行動 1）\"], e" && [ "$(printf "%s\n" "$f2" | grep -c "事件：ci abc1234")" = 2 ]'
if [ -n "$PWSH" ]; then f3=$( ( cd "$W" && unset HC_TERMINAL_ID KIT_TAB && AGENTKIT_CONFIG="$GC" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task show "$dq" --json ) 2>/dev/null); f4=$( ( cd "$W" && unset HC_TERMINAL_ID KIT_TAB && AGENTKIT_CONFIG="$GC" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task show "$dq" ) 2>/dev/null)
    check "kit.ps1 task show: the same event notices left" 'printf "%s" "$f3" | mj /dev/stdin "e=[x[\"text\"] for x in d[\"thread\"] if x[\"text\"].startswith(\"事件：ci abc1234\")]; assert e==[\"事件：ci abc1234 紅 — 沒有行動在等\",\"事件：ci abc1234 綠 → 叫醒 t1（行動 1）\"], e" && [ "$(printf "%s\n" "$f4" | grep -c "事件：ci abc1234")" = 2 ]'; fi
check "pending on a goal card: under 卡住上線 with 擋住目標：#N <title>, blocking true in --json; one asking jay because a cell can't review its own PR: refused, says to have another cell open it; an acceptance ask (驗收…) that only names it: posted (#224)" 'printf "%s\n" "$g2" | grep -qx "  擋住目標：#$gq 目標卡" && printf "%s\n" "$g2" | grep -q "^【卡住上線】" && printf "%s" "$g3" | mj /dev/stdin "assert [p[\"blocking\"] for p in d[\"pending\"] if p[\"id\"]==\"g1\"]==[True]" && [ $r8 -ne 0 ] && [ ! -e "$GC/notes/pending/sr1" ] && echo "$g4" | grep -q "請別格開同一支 PR" && [ $r9 -eq 0 ] && [ -e "$GC/notes/pending/sr2" ]'
tk goal "$q" --owner dev60 --due "2026-01-02 03:04" --when "全部上線" >/dev/null 2>&1
p1=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" office patrol --json 2>/dev/null ); ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" office patrol --nudge ) >/dev/null 2>&1; ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" office patrol --nudge ) >/dev/null 2>&1
n1=$(grep -c "	reply	.*巡邏：目標卡過了期限還沒達成（負責 dev60），現在卡在哪？	boss$" "$TD/$q.tsv")
tk done "$q" "早點訂目標" --proof "show 看到全部上線 #1" --all >/dev/null 2>&1; o7=$(tk show "$q" 2>&1); p2=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" office patrol --json 2>/dev/null ); s5=$(HC_TERMINAL_ID=t60 tk stopcheck 2>&1)
check "office patrol: a goal card past its due, not done: goal_overdue (since: its due); --nudge: to the supervisor, once a period; done (--proof kept): neither" 'printf "%s" "$p1" | mj /dev/stdin "import time; g=[x for x in d[\"stuck\"] if x[\"why\"]==\"goal_overdue\"]; assert g==[{\"id\": $q, \"why\": \"goal_overdue\", \"since\": int(time.mktime((2026,1,2,3,4,0,0,0,-1)))*1000, \"text\": \"全部上線\", \"nudged\": 0, \"escalated\": False}], d" &&
    [ "$n1" = 1 ] && printf "%s\n" "$o7" | grep -qxF "驗證過：show 看到全部上線 #1" && ! printf "%s" "$p2" | grep -q goal_overdue && ! printf "%s" "$s5" | grep -q "目標卡"'
if [ -n "$PWSH" ]; then
    u=$(tk new "PS 目標卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$u" "一" >/dev/null 2>&1
    pe=$(tp act "$u" 1 done 2>&1); pr=$?; pg=$(tp goal "$u" --owner dev61 --due "2026-01-02 03:04" --when "PS 完成" 2>&1); tp act "$u" 1 done --proof "PS 驗過 #1" >/dev/null 2>&1
    a=$(tk show "$u" --json 2>/dev/null); b=$(tp show "$u" --json 2>/dev/null); a2=$(tk show "$u" 2>&1); b2=$(tp show "$u" 2>&1)
    c=$(HC_TERMINAL_ID=t61 tk stopcheck --json 2>/dev/null); d=$(HC_TERMINAL_ID=t61 tp stopcheck --json 2>/dev/null)
    gz() { mj /dev/stdin "print([x for x in d[\"stuck\"] if x[\"why\"]==\"goal_overdue\"])"; }
    pa=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" office patrol --json 2>/dev/null | gz ); pb=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol --json 2>/dev/null | gz )
    tp done "$u" "好" --proof "PS 看過 #1" >/dev/null 2>&1; a3=$(tk show "$u" --json 2>/dev/null); b3=$(tp show "$u" --json 2>/dev/null)
    check "kit.ps1 --proof, task goal, stopcheck, patrol goal_overdue: the same" '[ $pr -ne 0 ] && case $pe in *"標做完要附驗證"*) true;; *) false;; esac && [ "$pg" = "任務 #$u 的目標卡：負責 dev61，期限 2026-01-02 03:04，完成條件 PS 完成" ] &&
        [ -n "$a" ] && same "$a" "$b" && same "$a2" "$b2" && same "$c" "$d" && printf "%s" "$c" | grep -q "\"kind\": \"goal\"" && same "$pa" "$pb" && printf "%s" "$pa" | grep -q goal_overdue &&
        [ "$a3" = "$b3" ] && printf "%s" "$a3" | mj /dev/stdin "assert d[\"proof\"]==\"PS 看過 #1\" and d[\"acts\"][0][\"proof\"]==\"PS 驗過 #1\", d"'
fi
# ---------- --proof evidence: a commit (its CI here: red, still running; one green: enough), #N, a URL or machine:/path (form only), a file here (it has to be
# there); short of it: 提醒 on stderr, the done goes on (one day of warnings first: t6f, t18) (kit 0.32.9) ----------
v=$(tk new "證據" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); for i in $(seq 1 20); do tk act "$v" "a$i" >/dev/null 2>&1; done
printf '1\tci\tabc1234def0\tfail\tx\t\t\n2\tci\t5e51a0fc0f\tok\tx\t\t\n3\tci\t77aa001beef\trunning\tx\t\t\n' >> "$TD/events.tsv"; : > "$TK/shot.png"
pv() { tk act "$v" "$1" done --proof "$2" 2>&1 >/dev/null; }
v1=$(pv 1 測過); q1=$?; v2=$(pv 2 "跑了 abc1234"); v3=$(pv 3 "看 77aa001"); v4=$(pv 4 "截圖 $TK/nope.png"); v5=$(pv 5 "打 /exit 接回")
g1=$(pv 6 "abc1234 紅是偶發，重跑 qt-app@5e51a0f 綠"); g2=$(pv 7 "截圖（$TK/shot.png）"); g3=$(pv 8 "owner/repo#12 合併"); g4=$(pv 9 "看 https://x.example/y")
g5=$(pv 10 "日誌 home:/var/log/ci/1.log"); g6=$(pv 11 "截圖 C:/Users/x/a.png"); tk act "$v" 12 --agent far9/t9 >/dev/null 2>&1; g7=$(KIT_TAB=far9/t9 pv 12 "截圖 /far/x/a.png")
e0=$(tk act "$v" 13 done --proof " " 2>&1); q0=$?; n1=$(LC_ALL=C awk -F'\t' '$2 == "actdone"' "$TD/$v.tsv" | wc -l | tr -d ' ')
check "task act K done --proof: one sentence, a red or running commit, a file not there: 提醒 (says what counts), done anyway; a green commit, repo@sha, a file there, owner/repo#N, a URL, machine:/path, C:/path, another machine's file: nothing said; empty: usage" '[ $q1 = 0 ] &&
    case $v1 in "kit: 提醒（之後會擋下）：只寫一句話不算驗證："*"commit"*) true;; *) false;; esac && case $v2 in *"abc1234 CI 是紅的"*) true;; *) false;; esac &&
    case $v3 in *"77aa001 CI 還在跑（等它：--wait ci:77aa001）"*) true;; *) false;; esac && case $v4 in *"檔案找不到：$TK/nope.png"*) true;; *) false;; esac && case $v5 in *"只寫一句話不算驗證"*) true;; *) false;; esac &&
    [ -z "$g1$g2$g3$g4$g5$g6$g7" ] && [ $q0 -ne 0 ] && [ "$n1" = 12 ]'
check "task act K done --proof short of evidence: each 提醒 also counted in tasks/proof-warn.tsv (time, card, tab, what, the proof) to see before PROOF_BLOCK (#79)" '[ "$(LC_ALL=C awk -F"\t" -v c="$v" "\$2 == c" "$TD/proof-warn.tsv" | wc -l | tr -d " ")" = 5 ] && LC_ALL=C awk -F"\t" -v c="$v" "\$2 == c && \$5 == \"測過\"" "$TD/proof-warn.tsv" | grep -q "只寫一句話不算驗證"'
if [ -n "$PWSH" ]; then
    pw() { tp act "$v" "$1" done --proof "$2" 2>&1 >/dev/null; }
    w1=$(pw 14 測過); w2=$(pw 15 "跑了 abc1234"); w3=$(pw 16 "看 77aa001"); w4=$(pw 17 "截圖 $TK/nope.png"); y1=$(pw 18 "abc1234 紅是偶發，重跑 5e51a0f 綠"); y2=$(pw 19 "截圖（$TK/shot.png）"); y3=$(pw 20 "日誌 home:/x/y.log")
    n2=$(LC_ALL=C awk -F'\t' '$2 == "actdone"' "$TD/$v.tsv" | wc -l | tr -d ' ')
    check "kit.ps1 --proof evidence: the same" 'same "$w1" "$v1" && same "$w2" "$v2" && same "$w3" "$v3" && same "$w4" "$v4" && [ -z "$y1$y2$y3" ] && [ "$n2" = 19 ]'
fi
# ---------- kit pending add --default C [--after 24h]: no one answers by then, kit answers it (from auto); patrol and stopcheck --hook look (kit 0.32.11, kit api 1.57) ----------
PD2="$TK/conf/notes/pending"; tk_p() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" pending "$@" ); }
tk_p add --no-task t "驗收 A" --id dfa --keep --choice 通過 --choice 要改 --default 通過 --after 2m >/dev/null 2>&1; d0=$?
x1=$(tk_p add --no-task t x --id dfx --keep --choice a --default b 2>&1); y1=$?; x2=$(tk_p add --no-task t x --id dfx --keep --after 2h 2>&1); y2=$?; x3=$(tk_p add --no-task t x --id dfx --keep --choice a --default a --sign 2>&1); y3=$?; x4=$(tk_p add --no-task t x --id dfx --keep --choice a --default a --after 3d 2>&1); y4=$?
dj=$(tk_p --json 2>/dev/null); dl=$(tk_p 2>&1)
sed "s/^	auto	.*/	auto	1000/" "$PD2/dfa" > "$PD2/dfa.x" && mv "$PD2/dfa.x" "$PD2/dfa"; echo '{}' | tk stopcheck --hook >/dev/null 2>&1
check "pending add --default: the choice and its time kept, listed, in --json (default, auto_at ms); a default not a choice, --after alone, --sign, 3d: usage; its time come: stopcheck --hook answers it from auto (decisions.log), the item gone" '[ $d0 = 0 ] && [ $y1 -ne 0 ] && [ $y2 -ne 0 ] && [ $y3 -ne 0 ] && [ $y4 -ne 0 ] && [ ! -f "$PD2/dfx" ] &&
    printf "%s" "$dj" | mj /dev/stdin "import time; x=[p for p in d[\"pending\"] if p[\"id\"]==\"dfa\"][0]; assert x[\"default\"]==\"通過\" and 0 < x[\"auto_at\"] - time.time()*1000 <= 121000, x" &&
    printf "%s\n" "$dl" | grep -q "沒人按就照「通過」" && [ ! -f "$PD2/dfa" ] && tail -n 1 "$TK/conf/decisions.log" | awk -F"\t" "\$2 == \"dfa\" && \$4 == \"通過\" && \$10 == \"auto\" { f = 1 } END { exit !f }"'
# only jay himself answers these prefixes (home/t2, #95): real- key- secret- dbw- del- money- sec- need --sign
s1=$(tk_p add --no-task t "換真券商" --id real-broker --keep 2>&1); z1=$?; tk_p add --no-task t "換真券商" --id real-broker2 --keep --sign >/dev/null 2>&1; z2=$?; tk_p add --no-task t "一般的" --id realistic --keep >/dev/null 2>&1; z3=$?
check "pending add: a real-/key-/…- id without --sign: usage (what the prefixes are); with --sign: kept; realistic (no dash): kept" '[ $z1 -ne 0 ] && echo "$s1" | grep -q "real- 開頭的題目要站長本人答：加 --sign" && [ ! -f "$PD2/real-broker" ] && [ $z2 = 0 ] && [ -f "$PD2/real-broker2" ] && [ $z3 = 0 ]'
if [ -n "$PWSH" ]; then s2=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending add --no-task t "改防火牆" --id sec-fw --keep 2>&1); z4=$?
    check "kit.ps1 pending add: the same prefix rule" '[ $z4 -ne 0 ] && echo "$s2" | grep -q "sec- 開頭的題目要站長本人答：加 --sign" && [ ! -f "$PD2/sec-fw" ]'; fi
if [ -n "$PWSH" ]; then
    tk_p add --no-task t "驗收 B" --id dfb --keep --choice 通過 --choice 要改 --default 通過 >/dev/null 2>&1; a=$(tk_p --json 2>/dev/null); b=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending --json 2>/dev/null )
    sed "s/^	auto	.*/	auto	1000/" "$PD2/dfb" > "$PD2/dfb.x" && mv "$PD2/dfb.x" "$PD2/dfb"; echo '{}' | tp stopcheck --hook >/dev/null 2>&1
    check "kit.ps1 pending --default: the same JSON; stopcheck --hook answers it from auto" '[ -n "$a" ] && same "$a" "$b" && [ ! -f "$PD2/dfb" ] && tail -n 1 "$TK/conf/decisions.log" | awk -F"\t" "\$2 == \"dfb\" && \$10 == \"auto\" { f = 1 } END { exit !f }"'
fi
# ---------- each action now (state, who, since, wait, next, last) and the card's stuck (kit 0.32.12, kit api 1.58; #93) ----------
z=$(tk new "現在" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
tk act "$z" "一" --agent qa >/dev/null 2>&1; tk act "$z" "二" --agent dev --after 1 >/dev/null 2>&1; tk act "$z" "三" --agent ops --wait ci:abd9e01 --eta 40 >/dev/null 2>&1
tk act "$z" "四" --agent far9/t9 >/dev/null 2>&1; ( cd "$W" && KIT_TAB=far9/t9 AGENTKIT_CONFIG="$TK/conf" "$KIT" task say "$z" "四在做" ) >/dev/null 2>&1
n0=$(tk show "$z" --json 2>/dev/null); tk act "$z" 1 done --proof "#1 測" >/dev/null 2>&1; n1=$(tk show "$z" --json 2>/dev/null)
check "task show --json: acts[].now (idle, waiting on an action before it or its --wait with next, doing once its owner said something), stuck: its first action not moving; done: stuck moves on" 'printf "%s" "$n0" | mj /dev/stdin "
s=[a[\"now\"][\"state\"] for a in d[\"acts\"]]; assert s==[\"idle\",\"waiting\",\"waiting\",\"doing\"], s
a=d[\"acts\"]; assert a[1][\"now\"][\"wait\"]==\"after:#1\" and a[2][\"now\"][\"wait\"]==\"ci:abd9e01\" and a[2][\"now\"][\"next\"]==a[2][\"wait\"][\"eta\"], a[2]
assert a[3][\"now\"][\"who\"]==\"far9/t9\" and a[3][\"now\"][\"last\"][\"text\"]==\"四在做\" and a[0][\"now\"][\"last\"] is None
assert d[\"stuck\"].startswith(\"行動 #1 還沒動（qa，\"), d[\"stuck\"]" && printf "%s" "$n1" | mj /dev/stdin "
assert d[\"acts\"][0][\"now\"][\"state\"]==\"done\" and d[\"acts\"][1][\"now\"][\"state\"]==\"idle\" and d[\"stuck\"].startswith(\"行動 #2 還沒動（dev，\"), d[\"stuck\"]"'
tk act "$z" "五" --agent qa2 >/dev/null 2>&1; pj=$( cd "$W" && TASK_ACTIDLE=0 AGENTKIT_CONFIG="$TK/conf" "$KIT" office patrol --json 2>/dev/null )
check "office patrol: an action given and not moved for 30 min (TASK_ACTIDLE): act, 行動 #k 派了還沒動, to whose it is; one after others not done: not this one" 'printf "%s" "$pj" | mj /dev/stdin "x=[s for s in d[\"stuck\"] if s[\"id\"]==$z and s[\"why\"]==\"act\"]; assert [s[\"text\"] for s in x]==[\"五\"], x"'
if [ -n "$PWSH" ]; then a=$(tk show "$z" --json 2>/dev/null); b=$(tp show "$z" --json 2>/dev/null); pk=$( cd "$W" && TASK_ACTIDLE=0 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol --json 2>/dev/null )
    check "kit.ps1 acts[].now, stuck, patrol act idle: the same" '[ -n "$a" ] && same "$a" "$b" && same "$pj" "$pk"'; fi
# ---------- --wait deploy:N: woken by kit event pr N deployed only, not by its CI or merge (qt-app #50 #134) ----------
dp=$(tk new "上線後驗" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$dp" "合併後" --agent dev --wait pr:4401 >/dev/null 2>&1; tk act "$dp" "上線後" --agent dev --wait deploy:4401 >/dev/null 2>&1
ev "$KIT" event pr 4401 merged >/dev/null 2>&1; m1=$(grep -c "	met	" "$TD/$dp.tsv"); ev "$KIT" event pr 4401 deployed --note "批次 #9" >/dev/null 2>&1
check "--wait deploy:N: pr merged wakes pr:N, not deploy:N; pr deployed wakes deploy:N (with the note), no second notice on the card" '[ "$m1" = 1 ] && grep -q "	met	.*	批次 #9	2|deployed$" "$TD/$dp.tsv" && ! grep -q "沒有行動在等" "$TD/$dp.tsv"'
if [ -n "$PWSH" ]; then dq=$(tk new "PS 上線後驗" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$dq" "上線後" --agent dev --wait deploy:4402 >/dev/null 2>&1
    ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" event pr 4402 deployed ) >/dev/null 2>&1
    check "kit.ps1 event pr N deployed: deploy:N woken" 'grep -q "	met	.*	1|deployed$" "$TD/$dq.tsv"'; fi
# ---------- an agent's word on a card no one took: to the tab that opened it (else the supervisor), not to no one (t18, #105) ----------
nq=$( cd "$W" && HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" "$KIT" task new "沒人接的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); : > "$FHC/log"
PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 tk say "$nq" "這張誰接？" >/dev/null 2>&1; n1=$(cat "$FHC/log"); : > "$FHC/log"
PATH="$FHC:$PATH" HC_TERMINAL_ID=t8 tk say "$nq" "我自己記一下" >/dev/null 2>&1; n2=$(cat "$FHC/log"); : > "$FHC/log"
[ -z "$PWSH" ] || ( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task say "$nq" "PS 也問" ) >/dev/null 2>&1; n3=$(cat "$FHC/log")
check "task say on a card no one took: to the tab that opened it; its own word: not to itself" 'printf "%s\n" "$n1" | grep -q " t8 \[#[^ ]* #$nq\] 這張誰接？" && ! printf "%s\n" "$n2" | grep -q " t8 "'
[ -z "$PWSH" ] || check "kit.ps1 task say on a card no one took: the same" 'printf "%s\n" "$n3" | grep -q " t8 \[#[^ ]* #$nq\] PS 也問"'
# ---------- task done while an action is not done (another tab's waiting for an event, its own, one not waiting): refused, nothing would wake it; --all closes (qt-app #87, #152) ----------
dz=$(tk new "還在等上線" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$dz" >/dev/null 2>&1
tk act "$dz" "上線後驗" --agent qa --wait pr:77 >/dev/null 2>&1; tk act "$dz" "自己的" --agent dev --wait pr:78 >/dev/null 2>&1; tk act "$dz" "沒在等的" --agent qa >/dev/null 2>&1
z1=$(HC_TERMINAL_ID=t7 tk done "$dz" "好" --proof "測過 #1" 2>&1); y1=$?; z2=""; [ -z "$PWSH" ] || z2=$( cd "$W" && HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task done "$dz" "好" --proof "測過 #1" 2>&1)
HC_TERMINAL_ID=t8 tk act "$dz" 1 done --proof "驗過 #1" >/dev/null 2>&1; z3=$(HC_TERMINAL_ID=t7 tk done "$dz" "好" --proof "測過 #1" 2>&1); y2=$?
z4=$(HC_TERMINAL_ID=t7 tk done "$dz" "好" --proof "測過 #1" --all 2>&1); y3=$?
check "task done: any action not done (another tab's waiting, its own, one not waiting): refused (which, who, what it waits for), not done; one done: the rest still; --all: closed, the rest said" '[ $y1 -ne 0 ] && echo "$z1" | grep -qF "任務 #$dz 還有沒做完的行動：#1 上線後驗（qa，等 pr:77）、#2 自己的（dev，等 pr:78）、#3 沒在等的（qa）。先標做完" && [ $y2 -ne 0 ] && echo "$z3" | grep -qF "還有沒做完的行動：#2 自己的（dev，等 pr:78）、#3 沒在等的（qa）。" && echo "$z3" | grep -qF "加 --all 一起關" && [ $y3 = 0 ] && [ "$(grep -c "	done	" "$TD/$dz.tsv")" = 1 ] && echo "$z4" | grep -qxF "沒做完的行動跟著關了（不會再叫醒、不會再列）：#2 自己的（dev，等 pr:78）、#3 沒在等的（qa）"'
[ -z "$PWSH" ] || check "kit.ps1 task done: the same refusal" 'same "$z2" "$z1"'
# ---------- one card for one thing: adding past TASK_ACTMANY open actions reminds to open a new card (#90) ----------
y=$(tk new "大雜燴" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); for i in 1 2; do tk act "$y" "事 $i" >/dev/null 2>&1; done
w2=$(TASK_ACTMANY=2 tk act "$y" "事 3" 2>&1 >/dev/null); tk act "$y" 1 done --proof "x: #1" >/dev/null 2>&1; w3=$(TASK_ACTMANY=3 tk act "$y" "事 4" 2>&1 >/dev/null)
check "task act: more open actions than TASK_ACTMANY: reminded to open a new card; a done one not counted" 'echo "$w2" | grep -q "已有 3 個沒做完的行動；跟這張卡不同的事，請 kit task new" && [ -z "$w3" ]'
if [ -n "$PWSH" ]; then w4=$(TASK_ACTMANY=2 tp act "$y" "事 5" 2>&1 >/dev/null); check "kit.ps1 task act: the same reminder" 'echo "$w4" | grep -q "已有 4 個沒做完的行動；跟這張卡不同的事，請 kit task new"'; fi
# a question kept with --task answered: the card's takers and the ones with an action on it hear the answer and where it was given, not only the one who asked (home/t2, #95)
pq() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" pending "$@" ); }   # (pk is the PS stopcheck by now)
pc=$(tk new "答了要知道" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$pc" "等答案再合" --agent qa >/dev/null 2>&1; pch=$(tk show "$pc" --json 2>/dev/null | mj /dev/stdin "print(d[\"channel\"])")
HC_TERMINAL_ID=t7 pq add --keep --id pc1 --task "$pc" "要你確認：紙上帳本" >/dev/null 2>&1; : > "$FHC/log"
PATH="$FHC:$PATH" pq answer pc1 "可以" --from desktop >/dev/null 2>&1
check "pending answer with --task: the one with an action on the card hears it (the answer, desktop, the question), keyed; the one who asked: as before" 'grep -qF " t8 [#$pch #$pc] 站長答了 pc1：「可以」（在 desktop 答的；題目：要你確認：紙上帳本）" "$FHC/log" && grep -q "key task:$pc:answer:pc1 t8" "$FHC/log" && grep -qF "t7 [你的回答] 要你確認：紙上帳本：可以" "$FHC/log"'
if [ -n "$PWSH" ]; then
    HC_TERMINAL_ID=t7 pq add --keep --id pc2 --task "$pc" "要你確認：PS" >/dev/null 2>&1; : > "$FHC/log"
    ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending answer pc2 "好" --from phone ) >/dev/null 2>&1
    check "kit.ps1 pending answer with --task: the same" 'grep -qF " t8 [#$pch #$pc] 站長答了 pc2：「好」（在 phone 答的；題目：要你確認：PS）" "$FHC/log"'
fi
# ---------- <this machine>/<tab> is that tab here (#152: an action for <this machine>/<tab> was "unreachable"); a done card's channel post: no one's to answer ----------
printf 'machine=store\n' >> "$TK/conf/office.conf"   # (this machine, as hc elsewhere names it)
ad=$(tk new "本機位址" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$ad" "給本機" --agent store/t8 >/dev/null 2>&1; tk act "$ad" "給別台" --agent far1/t5 >/dev/null 2>&1
check "act --agent <this machine>/<tab>: kept as the tab here; another machine's: as written" '[ "$(grep "	act	" "$TD/$ad.tsv" | cut -f6)" = "$(printf "|t8\n|far1/t5")" ]'
[ -z "$PWSH" ] || { tp act "$ad" "PS 給本機" --agent store/t8 >/dev/null 2>&1; check "kit.ps1 act --agent <this machine>/<tab>: the same" '[ "$(grep "	act	" "$TD/$ad.tsv" | tail -n 1 | cut -f6)" = "|t8" ]'; }
{ grep -v '^machine=store$' "$TK/conf/office.conf" || :; } > "$TK/oc.x"; cat "$TK/oc.x" > "$TK/conf/office.conf"
cd1=$(tk new "做完的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); cd2=$(tk new "還沒做完" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk done "$cd1" "好" --proof "測過 #1" >/dev/null 2>&1
mkdir -p "$TK/conf/notes/channels"; printf '1000\tsay\tboss\tt4\t[#oldch #%s] 開工：做完的\t\n1001\tsay\tboss\tt4\t[#oldch #%s] 開工：還沒做完\t\n' "$cd1" "$cd2" > "$TK/conf/notes/channels/oldch.tsv"
pj=$(ev "$KIT" office patrol --json 2>/dev/null); pk2=""; [ -z "$PWSH" ] || pk2=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol --json 2>/dev/null )
check "patrol: a channel post of a card done: not stuck; of one not done: stuck" 'printf "%s" "$pj" | mj /dev/stdin "c=[x[\"msg\"] for x in d[\"stuck\"] if x[\"why\"]==\"channel\" and x[\"channel\"]==\"oldch\"]; assert c==[2], c"'
[ -z "$PWSH" ] || check "kit.ps1 patrol: the same channel posts" 'printf "%s" "$pk2" | mj /dev/stdin "c=[x[\"msg\"] for x in d[\"stuck\"] if x[\"why\"]==\"channel\" and x[\"channel\"]==\"oldch\"]; assert c==[2], c"'
# ---------- an hc message naming a card, as the tab that got it reads it: kept on that card from who sent it (#152: decisions crossed in hc) ----------
hn=$(tk new "誰寫" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); hch=$(tk show "$hn" --json 2>/dev/null | mj /dev/stdin "print(d[\"channel\"])")
python3 -c 'import json,sys; print(json.dumps({"session_id": "s", "prompt": "<hc from=\"t7\">[#%s #%s] 定案：t8 寫\n第二行</hc>\n<hc from=\"t9\">沒有卡的</hc>" % (sys.argv[1], sys.argv[2])}, ensure_ascii=False))' "$hch" "$hn" |
    ( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" "$KIT" handoff-hook ) >/dev/null 2>&1; : > "$FHC/log"
for _ in 1 2 3 4 5 6 7 8 9 10; do grep -q "	hc	" "$TD/$hn.tsv" && break; sleep 0.5; done; sleep 0.5
check "handoff-hook: an hc message naming a card kept there (hc line: the tab that got it, from whom), one line; one with no card: not; sent to no one; show: from → to" '[ "$(grep -c "	hc	" "$TD/$hn.tsv")" = 1 ] && grep -q "	hc	qa	t8	\[#$hch #$hn\] 定案：t8 寫 第二行	t7$" "$TD/$hn.tsv" && [ ! -s "$FHC/log" ] && tk show "$hn" 2>/dev/null | grep -q " t7 → t8（hc）：\[#$hch #$hn\] 定案：t8 寫 第二行$"'
[ -z "$PWSH" ] || { python3 -c 'import json,sys; print(json.dumps({"session_id": "s", "prompt": "<hc from=\"t7\">[#%s #%s] PS 定案</hc>" % (sys.argv[1], sys.argv[2])}, ensure_ascii=False))' "$hch" "$hn" |
    ( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" handoff-hook ) >/dev/null 2>&1
    for _ in 1 2 3 4 5 6 7 8 9 10 11 12; do grep -q "	hc	.*PS 定案" "$TD/$hn.tsv" && break; sleep 0.5; done
    a=$(tk show "$hn" 2>&1); b=$(tp show "$hn" 2>&1)
    check "kit.ps1 handoff-hook: the same hc line; show: the same" 'grep -q "	hc	qa	t8	\[#$hch #$hn\] PS 定案	t7$" "$TD/$hn.tsv" && same "$a" "$b"'; }
# ---------- CI tested older commits in a newer run: kit event ci --covers; a sub-agent done: kit subagent-hook (SubagentStop); hc send with no card: [無卡] (kit 0.32.14, #152) ----------
mkdir -p "$TK/conf/tabs/t61" "$TK/conf/tabs/t62" "$TK/conf/tabs/t63"; printf 'agent\tdev61\n' > "$TK/conf/tabs/t61/tab.tsv"; printf 'agent\tdev62\n' > "$TK/conf/tabs/t62/tab.tsv"; printf 'agent\tdev63\n' > "$TK/conf/tabs/t63/tab.tsv"
cv=$(tk new "併進別輪" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
tk act "$cv" "舊的綠了就合" --agent dev61 --wait ci:c0c0aaa1 >/dev/null 2>&1; tk act "$cv" "新的綠了就發" --agent dev61 --wait ci:c0c0bbb2 >/dev/null 2>&1; tk act "$cv" "沒併進的" --agent dev61 --wait ci:c0c0ccc3 >/dev/null 2>&1
: > "$FHC/log"; o1=$(PATH="$FHC:$PATH" ev "$KIT" event ci c0c0bbb2 ok --covers C0C0AAA1,c0c0bbb2 --json 2>/dev/null)
o2=$(ev "$KIT" event pr 7 ok --covers c0c0aaa1 2>&1); r2=$?; o3=$(ev "$KIT" event ci c0c0bbb2 ok --covers "c0c0aaa1 x" 2>&1); r3=$?
check "event ci --covers: who waits for an older sha tested in this run is woken too, by this run's result (one message, each action once); one not covered still waits; --covers only for ci, shas only (usage)" 'printf "%s" "$o1" | mj /dev/stdin "assert sorted(m[\"k\"] for m in d[\"matched\"])==[1,2], d" && [ "$(grep -c "	met	" "$TD/$cv.tsv")" = 2 ] && grep -qF "等的事到了：ci c0c0bbb 綠（一起測了 c0c0aaa、c0c0bbb）" "$FHC/log" && [ "$(grep -c "等的事到了" "$FHC/log")" = 1 ] && [ $r2 -ne 0 ] && echo "$o2" | grep -q "只給 ci" && [ $r3 -ne 0 ] && echo "$o3" | grep -q "covers"'
if [ -n "$PWSH" ]; then
    cw=$(tk new "PS 併進別輪" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
    tk act "$cw" "舊的" --agent dev61 --wait ci:d0d0aaa1 >/dev/null 2>&1; tk act "$cw" "新的" --agent dev61 --wait ci:d0d0bbb2 >/dev/null 2>&1; tk act "$cw" "沒併進的" --agent dev61 --wait ci:d0d0ccc3 >/dev/null 2>&1
    : > "$FHC/log"; p1=$(PATH="$FHC:$PATH" ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" event ci d0d0bbb2 ok --covers D0D0AAA1,d0d0bbb2 --json 2>/dev/null)
    p2=$(ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" event pr 7 ok --covers d0d0aaa1 2>&1); q2=$?; p3=$(ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" event ci d0d0bbb2 ok --covers "d0d0aaa1 x" 2>&1); q3=$?
    check "kit.ps1 event ci --covers: the same" 'printf "%s" "$p1" | mj /dev/stdin "assert sorted(m[\"k\"] for m in d[\"matched\"])==[1,2], d" && [ "$(grep -c "	met	" "$TD/$cw.tsv")" = 2 ] && grep -qF "等的事到了：ci d0d0bbb 綠（一起測了 d0d0aaa、d0d0bbb）" "$FHC/log" && [ "$(grep -c "等的事到了" "$FHC/log")" = 1 ] && [ $q2 -ne 0 ] && echo "$p2" | grep -q "只給 ci" && [ $q3 -ne 0 ] && echo "$p3" | grep -q "covers"'
fi
sa=$(tk new "等子 agent" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$sa" "子 agent 做完就整合" --agent dev61 --wait on:subagent-a018f326452274b7e >/dev/null 2>&1
n0=$(cat "$TD/events.tsv" 2>/dev/null | wc -l | tr -d ' '); o1=$(printf '{"session_id":"s","hook_event_name":"SubagentStop","agent_id":"zz9","agent_type":"Explore"}' | ev "$KIT" subagent-hook 2>&1); n1=$(cat "$TD/events.tsv" 2>/dev/null | wc -l | tr -d ' ')
: > "$FHC/log"; o2=$(printf '{"session_id":"s","hook_event_name":"SubagentStop","stop_hook_active":false,"agent_id":"A018F326452274B7E","agent_type":"general-purpose","last_assistant_message":"\\"agent_id\\": \\"x\\""}' | PATH="$FHC:$PATH" ev "$KIT" subagent-hook 2>&1)
check "subagent-hook (SubagentStop): kit event on subagent-<agent_id, lowercase> done: the action waiting for it woken; prints nothing; no one waits: not even kept" '[ -z "$o1" ] && [ -z "$o2" ] && [ "$n0" = "$n1" ] && grep -q "	met	" "$TD/$sa.tsv" && grep -qF "等的事到了：on subagent-a018f326452274b7e done（general-purpose）" "$FHC/log"'
if [ -n "$PWSH" ]; then
    sb=$(tk new "PS 等子 agent" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$sb" "做完就整合" --agent dev61 --wait on:subagent-b2 >/dev/null 2>&1
    n0=$(cat "$TD/events.tsv" | wc -l | tr -d ' '); p1=$(printf '{"agent_id":"zz9"}' | ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" subagent-hook 2>&1); n1=$(cat "$TD/events.tsv" | wc -l | tr -d ' ')
    : > "$FHC/log"; p2=$(printf '{"agent_id":"B2","agent_type":"Plan"}' | PATH="$FHC:$PATH" ev "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" subagent-hook 2>&1)
    check "kit.ps1 subagent-hook: the same" '[ -z "$p1" ] && [ -z "$p2" ] && same "$n0" "$n1" && grep -q "	met	" "$TD/$sb.tsv" && grep -qF "等的事到了：on subagent-b2 done（Plan）" "$FHC/log"'
fi
nk=$(tk new "一張就好" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t66 tk take "$nk" >/dev/null 2>&1; nkc=$(tk show "$nk" --json 2>/dev/null | mj /dev/stdin "print(d[\"channel\"])")
s2c() { printf '{"tool_name":"Bash","tool_input":{"command":%s}}' "$(python3 -c 'import json,sys;print(json.dumps(sys.argv[1], ensure_ascii=False))' "$2")" | ( cd "$W" && HC_TERMINAL_ID=$1 AGENTKIT_CONFIG="$TK/conf" $3 task sendcheck ${4:---hook} ); }
s1=$(s2c t66 'hc send t2 "[#'"$nkc"'] 收到"' "$KIT"); s2=$(s2c t66 'hc send t2 "[無卡] 午餐"' "$KIT"); s3=$(s2c t66 'hc send t2 "[無卡] 午餐"' "$KIT" --deny); s4=$(s2c t67 'hc send t2 "[無卡] 午餐"' "$KIT")
s5=$(s2c t66 'hc send t2 "午餐"' "$KIT"); s6=$(s2c t67 'hc send t2 "午餐"' "$KIT")
check "task sendcheck: one card, [#channel] only: let through, no card number put in; [無卡] at the start: let through (--hook, --deny, a tab with no card); without: the card put in; no card: told about [無卡]" '[ -z "$s1" ] && [ -z "$s2" ] && [ -z "$s3" ] && [ -z "$s4" ] && printf "%s" "$s5" | mj /dev/stdin "assert \"[#$nkc #$nk] 午餐\" in d[\"hookSpecificOutput\"][\"updatedInput\"][\"command\"], d" && printf "%s" "$s6" | mj /dev/stdin "assert \"[無卡]\" in d[\"hookSpecificOutput\"][\"permissionDecisionReason\"], d"'
if [ -n "$PWSH" ]; then
    PSK="$PWSH -NoProfile -File $HERE/../windows/kit.ps1"
    a1=$(s2c t66 'hc send t2 "[#'"$nkc"'] 收到"' "$PSK"); a2=$(s2c t66 'hc send t2 "[無卡] 午餐"' "$PSK"); a3=$(s2c t66 'hc send t2 "[無卡] 午餐"' "$PSK" --deny); a4=$(s2c t67 'hc send t2 "[無卡] 午餐"' "$PSK"); a6=$(s2c t67 'hc send t2 "午餐"' "$PSK")
    check "kit.ps1 task sendcheck: [#channel], [無卡]: the same" '[ -z "$a1" ] && [ -z "$a2" ] && [ -z "$a3" ] && [ -z "$a4" ] && same "$a6" "$s6"'
fi
# ---------- act: the same words open on the card: reminded, added still; act N K words: usage; a reply goes to who spoke last too; done --all (#152 actions 14-17) ----------
du=$(tk new "重複的行動" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk act "$du" "修 parser，加測試" >/dev/null 2>&1
w1=$(tk act "$du" "修 parser 加測試。" 2>&1 >/dev/null); w2=$(tk act "$du" "修 parser 加測試 2" 2>&1 >/dev/null)
HC_TERMINAL_ID=t7 tk act "$du" 1 done --proof "測過 #1" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk act "$du" 2 done --proof "測過 #1" >/dev/null 2>&1; w3=$(tk act "$du" "修 parser 加測試" 2>&1 >/dev/null)
check "act: the same words (spaces, punctuation aside) open on the card: reminded which and whose, added still; other digits, done ones: not" 'echo "$w1" | grep -qxF "kit: 提醒：任務 #$du 的行動 #1 已經有了（dev 的），一樣的事不用再開；還是記下了" && [ -z "$w2" ] && [ -z "$w3" ] && [ "$(grep -c "	act	" "$TD/$du.tsv")" = 4 ]'
[ -z "$PWSH" ] || { w4=$(tp act "$du" "修 parser　加測試" 2>&1 >/dev/null); check "kit.ps1 act: the same reminder" '[ "$w4" = "kit: 提醒：任務 #$du 的行動 #4 已經有了（沒指定給誰 的），一樣的事不用再開；還是記下了" ]'; }
n0=$(wc -l < "$TD/$du.tsv"); e1=$(tk act "$du" 4 補一句 2>&1); r1=$?; tk act "$du" 9 個檔案要改 >/dev/null 2>&1; r2=$?
check "act N K words (K an action there): usage, says the right use, nothing written; digits not an action there: the words of a new one" '[ $r1 -ne 0 ] && case $e1 in *"行動 #4 已經有了：kit task act $du 4 後面只能接 done --proof"*"整句加引號"*) true;; *) false;; esac && [ "$(tail -n 1 "$TD/$du.tsv" | cut -f2,5)" = "$(printf "act\t9 個檔案要改")" ] && [ $r2 = 0 ] && [ "$(wc -l < "$TD/$du.tsv" | tr -d " ")" = $((n0 + 1)) ]'
[ -z "$PWSH" ] || { e2=$(tp act "$du" 4 補一句 2>&1); check "kit.ps1 act N K words: the same error" 'same "$e2" "$e1" && [ "$(wc -l < "$TD/$du.tsv" | tr -d " ")" = $((n0 + 1)) ]'; }
rq=$(tk new "誰問的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$rq" >/dev/null 2>&1
HC_TERMINAL_ID=t8 tk say "$rq" "這要怎麼做？" >/dev/null 2>&1; : > "$FHC/log"; PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 tk say "$rq" --kind reply "照 A 做" >/dev/null 2>&1; q1=$(cat "$FHC/log")
tk say "$rq" "站長也問" >/dev/null 2>&1; : > "$FHC/log"; PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 tk say "$rq" --kind reply "好" >/dev/null 2>&1; q2=$(cat "$FHC/log")
check "say --kind reply: to the tab that spoke last on the card too (not only the taker); the last one you (no tab): no one more" 'printf "%s\n" "$q1" | grep -qE " t8 \[#[^ ]* #$rq\] 照 A 做$" && [ "$(printf "%s\n" "$q1" | grep -c "^send ")" = 1 ] && ! printf "%s\n" "$q2" | grep -q "^send "'
[ -z "$PWSH" ] || { HC_TERMINAL_ID=t8 tk say "$rq" "PS 再問" >/dev/null 2>&1; : > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task say "$rq" --kind reply "PS 照 B" ) >/dev/null 2>&1
    check "kit.ps1 say --kind reply: the same" 'grep -qE " t8 \[#[^ ]* #$rq\] PS 照 B$" "$FHC/log"'; }
if [ -n "$PWSH" ]; then
    da=$(tk new "PS 全關" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk act "$da" "一件" >/dev/null 2>&1
    a=$(tk done "$da" "好" --proof "測過 #1" 2>&1); b=$(tp done "$da" "好" --proof "測過 #1" 2>&1); r1=$?; c=$(tp done "$da" "好" --proof "測過 #1" --all 2>&1); r2=$?
    check "kit.ps1 task done: the same refusal; --all: closed, the same words" '[ -n "$a" ] && same "$a" "$b" && [ $r1 -ne 0 ] && [ $r2 = 0 ] && [ "$c" = "$(printf "任務 #%s 做完了，記下了下次怎麼改\n沒做完的行動跟著關了（不會再叫醒、不會再列）：#1 一件（dev）" "$da")" ]'
fi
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
rv0=$(printf "%s\n" "記在任務 #1 了（送給 t31）" "記下審查：abcdef12 給過 → 叫醒 rv（行動 1）" "記在任務 #2 了（送給 t31）" "記下審查：abcdef12 要改 → 叫醒 rv（行動 1）" "記在任務 #3 了（送給 t31）" "記在任務 #4 了（送給 t31）" "記在任務 #4 了（送給 t31）" "記在任務 #4 了（送給 t31）" "記在任務 #5 了" "記下審查：abcdef12 給過 → 叫醒 rv（行動 1）" "記在任務 #6 了（送給 t31）" "記在任務 #7 了" "{\"id\":8,\"kind\":\"reply\",\"sent\":true,\"to\":[\"t31\"],\"asked\":null,\"auto_act\":null}" "記在任務 #1 了（送給 t31）" "1 met 1|ok" "1 reviewed abcdef1234" "2 met 1|fail" "5 met 1|ok" "5 reviewed abcdef1234" "6 reviewed abcdef1234" "8 met 1|ok" "8 reviewed abcdef1234" "review	abcdef1234	ok	abcdef12 給過，可以發	rvw" "review	abcdef1234	fail	ABCDEF12 要改：少了測試	rvw" "review	abcdef1234	ok	[#x #5] abcdef1234 lgtm	rvw" "review	abcdef1234	ok	abcdef12 給過	rvw")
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
      "$@" task show 5 --json 2>/dev/null | mj /dev/stdin "print(d[\"for_you\"], d[\"for_you_why\"], \",\".join(list(d)[18:21]))"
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
kit: 不對的鍵：pr:3@next（ci、scratch、review：7 到 40 位的 sha，或檔案的整串 sha256（64 位）；pr、deploy：PR 號碼；ask：kit pending 的名字、agent、格子或 <機器>/<格>；on：小寫英文字母、數字、-，最多 40 個字；act：<卡>#<行動>（同一張卡 #<行動>）；time：HH:MM、明天 HH:MM、12/10 HH:MM、2026-12-10 HH:MM 或 Unix 秒）
rc=1
before: met	設等待前就到了：ci def5678 紅（HH:MM）	3|fail
met	設等待前就到了：ci def5678 紅（HH:MM）	3|fail
met		1|ok
met		2|ok
EOF
)"'
if [ -n "$PWSH" ]; then r2=$(rr "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 #261 rerun wait, @next: the same" 'same "$r1" "$r2"'; fi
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
      KIT_TAB=t2 "$@" task say 1 "平板也好了" --to t1 >/dev/null 2>&1; mt to-waiter ) }
o8=$(e8 "$KIT")
check "ask:<cell>: not met by that cell closing its own action, nor a reply with neither --answers nor --to; met by --answers K, --to the action's owner or who set the wait (#152 action 64)" '[ "$o8" = "$(printf "%s\n" "done: " "progress: " "answers: 2|answered " "to-owner: 2|answered 4|answered " "to-waiter: 2|answered 4|answered 3|answered ")" ] || { printf "%s\n" "$o8" >&2; false; }'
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

finish
