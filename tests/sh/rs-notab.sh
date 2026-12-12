#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291) with no tab in its environment (KIT_TAB, HC_TERMINAL_ID unset: ssh, cron, CI, sudo, su) ----------
# kit-rs finds a parent's tab itself (tab_of_parents: the nearest parent on a terminal with KIT_TAB or HC_TERMINAL_ID), none:
# written as no tab, never exit 3 (bash's rs_run looked it up before). kit task say, new, stopcheck --json, kit pending add,
# done, kit event; kit pending add|done with the questions on another machine (office.conf tasks=, pend_far): forwarded by
# kit-rs over hc exec. Only kit-rs, the values written here (no bash compared). A fake parent: a shell on a terminal (python's
# pty) whose environment has the tab, kit-rs's not.
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
python3 -c 'import pty' 2>/dev/null || { echo "no python3 pty: skipped"; finish; exit; }
unset KIT_RS KIT_TAB_PARENTS   # (lib.sh's KIT_TAB_PARENTS=0: this section is the one that looks)
export KIT_RS_LOG="$T/fall"; : > "$KIT_RS_LOG"   # (kit-rs's exit 3: a line each; none expected)

# ---------- the state: a tab t7 (agent dev), a channel, a fake hc that logs (exec: the cards' machine answers) ----------
export AGENTKIT_CONFIG="$T/conf"; C=$AGENTKIT_CONFIG; mkdir -p "$C/tabs/t7" "$C/notes/tasks" "$T/fhc"
printf 'agent\tdev\n' > "$C/tabs/t7/tab.tsv"
printf 'machine=rsm\nchannel.ops.agents=dev\n' > "$C/office.conf"
cat > "$T/fhc/hc" <<'SH'
#!/bin/sh
printf '%s\n' "$*" >> "$HCLOG"
case "$*" in
    exec*"-- kit pending --json") printf '{"pending": [{"id": "qa", "what": "別台的題", "tab": "rsm/t7"}, {"id": "qb", "what": "別格的", "tab": "rsm/t8"}]}\n';;
    exec*"-- kit task page") printf '5\0371\037doing\037做一半\037ops\037\037\n';;
    exec*"-- kit pending sign-message "*) printf '要簽的字';;
    exec*) echo "那台做好了";;
    *) exit 1;;
esac
SH
chmod +x "$T/fhc/hc"; export PATH="$T/fhc:$PATH" HCLOG="$T/hc.log"; : > "$HCLOG"
O="$T/o"
# notab CMD... : CMD with no tab anywhere above (its shell the top of kit's walk, KIT_PROC_TOP); OUT ERR RC
notab() { env -u KIT_TAB -u HC_TERMINAL_ID O="$O" sh -c 'KIT_PROC_TOP=$$; export KIT_PROC_TOP; "$@" > "$O.out" 2> "$O.err"; echo $? > "$O.rc"' sh "$@" < /dev/null
    OUT=$(cat "$O.out"); ERR=$(cat "$O.err"); RC=$(cat "$O.rc"); }
# onpty TAB CMD... : CMD run by a shell on a terminal whose environment has KIT_TAB=TAB; CMD's has no tab; OUT ERR RC
onpty() { local tab=$1; shift; rm -f "$O.rc"
    env -u HC_TERMINAL_ID KIT_TAB="$tab" O="$O" python3 -c 'import pty, sys; pty.spawn(sys.argv[1:])' sh -c 'unset KIT_TAB; KIT_PROC_TOP=$$; export KIT_PROC_TOP; "$@" > "$O.out" 2> "$O.err"; echo $? > "$O.rc"' sh "$@" < /dev/null > /dev/null 2>&1
    OUT=$(cat "$O.out" 2>/dev/null); ERR=$(cat "$O.err" 2>/dev/null); RC=$(cat "$O.rc" 2>/dev/null); }
last() { tail -n 1 "$C/notes/tasks/$1.tsv" | cut -f "$2" | tr '\t' '|'; }   # last N FIELDS : card N's last line, those fields

# ---------- a parent's tab: found ----------
onpty t7 "$RS" task new 沒格開的 --channel ops
check "task new, the tab only a parent has: done by kit-rs, written as t7 (dev)" '[ "$RC" = 0 ] && [ -s "$C/notes/tasks/1.tsv" ] && [ "$(head -n 1 "$C/notes/tasks/1.tsv" | cut -f 2-4 | tr "\t" "|")" = "new|dev|t7" ]'
onpty t7 "$RS" task say 1 從父格說
check "task say, the tab only a parent has: t7 (dev)" '[ "$RC" = 0 ] && [ "$(last 1 2-5)" = "reply|dev|t7|從父格說" ]'
onpty t7 env KIT_RS="$RS" "$KIT" task say 1 經過 unix/kit
check "task say through unix/kit (KIT_RS_SH: its parent's parent looked at): t7" '[ "$RC" = 0 ] && [ "$(last 1 2-5)" = "reply|dev|t7|經過 unix/kit" ]'
onpty t7 env KIT_TAB_PARENTS=0 "$RS" task say 1 不找父格
check "task say, KIT_TAB_PARENTS=0: no tab" '[ "$RC" = 0 ] && [ "$(last 1 2-5)" = "reply|||不找父格" ]'
onpty t7 "$RS" pending add 要你同意：沒格問 --id q9
check "pending add, the tab only a parent has: kept with t7" '[ "$RC" = 0 ] && [ -f "$C/notes/pending/q9" ] && grep -q "t7" "$C/notes/pending/q9"'
onpty t7 "$RS" pending done q9
check "pending done, the tab only a parent has: taken out" '[ "$RC" = 0 ] && [ ! -e "$C/notes/pending/q9" ] && printf "%s" "$OUT$ERR" | grep -q "拿掉了：q9"'

# ---------- none found (ssh, cron, CI): no tab ----------
notab "$RS" task say 1 沒有格
check "task say, no tab anywhere: done, written with no tab" '[ "$RC" = 0 ] && [ "$(last 1 2-5)" = "reply|||沒有格" ]'
notab "$RS" task new 遠端開的 --channel ops
check "task new, no tab anywhere: done" '[ "$RC" = 0 ] && [ -s "$C/notes/tasks/2.tsv" ]'
notab "$RS" task stopcheck --json
check "task stopcheck --json, no tab anywhere: done (JSON)" '[ "$RC" = 0 ] && printf "%s" "$OUT" | grep -q "^{"'
notab "$RS" pending add 看一下 --id q8 --fyi
check "pending add, no tab anywhere: kept" '[ "$RC" = 0 ] && [ -f "$C/notes/pending/q8" ]'
notab "$RS" pending done q8
check "pending done, no tab anywhere: taken out" '[ "$RC" = 0 ] && [ ! -e "$C/notes/pending/q8" ]'
notab "$RS" event ci abc1234 pass
check "event, no tab anywhere: done" '[ "$RC" = 0 ]'
check "kit-rs said 3 to none of them" '[ ! -s "$KIT_RS_LOG" ]'

# ---------- the questions on another machine (tasks=): kit-rs forwards pending add, done itself (pend_far) ----------
printf 'machine=rsm\ntasks=far\n' > "$C/office.conf"; : > "$HCLOG"; mkdir -p "$T/w"
cd "$T/w"; notab "$RS" pending add 遠端問 --id qf --pid 1 --in t3 --page rel.html --page https://x.example/p --choice 好; cd "$T"
FW=$(cat "$HCLOG")
check "pending add, tasks=far: sent there (--pid out, --in rsm/t3, a page here as rsm:<path>), its words printed" '[ "$RC" = 0 ] && [ "$OUT" = "那台做好了" ] && [ ! -e "$C/notes/pending/qf" ] &&
    case $FW in "exec --on far "*"-- kit pending add 遠端問 --id qf --in rsm/t3 --page rsm:$T/w/rel.html --page https://x.example/p --choice 好") true;; *) false;; esac'
: > "$HCLOG"; notab "$RS" pending done qf
check "pending done, tasks=far, not kept here: sent there" '[ "$RC" = 0 ] && [ "$OUT" = "那台做好了" ] && case $(cat "$HCLOG") in "exec --on far "*"-- kit pending done qf") true;; *) false;; esac'
: > "$HCLOG"; mkdir -p "$C/notes/pending"; printf 'x\n' > "$C/notes/pending/qh"; notab "$RS" pending done qh
check "pending done, tasks=far, one kept here: done here" '[ "$RC" = 0 ] && [ ! -e "$C/notes/pending/qh" ] && ! grep -q -- "-- kit pending done" "$HCLOG"'
: > "$HCLOG"; notab "$RS" pending done ../x
check "pending done, tasks=far, a name it would not read: its usage here, nothing sent" '[ "$RC" = 1 ] && [ ! -s "$HCLOG" ]'
: > "$HCLOG"; notab "$RS" pending add 少值 --id
check "pending add, tasks=far, --id with no value: its usage here, nothing sent" '[ "$RC" = 1 ] && [ ! -s "$HCLOG" ]'
for sub in notify "answer qn 好" undo; do : > "$HCLOG"; notab "$RS" pending $sub qn
    check "pending $sub, tasks=far: sent there" '[ "$RC" = 0 ] && [ "$OUT" = "那台做好了" ] && case $(cat "$HCLOG") in "exec --on far "*"-- kit pending $sub qn") true;; *) false;; esac'; done
: > "$HCLOG"; notab env KIT_ANSWER_FROM=phone "$RS" pending answer qn 好 --json
check "pending answer, tasks=far, KIT_ANSWER_FROM: --from first, --json: its JSON printed" '[ "$RC" = 0 ] && [ "$OUT" = "那台做好了" ] && case $(cat "$HCLOG") in "exec --on far "*"-- kit pending answer --from phone qn 好 --json") true;; *) false;; esac'
: > "$HCLOG"; notab "$RS" pending sign-message qn 好
check "pending sign-message, tasks=far: the message there, as it is (no new line added)" '[ "$RC" = 0 ] && [ "$(od -An -c "$O.out" | tr -d " \n")" = "$(printf 要簽的字 | od -An -c | tr -d " \n")" ]'
mkdir -p "$C/notes/pending/.answered"; printf 'x\n' > "$C/notes/pending/.answered/qu"; : > "$HCLOG"; notab "$RS" pending undo qu
check "pending undo, tasks=far, answered here: done here" '! grep -q -- "-- kit pending undo" "$HCLOG"'

# ---------- kit note with the cards on another machine: the card's note there, the page from there ----------
AP="$HOME/.config/herdr-app/mods/agent-page"; mkdir -p "$AP"; printf 'task\t5\n' >> "$C/tabs/t7/tab.tsv"
env KIT_TAB=t7 sleep 60 & SP=$!
: > "$HCLOG"; notab "$RS" note --pid "$SP" 做到一半
NOTE_FW=$(cat "$HCLOG")
check "note, tasks=far: written here, the tab's card (#5) gets it there" '[ "$RC" = 0 ] && printf "%s" "$OUT$ERR" | grep -q "進度記下了" && grep -q "做到一半" "$C/notes/$SP" &&
    printf "%s\n" "$NOTE_FW" | grep -q -- "-- kit task say 5 --kind note -- 做到一半\$"'
PJ="$AP/pages/t7/status.json"; i=0; while [ $i -lt 50 ] && ! grep -q "別台的題" "$PJ" 2>/dev/null; do sleep 0.1; i=$((i + 1)); done
check "note, tasks=far: the page made in the background, waiting and doing from there" 'grep -qF "\"waiting\": [{\"text\": \"別台的題\", \"cmd\": \"kit pending answer qa …\"}]" "$PJ" &&
    grep -qF "\"doing\": [{\"text\": \"做到一半\", \"project\": \"#ops\"}, {\"text\": \"#5 行動 1：做一半\", \"project\": \"#ops\"}]" "$PJ"'
rm -f "$PJ"; notab "$RS" note --pid "$SP" --page --json
check "note --page --json, tasks=far: written now" '[ "$RC" = 0 ] && [ "$OUT" = "{\"file\": \"$PJ\"}" ] && grep -qF "別台的題" "$PJ"'
: > "$HCLOG"; notab "$RS" note --pid "$SP" --task 007 換一張卡
check "note --task, tasks=far: not looked for here, sent there" '[ "$RC" = 0 ] && grep -q -- "-- kit task say 7 --kind note -- 換一張卡\$" "$HCLOG"'
kill "$SP" 2>/dev/null
check "kit-rs said 3 to none of them (tasks=)" '[ ! -s "$KIT_RS_LOG" ]'

# ---------- kit list WORD: its usage, said by kit-rs ----------
notab "$RS" list bogus
check "list bogus: kit-rs says the usage, exit 1" '[ "$RC" = 1 ] && [ "$ERR" = "kit: 用法：kit list [--json [--dir 資料夾] [--pid 程式編號]]" ] && [ -z "$OUT" ]'
finish
