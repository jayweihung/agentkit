#!/usr/bin/env bash
# kit task, continued from tests/sh/task3.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
ev() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$@" ); }
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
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
        same "$a3" "$b3" && printf "%s" "$a3" | mj /dev/stdin "assert d[\"proof\"]==\"PS 看過 #1\" and d[\"acts\"][0][\"proof\"]==\"PS 驗過 #1\", d"'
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
    tk_p add --no-task t "驗收 B" --id dfb --keep --choice 通過 --choice 要改 --default 通過 >/dev/null 2>&1; a=$(KIT_RS_AS_BASH=1 tk_p --json 2>/dev/null); b=$( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" pending --json 2>/dev/null )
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
    pst() { printf '%s' "$1" | python3 -c 'import json,sys; d=json.load(sys.stdin); d["stuck"]=sorted(d.get("stuck", []), key=lambda s: json.dumps(s, sort_keys=True)); print(json.dumps(d, ensure_ascii=False))'; }   # (kit-rs takes the 緊急 first, #355; kit.ps1 has no levels)
    check "kit.ps1 acts[].now, stuck, patrol act idle: the same (the stuck in any order)" '[ -n "$a" ] && same "$a" "$b" && same "$(pst "$pj")" "$(pst "$pk")"'; fi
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
# (#152) an hc message longer than kept (1400 bytes), the cut inside a Chinese character: kept whole characters only; a card line an
# older kit cut in two: show --json still strict UTF-8
python3 -c 'import json,sys; t="[#%s #%s] " % (sys.argv[1], sys.argv[2]); t += "x" * ((1400 - len(t.encode()) - 1) % 3) + "中" * 500; print(json.dumps({"session_id": "s", "prompt": "<hc from=\"t7\">%s</hc>" % t}, ensure_ascii=False))' "$hch" "$hn" |
    ( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" "$KIT" handoff-hook ) >/dev/null 2>&1; : > "$FHC/log"
for _ in 1 2 3 4 5 6 7 8 9 10; do [ "$(grep -c "	hc	" "$TD/$hn.tsv")" = 2 ] && break; sleep 0.5; done; sleep 0.5
printf '%s\treply\tqa\tt8\t舊的 kit 切壞的：home-ci \344\270\t\n' "$(date +%s)" >> "$TD/$hn.tsv"
u8=$(tk show "$hn" --json 2>/dev/null | python3 -c 'import json,sys; d=json.loads(sys.stdin.buffer.read().decode("utf-8", "strict")); t=[x["text"] for x in d["thread"] if x["kind"]=="hc"][-1]; print(len(t.encode()) <= 1400 and "中" in t)' 2>&1)
check "(#152) an hc message cut at 1400 bytes inside a character: whole characters kept on the card; a line an older kit cut in two: show --json strict UTF-8 all the same" '[ "$u8" = True ] && python3 -c "import sys; [l.decode(\"utf-8\", \"strict\") for l in open(sys.argv[1], \"rb\").read().split(b\"\\n\") if b\"\\thc\\t\" in l]" "$TD/$hn.tsv" || { echo "$u8"; false; }'
LC_ALL=C grep -v -e '舊的 kit 切壞的' -e '中中中' "$TD/$hn.tsv" > "$T/hn.tsv"; cat "$T/hn.tsv" > "$TD/$hn.tsv"   # (not left for the checks below)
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

finish
