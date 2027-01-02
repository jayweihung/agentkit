#!/bin/bash
# kit's sections that test what changed since the last release (CI_PUSHED, home's), on macOS: BSD date, sed and ps, and
# kit-rs's code that only macOS runs. As the CI's own account, in its sandbox. 0 passed, 10 not run (said why), else red.
# What every section uses changed (most of rs/): the whole suite, once a day only, unless unix/ or a line of rs/src that
# names macOS changed; Linux runs all of it each time. /bin/bash 3.2
set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1
say() { echo "NOTE: $1"; exit "$2"; }
SEC=${KIT_MAC_SEC:-600} b=${CI_PUSHED:-} day=$HOME/.cache/kit-e2e-day K=$PWD/rs/target/release/kit-rs
# left to Linux: rs-win (made-up pastes, nothing in it is the Mac's), and what the sandbox can't run: ps is setuid, which it
# refuses (who is above a process), and a fake server on a port of its own is not among the step's ports (swap takes its from CI_PORT_BASE; nor a
# sandbox in its own: one check of swap's says it is skipped, so what ends GPT's programs (fence.rs, ps_mac.rs) is tried by hand on a Mac)
NOT=" rs-win claude-task context hand list-json mcp mech note open plugins push relaunch review rs-notab signed task2 transcript versions "
# the CI's own accounts only, never on a Mac that is someone's own. Red, not 10: one left out here went untested with no word of
# it. $USER: id can't look a name up in the step's sandbox
case ${USER:-} in qtrel | qtci | qtmt) ;; *) say "不認得的帳號 ${USER:-（空的）}：這裡只給 CI 的帳號跑，新帳號要加進 .ci/mac/kit-test.sh" 1 ;; esac
t0=$(date +%s)
# each step starts with an empty CI_OUT: kit-rs.sh first, so the release still finds its kit-rs there (built already: a copy)
krs() { /bin/bash .ci/mac/kit-rs.sh; }
[ -n "$b" ] && [ "$b" != "$CI_SHA" ] && git merge-base --is-ancestor "$b" HEAD 2>/dev/null || { krs || exit 1; say "找不到上次出版的 commit 可以比，這次沒跑" 10; }
L=$(mktemp -d) || exit 1; trap 'rm -rf "$L"' EXIT
# the system's tools, bash (Homebrew's, if it is there), python3 and the cargo rust.sh names: not the Mac's real claude, codex or omp
mkdir "$L/bin"; for x in bash python3 cargo rustc; do p=$(PATH="${CI_TOOLS:-/usr/local/lib/ci-tools}/rust-1.99.1/bin:/opt/homebrew/bin:$PATH" command -v $x) && ln -s "$p" "$L/bin/$x"; done
E=("HOME=$HOME" "USER=$USER" LANG=en_US.UTF-8 "TMPDIR=$L" "PATH=$L/bin:/usr/bin:/bin:/usr/sbin:/sbin" "KIT_RS=$K" "KIT_COMMIT=$CI_SHA" KIT_TEST_ITEMS=1 "CI_PORT_BASE=${CI_PORT_BASE:-}"
  "CARGO_TARGET_DIR=$HOME/.cache/kit-e2e" CARGO_INCREMENTAL=1 CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=0)
runner() { env -i "${E[@]}" nice -n 10 cargo test --manifest-path rs/Cargo.toml --release --locked --offline --test e2e --no-run -q -j 8 "$@"; }
# both at once (their target folders are apart), and both waited for before anything leaves this script
krs & p=$!; runner; r=$?; wait $p || exit 1
[ $r = 0 ] || say "測試的 runner 在 Mac 編不成" 1
R=$(runner --message-format=json | sed -n '/"name":"e2e"/s/.*"executable":"\([^"]*\)".*/\1/p' | tail -n 1)
[ -x "$R" ] || say "找不到測試的 runner" 1
s=$(env -i "${E[@]}" "$R" --changed "$b" --list 2> "$L/why") || { cat "$L/why"; say "挑不出要跑的段：$(tail -n 1 "$L/why")" 1; }
m=$(echo $s | wc -w); s=$(for x in $s; do [ "${NOT#* $x }" != "$NOT" ] || echo "$x"; done); n=$(echo $s | wc -w | tr -d ' ')
m=$((m - n)) built=$(( $(date +%s) - t0 )); [ $m = 0 ] && m= || m="；另外 $m 段留給 Linux（CI 帳號的沙箱裡跑不了）"
[ "$n" != 0 ] || say "跟 ${b:0:7} 比，沒有要在 Mac 跑的段$m" 0
all=; if grep -q '^every section: ' "$L/why"; then all=1
  if [ "$(cat "$day" 2>/dev/null)" = "$(date +%F)" ] && [ -z "$(git diff --name-only "$b" HEAD -- unix)" ] && ! git diff -U0 "$b" HEAD -- rs/src | grep '^[-+]' | grep -qiE 'macos|darwin'; then
    say "改到每一段都用的，今天在 Mac 跑過整份了，這次留給 Linux（改到 macOS 專用的才再跑）" 10; fi
fi
# in a session of their own (no terminal to write to), stopped after SEC seconds or when this is
perl -MPOSIX=setsid -e 'my $t = shift; my $p = fork; if (!$p) { setsid(); exec @ARGV; exit 127 } my $k = sub { kill "TERM", -$p; sleep 2; kill "KILL", -$p; exit shift }; $SIG{ALRM} = sub { $k->(124) }; $SIG{$_} = sub { $k->(143) } for qw(HUP INT TERM); alarm $t; waitpid $p, 0; exit($? & 127 ? 1 : $? >> 8)' \
  "$SEC" env -i "${E[@]}" nice -n 10 "$R" -j 4 $s > "$L/log" 2>&1; rc=$?; cat "$L/log"; [ $rc = 0 ] || cat "$L/why" # (why each section was picked: app-ci tells a red of this change from the machine's)
f=$(sed -n 's/^FAIL: \[\([a-z0-9-]*\)\].*/\1/p' "$L/log" | sort -u | paste -sd' ' -)
# (out of time: what did not end was tested nowhere that is a Mac, so it is red. A section that ended has its line: name, seconds, word)
if [ $rc = 124 ]; then
  left=; for x in $s; do grep -qE "^  $x +[0-9]+s  " "$L/log" || left="$left $x"; done
  say "${f:+Mac 上紅了：$f；}超過 $SEC 秒停掉，沒跑完的：${left:- （都跑完了，停在收尾）}" 1
fi
[ $rc != 0 ] || [ -z "$all" ] || date +%F > "$day"
say "$n 段、$(sed -nE 's/^kit: ([0-9]+) passed, ([0-9]+) failed.*/\1 個過、\2 個沒過/p' "$L/log" | tail -n 1)${f:+（${f}）}；編 $built 秒，共 $(( $(date +%s) - t0 )) 秒$m" $rc
