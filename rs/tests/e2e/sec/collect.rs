//! kit collect, kit outdated: other people's skills, a local git repo playing the author (tests/sh/collect.sh,
//! tests/ps/collect.ps1). Linux and macOS take collect.sh's steps, Windows collect.ps1's; the ones both have are written once.
use crate::ctx::{Ctx, Out};
use std::path::Path;

/// a folder's file:// URL (collect.ps1's FileUrl: file:///C:/x on Windows)
fn furl(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    if s.starts_with('/') { format!("file://{s}") } else { format!("file:///{s}") }
}
/// a git repo of DIR's files, one commit (its author fixed)
fn repo(t: &Ctx, d: &Path, msg: &str) {
    t.git(d, &["init", "-q"]);
    t.git_commit(d, msg);
}
/// the fields of third_party.lock's line for NAME (none: empty)
fn lock_line(t: &Ctx, co: &Path, name: &str) -> Vec<String> {
    let l = t.read(&co.join("third_party.lock"));
    let p = format!("{name}\t");
    l.lines().find(|x| x.starts_with(&p)).map(|x| x.split('\t').map(String::from).collect()).unwrap_or_default()
}
/// a line of S has A and, after it, B (grep "A.*B")
fn line_ab(s: &str, a: &str, b: &str) -> bool {
    s.lines().any(|l| l.find(a).is_some_and(|i| l[i + a.len()..].contains(b)))
}
/// every file under D (its path and bytes), in name order: what a step must leave as it was
fn snap(d: &Path) -> String {
    let mut v = Vec::new();
    let mut st = vec![d.to_path_buf()];
    while let Some(x) = st.pop() {
        for e in std::fs::read_dir(&x).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                st.push(p);
            } else {
                v.push(format!("{} {:?}", p.display(), std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    v.sort();
    v.join("\n")
}
/// kit-rs's JSON: its leaves, "key TAB key…" to the value (a string without its quotes, \" and \\ as one character)
fn leaves(s: &str) -> std::collections::BTreeMap<String, String> {
    let Ok(d) = kit_rs::json::Doc::parse(s.as_bytes()) else { return Default::default() };
    let l = String::from_utf8_lossy(&d.leaves()).into_owned();
    l.lines()
        .filter_map(|x| x.rsplit_once('\t'))
        .map(|(k, v)| {
            let v = match v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
                Some(x) => x.replace("\\\"", "\"").replace("\\\\", "\\"), // shortcut: no other escapes here; \u… left as it is
                None => v.to_string(),
            };
            (k.to_string(), v)
        })
        .collect()
}
fn is_json(s: &str) -> bool {
    kit_rs::json::Doc::parse(s.as_bytes()).is_ok()
}
#[cfg(unix)]
fn symlink(to: &Path, at: &Path) -> bool {
    std::os::unix::fs::symlink(to, at).is_ok()
}
#[cfg(windows)]
fn symlink(to: &Path, at: &Path) -> bool {
    std::os::windows::fs::symlink_file(to, at).is_ok()
}

pub fn run(t: &mut Ctx) {
    let d = t.dir();
    let (up, co, nl) = (d.join("upstream"), d.join("collector"), d.join("nolic"));
    let f = up.join("skills/foo");
    t.w(&f.join("SKILL.md"), "---\nname: foo\ndescription: >-\n  Upstream foo.\n---\nfoo v1\n");
    t.w(&f.join("scripts/run.sh"), "echo hi\n");
    t.w(&f.join(".github/ci.yml"), "x\n");
    t.w(&f.join("logo.png"), [0u8, 1]);
    let have_link = symlink(Path::new("SKILL.md"), &f.join("link.md"));
    t.w(&up.join("LICENSE"), "MIT License\n\nPermission is hereby granted, free of charge, ...\n");
    repo(t, &up, "v1");
    t.w(&nl.join("skills/bar/SKILL.md"), "---\nname: bar\ndescription: b\n---\nb\n");
    repo(t, &nl, "x");
    t.w(&co.join("kit.yaml"), format!("name: collector\ncollect_sources: [{}, {}]\n", furl(&up), furl(&nl)));
    t.cd(&co);
    let s = |p: &str| co.join(p);

    let o = t.kit(&["collect", &furl(&up), "--path", "skills/foo"]);
    t.check(
        "collect copies the skill with the repo's LICENSE",
        o.rc == 0 && s("skills/foo/SKILL.md").is_file() && t.read(&s("skills/foo/LICENSE")).contains("MIT License") && s("skills/foo/scripts/run.sh").is_file(),
        &[&o],
    );
    t.check(
        "collect skips binaries, links and dot folders",
        !s("skills/foo/logo.png").exists() && std::fs::symlink_metadata(s("skills/foo/link.md")).is_err() && !s("skills/foo/.github").exists(),
        &[&o],
    );
    t.check("collect points at files that run", o.has("會執行的檔案") && o.has("scripts/run.sh"), &[&o]);
    let v1 = t.git(&up, &["rev-parse", "HEAD"]);
    let lk = lock_line(t, &co, "foo");
    let lock = t.read(&s("third_party.lock"));
    t.check(
        "third_party.lock records author, commit, license",
        lk.len() >= 6 && lk[1] == furl(&up) && lk[2] == "skills/foo" && lk[4] == v1 && lk[5] == "MIT",
        &[&lock],
    );
    let ud = t.git(&up, &["log", "-1", "--format=%cd", "--date=short"]);
    t.check(
        "third_party.lock: the upstream commit's own date (column 9; column 8, skip, is - for a skill)",
        lk.len() == 9 && lk[7] == "-" && lk[8] == ud,
        &[&lock, &ud],
    );
    // a line from before kit 0.9.0 (7 columns): still read; kit collect --dates asks the author for that commit's date
    let lock7: String = lock
        .lines()
        .map(|l| if l.is_empty() || l.starts_with('#') { format!("{l}\n") } else { l.split('\t').take(7).collect::<Vec<_>>().join("\t") + "\n" })
        .collect();
    t.w(&s("third_party.lock"), &lock7);
    if !t.win() {
        let o = t.kit_out(&["outdated", "--json"]);
        t.check(
            "third_party.lock: an old line without the date still works",
            o.has(&format!("\"commit\": \"{v1}\", \"now\": \"{v1}\", \"state\": \"latest\"")),
            &[&o],
        );
    }
    let o = t.kit(&["collect", "--dates"]);
    let lk = lock_line(t, &co, "foo");
    t.check(
        "collect --dates: fills in the date from the author's repo",
        o.rc == 0 && lk.len() == 9 && lk[7] == "-" && lk[8] == ud && o.has("補了 1 個日期"),
        &[&o, &t.read(&s("third_party.lock"))],
    );
    let o = t.kit(&["collect", "--dates"]);
    t.check("collect --dates: nothing left to ask", o.has("補了 0 個日期"), &[&o]);
    t.w(&s("third_party.lock"), &lock7);
    let away = d.join("upstream.away");
    std::fs::rename(&up, &away).unwrap();
    let o = t.kit(&["collect", "--dates"]);
    std::fs::rename(&away, &up).unwrap();
    t.check(
        "collect --dates: an author gone: left empty, said so",
        lock_line(t, &co, "foo").len() == 7 && o.has("foo：問不到"),
        &[&o, &t.read(&s("third_party.lock"))],
    );
    let o = t.kit(&["collect", &furl(&d.join("elsewhere"))]);
    t.check("collect refuses authors not in collect_sources", o.rc != 0 && o.has("不在 collect_sources"), &[&o]);
    let o = t.kit(&["collect", &furl(&nl), "--path", "skills/bar"]);
    t.check("collect refuses a repo without a license", o.rc != 0 && o.has("沒有 LICENSE") && !s("skills/bar").exists(), &[&o]);
    t.w(&s("skills/own/SKILL.md"), "---\nname: own\ndescription: mine\n---\nmine\n");
    let o = t.kit(&["collect", &furl(&up), "--path", "skills/foo", "--name", "own"]);
    t.check("collect will not replace your own skill without --force", o.rc != 0 && t.read(&s("skills/own/SKILL.md")).contains("mine"), &[&o]);
    let _ = std::fs::remove_dir_all(s("skills/own"));
    let o = t.kit(&["outdated"]);
    t.check("outdated: up to date", o.has("foo：最新"), &[&o]);
    t.w(&up.join("NOTES.md"), "notes\n");
    t.git_commit(&up, "notes");
    let o = t.kit(&["outdated"]);
    t.check("outdated: a commit elsewhere in the author's repo is not a new foo", o.has("foo：最新（原作者改的是 repo 裡別的地方"), &[&o]);
    let o = t.kit_out(&["outdated", "--json"]);
    let head = t.git(&up, &["rev-parse", "HEAD"]);
    t.check(
        "outdated --json: the same, latest (now: the author's commit)",
        o.has(&format!("\"commit\": \"{v1}\", \"now\": \"{head}\", \"state\": \"latest\"")),
        &[&o],
    );
    let lic0 = t.read(&up.join("LICENSE"));
    t.w(&up.join("LICENSE"), "MIT, changed\n");
    t.git_commit(&up, "license");
    let o = t.kit(&["outdated"]);
    t.check("outdated: the author's license changed: a new version", o.has("foo：有新版本"), &[&o]);
    t.w(&up.join("LICENSE"), &lic0);
    t.git_commit(&up, "license back");
    t.w(&f.join("SKILL.md"), t.read(&f.join("SKILL.md")) + "foo v2\n");
    t.git_commit(&up, "v2");
    let o = t.kit(&["outdated"]);
    t.check("outdated: new version upstream", o.has("foo：有新版本") && o.has("kit collect foo"), &[&o]);
    let o = t.kit2(&["outdated", "--json"]);
    let head = t.git(&up, &["rev-parse", "HEAD"]);
    t.check(
        if t.win() { "outdated --json: foo new, both commits" } else { "outdated --json: valid JSON, foo new, both commits, nothing on stderr" },
        o.rc == 0
            && is_json(&o.out)
            && o.err.is_empty()
            && o.out.contains(&format!(
                "\"name\": \"foo\", \"url\": \"{}\", \"path\": \"skills/foo\", \"ref\": \"\", \"commit\": \"{v1}\", \"now\": \"{head}\", \"state\": \"new\"",
                furl(&up)
            ))
            && o.out.contains("\"source\": \"collector\""),
        &[&o],
    );
    std::fs::rename(&up, &away).unwrap();
    let o = t.kit_out(&["outdated", "--json"]);
    std::fs::rename(&away, &up).unwrap();
    t.check("outdated --json: an author gone is unreachable", o.has("\"now\": \"\", \"state\": \"unreachable\""), &[&o]);
    let o = t.kit2(&["outdated", "--diff", "foo", "--json"]);
    t.check(
        "outdated --diff --json: the commit that changed foo (not the ones elsewhere), its file with +/- lines",
        o.rc == 0
            && is_json(&o.out)
            && o.err.is_empty()
            && o.out.contains("\"subject\": \"v2\"")
            && !o.out.contains("\"subject\": \"notes\"")
            && o.out.contains("{\"path\": \"SKILL.md\", \"status\": \"M\", \"added\": 1, \"removed\": 0}")
            && o.out.contains("\"license\": false"),
        &[&o],
    );
    let o = t.kit_out(&["outdated", "--diff", "foo", "--file", "SKILL.md", "--json"]);
    t.check("outdated --diff --file: that file's diff", o.has("+foo v2") && o.has("\"diff_cut\": false"), &[&o]);
    let o = t.kit_out(&["outdated", "--diff", "nope", "--json"]);
    t.check("outdated --diff: a name never collected: not_found", o.rc != 0 && o.has("\"code\": \"not_found\""), &[&o]);
    // the lock is the source's (a PR may change it): a commit starting with - (an option to git fetch, diff), a host not in
    // allowed_hosts: kit outdated asks git nothing about that line (said; --json: skipped; --diff: not_allowed)
    let (lock_keep, y_keep) = (t.read(&s("third_party.lock")), t.read(&s("kit.yaml")));
    t.w(&
        s("kit.yaml"),
        format!("name: collector\nallowed_hosts: [gitea.example]\ncollect_sources: [{}, {}, https://public-git.example/someone]\n", furl(&up), furl(&nl)),
    );
    let pwned = d.join("pwned-o");
    t.w(&
        s("third_party.lock"),
        format!(
            "{lock_keep}evil\t{}\tskills/foo\t-\t--output={}\tMIT\t2024-01-01\t-\t-\nfar\thttps://public-git.example/someone/x\t.\t-\t{v1}\tMIT\t2024-01-01\t-\t-\n",
            furl(&up),
            pwned.display()
        ),
    );
    let o = t.kit(&["outdated"]);
    t.check(
        "outdated: a lock commit starting with -, a host not allowed: not asked (said)",
        o.has("evil：third_party.lock 的網址或 commit 不能用") && o.has("far：third_party.lock 的網址或 commit 不能用") && o.has("foo：") && !pwned.exists(),
        &[&o],
    );
    let o = t.kit_out(&["outdated", "--json"]);
    t.check(
        "outdated --json: those lines skipped",
        line_ab(o.text(), "\"name\": \"evil\"", "\"state\": \"skipped\"") && line_ab(o.text(), "\"name\": \"far\"", "\"state\": \"skipped\""),
        &[&o],
    );
    let o = t.kit_out(&["outdated", "--diff", "evil", "--file", "SKILL.md", "--json"]);
    t.check("outdated --diff: a lock commit starting with -: not_allowed, git not asked", o.rc != 0 && o.has("\"code\": \"not_allowed\"") && !pwned.exists(), &[&o]);
    t.w(&s("third_party.lock"), &lock_keep);
    t.w(&s("kit.yaml"), &y_keep);
    t.w(&s("skills/foo/SKILL.md"), t.read(&s("skills/foo/SKILL.md")) + "local edit\n");
    let o = t.kit(&["collect", "foo"]);
    let (sk, lock, head) = (t.read(&s("skills/foo/SKILL.md")), t.read(&s("third_party.lock")), t.git(&up, &["rev-parse", "HEAD"]));
    t.check(
        "collect <name> replaces the whole copy with the new version",
        o.rc == 0 && sk.contains("foo v2") && !sk.contains("local edit") && lock.contains(&head) && lock.lines().filter(|l| l.starts_with("foo")).count() == 1,
        &[&o, &sk, &lock],
    );
    t.git(&up, &["-c", "user.name=t", "-c", "user.email=t@t", "tag", "-a", "v1.0", "-m", "rel"]);
    t.w(&f.join("SKILL.md"), t.read(&f.join("SKILL.md")) + "foo v3\n");
    t.git_commit(&up, "v3");
    let o = t.kit(&["collect", "foo", "--ref", "v1.0"]);
    t.check("collect --ref takes a tag", o.rc == 0 && !t.read(&s("skills/foo/SKILL.md")).contains("foo v3"), &[&o]);
    let o = t.kit(&["outdated"]);
    t.check("outdated follows the tag, not the branch", o.has("foo：最新"), &[&o]);
    let o = t.kit_out(&["outdated", "--json"]);
    t.check("outdated --json: the tag, latest", line_ab(o.text(), "\"ref\": \"v1.0\"", "\"state\": \"latest\""), &[&o]);
    t.w(&s("kit.yaml"), t.read(&s("kit.yaml")) + "maintainers: [someone-else]\n");
    let o = t.kit(&["collect", "foo"]);
    t.check("only maintainers may collect", o.rc != 0 && o.has("維護者"), &[&o]);
    let o = t.kit(&["outdated", "--json"]);
    t.check("outdated --json: not a maintainer, nothing listed (no error)", o.rc == 0 && o.has("\"skills\": []"), &[&o]);
    let y: String = t.read(&s("kit.yaml")).lines().filter(|l| !l.starts_with("maintainers:")).map(|l| format!("{l}\n")).collect();
    t.w(&s("kit.yaml"), y);

    // no --path: the only SKILL.md in the repo; several: kit lists them; --look says it all as JSON without writing anything
    let (u2, u1) = (d.join("up-two"), d.join("up-one"));
    for x in ["a", "b", ".hidden/c", "node_modules/d"] {
        let n = x.rsplit('/').next().unwrap();
        t.w(&u2.join(x).join("SKILL.md"), format!("---\nname: {n}\ndescription: say \"{n}\" now\n---\nx\n"));
    }
    t.w(&u2.join("a/run.sh"), "echo\n");
    t.w(&u2.join("LICENSE"), t.read(&up.join("LICENSE")));
    repo(t, &u2, "x");
    t.w(&u1.join("deep/one/SKILL.md"), "---\nname: one\ndescription: o\n---\nx\n");
    t.w(&u1.join("LICENSE"), t.read(&up.join("LICENSE")));
    repo(t, &u1, "x");
    t.w(&s("kit.yaml"), format!("name: collector\ncollect_sources: [{}, {}]\n", furl(&u2), furl(&u1)));
    let _ = std::fs::remove_dir_all(s("skills/foo"));
    let _ = std::fs::remove_file(s("third_party.lock"));
    let o = t.kit(&["collect", &furl(&u1)]);
    let lock = t.read(&s("third_party.lock"));
    t.check(
        "collect without --path finds the only SKILL.md",
        o.rc == 0 && s("skills/one/SKILL.md").is_file() && lock.lines().any(|l| l.starts_with("one\t") && l.contains("\tdeep/one\t")),
        &[&o, &lock],
    );
    let o = t.kit(&["collect", &furl(&u2)]);
    t.check(
        "collect without --path, several skills: lists them, collects nothing",
        o.rc != 0 && o.lines().any(|l| l.ends_with("  a")) && o.lines().any(|l| l.ends_with("  b")) && !o.has("hidden") && !s("skills/a").exists(),
        &[&o],
    );
    let before = snap(&co);
    let o = t.kit_out(&["collect", &furl(&u2), "--look"]);
    let j = leaves(o.text());
    let g = |k: &str| j.get(k).cloned().unwrap_or_default();
    let mut sks = Vec::new();
    for i in 1.. {
        if !j.contains_key(&format!("skills\t{i}\tpath")) {
            break;
        }
        let f: Vec<String> = ["path", "name", "description", "license", "scripts", "exists"].iter().map(|k| g(&format!("skills\t{i}\t{k}"))).collect();
        sks.push(f.join(","));
    }
    let v = format!("{} {} {}", g("allowed"), g("can_allow"), sks.join(";"));
    t.check(
        "collect --look: every skill, as JSON",
        o.rc == 0 && v == "true false a,a,say \"a\" now,MIT,run.sh,;b,b,say \"b\" now,MIT,,",
        &[&o, &v],
    );
    t.check("collect --look writes nothing", before == snap(&co), &[&before]);
    if !t.win() {
        // the download --look made is kept: collecting one of its skills right after downloads nothing; a new commit upstream does
        let lk = t.read(&s("third_party.lock"));
        let o = t.kit(&["collect", &furl(&u2), "--path", "a"]);
        let cache = t.home().join(".config/agentkit/cache/collect");
        let kept = std::fs::read_dir(&cache).into_iter().flatten().flatten().any(|e| e.path().join("repo").is_dir());
        t.check(
            "collect after --look: the kept download, nothing downloaded again",
            o.rc == 0 && s("skills/a/SKILL.md").is_file() && !o.has("下載") && kept,
            &[&o],
        );
        t.w(&u2.join("NEWS"), "news\n");
        t.git_commit(&u2, "news");
        let o = t.kit(&["collect", &furl(&u2), "--path", "a"]);
        let h2 = t.git(&u2, &["rev-parse", "HEAD"]);
        let lock = t.read(&s("third_party.lock"));
        t.check(
            "collect: a new commit upstream is downloaded (the kept one is not used)",
            o.rc == 0 && o.has("下載") && lock.lines().any(|l| l.starts_with("a\t") && l.contains(&format!("\t{h2}\t"))),
            &[&o, &lock],
        );
        let _ = std::fs::remove_dir_all(s("skills/a"));
        t.w(&s("third_party.lock"), lk);
    }
    let o = t.kit(&["collect", &furl(&up), "--look"]);
    t.check(
        "collect --look on an author not on the list of a team source (no --allow): says so, downloads nothing",
        o.rc != 0 && o.has("不在 collect_sources") && o.has("不下載") && !o.has("\"skills\""),
        &[&o],
    );
    if !t.win() {
        let o = t.kit_out(&["collect", &furl(&up), "--look"]);
        t.check(
            "collect --look: error not_allowed, only JSON on stdout",
            o.rc != 0 && o.text().starts_with("{\"error\": {\"code\": \"not_allowed\", \"message\": \"") && o.lines().next().is_some_and(|l| l.contains("不下載")) && o.lines().count() == 1,
            &[&o],
        );
    }
    let o = t.kit(&["collect", &furl(&up), "--path", "skills/foo", "--allow"]);
    t.check("collect --allow refused in a team source (no push: direct)", o.rc != 0 && o.has("push: direct") && !s("skills/foo").exists(), &[&o]);
    // your own source: --allow adds the author to collect_sources ([a, b] on one line, or - lines, or no list yet)
    // (allowed_hosts listed: a file:/// folder on this machine has no host, so it is not refused)
    t.w(&s("kit.yaml"), format!("name: collector\npush: direct\nallowed_hosts: [gitea.example]\ncollect_sources: [{}]   # authors\n", furl(&u2)));
    let o = t.kit_out(&["collect", &furl(&up), "--look"]);
    t.check("collect --look: your own source can add the author", o.json("can_allow") == "true", &[&o]);
    let o = t.kit(&["collect", &furl(&up)]);
    t.check("collect without --allow says how to add the author", o.rc != 0 && o.has("--allow"), &[&o]);
    let o = t.kit(&["collect", &furl(&up), "--allow"]);
    let id = furl(&up)["file://".len()..].to_string();
    let y = t.read(&s("kit.yaml"));
    t.check(
        "collect --allow: collected, the author added to the list on its line",
        o.rc == 0 && s("skills/foo/SKILL.md").is_file() && y.lines().any(|l| l == format!("collect_sources: [{}, {id}]   # authors", furl(&u2))),
        &[&o, &y],
    );
    let o = t.kit(&["collect", "foo"]);
    t.check("after --allow the author is on the list", o.rc == 0, &[&o]);
    t.w(&s("kit.yaml"), format!("name: collector\npush: direct\ncollect_sources:\n    - {}\n\n# more\nrecommended:\n  rules: []\n", furl(&u2)));
    let o = t.kit(&["collect", &furl(&u1), "--allow"]);
    let id1 = furl(&u1)["file://".len()..].to_string();
    let y = t.read(&s("kit.yaml"));
    let yl: Vec<&str> = y.lines().collect();
    t.check(
        "collect --allow: a - list gets a - line",
        o.rc == 0 && yl.get(3) == Some(&format!("    - {}", furl(&u2)).as_str()) && yl.get(4) == Some(&format!("    - {id1}").as_str()) && yl.contains(&"recommended:"),
        &[&o, &y],
    );
    t.w(&s("kit.yaml"), "name: collector\npush: direct");
    let _ = std::fs::remove_dir_all(s("skills/one"));
    let o = t.kit(&["collect", &furl(&u1), "--allow"]);
    let y = t.read(&s("kit.yaml"));
    t.check(
        "collect --allow: no list yet gets one",
        o.rc == 0 && y.lines().last() == Some(&format!("collect_sources: [{id1}]")) && y.lines().any(|l| l == "push: direct"),
        &[&o, &y],
    );
    if t.win() {
        // third_party.lock is the source's (a PR may change it): a URL or commit git would take for an option, a skip that leaves
        // the plugin's folder: refused before anything is downloaded or removed (here also \ first and a drive's :)
        let lh = "# third_party.lock - written by kit collect; name url path ref commit license date [skip] [upstream-date]";
        let s1 = t.git(&u1, &["rev-parse", "HEAD"]);
        let pw = d.join("pwned");
        t.w(&s("third_party.lock"), format!("{lh}\nbad\t--upload-pack=touch {}\t.\t-\t{s1}\tMIT\t2024-01-01\t-\t-\n", pw.display()));
        let o = t.kit(&["collect", "bad"]);
        t.check(
            "collect <name>: a lock URL starting with - refused, nothing run",
            o.rc != 0 && o.has("的網址 --upload-pack=touch") && o.has("不能以 - 開頭") && !pw.exists(),
            &[&o],
        );
        for sk in ["x,../../victim", ",x", "/etc", "\\x", "C:x"] {
            t.w(&s("third_party.lock"), format!("{lh}\nskp\t{}\t.\t-\t{s1}\tMIT\t2024-01-01\t{sk}\t-\n", furl(&u1)));
            let o = t.kit(&["collect", "skp"]);
            t.check(
                &format!("collect <name>: a lock skip {sk} refused (nothing collected)"),
                o.rc != 0 && o.has(&format!("的 skip（{sk}）不對")) && !s("plugins/skp").exists(),
                &[&o],
            );
        }
        let pw2 = d.join("pwned2");
        t.w(&s("third_party.lock"), format!("{lh}\ndd\t{}\t.\t-\t--upload-pack=touch {}\tMIT\t2024-01-01\t-\t-\n", furl(&u1), pw2.display()));
        let o = t.kit(&["collect", "--dates"]);
        t.check(
            "collect --dates: a lock commit starting with - not asked (not an option to git fetch)",
            o.rc == 0 && o.has("dd：問不到") && !pw2.exists(),
            &[&o],
        );
        let _ = std::fs::remove_file(s("third_party.lock"));
        // a LICENSE that is a link (to a file of this machine): not taken (no LICENSE: refused), the file never copied
        if have_link {
            let ll = d.join("licl");
            t.w(&ll.join("SKILL.md"), "---\nname: licl\ndescription: x\n---\nx\n");
            t.w(&d.join("secret-lic"), "MIT License\n\nPermission is hereby granted, free of charge, ...\n");
            symlink(&d.join("secret-lic"), &ll.join("LICENSE"));
            t.git(&ll, &["init", "-q"]);
            t.git(&ll, &["config", "core.symlinks", "true"]);
            t.git_commit(&ll, "v1");
            t.w(&s("kit.yaml"), format!("name: collector\npush: direct\ncollect_sources: [{}]\n", furl(&ll)));
            let o = t.kit(&["collect", &furl(&ll)]);
            t.check(
                "collect: a LICENSE that is a link is not taken (refused, nothing copied)",
                o.rc != 0 && o.has("沒有 LICENSE") && !s("skills/licl").exists(),
                &[&o],
            );
        }
    }
    // the host must be in allowed_hosts (the source's own list, else every source's): --look and collect never go elsewhere
    t.w(&s("kit.yaml"), "name: collector\npush: direct\nallowed_hosts: [gitea.example]\ncollect_sources: [https://public-git.example/someone]\n");
    let pg = "https://public-git.example/someone/skills";
    let o = t.kit(&["collect", pg, "--look"]);
    t.check(
        "collect --look: a host outside allowed_hosts is refused before anything is downloaded",
        o.rc != 0 && o.has("public-git.example 不在允許的主機清單") && !o.has("沒辦法下載"),
        &[&o],
    );
    if !t.win() {
        let o = t.kit_out(&["collect", pg, "--look"]);
        t.check("collect --look: error host_not_allowed", o.rc != 0 && o.text().starts_with("{\"error\": {\"code\": \"host_not_allowed\", "), &[&o]);
    }
    let o: Out = t.kit(&["collect", pg]);
    t.check(
        "collect: a host outside allowed_hosts is refused (the same list)",
        o.rc != 0 && o.has("public-git.example 不在允許的主機清單") && !o.has("沒辦法下載"),
        &[&o],
    );
}
