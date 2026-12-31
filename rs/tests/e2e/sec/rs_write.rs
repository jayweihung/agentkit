//! kit-rs's writes (tests/sh/rs-write.sh; #291): kit task, kit pending, kit event, kit channel reply, kit office patrol by kit-rs leave
//! the very bytes bash left. One run of steps, each at a fixed time (KIT_RS_NOW) in one of three time zones, a fake hc that logs
//! what it is asked; after each: the sha256 of its stdout, stderr, exit code, the hc log and the whole state folder against
//! tests/sh/rs-write-gold.txt (from when bash and kit-rs were checked the same, byte for byte; #377: 25 steps anew, their words and hc asks changed on purpose; #1150: 30, fewer hc unqueue; rs-write-gold-305.txt: the steps whose
//! hc log changed on purpose). Some steps again on hcs with and without the tiers (#305); then what only kit-rs does (#335, #341,
//! #348, #351), its own checks. Linux and macOS (bash's gold).
use crate::ctx::{json, json_keys, Ctx};
use std::path::{Path, PathBuf};
#[path = "../rs_gold.rs"]
mod g;
#[path = "../rsrun.rs"]
mod rsrun;
use rsrun::*;

// ---------- the fake hcs: F's logs every call (HCLOG), answers what the steps ask; FT with the tiers and label, FU whose help names
// them but whose send does not take them, FN an old one without them (#305) ----------
const HC: &str = r##"#!/bin/sh
printf '%s\n' "$*" >> "$HCLOG"
case "$*" in *--help) echo "usage: --ttl --queue --digest --now"; exit 0;; esac
case "$1 $2" in
    "machine ls") echo '{"machines": [{"name": "off", "state": "disconnected"}, {"name": "home", "state": "connected"}]}'; exit 0;;
    "get t9") echo '{"foreground": {"name": "bash"}}'; exit 0;;
    "ls --json") echo '{"terminals": [{"address": "t9", "agent": "claude", "state": "live", "status": "blocked", "turn": 0, "where": "w", "cwd": "/x"}, {"address": "home/t5", "agent": "claude", "state": "live", "status": "error", "turn": 3}]}'; exit 0;;
    "get home/t5") printf '%s\n' '{"foreground": {"name": "claude"}, "cwd": "C:\\Users\\x", "msg": "You have hit your limit · resets 3am"}'; exit 0;;
    "get lead1") echo '{"foreground": {"name": "claude"}, "status": "idle", "status_ms": 1796700000000}'; exit 0;;
    "get t7"|"get t8"|"get home/t77") echo '{"foreground": {"name": "claude"}}'; exit 0;;
    get*) exit 3;;
    "put "*) echo '{"ok": true, "path": "/remote/inbox/page.html"}'; exit 0;;
    "send "*) echo '{"queued":true}'; exit 0;;
    "doc set") cat >> "$HCLOG"; echo >> "$HCLOG"; exit 0;;
    "exec "*) echo 'hc: not connected' >&2; exit 5;;
esac
exit 0
"##;
const USAGE: &str = r#"echo "usage: --ttl --queue --digest --now""#;
const HC_U: &str = r#"case "$*" in "send --json --digest "*|"send --json --now "*|"send --now "*) echo "error: unexpected argument '--x' found" >&2; exit 2;; esac"#;
// (#348) an hc whose ls, read and get answer from files in $HS (fail: home/t2's machine not reached)
const HC_L: &str = r##"#!/bin/sh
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
"##;
// (#351) an hc whose ls has hc attach rows
const HC_A: &str = r##"#!/bin/sh
case "$1 $2" in
    "ls --json") echo '{"terminals": [{"address": "t1", "agent": "claude-code", "state": "live", "status": "blocked", "turn": 2}, {"address": "t6g3", "agent": "attach", "attach": "home/t1p", "state": "live", "status": "blocked", "turn": 3}, {"address": "t3pw", "agent": "claude-code", "attach": "", "state": "live", "status": "done", "turn": 4}, {"address": "t9w", "agent": "claude-code", "state": "live", "status": "blocked", "turn": 0}]}'; exit 0;;
    "get t9w") echo '{"pid": 1, "cwd": "/x", "status": {"state": "blocked"}, "foreground": {"name": "Python", "argv": ["python3", "/h/.local/bin/root-open", "root/t1"]}}'; exit 0;;
    "get t1") echo '{"pid": 1, "cwd": "/x", "status": {"state": "blocked"}}'; exit 0;;
    get*) echo '{"pid": 1, "cwd": "/x"}'; exit 0;;
esac
exit 0
"##;

// kit ARGS one shell below the one KIT_PROC_TOP names, as the old steps' unix/kit in a ( cd ... ) under the section's bash:
// what kit pending add keeps of the processes above it (a pid each, written N) the same. RSX: kit-rs's exit codes logged
// there by that shell (no wrapper process between it and kit-rs: one more above kit)
const CHAIN: &str = r##"#!/bin/sh
KIT_PROC_TOP=$$; export KIT_PROC_TOP
sh -c '"$0" "$@"; s=$?; [ -z "${RSX:-}" ] || [ "$1" = --commit ] || echo "$s $1 $2" >> "$RSX"; exit $s' "$@"
exit $?
"##;

// ---------- the steps: "ENV;ENV|ARGS" (ARGS split at |; NOTAB: no tab; BIG: events.tsv over 5000 lines; HIN=x: the hook's input
// files/hin-x.json; CD=x: run in T/x; CONF=k=v,k=v: office.conf lines from this step on; every ENV also in the environment) ----------
const STEPS: &[&str] = &[
    r#"KIT_TAB=t7|say|1|進度：寫好一半"#,
    r#"KIT_TAB=t7|say|1|看一下|--kind|fyi|--to|qa"#,
    r#"NOTAB|say|1|站長問的，好了嗎"#,
    r#"NOTAB|say|3|沒人接的卡，誰做"#,
    r#"KIT_TAB=t7|say|1|給你|--to|t77"#,
    r#"KIT_TAB=t7|say|1|給你|--to|t78"#,
    r#"KIT_TAB=t7|say|1|x|--kind|bad"#,
    r#"KIT_TAB=t7|say|99|x"#,
    r#"KIT_TAB=t7|say|1|{LONG}"#,
    r#"KIT_TAB=t7|say|1|說明頁 三分頁設計稿 有新版|--page|草圖.html|--json"#,
    r#"KIT_TAB=t7|say|1|截圖|--shot|a.png|--json"#,
    r#"KIT_TAB=t7|say|1|截圖|--shot|b.png"#,
    r#"KIT_TAB=t8|say|1|給過，可以合|--pass|abc1234def0123456789abcdef0123456789abcd"#,
    r#"KIT_TAB=t8|say|1|我回了|--answers|5"#,
    r#"KIT_TAB=t7|say|1|好了，等 home/t5 審"#,
    r#"KIT_TAB=t7|say|1|--to"#,
    r#"KIT_TAB=t7|say|1|hello|--on|othermachine"#,
    r#"KIT_TAB=t7|say|1|事件說的|--kind|notice"#,
    r#"KIT_TAB=t7|say|1|--|-開頭的話"#,
    r#"KIT_TAB=t7|say|1|看看？|--kind|fyi|--to|dev,qa,dev|--json"#,
    r#"KIT_TAB=t7|say|1|x|--answers|1,,2"#,
    r#"KIT_TAB=home/t5;KIT_AGENT=dev5;KIT_TASKS_HERE=1|say|1|從遠端說的，給 home/t5 看 說明頁 三分頁設計稿|--page|草圖.html"#,
    r#"KIT_TAB=t7|say|1|給遠端的頁|--to|home/t5|--page|草圖.html"#,
    r#"KIT_TAB=t7|act|1|新的行動|--json"#,
    r#"KIT_TAB=t7|act|1|接著做|--after|1|--after|2|--agent|qa"#,
    r#"KIT_TAB=t7|act|1|等 ci 的|--wait|ci:deadbee1"#,
    r#"KIT_TAB=t7|act|1|6|--wait|ci:cafe1234"#,
    r#"KIT_TAB=t7|act|1|6|--wait|time:15:30"#,
    r#"KIT_TAB=t7|act|1|6|--wait|ask:t8|--eta|10"#,
    r#"KIT_TAB=t7|act|1|6|--wait|pr:12|--eta|abc"#,
    r#"KIT_TAB=t7|act|1|6|--wait|bogus"#,
    r#"KIT_TAB=t7|act|1|6|--wait|ask:nosuchname"#,
    r#"KIT_TAB=t7|act|1|6|--wait|ask:t77"#,
    r#"KIT_TAB=t7|act|1|等第五張|--wait|act:5#1"#,
    r#"KIT_TAB=t7|act|1|6|--wait|act:#2|--eta|30"#,
    r#"KIT_TAB=t7|act|1|x|--wait|act:9#1"#,
    r#"KIT_TAB=t7|act|1|x|--wait|act:1#99"#,
    r#"KIT_TAB=t7|act|1|x|--wait|act:abc"#,
    r#"KIT_TAB=t7|act|1|x|--wait|act:0#1"#,
    r#"KIT_TAB=t7|act|1|x|--wait|act:1#"#,
    r#"KIT_TAB=t7|act|1|審檔|--wait|review:審.html"#,
    r#"KIT_TAB=t7|act|1|審檔 2|--wait|review:nope.html"#,
    r#"KIT_TAB=t8|say|7|{H16} 給過"#,
    r#"KIT_TAB=t8|say|7|給過|--pass|{H64}"#,
    r#"KIT_TAB=t7|act|1|1|done|--proof|測過 deadbee1：CI 綠"#,
    r#"KIT_TAB=t7|act|1|晚到的|--wait|act:1#1"#,
    r#"KIT_TAB=t8|act|1|4|done|--proof|看過了 /nonexistent/file.png"#,
    r#"KIT_TAB=t7|act|1|5|drop|--why|跟 #3 重複，那邊做了"#,
    r#"KIT_TAB=t7|act|1|3|drop|--why|不做了"#,
    r#"KIT_TAB=t7|act|1|2|--agent|t9"#,
    r#"KIT_TAB=t7|act|1|2|--agent|qa|--json"#,
    r#"KIT_TAB=t7|act|2|做完的卡又加"#,
    r#"KIT_TAB=t7|act|1|上線！"#,
    r#"KIT_TAB=t7|act|1|7"#,
    r#"KIT_TAB=t7|act|1|2|3|x"#,
    r#"KIT_TAB=t8|act|3|1|done|--proof|#12 測過"#,
    r#"KIT_TAB=t7|act|4|給 qa 的|--agent|qa"#,
    r#"KIT_TAB=t7|act|1|等自己|--after|99"#,
    r#"KIT_TAB=t7|act|1|x|--eta|5"#,
    r#"KIT_TAB=t7|act|1|x|--proof|y"#,
    r#"KIT_TAB=t7|act|1|2|done"#,
    r#"KIT_TAB=t7|act|1|2|done|--proof|x cafe1234|--shot|c.jpg|--json"#,
    r#"KIT_TAB=t7|act|1|99|done|--proof|x|--json"#,
    r#"KIT_TAB=t7|act|1|1|done|--proof|again abc1234"#,
    r#"KIT_TAB=t7|act|1|明天的事|--wait|time:明天 09:00"#,
    r#"KIT_TAB=t7|act|1|審查 wait|--wait|review:abc1234def0123456789abcdef0123456789abcd"#,
    r#"KIT_TAB=t7|act|1|日期|--wait|time:2026-12-31 23:59"#,
    r#"KIT_TAB=t7|act|1|壞日期|--wait|time:2026-02-30 10:00"#,
    r#"KIT_TAB=t7|act|5|1|done|--proof|做完 /etc/hosts"#,
    r#"KIT_TAB=t7|act|1|等收掉的|--wait|act:#5"#,
    r#"KIT_TAB=home/t5;KIT_AGENT=dev5;KIT_TASKS_HERE=1|act|6|2|done|--proof|x"#,
    r#"KIT_TAB=home/t5;KIT_AGENT=dev5;KIT_TASKS_HERE=1|act|6|1|done|--proof|做了 rsm:/x/y.log"#,
    r#"KIT_TAB=t7|act|1|再一件，請 qa 看|--wait|on:build-1"#,
    r#"KIT_TAB=t7|act|1|12|--wait|ci:deadbee1"#,
    r#"KIT_TAB=t8|say|1|還要改|--fail|abc1234def0123456789abcdef0123456789abcd"#,
    r#"KIT_TAB=t7|act|1|一件--|--|--x"#,
    r#"NOTAB|act|1|沒有格的人加的"#,
    r#"KIT_TAB=t7|act|8|1|drop|--why|需求取消，那邊已經做好了"#,
    r#"KIT_TAB=t7|show|8|--json"#,
    r#"KIT_TAB=t7|list|--json"#,
    r#"KIT_TAB=t7|act|8|新做法"#,
    r#"KIT_TAB=t7|act|8|3|--after|4|--json"#,
    r#"KIT_TAB=t7|act|8|3|--after|3"#,
    r#"KIT_TAB=t7|act|8|3|--after|9"#,
    r#"KIT_TAB=t7|act|8|1|--after|4"#,
    r#"KIT_TAB=t7|act|8|2|--after|4|--agent|qa"#,
    r#"KIT_TAB=t7|act|8|4|done|--proof|做好了 #12"#,
    r#"KIT_TAB=t7|show|8|--json"#,
    r#"KIT_TAB=t7|act|1|給站長|--agent|jay"#,
    r#"KIT_TAB=t7|act|1|2|--agent|rsm/jay"#,
    r#"KIT_TAB=t7|act|1|2|--agent|home/jay|--json"#,
    r#"KIT_TAB=t7|act|1|給站長|--agent|站長"#,
    r#"KIT_TAB=t7|act|1|給錯的|--agent|off/t8"#,
    r#"KIT_TAB=t7|act|1|給遠端|--agent|home/t9x"#,
    r#"KIT_TAB=t7|say|1|給錯格|--to|off/t8"#,
    r#"KIT_TAB=t7|new|新的卡|--channel|herdr|--json"#,
    r#"KIT_TAB=t7|new|給 qa 的卡|--to|qa"#,
    r#"KIT_TAB=t7|new|私人的|--private"#,
    r#"NOTAB|new|站長開的|--by-owner|--channel|herdr"#,
    r#"KIT_TAB=t7|new|x|--channel|Bad"#,
    r#"KIT_TAB=t7|new|x|--from-msg|3|--channel|herdr"#,
    r#"KIT_TAB=t7|new|x|--to|qa|--to|dev"#,
    r#"KIT_TAB=t7|new|{LONG}"#,
    r#"KIT_TAB=t8|take|1"#,
    r#"KIT_TAB=t8|take|4"#,
    r#"KIT_TAB=t8|take|1|--off"#,
    r#"NOTAB|take|1"#,
    r#"KIT_TAB=t7|take|1|2"#,
    r#"KIT_TAB=t9|take|7"#,
    r#"KIT_TAB=t7|set|1|state|review"#,
    r#"KIT_TAB=t7|set|1|state|bogus"#,
    r#"KIT_TAB=t7|set|1|goal|做到 X，而且 Y"#,
    r#"KIT_TAB=t7|set|1|channel|ops"#,
    r#"KIT_TAB=t7|set|1|title|新標題"#,
    r#"KIT_TAB=t7|set|1|sent|abc1234"#,
    r#"KIT_TAB=t7|set|1|frob|x"#,
    r#"KIT_TAB=t7|done|1|下次早點|--proof|x"#,
    r#"KIT_TAB=t7|done|6|下次早點|--proof|測過 deadbee1|--all"#,
    r#"KIT_TAB=t7|done|1|下次早點|--proof|測過 deadbee1：CI 綠 #12|--all"#,
    r#"KIT_TAB=t7|done|1|x|--json"#,
    r#"KIT_TAB=t7|done|3|y"#,
    r#"KIT_TAB=t7|done|99|y|--proof|x"#,
    r#"KIT_TAB=t8|act|9|4|done|--proof|自己的不算回 #152"#,
    r#"KIT_TAB=t8|say|9|還在看"#,
    r#"KIT_TAB=t8|say|9|給 t9 的|--to|home/t9"#,
    r#"KIT_TAB=t8|say|9|給 dev 的|--to|dev,qa"#,
    r#"KIT_TAB=t7|act|9|1|--wait|ask:t8"#,
    r#"KIT_TAB=t7|act|9|1|--wait|ask:t8"#,
    r#"KIT_TAB=t7|act|9|1|--wait|ask:t8|--json"#,
    r#"KIT_TAB=t7|act|10|1|done|--proof|站長答 accept-251：通過"#,
    r#"KIT_TAB=t7|act|10|2|done|--proof|看了 run 48309121273 全綠"#,
    r#"KIT_TAB=t7|act|10|3|done|--proof|寫在 rsm:notes/x.md"#,
    r#"KIT_TAB=t7|act|10|4|done|--proof|kit 0.32.43 出版了"#,
    r#"KIT_TAB=t7|act|10|5|done|--proof|寫在說明頁 1210-1200-三分頁設計稿.html，請看"#,
    r#"KIT_TAB=t7|act|10|6|done|--proof|截了圖看過|--shot|a.png"#,
    r#"KIT_TAB=t7|act|10|7|done|--proof|kit 0.32.43 好了，答 accept-999"#,
    r#"KIT_TAB=t7|act|10|8|done|--proof|做好了，沒問題"#,
    r#"KIT_TAB=t7|pending|done|nosuch"#,
    r#"KIT_TAB=t7|pending|done|.x"#,
    r#"KIT_TAB=t7|pending|done|q1|q2"#,
    r#"KIT_TAB=t7|pending|done|q1"#,
    r#"NOTAB|pending|done|q1"#,
    r#"KIT_TAB=t7|stopcheck"#,
    r#"KIT_TAB=t7|stopcheck|--json"#,
    r#"KIT_TAB=t8|stopcheck"#,
    r#"KIT_TAB=t9|stopcheck|--json"#,
    r#"NOTAB|stopcheck|--json"#,
    r#"KIT_TAB=t7|stopcheck|x"#,
    r#"KIT_TAB=t7;HIN=a|stopcheck|--hook"#,
    r#"KIT_TAB=t7;HIN=a|stopcheck|--hook"#,
    r#"KIT_TAB=t7;HIN=b|stopcheck|--hook"#,
    r#"KIT_TAB=t7;HIN=c|stopcheck|--hook"#,
    r#"KIT_TAB=t8;HIN=c|stopcheck|--hook"#,
    r#"KIT_TAB=t8;HIN=c|stopcheck|--hook"#,
    r#"KIT_TAB=t9;HIN=a|stopcheck|--hook"#,
    r#"KIT_TAB=t6;HIN=a|stopcheck|--hook"#,
    r#"KIT_TAB=t6;HIN=b;CD=repo|stopcheck|--hook"#,
    r#"KIT_TAB=t6;HIN=a;CD=repo|stopcheck|--hook"#,
    r#"KIT_TAB=t6;HIN=c;CD=repo|stopcheck|--hook"#,
    r#"HIN=a|stopcheck|--hook"#,
    r#"KIT_TAB=t7|new|分工的新卡|--channel|herdr"#,
    r#"KIT_TAB=t7;HIN=a|stopcheck|--hook"#,
    r#"KIT_TAB=t8;HIN=a|stopcheck|--hook|--json"#,
    r#"KIT_TAB=t7|act|1|等 pa1|--wait|ask:pa1"#,
    r#"KIT_TAB=t7|pending|add|要你同意：合併 #1|--id|pa1|--task|1|--choice|好|--choice|不要"#,
    r#"KIT_TAB=t7|pending|add|要你同意：再問一次|--id|pa2|--task|1|--choice|可以"#,
    r#"KIT_TAB=t7|pending|add|要你按：確認|--id|pa3|--choice|好了"#,
    r#"HC_TERMINAL_ID=t8|pending|add|要你決定 X|--id|pa4|--choice|可以"#,
    r#"HC_TERMINAL_ID=t9|pending|add|要你決定 Y|--id|pa5|--choice|可以"#,
    r#"HC_TERMINAL_ID=t9|pending|add|整台的事|--id|pa6|--no-task|機器的事|--task|1|--choice|可以"#,
    r#"HC_TERMINAL_ID=t6|pending|add|整台的事|--id|pa6|--no-task|  機器	的事 |--choice|可以"#,
    r#"KIT_TAB=t7|pending|add|要你做：開設定|--id|pa7|--task|1"#,
    r#"KIT_TAB=t7|pending|add|要你做：開設定|--id|pa7|--task|1|--step|打開|--open|https://e.com/x|--step|按|--step|再按"#,
    r#"KIT_TAB=t7|pending|add|要你做：開設定|--id|pa7|--task|1|--step|貼上|--copy|printf 'a\tb\n'"#,
    r#"KIT_TAB=t7|pending|add|要你做：開設定|--id|pa7|--task|1|--step|打開|--open|https://e.com/x|--note|開了就好|--check|true|--check-what|看設定"#,
    r#"KIT_TAB=t7|pending|add|要你按說明頁的鈕|--id|pa8|--task|1|--page|草圖.html|--choice|做好了"#,
    r#"KIT_TAB=t7|pending|add|要你按說明頁的鈕|--id|pa8|--task|1|--page|草圖.html|--by-hand|只能他"#,
    r#"KIT_TAB=t7|pending|add|寫正式資料庫|--id|dbw-2|--task|1|--choice|可以"#,
    r#"KIT_TAB=t7|pending|add|驗收：大卡，回「可以」就合|--id|pa9|--task|8|--default|可以|--after|90m|--then|合併|--how|身分：t7；在哪：這台；跑了：kit task show|--no-shot|只改後端"#,
    r#"KIT_TAB=t7|pending|add|驗收：大卡|--id|pa9b|--task|8|--default|通過|--choice|通過|--after|0m|--how|身分：t7；在哪：這台；跑了：kit task show|--no-shot|只改後端"#,
    r#"KIT_TAB=t7|pending|add|改問：取代「pa1」 這題|--id|pa10|--task|1|--choice|好"#,
    r#"KIT_TAB=t7|pending|add|x|--replaces|nosuch|--choice|可以"#,
    r#"KIT_TAB=t7|pending|add|審自己的 PR 可以嗎|--id|pa11|--choice|可以"#,
    r#"KIT_TAB=t7|pending|add|x|--pid|999999999|--choice|可以"#,
    r#"KIT_TAB=t7|pending|add|x|--pid|12|--keep|--choice|可以"#,
    r#"KIT_TAB=t7|pending|add|x|--after|5m|--choice|可以"#,
    r#"KIT_TAB=t7|pending|add|x|--sign|--fyi"#,
    r#"KIT_TAB=t7|pending|add|--id|pa0"#,
    r#"KIT_TAB=t7|pending|add|要你看一下|--id|pa12|--fyi|--task|1|--say|kit x|--in|t8"#,
    r#"KIT_TAB=t7|pending|add|要你看一下|--id|pa14|--task|1|--say|kit x|--in|bad/x/y|--choice|可以"#,
    r#"KIT_TAB=home/t5;KIT_AGENT=dev5;KIT_TASKS_HERE=1|pending|add|要你同意：遠端的|--id|pa13|--task|1|--choice|可以"#,
    r#"KIT_TAB=t7|pending"#,
    r#"KIT_TAB=t7|pending|list"#,
    r#"KIT_TAB=t7|pending|--json"#,
    r#"KIT_TAB=t7|pending|notify|pa9"#,
    r#"KIT_TAB=t7|pending|notify|pa9|--json"#,
    r#"KIT_TAB=t7|pending|notify|nosuch|--json"#,
    r#"KIT_TAB=t7|pending|notify"#,
    r#"KIT_TAB=t7|pending|answer"#,
    r#"KIT_TAB=t7|pending|answer|nosuch|好|--json"#,
    r#"KIT_TAB=t7|pending|answer|pa10|好|--at|5"#,
    r#"KIT_TAB=t7|pending|answer|pa10|好|--from|bogus|--json"#,
    r#"KIT_TAB=t7|pending|answer|pa10|   "#,
    r#"KIT_TAB=t7|pending|answer|pa10|{LONG}"#,
    r#"KIT_TAB=t7|pending|sign-message|pa10|好|--at|1765000000|--host|mac1"#,
    r#"KIT_TAB=t7|pending|sign-message|acc1|通 過|--json"#,
    r#"KIT_TAB=t7|pending|answer|pa10|好|--sig|abc="#,
    r#"KIT_TAB=t8|pending|answer|pa10|好|--from|desktop|--json"#,
    r#"KIT_TAB=t7|pending|undo|pa10|--json"#,
    r#"KIT_TAB=t7|pending|undo|nosuch"#,
    r#"KIT_TAB=t7|pending|undo|u1|--from|phone|--json"#,
    r#"KIT_TAB=t7|pending|undo|u1"#,
    r#"HC_TERMINAL_ID=t9|pending|answer|u1|--|-x 好"#,
    r#"KIT_TAB=t7|pending|answer|pa7|做好了"#,
    r#"KIT_TAB=t7|pending|add|要你做：再開|--id|pc1|--task|9|--step|打開|--open|https://e.com/y|--check|echo 還沒	好; exit 3"#,
    r#"KIT_TAB=t7|pending|answer|pc1|做好了|--json"#,
    r#"KIT_TAB=t7;KIT_ANSWER_FROM=auto|pending|answer|pa9|可以"#,
    r#"NOTAB|pending|answer|acc2|通過"#,
    r#"NOTAB|pending|answer|acc1|通過|--from|phone"#,
    r#"KIT_TAB=t7;KIT_TASKS_HERE=1|pending|answer|pa6|好|--from|desktop"#,
    r#"KIT_TAB=t7;HIN=a|stopcheck|--hook"#,
    r#"NOTAB|pending"#,
    r#"NOTAB|event|ci|feed1234|running"#,
    r#"NOTAB|event|ci|FEED1234AA|ok|--note|全綠 Task: 11"#,
    r#"NOTAB|event|ci|feed1234|ok|--json"#,
    r#"KIT_TAB=t9|event|on|ev-1|done"#,
    r#"NOTAB|event|on|ev-2|done"#,
    r#"KIT_TAB=t7;KIT_EVENT_CARD=11;KIT_EVENT_ACTS=9|event|on|build-9|done"#,
    r#"NOTAB|event|on|ev-2|done"#,
    r#"NOTAB|event|ci|dada1111|merged|--into|dada2222|--json"#,
    r#"NOTAB|event|ci|dada2222|ok"#,
    r#"NOTAB|event|pr|31|deployed|--note|上線了"#,
    r#"NOTAB|event|ci|beefcafe|fail|--pr|41"#,
    r#"NOTAB|event|pr|51|blocked"#,
    r#"KIT_TAB=t8|event|review|5eed5eed|ok|--note|看過了"#,
    r#"KIT_TAB=t7;KIT_EVENT_FROM=desktop|event|ask|q9|answered|--note|好"#,
    r#"NOTAB|event|review|abc1234|ok|--task|11"#,
    r#"NOTAB|event|pr|12|stale|--task|11|--note|請 t9 和 home/t5 看 PR"#,
    r#"NOTAB|event|pr|12|stale|--task|11|--note|請 t9 和 home/t5 看 PR"#,
    r#"NOTAB|event|ci|0badc0de|fail|--channel|ops|--note|紅了|--pr|61"#,
    r#"NOTAB|event|pr|61|merged"#,
    r#"NOTAB|event|ci|0badc0de|ok"#,
    r#"NOTAB|event|deploy|77|deployed|--channel|ops"#,
    r#"CD=repo2|event|ci|{SA}|ok|--covers|{SB}"#,
    r#"NOTAB|event|act|11#1|done"#,
    r#"KIT_TAB=t7;KIT_EVENT_PROG=1|event|ask|t8|answered"#,
    r#"NOTAB|event|ci|feed1234|ok|--covers|dada2222,beefcafe|--action|1"#,
    r#"NOTAB|event|ci|abcdef12|ok|--task|99"#,
    r#"NOTAB|event|act|#1|done"#,
    r#"NOTAB|event|ci|xyz|ok"#,
    r#"NOTAB|event|bogus|1|ok"#,
    r#"NOTAB|event|ci|abcdef12|OK"#,
    r#"NOTAB|event|ci|abcdef12|ok|--pr|05"#,
    r#"NOTAB|event|pr|3|merged|--covers|abcdef12"#,
    r#"NOTAB|event|ci|abcdef12|ok|--action|x|--json"#,
    r#"NOTAB|event|ci|abcdef12|ok|--note|   "#,
    r#"NOTAB|event|ci|abcdef12|ok|extra"#,
    r#"NOTAB|event|ci|abcdef12|merged|--into|ABCDEF12"#,
    r#"KIT_TAB=t7;HIN=s0|sendcheck|--hook"#,
    r#"KIT_TAB=t7;HIN=s1|sendcheck|--hook"#,
    r#"KIT_TAB=t4;HIN=s1|sendcheck|--hook"#,
    r#"KIT_TAB=t4;HIN=s1|sendcheck|--deny"#,
    r#"KIT_TAB=t3;HIN=s1|sendcheck|--hook"#,
    r#"KIT_TAB=t5;HIN=s1|sendcheck|--hook"#,
    r#"HIN=s1|sendcheck|--hook"#,
    r#"KIT_TAB=t7|say|1|再看一下|--kind|fyi|--to|qa"#,
    r#"KIT_TAB=t7;HIN=s2|sendcheck|--hook"#,
    r#"KIT_TAB=t8;HIN=s2|sendcheck|--hook"#,
    r#"KIT_TAB=t7;HIN=s3|sendcheck|--hook"#,
    r#"KIT_TAB=t7;KIT_UNAME=Darwin;KIT_NCPU=10;HIN=s4|sendcheck|--hook"#,
    r#"KIT_TAB=t7;KIT_UNAME=Linux;HIN=s4|sendcheck|--hook"#,
    r#"KIT_TAB=t7;HIN=s5|sendcheck|--deny"#,
    r#"KIT_TAB=t7;HIN=s6|sendcheck|--hook"#,
    r#"KIT_TAB=t7;HIN=s7|sendcheck|--hook"#,
    r#"KIT_TAB=t7|sendcheck|--bogus"#,
    r#"KIT_TAB=t7|check-commit|c1"#,
    r#"KIT_TAB=t7;CD=repo|check-commit|{T}/files/c2"#,
    r#"KIT_TAB=t7|check-commit|c2"#,
    r#"KIT_TAB=t7|check-commit|c3"#,
    r#"KIT_TAB=t7|check-commit|c4"#,
    r#"KIT_TAB=t7|check-commit|c5"#,
    r#"KIT_TAB=t7|check-commit|c6"#,
    r#"KIT_TAB=t7|check-commit|c7"#,
    r#"KIT_TAB=t7|check-commit|c8"#,
    r#"KIT_TAB=t7|check-commit|c9"#,
    r#"KIT_TAB=t7|check-commit|c10"#,
    r#"KIT_TAB=t7|check-commit"#,
    r#"KIT_TAB=t7|check-commit|nofile"#,
    r#"KIT_TAB=t7;KIT_CI=1|check-commit|c2"#,
    r#"KIT_TAB=t7|pending|add|要你決定：預設的題|--id|dq1|--choice|好|--choice|不要|--default|好|--after|1m|--task|5"#,
    r#"KIT_TAB=t7|pending|add|要你做：檢查的題|--id|ck1|--step|按一下|--check|true|--check-what|檔案在了|--task|5"#,
    r#"KIT_TAB=t8|act|5|等到時間|--wait|time:{B2000}"#,
    r#"KIT_TAB=t7|act|5|給 lead1 的事|--agent|lead1"#,
    r#"KIT_TAB=t7|say|5|再跑一次整套測試看看"#,
    r#"KIT_TAB=t8|say|5|再跑一次整套測試看看"#,
    r#"KIT_TAB=t7|say|5|再跑一次整套測試看看"#,
    r#"CONF=reviewer=gone1,reviewer.backup=qa|office|patrol"#,
    r#"KIT_HELD_IDLE=60;KIT_PEND_CHECK_SEC=0|office|patrol|--nudge"#,
    r#"KIT_RCA_MIN=2;KIT_RCA_AGE=3600;KIT_REVIEW_STUCK=1|office|patrol|--json|--nudge|--idle|1"#,
    r#"KIT_TAB=t7|office|patrol|--nudge"#,
    r#"KIT_TAB=t7;KIT_RCA_MIN=1;KIT_RCA_AGE=3600;KIT_TAKE_AGE=60;KIT_STUCK_MIN=1|office|patrol|--nudge|--idle|1"#,
    r#"BIG|event|on|big-1|done"#,
    r#"KIT_TAB=t8|channel|reply|ops|1|好的，我來"#,
    r#"KIT_TAB=t7|channel|reply|ops|1|--json|自己回"#,
    r#"KIT_TAB=t9|channel|reply|ops|3|回 qa|--json"#,
    r#"KIT_TAB=t7|channel|reply|ops|2|回站長"#,
    r#"KIT_TAB=t7|channel|reply|ops|99|沒有這則"#,
    r#"KIT_TAB=t7|channel|reply|ops|x|--json|編號錯"#,
    r#"KIT_TAB=t8|channel|reply|ops|02|--|-前面有橫線"#,
];

struct W {
    td: PathBuf,
    ts: String,
    host: String,
    rs: PathBuf,
    base: Env,
    fx: String,
    ft: PathBuf,
    fu: PathBuf,
    fnn: PathBuf,
    kit_sh: String,
    chain: PathBuf,
}

impl W {
    /// the sha256 (12) of B, this run's folder written T, this machine's name H (as the gold was made)
    fn gh(&self, b: &[u8]) -> String {
        let x = sub(b, self.ts.as_bytes(), b"T", never, never);
        sha(&sub(&x, self.host.as_bytes(), b"H", word, word))[..12].to_string()
    }
    /// the state folder's: each file's path (./a/b, in byte order) and gh, gh'd
    fn sd(&self, d: &Path) -> String {
        let mut f = Vec::new();
        walk_files(d, d, &mut f);
        f.retain(|(n, _)| !n.starts_with("./ctx/checks/")); // (kit-rs's own: bash kept none; sec/checks)
        f.sort();
        let mut s = String::new();
        for (n, p) in f {
            s += &format!("{n}\n{}\n", self.gh(&read_b(&p)));
        }
        self.gh(s.as_bytes())
    }
    /// one step on T/sM (its copy at T/wstate while it runs): its out, err, code; the hc log in T/hc.M
    fn runk(&self, m: &str, i: usize, e: &str, a: &[String]) -> Ran {
        let td = &self.td;
        let sm = td.join(format!("s{m}"));
        let (p, hcl) = (td.join("wstate"), td.join(format!("hc.{m}")));
        let ev: Vec<&str> = match e {
            "NOTAB" => Vec::new(),
            "BIG" => {
                // (events.tsv over 5000 lines, the oldest made up: the newest 4000 kept)
                let x = sm.join("notes/tasks/events.tsv");
                let mut s: String = (1..=5001).map(|n| format!("{n}\tci\tf00\tok\t\t\t\n")).collect();
                s += &rd(&x);
                std::fs::write(&x, s).unwrap();
                Vec::new()
            }
            _ => e.split(';').collect(),
        };
        let (mut hi, mut cd) = (None, td.join("files"));
        for x in &ev {
            if let Some(h) = x.strip_prefix("HIN=") {
                hi = Some(td.join(format!("files/hin-{h}.json")));
            } else if let Some(c) = x.strip_prefix("CD=") {
                cd = td.join(c);
            }
        }
        let mut args: Vec<&str> = a.iter().map(String::as_str).collect();
        if !matches!(args[0], "pending" | "event" | "channel" | "office") {
            args.insert(0, "task");
        }
        g::rm_rf(&p);
        g::cp_r(&sm, &p);
        std::fs::write(&hcl, "").unwrap();
        for x in &ev {
            if let Some(c) = x.strip_prefix("CONF=") {
                append(&p.join("office.conf"), c.replace(',', "\n") + "\n");
            }
        }
        let mut env = self.base.clone();
        env.remove("KIT_TAB");
        env.remove("HC_TERMINAL_ID");
        for x in &ev {
            if let Some((k, v)) = x.split_once('=') {
                env.insert(k.into(), v.into());
            }
        }
        let path = match m {
            "t" => format!("{}:{}", self.ft.display(), self.fx),
            "u" => format!("{}:{}", self.fu.display(), self.fx),
            "n" => format!("{}:{}", self.fnn.display(), self.fx),
            _ => self.fx.clone(),
        };
        let now = (B0 + 1000 + i as i64 * 37).to_string();
        let env = set(
            &env,
            &[
                ("AGENTKIT_CONFIG", &p.display().to_string()),
                ("HCLOG", &hcl.display().to_string()),
                ("KIT_RS_NOW", &now),
                ("TZ", ZS[i % 3]),
                ("PATH", &path),
                // (kit-rs's exit codes logged: the wrapper, as the old section's)
                ("KIT_RS", &self.rs.display().to_string()),
                ("RSX", &if m == "r" { self.td.join("rs-exit").display().to_string() } else { String::new() }),
            ],
        );
        let mut ca = vec![self.kit_sh.as_str()];
        ca.extend_from_slice(&args);
        let r = exec(&self.chain, &ca, &cd, &env, hi.as_deref());
        // (its processes: not the same ones)
        for x in std::fs::read_dir(p.join("notes/pending")).into_iter().flatten().flatten() {
            if x.file_name().to_string_lossy().starts_with('.') || !x.path().is_file() {
                continue;
            }
            let s = read_b(&x.path());
            let mut o = Vec::new();
            let recs: Vec<&[u8]> = if s.is_empty() { Vec::new() } else { s.strip_suffix(b"\n").unwrap_or(&s).split(|&c| c == b'\n').collect() };
            for (n, l) in recs.iter().enumerate() {
                if n == 5 {
                    let mut d = false;
                    for &c in l.iter() {
                        if c.is_ascii_digit() {
                            if !d {
                                o.push(b'N');
                            }
                            d = true;
                        } else {
                            o.push(c);
                            d = false;
                        }
                    }
                } else {
                    o.extend_from_slice(l);
                }
                o.push(b'\n');
            }
            std::fs::write(x.path(), o).unwrap();
        }
        mv(&p, &sm);
        r
    }
}

/// the regular files under D (links and folders not: find -type f), each ./its path and where it is
fn walk_files(top: &Path, d: &Path, o: &mut Vec<(String, PathBuf)>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        match std::fs::symlink_metadata(&p) {
            Ok(m) if m.is_dir() => walk_files(top, &p, o),
            Ok(m) if m.is_file() => o.push((format!("./{}", p.strip_prefix(top).unwrap().display()), p)),
            _ => {}
        }
    }
}

/// grep's lines of the hc log: those not hc get, then hc get's sorted (kit-rs asks several tabs at once: their order its own)
fn hcs(b: &[u8]) -> Vec<u8> {
    if b.is_empty() {
        return Vec::new();
    }
    let b = &put_x(b)[..];
    let l: Vec<&[u8]> = b.strip_suffix(b"\n").unwrap_or(b).split(|&c| c == b'\n').collect();
    let mut g: Vec<&[u8]> = l.iter().copied().filter(|x| x.starts_with(b"get ")).collect();
    g.sort();
    let mut o = Vec::new();
    for x in l.iter().copied().filter(|x| !x.starts_with(b"get ")).chain(g) {
        o.extend_from_slice(x);
        o.push(b'\n');
    }
    o
}

fn all_tsv(d: &Path) -> String {
    let mut f: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "tsv")).collect();
    f.sort();
    f.iter().map(|p| rd(p)).collect()
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("Linux and macOS only (bash's gold, tests/sh/rs-write.sh)");
    }
    if t.mac() {
        return t.skip("Linux's gold (hostname -s, no key pinned in /etc/herdr)");
    }
    selfcheck();
    let td = t.dir();
    let ts = td.display().to_string();
    let base = base(t);
    let kit_sh = unix_kit(t);
    let f = td.join("wfake");
    fake_date(t, &f);
    script(t, &f.join("hc"), HC);
    // the machine's and the account's name, the same wherever this runs (kit-ci.log's user@host; sign-message --json's \nHOST,
    // which gh's word does not write H)
    script(t, &f.join("hostname"), "#!/bin/sh\necho kitbox\n");
    script(t, &f.join("id"), "#!/bin/sh\n[ \"$*\" = -un ] && { echo kituser; exit 0; }\nexec /usr/bin/id \"$@\"\n");
    let rsx_f = td.join("rs-exit");
    script(t, &f.join("kit-rs"), &format!("#!/bin/sh\n\"{}\" \"$@\"; s=$?\n[ \"$1\" = --commit ] || echo \"$s $1 $2\" >> \"{}\"\nexit $s\n", t.kit_rs().display(), rsx_f.display()));
    t.w(&rsx_f, "");
    let fx = format!("{}:{}", f.display(), base["PATH"]);
    let (ft, fu, fnn) = (td.join("wfake-t"), td.join("wfake-u"), td.join("wfake-n"));
    let tiers = HC.replace(USAGE, r#"echo "usage: --ttl --queue --digest --now K=V""#);
    script(t, &ft.join("hc"), &tiers);
    let mut u: Vec<&str> = tiers.lines().collect();
    u.insert(2, HC_U);
    script(t, &fu.join("hc"), &(u.join("\n") + "\n"));
    script(t, &fnn.join("hc"), &HC.replace(USAGE, r#"echo "usage: --ttl --queue""#));
    // kit-rs two processes below the one KIT_PROC_TOP names, as the old steps' unix/kit in a ( cd ... ) under the section's bash: what
    // kit pending add keeps of the processes above it (a pid each, written N) the same
    let chain = td.join("chain");
    script(t, &chain, CHAIN);
    let w = W { chain, td: td.clone(), ts: ts.clone(), host: "kitbox".into(), rs: t.kit_rs(), base: base.clone(), fx: fx.clone(), ft, fu, fnn, kit_sh: kit_sh.clone() };
    let tt = |n: i64| (B0 + n).to_string();
    let files = td.join("files");

    // ---------- the state: cards, tabs, a question, events, pages, files to give ----------
    let s0 = td.join("wstate0");
    let tdd = s0.join("notes/tasks");
    for d in ["notes/tasks", "notes/pending"] {
        std::fs::create_dir_all(s0.join(d)).unwrap();
    }
    std::fs::create_dir_all(&files).unwrap();
    t.w(&s0.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    t.w(&s0.join("tabs/t8/tab.tsv"), "agent\tqa\n");
    t.w(&s0.join("tabs/t9/tab.tsv"), "agent\t\n");
    t.w(&s0.join("tabs/t6/tab.tsv"), "agent\t\nx\ty\n");
    let mut conf = String::from("machine=rsm\nboss=boss\nchannel.herdr.lead=lead1\nchannel.herdr.agents=dev,qa,lead1,qa\nchannel.ops.repos=x,files\n");
    t.w(&s0.join("notes/pending/q1"), lines(&["", "", "", "1796700000", "要你同意：q1", "", "", "dev"]));
    t.w(&s0.join("notes/pending/h1"), lines(&["", "", "", "1796600000", "要你做：去按那個按鈕", "", "t7", "dev"])); // (a day old, no way to do it: kit office patrol's pend_howto)
    // kit office patrol's numbers (#291): the goals file (one over its max: a card), improve_task= (commit under target 2 days: an
    // action; send at target 3 days: 達標), the days before
    t.w(&files.join("goals.json"), r#"{"at": 1796690000, "build_min": 30, "red": 2}"#);
    conf += &format!("goals=rsm:{}\ngoal.build_min=20 dev 建置分鐘\ngoal.red=5 qa 紅燈數\ngoal.bad=x qa 壞的\nimprove_task=1\nimprove_agent=dev\n", files.join("goals.json").display());
    t.w(&s0.join("office.conf"), &conf);
    let mut m: String = [("2099-01-01", "50"), ("2099-01-02", "10"), ("2099-01-03", "95"), ("2099-01-04", "95"), ("2099-01-05", "95")].iter().map(|(d, n)| format!("{d}\tsend\t{n}\t100\t{n}\t\n")).collect();
    m += "2099-01-04\tcommit\t1\t10\t10\tdev×9\n2099-01-05\tcommit\t2\t10\t20\tdev×5,qa×3\n";
    t.w(&s0.join("office-metrics.tsv"), m);
    let card = |rows: &[&[&str]]| rows.iter().map(|r| tl(r)).collect::<String>();
    let t9000 = format!("4|{}", tt(9000));
    t.w(
        &tdd.join("1.tsv"),
        card(&[
            &[&tt(0), "new", "dev", "t7", "大卡", "herdr"],
            &[&tt(1), "take", "dev", "t7", "", ""],
            &[&tt(2), "act", "dev", "t7", "寫程式", "|"],
            &[&tt(3), "act", "dev", "t7", "上線", "1|"],
            &[&tt(4), "act", "dev", "t7", "通知 qa", "1|qa"],
            &[&tt(5), "act", "", "t8", "審查", "|"],
            &[&tt(6), "wait", "", "t8", "review:abc1234def", &t9000],
            &[&tt(7), "act", "dev", "t7", "等 t8 回", "|"],
            &[&tt(8), "wait", "dev", "t7", "ask:t8", "5|"],
            &[&tt(9), "act", "dev", "t7", "等 CI", "|"],
            &[&tt(10), "reply", "", "t8", "我看看", ""],
            &[&tt(11), "ask", "dev", "t7", "要你同意", "q1"],
        ]),
    );
    t.w(&tdd.join("2.tsv"), card(&[&[&tt(20), "new", "dev", "t7", "做完的卡", ""], &[&tt(21), "take", "dev", "t7", "", ""], &[&tt(22), "done", "dev", "t7", "下次早點", "", "測過"]]));
    t.w(&tdd.join("3.tsv"), card(&[&[&tt(30), "new", "", "", "沒人接的卡", "herdr"], &[&tt(31), "act", "", "", "給 t8 的", "|t8"], &[&tt(32), "act", "", "", "審查一下", "|gone1"]]));
    t.w(&tdd.join("4.tsv"), card(&[&[&tt(40), "new", "dev", "t7", "分工的卡", "herdr"], &[&tt(41), "take", "dev", "t7", "", ""], &[&tt(42), "meet", "", "t7", "分工", "qa,lead1"], &[&tt(43), "act", "dev", "t7", "一件", "|"]]));
    t.w(&tdd.join("5.tsv"), card(&[&[&tt(50), "new", "qa", "t8", "qa 接的卡", ""], &[&tt(51), "take", "qa", "t8", "", ""], &[&tt(52), "act", "dev", "t7", "最後一件", "|"]]));
    t.w(&tdd.join("6.tsv"), card(&[&[&tt(60), "new", "dev", "t7", "給遠端的卡", ""], &[&tt(61), "act", "dev", "t7", "給 home/t5", "|home/t5"], &[&tt(62), "act", "dev", "t7", "不是它的", "|"], &[&tt(63), "reply", "", "", "記得要測 Windows", ""]]));
    t.w(
        &tdd.join("8.tsv"),
        card(&[&[&tt(80), "new", "dev", "t7", "改接的卡", "herdr"], &[&tt(81), "take", "dev", "t7", "", ""], &[&tt(82), "act", "dev", "t7", "舊做法", "|"], &[&tt(83), "act", "dev", "t7", "接著一", "1|"], &[&tt(84), "act", "dev", "t7", "接著二", "1|qa"]]),
    );
    t.w(
        &tdd.join("9.tsv"),
        card(&[
            &[&tt(90), "new", "dev", "t7", "問答的卡", "herdr"],
            &[&tt(91), "take", "dev", "t7", "", ""],
            &[&tt(92), "act", "dev", "t7", "問一", "|"],
            &[&tt(93), "wait", "dev", "t7", "ask:t8", "1|"],
            &[&tt(94), "act", "dev", "t7", "問二", "|t9"],
            &[&tt(95), "wait", "dev", "t7", "ask:t8", "2|"],
            &[&tt(96), "act", "dev", "t7", "問三", "|"],
            &[&tt(97), "wait", "", "t9", "ask:t8", "3|"],
            &[&tt(98), "act", "qa", "t8", "它自己的", "|"],
        ]),
    );
    let mut c10 = card(&[&[&tt(100), "new", "dev", "t7", "證據的卡", ""], &[&tt(101), "take", "dev", "t7", "", ""]]);
    for i in 1..=8 {
        c10 += &tl(&[&tt(101 + i), "act", "dev", "t7", &format!("第 {i} 件"), "|"]);
    }
    t.w(&tdd.join("10.tsv"), c10);
    t.w(&s0.join("decisions.log"), format!("{}\taccept-251\t驗收 #10\t通過\tbox\tt7\tdev\t\t\tdesktop\t\n", tt(110)));
    // kit pending answer, undo (#291): a card to accept (its one open action jay's), 驗收 asked on it and on card 10 (actions to move:
    // bash's), an answer to take back (asked on card 5; its time ahead, so not too late)
    t.w(&tdd.join("12.tsv"), card(&[&[&tt(130), "new", "dev", "t7", "驗收的卡", "herdr"], &[&tt(131), "take", "dev", "t7", "", ""], &[&tt(132), "act", "jay", "", "jay 的事", "|"], &[&tt(133), "ask", "dev", "t7", "驗收：驗收的卡", "acc1"]]));
    append(&tdd.join("10.tsv"), tl(&[&tt(134), "ask", "dev", "t7", "驗收：證據", "acc2"]));
    append(&tdd.join("5.tsv"), tl(&[&tt(53), "ask", "qa", "t8", "要你同意：收回測試", "u1"]));
    t.w(&s0.join("notes/pending/acc1"), lines(&["", "", "", &tt(133), "驗收：驗收的卡", "", "t7", "dev", "通過", "要改"]));
    t.w(&s0.join("notes/pending/acc2"), lines(&["", "", "", &tt(134), "驗收：證據", "", "t7", "dev", "通過", "要改"]));
    t.w(&s0.join("notes/pending/.answered/u1"), lines(&[&tt(100000), "好的", "", "", "", &tt(53), "要你同意：收回測試", "", "t8", "qa"]));
    let h64 = sha(b"x");
    t.w(&tdd.join("7.tsv"), card(&[&[&tt(65), "new", "dev", "t7", "審檔的卡", ""], &[&tt(66), "act", "dev", "t7", "等審檔", "|"], &[&tt(67), "wait", "dev", "t7", &format!("review:{h64}"), "1|"]]));
    t.w(&files.join("審.html"), "x");
    t.w(&s0.join("notes/channels/ops.tsv"), card(&[&[&tt(80), "say", "dev", "t7", "問 1", ""], &[&tt(81), "say", "", "", "站長問", ""], &[&tt(82), "say", "qa", "", "qa 問", ""]])); // (kit channel reply)
    // kit event (#291): a card whose actions wait for each kind, a repository whose commits name card 4's actions (Action:)
    let mut c11 = card(&[&[&tt(120), "new", "dev", "t7", "事件的卡", "herdr"], &[&tt(121), "take", "dev", "t7", "", ""]]);
    let waits = [("等 ci", "ci:feed1234", ""), ("等 on", "on:ev-1", ""), ("等 rebase", "ci:dada1111", "qa"), ("等上線", "deploy:31", ""), ("等 PR", "pr:41", ""), ("等卡住的 PR", "pr:51", ""), ("等審", "review:5eed5eed", ""), ("等 q9", "ask:q9", ""), ("等 build", "on:build-9", "")];
    for (k, (x, y, z)) in waits.iter().enumerate() {
        let k = k as i64 + 1;
        c11 += &tl(&[&tt(121 + k * 2), "act", "dev", "t7", x, &format!("|{z}")]);
        c11 += &tl(&[&tt(122 + k * 2), "wait", "dev", "t7", y, &format!("{k}|")]);
    }
    t.w(&tdd.join("11.tsv"), c11);
    let commits = |d: &Path, at: i64, msgs: &[&str]| {
        std::fs::create_dir_all(d).unwrap();
        exec("git", &["init", "-q"], d, &base, None);
        let date = format!("@{at} +0800");
        let e = set(&base, &[("GIT_COMMITTER_DATE", &date), ("GIT_AUTHOR_DATE", &date)]);
        for m in msgs {
            exec("git", &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", m], d, &e, None);
        }
    };
    commits(&td.join("repo2"), B0, &["B\n\nTask: 4\nAction: 2", "A\n\nTask: 4\nAction: 1"]);
    let sa = t.git(&td.join("repo2"), &["rev-parse", "HEAD"]);
    let sb = t.git(&td.join("repo2"), &["rev-parse", "HEAD~1"]);
    t.w(&tdd.join("events.tsv"), format!("{}\tci\tdeadbee1deadbee1\tok\t\t\t\n{}\tci\tcafe1234\tfail\t\t\t\n{}\tci\tbeef5678\trunning\t\t\t\n", tt(70), tt(71), tt(72)));
    t.w(&t.home().join(".config/herdr-app/mods/agent-page/.pages/t7/1210-1200-三分頁設計稿.html"), "<html></html>\n");
    t.w(&files.join("草圖.html"), "<html></html>\n");
    let png: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDRxx";
    t.w(&files.join("a.png"), png);
    t.w(&files.join("b.png"), "not a picture");
    t.w(&files.join("c.jpg"), png);
    let long = "很長的一段話，".repeat(120);
    // the Stop hook's input (HIN=a|b|c): plain, right after a block, with a transcript that asks jay; a repository with commits after
    // the steps' stops (CD=repo): one with no card, one naming this tab, one with a card, one another tab's (stop_commits)
    t.w(&files.join("hin-a.json"), r#"{"session_id":"s","stop_hook_active":false}"#);
    t.w(&files.join("hin-b.json"), r#"{"session_id":"s","stop_hook_active": true}"#);
    t.w(&files.join("hin-c.json"), format!(r#"{{"session_id":"s","transcript_path":"{}","stop_hook_active":false}}"#, files.join("tr.jsonl").display()));
    t.w(&files.join("tr.jsonl"), "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"還在等你決定：要不要合併？\"}]}}\n");
    // kit task sendcheck's input (HIN=s0..s7): not Bash, an hc send with no card named, one naming card 1, one to another machine, a
    // heavy build, a plugin install, #N, hc send only in a heredoc and quotes; tabs t3 (card 7: no channel), t4 (card 3), t5 (none)
    let hk = |tool: &str, cmd: &str, id: &str| {
        t.w(&files.join(format!("hin-{id}.json")), format!(r#"{{"tool_name":"{tool}","tool_input":{{"command":{cmd},"description":"送","timeout":5000,"run_in_background":false}}}}"#));
    };
    hk("Read", r#""x""#, "s0");
    hk("Bash", r#""cd x && hc send --key k t2 \"請修 x\"""#, "s1");
    hk("Bash", r#""hc send qa '[#herdr #1] 再看一下'""#, "s2");
    hk("Bash", r#""hc send home/t5 \"[#herdr #6] 看一下\"""#, "s3");
    hk("Bash", concat!(r#""cd rs && car"#, r#"go build -q""#), "s4");
    hk("Bash", r#""claude plugin install x@y""#, "s5");
    hk("Bash", r##""hc send t2 \"#12 好了\"""##, "s6");
    hk("Bash", r#""cat <<'EOF'\nhc send t2 x\nEOF\necho 'hc send t2 y' # hc send t2 z""#, "s7");
    for (n, c) in [("3", "7"), ("4", "3"), ("5", "")] {
        t.w(&s0.join(format!("tabs/t{n}/tab.tsv")), format!("agent\t\ntask\t{c}\n"));
    }
    // kit task check-commit's messages (c1..c10): Task: 1 with the trailers, none, a merge, no such card, a card done, task: written
    // wrong, Task: in its own paragraph, Action: 1 and 2, Action: 99, Action: x (a Task: after the scissors line not read)
    for (n, c) in [
        ("c1", "fix\n\nTask: 1\nCo-Authored-By: a <b@c>\n"),
        ("c2", "fix\n# Task: 1\n"),
        ("c3", "Merge branch x\n"),
        ("c4", "fix\n\nTask: 999\n"),
        ("c5", "fix\n\nTask: 2\n"),
        ("c6", "fix\n\ntask: 1\n"),
        ("c7", "fix\n\nTask: 1\n\nCo-Authored-By: a <b@c>\n"),
        ("c8", "fix\n\nTask: #1\nAction: 1, #2\n"),
        ("c9", "fix\n\nTask: 1\nAction: 99\n"),
        ("c10", "fix\n\nTask: 1\nAction: x\n# ------------------------ >8 ------------------------\nTask: 999\n"),
    ] {
        t.w(&files.join(n), c);
    }
    commits(&td.join("repo"), B0 + 100000, &["沒有卡", "Herdr: rsm/t6", "有卡\n\nTask: 3", "別格的\n\nHerdr: rsm/t7"]);

    // ---------- the steps ----------
    let (sr, hook, sendc) = (td.join("sr"), td.join("hook.out"), td.join("sendcheck.out"));
    g::cp_r(&s0, &sr);
    let b2000 = tt(2000);
    let steps: Vec<String> = STEPS
        .iter()
        .map(|s| s.replace("{LONG}", &long).replace("{H16}", &h64[..16]).replace("{H64}", &h64).replace("{T}", &ts).replace("{SA}", &sa).replace("{SB}", &sb).replace("{B2000}", &b2000))
        .collect();
    let mut wgold = Vec::new();
    for (k, st) in steps.iter().enumerate() {
        let i = k + 1;
        let mut a: Vec<String> = st.split('|').map(String::from).collect();
        while a.len() > 1 && a.last().is_some_and(|x| x.is_empty()) {
            a.pop(); // (read -a: an empty field at the end is none)
        }
        let e = a.remove(0);
        let tiers = ["|patrol", "|new|", "|channel|reply|", "|pending|answer|", "|pending|undo|", "|pending|add|", "|take|", "|done|"].iter().any(|x| st.contains(x)) || st.starts_with("NOTAB|say|");
        if tiers {
            // (#305: the tiers, kit-rs alone)
            for m in ["t", "u", "n"] {
                let sm = td.join(format!("s{m}"));
                g::rm_rf(&sm);
                g::cp_r(&sr, &sm);
                w.runk(m, i, &e, &a);
                append(&td.join(format!("hc.{m}all")), read_b(&td.join(format!("hc.{m}"))));
            }
        }
        let r = w.runk("r", i, &e, &a);
        if st.contains("|stopcheck|--hook") {
            append(&hook, &r.out);
        }
        if st.contains("|sendcheck|") {
            append(&sendc, &r.out);
        }
        let hl = hcs(&read_b(&td.join("hc.r")));
        wgold.push(format!("{i}\tout {} err {} exit {} hc {} state {}", w.gh(&r.out), w.gh(&r.err), r.rc, w.gh(&hl), w.sd(&sr)));
    }
    // (#305) the steps whose hc log changed on purpose since the gold (rs-write-gold-305.txt: kit's own sends there now --digest or
    // --now): their hc's sha256 left out, the rest compared; each has to differ from the gold still (else its line is stale)
    let rg = rd(&t.repo().join("tests/gold/rs-write/rs-write-gold.txt"));
    let rx305: Vec<String> = rd(&t.repo().join("tests/gold/rs-write/rs-write-gold-305.txt")).lines().filter_map(|l| l.split('\t').next().filter(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())).map(String::from)).collect();
    let gl: Vec<&str> = rg.lines().collect();
    let gm = |l: &str| -> String {
        let (n, rest) = l.split_once('\t').unwrap_or((l, ""));
        if !rx305.iter().any(|x| x == n) {
            return l.to_string();
        }
        match rest.find(" hc ") {
            Some(h) => {
                let after = &rest[h + 4..];
                let e = after.find(' ').unwrap_or(after.len());
                format!("{n}\t{} hc (#305) {}", &rest[..h], after[e..].trim_start())
            }
            None => l.to_string(),
        }
    };
    if std::env::var("KIT_GOLD").as_deref() == Ok("update") {
        // this run's lines kept as the gold; a #305 step keeps the gold's hc (it has to differ from what kit-rs sends now)
        let old_hc = |l: &str| l.split_once(" hc ").and_then(|(_, r)| r.split(' ').next()).map(String::from);
        let ng: String = wgold
            .iter()
            .enumerate()
            .map(|(k, l)| {
                let n = l.split('\t').next().unwrap_or("");
                match (rx305.iter().any(|x| x == n), gl.get(k).and_then(|g| old_hc(g)), old_hc(l)) {
                    (true, Some(o), Some(c)) => format!("{}\n", l.replacen(&format!(" hc {c} "), &format!(" hc {o} "), 1)),
                    _ => format!("{l}\n"),
                }
            })
            .collect();
        std::fs::write(t.repo().join("tests/gold/rs-write/rs-write-gold.txt"), ng).unwrap();
    }
    let gs: Vec<&str> = rx305.iter().filter(|n| gl.iter().any(|g| g.split_once('\t').is_some_and(|(gn, _)| gn == n.as_str()) && wgold.contains(&g.to_string()))).map(String::as_str).collect();
    let mut gd = Vec::new();
    for k in 0..gl.len().max(wgold.len()) {
        let (g, c) = (gl.get(k).map(|x| gm(x)), wgold.get(k).map(|x| gm(x)));
        if g != c {
            gd.extend(g.map(|x| format!("< {x}")));
            gd.extend(c.map(|x| format!("> {x}")));
        }
    }
    let (nc, nd) = (wgold.len(), gd.iter().filter(|x| x.starts_with('>')).count());
    for x in gd.iter().take(20) {
        let n: usize = x[2..].split('\t').next().unwrap_or("0").parse().unwrap_or(0);
        t.say(&format!("  step {n} ({}): {x}", STEPS.get(n.wrapping_sub(1)).unwrap_or(&"")));
    }
    let rsx: Vec<String> = rd(&rsx_f).lines().map(String::from).collect();
    t.say(&format!("kit-rs writes: {} steps, {nc} against the bytes bash left, {nd} differ", STEPS.len()));
    let gsj = gs.join(" ");
    let gsn = if gsj.is_empty() { String::new() } else { format!(", the same as the gold now: {gsj}") };
    let gdv = gd.join("\n");
    t.check(
        &format!("kit task, pending, event steps: kit-rs the bytes bash left: out, err, exit code, hc's log, the state folder (rs-write-gold.txt; {nc} steps, {nd} differ; hc changed on purpose: rs-write-gold-305.txt{gsn})"),
        !rg.is_empty() && gd.is_empty() && gs.is_empty() && nc == STEPS.len(),
        &[&gdv, &gsj],
    );
    let rsxt = rsx.join("\n");
    let (hk_o, sc_o) = (rd(&hook), rd(&sendc));
    let tk = sr.join("notes/tasks");
    let t6 = rd(&sr.join("tabs/t6/tab.tsv"));
    t.check(
        "stopcheck --hook by kit-rs, all of it: what is left blocks once, commits with no card block (2: one naming this tab, one with none), said_nudge (its last words) blocks",
        hk_o.contains("這格還有任務上的事沒做完：") && hk_o.contains("這一輪 commit 了 2 個") && hk_o.contains("要站長做的事掛成題目") && grep(&rsxt, "^0 task stopcheck") && !grep(&rsxt, "^4 task stopcheck") && grep(&t6, "^stopat	"),
        &[&hk_o, &rsxt, &t6],
    );
    let sends = rd(&sr.join("office-sends.tsv"));
    t.check(
        "kit task sendcheck, check-commit by kit-rs: the hc sends logged, one with a card put in front, one sent with kit task say refused",
        grep(&rsxt, "^0 task check-commit") && grep(&sends, "	t4	auto$") && sc_o.contains("updatedInput") && sc_o.contains("已經用卡片送到了"),
        &[&rsxt, &sends, &sc_o],
    );
    let evs = rd(&tk.join("events.tsv"));
    let c1219: String = (12..=19).map(|n| rd(&tk.join(format!("{n}.tsv")))).collect();
    t.check(
        "kit event by kit-rs: events.tsv past 5000 lines cut to the newest 4000, a review met, a red no one waits for a card for the supervisor, closed when its PR merged",
        evs.matches('\n').count() == 4000 && grep(&evs, "	review	5eed5eed	ok	看過了	qa	t8$") && grep(&evs, "	on	big-1	done	") && grep(&c1219, "	done	.*	自動收		PR #61 merged .*（自動收）$"),
        &[&c1219],
    );
    let (c5, c3, c1, alltsv) = (rd(&tk.join("5.tsv")), rd(&tk.join("3.tsv")), rd(&tk.join("1.tsv")), all_tsv(&tk));
    let pd = sr.join("notes/pending");
    t.check(
        "kit office patrol's parts by kit-rs (rs_did), as bash: a time come (met), 做成機制, a root-cause card, the supervisor took one, held, a default answered, a question with no way to do it, stuck at a prompt, out of usage, the reviewer's actions to the backup",
        grep(&c5, "	met	.*|time$")
            && grep(&c5, "	act	.*	做成機制：")
            && grep(&alltsv, "	new	.*	根因：")
            && grep(&alltsv, "	take	boss	")
            && nonempty(&tk.join("held.tsv"))
            && pd.join(".answered/dq1").is_file()
            && pd.join(".answered/ck1").is_file()
            && sr.join("notes/stuck/howto-h1").is_file()
            && pd.join("stuck-rsm-t9").is_file()
            && pd.join("limit").is_file()
            && grep(&c3, "	give	.*|qa$")
            && nonempty(&sr.join("notes/stuck/review-moved")),
        &[&c5, &c3],
    );
    let goals = rd(&sr.join("office-goals.tsv"));
    t.check(
        "kit office patrol by kit-rs, as bash: a goal over its max opened a card (kit task goal), the others kept; commit under target 2 days: an action on improve_task's card; send at target 3 days: 達標",
        grep(&alltsv, "	new	.*	目標超標：建置分鐘 30（上限 20）	")
            && grep(&goals, "^build_min	30		")
            && grep(&goals, "^red	2	")
            && grep(&c1, "	act	.*	commit 有寫 Task 只有 20%（目標 90%），主要是 dev×5、qa×3：補機制")
            && grep(&c1, "	notice	.*	達標：hc send 自己標卡 連 3 天到目標")
            && grep(&rsxt, "^0 office patrol"),
        &[&goals, &c1],
    );
    let (ta, ua, na) = (rd(&td.join("hc.tall")), rd(&td.join("hc.uall")), rd(&td.join("hc.nall")));
    t.check(
        "an hc with tiers (#305): patrol's reminders --digest; 站長's answer, a channel reply, 站長問 --now; take, done: label task=",
        grep(&ta, "^send --json --digest .*巡邏：")
            && grep(&ta, "^send --json --digest .*站長不知道怎麼做")
            && grep(&ta, r"^send --now .*\[你的回答\]")
            && grep(&ta, "^send --json --now .* 回你的 #")
            && grep(&ta, "^send --json --now .*站長問：")
            && grep(&ta, "^label t[0-9]* task=")
            && !grep(&ta, "^send --json --queue .*巡邏："),
        &[&ta],
    );
    t.check(
        "an hc whose send does not take the tiers (#305): each one sent again as before (queued; 站長's answer plain)",
        grep(&ua, "^send --json --digest .*巡邏：") && grep(&ua, "^send --json --queue --key held:.*巡邏：") && grep(&ua, r"^send --now .*\[你的回答\]") && grep(&ua, r"^send t[0-9]* \[你的回答\]") && grep(&ua, "^send --json --queue --key chan:.* 回你的 #"),
        &[&ua],
    );
    t.check(
        "an hc without tiers (#305): nothing sent --digest or --now, sent as before (queued; 站長's answer plain); no label",
        !["^send --json --digest", "^send --json --now", "^send --now", "^label t"].iter().any(|p| grep(&na, p)) && grep(&na, "^send --json --queue --key held:.*巡邏：") && grep(&na, r"^send t[0-9]* \[你的回答\]") && grep(&na, "^send --json --queue --key chan:.* 回你的 #"),
        &[&na],
    );
    t.check("kit-rs did kit event itself for an answer and a review (events.tsv, met lines), as bash does", grep(&evs, "	ask	t8	answered	") && grep(&evs, "	review	2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881	ok	"), &[&evs]);
    t.check(
        "act:<card>#<action>: met by that action done (kit event act), one done before the wait met at once",
        grep(&evs, "	act	5#1	done	") && grep(&c1, "	met	.*設等待前就做完了：#1 行動 1 做完") && grep(&c1, "	met	.*設等待前就做完了：#1 行動 5 做完	.*|drop$"),
        &[&c1],
    );
    // a 64-hex review key (a file's sha256): only --pass of it whole meets it (#275, #150); a 給過 of another sha, or of the file changed since it
    // was sent (its sent line says where it is, this machine's): refused, which is which said; the reviewer's own 「審 abc1234」 done
    // --proof "abc1234 給過" on that card: done, not a review, not refused (kit-rs alone)
    let p = td.join("wstate");
    g::rm_rf(&p);
    g::cp_r(&s0, &p);
    let e = set(&base, &[("KIT_TAB", "t8"), ("AGENTKIT_CONFIG", &p.display().to_string()), ("HCLOG", &td.join("hc.x").display().to_string()), ("PATH", &fx), ("KIT_RS", "/nonexistent")]);
    let rs = t.kit_rs();
    let c7f = p.join("notes/tasks/7.tsv");
    std::fs::write(&c7f, format!("{}{}\tset\tdev\tt7\t{h64}\tsent\trsm:{}\n", rd(&c7f), tt(68), files.join("審.html").display())).unwrap();
    let nrev = || grep_c(&rd(&p.join("notes/tasks/events.tsv")), "	review	");
    t.w(&files.join("審.html"), "y");
    let ch = exec(&rs, &["task", "say", "7", &format!("{} 給過", &h64[..16])], &files, &e, None);
    let nch = nrev();
    let ad = exec(&rs, &["task", "act", "7", "審 abc1234", "--agent", "t8"], &files, &e, None);
    let ak = String::from_utf8_lossy(&ad.out).split("記下行動 #").nth(1).map(|x| x.chars().take_while(char::is_ascii_digit).collect::<String>()).unwrap_or_default();
    let mv = exec(&rs, &["task", "act", "7", &ak, "done", "--proof", &format!("{} 給過", &h64[..16])], &files, &e, None);
    let own = exec(&rs, &["task", "act", "7", &ak, "done", "--proof", "abc1234 給過"], &files, &e, None);
    let (mvo, owo) = (String::from_utf8_lossy(&mv.out).to_string() + &String::from_utf8_lossy(&mv.err), String::from_utf8_lossy(&own.out).to_string());
    let nown = nrev();
    t.w(&files.join("審.html"), "x");
    let wr = exec(&rs, &["task", "say", "7", "deadbeef12 給過"], &files, &e, None);
    let s15 = exec(&rs, &["task", "say", "7", &format!("{} 給過", &h64[..15])], &files, &e, None).all();
    let n7 = nrev();
    let w16 = exec(&rs, &["task", "say", "7", &format!("{} 給過", &h64[..16])], &files, &e, None).all();
    let n16 = nrev();
    exec(&rs, &["task", "say", "7", "給過", "--pass", &h64], &files, &e, None);
    let (ev7, c7) = (rd(&p.join("notes/tasks/events.tsv")), rd(&c7f));
    let (cho, wro) = (String::from_utf8_lossy(&ch.out).to_string(), String::from_utf8_lossy(&wr.out).to_string());
    t.check(
        "a review key of 64 (a file's sha256): said in words only is no review, --pass of it is; a 給過 of another sha, or of the file changed since it was sent: refused, which sha is which said; the reviewer's own 審 <commit> done --proof \"<commit> 給過\" there: done, no review (#275)",
        nch == 0
            && !ak.is_empty()
            && mv.rc != 0
            && mvo.contains("送審後改過了")
            && mvo.contains(&format!("（行動 #{ak} 沒標做完）"))
            && own.rc == 0
            && owo.contains(&format!("行動 #{ak} 做完了"))
            && owo.contains("只標做完，沒記成審查")
            && nown == 0
            && cho.contains(&format!("審.html 送審後改過了：送審時 sha256 {}…，現在 ", &h64[..8]))
            && wro.contains(&format!("給過的 deadbeef 對不上卡上在等審的 sha（行動 #1 等 {}，審.html 送審時的 sha256）", &h64[..8]))
            && n7 == 0
            && s15.contains(&format!("沒記成審查：{} 是行動 #1 等審的檔的 sha256 開頭，但檔案 sha 要整串：", &h64[..15]))
            && n16 == 0
            && w16.contains(&format!("--pass {h64}"))
            && grep(&ev7, &format!("	review	{h64}	ok	給過	qa	t8	"))
            && grep(&c7, &"	met	qa	t8	給過	1|ok$"),
        &[&cho, &wro, &mvo, &owo, &s15, &w16, &ev7, &c7],
    );
    t.check(
        "the shots copied, the proof warnings kept, the nested act from 等 home/t5 審",
        std::fs::read_dir(tk.join("1.shots")).is_ok_and(|mut d| d.next().is_some()) && nonempty(&tk.join("proof-warn.tsv")) && grep(&c1, "	act	dev	t7	好了，等 home/t5 審	|home/t5$"),
        &[&c1],
    );

    // ---------- (#335, kit-rs only) a card waiting for a question to jay: not stuck, counted apart; the question taken back: who wrote
    // the action woken ----------
    g::rm_rf(&p);
    g::cp_r(&s0, &p);
    t.w(&p.join("notes/pending/jq1"), lines(&["", "", "", &tt(100), "要你決定：要不要買", "", "t7", "dev"]));
    let t200 = format!("1|{}", tt(200));
    t.w(
        &p.join("notes/tasks/20.tsv"),
        card(&[&[&tt(100), "new", "dev", "t7", "等站長的卡", "herdr"], &[&tt(101), "take", "dev", "t7", "", ""], &[&tt(102), "act", "dev", "t7", "等站長決定再做", "|"], &[&tt(103), "wait", "dev", "t7", "ask:jq1", &t200], &[&tt(104), "ask", "dev", "t7", "要你決定：要不要買", "jq1"]]),
    );
    // (#527) a Natasha question's card: only the question asked on it, no action: waiting on jay, not idle either
    t.w(&p.join("notes/pending/jq2"), lines(&["", "", "", &tt(100), "要你決定（Natasha）：做不做", "", "", "home/natasha"]));
    t.w(&p.join("notes/tasks/21.tsv"), card(&[&[&tt(100), "new", "", "home/natasha", "Natasha 問：做不做", "nook"], &[&tt(101), "ask", "", "home/natasha", "要你決定（Natasha）：做不做", "jq2"]]));
    let mut nb_env = base.clone();
    nb_env.remove("KIT_RS_AS_BASH");
    let hj = td.join("hc.j");
    t.w(&hj, "");
    let e = set(&nb_env, &[("AGENTKIT_CONFIG", &p.display().to_string()), ("HCLOG", &hj.display().to_string()), ("PATH", &fx), ("KIT_RS", "/nonexistent"), ("KIT_RS_NOW", &tt(20000))]);
    let jw_patrol = exec(&rs, &["task", "list", "--patrol"], &files, &e, None).all();
    let jw_mine = exec(&rs, &["office", "mine"], &files, &e, None).all();
    exec(&rs, &["pending", "done", "jq1"], &files, &set(&e, &[("KIT_TAB", "t8")]), None);
    t.check(
        "#335: a card waiting for a question to jay (an ask on it, an action's --wait ask: past its eta): jaywait, not stuck (no idle, ask, overdue); kit office mine counts it apart",
        grep(&jw_patrol, &format!("^20.jaywait.jq1.{}$", tt(100))) && !grep_e(&jw_patrol, "^20.(idle|ask|overdue|act)") && grep_e(&jw_mine, "^等站長 [0-9]+ 題、最久 5 小時（卡上在等你答的題，不算卡住）$"),
        &[&jw_patrol, &jw_mine],
    );
    t.check("#527: a card with only a question to jay asked on it (a Natasha question's): jaywait, not idle", grep(&jw_patrol, "^21.jaywait.jq2.") && !grep_e(&jw_patrol, "^21.idle"), &[&jw_patrol]);
    let (c20, hjt) = (rd(&p.join("notes/tasks/20.tsv")), rd(&hj));
    t.check(
        "#335: the question taken back (pending done): the tab that wrote the action woken to see whether to close it",
        grep(&c20, "	notice	.*	事件：ask jq1 收掉了，沒有回答 → 叫醒派它的 t7（行動 1）") && grep(&hjt, "^send .*t7.*行動 #1 等的 ask:jq1 收掉了，沒有回答"),
        &[&c20, &hjt],
    );

    // ---------- (#341, kit-rs only) waits for a time still to come or an event: not stuck; a tab gone: to the supervisor; stopcheck
    // --json's asked ----------
    g::rm_rf(&p);
    g::cp_r(&s0, &p);
    let fu_ = tt(90000);
    let (w1, w4) = (format!("1|{fu_}"), format!("4|{fu_}"));
    let tf = format!("time:{fu_}");
    t.w(
        &p.join("notes/tasks/22.tsv"),
        card(&[
            &[&tt(100), "new", "dev", "t7", "排好的卡", "herdr"],
            &[&tt(101), "take", "dev", "t7", "", ""],
            &[&tt(102), "act", "dev", "t7", "到點再做", "|t9"],
            &[&tt(103), "wait", "dev", "t7", &tf, &w1],
            &[&tt(104), "act", "dev", "t7", "跑完再看", "|t9"],
            &[&tt(105), "wait", "dev", "t7", "on:big-run", "2|"],
            &[&tt(106), "act", "dev", "t7", "等 home/t66 回", "|"],
            &[&tt(107), "wait", "dev", "t7", "ask:home/t66", "3|"],
            &[&tt(108), "act", "dev", "t7", "到點給退役格", "|t66"],
            &[&tt(109), "wait", "dev", "t7", &tf, &w4],
            &[&tt(110), "act", "dev", "t7", "等 t9 回", "|"],
            &[&tt(111), "wait", "dev", "t7", "ask:t9", "5|"],
        ]),
    );
    t.w(&p.join("notes/tasks/21.tsv"), card(&[&[&tt(110), "new", "qa", "t8", "問 t7 的卡", "herdr"], &[&tt(111), "take", "qa", "t8", "", ""], &[&tt(112), "act", "qa", "t8", "等 t7 說可以", "|"], &[&tt(113), "wait", "qa", "t8", "ask:t7", "1|"]]));
    t.w(&p.join("notes/tasks/.notlive"), format!("t9\t{0}\nt66\t{0}\nhome/t66\t{0}\n", tt(100))); // (not live since long before)
    let pb = td.join("wstate.b");
    g::rm_rf(&pb);
    g::cp_r(&p, &pb);
    let hw = td.join("hc.w");
    t.w(&hw, "");
    let e = set(&nb_env, &[("HCLOG", &hw.display().to_string()), ("PATH", &fx), ("KIT_RS", "/nonexistent"), ("KIT_RS_NOW", &tt(20000)), ("AGENTKIT_CONFIG", &p.display().to_string())]);
    let w41_patrol = exec(&rs, &["task", "list", "--patrol"], &files, &e, None).all();
    let w41 = exec(&rs, &["office", "patrol", "--json"], &files, &e, None);
    let eb = set(&e, &[("AGENTKIT_CONFIG", &pb.display().to_string()), ("KIT_RS_AS_BASH", "1")]);
    let w41b = String::from_utf8_lossy(&exec(&rs, &["office", "patrol", "--json"], &files, &eb, None).out).into_owned();
    let e7 = set(&e, &[("KIT_TAB", "t7")]);
    let ak1 = exec(&rs, &["task", "stopcheck", "--json"], &files, &e7, None).all();
    let akt = exec(&rs, &["task", "stopcheck"], &files, &e7, None).all();
    exec(&rs, &["task", "say", "21", "可以", "--answers", "1"], &files, &e7, None);
    let ak2 = exec(&rs, &["task", "stopcheck", "--json"], &files, &e7, None).all();
    let e8 = set(&e, &[("KIT_TAB", "t8")]);
    let ak3 = exec(&rs, &["task", "stopcheck", "--json"], &files, &e8, None).all();
    let ak4 = exec(&rs, &["task", "stopcheck", "--json"], &files, &set(&e8, &[("KIT_RS_AS_BASH", "1")]), None).all();
    let w41j = String::from_utf8_lossy(&w41.out).into_owned();
    let stuck22 = |j: &str| -> Vec<(String, String)> { recs(j, "stuck").into_iter().filter(|r| r.get("id").is_some_and(|x| x == "22")).map(|r| (r.get("why").cloned().unwrap_or_default(), r.get("text").cloned().unwrap_or_default())).collect() };
    let s = stuck22(&w41j);
    let has = |s: &[(String, String)], a: &str, b: &str| s.iter().any(|(x, y)| x == a && y == b);
    t.check(
        "#341: actions waiting for a time still to come (time:) or an event (on:): the card not stuck (no idle, act); one given to a tab with no agent (t9) not handed over for it",
        !grep_e(&w41_patrol, "^22.(idle|act|overdue)") && w41.rc == 0 && !has(&s, "no_agent", "到點再做") && !has(&s, "no_agent", "跑完再看"),
        &[&w41_patrol, &w41j],
    );
    let mut un: Vec<String> = s.iter().filter(|(x, _)| x == "unreachable").map(|(_, y)| y.clone()).collect();
    un.sort();
    t.check(
        "#341: a tab gone (hc knows no such tab): the action given to it (even waiting for a time) and the one waiting ask:<it> to the supervisor to give to another",
        un == ["到點給退役格", "等 home/t66 回"],
        &[&w41j],
    );
    t.check(
        "#492: an action waiting ask:<a tab with only its shell> (t9, its agent gone): no_agent, to the supervisor (no one there to answer)",
        has(&s, "no_agent", "等 t9 回"),
        &[&w41j],
    );
    let sb_ = stuck22(&w41b);
    t.check(
        "#341: KIT_RS_AS_BASH=1 (as bash, kit.ps1): t9 waiting for its time listed as no agent, nothing for ask:<a tab gone>",
        has(&sb_, "no_agent", "到點再做") && !has(&sb_, "unreachable", "等 home/t66 回"),
        &[&w41b],
    );
    let asked1 = recs(&ak1, "asked");
    t.check(
        "#341: stopcheck --json: asked lists the actions waiting --wait ask:<this tab> (not in left, the text the same); answered with --answers: gone; KIT_RS_AS_BASH=1: no asked",
        asked1 == [obj(&[("id", "21"), ("k", "1"), ("agent", "t8"), ("text", "等 t7 說可以")])]
            && recs(&ak1, "left").iter().all(|r| r.get("id").is_none_or(|x| x != "21"))
            && !akt.contains("#21")
            && json_keys(&ak2, "").iter().all(|k| k != "asked")
            && !json_keys(&ak2, "").is_empty()
            && recs(&ak3, "asked").contains(&obj(&[("id", "1"), ("k", "5"), ("agent", "t7"), ("text", "等 t8 回")]))
            && json_keys(&ak4, "") == ["left"],
        &[&ak1, &akt, &ak2, &ak3, &ak4],
    );

    // ---------- (#348, kit-rs only) agents stopped at Claude's usage limit: 停擺：用量, not stuck, not nudged; more than half: the office
    // stalled (its time not counted, the phone told); back (the reset passed): the phone told, each agent woken once ----------
    g::rm_rf(&p);
    g::cp_r(&s0, &p);
    let (fl, hs) = (td.join("wfake-l"), td.join("hcs"));
    script(t, &fl.join("hc"), HC_L);
    std::fs::create_dir_all(&hs).unwrap();
    let cl = |a: &str, ag: &str, st: &str, tu: &str| format!(r#"{{"address": "{a}", "agent": "{ag}", "state": "live", "status": "{st}", "turn": {tu}}}"#);
    t.w(&hs.join("ls.json"), format!(r#"{{"terminals": [{}, {}, {}, {}, {}]}}"#, cl("t7", "claude-code", "idle", "5"), cl("t8", "claude-code", "error", "3"), cl("t9", "claude-code", "working", "9"), cl("home/t2", "claude-code", "blocked", "4"), cl("t3", "", "", "0")));
    t.w(&hs.join("read-t8"), "⏺ 好，我接著做。\n  ⎿  You've hit your weekly limit · resets 2am (UTC)\n     /upgrade to increase your usage limit.\n\n❯ \n");
    t.w(&hs.join("read-t9"), "⏺ 上一輪做完了。\n"); // (working: not read)
    let (n0, nc_) = (B0 + 20000, 1796781660i64); // (NC: 12/09 02:01 UTC, after each one's reset)
    let s = |n: i64| n.to_string();
    t.w(&p.join("notes/tasks/23.tsv"), card(&[&[&s(n0 - 1800), "new", "dev", "t9", "t9 的卡", "herdr"], &[&s(n0 - 1800), "take", "", "t9", "", ""]]));
    t.w(&p.join("notes/tasks/24.tsv"), card(&[&[&s(n0 - 10000), "new", "qa", "t8", "t8 的卡", "herdr"], &[&s(n0 - 10000), "take", "qa", "t8", "", ""], &[&s(n0 - 10000), "act", "qa", "t8", "t8 自己的事", "|"]]));
    let hu = td.join("hc.u");
    let fl_path = format!("{}:{fx}", fl.display());
    let pe = set(&nb_env, &[("HCLOG", &hu.display().to_string()), ("HS", &hs.display().to_string()), ("PATH", &fl_path), ("KIT_RS", "/nonexistent"), ("AGENTKIT_CONFIG", &p.display().to_string())]);
    let pl = |now: i64, args: &[&str]| -> Ran {
        std::fs::write(&hu, "").unwrap();
        let mut a = vec!["office", "patrol"];
        a.extend_from_slice(args);
        exec(&rs, &a, &files, &set(&pe, &[("KIT_RS_NOW", &now.to_string())]), None)
    };
    let pbe = |now: i64| set(&nb_env, &[("HCLOG", &td.join("hc.ub").display().to_string()), ("HS", &hs.display().to_string()), ("PATH", &fl_path), ("KIT_RS", "/nonexistent"), ("AGENTKIT_CONFIG", &pb.display().to_string()), ("KIT_RS_NOW", &now.to_string()), ("KIT_RS_AS_BASH", "1")]);
    g::rm_rf(&pb);
    g::cp_r(&p, &pb);
    let u1 = String::from_utf8_lossy(&pl(n0, &["--json", "--nudge"]).out).into_owned();
    let hu1 = rd(&hu);
    let u1b = String::from_utf8_lossy(&exec(&rs, &["office", "patrol", "--json"], &files, &pbe(n0), None).out).into_owned();
    let usage = rd(&p.join("notes/stuck/usage"));
    let id_is = |r: &std::collections::BTreeMap<String, String>, n: &str| r.get("id").is_some_and(|x| x == n);
    let why_is = |r: &std::collections::BTreeMap<String, String>, w: &str| r.get("why").is_some_and(|x| x == w);
    t.check(
        "#348: one agent at its usage limit (t8, error, the limit on its screen): 停擺：用量 with its reset, its cards (24; 5 but its action given to dev) not stuck, not nudged; KIT_RS_AS_BASH=1: stuck, no usage",
        recs(&u1, "usage") == [obj(&[("cell", "t8"), ("resets", "2am (UTC)")])]
            && !recs(&u1, "stuck").iter().any(|x| id_is(x, "24") || (id_is(x, "5") && why_is(x, "idle")))
            && !json_keys(&u1b, "").iter().any(|k| k == "usage")
            && recs(&u1b, "stuck").iter().any(|x| id_is(x, "24"))
            && recs(&u1b, "stuck").iter().any(|x| id_is(x, "5") && why_is(x, "idle"))
            && !hu1.contains("--key task:24:patrol")
            && hu1.contains("--key task:8:patrol")
            && grep(&usage, &format!("^t8	{n0}	3	2am (UTC)$"))
            && !grep(&hu1, "notice.kit-stall")
            && !p.join("stall.now").exists()
            && !grep(&hu1, "^read t9"),
        &[&u1, &u1b, &hu1, &usage],
    );
    let lc = rd(&p.join("notes/stuck/limit-cards"));
    let lcn = lc.strip_prefix("t8\t").map(|x| x.trim().to_string()).unwrap_or_default();
    let lct = rd(&p.join(format!("notes/tasks/{lcn}.tsv")));
    t.check(
        "#648: a tab at its usage limit holding a card's action up (t8, card 24): one card 「t8 限流」 naming #24 and the other cards its actions are on (暫停派工), listed in notes/stuck/limit-cards",
        !lcn.is_empty() && lc.lines().count() == 1 && grep(&lct, "t8 限流：停在 Claude 用量上限，#24 #9 #5 #3 #1 的行動等它（暫停派工）"),
        &[&lc, &lct],
    );
    let wa = exec(&rs, &["task", "act", "24", "再做一件", "--agent", "t8"], &files, &pe, None).all();
    let wb = exec(&rs, &["task", "act", "24", "給別格", "--agent", "t9"], &files, &pe, None).all();
    let wc = exec(&rs, &["task", "act", "24", "給別台同名的", "--agent", "box/t8"], &files, &pe, None).all();
    t.check(
        "#648: kit task act --agent a tab on that list: recorded, a reminder it is at its usage limit (暫停派工); another tab, or one of its name on another machine: none",
        grep(&wa, &format!("t8 停在 Claude 用量上限（任務 #{lcn}，暫停派工）")) && grep(&wa, "記下行動") && !grep(&wb, "暫停派工") && grep(&wc, "記下行動") && !grep(&wc, "暫停派工"),
        &[&wa, &wb, &wc],
    );
    t.w(&hs.join("read-t7"), "  ⎿  ⚠ Usage limit reached\n\n❯ \n");
    t.w(&hs.join("read-home_t2"), "  Usage limit reached · limit resets 10am (Asia/Taipei)\n  ❯ 1. Stop and wait for limit to reset\n    2. Switch to extra usage\n");
    let u2 = pl(n0 + 60, &[]).all();
    let hu2 = rd(&hu);
    let usage = rd(&p.join("notes/stuck/usage"));
    let mut ok = grep(&rd(&p.join("stall.now")), &format!("^{}	", n0 + 60))
        && grep(&hu2, "notice.kit-stall")
        && grep(&hu2, "\"title\": \"辦公室停擺：Claude 用量用完\".*3/4 格停在 Claude 用量上限.*t7、t8、home/t2")
        && grep(&u2, "^停擺：用量 t7、t8、home/t2（Claude 用量用完，重設 2am (UTC)")
        && grep(&usage, &format!("^t8	{n0}	3	"));
    if ok {
        pl(n0 + 120, &[]);
        ok = !grep(&rd(&hu), "notice.kit-stall");
    }
    t.check(
        "#348: more than half at the limit (3 of 4 agents; a menu, no reset words): the office stalled (stall.now), the phone told once (notice.kit-stall, as kit pending's), 停擺：用量 said",
        ok,
        &[&u2, &hu2, &usage],
    );
    t.w(&hs.join("fail"), "");
    pl(n0 + 180, &[]);
    g::rm_rf(&hs.join("fail"));
    let (hu3x, usage) = (rd(&hu), rd(&p.join("notes/stuck/usage")));
    t.check(
        "#348: a screen not read (home/t2, its machine not reached): as the last patrol saw it, the office still stalled (not back, no one woken)",
        grep(&hu3x, "^read home/t2") && p.join("stall.now").is_file() && !p.join("stall.tsv").exists() && !grep(&hu3x, "stopcheck") && !grep(&hu3x, "notice.kit-stall") && grep(&usage, &format!("^home/t2	{}	4	10am (Asia/Taipei)$", n0 + 60)),
        &[&hu3x, &usage],
    );
    t.w(&p.join("patrol.beat"), format!("{}\n", nc_ - 60)); // (the patrol ran a minute before: no Mac-down window, only the stall's)
    g::rm_rf(&pb);
    g::cp_r(&p, &pb);
    let u3 = String::from_utf8_lossy(&pl(nc_, &["--json"]).out).into_owned();
    let hu3 = rd(&hu);
    let u3b = String::from_utf8_lossy(&exec(&rs, &["office", "patrol", "--json"], &files, &pbe(nc_), None).out).into_owned();
    let stall = rd(&p.join("stall.tsv"));
    t.check(
        "#348: each reset passed (the limit still on the screens): back: stall.tsv's window, the phone told, each agent woken once (kit task stopcheck, queued); the stalled time not counted (card 23 not idle; KIT_RS_AS_BASH=1: idle)",
        grep(&stall, &format!("^{}	{nc_}$", n0 + 60))
            && !p.join("stall.now").exists()
            && grep(&hu3, "\"title\": \"辦公室恢復：Claude 用量\".*停擺，恢復了；叫 4 格看任務板")
            && grep_c(&hu3, &format!("^send --json --queue --key stall:{} .*kit task stopcheck", n0 + 60)) == 4
            && grep(&hu3, "^send .* home/t2 .*stopcheck")
            && !json_keys(&u3, "").iter().any(|k| k == "usage")
            && !json_keys(&u3, "").is_empty()
            && !recs(&u3, "stuck").iter().any(|x| id_is(x, "23"))
            && recs(&u3b, "stuck").iter().any(|x| id_is(x, "23") && why_is(x, "idle")),
        &[&stall, &hu3, &u3, &u3b],
    );
    let lc3 = rd(&p.join("notes/stuck/limit-cards"));
    t.check(
        "#648: the tab back (its reset passed): its 「限流」 card done by the patrol, the list empty",
        !lc3.contains("t8") && grep(&rd(&p.join(format!("notes/tasks/{lcn}.tsv"))), "\tdone\t"),
        &[&lc3],
    );
    pl(nc_ + 60, &[]);
    let hu4 = rd(&hu);
    let stall = rd(&p.join("stall.tsv"));
    t.check(
        "#348: the same stall back again (the next patrol): no one woken again, the phone not told again",
        !grep(&hu4, "stopcheck") && !grep(&hu4, "notice.kit-stall") && stall.matches('\n').count() == 1,
        &[&hu4, &stall],
    );

    // ---------- (#348 action 2, kit-rs only) Claude's which-account prompt (Started as / Logged in as, Exit first): 等站長：換帳號, a
    // question for jay, not stuck; kit tab resume types nothing there; resumed 3 times and still a shell: stopped, the supervisor told ----------
    g::rm_rf(&p);
    g::cp_r(&s0, &p);
    for e in std::fs::read_dir(&hs).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with("read-") || n.starts_with("get-") {
            g::rm_rf(&e.path());
        }
    }
    t.w(&p.join("machine.yaml"), "");
    t.w(&hs.join("ls.json"), format!(r#"{{"terminals": [{}, {}]}}"#, cl("t7", "claude-code", "blocked", "5"), cl("t9", "claude-code", "idle", "9")));
    let acs = "  This session belongs to another account\n\n  Started as    a@example.com\n  Logged in as  b@example.com\n\n  ❯ Exit Claude Code\n    Change login\n\n  Enter to confirm · Esc to exit\n";
    t.w(&hs.join("read-t7"), acs);
    t.w(&p.join("notes/tasks/25.tsv"), card(&[&[&s(n0 - 10000), "new", "dev", "t7", "t7 的卡", "herdr"], &[&s(n0 - 10000), "take", "dev", "t7", "", ""]]));
    let a1 = String::from_utf8_lossy(&pl(n0, &["--json", "--nudge"]).out).into_owned();
    let (ha1, a1q) = (rd(&hu), rd(&p.join("notes/pending/acct-rsm-t7")));
    g::rm_rf(&hs.join("read-t7"));
    pl(n0 + 60, &[]);
    t.check(
        "#348 action 2: an agent at Claude's which-account prompt (t7): 等站長：換帳號 (--json account), a question for jay named for its machine and tab (hc attach <it>, --by-hand, not a key-/sec- one), its card (25) not stuck, not nudged; the prompt gone: the question taken back",
        arr(&a1, "account") == ["t7"] && !json_keys(&a1, "").is_empty() && !recs(&a1, "stuck").iter().any(|x| id_is(x, "25")) && a1q.contains("要你按：rsm/t7 的 Claude 停在換帳號的提示") && a1q.contains("hc attach t7") && !ha1.contains("--key task:25:patrol") && !p.join("notes/pending/acct-rsm-t7").exists(),
        &[&a1, &a1q, &ha1],
    );
    // an account switch: a resumed session's sign-in screen (Paste code here): the same question, its steps say sign in
    t.w(&hs.join("read-t7"), "  Login\n\n  Browser didn't open? Use the URL below to sign in (c to copy)\n\nhttps://claude.ai/oauth/authorize?code=x\n\n  Paste code here if prompted\n  >\n");
    pl(n0 + 120, &[]);
    let lq = rd(&p.join("notes/pending/acct-rsm-t7"));
    g::rm_rf(&hs.join("read-t7"));
    pl(n0 + 180, &[]);
    t.check(
        "an agent at Claude's sign-in screen (after an account switch): a question for jay to sign in there (hc attach <it>); the screen gone: taken back",
        lq.contains("要你登入：rsm/t7 的 Claude 停在登入畫面") && lq.contains("hc attach t7") && lq.contains("照畫面登入") && !p.join("notes/pending/acct-rsm-t7").exists(),
        &[&lq],
    );
    append(&p.join("tabs/t6/tab.tsv"), "tool\tclaude\nsession\tabc-1\n");
    let fg6 = |n: &str| t.w(&hs.join("get-t6"), format!("{{\"foreground\": {{\"name\": \"{n}\"}}}}\n"));
    fg6("zsh");
    t.w(&hs.join("read-t6"), acs);
    let hr = td.join("hc.r");
    let re = set(&nb_env, &[("HCLOG", &hr.display().to_string()), ("HS", &hs.display().to_string()), ("PATH", &fl_path), ("KIT_RS", "/nonexistent"), ("AGENTKIT_CONFIG", &p.display().to_string())]);
    let tr6at = |now: i64| exec(&rs, &["tab", "resume", "t6", "--json"], &files, &set(&re, &[("KIT_RS_NOW", &now.to_string())]), None).o();
    let forced = || grep_c(&rd(&hr), "^send --force t6 ");
    let code = |r: &str| json(r, "error.code");
    std::fs::write(&hr, "").unwrap();
    let r1 = tr6at(n0);
    g::rm_rf(&hs.join("read-t6"));
    let (_r2, _r3, _r4) = (tr6at(n0), tr6at(n0), tr6at(n0));
    let n4 = forced();
    let (r5, r6) = (tr6at(n0), tr6at(n0));
    let hrt = rd(&hr);
    t.check(
        "#348 action 2: kit tab resume at the which-account prompt: nothing typed (account), jay asked; typed 3 times and still a shell: the 4th not typed (stuck), the supervisor told once",
        code(&r1) == "account" && p.join("notes/pending/acct-rsm-t6").is_file() && n4 == 3 && code(&r5) == "stuck" && code(&r6) == "stuck" && forced() == 3 && grep_c(&hrt, "^send --json --queue --key resume:t6 boss .*連續接回 3 次都沒接上") == 1,
        &[&r1, &r5, &r6, &hrt],
    );
    let cut1 = || rd(&p.join("tabs/t6/resume-fail")).lines().map(|l| l.split('\t').next().unwrap_or("")).collect::<Vec<_>>().join("\n");
    fg6("claude");
    let r7 = tr6at(n0);
    fg6("zsh");
    let _r8 = tr6at(n0);
    t.check("#348 action 2: running again (live): counted again from 0, typed again", code(&r7) == "live" && forced() == 4 && cut1() == "1", &[&r7, &cut1()]);
    // (t1h M1) each resume that worked (the patrol sees it live): the 4th is typed too; typed over 30 minutes after the last: not in a row
    g::rm_rf(&p.join("tabs/t6/resume-fail"));
    std::fs::write(&hr, "").unwrap();
    for _ in 0..3 {
        tr6at(n0);
        fg6("claude");
        pl(n0 + 60, &[]);
        fg6("zsh");
    }
    let gone = !p.join("tabs/t6/resume-fail").exists();
    tr6at(n0);
    let n9 = forced();
    tr6at(n0);
    tr6at(n0);
    let _r10 = tr6at(n0 + 1801);
    let n10 = forced();
    t.check(
        "#348 action 2: resumed and running 3 times (the patrol saw it live, resume-fail gone): the 4th typed too; 3 typed, the next 30 minutes later: typed (not in a row)",
        gone && n9 == 4 && n10 == 7 && cut1() == "1",
        &[&gone, &n9, &n10, &cut1()],
    );
    // (t1h S1) the prompt's words not at a line's start (a screen showing code or a log): not the prompt
    t.w(&hs.join("read-t6"), "  grep \"Started as\" x; grep \"Logged in as\" y\n  echo \"Exit Claude Code\"\n");
    g::rm_rf(&p.join("tabs/t6/resume-fail"));
    std::fs::write(&hr, "").unwrap();
    let r11 = tr6at(n0);
    g::rm_rf(&hs.join("read-t6"));
    t.check("#348 action 2: the words inside other lines (code, a log): not the which-account prompt, typed", r11.contains("\"typed\": \"kit open claude") && forced() == 1, &[&r11]);

    // ---------- (#351, kit-rs only) a terminal with hc attach in front (hc ls's "attach"): a window on another, not an agent ----------
    let fa = td.join("wfake-a");
    script(t, &fa.join("hc"), HC_A);
    g::rm_rf(&p);
    g::cp_r(&s0, &p);
    let e = set(&base, &[("AGENTKIT_CONFIG", &p.display().to_string()), ("PATH", &format!("{}:{}", fa.display(), base["PATH"]))]);
    let at_ls = exec(&rs, &["office", "hc-ls"], &files, &e, None).all();
    let at_open = exec(&rs, &["agents", "--open", "--json"], &files, &e, None).all();
    t.check(
        "#351, #1124: hc ls's attach rows (hc attach in front, its address or empty) and a terminal opened with root-open are no agents: not in kit office hc-ls (patrol's stuck, limit), not in kit agents --open",
        grep(&at_ls, "^t1") && !grep_e(&at_ls, "^(t6g3|t3pw|t9w)") && at_open.contains("\"t1\"") && !grep_e(&at_open, "t6g3|t3pw|t9w"),
        &[&at_ls, &at_open],
    );
}
