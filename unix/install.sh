#!/bin/sh
# Install kit for the current user only (no root needed).
#   sh unix/install.sh            run from inside the git clone
#   sh unix/install.sh --rev <commit>   that commit's files instead (kit self-update: what upstream has, not this clone's HEAD)
# Files go to ~/.local/share/agentkit, the command to ~/.local/bin/kit.
set -eu
QUIET=; REV=
while [ $# -gt 0 ]; do
    case $1 in
        --quiet) QUIET=1; shift;;
        --rev) [ $# -ge 2 ] || { echo "install: --rev 後面要接 commit" >&2; exit 1; }; REV=$2; shift 2;;
        *) shift;;
    esac
done
say() { [ -n "$QUIET" ] || printf '%s\n' "$*"; }

REPO=$(cd "$(dirname "$0")/.." && pwd)
DEST=${AGENTKIT_HOME:-$HOME/.local/share/agentkit}
BIN=$HOME/.local/bin

for t in bash awk git; do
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
for f in kit json.awk yaml.awk mcp.awk; do cp "$SRC/unix/$f" "$DEST/$f.new" && mv "$DEST/$f.new" "$DEST/$f"; done
cp "$SRC/VERSION" "$DEST/VERSION"
mkdir -p "$DEST/templates"
for f in "$SRC"/templates/*; do cp "$f" "$DEST/templates/"; done
rm -rf "$DEST/tools"; mkdir -p "$DEST/tools"; cp "$SRC"/tools/*.yaml "$DEST/tools/"   # how kit installs node, python, git
rm -rf "$DEST/herdr"     # panel files kit 0.2 kept in its own folder (nothing outside it is touched); can go after 0.4.0
printf '%s\n' "$REPO" > "$DEST/.repo"      # where kit self-update pulls from
REV=${REV:-$(git -C "$REPO" rev-parse -q --verify HEAD 2>/dev/null || true)}
if [ -n "$REV" ]; then printf '%s\n' "$REV" > "$DEST/.rev"; else rm -f "$DEST/.rev"; fi   # the commit installed (kit self-update)
chmod 755 "$DEST/kit"
ln -sf "$DEST/kit" "$BIN/kit"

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

say "kit $(cat "$DEST/VERSION") 裝好了。下一步：kit init <團隊來源的網址>"
