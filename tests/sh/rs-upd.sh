#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit diff and kit update in kit-rs (#291, rs/src/diff_up.rs): cmd_diff_update ----------
# Each case is set up from nothing twice in the same folders (a source, a folder of the author's own copies, items brought
# in with bash's kit new --from), then kit diff or kit update run once by bash (KIT_RS=off) and once by kit-rs (unix/kit
# hands it over at its top); its exit code, stdout, stderr (the temp folder's name and diff's times taken out), the source
# (each file's mode and cksum), state.tsv, what is left in TMPDIR and outside compared. Every way it stops (usage, a name
# with / or .., --to, not set up, no such item, two kinds, --from a URL, missing, not a skill folder, not the kind's file,
# changed since or never brought in), what it takes (.md, scripts/ when SKILL.md names it, not LICENSE, README, links,
# .git, .DS_Store, Python's caches), the same, rule, mcp, agent, a link to the item, an old state line under a link,
# --force, QUIET, and what bash read its own way (what kit-rs says there).
# Bash's side is kept in tests/gold/rs-upd/ (lib.sh's gold, #357), not run: KIT_GOLD=update makes it again (unix/kit changed
# since: red).
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS KIT_RS_CHECK QUIET CDPATH
umask 022   # (the modes are in the gold)

P="$T/upd"; R="$T/updres"; FALL="$T/upd.fall"; : > "$FALL"; mkdir -p "$R"
H="$P/home"; C="$H/.config/agentkit"; S="$P/src"; L="$P/lib"; CODES="$T/upd.codes"
# kit-rs, its exit code of each kit diff and update kept (3: it gave it to bash)
WR="$T/updrs"; printf '#!/bin/sh\n"%s" "$@"; c=$?\ncase $1 in diff|update) echo "$c" >> "%s";; esac\nexit $c\n' "$RS" "$CODES" > "$WR"; chmod 755 "$WR"
kb() { ( cd "$S" && HOME=$H AGENTKIT_CONFIG=$C TMPDIR=$P/tmp KIT_RS=$RS "$KIT" "$@" >/dev/null 2>&1 ); }   # kit (kit-rs's new), for a setup
sk() { mkdir -p "$1"; printf -- '---\nname: %s\ndescription: d\n---\n%s\n' "$2" "${3:-Run scripts/x.sh}" > "$1/SKILL.md"; }

base() { mkdir -p "$H" "$S" "$L" "$P/tmp" "$P/victim"
    printf 'name: src\n' > "$S/kit.yaml"; echo keep > "$P/victim/keep"; sk "$P/victim" victim
    mkdir -p "$C"; printf '# written by kit - use kit add / kit rm instead of editing\nsources:\n  - %s\nadded: []\nremoved: []\n' "$S" > "$C/machine.yaml"
    # the author's copies: a skill (scripts, LICENSE, README, CHANGELOG, a binary, a link, .git, .DS_Store, Python's caches, a
    # folder of .md, a file that is not .md), a rule, an MCP, an agent
    local f="$L/skills/foo"; sk "$f" foo; mkdir -p "$f/scripts/__pycache__" "$f/.git" "$f/sub/.git" "$f/docs"
    echo 'echo hi' > "$f/scripts/x.sh"; chmod 755 "$f/scripts/x.sh"; echo c > "$f/scripts/__pycache__/x.pyc"; echo c > "$f/y.pyo"
    echo MIT > "$f/LICENSE"; echo r > "$f/README.md"; echo c > "$f/CHANGELOG.md"; printf '\0\1' > "$f/logo.png"; ln -s SKILL.md "$f/link.md"
    echo x > "$f/.git/config"; echo x > "$f/sub/.git/HEAD"; echo d > "$f/.DS_Store"; echo d > "$f/docs/a.md"; echo n > "$f/notes.txt"
    mkdir -p "$L/rules" "$L/mcp" "$L/agents"; echo '# r' > "$L/rules/r.md"; echo 'command: uvx' > "$L/mcp/m.yaml"
    printf -- '---\nname: a\ndescription: a\n---\nhi\n' > "$L/agents/a.md"; echo t > "$L/notes.txt"; ln -s r.md "$L/rules/lr.md"
    kb new skill foo --from "$L/skills/foo"; kb new rule r --from "$L/rules/r.md"; kb new mcp m --from "$L/mcp"; kb new agent a --from "$L/agents"
}
nz() { sed -E 's#kit-diff\.[A-Za-z0-9]+#kit-diff.X#g; s#^((---|\+\+\+) [^	]*)	.*#\1#'; }   # (the temp folder's name; diff's times)
tree() { [ -d "$1" ] || return 0; ( cd "$1" && find . -print | LC_ALL=C sort | while IFS= read -r f; do
    if [ -f "$f" ] && [ ! -L "$f" ]; then echo "$f $(ls -ld "$f" | cut -c1-10) $(cksum < "$f")"; else echo "$f $(ls -ld "$f" | cut -c1-10)"; fi; done ); }
state() {
    { echo "== rc $(cat "$P/rc")"; echo "== stdout"; nz < "$P/o"; echo "== stderr"; nz < "$P/e"
      echo "== src"; tree "$S"; echo "== state"; cat "$C/state.tsv" 2>/dev/null; echo "== tmp"; ls -A "$P/tmp"
      echo "== outside"; tree "$P/victim"; ls -A "$P"; [ ! -f "$P/real-r.md" ] || cksum < "$P/real-r.md"
    } > "$R/$1"
}
n_case=0; bad=""; did=""
side_() { local side=$1 name=$2 setup=$3 f; shift 3   # side_ KIT_RS NAME SETUP ARGS... : one side of a case, its state printed
    f=$name-$([ "$side" = off ] && echo bash || echo rs)
    chmod -R u+rwx "$P" 2>/dev/null; rm -rf "$P"; mkdir -p "$P"; CWD=""; ENV=""; base; $setup; : > "$CODES"
    ( cd "${CWD:-$S}" && env $ENV HOME=$H AGENTKIT_CONFIG=$C TMPDIR=$P/tmp KIT_RS=$WR KIT_RS_LOG=$FALL "$KIT" "$@" > "$P/o" 2> "$P/e"; echo $? > "$P/rc" )
    chmod -R u+rwx "$P" 2>/dev/null; state "$f"; cat "$R/$f"; }
case_() { # case_ NAME SETUP ARGS... (CWD: where it runs, set by SETUP; ENV: more environment)
    local name=$1 setup=$2 c; shift 2
    gold @case side_ off "$name" "$setup" "$@" > "$R/$name-bash"; side_ "$WR" "$name" "$setup" "$@" > /dev/null   # (what bash did: gold, #357; its bash went: KIT_GOLD=update makes it again by kit-rs)
    c=$(cat "$CODES")
    case $c in ''|*3*) did="$did $name($c)";; esac
    n_case=$((n_case + 1))
    cmp -s "$R/$name-bash" "$R/$name-rs" || { bad="$bad $name"; echo "  $name:"; diff "$R/$name-bash" "$R/$name-rs" | head -n 30; }
}
none() { :; }
# what it is told
case_ usage none update
case_ usage_diff none diff foo
case_ from_noval none update foo --from
case_ to_noval none update foo --from "$L" --to
case_ config_noval none diff foo --from "$L" --config
case_ extra none update foo bar --from "$L"
case_ badname none diff Foo --from "$L/skills/foo"
# a name with / or ..: refused (bash and kit-rs), nothing outside removed or written
case_ dotdot none update skill ../../victim --from "$L/skills/foo" --force
case_ dotdot_diff none diff skill ../../victim --from "$L/skills/foo"
case_ noto none diff foo --from "$L/skills/foo" --to nowhere
out() { CWD=$P; }; case_ to_name out diff foo --from "$L/skills/foo" --to src
case_ to_dir out diff foo --from "$L/skills/foo" --to "$S"
case_ first_source out diff foo --from "$L/skills/foo"
notinit() { CWD=$P; rm -f "$C/machine.yaml"; }; case_ notinit notinit diff foo --from "$L/skills/foo"
case_ nokind none diff nothere --from "$L"
two() { mkdir -p "$S/rules"; echo x > "$S/rules/foo.md"; }; case_ twokinds two update foo --from "$L/skills/foo"
case_ nosuch none update rule nope --from "$L/rules"
case_ url none diff foo --from https://git.example/x/y
case_ scp none diff foo --from git@git.example:x/y.git
case_ from_missing none diff foo --from "$P/none"
case_ skill_notdir none diff skill foo --from "$L/rules/r.md"
case_ rule_nofile none diff rule r --from "$L"
case_ rule_ext none diff rule r --from "$L/notes.txt"
case_ rule_link none diff rule r --from "$L/rules/lr.md"
case_ mcp_dir none diff m --from "$L/mcp"
# diff
case_ diff_same none diff foo --from "$L/skills/foo"
chg() { echo "new line" >> "$L/skills/foo/SKILL.md"; echo e > "$L/skills/foo/docs/b.md"; rm "$L/skills/foo/scripts/x.sh"; }
case_ diff_skill chg diff foo --from "$L/skills/foo"
rel() { chg; CWD=$S/rules; }; case_ diff_rel rel diff skill foo --from ../../lib/skills/foo
rchg() { echo more >> "$L/rules/r.md"; }; case_ diff_rule rchg diff r --from "$L/rules/r.md"
case_ diff_rule_same none diff rule r --from "$L/rules"
# update
case_ upd_skill chg update foo --from "$L/skills/foo"
case_ upd_same none update foo --from "$L/skills/foo"
other() { chg; echo "colleague" >> "$S/skills/foo/SKILL.md"; }; case_ upd_changed other update foo --from "$L/skills/foo"
case_ upd_force other update skill foo --from "$L/skills/foo" --force
never() { chg; sk "$S/skills/bar" bar; sk "$L/skills/bar" bar new; }; case_ upd_never never update bar --from "$L/skills/bar"
case_ upd_never_force never update bar --from "$L/skills/bar" --force
case_ upd_rule rchg update r --from "$L/rules/r.md"
mchg() { echo 'args: [x]' >> "$L/mcp/m.yaml"; }; case_ upd_mcp mchg update mcp m --from "$L/mcp"
achg() { echo more >> "$L/agents/a.md"; }; case_ upd_agent achg update a --from "$L/agents"
quiet() { chg; ENV=QUIET=1; }; case_ upd_quiet quiet update foo --from "$L/skills/foo"
noscr() { chg; printf -- '---\nname: foo\ndescription: d\n---\nno scripts\n' > "$L/skills/foo/SKILL.md"; }; case_ upd_noscripts noscr update foo --from "$L/skills/foo"
# the item a link to a file elsewhere (written through it); an old "from" line with the source as typed (a link to it)
lnk() { rchg; mv "$S/rules/r.md" "$P/real-r.md"; ln -s "$P/real-r.md" "$S/rules/r.md"; }; case_ upd_link lnk update r --from "$L/rules/r.md" --force
oldst() { rchg; ln -s "$S" "$P/srclink"; awk -F'\t' -v l="$P/srclink" 'BEGIN { OFS = "\t" } $1 == "from" && $2 ~ /^rule:r@/ { $2 = "rule:r@" l } { print }' "$C/state.tsv" > "$C/s.new"; mv "$C/s.new" "$C/state.tsv"; }
case_ upd_oldstate oldst update r --from "$L/rules/r.md"
# what bash read its own way (kit-rs gave it back, till #357): what kit-rs says
cdp() { chg; ENV=CDPATH=$P; }; case_ odd_cdpath cdp diff foo --from "$L/skills/foo"
case_ odd_empty none diff "" foo --from "$L/skills/foo"
case_ odd_dash none diff --bogus --from "$L/skills/foo"
merr() { CWD=$P; printf 'oops\n' >> "$C/machine.yaml"; }; case_ odd_machine merr diff foo --from "$L/skills/foo" --to src
if [ "$(id -u)" != 0 ]; then
    rost() { chg; chmod 444 "$C/state.tsv"; }; case_ odd_rostate rost update foo --from "$L/skills/foo"
    rodst() { chg; chmod 555 "$S/skills/foo/scripts"; }; case_ odd_rodst rodst update foo --from "$L/skills/foo"
    rorule() { rchg; chmod 444 "$S/rules/r.md"; }; case_ odd_rorule rorule update r --from "$L/rules/r.md"
    unrd() { chg; chmod 000 "$L/skills/foo/docs/a.md"; }; case_ odd_unreadable unrd diff foo --from "$L/skills/foo"
else echo "skip: root (every file readable and writable to it)"; fi

check "kit diff, update: kit-rs the same as bash in all $n_case cases (words, exit code, the source, state.tsv, TMPDIR, outside)" '[ -z "$bad" ]'
check "kit diff, update: kit-rs did each itself (none 3)${did}" '[ -z "$did" ] && ! grep -q . "$FALL"'
r() { cat "$R/$1-rs"; }
same() { [ "$(sed -n "/^== src/,/^== tmp/p" "$R/$1-rs")" = "$(sed -n "/^== src/,/^== tmp/p" "$R/$2-rs")" ]; }   # the source and state.tsv as after $2
check "kit diff, update: CDPATH and an empty word change nothing; a name starting with -, a yaml error, a file it cannot read or write: said, exit 1, the source and state.tsv as they were" '
    r odd_cdpath | grep -q "^== rc 0" && r odd_cdpath | grep -q "^+" && r odd_empty | grep -q "^== rc 0" && r odd_dash | grep -q "^== rc 1" && r odd_dash | grep -qF "kit: 名字只能用小寫英文、數字和 -：--bogus" &&
    r odd_machine | grep -q "^== rc 1" && r odd_machine | grep -qF "kit: 有一份 yaml 寫壞了，先修好再試：yaml: " &&
    { [ "$(id -u)" = 0 ] || { for c in odd_rostate odd_rodst odd_rorule odd_unreadable; do r $c | grep -q "^== rc 1" || { echo "  $c"; exit 1; }; done && r odd_rostate | grep -qF "kit: 沒辦法寫 $C/state.tsv" &&
        r odd_rodst | grep -qF "kit: 沒辦法讀或寫 $S/skills/foo/SKILL.md" && r odd_rorule | grep -qF "kit: 沒辦法讀或寫 $S/rules/r.md" && r odd_unreadable | grep -qF "kit: 讀不到 $L/skills/foo/docs/a.md" && same odd_unreadable diff_same; }; }'
check "kit update (bash and kit-rs): a name with .. refused (exit 1), the folder outside it untouched, nothing written next to TMPDIR" '
    for c in dotdot dotdot_diff; do for s in bash rs; do grep -q "^== rc 1" "$R/$c-$s" && grep -qF "名字只能用小寫英文、數字和 -：../../victim" "$R/$c-$s" && grep -q "^./keep " "$R/$c-$s" || { echo "  $c-$s"; exit 1; }; done; done'
check "kit diff (bash and kit-rs): no such item in the source: the source named (bash had set -u stop on \$1)" '
    grep -qx "kit: src 裡沒有 nothere" "$R/nokind-bash" && ! grep -q unbound "$R/nokind-bash" && r nokind | grep -qx "kit: src 裡沒有 nothere"'
check "kit diff by kit-rs: diff -ru's own output (a line added, a file only in one), the same said" '
    r diff_skill | grep -qx "+new line" && r diff_skill | grep -q "^Only in .*kit-diff.X/foo/docs: b.md" && r diff_same | grep -qx "一樣，沒有要更新的" && r diff_rule | grep -qx "+more"'
check "kit update by kit-rs: the skill replaced (.md and scripts/ only, said), state.tsv its new hash, the temp folder taken away" '
    r upd_skill | grep -qx "已更新 skills/foo/SKILL.md（在 src）。記得刪掉暫存的資料夾：$L/skills/foo" && r upd_skill | grep -qF "kit: 跳過 6 個檔案（只帶 .md、scripts/；不帶 LICENSE、README、.git）" &&
    r upd_skill | grep -q "^./skills/foo/docs/b.md " && ! sed -n "/^== src/,/^== state/p" "$R/upd_skill-rs" | grep -qE "LICENSE|README|CHANGELOG|logo|link.md|notes|pyc|pyo|\.git|DS_Store" && r upd_skill | grep -q "^from	skill:foo@$S	" &&
    [ -z "$(sed -n "/^== tmp/,/^== outside/p" "$R/upd_skill-rs" | sed "1d;\$d")" ]'
check "kit update by kit-rs: changed since, never brought in: stopped (exit 1), nothing replaced; --force replaces" '
    r upd_changed | grep -q "^== rc 1" && r upd_changed | grep -qF "skill:foo 在 src 被改過" && r upd_never | grep -qF "skill:bar 不是這台用 kit new --from 帶進來的" && r upd_force | grep -q "^== rc 0" && r upd_never_force | grep -q "^from	skill:bar@"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$FALL" >> "$KIT_RS_LOG"
chmod -R u+rwx "$T" 2>/dev/null
finish
