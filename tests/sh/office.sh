#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
cd "$T"
export TASK_ACTMANY=1000   # cards here gather many actions; the reminder (#90) is checked in task.sh
mj() { python3 -c "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }
at0() { sed -E 's/^  "at": [0-9]+,$/  "at": 0,/'; }
# ---------- kit office: one sentence for the supervisor, a patrol of the stuck tasks (kit 0.26.0, kit api 1.31) ----------
unset HC_TERMINAL_ID KIT_TAB
OF="$T/office"; W="$OF/Office"; mkdir -p "$W" "$OF/fakehc" "$OF/conf/tabs/t3" "$OF/conf/tabs/t7"
git -C "$W" init -q
printf 'agent\tboss\n' > "$OF/conf/tabs/t3/tab.tsv"; printf 'agent\tdev\n' > "$OF/conf/tabs/t7/tab.tsv"
FHC="$OF/fakehc"; printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\ncase $1 in ls) cat "$(dirname "$0")/ls.json" 2>/dev/null || echo {}; exit;; esac\ncase $1 in get) cat "$(dirname "$0")/get.json" 2>/dev/null || echo "{\\"pid\\": 1, \\"status\\": \\"idle\\"}"; exit;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$FHC" > "$FHC/hc"; chmod +x "$FHC/hc"; : > "$FHC/log"
ok() { ( cd "$W" && AGENTKIT_CONFIG="$OF/conf" "$KIT" office "$@" ); }
op() { ( cd "$W" && AGENTKIT_CONFIG="$OF/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office "$@" ); }
tk() { ( cd "$W" && AGENTKIT_CONFIG="$OF/conf" "$KIT" task "$@" ); }
TD="$OF/conf/notes/tasks"
S="幫我把手機 App 的登入頁改成用指紋，然後順便檢查一下設定頁在小螢幕上的排版有沒有跑掉"

out=$(PATH="$FHC:$PATH" ok say "$S" --json 2>/dev/null); rc=$?
check "office say: a task (the title cut to 80 bytes, whole characters), the sentence its first reply, a notice, sent to the boss tab" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":1,\"boss\":\"boss\",\"tab\":\"t3\",\"sent\":True,\"from\":None}, d" && [ "$(cut -f2,3,4,6 "$TD/1.tsv")" = "$(printf "new\t\t\toffice\nreply\t\t\t\nnotice\t\t\tboss")" ] && t=$(head -n 1 "$TD/1.tsv" | cut -f5) && [ "$(printf "%s" "$t" | wc -c | tr -d " ")" -le 80 ] && [ "$(printf "%s" "$t" | wc -c | tr -d " ")" -gt 76 ] && case $S in "$t"*) true;; *) false;; esac && [ "$(sed -n 2p "$TD/1.tsv" | cut -f5)" = "$S" ] && [ "$(sed -n 3p "$TD/1.tsv" | cut -f5)" = "交給主管 boss（t3）" ] && ! grep -q "	take	" "$TD/1.tsv"'
check "office say: hc gets [#channel #N] 新的一句話 and the office steps, keyed by the notice line" 'grep -qxE "send --json --queue --key task:1:[0-9]+:3 t3 \[#office #1\] 新的一句話：$S。照辦公室流程：問清楚（kit pending add --task 1 --choice …）、寫目標和怎麼驗（kit task set 1 goal[|]verify …）、拆行動派工（kit task act 1 … --agent …；kit task say 1 --to …）。" "$FHC/log" && [ "$(wc -l < "$FHC/log" | tr -d " ")" = 1 ]'
out=$(ok say "短的" --channel home 2>"$OF/err"); rc=$?
check "office say: the boss tab not reached: said, kept, exit 0" '[ $rc -eq 0 ] && [ "$out" = "$(printf "開了任務 #2：短的\n交給主管 boss（t3），沒送到")" ] && grep -q "沒送到 t3" "$OF/err" && [ "$(head -n 1 "$TD/2.tsv" | cut -f6)" = home ]'
printf '# who is the boss\nboss=lead\r\n' > "$OF/conf/office.conf"
out=$(PATH="$FHC:$PATH" ok say "沒有主管格" --json 2>/dev/null); rc=$?; o2=$(ok say "沒有主管格。" 2>&1)
check "office say: no tab bound to office.conf's boss: a notice, not sent, exit 0" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":3,\"boss\":\"lead\",\"tab\":None,\"sent\":False,\"from\":None}, d" && [ "$(tail -n 1 "$TD/3.tsv" | cut -f2,5,6)" = "$(printf "notice\t還沒有主管格（office.conf 的 boss=）\t")" ] && [ "$(wc -l < "$FHC/log" | tr -d " ")" = 1 ] && [ "$o2" = "$(printf "開了任務 #4：沒有主管格。\n還沒有主管格（office.conf 的 boss=）")" ]'
AGENTKIT_CONFIG="$OF/conf" "$KIT" status --json > "$OF/st.json" 2>/dev/null
check "status --json: office after tasks: the boss, its tab (none: null)" 'mj "$OF/st.json" "assert list(d)[list(d).index(\"tasks\") + 1]==\"office\" and d[\"office\"]=={\"boss\":\"lead\",\"tab\":None}, d[\"office\"]"'
AGENTKIT_CONFIG="$OF/conf" "$KIT" status --json --fields tasks,channels,pending > "$OF/sf.json" 2>/dev/null; e1=$(AGENTKIT_CONFIG="$OF/conf" "$KIT" status --json --fields tasks,nope 2>&1 >/dev/null)
check "status --json --fields: only those blocks (the same as the whole), in its order; a block not known: usage" 'mj "$OF/sf.json" "import json; w=json.load(open(\"$OF/st.json\")); assert list(d)==[\"kit\",\"api\",\"user\",\"at\",\"pending\",\"tasks\",\"channels\"] and all(d[k]==w[k] for k in (\"pending\",\"tasks\",\"channels\")), d" && case $e1 in *"沒有這一塊：nope"*) true;; *) false;; esac'
printf 'boss=Lead\n' > "$OF/conf/office.conf"
e1=$(ok say x --json 2>/dev/null); r1=$?
e2=$(ok say --json 2>/dev/null); r2=$?; e3=$(ok say "$(printf "%0301d" 0)" --json 2>/dev/null); r3=$?
e4=$(ok say x --channel Bad.Name 2>&1); r4=$?; e5=$(ok say x --bogus 2>&1); r5=$?; e6=$(ok nothing 2>&1); r6=$?
check "office say: a bad boss name, nothing to say, too long, a bad channel, a bad option: refused, no task made" '[ $r1 -ne 0 ] && printf "%s" "$e1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\" and \"office.conf\" in d[\"error\"][\"message\"]" && [ $r2 -ne 0 ] && printf "%s" "$e2" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && [ $r3 -ne 0 ] && printf "%s" "$e3" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"too-long\"" && [ $r4 -ne 0 ] && echo "$e4" | grep -q 頻道名稱 && [ $r5 -ne 0 ] && [ $r6 -ne 0 ] && [ ! -e "$TD/5.tsv" ]'
check "status --json: a bad boss name: as written, tab null" 'AGENTKIT_CONFIG="$OF/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "assert d[\"office\"]=={\"boss\":\"Lead\",\"tab\":None}"'
rm -f "$OF/conf/office.conf"
check "status --json: no office.conf: boss, its bound tab" 'AGENTKIT_CONFIG="$OF/conf" "$KIT" status --json 2>/dev/null | mj /dev/stdin "assert d[\"office\"]=={\"boss\":\"boss\",\"tab\":\"t3\"}"'

# patrol, on a fake clock: lines written 3 hours back
now=$(date +%s); o=$((now - 10800)); r=$((now - 300))
printf '%s\tnew\t\t\t卡住的\toffice\n%s\ttake\tdev\tt7\t\t\n%s\tact\t\t\t一\t|\n%s\tact\tdev\tt7\t二\t1|\n%s\tactdone\t\t\t一\t1\n' $o $o $o $o $o > "$TD/7.tsv"
printf '%s\tnew\t\t\t剛動過\toffice\n%s\ttake\tdev\tt7\t\t\n%s\treply\tdev\tt7\t在做\t\n' $o $o $r > "$TD/8.tsv"
printf '%s\tnew\t\t\t沒人接\t\n' $o > "$TD/9.tsv"
printf '%s\tnew\t\t\t做完了\t\n%s\ttake\tdev\tt7\t\t\n%s\tdone\t\t\t下次\t\n' $o $o $o > "$TD/10.tsv"
( cd "$W" && KIT_TAB=t7 AGENTKIT_CONFIG="$OF/conf" "$KIT" pending add --keep --id q1 --task 7 "要你決定" ) >/dev/null 2>&1
awk -F'\t' -v o=$o 'BEGIN { OFS = "\t" } $2 == "ask" { $1 = o } 1' "$TD/7.tsv" > "$OF/x" && mv "$OF/x" "$TD/7.tsv"
awk -v o=$o 'NR == 4 { $0 = o } 1' "$OF/conf/notes/pending/q1" > "$OF/x" && mv "$OF/x" "$OF/conf/notes/pending/q1"
out=$(ok patrol --json 2>/dev/null); rc=$?
check "office patrol --json: taken and quiet 2h (idle), an action whose after are done 2h (act); not new, done or lively ones, nor one asked of jay 1h ago (#335: it waits on jay)" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"stuck\":[{\"id\":7,\"why\":\"idle\",\"since\":${o}000,\"text\":\"卡住的\",\"nudged\":0,\"escalated\":False},{\"id\":7,\"why\":\"act\",\"since\":${o}000,\"text\":\"二\",\"nudged\":0,\"escalated\":False}],\"unwired\":[],\"repeats\":[]}, d"'
out=$(ok patrol 2>&1)
check "office patrol: one line each" '[ "$out" = "$(printf "#7 很久沒有動靜（3 小時前起）：卡住的\n#7 等的行動都做完了還沒開始（3 小時前起）：二")" ]'
# #286: patrol did not run for ~3 h (the Mac down): that time is not counted, nothing is stuck; the gap is kept in down.tsv
printf '%s\n' $((o + 60)) > "$OF/conf/patrol.beat"; out=$(ok patrol 2>&1); dw=$(cat "$OF/conf/down.tsv" 2>/dev/null)
check "office patrol: the 3 hours patrol did not run (patrol.beat older than KIT_DOWN_GAP) are not counted: nothing stuck; down.tsv has the gap" '[ "$out" = "（沒有卡住的任務）" ] && [ "$(printf "%s" "$dw" | cut -f1)" = "$((o + 60))" ]'
rm -f "$OF/conf/down.tsv" "$OF/conf/patrol.beat"
# kit office mine: what waits on you, one list (#171): the question (no choices: turn), the card's stuck lines as one, a red CI
cp "$TD/events.tsv" "$OF/ev0" 2>/dev/null || : > "$OF/ev0"
printf '%s\tci\taaaa1111\tfail\t紅了\trepo1\tt9\n%s\tci\tbbbb2222\tok\t綠\trepo2\tt9\n' $r $r >> "$TD/events.tsv"
out=$(ok mine --json 2>/dev/null); rc=$?; o2=$(ok mine 2>/dev/null)
check "office mine --json: turn (a question with no choices), ci (repo1 red), stuck (card 7, its 2 lines as one, ask left to pending); counts, channels" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "
it=d[\"items\"]; assert [(x[\"kind\"], x[\"id\"]) for x in it]==[(\"turn\",\"ask:q1\"),(\"ci\",\"ci:aaaa1111\"),(\"stuck\",\"stuck:7:${o}\")], it
assert it[0][\"card\"]==7 and it[0][\"title\"]==\"卡住的\" and it[0][\"channel\"]==\"office\" and it[0][\"text\"]==\"要你決定\" and it[0][\"choices\"]==[] and it[0][\"sign\"] is False, it[0]
assert it[1][\"repo\"]==\"repo1\" and it[1][\"text\"]==\"紅了\" and it[2][\"n\"]==2 and it[2][\"at\"]==${o}000, it
assert d[\"counts\"]=={\"ask\":{\"n\":0,\"oldest\":None},\"turn\":{\"n\":1,\"overdue\":0,\"oldest\":${o}000},\"stuck\":{\"n\":1,\"oldest\":${o}000,\"card\":7},\"red\":{\"n\":1,\"step\":None},\"reply\":{\"n\":0}} and d[\"channels\"]==[{\"channel\":\"office\",\"waits\":1,\"stuck\":1}], d" && [ "$(printf "%s\n" "$o2" | head -n 1)" = "等你答 0、要你做 1（逾期 0）、回你 0、卡住 1、CI 紅 1" ]'
out=$(ok mine --clear "stuck:7:$o" --json 2>/dev/null); rc=$?; o2=$(ok mine --json 2>/dev/null); o3=$(ok mine --cleared --json 2>/dev/null); e1=$(ok mine --clear "a b" 2>&1); r1=$?
check "office mine --clear: kept, left out of the list (the rest stay); --cleared lists it; a bad id: usage" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"cleared\":\"stuck:7:$o\"}, d" && printf "%s" "$o2" | mj /dev/stdin "assert [x[\"id\"] for x in d[\"items\"]]==[\"ask:q1\",\"ci:aaaa1111\"] and d[\"counts\"][\"stuck\"][\"n\"]==0, d" && printf "%s" "$o3" | mj /dev/stdin "assert [x[\"id\"] for x in d[\"cleared\"]]==[\"stuck:7:$o\"], d" && [ $r1 -ne 0 ] && case $e1 in *編號只能*) true;; *) false;; esac'
printf '%s\tci\tdddd4444\tfail\t#9 CI 紅（dddd444）：② Unit 沒過\trepo1\tt9\n' $r >> "$TD/events.tsv"
cp "$TD/7.tsv" "$OF/c7"; cp "$OF/conf/decisions.log" "$OF/d0" 2>/dev/null || : > "$OF/d0"; printf '%s\tq1\t要你決定\t好\th\tt7\tdev\t\t\tdesktop\t\n' $((o + 1)) >> "$OF/conf/decisions.log"
printf '%s\treply\tdev\tt7\t照你說的改好了\t\n%s\treply\t\thome/jay\t程式的通知\t\n' $r $r >> "$TD/7.tsv"
out=$(ok mine --json 2>/dev/null)
check "office mine: a tab's reply after you answered on that card (reply; a program's line not), a red run's step from its text" 'printf "%s" "$out" | mj /dev/stdin "
it=[x for x in d[\"items\"] if x[\"kind\"] in (\"reply\",\"ci\")]; assert [(x[\"kind\"], x[\"id\"], x[\"who\"], x[\"text\"]) for x in it]==[(\"reply\",\"reply:7:$r\",\"t7\",\"照你說的改好了\"),(\"ci\",\"ci:dddd4444\",\"t9\",\"#9 CI 紅（dddd444）：② Unit 沒過\")], it
assert it[1][\"step\"]==\"② Unit 沒過\" and d[\"counts\"][\"red\"]=={\"n\":1,\"step\":\"② Unit 沒過\"} and d[\"counts\"][\"reply\"]=={\"n\":1}, d"'
cp "$OF/c7" "$TD/7.tsv"; cp "$OF/d0" "$OF/conf/decisions.log"
printf '%s\tci\tcccc3333\tok\t綠了\trepo1\tt9\n' $r >> "$TD/events.tsv"
check "office mine: a repo green again: not red" 'ok mine --json 2>/dev/null | mj /dev/stdin "assert d[\"counts\"][\"red\"][\"n\"]==0, d"'
cp "$OF/ev0" "$TD/events.tsv"; rm -f "$TD/mine-cleared.tsv"
out=$(ok patrol --idle 600 --json 2>/dev/null); o2=$(ok patrol --idle 1 --json 2>/dev/null)
check "office patrol --idle MIN: the idle window (an ask of jay: not stuck, #335)" 'printf "%s" "$out" | mj /dev/stdin "assert [x[\"why\"] for x in d[\"stuck\"]]==[]" && printf "%s" "$o2" | mj /dev/stdin "assert [(x[\"id\"], x[\"why\"]) for x in d[\"stuck\"]]==[(8,\"idle\"),(7,\"idle\"),(7,\"act\")]"'
: > "$FHC/log"; out=$(PATH="$FHC:$PATH" ok patrol --nudge --json 2>&1)
check "office patrol --nudge --json: only the JSON (stderr too: what the nudges say is not printed); said to the takers through kit task say (a reply line each), [#channel #N] 巡邏：; ask (waits on jay, #335): not stuck, not said" 'printf "%s" "$out" | mj /dev/stdin "assert len(d[\"stuck\"])==2 and all(x[\"why\"]!=\"ask\" for x in d[\"stuck\"])" && [ "$(wc -l < "$FHC/log" | tr -d " ")" = 2 ] && grep -qxE "send --json --queue --key task:7:patrol --ttl [0-9]+ t7 \[#office #7\] 巡邏：很久沒有動靜，現在卡在哪？" "$FHC/log" && ! grep -q "問的事還沒有回" "$FHC/log" && grep -qF " t7 [#office #7] 巡邏：等的行動都做完了還沒開始，現在卡在哪？" "$FHC/log" && [ "$(grep -c "	reply			巡邏：" "$TD/7.tsv")" = 2 ] && ! grep -q "巡邏：問的事還沒有回" "$TD/7.tsv"'
: > "$FHC/log"; out=$(PATH="$FHC:$PATH" ok patrol --nudge 2>&1)
check "office patrol --nudge again within the idle window: still listed (a patrol is no sign of life), not said again" '[ "$(printf "%s\n" "$out" | grep -c "^#7 ")" = 2 ] && [ ! -s "$FHC/log" ] && [ "$(grep -c "	巡邏：" "$TD/7.tsv")" = 2 ]'
printf '%s' '{"terminals":[{"address":"far9/t1p","agent":"claude-code","cwd":"/srv/x","state":"live","status":"blocked","turn":0,"where":"主機 / 5"},{"address":"t8","agent":"claude-code","state":"live","status":"blocked","turn":3,"where":"y"}]}' > "$FHC/ls.json"
for k in 1 2; do PATH="$FHC:$PATH" KIT_STUCK_MIN=0 ok patrol >/dev/null 2>&1; done
PSF="$OF/conf/notes/pending/stuck-far9-t1p"; s1=$(cat "$PSF" 2>/dev/null); s8=$( [ -e "$OF/conf/notes/pending/stuck-t8" ] && echo y )
LP=$(printf '/很長的資料夾%.0s' 1 2 3 4 5 6 7 8 9 10 11 12); printf '{"terminals":[{"address":"macbook-air-of-someone/t16q","agent":"claude-code","cwd":"%s","state":"live","status":"blocked","turn":0,"where":"中文的空間名稱 / 很長很長的分頁名稱"}]}' "$LP" > "$FHC/ls.json"
for k in 1 2; do PATH="$FHC:$PATH" KIT_STUCK_MIN=0 ok patrol >/dev/null 2>&1; done; sL=$(cat "$OF/conf/notes/pending/stuck-macbook-air-of-someone-t16q" 2>/dev/null)
printf '%s' '{"terminals":[]}' > "$FHC/ls.json"; PATH="$FHC:$PATH" KIT_STUCK_MIN=0 ok patrol >/dev/null 2>&1; rm -f "$FHC/ls.json"
check "office patrol: an agent stuck at its first prompt (hc: blocked, turn 0) KIT_STUCK_MIN minutes: a kit pending naming the machine and cell, steps with hc attach <cell> to copy (a background cell is drawn nowhere); one already talking is not; gone when it moves on; a long folder and Chinese cell name: a shorter question, still asked (#213, t1h)" 'echo "$s1" | grep -q "要你按：far9/t1p 的 claude-code 開起來就停在第一個提示" && echo "$s1" | grep -q "	step	在任一個終端機貼上這行，接到那一格	hc attach far9/t1p	" && [ -z "$s8" ] && [ ! -e "$PSF" ] && [ ! -e "$OF/conf/notes/stuck/stuck-far9-t1p" ] && echo "$sL" | grep -q "要你按：macbook-air-of-someone/t16q" && ! echo "$sL" | grep -q "很長的資料夾"'
printf '%s' '{"terminals":[{"address":"far9/t1h","agent":"claude-code","cwd":"/home/x","state":"live","status":"blocked","turn":1193}]}' > "$FHC/ls.json"; printf '%s' '{"status": {"kind": "permission", "msg": "trust this folder", "state": "blocked"}}' > "$FHC/get.json"
for k in 1 2; do PATH="$FHC:$PATH" KIT_STUCK_MIN=0 ok patrol >/dev/null 2>&1; done; sR=$( [ -e "$OF/conf/notes/pending/stuck-far9-t1h" ] && echo y )
printf '%s' '{"status": {"kind": "permission", "msg": "Allow Bash?", "state": "blocked"}}' > "$FHC/get.json"; PATH="$FHC:$PATH" KIT_STUCK_MIN=0 ok patrol >/dev/null 2>&1; sA=$( [ -e "$OF/conf/notes/pending/stuck-far9-t1h" ] && echo y )
rm -f "$FHC/ls.json" "$FHC/get.json"; PATH="$FHC:$PATH" KIT_STUCK_MIN=0 ok patrol >/dev/null 2>&1
check "office patrol: a resumed agent (turn 1193) at the trust prompt (hc get: msg trust this folder) is asked too; another permission prompt mid-talk is not (#213: t1h restarted in ~)" '[ "$sR" = y ] && [ -z "$sA" ]'
printf '%s' '{"terminals":[{"address":"t6f","agent":"claude-code","state":"live","status":"error","turn":9},{"address":"far9/t18","agent":"claude-code","state":"live","status":"error","turn":4},{"address":"t7","agent":"claude-code","state":"live","status":"idle","turn":2}]}' > "$FHC/ls.json"
printf '%s' '{"status": {"app": "claude-code", "msg": "You'"'"'ve hit your weekly limit · resets Dec 10, 10pm (Asia/Taipei)", "state": "error"}}' > "$FHC/get.json"
for k in 1 2; do PATH="$FHC:$PATH" ok patrol >/dev/null 2>&1; done; sM=$(cat "$OF/conf/notes/pending/limit" 2>/dev/null)
printf '%s' '{"terminals":[]}' > "$FHC/ls.json"; PATH="$FHC:$PATH" ok patrol >/dev/null 2>&1; sN=$( [ -e "$OF/conf/notes/pending/limit" ] && echo y ); rm -f "$FHC/ls.json" "$FHC/get.json"
check "office patrol: agents out of Claude usage (hc: error, msg …limit · resets …): one question naming them and when it resets, with how to switch the account; gone when none is left (#236)" 'echo "$sM" | grep -q "要你知道：t6f、far9/t18 的 Claude 用完額度停了（Dec 10, 10pm (Asia/Taipei)）" && echo "$sM" | grep -q "/login" && ! echo "$sM" | grep -q "t7" && [ -z "$sN" ]'
e1=$(ok patrol --idle x --json 2>/dev/null); r1=$?; e2=$(ok patrol extra 2>&1); r2=$?; e3=$(ok patrol --idle 2>&1); r3=$?; e4=$(ok patrol --idle 1234567 2>&1); r4=$?
check "office patrol: --idle not digits, too big, missing; a word: refused" '[ $r1 -ne 0 ] && printf "%s" "$e1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && [ $r2 -ne 0 ] && [ $r3 -ne 0 ] && [ $r4 -ne 0 ]'
check "api: 1.69; help has kit office" '[ "$(kit api)" = 1.69 ] && kit help 2>&1 | grep -q "^  kit office say " && kit help 2>&1 | grep -q "^  kit office patrol "'
if [ -n "$PWSH" ]; then
    for c in "patrol" "patrol --json" "patrol --idle 1 --json" "patrol --idle 600" "patrol --idle x --json" "patrol extra" "say --json" "say x --channel Bad --json"; do
        # shellcheck disable=SC2086
        a=$(KIT_RS_AS_BASH=1 ok $c 2>&1); b=$(op $c 2>&1)   # (kit.ps1 as kit before #335: a card waiting for jay listed as stuck)
        check "kit.ps1 office $c: the same as kit" '[ -n "$a" ] && [ "$a" = "$b" ]'
    done
    b=$(op mine --json 2>&1); rb=$?
    check "kit.ps1 office mine: only forwarded to the cards' machine; here (no tasks=): usage" '[ $rb -ne 0 ] && case $b in *放卡片的那台*) true;; *) false;; esac'
    a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$OF/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$OF/conf" kps status --json 2>/dev/null | at0)
    check "kit.ps1 status --json: the same office" '[ -n "$a" ] && [ "$a" = "$b" ]'
    a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$OF/conf" "$KIT" status --json --fields tasks,channels,pending 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$OF/conf" kps status --json --fields tasks,channels,pending 2>/dev/null | at0)
    check "kit.ps1 status --json --fields: the same blocks" '[ -n "$a" ] && [ "$a" = "$b" ]'
    printf 'boss=lead\n' > "$OF/conf/office.conf"
    a=$(KIT_RS_AS_BASH=1 AGENTKIT_CONFIG="$OF/conf" "$KIT" status --json 2>/dev/null | at0); b=$(AGENTKIT_CONFIG="$OF/conf" kps status --json 2>/dev/null | at0); c=$(op say "PS 沒有主管格" 2>&1)
    check "kit.ps1 status --json, say: a boss with no tab, the same" '[ -n "$a" ] && [ "$a" = "$b" ] && [ "$c" = "$(printf "開了任務 #11：PS 沒有主管格\n還沒有主管格（office.conf 的 boss=）")" ]'
    rm -f "$OF/conf/office.conf"
    : > "$FHC/log"; S3="改：$S"; out=$(PATH="$FHC:$PATH" op say "$S3" --json 2>/dev/null)
    check "kit.ps1 office say: the same lines kit writes, the same hc message" 'printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":12,\"boss\":\"boss\",\"tab\":\"t3\",\"sent\":True,\"from\":None}, d" && [ "$(cut -f2-4,6- "$TD/12.tsv")" = "$(cut -f2-4,6- "$TD/1.tsv")" ] && [ "$(sed -n 2p "$TD/12.tsv" | cut -f5)" = "$S3" ] && grep -qxE "send --json --queue --key task:12:[0-9]+:3 t3 \[#office #12\] 新的一句話：$S3。照辦公室流程：問清楚（kit pending add --task 12 --choice …）、寫目標和怎麼驗（kit task set 12 goal[|]verify …）、拆行動派工（kit task act 12 … --agent …；kit task say 12 --to …）。" "$FHC/log"'
    : > "$FHC/log"; PATH="$FHC:$PATH" op patrol --nudge >/dev/null 2>&1
    check "kit.ps1 office patrol --nudge within the window: not said again" '[ ! -s "$FHC/log" ] && [ "$(grep -c "	巡邏：" "$TD/7.tsv")" = 2 ]'
    awk -F'\t' -v o=$o 'BEGIN { OFS = "\t" } index($5, "巡邏：") == 1 { $1 = o } 1' "$TD/7.tsv" > "$OF/x" && mv "$OF/x" "$TD/7.tsv"
    out=$(PATH="$FHC:$PATH" op patrol --nudge --json 2>&1)
    check "kit.ps1 office patrol --nudge --json: only the JSON (stderr too); the last patrol out of the window: said again, through task say (not ask)" 'printf "%s" "$out" | mj /dev/stdin "assert len(d[\"stuck\"])==3" && [ "$(wc -l < "$FHC/log" | tr -d " ")" = 2 ] && ! grep -q "問的事還沒有回" "$FHC/log" && grep -qxE "send --json --queue --key task:7:patrol --ttl [0-9]+ t7 \[#office #7\] 巡邏：很久沒有動靜，現在卡在哪？" "$FHC/log" && [ "$(grep -c "	巡邏：" "$TD/7.tsv")" = 4 ]'
fi
: > "$FHC/log"; PATH="$FHC:$PATH" ok say "登入頁改好了。" >/dev/null 2>&1
check "office say: a sentence already ending in 。: no second 。" 'grep -qE " t3 \[#office #[0-9]+\] 新的一句話：登入頁改好了。照辦公室流程：" "$FHC/log"'
# the same said again (the Kit panel's 接不回 each minute, #94): on the card still open or done in the last 30 minutes, no new card, nothing to the boss
: > "$FHC/log"; n0=$(ls "$TD" | grep -c '^[0-9]*\.tsv$'); d1=$(PATH="$FHC:$PATH" ok say "登入頁改好了。" --json 2>/dev/null); d3=""; [ -z "$PWSH" ] || d3=$(PATH="$FHC:$PATH" op say "登入頁改好了。" --json 2>/dev/null)
d2=$(PATH="$FHC:$PATH" ok say --tab t7 "登入頁改好了。" 2>/dev/null)
dn=$(printf "%s" "$d1" | mj /dev/stdin "print(d[\"id\"])")
check "office say: the same sentence again: on its card (again), no new card, no hc; from another tab (--tab): a new card" 'printf "%s" "$d1" | mj /dev/stdin "assert d[\"again\"] is True and d[\"from\"] is None, d" && [ "$(tail -n 1 "$TD/$dn.tsv" | cut -f2,5)" = "$(printf "reply\t登入頁改好了。")" ] && echo "$d2" | grep -q "^開了任務 #" && [ "$(ls "$TD" | grep -c "^[0-9]*\.tsv$")" = $((n0 + 1)) ] && [ "$(grep -c "新的一句話：登入頁改好了。" "$FHC/log")" = 1 ]'
[ -z "$PWSH" ] || check "kit.ps1 office say: the same sentence again: the same card" '[ "$d3" = "$d1" ]'
# ---------- patrol: a meeting waiting for replies (kit 0.27.0, kit api 1.32) ----------
printf '%s\tnew\t\t\t開會的\toffice\n%s\tmeet\t\t\t用哪個？\tdev,boss\n%s\treply\tboss\tt3\t用 A\t\n' $o $o $o > "$TD/20.tsv"
out=$(ok patrol --json 2>/dev/null); o2=$(ok patrol 2>&1); o3=$(ok patrol --idle 600 --json 2>/dev/null)
check "office patrol: a meeting open the idle window with an agent not replied (meet, since: when it began)" 'printf "%s" "$out" | mj /dev/stdin "assert [x for x in d[\"stuck\"] if x[\"id\"]==20]==[{\"id\":20,\"why\":\"meet\",\"since\":${o}000,\"text\":\"用哪個？\",\"nudged\":0,\"escalated\":False}], d" && echo "$o2" | grep -qx "#20 會議等回覆（3 小時前起）：用哪個？" && printf "%s" "$o3" | mj /dev/stdin "assert all(x[\"id\"]!=20 for x in d[\"stuck\"])"'
if [ -n "$PWSH" ]; then
    for c in "patrol" "patrol --json"; do
        # shellcheck disable=SC2086
        a=$(KIT_RS_AS_BASH=1 ok $c 2>&1); b=$(op $c 2>&1)   # (kit.ps1 as kit before #335)
        check "kit.ps1 office $c with a meeting: the same as kit" '[ -n "$a" ] && [ "$a" = "$b" ]'
    done
fi
: > "$FHC/log"; out=$(PATH="$FHC:$PATH" ok patrol --nudge 2>&1)
check "office patrol --nudge: a meeting: a notice line, its question again to the agents not replied only" 'grep -qxE "send --json --queue --key task:20:[0-9]+:4 --ttl [0-9]+ t7 \[#office #20\] 開會：用哪個？請用 kit task say 20 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。" "$FHC/log" && ! grep -q " t3 " "$FHC/log" && [ "$(tail -n 1 "$TD/20.tsv" | cut -f2,5,6)" = "$(printf "notice\t巡邏：會議等回覆，現在卡在哪？\tdev")" ] && echo "$out" | grep -qx "任務 #20 會議 #1 再問一次：用哪個？" && echo "$out" | grep -qx "  問 dev（送給 t7）"'
: > "$FHC/log"; PATH="$FHC:$PATH" ok patrol --nudge >/dev/null 2>&1
check "office patrol --nudge again within the window: the meeting not asked again" '! grep -q "#20\]" "$FHC/log" && [ "$(grep -c "	巡邏：" "$TD/20.tsv")" = 1 ]'
if [ -n "$PWSH" ]; then
    awk -F'\t' -v o=$o 'BEGIN { OFS = "\t" } { $1 = o } 1' "$TD/20.tsv" > "$OF/x" && mv "$OF/x" "$TD/20.tsv"
    : > "$FHC/log"; out=$(PATH="$FHC:$PATH" op patrol --nudge 2>&1)
    check "kit.ps1 office patrol --nudge: a meeting out of the window: asked again, the same lines" 'grep -qxE "send --json --queue --key task:20:[0-9]+:5 --ttl [0-9]+ t7 \[#office #20\] 開會：用哪個？請用 kit task say 20 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。" "$FHC/log" && [ "$(grep -c "	notice			巡邏：會議等回覆，現在卡在哪？	dev$" "$TD/20.tsv")" = 2 ] && echo "$out" | grep -qx "任務 #20 會議 #1 再問一次：用哪個？"'
fi
printf '%s\tmeetend\t\t\t用 A\t1\n' $o >> "$TD/20.tsv"
check "office patrol: a closed meeting: not listed" 'ok patrol --json 2>/dev/null | mj /dev/stdin "assert all(x[\"id\"]!=20 for x in d[\"stuck\"])"'
# ---------- patrol: nudged twice in a row with nothing else on the card since: the third to the supervisor (kit 0.31.5, kit api 1.41) ----------
pn=$(printf '%s\treply\t\t\t巡邏：很久沒有動靜，現在卡在哪？\t' $o)
printf '%s\tnew\t\t\t沒人動\toffice\n%s\ttake\tdev\tt7\t\t\n%s\n%s\treply\tdev\tt7\t在做\t\n%s\n%s\n' $o $o "$pn" $o "$pn" "$pn" > "$TD/21.tsv"
out=$(ok patrol --json 2>/dev/null)
: > "$FHC/log"; PATH="$FHC:$PATH" ok patrol --nudge >/dev/null 2>&1; o2=$(cat "$FHC/log"); : > "$FHC/log"; PATH="$FHC:$PATH" ok patrol --nudge >/dev/null 2>&1
check "office patrol: nudged twice in a row (a line from the taker starts over): nudged 2, escalated; --nudge: to the supervisor (boss), not the taker; not again within the window" 'printf "%s" "$out" | mj /dev/stdin "assert [x for x in d[\"stuck\"] if x[\"id\"]==21]==[{\"id\":21,\"why\":\"idle\",\"since\":${o}000,\"text\":\"沒人動\",\"nudged\":2,\"escalated\":True}], d" && [ "$o2" = "$(printf "%s\n" "$o2" | grep -xE "send --json --queue --key task:21:patrol --ttl [0-9]+ t3 \[#office #21\] 巡邏：#21 提醒 接的人 2 次都沒動（很久沒有動靜：沒人動），請改派或決定")" ] && [ -n "$o2" ] && [ "$(tail -n 1 "$TD/21.tsv" | cut -f2,6)" = "$(printf "reply\tboss")" ] && [ ! -s "$FHC/log" ]'
if [ -n "$PWSH" ]; then
    awk -F'\t' -v o=$o 'BEGIN { OFS = "\t" } index($5, "巡邏：") == 1 { $1 = o } 1' "$TD/21.tsv" > "$OF/x" && mv "$OF/x" "$TD/21.tsv"
    : > "$FHC/log"; out=$(PATH="$FHC:$PATH" op patrol --nudge --json 2>&1)
    check "kit.ps1 office patrol --nudge out of the window: to the supervisor again, the same words" 'printf "%s" "$out" | mj /dev/stdin "assert [x[\"escalated\"] for x in d[\"stuck\"] if x[\"id\"]==21]==[True], d" && grep -qxE "send --json --queue --key task:21:patrol --ttl [0-9]+ t3 \[#office #21\] 巡邏：#21 提醒 接的人 2 次都沒動（很久沒有動靜：沒人動），請改派或決定" "$FHC/log" && [ "$(wc -l < "$FHC/log" | tr -d " ")" = 1 ]'
fi
# ---------- kit channel: a channel is a project, the repos it covers and its members (kit 0.30.0, kit api 1.37) ----------
CH="$OF/chan"; CW="$CH/Quark.Tech"; mkdir -p "$CW" "$CH/conf"; git -C "$CW" init -q; printf 'boss=boss\r\n' > "$CH/conf/office.conf"
kc() { ( cd "$CW" && AGENTKIT_CONFIG="$CH/conf" "$@" ); }
o1=$(kc "$KIT" channel set qt-app --repo qt-app --repo quark-tech --agent t7f --agent home/t1p 2>&1); r1=$?
o2=$(kc "$KIT" channel join qt-app --agent dev --json 2>/dev/null); kc "$KIT" channel join qt-app --agent t7f >/dev/null 2>&1
kc "$KIT" channel leave qt-app --agent home/t1p >/dev/null 2>&1; kc "$KIT" channel set herdr --repo herdr-jay --agent dev >/dev/null 2>&1
check "channel set, join, leave: office.conf lines (the other lines kept, CRLF too), each member once" '[ $r1 -eq 0 ] && [ "$o1" = "頻道 #qt-app：repo qt-app、quark-tech；成員 t7f、home/t1p" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"name\"]==\"qt-app\" and d[\"agents\"]==[\"t7f\",\"home/t1p\",\"dev\"], d" && [ "$(cat "$CH/conf/office.conf")" = "$(printf "boss=boss\r\nchannel.qt-app.repos=qt-app,quark-tech\nchannel.qt-app.agents=t7f,dev\nchannel.herdr.repos=herdr-jay\nchannel.herdr.agents=dev")" ]'
out=$(kc "$KIT" task new "在 quark-tech 開的" --json 2>/dev/null); kc "$KIT" task new "別的" --channel other >/dev/null 2>&1
check "task new in a git repo a channel's repos= has: that channel" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"channel\"]==\"qt-app\", d"'
out=$(kc "$KIT" channel list --json 2>/dev/null); o2=$(kc "$KIT" channel list 2>&1)
check "channel list: by name, the ones only on tasks too, tasks by state" 'printf "%s" "$out" | mj /dev/stdin "c=d[\"channels\"]; assert [x[\"name\"] for x in c]==[\"herdr\",\"other\",\"qt-app\"] and all(list(x)==[\"name\",\"repos\",\"agents\",\"configured\",\"tasks\",\"lead\",\"lead_tab\"] for x in c) and c[2]==dict(name=\"qt-app\",repos=[\"qt-app\",\"quark-tech\"],agents=[\"t7f\",\"dev\"],configured=True,tasks=dict(new=1,doing=0,review=0,verify=0,done=0),lead=\"t7f\",lead_tab=None) and [x[\"lead\"] for x in c]==[\"dev\",\"boss\",\"t7f\"] and c[1][\"configured\"] is False and c[1][\"agents\"]==[] and c[1][\"tasks\"][\"new\"]==1, c" && [ "$o2" = "$(printf "#herdr　repo：herdr-jay　成員：dev　負責：dev　任務：沒有\n#other（還沒設定）　負責：boss　任務：new 1\n#qt-app　repo：qt-app、quark-tech　成員：t7f、dev　負責：t7f　任務：new 1")" ]'
out=$(kc "$KIT" channel list --agent dev --json 2>/dev/null); o2=$(kc "$KIT" channel list --agent nobody --json 2>/dev/null)
check "channel list --agent: the channels it is a member of (several)" 'printf "%s" "$out" | mj /dev/stdin "assert [x[\"name\"] for x in d[\"channels\"]]==[\"herdr\",\"qt-app\"]" && [ "$o2" = "{\"channels\": []}" ]'
e1=$(kc "$KIT" channel set Bad --json 2>/dev/null); r1=$?; e2=$(kc "$KIT" channel leave nope --agent dev --json 2>/dev/null); r2=$?
kc "$KIT" channel join qt-app >/dev/null 2>&1; r3=$?; kc "$KIT" channel set x --agent a,b >/dev/null 2>&1; r4=$?; kc "$KIT" channel set x --repo My.Repo >/dev/null 2>&1; r5=$?
check "channel: a bad name (usage), leave a channel not set (not_found), join without --agent, a,b, a repo not lowercase: refused" 'printf "%s" "$e1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && [ $r1 -ne 0 ] && printf "%s" "$e2" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\"" && [ $r2 -ne 0 ] && [ $r3 -ne 0 ] && [ $r4 -ne 0 ] && [ $r5 -ne 0 ] && ! grep -q "channel.x" "$CH/conf/office.conf"'
check "help has kit channel" 'kit help 2>&1 | grep -q "^  kit channel list " && kit help 2>&1 | grep -q "^  kit channel join|leave "'
a=$(kc "$KIT" channel list --json 2>/dev/null); b=$(kc "$KIT" status --json 2>/dev/null)
check "status --json: channels after office, each as kit channel list --json has it (kit 0.31.0, kit api 1.38)" 'printf "%s" "$b" | mj /dev/stdin "k=list(d); assert k[k.index(\"office\") + 1]==\"channels\" and d[\"channels\"]==json.loads(sys.argv[3])[\"channels\"] and len(d[\"channels\"])==3, d[\"channels\"]" "$a"'
if [ -n "$PWSH" ]; then
    PK=("$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    for c in "list" "list --json" "list --agent dev --json" "list --agent t7f" "set Bad --json" "leave nope --agent dev --json"; do
        # shellcheck disable=SC2086
        a=$(kc "$KIT" channel $c 2>&1; echo "rc=$?"); b=$(kc "${PK[@]}" channel $c 2>&1; echo "rc=$?")
        check "kit.ps1 channel $c: the same as kit" '[ "$a" = "$b" ]'
    done
    o1=$(kc "${PK[@]}" channel join herdr --agent t16q --json 2>/dev/null); kc "${PK[@]}" channel leave herdr --agent dev >/dev/null 2>&1; o2=$(kc "${PK[@]}" task new "PS 開的" --json 2>/dev/null)
    check "kit.ps1 channel join, leave: the same lines; task new: the channel of its repo" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"agents\"]==[\"dev\",\"t16q\"]" && grep -qx "channel.herdr.agents=t16q" "$CH/conf/office.conf" && [ "$(grep -c "^channel\." "$CH/conf/office.conf")" = 4 ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"channel\"]==\"qt-app\""'
fi
# ---------- kit channel say|reply|show: talk in a channel, its lead answers, patrol chases what no one answered (kit 0.31.8, kit api 1.44) ----------
kc "$KIT" channel set herdr --lead boss >/dev/null 2>&1; o1=$(kc "$KIT" channel list --json 2>/dev/null)
check "channel set --lead alone: only the lead= line changes (repos, members kept); list --json: lead (set, else the first member, else the supervisor)" 'grep -qx "channel.herdr.lead=boss" "$CH/conf/office.conf" && grep -qx "channel.herdr.repos=herdr-jay" "$CH/conf/office.conf" && printf "%s" "$o1" | mj /dev/stdin "assert [(x[\"name\"], x[\"lead\"]) for x in d[\"channels\"]]==[(\"herdr\",\"boss\"),(\"other\",\"boss\"),(\"qt-app\",\"t7f\")], d"'
kc "$KIT" channel join herdr --agent t16q >/dev/null 2>&1
check "channel join: the lead kept" 'grep -qx "channel.herdr.lead=boss" "$CH/conf/office.conf"'
mkdir -p "$CH/conf/tabs/t9" "$CH/conf/tabs/t3"; printf 'agent\tt7f\n' > "$CH/conf/tabs/t9/tab.tsv"; printf 'agent\tdev\n' > "$CH/conf/tabs/t3/tab.tsv"
CL="$CH/conf/notes/channels"; : > "$FHC/log"
o1=$(PATH="$FHC:$PATH" kc "$KIT" channel say qt-app "登入頁要用指紋嗎？" --json 2>/dev/null); o2=$(PATH="$FHC:$PATH" kc "$KIT" channel say herdr "誰管 herdr？" --json 2>"$OF/err")
check "channel say: kept in the channel's log (you: no agent, no tab), sent to the lead's tab with how to reply; a lead with no tab: kept, sent false, a warning" 'printf "%s" "$o1" | mj /dev/stdin "assert d=={\"channel\":\"qt-app\",\"id\":1,\"lead\":\"t7f\",\"sent\":True,\"delivered\":{\"to\":\"t7f\",\"tab\":\"t9\",\"state\":\"sent\"}}, d" && [ "$(head -n 1 "$CL/qt-app.tsv" | cut -f2-)" = "$(printf "say\t\t\t登入頁要用指紋嗎？\t")" ] && grep -qxF "send --json --queue --key chan:qt-app:1 t9 [#qt-app] 使用者 問：登入頁要用指紋嗎？（回：kit channel reply qt-app 1 '\''…'\''）" "$FHC/log" && printf "%s" "$o2" | mj /dev/stdin "assert d.pop(\"delivered\")[\"state\"]==\"failed\" and d=={\"channel\":\"herdr\",\"id\":1,\"lead\":\"boss\",\"sent\":False}, d" && grep -q "沒有格子" "$OF/err" && [ "$(wc -l < "$FHC/log" | tr -d " ")" = 1 ]'
: > "$FHC/log"; o1=$(PATH="$FHC:$PATH" KIT_TAB=t9 kc "$KIT" channel reply qt-app 1 "要，先做 Android" --json 2>/dev/null)
PATH="$FHC:$PATH" KIT_TAB=t3 kc "$KIT" channel say qt-app "dev 問：用哪個套件？" >/dev/null 2>&1; o2=$(PATH="$FHC:$PATH" KIT_TAB=t9 kc "$KIT" channel reply qt-app 3 "用 A" --json 2>/dev/null)
o3=$(kc "$KIT" channel show qt-app --json 2>/dev/null); o4=$(kc "$KIT" channel show qt-app --limit 2 2>/dev/null)
check "channel reply: linked to the message (answered); you asked: not sent; an agent asked: told in its tab; show: newest last, --limit" 'printf "%s" "$o1" | mj /dev/stdin "assert d=={\"channel\":\"qt-app\",\"id\":2,\"reply_to\":1,\"tab\":None,\"sent\":False}, d" && printf "%s" "$o2" | mj /dev/stdin "assert d=={\"channel\":\"qt-app\",\"id\":4,\"reply_to\":3,\"tab\":\"t3\",\"sent\":True}, d" && grep -qxF "send --json --queue --key chan:qt-app:4 t3 [#qt-app] t7f 回你的 #3：用 A" "$FHC/log" && printf "%s" "$o3" | mj /dev/stdin "m=d[\"messages\"]; assert d[\"channel\"]==\"qt-app\" and d[\"lead\"]==\"t7f\" and [(x[\"id\"], x[\"from\"], x[\"reply_to\"], x[\"answered\"]) for x in m]==[(1,None,None,True),(2,\"t7f\",1,False),(3,\"dev\",None,True),(4,\"t7f\",3,False)] and m[1][\"tab\"]==\"t9\" and list(m[0])==[\"id\",\"from\",\"tab\",\"at\",\"text\",\"reply_to\",\"answered\",\"files\",\"delivered\",\"for\"] and d[\"lead_tab\"]==\"t9\" and m[0][\"for\"] is None and m[0][\"files\"]==[], d" && [ "$o4" = "$(printf "#qt-app　負責：t7f\n#3 dev（剛剛）：dev 問：用哪個套件？\n#4 t7f（剛剛，回 #3）：用 A")" ]'
e1=$(kc "$KIT" channel reply qt-app 9 x --json 2>/dev/null); r1=$?; e2=$(kc "$KIT" channel reply qt-app x y --json 2>/dev/null); r2=$?; kc "$KIT" channel say qt-app >/dev/null 2>&1; r3=$?; kc "$KIT" channel say Bad x >/dev/null 2>&1; r4=$?
check "channel reply to a message not there (not_found), an id not digits (usage); say with nothing, a bad name: refused, nothing written" '[ $r1 -ne 0 ] && printf "%s" "$e1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_found\"" && [ $r2 -ne 0 ] && printf "%s" "$e2" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\"" && [ $r3 -ne 0 ] && [ $r4 -ne 0 ] && [ "$(grep -cv deliver "$CL/qt-app.tsv")" = 4 ] && [ ! -e "$CL/Bad.tsv" ]'
PATH="$FHC:$PATH" kc "$KIT" channel say qt-app "沒人回的" >/dev/null 2>&1
co=$(( $(date +%s) - 10800 )); for f in "$CL"/*.tsv; do awk -F'\t' -v o=$co 'BEGIN { OFS = "\t" } { $1 = o } 1' "$f" > "$OF/x" && mv "$OF/x" "$f"; done
out=$(kc "$KIT" office patrol --json 2>/dev/null); o2=$(kc "$KIT" office patrol 2>/dev/null)
check "office patrol: a channel question no reply for the idle window: why channel (id null, channel, msg, lead); answered ones not" 'printf "%s" "$out" | mj /dev/stdin "assert [x for x in d[\"stuck\"] if x[\"why\"]==\"channel\"]==[{\"id\":None,\"why\":\"channel\",\"since\":${co}000,\"text\":\"誰管 herdr？\",\"channel\":\"herdr\",\"msg\":1,\"lead\":\"boss\",\"nudged\":0,\"escalated\":False},{\"id\":None,\"why\":\"channel\",\"since\":${co}000,\"text\":\"沒人回的\",\"channel\":\"qt-app\",\"msg\":5,\"lead\":\"t7f\",\"nudged\":0,\"escalated\":False}], d" && echo "$o2" | grep -qx "#qt-app 的問題 #5 還沒回（3 小時前起，負責 t7f）：沒人回的"'
: > "$FHC/log"; PATH="$FHC:$PATH" kc "$KIT" office patrol --nudge >/dev/null 2>&1; o1=$(cat "$FHC/log"); : > "$FHC/log"; PATH="$FHC:$PATH" kc "$KIT" office patrol --nudge >/dev/null 2>&1
check "office patrol --nudge: the lead told (a nudge line, not a message); not again within the window" 'printf "%s\n" "$o1" | grep -qxF "send --json --queue --key chan:qt-app:5 --ttl 7200 t9 巡邏：#qt-app 的問題還沒回：沒人回的（回：kit channel reply qt-app 5 '\''…'\''）" && [ "$(tail -n 1 "$CL/qt-app.tsv" | cut -f2,6)" = "$(printf "nudge\t5")" ] && [ "$(tail -n 1 "$CL/herdr.tsv" | cut -f2,6)" = "$(printf "nudge\t1")" ] && [ ! -s "$FHC/log" ] && [ "$(kc "$KIT" channel show qt-app --json 2>/dev/null | mj /dev/stdin "print(len(d[\"messages\"]))")" = 5 ]'
printf '%s\tnudge\t\t\t巡邏：\t5\n' $co >> "$CL/qt-app.tsv"; awk -F'\t' -v o=$co 'BEGIN { OFS = "\t" } { $1 = o } 1' "$CL/qt-app.tsv" > "$OF/x" && mv "$OF/x" "$CL/qt-app.tsv"
out=$(kc "$KIT" office patrol --json 2>/dev/null); PATH="$FHC:$PATH" kc "$KIT" office patrol --nudge >/dev/null 2>&1
check "office patrol: a channel question nudged twice: escalated; --nudge: to the supervisor" 'printf "%s" "$out" | mj /dev/stdin "assert [(x[\"nudged\"], x[\"escalated\"]) for x in d[\"stuck\"] if x.get(\"msg\")==5]==[(2,True)], d" && [ "$(tail -n 1 "$CL/qt-app.tsv" | cut -f5)" = "巡邏：#qt-app 的問題 #5 提醒 t7f 2 次都沒動（沒人回的），請改派或決定" ]'
: > "$FHC/log"; out=$(PATH="$FHC:$PATH" KIT_TAB=t9 kc "$KIT" task new "做指紋登入" --channel qt-app --from-msg 5 --json 2>/dev/null); e1=$(kc "$KIT" task new x --from-msg 1 2>&1); r1=$?
check "task new --channel --from-msg: the message quoted first, the channel says 開成任務 #N (answered, patrol stops); --from-msg without --channel: usage" 'printf "%s" "$out" | mj /dev/stdin "assert [(t[\"kind\"], t[\"text\"]) for t in d[\"thread\"]]==[(\"new\",\"做指紋登入\"),(\"reply\",\"「沒人回的」（#qt-app 的訊息 #5，使用者 說的）\")], d" && n=$(printf "%s" "$out" | mj /dev/stdin "print(d[\"id\"])") && [ "$(tail -n 1 "$CL/qt-app.tsv" | cut -f2-)" = "$(printf "reply\tt7f\tt9\t開成任務 #%s\t5" "$n")" ] && kc "$KIT" office patrol --json 2>/dev/null | mj /dev/stdin "assert all(x.get(\"msg\")!=5 for x in d[\"stuck\"])" && [ $r1 -ne 0 ] && echo "$e1" | grep -q -- "--from-msg"'
if [ -n "$PWSH" ]; then
    for c in "channel list" "channel list --json" "channel show qt-app" "channel show qt-app --json" "channel show qt-app --limit 1" "channel show none --json" "office patrol --json" "office patrol" "channel reply qt-app 99 x --json" "channel say Bad x --json"; do
        # shellcheck disable=SC2086
        a=$(kc "$KIT" $c 2>&1; echo "rc=$?"); b=$(kc "${PK[@]}" $c 2>&1; echo "rc=$?")
        check "kit.ps1 $c: the same as kit" '[ "$a" = "$b" ]'
    done
    : > "$FHC/log"; o1=$(PATH="$FHC:$PATH" KIT_TAB=t3 kc "${PK[@]}" channel say qt-app "PS 問" --json 2>/dev/null); o2=$(PATH="$FHC:$PATH" KIT_TAB=t9 kc "${PK[@]}" channel reply qt-app 7 "PS 回" --json 2>/dev/null)
    check "kit.ps1 channel say, reply: the same lines and hc messages as kit" 'printf "%s" "$o1" | mj /dev/stdin "assert d=={\"channel\":\"qt-app\",\"id\":7,\"lead\":\"t7f\",\"sent\":True,\"delivered\":{\"to\":\"t7f\",\"tab\":\"t9\",\"state\":\"sent\"}}, d" && printf "%s" "$o2" | mj /dev/stdin "assert d=={\"channel\":\"qt-app\",\"id\":8,\"reply_to\":7,\"tab\":\"t3\",\"sent\":True}, d" && [ "$(grep -v deliver "$CL/qt-app.tsv" | tail -n 2 | cut -f2-)" = "$(printf "say\tdev\tt3\tPS 問\t\nreply\tt7f\tt9\tPS 回\t7")" ] && [ "$(cat "$FHC/log")" = "$(printf "send --json --queue --key chan:qt-app:7 t9 [#qt-app] dev 問：PS 問（回：kit channel reply qt-app 7 '\''…'\''）\nsend --json --queue --key chan:qt-app:8 t3 [#qt-app] t7f 回你的 #7：PS 回")" ]'
fi
FHP="$OF/fakehcp"; mkdir -p "$FHP"; printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\ncase $1 in ls) cat "$(dirname "$0")/ls.json" 2>/dev/null || echo {}; exit;; esac\ncase $1 in get) echo "{\\"pid\\": 1, \\"status\\": \\"idle\\"}"; exit;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\ncase $1 in put) echo "{\\"path\\": \\"/in/$2/$(basename "$3")\\"}";; *) echo "{\\"queued\\":true}";; esac\n' "$FHP" > "$FHP/hc"; chmod +x "$FHP/hc"
printf '<h1>稿</h1>\n' > "$CW/design.html"; : > "$FHP/log"
out=$(PATH="$FHP:$PATH" KIT_TAB=t3 kc "$KIT" channel say qt-app "設計稿看一下" --file design.html --json 2>/dev/null); e1=$(kc "$KIT" channel say qt-app x --file nope.png 2>&1); r1=$?
n=$(printf "%s" "$out" | mj /dev/stdin "print(d[\"id\"])"); o2=$(kc "$KIT" channel show qt-app --json 2>/dev/null)
check "channel say --file: each member (the lead too, not itself) gets it over hc put, the sentence says where it landed; kept with its path; show --json files; a file not there: not_found" 'printf "%s" "$out" | mj /dev/stdin "assert d[\"sent\"] is True and d[\"lead\"]==\"t7f\", d" && [ "$(cat "$FHP/log")" = "$(printf "put t9 %s/design.html\nsend --json --queue --key chan:qt-app:%s t9 [#qt-app] dev 問：設計稿看一下（附檔：/in/t9/design.html）（回：kit channel reply qt-app %s '\''…'\''）" "$CW" "$n" "$n")" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"messages\"][-1][\"files\"]==[{\"name\":\"design.html\",\"path\":sys.argv[3]}], d" "$CW/design.html" && [ $r1 -ne 0 ] && echo "$e1" | grep -q nope.png'
if [ -n "$PWSH" ]; then
    a=$(kc "$KIT" channel show qt-app 2>&1); b=$(kc "${PK[@]}" channel show qt-app 2>&1)
    check "kit.ps1 channel show with a file: the same as kit" '[ -n "$a" ] && [ "$a" = "$b" ]'
fi
# ---------- patrol: your question on a card not answered for ten minutes (not the idle window: you wait for it) (kit 0.31.9, kit api 1.45) ----------
u=$(( $(ls "$TD" | sed -n 's/^\([0-9]*\)\.tsv$/\1/p' | sort -n | tail -n 1) + 1 )); m=$(( $(date +%s) - 1200 ))
printf '%s\tnew\t\t\t問的卡\toffice\n%s\ttake\tdev\tt7\t\t\n%s\treply\t\t\t這個?\tdev\n' $m $m $m > "$TD/$u.tsv"
age() { awk -F'\t' 'BEGIN { OFS = "\t" } { $1 = $1 - 900 } 1' "$TD/$u.tsv" > "$OF/x" && mv "$OF/x" "$TD/$u.tsv"; }
out=$(ok patrol --json 2>/dev/null); [ -z "$PWSH" ] || { o4=$(op patrol --json 2>/dev/null); o5=$(KIT_RS_AS_BASH=1 ok patrol --json 2>/dev/null); }   # (kit.ps1 as kit before #335)
: > "$FHC/log"; PATH="$FHC:$PATH" ok patrol --nudge >/dev/null 2>&1; o1=$(grep "#$u\]" "$FHC/log"); : > "$FHC/log"; PATH="$FHC:$PATH" ok patrol --nudge >/dev/null 2>&1; o2=$(grep "#$u\]" "$FHC/log")
age; PATH="$FHC:$PATH" ok patrol --nudge >/dev/null 2>&1; age; : > "$FHC/log"; PATH="$FHC:$PATH" ok patrol --nudge >/dev/null 2>&1; o3=$(grep "#$u\]" "$FHC/log")
check "office patrol: your question not answered 10 minutes: why user; --nudge: to whom it went, not again within 10 minutes, nudged twice: to the supervisor" 'printf "%s" "$out" | mj /dev/stdin "assert [x for x in d[\"stuck\"] if x[\"id\"]==$u]==[{\"id\":$u,\"why\":\"user\",\"since\":${m}000,\"text\":\"這個?\",\"nudged\":0,\"escalated\":False}], d" && printf "%s\n" "$o1" | grep -qxE "send --json --queue --key task:$u:patrol --ttl [0-9]+ t7 \[#office #$u\] 巡邏：站長問的話還沒回，現在卡在哪？" && [ -z "$o2" ] && printf "%s\n" "$o3" | grep -qxE "send --json --queue --key task:$u:patrol --ttl [0-9]+ t3 \[#office #$u\] 巡邏：#$u 提醒 dev 2 次都沒動（站長問的話還沒回：這個[?]），請改派或決定" && { [ -z "$PWSH" ] || [ "$o4" = "$o5" ]; }'
( cd "$W" && HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$OF/conf" "$KIT" task say "$u" --kind reply "回了" ) >/dev/null 2>&1
check "office patrol: answered (a word from the taker): not listed" 'ok patrol --json 2>/dev/null | mj /dev/stdin "assert all(x[\"id\"]!=$u for x in d[\"stuck\"])"'
if [ -n "$PWSH" ]; then
    printf '%s\treply\t\t\t那個?\tdev\n' $m >> "$TD/$u.tsv"; age; : > "$FHC/log"; PATH="$FHC:$PATH" op patrol --nudge >/dev/null 2>&1
    check "kit.ps1 office patrol --nudge: your question: to whom it went, the same words" 'grep -qxE "send --json --queue --key task:$u:patrol --ttl [0-9]+ t7 \[#office #$u\] 巡邏：站長問的話還沒回，現在卡在哪？" "$FHC/log"'
fi
# ---------- office report: the supervisor's morning report kept in kit; office say --tab: the tab it was said from on the card (kit 0.32.0, kit api 1.46) ----------
o1=$(ok report 2>&1 | grep -v "^昨天的指標"); o2=$(ok report --json 2>/dev/null)   # (yesterday's metrics: kit office metrics' part)
printf '早報\n\n昨天做完 3 件  \n' > "$OF/rep.txt"
o3=$( cd "$W" && HC_TERMINAL_ID=t3 AGENTKIT_CONFIG="$OF/conf" "$KIT" office report --file "$OF/rep.txt" 2>&1)
o4=$(ok report --json 2>/dev/null); o5=$(ok report 2>/dev/null | grep -v "^昨天的指標"); o6=$(ok report "x" --file "$OF/rep.txt" 2>&1); r6=$?
o7=$(ok report "$(head -c 16001 /dev/zero | tr '\0' x)" 2>&1); r7=$?; o8=$(ok report "今天的" --json 2>/dev/null)
check "office report: none yet; --file kept (the tab and its agent, trailing spaces trimmed); read back as text and JSON; words; both, too long: refused" '[ "$o1" = "（還沒有早報）" ] && printf "%s" "$o2" | mj /dev/stdin "m=d.pop(\"metrics\"); assert m is None or m.startswith(\"昨天的指標\"); assert d.pop(\"dropped\")==[]; assert d=={\"at\":None,\"agent\":None,\"tab\":None,\"text\":None,\"commits\":[],\"split\":None}" && [ "$o3" = "早報記下了（kit office report 看）" ] && printf "%s" "$o4" | mj /dev/stdin "assert d[\"text\"]==\"早報\\n\\n昨天做完 3 件\" and d[\"agent\"]==\"boss\" and d[\"tab\"]==\"t3\" and d[\"at\"]>1e12, d" && [ "$(printf "%s\n" "$o5" | sed 1d)" = "$(printf "早報\n\n昨天做完 3 件")" ] && printf "%s\n" "$o5" | head -n 1 | grep -qxF "早報（剛剛，boss t3）" && [ $r6 -ne 0 ] && [ $r7 -ne 0 ] && echo "$o7" | grep -q 太長 && printf "%s" "$o8" | mj /dev/stdin "assert d[\"text\"]==\"今天的\" and d[\"agent\"] is None"'
o1=$(ok say --tab t7 "這格的事開成任務" --json 2>/dev/null); u=$(printf "%s" "$o1" | mj /dev/stdin "print(d[\"id\"])")
o2=$(tk show "$u" --json 2>/dev/null); o3=$(ok say --tab "a b" x 2>&1); r3=$?
check "office say --tab: from in its JSON; a from line, the tab and its agent in the card's tabs and agents, the state still new; a bad tab: usage" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"from\"]==\"t7\"" && grep -q "	from	dev	t7		$" "$TD/$u.tsv" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"tabs\"]==[\"t7\"] and d[\"agents\"]==[\"dev\"] and d[\"state\"]==\"new\", d" && [ $r3 -ne 0 ] && echo "$o3" | grep -q "格子只能是"'
if [ -n "$PWSH" ]; then
    a=$(ok report --json 2>/dev/null); b=$(op report --json 2>/dev/null); o1=$(op say --tab t7 "PS 開成任務" --json 2>/dev/null); u=$(printf "%s" "$o1" | mj /dev/stdin "print(d[\"id\"])")
    check "kit.ps1 office report, say --tab: the same" '[ -n "$a" ] && [ "$a" = "$b" ] && grep -q "	from	dev	t7		$" "$TD/$u.tsv"'
fi
# ---------- your channel question: delivered or not kept (to the supervisor at once when the lead did not get it); this tab's stopcheck lists it until answered; the patrol: 10 minutes for yours (kit 0.32.0, kit api 1.46) ----------
DC="$OF/deliver"; DW="$DC/w"; mkdir -p "$DW" "$DC/hc" "$DC/conf/tabs/t7" "$DC/conf/tabs/t3"; git -C "$DW" init -q
printf 'agent\tdev\n' > "$DC/conf/tabs/t7/tab.tsv"; printf 'agent\tboss\n' > "$DC/conf/tabs/t3/tab.tsv"
printf 'channel.qt.lead=dev\nchannel.qt2.lead=nobody\nchannel.qt3.lead=dev\n' > "$DC/conf/office.conf"
printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\ncase $1 in get) case $2 in t7) echo "{\\"pid\\": 11, \\"status\\": \\"working\\"}";; t3) echo "{\\"pid\\": 12, \\"status\\": \\"idle\\"}";; *) exit 1;; esac;; send) echo "{\\"queued\\":true}";; esac\n' "$DC/hc" > "$DC/hc/hc"; chmod +x "$DC/hc/hc"
dk() { ( cd "$DW" && PATH="$DC/hc:$PATH" AGENTKIT_CONFIG="$DC/conf" "$KIT" "$@" ); }
o1=$(dk channel say qt "所以可以模擬下單了?" --json 2>/dev/null); o2=$(dk channel say qt2 "沒人管的?" 2>/dev/null); o3=$(dk channel say qt2 "再問" --json 2>/dev/null)
o4=$(dk channel show qt --json 2>/dev/null); o5=$(HC_TERMINAL_ID=t7 dk task stopcheck 2>/dev/null); o6=$(HC_TERMINAL_ID=t3 dk task stopcheck --json 2>/dev/null)
check "channel say from you: delivered kept (the lead busy: queued); the lead has no tab: to the supervisor at once; show --json: delivered" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"delivered\"]=={\"to\":\"dev\",\"tab\":\"t7\",\"state\":\"queued\"}, d" && [ "$o2" = "記在 #qt2（訊息 #1），負責的是 nobody，沒送到，改送主管 boss（t3）" ] && printf "%s" "$o3" | mj /dev/stdin "assert d[\"sent\"] is False and d[\"delivered\"]=={\"to\":\"boss\",\"tab\":\"t3\",\"state\":\"sent\"}, d" && grep -q "^send --json --queue --key chan:qt2:1 t3 \[#qt2\] 站長問：沒人管的?（負責的 nobody 沒收到" "$DC/hc/log" && printf "%s" "$o4" | mj /dev/stdin "assert d[\"messages\"][0][\"delivered\"][\"state\"]==\"queued\""'
check "task stopcheck: your channel questions sent to this tab, not answered yet" '[ "$o5" = "頻道 #qt 站長問的還沒回（訊息 #1）：所以可以模擬下單了?（回：kit channel reply qt 1 '"'"'…'"'"'）" ] && printf "%s" "$o6" | mj /dev/stdin "assert [(x[\"kind\"],x[\"channel\"],x[\"msg\"]) for x in d[\"left\"]]==[(\"chan\",\"qt2\",1),(\"chan\",\"qt2\",2)], d"'
HC_TERMINAL_ID=t7 dk channel reply qt 1 "可以了" >/dev/null 2>&1; o1=$(HC_TERMINAL_ID=t7 dk task stopcheck 2>/dev/null); o2=$(dk channel show qt --json 2>/dev/null)
check "channel reply: off this tab's stopcheck; delivered answered" '[ -z "$o1" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"messages\"][0][\"delivered\"][\"state\"]==\"answered\""'
u=$(dk task new "卡上問" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 dk task take "$u" >/dev/null 2>&1; dk task say "$u" "這個好了嗎" >/dev/null 2>&1
o1=$(HC_TERMINAL_ID=t7 dk task stopcheck --json 2>/dev/null); o2=$(HC_TERMINAL_ID=t7 dk task stopcheck --hook </dev/null 2>/dev/null)
HC_TERMINAL_ID=t7 dk task say "$u" --kind reply "好了" >/dev/null 2>&1; o3=$(HC_TERMINAL_ID=t7 dk task stopcheck 2>/dev/null)
check "task stopcheck: your words on its card not answered yet (the Stop hook blocks); answered: off" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"left\"]==[{\"id\":$u,\"kind\":\"user\",\"text\":\"這個好了嗎\"}], d" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"decision\"]==\"block\" and \"站長問的話還沒回\" in d[\"reason\"]" && [ -z "$o3" ]'
v=$(dk task new "沒人接" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); printf 'boss=lead\n' >> "$DC/conf/office.conf"; printf 'agent\tlead\n' > "$DC/conf/tabs/t3/tab.tsv"
o1=$(dk task say "$v" --to ghost "有人嗎" 2>/dev/null)
check "task say from you: not delivered: to the supervisor at once, a notice on the card" '[ "$o1" = "記在任務 #$v 了，沒送到 ghost（它沒有格子），改送主管 lead" ] && grep -q "	notice			沒送到 ghost，改送主管 lead（t3）	lead$" "$DC/conf/notes/tasks/$v.tsv"'
m=$(( $(date +%s) - 700 )); printf '%s\tsay\t\t\t十一分鐘前問的\t\n%s\tsay\tdev\tt7\t agent 問的\t\n' $m $m >> "$DC/conf/notes/channels/qt3.tsv"
o1=$(dk office patrol --json 2>/dev/null)
check "office patrol: your channel question after 10 minutes (not --idle); an agent's: --idle" 'printf "%s" "$o1" | mj /dev/stdin "c=[x for x in d[\"stuck\"] if x[\"why\"]==\"channel\" and x[\"channel\"]==\"qt3\"]; assert [x[\"msg\"] for x in c]==[1], c"'
: > "$DC/hc/log"; o1=$(HC_TERMINAL_ID=t3 dk channel say qt "站長說先做 A" --for t9 --json 2>/dev/null); o2=$(dk channel show qt --json 2>/dev/null); o3=$(dk channel list --json 2>/dev/null)
e1=$(dk channel say qt x --for "a b" --json 2>/dev/null); r1=$?; o4=$(dk channel show qt 2>/dev/null)
check "channel say --for: passed on for another tab (kept, show --json for, the lead told who said it); show/list --json: lead_tab (the lead's tab as kit finds it, none: null); a bad --for: usage" 'printf "%s" "$o2" | mj /dev/stdin "m=d[\"messages\"][-1]; assert d[\"lead_tab\"]==\"t7\" and (m[\"from\"], m[\"for\"], m[\"text\"])==(\"lead\",\"t9\",\"站長說先做 A\") and d[\"messages\"][0][\"for\"] is None, d" && grep -q "^send .* t7 \[#qt\] lead（代 t9） 問：站長說先做 A" "$DC/hc/log" && printf "%s" "$o3" | mj /dev/stdin "assert [(x[\"name\"], x[\"lead_tab\"]) for x in d[\"channels\"]]==[(\"qt\",\"t7\"),(\"qt2\",None),(\"qt3\",\"t7\"),(\"w\",\"t3\")], d" && printf "%s" "$o4" | grep -q "^#[0-9]* lead（代 t9）" && [ $r1 -ne 0 ] && printf "%s" "$e1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"usage\""'
if [ -n "$PWSH" ]; then
    h=$(dk channel list --json 2>/dev/null); i=$( cd "$DW" && PATH="$DC/hc:$PATH" AGENTKIT_CONFIG="$DC/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" channel list --json 2>/dev/null)
    a=$(dk channel show qt --json 2>/dev/null); b=$( cd "$DW" && PATH="$DC/hc:$PATH" AGENTKIT_CONFIG="$DC/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" channel show qt --json 2>/dev/null)
    c=$(HC_TERMINAL_ID=t3 dk task stopcheck --json 2>/dev/null); e=$( cd "$DW" && HC_TERMINAL_ID=t3 PATH="$DC/hc:$PATH" AGENTKIT_CONFIG="$DC/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task stopcheck --json 2>/dev/null)
    o1=$( cd "$DW" && PATH="$DC/hc:$PATH" AGENTKIT_CONFIG="$DC/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" channel say qt2 "PS 問" --json 2>/dev/null)
    f=$( cd "$DW" && PATH="$DC/hc:$PATH" AGENTKIT_CONFIG="$DC/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol --json 2>/dev/null); g=$(dk office patrol --json 2>/dev/null)
    check "kit.ps1 channel show, stopcheck, say to the supervisor, patrol: the same" '[ -n "$a" ] && [ "$a" = "$b" ] && [ "$c" = "$e" ] && printf "%s" "$o1" | mj /dev/stdin "assert d[\"delivered\"]=={\"to\":\"lead\",\"tab\":\"t3\",\"state\":\"sent\"}, d" && [ "$f" = "$g" ] && [ -n "$h" ] && [ "$h" = "$i" ]'
fi
# ---------- kit office metrics: does the office keep its card rules, day by day; under target 2 days: an action on improve_task=; at target 3 days: 達標 (kit 0.32.3, kit api 1.52) ----------
MD="$T/mx"; mkdir -p "$MD/w" "$MD/hc" "$MD/conf/tabs/t2" "$MD/conf/tabs/t4" "$MD/conf/notes/tasks"; git -C "$MD/w" init -q
printf 'agent\tdev\n' > "$MD/conf/tabs/t2/tab.tsv"; printf 'agent\tops\n' > "$MD/conf/tabs/t4/tab.tsv"
printf 'machine=mac\nchannel.app.repos=app\nchannel.app.agents=dev,far/t2,gone/t5\nimprove_task=1\nimprove_agent=boss\n' > "$MD/conf/office.conf"
set -- $(date '+%s %H %M %S'); MB=$(( $1 - 10#$2 * 3600 - 10#$3 * 60 - 10#$4 )); Y=$((MB - 43200)); set --
D0=$(date -v-1d +%Y-%m-%d 2>/dev/null || date -d yesterday +%Y-%m-%d); D1=$(date -v-2d +%Y-%m-%d 2>/dev/null || date -d '2 days ago' +%Y-%m-%d)
D2=$(date -v-3d +%Y-%m-%d 2>/dev/null || date -d '3 days ago' +%Y-%m-%d); D3=$(date -v-4d +%Y-%m-%d 2>/dev/null || date -d '4 days ago' +%Y-%m-%d)
A="$HOME/src/app"; mkdir -p "$A"; git -C "$A" init -q; git -C "$A" config user.email t@t; git -C "$A" config user.name t
mc() { GIT_AUTHOR_DATE="$Y +0000" GIT_COMMITTER_DATE="$Y +0000" git -C "$A" commit -q --allow-empty -m "$1"; }
mc "$(printf 'a\n\nTask: 2\nHerdr: mac/t2')"; mc "$(printf 'b\n\nHerdr: mac/t4')"; mc "c"; git -C "$A" commit -q --allow-empty -m "today, not counted"
S1=$(git -C "$A" rev-parse HEAD~3)
TM="$MD/conf/notes/tasks"; o=$((Y - 5 * 86400))
printf '%s\tnew\t\t\t改善規矩\toffice\n' $o > "$TM/1.tsv"
printf '%s\tnew\tdev\tt2\t做 A\tapp\n%s\treply\tdev\tt2\t我先做畫面\t\n%s\tact\tdev\tt2\t等 CI 綠\t|dev\n%s\tact\tdev\tt2\t等審查\t|dev\n%s\twait\tdev\tt2\tci:abc\t2|\n' $Y $((Y + 60)) $((Y + 90)) $((Y + 95)) $((Y + 96)) > "$TM/2.tsv"
printf '%s\tnew\t\t\t做 B\tapp\n%s\ttake\tops\tt4\t\t\n%s\tnotice\t\t\t事件：ci abc1234 紅（app）\t\n%s\treply\tops\tt4\t我看一下\t\n' $o $Y $((Y + 10)) $((Y + 20)) > "$TM/3.tsv"
printf '%s\tnew\t\t\tCI 紅：app\tapp\n%s\tset\t\t\tci:abc5678\tevent\n%s\treply\t\t\tci abc5678 紅\t\n%s\tact\t\t\t看 CI 為什麼紅\t|boss\n' $Y $Y $Y $Y > "$TM/4.tsv"
printf '%s\tnew\tdev\tt2\t做完的\tapp\n%s\tfyi\tdev\tt2\t照舊做\t\n%s\tdone\tdev\tt2\t下次\t\n' $Y $((Y + 20)) $((Y + 30)) > "$TM/5.tsv"
{ printf '%s\tt2\town\n%s\tt2\town\n%s\tt2\tdeny\n%s\tt4\tauto\n%s\tt4\tdeny\n' $Y $Y $Y $Y $Y; printf '%s\tt2\tdeny\n%s\tt4\tdeny\n' $((MB + 10)) $((MB - 2 * 86400)); } > "$MD/conf/office-sends.tsv"
printf '%s\tsend\t1\t4\t25\tt2×3\n%s\tsplit\t2\t2\t100\t\n%s\tsplit\t3\t3\t100\t\n%s\tflow\t1\t2\t50\t#9×1\n%s\tsplit\t1\t2\t50\tt9×1\n' "$D1" "$D1" "$D2" "$D1" "$D3" > "$MD/conf/office-metrics.tsv"
SF=$(printf '%064d' 0 | tr 0 f)
printf '#!/bin/sh\ncase "$1 $2 $3" in "exec --on far") printf "commit\\t%s\\t1\\tfar/t2\\ncommit\\t%s\\t0\\tfar/t2\\nsend\\tt2\\t3\\t0\\t1\\ncommit\\tbad\\t1\\tx\\nsend\\tt;rm\\t1\\t0\\t0\\n";; "exec --on gone") exit 1;; *) printf "%%s\\n" "$*" >> "%s/log";; esac\n' "$S1" "$SF" "$MD/hc" > "$MD/hc/hc"; chmod +x "$MD/hc/hc"
mk() { ( cd "$MD/w" && PATH="$MD/hc:$PATH" AGENTKIT_CONFIG="$MD/conf" "$KIT" "$@" ); }
[ -z "$PWSH" ] || cp -R "$MD/conf" "$MD/conf2"
o1=$(mk office metrics 2>"$MD/err"); rc=$?; o2=$(mk office metrics --json 2>/dev/null); c1=$(cut -f2- "$TM/1.tsv"); n1=$(wc -l < "$MD/conf/office-metrics.tsv" | tr -d ' ')
o3=$(mk office metrics --raw 2>/dev/null); o4=$(mk office report 2>/dev/null); o5=$(mk office report --json 2>/dev/null)
e1=$(mk office metrics --days 0 2>&1); r1=$?; e2=$(mk office metrics extra 2>&1); r2=$?
check "office metrics: yesterday's rows (commits deduped across machines, a machine not reached: 沒量到, bad remote lines dropped; the misses by who)" '[ $rc -eq 0 ] && [ "$(grep "^$D0	" "$MD/conf/office-metrics.tsv")" = "$(printf "%s\tcommit\t1\t4\t25\tmac/t4×1,far/t2×1\n%s\tsend\t5\t9\t55\tt4×2,t2×1,far/t2×1\n%s\tsplit\t3\t3\t100\t\n%s\tflow\t2\t4\t50\t#4×1,#3×1\n%s\twait\t1\t2\t50\tdev×1\n%s\tci\t1\t2\t50\t#4×1\n%s\tcommit@mac\t1\t3\t33\tmac/t4×1\n%s\tsend@mac\t2\t5\t40\tt4×2,t2×1\n%s\tcommit@far\t1\t2\t50\tfar/t2×1\n%s\tsend@far\t3\t4\t75\tfar/t2×1\n%s\tcommit@gone\t-\t-\t-\t沒量到\n%s\tsend@gone\t-\t-\t-\t沒量到" $D0 $D0 $D0 $D0 $D0 $D0 $D0 $D0 $D0 $D0 $D0 $D0)" ]'
check "office metrics: under target 2 days measured: an action on improve_task= for improve_agent= (the misses named); at target 3 days after one under: 達標 once" '[ "$(sed 1d "$TM/1.tsv" | cut -f2,3,4,5,6)" = "$(printf "act\t\t\thc send 自己標卡 只有 55%%（目標 90%%），主要是 t4×2、t2×1、far/t2×1：補機制\t|boss\nnotice\t\t\t達標：接卡後有講分工 連 3 天到目標（100%%，目標 90%%）\t\nact\t\t\t開著的卡沒卡住 只有 50%%（目標 90%%），主要是 #4×1、#3×1：補機制\t|boss")" ]'
check "office metrics: text (today, each machine, the trend, 沒量到); measured once a day (again: nothing added)" 'printf "%s\n" "$o1" | head -n 4 | grep -qxF "  各台：mac 33%（1/3）、far 50%（1/2）、gone 沒量到" && printf "%s\n" "$o1" | grep -qxF "hc send 自己標卡：55%（5/9），目標 90%，沒到：t4×2、t2×1、far/t2×1" && printf "%s\n" "$o1" | grep -qxF "  近 4 天：${D3#*-}"" 50%、${D2#*-} 100%、${D1#*-} 100%、${D0#*-} 100%" && [ "$(printf "%s\n" "$o1" | tail -n 1)" = "沒量到：gone（連不到那台，不算 0）" ] && [ "$n1" = 17 ] && [ "$(cut -f2- "$TM/1.tsv")" = "$c1" ]'
cp -R "$MD/conf" "$MD/confz"; printf '%s\tcommit\t0\t0\t-\t\n%s\tcommit@idle\t0\t0\t-\t\n%s\tcommit@gone\t-\t-\t-\t沒量到\n' $D0 $D0 $D0 > "$MD/confz/office-metrics.tsv"
z1=$( cd "$MD/w" && PATH="$MD/hc:$PATH" AGENTKIT_CONFIG="$MD/confz" "$KIT" office metrics 2>/dev/null)
z2=""; [ -z "$PWSH" ] || z2=$( cd "$MD/w" && PATH="$MD/hc:$PATH" AGENTKIT_CONFIG="$MD/confz" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office metrics 2>/dev/null)
check "office metrics: a machine reached with nothing that day (0/0): 沒有資料, not 沒量到 (only the one not reached is)" 'printf "%s\n" "$z1" | grep -qxF "  各台：idle 沒有資料、gone 沒量到" && [ "$(printf "%s\n" "$z1" | tail -n 1)" = "沒量到：gone（連不到那台，不算 0）" ] && { [ -z "$PWSH" ] || [ "$z2" = "$z1" ]; }'
check "office metrics --json: today, target, ok, miss, machines, trend (days with rows), unmeasured" 'printf "%s" "$o2" | mj /dev/stdin "m={x[\"name\"]:x for x in d[\"metrics\"]}; assert d[\"date\"]==\"$D0\" and list(m)==[\"commit\",\"send\",\"split\",\"flow\",\"wait\",\"ci\"] and m[\"send\"][\"pct\"]==55 and m[\"send\"][\"ok\"] is False and m[\"split\"][\"ok\"] is True and m[\"send\"][\"miss\"][0]=={\"who\":\"t4\",\"n\":2} and m[\"commit\"][\"machines\"]==[{\"machine\":\"mac\",\"yes\":1,\"all\":3,\"pct\":33},{\"machine\":\"far\",\"yes\":1,\"all\":2,\"pct\":50},{\"machine\":\"gone\",\"yes\":None,\"all\":None,\"pct\":None}] and [t[\"pct\"] for t in m[\"split\"][\"trend\"]]==[50,100,100,100] and m[\"split\"][\"machines\"]==[] and d[\"unmeasured\"]==[\"gone\"], d"'
check "office metrics --raw: this machine's part (commits: sha, Task or not, Herdr:; each tab's sends); report: one line, --json metrics; --days 0, a word: usage" '[ "$(printf "%s\n" "$o3" | grep "^commit" | cut -f1,3,4)" = "$(printf "commit\t0\t\ncommit\t0\tmac/t4\ncommit\t1\tmac/t2")" ] && [ "$(printf "%s\n" "$o3" | grep "^send")" = "$(printf "send\tt2\t2\t0\t1\nsend\tt4\t0\t1\t1")" ] && printf "%s\n" "$o4" | grep -qxF "昨天的指標沒到目標：commit 有寫 Task 25%、hc send 自己標卡 55%、開著的卡沒卡住 50%、說在等的行動有 --wait 50%、CI 紅後卡上有討論 50%（kit office metrics 看）" && printf "%s" "$o5" | mj /dev/stdin "assert d[\"metrics\"].startswith(\"昨天的指標沒到目標：\")" && [ $r1 -ne 0 ] && [ $r2 -ne 0 ]'
if [ -n "$PWSH" ]; then
    mp() { ( cd "$MD/w" && PATH="$MD/hc:$PATH" AGENTKIT_CONFIG="$MD/conf2" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" "$@" ); }
    a=$(mp office metrics 2>/dev/null); b=$(mp office metrics --json 2>/dev/null); c=$(mp office metrics --raw 2>/dev/null); e=$(mp office report --json 2>/dev/null)
    check "kit.ps1 office metrics: the same rows, actions, text, JSON, --raw, report" '[ "$(cat "$MD/conf2/office-metrics.tsv")" = "$(cat "$MD/conf/office-metrics.tsv")" ] && [ "$(cut -f2- "$MD/conf2/notes/tasks/1.tsv")" = "$c1" ] && [ "$a" = "$o1" ] && [ "$b" = "$o2" ] && [ "$c" = "$o3" ] && [ "$e" = "$o5" ]'
fi
# ---------- patrol: the same thing done 3 times on a card: an action 做成機制 for who took it, once (kit 0.32.8, kit api 1.55) ----------
RP="$T/repeat"; mkdir -p "$RP/conf/notes/tasks" "$RP/w"; now=$(date +%s)
printf '%s\tnew\t\t\t修 PR\tkit\n%s\ttake\tdev\tt7\t\t\n%s\treply\tdev\tt7\t重新 approve PR #12（sha abc1234def）\t\n%s\treply\tdev\tt7\t重新approve PR #13, sha 9f8e7d6c5b\t\n%s\tact\tdev\tt7\t重新 approve PR #14 sha 1234567\t|\n%s\treply\tdev\tt7\t收到\t\n%s\treply\tdev\tt7\t收到\t\n%s\treply\tdev\tt7\t收到\t\n' $now $now $((now - 7200)) $((now - 3600)) $now $now $now $now > "$RP/conf/notes/tasks/1.tsv"   # (an hour apart: not a resend)
printf '%s\tnew\t\t\t做完的\t\n%s\treply\t\t\t同一句話同一句話\t\n%s\treply\t\t\t同一句話同一句話\t\n%s\treply\t\t\t同一句話同一句話\t\n%s\tdone\t\t\tx\t\n' $now $now $now $now $now > "$RP/conf/notes/tasks/2.tsv"
cp -R "$RP/conf" "$RP/conf2"; cp -R "$RP/conf" "$RP/conf3"
rp() { ( cd "$RP/w" && AGENTKIT_CONFIG="$RP/$1" "${@:2}" ); }
o1=$(rp conf "$KIT" office patrol 2>&1); o2=$(rp conf "$KIT" office patrol --json 2>/dev/null); o3=$(rp conf3 "$KIT" office patrol --json 2>/dev/null)
check "office patrol: the same words 3 times (shas, digits, punctuation, spaces left out; short ones and done cards not): an action 做成機制 for who took it, a notice, said; again: not added twice" '[ "$(printf "%s\n" "$o1" | head -n 1)" = "任務 #1 同一件事做了 3 次：重新 approve PR #12（sha abc1234def）→ 加了行動『做成機制』" ] && [ "$(tail -n 2 "$RP/conf/notes/tasks/1.tsv" | cut -f2,5,6)" = "$(printf "act\t做成機制：重新 approve PR #12（sha abc1234def）\t|dev\nnotice\t巡邏：同一件事做了 3 次：重新 approve PR #12（sha abc1234def） → 加了行動『做成機制』\t")" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"repeats\"]==[], d" && printf "%s" "$o3" | mj /dev/stdin "assert d[\"repeats\"]==[{\"id\":1,\"text\":\"重新 approve PR #12（sha abc1234def）\",\"count\":3}], d" && [ "$(grep -c "	做成機制：" "$RP/conf/notes/tasks/1.tsv")" = 1 ] && [ "$(wc -l < "$RP/conf/notes/tasks/2.tsv" | tr -d " ")" = 5 ]'
if [ -n "$PWSH" ]; then
    a=$(rp conf2 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol --json 2>/dev/null)
    check "kit.ps1 office patrol: the same repeats JSON, the same lines on the card" '[ "$a" = "$o3" ] && [ "$(cut -f2- "$RP/conf2/notes/tasks/1.tsv")" = "$(cut -f2- "$RP/conf/notes/tasks/1.tsv")" ]'
fi
# a program's message on a card (a probe through hc: home/jay, no tab) 3 times: not someone doing it again (#90 action 30)
RQ="$T/repeat2"; mkdir -p "$RQ/conf/notes/tasks" "$RQ/w"; now=$(date +%s)
printf '%s\tnew\t\t\t下單線\tqt\n%s\ttake\tdev\tt7\t\t\n' $now $now > "$RQ/conf/notes/tasks/1.tsv"
for _ in 1 2 3; do printf '%s\treply\t\thome/jay\t[#qt #1] 下單線探針（387）：恢復正常\t\n' $now >> "$RQ/conf/notes/tasks/1.tsv"; done; cp -R "$RQ/conf" "$RQ/conf2"
q1=$(cd "$RQ/w" && AGENTKIT_CONFIG="$RQ/conf" "$KIT" office patrol 2>&1)
check "office patrol: a program's message 3 times (home/jay, no tab): not a repeat, no 做成機制" 'case $q1 in *同一件事做了*) false;; *) ! grep -q 做成機制 "$RQ/conf/notes/tasks/1.tsv";; esac'
if [ -n "$PWSH" ]; then q2=$(cd "$RQ/w" && AGENTKIT_CONFIG="$RQ/conf2" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol 2>&1)
    check "kit.ps1 office patrol: the same" 'case $q2 in *同一件事做了*) false;; *) ! grep -q 做成機制 "$RQ/conf2/notes/tasks/1.tsv";; esac'; fi
# #152 action 74 (kit-rs): the same words 3 times within 30 minutes: a resend, not a repeat; done 3 times an hour apart by another tab:
# 做成機制 for that tab (who wrote them most), not the card's owner, its title cut where a phrase ends
if [ -n "${KIT_RS:-}" ] && [ -z "${KIT_RS_AS_BASH:-}" ]; then
    RR="$T/repeat3"; mkdir -p "$RR/conf/notes/tasks" "$RR/w"; now=$(date +%s); tx='setup 588 照新底重出：線上 app-ci 換過了，原本的底是 1a2b3c4d，現在 300add06，你的 .new 要照新底重出再送審'
    printf '%s\tnew\t\t\t重送\tkit\n%s\ttake\tdev\tt7\t\t\n' $now $now > "$RR/conf/notes/tasks/1.tsv"
    for i in 20 10 0; do printf '%s\tfyi\t\thome/t2\t同一則通知重送了三次在三十秒內\t\n' $((now - i)) >> "$RR/conf/notes/tasks/1.tsv"; done
    printf '%s\tnew\t\t\t重出\tkit\n%s\ttake\tdev\tt7\t\t\n' $now $now > "$RR/conf/notes/tasks/2.tsv"
    for i in 7200 3600 0; do printf '%s\treply\t\tt56k\t%s\t\n' $((now - i)) "$tx" >> "$RR/conf/notes/tasks/2.tsv"; done
    r3=$(cd "$RR/w" && AGENTKIT_CONFIG="$RR/conf" "$KIT" office patrol 2>&1)
    check "office patrol (#152 action 74): 3 times in 30 seconds: a resend, no 做成機制; 3 times an hour apart by t56k: 做成機制 for t56k (not the owner dev), cut where a phrase ends" '! grep -q 做成機制 "$RR/conf/notes/tasks/1.tsv" && [ "$(grep "	act	" "$RR/conf/notes/tasks/2.tsv" | cut -f5,6)" = "$(printf "做成機制：setup 588 照新底重出：線上 app-ci 換過了\t|t56k")" ] || { printf "%s\n" "$r3"; cat "$RR/conf/notes/tasks/2.tsv"; false; }'
fi
# patrol: 3 cards of one channel stuck 4 hours or more (not yours to decide): one card for the supervisor to find the root cause, once (jay 12/8)
RC="$T/rca"; mkdir -p "$RC/w" "$RC/conf/notes/tasks" "$RC/conf/tabs/t3"; printf 'agent\tboss\n' > "$RC/conf/tabs/t3/tab.tsv"
o=$(( $(date +%s) - 18000 )); for n in 1 2 3; do printf '%s\tnew\t\t\t卡 %s\tqt-app\n%s\ttake\tdev\tt7\t\t\n' $o $n $o > "$RC/conf/notes/tasks/$n.tsv"; done
printf '%s\tnew\t\t\t別的頻道\tweb\n%s\ttake\tdev\tt7\t\t\n' $o $o > "$RC/conf/notes/tasks/4.tsv"
cp -R "$RC/conf" "$RC/conf2"
r1=$(cd "$RC/w" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$RC/conf" "$KIT" office patrol 2>&1); r2=$(cd "$RC/w" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$RC/conf" "$KIT" office patrol --json 2>/dev/null)
check "office patrol: 3 cards of #qt-app quiet 5 hours: a root-cause card (an action for the supervisor, woken), once; #web's one card: none" 'case $r1 in *"開了任務 #5 找根因：#qt-app 3 張卡（很久沒有動靜 3 張）"*) true;; *) false;; esac && [ "$(head -n 1 "$RC/conf/notes/tasks/5.tsv" | cut -f2,5,6)" = "$(printf "new\t根因：#qt-app 的 3 張卡卡住超過 4 小時（很久沒有動靜 3 張）\tqt-app")" ] && grep -q "	act	.*找共同的根因、改成機制：#3 #2 #1（很久沒有動靜 3 張）.*	|boss$" "$RC/conf/notes/tasks/5.tsv" && [ "$(cut -f1,2 "$RC/conf/notes/tasks/rca.tsv")" = "$(printf "qt-app\t5")" ] && [ ! -f "$RC/conf/notes/tasks/6.tsv" ] && printf "%s" "$r2" | mj /dev/stdin "assert d[\"stuck\"]"'
if [ -n "$PWSH" ]; then r3=$(cd "$RC/w" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$RC/conf2" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol 2>&1)
    check "kit.ps1 office patrol: the same root-cause card" '[ "$(cut -f2,3,5,6 "$RC/conf/notes/tasks/5.tsv" | grep -v notice)" = "$(cut -f2,3,5,6 "$RC/conf2/notes/tasks/5.tsv" | grep -v notice)" ] && [ ! -f "$RC/conf2/notes/tasks/6.tsv" ]'; fi
# patrol: a card not done that no tab took 4 hours after it was opened: the supervisor takes it and is told (#185)
BT="$T/bosstake"; mkdir -p "$BT/w" "$BT/conf/notes/tasks" "$BT/conf/tabs/t3"; printf 'agent\tboss\n' > "$BT/conf/tabs/t3/tab.tsv"
o=$(( $(date +%s) - 18000 )); y=$(( $(date +%s) - 3600 ))
printf '%s\tnew\t\t\t沒人接\tweb\n' $o > "$BT/conf/notes/tasks/1.tsv"; printf '%s\tnew\t\t\t有人接\tweb\n%s\ttake\tdev\tt7\t\t\n' $o $o > "$BT/conf/notes/tasks/2.tsv"
printf '%s\tnew\t\t\t才一小時\tweb\n' $y > "$BT/conf/notes/tasks/3.tsv"; printf '%s\tnew\t\t\t做完了\tweb\n%s\tdone\t\t\tx\t\n' $o $o > "$BT/conf/notes/tasks/4.tsv"
printf '%s\tnew\t\t\t接了又放\tweb\n%s\ttake\tdev\tt7\t\t\n%s\toff\tdev\tt7\t\t\n' $o $o $o > "$BT/conf/notes/tasks/5.tsv"
printf '%s\tnew\t\t\t派了行動\tweb\n%s\tact\tdev\tt7\t做一\t|home/t1d\n' $o $o > "$BT/conf/notes/tasks/6.tsv"   # (#198: an open action given to a tab, a goal card: someone has it)
printf '%s\tnew\t\t\t目標卡\tweb\n%s\tset\tdev\tt7\tt2|1|x|y\tgoalcard\n' $o $o > "$BT/conf/notes/tasks/7.tsv"
cp -R "$BT/conf" "$BT/conf2"; : > "$FHC/log"
b1=$(cd "$BT/w" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$BT/conf" "$KIT" office patrol 2>&1); b2=$(cd "$BT/w" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$BT/conf" "$KIT" office patrol 2>&1)
check "office patrol: cards no tab took 4 hours after opened (one let go too): the supervisor takes them, told over hc; taken, an hour old, done: not; again: not twice" 'case $b1 in *"任務 #1 5 小時前開的，沒人接：交給 boss"*"任務 #5 5 小時前開的，沒人接：交給 boss"*) true;; *) false;; esac && case $b2 in *沒人接*) false;; *) true;; esac && for n in 1 5; do [ "$(grep -c "	take	boss	t3	" "$BT/conf/notes/tasks/$n.tsv")" = 1 ] || exit 1; done && ! grep -q "	take	boss" "$BT/conf/notes/tasks/2.tsv" "$BT/conf/notes/tasks/3.tsv" "$BT/conf/notes/tasks/4.tsv" && grep -q "t3 .*巡邏：這張卡 5 小時前開的，到現在都沒有人接，交給主管接" "$FHC/log"'
check "office patrol: a card with an open action given to a tab, a goal card: not handed to the supervisor (#198: #158 was home/t1d's)" '! grep -q "	take	" "$BT/conf/notes/tasks/6.tsv" && ! grep -q "	take	" "$BT/conf/notes/tasks/7.tsv" && case $b1 in *"任務 #6 "*|*"任務 #7 "*) false;; *) true;; esac'
# a card started with its split made already: the channel line says who does what, no one is to answer it (#198: #101-#108 listed 還沒回 for hours)
mkdir -p "$BT/conf3/notes/channels"; printf '%s\tsay\tdev\tt7\t[#web #1] 開工：沒人接。分工：前端（t7）\t\n%s\tsay\tdev\tt7\t誰可以看一下登入頁？\t\n' $o $o > "$BT/conf3/notes/channels/web.tsv"
c1=$(cd "$BT/w" && AGENTKIT_CONFIG="$BT/conf3" "$KIT" office patrol --json 2>/dev/null | mj /dev/stdin "print([x['msg'] for x in d['stuck'] if x['why'] == 'channel'])")
check "office patrol: a 開工 line whose split was made already is not a question waiting (a real one still is)" '[ "$c1" = "[2]" ]'
if [ -n "$PWSH" ]; then c2=$(cd "$BT/w" && AGENTKIT_CONFIG="$BT/conf3" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol --json 2>/dev/null | mj /dev/stdin "print([x['msg'] for x in d['stuck'] if x['why'] == 'channel'])")
    check "kit.ps1 office patrol: the same channel question only" '[ "$c2" = "[2]" ]'; fi
if [ -n "$PWSH" ]; then b3=$(cd "$BT/w" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$BT/conf2" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol 2>&1)
    check "kit.ps1 office patrol: the same cards taken by the supervisor" 'for n in 1 2 3 4 5 6 7; do [ "$(cut -f2-6 "$BT/conf/notes/tasks/$n.tsv" | grep -v "	reply	")" = "$(cut -f2-6 "$BT/conf2/notes/tasks/$n.tsv" | grep -v "	reply	")" ] || exit 1; done'; fi
# patrol: a tab stopped half an hour with actions of its own not waiting for anything (touched or not): woken, once an hour;
# woken twice and still stopped: the supervisor told (jay 12/9 00:4x: 「現在都沒人動了」, #185)
HD="$T/held"; mkdir -p "$HD/w" "$HD/conf/notes/tasks" "$HD/conf/tabs/t3" "$HD/conf/tabs/t7" "$HD/conf/tabs/t8" "$HD/hc"
printf 'agent\tboss\n' > "$HD/conf/tabs/t3/tab.tsv"; printf 'agent\tdev\n' > "$HD/conf/tabs/t7/tab.tsv"; printf 'agent\tqa\n' > "$HD/conf/tabs/t8/tab.tsv"
o=$(( $(date +%s) - 3600 ))
printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; "get t7 --json") echo "{\\"status\\":\\"done\\",\\"status_ms\\":%s000}"; exit 0;; "get t8 --json") echo "{\\"status\\":\\"working\\",\\"status_ms\\":%s000}"; exit 0;; "get t3 --json") echo "{\\"status\\":\\"working\\",\\"status_ms\\":%s000}"; exit 0;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\necho "{\\"queued\\":true}"\n' $o $o $o "$HD/hc" > "$HD/hc/hc"; chmod +x "$HD/hc/hc"
printf '%s\tnew\t\t\t卡一\tweb\n%s\ttake\tdev\tt7\t\t\n%s\tact\tdev\tt7\t修登入頁\t|dev\n%s\treply\tdev\tt7\t在改了\t\n%s\tact\tdev\tt7\t等 CI\t|dev\n%s\twait\tdev\tt7\tci:abc1234\t2|\n' $o $o $o $o $o $o > "$HD/conf/notes/tasks/1.tsv"
printf '%s\tnew\t\t\t卡二\tweb\n%s\ttake\tqa\tt8\t\t\n%s\tact\tqa\tt8\t測登入頁\t|qa\n' $o $o $o > "$HD/conf/notes/tasks/2.tsv"
cp -R "$HD/conf" "$HD/conf2"
hp() { ( cd "$HD/w" && PATH="$HD/hc:$PATH" AGENTKIT_CONFIG="$HD/$1" "${@:2}" ); }
: > "$HD/hc/log"; h1=$(hp conf "$KIT" office patrol 2>&1); l1=$(cat "$HD/hc/log"); : > "$HD/hc/log"; h2=$(hp conf "$KIT" office patrol 2>&1); l2=$(cat "$HD/hc/log")
awk -F'\t' -v t=$(( $(date +%s) - 4000 )) 'BEGIN { OFS = FS } { $2 = t; $3 = 2; print }' "$HD/conf/notes/tasks/held.tsv" > "$HD/x" && mv "$HD/x" "$HD/conf/notes/tasks/held.tsv"
: > "$HD/hc/log"; h3=$(hp conf "$KIT" office patrol 2>&1); l3=$(cat "$HD/hc/log")
check "office patrol: a tab stopped an hour with an action of its own not waiting (touched too): told which (the one waiting: not; a working tab: not); again within the hour: not; told twice already: the supervisor (#185)" 'case $h1 in *"叫醒 dev：停了 60 分，1 項沒在等東西"*) true;; *) false;; esac && printf "%s\n" "$l1" | grep -q " t7 巡邏：你停了 60 分，卡上還有 1 項派給你、沒在等東西的行動：#1 行動 1：修登入頁。" && ! printf "%s\n" "$l1" | grep -q " t8 " && ! printf "%s\n" "$l2" | grep -q "巡邏：你停了" && case $h3 in *"dev 停著叫不動：交給 boss（1 項）"*) true;; *) false;; esac && printf "%s\n" "$l3" | grep -q " t3 巡邏：dev 停了 60 分，手上 1 項沒在等東西的行動，叫了兩次沒動：請改派或收卡" || { printf "%s\n---\n%s\n---\n%s\n" "$h1" "$l1" "$h3" >&2; false; }'
if [ -n "$PWSH" ]; then
    : > "$HD/hc/log"; p1=$(hp conf2 "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol 2>&1); pl=$(cat "$HD/hc/log")
    check "kit.ps1 office patrol: the same tab woken" 'case $p1 in *"叫醒 dev：停了 60 分，1 項沒在等東西"*) true;; *) false;; esac && printf "%s\n" "$pl" | grep -q " t7 巡邏：你停了 60 分，卡上還有 1 項派給你、沒在等東西的行動：#1 行動 1：修登入頁。" || { printf "%s\n" "$p1" >&2; false; }'
fi
finish
