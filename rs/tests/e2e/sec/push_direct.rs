//! kit push with push: direct (kit.yaml): your own source, straight to every remote, no PR; a source set up through a link
//! (tests/sh/push-direct.sh, tests/ps/push-direct.ps1).
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};

/// a path as it is in kit's JSON
fn jesc(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"")
}
fn append(p: &Path, s: &str) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).create(true).open(p).unwrap();
    f.write_all(s.as_bytes()).unwrap();
}
#[cfg(unix)]
fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn chmod(_: &Path, _: u32) {}
/// the lines of git's output, blank ones left out, sorted, joined by a blank
fn sorted(s: &str) -> String {
    let mut l: Vec<&str> = s.lines().filter(|l| !l.is_empty()).collect();
    l.sort();
    l.join(" ")
}
/// LINK to TARGET: a symbolic link (Windows: a junction); false when it can't be made or followed (Windows' OpenSSH
/// RedirectionGuard refuses one a non-admin made)
fn link(t: &Ctx, l: &Path, target: &Path) -> bool {
    #[cfg(unix)]
    let made = std::os::unix::fs::symlink(target, l).is_ok();
    #[cfg(not(unix))]
    let made = t.run("cmd", &["/c", "mklink", "/J", &l.to_string_lossy(), &target.to_string_lossy()]).rc == 0;
    #[cfg(not(unix))]
    if !made {
        t.fail_one(&format!("mklink /J {}", l.display()));
    }
    let _ = t;
    made && l.join("work").join("kit.yaml").exists()
}

pub fn run(t: &mut Ctx) {
    let team = t.team();
    t.kit(&["init", &team]);
    t.w(&t.home().join(".config/agentkit/private-words.txt"), "# mine\nTopSecretName\n");
    // ---------- push: direct (kit.yaml): your own source, straight to every remote, no PR ----------
    let d = t.dir().join("pushdirect");
    let (dw, r1, r2) = (d.join("work"), d.join("one.git"), d.join("two.git"));
    let s = |p: &PathBuf| p.to_string_lossy().into_owned();
    let (dws, r1s, r2s) = (s(&dw), s(&r1), s(&r2));
    std::fs::create_dir_all(&d).unwrap();
    for x in [&r1s, &r2s] {
        t.git(&d, &["-c", "init.defaultBranch=main", "init", "-q", "--bare", x]);
    }
    t.git(&d, &["-c", "init.defaultBranch=main", "init", "-q", &dws]);
    t.w(&dw.join("kit.yaml"), "name: mine\npush: direct\nallowed_hosts: [gitea.example]\n");
    t.w(&dw.join("rules/mine.md"), "Mine.\n");
    for a in [
        &["config", "user.name", "tester"][..],
        &["config", "user.email", "me@home.example"],
        &["config", "core.autocrlf", "false"],
        &["add", "-A"],
        &["commit", "-qm", "init"],
        &["remote", "add", "one", r1s.as_str()],
        &["remote", "add", "two", r2s.as_str()],
        &["push", "-q", "one", "main"],
        &["push", "-q", "two", "main"],
        &["fetch", "-q", "one"],
        &["fetch", "-q", "two"],
    ] {
        t.git(&dw, a);
    }
    t.cd(&dw);
    let g = |t: &Ctx, a: &[&str]| t.git(&dw, a);
    let mine = dw.join("rules/mine.md");
    t.w(&mine, "Mine, changed.\n");
    t.w(&dw.join("notes.txt"), "not an item\n");
    let dh0 = g(t, &["rev-parse", "HEAD"]);
    t.w(&dw.join("kit.yaml"), "name: mine\n");
    let o = t.kit(&["push", "--dry-run"]);
    let h = g(t, &["rev-parse", "HEAD"]);
    t.check("push (pr, the default) without origin: stops and says to write push: direct", o.rc != 0 && o.has("沒有 origin") && o.has("push: direct") && h == dh0, &[&o, &h]);
    t.w(&dw.join("kit.yaml"), "name: mine\npush: maybe\n");
    let o = t.kit(&["check", "."]);
    t.check("check: push is pr or direct", o.rc != 0 && o.has("kit.yaml: push 只能是 pr 或 direct"), &[&o]);
    g(t, &["checkout", "-q", "--", "kit.yaml"]);
    g(t, &["config", "remote.one.pushurl", "https://evil.example/one.git"]);
    let o = t.kit(&["push", "--dry-run"]);
    t.check("push direct: a push URL to a host not allowed stops it", o.rc != 0 && o.has("evil.example 不在允許的主機清單"), &[&o]);
    g(t, &["config", "--unset", "remote.one.pushurl"]);
    let dsep = format!("{}{}", d.display(), std::path::MAIN_SEPARATOR);
    g(t, &["config", "url.https://evil.example/.pushInsteadOf", &dsep]);
    let o = t.kit(&["push", "--dry-run"]);
    t.check("push direct: pushInsteadOf to a host not allowed stops it", o.rc != 0 && o.has("evil.example 不在允許的主機清單"), &[&o]);
    g(t, &["config", "--remove-section", "url.https://evil.example/"]);
    g(t, &["config", "url.evil.example:.pushInsteadOf", &dsep]);
    let o = t.kit(&["push", "--dry-run"]);
    t.check("push direct: pushInsteadOf to host:path (no user@) is a host too", o.rc != 0 && o.has("evil.example 不在允許的主機清單"), &[&o]);
    g(t, &["config", "--remove-section", "url.evil.example:"]);
    if !t.win() {
        let o = t.kit_out(&["push", "--dry-run", "--json"]);
        let want = format!("{{\"source\": \"work\", \"dir\": \"{}\", \"push\": \"direct\", \"dry_run\": true, \"files\": [\"rules/mine.md\"], \"skipped\": [\"notes.txt\"], \"commit\": \"kit: update rule:mine\", \"branch\": \"main\", \"into\": null, \"remotes\": [\"one\", \"two\"], \"sent\": false, \"pr_url\": null, \"compare_url\": null}}", jesc(&dw));
        t.check("push direct --dry-run --json: the branch and every remote, no PR", o.rc == 0 && o.text() == want, &[&o, &want]);
    }
    let o = t.kit(&["push", "--dry-run"]);
    let (h, m1) = (g(t, &["rev-parse", "HEAD"]), t.git(&r1, &["rev-parse", "main"]));
    t.check(
        "push direct --dry-run: straight to the remotes, nothing sent",
        o.rc == 0 && o.has("push: direct") && o.has("one two") && o.has("rules/mine.md") && h == dh0 && m1 == dh0,
        &[&o, &h, &m1],
    );
    let o = t.kit(&["push"]);
    let (h, m1, m2, s1, b) = (g(t, &["rev-parse", "HEAD"]), t.git(&r1, &["rev-parse", "main"]), t.git(&r2, &["rev-parse", "main"]), g(t, &["log", "-1", "--format=%s"]), g(t, &["symbolic-ref", "--short", "HEAD"]));
    t.check("push direct: commit on main, pushed to every remote", o.rc == 0 && m1 == h && m2 == h && s1 == "kit: update rule:mine" && b == "main", &[&o, &h, &m1, &m2, &s1, &b]);
    let (n, st) = (g(t, &["show", "--name-only", "--format=", "HEAD"]), g(t, &["status", "--porcelain"]));
    t.check("push direct: only the item is committed", sorted(&n) == "rules/mine.md" && st == "?? notes.txt", &[&n, &st]);
    g(t, &["commit", "-q", "--allow-empty", "-m", "unpushed"]);
    t.w(&mine, "Mine, again.\n");
    let dh1 = g(t, &["rev-parse", "HEAD"]);
    let o = t.kit(&["push"]);
    let (h, m1, h1) = (g(t, &["rev-parse", "HEAD"]), t.git(&r1, &["rev-parse", "main"]), g(t, &["rev-parse", "HEAD~1"]));
    t.check("push direct: a commit not on a remote yet stops it, nothing committed", o.rc != 0 && o.has("還沒推到 one") && h == dh1 && m1 == h1, &[&o, &h, &m1]);
    g(t, &["reset", "-q", "--soft", "HEAD~1"]);
    let r3 = d.join("three.git");
    t.git(&d, &["-c", "init.defaultBranch=main", "init", "-q", "--bare", &s(&r3)]);
    g(t, &["remote", "add", "three", &s(&r3)]);
    let o = t.kit(&["push"]);
    let (h, m1) = (g(t, &["rev-parse", "HEAD"]), t.git(&r1, &["rev-parse", "main"]));
    t.check("push direct: a remote without this branch stops it", o.rc != 0 && o.has("three 上沒有 main") && h == m1, &[&o, &h, &m1]);
    if !t.win() {
        let o = t.kit_out(&["push", "--json"]);
        t.check(
            "push direct --json: error out_of_sync",
            o.rc != 0 && o.lines().any(|l| l.starts_with(r#"{"error": {"code": "out_of_sync", "message": "three 上沒有 main"#)),
            &[&o],
        );
    }
    g(t, &["remote", "remove", "three"]);
    let other = d.join("other");
    t.git(&d, &["clone", "-q", &r1s, &s(&other)]);
    t.git(&other, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "theirs"]);
    t.git(&other, &["push", "-q", "origin", "HEAD:main"]);
    let o = t.kit(&["push"]);
    let st = g(t, &["status", "--porcelain", "rules"]);
    t.check("push direct: new commits on a remote stop it (pull first)", o.rc != 0 && o.has("git pull one main") && st == " M rules/mine.md", &[&o, &st]);
    // (#1274) only behind, every remote at the same commit: brought on to it, then sent; --dry-run only says it
    t.git(&other, &["push", "-q", &s(&r2), "HEAD:main"]);
    let (h0, th) = (g(t, &["rev-parse", "HEAD"]), t.git(&other, &["rev-parse", "HEAD"]));
    let o = t.kit(&["push", "--dry-run"]);
    let h = g(t, &["rev-parse", "HEAD"]);
    t.check("push direct --dry-run (#1274): behind: says it would be brought on, nothing moved", o.rc == 0 && o.has("會先接上 one 的 1 個新 commit") && h == h0, &[&o, &h]);
    t.w(&other.join("rules/mine.md"), "Theirs.\n");
    t.git(&other, &["add", "-A"]);
    t.git(&other, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "theirs too"]);
    t.git(&other, &["push", "-q", "origin", "HEAD:main"]);
    t.git(&other, &["push", "-q", &s(&r2), "HEAD:main"]);
    let o = t.kit(&["push"]);
    let (h, now, m1) = (g(t, &["rev-parse", "HEAD"]), std::fs::read_to_string(&mine).unwrap_or_default(), t.git(&r1, &["rev-parse", "main"]));
    t.check(
        "push direct (#1274): the new commits changed the same file: stops and names it, the change here kept",
        o.rc != 0 && o.has("也改了你改過的 rules/mine.md") && h == h0 && now == "Mine, again.\n" && m1 == t.git(&other, &["rev-parse", "HEAD"]),
        &[&o, &h, &now],
    );
    // theirs(files): the other clone at th plus one commit of these, on both remotes
    let theirs = |t: &Ctx, fs: &[(&str, &str)]| {
        t.git(&other, &["reset", "-q", "--hard", &th]);
        for (f, x) in fs {
            t.w(&other.join(f), x);
        }
        if !fs.is_empty() {
            t.git(&other, &["add", "-A", "-f"]);
            t.git(&other, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "theirs too"]);
        }
        t.git(&other, &["push", "-q", "-f", "origin", "HEAD:main"]);
        t.git(&other, &["push", "-q", "-f", &s(&r2), "HEAD:main"]);
    };
    // a file git ignores here, in the new commits: kept (git merge writes over those unless told not to)
    t.w(&dw.join(".git/info/exclude"), "local.txt\n");
    t.w(&dw.join("local.txt"), "MINE\n");
    theirs(t, &[("local.txt", "theirs\n")]);
    let o = t.kit(&["push"]);
    let (h, now) = (g(t, &["rev-parse", "HEAD"]), t.read(&dw.join("local.txt")));
    t.check("push direct (#1274): a new commit has a file ignored here: stops, that file kept", o.rc != 0 && o.has("local.txt") && h == h0 && now.trim() == "MINE", &[&o, &h, &now]);
    let _ = std::fs::remove_file(dw.join("local.txt"));
    // the new commits change how this source is sent: not sent the old way
    theirs(t, &[("kit.yaml", "name: mine\npush: pr\n")]);
    let o = t.kit(&["push"]);
    let (now, m1) = (t.read(&mine), t.git(&r1, &["rev-parse", "main"]));
    t.check(
        "push direct (#1274): the new commits say push: pr: not pushed straight, the change here kept",
        o.rc != 0 && o.has("不再直接推") && now == "Mine, again.\n" && m1 == t.git(&other, &["rev-parse", "HEAD"]),
        &[&o, &now, &m1],
    );
    g(t, &["reset", "-q", "--soft", &h0]);
    g(t, &["checkout", "-q", &h0, "--", "kit.yaml"]);
    theirs(t, &[]);
    let o = t.kit(&["push"]);
    let (h, up, m1, m2, n) = (g(t, &["rev-parse", "HEAD"]), g(t, &["rev-parse", "HEAD~1"]), t.git(&r1, &["rev-parse", "main"]), t.git(&r2, &["rev-parse", "main"]), g(t, &["show", "--name-only", "--format=", "HEAD"]));
    t.check(
        "push direct (#1274): only behind: brought on and sent, no git pull by hand",
        o.rc == 0 && o.has("先接上了 one 的 1 個新 commit") && up == th && m1 == h && m2 == h && n == "rules/mine.md",
        &[&o, &h, &up, &m1, &m2, &n],
    );
    t.w(&mine, "Mine, a third time.\n");
    // kit.yaml goes along only when all that changed in it is collect_sources (kit collect --allow)
    let ky = dw.join("kit.yaml");
    append(&ky, "collect_sources: [example.com/a/b]\n");
    let o = t.kit(&["push"]);
    let (n, h, m1) = (g(t, &["show", "--name-only", "--format=", "HEAD"]), g(t, &["rev-parse", "HEAD"]), t.git(&r1, &["rev-parse", "main"]));
    t.check("push direct: kit.yaml with only collect_sources changed goes along", o.rc == 0 && sorted(&n) == "kit.yaml rules/mine.md" && m1 == h, &[&o, &n, &m1]);
    t.w(&mine, "Mine, once more.\n");
    append(&ky, "maintainers: [me]\n");
    let o = t.kit(&["push"]);
    let n = g(t, &["show", "--name-only", "--format=", "HEAD"]);
    t.check("push direct: kit.yaml with other changes stays behind", o.rc == 0 && sorted(&n) == "rules/mine.md" && o.has("不會送：kit.yaml"), &[&o, &n]);
    g(t, &["checkout", "-q", "--", "kit.yaml"]);
    // a commit hook says no: git's words are shown, and nothing is left staged
    let hk = dw.join(".git/hooks/pre-commit");
    t.w(&hk, "#!/bin/sh\necho \"hook: no thanks\" >&2\nexit 1\n");
    chmod(&hk, 0o755);
    t.w(&mine, "Mine, blocked.\n");
    let h0 = g(t, &["rev-parse", "HEAD"]);
    let o = t.kit(&["push"]);
    let (h, c, st) = (g(t, &["rev-parse", "HEAD"]), g(t, &["diff", "--cached", "--name-only"]), g(t, &["status", "--porcelain", "rules"]));
    t.check(
        "push direct: a commit hook refusing: its words shown, nothing committed or left staged",
        o.rc != 0 && o.has("hook: no thanks") && h == h0 && c.is_empty() && st == " M rules/mine.md",
        &[&o, &h, &c, &st],
    );
    let _ = std::fs::remove_file(&hk);
    if !t.win() {
        g(t, &["checkout", "-q", "--", "rules/mine.md"]);
        // only the Chinese descriptions changed: the commit still says what it sends
        let ho = g(t, &["hash-object", "rules/mine.md"]);
        t.w(&dw.join("descriptions-zh.txt"), format!("rule:mine\t{}\t我的\n", &ho[..12.min(ho.len())]));
        let o = t.kit_out(&["push", "--dry-run", "--json"]);
        t.check("push direct: only descriptions-zh.txt: the commit names it", o.has(r#""commit": "kit: add descriptions-zh.txt""#), &[&o]);
        t.kit(&["push"]);
        // a deletion you already staged (git rm) goes along
        t.w(&dw.join("rules/other.md"), "Other.\n");
        g(t, &["rm", "-q", "rules/mine.md"]); // (other first: git rm takes the folder with its last file)
        let o = t.kit(&["push"]);
        let (s1, st, h, m1) = (g(t, &["log", "-1", "--format=%s"]), g(t, &["status", "--porcelain", "rules"]), g(t, &["rev-parse", "HEAD"]), t.git(&r1, &["rev-parse", "main"]));
        t.check(
            "push direct: a deletion already staged (git rm) goes along",
            o.rc == 0 && s1 == "kit: add rule:other; remove rule:mine" && st.is_empty() && m1 == h,
            &[&o, &s1, &st, &m1, &h],
        );
        t.w(&mine, "Mine, back.\n"); // (a change waiting, for what follows)
    }

    // ---------- a source set up through a link (on macOS /tmp is really /private/tmp; Windows: a junction): still one source ----------
    let lk = t.dir().join("pd-link");
    if !link(t, &lk, &d) {
        t.skip("a source through a link (a junction made here cannot be followed: RedirectionGuard)");
        let dd = t.dir();
        return t.cd(dd);
    }
    t.set_home("home-linked");
    let lw = lk.join("work");
    let lws = s(&lw);
    let dwp = if t.win() { dw.clone() } else { dw.canonicalize().unwrap() };
    let (dwps, dwj) = (s(&dwp), jesc(&dwp));
    let (lm, ls) = (t.home().join(".config/agentkit/machine.yaml"), t.home().join(".config/agentkit/state.tsv"));
    let o = t.kit(&["init", &lws]);
    let m = t.read(&lm);
    t.check("init through a link: the source is kept with links resolved", o.rc == 0 && m.lines().any(|l| l == format!("  - {dwps}")), &[&o, &m]);
    t.cd(&lw);
    let o = t.kit_out(&["push", "--dry-run", "--json"]);
    t.check(
        "init through a link, push in the link: one source, not two",
        o.rc == 0 && o.has(&format!("{{\"source\": \"work\", \"dir\": \"{dwj}\", \"push\": \"direct\", \"dry_run\": true, \"files\": [\"rules/mine.md\"], ")),
        &[&o],
    );
    let dd = t.dir();
    t.cd(&dd);
    let o = t.kit_out(&["push", "--to", &lws, "--dry-run", "--json"]);
    t.check("push --to a folder through a link: the same one source", o.rc == 0 && o.has(&format!("\"dir\": \"{dwj}\", ")), &[&o]);
    t.cd(&lw);
    let o = t.kit(&["check"]);
    t.check("check in a source opened through a link: no name twice", o.rc == 0 && o.has("沒問題（1 個來源）"), &[&o]);
    // upgrading: kit before 0.3.0 kept the folder as typed (the link)
    let m: String = t.read(&lm).lines().map(|l| if l == format!("  - {dwps}") { format!("  - {lws}\n") } else { format!("{l}\n") }).collect();
    t.w(&lm, m);
    t.cd(&dw);
    let o = t.kit_out(&["push", "--dry-run", "--json"]);
    let m = t.read(&lm);
    t.check(
        "upgrade: a source kept as a link still counts once",
        m.lines().any(|l| l == format!("  - {lws}")) && o.rc == 0 && o.has(&format!("\"dir\": \"{dwj}\", ")),
        &[&o, &m],
    );
    t.cd(&lw);
    let o = t.kit(&["check"]);
    t.check("upgrade: check with a source kept as a link: no name twice", o.rc == 0 && o.has("沒問題（1 個來源）"), &[&o]);
    t.cd(&dw);
    let lmd = t.dir().join("linked.md");
    t.w(&lmd, "Linked.\n");
    t.kit(&["new", "rule", "linked", "--from", &s(&lmd), "--to", &lws]);
    let st = t.read(&ls);
    t.check(
        "kit new --from through a link: remembered under the folder with links resolved",
        st.lines().any(|l| l.starts_with(&format!("from\trule:linked@{dwps}\t"))),
        &[&st],
    );
    let (p, l) = (format!("rule:linked@{dwps}"), format!("rule:linked@{lws}"));
    let st: String = st
        .lines()
        .map(|x| {
            let mut f: Vec<&str> = x.split('\t').collect();
            if f.len() > 1 && f[0] == "from" && f[1] == p {
                f[1] = &l;
            }
            f.join("\t") + "\n"
        })
        .collect();
    t.w(&ls, st);
    t.w(&lmd, "Linked, newer.\n");
    let o = t.kit(&["update", "rule", "linked", "--from", &s(&lmd), "--to", &lws]);
    let (st, r) = (t.read(&ls), t.read(&dw.join("rules/linked.md")));
    t.check(
        "upgrade: kit update finds what kit new remembered under the link",
        st.lines().any(|x| x.starts_with(&format!("from\trule:linked@{lws}\t"))) && o.rc == 0 && r.contains("Linked, newer"),
        &[&o, &st, &r],
    );
    let _ = std::fs::remove_file(dw.join("rules/linked.md"));
    t.cd(&dd);
}
