//! kit list --json's version, upstream, installed, held and loaded (kit api 1.14; tests/sh/versions.sh, tests/ps/versions.ps1).
//! Linux and macOS: versions.sh's steps (its python vj as pyjson's J::vj); Windows: versions.ps1's (kit's one-line items).
use crate::ctx::{Ctx, Out};
#[path = "../pyjson.rs"]
mod pyjson;
use pyjson::J;
use std::path::{Path, PathBuf};

/// git hash-object FILE (in DIR, as git -C DIR), its first 8
fn blob8(t: &Ctx, dir: &Path, f: &str, nofilter: bool) -> String {
    let a: Vec<&str> = if nofilter { vec!["hash-object", "--no-filters", "--", f] } else { vec!["hash-object", f] };
    t.git(dir, &a).chars().take(8).collect()
}
/// LINES as one file, its git blob's first 8 (printf ... | git hash-object --stdin)
fn listing8(t: &Ctx, lines: &str) -> String {
    let f = t.dir().join("vl");
    t.w(&f, lines);
    blob8(t, &t.dir(), &f.display().to_string(), true)
}
/// git add -A and a commit at WHEN (author and committer)
fn vc(t: &mut Ctx, vs: &Path, when: &str, msg: &str) {
    t.env("GIT_AUTHOR_DATE", when);
    t.env("GIT_COMMITTER_DATE", when);
    t.git_commit(vs, msg);
    t.unenv("GIT_AUTHOR_DATE");
    t.unenv("GIT_COMMITTER_DATE");
}
fn copy_dir(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() {
        let (s, d) = (e.path(), b.join(e.file_name()));
        if s.is_dir() {
            copy_dir(&s, &d);
        } else {
            std::fs::copy(&s, &d).unwrap();
        }
    }
}
fn lj(o: &Out) -> J {
    J::parse(o.text()).unwrap_or(J::Null)
}
/// Claude's folder name for a project (sed 's|[^A-Za-z0-9]|-|g')
fn proj(p: &Path) -> String {
    p.display().to_string().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}
fn num(s: &str) -> i64 {
    s.parse().unwrap_or(-1)
}

pub fn run(t: &mut Ctx) {
    let tt = t.dir();
    let vs = tt.join("versrc");
    // (Windows: no .codex here, else kit takes this machine for one with Codex)
    if !t.win() {
        std::fs::create_dir_all(tt.join("homev/.codex")).unwrap();
    }
    for d in ["versrc/rules", "versrc/skills/vs/sub", "versrc/skills/vt", "versrc/plugins/vp/.claude-plugin", "versrc/plugins/vp/skills/x", "vdir"] {
        std::fs::create_dir_all(tt.join(d)).unwrap();
    }
    if t.win() {
        return win(t, &vs);
    }
    t.set_home("homev");
    let hv = t.home();
    let vsd = vs.display().to_string();
    t.w(&vs.join("rules/vr.md"), "Be kind.\n");
    t.w(&vs.join("skills/vs/sub/a.txt"), "x\n");
    t.w(&vs.join("plugins/vp/.claude-plugin/plugin.json"), "{\"name\": \"vp\", \"description\": \"p\"}\n");
    t.w(&vs.join("plugins/vp/skills/x/SKILL.md"), "---\nname: x\ndescription: x\n---\nx\n");
    t.w(&vs.join("skills/vs/SKILL.md"), "---\nname: vs\ndescription: v\n---\nv1\n");
    t.w(&vs.join("skills/vt/SKILL.md"), "---\nname: vt\ndescription: t\n---\nt1\n");
    let (c1, c2) = (format!("{}1", "0".repeat(39)), format!("{}2", "0".repeat(39)));
    t.w(&vs.join("third_party.lock"), format!("# third_party.lock\nvs\tfile:///a/vs\tskills/vs\t-\t{c1}\tMIT\t2026-11-15\nvt\tfile:///a/vt\tskills/vt\t-\t{c2}\tMIT\t2026-11-16\t-\t2026-11-10\n"));
    t.git(&vs, &["init", "-q"]);
    vc(t, &vs, "2026-11-01T10:00:00Z", "first");
    t.w(&vs.join("rules/vr.md"), "Be kind, always.\n");
    vc(t, &vs, "2026-11-02T09:00:00Z", "rule a");
    t.w(&vs.join("rules/vr.md"), "Be kind, always!\n");
    vc(t, &vs, "2026-11-02T11:00:00Z", "rule b");
    t.kit(&["init", &format!("file://{vsd}")]);
    t.kit(&["add", "rule", "vr"]);
    t.kit(&["add", "skill", "vs", "vt"]);
    let cl = hv.join("agentkit/versrc");
    let o1 = t.kit_out(&["list", "--json"]);
    let j = lj(&o1);
    let rid = blob8(t, &vs, "rules/vr.md", false);
    let hb = |t: &Ctx, d: &Path, f: &str| t.git(d, &["hash-object", f]);
    let sid = listing8(t, &format!("{} SKILL.md\n{} sub/a.txt\n", hb(t, &vs, "skills/vs/SKILL.md"), hb(t, &vs, "skills/vs/sub/a.txt")));
    let head = t.git(&vs, &["rev-parse", "HEAD"]);
    t.check(
        "version: a rule's id is its file's blob, the last commit that changed it, n = how many that day",
        j.vj("rule", "vr", "version.id") == rid
            && j.vj("rule", "vr", "version.date") == "2026-11-02"
            && j.vj("rule", "vr", "version.n") == "2"
            && j.vj("rule", "vr", "version.message") == "rule b"
            && j.vj("rule", "vr", "version.commit") == head
            && j.vj("rule", "vr", "version.dirty") == "false",
        &[&o1, &rid],
    );
    let plid = listing8(t, &format!("{} .claude-plugin/plugin.json\n{} skills/x/SKILL.md\n", hb(t, &vs, "plugins/vp/.claude-plugin/plugin.json"), hb(t, &vs, "plugins/vp/skills/x/SKILL.md")));
    t.check("version: a plugin's id is the blob of its listing too", j.vj("plugin", "vp", "version.id") == plid && j.vj("plugin", "vp", "installed.claude") == "null", &[&o1, &plid]);
    t.check(
        "version: a skill's id is the blob of its listing (files sorted, blob and path); its own last commit",
        j.vj("skill", "vs", "version.id") == sid && j.vj("skill", "vs", "version.date") == "2026-11-01" && j.vj("skill", "vs", "version.n") == "1" && j.vj("skill", "vs", "version.message") == "first",
        &[&o1, &sid],
    );
    t.check(
        "upstream: a collected one: the author's commit, its date (an old lock line: null), when collected; held null",
        j.vj("skill", "vt", "upstream.commit") == c2
            && j.vj("skill", "vt", "upstream.date") == "2026-11-10"
            && j.vj("skill", "vt", "upstream.collected") == "2026-11-16"
            && j.vj("skill", "vs", "upstream.date") == "null"
            && j.vj("skill", "vs", "upstream.collected") == "2026-11-15"
            && j.vj("rule", "vr", "upstream") == "null"
            && j.vj("skill", "vs", "held") == "null"
            && o1.has("\"held\": null}"),
        &[&o1],
    );
    let st = t.read(&hv.join(".config/agentkit/state.tsv"));
    let pre = format!("ver\tclaude:skill:vs\t{sid} ");
    let st_ok = st.lines().any(|l| l.strip_prefix(&pre).is_some_and(|r| r.split_once(' ').is_some_and(|(n, _)| n.bytes().all(|c| c.is_ascii_digit()))));
    t.check(
        "installed: each tool that has it, the same id, a time; state.tsv keeps it",
        j.vj("skill", "vs", "installed.claude.id") == sid
            && j.vj("skill", "vs", "installed.codex.id") == sid
            && j.vj("rule", "vr", "installed.claude.id") == rid
            && j.vj("rule", "vr", "installed.codex.id") == rid
            && num(&j.vj("skill", "vs", "installed.claude.at")) > 1700000000
            && st_ok,
        &[&o1, &st],
    );
    // the same content elsewhere (a folder, not git; with .DS_Store and Python caches): the same ids, no date or commit
    let vcp = tt.join("vcopy");
    for d in ["rules", "skills", "plugins"] {
        copy_dir(&vs.join(d), &vcp.join(d));
    }
    t.w(&vcp.join("skills/vs/.DS_Store"), "");
    t.w(&vcp.join("skills/vs/sub/__pycache__/a.pyc"), "c\n");
    t.set_home("homev2");
    t.kit(&["init", &vcp.display().to_string()]);
    let o2 = t.kit_out(&["list", "--json"]);
    t.set_home("homev");
    let j2 = lj(&o2);
    t.check(
        "version: the same content in another source (not git, with .DS_Store and caches): the same ids, no date or commit",
        j2.vj("skill", "vs", "version.id") == sid
            && j2.vj("rule", "vr", "version.id") == rid
            && j2.vj("plugin", "vp", "version.id") == plid
            && j2.vj("rule", "vr", "version.date") == "null"
            && j2.vj("rule", "vr", "version.commit") == "null"
            && j2.vj("rule", "vr", "version.n") == "null",
        &[&o2],
    );
    // a change not committed in the clone: dirty, the id of the files now; nothing installed yet
    let sm = cl.join("skills/vs/SKILL.md");
    t.w(&sm, t.read(&sm) + "more\n");
    t.w(&cl.join("skills/vs/notes.md"), "n\n");
    let o3 = t.kit_out(&["list", "--json"]);
    let j3 = lj(&o3);
    let cv = cl.join("skills/vs");
    let did = listing8(t, &["SKILL.md", "notes.md", "sub/a.txt"].iter().map(|f| format!("{} {f}\n", hb(t, &cv, f))).collect::<String>());
    t.check("version: a change not committed, with a new file: the listing sorted by path (git lists new files first)", j3.vj("skill", "vs", "version.id") == did, &[&o3, &did]);
    t.check(
        "version: a change not committed: dirty, commit null, the files' id; installed still the old one",
        j3.vj("skill", "vs", "version.dirty") == "true"
            && j3.vj("skill", "vs", "version.commit") == "null"
            && j3.vj("skill", "vs", "version.id") != sid
            && j3.vj("skill", "vs", "installed.claude.id") == sid
            && j3.vj("skill", "vt", "version.dirty") == "false",
        &[&o3],
    );
    t.git(&cl, &["checkout", "-q", "--", "."]);
    let _ = std::fs::remove_file(cl.join("skills/vs/notes.md"));
    // the source changes: the latest is what kit sync fetched (origin), not the clone's files
    t.w(&vs.join("rules/vr.md"), "Be kind, really.\n");
    t.w(&vs.join("skills/vs/SKILL.md"), "---\nname: vs\ndescription: v\n---\nv2\n");
    t.w(&vs.join("skills/vt/SKILL.md"), "---\nname: vt\ndescription: t\n---\nt2\n");
    vc(t, &vs, "2026-11-03T10:00:00Z", "rule c");
    t.git(&cl, &["fetch", "-q"]);
    let o4 = t.kit_out(&["list", "--json"]);
    let j4 = lj(&o4);
    let rid2 = blob8(t, &vs, "rules/vr.md", false);
    t.check(
        "version: the latest is the remote branch kit sync fetched; the clone not pulled yet: installed is older",
        j4.vj("rule", "vr", "version.id") == rid2 && j4.vj("rule", "vr", "version.date") == "2026-11-03" && j4.vj("rule", "vr", "installed.claude.id") == rid && j4.vj("rule", "vr", "installed.codex.id") == rid,
        &[&o4, &rid2],
    );
    // loaded: an agent that started before kit sync changed them, one after (Claude: its session file and log)
    let vdir = tt.join("vdir");
    let vdirs = vdir.display().to_string();
    let pj = hv.join(".claude/projects").join(proj(&vdir));
    let vsess = |t: &Ctx, pid: u32, s: &str| {
        t.w(&hv.join(format!(".claude/sessions/{pid}.json")), format!("{{\"pid\":{pid},\"sessionId\":\"{s}\",\"cwd\":\"{vdirs}\"}}\n"));
        t.w(&pj.join(format!("{s}.jsonl")), "");
    };
    let sleep = || std::process::Command::new("sleep").arg("600").spawn().expect("sleep");
    let mut p1 = sleep();
    let (p1i, lg) = (p1.id(), pj.join("5e55-1.jsonl"));
    vsess(t, p1i, "5e55-1");
    let vline = |s: &str, d: &str| format!("{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"Base directory for this skill: /x/skills/{s}\\n\\nv1\"}}]}},\"isMeta\":true,\"timestamp\":\"2000-01-0{d}T00:00:00.000Z\"}}");
    t.w(&lg, vline("vs", "1") + "\n");
    std::thread::sleep(std::time::Duration::from_secs(2));
    let at0 = num(&j4.vj("skill", "vs", "installed.claude.at"));
    t.kit(&["sync"]);
    std::thread::sleep(std::time::Duration::from_secs(2));
    let mut p2 = sleep();
    let p2i = p2.id();
    vsess(t, p2i, "5e55-2");
    let (s1, s2) = (p1i.to_string(), p2i.to_string());
    let o5 = t.kit_out(&["list", "--json", "--dir", &vdirs, "--pid", &s1, "--tool", "claude"]);
    let o6 = t.kit_out(&["list", "--json", "--dir", &vdirs, "--pid", &s2, "--tool", "claude"]);
    let o7 = t.kit_out(&["list", "--json", "--dir", &vdirs, "--pid", &s1]);
    let (j5, j6, j7) = (lj(&o5), lj(&o6), lj(&o7));
    t.check(
        "installed: kit sync changed them: the new id, a new time",
        j5.vj("rule", "vr", "installed.claude.id") == rid2
            && j5.vj("rule", "vr", "installed.codex.id") == rid2
            && num(&j5.vj("skill", "vs", "installed.claude.at")) > at0
            && j5.vj("skill", "vs", "installed.claude.id") == j5.vj("skill", "vs", "version.id"),
        &[&o5],
    );
    t.check(
        "loaded: started before the change: a rule old; a skill it read before: old; one it never read: new",
        j5.vj("rule", "vr", "loaded") == "old" && j5.vj("skill", "vs", "loaded") == "old" && j5.vj("skill", "vt", "loaded") == "new",
        &[&o5],
    );
    t.check(
        "loaded: started after the change: new; no --pid: no loaded",
        j6.vj("rule", "vr", "loaded") == "new" && j6.vj("skill", "vs", "loaded") == "new" && !o4.has("\"loaded\""),
        &[&o6],
    );
    t.check("loaded: not an agent kit can tell (no --tool, a sleep): unknown", j7.vj("rule", "vr", "loaded") == "unknown", &[&o7]);
    // the conversation goes on: kit keeps how far it read each log (cache/used) and reads only the whole lines written since
    t.w(&lg, t.read(&lg) + &vline("vt", "2") + "\n" + &vline("zz", "3")); // (zz: a line still being written, no LF yet)
    let o5b = t.kit_out(&["list", "--json", "--dir", &vdirs, "--pid", &s1, "--tool", "claude"]);
    let j5b = lj(&o5b);
    let used: String = std::fs::read_dir(hv.join(".config/agentkit/cache/used")).into_iter().flatten().flatten().map(|e| t.read(&e.path())).collect();
    t.check(
        "loaded: the log grew: what was written since is read (a skill read before the change: old), not a line still being written",
        j5b.vj("skill", "vt", "loaded") == "old" && j5b.vj("skill", "vs", "loaded") == "old" && used.contains("\tvt\t") && !used.contains("zz"),
        &[&o5b, &used],
    );
    t.w(&lg, vline("vt", "2") + "\n"); // a shorter log under that name: read from the start
    let o5c = t.kit_out(&["list", "--json", "--dir", &vdirs, "--pid", &s1, "--tool", "claude"]);
    let j5c = lj(&o5c);
    t.check("loaded: the log got shorter (a new one): read again from the start", j5c.vj("skill", "vs", "loaded") == "new" && j5c.vj("skill", "vt", "loaded") == "old", &[&o5c]);
    for p in [&mut p1, &mut p2] {
        let _ = p.kill();
        let _ = p.wait();
    }
    // a folder's own: its version and time for agents there
    t.kit(&["add", "--dir", &vdirs, "skill", "vt"]);
    let o8 = t.kit_out(&["list", "--json", "--dir", &vdirs]);
    let j8 = lj(&o8);
    let st = t.read(&hv.join(".config/agentkit/state.tsv"));
    let k = format!("dir:{vdirs}:ver");
    let fl = st.lines().map(|l| l.split('\t').collect::<Vec<_>>()).find(|f| f.len() > 2 && f[0] == k && f[1] == "claude:skill:vt").map(|f| f[2].to_string()).unwrap_or_default();
    let fl_cut = fl.rsplit_once(' ').map(|x| x.0).unwrap_or(&fl).to_string();
    t.check(
        "installed --dir: the folder's own copy (its state.tsv line)",
        !fl.is_empty() && format!("{} {}", j8.vj("skill", "vt", "installed.claude.id"), j8.vj("skill", "vt", "installed.claude.at")) == fl_cut,
        &[&o8, &st],
    );
    // kit 0.8.0's state.tsv (no ver lines): the first sync takes the time from the files kit wrote
    let stf = hv.join(".config/agentkit/state.tsv");
    let old: String = t.read(&stf).lines().filter(|l| l.split('\t').next().is_some_and(|f| f != "ver" && !f.ends_with(":ver"))).map(|l| format!("{l}\n")).collect();
    t.w(&stf, old);
    // touch -t 202001020304 (local time: anything before 1600000000 does)
    let _ = std::fs::File::open(hv.join(".claude/skills/vt")).and_then(|f| f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1577934240)));
    t.kit(&["sync"]);
    let o9 = t.kit_out(&["list", "--json"]);
    let j9 = lj(&o9);
    t.check(
        "installed: an old state.tsv: the first sync takes each one's time from its file",
        num(&j9.vj("skill", "vt", "installed.claude.at")) < 1600000000 && j9.vj("skill", "vt", "installed.claude.id") == j9.vj("skill", "vt", "version.id"),
        &[&o9],
    );
}

/// versions.ps1 on Windows: kit's one-line items (VItem), git hash-object --no-filters
fn win(t: &mut Ctx, vs: &Path) {
    let tt = t.dir();
    t.set_home("homev");
    let item = |o: &Out, k: &str, n: &str| o.lines().find(|l| l.contains(&format!("{{\"kind\": \"{k}\", \"name\": \"{n}\","))).unwrap_or("").to_string();
    let b8 = |t: &Ctx, f: &Path| blob8(t, &t.dir(), &f.display().to_string(), true);
    let hb = |t: &Ctx, f: &Path| t.git(&t.dir(), &["hash-object", "--no-filters", "--", &f.display().to_string()]);
    t.w(&vs.join("rules/vr.md"), "Be kind.\n");
    t.w(&vs.join("skills/vs/sub/a.txt"), "x\n");
    t.w(&vs.join("skills/vs/SKILL.md"), "---\nname: vs\ndescription: v\n---\nv1\n");
    t.w(&vs.join("plugins/vp/.claude-plugin/plugin.json"), "{\"name\": \"vp\", \"description\": \"p\"}\n");
    t.w(&vs.join("plugins/vp/skills/x/SKILL.md"), "---\nname: x\ndescription: x\n---\nx\n");
    let c1 = format!("{}1", "0".repeat(39));
    t.w(&vs.join("third_party.lock"), format!("# third_party.lock\nvs\tfile:///a/vs\tskills/vs\t-\t{c1}\tMIT\t2026-11-15\t-\t2026-11-10\n"));
    t.git(vs, &["init", "-q"]);
    vc(t, vs, "2026-11-01T10:00:00Z", "first");
    t.w(&vs.join("rules/vr.md"), "Be kind, always.\n");
    vc(t, vs, "2026-11-02T09:00:00Z", "rule a");
    let rid = b8(t, &vs.join("rules/vr.md"));
    let sid = listing8(t, &format!("{} SKILL.md\n{} sub/a.txt\n", hb(t, &vs.join("skills/vs/SKILL.md")), hb(t, &vs.join("skills/vs/sub/a.txt"))));
    let plid = listing8(t, &format!("{} .claude-plugin/plugin.json\n{} skills/x/SKILL.md\n", hb(t, &vs.join("plugins/vp/.claude-plugin/plugin.json")), hb(t, &vs.join("plugins/vp/skills/x/SKILL.md"))));
    let url = format!("file:///{}", vs.display().to_string().replace('\\', "/").trim_start_matches('/'));
    t.kit(&["init", &url]);
    t.kit(&["add", "rule", "vr"]);
    t.kit(&["add", "skill", "vs"]);
    let o1 = t.kit_out(&["list", "--json"]);
    let head = t.git(vs, &["rev-parse", "HEAD"]);
    let l = item(&o1, "rule", "vr");
    t.check(
        "version: a rule's id is its file's blob; the last commit that changed it, n = how many that day",
        l.contains(&format!("\"version\": {{\"id\": \"{rid}\", \"date\": \"2026-11-02\", \"n\": 1, \"commit\": \"{head}\", \"message\": \"rule a\", \"dirty\": false}}, \"upstream\": null, \"installed\": {{\"claude\": {{\"id\": \"{rid}\", \"at\": ")),
        &[&l, &rid],
    );
    let l = item(&o1, "skill", "vs");
    let inst = format!("\"installed\": {{\"claude\": {{\"id\": \"{sid}\", \"at\": ");
    let at_ok = l.split_once(&inst).is_some_and(|(_, r)| r.len() > 10 && r[..10].bytes().all(|c| c.is_ascii_digit()) && r[10..].starts_with("}, \"codex\": null, \"omp\": null}, \"held\": null}"));
    t.check(
        "version: a skill's id is the blob of its listing; upstream from third_party.lock; installed with a time",
        l.contains(&format!("\"version\": {{\"id\": \"{sid}\", \"date\": \"2026-11-01\", \"n\": 1,")) && l.contains(&format!("\"upstream\": {{\"commit\": \"{c1}\", \"date\": \"2026-11-10\", \"collected\": \"2026-11-15\"}}")) && at_ok,
        &[&l, &sid],
    );
    let l = item(&o1, "plugin", "vp");
    t.check(
        "version: a plugin's id is the blob of its listing too; not installed",
        l.contains(&format!("\"version\": {{\"id\": \"{plid}\",")) && l.contains("\"installed\": {\"claude\": null, \"codex\": null, \"omp\": null}, \"held\": null}"),
        &[&l, &plid],
    );
    let h = t.home();
    let st = t.read(&h.join(".config/agentkit/state.tsv"));
    let pre = format!("ver\tclaude:skill:vs\t{sid} ");
    t.check(
        "installed: state.tsv keeps the version and its time",
        st.lines().any(|l| l.strip_prefix(&pre).is_some_and(|r| r.split_once(' ').is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())))),
        &[&st],
    );
    // the same content elsewhere (a folder, not git; with .DS_Store and Python caches): the same ids, no date or commit
    let vcp = tt.join("vcopy");
    for d in ["rules", "skills", "plugins"] {
        copy_dir(&vs.join(d), &vcp.join(d));
    }
    t.w(&vcp.join("skills/vs/.DS_Store"), "x");
    t.w(&vcp.join("skills/vs/sub/__pycache__/a.pyc"), "c");
    t.set_home("homev2");
    t.kit(&["init", &vcp.display().to_string()]);
    let o2 = t.kit_out(&["list", "--json"]);
    t.check(
        "version: the same content not in git (with .DS_Store and caches): the same ids, no date or commit",
        item(&o2, "rule", "vr").contains(&format!("\"version\": {{\"id\": \"{rid}\", \"date\": null, \"n\": null, \"commit\": null, \"message\": null, \"dirty\": false}}"))
            && item(&o2, "skill", "vs").contains(&format!("\"id\": \"{sid}\""))
            && item(&o2, "plugin", "vp").contains(&format!("\"id\": \"{plid}\"")),
        &[&o2],
    );
    t.set_home("homev");
    // a change not committed in the clone: dirty, the files' id; installed still the old one
    let clv = h.join("agentkit/versrc");
    let sm = clv.join("skills/vs/SKILL.md");
    t.w(&sm, t.read(&sm) + "more\r\n"); // (Add-Content's line)
    let o3 = t.kit_out(&["list", "--json"]);
    let l = item(&o3, "skill", "vs");
    t.check(
        "version: a change not committed: dirty, commit null, installed still the old one",
        l.contains("\"commit\": null, \"message\": \"first\", \"dirty\": true}") && !l.contains(&format!("\"version\": {{\"id\": \"{sid}\"")) && l.contains(&format!("\"installed\": {{\"claude\": {{\"id\": \"{sid}\"")),
        &[&l],
    );
    t.git(&clv, &["checkout", "-q", "--", "."]);
    // the source changes: the latest is what kit sync fetched; then kit sync: the new id, a new time
    t.w(&vs.join("rules/vr.md"), "Be kind, really.\n");
    vc(t, vs, "2026-11-03T10:00:00Z", "rule c");
    t.git(&clv, &["fetch", "-q"]);
    let rid2 = b8(t, &vs.join("rules/vr.md"));
    let o4 = t.kit_out(&["list", "--json"]);
    let l = item(&o4, "rule", "vr");
    t.check(
        "version: the latest is the remote branch kit sync fetched; installed is older",
        l.contains(&format!("\"version\": {{\"id\": \"{rid2}\", \"date\": \"2026-11-03\"")) && l.contains(&format!("\"installed\": {{\"claude\": {{\"id\": \"{rid}\"")),
        &[&l, &rid2],
    );
    t.kit(&["sync"]);
    let o5 = t.kit_out(&["list", "--json"]);
    let l = item(&o5, "rule", "vr");
    t.check("installed: kit sync took the new one", l.contains(&format!("\"installed\": {{\"claude\": {{\"id\": \"{rid2}\"")), &[&l]);
    let mut sp = std::process::Command::new("powershell").args(["-NoProfile", "-Command", "Start-Sleep 600"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).spawn().expect("powershell");
    let pid = sp.id().to_string();
    let o = t.kit_out(&["list", "--json", "--pid", &pid, "--tool", "claude"]);
    let (l1, l2) = (item(&o, "rule", "vr"), item(&o, "plugin", "vp"));
    let o = t.kit_out(&["list", "--json", "--pid", &pid]);
    let l3 = item(&o, "rule", "vr");
    t.check(
        "loaded: an agent started after kit sync: new; not installed: null; one kit cannot tell (no --tool): unknown; no --pid: none",
        l1.ends_with("\"held\": null, \"loaded\": \"new\"},") && l2.ends_with("\"held\": null, \"loaded\": null}") && l3.ends_with("\"held\": null, \"loaded\": \"unknown\"},") && !o1.has("\"loaded\""),
        &[&l1, &l2, &l3],
    );
    let _ = sp.kill();
    let _ = sp.wait();
    let _: PathBuf = tt;
}
