#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit-rs.exe's own (#291 Windows D1), checked here where the whole repo is (CI builds kit-rs from rs/ alone) ----------
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS
# kit-rs's own KIT_API (kit-rs.exe has no unix/kit beside it): the same as unix/kit's and kit.ps1's
ra=$(sed -n 's/^pub const KIT_API: &str = "\(.*\)";$/\1/p' "$RSD/src/tabs.rs"); ka=$(sed -n 's/^KIT_API=//p' "$HERE/../unix/kit")
pa=$(sed -n "s/^.script:KitApi = '\([0-9.]*\)'.*/\1/p" "$HERE/../windows/kit.ps1")   # (its CR LF too)
check "rs/src/tabs.rs's KIT_API, unix/kit's and kit.ps1's the same" '[ -n "$ra" ] && [ "$ra" = "$ka" ] && [ "$ra" = "$pa" ]'
# ---------- kit new mcp --config without awk (kit-rs.exe: mcp.rs's paste, kit-rs mcp-paste) gives unix/mcp.awk's lines ----------
# made-up pastes (json: kit-rs json-awk's leaves; cmd; toml), names and pins, half of them well formed; each against awk
MA="$HERE/../unix/mcp.awk"; MP="$T/paste"; mkdir -p "$MP"; RANDOM=4242; pn=0; pd=0; py=0; px=0; pw=0
pk() { local a=("$@"); R=${a[RANDOM % ${#a[@]}]}; }   # (R: one of them; not in a $( ): RANDOM goes on here)
PJF=('"command": "npx"' '"command": "uvx"' '"command": ["npx", "-y", "x@^1"]' '"args": ["-y", "@scope/srv@^1.2", "--api-key", "AbC123xyzQwErTy12345XX"]'
    '"args": ["--from", "srv[x]==1.0", "srv"]' '"args": []' '"args": [null, 5, true, {"a": 1}]' '"env": {"API_KEY": "sk-abcdefgh12345", "bad key": "1", "B": "${X:-ghp_abcdefgh12345678}"}'
    '"headers": {"Authorization": "Bearer abc", "Cookie": "c=1", "X-Token": "zz"}' '"type": "http"' '"type": "bogus"' '"transport": "streamable-http"'
    '"url": "https://u:pw@h.io/a?token=AbC123xyzQwErTy12345&b=1#f"' '"serverUrl": "https://h/x"' '"disabled": true' '"description": "it'"'"'s \"q\" \\ x"'
    '"timeout": 5' '"x": {"a": 1}' '"env": {"N": "a\nb"}' '"description": "\u00e9\ud83d\ude00"' '"command": "C:\\bin\\NPX.CMD"' '"env": {}')
PT=(claude claude codex mcp mcp add add add-json -- -e --env FOO=bar API_KEY=sk-abcdefgh12345 -H --header '"Authorization: Bearer abc"' '"X-Api-Key: zzz"' -t --transport http sse stdio weird
    -s user --scope=project --client-id cid --client-secret --url 'https://h.io/mcp?token=AbC123xyzQwErTy12345' --bearer-token-env-var TOK npx -y '@scope/pkg@^1.2' pkg@latest uvx --from
    'srv[cli]==1.0' srv@2 node x.js "'quoted arg'" '"dq $HOME x"' '$env:PATH' '%APPDATA%' '${X:-y}' '$(rm)' 'a;b' '`x`' '\ ' my-srv My_Srv 'https://u:pw@h.io/x' --api-key
    AbC123xyzQwErTy12345XX 'C:\bin\claude.exe' /usr/bin/codex '$' '>' --weird --env=A=1 '"--header=X: y"' --transport=sse -p '--package=@a/b@1.2.3' '"unclosed' "'unclosed" '"a\"b"' 'x$' '$9')
PTL=('[mcp_servers.x]' '[mcp_servers."y z"]' 'command = "npx"' 'args = ["-y", "pkg@1.0.0", '"'x'"']' 'args = ["--api-key", "AbC123xyzQwErTy12345XX"]' 'env = { API_KEY = "sk-abcdefgh12345", B = "1" }'
    'url = "https://h/x"' 'env_vars = ["A", "B"]' 'http_headers = { Authorization = "Bearer x" }' 'env_http_headers = { X = "Y" }' 'bearer_token_env_var = "T"' 'enabled = false' 'startup_timeout_sec = 10'
    'mcp_servers.z.command = "uvx"' 'mcp_servers.z.args = ["srv==1.0"]' '[[x]]' 'a = """' 's = "unterminated' 'k = @' '[mcp_servers.x.env]' 'API_TOKEN = "ghp_abcdefgh12345678"' '# c'
    "x.y = 'lit\\n'" 'q = "\u00e9\t"' 'arr = [1, 2,' 't = { a = 1' '' '[mcp_servers.w]' "command = 'docker'" 'type = "http"' '[other]' '[mcp_servers.x' '= 1' 'url = "https://a:b@h/p"')
PKGS=('npx -y @scope/pkg@^1.2' 'npx pkg@latest --api-key AbC123xyzQwErTy12345XX' 'uvx srv@2' 'uvx --from srv[cli]==1.0 srv' 'node x.js' 'npx --package=@a/b next-bin' 'https://h.io/mcp?token=AbC123xyzQwErTy12345')
for i in $(seq 1 900); do
    good=$((RANDOM % 2)); in="$MP/in"
    case $((i % 3)) in
        0) form=json
           if [ $good = 1 ]; then
               pk npx uvx node; c=$R; pk '"-y", "pkg@^1.2", "--token", "AbC123xyzQwErTy12345XX"' '"--from", "srv==1.0", "srv"' '"@s/p@next"' '"x.js"'
               j="{\"mcpServers\": {\"x\": {\"command\": \"$c\", \"args\": [$R], \"env\": {\"API_KEY\": \"sk-abcdefgh12345\", \"B\": \"\${X:-ghp_abcdefgh12345678}\"}}}}"
           else
               sv=(); for k in 1 2; do o=""; for m in $(seq 1 $((1 + RANDOM % 5))); do pk "${PJF[@]}"; o="$o${o:+, }$R"; done; sv+=("{$o}"); done
               pk x my-srv 'My Srv' y_z; n1=$R; pk web x2; n2=$R
               case $((RANDOM % 3)) in 0) j=${sv[0]};; 1) j="{\"mcpServers\": {\"$n1\": ${sv[0]}, \"$n2\": ${sv[1]}}}";; *) j="{\"$n1\": ${sv[0]}}";; esac
           fi
           printf '%s\n' "$j" > "$MP/in.json"; "$RS" json-awk leaves "$MP/in.json" > "$in" 2>/dev/null || continue;;
        1) form=cmd; : > "$in"
           for k in $(seq 1 $((1 + RANDOM % 3))); do
               if [ $good = 1 ]; then
                   pk "${PKGS[@]}"; p1=$R; pk '-e API_KEY=sk-abcdefgh12345' '-e A=1 B=2' '-H "Authorization: Bearer abc"' '-t sse' '-s user' '--client-id cid' ''; o1=$R
                   pk "codex mcp add my-srv --env API_KEY=sk-abcdefgh12345 -- $p1" "claude mcp add My_Srv $o1 -- $p1" "claude mcp add My_Srv $o1 -- $p1"; l=$R
               else pk "claude mcp add" "codex mcp add" ""; l=$R; for m in $(seq 1 $((RANDOM % 9))); do pk "${PT[@]}"; l="$l $R"; done; fi
               pk $'\n' $' \\\n' $'^\n' $'\r\n' $'`\n'; printf '%s%s' "$l" "$R" >> "$in"
           done;;
        2) form=toml
           if [ $good = 1 ]; then
               pk npx uvx node; c=$R; pk '["-y", "pkg@^1"]' "['srv@2']" '["--api-key", "AbC123xyzQwErTy12345XX"]'; g=$R; pk "${PTL[@]}"
               printf '[mcp_servers.x]\ncommand = "%s"\nargs = %s\nenv = { API_KEY = "sk-abcdefgh12345" }\n%s\n' "$c" "$g" "$R" > "$in"
           else : > "$in"; for k in $(seq 1 $((1 + RANDOM % 8))); do pk "${PTL[@]}"; printf '%s\n' "$R" >> "$in"; done; fi;;
    esac
    pk "" "" x my-srv y-z Bad_N 9a; name=$R; pk "" "" 1.2.3; pin=$R
    a=$(LC_ALL=C awk -f "$MA" -v mode=$form -v name="$name" -v pin="$pin" "$in"; echo .); b=$("$RS" mcp-paste $form "$name" "$pin" "$in"; echo .)
    pn=$((pn + 1))
    if [ "$a" != "$b" ]; then pd=$((pd + 1)); [ $pd -gt 3 ] || { echo "  paste $form, name '$name', pin '$pin':"; sed 's/^/    /' "$in"; diff <(printf '%s\n' "$a") <(printf '%s\n' "$b") | head -n 8; }; fi
    case $a in *$'\nY\t'*) py=$((py + 1));; esac; case $a in *$'\nX\t'*) px=$((px + 1));; esac; case $a in *$'\nW\t套件'*) pw=$((pw + 1));; esac
done
check "kit-rs mcp-paste (kit new mcp --config on Windows) gives mcp.awk's lines: $pn pastes, $pd differ ($py with a yaml, $px a secret, $pw pinned)" '[ $pd = 0 ] && [ $py -ge 150 ] && [ $px -ge 100 ] && [ $pw -ge 5 ]'
finish
