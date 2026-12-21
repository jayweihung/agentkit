#!/bin/sh
# Install kit for the current user only (no root needed).
#   sh unix/install.sh            run from inside the git clone
#   sh unix/install.sh --rev <commit>   that commit's files instead (kit self-update: what upstream has, not this clone's HEAD)
#   sh install.sh --repo <clone> ...    of that clone, not the one this file is in (kit self-update runs the new version's own install.sh)
#   sh unix/install.sh --quiet    kit self-update's way to run it: says nothing and leaves kit-rs to kit self-update
# Files go to ~/.local/share/agentkit, kit-rs of the same commit (from ~/src/kit-rs.git) with them; ~/.local/bin/kit links
# to it: kit is kit-rs (#372: a kit whose kit-rs broke is mended by running this again). No kit-rs of this commit: stopped.
set -eu
QUIET=; REV=; REPO=
while [ $# -gt 0 ]; do
    case $1 in
        --quiet) QUIET=1; shift;;
        --rev) [ $# -ge 2 ] || { echo "install: --rev 後面要接 commit" >&2; exit 1; }; REV=$2; shift 2;;
        --repo) [ $# -ge 2 ] || { echo "install: --repo 後面要接 clone 的資料夾" >&2; exit 1; }; REPO=$2; shift 2;;
        *) shift;;
    esac
done
say() { [ -n "$QUIET" ] || printf '%s\n' "$*"; }

REPO=$(cd "${REPO:-$(dirname "$0")/..}" && pwd)
DEST=${AGENTKIT_HOME:-$HOME/.local/share/agentkit}
BIN=$HOME/.local/bin

for t in awk git; do
    command -v "$t" >/dev/null 2>&1 || { echo "install: 找不到 ${t}，請先裝好" >&2; exit 1; }
done
# on a Mac without the developer tools, /usr/bin/git is only a stub that pops up an installer
if [ "$(uname)" = Darwin ] && ! xcode-select -p >/dev/null 2>&1 && [ "$(command -v git)" = /usr/bin/git ]; then
    echo "install: Mac 還沒有 git。請先在終端機打  xcode-select --install  裝好開發者工具，再重跑一次" >&2
    exit 1
fi

mkdir -p "$DEST" "$BIN"
# a clone with uncommitted edits (an agent is working in it, and kit self-update runs here too): install what is committed
SRC=$REPO
if [ -n "$REV" ]; then                     # that commit's files; the clone's folder and branch stay as they are
    REV=$(git -C "$REPO" rev-parse -q --verify "$REV^{commit}") || { echo "install: $REPO 裡找不到 commit $REV" >&2; exit 1; }
    SRC=$(mktemp -d); trap 'rm -rf "$SRC"' EXIT
    git -C "$REPO" archive "$REV" unix VERSION templates tools | tar -x -C "$SRC"
elif [ -n "$(git -C "$REPO" status --porcelain --untracked-files=no 2>/dev/null | head -n 1)" ]; then
    SRC=$(mktemp -d); trap 'rm -rf "$SRC"' EXIT
    git -C "$REPO" archive HEAD unix VERSION templates tools | tar -x -C "$SRC"
    say "install: $REPO 有還沒 commit 的改動，裝的是 commit 過的 $(git -C "$REPO" rev-parse --short=12 HEAD)"
fi
# kit-rs (#291), checked before anything of kit is changed: the one ~/src/kit-rs.git (CI keeps it there) has of this very commit,
# on its kit-rs branch or a version's tag kit-rs-<commit>. Its sha256 has to be the signed approved.txt's (machine.yaml has
# approvals:), else its SHA256SUMS'; then it has to say this commit itself. Wrong, or none of this commit: stopped, kit left
# as it was (a kit-rs of this commit already there, one built by hand: kept). Put there again even when one is there already:
# that one may be what is broken
C=${REV:-$(git -C "$REPO" rev-parse -q --verify HEAD 2>/dev/null || true)}; RS=
stop() { rm -f "$DEST/kit-rs.new"; echo "install: $1。停在這裡，kit 沒有動" >&2; exit 1; }
sum() { if command -v sha256sum >/dev/null 2>&1; then sha256sum; else shasum -a 256; fi | cut -d' ' -f1; }
signed() { # signed NAME : what the approved.txt says of NAME, its signature checked (as kit's read_approvals; no pull)
    case $A in *://*|*@*:*) d=${AGENTKIT_SOURCES:-$HOME/agentkit}/.approvals;; /*|./*|../*) d=$A;; *:*) d=${AGENTKIT_SOURCES:-$HOME/agentkit}/.approvals;; *) d=$A;; esac
    tr -d '\r' < "$d/approved.txt" > "$K/f" 2>/dev/null && tr -d '\r' < "$d/approved.txt.sig" > "$K/f.sig" 2>/dev/null || return 0
    w=$(ssh-keygen -Y find-principals -s "$K/f.sig" -f "$S" 2>/dev/null | head -n 1)
    [ -n "$w" ] && ssh-keygen -Y verify -f "$S" -I "$w" -n agentkit -s "$K/f.sig" < "$K/f" >/dev/null 2>&1 || return 0
    o=$(awk -F'\t' '$1 == "approvals" && $2 == "serial" { print $3; exit }' "$CONF/state.tsv" 2>/dev/null || true)
    awk -v n="$1" -v o="${o:-0}" '$1 == "serial:" && !s { s = $2 } $1 == n && NF == 2 && !v { v = $2 } END { if (s ~ /^[0-9]+$/ && s + 0 >= o + 0) print v }' "$K/f"
}
if [ -z "$QUIET" ] && [ -n "$C" ]; then
    G=$HOME/src/kit-rs.git; CONF=${AGENTKIT_CONFIG:-$HOME/.config/agentkit}; A=; S=; why=; r=
    case $(uname -s)-$(uname -m) in Linux-x86_64) f=kit-rs-linux-x86_64;; Darwin-arm64) f=kit-rs-darwin-aarch64;; *) f=; why="這台（$(uname -s) $(uname -m)）沒有 kit-rs";; esac
    if [ -f "$CONF/machine.yaml" ]; then
        bom=$(printf '\357\273\277')
        # a top-level KEY: VALUE's value as kit reads it (" # comment" off, quotes off; a list, a block, a map: none)
        y() { LC_ALL=C sed "1s/^$bom//" "$CONF/machine.yaml" | LC_ALL=C awk -v k="$1" '{ sub(/\r$/, "") } $0 ~ "^" k "[ \t]*:" { v = substr($0, index($0, ":") + 1); sub(/[ \t]#.*/, "", v); gsub(/^[ \t]+|[ \t]+$/, "", v); q = substr(v, 1, 1); if (length(v) >= 2 && (q == "\"" || q == "'"'"'") && substr(v, length(v), 1) == q) v = substr(v, 2, length(v) - 2); else if (v ~ /^[[{|>&*"'"'"']/) v = ""; print v; exit }'; }
        A=$(y approvals); S=$(y signers)
        # (a key written some way y does not read: indented, quoted, UTF-16: never taken as none)
        [ -n "$A" ] || ! LC_ALL=C tr -d '\000' < "$CONF/machine.yaml" | LC_ALL=C grep -qE '^[^A-Za-z0-9#]*approvals["'"'"']?[[:space:]]*:' || stop "machine.yaml 的 approvals 讀不出值（那一行寫壞了？）"
        # (#370) self_update_approvals: kit itself only from signed versions, the sources as they are (kit self-update's rule)
        [ -n "$A" ] || { A=$(y self_update_approvals); S=$(y self_update_signers)
            for k in self_update_approvals self_update_signers; do
                [ -n "$(y $k)" ] || ! LC_ALL=C tr -d '\000' < "$CONF/machine.yaml" | LC_ALL=C grep -qE "^[^A-Za-z0-9#]*$k[\"']?[[:space:]]*:" || stop "machine.yaml 的 $k 讀不出值（那一行寫壞了？）"
            done; }
    fi
    if [ -z "$why" ]; then
        for x in refs/heads/kit-rs "refs/tags/kit-rs-$C"; do
            [ "$(git --git-dir="$G" show "$x:COMMIT" 2>/dev/null | tr -d '\r')" = "$C" ] && { r=$x; break; }
        done
        if [ -z "$r" ]; then
            b=$(git --git-dir="$G" show refs/heads/kit-rs:COMMIT 2>/dev/null | tr -d '\r' || true)
            if [ -n "$b" ]; then why="~/src/kit-rs.git 沒有這一版（$(printf %.12s "$C")）的；它有的那一版這樣裝：sh unix/install.sh --rev $b"
            else why="這台的 ~/src/kit-rs.git 沒有 kit-rs（CI 還沒放過）"; fi
        fi
    fi
    if [ -n "$r" ]; then
        K=$(mktemp -d)
        if [ -n "$A" ]; then [ "$(signed kit-rs)" != "$C" ] || RS=$(signed "$f"); rec="簽過的核准紀錄"
        else RS=$(git --git-dir="$G" show "$r:SHA256SUMS" 2>/dev/null | awk -v f="$f" '{ sub(/\r$/, "") } $2 == f { print $1; exit }'); rec="SHA256SUMS"; fi
        rm -rf "$K"
        [ -n "$RS" ] || stop "${rec}沒有這一版（$(printf %.12s "$C")）的 ${f}，不放"
        git --git-dir="$G" cat-file blob "$r:$f" > "$DEST/kit-rs.new" 2>/dev/null || stop "~/src/kit-rs.git 裡沒有 $f"
        [ "$(sum < "$DEST/kit-rs.new")" = "$RS" ] || stop "$f 的 sha256 跟${rec}的不一樣，不放"
        chmod 755 "$DEST/kit-rs.new"
        [ "$("$DEST/kit-rs.new" --commit 2>/dev/null)" = "$C" ] || stop "$f 在這台跑不起來，或說它不是這一版"
    fi
fi
[ -n "$RS$QUIET" ] || { [ -n "$C" ] && [ "$("$DEST/kit-rs" --commit 2>/dev/null)" = "$C" ]; } ||
    stop "${why:-不知道是哪個 commit}：沒有 kit-rs，kit 不能用。有 Rust 就自己編：cd $REPO/rs && KIT_COMMIT=$C cargo build --release && mkdir -p $DEST && cp target/release/kit-rs $DEST/，再跑一次"
cp "$SRC/unix/kit-gone.sh" "$DEST/kit-gone.sh"   # (the status line's and Codex's hook when kit cannot run)
cp "$SRC/VERSION" "$DEST/VERSION"
mkdir -p "$DEST/templates"
for f in "$SRC"/templates/*; do cp "$f" "$DEST/templates/"; done
rm -rf "$DEST/tools"; mkdir -p "$DEST/tools"; cp "$SRC"/tools/*.yaml "$DEST/tools/"   # how kit installs node, python, git
rm -rf "$DEST/herdr"     # panel files kit 0.2 kept in its own folder (nothing outside it is touched); can go after 0.4.0
printf '%s\n' "$REPO" > "$DEST/.repo"      # where kit self-update pulls from
REV=${REV:-$(git -C "$REPO" rev-parse -q --verify HEAD 2>/dev/null || true)}
if [ -n "$REV" ]; then printf '%s\n' "$REV" > "$DEST/.rev"; else rm -f "$DEST/.rev"; fi   # the commit installed (kit self-update)
[ -z "$RS" ] || mv -f "$DEST/kit-rs.new" "$DEST/kit-rs"
ln -sf "$DEST/kit-rs" "$BIN/kit"
# an older kit's bash launcher and awk: only now, ~/.local/bin/kit no longer pointing at it (a stop above keeps kit working)
rm -f "$DEST/kit" "$DEST/json.awk" "$DEST/yaml.awk" "$DEST/mcp.awk"

# put ~/.local/bin on PATH if it is not there yet
case ":$PATH:" in
    *":$BIN:"*) ;;
    *)
        line='export PATH="$HOME/.local/bin:$PATH"  # added by agentkit'
        # the startup file the user's login shell really reads must exist
        case "${SHELL:-}" in
            */zsh)  main=$HOME/.zshrc ;;
            */bash) if [ "$(uname)" = Darwin ]; then
                        # a Mac's bash reads the first of these that exists: never make an earlier one (it would hide the others)
                        main=$HOME/.bash_profile
                        for rc in "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile"; do [ -f "$rc" ] && { main=$rc; break; }; done
                    else main=$HOME/.bashrc; fi ;;
            *)      main=$HOME/.profile ;;
        esac
        [ -f "$main" ] || : > "$main"
        for rc in "$HOME/.zshrc" "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile"; do
            [ -f "$rc" ] || continue
            grep -qF '# added by agentkit' "$rc" || printf '\n%s\n' "$line" >> "$rc"
        done
        say "已把 ~/.local/bin 加進 PATH，開新的終端機後生效"
        ;;
esac

if [ -n "$RS" ]; then say "kit-rs 也放好了（sha256 對過${rec}）"; elif [ -n "${why:-}" ]; then say "kit-rs 用這裡已有的這一版（例如自己編的），kit 可以用；~/src/kit-rs.git 沒有可放的：${why}"; fi
say "kit $(cat "$DEST/VERSION") 裝好了。下一步：kit init <團隊來源的網址>"
