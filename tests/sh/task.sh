#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
task_setup   # (the cards, the fake hc, tk and tp: tests/lib.sh; tests/sh/task2.sh … task12.sh have the rest, each from its own cards)
# ---------- kit task: a task card the agents (and you) work on together (kit 0.23.0, kit api 1.28; 0.24.0, 1.29; 0.25.0, 1.30; 0.27.0, 1.32) ----------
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
check "task set: a state, a wrong state, channel name, too long, other fields refused" '[ $r1 -eq 0 ] && [ "$o1" = "任務 #1 的 state 改成：review" ] && [ $r2 -ne 0 ] && echo "$o2" | grep -q "狀態只能是" && [ $r3 -ne 0 ] && echo "$o3" | grep -q 頻道名稱 && [ $r4 -ne 0 ] && echo "$o4" | grep -q "\"code\": \"too-long\"" && [ $r5 -ne 0 ] && echo "$o5" | grep -q 用法'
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
check "task new --to: that agent and its bound tab; status --json: a private one's title hidden, no last" '[ "$out" = "開了任務 #3：私事" ] && [ "$(awk -F"\t" "\$1 == \"task\" { print \$2 }" "$TK/conf/tabs/t8/tab.tsv")" = 3 ] && mj "$TK/st.json" "t=d[\"tasks\"]; assert [x[\"id\"] for x in t]==[3,2,1] and all(list(x)==[k for k in $CARD if k!=\"level\"] for x in t); p=t[0]; assert p[\"title\"]==\"（私人）\" and p[\"last\"] is None and p[\"said\"] is None and p[\"private\"] is True and p[\"agents\"]==[\"qa\"] and p[\"tabs\"]==[\"t8\"] and p[\"channel\"]==\"home\"; assert t[2][\"last\"][\"text\"]==\"qa 看一下\" and t[2][\"last\"][\"extra\"]==\"qa\""'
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
if [ -n "$PWSH" ]; then a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json --fields pending 2>/dev/null | grep -v '"at"'); b=$(AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" status --json --fields pending 2>/dev/null | grep -v '"at"')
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
check "task show --json, status --json: acts after asks (status: none for a private one)" 'tk show 1 --json 2>/dev/null | mj /dev/stdin "a=d[\"acts\"]; assert list(d)[13:15]==[\"asks\",\"acts\"] and all(list(x)==$ACT for x in a) and [x[\"done\"] for x in a]==[True,True,True,False,False] and a[2][\"after\"]==[1,2] and a[0][\"after\"]==[] and [x[\"agent\"] for x in a]==[\"qa\",\"dev\",\"dev\",\"qa\",\"nobody\"] and a[0][\"at\"]>1e12 and d[\"thread\"][-1][\"kind\"]==\"notice\"" && AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "t={x[\"id\"]: x for x in d[\"tasks\"]}; assert len(t[1][\"acts\"])==5 and t[3][\"acts\"]==[]" && tk show 3 --json 2>/dev/null | mj /dev/stdin "assert [x[\"text\"] for x in d[\"acts\"]]==[\"私下做\"] and d[\"acts\"][0][\"agent\"] is None"'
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
check "task show --json: meets after acts; replies: the agents asked that said a reply after it (each once; a patrol line not)" 'printf "%s" "$out" | mj /dev/stdin "m=d[\"meets\"]; assert list(d)[14:16]==[\"acts\",\"meets\"] and all(list(x)==$MEET for x in m) and m[0][\"at\"]>1e12 and [(x[\"m\"],x[\"topic\"],x[\"with\"],x[\"open\"],x[\"replies\"]) for x in m]==[(1,\"用 A 還是 B？\",[\"qa\",\"dev\",\"nobody\"],True,1),(2,\"-x 要不要\",[\"dev\"],True,0)], m"'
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
check "api: 1.69" '[ "$(kit api)" = 1.69 ]'
if [ -n "$PWSH" ]; then
    for c in "list" "list --all" "list --json" "list --all --find parser --json" "show 1" "show 1 --json" "show 2" "show 3 --json" "act 1 2 done --proof 測過#1 --json" "act 1 7 done --proof 測過#1 --json" "act 1 x --after 6 --json" "act 1 x --after 9" "meet 1 --close x --json" "meet 1 --with Bad x" "meet 1 --with a,b,c,d,e,f,g x --json" "meet 1 --with a,,b x" "meet 1 x"; do
        # shellcheck disable=SC2086
        a=$(tk $c 2>&1); b=$(tp $c 2>&1)
        check "kit.ps1 task $c: the same as kit" '[ -n "$a" ] && same "$a" "$b"'
    done
    a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$TK/conf" kps status --json 2>/dev/null | at0)
    check "kit.ps1 status --json: the same tasks" '[ -n "$a" ] && same "$a" "$b"'
    a=$( ( cd "$W" && CODEX_THREAD_ID=th1 AGENTKIT_CONFIG="$TK/conf" "$KIT" note --json ) 2>/dev/null); b=$( ( cd "$W" && CODEX_THREAD_ID=th1 AGENTKIT_CONFIG="$TK/conf" kps note --json ) 2>/dev/null)
    check "kit.ps1 note --json: the same task (the tab's now)" '[ -n "$a" ] && same "$a" "$b"'
    out=$( ( cd "$W" && CODEX_THREAD_ID=th2 HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" kps note --json --task 1 "PS 的進度" ) 2>/dev/null)
    ( cd "$W" && HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" kps pending add --no-task t --keep --id p1 "PS 問的" ) >/dev/null 2>&1
    o2=$(tk show 3 --json 2>/dev/null)
    check "kit.ps1 note --task, pending add: a note line, an ask line (the tab's task), the same files kit reads" 'printf "%s" "$out" | mj /dev/stdin "assert list(d)[-1]==\"task\" and d[\"task\"]==1" && grep -q "	note	qa	t8	PS 的進度	$" "$TD/1.tsv" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"asks\"]==[\"a2\",\"p1\"]" && AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "assert [x[\"task\"] for x in d[\"pending\"] if x[\"id\"]==\"p1\"]==[3]"'
    ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" kps pending answer p1 "PS 答的" ) >/dev/null 2>&1
    check "kit.ps1 pending answer: an answer line, not in asks" 'grep -q "	answer	.*	PS 答的	p1$" "$TD/3.tsv" && tk show 3 --json 2>/dev/null | mj /dev/stdin "assert d[\"asks\"]==[\"a2\"]"'
    a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$TK/conf" kps status --json 2>/dev/null | at0)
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
    a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$TK/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$TK/conf" kps status --json 2>/dev/null | at0)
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

finish
