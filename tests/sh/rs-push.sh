#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit push's sending in kit-rs (#291, rs/src/push_send.rs): the very bytes bash's cmd_push gives ----------
# Each case is set up from nothing twice in the same folders (fixed commit dates: the same commits), once for bash
# (KIT_RS=off), once for kit-rs; then its stdout, stderr and exit code, its progress file (times and pid taken out), the
# refs and status of the work repo and of its remotes, the lock, the temp folders, and what the fake curl was asked (its
# arguments, the header's and the body's bytes) are compared. kit-rs built here (or $KIT_RS); no cargo: skipped.
# Bash's side is kept in tests/gold/rs-push/ (lib.sh's gold, #357), not run: KIT_GOLD=update makes it again (unix/kit changed
# since: a NOTE); the day in a branch's name kept as @DAY@.
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS

P="$T/pc"; R="$T/pres"; FALL="$T/push.fall"; : > "$FALL"; mkdir -p "$R"
export GIT_AUTHOR_DATE='1700000000 +0000' GIT_COMMITTER_DATE='1700000000 +0000'
DAY=$(date +%Y%m%d); GSUB+=(DAY "$DAY")
# a fake curl: what it is asked, a line each (the temp folder's name taken out), the files it reads (-H @, --data-binary @)
mkdir -p "$T/pbin"; cat > "$T/pbin/curl" <<'SH'
#!/bin/sh
for a; do printf 'arg %s\n' "$a"; done | sed -E 's#/kit-push\.[^/]*/#/TMP/#' >> "$FAKE_LOG"
o=""; prev=""
for a; do
    case $prev in
        -o) o=$a;;
        -H|--data-binary) case $a in @*) f=${a#@}; printf '== %s (%s)\n' "${f##*/}" "$(ls -l "$f" | cut -c1-10)" >> "$FAKE_LOG"; cat "$f" >> "$FAKE_LOG"; echo >> "$FAKE_LOG"
                              printf '== the folder (%s)\n' "$(ls -ld "${f%/*}" | cut -c1-10)" >> "$FAKE_LOG";; esac;;
    esac; prev=$a
done
# FAKE_KILL: Ctrl-C while curl runs (the kit above it gets INT: bash, or kit-rs and the bash that waits for it)
if [ -n "${FAKE_KILL:-}" ]; then p=$PPID; while [ -n "$p" ] && [ "$p" -gt 1 ]; do
    case $(ps -o args= -p "$p") in *kit-rs*|*unix/kit*) kill -INT "$p";; *) break;; esac; p=$(ps -o ppid= -p "$p" | tr -d ' '); done; fi   # (up to the first one not kit's: the test's own shell; a shell further up with kit-rs in its words is not ours to stop)
[ -z "$o" ] || [ "${FAKE_CODE:-201}" = 000 ] || printf '%s' "${FAKE_BODY:-{\"number\": 1, \"html_url\": \"http://gitea.example/acme/team/pulls/1\"}}" > "$o"
printf '%s' "${FAKE_CODE:-201}"
SH
chmod +x "$T/pbin/curl"

# the work repo W (kit.yaml KY), its origin O (a bare repo, acme/team), the config folder C
base() {
    W="$P/work"; O="$P/remote/acme/team.git"; C="$P/conf"
    mkdir -p "$P/remote/acme" "$C" "$P/tmp"; printf '# mine\nTopSecretName\n' > "$C/private-words.txt"
    git -c init.defaultBranch=main init -q --bare "$O"; git -c init.defaultBranch=main init -q "$W"
    printf '%b' "${KY:-name: team\nallowed_hosts: [gitea.example]\nauthor_domains: [corp.example]\n}" > "$W/kit.yaml"
    mkdir -p "$W/rules"; echo "Be kind." > "$W/rules/base.md"
    git -C "$W" config user.name tester; git -C "$W" config user.email me@corp.example
    git -C "$W" add -A; git -C "$W" commit -qm init; git -C "$W" remote add origin "$O"
    git -C "$W" push -q origin main 2>/dev/null; git -C "$W" fetch -q origin; git -C "$W" remote set-head origin main
}
skill() { mkdir -p "$W/skills/$1"; printf -- '---\nname: %s\ndescription: p\n---\nok\n' "$1" > "$W/skills/$1/SKILL.md"; }
# state SIDE : what the run left, into $R/SIDE
state() {
    { echo "== rc $(cat "$P/rc")"; echo "== stdout"; cat "$P/o"; echo "== stderr"; cat "$P/e"
      echo "== progress"; for f in "$C"/push/*.json; do [ -f "$f" ] || continue; echo "${f##*/}"; sed -E 's/"(started|beat)": [0-9]+/"\1": T/g; s/"pid": [0-9]+/"pid": P/' "$f"; done
      echo "== lock $([ -e "$C/sync.lock" ] && echo there)"; echo "== tmp $(ls "$P/tmp" | tr '\n' ' ')"
      for g in "$W" "$O" ${EXTRA_REPOS:-}; do echo "== $g"; git -C "$g" for-each-ref --format='%(refname) %(objectname)' 2>&1
          [ "$g" != "$W" ] || { git -C "$W" symbolic-ref -q HEAD; git -C "$W" status --porcelain; }; done
      echo "== curl"; cat "$P/curl.log" 2>/dev/null
    } > "$R/$1"
}
side_() { local side=$1 name=$2 setup=$3; shift 3   # side_ KIT_RS NAME SETUP ARGS... : one side of a case, its state printed
    rm -rf "$P"; mkdir -p "$P"; unset W O C; base; $setup
    ( cd "${CD:-$W}" && PATH="$T/pbin:$PATH" AGENTKIT_CONFIG=$C TMPDIR=$P/tmp FAKE_LOG=$P/curl.log KIT_RS=$side KIT_RS_LOG=$FALL "$KIT" push "$@" > "$P/o" 2> "$P/e"; echo $? > "$P/rc" )
    state "$name-$([ "$side" = off ] && echo bash || echo rs)"; cat "$R/$name-$([ "$side" = off ] && echo bash || echo rs)"; }
# case NAME SETUP ARGS... : SETUP run in a fresh P, then kit push ARGS in W (CD: elsewhere), by bash and by kit-rs, compared
n_case=0; bad=""
case_() {
    local name=$1 setup=$2 side; shift 2
    gold @case side_ off "$name" "$setup" "$@" > "$R/$name-bash"; side_ "$RS" "$name" "$setup" "$@" > /dev/null   # (bash's: gold, #357)
    n_case=$((n_case + 1))
    cmp -s "$R/$name-bash" "$R/$name-rs" || { bad="$bad $name"; echo "  $name (kit push $*):"; diff "$R/$name-bash" "$R/$name-rs" | head -n 30; }
}
none() { :; }
other() { echo "not an item" > "$W/notes.txt"; }
dry() { skill pfoo; other; mkdir -p "$W/skills/pfoo/__pycache__"; printf '\0\1' > "$W/skills/pfoo/__pycache__/x.pyc"; }
secret() { skill pfoo; echo "TopSecretName here" >> "$W/skills/pfoo/SKILL.md"; }
author() { skill pfoo; git -C "$W" config user.email me@home.example; }
host() { skill pfoo; git -C "$W" remote set-url origin https://public-git.example/acme/team.git; }
send() { echo "Be kinder." > "$W/rules/base.md"; echo x > "$W/rules/pnew.md"; skill pfoo; echo z > "$W/skills/pfoo/notes.md"
    echo "local only" > "$W/notes.txt"; git -C "$W" add notes.txt; git -C "$W" commit -qm "local only"; }
taken() { send; git -C "$W" branch -q "kit/base-pnew-pfoo-$DAY"; git -C "$W" push -q origin "main:refs/heads/kit/base-pnew-pfoo-$DAY-2" 2>/dev/null; }
tokfile() { send; echo "file-tok-456" > "$C/gitea-token"; chmod 644 "$C/gitea-token"; }
tokfile6() { tokfile; chmod 600 "$C/gitea-token"; }
insteadof() { send; git -C "$W" remote set-url origin https://gitea.example/acme/team.git; git -C "$W" config "url.$P/remote/.insteadOf" https://gitea.example/; }
notown() { insteadof; printf 'name: team\n' > "$W/kit.yaml"; git -C "$W" commit -qam "no hosts"
    mkdir -p "$P/src2"; printf 'name: s2\nallowed_hosts: [GITEA.example]\n' > "$P/src2/kit.yaml"; printf 'sources:\n  - %s\n' "$P/src2" > "$C/machine.yaml"; }
nohead() { send; git -C "$W" remote set-head origin -d; }
commitfail() { send; printf '#!/bin/sh\necho "hook: no thanks" >&2\nexit 1\n' > "$W/.git/hooks/commit-msg"; chmod +x "$W/.git/hooks/commit-msg"; }
pushfail() { send; printf '#!/bin/sh\necho "denied by https://u:secret@gitea.example/x" >&2\necho two >&2\necho three >&2\necho four >&2\nexit 1\n' > "$O/hooks/pre-receive"; chmod +x "$O/hooks/pre-receive"; }
noorigin() { skill pfoo; git -C "$W" remote remove origin; }
badmode() { skill pfoo; printf 'name: team\npush: maybe\n' > "$W/kit.yaml"; git -C "$W" commit -qam mode; }
locked() { skill pfoo; mkdir -p "$C/sync.lock"; }
kityaml() { printf 'name: team\nallowed_hosts: [gitea.example]\nauthor_domains: [corp.example]\ncollect_sources:\n  - https://gitea.example/x\n' > "$W/kit.yaml"; echo y > "$W/rules/base.md"; }
badyaml() { skill pfoo; printf 'name: team\nnope\n' >> "$W/kit.yaml"; }
odd() { skill pfoo; printf 'x\n' > "$W/rules/a$(printf '\t')b.md"; }
direct() { R2="$P/two.git"; git -c init.defaultBranch=main init -q --bare "$R2"
    printf 'name: mine\npush: direct\nallowed_hosts: [gitea.example]\n' > "$W/kit.yaml"; git -C "$W" commit -qam direct
    git -C "$W" remote add two "$R2"; git -C "$W" push -q origin main 2>/dev/null; git -C "$W" push -q two main 2>/dev/null
    git -C "$W" fetch -q origin; git -C "$W" fetch -q two; echo "Mine." > "$W/rules/base.md"; other; EXTRA_REPOS=$R2; }
behind() { direct; git -C "$W" commit -q --allow-empty -m unpushed; }
ahead() { direct; git clone -q "$O" "$P/other" 2>/dev/null; git -C "$P/other" -c user.name=t -c user.email=t@t commit -q --allow-empty -m theirs; git -C "$P/other" push -q origin HEAD:main 2>/dev/null; }
nobranch() { direct; git -c init.defaultBranch=main init -q --bare "$P/three.git"; git -C "$W" remote add three "$P/three.git"; }
dfail() { direct; printf '#!/bin/sh\necho no >&2\nexit 1\n' > "$R2/hooks/pre-receive"; chmod +x "$R2/hooks/pre-receive"; }
evil() { direct; git -C "$W" config "url.https://evil.example/.pushInsteadOf" "$P/"; }
detached() { direct; git -C "$W" checkout -q --detach; }
stale() { skill pfoo; for d in kit-push.old kit-push.new other.old; do mkdir -p "$P/tmp/$d"; echo "Authorization: token x" > "$P/tmp/$d/h"; done
    touch -t 202001010000 "$P/tmp/kit-push.old" "$P/tmp/other.old"; }
named() { skill pfoo; printf 'sources:\n  - %s\n' "$W" > "$C/machine.yaml"; }

case_ none none
case_ none-json none --json
case_ other-json other --dry-run --json
case_ dry dry --dry-run
case_ dry-json dry --dry-run --json
QUIET=1 case_ dry-quiet dry --dry-run
case_ secret secret
case_ secret-json secret --dry-run --json
case_ author author
case_ author-json author --dry-run --json
case_ host host --dry-run
case_ host-json host --json
case_ send send
KIT_GITEA_API=http://gitea.example/api/v1/ case_ send-api send
KIT_GITEA_API=http://gitea.example/api/v1 KIT_GITEA_TOKEN=fake-tok-123 case_ send-token send
KIT_GITEA_API=http://gitea.example/api/v1 KIT_GITEA_TOKEN=fake-tok-123 case_ send-token-json send --json
KIT_GITEA_API=http://gitea.example/api/v1 KIT_GITEA_TOKEN=fake-tok-123 FAKE_CODE=500 FAKE_BODY='{"message": "no"}' case_ send-500 send
KIT_GITEA_API=http://gitea.example/api/v1 KIT_GITEA_TOKEN=fake-tok-123 FAKE_CODE=000 case_ send-none send --json
KIT_GITEA_API=http://gitea.example/api/v1 KIT_GITEA_TOKEN=fake-tok-123 FAKE_BODY='{"html_url": {"a": 1}}' case_ send-obj send
KIT_GITEA_API=https://elsewhere.example/api/v1 KIT_GITEA_TOKEN=fake-tok-123 case_ api-host send
KIT_GITEA_API=https://gitea.example/api/v1 KIT_GITEA_TOKEN=fake-tok-123 case_ send-https send
case_ stale stale --dry-run
case_ taken taken
case_ tokfile tokfile
case_ tokfile6 tokfile6 --json
KIT_GITEA_TOKEN=fake-tok-123 case_ insteadof insteadof
KIT_GITEA_TOKEN=fake-tok-123 case_ notown notown
case_ nohead nohead --dry-run
case_ commitfail commitfail
case_ commitfail-json commitfail --json
case_ pushfail pushfail
KIT_GITEA_API=http://gitea.example/api/v1 KIT_GITEA_TOKEN=fake-tok-123 FAKE_KILL=1 case_ killed send
case_ noorigin noorigin
case_ badmode badmode --json
KIT_LOCK_WAIT=0 case_ locked locked
KIT_LOCK_WAIT=0 case_ locked-json locked --dry-run --json
case_ kityaml kityaml --dry-run --json
case_ badyaml badyaml --dry-run
case_ odd odd --dry-run
case_ direct direct
case_ direct-dry direct --dry-run --json
case_ behind behind
case_ ahead ahead
case_ nobranch nobranch --json
case_ dfail dfail
case_ evil evil --dry-run
case_ detached detached
CD=$T case_ named named --to work --dry-run
CD=$T case_ to-dir dry --to "$T/pc/work" --dry-run --json
CD=$T case_ to-none none --to nowhere --json
CD=$T case_ to-notgit none --to "$T/pc/remote"
CD=$T case_ not-init none --dry-run --json
for a in "--to" "--bogus" "--force" "--status --dry-run" "--auto --to x --json" "--to --json"; do case_ "usage-$a" none $a; done
check "kit push: kit-rs the same bytes as bash in all $n_case cases (said, written, sent, the PR asked for)" '[ -z "$bad" ]'
check "kit push: the token never said or kept, curl reads it from a file only it can (600 in a 700 folder), gone after" '! sed -n "/^== stdout/,/^== curl/p" "$R/send-token-rs" | grep -q fake-tok && grep -q "^== h (-rw-------)" "$R/send-token-rs" && grep -q "^== the folder (drwx------)" "$R/send-token-rs" && grep -qx "== tmp " "$R/send-token-rs"'
check "kit push: interrupted while curl ran: 被中斷了, exit 130, temp folder and lock gone (kit-rs)" 'grep -q "^== rc 130" "$R/killed-rs" && grep -q "被中斷了" "$R/killed-rs" && grep -qx "== tmp " "$R/killed-rs" && grep -qx "== lock " "$R/killed-rs"'
check "kit push: sent by kit-rs (branch on origin, PR asked for)" 'grep -q "refs/heads/kit/base-pnew-pfoo-$DAY " "$R/send-token-rs" && grep -q "已開 PR：http://gitea.example/acme/team/pulls/1" "$R/send-token-rs"'
check "kit push: a token sent over http:// said (KIT_GITEA_API), not over https://" 'grep -q "Gitea token 會用明文送出" "$R/send-token-rs" && ! grep -q "明文" "$R/send-https-rs" && grep -q "已開 PR" "$R/send-https-rs"'
check "kit push: a killed push's temp folder (kit-push.*, over a minute old) cleared first; a new one and other names kept" 'grep -qx "== tmp kit-push.new other.old " "$R/stale-rs" && grep -qx "== tmp kit-push.new other.old " "$R/stale-bash"'
check "kit push: a name kit-rs gives back (push-odd), bash does it" 'grep -q "^push-odd	push --dry-run" "$FALL"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$FALL" >> "$KIT_RS_LOG"
finish
