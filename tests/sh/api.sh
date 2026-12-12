#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# what this section needs that the old one-file run.sh had done before it
cd "$T"
# ---------- api: the output format programs read ----------
out=$(kit api 2>&1); rc=$?
check "api: one line, major.minor (1.69)" '[ $rc -eq 0 ] && [ "$out" = 1.69 ]'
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

# ---------- kit-rs's own (#291 Windows D2: kit.cmd hands these to kit-rs.exe, no kit.ps1 behind it): what unix/kit says ----------
if [ -n "${KIT_RS:-}" ]; then
    ra=$(sed -n 's/^pub const KIT_API: &str = "\(.*\)";$/\1/p' "$HERE/../rs/src/rest.rs"); ka=$(sed -n 's/^KIT_API=//p' "$KIT")
    pa=$(sed -n "s/^\$script:KitApi = '\(.*\)'.*/\1/p" "$HERE/../windows/kit.ps1")
    check "rs/src/rest.rs's KIT_API, unix/kit's and kit.ps1's the same" '[ -n "$ra" ] && [ "$ra" = "$ka" ] && [ "$ra" = "$pa" ]'
    out=$("$KIT_RS" api 2>&1); rc=$?
    check "kit-rs api: as unix/kit's" '[ $rc -eq 0 ] && [ "$out" = "$(kit api)" ]'
    for w in help -h --help ""; do
        out=$("$KIT_RS" $w 2>&1); rc=$?
        check "kit-rs ${w:-(no word)}: unix/kit's usage, the same bytes" '[ $rc -eq 0 ] && [ "$out" = "$(kit $w 2>&1)" ]'
    done
    printf 'deadbeefcafe0123\n' > "$T/rev"; mkdir -p "$T/lib"; cp "$KIT" "$T/lib/kit"; cp "$HERE/../VERSION" "$T/lib/VERSION"; cp "$T/rev" "$T/lib/.rev"
    out=$(KIT_RS_SH="$T/lib/kit" "$KIT_RS" version 2>&1); rc=$?; out2=$(KIT_RS_SH="$T/lib/kit" "$KIT_RS" --version 2>&1)
    check "kit-rs version, --version: as unix/kit's, the commit's first 7" '[ $rc -eq 0 ] && [ "$out" = "$("$T/lib/kit" version)" ] && [ "$out" = "kit $(cat "$HERE/../VERSION") (deadbee)" ] && [ "$out2" = "$out" ]'
    out=$("$KIT_RS" nosuchcmd 2>&1); rc=$?
    check "kit-rs nosuchcmd: 沒有這個指令, as unix/kit says it, exit 1" '[ $rc -eq 1 ] && [ "$out" = "$(kit nosuchcmd 2>&1)" ] && [ "$out" = "kit: 沒有這個指令：nosuchcmd（打 kit help）" ]'
    out=$("$KIT_RS" office 2>&1); rc=$?; out2=$("$KIT_RS" office bogus --json 2>/dev/null); rc2=$?
    check "kit-rs office, office bogus --json: its usage, as unix/kit's (JSON on stdout too)" '[ $rc -eq 1 ] && [ "$out" = "$(kit office 2>&1)" ] && [ $rc2 -eq 1 ] && [ "$out2" = "$(kit office bogus --json 2>/dev/null)" ]'
fi

finish
