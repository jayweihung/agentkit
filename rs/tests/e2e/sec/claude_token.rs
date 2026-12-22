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
    setup-token)
        [ -t 0 ] && [ -t 1 ] || { echo "not a terminal"; exit 2; }
        printf 'Opening https://claude.ai/oauth/authorize?code=true&x=1\r\n'
        printf '\033[32m✓ Long-lived authentication token created successfully!\033[0m\r\n\r\nYour OAuth token (valid for 1 year):\r\n\r\n\033[1m%s\033[0m\r\n\r\nStore this token securely.\r\n' "$(cat "$FB/next-token")"
        exit 0;;
esac
case "$*" in *--settings*) printf '%s\n' "$@" > "$FB/args"; printf '%s' "${CLAUDE_CODE_OAUTH_TOKEN-unset}" > "$FB/env"; exit 7;; esac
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
// omp (the patrol gives it each slot: omp auth import -): its words and stdin kept apart
const OMP: &str = r##"#!/bin/sh
printf '%s\n' "$*" >> "$FB/omp.args"
cat > "$FB/omp.in"
exit 0
"##;
// ps (#601 action 53, only while $FB/rows is there): the process list it says
const PS: &str = r##"#!/bin/sh
[ -f "$FB/rows" ] && exec cat "$FB/rows"
exec /bin/ps "$@"
"##;
const HC: &str = r##"#!/bin/sh
printf '%s\n' "${CLAUDE_CODE_OAUTH_TOKEN-unset}" >> "$FB/hc.env"
case "$1" in ls) echo '{"terminals": []}';; read) [ -f "$FB/screen" ] && cat "$FB/screen";; get) [ -f "$FB/get" ] && cat "$FB/get";; send|keys) printf '%s\n' "$*" >> "$FB/hc.send"; case "$*" in *"/ e x i t enter") [ -f "$FB/exit-screen" ] && mv "$FB/exit-screen" "$FB/screen";; esac; [ -f "$FB/on-keys" ] && . "$FB/on-keys";; esac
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
    t.env("CLAUDE_CODE_OAUTH_TOKEN", "sk-ant-oat01-callerLEAKcallerLEAKcallerLEAKcallerLEAKcallerLEAK00");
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
    let he = t.read(fb.join("hc.env"));
    t.check("claude-token: hc run by kit (the patrol's) without CLAUDE_CODE_OAUTH_TOKEN", !he.is_empty() && he.lines().all(|l| l == "unset"), &[&he]);
    let (oa, oi) = (t.read(fb.join("omp.args")), t.read(fb.join("omp.in")));
    t.check(
        "claude-token: the patrol gives omp both slots (omp auth import, on its stdin, never argv)",
        oa == "auth import -\n" && oi.contains(TOK) && oi.contains(TOK2) && oi.contains("\"provider\": \"anthropic\"") && oi.contains("\"type\": \"oauth\""),
        &[&oa],
    );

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
    let o = t.kit(&["tab", "claude", "t1", "--account", "3"]);
    t.check("kit tab claude --account 3 (no slot 3 here): refused, nothing changed", o.rc != 0 && o.has("沒有第 3 份") && t.read(conf.join("tabs/t1/tab.tsv")).contains("claude.account\t1"), &[&o]);
    let o = t.kit(&["tab", "claude", "t1", "--model", "gpt"]);
    t.check("kit tab claude --model gpt: refused", o.rc != 0 && o.has("opus|sonnet|default"), &[&o]);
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
    let om = t.read(fb.join("omp.args")); // (omp gets this one too: not what is looked at below)
    t.w(conf.join("claude-token/usage-3"), format!("{now}\trejected\t{r}\t-\t-\t100.0\t{r}\n", r = now + 86400));
    t.w(conf.join("relaunch.tsv"), "");
    let p3 = t.kit_capped(240, &["office", "patrol", "--here"]);
    let r3 = t.read(conf.join("relaunch.tsv"));
    t.check("claude-token: a tab whose own slot and the one it went to are both full: queued onto the one in use (1)", r3.contains("t3\t") && r3.contains("第 1 份"), &[&p3, &r3]);
    t.w(fb.join("omp.args"), om);
    for f in ["secret/claude-oauth-3", "claude-token/usage-3", "claude-token/omp-3"] {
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
    // (#601 action 53) root's cell (the approvers' list's server-root, not a kit tab) at the limit: under a plain sudo claude
    // no /exit (it would drop to the shell); under root-claude the slot at its limit moved on, then one /exit; in 10 minutes none
    let cf = conf.join("office.conf");
    let oc = t.read(&cf);
    t.w(d.join("ct-roles"), "hm/t9 server-root setup\n");
    t.w(&cf, format!("{oc}approvers={}\n", d.join("ct-roles").display()));
    t.w(fb.join("ps"), PS);
    exe(&fb.join("ps"));
    t.w(fb.join("get"), r#"{"state": "live", "status": "error", "foreground": {"pid": 300, "name": "sudo"}}"#);
    t.w(fb.join("screen"), "⏺ 好了\n  ⎿  You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)\n────\n❯ \n");
    t.w(fb.join("rows"), "  1     0 init\n  200   1 -zsh\n  300 200 sudo claude --continue\n  303 300 claude --continue\n  400   1 /bin/bash /usr/local/sbin/root-claude\n");
    let q1 = t.kit(&["claude-token", "hit", "--all"]);
    let s1 = t.read(fb.join("hc.send"));
    t.w(fb.join("rows"), "  1     0 init\n  200   1 -zsh\n  300 200 sudo root-claude\n  302 300 /bin/bash /usr/local/sbin/root-claude --continue\n  303 302 claude --continue\n");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    t.w(conf.join("claude-token/full-1"), format!("{now}\n"));
    t.w(fb.join("on-keys"), "case \"$*\" in *\"/ e x i t enter\") grep -v '^  303 ' \"$FB/rows\" > \"$FB/rows.n\"; mv \"$FB/rows.n\" \"$FB/rows\";; esac\n");
    let q2 = t.kit(&["claude-token", "hit", "--all"]);
    let _ = std::fs::remove_file(fb.join("on-keys"));
    let q3 = t.kit(&["claude-token", "hit", "--all"]);
    let (s3, c3, lg) = (t.read(fb.join("hc.send")), t.read(conf.join("claude-token/current")), t.read(conf.join("claude-token/hit.log")));
    t.check(
        "claude-token hit --all: root's cell at the limit under a plain sudo claude: no /exit; under root-claude: slot 1 (at its limit) left for 2, one /exit typed; again within 10 minutes: none",
        q1.rc == 0 && !s1.contains("t9") && q2.rc == 0 && q2.has("root-claude 用第 2 份接回") && c3.trim() == "2" && s3.lines().filter(|l| *l == "keys t9 / e x i t enter").count() == 1 && q3.rc == 0 && !q3.has("t9") && lg.contains("\tt9\t"),
        &[&q1, &s1, &q2, &q3, &s3, &c3, &lg],
    );
    // (#932 t10v) its background work: /exit's menu left with one Esc, never the Enter that stops the tasks; the menu open
    // already: no /exit either (its Enter would be the menu's); an hour of it: a card
    let up = "  1     0 init\n  200   1 -zsh\n  300 200 sudo root-claude\n  302 300 /bin/bash /usr/local/sbin/root-claude --continue\n  303 302 claude --continue\n";
    t.w(fb.join("rows"), format!("{up}  310 303 bash /home/me/setup/890-x.sh\n"));
    let mut held = Vec::new();
    for since in [None, Some(now - 3700)] {
        for f in ["claude-token/root-exit-t9", "claude-token/full-2"] {
            let _ = std::fs::remove_file(conf.join(f));
        }
        if let Some(s) = since {
            t.w(conf.join("claude-token/root-bg-t9"), format!("{s}\n"));
        }
        t.w(fb.join("hc.send"), "");
        let lim = "⏺ 好了\n  ⎿  You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)\n";
        let menu = format!("{lim}\n  Background work is running\n\n❯ 1. Exit and stop tasks\n  2. Stay\n  enter to confirm · esc to cancel\n");
        if since.is_none() {
            t.w(fb.join("screen"), format!("{lim}────\n❯ \n"));
            t.w(fb.join("exit-screen"), menu);
        } else {
            t.w(fb.join("screen"), menu);
        }
        let q = t.kit(&["claude-token", "hit", "--all"]);
        held.push((q, t.read(fb.join("hc.send")), conf.join("claude-token/root-bg-t9").exists()));
    }
    let tl = t.kit(&["task", "list"]);
    t.check(
        "claude-token hit --all: root's cell with background work: /exit's menu left with an Esc, no Enter; open already: an Esc and no /exit; an hour of it: said on a card (#932)",
        held.iter().all(|(q, k, _)| q.has("有背景工作在跑") && k.lines().filter(|l| *l == "keys t9 esc").count() == 1)
            && held[0].1.lines().filter(|l| l.starts_with("keys t9")).eq(["keys t9 / e x i t enter", "keys t9 esc"])
            && !held[1].1.contains("enter")
            && held[0].2 && !held[1].2 && tl.has("停在額度上限一小時了"),
        &[&held[0].0, &held[0].1, &held[1].0, &held[1].1, &tl],
    );
    // (#1009) at the limit with background work Claude takes /exit as one more message: once it has been there 10 minutes
    // (root-bg-TAB) and all that runs under it is loops that only look, Ctrl+C twice and its menu's "1. Exit and stop tasks";
    // an install under it, not 10 minutes yet, or a prompt come up in between: no more keys
    let wrap = |c: &str| format!("/bin/bash -c source /h/.claude/shell-snapshots/snapshot-bash-x.sh 2>/dev/null || true && {{ 'eval' 'case x in esac' || :; }} && eval '{c}' < /dev/null && pwd -P >| /tmp/claude-1-cwd");
    let watch = format!("{up}  310 303 {}\n  311 310 bash /h/.claude/jobs/1a/tmp/watch-a.sh\n  312 311 sleep 600\n  320 303 python3 -I /h/.claude/jobs/1a/tmp/watch-b.py\n  330 303 bash /h/.claude/jobs/1a/tmp/wait-c.sh\n", wrap("bash /h/.claude/jobs/1a/tmp/watch-a.sh"));
    let lim = "⏺ 好了\n  ⎿  You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)\n";
    let error = r#"{"state": "live", "status": "error", "foreground": {"pid": 300, "name": "sudo"}}"#;
    t.w(fb.join("s-hint"), format!("{lim}────\n❯ \n────\n  ctrl+c again to exit\n"));
    t.w(fb.join("s-menu"), format!("{lim}\n  Background work is running\n\n❯ 1. Exit and stop tasks\n  2. Move to background and exit\n  3. Stay\n  enter to confirm · esc to cancel\n"));
    t.w(fb.join("s-perm"), format!("{lim}  Do you want to proceed?\n❯ 1. Yes\n  2. No\n\n  ctrl+c again to exit\nEsc to cancel\n"));
    let on = "case \"$*\" in *ctrl+c) if grep -q again \"$FB/screen\"; then cp \"$FB/s-menu\" \"$FB/screen\"; else cp \"$FB/s-hint\" \"$FB/screen\"; fi;; *\" enter\") grep -q 'Exit and stop' \"$FB/screen\" && printf '  1 0 init\\n' > \"$FB/rows\";; esac\n";
    let perm = "case \"$*\" in *ctrl+c) cp \"$FB/s-perm\" \"$FB/screen\"; sed s/error/blocked/ \"$FB/get\" > \"$FB/get.n\"; mv \"$FB/get.n\" \"$FB/get\";; esac\n";
    let mut left = Vec::new();
    for (rows, since, hook) in [
        (watch.clone(), Some(now - 700), on),
        (watch.clone(), None, on),
        (format!("{watch}  340 303 {}\n  341 340 sleep 5\n", wrap("sleep 5; setup-install 890")), Some(now - 700), on),
        (watch.clone(), Some(now - 700), perm),
    ] {
        for f in ["claude-token/root-exit-t9", "claude-token/root-bg-t9", "claude-token/full-2"] {
            let _ = std::fs::remove_file(conf.join(f));
        }
        if let Some(s) = since {
            t.w(conf.join("claude-token/root-bg-t9"), format!("{s}\n"));
        }
        t.w(fb.join("hc.send"), "");
        t.w(fb.join("get"), error);
        t.w(fb.join("rows"), rows);
        t.w(fb.join("screen"), format!("{lim}────\n❯ \n────\n  5 background tasks\n"));
        t.w(fb.join("on-keys"), hook);
        let q = t.kit(&["claude-token", "hit", "--all"]);
        let k = t.read(fb.join("hc.send")).lines().filter_map(|l| l.strip_prefix("keys t9 ").map(String::from)).collect::<Vec<_>>().join("|");
        left.push((q, k, conf.join("claude-token/root-bg-t9").exists()));
    }
    let _ = std::fs::remove_file(fb.join("on-keys"));
    let x = "/ e x i t enter";
    t.check(
        "claude-token hit --all: root's cell that takes /exit as a message, 10 minutes at its limit with only watch loops under it: Ctrl+C twice and its menu's exit (#1009)",
        left[0].0.has("root-claude 用第") && left[0].1 == format!("{x}|ctrl+c|ctrl+c|enter") && !left[0].2,
        &[&left[0].0, &left[0].1],
    );
    t.check(
        "claude-token hit --all: that cell not there 10 minutes yet: /exit alone, noted; an install under it: no key more, why said; a permission prompt after the first Ctrl+C: no second one, no Enter (#1009)",
        left[1].1 == x && left[1].2 && left[2].1 == x && left[2].2 && left[2].0.has("可能在安裝") && left[3].1 == format!("{x}|ctrl+c") && left[3].2,
        &[&left[1].0, &left[1].1, &left[2].0, &left[2].1, &left[3].0, &left[3].1],
    );
    // (#809 t10v) blocked, root's: the menu's line printed over a permission prompt: no key; with a limit line printed too: one Esc
    // (no), and still blocked after it: no Enter, no /exit
    let blocked = r#"{"state": "live", "status": "blocked", "foreground": {"pid": 300, "name": "sudo"}}"#;
    let mut fake = Vec::new();
    for (get, lim) in [(blocked, ""), (blocked, "  ⎿  You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)\n")] {
        for f in ["claude-token/root-exit-t9", "claude-token/full-2"] {
            let _ = std::fs::remove_file(conf.join(f));
        }
        t.w(fb.join("hc.send"), "");
        t.w(fb.join("get"), get);
        t.w(fb.join("screen"), format!("{lim}❯ 1. Stop and wait for limit to reset\n\n  Do you want to proceed?\n❯ 1. Yes\n  2. No\n\nEsc to cancel\n"));
        let q = t.kit(&["claude-token", "hit", "--all"]);
        fake.push((q, t.read(fb.join("hc.send"))));
    }
    let keys = |i: usize| fake[i].1.lines().filter(|l| l.starts_with("keys t9")).collect::<Vec<_>>().join("|");
    t.check(
        "claude-token hit --all: a limit menu's line printed over root's permission prompt: no key; a limit line printed too: one Esc, never an Enter or /exit while it is blocked (#809)",
        keys(0).is_empty() && keys(1) == "keys t9 esc",
        &[&fake[0].0, &fake[0].1, &fake[1].0, &fake[1].1],
    );
    t.w(&cf, oc);
    for f in ["ps", "rows", "get", "screen", "hc.send", "s-hint", "s-menu", "s-perm"] {
        let _ = std::fs::remove_file(fb.join(f));
    }
    for f in ["full-1", "full-2", "root-exit-t9"] {
        let _ = std::fs::remove_file(conf.join("claude-token").join(f));
    }
    t.w(conf.join("claude-token/current"), "1\n");
    let o = t.kit(&["claude-token", "omp"]);
    let oa = t.read(fb.join("omp.args"));
    t.check("claude-token: omp given each token once (patrols since, kit claude-token omp: nothing again)", oa == "auth import -\n" && o.rc == 0 && o.has("omp 已經有"), &[&o, &oa]);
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
