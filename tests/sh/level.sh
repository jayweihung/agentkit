#!/usr/bin/env bash
# kit task levels (#300, #355): 緊急 優先 一般 不急; 緊急 and 優先 the owner's and the supervisor's only, three 優先 at most; the
# list, show --json, stopcheck in that order; the cards kit opens itself with theirs (#305 ③)
. "$(dirname "$0")/../lib.sh"
cd "$T"
mj() { python3 -c "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }
unset HC_TERMINAL_ID KIT_TAB
TK="$T/task"; W="$TK/repo"; mkdir -p "$W" "$TK/conf/tabs/t7" "$TK/conf/tabs/t9"; git -C "$W" init -q
printf 'agent\tdev\n' > "$TK/conf/tabs/t7/tab.tsv"; printf 'agent\tboss\n' > "$TK/conf/tabs/t9/tab.tsv"; printf 'boss=boss\n' > "$TK/conf/office.conf"
tk() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" task "$@" ); }          # the owner (no tab)
t7() { ( cd "$W" && KIT_TAB=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task "$@" ); }  # a cell
t9() { ( cd "$W" && KIT_TAB=t9 AGENTKIT_CONFIG="$TK/conf" "$KIT" task "$@" ); }  # the supervisor
lv() { tk show "$1" --json 2>/dev/null | mj /dev/stdin "print(d[\"level\"])"; }

tk new "一" >/dev/null 2>&1; tk new "二" >/dev/null 2>&1
e1=$(t7 set 1 level 緊急 2>&1); r1=$?; e2=$(t7 set 1 level 優先 2>&1); r2=$?; t7 set 2 level 不急 >/dev/null 2>&1; r3=$?
e4=$(tk set 1 level 很急 2>&1); r4=$?; tk set 1 level 緊急 >/dev/null 2>&1; r5=$?
j1=$(t7 set 1 level 優先 --json 2>/dev/null)
check "level: none set 一般; a cell may set 一般 or 不急, not 緊急 or 優先 (said who may); a word not one of the four: usage; the owner sets 緊急; --json: the error's code" '[ $r1 = 1 ] && [ $r2 = 1 ] && case $e1 in *"只有站長和主管（boss）能設 緊急"*) true;; *) false;; esac && [ $r3 = 0 ] && [ "$(lv 2)" = 不急 ] && [ $r4 = 1 ] && case $e4 in *"等級只能是 緊急、優先、一般、不急"*) true;; *) false;; esac && [ $r5 = 0 ] && [ "$(lv 1)" = 緊急 ] && printf "%s" "$j1" | mj /dev/stdin "assert d[\"error\"][\"code\"]==\"not_allowed\", d"'

for x in 三 四 五; do t9 new "$x" --level 優先 >/dev/null 2>&1; done; e6=$(t9 new "六" --level 優先 2>&1); r6=$?; e7=$(tk set 2 level 優先 2>&1); r7=$?
tk set 3 level 一般 >/dev/null 2>&1; tk set 2 level 優先 >/dev/null 2>&1; r8=$?; n=$(ls "$TK/conf/notes/tasks" | grep -c '^[0-9]*\.tsv$')
check "level: the supervisor sets 優先 (kit task new --level); a fourth 優先 refused, the three named, no card made; one made 一般, then another may be" '[ "$(lv 3)" = 一般 ] && [ "$(lv 4)" = 優先 ] && [ $r6 = 1 ] && case $e6 in *"優先同時最多 3 張"*"#5 五"*"#4 四"*"#3 三"*) true;; *) false;; esac && [ $r7 = 1 ] && [ $r8 = 0 ] && [ "$(lv 2)" = 優先 ] && [ "$n" = 5 ]'

l=$(tk list --json 2>/dev/null | mj /dev/stdin "print(\" \".join(str(x[\"id\"])+x[\"level\"] for x in d[\"tasks\"]))"); t=$(tk list 2>/dev/null | sed -n 's/^\(【[^】]*】\)\{0,1\}#\([0-9]*\) .*/\2/p' | paste -sd' ' -)
check "task list (--json too): 緊急 → 優先 → 一般 → 不急, the same level newest first; every card its level" '[ "$l" = "1緊急 5優先 4優先 2優先 3一般" ] && [ "$t" = "1 5 4 2 3" ]'

tk set 2 level 不急 >/dev/null 2>&1; for c in 2 1 3; do tk act "$c" "卡 $c 的事" --agent dev >/dev/null 2>&1; done
s=$( cd "$W" && KIT_TAB=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task stopcheck 2>/dev/null | sed -n 's/^任務 #\([0-9]*\) .*/\1/p' | paste -sd' ' -)
check "stopcheck: what is left on 緊急 cards first, 不急 last" '[ "$s" = "1 3 2" ]'

# the cards kit opens itself (#305 ③): a CI red no one waits for 緊急
( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" event ci 9a9a9a9 fail --channel web >/dev/null 2>&1 ); c=$(ls "$TK/conf/notes/tasks" | sed -n 's/^\([0-9]*\)\.tsv$/\1/p' | sort -n | tail -n 1)
check "a CI red no one waits for: its card 緊急" '[ "$c" = 6 ] && [ "$(lv 6)" = 緊急 ]'
finish
