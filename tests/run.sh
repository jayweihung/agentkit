#!/usr/bin/env bash
# kit's end-to-end tests, in sections: builds the Rust runner (rs/tests/e2e, cargo test --release --test e2e) and hands it the
# arguments as they are, every section the Rust one (--rs). Each section runs in a throwaway HOME of its own, so your real
# ~/.claude is never touched and several sections run at once.
#   tests/run.sh                    every section (-j N: N at once; the default: one per core)
#   tests/run.sh <section>...       only those (tests/run.sh --list: the sections)
#   tests/run.sh --changed [<base>] the sections that test what changed since <base> (default: where this branch left
#                                   master), uncommitted changes too; tests/sections.txt says which (--list too: only
#                                   name them, one a line, not run; why on stderr)
#   --steps, --keep, --compare: the runner's own (rs/tests/e2e/main.rs)
# The last line is always "kit: N passed, M failed".
# KIT_RS: the kit-rs to test, else KIT_RS_BUILT, else the one cargo builds with the runner (KIT_COMMIT: this commit)
set -u
R=$(cd "$(dirname "$0")/.." && pwd)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then :
elif [ -n "${KIT_RS_BUILT:-}" ] && [ -x "$KIT_RS_BUILT" ]; then export KIT_RS=$KIT_RS_BUILT
else unset KIT_RS; fi
command -v cargo >/dev/null 2>&1 || { echo "kit: 沒有 cargo，編不了測試的 runner（rs/tests/e2e）" >&2; echo "kit: 0 passed, 1 failed"; exit 1; }
# (built, then asked where the runner is: the second, nothing left to build, says it in JSON)
b() { cd "$R/rs" && KIT_COMMIT=$(cat "$R/unix/.rev" 2>/dev/null || git -C "$R" rev-parse HEAD) cargo test --release --test e2e --no-run -q -j 2 "$@"; }
E=$( (b >&2 && b --message-format=json) | sed -n '/"name":"e2e"/s/.*"executable":"\([^"]*\)".*/\1/p' | tail -n 1)
[ -n "$E" ] && [ -x "$E" ] || { echo "kit: 測試的 runner 編不成（rs/tests/e2e）" >&2; echo "kit: 0 passed, 1 failed"; exit 1; }
cd "$R" && exec "$E" --rs "$@"
