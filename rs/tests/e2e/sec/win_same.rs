//! check, agent, describe, new, push --status, channel say --file, tab resume on Windows (tests/ps/win-same.ps1; #291). That file
//! ran each twice, kit.ps1 then kit-rs.exe, and wanted the same; here kit-rs.exe's streams, exit code and files are the gold
//! (tests/gold), written by it at a commit where the old file was green.
use crate::ctx::{Ctx, Out2};
use std::path::Path;

/// O's exit code, both streams (each on its own: their order is the pipes'; CR LF as LF: kit-rs.exe ends a line with CR LF where it writes
/// through sh::put or main.rs's out, LF where a command writes its own; nothing reads the line ends) and AFTER; this process's id and this run's times out
pub fn shown(t: &Ctx, o: &Out2, after: &str) -> String {
    let pid = std::process::id().to_string();
    // (paths first: the section's folder has this process's id in its name)
    let s = t.gold_norm(&format!("rc {}\n-- out\n{}\n-- err\n{}\n-- after\n{after}\n", o.rc, o.out.replace("\r\n", "\n"), o.err.replace("\r\n", "\n")));
    no_now(&whole(&s, &pid, "<PID>"))
}
/// S with the number N as TO where it is a word of its own, not inside a longer number (a pid's digits can be in a time)
pub fn whole(s: &str, n: &str, to: &str) -> String {
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
    let (mut r, mut at) = (String::new(), 0);
    for (i, _) in s.match_indices(n) {
        let j = i + n.len();
        if !digit(s[..i].chars().next_back()) && !digit(s[j..].chars().next()) {
            r += &s[at..i];
            r += to;
            at = j;
        }
    }
    r + &s[at..]
}
/// S with the times of this run (10 digits, or 13 with ms, within the last hour) as <T>, a day (kit push's branch: 20261213) as <DAY>; a time the
/// test wrote itself stays
fn no_now(s: &str) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let (mut r, mut l) = (String::new(), s);
    while let Some(i) = l.find(|c: char| c.is_ascii_digit()) {
        let n = l[i..].find(|c: char| !c.is_ascii_digit()).unwrap_or(l.len() - i);
        let (w, mut end) = (&l[i..i + n], i + n);
        let at = if n == 10 || n == 13 { w[..10].parse().unwrap_or(0) } else { 0u64 };
        r += &l[..i];
        r += match () {
            _ if (now - 3600..=now + 60).contains(&at) => "<T>",
            // (a backup's name: the time after the day too)
            _ if n == 8 && w.starts_with("20") => {
                let t = l.as_bytes().get(i + 8..i + 15).is_some_and(|t| t[0] == b'-' && t[1..].iter().all(u8::is_ascii_digit));
                end += if t { 7 } else { 0 };
                "<DAY>"
            }
            _ => w,
        };
        l = &l[end..];
    }
    r + l
}
/// S with the number after WORD as TO, wherever that whole number is
pub fn no_num(s: &str, word: &str, to: &str) -> String {
    let n: String = s.split_once(word).map_or("", |x| x.1).chars().take_while(char::is_ascii_digit).collect();
    if n.is_empty() { s.into() } else { whole(s, &n, to) }
}
/// the gold of one run, under the name the old file gave it
pub fn same(t: &mut Ctx, label: &str, o: &Out2, after: &str) {
    t.gold(&format!("same: {label}"), &shown(t, o, after));
}
/// kit-rs.exe ARGS, its gold
pub fn go(t: &mut Ctx, label: &str, args: &[&str]) {
    let o = t.kit2(args);
    same(t, label, &o, "");
}
/// every file under D: its path from D (/), what is in it
pub fn files(t: &mut Ctx, d: &Path) -> String {
    fn walk(d: &Path, v: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, v) } else { v.push(p) }
        }
    }
    let mut v = vec![];
    walk(d, &mut v);
    v.sort();
    v.iter().map(|p| format!("{} {}\n", p.strip_prefix(d).unwrap().display().to_string().replace('\\', "/"), t.read(p))).collect()
}

/// P gone, a file or a folder (git's objects are read-only: Windows does not delete those till they are not)
pub fn rm(p: &Path) {
    if p.is_dir() {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            rm(&e.path());
        }
        let _ = std::fs::remove_dir(p);
    } else if let Ok(m) = std::fs::metadata(p) {
        let mut a = m.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        a.set_readonly(false);
        let _ = std::fs::set_permissions(p, a);
        let _ = std::fs::remove_file(p);
    }
}

pub fn run(t: &mut Ctx) {
    // (a push's id inside a time stays: 1797153412300 with pid 1534 was cut in two, and no <T>)
    assert_eq!(no_num("{\"pid\": 1534, \"at\": 1797153412300} 1534", "\"pid\": ", "P"), "{\"pid\": P, \"at\": 1797153412300} P");
    if !t.win() {
        return t.skip("Windows only");
    }
    let (d, team, conf) = (t.dir(), t.dir().join("team"), t.home().join(".config/agentkit"));
    let s = |p: &Path| p.display().to_string();
    let src = t.team();
    t.kit(&["init", &src]);
    let cwd = d.join("cwd");
    std::fs::create_dir_all(&cwd).unwrap();
    t.cd(&cwd);

    // ---------- check ----------
    let ck = d.join("ck");
    for (f, x) in [
        ("kit.yaml", "name: ck\ncontent_hosts: [gitea.example]\nallowed_hosts: [gitea.example]\nrequired:\n  rules: [nope]\n"),
        ("skills/a1/SKILL.md", "no header\n"),
        ("skills/a2/SKILL.md", "---\nname: other\ndescription: x\n---\nsee https://evil.example/x and http://gitea.example/ok\n"),
        ("skills/gerrit-review/SKILL.md", "---\nname: gerrit-review\ndescription: dup\n---\nx\n"),
        ("agents/bot.md", "---\nname: bot\ndescription: b\nskills: [nope, a2]\n---\nhi\n"),
        ("mcp/m.yaml", "command: npx\nargs: [git+https://gitea.example/x.git]\n"),
        ("mcp/m2.yaml", "command: uvx\nargs: [--index-url, \"https://PyPI.corp.example/simple\", srv]\n"),
        ("mcp/Bad_N.yaml", "type: weird\n"),
        ("mcp/m3.yaml", "command: npx\nargs: [-y, 'pkg@^1', --api-key, AbC123xyzQ]\nenv:\n  API_TOKEN: ghp_abcdefgh12345678\n  HOME_DIR: ${HOME}/x\nnot_secret: [args[4]]\n"),
        ("rules/empty.md", ""),
        (".gitmodules", "x\n"),
        ("skills/a2/bin.dat", "\0\u{1}\u{2}"),
        ("rules/pw.md", "has SecretWord in it\nand https://other.example/y\n"),
    ] {
        t.w(&ck.join(f), x);
    }
    let pw = conf.join("private-words.txt");
    t.w(&pw, "secretword\n");
    let cks = s(&ck);
    go(t, "check DIR, many problems", &["check", &cks]);
    // (mcp/*.yaml read without awk, by kit-rs.exe itself)
    let o = t.kit(&["check", &cks]);
    t.check("kit-rs's own: check DIR with mcp/*.yaml", o.rc != 3, &[&o]);
    t.cd(&ck);
    go(t, "check (here)", &["check"]);
    t.cd(&cwd);
    go(t, "check, the sources", &["check"]);
    go(t, "check DIR --ci", &["check", &cks, "--ci"]);
    go(t, "check a missing folder", &["check", &s(&d.join("nope"))]);
    go(t, "check a relative folder", &["check", "ck"]);
    t.cd(&d);
    go(t, "check a relative folder (from its parent)", &["check", "ck"]);
    t.cd(&cwd);
    std::fs::remove_file(&pw).unwrap();
    // (the bytes: kit.ps1's and kit-rs.exe's redirected to files; a BOM, or words not UTF-8, would be in the gold)
    let cb = d.join("cb");
    t.w(&cb.join("kit.yaml"), "name: cb\ncontent_hosts: [gitea.example]\n");
    t.w(&cb.join("skills/b1/SKILL.md"), "no header\n");
    t.w(&cb.join("rules/r.md"), "see https://evil.example/x\n");
    let bytes = |t: &mut Ctx, label: &str, args: &[&str]| {
        let o = t.kit2(args);
        t.gold(&format!("same bytes, redirected: {label}"), &shown(t, &o, ""));
    };
    bytes(t, "check a folder with problems", &["check", &s(&cb)]);
    bytes(t, "check a folder without problems", &["check", &s(&d.join("third-party"))]);
    bytes(t, "agent: no such agent", &["agent", "nope", "add", "skill", "x"]);
    bytes(t, "describe --todo", &["describe", "--todo"]);
    bytes(t, "push --status", &["push", "--status"]);

    // ---------- agent ----------
    let g = team.join("agents/gerrit.md");
    let g0 = t.read(&g);
    for (label, args) in [
        ("agent add skill (written)", &["agent", "gerrit", "add", "skill", "gerrit-workflow"][..]),
        ("agent rm skill", &["agent", "gerrit", "rm", "skill", "gerrit-review"]),
        ("agent add skill: one it has", &["agent", "gerrit", "add", "skill", "gerrit-review"]),
        ("agent rm skill: one it has not", &["agent", "gerrit", "rm", "skill", "nope"]),
        ("agent add skill: none in the sources", &["agent", "gerrit", "add", "skill", "nope"]),
        ("agent add: a bad kind", &["agent", "gerrit", "add", "thing", "x"]),
        ("agent: no such agent", &["agent", "nope", "add", "skill", "x"]),
        ("agent: usage", &["agent", "gerrit", "add"]),
        ("agent: no header", &["agent", "gerrit", "add", "skill", "gerrit-workflow"]),
        ("agent delete (git rm or not)", &["agent", "gerrit", "delete"]),
        ("agent delete: bad name", &["agent", "Bad_N", "delete"]),
    ] {
        t.w(&g, if label == "agent: no header" { "just text\n" } else { &g0 });
        let o = t.kit2(args);
        let after = if g.exists() { t.read(&g) } else { "gone".into() };
        same(t, label, &o, &after);
    }
    t.w(&g, &g0);

    // ---------- describe ----------
    let dz = d.join("third-party/descriptions-zh.txt");
    for (label, args) in [
        ("describe --todo", &["describe", "--todo"][..]),
        ("describe (written)", &["describe", "skill", "gerrit-workflow", "上游\t的\n說明"]),
        ("describe: none", &["describe", "skill", "nope", "x"]),
        ("describe: no text", &["describe", "skill", "gerrit-workflow"]),
        ("describe: usage", &["describe"]),
        ("describe --todo --json", &["describe", "--todo", "--json"]),
    ] {
        let _ = std::fs::remove_file(&dz);
        let o = t.kit2(args);
        let after = t.read(&dz);
        same(t, label, &o, &after);
    }

    // ---------- new ----------
    let nw = d.join("nw");
    t.w(&nw.join("kit.yaml"), "name: nw\n");
    let st = conf.join("state.tsv");
    let fresh = |t: &mut Ctx| {
        for k in ["skills", "mcp", "rules", "agents"] {
            let _ = std::fs::remove_dir_all(nw.join(k));
        }
        let keep: Vec<String> = t.read(&st).lines().filter(|l| !l.is_empty() && !l.starts_with("from\t")).map(String::from).collect();
        t.w(&st, &keep.join("\n"));
    };
    t.cd(&nw);
    let fr = d.join("fr");
    t.w(&fr.join("SKILL.md"), "---\nname: zz\ndescription: from\n---\nrun scripts/a.sh\n");
    t.w(&fr.join("scripts/a.sh"), "echo\n");
    t.w(&fr.join("README.md"), "r\n");
    t.w(&d.join("r.md"), "# r\nrule\n");
    let (frs, nofr, rmd) = (s(&fr), s(&d.join("nofr")), s(&d.join("r.md")));
    for (label, args) in [
        ("new skill", &["new", "skill", "zz"][..]),
        ("new rule", &["new", "rule", "zz"]),
        ("new mcp", &["new", "mcp", "zz"]),
        ("new agent", &["new", "agent", "zz"]),
        ("new: bad name", &["new", "skill", "Bad_N"]),
        ("new: a name a source has", &["new", "skill", "gerrit-review"]),
        ("new: usage", &["new"]),
        ("new --to nowhere", &["new", "skill", "zz", "--to", "nowhere"]),
        ("new --from", &["new", "skill", "zz", "--from", &frs]),
        ("new --from (relative)", &["new", "skill", "zz", "--from", "..\\fr"]),
        ("new --from: missing", &["new", "skill", "zz", "--from", &nofr]),
        ("new --from: a file for a rule", &["new", "rule", "zz", "--from", &rmd]),
    ] {
        fresh(t);
        let o = t.kit2(args);
        let after = files(t, &nw);
        same(t, label, &o, &after);
    }
    go(t, "new --to team (a source)", &["new", "skill", "gerrit-review", "--to", "team"]);
    t.cd(&cwd);

    // ---------- push --status ----------
    go(t, "push --status: none", &["push", "--status"]);
    go(t, "push --status --json: none", &["push", "--status", "--json"]);
    go(t, "push --to nowhere", &["push", "--to", "nowhere", "--dry-run"]);
    go(t, "push --status --bg", &["push", "--status", "--bg"]);
    go(t, "push --bg", &["push", "--bg"]);
    // the Stop hook's push --auto --bg: its words in push/auto.log
    let (log, stamp, old) = (conf.join("push/auto.log"), conf.join("push/auto.stamp"), conf.join("push/auto.log.old"));
    let rm = |v: &[&Path]| v.iter().for_each(|p| drop(std::fs::remove_file(p)));
    let plog = |t: &mut Ctx| -> String {
        if !log.exists() {
            return "none".into();
        }
        let l = t.read(&log);
        l.lines().map(|l| if super::win_same_d::like(l, "== §-§-§ §:§:§") { "== T\n".into() } else { format!("{l}\n") }).collect()
    };
    let bg = ["push", "--auto", "--bg"];
    rm(&[&stamp, &log]);
    let o = t.kit2(&bg);
    let a = plog(t);
    same(t, "push --auto --bg: auto.log", &o, &a);
    rm(&[&log]);
    let o = t.kit2(&bg);
    let a = plog(t);
    same(t, "push --auto --bg: throttled, in auto.log", &o, &a);
    rm(&[&stamp, &log]);
    let o = t.kit2(&["push", "--auto", "--bg", "--json"]);
    let a = plog(t);
    same(t, "push --auto --bg --json", &o, &a);
    rm(&[&stamp, &old]);
    t.w(&log, &"x".repeat(100001));
    let o = t.kit2(&bg);
    let a = format!("{}|{}", plog(t), std::fs::metadata(&old).map_or(0, |m| m.len()));
    same(t, "push --auto --bg: a log past 100 kB goes to auto.log.old", &o, &a);
    let o = t.kit(&bg);
    t.check("kit-rs's own: push --auto --bg", o.rc != 3, &[&o]);
    let ts = s(&team);
    go(t, "push --status --to a folder", &["push", "--status", "--to", &ts]);
    go(t, "push --status --to a folder\\", &["push", "--status", "--to", &format!("{ts}\\")]);

    // ---------- channel say --file ----------
    t.cd(&d);
    t.w(&d.join("f.txt"), "x\n");
    go(t, "channel say --file: missing", &["channel", "say", "qt", "hi", "--file", "nofile.txt"]);
    go(t, "channel say --file: a folder", &["channel", "say", "qt", "hi", "--file", "ck"]);
    t.cd(&cwd);

    // ---------- tab resume ----------
    go(t, "tab resume: usage", &["tab", "resume"]);
    go(t, "tab resume: no such tab", &["tab", "resume", "t77"]);
    go(t, "tab resume: --json no such tab", &["tab", "resume", "t77", "--json"]);
    bytes(t, "tab resume: --json no such tab (its JSON on stdout, the words on stderr, each in its order)", &["tab", "resume", "t77", "--json"]);
    go(t, "tab resume: far", &["tab", "resume", "m/t1"]);
}
