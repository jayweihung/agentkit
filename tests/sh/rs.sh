#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs (#291): kit's read commands in Rust print the very bytes bash prints ----------
# kit-rs built here (or $KIT_RS); no cargo: skipped. Fixed time (a fake date for bash, KIT_RS_NOW for kit-rs) in three time
# zones over cards with every kind of line and bad ones. kit task and kit pending have no bash any more: what bash printed for
# them here is kept in tests/sh/rs-gold.txt (a sha256 each), kit-rs checked against that.
# Bash alone (KIT_RS=off) is not run here any more (#357): what it printed and left (out, err, exit code, its files: gtree) is
# kept in tests/gold/rs/<OS>.txt (lib.sh's gold), kit-rs compared with that, the same steps as before. A change to bash no
# longer reaches this: what kit-rs took over does not follow bash any more. unix/kit or its awk changed since the gold was
# made: a NOTE only (lib.sh's gold_end); KIT_GOLD=update tests/run.sh rs (on Linux: bash run again, compared, kept) makes it
# again, commit tests/gold/rs. No gold for
# this OS (the Mac), or KIT_GOLD=live: bash run as before. unix/kit's own switch (no kit-rs of this commit, KIT_RS_CHECK, a
# kit-rs that says 3 and bash does it) is still run, bash and all.
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)   # this kit's commit, as rs_ok takes it
GSUB+=(REV "$REV")
WB="r b"; [ $GOLD != read ] || WB=r   # (the folders set up for kit-rs (r) and bash (b): b not with bash's output read from the gold)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")   # (lib.sh moved HOME: cargo's own folders are the user's)
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
check "kit-rs --commit: this kit's commit" '[ "$("$RS" --commit)" = "$REV" ]'

# ---------- fixed time: cards with every kind of line, questions, answers ----------
C="$T/rsconf"; TD="$C/notes/tasks"; PD="$C/notes/pending"; mkdir -p "$TD" "$PD" "$T/fakedate"
printf '#!/bin/sh\nif [ "$1" = +%%s ] && [ -n "$KIT_RS_NOW" ]; then echo "$KIT_RS_NOW"; else exec /bin/date "$@"; fi\n' > "$T/fakedate/date"; chmod +x "$T/fakedate/date"
B0=1796700000; HT=$'\t'
# (another machine's tabs are m-test/…: never this machine's name, which the hashes below take out as H; home/t9 on a machine
# named home was read as H/t9)
tl() { local IFS=$HT; printf '%s\n' "$*"; }   # tl TIME KIND AGENT TAB TEXT [EXTRA [PROOF]] : one card line
t() { printf '%s' $((B0 + $1)); }
{ tl "$(t 0)" new "" "" "大卡：每一種行 \"引號\" \\ 反斜線" herdr
  tl "$(t 10)" take dev t2 "" ""
  tl "$(t 11)" take "" m-test/t1h "" ""
  tl "$(t 12)" from rev "" "" ""
  tl "$(t 20)" set "" "" "目標一句" goal; tl "$(t 21)" set "" "" "跑 tests" verify; tl "$(t 22)" set "" "" "因為" why; tl "$(t 23)" set "" "" "不動 core" bounds
  tl "$(t 30)" act dev t2 "第一件" "|"
  tl "$(t 31)" act dev t2 "第二件，等第一件" "1|rev"
  tl "$(t 32)" act "" "" "第三件 等 CI" "|"
  tl "$(t 33)" act dev t2 "第四件 waits for a question" "1,2|"
  tl "$(t 34)" act dev t2 "第五件 等 t9 回" "|m-test/t9"
  tl "$(t 35)" act "" t2 "第六件：時間到" "|"
  tl "$(t 36)" give "" "" "" "3|ops"
  tl "$(t 40)" wait dev t2 "ci:0123456789abcdef" "3|$(t 4000)"
  tl "$(t 41)" prog "" "" "跑了一半" "3|running"
  tl "$(t 42)" wait dev t2 "ask:dbw-9" "4|"
  tl "$(t 43)" wait dev t2 "ask:t9" "5|"
  tl "$(t 44)" wait dev t2 "time:$(t 7200)" "6|$(t 7200)"
  tl "$(t 50)" reply dev t2 "我在做第一件" ""
  tl "$(t 51)" reply "" m-test/t9 "好了，第五件的答案很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長" ""
  tl "$(t 52)" fyi "" "" "站長問：進度？" "dev"
  tl "$(t 53)" notice "" "" "事件：ci 0123456 queued 排隊" ""
  tl "$(t 54)" notice "" "" "事件：ci 0123456 running 在跑" ""
  tl "$(t 55)" notice "" "" "事件：ci 0123456 綠" ""
  tl "$(t 56)" reply "" t2 "巡邏：第一件，現在卡在哪？" ""
  tl "$(t 60)" actdone dev t2 "第一件" 1 "測過 #1"
  tl "$(t 61)" met "" "" "綠了" "3|ok"
  tl "$(t 62)" page "" t2 "/x/y/1210-說明.html" mac
  tl "$(t 63)" page "" t2 "https://example.com/a/b/?q=1#z" ""
  tl "$(t 63)" page "" t2 "/x/y/1210-說明.html" mac
  tl "$(t 64)" shot dev t2 "a.png" "2|1234"
  tl "$(t 65)" shot dev "" "b.png" "|99"
  tl "$(t 70)" meet "" t2 "分工" "dev,rev,,m-test/t9"
  tl "$(t 71)" reply dev t2 "我做 A" ""
  tl "$(t 72)" act rev "" "我做 B" "|"
  tl "$(t 73)" meetstep "" "" "2" 1; tl "$(t 74)" meetopt "" "" "做法甲" 1; tl "$(t 75)" meetopt "" "" "做法乙" 1; tl "$(t 76)" meetrec "" "" "2" 1
  tl "$(t 77)" meet "" t2 "要不要換" "dev,qa"
  tl "$(t 78)" meetend "" "" "換" 2
  tl "$(t 80)" set "" "" "abc1234 tree1 - - read" sent
  tl "$(t 81)" set "" "" "abc1234def tree1" reviewed
  tl "$(t 82)" set "" "" "abc1234 tree1 - - read" live:m1
  tl "$(t 83)" set "" "" "file:deadbeef" live:m2
  tl "$(t 84)" set "" "" "abc12 - fff9 tree1" live
  tl "$(t 90)" ask dev t2 "要你同意" "dbw-9"
  tl "$(t 91)" ask dev t2 "驗收" "accept-9"
  tl "$(t 92)" ask dev t2 "看就好" "fyi-9"
  tl "$(t 93)" ask dev t2 "舊題" "gone-9"
  tl "$(t 94)" note dev t2 "一行$(printf '\037')兩行" ""
  tl "$(t 95)" hc dev t2 "hc 訊息" "t7"
} > "$TD/1.tsv"
{ tl "$(t 100)" new "" "" "做完的卡" ops; tl "$(t 101)" act dev t2 "一件" "|"; tl "$(t 102)" actdone dev t2 "一件" 1; tl "$(t 103)" done dev t2 "下次早點" "" "測過"; } > "$TD/2.tsv"
{ tl "$(t 200)" new dev t2 "私人的卡" ""; tl "$(t 201)" set "" "" 1 private; tl "$(t 202)" act dev t2 "秘密" "|"; tl "$(t 203)" reply dev t2 "秘密的話" ""; } > "$TD/3.tsv"
{ tl "$(t 300)" new "" "" "目標超標：合併 59.9" ops; tl "$(t 301)" set "" "" "dev|$(t 3600)|12/10 12:00|合併 ≤ 30" goalcard; tl "$(t 302)" set "" "" review state; tl "$(t 303)" ask "" "" "擋目標" "goal-q"; } > "$TD/4.tsv"
{ tl "$(t 400)" new "" "" "根因：壞資料的卡" ""   # bad data: a cut line, an unknown kind, cut UTF-8, CR, no new line at the end
  printf '%s\t%s\n' "$(t 401)" act
  tl "$(t 402)" frobnicate dev t2 "不知道的動詞" "x"
  printf '%s\tact\tdev\tt2\t\344\270\255\346\226\207\344\270\t|\n' "$(t 403)"
  printf '%s\treply\tdev\tt2\t\377\376 bad bytes \200\t\n' "$(t 404)"
  printf 'notatime\treply\tdev\tt2\tskipped\t\n'
  printf '%s\twait\tdev\tt2\tci:abc\t1|\r\n' "$(t 405)"
  printf '%s\tmeetstep\t\t\t1.5\t1\n' "$(t 406)"
  printf '%s\tset\t\t\tdoing\tstate' "$(t 407)"; } > "$TD/5.tsv"
: > "$TD/6.tsv"
{ tl "$(t 500)" reply dev t2 "沒有 new 的卡" ""; } > "$TD/7.tsv"
{ tl "$(t 600)" new "" "" "舊的卡" infra; tl "$(t 601)" take dev t2 "" ""; tl "$(t 602)" act dev t2 "沒動" "|"; } > "$TD/10.tsv"
{ tl "$(t 700)" new "" "" "等 t9 回" herdr; tl "$(t 701)" act dev t2 "問 t9" "|"; tl "$(t 702)" wait dev t2 "ask:t9" "1|"
  tl "$(t 703)" reply "" m-test/t9 "回了，這是一句超過四十個字的回覆，看 kit 會不會在四十個字的地方切掉它，後面還有字" ""; } > "$TD/11.tsv"
{ tl "$(t 1300)" new dev t2 "重複的卡" ops; tl "$(t 1301)" take dev t2 "" ""; L="重跑 CI abc1234def，這次還是紅的，看起來是同一個測試在 Windows 上逾時，要再查一次為什麼會這樣子"   # (patrol: repeat, nudges in a row)
  tl "$(t 1302)" act dev t2 "$L 第 1 次" "|"; tl "$(t 1303)" reply dev t2 "$L 第 2 次！" ""; tl "$(t 1304)" fyi "" t2 "重跑 CI 9876543210，這次還是紅的，看起來是同一個測試在 Windows 上逾時，要再查一次為什麼會這樣子 3" ""
  tl "$(t 1305)" reply "" "" "巡邏：#13 提醒 dev 2 次都沒動（行動 #1 派了還沒動：x），請改派或決定" ""; tl "$(t 1306)" reply "" "" "巡邏：很久沒有動靜，現在卡在哪？" ""
  tl "$(t 1307)" notice "" "" "巡邏：很久沒有動靜，現在卡在哪？" ""; tl "$(t 1308)" act "" "" "短的" "|"; tl "$(t 1309)" act "" "" "短的" "|"; tl "$(t 1310)" act "" "" "短的" "|"; } > "$TD/13.tsv"
{ tl "$(t 1400)" new dev t2 "做完沒收的卡" ops; tl "$(t 1401)" take dev t2 "" ""; tl "$(t 1402)" act dev t2 "一件" "|"; tl "$(t 1403)" act dev t2 "兩件" "|"   # (patrol: autodone)
  tl "$(t 1404)" actdone dev t2 "一件" 1 "測過 #1"; tl "$(t 1405)" actdone dev t2 "兩件" 2 "這是很長的證明，超過六十個字的話會被切掉，看看會不會切在對的地方，後面還有更多字更多字更多字"; } > "$TD/14.tsv"
cp "$TD/2.tsv" "$TD/02.tsv"   # (not a card's name: left out)
pq() { local f="$PD/$1"; shift; printf '%s\n' "$@" > "$f"; }   # pq ID LINE... : a question file
pq dbw-9 "" "" /w "$(t 89)" "要你同意：寫正式資料庫" "1 2 x3" t2 dev 是 否 "${HT}sign" "${HT}say${HT}好" "${HT}in${HT}t2" "${HT}blocking"
pq accept-9 "" "" /w "$(t 90)" "驗收：大卡" "12 07" t2 dev 通過 要改 "${HT}default${HT}通過" "${HT}auto${HT}$(t 86400)" "${HT}page${HT}/x/驗收.html" "${HT}page${HT}mac:/y/z.htm" "${HT}page${HT}https://e.com/p/" "${HT}then${HT}合併"
pq fyi-9 "" "" "" "$(t 91)" "看一下 \"這個\"${HT}有 tab" "" "" dev "${HT}fyi" "${HT}step${HT}打開${HT}kit x${HT}${HT}/a/b.html" "${HT}step${HT}只有字" "${HT}check${HT}true" "${HT}checkres${HT}fail${HT}12${HT}還沒" "${HT}checkwhat${HT}看檔案"
pq goal-q "" "" "" "$(t 300)" "目標卡上的題" "" "" dev
pq dead-1 "x" 999999 "" "$(t 5)" "程式已經不在" "" "" ""
pq empty-1 "" "" "" "$(t 5)" "" "" "" dev
pq x.tmp "" "" "" "$(t 5)" "暫存" "" "" dev
pq nt-1 "" "" "" "$(t 95)" "機器的事" "" "" dev "${HT}notask${HT}整台的事" "${HT}say${HT}kit x" "${HT}in${HT}t7" "${HT}then${HT}會重開"
{ printf '%s\tdbw-1\t問\t是\th\tt2\tdev\t\tSIG\tphone\tjay\n' "$(t 100)"; printf '%s\tq2\t問二\t否\th\t\t\t\t\t\t\n' "$(t 200)"; printf 'bad\tline\n'; printf '%s\told\t很舊\t是\th\n' $((B0 - 90000)); } > "$C/decisions.log"
printf 'machine=rsm\n' > "$C/office.conf"
mkdir -p "$C/tabs/t2" "$C/tabs/t3" "$C/notes/channels"; printf 'agent\tdev\ntask\t10\n' > "$C/tabs/t2/tab.tsv"; printf 'agent\trev\n' > "$C/tabs/t3/tab.tsv"
{ tl "$(t 10)" say "" "" "可以了嗎" ""; tl "$(t 11)" deliver dev t2 sent 1; tl "$(t 12)" say "" "" "[#qt-app #3] 開工：x。分工：做後端（dev）" ""; tl "$(t 13)" deliver dev t2 sent 2
  tl "$(t 14)" say "" "" "第三個" ""; tl "$(t 15)" deliver rev t3 queued 3; tl "$(t 16)" say dev t2 "agent 說的" ""; tl "$(t 17)" deliver dev t2 sent 4
  tl "$(t 18)" reply dev t2 "回 1" 1; tl "$(t 19)" say "" "" "第六" ""; tl "$(t 20)" deliver "" t2 sent 6; tl "$(t 21)" nudge "" "" "" 6; } > "$C/notes/channels/qt-app.tsv"
{ tl "$(t 30)" say "" "" "ops 的問題" ""; tl "$(t 31)" deliver dev "" sent 1.0; } > "$C/notes/channels/ops.tsv"; cp "$C/notes/channels/ops.tsv" "$C/notes/channels/Bad.tsv"
{ tl "$(t 800)" new "" "" "開會的卡" ops; tl "$(t 801)" take dev t2 "" ""; tl "$(t 802)" meet "" t2 "要不要改" "dev,qa"; tl "$(t 803)" act dev t2 "看 wait 的" "|"
  tl "$(t 804)" act dev t2 "等 X" "|"; tl "$(t 805)" wait dev t2 "ask:gone-x" "2|"; tl "$(t 806)" act rev t3 "等 t3 回" "|"; tl "$(t 807)" wait rev t3 "act:5#1" "3|$(t 900)"
  tl "$(t 808)" met "" "" "好了" "3|done"; tl "$(t 809)" act "" "" "給 rev" "|rev"; tl "$(t 810)" wait "" "" "ask:dbw-9" "4|"; tl "$(t 811)" prog "" "" "撤了" "4|withdrawn"; } > "$TD/12.tsv"

FX="$T/fakedate:$PATH"
nd=0; nc=0
kb() { cd "$T" && AGENTKIT_CONFIG=$C KIT_RS=$( [ "$3" = channel ] && echo "$RS" || echo off) KIT_RS_NOW=$2 TZ=$1 PATH=$FX "$KIT" "${@:3}" 2>/dev/null; echo .; }   # (bash's side: gold; kit channel: its bash went, #357: made again by kit-rs)
cmpk() { # cmpk TZ NOW ARGS... : bash's kit and kit-rs, the same bytes
    local a b
    a=$(gold kb "$@")
    b=$(cd "$T" && AGENTKIT_CONFIG=$C KIT_RS_NOW=$2 TZ=$1 PATH=$FX "$RS" "${@:3}" 2>/dev/null; echo .)
    nc=$((nc + 1)); [ "$a" = "$b" ] && return 0
    nd=$((nd + 1)); echo "  differs ($1, now $2): kit ${*:3}"; RA=$a; RB=$b; check_diff RA RB
}
RG="$HERE/sh/rs-gold.txt"; : > "$T/gold"; KH=$(hostname -s 2>/dev/null || uname -n)   # (this machine's name: "H")
goldk() { # goldk TZ NOW ARGS... : kit-rs's bytes for kit ARGS, their sha256 a line in $T/gold (checked against tests/sh/rs-gold.txt:
    # what bash printed, the same bytes then; KIT_RS_GOLD=make: written there)
    # (KIT_RS_AS_BASH: bash's bytes, none of what kit-rs has that bash never had: stopcheck --json's asked, #341)
    local o h; o=$(cd "$T" && AGENTKIT_CONFIG=$C KIT_RS_AS_BASH=1 KIT_RS_NOW=$2 TZ=$1 PATH=$FX "$RS" "${@:3}" 2>/dev/null; echo ".$?"); o=${o//$T/T}   # (T: this run's folder)
    # (a card's level, #355: kit-rs's, bash never had it: taken out, the rest against bash's)
    h=$(printf '%s' "$o" | KH=$KH perl -0777 -pe 's/(?<![A-Za-z0-9.-])\Q$ENV{KH}\E(?![A-Za-z0-9.-])/H/g; s/, "level": "(緊急|優先|一般|不急)"//g' | { sha256sum 2>/dev/null || shasum -a 256; } | cut -c1-64)
    printf '%s %s tab=%s %s\t%s\n' "$1" "$(($2 - B0))" "${KIT_TAB-}" "${*:3}" "$h" >> "$T/gold"
}
u8() { python3 -c 'import sys; sys.stdout.buffer.write(sys.stdin.buffer.read().decode("utf-8", "replace").encode())'; }   # (bytes no UTF-8: U+FFFD, as kit-rs's JSON, #152)
cmps() { # cmps TZ NOW ARGS... : kit status ARGS, bash alone and with kit-rs's tasks and pending, the same bytes (bash's bad bytes as kit-rs's U+FFFD)
    local a b
    a=$(gold kb "$1" "$2" status "${@:3}" | u8)
    b=$(cd "$T" && AGENTKIT_CONFIG=$C KIT_RS=$RS KIT_RS_NOW=$2 TZ=$1 PATH=$FX "$KIT" status "${@:3}" 2>/dev/null; echo .)
    nc=$((nc + 1)); [ "$a" = "$b" ] && return 0
    nd=$((nd + 1)); echo "  differs ($1, now $2): kit status ${*:3}"; RA=$a; RB=$b; check_diff RA RB
}
for z in Asia/Taipei UTC America/Los_Angeles; do
    for n in 100 4000 7300 90000 400000; do
        now=$((B0 + n))
        goldk "$z" $now pending --json
        goldk "$z" $now pending
        goldk "$z" $now task list --json; goldk "$z" $now task list --json --all; goldk "$z" $now task list
        goldk "$z" $now task list --json --find 第五; goldk "$z" $now task list --json --state review; goldk "$z" $now task list --json --since 2h
        for c in 1 2 3 4 5 7 10 11; do goldk "$z" $now task show $c --json; done
        cmps "$z" $now --json --fields tasks,pending; cmps "$z" $now --json --fields tasks --lite
        for tb in t2 t3 m-test/t9; do KIT_TAB=$tb KIT_AGENT=dev9 goldk "$z" $now task stopcheck; KIT_TAB=$tb goldk "$z" $now task stopcheck --json; done
        HC_TERMINAL_ID= KIT_TAB= KIT_TAB_PARENTS=0 goldk "$z" $now task stopcheck --json
    done
done
[ "${KIT_RS_GOLD:-}" != make ] || cp "$T/gold" "$RG"
ng=$(wc -l < "$T/gold" | tr -d ' '); gd=$(diff "$RG" "$T/gold" 2>&1 | grep '^[<>]' | head -n 10)
echo "kit-rs: fixed time: $nc compared, $nd differ; $ng against the bytes bash printed"
check "fixed time, 3 time zones: task list, show, pending (--json and the list), stopcheck: kit-rs the bytes bash printed (rs-gold.txt, $ng); status's tasks and pending: the same as bash ($nc compared, $nd differ)" '[ $nd = 0 ] && [ $nc = 30 ] && [ "$ng" -gt 300 ] && [ -f "$RG" ] && [ -z "$gd" ]'
# kit office patrol and mine (#291: kit-rs's patrol and autodone of the cards): on two copies, bash's reads (KIT_RS_CHECK: bash's
# printed, kit-rs's compared; its kit task, kit pending: kit-rs's) and kit-rs's, the same output and the same files after (a down
# window: the patrol beat long ago)
cmpp() { # cmpp TZ NOW ARGS... : kit ARGS on two copies of the state (KIT_RS_AS_BASH: kit-rs's cards as bash's, none of what
    # bash never had: the patrol's tab gone to the supervisor, a question waiting for jay, #341)
    local a b
    rm -rf "$T/pa" "$T/pb"; cp -R "$C" "$T/pa"; cp -R "$C" "$T/pb"
    a=$(cd "$T" && AGENTKIT_CONFIG=$T/pa KIT_RS=$RS KIT_RS_AS_BASH=1 KIT_RS_CHECK=1 KIT_RS_NOW=$2 TZ=$1 PATH=$FX "$KIT" "${@:3}" 2>&1; echo ".$?"); a=${a//$T\/pa/X}
    b=$(cd "$T" && AGENTKIT_CONFIG=$T/pb KIT_RS=$RS KIT_RS_AS_BASH=1 KIT_RS_NOW=$2 TZ=$1 PATH=$FX "$KIT" "${@:3}" 2>&1; echo ".$?"); b=${b//$T\/pb/X}
    nc=$((nc + 1)); [ "$a" = "$b" ] && diff -r "$T/pa" "$T/pb" >/dev/null && return 0
    nd=$((nd + 1)); echo "  differs ($1, now $2): kit ${*:3}"; diff -r "$T/pa" "$T/pb" | head -n 10; RA=$a; RB=$b; check_diff RA RB
}
nd=0; nc=0; printf '%s\n' $((B0 + 50)) > "$C/patrol.beat"
for z in Asia/Taipei UTC; do
    for n in 100 4000 7300 90000; do
        cmpp "$z" $((B0 + n)) office patrol --json; cmpp "$z" $((B0 + n)) office patrol; cmpp "$z" $((B0 + n)) office patrol --json --idle 1
        cmpp "$z" $((B0 + n)) office patrol --nudge; cmpp "$z" $((B0 + n)) office patrol --json --nudge --idle 1   # (kit-rs's parts that write, rs_did)
        cmpp "$z" $((B0 + n)) office mine --json
    done
done
rm -f "$C/patrol.beat" "$C/down.tsv"
check "kit office patrol (--nudge too), mine: with kit-rs's cards and parts the same output and files as bash alone ($nc compared, $nd differ)" '[ $nd = 0 ] && [ $nc = 48 ]'
# kit office mine in kit-rs (#291): a red run a repo (the newest finished, a day back), a tab's reply after an answer from the
# App, one cleared, --cleared, --clear (a bad id, none, --json before it), a --default whose time came (90000: answered, quiet) all
# kit-rs's; a word it does not take: kit-rs says 3, bash says how to use it
{ tl "$(t 60)" ci abc1234def5678 fail "#12 CI 紅（abc1234）：② Unit 2/2 沒過" repo1 app-ci; tl "$(t 61)" ci k2 ok "綠" repo2 app-ci
  tl "$(t 62)" ci k3 fail "沒有冒號" "" sender9; tl "$(t 63)" ci k4 fail "又紅：\"x\"" repo3 app-ci; tl "$(t 64)" deploy x ok y "" ""; } > "$TD/events.tsv"
cp "$C/decisions.log" "$T/dec.keep"; printf '%s\tdbw-9\t問\t是\th\tt2\tdev\t\t\tdesktop\tjay\n' "$(t 40)" >> "$C/decisions.log"
printf '%s\tt2\tci:k3\n' "$(t 70)" > "$TD/mine-cleared.tsv"
nd=0; nc=0; printf '%s\n' $((B0 + 50)) > "$C/patrol.beat"
for z in Asia/Taipei UTC; do
    for n in 100 4000 90000; do
        for a in "--json" "" "--cleared" "--cleared --json"; do cmpp "$z" $((B0 + n)) office mine $a; done
    done
done
cmpp UTC $((B0 + 100)) office mine --clear ci:k2; cmpp UTC $((B0 + 100)) office mine --json --frob
cmpp UTC $((B0 + 100)) office mine --json --clear ask:q1; cmpp UTC $((B0 + 100)) office mine --clear "a b"; cmpp UTC $((B0 + 100)) office mine --clear
cmpp UTC $((B0 + 100)) office mine --clear "$(printf 'x%.0s' $(seq 81))" --json; QUIET=1 cmpp UTC $((B0 + 100)) office mine --clear ci:k4
rm -f "$C/patrol.beat" "$C/down.tsv" "$TD/events.tsv" "$TD/mine-cleared.tsv"; cp "$T/dec.keep" "$C/decisions.log"
check "kit office mine (kit-rs): the same output and files as bash alone, the list, --json, --cleared, --clear ($nc compared, $nd differ)" '[ $nd = 0 ] && [ $nc = 31 ]'
# kit channel list in kit-rs (#291): office.conf's channels (a key twice: the first; CR; a bad name not one) and the cards'
cp "$C/office.conf" "$T/office.keep2"
printf 'channel.qt-app.repos=qt-app,herdr-jay\nchannel.qt-app.agents=dev,t3\r\nchannel.ops.agents=rev,,dev\nchannel.ops.lead=t2\nchannel.qt-app.repos=again\nchannel.Bad.repos=x\nchannel.empty.lead=\nchannel.q"x.repos=a\\b\nboss=rev\n' >> "$C/office.conf"
nd=0; nc=0
for a in "" "--json" "--agent dev" "--json --agent rev" "--agent m-test/t9 --json" "--agent Bad"; do cmpk UTC $((B0 + 4000)) channel list $a; done
cmps UTC $((B0 + 4000)) --json --fields channels; cmps UTC $((B0 + 4000)) --json --fields tasks,channels
{ tl "$(t 22)" say dev t2 "附檔的 \"x\"" "/a/b/c.png$(printf '\037')C:\\x\\y.txt" t9; tl "$(t 23)" say "" t2 "[#qt-app #3] 開工：做。分工：dev 做" ""
  tl "$(t 24)" reply "" "" "回 1.5" 1.5; tl "$(t 25)" deliver dev t2 failed 7; } >> "$C/notes/channels/qt-app.tsv"
for n in 30 4000 90000; do for c in qt-app ops empty none; do cmpk UTC $((B0 + n)) channel show $c --json; cmpk UTC $((B0 + n)) channel show $c; done; done
cmpk UTC $((B0 + 4000)) channel show qt-app --limit 2 --json; cmpk UTC $((B0 + 4000)) channel show qt-app --limit 0; cmpk UTC $((B0 + 4000)) channel show qt-app --limit x
cp "$T/office.keep2" "$C/office.conf"; cmpk UTC $((B0 + 4000)) channel list --json; cmpk UTC $((B0 + 4000)) channel list
check "kit channel list, show (kit-rs), kit status's channels: the same bytes as bash ($nc compared, $nd differ)" '[ $nd = 0 ] && [ $nc = 37 ]'
# kit tab list in kit-rs (#291): the tabs kit opened, live or not (kill -0), items; KIT_VERSION and KIT_API read from unix/kit
TC="$T/tabconf"; mkdir -p "$TC/tabs/t2" "$TC/tabs/t10" "$TC/tabs/home" "$TC/tabs/.x" "$TC/tabs/a b"; : > "$TC/machine.yaml"
printf 'tool\tclaude\nagent\tdev\ndir\t/w/a "q"\nmade\t1796700000\npid\t%s\nitem\trule\tr1\tagent\nitem\tskill\ts1\ttab\nagent\tother\n' $$ > "$TC/tabs/t2/tab.tsv"
printf 'tool\tcodex\npid\t999999\n' > "$TC/tabs/t10/tab.tsv"; printf 'tool\tomp\n' > "$TC/tabs/a b/tab.tsv"; printf 'tool\tx\n' > "$TC/tabs/.x/tab.tsv"
nd=0; nc=0
for a in "" "--json" "--bogus" "t2"; do
    x=$(gold @tab eval 'cd "$T" && AGENTKIT_CONFIG=$TC KIT_RS=off "$KIT" tab list $a 2>&1; echo ".$?"'); y=$(cd "$T" && AGENTKIT_CONFIG=$TC KIT_RS=$RS "$KIT" tab list $a 2>&1; echo ".$?")
    nc=$((nc + 1)); [ "$x" = "$y" ] || { nd=$((nd + 1)); echo "  differs: kit tab list $a"; RA=$x; RB=$y; check_diff RA RB; }
done
x=$(gold @tab eval 'cd "$T" && AGENTKIT_CONFIG=$TC KIT_RS=off "$KIT" tab list --json'); y=$(cd "$T" && AGENTKIT_CONFIG=$TC KIT_RS_SH=$KIT "$RS" tab list --json); nc=$((nc + 1)); [ "$x" = "$y" ] || nd=$((nd + 1))
rm "$TC/machine.yaml"; x=$(gold @tab eval 'cd "$T" && AGENTKIT_CONFIG=$TC KIT_RS=off "$KIT" tab list --json 2>&1'); y=$(cd "$T" && AGENTKIT_CONFIG=$TC KIT_RS=$RS "$KIT" tab list --json 2>&1); nc=$((nc + 1)); [ "$x" = "$y" ] || nd=$((nd + 1))
check "kit tab list (kit-rs): the same bytes as bash ($nc compared, $nd differ)" '[ $nd = 0 ] && [ $nc = 6 ]'
o=$(cd "$T" && AGENTKIT_CONFIG=$C TZ=UTC KIT_RS_NOW=$((B0 + 4000)) "$RS" task show 11 --json)
check "kit-rs: cut UTF-8 kept, bad bytes U+FFFD in --json (#152: strict UTF-8), the stuck line with the reply's time here" 'printf "%s" "$o" | grep -qF "等 t9 回（dev，t9 $(TZ=UTC date -r $((B0 + 703)) +%H:%M 2>/dev/null || TZ=UTC date -d @$((B0 + 703)) +%H:%M) 回了：" && AGENTKIT_CONFIG=$C "$RS" task show 5 --json | grep -qF "\"text\": \"�� bad bytes �\"" && ! LC_ALL=C grep -q "$(printf "\377")" <(AGENTKIT_CONFIG=$C "$RS" task show 5 --json)'
o=$(AGENTKIT_CONFIG=$C "$RS" task show 99 --json 2>/dev/null); r=$?
e=$(AGENTKIT_CONFIG=$C "$RS" task frob 2>&1 >/dev/null); r2=$?
check "kit-rs: no such card, a word kit task does not take: bash's words, exit 1" '[ $r = 1 ] && [ "$o" = "{\"error\": {\"code\": \"not_found\", \"message\": \"沒有任務 #99（打 kit task list 看有哪些）\"}}" ] && [ $r2 = 1 ] && [ "$e" = "kit: $(cat "$RSD/src/task_use.txt")" ]'

# ---------- kit compact, ci-template, usage, place, decisions verify: kit-rs first (unix/kit's top), the bytes bash prints and writes ----------
# The same state twice: bash alone, then kit-rs through unix/kit (a wrapper logs its exit codes; 3: bash did it). Out, err, exit
# code and the folder compared. No omp, no herdr-sign on PATH (usage: omp's numbers asked again in the background; decisions: openssl)
RR="$T/rrest"; mkdir -p "$RR/conf/ctx" "$RR/home" "$RR/w"
NOX=$(printf '%s\n' "$PATH" | tr : '\n' | while IFS= read -r d; do [ -x "$d/omp" ] || [ -x "$d/herdr-sign" ] || printf '%s:' "$d"; done)
printf '#!/bin/sh\n"%s" "$@"; s=$?\n[ "$1" = --commit ] || echo "$s $1" >> "%s"\nexit $s\n' "$RS" "$T/rr.log" > "$T/rrw"; chmod +x "$T/rrw"; : > "$T/rr.log"
cmpr() { # cmpr [VAR=X...] -- ARGS... : kit ARGS in $RR/w by kit-rs, and what bash did there (gold; its bash went, #357: made again by kit-rs)
    local e=() a b ta; while [ "$1" != -- ]; do e+=("$1"); shift; done; shift; local args=("$@")
    rm -rf "$T/ra" "$T/rb"; cp -Rp "$RR" "$T/ra"; cp -Rp "$RR" "$T/rb"
    a=$(gold @rr eval 'cd "$T/ra/w" && env ${e[@]+"${e[@]}"} HOME=$T/ra/home AGENTKIT_CONFIG=$T/ra/conf KIT_RS=$RS KIT_RS_NOW=$((B0 + 5000)) PATH="$T/fakedate:$NOX" "$KIT" "${args[@]}" 2>&1; echo ".$?"'); a=${a//$T\/ra/X}; ta=$(gold gtree "$T/ra")
    b=$(cd "$T/rb/w" && env ${e[@]+"${e[@]}"} HOME=$T/rb/home AGENTKIT_CONFIG=$T/rb/conf KIT_RS=$T/rrw KIT_RS_NOW=$((B0 + 5000)) PATH="$T/fakedate:$NOX" "$KIT" "$@" 2>&1; echo ".$?"); b=${b//$T\/rb/X}
    nc=$((nc + 1)); [ "$a" = "$b" ] && [ "$ta" = "$(gtree "$T/rb")" ] && return 0
    [ -z "${CMPR_PINNED:-}" ] || { echo "  not compared (this machine pins $PINF: kit-rs verifies with that key, the gold has none): kit $*"; return 0; }
    nd=$((nd + 1)); echo "  differs: kit $*"; diff <(printf '%s\n' "$ta") <(gtree "$T/rb") | head -n 10; RA=$a; RB=$b; check_diff RA RB
}
# decisions verify with no --pub: a machine with root's pinned key (home) verifies with it, the gold was made with none; still run
# (each one's gold in its turn), not counted there. No variable to point kit elsewhere: that would let anyone step round the pin
PINF=/etc/herdr/decision-sign.pub; PIN=; [ ! -f "$PINF" ] || PIN=1
nc=0; nd=0
{ printf 't7\tsent\t%s\n' $((B0 + 4000)); printf 'old\tdone\t%s\n' $((B0 + 1000)); printf '\nshort\tx\n'; printf 'm-test/t5\tqueued\t%s\n' $((B0 + 3300)); printf 'edge\tdone\t%s\r\n' $((B0 + 3200)); printf 'last\tqueued\t%s' $((B0 + 4900)); } > "$RR/conf/compact.tsv"
for a in "t7 queued" "m-test/t5 clear" "new done" "t9 clear" "t7 sent extra" "t7" "t7 bogus" "a\"b done" "a\\b done" "5 done"; do cmpr -- compact $a; done
cmpr -- compact "" done; cmpr -- compact "a b" done; cmpr -- compact "$(printf 'a\tb')" done
rm -f "$RR/conf/compact.tsv"; cmpr -- compact t7 queued; rm -rf "$RR/conf"; cmpr -- compact t7 done; mkdir -p "$RR/conf/ctx"
mkdir -p "$RR/conf/compact.tsv"; ( cd "$RR/w" && AGENTKIT_CONFIG=$RR/conf "$RS" compact t7 done >/dev/null 2>&1; echo $? > "$T/rr.dir" ); rmdir "$RR/conf/compact.tsv"
cmpr -- ci-template; cmpr -- ci-template "" x; cmpr -- ci-template out/sub/ci.yaml; cmpr QUIET=1 -- ci-template ci.yaml; cmpr -- ci-template -x
: > "$RR/w/there.yaml"; cmpr -- ci-template there.yaml; rm -f "$RR/w/there.yaml"
cmpr -- place; cmpr -- place --json; cmpr -- place x --json y; cmpr QUIET=1 -- place ag
cmpr -- usage; cmpr -- usage --json; cmpr -- usage --json x; cmpr -- usage x
printf '{"five_hour": 12}\nsecond line\n' > "$RR/conf/ctx/claude-usage.json"; cmpr -- usage
CS="$RR/home/.codex/sessions/2026/12/10"; mkdir -p "$CS" "$RR/home/.codex/sessions/2026/11/01"
tz() { touch -t "$(/bin/date -d "@$1" +%Y%m%d%H%M.%S 2>/dev/null || /bin/date -r "$1" +%Y%m%d%H%M.%S)" "$2"; }
RL='{"type":"event_msg","payload":{"info":null,"rate_limits":{"primary":{"used_percent":12.5,"window_minutes":300,"resets_at":1796703600},"secondary":{"used_percent":3.49,"window_minutes":10080,"resets_at":1797000000}}}}'
{ echo "$RL"; echo '{"rate_limits":{"primary":{"used_percent":99}},"used_percent":1}'; echo '{"type":"x"}'; } > "$CS/rollout-new.jsonl"
echo '{"rate_limits":{"primary":{"used_percent":50.0}},"x":"used_percent"}' > "$CS/rollout-old.jsonl"; tz $(( $(/bin/date +%s) - 7200 )) "$CS/rollout-old.jsonl"
echo "$RL" > "$RR/home/.codex/sessions/2026/11/01/rollout-gone.jsonl"; tz $(( $(/bin/date +%s) - 10 * 86400 )) "$RR/home/.codex/sessions/2026/11/01/rollout-gone.jsonl"
cmpr -- usage
printf '%s\n' "$RL" '{"rate_limits":{"primary":{"window_minutes":5,"used_percent":.},"secondary":{"used_percent":"7"}},"used_percent":0}' > "$CS/rollout-new.jsonl"; cmpr -- usage
{ echo "$RL"; head -c 1100000 /dev/zero | tr '\0' 'y'; echo; } > "$CS/rollout-new.jsonl"; cmpr -- usage
{ head -c 1100000 /dev/zero | tr '\0' 'y'; echo "$RL"; } > "$CS/rollout-new.jsonl"; cmpr -- usage
mkdir -p "$RR/home/.omp"; printf '{"anthropic": {"at": 1, "windows": []}}\n' > "$RR/conf/ctx/omp-usage.json"; cmpr -- usage
tz $(( $(/bin/date +%s) - 900 )) "$RR/conf/ctx/omp-usage.json"; ( cd "$RR/w" && HOME=$RR/home AGENTKIT_CONFIG=$RR/conf PATH="$NOX" "$RS" usage > "$T/rr.omp" 2>&1; echo $? >> "$T/rr.omp" )
for i in $(seq 40); do [ -z "$(find "$RR/conf/ctx/omp-usage.json" -mmin +5)" ] && [ ! -d "$RR/conf/ctx/omp-usage.lock" ] && break; sleep 0.25; done; cp "$RR/conf/ctx/omp-usage.json" "$T/rr.omp2"   # (asked again in the background: no omp here)
rm -rf "$RR/home/.omp" "$RR/conf/ctx/omp-usage.json"
if command -v openssl >/dev/null; then
    openssl ecparam -name prime256v1 -genkey -noout -out "$T/rk.pem" 2>/dev/null
    rpub=$(openssl ec -in "$T/rk.pem" -pubout -outform DER 2>/dev/null | tail -c 65 | openssl base64 -A)
    other=$(openssl ecparam -name prime256v1 -genkey -noout 2>/dev/null | openssl ec -pubout -outform DER 2>/dev/null | tail -c 65 | openssl base64 -A)
    GSUB+=(PUB "$rpub" OTHER "$other")   # (new keys each run: as @PUB@, @OTHER@ in the gold)
    rsg() { printf 'herdr-decision-v1\n%s\n%s\n%s\n%s\n%s\n%s' "$@" | openssl dgst -sha256 -sign "$T/rk.pem" | openssl base64 -A; }
    DL="$RR/conf/decisions.log"
    { printf '%s\ts1\t要你同意：買 100 股\t買\tmac1\tt7\t\t-\t%s\tterminal\t\n' $((B0 + 100)) "$(rsg s1 - "要你同意：買 100 股" 買 $((B0 + 100)) mac1)"
      printf '%s\ts2\t換金鑰 "引號" \\ 反斜線\t好\tmac1\t\t\t12\t%s\tterminal\t\n' $((B0 + 200)) "$(rsg s2 12 '換金鑰 "引號" \ 反斜線' 好 $((B0 + 200)) mac1)"
      printf '%s\ts3\t改過的\t不買\tmac1\t\t\t-\t%s\tterminal\t\n' $((B0 + 300)) "$(rsg s3 - 改過的 買 $((B0 + 300)) mac1)"
      printf '%s\ts4\t沒簽的\t下\tphone\t\t\t-\t\n' $((B0 - 90000))
      printf '%s\tq1\t沒要簽\t好\tbox\tt7\tdev\t\t\tdesktop\t\n' $((B0 + 400))
      printf '\ts5\t沒時間\t好\tbox\t\t\t-\tAAAA\n'; printf 'short\tline\n'; printf '%s\ts6\t壞簽章\t好\tmac1\t\t\t-\tAAAA\r\n' $((B0 + 4990)); } > "$DL"
    printf '%s\r\n\n %s\n' "$other" "$rpub" > "$RR/w/two.pub"; i=0
    for g in $(cut -f9 "$DL" | grep '.\{20\}'); do i=$((i + 1)); GSUB+=(SIG$i "$g"); done   # (signed again each run: @SIGn@ in the gold)
    o=$(cd "$RR/w" && HOME=$RR/home AGENTKIT_CONFIG=$RR/conf KIT_RS_NOW=$((B0 + 5000)) PATH=$NOX "$RS" decisions verify --pub "$rpub" --json 2>/dev/null)
    check "kit-rs decisions verify (openssl): two good, one changed, made-up and unsigned ones bad or missing" 'printf "%s" "$o" | grep -q "^{\"pinned\": false, \"checked\": 5, \"ok\": 2, \"bad\": \[{\"id\": \"s3\", .*\"why\": \"bad\"}, {\"id\": \"s4\", .*\"why\": \"missing\"}, {\"id\": \"s6\", .*\"why\": \"bad\"}\]}$"'
    for a in "--pub $rpub" "--pub $rpub --json" "--json --pub @two.pub" "--pub @two.pub" "--pub $other --json" "--pub @nope.pub --json" "--pub abc --json" "--pub" "--pub --json" "--frob" "--json --frob"; do cmpr -- decisions verify $a; done
    cmpr -- decisions; cmpr -- decisions --json; CMPR_PINNED=$PIN cmpr -- decisions verify --pub " " --json; cmpr -- decisions verify --pub "$rpub $other"; CMPR_PINNED=$PIN cmpr -- decisions verify --pub "$(printf '\n\n')"
    CMPR_PINNED=$PIN cmpr -- decisions verify --json; mkdir -p "$RR/home/.config/herdr-app/sign"; echo "$rpub" > "$RR/home/.config/herdr-app/sign/pub.txt"; CMPR_PINNED=$PIN cmpr -- decisions verify; CMPR_PINNED=$PIN cmpr -- decisions verify --json
    rm -rf "$RR/home/.config/herdr-app"
    mv "$DL" "$T/dl.keep"; cmpr -- decisions verify --pub "$rpub"; head -n 1 "$T/dl.keep" > "$DL"; cmpr -- decisions verify --pub "$rpub" --json
    a=$(PATH=/nowhere AGENTKIT_CONFIG=$RR/conf "$RS" decisions verify --pub "$rpub" --json 2>&1; echo ".$?"); b=$(gold @rr eval 'PATH=/nowhere AGENTKIT_CONFIG=$RR/conf "$RS" decisions verify --pub "$rpub" --json 2>&1; echo ".$?"')
    check "kit-rs decisions verify with nothing to verify with: bash's no-verifier, byte for byte" '[ "$a" = "$b" ] && printf "%s" "$a" | grep -q "no-verifier"'
    printf '0123\ts8\t八進位\t好\tmac1\t\t\t-\tAAAA\n12345678901234567890123\ts9\t太長\t好\tmac1\t\t\t-\t\n00\ts10\t零\t好\tmac1\t\t\t-\tAAAA\n' >> "$DL"   # (bash's $(( )): octal, wrapped past 64 bits; kit-rs's)
    cmpr -- decisions verify --pub "$rpub"; cmpr -- decisions verify --pub "$rpub" --json
    printf '0%s\ts7\t零開頭\t好\tmac1\t\t\t-\tAAAA\n' $((B0 + 1)) >> "$DL"; cmpr -- decisions verify --pub "$rpub"
fi
check "kit compact, ci-template, usage, place, decisions verify: kit-rs the same out, err, exit code and files as bash ($nc compared, $nd differ)" '[ $nd = 0 ] && [ $nc -ge 30 ]'
check "kit-rs did them all itself ($(wc -l < "$T/rr.log" | tr -d ' ') runs, none given back)" '[ "$(wc -l < "$T/rr.log")" -ge 30 ] && ! grep -q "^3 " "$T/rr.log"'
check "kit compact: compact.tsv a folder: said, exit 1; kit usage: omp's numbers 15 minutes old printed, asked again in the background (no answer: kept)" '[ "$(cat "$T/rr.dir")" = 1 ] && [ "$(tail -n 1 "$T/rr.omp")" = 0 ] && grep -qF "\"omp\": {\"anthropic\": {\"at\": 1, \"windows\": []}}}" "$T/rr.omp" && grep -qF "\"at\": 1" "$T/rr.omp2"'

# ---------- the switch in unix/kit: kit-rs of this commit only; KIT_RS=off; KIT_RS_CHECK (kit tab list: still bash's too) ----------
SWC="$T/swconf"; mkdir -p "$SWC/tabs/t2"; : > "$SWC/machine.yaml"; printf 'tool\tclaude\nagent\tdev\npid\t0\n' > "$SWC/tabs/t2/tab.tsv"
a=$(AGENTKIT_CONFIG=$SWC KIT_RS=$RS KIT_RS_CHECK=1 KIT_RS_CHECK_LOG=$T/one.log "$KIT" tab list --json 2>"$T/one.err")
check "KIT_RS_CHECK=1: both ran, the same, said in the log" '[ -n "$a" ] && grep -q "^same${HT}kit tab list --json" "$T/one.log" && [ ! -s "$T/one.err" ]'
printf '#!/bin/sh\n[ "$1" = --commit ] && { echo 0000000; exit 0; }\necho "{\\"tasks\\": [\\"wrong\\"]}"\n' > "$T/oldrs"; chmod +x "$T/oldrs"
a=$(AGENTKIT_CONFIG=$SWC KIT_RS=$T/oldrs "$KIT" tab list --json 2>/dev/null); b=$(AGENTKIT_CONFIG=$SWC KIT_RS=off "$KIT" tab list --json 2>/dev/null)
check "a kit-rs of another commit: not used (bash)" '[ "$a" = "$b" ] && ! printf "%s" "$a" | grep -q wrong'
printf '#!/bin/sh\n[ "$1" = --commit ] && { echo %s; exit 0; }\necho "{\\"tasks\\": [\\"wrong\\"]}"\n' "$REV" > "$T/badrs"; chmod +x "$T/badrs"
a=$(AGENTKIT_CONFIG=$SWC KIT_RS=$T/badrs KIT_RS_CHECK=1 KIT_RS_CHECK_LOG=$T/bad.log "$KIT" tab list --json 2>"$T/bad.err")
check "KIT_RS_CHECK=1: a difference said on stderr and in the log; bash's printed" '[ "$a" = "$b" ] && grep -q "not the same as bash" "$T/bad.err" && grep -q "^DIFF" "$T/bad.log"'
# kit task, kit pending: kit-rs's only (#291, their bash went): none of this commit (another one, KIT_RS=off), or one that says 3
printf '#!/bin/sh\n[ "$1" = --commit ] && { echo %s; exit 0; }\nexit 3\n' "$REV" > "$T/rs3"; chmod +x "$T/rs3"
x=$(AGENTKIT_CONFIG=$C KIT_RS=$T/oldrs "$KIT" task list 2>&1; echo ".$?"); y=$(AGENTKIT_CONFIG=$C KIT_RS=off "$KIT" pending 2>&1; echo ".$?")
z=$(AGENTKIT_CONFIG=$C KIT_RS=off KIT_TAB=t2 "$KIT" task stopcheck 2>&1; echo ".$?"); j=$(AGENTKIT_CONFIG=$C KIT_RS=off "$KIT" pending --json 2>/dev/null; echo ".$?")
w=$(AGENTKIT_CONFIG=$C KIT_RS=$T/rs3 KIT_TAB=t2 "$KIT" task say 1 x 2>&1; echo ".$?")
check "kit task, kit pending with no kit-rs of this commit: kit self-update said, exit 1 (--json: the error as JSON too); kit-rs said 3: said so" '[ "$x" = "$(printf "kit: 這台沒有新版 kit（kit-rs），先跑 kit self-update；還是不行就找 kit 的負責格\n.1")" ] && [ "$y" = "$x" ] && [ "$z" = "$x" ] && [ "$j" = "$(printf "{\"error\": {\"code\": \"no-kit-rs\", \"message\": \"這台沒有新版 kit（kit-rs），先跑 kit self-update；還是不行就找 kit 的負責格\"}}\n.1")" ] && [ "$w" = "$(printf "kit: kit-rs 沒做 kit task say（它退回給 bash，bash 版已經拿掉了）：先跑 kit self-update；還是不行就找 kit 的負責格\n.1")" ]'
# (#357) the ones whose bash went after: the same words, nothing written; the status line says it (exit 0)
g0=$(gtree "$C"); nw=""; for a in "event on x done" "subagent-hook" "channel set zz --agent dev" "channel join ops --agent dev" "channel leave ops --agent dev" "channel reply ops 1 x" "channel say ops x" "channel list" "channel show ops" "channel" "agents" "agents --open" "agent dev add rule x" "agent dev delete" "describe --todo" "describe rule x y" "new rule x" "tools" "approve x y" "export-self x" "install-tool node" "diff x --from y" "update x --from y" "collect x" "uninstall"; do
    w=$(AGENTKIT_CONFIG=$C KIT_RS=off KIT_TAB=t2 "$KIT" $a 2>&1 </dev/null; echo ".$?"); [ "$w" = "$x" ] || nw="$nw [$a: $w]"; done
w=$(AGENTKIT_CONFIG=$C KIT_RS=off "$KIT" statusline 2>&1 </dev/null; echo ".$?")
check "kit event, subagent-hook, kit channel with no kit-rs: kit self-update said, exit 1, nothing written; statusline: said in the line${nw}" '[ -z "$nw" ] && [ "$(gtree "$C")" = "$g0" ] && [ "$w" = "$(printf "kit：這台沒有新版 kit（kit-rs），先跑 kit self-update\n.0")" ]'
# the words kit channel does not take: kit-rs says them itself (bash's before)
nw=""; while IFS='|' read -r a m; do w=$(AGENTKIT_CONFIG=$C KIT_RS=$RS KIT_TAB=t2 "$KIT" $a 2>/dev/null; echo ".$?"); case $w in "{\"error\": {\"code\": \"usage\", \"message\": \"$m"*.1) ;; *) nw="$nw [$a: $w]";; esac; done <<'EOF'
channel reply --json|用法：kit channel list
channel reply ops 1 --json|用法：kit channel list
channel reply ops 1 x --frob --json|用法：kit channel list
channel reply Bad 1 x --json|頻道名稱只能有小寫英文字母、數字、-：Bad
channel frob --json|用法：kit channel list
channel list x --json|用法：kit channel list
channel list --json --agent .x|agent 只能是 agent 名稱、格子或 機器/格子：.x
channel show --json|用法：kit channel list
channel show a b --json|用法：kit channel list
channel show Bad --json|頻道名稱只能有小寫英文字母、數字、-：Bad
channel show ops --json --limit x|--limit 只能是數字：x
channel show ops --json --limit 1234567|--limit 太大：1234567
EOF
w=$(AGENTKIT_CONFIG=$C KIT_RS=$RS KIT_TAB=t2 "$KIT" channel reply ops 1 "  " 2>&1; echo ".$?"); case $w in "kit: 用法：kit channel list"*.1) ;; *) nw="$nw [blank: $w]";; esac
check "kit channel by kit-rs: words it does not take: usage (JSON too), exit 1, nothing written${nw}" '[ -z "$nw" ] && [ "$(gtree "$C")" = "$g0" ]'
# kit task check-commit (git's commit-msg hook): kit-rs not there or broken (it dies): a warning, the commit let through, kept in
# unchecked-commits.tsv with its tab; kit-rs back: kit task stopcheck checks this tab's (the one with no card said), another tab's
# left, one added while it reads (another tab's hook then) kept
UR="$T/ucrepo"; git init -q "$UR"; printf '#!/bin/sh\n[ "$1" = --commit ] && { echo %s; exit 0; }\nexit 139\n' "$REV" > "$T/rscrash"; chmod +x "$T/rscrash"
printf 'no card here\n' > "$T/cm-none"; printf 'has a card\n\nTask: 1\n' > "$T/cm-one"; printf 'other tab\n' > "$T/cm-other"
cc=$(cd "$UR" && AGENTKIT_CONFIG=$C KIT_TAB=t3 KIT_RS=off "$KIT" task check-commit "$T/cm-none" 2>&1; echo ".$?"); cx=$(cd "$UR" && AGENTKIT_CONFIG=$C KIT_TAB=t3 KIT_RS=$T/rscrash "$KIT" task check-commit "$T/cm-one" 2>&1; echo ".$?")
( cd "$UR" && AGENTKIT_CONFIG=$C KIT_TAB=t2 KIT_RS=off "$KIT" task check-commit "$T/cm-other" >/dev/null 2>&1 )
cr=$(cd "$UR" && AGENTKIT_CONFIG=$C KIT_RS=$RS "$KIT" task check-commit "$T/cm-none" >/dev/null 2>&1; echo $?)
check "kit task check-commit with no kit-rs, or one that dies: warned, let through (exit 0), kept in unchecked-commits.tsv with its tab; with kit-rs: no card refused" '[ "$cc" = "$(printf "kit: 這台的新版 kit 不在（kit-rs 沒有或壞了），這次沒檢查任務；跑 kit self-update\n.0")" ] && [ "$cx" = "$cc" ] && [ "$cr" = 1 ] && [ "$(cut -f2- "$C/unchecked-commits.tsv")" = "$(printf "%s\tno card here\t沒有這一版的 kit-rs\tt3\n%s\thas a card\tkit-rs 壞了（結束碼 139）\tt3\n%s\tother tab\t沒有這一版的 kit-rs\tt2" "$UR" "$UR" "$UR")" ]'
for m in cm-none cm-one cm-other; do git -C "$UR" -c user.name=t -c user.email=t@t commit -q --allow-empty -F "$T/$m"; done
printf '#!/bin/sh\nif [ "$1 $2" = "task check-commit" ] && [ ! -e "%s.done" ]; then : > "%s.done"; printf "%%s\\t%%s\\tlate one\\tx\\tt9\\n" "$(date +%%s)" "%s" >> "%s"; fi\nexec "%s" "$@"\n' "$T/rsadd" "$T/rsadd" "$UR" "$C/unchecked-commits.tsv" "$RS" > "$T/rsadd"; chmod +x "$T/rsadd"   # (t9's hook, while t3 checks)
us=$(cd "$UR" && AGENTKIT_CONFIG=$C KIT_RS=$T/rsadd KIT_TAB=t3 "$KIT" task stopcheck 2>&1)
check "kit-rs back: kit task stopcheck checks this tab's commits let through (the one with no card said); another tab's left, one added meanwhile kept" 'printf "%s\n" "$us" | grep -qF "kit-rs 不在時放行的 commit，補查任務沒過：" && printf "%s\n" "$us" | grep -q "^ucrepo [0-9a-f]\{7\}「no card here」：" && ! printf "%s\n" "$us" | grep -q "has a card\|other tab" && [ -e "$T/rsadd.done" ] && [ "$(cut -f3,5 "$C/unchecked-commits.tsv" | LC_ALL=C sort)" = "$(printf "late one\tt9\nother tab\tt2")" ]'
rm -f "$C/unchecked-commits.tsv"


# ---------- unix/kit hands the reads to kit-rs before it reads the rest of itself (#291); the cards elsewhere: kit-rs forwards them ----------
printf '#!/bin/sh\n[ "$1" = --commit ] || echo "${KIT_RS_SH:+early} $*" >> "%s"\n"%s" "$@"; s=$?\n[ "$1" = --commit ] || echo "exit $s" >> "%s"\nexit $s\n' "$T/rsw.log" "$RS" "$T/rsw.log" > "$T/rsw"; chmod +x "$T/rsw"
er=0; for a in "task list --json" "task list" "task show 1 --json" "pending --json" "pending" "task stopcheck --json" "office mine --json" "office mine" "channel list --json"; do
    : > "$T/rsw.log"; x=$(cd "$T" && AGENTKIT_CONFIG=$C KIT_RS=$T/rsw KIT_TAB=t2 KIT_RS_NOW=$((B0 + 4000)) PATH=$FX "$KIT" $a 2>&1; echo ".$?")
    yr=off; case $a in task*|pending*|channel*) yr=$RS;; esac   # (kit task, kit pending, kit channel: kit-rs's only; bash's bytes: rs-gold.txt, the gold above)
    ey() { cd "$T" && AGENTKIT_CONFIG=$C KIT_RS=$yr KIT_TAB=t2 KIT_RS_NOW=$((B0 + 4000)) PATH=$FX "$KIT" $a 2>&1; echo ".$?"; }
    if [ $yr = off ]; then y=$(gold @early ey); else y=$(ey); fi   # (bash's: gold)
    [ "$x" = "$y" ] && [ "$(cat "$T/rsw.log")" = "$(printf 'early %s\nexit 0' "$a")" ] || { er=$((er + 1)); echo "  not early or not the same: kit $a: $(cat "$T/rsw.log")"; }
done
rm -f "$C/patrol.beat" "$C/down.tsv"
check "unix/kit: task list, show, stopcheck --json, pending (--json), office mine: kit-rs first, once, the same bytes as bash (task, pending: as kit-rs through unix/kit)" '[ $er = 0 ]'
# the rest of kit pending, kit ls and list's words it does not take: kit-rs's at once too (#357); tasks=: pending's writes are kit-rs's there, nothing written here; kit's own (KIT_TASKS_HERE: kit_pending_ask) here
ew() { : > "$T/rsw.log"; ( cd "$T" && AGENTKIT_CONFIG=$C KIT_RS=$T/rsw KIT_TAB=t2 PATH=$FX "$KIT" "$@" 2>&1; echo ".$?" ); }
er=0; g0=$(gtree "$C/notes/pending")
for a in "pending list|.0" "pending --lines|.0" "pending frob|.1" "pending done nosuch|." "pending notify nosuch|." "pending answer nosuch x|." "pending undo nosuch|." "pending sign-message nosuch|." "ls|." "ls --json|." "list frob|用法：kit list" "ls --json --frob|用法：kit list --json"; do
    x=$(ew ${a%|*}); l=$(head -n 1 "$T/rsw.log"); w=${a%|*}; case $w in ls*) w="list${w#ls}";; esac
    [ "$l" = "early $w" ] || { er=$((er + 1)); echo "  not handed at once: kit ${a%|*}: $l"; }
    case $x in *"${a##*|}"*) ;; *) er=$((er + 1)); echo "  kit ${a%|*}: $x";; esac
done
[ "$(ew ls)" = "$(ew list)" ] && [ "$(ew ls --json)" = "$(ew list --json)" ] || { er=$((er + 1)); echo "  kit ls: not kit list's"; }
cp "$C/office.conf" "$T/office.keep"; printf 'tasks=far1\n' >> "$C/office.conf"
for a in "pending add --no-task t --keep --id far9 要你看：x" "pending done nosuch" "pending notify nosuch" "pending answer nosuch x" "pending undo nosuch" "pending sign-message nosuch"; do
    ew $a >/dev/null; [ "$(head -n 1 "$T/rsw.log")" = "early $a" ] && ! grep -q "^exit 3" "$T/rsw.log" || { er=$((er + 1)); echo "  tasks=: not kit-rs's at once: kit $a: $(cat "$T/rsw.log")"; }
done
[ "$(gtree "$C/notes/pending")" = "$g0" ] || { er=$((er + 1)); echo "  tasks=: written here"; }
( cd "$T" && AGENTKIT_CONFIG=$C KIT_RS=$RS KIT_TAB=t2 KIT_TASKS_HERE=1 PATH=$FX "$KIT" pending add --no-task t --keep --id own9 "要你看：x" >/dev/null 2>&1 ); [ -f "$C/notes/pending/own9" ] || { er=$((er + 1)); echo "  kit's own question not here"; }; rm -f "$C/notes/pending/own9"
cp "$T/office.keep" "$C/office.conf"
check "unix/kit: pending list, --lines, done, notify, answer, undo, sign-message and odd words, ls, list's odd words: kit-rs at once; with tasks= too (forwarded, nothing written here), kit's own question stays here" '[ $er = 0 ] && [ "$(gtree "$C/notes/pending")" = "$g0" ]'
cp "$C/office.conf" "$T/office.keep"; printf 'tasks=far1\n' >> "$C/office.conf"; er=0
for a in "task list --json" "task show 1 --json" "pending --json" "pending" "task stopcheck --json" "office mine --json" "channel list" "TASK_ON task list --json" "--on task list --json"; do
    : > "$T/rsw.log"; set -- $a; e=""; case $1 in TASK_ON) e=far2; shift;; --on) shift; set -- "$@" --on far2;; esac
    [ -z "$e" ] || cp "$T/office.keep" "$C/office.conf"
    x=$(cd "$T" && AGENTKIT_CONFIG=$C TASK_ON=$e KIT_RS=$T/rsw KIT_TAB=t2 PATH=$FX "$KIT" "$@" 2>&1; echo ".$?")
    yr=off; case $1 in task|pending|channel) yr=$RS;; esac; args=("$@")
    ey() { cd "$T" && AGENTKIT_CONFIG=$C TASK_ON=$e KIT_RS=$yr KIT_TAB=t2 PATH=$FX "$KIT" "${args[@]}" 2>&1; echo ".$?"; }
    if [ $yr = off ]; then y=$(gold @early ey); else y=$(ey); fi
    [ -z "$e" ] || printf 'tasks=far1\n' >> "$C/office.conf"
    [ "$x" = "$y" ] && [ "$(head -n 1 "$T/rsw.log" | cut -c1-6)" = "early " ] && [ "$(sed -n 2p "$T/rsw.log")" != "exit 3" ] || { er=$((er + 1)); echo "  kit-rs said 3, or not as bash: kit $a: $(cat "$T/rsw.log")"; printf '  bash:   %s\n  kit-rs: %s\n' "$y" "$x"; }
done
cp "$T/office.keep" "$C/office.conf"
check "the cards on another machine (tasks=, TASK_ON, --on): kit-rs forwards them itself (task_far), the same bytes as bash (task, pending: as kit-rs through unix/kit)" '[ $er = 0 ]'

# ---------- kit check (rs/src/check.rs, #291): its problems in bash's words and order, on stderr; check_dirs (push, new, collect) too ----------
CK="$T/ck"; CK2="$T/ck2"; CC="$T/ckconf"
mkdir -p "$CK/rules" "$CK/skills/Bad_Name" "$CK/skills/nofm" "$CK/skills/ok" "$CK/agents" "$CK/mcp" "$CK/plugins/P_x/.claude-plugin" "$CK/sub/inner/.git" "$CK/s/__pycache__" "$CK2/rules" "$CC"
: > "$CK/rules/empty.md"; echo x > "$CK/rules/Up.md"; echo x > "$CK/rules/A-b.md"; echo x > "$CK/rules/Ab.md"; echo x > "$CK/rules/dup.md"; echo y > "$CK2/rules/dup.md"
printf 'see https://Evil.example/a) and git@gh.example:x and ssh://ok.example/y\nThe SeCrEtWord here\n' > "$CK/rules/web.md"
printf -- '---\nname: other\n---\nbody\n' > "$CK/skills/Bad_Name/SKILL.md"; printf 'no header\n' > "$CK/skills/nofm/SKILL.md"
printf -- '---\r\nname: ok\r\ndescription: |\r\n  two\r\n  lines\r\n---\r\n' > "$CK/skills/ok/SKILL.md"
printf -- '---\nname: a1\ndescription: d\nrules: [nope, dup]\nskills: [ok, gone]\nmcp: [s]\n---\n' > "$CK/agents/a1.md"
printf -- '---\nname: a2\ndescription: [unclosed\n---\n' > "$CK/agents/a2.md"
printf 'type: http\ncommand: x\n' > "$CK/mcp/web.yaml"; printf 'type: foo\n' > "$CK/mcp/bad.yaml"
printf 'args: [git+https://g.example/x, "https://Pkg.example/simple", github:a/b]\nurl: https://u:hunter2@ok.example/x\n' > "$CK/mcp/s.yaml"
printf 'command: npx\nnot a yaml line\n' > "$CK/mcp/broken.yaml"
echo '{}' > "$CK/plugins/P_x/.claude-plugin/plugin.json"
printf 'push: sideways\ncontent_hosts: [ok.example, OK2.example]\nallowed_hosts: [pkg.example]\nrequired:\n  rules: [dup, missing]\nrecommended:\n  skills: [ok, nah]\ninclude: [elsewhere]\nauthor_domains: [corp.example]\n' > "$CK/kit.yaml"
printf '\0\1\2' > "$CK/logo.bin"; printf '\0\1' > "$CK/s/__pycache__/x.pyc"; ln -s /etc/hosts "$CK/link.md"; echo "[submodule]" > "$CK/.gitmodules"; echo x > "$CK/secretword-notes.md"
printf 'name: ck2\ncontent_hosts: [more.example]\n' > "$CK2/kit.yaml"
printf 'sources:\n  - %s\n  - %s\n' "$CK" "$CK2" > "$CC/machine.yaml"; printf '# words\n  SecretWord  \n\nhunter2 # pw\n' > "$CC/private-words.txt"
export GIT_AUTHOR_DATE="@1796700000 +0800" GIT_COMMITTER_DATE="@1796700000 +0800";   # (the zone written: the gold's commit is the same on a +0000 machine)
 git -C "$CK" init -q && git -C "$CK" add -A && git -C "$CK" -c user.name=b -c user.email=b@CORP.example commit -qm x && git -C "$CK" -c user.name=a -c user.email=me@Home.example commit -q --allow-empty -m y; unset GIT_AUTHOR_DATE GIT_COMMITTER_DATE   # (its commits fixed: the same each run, bash's words kept as gold)
ckr() { local w=$1; shift; ( cd "${CKD:-$T}" && AGENTKIT_CONFIG=$CC KIT_RS=$w "$KIT" check "$@" 2>"$T/ck.err"; echo ".$?" ); cat "$T/ck.err"; }
er=0; for a in "$CK" "--ci $CK" "" "--ci" "$CK2" "$CK $CK2 $T/none" "-x"; do
    : > "$T/rsw.log"; x=$(ckr "$T/rsw" $a); y=$(gold ckr off $a)
    [ "$x" = "$y" ] && [ "$(head -n 1 "$T/rsw.log" | cut -c1-6)" = "early " ] || { er=$((er + 1)); echo "  kit check $a: not the same, or not kit-rs's: $(cat "$T/rsw.log")"; printf '%s\n---\n%s\n' "$x" "$y" | head -n 60; }
done
x=$(CKD=$CK ckr "$RS" --ci); y=$(CKD=$CK gold ckr off --ci); z=$(cd "$T" && AGENTKIT_CONFIG=$T/noconf KIT_RS=$RS "$KIT" check 2>&1; echo ".$?")
check "kit check: kit-rs first, the same problems, words, order and exit as bash (names, front matter, MCP, kit.yaml, files, URLs, private words, --ci)" '[ $er = 0 ] && [ "$x" = "$y" ] && [ "$z" = "$(printf "kit: 還沒設定：先打  kit init <網址或資料夾>\n.1")" ]'
check "kit check: the problems there are all found" 'ckr "$RS" "$CK" | grep -q "^kit check：[2-9][0-9] 個問題"'
rm -f "$T/ck.log"; x=$(cd "$T" && AGENTKIT_CONFIG=$CC KIT_RS=$RS KIT_RS_CHECK=1 KIT_RS_CHECK_LOG=$T/ck.log "$KIT" check "$CK" 2>&1)
check "KIT_RS_CHECK=1: check_dirs both ways, the same, said in the log" 'grep -q "^same${HT}kit check-dirs $CK" "$T/ck.log" && ! printf "%s" "$x" | grep -q "not the same"'
# what bash read its own way (#357): kit-rs's, each a problem (kit push stops), none given back: a name of two lines, a file and a
# folder it cannot read (not as root), two names twice, a reference with a glob or regex character taken as it is
OD="$T/odd"; mkdir -p "$OD/rules" "$OD/agents" "$OD/shut" "$T/odd2/rules"; for x in r1 r2 rab; do echo "$x" > "$OD/rules/$x.md"; echo "$x" > "$T/odd2/rules/$x.md"; done; rm "$T/odd2/rules/rab.md"; : > "$OD/a
b.md"; echo x > "$OD/closed.md"; chmod 000 "$OD/closed.md" "$OD/shut"
printf -- '---\nname: ag\ndescription: d\nrules: [r*, r.b, rab]\n---\n' > "$OD/agents/ag.md"
: > "$T/rsw.log"; x=$(cd "$T" && AGENTKIT_CONFIG=$T/noconf KIT_RS=$T/rsw "$KIT" check "$OD" "$T/odd2" 2>&1; echo ".$?"); chmod 700 "$OD/closed.md" "$OD/shut"; bad=""
for w in "a b.md: 名字裡不能有換行" "名字重複：rule:r1 在" "名字重複：rule:r2 在" "agents/ag.md: 找不到 rule:r*" "agents/ag.md: 找不到 rule:r.b" $( [ "$(id -u)" = 0 ] || printf '%s\n' "closed.md:" "shut/:" ); do printf '%s\n' "$x" | grep -qF -- "$w" || bad="$bad [$w]"; done
check "kit check: a name of two lines, what it cannot read, two names twice, a reference with * or . : each a problem, exit 1, none given back to bash${bad}" '[ -z "$bad" ] && ! printf "%s\n" "$x" | grep -q "找不到 rule:rab" && [ "${x##*.}" = 1 ] && ! grep -q "^exit 3" "$T/rsw.log"'
# a private word list that is there and cannot be read, machine.yaml broken before its sources (their lists not known): a problem, never
# "none" (kit push sent the word); a list with no newline at its end is not joined to the next one. (a folder by its name: root cannot read it either)
PW="$T/pwt"; mkdir -p "$PW/conf" "$PW/src/rules" "$PW/d/rules"; printf 'say zebrafish\nand quokka\n' > "$PW/d/rules/w.md"; echo x > "$PW/src/rules/s.md"
printf 'zebrafish' > "$PW/conf/private-words.txt"; printf 'quokka\n' > "$PW/src/private-words.txt"; printf 'sources:\n  - %s\n' "$PW/src" > "$PW/conf/machine.yaml"
pwr() { local w; for w in "$T/rsw" off; do ( cd "$T" && AGENTKIT_CONFIG=$PW/conf KIT_RS=$w "$KIT" check "$PW/d" 2>&1; echo ".$?" ) > "$PW/o.${w##*/}"; done; }   # (kit-rs's, and bash's: a machine without kit-rs)
pwh() { local w; for w in rsw off; do grep -qF -- "$1" "$PW/o.$w" && [ "$(tail -n 1 "$PW/o.$w")" = .1 ] || bad="$bad [$2 $w: $(cat "$PW/o.$w")]"; done; }
bad=""; pwr; pwh "kit check：2 個問題" both-words
mv "$PW/conf/private-words.txt" "$PW/keep"; mkdir "$PW/conf/private-words.txt"; pwr; pwh "$PW/conf/private-words.txt 讀不到，沒辦法檢查私人字眼" here
rmdir "$PW/conf/private-words.txt"; ln -s "$PW/nothing" "$PW/conf/private-words.txt"; pwr; pwh "$PW/conf/private-words.txt 讀不到，沒辦法檢查私人字眼" link
rm "$PW/conf/private-words.txt"; mv "$PW/src/private-words.txt" "$PW/keep2"; mkdir "$PW/src/private-words.txt"; pwr; pwh "$PW/src/private-words.txt 讀不到，沒辦法檢查私人字眼" source
rmdir "$PW/src/private-words.txt"; mv "$PW/keep2" "$PW/src/private-words.txt"; printf 'broken\nsources:\n  - %s\n' "$PW/src" > "$PW/conf/machine.yaml"; pwr; pwh "machine.yaml 寫壞了或讀不到，來源和它們的私人字眼讀不全" yaml
printf 'sources:\n  - %s\n' "$PW/src" > "$PW/conf/machine.yaml"; rm "$PW/src/private-words.txt"; pwr; for w in rsw off; do [ "$(tail -n 1 "$PW/o.$w")" = .0 ] || bad="$bad [no list $w: $(cat "$PW/o.$w")]"; done
check "kit check: a private word list it cannot read, a broken machine.yaml: a problem, exit 1 (kit-rs and bash); no list: none; two lists never joined${bad}" '[ -z "$bad" ]'

# ---------- kit list --json (rs/src/list.rs): the one unix/kit kept (list_cached) when nothing it reads changed; else bash's ----------
# (LW: the wrapper's files, not in T: T is a folder above --dir's, which list_cached watches)
LS="$T/lsconf"; LW="$T/lsw"; mkdir -p "$LS" "$LW"; printf 'sources:\n  - %s\n' "$CK2" > "$LS/machine.yaml"; : > "$LW/ls.fall"
printf '#!/bin/sh\nif [ "$1" = --commit ]; then [ -f "%s" ] && echo %s || echo 0000000; exit 0; fi\necho "${KIT_RS_SH:+early} $*" >> "%s"\n"%s" "$@"; s=$?\necho "exit $s" >> "%s"\nexit $s\n' "$LW/rson" "$REV" "$LW/rsl.log" "$RS" "$LW/rsl.log" > "$LW/rsl"; chmod +x "$LW/rsl"
lj() { ( cd "$T" && AGENTKIT_CONFIG=$LS KIT_RS=$LW/rsl KIT_RS_LOG=$LW/ls.fall "$KIT" list --json "$@" 2>&1; echo ".$?" ); }
rm -f "$LW/rson"; a=$(lj); b=$(lj --dir "$CK2/rules/..")
touch "$LW/rson"; : > "$LW/rsl.log"; x=$(lj); y=$(lj --dir "$CK2/rules/.."); L=$(cat "$LW/rsl.log")
check "kit list --json: the one kept, from kit-rs (early, exit 0), the same bytes; --dir too (a folder above it changed, TMPDIR: 3, bash's)" '[ "$a" = "$x" ] && [ "$b" = "$y" ] && case $L in "$(printf "early list --json\nexit 0\nearly list --json --dir %s\nexit " "$CK2/rules/..")"[03]) true;; *) false;; esac'
LF5="items.kind,items.name,summary items.status,items.new,items.nosuch sources,tools summary,here items kit_version_wanted,sign,blocked,claude_mcp items,items.path"
: > "$LW/rsl.log"; xf=""; for f in $LF5; do xf="$xf$(lj --fields "$f")"; done; L=$(cat "$LW/rsl.log"); rm -f "$LW/rson"
yf=""; for f in $LF5; do yf="$yf$(gold @lf lj --fields "$f")"; done; touch "$LW/rson"   # (bash's: gold)
check "kit list --json --fields: from the one kept, by kit-rs (list_fields: blocks, items' fields, summary), the same bytes as bash" '[ "$xf" = "$yf" ] && [ "$(grep -c "^exit 0$" <<< "$L")" = 7 ] && printf "%s" "$xf" | grep -q "\"summary\": {\"user\": null"'
sleep 1; echo z > "$CK2/rules/new.md"; : > "$LW/rsl.log"; x=$(lj); rm -f "$LW/rson"; z=$(gold lj); L=$(cat "$LW/rsl.log")
check "kit list --json: a source changed: kit-rs works it out (list_json.rs), the bytes bash prints" '[ "$x" = "$z" ] && [ "$L" = "$(printf "early list --json\nexit 0")" ] && printf "%s" "$x" | grep -q "\"name\": \"new\"" && ! grep -q "^list-json" "$LW/ls.fall"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$LW/ls.fall" >> "$KIT_RS_LOG"

# ---------- kit push --status (rs/src/push.rs): each push's progress, as bash prints it (the panel asks every 2 s) ----------
PS="$T/psconf"; mkdir -p "$PS/push"; : > "$T/ps.fall"; nw=$(date +%s); GS0=("${GSUB[@]}"); GSUB+=(NW "$nw" PID "$$")   # (now, this pid: @NW@, @PID@ here)
pr() { ( cd "$T" && AGENTKIT_CONFIG=$PS KIT_RS=$1 KIT_RS_LOG=$T/ps.fall "$KIT" push "${@:2}" 2>&1; echo ".$?" ); }
er=0; for a in "--status --json" "--status"; do [ "$(pr "$RS" $a)" = "$(gold pr off $a)" ] || er=$((er + 1)); done
printf '{"source": "a", "dry_run": false, "step": 6, "of": 6, "text": "送出了", "started": 1000, "beat": 2000, "pid": 1, "done": true, "result": {"sent": true, "pr_url": null, "error": null}}\n' > "$PS/push/a.json"
printf '{"source": "b", "dry_run": true, "step": 2, "of": 5, "text": "跑 \\"kit\\" check", "started": %s000, "beat": %s000, "pid": %s, "done": false, "result": null}\n' "$nw" "$nw" $$ > "$PS/push/b.json"
printf '{"source": "c", "step": 3, "of": 5, "text": "x", "beat": %s000, "pid": 999999999, "done": false}\n' "$nw" > "$PS/push/c.json"
printf 'not json\n' > "$PS/push/e.json"; printf '{"a": 1,}\n' > "$PS/push/f.json"
for d in 1 2; do for a in "--status --json" "--status" "--status --to b --json" "--status --to $T/x/../c" "--status --to none --json"; do
    x=$(pr "$RS" $a); y=$(gold pr off $a); [ "$x" = "$y" ] || { er=$((er + 1)); printf '  kit push %s:\n%s\n---\n%s\n' "$a" "$x" "$y"; }; done
    printf '{"source": "d", "step": {"x": 1}, "done": false}\n' > "$PS/push/D-x.json"; done
x=$(pr "$RS" --status --json)
check "kit push --status: kit-rs the same bytes as bash (done, running, stalled, not JSON, --to)" '[ $er = 0 ] && printf "%s" "$x" | grep -q "\"source\": \"b\".*\"stalled\": false" && printf "%s" "$x" | grep -q "\"source\": \"c\".*\"stalled\": true"'
x=$(pr "$RS" --status --auto); y=$(gold pr off --status --auto)
check "kit push --status --auto: kit-rs says how to use it, as bash" '[ "$x" = "$y" ] && ! grep -q "push --status --auto" "$T/ps.fall"'; GSUB=("${GS0[@]}")
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/ps.fall" >> "$KIT_RS_LOG"

# ---------- kit push --auto (rs/src/push.rs): at most every 10 minutes, the same words; each source sent by unix/kit's kit push ----------
PA="$T/paconf"; mkdir -p "$PA"; printf 'sources:\n  - %s\n' "$T/none-here" > "$PA/machine.yaml"; : > "$T/pa.fall"
pa() { ( cd "$T" && AGENTKIT_CONFIG=$PA KIT_RS=$1 KIT_RS_LOG=$T/pa.fall "$KIT" push "${@:2}" 2>&1; echo ".$?" ); }
er=0; for a in "--auto --force --json" "--auto --json" "--auto" "--auto --force" "--json --auto"; do
    x=$(pa "$RS" $a); y=$(gold pa off $a); [ "$x" = "$y" ] || { er=$((er + 1)); printf '  kit push %s:\n%s\n---\n%s\n' "$a" "$x" "$y"; }; done
x=$(pa "$RS" --auto --json)
check "kit push --auto: kit-rs the same as bash (throttled, nothing to send, --force)" '[ $er = 0 ] && printf "%s" "$x" | grep -qx "{\"throttled\": true, \"sources\": \[\]}"'
x=$(pa "$RS" --auto --to x); y=$(gold pa off --auto --to x)
check "kit push --auto --to: kit-rs says how to use it, as bash" '[ "$x" = "$y" ] && ! grep -q "push --auto" "$T/pa.fall"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/pa.fall" >> "$KIT_RS_LOG"

# ---------- kit sync --hook (rs/src/sync.rs): nothing to sync (synced in the last 10 minutes, not set up): kit-rs; a sync due: kit-rs
# starts it in the background (unix/kit sync --hook-run: kit-rs's kit sync) ----------
SY="$T/syconf"; mkdir -p "$SY/tabs/t9"; : > "$T/sy.fall"; printf 'tool\tclaude\npid\t1\n' > "$SY/tabs/t9/tab.tsv"
sy() { ( cd "$T" && printf '{"session_id":"s-1","source":"startup"}' | AGENTKIT_CONFIG=$SY KIT_RS=$1 KIT_RS_LOG=$T/sy.fall KIT_TAB=t9 KIT_TRANSCRIPT_CHECK=1 "$KIT" sync --hook 2>&1; echo ".$?" ); }
er=0; x=$(sy "$RS"); y=$(gold sy off); [ "$x" = "$y" ] || er=$((er + 1))
printf 'sources: []\n' > "$SY/machine.yaml"; touch "$SY/last-sync"; x=$(sy "$RS"); y=$(gold sy off); [ "$x" = "$y" ] || er=$((er + 1))
check "kit sync --hook: not set up, synced just now: kit-rs, the same as bash (nothing said, exit 0)" '[ $er = 0 ] && [ "$x" = ".0" ] && [ ! -s "$T/sy.fall" ]'
touch -t 202001010000 "$SY/last-sync"; x=$(sy "$RS"); for i in $(seq 60); do [ ! -d "$SY/sync.lock" ] && grep -q "^== " "$SY/sync.log" 2>/dev/null && break; sleep 0.5; done
check "kit sync --hook: a sync due: kit-rs takes the lock, touches last-sync and starts kit sync in the background (kit-rs's, never bash's), its words in sync.log, the lock given back" '[ "$x" = ".0" ] && [ ! -s "$T/sy.fall" ] && [ -n "$(find "$SY/last-sync" -mmin -5)" ] && [ ! -d "$SY/sync.lock" ] && grep -q "^== 20" "$SY/sync.log"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/sy.fall" >> "$KIT_RS_LOG"
# sync --hook's background sync on its lock (KIT_LOCKED): stopped (the terminal closed: HUP, or TERM) while git pulls a source,
# the lock given back; with no KIT_LOCKED: taken as kit sync takes it, another kit's never taken away (t1h M1, M2 on ef7b4ef)
LK="$T/lk"; mkdir -p "$LK/conf" "$LK/src/lk/.git" "$LK/bin"; printf 'name: lk\nallowed_hosts: [gitea.example]\n' > "$LK/src/lk/kit.yaml"
printf 'sources:\n  - https://gitea.example/x/lk.git\n' > "$LK/conf/machine.yaml"
printf '#!/bin/sh\ncase "$*" in *pull*) : > "%s/pulling"; sleep 30;; *) exec "%s" "$@";; esac\n' "$LK" "$(command -v git)" > "$LK/bin/git"; chmod +x "$LK/bin/git"
er=0
for s in HUP TERM; do
    rm -f "$LK/pulling"; mkdir "$LK/conf/sync.lock"
    ( cd "$T" && exec python3 -c 'import os, sys; os.setsid(); os.execvp(sys.argv[1], sys.argv[1:])' env PATH="$LK/bin:$PATH" AGENTKIT_CONFIG="$LK/conf" AGENTKIT_SOURCES="$LK/src" KIT_RS="$RS" KIT_LOCKED=1 "$KIT" sync --hook-run ) > /dev/null 2>&1 & p=$!
    for i in $(seq 120); do [ -f "$LK/pulling" ] && break; sleep 0.5; done
    kill -s $s -- -$p 2>/dev/null; wait $p 2>/dev/null
    for i in $(seq 20); do [ -d "$LK/conf/sync.lock" ] || break; sleep 0.25; done   # (unix/kit gone at once, kit-rs a moment after)
    [ -f "$LK/pulling" ] && [ ! -d "$LK/conf/sync.lock" ] || { er=$((er + 1)); echo "  $s: the lock left, or git never pulled"; }
done
# kit-rs alone stopped by TERM (it gave the lock back) and another kit taking the lock right after: unix/kit leaves that one
printf '#!/bin/sh\n"%s" "$@" & echo $! > "%s/rspid"; wait $!; c=$?; [ "$2" != --hook-run ] || mkdir "%s/conf/sync.lock"; exit $c\n' "$RS" "$LK" "$LK" > "$LK/rs"; chmod +x "$LK/rs"
rm -f "$LK/pulling" "$LK/rspid"; mkdir "$LK/conf/sync.lock"
( cd "$T" && PATH="$LK/bin:$PATH" AGENTKIT_CONFIG="$LK/conf" AGENTKIT_SOURCES="$LK/src" KIT_RS="$LK/rs" KIT_LOCKED=1 "$KIT" sync --hook-run ) > /dev/null 2>&1 & p=$!
for i in $(seq 60); do [ -f "$LK/pulling" ] && break; sleep 0.5; done
kill -TERM "$(cat "$LK/rspid")" 2>/dev/null; wait $p 2>/dev/null; pkill -f "$LK/bin/git" 2>/dev/null   # (its sync-fetch, left running: its git stopped)
[ -f "$LK/pulling" ] && [ -d "$LK/conf/sync.lock" ] || { er=$((er + 1)); echo "  TERM to kit-rs alone: another kit's lock taken away"; }
rm -f "$LK/pulling"
x=$( cd "$T" && PATH="$LK/bin:$PATH" AGENTKIT_CONFIG="$LK/conf" AGENTKIT_SOURCES="$LK/src" KIT_RS="$RS" KIT_LOCK_WAIT=1 "$KIT" sync --hook-run 2>&1; echo ".$?" )
check "kit sync --hook-run: on sync --hook's lock, stopped by HUP or TERM while git pulls, the lock given back (kit-rs alone stopped: by it, so another kit's taken right after is left); with no KIT_LOCKED another kit's lock is not taken or taken away (busy, 1)" '[ $er = 0 ] && grep -q "另一個 kit 正在跑" <<< "$x" && [ "$(tail -n 1 <<< "$x")" = .1 ] && [ -d "$LK/conf/sync.lock" ] && [ ! -f "$LK/pulling" ]'
rmdir "$LK/conf/sync.lock"

# ---------- kit list, the text one (rs/src/list.rs on rs/src/items.rs: available, wanted, required, find_item, state.tsv) ----------
LB="$T/ltbase"; LT="$T/ltsrc"; mkdir -p "$LB" "$LT/mcp" "$LT/rules" "$LT/agents"; : > "$T/lt.fall"
printf 'command: npx\nargs: [-y, "@acme/srv@1.2.3"]\n' > "$LT/mcp/np.yaml"; printf 'command: uvx\nargs: [thing]\n' > "$LT/mcp/uv.yaml"; echo r > "$LT/rules/zz.md"
printf -- '---\nname: ag\ndescription: d\n---\n' > "$LT/agents/ag.md"
printf 'name: lt\nkit_version: 99.1.0\nrequired:\n  rules: [zz]\n' > "$LT/kit.yaml"
printf 'sources:\n  - %s\n  - %s\nadded: [mcp:np, mcp:uv, rule:dup, "mcp:np"]\nremoved: [rule:dup]\n' "$LT" "$CK2" > "$LB/machine.yaml"; printf 'seen\trule:zz\t1\n' > "$LB/state.tsv"
lt() { rm -rf "$T/lt-$1"; cp -R "$LB" "$T/lt-$1"; ( cd "$T" && AGENTKIT_CONFIG=$T/lt-$1 KIT_RS=$2 KIT_RS_LOG=$T/lt.fall "$KIT" list 2>&1; echo ".$?" ); }
er=0; x=$(lt r "$RS"); y=$(gold lt b off); [ "$x" = "$y" ] && [ "$(cat "$T/lt-r/state.tsv")" = "$(gold cat "$T/lt-b/state.tsv")" ] || er=$((er + 1))
x2=$(lt r "$RS"); printf 'nag\tkit_version\t99.1.0 x\n' >> "$LB/state.tsv"; x3=$(lt r "$RS"); y3=$(gold lt b off); [ "$x3" = "$y3" ] && [ "$(cat "$T/lt-r/state.tsv")" = "$(gold cat "$T/lt-b/state.tsv")" ] || er=$((er + 1))
check "kit list: kit-rs the same as bash (marks, the MCP downloaded each start, the newer kit asked once, state.tsv)" '[ $er = 0 ] && [ ! -s "$T/lt.fall" ] && printf "%s" "$x" | grep -q "^R  rule:zz$" && printf "%s" "$x" | grep -q "mcp:np 每次啟動時下載"'
printf 'sources:\n  - ""\n' > "$LB/machine.yaml"; x=$(lt r "$RS"); y=$(gold lt b off)
check "kit list: a source line bash reads its own way: kit-rs says 3 (list-odd), bash's" '[ "$x" = "$y" ] && grep -q "^list-odd" "$T/lt.fall"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/lt.fall" >> "$KIT_RS_LOG"

# ---------- json.awk in Rust (rs/src/json.rs): every way kit reads and edits JSON with it, the same bytes, errors, exits ----------
JD="$T/jd"; mkdir -p "$JD"; JA="$HERE/../unix/json.awk"
printf '{"a": 1, "b": [true, null, -1.5e3, {"c": "x\\"y", "d": []}], "e": {}, "a": 2}\n' > "$JD/1.json"
printf '\357\273\277{\r\n  "k": "v",\r\n  "n": {"m": [1,2]}\r\n}\r\n' > "$JD/2.json"
printf '["s", "t\\\\", {"u": {"v": "w"}}]' > "$JD/3.json"; : > "$JD/4.json"; printf '"just a string"' > "$JD/5.json"
printf '{"a": 1,}\n' > "$JD/e1.json"; printf '{"a": "open\n' > "$JD/e2.json"; printf '{"a": tru}\n' > "$JD/e3.json"; printf '{"a": 1} 2\n' > "$JD/e4.json"
printf '{"a": "x\\"' > "$JD/e5.json"; printf '{"a" 1}' > "$JD/e6.json"; printf '[1 2]' > "$JD/e7.json"; printf '{"x.y": {"z": 1}, "hooks": {"Stop": [{"command": "kit"}]}}\n' > "$JD/6.json"
printf 'set\tn.new.deep\t{"q": [1, "r"]}\nset\ta\t"s"\ndel\tb\ndel\tn.m\ndel\tnope.x\naddstr\tl\tone "two"\naddstr\tl\tone "two"\naddstr\tl\tthree\nrmstr\tl\tthree\nrmstr\tmissing\tx\naddjson\tj\t{"command": "kit sync --hook"}\naddjson\tj\t{"command":"kit sync --hook"}\nrmjson\tnone\t1\n\n' > "$JD/ops1"
printf 'rmjson\thooks.Stop\t{"command": "kit"}\naddjson\thooks.Stop\t[1]\n' > "$JD/ops2"; printf 'set\ta.b\t1\n' > "$JD/ops3"; printf 'addstr\ta\tx\n' > "$JD/ops4"
printf 'bogus\ta\t1\n' > "$JD/ops5"; printf 'set\tz\t{"a": }\n' > "$JD/ops6"; printf 'set\tz\t1 2\n' > "$JD/ops7"
er=0; n=0; ja() { LC_ALL=C awk -f "$JA" "$@" 2>&1; echo ".$?"; }   # (json.awk: bash's, gold)
for f in "$JD"/*.json; do for m in "" leaves keys_top "keys=b" "keys=n" "get=a" "get=b.4" "get=n.m" "get=x.y" "get=hooks.Stop" "ops=$JD/ops1" "ops=$JD/ops2" "ops=$JD/ops3" "ops=$JD/ops4" "ops=$JD/ops5" "ops=$JD/ops6" "ops=$JD/ops7"; do
    set -- ${m:+-v "$m"}; case $m in keys_top|leaves) set -- -v "$m=1";; esac
    x=$(gold ja "$@" "$f"); y=$("$RS" json-awk ${m:+"$m"} "$f" 2>&1; echo ".$?"); n=$((n + 1))
    [ "$x" = "$y" ] || { er=$((er + 1)); [ $er -gt 4 ] || printf '  json.awk %s %s:\n%s\n---\n%s\n' "$m" "${f##*/}" "$x" "$y"; }
done; done
x=$(gold @ja eval 'LC_ALL=C awk -f "$JA" -v get=x.y/z -v sep=/ "$JD/6.json"; echo ".$?"'); y=$("$RS" json-awk get=x.y/z sep=/ "$JD/6.json"; echo ".$?"); [ "$x" = "$y" ] || er=$((er + 1))
check "json.rs: json.awk's bytes, errors and exits for every mode and op ($n tried)" '[ $er = 0 ]'

# ---------- kit sync's ~/.claude/settings.json (rs/src/claude.rs): deny rules, hooks, statusLine, compact; the same file, words, state ----------
CS="$T/cs"; mkdir -p "$CS/src/rules"; echo r > "$CS/src/rules/r1.md"; : > "$T/cs.fall"
printf 'name: cs\ncompact: 70\nrequired:\n  rules: [r1]\n  tools:\n    deny: [mcp__gerrit__submit, "Read(./secret.txt)", WebFetch]\n' > "$CS/src/kit.yaml"
for w in $WB; do mkdir -p "$CS/$w/home/.claude" "$CS/$w/conf"; printf 'sources:\n  - %s\n' "$CS/src" > "$CS/$w/conf/machine.yaml"
    printf '{\n  "permissions": {"deny": ["WebFetch"], "allow": []},\n  "env": {"X": "1"}\n}\n' > "$CS/$w/home/.claude/settings.json"; done
cs() { ( cd "$T" && HOME=$CS/$1/home AGENTKIT_CONFIG=$CS/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/cs.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$CS/$1#W#g"; }
csf() { for f in home/.claude/settings.json home/.claude/settings.json.kit-backup conf/state.tsv; do echo "== $f"; sed "s#$CS/$1#W#g" "$CS/$1/$f" 2>/dev/null | grep -v '^ver	\|^seen	'; done; }
er=0; for step in 1 2 3 4; do
    case $step in 3) for w in $WB; do printf 'name: cs\nrequired:\n  rules: [r1]\n  tools:\n    deny: [WebFetch]\n' > "$CS/src/kit.yaml"; done;;
        4) printf 'del\tstatusLine\n' > "$CS/ops"; for w in $WB; do f="$CS/$w/home/.claude/settings.json"; LC_ALL=C awk -f "$HERE/../unix/json.awk" -v ops="$CS/ops" "$f" > "$f.n" && mv "$f.n" "$f"; done;; esac
    x=$(cs r "$RS"); y=$(gold cs b off); yf=$(gold csf b); [ "$x" = "$y" ] && [ "$(csf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync step %s:\n%s\n---\n%s\n' $step "$x$(csf r)" "$y$yf" | head -60; }
done
check "kit sync: ~/.claude/settings.json by kit-rs, the same as bash's (file, backup, words, state.tsv; a rule taken out, a statusLine removed)" '[ $er = 0 ] && ! grep -q "^sync-claude" "$T/cs.fall" && grep -q "task sendcheck --hook" "$CS/r/home/.claude/settings.json"'
# deny rules with blanks and * : one a line both ways (bash split them on blanks: "removed deny Bash(git" every kit sync)
printf 'name: cs\nrequired:\n  rules: [r1]\n  tools:\n    deny: [WebFetch, "Bash(git push --force)", "Bash(rm -rf *)"]\n' > "$CS/src/kit.yaml"
er=0; for step in 1 2 3; do
    [ $step != 3 ] || printf 'name: cs\nrequired:\n  rules: [r1]\n  tools:\n    deny: [WebFetch]\n' > "$CS/src/kit.yaml"
    x=$(cs r "$RS"); y=$(gold cs b off); yf=$(gold csf b); [ "$x" = "$y" ] && [ "$(csf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync deny step %s:\n%s\n---\n%s\n' $step "$x$(csf r)" "$y$yf" | head -60; }
    case $step in
        1) grep -q '"Bash(rm -rf \*)"' "$CS/r/home/.claude/settings.json" || er=$((er + 1));;   # (r's: the same as bash's, csf above)
        2) case $y in *"removed deny"*) er=$((er + 1));; esac;;
        3) printf '%s\n' "$y" | grep -qxF '  removed deny Bash(git push --force)' && ! grep -q 'Bash(' "$CS/r/home/.claude/settings.json" "$CS/r/conf/state.tsv" || er=$((er + 1));;
    esac
done
check "kit sync: deny rules with blanks and * kept one a line (not \"removed deny Bash(git\" every sync), taken out whole; kit-rs the same" '[ $er = 0 ] && ! grep -q "^sync-claude" "$T/cs.fall"'
# a skill or plugin name in state.tsv that reaches out of its folder (an old kit's): nothing out there deleted or moved (--force:
# drop's backup is a mv, remove's an rm -rf), said; kit-rs as bash
for w in $WB; do mkdir -p "$CS/$w/home/.claude/out" "$CS/$w/conf/pout"; echo keep > "$CS/$w/home/.claude/out/f"; echo keep > "$CS/$w/conf/pout/f"
    printf 'skill\t../out\t1\nskill\t../gone\t1\nplugin\t../pout\t1\nplugin\t\t1\n' >> "$CS/$w/conf/state.tsv"; mkdir -p "$CS/$w/conf/plugins"; echo keep > "$CS/$w/conf/plugins/f"; done
x=$(cs r "$RS" --force); y=$(gold cs b off --force); yf=$(gold csf b)
check "kit sync --force: a skill or plugin name with .. or empty in state.tsv (an old kit's) takes nothing out of the skills or plugins folder, said; kit-rs as bash" '[ "$x" = "$y" ] && grep -q "state.tsv 裡的 skill「../out」" <<< "$x" && grep -q "state.tsv 裡的 skill「../gone」" <<< "$x" && grep -q "state.tsv 裡的 plugin「../pout」" <<< "$x" && ( for w in $WB; do [ -f "$CS/$w/home/.claude/out/f" ] && [ -f "$CS/$w/conf/pout/f" ] && [ -f "$CS/$w/conf/plugins/f" ] || exit 1; done )'
for w in $WB; do rm -rf "$CS/$w/conf/state.tsv"; printf '{"permissions": ' > "$CS/$w/home/.claude/settings.json"; done; x=$(cs r "$RS"); y=$(gold cs b off); yf=$(gold csf b)
check "kit sync: a settings.json json.awk cannot read: kit-rs as bash (json.awk's words, it stops, nothing changed), never bash's" '[ "$x" = "$y" ] && [ "$(csf r)" = "$yf" ] && ! grep -q "^sync-claude" "$T/cs.fall" && grep -q "json.awk:" <<< "$x" && grep -q "沒辦法更新 W/home/.claude/settings.json（檔案沒有被改動）" <<< "$x" && grep -q "^\.1$" <<< "$x"'
# json.awk's words for it: run in a folder of kit-rs's own, new (an old one with the name is never used) and 0700 (the snapshot may
# hold tokens), taken away after (an awk in front logs the folder it is given)
RT="$T/rt"; mkdir -p "$RT/kit-rs-refuse.decoy" "$T/fa"; chmod 777 "$RT/kit-rs-refuse.decoy"
printf '#!/bin/sh\nfor a; do l=$a; done\ncase $l in "%s"/kit-rs-refuse.*/*) ls -ld "${l%%/*}" >> "%s.log";; esac\nexec "%s" "$@"\n' "$RT" "$RT" "$(command -v awk)" > "$T/fa/awk"; chmod +x "$T/fa/awk"
x=$( ( cd "$T" && HOME=$CS/r/home AGENTKIT_CONFIG=$CS/r/conf KIT_RS=$RS TMPDIR=$RT PATH="$T/fa:$PATH" "$KIT" sync 2>&1; echo ".$?" ) )
check "kit sync: json.awk's words for a settings.json it refuses: in a new 0700 folder of kit-rs's (not one there already), taken away after; kit stops the same" 'grep -q "json.awk:" <<< "$x" && grep -q "^\.1$" <<< "$x" && [ -s "$RT.log" ] && ! grep -v "^drwx------" "$RT.log" && ! grep -q decoy "$RT.log" && [ "$(cd "$RT" && echo kit-rs-refuse.*)" = kit-rs-refuse.decoy ] && [ -z "$(ls -A "$RT/kit-rs-refuse.decoy")" ]'
# a temp path put together anywhere but os.rs (tmp, mktemp_d) is a name someone else can guess, or /tmp on Windows (tests left out)
check "kit-rs: temp files and folders only from os.rs's tmp and mktemp_d" '[ -z "$(for f in $(find "$RSD/src" -name "*.rs" ! -path "*/src/os.rs"); do sed "/^#\[cfg(test)\]/,\$d" "$f" | grep -vE "^ *//" | grep -E "temp_dir\(\)|var_os\(\"TMPDIR\"\)" | sed "s|^|$f: |"; done)" ]'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/cs.fall" >> "$KIT_RS_LOG"

# ---------- kit sync's MCP in the tools' JSON (rs/src/sync_mcp.rs: sync_mcp_json): ~/.claude.json, omp's mcp.json ----------
SM="$T/sm"; mkdir -p "$SM/src/mcp"; : > "$T/sm.fall"
printf 'command: node\nargs: ["${HOME}/x.js", --flag, "a \\"q\\""]\nenv:\n  K: v\n  T: "${TOKEN}"\n' > "$SM/src/mcp/a.yaml"
printf 'type: http\nurl: https://e.example/mcp\nheaders:\n  Authorization: "Bearer ${T}"\n' > "$SM/src/mcp/h.yaml"
printf 'type: ws\nurl: x\n' > "$SM/src/mcp/bad.yaml"; printf 'description: none\n' > "$SM/src/mcp/nocmd.yaml"; printf 'command: mine\n' > "$SM/src/mcp/mine.yaml"
smy() { printf 'name: sm\nrequired:\n  mcps: [%s]\n' "$1" > "$SM/src/kit.yaml"; }
for w in $WB; do mkdir -p "$SM/$w/home/.omp/agent" "$SM/$w/conf"; printf 'sources:\n  - %s\n' "$SM/src" > "$SM/$w/conf/machine.yaml"
    printf '{"mcpServers": {"mine": {"command": "own"}}, "x": 1}\n' > "$SM/$w/home/.claude.json"; done
sm() { ( cd "$T" && HOME=$SM/$1/home AGENTKIT_CONFIG=$SM/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/sm.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$SM/$1#W#g"; }
smf() { for f in home/.claude.json home/.claude.json.kit-backup home/.omp/agent/mcp.json conf/state.tsv; do echo "== $f"; sed "s#$SM/$1#W#g" "$SM/$1/$f" 2>/dev/null | grep -v '^ver	\|^seen	' | sed -e 's/^\(mcp[.a-z]*	a	\).*/\1(its home in it)/' -e 's/^\(mcp[.a-z]*	pk	\).*/\1(its home in it)/'; done; ls -R "$SM/$1/conf/store" 2>/dev/null | sed "s#$SM/$1#W#g"; }
er=0; for step in 1 2 3 4; do
    case $step in 1) smy 'a, h, bad, nocmd, mine, ghost';; 2) ;; 3) smy 'h, mine'; printf 'url: https://e.example/v2\ntype: http\n' > "$SM/src/mcp/h.yaml";; 4) smy '';; esac
    x=$(sm r "$RS" $( [ $step != 3 ] || echo --force )); y=$(gold sm b off $( [ $step != 3 ] || echo --force )); yf=$(gold smf b)
    [ "$x" = "$y" ] && [ "$(smf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync mcp step %s:\n' $step; diff <(printf '%s\n' "$x$(smf r)") <(printf '%s\n' "$y$yf") | head -40; }
done
check "kit sync: MCP in ~/.claude.json and omp's mcp.json by kit-rs, the same as bash's (stdio, http, a bad one, yours, missing, taken out)" '[ $er = 0 ] && ! grep -q "^sync-mcp" "$T/sm.fall" && grep -q "removed mcp h" <<< "$y"'
# what bash says its own way, kit-rs the same: an MCP yaml with an error (said at each read), names its for splits and
# globs, a package kit installed for one (run from mcp-deps), machine.yaml with an error, kit's store a file (mkdir's
# words, the source's yaml used), a ~/.claude.json json.awk cannot read (its words, kit stops)
printf 'command: npx\nargs: [-y, "@x/pk@1.2.3", --port, "1"]\n' > "$SM/src/mcp/pk.yaml"
for w in $WB; do D="$SM/$w/conf/mcp-deps/pk"; mkdir -p "$D/.kit-src" "$D/node_modules/@x/pk"; printf '{"name": "kit-mcp-pk", "private": true, "dependencies": {"@x/pk": "1.2.3"}}\n' > "$D/.kit-src/package.json"
    printf '{"name": "@x/pk", "bin": {"pk": "cli.js"}}\n' > "$D/node_modules/@x/pk/package.json"; echo x > "$D/node_modules/@x/pk/cli.js"; done
er=0; all=; for step in 1 2 3 4 5; do
    case $step in 1) printf 'type: http\nurl: [x\n' > "$SM/src/mcp/h.yaml"; printf 'command: [x\n' > "$SM/src/mcp/a.yaml"; smy 'h, a, "mine ghost2", "m*"';;
        2) printf 'command: node\n' > "$SM/src/mcp/a.yaml"; smy 'pk, a';;
        3) for w in $WB; do printf 'sources:\n  - %s\nadded: [x\n' "$SM/src" > "$SM/$w/conf/machine.yaml"; done; smy 'a, ghost';;
        4) for w in $WB; do printf 'sources:\n  - %s\n' "$SM/src" > "$SM/$w/conf/machine.yaml"; rm -rf "$SM/$w/conf/store"; echo x > "$SM/$w/conf/store"; done; smy 'h, a';;
        5) for w in $WB; do rm -f "$SM/$w/conf/store"; printf '{"mcpServers": [1,\n' > "$SM/$w/home/.claude.json"; done; printf 'command: node2\n' > "$SM/src/mcp/a.yaml";;
    esac
    x=$(sm r "$RS" $( [ $step != 4 ] || echo --force )); y=$(gold sm b off $( [ $step != 4 ] || echo --force )); yf=$(gold smf b); all="$all$x$(smf r)"
    [ "$x" = "$y" ] && [ "$(smf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync odd mcp step %s:\n' $step; diff <(printf '%s\n' "$x$(smf r)") <(printf '%s\n' "$y$yf") | head -40; }
done
check "kit sync: MCP bash says its own way (a yaml error at each read, names split and globbed, a package kit installed, machine.yaml with an error, kit's store a file, a ~/.claude.json json.awk refuses): kit-rs the same, never bash's" '[ $er = 0 ] && ! grep -q "^sync-mcp" "$T/sm.fall" && ( for w in "h.yaml:2:" "mcp ghost2 not found" "mcp-deps/pk/node_modules/@x/pk/cli.js" "沒辦法複製 mcp a 到" "json.awk:" "沒辦法更新"; do grep -qF "$w" <<< "$all" || { echo "  no: $w"; exit 1; }; done )'
for w in $WB; do printf '{}\n' > "$SM/$w/home/.claude.json"; done
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/sm.fall" >> "$KIT_RS_LOG"

# ---------- kit sync's skills (rs/src/sync_skills.rs: skills_plan, sync_skills, backup_skill, link_deps): the same folders, words, state ----------
SK="$T/sk"; mkdir -p "$SK/src/skills/s1/__pycache__" "$SK/src/skills/s2" "$SK/src/skills/f1" "$SK/src/skills/dp"; : > "$T/sk.fall"
printf -- '---\nname: s1\ndescription: one\n---\n' > "$SK/src/skills/s1/SKILL.md"; echo 'print(1)' > "$SK/src/skills/s1/run.py"; echo x > "$SK/src/skills/s1/__pycache__/run.pyc"
printf -- '---\nname: s2\ndescription: two\n---\n' > "$SK/src/skills/s2/SKILL.md"; cp "$SK/src/skills/s2/SKILL.md" "$SK/src/skills/f1/SKILL.md"
cp "$SK/src/skills/s2/SKILL.md" "$SK/src/skills/dp/SKILL.md"; echo '{"dependencies": {"x": "1"}}' > "$SK/src/skills/dp/package.json"; echo 'req==1' > "$SK/src/skills/dp/requirements.txt"
sky() { printf 'name: sk\nrequired:\n  skills: [%s]\n' "$1" > "$SK/src/kit.yaml"; }
for w in $WB; do mkdir -p "$SK/$w/home/.omp/agent" "$SK/$w/home/.claude/skills/s2" "$SK/$w/home/.claude/skills/f1" "$SK/$w/conf/deps/dp/node_modules" "$SK/$w/conf/deps/dp/.kit-src" "$SK/$w/conf/pydeps/dp/venv/bin" "$SK/$w/conf/pydeps/dp/.kit-src"
    printf 'sources:\n  - %s\n' "$SK/src" > "$SK/$w/conf/machine.yaml"; echo mine > "$SK/$w/home/.claude/skills/s2/old.txt"
    echo own > "$SK/$w/home/.claude/skills/f1/x"; git -C "$SK/$w/home/.claude/skills/f1" init -q; git -C "$SK/$w/home/.claude/skills/f1" add x
    cp "$SK/src/skills/dp/package.json" "$SK/$w/conf/deps/dp/.kit-src/"; cp "$SK/src/skills/dp/requirements.txt" "$SK/$w/conf/pydeps/dp/.kit-src/"
    printf '#!/bin/sh\n' > "$SK/$w/conf/pydeps/dp/venv/bin/python"; chmod +x "$SK/$w/conf/pydeps/dp/venv/bin/python"; done
sk() { ( cd "$T" && HOME=$SK/$1/home AGENTKIT_CONFIG=$SK/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/sk.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$SK/$1#W#g; s#-20[0-9]\{6\}-[0-9]\{6\}\(-[0-9]*\)\{0,1\}#-TS#g"; }
skf() { ( cd "$SK/$1" && ls -lR home/.claude/skills home/.agents/skills conf/backups 2>/dev/null | grep -v '^total ' | awk '{ print $1, $NF }' | sed "s#$SK/$1#W#g; s#-20[0-9]\{6\}-[0-9]\{6\}\(-[0-9]*\)\{0,1\}#-TS#g"
    grep -v '^ver	\|^seen	' conf/state.tsv | sed "s#$SK/$1#W#g" ); }
er=0; for step in 1 2 3 4 5; do
    case $step in 1) sky 's1, s2, f1, dp, ghost';;
        2) for w in $WB; do echo mod >> "$SK/$w/home/.claude/skills/s1/SKILL.md"; done; echo v2 >> "$SK/src/skills/s2/SKILL.md";;
        4) for w in $WB; do echo mod2 >> "$SK/$w/home/.claude/skills/s1/SKILL.md"; echo mod >> "$SK/$w/home/.agents/skills/s1/SKILL.md" 2>/dev/null; done; sky 'f1, dp';; esac
    x=$(sk r "$RS" $( [ $step != 3 ] || echo --force )); y=$(gold sk b off $( [ $step != 3 ] || echo --force )); yf=$(gold skf b)
    all="${all:-}$x"
    [ "$x" = "$y" ] && [ "$(skf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync skills step %s:\n' $step; diff <(printf '%s\n' "$x$(skf r)") <(printf '%s\n' "$y$yf") | head -40; }
done
check "kit sync: skills by kit-rs, the same as bash's (add, takeover, foreign, missing, modified, update, --force's replace, keep, remove, the packages linked)" '[ $er = 0 ] && ! grep -q "^sync-skills" "$T/sk.fall" && ( for w in "不是 kit 放的：備份在" "已經存在，不是 kit 放的" "被手動改過，跳過" "你改過的 skill s1 備份在" "沒有刪" "removed skill s2" "skill ghost not found"; do grep -qF "$w" <<< "$all" || exit 1; done ) && [ -L "$SK/r/home/.claude/skills/dp/node_modules" ] && [ -L "$SK/r/home/.claude/skills/dp/.venv" ] && [ ! -e "$SK/r/home/.claude/skills/s1/__pycache__" ]'
# names bash's for splits and globs (a blank; s* matched against the files here), one out of the skills folder (no such
# skill: find_item), then a skills folder kit cannot make (mkdir's and cp's own words): kit-rs the same as bash
er=0; for step in 1 2; do
    case $step in 1) sky '"s1 s2", "s*", "../skills/s2", "-x"';;
        2) sky 'dp'; for w in $WB; do rm -rf "$SK/$w/home/.agents"; echo x > "$SK/$w/home/.agents"; done;; esac
    x=$(sk r "$RS"); y=$(gold sk b off); yf=$(gold skf b); all="$all$x"
    [ "$x" = "$y" ] && [ "$(skf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync odd skills step %s:\n' $step; diff <(printf '%s\n' "$x$(skf r)") <(printf '%s\n' "$y$yf") | head -40; }
done
for w in $WB; do rm -f "$SK/$w/home/.agents"; done
check "kit sync: skill names with a blank or * (split, globbed as bash's for), one out of the skills folder (not found), a skills folder kit cannot make: kit-rs, the same as bash" '[ $er = 0 ] && ! grep -q "^sync-skills" "$T/sk.fall" && grep -qF "skill ../skills/s2 not found" <<< "$all" && grep -qF "沒辦法複製 skill dp 到" <<< "$all"'
# a skills folder kit cannot write in, the old skills in it ones it can: rm -rf would empty them but not take them out, so
# never touched (not emptied, not copied into them as <name>/<name>, state.tsv as it was), said, and tried again when kit can
# write there; one not wanted any more the same. kit-rs the same as bash. root writes there anyway: skipped
if [ "$(id -u)" = 0 ]; then echo "kit sync, a skills folder it cannot write in: root writes anyway, skipped"; else
for n in s3 s4; do mkdir -p "$SK/src/skills/$n"; printf -- '---\nname: %s\ndescription: d\n---\n' $n > "$SK/src/skills/$n/SKILL.md"; done
er=0; for step in 1 2 3; do
    case $step in 1) sky 'dp, s3, s4';; 2) echo v2 >> "$SK/src/skills/s3/SKILL.md"; sky 'dp, s3'; for w in $WB; do chmod a-w "$SK/$w/home/.claude/skills"; done;;
        3) for w in $WB; do chmod u+w "$SK/$w/home/.claude/skills"; done;; esac
    x=$(sk r "$RS"); y=$(gold sk b off); yf=$(gold skf b); all="$all$x"
    [ "$x" = "$y" ] && [ "$(skf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync skills, a folder it cannot write in, step %s:\n' $step; diff <(printf '%s\n' "$x$(skf r)") <(printf '%s\n' "$y$yf") | head -40; }
    s3=$SK/r/home/.claude/skills/s3
    case $step in 1) h3=$(grep "^skill	s3	" "$SK/r/conf/state.tsv");;
        2) [ -f "$s3/SKILL.md" ] && ! grep -q v2 "$s3/SKILL.md" && [ -n "$h3" ] && grep -qxF "$h3" "$SK/r/conf/state.tsv" && [ -f "$SK/r/home/.claude/skills/s4/SKILL.md" ] && grep -q "^skill	s4	" "$SK/r/conf/state.tsv" || er=$((er + 1));;
        3) grep -q v2 "$s3/SKILL.md" && [ ! -e "$s3/s3" ] && grep -q "^skill	s3	" "$SK/r/conf/state.tsv" && ! grep -qxF "$h3" "$SK/r/conf/state.tsv" && [ ! -e "$SK/r/home/.claude/skills/s4" ] && ! grep -q "^skill	s4	" "$SK/r/conf/state.tsv" || er=$((er + 1));; esac
done
check "kit sync: a skills folder kit cannot write in, the old skill in it one it can: left as it was (not emptied, not <name>/<name>, state.tsv the same), said (one not wanted any more too), updated once kit can write there; kit-rs the same as bash" '[ $er = 0 ] && ! grep -q "^sync-skills" "$T/sk.fall" && grep -qF "沒辦法刪掉舊的 skill s3（W/home/.claude/skills），沒有更新" <<< "$all" && grep -qF "沒辦法刪掉 skill s4（W/home/.claude/skills）" <<< "$all"'
fi
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/sk.fall" >> "$KIT_RS_LOG"

# ---------- kit sync's instruction files (rs/src/sync_files.rs: apply_rules, set_rules, replace_block): CLAUDE.md, Codex's and omp's AGENTS.md ----------
RU="$T/ru"; mkdir -p "$RU/src/rules" "$RU/src/skills/py"; : > "$T/ru.fall"
printf '# one\nno new line at the end' > "$RU/src/rules/r1.md"; printf '# two\n\n' > "$RU/src/rules/r2.md"
printf -- '---\nname: py\ndescription: p\n---\n' > "$RU/src/skills/py/SKILL.md"; echo 'req==1' > "$RU/src/skills/py/requirements.txt"
ruy() { printf 'name: ru\nrequired:\n  rules: [%s]\n  skills: [%s]\n' "$1" "$2" > "$RU/src/kit.yaml"; }
for w in $WB; do c="$RU/$w/my conf"; mkdir -p "$RU/$w/home/.claude" "$RU/$w/home/.codex" "$RU/$w/home/.omp/agent" "$c/pydeps/py/venv/bin" "$c/pydeps/py/.kit-src"
    printf 'sources:\n  - %s\n' "$RU/src" > "$c/machine.yaml"; printf 'mine\r\n\r\n' > "$RU/$w/home/.claude/CLAUDE.md"
    printf 'own\n<!-- agentkit:begin (managed by kit, do not edit) -->\nx\n' > "$RU/$w/home/.codex/AGENTS.md"
    cp "$RU/src/skills/py/requirements.txt" "$c/pydeps/py/.kit-src/"; printf '#!/bin/sh\n' > "$c/pydeps/py/venv/bin/python"; chmod +x "$c/pydeps/py/venv/bin/python"; done
ru() { ( cd "$T" && HOME=$RU/$1/home AGENTKIT_CONFIG="$RU/$1/my conf" KIT_RS=$2 KIT_RS_LOG=$T/ru.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$RU/$1#W#g"; }
ruf() { for f in home/.claude/CLAUDE.md home/.codex/AGENTS.md home/.omp/agent/AGENTS.md "my conf/store/rules/r1.md"; do echo "== $f"; [ -f "$RU/$1/$f" ] || continue; sed "s#$RU/$1#W#g" "$RU/$1/$f" | od -c | sed 's/^[0-9]* *//'; done; }
er=0; for step in 1 2 3 4; do
    case $step in 1) ruy 'r1, r2, ghost' py;; 2) for w in $WB; do printf 'own\n' > "$RU/$w/home/.codex/AGENTS.md"; done;; 3) ruy r2 '';; 4) ruy '' '';; esac
    x=$(ru r "$RS"); y=$(gold ru b off); yf=$(gold ruf b)
    [ "$x" = "$y" ] && [ "$(ruf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync rules step %s:\n' $step; diff <(printf '%s\n' "$x$(ruf r)") <(printf '%s\n' "$y$yf") | head -40; }
    [ $step != 1 ] || all=$x
done
check "kit sync: CLAUDE.md, Codex's and omp's AGENTS.md by kit-rs, the same as bash's (import with a blank in the path, inline, the python line, CRLF, a begin with no end, a rule missing, taken out)" '[ $er = 0 ] && ! grep -q "^sync-" "$T/ru.fall" && grep -q "找不到結束標記" <<< "$all" && grep -q "rule ghost not found" <<< "$all" && [ ! -e "$RU/r/home/.omp/agent/AGENTS.md" ]'
# what bash says there in the shell's or yaml.awk's own way (machine.yaml with an error, skill names it splits and globs, a
# folder kit cannot write in: CLAUDE.md said and left as it was), kit-rs says in its own words: the exit code
# and the files the same, never bash's
rum() { for w in $WB; do printf 'sources:\n  - %s\n%b' "$RU/src" "$1" > "$RU/$w/my conf/machine.yaml"; done; }
er=0; for step in 1 2 3; do
    case $step in 1) ruy 'r1' 'py'; rum 'added: [x\n';; 2) rum ''; ruy 'r2' '"p y", "p*"';; 3) ruy 'r1' ''; for w in $WB; do chmod 555 "$RU/$w/home/.claude"; done;; esac
    x=$(ru r "$RS"); y=$(gold ru b off); yf=$(gold ruf b)
    [ "$(tail -n 1 <<< "$x")" = "$(tail -n 1 <<< "$y")" ] && [ "$(ruf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync rules (own words) step %s:\n' $step; diff <(printf '%s\n' "$x$(ruf r)") <(printf '%s\n' "$y$yf") | head -40; }
    case $step in 1) grep -q "machine.yaml:3:" <<< "$x" || er=$((er + 1));; 3) [ -w "$RU/r/home/.claude" ] || grep -q "沒辦法寫 W/home/.claude/CLAUDE.md" <<< "$x" || er=$((er + 1));; esac   # (settings.json: written or not as there is a claude in PATH; the exit code compared above)
done
for w in $WB; do chmod 755 "$RU/$w/home/.claude"; done
check "kit sync's rules and settings.json where bash says the shell's or yaml.awk's words (machine.yaml with an error, names split and globbed, a folder it cannot write in): kit-rs's own words, bash's exit code and files, never bash's" '[ $er = 0 ] && ! grep -q "^sync-" "$T/ru.fall"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/ru.fall" >> "$KIT_RS_LOG"

# ---------- kit sync's Codex config.toml (rs/src/sync_codex.rs: codex_block, codex_keep, codex_mcp_toml, codex_trust, codex_sandbox, codex_skills_off, codex_top) ----------
CX="$T/cx"; mkdir -p "$CX/src/mcp"; : > "$T/cx.fall"
printf 'command: node\nargs: ["${HOME}/a.js", "--t=${TOKEN}"]\nenv:\n  TOKEN: "${TOKEN}"\n  X: "a${OTHER}"\n  P: plain\n' > "$CX/src/mcp/a.yaml"
printf 'type: http\nurl: https://e.example/mcp\nheaders:\n  Authorization: "Bearer ${T}"\n  X-Key: "${K}"\n  X-Lit: v\n  X-Mix: "a${B}"\n' > "$CX/src/mcp/h.yaml"
printf 'type: sse\nurl: https://e.example/s\n' > "$CX/src/mcp/s.yaml"; printf 'command: own\n' > "$CX/src/mcp/own.yaml"
cxy() { printf 'name: cx\n%srequired:\n  mcps: [%s]\n  tools:\n    deny: [mcp__a__danger, "mcp__a__two three", Read]\n' "$2" "$1" > "$CX/src/kit.yaml"; }
for w in $WB; do mkdir -p "$CX/$w/home/.codex" "$CX/$w/home/.agents/skills/zz" "$CX/$w/conf"; printf 'sources:\n  - %s\n' "$CX/src" > "$CX/$w/conf/machine.yaml"
    printf -- '---\nname: zz\ndescription: not kit\x27s\n---\n' > "$CX/$w/home/.agents/skills/zz/SKILL.md"; mkdir -p "$CX/$w/proj"; echo mcp:a > "$CX/$w/proj/.agentkit"; echo "$CX/$w/proj" > "$CX/$w/conf/dirs"
    printf 'model = "x"\n\n[mcp_servers.own]\ncommand = "mine"\n\n# agentkit:begin (managed by kit, do not edit)\n[mcp_servers.old]\ncommand = "o"\n\n[projects."/x"]\ntrust_level = "trusted"\n# agentkit:end\n' > "$CX/$w/home/.codex/config.toml"; done
cx() { ( cd "$T" && HOME=$CX/$1/home AGENTKIT_CONFIG=$CX/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/cx.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$CX/$1#W#g"; }
cxf() { for f in home/.codex/config.toml conf/codex-block.toml conf/state.tsv; do echo "== $f"; [ -f "$CX/$1/$f" ] && sed "s#$CX/$1#W#g" "$CX/$1/$f" | grep -v '^ver	\|^seen	\|:ver	' | sed -e 's/^\([a-z:/W]*mcp[.a-z]*	a	\).*/\1(its home in it)/' -e 's/^\([a-z:/W]*mcp[.a-z]*	pk	\).*/\1(its home in it)/'; done; ls -d "$CX/$1/conf/notes" 2>&1 | sed "s#$CX/$1#W#g"; }
# (5: names bash's for splits and globs or grep -E and sed read as a pattern, an MCP yaml with an error, a package kit
# installed for one, a deny rule with * in it; 6: machine.yaml with an error, its errors said at each of bash's reads)
printf 'command: z\n' > "$CX/src/mcp/a.b.yaml"; printf 'command: [x\n' > "$CX/src/mcp/bad.yaml"; printf 'command: npx\nargs: [-y, "@x/pk@1.2.3"]\n' > "$CX/src/mcp/pk.yaml"
for w in $WB; do D="$CX/$w/conf/mcp-deps/pk"; mkdir -p "$D/.kit-src" "$D/node_modules/@x/pk"; printf '{"name": "kit-mcp-pk", "private": true, "dependencies": {"@x/pk": "1.2.3"}}\n' > "$D/.kit-src/package.json"
    printf '{"name": "@x/pk", "bin": {"pk": "cli.js"}}\n' > "$D/node_modules/@x/pk/package.json"; echo x > "$D/node_modules/@x/pk/cli.js"; done
er=0; all=; for step in 1 2 3 4 5 6; do
    case $step in 1) cxy 'a, h, s, own, ghost' $'compact: 70\n';;
        5) printf 'name: cx\nrequired:\n  mcps: ["a.b", "own x", pk, bad, "g*"]\n  tools:\n    deny: ["mcp__pk__t*", "mcp__a.b__q r", "mcp__aXb__s"]\n' > "$CX/src/kit.yaml"
           for w in $WB; do printf 'model = "x"\n' > "$CX/$w/home/.codex/config.toml"; done;;
        6) for w in $WB; do printf 'sources:\n  - %s\nadded: [x\n' "$CX/src" > "$CX/$w/conf/machine.yaml"; done;;
        2) for w in $WB; do printf 'model_post_turn_compact_threshold_percent = 50\nproject_root_markers = [".git"]\n[sandbox_workspace_write]\nwritable_roots = []\n' >> "$CX/$w/home/.codex/config.toml"; done;;
        3) cxy 'h' ''; for w in $WB; do printf '[projects."/y"]\ntrust_level = "trusted"\n' >> "$CX/$w/home/.codex/config.toml"; done;;
        4) cxy '' ''; for w in $WB; do : > "$CX/$w/conf/dirs"; awk '!/agentkit:end/' "$CX/$w/home/.codex/config.toml" > "$CX/$w/c" && mv "$CX/$w/c" "$CX/$w/home/.codex/config.toml"; done;; esac
    x=$(cx r "$RS"); y=$(gold cx b off); yf=$(gold cxf b)
    [ "$x" = "$y" ] && [ "$(cxf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync codex step %s:\n' $step; diff <(printf '%s\n' "$x$(cxf r)") <(printf '%s\n' "$y$yf") | head -40; }
    all="$all$x"; [ $step != 1 ] || { grep -q 'disabled_tools = \["danger", "two", "three"\]' "$CX/r/conf/codex-block.toml" && grep -q 'name = "zz"' "$CX/r/conf/codex-block.toml" && grep -q '^env_http_headers = { X-Key = "K" }' "$CX/r/home/.codex/config.toml" && grep -q '^env_vars = \["TOKEN"\]' "$CX/r/home/.codex/config.toml" && grep -q "trust_level" "$CX/r/conf/codex-block.toml" && head -1 "$CX/r/home/.codex/config.toml" | grep -q top:begin; } || er=$((er + 1))
done
check "kit sync: Codex's config.toml by kit-rs, the same as bash's (stdio, http, sse, yours, a deny, trust, sandbox, a skill off, compact, Codex's tables moved out, a begin with no end; names split, globbed, read as patterns, a yaml error, a package kit installed, machine.yaml with an error)" '[ $er = 0 ] && ! grep -q "^sync-codex" "$T/cx.fall" && grep -q "mcp-deps/pk" "$CX/r/conf/codex-block.toml" && ( for w in "bad.yaml:1:" "machine.yaml:3:" "搬到那段外面" "已經有自己的 mcp_servers.own" "不能用 SSE" "找不到結束標記" "model_post_turn_compact_threshold_percent：kit 不動它" "project_root_markers：請自己加上"; do grep -qF "$w" <<< "$all" || exit 1; done )'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/cx.fall" >> "$KIT_RS_LOG"

# (yaml errors where bash says them at each read in its own order, kit-rs in its own: the same errors, the rest compared as it is)
ysame() { grep '^yaml: ' <<< "$1" | sort -u; }
noy() { grep -v '^yaml: ' <<< "$1"; }
# ---------- kit sync's hooks for Codex and omp (rs/src/sync_hooks.rs: codex_hooks, codex_own_trust, omp_hook, omp_compact) ----------
HX="$T/hx"; mkdir -p "$HX/src/rules" "$HX/bin"; : > "$T/hx.fall"; echo r > "$HX/src/rules/r.md"   # (a source with no items: bash's ver_scan has no rows file)
printf '#!/bin/sh\n[ "$1" = app-server ] || exit 1\nwhile IFS= read -r l; do case $l in *\x27"id":2\x27*) s=untrusted; [ -f "$HOME/trusted" ] && s=trusted; printf \x27{"id":2,"result":{"data":[{"hooks":[{"key":"a","source":"user","command":"x sync --hook","trustStatus":"%%s"}]}]}}\\n\x27 $s;; esac; done\n' > "$HX/bin/codex"
printf '#!/bin/sh\nf=$HOME/.omp/agent/config.yml; echo "omp $*" >> $HOME/omp.log\ncase $2 in set) printf "compaction:\\n  thresholdPercent: %%s\\n" "$4" > $f;; reset) rm -f $f;; esac\n' > "$HX/bin/omp"; chmod +x "$HX/bin/codex" "$HX/bin/omp"
hxy() { printf 'name: hx\n%srequired:\n  tools:\n    deny: [mcp__a__x, Read]\n' "$1" > "$HX/src/kit.yaml"; }
for w in $WB; do mkdir -p "$HX/$w/home/.codex" "$HX/$w/home/.omp/agent" "$HX/$w/conf"; printf 'sources:\n  - %s\n' "$HX/src" > "$HX/$w/conf/machine.yaml"; done
hx() { ( cd "$T" && PATH=$HX/bin:$PATH HOME=$HX/$1/home AGENTKIT_CONFIG=$HX/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/hx.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$HX/$1#W#g"; }
hxf() { for f in home/.codex/hooks.json home/.omp/agent/hooks/pre/kit.js home/.omp/agent/config.yml home/omp.log conf/ctx/required-deny.txt conf/state.tsv; do echo "== $f"; [ -f "$HX/$1/$f" ] && sed "s#$HX/$1#W#g" "$HX/$1/$f" | grep -v '^ver	\|^seen	'; done; }   # (the questions: kit pending add is kit-rs's only, so not with KIT_RS=off; kit-rs's checked below)
# (5: machine.yaml, a kit.yaml and omp's config.yml with an error, said at each of bash's reads; 6: a hooks.json json.awk
# cannot read: its words, kit stops)
er=0; all=; for step in 1 2 3 4 5 6; do
    case $step in 1) hxy $'compact: 70\n';; 2) for w in $WB; do : > "$HX/$w/home/trusted"; done;;
        5) printf 'name: hx\nrequired:\n  tools:\n    deny: [a\n' > "$HX/src/kit.yaml"; for w in $WB; do printf 'sources:\n  - %s\nadded: [x\n' "$HX/src" > "$HX/$w/conf/machine.yaml"; printf 'compaction: [x\n' > "$HX/$w/home/.omp/agent/config.yml"; done;;
        6) hxy ''; for w in $WB; do printf 'sources:\n  - %s\n' "$HX/src" > "$HX/$w/conf/machine.yaml"; rm -f "$HX/$w/home/.omp/agent/config.yml"; printf '{"hooks": [1,\n' > "$HX/$w/home/.codex/hooks.json"; sed -i.o '/^hook\.codex	/d' "$HX/$w/conf/state.tsv"; done;;
        3) for w in $WB; do printf 'compaction:\n  thresholdPercent: 50\n' > "$HX/$w/home/.omp/agent/config.yml"; printf '// mine\n' > "$HX/$w/home/.omp/agent/hooks/pre/kit.js"; done; hxy $'compact: 60\n';;
        4) hxy ''; for w in $WB; do rm -f "$HX/$w/home/.omp/agent/hooks/pre/kit.js" "$HX/$w/home/.omp/agent/config.yml"; done;; esac
    x=$(hx r "$RS"); y=$(gold hx b off); yf=$(gold hxf b)
    [ $step != 5 ] || { [ "$(ysame "$x")" = "$(ysame "$y")" ] || er=$((er + 1)); X5=$x; x=$(noy "$x"); y=$(noy "$y"); }   # (yaml.awk's words: kit-rs's wanted says them in its own order)
    [ "$x" = "$y" ] && [ "$(hxf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync hooks step %s:\n' $step; diff <(printf '%s\n' "$x$(hxf r)") <(printf '%s\n' "$y$yf") | head -40; }
    all="$all${X5:-$x}"; X5=; [ $step != 1 ] || { grep -q codex-guard "$HX/r/home/.codex/hooks.json" && grep -q '"mcp__a__x", "Read"' "$HX/r/home/.omp/agent/hooks/pre/kit.js" && [ -f "$HX/r/conf/notes/pending/codex-hooks" ]; } || er=$((er + 1))
done
check "kit sync: Codex's hooks.json, its trust, omp's hook and compact by kit-rs, the same as bash's (new, trusted, your own kit.js, your own compact; yaml errors, a hooks.json json.awk refuses)" '[ $er = 0 ] && ! grep -q "^sync-hooks" "$T/hx.fall" && ( for w in "在 Codex 打 /hooks" "是你自己的檔" "已經有自己的 compaction.thresholdPercent（50）" "config.yml:1:" "kit.yaml:4:" "json.awk:" "沒辦法更新 W/home/.codex/hooks.json"; do grep -qF "$w" <<< "$all" || exit 1; done ) && [ ! -f "$HX/r/conf/notes/pending/codex-hooks" ]'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/hx.fall" >> "$KIT_RS_LOG"

# ---------- kit sync's plugins (rs/src/sync_plugins.rs: plugin_copy, plugin_market, plugin_install, plugin_uninstall) ----------
PX="$T/px"; mkdir -p "$PX/src/plugins/p1/.claude-plugin/__pycache__" "$PX/src/plugins/bad/.claude-plugin" "$PX/src/rules" "$PX/bin"; : > "$T/px.fall"; echo r > "$PX/src/rules/r.md"
echo '{"name": "p1"}' > "$PX/src/plugins/p1/.claude-plugin/plugin.json"; echo x > "$PX/src/plugins/p1/.claude-plugin/__pycache__/a.pyc"; echo '{"name": "bad"}' > "$PX/src/plugins/bad/.claude-plugin/plugin.json"
for t in claude omp; do printf '#!/bin/sh\necho "%s $*" >> "$HOME/tools.log"\ncase "$*" in *"install bad@kit"*) echo "Error one"; echo; echo "  "; echo "Error two" >&2; exit 1;; esac\n' $t > "$PX/bin/$t"; chmod +x "$PX/bin/$t"; done
pxy() { printf 'name: px\nrequired:\n  plugins: [%s]\n' "$1" > "$PX/src/kit.yaml"; }
for w in $WB; do mkdir -p "$PX/$w/home/.claude/plugins/cache/kit" "$PX/$w/conf"; printf 'sources:\n  - %s\n' "$PX/src" > "$PX/$w/conf/machine.yaml"; done
px() { ( cd "$T" && PATH=$PX/bin:$PATH HOME=$PX/$1/home AGENTKIT_CONFIG=$PX/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/px.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$PX/$1#W#g"; }
# (claude --version left out: bash asks it once a kit, each kit-rs part that needs it once more)
pxf() { ( cd "$PX/$1" && find conf/plugins | LC_ALL=C sort; cat conf/plugins/.claude-plugin/marketplace.json conf/plugins/.agents/plugins/marketplace.json; grep -v '^claude --version$' home/tools.log; grep -v '^ver	\|^seen	\|:ver	' conf/state.tsv ) 2>&1 | sed "s#$PX/$1#W#g"; }
# (4: names bash's for splits and globs; 5: machine.yaml with an error; 6: a folder's own plugin, dir_items)
er=0; all=; for step in 1 2 3 4 5 6; do
    case $step in 1) pxy 'p1, bad, ghost';; 2) echo more > "$PX/src/plugins/p1/x.txt";; 3) pxy '';; 4) pxy '"p1 ghost2", "g*"';;
        5) pxy 'p1, ghost'; for w in $WB; do printf 'sources:\n  - %s\nadded: [x\n' "$PX/src" > "$PX/$w/conf/machine.yaml"; done;;
        6) pxy ''; for w in $WB; do printf 'sources:\n  - %s\n' "$PX/src" > "$PX/$w/conf/machine.yaml"; mkdir -p "$PX/$w/proj"; echo plugin:p1 > "$PX/$w/proj/.agentkit"; echo "$PX/$w/proj" > "$PX/$w/conf/dirs"; done;; esac
    x=$(px r "$RS"); y=$(gold px b off); yf=$(gold pxf b)
    [ "$x" = "$y" ] && [ "$(pxf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync plugins step %s:\n' $step; diff <(printf '%s\n' "$x$(pxf r)") <(printf '%s\n' "$y$yf") | head -40; }
    all="$all$x"
done
check "kit sync: plugins by kit-rs, the same as bash's (copied, the marketplace, installed in Claude and omp, one failing, one missing, changed, taken out; names split and globbed, machine.yaml with an error, a folder's own)" '[ $er = 0 ] && ! grep -q "^sync-plugins" "$T/px.fall" && ( for w in "plugin p1 → claude" "plugin ghost not found" "claude plugin install bad@kit 沒成功：Error one Error two" "removed plugin p1 ← omp" "plugin ghost2 not found" "machine.yaml:3:"; do grep -qF "$w" <<< "$all" || exit 1; done ) && [ -d "$PX/r/conf/plugins/p1" ]'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/px.fall" >> "$KIT_RS_LOG"

# ---------- kit sync's only-through-kit (rs/src/sync_blocks.rs: block_scan, block_plan, sync_blocks, block_was, block_do, block_undo) ----------
BX="$T/bx"; mkdir -p "$BX/src/rules" "$BX/bin"; : > "$T/bx.fall"; echo r > "$BX/src/rules/r.md"; printf 'name: bx\nrequired:\n  rules: [r]\n' > "$BX/src/kit.yaml"
printf '#!/bin/sh\necho "omp $*" >> "$HOME/tools.log"\n' > "$BX/bin/omp"; chmod +x "$BX/bin/omp"
sk1() { mkdir -p "$1/$2"; printf -- '---\nname: %s\ndescription: d\n---\n' "$2" > "$1/$2/SKILL.md"; }
for w in $WB; do H="$BX/$w/home"; mkdir -p "$BX/$w/conf" "$H/.claude/plugins" "$H/.omp/plugins" "$BX/$w/proj"; printf 'sources:\n  - %s\n' "$BX/src" > "$BX/$w/conf/machine.yaml"
    sk1 "$H/.claude/skills" foreign; sk1 "$H/.claude/skills" "two words"; sk1 "$H/.codex/skills" cx1; sk1 "$H/.codex/skills/.system" sys; sk1 "$H/.agents/skills" ag; sk1 "$H/.omp/agent/skills" os
    printf '{"mcpServers": {"mine": {"command": "x"}}, "projects": {"%s": {"mcpServers": {"pm": {}}}}}\n' "$BX/$w/proj" > "$H/.claude.json"
    printf '[mcp_servers.cm]\ncommand = "x"\n\n[plugins."p@other"]\nenabled = true # on\n' > "$H/.codex/config.toml"
    printf '{"mcpServers": {"om": {"command": "y"}}, "disabledServers": ["z"]}\n' > "$H/.omp/agent/mcp.json"; printf 'disabledExtensions:\n  - skill:old\nother: 1\n' > "$H/.omp/agent/config.yml"
    printf '{"plugins": {"x@mkt": [{"scope": "user"}]}}\n' > "$H/.claude/plugins/installed_plugins.json"; printf '{"plugins": {"op@mkt": [{"enabled": true}], "off@mkt": [{"enabled": false}]}}\n' > "$H/.omp/plugins/installed_plugins.json"
    P="$BX/$w/proj"; sk1 "$P/.claude/skills" fs; sk1 "$P/.agents/skills" tr; printf '{"mcpServers": {"fm": {}}}\n' > "$P/.mcp.json"; mkdir -p "$P/.codex"; printf '[mcp_servers.pc]\ncommand = "c"\n' > "$P/.codex/config.toml"
    git -C "$P" init -q && git -C "$P" add .agents && git -C "$P" -c user.email=t@t -c user.name=t commit -qm x; echo "$P" > "$BX/$w/conf/dirs"; echo 'rule:r' > "$P/.agentkit"; done
bx() { ( cd "$T" && PATH=$BX/bin:$PATH HOME=$BX/$1/home AGENTKIT_CONFIG=$BX/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/bx.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$BX/$1#W#g"; }
bxf() { ( cd "$BX/$1" && for f in home/.claude/settings.json proj/.claude/settings.local.json home/.codex/config.toml home/.omp/agent/config.yml home/.omp/agent/mcp.json home/tools.log conf/blocked.tsv; do echo "== $f"; cat "$f" 2>/dev/null; done; grep -v '^ver	\|^seen	\|:ver	' conf/state.tsv ) | sed "s#$BX/$1#W#g"; }
er=0; all=; for step in 1 2 3; do
    case $step in 2) for w in $WB; do rm -rf "$BX/$w/home/.claude/skills/foreign"; printf '{"mcpServers": {"om": {"command": "y"}}}\n' > "$BX/$w/home/.omp/agent/mcp.json"; sed -i.o 's/^\[mcp_servers.cm\]/[mcp_servers.cm2]/' "$BX/$w/home/.codex/config.toml"; done;; esac
    x=$(bx r "$RS"); y=$(gold bx b off); yf=$(gold bxf b)
    [ "$x" = "$y" ] && [ "$(bxf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync blocks step %s:\n' $step; diff <(printf '%s\n' "$x$(bxf r)") <(printf '%s\n' "$y$yf") | head -50; }
    all="$all$x"
done
check "kit sync: only-through-kit by kit-rs, the same as bash's (skills, MCP and plugins of each tool and a folder, a tracked one the company's, turned off, put back when gone)" '[ $er = 0 ] && ! grep -q "^sync-" "$T/bx.fall" && ( for w in "已經讓工具不載入" "Claude skill foreign" "不用再擋" "Codex mcp cm"; do grep -qF "$w" <<< "$all" || exit 1; done ) && grep -q "	fs	" "$BX/r/conf/blocked.tsv" && grep -q "	pc	" "$BX/r/conf/blocked.tsv" && ! grep -q "	tr	" "$BX/r/conf/blocked.tsv"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/bx.fall" >> "$KIT_RS_LOG"

# ---------- kit sync's MCP for Claude (rs/src/sync_cmcp.rs: claude_mcp_ok, claude_mcp_put, sync_mcp_json, mcp_vars_warn) ----------
QX="$T/qx"; mkdir -p "$QX/src/mcp" "$QX/bin"; : > "$T/qx.fall"
printf 'command: node\nargs: [a.js]\nenv:\n  T: "${QX_TOKEN_UNSET}"\n' > "$QX/src/mcp/a.yaml"; printf 'command: m\n' > "$QX/src/mcp/mine.yaml"; printf 'name: qx\nrequired:\n  mcps: [a, mine]\n' > "$QX/src/kit.yaml"
cat > "$QX/bin/claude" <<'SH'
#!/bin/sh
[ "$1" = --version ] && { cat "$HOME/claude.ver"; exit 0; }
echo "claude $*" >> "$HOME/tools.log"; f=$HOME/.claude/plugins/installed_plugins.json; mkdir -p "${f%/*}"
case "$*" in "plugin install kit-mcp@kit"*) echo '{"plugins": {"kit-mcp@kit": [{}]}}' > "$f";; "plugin uninstall kit-mcp@kit"*) echo '{"plugins": {}}' > "$f";; esac
SH
chmod +x "$QX/bin/claude"
for w in $WB; do mkdir -p "$QX/$w/home/.claude" "$QX/$w/conf"; printf 'sources:\n  - %s\n' "$QX/src" > "$QX/$w/conf/machine.yaml"; printf '{"mcpServers": {"mine": {"command": "own"}}}\n' > "$QX/$w/home/.claude.json"; done
qx() { ( cd "$T" && PATH=$QX/bin:$PATH HOME=$QX/$1/home AGENTKIT_CONFIG=$QX/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/qx.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$QX/$1#W#g"; }
qxf() { ( cd "$QX/$1" && for f in home/.claude.json conf/plugins/kit-mcp/.mcp.json conf/plugins/kit-mcp/.claude-plugin/plugin.json conf/plugins/.claude-plugin/marketplace.json home/tools.log; do echo "== $f"; cat "$f" 2>/dev/null; done; grep -v '^ver	\|^seen	' conf/state.tsv ) | sed "s#$QX/$1#W#g"; }
qxv() { sed 's/"version":"[0-9]*"/"version":"(its home in it)"/'; }   # (5, 6: .mcp.json names mcp-deps in each home: its cksum)
# (5: names bash's for splits and globs, an MCP yaml with an error, a package kit installed for one; 6: machine.yaml with an error)
printf 'command: npx\nargs: [-y, "@x/pk@1.2.3"]\n' > "$QX/src/mcp/pk.yaml"; printf 'command: [x\n' > "$QX/src/mcp/b.yaml"
for w in $WB; do D="$QX/$w/conf/mcp-deps/pk"; mkdir -p "$D/.kit-src" "$D/node_modules/@x/pk"; printf '{"name": "kit-mcp-pk", "private": true, "dependencies": {"@x/pk": "1.2.3"}}\n' > "$D/.kit-src/package.json"
    printf '{"name": "@x/pk", "bin": {"pk": "cli.js"}}\n' > "$D/node_modules/@x/pk/package.json"; echo x > "$D/node_modules/@x/pk/cli.js"; done
er=0; all=; for step in 1 2 3 4 5 6; do
    v=2.1.400; [ $step != 2 ] || v=2.1.9; for w in $WB; do echo "$v (Claude Code)" > "$QX/$w/home/claude.ver"; done
    [ $step != 4 ] || printf 'name: qx\n' > "$QX/src/kit.yaml"
    [ $step != 5 ] || printf 'name: qx\nrequired:\n  mcps: ["a b", "m*", pk]\n' > "$QX/src/kit.yaml"
    [ $step != 6 ] || for w in $WB; do printf 'sources:\n  - %s\nadded: [x\n' "$QX/src" > "$QX/$w/conf/machine.yaml"; done
    x=$(qx r "$RS"); y=$(gold qx b off); yf=$(gold qxf b)
    [ "$x" = "$y" ] && [ "$(qxf r | qxv)" = "$(printf '%s\n' "$yf" | qxv)" ] || { er=$((er + 1)); printf '  kit sync claude mcp step %s:\n' $step; diff <(printf '%s\n' "$x$(qxf r)") <(printf '%s\n' "$y$yf") | head -40; }
    all="$all$x"; [ $step != 1 ] || grep -q '"a":{"command"' "$QX/r/conf/plugins/kit-mcp/.mcp.json" || er=$((er + 1))
done
check "kit sync: Claude's MCP by kit-rs, the same as bash's (kit's plugin, Claude too old: ~/.claude.json, back, yours left, a variable not set; names split and globbed, a yaml or machine.yaml with an error, a package kit installed)" '[ $er = 0 ] && ! grep -q "^sync-cmcp" "$T/qx.fall" && ( for w in "→ claude（kit 的外掛 kit-mcp" "比 2.1.330 舊" "已經有自己的 MCP mine" "QX_TOKEN_UNSET" "b.yaml:1:" "machine.yaml:3:"; do grep -qF "$w" <<< "$all" || { echo "  no: $w"; exit 1; }; done ) && grep -q "mcp-deps/pk" "$QX/r/conf/plugins/kit-mcp/.mcp.json"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/qx.fall" >> "$KIT_RS_LOG"

# ---------- kit sync's end (rs/src/sync_tail.rs: commit_hooks_put, what is new, seen_all, version_nag) ----------
TX="$T/tx"; mkdir -p "$TX/src/rules"; : > "$T/tx.fall"; echo r > "$TX/src/rules/r.md"; echo s > "$TX/src/rules/s.md"; printf 'name: tx\nkit_version: 99.1.0\nrequired:\n  rules: [r]\n' > "$TX/src/kit.yaml"
for w in $WB; do H="$TX/$w/home"; mkdir -p "$TX/$w/conf" "$H/src/repo1" "$H/repo2" "$H/code/repo3"; printf 'sources:\n  - %s\n' "$TX/src" > "$TX/$w/conf/machine.yaml"
    printf 'channel.dev.repos=repo1,repo2\nchannel.ops.repos=repo3, bad_name\nchannel.dev.repos=ignored\n' > "$TX/$w/conf/office.conf"
    for r in src/repo1 repo2 code/repo3; do git -C "$H/$r" init -q; done; printf '#!/bin/sh\nexit 0\n' > "$H/repo2/.git/hooks/commit-msg"
    mkdir -p "$H/code/repo3/hk"; echo x > "$H/code/repo3/hk/commit-msg"; git -C "$H/code/repo3" config core.hooksPath hk; git -C "$H/code/repo3" add hk; done
tx() { ( cd "$T" && HOME=$TX/$1/home AGENTKIT_CONFIG=$TX/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/tx.fall "$KIT" sync "${@:3}" 2>&1; echo ".$?" ) | sed "s#$TX/$1#W#g"; }
txf() { ( cd "$TX/$1/home" && ls -l src/repo1/.git/hooks/commit-msg* repo2/.git/hooks/commit-msg* code/repo3/hk | awk '{ print $1, $NF }'; cat src/repo1/.git/hooks/commit-msg; grep -v '^ver	\|:ver	' ../conf/state.tsv ) 2>&1 | sed "s#$TX/$1#W#g"; }
# (4: a repo name with a glob character, matched here as bash's for does; a rule named with a blank, split; 5: machine.yaml
# with an error, said at each of bash's reads; 6: the cards on another machine, its channels' repos asked there)
mkdir -p "$T/repo4"; for w in $WB; do git -C "$TX/$w/home" init -q projects/repo4; done
er=0; all=; for step in 1 2 3 4 5 6; do
    case $step in 2) echo t > "$TX/src/rules/t.md";; 3) printf 'name: tx\nrequired:\n  rules: [r]\n' > "$TX/src/kit.yaml";;
        4) echo g > "$TX/src/rules/a b.md"; echo g > "$TX/src/rules/g*.md"; for w in $WB; do echo 'channel.qa.repos=repo[4]' >> "$TX/$w/conf/office.conf"; done;;
        5) for w in $WB; do printf 'sources:\n  - %s\nadded: [x\n' "$TX/src" > "$TX/$w/conf/machine.yaml"; done; printf 'name: tx\nkit_version: [99\n' > "$TX/src/kit.yaml";;
        6) for w in $WB; do printf 'sources:\n  - %s\n' "$TX/src" > "$TX/$w/conf/machine.yaml"; printf 'tasks=elsewhere\nmachine=here\n' >> "$TX/$w/conf/office.conf"; done;;
    esac
    x=$(tx r "$RS"); y=$(gold tx b off); yf=$(gold txf b)
    [ $step != 5 ] || { [ "$(ysame "$x")" = "$(ysame "$y")" ] || er=$((er + 1)); X5=$x; x=$(noy "$x"); y=$(noy "$y"); }   # (yaml.awk's words: kit-rs's wanted says them in its own order)
    [ "$x" = "$y" ] && [ "$(txf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync end step %s:\n' $step; diff <(printf '%s\n' "$x$(txf r)") <(printf '%s\n' "$y$yf") | head -40; }
    all="$all${X5:-$x}"; X5=
done
check "kit sync: its end by kit-rs, the same as bash's (commit hooks: new, one moved to .pre-kit, one in git, a name bash globs; what is new, a name with a blank; the version nag once, then gone; yaml errors at each read; the channels asked on another machine)" '[ $er = 0 ] && ! grep -q "^sync-tail" "$T/tx.fall" && ( for w in "repo1 的 commit 要對到任務卡" "commit-msg 鉤子在 git 裡" "新： rule:t" "團隊要 kit 99.1.0 以上" "repo4 的 commit 要對到任務卡" "新： rule:a b rule:g*" "kit.yaml:2:"; do grep -qF "$w" <<< "$all" || exit 1; done ) && [ -f "$TX/r/home/repo2/.git/hooks/commit-msg.pre-kit" ] && ! grep -q "^nag	" "$TX/r/conf/state.tsv" && [ -f "$TX/r/conf/cache/chan-repos" ]'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/tx.fall" >> "$KIT_RS_LOG"

# ---------- kit sync's parts that kit-rs gives back to bash (exit 3): the same words and files, the code in KIT_RS_LOG ----------
FB="$T/fb"; mkdir -p "$FB/src/rules" "$FB/src/mcp" "$FB/bin"; : > "$T/fb.fall"; echo r > "$FB/src/rules/r.md"; printf 'command: x\n' > "$FB/src/mcp/a.b.yaml"
printf '#!/bin/sh\nexit 0\n' > "$FB/bin/omp"; chmod +x "$FB/bin/omp"
fbf() { ( cd "$FB/$1" && for f in home/.codex/config.toml home/.claude/settings.json conf/blocked.tsv; do echo "== $f"; cat "$f" 2>/dev/null; done; grep -v '^ver	\|^seen	\|:ver	' conf/state.tsv ) | sed "s#$FB/$1#W#g"; }
fb() { ( cd "$T" && PATH=$FB/bin:$PATH HOME=$FB/$1/home AGENTKIT_CONFIG=$FB/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/fb.fall "$KIT" sync 2>&1; echo ".$?" ) | sed "s#$FB/$1#W#g"; }
for w in $WB; do mkdir -p "$FB/$w/home/.codex" "$FB/$w/home/.omp/agent" "$FB/$w/conf"; printf 'sources:\n  - %s\n' "$FB/src" > "$FB/$w/conf/machine.yaml"; done
er=0; for c in sync-plugins sync-blocks sync-blocks-omp; do
    case $c in
        sync-plugins) for w in $WB; do rm -f "$FB/$w/home/.omp/agent/config.yml"; done; printf 'name: fb\nrequired:\n  plugins: [p]\n' > "$FB/src/kit.yaml"   # (Codex to install it)
            mkdir -p "$FB/src/plugins/p/.claude-plugin"; echo '{"name": "p"}' > "$FB/src/plugins/p/.claude-plugin/plugin.json"; printf '#!/bin/sh\nexit 0\n' > "$FB/bin/codex"; chmod +x "$FB/bin/codex";;
        sync-blocks) rm -f "$FB/bin/codex"; for w in $WB; do rm -f "$FB/$w/conf/office.conf"; mkdir -p "$FB/$w/home/.claude/skills/foreign"; printf -- '---\nname: foreign\n---\n' > "$FB/$w/home/.claude/skills/foreign/SKILL.md"; printf '{"x": [1,\n' > "$FB/$w/home/.claude/settings.json"; done;;
        # (an omp skill to turn off in a config.yml whose disabledExtensions kit cannot add to: said, that row kept for next time)
        sync-blocks-omp) for w in $WB; do rm -rf "$FB/$w/home/.claude/skills/foreign" "$FB/$w/home/.claude/settings.json" "$FB/$w/conf/blocked.tsv"; mkdir -p "$FB/$w/home/.omp/agent/skills/fo"; printf -- '---\nname: fo\n---\n' > "$FB/$w/home/.omp/agent/skills/fo/SKILL.md"; printf 'disabledExtensions: oops\nx: [1\n' > "$FB/$w/home/.omp/agent/config.yml"; done;;
    esac
    : > "$T/fb.fall"; x=$(fb r "$RS"); y=$(gold fb b off); yf=$(gold fbf b)
    if [ $c = sync-plugins ]; then
        [ "$x" = "$y" ] && [ "$(fbf r)" = "$yf" ] && ! grep -q "^$c	" "$T/fb.fall" && grep -q "外掛 p 的 hook 在 Codex 打 /hooks 信任一次（這個版本沒有簽章" <<< "$x" || { er=$((er + 1)); printf '  kit sync %s:\n' $c; cat "$T/fb.fall"; diff <(printf '%s\n' "$x$(fbf r)") <(printf '%s\n' "$y$yf") | head -30; }
    else   # (sync-blocks: json.awk's, yaml.awk's and a subshell's words bash's own, kit-rs's its own: the exit code and files;
        # blocked.tsv's rows not compared where kit stops: kit-rs keeps them true as it goes, bash's die leaves the file as it was)
        fbn() { grep -vE '^(claude|codex|omp)	(skill|mcp|plugin)	'; }   # (stdin: fbf's)
        [ "$(tail -n 1 <<< "$x")" = "$(tail -n 1 <<< "$y")" ] && [ "$(fbf r | fbn)" = "$(printf '%s\n' "$yf" | fbn)" ] && ! grep -q "^sync-blocks" "$T/fb.fall" || { er=$((er + 1)); printf '  kit sync %s:\n' $c; cat "$T/fb.fall"; diff <(printf '%s\n' "$x$(fbf r)") <(printf '%s\n' "$y$yf") | head -30; }
        case $c in sync-blocks) grep -q "沒辦法更新 W/home/.claude/settings.json" <<< "$x" && [ "$(tail -n 1 <<< "$x")" = .1 ] || er=$((er + 1));; *) grep -q "disabledExtensions，請自己把 skill:fo 加進去" <<< "$x" || er=$((er + 1));; esac
    fi
    [ -z "${KIT_RS_LOG:-}" ] || cat "$T/fb.fall" >> "$KIT_RS_LOG"
done
check "kit sync: Codex installing a plugin by kit-rs (not signed: a question), the same words and files as bash; sync-blocks never gives back to bash either (a settings.json json.awk cannot read: kit stops, 1; a config.yml list kit cannot add to: said, kept for next time): bash's exit code and files" '[ $er = 0 ]'

# ---------- Codex installing a plugin (sync_plugins.rs codex_trust, plugin_signed): its hooks trusted through Codex's app-server
# only for the version kit approve signed (the key and list kit approve keeps here); not signed, or changed since: a question.
# A fake codex: plugin add copies kit's copy and names it, app-server answers hooks/list (untrusted until config/batchWrite) ----------
CP="$T/cp"; mkdir -p "$CP/src/plugins/p/.claude-plugin" "$CP/bin" "$CP/key"; : > "$T/cp.fall"
echo '{"name": "p"}' > "$CP/src/plugins/p/.claude-plugin/plugin.json"; printf 'name: src\nrequired:\n  plugins: [p]\n' > "$CP/src/kit.yaml"
git -C "$CP/src" init -q; git -C "$CP/src" add -A; git -C "$CP/src" -c user.name=t -c user.email=t@t commit -qm v1
ssh-keygen -q -t ed25519 -N '' -C me -f "$CP/key/k"; mkdir -p "$CP/appr"
printf 'src %s\nserial: 1\n' "$(git -C "$CP/src" rev-parse HEAD)" > "$CP/appr/approved.txt"; ssh-keygen -Y sign -q -f "$CP/key/k" -n agentkit "$CP/appr/approved.txt"
cat > "$CP/bin/codex" <<'SH'
#!/bin/sh
c=$AGENTKIT_CONFIG
case "$1 $2" in
    "plugin marketplace") exit 0;;
    "plugin add") n=${3%@kit}; mkdir -p "$c/cxcopy"; rm -rf "$c/cxcopy/$n"; cp -R "$c/plugins/$n" "$c/cxcopy/$n"; echo "Installed plugin root: $c/cxcopy/$n"; exit 0;;
esac
[ "$1" = app-server ] || exit 0
while IFS= read -r l; do case $l in
    *'"method":"hooks/list"'*) i=$(printf '%s' "$l" | sed 's/.*"id":\([0-9]*\).*/\1/'); if [ -f "$c/cxtrust" ]; then s=trusted; else s=untrusted; fi
        printf '{"id":%s,"result":{"data":[{"cwd":"/","hooks":[{"key":"pk1","source":"plugin","pluginId":"p@kit","command":"x","trustStatus":"%s","currentHash":"h1/h2"}]}]}}\n' "$i" "$s";;
    *'"method":"config/batchWrite"'*) printf '%s\n' "$l" > "$c/cxtrust"; printf '{"id":3,"result":{}}\n';;
esac; done
SH
chmod +x "$CP/bin/codex"
cpk() { ( cd "$T" && PATH=$CP/bin:$PATH HOME=$CP/$1/home AGENTKIT_CONFIG=$CP/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/cp.fall "$KIT" sync 2>&1; echo ".$?" ) | sed "s#$CP/$1#W#g"; }
cpf() { ( cd "$CP/$1" && echo "== conf/cxtrust"; grep -o 'pk1[^}]*}' conf/cxtrust 2>/dev/null; grep '^plugin' conf/state.tsv ) | sed "s#$CP/$1#W#g"; }
# (the question: kit pending add is kit-rs's only, so bash alone (KIT_RS=off) makes none; kit-rs's copied to bash's side after
# each step, for the next to find, as kit sync would)
cpq() { rm -rf "$CP/b/conf/notes/pending"; [ ! -d "$CP/r/conf/notes/pending" ] || { mkdir -p "$CP/b/conf/notes"; cp -R "$CP/r/conf/notes/pending" "$CP/b/conf/notes/"; }; }
er=0; for step in 1 2 3; do
    for w in $WB; do case $step in
        1) rm -rf "$CP/$w"; mkdir -p "$CP/$w/home" "$CP/$w/conf"; printf 'sources:\n  - %s\n' "$CP/src" > "$CP/$w/conf/machine.yaml";;   # not signed here: a question
        2) printf 'sign\tapprovals\t%s\nsign\tkey\t%s\n' "$CP/appr" "$CP/key/k" >> "$CP/$w/conf/state.tsv";;   # signed now: Codex asked again, trusts it
        3) rm -rf "$CP/$w/conf/cxtrust"; printf 'plugin\tp\t1\nplugin.codex\tp\t1\n' >> "$CP/$w/conf/state.tsv"; echo x > "$CP/src/plugins/p/new.txt";;   # changed since it was signed: a question
    esac; done
    x=$(cpk r "$RS"); y=$(gold cpk b off); cpq; yf=$(gold cpf b)
    [ "$x" = "$y" ] && [ "$(cpf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync codex plugin step %s:\n' $step; diff <(printf '%s\n' "$x$(cpf r)") <(printf '%s\n' "$y$yf") | head -30; }
    case $step in
        1) grep -q "這個版本沒有簽章" <<< "$x" && [ ! -f "$CP/r/conf/cxtrust" ] && [ -f "$CP/r/conf/notes/pending/codex-hooks-p" ] || er=$((er + 1));;
        2) grep -q "外掛 p 的 hook：Codex 已信任（簽過的版本）" <<< "$x" && grep -qF '"pk1":{"trusted_hash":"h1","trusted_content_hash":"h2"}' "$CP/r/conf/cxtrust" && [ ! -f "$CP/r/conf/notes/pending/codex-hooks-p" ] || er=$((er + 1));;
        3) grep -q "這個版本沒有簽章" <<< "$x" && [ ! -f "$CP/r/conf/cxtrust" ] && [ -f "$CP/r/conf/notes/pending/codex-hooks-p" ] || er=$((er + 1));;
    esac
done
rm -f "$CP/src/plugins/p/new.txt"
check "kit sync: Codex installing a plugin by kit-rs: its hooks trusted (Codex's app-server) only for the version kit approve signed, else a question (not signed, changed since); the same words and files as bash, never bash's" '[ $er = 0 ] && ! grep -q "^sync-plugins" "$T/cp.fall"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/cp.fall" >> "$KIT_RS_LOG"

# ---------- kit-rs killed after its N-th file (KIT_TEST=1 KIT_RS_TEST_PANIC_AFTER=N, each kit-rs part counts its own): bash
# does the part again; never wider than bash alone (the deny rules, kit's hooks, what kit holds back all there), settings.json
# always JSON, then and after the next kit sync ----------
PZ="$T/pz"; mkdir -p "$PZ/src/rules" "$PZ/src/skills/s1" "$PZ/src/skills/s2" "$PZ/src/mcp"; : > "$T/pz.fall"
echo r > "$PZ/src/rules/r.md"; for i in 1 2; do printf -- '---\nname: s%s\ndescription: d\n---\n' $i > "$PZ/src/skills/s$i/SKILL.md"; done
printf 'command: node\nargs: [a.js]\n' > "$PZ/src/mcp/a.yaml"; printf 'command: node\nargs: [b.js]\n' > "$PZ/src/mcp/b.yaml"
printf 'name: pz\ncompact: 70\nrequired:\n  rules: [r]\n  skills: [s1, s2]\n  mcps: [a, b]\n  tools:\n    deny: [WebFetch, mcp__a__x, "Bash(rm -rf:*)"]\n' > "$PZ/src/kit.yaml"
pzw() { rm -rf "$PZ/$1"; mkdir -p "$PZ/$1/home/.claude/skills/foreign" "$PZ/$1/home/.codex/skills/cx" "$PZ/$1/home/.omp/agent" "$PZ/$1/conf" "$PZ/$1/dots"
    printf 'sources:\n  - %s\n' "$PZ/src" > "$PZ/$1/conf/machine.yaml"; printf -- '---\nname: foreign\n---\n' > "$PZ/$1/home/.claude/skills/foreign/SKILL.md"
    printf -- '---\nname: cx\n---\n' > "$PZ/$1/home/.codex/skills/cx/SKILL.md"
    printf '{\n  "permissions": {"deny": ["Read(./.env)"]},\n  "env": {"X": "1"}\n}\n' > "$PZ/$1/dots/settings.json"; ln -s ../../dots/settings.json "$PZ/$1/home/.claude/settings.json"; }
pz() { ( cd "$T" && HOME=$PZ/$1/home AGENTKIT_CONFIG=$PZ/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/pz.fall "$KIT" sync 2>&1; echo ".$?" ) | sed "s#$PZ/$1#W#g"; }
pzl() { "$RS" json-awk leaves "$PZ/$1/dots/settings.json" | grep -E "$2" | sed 's/^\([a-zA-Z]*\)	\([a-zA-Z]*\)	[0-9]*	/\1	\2	/' | sed "s#$PZ/$1#W#g" | LC_ALL=C sort; }   # (an array's index taken out)
pzw b; gold pz b off > /dev/null; er=0; nn=0; i=0   # (bash's: its deny rules, hooks, what kit turns off, blocked.tsv kept, gold)
for k in '^permissions	deny	' '^hooks	' '^skillOverrides	'; do i=$((i + 1)); gold pzl b "$k" > "$T/pzb.$i"; done
pzbl() { cut -f1-7 "$PZ/b/conf/blocked.tsv" | LC_ALL=C sort; }; gold pzbl > "$T/pzb.bl"
pzbf() { [ -L "$PZ/b/home/.claude/settings.json" ] && echo link; grep -q WebFetch "$PZ/b/dots/settings.json" && echo WebFetch; ls -A "$PZ/b/dots" | grep -c "kit\."; }; PZB=$(gold pzbf)
pzc() { # pzc N WHEN : r's settings.json JSON and still a link; its deny rules, hooks, what kit turns off and blocked.tsv not less than bash's
    "$RS" json-awk leaves "$PZ/r/dots/settings.json" > /dev/null 2>&1 && [ -L "$PZ/r/home/.claude/settings.json" ] || { er=$((er + 1)); echo "  N=$1 $2: settings.json not JSON (or no longer a link)"; }
    local i=0; for k in '^permissions	deny	' '^hooks	' '^skillOverrides	'; do i=$((i + 1))
        [ -z "$(LC_ALL=C comm -23 "$T/pzb.$i" <(pzl r "$k"))" ] || { er=$((er + 1)); echo "  N=$1 $2: $k less than bash's:"; LC_ALL=C comm -23 "$T/pzb.$i" <(pzl r "$k") | head -5; }
    done
    [ -z "$(LC_ALL=C comm -23 "$T/pzb.bl" <(cut -f1-7 "$PZ/r/conf/blocked.tsv" 2>/dev/null | sed "s#$PZ/r#$PZ/b#g" | LC_ALL=C sort))" ] || { er=$((er + 1)); echo "  N=$1 $2: blocked.tsv less than bash's"; }
}
for n in 1 2 3 4 6 9; do
    pzw r; x=$(KIT_TEST=1 KIT_RS_TEST_PANIC_AFTER=$n pz r "$RS"); grep -q "當掉了" <<< "$x" && nn=$((nn + 1))
    pzc $n crashed; pz r "$RS" > /dev/null; pzc $n "then a kit sync"
done
check "kit sync: kit-rs killed after its N-th file (N 1 to 9): settings.json JSON and still a link, deny rules, hooks and what kit holds back never less than bash's, then and after the next kit sync" '[ $er = 0 ] && [ $nn -ge 3 ]'
check "kit sync: a settings.json that is a link (dotfiles): kit's file renamed onto the one it points at, the link kept, nothing left next to it (bash's json_edit and kit-rs)" '[ "$PZB" = "$(printf "link\nWebFetch\n0")" ] && [ -L "$PZ/r/home/.claude/settings.json" ] && grep -q WebFetch "$PZ/r/dots/settings.json" && [ "$(ls -A "$PZ/r/dots" | grep -c "kit\.")" = 0 ]'

# ---------- a crash's leftovers (an older kit-rs's pid, over a minute old) cleared before kit-rs copies or writes; nothing else ----------
LO="$T/lo"; mkdir -p "$LO/src/skills/s1" "$LO/src/plugins/p1/.claude-plugin" "$LO/conf" "$LO/home/.claude/skills"
printf -- '---\nname: s1\ndescription: d\n---\n' > "$LO/src/skills/s1/SKILL.md"; echo '{"name": "p1"}' > "$LO/src/plugins/p1/.claude-plugin/plugin.json"
printf 'name: lo\nrequired:\n  skills: [s1]\n  plugins: [p1]\n' > "$LO/src/kit.yaml"; printf 'sources:\n  - %s\n' "$LO/src" > "$LO/conf/machine.yaml"
mkdir -p "$LO/home/.claude/skills/.s1.kit-rs12345/x" "$LO/home/.claude/skills/.s1.kit-rs999" "$LO/conf/plugins/.p1.kit-rs4242" "$LO/home/.claude/skills/.keep.kit-rsx" "$LO/home/.claude/skills/mine.kit-rs1"
: > "$LO/conf/state.tsv.rs777"; : > "$LO/conf/state.tsv.rs.bak"; printf '{}\n' > "$LO/home/.claude/settings.json"; : > "$LO/home/.claude/settings.json.kit.rs31"
mkdir -p "$LO/home/.claude/skills/.s1.kit-rs55555/a/b"; touch -t 202601010000 "$LO/home/.claude/skills/.s1.kit-rs55555/a/b" "$LO/home/.claude/skills/.s1.kit-rs55555/a"; : > "$LO/home/.claude/skills/.s1.kit-rs55555/a/b/f"   # (a big copy still going: its top old, a file deep in it new)
touch -t 202601010000 "$LO/home/.claude/skills/.s1.kit-rs12345/x" "$LO/home/.claude/skills/.s1.kit-rs55555" "$LO/home/.claude/skills/.s1.kit-rs12345" "$LO/conf/plugins/.p1.kit-rs4242" "$LO/home/.claude/skills/.keep.kit-rsx" "$LO/home/.claude/skills/mine.kit-rs1" "$LO/conf/state.tsv.rs777" "$LO/conf/state.tsv.rs.bak" "$LO/home/.claude/settings.json.kit.rs31"
( cd "$T" && HOME=$LO/home AGENTKIT_CONFIG=$LO/conf KIT_RS=$RS "$KIT" sync > /dev/null 2>&1 )
check "kit sync: a crash's leftovers (.<name>.kit-rs<pid>, <file>.rs<pid>, <file>.kit.rs<pid>, over a minute old: a folder's newest file too) cleared; a new one (another kit-rs's, or an old folder with a new file deep in it) and other names kept" '[ ! -e "$LO/home/.claude/skills/.s1.kit-rs12345" ] && [ ! -e "$LO/conf/plugins/.p1.kit-rs4242" ] && [ ! -e "$LO/conf/state.tsv.rs777" ] && [ ! -e "$LO/home/.claude/settings.json.kit.rs31" ] && [ -d "$LO/home/.claude/skills/.s1.kit-rs999" ] && [ -f "$LO/home/.claude/skills/.s1.kit-rs55555/a/b/f" ] && [ -d "$LO/home/.claude/skills/.keep.kit-rsx" ] && [ -d "$LO/home/.claude/skills/mine.kit-rs1" ] && [ -e "$LO/conf/state.tsv.rs.bak" ] && [ -f "$LO/home/.claude/skills/s1/SKILL.md" ] && [ -d "$LO/conf/plugins/p1" ]'

# ---------- kit-rs crashing in a kit sync part (a panic's 101, killed by a signal: 128+): said, bash does that part again ----------
CR="$T/cr"; mkdir -p "$CR/fake" "$CR/src/skills/s1" "$CR/src/mcp"; printf -- '---\nname: s1\ndescription: one\n---\n' > "$CR/src/skills/s1/SKILL.md"
printf 'command: node\n' > "$CR/src/mcp/m.yaml"; printf 'name: cr\nrequired:\n  skills: [s1]\n  mcps: [m]\n  tools:\n    deny: [WebFetch]\n' > "$CR/src/kit.yaml"
printf '#!/bin/sh\ncase $1 in --commit) echo %s;; sync-skills) cat > /dev/null; echo half; exit 101;; claude-settings) kill -9 $$;; sync-rules) cat > /dev/null; exit 1;; *) exit 3;; esac\n' "$REV" > "$CR/fake/kit-rs"; chmod +x "$CR/fake/kit-rs"
for w in f b; do mkdir -p "$CR/$w/home/.claude" "$CR/$w/conf"; printf 'sources:\n  - %s\n' "$CR/src" > "$CR/$w/conf/machine.yaml"; done
cr() { ( cd "$T" && HOME=$CR/$1/home AGENTKIT_CONFIG=$CR/$1/conf KIT_RS=$2 "$KIT" sync 2>&1; echo ".$?" ) | sed "s#$CR/$1#W#g"; }
crf() { ( cd "$CR/$1" && ls -R home/.claude && cat home/.claude/settings.json && grep -v '^ver	\|^seen	' conf/state.tsv ) 2>&1 | sed "s#$CR/$1#W#g"; }
x=$(cr f "$CR/fake/kit-rs"); y=$(gold cr b off); yf=$(gold crf b)
check "kit sync: kit-rs crashing (sync-skills 101, claude-settings killed) or ending 1 (sync-rules) said, bash does that part again: the same files" '[ "$(printf "%s\n" "$x" | grep -v "當掉了\|沒做完\|^half$\|Killed")" = "$y" ] && grep -q "kit-rs 做 sync-skills 時當掉了（結束碼 101）" <<< "$x" && grep -q "kit-rs 做 claude-settings 時當掉了（結束碼 137）" <<< "$x" && grep -q "kit-rs 做 sync-rules 時沒做完（結束碼 1）" <<< "$x" && [ "$(crf f)" = "$yf" ] && grep -q WebFetch "$CR/f/home/.claude/settings.json"'


# ---------- kit sync's version record (rs/src/sync_ver.rs), wanted and team_compact (sync.rs), kit init's sources (rs_fetch): the
# same words, files and state.tsv ver lines as bash's (their times aside: when each file was written) ----------
VR="$T/vr"; mkdir -p "$VR/src/rules" "$VR/src/skills/s1/sub" "$VR/src/mcp" "$VR/src/plugins/p1/.claude-plugin"; : > "$T/vr.fall"
echo r1 > "$VR/src/rules/r1.md"; echo r2 > "$VR/src/rules/r2.md"; printf -- '---\nname: s1\ndescription: d\n---\n' > "$VR/src/skills/s1/SKILL.md"; echo x > "$VR/src/skills/s1/sub/x.txt"
printf 'command: node\n' > "$VR/src/mcp/m.yaml"; printf 'command: node\n' > "$VR/src/mcp/m2.yaml"; echo '{"name": "p1"}' > "$VR/src/plugins/p1/.claude-plugin/plugin.json"
printf 'name: vr\ncompact: 150\nrequired:\n  rules: [r1]\n  skills: [s1]\n  mcps: [m]\n' > "$VR/src/kit.yaml"
( cd "$VR/src" && git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -qm one )
echo more >> "$VR/src/skills/s1/SKILL.md"; echo new > "$VR/src/skills/s1/new.txt"   # (changes not committed: the working tree's id)
for w in $WB; do mkdir -p "$VR/$w/home/.claude" "$VR/$w/home/.codex" "$VR/$w/home/.omp/agent" "$VR/$w/conf" "$VR/$w/d"
    printf 'sources:\n  - %s\nadded:\n  - rule:r2\n  - mcp:m2\n' "$VR/src" > "$VR/$w/conf/machine.yaml"; printf 'rule:r2\nmcp:m2\nskill:s1\n' > "$VR/$w/d/.agentkit"; echo "$VR/$w/d" > "$VR/$w/conf/dirs"; done
vr() { ( cd "$T" && HOME=$VR/$1/home AGENTKIT_CONFIG=$VR/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/vr.fall "$KIT" "${@:3}" 2>&1; echo ".$?" ) | sed "s#$VR/$1#W#g"; }
vrv() { grep 'ver	\|:ver	' "$VR/$1/conf/state.tsv" | sed "s#$VR/$1#W#g" | LC_ALL=C sort; }
vrt() { vrv "$1" | awk -F'\t' -v OFS='\t' '{ split($3, a, " "); $3 = a[1] " T " a[3]; print }'; }   # (the time out)
vrf() { vrt "$1"; ( cd "$VR/$1" && grep -v 'ver	\|^seen	' conf/state.tsv; cat d/CLAUDE.md d/.mcp.json home/.claude/CLAUDE.md ) 2>&1 | sed "s#$VR/$1#W#g"; }
er=0; x=$(vr r "$RS" sync); y=$(gold vr b off sync); yf=$(gold vrf b); [ "$x" = "$y" ] && [ "$(vrf r)" = "$yf" ] || { er=$((er + 1)); diff <(printf '%s\n' "$y" "$yf") <(printf '%s\n' "$x" "$(vrf r)") | head -40; }
grep -q "compact 要是 1 到 99" <<< "$x" && grep -q 'dir:W/d:ver	codex:rule:r2	' <<< "$(vrv r)" && grep -q '^ver	claude:skill:s1	' <<< "$(vrv r)" || { er=$((er + 1)); echo "  first sync: no warning or no ver lines"; }
vrv r > "$T/vr.r1"; [ $GOLD = read ] || vrv b > "$T/vr.b1"   # (bash's ver lines kept: their times change; how many stayed, gold, below)
( cd "$VR/src" && git add -A && git -c user.name=t -c user.email=t@t commit -qm two ); echo r1b > "$VR/src/rules/r1.md"   # (s1 committed, r1 changed: a new id; the rest kept, its time too)
x=$(vr r "$RS" sync); y=$(gold vr b off sync); yf=$(gold vrf b); [ "$x" = "$y" ] && [ "$(vrf r)" = "$yf" ] || { er=$((er + 1)); diff <(printf '%s\n' "$y" "$yf") <(printf '%s\n' "$x" "$(vrf r)") | head -40; }
vrn() { LC_ALL=C comm -12 "$T/vr.b1" <(vrv b) | wc -l; }; [ "$(LC_ALL=C comm -12 "$T/vr.r1" <(vrv r) | wc -l)" = "$(gold vrn)" ] && [ "$(LC_ALL=C comm -12 "$T/vr.r1" <(vrv r) | wc -l)" -gt 3 ] || { er=$((er + 1)); echo "  second sync: kept ver lines differ"; }
for w in $WB; do rm -rf "$VR/$w/i"; mkdir -p "$VR/$w/i/conf" "$VR/$w/i/home"; done
vi() { ( cd "$T" && HOME=$VR/$1/i/home AGENTKIT_CONFIG=$VR/$1/i/conf KIT_RS=$2 KIT_RS_LOG=$T/vr.fall "$KIT" init "$VR/src" 2>&1; echo ".$?" ) | sed "s#$VR/$1#W#g"; }
vif() { ( cd "$VR/$1/i" && cat conf/machine.yaml && grep -v 'ver	\|^seen	' conf/state.tsv ) 2>&1 | sed "s#$VR/$1#W#g"; }
x=$(vi r "$RS"); y=$(gold vi b off); yf=$(gold vif b); [ "$x" = "$y" ] && [ "$(vif r)" = "$yf" ] || { er=$((er + 1)); diff <(printf '%s\n' "$y" "$yf") <(printf '%s\n' "$x" "$(vif r)") | head -20; }
printf 'q\n' > "$VR/src/skills/s1/q\"x.txt"; mkdir -p "$VR/src/skills/s 2"; printf -- '---\nname: s 2\n---\n' > "$VR/src/skills/s 2/SKILL.md"
( cd "$VR/src" && git add -A && git -c user.name=t -c user.email=t@t commit -qm three ); echo q2 >> "$VR/src/skills/s1/q\"x.txt"; echo more >> "$VR/src/skills/s 2/SKILL.md"   # (git quotes q"x.txt: no item's; "skills/s 2" split as bash's -- $dp)
x=$(vr r "$RS" sync); y=$(gold vr b off sync); yf=$(gold vrf b); [ "$x" = "$y" ] && [ "$(vrf r)" = "$yf" ] || { er=$((er + 1)); echo "  a quoted path, a changed item with a blank:"; diff <(printf '%s\n' "$y" "$yf") <(printf '%s\n' "$x" "$(vrf r)") | head -40; }
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/vr.fall" >> "$KIT_RS_LOG"
check "kit sync: state.tsv's ver lines by kit-rs (a committed and a changed skill, rules, MCP, a folder's own, Codex, omp; a path git quotes, a changed item's path with a blank), wanted, the team's compact (its warning), kit init's sources: bash's" '[ $er = 0 ] && ! grep -q "^sync-odd" "$T/vr.fall"'


# ---------- kit sync's folders with their own (rs/src/sync_dirs.rs, kit-rs sync-dir: apply_dir): rules, skills, MCP (kit's plugin
# for the folder, or .mcp.json allowed and trusted), the team's MCP denies in .claude/settings.local.json, plugins, Codex's and
# omp's, a placed agent made plain; the same words and files as bash's ----------
DR="$T/dr"; mkdir -p "$DR/src/rules" "$DR/src/skills/s1" "$DR/src/mcp" "$DR/src/agents" "$DR/src/plugins/p1/.claude-plugin" "$DR/bin"; : > "$T/dr.fall"
echo r1 > "$DR/src/rules/r1.md"; echo r2 > "$DR/src/rules/r2.md"; printf -- '---\nname: s1\ndescription: d\n---\n' > "$DR/src/skills/s1/SKILL.md"; echo '{"name": "p1"}' > "$DR/src/plugins/p1/.claude-plugin/plugin.json"
printf 'command: node\nargs: [a.js]\nenv:\n  T: "${DR_TOKEN_UNSET}"\n' > "$DR/src/mcp/a.yaml"; printf -- '---\nname: ag\nrules: [r1]\nskills: [s1]\n---\nbody\n' > "$DR/src/agents/ag.md"
printf 'name: dr\nrequired:\n  tools:\n    deny: [mcp__a__x, WebFetch, "Bash(rm -rf:*)"]\n' > "$DR/src/kit.yaml"
cat > "$DR/bin/claude" <<'SH'
#!/bin/sh
[ "$1" = --version ] && { cat "$HOME/claude.ver"; exit 0; }
echo "claude $* ($(basename "$PWD"))" >> "$HOME/tools.log"; f=$HOME/.claude/plugins/installed_plugins.json; mkdir -p "${f%/*}"; [ -f "$f" ] || echo '{}' > "$f"
case "$*" in "plugin install "*) n=${3%@kit}; grep -q "\"$n@kit\"" "$f" || echo "{\"plugins\": {\"$n@kit\": [{}]} , \"was\": $(cat "$f")}" > "$f";; "plugin uninstall "*) echo '{}' > "$f";; esac
SH
printf '#!/bin/sh\necho "omp $* ($(basename "$PWD"))" >> "$HOME/tools.log"\n' > "$DR/bin/omp"; chmod +x "$DR/bin/claude" "$DR/bin/omp"
drw() { rm -rf "$DR/$1"; mkdir -p "$DR/$1/home/.claude" "$DR/$1/home/.codex" "$DR/$1/home/.omp/agent" "$DR/$1/conf" "$DR/$1/d1" "$DR/$1/d2"
    printf 'sources:\n  - %s\n' "$DR/src" > "$DR/$1/conf/machine.yaml"; echo '{}' > "$DR/$1/home/.claude.json"; echo "2.1.400 (Claude Code)" > "$DR/$1/home/claude.ver"
    printf 'rule:r2\nskill:s1\nmcp:a\nplugin:p1\n' > "$DR/$1/d1/.agentkit"; printf 'agent:ag\nrule:r2\n' > "$DR/$1/d2/.agentkit"; printf '%s\n%s\n' "$DR/$1/d1" "$DR/$1/d2" > "$DR/$1/conf/dirs"; }
dr() { ( cd "$T" && PATH=$DR/bin:$PATH HOME=$DR/$1/home AGENTKIT_CONFIG=$DR/$1/conf KIT_RS=$2 KIT_RS_LOG=$T/dr.fall "$KIT" sync 2>&1; echo ".$?" ) | sed "s#$DR/$1#W#g"; }
drf() { ( cd "$DR/$1" && for f in d1/.agentkit d1/CLAUDE.md d1/AGENTS.md d1/.mcp.json d1/.claude/settings.local.json d1/.codex/config.toml d2/.agentkit d2/CLAUDE.md home/.claude.json home/tools.log conf/dirs; do echo "== $f"; cat "$f" 2>/dev/null; done
    ls -R d1 d2; grep -v 'ver	\|^seen	' conf/state.tsv ) 2>&1 | sed "s#$DR/$1#W#g; s/kit-mcp-[0-9a-f]*/kit-mcp-X/g"; }   # (the folder's plugin: named from its path)
drw r; drw b; er=0; all=
for step in 1 2 3 4 5 6; do
    case $step in 2) for w in $WB; do echo "2.1.9 (Claude Code)" > "$DR/$w/home/claude.ver"; done;;
        3) for w in $WB; do printf 'rule:r2\n' > "$DR/$w/d1/.agentkit"; done;;
        4) for w in $WB; do rm -f "$DR/$w/d1/.agentkit"; done;;
        5) for w in $WB; do printf 'rule:r2\nskill:-x\n' > "$DR/$w/d1/.agentkit"; printf '%s\n%s\n' "$DR/$w/d1" "$DR/$w/d2" > "$DR/$w/conf/dirs"; done;;   # (a name starting with -: kit-rs's, grep -- both ways)
        6) for w in $WB; do printf 'rule:r2\nskill:g*zz\n' > "$DR/$w/d1/.agentkit"; done;; esac   # (a name bash's for would glob: bash's, all of kit sync, [sync-odd])
    x=$(dr r "$RS" | sed 's/kit-mcp-[0-9a-f]*/kit-mcp-X/g'); y=$(gold dr b off | sed 's/kit-mcp-[0-9a-f]*/kit-mcp-X/g'); yf=$(gold drf b); all="$all$x"
    [ "$x" = "$y" ] && [ "$(drf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync folders step %s:\n' $step; diff <(printf '%s\n' "$y" "$yf") <(printf '%s\n' "$x" "$(drf r)") | head -40; }
    [ $step != 1 ] || grep -q 'mcp__plugin_kit-mcp-' "$DR/r/d1/.claude/settings.local.json" || { er=$((er + 1)); echo "  step 1: no deny rule for the folder's MCP plugin"; }
done
grep -q "沒做完\|當掉了" <<< "$all" && { er=$((er + 1)); echo "  kit-rs said 4 or crashed"; }
check "kit sync: folders with their own by kit-rs (sync-dir), the same as bash's (kit's MCP plugin and the team's denies there, Claude too old: allowed and trusted, taken out, the folder gone, a placed agent made plain, a name starting with -; one bash would glob: given back to bash, all of kit sync)" '[ $er = 0 ] && ! grep -v "^sync-odd	" "$T/dr.fall" | grep -q "^sync-" && [ "$(grep -c "^sync-odd	sync$" "$T/dr.fall")" = 1 ] && ( for w in "不再是 agent ag" "→ claude（kit 的外掛 kit-mcp-" "Claude 信任這個資料夾了" "plugin p1 → claude"; do grep -qF "$w" <<< "$all" || exit 1; done )'
# kit-rs killed after its N-th file in a folder: bash does the folder again; its deny rules never less than bash's, the file JSON.
# (Killed after .mcp.json was written but before state.tsv says the server is kit's: bash and kit-rs take it as yours from then
# on, kit's plugin for the folder not installed: then only that plugin's forms of the rules may be missing, never wider.)
drk() { [ -z "$(grep "^dir:$DR/r/d1:mcp.claude	" "$DR/r/conf/state.tsv")" ] && [ -z "$(LC_ALL=C comm -23 "$T/drb" <(drl r) | grep -v '^"mcp__plugin_kit-mcp-X_')" ]; }
drl() { "$RS" json-awk leaves "$DR/$1/d1/.claude/settings.local.json" 2>/dev/null | grep '^permissions	deny	' | cut -f4 | sed 's/kit-mcp-[0-9a-f]*/kit-mcp-X/' | LC_ALL=C sort; }
drw b; gold dr b off > /dev/null; gold drl b > "$T/drb"; er=0; nn=0   # (bash's deny rules there: gold)
for n in 1 2 3 4 5 6 8; do
    drw r; x=$(KIT_TEST=1 KIT_RS_TEST_PANIC_AFTER=$n dr r "$RS"); grep -q "當掉了" <<< "$x" && nn=$((nn + 1))
    f="$DR/r/d1/.claude/settings.local.json"; { [ ! -e "$f" ] || "$RS" json-awk leaves "$f" > /dev/null; } && { [ -z "$(LC_ALL=C comm -23 "$T/drb" <(drl r))" ] || drk; } || { er=$((er + 1)); echo "  N=$n: deny rules less than bash's, or not JSON"; diff "$T/drb" <(drl r); }
    dr r "$RS" > /dev/null; [ -z "$(LC_ALL=C comm -23 "$T/drb" <(drl r))" ] || drk || { er=$((er + 1)); echo "  N=$n then a kit sync: deny rules less than bash's"; }
done
check "kit sync: kit-rs killed after its N-th file in a folder (N 1 to 8): bash does it again, the folder's deny rules never less than bash's, settings.local.json JSON, then and after the next kit sync" '[ $er = 0 ] && [ $nn -ge 3 ]'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/dr.fall" >> "$KIT_RS_LOG"

# ---------- kit sync itself (rs/src/sync_run.rs): its words (usage, --only, not set up, --json, --no-tell), --dry-run's copy and list,
# --expect, the folders gone from the list; a source fetched that bash would read its own way: bash does the rest (exit 4) ----------
SW="$T/sw"; mkdir -p "$SW/src/rules" "$SW/src/skills/s1" "$SW/inc/rules" "$SW/inc/agents"; : > "$T/sw.fall"; echo r > "$SW/src/rules/r.md"
printf -- '---\nname: s1\ndescription: d\n---\n' > "$SW/src/skills/s1/SKILL.md"; printf 'name: sw\nrequired:\n  rules: [r]\n  skills: [s1]\n' > "$SW/src/kit.yaml"
echo g > "$SW/inc/rules/g*zz.md"; printf -- '---\nname: ag\nrules: [g*zz]\n---\nbody\n' > "$SW/inc/agents/ag.md"; printf 'name: inc\n' > "$SW/inc/kit.yaml"
for w in $WB; do mkdir -p "$SW/$w/home/.claude" "$SW/$w/conf" "$SW/$w/gone" "$SW/$w/d" "$SW/$w/c0"; printf 'sources:\n  - %s\n' "$SW/src" > "$SW/$w/conf/machine.yaml"
    printf '%s\n\n%s\n' "$SW/$w/gone" "$SW/$w/none" > "$SW/$w/conf/dirs"; done
sw() { ( cd "$T" && HOME=$SW/$1/home AGENTKIT_CONFIG=$SW/$1/$2 KIT_RS=$3 KIT_RS_LOG=$T/sw.fall "$KIT" sync "${@:4}" 2>&1; echo ".$?" ) | sed "s#$SW/$1#W#g; s#sw/$1/#W/#g; s/雜湊：[0-9]*/雜湊：H/; s/--expect [0-9]*/--expect H/"; }   # (the list's hash: of the paths, W's own)
swf() { ( cd "$SW/$1" && cat conf/dirs d/.agentkit; ls -R home/.claude d; grep -v 'ver	\|^seen	' conf/state.tsv ) 2>&1 | sed "s#$SW/$1#W#g"; }
er=0; all=
while IFS='|' read -r c a; do
    x=$(sw r "$c" "$RS" $a); y=$(gold sw b "$c" off $a); yf=$(gold swf b); all="$all$x"
    [ "$x" = "$y" ] && [ "$(swf r)" = "$yf" ] || { er=$((er + 1)); printf '  kit sync %s (%s):\n' "$a" "$c"; diff <(printf '%s\n' "$y" "$yf") <(printf '%s\n' "$x" "$(swf r)") | head -20; }
done <<'EOF'
c0|
c0|--json
c0|--only rule:r
conf|--bogus
conf|--only
conf|--only rule
conf|--only x:y
conf|--only rule:ghost
conf|--force --only rule:r
conf|--expect
conf|--dry-run --expect 1
conf|--json --bogus
conf|--dry-run
conf|--force --dry-run --json
conf|--expect 1
conf|--only rule:r --json
conf|--json
conf|--no-tell
conf|
EOF
x=$( cd "$T" && HOME=$SW/r/home AGENTKIT_CONFIG=$SW/r/conf KIT_RS=$RS "$KIT" sync --dry-run | sed -n 's/.*--expect \([0-9]*\)（.*/\1/p'); y=$(sw r conf "$RS" --expect "$x")
[ -n "$x" ] && [ "$(tail -n 1 <<< "$y")" = .0 ] || { er=$((er + 1)); echo "  --expect the --dry-run's hash: $y"; }
c=$(grep -c . "$T/sw.fall")
for w in $WB; do printf 'agent:ag\n' > "$SW/$w/d/.agentkit"; printf '%s\n' "$SW/$w/d" >> "$SW/$w/conf/dirs"; printf 'name: sw\ninclude: [%s]\nrequired:\n  rules: [r]\n' "$SW/inc" > "$SW/src/kit.yaml"; done
x=$(sw r conf "$RS"); y=$(gold sw b conf off); yf=$(gold swf b); all="$all$x"
[ "$x" = "$y" ] && [ "$(swf r)" = "$yf" ] || { er=$((er + 1)); echo "  a source added that bash reads its own way:"; diff <(printf '%s\n' "$y" "$yf") <(printf '%s\n' "$x" "$(swf r)") | head -20; }
check "kit sync by kit-rs, the same as bash's: usage, --only, not set up, --json, --dry-run (a copy of the sources), --expect, the folders gone from the list; a source fetched bash reads its own way: bash does the rest after it (4), the source added said once" '[ $er = 0 ] && [ "$c" = 0 ] && [ "$(grep -c "^sync-odd	sync$" "$T/sw.fall")" = 1 ] && [ "$(grep -c "加了來源" <<< "$x")" = 1 ] && grep -q "清單的雜湊" <<< "$all" && grep -q "不一樣了" <<< "$all" && grep -q "{\"kit\": " <<< "$all" && ! grep -q "W/gone" "$SW/r/conf/dirs"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$T/sw.fall" >> "$KIT_RS_LOG"

finish
