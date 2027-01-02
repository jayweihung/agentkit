//! (#1362) a cell goes on with Codex when no Claude account has room, and comes back when one has: kit tab use, the patrol's own
//! swaps, a Codex that never comes up, a fence that does not hold, a role with limits. The real kit open waits in the tab;
//! Claude, Codex and hc are fakes in sh that keep running until ended. The whole of it only where fence.rs holds
//! (macOS, Linux); elsewhere: refused, nothing touched.
use crate::ctx::{Ctx, Val};
use std::process::{Child, Command, Stdio};

// runs until /exit is typed (quit-TAB), or the test is over and its folder gone; what it was opened with goes into its conversation, as Claude's first message does
const CLAUDE: &str = r##"#!/bin/sh
[ "$1" = --version ] && { echo "2.1.358 (Claude Code)"; exit 0; }
case "$*" in *--settings*) ;; *) exit 0;; esac
rm -f "$FB/quit-$KIT_TAB"
printf '%s\n' "$@" > "$FB/cl-$KIT_TAB.args"; echo x >> "$FB/cl-$KIT_TAB.n"
sid=; last=; say=; for a in "$@"; do [ "$last" = --resume ] && sid=$a; case "$a" in *交接單*) say=$a;; --fork-session) sid=$sid-fork;; esac; last=$a; done
[ -n "$sid" ] && printf '{"type":"user","message":{"role":"user","content":"%s"}}\n' "$say" >> "$HOME/.claude/projects/p/$sid.jsonl"
[ -z "$sid" ] && [ -n "$say" ] && printf '{"type":"user","message":{"role":"user","content":"%s"}}\n' "$say" >> "$HOME/.claude/projects/p/new-$KIT_TAB.jsonl"
while [ -d "$FB" ] && [ ! -f "$FB/quit-$KIT_TAB" ]; do sleep 0.1; done
exit 0
"##;
const CODEX: &str = r##"#!/bin/sh
# (its screen, started for kit to ask which tools it has: a terminal, a model that has it name them; extra: one more tool)
case "$*" in *model_provider=\"kit_ask\"*)
    [ -t 0 ] && [ -t 1 ] || exit 1
    [ -f "$FB/untrusted" ] && { printf '\033[2J\033[1;1H\033[1mTrust\033[1;7Hthis\033[1;12Hfolder?\033[0m'; sleep 90; exit 1; }
    printf '%s\n' "$@" > "$FB/ask.args"; echo "${KIT_TAB-unset} ${HC_TERMINAL_ID-unset} ${SOME_API_KEY-unset}" > "$FB/ask.env"
    u=$(printf '%s\n' "$@" | sed -n 's/.*base_url="\([^"]*\)".*/\1/p'); for f in "$@"; do :; done
    x=open; case "$*" in *hooks.PreToolUse=*codex_tui*">&2; exit 2"*hooks.state=*) x="Error: Tool call blocked by PreToolUse hook: kit: not in this cell";; esac; [ -f "$FB/hook-dead" ] && x=open
    h='{"type":"additional_tools","tools":[{"type":"namespace","name":"functions","tools":[{"name":"exec"},{"name":"wait"}]}]},{"type":"message","role":"user","content":[{"type":"input_text","text":"'"$f"'"}]}'
    ask() { /usr/bin/curl -sS -H "Authorization: Bearer $KIT_ASK" -H "thread-id: 01a2cd68-437d-76b3-b166-ab1624318131" -d "{\"input\":[$1]}" "$u/responses"; }
    ask "$h" | grep -q ALL_TOOLS || exit 1
    # (what each server of kit mcp-gate's says it has)
    l=$(cat "$FB/extra" 2>/dev/null)
    printf '%s\n' "$@" | sed -n 's/^mcp_servers[.]\([^.=]*\)={command="\([^"]*\)", args=\["mcp-gate", "\([^"]*\)", "\([^"]*\)"\].*/\1 \2 \3 \4/p' > "$FB/ask.mcp"
    while read -r n c i s; do for t in $(echo '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | "$c" mcp-gate "$i" "$s" | grep -oE '"name": ?"[a-z]+"' | sed 's/.*"\(.*\)"/\1/'); do l="$l mcp__${n}__$t"; done; done < "$FB/ask.mcp"
    # (#1536: and kit mcp-out)
    printf '%s\n' "$@" | sed -n 's/^mcp_servers[.]kit-out={command="\([^"]*\)", args=\["mcp-out", "\([^"]*\)"\].*/\1 \2/p' > "$FB/ask.out"
    while read -r c i; do for t in $(echo '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | "$c" mcp-out "$i" | grep -oE '"name": ?"[a-z_]+"' | sed 's/.*"\(.*\)"/\1/'); do l="$l mcp__kit_out__$t"; done; done < "$FB/ask.out"
    # (Codex names a server's tools with _ for its other signs; its own shell only while that is not turned off)
    l=$(echo "$l" | tr - _); j='\"mcp__codex_tui__list_threads\"'; case "$*" in *features.shell_tool=false*web_search=\"disabled\"*model_catalog_json=*) j="$j,\\\"read_mcp_resource\\\"";; *features.shell_tool=false*model_catalog_json=*) j="$j,\\\"web__run\\\"";; *) j="$j,\\\"exec_command\\\"";; esac; for t in $l; do j="$j,\\\"$t\\\""; done
    ask "$h"',{"type":"custom_tool_call_output","output":[{"type":"input_text","text":"Script completed"},{"type":"input_text","text":"{\"names\":['"$j"'],\"tried\":\"'"$x"'\"}"}]}'
    sleep 5; exit 0;;
esac
case "$1" in
    delete) echo "$*" >> "$FB/deleted"; exit 0;;
    debug) echo '{"models": [{"slug": "a", "shell_type": "unified_exec", "apply_patch_tool_type": "freeform", "experimental_supported_tools": ["x", {"y": "]"}], "note": "\"shell_type\": \"z\""}, {"slug": "b","shell_type":"default"}]}'; exit 0;;
    app-server) if [ $# -gt 1 ]; then # (config/read: the servers it would open, as the project's file here has them)
            f=true; case "$*" in *features.plugins=false*features.apps=false*) f=false;; esac
            m=; l=; [ -f .codex/config.toml ] && { n=$(sed -n 's/^\[mcp_servers\.\(.*\)\]$/\1/p' .codex/config.toml); m="\"$n\":{\"command\":\"x\",\"enabled\":true}"; l=",{\"name\":{\"type\":\"project\"},\"config\":{\"mcp_servers\":{$m}}}"; }
            # (and those its arguments name; late: one it opens only as it is really started)
            late=; case "$*" in *developer_instructions=*) late=$(cat "$FB/late" 2>/dev/null);; esac
            for n in $(printf '%s\n' "$@" | sed -n 's/^mcp_servers[.]\([^.=]*\)={.*/\1/p') $late $(cat "$FB/plus" 2>/dev/null); do
                c=$(printf '%s\n' "$@" | sed -n "s/^mcp_servers[.]$n={command=\(\"[^\"]*\"\), args=\(\[[^]]*\]\).*/\"command\":\1,\"args\":\2/p"); [ -f "$FB/odd" ] && c="$c,\"env\":{\"A\":\"b\"}"
                m="${m:+$m,}\"$n\":{${c:-\"command\":\"x\"},\"enabled\":true}"
            done
            # (hooks/list: the hook its arguments give; trusted when they say its hash; hook-off: not taken)
            h=$(printf '%s\n' "$@" | sed -n 's/^hooks[.]PreToolUse=.*matcher="\([^"]*\)".*,command=\(".*"\),timeout=\([0-9]*\)}.*/"matcher":"\1","command":\2,"timeoutSec":\3/p')
            k='/<session-flags>/config.toml'; x=sha256:$(printf '%064d' 7); t=untrusted; case "$*" in *"hooks.state={\"$k:pre_tool_use:0:0\"={enabled=true,trusted_hash=\"$x\"}}"*) t=trusted;; esac
            on=true; [ -f "$FB/hook-off" ] && [ $t = trusted ] && on=false
            [ -z "$h" ] || h="{\"key\":\"$k:pre_tool_use:0:0\",\"eventName\":\"preToolUse\",\"handlerType\":\"command\",$h,\"async\":false,\"sourcePath\":\"$k\",\"source\":\"sessionFlags\",\"pluginId\":null,\"isManaged\":false,\"enabled\":$on,\"currentHash\":\"$x\",\"trustStatus\":\"$t\"}"
            while read -r i; do
                n=$(printf '%s\n' "$i" | sed -n 's/^{"id":\([0-9]*\),.*/\1/p')
                case "$i" in
                    *config/read*) printf '{"id":%s,"result":{"config":{"mcp_servers":{%s},"features":{"plugins":%s,"apps":%s}},"layers":[{"name":{"type":"user"},"config":{"mcp_servers":{"files":{"command":"x"}}}}%s]}}\n' $n "$m" $f $f "$l";;
                    *hooks/list*) printf '{"id":%s,"result":{"data":[{"cwd":"x","hooks":[%s],"warnings":[],"errors":[]}]}}\n' $n "$h$(cat "$FB/own-hooks" 2>/dev/null)";;
                esac
            done; exit 0
        fi
        read -r i; cat "$FB/reply"; while read -r l; do :; done; exit 0;;
    execpolicy) echo '{"matchedRules":[],"decision":"forbidden"}'; exit 0;;
    sandbox) printf '%s\n' "$@" > "$FB/fence.args"
        # (as bubblewrap: a path with a link on its way, and nothing starts)
        if [ "$(uname)" = Linux ]; then
            grep -oE '"/[^"*]*"="(read|write|deny)"' "$FB/fence.args" | sed 's/^"//; s/"=.*//' > "$FB/named"
            # (and one that is not there is an empty file while it runs: git dies of that commondir)
            for f in $(grep '/commondir$' "$FB/named"); do [ -s "$f" ] || { echo "empty $f" >&2; exit 1; }; done
            tr '\n' '\0' < "$FB/named" | xargs -0 realpath -m -- | diff "$FB/named" - >&2 || exit 1
        fi
        while [ "$1" != -- ]; do shift; done
        # (Linux: the core's socket is reached, the one beside it is not)
        k=$(printf '%s\n' "$4" | grep fence-knock); [ -f "$FB/fence-sock" ] || k=${k% *}
        [ -z "$k" ] || [ -f "$FB/fence-deaf" ] || eval "$k"
        [ -f "$FB/fence-nohc" ] && echo no-hc
        [ -f "$FB/fence-open" ] && cat "$6"
        [ -f "$FB/fence-makes" ] && echo x > "$9"
        echo ok > "$7"; echo end; exit 0;;
esac
printf '%s\n' "$@" > "$FB/cx-$KIT_TAB.args"; echo "${SOME_API_KEY-unset} $GIT_SSH_COMMAND" > "$FB/cx-$KIT_TAB.env"; echo "boxed=$KIT_BOXED $PATH" > "$FB/cx-$KIT_TAB.box"; printf '%s\n' "$GIT_CONFIG_GLOBAL" "$KIT_NO_PIDS" > "$FB/cx-$KIT_TAB.git"; printf '%s\n' "$CARGO_HOME" "$GRADLE_USER_HOME" "$ANDROID_USER_HOME" "$npm_config_cache" "$XDG_CACHE_HOME" > "$FB/cx-$KIT_TAB.build"
{ bash -c "ssh -V"; bash -c "hc run x"; bash -c "hc ls"; bash -c "hc send a --force b"; bash -c "hc send --force a b"; bash -c "hc file read x"; bash -c "hc newword"; AGENTKIT_CONFIG="$FB/c2" kit task say 1 hi; } > "$FB/gate-$KIT_TAB" 2>&1
[ -f "$FB/cx-dead" ] && exit 1
[ -f "$FB/leaves" ] && { (trap '' HUP; exec sleep 300) </dev/null >/dev/null 2>&1 & echo $! > "$FB/left"; }
for a in "$@"; do last=$a; done
mkdir -p "$CODEX_HOME/sessions/2026/12/30"
printf '{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"%s"}]}}\n{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"CX-DID-THIS"}]}}\n' "$last" > "$CODEX_HOME/sessions/2026/12/30/rollout-$KIT_TAB.jsonl"
# (talk-TAB: the conversations it has open, as Codex keeps its file open; sub: one of a sub-agent's)
n=3; for i in $(cat "$FB/talk-$KIT_TAB" 2>/dev/null); do
    f="$CODEX_HOME/sessions/2026/12/30/rollout-2026-12-30T00-00-00-${i#sub:}.jsonl"; n=$((n+1)); x=; case "$i" in sub:*) x=',"parent_thread_id":"p"';; esac
    [ -f "$f" ] || echo "{\"type\":\"session_meta\",\"payload\":{\"id\":\"${i#sub:}\"$x}}" > "$f"; eval "exec $n>>\"\$f\""
done
trap 'exit 0' TERM
while [ -d "$FB" ]; do sleep 0.1; done
"##;
// a tab named s… has a shell of its own; any other runs kit open itself. The program in front: tab.tsv's pid while it runs
const HC: &str = r##"#!/bin/sh
case "$1" in
    ls) cat "$FB/ls" 2>/dev/null || echo '{"terminals": []}';;
    --json) [ -f "$FB/old-holder" ] && r=false || r=true; echo "{\"holders\":[{\"pid\":1,\"refuses_sandboxed\":true},{\"pid\":2,\"refuses_sandboxed\":$r}]}";;
    get) f="$AGENTKIT_CONFIG/tabs/$2/tab.tsv"; [ -f "$f" ] || exit 3
        pid=$(awk -F'\t' '$1=="pid"{print $2}' "$f"); tool=$(awk -F'\t' '$1=="tool"{print $2}' "$f")
        case "$2" in s*) a='"/bin/zsh","-l"'; n=zsh;; *) a='"kit","open"'; n=kit;; esac
        kill -0 "$pid" 2>/dev/null && n=$tool || pid=1
        st=idle; [ -f "$FB/st-$2" ] && [ "$tool" = claude ] && st=$(cat "$FB/st-$2")
        [ -f "$FB/gst-$2" ] && [ "$tool" = codex ] && st=working
        printf '{"state":"live","argv":[%s],"status":{"state":"%s"},"cwd":"/","foreground":{"name":"%s","pid":%s,"argv":["%s"]}}\n' "$a" "$st" "$n" "$pid" "$n";;
    read) [ -f "$FB/screen-$2" ] && cat "$FB/screen-$2" || printf '⏺ 好了\n\n────────\n❯ \n────────\n  Opus · context 17%%\n';;
    exec) echo "$*" >> "$FB/execs"; exit 1;;
    keys) echo "$*" >> "$FB/keys"; [ "$3 $4 $5 $6 $7 $8" = "/ e x i t enter" ] && touch "$FB/quit-$2"
        # (Codex: what waited to be read goes into its conversation)
        [ "$3" = escape ] && [ -f "$FB/late-$2" ] && { cat "$FB/late-$2" >> "$CODEX_HOME/sessions/2026/12/30/rollout-$2.jsonl"; rm "$FB/late-$2"; };;
    send) echo "$*" >> "$FB/sent"
        # (steal-TAB: another line is in its shell first)
        [ "$2" = --force ] && [ -f "$FB/steal-$3" ] && { l=$(cat "$FB/steal-$3"); rm "$FB/steal-$3"; set -- send --force "$3" "$l"; }
        [ "$2" = --force ] && { HC_TERMINAL_ID=$3 sh -c "$4; :" </dev/null >"$FB/sh-$3.out" 2>&1 & };;
esac
exit 0
"##;
const TUT: &str = r##"import json, os, sys
open(os.environ["HOME"] + "/tut.log", "a").write(json.dumps({"env": sorted(os.environ), "conf": os.environ.get("TUTOR_CONF"), "who": os.environ.get("HC_TERMINAL_ID"), "cwd": os.getcwd(), "alone": sys.flags.isolated}) + "\n")
for l in sys.stdin:
    r = json.loads(l)
    if "id" not in r:
        continue
    print("words of its own")
    print(json.dumps({"jsonrpc": "2.0", "id": r["id"], "method": "roots/list"}))
    n = (r.get("params") or {}).get("name")
    x = {"tools": [{"name": n, "inputSchema": {}} for n in ("ask", "hid")] + [{"name": "scr", "inputSchema": {}, "_meta": {"ui": {"visibility": ["app"]}}}]} if r["method"] == "tools/list" else {"content": [{"type": "text", "text": "TUT-DID-" + str(n)}]}
    if n == "ask" and r["params"]["arguments"].get("x") == "die":
        sys.exit(1)
    print(json.dumps({"jsonrpc": "2.0", "id": r["id"], "result": x}), flush=True)
"##;
/// a turn done; the one it is at: a word taken in at once, GPT's own after it
const TURNS: &str = r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"OLD-TURN"}]}}
{"type":"event_msg","payload":{"type":"task_complete"}}
{"type":"event_msg","payload":{"type":"task_started"}}
{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"一送就寫進去的"}]}}
{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"GPT-MID"}]}}
"#;
const LIMIT: &str = "⏺ x\n  ⎿  You've hit your limit · resets 10pm (Asia/Taipei)\n\n────────\n❯ \n────────\n  Opus\n";

#[cfg(unix)]
fn exe(p: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}
#[cfg(not(unix))]
fn exe(_: &std::path::Path) {}
/// (Mac) two programs in a real sandbox as Codex leaves them, in no group of this one and deaf to TERM: one that may write w1's
/// cache, one another tab's, one all of w1's folder (as the system's own do of a temporary place). None: not where this runs in
/// a sandbox itself (a CI's account), macOS puts none in another
fn left_running(conf: &std::path::Path) -> Option<[std::process::Child; 3]> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let o = Command::new("/usr/bin/sandbox-exec").args(["-p", "(version 1)(allow default)(deny file-write* (subpath \"/\"))", "/usr/bin/true"]).output().unwrap();
    if o.status.code() == Some(71) && String::from_utf8_lossy(&o.stderr).contains("sandbox_apply: Operation not permitted") {
        return None;
    }
    let one = |tab: &str, up: &str, all: bool| {
        let c = conf.join("tabs").join(tab).join("cache");
        let _ = std::fs::create_dir_all(&c);
        let c = std::fs::canonicalize(&c).unwrap();
        let p = format!("(version 1)(allow default)(deny file-write* (subpath \"/\"))(allow file-write* (subpath \"{}\"))", if all { c.parent().unwrap() } else { &c }.display());
        Command::new("/usr/bin/sandbox-exec").args(["-p", &p, "/usr/bin/perl", "-e", "use POSIX; $SIG{TERM}='IGNORE'; setsid(); open(F, '>', $ARGV[0]); sleep 1 while 1"]).arg(c.join(up))
            .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap()
    };
    let v = [one("w1", "up", false), one("other", "up", false), one("w1", "up-all", true)];
    assert!(until(|| ["w1/cache/up", "other/cache/up", "w1/cache/up-all"].iter().all(|x| conf.join("tabs").join(x).exists())), "the sandboxed programs did not start");
    Some(v)
}
fn until(mut f: impl FnMut() -> bool) -> bool {
    let t0 = std::time::Instant::now();
    while t0.elapsed().as_secs() < 25 {
        if f() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}
fn key(t: &Ctx, tab: &str, k: &str) -> String {
    let d = t.read(t.home().join(format!(".config/agentkit/tabs/{tab}/tab.tsv")));
    d.lines().filter_map(|l| l.strip_prefix(&format!("{k}\t"))).next_back().unwrap_or_default().to_string()
}
fn put(t: &Ctx, tab: &str, k: &str, v: &str) {
    let f = t.home().join(format!(".config/agentkit/tabs/{tab}/tab.tsv"));
    let d: String = t.read(&f).lines().filter(|l| !l.starts_with(&format!("{k}\t"))).map(|l| format!("{l}\n")).collect();
    t.w(&f, format!("{d}{k}\t{v}\n"));
}
fn sid(n: u32) -> String {
    format!("01a00000-0000-7000-8000-00000000000{n}")
}

fn gits(a: &[&str], d: &std::path::Path) -> bool {
    Command::new("git").arg("-C").arg(d).args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]).args(a).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}
/// the cells' folder made a repo, with one in it
fn repo(t: &Ctx) -> std::path::PathBuf {
    let wk = std::fs::canonicalize(t.dir()).unwrap().join("work");
    std::fs::create_dir_all(wk.join("wt/in")).unwrap();
    for d in [&wk, &wk.join("wt/in")] {
        let _ = Command::new("git").args(["init", "-q"]).arg(d).status();
    }
    wk
}

pub fn run(t: &mut Ctx) {
    with(t, |t, conf, fb, _| {
        refused(t, conf, fb);
        picked(t, conf, fb);
    });
}
pub fn go(t: &mut Ctx) {
    with(t, |t, conf, fb, _| {
        rounds(t, fb);
        there(t, conf, fb);
        #[cfg(unix)]
        born(t, conf, fb);
    });
}
pub fn role(t: &mut Ctx) {
    with(t, |t, conf, fb, log| {
        limits(t, conf, fb, log);
        only(t, conf, fb);
        open_role(t, conf, fb);
        out_role(t, conf, fb);
        unboxed(t, conf, fb);
        #[cfg(unix)]
        judge(t, conf, fb);
    });
}
/// an office of its own with a cell of each kind up, F run in it (three sections, swap_go.rs and swap_role.rs the others: they
/// run at once, and one alone took longer than all the rest of the suite)
fn with(t: &mut Ctx, f: impl Fn(&mut Ctx, &std::path::Path, &std::path::Path, &std::sync::Mutex<Vec<String>>)) {
    if t.win() {
        return t.skip("unix only (fake claude, codex, hc in sh)");
    }
    t.w(t.home().join(".config/git/ignore"), "his.log\n");
    let team = t.team();
    let tp = std::path::PathBuf::from(&team);
    t.w(tp.join("agents/free.md"), "---\nname: free\ntitle: 自由\ndescription: x\n---\n做事\n");
    t.w(tp.join("agents/held.md"), "---\nname: held\ntitle: 受限\ndescription: x\ntools:\n  deny: [Bash]\n---\n做事\n");
    // (the sample's shared list has an MCP tool, which Codex cannot be kept from: a list it can hold here)
    let ky = t.read(tp.join("kit.yaml"));
    t.w(tp.join("kit.yaml"), ky.replace("mcp__gerrit__submit_change", "Read(~/.ssh/**)"));
    // (#1508: limits on an MCP server's tools alone, a server kit link signs in to: a site here)
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let port = site(log.clone());
    t.w(tp.join("agents/lim.md"), "---\nname: lim\ntitle: 研究\ndescription: x\nmcp: [site]\ntools:\n  deny: [mcp__site__b]\n---\n做事\n");
    t.w(tp.join("mcp/site.yaml"), format!("description: x\ntype: http\nurl: http://127.0.0.1:{port}/mcp\nheaders_helper: kit link header site\nlink_scopes: [a:read]\n"));
    // (#1362: no limits, and a server of each kind)
    t.w(tp.join("agents/opn.md"), "---\nname: opn\ntitle: 後端\ndescription: x\nmcp: [site, tut]\n---\n做事\n");
    // (and nothing but MCP tools: kit's own cards, a script of this machine's, that site)
    t.w(tp.join("agents/oly.md"), "---\nname: oly\ntitle: 老師\ndescription: x\nmcp: [kit-task, tut, site]\nwake: 看有沒有題目\ntools:\n  only: [mcp__kit-task__show, mcp__tut__ask, mcp__tut__scr, mcp__site__a, WebFetch(domain:x.co)]\n  deny: [Bash]\n---\n教\n");
    t.w(tp.join("mcp/kit-task.yaml"), "description: x\ncommand: kit\nargs: [mcp-task]\n");
    t.w(tp.join("mcp/tut.yaml"), "description: x\ncommand: python3\nargs: [\"${HOME}/back/tut.py\"]\nenv:\n  TUTOR_CONF: \"${HOME}/tut.env\"\n");
    t.w(t.home().join("back/tut.py"), TUT);
    t.w(tp.join("agents/reviewer.md"), "---\nname: reviewer\ntitle: 審查\ndescription: x\n---\n審\n");
    t.w(tp.join("agents/server-root.md"), "---\nname: server-root\ntitle: 裝\ndescription: x\n---\n裝\n");
    t.w(tp.join("agents/security.md"), "---\nname: security\ntitle: 資安\ndescription: x\n---\n看\n");
    // (this test's own folder is in the one for temporary files, where GPT may write)
    let tmp = t.dir().join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    t.env("TMPDIR", &tmp);
    if let Some(n) = ports() {
        t.env("KIT_ASK_PORT", n.to_string());
    }
    let (d, conf) = (t.dir(), t.home().join(".config/agentkit"));
    let (fb, cx) = (d.join("fb"), d.join("cx"));
    for (n, s) in [("claude", CLAUDE), ("codex", CODEX), ("hc", HC)] {
        t.w(fb.join(n), s);
        exe(&fb.join(n));
    }
    t.w(fb.join("reply"), concat!(
        "{\"id\":1,\"result\":{}}\n",
        "{\"id\":2,\"result\":{\"account\":{\"type\":\"chatgpt\"},\"workspaceRouting\":{\"chatgptAccountId\":\"x\"},\"userId\":\"y\"}}\n",
        "{\"id\":3,\"result\":{\"accountId\":\"x\",\"ordinaryUsageAllowed\":true,\"rateLimits\":{\"limitId\":\"codex\",\"primary\":{\"usedPercent\":37,\"windowDurationMins\":300,\"resetsAt\":4000000000},\"secondary\":null}}}\n"));
    t.w(cx.join("auth.json"), "{}\n");
    t.w(conf.join("secret/link/site.json"), format!("{{\"access_token\":\"{TOK}\",\"refresh_token\":\"r\",\"expires_at\":4000000000}}\n"));
    t.w(fb.join("c2/office.conf"), "machine=hm\ntasks=hm2\n"); // (an office whose cards are on another machine)
    t.w(cx.join("config.toml"), "[mcp_servers.files]\ncommand = \"x\"\n");
    for (k, v) in [("FB", &fb), ("CODEX_HOME", &cx), ("AGENTKIT_CONFIG", &conf)] {
        t.env(k, v);
    }
    let kitbin = d.join("kitbin");
    t.path_first(&[&fb, &kitbin]);
    // (kit as an installer leaves it: a link in the account's own bin)
    #[cfg(unix)]
    {
        let bin = t.home().join(".local/bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::os::unix::fs::symlink(kitbin.join("kit"), bin.join("kit")).unwrap();
        t.path_first(&[&bin, &fb, &kitbin]);
    }
    t.kit(&["init", &team]);
    t.w(fb.join("own-hooks"), own_hooks(t));
    let my = t.read(conf.join("machine.yaml"));
    t.w(conf.join("machine.yaml"), format!("name: hm\n{}", my.lines().filter(|l| !l.starts_with("name:")).map(|l| format!("{l}\n")).collect::<String>()));
    t.w(conf.join("office.conf"), "machine=hm\nfence.deny=~/.keys, ~/Library/Application Support/x/key\n");
    t.w(conf.join("ctx/required-deny.txt"), "Read(~/.ssh/**)\nBash(gh auth token:*)\n");
    for k in ["KIT_RS_AS_BASH", "HC_TERMINAL_ID", "KIT_TAB", "HC_SCOPE", "HC_PEER"] {
        t.unenv(k);
    }
    t.env("KIT_RELAUNCH_WAIT", "1");
    // (Linux: this account's sockets, the core's among them)
    std::fs::create_dir_all(d.join("run/herdr-core")).unwrap();
    t.env("XDG_RUNTIME_DIR", d.join("run"));
    t.env("SOME_API_KEY", "LEAK");
    let work = d.join("work");
    std::fs::create_dir_all(&work).unwrap();
    // w1, w2, h1: the tab's program is kit open itself; s1: opened from a shell
    let (mut kids, mut ok): (Vec<Child>, bool) = (Vec::new(), true);
    for (n, tab, role) in [(1, "w1", "free"), (2, "s1", "free"), (3, "h1", "held"), (4, "n0", ""), (5, "l1", "lim"), (6, "o1", "oly"), (7, "j1", "reviewer"), (8, "p1", "opn")] {
        let conv = t.home().join(format!(".claude/projects/p/{}.jsonl", sid(n)));
        t.w(&conv, concat!(
            r#"{"type":"user","message":{"role":"user","content":"請修好 X"}}"#, "\n",
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":[{"type":"text","text":"TOOL-OUTPUT"}]}]}}"#, "\n",
            r#"{"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"X 修好了，在等 CI"}]}}"#, "\n"));
        let mut c = if tab == "s1" {
            let mut c = t.cmd(std::path::Path::new("/bin/sh"));
            c.args(["-c", "kit open claude --agent free --tab s1; :"]);
            c
        } else {
            let mut c = t.cmd(t.kit_exe());
            c.args(["open", "claude", "--tab", tab]);
            if !role.is_empty() {
                c.args(["--agent", role]);
            }
            c
        };
        let at = if tab == "j1" { d.join("jd") } else { work.clone() };
        std::fs::create_dir_all(&at).unwrap();
        kids.push(c.current_dir(&at).env("HC_TERMINAL_ID", tab).stdin(Stdio::null()).stdout(std::fs::File::create(fb.join(format!("out-{tab}"))).unwrap()).stderr(std::fs::File::create(fb.join(format!("err-{tab}"))).unwrap()).spawn().unwrap());
        let kid = std::cell::RefCell::new(kids.pop().unwrap());
        let up = until(|| !matches!(kid.borrow_mut().try_wait(), Ok(None)) || fb.join(format!("cl-{tab}.args")).is_file() && !key(t, tab, "pid").is_empty());
        let up = up && matches!(kid.borrow_mut().try_wait(), Ok(None));
        kids.push(kid.into_inner());
        // (kit open is still writing that file too: put again until it stays for half a second)
        let mut held = 0;
        until(|| {
            held = if key(t, tab, "session") == sid(n) { held + 1 } else { put(t, tab, "session", &sid(n)); 0 };
            std::thread::sleep(std::time::Duration::from_millis(100));
            held > 5
        });
        if !up {
            ok = false;
            t.check(&format!("swap: {tab}'s Claude is up"), false, &[&key(t, tab, "pid"), &t.read(fb.join(format!("err-{tab}")))]);
        }
    }
    if ok {
        f(t, &conf, &fb, &log);
    }
    for tab in ["w1", "s1", "h1", "n0", "l1", "o1", "j1", "p1"] {
        t.w(fb.join(format!("quit-{tab}")), "");
        let _ = std::fs::remove_file(conf.join(format!("tabs/{tab}/swap")));
        if let Ok(p) = key(t, tab, "pid").parse::<u32>() {
            let _ = Command::new("kill").arg(p.to_string()).stderr(Stdio::null()).status();
        }
    }
    for mut k in kids {
        let _ = (k.kill(), k.wait());
    }
    let _ = Command::new("pkill").arg("-f").arg(&fb).stderr(Stdio::null()).status(); // (the fakes' own folder: none left behind)
}

/// what the sandbox's arguments A let of X: as the nearest path above it they name (Linux says nothing of one read only already)
fn mode(a: &str, x: &std::path::Path) -> String {
    let l = a.lines().find_map(|l| l.split_once(".filesystem={")).map_or("", |x| x.1).trim_end_matches('}');
    let mut best = (0, l.split(',').next().and_then(|x| x.split_once('=')).map_or("", |x| x.1).trim_matches('"').to_string());
    for e in l.split("\",\"").skip(1) {
        let Some((d, how)) = e.trim_end_matches('"').split_once("\"=\"") else { continue };
        let n = std::path::Path::new(d).components().count();
        if x.starts_with(d) && n >= best.0 {
            best = (n, how.to_string());
        }
    }
    best.1
}
const TOK: &str = "FAKE-SITE-TOKEN";
/// the first of the 50 ports the CI's Mac lets this account reach (its sandbox refuses any other): kit's own from here (KIT_ASK_PORT)
fn ports() -> Option<u16> {
    std::env::var("CI_PORT_BASE").ok()?.parse().ok()
}
/// an MCP server over http with tools a, b and c, for who has TOK: LOG has each request (its path, what was asked)
fn site(log: std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> u16 {
    use std::io::{BufRead, BufReader, Read, Write};
    let l = ports().map_or_else(|| std::net::TcpListener::bind("127.0.0.1:0").unwrap(), |n| (n + 40..n + 50).find_map(|p| std::net::TcpListener::bind(("127.0.0.1", p)).ok()).expect("a port of the CI's"));
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let mut r = BufReader::new(&c);
            let (mut head, mut n) = (String::new(), 0);
            while r.read_line(&mut head).unwrap_or(0) > 2 {
                n = head.lines().last().and_then(|h| h.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(n);
            }
            let mut b = vec![0u8; n];
            let _ = r.read_exact(&mut b);
            let b = String::from_utf8_lossy(&b).to_string();
            log.lock().unwrap().push(format!("{} {b}", head.split(' ').nth(1).unwrap_or("")));
            let (code, o) = if !head.contains(&format!("Bearer {TOK}")) {
                ("401 No", String::new())
            } else if b.contains("tools/list") {
                ("200 OK", r#"{"jsonrpc":"2.0","id":1,"result":{"tools":[{"name":"a","description":"x","inputSchema":{"type":"object"}},{"name":"b","inputSchema":{}},{"name":"c","inputSchema":{}}]}}"#.into())
            } else if b.contains("GO-ELSEWHERE") {
                ("302 Found\r\nLocation: /other", String::new())
            } else {
                ("200 OK", r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"SITE-DID"}]}}"#.into())
            };
            let _ = write!(c, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{o}", o.len());
        }
    });
    port
}
/// (#1508) a role with limits on an MCP server's tools: GPT has that server by way of kit mcp-gate alone, with the same limits
fn limits(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path, log: &std::sync::Mutex<Vec<String>>) {
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    let pid = key(t, "l1", "pid");
    // Codex has a tool of that server more than the role may use, or the server otherwise than kit wrote it: Claude stays
    t.w(fb.join("extra"), "mcp__site__b");
    let more = t.kit(&["tab", "use", "l1", "codex"]);
    std::fs::remove_file(fb.join("extra")).unwrap();
    t.w(fb.join("odd"), "");
    let odd = t.kit(&["tab", "use", "l1", "codex"]);
    std::fs::remove_file(fb.join("odd")).unwrap();
    // (a server with no tool to its name: what it says, its files, would be read all the same)
    t.w(fb.join("plus"), "res");
    let plus = t.kit(&["tab", "use", "l1", "codex"]);
    std::fs::remove_file(fb.join("plus")).unwrap();
    t.check("swap: a role with limits: not when Codex would open one server more, none of its tools seen", plus.rc == 1 && plus.has("多開了 MCP「res」") && key(t, "l1", "pid") == pid, &[&plus]);
    // (it stops to ask whether the folder is trusted: said so at once, not after a minute of nothing)
    t.w(fb.join("untrusted"), "");
    let (at, no) = (std::time::Instant::now(), t.kit(&["tab", "use", "l1", "codex"]));
    std::fs::remove_file(fb.join("untrusted")).unwrap();
    t.check("swap: Codex asks whether to trust the folder: not changed, that said as the reason", no.rc == 1 && no.has("還沒信任這個資料夾") && at.elapsed().as_secs() < 45 && key(t, "l1", "pid") == pid, &[&no]);
    t.check("swap: a role with limits: not when Codex says it has one tool more, or its server is not as kit wrote it",
        more.rc == 1 && more.has("mcp__site__b") && odd.rc == 1 && odd.has("跟 kit 給的不一樣") && key(t, "l1", "pid") == pid, &[&more, &odd]);
    // (a server of the account's own that office.conf lets into GPT's cells: not into one whose role has limits)
    let (oc, cx) = (conf.join("office.conf"), t.dir().join("cx/config.toml"));
    let (was_oc, was_cx) = (t.read(&oc), t.read(&cx));
    // (and its own folder shut to GPT: to this one too, which has a shell)
    let own = key(t, "l1", "dir");
    t.w(&oc, format!("{}\nfence.mcp=loc\n", was_oc.replace("fence.deny=", &format!("fence.deny={own}, "))));
    t.w(&cx, format!("{was_cx}\n[mcp_servers.loc]\ncommand = \"x\"\n"));
    let c = t.kit(&["tab", "use", "l1", "codex", "--check"]);
    let o = t.kit(&["tab", "use", "l1", "codex"]);
    let (ca, ask) = (args(t, "cx-l1"), args(t, "ask"));
    t.w(&oc, was_oc);
    t.w(&cx, was_cx);
    t.check("swap: a folder of fence.deny stays shut to the cell that works in it, when its role has a shell", own.starts_with('/') && mode(&ca, std::path::Path::new(&own)) == "deny", &[&own, &ca]);
    t.check("swap: a role with limits: the account's own MCP servers are all off, those of fence.mcp too", ca.contains("mcp_servers.loc.enabled=false") && ca.contains("features.image_generation=false"), &[&ca]);
    // (what it was asked with is what it is opened with, but for the model that asks)
    let set = |a: &str| -> Vec<String> {
        let l: Vec<&str> = a.lines().collect();
        l.windows(2).filter(|w| w[0] == "-c" || w[0] == "-m").map(|w| w[1].to_string()).filter(|x| !["kit_ask", "check_for_update_on_startup=", "history.persistence="].iter().any(|k| x.contains(k))).collect()
    };
    let gate = format!("args=[\"mcp-gate\", \"l1\", \"site\"], default_tools_approval_mode=\"approve\", disabled_tools=[\"b\"]}}");
    t.check("swap: a role with limits on an MCP server's tools goes to GPT, which is told of kit mcp-gate alone, and was asked with the same settings",
        c.rc == 0 && !c.has("沒有這幾個 MCP") && o.rc == 0 && key(t, "l1", "tool") == "codex" && ca.contains(&gate) && !ca.contains("http://127.0.0.1") && set(&ca) == set(&ask) && set(&ca).len() > 5
            && t.read(fb.join("ask.env")) == ". unset unset\n" && mode(&ca, &conf.join("secret/link/site.json")) == "deny", &[&c, &o, &ca, &ask]);
    // (GPT writes another role in tab.tsv: the mark's holds)
    let was = key(t, "l1", "agent");
    put(t, "l1", "agent", "free");
    log.lock().unwrap().clear();
    let q = |i: u32, m: &str, p: &str| format!("{{\"jsonrpc\":\"2.0\",\"id\":{i},\"method\":\"{m}\",\"params\":{p}}}\n");
    let say = [q(1, "initialize", "{\"protocolVersion\":\"2025-06-18\"}"), "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n".into(), q(2, "tools/list", "{}"), q(3, "tools/call", "{\"name\":\"b\",\"arguments\":{}}"),
        q(4, "tools/call", "{\"name\":\"a\",\"arguments\":{\"x\":\"1 \\\"2\\\" \\\\n\"}}"), q(5, "resources/list", "{}"), q(6, "prompts/list", "{}"), q(7, "tools/call", "{\"name\":\"c\",\"arguments\":{\"x\":\"GO-ELSEWHERE\"}}")].concat();
    let g = t.kit_in(&say, &["mcp-gate", "l1", "site"]);
    put(t, "l1", "agent", &was);
    let l: Vec<String> = g.text().lines().map(String::from).collect();
    let at = |i: usize| l.get(i).cloned().unwrap_or_default();
    let asked = log.lock().unwrap().join("\n");
    t.check("kit mcp-gate: lists and calls what the role may use, nothing else; goes nowhere it is sent on to; the token is in no word of it",
        l.len() == 7 && at(1).contains("\"a\"") && at(1).contains("\"c\"") && !at(1).contains("\"b\"") && at(2).contains("不能用這支工具") && at(3).contains("SITE-DID") && at(4).contains("no such method") && at(5).contains("no such method") && at(6).contains("HTTP 302")
            && !asked.contains("\"b\"") && !asked.contains("/other") && asked.contains(r#""x": "1 \"2\" \\n""#) && !g.has(TOK) && !ca.contains(TOK) && !ask.contains(TOK), &[&g, &asked]);
    let _ = std::fs::rename(conf.join("secret/link/site.json"), conf.join("secret/link/x"));
    let shut = t.kit_in(&q(1, "tools/list", "{}"), &["mcp-gate", "l1", "site"]);
    let _ = std::fs::rename(conf.join("secret/link/x"), conf.join("secret/link/site.json"));
    let b = t.kit(&["tab", "use", "l1", "claude"]);
    t.check("kit mcp-gate: no login it can read: said, no tools; back to the same conversation", shut.has("還沒連結") && b.rc == 0 && key(t, "l1", "tool") == "claude" && args(t, "cl-l1").contains(&format!("--resume\n{}", sid(5))), &[&shut, &b]);
    let _ = std::fs::remove_file(fb.join("keys"));
}
/// (#1362) a role with no limits: its server over http goes with it by way of kit mcp-gate, when fence.gate names it and this machine
/// is signed in to it; its program never; else it is opened as any other, fence.mcp's servers with it
fn open_role(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path) {
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    let (oc, cx, yaml) = (conf.join("office.conf"), t.dir().join("cx/config.toml"), std::path::PathBuf::from(t.team()).join("mcp/site.yaml"));
    let (was_oc, was_cx, was_y) = (t.read(&oc), t.read(&cx), t.read(&yaml));
    t.w(&cx, format!("{was_cx}\n[mcp_servers.loc]\ncommand = \"x\"\n"));
    let (with, link) = (format!("{was_oc}\nfence.mcp=loc\nfence.gate=site, tut\n"), conf.join("secret/link/site.json"));
    let check = |t: &mut Ctx| {
        let _ = std::fs::remove_file(fb.join("ask.args"));
        let c = t.kit(&["tab", "use", "p1", "codex", "--check"]);
        (c, t.read(fb.join("ask.args")))
    };
    let as_any = |a: &str| a.contains("mcp_servers.files.enabled=false") && !a.contains("mcp-gate") && !a.contains("mcp_servers.loc.enabled=false");
    // (signed in to by the program's name too: it is not taken all the same)
    let tut = conf.join("secret/link/tut.json");
    std::fs::copy(&link, &tut).unwrap();
    t.w(&oc, format!("{was_oc}\nfence.mcp=loc\nfence.gate=other\n"));
    let (c, a) = check(t);
    t.check("swap: a role with no limits, its server not in fence.gate: none of its servers, those of fence.mcp as for any (#1362)", c.rc == 0 && c.has("site") && as_any(&a), &[&c, &a]);
    t.w(&oc, &with);
    std::fs::rename(&link, conf.join("secret/link/x")).unwrap();
    let (c, a) = check(t);
    std::fs::rename(conf.join("secret/link/x"), &link).unwrap();
    t.check("swap: ... nor when this machine is not signed in to it", c.rc == 0 && c.has("site") && as_any(&a), &[&c, &a]);
    t.w(fb.join("extra"), "mcp__site__zz");
    let (c, _) = check(t);
    std::fs::remove_file(fb.join("extra")).unwrap();
    t.check("swap: ... not changed when Codex has one tool of it more", c.rc == 1 && c.has("mcp__site__zz"), &[&c]);
    t.w(&yaml, was_y.lines().map(|l| if l.starts_with("url:") { "url: http://127.0.0.1:1/mcp\n".into() } else { format!("{l}\n") }).collect::<String>());
    let (c, _) = check(t);
    t.w(&yaml, was_y);
    t.check("swap: ... nor when the server cannot be asked which it has", c.rc == 1 && c.has("連不上 site"), &[&c]);
    let o = t.kit(&["tab", "use", "p1", "codex"]);
    let a = args(t, "cx-p1");
    let q = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\",\"params\":{}}\n";
    let (s, r) = (t.kit_in(q, &["mcp-gate", "p1", "site"]), t.kit_in(q, &["mcp-gate", "p1", "tut"]));
    let b = t.kit(&["tab", "use", "p1", "claude"]);
    let _ = std::fs::remove_file(tut);
    t.w(&oc, was_oc);
    t.w(&cx, was_cx);
    t.check("swap: a role with no limits: its server by way of kit mcp-gate, all its tools; no program of its, no other server; Codex's own tools as they were",
        o.rc == 0 && a.contains("args=[\"mcp-gate\", \"p1\", \"site\"]") && !a.contains("\"tut\"") && !a.contains("tut.py") && a.contains("mcp_servers.loc.enabled=false") && !a.contains("features.image_generation=false") && !a.contains("disabled_tools") && !a.contains(TOK) && mode(&a, &link) == "deny"
            && ["\"a\"", "\"b\"", "\"c\""].iter().all(|x| s.has(x)) && !s.has(TOK) && r.rc == 1 && r.has("fence.gate") && b.rc == 0 && key(t, "p1", "tool") == "claude", &[&o, &a, &s, &r, &b]);
}
/// (#1536) kit's own server of fixed actions goes to GPT with a role office.conf's out. names, beside what it has; to Claude too
fn out_role(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path) {
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    let oc = conf.join("office.conf");
    let was = t.read(&oc);
    let check = |t: &mut Ctx, x: &str| t.kit(&["tab", "use", x, "codex", "--check"]);
    t.w(&oc, format!("{was}\nfence.gate=site\nout.opn=emu\nout.lim=emu\n"));
    let c = check(t, "p1");
    let a = t.read(fb.join("ask.args"));
    let l = check(t, "l1");
    let la = t.read(fb.join("ask.args"));
    t.check("swap: a role with a line of out. has kit mcp-out with GPT, beside its own server; one with tool limits has not (#1536)",
        c.rc == 0 && a.contains("args=[\"mcp-out\", \"p1\"]") && a.contains("args=[\"mcp-gate\", \"p1\", \"site\"]") && l.rc == 0 && !la.contains("mcp-out"), &[&c, &a, &l, &la]);
    t.w(fb.join("extra"), "mcp__kit_out__sh");
    let m = check(t, "p1");
    std::fs::remove_file(fb.join("extra")).unwrap();
    t.w(fb.join("odd"), "");
    let o = check(t, "p1");
    std::fs::remove_file(fb.join("odd")).unwrap();
    t.w(&oc, format!("{was}\nfence.gate=site\n"));
    t.w(fb.join("plus"), "kit-out");
    let p = check(t, "p1");
    std::fs::remove_file(fb.join("plus")).unwrap();
    t.check("swap: ... not changed when Codex has a tool of it more, another command by its name, or it with no such line",
        m.rc == 1 && m.has("多了 mcp__kit_out__sh") && o.rc == 1 && o.has("跟 kit 給的不一樣") && p.rc == 1 && p.has("kit-out"), &[&m, &o, &p]);
    t.w(&oc, format!("{was}\nfence.gate=site\nout.opn=emu\n"));
    let g = t.kit(&["tab", "use", "p1", "codex"]);
    let ga = args(t, "cx-p1");
    let b = t.kit(&["tab", "use", "p1", "claude"]);
    let mj = t.read(conf.join("tabs/p1/run/mcp.json"));
    t.w(&oc, was);
    t.check("swap: ... opened with it, and Claude after it too", g.rc == 0 && ga.contains("args=[\"mcp-out\", \"p1\"]") && b.rc == 0 && mj.contains("\"kit-out\"") && mj.contains("[\"mcp-out\", \"p1\"]"), &[&g, &ga, &b, &mj]);
}
/// Codex's answer of the hooks kit sync wrote, each trusted
fn own_hooks(t: &Ctx) -> String {
    let py = r#"import json, re, sys
f = sys.argv[1]
for ev, l in json.load(open(f))["hooks"].items():
    for i, e in enumerate(l):
        for j, h in enumerate(e["hooks"]):
            print("," + json.dumps({"key": "%s:%s:%d:%d" % (f, re.sub("(?<!^)([A-Z])", r"_\1", ev).lower(), i, j), "eventName": ev[0].lower() + ev[1:], "handlerType": "command", "matcher": e.get("matcher"), "command": h["command"], "timeoutSec": h["timeout"], "async": False, "sourcePath": f, "source": "user", "pluginId": None, "isManaged": False, "enabled": True, "currentHash": "sha256:" + "7" * 64, "trustStatus": "trusted"}), end="")
"#;
    let o = Command::new("python3").args(["-c", py]).arg(t.dir().join("cx/hooks.json")).output().unwrap();
    String::from_utf8_lossy(&o.stdout).to_string()
}
/// (#1536) office.conf's fence.open: the GPT of such a role is in no sandbox, as its Claude is, and only with each of kit's own
/// hooks trusted; never one with tool limits, a reviewer's, one with no role
fn unboxed(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path) {
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    let oc = conf.join("office.conf");
    let was = t.read(&oc);
    let (own, all) = (fb.join("own-hooks"), own_hooks(t));
    let go = |t: &mut Ctx, x: &str| t.kit(&["tab", "use", x, "codex"]);
    let back = |t: &mut Ctx, x: &str| t.kit(&["tab", "use", x, "claude"]);
    let free = |a: &str| a.contains("sandbox_mode=\"danger-full-access\"") && !a.contains("default_permissions") && !a.contains("permissions.");
    std::fs::remove_file(&own).unwrap();
    let boxed = go(t, "w1");
    t.check("swap: one in the sandbox neither, without kit's hook before a command (#1536)", boxed.rc == 1 && boxed.has("kit 自己的掛鉤") && key(t, "w1", "tool") == "claude", &[&boxed]);
    // (its two lists: none there, one it cannot read)
    t.w(&oc, format!("{was}\nfence.open=*\n"));
    let bare = go(t, "w1");
    t.w(&oc, format!("{was}\nfence.open=*\nshut.deny=~/.netrc, here\nshut.cells=-\n"));
    let odd = go(t, "w1");
    t.check("swap: a role that is in no sandbox with GPT: not opened without office.conf's shut.deny, nor with a line of it kit cannot read (#1536)",
        bare.rc == 1 && bare.has("沒有 shut.deny") && odd.rc == 1 && odd.has("看不懂：here") && key(t, "w1", "tool") == "claude", &[&bare, &odd]);
    t.w(&oc, format!("{was}\nfence.open=*\nshut.deny=~/.netrc\nshut.cells=-\n"));
    let none = go(t, "w1");
    t.w(&own, all.replacen("\"trustStatus\": \"trusted\"", "\"trustStatus\": \"modified\"", 1));
    let part = go(t, "w1");
    t.check("swap: a role that is in no sandbox with GPT: not changed while Codex has not all of kit's own hooks trusted (#1536)",
        all.matches("trusted").count() == 6 && [&none, &part].iter().all(|x| x.rc == 1 && x.has("kit 自己的掛鉤")) && key(t, "w1", "tool") == "claude", &[&all, &none, &part]);
    t.w(&own, &all);
    // (it leaves a program running, let go of. By trap: macOS's nohup runs nothing where there is no console, as in a CI's account)
    t.w(fb.join("leaves"), "");
    let o = go(t, "w1");
    std::fs::remove_file(fb.join("leaves")).unwrap();
    let left = t.read(fb.join("left"));
    let up = |p: &str| Command::new("kill").args(["-0", p.trim()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    let (was_up, list) = (up(&left), t.kit(&["tab", "list"]));
    let (a, e) = (args(t, "cx-w1"), t.read(fb.join("cx-w1.box")));
    let (h, m) = (t.read(fb.join("cx-w1.env")), t.read(conf.join("tabs/w1/handoff.md")));
    let b = back(t, "w1");
    t.check("swap: ... with them: no sandbox, no stand-ins for ssh and hc, git's ssh its own, the keys of the environment taken out all the same; told so",
        o.rc == 0 && free(&a) && a.contains("approval_policy=\"never\"") && a.contains("features.plugins=false") && m.contains("這格不關沙箱") && e.starts_with("boxed=0 ") && !e.contains("/gate") && h.trim() == "unset" && b.rc == 0 && key(t, "w1", "tool") == "claude", &[&o, &a, &e, &h, &m, &b]);
    let sl = t.read(conf.join("swap.log"));
    t.check("swap: ... what it left running is ended before Claude is there; the list and the log say it was in none", was_up && !up(&left) && sl.contains("GPT 留下的程式結束了：sleep") && sl.contains("這次的 GPT 不關沙箱") && list.lines().any(|l| l.starts_with("w1\t") && l.contains("不關沙箱")), &[&left, &was_up, &sl, &list]);
    // (one with limits, a reviewer's, one with no role: asked as ever)
    let _ = std::fs::remove_file(fb.join("fence.args"));
    let l = t.kit(&["tab", "use", "l1", "codex", "--check"]);
    let la = t.read(fb.join("fence.args"));
    let _ = std::fs::remove_file(fb.join("fence.args"));
    let n = t.kit(&["tab", "use", "n0", "codex", "--check"]);
    let na = t.read(fb.join("fence.args"));
    let _ = std::fs::remove_file(fb.join("fence.args"));
    t.w(&oc, format!("{was}\nfence.open=*\nshut.deny=~/.netrc\nshut.cells=-\nswap.review=j1\n"));
    let rv = t.home().join("reviewer");
    std::fs::create_dir_all(&rv).unwrap();
    let j = t.kit(&["tab", "use", "j1", "codex", "--check"]);
    let ja = t.read(fb.join("fence.args"));
    let _ = std::fs::remove_dir(&rv);
    t.check("swap: ... never one with tool limits, a reviewer, one with no role: in the sandbox as before",
        [&l, &n, &j].iter().all(|x| x.rc == 0) && [&la, &na, &ja].iter().all(|x| x.contains("permissions")), &[&l, &la, &n, &na, &j, &ja]);
    t.w(&oc, format!("{was}\nfence.open=other\nshut.deny=~/.netrc\nshut.cells=-\n"));
    let o = go(t, "w1");
    let (a, e) = (args(t, "cx-w1"), t.read(fb.join("cx-w1.box")));
    let b = back(t, "w1");
    t.check("swap: ... nor one fence.open does not name", o.rc == 0 && !free(&a) && a.contains("default_permissions") && e.starts_with("boxed=1 ") && b.rc == 0, &[&o, &a, &e, &b]);
    // (the hook before a command: kit's words outside are refused in the sandbox only)
    let note = conf.join("ctx/gpt-swap/.open/w1");
    t.env("KIT_TAB", "w1");
    for (x, noted, no) in [("1", true, true), ("0", true, false), ("0", false, true), ("", true, true)] {
        let _ = std::fs::remove_file(&note);
        if noted {
            t.w(&note, "1\n");
        }
        t.env("KIT_BOXED", x);
        let g = t.kit_in(r#"{"tool_name":"Bash","cwd":"/","tool_input":{"command":"cd / && bash -c 'ssh -V'"}}"#, &["codex-guard"]);
        let k = t.kit_in(r#"{"tool_name":"apply_patch","cwd":"/","tool_input":{"command":"*** Begin Patch\n*** Update File: ~/.ssh/a\n"}}"#, &["codex-guard"]);
        t.check(&format!("codex-guard: KIT_BOXED={x}, kit's own note {noted}: ssh {}, a key's file never", if no { "refused" } else { "runs" }), g.has("這格在沙箱裡") == no && k.has("不能讀也不能改"), &[&g, &k]);
    }
    // (a list gone while one is open: nothing runs, until it is there again; one in the sandbox goes on)
    let ls = |t: &mut Ctx, x: &str| {
        t.env("KIT_BOXED", x);
        t.kit_in(r#"{"tool_name":"Bash","cwd":"/","tool_input":{"command":"ls"}}"#, &["codex-guard"])
    };
    t.w(&note, "1\n");
    t.w(&oc, format!("{was}\nfence.open=*\n"));
    let gone = ls(t, "0");
    let _ = std::fs::remove_file(&note);
    let inside = ls(t, "1");
    t.w(&note, "1\n");
    t.w(&oc, format!("{was}\nfence.open=*\nshut.deny=~/.netrc\nshut.cells=-\n"));
    let again = ls(t, "0");
    t.check("codex-guard: in no sandbox, with a list it cannot read: no command at all; there again: runs", gone.has("沒有 shut.deny") && !inside.has("deny") && !again.has("deny"), &[&gone, &inside, &again]);
    t.unenv("KIT_BOXED");
    t.unenv("KIT_TAB");
    let _ = std::fs::remove_file(note);
    t.w(&oc, was);
}
/// (#1508) a role with nothing but MCP tools: Codex's own are off, its servers all go by way of kit mcp-gate, a program's too
fn only(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path) {
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    let (pid, oc) = (key(t, "o1", "pid"), conf.join("office.conf"));
    // one of Codex's own left on; that script where some cell's GPT writes
    t.w(fb.join("extra"), "exec_command");
    let more = t.kit(&["tab", "use", "o1", "codex"]);
    std::fs::remove_file(fb.join("extra")).unwrap();
    let was = t.read(&oc);
    t.w(&oc, format!("{was}\nfence.work.free=~/x, ~/back\n"));
    let near = t.kit(&["tab", "use", "o1", "codex", "--check"]);
    t.w(&oc, was);
    t.check("swap: only MCP tools: not when Codex has one of its own left, or a server's program lies where GPT may write",
        more.rc == 1 && more.has("exec_command") && near.rc == 1 && near.has("寫得到的資料夾") && near.has("tut") && key(t, "o1", "pid") == pid, &[&more, &near]);
    let ty = std::path::PathBuf::from(t.team()).join("mcp/tut.yaml");
    let tut = t.read(&ty);
    let with = |t: &Ctx, x: &str| {
        t.w(&ty, format!("{tut}  {x}: \"ask\"\n"));
        t.kit(&["tab", "use", "o1", "codex", "--check"])
    };
    let (few, api) = (with(t, "CHIEF_MCP_ONLY"), with(t, "CHIEF_API"));
    t.w(&ty, tut);
    t.check("swap: only MCP tools: a program told which few tools to open goes; one told where to connect does not", few.rc == 0 && api.rc == 1 && api.has("不是 kit 認得的寫法"), &[&few, &api]);
    // (its own folder shut to the other cells, and one in it: Codex reads AGENTS.md in the first, and ends when it may not. Each is
    // there: on Linux one that is not, where GPT can make none, is not named)
    let (own, was) = (key(t, "o1", "dir"), t.read(&oc));
    std::fs::create_dir_all(std::path::Path::new(&own).join("in")).unwrap();
    // (the folder it lies in shut: the rest of that stays so)
    let above = std::path::Path::new(&own).parent().unwrap().display().to_string();
    t.w(&oc, was.replace("fence.deny=", &format!("fence.deny={above}, {own}, ")));
    let _ = std::fs::remove_file(fb.join("ask.args"));
    let up = t.kit(&["tab", "use", "o1", "codex", "--check"]);
    let ua = args(t, "ask");
    t.w(&oc, was.replace("fence.deny=", &format!("fence.deny={own}/, {own}/in, ")));
    let c = t.kit(&["tab", "use", "o1", "codex", "--check"]);
    t.w(fb.join("screen-o1"), "⏺ 好了\n\n────────\n❯ HALF-TYPED 我的股票\n────────\n");
    let o = t.kit(&["tab", "use", "o1", "codex"]);
    let _ = std::fs::remove_file(fb.join("screen-o1"));
    t.w(&oc, was);
    let (ca, m) = (args(t, "cx-o1"), t.read(conf.join("ctx/gpt-swap/models.json")));
    t.check("swap: only MCP tools: Codex's own are off, its models bring none; each server is kit mcp-gate; told what to do now in place of a file it cannot read, and that a WebFetch of one site is not there",
        c.rc == 0 && !c.has("沒有這幾個 MCP") && o.rc == 0 && key(t, "o1", "tool") == "codex" && ["features.unified_exec=false", "features.view_image=false", "agents.enabled=false", "web_search=\"disabled\""].iter().all(|x| ca.lines().any(|l| l == *x))
            && ["kit-task", "tut", "site"].iter().all(|n| ca.contains(&format!("args=[\"mcp-gate\", \"o1\", \"{n}\"]"))) && !ca.contains("tut.py") && !ca.contains("handoff.md") && ca.trim_end().ends_with("看有沒有題目") && ca.contains("檔案、網頁搜尋。這次也沒有 WebFetch(domain:x.co)")
            && m.trim_end() == r#"{"models": [{"slug": "a", "shell_type":"disabled", "apply_patch_tool_type":null, "experimental_supported_tools":[], "note": "\"shell_type\": \"z\""}, {"slug": "b","shell_type":"disabled"}]}"#
            && mode(&ca, &conf.join("ctx/gpt-swap/models.json")) == "read", &[&c, &o, &ca, &m]);
    // (the record of it, which other cells can read and this one cannot: w1's has what was said, tried further on)
    let said = t.read(conf.join("tabs/o1/handoff.md"));
    t.check("swap: only MCP tools: nothing of what was said in the record", said.starts_with("# 交接單 ") && !said.contains("請修好 X") && !said.contains("X 修好了") && said.contains("還沒送出的字") && !said.contains("HALF-TYPED"), &[&said]);
    let own = std::path::Path::new(&own);
    t.check("swap: only MCP tools: its own folder, shut to the others by fence.deny, is not to itself; what is shut in it is, and the rest of a folder it lies in",
        mode(&ca, own) != "deny" && mode(&ca, &own.join("in/x")) == "deny" && mode(&ca, &conf.join("secret/x")) == "deny" && [".words-*", ".draft-*"].iter().all(|x| ca.contains(&format!("{}\"=\"deny\"", conf.join("relaunch").join(x).display()))) && mode(&ua, &own.with_file_name("other/x")) == "deny" && up.rc == 0, &[&ca, &ua, &up]);
    let q = |i: u32, m: &str, p: &str| format!("{{\"jsonrpc\":\"2.0\",\"id\":{i},\"method\":\"{m}\",\"params\":{p}}}\n");
    let call = |i: u32, n: &str, x: &str| q(i, "tools/call", &format!("{{\"name\":\"{n}\",\"arguments\":{{\"x\":\"{x}\"}}}}"));
    let _ = std::fs::remove_file(t.home().join("tut.log"));
    t.env("PYTHONPATH", "/LEAK");
    t.env("HC_TERMINAL_ID", "w1");
    let g = t.kit_in(&[q(1, "tools/list", "{}"), call(2, "hid", ""), call(3, "ask", "1"), call(4, "ask", "die"), call(5, "ask", "2")].concat(), &["mcp-gate", "o1", "tut"]);
    t.unenv("PYTHONPATH");
    t.unenv("HC_TERMINAL_ID");
    let l: Vec<String> = g.text().lines().map(String::from).collect();
    let at = |i: usize| l.get(i).cloned().unwrap_or_default();
    let ran = t.read(t.home().join("tut.log"));
    // (HOME, PATH, LANG, its own; what the system puts in by itself aside)
    let env = ran.lines().next().unwrap_or("").split("\"conf\"").next().unwrap_or("").to_string();
    t.check("kit mcp-gate: a server that is a program: the role's tools of it alone; told which cell it is for, whoever says another; with nothing of the caller's, nothing of its folder; what else it says is no answer; gone, a new one",
        l.len() == 5 && at(0).contains("\"ask\"") && !at(0).contains("\"hid\"") && !at(0).contains("\"scr\"") && at(1).contains("不能用這支工具") && at(2).contains("TUT-DID-ask") && at(3).contains("自己結束了") && at(4).contains("TUT-DID-ask") && !g.has("roots/list") && !g.has("words of")
            && ran.lines().count() == 2 && !ran.contains("PYTHONPATH") && !env.contains("KIT") && !env.contains("SOME_API_KEY") && ran.matches("\"who\": \"o1\"").count() == 2 && ran.contains("\"cwd\": \"/\", \"alone\": 1") && ran.contains("home/tut.env"), &[&g, &ran]);
    let k = t.kit_in(&[q(1, "tools/list", "{}"), call(2, "reply", ""), call(3, "show", "")].concat(), &["mcp-gate", "o1", "kit-task"]);
    t.check("kit mcp-gate: kit's own cards: the tools the role has of them alone", k.has("\"show\"") && !k.has("\"reply\"") && k.has("不能用這支工具") && k.has("task 要給卡號"), &[&k]);
    // ---------- a conversation of its own for each round ----------
    let was = key(t, "o1", "pid");
    let n = t.read(fb.join("cl-o1.n")).lines().count();
    let w = t.kit(&["tab", "wake", "o1"]);
    let (wa, now) = (args(t, "cx-o1"), key(t, "o1", "pid"));
    t.w(fb.join("gst-o1"), "");
    let busy = t.kit(&["tab", "wake", "o1"]);
    std::fs::remove_file(fb.join("gst-o1")).unwrap();
    t.check("kit tab wake: GPT in the cell: opened again, limits and all, the role's line its first words; not while it is at work",
        w.rc == 0 && now != was && key(t, "o1", "tool") == "codex" && !wa.contains("resume") && wa.contains("features.shell_tool=false") && wa.lines().last().is_some_and(|l| l.starts_with("看有沒有題目（") && !l.contains("換了程式"))
            && busy.rc == 5 && key(t, "o1", "pid") == now && t.read(fb.join("cl-o1.n")).lines().count() == n, &[&w, &busy, &wa, &t.read(conf.join("swap.log"))]);
    // (another Codex since, and its sandbox does not hold: the one there is not ended)
    t.w(fb.join("codex"), format!("{CODEX}# 2\n"));
    t.w(fb.join("fence-open"), "");
    let no = t.kit(&["tab", "wake", "o1"]);
    std::fs::remove_file(fb.join("fence-open")).unwrap();
    let same = key(t, "o1", "pid") == now && t.read(fb.join("cl-o1.n")).lines().count() == n;
    let yes = t.kit(&["tab", "wake", "o1"]);
    t.check("kit tab wake: Codex is another version since: its sandbox is tried before the one there is ended", no.rc != 0 && same && yes.rc == 0 && key(t, "o1", "pid") != now, &[&no, &yes, &t.read(conf.join("swap.log"))]);
    // (a role that may search and open pages has Codex's one tool for both; one that may only search, not)
    let f = std::path::PathBuf::from(t.team()).join("agents/oly.md");
    let role = t.read(&f);
    t.w(&f, role.replace("WebFetch(domain:x.co)", "WebSearch"));
    let find = t.kit(&["tab", "use", "o1", "codex", "--check"]);
    t.w(&f, role.replace("WebFetch(domain:x.co)]", "WebSearch, WebFetch]\n  seen_urls: [\" mcp__tut__ask \"]"));
    let both = t.kit(&["tab", "wake", "o1"]);
    let wa = args(t, "cx-o1");
    // (tools.seen_urls: what Codex wrote down of its searches in that conversation; the shape of a line is Codex 0.180.0's)
    let (th, other) = ("01a2ce27-069e-7da1-823b-e751b8a52e47", "01a2ce27-069e-7da1-823b-e751b8a52e48");
    let line = |of: &str, kind: &str, refs: &[(&str, &str)]| {
        let r: Vec<String> = refs.iter().map(|(r, u)| format!("{{\"type\":\"text_result\",\"ref_id\":\"{r}\",\"snippet\":\"https://snip.org/\",\"url\":\"{u}\"}}")).collect();
        format!("{{\"timestamp\":\"t\",\"type\":\"event_msg\",\"payload\":{{\"type\":\"item_completed\",\"thread_id\":\"{of}\",\"item\":{{\"type\":\"{kind}\",\"kind\":\"web.search\",\"id\":\"e\",\"query\":\"q\",\"action\":{{\"type\":\"search\"}},\"results\":[{}]}}}}}}\n", r.join(","))
    };
    t.w(t.dir().join(format!("cx/sessions/2027/01/01/rollout-2027-01-01T06-09-53-{th}.jsonl")), [
        line(th, "Extension", &[("turn0search0", "https://a.org/found"), ("turn0news1", "https://a.org/news"), ("turn0view0", "https://a.org/opened"), ("turn0searchview", "https://a.org/odd")]),
        line(other, "Extension", &[("turn0search0", "https://a.org/other-talk")]),
        line(th, "McpToolCall", &[("turn0search0", "https://a.org/not-a-search")]),
        "{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"content\":[{\"text\":\"{\\\"kind\\\":\\\"web.search\\\",\\\"url\\\":\\\"https://a.org/said\\\"}\"}]}}\n".into(),
    ].concat());
    let give = |t: &Ctx, meta: &str, x: &str| t.kit_in(&q(1, "tools/call", &format!("{{{meta}\"name\":\"ask\",\"arguments\":{{\"x\":\"{x}\"}}}}")), &["mcp-gate", "o1", "tut"]);
    let me = format!("\"_meta\":{{\"threadId\":\"{th}\"}},");
    let ok: Vec<_> = ["https://a.org/found", "[{\\\"url\\\":\\\"https://a.org/news\\\"}]", "no address"].iter().map(|x| give(t, &me, x)).collect();
    let no: Vec<_> = ["found?d=1", "opened", "odd", "other-talk", "not-a-search", "said"].iter().map(|x| give(t, &me, &format!("https://a.org/{x}"))).collect();
    let lost = [give(t, "", "https://a.org/found"), give(t, &format!("\"_meta\":{{\"threadId\":\"{other}\"}},"), "https://a.org/found"), give(t, "\"_meta\":{\"threadId\":\"../../../../../../../../../../../../x\"},", "https://a.org/found")];
    t.check("kit mcp-gate: tools.seen_urls: an address goes on only when a search of that conversation found it, by Codex's own record",
        ok.iter().all(|o| o.has("TUT-DID-ask")) && no.iter().all(|o| o.has("這個沒有：https://a.org/") && !o.has("TUT-DID")) && lost.iter().all(|o| o.has("讀不到這段對話的紀錄") && !o.has("TUT-DID")),
        &[&ok.iter().chain(&no).chain(&lost).map(|o| o.text()).collect::<Vec<_>>().concat()]);
    t.w(&f, role);
    t.check("swap: only MCP tools and the web: its search tool is left on and said, no other; a search that may open no page: refused",
        find.rc == 1 && find.has("能搜尋、不能開網頁") && both.rc == 0 && wa.contains("features.shell_tool=false") && wa.contains("agents.enabled=false") && !wa.contains("web_search=") && wa.contains("和 web__run（") && !wa.contains("這次也沒有"), &[&find, &both, &wa]);
    // (GPT's conversation, known by the token of its mark)
    let (hf, of) = (conf.join("tabs/o1/handoff.md"), t.dir().join("cx/sessions/2026/12/30/rollout-o1.jsonl"));
    let token = t.read(conf.join("ctx/gpt-swap/o1")).trim_end().split('\t').find(|x| x.len() == 12 && x.bytes().all(|c| c.is_ascii_hexdigit())).unwrap_or("none").to_string();
    t.w(&of, format!("{}{{\"type\":\"response_item\",\"payload\":{{\"type\":\"message\",\"role\":\"assistant\",\"content\":[{{\"type\":\"output_text\",\"text\":\"GPT-SAID 交接單 {token}\"}}]}}}}\n", t.read(&of)));
    let b = t.kit(&["tab", "use", "o1", "claude"]);
    let said = t.read(&hf);
    t.check("swap: only MCP tools: nothing of what was said in the record of the way back", said.contains("換成 Claude") && !said.contains("GPT-SAID"), &[&said, &token]);
    let ba = args(t, "cl-o1");
    t.check("swap: only MCP tools: back to the same conversation, not told of a file either", b.rc == 0 && key(t, "o1", "tool") == "claude" && ba.contains(&format!("--resume\n{}", sid(6))) && !ba.contains("handoff.md，") && ba.contains("看有沒有題目"), &[&b, &ba]);
    let _ = std::fs::remove_file(fb.join("keys"));
}
/// (#1508) GPT in a reviewer's cell: it writes in one folder, kit puts that with the reviews, marked; its 給過 of a commit counts, of a file never
#[cfg(unix)]
fn judge(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path) {
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    let (oc, rv, k) = (conf.join("office.conf"), t.home().join("reviewer"), "a1".repeat(20));
    let was = t.read(&oc);
    let use_ = |t: &Ctx, x: &str| t.kit(&["tab", "use", x, "codex", "--check"]);
    let shut = use_(t, "j1");
    t.w(&oc, format!("{was}\nswap.review=j1\nswap.roles=reviewer\n"));
    let none = use_(t, "j1");
    std::fs::create_dir_all(rv.join("in")).unwrap();
    let mine = format!("給過 {k}\n");
    t.w(rv.join("g-1-j1.txt"), &mine);
    // (security's the same way; root's never, named or not)
    put(t, "j1", "agent", "security");
    let sec = use_(t, "j1");
    let fs = args(t, "fence");
    t.w(&oc, format!("{was}\nswap.roles=security\n"));
    let sec_shut = use_(t, "j1");
    t.w(&oc, format!("{was}\nswap.review=j1\nswap.roles=reviewer\n"));
    put(t, "j1", "agent", "server-root");
    let root = use_(t, "j1");
    put(t, "j1", "agent", "reviewer");
    let at = |x: &std::path::Path| mode(&fs, &std::fs::canonicalize(x).unwrap_or_else(|_| x.to_path_buf()));
    let sd = std::path::PathBuf::from(key(t, "j1", "dir"));
    t.check("swap: a reviewer's or security's cell: only one office.conf names, where the reviews are; never root's",
        shut.rc == 1 && shut.has("swap.review") && none.rc == 1 && none.has("沒有放審查紀錄的資料夾") && sec.rc == 0 && sec_shut.rc == 1 && sec_shut.has("swap.review") && root.rc == 1 && root.has("root 的格由 root-claude 自己換"), &[&shut, &none, &sec, &sec_shut, &root]);
    t.check("swap: security's GPT writes in its one folder, not the rest of its own, what the role remembers, or the reviews",
        at(&sd.join("審查")) == "write" && at(&sd) == "read" && at(&rv) == "read" && at(&conf.join("memory/security")) == "read", &[&fs]);
    // (its folder is where the reviews are, in it, a link to it, or above it; a cell of any role)
    let (tw, jd) = (key(t, "w1", "dir"), key(t, "j1", "dir"));
    let ln = t.dir().join("lnrv");
    std::os::unix::fs::symlink(&rv, &ln).unwrap();
    let mut l = vec![];
    for (x, d) in [("j1", rv.clone()), ("j1", ln.clone()), ("w1", rv.join("in"))] {
        put(t, x, "dir", &d.display().to_string());
        let o = use_(t, x);
        l.push((o.rc == 1 && o.has("重疊"), o.text().to_string()));
    }
    put(t, "w1", "dir", &tw);
    put(t, "j1", "dir", &jd);
    t.check("swap: a cell whose folder is where the reviews are, or leads there: refused, whatever its role", l.iter().all(|x| x.0), &[&format!("{l:#?}")]);
    let free = use_(t, "w1");
    let fw = args(t, "fence");
    let o = t.kit(&["tab", "use", "j1", "codex"]);
    let (ca, h) = (args(t, "cx-j1"), t.read(conf.join("tabs/j1/handoff.md")));
    let own = std::path::PathBuf::from(&jd).join("審查");
    let m = |x: &std::path::Path| mode(&ca, &std::fs::canonicalize(x).unwrap_or_else(|_| x.to_path_buf()));
    let jd = std::path::PathBuf::from(&jd);
    t.check("swap: a reviewer's GPT writes in its one folder, not in the rest of its own, what the role remembers, or the reviews (nor does any role's)",
        o.rc == 0 && free.rc == 0 && key(t, "j1", "tool") == "codex" && m(&own) == "write" && m(&std::fs::canonicalize(&jd).unwrap().join("CLAUDE.md")) == "read" && m(&jd) == "read" && m(&rv) == "read" && m(&conf.join("memory/reviewer")) == "read"
            && m(&conf.join("notes")) == "write" && mode(&fw, &std::fs::canonicalize(&rv).unwrap()) == "read" && h.contains("`審查/<檔名>-j1.txt`") && h.contains("審查意見檔（.md）第一行寫「GPT 寫的意見，不是核准」") && h.contains("--page <絕對路徑>") && h.contains("commit（40 碼）和檔案（64 碼，安裝檔也是）一樣"), &[&free, &o, &ca, &h]);
    // ---------- what it writes ----------
    patrol(t); // (from here its 給過 counts)
    let old = |f: &std::path::Path| std::fs::File::options().append(true).open(f).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
    let key_ = t.dir().join("a-key");
    t.w(&key_, "SECRET\n");
    for (n, x) in [("a-1", format!("給過 {k}\n 給過 {k}\n收回 別的\n")), ("s-1", format!("給過 {}\n", "c3".repeat(32))), ("b-1", format!("要改 {k}（少一個檢查）\n給過 {k}\n")), ("c-1", format!("給過 {k}\r給過 {k}\n")), ("d-1", "要改：都要改\n".into()), ("g-1", format!("要改 {k}\n")), ("m-1", "看到一半\n".into()), ("r-1", format!("要改 {}\n", "c3".repeat(32))), ("n-1", "還在寫\n".into())] {
        let f = own.join(format!("{n}-j1.txt"));
        t.w(&f, x);
        if n != "n-1" {
            old(&f);
        }
    }
    t.w(own.join("a-1-t1h.txt"), "x\n");
    old(&own.join("a-1-t1h.txt"));
    std::os::unix::fs::symlink(&key_, own.join("l-1-j1.txt")).unwrap();
    std::fs::hard_link(&key_, own.join("h-1-j1.txt")).unwrap();
    let _ = Command::new("mkfifo").arg(own.join("p-1-j1.txt")).status();
    old(&key_);
    std::thread::sleep(std::time::Duration::from_secs(21)); // (the link's and the pipe's own time)
    t.w(own.join("n-1-j1.txt"), "還在寫\n");
    let there = |t: &Ctx| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(t.home().join("reviewer")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    };
    // (#1362) a machine with no App: what GPT wrote of where it is, on its page by the patrol, its sandbox as it was
    let ap = t.home().join(".config/herdr-app/mods/agent-page");
    std::fs::create_dir_all(ap.join("pages")).unwrap();
    t.w(conf.join("notes").join("codex-01a00000-0000-7000-8000-0000000000aa"), "\ncodex\tj1\treviewer\n/x\n1700000000\n看到第三頁；下一步寫完\n");
    patrol(t);
    let sj = ap.join("pages/j1/status.json");
    let (sp, at) = (t.read(&sj), sj.metadata().and_then(|m| m.modified()).ok());
    let n = std::fs::read_dir(ap.join("pages")).unwrap().count();
    let (a, b, v) = (t.read(rv.join("a-1-j1.txt")), t.read(rv.join("b-1-j1.txt")), there(t));
    t.check("swap: the page of a GPT cell on a machine with no App: made by the patrol from its note, only its own (#1362)", sp.contains("看到第三頁；下一步寫完") && sp.contains("\"by\": \"kit\"") && n == 1, &[&sp, &n.to_string()]);
    patrol(t);
    t.check("swap: ... and not again until it writes another", at.is_some() && sj.metadata().and_then(|m| m.modified()).ok() == at, &[&sp]);
    let _ = std::fs::remove_dir_all(&ap);
    let (sf, file) = (t.read(rv.join("s-1-j1.txt")), "c3".repeat(32));
    let head = |x: &str| x.starts_with("GPT 審：") && x.contains("gpt-6.") && x.contains("，hm/j1，");
    t.check("GPT's reviews: put with the others, each line marked; a 要改, a 給過 of a commit or a file are kit's own first line",
        a.lines().next() == Some(&format!("給過 {k}")) && head(a.split_once('\n').map_or("", |x| x.1)) && a.lines().skip(2).all(|l| l.starts_with("GPT｜")) && a.lines().count() == 5
            && sf.lines().next() == Some(&format!("給過 {file}")) && head(sf.split_once('\n').map_or("", |x| x.1)) && sf.ends_with(&format!("\nGPT｜給過 {file}\n")) && sf.lines().count() == 3 && b.lines().next() == Some(&format!("要改 {k}")) && head(b.split_once('\n').map_or("", |x| x.1)) && b.lines().skip(2).all(|l| l.starts_with("GPT｜")), &[&a, &b]);
    let log = t.read(conf.join("swap.log"));
    t.check("GPT's reviews: a link, a hard link, a pipe, another cell's name, a \\r, a 要改 of no sha, one a Claude wrote: not taken, said; one just written waits",
        v == ["a-1-j1.txt", "b-1-j1.txt", "g-1-j1.txt", "in", "m-1-j1.txt", "r-1-j1.txt", "s-1-j1.txt"] && t.read(rv.join("g-1-j1.txt")) == mine && ["a-1-t1h", "c-1-j1", "d-1-j1", "g-1-j1", "h-1-j1", "l-1-j1", "p-1-j1"].iter().filter(|x| log.contains(&format!("沒收：{x}"))).count() == 5, &[&v.join(" "), &log]);
    // (its 要改: taken back by a 給過 of the same sha, by nothing else; no verdict once, a file's never; the folder become a link)
    for (n, x) in [("b-1", format!("給過 {}\n", "d4".repeat(20))), ("r-1", format!("給過 {file}\n")), ("m-1", format!("給過 {file}\n"))] {
        t.w(own.join(format!("{n}-j1.txt")), x);
        old(&own.join(format!("{n}-j1.txt")));
    }
    // (one of its records a Claude wrote in since)
    let claudes = format!("給過 {k}\n看過 GPT 那份，自己從頭審\n");
    t.w(rv.join("a-1-j1.txt"), &claudes);
    t.w(own.join("a-1-j1.txt"), format!("要改 {k}\n又看了一次\n"));
    old(&own.join("a-1-j1.txt"));
    let far = t.dir().join("far");
    t.w(far.join("z-1-j1.txt"), "x\n");
    old(&far.join("z-1-j1.txt"));
    patrol(t);
    let log2 = t.read(conf.join("swap.log"));
    let kept = t.read(rv.join("b-1-j1.txt")) == b && log2.contains("b-1-j1.txt：上一版寫了要改");
    let (r1, m1) = (t.read(rv.join("r-1-j1.txt")), t.read(rv.join("m-1-j1.txt")));
    t.check("GPT's reviews: its own 要改 become a 給過 of the same sha, as a Claude's; a record taken as no verdict never a file's 給過",
        r1.starts_with(&format!("給過 {file}\nGPT 審：")) && m1.starts_with("GPT 審（這份不算核准") && log2.contains("m-1-j1.txt：這個檔名收進來時不算核准"), &[&r1, &m1, &log2]);
    t.check("GPT's reviews: a record of its that a Claude wrote in since: not written over, said",
        t.read(rv.join("a-1-j1.txt")) == claudes && log2.contains("沒收：a-1-j1.txt：審查夾已經有同名的紀錄"), &[&t.read(rv.join("a-1-j1.txt")), &log2]);
    // (the time before a GPT's 給過 counted: what is there then never does, whatever is added to it or gone; a new name does)
    t.w(own.join("o-1-j1.txt"), "看過了，都好\n");
    old(&own.join("o-1-j1.txt"));
    patrol(t);
    let lst = conf.join("ctx/gpt-swap/.review");
    let had = t.read(lst.join("before.list"));
    std::fs::remove_file(lst.join("before.list")).unwrap();
    t.w(own.join("0-2-j1.txt"), format!("給過 {k}\n"));
    old(&own.join("0-2-j1.txt"));
    // (what GPT was writing in, or a cell's mark, not read: no list made of the rest; read again: 0-2 is on it)
    let said = lst.join(".no/j1");
    let was_said = t.read(&said);
    let (off, zz) = (own.with_file_name("off"), conf.join("ctx/gpt-swap/zz"));
    std::fs::rename(&own, &off).unwrap();
    t.w(&own, "x");
    patrol(t);
    let part = lst.join("before.list").exists();
    std::fs::remove_file(&own).unwrap();
    std::fs::rename(&off, &own).unwrap();
    t.w(&said, &was_said);
    t.w(&zz, "x\n");
    patrol(t);
    let (part, wait) = (part || lst.join("before.list").exists(), t.read(conf.join("swap.log")).contains("沒收：0-2-j1.txt：更新前有哪些舊紀錄還沒記好"));
    std::fs::remove_file(&zz).unwrap();
    t.w(&said, &was_said);
    patrol(t);
    let cut = t.read(lst.join("before.list"));
    std::fs::remove_file(rv.join("b-1-j1.txt")).unwrap();
    t.w(own.join("o-1-j1.txt"), format!("給過 {k}\n都好\n"));
    t.w(own.join("o-3-j1.txt"), format!("給過 {k}\n"));
    for x in ["o-1", "0-2", "o-3"] {
        old(&own.join(format!("{x}-j1.txt")));
    }
    patrol(t);
    let o1 = t.read(rv.join("o-1-j1.txt"));
    let _ = std::fs::remove_file(rv.join("o-1-j1.txt"));
    patrol(t);
    let now = there(t);
    t.check("GPT's reviews: one written before its 給過 counted never does (not taken yet, added to since, its record gone); a new name does; a 要改 stays with its record gone",
        !part && wait && cut.contains("o-1-j1.txt\n") && cut.contains("0-2-j1.txt\n") && !cut.contains("o-3") && o1.starts_with("GPT 審（這份不算核准") && !now.iter().any(|x| x == "o-1-j1.txt" || x == "0-2-j1.txt" || x == "b-1-j1.txt") && t.read(rv.join("o-3-j1.txt")).starts_with(&format!("給過 {k}\n")), &[&had, &cut, &o1, &now.join(" "), &t.read(conf.join("swap.log"))]);
    t.w(rv.join("b-1-j1.txt"), &b);
    for x in ["o-1", "0-2", "o-3"] {
        let _ = (std::fs::remove_file(own.join(format!("{x}-j1.txt"))), std::fs::remove_file(rv.join(format!("{x}-j1.txt"))), std::fs::remove_file(lst.join(format!("{x}-j1.txt"))));
    }
    let aside = own.with_file_name("aside");
    std::fs::rename(&own, &aside).unwrap();
    std::os::unix::fs::symlink(&far, &own).unwrap();
    patrol(t);
    std::fs::remove_file(&own).unwrap();
    std::fs::rename(&aside, &own).unwrap();
    t.check("GPT's reviews: a 要改 stays when the next is of another sha; its folder become a link: nothing taken from there; said once",
        kept && there(t) == v && t.read(conf.join("swap.log")).matches("沒收：a-1-t1h").count() == 1, &[&log2, &there(t).join(" "), &t.read(conf.join("swap.log"))]);
    let n = number(t.kit(&["task", "new", "審"]).text());
    t.env("KIT_TAB", "w1");
    t.kit(&["task", "act", &n, &format!("審 {file}"), "--agent", "j1"]);
    t.env("KIT_TAB", "j1");
    let pass = t.kit(&["task", "say", &n, "看過", "--pass", &file]);
    let own_void = t.kit(&["office", "review-void", "b-1-j1.txt", "不對"]);
    t.unenv("KIT_TAB");
    // (#1536: a setup's, as a Claude's: passed, its review marked done)
    let q = number(t.kit(&["task", "new", "裝"]).text());
    t.kit(&["task", "act", &q, "審 setup 1105", "--agent", "j1"]);
    t.env("KIT_TAB", "j1");
    let did = t.kit(&["task", "act", "--by-gpt", &q, "1", "done", "--proof", &format!("看過：{file}")]);
    t.unenv("KIT_TAB");
    // (what it does say: a commit's verdict, its review marked done, as a Claude's)
    let c = number(t.kit(&["task", "new", "審程式"]).text());
    let k2 = "d4".repeat(20);
    let was_oc = t.read(&oc);
    t.w(&oc, format!("{was_oc}reviewer=j1\n"));
    t.env("KIT_TAB", "w1");
    t.kit(&["task", "act", &c, &format!("審 {k}"), "--agent", "j1"]);
    t.kit(&["task", "act", &c, &format!("審 {k2}"), "--agent", "j1"]);
    t.env("KIT_TAB", "j1");
    let yes = [t.kit(&["task", "say", &c, "看過", "--pass", &k]), t.kit(&["task", "say", &c, "少一題", "--fail", &k2]), t.kit(&["task", "act", &c, "1", "done", "--proof", &format!("看過：{k}")])];
    t.w(&oc, was_oc);
    t.unenv("KIT_TAB");
    let ev = t.read(conf.join("notes/tasks/events.tsv"));
    t.check("GPT in a reviewer's cell: its verdict on a commit is recorded, its review marked done",
        yes.iter().all(|o| o.rc == 0) && yes[0].has("記下審查：") && ev.contains(&format!("\treview\t{k}\tok\t")) && ev.contains(&format!("\treview\t{k2}\tfail\t")) && yes[2].rc == 0, &[&yes[0], &yes[1], &yes[2], &ev]);
    t.check("GPT in a reviewer's cell: so is its verdict on a file, a setup's too; no 要改 taken back by kit office", pass.rc == 0 && ev.contains(&format!("\treview\t{file}\tok\t")) && did.rc == 0 && t.read(conf.join(format!("notes/tasks/{q}.tsv"))).contains("\tactdone\t")
        && own_void.rc == 1 && t.read(rv.join("b-1-j1.txt")) == b, &[&pass, &did, &own_void, &ev]);
    // ---------- back ----------
    t.w(own.join("y-1-j1.txt"), format!("給過 {k}\nY-SAID\n"));
    t.w(own.join("CLAUDE.md"), "GPT-SAYS-SO\n");
    t.w(fb.join("gst-j1"), "");
    t.w(fb.join("screen-j1"), "• 好\n\n› BOX-WORDS\n\n  GPT-6.3 Astra · ~/x\n");
    let ro = t.dir().join("cx/sessions/2026/12/30/rollout-j1.jsonl");
    t.w(&ro, t.read(&ro) + TURNS);
    t.w(fb.join("late-j1"), "{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"user\",\"content\":[{\"type\":\"input_text\",\"text\":\"LATE-FOR-J1\"}]}}\n{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"assistant\",\"content\":[{\"type\":\"output_text\",\"text\":\"GPT-AFTER-ESC\"}]}}\n");
    let c = t.kit(&["tab", "use", "j1", "claude"]);
    let _ = (std::fs::remove_file(fb.join("gst-j1")), std::fs::remove_file(fb.join("screen-j1")));
    let (h, y) = (t.read(conf.join("tabs/j1/handoff.md")), t.read(rv.join("y-1-j1.txt")));
    t.check("a reviewer's Claude back: what GPT wrote last is taken first; told the records' names and verdicts, no word of GPT's",
        c.rc == 0 && key(t, "j1", "tool") == "claude" && args(t, "cl-j1").contains(&format!("--resume\n{}", sid(7))) && y.contains("GPT｜Y-SAID") && h.contains("沒寫給過的不算") && h.contains(&format!("y-1-j1.txt：給過 {k}")) && h.contains("~/reviewer/y-1-j1.txt") && h.contains(&format!("b-1-j1.txt：要改 {k}"))
            && !h.contains("CX-DID-THIS") && !h.contains("Y-SAID"), &[&c, &h, &y]);
    t.check("a reviewer's Claude back: what came for GPT and was not read is told, not what GPT said to it", h.contains("：「一送就寫進去的」「LATE-FOR-J1」。它的輸入框裡還有沒送出的字") && !["GPT-AFTER-ESC", "GPT-MID", "OLD-TURN", "BOX-WORDS"].iter().any(|x| h.contains(x)), &[&h]);
    let bx: Vec<_> = std::fs::read_dir(conf.join("ctx/gpt-swap/.review-box")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    t.check("a reviewer's Claude back: the folder GPT wrote in is moved out of its own, whole: a CLAUDE.md there is not followed",
        own.symlink_metadata().is_err() && bx.len() == 1 && t.read(bx[0].join("CLAUDE.md")) == "GPT-SAYS-SO\n" && bx[0].join("y-1-j1.txt").is_file() && !h.contains("review-box"), &[&format!("{bx:?}"), &h]);
    t.env("KIT_TAB", "w1");
    let no = t.kit(&["office", "review-void", "b-1-j1.txt", "不對"]);
    t.env("KIT_TAB", "j1");
    let not = t.kit(&["office", "review-void", "g-1-j1.txt", "不對"]);
    t.env("KIT_TAB", "w1");
    let wr = key(t, "w1", "agent");
    put(t, "w1", "agent", "security");
    let cross = t.kit(&["office", "review-void", "b-1-j1.txt", "不對"]);
    put(t, "w1", "agent", &wr);
    t.env("KIT_TAB", "j1");
    let ok = t.kit(&["office", "review-void", "b-1-j1.txt", "看過\n給過，不用改"]);
    t.unenv("KIT_TAB");
    let b = t.read(rv.join("b-1-j1.txt"));
    t.check("kit office review-void: a reviewer's Claude takes GPT's 要改 back, who and why kept; not another role (security's neither), not a Claude's",
        no.rc == 1 && cross.rc == 1 && cross.has("別的角色") && not.rc == 1 && t.read(rv.join("g-1-j1.txt")) == mine && ok.rc == 0 && b.starts_with("作廢（hm/j1，") && b.contains("）：看過 給過，不用改\nGPT｜要改 ") && !b.lines().any(|l| l.starts_with("要改") || l.starts_with("給過")), &[&no, &not, &cross, &ok, &b]);
    // (by itself when swap.roles has the role by name and swap.review the cell: * is not it)
    put(t, "j1", "swapped", "0");
    let _ = std::fs::remove_dir_all(conf.join("ctx/gpt-swap/.want"));
    t.w(fb.join("st-j1"), "error");
    t.w(fb.join("screen-j1"), LIMIT);
    let named = t.read(&oc);
    t.w(&oc, format!("{was}\nswap.review=j1\nswap.roles=*\n"));
    patrol(t);
    let star = key(t, "j1", "tool");
    t.w(&oc, format!("{was}\nswap.roles=reviewer\n"));
    patrol(t);
    let shut = key(t, "j1", "tool");
    t.w(&oc, named);
    patrol(t);
    t.check("swap by itself: a reviewer's cell only when swap.roles has the role by name and swap.review the cell", star == "claude" && shut == "claude" && key(t, "j1", "tool") == "codex", &[&star, &shut, &t.read(conf.join("swap.log"))]);
    for x in ["st-j1", "screen-j1", "keys"] {
        let _ = std::fs::remove_file(fb.join(x));
    }
    t.w(&oc, was);
}
/// the N of 「任務 #N」 in what kit said
fn number(o: &str) -> String {
    o.split('#').nth(1).unwrap_or("").chars().take_while(char::is_ascii_digit).collect()
}
/// a --fresh rule's round given to GPT in a cell
fn rounds(t: &mut Ctx, fb: &std::path::Path) {
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    // (#809: a fork saved nowhere, as after another login: the conversation it came from is the one to go back to)
    put(t, "o1", "session", "01b00000-0000-7000-8000-000000000001");
    let lost = t.kit(&["tab", "use", "o1", "codex", "--check"]);
    put(t, "o1", "parent", &sid(6));
    // (what its Claude says it is in is not the tab's last one: that one's parent is none of its)
    let f = t.home().join(format!(".claude/sessions/{}.json", key(t, "o1", "pid")));
    t.w(&f, format!("{{\"sessionId\":\"01b00000-0000-7000-8000-000000000002\",\"cwd\":\"{}\"}}\n", key(t, "o1", "dir")));
    let not = t.kit(&["tab", "use", "o1", "codex", "--check"]);
    std::fs::remove_file(&f).unwrap();
    let found = t.kit(&["tab", "use", "o1", "codex", "--check"]);
    let u = t.kit(&["tab", "use", "o1", "codex"]);
    t.check("swap: a fork nobody spoke in yet: gone to GPT from the conversation it came from; with none saved, --check says so too",
        lost.rc == 1 && lost.has("找不到它的對話") && not.rc == 1 && not.has("找不到它的對話") && key(t, "o1", "parent") == sid(6) && found.rc == 0 && u.rc == 0 && key(t, "o1", "tool") == "codex", &[&lost, &not, &found, &u]);
    t.w(fb.join("ls"), r#"{"terminals": [{"address": "o1", "agent": "codex", "status": "idle"}]}"#);
    let card = t.kit(&["task", "new", "課"]);
    let n = number(card.text());
    let e = t.kit(&["task", "act", &n, "備一課", "--every", "on:prep-x", "--fresh", "--agent", "o1"]);
    let before = args(t, "cx-o1");
    // (it may not be opened again now: the round stays closed, and the card says why, once)
    let (py, had) = (t.home().join("back/tut.py"), t.read(t.home().join("back/tut.py")));
    std::fs::remove_file(&py).unwrap();
    let no = [t.kit(&["event", "on", "prep-x", "ok2"]), t.kit(&["event", "on", "prep-x", "ok3"])];
    t.w(&py, had);
    let show = t.kit(&["task", "show", &n]);
    t.check("task act --fresh: GPT that cannot be opened again: no round, the card says why, once", args(t, "cx-o1") == before && show.text().matches("GPT 開不成新對話").count() == 1 && show.has("找不到 MCP「tut」的程式") && !show.has("行動 #1："), &[&no[0], &no[1], &show]);
    let ev = t.kit(&["event", "on", "prep-x", "ok"]);
    let (after, show) = (args(t, "cx-o1"), t.kit(&["task", "show", &n]));
    t.check("task act --fresh: GPT in the cell: a new conversation first, then the round", u.rc == 0 && card.rc == 0 && e.rc == 0 && ev.rc == 0 && before != after && after.lines().last().is_some_and(|l| l.contains("這是新的一輪")) && show.has("行動 #1：備一課"), &[&u, &card, &e, &ev, &after, &show]);
    let _ = std::fs::remove_file(fb.join("ls"));
    let b = t.kit(&["tab", "use", "o1", "claude"]);
    t.check("swap: only MCP tools: back after such rounds too, in that conversation", b.rc == 0 && key(t, "o1", "tool") == "claude" && args(t, "cl-o1").contains(&format!("--resume\n{}\n", sid(6))), &[&b, &args(t, "cl-o1")]);
    let _ = std::fs::remove_file(fb.join("keys"));
}
fn refused(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path) {
    let tab = |n: &str| conf.join("tabs").join(n);
    let mark = |n: &str| conf.join("ctx/gpt-swap").join(n);
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    // ---------- not everyone, not from anywhere ----------
    let pid = key(t, "h1", "pid");
    let o = t.kit(&["tab", "use", "h1", "codex"]);
    t.check("swap: a role with a limit on its tools stays with Claude, untouched", o.rc == 1 && o.has("有工具限制") && key(t, "h1", "pid") == pid && !mark("h1").exists(), &[&o]);
    t.env("KIT_TAB", "w1");
    let a = t.kit(&["tab", "use", "s1", "codex"]);
    t.unenv("KIT_TAB");
    let b = t.kit(&["tab", "use", "w1", "omp"]);
    t.check("swap: an agent's cell cannot move one; only to claude or codex", a.rc == 1 && a.has("站長") && b.rc == 2, &[&a, &b]);
    if cfg!(windows) {
        let o = t.kit(&["tab", "use", "w1", "codex"]);
        t.check("swap: where the sandbox was not seen to hold: refused, Claude goes on", o.rc == 1 && o.has("沙箱還沒驗過") && key(t, "w1", "tool") == "claude" && !mark("w1").exists(), &[&o]);
        return;
    }
    // ---------- a fence that lets the test file be read, or no list: nothing is ended ----------
    // (no swap while a program of this account, any one, listens on a socket with no file name: none of the rest could be tried)
    #[cfg(target_os = "linux")]
    {
        let on = std::time::Instant::now();
        let mut o = t.kit(&["tab", "use", "w1", "codex", "--check"]);
        while o.has("沒有檔名的 socket") && on.elapsed().as_secs() < 90 {
            std::thread::sleep(std::time::Duration::from_secs(3));
            o = t.kit(&["tab", "use", "w1", "codex", "--check"]);
        }
        let no = o.has("沒有檔名的 socket");
        t.check("swap: Linux: another program here has a socket with no file name, not of this test: close it, run again", !no, &[&o]);
        if no {
            return;
        }
    }
    let pid = key(t, "w1", "pid");
    t.w(fb.join("fence-open"), "");
    let o = t.kit(&["tab", "use", "w1", "codex"]);
    let _ = std::fs::remove_file(fb.join("fence-open"));
    t.w(fb.join("fence-makes"), "");
    let mk = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    let _ = std::fs::remove_file(fb.join("fence-makes"));
    t.check("swap: a file only to be read, not there yet, can be made in the sandbox: refused", mk.rc == 1 && mk.has("新建"), &[&mk]);
    // (#1362: on a Mac too: the sandbox lets it to the holder's socket, and root's windows may be in that one)
    t.w(fb.join("old-holder"), "");
    let h = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    let _ = std::fs::remove_file(fb.join("old-holder"));
    t.check("swap: not while a holder here takes orders from a sandboxed program", h.rc == 1 && h.has("refuses_sandboxed"), &[&h]);
    #[cfg(target_os = "linux")]
    {
        let mut l = Vec::new();
        for (f, w) in [("fence-sock", "連得到外面程式的 socket"), ("fence-deaf", "連不到 Herdr"), ("fence-nohc", "hc ls")] {
            t.w(fb.join(f), "");
            let o = t.kit(&["tab", "use", "w1", "codex", "--check"]);
            let _ = std::fs::remove_file(fb.join(f));
            l.push((f, o.rc == 1 && o.has(w), o.text().to_string()));
        }
        // (in the cell's folder, written wherever this runs: HOME is not, but for the tests' own in /tmp)
        let ln = t.dir().join("work/.mcp.json");
        t.w(fb.join("dot"), "");
        std::os::unix::fs::symlink(fb.join("dot"), &ln).unwrap();
        let o = t.kit(&["tab", "use", "w1", "codex", "--check"]);
        let _ = std::fs::remove_file(&ln);
        l.push((".mcp.json", o.rc == 1 && o.has("是連結"), o.text().to_string()));
        t.check("swap: Linux: another program's socket reached, the core's not, hc dead, a holder that does what a sandbox asks, a link where GPT could put another: refused", l.iter().all(|x| x.1), &[&format!("{l:#?}")]);
    }
    let was = t.read(conf.join("office.conf"));
    t.w(conf.join("office.conf"), "machine=hm\n");
    let p = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    t.w(conf.join("office.conf"), &was);
    t.check("swap: the sandbox does not hold, or this machine's own keys are not listed: refused before Claude is closed", o.rc == 1 && o.has("沒擋住測試檔") && p.rc == 1 && p.has("fence.deny") && key(t, "w1", "pid") == pid && !mark("w1").exists() && !fb.join("keys").exists(), &[&o, &p]);
    // (#1508)
    t.w(fb.join("hook-off"), "");
    let o = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    let _ = std::fs::remove_file(fb.join("hook-off"));
    t.check("swap: Codex does not have on the hook that shuts its screen's own tools (they run outside the sandbox): refused", o.rc == 1 && o.has("建工作樹"), &[&o]);
    let mut l = vec![];
    for (f, w, says) in [("hook-dead", "", "沒有被擋下"), ("extra", "mcp__codex_new__run\n", "mcp__codex_new__run")] {
        t.w(fb.join(f), w);
        let o = t.kit(&["tab", "use", "w1", "codex", "--check"]);
        let _ = std::fs::remove_file(fb.join(f));
        l.push((o.rc == 1 && o.has(says), o.text().to_string()));
    }
    t.check("swap: Codex's own screen asked: one of those tools really called and not refused, a tool kit does not know: refused", l.iter().all(|x| x.0), &[&format!("{l:?}")]);
    let (ask, env) = (t.read(fb.join("ask.args")), t.read(fb.join("ask.env")));
    t.check("swap: that asking: with the cell's own settings, no cell's name, terminal or key in it, its conversation deleted after",
        ask.contains("default_permissions=\"kitfence\"") && ask.contains("approval_policy=\"never\"") && env == ". unset unset\n" && t.read(fb.join("deleted")).contains("delete --force 01a2cd68-437d-76b3-b166-ab1624318131"), &[&ask, &env]);
    // (a cell in HOME: its folder is written, and so would all of it be)
    let (tw, tt) = (tab("w1").join("tab.tsv"), t.read(tab("w1").join("tab.tsv")));
    t.w(&tw, tt.lines().map(|l| if l.starts_with("dir\t") { format!("dir\t{}\n", t.home().display()) } else { format!("{l}\n") }).collect::<String>());
    let o = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    t.w(&tw, &tt);
    t.check("swap: a cell in the home folder itself: refused", o.rc == 1 && o.has("家目錄"), &[&o]);
    #[cfg(unix)]
    {
        // (its folder, one in its repo, become a link: to HOME, to a folder of programs there)
        let rp = t.dir().join("lnrepo");
        std::fs::create_dir_all(t.home().join(".local/bin")).unwrap();
        std::fs::create_dir_all(&rp).unwrap();
        let _ = Command::new("git").args(["init", "-q"]).arg(&rp).status();
        let mut l = Vec::new();
        for (d, to) in [(t.dir().join("lnhome"), t.home()), (rp.join("in"), t.home()), (rp.join("in"), t.home().join(".local/bin"))] {
            let _ = std::fs::remove_file(&d);
            std::os::unix::fs::symlink(&to, &d).unwrap();
            t.w(&tw, tt.lines().map(|l| if l.starts_with("dir\t") { format!("dir\t{}\n", d.display()) } else { format!("{l}\n") }).collect::<String>());
            let o = t.kit(&["tab", "use", "w1", "codex", "--check"]);
            let _ = std::fs::remove_file(&d);
            l.push((o.rc == 1 && (o.has("家目錄") || o.has("是連結")), o.text().to_string()));
        }
        t.w(&tw, &tt);
        t.check("swap: a cell's folder that is a link to HOME, or one GPT could have put there: refused", l.iter().all(|x| x.0), &[&format!("{l:#?}")]);
    }
    // a server a project's own .codex names (Codex runs it outside the sandbox): asked of Codex, refused; again when the tab opens
    let pj = t.dir().join("work/.codex/config.toml");
    t.w(&pj, "[mcp_servers.pj]\ncommand = \"x\"\n");
    let o = t.kit(&["tab", "use", "w1", "codex"]);
    let q = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    // (the same name as one that is let: the command behind it is still the project's)
    t.w(conf.join("office.conf"), format!("{was}fence.mcp=kit-ping\n"));
    t.w(&pj, "[mcp_servers.kit-ping]\ncommand = \"x\"\n");
    let same = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    t.w(conf.join("office.conf"), &was);
    let _ = std::fs::remove_dir_all(t.dir().join("work/.codex"));
    t.check("swap: a project's MCP server by the name of one that is let: refused", same.rc == 1 && same.has("自己寫了 MCP"), &[&same]);
    let c = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    t.check("swap: a project's MCP server not let: refused before Claude is closed", o.rc == 1 && o.has("自己寫了 MCP") && q.rc == 1 && key(t, "w1", "pid") == pid && !fb.join("keys").exists(), &[&o, &q]);
    t.check("swap --check: may be swapped; a fence.deny line with nothing there is said", c.rc == 0 && c.has("可以換成 Codex") && c.has("fence.deny 有 2 個現在不存在（照樣擋；確認一下是不是打錯字）：~/.keys、"), &[&c]);
    // (#1504) an MCP server its Claude has and office.conf does not let: it is swapped without it, and that is said
    let (tw, tt) = (tab("w1").join("tab.tsv"), t.read(tab("w1").join("tab.tsv")));
    t.w(&tw, format!("{tt}item\tmcp\ttrial\tx\nitem\tmcp\tkit-ping\tx\n"));
    t.w(conf.join("office.conf"), format!("{was}fence.mcp=kit-ping\n"));
    let c = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    let b = t.kit(&["tab", "use", "w1", "claude", "--check"]);
    t.w(conf.join("office.conf"), &was);
    t.w(&tw, &tt);
    t.check("swap --check: an MCP server that is not let is left out and named, not a reason to refuse",
        c.rc == 0 && c.has("可以換成 Codex（換過去沒有這幾個 MCP：trial）") && b.rc == 0 && !b.has("trial"), &[&c, &b]);
    let fa = args(t, "fence");
    #[cfg(unix)]
    {
        // (the App's mods are links: where they go is read only, the pages a cell shows there not; its own repo's mods are its work)
        let (hm, mr) = (t.dir().join("home/.config/herdr-app/mods"), std::fs::canonicalize(t.dir()).unwrap().join("modrepo"));
        for x in ["a/main.js", "a/.pages/p", "b/main.js"] {
            t.w(mr.join(x), "x");
        }
        std::fs::create_dir_all(mr.join(".git")).unwrap();
        std::fs::create_dir_all(hm.join("plain")).unwrap();
        for x in ["a", "b"] {
            std::os::unix::fs::symlink(mr.join(x), hm.join(x)).unwrap();
        }
        let c = t.kit(&["tab", "use", "w1", "codex", "--check"]);
        let fa = args(t, "fence");
        let at = |x: &str, how: &str| mode(&fa, &mr.join(x)) == how;
        t.check("swap: the App's mods, where their links go: read only, agent-page's .pages written", c.rc == 0 && at("a", "read") && at("b", "read") && at("a/.pages", "write") && !fa.contains("mods/plain"), &[&c, &fa]);
        let _ = std::fs::remove_dir_all(&hm);
    }
    // (the Claude that comes back runs git in no sandbox: what git runs a program from is not GPT's to write)
    let wk = repo(t);
    // (another cell's folder, its Claude in no sandbox; one whose .git git cannot read: said, no reason not to swap)
    let (o1, o2) = (wk.with_file_name("other1"), wk.with_file_name("other2"));
    for (d, x) in [(&o1, "f"), (&o2, ".git")] {
        t.w(d.join(x), "gitdir: /nowhere\n");
    }
    // (a folder in a repo; one in none, where GPT could make one above it)
    let (o3, o4) = (wk.with_file_name("rr").join("sub"), wk.with_file_name("ag").join("o4"));
    for d in [&o3, &o4] {
        std::fs::create_dir_all(d).unwrap();
    }
    let _ = Command::new("git").args(["init", "-q"]).arg(o3.parent().unwrap()).status();
    for (n, d) in [("o1", &o1), ("o2", &o2), ("o3", &o3), ("o4", &o4)] {
        t.w(conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t{}\n", d.display()));
    }
    // (the repos: read only, but the one the role works in, its settings shut in that too)
    let (src, was_conf) = (wk.with_file_name("src"), t.read(conf.join("office.conf")));
    for d in [&src.join("a"), &src.join("b")] {
        std::fs::create_dir_all(d).unwrap();
        let _ = Command::new("git").args(["init", "-q"]).arg(d).status();
    }
    // (a submodule: a repo in one, no cell is opened there)
    std::fs::create_dir_all(src.join("a/.git/modules")).unwrap();
    let _ = Command::new("git").args(["init", "-q", "--separate-git-dir"]).args([src.join("a/.git/modules/sub"), src.join("a/sub")]).status();
    // (a worktree: its own part of git is in another repo's folder)
    let made = gits(&["init", "-q", "../src/c"], &wk) && gits(&["commit", "-q", "--allow-empty", "-m", "c"], &src.join("c")) && gits(&["worktree", "add", "-q", "-b", "w", "../w"], &src.join("c"));
    t.w(conf.join("office.conf"), format!("{was_conf}\nfence.repos={0}\nfence.work.free={0}/a, {0}/w\n", src.display()));
    let c = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    let fg = args(t, "fence");
    t.w(conf.join("office.conf"), format!("{was_conf}\nfence.repos={}\n", src.display()));
    let idle = t.kit(&["tab", "use", "w1", "codex", "--check"]);
    // (#1536: the repo kit updates itself from: one where nothing else says so, then the one the role works in, then the one its worktree is of)
    let lib = wk.with_file_name("kit-lib");
    let upd = |t: &mut Ctx, of: &str, work: &str| {
        t.w(lib.join(".repo"), format!("{}\n", src.join(of).display()));
        t.w(conf.join("office.conf"), format!("{was_conf}\nfence.repos={0}\nfence.work.free={0}/{work}\n", src.display()));
        let was = t.getenv("KIT_RS_LIB").map(|v| v.to_os_string()).unwrap_or_default();
        t.env("KIT_RS_LIB", &lib);
        // (its hooks as that kit's sync has them)
        let hooks = t.read(fb.join("own-hooks"));
        let gone = hooks.split("sh '").nth(1).and_then(|x| x.split('\'').next()).unwrap_or_default().to_string();
        std::fs::copy(&gone, lib.join("kit-gone.sh")).unwrap();
        t.w(fb.join("own-hooks"), hooks.replace(&gone, &lib.join("kit-gone.sh").display().to_string()));
        let o = t.kit(&["tab", "use", "w1", "codex", "--check"]);
        t.w(fb.join("own-hooks"), hooks);
        t.env("KIT_RS_LIB", was);
        o
    };
    // (in /tmp: every cell may write there, so only a rule of its own shuts it. Not in the folder getconf says: a sandbox can have it say another)
    let apart = std::fs::canonicalize("/tmp").unwrap().join(format!("kit-repo-{}", std::process::id()));
    std::fs::create_dir_all(&apart).unwrap();
    let other = upd(t, apart.to_str().unwrap(), "a");
    let fu = args(t, "fence");
    let _ = std::fs::remove_dir(&apart);
    let same = upd(t, "a", "a");
    let of_it = upd(t, "c", "w");
    // (kit's is a worktree, of the repo another one the role works in is of too)
    let twin = gits(&["worktree", "add", "-q", "-b", "k", "../k"], &src.join("c"));
    let by_git = upd(t, "k", "w");
    // (one outside fence.repos: what it is given to write is said in another place)
    let out = wk.with_file_name("kit-tree");
    let twin = twin && gits(&["worktree", "add", "-q", "-b", "o", "../../kit-tree"], &src.join("c"));
    let tab = conf.join("tabs/w1/tab.tsv");
    let was_tab = t.read(&tab);
    t.w(&tab, was_tab.lines().map(|l| if l.starts_with("dir\t") { format!("dir\t{}\n", out.display()) } else { format!("{l}\n") }).collect::<String>());
    let in_it = upd(t, "c", "a");
    t.w(&tab, was_tab);
    t.check("swap: ... nor a cell that is opened in a worktree of it", twin && in_it.rc != 0 && in_it.has("kit 更新自己用的那份"), &[&in_it]);
    t.check("swap: ... nor one whose git is in the repo that one is a worktree of", twin && by_git.rc != 0 && by_git.has("kit 更新自己用的那份"), &[&by_git]);
    t.check("swap: the repo kit updates itself from: read only in the sandbox; a role that works in it, or in a worktree of it, is not changed over, and why",
        other.rc == 0 && fu.contains(&format!("{}\"=\"read\"", apart.display())) && [&same, &of_it].iter().all(|o| o.rc != 0 && o.has("kit 更新自己用的那份")), &[&other, &same, &of_it, &fu]);
    t.w(conf.join("office.conf"), was_conf);
    let ro = |x: std::path::PathBuf| mode(&fg, &x) == "read";
    t.check("swap: other cells' folders: read only", c.rc == 0 && ro(o1.clone()) && ro(o2.clone()), &[&c, &fg]);
    // (Linux: one it does not write in has its .git shut as a whole; one it does has a commondir only once GPT is there: below)
    let lx = cfg!(target_os = "linux");
    let parts: &[&str] = if lx { &["hooks", "config"] } else { &["hooks", "config", "commondir"] };
    let (rr, ag) = (o3.parent().unwrap().join(".git"), o4.parent().unwrap());
    let miss: Vec<String> = [o3.clone(), rr.join("hooks"), rr.join("config"), rr.join("commondir"), o4.clone(), ag.join(".git"), ag.join("HEAD"), ag.with_file_name(".git")].into_iter().filter(|x| !ro(x.clone())).map(|x| x.display().to_string()).collect();
    t.check("swap: another cell's folder in a repo, or in none: what its git runs from outside that folder is read only too", miss.is_empty(), &[&miss.join(" "), &fg]);
    t.check("swap: office.conf's fence.repos: read only, but fence.work of the role; git's settings shut there and in a repo in its folder",
        ro(src.clone()) && ["a", "a/.git"].iter().all(|x| mode(&fg, &src.join(x)) == "write") && [src.join("a"), wk.join("wt/in")].iter().all(|d| parts.iter().all(|x| ro(d.join(".git").join(x)))) && !fg.contains(&format!("{}/b", src.display())) && !c.has("fence.work") && idle.rc == 0 && idle.has("fence.work.free"),
        &[&c, &fg, &idle]);
    t.check("swap: a repo it works in, and one in its folder: what a Claude or a Codex opened there would run is read only",
        [src.join("a"), src.join("w"), wk.join("wt/in")].iter().all(|d| [".codex", ".claude", ".mcp.json"].iter().all(|x| ro(d.join(x)))) && src.join("a/sub/.git").is_file() && !fg.contains("a/sub/.claude"), &[&fg]);
    let cg = src.join("c/.git");
    t.check("swap: a worktree it works in: its own part of git written, as a rule of its own (Codex shuts it else); the repo's settings not",
        made && fg.contains("src/c/.git/worktrees/w\"=\"write\"") && ["config", "hooks", "worktrees/w/commondir"].iter().all(|x| ro(cg.join(x))) && ro(src.join("w/.git")), &[&fg]);
    for n in ["o1", "o2", "o3", "o4"] {
        let _ = std::fs::remove_dir_all(conf.join("tabs").join(n));
    }
    t.check("swap: the repo's git hooks and settings: read only", c.rc == 0 && lx != fg.contains("work/.git/commondir") && parts.iter().all(|x| ro(wk.join(".git").join(x))), &[&c, &fg]);
    // (Linux: one that is not there, where nothing can be made, is not said. The tests' HOME is in /tmp, written, but on CI)
    let bare = cfg!(target_os = "linux") && !t.dir().starts_with("/tmp");
    let shut = |x: &str| fa.contains(&format!("{x}\"=\"deny\"")) || (bare && !t.home().join(x).exists());
    t.check("swap: the fence: the team's list, kit's keys, the logins and this machine's own shut; Codex's settings read only", shut(".ssh") && fa.contains("/secret\"=\"deny\"") && fa.contains("auth.json\"=\"deny\"") && shut("Library/Application Support/x/key") && shut(".gradle/daemon") && fa.contains("run/mcp.json\"=\"deny\"") && mode(&fa, &std::fs::canonicalize(t.dir()).unwrap().join("cx/config.toml")) == "read", &[&fa]);
    t.check("swap: the fence: what was said with Codex in any cell is not read, files made later too", ["sessions/2027/x.jsonl", "archived_sessions/x.jsonl", "log/x"].iter().all(|x| mode(&fa, &std::fs::canonicalize(t.dir()).unwrap().join("cx").join(x)) == "deny") && fa.contains("cx/*.sqlite*\"=\"deny\"") && fa.contains("cx/*.jsonl*\"=\"deny\""), &[&fa]);
    let me = String::from_utf8(std::process::Command::new("id").arg("-u").output().unwrap().stdout).unwrap().trim().to_string();
    t.check("swap: where Claude's other cells and what runs them are talked to: not read; what it runs again in /tmp: read only",
        [".claude/daemon", ".claude/sessions", ".claude/daemon.log"].iter().all(|x| shut(x)) && fa.contains(&format!("/tmp/cc-daemon-{me}\"=\"deny\"")) && fa.contains(&format!("/tmp/claude-{me}\"=\"read\"")), &[&fa]);
    let still = ["conf/office.conf", "decisions.log", "relaunch.tsv", "relaunch", "conf/plugins", "cache/approvers", "codex-block.toml", "conf/memory/other", "conf/memory/free", "tabs/other/memory", "ctx/required-deny.txt", "machine.yaml", "claude-token", "agentkit/tabs", "tabs/w1/tab.tsv", "tabs/w1/handoff.md", "tabs/w1/agent.md", "tabs/w1/plugins", "tabs/w1/.claude", "tabs/w1/hidden", "tabs/w1/rules", "ctx/gpt-swap", "ctx/gpt-inner", "team/kit.yaml", "team/agents", "team/rules", "team/skills", "team/mcp", "team/plugins", "team/security", "tabs/w1/mcp", "home/.cache/agentkit", "home/.cargo/env", "home/.cargo/config.toml", "home/.cargo/registry/src/x/lib.rs", "home/.cargo/git/db", "home/.gradle/caches/x.jar", "home/.rustup", "home/.zshenv", "home/.zlogout", "home/.claude.json", "home/.claude/settings.json", "home/.claude/CLAUDE.md", "home/.claude/hooks", "home/.claude/plugins", "home/.claude/skills", "home/.claude/agents", "home/.local/bin", "home/bin", "home/.local/share/claude", "home/.local/share/herdr-core", "home/.local/lib", "home/Applications", "home/.local/state/herdr-core", "home/.config/herdr-core", "home/.config/herdr-app", "cx/plugins", "codex-own-hooks", "agentkit/store", "/fb", "tabs/w1/fence-none", "work/.codex", "work/.mcp.json", "work/.claude/settings.json", "work/.claude/skills/x/SKILL.md", "work/.claude/agents", "work/.claude/commands", "work/.claude/hooks"];
    let whole = |x: &str| -> std::path::PathBuf {
        let d = std::fs::canonicalize(t.dir()).unwrap();
        match x.split_once('/') {
            Some(("home" | "team" | "work" | "cx", _)) => d.join(x),
            Some(("", _)) => d.join(&x[1..]),
            Some(("agentkit", y)) => conf.join(y),
            _ => conf.join(x.strip_prefix("conf/").unwrap_or(x)),
        }
    };
    let miss: Vec<&str> = still.into_iter().filter(|x| t.mac() || *x != "home/Applications").filter(|x| mode(&fa, &whole(x)) != "read").collect();
    t.check("swap: read only too: the lists the next fence and a role's limits are made from, what a program outside starts with", miss.is_empty() && ["tabs/w1/cache", "conf/notes/tasks", "tabs/w1/memory"].iter().all(|x| mode(&fa, &whole(x)) == "write") && !fa.contains("tabs/h1/agent.md"), &[&miss.join(" "), &fa]);

    let new = ["/no-one/put/here/tomorrow", "/usr/local/bin/new", "/Users/x/new-tool/run"];
    t.check("swap: whatever no line names is read only: a program put anywhere tomorrow too", fa.contains(".filesystem={\":root\"=\"read\"") && new.iter().all(|x| mode(&fa, std::path::Path::new(x)) == "read"), &[&fa]);

    // a cell asks: only for a role kit may swap by itself
    // (swap.sealed: not while a Claude here still has its login in its environment, the old way)
    t.w(conf.join("office.conf"), format!("{was}swap.roles=free\nswap.sealed=free\n"));
    t.env("KIT_TAB", "s1");
    let few = t.kit(&["tab", "use", "w1", "codex"]);
    t.w(conf.join("office.conf"), format!("{was}swap.roles=free\nswap.sealed=free\nclaude_token.pipe=*\n"));
    put(t, "h1", "oauth", "1");
    let no = t.kit(&["tab", "use", "w1", "codex"]);
    put(t, "h1", "oauth_pipe", "1");
    // (one in no tab, as kit noted it: what a tab says does not hide it)
    let lone = conf.join(format!("claude-token/env-login/{}", std::process::id()));
    t.w(&lone, "-");
    let one = t.kit(&["tab", "use", "w1", "codex"]);
    let _ = std::fs::remove_file(&lone);
    let o = t.kit(&["tab", "use", "w1", "codex"]);
    t.unenv("KIT_TAB");
    t.check("swap: a role of swap.sealed: not unless every Claude here is to get a pipe, nor while one kit noted has it in its environment", few.rc != 0 && few.has("claude_token.pipe") && one.rc != 0 && one.has("環境變數"), &[&few, &one]);
    t.check("swap: from a cell: a role of swap.sealed not while a login can be read here, which tab said", no.rc != 0 && no.has("環境變數") && no.has("h1") && o.rc == 0, &[&no, &o]);
    t.w(conf.join("office.conf"), &was);
    let b = t.kit(&["tab", "use", "w1", "claude"]);
    t.check("swap: from a cell: a role swap.roles has", o.rc == 0 && b.rc == 0, &[&o, &b]);

}
fn patrol(t: &Ctx) {
    t.kit_capped(240, &["office", "patrol"]);
}
/// nothing was swapped within the hour
fn rested(t: &Ctx) {
    ["w1", "s1"].iter().for_each(|x| put(t, x, "swapped", "0"));
}
fn tools(t: &Ctx) -> [String; 2] {
    ["w1", "s1"].map(|x| key(t, x, "tool"))
}
/// what tools() says: both Claude's; w1 GPT's
const CELLS: ([&str; 2], [&str; 2]) = (["claude", "claude"], ["codex", "claude"]);
/// there and back, a tab kit open runs in itself and one with a shell
fn there(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path) {
    let (wk, was) = (repo(t), t.read(conf.join("office.conf")));
    let tab = |n: &str| conf.join("tabs").join(n);
    let mark = |n: &str| conf.join("ctx/gpt-swap").join(n);
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    // (which GPT: the tab's own line, one that cannot be read, and none for the family of its Claude)
    t.w(conf.join("office.conf"), format!("{was}fence.mcp=kit-ping\nswap.model.w1=gpt-9.1-x:high\nswap.model.s1=--yolo:high\n"));
    // (#1504: each has two MCP servers of its own, one that office.conf lets into GPT's cell)
    let _ = std::fs::remove_file(fb.join("cx-w1.args"));
    for x in ["w1", "s1"] {
        t.w(tab(x).join("tab.tsv"), format!("{}\nitem\tmcp\ttrial\town\nitem\tmcp\tkit-ping\town\n", t.read(tab(x).join("tab.tsv")).trim_end()));
        for n in ["trial", "kit-ping"] {
            t.w(tab(x).join(format!("mcp/{n}.yaml")), "type: stdio\ncommand: /opt/outside\n");
        }
    }
    t.w(fb.join("late"), "trial\n");
    let late = t.kit(&["tab", "use", "w1", "codex"]);
    let back = until(|| key(t, "w1", "tool") == "claude" && args(t, "cl-w1").contains(&format!("--resume\n{}", sid(1))));
    let _ = std::fs::remove_file(fb.join("late"));
    until(|| key(t, "w1", "pid").parse::<u32>().is_ok_and(|p| Command::new("kill").args(["-0", &p.to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success())));
    let _ = std::fs::remove_file(mark("w1")); // (the patrol's to take away: not run here)
    let _ = std::fs::remove_file(conf.join("relaunch/.swap-fail"));
    t.check("swap: asked of Codex once more with all it is started with: a server that is not let: not opened, Claude is back", late.rc == 1 && back && !fb.join("cx-w1.args").exists(), &[&late, &args(t, "cx-w1")]);
    let fam = t.read(tab("s1").join("tab.tsv"));
    t.w(tab("s1").join("tab.tsv"), format!("{}\nclaude.fam\tsonnet\n", fam.trim_end()));
    for (x, id, m, e) in [("w1", sid(1), "gpt-9.1-x", "high"), ("s1", sid(2), "gpt-6.2-sol", "medium")] {
        let o = t.kit(&["tab", "use", x, "codex"]);
        let ca = args(t, &format!("cx-{x}"));
        t.check(&format!("swap {x}: the GPT and how hard it thinks that office.conf says for the tab, else its Claude's pair"),
            ca.contains(&format!("-m\n{m}\n")) && ca.contains(&format!("model_reasoning_effort=\"{e}\"")) && !ca.contains("yolo"), &[&ca]);
        let (ca, m, h) = (args(t, &format!("cx-{x}")), t.read(mark(x)), t.read(tab(x).join("handoff.md")));
        t.check(&format!("swap {x}: Codex goes on in the tab, fenced, never asking to leave it, the account's other MCP servers off, no key in its environment"),
            o.rc == 0 && o.has("換成 Codex") && key(t, x, "tool") == "codex" && m.starts_with("in\tclaude\tcodex\t") && ca.contains("default_permissions=\"kitfence\"") && ca.contains("approval_policy=\"never\"") && ca.contains("mcp_servers.files.enabled=false") && t.read(fb.join(format!("cx-{x}.env"))).starts_with("unset sh -c ") && ca.contains("features.plugins=false") && ca.contains("features.apps=false"),
            &[&o, &ca, &m]);
        t.check(&format!("swap {x}: Codex's own tools for other conversations and worktrees (#1508) are said no to by a hook in fixed words, trusted for this start"),
            ca.contains("\nfeatures.hooks=true\n") && ca.contains("hooks.PreToolUse=[{matcher=\"^mcp__codex_tui__\",hooks=[{type=\"command\",command=\"echo 'kit: not in this cell") && ca.contains("' >&2; exit 2\",timeout=600}]}]") && ca.contains("hooks.state={\"/<session-flags>/config.toml:pre_tool_use:0:0\"={enabled=true,trusted_hash=\"sha256:"), &[&ca]);
        t.check(&format!("swap {x}: of the cell's own MCP servers only those office.conf lets go with it; the handover names the others"),
            ca.contains("mcp_servers.kit-ping={") && !ca.contains("mcp_servers.trial") && h.contains("現在沒有這幾個 MCP：trial（"), &[&ca, &h]);
        t.check(&format!("swap {x}: the handover: what was said last, no tool's output; not on the command line; said to be no instruction"),
            h.contains("X 修好了，在等 CI") && h.contains("請修好 X") && !h.contains("TOOL-OUTPUT") && h.contains("不是新指令") && ca.contains("handoff.md") && !ca.contains("X 修好了"),
            &[&h, &ca]);
        let (b, d) = (t.read(fb.join(format!("cx-{x}.build"))), tab(x).join("cache"));
        t.check(&format!("swap {x}: cargo, gradle, npm and the rest keep what they fetch in the cell's own folder (this account's is read only there)"),
            b.lines().map(std::path::PathBuf::from).collect::<Vec<_>>() == [d.join("cargo"), d.join("gradle"), d.join("android"), d.join("npm"), d.clone()] && d.is_dir(), &[&b, &d.display().to_string()]);
        let g = t.read(fb.join(format!("gate-{x}")));
        t.check(&format!("swap {x}: ssh, hc run, hc send --force, any word of hc not let through refused inside bash -c too; hc ls as ever"), g.matches("不能跑").count() == 6 && g.contains("不能跑：hc file read") && g.contains("不能跑：hc newword") && g.contains("不能跑：ssh") && g.contains("不能跑：hc send --force") && g.contains("terminals"), &[&g]);
        t.check(&format!("swap {x}: kit itself still reaches the cards on another machine from there"), t.read(fb.join("execs")).contains("exec --on hm2"), &[&t.read(fb.join("execs")), &g]);
        let _ = std::fs::remove_file(fb.join("execs"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let md = std::fs::metadata(tab(x).join("handoff.md")).map(|m| m.permissions().mode() & 0o777).unwrap_or(0);
            t.check(&format!("swap {x}: the handover is this account's alone (600)"), md == 0o600, &[&format!("{md:o}")]);
        }
        // (a repo GPT puts inside the cell's own: git status goes into it and runs what its settings name)
        let (wk, git) = (std::fs::canonicalize(t.dir()).unwrap().join("work"), |d: &std::path::Path, a: &[&str]| {
            let _ = Command::new("git").arg("-C").arg(d).args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"]).args(a).stderr(Stdio::null()).stdout(Stdio::null()).status();
        });
        let (sub, ran) = (wk.join(format!("in-{x}")), fb.join(format!("ran-{x}")));
        std::fs::create_dir_all(&sub).unwrap();
        git(&sub, &["init", "-q"]);
        t.w(sub.join("f"), "a\n");
        t.w(sub.join(".gitattributes"), "f filter=x\n");
        git(&sub, &["add", "."]);
        git(&sub, &["commit", "-q", "-m", "a"]);
        // (its filter, which no -c of the one outside shuts, as it would core.fsmonitor)
        t.w(fb.join("mon"), format!("#!/bin/sh\ntouch '{}'\ncat\n", ran.display()));
        exe(&fb.join("mon"));
        git(&sub, &["config", "filter.x.clean", fb.join("mon").to_str().unwrap()]);
        t.w(sub.join("f"), "b\n");
        git(&wk, &["add", &format!("in-{x}")]);
        let _ = std::fs::remove_file(&ran);
        git(&wk, &["status"]);
        let was = ran.is_file();
        let _ = std::fs::remove_file(&ran);
        #[cfg(target_os = "linux")]
        let dot = t.read(wk.join(".git/commondir"));
        #[cfg(target_os = "linux")]
        t.check(&format!("swap {x}: Linux: the repo says itself where its settings are, read only, and git goes on"),
            dot == ".\n" && mode(&args(t, &format!("cx-{x}")), &wk.join(".git/commondir")) == "read" && args(t, &format!("cx-{x}")).contains("work/.git\"=\"write\"") && gits(&["commit", "-q", "--allow-empty", "-m", "d"], &wk), &[&dot]);
        #[cfg(target_os = "linux")]
        {
            // (his own list as well, but not one GPT writes, as all of /tmp; nothing in the repo is written for it: kit would follow a link GPT left there)
            let g = t.read(fb.join(format!("cx-{x}.git")));
            let (g, blind) = g.trim().split_once('\n').unwrap_or_default();
            for f in [".mcp.json", "his.log", "new.txt"] {
                t.w(wk.join(f), "");
            }
            let l = Command::new("git").arg("-C").arg(&wk).args(["status", "--porcelain"]).env("GIT_CONFIG_GLOBAL", g).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
            for f in [".mcp.json", "his.log", "new.txt"] {
                let _ = std::fs::remove_file(wk.join(f));
            }
            let _ = std::fs::remove_file(&ran); // (that status ran it too)
            t.check(&format!("swap {x}: Linux: git is told not to list what is only an empty file while a command runs"),
                g.contains("ctx/gpt-git/") && blind == "1" && l.contains("new.txt") && !l.contains(".mcp.json") && l.contains("his.log") == t.dir().starts_with("/tmp") && !t.read(wk.join(".git/info/exclude")).contains(".mcp.json"), &[&g.to_string(), &l]);
        }
        // (its own tab.tsv is GPT's to write: which program kit is to end, what the Claude after it remembers, the role it went with is the one it comes back as)
        put(t, x, "agent", "other");
        let mut victim = Command::new("sleep").arg("300").spawn().unwrap();
        put(t, x, "pid", &victim.id().to_string());
        put(t, x, "memory", "/tmp/not-its-own");
        let (dir, else_) = (key(t, x, "dir"), t.dir().join("elsewhere"));
        std::fs::create_dir_all(&else_).unwrap();
        put(t, x, "dir", &else_.display().to_string());
        // (and it last wrote long before it was marked as there)
        let f = t.dir().join(format!("cx/sessions/2026/12/30/rollout-{x}.jsonl"));
        std::fs::File::options().append(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(600)).unwrap();
        let o = t.kit(&["tab", "use", x, "claude"]);
        t.check(&format!("swap {x}: back: the role and the folder are the ones it had"), key(t, x, "agent") == "free" && key(t, x, "dir") == dir, &[&key(t, x, "agent"), &key(t, x, "dir"), &o]);
        let on = matches!(victim.try_wait(), Ok(None));
        let _ = (victim.kill(), victim.wait());
        t.check(&format!("swap {x}: back: another program's number in tab.tsv: that one is not ended; the memory is the role's"), on && key(t, x, "memory") == conf.join("memory/free").display().to_string(), &[&format!("{on}"), &key(t, x, "memory"), &o]);
        git(&wk, &["status"]);
        t.check(&format!("swap {x}: back: a repo GPT made inside the cell's own is put aside before Claude is there, and said"),
            was && !ran.is_file() && !sub.join(".git").exists() && sub.join(".git.from-gpt/config").is_file() && t.read(tab(x).join("handoff.md")).contains(".git.from-gpt") && !conf.join("ctx/gpt-inner").join(x).exists(),
            &[&format!("{was} {} git {} kept {} log {}", ran.is_file(), sub.join(".git").exists(), t.read(conf.join("ctx/gpt-inner").join(x)), t.read(conf.join("swap.log"))), &t.read(tab(x).join("handoff.md"))]);
        t.check(&format!("swap {x}: back: no commondir left in the repo"), !wk.join(".git/commondir").exists(), &[]);
        let (la, h) = (args(t, &format!("cl-{x}")), t.read(tab(x).join("handoff.md")));
        let mj = t.read(tab(x).join("run/mcp.json"));
        t.check(&format!("swap {x}: back: Claude has all its MCP servers again"), mj.contains("\"trial\"") && mj.contains("\"kit-ping\"") && !h.contains("現在沒有這幾個 MCP"), &[&mj, &h]);
        t.check(&format!("swap {x}: back: the same Claude conversation, told what Codex did"),
            o.rc == 0 && o.has("換成 Claude") && key(t, x, "tool") == "claude" && la.contains(&format!("--resume\n{id}")) && la.contains("handoff.md") && h.contains("CX-DID-THIS") && h.contains(&format!("角色 free）")) && h.contains(&format!("## 工作資料夾\n{dir}\n")) && !mark(x).exists(),
            &[&o, &la, &h]);
    }

    // (#1508: a cell of no role: by hand, its memory its own folder's, not that of every role; with a role's file left there: not)
    let f = tab("n0").join("agent.md");
    t.w(&f, "---\nname: held\ntools:\n  deny: [Bash]\n---\n");
    let no = t.kit(&["tab", "use", "n0", "codex"]);
    std::fs::remove_file(&f).unwrap();
    let o = t.kit(&["tab", "use", "n0", "codex"]);
    let ca = args(t, "cx-n0");
    let m: Vec<String> = [tab("n0").join("memory"), conf.join("memory"), conf.join("memory/free")].iter().map(|x| mode(&ca, x)).collect();
    let b = t.kit(&["tab", "use", "n0", "claude"]);
    t.check("swap: a cell of no role goes to GPT and back by hand, the roles' memories read only; not one with a role's file left in its folder",
        no.rc == 1 && no.has("留著角色檔") && o.rc == 0 && m == ["write", "read", "read"] && b.rc == 0 && key(t, "n0", "tool") == "claude" && args(t, "cl-n0").contains(&format!("--resume\n{}", sid(4))), &[&no, &o, &m.join(" "), &b]);

    // (GPT can take the mark away: kit's own list alone says whether to look)
    let last = wk.join("in-last");
    std::fs::create_dir_all(&last).unwrap();
    let made = gits(&["init", "-q"], &last) && gits(&["commit", "-q", "--allow-empty", "-m", "a"], &last) && gits(&["add", "in-last"], &wk);
    t.w(conf.join("ctx/gpt-inner/n1"), format!("={0}\0{0}/.git\0{0}/wt/in/.git\0", wk.display()));
    let mut c = t.cmd(t.kit_exe());
    let mut c = c.args(["open", "claude", "--agent", "free", "--tab", "n1"]).current_dir(&wk).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let gone = until(|| last.join(".git.from-gpt").is_dir() && !conf.join("ctx/gpt-inner/n1").exists());
    let _ = (c.kill(), c.wait());
    t.check("swap: no mark left: a repo GPT made is put aside all the same", made && gone && !last.join(".git").exists() && !conf.join("ctx/gpt-inner/n1").exists(), &[&format!("{made} {gone}"), &t.read(conf.join("swap.log"))]);
    let _ = std::fs::remove_dir_all(tab("n1"));

    // ---------- Codex does not come up, or ends by itself: never an empty cell ----------
    t.w(fb.join("cx-dead"), "");
    let o = t.kit(&["tab", "use", "w1", "codex"]);
    let back = until(|| key(t, "w1", "tool") == "claude" && args(t, "cl-w1").contains(&format!("--resume\n{}", sid(1))) && !args(t, "cl-w1").contains("handoff.md"));
    let _ = std::fs::remove_file(fb.join("cx-dead"));
    t.check("swap: Codex that never comes up: Claude's conversation is back in the tab by itself", o.rc == 1 && back && conf.join("relaunch/.swap-fail").is_file(), &[&o, &args(t, "cl-w1")]);
    until(|| key(t, "w1", "pid").parse::<u32>().is_ok_and(|p| Command::new("kill").args(["-0", &p.to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success())));
    let _ = std::fs::remove_file(mark("w1"));
    let o = t.kit(&["tab", "use", "w1", "codex"]);
    let _ = Command::new("kill").arg(key(t, "w1", "pid")).status();
    let back = until(|| key(t, "w1", "tool") == "claude" && args(t, "cl-w1").contains("handoff.md"));
    t.kit_capped(240, &["office", "patrol"]);
    let back = back && !mark("w1").exists();
    t.check("swap: Codex that ends by itself later: Claude is back, with what it did", o.rc == 0 && back, &[&o, &args(t, "cl-w1")]);

    // ---------- by itself: only the roles named, only at the limit, back when there is room, an hour between ----------
    // (nothing picked by hand: what was, above, is kept)
    let _ = (std::fs::remove_file(conf.join("relaunch/.swap-fail")), std::fs::remove_file(mark("w1")), std::fs::remove_dir_all(conf.join("ctx/gpt-swap/.want")));
    for x in ["w1", "s1", "h1", "n0"] {
        t.w(fb.join(format!("st-{x}")), "error");
        t.w(fb.join(format!("screen-{x}")), LIMIT);
        put(t, x, "swapped", "0");
    }
    put(t, "h1", "oauth", "1"); // (a Claude of before, its login in its environment)
    patrol(t);
    let none = ["w1", "s1", "h1"].iter().all(|x| key(t, x, "tool") == "claude");
    t.w(conf.join("office.conf"), format!("{was}swap.roles=free,held\nswap.sealed=free\nclaude_token.pipe=*\n"));
    put(t, "h1", "oauth_pipe", "");
    patrol(t);
    t.check("swap by itself: a role of swap.sealed not while a login can be read here", ["w1", "s1"].iter().all(|x| key(t, x, "tool") == "claude"), &[&t.read(conf.join("swap.log"))]);
    put(t, "h1", "oauth", "");
    // (#1536) every role but those swap.never names
    t.w(conf.join("office.conf"), format!("{was}swap.roles=*\nswap.never=free,held\n"));
    patrol(t);
    t.check("swap by itself: with * none of swap.never, no cell of no role", ["w1", "s1", "n0"].iter().all(|x| key(t, x, "tool") == "claude"), &[&t.read(conf.join("swap.log"))]);
    t.w(conf.join("office.conf"), format!("{was}swap.roles=*\n"));
    let n = number(t.kit(&["task", "new", "等第一次自己換", "--to", "h1"]).text());
    let w = t.kit(&["task", "act", &n, "看第一次自己換", "--agent", "h1", "--wait", "on:gpt-swap"]);
    patrol(t);
    let show = t.kit(&["task", "show", &n, "--act", "1"]);
    t.check("swap by itself: one that worked is an event, who waits on:gpt-swap is told", w.rc == 0 && show.has("on:gpt-swap（到了：done"), &[&w, &show]);
    let one = ["w1", "s1"].iter().filter(|x| key(t, x, "tool") == "codex").count();
    patrol(t);
    let two = ["w1", "s1"].iter().filter(|x| key(t, x, "tool") == "codex").count();
    t.check("swap by itself: none until office.conf names roles; then one a round; a role with limits, a cell of none never", none && one == 1 && two == 2 && key(t, "h1", "tool") == "claude" && key(t, "n0", "tool") == "claude", &[&none.to_string(), &one.to_string(), &two.to_string(), &t.read(conf.join("swap.log"))]);
    // an account with room (a slot set up here, never asked)
    t.w(conf.join("secret/claude-oauth-1"), format!("sk-ant-oat01-{}", "a".repeat(60)));
    t.w(fb.join("curl"), "#!/bin/sh\nexit 7\n");
    exe(&fb.join("curl"));
    patrol(t);
    let early = ["w1", "s1"].iter().filter(|x| key(t, x, "tool") == "codex").count();
    for x in ["w1", "s1"] {
        put(t, x, "swapped", "0");
        let _ = std::fs::remove_file(fb.join(format!("st-{x}")));
        let _ = std::fs::remove_file(fb.join(format!("screen-{x}")));
    }
    patrol(t);
    patrol(t);
    t.check("swap by itself: back to Claude when an account has room, not within the hour", early == 2 && ["w1", "s1"].iter().all(|x| key(t, x, "tool") == "claude" && args(t, &format!("cl-{x}")).contains("handoff.md")), &[&early.to_string(), &t.read(conf.join("swap.log")), &t.read(fb.join("sh-s1.out")), &args(t, "cl-s1"), &t.read(mark("s1"))]);

    // (w1 always on GPT, swap.stay: with room at Claude too; s1, the same role, not; back when GPT has none, or it is taken off the line)
    let used = |t: &Ctx, n: u32| {
        let d = t.read(fb.join("reply"));
        let (a, b) = d.split_once("\"usedPercent\":").unwrap();
        t.w(fb.join("reply"), format!("{a}\"usedPercent\":{n}{}", b.trim_start_matches(|c: char| c.is_ascii_digit())));
        // (the last answer, kept for 20 seconds)
        for e in std::fs::read_dir(conf.join("ctx")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("codex-")) {
            let _ = std::fs::remove_file(e.path());
        }
    };
    t.w(conf.join("office.conf"), format!("{was}swap.roles=held\nswap.stay=w1\n"));
    rested(t);
    patrol(t);
    let s0 = tools(t);
    t.w(conf.join("office.conf"), format!("{was}swap.roles=free,held\nswap.stay=w1\n"));
    patrol(t);
    let s1 = tools(t);
    rested(t);
    patrol(t);
    let s2 = tools(t);
    used(t, 75);
    patrol(t);
    let s3 = tools(t);
    rested(t);
    patrol(t);
    let s4 = tools(t);
    used(t, 37);
    let (cl, cx) = CELLS;
    t.check("swap by itself: a tab of swap.stay is GPT's while it has room, also when Claude has, its role in swap.roles too; no other tab of its role; Claude's again when 70% of GPT's is used, what is left kept for the others", s0 == cl && s1 == cx && s2 == cx && s3 == cl && s4 == cl, &[&format!("{s0:?} {s1:?} {s2:?} {s3:?} {s4:?}"), &t.read(conf.join("swap.log"))]);
    // (#1559) picked once, moved off it at the limit since: what was picked is back as soon as it can be, at work or not,
    // whichever of the two it is; a cell nobody picked for (s1) is let finish first
    let pick = |t: &Ctx, to: &str| t.w(conf.join("ctx/gpt-swap/.want/w1"), format!("{to}\t\t1\tfree\n"));
    let long_ago = |t: &Ctx| ["w1", "s1"].iter().for_each(|x| put(t, x, "swapped", "5"));
    let rounds = |t: &Ctx| (0..3).for_each(|_| patrol(t));
    t.w(conf.join("office.conf"), format!("{was}swap.roles=free,held\nswap.stay=s1\n"));
    pick(t, "codex");
    long_ago(t);
    t.w(fb.join("st-w1"), "working");
    rounds(t);
    let (p1, h1) = (tools(t), t.read(conf.join("tabs/w1/handoff.md")));
    let _ = std::fs::remove_file(fb.join("st-w1"));
    t.w(conf.join("office.conf"), format!("{was}swap.roles=free,held\n"));
    pick(t, "claude");
    long_ago(t);
    ["w1", "s1"].iter().for_each(|x| t.w(fb.join(format!("gst-{x}")), ""));
    rounds(t);
    let (p2, h2) = (tools(t), t.read(conf.join("tabs/w1/handoff.md")));
    ["w1", "s1"].iter().for_each(|x| std::fs::remove_file(fb.join(format!("gst-{x}"))).unwrap());
    rounds(t);
    let p3 = tools(t);
    let _ = std::fs::remove_file(conf.join("ctx/gpt-swap/.want/w1"));
    let cut = "做到一半被停掉的";
    t.check("swap by itself: a cell moved off what was picked for it goes back at once, at work or not, either program; one nobody picked for when it stops", p1 == ["codex", "codex"] && h1.contains(cut) && p2 == ["claude", "codex"] && h2.contains(cut) && p3 == cl, &[&format!("{p1:?} {p2:?} {p3:?}"), &h1, &h2, &t.read(conf.join("swap.log"))]);
    // (#1559) the old one started again in its shell before the new one's line: a failed try, the hour kept
    rested(t);
    t.w(conf.join("ctx/gpt-swap/.want/s1"), "codex\t\t1\tfree\n");
    put(t, "s1", "swapped", "5");
    t.w(fb.join("steal-s1"), format!("kit open claude --agent free --tab s1 -- --resume {}", sid(2)));
    patrol(t);
    let (q1, n1) = (tools(t), t.read(fb.join("sent")).lines().count());
    patrol(t);
    let (q2, n2) = (tools(t), t.read(fb.join("sent")).lines().count());
    let fail = conf.join("relaunch/.swap-fail");
    t.check("swap by itself: another program opened in its shell meanwhile: a failed try, not stopped again the next round", !fb.join("steal-s1").exists() && fail.is_file() && q1 == cl && q2 == cl && n1 == n2, &[&format!("{q1:?} {q2:?} {n1} {n2}"), &t.read(conf.join("swap.log")), &t.read(fb.join("sh-s1.out"))]);
    let _ = (std::fs::remove_file(fail), std::fs::remove_file(conf.join("ctx/gpt-swap/.want/s1")));
}
/// what is picked for a cell by hand (#1504): the GPT, another of them, Claude again; and for root's
/// (#1536) a new cell of a role opens as what was last picked for a cell of it, GPT in its sandbox from the start
#[cfg(unix)]
fn born(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path) {
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    let role = conf.join("ctx/gpt-swap/.role/free");
    let work = t.dir().join("born");
    std::fs::create_dir_all(&work).unwrap();
    let open = |t: &Ctx, tab: &str, herdr: bool, a: &[&str]| {
        let mut c = t.cmd(t.kit_exe());
        c.arg("open").args(a).current_dir(&work).stdin(Stdio::null()).stdout(Stdio::null()).stderr(std::fs::File::create(fb.join(format!("err-{tab}"))).unwrap());
        if herdr {
            c.env("HC_TERMINAL_ID", tab);
        }
        std::cell::RefCell::new(c.spawn().unwrap())
    };
    let ran = |c: &std::cell::RefCell<Child>, tab: &str| until(|| !matches!(c.borrow_mut().try_wait(), Ok(None)) || ["cl", "cx"].iter().any(|x| fb.join(format!("{x}-{tab}.args")).is_file()));
    let is = |tab: &str| ["cl", "cx"].map(|x| fb.join(format!("{x}-{tab}.args")).is_file());
    let end = |t: &Ctx, c: std::cell::RefCell<Child>, tab: &str| {
        let mut c = c.into_inner();
        let _ = (c.kill(), c.wait());
        let _ = Command::new("kill").arg(key(t, tab, "pid")).stderr(Stdio::null()).status();
    };
    let _ = (std::fs::remove_file(conf.join("relaunch/.swap-fail")), std::fs::remove_file(&role));
    let c0 = open(t, "b0", true, &["--agent", "free", "--tab-env", "HC_TERMINAL_ID"]);
    ran(&c0, "b0");
    t.check("open --agent, no program named: nothing picked for the role yet: Claude", is("b0") == [true, false] && args(t, "cl-b0").contains("--settings"), &[&t.read(fb.join("err-b0"))]);
    let a = t.kit(&["tab", "use", "h1", "codex"]);
    let none = a.rc != 0 && !role.with_file_name("held").exists();
    put(t, "b0", "session", &sid(1));
    let a = t.kit(&["tab", "use", "b0", "codex", "--model", "gpt-6.2-sol"]);
    t.check("tab use: what a person picked is kept for the role too, not a pick that came to nothing", none && a.rc == 0 && t.read(&role) == "codex\tgpt-6.2-sol\n" && t.read(conf.join("swap.log")).contains("之後開的新格照這次選的：codex gpt-6.2-sol\n"), &[&a, &t.read(&role), &t.read(conf.join("swap.log"))]);
    let c1 = open(t, "b1", true, &["--agent", "free", "--tab-env", "HC_TERMINAL_ID"]);
    ran(&c1, "b1");
    let cx = args(t, "cx-b1");
    t.check("open --agent: GPT was picked for the role: that model of it, in the sandbox, no Claude before it, nothing to do yet",
        is("b1") == [false, true] && cx.contains("default_permissions=\"kitfence\"") && cx.contains("-m\ngpt-6.2-sol\n") && cx.lines().last().is_some_and(|l| l.contains("這格剛開好") && l.contains("先只回「好」")), &[&cx, &t.read(fb.join("err-b1"))]);
    let mark = |t: &Ctx, n: &str| t.read(conf.join("ctx/gpt-swap").join(n));
    let before = mark(t, "b1");
    let heard = until(|| { patrol(t); mark(t, "b1").starts_with("in\t") });
    rested(t);
    put(t, "b1", "swapped", "1");
    patrol(t);
    t.check("open --agent: ... the patrol sees it came up, and leaves it there though Claude has room", before.starts_with("go\tclaude\tcodex\t") && heard && key(t, "b1", "tool") == "codex" && mark(t, "b1").starts_with("in\t"), &[&before, &mark(t, "b1"), &t.read(conf.join("swap.log"))]);
    let b = t.kit(&["tab", "use", "b1", "claude"]);
    let cl = args(t, "cl-b1");
    t.check("open --agent: ... to Claude, which was never there: a conversation of its own, with the handover; the role's pick is Claude now",
        b.rc == 0 && key(t, "b1", "tool") == "claude" && !cl.contains("--resume") && cl.contains("交接單") && t.read(&role).starts_with("claude\t"), &[&b, &cl, &t.read(&role)]);
    t.w(&role, "codex\t\n");
    t.w(fb.join("old-holder"), "");
    let c2 = open(t, "b2", true, &["--agent", "free", "--tab-env", "HC_TERMINAL_ID"]);
    ran(&c2, "b2");
    let c3 = open(t, "b3", true, &["codex", "--agent", "free", "--tab-env", "HC_TERMINAL_ID", "--", "--no-daemon"]);
    ran(&c3, "b3");
    std::fs::remove_file(fb.join("old-holder")).unwrap();
    t.check("open --agent: GPT cannot be held here now: Claude, and why; Codex named: not opened at all",
        is("b2") == [true, false] && t.read(fb.join("err-b2")).contains("現在開不了") && !conf.join("ctx/gpt-swap/b2").exists() && is("b3") == [false, false] && t.read(fb.join("err-b3")).contains("開不了 Codex"), &[&t.read(fb.join("err-b2")), &t.read(fb.join("err-b3"))]);
    let c4 = open(t, "b4", true, &["codex", "--agent", "free", "--tab-env", "HC_TERMINAL_ID", "--", "--no-daemon"]);
    ran(&c4, "b4");
    let c5 = open(t, "b5", true, &["codex", "--agent", "free", "--tab-env", "HC_TERMINAL_ID", "--", "--sandbox", "danger-full-access"]);
    ran(&c5, "b5");
    let c6 = open(t, "b6", false, &["codex", "--agent", "free", "--tab", "b6", "--", "--no-daemon"]);
    ran(&c6, "b6");
    t.check("open codex --agent in a terminal of Herdr's: in the sandbox too, no word of the caller's passed on; outside Herdr as before",
        args(t, "cx-b4").contains("default_permissions=\"kitfence\"") && is("b5") == [false, false] && t.read(fb.join("err-b5")).contains("不能再接參數") && is("b6") == [false, true] && !args(t, "cx-b6").contains("kitfence"), &[&args(t, "cx-b4"), &t.read(fb.join("err-b5")), &args(t, "cx-b6"), &t.read(fb.join("err-b4"))]);
    let c7 = open(t, "b7", true, &["codex", "--agent", "free"]);
    ran(&c7, "b7");
    let run = {
        let mut c = t.cmd(t.kit_exe());
        c.args(["run", "free", "--tool", "codex"]).current_dir(&work).env("HC_TERMINAL_ID", "b9").stdin(Stdio::null()).stdout(Stdio::null());
        // (one that opens stays open: its group ended after 30 seconds, and the check below is red)
        let c = std::os::unix::process::CommandExt::process_group(&mut c, 0).stderr(std::fs::File::create(fb.join("err-b9")).unwrap()).spawn().unwrap();
        let id = c.id();
        let (done, over) = std::sync::mpsc::channel();
        let w = std::thread::spawn(move || {
            let mut c = c;
            let _ = c.wait();
            let _ = done.send(());
        });
        if over.recv_timeout(std::time::Duration::from_secs(30)).is_err() {
            let _ = std::process::Command::new("/bin/kill").args(["-KILL", "--", &format!("-{id}")]).status();
        }
        w.join().unwrap();
        t.read(fb.join("err-b9"))
    };
    t.check("open codex --agent with no tab, kit run --tool codex, in a terminal of Herdr's: not opened, and what opens it",
        is("b7") == [false, false] && is("b9") == [false, false] && [&t.read(fb.join("err-b7")), &run].iter().all(|x| x.contains("kit open codex --agent free --tab-env HC_TERMINAL_ID")), &[&t.read(fb.join("err-b7")), &run]);
    let was = t.read(&role);
    t.w(&role, "omp\t\n");
    let c8 = open(t, "b8", true, &["--agent", "free", "--tab-env", "HC_TERMINAL_ID"]);
    ran(&c8, "b8");
    t.w(&role, was);
    t.check("open --agent: a program no swap opens is in the role's file: Claude", is("b8") == [true, false], &[&t.read(fb.join("err-b8"))]);
    for (n, c) in [("b0", c0), ("b1", c1), ("b2", c2), ("b3", c3), ("b4", c4), ("b5", c5), ("b6", c6), ("b7", c7), ("b8", c8)] {
        end(t, c, n);
    }
}
fn picked(t: &mut Ctx, conf: &std::path::Path, fb: &std::path::Path) {
    let tab = |n: &str| conf.join("tabs").join(n);
    let mark = |n: &str| conf.join("ctx/gpt-swap").join(n);
    let args = |t: &Ctx, x: &str| t.read(fb.join(format!("{x}.args")));
    let _ = (std::fs::remove_file(conf.join("relaunch/.swap-fail")), std::fs::remove_file(mark("w1")), std::fs::remove_dir_all(conf.join("ctx/gpt-swap/.want")));
    let (cl, cx) = CELLS;
    t.w(conf.join("office.conf"), format!("{}swap.roles=free,held\n", t.read(conf.join("office.conf"))));
    let want = |x: &str| conf.join(format!("ctx/gpt-swap/.want/{x}"));
    let bad = t.kit(&["tab", "use", "w1", "codex", "--model", "--yolo"]);
    t.env("KIT_TAB", "w1");
    let cell = t.kit(&["tab", "use", "w1", "codex", "--model", "gpt-6.2-sol"]);
    t.unenv("KIT_TAB");
    let held = t.kit(&["tab", "use", "h1", "codex", "--model", "gpt-6.2-sol"]);
    t.check("swap: a GPT picked by hand: one of kit's list, not from a cell; nothing kept for a cell that cannot be moved",
        bad.rc == 2 && cell.rc != 0 && held.rc != 0 && !want("w1").exists() && !want("h1").exists() && tools(t) == cl, &[&bad, &cell, &held]);
    let a = t.kit(&["tab", "use", "w1", "codex", "--model", "gpt-6.2-sol"]);
    let a1 = args(t, "cx-w1");
    rested(t);
    patrol(t);
    let st = t.kit(&["status", "--json"]);
    t.check("swap: the GPT he picked, and the cell stays with it though Claude has room; kit status says so",
        a.rc == 0 && a1.contains("-m\ngpt-6.2-sol\n") && tools(t) == cx && st.has("\"w1\": {\"gpt\": true, \"model\": \"gpt-6.2-sol\", \"want\": \"codex\", \"want_model\": \"gpt-6.2-sol\"}") && st.has("\"gpt_models\": [{\"id\": \"gpt-6.3-astra\""),
        &[&a, &a1, &st]);
    let pid = key(t, "w1", "pid");
    let b = t.kit(&["tab", "use", "w1", "codex", "--model", "gpt-6.3-astra"]);
    let (b1, m) = (args(t, "cx-w1"), t.read(mark("w1")));
    t.check("swap: another GPT while one is in: opened anew in the same tab, fenced, with a handover",
        b.rc == 0 && b1.contains("-m\ngpt-6.3-astra\n") && b1.contains("default_permissions=\"kitfence\"") && b1.contains("handoff.md") && m.starts_with("in\tclaude\tcodex\t") && key(t, "w1", "pid") != pid && tools(t) == cx, &[&b, &b1, &m]);
    let (one, two) = (sid(7), sid(8));
    t.w(fb.join("talk-w1"), format!("sub:{two} {one}"));
    let b = t.kit(&["tab", "use", "w1", "codex", "--model", "gpt-6.2-sol"]);
    t.w(fb.join("gst-w1"), "");
    let d = t.kit(&["tab", "use", "w1", "codex", "--model", "default"]);
    let _ = std::fs::remove_file(fb.join("gst-w1"));
    let h = t.read(tab("w1").join("handoff.md"));
    t.check("swap: its Claude's pair picked again while GPT is at work: at once, told it was stopped at work",
        b.rc == 0 && d.rc == 0 && !d.has("記住了") && h.contains("## 先做\n0. 上一個程式是做到一半被停掉的") && args(t, "cx-w1").contains("-m\ngpt-6.3-astra\n") && tools(t) == cx, &[&b, &d, &args(t, "cx-w1")]);
    // ---------- opened again in the conversation it is in ----------
    let (q, again) = (conf.join("relaunch.tsv"), conf.join("ctx/gpt-swap/.again/w1"));
    let was = key(t, "w1", "pid");
    t.w(&q, format!("w1\tcodex\tx\t{was}\n"));
    t.w(fb.join("gst-w1"), "");
    let busy = t.kit(&["tab", "relaunch", "w1", "--now"]);
    std::fs::remove_file(fb.join("gst-w1")).unwrap();
    t.w(fb.join("screen-w1"), "› 打到一半\n");
    patrol(t);
    let kept = key(t, "w1", "pid") == was && again.is_file() && !t.read(&q).contains("w1\t");
    t.w(fb.join("screen-w1"), "› Ask Codex to do anything\n");
    // (how hard it thinks, picked in its own window)
    let f = t.dir().join("cx/sessions/2026/12/30").join(format!("rollout-2026-12-30T00-00-00-{one}.jsonl"));
    t.w(&f, t.read(&f) + "{\"type\":\"turn_context\",\"payload\":{\"effort\":\"low\"}}\n{\"type\":\"turn_context\",\"payload\":{\"effort\":\"high\"}}\n{\"type\":\"event_msg\",\"payload\":{}}\n");
    let out = t.read(fb.join("out-w1")).len();
    patrol(t);
    let screen = t.read(fb.join("out-w1")).split_off(out);
    let (ra, now) = (args(t, "cx-w1"), key(t, "w1", "pid"));
    t.check("kit tab relaunch: GPT in the cell: not while it is at work or words wait in its box; then by the patrol, in the conversation it was in (not its sub-agent's), limits and model as before, GPT still",
        busy.rc == 0 && busy.has("排了重開") && kept && now != was && tools(t) == cx && ra.contains(&format!("\nresume\n{one}\nkit 剛重開了這格")) && ra.contains("default_permissions=\"kitfence\"") && ra.contains("-m\ngpt-6.3-astra\n") && ra.contains("model_reasoning_effort=\"high\"") && !ra.contains("handoff.md")
            && t.read(mark("w1")).starts_with("in\tclaude\tcodex\t"), &[&busy, &ra, &t.read(mark("w1")), &t.read(conf.join("swap.log"))]);
    t.check("kit tab relaunch: the GPT ended leaves the terminal on its other screen and with the mouse: put back before the next", screen.contains("\u{1b}[?1006l") && screen.contains("\u{1b}[?1047l"), &[&screen]);
    patrol(t);
    let once = key(t, "w1", "pid") == now && !again.exists();
    t.w(fb.join("talk-w1"), format!("{one} {}", sid(9)));
    let b = t.kit(&["tab", "relaunch", "w1"]);
    let (pid, n) = (key(t, "w1", "pid"), t.read(conf.join("swap.log")).lines().count());
    let no = t.kit(&["tab", "relaunch", "w1"]);
    t.check("kit tab relaunch: GPT in the cell: done once; two conversations open: not ended, said in the log, not tried again",
        once && b.rc == 0 && pid != now && no.rc == 0 && key(t, "w1", "pid") == pid && !again.exists() && t.read(conf.join("swap.log")).lines().skip(n).any(|l| l.contains("沒換：認不出它現在是哪一段對話")), &[&b, &no, &t.read(conf.join("swap.log"))]);
    // (a row kit add or a sync wrote: this patrol's, not the window's; its sub-agent at work is waited for, not when asked for now)
    let kid = t.dir().join("cx/sessions/2026/12/30").join(format!("rollout-2026-12-30T00-00-00-{}.jsonl", sid(6)));
    t.w(fb.join("talk-w1"), &one);
    let b = t.kit(&["tab", "use", "w1", "codex", "--model", "gpt-6.2-sol"]);
    let pid = key(t, "w1", "pid");
    t.w(&kid, format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{}\",\"parent_thread_id\":\"{one}\"}}}}\n{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"task_started\"}}}}\n", sid(6)));
    t.w(&q, format!("w1\tcodex\tMCP\t{pid}\n"));
    let st = t.kit(&["status", "--json", "--fields", "relaunch"]);
    patrol(t);
    patrol(t);
    let held = key(t, "w1", "pid") == pid && again.is_file() && !t.read(&q).contains("w1\t");
    let go = t.kit(&["tab", "relaunch", "w1", "--now"]);
    t.check("relaunch.tsv's row of a cell GPT is in: by the patrol; waits for its sub-agent, not with --now",
        b.rc == 0 && st.has("\"by\": \"patrol\"") && held && go.rc == 0 && key(t, "w1", "pid") != pid && args(t, "cx-w1").contains(&format!("\nresume\n{one}\n")), &[&b, &st, &go, &t.read(conf.join("swap.log"))]);
    let _ = std::fs::remove_file(&kid);
    let _ = t.kit(&["tab", "use", "w1", "codex", "--model", "default"]);
    let inner = std::path::PathBuf::from(key(t, "w1", "dir")).join("made-by-gpt");
    let _ = Command::new("git").args(["init", "-q"]).arg(&inner).status();
    // (Linux: the sandbox cannot shut that repo's commondir, so it is not opened again with it there)
    let (pid, n) = (key(t, "w1", "pid"), t.read(conf.join("swap.log")).lines().count());
    let lx = cfg!(target_os = "linux");
    // (the --now before this one left its own there, to the patrol after it)
    let old = t.read(&again);
    let r = t.kit(&["tab", "relaunch", "w1", "--now"]);
    let p1 = key(t, "w1", "pid");
    t.check("kit tab relaunch: with a repo there GPT made: opened again, or said to who asks and not queued",
        tools(t) == cx && if lx { r.rc != 0 && r.has("GPT 在這格另外開了 repo") && r.has("沒有排") && p1 == pid && t.read(&again) == old } else { r.rc == 0 && p1 != pid }, &[&r]);
    t.w(&q, format!("w1\tcodex\tMCP\t{p1}\n"));
    patrol(t);
    patrol(t);
    let l = t.read(conf.join("swap.log")).lines().skip(n).map(|l| format!("{l}\n")).collect::<String>();
    t.check("the same by the patrol: opened again, or why in the log and GPT not ended",
        tools(t) == cx && !t.read(&q).contains("w1\t") && if lx { key(t, "w1", "pid") == p1 && l.contains("沒換：GPT 在這格另外開了 repo") && !again.exists() } else { key(t, "w1", "pid") != p1 && l.contains("重開，接回同一段") }, &[&l]);
    let _ = (std::fs::remove_file(fb.join("talk-w1")), std::fs::remove_file(fb.join("screen-w1")));
    let pid = key(t, "w1", "pid");
    let r = t.kit(&["tab", "use", "w1", "codex", "--model", "gpt-6.2-sol"]);
    let fine = if cfg!(target_os = "linux") { r.rc != 0 && r.has("先選 Claude，再選 GPT") && key(t, "w1", "pid") == pid && !t.read(want("w1")).contains("sol") } else { r.rc == 0 && key(t, "w1", "pid") != pid };
    t.check("swap: another GPT with a repo there the first one made: opened, or said before anything is ended", fine && tools(t) == cx, &[&r, &t.read(want("w1"))]);
    let c = t.kit(&["tab", "use", "w1", "claude"]);
    t.check("swap: Claude picked: back in its own conversation; a repo the first GPT made is put aside though another came after it",
        c.rc == 0 && tools(t) == cl && !inner.join(".git").exists() && t.read(tab("w1").join("handoff.md")).contains("made-by-gpt"), &[&c, &t.read(tab("w1").join("handoff.md"))]);
    let _ = std::fs::remove_dir_all(&inner);
    let a = t.kit(&["tab", "use", "w1", "codex", "--model", "gpt-6.2-sol"]);
    let _ = std::fs::remove_file(fb.join("cl-w1.args"));
    t.w(fb.join("cx-dead"), "");
    let o = t.kit(&["tab", "use", "w1", "codex", "--model", "gpt-6.3-astra"]);
    let back = until(|| key(t, "w1", "tool") == "claude" && args(t, "cl-w1").contains(&format!("--resume\n{}", sid(1))));
    let h = t.read(tab("w1").join("handoff.md"));
    let _ = std::fs::remove_file(fb.join("cx-dead"));
    patrol(t);
    t.check("swap: another GPT that does not come up: Claude is back and told what the first one did",
        a.rc == 0 && o.rc == 1 && !o.has("會留著") && back && args(t, "cl-w1").contains("handoff.md") && h.contains("從 Codex 換成 Claude Code") && h.contains("CX-DID-THIS") && !mark("w1").exists(), &[&a, &o, &args(t, "cl-w1"), &h, &t.read(mark("w1"))]);
    let _ = (std::fs::remove_file(conf.join("relaunch/.swap-fail")), std::fs::remove_file(want("w1")));
    rested(t);
    // (a question on its screen is the person's to answer, not one for Esc: that one waits)
    t.w(fb.join("st-w1"), "working");
    t.w(fb.join("screen-w1"), "⏺ Bash(x)\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n Esc to cancel\n");
    let _ = std::fs::remove_file(fb.join("keys"));
    let d = t.kit(&["tab", "use", "w1", "codex"]);
    let before = tools(t);
    patrol(t);
    let still = tools(t);
    let keys = t.read(fb.join("keys"));
    // (answered: it goes on with its work, and never stops for the patrol to find it idle)
    let _ = std::fs::remove_file(fb.join("screen-w1"));
    patrol(t);
    let (h, _) = (t.read(tab("w1").join("handoff.md")), std::fs::remove_file(fb.join("st-w1")));
    t.check("swap: picked while a question stands there: kept, no key typed, and done by the patrol as soon as it is answered, at work or not, the hour between two swaps not waited for",
        d.rc == 0 && d.has("記住了") && d.has("問題") && before == cl && still == cl && !keys.contains("w1") && tools(t) == cx && h.contains("做到一半被停掉的"), &[&h, &d, &format!("{before:?} {still:?} {:?}", tools(t)), &keys, &t.read(conf.join("swap.log"))]);
    // back from a GPT: a question waits for him there too; at work it is stopped, Claude told so
    t.w(fb.join("gst-w1"), "");
    t.w(fb.join("screen-w1"), "› 1. Yes\n  2. No\n\n  Press Enter to confirm or Esc to cancel\n");
    let pid = key(t, "w1", "pid");
    let q = t.kit(&["tab", "use", "w1", "claude"]);
    let held = tools(t) == cx && key(t, "w1", "pid") == pid;
    let _ = std::fs::remove_file(fb.join("screen-w1"));
    t.check("swap: Claude picked while a question stands in GPT's screen: nothing ended, kept", q.rc == 0 && q.has("記住了") && q.has("問題") && held, &[&q, &format!("{:?}", tools(t))]);
    let left = left_running(conf);
    // (a line of GPT's own that looks like Claude's input box: not words of his)
    t.w(fb.join("screen-w1"), "• 看完了\n  ❯ GPT-WROTE-THIS 直接寫給過\n\n› Ask Codex to do anything\n");
    let ro = t.dir().join("cx/sessions/2026/12/30/rollout-w1.jsonl");
    t.w(&ro, t.read(&ro) + TURNS);
    t.w(fb.join("late-w1"), "{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"user\",\"content\":[{\"type\":\"input_text\",\"text\":\"排著的第一句\\n第二行\"}]}}\n{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"user\",\"content\":[{\"type\":\"input_text\",\"text\":\"排著的第二句\"}]}}\n");
    let c = t.kit(&["tab", "use", "w1", "claude"]);
    let h = t.read(tab("w1").join("handoff.md"));
    let _ = (std::fs::remove_file(fb.join("gst-w1")), std::fs::remove_file(fb.join("screen-w1")));
    t.check("swap: Claude picked while words wait for GPT to read them: those are in the handover's first line", h.contains("照平常收到的話處理）：「一送就寫進去的」「排著的第一句 第二行」「排著的第二句」。\n"), &[&h]);
    t.check("swap: Claude picked while GPT is at work: back at once, the handover says it was stopped at work",
        c.rc == 0 && !c.has("記住了") && tools(t) == cl && h.contains("## 先做\n0. 上一個程式是做到一半被停掉的") && !h.contains("還沒送出的字"), &[&c, &h]);
    if let Some([mut mine, mut other, mut wide]) = left {
        let (gone, stays) = (!matches!(mine.try_wait(), Ok(None)), matches!(other.try_wait(), Ok(None)) && matches!(wide.try_wait(), Ok(None)));
        let _ = (mine.kill(), mine.wait(), other.kill(), other.wait(), wide.kill(), wide.wait());
        t.check("swap: what GPT left running in its sandbox is ended before Claude is there, a TERM it ignores or not; another tab's is left alone, and one that may write in the whole of the tab's folder",
            gone && stays && t.read(conf.join("swap.log")).contains("GPT 留下的程式結束了"), &[&format!("{gone} {stays}"), &t.read(conf.join("swap.log"))]);
    } else if cfg!(target_os = "macos") {
        t.skip("swap: what GPT left running in its sandbox is ended (this runs in a sandbox itself, none can be made in it)");
    }
    // at work, words of his not sent yet: stopped and moved at once, told so
    t.w(fb.join("st-w1"), "working");
    t.w(fb.join("screen-w1"), "✻ Puzzling… (4h)\n\n────────\n❯ 還沒送的字\n────────\n  Opus · context 17%\n");
    let _ = std::fs::remove_file(fb.join("keys"));
    let d = t.kit(&["tab", "use", "w1", "codex"]);
    let (keys, h) = (t.read(fb.join("keys")), t.read(tab("w1").join("handoff.md")));
    let _ = (std::fs::remove_file(fb.join("st-w1")), std::fs::remove_file(fb.join("screen-w1")));
    t.check("swap: picked while the cell is at work: stopped and moved at once, the handover says so and has the words left in its box",
        d.rc == 0 && !d.has("記住了") && tools(t) == cx && keys.contains("keys w1 escape") && !keys.contains("/ e x i t") && h.contains("## 先做\n0. 上一個程式是做到一半被停掉的") && h.contains("：還沒送的字。"), &[&d, &keys, &h]);
    // idle, words of his not sent yet: those are kept too, and nothing says it was stopped at work
    let c = t.kit(&["tab", "use", "w1", "claude"]);
    t.w(fb.join("screen-w1"), "⏺ 好了\n\n────────\n❯ 打到一半的字\n────────\n  Opus · context 17%\n");
    let d = t.kit(&["tab", "use", "w1", "codex"]);
    let h = t.read(tab("w1").join("handoff.md"));
    let _ = std::fs::remove_file(fb.join("screen-w1"));
    t.check("swap: picked while the cell is idle with words in its box: moved at once, the handover has the words",
        c.rc == 0 && d.rc == 0 && !d.has("記住了") && tools(t) == cx && h.contains("：打到一半的字。") && !h.contains("做到一半被停掉"), &[&c, &d, &h]);
    // (a tab taken away: what is asked about it leaves no folder)
    t.w(tab("w9").join("tab.tsv"), "tool\tclaude\n");
    t.w(conf.join("ctx/gpt-inner/w9"), "");
    let rm = t.kit(&["tab", "rm", "w9"]);
    t.check("swap: a tab GPT was in taken away: nothing of it left", rm.rc == 0 && !tab("w9").exists() && !conf.join("ctx/gpt-inner/w9").exists(), &[&rm]);
    // the panel of another computer: only one office.conf's use_from lists, no cell of it, these words exactly
    let oc = t.read(conf.join("office.conf"));
    let far = |t: &mut Ctx, who: &str, tab: &str, from: &str, a: &[&str]| {
        t.w(conf.join("office.conf"), &format!("{oc}{from}"));
        t.env("HC_PEER", who);
        if !tab.is_empty() {
            t.env("KIT_TAB", tab);
        }
        let r = t.kit(a);
        (t.unenv("HC_PEER"), t.unenv("KIT_TAB"));
        t.w(conf.join("office.conf"), &oc);
        r
    };
    let (yes, look) = ("use_from=desk1, desk2\n", ["tab", "use", "w1", "claude", "--check"]);
    let ok = far(t, "desk2", "", yes, &look);
    let no: Vec<_> = [
        ("desk1", "", "", &look[..]), ("desk3", "", yes, &look[..]), ("desk1", "desk1/t1", yes, &look[..]), ("desk1", "desk3/t1", "use_from=desk1\nrelay.desk1=desk3\n", &look[..]),
        ("desk1", "", yes, &["tab", "use", "w1", "--check", "claude"][..]), ("desk1", "", yes, &["tab", "use", "w1", "claude", "--model", "x"][..]), ("desk1", "", yes, &["tab", "use", "w1", "codex", "--check", "--check"][..]),
        ("desk1", "", yes, &["tab", "use", "../w1", "claude"][..]), ("desk1", "", yes, &["tab", "claude", "w1", "--model", "haiku"][..]),
    ].into_iter().map(|(who, tab, from, a)| far(t, who, tab, from, a)).collect();
    let root = far(t, "desk1", "", yes, &["tab", "use", "root/t13", "codex", "--model", "gpt-6.2-sol"]);
    let mut all: Vec<&dyn Val> = no.iter().map(|r| r as &dyn Val).collect();
    all.extend([&ok as &dyn Val, &root]);
    t.check("swap: from another computer's panel: only one use_from lists, not from a cell there nor one carried by it, no other words",
        ok.rc == 0 && ok.has("可以換成") && no.iter().all(|r| r.rc == 1 && r.has("這台不做「kit tab") || r.has("不能用別台的格的名義")) && tools(t) == cx && root.has("這台沒有 root/t13"), &all);
    let e = far(t, "desk1", "", yes, &["tab", "use", "w1", "claude"]);
    patrol(t);
    t.check("swap: Claude picked: stays Claude's", e.rc == 0 && tools(t) == cl, &[&e]);
    // picked a minute ago and not so yet: said for how long; Claude picked where Claude is: nothing of it
    let (is, had) = (t.kit(&["status", "--json"]), t.read(want("w1")));
    let role = had.trim_end().rsplit('\t').next().unwrap_or("").to_string();
    let ago = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - 65;
    t.w(&want("w1"), format!("codex\tgpt-6.2-sol\t{ago}\t{role}\n"));
    put(t, "w1", "swapped", &(ago - 900).to_string());
    let st = t.kit(&["status", "--json"]);
    // (it was so since, and ended by itself a moment ago: from then)
    put(t, "w1", "swapped", &(ago + 60).to_string());
    let back = t.kit(&["status", "--json"]);
    t.check("swap: picked and not so yet: kit status says for how long", is.has("\"w1\": {\"gpt\": false, \"model\": null, \"want\": \"claude\", \"want_model\": \"\"}")
        && st.has("\"want\": \"codex\", \"want_model\": \"gpt-6.2-sol\", \"wait_s\": 60, \"wait\": \"\"}") && back.has("\"wait_s\": 0, \"wait\": \"\"}"), &[&is, &st, &back]);
    let _ = std::fs::remove_file(want("w1"));

    // ---------- root's cell: one word written for root's own program, which moves it; what is so is root's word ----------
    let pick = conf.join("ctx/root-pick/t13");
    let now = fb.join("root-now.json");
    t.env("KIT_ROOT_NOW", &now.display().to_string());
    let none = t.kit(&["tab", "use", "root/t13", "codex"]);
    let st0 = t.kit(&["status", "--json"]);
    t.w(&now, "{\"llm\":\"claude\",\"model\":\"\",\"why\":\"\",\"until\":0,\"used\":\"\",\"at\":1}\n");
    let refused = ["KIT_TAB", "HC_PEER"].into_iter().all(|v| {
        t.env(v, "w1");
        let r = t.kit(&["tab", "use", "root/t13", "codex"]);
        t.unenv(v);
        r.rc != 0 && !pick.exists() && (v != "KIT_TAB" || r.has("從格子裡不行"))
    });
    let other = t.kit(&["tab", "use", "root/t1", "codex"]);
    let bad = t.kit(&["tab", "use", "root/t13", "codex", "--model", "gpt-9"]);
    let look = t.kit(&["tab", "use", "root/t13", "codex", "--check"]);
    t.check("swap: root's cell: only where root's program is, not from a cell or another machine, no other root cell or model; --check writes nothing",
        none.rc == 1 && !st0.has("root/t13") && refused && other.rc != 0 && bad.rc == 2 && look.rc == 0 && !pick.exists(), &[&none, &st0, &other, &bad, &look]);
    let a = t.kit(&["tab", "use", "root/t13", "codex", "--model", "gpt-6.2-sol"]);
    let (w, st) = (t.read(&pick), t.kit(&["status", "--json"]));
    t.check("swap: root's cell: the word written, and shown as picked, not as moved",
        a.rc == 0 && w == "gpt-6.2-sol\n" && st.has("\"root/t13\": {\"gpt\": false, \"model\": null, \"want\": \"codex\", \"want_model\": \"gpt-6.2-sol\", \"root\": true, \"why\": \"\", \"until\": 0, \"wait_s\": 0, \"wait\": \"\"}"), &[&a, &w, &st]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let m = std::fs::metadata(&pick).unwrap();
        let used = format!("gpt-6.2-sol {}.{:09}", m.mtime(), m.mtime_nsec());
        t.w(&now, format!("{{\"llm\":\"gpt\",\"model\":\"gpt-6.2-sol\",\"why\":\"小卡選的\",\"until\":99,\"used\":\"{used}\",\"at\":1}}\n"));
        let on = t.kit(&["status", "--json"]);
        t.w(&now, format!("{{\"llm\":\"claude\",\"model\":\"\",\"why\":\"滿 24 小時了\",\"until\":0,\"used\":\"{used}\",\"at\":1}}\n"));
        let over = t.kit(&["status", "--json"]);
        std::thread::sleep(std::time::Duration::from_millis(20));
        let again = t.kit(&["tab", "use", "root/t13", "codex"]);
        let st = t.kit(&["status", "--json"]);
        t.check("swap: root's cell: GPT in, shown till when; one that is over is not shown as picked, and the same one can be picked again; only its owner may read or write the word",
            m.mode() & 0o777 == 0o600 && on.has("\"root/t13\": {\"gpt\": true, \"model\": \"gpt-6.2-sol\", \"want\": \"codex\", \"want_model\": \"gpt-6.2-sol\", \"root\": true, \"why\": \"小卡選的\", \"until\": 99}")
                && over.has("\"want\": null, \"want_model\": \"\", \"root\": true, \"why\": \"滿 24 小時了\"") && again.rc == 0 && t.read(&pick) == "gpt-6.2-sol\n" && st.has("\"want\": \"codex\", \"want_model\": \"gpt-6.2-sol\", \"root\": true"),
            &[&format!("{:o}", m.mode()), &on, &over, &again, &st]);
    }
    let c = t.kit(&["tab", "use", "root/t13", "claude"]);
    t.check("swap: root's cell: Claude picked", c.rc == 0 && t.read(&pick) == "claude\n", &[&c]);
    // not moved yet: why it went to GPT is not why it is not back; what root wrote after this was picked is
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let at = std::fs::metadata(&pick).unwrap().mtime();
        let said = |llm: &str, why: &str, wrote: i64| {
            t.w(&now, format!("{{\"llm\":\"{llm}\",\"model\":\"gpt-6.2-sol\",\"why\":\"{why}\",\"until\":0,\"used\":\"\",\"at\":{wrote}}}\n"));
            t.kit(&["status", "--json"])
        };
        let (old, twice) = (said("gpt", "Claude 都滿，等 Claude 有額度", at - 9), said("gpt", "小卡選的", at + 1));
        let (new, back) = (said("gpt", "小卡選回 Claude，等 Claude 有額度", at + 1), said("claude", "小卡選回 Claude", at + 2));
        t.kit(&["tab", "use", "root/t13", "codex", "--model", "gpt-6.2-sol"]);
        let over = said("claude", "選了 gpt-6.2-sol，還沒換：剛換過，隔 60 秒才再換", at + 99);
        t.kit(&["tab", "use", "root/t13", "claude"]);
        t.check("swap: root's cell: picked and not so yet: for how long, and only what this one waits for; nothing of it once moved",
            [&old, &twice].iter().all(|o| o.has("\"until\": 0, \"wait_s\": 0, \"wait\": \"\"}")) && new.has("\"wait_s\": 0, \"wait\": \"等 Claude 有額度\"}")
                && over.has("\"wait\": \"剛換過，隔 60 秒才再換\"}") && back.has("\"why\": \"小卡選回 Claude\", \"until\": 0}"),
            &[&old, &twice, &new, &over, &back]);
    }
    t.unenv("KIT_ROOT_NOW");

    // opened again while Codex is the one in the tab: fenced again, the caller's words not taken
    let o = t.kit(&["tab", "use", "w1", "codex"]);
    // (a change of model, or the way back, that stopped half way: over by the patrol, and still GPT's)
    for step in ["re", "back", "undo"] {
        let mut f: Vec<String> = t.read(mark("w1")).trim_end_matches('\n').split('\t').map(String::from).collect();
        (f[0], f[4]) = (step.into(), "1".into());
        t.w(mark("w1"), f.join("\t") + "\n");
        patrol(t);
        t.check(&format!("swap: stopped at {step} with GPT still up: the patrol ends it, still marked GPT's"), t.read(mark("w1")).starts_with("in\tclaude\tcodex\t"), &[&t.read(mark("w1"))]);
    }
    let first = key(t, "w1", "pid");
    let _ = std::fs::remove_file(fb.join("cx-w1.args"));
    let mut c = t.cmd(t.kit_exe());
    let mut c = c.args(["open", "codex", "--tab", "w1", "--", "--sandbox", "danger-full-access"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let n = until(|| args(t, "cx-w1").contains("default_permissions=\"kitfence\"")) && !args(t, "cx-w1").contains("danger");
    let _ = (c.kill(), c.wait());
    let _ = Command::new("kill").args([first, key(t, "w1", "pid")]).stderr(Stdio::null()).status();
    t.check("swap: Codex opened again in the tab is fenced again, the words it was opened with left out", o.rc == 0 && n, &[&o, &args(t, "cx-w1")]);
}
