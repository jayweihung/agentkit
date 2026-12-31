//! (#601) kit claude-token: setup catches the token from claude setup-token in kit's own pty, says its sha256's first 8 hex
//! alone, keeps it 600 in a 700 secret/, sends it to the ssh alias on stdin (never argv, never the variable); kit open gives it
//! to Claude in its environment alone (not argv, not run/ or any file outside secret/); kit drops the variable for all it runs
//! (hc); the hook refuses env / printenv / a secret/ read; next moves to another slot and queues the tabs' restart (the token
//! not in relaunch.tsv); the patrol asks for a new one after 80 days; revoke takes the files away here and there; sync and push
//! never carry secret/. Fake claude, ssh and hc in sh: unix only.
use crate::ctx::Ctx;
use std::path::Path;

const TOK: &str = "sk-ant-oat01-testAAAAbbbbCCCCddddEEEEffffGGGGhhhhIIIIjjjjKKKKllllMMMMnnnnOOOOpppp_QQQQ-rrrr";
const TOK2: &str = "sk-ant-oat01-testSECONDxxxxyyyyzzzz0000111122223333444455556666777788889999aaaabbbb";

// setup-token: only in a terminal (kit's pty), a web address then the token among escapes; else (kit open) its words and
// the variable kept in $FB
const CLAUDE: &str = r##"#!/bin/sh
case "$1" in
    --version) echo "2.1.352 (Claude Code)"; exit 0;;
    auth) n=${CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR-}
        [ ! -e "${0%/*}/noanswer" ] || kill -9 $$
        if [ ! -e "${0%/*}/nopipe" ] && [ -n "$n" ] && [ -n "$(cat "/dev/fd/$n")" ]; then echo '{ "loggedIn": true, "authMethod": "oauth_token" }'; exit 0; fi
        echo '{ "loggedIn": false }'; exit 1;;
    setup-token)
        [ -t 0 ] && [ -t 1 ] || { echo "not a terminal"; exit 2; }
        printf 'Opening https://claude.ai/oauth/authorize?code=true&x=1\r\n'
        printf '\033[32m✓ Long-lived authentication token created successfully!\033[0m\r\n\r\nYour OAuth token (valid for 1 year):\r\n\r\n\033[1m%s\033[0m\r\n\r\nStore this token securely.\r\n' "$(cat "$FB/next-token")"
        exit 0;;
esac
case "$*" in *--settings*) printf '%s\n' "$@" > "$FB/args"; printf '%s' "${CLAUDE_CODE_OAUTH_TOKEN-unset}" > "$FB/env"
    n=${CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR-}; if [ -n "$n" ]; then { cat; printf '|'; cat; } < "/dev/fd/$n" > "$FB/fd"; else printf unset > "$FB/fd"; fi; exit 7;; esac
exit 0
"##;
const SSH: &str = r##"#!/bin/sh
printf '%s\n' "$*" >> "$FB/ssh.args"
printf '%s\n' "${CLAUDE_CODE_OAUTH_TOKEN-unset}" >> "$FB/ssh.env"
cat >> "$FB/ssh.in"
exit 0
"##;
// curl (kit claude-token check, the patrol's use): its words and stdin kept apart; the answer $FB/curl-<slot> (by the token on
// its stdin), none there: a failed request
const CURL: &str = r##"#!/bin/sh
printf '%s\n' "$*" >> "$FB/curl.args"
c=$(cat)
case "$c" in *testSECOND*) f="$FB/curl-2";; *) f="$FB/curl-1";; esac
[ -f "$f" ] || { echo "curl: (7) Failed to connect" >&2; exit 7; }
cat "$f"
"##;
// omp (given nothing, #1362): what it is run with, if ever
const OMP: &str = r##"#!/bin/sh
printf '%s\n' "$*" >> "$FB/omp.args"
cat > "$FB/omp.in"
exit 0
"##;
const HC: &str = r##"#!/bin/sh
printf '%s\n' "${CLAUDE_CODE_OAUTH_TOKEN-unset}" >> "$FB/hc.env"
case "$1" in ls) echo '{"terminals": []}';; read) [ -f "$FB/screen" ] && cat "$FB/screen";; get) [ ! -f "$FB/get-err" ] || { cat "$FB/get-err" >&2; exit 3; }; [ -f "$FB/get" ] && cat "$FB/get";; send|keys) printf '%s\n' "$*" >> "$FB/hc.send";; esac
exit 0
"##;

#[cfg(unix)]
fn mode(p: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map(|m| m.permissions().mode() & 0o777).unwrap_or(0)
}
#[cfg(not(unix))]
fn mode(_: &Path) -> u32 {
    0
}
#[cfg(unix)]
fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn chmod(_: &Path, _: u32) {}
fn exe(p: &Path) {
    chmod(p, 0o755)
}
/// the files under D (secret/ left out) whose bytes hold TOK
fn holding(d: &Path, tok: &str, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(d) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.file_name().is_some_and(|n| n == "secret") {
            continue;
        }
        if p.is_dir() && !p.is_symlink() {
            holding(&p, tok, out);
        } else if std::fs::read(&p).is_ok_and(|b| b.windows(tok.len()).any(|w| w == tok.as_bytes())) {
            out.push(p.display().to_string());
        }
    }
}
/// kit task sendcheck --hook's stdout for the Bash command CMD
fn hk(t: &Ctx, cmd: &str) -> String {
    let j = format!("{{\"tool_name\":\"Bash\",\"tool_input\":{{\"command\":\"{}\"}}}}", cmd.replace('\\', "\\\\").replace('"', "\\\""));
    let k = t.kit_rs().display().to_string();
    t.run("sh", &["-c", "printf '%s' \"$1\" | \"$0\" task sendcheck --hook 2>/dev/null", &k, &j]).text().to_string()
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("unix only (fake claude, ssh, hc in sh; Windows keeps no token)");
    }
    let team = t.team();
    t.kit(&["init", &team]);
    let d = t.dir();
    let (conf, fb) = (t.home().join(".config/agentkit"), d.join("ct-bin"));
    t.w(&conf.join("machine.yaml"), "name: hm\n");
    t.w(&conf.join("office.conf"), "machine=hm\n");
    for (n, s) in [("claude", CLAUDE), ("ssh", SSH), ("hc", HC), ("curl", CURL), ("omp", OMP)] {
        t.w(fb.join(n), s);
        exe(&fb.join(n));
    }
    t.w(fb.join("next-token"), TOK);
    t.env("FB", &fb);
    t.path_first(&[&fb]);
    // the caller's own token in kit's environment: never passed on to what kit runs
    t.env("CLAUDE_CODE_OAUTH_TOKEN", "sk-ant-oat01-FAKE-for-tests-not-a-login-FAKE-for-tests-not-a-login-00");
    for k in ["KIT_RS_AS_BASH", "HC_TERMINAL_ID", "KIT_TAB"] {
        t.unenv(k);
    }
    // (no kit claude-token keep left running in the background after these)
    t.env("KIT_RELAUNCH_WAIT", "1");
    let sha8 = |x: &str| kit_rs::sha::sha256(x.as_bytes())[..4].iter().map(|b| format!("{b:02x}")).collect::<String>();

    // ---------- setup: nothing kept or sent before jay signs key-claude-token-1 (t10v ⑦) ----------
    let o = t.kit_in("", &["claude-token", "setup"]);
    let f1 = conf.join("secret/claude-oauth-1");
    let q = conf.join("notes/pending/key-claude-token-1");
    let qt = t.read(&q);
    t.check(
        "claude-token setup, not signed: nothing kept or sent, setup-token not run; key-claude-token-1 asked to sign (a one-year token, slot 1, kept here and sent to home, Claude cells get it)",
        o.rc != 0 && o.has("等站長簽 key-claude-token-1") && !f1.exists() && !fb.join("ssh.args").exists() && !o.has("https://claude.ai/oauth")
            && qt.contains("\tsign") && qt.contains("第 1 份") && qt.contains("一年期") && qt.contains("送到 home") && qt.contains("Claude 格"),
        &[&o, &qt],
    );
    // a yes written into decisions.log by hand (its signature made up; root's pinned key, if any here, never signed it)
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    t.w(conf.join("decisions.log"), format!("{now}\tkey-claude-token-1\tq\t同意\thm\t\t\t-\tAAAA\tphone\t\n"));
    let o = t.kit_in("", &["claude-token", "setup", "--slot", "1"]);
    t.check(
        "claude-token setup: a 同意 in decisions.log no pinned key signed: still nothing kept or sent",
        o.rc != 0 && o.has("等站長簽 key-claude-token-1") && !f1.exists() && !fb.join("ssh.args").exists(),
        &[&o],
    );
    // (#492 action 140) run without a terminal inside Herdr (an agent's): a tab of its own opened, kit claude-token setup in it
    // (it waits for the signature there and goes on); one already waiting: no second
    t.w(fb.join("herdr-app"), "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FB/herdr-app.args\"\n");
    exe(&fb.join("herdr-app"));
    t.env("HC_TERMINAL_ID", "t9");
    let o = t.kit_in("", &["claude-token", "setup", "--slot", "1"]);
    let ha = t.read(fb.join("herdr-app.args"));
    t.w(conf.join("claude-token/waiting-1"), format!("{}\n", std::process::id()));
    let o2 = t.kit_in("", &["claude-token", "setup", "--slot", "1"]);
    let ha2 = t.read(fb.join("herdr-app.args"));
    t.unenv("HC_TERMINAL_ID");
    let _ = std::fs::remove_file(conf.join("claude-token/waiting-1"));
    let _ = std::fs::remove_file(fb.join("herdr-app"));
    t.check(
        "claude-token setup not signed, run without a terminal in Herdr: a Herdr tab opened running kit claude-token setup --slot 1 (it waits there); one waiting already: no second tab; nothing kept (#492 action 140)",
        o.rc != 0 && o.has("開了一個 Herdr 分頁「Claude 第 1 份登入」") && ha == "do tab.new --name Claude 第 1 份登入 --argv [\"kit\",\"claude-token\",\"setup\",\"--slot\",\"1\"]\n"
            && o2.rc != 0 && o2.has("已經有一個") && ha2 == ha && !f1.exists(),
        &[&o, &ha, &o2, &ha2],
    );
    let _ = std::fs::remove_file(&q);
    // (a signed setup: only root's pinned key's signature lets it, which no test makes; the pty's catch, the 600 file and the
    // remote words are the unit tests'. The files as it leaves them)
    std::fs::create_dir_all(conf.join("secret")).unwrap();
    chmod(&conf.join("secret"), 0o700);
    for (n, tk) in [(1, TOK), (2, TOK2)] {
        let f = conf.join(format!("secret/claude-oauth-{n}"));
        t.w(&f, format!("{tk}\n"));
        chmod(&f, 0o600);
        t.w(conf.join(format!("claude-token/made-{n}")), format!("{now}\n"));
    }
    t.w(conf.join("claude-token/current"), "1\n");
    let o = t.kit(&["claude-token", "setup", "--slot", "4"]);
    t.check("claude-token setup --slot 4: refused", o.rc != 0 && o.has("1、2、3"), &[&o]);

    // ---------- status ----------
    let o = t.kit(&["claude-token", "status"]);
    t.check(
        "claude-token status: each slot, its sha8 and days, the one in use, where it goes; no token",
        o.rc == 0 && o.has(&format!("第 1 份：有，sha256 前 8 碼 {}，存了 0 天", sha8(TOK))) && o.has("← 在用") && o.has("第 3 份：沒有") && o.has("送到：home") && !o.has("sk-ant"),
        &[&o],
    );
    // (#601 action 93) the modes, so no one measures them: 700 / 600 as they should be, a looser folder marked
    if cfg!(unix) {
        chmod(&conf.join("secret"), 0o700);
        let a = t.kit(&["claude-token", "status"]);
        chmod(&conf.join("secret"), 0o755);
        let b = t.kit(&["claude-token", "status"]);
        chmod(&conf.join("secret"), 0o700);
        t.check(
            "claude-token status: the folder's and each slot's mode; not 700 or 600: marked (#601-93)",
            a.has("權限：secret 目錄 700；第 1 份 600、第 2 份 600") && !a.has("✗") && b.has("權限：secret 目錄 755 ✗（應是 700、擁有者是這個帳號）；第 1 份 600"),
            &[&a, &b],
        );
    }

    // ---------- kit open: the token in Claude's environment alone ----------
    let o = t.kit(&["open", "claude", "--tab", "t1"]);
    let (ar, en) = (t.read(fb.join("args")), t.read(fb.join("env")));
    let tsv = t.read(conf.join("tabs/t1/tab.tsv"));
    t.check(
        "claude-token: kit open claude --tab: CLAUDE_CODE_OAUTH_TOKEN is slot 1's, not in its words; the tab noted oauth 1; the settings deny reading secret/",
        o.rc == 7 && en == TOK && !ar.contains("sk-ant") && tsv.contains("oauth\t1") && ar.contains("Read(~/.config/agentkit/secret/**)"),
        &[&o, &en, &ar, &tsv],
    );
    // (#1120) office.conf claude.prompts=refuse: a call that would ask is refused, beside the rule on kit's tokens; the agent told
    // what to do then. Not without the line, not in a mode the caller names, not in the hour after an answer (relaunch/.ask-TAB)
    let was = t.read(conf.join("office.conf"));
    let pr = conf.join("tabs/t1/run/prompt.md");
    const REF: &str = "\"permissions\":{\"denyInsteadOfPrompting\":true,\"deny\":[\"Read(~/";
    const OLD: &str = "\"permissions\":{\"deny\":[\"Read(~/";
    let told = |t: &Ctx| t.read(&pr).contains("kit tab relaunch t1 --now --ask <短名字>");
    let p0 = told(t);
    t.w(&conf.join("office.conf"), format!("{was}\nclaude.prompts=refuse\n"));
    t.kit(&["open", "claude", "--tab", "t1"]);
    let (a1, p1) = (t.read(fb.join("args")), told(t));
    t.kit(&["open", "claude", "--tab", "t1", "--", "--permission-mode", "plan"]);
    let (a2, p2) = (t.read(fb.join("args")), told(t));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    t.w(&conf.join("relaunch/.ask-t1"), format!("{}\t1\t0\t0\trm-x\t可以\n", now - 60));
    t.kit(&["open", "claude", "--tab", "t1"]);
    let (a3, p3) = (t.read(fb.join("args")), told(t));
    t.w(&conf.join("relaunch/.ask-t1"), format!("{}\t1\t0\t0\trm-x\t可以\n", now - 3700));
    t.kit(&["open", "claude", "--tab", "t1"]);
    let (a4, p4) = (t.read(fb.join("args")), told(t));
    let _ = std::fs::remove_file(conf.join("relaunch/.ask-t1"));
    t.w(&conf.join("office.conf"), was);
    t.check(
        "claude-token: office.conf claude.prompts=refuse: denyInsteadOfPrompting beside the rule on kit's tokens and the prompt says what to do; not without it, nor in a named mode, nor within the hour of jay's answer (#1120)",
        ar.contains(OLD) && !p0 && a1.contains(REF) && p1 && a2.contains(OLD) && !p2 && a3.contains(OLD) && !p3 && a4.contains(REF) && p4,
        &[&ar, &a1, &a2, &a3, &a4],
    );
    let mut hold = Vec::new();
    holding(&conf, TOK, &mut hold);
    holding(&conf, TOK2, &mut hold);
    holding(&t.home().join(".claude"), TOK, &mut hold);
    t.check("claude-token: no file outside secret/ (run/, tabs/, logs, relaunch.tsv, Claude's) holds a token", hold.is_empty(), &[&hold.join(" ")]);

    // ---------- the hook ----------
    for c in ["env", "printenv", "set", "export -p", "declare -x", "cat /proc/self/environ", "echo $CLAUDE_CODE_OAUTH_TOKEN", "cat ~/.config/agentkit/secret/claude-oauth-1"] {
        let h = hk(t, c);
        t.check(&format!("claude-token: the hook refuses {c}"), h.contains("\"deny\"") && h.contains("#601"), &[&h]);
    }
    let h = hk(t, "env FOO=1 ls");
    t.check("claude-token: the hook lets env VAR=x CMD through", !h.contains("#601"), &[&h]);

    // ---------- what kit runs (hc) never gets the variable ----------
    t.w(fb.join("hc.env"), "");
    t.kit_capped(240, &["office", "patrol"]);
    // (#1362) omp there, office.conf saying yes as kit 0.32.57 took it: given nothing, by the patrol or by hand
    let cf = conf.join("office.conf");
    t.w(&cf, format!("{}claude_token.omp=yes\n", t.read(&cf)));
    let o = t.kit(&["claude-token", "omp"]);
    t.kit_capped(240, &["office", "patrol"]);
    let he = t.read(fb.join("hc.env"));
    t.check("claude-token: hc run by kit (the patrol's) without CLAUDE_CODE_OAUTH_TOKEN", !he.is_empty() && he.lines().all(|l| l == "unset"), &[&he]);
    t.check("claude-token: omp is given no Claude login, whatever office.conf says", !fb.join("omp.args").exists() && o.rc != 0 && o.has("不交給 omp"), &[&o]);

    // ---------- next: another slot, the running tabs restarted (relaunch.tsv, no token) ----------
    let mut sl = std::process::Command::new("sleep").arg("120").spawn().unwrap();
    t.w(conf.join("tabs/t2/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/t2\noauth\t1\npid\t{}\n", sl.id()));
    let o = t.kit(&["claude-token", "next"]);
    let rl = t.read(conf.join("relaunch.tsv"));
    let cur = t.read(conf.join("claude-token/current"));
    t.check(
        "claude-token next: slot 2 in use, t2 (on slot 1) queued to restart, no token in relaunch.tsv",
        o.rc == 0 && o.has("第 2 份") && cur.trim() == "2" && rl.lines().any(|l| l.starts_with("t2\tclaude\t")) && !rl.contains("sk-ant"),
        &[&o, &rl, &cur],
    );
    let o = t.kit(&["claude-token", "use", "3"]);
    t.check("claude-token use 3 (none here): refused, the one in use kept", o.rc != 0 && o.has("沒有第 3 份") && t.read(conf.join("claude-token/current")).trim() == "2", &[&o]);
    let o = t.kit(&["claude-token", "use", "2"]);
    t.check("claude-token use 2: slot 2 in use, said", o.rc == 0 && o.has("用第 2 份") && t.read(conf.join("claude-token/current")).trim() == "2", &[&o]);

    // ---------- kit tab claude: a tab's own account and model ----------
    let o = t.kit(&["tab", "claude", "t1", "--model", "sonnet", "--account", "1"]);
    t.kit(&["open", "claude", "--tab", "t1"]);
    let (ar, en) = (t.read(fb.join("args")), t.read(fb.join("env")));
    t.check(
        "kit tab claude --model sonnet --account 1: kit open gives Claude --model sonnet and slot 1's token though slot 2 is in use",
        o.rc == 0 && o.has("模型 sonnet") && ar.contains("--model\nsonnet\n") && en == TOK,
        &[&o, &ar, &en],
    );
    // (#1362) a tab on office.conf's claude_token.pipe: the login comes through a pipe, read once, and is in no environment
    #[cfg(unix)]
    {
        let cf = conf.join("office.conf");
        let was = t.read(&cf);
        t.w(&cf, format!("{was}\nclaude_token.pipe=t9, t1\n"));
        t.kit(&["open", "claude", "--tab", "t1"]);
        let (en, fd) = (t.read(fb.join("env")), t.read(fb.join("fd")));
        let noted = t.read(conf.join("tabs/t1/tab.tsv")).contains("oauth_pipe\t1");
        t.w(&cf, format!("{was}\nclaude_token.pipe=t9\n"));
        t.kit(&["open", "claude", "--tab", "t1"]);
        let (e2, f2) = (t.read(fb.join("env")), t.read(fb.join("fd")));
        t.check(
            "claude_token.pipe: the tab's login through a pipe, empty once read, none in its environment, noted; a tab not listed: as before",
            en == "unset" && fd == format!("{TOK}|") && noted && e2 == TOK && f2 == "unset" && !t.read(conf.join("tabs/t1/tab.tsv")).contains("oauth_pipe\t1"),
            &[&en, &fd, &e2, &f2],
        );
        // a version that reads none: asked once, the variable as before
        let kept = conf.join("claude-token/pipe-ok");
        let yes = t.read(&kept);
        t.w(fb.join("nopipe"), "");
        let _ = std::fs::remove_file(&kept);
        t.w(&cf, format!("{was}\nclaude_token.pipe=t1\n"));
        t.kit(&["open", "claude", "--tab", "t1"]);
        let (e3, f3, k3) = (t.read(fb.join("env")), t.read(fb.join("fd")), t.read(&kept));
        let old = t.kit(&["claude-token", "status"]);
        let _ = std::fs::remove_file(fb.join("nopipe"));
        t.kit(&["open", "claude", "--tab", "t1"]);
        let e4 = t.read(fb.join("env"));
        t.check(
            "claude_token.pipe: a Claude that does not read one gets the variable as before; asked once a version",
            yes.ends_with("\t1\n") && e3 == TOK && f3 == "unset" && k3.ends_with("\t0\n") && e4 == TOK && old.rc == 0,
            &[&yes, &e3, &f3, &k3, &e4, &old],
        );
        let _ = std::fs::remove_file(&kept);
        // no answer: the variable as before, asked again the next time, said on the card once
        let card = t.kit(&["task", "new", "pipe card"]);
        let says = |t: &Ctx| t.kit(&["task", "show", "1"]).text().matches("問不出這一版").count();
        t.w(fb.join("noanswer"), "");
        t.w(&cf, format!("{was}\nclaude_token.pipe=t1\nclaude_token.card=1\n"));
        t.kit(&["open", "claude", "--tab", "t1"]);
        let e5 = t.read(fb.join("env"));
        for _ in 0..100 {
            if says(t) > 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        t.kit(&["open", "claude", "--tab", "t1"]);
        std::thread::sleep(std::time::Duration::from_secs(1));
        let there = |t: &Ctx| std::fs::read_dir(conf.join("claude-token/env-login")).into_iter().flatten().flatten().map(|e| t.read(e.path())).collect::<Vec<_>>();
        let (n, noted) = (says(t), there(t));
        let _ = std::fs::remove_file(fb.join("noanswer"));
        t.kit(&["open", "claude", "--tab", "t1"]);
        let e6 = t.read(fb.join("env"));
        t.check(
            "claude_token.pipe: no answer: the variable as before, noted, said on the card once; the next time asked again",
            e5 == TOK && n == 1 && noted.contains(&"t1".to_string()) && e6 == "unset" && !conf.join(format!("claude-token/ask-{}", std::process::id())).exists(),
            &[&card, &e5, &n.to_string(), &noted.join(" "), &e6],
        );
        // the cell's kit runs itself again when its Claude ends, the same pid: opened by a pipe, it is no more on the old way
        let d = conf.join("claude-token/env-login");
        let _ = std::fs::create_dir_all(&d);
        let one = format!("printf t1 > '{0}'/$$ && exec '{1}' open claude --tab t1", d.display(), t.kit_exe().display());
        let mut c = t.cmd(Path::new("/bin/sh")).args(["-c", &one]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        let pid = c.id();
        let _ = c.wait();
        t.check("claude_token.pipe: opened again by the same process, its note of the old way is gone", t.read(fb.join("env")) == "unset" && !d.join(pid.to_string()).exists(), &[&t.read(fb.join("env"))]);
        let _ = std::fs::remove_file(&kept);
        // what a program in the cell can reach: said yes or no, never the login itself
        // (the caller's own token is in the environment up to here, see above)
        let had = t.kit(&["claude-token", "here"]);
        t.unenv("CLAUDE_CODE_OAUTH_TOKEN");
        let clean = t.kit(&["claude-token", "here"]);
        let f = t.home().join(".claude/left.txt");
        t.w(&f, format!("x{TOK}y"));
        let left = t.kit(&["claude-token", "here", "--files"]);
        let _ = std::fs::remove_file(&f);
        t.env("CLAUDE_CODE_OAUTH_TOKEN", "sk-ant-oat01-FAKE-for-tests-not-a-login-FAKE-for-tests-not-a-login-00");
        t.check(
            "claude-token here: whether the login is in reach, not what it is",
            clean.rc == 0 && clean.has("環境裡：沒有") && had.rc == 1 && had.has("環境裡：有") && left.rc == 1 && left.has("left.txt") && ![&clean, &had, &left].iter().any(|o| o.has(TOK)),
            &[&clean, &had, &left],
        );
        t.w(&cf, was);
    }
    let o = t.kit(&["tab", "claude", "t1", "--account", "3"]);
    t.check("kit tab claude --account 3 (no slot 3 here): refused, nothing changed", o.rc != 0 && o.has("沒有第 3 份") && t.read(conf.join("tabs/t1/tab.tsv")).contains("claude.account\t1"), &[&o]);
    let o = t.kit(&["tab", "claude", "t1", "--model", "gpt"]);
    t.check("kit tab claude --model gpt: refused", o.rc != 0 && o.has("opus|sonnet|haiku|default"), &[&o]);
    // (#1430) every model a card may set, a tab may have
    let o = t.kit(&["tab", "claude", "t1", "--model", "haiku"]);
    t.kit(&["open", "claude", "--tab", "t1"]);
    let ar = t.read(fb.join("args"));
    t.check("kit tab claude --model haiku: kit open gives Claude --model haiku", o.rc == 0 && o.has("模型 haiku") && ar.contains("--model\nhaiku\n"), &[&o, &ar]);
    t.kit(&["tab", "claude", "t1", "--model", "sonnet"]);
    let o = t.kit(&["tab", "claude", "t1"]);
    t.check("kit tab claude t1: says its account and model", o.rc == 0 && o.has("t1：帳號 第 1 份、模型 sonnet"), &[&o]);
    let o = t.kit(&["tab", "claude", "t2", "--model", "opus"]);
    let rl = t.read(conf.join("relaunch.tsv"));
    t.check("kit tab claude t2 --model opus (running): queued to restart, why said", o.rc == 0 && o.has("排了重開") && rl.contains("帳號／模型換成 auto、opus"), &[&o, &rl]);
    let o = t.kit_out(&["status", "--json"]);
    let sj = o.text();
    t.check(
        "kit status --json: claude_accounts (slot, has, days, name, use), claude_tabs (account, model); no token, no sha",
        sj.contains("\"claude_accounts\": [{\"slot\": 1, \"has\": true, \"days\": 0, \"name\": null, \"five_h\": null, \"seven_d\": null, \"limited\": false, \"seen\": ")
            && sj.contains("{\"slot\": 3, \"has\": false, \"days\": null, \"name\": null, \"five_h\": null, \"seven_d\": null, \"limited\": false, \"seen\": null}]")
            && sj.contains("\"claude_current\": 2")
            && sj.contains("\"t1\": {\"account\": \"1\", \"model\": \"sonnet\"}")
            && sj.contains("\"t2\": {\"account\": \"auto\", \"model\": \"opus\", \"on\": {\"model\": null, \"account\": \"1\"}}")
            && !sj.contains("sk-ant") && !sj.contains(&sha8(TOK)) && !sj.contains(&sha8(TOK2)),
        &[&o],
    );
    // (#927) a card's setting on it now goes before its own; its own is kept
    let tf1 = conf.join("tabs/t1/tab.tsv");
    let keep = t.read(&tf1);
    t.w(&tf1, format!("{keep}claude.task\thaiku 2\n"));
    t.kit(&["open", "claude", "--tab", "t1"]);
    let (ar, en, own) = (t.read(fb.join("args")), t.read(fb.join("env")), t.kit(&["tab", "claude", "t1"]));
    t.w(&tf1, t.read(&tf1).lines().filter(|l| !l.starts_with("claude.task\t")).map(|l| format!("{l}\n")).collect::<String>());
    t.check(
        "kit open with a card's setting (tab.tsv claude.task): its model and slot, the tab's own kept (#927)",
        ar.contains("--model\nhaiku\n") && !ar.contains("sonnet") && en == TOK2 && own.has("t1：帳號 第 1 份、模型 sonnet"),
        &[&ar, &own],
    );
    t.kit(&["tab", "claude", "t1", "--model", "default", "--account", "auto"]);
    let _ = sl.kill();
    let _ = sl.wait();

    // ---------- 80 days: the patrol asks once ----------
    let old = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - 85 * 86400;
    t.w(conf.join("claude-token/made-2"), format!("{old}\n"));
    t.kit_capped(240, &["office", "patrol"]);
    let q = conf.join("notes/pending/claude-token-2");
    t.check("claude-token: a token kept 85 days: the patrol asks for a new one (a plain question)", q.is_file() && t.read(&q).contains("第 2 份"), &[&t.read(&q)]);

    // ---------- resume across logins (#601 review): Claude uses the token's account, not .claude.json's ----------
    t.w(t.home().join(".claude.json"), "{\"oauthAccount\":{\"accountUuid\":\"acct-login\"}}\n");
    let pj = t.home().join(".claude/projects/-ct");
    let conv = |t: &Ctx, u: &str, a: &str| t.w(pj.join(format!("{u}.jsonl")), format!("{{\"type\":\"session-owner\",\"accountUuid\":\"{a}\",\"sessionId\":\"{u}\"}}\n"));
    let (u1, u2, u3) = ("1a0f3c1a-77b2-4d0e-9a5b-0c1d2e3f4a51", "1a0f3c1a-77b2-4d0e-9a5b-0c1d2e3f4a52", "1a0f3c1a-77b2-4d0e-9a5b-0c1d2e3f4a53");
    conv(t, u1, "acct-login"); // opened on the /login (no record), .claude.json's account
    conv(t, u2, "acct-two"); // opened on slot 2 (recorded), not .claude.json's account
    t.w(conf.join("claude-token/sessions"), format!("{u2}\t2@{}\n", t.read(conf.join("claude-token/made-2")).trim()));
    let o1 = t.kit(&["open", "claude", "--tab", "t1", "--", "--resume", u1]);
    let a1 = t.read(fb.join("args"));
    let o2 = t.kit(&["open", "claude", "--tab", "t1", "--", "--resume", u2]);
    let a2 = t.read(fb.join("args"));
    t.check(
        "claude-token: --resume of a conversation opened on another login (the /login; slot 2 now): --fork-session, the old file said; the same slot: resumed though .claude.json says another account",
        o1.rc == 7 && a1.contains(&format!("--resume\n{u1}\n")) && a1.contains("--fork-session\n") && o1.has("另一份 Claude 登入") && o1.has(&format!("-ct/{u1}.jsonl"))
            && o2.rc == 7 && a2.contains(&format!("--resume\n{u2}\n")) && !a2.contains("--fork-session"),
        &[&o1, &a1, &o2, &a2],
    );
    conv(t, u3, "acct-two"); // opened on the /login as acct-two: slot 2's account, learned from u2
    let o3 = t.kit(&["open", "claude", "--tab", "t1", "--", "--resume", u3]);
    let a3 = t.read(fb.join("args"));
    t.check("claude-token: another login whose account is known the same (slot 2's from a conversation it opened): resumed", o3.rc == 7 && a3.contains(&format!("--resume\n{u3}\n")), &[&o3, &a3]);
    // (#809) a fork not spoken to yet (saved nowhere): the conversation it came from (tab.tsv's parent); its own file there: it
    let u4 = "1a0f3c1a-77b2-4d0e-9a5b-0c1d2e3f4a54";
    let tf = conf.join("tabs/t1/tab.tsv");
    let keep = t.read(&tf);
    let noted = |t: &Ctx| t.w(&tf, format!("{}session\t{u4}\nparent\t{u2}\n", keep.lines().filter(|l| !l.starts_with("session\t")).map(|l| format!("{l}\n")).collect::<String>()));
    noted(t);
    let o4 = t.kit(&["open", "claude", "--tab", "t1", "--", "--resume", u4]);
    let a4 = t.read(fb.join("args"));
    noted(t);
    conv(t, u4, "acct-two");
    let o5 = t.kit(&["open", "claude", "--tab", "t1", "--", "--resume", u4]);
    let a5 = t.read(fb.join("args"));
    t.w(&tf, &keep);
    t.check(
        "claude-token: --resume of a fork not spoken to (saved nowhere): the conversation it came from, not a blank one; once saved: itself (#809)",
        o4.rc == 7 && a4.contains(&format!("--resume\n{u2}\n")) && !a4.contains(u4) && !o4.has("沒有存下來") && o5.rc == 7 && a5.contains(&format!("--resume\n{u4}\n")),
        &[&o4, &a4, &o5, &a5],
    );
    // ---------- (#878) a new Claude model: resumed as the conversation's family, the tabs behind queued once ----------
    let u6 = "1a0f3c1a-77b2-4d0e-9a5b-0c1d2e3f4a56";
    t.w(pj.join(format!("{u6}.jsonl")), "{\"type\":\"assistant\",\"message\":{\"model\":\"claude-sonnet-5-5\"}}\n");
    let o6 = t.kit(&["open", "claude", "--tab", "t1", "--", "--resume", u6]);
    let a6 = t.read(fb.join("args"));
    let o7 = t.kit(&["open", "claude", "--tab", "t1", "--", "--resume", u6, "--model", "claude-opus-5-5"]);
    let a7 = t.read(fb.join("args"));
    t.check(
        "claude model: a conversation that was on Sonnet 5.5 resumed with --model sonnet (its newest); one named by the caller kept",
        o6.rc == 7 && a6.contains("--model\nsonnet\n") && o7.rc == 7 && a7.contains("--model\nclaude-opus-5-5\n") && !a7.contains("--model\nsonnet\n"),
        &[&o6, &a6, &o7, &a7],
    );
    let mut ps: Vec<_> = (0..3).map(|_| std::process::Command::new("sleep").arg("120").spawn().unwrap()).collect();
    for (c, (n, m)) in ps.iter().zip([("m1", "claude-opus-5-5"), ("m2", "claude-opus-5-6"), ("m3", "claude-sonnet-5-5")]) {
        t.w(conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\npid\t{}\n", c.id()));
        t.w(conf.join(format!("ctx/claude-{}.json", c.id())), format!("{{\"pid\": {}, \"session\": \"s\", \"model\": \"{m}\"}}\n", c.id()));
    }
    let rf = conf.join("relaunch.tsv");
    let _ = std::fs::remove_file(&rf);
    t.kit_capped(240, &["office", "patrol"]);
    let q1 = t.read(&rf);
    let l = t.kit(&["tab", "claude"]);
    // its model changed by hand while queued: nothing to restart for any more
    let mj = conf.join(format!("ctx/claude-{}.json", ps[0].id()));
    let was = t.read(&mj);
    let j1 = t.kit_out(&["status", "--json"]).text().to_string();
    t.w(&mj, was.replace("opus-5-5", "opus-5-6"));
    let j2 = t.kit_out(&["status", "--json"]).text().to_string();
    t.w(&mj, was);
    t.check("kit status: a tab queued for a newer model that runs on it already is not listed to restart", j1.contains("換成 claude-opus-5-6") && !j2.contains("換成 claude-opus-5-6"), &[&j1, &j2]);
    let _ = std::fs::remove_file(&rf);
    t.kit_capped(240, &["office", "patrol"]);
    let q2 = t.read(&rf);
    t.check(
        "claude model: m2 on Opus 5.6: m1 (Opus 5.5) queued to restart, not m3 (Sonnet); not queued a second time",
        q1.contains("m1\tclaude\t換成 claude-opus-5-6\t") && !q1.contains("m2\t") && !q1.contains("m3\t") && !q2.contains("m1\t"),
        &[&q1, &q2],
    );
    t.check(
        "kit tab claude: every running tab's model, the one behind said with why",
        l.rc == 0 && l.has("m1：claude-opus-5-5，還沒換到 claude-opus-5-6（排著重開") && l.has("m2：claude-opus-5-6\n") && l.has("m3：claude-sonnet-5-5"),
        &[&l],
    );
    // (#1430) opened at its limit: only Claude Code's own lines in the conversation, no model said. The one the patrol noted
    // for the tab, not the machine's default; a tab nothing is known of: no --model, as before
    let u7 = "1a0f3c1a-77b2-4d0e-9a5b-0c1d2e3f4a57";
    t.w(pj.join(format!("{u7}.jsonl")), "{\"type\":\"assistant\",\"message\":{\"model\":\"<synthetic>\"}}\n");
    let fam = [t.read(conf.join("tabs/m1/tab.tsv")), t.read(conf.join("tabs/m3/tab.tsv"))];
    let keep = t.read(&tf);
    let o8 = t.kit(&["open", "claude", "--tab", "t1", "--", "--resume", u7]);
    let a8 = t.read(fb.join("args"));
    t.w(&tf, format!("{keep}claude.fam\tsonnet\n"));
    let o9 = t.kit(&["open", "claude", "--tab", "t1", "--", "--resume", u7]);
    let a9 = t.read(fb.join("args"));
    t.w(&tf, &keep);
    t.check(
        "claude model: a conversation with no answer in it resumed on the family its tab last ran on (noted by the patrol), not the machine's default (#1430)",
        fam[0].contains("claude.fam\topus\n") && fam[1].contains("claude.fam\tsonnet\n") && o8.rc == 7 && !a8.contains("--model\n") && o9.rc == 7 && a9.contains("--model\nsonnet\n"),
        &[&fam[0], &fam[1], &o8, &a8, &o9, &a9],
    );
    for c in ps.iter_mut() {
        let _ = c.kill();
        let _ = c.wait();
    }
    for n in ["m1", "m2", "m3"] {
        let _ = std::fs::remove_dir_all(conf.join(format!("tabs/{n}")));
    }
    let _ = std::fs::remove_file(&rf);
    let _ = std::fs::remove_dir_all(t.home().join(".claude/projects"));
    // a tab's own account that cannot be read: said
    let tf = conf.join("tabs/t1/tab.tsv");
    let keep = t.read(&tf);
    t.w(&tf, format!("{}claude.account\t3\n", keep.lines().filter(|l| !l.starts_with("claude.account\t")).map(|l| format!("{l}\n")).collect::<String>()));
    let o = t.kit(&["open", "claude", "--tab", "t1"]);
    t.check("claude-token: the tab's own account (3) has no file: said, the one in use given", o.rc == 7 && o.has("第 3 份") && o.has("讀不到") && t.read(fb.join("env")) == TOK2, &[&o]);
    t.w(&tf, keep);

    // ---------- each slot's use (curl, the token on its stdin): check says the accounts; the patrol leaves a slot at 100% ----------
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let ans = |org: &str, st: &str, pct: &str, r: u64| format!("HTTP/2 200\r\nanthropic-organization-id: {org}-0000\r\nanthropic-ratelimit-unified-status: {st}\r\nanthropic-ratelimit-unified-reset: {r}\r\nanthropic-ratelimit-unified-7d-utilization: {pct}\r\nanthropic-ratelimit-unified-7d-reset: {r}\r\n\r\n{{}}");
    t.w(fb.join("curl-1"), ans("aaaa1111", "allowed", "0.1", now + 3 * 86400));
    t.w(fb.join("curl-2"), ans("bbbb2222", "rejected", "1.0", now + 86400));
    t.w(fb.join("curl.args"), "");
    let o = t.kit(&["claude-token", "name", "1", "one@example.com"]);
    t.check("claude-token name 1: kept", o.rc == 0 && o.has("第 1 份叫「one@example.com」"), &[&o]);
    let o = t.kit(&["claude-token", "check"]);
    let ca = t.read(fb.join("curl.args"));
    t.check(
        "claude-token check: each slot's account (org) and 7-day use, its name; two accounts said; the token never in curl's argv",
        o.rc == 0 && o.has("第 1 份（one@example.com，") && o.has("org aaaa1111") && o.has("7 天 10%") && o.has("org bbbb2222") && o.has("已滿") && o.has("2 個不同的帳號")
            && !ca.is_empty() && !ca.contains("sk-ant") && !o.has("sk-ant"),
        &[&o, &ca],
    );
    t.w(fb.join("curl-1"), ans("aaaa1111", "allowed", "0.1", now + 3 * 86400));
    t.w(fb.join("curl-2"), ans("aaaa1111", "allowed", "0.1", now + 86400));
    let o = t.kit(&["claude-token", "check"]);
    t.check("claude-token check: two slots on one account: said, exit 1", o.rc == 1 && o.has("同一個帳號：第 1 份和第 2 份"), &[&o]);
    t.w(fb.join("curl-2"), ans("bbbb2222", "rejected", "1.0", now + 86400));
    t.kit(&["claude-token", "check"]);
    t.w(conf.join("claude-token/current"), "2\n");
    let o = t.kit_capped(240, &["office", "patrol"]);
    t.check("claude-token: the patrol leaves slot 2 at 100% for slot 1", t.read(conf.join("claude-token/current")).trim() == "1", &[&o]);
    // (#927) a machine whose cards are elsewhere (its timer's --here): it asks each slot's use itself
    t.w(conf.join("claude-token/current"), "2\n");
    t.w(conf.join("claude-token/usage-2"), format!("1\tallowed\t-\t-\t-\t10.0\t{}\n", now + 86400));
    let o = t.kit_capped(240, &["office", "patrol", "--here"]);
    t.check("claude-token: office patrol --here asks the slots' use too, and leaves the full one", t.read(conf.join("claude-token/current")).trim() == "1", &[&o]);
    let sj = t.kit_out(&["status", "--json"]).text().to_string();
    t.check("kit status --json: a slot's name, 7-day use and reset, limited", sj.contains(&format!("\"slot\": 2, \"has\": true, \"days\": 0, \"name\": null, \"five_h\": null, \"seven_d\": {{\"pct\": 100, \"resets\": {}}}, \"limited\": true", now + 86400)) && sj.contains("\"name\": \"one@example.com\""), &[&sj]);
    // (slot 1's 7-day window resets after slot 2's: once slot 2 has room again, the patrol goes back to use it up first)
    t.w(fb.join("curl-2"), ans("bbbb2222", "allowed", "0.5", now + 86400));
    t.kit(&["claude-token", "check"]);
    let o = t.kit_capped(240, &["office", "patrol"]);
    t.check("claude-token: the patrol moves to the slot whose 7-day window resets first (slot 2)", t.read(conf.join("claude-token/current")).trim() == "2", &[&o]);
    t.kit(&["claude-token", "use", "1"]);
    let o = t.kit_capped(240, &["office", "patrol"]);
    t.check("claude-token use 1: the patrol keeps it though slot 2 resets first (only a full slot is left)", t.read(conf.join("claude-token/current")).trim() == "1", &[&o]);
    // (#601 action 51) a tab with its own slot (2) at its limit: queued onto the one in use, kit open gives slot 1's and says
    // why; slot 2 with room again: queued back, kit open gives slot 2's
    let mut sl = std::process::Command::new("sleep").arg("120").spawn().unwrap();
    t.w(conf.join("tabs/t3/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/t3\noauth\t2\nclaude.account\t2\npid\t{}\n", sl.id()));
    t.w(fb.join("curl-2"), ans("bbbb2222", "rejected", "1.0", now + 86400));
    t.kit(&["claude-token", "check"]);
    t.w(conf.join("relaunch.tsv"), "");
    let p1 = t.kit_capped(240, &["office", "patrol"]);
    let r1 = t.read(conf.join("relaunch.tsv"));
    let o1 = t.kit(&["open", "claude", "--tab", "t3"]);
    let e1 = t.read(fb.join("env"));
    // (#927) its own slot (3) and the one it went to instead (2) both at their limit: onto the one in use too
    t.w(conf.join("tabs/t3/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/t3\noauth\t2\nclaude.account\t3\npid\t{}\n", sl.id()));
    t.w(conf.join("secret/claude-oauth-3"), TOK2);
    t.w(conf.join("claude-token/usage-3"), format!("{now}\trejected\t{r}\t-\t-\t100.0\t{r}\n", r = now + 86400));
    t.w(conf.join("relaunch.tsv"), "");
    let p3 = t.kit_capped(240, &["office", "patrol", "--here"]);
    let r3 = t.read(conf.join("relaunch.tsv"));
    t.check("claude-token: a tab whose own slot and the one it went to are both full: queued onto the one in use (1)", r3.contains("t3\t") && r3.contains("第 1 份"), &[&p3, &r3]);
    for f in ["secret/claude-oauth-3", "claude-token/usage-3"] {
        let _ = std::fs::remove_file(conf.join(f));
    }
    // (relaunched on slot 1 and running: kit open's own claude here exits at once)
    t.w(conf.join("tabs/t3/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/t3\noauth\t1\nclaude.account\t2\npid\t{}\n", sl.id()));
    t.w(fb.join("curl-2"), ans("bbbb2222", "allowed", "0.5", now + 86400));
    t.kit(&["claude-token", "check"]);
    t.w(conf.join("relaunch.tsv"), "");
    let p2 = t.kit_capped(240, &["office", "patrol"]);
    let r2 = t.read(conf.join("relaunch.tsv"));
    let o2 = t.kit(&["open", "claude", "--tab", "t3"]);
    let e2 = t.read(fb.join("env"));
    let _ = sl.kill();
    let _ = sl.wait();
    t.check(
        "claude-token: a tab's own slot at its limit: queued onto the one in use (1), kit open gives slot 1's and says so; its slot with room again: queued back, slot 2's given",
        r1.lines().any(|l| l.starts_with("t3\tclaude\t") && l.contains("用量滿了")) && o1.has("那份用量滿了") && e1 == TOK
            && r2.lines().any(|l| l.starts_with("t3\tclaude\t") && l.contains("換回")) && !o2.has("那份用量滿了") && e2 == TOK2
            && t.read(conf.join("claude-token/current")).trim() == "1",
        &[&p1, &r1, &o1, &p2, &r2, &o2],
    );
    let _ = std::fs::remove_dir_all(conf.join("tabs/t3"));
    // (#601) the StopFailure hook's kit claude-token hit TAB: a screen at the usage limit switches and queues the restart at
    // once (not at the next patrol); a screen at another error: nothing
    let mut sl = std::process::Command::new("sleep").arg("120").spawn().unwrap();
    t.w(conf.join("tabs/t4/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/t4\noauth\t1\npid\t{}\n", sl.id()));
    t.w(conf.join("relaunch.tsv"), "");
    t.w(fb.join("screen"), "⏺ 好了\n  ⎿  API Error: 500 Internal server error\n────\n❯ \n");
    let h1 = t.kit(&["claude-token", "hit", "t5"]);
    let c1 = t.read(conf.join("claude-token/current"));
    t.w(fb.join("screen"), "⏺ 好了\n  ⎿  You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)\n     /usage-credits to finish what you’re working on.\n────\n❯ \n");
    // (#809 12/20: an old limit line on the screen of a cell restarted onto a slot 8% used marked that slot full for 5 hours)
    // Anthropic says slot 1 has room: not marked, not left; then at its limit there: left
    let h3 = t.kit(&["claude-token", "hit", "t4"]);
    let (c3, f1b, cut) = (t.read(conf.join("claude-token/current")), conf.join("claude-token/full-1").exists(), conf.join("relaunch/.cut-t4").exists());
    let st3 = t.kit(&["claude-token", "status"]);
    // (told to go on there and stopped again: a limit Anthropic's answer does not say; taken at its word)
    let _ = std::fs::remove_file(conf.join("claude-token/hit-t4"));
    t.w(conf.join("relaunch/.cut-t4"), "1\t100\t200\t1\n");
    let h4 = t.kit(&["claude-token", "hit", "t4"]);
    let (c4, f4) = (t.read(conf.join("claude-token/current")), conf.join("claude-token/full-1").exists());
    t.check(
        "claude-token hit: a limit line on a slot Anthropic says has room: an old one, the slot not marked nor left, the cell kept to be told to go on; stopped there again after that: marked and left (#809)",
        h3.rc == 0 && c3.trim() == "1" && !f1b && cut && !st3.lines().any(|l| l.starts_with("第 1 份") && l.contains("已滿")) && h4.rc == 0 && c4.trim() == "2" && f4,
        &[&h3, &c3, &st3, &h4, &c4],
    );
    for x in ["claude-token/full-1", "claude-token/hit-t4", "relaunch/.cut-t4"] {
        let _ = std::fs::remove_file(conf.join(x));
    }
    t.w(conf.join("claude-token/current"), "1\n");
    t.w(conf.join("relaunch.tsv"), "");
    t.w(fb.join("curl-1"), ans("aaaa1111", "rejected", "1.0", now + 86400));
    let h2 = t.kit(&["claude-token", "hit", "t4"]);
    let (c2, r2, lg) = (t.read(conf.join("claude-token/current")), t.read(conf.join("relaunch.tsv")), t.read(conf.join("claude-token/hit.log")));
    let _ = sl.kill();
    let _ = sl.wait();
    t.check(
        "claude-token hit TAB: another error on its screen: nothing; at the usage limit: slot 1 left for 2 at once, the tab queued to restart, hit.log says so",
        h1.rc == 0 && c1.trim() == "1" && h2.rc == 0 && c2.trim() == "2" && r2.lines().any(|l| l.starts_with("t4\tclaude\t")) && lg.contains("\tt4\t") && lg.contains("換到第 2 份"),
        &[&h1, &h2, &r2, &lg],
    );
    let _ = std::fs::remove_dir_all(conf.join("tabs/t4"));
    let _ = std::fs::remove_file(fb.join("screen"));
    // (#809, 12/20) slot 1 left at its limit with Anthropic's 99% of the week: 6 hours on (the mark's 5 past) a patrol with slot 2
    // full does not go back to it; with no such stop in this week's window it does
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    t.w(fb.join("curl-1"), ans("aaaa1111", "allowed", "0.99", now + 86400));
    t.w(fb.join("curl-2"), ans("bbbb2222", "rejected", "1.0", now + 86400));
    t.kit(&["claude-token", "check"]);
    t.w(conf.join("claude-token/current"), "2\n");
    t.w(conf.join("claude-token/full-1"), format!("{}\n", now - 6 * 3600));
    t.kit_capped(240, &["office", "patrol"]);
    let c1 = t.read(conf.join("claude-token/current"));
    t.w(conf.join("claude-token/full-1"), format!("{}\n", now - 8 * 86400));
    t.kit_capped(240, &["office", "patrol"]);
    let c2 = t.read(conf.join("claude-token/current"));
    t.check("claude-token: a slot Claude stopped at with 99% of its week: not gone back to until that week resets (#809)", c1.trim() == "2" && c2.trim() == "1", &[&c1, &c2]);
    // (#809) none left behind: a tab on slot 2 (full, not the one in use) queued though its slot is not its own choice; one with
    // its own slot 2 stopped there (its limit line scrolled off, hc's words say it): slot 2 marked, it queued onto slot 1; who is
    // not at work yet and why in status and status --json
    let _ = std::fs::remove_file(conf.join("claude-token/full-1"));
    t.w(fb.join("curl-1"), ans("aaaa1111", "allowed", "0.1", now + 86400));
    t.kit(&["claude-token", "check"]);
    let mut kids: Vec<_> = (0..2).map(|_| std::process::Command::new("sleep").arg("120").spawn().unwrap()).collect();
    t.w(conf.join("tabs/t5/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/t5\noauth\t2\npid\t{}\n", kids[0].id()));
    t.w(conf.join("relaunch.tsv"), format!("t5\tclaude\trule x\t{}\n", kids[0].id()));
    t.kit_capped(240, &["office", "patrol"]);
    let r5 = t.read(conf.join("relaunch.tsv"));
    let s5 = t.kit(&["claude-token", "status"]);
    let _ = std::fs::remove_file(conf.join("claude-token/usage-2"));
    let _ = std::fs::remove_file(fb.join("curl-2"));
    t.w(conf.join("relaunch.tsv"), "");
    t.w(conf.join("tabs/t6/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/t6\noauth\t2\nclaude.account\t2\npid\t{}\n", kids[1].id()));
    t.w(fb.join("get"), r#"{"state": "live", "status": {"app": "claude-code", "state": "error", "msg": "You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)"}, "foreground": {"pid": 1, "name": "claude"}}"#);
    t.w(fb.join("screen"), "⏺ 捲到上面了\n  1 + 1 = 2\n");
    t.kit(&["claude-token", "hit", "t6"]);
    let (r6, f2) = (t.read(conf.join("relaunch.tsv")), conf.join("claude-token/full-2").exists());
    let (so, sj) = (t.kit(&["claude-token", "status"]), t.kit_out(&["status", "--json"]).text().to_string());
    t.check(
        "claude-token: a tab on a full slot that is not the one in use queued whatever put it there, though another reason's row is there; one stopped on its own slot (told by hc's words, the line scrolled off): that slot marked, the tab queued; status and status --json's claude_left say who is left and why (#809), one not stopped told apart (#932)",
        r5.lines().any(|l| l.starts_with("t5\tclaude\tClaude 換到第 1 份")) && f2 && r6.lines().any(|l| l.starts_with("t6\tclaude\tClaude 換到第 1 份"))
            && so.has("還沒接著做：t6：還沒換帳號") && sj.contains("{\"tab\": \"t6\", \"why\": \"還沒換帳號") && sj.contains("\"cut\": true}")
            && s5.has("沒停，等它做完手上的就換：t5：還沒換帳號") && !s5.has("還沒接著做：t5"),
        &[&r5, &r6, &so, &sj, &s5],
    );
    for k in &mut kids {
        let _ = k.kill();
        let _ = k.wait();
    }
    for x in ["tabs/t5", "tabs/t6"] {
        let _ = std::fs::remove_dir_all(conf.join(x));
    }
    for x in ["relaunch/.cut-t6", "relaunch/.cut-t5", "claude-token/full-2"] {
        let _ = std::fs::remove_file(conf.join(x));
    }
    for x in ["get", "screen", "hc.send"] {
        let _ = std::fs::remove_file(fb.join(x));
    }
    t.w(conf.join("relaunch.tsv"), "");
    t.w(conf.join("claude-token/current"), "1\n");
    let _ = std::fs::remove_file(conf.join("claude-token/full-1"));
    // (#1009) root's cell (the approvers' list's server-root, root/t9) stopped, where root-claude is: a question for jay saying
    // which slot and what to do, no key pressed, its screen's words not in it; the slot in use left when it is the one at its limit
    let cf = conf.join("office.conf");
    let oc = t.read(&cf);
    t.w(d.join("ct-roles"), "root/t9 server-root setup\n");
    t.w(&cf, format!("{oc}approvers={}\n", d.join("ct-roles").display()));
    let (rc, rs) = (d.join("root-claude"), d.join("root-state.json"));
    t.w(&rc, "");
    t.env("KIT_ROOT_STATE", &rs.display().to_string());
    t.env("KIT_STUCK_MIN", "0");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let at = |st: &str, name: &str| format!(r#"{{"state": "live", "status": {{"app": "claude-code", "state": "{st}", "msg": "dialog open"}}, "status_ms": {}, "foreground": {{"pid": 300, "name": "{name}"}}}}"#, (now - 700) * 1000);
    let stop = |e: &str| format!(r#"{{"tab": "root/t9", "slot": 1, "error": "{e}", "since": {}, "why": "kit 還沒說第 2 份滿了，再等幾分鐘", "at": {now}}}"#, now - 700);
    let inst = |e: &str| stop(e).replace("kit 還沒說第 2 份滿了，再等幾分鐘", "要換到第 2 份，但它底下的 dpkg 可能在安裝，等它做完");
    let q = |k: &str| conf.join("notes/pending").join(format!("rootcell-root-t9-{k}"));
    let secret = "⏺ 密碼 hunter2\n  Do you want to proceed?\n❯ 1. Yes\n";
    t.w(fb.join("get"), at("blocked", "claude"));
    t.w(fb.join("screen"), secret);
    t.w(fb.join("hc.send"), "");
    let n0 = t.kit_capped(240, &["office", "patrol", "--here"]);
    let none = q("menu").exists();
    t.env("KIT_ROOT_CLAUDE", &rc.display().to_string());
    // (each: hc's state, the program in front, root-claude's file, the question's kind, words in it)
    let mut seen: Vec<(String, bool, bool, String)> = Vec::new();
    for (st, name, js, k, w) in [
        ("blocked", "claude", String::new(), "menu", "看不懂就選 No 或按 Esc"),
        ("blocked", "claude", "acct".into(), "acct", "按 Esc：這個 Claude 會關掉"),
        ("error", "claude", stop("rate_limit"), "limit", "Claude 第 1 份額度滿了，還沒換：kit 還沒說第 2 份滿了"),
        ("error", "claude", stop("rate_limit"), "limit", "跳出 Background work is running 就選 Stay"),
        ("error", "claude", inst("rate_limit"), "limit-busy", "不用按：等它做完"),
        ("error", "claude", inst("authentication_failed"), "login-busy", "不用按：等它做完"),
        ("error", "claude", stop("authentication_failed"), "login", "Claude 第 1 份登入失效"),
        ("error", "claude", stop("unknown"), "error", "停在錯誤，沒在做事"),
        ("working", "claude", stop("slot"), "", ""),
        ("idle", "bash", String::new(), "shell", "打 exec root-claude 按 Enter"),
    ] {
        t.w(fb.join("get"), at(st, name));
        t.w(fb.join("screen"), if k == "acct" { "  Started as a\n  Logged in as b\n\n  ❯ Exit Claude Code\n    Change login\n" } else { secret });
        t.w(&rs, if k == "acct" { String::new() } else { js });
        t.w(conf.join("claude-token/full-1"), if k.starts_with("limit") { format!("{now}\n") } else { "0\n".into() });
        t.w(conf.join("claude-token/current"), "1\n");
        t.kit_capped(240, &["office", "patrol", "--here"]);
        let one = std::fs::read_dir(conf.join("notes/pending")).map(|it| it.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("rootcell-")).count()).unwrap_or(0);
        let x = if k.is_empty() { String::new() } else { t.read(q(k)) };
        let cur = t.read(conf.join("claude-token/current"));
        seen.push((k.to_string(), if k.is_empty() { one == 0 } else { one == 1 && x.contains(w) && !x.contains("hunter2") && !(k.ends_with("-busy") && x.contains("/exit")) }, (cur.trim() == "2") == k.starts_with("limit"), format!("{one} {cur} {x}")));
    }
    t.w(fb.join("get"), at("working", "claude"));
    let n9 = t.kit_capped(240, &["office", "patrol", "--here"]);
    // root.back=<the setup's file>: another program asks for a cell that is gone; here only after a while, naming that file, and
    // never sudo root-claude in another terminal. One left with a shell is asked at once as before; a name that is not one: unset
    let gone = r#"{"state": "exited"}"#;
    let oc1 = t.read(&cf);
    t.w(&rs, "");
    let mut back: Vec<(String, bool, String)> = Vec::new();
    for (set, get, min, k, there, w) in [
        ("77-again.sh", gone.to_string(), "", "gone", false, ""),
        ("77-again.sh", gone.to_string(), "0", "gone", true, "找寫著 77-again.sh 的那一題（別題不要按），按一次指紋"),
        ("77-again.sh", at("idle", "bash"), "", "shell", true, "打 exec root-claude 按 Enter"),
        ("77 again;x", gone.to_string(), "", "gone", true, "sudo root-claude"),
        ("", gone.to_string(), "", "gone", true, "sudo root-claude"),
    ] {
        t.w(&cf, format!("{oc1}{}", if set.is_empty() { String::new() } else { format!("root.back={set}\n") }));
        t.w(fb.join("get"), at("working", "claude"));
        t.kit_capped(240, &["office", "patrol", "--here"]);
        let clean = !q("gone").exists() && !q("shell").exists();
        if !min.is_empty() {
            t.env("KIT_ROOT_BACK_MIN", min);
        }
        t.w(fb.join("get"), &get);
        let o = t.kit_capped(240, &["office", "patrol", "--here"]);
        t.unenv("KIT_ROOT_BACK_MIN");
        let v = t.read(q(k));
        let own = !set.starts_with("77-") || !v.contains("sudo root-claude");
        back.push((format!("{set}/{min}/{k}"), clean && q(k).exists() == there && v.contains(w) && own, format!("{v}{}", o.text())));
    }
    // (no such terminal, as after a restart: gone; the core not reached: nothing said)
    for (kind, there) in [("unreachable", false), ("not_found", true)] {
        t.w(&cf, oc1.clone());
        t.w(fb.join("get"), at("working", "claude"));
        t.kit_capped(240, &["office", "patrol", "--here"]);
        t.w(fb.join("get-err"), format!("{{\"error\":{{\"hint\":\"\",\"kind\":\"{kind}\",\"message\":\"no terminal\"}}}}\n"));
        let o = t.kit_capped(240, &["office", "patrol", "--here"]);
        back.push((format!("get-err {kind}"), q("gone").exists() == there, format!("{}{}", t.read(q("gone")), o.text())));
        let _ = std::fs::remove_file(fb.join("get-err"));
    }
    t.w(fb.join("get"), at("working", "claude"));
    t.kit_capped(240, &["office", "patrol", "--here"]);
    let bad: Vec<_> = back.iter().filter(|x| !x.1).collect();
    t.check(
        "office patrol --here, root.back=<file>: root's cell gone is asked here only later, naming the file whose question opens it again, not sudo root-claude; no such terminal is gone too, one not reached is not; one left with a shell at once, to be typed in that cell; a name that is not a file's is no root.back; taken back once it is there",
        bad.is_empty() && !q("gone").exists(),
        &[&format!("{bad:#?}")],
    );
    let over = q("shell").exists() || conf.join("notes/stuck/rootcell-root-t9-shell").exists();
    let keys = t.read(fb.join("hc.send"));
    t.check(
        "office patrol --here: root's cell stopped (a menu, its limit, its login, its Claude ended; an install under it: nothing to press, never /exit), where root-claude is: one question each, naming the slot and why it has not moved, never the screen's words; the slot at its limit left for 2; at work: none, the last taken back; no key ever sent there; no root-claude here: not asked (#1009)",
        !none && seen.iter().all(|x| x.1 && x.2) && !over && !keys.lines().any(|l| l.starts_with("keys")),
        &[&n0, &format!("{seen:#?}"), &n9, &keys],
    );
    // the question not taken back (its folder takes no change, as a machine not reached): the note of it stays, a later patrol does it
    if cfg!(unix) {
        let (pd, note) = (conf.join("notes/pending"), conf.join("notes/stuck/rootcell-root-t9-menu"));
        t.w(fb.join("get"), at("blocked", "claude"));
        t.w(fb.join("screen"), secret);
        t.kit_capped(240, &["office", "patrol", "--here"]);
        let put = q("menu").exists() && note.exists();
        t.w(fb.join("get"), at("working", "claude"));
        chmod(&pd, 0o555);
        let o1 = t.kit_capped(240, &["office", "patrol", "--here"]);
        let held = q("menu").exists() && note.exists();
        chmod(&pd, 0o755);
        let o2 = t.kit_capped(240, &["office", "patrol", "--here"]);
        t.check(
            "office patrol --here: root's cell at work again, its question not taken back: said, the note of it kept, taken back by the next patrol",
            put && held && !q("menu").exists() && !note.exists(),
            &[&format!("{put} {held}"), &o1, &o2],
        );
    }
    t.unenv("KIT_ROOT_CLAUDE");
    t.unenv("KIT_ROOT_STATE");
    t.unenv("KIT_STUCK_MIN");
    t.w(&cf, oc);
    for f in ["get", "screen", "hc.send"] {
        let _ = std::fs::remove_file(fb.join(f));
    }
    for f in ["full-1", "full-2"] {
        let _ = std::fs::remove_file(conf.join("claude-token").join(f));
    }
    t.w(conf.join("claude-token/current"), "1\n");
    t.check("claude-token: omp was never run (patrols, slots changed, revoked since)", !fb.join("omp.args").exists(), &[]);
    t.check("claude-token: the use and name files only this account reads", mode(&conf.join("claude-token/usage-1")) == 0o600 && mode(&conf.join("claude-token/name-1")) == 0o600 && mode(&conf.join("claude-token")) == 0o700, &[]);

    // ---------- sync and push leave secret/ alone ----------
    let o = t.kit(&["sync"]);
    t.check("claude-token: kit sync leaves secret/ as it was", t.read(&f1) == format!("{TOK}\n") && mode(&f1) == 0o600, &[&o]);
    let dw = d.join("ctpush/work");
    let r1 = d.join("ctpush/one.git");
    std::fs::create_dir_all(&dw).unwrap();
    t.git(&d, &["init", "-q", "--bare", &r1.to_string_lossy()]);
    t.git(&dw, &["init", "-q"]);
    t.w(dw.join("kit.yaml"), "name: mine\npush: direct\nallowed_hosts: [gitea.example]\n");
    t.w(dw.join("rules/mine.md"), "Mine.\n");
    for a in [&["config", "user.name", "tester"][..], &["config", "user.email", "me@home.example"], &["add", "-A"], &["commit", "-qm", "init"], &["remote", "add", "one", &r1.to_string_lossy()], &["push", "-q", "one", "master"], &["fetch", "-q", "one"]] {
        t.git(&dw, a);
    }
    t.w(dw.join("rules/mine.md"), "Mine, changed.\n");
    t.w(dw.join("secret/claude-oauth-1"), format!("{TOK}\n"));
    t.w(dw.join("skills/x/claude-oauth-2"), format!("{TOK}\n"));
    t.cd(&dw);
    let o = t.kit_out(&["push", "--dry-run", "--json"]);
    t.check("claude-token: kit push never takes a secret/ or claude-oauth file", o.text().contains("rules/mine.md") && !o.has("claude-oauth") && !o.has("secret/"), &[&o]);
    t.cd(&d);

    // ---------- revoke ----------
    t.w(fb.join("ssh.args"), "");
    let o = t.kit(&["claude-token", "revoke", "--all"]);
    let (sa, se) = (t.read(fb.join("ssh.args")), t.read(fb.join("ssh.env")));
    t.check(
        "claude-token revoke --all: the files gone here and at home (ssh without the variable), the claude.ai reminder said",
        o.rc == 0 && !f1.exists() && !conf.join("secret/claude-oauth-2").exists() && sa.contains("home") && sa.contains("BatchMode=yes") && sa.contains("rm -f") && se.lines().all(|l| l == "unset") && !se.is_empty() && o.has("claude.ai"),
        &[&o, &sa, &se],
    );
    let o = t.kit_in("", &["claude-token", "setup", "--slot", "1"]);
    t.check("claude-token setup after revoke: a yes signed before it no longer counts (asked again)", o.rc != 0 && o.has("等站長簽") && !f1.exists(), &[&o]);
    let o = t.kit(&["open", "claude", "--tab", "t1"]);
    let en = t.read(fb.join("env"));
    t.check("claude-token: none kept: kit open gives no token (the caller's not passed on)", o.rc == 7 && en == "unset" && !t.read(conf.join("tabs/t1/tab.tsv")).contains("oauth\t1"), &[&o, &en]);
}
