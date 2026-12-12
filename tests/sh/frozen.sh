#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- bash frozen (#291): new kit commands go into Rust, not unix/kit or kit.ps1 ----------
# A cmd_ (unix/kit) or Cmd- (kit.ps1) not in tests/bash-frozen.txt is red; adding one there (kept in LC_ALL=C order) is the visible exception.
now=$({ grep -oE "^cmd_[a-z_0-9]+\(\)" "$HERE/../unix/kit" | sed 's/()//'; grep -oE "^function Cmd-[A-Za-z0-9-]+" "$HERE/../windows/kit.ps1" | sed 's/function //'; } | LC_ALL=C sort -u)
new=$(printf '%s\n' "$now" | LC_ALL=C comm -23 - "$HERE/bash-frozen.txt")
check "no new command in bash or kit.ps1 (new ones are written in Rust): ${new:-none}" '[ -z "$new" ]'
# ---------- (#291) a commit that changes unix/kit changes rs/ or tests/rs-todo.txt too: a bash change is in Rust, or said not yet ----------
# Since RS_SINCE (the commits before: checked by hand, aa95333's Rust was in bfeddcf). Fine: only comments, blank lines or the
# KIT_VERSION line; tests/bash-frozen.txt changed (a new command let through); "Rust: 不用" in its message (said here).
RS_SINCE=e195fc1; R="$HERE/.."
if git -C "$R" merge-base --is-ancestor "$RS_SINCE" HEAD 2>/dev/null; then
    bad=""
    for c in $(git -C "$R" rev-list --no-merges "$RS_SINCE..HEAD" -- unix/kit); do
        git -C "$R" diff-tree --no-commit-id --name-only -r "$c" | grep -qE '^(rs/|tests/rs-todo\.txt$|tests/bash-frozen\.txt$)' && continue
        git -C "$R" show --format= -U0 "$c" -- unix/kit | grep -E '^[-+]' | grep -vE '^(\+\+\+|---) ' | grep -vqE '^[-+][[:space:]]*(#|$)|^[-+]KIT_VERSION=' || continue
        if git -C "$R" log -1 --format=%B "$c" | grep -q 'Rust: 不用'; then echo "Rust: 不用：$(git -C "$R" log -1 --format='%h %s' "$c")"; continue; fi
        bad="$bad $(git -C "$R" log -1 --format=%h "$c")"
    done
    check "each commit since $RS_SINCE that changes unix/kit changes rs/ or tests/rs-todo.txt too (or only comments, the version; Rust: 不用 in its message)${bad:+; not:$bad}" '[ -z "$bad" ]'
else echo "unix/kit commits and Rust: not a git checkout with $RS_SINCE in it: not checked"; fi
# ---------- tests/sections.txt: every line has its " : " (one left as "x :", its patterns on the next line: run.sh lost their
# sections, run.ps1 -Changed stopped) ----------
bad=$(grep -nE '^[^[:space:]#]' "$HERE/sections.txt" | grep -v ' : ' | cut -c1-60 | paste -sd';' -)
check "each line of tests/sections.txt that names sections has ' : ' and a pattern after it${bad:+; not: $bad}" '[ -z "$bad" ]'
# ---------- tests/sections.txt: a file of rs/ with a line of its own is used by no other module (main.rs, or another such file), so
# its sections are all that can go red; one that came to be used elsewhere loses its line (then every section runs on Windows) ----------
own=$(grep -oE 'rs/src/[a-z_/]+\.rs' "$HERE/sections.txt" | LC_ALL=C sort -u); bad=""
for f in $own; do
    m=${f##*/}; m=${m%.rs}
    for u in $(grep -rlE "(^|[^a-z_])$m::" "$R/rs/src" --include='*.rs'); do
        u=rs/${u#"$R/rs/"}; [ "$u" = rs/src/main.rs ] || printf '%s\n' "$own" | grep -qxF "$u" || bad="$bad $m<-$u"
    done
done
check "the files of rs/ with a line of their own in tests/sections.txt are used by main.rs alone${bad:+; not:$bad}" '[ -n "$own" ] && [ -z "$bad" ]'
# ---------- no merge left half done: a line of <<<<<<< or >>>>>>> in a file git keeps (rel-062's gold had some, a stack's
# conflict committed as it was: no test reads those lines, so nothing else is red on them)
if git -C "$R" rev-parse --git-dir >/dev/null 2>&1; then
    left=$(git -C "$R" grep -lE '^(<<<<<<<|>>>>>>>)( |$)' -- . ':!tests/sh/frozen.sh' 2>/dev/null | head -n 5 | tr '\n' ' ')
    check "no conflict markers left in the files git keeps${left:+: $left}" '[ -z "$left" ]'
else echo "conflict markers: not a git checkout: not checked"; fi
finish
