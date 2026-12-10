#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- bash frozen (#291): new kit commands go into Rust, not unix/kit or kit.ps1 ----------
# A cmd_ (unix/kit) or Cmd- (kit.ps1) not in tests/bash-frozen.txt is red; adding one there (kept in LC_ALL=C order) is the visible exception.
now=$({ grep -oE "^cmd_[a-z_0-9]+\(\)" "$HERE/../unix/kit" | sed 's/()//'; grep -oE "^function Cmd-[A-Za-z0-9-]+" "$HERE/../windows/kit.ps1" | sed 's/function //'; } | LC_ALL=C sort -u)
new=$(printf '%s\n' "$now" | LC_ALL=C comm -23 - "$HERE/bash-frozen.txt")
check "no new command in bash or kit.ps1 (new ones are written in Rust): ${new:-none}" '[ -z "$new" ]'
finish
