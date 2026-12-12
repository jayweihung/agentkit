//! kit init, sync, add, rm on Windows (tests/ps/win-sync.ps1; #291), each from the same home (and folder with its own): what
//! kit-rs.exe says, its exit code and every line of a file there that came or went are the gold (a ver line's time, a backup's name and line ends aside).
//! KIT_RS_LOG: what it would have given back to kit.ps1 (nothing).
use super::win_same::{no_num, shown};
use crate::ctx::Ctx;
use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn copy(a: &Path, b: &Path) {
    std::fs::create_dir_all(b).unwrap();
    for e in std::fs::read_dir(a).unwrap().flatten() {
        let (p, q) = (e.path(), b.join(e.file_name()));
        if p.is_dir() { copy(&p, &q) } else { drop(std::fs::copy(&p, &q).unwrap()) }
    }
}
/// a ver line's time out: [dir:…:]ver TAB item TAB hash TIME …
fn no_time(l: &str) -> String {
    let f: Vec<&str> = l.splitn(3, '\t').collect();
    if let [k, item, v] = f[..] {
        let w: Vec<&str> = v.splitn(3, ' ').collect();
        if (k == "ver" || k.starts_with("dir:") && k.ends_with(":ver")) && w.len() == 3 && w[1].len() == 10 && w[1].bytes().all(|c| c.is_ascii_digit()) {
            return format!("{k}\t{item}\t{} <T> {}", w[0], w[2]);
        }
    }
    l.into()
}
/// every file under D (its path and lines, CR shown), every folder
fn tree(d: &Path, name: &str, skip: &str, r: &mut String) {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        let n = format!("{name}/{}", p.file_name().unwrap().to_string_lossy());
        if n == skip {
        } else if p.is_dir() {
            *r += &format!("d {n}\n");
            tree(&p, &n, skip, r);
        } else {
            let x = String::from_utf8_lossy(&std::fs::read(&p).unwrap()).replace('\r', "<CR>");
            for (i, l) in x.split('\n').enumerate() {
                // (a question's line 6: the processes above kit)
                let l = if i == 5 && n.contains("/notes/pending/") { "#".into() } else { no_time(l) };
                *r += &format!("f {n} {}: {l}\n", i + 1);
            }
        }
    }
}

/// the home (and the folder with its own, "" none) each run starts from
struct Base {
    home: PathBuf,
    own: Option<PathBuf>,
    /// its first run still to come: that gold has every line, not only those that changed (what kit init wrote here, too)
    first: Cell<bool>,
}
impl Base {
    fn fresh(&self, t: &mut Ctx) {
        let _ = std::fs::remove_dir_all(t.home());
        copy(&self.home, &t.home());
        if let Some(f) = &self.own {
            let _ = std::fs::remove_dir_all(f);
            copy(&f.with_extension("0"), f);
        }
    }
    /// every file of the home and of the folder with its own
    fn files(&self, t: &Ctx) -> String {
        let mut x = String::new();
        tree(&t.home(), "/home", "/home/AppData", &mut x);
        if let Some(f) = self.own.as_ref().filter(|f| f.exists()) {
            tree(f, "/fproj", "", &mut x);
        }
        x
    }
    fn same(&self, t: &mut Ctx, back: &mut Vec<String>, label: &str, args: &[&str]) {
        self.fresh(t);
        let y = self.files(t);
        let log = t.dir().join("rs.log");
        let _ = std::fs::remove_file(&log);
        t.env("KIT_RS_LOG", &log);
        let o = t.kit2(args);
        t.unenv("KIT_RS_LOG");
        if o.rc == 3 || log.exists() {
            back.push(format!("{label} {}", t.read(&log).replace('\n', " | ")));
        }
        let (x, y) = (self.files(t), y);
        let (a, b): (HashSet<&str>, HashSet<&str>) = (y.lines().collect(), x.lines().collect());
        let gone = y.lines().filter(|l| !b.contains(l)).map(|l| format!("- {l}\n"));
        let all = self.first.take();
        let new = x.lines().filter(|l| all || !a.contains(l)).map(|l| format!("{} {l}\n", if a.contains(l) { "=" } else { "+" }));
        t.gold(&format!("same: {label}"), &no_num(&shown(t, &o, &gone.chain(new).collect::<String>()), "清單的雜湊：", "<the list's hash>"));
    }
}

pub fn run(t: &mut Ctx) {
    if !t.win() {
        return t.skip("Windows only");
    }
    let (d, h, team) = (t.dir(), t.home(), t.team());
    let s = |p: &Path| p.display().to_string();
    let at = |n: &str| d.join(n);
    let mut back = vec![];
    let keep = |t: &mut Ctx, n: &str| {
        copy(&t.home(), &at(n));
        Base { home: at(n), own: None, first: Cell::new(true) }
    };
    let b = keep(t, "home0");
    b.same(t, &mut back, "init", &["init", &team]);
    b.same(t, &mut back, "init: no such folder", &["init", &s(&at("nope"))]);
    b.fresh(t);
    let o = t.kit(&["init"]);
    t.check("init: usage (kit-rs.exe)", o.rc == 1 && o.text() == "kit: 用法：kit init <網址或資料夾> [更多來源...] [--approvals <repo> --signers <檔>]", &[&o]);
    b.fresh(t);
    t.kit(&["init", &team]);
    let b1 = keep(t, "home1");
    for (label, args) in [
        ("sync", &["sync"][..]),
        ("add skill", &["add", "skill", "gerrit-review"]),
        ("add mcp", &["add", "mcp", "gerrit"]),
        ("rm skill", &["rm", "skill", "gerrit-workflow"]),
        ("rm rule: required", &["rm", "rule", "security"]),
        ("rm mcp", &["rm", "mcp", "gerrit"]),
        ("add rule", &["add", "rule", "gerrit-flow"]),
        ("add: unknown", &["add", "skill", "nope"]),
        ("add: bad kind", &["add", "thing", "x"]),
        ("sync --dry-run", &["sync", "--dry-run"]),
        ("sync --only", &["sync", "--only", "skill:gerrit-workflow"]),
        ("sync --only: none", &["sync", "--only", "skill:nope"]),
        ("sync: usage", &["sync", "--bogus"]),
    ] {
        b1.same(t, &mut back, label, args);
    }
    let f = b1.home.join(".claude/skills/gerrit-workflow/SKILL.md");
    let x = t.read(&f) + "my change\n";
    t.w(&f, &x);
    b1.same(t, &mut back, "sync: a hand edit kept", &["sync"]);
    b1.same(t, &mut back, "sync --force: a hand edit backed up", &["sync", "--force"]);

    // Codex and omp here too, and a folder with its own (kit add --dir)
    b.fresh(t);
    t.w(&h.join(".codex/config.toml"), "model = \"gpt-5\"\n");
    t.w(&h.join(".omp/agent/x"), "");
    t.kit(&["init", &team]);
    let fp = at("fproj");
    t.w(&at("fproj.0").join("CLAUDE.md"), "# my notes\n");
    let b2 = Base { own: Some(fp.clone()), ..keep(t, "home2") };
    let (fs, hs) = (s(&fp), s(&h));
    for (label, args) in [
        ("codex, omp: sync", &["sync"][..]),
        ("codex, omp: add mcp", &["add", "mcp", "gerrit"]),
        ("add --dir skill", &["add", "--dir", &fs, "skill", "gerrit-review"]),
        ("add --dir rule", &["add", "--dir", &fs, "rule", "gerrit-flow"]),
        ("add --dir mcp", &["add", "--dir", &fs, "mcp", "gerrit"]),
        ("add --dir: the home", &["add", "--dir", &hs, "skill", "gerrit-review"]),
    ] {
        b2.same(t, &mut back, label, args);
    }

    // machine.yaml with approvals, a UTF-8 BOM before them (PowerShell 5's Set-Content -Encoding UTF8) or the word quoted, and a
    // source that is a URL (approvals matter only for one): stopped on approvals before fetching it, not as if there were none
    let u = s(&d).replace('\\', "/");
    let my = |t: &mut Ctx, n: &str, first: &str| {
        copy(&b1.home, &at(n));
        let m = at(n).join(".config/agentkit/machine.yaml");
        let y: String = t.read(&m).split_inclusive('\n').map(|l| if l.starts_with("sources:") { format!("{}\n  - file:///{u}/nourl.git\n", l.trim_end()) } else { l.into() }).collect();
        t.w(&m, &format!("{first}: file:///{u}/noappr.git\nsigners: {u}/nosigners\n{y}"));
        Base { home: at(n), own: None, first: Cell::new(true) }
    };
    let b3 = my(t, "home3", "\u{feff}approvals");
    b3.fresh(t);
    let o = t.kit(&["sync"]);
    t.check(
        "sync by kit-rs.exe: machine.yaml with a BOM, approvals: its first line: stopped on approvals, not as if there were none",
        o.rc != 0 && o.rc != 3 && o.has("核准") && !h.join("agentkit/nourl").exists(),
        &[&o],
    );
    let b4 = my(t, "home4", "\"approvals\"");
    b4.fresh(t);
    let o = t.kit(&["sync"]);
    t.check("sync by kit-rs.exe: approvals quoted: stopped (approvals not read), not as if there were none", o.rc == 1 && o.has("approvals 讀不出值"), &[&o]);
    let b = back.join(", ");
    t.check("kit-rs.exe did every one itself (none said 3, none given back to kit.ps1)", back.is_empty(), &[&b]);
}
