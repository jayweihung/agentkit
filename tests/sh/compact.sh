#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
cd "$T"
# ---------- kit.yaml compact: N -> Claude, Codex, omp compact at N% of the window (kit 0.32.2) ----------
# The same steps with unix/kit and kit.ps1. omp is a stub here: omp config set / reset write its config.yml.
mkdir -p "$T/stubomp"; cat > "$T/stubomp/omp" <<'SH'
#!/bin/sh
f="${PI_CODING_AGENT_DIR:-$HOME/.omp/agent}/config.yml"
[ "$1" = config ] || exit 0
case $2 in
    set) mkdir -p "${f%/*}"; printf 'compaction:\n  thresholdPercent: %s\n' "$4" > "$f";;
    reset) rm -f "$f";;
esac
SH
chmod +x "$T/stubomp/omp"; export PATH="$T/stubomp:$PATH"
run() { # run TAG COMMAND
    local tag=$1 k=$2
    S="$T/src-$tag"; H="$T/home-$tag"
    mkdir -p "$S/rules" "$H/.codex" "$H/.omp/agent"; printf 'name: c\ncompact: 60\n' > "$S/kit.yaml"
    (
    export HOME="$H"
    env_of() { jget "$H/.claude/settings.json" env.CLAUDE_AUTOCOMPACT_PCT_OVERRIDE; }
    $k init "$S" >/dev/null 2>&1; $k sync >/dev/null 2>&1
    check "$tag: compact: 60 -> Claude's env, Codex's top-level key, omp's thresholdPercent" '[ "$(env_of)" = "\"60\"" ] && grep -qx "model_post_turn_compact_threshold_percent = 60" "$H/.codex/config.toml" && grep -qx "  thresholdPercent: 60" "$H/.omp/agent/config.yml"'
    sed -i.bak 's/^compact: 60$/compact: 70/' "$S/kit.yaml"; $k sync >/dev/null 2>&1
    check "$tag: compact: 70 -> all three follow" '[ "$(env_of)" = "\"70\"" ] && grep -qx "model_post_turn_compact_threshold_percent = 70" "$H/.codex/config.toml" && grep -qx "  thresholdPercent: 70" "$H/.omp/agent/config.yml"'
    printf 'name: c\n' > "$S/kit.yaml"; $k sync >/dev/null 2>&1
    check "$tag: compact taken out -> kit takes back what it wrote (Claude's env gone, Codex's line, omp reset)" '[ -z "$(env_of)" ] && [ -z "$(jget "$H/.claude/settings.json" env)" ] && ! grep -q model_post_turn "$H/.codex/config.toml" && [ ! -f "$H/.omp/agent/config.yml" ]'
    $k uninstall >/dev/null 2>&1                             # (a fresh start for the next step: your own value)
    printf '{\n  "env": {\n    "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE": "50"\n  }\n}\n' > "$H/.claude/settings.json"
    printf 'name: c\ncompact: 60\n' > "$S/kit.yaml"
    out=$($k init "$S" 2>&1; $k sync 2>&1)
    check "$tag: your own value stays, said once; compact taken out: yours still stays" '[ "$(env_of)" = "\"50\"" ] && [ "$(echo "$out" | grep -cF "CLAUDE_AUTOCOMPACT_PCT_OVERRIDE（50）")" = 1 ] && { printf "name: c\n" > "$S/kit.yaml"; $k sync >/dev/null 2>&1; [ "$(env_of)" = "\"50\"" ]; }'
    echo "$pass $fail" > "$T/sub"
    )
    read pass fail < "$T/sub"
}
run sh kit
[ -z "$PWSH" ] || run ps kps
finish
