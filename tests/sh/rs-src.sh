#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit sync's sources in kit-rs (#291, rs/src/sync_src.rs): fetch_source, the signed approvals, add_includes ----------
# Each case is set up from nothing in the same folders (fixed commit dates: the same commits), then kit sync
# run; its stdout, stderr and exit code, machine.yaml, state.tsv's approvals line and each
# clone's commit and status compared with bash's. kit-rs built here (or $KIT_RS); no cargo: skipped.
# Bash's side is kept in tests/gold/rs-src/ (lib.sh's gold, #357), not run: KIT_GOLD=update makes it again (unix/kit changed
# since: red). kit-rs's side runs first: the commits and the plan's hash (this run's paths and key in them): @Cn@, @PLANn@.
# A case's kit sync and kit approve before it: kit-rs's (the same as bash's: the cases here, rs-sec).
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS

export GIT_AUTHOR_DATE='1700000000 +0000' GIT_COMMITTER_DATE='1700000000 +0000' GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
P="$T/sc"; R="$T/sres"; FALL="$T/src.fall"; : > "$FALL"; mkdir -p "$R"
# the key that signs the approvals, made once (a new one each case would sign differently)
# an ssh-keygen that, once a signature checks out, swaps approved.txt for SWAP_FROM (a list nobody signed): kit must read the
# bytes it checked, not the file again
SK="$T/swapbin"; mkdir -p "$SK"; printf '#!/bin/sh
"%s" "$@"; s=$?
[ "$1 $2 $s" != "-Y verify 0" ] || [ ! -f "${SWAP_FROM:-/nonexistent}" ] || cp "$SWAP_FROM" "$SWAP_TO"
exit $s
' "$(command -v ssh-keygen)" > "$SK/ssh-keygen"; chmod +x "$SK/ssh-keygen"; export PATH="$SK:$PATH"
K="$T/skey"; mkdir -p "$K"; ssh-keygen -q -t ed25519 -N '' -C approver -f "$K/key"; ssh-keygen -q -t ed25519 -N '' -C other -f "$K/bad"
printf 'jay namespaces="agentkit" %s\n' "$(cat "$K/key.pub")" > "$K/allowed_signers"

# up NAME KITYAML : a bare repo P/up/NAME.git with kit.yaml and a rule; its work copy P/w/NAME
up() { mkdir -p "$P/w/$1/rules"; printf '%b' "$2" > "$P/w/$1/kit.yaml"; echo "Rule of $1." > "$P/w/$1/rules/r-$1.md"
    git -C "$P/w/$1" init -q -b main 2>/dev/null || { git -C "$P/w/$1" init -q && git -C "$P/w/$1" checkout -q -b main; }
    git -C "$P/w/$1" add -A; git -C "$P/w/$1" commit -qm v1; git clone -q --bare "$P/w/$1" "$P/up/$1.git"; git -C "$P/w/$1" remote add origin "$P/up/$1.git"; }
upc() { echo "$2" >> "$P/w/$1/rules/r-$1.md"; git -C "$P/w/$1" commit -qam "$2"; git -C "$P/w/$1" push -q origin main 2>/dev/null; }
# machine SOURCE... : machine.yaml listing them (APPR: approvals= and signers= too)
machine() { mkdir -p "$C"; { echo "# written by kit - use kit add / kit rm instead of editing"; echo "sources:            # earlier sources win when names repeat"
    for s; do echo "  - $s"; done; echo "added: []"; echo "removed: []    # kit rm; sync will not add these back"
    [ -z "${APPR:-}" ] || printf '# only signed, approved versions of the sources are used (kit approve)\napprovals: file://%s/up/appr.git\nsigners: %s\n' "$P" "${SIGNERS:-$K/allowed_signers}"; } > "$C/machine.yaml"; }
base() { H="$P/home"; C="$H/.config/agentkit"; mkdir -p "$H" "$P/up" "$P/w"
    mkdir -p "$P/w/A/skills/sa"; printf -- '---\nname: sa\ndescription: a skill\n---\nv1\n' > "$P/w/A/skills/sa/SKILL.md"
    up A "name: A\nallowed_hosts: [gitea.example]\ninclude: [$P/localC, file://$P/up/D.git]\nrequired:\n  skills: [sa]\n"
    up D "name: D\ninclude: [file://$P/up/E.git]\n"; up E "name: E\n"
    mkdir -p "$P/localC/rules"; printf 'name: C\n' > "$P/localC/kit.yaml"; echo "Rule C." > "$P/localC/rules/r-c.md"
    machine "file://$P/up/A.git"; }
ks() { HOME=$H KIT_RS=$1 KIT_RS_LOG=$FALL "$KIT" sync "${@:2}"; }
# approvals: a repo the approver signs (kit approve, bash's), A's and D's commits in it
appr() { mkdir -p "$P/w/appr"; git -C "$P/w/appr" init -q; git -C "$P/w/appr" commit -q --allow-empty -m start; git clone -q --bare "$P/w/appr" "$P/up/appr.git"
    git -C "$P/w/appr" remote add origin "$P/up/appr.git"
    for s in A D E; do git clone -q "$P/up/$s.git" "$P/sign/$s"; done
    KIT_RS=$RS "$KIT" approve "$P/w/appr" "$P/sign/A" "$P/sign/D" "$P/sign/E" --key "$K/key" --yes >/dev/null 2>&1
    git -C "$P/w/appr" push -q origin HEAD 2>/dev/null; APPR=1 machine "file://$P/up/A.git"; }
state() {
    # (XC=1: what bash says there is the shell's or yaml.awk's own, at each read; kit-rs says it its way: the code and files only)
    { echo "== rc $(cat "$P/rc")"; [ -n "${XC:-}" ] || { echo "== stdout"; cat "$P/o"; echo "== stderr"; sed 's#kit-dry\.[A-Za-z0-9]*#kit-dry.X#g' "$P/e"; }; echo "== machine.yaml"; cat "$C/machine.yaml" 2>/dev/null
      echo "== state"; grep '^approvals' "$C/state.tsv" 2>/dev/null
      for d in "$H/agentkit"/* "$H/agentkit/.approvals"; do [ -d "$d" ] || continue; echo "== ${d##*/}"; git -C "$d" rev-parse HEAD 2>&1; git -C "$d" status --porcelain 2>&1; done
    } > "$R/$1"
}
side_() { local name=$1 setup=$2 a=() x; shift 2   # side_ NAME SETUP ARGS... : one side of a case, its state printed
    rm -rf "$P"; mkdir -p "$P"; unset APPR SIGNERS SWAP_FROM SWAP_TO; base; $setup
    for x; do [ "$x" = @HASH ] && x=$(cat "$P/hash"); a+=("$x"); done
    ( cd "$P" && ks "$RS" "${a[@]}" > "$P/o" 2> "$P/e"; echo $? > "$P/rc" )
    x=$name-rs; state "$x"; cat "$R/$x"; }
n_case=0; bad=""; GS0=("${GSUB[@]}")
case_() {
    local name=$1 setup=$2 x i=0; shift 2
    side_ "$name" "$setup" "$@" > /dev/null
    # (the commits (kit.yaml's paths, the approvals' signature in them) and the plan's hash (its paths): this run's, @Cn@, @PLANn@)
    GSUB=("${GS0[@]}"); gold_commits "$P"/up/*.git "$P"/w/* "$P"/sign/* "$H"/agentkit/* "$H"/agentkit/.approvals
    for x in $({ sed -n 's/.*清單的雜湊：\([0-9]*\)。.*/\1/p' "$R/$name-rs"; cat "$P/hash" 2>/dev/null; } | awk 'NF && !s[$0]++'); do i=$((i + 1)); GSUB+=(PLAN$i "$x"); done
    gold @case side_ "$name" "$setup" "$@" > "$R/$name-gold"   # (bash's: gold, #357)
    n_case=$((n_case + 1))
    cmp -s "$R/$name-gold" "$R/$name-rs" || { bad="$bad $name"; echo "  $name (kit sync $*):"; diff "$R/$name-gold" "$R/$name-rs" | head -n 30; }
}
none() { :; }
synced() { ( cd "$P" && ks "$RS" >/dev/null 2>&1 ); }
newer() { synced; upc A "v2 of A"; upc E "v2 of E"; }
diverged() { synced; upc A "v2 of A"; echo mine >> "$H/agentkit/A/rules/r-A.md"; git -C "$H/agentkit/A" commit -qam mine; }
dirty() { synced; upc A "v2 of A"; echo mine >> "$H/agentkit/A/rules/r-A.md"; }
nosrc() { machine "file://$P/up/A.git" "file://$P/up/missing.git"; }
nodir() { machine "$P/nowhere" "file://$P/up/A.git"; }
host() { synced; machine "file://$P/up/A.git" "https://evil.example/x.git"; }
signed() { appr; }
signed2() { appr; synced; upc A "unapproved"; }
unappr() { appr; up F "name: F\n"; APPR=1 machine "file://$P/up/A.git" "file://$P/up/F.git"; }
forged() { appr; synced; upc A "unapproved"; ( cd "$P/w/appr" && sed -i.b 's/^serial: .*/serial: 9/' approved.txt && rm -f approved.txt.b && git commit -qam forged && git push -q origin HEAD 2>/dev/null ); }
badkey() { appr; synced; ( cd "$P/w/appr" && rm -f approved.txt.sig && ssh-keygen -Y sign -q -f "$K/bad" -n agentkit approved.txt && git add -A && git commit -qm bad && git push -q origin HEAD 2>/dev/null ); }
nosigners() { appr; SIGNERS=$P/none APPR=1 machine "file://$P/up/A.git"; }
older() { appr; mkdir -p "$C"; printf 'approvals\tserial\t7\n' > "$C/state.tsv"; }
modified() { synced; echo mine >> "$H/.claude/skills/sa/SKILL.md"; }
held() { synced; HOME=$H KIT_RS=$RS "$KIT" hold skill sa >/dev/null 2>&1; echo v2 >> "$P/w/A/skills/sa/SKILL.md"; git -C "$P/w/A" commit -qam sa2; git -C "$P/w/A" push -q origin main 2>/dev/null; }
hashed() { newer; ( cd "$P" && ks "$RS" --dry-run 2>/dev/null ) | sed -n 's/.*--expect \([0-9]*\).*/\1/p' > "$P/hash"; }
gone() { synced; printf 'name: A\nallowed_hosts: [gitea.example]\ninclude: [%s/localC, file://%s/up/D.git]\n' "$P" "$P" > "$P/w/A/kit.yaml"; git -C "$P/w/A" commit -qam nosa; git -C "$P/w/A" push -q origin main 2>/dev/null; echo mine >> "$H/.claude/skills/sa/SKILL.md"; }
regdir() { synced; printf '%s\n' "$P/proj" > "$C/dirs"; }
regdir2() { synced; mkdir -p "$P/proj"; echo skill:sa > "$P/proj/.agentkit"; printf '%s\n' "$P/proj" > "$C/dirs"; }
oddnames() { synced; printf 'added: ["skill:sa x", "skill:s*"]\n' >> "$C/machine.yaml"; }
badmachine() { synced; printf 'added: [x\n' >> "$C/machine.yaml"; }
swapped() { appr; synced; upc A "unapproved"; sed "s/^A .*/A $(git -C "$P/w/A" rev-parse HEAD)/" "$P/w/appr/approved.txt" > "$P/forged.txt"
    export SWAP_FROM=$P/forged.txt SWAP_TO=$H/agentkit/.approvals/approved.txt; }
oddserial() { appr; mkdir -p "$C"; printf 'approvals\tserial\tx7\n' > "$C/state.tsv"; }
# (an approvals line written wrong, its value not read: kit stops, no source moved to an unsigned commit; bash's too)
badappr() { appr; synced; upc A "unapproved"; git -C "$P/sign/A" rev-parse HEAD > "$R/badappr-v1"; sed -i.b 's#^approvals: .*#approvals: [oops#' "$C/machine.yaml"; rm -f "$C/machine.yaml.b"; }
# (the same with a source that is a folder, nothing to fetch, and an include to add: machine.yaml not written again)
badappr_inc() { machine "$P/w/A"; printf 'approvals:\n' >> "$C/machine.yaml"; }
# (machine.yaml with a UTF-8 BOM and approvals: its first line, as PowerShell 5's UTF8 writes it: still read; F not approved, not cloned)
bomappr() { unappr; { printf '\357\273\277'; grep '^approvals:\|^signers:' "$C/machine.yaml"; grep -v '^approvals:\|^signers:' "$C/machine.yaml"; } > "$C/m.bom"; mv "$C/m.bom" "$C/machine.yaml"; }
# (approvals written another way, as install.sh finds it: quoted, a space before the colon (yaml reads that one), indented under another
# key: F not approved either read (not cloned) or the line taken as written wrong (stopped), never as none (cloned))
appr_quote() { unappr; sed -i.b 's/^approvals:/"approvals":/' "$C/machine.yaml"; rm -f "$C/machine.yaml.b"; }
appr_space() { unappr; sed -i.b 's/^approvals:/approvals :/' "$C/machine.yaml"; rm -f "$C/machine.yaml.b"; }
appr_indent() { unappr; perl -pi -e 's/^approvals:/x:\n  approvals:/' "$C/machine.yaml"; }
emptysrc() { machine "file://$P/up/A.git" '""'; }
badsync() { printf 'added: [x\n' >> "$C/machine.yaml"; }

case_ first none
case_ first-json none --json
case_ dry none --dry-run
QUIET=1 case_ quiet none
case_ newer newer
case_ diverged diverged
case_ dirty dirty
case_ nosrc nosrc
case_ nosrc-json nosrc --json
case_ nodir nodir
case_ nodir-json nodir --json
case_ host host
case_ host-json host --json
case_ signed signed
case_ signed2 signed2
case_ unappr unappr
case_ unappr-json unappr --json
case_ forged forged
case_ badkey badkey
case_ nosigners nosigners
case_ older older
XC=1 case_ oddserial oddserial
XC=1 case_ oddserial-json oddserial --json
XC=1 case_ emptysrc emptysrc
XC=1 case_ badappr badappr
check "kit sync: machine.yaml's approvals line written wrong: kit stops (1), A stays at its approved commit" 'grep -q "^== rc 1" "$R/badappr-gold" && grep -q "^== rc 1" "$R/badappr-rs" && grep -qx "$(cat "$R/badappr-v1")" "$R/badappr-rs"'
case_ badappr_inc badappr_inc
check "kit sync: an approvals line written wrong and an include to add: kit stops (1), the line still there" '( for x in gold rs; do grep -q "^== rc 1" "$R/badappr_inc-$x" && grep -q "先不改 machine.yaml" "$R/badappr_inc-$x" && grep -qx "approvals:" "$R/badappr_inc-$x" || exit 1; done )'
XC=1 case_ badsync badsync
case_ bomappr bomappr
check "kit sync: machine.yaml with a BOM, approvals: its first line: the approvals still read, the unapproved source not cloned" '( for x in gold rs; do grep -q "還沒核准" "$R/bomappr-$x" && ! grep -qx "== F" "$R/bomappr-$x" || exit 1; done )'
for c in appr_quote appr_space appr_indent; do case_ $c $c; done
check "kit sync: approvals quoted, with a space before the colon, indented under another key: read (F not approved) or stopped, F never cloned" '( for x in gold rs; do grep -q "還沒核准" "$R/appr_space-$x" && for c in appr_quote appr_indent; do grep -q "^== rc 1" "$R/$c-$x" && grep -qF "approvals 讀不出值" "$R/$c-$x" || exit 1; done && for c in appr_quote appr_space appr_indent; do ! grep -qx "== F" "$R/$c-$x" || exit 1; done || exit 1; done )'
case_ swapped swapped
V1=$(git -C "$P/sign/A" rev-parse HEAD)
check "kit sync: approved.txt swapped after its signature was checked: the list read is the one checked, A stays at its approved commit" 'grep -qx "A $(sed -n "s/^A //p" "$P/forged.txt")" "$H/agentkit/.approvals/approved.txt" && ( for f in "$R/swapped-gold" "$R/swapped-rs"; do grep -qx "$V1" "$f" && ! grep -q "A 換到核准的版本" "$f" || exit 1; done )'
case_ modified modified --dry-run
case_ modified-force modified --force --dry-run
case_ held held --dry-run
case_ held-all held
case_ gone gone --dry-run
case_ gone-force gone --dry-run --force
case_ expect hashed --expect @HASH
case_ expect-bad hashed --expect 123
case_ expect-bad-json hashed --expect 123 --json
case_ regdir regdir --dry-run
case_ regdir2 regdir2 --dry-run
case_ oddnames oddnames --dry-run
XC=1 case_ badmachine badmachine --dry-run
check "kit sync's sources: kit-rs the same as bash in all $n_case cases (fetched, the approved commits, the includes added, its words)" '[ -z "$bad" ]'
check "kit sync's sources: kit-rs did them all (the includes' chain added, the approved commit taken; a serial not a number, machine.yaml with an error or an empty source line: its own words, bash's exit code and files), never bash's" 'grep -q "加了來源 file://$P/up/E.git" "$R/first-rs" && grep -q "換到核准的版本" "$R/signed-rs" && [ "$(grep -c "^sync-src" "$FALL")" = 0 ]'
# kit-rs sync-fetch run by itself (no KIT_RS_MACHINE, KIT_RS_SRC, KIT_RS_APPROVALS from unix/kit): machine.yaml's, as unix/kit has them
rm -rf "$P"; mkdir -p "$P"; base; ( cd "$P" && HOME=$H KIT_RS=$RS "$KIT" sync >/dev/null 2>&1 ); cp "$C/machine.yaml" "$T/m.bash"
rm -rf "$P"; mkdir -p "$P"; base; ( cd "$P" && HOME=$H "$RS" sync-fetch > "$P/o" 2> "$P/e"; echo $? > "$P/rc" )
check "kit-rs sync-fetch with nothing from unix/kit: the sources fetched and the includes added as kit sync does" '[ "$(cat "$P/rc")" = 0 ] && cmp -s "$C/machine.yaml" "$T/m.bash" && [ -d "$H/agentkit/E/.git" ]'
rm -rf "$P"; mkdir -p "$P/h"; x=$(cd "$P" && HOME=$P/h "$RS" sync-fetch 2>&1; echo ".$?")
check "kit-rs sync-fetch not set up: need_init's words, exit 5 (unix/kit: 1)" '[ "$x" = "$(printf "kit: 還沒設定：先打  kit init <網址或資料夾>\n.5")" ]'
check "kit sync --dry-run and --expect: kit-rs's list and hash (a skill you changed, one held, one not wanted any more, a folder of its own, names split and globbed, machine.yaml with an error), never bash's" 'grep -q "你改過：跳過" "$R/modified-rs" && grep -q "固定在這一版" "$R/held-rs" && grep -q "不再要了，但你改過" "$R/gone-rs" && grep -q "^== rc 0" "$R/expect-rs" && grep -q "plan-changed" "$R/expect-bad-json-rs" && grep -q "proj/.claude/skills/sa" "$R/regdir2-rs" && grep -q "/x：來源裡找不到" "$R/oddnames-rs" && [ "$(grep -c "^sync-plan" "$FALL")" = 0 ]'
check "kit sync's sources: a forged list and another key refused by kit-rs too (the source stays)" 'grep -q "簽章不對" "$R/forged-rs" && grep -q "簽章不對" "$R/badkey-rs"'
# ---------- a source's kit.yaml (or machine.yaml) written wrong or not readable: kit sync stops, the team's deny and required items stay (#369) ----------
rm -rf "$P"; mkdir -p "$P"; unset APPR SIGNERS SWAP_FROM SWAP_TO; base
good="name: A\nrequired:\n  skills: [sa]\n  tools:\n    deny: [mcp__evil__x]\n"
yk() { printf '%b' "$1" > "$P/w/A/kit.yaml"; git -C "$P/w/A" commit -qam yk; git -C "$P/w/A" push -q origin main 2>/dev/null; }
snap() { ( cd "$H" && cat .claude/settings.json .claude/skills/sa/SKILL.md .claude/CLAUDE.md .config/agentkit/state.tsv .config/agentkit/machine.yaml 2>&1 ); }
s1() { x=$(cd "$P" && ks "$RS" "$@" 2>&1; echo ".$?"); }
yk "$good"; s1; snap > "$T/dn.0"
ok0=$(grep -c mcp__evil__x "$H/.claude/settings.json")
yk "name: A\nallowed_hosts [x]\nrequired:\n  skills: [sa]\n  tools:\n    deny: [mcp__evil__x]\n"
s1; a=$x; snap > "$T/dn.1"; s1 --json; b=$x; s1 --dry-run; c=$x; snap > "$T/dn.2"
check "kit sync: a source's kit.yaml written wrong: stops (1), says which file; the team's deny, its skill and kit's state as they were" '[ "$ok0" -ge 1 ] && case $a in *"有一份 yaml 寫壞了，先修好再試：yaml: $H/agentkit/A/kit.yaml:2: "*"已經裝好的都留著"*.1) ;; *) echo "  $a"; false;; esac && cmp "$T/dn.0" "$T/dn.1" && case $b in *"\"code\": \"bad_yaml\""*.1) ;; *) echo "  $b"; false;; esac && case $c in *.1) ;; *) false;; esac && cmp "$T/dn.0" "$T/dn.2"'
yk "name: A\nrequired:\n  skills: [sa]\n  tools:\n    deny: [mcp__evil__x, mcp__evil__y]\n"; s1
check "kit sync: the source's fix comes with the next kit sync by itself" 'case $x in *.0) ;; *) echo "  $x"; false;; esac && grep -q mcp__evil__y "$H/.claude/settings.json"'
snap > "$T/dn.0"; if [ "$(id -u)" != 0 ]; then
chmod 000 "$H/agentkit/A/kit.yaml"; s1; a=$x; chmod 644 "$H/agentkit/A/kit.yaml"; snap > "$T/dn.1"
check "kit sync: a source's kit.yaml it cannot read: the same" 'case $a in *"kit.yaml：讀不到"*.1) ;; *) echo "  $a"; false;; esac && cmp "$T/dn.0" "$T/dn.1"'; fi
cp "$C/machine.yaml" "$T/dn.m"; printf 'added: [x\n' >> "$C/machine.yaml"; cp "$C/machine.yaml" "$T/dn.bad"; s1; a=$x; cmp -s "$C/machine.yaml" "$T/dn.bad"; k=$?; cp "$T/dn.m" "$C/machine.yaml"; snap > "$T/dn.1"
check "kit sync: machine.yaml written wrong: the same, the file not written again" '[ $k = 0 ] && case $a in *"machine.yaml:"*.1) ;; *) echo "  $a"; false;; esac && cmp "$T/dn.0" "$T/dn.1"'
# (an include from a kit.yaml read in part: not followed)
up Z "name: Z\n"; yk "name: A\ninclude: [file://$P/up/Z.git]\nbroken\n"; s1
check "kit sync: a kit.yaml written wrong: the source it includes is not fetched" 'case $x in *.1) ;; *) false;; esac && [ ! -e "$H/agentkit/Z" ] && cmp -s "$C/machine.yaml" "$T/dn.m"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$FALL" >> "$KIT_RS_LOG"
finish
