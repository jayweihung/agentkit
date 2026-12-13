//! list, list --json, push --to, pending add and done, office mine on Windows (tests/ps/win-same-c.ps1; #291 C): what it compared
//! with kit.ps1 is the gold now; what kit.ps1 did not do, written out here. The questions on office.conf's tasks= machine: over a
//! fake hc.
use super::win_same::{go, no_num, rm, same};
use super::win_same_d::{like, own};
use crate::ctx::Ctx;
use std::path::Path;

pub fn run(t: &mut Ctx) {
    if !t.win() {
        return t.skip("Windows only");
    }
    let (d, team, h) = (t.dir(), t.dir().join("team"), t.home());
    let (src, pid) = (t.team(), std::process::id().to_string());
    let s = |p: &Path| p.display().to_string();
    t.kit(&["init", &src]);
    let c = h.join(".config/agentkit");
    let pd = c.join("notes/pending");
    let cwd = d.join("cwd");
    std::fs::create_dir_all(&cwd).unwrap();
    t.cd(&cwd);

    // ---------- office mine ----------
    let o = t.kit(&["office", "mine", "--clear"]);
    own(t, "office mine --clear without a name: usage", &o, o.rc == 1 && o.has("kit: 用法：kit office say"));
    let o = t.kit(&["office", "mine", "--clear", "a b"]);
    own(t, "office mine --clear a bad name", &o, o.rc == 1 && o.has("編號只能有英文字母、數字、: . _ -：a b"));
    let o = t.kit_out(&["office", "mine", "--bogus", "--json"]);
    own(t, "office mine --bogus: usage, as JSON too", &o, o.rc == 1 && o.text().starts_with("{\"error\": {\"code\": \"usage\", \"message\": \"用法：kit office say"));
    let o = t.kit_out(&["office", "mine", "--clear", "q1", "--json"]);
    let ok = o.rc == 0 && o.text() == "{\"cleared\": \"q1\"}" && like(&t.read(&c.join("notes/tasks/mine-cleared.tsv")), "§\t\tq1\n");
    own(t, "office mine --clear q1 --json", &o, ok);
    let o = t.kit(&["office", "mine", "--clear", "q2"]);
    own(t, "office mine --clear q2", &o, o.rc == 0 && o.text() == "清掉了：q2（kit office mine --cleared 看）");
    let o = t.kit_out(&["office", "mine", "--cleared", "--json"]);
    own(t, "office mine --cleared --json", &o, o.rc == 0 && like(o.text(), "{\"cleared\": [{\"id\": \"q2\", \"at\": §000, \"tab\": \"\"}, {\"id\": \"q1\", …"));
    let x = pd.join("exp1");
    t.w(&x, format!("\n\n{}\n1700000000\n驗收：舊的\n\n\n\n通過\n要改\n\tdefault\t通過\n\tauto\t1700000000\n", s(&d)));
    let o = t.kit_out(&["office", "mine", "--json"]);
    own(t, "office mine --json: a --default whose time came answered first (kit-rs.exe pending answer), not listed", &o, o.rc == 0 && o.text().starts_with('{') && !o.has("exp1") && !x.exists());

    // ---------- pending add here ----------
    // (line 7: the Herdr tab that process is in: this runner's own, when CI starts it there with hc run)
    let tab = std::env::var("HC_TERMINAL_ID").unwrap_or_default();
    // a question's file, line 1 (that process's start), 4 (since: the second it was asked) and 6 (up: the processes above kit) left out; gone: '-'
    let pend = |t: &mut Ctx, id: &str| -> String {
        let f = pd.join(id);
        if !f.exists() {
            return "-".into();
        }
        t.read(&f).split('\n').enumerate().map(|(i, l)| if i == 3 || i == 5 || i == 0 && like(l, "§-§-§T§:§:§.§Z") { "#" } else if i == 6 && l == tab { "" } else { l }).collect::<Vec<_>>().join("\n")
    };
    for (label, id, args) in [
        ("pending add --keep", "k1", &["pending", "add", "--keep", "--id", "k1", "要你同意：上線"][..]),
        ("pending add, no agent above (Windows: kit-rs.exe looks itself)", "n1", &["pending", "add", "--id", "n1", "要你看：設定"]),
        ("pending add --pid (this test's own process: alive, its start, the ones above it)", "p1", &["pending", "add", "--pid", &pid, "--id", "p1", "--choice", "好", "--choice", "不要", "要你按：選一個"]),
        ("pending add --pid a process that is not there", "p2", &["pending", "add", "--pid", "999999", "--id", "p2", "x"]),
        ("pending add: no words", "", &["pending", "add", "--id", "p3"]),
        ("pending add --keep --pid: usage", "", &["pending", "add", "--keep", "--pid", &pid, "x"]),
        ("pending add --task a card that is not there", "", &["pending", "add", "--task", "77", "x"]),
    ] {
        let o = t.kit2(args);
        let after = if id.is_empty() { String::new() } else { pend(t, id) };
        same(t, label, &o, &after);
    }

    // ---------- the questions on another machine (office.conf tasks=): sent there over hc exec ----------
    // the runner's fake hc: its arguments, | between, a line each in its log; FHRC: that exit code, 「no route」 on stderr; else
    // 「there: 」 and the words after the -- and the program there
    t.hc_there();
    let conf = c.join("office.conf");
    t.w(&conf, "tasks=mac\nmachine=winbox\n");
    let o = t.kit(&["pending", "add", "--id", "f1", "--pid", &pid, "--in", "t3", "--page", "pg.html", "--page", "https://x.example/a", "--choice", "好", "要你看：那邊"]);
    let lg = t.hc_take();
    let ok = o.rc == 0
        && o.text() == format!("there: pending add --id f1 --in winbox/t3 --page winbox:{} --page https://x.example/a --choice 好 要你看：那邊", s(&cwd.join("pg.html")))
        && lg.contains("|--choice|好|要你看：那邊")
        && !pd.join("f1").exists();
    own(t, "pending add, the questions there: sent (--pid dropped, --in t3 and a page here made this machine's)", &o, ok);
    // (the old file's -- never got to kit: PowerShell takes the first one of a function's words)
    let o = t.kit(&["pending", "add", "--id", "f2", "--", "-開頭的話"]);
    let lg = t.hc_take();
    own(t, "pending add -- words there", &o, o.rc == 0 && o.text() == "there: pending add --id f2 -- -開頭的話" && lg.contains("|--|-開頭的話"));
    let far = |t: &mut Ctx, label: &str, args: &[&str]| {
        let o = t.kit2(args);
        let lg = t.hc_take();
        same(t, label, &o, &lg);
    };
    far(t, "pending add, a word without its value: said here", &["pending", "add", "--id"]);
    far(t, "pending done of one not here: sent", &["pending", "done", "f1"]);
    let h1 = pd.join("h1");
    t.w(&h1, "\n\n\n1\n留在這台\n\n\n\n");
    let o = t.kit(&["pending", "done", "h1"]);
    t.hc_take();
    let ok = o.rc == 0 && o.text() == "拿掉了：h1\nthere: event ask h1 withdrawn --note 題目收掉了，沒回答（kit pending done，不是在格子裡收的：面板、手機或終端機）" && !h1.exists();
    own(t, "pending done of one kept here: done here", &o, ok);
    far(t, "pending done of a bad name: said here", &["pending", "done", "../x"]);
    t.env("FHRC", "5");
    far(t, "pending add, hc exec fails there: unreachable, nothing written", &["pending", "add", "--id", "f3", "要你看：連不到"]);
    t.unenv("FHRC");
    t.w(&conf, "tasks=mac\n");
    far(t, "pending add, tasks= without machine=: said", &["pending", "add", "--id", "f4", "x"]);
    t.hc_none();
    std::fs::remove_file(&conf).unwrap();

    // ---------- list, list --json ----------
    t.kit(&["add", "skill", "gerrit-review"]);
    t.kit(&["add", "mcp", "gerrit"]);
    for (f, x) in [
        ("skills/quote/SKILL.md", "---\nname: quote\ndescription: 中文 \"引號\" \\ 和\ttab\nrequires: [node>=18, python]\n---\nrun node x.mjs and pip install y\n"),
        ("skills/quote/package.json", "{\"dependencies\": {\"left-pad\": \"^1.3.0\"}, \"engines\": {\"node\": \">=20.1\"}}\n"),
        ("skills/quote/requirements.txt", "requests>=2.0\ngit+https://x/y\n"),
        ("rules/headed.md", "note\r\n# 標題 one\r\n"),
        ("plugins/pl/.claude-plugin/plugin.json", "{\"name\": \"pl\", \"description\": \"a \\\"plugin\\\" é\"}\n"),
        ("plugins/pl/skills/s1/SKILL.md", "---\nname: s1\ndescription: s\n---\n"),
        ("plugins/pl/commands/c1.md", "x\n"),
        ("plugins/pl/hooks/h.json", "{\"command\": \"node x.js\"}\n"),
        ("plugins/pl/.mcp.json", "{\"mcpServers\": {\"m1\": {}, \"m2\": {}}}\n"),
        ("descriptions-zh.txt", "skill:quote\tnothash\t不對的\n"),
    ] {
        t.w(&team.join(f), x);
    }
    go(t, "list", &["list"]);
    go(t, "list --json", &["list", "--json"]);
    for f in ["summary,items.name,items.status", "sources,blocked"] {
        go(t, &format!("list --json --fields {f}"), &["list", "--json", "--fields", f]);
    }
    go(t, "list --json --fields bad", &["list", "--json", "--fields", "nope"]);
    go(t, "list --json --pid x", &["list", "--json", "--pid", "x"]);
    go(t, "list --json --bogus", &["list", "--json", "--bogus"]);
    let hd = d.join("here");
    for (f, x) in [("CLAUDE.md", "# here rule\n"), (".claude/skills/hs/SKILL.md", "---\nname: hs\ndescription: here skill\n---\n"), (".mcp.json", "{\"mcpServers\": {\"hm\": {}}}\n"), ("AGENTS.md", "x\n")] {
        t.w(&hd.join(f), x);
    }
    let hd = s(&hd);
    // (the section's folder is under the build account's own profile, Temp: --dir walks up to that account's .claude too; its
    // items, which change with what that machine has, left out, so the gold is only what the test wrote)
    let mine = hd.replace('\\', "\\\\");
    for (label, args) in [("list --json --dir", vec!["list", "--json", "--dir", &hd]), ("list --json --dir --pid (not an agent)", vec!["list", "--json", "--dir", &hd, "--pid", &pid])] {
        let mut o = t.kit2(&args);
        o.out = o.out.lines().filter(|l| !l.contains("\"scope\": \"dir\"") || l.contains(&mine)).map(|l| format!("{l}\n")).collect();
        same(t, label, &o, "");
    }
    go(t, "list --json --dir missing", &["list", "--json", "--dir", &s(&d.join("nohere"))]);
    // a git source: version ids, a change kit push would send (dirty_since, changed)
    // (at a time of its own: list --json shows its day)
    t.git(&team, &["init", "-q"]);
    for v in ["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"] {
        t.env(v, "2026-12-01T12:00:00Z");
    }
    t.git_commit(&team, "init");
    for v in ["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"] {
        t.unenv(v);
    }
    t.w(&team.join("rules/headed.md"), "# 標題 two\n");
    let (mut o, id) = (t.kit2(&["list", "--json"]), t.git(&team, &["rev-parse", "HEAD"]));
    o.out = o.out.replace(&id, "<init>");
    same(t, "list --json (git source, a change)", &o, "");
    for p in [".git", "skills/quote", "plugins"] {
        rm(&team.join(p));
    }
    for p in [team.join("rules/headed.md"), team.join("descriptions-zh.txt"), c.join("unsent.tsv")] {
        rm(&p);
    }

    // ---------- push ----------
    let p = d.join("pushc");
    let (w, bare) = (p.join("work"), p.join("remote/acme/team.git"));
    // a clone with origin (a bare repo), a rule changed and a file that is not an item
    let fresh = |t: &mut Ctx, mode: &str| {
        t.cd(&cwd);
        rm(&p);
        std::fs::create_dir_all(&w).unwrap();
        std::fs::create_dir_all(&bare).unwrap();
        t.git(&bare, &["-c", "init.defaultBranch=main", "init", "-q", "--bare"]);
        t.git(&w, &["-c", "init.defaultBranch=main", "init", "-q"]);
        t.w(&w.join("kit.yaml"), if mode.is_empty() { "name: team\n".into() } else { format!("name: team\npush: {mode}\n") });
        t.w(&w.join("rules/base.md"), "Be kind.\n");
        t.git(&w, &["config", "user.name", "tester"]);
        t.git(&w, &["config", "user.email", "me@corp.example"]);
        t.git(&w, &["add", "-A"]);
        t.git(&w, &["commit", "-qm", "init"]);
        t.git(&w, &["remote", "add", "origin", &s(&bare)]);
        t.git(&w, &["push", "-q", "origin", "main"]);
        t.git(&w, &["fetch", "-q", "origin"]);
        t.git(&w, &["remote", "set-head", "origin", "main"]);
        for (f, x) in [("rules/base.md", "Be kind, always.\n"), ("rules/new.md", "New.\n"), ("notes.txt", "x\n")] {
            t.w(&w.join(f), x);
        }
        t.cd(&w);
    };
    let heads = |t: &mut Ctx| -> String {
        let a = t.git(&bare, &["for-each-ref", "--format=%(refname:short) %(subject)", "refs/heads"]);
        let b = t.git(&w, &["status", "--porcelain"]);
        let mut b: Vec<&str> = b.lines().collect();
        b.sort();
        format!("{}\n{}", a, b.join("\n"))
    };
    for (label, mode, args) in [
        ("push --dry-run", "", &["push", "--dry-run"][..]),
        ("push --dry-run --json", "", &["push", "--dry-run", "--json"]),
        ("push (pr, no token, origin a folder)", "", &["push"]),
        ("push --json (pr)", "", &["push", "--json"]),
        ("push --to (a folder) --dry-run", "", &["push", "--to", &s(&w), "--dry-run"]),
        ("push --to nope", "", &["push", "--to", "nope"]),
        ("push direct", "direct", &["push"]),
        ("push direct --json", "direct", &["push", "--json"]),
        ("push bad mode", "maybe", &["push", "--dry-run"]),
        ("push nothing to send", "", &["push"]),
    ] {
        fresh(t, mode);
        if label == "push nothing to send" {
            t.git(&w, &["checkout", "-q", "--", "."]);
            rm(&w.join("rules/new.md"));
            rm(&w.join("notes.txt"));
        }
        let o = t.kit2(args);
        let a = heads(t);
        same(t, label, &o, &a);
    }
    go(t, "push --status", &["push", "--status"]);
    let mut o = t.kit2(&["push", "--status", "--json"]);
    o.out = no_num(&o.out, "\"pid\": ", "<that push's id>");
    same(t, "push --status --json", &o, "");
    t.w(&w.join("rules/hook.md"), "x\n");
    t.w(&w.join(".git/hooks/pre-commit"), "#!/bin/sh\necho no from the hook\nexit 1\n");
    // (git's own "LF will be replaced by CRLF" left out: Git for Windows says it at git add and, as the clock goes, at git commit again)
    let mut o = t.kit2(&["push"]);
    o.err = o.err.lines().filter(|l| !like(l, "kit:   warning: in the working copy of '…', LF will be replaced by CRLF…")).collect::<Vec<_>>().join("\n");
    let a = heads(t);
    same(t, "push: a commit hook says no", &o, &a);
    t.cd(&cwd);
    // push --auto: each source through kit-rs.exe itself (no kit.ps1)
    t.env("KIT_PUSH_AUTO", "1");
    let o = t.kit(&["push", "--auto", "--force", "--json"]);
    t.check("kit-rs.exe's own: push --auto --force --json", o.rc == 0 && o.has("\"throttled\": false"), &[&o]);
    t.env("KIT_PUSH_AUTO", "0");
}
