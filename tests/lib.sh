#!/usr/bin/env bash
# What every section of the bash kit's tests (tests/sh/*.sh) starts from: its own throwaway T and HOME (so your
# real ~/.claude is never touched, and sections can run at the same time), the helpers, the fixture sources and
# the user's own files. Sourced by a section; tests/run.sh runs the sections.
set -u
# Started with Ctrl-C ignored (a background job of a script, `bash tests/run.sh &`, some runners): bash cannot undo
# that for itself or anything it starts, so the Ctrl-C tests would fail without testing kit. Start again with
# Ctrl-C back to normal.
if [ -z "${KIT_TEST_SIGINT:-}" ] && [ "$(python3 -Ic 'import signal; print(signal.getsignal(signal.SIGINT) == signal.SIG_IGN)' 2>/dev/null)" = True ]; then
    export KIT_TEST_SIGINT=1
    exec python3 -Ic 'import os, signal, sys; signal.signal(signal.SIGINT, signal.SIG_DFL); os.execvp(sys.argv[1], sys.argv[1:])' bash "$0" "$@"
fi
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
# a section with gold (tests/gold/<section>): umask 022 before anything is written, so the modes kept there are the same
# wherever it is made or read (home-ci's 0002 gave -rw-rw-r-- where the gold, made under 022, has -rw-r--r--)
[ -z "${KIT_GOLD:-}" ] && [ ! -d "$HERE/gold/$(basename "$0" .sh)" ] || umask 022
KIT="$HERE/../unix/kit"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
T=$(cd "$T" && pwd -P)   # links resolved, as kit names source folders (macOS: /var is /private/var)
export HOME="$T/home"; mkdir -p "$HOME"
# a Codex installed here is not run by the tests (kit asks it with codex app-server whether it trusts kit's hooks):
# this one says it does; tests that need another Codex put theirs first in PATH
if command -v codex >/dev/null 2>&1; then
    mkdir -p "$T/stubcx"; cat > "$T/stubcx/codex" <<'SH'
#!/bin/sh
[ "$1" = app-server ] || exit 0
while IFS= read -r l; do case $l in *'"method":"hooks/list"'*)
  printf '{"id":2,"result":{"data":[{"cwd":"/","hooks":[{"key":"k1","source":"user","pluginId":null,"command":"kit sync --hook","trustStatus":"trusted"},{"key":"k2","source":"user","pluginId":null,"command":"kit handoff-hook","trustStatus":"trusted"},{"key":"k3","source":"user","pluginId":null,"command":"kit codex-guard","trustStatus":"trusted"}]}]}}\n';; esac; done
SH
    chmod +x "$T/stubcx/codex"; export PATH="$T/stubcx:$PATH"
fi
# a Claude installed here: older than kit's MCP plugin wants, so kit keeps the MCP in ~/.claude.json (the tests of the
# plugin have their own claude)
if CL=$(command -v claude 2>/dev/null); then
    mkdir -p "$T/stubcl"; printf '#!/bin/sh\n[ "$1" = --version ] && { echo "1.0.0 (Claude Code)"; exit 0; }\nexec "%s" "$@"\n' "$CL" > "$T/stubcl/claude"
    chmod +x "$T/stubcl/claude"; export PATH="$T/stubcl:$PATH"
fi
# Herdr's hc here is never asked (kit add / rm / sync tell the open agents through it): this one knows of no terminal
mkdir -p "$T/stubhc"; printf '#!/bin/sh\nexit 1\n' > "$T/stubhc/hc"; chmod +x "$T/stubhc/hc"; export PATH="$T/stubhc:$PATH"
unset CLAUDE_CONFIG_DIR AGENTKIT_CONFIG AGENTKIT_SOURCES KIT_GITEA_TOKEN KIT_TAB HC_TERMINAL_ID   # (the caller's Herdr tab: not the tests'; a test that needs one sets its own)
export KIT_TAB_PARENTS=0   # (kit does not take the tab of the Herdr these tests may run in from a parent process)
export KIT_TRANSCRIPT_CHECK=0   # (kit sync --hook does not look at the Claude these tests may run in)
export KIT_PROC_TOP=$$   # (kit's walk up the processes stops here: not at the agent these tests may run in; a test's own fake agent sits below)
export KIT_PUSH_AUTO=0   # (kit task stopcheck --hook does not send the sources these tests change: tests/sh/push-auto.sh turns it on)
pass=0; fail=0
check() { if eval "$2"; then pass=$((pass+1)); else fail=$((fail+1)); echo "FAIL: $1"; check_vals "$2"; fi; }
# a check that failed: the values of the variables it reads, each cut to 400 bytes (t18, #152: CI said FAIL and nothing else)
check_vals() { local v x long=""; for v in $(printf '%s' "$1" | grep -oE '\$\{?[A-Za-z_][A-Za-z0-9_]*' | tr -d '${' | LC_ALL=C sort -u); do
    case $v in pass|fail|PWSH|KIT|HERE|T|TK|W|JA) continue;; esac; x=${!v-<unset>}; [ ${#x} -le 400 ] || long="$long $v"; echo "  \$$v=$(x=${x//$'\n'/⏎}; printf '%s' "${x:0:400}")"; [ ${#x} -le 400 ] || check_full "$v" "$x"; done
    check_diff $long; }
# a value over 400 bytes: the whole of it in a file kept after the run (its T is removed), the path said (t18 #152: #259's value cut)
check_full() { local d="${TMPDIR:-/tmp}"; d="${d%/}/kit-test-vals"; local f; f="$d/${T##*/}-$fail-$1.txt"; mkdir -p "$d" 2>/dev/null && printf '%s\n' "$2" > "$f" && echo "    （完整的值：$f）"; }
# two long values that differ (sh's and kit.ps1's JSON, #151: red on Linux, the first 400 bytes the same): where, 100 bytes of each
check_diff() { local _c1 _c2 _co _cn=0 _cv _cx; while [ $# -ge 2 ] && [ $_cn -lt 3 ]; do _c1=$1; shift; for _c2 in "$@"; do   # (names no check reads)
    printf '%s' "${!_c1}" > "$T/.cd-1"; printf '%s' "${!_c2}" > "$T/.cd-2"
    _co=$(cmp "$T/.cd-1" "$T/.cd-2" 2>/dev/null | awk '{ for (i = 1; i < NF; i++) if ($i == "char" || $i == "byte") { sub(/,$/, "", $(i + 1)); print $(i + 1); exit } }')
    [ -n "$_co" ] && [ "$_co" -gt 20 ] || continue; _cn=$((_cn + 1));   # (apart from the start: two different things, not a pair) echo "  \$$_c1 and \$$_c2 differ at byte $_co:"
    for _cv in 1 2; do _cx=$(tail -c +$((_co > 40 ? _co - 40 : 1)) "$T/.cd-$_cv" | head -c 100); echo "    ${_cx//$'\n'/⏎}"; done
done; done; rm -f "$T/.cd-1" "$T/.cd-2"; }
# sh's and kit.ps1's output, run a few seconds apart: the same but for what is counted from now (minutes over, "N 分鐘前"),
# which a minute's edge between the two runs changes (#151: a different check went red each run on Linux)
tnorm() { LC_ALL=C sed -E 's/"over": [0-9]+/"over": N/g; s/(不到 )?[0-9]+ (分鐘|小時|天)/N \2/g; s/, "level": "[^"]*"//g; s/ \[--level 緊急\|優先\|一般\|不急\]//g; s/\|bounds\|level <值>/|bounds <值>/g; /^set[[:blank:]][^[:blank:]]+[[:blank:]]level$/d
    s/ci 還沒推：next@<repo>（英文字母、數字、\. _ -）；//'; }   # (a card's level (its field, usage, a set line) and --wait ci:next@<repo>: kit-rs's, #355, #152; kit.ps1 has neither)
same() { [ "$(printf '%s' "$1" | tnorm)" = "$(printf '%s' "$2" | tnorm)" ]; }
kit() { "$KIT" "$@"; }
JA="$HERE/../unix/json.awk"
jget() { LC_ALL=C awk -f "$JA" -v get="$2" "$1" 2>/dev/null; }
# kit.ps1 next to unix/kit (found now: some parts run with a PATH of fakes only)
PWSH=$(command -v pwsh 2>/dev/null || true)
# kit.ps1 here (Linux pwsh) compared with kit: kit.ps1's own way, not handed to a kit-rs (Windows' hand-over to kit-rs.exe is
# tested on win-build, tests/ps/win-hands.ps1; here it would be Linux's kit-rs, in kit.ps1's env)
export KIT_PS_RS=off
kps() { "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" "$@"; }
# capped SECS CMD... : CMD, stopped after SECS seconds (then 124)
capped() { local s=$1 p w rc; shift; "$@" & p=$!; { sleep "$s"; kill "$p"; } >/dev/null 2>&1 & w=$!; wait "$p"; rc=$?; { kill "$w"; wait "$w"; } 2>/dev/null; [ $rc -lt 128 ] || rc=124; return $rc; }
# the last line of a section: tests/run.sh adds these up
# (tests/run.sh's KIT_RS_CHECK: kit-rs run next to bash on every read of this section; any difference, a failure here)
finish() { gold_end; if [ -n "${KIT_RS_CHECK:-}" ] && [ -n "${KIT_RS_CHECK_LOG:-}" ]; then RSDIFF=$(grep -A3 '^DIFF' "$KIT_RS_CHECK_LOG" 2>/dev/null | head -n 40)
        check "KIT_RS_CHECK=1: kit-rs the same as bash on every read ($(grep -c '^same' "$KIT_RS_CHECK_LOG" 2>/dev/null) the same)" '[ -z "$RSDIFF" ]'; fi
    echo "kit: $pass passed, $fail failed"; [ $fail -eq 0 ]; }

# ---------- bash's side of a kit-rs comparison, kept (#357) ----------
# A section that compares kit-rs with bash alone runs bash's side as  gold FUNC ARGS...  (FUNC's output; gold @TAG FUNC ...:
# counted as TAG). bash is frozen (#291), so what it printed is kept in tests/gold/<section>/<OS>.txt (FUNC.N: the N-th call;
# this run's T, kit's folder, this machine's name, the user, kit's version and what the section adds to GSUB written @NAME@)
# and read back: bash not run. KIT_GOLD=update: bash run and compared as before, its output kept there with unix/*'s sha256
# (<OS>-kit.txt); KIT_GOLD=live, or no gold for this OS: bash run, nothing kept. unix/kit or its awk changed since: a NOTE
# (gold_end), not a failure: what kit-rs took over no longer follows bash.
GOLD_DIR="$HERE/gold/$(basename "$0" .sh)"; GOS=$(uname -s); GT="$T.gold"; trap 'rm -rf "$T" "$GT"' EXIT   # (GT: not in T, which kit check reads)
case ${KIT_GOLD:-} in update|live) GOLD=$KIT_GOLD;; *) GOLD=live; [ ! -f "$GOLD_DIR/$GOS-kit.txt" ] || GOLD=read;; esac
GSUB=(KIT "$(cd "$HERE/.." && pwd)" T "$T" TB "${T##*/}" H "$(hostname -s 2>/dev/null || uname -n)" U "$(id -un)" VER "$(cat "$HERE/../VERSION" 2>/dev/null)")
# gold_pl norm|den|tree DIR|pack DIR|unpack DIR : stdin with GSUB's values as @NAME@ (norm) or back (den); tree: DIR's files
# and folders, a line each in name order, a file's sha256 of its normalized bytes (diff -r's view: links followed; a pipe:
# x, not opened; gold normalizes the names); pack: DIR's files into one text file (a "@@gold NAME BYTES" line before each;
# a byte not UTF-8 text, CR, \ as \xHH), unpack: back into DIR
# (the host name H: not after a / either, so a host called home leaves /home/ in a path alone; home/t1 still @H@/t1)
gold_pl() { perl -MDigest::SHA=sha256_hex -MFile::Find -e '
    my ($m, $d, @kv) = @ARGV; my @s; binmode STDIN; binmode STDOUT; local $/;
    while (@kv) { my ($n, $v) = splice(@kv, 0, 2); push @s, [$n, $v] if length $v }
    sub nm { my $x = shift; for (@s) { my ($n, $v) = @$_; if ($n eq "H") { $x =~ s/(?<![A-Za-z0-9.\/-])\Q$v\E(?![A-Za-z0-9.-])/\@$n\@/g } elsif ($n =~ /^(U|VER|PID)$/) { $x =~ s/(?<![A-Za-z0-9.-])\Q$v\E(?![A-Za-z0-9.-])/\@$n\@/g } else { $x =~ s/\Q$v\E/\@$n\@/g } } $x }
    if ($m eq "norm") { print nm(scalar <STDIN>) } elsif ($m eq "den") { my $x = <STDIN> // ""; for (@s) { my ($n, $v) = @$_; $x =~ s/\@\Q$n\E\@/$v/g } print $x }
    elsif ($m eq "pack") { my $u = qr/[\x09\x0A\x20-\x5B\x5D-\x7E]|[\xC2-\xDF][\x80-\xBF]|\xE0[\xA0-\xBF][\x80-\xBF]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]{2}|\xED[\x80-\x9F][\x80-\xBF]|\xF0[\x90-\xBF][\x80-\xBF]{2}|[\xF1-\xF3][\x80-\xBF]{3}|\xF4[\x80-\x8F][\x80-\xBF]{2}/;
        opendir(my $h, $d) or die; for my $f (sort { my ($x, $i) = $a =~ /^(.*)\.(\d+)$/; my ($y, $j) = $b =~ /^(.*)\.(\d+)$/; $x cmp $y || $i <=> $j } grep { !/^\./ } readdir $h) {
        open(my $i, "<:raw", "$d/$f") or die; my $c = <$i> // ""; $c =~ s/($u)|(.)/defined $1 ? $1 : sprintf("\\x%02X", ord $2)/gse; print "\@\@gold $f ", length($c), "\n", $c, "\n" } }
    elsif ($m eq "unpack") { my $x = <STDIN> // ""; while ($x =~ /\G\@\@gold (\S+) (\d+)\n/gc) { my ($f, $l) = ($1, $2); my $c = substr($x, pos($x), $l); pos($x) += $l + 1;
        $c =~ s/\\x([0-9A-F]{2})/chr(hex $1)/ge; open(my $o, ">:raw", "$d/$f") or die; print $o $c } }
    else { my @f; find({ no_chdir => 1, wanted => sub { push @f, substr($File::Find::name, length($d) + 1) if $File::Find::name ne $d } }, $d);
        for my $f (sort @f) { my $p = "$d/$f"; if (-d $p) { print "d $f\n" } elsif (-f $p && open(my $h, "<:raw", $p)) { print "f $f ", sha256_hex(nm(scalar <$h> // "")), "\n" } else { print "x $f\n" } } }' "$1" "${2:-}" "${GSUB[@]}"; }
gold() { local _gt=$1 _gn _gf _gr; case $1 in @*) _gt=${1#@}; shift;; esac   # (names of its own: an eval'd FUNC sees the caller's)
    mkdir -p "$GT/new"; _gn=$(( $(cat "$GT/n.$_gt" 2>/dev/null || echo 0) + 1 )); echo "$_gn" > "$GT/n.$_gt"; _gf=$_gt.$_gn
    case $GOLD in
        read) [ -d "$GT/read" ] || { mkdir -p "$GT/read" && gold_pl unpack "$GT/read" < "$GOLD_DIR/$GOS.txt"; }
            if [ -f "$GT/read/$_gf" ]; then gold_pl den < "$GT/read/$_gf"; else echo "(no gold $_gf: KIT_GOLD=update makes it)"; fi;;
        update) "$@" > "$GT/out"; _gr=$?; gold_pl norm < "$GT/out" > "$GT/new/$_gf"; cat "$GT/out"; return $_gr;;
        *) "$@";;
    esac; }
gtree() { gold_pl tree "$1"; }
# gold_commits REPO... : their commits (each one's HEAD and refs, first parents; this run's paths or keys in them) added to GSUB
# as @Cn@, the first 12 as @CSn@, numbered in that order (the same each run)
gold_commits() { local x i=0 cs=(); for x in $(for x; do [ -e "$x/.git" ] || [ -f "$x/HEAD" ] || continue
        git -C "$x" rev-list --first-parent HEAD $(git -C "$x" for-each-ref --format='%(refname)') 2>/dev/null; done | awk '!s[$0]++'); do
        i=$((i + 1)); GSUB+=(C$i "$x"); cs+=(CS$i "${x:0:12}"); done; GSUB+=(${cs[@]+"${cs[@]}"}); }
gold_end() { local s; s=$(cd "$HERE/../unix" && { sha256sum kit json.awk yaml.awk mcp.awk 2>/dev/null || shasum -a 256 kit json.awk yaml.awk mcp.awk; })
    case $GOLD in
        update) [ -n "$(ls "$GT/new" 2>/dev/null)" ] || return 0; mkdir -p "$GOLD_DIR" && gold_pl pack "$GT/new" > "$GOLD_DIR/$GOS.txt" && printf '%s\n' "$s" > "$GOLD_DIR/$GOS-kit.txt" &&
            echo "kit: bash's output kept in ${GOLD_DIR#"$HERE/"}/$GOS.txt ($(ls "$GT/new" | wc -l | tr -d ' ') steps)";;
        read) [ "$s" = "$(cat "$GOLD_DIR/$GOS-kit.txt")" ] || echo "NOTE: ${GOLD_DIR#"$HERE/"}/$GOS.txt was made by another unix/kit (its sha256 in $GOS-kit.txt); bash's output for what kit-rs took over is not followed any more, KIT_GOLD=update tests/run.sh $(basename "$0" .sh) on $GOS makes it again";;
    esac; }

# the kit task sections (tests/sh/task.sh, task2.sh … task12.sh): each starts from this, on cards of its own, so they run at
# the same time: in T, two tabs (t7 dev, t8 qa), a git repo W, a fake hc FHC (its log), tk/tp (kit task in W: sh, kit.ps1), the
# card and JSON key lists
task_setup() {
    cd "$T"
    export TASK_ACTMANY=1000   # the cards here gather many actions; the reminder (#90) has its own check, its own TASK_ACTMANY
    mj() { python3 -c "import json,sys;d=json.load(open(sys.argv[1]));exec(sys.argv[2])" "$@"; }
    at0() { sed -E 's/^  "at": [0-9]+,$/  "at": 0,/'; }
    unset HC_TERMINAL_ID KIT_TAB
    TK="$T/task"; W="$TK/My.Repo"; mkdir -p "$W" "$TK/fakehc" "$TK/conf/tabs/t7" "$TK/conf/tabs/t8"
    git -C "$W" init -q
    printf 'agent\tdev\n' > "$TK/conf/tabs/t7/tab.tsv"; printf 'agent\tqa\n' > "$TK/conf/tabs/t8/tab.tsv"
    FHC="$TK/fakehc"; printf '#!/bin/sh\ncase "$*" in *--help) echo "--ttl"; exit 0;; esac\ncase $1 in ls) cat "$(dirname "$0")/ls.json" 2>/dev/null || echo {}; exit;; esac\nprintf "%%s\\n" "$*" | sed -E "s/ [0-2][0-9]:[0-5][0-9] / /" >> "%s/log"\necho "{\\"queued\\":true}"\n' "$FHC" > "$FHC/hc"; chmod +x "$FHC/hc"; : > "$FHC/log"
    tk() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$KIT" task "$@" ); }
    # (a section that runs tp names PWSH or kps in its own file: CI picks the kit.ps1-compare sections by that word)
    tp() { ( cd "$W" && AGENTKIT_CONFIG="$TK/conf" "$PWSH" -NoProfile -File "$HERE/../windows/kit.ps1" task "$@" ); }
    TD="$TK/conf/notes/tasks"
    CARD='["id","title","channel","state","level","agents","tabs","since","at","last","said","pages","private","asks","acts","meets","asking","shas","stuck","stuck_you","for_you","for_you_why"]'
    MEET='["m","topic","with","open","at","replies","step","members","options","conclusion"]'
    ACT='["k","text","agent","after","done","proof","at","wait","now"]'
    EV='["at","kind","agent","tab","text","extra"]'
}

# ---------- fixture sources ----------
TP="$T/third-party"; TEAM="$T/team"
mkdir -p "$TP/skills/gerrit-workflow" "$TEAM/rules" "$TEAM/skills/gerrit-review" "$TEAM/mcp" "$TEAM/agents"
printf -- '---\nname: gerrit-workflow\ndescription: upstream\n---\nupstream body\n' > "$TP/skills/gerrit-workflow/SKILL.md"
echo "Apache-2.0" > "$TP/skills/gerrit-workflow/LICENSE"
cat > "$TEAM/kit.yaml" <<EOF
name: team
include: [$TP]
allowed_hosts: [gitea.example]
required:
  rules: [security]
  tools:
    deny: [mcp__gerrit__submit_change]
recommended:
  rules:  [coding-style]
  skills: [gerrit-workflow]
EOF
echo "Never paste secrets." > "$TEAM/rules/security.md"
echo "Use 4 spaces." > "$TEAM/rules/coding-style.md"
echo "Only comment, never submit." > "$TEAM/rules/gerrit-flow.md"
printf -- '---\nname: gerrit-review\ndescription: review a change\n---\nhow to review\n' > "$TEAM/skills/gerrit-review/SKILL.md"
cat > "$TEAM/mcp/gerrit.yaml" <<'EOF'
name: gerrit
command: uvx
args: [--index-url, "https://pypi.example/simple", gerrit-mcp-server==1.0]
env:
  GERRIT_CONFIG: ${HOME}/.config/gerrit/gerrit_config.json   # expanded by Claude, not kit
EOF
cat > "$TEAM/agents/gerrit.md" <<'EOF'
---
name: gerrit
description: Gerrit helper
rules:  [gerrit-flow]
skills: [gerrit-review]
mcp:    [gerrit]
tools:
  only: [Read, Grep, Glob]
  deny: [mcp__gerrit__submit_change]
---
You are the Gerrit helper.
EOF

# ---------- the user's own files, which kit must keep ----------
mkdir -p "$HOME/.claude/skills/my-own"
echo "my own skill" > "$HOME/.claude/skills/my-own/SKILL.md"
printf '# My notes\nBe brief.\n' > "$HOME/.claude/CLAUDE.md"
printf '{\n  "model": "opus",\n  "permissions": {\n    "deny": [\n      "Bash(rm -rf:*)"\n    ]\n  }\n}\n' > "$HOME/.claude/settings.json"
printf '{\n  "numStartups": 5,\n  "projects": {\n    "/x": {\n      "note": "中文 \\"q\\""\n    }\n  }\n}' > "$HOME/.claude.json"
chmod 600 "$HOME/.claude.json"; cp -p "$HOME/.claude.json" "$T/claude.json.orig"

# what the sections before it left in the team source, for a section that starts later in the old one-file run
team_later() {
    printf 'team change\nteam change 2\nhook change\nsecond change\n' >> "$TEAM/skills/gerrit-review/SKILL.md"
    mkdir -p "$TEAM/skills/team-build"; printf -- '---\nname: team-build\ndescription: b\n---\nx\n' > "$TEAM/skills/team-build/SKILL.md"
    mkdir -p "$T/extra-src/rules"; echo "Extra rule." > "$T/extra-src/rules/extra-rule.md"
    sed "s#^include: \[\(.*\)\]#include: [\1, ../extra-src]#" "$TEAM/kit.yaml" > "$T/k.tmp" && mv "$T/k.tmp" "$TEAM/kit.yaml"
}
