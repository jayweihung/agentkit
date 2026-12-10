#!/usr/bin/env bash
# End-to-end tests for the bash kit, in sections (tests/sh/<section>.sh). Each section runs in a throwaway HOME of its
# own, so your real ~/.claude is never touched and several sections run at once.
#   tests/run.sh                    every section (-j N: N at once; the default: one per core)
#   tests/run.sh <section>...       only those (tests/run.sh --list: the sections)
#   tests/run.sh --changed [<base>] the sections that test what changed since <base> (default: where this branch left
#                                   master), uncommitted changes too; tests/sections.txt says which (--list too: only
#                                   name them, one a line, not run: app-ci skips its quick step when they are all)
# The last line is always "kit: N passed, M failed".
set -u
HERE=$(cd "$(dirname "$0")" && pwd)

# (inside: one section, its output and "exit-code seconds" in a folder)
if [ "${1:-}" = --one ]; then
    # a section that passed on this same code before (KEEP, set below): its results again, not run (a run stopped half way,
    # rerun: only what had not passed; #314)
    if [ -n "${KIT_TEST_KEEP:-}" ] && [ -f "$KIT_TEST_KEEP/$2.rc" ]; then
        cp "$KIT_TEST_KEEP/$2".* "$3/" 2>/dev/null; printf '  %-12s %5ss  %s\n' "$2" 0 "ok（沿用）"; exit 0
    fi
    case $2 in   # kit-rs (#291), built once below: these sections' reads checked against bash's (KIT_RS_CHECK, a log each)
        task|task[0-9]*|list-json|api) [ -z "${KIT_RS_BUILT:-}" ] || export KIT_RS=$KIT_RS_BUILT KIT_RS_CHECK=1 KIT_RS_CHECK_LOG="$3/$2.rslog";;
        authoring|mcp|push|push-direct|collect|review) [ -z "${KIT_RS_BUILT:-}" ] || export KIT_RS=$KIT_RS_BUILT KIT_RS_CHECK=1 KIT_RS_CHECK_LOG="$3/$2.rslog";;   # (kit check, push, new, collect: check_dirs both ways)
        rs|rs-write|rs-hooks|mech) [ -z "${KIT_RS_BUILT:-}" ] || export KIT_RS=$KIT_RS_BUILT;;
        unsent|push-auto|transcript|hook) [ -z "${KIT_RS_BUILT:-}" ] || export KIT_RS=$KIT_RS_BUILT;;   # (kit list --json: kit-rs gives the one kept, reminds of the sources not sent)   # (task*, mech: kit-rs writes say, act, ...; bash's: rs-write's steps)
    esac
    case $2 in rs|rs-write|rs-hooks|task|task[0-9]*|mech|list-json|api) export KIT_RS_LOG="$3/$2.rsfall";; esac   # (kit-rs's exit 3: its code a line, counted below)
    s=$(date +%s); bash "$HERE/sh/$2.sh" > "$3/$2.out" 2>&1; rc=$?; t=$(( $(date +%s) - s ))
    echo "$rc $t" > "$3/$2.rc"
    r=$(awk '/^kit: [0-9]+ passed, [0-9]+ failed$/ { p = $2; f = $4 } END { if (p == "") print "stopped"; else if (f > 0) print f " failed"; else print "ok" }' "$3/$2.out")
    printf '  %-12s %5ss  %s\n' "$2" "$t" "$r"
    [ -z "${KIT_TEST_KEEP:-}" ] || [ "$r" != ok ] || { mkdir -p "$KIT_TEST_KEEP" && for f in "$3/$2".*; do cp "$f" "$KIT_TEST_KEEP/"; done; }
    exit 0
fi

# the slowest first (measured), so the run is not left waiting on one started last
SLOW="task12 task task4 task9 task6 task5 task11 task10 task2 task3 task7 task8 rs-write dir mcp tools office place context files list-json basics versions push-direct codex-block hook"
all() { ls "$HERE/sh" | sed -n 's/\.sh$//p'; }

# the functions a diff of unix/kit or windows/kit.ps1 touches: each hunk's old lines in the old file, new lines in the
# new one; a function is its "name() {" or "function Name" line to the next "}" at the start of a line (or that line
# alone when its braces close there); a line in none: "" (code outside any function)
HUNKS='
function regions(file, side,   n, name, open, line, o, c) {
    while ((getline line < file) > 0) {
        n++
        if (line ~ /^(function +[A-Za-z][A-Za-z0-9-]*|[A-Za-z_][A-Za-z0-9_]*\(\))/) {
            name = line; sub(/^function +/, "", name); sub(/[^A-Za-z0-9_-].*/, "", name)
            o = gsub(/\{/, "{", line); c = gsub(/\}/, "}", line)
            fn[side, n] = name; open = (o > c); continue
        }
        if (open) { fn[side, n] = name; if (line ~ /^\}/) open = 0 }
    }
    close(file)
}
BEGIN { regions(old, "o"); regions(new, "n") }
/^@@ / {
    split($2, a, ","); s = substr(a[1], 2) + 0; c = (2 in a) ? a[2] + 0 : 1
    for (i = s; i < s + c; i++) print f ":" fn["o", i]
    split($3, a, ","); s = substr(a[1], 2) + 0; c = (2 in a) ? a[2] + 0 : 1
    for (i = s; i < s + c; i++) print f ":" fn["n", i]
}'

# changed BASE: the sections for what changed since BASE, and why (on stderr)
changed() {
    local base=$1 root ks f k why
    root=$(cd "$HERE/.." && pwd)
    if [ -z "$base" ]; then base=$(git -C "$root" merge-base HEAD master 2>/dev/null || git -C "$root" merge-base HEAD origin/master 2>/dev/null) || { echo "--changed: 找不到 master（給一個 <base>）" >&2; return 1; }; fi
    git -C "$root" rev-parse -q --verify "$base^{commit}" >/dev/null || { echo "--changed: 沒有 $base 這個 commit" >&2; return 1; }
    # one key per changed file; per changed function in unix/kit and windows/kit.ps1 ("FILE:" for code outside one)
    ks=$( { git -C "$root" diff --name-only "$base" -- 2>/dev/null; git -C "$root" ls-files --others --exclude-standard 2>/dev/null; } | LC_ALL=C sort -u |
        while IFS= read -r f; do
            if [ "$f" = unix/kit ] || [ "$f" = windows/kit.ps1 ]; then
                git -C "$root" show "$base:$f" > "$O/old" 2>/dev/null || : > "$O/old"
                git -C "$root" diff -U0 "$base" -- "$f" 2>/dev/null | awk -v f="$f" -v old="$O/old" -v new="$root/$f" "$HUNKS" | LC_ALL=C sort -u
            else echo "$f"; fi
        done)
    [ -n "$ks" ] || { echo "--changed: 跟 $base 比沒有改東西" >&2; return 0; }
    printf '%s\n' "$ks" | awk -v all="$(all | tr '\n' ' ')" -v map="$HERE/sections.txt" '
    function glob(p) { gsub(/[.+^$(){}|\[\]]/, "\\\\&", p); gsub(/\*/, ".*", p); gsub(/\?/, ".", p); return "^" p "$" }
    function add(s, why) { if (s in ok && !(s in pick)) { pick[s] = why; order[++np] = s } }
    BEGIN {
        n = split(all, a, " "); for (i = 1; i <= n; i++) ok[a[i]] = 1
        while ((getline l < map) > 0) {
            if (l ~ /^[ \t]*(#|$)/) continue
            if (l !~ /^[ \t]/) { i = index(l, " : "); cur = substr(l, 1, i - 1); l = substr(l, i + 3) }
            m = split(l, w, " "); for (j = 1; j <= m; j++) { pat[++np0] = w[j]; secs[np0] = cur }
        }
    }
    {
        k = $0; hit = 0; sec = ""
        if (k ~ /^tests\/sh\/[^\/]+\.sh$/) { s = k; sub(/^tests\/sh\//, "", s); sub(/\.sh$/, "", s); add(s, k); next }
        if (k ~ /^tests\/(ps\/|lib\.ps1$|run\.ps1$)/) next            # the other suite'"'"'s
        if (k ~ /^tests\/(lib\.sh|run\.sh|sections\.txt)$/ || k ~ /:$/) { everything = everything ? everything : k; next }
        for (i = 1; i <= np0; i++) if (pat[i] != "always" && k ~ glob(pat[i])) { hit = 1; m = split(secs[i], w, " "); for (j = 1; j <= m; j++) if (w[j] != "-") add(w[j], k) }
        if (!hit) everything = everything ? everything : k " (not in tests/sections.txt)"
    }
    END {
        if (everything != "") { print "every section: " everything > "/dev/stderr"; print "ALL"; exit }
        for (i = 1; i <= np0; i++) if (pat[i] == "always") { m = split(secs[i], w, " "); for (j = 1; j <= m; j++) add(w[j], "every change") }
        for (i = 1; i <= np; i++) { print order[i] " <- " pick[order[i]] > "/dev/stderr"; print order[i] }
    }'
}

usage() { sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }
jobs=$(getconf _NPROCESSORS_ONLN 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 4)
sel=""; want_changed=""; base=""; want_list=""
while [ $# -gt 0 ]; do
    case $1 in
        -j) [ $# -ge 2 ] || usage; jobs=$2; shift 2;;
        -j[0-9]*) jobs=${1#-j}; shift;;
        --list) want_list=1; shift;;
        --changed) want_changed=1; shift; case ${1:-} in ""|-*) ;; *) [ -f "$HERE/sh/$1.sh" ] || { base=$1; shift; };; esac;;
        -h|--help|-*) usage;;
        *) [ -f "$HERE/sh/$1.sh" ] || { echo "沒有 $1 這個 section（tests/run.sh --list）" >&2; exit 2; }; sel="$sel $1"; shift;;
    esac
done
case $jobs in ''|*[!0-9]*|0) usage;; esac
[ -z "$want_list" ] || [ -n "$want_changed" ] || { all; exit 0; }
O=$(mktemp -d); trap 'rm -rf "$O"' EXIT
if [ -n "$want_changed" ]; then
    c=$(changed "$base") || exit 2
    case " $c " in *" ALL "*) sel=$(all | tr '\n' ' ');; *) sel="$sel $c";; esac
    [ -z "$want_list" ] || { printf '%s\n' $sel | awk 'NF && !s[$0]++'; exit 0; }
    [ -n "$(echo $sel)" ] || { echo "kit: 0 passed, 0 failed"; exit 0; }
fi
[ -n "$(echo $sel)" ] || sel=$(all | tr '\n' ' ')
# each once, the slowest first
run=$(printf '%s\n' $sel | awk -v slow="$SLOW" 'BEGIN { n = split(slow, w, " ") } { in_sel[$0] = 1; rest[++m] = $0 }
    END { for (i = 1; i <= n; i++) if (w[i] in in_sel && !seen[w[i]]++) print w[i]; for (i = 1; i <= m; i++) if (!seen[rest[i]]++) print rest[i] }')

start=$(date +%s)
# kit-rs (#291), for the sections above that use it: $KIT_RS, else built here once (no cargo, or it did not build: they
# run without it; tests/sh/rs.sh then skips, or tries the build itself and says it failed)
if printf '%s\n' $run | grep -qxE 'task[0-9]*|list-json|api|rs|rs-write|mech'; then
    if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then export KIT_RS_BUILT=$KIT_RS
    elif command -v cargo >/dev/null 2>&1 && ( cd "$HERE/../rs" && KIT_COMMIT=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD) cargo build --release -q -j 2 ); then
        export KIT_RS_BUILT="$HERE/../rs/target/release/kit-rs"; fi
fi
# KEEP (#314): the sections that passed on this very code (git tree, kit-rs or not, pwsh or not) in the last day, under ~/.cache/kit-tests:
# not run again (a CI run stopped half way and rerun goes on where it was). Not with uncommitted changes, nor KIT_TEST_KEEP=off.
case ${KIT_TEST_KEEP:-} in
    off) KIT_TEST_KEEP=;;
    *) KIT_TEST_KEEP=; r=$(cd "$HERE/.." && pwd)
       if t=$(git -C "$r" rev-parse -q --verify 'HEAD^{tree}' 2>/dev/null) && [ -z "$(git -C "$r" status --porcelain --untracked-files=no 2>/dev/null)" ]; then
           k="${XDG_CACHE_HOME:-$HOME/.cache}/kit-tests"; mkdir -p "$k" 2>/dev/null && find "$k" -mindepth 1 -maxdepth 1 -mtime +0 -exec rm -rf {} + 2>/dev/null
           KIT_TEST_KEEP="$k/$t-$([ -n "${KIT_RS_BUILT:-}" ] && echo rs || echo bash)-$(command -v pwsh >/dev/null 2>&1 && echo ps || echo nops)"   # (a section's checks differ with pwsh there: kit.ps1 compared)
       fi;;
esac
export KIT_TEST_KEEP
kept=$(for s in $run; do [ -n "$KIT_TEST_KEEP" ] && [ -f "$KIT_TEST_KEEP/$s.rc" ] && echo "$s"; done | wc -l | tr -d ' ')
echo "kit: $(printf '%s\n' "$run" | wc -l | tr -d ' ') 個 section，同時跑 $jobs 個${KIT_TEST_KEEP:+；同一份程式碼已經過的 $kept 段沿用}"
printf '%s\n' "$run" | xargs -P "$jobs" -I{} bash "$HERE/run.sh" --one {} "$O"

pass=0; fail=0
for s in $run; do
    p=$(awk '/^kit: [0-9]+ passed, [0-9]+ failed$/ { p = $2 } END { print p }' "$O/$s.out" 2>/dev/null)
    f=$(awk '/^kit: [0-9]+ passed, [0-9]+ failed$/ { f = $4 } END { print f }' "$O/$s.out" 2>/dev/null)
    awk -v s="$s" '/^kit: [0-9]+ passed, [0-9]+ failed$/ { next } /^FAIL: / { print "FAIL: [" s "] " substr($0, 7); next } { print "[" s "] " $0 }' "$O/$s.out" 2>/dev/null
    if [ -z "$p" ]; then
        echo "FAIL: [$s] the section stopped before its end (exit $(cut -d' ' -f1 "$O/$s.rc" 2>/dev/null))"; fail=$((fail+1))
    else pass=$((pass+p)); fail=$((fail+f)); fi
done
# kit-rs checked against bash in all those sections (the task ones, list-json, api): enough of it, of each kind (each
# section fails on a difference itself)
RC='task[0-9]*|list-json|api'
if [ -n "${KIT_RS_BUILT:-}" ] && [ "$(printf '%s\n' $run | grep -cxE "$RC")" = "$(all | grep -cxE "$RC")" ]; then
    L="$O/rs-check.log"; for s in $(all | grep -xE "$RC"); do cat "$O/$s.rslog"; done > "$L" 2>/dev/null
    ns=$(grep -c '^same' "$L"); nf=$(grep -c '^DIFF' "$L")
    echo "kit-rs: task*, list-json, api with KIT_RS_CHECK=1: $ns the same, $nf not ($(grep -o '^same.kit [a-z]* [a-z-]*' "$L" | sort | uniq -c | awk '{ printf "%s%s %s %s", (n++ ? ", " : ""), $1, $4, $5 }'))"
    if [ "$ns" -gt 20 ] && grep -q "^same.kit task show" "$L" && grep -q "^same.kit pending --json" "$L" && grep -q "^same.kit task list --status" "$L"; then pass=$((pass+1))
    else echo "FAIL: [run] kit-rs checked against bash too few times, or not on task show, pending --json, task list --status ($ns the same)"; fail=$((fail+1)); fi
fi
# kit-rs's fallbacks to bash (exit 3, KIT_RS_LOG: "code TAB command"): each code a [code] line of tests/rs-todo.txt, and each
# [code] line fell back at least once (none: it is done in Rust, the line goes) (#291)
RF='rs|rs-write|task[0-9]*|list-json|api'
if [ -n "${KIT_RS_BUILT:-}" ] && [ "$(printf '%s\n' $run | grep -cxE "$RF")" = "$(all | grep -cxE "$RF")" ]; then
    F="$O/rs-fallback.log"; cat "$O"/*.rsfall > "$F" 2>/dev/null; TD="$HERE/rs-todo.txt"
    echo "kit-rs: 退給 bash 的 $(cut -f1 "$F" | sort -u | grep -c .) 種：$(cut -f1 "$F" | sort | uniq -c | awk '{ printf "%s%s %s 次", (n++ ? "、" : ""), $2, $1 }')"
    nt=$(cut -f1 "$F" | sort -u | while read -r c; do grep -q "^\[$c\] " "$TD" || echo "$c"; done | paste -sd' ' -)
    ng=$(sed -n 's/^\[\([a-z0-9-]*\)\] .*/\1/p' "$TD" | sort -u | while read -r c; do grep -q "^$c	" "$F" || echo "$c"; done | paste -sd' ' -)
    if [ -z "$nt$ng" ]; then pass=$((pass+1))
    else echo "FAIL: [run] kit-rs fallbacks and tests/rs-todo.txt: ${nt:+not in rs-todo: $nt}${nt:+${ng:+; }}${ng:+in rs-todo, never fell back (done in Rust: take the line out): $ng}"; fail=$((fail+1)); fi
fi
echo "slowest: $(for s in $run; do echo "$(cut -d' ' -f2 "$O/$s.rc" 2>/dev/null) $s"; done | sort -rn | head -n 5 | awk '{ printf "%s%s %ss", (NR > 1 ? ", " : ""), $2, $1 }'); all: $(( $(date +%s) - start ))s"
echo "kit: $pass passed, $fail failed"
[ $fail -eq 0 ]
