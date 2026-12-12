#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# what this section needs that the old one-file run.sh had done before it
cd "$T"
# ---------- api: the output format programs read ----------
out=$(kit api 2>&1); rc=$?
check "api: one line, major.minor (1.69)" '[ $rc -eq 0 ] && [ "$out" = 1.69 ]'
# kit-rs's own KIT_API (kit-rs.exe has no unix/kit beside it; built from rs/ alone): the same as unix/kit's and kit.ps1's
ra=$(sed -n 's/^pub const KIT_API: &str = "\(.*\)";$/\1/p' "$HERE/../rs/src/tabs.rs"); ka=$(sed -n 's/^KIT_API=//p' "$HERE/../unix/kit")
pa=$(sed -n "s/^.script:KitApi = '\([0-9.]*\)'.*/\1/p" "$HERE/../windows/kit.ps1")   # (its CR LF too)
check "api: rs/src/tabs.rs's KIT_API, unix/kit's and kit.ps1's the same" '[ -n "$ra" ] && [ "$ra" = "$ka" ] && [ "$ra" = "$pa" ]'
if [ -n "$PWSH" ]; then
    out=$(kps api 2>&1); rc=$?
    check "api: kit.ps1 says the same" '[ $rc -eq 0 ] && [ "$out" = 1.69 ]'
fi
# errors of the commands programs read: JSON on stdout, the words on stderr, exit not 0
out=$(AGENTKIT_CONFIG="$T/noconf" kit list --json 2>"$T/err"); rc=$?
check "list --json before kit init: error not_init on stdout, the words on stderr" '[ $rc -ne 0 ] && [ "$out" = "{\"error\": {\"code\": \"not_init\", \"message\": \"還沒設定：先打  kit init <網址或資料夾>\"}}" ] && grep -q "還沒設定" "$T/err"'
out2=$(AGENTKIT_CONFIG="$T/noconf" kit agents --json 2>/dev/null)
out3=$(kit list --json --bad 2>/dev/null)
check "agents --json before kit init: not_init; a wrong option: usage" '[ "$out2" = "$out" ] && echo "$out3" | grep -q "^{\"error\": {\"code\": \"usage\", "'
if [ -n "$PWSH" ]; then
    check "errors as JSON: kit.ps1 prints the same" '[ "$(AGENTKIT_CONFIG="$T/noconf" kps list --json 2>/dev/null)" = "$out" ] && [ "$(AGENTKIT_CONFIG="$T/noconf" kps agents --json 2>/dev/null)" = "$out" ] && [ "$(kps list --json --bad 2>/dev/null)" = "$out3" ]'
fi

# ---------- help ----------
out=$(kit help 2>&1)
check "help: kit api is there" 'echo "$out" | grep -q "^  kit api  "'
check "help: --json --dir is under kit list" 'echo "$out" | grep -A1 "^  kit list" | grep -q -- "--json --dir" && ! echo "$out" | grep -A1 "^  kit agent " | grep -q -- "--json --dir"'

finish
