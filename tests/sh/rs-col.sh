#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit collect in kit-rs (#291, rs/src/collect.rs): cmd_collect, collect_dates, collect_plugin ----------
# Each case is set up from nothing twice in the same folders (local repos play the authors, fixed commit dates: the same
# commits), then kit collect run once by bash (KIT_RS=off) and once by kit-rs (unix/kit hands it over at its top); its exit
# code, stdout, stderr (the temp folder's random name taken out), the source folder (each file's mode and cksum), the
# lock, the kept downloads and what is left in TMPDIR compared. Every way it stops (usage, --to, not set up, not a
# maintainer, collect_sources, a git insteadOf, allowed_hosts, --path, the download, no SKILL.md, several, a name, your
# own skill or plugin, no LICENSE), what it takes (links, binaries, dot folders, caches, files that run, the licenses),
# --look's JSON, --allow's three kinds of list, a page's address, collecting again (--ref, the kept download, one an hour
# old taken away), plugins (--skip, the lock's skip, plugin.json edited), --dates, and what bash read its own way
# (a name of digits, two LICENSE files, a lock's skip with .., a plugin.json --skip cannot edit, a glob character in
# collect_sources). Never the network: file:// and insteadOf only.
# Bash's side of each case is kept in tests/gold/rs-col/ (lib.sh's gold, #357), not run: KIT_GOLD=update makes it again
# (unix/kit changed since: red); today's date as @DAY@, a file's cksum taken with this run's folder, the day and the user
# taken out.
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS KIT_RS_CHECK QUIET
umask 022   # (the modes are in the gold)
DAY=$(date +%Y-%m-%d); GSUB+=(DAY "$DAY"); ME=$(id -un)   # (ME: in maint's kit.yaml)

export GIT_AUTHOR_DATE='1700000000 +0000' GIT_COMMITTER_DATE='1700000000 +0000' GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t
P="$T/col"; R="$T/colres"; FALL="$T/col.fall"; : > "$FALL"; mkdir -p "$R"
H="$P/home"; C="$H/.config/agentkit"; S="$P/src"; U="$P/up"; CODES="$T/col.codes"
# kit-rs, its exit code of each kit collect kept (3: it gave it to bash)
WR="$T/colrs"; printf '#!/bin/sh\n"%s" "$@"; c=$?\n[ "$1" != collect ] || echo "$c" >> "%s"\nexit $c\n' "$RS" "$CODES" > "$WR"; chmod 755 "$WR"
gi() { git -C "$1" init -q -b main 2>/dev/null || { git -C "$1" init -q && git -C "$1" checkout -q -b main; }; }
mkrepo() { gi "$U/$1"; git -C "$U/$1" add -A; git -C "$U/$1" commit -qm "$1"; }
sk() { mkdir -p "$1"; printf -- '---\nname: %s\ndescription: %s\n---\nbody\n' "$2" "${3:-d}" > "$1/SKILL.md"; }
MIT='MIT License\n\nPermission is hereby granted, free of charge, ...\n'
kb() { ( cd "${2:-$S}" && HOME=$H AGENTKIT_CONFIG=$C TMPDIR=$P/tmp KIT_RS=$RS $1 >/dev/null 2>&1 ); }   # kit (kit-rs's collect), for a setup

base() { mkdir -p "$H" "$S" "$U" "$P/tmp"
    # foo: skills/foo (a script, a file that runs, a binary, a link, a dot folder, Python's caches, node_modules, an empty
    # file, one of new lines only), MIT at the top; tag v1, then v2 on main
    local f="$U/foo/skills/foo"; sk "$f" foo 'Upstream "foo" \ back'; mkdir -p "$f/scripts" "$f/.github" "$f/__pycache__" "$f/node_modules" "$f/sub"
    echo 'echo hi' > "$f/scripts/run.sh"; printf '#!/bin/sh\n' > "$f/tool"; chmod 755 "$f/tool"; echo x > "$f/.github/ci.yml"; printf '\0\1' > "$f/logo.png"
    ln -s SKILL.md "$f/link.md"; echo c > "$f/__pycache__/x.cpython.pyc"; echo c > "$f/y.pyc"; echo m > "$f/node_modules/m.js"; : > "$f/empty.txt"
    printf '\n\n' > "$f/nl.txt"; echo h > "$f/sub/.hidden.md"; echo s > "$f/sub/s.md"; printf "$MIT" > "$U/foo/LICENSE"
    mkrepo foo; git -C "$U/foo" tag v1; echo v2 >> "$f/SKILL.md"; git -C "$U/foo" commit -qam v2
    # two: two skills (and one in a dot folder, one in node_modules)
    for x in a b .hidden/c node_modules/d; do sk "$U/two/$x" "${x##*/}" "say \"${x##*/}\" now"; done; echo 'echo' > "$U/two/a/run.sh"; printf "$MIT" > "$U/two/LICENSE"; mkrepo two
    # one: the only SKILL.md deep in it, its own LICENSE (Apache), the repo's GPL
    sk "$U/one/deep/one" one; echo 'Apache License, Version 2.0' > "$U/one/deep/one/LICENSE"; echo 'GNU GENERAL PUBLIC LICENSE' > "$U/one/LICENSE"; mkrepo one
    # top: SKILL.md at the top without a name, BSD
    mkdir -p "$U/top"; printf -- '---\ndescription: t\n---\nx\n' > "$U/top/SKILL.md"; echo 'Redistribution and use in source and binary forms' > "$U/top/COPYING"; mkrepo top
    sk "$U/nolic/skills/bar" bar; mkrepo nolic
    mkdir -p "$U/none"; echo r > "$U/none/README.md"; printf "$MIT" > "$U/none/LICENSE"; mkrepo none
    # plug: a plugin (hooks, a pi and an omp extension, skills, commands, agents, .mcp.json, docs and .github not taken, a
    # binary in hooks, the author's marketplace.json), MIT
    local p="$U/plug"; mkdir -p "$p/.claude-plugin" "$p/hooks/band" "$p/skills/one" "$p/docs" "$p/pi-ext" "$p/omp-ext" "$p/.github" "$p/commands" "$p/agents"
    printf '{"name": "up", "description": "Up \\"plugin\\" \\/ x", "hooks": ["./hooks/a.json", "./hooks/band.json"], "types": "./hooks/band/t.d.ts", "keep": "./hooks/a.json"}\n' > "$p/.claude-plugin/plugin.json"
    printf '{"name": "up", "pi": {"extensions": ["./pi-ext/index.js"]}, "omp": {"extensions": ["./omp-ext/x.js", "./hooks/y.js"]}}\n' > "$p/package.json"
    echo '{}' > "$p/hooks/a.json"; echo '{}' > "$p/hooks/band.json"; echo 'x' > "$p/hooks/band/t.d.ts"; echo 'run()' > "$p/hooks/run.js"; printf '\0\2' > "$p/hooks/bin.dat"
    echo 'ext()' > "$p/pi-ext/index.js"; echo 'o()' > "$p/omp-ext/x.js"; echo doc > "$p/docs/d.md"; echo ci > "$p/.github/ci.yml"; printf "$MIT" > "$p/LICENSE"
    echo '{"name": "up"}' > "$p/.claude-plugin/marketplace.json"; echo c > "$p/commands/c.md"; echo a > "$p/agents/a.md"; echo '{}' > "$p/.mcp.json"
    sk "$p/skills/one" one; mkrepo plug
    printf 'name: src\ncollect_sources: [file://%s]\n' "$U" > "$S/kit.yaml"
}
nz() { sed -E 's#kit-(collect|dates)\.[A-Za-z0-9]+#kit-\1.X#g; s#(cache/collect/[0-9a-f]+)\.[0-9]+#\1.PID#g'; }   # (the temp folder's name, bash's $$)
tree() { [ -d "$1" ] || return 0; ( cd "$1" && find . -print | LC_ALL=C sort | while IFS= read -r f; do
    if [ -f "$f" ] && [ ! -L "$f" ]; then echo "$f $(ls -ld "$f" | cut -c1-10) $(sed "s#$T#T#g; s#$DAY#DAY#g; s#\[$ME\]#[ME]#g" "$f" | cksum)"; else echo "$f $(ls -ld "$f" | cut -c1-10)"; fi; done ); }
state() {
    { echo "== rc $(cat "$P/rc")"; echo "== stdout"; nz < "$P/o"; echo "== stderr"; nz < "$P/e"
      echo "== src"; tree "$S"; echo "== src2"; tree "$P/src2"; echo "== lock"; cat "$S/third_party.lock" 2>/dev/null
      echo "== cache"; ls "$C/cache/collect" 2>/dev/null; echo "== tmp"; ls -A "$P/tmp" | nz; echo "== outside"; ls "$P/victim" "$P/pwned" 2>&1 | sed "s#$P/##"
    } > "$R/$1"
}
n_case=0; bad=""; did=""
side_() { local side=$1 name=$2 setup=$3 f; shift 3   # side_ KIT_RS NAME SETUP ARGS... : one side of a case, its state printed
    f=$name-$([ "$side" = off ] && echo bash || echo rs)
    chmod -R u+w "$P" 2>/dev/null; rm -rf "$P"; mkdir -p "$P"; CWD=""; base; $setup; : > "$CODES"
    ( cd "${CWD:-$S}" && { [ ! -d "$P/bin" ] || PATH=$P/bin:$PATH; } && HOME=$H AGENTKIT_CONFIG=$C TMPDIR=$P/tmp KIT_RS=$WR KIT_RS_LOG=$FALL "$KIT" collect "$@" > "$P/o" 2> "$P/e"; echo $? > "$P/rc" )
    state "$f"; cat "$R/$f"; }
case_() { # case_ NAME SETUP ARGS... (CWD: where it runs, set by SETUP)
    local name=$1 setup=$2 c; shift 2
    gold @case side_ off "$name" "$setup" "$@" > "$R/$name-bash"; side_ "$WR" "$name" "$setup" "$@" > /dev/null   # (bash's: gold, #357)
    c=$(cat "$CODES")
    case $c in ''|*3*) did="$did $name($c)";; esac
    n_case=$((n_case + 1))
    cmp -s "$R/$name-bash" "$R/$name-rs" || { bad="$bad $name"; echo "  $name:"; diff "$R/$name-bash" "$R/$name-rs" | head -n 30; }
}
none() { :; }
# what it is told
case_ usage none
case_ look_usage none --look
case_ badopt none "file://$U/foo" --bogus
case_ extra none "file://$U/foo" x
case_ noval none "file://$U/foo" --path
case_ noval_ref none "file://$U/foo" --ref
case_ badskip none "file://$U/foo" --skip ../x
case_ dates_usage none --dates foo
case_ noto none "file://$U/foo" --to nowhere
notinit() { CWD=$P; }; case_ notinit notinit "file://$U/foo"
notmaint() { printf 'maintainers: [someone-else]\n' >> "$S/kit.yaml"; }; case_ notmaint notmaint "file://$U/foo"
maint() { printf 'maintainers: [%s]\n' "$(id -un)" >> "$S/kit.yaml"; }; case_ maint maint "file://$U/foo" --path skills/foo
case_ noname none foo
case_ jsonname none "file://$U/foo" --name --look
# who may be collected from
case_ notallowed none "file://$P/other/x"
case_ notallowed_look none "file://$P/other/x" --look
own() { printf 'name: src\npush: direct\ncollect_sources: [file://%s/two]   # authors\n' "$U" > "$S/kit.yaml"; }
case_ own_noallow own "file://$U/foo"
case_ own_look own "file://$U/foo" --look --path skills/foo
case_ allow_inline own "file://$U/foo" --allow
owndash() { printf 'name: src\npush: direct\ncollect_sources:\n    - file://%s/two\n\n# more\nrecommended:\n  rules: []\n' "$U" > "$S/kit.yaml"; }
case_ allow_dash owndash "file://$U/one" --allow
ownnone() { printf 'name: src\npush: direct' > "$S/kit.yaml"; }; case_ allow_none ownnone "file://$U/one" --allow
ownodd() { printf 'name: src\npush: direct\ncollect_sources: file://%s/two\n' "$U" > "$S/kit.yaml"; }; case_ allow_odd ownodd "file://$U/one" --allow
case_ allow_team none "file://$P/other/x" --allow
rewrite() { printf '[url "file://%s/foo"]\n\tinsteadOf = file://%s/alias\n' "$U" "$P" > "$H/.gitconfig"; printf 'name: src\ncollect_sources: [file://%s/alias]\n' "$P" > "$S/kit.yaml"; }
case_ rewrite rewrite "file://$P/alias" --path skills/foo
case_ rewrite_look rewrite "file://$P/alias" --look
rewrite2() { rewrite; printf 'name: src\npush: direct\ncollect_sources: [file://%s]\n' "$U" > "$S/kit.yaml"; }
case_ rewrite_allow rewrite2 "file://$P/alias" --allow
host() { printf 'name: src\npush: direct\nallowed_hosts: [gitea.example]\ncollect_sources: [https://public-git.example/someone]\n' > "$S/kit.yaml"; }
case_ host host https://public-git.example/someone/skills
case_ host_look host https://public-git.example/someone/skills --look
# where and what
case_ dotdot none "file://$U/foo" --path skills/../x
case_ dlfail none "file://$U/missing"
case_ noskill none "file://$U/none"
case_ noskill_look none "file://$U/none" --look
case_ several none "file://$U/two"
case_ several_look none "file://$U/two" --look
case_ nopath none "file://$U/foo" --path skills/nothere
case_ nopath_look none "file://$U/foo" --path skills/nothere --look
case_ badname none "file://$U/foo" --name Bad
ownskill() { mkdir -p "$S/skills/foo"; echo mine > "$S/skills/foo/SKILL.md"; }
case_ ownexists ownskill "file://$U/foo"
case_ ownforce ownskill "file://$U/foo" --force
case_ ownexists_look ownskill "file://$U/foo" --look
case_ nolic none "file://$U/nolic"
# a LICENSE that is a link (to a file of this machine): not taken (no LICENSE: refused), the file never copied
liclink() { mkdir -p "$U/licl"; sk "$U/licl" licl; printf "$MIT" > "$P/secret-lic"; ln -s ../../secret-lic "$U/licl/LICENSE"; mkrepo licl; }   # (relative: the same commit each run, its download's name in the gold)
case_ lic_link liclink "file://$U/licl"
case_ skill none "file://$U/foo"
case_ skill_path none "file://$U/foo" --path /skills/foo/ --name foo2
case_ top none "file://$U/top"
case_ deep none "file://$U/one"
case_ deep_look none "file://$U/one" --look
lic() { mkdir -p "$U/lic"; sk "$U/lic" lic; printf "$1" > "$U/lic/LICENSE"; mkrepo lic; }
lgpl() { lic '  GNU Lesser General Public License\n'; }; lunk() { lic 'All rights reserved\n'; }; lcc() { lic 'CC0 1.0\n'; }; lmpl() { lic 'Mozilla Public License\n'; }
case_ lic_gpl lgpl "file://$U/lic"; case_ lic_unknown lunk "file://$U/lic"; case_ lic_cc lcc "file://$U/lic"; case_ lic_mpl lmpl "file://$U/lic"
# a page's address, as copied from the browser (an insteadOf plays the host)
web() { printf '[url "file://%s/foo"]\n\tinsteadOf = https://git.example/a/r\n' "$U" > "$H/.gitconfig"; printf 'name: src\ncollect_sources: [https://git.example/a/r, file://%s/foo]\n' "$U" > "$S/kit.yaml"; }
case_ web web "https://git.example/a/r/tree/main/skills/foo"
# again: collected before (by bash, its download kept), changed here
again() { kb "$KIT collect file://$U/foo"; echo "local edit" >> "$S/skills/foo/SKILL.md"; }
case_ again again foo
case_ again_ref again foo --ref v1
case_ again_look again foo --look
again_new() { again; echo v3 >> "$U/foo/skills/foo/SKILL.md"; git -C "$U/foo" commit -qam v3; }
case_ again_new again_new foo
stale() { mkdir -p "$C/cache/collect/0123abc/repo" "$C/cache/collect/fresh"; touch -t 202001010000 "$C/cache/collect/0123abc"; }
case_ stale stale "file://$U/foo" --look
# plugins
case_ plug_look none "file://$U/plug" --look --skip hooks/band.json
case_ plug none "file://$U/plug" --skip hooks/band.json --skip hooks/band/
case_ plug_noskip none "file://$U/plug"
plugagain() { kb "$KIT collect file://$U/plug --skip hooks/band.json --skip hooks/band"; echo '{}' > "$U/plug/hooks/band.json.new"; git -C "$U/plug" add -A; git -C "$U/plug" commit -qm up2; }
case_ plug_again plugagain up
plugskill() { sk "$S/skills/up" up; }; case_ plug_skill plugskill "file://$U/plug"
plugown() { mkdir -p "$S/plugins/up"; echo x > "$S/plugins/up/x"; }
case_ plug_own plugown "file://$U/plug"
case_ plug_force plugown "file://$U/plug" --force
case_ plug_ownlook plugown "file://$U/plug" --look
case_ plug_badname none "file://$U/plug" --name Up
nolicplug() { git -C "$U/plug" rm -q LICENSE; git -C "$U/plug" commit -qm nolic; }; case_ plug_nolic nolicplug "file://$U/plug"
pathplug() { mkdir -p "$U/ps"; cp -R "$U/plug" "$U/ps/sub"; rm -rf "$U/ps/sub/.git" "$U/ps/sub/LICENSE"; printf "$MIT" > "$U/ps/LICENSE"; mkrepo ps; }
case_ plug_path pathplug "file://$U/ps" --path sub --skip hooks/band.json
# --dates
dates() { again; awk -F'\t' -v OFS='\t' '/^#/ { print; next } { NF = 7; print }' "$S/third_party.lock" > "$P/l7" && cp "$P/l7" "$S/third_party.lock"; }
case_ dates dates --dates
case_ dates_none again --dates
datesgone() { dates; mv "$U/foo" "$U/gone"; }; case_ dates_gone datesgone --dates
case_ dates_nolock none --dates
dateshost() { dates; printf 'z\thttps://public-git.example/x\t.\t-\tabc\tMIT\t2020-01-01\n' >> "$S/third_party.lock"
    printf 'name: src\nallowed_hosts: [gitea.example]\ncollect_sources: [file://%s, https://public-git.example]\n' "$U" > "$S/kit.yaml"; }
case_ dates_host dateshost --dates
case_ dates_hostlook dateshost --dates --look
# more than one source: --to by name, the first source, another source's collect_sources; kit check's problem said
srcs() { sk "$P/src2/skills/foo" foo; printf 'name: src2\ncollect_sources: [file://%s/foo]\n' "$U" > "$P/src2/kit.yaml"; printf 'name: src\n' > "$S/kit.yaml"
    mkdir -p "$C"; printf 'sources:\n  - %s\n  - %s/src2\n' "$S" "$P" > "$C/machine.yaml"; CWD=$P; }
case_ tosrc srcs "file://$U/foo" --to src
case_ firstsrc srcs "file://$U/foo" --path skills/foo
case_ todir srcs "file://$U/foo" --to "$S" --look
# what bash read its own way (kit-rs gave it back, till #357): what kit-rs does
case_ odd_num none "file://$U/foo" --name 123
oddlic() { mkdir -p "$U/ol"; sk "$U/ol" ol; printf "$MIT" > "$U/ol/LICENSE.md"; echo 'GNU GENERAL PUBLIC LICENSE' > "$U/ol/LICENSE-MIT"; mkrepo ol; }
case_ odd_lic oddlic "file://$U/ol"
# the lock is the source's (a PR may change it): a skip that leaves the plugin, a URL git takes for an option: refused, nothing
# removed outside (bash's rm -rf "$tmp/out/../../../victim" took $P/victim before), nothing run
lockskip() { plugagain; echo keep > "$P/victim"; perl -pi -e 's#hooks/band.json,hooks/band#hooks/band,../../../victim#' "$S/third_party.lock"; }
case_ lock_skip lockskip up
lockskip2() { plugagain; perl -pi -e 's#hooks/band.json,hooks/band#,hooks#' "$S/third_party.lock"; }; case_ lock_skip_empty lockskip2 up
lockskip3() { plugagain; perl -pi -e 's#hooks/band.json,hooks/band#/etc#' "$S/third_party.lock"; }; case_ lock_skip_abs lockskip3 up
lockurl() { plugagain; perl -pi -e "s#\tfile://[^\t]*#\t--upload-pack=touch $P/pwned#" "$S/third_party.lock"; }; case_ lock_url lockurl up
datesdash() { dates; printf 'y\t--upload-pack=touch %s/pwned\t.\t-\tabc\tMIT\t2020-01-01\nw\tfile://%s/foo\t.\t-\t--upload-pack=touch %s/pwned\tMIT\t2020-01-01\n' "$P" "$U" "$P" >> "$S/third_party.lock"; }
case_ dates_dash datesdash --dates
hookstr() { perl -pi -e 's#"hooks": \[[^]]*\]#"hooks": "./hooks/a.json"#' "$U/plug/.claude-plugin/plugin.json"; git -C "$U/plug" commit -qam s; }
case_ odd_hookstr hookstr "file://$U/plug" --skip hooks/band
# package.json's extensions naming a path out of the download (Windows: ..\..\x, C:x read and written as files), cp -R
# that fails: refused, nothing collected, nothing in the lock (t1h on 551536b)
extbs() { printf '{"name": "up", "pi": {"extensions": ["./..\\\\..\\\\x/i.js"]}}\n' > "$U/plug/package.json"; echo x > "$U/plug/..\\..\\x"; git -C "$U/plug" add -A; git -C "$U/plug" commit -qm bs; }
case_ odd_extbs extbs "file://$U/plug"
extcolon() { printf '{"name": "up", "omp": {"extensions": ["./a:b/i.js"]}}\n' > "$U/plug/package.json"; git -C "$U/plug" commit -qam colon; }
case_ odd_extcolon extcolon "file://$U/plug"
cpfail() { plugagain; mkdir -p "$P/bin"; printf '#!/bin/sh\necho "cp: no room" >&2\nexit 1\n' > "$P/bin/cp"; chmod 755 "$P/bin/cp"; }
case_ odd_cpfail cpfail up
# a collect stopped half way (only up.kit-old, no up): the old one put back first, never taken away (t1h on 253c212)
halfway() { cpfail; mv "$S/plugins/up" "$S/plugins/up.kit-old"; }
case_ odd_halfway halfway up
globsrc() { printf 'name: src\ncollect_sources: [file://%s/*]\n' "$U" > "$S/kit.yaml"; }
case_ odd_glob globsrc "file://$U/foo"
# a folder it cannot write (the source, its skills/, a skill there to replace, the kept downloads), a yaml error: said, stopped
# before anything is downloaded (--look: the yaml error said, it goes on)
yamlerr() { printf 'oops\n' >> "$S/kit.yaml"; }
case_ yamlerr_look yamlerr "file://$U/foo" --look
case_ odd_yamlerr yamlerr "file://$U/foo"
if [ "$(id -u)" != 0 ]; then
    rosrc() { chmod 555 "$S"; }; case_ odd_rosrc rosrc "file://$U/foo"
    roskills() { mkdir -p "$S/skills"; chmod 555 "$S/skills"; }; case_ odd_roskills roskills "file://$U/foo"
    rodst() { again; chmod 555 "$S/skills/foo/scripts"; }; case_ odd_rodst rodst foo; case_ odd_rodst_url rodst "file://$U/foo"
    rocache() { mkdir -p "$C/cache/collect"; chmod 555 "$C/cache/collect"; }; case_ odd_rocache rocache "file://$U/foo"
    rodates() { dates; chmod 555 "$S"; }; case_ odd_rodates rodates --dates
    halfro() { plugagain; mv "$S/plugins/up" "$S/plugins/up.kit-old"; chmod 555 "$S/plugins"; }; case_ odd_halfro halfro up
else echo "skip: root (every folder writable to it)"; fi

check "kit collect: kit-rs the same as bash in all $n_case cases (words, exit code, the files, the lock, kept downloads, TMPDIR)" '[ -z "$bad" ]'
check "kit collect: kit-rs did each itself (none 3)${did}" '[ -z "$did" ] && ! grep -q . "$FALL"'
r() { cat "$R/$1-rs"; }
check "kit collect: a name of digits collected; two LICENSE files: the one taken said; a glob in collect_sources takes nothing in" '
    r odd_num | grep -q "^== rc 0" && r odd_num | grep -q "^123	file://$U/foo	" && r odd_lic | grep -q "^== rc 0" && r odd_lic | grep -qF "kit: 有好幾個授權檔（LICENSE-MIT LICENSE.md），用 LICENSE-MIT" &&
    r odd_glob | grep -q "^== rc 1" && r odd_glob | grep -qF "不在 collect_sources" && ! r odd_glob | grep -q "^./skills/foo"'
check "kit collect: a yaml error, a plugin.json --skip cannot edit, a folder it cannot write: said, exit 1, nothing collected, nothing left in TMPDIR" '
    r odd_yamlerr | grep -qF "kit: 有一份 yaml 寫壞了" && r odd_yamlerr | grep -q "kit.yaml:" && r odd_hookstr | grep -qF "從 plugin.json 拿掉" &&
    for c in odd_yamlerr odd_hookstr $([ "$(id -u)" = 0 ] || echo odd_rosrc odd_roskills odd_rocache odd_rodst odd_rodst_url odd_rodates); do
        r $c | grep -q "^== rc 1" && ! r $c | grep -q "已收" && [ -z "$(sed -n "/^== tmp/,/^== outside/p" "$R/$c-rs" | sed "1d;\$d")" ] || { echo "  $c"; exit 1; }; done &&
    { [ "$(id -u)" = 0 ] || { r odd_rosrc | grep -qF "kit: 沒辦法寫 $S" && r odd_rocache | grep -qF "kit: 沒辦法寫 $C/cache/collect" && r odd_rodst | grep -qF "kit: 沒辦法換掉 $S/skills/foo" && r odd_rodst | grep -q "^./skills/foo/scripts/" && r odd_rodates | grep -qF "kit: 沒辦法寫 $S"; }; }'
check "kit collect: package.json extensions with a \\ or a :, a cp -R that fails: said, exit 1, not 已收, nothing new in plugins/ or the lock (the one collected before still there)" '
    for c in odd_extbs odd_extcolon; do r $c | grep -q "^== rc 1" && ! r $c | grep -q "已收" && ! r $c | grep -q "^up	" && ! r $c | grep -q "^./plugins/up/" || { echo "  $c"; exit 1; }; done &&
    r odd_extbs | grep -qF "extensions 指到的資料夾名字不行" && r odd_extcolon | grep -qF "extensions 指到的資料夾名字不行：a:b" &&
    r odd_cpfail | grep -q "^== rc 1" && ! r odd_cpfail | grep -q "已收" && r odd_cpfail | grep -qF "沒辦法複製到" && r odd_cpfail | grep -qF "（原本的沒動）" &&
    r odd_cpfail | grep -q "^./plugins/up/hooks/a.json " && r odd_cpfail | grep -q "^up	" && ! r odd_cpfail | grep -q "^./plugins/up.kit-new" &&
    r odd_halfway | grep -q "^== rc 1" && r odd_halfway | grep -qF "沒辦法複製到" && r odd_halfway | grep -q "^./plugins/up/hooks/a.json " && ! r odd_halfway | grep -q "^./plugins/up.kit-old" &&
    { [ "$(id -u)" = 0 ] || { r odd_halfro | grep -q "^== rc 1" && r odd_halfro | grep -qF "kit: 沒辦法寫 $S/plugins" && r odd_halfro | grep -q "^./plugins/up.kit-old/hooks/a.json "; }; }'
check "kit collect by kit-rs: the skill's text files, links, binaries, dot folders and caches left out (said), files that run named, the lock line" '
    r skill | grep -q "^== rc 0" && r skill | grep -qF "kit: 跳過非文字檔 logo.png" && r skill | grep -qF "kit: 跳過捷徑 link.md" && r skill | grep -qF "kit: 跳過非文字檔 nl.txt" &&
    r skill | grep -qF "會執行的檔案，送出前請看過：scripts/run.sh tool" && r skill | grep -q "^./skills/foo/empty.txt " && ! r skill | grep -qE "pyc|node_modules|hidden|\.github" &&
    r skill | grep -q "^foo	file://$U/foo	skills/foo	-	[0-9a-f]*	MIT	[0-9-]*	-	2023-11-14$" && r skill | grep -q "^./skills/foo/tool -rwx"'
check "kit collect by kit-rs: --look prints only JSON on stdout (skills, a plugin, an error)" '
    for c in several_look deep_look plug_look own_look notallowed_look host_look; do sed -n "/^== stdout/,/^== stderr/p" "$R/$c-rs" | sed "1d;\$d" | python3 -c "import json,sys; json.load(sys.stdin)" || { echo "  $c"; exit 1; }; done &&
    r own_look | grep -qF "\"allowed\": false, \"can_allow\": true" && r plug_look | grep -qF "\"kind\": \"plugin\"" && r host_look | grep -qF "{\"error\": {\"code\": \"host_not_allowed\""'
check "kit collect by kit-rs: --allow adds the author ([a, b], - lines, no list yet); one it cannot read: said" '
    r allow_inline | grep -q "^./kit.yaml .* $(printf "name: src\npush: direct\ncollect_sources: [file://%s/two, %s/foo]   # authors\n" "$U" "$U" | sed "s#$T#T#g" | cksum)$" &&
    r allow_odd | grep -qF "看不懂 $S/kit.yaml 的 collect_sources" && r allow_none | grep -qF "已把 $U/one 加進 src/kit.yaml 的 collect_sources"'
check "kit collect by kit-rs: a plugin with --skip (out of plugin.json too), no marketplace.json, the lock remembers it, again with it" '
    r plug | grep -q "^== rc 0" && ! r plug | grep -q "^./plugins/up/hooks/band" && ! r plug | grep -q "^./plugins/up/docs" && ! r plug | grep -q "marketplace" && r plug | grep -q "	hooks/band.json,hooks/band	2023-11-14$" &&
    r plug_again | grep -q "^./plugins/up/hooks/band.json.new " && r plug | grep -q "^./plugins/up/omp-ext/x.js "'
check "kit collect --dates by kit-rs: filled, nothing to fill, an author gone or refused (said; --look: its error on stdout)" '
    r dates | grep -qF "補了 1 個日期" && r dates_none | grep -qF "補了 0 個日期" && r dates_gone | grep -qF "foo：問不到" && r dates_hostlook | grep -qF "{\"error\": {\"code\": \"host_not_allowed\""'
check "kit collect (bash and kit-rs): a lock's skip with .., empty or from /, a lock's URL or commit starting with -: refused (exit 1), nothing removed outside, nothing run" '
    for c in lock_skip lock_skip_empty lock_skip_abs lock_url; do r $c | grep -q "^== rc 1" && r $c | grep -qF "什麼都沒收；請修好那一行" || { echo "  $c"; exit 1; }; done &&
    r lock_skip | grep -qx victim && grep -qx victim "$R/lock_skip-bash" && r lock_skip | grep -qF "kit: src 的 third_party.lock 裡 up 的 skip（hooks/band,../../../victim）不對" &&
    r lock_url | grep -qF "的網址 --upload-pack=touch $P/pwned 不對（不能以 - 開頭）" && r dates_dash | grep -qF "y：問不到" && r dates_dash | grep -qF "w：問不到" &&
    ! grep -q "^pwned" "$R/lock_url-bash" "$R/lock_url-rs" "$R/dates_dash-bash" "$R/dates_dash-rs"'
check "kit collect by kit-rs: the kept download used (nothing downloaded), a new commit downloaded, one an hour old taken away" '
    ! r again | grep -q 下載 && r again_new | grep -q 下載 && ! r stale | grep -qx 0123abc && r stale | grep -qx fresh'
check "kit collect (bash and kit-rs): a LICENSE that is a link: not taken (no LICENSE, refused, nothing copied)" '
    for x in bash rs; do grep -q "^== rc 1" "$R/lic_link-$x" && grep -qF "沒有 LICENSE，不知道能不能用，不收" "$R/lic_link-$x" && ! grep -q "^./skills/licl" "$R/lic_link-$x" || exit 1; done'
check "kit collect by kit-rs: --look with yaml errors in kit.yaml: said as bash, JSON on stdout" 'r yamlerr_look | grep -qF "expected key: value" && r yamlerr_look | grep -q "^== rc 0"'
[ -z "${KIT_RS_LOG:-}" ] || cat "$FALL" >> "$KIT_RS_LOG"
chmod -R u+w "$T" 2>/dev/null
finish
