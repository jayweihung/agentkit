#!/usr/bin/env bash
# kit 0.32.40: what the cells said was awkward in the kit's mechanisms (#152, 12/10): waits, wakes, long words, two sends
. "$(dirname "$0")/../lib.sh"
cd "$T"
mj() { python3 -c "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }
unset HC_TERMINAL_ID KIT_TAB
TK="$T/task"; W="$TK/My.Repo"; mkdir -p "$W" "$TK/fakehc" "$TK/conf/tabs/t7" "$TK/conf/tabs/t8"
git -C "$W" init -q
printf 'agent\tdev\n' > "$TK/conf/tabs/t7/tab.tsv"; printf 'agent\tqa\n' > "$TK/conf/tabs/t8/tab.tsv"
FHC="$TK/fakehc"; printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\ncase $1 in ls) cat "$(dirname "$0")/ls.json" 2>/dev/null || echo {}; exit;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$FHC" > "$FHC/hc"; chmod +x "$FHC/hc"; : > "$FHC/log"
tk() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" task "$@" ); }
# (a section that runs tp names PWSH or kps in its own file: CI picks the kit.ps1-compare sections by that word)
tp() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task "$@" ); }
kc() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" "$@" ); }
kp() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" "$@" ); }
TD="$TK/conf/notes/tasks"

# ---------- Mac's /bin/bash 3.2: kit runs itself again with a newer bash (#269) ----------
printf '#!/bin/sh\necho "x$KIT_REBASH" >> "%s/rb.log"\nexec bash "$@"\n' "$T" > "$T/newbash"; chmod +x "$T/newbash"; : > "$T/rb.log"
o1=$(KIT_REBASH=test KIT_BASH_TRY="$T/newbash" "$KIT" --version 2>&1); r1=$?
o2=$(KIT_REBASH=test KIT_BASH_TRY="$T/none" "$KIT" --version 2>&1); r2=$?
o3=$(KIT_REBASH=1 KIT_BASH_TRY="$T/newbash" "$KIT" --version 2>&1); r3=$?
check "an old bash: kit again with the newer one once (KIT_REBASH set there), none there: as before" '[ $r1 -eq 0 ] && [ "$o1" = "$o2" ] && [ $r2 -eq 0 ] && [ $r3 -eq 0 ] && [ "$(cat "$T/rb.log")" = x1 ]'

# ---------- kit status --json --lite, --since-hash (the phone: 348 KB, 265 KB of it actions) ----------
tk new "大卡" >/dev/null 2>&1; tk act 1 "$(printf '做%.0s' $(seq 1 100))" >/dev/null 2>&1; tk act 1 "還沒做" >/dev/null 2>&1
tk act 1 1 done --proof "跑了 tests/sh/mech.sh 看到全過" >/dev/null 2>&1
s1=$(kc status --json --fields tasks 2>/dev/null); s2=$(kc status --json --fields tasks --lite 2>/dev/null)
check "status --lite: a done action only k, text (80 characters), agent, after, done; one not done in full; smaller" 'printf "%s" "$s2" | mj /dev/stdin "a=d[\"tasks\"][0][\"acts\"]; assert list(a[0])==[\"k\",\"text\",\"agent\",\"after\",\"done\"] and len(a[0][\"text\"])==81 and a[0][\"text\"].endswith(\"…\") and \"now\" in a[1], a" && [ ${#s2} -lt ${#s1} ]'
h=$(kc status --json --fields tasks,office --since-hash "" 2>/dev/null | mj /dev/stdin "print(d[\"hash\"])")
o1=$(kc status --json --fields tasks,office --since-hash "$h" 2>/dev/null); tk say 1 "改了" >/dev/null 2>&1
o2=$(kc status --json --fields tasks,office --since-hash "$h" 2>/dev/null)
check "status --since-hash: the same: only same and the hash; changed: all of it with the new hash" '[ "$o1" = "{\"same\": true, \"hash\": \"$h\"}" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"hash\"]!=\"$h\" and len(d[\"hash\"])==16 and d[\"tasks\"]"'
if [ -n "$PWSH" ]; then a=$(kc status --json --fields tasks --lite --since-hash x 2>/dev/null | grep -v '"at"'); b=$(kp status --json --fields tasks --lite --since-hash x 2>/dev/null | grep -v '"at"')
    check "kit.ps1 status --lite --since-hash: the same JSON, the same hash" 'same "$a" "$b"'; fi

# ---------- --wait time: people's times (t1cy, t6f); shown as 12/10 15:30, not Unix seconds ----------
tk new "時間" >/dev/null 2>&1; y=$(date +%Y); n0=$(date +%s)
for w in "time:$y-12-31 15:30" "time:12/31 9:05" "time:明天 09:00" "time:今天 23:59"; do tk act 2 "等 $w" --wait "$w" >/dev/null 2>&1 || echo "refused $w"; done > "$T/tw"
o1=$(tk act 2 x --wait "time:$y-02-30 10:00" 2>&1); r1=$?; o2=$(tk act 2 x --wait "time:13/1 10:00" 2>&1); r2=$?; o3=$(tk act 2 x --wait "time:後天 10:00" 2>&1); r3=$?
ks=$(grep "	wait	" "$TD/2.tsv" | cut -f5 | sed 's/^time://' | tr '\n' ' ')
e1=$(date -d "$y-12-31 15:30" +%s 2>/dev/null || date -j -f '%Y-%m-%d %H:%M:%S' "$y-12-31 15:30:00" +%s)
check "task act --wait time: YYYY-MM-DD HH:MM, M/D H:MM, 明天 HH:MM, 今天 HH:MM kept as Unix seconds here; 2/30, 13/1, 後天: refused" '[ ! -s "$T/tw" ] && set -- $ks && [ "$1" = "$e1" ] && [ $(( $2 - e1 )) = $(( -6 * 3600 - 25 * 60 )) ] && [ $3 -gt $n0 ] && [ $3 -le $((n0 + 2 * 86400)) ] && [ $(( ($3 - $4) % 60 )) = 0 ] && [ $r1 -ne 0 ] && [ $r2 -ne 0 ] && [ $r3 -ne 0 ] && case $o1 in *明天\ HH:MM*) true;; *) false;; esac'
o1=$(tk show 2 2>&1); o2=$(tk act 2 "再等" --wait "time:12/31 08:00" 2>&1)
check "task show and act: the time waited for as 12/31 15:30 (no Unix seconds)" 'printf "%s\n" "$o1" | grep -q "^行動 #1：.*等 time:12/31 15:30）$" && printf "%s\n" "$o1" | grep -q "^行動 #2：.*等 time:12/31 09:05）$" && ! printf "%s" "$o1" | grep -qE "time:[0-9]{9}" && [ "$o2" = "任務 #2 記下行動 #5：再等（等 time:12/31 08:00，到了就叫醒）" ]'
if [ -n "$PWSH" ]; then p1=$(tp act 2 "PS 等" --wait "time:12/31 9:05" 2>&1); p2=$(tp act 2 x --wait "time:$y-02-30 10:00" 2>&1); q2=$?; p3=$(tp show 2 2>&1)
    check "kit.ps1 --wait time: the same formats, the same display" '[ "$p1" = "任務 #2 記下行動 #6：PS 等（等 time:12/31 09:05，到了就叫醒）" ] && [ $q2 -ne 0 ] && [ "$(tail -n 1 "$TD/2.tsv" | cut -f5)" = "time:$(( e1 - 6 * 3600 - 25 * 60 ))" ] && [ "$(printf "%s\n" "$p3" | grep "^行動 #[1-5]")" = "$(tk show 2 | grep "^行動 #[1-5]")" ]'; fi

# ---------- a wait changed: the old wake still queued dropped, also in the tab that wrote it (no --agent: whom it wakes; t1cy #77) ----------
( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t8 AGENTKIT_CONFIG="$TK/conf" "$KIT" task act 2 "t8 自己的" --wait time:23:59 ) >/dev/null 2>&1; k=$(grep -c "	act	" "$TD/2.tsv")
: > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task act 2 "$k" --wait "time:明天 10:00" ) >/dev/null 2>&1
check "task act K --wait again: hc unqueue of its wake in the tab that wrote it (t8), not only the tabs that took the card" 'grep -qx "unqueue t8 --key task:2:act:$k" "$FHC/log"'
if [ -n "$PWSH" ]; then : > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task act 2 "$k" --wait "time:明天 11:00" ) >/dev/null 2>&1
    check "kit.ps1: the same unqueue" 'grep -qx "unqueue t8 --key task:2:act:$k" "$FHC/log"'; fi

# ---------- an event that comes after the action waiting for it was done: kept, no one woken (t1d #234 action 26) ----------
lt() { # lt KIT... : card 3 taken by t7, action 1 waits on:late-x, done; then the event: its output, what hc took
    ( cd "$W"; export PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf"; c=$(HC_TERMINAL_ID=t7 "$@" task new "晚到" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 "$@" task take "$c" >/dev/null 2>&1
      HC_TERMINAL_ID=t7 "$@" task act "$c" "等跑完" --wait on:late-x >/dev/null 2>&1; HC_TERMINAL_ID=t7 "$@" task act "$c" 1 done --proof "看了 /etc/hosts" >/dev/null 2>&1
      : > "$FHC/log"; "$@" event on late-x done 2>&1; grep -c "^send" "$FHC/log"
      HC_TERMINAL_ID=t7 "$@" task act "$c" "等 PR" --wait pr:$LP >/dev/null 2>&1; "$@" event pr $LP merged >/dev/null 2>&1; HC_TERMINAL_ID=t7 "$@" task act "$c" 2 done --proof "合了" >/dev/null 2>&1
      : > "$FHC/log"; "$@" event pr $LP fail 2>&1 | tail -n 1; grep -c "^send" "$FHC/log" )
}
LP=4711; l1=$(lt "$KIT")
check "event for an action already done: 只記下來，不叫醒 (nothing sent); a red after it: still told" 'printf "%s\n" "$l1" | grep -qx "  行動 #1 等的就是它，已經做完了：只記下來，不叫醒" && [ "$(printf "%s\n" "$l1" | tail -n 3 | head -n 1)" = 0 ] && [ "$(printf "%s\n" "$l1" | tail -n 2)" = "$(printf "  叫醒 dev（送給 t7）\n1")" ]'
if [ -n "$PWSH" ]; then LP=4712; l2=$(lt "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1"); check "kit.ps1: the same" 'same "$(printf "%s" "$l1" | sed "s/#[0-9]*/#N/g")" "$(printf "%s" "$l2" | sed "s/#[0-9]*/#N/g")"'; fi

# ---------- --wait ask:<a name no one answers>: refused at once, with what it may be (t1j) ----------
mkdir -p "$TK/conf/notes/pending"; : > "$TK/conf/notes/pending/key-tradetest-link3"
o1=$(tk act 2 x --wait ask:key-tradetest-link 2>&1); r1=$?; o2=$(tk act 2 x --wait ask:nobody-key 2>&1); r2=$?; o3=$(tk act 2 x --wait ask:key-tradetest-link3 2>&1); r3=$?; o4=$(tk act 2 x --wait ask:qa 2>&1); r4=$?
check "--wait ask: not a question, tab or agent: refused (usage), the near names; a question, an agent: taken" '[ $r1 -ne 0 ] && case $o1 in *"是不是 key-tradetest-link3？"*) true;; *) false;; esac && [ $r2 -ne 0 ] && case $o2 in *"等不到"*) true;; *) false;; esac && [ $r3 -eq 0 ] && [ $r4 -eq 0 ]'
if [ -n "$PWSH" ]; then p1=$(tp act 2 x --wait ask:key-tradetest-link 2>&1); q1=$?; check "kit.ps1 --wait ask: the same refusal" '[ $q1 -ne 0 ] && [ "$p1" = "$o1" ]'; fi
printf 'machine=mac1\n' >> "$TK/conf/office.conf"; ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task act 2 "等 t7" --wait ask:mac1/t7 ) > "$T/a7" 2>&1
check "--wait ask:<this machine>/<tab>: kept as the tab here, shown as <machine>/<tab>" '[ "$(grep "	wait	" "$TD/2.tsv" | tail -n 1 | cut -f5)" = "ask:t7" ] && grep -q "（等 ask:mac1/t7）" "$T/a7" && tk show 2 | grep -q "^行動 #[0-9]*：等 t7（.*等 ask:mac1/t7）$"'
if [ -n "$PWSH" ]; then check "kit.ps1 task show: the same" '[ "$(tp show 2 | grep "等 ask:")" = "$(tk show 2 | grep "等 ask:")" ]'; fi

# ---------- a question taken back or replaced is not an answer (t1d6, t1d, home/t1: tradetest-auth → link2 → link3 → link6) ----------
rp() { # rp KIT... : t8 asks q-old, t7's action waits for it; pending done of another (no wake); t7 asks q-new --replaces q-old: the wait moves, t8 told
    rm -rf "$T/rp"; mkdir -p "$T/rp/tabs/t7" "$T/rp/tabs/t8" "$T/rpw"; printf 'agent\tdev\n' > "$T/rp/tabs/t7/tab.tsv"; printf 'agent\tqa\n' > "$T/rp/tabs/t8/tab.tsv"
    ( cd "$T/rpw"; export AGENTKIT_CONFIG="$T/rp" PATH="$FHC:$PATH"
      KIT_TAB=t7 "$@" task new "換題" >/dev/null 2>&1; KIT_TAB=t8 "$@" pending add "要你同意：建金鑰" --id q-old --keep --task 1 >/dev/null 2>&1
      KIT_TAB=t8 "$@" pending add "要你看：撤掉的" --id q-gone --keep --task 1 2>&1
      KIT_TAB=t7 "$@" task act 1 "等金鑰" --wait ask:q-old >/dev/null 2>&1; KIT_TAB=t7 "$@" task act 1 "等撤掉的" --wait ask:q-gone >/dev/null 2>&1
      : > "$FHC/log"; "$@" pending done q-gone 2>&1; echo "sent: $(grep -c "^send" "$FHC/log")"
      : > "$FHC/log"; KIT_TAB=t7 "$@" pending add "要你同意：建金鑰（新連結）" --id q-new --keep --task 1 --replaces q-old 2>&1; grep "^send" "$FHC/log" | sed 's/--key [^ ]* //'
      [ -e "$T/rp/notes/pending/q-old" ] && echo "q-old still there"
      KIT_TAB=t7 "$@" pending add --no-task t "要你同意：x" --id q-x --keep --replaces nope 2>&1; echo "rc=$?"
      "$@" task show 1 --json 2>/dev/null | mj /dev/stdin "print([(a['k'], a['wait'] and a['wait']['kind'] + ':' + a['wait']['key'], a['now']['state']) for a in d['acts']])" )
}
r1=$(KIT_RS_AS_BASH=1 rp "$KIT")   # (as kit.ps1 does it: kit-rs's own wake of who wrote the action, #335, is tests/sh/rs-write.sh's)
x1=$(cat <<'EOF'
記下了：q-gone（等到了跑 kit pending done q-gone）
拿掉了：q-gone
sent: 0
記下了：q-new（等到了跑 kit pending done q-new）；取代 q-old：收掉了，等它的 1 個行動改等 q-new，已告訴 t8
send --json --queue t8 [題目換了] 你掛的 q-old（要你同意：建金鑰）被 dev 換成 q-new，舊的收掉了；等它的行動改等 q-new
kit: --replaces：沒有 nope 這一題在等（kit pending 看有哪些）
rc=1
[(1, 'ask:q-new', 'waiting'), (2, 'ask:q-gone', 'waiting')]
EOF
)
check "pending add: only it said; pending done (taken back): no one woken; --replaces: the waits move to the new one, a notice, the asker of the old told; a name not waiting: not_found" 'same "$r1" "$x1"'
if [ -n "$PWSH" ]; then r2=$(KIT_RS_AS_BASH=1 rp "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1"); check "kit.ps1 pending done, --replaces: the same" 'same "$r2" "$r1"'; fi
o1=$(kc pending list 2>&1); r1=$?; o2=$(kc pending done 2>&1); o3=$(kc pending answer 2>&1)
check "kit pending list: as kit pending; a usage error: that subcommand's usage only" '[ $r1 -eq 0 ] && [ "$o2" = "kit: 用法：kit pending done <名字>" ] && case $o3 in "kit: 用法：kit pending answer <名字> <你的回答> "*) ! printf "%s" "$o3" | grep -q "pending add";; *) false;; esac'
if [ -n "$PWSH" ]; then p2=$(kp pending done 2>&1); p3=$(kp pending answer 2>&1); kp pending list >/dev/null 2>&1; q1=$?; check "kit.ps1 pending list, usage: the same" '[ $q1 -eq 0 ] && [ "$p2" = "$o2" ] && [ "$p3" = "$o3" ]'; fi

# ---------- kit office mine (找我的): stuck only the cards for jay; every action waiting with reason: not stuck (01:18 #77, t1cy) ----------
MC="$T/mine"; rm -rf "$MC"; mkdir -p "$MC/notes/tasks" "$MC/w"; p=$(( $(date +%s) - 10800 )); f=$(( $(date +%s) + 7200 ))
printf '%s\tnew\tdev\tt7\t內部卡卡住\tweb\n%s\ttake\tdev\tt7\t\t\n%s\tact\tdev\tt7\t做事\t|\n' $p $p $p > "$MC/notes/tasks/1.tsv"
printf '%s\tnew\t\t\t站長開的卡住\tweb\n%s\ttake\tdev\tt7\t\t\n%s\tact\tdev\tt7\t做事\t|\n' $p $p $p > "$MC/notes/tasks/2.tsv"
printf '%s\tnew\tdev\tt7\t都在等\tweb\n%s\ttake\tdev\tt7\t\t\n%s\tact\tdev\tt7\t等時間\t|\n%s\twait\tdev\tt7\ttime:%s\t1|%s\n%s\tact\tdev\tt7\t等上一項\t1|\n' $p $p $p $p $f $f $p > "$MC/notes/tasks/3.tsv"
mi() { ( cd "$MC/w" && AGENTKIT_CONFIG="$MC" "$@" ); }
m1=$(mi "$KIT" office mine --json 2>/dev/null | mj /dev/stdin "print(sorted(i['card'] for i in d['items'] if i['kind'] == 'stuck'))")
m2=$(mi "$KIT" office patrol --json 2>/dev/null | mj /dev/stdin "print(sorted(s['id'] for s in d['stuck'] if s['why'] == 'idle'))")
check "office mine: stuck only a card for jay (for_you not none); patrol: idle not when every action waits (time to come, another action not done)" '[ "$m1" = "[2]" ] && [ "$m2" = "[1, 2]" ]'
if [ -n "$PWSH" ]; then m3=$(mi "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" office patrol --json 2>/dev/null | mj /dev/stdin "print(sorted(s['id'] for s in d['stuck'] if s['why'] == 'idle'))")
    check "kit.ps1 office patrol: the same idle" '[ "$m3" = "$m2" ]'; fi

# ---------- kit status --json --with patrol,mine: one exec for the panel and the phone (was status, patrol, mine every 5-15 s) ----------
mi "$KIT" office patrol --json > "$T/pa.json" 2>/dev/null; mi "$KIT" office mine --json > "$T/mi.json" 2>/dev/null
mi "$KIT" status --json --fields tasks --lite --with patrol,mine > "$T/sw.json" 2>/dev/null
h=$(mi "$KIT" status --json --fields tasks --with patrol,mine --since-hash "" 2>/dev/null | mj /dev/stdin "print(d['hash'])"); o2=$(mi "$KIT" status --json --fields tasks --with patrol,mine --since-hash "$h" 2>/dev/null)
o3=$(mi "$KIT" status --json --with nope 2>&1); r3=$?
check "status --with patrol,mine: the same JSON as office patrol --json and office mine --json; with --since-hash: the hash over all of it; a wrong name: usage" 'python3 -c "import json,sys; d=json.load(open(sys.argv[1])); assert d[\"patrol\"]==json.load(open(sys.argv[2])) and d[\"mine\"]==json.load(open(sys.argv[3])) and list(d)[-2:]==[\"patrol\",\"mine\"]" "$T/sw.json" "$T/pa.json" "$T/mi.json" && [ "$o2" = "{\"same\": true, \"hash\": \"$h\"}" ] && [ $r3 -ne 0 ]'
if [ -n "$PWSH" ]; then mi "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" status --json --fields tasks --with patrol > "$T/sp.json" 2>/dev/null
    check "kit.ps1 status --with patrol: as its office patrol --json" 'python3 -c "import json,sys; d=json.load(open(sys.argv[1])); assert d[\"patrol\"]==json.load(open(sys.argv[2]))" "$T/sp.json" "$T/pa.json"'; fi

# ---------- --proof, say too long: cut (a character whole) and kept, the whole as a notice on the card (t6f, t1p, t2, t10v) ----------
lg() { # lg KIT... : a say of 1600 bytes, a --proof of 400: what is kept, the notices, the words said
    rm -rf "$T/lg"; mkdir -p "$T/lg/c" "$T/lg/w"
    ( cd "$T/lg/w"; export AGENTKIT_CONFIG="$T/lg/c"; "$@" task new "長的" >/dev/null 2>&1; "$@" task act 1 "寫長的" >/dev/null 2>&1
      "$@" task say 1 "$(printf '長%.0s' $(seq 1 533))尾" 2>&1; "$@" task act 1 1 done --proof "看了 /etc/hosts $(printf '證%.0s' $(seq 1 130))" 2>&1
      cut -f2,5 "$T/lg/c/notes/tasks/1.tsv" | LC_ALL=C awk -F'\t' '{ print $1, length($2), substr($2, length($2) - 17) }' )
}
g1=$(lg "$KIT")
check "say over 1500 bytes, --proof over 300: kept cut with …（全文另存）, the whole a notice after it, said once each" '[ "$(printf "%s\n" "$g1" | grep -c "全文另存成卡上一則")" = 2 ] && printf "%s\n" "$g1" | grep -qx "reply 1500 （全文另存）" && printf "%s\n" "$g1" | grep -qx "notice [0-9]* 長長長長長尾" && printf "%s\n" "$g1" | grep -q "^notice 4[0-9][0-9] 證證證證證證$" && awk -F"\t" "\$2 == \"actdone\" { exit !(length(\$7) <= 300 && \$7 ~ /全文另存）$/) }" "$T/lg/c/notes/tasks/1.tsv"'
if [ -n "$PWSH" ]; then g2=$(lg "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1"); check "kit.ps1: the same" 'same "$g2" "$g1"'; fi

# ---------- kit task say --to several (t1d6) ----------
: > "$FHC/log"; o1=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t9 tk say 2 "兩格都看" --to qa --to dev --json 2>/dev/null); o2=$(PATH="$FHC:$PATH" HC_TERMINAL_ID=t9 tk say 2 "逗號也行" --to qa,dev,qa 2>&1)
check "say --to a --to b, --to a,b: one line on the card, sent to each (once)" 'printf "%s" "$o1" | mj /dev/stdin "assert sorted(d[\"to\"])==[\"t7\",\"t8\"], d" && [ "$(grep -c "兩格都看" "$FHC/log")" = 2 ] && [ "$(grep -c "	兩格都看	" "$TD/2.tsv")" = 1 ] && [ "$(grep -c "逗號也行" "$FHC/log")" = 2 ]'
if [ -n "$PWSH" ]; then : > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t9 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task say 2 "PS 兩格" --to qa --to dev ) >/dev/null 2>&1
    check "kit.ps1 say --to several: the same" '[ "$(grep -c "PS 兩格" "$FHC/log")" = 2 ]'; fi

# ---------- kit task list --state done --since 2h (t4yj: to see what was closed) ----------
LS="$T/ls"; mkdir -p "$LS/notes/tasks" "$LS/w"; p=$(( $(date +%s) - 3 * 3600 )); q=$(( $(date +%s) - 600 ))
printf '%s\tnew\t\t\t早收的\tweb\n%s\tdone\t\t\t好\t\t證\n' $p $p > "$LS/notes/tasks/1.tsv"; printf '%s\tnew\t\t\t剛收的\tweb\n%s\tdone\t\t\t好\t\t證\n' $p $q > "$LS/notes/tasks/2.tsv"; printf '%s\tnew\t\t\t還在做\tweb\n' $q > "$LS/notes/tasks/3.tsv"
l1=$( cd "$LS/w" && AGENTKIT_CONFIG="$LS" "$KIT" task list --state done --since 2h --json 2>/dev/null | mj /dev/stdin "print([t['id'] for t in d['tasks']])")
l2=$( cd "$LS/w" && AGENTKIT_CONFIG="$LS" "$KIT" task list --state done --json 2>/dev/null | mj /dev/stdin "print([t['id'] for t in d['tasks']])")
l3=$( cd "$LS/w" && AGENTKIT_CONFIG="$LS" "$KIT" task list --since 1h --json 2>/dev/null | mj /dev/stdin "print([t['id'] for t in d['tasks']])")
o4=$( cd "$LS/w" && AGENTKIT_CONFIG="$LS" "$KIT" task list --since 2x 2>&1); r4=$?
check "task list --state done --since 2h: the done ones closed in 2 hours; --state alone; --since alone (done too); a bad --since: usage" '[ "$l1" = "[2]" ] && [ "$l2" = "[2, 1]" ] && [ "$l3" = "[3, 2]" ] && [ $r4 -ne 0 ]'
if [ -n "$PWSH" ]; then l4=$( cd "$LS/w" && AGENTKIT_CONFIG="$LS" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task list --state done --since 2h --json 2>/dev/null | mj /dev/stdin "print([t['id'] for t in d['tasks']])")
    check "kit.ps1 task list --state --since: the same" '[ "$l4" = "$l1" ]'; fi

# ---------- kit task show: a split meeting's replies folded into one line, its conclusion shown; --all: every one (t1cy) ----------
p=$(( $(date +%s) - 600 ))
printf '%s\tnew\tdev\tt7\t分工卡\tweb\n%s\ttake\tdev\tt7\t\t\n%s\tmeet\tdev\tt7\t分工\tqa,ops\n%s\treply\tqa\tt8\t不歸我\t\n%s\treply\tops\tt5\t不是我的事\t\n%s\tmeetend\tdev\tt7\t照原計畫\t1\n%s\tact\tdev\tt7\t做下去\t|\n%s\treply\tqa\tt8\t後來的話\t\n' $p $p $p $p $p $p $p $p > "$LS/notes/tasks/4.tsv"
s1=$( cd "$LS/w" && AGENTKIT_CONFIG="$LS" "$KIT" task show 4 2>&1); s2=$( cd "$LS/w" && AGENTKIT_CONFIG="$LS" "$KIT" task show 4 --all 2>&1)
check "task show: 分工 replies one line (N 則分工會議回覆), the conclusion, other words kept; --all: each reply" 'printf "%s\n" "$s1" | grep -qx "  2 則分工會議回覆（kit task show 4 --all 看全部）" && printf "%s\n" "$s1" | grep -qx "  結論：照原計畫" && ! printf "%s" "$s1" | grep -q 不歸我 && printf "%s" "$s1" | grep -q 後來的話 && printf "%s" "$s2" | grep -q 不歸我 && ! printf "%s" "$s2" | grep -q "則分工會議回覆"'
if [ -n "$PWSH" ]; then s3=$( cd "$LS/w" && AGENTKIT_CONFIG="$LS" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task show 4 2>&1); s4=$( cd "$LS/w" && AGENTKIT_CONFIG="$LS" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task show 4 --all 2>&1)
    check "kit.ps1 task show, --all: the same" 'same "$s3" "$s1" && same "$s4" "$s2"'; fi

# ---------- hc send of what the card sent already (kit task say --to, 10 minutes): refused; to another machine: told kit task say (seven cells) ----------
PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 tk say 2 "請看 parser 那一段" --to qa >/dev/null 2>&1
hk() { printf '{"tool_name":"Bash","tool_input":{"command":%s}}' "$(python3 -c 'import json,sys;print(json.dumps(sys.argv[1], ensure_ascii=False))' "$2")" | ( cd "$W" && HC_TERMINAL_ID=$1 AGENTKIT_CONFIG="$TK/conf" "${@:3}" task sendcheck --hook 2>/dev/null ); }
d1=$(hk t7 'hc send t8 "[#my-repo #2] 請看 parser 那一段"' "$KIT"); d2=$(hk t7 'hc send t8 "[#my-repo #2] 別的話"' "$KIT"); d3=$(hk t8 'hc send t8 "[#my-repo #2] 請看 parser 那一段"' "$KIT"); d4=$(hk t7 'hc send home/t2 "[#my-repo #2] 跨機器"' "$KIT")
check "sendcheck: the same words to the same cell (its agent named in --to) said on the card by this tab: refused 已經用卡片送到了; other words, another tab: nothing; another machine: kit task say told" 'printf "%s" "$d1" | mj /dev/stdin "h=d[\"hookSpecificOutput\"]; assert h[\"permissionDecision\"]==\"deny\" and h[\"permissionDecisionReason\"].startswith(\"已經用卡片送到了\")" && [ -z "$d2" ] && [ -z "$d3" ] && printf "%s" "$d4" | mj /dev/stdin "assert \"kit task say 2 --to home/t2\" in d[\"hookSpecificOutput\"][\"additionalContext\"]"'
if [ -n "$PWSH" ]; then e1=$(hk t7 'hc send t8 "[#my-repo #2] 請看 parser 那一段"' "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1"); e2=$(hk t7 'hc send t8 "[#my-repo #2] 別的話"' "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1"); e4=$(hk t7 'hc send home/t2 "[#my-repo #2] 跨機器"' "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
    check "kit.ps1 sendcheck: the same" 'same "$e1" "$d1" && [ -z "$e2" ] && same "$e4" "$d4"'; fi

# ---------- commit-msg: a Task: line written wrong, Task: not in the last paragraph: said how (t6f) ----------
printf 'fix\n\nTask: #2 (parser)\nCo-Authored-By: a <b@c>\n' > "$T/cm1"; printf 'fix\n\nTask: 2\n\nCo-Authored-By: a <b@c>\n' > "$T/cm2"
c1=$(tk check-commit "$T/cm1" 2>&1); c2=$(tk check-commit "$T/cm2" 2>&1)
check "check-commit: Task: written wrong: says Task: N; in its own paragraph: Task: 要放在最後一段（跟 Co-Authored-By 同一段，中間不要空行）" '[ "$c1" = "kit: 「Task: #2 (parser)」寫錯了：要寫成 Task: N（只有卡號），放在最後一段（跟 Co-Authored-By 同一段，中間不要空行）" ] && case $c2 in "kit: Task: 要放在最後一段（跟 Co-Authored-By 同一段，中間不要空行）"*) true;; *) false;; esac'
if [ -n "$PWSH" ]; then p1=$(tp check-commit "$T/cm1" 2>&1); p2=$(tp check-commit "$T/cm2" 2>&1); check "kit.ps1 check-commit: the same" '[ "$p1" = "$c1" ] && [ "$p2" = "$c2" ]'; fi

# ---------- kit event on <name> with no action waiting: the on: names cards wait for (t1p: spelled another way) ----------
tk act 2 "等背景" --wait on:build-x >/dev/null 2>&1; v1=$(kc event on buildx done 2>&1)
check "event on <name> no one waits for: the on: names waiting listed (#N 行動 k)" 'printf "%s\n" "$v1" | grep -q "^  卡上正在等的 on: build-x（#2 行動 [0-9]*）（名字不一樣就是拼錯了"'
if [ -n "$PWSH" ]; then v2=$(kp event on buildy done 2>&1); check "kit.ps1: the same" '[ "$(printf "%s\n" "$v2" | grep 正在等)" = "$(printf "%s\n" "$v1" | grep 正在等)" ]'; fi

# ---------- this kit older than the newest signed one: stopcheck says so (t1d6: a Mac on 0.32.33 a day) ----------
IN="$T/inst"; mkdir -p "$IN/unix" "$T/ksrc" "$T/appr" "$T/kc"; cp -R "$HERE/../unix/." "$IN/unix/"; cp "$HERE/../VERSION" "$IN/"
[ -f "$IN/unix/.rev" ] || git -C "$HERE/.." rev-parse HEAD > "$IN/unix/.rev"   # (installed: its commit, kit-rs's: kit task is kit-rs's only)
git -C "$T/ksrc" init -q; echo 99.0.0 > "$T/ksrc/VERSION"; git -C "$T/ksrc" add VERSION; git -C "$T/ksrc" -c user.name=t -c user.email=t@t commit -qm v; git -C "$T/ksrc" remote add origin https://example.com/me/agentkit.git
printf '%s\n' "$T/ksrc" > "$IN/unix/.repo"; printf 'serial: 1\nagentkit %s\n' "$(git -C "$T/ksrc" rev-parse HEAD)" > "$T/appr/approved.txt"; printf 'approvals: %s\n' "$T/appr" > "$T/kc/machine.yaml"
b1=$(cd "$T" && AGENTKIT_CONFIG="$T/kc" "$IN/unix/kit" task stopcheck 2>&1)
check "stopcheck: 這台 kit <this>，最新 99.0.0：kit self-update" 'printf "%s\n" "$b1" | grep -qx "這台 kit $(cat "$HERE/../VERSION")，最新 99.0.0：kit self-update"'
if [ -n "$PWSH" ]; then mkdir -p "$IN/windows"; cp "$HERE/../windows/"* "$IN/windows/"; printf '%s\n' "$T/ksrc" > "$IN/windows/.repo"
    b2=$(cd "$T" && AGENTKIT_CONFIG="$T/kc" "$PWSH" -NoProfile -File "$IN/windows/kit.ps1" task stopcheck 2>&1); check "kit.ps1 stopcheck: the same" '[ "$b2" = "$b1" ]'; fi

# ---------- kit note for an agent of another user (sudo -u jay kit note from root's tab): ps sees it; --tab names the tab (home/t2) ----------
n1=$(cd "$T" && AGENTKIT_CONFIG="$TK/conf" "$KIT" note --pid 1 --tab t5 --json "root 的格寫進度" 2>/dev/null)
check "note --pid of a process kill -0 is refused for (pid 1): written; --tab: its tab" 'printf "%s" "$n1" | mj /dev/stdin "assert d[\"tab\"]==\"t5\" and d[\"text\"]==\"root 的格寫進度\", d"'

finish
