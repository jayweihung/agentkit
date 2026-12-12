#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- bash frozen (#291): new kit commands go into Rust, not unix/kit or kit.ps1 ----------
# A cmd_ (unix/kit) or Cmd- (kit.ps1) not in tests/bash-frozen.txt is red; adding one there (kept in LC_ALL=C order) is the visible exception.
now=$({ grep -oE "^cmd_[a-z_0-9]+\(\)" "$HERE/../unix/kit" | sed 's/()//'; grep -oE "^function Cmd-[A-Za-z0-9-]+" "$HERE/../windows/kit.ps1" | sed 's/function //'; } | LC_ALL=C sort -u)
new=$(printf '%s\n' "$now" | LC_ALL=C comm -23 - "$HERE/bash-frozen.txt")
check "no new command in bash or kit.ps1 (new ones are written in Rust): ${new:-none}" '[ -z "$new" ]'
# ---------- unix/kit only starts kit-rs (#357): nothing of kit comes back into bash ----------
n=$(grep -cvE '^[[:space:]]*(#|$)' "$HERE/../unix/kit")
check "unix/kit only starts kit-rs: $n lines of code (at most 60)" '[ "$n" -le 60 ]'
R="$HERE/.."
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
