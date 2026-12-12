#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# what this section needs that the old one-file run.sh had done before it
cd "$T"
# ---------- install / self-update / uninstall --self ----------
R="$T/clone"; mkdir -p "$R"; cp -R "$HERE/../unix" "$HERE/../templates" "$HERE/../tools" "$HERE/../VERSION" "$R/"
perl -pi -e 's/^KIT_NEEDS_RS=1/KIT_NEEDS_RS=0/' "$R/unix/kit"   # (self-update below goes to versions with no kit-rs; one that needs it: its own check)
( cd "$R" && git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -qm v1 )
U="$T/clone2"; git clone -q "$R" "$U"
touch "$HOME/.bashrc"
out=$(PATH=/usr/bin:/bin sh "$U/unix/install.sh" 2>&1)
check "install puts kit in ~/.local/bin" '[ -x "$HOME/.local/bin/kit" ] && "$HOME/.local/bin/kit" --version | grep -qF "kit $(cat "$HERE/../VERSION")"'
check "install adds PATH once" '[ "$(grep -c "added by agentkit" "$HOME/.bashrc")" = 1 ]'
mkdir -p "$HOME/.local/share/agentkit/herdr/kit-panel" "$HOME/.config/herdr-app/mods/kit"
echo old > "$HOME/.local/share/agentkit/herdr/kit-panel/main.js"
echo old > "$HOME/.config/herdr-app/mods/kit/main.js"; : > "$HOME/.config/herdr-app/mods/kit/.kit-panel"
PATH=/usr/bin:/bin sh "$U/unix/install.sh" >/dev/null 2>&1
check "reinstall does not add PATH twice" '[ "$(grep -c "added by agentkit" "$HOME/.bashrc")" = 1 ]'
check "reinstall removes the panel files kit 0.2 left in its own folder" '[ ! -e "$HOME/.local/share/agentkit/herdr" ] && [ -x "$HOME/.local/share/agentkit/kit" ]'
check "reinstall leaves a panel installed in a screen program alone" '[ "$(cat "$HOME/.config/herdr-app/mods/kit/main.js")" = old ] && [ -f "$HOME/.config/herdr-app/mods/kit/.kit-panel" ]'
rm -rf "$HOME/.config/herdr-app"
check "installed kit works" '"$HOME/.local/bin/kit" init "$TEAM" >/dev/null 2>&1 && grep -q agentkit:begin "$HOME/.claude/CLAUDE.md"'
check "installed kit has the ci template (printed by kit-rs, not here: this kit is another commit's)" 'cmp -s "$HOME/.local/share/agentkit/templates/gitea-kit-check.yaml" "$R/templates/gitea-kit-check.yaml"'
( cd "$R" && echo 0.1.1 > VERSION && git -c user.name=t -c user.email=t@t commit -qam v2 )
v1=$(git -C "$U" rev-parse HEAD); UP=$(git -C "$U" rev-parse --abbrev-ref '@{u}')
out=$("$HOME/.local/bin/kit" self-update 2>&1)
check "self-update pulls new version" '"$HOME/.local/bin/kit" --version | grep -q "kit 0.1.1"'
check "self-update shows the commit" 'echo "$out" | grep -qF "已更新到 0.1.1（$(git -C "$R" rev-parse --short=12 HEAD)）"'
check "self-update installs upstream's commit (kit 0.31.1); the clone's branch and folder untouched" '[ "$(git -C "$U" rev-parse HEAD)" = "$v1" ] && [ -z "$(git -C "$U" status --porcelain)" ] && [ "$(cat "$HOME/.local/share/agentkit/.rev")" = "$(git -C "$R" rev-parse HEAD)" ] && echo "$out" | grep -qxF "     裝的是 $UP 那一版；本機 clone 比它多 0 個 commit 沒裝"'
echo '# half-done edit' >> "$U/unix/kit"; echo 9.9.9 > "$U/VERSION"
out=$("$HOME/.local/bin/kit" self-update 2>&1)
check "self-update in a clone with uncommitted edits installs what is committed" '"$HOME/.local/bin/kit" --version | grep -q "kit 0.1.1" && ! grep -q "half-done edit" "$HOME/.local/share/agentkit/kit" && grep -q "half-done edit" "$U/unix/kit"'
( cd "$U" && git checkout -q -- unix/kit VERSION && echo 9.9.9 > VERSION && git -c user.name=t -c user.email=t@t commit -qam "not pushed yet" )
out=$("$HOME/.local/bin/kit" self-update 2>&1)
check "self-update with nothing new says so; a commit only in the clone (not pushed, CI has not passed it) is not installed, only counted" 'echo "$out" | grep -q "已經是最新" && "$HOME/.local/bin/kit" --version | grep -q "kit 0.1.1" && echo "$out" | grep -qxF "     裝的是 $UP 那一版；本機 clone 比它多 1 個 commit 沒裝"'
out=$("$HOME/.local/bin/kit" status --json 2>/dev/null)
check "status --json: self is the clone kit was installed from (name from its origin) and the commit installed" 'echo "$out" | grep -qxF "  \"self\": {\"name\": \"clone\", \"commit\": \"$(git -C "$R" rev-parse HEAD)\", \"approved\": null},"'
# kit-rs (#291, t1h ①): ~/src/kit-rs.git's kit-rs (CI keeps it there: the public repo takes no executables) built from the
# commit installed, its sha256 the one in its SHA256SUMS (no approvals here); else none, and why
case $(uname -s)-$(uname -m) in Linux-x86_64) RP=linux-x86_64;; Darwin-arm64) RP=darwin-aarch64;; *) RP=;; esac
if [ -n "$RP" ]; then
    KL="$HOME/.local/share/agentkit"; kc=$(cat "$KL/.rev")
    s256() { if command -v sha256sum >/dev/null 2>&1; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi | cut -d' ' -f1; }
    krs() { # krs COMMIT [SHA] : ~/src/kit-rs.git's kit-rs: COMMIT, kit-rs-<this machine> (a script that says COMMIT), SHA256SUMS (its sha256, or SHA)
        local d="$T/krs"; rm -rf "$d"; mkdir -p "$d"; echo "$1" > "$d/COMMIT"
        printf '#!/bin/sh\necho %s\n' "$1" > "$d/kit-rs-$RP"; chmod 755 "$d/kit-rs-$RP"
        printf '%s  kit-rs-%s\n' "${2:-$(s256 "$d/kit-rs-$RP")}" "$RP" > "$d/SHA256SUMS"
        [ -d "$HOME/src/kit-rs.git" ] || git init -q --bare "$HOME/src/kit-rs.git"
        ( cd "$d" && git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -qm kit-rs && git push -q -f "$HOME/src/kit-rs.git" HEAD:refs/heads/kit-rs )
    }
    out=$("$HOME/.local/bin/kit" self-update 2>&1)
    check "self-update, no ~/src/kit-rs.git: none placed, said why" '[ ! -e "$KL/kit-rs" ] && echo "$out" | grep -qF "沒放 kit-rs（這台的 ~/src/kit-rs.git 沒有 kit-rs（CI 還沒放過）），照舊全用 bash"'
    krs "$kc"; out=$("$HOME/.local/bin/kit" self-update 2>&1)
    check "self-update: the kit-rs built from the commit installed, sha256 as SHA256SUMS says: kit-rs next to kit" '[ "$("$KL/kit-rs" --commit)" = "$kc" ] && echo "$out" | grep -qF "kit-rs 放好了（kit-rs-$RP，sha256 對過SHA256SUMS）" && [ ! -e "$KL/kit-rs.new" ]'
    rm -f "$KL/kit-rs"; krs "$kc" 0123456789012345678901234567890123456789012345678901234567890123; out=$("$HOME/.local/bin/kit" self-update 2>&1)
    check "self-update: a kit-rs whose sha256 is not the one in its SHA256SUMS is not placed" '[ ! -e "$KL/kit-rs" ] && [ ! -e "$KL/kit-rs.new" ] && echo "$out" | grep -qF "kit-rs-$RP 的 sha256 " && echo "$out" | grep -qF "跟SHA256SUMS的 012345678901 不一樣"'
    printf '#!/bin/sh\necho old\n' > "$KL/kit-rs"; chmod 755 "$KL/kit-rs"; krs 1111111111111111111111111111111111111111; out=$("$HOME/.local/bin/kit" self-update 2>&1)
    check "self-update: kit-rs built from another commit is not placed, and the one there from before is taken away" '[ ! -e "$KL/kit-rs" ] && echo "$out" | grep -qF "~/src/kit-rs.git 的 kit-rs 是 111111111111 編的，不是這一版"'
    # install.sh run by hand places kit-rs itself (how a kit whose kit-rs broke is mended); --quiet (kit self-update): left to it
    ins() { sh "$U/unix/install.sh" "$@" 2>&1; }
    krs "$kc"; printf '#!/bin/sh\n[ "$1" = --commit ] && { echo %s; exit 0; }\nexit 101\n' "$kc" > "$KL/kit-rs"; chmod 755 "$KL/kit-rs"; b0=$(s256 "$KL/kit-rs")
    ins --quiet --rev "$kc" >/dev/null; q=$(s256 "$KL/kit-rs"); out=$(ins --rev "$kc"); r=$?
    check "install.sh: kit-rs of this commit put there even over one that says the same commit; --quiet leaves it alone" '[ "$q" = "$b0" ] && [ $r = 0 ] && [ "$(s256 "$KL/kit-rs")" = "$(s256 "$T/krs/kit-rs-$RP")" ] && [ -x "$KL/kit-rs" ] && echo "$out" | grep -qF "kit-rs 也放好了（sha256 對過SHA256SUMS）"'
    krs "$v1" 0123456789012345678901234567890123456789012345678901234567890123; b0=$(s256 "$KL/kit-rs"); out=$(ins --rev "$v1"); r=$?
    check "install.sh: a kit-rs whose sha256 is not SHA256SUMS': stopped, kit and kit-rs as they were" '[ $r = 1 ] && [ "$(cat "$KL/.rev")" = "$kc" ] && [ "$(s256 "$KL/kit-rs")" = "$b0" ] && [ ! -e "$KL/kit-rs.new" ] && echo "$out" | grep -qF "的 sha256 跟SHA256SUMS的不一樣，不放。停在這裡，kit 沒有動"'
    krs 1111111111111111111111111111111111111111; echo "$kc" > "$T/krs/COMMIT"; git --git-dir="$HOME/src/kit-rs.git" update-ref -d refs/tags/kit-rs-$kc 2>/dev/null
    ( cd "$T/krs" && git add -A && git -c user.name=t -c user.email=t@t commit -qm other && git push -q -f "$HOME/src/kit-rs.git" HEAD:refs/heads/kit-rs ); out=$(ins --rev "$kc"); r=$?
    check "install.sh: a kit-rs that does not say this commit: stopped" '[ $r = 1 ] && [ "$(s256 "$KL/kit-rs")" = "$b0" ] && echo "$out" | grep -qF "在這台跑不起來，或說它不是這一版。停在這裡"'
    krs 1111111111111111111111111111111111111111; out=$(ins --rev "$kc"); r=$?
    check "install.sh: no kit-rs of this commit: kit installed, why said and which commit there is" '[ $r = 0 ] && [ "$(s256 "$KL/kit-rs")" = "$b0" ] && echo "$out" | grep -qF "沒放 kit-rs（~/src/kit-rs.git 沒有這一版（${kc:0:12}）的；它有的那一版這樣裝：sh unix/install.sh --rev 1111111111111111111111111111111111111111）"'
    krs "$v1"; git --git-dir="$HOME/src/kit-rs.git" tag "kit-rs-$v1" kit-rs; krs "$kc"; out=$(ins --rev "$v1"); r=$?
    check "install.sh --rev an older version: its kit-rs from the tag kit-rs-<commit>" '[ $r = 0 ] && [ "$(cat "$KL/.rev")" = "$v1" ] && [ "$("$KL/kit-rs" --commit)" = "$v1" ]'
    ins --quiet --rev "$kc" >/dev/null; rm -f "$KL/kit-rs"; krs 1111111111111111111111111111111111111111   # (as it was before these)
    # a version whose kit task is kit-rs's only (KIT_NEEDS_RS=1) and no kit-rs of it to place: not gone to, kit as it was, why said
    ( cd "$R" && perl -pi -e 's/^KIT_NEEDS_RS=0/KIT_NEEDS_RS=1/' unix/kit && echo 0.1.2 > VERSION && git -c user.name=t -c user.email=t@t commit -qam "needs kit-rs" ); kn=$(git -C "$R" rev-parse HEAD)
    v=$("$HOME/.local/bin/kit" --version); out=$("$HOME/.local/bin/kit" self-update 2>&1); r=$?
    check "self-update to a version that needs kit-rs, its kit-rs not there: not updated (exit 1), kit as it was, why said" '[ $r = 1 ] && [ "$("$HOME/.local/bin/kit" --version)" = "$v" ] && [ "$(cat "$KL/.rev")" = "$kc" ] && echo "$out" | grep -qF "不更新到 ${kn:0:12}：那一版的 kit task、kit pending 只有新版 kit（kit-rs），可是它的 kit-rs 放不上來（~/src/kit-rs.git 的 kit-rs 是 111111111111 編的，不是這一版）"'
    krs "$kn"; out=$("$HOME/.local/bin/kit" self-update 2>&1)
    check "self-update to a version that needs kit-rs, its kit-rs there: updated, kit-rs placed" '"$HOME/.local/bin/kit" --version | grep -q "kit 0.1.2" && [ "$("$KL/kit-rs" --commit)" = "$kn" ]'
    git -C "$R" reset -q --hard HEAD~1; "$HOME/.local/bin/kit" self-update >/dev/null 2>&1   # (back to 0.1.1, for what follows)
    rm -f "$KL/kit-rs"
fi
sh "$U/unix/install.sh" --quiet --rev nosuch >/dev/null 2>&1; r1=$?; v=$("$HOME/.local/bin/kit" --version)
git -C "$U" branch -q --unset-upstream; out=$("$HOME/.local/bin/kit" self-update 2>&1)
check "install.sh --rev not a commit: refused, kit as it was; self-update without an upstream: the clone's HEAD, said so" '[ $r1 -ne 0 ] && printf "%s" "$v" | grep -qxE "kit 0[.]1[.]1 [(][0-9a-f]{7}[)]" && echo "$out" | grep -qF "現在的分支沒有 upstream，裝的是本機的 HEAD" && "$HOME/.local/bin/kit" --version | grep -q "kit 9.9.9" && [ "$(cat "$HOME/.local/share/agentkit/.rev")" = "$(git -C "$U" rev-parse HEAD)" ]'
# (uninstall is kit-rs's only, #357: the kit-rs built here, said to be of the commit installed)
printf '#!/bin/sh\n[ "$1" = --commit ] && exec cat "%s/.local/share/agentkit/.rev"\nexec "%s" "$@"\n' "$HOME" "$KIT_RS" > "$T/kit-rs-any"; chmod +x "$T/kit-rs-any"
KIT_RS="$T/kit-rs-any" "$HOME/.local/bin/kit" uninstall --self >/dev/null 2>&1
# a new Mac: zsh, no startup files at all
H2="$T/home2"; mkdir -p "$H2"
HOME="$H2" SHELL=/bin/zsh PATH=/usr/bin:/bin sh "$U/unix/install.sh" >/dev/null 2>&1
check "zsh user without rc gets ~/.zshrc" 'grep -q "added by agentkit" "$H2/.zshrc"'
command -v zsh >/dev/null && check "zsh PATH line works" '[ "$(HOME="$H2" PATH=/usr/bin:/bin zsh -c ". \"$H2/.zshrc\"; command -v kit")" = "$H2/.local/bin/kit" ]' || echo "skip: zsh not installed"
H3="$T/home3"; mkdir -p "$H3"
HOME="$H3" SHELL=/bin/bash PATH=/usr/bin:/bin sh "$U/unix/install.sh" >/dev/null 2>&1
if [ "$(uname)" = Darwin ]; then check "mac bash user gets ~/.bash_profile" 'grep -q "added by agentkit" "$H3/.bash_profile"'
else check "linux bash user gets ~/.bashrc" 'grep -q "added by agentkit" "$H3/.bashrc"'; fi
check "uninstall --self removes kit" '[ ! -e "$HOME/.local/bin/kit" ] && [ ! -e "$HOME/.local/share/agentkit" ] && ! grep -q agentkit:begin "$HOME/.claude/CLAUDE.md"'

finish
