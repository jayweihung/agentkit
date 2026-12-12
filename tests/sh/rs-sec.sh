#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit self-update in kit-rs (#291, rs/src/self_up.rs): cmd_self_update and rs_place ----------
# Each case is set up from nothing in the same folders (fixed commit dates: the same commits), then the installed kit's
# self-update run (KIT_RS: a kit-rs that says it is the commit installed, as
# the one CI places would); its stdout, stderr and exit code, the files installed (kit, VERSION, .rev, kit-rs and its mode),
# state.tsv, the clone's commit and status compared with bash's. Every check that can stop it: the hold, no clone, a host not allowed,
# the signed list (forged, another key, older, stale, swapped after its check, no line for kit), the version that needs
# kit-rs, and kit-rs's own (another commit, sha256 not the record's, not in kit-rs.git, says another commit, no kit-rs for
# this machine). kit-rs built here (or $KIT_RS); no cargo: skipped.
# Bash's side of each case (self-update, approve, export-self) is kept in tests/gold/rs-sec/ (lib.sh's gold, #357), not run:
# KIT_GOLD=update makes it again (unix/kit changed since: red). kit-rs's side runs first: the commits (this run's paths and
# keys in them), kit-rs's fakes' sha256, approve's signature and kit.ps1's cksum taken out as @Cn@, @KSn@, @SIG@, @PS1@.
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS; umask 022   # (the modes are in the gold: the same on every machine)
case $(uname -s)-$(uname -m) in Linux-x86_64) RP=linux-x86_64;; Darwin-arm64) RP=darwin-aarch64;; *) echo "kit-rs: no kit-rs for this machine: skipped"; finish; exit;; esac

export GIT_AUTHOR_DATE='1700000000 +0000' GIT_COMMITTER_DATE='1700000000 +0000' GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
P="$T/su"; R="$T/sures"; FALL="$T/su.fall"; : > "$FALL"; mkdir -p "$R"
H="$P/home"; C="$H/.config/agentkit"; KL="$H/.local/share/agentkit"; CL="$H/src/agentkit"
# kit-rs as the one CI would place for the commit installed: says that commit (.rev), does the rest as the kit-rs built here
WR="$T/rswrap"; printf '#!/bin/sh\n[ "$*" = --commit ] && { cat "%s/.rev"; exit 0; }\nexec "%s" "$@"\n' "$KL" "$RS" > "$WR"; chmod 755 "$WR"
# an ssh-keygen that, once a signature checks out, swaps approved.txt for SWAP_FROM (a list nobody signed)
SK="$T/swapbin"; mkdir -p "$SK"; printf '#!/bin/sh
"%s" "$@"; s=$?
[ "$1 $2 $s" != "-Y verify 0" ] || [ ! -f "${SWAP_FROM:-/nonexistent}" ] || cp "$SWAP_FROM" "$SWAP_TO"
exit $s
' "$(command -v ssh-keygen)" > "$SK/ssh-keygen"; chmod +x "$SK/ssh-keygen"; export PATH="$SK:$PATH"
# a uname for a machine kit-rs is not built for
FU="$T/fakeuname"; mkdir -p "$FU"; printf '#!/bin/sh\ncase $1 in -s|"") echo Plan9;; -m) echo mips;; esac\n' > "$FU/uname"; chmod +x "$FU/uname"
K="$T/skey"; mkdir -p "$K"; ssh-keygen -q -t ed25519 -N '' -C approver -f "$K/key"; ssh-keygen -q -t ed25519 -N '' -C other -f "$K/bad"
printf 'jay namespaces="agentkit" %s\n' "$(cat "$K/key.pub")" > "$K/allowed_signers"
s256() { if command -v sha256sum >/dev/null 2>&1; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi | cut -d' ' -f1; }
gi() { git -C "$1" init -q -b main 2>/dev/null || { git -C "$1" init -q && git -C "$1" checkout -q -b main; }; }

# machine [EXTRA] : machine.yaml, one source (a folder whose kit.yaml allows gitea.example), EXTRA lines after
machine() { mkdir -p "$C"; printf '# written by kit - use kit add / kit rm instead of editing\nsources:\n  - %s/srcL\nadded: []\nremoved: []\n%s' "$P" "${1:-}" > "$C/machine.yaml"; }
# base: kit 0.1.0 (K1) in an upstream repo, cloned to ~/src/agentkit and installed from there
base() { mkdir -p "$H" "$P/up" "$P/w/agentkit" "$P/srcL"
    cp -R "$HERE/../unix" "$HERE/../templates" "$HERE/../tools" "$P/w/agentkit/"; echo 0.1.0 > "$P/w/agentkit/VERSION"
    gi "$P/w/agentkit"; git -C "$P/w/agentkit" add -A; git -C "$P/w/agentkit" commit -qm v1
    git clone -q --bare "$P/w/agentkit" "$P/up/agentkit.git"; git -C "$P/w/agentkit" remote add origin "$P/up/agentkit.git"
    git clone -q "file://$P/up/agentkit.git" "$CL" 2>/dev/null; : > "$H/.bashrc"
    HOME=$H PATH="$H/.local/bin:$PATH" sh "$CL/unix/install.sh" --quiet >/dev/null 2>&1
    printf 'name: L\nallowed_hosts: [gitea.example]\n' > "$P/srcL/kit.yaml"; machine
    K1=$(git -C "$P/w/agentkit" rev-parse HEAD); }
# v2 [NEEDS] : kit 0.1.1 (K2) pushed upstream, KIT_NEEDS_RS=NEEDS (1)
v2() { perl -pi -e "s/^KIT_NEEDS_RS=.*/KIT_NEEDS_RS=${1:-1}/" "$P/w/agentkit/unix/kit"; echo 0.1.1 > "$P/w/agentkit/VERSION"
    git -C "$P/w/agentkit" commit -qam v2; git -C "$P/w/agentkit" push -q origin main 2>/dev/null; K2=$(git -C "$P/w/agentkit" rev-parse HEAD); }
# krs COMMIT [SAYS] [SUM] : ~/src/kit-rs.git's kit-rs: COMMIT, kit-rs-<this machine> saying SAYS (COMMIT), SHA256SUMS with SUM
# (its sha256; none: no line); NOFILE=1: no kit-rs-<this machine> in it
krs() { local d="$P/krs"; rm -rf "$d"; mkdir -p "$d"; echo "$1" > "$d/COMMIT"
    printf '#!/bin/sh\necho %s\n' "${2:-$1}" > "$d/kit-rs-$RP"; chmod 755 "$d/kit-rs-$RP"; KS=$(s256 "$d/kit-rs-$RP"); KSALL="${KSALL:-} $KS"
    case ${3:-} in none) printf 'abc  kit-rs-other\n';; *) printf '%s  kit-rs-%s\n' "${3:-$KS}" "$RP";; esac > "$d/SHA256SUMS"
    [ -z "${NOFILE:-}" ] || rm -f "$d/kit-rs-$RP"
    [ -d "$H/src/kit-rs.git" ] || git init -q --bare "$H/src/kit-rs.git"
    gi "$d"; git -C "$d" add -A; git -C "$d" commit -qm kit-rs; git -C "$d" push -q -f "$H/src/kit-rs.git" HEAD:refs/heads/kit-rs; }
# placed COMMIT : a kit-rs of COMMIT next to kit already
placed() { printf '#!/bin/sh\necho %s\n' "$1" > "$KL/kit-rs"; chmod 755 "$KL/kit-rs"; }
# alist SERIAL LINE... : the approvals repo's approved.txt (signed with KEYF, $K/key), pushed; machine.yaml uses it
alist() { local a="$P/w/appr" s=$1; shift
    [ -d "$a/.git" ] || { mkdir -p "$a"; gi "$a"; git -C "$a" commit -q --allow-empty -m start; git clone -q --bare "$a" "$P/up/appr.git"; git -C "$a" remote add origin "$P/up/appr.git"; }
    { echo "# agentkit approvals - signed with kit approve; do not edit by hand"; echo "serial: $s"; printf '%s\n' "$@"; } > "$a/approved.txt"
    rm -f "$a/approved.txt.sig"; ssh-keygen -Y sign -q -f "${KEYF:-$K/key}" -n agentkit "$a/approved.txt"
    git -C "$a" add -A; git -C "$a" commit -qm "serial $s"; git -C "$a" push -q origin main 2>/dev/null
    machine "$(printf 'approvals: file://%s/up/appr.git\nsigners: %s\n' "$P" "${SIGNERS:-$K/allowed_signers}")"; }
state() {
    { echo "== rc $(cat "$P/rc")"; echo "== stdout"; cat "$P/o"; echo "== stderr"; cat "$P/e"
      echo "== installed"; for f in kit VERSION .rev .repo kit-rs kit-rs.new; do [ -e "$KL/$f" ] && echo "$f $(ls -l "$KL/$f" | cut -c1-10) $(case $f in kit|VERSION) cksum < "$KL/$f";; *) head -c 300 "$KL/$f" | tr '\n' '|';; esac)"; done   # (the others: a commit, a path, kit-rs's fakes)
      echo "== state"; cat "$C/state.tsv" 2>/dev/null
      echo "== clone"; git -C "$CL" rev-parse HEAD 2>&1; git -C "$CL" status --porcelain 2>&1
      [ ! -d "$H/agentkit/.approvals" ] || { echo "== approvals"; git -C "$H/agentkit/.approvals" rev-parse HEAD 2>&1; }
    } > "$R/$1"
}
side_() { local name=$1 setup=$2 x   # side_ NAME SETUP : one side of a case, its state printed
    rm -rf "$P"; mkdir -p "$P"; unset SWAP_FROM SWAP_TO XPATH KEYF SIGNERS NOFILE HOLD_OK KSALL; base; $setup
    ( cd "$P" && HOME=$H AGENTKIT_CONFIG=$C AGENTKIT_SOURCES=$H/agentkit KIT_RS=$WR KIT_RS_LOG=$FALL KIT_HOLD_OK=${HOLD_OK:-} PATH="${XPATH:+$XPATH:}$PATH" \
        "$KL/kit" self-update > "$P/o" 2> "$P/e"; echo $? > "$P/rc" )
    ls -d "$C/sync.lock" "$C/sync.lock.rs" > "$R/$name-lock" 2> /dev/null   # (kit's lock: given back however it ends, below)
    x=$name-rs; state "$x"; cat "$R/$x"; }
n_case=0; bad=""; GS0=("${GSUB[@]}")
case_() {
    local name=$1 setup=$2 x i=0
    side_ "$name" "$setup" > /dev/null
    # (the commits (the kit copied from here, this run's paths and key in them) and kit-rs's fakes' sha256 (each krs): this run's, @Cn@, @KSn@)
    GSUB=("${GS0[@]}"); gold_commits "$P"/up/*.git "$P"/w/* "$P/krs" "$H/src/kit-rs.git" "$CL" "$H/agentkit/.approvals"
    for x in ${KSALL:-}; do i=$((i + 1)); GSUB+=(KS$i "$x" KSS$i "${x:0:12}"); done
    gold @su side_ "$name" "$setup" > "$R/$name-gold"   # (bash's: gold, #357)
    n_case=$((n_case + 1))
    cmp -s "$R/$name-gold" "$R/$name-rs" || { bad="$bad $name"; echo "  $name:"; diff "$R/$name-gold" "$R/$name-rs" | head -n 30; }
}
# upstream, no approvals
newer() { v2; krs "$K2"; }
newer_nokrs() { v2; }
newer0_nokrs() { v2 0; }
other() { v2; krs 1111111111111111111111111111111111111111; }
other0() { v2 0; krs 1111111111111111111111111111111111111111; placed old; }
badsum() { v2; krs "$K2" "$K2" 0123456789012345678901234567890123456789012345678901234567890123; }
badsum0() { v2 0; krs "$K2" "$K2" 0123456789012345678901234567890123456789012345678901234567890123; }
nosum() { v2; krs "$K2" "$K2" none; }
nofile() { v2; NOFILE=1 krs "$K2"; }
lies() { v2; krs "$K2" 2222222222222222222222222222222222222222; }
lies0() { v2 0; krs "$K2" 2222222222222222222222222222222222222222; }
other_uname() { v2; krs "$K2"; XPATH=$FU; }
latest() { krs "$K1"; placed "$K1"; }
latest_place() { krs "$K1"; }
ahead() { v2; krs "$K2"; echo x > "$CL/x"; git -C "$CL" add x; git -C "$CL" commit -qm local; }
noup() { git -C "$CL" branch -q --unset-upstream; krs "$K1"; }
norepo() { rm -f "$KL/.repo"; }
noclone() { echo "$P/nowhere" > "$KL/.repo"; }
held() { v2; krs "$K2"; printf 'hold=00:00-23:59 1-7\n' > "$C/office.conf"; }
held_odd() { v2; krs "$K2"; printf 'hold=  25:00-x \n' > "$C/office.conf"; }
held_ok() { held; HOLD_OK=1; }
host() { v2; krs "$K2"; git -C "$CL" remote set-url origin https://evil.example/agentkit.git; }
host_rewrite() { signed; machine "$(printf 'approvals: https://gitea.example/appr.git\nsigners: %s\n' "$K/allowed_signers")"; printf '[url "https://other.example/"]\n\tinsteadOf = https://gitea.example/\n' > "$H/.gitconfig"; }
fetchfail() { v2; krs "$K2"; mv "$P/up/agentkit.git" "$P/up/gone.git"; }
# (a version from before install.sh's --repo: the clone's own install.sh is the one run)
norepoopt() { perl -ni -e 'print unless /^\s+--repo\)/' "$P/w/agentkit/unix/install.sh"; }
oldinstall() { norepoopt; v2; krs "$K2"; perl -pi -e 's/REV=\$2; shift 2/shift 2/' "$CL/unix/install.sh"; }
installfail() { norepoopt; v2; krs "$K2"; printf 'exit 1\n' > "$CL/unix/install.sh"; }
machine_odd() { v2; krs "$K2"; printf 'sources: [x\n' > "$C/machine.yaml"; }
nomachine() { v2; krs "$K2"; rm -f "$C/machine.yaml"; }
# signed approvals: the kit's commit (agentkit), its kit-rs (kit-rs COMMIT, kit-rs-<this machine> SHA256)
signed() { v2; krs "$K2"; alist 1 "agentkit $K2" "kit-rs $K2" "kit-rs-$RP $KS"; }
signed_nokit() { v2; krs "$K2"; alist 1 "other $K2" "kit-rs $K2" "kit-rs-$RP $KS"; }
signed_rsline() { v2; krs "$K2"; alist 1 "agentkit $K2" "kit-rs $K1" "kit-rs-$RP $KS"; }
signed_nosha() { v2; krs "$K2"; alist 1 "agentkit $K2" "kit-rs $K2"; }
signed_badsha() { v2; krs "$K2"; alist 1 "agentkit $K2" "kit-rs $K2" "kit-rs-$RP 0123456789012345678901234567890123456789012345678901234567890123"; }
signed_badsha0() { v2 0; krs "$K2"; alist 1 "agentkit $K2" "kit-rs $K2" "kit-rs-$RP 0123456789012345678901234567890123456789012345678901234567890123"; }
signed_changed() { v2; krs "$K2"; alist 1 "agentkit $K2" "kit-rs $K2" "kit-rs-$RP $KS"; krs "$K2" "$K2
# changed after it was signed"; }
forged() { signed; ( cd "$P/w/appr" && perl -pi -e 's/^serial: .*/serial: 9/' approved.txt && git commit -qam forged && git push -q origin main 2>/dev/null ); }
badkey() { v2; krs "$K2"; KEYF=$K/bad alist 1 "agentkit $K2" "kit-rs $K2" "kit-rs-$RP $KS"; }
nosigners() { v2; krs "$K2"; SIGNERS=$P/none alist 1 "agentkit $K2" "kit-rs $K2" "kit-rs-$RP $KS"; }
older() { signed; printf 'approvals\tserial\t7\n' > "$C/state.tsv"; }
oddserial() { signed; printf 'approvals\tserial\tx7\n' > "$C/state.tsv"; }
stale() { signed; git clone -q "file://$P/up/appr.git" "$H/agentkit/.approvals"; mv "$P/up/appr.git" "$P/up/appr-gone.git"; }
noorigin() { signed; git -C "$CL" remote remove origin; }
notfound() { v2; krs "$K2"; alist 1 "agentkit 3333333333333333333333333333333333333333" "kit-rs $K2" "kit-rs-$RP $KS"; }
swapped() { signed; sed "s/^agentkit .*/agentkit $K1/" "$P/w/appr/approved.txt" > "$P/forged.txt"; export SWAP_FROM=$P/forged.txt SWAP_TO=$H/agentkit/.approvals/approved.txt; }
# an approvals line its value cannot be read from (empty; a list never closed: machine.yaml with an error, bash's)
broken() { signed; perl -pi -e 's/^approvals: .*/approvals:/' "$C/machine.yaml"; }
broken_odd() { signed; perl -pi -e 's/^approvals: .*/approvals: [oops/' "$C/machine.yaml"; }
# machine.yaml with a UTF-8 BOM and approvals: its first line (PowerShell 5's UTF8): still read (a forged list: not updated), or written wrong
bomline() { { printf '\357\273\277'; grep '^approvals:\|^signers:' "$C/machine.yaml"; grep -v '^approvals:\|^signers:' "$C/machine.yaml"; } > "$C/m.bom"; mv "$C/m.bom" "$C/machine.yaml"; }
bom() { forged; bomline; }
bom_broken() { broken; bomline; }
# approvals written another way (as install.sh finds it): quoted, a space before the colon (yaml reads that one), indented under
# another key: a forged list either read (refused) or the line taken as written wrong (stopped), never as none (updated)
appr_quote() { forged; perl -pi -e 's/^approvals:/"approvals":/' "$C/machine.yaml"; }
appr_space() { forged; perl -pi -e 's/^approvals:/approvals :/' "$C/machine.yaml"; }
appr_indent() { forged; perl -pi -e 's/^approvals:/x:\n  approvals:/' "$C/machine.yaml"; }
signed_latest() { krs "$K1"; alist 1 "agentkit $K1" "kit-rs $K1" "kit-rs-$RP $KS"; }

for c in newer newer_nokrs newer0_nokrs other other0 badsum badsum0 nosum nofile lies lies0 other_uname latest latest_place ahead noup \
    norepo noclone held held_odd held_ok host host_rewrite fetchfail oldinstall installfail machine_odd nomachine \
    signed signed_nokit signed_rsline signed_nosha signed_badsha signed_badsha0 signed_changed forged badkey nosigners older oddserial stale \
    noorigin notfound swapped broken broken_odd bom bom_broken appr_quote appr_space appr_indent signed_latest; do case_ "$c" "$c"; done
check "kit self-update: kit-rs the same as bash in all $n_case cases (words, exit code, what is installed, kit-rs placed or not, state.tsv, the clone)" '[ -z "$bad" ]'
r() { cat "$R/$1-rs"; }
# a clone whose install.sh is older than the version gone to (nothing moves a clone): that version's own is run
oldclone() { v2; krs "$K2"; printf 'cp nothing-here /nowhere/ || exit 1\n' > "$CL/unix/install.sh"; }
side_ oldclone oldclone > /dev/null
check "kit self-update: the new version's own install.sh, not the clone's (older, failing): updated, the clone as it was, no install.new.sh left" 'r oldclone | grep -qx "== rc 0" && r oldclone | grep -qF "kit：已更新到 0.1.1" && r oldclone | grep -qx " M unix/install.sh" && [ ! -e "$KL/install.new.sh" ]'
check "kit self-update by kit-rs: updated and kit-rs placed (SHA256SUMS; signed: the record), the approved commit checked out" 'r newer | grep -qF "kit：kit-rs 放好了（kit-rs-$RP，sha256 對過SHA256SUMS）" && r newer | grep -q "^== rc 0" && r signed | grep -qF "sha256 對過核准紀錄" && r signed | grep -qx "$K2"'
check "kit self-update by kit-rs: a version that needs kit-rs is not gone to without its own kit-rs (each reason said), kit as it was, exit 1" '
    for c in newer_nokrs other badsum nosum nofile lies other_uname signed_rsline signed_nosha signed_badsha signed_changed; do r $c | grep -q "^== rc 1" && r $c | grep -qF "kit: 不更新到 ${K2:0:12}：" && r $c | grep -qx "VERSION .* $(echo 0.1.0 | cksum)" || { echo "  $c"; exit 1; }; done'
check "kit self-update by kit-rs: a sha256 not as SHA256SUMS or the record says, another commit, not there, says another commit, no kit-rs here: said why" '
    r badsum | grep -qF "跟SHA256SUMS的 012345678901 不一樣" && r signed_badsha | grep -qF "跟核准紀錄的 012345678901 不一樣" && r signed_changed | grep -qF "跟核准紀錄的 " &&
    r other | grep -qF "是 111111111111 編的" && r nofile | grep -qF "kit-rs 裡沒有 kit-rs-$RP" && r lies | grep -qF "在這台跑不起來，或說它不是這一版" && r other_uname | grep -qF "這台（Plan9 mips）沒有 kit-rs" &&
    r signed_rsline | grep -qF "核准紀錄沒有這一版的 kit-rs-$RP" && r nosum | grep -qF "kit-rs 的 SHA256SUMS 沒有 kit-rs-$RP"'
check "kit self-update by kit-rs: a version that does not need kit-rs: updated, kit-rs not placed (the old one taken away), why kept in state.tsv" '
    r other0 | grep -qF "沒放 kit-rs（~/src/kit-rs.git 的 kit-rs 是 111111111111 編的，不是這一版），照舊全用 bash" && ! r other0 | grep -q "^kit-rs " && r other0 | grep -q "^rs	why	" && r badsum0 | grep -q "^== rc 0" && r signed_badsha0 | grep -qF "沒放 kit-rs（kit-rs-$RP 的 sha256 "'
check "kit self-update by kit-rs: the signed list forged, by another key, older, no signers, not pulled, no line for kit, an approvals line written wrong, machine.yaml with a BOM and approvals: first, approvals quoted, with a space before the colon, indented: not updated" '
    for c in forged badkey older nosigners stale signed_nokit noorigin notfound broken broken_odd bom bom_broken appr_quote appr_space appr_indent; do r $c | grep -q "^== rc 1" && r $c | grep -qx "VERSION .* $(echo 0.1.0 | cksum)" || { echo "  $c"; exit 1; }; done &&
    r forged | grep -qF "簽章不對" && r appr_space | grep -qF "簽章不對" && r appr_quote | grep -qF "approvals 讀不出值" && r appr_indent | grep -qF "approvals 讀不出值" && r badkey | grep -qF "簽章不對" && r older | grep -qF "比上次用的舊" && r stale | grep -qF "沒辦法更新核准紀錄，不知道有沒有新核准的版本" && r signed_nokit | grep -qF "kit 本身（agentkit）沒有有效的核准，不更新"'
check "kit self-update by kit-rs: approved.txt swapped after its signature was checked: the list checked is the one used (the signed commit installed)" 'r swapped | grep -qx "$K2" && r swapped | grep -qx "VERSION .* $(echo 0.1.1 | cksum)"'
check "kit self-update by kit-rs: held (office.conf hold=; one it cannot read too, said), a host not allowed (exit 1), no clone: refused before anything" '
    r held | grep -qF "kit: 現在在 office.conf 的 hold=00:00-23:59 1-7 裡（例如盤中）" && r held_odd | grep -qF "hold= 看不懂" && r held_ok | grep -q "^== rc 0" &&
    r host | grep -qF "kit: evil.example 不在允許的主機清單：gitea.example" && r host | grep -q "^== rc 1" && r host_rewrite | grep -qF "kit: git 設定把網址改到 other.example，不在允許的主機清單" && r host_rewrite | grep -q "^== rc 1" && r norepo | grep -qF "不知道 kit 是從哪個 clone 裝的"'
check "kit self-update by kit-rs: kit's lock (sync.lock, sync.lock.rs) given back however it ends: updated, held, a host not allowed (Src::die, t1h on 785bca2), no clone" '
    for c in newer held host host_rewrite norepo; do [ -e "$R/$c-lock" ] && [ ! -s "$R/$c-lock" ] || { echo "  $c: $(cat "$R/$c-lock" 2>/dev/null)"; exit 1; }; done'
check "kit self-update: none refused as an input kit does not take (machine.yaml with an error, a serial kept that is not a number: done, or said why)" '[ ! -s "$FALL" ]'
# a kit-rs that crashes in kit self-update: said, with how to have a newer kit without it, which then does; kit as it was till then
CR="$T/rscrash"; printf '#!/bin/sh\n[ "$*" = --commit ] && { cat "%s/.rev"; exit 0; }\nexit 101\n' "$KL" > "$CR"; chmod 755 "$CR"
rm -rf "$P"; mkdir -p "$P"; base; newer; v0=$(cat "$KL/VERSION")
out=$(cd "$P" && HOME=$H AGENTKIT_CONFIG=$C AGENTKIT_SOURCES=$H/agentkit KIT_RS=$CR "$KL/kit" self-update 2>&1); rc=$?; v1=$(cat "$KL/VERSION")
how="git -C $CL fetch && s=\$(git -C $CL show '@{u}:unix/install.sh') && sh -c \"\$s\" sh --repo $CL --rev '@{u}'"; printf 'exit 1\n' > "$CL/unix/install.sh"; ( cd "$P" && HOME=$H AGENTKIT_CONFIG=$C AGENTKIT_SOURCES=$H/agentkit sh -c "$how" > "$P/o" 2>&1 ); no=0; sh -c "$(printf '%s' "$how" | sed 's|:unix/install|:unix/none|')" >/dev/null 2>&1 || no=$?
check "kit self-update, kit-rs crashed: said (its exit code), kit as it was; the line it says puts the newer kit and its kit-rs there (no such script there: that line fails, not 0)" '[ $rc = 101 ] && [ $no != 0 ] && [ "$out" = "kit: kit-rs 做 self-update 時當掉了（結束碼 101）。換新版：$how" ] && [ "$v1" = "$v0" ] && [ "$(cat "$KL/VERSION")" = 0.1.1 ] && [ "$("$KL/kit-rs" --commit)" = "$K2" ]'

# ---------- kit status --json with approvals in kit-rs (#291, rs/src/status.rs): the signed list here already (kit sync's clone),
# its serial, the approved commits next to the ones in use, what waits for the signer; bash's side: gold ----------
stj() { ( cd "$P" && HOME=$H AGENTKIT_CONFIG=$C AGENTKIT_SOURCES=$H/agentkit KIT_RS=$WR KIT_RS_LOG=$FALL "$KL/kit" status --json --fields self,approvals,pending,sources 2>&1; echo "rc $?" ) | grep -v '^  "at": '; }
bad_st=""; n_st=0
for c in signed signed_nokit forged badkey nosigners older stale notfound signed_latest broken; do
    rm -rf "$P"; mkdir -p "$P"; unset SWAP_FROM SWAP_TO XPATH KEYF SIGNERS NOFILE HOLD_OK KSALL; base; $c
    [ "$c" = signed_nokit ] || [ -d "$H/agentkit/.approvals" ] || git clone -q "file://$P/up/appr.git" "$H/agentkit/.approvals" 2>/dev/null
    GSUB=("${GS0[@]}"); gold_commits "$P"/up/*.git "$P"/w/* "$P/krs" "$H/src/kit-rs.git" "$CL" "$H/agentkit/.approvals"
    x=$(stj); y=$(gold @st stj); n_st=$((n_st + 1))
    [ "$x" = "$y" ] || { bad_st="$bad_st $c"; echo "  status $c:"; diff <(printf '%s\n' "$y") <(printf '%s\n' "$x") | head -n 20; }
    [ "$c" != signed ] || st_signed=$x
done
check "kit status --json with approvals: kit-rs the same as bash ($n_st cases: good, no list here, forged, another key, no signers, older, stale, an approvals line written wrong)" '[ -z "$bad_st" ] && printf "%s" "$st_signed" | grep -qF "\"approvals\": {\"serial\": 1, \"used\": null, \"valid\": true}" && printf "%s" "$st_signed" | grep -qF "\"kind\": \"sign\", \"name\": \"agentkit\""'

# ---------- kit approve in kit-rs (#291, rs/src/approve.rs): cmd_approve ----------
# The same way: each case set up from nothing twice, kit approve run by bash and by kit-rs (unix/kit hands it over at its
# top); its words, exit code, approved.txt and its signature, the approvals repo's commits and what it pushed, state.tsv's sign
# lines compared. Every way it stops: no clone, uncommitted changes, no key or approvals repo, not answered yes, the signing or
# the commit or the push failing; what bash reads its own way (a serial $(( )) cannot take, CDPATH) left to bash.
AP="$T/ap"; AR="$T/apres"; mkdir -p "$AR"; AH="$AP/home"; AC="$AH/conf"
abase() { mkdir -p "$AH" "$AC" "$AP/up"
    for s in srcA srcB; do mkdir -p "$AP/$s"; gi "$AP/$s"; echo one > "$AP/$s/f"; git -C "$AP/$s" add -A; git -C "$AP/$s" commit -qm "one of $s"
        echo two >> "$AP/$s/f"; git -C "$AP/$s" commit -qam "two of $s"; git clone -q --bare "$AP/$s" "$AP/up/$s.git"; git -C "$AP/$s" remote add origin "$AP/up/$s.git"; git -C "$AP/$s" fetch -q origin; done
    mkdir -p "$AP/appr"; gi "$AP/appr"; git -C "$AP/appr" commit -q --allow-empty -m start; git clone -q --bare "$AP/appr" "$AP/up/appr.git"
    git -C "$AP/appr" remote add origin "$AP/up/appr.git"; git -C "$AP/appr" fetch -q origin; git -C "$AP/appr" branch -q -u origin/main; }
akit() { HOME=$AH AGENTKIT_CONFIG=$AC KIT_RS_LOG=$FALL "$KIT" approve "$@"; }
once() { ( cd "$AP" && KIT_RS=$RS akit "$AP/appr" "$AP/srcA" --key "$K/key" --yes >/dev/null 2>&1 ); }
newc() { echo "$2" >> "$AP/$1/f"; git -C "$AP/$1" commit -qam "$2"; }
changed() { once; newc srcA three; newc srcA four; git -C "$AP/srcA" push -q origin main 2>/dev/null; }
unpushed() { once; newc srcA three; }
dirty() { echo x >> "$AP/srcA/f"; }
badkey() { echo "not a key" > "$AP/badkey"; chmod 600 "$AP/badkey"; }
hook() { printf '#!/bin/sh\nexit 1\n' > "$AP/appr/.git/hooks/pre-commit"; chmod +x "$AP/appr/.git/hooks/pre-commit"; }
pushfail() { once; git -C "$AP/appr" remote set-url origin "$AP/up/nowhere.git"; }
serial() { printf '# kept?\nserial: %s\nkit-rs 0123456789abcdef\nthree fields here\n  srcB   abc\n' "$1" > "$AP/appr/approved.txt"; }
s007() { serial 007; }; s08() { serial 08; }; sx() { serial x7; }; swrap() { serial 99999999999999999999; }; sempty() { serial ""; }
empty() { mkdir -p "$AP/srcE"; gi "$AP/srcE"; }
crlf() { printf 'serial: 4\r\nsrcA 1111111111111111111111111111111111111111\r\n' > "$AP/appr/approved.txt"; }
crlf2() { printf 'serial: 4\nsrcA 1111111111111111111111111111111111111111\r\nsrcB 2222\r\n' > "$AP/appr/approved.txt"; }
astate() { { echo "== rc $(cat "$AP/rc")"; echo "== stdout"; cat "$AP/o"; echo "== stderr"; cat "$AP/e"; echo "== approved.txt"; cat 2>/dev/null "$AP/appr/approved.txt"
      echo "== sig $(cksum 2>/dev/null < "$AP/appr/approved.txt.sig") $(ssh-keygen -Y verify -f "$K/allowed_signers" -I jay -n agentkit -s "$AP/appr/approved.txt.sig" 2>/dev/null < "$AP/appr/approved.txt" >/dev/null && echo good)"; echo "== commits"; git -C "$AP/appr" log --format=%s 2>&1; git -C "$AP/appr" status --porcelain
      echo "== pushed"; git --git-dir="$AP/up/appr.git" log --format=%s 2>&1; echo "== state"; grep '^sign' "$AC/state.tsv" 2>/dev/null; } > "$AR/$1"; }
na=0; abad=""
aside_() { local name=$1 setup=$2; shift 2   # aside_ NAME SETUP ARGS... : one side of a case, its state printed
    rm -rf "$AP"; mkdir -p "$AP"; abase; $setup
    ( cd "${ACWD:-$AP}" && case ${AHOW:-} in
        setsid) KIT_RS=$RS setsid -w bash -c 'HOME=$0 AGENTKIT_CONFIG=$1 KIT_RS_LOG=$2 "$3" approve "${@:4}"' "$AH" "$AC" "$FALL" "$KIT" "$@" < /dev/null;;
        y|n) { sleep 2; echo "$AHOW"; } | KIT_RS=$RS script -qec "$(printf '%q ' env HOME="$AH" AGENTKIT_CONFIG="$AC" KIT_RS_LOG="$FALL" "$KIT" approve "$@")" /dev/null;;
        *) KIT_RS=$RS akit "$@";; esac > "$AP/o" 2> "$AP/e"; echo $? > "$AP/rc" )
    astate "$name-rs"; cat "$AR/$name-rs"; }
acase() { # acase NAME SETUP ARGS... (ACWD: the folder it runs in; AHOW: setsid, or y / n typed on a terminal (script))
    local name=$1 setup=$2; shift 2
    aside_ "$name" "$setup" "$@" > /dev/null
    # (the commits and the signature (this run's key): @Cn@, @SIG@)
    GSUB=("${GS0[@]}"); gold_commits "$AP"/appr "$AP"/up/*.git "$AP"/src*; GSUB+=(SIG "$(cksum 2>/dev/null < "$AP/appr/approved.txt.sig")")
    gold @ap aside_ "$name" "$setup" "$@" > "$AR/$name-gold"   # (bash's: gold, #357)
    na=$((na + 1))
    cmp -s "$AR/$name-gold" "$AR/$name-rs" || { abad="$abad $name"; echo "  $name:"; diff "$AR/$name-gold" "$AR/$name-rs" | head -n 30; }
}
none() { :; }
acase first none "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase same once "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase changed changed "$AP/appr" "$AP/srcA" --yes
acase unpushed unpushed "$AP/srcA" --yes
acase push once "$AP/appr" "$AP/srcA" "$AP/srcB" --yes --push
acase dup none "$AP/appr" "$AP/srcA" "$AP/srcA" --key "$K/key" --yes
acase dirty dirty "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase notclone none "$AP/appr" "$AP/nothere" --key "$K/key" --yes
acase nokey none "$AP/appr" "$AP/srcA" --yes
acase keyarg none "$AP/appr" "$AP/srcA" --key
acase keymissing none "$AP/appr" "$AP/srcA" --key "$AP/nokey" --yes
acase apprnotgit none "$AP/up" "$AP/srcA" --key "$K/key" --yes
acase usage none
acase usage1 none "$AP/appr"
acase badkey badkey "$AP/appr" "$AP/srcA" --key "$AP/badkey" --yes
acase hook hook "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase pushfail pushfail "$AP/appr" "$AP/srcA" --yes --push
acase s007 s007 "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase swrap swrap "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase sempty sempty "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase crlf2 crlf2 "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase empty empty "$AP/appr" "$AP/srcE" --key "$K/key" --yes
ACWD=$AP/srcA acase relative none "$AP/appr" . --key ../../skey/key --yes
ACWD=$AP/srcA acase relative2 none ../appr ../srcB/ --key "$K/key" --yes
acase s08 s08 "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase sx sx "$AP/appr" "$AP/srcA" --key "$K/key" --yes
acase crlf crlf "$AP/appr" "$AP/srcA" --key "$K/key" --yes
num() { cp -R "$AP/srcA" "$AP/2024"; }; acase num num "$AP/appr" "$AP/srcB" "$AP/2024" --key "$K/key" --yes
CDPATH=$AP acase cdpath none "$AP/appr" "$AP/srcA" --key "$K/key" --yes
rof() { printf 'serial: 3\nsrcB 2222\n' > "$AP/appr/approved.txt"; git -C "$AP/appr" add -A; git -C "$AP/appr" commit -qm old; chmod 444 "$AP/appr/approved.txt"; }
[ "$(id -u)" = 0 ] || acase readonly rof "$AP/appr" "$AP/srcA" --key "$K/key" --yes
if command -v setsid >/dev/null 2>&1; then AHOW=setsid acase notty none "$AP/appr" "$AP/srcA" --key "$K/key"; else echo "skip: no setsid (kit approve with no terminal)"; fi
if script --version 2>&1 | grep -q util-linux; then AHOW=y acase tty-yes none "$AP/appr" "$AP/srcA" --key "$K/key"; AHOW=n acase tty-no none "$AP/appr" "$AP/srcA" --key "$K/key"
else echo "skip: no util-linux script (kit approve answered on a terminal)"; fi
check "kit approve: kit-rs the same as bash in all $na cases (words, exit code, approved.txt and its signature, the commits, what was pushed, state.tsv)" '[ -z "$abad" ]'
ar() { cat "$AR/$1-rs"; }
check "kit approve by kit-rs: signed (the signature checks out), committed, the key and approvals repo kept; the next one: what changed, serial 2" '
    ar first | grep -q "^== sig .* good$" && ar first | grep -q "^srcA " && ar first | grep -qxF "serial: 1" && ar first | grep -qxF "$(printf "sign\tkey\t%s" "$K/key")" &&
    ar relative | grep -qxF "$(printf "sign\tkey\t%s" "$K/key")" && ar changed | grep -qxF "serial: 2" && ar changed | grep -q "four" && ar push | grep -qF "推上去了"'
check "kit approve by kit-rs: stops (exit 1, nothing signed) on uncommitted changes, no clone, no key, a key that is not one, a commit refused, no terminal or not yes" '
    for c in dirty notclone nokey keyarg keymissing apprnotgit usage usage1 badkey hook pushfail $(command -v setsid >/dev/null && echo notty); do ar $c | grep -q "^== rc 1" || { echo "  $c"; exit 1; }; done &&
    { [ "$(id -u)" = 0 ] || { ar readonly | grep -q "^== rc 1" && ar readonly | grep -qF "kit: 沒辦法寫 $AP/appr/approved.txt，沒有簽章也沒有 commit" && ar readonly | grep -qx "== sig  " && ar readonly | grep -qxF "serial: 3"; }; } &&
    ar dirty | grep -qF "有還沒 commit 的改動" && ar badkey | grep -qF "kit: 簽章失敗" && ar hook | grep -qF "kit: commit 失敗" && ar pushfail | grep -qF "但推不上去" && ar unpushed | grep -qF "還沒 push 到任何遠端"'
check "kit approve: kit-rs did it all itself (CDPATH changes nothing); a serial it cannot read (08, x7, a CR after it), a clone named like a number: said, exit 1, approved.txt as it was, nothing signed" '! grep -q "^approve-odd" "$FALL" &&
    ar cdpath | grep -q "^== sig .* good$" && ar s08 | grep -qF "的 serial 看不懂：08；沒有簽" && ar s08 | grep -qxF "serial: 08" && ar sx | grep -qF "的 serial 看不懂：x7；沒有簽" && ar sx | grep -qxF "serial: x7" &&
    ar num | grep -qF "kit: 資料夾名字 2024 有反斜線或像數字" && for c in s08 sx crlf num; do ar $c | grep -q "^== rc 1" && ar $c | grep -qx "== sig  " || { echo "  $c"; exit 1; }; done'

# ---------- kit export-self in kit-rs (#291, rs/src/export_self.rs): cmd_export_self ----------
# A fake kit repo (unix/kit and windows/kit.ps1 in it), each case set up twice; export-self run by bash and by kit-rs (a kit-rs
# that says it is the commit unix/kit expects); its words, exit code and the folder written (each file, its mode) compared.
EP="$T/ex"; ER="$T/exres"; mkdir -p "$ER"; EH="$EP/home"; FK="$EP/fk"
EW="$T/exwrap"; printf '#!/bin/sh\n[ "$*" = --commit ] && { printf "%%s\\n" "$EXPECT_C"; exit 0; }\nexec "%s" "$@"\n' "$RS" > "$EW"; chmod 755 "$EW"
ebase() { mkdir -p "$EH/.config/agentkit" "$FK/unix" "$FK/windows" "$FK/.github/workflows" "$FK/tests" "$FK/docs"
    printf '# mine\nTopSecretName\n' > "$EH/.config/agentkit/private-words.txt"
    cp "$HERE/../unix/kit" "$HERE/../unix/json.awk" "$HERE/../unix/yaml.awk" "$HERE/../unix/mcp.awk" "$FK/unix/"; cp "$HERE/../windows/kit.ps1" "$FK/windows/"
    echo 0.3.0 > "$FK/VERSION"; echo "# kit" > "$FK/README.md"; echo notes > "$FK/CHANGELOG.md"; echo MIT > "$FK/LICENSE"; echo "on: push" > "$FK/.github/workflows/ci.yml"
    echo "echo test" > "$FK/tests/t.sh"; chmod 755 "$FK/tests/t.sh"; echo "* text=auto" > "$FK/.gitattributes"; echo guide > "$FK/docs/guide.md"; echo repoword > "$FK/private-words.txt"
    gi "$FK"; git -C "$FK" -c core.safecrlf=false add -A; git -C "$FK" commit -qm x; echo "not tracked" > "$FK/untracked.md"; }
fkc() { git -C "$FK" -c core.safecrlf=false add -A; git -C "$FK" commit -qm y; }
gh='github''.com'
e_ghword() { echo "see https://$gh/x" >> "$FK/docs/guide.md"; echo "a:b" > "$FK/docs/c:d.md"; echo "noreply"".GITHUB" >> "$FK/docs/c:d.md"; fkc; }
e_ghname() { echo x > "$FK/docs/My-GitHub""UserContent-notes.md"; fkc; }
e_private() { echo "by TopSecretName" > "$FK/tests/t.sh"; echo x > "$FK/docs/my-repoword.md"; printf 'a\0b' > "$FK/docs/logo.png"; echo x > "$FK/docs/tool.EXE"; fkc; }
e_srcword() { mkdir -p "$EP/src1"; printf 'name: s\n' > "$EP/src1/kit.yaml"; echo SourceWord > "$EP/src1/private-words.txt"; printf 'sources:\n  - %s\nadded: []\nremoved: []\n' "$EP/src1" > "$EH/.config/agentkit/machine.yaml"; echo "a sourceword here" >> "$FK/README.md"; fkc; }
e_link() { ln -s README.md "$FK/docs/link.md"; fkc; git -C "$FK" update-index --add --cacheinfo "160000,$(git -C "$FK" rev-parse HEAD),sub"; git -C "$FK" commit -qm sub; }
e_gone() { rm "$FK/docs/guide.md"; echo changed >> "$FK/README.md"; }
e_notempty() { mkdir -p "$EP/out"; echo x > "$EP/out/f"; }
e_file() { echo x > "$EP/out"; }
e_link2() { mkdir -p "$EP/empty"; ln -s "$EP/empty" "$EP/out"; }
e_emptydir() { mkdir -p "$EP/out"; }
e_nogit() { e_inst; rm -rf "$FK/.git"; }
e_norepo() { rm -f "$FK/windows/kit.ps1"; fkc; }
e_inst() { mkdir -p "$EP/inst"; cp "$HERE/../unix/kit" "$HERE/../unix/json.awk" "$HERE/../unix/yaml.awk" "$HERE/../unix/mcp.awk" "$EP/inst/"; echo "$FK" > "$EP/inst/.repo"; echo 0123abc > "$EP/inst/.rev"; KX="$EP/inst/kit"; }
estate() { { echo "== rc $(cat "$EP/rc")"; echo "== stdout"; cat "$EP/o"; echo "== stderr"; cat "$EP/e"; echo "== out"
      [ ! -e "$EP/out" ] || ( cd "$EP/out" 2>/dev/null && find . | LC_ALL=C sort | while IFS= read -r f; do printf '%s %s %s\n' "$f" "$(ls -ld "$f" | cut -c1-10)" "$( [ -f "$f" ] && cksum < "$f")"; done ); } > "$ER/$1"; }
ne=0; ebad=""
eside_() { local name=$1 setup=$2 ec; shift 2   # eside_ NAME SETUP ARGS... : one side of a case, its state printed
    rm -rf "$EP"; mkdir -p "$EP"; KX="$FK/unix/kit"; ebase; $setup
    ec=$(cat "$(dirname "$KX")/.rev" 2>/dev/null || git -C "$(dirname "$KX")" rev-parse HEAD 2>/dev/null)
    ( cd "$EP" && HOME=$EH KIT_RS=$EW EXPECT_C=$ec KIT_RS_LOG=$FALL "$KX" export-self "$@" > "$EP/o" 2> "$EP/e"; echo $? > "$EP/rc" )
    estate "$name-rs"; cat "$ER/$name-rs"; }
ecase() { # ecase NAME SETUP ARGS... (export-self ARGS; the folder: $EP/out)
    local name=$1 setup=$2; shift 2
    eside_ "$name" "$setup" "$@" > /dev/null
    # (the fake kit repo's commits and the kit.ps1 copied into it: windows/kit.ps1 as it is now, @Cn@, @PS1@)
    GSUB=("${GS0[@]}"); gold_commits "$FK"; GSUB+=(PS1 "$(cksum < "$HERE/../windows/kit.ps1")")
    gold @ex eside_ "$name" "$setup" "$@" > "$ER/$name-gold"   # (bash's: gold, #357)
    ne=$((ne + 1))
    cmp -s "$ER/$name-gold" "$ER/$name-rs" || { ebad="$ebad $name"; echo "  $name:"; diff "$ER/$name-gold" "$ER/$name-rs" | head -n 30; }
}
ecase ok none "$EP/out" --version 0.4.0+gitea.12
ecase noversion none out
ecase gone e_gone "$EP/out"
ecase emptydir e_emptydir "$EP/out/"
ecase ghword e_ghword "$EP/out"
ecase ghname e_ghname "$EP/out"
ecase private e_private "$EP/out"
ecase srcword e_srcword "$EP/out"
ecase link e_link "$EP/out"
ecase notempty e_notempty "$EP/out"
ecase file e_file "$EP/out"
ecase link2 e_link2 "$EP/out"
ecase nogit e_nogit "$EP/out"
ecase norepo e_norepo "$EP/out"
ecase inst e_inst "$EP/out"
ecase usage none
ecase usage2 none "$EP/out" "$EP/more"
ecase usage3 none --frob
ecase usage4 none "$EP/out" --version
ecase badver none "$EP/out" --version "a b"
ecase odd-ver none "$EP/out" --version "版"
CDPATH=$EP ecase odd-cdpath none out
e_emptysrc() { printf 'sources:\n  - ""\n' > "$EH/.config/agentkit/machine.yaml"; }
ecase odd-emptysrc e_emptysrc "$EP/out"
# kit-rs alone on that (its private words cannot be worked out): stopped, no folder made, no copy left that was never scanned
rm -rf "$EP"; mkdir -p "$EP"; ebase; e_emptysrc
( cd "$EP" && HOME=$EH KIT_RS_LOG=$FALL KIT_RS_SH="$FK/unix/kit" KIT_RS_LIB="$FK/unix" "$RS" export-self "$EP/out" > /dev/null 2>&1; echo $? > "$EP/rc" )
check "kit export-self by kit-rs: private words it cannot work out: stopped before the folder is made (none left)" '[ "$(cat "$EP/rc")" = 1 ] && [ ! -e "$EP/out" ]'
check "kit export-self: kit-rs the same as bash in all $ne cases (words, exit code, the folder: each file and its mode)" '[ -z "$ebad" ]'
xr() { cat "$ER/$1-rs"; }
check "kit export-self by kit-rs: exported (VERSION, INSTALL.md, the modes), refused on GitHub, private words, links, submodules, binaries (the folder taken away)" '
    xr ok | grep -qF "kit：已匯出 " && xr ok | grep -q "^./tests/t.sh -rwxr-xr-x" && xr ok | grep -q "^./INSTALL.md " && ! xr ok | grep -q "LICENSE\|CHANGELOG\|private-words\|github" &&
    xr ghword | grep -qF "docs/guide.md:2: 有 GitHub 的字" && xr ghword | grep -qxF "kit export-self: docs/c:d.md: 有 GitHub 的字" && xr ghname | grep -qF "docs/<不公開>: 檔名有 GitHub 的字" &&
    xr private | grep -qF "tests/t.sh:1: 有不該公開的字" && xr private | grep -qF "docs/logo.png: 只能放文字檔" && xr private | grep -qF "docs/tool.EXE: 不能放執行檔或壓縮檔" && ! xr private | grep -qi "topsecret\|repoword" &&
    xr srcword | grep -qF "README.md:2: 有不該公開的字" && xr link | grep -qF "docs/link.md: 不能放捷徑（symlink）" && xr link | grep -qF "sub: 不能用 git submodule" &&
    for c in ghword ghname private srcword link; do xr $c | grep -q "^== rc 1" && [ "$(xr $c | sed -n "/^== out/,\$p" | wc -l)" = 1 ] || exit 1; done'
check "kit export-self: kit-rs did it all itself (CDPATH changes nothing); a version past ASCII, private words it cannot work out: said, exit 1, no folder" '! grep -q "^export-odd" "$FALL" && xr odd-cdpath | grep -qF "kit：已匯出 " &&
    xr odd-ver | grep -q "^== rc 1" && xr odd-ver | grep -qF "kit: 版本只能用英文、數字和 . + - _：版" && xr odd-emptysrc | grep -q "^== rc 1" && xr odd-emptysrc | grep -qF "私人字眼讀不完整"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$FALL" >> "$KIT_RS_LOG"
finish
