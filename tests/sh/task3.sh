#!/usr/bin/env bash
# kit task, continued from tests/sh/task2.sh: on cards of its own (task_setup), so the task sections run at the same time
. "$(dirname "$0")/../lib.sh"
task_setup
FAR="$TK/far"; F2="$TK/fhc2"; mkdir -p "$FAR/tabs/t5" "$F2"; printf 'agent\tdev5\n' > "$FAR/tabs/t5/tab.tsv"; printf 'tasks=store\nmachine=far1\n' > "$FAR/office.conf"
{   # a fake hc: exec --on store runs kit with the card machine's config, its --env only (as a real one there would)
    printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\n' "$F2"
    printf '[ "$1" = exec ] || { echo "{\\"queued\\":true}"; exit 0; }\n'
    printf '[ "$3" = store ] || { echo "{\\"error\\":{\\"kind\\":\\"machine_unknown\\"}}" >&2; exit 4; }\n'
    printf 'shift 3; unset HC_TERMINAL_ID KIT_TAB KIT_AGENT KIT_TAB_TASK\n'
    printf 'while [ "$1" != -- ]; do [ "$1" = --env ] && export "$2"; shift 2; done\n'
    printf 'shift 2; cd / && PATH="%s:$PATH" AGENTKIT_CONFIG="%s" exec "%s" "$@"\n' "$FHC" "$TK/conf" "$KIT"
} > "$F2/hc"; chmod +x "$F2/hc"; : > "$F2/log"
fk() { ( cd "$W" && PATH="$F2:$PATH" HC_TERMINAL_ID=t5 AGENTKIT_CONFIG="$FAR" "$@" ); }
PK=("$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1")
fk "$KIT" channel set mine --repo my-repo --agent far1/t5 >/dev/null 2>&1   # (this repo's channel, as tests/sh/task2.sh left it)
mkdir -p "$TK/conf/tabs/t3"; printf 'agent\tboss\n' > "$TK/conf/tabs/t3/tab.tsv"   # (the supervisor's tab)
# ---------- what you say on a card goes to the one who took it (else the supervisor), the card waits for its answer; a tab on another machine answers with --on (kit 0.31.9, kit api 1.45) ----------
u=$(tk new "問問看" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); : > "$FHC/log"
o1=$(PATH="$FHC:$PATH" tk say "$u" "誰在看？" 2>&1); HC_TERMINAL_ID=t7 tk take "$u" >/dev/null 2>&1
out=$(PATH="$FHC:$PATH" tk say "$u" "這個?" --json 2>/dev/null); o2=$(tk show "$u" --json 2>/dev/null)
check "task say from you: to the one who took it (none: the supervisor), 站長問 and how to answer, asked; the card: asking (the oldest not answered), your lines answered false" '[ "$o1" = "記在任務 #$u 了，送給 boss 了，等 boss 回" ] && printf "%s" "$out" | mj /dev/stdin "assert d=={\"id\":$u,\"kind\":\"reply\",\"sent\":True,\"to\":[\"t7\"],\"asked\":\"dev\",\"auto_act\":None}, d" && grep -qxE "send --json --queue --key task:$u:[0-9]+:2 t3 \[#mine #$u\] 站長問：誰在看？（回：kit task say $u --kind reply '"'"'…'"'"'）" "$FHC/log" && grep -qF " t7 [#mine #$u] 站長問：這個?（回：kit task say $u --kind reply" "$FHC/log" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"asking\"][\"to\"]==\"boss\" and d[\"asking\"][\"at\"]>1e12 and [(t[\"text\"],t.get(\"answered\")) for t in d[\"thread\"] if t[\"kind\"]==\"reply\"]==[(\"誰在看？\",False),(\"這個?\",False)], d" && [ "$(tail -n 1 "$TD/$u.tsv" | cut -f2-6)" = "$(printf "reply\t\t\t這個?\tdev")" ]'
HC_TERMINAL_ID=t7 tk say "$u" "巡邏：不算" >/dev/null 2>&1; o1=$(tk show "$u" --json 2>/dev/null)
HC_TERMINAL_ID=t7 tk say "$u" --kind reply "在看了" >/dev/null 2>&1; o2=$(tk show "$u" --json 2>/dev/null); o3=$(tk list --json 2>/dev/null)
check "task: a word from an agent answers your lines before it (a patrol line not): asking null, answered true" 'printf "%s" "$o1" | mj /dev/stdin "assert d[\"asking\"] is not None" && printf "%s" "$o2" | mj /dev/stdin "assert d[\"asking\"] is None and [t.get(\"answered\") for t in d[\"thread\"] if t[\"text\"] in (\"誰在看？\",\"這個?\")]==[True,True] and all(\"answered\" not in t for t in d[\"thread\"] if t[\"agent\"])" && printf "%s" "$o3" | mj /dev/stdin "assert [t[\"asking\"] for t in d[\"tasks\"] if t[\"id\"]==$u]==[None]"'
printf 'machine=far1\n' > "$FAR/office.conf"; printf 'agent\tdev5\n' > "$FAR/tabs/t5/tab.tsv"; : > "$F2/log"; : > "$FHC/log"
out=$(fk "$KIT" task say "$u" --on store --kind reply "遠端回的" --json 2>/dev/null); rc=$?; e1=$(fk "$KIT" task say "$u" --on bad/x y 2>&1); r1=$?
printf 'machine=store\n' >> "$TK/conf/office.conf"
o2=$( cd "$W" && PATH="$FHC:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task meet "$u" --with far1/t5 "遠端看一下" 2>&1)
PATH="$FHC:$PATH" tk say "$u" --to far1/t5 "你那邊呢" >/dev/null 2>&1; o4=$(PATH="$FHC:$PATH" tk say "$u" --on store "這台就是" 2>&1)
grep -vx "machine=store" "$TK/conf/office.conf" > "$TK/x"; mv "$TK/x" "$TK/conf/office.conf"
check "task --on M: no tasks= here: run on M (hc exec) as <machine>/<tab>; a bad name: usage; to a tab on another machine, a meeting and your question say --on <this machine> in how to answer; --on this machine itself: here" '[ $rc -eq 0 ] && printf "%s" "$out" | mj /dev/stdin "assert d[\"id\"]==$u" && grep -q "^exec --on store --timeout 60 --env KIT_TASKS_HERE=1 --env KIT_TAB=far1/t5 --env KIT_AGENT=dev5 .*-- kit task say $u --kind reply 遠端回的 --json$" "$F2/log" && [ "$(grep -c "^exec" "$F2/log")" = 1 ] && grep -q "	reply	dev5	far1/t5	遠端回的	$" "$TD/$u.tsv" && [ $r1 -ne 0 ] && echo "$e1" | grep -q -- "--on 只能是" && grep -qF " far1/t5 [#mine #$u] 開會：遠端看一下。請用 kit task say $u --on store --kind reply 回你的看法" "$FHC/log" && grep -qF " far1/t5 [#mine #$u] 站長問：你那邊呢（回：kit task say $u --on store --kind reply '"'"'…'"'"'）" "$FHC/log" && [ "$o4" = "記在任務 #$u 了，送給 dev 了，等 dev 回" ]'
if [ -n "$PWSH" ]; then
    a=$(tk show "$u" --json 2>/dev/null); b=$(tp show "$u" --json 2>/dev/null); a2=$(tk list --json 2>/dev/null); b2=$(tp list --json 2>/dev/null)
    : > "$FHC/log"; : > "$F2/log"; o1=$(PATH="$FHC:$PATH" tp say "$u" "PS 問的" --json 2>/dev/null); o2=$(tp say "$u" "PS 沒送到" 2>/dev/null)
    o3=$(fk "${PK[@]}" task say "$u" --on store --kind reply "PS 遠端回的" 2>/dev/null)
    check "kit.ps1 task: the same asking, answered; your question sent the same way; --on M" '[ -n "$a" ] && same "$a" "$b" && same "$a2" "$b2" && printf "%s" "$o1" | mj /dev/stdin "assert d=={\"id\":$u,\"kind\":\"reply\",\"sent\":True,\"to\":[\"t7\"],\"asked\":\"dev\",\"auto_act\":None}, d" && grep -qF " t7 [#mine #$u] 站長問：PS 問的（回：kit task say $u --kind reply '"'"'…'"'"'）" "$FHC/log" && [ "$o2" = "記在任務 #$u 了，沒送到 dev（hc 沒收）" ] && grep -q "^exec --on store .*-- kit task say $u --kind reply PS 遠端回的$" "$F2/log" && grep -q "	reply	dev5	far1/t5	PS 遠端回的	$" "$TD/$u.tsv"'
    : > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -Command "\$PSNativeCommandArgumentPassing='Legacy'; & '$HERE/../windows/kit.ps1' task say $u '說 \"好\" 吧'" ) >/dev/null 2>&1
    check "kit.ps1 with legacy argument passing (PowerShell 5.1 does that): a \" in the words reaches hc whole" 'grep -qF " t7 [#mine #$u] 站長問：說 \"好\" 吧（回：" "$FHC/log"'
fi
# ---------- the 3 shas on a card (sent for review, reviewed OK, installed); a meeting's step, options, the one recommended, each member's reply (kit 0.32.0, kit api 1.46) ----------
v=$(tk new "送審看看" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
git -C "$W" -c user.name=t -c user.email=t@t commit -q --allow-empty -m x; h=$(git -C "$W" rev-parse HEAD)
ht=$(git -C "$W" rev-parse "HEAD^{tree}"); hn=$(hostname -s 2>/dev/null || uname -n)
o1=$(tk set "$v" sent 2>&1); r1=$?; o2=$(tk show "$v" --json 2>/dev/null)
tk set "$v" reviewed "${h:0:7}" >/dev/null 2>&1; o3=$(tk show "$v" --json 2>/dev/null); tk set "$v" live 0123abc >/dev/null 2>&1; o4=$(tk show "$v" 2>/dev/null)
o5=$(tk set "$v" live xyz 2>&1); r5=$?; o6=$(tk list --json 2>/dev/null); o7=$(tk set "$v" sent --machine m1 2>&1); r7=$?
check "task set sent|reviewed|live: none given: git HEAD here, a short one made whole, each with its tree; live: this machine's; ok when sent and reviewed agree; a bad sha, --machine not on live: usage" '[ $r1 -eq 0 ] && [ "$o1" = "任務 #$v 的 sent 改成：$h" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"shas\"]=={\"sent\":\"$h\",\"sent_tree\":\"$ht\",\"sent_kind\":\"git\",\"sent_how\":\"reported\",\"reviewed\":None,\"reviewed_tree\":None,\"reviewed_kind\":None,\"reviewed_how\":None,\"live\":[],\"ok\":False,\"same\":False}, d" && printf "%s" "$o3" | mj /dev/stdin "assert d[\"shas\"][\"reviewed\"]==\"$h\" and d[\"shas\"][\"reviewed_tree\"]==\"$ht\" and d[\"shas\"][\"ok\"] is True and d[\"shas\"][\"same\"] is False" && printf "%s\n" "$o4" | grep -qxF "送審：${h:0:7}　審查 OK：${h:0:7}　實際裝的：$hn 0123abc（回報）（送審和審查一樣；$hn 裝的不一樣）" && [ $r5 -ne 0 ] && echo "$o5" | grep -q "sha 只能是" && printf "%s" "$o6" | mj /dev/stdin "assert [t[\"shas\"][\"live\"] for t in d[\"tasks\"] if t[\"id\"]==$v]==[[{\"machine\":\"$hn\",\"kind\":\"git\",\"sha\":\"0123abc\",\"tree\":None,\"from\":None,\"how\":\"reported\",\"same\":False}]]" && [ $r7 -ne 0 ] && echo "$o7" | grep -q "只給 live"'
git -C "$W" -c user.name=t -c user.email=t@t commit -q --allow-empty -m patched; p=$(git -C "$W" rev-parse HEAD)
o1=$(tk set "$v" live "$p" --machine win 2>&1); tk set "$v" live --read "$W" >/dev/null 2>&1; o2=$(tk show "$v" --json 2>/dev/null); o3=$(tk show "$v" 2>/dev/null)
tk set "$v" live 0123abc --machine mac >/dev/null 2>&1; o4=$(tk show "$v" --json 2>/dev/null); o5=$(tk show "$v" 2>/dev/null)
u=$(tk new "舊的" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); printf '%s\tset\t\t\t%s\tlive\n' "$(date +%s)" "$h" >> "$TD/$u.tsv"; o6=$(tk show "$u" --json 2>/dev/null)
check "live each machine its own; --read: kit reads the repo (how read); same by tree (another commit, the same tree: same), only the read ones count (a reported one not the same: named, shas.same still true); an old live line: machine null, reported" '[ "$o1" = "任務 #$v 的 live（win）改成：$p" ] && printf "%s" "$o2" | mj /dev/stdin "assert d[\"shas\"][\"live\"]==[{\"machine\":\"$hn\",\"kind\":\"git\",\"sha\":\"$p\",\"tree\":\"$ht\",\"from\":None,\"how\":\"read\",\"same\":True},{\"machine\":\"win\",\"kind\":\"git\",\"sha\":\"$p\",\"tree\":\"$ht\",\"from\":None,\"how\":\"reported\",\"same\":True}] and d[\"shas\"][\"same\"] is True, d" && printf "%s\n" "$o3" | grep -qxF "送審：${h:0:7}　審查 OK：${h:0:7}　實際裝的：$hn ${p:0:7}、win ${p:0:7}（回報）（三個一樣）" && printf "%s" "$o4" | mj /dev/stdin "assert [(x[\"machine\"], x[\"same\"]) for x in d[\"shas\"][\"live\"]]==[(\"$hn\",True),(\"win\",True),(\"mac\",False)] and d[\"shas\"][\"same\"] is True, d" && printf "%s\n" "$o5" | grep -qF "（送審和審查一樣；mac 裝的不一樣）" && printf "%s" "$o6" | mj /dev/stdin "assert d[\"shas\"][\"live\"]==[{\"machine\":None,\"kind\":\"git\",\"sha\":\"$h\",\"tree\":None,\"from\":None,\"how\":\"reported\",\"same\":False}], d"'
printf 'x\n' > "$W/a.txt"; git -C "$W" add a.txt; git -C "$W" -c user.name=t -c user.email=t@t commit -q -m main; q=$(git -C "$W" rev-parse HEAD); qt=$(git -C "$W" rev-parse "HEAD^{tree}")
y=$(tk new "squash" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk set "$y" sent "$h" >/dev/null 2>&1; tk set "$y" reviewed "$h" >/dev/null 2>&1
tk set "$y" live "$q" --from "$h" --machine main >/dev/null 2>&1; tk set "$y" live "$q" --machine other >/dev/null 2>&1; o1=$(tk show "$y" --json 2>/dev/null); o2=$(tk set "$y" sent "$q" --from "$h" 2>&1); r2=$?
check "live --from: squashed into main (another commit, another tree): the PR head it came from compared, same; without --from: its own tree, not the same; --from not on live: usage" 'printf "%s" "$o1" | mj /dev/stdin "assert [(x[\"machine\"],x[\"sha\"],x[\"tree\"],x[\"from\"],x[\"same\"]) for x in d[\"shas\"][\"live\"]]==[(\"main\",\"$q\",\"$qt\",\"$h\",True),(\"other\",\"$q\",\"$qt\",None,False)] and d[\"shas\"][\"ok\"] is True, d" && [ $r2 -ne 0 ] && echo "$o2" | grep -q "只給 live"'
printf 'y\n' > "$W/b.txt"; fh=$( (sha256sum < "$W/a.txt" 2>/dev/null || shasum -a 256 < "$W/a.txt") | cut -c1-8)
z=$(tk new "主機腳本" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk set "$z" sent --file "$W/a.txt" >/dev/null 2>&1; tk set "$z" reviewed --file "$W/a.txt" >/dev/null 2>&1
o1=$(tk set "$z" live --file "$W/a.txt" --machine s1 2>&1); tk set "$z" live --file "$W/b.txt" --machine s2 >/dev/null 2>&1; tk set "$z" live "$h" --machine s3 >/dev/null 2>&1; tk set "$z" live --read "$W/a.txt" --machine s4 >/dev/null 2>&1
o2=$(tk show "$z" --json 2>/dev/null); o3=$(tk show "$z" 2>/dev/null); o4=$(tk set "$z" live --file "$W/nope" 2>&1); r4=$?; o5=$(tk set "$z" live "$h" --file "$W/a.txt" 2>&1); r5=$?
check "set --file, --read a file: a file installed (a host script): sha256 first 8, kind file; same by hash with a reviewed file; another hash: not the same; kinds differ: null; a file not there: not_found; --file and a sha: usage" '[ "$o1" = "任務 #$z 的 live（s1）改成：file:$fh" ] && printf "%s" "$o2" | mj /dev/stdin "s=d[\"shas\"]; assert (s[\"sent\"],s[\"sent_kind\"],s[\"reviewed_kind\"],s[\"ok\"])==(\"$fh\",\"file\",\"file\",True) and [(x[\"machine\"],x[\"kind\"],x[\"tree\"],x[\"same\"]) for x in s[\"live\"]]==[(\"s1\",\"file\",None,True),(\"s2\",\"file\",None,False),(\"s3\",\"git\",\"$ht\",None),(\"s4\",\"file\",None,True)] and s[\"live\"][0][\"sha\"]==\"$fh\" and [x[\"how\"] for x in s[\"live\"]]==[\"reported\",\"reported\",\"reported\",\"read\"] and s[\"same\"] is True, s" && printf "%s\n" "$o3" | grep -qF "實際裝的：s1 ${fh:0:7}（回報）、s2 " && printf "%s\n" "$o3" | grep -qF "；s2 、s3 裝的不一樣）" && [ $r4 -ne 0 ] && echo "$o4" | grep -q "沒有這個檔" && [ $r5 -ne 0 ]'
HC_TERMINAL_ID=t7 tk act "$v" "等審查" --wait review:abcdef12 >/dev/null 2>&1; tk set "$v" live abcdef12 >/dev/null 2>&1
( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" event review abcdef12 ok ) >/dev/null 2>&1; o1=$(tk show "$v" --json 2>/dev/null)
check "task act --wait review:<sha>: the sha sent; kit event review <sha> ok: the sha reviewed (no tree when git here does not know it: the shas compared)" 'printf "%s" "$o1" | mj /dev/stdin "s=d[\"shas\"]; assert (s[\"sent\"],s[\"sent_tree\"],s[\"reviewed\"],s[\"ok\"])==(\"abcdef12\",None,\"abcdef12\",True) and [x[\"same\"] for x in s[\"live\"] if x[\"machine\"]==\"$hn\"]==[True], s"'
HC_TERMINAL_ID=t7 tk meet "$v" --with dev,qa "A 還是 B？" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk say "$v" --kind reply "先 A" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk say "$v" --kind reply "A，改 parser" >/dev/null 2>&1
o1=$(tk meet "$v" --step 2 --option "A：改 parser" --option "B：重寫" --recommend 1 --json 2>/dev/null); r1=$?
o2=$(tk meet "$v" --recommend 3 2>&1); r2=$?; o3=$(tk meet "$v" --step 5 2>&1); r3=$?; o4=$(tk meet "$v" --step 3 "多的字" 2>&1); r4=$?
tk meet "$v" --step 3 >/dev/null 2>&1; o5=$(tk show "$v" --json 2>/dev/null); o6=$(tk show "$v" 2>/dev/null)
tk meet "$v" --close "選 A" >/dev/null 2>&1; o7=$(tk show "$v" --json 2>/dev/null); o8=$(tk meet "$v" --step 4 2>&1); r8=$?
check "task meet --step --option --recommend: on the open meeting; meets: step, members (replied, their last reply), options (recommended), conclusion; a bad one refused" '[ $r1 -eq 0 ] && printf "%s" "$o1" | mj /dev/stdin "assert d=={\"id\":$v,\"meet\":1}" && [ $r2 -ne 0 ] && echo "$o2" | grep -q "沒有做法 3" && [ $r3 -ne 0 ] && [ $r4 -ne 0 ] && printf "%s" "$o5" | mj /dev/stdin "m=d[\"meets\"][0]; assert m[\"step\"]==3 and [(x[\"agent\"],x[\"replied\"],x[\"text\"]) for x in m[\"members\"]]==[(\"dev\",True,\"A，改 parser\"),(\"qa\",False,None)] and m[\"members\"][0][\"at\"]>1e12 and m[\"members\"][1][\"at\"] is None and m[\"options\"]==[{\"n\":1,\"text\":\"A：改 parser\",\"recommended\":True},{\"n\":2,\"text\":\"B：重寫\",\"recommended\":False}] and m[\"conclusion\"] is None, m" && printf "%s\n" "$o6" | grep -qxF "  做法 1：A：改 parser（主管建議）" && printf "%s\n" "$o6" | grep -qF "回了 1/2；第 3 步）" && printf "%s" "$o7" | mj /dev/stdin "assert d[\"meets\"][0][\"conclusion\"]==\"選 A\"" && [ $r8 -ne 0 ] && echo "$o8" | grep -q "沒有開著的會議"'
HC_TERMINAL_ID=t7 tk take "$v" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk act "$v" "先做的" >/dev/null 2>&1; HC_TERMINAL_ID=t7 tk act "$v" "後面的" --after 2 >/dev/null 2>&1
o1=$(HC_TERMINAL_ID=t7 tk page 2>/dev/null | tr '\037' '|')
check "task page (kit note --page): this tab's actions with their state, done ones too" 'printf "%s\n" "$o1" | grep -q "^$v|1|doing|等審查|" && printf "%s\n" "$o1" | grep -q "^$v|2|doing|先做的|" && printf "%s\n" "$o1" | grep -q "^$v|3|todo|後面的|"'
if [ -n "$PWSH" ]; then
    a=$(tk show "$v" --json 2>/dev/null); b=$(tp show "$v" --json 2>/dev/null); a2=$(tk show "$v" 2>/dev/null); b2=$(tp show "$v" 2>/dev/null)
    tp set "$u" live "$p" --machine ps >/dev/null 2>&1; tp set "$u" sent "$h" >/dev/null 2>&1; tp set "$u" live 0123abc >/dev/null 2>&1; tp set "$u" live "$q" --from "$h" --machine sq >/dev/null 2>&1; tp set "$u" live --file "$W/a.txt" --machine fs >/dev/null 2>&1; tp set "$u" reviewed --file "$W/a.txt" >/dev/null 2>&1; tp set "$u" live --file "$W/a.txt" --machine fs >/dev/null 2>&1; tp set "$u" live --read "$W" --machine pr >/dev/null 2>&1; c2=$(tk show "$u" 2>/dev/null); e2=$(tp show "$u" 2>/dev/null) c=$(tk show "$u" --json 2>/dev/null); e=$(tp show "$u" --json 2>/dev/null)
    check "kit.ps1 task show: the same shas and meeting fields; set live --machine, sent: with the tree, as kit" '[ -n "$a" ] && same "$a" "$b" && same "$a2" "$b2" && same "$c" "$e" && same "$c2" "$e2" && printf "%s" "$c" | mj /dev/stdin "s=d[\"shas\"]; assert s[\"sent_tree\"]==\"$ht\" and [(x[\"machine\"],x[\"kind\"],x[\"sha\"],x[\"tree\"],x[\"from\"],x[\"same\"]) for x in s[\"live\"]]==[(None,\"git\",\"$h\",None,None,None),(\"ps\",\"git\",\"$p\",\"$ht\",None,None),(\"$hn\",\"git\",\"0123abc\",None,None,None),(\"sq\",\"git\",\"$q\",\"$qt\",\"$h\",None),(\"fs\",\"file\",\"$fh\",None,None,True),(\"pr\",\"git\",\"$q\",\"$qt\",None,None)] and s[\"live\"][-1][\"how\"]==\"read\" and s[\"reviewed_kind\"]==\"file\", s"'
fi
# ---------- queued messages: one key a thing (the newest replaces it), one message for the actions an event wakes in one tab, the time it was sent; dropped when done (kit 0.32.1, kit api 1.47) ----------
RH="$TK/rawhc"; mkdir -p "$RH"; printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\nprintf "%%s\\n" "$*" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$RH" > "$RH/hc"; chmod +x "$RH/hc"
m=$(tk new "排隊" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$m" >/dev/null 2>&1
tk act "$m" "合併" --agent dev --wait ci:aaaa1110 >/dev/null 2>&1; tk act "$m" "部署" --agent dev --wait ci:aaaa1110 >/dev/null 2>&1; tk act "$m" "通知" --agent qa --wait ci:aaaa1110 >/dev/null 2>&1
: > "$RH/log"; out=$( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event ci aaaa1110 fail --json 2>/dev/null )
check "event: the actions it wakes in one tab: one message (the key of the event, 6 hours at most), HH:MM in front; each still in matched" 'printf "%s" "$out" | mj /dev/stdin "assert [(x[\"k\"],x[\"tab\"],x[\"sent\"]) for x in d[\"matched\"]]==[(1,\"t7\",True),(2,\"t7\",True),(3,\"t8\",True)], d" && [ "$(grep -c "^send " "$RH/log")" = 2 ] && grep -qxE "send --json --queue --key task:$m:event:ci:aaaa1110 --ttl 21600 t7 [0-2][0-9]:[0-5][0-9] \[#tq #$m\] 等的事到了：ci aaaa111 紅 → 行動 #1：合併；#2：部署" "$RH/log" && grep -qE " t8 [0-2][0-9]:[0-5][0-9] \[#tq #$m\] 等的事到了：ci aaaa111 紅 → 行動 #3：通知$" "$RH/log" && grep -q "	notice		.*	事件：ci aaaa111 紅 → 叫醒 dev（行動 1、2）	dev$" "$TD/$m.tsv"'
: > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task act "$m" 1 done --proof 測過#1 ) >/dev/null 2>&1; o1=$(cat "$RH/log")
: > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task done "$m" "好" --proof 測過#1 --all ) >/dev/null 2>&1; o2=$(cat "$RH/log")
check "act done: its key dropped from the queue of each tab of the card (hc unqueue); card done: its patrol, actions, events" '! printf "%s\n" "$o1" | grep -q ":event:" && printf "%s\n" "$o1" | grep -qx "unqueue t7 --key task:$m:act:1" && printf "%s\n" "$o1" | grep -qx "unqueue t8 --key task:$m:act:1" && printf "%s\n" "$o2" | grep -qx "unqueue t7 --key task:$m:patrol" && printf "%s\n" "$o2" | grep -qx "unqueue t8 --key task:$m:act:3" && printf "%s\n" "$o2" | grep -qx "unqueue t7 --key task:$m:event:ci:aaaa1110"'
w9=$(tk new "兩個等" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$w9" >/dev/null 2>&1
tk act "$w9" "甲" --agent dev --wait ci:dddd4440 >/dev/null 2>&1; tk act "$w9" "乙" --agent dev --wait on:twokeys >/dev/null 2>&1
( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event ci dddd4440 ok; PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event on twokeys done ) >/dev/null 2>&1
: > "$RH/log"; e9=$( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task done "$w9" "好" --proof 測過#1 --all 2>&1 >/dev/null ); o9=$(cat "$RH/log")
check "card done, two waits (two event keys, one a line): each woken key dropped, no awk error (macOS awk: no newline in -v; #51 12/9)" 'printf "%s\n" "$o9" | grep -qx "unqueue t7 --key task:$w9:event:ci:dddd4440" && printf "%s\n" "$o9" | grep -qx "unqueue t7 --key task:$w9:event:on:twokeys" && case $e9 in *awk*) false;; *) true;; esac'
v=$(tk new "等完整 sha" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$v" >/dev/null 2>&1; tk act "$v" "合併" --agent dev --wait ci:cccc333 >/dev/null 2>&1
( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event ci cccc3330ffff fail ) >/dev/null 2>&1
: > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task act "$v" 1 done --proof 測過#1 ) >/dev/null 2>&1; o3=$(cat "$RH/log")
check "act done: the wake of what it waited for, still queued, dropped too (the key as the event had it: the whole sha); one another action not done still waits for: kept (above)" 'printf "%s\n" "$o3" | grep -qx "unqueue t7 --key task:$v:event:ci:cccc3330ffff"'
if [ -n "$PWSH" ]; then
    v=$(tk new "PS 等完整 sha" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$v" >/dev/null 2>&1; tk act "$v" "合併" --agent dev --wait ci:dddd444 >/dev/null 2>&1; tk act "$v" "部署" --agent dev --wait ci:dddd444 >/dev/null 2>&1
    ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" event ci dddd4440ffff fail ) >/dev/null 2>&1
    : > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task act "$v" 1 done --proof 測過#1 ) >/dev/null 2>&1; p1=$(cat "$RH/log")
    : > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task act "$v" 2 done --proof 測過#1 ) >/dev/null 2>&1; p2=$(cat "$RH/log")
    check "kit.ps1 act done: the event's wake dropped once no action not done waits for it" '! printf "%s\n" "$p1" | grep -q ":event:" && printf "%s\n" "$p2" | grep -qx "unqueue t7 --key task:$v:event:ci:dddd4440ffff"'
fi
# a meeting closed (--close, or a split made by act --agent): its question still queued for the members dropped (t1cy, #140: ten split meetings closed at once still asked six tabs each)
mm=$(tk new "會議撤回" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); : > "$RH/log"
( cd "$W" && PATH="$RH:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task meet "$mm" --with dev,qa "誰做" ) >/dev/null 2>&1
mk=$(grep -o "^send .*--key task:$mm:[0-9]*:[0-9]*" "$RH/log" | head -n 1 | sed "s/.*--key //"); : > "$RH/log"
( cd "$W" && PATH="$RH:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task meet "$mm" --close "dev 做" ) >/dev/null 2>&1; o3=$(cat "$RH/log")
check "meet --close: the meeting's question still queued dropped (hc unqueue under the key it was sent with)" '[ -n "$mk" ] && printf "%s\n" "$o3" | grep -q "^unqueue [^ ]* --key $mk$"'
if [ -n "$PWSH" ]; then
    ( cd "$W" && PATH="$RH:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$KIT" task meet "$mm" --with dev,qa "再問" ) >/dev/null 2>&1
    mk2=$(grep -o "^send .*--key task:$mm:[0-9]*:[0-9]*" "$RH/log" | tail -n 1 | sed "s/.*--key //"); : > "$RH/log"
    ( cd "$W" && PATH="$RH:$PATH" HC_TERMINAL_ID=t7 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task meet "$mm" --close "qa 做" ) >/dev/null 2>&1; p3=$(cat "$RH/log")
    check "kit.ps1 meet --close: the same unqueue" '[ -n "$mk2" ] && [ "$mk2" != "$mk" ] && printf "%s\n" "$p3" | grep -q "^unqueue [^ ]* --key $mk2$"'
fi
n=$(tk new "沒動" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$n" >/dev/null 2>&1
awk -F'\t' -v o=$(( $(date +%s) - 10800 )) 'BEGIN { OFS = "\t" } { $1 = o } 1' "$TD/$n.tsv" > "$TK/x" && mv "$TK/x" "$TD/$n.tsv"
: > "$RH/log"; ( cd "$W" && PATH="$RH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" office patrol --nudge ) >/dev/null 2>&1
NH="$TK/nohc"; mkdir -p "$NH"; printf '#!/bin/sh\ncase "$*" in *--help) [ "$1" = send ] && exit 0; exit 2;; esac\nprintf "%%s\\n" "$*" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$NH" > "$NH/hc"; chmod +x "$NH/hc"
: > "$NH/log"; ( cd "$W" && PATH="$NH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task say "$n" "再一次" ) >/dev/null 2>&1; ( cd "$W" && PATH="$NH:$PATH" AGENTKIT_CONFIG="$TK/conf" "$KIT" task done "$n" "x" --proof 測過#1 ) >/dev/null 2>&1
check "patrol: task:N:patrol, the idle window as its ttl; an hc without --ttl, unqueue: neither used" 'grep -qE "^send --json --queue --key task:$n:patrol --ttl 7200 t7 [0-2][0-9]:[0-5][0-9] \[#tq #$n\] 巡邏：" "$RH/log" && ! grep -q -- "--ttl\|^unqueue" "$NH/log" && grep -q "^send --json --queue --key task:$n:" "$NH/log"'
if [ -n "$PWSH" ]; then
    k=$(tk new "PS 排隊" --channel tq --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); HC_TERMINAL_ID=t7 tk take "$k" >/dev/null 2>&1
    tk act "$k" "合併" --agent dev --wait ci:bbbb2220 >/dev/null 2>&1; tk act "$k" "部署" --agent dev --wait ci:bbbb2220 >/dev/null 2>&1
    : > "$FHC/log"; a=$( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" event ci bbbb2220 fail --json 2>/dev/null ); a1=$(cat "$FHC/log")
    : > "$FHC/log"; ( cd "$W" && PATH="$FHC:$PATH" AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task done "$k" "好" --proof 測過#1 --all ) >/dev/null 2>&1; a2=$(cat "$FHC/log")
    check "kit.ps1 event, task done: one message for the actions in one tab, the event's key; the card's keys dropped" 'printf "%s" "$a" | mj /dev/stdin "assert [x[\"k\"] for x in d[\"matched\"]]==[1,2], d" && printf "%s\n" "$a1" | grep -qxF "send --json --queue --key task:$k:event:ci:bbbb2220 --ttl 21600 t7 [#tq #$k] 等的事到了：ci bbbb222 紅 → 行動 #1：合併；#2：部署" && printf "%s\n" "$a2" | grep -qx "unqueue t7 --key task:$k:patrol" && printf "%s\n" "$a2" | grep -qx "unqueue t7 --key task:$k:act:2"'
fi
# ---------- act N K alone (digits only): an error, not a new action "K" (kit 0.32.1) ----------
g=$(tk new "數字" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); tk act "$g" "一" >/dev/null 2>&1; n0=$(wc -l < "$TD/$g.tsv")
e1=$(tk act "$g" 1 2>&1); r1=$?; e2=$(tk act "$g" 7 2>&1); r2=$?
check "act N K (an action there): usage, says act N K done / --wait; digits not an action: usage; nothing written" '[ $r1 != 0 ] && [ $r2 != 0 ] && case $e1 in *"行動 #1 已經有了：要標做完用 kit task act $g 1 done"*) true;; *) false;; esac && case $e2 in *"只有數字（7）"*) true;; *) false;; esac && [ "$(wc -l < "$TD/$g.tsv")" = "$n0" ]'
if [ -n "$PWSH" ]; then
    a=$(tp act "$g" 1 2>&1); b=$(tp act "$g" 7 2>&1)
    check "kit.ps1 act N K alone: the same errors" 'same "$a" "$e1" && same "$b" "$e2" && [ "$(wc -l < "$TD/$g.tsv")" = "$n0" ]'
fi
# ---------- kit task check-commit: the commit message names a card not done (git's commit-msg hook; kit 0.32.1, api 1.49) ----------
c=$(tk new "commit 卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); cc=$(tk show "$c" --json 2>/dev/null | mj /dev/stdin "print(d[\"channel\"])")   # (this repo's channel: my-repo, or one an earlier step set)
printf 'fix x\n\nTask: %s\n' "$c" > "$TK/m1"; printf 'fix x\n# Task: 1\n' > "$TK/m2"; printf "Merge branch 'x'\n" > "$TK/m3"; printf 'fix\n\nTask: 999\n' > "$TK/m4"
tk act "$c" "一步" >/dev/null 2>&1; tk act "$c" 1 done --proof "#1 測" >/dev/null 2>&1   # (an action done: its now says done, the card does not)
tk check-commit "$TK/m1" >/dev/null 2>&1; r1=$?; e2=$(tk check-commit "$TK/m2" 2>&1); r2=$?; tk check-commit "$TK/m3" >/dev/null 2>&1; r3=$?
e4=$(tk check-commit "$TK/m4" 2>&1); r4=$?; ( cd "$W" && KIT_CI=1 AGENTKIT_CONFIG="$TK/conf" "$KIT" task check-commit "$TK/m2" ) >/dev/null 2>&1; r5=$?
tk done "$c" "好" --proof 測過#1 >/dev/null 2>&1; e6=$(tk check-commit "$TK/m1" 2>&1); r6=$?; e7=$(tk check-commit 2>&1); r7=$?
check "task check-commit: Task: N of a card not done: ok; none (a comment not counted): refused, says how (this repo's channel); merge, KIT_CI=1: ok; no such card, a card done: refused" '[ $r1 = 0 ] && [ $r2 != 0 ] && case $e2 in *"沒有對到任務卡：先 kit task new \"…\" --channel $cc"*"Task: N"*) true;; *) false;; esac && [ $r3 = 0 ] && [ $r4 != 0 ] && case $e4 in *"#999 不存在"*) true;; *) false;; esac && [ $r5 = 0 ] && [ $r6 != 0 ] && case $e6 in *"已經做完了"*) true;; *) false;; esac && [ $r7 != 0 ]'
c5=$(tk new "commit 尾行" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); printf 'fix\n\nTask: %s\n\nCo-Authored-By: a <b@c>\n' "$c5" > "$TK/m5"
printf 'fix\n\nTask: %s\nCo-Authored-By: a <b@c>\n' "$c5" > "$TK/m6"; e5=$(tk check-commit "$TK/m5" 2>&1); r5=$?; tk check-commit "$TK/m6" >/dev/null 2>&1; r6=$?
check "task check-commit: Task: in its own paragraph (a blank line before Co-Authored-By) is no git trailer: refused, says put it in the last paragraph; with the trailers: ok (#211)" '[ $r5 != 0 ] && case $e5 in *"最後一段"*) true;; *) false;; esac && [ $r6 = 0 ]'
if [ -n "$PWSH" ]; then
    a=$(tp check-commit "$TK/m2" 2>&1); b=$(tp check-commit "$TK/m4" 2>&1); d=$(tp check-commit "$TK/m1" 2>&1); tp check-commit "$TK/m3" >/dev/null 2>&1; r=$?
    check "kit.ps1 task check-commit: the same" 'same "$a" "$e2" && same "$b" "$e4" && same "$d" "$e6" && [ $r = 0 ]'
    a=$(tp check-commit "$TK/m5" 2>&1); tp check-commit "$TK/m6" >/dev/null 2>&1; r=$?
    check "kit.ps1 task check-commit: Task: not a trailer: the same" 'same "$a" "$e5" && [ $r = 0 ]'
fi
# ---------- the cards a tab is on (kit task mine); its Stop hook: commits this round, no card; hc send names the card (kit task sendcheck: PreToolUse) (kit 0.32.1, api 1.50) ----------
mkdir -p "$TK/conf/tabs/t50" "$TK/conf/tabs/t51"; printf 'agent\tdev50\n' > "$TK/conf/tabs/t50/tab.tsv"; printf 'agent\tdev51\n' > "$TK/conf/tabs/t51/tab.tsv"
d=$(tk new "送卡" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])"); e=$(tk new "第二張" --json 2>/dev/null | mj /dev/stdin "print(d[\"id\"])")
HC_TERMINAL_ID=t51 tk take "$d" >/dev/null 2>&1; dc=$(tk show "$d" --json 2>/dev/null | mj /dev/stdin "print(d[\"channel\"])")
m1=$(HC_TERMINAL_ID=t51 tk mine 2>&1); m0=$(HC_TERMINAL_ID=t50 tk mine 2>&1)
sk() { echo "$2" | ( cd "$W" && HC_TERMINAL_ID=$1 AGENTKIT_CONFIG="$TK/conf" "$KIT" task stopcheck --hook ); }
s1=$(sk t50 '{"stop_hook_active":false}'); sleep 1; git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "這格的"
git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "別格的" -m "Herdr: m/t3"
git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "對到卡的" -m "Task: $e"
s2=$(sk t50 '{"stop_hook_active":false}'); s3=$(sk t50 '{"stop_hook_active":false}')
git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "又一個"; s4=$(sk t50 '{"stop_hook_active":true}')
git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "有卡"; sk t51 '{}' >/dev/null; git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "有卡 2"; s5=$(sk t51 '{}')
check "task mine: the cards a tab is on (took, or an action of its own); stopcheck --hook: commits this round (one naming another tab, one with Task: N: not counted) and no card: blocks once; not again; stop_hook_active, a tab on a card: no block" '[ "$m1" = "$(printf "%s\t%s\t送卡" "$d" "$dc")" ] && [ -z "$m0" ] && [ -z "$s1" ] && printf "%s" "$s2" | mj /dev/stdin "assert d[\"decision\"]==\"block\" and \"這一輪 commit 了 1 個\" in d[\"reason\"] and \"kit task take N\" in d[\"reason\"], d" && [ -z "$s3" ] && [ -z "$s4" ] && [ -z "$s5" ]'
sc() { printf '{"tool_name":"Bash","tool_input":{"command":%s,"description":"送","timeout":5000}}' "$(python3 -c 'import json,sys;print(json.dumps(sys.argv[1], ensure_ascii=False))' "$2")" | ( cd "$W" && HC_TERMINAL_ID=$1 AGENTKIT_CONFIG="$TK/conf" ${3:-$KIT task sendcheck --hook} ); }
c1=$(sc t51 'cd x && hc send --key k t2 "請修 x"'); c2=$(sc t50 "hc send t2 '幫我改'"); c3=$(sc t51 'hc send t2 "[#'"$dc"'] 收到"'); c5=$(sc t51 'git status')
tk act "$e" "做第二張" --agent dev51 >/dev/null 2>&1; c6=$(sc t51 'hc send t2 "請修 x"'); c7=$(sc t51 'hc send t2 "#'"$e"' 請修"')
check "task sendcheck --hook: hc send, the tab on one card: [#channel #N] put in front (updatedInput, the rest of the input kept); none: refused, take or open one; several: refused, listed; [#channel], #N, not hc send: nothing" 'printf "%s" "$c1" | mj /dev/stdin "o=d[\"hookSpecificOutput\"]; assert o[\"updatedInput\"]=={\"command\": \"cd x && hc send --key k t2 \\\"[#$dc #$d] 請修 x\\\"\", \"description\": \"送\", \"timeout\": 5000}, o" &&
    printf "%s" "$c2" | mj /dev/stdin "o=d[\"hookSpecificOutput\"]; assert o[\"permissionDecision\"]==\"deny\" and \"kit task take N\" in o[\"permissionDecisionReason\"]" && [ -z "$c3" ] && [ -z "$c5" ] &&
    printf "%s" "$c6" | mj /dev/stdin "r=d[\"hookSpecificOutput\"][\"permissionDecisionReason\"]; assert \"#$d 送卡\" in r and \"#$e 第二張\" in r, r" && [ -z "$c7" ]'
check "task sendcheck --hook: each tab's hc send logged for kit office metrics (own, auto: kit put it in front, deny; not hc send: nothing)" '[ "$(cut -f2,3 "$TK/conf/office-sends.tsv")" = "$(printf "t51\tauto\nt50\tdeny\nt51\town\nt51\tdeny\nt51\town")" ]'
tk act "$e" 1 done --proof 測過#1 >/dev/null 2>&1; c8=$(sc t51 'hc send t2 "請修 x"' "$KIT codex-guard")
check "codex-guard: hc send, one card: refused, told what to put in front (Codex cannot change the command)" 'printf "%s" "$c8" | mj /dev/stdin "r=d[\"hookSpecificOutput\"][\"permissionDecisionReason\"]; assert \"[#$dc #$d]\" in r, r"'
hv() { KIT_UNAME=${2:-Darwin} sc t51 "$1"; }   # #286: a heavy job on the Mac without the lock and the efficiency cores
h1=$(hv 'cargo build -j 2'); h2=$(hv 'cd x && node tests/kit/run.js'); h3=$(hv 'lockf -k ~/.cache/qt-app/mac-heavy.lock cargo build'); h4=$(hv 'lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b cargo build -j 2'); h5=$(hv 'grep -n "cargo build" x'); h6=$(hv 'cargo build' Linux)
check "task sendcheck --hook on macOS: cargo build, node tests/, the lock without taskpolicy -b: refused, told the lock and taskpolicy -b; with both, named in a string, on Linux: nothing (#286)" 'for x in "$h1" "$h2" "$h3"; do printf "%s" "$x" | mj /dev/stdin "o=d[\"hookSpecificOutput\"]; assert o[\"permissionDecision\"]==\"deny\" and \"taskpolicy -b\" in o[\"permissionDecisionReason\"]" || exit 1; done; [ -z "$h4" ] && [ -z "$h5" ] && [ -z "$h6" ]'
# #152: the three refused by mistake (12/12): a heredoc whose text names the lock, grep for it, ssh to the build machine; then the lock
# with taskpolicy -b but a second job bare, and the whole suite over ssh on the build machine: a hint, not refused (#314)
h7=$(hv "$(printf 'cat > /tmp/n.txt <<'"'"'EOF'"'"'\nkit task act 5 "lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b cargo build 再推"\nbash tests/run.sh\nEOF')"); h8=$(hv 'grep -n mac-heavy.lock ~/.claude/x.log; ps ax | grep "cargo build"')
h9=$(hv "ssh home 'cd ~/k && bash tests/run.sh -j 2'"); h10=$(hv 'lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b cargo build -j 2 && cargo test'); h11=$(hv "ssh home 'ssh -o BatchMode=yes home-ci-appbuild \"cd k && tests/run.sh -j 8\"'" Linux)
check "task sendcheck --hook on macOS: the lock named in a heredoc, grep's and ps's arguments, a job over ssh: nothing; a bare second job after the locked one: refused (#152)" '[ -z "$h7" ] && [ -z "$h8" ] && [ -z "$h9" ] && printf "%s" "$h10" | mj /dev/stdin "assert d[\"hookSpecificOutput\"][\"permissionDecision\"]==\"deny\""'
# t1h's review S3: bash -c, bash -lc, zsh -lc, sh -c "…": the string looked at too (one level); a job only named in it, or under the
# lock and taskpolicy -b there: nothing
h16=$(hv 'bash -c "cd rs && cargo build -j 2"'); h17=$(hv "cd x; /bin/zsh -lc 'tests/run.sh rs'"); h18=$(hv 'bash -c "echo cargo build"'); h19=$(hv "bash -lc 'lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b cargo build -j 2'")
check "task sendcheck --hook on macOS: a job in bash -c's or zsh -lc's string: refused; only named there, or locked with taskpolicy -b: nothing (t1h's review S3)" 'for x in "$h16" "$h17"; do printf "%s" "$x" | mj /dev/stdin "assert d[\"hookSpecificOutput\"][\"permissionDecision\"]==\"deny\"" || exit 1; done; [ -z "$h18" ] && [ -z "$h19" ]'
# t1h's review of c5d8a73: the string over several lines, -o NAME and --norc before -c: refused too; a line only naming the job: nothing
h20=$(hv "$(printf "bash -c 'cd rs\ncargo build -j 2'")"); h21=$(hv "bash -o pipefail -c 'cargo test | tee x'"); h22=$(hv 'bash --norc -c "tests/run.sh rs"'); h23=$(hv "$(printf "bash -c 'echo hi\necho cargo build'")")
check "task sendcheck --hook on macOS: bash -c's string over two lines, bash -o pipefail -c, bash --norc -c: refused; a second line that only names the job: nothing (t1h's review of c5d8a73)" 'for x in "$h20" "$h21" "$h22"; do printf "%s" "$x" | mj /dev/stdin "assert d[\"hookSpecificOutput\"][\"permissionDecision\"]==\"deny\"" || exit 1; done; [ -z "$h23" ]'
# #314 action 116: a whole suite on the build machines (home-ci-appbuild, home-ci-qtdev, through ssh home too) not in ci-heavy run:
# refused, told ci-heavy run --task <this tab's card>; one or two sections, ci-heavy run, cargo check, one test file: nothing
h12=$(hv "ssh home-ci-qtdev 'cd q && python -m pytest -n auto tests'" Linux); h13=$(hv "ssh home 'ssh home-ci-appbuild \"cd k && tests/run.sh -j 2 rs-addrm place\"'")
h14=$(hv "ssh home 'ssh home-ci-appbuild \"cd k && ci-heavy run --task 5 -- tests/run.sh -j 2\"'"); h15=$(hv "ssh home-ci-appbuild 'cd k/rs && cargo check -j 4 && bash tests/sh/rs.sh'")
check "task sendcheck --hook: tests/run.sh with no section, pytest -n over ssh on the build machines: refused, told ci-heavy run --task <the card>; two sections, in ci-heavy run, cargo check and one test file: nothing (#314 action 116)" 'for x in "$h11" "$h12"; do printf "%s" "$x" | mj /dev/stdin "o=d[\"hookSpecificOutput\"]; assert o[\"permissionDecision\"]==\"deny\" and \"ci-heavy run --task \" in o[\"permissionDecisionReason\"], o" || exit 1; done; [ -z "$h13" ] && [ -z "$h14" ] && [ -z "$h15" ]'
i1=$(sc t51 'cd /tmp && claude plugin install pyright-lsp@claude-plugins-official'); i2=$(sc t51 'claude mcp add x -- npx y'); i5=$(sc t51 'claude plugin marketplace add foo/bar'); i3=$(sc t51 'grep -n "claude plugin install" ~/.claude/x.log'); i4=$(sc t51 'omp skill install z' "$KIT codex-guard")
check "task sendcheck --hook, codex-guard: claude plugin install, claude mcp add, omp skill install run as a command: refused, told the kit way; named inside a string (grep): nothing (#246)" 'for x in "$i1" "$i2" "$i4" "$i5"; do printf "%s" "$x" | mj /dev/stdin "o=d[\"hookSpecificOutput\"]; assert o[\"permissionDecision\"]==\"deny\" and \"kit collect\" in o[\"permissionDecisionReason\"]" || exit 1; done && [ -z "$i3" ]'
if [ -n "$PWSH" ]; then
    j1=$(sc t51 'cd /tmp && claude plugin install pyright-lsp@claude-plugins-official' "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 task sendcheck --hook"); j3=$(sc t51 'grep -n "claude plugin install" ~/.claude/x.log' "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 task sendcheck --hook")
    check "kit.ps1 task sendcheck --hook: a plugin install refused the same, one named in a string: nothing (#246)" 'same "$j1" "$i1" && [ -z "$j3" ]'
fi
if [ -n "$PWSH" ]; then
    a=$(HC_TERMINAL_ID=t51 tp mine 2>&1); b=$(sc t51 'cd x && hc send --key k t2 "請修 x"' "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 task sendcheck --hook"); f=$(sc t50 "hc send t2 '幫我改'" "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 task sendcheck --hook")
    g=$(sc t51 'hc send t2 "請修 x"' "$PWSH -NoProfile -File $HERE/../windows/kit.ps1 codex-guard")
    mkdir -p "$TK/conf/tabs/t52"; printf 'agent\tdev52\n' > "$TK/conf/tabs/t52/tab.tsv"; pk() { echo '{}' | ( cd "$W" && HC_TERMINAL_ID=t52 AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task stopcheck --hook ); }
    p1=$(pk); sleep 1; git -C "$W" -c user.name=t -c user.email=t@e commit -q --allow-empty -m "這格的"; p2=$(pk); p3=$(pk)
    check "kit.ps1 task mine, sendcheck, codex-guard, stopcheck --hook (commits, no card): the same; each send logged the same" 'same "$a" "$m1" && same "$b" "$c1" && same "$f" "$c2" && same "$g" "$c8" && [ -z "$p1" ] && same "$p2" "$s2" && [ -z "$p3" ] && [ "$(tail -n 3 "$TK/conf/office-sends.tsv" | cut -f2,3)" = "$(printf "t51\tauto\nt50\tdeny\nt51\tdeny")" ]'
fi

finish
