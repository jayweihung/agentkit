#!/usr/bin/env bash
. "$(dirname "$0")/../lib.sh"
# ---------- kit uninstall in kit-rs (#291, rs/src/uninstall.rs): cmd_uninstall ----------
# Each case is set up once (kit init and kit add as a user would, kit's parts in kit-rs; then what the case needs), copied
# to the same folder twice, and kit uninstall run once by bash (KIT_RS=off) and once by kit-rs: stdout, stderr, exit code,
# what it asked of claude, codex and omp (fake ones, logged), and every file left in HOME (its type, mode, cksum, a link's
# target; the main ones in full) compared. The user's own (CLAUDE.md, settings.json's deny rule and hook, ~/.claude.json's
# server, Codex's config.toml and AGENTS.md, omp's, a skill of theirs) must be what is left. What bash read its own way
# (a list, a JSON file, a name, a folder it cannot write): said, nothing taken out. kit-rs built here (or $KIT_RS); no cargo: skipped. Bash's side of each case is kept in
# tests/gold/rs-uni/ (lib.sh's gold, #357), not run: KIT_GOLD=update makes it again (unix/kit changed since: red); a file's
# cksum and text taken with this run's folder, kit's folder and times taken out.
RSD="$HERE/../rs"
REV=$(cat "$HERE/../unix/.rev" 2>/dev/null || git -C "$HERE/.." rev-parse HEAD)
if [ -n "${KIT_RS:-}" ] && [ -x "$KIT_RS" ]; then RS=$KIT_RS
elif command -v cargo >/dev/null 2>&1; then
    RH=$(eval echo "~$(id -un)")
    ( cd "$RSD" && CARGO_HOME=${CARGO_HOME:-$RH/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$RH/.rustup} KIT_COMMIT=$REV cargo build --release -q -j 2 ) || { echo "FAIL: kit-rs did not build"; fail=$((fail + 1)); finish; exit; }
    RS="$RSD/target/release/kit-rs"
else echo "kit-rs: no cargo here: skipped"; finish; exit; fi
unset KIT_RS KIT_RS_CHECK
umask 022   # (the modes are in the gold)

P="$T/un"; TPL="$T/untpl"; R="$T/unres"; FALL="$T/un.fall"; : > "$FALL"; mkdir -p "$R"
H="$P/home"; C="$H/.config/agentkit"; FB="$P/bin"
# kit as the user runs it in the case's folder: the fake tools first
kh() { ( cd "$P" && HOME=$H PATH="$FB:$PATH" KIT_RS=$RS "$KIT" "$@" ) >/dev/null 2>&1; }
pset() { python3 -c 'import json,sys; f=sys.argv[1]; d=json.load(open(f)); exec(sys.argv[2]); json.dump(d, open(f, "w"), indent=2)' "$@"; }
sk() { mkdir -p "$1"; printf -- '---\nname: %s\ndescription: x\n---\nx\n' "${1##*/}" > "$1/SKILL.md"; }

# base: fake claude (an old one: kit's MCP in ~/.claude.json), codex and omp that log what they are asked (a line of $P/fail
# that is the same: it fails, its words on both streams); the user's own files; kit init, a skill and an MCP added
base() {
    mkdir -p "$FB" "$H/.codex" "$H/.omp/agent" "$H/.claude"
    for t in claude codex omp; do printf '#!/bin/sh
case "$1" in --version) echo "1.0.0 (x)"; exit 0;; app-server) exit 0;; esac
echo "%s $*" >> "%s/tools.log"
if [ -f "%s/fail" ] && grep -qxF "%s $*" "%s/fail"; then echo "boom one"; echo "boom two" >&2; exit 1; fi
exit 0
' "$t" "$P" "$P" "$t" "$P" > "$FB/$t"; chmod +x "$FB/$t"; done
    sk "$H/.claude/skills/my-own"; sk "$H/.claude/skills/npxed"; sk "$H/.agents/skills/mine"
    printf '# My notes\nBe brief.\n' > "$H/.claude/CLAUDE.md"
    printf '{\n  "model": "opus",\n  "permissions": {\n    "deny": [\n      "Bash(rm -rf:*)"\n    ]\n  },\n  "hooks": {\n    "SessionStart": [\n      {\n        "hooks": [\n          {\n            "type": "command",\n            "command": "my-hook"\n          }\n        ]\n      }\n    ]\n  }\n}\n' > "$H/.claude/settings.json"
    printf '{\n  "numStartups": 5,\n  "mcpServers": {\n    "selfmcp": {\n      "command": "x"\n    }\n  }\n}\n' > "$H/.claude.json"
    printf 'model = "o3"\n\n[mcp_servers.cxmine]\ncommand = "mine"\n' > "$H/.codex/config.toml"
    printf '# my codex notes\n' > "$H/.codex/AGENTS.md"
    printf '# my omp notes\n' > "$H/.omp/agent/AGENTS.md"
    printf '{\n  "mcpServers": {\n    "ompmine": {\n      "command": "y"\n    }\n  }\n}\n' > "$H/.omp/agent/mcp.json"
    printf 'theme: dark\ncompaction:\n  thresholdPercent: 80\n' > "$H/.omp/agent/config.yml"
    kh init "$TEAM"; kh add skill gerrit-review; kh add mcp gerrit
}
# more: plugins of kit's (each tool has demo; kit's MCP plugin for Claude installed), the team's compact in Claude and omp
more() {
    mkdir -p "$C/plugins/demo/.claude-plugin" "$C/plugins/kit-mcp/.claude-plugin" "$H/.claude/plugins"
    echo '{"name":"demo"}' > "$C/plugins/demo/.claude-plugin/plugin.json"; echo '{"name":"kit-mcp"}' > "$C/plugins/kit-mcp/.claude-plugin/plugin.json"
    printf '{"plugins": {"kit-mcp@kit": [{}], "demo@kit": [{}]}}\n' > "$H/.claude/plugins/installed_plugins.json"
    printf 'plugin\tdemo\t123\nplugin.claude\tdemo\t123\nplugin.codex\tdemo\t123\nplugin.omp\tdemo\t123\nmcp.claude\tgerrit\tkit-mcp\ncompact\tclaude\t80\ncompact\tomp\t80\n' >> "$C/state.tsv"
    pset "$H/.claude/settings.json" 'd.setdefault("env", {})["CLAUDE_AUTOCOMPACT_PCT_OVERRIDE"] = "80"; d["env"]["MINE"] = "1"'
}
full() { base; more; }
self_() { full; mkdir -p "$H/.local/bin" "$H/.local/share/agentkit"; echo kit > "$H/.local/bin/kit"; echo x > "$H/.local/share/agentkit/kit"; }
bare() { mkdir -p "$H"; }
noend() { full; printf '\n<!-- agentkit:begin (managed by kit, do not edit) -->\nstray\n' >> "$H/.claude/CLAUDE.md"; }
tomlnoend() { full; printf '# agentkit:top:begin (managed by kit, do not edit)\nx = 1\n' > "$P/t"; cat "$H/.codex/config.toml" >> "$P/t"; mv "$P/t" "$H/.codex/config.toml"; }
keep() { full; rm -f "$C/codex-block.toml"; perl -0pi -e 's/# agentkit:end\n/[projects."\/x"]\ntrust_level = "trusted"\n\n# agentkit:end\n/' "$H/.codex/config.toml"; }
ownstatus() { full; pset "$H/.claude/settings.json" 'd["statusLine"] = {"type": "command", "command": "mine"}'; }
toolfail() { full; printf 'claude plugin uninstall demo@kit --scope user\nomp config reset compaction.thresholdPercent\n' > "$P/fail"; }
gonedir() { full; printf '%s/gone\n\n%s/gone2\n  \n%s/gone\n' "$P" "$P" "$P" > "$C/dirs"; }
gonedir1() { full; printf '%s/gone\n' "$P" > "$C/dirs"; }
crlf() { full; perl -pi -e 's/\n/\r\n/' "$H/.claude/CLAUDE.md"; }
link() { full; mkdir -p "$P/dots"; mv "$H/.claude/CLAUDE.md" "$P/dots/CLAUDE.md"; ln -s "$P/dots/CLAUDE.md" "$H/.claude/CLAUDE.md"; }
onlykit() { full; printf '<!-- agentkit:begin (managed by kit, do not edit) -->\nx\n<!-- agentkit:end -->\n' > "$H/.omp/agent/AGENTS.md"; }
busy() { full; mkdir "$C/sync.lock"; LW=0; }
wait3() { full; mkdir "$C/sync.lock"; LW=3; }
# folders with their own (kit add --dir): one kit put a rule and a skill in (a CLAUDE.md of the user's there); one whose .claude
# is a link out of it (left as it is, its line kept)
folder() { full; mkdir -p "$P/proj" "$P/proj2"; printf '# proj notes\n' > "$P/proj/CLAUDE.md"; kh add --dir "$P/proj" rule security; kh add --dir "$P/proj" skill gerrit-review; kh add --dir "$P/proj2" rule security; }
folderlink() { folder; mkdir "$P/dots"; rm -rf "$P/proj2/.claude"; ln -s "$P/dots" "$P/proj2/.claude"; }
# what it cannot read or write: said, before anything
odd_dir() { full; mkdir -p "$P/proj"; printf 'rule:security\n' > "$P/proj/.agentkit"; printf '%s/proj\n' "$P" > "$C/dirs"; }
odd_json() { full; printf '{"model": \n' > "$H/.claude/settings.json"; }
odd_glob() { full; printf 'skill\ta*\t1\n' >> "$C/state.tsv"; }
odd_yaml() { full; printf 'compaction: [x\n' > "$H/.omp/agent/config.yml"; }
odd_blocked() { full; printf 'claude\tskill\tz\tfolder\t%s\t%s/z\t%s/bad.json\tnone\n' "$H" "$H" "$H" >> "$C/blocked.tsv"; printf '{x\n' > "$H/bad.json"; }
odd_nul() { full; printf 'told\tx\0y\t1\n' >> "$C/state.tsv"; }
odd_ro() { base; rm -f "$C/blocked.tsv"; chmod 555 "$H/.codex"; }   # (no plugins, nothing blocked: kit-rs's sync-plugins and sync-blocks, which bash runs too, say nothing on a config.toml they cannot write)
odd_mcpjson() { full; printf 'not json\n' > "$H/.claude.json"; }

KD=$(cd "$HERE/.." && pwd)   # (kit's folder: where this checkout is, in the hooks kit writes)
nt() { sed -E -e "s#$T#T#g" -e "s#$KD#KIT#g" -e 's/(^|[^0-9])1[78][0-9]{8}([^0-9]|$)/\1NOW\2/g'; }   # (this run's folder, times (the setup's kit sync): the same in the gold)
dump() {
    { echo "== rc $(cat "$P/rc")"; echo "== stdout"; cat "$P/o"; echo "== stderr"; cat "$P/e"; echo "== tools"; cat "$P/tools.log" 2>/dev/null
      echo "== files"; ( cd "$P" && find home dots proj proj2 2>/dev/null | LC_ALL=C sort | while IFS= read -r f; do
          if [ -L "$f" ]; then echo "L $f -> $(readlink "$f")"; elif [ -d "$f" ]; then echo "D $f $(ls -ld "$f" | cut -c1-10)"
          else echo "F $f $(ls -l "$f" | cut -c1-10) $(nt < "$f" | cksum)"; fi; done | sed -E 's#^(F home/.config/agentkit/state.tsv) [-rwx]{10}#\1 (mode)#; s#^(F home/.config/agentkit/notes/pending/[^ ]*) .*#\1 (made by the setup: its time)#; s#(\.tsv|\.json|\.toml)\.[A-Za-z0-9]{6} #\1.XXXXXX #' )
      for f in .claude/CLAUDE.md .claude/settings.json .claude.json .codex/config.toml .codex/AGENTS.md .codex/hooks.json .omp/agent/AGENTS.md \
               .omp/agent/mcp.json .omp/agent/config.yml .config/agentkit/state.tsv .config/agentkit/dirs .config/agentkit/blocked.tsv; do
          [ -e "$H/$f" ] && { echo "-- $f"; nt < "$H/$f"; echo; }; done
    } > "$R/$1"
}
n_case=0; bad=""
side_() { local side=$1 name=$2 setup=$3 sf; shift 3   # side_ KIT_RS NAME SETUP ARGS... : one side of a case (from TPL), its dump printed
    sf=$name-$([ "$side" = off ] && echo bash || echo rs)   # (not f: dump's loop)
    chmod -R u+w "$P" 2>/dev/null; rm -rf "$P"; cp -Rp "$TPL" "$P"; [ "$setup" != odd_ro ] || chmod 555 "$H/.codex"
    ( cd "$P" && HOME=$H KIT_RS=$RS KIT_RS_LOG=$FALL KIT_LOCK_WAIT=$LW PATH="$FB:$PATH" "$KIT" uninstall "$@" > "$P/o" 2> "$P/e"; echo $? > "$P/rc" )
    chmod u+w "$H/.codex" 2>/dev/null; dump "$sf"; cat "$R/$sf"; }
case_() {
    local name=$1 setup=$2 side; shift 2
    rm -rf "$P" "$TPL"; mkdir -p "$P"; LW=60; $setup; : > "$P/tools.log"; chmod u+w "$H/.codex" 2>/dev/null; cp -Rp "$P" "$TPL"
    gold @case side_ off "$name" "$setup" "$@" > "$R/$name-bash"; side_ "$RS" "$name" "$setup" "$@" > /dev/null   # (bash's: gold, #357)
    n_case=$((n_case + 1))
    cmp -s "$R/$name-bash" "$R/$name-rs" || { bad="$bad $name"; echo "  $name:"; diff "$R/$name-bash" "$R/$name-rs" | head -n 40; }
}
for c in full bare noend tomlnoend keep ownstatus toolfail gonedir gonedir1 crlf link onlykit busy wait3 folder folderlink \
    odd_dir odd_json odd_glob odd_yaml odd_blocked odd_nul odd_mcpjson; do case_ "$c" "$c"; done
case_ self self_ --self
case_ notself self_ x --self
[ "$(id -u)" = 0 ] || case_ odd_ro odd_ro
check "kit uninstall: kit-rs the same as bash in all $n_case cases (words, exit code, the tools asked, every file left)" '[ -z "$bad" ]'
ur() { cat "$R/$1-rs"; }
tx() { awk -v f="-- $2" '$0 == f { on = 1; next } /^-- / { on = 0 } on' "$R/$1-rs"; }   # tx CASE FILE : that file's text as kit-rs left it
tools() { sed -n '/^== tools$/,/^== files$/p' "$R/$1-rs"; }
check "kit uninstall by kit-rs: your own files stay as they were, kit's gone (blocks, skills, MCP, hooks, deny, statusLine, compact, state)" '
    ur full | grep -q "^== rc 0" && ur full | grep -qxF "kit：已移除 kit 放進 Claude、Codex、omp 的東西（你自己的檔案沒動）" &&
    [ "$(tx full .claude/CLAUDE.md)" = "$(printf "# My notes\nBe brief.")" ] && [ "$(tx full .codex/AGENTS.md)" = "# my codex notes" ] && [ "$(tx full .omp/agent/AGENTS.md)" = "# my omp notes" ] &&
    [ "$(tx full .codex/config.toml)" = "$(printf "model = \"o3\"\n\n[mcp_servers.cxmine]\ncommand = \"mine\"")" ] &&
    tx full .claude/settings.json | grep -qF "Bash(rm -rf:*)" && tx full .claude/settings.json | grep -qF "my-hook" && tx full .claude/settings.json | grep -qF "\"MINE\"" &&
    ! tx full .claude/settings.json | grep -qE "CLAUDE_AUTOCOMPACT|statusLine|kit|skillOverrides" && ! tx full .claude.json | grep -qE "gerrit|deniedMcp" && tx full .claude.json | grep -qF selfmcp &&
    ! tx full .omp/agent/mcp.json | grep -qF gerrit && tx full .omp/agent/mcp.json | grep -qF ompmine && [ "$(tx full .omp/agent/config.yml)" = "$(printf "theme: dark\ncompaction:\n  thresholdPercent: 80")" ] &&
    ur full | grep -q "^D home/.claude/skills/my-own " && ur full | grep -q "^D home/.claude/skills/npxed " && ! ur full | grep -q "skills/gerrit-review" && ur full | grep -q "^D home/.agents/skills/mine " &&
    ! ur full | grep -qE "agentkit/(state.tsv|machine.yaml|blocked.tsv|ctx|plugins)" && ! ur full | grep -q "hooks/pre/kit.js" && ! ur full | grep -qF ".codex/hooks.json"'
check "kit uninstall by kit-rs: each tool asked to take kit's plugins and marketplace out, omp's compact reset" '
    for l in "claude plugin uninstall kit-mcp@kit --scope user" "claude plugin uninstall demo@kit --scope user" "codex plugin remove demo@kit" "omp plugin uninstall demo@kit --scope user" \
        "claude plugin marketplace remove kit" "codex plugin marketplace remove kit" "omp plugin marketplace remove kit" "omp config reset compaction.thresholdPercent"; do
        tools full | grep -qxF "$l" || { echo "  $l"; exit 1; }; done'
check "kit uninstall by kit-rs: a file it cannot change: the rest done, said, exit 1, state.tsv kept" '
    ur noend | grep -q "^== rc 1" && ur noend | grep -qF "kit: 有的檔案 kit 沒辦法改（看上面），其他的已經拿掉；修好後再打一次  kit uninstall" && ur noend | grep -qF "找不到結束標記" && ur noend | grep -q "agentkit/state.tsv" &&
    ! tx noend .claude.json | grep -qF gerrit && ur tomlnoend | grep -q "^== rc 1"'
check "kit uninstall by kit-rs: a tool that fails: said, its plugin and kit's marketplace for it kept" '
    ur toolfail | grep -qF "kit: claude plugin uninstall demo@kit 沒成功：boom one boom two" && ur toolfail | grep -q "agentkit/plugins/demo" &&
    ! tools toolfail | grep -qxF "claude plugin marketplace remove kit" && tools toolfail | grep -qxF "omp plugin marketplace remove kit"'
check "kit uninstall by kit-rs: Codex's own table moved out of kit's block (said); your own statusLine kept" '
    ur keep | grep -qxF "kit：Codex 自己加在 kit 那段裡的設定（例如信任資料夾）搬到那段外面了，kit 更新時不會再洗掉" && tx keep .codex/config.toml | grep -qxF "[projects.\"/x\"]" &&
    tx ownstatus .claude/settings.json | grep -qF "\"mine\""'
check "kit uninstall by kit-rs: kit's lock: busy (said, exit 1), waited for" 'ur busy | grep -q "^== rc 1" && ur busy | grep -qF "另一個 kit 正在跑" && ur wait3 | grep -qF "等另一個 kit 跑完"'
check "kit uninstall by kit-rs: --self (first) takes kit away too" 'ur self | grep -qxF "kit：kit 本身也移除了" && ! ur self | grep -q "\.local/bin/kit" && ! ur self | grep -q "share/agentkit" && ! ur notself | grep -qF "kit 本身也移除了"'
check "kit uninstall by kit-rs: the folders list without the ones gone (blank lines stay), an instructions file only kit wrote gone" '
    ! ur gonedir1 | grep -q "agentkit/dirs" && [ "$(tx gonedir .config/agentkit/dirs | head -n 2 | od -c | head -n 1)" = "$(printf "\n  \n" | od -c | head -n 1)" ] && ! ur onlykit | grep -q "omp/agent/AGENTS.md"'
check "kit uninstall: not set up (no state.tsv): nothing to take out, exit 0" 'ur bare | grep -q "^== rc 0"'
check "kit uninstall: a folder with its own (kit add --dir): kit's out of it, your CLAUDE.md there as it was, no .agentkit; one with a link out of it left as it is (said, exit 1, its line kept)" '
    ur folder | grep -q "^== rc 0" && ur folder | grep -q "^F proj/CLAUDE.md .* $(printf "# proj notes\n" | cksum)$" && ! ur folder | grep -qE "proj2?/(\.agentkit|\.claude/skills/gerrit|\.agents)" && ! ur folder | grep -q "^F proj2/CLAUDE.md" && ! ur folder | grep -q "agentkit/dirs" &&
    ur odd_dir | grep -q "^== rc 0" && ! ur odd_dir | grep -q "proj/.agentkit" &&
    ur folderlink | grep -q "^== rc 1" && ur folderlink | grep -qF "這個資料夾沒動" && ur folderlink | grep -q "^F proj2/.agentkit " && [ "$(tx folderlink .config/agentkit/dirs)" = "T/un/proj2" ] && ur folderlink | grep -q "agentkit/state.tsv"'
check "kit uninstall: what it cannot read or write (a JSON file, a name, omp yaml, blocked.tsv, NUL, a folder): said, exit 1, nothing taken out, no tool asked; none left to bash" '
    for c in odd_json odd_glob odd_yaml odd_blocked odd_nul odd_mcpjson $([ "$(id -u)" = 0 ] || echo odd_ro); do
        ur $c | grep -q "^== rc 1" && ur $c | grep -qF "什麼都沒拿掉；修好後再打一次  kit uninstall" && ur $c | grep -q "^D home/.claude/skills/gerrit-review " && ur $c | grep -q "agentkit/state.tsv" && [ "$(tools $c | wc -l | tr -d " ")" = 2 ] || { echo "  $c"; exit 1; }; done &&
    ! grep -q "^uninstall-odd" "$FALL"'
# kit-rs dying while it holds kit's lock (KIT_RS_TEST_PANIC_AFTER: killed after its first write): unix/kit takes the lock
# (and kit-rs's sync.lock.rs) away; one held by another kit (its sync.lock.rs another pid) stays
rm -rf "$P"; mkdir -p "$P"; full
( cd "$P" && HOME=$H KIT_RS=$RS KIT_TEST=1 KIT_RS_TEST_PANIC_AFTER=1 PATH="$FB:$PATH" "$KIT" uninstall > /dev/null 2>&1; echo $? > "$P/rc" )
check "kit uninstall: kit-rs dead holding kit's lock (abort): unix/kit takes the lock away" '[ "$(cat "$P/rc")" -gt 128 ] && [ ! -e "$C/sync.lock" ] && [ ! -e "$C/sync.lock.rs" ]'
rm -rf "$P"; mkdir -p "$P"; full; mkdir "$C/sync.lock"; echo 1 > "$C/sync.lock.rs"
( cd "$P" && HOME=$H KIT_RS=$RS KIT_LOCK_WAIT=0 PATH="$FB:$PATH" "$KIT" uninstall > /dev/null 2>&1; echo $? > "$P/rc" )
check "kit uninstall: another kit's lock left as it is (busy, exit 1)" '[ "$(cat "$P/rc")" = 1 ] && [ -d "$C/sync.lock" ] && [ "$(cat "$C/sync.lock.rs")" = 1 ]'
[ -z "${KIT_RS_LOG:-}" ] || cat "$FALL" >> "$KIT_RS_LOG"
finish
