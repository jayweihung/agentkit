#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit install-tool in kit-rs (#291, rs/src/tool.rs): cmd_install_tool, tool_file, tool_have, tool_picks, tool_argv ----------
# Each case is set up from nothing twice in the same folders, then run once by bash (KIT_RS=off) and once by kit-rs (unix/kit
# hands it over at its top); stdout, stderr, the exit code, the programs run (fake brew, apt-get, winget, scoop, python3, id,
# uname, xcode-select: each says what it was asked in calls.log, none installs anything real) and the fake programs there
# afterwards compared. PATH: the fakes, then the system's programs but the ones a case fakes or takes away. Every way it stops
# (usage, no recipe, no manager here, every way failing, installed but not found or still too old), each manager, a probe
# that hangs (KIT_PROBE_WAIT), the Mac's install stub; what bash reads its own way left to bash ([tool-odd]). kit-rs built
# here (or $KIT_RS); no cargo: skipped. Bash's side of each case is kept in tests/gold/rs-tool/ (lib.sh's gold, #357), not
# run: KIT_GOLD=update makes it again (unix/kit changed since: red).
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS KIT_RS_CHECK KIT_OS KIT_CLT KIT_PROBE_WAIT KIT_DRY_RUN QUIET KIT_LOCKED

GSUB+=(GITV "$(git --version | awk '{ print $3 }')")   # (the system's git, said by clt_ok: @GITV@ in the gold)
P="$T/tl"; R="$T/tlres"; FALL="$T/tl.fall"; : > "$FALL"; mkdir -p "$R"
H="$P/home"; C="$H/.config/agentkit"; S="$P/src"; FB="$P/fb"; ID=$(command -v id)
# the system's programs, but the ones the cases fake or take away
SYS="$T/sys"; mkdir -p "$SYS"
for f in /usr/local/bin/* /usr/bin/* /bin/*; do n=${f##*/}
    case $n in node|nodejs|npm|npx|python|python3|python3.*|pip|pip3|brew|apt|apt-get|winget|scoop|xcode-select|id|frob|pyfrob) continue;; esac
    [ -x "$f" ] && [ ! -e "$SYS/$n" ] && ln -s "$f" "$SYS/$n"; done
# fake NAME : a program in FB that says what it was asked (calls.log), then runs its stdin's lines
fake() { { echo '#!/bin/sh'; echo 'echo "'"$1"' $*" >> "$LOG"'; cat; } > "$FB/$1"; chmod +x "$FB/$1"; }
# ver NAME VERSION : a program that says its version
ver() { printf 'echo %s %s\n' "$1" "$2" | fake "$1"; }
# recipe NAME LINES : a source's tools/NAME.yaml
recipe() { mkdir -p "$S/tools"; printf '%s\n' "$2" > "$S/tools/$1.yaml"; }
base() { mkdir -p "$H" "$C" "$S" "$FB"
    printf 'name: s\n' > "$S/kit.yaml"
    printf '# written by kit - use kit add / kit rm instead of editing\nsources:\n  - %s\nadded: []\nremoved: []\n' "$S" > "$C/machine.yaml"
    printf '#!/bin/sh\n[ "$1" = -u ] && { echo "${FAKE_UID:-1000}"; exit 0; }\nexec "%s" "$@"\n' "$ID" > "$FB/id"; chmod +x "$FB/id"
    # brew: installs node (v26.1.0) or frob (1.2.3) as a fake program, a package named bad... fails
    fake brew <<'SH'
case "$1 $2" in
  *bad*|*"$FAIL"*) exit 1;;
  "upgrade node"|"install node") [ -n "$NOOP" ] || { printf '#!/bin/sh\necho v26.1.0\n' > "$FB/node"; chmod +x "$FB/node"; };;
  "install frob") printf '#!/bin/sh\necho frob 1.2.3\n' > "$FB/frob"; chmod +x "$FB/frob";;
esac
exit 0
SH
}
state() {
    { echo "== rc $(cat "$P/rc")"; echo "== stdout"; cat "$P/o"; echo "== stderr"; cat "$P/e"
      echo "== calls"; cat "$P/calls.log" 2>/dev/null; echo "== programs"; ls "$FB"
    } > "$R/$1"
}
n_case=0; bad=""
# case_ NAME SETUP ARGS... : SETUP sets XENV (VAR=value words for kit), XOS (KIT_OS; empty: uname's) and XPATH (instead of the system's programs)
side_() { local side=$1 name=$2 setup=$3 f; shift 3   # side_ KIT_RS NAME SETUP ARGS... : one side of a case, its state printed
    f=$name-$([ "$side" = off ] && echo bash || echo rs)
    rm -rf "$P"; mkdir -p "$P"; XENV=; XOS=linux; XPATH=$SYS; base; $setup
    ( cd "$P" && env HOME="$H" AGENTKIT_CONFIG="$C" AGENTKIT_SOURCES="$H/agentkit" KIT_RS="$RS" KIT_RS_LOG="$FALL" LOG="$P/calls.log" FB="$FB" FAIL=_none NOOP= \
        KIT_OS="$XOS" PATH="$FB:$XPATH" $XENV "$KIT" "$@" > "$P/o" 2> "$P/e" < /dev/null; echo $? > "$P/rc" )
    state "$f"; cat "$R/$f"; }
case_() {
    local name=$1 setup=$2; shift 2
    gold @case side_ off "$name" "$setup" "$@" > "$R/$name-bash"; side_ "$RS" "$name" "$setup" "$@" > /dev/null   # (bash's: gold, #357)
    n_case=$((n_case + 1))
    cmp -s "$R/$name-bash" "$R/$name-rs" || { bad="$bad $name"; echo "  $name:"; diff "$R/$name-bash" "$R/$name-rs" | head -n 30; }
}
none() { :; }
old() { ver node v16.2.0; }
oldq() { old; XENV="$XENV QUIET=1"; }
dry() { XENV="$XENV KIT_DRY_RUN=1"; }
olddry() { old; dry; }
stillold() { old; XENV="$XENV NOOP=1"; }
frob() { recipe frob 'title: Frob
bin: [frob]
install:
  linux: [brew badfrob, brew frob]'; }
allfail() { recipe frob 'title: Frob
install:
  linux: [brew bad1, brew bad2]'; }
nobrew() { allfail; rm -f "$FB/brew"; }
apt() { recipe frob 'install:
  linux: [apt frob]'; rm -f "$FB/brew"
    fake apt-get <<'SH'
printf '#!/bin/sh\necho frob 2.0.1\n' > "$FB/frob"; chmod +x "$FB/frob"
SH
    XENV="FAKE_UID=0"; }
apt_user() { apt; XENV=; }
aptbad() { apt; recipe frob 'install:
  linux: [apt frob-, apt frob+, apt frob]'; }
pip() { recipe pyfrob 'bin: [pyfrob]
install:
  linux: [pip pyfrob]'
    fake python3 <<'SH'
[ "$1 $2 $3" = "-m pip install" ] && { printf '#!/bin/sh\necho pyfrob 0.9.1\n' > "$FB/pyfrob"; chmod +x "$FB/pyfrob"; }
SH
}
pip_up() { pip; printf 'echo pyfrob 0.1\n' | fake pyfrob; }
winget() { recipe frob 'title: Frob
install:
  windows: [winget Frob.Frob, scoop frob]
  linux: [brew x]'; XOS=windows
    fake winget <<'SH'
case "$*" in *--scope*) exit 1;; esac
printf '#!/bin/sh\necho frob 3.1\n' > "$FB/frob"; chmod +x "$FB/frob"
SH
}
winget_fail() { winget; printf 'exit 1\n' | fake winget; printf 'exit 1\n' | fake scoop; }
winget_up() { winget; printf 'echo frob 1.0\n' | fake frob; }
scoop() { recipe frob 'install:
  windows: [scoop extras/frob]'; XOS=windows
    fake scoop <<'SH'
printf '#!/bin/sh\necho frob 4.0.2\n' > "$FB/frob"; chmod +x "$FB/frob"
SH
}
badlines() { recipe frob 'install:
  linux: [brew user/tap/frob, curl frob, brew a b, brew, apt -frob, brew frob]'; }
missing() { XENV="$XENV NOOP=1"; }
# a probe that says its version, then hangs (kept: what it said before it was stopped); one that hangs first (not there)
late() { printf 'echo v20.1.0\nexec sleep 30\n' | fake node; XENV="$XENV KIT_PROBE_WAIT=1"; }
slow() { printf 'sleep 30\necho v20.1.0\n' | fake node; XENV="$XENV KIT_PROBE_WAIT=1.5"; }
oddwait() { old; XENV="KIT_PROBE_WAIT=+1"; }
oddos() { XOS='lin\ux'; }
oddyaml() { recipe frob 'bin: [frob
install:
  linux: [brew frob]'; }
oddmachine() { printf 'sources: [x\n' > "$C/machine.yaml"; }
oddglob() { recipe frob 'bin: [fr*b]
install:
  linux: [brew frob]'; }
oddfn() { recipe frob 'bin: [say]
install:
  linux: [brew frob]'; }
oddbuiltin() { recipe frob 'bin: [echo]
install:
  linux: [brew frob]'; }
oddline() { recipe frob 'install:
  linux: [brew fröb]'; }
own() { recipe node 'install:
  linux: [scoop node]'; }
two() { printf 'echo Python 3.11.4\n' | fake python; }
blank() { recipe frob 'bin: " "
install:
  linux: [brew frob]'; }
# no KIT_OS: uname -s's (a Mac here; not logged: asked as often as bash's subshells do)
uname() { printf '#!/bin/sh\necho Darwin\n' > "$FB/uname"; chmod +x "$FB/uname"; XOS=; recipe frob 'install:
  mac: [brew frob]
  linux: [brew bad]'; }
# the Mac's /usr/bin/git without the Command Line Tools (KIT_CLT=no, or xcode-select -p failing): not there
# (xcode-select not logged: bash asks it once per subshell)
xs() { printf '#!/bin/sh\n%s\n' "$1" > "$FB/xcode-select"; chmod +x "$FB/xcode-select"; }
clt() { XPATH="/usr/bin:/bin"; XOS=mac; XENV="KIT_CLT=no NOOP=1"; }
clt_ask() { XPATH="/usr/bin:/bin"; XOS=mac; XENV="NOOP=1"; xs 'exit 1'; }
clt_ok() { XPATH="/usr/bin:/bin"; XOS=mac; xs 'echo /Library/Developer/CommandLineTools'; }
# stopped (TERM) while the installer runs: exit 130 once it is done
term() { printf 'kill -TERM $PPID; sleep 1\n' | fake brew; }

case_ there old install-tool node
case_ there_q oldq install-tool node
case_ min_dry olddry install-tool node --min 18
case_ upgrade old install-tool node --min 18
case_ upgrade_q oldq install-tool node --min 18.0.1
case_ still_old stillold install-tool node --min 18
case_ install none install-tool node
case_ install_dry dry install-tool node
case_ installed_missing missing install-tool node
case_ norecipe none install-tool frob
case_ badname none install-tool Node
case_ u_none none install-tool
case_ u_two none install-tool node git
case_ u_opt none install-tool -x
case_ u_min none install-tool node --min
case_ u_minbad none install-tool node --min 1a
case_ u_minempty none install-tool node --min ""
case_ u_empty_first old install-tool "" node
case_ u_empty_last old install-tool node ""
case_ src frob install-tool frob
case_ allfail allfail install-tool frob
case_ nobrew nobrew install-tool frob
case_ nobrew_min nobrew install-tool frob --min 3
case_ apt apt install-tool frob
case_ apt_user apt_user install-tool frob
case_ aptbad aptbad install-tool frob
case_ pip pip install-tool pyfrob
case_ pip_up pip_up install-tool pyfrob --min 0.9
case_ winget winget install-tool frob
case_ winget_fail winget_fail install-tool frob
case_ winget_up winget_up install-tool frob --min 2
case_ scoop scoop install-tool frob
case_ badlines badlines install-tool frob
case_ late late install-tool node
case_ slow slow install-tool node
case_ own own install-tool node
case_ two two install-tool python
case_ blank blank install-tool frob
case_ uname uname install-tool frob
case_ clt clt install-tool git
case_ clt_ask clt_ask install-tool git
case_ clt_ok clt_ok install-tool git
case_ term term install-tool node
for c in oddwait oddos oddyaml oddmachine oddglob oddfn oddbuiltin oddline; do case_ "$c" "$c" install-tool frob; done
check "kit install-tool: kit-rs the same as bash in all $n_case cases (words, exit code, the installers run and what they were asked)" '[ -z "$bad" ]'
r() { cat "$R/$1-rs"; }
check "kit install-tool by kit-rs: already there, too old (upgrade, then looked at again), not there (install), dry run (only said)" '
    r there | grep -qxF "kit：這台已經有 Node.js 16.2.0" && r upgrade | grep -qxF "brew upgrade node" && r upgrade | grep -qxF "kit：Node.js 26.1.0 裝好了" &&
    r install | grep -qxF "brew install node" && r min_dry | grep -qxF "kit：執行 brew upgrade node" && ! r min_dry | grep -q "^brew " && ! r there_q | grep -q "已經有"'
check "kit install-tool by kit-rs: each way stops with its words and exit 1" '
    ( for c in still_old installed_missing norecipe badname u_none u_two u_opt u_min u_minbad u_minempty u_empty_last allfail nobrew apt_user winget_fail clt clt_ask; do r $c | grep -q "^== rc 1" || { echo "  $c"; exit 1; }; done ) &&
    r still_old | grep -qF "還是 16.2.0，不到 18" && r installed_missing | grep -qF "裝完了，但還是找不到 Node.js" && r norecipe | grep -qF "tools/frob.yaml）" &&
    r allfail | grep -qF "每一種裝法都沒有成功（最後是 brew）" && r nobrew_min | grep -qF "請自己裝 Frob 3 以上（linux 的裝法寫在 $S/tools/frob.yaml）" && r clt | grep -qxF "brew install git"'
check "kit install-tool by kit-rs: one way fails, the next; apt as root only; pip; winget for the whole machine when not for the account; scoop" '
    r src | grep -qF "kit: 用 brew 裝失敗" && r src | grep -qxF "kit：Frob 1.2.3 裝好了" && r apt | grep -qxF "apt-get install -y frob" && [ "$(r aptbad | grep "^apt-get ")" = "apt-get install -y frob" ] && ! r apt_user | grep -q "^apt-get " &&
    r pip | grep -qxF "python3 -m pip install --user --only-binary=:all: pyfrob" && r pip_up | grep -qF -- "--upgrade pyfrob" &&
    r winget | grep -qF "改成一般安裝：winget install --id Frob.Frob -e --accept-source-agreements" && r winget_up | grep -qxF "winget upgrade --id Frob.Frob -e --accept-source-agreements --accept-package-agreements" &&
    r scoop | grep -qxF "scoop install extras/frob" && [ "$(r badlines | grep -c "^brew ")" = 1 ]'
check "kit install-tool by kit-rs: a probe that hangs is stopped after KIT_PROBE_WAIT (what it said kept), a Mac without the Command Line Tools has no git" '
    r late | grep -qxF "kit：這台已經有 Node.js 20.1.0" && r slow | grep -qxF "brew install node" && r clt_ok | grep -qF "kit：這台已經有 git " && r uname | grep -qxF "brew install frob"'
check "kit install-tool by kit-rs: stopped (TERM) while it installs: exit 130, nothing more said" 'r term | grep -q "^== rc 130" && ! r term | grep -q "用 brew 裝失敗"'
check "kit install-tool: kit-rs did it all itself; a KIT_PROBE_WAIT that is no number, a yaml error: said, exit 1, nothing installed" '! grep -q "^tool-odd	" "$FALL" && for c in oddwait oddyaml oddmachine; do
    r $c | grep -q "^== rc 1" && ! r $c | grep -q "^brew " || { echo "  $c"; exit 1; }; done && r oddwait | grep -qF "kit: KIT_PROBE_WAIT 要是秒數" && r oddyaml | grep -qF "kit: 有一份 yaml 寫壞了，先修好再試：yaml: " && r oddmachine | grep -qF "kit: 有一份 yaml 寫壞了"'

# ---------- kit install-deps in kit-rs (#291, rs/src/deps.rs): cmd_install_deps, install_npm, install_pip, link_copies, mcp_install ----------
# The same way: each case set up from nothing twice, run by bash and by kit-rs; stdout, stderr, exit code, the programs run
# (fake npm, python3 and the venv's python it makes: each says what it was asked and where), and every file under the home and
# a folder with its own (kit's stores deps/, pydeps/, mcp-deps/, .new and .old folders, sync.lock, the copies' node_modules and
# .venv links, CLAUDE.md, what kit sync's part after it writes) compared. Every way it stops (usage, no such skill or MCP,
# packages kit will not install, no npm or python3, npm, venv or pip failing, the lock busy, a signal), each kind (npm ci,
# npm install, pip, both, an MCP's npm and pip), dry runs, the lock (--hook takes none, one left by a killed kit, KIT_LOCKED).
VPY="$T/venv-python"; cat > "$VPY" <<'SH'
#!/bin/sh
echo "venv-python $* @ $(pwd)" >> "$LOG"
[ -z "$PIPFAIL" ] || exit 1
[ -z "$SLEEPER" ] || { touch "$P/started"; exec sleep 30; }
for b in $(grep -E '^[A-Za-z0-9]' requirements.txt | sed 's/[=<>~!;[ ].*//'); do printf '#!/bin/sh\n' > "venv/bin/$b"; chmod +x "venv/bin/$b"; done
SH
chmod +x "$VPY"
# skill NAME [FILE CONTENT]... : a skill in the source
skill() { local n=$1 d; d="$S/skills/$1"; shift; mkdir -p "$d"; printf -- '---\nname: %s\ndescription: x\n---\nx\n' "$n" > "$d/SKILL.md"
    while [ $# -ge 2 ]; do printf '%s\n' "$2" > "$d/$1"; shift 2; done; }
# copy NAME : kit's copies of it: the account's (Claude, Codex and omp's), a folder's own (Claude's)
copy() { mkdir -p "$H/.claude/skills" "$H/.agents/skills" "$PJ/.claude/skills"
    cp -R "$S/skills/$1" "$H/.claude/skills/"; cp -R "$S/skills/$1" "$H/.agents/skills/"; cp -R "$S/skills/$1" "$PJ/.claude/skills/"
    printf 'skill\t%s\tx\nskill.agents\t%s\tx\ndir:%s:skill\t%s\tx\n' "$1" "$1" "$PJ" "$1" >> "$C/state.tsv"; }
LOCK3='{"lockfileVersion": 3, "packages": {"": {"dependencies": {"left-pad": "1.3.0"}}, "node_modules/left-pad": {"version": "1.3.0", "resolved": "https://registry.npmjs.org/left-pad/-/left-pad-1.3.0.tgz", "integrity": "sha512-XI5MPzVNApjAyhQzphX8BkmKsKUxD4LdyK24iZeQEGg9ylg3cs3KHoxHhvlaXRBmtqI9zaxOttfQ9EE5zORWb4w=="}}}'
PJSON='{"name": "x", "dependencies": {"left-pad": "1.3.0"}}'
REQS='# what it needs
requests==2.32.0
rich[jupyter] >=13, <15 ; python_version >= "3.9"
certifi ; sys_platform != '"'win32'"' and python_version < "4"  # ok'
dbase() { mkdir -p "$PJ"; printf '%s\n' "$PJ" > "$C/dirs"; printf 'dir\t%s\tx\n' "$PJ" > "$C/state.tsv"; : > "$PJ/.agentkit"
    printf '# written by kit - use kit add / kit rm instead of editing\nsources:\n  - %s\nadded: [skill:packed, skill:pyskill, skill:both]\nremoved: []\n' "$S" > "$C/machine.yaml"
    skill packed package.json "$PJSON" package-lock.json "$LOCK3"; copy packed
    skill nolock package.json "$PJSON"; copy nolock
    skill pyskill requirements.txt "$REQS"; copy pyskill
    skill both package.json "$PJSON" requirements.txt "requests==2.32.0"; copy both
    skill drawer package.json '{"name": "drawer", "engines": {"node": ">=18"}}' requirements.txt '# nothing
   '
    skill pyown requirements.txt "requests"; mkdir -p "$S/skills/pyown/.venv"
    skill nodemod package.json "$PJSON"; mkdir -p "$S/skills/nodemod/node_modules"
    # npm: the copy changed by hand (its own node_modules): not linked; nolock's agents copy is another version: not linked
    mkdir -p "$H/.claude/skills/nolock/node_modules"; printf '{"name": "y"}\n' > "$H/.agents/skills/nolock/package.json"
    cat > "$FB/npm" <<'SH'
#!/bin/sh
echo "npm $* @ $(pwd)" >> "$LOG"
[ "$FAIL" = npm ] && exit 3
[ -z "$SLEEPER" ] || { mkdir -p node_modules/left-pad; touch "$P/started"; exec sleep 30; }
mkdir -p node_modules/left-pad && echo x > node_modules/left-pad/index.js
p=$(sed -n 's/.*"dependencies": {"\([^"]*\)".*/\1/p' package.json)
case $p in mcp-*) mkdir -p "node_modules/$p"; if [ -n "$NOBIN" ]; then printf '{"name": "%s"}\n' "$p"; else printf '{"name": "%s", "bin": {"%s": "cli.js"}}\n' "$p" "$p"; echo x > "node_modules/$p/cli.js"; fi > "node_modules/$p/package.json";; esac
exit 0
SH
    chmod +x "$FB/npm"
    printf '#!/bin/sh\necho "python3 $* @ $(pwd)" >> "$LOG"\n[ "$1 $2" = "-m venv" ] || exit 0\n[ -z "$VENVFAIL" ] || exit 1\nmkdir -p "$3/bin" && cp "%s" "$3/bin/python"\n' "$VPY" > "$FB/python3"; chmod +x "$FB/python3"
    mkdir -p "$S/mcp"; }
mcp() { printf '%s\n' "$2" > "$S/mcp/$1.yaml"; }
KD=$(cd "$HERE/.." && pwd)   # (kit's folder: where this checkout is, in the hooks kit writes)
norm() { sed -E 's/\.new\.[A-Za-z0-9]{6}/.new.XXXXXX/g; s/kit-mcp\.[A-Za-z0-9]{6}/kit-mcp.XXXXXX/g'; }
dstate() {
    { echo "== rc $(cat "$P/rc")"; echo "== stdout"; cat "$P/o"; echo "== stderr"; cat "$P/e"; echo "== calls"; cat "$P/calls.log" 2>/dev/null
      echo "== files"; ( cd "$P" && find home proj tmp | LC_ALL=C sort | while IFS= read -r f; do
          if [ -L "$f" ]; then echo "$f -> $(readlink "$f")"; elif [ "$f" = home/.config/agentkit/state.tsv ]; then echo "$f (below)"
          elif [ -f "$f" ]; then echo "$f $(sed -e "s#$T#T#g" -e "s#$KD#KIT#g" "$f" | cksum)"; else echo "$f/"; fi; done )   # (this run's folder and kit's taken out: the same in the gold)
      echo "== CLAUDE.md"; cat "$H/.claude/CLAUDE.md" 2>/dev/null; echo "== state.tsv"; sed -E 's/^(ver	[^	]*	[^ ]*) [0-9]+ /\1 T /' "$C/state.tsv" 2>/dev/null   # (kit sync's ver_record: the time it ran)
    } | norm > "$R/$1"
}
# dkit SIDE ARGS... : kit (bash: off) as each case runs it, in the background (its own process group) with SIG=1
dkit() { local side=$1; shift
    env HOME="$H" AGENTKIT_CONFIG="$C" AGENTKIT_SOURCES="$H/agentkit" KIT_RS="$side" KIT_RS_LOG="$FALL" LOG="$P/calls.log" FB="$FB" P="$P" TMPDIR="$P/tmp" \
        FAIL= NOBIN= PIPFAIL= VENVFAIL= SLEEPER= KIT_OS=linux PATH="$FB:$SYS" $XENV "$KIT" "$@"; }
# pre ARGS... : kit install-deps ARGS done before the case (by kit-rs), what it did not logged
pre() { ( cd "$P" && XENV= dkit "$RS" install-deps "$@" >/dev/null 2>&1 ); rm -f "$P/calls.log"; }
dside() { local side=$1 name=$2 setup=$3 f; shift 3   # dside KIT_RS NAME SETUP ARGS... : one side of a dcase, its state printed
    f=$name-$([ "$side" = off ] && echo bash || echo rs)
    rm -rf "$P"; mkdir -p "$P/tmp"; XENV=; SIG=; base; dbase; $setup
    if [ -z "$SIG" ]; then ( cd "$P" && dkit "$side" "$@" > "$P/o" 2> "$P/e" < /dev/null; echo $? > "$P/rc" )
    else ( cd "$P" && set -m && { dkit "$side" "$@" > "$P/o" 2> "$P/e" < /dev/null & kp=$!; set +m
            i=0; until [ -e "$P/started" ] || [ $i -ge 100 ]; do sleep 0.1; i=$((i + 1)); done; sleep 0.3
            kill -INT -- -"$kp" 2>/dev/null; wait "$kp"; echo $? > "$P/rc"; } ); rm -f "$P/started"; fi
    dstate "$f"; cat "$R/$f"; }
dcase() {
    local name=$1 setup=$2; shift 2
    gold @dcase dside off "$name" "$setup" "$@" > "$R/$name-bash"; dside "$RS" "$name" "$setup" "$@" > /dev/null   # (bash's: gold, #357)
    n_case=$((n_case + 1))
    cmp -s "$R/$name-bash" "$R/$name-rs" || { bad="$bad $name"; echo "  $name:"; diff "$R/$name-bash" "$R/$name-rs" | head -n 30; }
}
PJ="$P/proj"; n_case=0; bad=""
dry() { XENV="KIT_DRY_RUN=1"; }
quiet() { XENV="QUIET=1"; }
fail() { XENV="FAIL=npm"; }
nonpm() { rm -f "$FB/npm"; }
nopy() { rm -f "$FB/python3"; }
again() { pre packed; }
changed() { pre packed; printf '{"name": "x", "dependencies": {"left-pad": "1.3.1"}}\n' > "$S/skills/packed/package.json"; rm -f "$S/skills/packed/package-lock.json"; }
pyagain() { pre pyskill; }
pychanged() { pre pyskill; printf 'requests==2.33.0\n' > "$S/skills/pyskill/requirements.txt"; }
pyfail() { pychanged; XENV="PIPFAIL=1"; }
venvfail() { pychanged; XENV="VENVFAIL=1"; }
leftover() { pre pyskill; mv "$C/pydeps/pyskill" "$C/pydeps/pyskill.old"; mkdir -p "$C/pydeps/pyskill/half"; }
nomachine() { rm -f "$C/machine.yaml"; }
# npm packages kit does not install, and ones it does (an alias, an override pointing at a dependency, a v1 lock, your registry)
npmbad() {
    skill npmgit package.json '{"name": "g", "dependencies": {"left-pad": "1.3.0"}, "optionalDependencies": {"tool": "github:someone/tool"}}'
    skill npmlock package.json '{"name": "l", "dependencies": {"tool": "^1.0.0"}}' package-lock.json '{"lockfileVersion": 3, "packages": {"": {}, "node_modules/tool": {"version": "1.0.0", "resolved": "git+ssh://git@git.example.org/someone/tool.git#abc", "integrity": "sha512-x"}}}'
    skill npmreg package.json '{"name": "r", "dependencies": {"tool": "^1.0.0"}}' package-lock.json '{"lockfileVersion": 3, "packages": {"": {}, "node_modules/tool": {"version": "1.0.0", "resolved": "https://npm.example.com/r/tool/-/tool-1.0.0.tgz", "integrity": "sha512-x"}}}'
    skill npmlink package.json '{"name": "k", "dependencies": {"tool": "1"}}' package-lock.json '{"lockfileVersion": 2, "packages": {"": {}, "node_modules/tool": {"link": true, "resolved": "../tool"}}, "dependencies": {"tool": {"version": "file:../tool"}}}'
    skill npmint package.json '{"name": "i", "dependencies": {"tool": "1"}}' package-lock.json '{"lockfileVersion": 3, "packages": {"node_modules/tool": {"resolved": "https://registry.npmjs.org/tool/-/tool-1.0.0.tgz", "integrity": "md5-x"}}}'
    skill npmv1 package.json '{"name": "v", "dependencies": {"a": "~1.2"}}' package-lock.json '{"lockfileVersion": 1, "dependencies": {"a": {"version": "1.2.3", "resolved": "https://registry.npmjs.org/a/-/a-1.2.3.tgz", "integrity": "sha1-x", "dependencies": {"b": {"version": "2.0.0", "resolved": "https://registry.npmjs.org/b/-/b-2.0.0.tgz", "integrity": "sha512-y"}, "c": {"bundled": true}}}}}'
    skill npmv1bad package.json '{"name": "v", "dependencies": {"a": "1"}}' package-lock.json '{"lockfileVersion": 1, "dependencies": {"a": {"version": "1.2.3", "resolved": "https://registry.npmjs.org/a/-/a-1.2.3.tgz", "integrity": "sha1-x", "dependencies": {"b": {"version": "2.0.0", "resolved": "http://registry.npmjs.org/b/-/b-2.0.0.tgz", "integrity": "sha512-y"}}}}}'
    skill npmover package.json '{"name": "o", "dependencies": {"x": "npm:@s/y@^2", "z": "latest"}, "overrides": {"x": {"q": "$x", "r": "1.0.0 || 2"}}}'
    skill npmoverbad package.json '{"name": "o", "dependencies": {"x": "1"}, "overrides": {"x": {"q": "file:../q"}}}'
    skill npmalias package.json '{"name": "a", "dependencies": {"x": "npm:.hidden@1"}}'
    skill npmpeer package.json '{"name": "p", "dependencies": {"x": "1"}, "peerDependencies": {"y": "https://x.example/y.tgz"}}'
    skill npmodd package.json '{"name": "o", "dependencies": {"x": {"version": "1"}}}'
    skill npmws package.json '{"name": "w", "dependencies": {"x": "1"}, "workspaces": ["../../elsewhere/*"]}'
    skill npmdev package.json '{"name": "d", "dependencies": {"x": "1"}, "devDependencies": {"y": "file:../y"}}'
    skill npmjson package.json "$PJSON" package-lock.json '{"lockfileVersion": 3, "packages": {'
}
npmrc() { npmbad; printf 'registry=https://npm.example.com/r\r\n' > "$H/.npmrc"; }
# requirements kit does not take
pybad() { skill pybad requirements.txt 'requests
--index-url http://elsewhere.invalid/'; skill pymark requirements.txt 'requests ; python_version >= "3.8" --config-settings=x=y'
    skill pyurl requirements.txt 'x @ https://x.example/x.whl'; skill pyext requirements.txt 'a[b'; skill pyver requirements.txt 'a==1,'; skill pyname requirements.txt 'a.'; }
# the lock: busy (KIT_LOCK_WAIT 3 s), left by a killed kit (older than 10 minutes), KIT_LOCKED (a kit that holds it already)
busy() { mkdir -p "$C/sync.lock"; XENV="KIT_LOCK_WAIT=3"; }
stale() { mkdir -p "$C/sync.lock"; touch -t 202001010000 "$C/sync.lock"; }
held() { mkdir -p "$C/sync.lock"; XENV="KIT_LOCKED=1"; }
sig() { SIG=1; XENV="SLEEPER=1"; }
pysig() { pre pyskill; printf 'requests==2.33.0\n' > "$S/skills/pyskill/requirements.txt"; SIG=1; XENV="SLEEPER=1"; }
# MCP packages: npm (npx PKG@VERSION), pip (uvx PKG==VERSION), none, a bad npx option, no version
mcps() { mcp mnpm 'command: npx
args: [-y, mcp-thing@1.2.3]'; mcp mpip 'command: uvx
args: [mcp-py==0.4.1]'; mcp mnone 'command: some-server'; mcp mbad 'command: npx
args: [--foo, mcp-thing@1.2.3]'; mcp mnover 'command: npx
args: [-y, mcp-thing]'; }
mcpagain() { mcps; pre mcp mnpm; }
mcpnobin() { mcps; XENV="NOBIN=1"; }
mcpfail() { mcps; XENV="FAIL=npm"; }
mcpdry() { mcps; XENV="KIT_DRY_RUN=1"; }
mcpnomachine() { mcps; nomachine; }
# what bash reads its own way: given back to it
oddwait() { XENV="KIT_LOCK_WAIT=x"; }
oddcd() { XENV="CDPATH=/tmp"; }
oddname() { skill 15 package.json "$PJSON"; }
odddir() { printf '%s\n' "$P/a\\b" >> "$C/dirs"; }
oddpy() { skill pyodd requirements.txt "$(printf 'requests # caf\351')"; }
oddyaml() { printf 'sources: [x\n' > "$C/machine.yaml"; }
oddmcp() { mcp modd 'command: npx
args: [-y, mcp-thing@1.2.3'; }

dcase d_npm none install-deps packed
dcase d_npm_skill none install-deps skill packed
dcase d_npm_q quiet install-deps packed
dcase d_npm_dry dry install-deps packed
dcase d_npm_again again install-deps packed
dcase d_npm_changed changed install-deps packed
dcase d_nolock none install-deps nolock
dcase d_npm_fail fail install-deps packed
dcase d_nonpm nonpm install-deps packed
dcase d_pip none install-deps pyskill
dcase d_pip_dry dry install-deps pyskill
dcase d_pip_again pyagain install-deps pyskill
dcase d_pip_changed pychanged install-deps pyskill
dcase d_pip_fail pyfail install-deps pyskill pip
dcase d_venv_fail venvfail install-deps pyskill
dcase d_leftover leftover install-deps pyskill
dcase d_nopy nopy install-deps pyskill
dcase d_both none install-deps both
dcase d_both_npm none install-deps both npm
dcase d_both_pip none install-deps both pip
dcase d_both_dry dry install-deps both
dcase d_none none install-deps drawer
dcase d_pyown none install-deps pyown
dcase d_nodemod none install-deps nodemod
dcase d_notfound none install-deps nosuch
dcase d_nomachine nomachine install-deps packed
for c in npmgit npmlock npmreg npmlink npmint npmv1 npmv1bad npmover npmoverbad npmalias npmpeer npmodd npmjson npmws npmdev; do dcase "d_$c" npmbad install-deps "$c"; done
dcase d_npmrc npmrc install-deps npmreg
for c in pybad pymark pyurl pyext pyver pyname; do dcase "d_$c" pybad install-deps "$c"; done
dcase u_none none install-deps
dcase u_npm none install-deps npm
dcase u_two none install-deps packed npm pip
dcase u_opt none install-deps -x
dcase u_empty none install-deps ""
dcase u_names none install-deps packed nolock
dcase u_badname none install-deps ../../x
dcase m_badname mcps install-deps mcp Bad.Name
dcase u_skill none install-deps skill
dcase u_mcp none install-deps mcp
dcase u_mcp3 none install-deps mcp a b
dcase u_mcp_npm none install-deps mcp npm
dcase u_hook busy install-deps --hook
dcase l_busy busy install-deps packed
dcase l_stale stale install-deps packed
dcase l_held held install-deps packed
dcase s_npm sig install-deps packed
dcase s_pip pysig install-deps pyskill
dcase m_npm mcps install-deps mcp mnpm
dcase m_npm_again mcpagain install-deps mcp mnpm
dcase m_pip mcps install-deps mcp mpip
dcase m_none mcps install-deps mcp mnone
dcase m_bad mcps install-deps mcp mbad
dcase m_nover mcps install-deps mcp mnover
dcase m_notfound mcps install-deps mcp nosuch
dcase m_nobin mcpnobin install-deps mcp mnpm
dcase m_fail mcpfail install-deps mcp mnpm
dcase m_dry mcpdry install-deps mcp mpip
dcase m_nomachine mcpnomachine install-deps mcp mnpm
dcase o_wait oddwait install-deps packed
dcase o_cdpath oddcd install-deps packed
dcase o_name oddname install-deps 15
dcase o_dir odddir install-deps packed
dcase o_py oddpy install-deps pyodd
dcase o_yaml oddyaml install-deps packed
dcase o_mcp oddmcp install-deps mcp modd
rf() { sed -n "/^== files/,/^== CLAUDE.md/p" "$R/$1-rs"; }   # (the files only)
check "kit install-deps: kit-rs the same as bash in all $n_case cases (words, exit code, npm and pip run and where, kit's stores, the copies' links, the lock, CLAUDE.md, kit sync's part after it)" '[ -z "$bad" ]'
check "kit install-deps by kit-rs: npm ci (a lock) or npm install in a folder next to kit's store, swapped in; each copy kit put linked, but one changed by hand or of another version; the python line for a venv" '
    r d_npm | grep -q "^npm ci --ignore-scripts --omit=dev --no-audit --no-fund @ $P/home/.config/agentkit/deps/packed.new.XXXXXX$" && r d_npm | grep -qxF "home/.claude/skills/packed/node_modules -> $C/deps/packed/node_modules" &&
    r d_npm | grep -qxF "home/.agents/skills/packed/node_modules -> $C/deps/packed/node_modules" && r d_npm | grep -qxF "proj/.claude/skills/packed/node_modules -> $C/deps/packed/node_modules" &&
    r d_nolock | grep -q "^npm install " && r d_nolock | grep -qxF "home/.claude/skills/nolock/node_modules/" && ! r d_nolock | grep -q "agents/skills/nolock/node_modules" &&
    r d_pip | grep -qxF "home/.claude/skills/pyskill/.venv -> $C/pydeps/pyskill/venv" && r d_pip | grep -qF ".venv/bin/python" && r d_npm_again | grep -qxF "kit：packed 的 npm 套件已經裝好了" && ! r d_npm_again | grep -q "^npm "'
check "kit install-deps by kit-rs: each way stops with its words, exit 1, nothing half made, no lock left" '
    ( for c in d_npm_fail d_nonpm d_pip_fail d_venv_fail d_nopy d_notfound d_nomachine d_npmgit d_npmlock d_npmreg d_npmlink d_npmint d_npmv1bad d_npmoverbad d_npmalias d_npmpeer d_npmodd d_npmjson d_npmws d_npmdev d_pybad d_pymark d_pyurl d_pyext d_pyver d_pyname u_none u_npm u_two u_opt u_empty u_names u_badname m_badname m_bad m_nover m_notfound m_nobin m_fail; do
        r $c | grep -q "^== rc 1" && ! rf $c | grep -qE "\.(new|old)|kit-mcp\.|sync\.lock" || { echo "  $c"; exit 1; }; done ) && r u_hook | grep -q "^== rc 1" && r l_busy | grep -q "^== rc 1" &&
    r d_pip_fail | grep -qF "裝套件失敗（上面是 pip 說的原因" && r d_pip_fail | grep -q "pydeps/pyskill/.kit-src/requirements.txt" && r d_npmjson | grep -qF "package-lock.json: 讀不懂" &&
    r d_npmgit | grep -qF "optionalDependencies.tool = github:someone/tool" && r u_badname | grep -qF "kit: 名字只能用小寫英文、數字和 -：../../x" && r m_badname | grep -qF "kit: 名字只能用小寫英文、數字和 -：Bad.Name" && r d_npmws | grep -qF "package.json: workspaces.1 = ../../elsewhere/*" && r d_npmdev | grep -qF "package.json: devDependencies.y = file:../y" && r d_npmlink | grep -qF "node_modules/tool: link" && r d_npmint | grep -qF "沒有 integrity" &&
    r d_npmv1bad | grep -qF "node_modules/a/node_modules/b: resolved http://registry" && r d_pymark | grep -qF "第 1: requests ;" && r l_busy | grep -qF "kit: 等另一個 kit 跑完…"'
check "kit install-deps by kit-rs: registry versions, an alias, an override to a dependency, a v1 lock, your own registry: installed" '
    ( for c in d_npmv1 d_npmover d_npmrc; do r $c | grep -q "^== rc 0" && r $c | grep -q "^npm " || { echo "  $c"; exit 1; }; done )'
check "kit install-deps by kit-rs: stopped (Ctrl-C) while npm or pip runs: exit 130, no half-made folder, the old venv back, no lock left" '
    r s_npm | grep -q "^== rc 130" && ! rf s_npm | grep -qE "packed\.new|sync\.lock|deps/packed" && r s_pip | grep -q "^== rc 130" && ! rf s_pip | grep -qE "pyskill\.old|sync\.lock" && rf s_pip | grep -q "pydeps/pyskill/venv/bin/python"'
check "kit install-deps by kit-rs: --hook takes no lock; one left by a killed kit is taken; KIT_LOCKED: the caller's" '
    r u_hook | grep -qxF "kit: 用法：kit install-deps <skill 名字> [npm|pip]" && r l_stale | grep -q "^== rc 0" && r l_held | grep -q "^== rc 0" && r l_held | grep -qxF "home/.config/agentkit/sync.lock/"'
check "kit install-deps mcp by kit-rs: npm and pip in mcp-deps, already there, nothing to install, then kit sync's part (the installed copy run)" '
    r m_npm | grep -qxF "kit：mcp mnpm 的套件裝好了（mcp-thing 1.2.3）" && r m_npm | grep -q "mcp-deps/mnpm/node_modules/mcp-thing/cli.js" && r m_pip | grep -qxF "kit：mcp mpip 的套件裝好了（mcp-py 0.4.1）" &&
    r m_npm_again | grep -qF "已經裝好了（mcp-thing 1.2.3）" && r m_none | grep -qxF "kit：mcp mnone 不用另外裝套件" && r m_nobin | grep -qF "裝好了，但找不到 mcp-thing 要跑的程式（package.json 的 bin）"'
check "kit install-deps: kit-rs did it, bash only where kit-rs gives it back (KIT_LOCK_WAIT, CDPATH, a name awk reads its own way, a folder with a backslash, a requirements.txt not UTF-8, a yaml error)" '[ "$(grep -c "^deps-odd	" "$FALL")" = 7 ] && [ "$(cut -f1 "$FALL" | sort -u | paste -sd, -)" = "deps-odd" ]'
[ -z "${KIT_RS_LOG:-}" ] || cat "$FALL" >> "$KIT_RS_LOG"
finish
