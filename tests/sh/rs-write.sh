#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291) writes: kit task, kit pending, kit event by kit-rs leave the very bytes bash left ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. One run of steps through unix/kit; each step at a fixed time (a fake date,
# KIT_RS_NOW) in one of three time zones, a fake hc that logs what it is asked. After each step: its stdout, stderr and exit
# code, the hc log and the whole state folder (cards, shots, events, proof warnings) against what bash did there (kit task and
# kit pending have no bash any more: tests/sh/rs-write-gold.txt keeps a sha256 of each, from when bash and kit-rs were checked
# the same, byte for byte; KIT_RS_GOLD=make: written there).
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS

# ---------- the fakes: date at KIT_RS_NOW (any +format), hc that logs; kit-rs wrapped to count what it did ----------
F="$T/wfake"; mkdir -p "$F"
if /bin/date -d @0 +%s >/dev/null 2>&1; then DA='-d @$KIT_RS_NOW'; else DA='-r $KIT_RS_NOW'; fi
# (yesterday too, -v-1d and -d yesterday: kit office patrol's metric_day; else the day the tests run)
printf '#!/bin/sh\ncase "$1" in +*) [ -n "$KIT_RS_NOW" ] && exec /bin/date %s "$@";; -v-1d) [ -n "$KIT_RS_NOW" ] && { shift; KIT_RS_NOW=$((KIT_RS_NOW - 86400)); exec /bin/date %s "$@"; };; -d) [ -n "$KIT_RS_NOW" ] && [ "$2" = yesterday ] && { shift 2; KIT_RS_NOW=$((KIT_RS_NOW - 86400)); exec /bin/date %s "$@"; };; esac\nexec /bin/date "$@"\n' "$DA" "$DA" "$DA" > "$F/date"
cat > "$F/hc" <<'SH'
#!/bin/sh
printf '%s\n' "$*" >> "$HCLOG"
case "$*" in *--help) echo "usage: --ttl --queue --digest --now"; exit 0;; esac
case "$1 $2" in
    "machine ls") echo '{"machines": [{"name": "off", "state": "disconnected"}, {"name": "home", "state": "connected"}]}'; exit 0;;
    "get t9") echo '{"foreground": {"name": "bash"}}'; exit 0;;
    "ls --json") echo '{"terminals": [{"address": "t9", "agent": "claude", "state": "live", "status": "blocked", "turn": 0, "where": "w", "cwd": "/x"}, {"address": "home/t5", "agent": "claude", "state": "live", "status": "error", "turn": 3}]}'; exit 0;;
    "get home/t5") echo '{"foreground": {"name": "claude"}, "msg": "You have hit your limit · resets 3am"}'; exit 0;;
    "get lead1") echo '{"foreground": {"name": "claude"}, "status": "idle", "status_ms": 1796700000000}'; exit 0;;
    "get t7"|"get t8"|"get home/t77") echo '{"foreground": {"name": "claude"}}'; exit 0;;
    get*) exit 3;;
    "put "*) echo '{"ok": true, "path": "/remote/inbox/page.html"}'; exit 0;;
    "send "*) echo '{"queued":true}'; exit 0;;
    "doc set") cat >> "$HCLOG"; echo >> "$HCLOG"; exit 0;;
    "exec "*) echo 'hc: not connected' >&2; exit 5;;
esac
exit 0
SH
printf '#!/bin/sh\n"%s" "$@"; s=$?\n[ "$1" = --commit ] || echo "$s $1 $2" >> "%s"\nexit $s\n' "$RS" "$T/rs-exit" > "$F/kit-rs"
chmod +x "$F/date" "$F/hc" "$F/kit-rs"; : > "$T/rs-exit"
FX="$F:$PATH"
# (#305) the steps against the gold on the hc above (as bash's were); kit-rs again on some steps, from the same state, with one
# that has the tiers and label (FT), one whose help names them but whose send does not take them (FU: as an hc without), and an
# old one without them (FN)
FT="$T/wfake-t"; FU="$T/wfake-u"; FN="$T/wfake-n"; mkdir -p "$FT" "$FU" "$FN"
sed 's/echo "usage: --ttl --queue --digest --now"/echo "usage: --ttl --queue --digest --now K=V"/' "$F/hc" > "$FT/hc"
sed -e 's/echo "usage: --ttl --queue --digest --now"/echo "usage: --ttl --queue --digest --now K=V"/' -e '2a\
case "$*" in "send --json --digest "*|"send --json --now "*|"send --now "*) echo "error: unexpected argument '"'"'--x'"'"' found" >\&2; exit 2;; esac' "$F/hc" > "$FU/hc"
sed 's/echo "usage: --ttl --queue --digest --now"/echo "usage: --ttl --queue"/' "$F/hc" > "$FN/hc"
chmod +x "$FT/hc" "$FU/hc" "$FN/hc"

# ---------- the state: cards, tabs, a question, events, pages, files to give ----------
S0="$T/wstate0"; TD="$S0/notes/tasks"; mkdir -p "$TD" "$S0/notes/pending" "$S0/tabs/t7" "$S0/tabs/t8" "$S0/tabs/t9" "$T/files"
printf 'agent\tdev\n' > "$S0/tabs/t7/tab.tsv"; printf 'agent\tqa\n' > "$S0/tabs/t8/tab.tsv"; printf 'agent\t\n' > "$S0/tabs/t9/tab.tsv"
mkdir -p "$S0/tabs/t6"; printf 'agent\t\nx\ty\n' > "$S0/tabs/t6/tab.tsv"
printf 'machine=rsm\nboss=boss\nchannel.herdr.lead=lead1\nchannel.herdr.agents=dev,qa,lead1,qa\nchannel.ops.repos=x,files\n' > "$S0/office.conf"
printf '%s\n' "" "" "" "1796700000" "要你同意：q1" "" "" dev > "$S0/notes/pending/q1"
printf '%s\n' "" "" "" "1796600000" "要你做：去按那個按鈕" "" t7 dev > "$S0/notes/pending/h1"   # (a day old, no way to do it: kit office patrol's pend_howto)
B0=1796700000; HT=$'\t'
# kit office patrol's numbers (#291): the goals file (one over its max: a card), improve_task= (commit under target 2 days: an action;
# send at target 3 days: 達標), the days before (2099: after yesterday's, measured in the first patrol step)
printf '{"at": 1796690000, "build_min": 30, "red": 2}' > "$T/files/goals.json"
printf 'goals=rsm:%s\ngoal.build_min=20 dev 建置分鐘\ngoal.red=5 qa 紅燈數\ngoal.bad=x qa 壞的\nimprove_task=1\nimprove_agent=dev\n' "$T/files/goals.json" >> "$S0/office.conf"
for d in 2099-01-01:50 2099-01-02:10 2099-01-03:95 2099-01-04:95 2099-01-05:95; do printf '%s\tsend\t%s\t100\t%s\t\n' "${d%:*}" "${d#*:}" "${d#*:}"; done > "$S0/office-metrics.tsv"
printf '2099-01-04\tcommit\t1\t10\t10\tdev×9\n2099-01-05\tcommit\t2\t10\t20\tdev×5,qa×3\n' >> "$S0/office-metrics.tsv"
tl() { local IFS=$HT; printf '%s\n' "$*"; }
t() { printf '%s' $((B0 + $1)); }
{ tl "$(t 0)" new dev t7 "大卡" herdr; tl "$(t 1)" take dev t7 "" ""
  tl "$(t 2)" act dev t7 "寫程式" "|"; tl "$(t 3)" act dev t7 "上線" "1|"; tl "$(t 4)" act dev t7 "通知 qa" "1|qa"
  tl "$(t 5)" act "" t8 "審查" "|"; tl "$(t 6)" wait "" t8 "review:abc1234def" "4|$(t 9000)"
  tl "$(t 7)" act dev t7 "等 t8 回" "|"; tl "$(t 8)" wait dev t7 "ask:t8" "5|"
  tl "$(t 9)" act dev t7 "等 CI" "|"; tl "$(t 10)" reply "" t8 "我看看" ""; tl "$(t 11)" ask dev t7 "要你同意" "q1"; } > "$TD/1.tsv"
{ tl "$(t 20)" new dev t7 "做完的卡" ""; tl "$(t 21)" take dev t7 "" ""; tl "$(t 22)" done dev t7 "下次早點" "" "測過"; } > "$TD/2.tsv"
{ tl "$(t 30)" new "" "" "沒人接的卡" herdr; tl "$(t 31)" act "" "" "給 t8 的" "|t8"; tl "$(t 32)" act "" "" "審查一下" "|gone1"; } > "$TD/3.tsv"
{ tl "$(t 40)" new dev t7 "分工的卡" herdr; tl "$(t 41)" take dev t7 "" ""; tl "$(t 42)" meet "" t7 "分工" "qa,lead1"; tl "$(t 43)" act dev t7 "一件" "|"; } > "$TD/4.tsv"
{ tl "$(t 50)" new qa t8 "qa 接的卡" ""; tl "$(t 51)" take qa t8 "" ""; tl "$(t 52)" act dev t7 "最後一件" "|"; } > "$TD/5.tsv"
{ tl "$(t 60)" new dev t7 "給遠端的卡" ""; tl "$(t 61)" act dev t7 "給 home/t5" "|home/t5"; tl "$(t 62)" act dev t7 "不是它的" "|"; tl "$(t 63)" reply "" "" "記得要測 Windows" ""; } > "$TD/6.tsv"
{ tl "$(t 80)" new dev t7 "改接的卡" herdr; tl "$(t 81)" take dev t7 "" ""; tl "$(t 82)" act dev t7 "舊做法" "|"; tl "$(t 83)" act dev t7 "接著一" "1|"; tl "$(t 84)" act dev t7 "接著二" "1|qa"; } > "$TD/8.tsv"
{ tl "$(t 90)" new dev t7 "問答的卡" herdr; tl "$(t 91)" take dev t7 "" ""; tl "$(t 92)" act dev t7 "問一" "|"; tl "$(t 93)" wait dev t7 "ask:t8" "1|"
  tl "$(t 94)" act dev t7 "問二" "|t9"; tl "$(t 95)" wait dev t7 "ask:t8" "2|"; tl "$(t 96)" act dev t7 "問三" "|"; tl "$(t 97)" wait "" t9 "ask:t8" "3|"; tl "$(t 98)" act qa t8 "它自己的" "|"; } > "$TD/9.tsv"
{ tl "$(t 100)" new dev t7 "證據的卡" ""; tl "$(t 101)" take dev t7 "" ""; for i in 1 2 3 4 5 6 7 8; do tl "$(t $((101 + i)))" act dev t7 "第 $i 件" "|"; done; } > "$TD/10.tsv"
printf '%s\taccept-251\t驗收 #10\t通過\tbox\tt7\tdev\t\t\tdesktop\t\n' "$(t 110)" > "$S0/decisions.log"
# kit pending answer, undo (#291): a card to accept (its one open action jay's), 驗收 asked on it and on card 10 (actions to move: bash's),
# an answer to take back (asked on card 5; its time ahead, so not too late)
{ tl "$(t 130)" new dev t7 "驗收的卡" herdr; tl "$(t 131)" take dev t7 "" ""; tl "$(t 132)" act jay "" "jay 的事" "|"; tl "$(t 133)" ask dev t7 "驗收：驗收的卡" "acc1"; } > "$TD/12.tsv"
tl "$(t 134)" ask dev t7 "驗收：證據" "acc2" >> "$TD/10.tsv"; tl "$(t 53)" ask qa t8 "要你同意：收回測試" "u1" >> "$TD/5.tsv"
printf '%s\n' "" "" "" "$(t 133)" "驗收：驗收的卡" "" t7 dev 通過 要改 > "$S0/notes/pending/acc1"
printf '%s\n' "" "" "" "$(t 134)" "驗收：證據" "" t7 dev 通過 要改 > "$S0/notes/pending/acc2"
mkdir -p "$S0/notes/pending/.answered"; printf '%s\n' "$((B0 + 100000))" "好的" "" "" "" "$(t 53)" "要你同意：收回測試" "" t8 qa > "$S0/notes/pending/.answered/u1"
H64=$(printf 'x' | { sha256sum 2>/dev/null || shasum -a 256; } | cut -c1-64)
{ tl "$(t 65)" new dev t7 "審檔的卡" ""; tl "$(t 66)" act dev t7 "等審檔" "|"; tl "$(t 67)" wait dev t7 "review:$H64" "1|"; } > "$TD/7.tsv"
printf 'x' > "$T/files/審.html"
mkdir -p "$S0/notes/channels"; { tl "$(t 80)" say dev t7 "問 1" ""; tl "$(t 81)" say "" "" "站長問" ""; tl "$(t 82)" say qa "" "qa 問" ""; } > "$S0/notes/channels/ops.tsv"   # (kit channel reply)
# kit event (#291): a card whose actions wait for each kind (11), a repository whose commits name card 4's actions (Action:)
{ tl "$(t 120)" new dev t7 "事件的卡" herdr; tl "$(t 121)" take dev t7 "" ""; k=0
  for w in "等 ci|ci:feed1234" "等 on|on:ev-1" "等 rebase|ci:dada1111|qa" "等上線|deploy:31" "等 PR|pr:41" "等卡住的 PR|pr:51" "等審|review:5eed5eed" "等 q9|ask:q9" "等 build|on:build-9"; do
      k=$((k + 1)); IFS='|' read -r x y z <<< "$w"; tl "$(t $((121 + k * 2)))" act dev t7 "$x" "|$z"; tl "$(t $((122 + k * 2)))" wait dev t7 "$y" "$k|"; done; } > "$TD/11.tsv"
mkdir -p "$T/repo2"; ( cd "$T/repo2" && git init -q && for m in "B"$'\n\n'"Task: 4"$'\n'"Action: 2" "A"$'\n\n'"Task: 4"$'\n'"Action: 1"; do GIT_COMMITTER_DATE="@$B0 +0800" GIT_AUTHOR_DATE="@$B0 +0800" git -c user.name=t -c user.email=t@t commit -q --allow-empty -m "$m"; done )
SA=$(git -C "$T/repo2" rev-parse HEAD); SB=$(git -C "$T/repo2" rev-parse HEAD~1)
{ printf '%s\tci\tdeadbee1deadbee1\tok\t\t\t\n' "$(t 70)"; printf '%s\tci\tcafe1234\tfail\t\t\t\n' "$(t 71)"; printf '%s\tci\tbeef5678\trunning\t\t\t\n' "$(t 72)"; } > "$TD/events.tsv"
PGD="$HOME/.config/herdr-app/mods/agent-page/.pages/t7"; mkdir -p "$PGD"; echo '<html></html>' > "$PGD/1210-1200-三分頁設計稿.html"
echo '<html></html>' > "$T/files/草圖.html"
printf '\211PNG\r\n\032\n\0\0\0\rIHDRxx' > "$T/files/a.png"; printf 'not a picture' > "$T/files/b.png"; cp "$T/files/a.png" "$T/files/c.jpg"
LONG=$(printf '很長的一段話，%.0s' $(seq 1 120))
# the Stop hook's input (HIN=a|b|c): plain, right after a block, with a transcript that asks jay; a repository with commits after the
# steps' stops (CD=repo): one with no card, one naming this tab, one with a card, one another tab's (stop_commits)
printf '{"session_id":"s","stop_hook_active":false}' > "$T/files/hin-a.json"; printf '{"session_id":"s","stop_hook_active": true}' > "$T/files/hin-b.json"
printf '{"session_id":"s","transcript_path":"%s","stop_hook_active":false}' "$T/files/tr.jsonl" > "$T/files/hin-c.json"
printf '%s\n' '{"type":"assistant","message":{"content":[{"type":"text","text":"還在等你決定：要不要合併？"}]}}' > "$T/files/tr.jsonl"
# kit task sendcheck's input (HIN=s0..s7): not Bash, an hc send with no card named, one naming card 1, one to another machine,
# a heavy build, a plugin install, #N, hc send only in a heredoc and quotes; tabs t3 (card 7: no channel), t4 (card 3), t5 (none)
hk() { printf '{"tool_name":"%s","tool_input":{"command":%s,"description":"送","timeout":5000,"run_in_background":false}}' "$1" "$2" > "$T/files/hin-$3.json"; }
hk Read '"x"' s0; hk Bash '"cd x && hc send --key k t2 \"請修 x\""' s1; hk Bash '"hc send qa '"'"'[#herdr #1] 再看一下'"'"'"' s2
hk Bash '"hc send home/t5 \"[#herdr #6] 看一下\""' s3; hk Bash '"cd rs && car''go build -q"' s4; hk Bash '"claude plugin install x@y"' s5
hk Bash '"hc send t2 \"#12 好了\""' s6; hk Bash '"cat <<'"'"'EOF'"'"'\nhc send t2 x\nEOF\necho '"'"'hc send t2 y'"'"' # hc send t2 z"' s7
for x in 3:7 4:3 5:; do mkdir -p "$S0/tabs/t${x%:*}"; printf 'agent\t\ntask\t%s\n' "${x#*:}" > "$S0/tabs/t${x%:*}/tab.tsv"; done
# kit task check-commit's messages (c1..c10): Task: 1 with the trailers, none, a merge, no such card, a card done, task: written
# wrong, Task: in its own paragraph, Action: 1 and 2, Action: 99, Action: x (a Task: after the scissors line not read)
cm() { printf "$2" > "$T/files/$1"; }
cm c1 'fix\n\nTask: 1\nCo-Authored-By: a <b@c>\n'; cm c2 'fix\n# Task: 1\n'; cm c3 'Merge branch x\n'; cm c4 'fix\n\nTask: 999\n'
cm c5 'fix\n\nTask: 2\n'; cm c6 'fix\n\ntask: 1\n'; cm c7 'fix\n\nTask: 1\n\nCo-Authored-By: a <b@c>\n'; cm c8 'fix\n\nTask: #1\nAction: 1, #2\n'
cm c9 'fix\n\nTask: 1\nAction: 99\n'; cm c10 'fix\n\nTask: 1\nAction: x\n# ------------------------ >8 ------------------------\nTask: 999\n'
mkdir -p "$T/repo"; ( cd "$T/repo" && git init -q && for m in "沒有卡" "Herdr: rsm/t6" "有卡"$'\n\n'"Task: 3" "別格的"$'\n\n'"Herdr: rsm/t7"; do GIT_COMMITTER_DATE="@$((B0 + 100000)) +0800" GIT_AUTHOR_DATE="@$((B0 + 100000)) +0800" git -c user.name=t -c user.email=t@t commit -q --allow-empty -m "$m"; done )

# ---------- the steps: "ENV;ENV|ARGS" (ARGS split at | too, after the first); NOTAB: no tab at all ----------
STEPS=(
"KIT_TAB=t7|say|1|進度：寫好一半"
"KIT_TAB=t7|say|1|看一下|--kind|fyi|--to|qa"
"NOTAB|say|1|站長問的，好了嗎"
"NOTAB|say|3|沒人接的卡，誰做"
"KIT_TAB=t7|say|1|給你|--to|t77"
"KIT_TAB=t7|say|1|給你|--to|t78"
"KIT_TAB=t7|say|1|x|--kind|bad"
"KIT_TAB=t7|say|99|x"
"KIT_TAB=t7|say|1|$LONG"
"KIT_TAB=t7|say|1|說明頁 三分頁設計稿 有新版|--page|草圖.html|--json"
"KIT_TAB=t7|say|1|截圖|--shot|a.png|--json"
"KIT_TAB=t7|say|1|截圖|--shot|b.png"
"KIT_TAB=t8|say|1|abc1234 給過，可以合"
"KIT_TAB=t8|say|1|我回了|--answers|5"
"KIT_TAB=t7|say|1|好了，等 home/t5 審"
"KIT_TAB=t7|say|1|--to"
"KIT_TAB=t7|say|1|hello|--on|othermachine"
"KIT_TAB=t7|say|1|事件說的|--kind|notice"
"KIT_TAB=t7|say|1|--|-開頭的話"
"KIT_TAB=t7|say|1|看看？|--kind|fyi|--to|dev,qa,dev|--json"
"KIT_TAB=t7|say|1|x|--answers|1,,2"
"KIT_TAB=home/t5;KIT_AGENT=dev5;KIT_TASKS_HERE=1|say|1|從遠端說的，給 home/t5 看 說明頁 三分頁設計稿|--page|草圖.html"
"KIT_TAB=t7|say|1|給遠端的頁|--to|home/t5|--page|草圖.html"
"KIT_TAB=t7|act|1|新的行動|--json"
"KIT_TAB=t7|act|1|接著做|--after|1|--after|2|--agent|qa"
"KIT_TAB=t7|act|1|等 ci 的|--wait|ci:deadbee1"
"KIT_TAB=t7|act|1|6|--wait|ci:cafe1234"
"KIT_TAB=t7|act|1|6|--wait|time:15:30"
"KIT_TAB=t7|act|1|6|--wait|ask:t8|--eta|10"
"KIT_TAB=t7|act|1|6|--wait|pr:12|--eta|abc"
"KIT_TAB=t7|act|1|6|--wait|bogus"
"KIT_TAB=t7|act|1|6|--wait|ask:nosuchname"
"KIT_TAB=t7|act|1|6|--wait|ask:t77"
"KIT_TAB=t7|act|1|等第五張|--wait|act:5#1"
"KIT_TAB=t7|act|1|6|--wait|act:#2|--eta|30"
"KIT_TAB=t7|act|1|x|--wait|act:9#1"
"KIT_TAB=t7|act|1|x|--wait|act:1#99"
"KIT_TAB=t7|act|1|x|--wait|act:abc"
"KIT_TAB=t7|act|1|x|--wait|act:0#1"
"KIT_TAB=t7|act|1|x|--wait|act:1#"
"KIT_TAB=t7|act|1|審檔|--wait|review:審.html"
"KIT_TAB=t7|act|1|審檔 2|--wait|review:nope.html"
"KIT_TAB=t8|say|7|${H64:0:8} 給過"
"KIT_TAB=t8|say|7|$H64 給過"
"KIT_TAB=t7|act|1|1|done|--proof|測過 deadbee1：CI 綠"
"KIT_TAB=t7|act|1|晚到的|--wait|act:1#1"
"KIT_TAB=t8|act|1|4|done|--proof|看過了 /nonexistent/file.png"
"KIT_TAB=t7|act|1|5|drop|--why|跟 #3 重複，那邊做了"
"KIT_TAB=t7|act|1|3|drop|--why|不做了"
"KIT_TAB=t7|act|1|2|--agent|t9"
"KIT_TAB=t7|act|1|2|--agent|qa|--json"
"KIT_TAB=t7|act|2|做完的卡又加"
"KIT_TAB=t7|act|1|上線！"
"KIT_TAB=t7|act|1|7"
"KIT_TAB=t7|act|1|2|3|x"
"KIT_TAB=t8|act|3|1|done|--proof|#12 測過"
"KIT_TAB=t7|act|4|給 qa 的|--agent|qa"
"KIT_TAB=t7|act|1|等自己|--after|99"
"KIT_TAB=t7|act|1|x|--eta|5"
"KIT_TAB=t7|act|1|x|--proof|y"
"KIT_TAB=t7|act|1|2|done"
"KIT_TAB=t7|act|1|2|done|--proof|x cafe1234|--shot|c.jpg|--json"
"KIT_TAB=t7|act|1|99|done|--proof|x|--json"
"KIT_TAB=t7|act|1|1|done|--proof|again abc1234"
"KIT_TAB=t7|act|1|明天的事|--wait|time:明天 09:00"
"KIT_TAB=t7|act|1|審查 wait|--wait|review:abc1234"
"KIT_TAB=t7|act|1|日期|--wait|time:2026-12-31 23:59"
"KIT_TAB=t7|act|1|壞日期|--wait|time:2026-02-30 10:00"
"KIT_TAB=t7|act|5|1|done|--proof|做完 /etc/hosts"
"KIT_TAB=t7|act|1|等收掉的|--wait|act:#5"
"KIT_TAB=home/t5;KIT_AGENT=dev5;KIT_TASKS_HERE=1|act|6|2|done|--proof|x"
"KIT_TAB=home/t5;KIT_AGENT=dev5;KIT_TASKS_HERE=1|act|6|1|done|--proof|做了 rsm:/x/y.log"
"KIT_TAB=t7|act|1|再一件，請 qa 看|--wait|on:build-1"
"KIT_TAB=t7|act|1|12|--wait|ci:deadbee1"
"KIT_TAB=t8|say|1|還要改：abc1234 不給過"
"KIT_TAB=t7|act|1|一件--|--|--x"
"NOTAB|act|1|沒有格的人加的"
"KIT_TAB=t7|act|8|1|drop|--why|需求取消，那邊已經做好了"
"KIT_TAB=t7|show|8|--json"
"KIT_TAB=t7|list|--json"
"KIT_TAB=t7|act|8|新做法"
"KIT_TAB=t7|act|8|3|--after|4|--json"
"KIT_TAB=t7|act|8|3|--after|3"
"KIT_TAB=t7|act|8|3|--after|9"
"KIT_TAB=t7|act|8|1|--after|4"
"KIT_TAB=t7|act|8|2|--after|4|--agent|qa"
"KIT_TAB=t7|act|8|4|done|--proof|做好了 #12"
"KIT_TAB=t7|show|8|--json"
"KIT_TAB=t7|act|1|給站長|--agent|jay"
"KIT_TAB=t7|act|1|2|--agent|rsm/jay"
"KIT_TAB=t7|act|1|2|--agent|home/jay|--json"
"KIT_TAB=t7|act|1|給站長|--agent|站長"
"KIT_TAB=t7|act|1|給錯的|--agent|off/t8"
"KIT_TAB=t7|act|1|給遠端|--agent|home/t9x"
"KIT_TAB=t7|say|1|給錯格|--to|off/t8"
"KIT_TAB=t7|new|新的卡|--channel|herdr|--json"
"KIT_TAB=t7|new|給 qa 的卡|--to|qa"
"KIT_TAB=t7|new|私人的|--private"
"NOTAB|new|站長開的|--by-owner|--channel|herdr"
"KIT_TAB=t7|new|x|--channel|Bad"
"KIT_TAB=t7|new|x|--from-msg|3|--channel|herdr"
"KIT_TAB=t7|new|x|--to|qa|--to|dev"
"KIT_TAB=t7|new|$LONG"
"KIT_TAB=t8|take|1"
"KIT_TAB=t8|take|4"
"KIT_TAB=t8|take|1|--off"
"NOTAB|take|1"
"KIT_TAB=t7|take|1|2"
"KIT_TAB=t9|take|7"
"KIT_TAB=t7|set|1|state|review"
"KIT_TAB=t7|set|1|state|bogus"
"KIT_TAB=t7|set|1|goal|做到 X，而且 Y"
"KIT_TAB=t7|set|1|channel|ops"
"KIT_TAB=t7|set|1|title|新標題"
"KIT_TAB=t7|set|1|sent|abc1234"
"KIT_TAB=t7|set|1|frob|x"
"KIT_TAB=t7|done|1|下次早點|--proof|x"
"KIT_TAB=t7|done|6|下次早點|--proof|測過 deadbee1|--all"
"KIT_TAB=t7|done|1|下次早點|--proof|測過 deadbee1：CI 綠 #12|--all"
"KIT_TAB=t7|done|1|x|--json"
"KIT_TAB=t7|done|3|y"
"KIT_TAB=t7|done|99|y|--proof|x"
"KIT_TAB=t8|act|9|4|done|--proof|自己的不算回 #152"
"KIT_TAB=t8|say|9|還在看"
"KIT_TAB=t8|say|9|給 t9 的|--to|home/t9"
"KIT_TAB=t8|say|9|給 dev 的|--to|dev,qa"
"KIT_TAB=t7|act|9|1|--wait|ask:t8"
"KIT_TAB=t7|act|9|1|--wait|ask:t8"
"KIT_TAB=t7|act|9|1|--wait|ask:t8|--json"
"KIT_TAB=t7|act|10|1|done|--proof|站長答 accept-251：通過"
"KIT_TAB=t7|act|10|2|done|--proof|看了 run 48309121273 全綠"
"KIT_TAB=t7|act|10|3|done|--proof|寫在 rsm:notes/x.md"
"KIT_TAB=t7|act|10|4|done|--proof|kit 0.32.43 出版了"
"KIT_TAB=t7|act|10|5|done|--proof|寫在說明頁 1210-1200-三分頁設計稿.html，請看"
"KIT_TAB=t7|act|10|6|done|--proof|截了圖看過|--shot|a.png"
"KIT_TAB=t7|act|10|7|done|--proof|kit 0.32.43 好了，答 accept-999"
"KIT_TAB=t7|act|10|8|done|--proof|做好了，沒問題"
"KIT_TAB=t7|pending|done|nosuch"
"KIT_TAB=t7|pending|done|.x"
"KIT_TAB=t7|pending|done|q1|q2"
"KIT_TAB=t7|pending|done|q1"
"NOTAB|pending|done|q1"
"KIT_TAB=t7|stopcheck"
"KIT_TAB=t7|stopcheck|--json"
"KIT_TAB=t8|stopcheck"
"KIT_TAB=t9|stopcheck|--json"
"NOTAB|stopcheck|--json"
"KIT_TAB=t7|stopcheck|x"
"KIT_TAB=t7;HIN=a|stopcheck|--hook"
"KIT_TAB=t7;HIN=a|stopcheck|--hook"
"KIT_TAB=t7;HIN=b|stopcheck|--hook"
"KIT_TAB=t7;HIN=c|stopcheck|--hook"
"KIT_TAB=t8;HIN=c|stopcheck|--hook"
"KIT_TAB=t8;HIN=c|stopcheck|--hook"
"KIT_TAB=t9;HIN=a|stopcheck|--hook"
"KIT_TAB=t6;HIN=a|stopcheck|--hook"
"KIT_TAB=t6;HIN=b;CD=repo|stopcheck|--hook"
"KIT_TAB=t6;HIN=a;CD=repo|stopcheck|--hook"
"KIT_TAB=t6;HIN=c;CD=repo|stopcheck|--hook"
"HIN=a|stopcheck|--hook"
"KIT_TAB=t7|new|分工的新卡|--channel|herdr"
"KIT_TAB=t7;HIN=a|stopcheck|--hook"
"KIT_TAB=t8;HIN=a|stopcheck|--hook|--json"
"KIT_TAB=t7|act|1|等 pa1|--wait|ask:pa1"
"KIT_TAB=t7|pending|add|要你同意：合併 #1|--id|pa1|--task|1|--choice|好|--choice|不要"
"KIT_TAB=t7|pending|add|要你同意：再問一次|--id|pa2|--task|1"
"KIT_TAB=t7|pending|add|要你按：確認|--id|pa3"
"HC_TERMINAL_ID=t8|pending|add|要你決定 X|--id|pa4"
"HC_TERMINAL_ID=t9|pending|add|要你決定 Y|--id|pa5"
"HC_TERMINAL_ID=t9|pending|add|整台的事|--id|pa6|--no-task|機器的事|--task|1"
"HC_TERMINAL_ID=t6|pending|add|整台的事|--id|pa6|--no-task|  機器	的事 "
"KIT_TAB=t7|pending|add|要你做：開設定|--id|pa7|--task|1"
"KIT_TAB=t7|pending|add|要你做：開設定|--id|pa7|--task|1|--step|打開|--open|https://e.com/x|--step|按|--step|再按"
"KIT_TAB=t7|pending|add|要你做：開設定|--id|pa7|--task|1|--step|貼上|--copy|printf 'a\\tb\\n'"
"KIT_TAB=t7|pending|add|要你做：開設定|--id|pa7|--task|1|--step|打開|--open|https://e.com/x|--note|開了就好|--check|true|--check-what|看設定"
"KIT_TAB=t7|pending|add|要你按說明頁的鈕|--id|pa8|--task|1|--page|草圖.html"
"KIT_TAB=t7|pending|add|要你按說明頁的鈕|--id|pa8|--task|1|--page|草圖.html|--by-hand|只能他"
"KIT_TAB=t7|pending|add|寫正式資料庫|--id|dbw-2|--task|1"
"KIT_TAB=t7|pending|add|驗收：大卡，回「可以」就合|--id|pa9|--task|8|--default|可以|--after|90m|--then|合併"
"KIT_TAB=t7|pending|add|驗收：大卡|--id|pa9b|--task|8|--default|通過|--choice|通過|--after|0m"
"KIT_TAB=t7|pending|add|改問：取代「pa1」 這題|--id|pa10|--task|1"
"KIT_TAB=t7|pending|add|x|--replaces|nosuch"
"KIT_TAB=t7|pending|add|審自己的 PR 可以嗎|--id|pa11"
"KIT_TAB=t7|pending|add|x|--pid|999999999"
"KIT_TAB=t7|pending|add|x|--pid|12|--keep"
"KIT_TAB=t7|pending|add|x|--after|5m"
"KIT_TAB=t7|pending|add|x|--sign|--fyi"
"KIT_TAB=t7|pending|add|--id|pa0"
"KIT_TAB=t7|pending|add|要你看一下|--id|pa12|--fyi|--task|1|--say|kit x|--in|t8"
"KIT_TAB=t7|pending|add|要你看一下|--id|pa14|--task|1|--say|kit x|--in|bad/x/y"
"KIT_TAB=home/t5;KIT_AGENT=dev5;KIT_TASKS_HERE=1|pending|add|要你同意：遠端的|--id|pa13|--task|1"
"KIT_TAB=t7|pending"
"KIT_TAB=t7|pending|list"
"KIT_TAB=t7|pending|--json"
"KIT_TAB=t7|pending|notify|pa9"
"KIT_TAB=t7|pending|notify|pa9|--json"
"KIT_TAB=t7|pending|notify|nosuch|--json"
"KIT_TAB=t7|pending|notify"
# (驗收 通過 with no tab: its card closed by kit task done, whose Herdr label kit-rs's rs_run sets after it and bash's in-process one does not)
"KIT_TAB=t7|pending|answer"
"KIT_TAB=t7|pending|answer|nosuch|好|--json"
"KIT_TAB=t7|pending|answer|pa10|好|--at|5"
"KIT_TAB=t7|pending|answer|pa10|好|--from|bogus|--json"
"KIT_TAB=t7|pending|answer|pa10|   "
"KIT_TAB=t7|pending|answer|pa10|$LONG"
"KIT_TAB=t7|pending|sign-message|pa10|好|--at|1765000000|--host|mac1"
"KIT_TAB=t7|pending|sign-message|acc1|通 過|--json"
"KIT_TAB=t7|pending|answer|pa10|好|--sig|abc="
"KIT_TAB=t8|pending|answer|pa10|好|--from|desktop|--json"
"KIT_TAB=t7|pending|undo|pa10|--json"
"KIT_TAB=t7|pending|undo|nosuch"
"KIT_TAB=t7|pending|undo|u1|--from|phone|--json"
"KIT_TAB=t7|pending|undo|u1"
"HC_TERMINAL_ID=t9|pending|answer|u1|--|-x 好"
"KIT_TAB=t7|pending|answer|pa7|做好了"
"KIT_TAB=t7|pending|add|要你做：再開|--id|pc1|--task|9|--step|打開|--open|https://e.com/y|--check|echo 還沒	好; exit 3"
"KIT_TAB=t7|pending|answer|pc1|做好了|--json"
"KIT_TAB=t7;KIT_ANSWER_FROM=auto|pending|answer|pa9|可以"
"NOTAB|pending|answer|acc2|通過"
"NOTAB|pending|answer|acc1|通過|--from|phone"
"KIT_TAB=t7;KIT_TASKS_HERE=1|pending|answer|pa6|好|--from|desktop"
"KIT_TAB=t7;HIN=a|stopcheck|--hook"
"NOTAB|pending"
"NOTAB|event|ci|feed1234|running"
"NOTAB|event|ci|FEED1234AA|ok|--note|全綠 Task: 11"
"NOTAB|event|ci|feed1234|ok|--json"
"KIT_TAB=t9|event|on|ev-1|done"
"NOTAB|event|on|ev-2|done"
"KIT_TAB=t7;KIT_EVENT_CARD=11;KIT_EVENT_ACTS=9|event|on|build-9|done"
"NOTAB|event|on|ev-2|done"
"NOTAB|event|ci|dada1111|merged|--into|dada2222|--json"
"NOTAB|event|ci|dada2222|ok"
"NOTAB|event|pr|31|deployed|--note|上線了"
"NOTAB|event|ci|beefcafe|fail|--pr|41"
"NOTAB|event|pr|51|blocked"
"KIT_TAB=t8|event|review|5eed5eed|ok|--note|看過了"
"KIT_TAB=t7;KIT_EVENT_FROM=desktop|event|ask|q9|answered|--note|好"
"NOTAB|event|review|abc1234|ok|--task|11"
"NOTAB|event|pr|12|stale|--task|11|--note|請 t9 和 home/t5 看 PR"
"NOTAB|event|pr|12|stale|--task|11|--note|請 t9 和 home/t5 看 PR"
"NOTAB|event|ci|0badc0de|fail|--channel|ops|--note|紅了|--pr|61"
"NOTAB|event|pr|61|merged"
"NOTAB|event|ci|0badc0de|ok"
"NOTAB|event|deploy|77|deployed|--channel|ops"
"CD=repo2|event|ci|$SA|ok|--covers|$SB"
"NOTAB|event|act|11#1|done"
"KIT_TAB=t7;KIT_EVENT_PROG=1|event|ask|t8|answered"
"NOTAB|event|ci|feed1234|ok|--covers|dada2222,beefcafe|--action|1"
"NOTAB|event|ci|abcdef12|ok|--task|99"
"NOTAB|event|act|#1|done"
"NOTAB|event|ci|xyz|ok"
"NOTAB|event|bogus|1|ok"
"NOTAB|event|ci|abcdef12|OK"
"NOTAB|event|ci|abcdef12|ok|--pr|05"
"NOTAB|event|pr|3|merged|--covers|abcdef12"
"NOTAB|event|ci|abcdef12|ok|--action|x|--json"
"NOTAB|event|ci|abcdef12|ok|--note|   "
"NOTAB|event|ci|abcdef12|ok|extra"
"NOTAB|event|ci|abcdef12|merged|--into|ABCDEF12"
"KIT_TAB=t7;HIN=s0|sendcheck|--hook"
"KIT_TAB=t7;HIN=s1|sendcheck|--hook"
"KIT_TAB=t4;HIN=s1|sendcheck|--hook"
"KIT_TAB=t4;HIN=s1|sendcheck|--deny"
"KIT_TAB=t3;HIN=s1|sendcheck|--hook"
"KIT_TAB=t5;HIN=s1|sendcheck|--hook"
"HIN=s1|sendcheck|--hook"
"KIT_TAB=t7|say|1|再看一下|--kind|fyi|--to|qa"
"KIT_TAB=t7;HIN=s2|sendcheck|--hook"
"KIT_TAB=t8;HIN=s2|sendcheck|--hook"
"KIT_TAB=t7;HIN=s3|sendcheck|--hook"
"KIT_TAB=t7;KIT_UNAME=Darwin;HIN=s4|sendcheck|--hook"
"KIT_TAB=t7;KIT_UNAME=Linux;HIN=s4|sendcheck|--hook"
"KIT_TAB=t7;HIN=s5|sendcheck|--deny"
"KIT_TAB=t7;HIN=s6|sendcheck|--hook"
"KIT_TAB=t7;HIN=s7|sendcheck|--hook"
"KIT_TAB=t7|sendcheck|--bogus"
"KIT_TAB=t7|check-commit|c1"
"KIT_TAB=t7;CD=repo|check-commit|$T/files/c2"
"KIT_TAB=t7|check-commit|c2"
"KIT_TAB=t7|check-commit|c3"
"KIT_TAB=t7|check-commit|c4"
"KIT_TAB=t7|check-commit|c5"
"KIT_TAB=t7|check-commit|c6"
"KIT_TAB=t7|check-commit|c7"
"KIT_TAB=t7|check-commit|c8"
"KIT_TAB=t7|check-commit|c9"
"KIT_TAB=t7|check-commit|c10"
"KIT_TAB=t7|check-commit"
"KIT_TAB=t7|check-commit|nofile"
"KIT_TAB=t7;KIT_CI=1|check-commit|c2"
"KIT_TAB=t7|pending|add|要你決定：預設的題|--id|dq1|--choice|好|--choice|不要|--default|好|--after|1m|--task|5"
"KIT_TAB=t7|pending|add|要你做：檢查的題|--id|ck1|--step|按一下|--check|true|--check-what|檔案在了|--task|5"
"KIT_TAB=t8|act|5|等到時間|--wait|time:$((B0 + 2000))"
"KIT_TAB=t7|act|5|給 lead1 的事|--agent|lead1"
"KIT_TAB=t7|say|5|再跑一次整套測試看看"
"KIT_TAB=t8|say|5|再跑一次整套測試看看"
"KIT_TAB=t7|say|5|再跑一次整套測試看看"
"CONF=reviewer=gone1,reviewer.backup=qa|office|patrol"
"KIT_HELD_IDLE=60;KIT_PEND_CHECK_SEC=0|office|patrol|--nudge"
"KIT_RCA_MIN=2;KIT_RCA_AGE=3600;KIT_REVIEW_STUCK=1|office|patrol|--json|--nudge|--idle|1"
"KIT_TAB=t7|office|patrol|--nudge"
"KIT_TAB=t7;KIT_RCA_MIN=1;KIT_RCA_AGE=3600;KIT_TAKE_AGE=60;KIT_STUCK_MIN=1|office|patrol|--nudge|--idle|1"
"BIG|event|on|big-1|done"
"KIT_TAB=t8|channel|reply|ops|1|好的，我來"
"KIT_TAB=t7|channel|reply|ops|1|--json|自己回"
"KIT_TAB=t9|channel|reply|ops|3|回 qa|--json"
"KIT_TAB=t7|channel|reply|ops|2|回站長"
"KIT_TAB=t7|channel|reply|ops|99|沒有這則"
"KIT_TAB=t7|channel|reply|ops|x|--json|編號錯"
"KIT_TAB=t8|channel|reply|ops|02|--|-前面有橫線"
)
ZS=(Asia/Taipei UTC America/Los_Angeles)
P="$T/wstate"; SR="$T/sr"; cp -R "$S0" "$SR"
runk() { # runk MODE I ENVS ARGS... : one step on $P, its out, err, code in $T/o.MODE
    local m=$1 i=$2 e=$3 ev=() hi=/dev/null cd="$T/files" x; shift 3
    case $e in NOTAB) ;; BIG) x="$T/s$m/notes/tasks/events.tsv"; { printf '%s\tci\tf00\tok\t\t\t\n' $(seq 1 5001); cat "$x"; } > "$x.n" && mv "$x.n" "$x";; *) IFS=';' read -r -a ev <<< "$e";; esac   # (BIG: events.tsv over 5000 lines, the oldest made up: the newest 4000 kept)
    for x in ${ev[@]+"${ev[@]}"}; do case $x in HIN=*) hi="$T/files/hin-${x#HIN=}.json";; CD=*) cd="$T/${x#CD=}";; esac; done   # (the Stop hook's input, the folder it runs in)
    case $1 in pending|event|channel|office) ;; *) set -- task "$@";; esac    # (a step is kit task ..., kit pending, event, channel or office ...)
    rm -rf "$P"; cp -R "$T/s$m" "$P"; : > "$T/hc.$m"
    for x in ${ev[@]+"${ev[@]}"}; do case $x in CONF=*) printf '%s\n' "${x#CONF=}" | tr ',' '\n' >> "$P/office.conf";; esac; done   # (CONF=k=v,k=v: office.conf lines from this step on)
    ( cd "$cd" && env -u KIT_TAB -u HC_TERMINAL_ID ${ev[@]+"${ev[@]}"} AGENTKIT_CONFIG="$P" HCLOG="$T/hc.$m" KIT_RS_NOW=$((B0 + 1000 + i * 37)) TZ=${ZS[$((i % 3))]} PATH="$FX" \
        KIT_RS=$(case $m in ([tun]) echo "$RS";; (*) echo "$F/kit-rs";; esac) PATH=$(case $m in (t) echo "$FT:$FX";; (u) echo "$FU:$FX";; (n) echo "$FN:$FX";; (*) echo "$FX";; esac) "$KIT" "$@" < "$hi" > "$T/o.$m" 2> "$T/e.$m"; echo $? > "$T/c.$m" )
    for x in "$P"/notes/pending/*; do [ -f "$x" ] && awk 'NR == 6 { gsub(/[0-9]+/, "N") } { print }' "$x" > "$x.n" && mv "$x.n" "$x"; done   # (its processes: not the same ones)
    rm -rf "$T/s$m"; mv "$P" "$T/s$m"
}
# gh FILE... : their bytes' sha256 (12), this run's folder T as "T", this machine's name as "H"; sd : the state folder's (each file's path and bytes)
gh() { perl -0777 -pe 's/\Q$ENV{T}\E/T/g; s/(?<![A-Za-z0-9.-])\Q$ENV{KH}\E(?![A-Za-z0-9.-])/H/g' "$@" | { sha256sum 2>/dev/null || shasum -a 256; } | cut -c1-12; }
sd() { ( cd "$T/sr" && find . -type f | LC_ALL=C sort | while IFS= read -r x; do printf '%s\n' "$x"; gh "$x"; done ) | gh; }
KH=$(hostname -s 2>/dev/null || uname -n); export T KH; RG="$HERE/sh/rs-write-gold.txt"; : > "$T/wgold"; i=0
for st in "${STEPS[@]}"; do
    i=$((i + 1)); IFS='|' read -r -a a <<< "$st"; e=${a[0]}; a=("${a[@]:1}")
    case $st in *"|patrol"*|*"|new|"*|*"|channel|reply|"*|*"|pending|answer|"*|*"|pending|undo|"*|*"|pending|add|"*|*"|take|"*|*"|done|"*|"NOTAB|say|"*)   # (#305: the tiers, kit-rs alone)
        for m in t u n; do rm -rf "$T/s$m"; cp -R "$T/sr" "$T/s$m"; runk $m $i "$e" "${a[@]}"; cat "$T/hc.$m" >> "$T/hc.${m}all"; done;; esac
    runk r $i "$e" "${a[@]}"
    case $st in *"|stopcheck|--hook"*) cat "$T/o.r" >> "$T/hook.out";; esac
    case $st in *"|sendcheck|"*) cat "$T/o.r" >> "$T/sendcheck.out";; esac
    { grep -v '^get ' "$T/hc.r"; grep '^get ' "$T/hc.r" | LC_ALL=C sort; } > "$T/hcs.r"   # (kit-rs asks hc get of several tabs at once: their order its own)
    printf '%s\tout %s err %s exit %s hc %s state %s\n' "$i" "$(gh "$T/o.r")" "$(gh "$T/e.r")" "$(cat "$T/c.r")" "$(gh "$T/hcs.r")" "$(sd)" >> "$T/wgold"
done
[ "${KIT_RS_GOLD:-}" != make ] || cp "$T/wgold" "$RG"
# (#305) the steps whose hc log changed on purpose since the gold (rs-write-gold-305.txt: kit's own sends there now --digest or
# --now): their hc's sha256 left out, the rest compared; each has to differ from the gold still (else its line is stale)
RX="$HERE/sh/rs-write-gold-305.txt"
gm() { awk -F'\t' -v x="$RX" 'BEGIN { while ((getline l < x) > 0) { split(l, f, "\t"); if (f[1] ~ /^[0-9]+$/) m[f[1]] = 1 } } ($1 in m) { sub(/ hc [0-9a-f]+ /, " hc (#305) ") } { print }' "$1"; }
gs=$(awk -F'\t' 'FILENAME == ARGV[1] { if ($1 ~ /^[0-9]+$/) m[$1] = 1; next } FILENAME == ARGV[2] { g[$1] = $2; next } ($1 in m) && g[$1] == $2 { print $1 }' "$RX" "$RG" "$T/wgold" | paste -sd' ' -)
nc=$(wc -l < "$T/wgold" | tr -d ' '); gd=$(diff <(gm "$RG") <(gm "$T/wgold") 2>&1 | grep '^[<>]'); nd=$(printf '%s' "$gd" | grep -c '^>')
[ -z "$gd" ] || printf '%s\n' "$gd" | head -n 20 | while IFS= read -r x; do n=${x#[<>] }; n=${n%%"$HT"*}; echo "  step $n (${STEPS[$((n - 1))]:-}): ${x%%"$HT"*} ${x#*"$HT"}"; done
nrs=$(awk '$1 != 3 && $2 != "event"' "$T/rs-exit" | wc -l | tr -d ' '); nb=$(awk '$1 == 3' "$T/rs-exit" | wc -l | tr -d ' ')
nev=$(printf '%s\n' "${STEPS[@]}" | grep -c '^[^|]*|event|'); nre=$(awk '$1 != 3 && $2 == "event"' "$T/rs-exit" | wc -l | tr -d ' ')   # (kit event: kit-rs's own, #291)
echo "kit-rs writes: ${#STEPS[@]} steps, $nc against the bytes bash left, $nd differ; kit-rs did $nrs, said 3 to $nb"
check "kit task, pending, event steps: kit-rs the bytes bash left: out, err, exit code, hc's log, the state folder (rs-write-gold.txt; $nc steps, $nd differ; hc changed on purpose: rs-write-gold-305.txt${gs:+, the same as the gold now: $gs})" '[ -f "$RG" ] && [ -z "$gd" ] && [ -z "$gs" ] && [ $nc = ${#STEPS[@]} ]'
check "stopcheck --hook by kit-rs, all of it: what is left blocks once, commits with no card block (2: one naming this tab, one with none), said_nudge (its last words) blocks" 'grep -q "這格還有任務上的事沒做完：" "$T/hook.out" && grep -q "這一輪 commit 了 2 個" "$T/hook.out" && grep -q "要站長做的事掛成題目" "$T/hook.out" && grep -q "^0 task stopcheck" "$T/rs-exit" && ! grep -q "^[34] task stopcheck" "$T/rs-exit" && grep -q "^stopat	" "$T/sr/tabs/t6/tab.tsv"'
check "kit-rs did them itself (a parent's tab, a 驗收 passed whose actions move to a new card: bash)" '[ "$nrs" -ge $(( ${#STEPS[@]} - nev - 8 )) ] && [ "$nb" -le 3 ]'
check "kit task sendcheck, check-commit by kit-rs (none left to bash): the hc sends logged, one with a card put in front, one sent with kit task say refused" '! grep -q "^3 task sendcheck" "$T/rs-exit" && grep -q "^0 task check-commit" "$T/rs-exit" && grep -q "	t4	auto$" "$T/sr/office-sends.tsv" && grep -q "updatedInput" "$T/sendcheck.out" && grep -q "已經用卡片送到了" "$T/sendcheck.out"'
check "kit-rs did every kit event step itself ($nev steps, $nre by kit-rs, none left to bash)" '[ "$nre" -ge "$nev" ] && ! grep -q "^3 event" "$T/rs-exit"'
check "kit event by kit-rs: events.tsv past 5000 lines cut to the newest 4000, a review met, a red no one waits for a card for the supervisor, closed when its PR merged" '[ "$(wc -l < "$T/sr/notes/tasks/events.tsv" | tr -d " ")" = 4000 ] && grep -q "	review	5eed5eed	ok	看過了	qa	t8$" "$T/sr/notes/tasks/events.tsv" && grep -q "	on	big-1	done	" "$T/sr/notes/tasks/events.tsv" && cat "$T/sr/notes/tasks"/1[2-9].tsv | grep -q "	done	.*	自動收		PR #61 merged .*（自動收）$"'

check "kit office patrol's parts by kit-rs (rs_did), as bash: a time come (met), 做成機制, a root-cause card, the supervisor took one, held, a default answered, a question with no way to do it, stuck at a prompt, out of usage, the reviewer's actions to the backup" 'grep -q "	met	.*|time$" "$T/sr/notes/tasks/5.tsv" && grep -q "	act	.*	做成機制：" "$T/sr/notes/tasks/5.tsv" && cat "$T/sr/notes/tasks"/*.tsv | grep -q "	new	.*	根因：" && cat "$T/sr/notes/tasks"/*.tsv | grep -q "	take	boss	" && [ -s "$T/sr/notes/tasks/held.tsv" ] && [ -f "$T/sr/notes/pending/.answered/dq1" ] && [ -f "$T/sr/notes/pending/.answered/ck1" ] && [ -f "$T/sr/notes/stuck/howto-h1" ] && [ -f "$T/sr/notes/pending/stuck-t9" ] && [ -f "$T/sr/notes/pending/limit" ] && grep -q "	give	.*|qa$" "$T/sr/notes/tasks/3.tsv" && [ -s "$T/sr/notes/stuck/review-moved" ]'
check "kit office patrol by kit-rs, as bash: a goal over its max opened a card (kit task goal), the others kept; commit under target 2 days: an action on improve_task's card; send at target 3 days: 達標" 'cat "$T/sr/notes/tasks"/*.tsv | grep -q "	new	.*	目標超標：建置分鐘 30（上限 20）	" && grep -q "^build_min	30		" "$T/sr/office-goals.tsv" && grep -q "^red	2	" "$T/sr/office-goals.tsv" && grep -q "	act	.*	commit 有寫 Task 只有 20%（目標 90%），主要是 dev×5、qa×3：補機制" "$T/sr/notes/tasks/1.tsv" && grep -q "	notice	.*	達標：hc send 自己標卡 連 3 天到目標" "$T/sr/notes/tasks/1.tsv" && grep -q "^0 office patrol" "$T/rs-exit"'
ta="$T/hc.tall"; ua="$T/hc.uall"; na="$T/hc.nall"; touch "$ta" "$ua" "$na"
check "an hc with tiers (#305): patrol's reminders --digest; 站長's answer, a channel reply, 站長問 --now; take, done: label task=" 'grep -q "^send --json --digest .*巡邏：" "$ta" && grep -q "^send --json --digest .*站長不知道怎麼做" "$ta" && grep -q "^send --now .*\[你的回答\]" "$ta" && grep -q "^send --json --now .* 回你的 #" "$ta" && grep -q "^send --json --now .*站長問：" "$ta" && grep -q "^label t[0-9]* task=" "$ta" && ! grep -q "^send --json --queue .*巡邏：" "$ta" || { grep -a -E "^(send|label)" "$ta" | grep -a -E "digest|now|label" | cut -c1-120 >&2; false; }'
check "an hc whose send does not take the tiers (#305): each one sent again as before (queued; 站長's answer plain)" 'grep -q "^send --json --digest .*巡邏：" "$ua" && grep -q "^send --json --queue --key held:.*巡邏：" "$ua" && grep -q "^send --now .*\[你的回答\]" "$ua" && grep -q "^send t[0-9]* \[你的回答\]" "$ua" && grep -q "^send --json --queue --key chan:.* 回你的 #" "$ua" || { grep -a -E "^send" "$ua" | cut -c1-120 >&2; false; }'
check "an hc without tiers (#305): nothing sent --digest or --now, sent as before (queued; 站長's answer plain); no label" '! grep -q -e "^send --json --digest" -e "^send --json --now" -e "^send --now" -e "^label t" "$na" && grep -q "^send --json --queue --key held:.*巡邏：" "$na" && grep -q "^send t[0-9]* \[你的回答\]" "$na" && grep -q "^send --json --queue --key chan:.* 回你的 #" "$na" || { grep -a -E "^(send|label)" "$na" | cut -c1-120 >&2; false; }'
check "kit-rs did kit event itself for an answer and a review (events.tsv, met lines), as bash does" 'grep -q "	ask	t8	answered	" "$T/sr/notes/tasks/events.tsv" && grep -q "	review	abc1234def	ok	" "$T/sr/notes/tasks/events.tsv"'
check "act:<card>#<action>: met by that action done (kit event act), one done before the wait met at once" 'grep -q "	act	5#1	done	" "$T/sr/notes/tasks/events.tsv" && grep -q "	met	.*設等待前就做完了：#1 行動 1 做完" "$T/sr/notes/tasks/1.tsv" && grep -q "	met	.*設等待前就做完了：#1 行動 5 做完	.*|drop$" "$T/sr/notes/tasks/1.tsv"'
# a 64-hex review key (a file's sha256): an 8-hex 給過 does not meet it, all 64 do (kit-rs alone; no unix/kit to run: kit event is its own)
rm -rf "$P"; cp -R "$S0" "$P"
( cd "$T/files" && export KIT_TAB=t8 AGENTKIT_CONFIG="$P" HCLOG="$T/hc.x" PATH="$FX" KIT_RS_SH=/nonexistent; "$RS" task say 7 "${H64:0:8} 給過" >/dev/null 2>&1; echo "8: $(grep -c "	review	" "$P/notes/tasks/events.tsv")" > "$T/ev.n"; "$RS" task say 7 "$H64 給過" >/dev/null 2>&1 )
check "a review key of 64 (a file's sha256): an 8-hex 給過 does not meet it, all 64 do" 'grep -qx "8: 0" "$T/ev.n" && grep -q "	review	$H64	ok	$H64 給過	qa	t8	" "$P/notes/tasks/events.tsv" && grep -q "	met	qa	t8	$H64 給過	1|ok$" "$P/notes/tasks/7.tsv"'
check "the shots copied, the proof warnings kept, the nested act from 等 home/t5 審" '[ -n "$(ls "$T/sr/notes/tasks/1.shots" 2>/dev/null)" ] && [ -s "$T/sr/notes/tasks/proof-warn.tsv" ] && grep -q "	act	dev	t7	好了，等 home/t5 審	|home/t5$" "$T/sr/notes/tasks/1.tsv"'

# ---------- (#335, kit-rs only) a card waiting for a question to jay: not stuck, counted apart; the question taken back: who wrote the action woken ----------
rm -rf "$P"; cp -R "$S0" "$P"
printf '%s\n' "" "" "" "$(t 100)" "要你決定：要不要買" "" t7 dev > "$P/notes/pending/jq1"
{ tl "$(t 100)" new dev t7 "等站長的卡" herdr; tl "$(t 101)" take dev t7 "" ""; tl "$(t 102)" act dev t7 "等站長決定再做" "|"
  tl "$(t 103)" wait dev t7 "ask:jq1" "1|$(t 200)"; tl "$(t 104)" ask dev t7 "要你決定：要不要買" "jq1"; } > "$P/notes/tasks/20.tsv"
( cd "$T/files" && unset KIT_RS_AS_BASH; export AGENTKIT_CONFIG="$P" HCLOG="$T/hc.j" PATH="$FX" KIT_RS_SH=/nonexistent KIT_RS_NOW=$((B0 + 20000)); : > "$HCLOG"
  "$RS" task list --patrol > "$T/jw.patrol" 2>&1; "$RS" office mine > "$T/jw.mine" 2>&1; KIT_TAB=t8 "$RS" pending done jq1 > "$T/jw.done" 2>&1 )
check "#335: a card waiting for a question to jay (an ask on it, an action's --wait ask: past its eta): jaywait, not stuck (no idle, ask, overdue); kit office mine counts it apart" 'grep -q "^20.jaywait.jq1.$(t 100)$" "$T/jw.patrol" && ! grep -qE "^20.(idle|ask|overdue|act)" "$T/jw.patrol" && grep -qE "^等站長 [0-9]+ 題、最久 5 小時（卡上在等你答的題，不算卡住）$" "$T/jw.mine"'
check "#335: the question taken back (pending done): the tab that wrote the action woken to see whether to close it" 'grep -q "	notice	.*	事件：ask jq1 收掉了，沒有回答 → 叫醒派它的 t7（行動 1）" "$P/notes/tasks/20.tsv" && grep -q "^send .*t7.*行動 #1 等的 ask:jq1 收掉了，沒有回答" "$T/hc.j"'

# ---------- (#341, kit-rs only) waits for a time still to come or an event: not stuck; a tab gone: to the supervisor; stopcheck --json's asked ----------
rm -rf "$P"; cp -R "$S0" "$P"; fu=$(t 90000)
mj() { python3 -c "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }
{ tl "$(t 100)" new dev t7 "排好的卡" herdr; tl "$(t 101)" take dev t7 "" ""
  tl "$(t 102)" act dev t7 "到點再做" "|t9"; tl "$(t 103)" wait dev t7 "time:$fu" "1|$fu"
  tl "$(t 104)" act dev t7 "跑完再看" "|t9"; tl "$(t 105)" wait dev t7 "on:big-run" "2|"
  tl "$(t 106)" act dev t7 "等 home/t66 回" "|"; tl "$(t 107)" wait dev t7 "ask:home/t66" "3|"
  tl "$(t 108)" act dev t7 "到點給退役格" "|t66"; tl "$(t 109)" wait dev t7 "time:$fu" "4|$fu"; } > "$P/notes/tasks/22.tsv"
{ tl "$(t 110)" new qa t8 "問 t7 的卡" herdr; tl "$(t 111)" take qa t8 "" ""; tl "$(t 112)" act qa t8 "等 t7 說可以" "|"; tl "$(t 113)" wait qa t8 "ask:t7" "1|"; } > "$P/notes/tasks/21.tsv"
printf 't9\t%s\nt66\t%s\nhome/t66\t%s\n' "$(t 100)" "$(t 100)" "$(t 100)" > "$P/notes/tasks/.notlive"   # (not live since long before: the 10 minutes passed)
rm -rf "$P.b"; cp -R "$P" "$P.b"
( cd "$T/files" && unset KIT_RS_AS_BASH; export HCLOG="$T/hc.w" PATH="$FX" KIT_RS_SH=/nonexistent KIT_RS_NOW=$((B0 + 20000)); : > "$HCLOG"
  AGENTKIT_CONFIG="$P" "$RS" task list --patrol > "$T/w41.patrol" 2>&1
  AGENTKIT_CONFIG="$P" "$RS" office patrol --json > "$T/w41.json" 2>/dev/null; echo "$?" > "$T/w41.rc"
  AGENTKIT_CONFIG="$P.b" KIT_RS_AS_BASH=1 "$RS" office patrol --json > "$T/w41b.json" 2>/dev/null
  export AGENTKIT_CONFIG="$P"
  KIT_TAB=t7 "$RS" task stopcheck --json > "$T/ak.1" 2>&1; KIT_TAB=t7 "$RS" task stopcheck > "$T/ak.t" 2>&1
  KIT_TAB=t7 "$RS" task say 21 "可以" --answers 1 >/dev/null 2>&1; KIT_TAB=t7 "$RS" task stopcheck --json > "$T/ak.2" 2>&1
  KIT_TAB=t8 "$RS" task stopcheck --json > "$T/ak.3" 2>&1; KIT_TAB=t8 KIT_RS_AS_BASH=1 "$RS" task stopcheck --json > "$T/ak.4" 2>&1 )
check "#341: actions waiting for a time still to come (time:) or an event (on:): the card not stuck (no idle, act); one given to a tab with no agent (t9) not handed over for it" '! grep -qE "^22.(idle|act|overdue)" "$T/w41.patrol" && [ "$(cat "$T/w41.rc")" = 0 ] && mj "$T/w41.json" "s=[(x[\"why\"],x[\"text\"]) for x in d[\"stuck\"] if x[\"id\"]==22]; assert (\"no_agent\",\"到點再做\") not in s and (\"no_agent\",\"跑完再看\") not in s, s"'
check "#341: a tab gone (hc knows no such tab): the action given to it (even waiting for a time) and the one waiting ask:<it> to the supervisor to give to another" 'mj "$T/w41.json" "s=sorted(x[\"text\"] for x in d[\"stuck\"] if x[\"id\"]==22 and x[\"why\"]==\"unreachable\"); assert s==[\"到點給退役格\",\"等 home/t66 回\"], s"'
check "#341: KIT_RS_AS_BASH=1 (as bash, kit.ps1): t9 waiting for its time listed as no agent, nothing for ask:<a tab gone>" 'mj "$T/w41b.json" "s=sorted((x[\"why\"],x[\"text\"]) for x in d[\"stuck\"] if x[\"id\"]==22); assert (\"no_agent\",\"到點再做\") in s and (\"unreachable\",\"等 home/t66 回\") not in s, s"'
check "#341: stopcheck --json: asked lists the actions waiting --wait ask:<this tab> (not in left, the text the same); answered with --answers: gone; KIT_RS_AS_BASH=1: no asked" 'mj "$T/ak.1" "assert d[\"asked\"]==[{\"id\":21,\"k\":1,\"agent\":\"t8\",\"text\":\"等 t7 說可以\"}] and all(x[\"id\"]!=21 for x in d[\"left\"]), d" && ! grep -q "#21" "$T/ak.t" && mj "$T/ak.2" "assert \"asked\" not in d, d" && mj "$T/ak.3" "assert {\"id\":1,\"k\":5,\"agent\":\"t7\",\"text\":\"等 t8 回\"} in d[\"asked\"], d" && mj "$T/ak.4" "assert list(d)==[\"left\"], d"'

# ---------- (#348, kit-rs only) agents stopped at Claude's usage limit: 停擺：用量, not stuck, not nudged; more than half: the office
# stalled (its time not counted, the phone told); back (the reset passed): the phone told, each agent woken once ----------
rm -rf "$P"; cp -R "$S0" "$P"; FL="$T/wfake-l"; HS="$T/hcs"; mkdir -p "$FL" "$HS"
cat > "$FL/hc" <<'SH'
#!/bin/sh
printf '%s\n' "$*" >> "$HCLOG"
case "$*" in *--help) echo "usage: --ttl --queue"; exit 0;; esac
case "$1" in
    ls) cat "$HS/ls.json";;
    read) f="$HS/read-$(printf %s "$2" | tr / _)"; [ -f "$HS/fail" ] && [ "$2" = home/t2 ] && exit 5; [ -f "$f" ] && cat "$f";;
    get) f="$HS/get-$(printf %s "$2" | tr / _)"; if [ -f "$f" ]; then cat "$f"; else echo '{"foreground": {"name": "claude"}}'; fi;;
    send) echo '{"queued":true}';;
    doc) cat >> "$HCLOG"; echo >> "$HCLOG";;
esac
exit 0
SH
chmod +x "$FL/hc"
cl() { printf '{"address": "%s", "agent": "%s", "state": "live", "status": "%s", "turn": %s}' "$@"; }
printf '{"terminals": [%s, %s, %s, %s, %s]}' "$(cl t7 claude-code idle 5)" "$(cl t8 claude-code error 3)" "$(cl t9 claude-code working 9)" "$(cl home/t2 claude-code blocked 4)" "$(cl t3 "" "" 0)" > "$HS/ls.json"
printf '⏺ 好，我接著做。\n  ⎿  You'"'"'ve hit your weekly limit · resets 2am (UTC)\n     /upgrade to increase your usage limit.\n\n❯ \n' > "$HS/read-t8"
printf '⏺ 上一輪做完了。\n' > "$HS/read-t9"   # (working: not read)
N0=$((B0 + 20000)); NC=1796781660   # (NC: 12/09 02:01 UTC, after each one's reset)
{ tl "$((N0 - 1800))" new dev t9 "t9 的卡" herdr; tl "$((N0 - 1800))" take "" t9 "" ""; } > "$P/notes/tasks/23.tsv"
{ tl "$((N0 - 10000))" new qa t8 "t8 的卡" herdr; tl "$((N0 - 10000))" take qa t8 "" ""; tl "$((N0 - 10000))" act qa t8 "t8 自己的事" "|"; } > "$P/notes/tasks/24.tsv"
pl() { ( cd "$T/files" && unset KIT_RS_AS_BASH; export HCLOG="$T/hc.u" HS PATH="$FL:$FX" KIT_RS_SH=/nonexistent AGENTKIT_CONFIG="$P" KIT_RS_NOW=$1; shift; : > "$HCLOG"; "$RS" office patrol "$@" ) }
rm -rf "$P.b"; cp -R "$P" "$P.b"
pl $N0 --json --nudge > "$T/u1.json" 2>"$T/u1.err"; cp "$T/hc.u" "$T/hc.u1"
( cd "$T/files" && export HCLOG="$T/hc.ub" HS PATH="$FL:$FX" KIT_RS_SH=/nonexistent AGENTKIT_CONFIG="$P.b" KIT_RS_NOW=$N0 KIT_RS_AS_BASH=1; "$RS" office patrol --json > "$T/u1b.json" 2>/dev/null )
check "#348: one agent at its usage limit (t8, error, the limit on its screen): 停擺：用量 with its reset, its cards (24; 5 but its action given to dev) not stuck, not nudged; KIT_RS_AS_BASH=1: stuck, no usage" 'mj "$T/u1.json" "assert d[\"usage\"]==[{\"cell\":\"t8\",\"resets\":\"2am (UTC)\"}], d[\"usage\"]; assert not [x for x in d[\"stuck\"] if x[\"id\"]==24 or (x[\"id\"]==5 and x[\"why\"]==\"idle\")], d" && mj "$T/u1b.json" "assert \"usage\" not in d and [x for x in d[\"stuck\"] if x[\"id\"]==24] and [x for x in d[\"stuck\"] if x[\"id\"]==5 and x[\"why\"]==\"idle\"], d" && ! grep -q -- "--key task:24:patrol" "$T/hc.u1" && grep -q -- "--key task:8:patrol" "$T/hc.u1" && grep -q "^t8	$N0	3	2am (UTC)$" "$P/notes/stuck/usage" && ! grep -q "notice.kit-stall" "$T/hc.u1" && [ ! -f "$P/stall.now" ] && ! grep -q "^read t9" "$T/hc.u1"'
printf '  ⎿  ⚠ Usage limit reached\n\n❯ \n' > "$HS/read-t7"
printf '  Usage limit reached · limit resets 10am (Asia/Taipei)\n  ❯ 1. Stop and wait for limit to reset\n    2. Switch to extra usage\n' > "$HS/read-home_t2"
pl $((N0 + 60)) > "$T/u2.out" 2>&1; cp "$T/hc.u" "$T/hc.u2"
check "#348: more than half at the limit (3 of 4 agents; a menu, no reset words): the office stalled (stall.now), the phone told once (notice.kit-stall, as kit pending's), 停擺：用量 said" 'grep -q "^$((N0 + 60))	" "$P/stall.now" && grep -q "notice.kit-stall" "$T/hc.u2" && grep -q "\"title\": \"辦公室停擺：Claude 用量用完\".*3/4 格停在 Claude 用量上限.*t7、t8、home/t2" "$T/hc.u2" && grep -q "^停擺：用量 t7、t8、home/t2（Claude 用量用完，重設 2am (UTC)" "$T/u2.out" && grep -q "^t8	$N0	3	" "$P/notes/stuck/usage" && pl $((N0 + 120)) >/dev/null 2>&1 && ! grep -q "notice.kit-stall" "$T/hc.u"'
touch "$HS/fail"; pl $((N0 + 180)) >/dev/null 2>&1; rm -f "$HS/fail"
check "#348: a screen not read (home/t2, its machine not reached): as the last patrol saw it, the office still stalled (not back, no one woken)" 'grep -q "^read home/t2" "$T/hc.u" && [ -f "$P/stall.now" ] && [ ! -f "$P/stall.tsv" ] && ! grep -q -e "stopcheck" -e "notice.kit-stall" "$T/hc.u" && grep -q "^home/t2	$((N0 + 60))	4	10am (Asia/Taipei)$" "$P/notes/stuck/usage"'
echo $((NC - 60)) > "$P/patrol.beat"   # (the patrol ran a minute before: no Mac-down window, only the stall's)
rm -rf "$P.b"; cp -R "$P" "$P.b"
pl $NC --json > "$T/u3.json" 2>"$T/u3.err"; cp "$T/hc.u" "$T/hc.u3"
( cd "$T/files" && export HCLOG="$T/hc.ub" HS PATH="$FL:$FX" KIT_RS_SH=/nonexistent AGENTKIT_CONFIG="$P.b" KIT_RS_NOW=$NC KIT_RS_AS_BASH=1; "$RS" office patrol --json > "$T/u3b.json" 2>/dev/null )
check "#348: each reset passed (the limit still on the screens): back: stall.tsv's window, the phone told, each agent woken once (kit task stopcheck, queued); the stalled time not counted (card 23 not idle; KIT_RS_AS_BASH=1: idle)" 'grep -q "^$((N0 + 60))	$NC$" "$P/stall.tsv" && [ ! -f "$P/stall.now" ] && grep -q "\"title\": \"辦公室恢復：Claude 用量\".*停擺，恢復了；叫 4 格看任務板" "$T/hc.u3" && [ "$(grep -c "^send --json --queue --key stall:$((N0 + 60)) .*kit task stopcheck" "$T/hc.u3")" = 4 ] && grep -q "^send .* home/t2 .*stopcheck" "$T/hc.u3" && mj "$T/u3.json" "assert \"usage\" not in d, d; assert not [x for x in d[\"stuck\"] if x[\"id\"]==23], d" && mj "$T/u3b.json" "assert [x for x in d[\"stuck\"] if x[\"id\"]==23 and x[\"why\"]==\"idle\"], d"'
pl $((NC + 60)) > /dev/null 2>&1; cp "$T/hc.u" "$T/hc.u4"
check "#348: the same stall back again (the next patrol): no one woken again, the phone not told again" '! grep -q "stopcheck" "$T/hc.u4" && ! grep -q "notice.kit-stall" "$T/hc.u4" && [ "$(wc -l < "$P/stall.tsv" | tr -d " ")" = 1 ]'

# ---------- (#348 action 2, kit-rs only) Claude's which-account prompt (Started as / Logged in as, Exit first): 等站長：換帳號, a
# question for jay, not stuck; kit tab resume types nothing there; resumed 3 times and still a shell: stopped, the supervisor told ----------
rm -rf "$P"; cp -R "$S0" "$P"; rm -f "$HS"/read-* "$HS"/get-*; touch "$P/machine.yaml"
printf '{"terminals": [%s, %s]}' "$(cl t7 claude-code blocked 5)" "$(cl t9 claude-code idle 9)" > "$HS/ls.json"
acs='  This session belongs to another account\n\n  Started as    a@example.com\n  Logged in as  b@example.com\n\n  ❯ Exit Claude Code\n    Change login\n\n  Enter to confirm · Esc to exit\n'
printf "$acs" > "$HS/read-t7"
{ tl "$((N0 - 10000))" new dev t7 "t7 的卡" herdr; tl "$((N0 - 10000))" take dev t7 "" ""; } > "$P/notes/tasks/25.tsv"
pl $N0 --json --nudge > "$T/a1.json" 2>/dev/null; cp "$T/hc.u" "$T/hc.a1"; cp "$P/notes/pending/acct-rsm-t7" "$T/a1.q" 2>/dev/null
rm -f "$HS/read-t7"; pl $((N0 + 60)) > /dev/null 2>&1
check "#348 action 2: an agent at Claude's which-account prompt (t7): 等站長：換帳號 (--json account), a question for jay named for its machine and tab (hc attach <it>, --by-hand, not a key-/sec- one), its card (25) not stuck, not nudged; the prompt gone: the question taken back" 'mj "$T/a1.json" "assert d[\"account\"]==[\"t7\"], d; assert not [x for x in d[\"stuck\"] if x[\"id\"]==25], d" && grep -q "要你按：rsm/t7 的 Claude 停在換帳號的提示" "$T/a1.q" && grep -q "hc attach t7" "$T/a1.q" && ! grep -q -- "--key task:25:patrol" "$T/hc.a1" && [ ! -f "$P/notes/pending/acct-rsm-t7" ]'
printf 'tool\tclaude\nsession\tabc-1\n' >> "$P/tabs/t6/tab.tsv"; printf '{"foreground": {"name": "zsh"}}\n' > "$HS/get-t6"; printf "$acs" > "$HS/read-t6"
tr6() { ( cd "$T/files" && unset KIT_RS_AS_BASH; export HCLOG="$T/hc.r" HS PATH="$FL:$FX" KIT_RS_SH=/nonexistent AGENTKIT_CONFIG="$P" KIT_RS_NOW=$N0; "$RS" tab resume t6 --json 2>/dev/null ) }
: > "$T/hc.r"; r1=$(tr6); rm -f "$HS/read-t6"
r2=$(tr6); r3=$(tr6); r4=$(tr6); n4=$(grep -c "^send --force t6 " "$T/hc.r"); r5=$(tr6); r6=$(tr6)
check "#348 action 2: kit tab resume at the which-account prompt: nothing typed (account), jay asked; typed 3 times and still a shell: the 4th not typed (stuck), the supervisor told once" 'echo "$r1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"account\", d" && [ -f "$P/notes/pending/acct-rsm-t6" ] && [ "$n4" = 3 ] && echo "$r5" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"stuck\", d" && echo "$r6" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"stuck\", d" && [ "$(grep -c "^send --force t6 " "$T/hc.r")" = 3 ] && [ "$(grep -c "^send --json --queue --key resume:t6 boss .*連續接回 3 次都沒接上" "$T/hc.r")" = 1 ]'
printf '{"foreground": {"name": "claude"}}\n' > "$HS/get-t6"; r7=$(tr6); printf '{"foreground": {"name": "zsh"}}\n' > "$HS/get-t6"; r8=$(tr6)
check "#348 action 2: running again (live): counted again from 0, typed again" 'echo "$r7" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"live\", d" && [ "$(grep -c "^send --force t6 " "$T/hc.r")" = 4 ] && [ "$(cut -f1 "$P/tabs/t6/resume-fail")" = 1 ]'
tr6at() { ( cd "$T/files" && unset KIT_RS_AS_BASH; export HCLOG="$T/hc.r" HS PATH="$FL:$FX" KIT_RS_SH=/nonexistent AGENTKIT_CONFIG="$P" KIT_RS_NOW=$1; "$RS" tab resume t6 --json 2>/dev/null ) }
fg6() { printf '{"foreground": {"name": "%s"}}\n' "$1" > "$HS/get-t6"; }
# (t1h M1) each resume that worked (the patrol sees it live): the 4th is typed too; typed over 30 minutes after the last: not in a row
rm -f "$P/tabs/t6/resume-fail"; : > "$T/hc.r"
for i in 1 2 3; do tr6at $N0 > /dev/null; fg6 claude; pl $((N0 + 60)) > /dev/null 2>&1; fg6 zsh; done
gone=0; [ -f "$P/tabs/t6/resume-fail" ] || gone=1; tr6at $N0 > /dev/null; n9=$(grep -c "^send --force t6 " "$T/hc.r")
tr6at $N0 > /dev/null; tr6at $N0 > /dev/null; r10=$(tr6at $((N0 + 1801))); n10=$(grep -c "^send --force t6 " "$T/hc.r")
check "#348 action 2: resumed and running 3 times (the patrol saw it live, resume-fail gone): the 4th typed too; 3 typed, the next 30 minutes later: typed (not in a row)" '[ $gone = 1 ] && [ "$n9" = 4 ] && [ "$n10" = 7 ] && [ "$(cut -f1 "$P/tabs/t6/resume-fail")" = 1 ]'
# (t1h S1) the prompt's words not at a line's start (a screen showing code or a log): not the prompt
printf '  grep "Started as" x; grep "Logged in as" y\n  echo "Exit Claude Code"\n' > "$HS/read-t6"; rm -f "$P/tabs/t6/resume-fail"; : > "$T/hc.r"; r11=$(tr6at $N0); rm -f "$HS/read-t6"
check "#348 action 2: the words inside other lines (code, a log): not the which-account prompt, typed" '[ -z "$r11" ] && [ "$(grep -c "^send --force t6 " "$T/hc.r")" = 1 ]'

# ---------- (#351, kit-rs only) a terminal with hc attach in front (hc ls's "attach"): a window on another, not an agent ----------
FA="$T/wfake-a"; mkdir -p "$FA"
cat > "$FA/hc" <<'SH'
#!/bin/sh
case "$1 $2" in
    "ls --json") echo '{"terminals": [{"address": "t1", "agent": "claude-code", "state": "live", "status": "blocked", "turn": 2}, {"address": "t6g3", "agent": "attach", "attach": "home/t1p", "state": "live", "status": "blocked", "turn": 3}, {"address": "t3pw", "agent": "claude-code", "attach": "", "state": "live", "status": "done", "turn": 4}]}'; exit 0;;
    "get t1") echo '{"pid": 1, "cwd": "/x", "status": {"state": "blocked"}}'; exit 0;;
    get*) echo '{"pid": 1, "cwd": "/x"}'; exit 0;;
esac
exit 0
SH
chmod +x "$FA/hc"; rm -rf "$P"; cp -R "$S0" "$P"
( cd "$T/files" && export AGENTKIT_CONFIG="$P" PATH="$FA:$PATH" KIT_RS_SH="$KIT"; "$RS" office hc-ls > "$T/at.ls" 2>&1; "$RS" agents --open --json > "$T/at.open" 2>&1 )
check "#351: hc ls's attach rows (hc attach in front, its address or empty) are no agents: not in kit office hc-ls (patrol's stuck, limit), not in kit agents --open" 'grep -q "^t1" "$T/at.ls" && ! grep -qE "^(t6g3|t3pw)" "$T/at.ls" && grep -q "\"t1\"" "$T/at.open" && ! grep -qE "t6g3|t3pw" "$T/at.open" || { cat "$T/at.ls" "$T/at.open" >&2; false; }'

# ---------- KIT_RS_CHECK (tests/run.sh's task section): kit-rs writes there too (both can't write) ----------
: > "$T/rs-exit"; rm -rf "$P"; cp -R "$S0" "$P"
( cd "$T/files" && KIT_TAB=t7 AGENTKIT_CONFIG="$P" HCLOG="$T/hc.x" PATH="$FX" KIT_RS="$F/kit-rs" KIT_RS_CHECK=1 "$KIT" task act 1 "check 模式" >/dev/null 2>&1 )
check "KIT_RS_CHECK=1: a write is kit-rs's" 'grep -q "^0 task act" "$T/rs-exit" && grep -q "check 模式" "$P/notes/tasks/1.tsv"'
# (the task and mech sections' own run has kit-rs write, tests/run.sh; bash's writes: the steps above, and a run with no kit-rs)
finish
