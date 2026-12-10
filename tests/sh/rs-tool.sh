#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit install-tool in kit-rs (#291, rs/src/tool.rs): cmd_install_tool, tool_file, tool_have, tool_picks, tool_argv ----------
# Each case is set up from nothing twice in the same folders, then run once by bash (KIT_RS=off) and once by kit-rs (unix/kit
# hands it over at its top); stdout, stderr, the exit code, the programs run (fake brew, apt-get, winget, scoop, python3, id,
# uname, xcode-select: each says what it was asked in calls.log, none installs anything real) and the fake programs there
# afterwards compared. PATH: the fakes, then the system's programs but the ones a case fakes or takes away. Every way it stops
# (usage, no recipe, no manager here, every way failing, installed but not found or still too old), each manager, a probe
# that hangs (KIT_PROBE_WAIT), the Mac's install stub; what bash reads its own way left to bash ([tool-odd]). kit-rs built
# here (or $KIT_RS); no cargo: skipped.
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS KIT_RS_CHECK KIT_OS KIT_CLT KIT_PROBE_WAIT KIT_DRY_RUN QUIET KIT_LOCKED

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
case_() {
    local name=$1 setup=$2 side; shift 2
    for side in off "$RS"; do
        rm -rf "$P"; mkdir -p "$P"; XENV=; XOS=linux; XPATH=$SYS; base; $setup
        ( cd "$P" && env HOME="$H" AGENTKIT_CONFIG="$C" AGENTKIT_SOURCES="$H/agentkit" KIT_RS="$side" KIT_RS_LOG="$FALL" LOG="$P/calls.log" FB="$FB" FAIL=_none NOOP= \
            KIT_OS="$XOS" PATH="$FB:$XPATH" $XENV "$KIT" "$@" > "$P/o" 2> "$P/e" < /dev/null; echo $? > "$P/rc" )
        state "$name-$([ "$side" = off ] && echo bash || echo rs)"
    done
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
    for c in still_old installed_missing norecipe badname u_none u_two u_opt u_min u_minbad u_minempty u_empty_last allfail nobrew apt_user winget_fail clt clt_ask; do r $c | grep -q "^== rc 1" || { echo "  $c"; exit 1; }; done &&
    r still_old | grep -qF "還是 16.2.0，不到 18" && r installed_missing | grep -qF "裝完了，但還是找不到 Node.js" && r norecipe | grep -qF "tools/frob.yaml）" &&
    r allfail | grep -qF "每一種裝法都沒有成功（最後是 brew）" && r nobrew_min | grep -qF "請自己裝 Frob 3 以上（linux 的裝法寫在 $S/tools/frob.yaml）" && r clt | grep -qxF "brew install git"'
check "kit install-tool by kit-rs: one way fails, the next; apt as root only; pip; winget for the whole machine when not for the account; scoop" '
    r src | grep -qF "kit: 用 brew 裝失敗" && r src | grep -qxF "kit：Frob 1.2.3 裝好了" && r apt | grep -qxF "apt-get install -y frob" && ! r apt_user | grep -q "^apt-get " &&
    r pip | grep -qxF "python3 -m pip install --user --only-binary=:all: pyfrob" && r pip_up | grep -qF -- "--upgrade pyfrob" &&
    r winget | grep -qF "改成一般安裝：winget install --id Frob.Frob -e --accept-source-agreements" && r winget_up | grep -qxF "winget upgrade --id Frob.Frob -e --accept-source-agreements --accept-package-agreements" &&
    r scoop | grep -qxF "scoop install extras/frob" && [ "$(r badlines | grep -c "^brew ")" = 1 ]'
check "kit install-tool by kit-rs: a probe that hangs is stopped after KIT_PROBE_WAIT (what it said kept), a Mac without the Command Line Tools has no git" '
    r late | grep -qxF "kit：這台已經有 Node.js 20.1.0" && r slow | grep -qxF "brew install node" && r clt_ok | grep -qF "kit：這台已經有 git " && r uname | grep -qxF "brew install frob"'
check "kit install-tool by kit-rs: stopped (TERM) while it installs: exit 130, nothing more said" 'r term | grep -q "^== rc 130" && ! r term | grep -q "用 brew 裝失敗"'
check "kit install-tool: kit-rs did it, bash only where kit-rs gives it back (KIT_PROBE_WAIT, KIT_OS, a yaml error, a program name bash globs or answers itself, past ASCII)" '[ "$(cut -f1 "$FALL" | sort | uniq -c | awk "{ print \$1, \$2 }")" = "8 tool-odd" ]'
[ -z "${KIT_RS_LOG:-}" ] || cat "$FALL" >> "$KIT_RS_LOG"
finish
