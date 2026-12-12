#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291): kit office say, report, metrics, kit channel set, join, leave, say, kit tab show, kit agents, kit agent leave
# the very bytes bash leaves ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. Each step twice from the same state, through unix/kit: bash alone (KIT_RS=off)
# and with kit-rs (handed over first), at a fixed time (a fake date, KIT_RS_NOW) in one of three time zones, a fake hc that logs
# what it is asked: their stdout, stderr, exit code, hc's log and the whole state folder the same.
# Bash's side is kept in tests/gold/rs-office/ (lib.sh's gold, #357), not run: its state as gtree's sha256s, so the next step goes
# on from kit-rs's. KIT_GOLD=update makes it again: kit tab, agents, agent by bash; kit office and kit channel, whose bash is gone
# (#357), by kit-rs (as rs-write.sh's: look at what changed in the gold).
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS

# ---------- the fakes: date at KIT_RS_NOW (any +format, yesterday too), hc that logs (FT: one with the tiers, #305) ----------
F="$T/ofake"; FT="$T/ofake-t"; mkdir -p "$F" "$FT"
if /bin/date -d @0 +%s >/dev/null 2>&1; then DA='-d @$KIT_RS_NOW'; else DA='-r $KIT_RS_NOW'; fi
printf '#!/bin/sh\ncase "$1" in +*) [ -n "$KIT_RS_NOW" ] && exec /bin/date %s "$@";; -v-1d) [ -n "$KIT_RS_NOW" ] && { shift; KIT_RS_NOW=$((KIT_RS_NOW - 86400)); exec /bin/date %s "$@"; };; -d) [ -n "$KIT_RS_NOW" ] && [ "$2" = yesterday ] && { shift 2; KIT_RS_NOW=$((KIT_RS_NOW - 86400)); exec /bin/date %s "$@"; };; esac\nexec /bin/date "$@"\n' "$DA" "$DA" "$DA" > "$F/date"
cat > "$F/hc" <<'SH'
#!/bin/sh
printf '%s\n' "$*" >> "$HCLOG"
case "$*" in *--help) echo "usage: --ttl --queue"; exit 0;; esac
case "$1 $2" in
    "get t7"|"get t8") echo '{"pid": 41, "foreground": {"name": "claude", "pid": 42}, "cwd": "/w", "status": "idle"}'; exit 0;;
    "get tb") echo '{"pid": 43, "status": "working"}'; exit 0;;
    "get ts4"|"get ts5") echo '{"foreground": {"name": "-zsh", "argv": ["/bin/zsh", "-li"]}, "argv": ["/bin/zsh", "kit", "open", "claude", "--", "--resume", "from-argv-1"]}'; exit 0;;
    "get ts7") echo '{"foreground": {"name": "claude"}}'; exit 0;;
    get*) exit 3;;
    "put t8") echo '{"ok": true, "path": "/remote/inbox/a.txt"}'; exit 0;;
    "put "*) exit 1;;
    "send --json"*) case "$*" in *" t9 "*) echo 'error' >&2; exit 1;; esac; echo '{"queued":true}'; exit 0;;
    "exec "*) echo 'hc: not connected' >&2; exit 5;;
esac
exit 0
SH
sed 's/echo "usage: --ttl --queue"/echo "usage: --ttl --queue --digest --now"/' "$F/hc" > "$FT/hc"
printf '#!/bin/sh\n"%s" "$@"; s=$?\n[ "$1" = --commit ] || echo "$s $1 $2" >> "%s"\nexit $s\n' "$RS" "$T/rs-exit" > "$F/kit-rs"
chmod +x "$F/date" "$F/hc" "$FT/hc" "$F/kit-rs"; : > "$T/rs-exit"

# ---------- the state: cards (a split meeting and a dropped action yesterday), tabs (the supervisor's), channels, numbers ----------
B0=1796700000; Y0=$((B0 - 86400)); HT=$'\t'
tl() { local IFS=$HT; printf '%s\n' "$*"; }
S0="$T/ostate0"; TD="$S0/notes/tasks"; mkdir -p "$TD" "$S0/tabs/t7" "$S0/tabs/t8" "$S0/tabs/tb" "$S0/tabs/t9" "$T/files"
printf 'agent\tdev\n' > "$S0/tabs/t7/tab.tsv"; printf 'agent\tqa\n' > "$S0/tabs/t8/tab.tsv"; printf 'agent\tboss\n' > "$S0/tabs/tb/tab.tsv"; printf 'agent\tboss9\n' > "$S0/tabs/t9/tab.tsv"
printf 'machine=rsm\nboss=boss\nchannel.ops.repos=x,files\nchannel.ops.agents=dev,qa\nchannel.herdr.lead=qa\nchannel.herdr.agents=dev,rsm2/t3\n' > "$S0/office.conf"
printf 'channel.crlf.agents=dev\r\nchannel.crlf.repos=a\r\n' >> "$S0/office.conf"
mkdir -p "$S0/notes/channels"; { tl $((B0 - 100)) say dev t7 "舊問題" ""; tl $((B0 - 90)) reply qa t8 "回了" 1; tl $((B0 - 80)) deliver dev t7 sent 1; } > "$S0/notes/channels/ops.tsv"
printf 'goal.build_min=20 dev 建置分鐘\ngoal.red=5 qa 紅燈數\ngoal.none=3 qa 沒量的\n' >> "$S0/office.conf"
{ tl "$Y0" new dev t7 "分工的卡" ops; tl $((Y0 + 1)) take dev t7 "" ""; tl $((Y0 + 2)) meet "" t7 "分工" "qa,dev"; tl $((Y0 + 3)) reply qa t8 "我做 A" ""
  tl $((Y0 + 4)) meet "" t7 "分工" "qa"; tl $((Y0 + 5)) meetend "" "" "好" 2; tl $((Y0 + 6)) reply qa t8 "晚了" ""
  tl $((Y0 + 7)) act dev t7 "第一件" "|"; tl $((Y0 + 8)) act dev t7 "第二件" "|"; tl $((Y0 + 9)) actdone dev t7 "第二件" 2 "不做：跟 #2 重複"
  tl $((Y0 + 10)) actdone "" t8 "" 9 "不做：沒有這件"; tl $((Y0 + 11)) act "" "" "巡邏：x" "|"; } > "$TD/1.tsv"
{ tl $((Y0 + 20)) new "" "" "同一句話" ""; tl $((Y0 + 21)) from "" t8 "" ""; tl $((Y0 + 22)) meet "" t8 "分工" "dev"; tl $((Y0 + 23)) act "" t7 "回了" "|"; } > "$TD/2.tsv"
{ tl $((B0 - 900)) new "" "" "收了的卡" ""; tl $((B0 - 800)) done "" "" "x" ""; } > "$TD/3.tsv"
: > "$TD/4.tsv"
# the numbers kept (kit office metrics): days before, machines, one not reached; the goal numbers read
{ for d in 2026-12-01:80 2026-12-02:95; do tl "${d%:*}" commit "${d#*:}" 100 "${d#*:}" "dev×3,qa×2"; done
  tl 2026-12-02 commit@rsm 5 10 50 ""; tl 2026-12-02 commit@far2 - - - 沒量到; tl 2026-12-02 send 9 10 90 ""; tl 2026-12-02 send@far2 - - - x
  tl 2026-12-02 split x 0 0 ""; tl 2026-12-03 short 1 2; } > "$S0/office-metrics.tsv"
printf 'at\t%s\t%s\nbuild_min\t30\t\t7\nred\t2\t%s\t\n' $((B0 - 600)) $((B0 - 700)) $((B0 - 3000)) > "$S0/office-goals.tsv"
# a channel repo here with commits yesterday (in each of the three time zones)
mkdir -p "$HOME/src/x"; ( cd "$HOME/src/x" && git init -q && for m in "A"$'\n\n'"Task: 1" "B"$'\n\n'"Herdr: rsm/t7" "C"$'\n\n'"Task: #2 "$'\n'"Herdr: rsm/t8"; do
    GIT_COMMITTER_DATE="@$((Y0 + 60)) +0800" GIT_AUTHOR_DATE="@$((Y0 + 60)) +0800" git -c user.name=t -c user.email=t@t commit -q --allow-empty -m "$m"; done )
printf '早報第一行   \n\n第二行\t\n\n\n' > "$T/files/rep.txt"; printf '  \n\t\n' > "$T/files/blank.txt"; head -c 16001 /dev/zero | tr '\0' x > "$T/files/big.txt"
printf 'a\0b\n' > "$T/files/nul.txt"; printf '行尾全形空白\343\200\200\n' > "$T/files/wide.txt"
LONG=$(printf '很長的一段話，%.0s' $(seq 1 40)); LONG2=$(printf '很長的一段話，%.0s' $(seq 1 90))
# (kit tab show, kit agents, kit agent: two sources in the state folder (one a git repo with a new and a changed agent), tabs with
# items, folders with .agentkit (one placed with an agent the sources have, one only kit's copy has))
P="$T/ostate"; TS="$S0/src/team"; PS="$S0/src/plain"
mkdir -p "$TS/rules" "$TS/skills/s1" "$TS/skills/s2" "$TS/mcp" "$TS/agents" "$PS/rules" "$PS/agents" "$PS/plugins/pg/.claude-plugin" "$S0/work/proj/sub" "$S0/work/old" "$S0/placed"
for r in security gerrit-flow r2; do echo "$r" > "$TS/rules/$r.md"; done; echo plain > "$PS/rules/p1.md"; echo '{}' > "$PS/plugins/pg/.claude-plugin/plugin.json"
printf -- '---\nname: s1\ndescription: d\n---\nx\n' > "$TS/skills/s1/SKILL.md"; cp "$TS/skills/s1/SKILL.md" "$TS/skills/s2/SKILL.md"; printf 'name: m1\ncommand: x\n' > "$TS/mcp/m1.yaml"
printf 'name: team\nrequired:\n  rules: [security]\n  skills: [s2]\n' > "$TS/kit.yaml"
printf -- '---\nname: gerrit\ndescription: Gerrit "helper" \\ x\nrules:  [gerrit-flow, nope]\nskills: [s2]\nmcp:    [m1]\ntools:\n  only: [Read, Grep]\n  deny: [Bash]\n---\nYou are\tthe helper.\n\n' > "$TS/agents/gerrit.md"
printf -- '---\nname: blocky\nskills:\n  - s1\n\n  # the other\n  - s2\n\n# next\nrules: [r2]\n---\nbody\n' > "$TS/agents/blocky.md"
printf -- '---\r\nname: crlf\r\nrules: [r2]\r\n---\r\nbody\r\n' > "$TS/agents/crlf.md"; printf 'no header\n' > "$TS/agents/nofm.md"; printf -- '---\nname: x\n  bad\n---\n' > "$TS/agents/badfm.md"
( cd "$TS" && git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -q -m init )
printf -- '---\nname: fresh\n---\n' > "$TS/agents/fresh.md"; printf 'more\n' >> "$TS/agents/crlf.md"
printf -- '---\nname: plain1\ndescription: 平的\nrules: [p1, security]\nplugins: [pg]\n---\n' > "$PS/agents/plain1.md"
printf '# written by kit\nsources:\n  - %s\n  - %s\nadded: [skill:s1, rule:r2, rule:p1]\nremoved: [rule:r2]\n' "$P/src/team" "$P/src/plain" > "$S0/machine.yaml"
printf 'agent:gerrit\nskill:s1\nnot:rule:gerrit-flow\nrule:security\nrule:bad name\nskill:s1\r\ntool:claude\n' > "$S0/work/proj/.agentkit"; printf 'agent:gone\nplugin:pg\n' > "$S0/work/old/.agentkit"
printf -- '---\nname: gone\nrules: [p1]\nskills: [s9]\n---\n' > "$S0/placed/$(printf '%s' "$P/work/old" | cksum | awk '{ print $1 }').md"
mkdir -p "$S0/tabs/ts1" "$S0/tabs/ts2" "$S0/tabs/ts3"
{ printf 'tool\tclaude\nagent\tgerrit\ndir\t%s\nmade\t1796600000\npid\t0\n' "$P/work/proj/sub"; printf 'item\tskill\ts1\tagent\nitem\trule\tsecurity\t\nitem\tskill\ts2\tyou\nitem\tmcp\tm1\tagent\n'; } > "$S0/tabs/ts1/tab.tsv"
{ printf 'tool\tcodex\ndir\t%s\npid\t999999999\n' "$P/work/old"; printf 'item\tplugin\tpg\tyou\nitem\t\tx\ty\n'; } > "$S0/tabs/ts2/tab.tsv"
printf 'tool\tomp\ndir\t/nonexistent/x\n' > "$S0/tabs/ts3/tab.tsv"
# (kit tab bind, resume: tabs with a session kept, one without, one hc says still runs Claude; a tab's memory and its agent's; a
# Claude above kit (a script by that name) whose folder's newest transcript is its conversation)
mkdir -p "$S0/tabs/ts4" "$S0/tabs/ts5" "$S0/tabs/ts6" "$S0/tabs/ts7" "$S0/tabs/ts1/memory/sub" "$S0/memory/gerrit"
printf 'tool\tclaude\nsession\tabc-1\ndir\t%s\n' "$P/work/proj" > "$S0/tabs/ts4/tab.tsv"; printf "tool\tclaude\ndir\t%s\n" "$HOME" > "$S0/tabs/ts5/tab.tsv"
printf 'tool\tclaude\nsession\tx-6\n' > "$S0/tabs/ts6/tab.tsv"; printf 'tool\tclaude\nsession\ty-7\ndir\t/nonexistent\n' > "$S0/tabs/ts7/tab.tsv"
echo tab > "$S0/tabs/ts1/memory/a.md"; echo tab2 > "$S0/tabs/ts1/memory/sub/c.md"; echo agent > "$S0/memory/gerrit/a.md"
mkdir -p "$T/fakebin"; printf '#!/bin/sh\n"$@"\n' > "$T/fakebin/claude"; chmod +x "$T/fakebin/claude"
CTR="$HOME/.claude/projects/$(printf '%s' "$T/files" | sed 's|[^A-Za-z0-9]|-|g')"; mkdir -p "$CTR"

# ---------- the steps: "ENV;ENV|ARGS" (NOTAB: no tab; CONF=k=v: office.conf's k= that from this step on; DAY=N: N days later) ----------
STEPS=(
"KIT_TAB=t7|office|say|請幫我看 X"
"KIT_TAB=t7|office|say|請幫我看 X"
"NOTAB|office|say|站長說的事|--by-owner|--json"
"KIT_TAB=t7|office|say|從格子開的|--tab|t8|--channel|ops"
"KIT_TAB=t7|office|say|從格子開的|--tab|t8|--channel|ops|--json"
"KIT_TAB=t7|office|say|同一句話|--tab|t8"
"KIT_TAB=t7|office|say|遠端格開的。|--tab|home/t5|--json"
"KIT_TAB=t7|office|say|x|--channel|Bad"
"KIT_TAB=t7|office|say|x|--tab|.bad|--json"
"KIT_TAB=t7|office|say"
"KIT_TAB=t7|office|say|--json"
"KIT_TAB=t7|office|say|   "
"KIT_TAB=t7|office|say|$LONG"
"KIT_TAB=t7|office|say|--|-開頭的話"
"KIT_TAB=t7|office|say|x|--frob"
"KIT_TAB=t7|office|say|x|--tab"
"KIT_TAB=t8;CONF=boss=nobody|office|say|沒有主管格"
"KIT_TAB=t8;CONF=boss=Bad!|office|say|壞的主管名|--json"
"KIT_TAB=t8;CONF=boss=boss9|office|say|主管格送不到？"
"KIT_TAB=t7|office|report"
"KIT_TAB=t7|office|report|--json"
"KIT_TAB=t7|office|report|今天的早報  |第二段"
"KIT_TAB=t7|office|report|--file|rep.txt"
"KIT_TAB=t7|office|report"
"NOTAB|office|report|--json"
"KIT_TAB=t8|office|report|--file|rep.txt|--json"
"KIT_TAB=t7|office|report|--file|nofile"
"KIT_TAB=t7|office|report|--file|rep.txt|more"
"KIT_TAB=t7|office|report|--file|blank.txt"
"KIT_TAB=t7|office|report|--file|big.txt|--json"
"KIT_TAB=t7|office|report|--file|nul.txt"
"KIT_TAB=t7|office|report|--file|wide.txt"
"KIT_TAB=t7|office|report|--file"
"KIT_TAB=t7|office|report|--|-早報"
"KIT_TAB=t7|office|report|--x"
"NOTAB|office|metrics"
"NOTAB|office|metrics|--json"
"NOTAB|office|metrics|--days|1"
"NOTAB|office|metrics|--days|365|--json"
"NOTAB|office|metrics|--days|0"
"NOTAB|office|metrics|--days|366"
"NOTAB|office|metrics|--days|07|--json"
"NOTAB|office|metrics|--days"
"NOTAB|office|metrics|x"
"NOTAB|office|metrics|--raw"
"NOTAB|office|metrics|--raw|--json"
"DAY=1|office|metrics|--json"
"DAY=1;KIT_TAB=t7|office|report"
"DAY=2;KIT_TAB=t7|office|report|--json"
"DAY=2|office|metrics"
"KIT_TAB=t7;CONF=tasks=far1|office|say|遠端的卡|--tab|t8|--json"
"KIT_TAB=t7;CONF=tasks=far1|office|report|--file|rep.txt"
"KIT_TAB=t7;CONF=tasks=far1|office|report|--file|rep.txt|x"
"KIT_TAB=t7;CONF=tasks=far1|office|report|--file|nofile"
"KIT_TAB=t7;CONF=tasks=far1|office|metrics|--days|3"
"CONF=tasks=far1|office|metrics|--raw"
"CONF=tasks=far1;KIT_TASKS_HERE=1|office|metrics|--raw"
"KIT_TAB=t7|channel|say|ops|問 qa 一件事"
"KIT_TAB=t8|channel|say|ops|qa 問 dev"
"NOTAB|channel|say|ops|站長問的|--json"
"NOTAB|channel|say|lonely|沒人的頻道"
"CONF=channel.nolead.agents=ghost|channel|say|nolead|沒格子的負責人|--json"
"CONF=channel.nolead.agents=ghost|channel|say|nolead|沒格子的負責人"
"KIT_TAB=t8;CONF=channel.nolead.agents=ghost|channel|say|nolead|格子問的"
"KIT_TAB=t7|channel|say|herdr|附檔|--file|rep.txt|--file|$T/files/blank.txt"
"KIT_TAB=tb|channel|say|herdr|給 qa 的檔|--file|rep.txt|--json"
"KIT_TAB=t7|channel|say|ops|代問|--for|t9|--json"
"KIT_TAB=t7|channel|say|ops|代問|--for|home/t5"
"KIT_TAB=t7|channel|say|ops|x|--file|nofile"
"KIT_TAB=t7|channel|say|ops|x|--file"
"KIT_TAB=t7|channel|say|ops|x|--for|.bad|--json"
"KIT_TAB=t7|channel|say|ops"
"KIT_TAB=t7|channel|say|ops|   "
"KIT_TAB=t7|channel|say|Bad|x"
"KIT_TAB=t7|channel|say|ops|--|-x 開頭|--json"
"KIT_TAB=t7|channel|say|ops|x|--frob"
"KIT_TAB=t7|channel|say|ops|$LONG2"
"KIT_TAB=t9|channel|say|lonely|送不到的負責人"
"KIT_TAB=t7;CONF=tasks=far1|channel|say|ops|遠端的頻道|--file|rep.txt"
"NOTAB|channel|set|newch|--repo|r1|--repo|r2|--agent|dev|--agent|qa|--agent|dev"
"NOTAB|channel|set|newch|--lead|qa|--json"
"NOTAB|channel|set|newch|--lead|t8"
"NOTAB|channel|set|newch"
"NOTAB|channel|set|newch|--repo|Bad"
"NOTAB|channel|set|newch|--agent|.x|--json"
"NOTAB|channel|set|newch|--lead"
"NOTAB|channel|set|Bad"
"NOTAB|channel|set"
"NOTAB|channel|set|a|b"
"NOTAB|channel|set|ops|--lead|home/t5|--json"
"NOTAB|channel|set|crlf|--agent|qa"
"NOTAB|channel|set|ops|--|x"
"NOTAB|channel|join|ops|--agent|t9|--agent|dev"
"NOTAB|channel|join|ops"
"NOTAB|channel|join|newch2|--agent|qa|--json"
"NOTAB|channel|leave|ops|--agent|dev"
"NOTAB|channel|leave|nosuch|--agent|qa"
"NOTAB|channel|leave|ops|--agent|qa|--agent|t9|--json"
"CONF=tasks=far1|channel|join|ops|--agent|qa"
"NOTAB|tab|show|ts1|--json"
"NOTAB|tab|show|ts2|--json"
"NOTAB|tab|show|ts3|--json"
"NOTAB|tab|show|nosuch|--json"
"NOTAB|tab|show|ts1"
"NOTAB|tab|show|--json"
"NOTAB|tab|show|.bad|--json"
"RM=machine.yaml|tab|show|ts1|--json"
"NOTAB|agents|--json"
"NOTAB|agents"
"NOTAB|agents|--json|x"
"NOTAB|agents|--open|--json"
"RM=machine.yaml|agents|--json"
"NOTAB|agent|gerrit|add|skill|s1"
"NOTAB|agent|gerrit|add|skill|s1"
"NOTAB|agent|gerrit|rm|rule|gerrit-flow"
"NOTAB|agent|gerrit|rm|rule|gerrit-flow"
"NOTAB|agent|gerrit|rm|mcp|m1"
"NOTAB|agent|gerrit|add|mcp|nope"
"NOTAB|agent|gerrit|add|tool|x"
"NOTAB|agent|gerrit|frob|skill|s1"
"NOTAB|agent|gerrit|add|skill"
"NOTAB|agent|nobody|add|skill|s1"
"NOTAB|agent|nobody|add|skill|a\\b"
"NOTAB|agent|blocky|rm|skill|s2"
"NOTAB|agent|crlf|add|rule|security"
"NOTAB|agent|nofm|add|rule|security"
"NOTAB|agent|badfm|add|rule|security"
"NOTAB|agent|plain1|rm|plugin|pg"
"AGENTKIT_SOURCES=$P/src|agent|plain1|add|skill|s1"
"APPR=1|agent|blocky|add|rule|security"
"KIT_LOCK_WAIT=0;MKDIR=sync.lock|agent|gerrit|add|skill|s2"
"NOTAB|agents|--json"
"NOTAB|agent|plain1|delete"
"NOTAB|agent|gerrit|delete"
"NOTAB|agent|Bad|delete"
"NOTAB|agent|nobody|delete"
"NOTAB|agent|x|y|z|w|v"
"NOTAB|agents|--json"
"NOTAB|tab|show|ts1"
"QUIET=1|tab|show|ts1"
"NOTAB|tab|show|ts3"
"NOTAB|tab|show|nosuch"
"NOTAB|tab|show"
"NOTAB|tab|show|.bad"
"NOTAB|tab|show|a|b|--json"
"RM=machine.yaml|tab|rm|ts3"
"NOTAB|tab|rm|--json"
"NOTAB|tab|rm|ts3|nosuch|ts3"
"NOTAB|tab|rm|-x"
"KIT_TAB=ts1|tab|bind|gerrit"
"NOTAB|tab|bind|blocky|--tab|ts9"
"NOTAB|tab|bind|nope|--tab|ts9"
"NOTAB|tab|bind|Bad|--tab|ts9"
"NOTAB|tab|bind|gerrit"
"NOTAB|tab|bind|gerrit|--tab"
"NOTAB|tab|bind|gerrit|x"
"NOTAB|tab|bind"
"NOTAB|tab|bind|gerrit|--tab|.bad"
"RM=machine.yaml|tab|bind|gerrit|--tab|ts9"
"CLAUDE=1;KIT_TAB=ts8|tab|bind|gerrit"
"NOTAB|tab|resume|ts4"
"NOTAB|tab|resume|ts5|--json"
"NOTAB|tab|resume|ts1|--json"
"NOTAB|tab|resume|ts2|--json"
"NOTAB|tab|resume|ts6|--json"
"NOTAB|tab|resume|ts7"
"NOTAB|tab|resume|nosuch|--json"
"NOTAB|tab|resume|home/t5|--json"
"NOTAB|tab|resume"
"NOTAB|tab|resume|a|b"
"NOTAB|tab|resume|-x|--json"
"HC_TERMINAL_ID=t99|tab|resume|ts4|--json"
"NOTAB|tab|keep|ts1|t7|--json"
"NOTAB|tab|keep"
)
ZS=(Asia/Taipei UTC America/Los_Angeles)
SR="$T/osr"; cp -R "$S0" "$SR"
GSUB=(PLACED "$(printf '%s' "$P/work/old" | cksum | awk '{ print $1 }')" "${GSUB[@]}")   # (a placed agent's file: its folder's cksum, in this run's T)
runk() { # runk MODE I ENVS ARGS... : one step on a copy of $SR at $P (MODE b: bash alone; r: kit-rs), its out, err, code in $T/o.MODE, its state $T/s.MODE
    local m=$1 i=$2 e=$3 ev=() x now=$((B0 + 1000 + i * 37)) path="$F:$PATH" cl=""; shift 3
    [ "$e" = NOTAB ] || IFS=';' read -r -a ev <<< "$e"
    rm -rf "$P"; cp -R "$SR" "$P"; : > "$T/hc.$m"
    for x in ${ev[@]+"${ev[@]}"}; do case $x in
        RM=*) rm -f "$P/${x#RM=}";; MKDIR=*) mkdir -p "$P/${x#MKDIR=}";; APPR=*) echo "approvals: $T/appr" >> "$P/machine.yaml";;
        CONF=*) x=${x#CONF=}; { grep -v "^${x%%=*}=" "$P/office.conf"; printf '%s\n' "$x"; } > "$P/oc" && mv "$P/oc" "$P/office.conf";;
        DAY=*) now=$((now + ${x#DAY=} * 86400));; CLAUDE=*) cl="$T/fakebin/claude"; touch "$CTR/sess-1.jsonl";; esac; done
    ( cd "$T/files" && env -u KIT_TAB -u HC_TERMINAL_ID ${ev[@]+"${ev[@]}"} AGENTKIT_CONFIG="$P" HCLOG="$T/hc.$m" KIT_RS_NOW=$now TZ=${ZS[$((i % 3))]} PATH="$path" \
        KIT_RS=$(case $m:$1 in b:tab|b:agents|b:agent) echo off;; *) echo "$F/kit-rs";; esac) $cl "$KIT" "$@" > "$T/o.$m" 2> "$T/e.$m"; echo $? > "$T/c.$m" )
    case $e in *MKDIR=*) for x in ${ev[@]+"${ev[@]}"}; do case $x in MKDIR=*) rmdir "$P/${x#MKDIR=}";; esac; done;; esac   # (not left for the next steps)
    rm -rf "$T/s.$m"; mv "$P" "$T/s.$m"
}
stree() { gtree "$1" | grep -Ev '^[a-z] (.*/)?\.git(/| |$)'; }
# side M I ENVS ARGS... : runk, then its out, err, code, hc's log and what it changed in the state (gtree: each file's sha256, git's own left out)
side() { local x; runk "$@"; for x in o e c; do echo "== $x"; cat "$T/$x.$1"; done
    echo "== hc"; grep -vx 'send --help' "$T/hc.$1"; echo "== state"; stree "$T/s.$1" > "$T/t.$1"; diff "$T/t.was" "$T/t.$1" | grep '^[<>]'; }   # (kit-rs asks whether hc has --now: 新的一句話's tier, #305)
nd=0; i=0; stree "$SR" > "$T/t.was"
for st in "${STEPS[@]}"; do
    i=$((i + 1)); IFS='|' read -r -a a <<< "$st"; e=${a[0]}; a=("${a[@]:1}")
    k0=$(wc -l < "$T/rs-exit"); yr=$(side r $i "$e" "${a[@]}")
    tail -n +$((k0 + 1)) "$T/rs-exit" | grep -qE "^[0-9]+ ${a[0]}( |$)" || echo "  step $i ($st): not kit-rs's"
    k0=$(wc -l < "$T/rs-exit"); yb=$(gold @step side b $i "$e" "${a[@]}")   # (bash's: gold, #357)
    head -n "$k0" "$T/rs-exit" > "$T/rs-exit.n"; mv "$T/rs-exit.n" "$T/rs-exit"   # (KIT_GOLD=update's kit-rs: not counted)
    [ "$yb" = "$yr" ] || { nd=$((nd + 1)); echo "  step $i differs ($st): bash | kit-rs"; diff <(printf '%s\n' "$yb") <(printf '%s\n' "$yr") | head -n 16 | sed 's/^/    /'; }
    rm -rf "$SR"; mv "$T/s.r" "$SR"; mv "$T/t.r" "$T/t.was"
done
nb=$(awk '$1 == 3' "$T/rs-exit" | wc -l | tr -d ' ')
echo "kit-rs office, channel, tab, agents: ${#STEPS[@]} steps against bash, $nd differ; kit-rs said 3 to $nb"
check "kit office say, report, metrics, kit channel set, join, leave, say, kit tab show --json, kit agents --json, kit agent: kit-rs the bytes bash leaves (out, err, exit, hc's log, the state; ${#STEPS[@]} steps, $nd differ)" '[ $nd = 0 ]'
check "kit-rs did them itself (but a report's text bash reads in its own way: NUL, a wide space at a line's end; kit agents --open)" '[ "$(grep -c "^3 " "$T/rs-exit")" = 3 ] && [ "$(grep -cE "^[0-9]+ (office (say|report|metrics)|channel (set|join|leave|say)|tab.*|agents .*|agent .*)$" "$T/rs-exit")" = ${#STEPS[@]} ]'
check "the morning report: kept, yesterday's commits with a card, the split meetings talked, the dropped actions; metrics measured once a day" 'grep -q "^-早報$" "$SR/notes/tasks/report.txt" && [ -s "$SR/notes/tasks/commits-2026-12-07.tsv" ] && grep -q "^x	2	3$" "$SR/notes/tasks/commits-2026-12-07.tsv" && grep -q "^2026-12-07	commit	" "$SR/office-metrics.tsv"'
# (#305) 新的一句話 to the supervisor typed now, on an hc with tiers (bash's queued: the step's hc log compared on one without)
rm -rf "$P"; cp -R "$S0" "$P"
( cd "$T/files" && KIT_TAB=t7 AGENTKIT_CONFIG="$P" HCLOG="$T/hc.now" KIT_RS_NOW=$B0 PATH="$FT:$F:$PATH" KIT_RS="$F/kit-rs" "$KIT" office say "分級" >/dev/null 2>&1 )
printf 'channel.nolead.agents=ghost\n' >> "$P/office.conf"
( cd "$T/files" && AGENTKIT_CONFIG="$P" HCLOG="$T/hc.now" KIT_RS_NOW=$B0 PATH="$FT:$F:$PATH" KIT_RS="$F/kit-rs" "$KIT" channel say nolead "沒人收" >/dev/null 2>&1
  KIT_TAB=t7 AGENTKIT_CONFIG="$P" HCLOG="$T/hc.now" KIT_RS_NOW=$B0 PATH="$FT:$F:$PATH" KIT_RS="$F/kit-rs" "$KIT" channel say herdr "看檔" --file rep.txt >/dev/null 2>&1 )
check "kit office say by kit-rs: 新的一句話 to the supervisor --now on an hc with tiers; kit channel say: 站長問 --now, a question to a cell queued as it was (#305), its file put there" 'grep -q "^send --json --now tb .*新的一句話：分級。" "$T/hc.now" && grep -q "^send --json --now tb .*站長問：沒人收" "$T/hc.now" && grep -q "^send --json --queue --key chan:herdr:1 t8 .*附檔：/remote/inbox/a.txt" "$T/hc.now" && grep -q "^put t8 $T/files/rep.txt$" "$T/hc.now" || { cut -c1-150 "$T/hc.now" >&2; false; }'
# kit tab show --json, kit agents --json by kit-rs (the steps above: the same as bash): what they say
rm -rf "$P"; cp -R "$S0" "$P"
x=$(cd "$T/files" && AGENTKIT_CONFIG="$P" PATH="$F:$PATH" KIT_RS="$F/kit-rs" "$KIT" tab show ts1 --json 2>&1); y=$(cd "$T/files" && AGENTKIT_CONFIG="$P" PATH="$F:$PATH" KIT_RS="$F/kit-rs" "$KIT" agents --json 2>&1)
check "kit tab show --json by kit-rs: an item the account has too, one the folder has (the placed agent's, not the ones taken out, then its own), the account's" 'printf "%s" "$x" | grep -qF "\"name\": \"s1\", \"from\": \"agent\", \"below\": \"account\"" && printf "%s" "$x" | grep -qF "\"name\": \"m1\", \"from\": \"agent\", \"below\": \"folder\"" && printf "%s" "$x" | grep -qF "\"folder\": {\"dir\": \"$P/work/proj\", \"items\": [{\"kind\": \"skill\", \"name\": \"s2\"}, {\"kind\": \"mcp\", \"name\": \"m1\"}, {\"kind\": \"skill\", \"name\": \"s1\"}, {\"kind\": \"rule\", \"name\": \"security\"}]}"'
check "kit agents --json by kit-rs: each agent's git state (new, changed, none), its lists, its prompt" 'printf "%s" "$y" | grep -qF "{\"name\": \"fresh\", \"description\": \"\", \"source\": \"team\", \"path\": \"$P/src/team/agents/fresh.md\", \"git\": \"new\"" && printf "%s" "$y" | grep -qF "\"path\": \"$P/src/team/agents/crlf.md\", \"git\": \"changed\"" && printf "%s" "$y" | grep -qF "\"rules\": [\"gerrit-flow\", \"nope\"], \"skills\": [\"s2\"], \"mcp\": [\"m1\"], \"plugins\": [], \"tools_only\": [\"Read\", \"Grep\"], \"tools_deny\": [\"Bash\"]," && printf "%s" "$y" | grep -qF "\"prompt\": \"You are\\tthe helper.\"}"'
# kit tab bind by kit-rs under a Claude (a script by that name): its tool, pid, folder, the conversation (its folder's newest transcript); the
# tab's memory joins the agent's, the agent's own kept
rm -rf "$P"; cp -R "$S0" "$P"; touch "$CTR/sess-1.jsonl"
( cd "$T/files" && KIT_TAB=ts1 AGENTKIT_CONFIG="$P" PATH="$F:$PATH" KIT_RS="$F/kit-rs" "$T/fakebin/claude" "$KIT" tab bind gerrit >/dev/null 2>&1 )
check "kit tab bind by kit-rs under a Claude: tool, pid, dir, session in tab.tsv; the tab's memory joins the agent's" 'grep -qx "tool	claude" "$P/tabs/ts1/tab.tsv" && grep -qx "session	sess-1" "$P/tabs/ts1/tab.tsv" && grep -qx "dir	$T/files" "$P/tabs/ts1/tab.tsv" && grep -qx "memory	$P/memory/gerrit" "$P/tabs/ts1/tab.tsv" && grep -qx agent "$P/memory/gerrit/a.md" && grep -qx tab2 "$P/memory/gerrit/sub/c.md" && tail -n 1 "$T/rs-exit" | grep -q "^0 tab bind"'
finish
