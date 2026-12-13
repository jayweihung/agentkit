# kit-gone.sh: Claude's status line and Codex's PreToolUse hook run kit through it (kit sync writes them so):
#   sh kit-gone.sh <kit> statusline     sh kit-gone.sh <kit> codex-guard
# kit as it is; when it cannot run (kit-rs not there, broken, killed): the status line says how to put it back, Codex's
# hook says no where there are tool limits (it cannot check them), else lets the tool run. POSIX sh, beside kit-rs.
"$@"; c=$?
case $2:$c in statusline:0|codex-guard:[012]) exit $c;; esac
L=$(cd "$(dirname "$0")" && pwd); C=${AGENTKIT_CONFIG:-$HOME/.config/agentkit}
repo=$(cat "$L/.repo" 2>/dev/null) || repo=$(cd "$L/.." && pwd)
rev=$(cat "$L/.rev" 2>/dev/null) || rev=HEAD
# (this version's own install.sh, not the clone's: the clone stays as old as it was made)
fix="s=\$(git -C $repo show $rev:unix/install.sh) && sh -c \"\$s\" sh --repo $repo --rev $rev"
case $2 in
    statusline) echo "kit：kit-rs 不能用（結束碼 ${c}），跑 $fix";;
    codex-guard)
        [ -n "${KIT_CODEX_ONLY:-}${KIT_CODEX_DENY:-}" ] || { [ -f "$C/machine.yaml" ] && { [ ! -f "$C/ctx/required-deny.txt" ] || [ -s "$C/ctx/required-deny.txt" ]; }; } || exit 0
        m=$(printf '%s' "kit 不能用（kit-rs 不見了或壞了）：跑  $fix  裝回來；工具限制查不了，先不准" | sed 's/[\\"]/\\&/g')
        printf '{"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": "%s"}}\n' "$m";;
esac
exit 0
