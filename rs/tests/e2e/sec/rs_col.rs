//! kit collect in kit-rs (tests/sh/rs-col.sh; #291, rs/src/collect.rs): cmd_collect, collect_dates, collect_plugin. Each case is
//! set up from nothing (local repos play the authors, fixed commit dates: the same commits), then kit collect run by kit-rs
//! (unix/kit hands it over at its top, as the old section's kit-rs side); its exit code, stdout, stderr (the temp folder's random
//! name taken out), the source folder (each file's mode and cksum), the lock, the kept downloads and what is left in TMPDIR
//! compared with bash's, kept in tests/gold/rs-col/ (#357). Every way it stops, what it takes, --look's JSON, --allow, a page's
//! address, collecting again, plugins, --dates, and what bash read its own way. Never the network: file:// and insteadOf only.
#[path = "../rs_gold.rs"]
mod g;
#[cfg(unix)]
pub use imp::run;
/// bash's gold and the fixtures (sh scripts, modes, links): unix only, as the old section
#[cfg(not(unix))]
pub fn run(t: &mut crate::ctx::Ctx) {
    t.skip("bash's gold: unix only");
}
#[cfg(unix)]
mod imp {
use super::g::*;
use crate::ctx::Ctx;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// a case's folders (lib.sh's names: P the case's, H its home, C kit's config, S the source, U the authors' repos)
struct Col {
    t_dir: PathBuf,
    p: PathBuf,
    h: PathBuf,
    c: PathBuf,
    s: PathBuf,
    u: PathBuf,
    rs: PathBuf,
    wr: PathBuf,
    codes: PathBuf,
    fall: PathBuf,
    kit: PathBuf,
    day: String,
    me: String,
    cwd: Option<PathBuf>,
}

const GENV: &[(&str, &str)] = &[
    ("GIT_AUTHOR_DATE", "1700000000 +0000"),
    ("GIT_COMMITTER_DATE", "1700000000 +0000"),
    ("GIT_AUTHOR_NAME", "t"),
    ("GIT_AUTHOR_EMAIL", "t@t"),
    ("GIT_COMMITTER_NAME", "t"),
    ("GIT_COMMITTER_EMAIL", "t@t"),
];
const MIT: &str = "MIT License\n\nPermission is hereby granted, free of charge, ...\n";

impl Col {
    fn git(&self, t: &Ctx, dir: &Path, args: &[&str]) -> i32 {
        git(t, GENV, dir, args)
    }
    fn gi(&self, t: &Ctx, d: &Path) {
        mkdir(d);
        if self.git(t, d, &["init", "-q", "-b", "main"]) != 0 {
            self.git(t, d, &["init", "-q"]);
            self.git(t, d, &["checkout", "-q", "-b", "main"]);
        }
    }
    fn mkrepo(&self, t: &Ctx, n: &str) {
        let d = self.u.join(n);
        self.gi(t, &d);
        self.git(t, &d, &["add", "-A"]);
        self.git(t, &d, &["commit", "-qm", n]);
    }
    /// kit collect ARGS by kit-rs (not logged), in DIR (the source), its output thrown away: a setup step
    fn kb(&self, t: &Ctx, args: &[&str]) {
        let mut c = cmd(t, &self.kit);
        c.envs(GENV.iter().copied()).env("HOME", &self.h).env("AGENTKIT_CONFIG", &self.c).env("TMPDIR", self.p.join("tmp")).env("KIT_RS", &self.rs).arg("collect").args(args).current_dir(&self.s);
        quiet(c);
    }
    fn base(&self, t: &Ctx) {
        let (u, p) = (&self.u, &self.p);
        for d in [&self.h, &self.s, u, &p.join("tmp")] {
            mkdir(d);
        }
        let f = u.join("foo/skills/foo");
        sk(&f, "foo", "Upstream \"foo\" \\ back");
        for d in ["scripts", ".github", "__pycache__", "node_modules", "sub"] {
            mkdir(f.join(d));
        }
        w(f.join("scripts/run.sh"), "echo hi\n");
        w(f.join("tool"), "#!/bin/sh\n");
        chmod(f.join("tool"), 0o755);
        w(f.join(".github/ci.yml"), "x\n");
        w(f.join("logo.png"), b"\0\x01");
        ln_s("SKILL.md", f.join("link.md"));
        w(f.join("__pycache__/x.cpython.pyc"), "c\n");
        w(f.join("y.pyc"), "c\n");
        w(f.join("node_modules/m.js"), "m\n");
        w(f.join("empty.txt"), "");
        w(f.join("nl.txt"), "\n\n");
        w(f.join("sub/.hidden.md"), "h\n");
        w(f.join("sub/s.md"), "s\n");
        w(u.join("foo/LICENSE"), MIT);
        self.mkrepo(t, "foo");
        self.git(t, &u.join("foo"), &["tag", "v1"]);
        add(f.join("SKILL.md"), "v2\n");
        self.git(t, &u.join("foo"), &["commit", "-qam", "v2"]);
        for x in ["a", "b", ".hidden/c", "node_modules/d"] {
            let n = x.rsplit('/').next().unwrap();
            sk(&u.join("two").join(x), n, &format!("say \"{n}\" now"));
        }
        w(u.join("two/a/run.sh"), "echo\n");
        w(u.join("two/LICENSE"), MIT);
        self.mkrepo(t, "two");
        sk(&u.join("one/deep/one"), "one", "d");
        w(u.join("one/deep/one/LICENSE"), "Apache License, Version 2.0\n");
        w(u.join("one/LICENSE"), "GNU GENERAL PUBLIC LICENSE\n");
        self.mkrepo(t, "one");
        w(u.join("top/SKILL.md"), "---\ndescription: t\n---\nx\n");
        w(u.join("top/COPYING"), "Redistribution and use in source and binary forms\n");
        self.mkrepo(t, "top");
        sk(&u.join("nolic/skills/bar"), "bar", "d");
        self.mkrepo(t, "nolic");
        w(u.join("none/README.md"), "r\n");
        w(u.join("none/LICENSE"), MIT);
        self.mkrepo(t, "none");
        let pl = u.join("plug");
        for d in [".claude-plugin", "hooks/band", "skills/one", "docs", "pi-ext", "omp-ext", ".github", "commands", "agents"] {
            mkdir(pl.join(d));
        }
        w(pl.join(".claude-plugin/plugin.json"), "{\"name\": \"up\", \"description\": \"Up \\\"plugin\\\" \\/ x\", \"hooks\": [\"./hooks/a.json\", \"./hooks/band.json\"], \"types\": \"./hooks/band/t.d.ts\", \"keep\": \"./hooks/a.json\"}\n");
        w(pl.join("package.json"), "{\"name\": \"up\", \"pi\": {\"extensions\": [\"./pi-ext/index.js\"]}, \"omp\": {\"extensions\": [\"./omp-ext/x.js\", \"./hooks/y.js\"]}}\n");
        w(pl.join("hooks/a.json"), "{}\n");
        w(pl.join("hooks/band.json"), "{}\n");
        w(pl.join("hooks/band/t.d.ts"), "x\n");
        w(pl.join("hooks/run.js"), "run()\n");
        w(pl.join("hooks/bin.dat"), b"\0\x02");
        w(pl.join("pi-ext/index.js"), "ext()\n");
        w(pl.join("omp-ext/x.js"), "o()\n");
        w(pl.join("docs/d.md"), "doc\n");
        w(pl.join(".github/ci.yml"), "ci\n");
        w(pl.join("LICENSE"), MIT);
        w(pl.join(".claude-plugin/marketplace.json"), "{\"name\": \"up\"}\n");
        w(pl.join("commands/c.md"), "c\n");
        w(pl.join("agents/a.md"), "a\n");
        w(pl.join(".mcp.json"), "{}\n");
        sk(&pl.join("skills/one"), "one", "d");
        self.mkrepo(t, "plug");
        w(self.s.join("kit.yaml"), format!("name: src\ncollect_sources: [file://{}]\n", s(u)));
    }
    /// tree DIR: each name (find, sorted), its mode, a file's cksum (this run's folder, the day and the user taken out)
    fn tree(&self, d: &Path) -> String {
        if !d.is_dir() {
            return String::new();
        }
        let tt = s(&self.t_dir);
        let me = format!("[{}]", self.me);
        let mut o = String::new();
        for f in find_sorted(d) {
            let p = if f == "." { d.to_path_buf() } else { d.join(&f[2..]) };
            let m = ls_mode(&p);
            let reg = std::fs::symlink_metadata(&p).map(|m| m.file_type().is_file()).unwrap_or(false);
            if reg {
                let b = rep(&rep(&rep(&rd(&p), tt.as_bytes(), b"T"), self.day.as_bytes(), b"DAY"), me.as_bytes(), b"[ME]");
                o += &format!("{f} {m} {}\n", cksum(&b));
            } else {
                o += &format!("{f} {m}\n");
            }
        }
        o
    }
    fn state(&self, r: &Run) -> Vec<u8> {
        let mut o = format!("== rc {}\n== stdout\n", r.rc).into_bytes();
        o.extend(nz(&r.out));
        o.extend(b"== stderr\n");
        o.extend(nz(&r.err));
        o.extend(format!("== src\n{}== src2\n{}== lock\n", self.tree(&self.s), self.tree(&self.p.join("src2"))).into_bytes());
        o.extend(rd(self.s.join("third_party.lock")));
        o.extend(format!("== cache\n{}== tmp\n", ls(&self.c.join("cache/collect"), false)).into_bytes());
        o.extend(nz(ls(&self.p.join("tmp"), true).as_bytes()));
        o.extend(b"== outside\n");
        let (mut errs, mut there) = (String::new(), String::new());
        for n in ["victim", "pwned"] {
            if std::fs::symlink_metadata(self.p.join(n)).is_ok() {
                there += &format!("{n}\n");
            } else {
                errs += &format!("ls: cannot access '{n}': No such file or directory\n");
            }
        }
        o.extend((errs + &there).into_bytes());
        o
    }
    /// one case: set up from nothing, SETUP, kit collect ARGS (kit-rs, through unix/kit), its state
    fn side(&mut self, t: &Ctx, setup: &dyn Fn(&mut Col, &Ctx), args: &[&str]) -> Vec<u8> {
        rm_rf(&self.p);
        mkdir(&self.p);
        self.cwd = None;
        self.base(t);
        setup(self, t);
        w(&self.codes, "");
        let mut c = cmd(t, &self.kit);
        c.envs(GENV.iter().copied())
            .env("HOME", &self.h)
            .env("AGENTKIT_CONFIG", &self.c)
            .env("TMPDIR", self.p.join("tmp"))
            .env("KIT_RS", &self.wr)
            .env("KIT_RS_LOG", &self.fall)
            .arg("collect")
            .args(args)
            .current_dir(self.cwd.clone().unwrap_or_else(|| self.s.clone()));
        if self.p.join("bin").is_dir() {
            c.env("PATH", path_with(t, &[&self.p.join("bin")]));
        }
        let r = run_in(c, &self.t_dir.join(".o"));
        self.state(&r)
    }
}

fn sk(d: &Path, name: &str, desc: &str) {
    w(d.join("SKILL.md"), format!("---\nname: {name}\ndescription: {desc}\n---\nbody\n"));
}
/// nz: the temp folder's name (kit-collect.X, kit-dates.X) and bash's $$ in a download's name (cache/collect/HASH.PID)
fn nz(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let pre = [&b"kit-collect."[..], &b"kit-dates."[..]].into_iter().find(|p| b[i..].starts_with(p));
        if let Some(p) = pre {
            let j = i + p.len();
            let k = j + b[j..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
            if k > j {
                o.extend_from_slice(p);
                o.push(b'X');
                i = k;
                continue;
            }
        }
        o.push(b[i]);
        i += 1;
    }
    let b = o;
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"cache/collect/") {
            let j = i + 14;
            let k = j + b[j..].iter().take_while(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)).count();
            if k > j && b.get(k) == Some(&b'.') {
                let n = b[k + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
                if n > 0 {
                    o.extend_from_slice(&b[i..=k]);
                    o.extend_from_slice(b"PID");
                    i = k + 1 + n;
                    continue;
                }
            }
        }
        o.push(b[i]);
        i += 1;
    }
    o
}

type Setup = fn(&mut Col, &Ctx);
fn none(_: &mut Col, _: &Ctx) {}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("bash's gold: unix only");
    }
    let Some(mut gd) = Gold::load(t, "rs-col") else { return t.skip("no gold for this OS (tests/gold/rs-col)") };
    umask022();
    let td = t.dir();
    let day = capture({
        let mut c = std::process::Command::new("date");
        c.arg("+%Y-%m-%d");
        c
    });
    gd.subs.push(("DAY".into(), day.clone()));
    let me = gd.subs.iter().find(|(n, _)| n == "U").map(|x| x.1.clone()).unwrap_or_default();
    let p = td.join("col");
    let rdir = td.join("colres");
    let fall = td.join("col.fall");
    w(&fall, "");
    mkdir(&rdir);
    let h = p.join("home");
    let mut col = Col {
        t_dir: td.clone(),
        c: h.join(".config/agentkit"),
        s: p.join("src"),
        u: p.join("up"),
        h,
        p: p.clone(),
        rs: t.kit_rs(),
        wr: td.join("colrs"),
        codes: td.join("col.codes"),
        fall: fall.clone(),
        kit: t.repo().join("unix/kit"),
        day,
        me: me.clone(),
        cwd: None,
    };
    // kit-rs, its exit code of each kit collect kept (3: it gave it to bash)
    w(&col.wr, format!("#!/bin/sh\n\"{}\" \"$@\"; c=$?\n[ \"$1\" != collect ] || echo \"$c\" >> \"{}\"\nexit $c\n", s(&col.rs), s(&col.codes)));
    chmod(&col.wr, 0o755);
    let (u, pp) = (s(&col.u), s(&p));
    let fu = |r: &str| format!("file://{u}/{r}");
    let fp = |r: &str| format!("file://{pp}/{r}");

    let mut rs: BTreeMap<String, String> = BTreeMap::new();
    let mut bash: BTreeMap<String, String> = BTreeMap::new();
    let (mut n_case, mut bad, mut did) = (0, String::new(), String::new());
    let mut case_ = |col: &mut Col, t: &Ctx, name: &str, setup: Setup, args: &[&str]| {
        let gold = gd.next("case");
        let got = col.side(t, &setup, args);
        let c = rds(&col.codes);
        if c.is_empty() || c.contains('3') {
            did += &format!(" {name}({})", c.trim_end_matches('\n').replace('\n', " "));
        }
        n_case += 1;
        if gold != got {
            bad += &format!(" {name}");
            t.say(&format!("  {name}:\n{}", diff(t, &gold, &got)));
        }
        rs.insert(name.to_string(), String::from_utf8_lossy(&got).into_owned());
        bash.insert(name.to_string(), String::from_utf8_lossy(&gold).into_owned());
    };
    // what it is told
    let foo = fu("foo");
    case_(&mut col, t, "usage", none, &[]);
    case_(&mut col, t, "look_usage", none, &["--look"]);
    case_(&mut col, t, "badopt", none, &[&foo, "--bogus"]);
    case_(&mut col, t, "extra", none, &[&foo, "x"]);
    case_(&mut col, t, "noval", none, &[&foo, "--path"]);
    case_(&mut col, t, "noval_ref", none, &[&foo, "--ref"]);
    case_(&mut col, t, "badskip", none, &[&foo, "--skip", "../x"]);
    case_(&mut col, t, "dates_usage", none, &["--dates", "foo"]);
    case_(&mut col, t, "noto", none, &[&foo, "--to", "nowhere"]);
    case_(&mut col, t, "notinit", |c, _| c.cwd = Some(c.p.clone()), &[&foo]);
    case_(&mut col, t, "notmaint", |c, _| add(c.s.join("kit.yaml"), "maintainers: [someone-else]\n"), &[&foo]);
    case_(&mut col, t, "maint", |c, _| add(c.s.join("kit.yaml"), format!("maintainers: [{}]\n", c.me)), &[&foo, "--path", "skills/foo"]);
    case_(&mut col, t, "noname", none, &["foo"]);
    case_(&mut col, t, "jsonname", none, &[&foo, "--name", "--look"]);
    // who may be collected from
    let other = fp("other/x");
    case_(&mut col, t, "notallowed", none, &[&other]);
    case_(&mut col, t, "notallowed_look", none, &[&other, "--look"]);
    fn own(c: &mut Col, _: &Ctx) {
        w(c.s.join("kit.yaml"), format!("name: src\npush: direct\ncollect_sources: [file://{}/two]   # authors\n", s(&c.u)));
    }
    case_(&mut col, t, "own_noallow", own, &[&foo]);
    case_(&mut col, t, "own_look", own, &[&foo, "--look", "--path", "skills/foo"]);
    case_(&mut col, t, "allow_inline", own, &[&foo, "--allow"]);
    let one = fu("one");
    case_(&mut col, t, "allow_dash", |c, _| w(c.s.join("kit.yaml"), format!("name: src\npush: direct\ncollect_sources:\n    - file://{}/two\n\n# more\nrecommended:\n  rules: []\n", s(&c.u))), &[&one, "--allow"]);
    case_(&mut col, t, "allow_none", |c, _| w(c.s.join("kit.yaml"), "name: src\npush: direct"), &[&one, "--allow"]);
    case_(&mut col, t, "allow_odd", |c, _| w(c.s.join("kit.yaml"), format!("name: src\npush: direct\ncollect_sources: file://{}/two\n", s(&c.u))), &[&one, "--allow"]);
    case_(&mut col, t, "allow_team", none, &[&other, "--allow"]);
    fn rewrite(c: &mut Col, _: &Ctx) {
        w(c.h.join(".gitconfig"), format!("[url \"file://{}/foo\"]\n\tinsteadOf = file://{}/alias\n", s(&c.u), s(&c.p)));
        w(c.s.join("kit.yaml"), format!("name: src\ncollect_sources: [file://{}/alias]\n", s(&c.p)));
    }
    let alias = fp("alias");
    case_(&mut col, t, "rewrite", rewrite, &[&alias, "--path", "skills/foo"]);
    case_(&mut col, t, "rewrite_look", rewrite, &[&alias, "--look"]);
    case_(
        &mut col,
        t,
        "rewrite_allow",
        |c, t| {
            rewrite(c, t);
            w(c.s.join("kit.yaml"), format!("name: src\npush: direct\ncollect_sources: [file://{}]\n", s(&c.u)));
        },
        &[&alias, "--allow"],
    );
    fn host(c: &mut Col, _: &Ctx) {
        w(c.s.join("kit.yaml"), "name: src\npush: direct\nallowed_hosts: [gitea.example]\ncollect_sources: [https://public-git.example/someone]\n");
    }
    case_(&mut col, t, "host", host, &["https://public-git.example/someone/skills"]);
    case_(&mut col, t, "host_look", host, &["https://public-git.example/someone/skills", "--look"]);
    // where and what
    case_(&mut col, t, "dotdot", none, &[&foo, "--path", "skills/../x"]);
    case_(&mut col, t, "dlfail", none, &[&fu("missing")]);
    case_(&mut col, t, "noskill", none, &[&fu("none")]);
    case_(&mut col, t, "noskill_look", none, &[&fu("none"), "--look"]);
    case_(&mut col, t, "several", none, &[&fu("two")]);
    case_(&mut col, t, "several_look", none, &[&fu("two"), "--look"]);
    case_(&mut col, t, "nopath", none, &[&foo, "--path", "skills/nothere"]);
    case_(&mut col, t, "nopath_look", none, &[&foo, "--path", "skills/nothere", "--look"]);
    case_(&mut col, t, "badname", none, &[&foo, "--name", "Bad"]);
    fn ownskill(c: &mut Col, _: &Ctx) {
        w(c.s.join("skills/foo/SKILL.md"), "mine\n");
    }
    case_(&mut col, t, "ownexists", ownskill, &[&foo]);
    case_(&mut col, t, "ownforce", ownskill, &[&foo, "--force"]);
    case_(&mut col, t, "ownexists_look", ownskill, &[&foo, "--look"]);
    case_(&mut col, t, "nolic", none, &[&fu("nolic")]);
    // a LICENSE that is a link (to a file of this machine): not taken (no LICENSE: refused), the file never copied
    case_(
        &mut col,
        t,
        "lic_link",
        |c, t| {
            sk(&c.u.join("licl"), "licl", "d");
            w(c.p.join("secret-lic"), MIT);
            ln_s("../../secret-lic", c.u.join("licl/LICENSE"));
            c.mkrepo(t, "licl");
        },
        &[&fu("licl")],
    );
    case_(&mut col, t, "skill", none, &[&foo]);
    case_(&mut col, t, "skill_path", none, &[&foo, "--path", "/skills/foo/", "--name", "foo2"]);
    case_(&mut col, t, "top", none, &[&fu("top")]);
    case_(&mut col, t, "deep", none, &[&one]);
    case_(&mut col, t, "deep_look", none, &[&one, "--look"]);
    fn lic(c: &mut Col, t: &Ctx, text: &str) {
        sk(&c.u.join("lic"), "lic", "d");
        w(c.u.join("lic/LICENSE"), text);
        c.mkrepo(t, "lic");
    }
    let l = fu("lic");
    case_(&mut col, t, "lic_gpl", |c, t| lic(c, t, "  GNU Lesser General Public License\n"), &[&l]);
    case_(&mut col, t, "lic_unknown", |c, t| lic(c, t, "All rights reserved\n"), &[&l]);
    case_(&mut col, t, "lic_cc", |c, t| lic(c, t, "CC0 1.0\n"), &[&l]);
    case_(&mut col, t, "lic_mpl", |c, t| lic(c, t, "Mozilla Public License\n"), &[&l]);
    // a page's address, as copied from the browser (an insteadOf plays the host)
    case_(
        &mut col,
        t,
        "web",
        |c, _| {
            w(c.h.join(".gitconfig"), format!("[url \"file://{}/foo\"]\n\tinsteadOf = https://git.example/a/r\n", s(&c.u)));
            w(c.s.join("kit.yaml"), format!("name: src\ncollect_sources: [https://git.example/a/r, file://{}/foo]\n", s(&c.u)));
        },
        &["https://git.example/a/r/tree/main/skills/foo"],
    );
    // again: collected before (by kit-rs, its download kept), changed here
    fn again(c: &mut Col, t: &Ctx) {
        c.kb(t, &[&format!("file://{}/foo", s(&c.u))]);
        add(c.s.join("skills/foo/SKILL.md"), "local edit\n");
    }
    case_(&mut col, t, "again", again, &["foo"]);
    case_(&mut col, t, "again_ref", again, &["foo", "--ref", "v1"]);
    case_(&mut col, t, "again_look", again, &["foo", "--look"]);
    case_(
        &mut col,
        t,
        "again_new",
        |c, t| {
            again(c, t);
            add(c.u.join("foo/skills/foo/SKILL.md"), "v3\n");
            c.git(t, &c.u.join("foo"), &["commit", "-qam", "v3"]);
        },
        &["foo"],
    );
    case_(
        &mut col,
        t,
        "stale",
        |c, t| {
            mkdir(c.c.join("cache/collect/0123abc/repo"));
            mkdir(c.c.join("cache/collect/fresh"));
            let mut x = cmd(t, "touch");
            x.args(["-t", "202001010000"]).arg(c.c.join("cache/collect/0123abc"));
            quiet(x);
        },
        &[&foo, "--look"],
    );
    // plugins
    let plug = fu("plug");
    case_(&mut col, t, "plug_look", none, &[&plug, "--look", "--skip", "hooks/band.json"]);
    case_(&mut col, t, "plug", none, &[&plug, "--skip", "hooks/band.json", "--skip", "hooks/band/"]);
    case_(&mut col, t, "plug_noskip", none, &[&plug]);
    fn plugagain(c: &mut Col, t: &Ctx) {
        c.kb(t, &[&format!("file://{}/plug", s(&c.u)), "--skip", "hooks/band.json", "--skip", "hooks/band"]);
        w(c.u.join("plug/hooks/band.json.new"), "{}\n");
        c.git(t, &c.u.join("plug"), &["add", "-A"]);
        c.git(t, &c.u.join("plug"), &["commit", "-qm", "up2"]);
    }
    case_(&mut col, t, "plug_again", plugagain, &["up"]);
    case_(&mut col, t, "plug_skill", |c, _| sk(&c.s.join("skills/up"), "up", "d"), &[&plug]);
    fn plugown(c: &mut Col, _: &Ctx) {
        w(c.s.join("plugins/up/x"), "x\n");
    }
    case_(&mut col, t, "plug_own", plugown, &[&plug]);
    case_(&mut col, t, "plug_force", plugown, &[&plug, "--force"]);
    case_(&mut col, t, "plug_ownlook", plugown, &[&plug, "--look"]);
    case_(&mut col, t, "plug_badname", none, &[&plug, "--name", "Up"]);
    case_(
        &mut col,
        t,
        "plug_nolic",
        |c, t| {
            c.git(t, &c.u.join("plug"), &["rm", "-q", "LICENSE"]);
            c.git(t, &c.u.join("plug"), &["commit", "-qm", "nolic"]);
        },
        &[&plug],
    );
    case_(
        &mut col,
        t,
        "plug_path",
        |c, t| {
            mkdir(c.u.join("ps"));
            cp_r(&c.u.join("plug"), &c.u.join("ps/sub"));
            rm_rf(&c.u.join("ps/sub/.git"));
            let _ = std::fs::remove_file(c.u.join("ps/sub/LICENSE"));
            w(c.u.join("ps/LICENSE"), MIT);
            c.mkrepo(t, "ps");
        },
        &[&fu("ps"), "--path", "sub", "--skip", "hooks/band.json"],
    );
    // --dates
    fn dates(c: &mut Col, t: &Ctx) {
        again(c, t);
        let l = rds(c.s.join("third_party.lock"));
        let l: String = l
            .lines()
            .map(|x| {
                if x.starts_with('#') {
                    format!("{x}\n")
                } else {
                    let mut f: Vec<&str> = x.split('\t').collect();
                    f.resize(7, "");
                    format!("{}\n", f.join("\t"))
                }
            })
            .collect();
        w(c.s.join("third_party.lock"), l);
    }
    case_(&mut col, t, "dates", dates, &["--dates"]);
    case_(&mut col, t, "dates_none", again, &["--dates"]);
    case_(
        &mut col,
        t,
        "dates_gone",
        |c, t| {
            dates(c, t);
            let _ = std::fs::rename(c.u.join("foo"), c.u.join("gone"));
        },
        &["--dates"],
    );
    case_(&mut col, t, "dates_nolock", none, &["--dates"]);
    fn dateshost(c: &mut Col, t: &Ctx) {
        dates(c, t);
        add(c.s.join("third_party.lock"), "z\thttps://public-git.example/x\t.\t-\tabc\tMIT\t2020-01-01\n");
        w(c.s.join("kit.yaml"), format!("name: src\nallowed_hosts: [gitea.example]\ncollect_sources: [file://{}, https://public-git.example]\n", s(&c.u)));
    }
    case_(&mut col, t, "dates_host", dateshost, &["--dates"]);
    case_(&mut col, t, "dates_hostlook", dateshost, &["--dates", "--look"]);
    // more than one source: --to by name, the first source, another source's collect_sources; kit check's problem said
    fn srcs(c: &mut Col, _: &Ctx) {
        sk(&c.p.join("src2/skills/foo"), "foo", "d");
        w(c.p.join("src2/kit.yaml"), format!("name: src2\ncollect_sources: [file://{}/foo]\n", s(&c.u)));
        w(c.s.join("kit.yaml"), "name: src\n");
        w(c.c.join("machine.yaml"), format!("sources:\n  - {}\n  - {}/src2\n", s(&c.s), s(&c.p)));
        c.cwd = Some(c.p.clone());
    }
    case_(&mut col, t, "tosrc", srcs, &[&foo, "--to", "src"]);
    case_(&mut col, t, "firstsrc", srcs, &[&foo, "--path", "skills/foo"]);
    let ss = s(&col.s);
    case_(&mut col, t, "todir", srcs, &[&foo, "--to", &ss, "--look"]);
    // what bash read its own way (kit-rs gave it back, till #357): what kit-rs does
    case_(&mut col, t, "odd_num", none, &[&foo, "--name", "123"]);
    case_(
        &mut col,
        t,
        "odd_lic",
        |c, t| {
            sk(&c.u.join("ol"), "ol", "d");
            w(c.u.join("ol/LICENSE.md"), MIT);
            w(c.u.join("ol/LICENSE-MIT"), "GNU GENERAL PUBLIC LICENSE\n");
            c.mkrepo(t, "ol");
        },
        &[&fu("ol")],
    );
    // the lock is the source's (a PR may change it): a skip that leaves the plugin, a URL git takes for an option: refused,
    // nothing removed outside, nothing run
    fn lock_edit(c: &Col, from: &str, to: &str) {
        let f = c.s.join("third_party.lock");
        w(&f, rds(&f).replace(from, to));
    }
    case_(
        &mut col,
        t,
        "lock_skip",
        |c, t| {
            plugagain(c, t);
            w(c.p.join("victim"), "keep\n");
            lock_edit(c, "hooks/band.json,hooks/band", "hooks/band,../../../victim");
        },
        &["up"],
    );
    case_(
        &mut col,
        t,
        "lock_skip_empty",
        |c, t| {
            plugagain(c, t);
            lock_edit(c, "hooks/band.json,hooks/band", ",hooks");
        },
        &["up"],
    );
    case_(
        &mut col,
        t,
        "lock_skip_abs",
        |c, t| {
            plugagain(c, t);
            lock_edit(c, "hooks/band.json,hooks/band", "/etc");
        },
        &["up"],
    );
    case_(
        &mut col,
        t,
        "lock_url",
        |c, t| {
            plugagain(c, t);
            // (perl's s#\tfile://[^\t]*#…#: the first on each line)
            let f = c.s.join("third_party.lock");
            let to = format!("\t--upload-pack=touch {}/pwned", s(&c.p));
            let l: String = rds(&f)
                .split_inclusive('\n')
                .map(|x| match x.find("\tfile://") {
                    Some(i) => {
                        let e = x[i + 1..].find(['\t', '\n']).map(|j| i + 1 + j).unwrap_or(x.len());
                        format!("{}{to}{}", &x[..i], &x[e..])
                    }
                    None => x.to_string(),
                })
                .collect();
            w(&f, l);
        },
        &["up"],
    );
    case_(
        &mut col,
        t,
        "dates_dash",
        |c, t| {
            dates(c, t);
            let (p, u) = (s(&c.p), s(&c.u));
            add(c.s.join("third_party.lock"), format!("y\t--upload-pack=touch {p}/pwned\t.\t-\tabc\tMIT\t2020-01-01\nw\tfile://{u}/foo\t.\t-\t--upload-pack=touch {p}/pwned\tMIT\t2020-01-01\n"));
        },
        &["--dates"],
    );
    case_(
        &mut col,
        t,
        "odd_hookstr",
        |c, t| {
            let f = c.u.join("plug/.claude-plugin/plugin.json");
            let x = rds(&f);
            let i = x.find("\"hooks\": [").unwrap();
            let e = i + x[i..].find(']').unwrap();
            w(&f, format!("{}\"hooks\": \"./hooks/a.json\"{}", &x[..i], &x[e + 1..]));
            c.git(t, &c.u.join("plug"), &["commit", "-qam", "s"]);
        },
        &[&plug, "--skip", "hooks/band"],
    );
    // package.json's extensions naming a path out of the download (Windows: ..\..\x, C:x read and written as files), cp -R
    // that fails: refused, nothing collected, nothing in the lock (t1h on 551536b)
    case_(
        &mut col,
        t,
        "odd_extbs",
        |c, t| {
            w(c.u.join("plug/package.json"), "{\"name\": \"up\", \"pi\": {\"extensions\": [\"./..\\\\..\\\\x/i.js\"]}}\n");
            w(c.u.join("plug/..\\..\\x"), "x\n");
            c.git(t, &c.u.join("plug"), &["add", "-A"]);
            c.git(t, &c.u.join("plug"), &["commit", "-qm", "bs"]);
        },
        &[&plug],
    );
    case_(
        &mut col,
        t,
        "odd_extcolon",
        |c, t| {
            w(c.u.join("plug/package.json"), "{\"name\": \"up\", \"omp\": {\"extensions\": [\"./a:b/i.js\"]}}\n");
            c.git(t, &c.u.join("plug"), &["commit", "-qam", "colon"]);
        },
        &[&plug],
    );
    fn cpfail(c: &mut Col, t: &Ctx) {
        plugagain(c, t);
        w(c.p.join("bin/cp"), "#!/bin/sh\necho \"cp: no room\" >&2\nexit 1\n");
        chmod(c.p.join("bin/cp"), 0o755);
    }
    case_(&mut col, t, "odd_cpfail", cpfail, &["up"]);
    // a collect stopped half way (only up.kit-old, no up): the old one put back first, never taken away (t1h on 253c212)
    case_(
        &mut col,
        t,
        "odd_halfway",
        |c, t| {
            cpfail(c, t);
            let _ = std::fs::rename(c.s.join("plugins/up"), c.s.join("plugins/up.kit-old"));
        },
        &["up"],
    );
    case_(&mut col, t, "odd_glob", |c, _| w(c.s.join("kit.yaml"), format!("name: src\ncollect_sources: [file://{}/*]\n", s(&c.u))), &[&foo]);
    // a folder it cannot write (the source, its skills/, a skill there to replace, the kept downloads), a yaml error: said,
    // stopped before anything is downloaded (--look: the yaml error said, it goes on)
    fn yamlerr(c: &mut Col, _: &Ctx) {
        add(c.s.join("kit.yaml"), "oops\n");
    }
    case_(&mut col, t, "yamlerr_look", yamlerr, &[&foo, "--look"]);
    case_(&mut col, t, "odd_yamlerr", yamlerr, &[&foo]);
    let root = is_root();
    if !root {
        case_(&mut col, t, "odd_rosrc", |c, _| chmod(&c.s, 0o555), &[&foo]);
        case_(
            &mut col,
            t,
            "odd_roskills",
            |c, _| {
                mkdir(c.s.join("skills"));
                chmod(c.s.join("skills"), 0o555);
            },
            &[&foo],
        );
        fn rodst(c: &mut Col, t: &Ctx) {
            again(c, t);
            chmod(c.s.join("skills/foo/scripts"), 0o555);
        }
        case_(&mut col, t, "odd_rodst", rodst, &["foo"]);
        case_(&mut col, t, "odd_rodst_url", rodst, &[&foo]);
        case_(
            &mut col,
            t,
            "odd_rocache",
            |c, _| {
                mkdir(c.c.join("cache/collect"));
                chmod(c.c.join("cache/collect"), 0o555);
            },
            &[&foo],
        );
        case_(
            &mut col,
            t,
            "odd_rodates",
            |c, t| {
                dates(c, t);
                chmod(&c.s, 0o555);
            },
            &["--dates"],
        );
        case_(
            &mut col,
            t,
            "odd_halfro",
            |c, t| {
                plugagain(c, t);
                let _ = std::fs::rename(c.s.join("plugins/up"), c.s.join("plugins/up.kit-old"));
                chmod(c.s.join("plugins"), 0o555);
            },
            &["up"],
        );
    } else {
        t.say("skip: root (every folder writable to it)");
    }

    t.check(&format!("kit collect: kit-rs the same as bash in all {n_case} cases (words, exit code, the files, the lock, kept downloads, TMPDIR)"), bad.is_empty(), &[&bad]);
    let fall_s = rds(&fall);
    t.check(&format!("kit collect: kit-rs did each itself (none 3){did}"), did.is_empty() && fall_s.is_empty(), &[&did, &fall_s]);
    let r = |n: &str| rs.get(n).cloned().unwrap_or_default();
    let has = |n: &str, x: &str| r(n).contains(x);
    let line = |n: &str, x: &str| r(n).lines().any(|l| l == x);
    let starts = |n: &str, x: &str| r(n).lines().any(|l| l.starts_with(x));
    let rc = |n: &str, c: u32| starts(n, &format!("== rc {c}"));
    // (the parts of a state list: "== stdout" up to "== stderr" and so on)
    let part = |n: &str, from: &str, to: &str| -> String {
        let x = r(n);
        let mut o = String::new();
        let mut on = false;
        for l in x.lines() {
            if l == from {
                on = true;
            } else if on && l == to {
                break;
            } else if on {
                o += l;
                o.push('\n');
            }
        }
        o
    };
    let (sp, cp, up, ppp) = (s(&col.s), s(&col.c), s(&col.u), s(&p));
    t.check(
        "kit collect: a name of digits collected; two LICENSE files: the one taken said; a glob in collect_sources takes nothing in",
        rc("odd_num", 0) && starts("odd_num", &format!("123\tfile://{up}/foo\t")) && rc("odd_lic", 0) && has("odd_lic", "kit: 有好幾個授權檔（LICENSE-MIT LICENSE.md），用 LICENSE-MIT") && rc("odd_glob", 1) && has("odd_glob", "不在 collect_sources") && !starts("odd_glob", "./skills/foo"),
        &[&r("odd_num"), &r("odd_lic"), &r("odd_glob")],
    );
    let mut ro = vec!["odd_yamlerr", "odd_hookstr"];
    if !root {
        ro.extend(["odd_rosrc", "odd_roskills", "odd_rocache", "odd_rodst", "odd_rodst_url", "odd_rodates"]);
    }
    let ro_bad: Vec<&str> = ro.iter().copied().filter(|c| !(rc(c, 1) && !has(c, "已收") && part(c, "== tmp", "== outside").is_empty())).collect();
    t.check(
        "kit collect: a yaml error, a plugin.json --skip cannot edit, a folder it cannot write: said, exit 1, nothing collected, nothing left in TMPDIR",
        has("odd_yamlerr", "kit: 有一份 yaml 寫壞了")
            && has("odd_yamlerr", "kit.yaml:")
            && has("odd_hookstr", "從 plugin.json 拿掉")
            && ro_bad.is_empty()
            && (root
                || (has("odd_rosrc", &format!("kit: 沒辦法寫 {sp}"))
                    && has("odd_rocache", &format!("kit: 沒辦法寫 {cp}/cache/collect"))
                    && has("odd_rodst", &format!("kit: 沒辦法換掉 {sp}/skills/foo"))
                    && starts("odd_rodst", "./skills/foo/scripts/")
                    && has("odd_rodates", &format!("kit: 沒辦法寫 {sp}")))),
        &[&ro_bad.join(" "), &r("odd_yamlerr"), &r("odd_rosrc")],
    );
    let ext_bad: Vec<&str> = ["odd_extbs", "odd_extcolon"].into_iter().filter(|c| !(rc(c, 1) && !has(c, "已收") && !starts(c, "up\t") && !starts(c, "./plugins/up/"))).collect();
    t.check(
        "kit collect: package.json extensions with a \\ or a :, a cp -R that fails: said, exit 1, not 已收, nothing new in plugins/ or the lock (the one collected before still there)",
        ext_bad.is_empty()
            && has("odd_extbs", "extensions 指到的資料夾名字不行")
            && has("odd_extcolon", "extensions 指到的資料夾名字不行：a:b")
            && rc("odd_cpfail", 1)
            && !has("odd_cpfail", "已收")
            && has("odd_cpfail", "沒辦法複製到")
            && has("odd_cpfail", "（原本的沒動）")
            && starts("odd_cpfail", "./plugins/up/hooks/a.json ")
            && starts("odd_cpfail", "up\t")
            && !starts("odd_cpfail", "./plugins/up.kit-new")
            && rc("odd_halfway", 1)
            && has("odd_halfway", "沒辦法複製到")
            && starts("odd_halfway", "./plugins/up/hooks/a.json ")
            && !starts("odd_halfway", "./plugins/up.kit-old")
            && (root || (rc("odd_halfro", 1) && has("odd_halfro", &format!("kit: 沒辦法寫 {sp}/plugins")) && starts("odd_halfro", "./plugins/up.kit-old/hooks/a.json "))),
        &[&ext_bad.join(" "), &r("odd_cpfail"), &r("odd_halfway")],
    );
    // (the lock line: foo, the URL, skills/foo, -, a commit, MIT, a day, -, the commit's day)
    let lock_ok = r("skill").lines().any(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        f.len() == 9
            && f[0] == "foo"
            && f[1] == format!("file://{up}/foo")
            && f[2] == "skills/foo"
            && f[3] == "-"
            && f[4].bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            && f[5] == "MIT"
            && f[6].bytes().all(|c| c.is_ascii_digit() || c == b'-')
            && f[7] == "-"
            && f[8] == "2023-11-14"
    });
    t.check(
        "kit collect by kit-rs: the skill's text files, links, binaries, dot folders and caches left out (said), files that run named, the lock line",
        rc("skill", 0)
            && has("skill", "kit: 跳過非文字檔 logo.png")
            && has("skill", "kit: 跳過捷徑 link.md")
            && has("skill", "kit: 跳過非文字檔 nl.txt")
            && has("skill", "會執行的檔案，送出前請看過：scripts/run.sh tool")
            && starts("skill", "./skills/foo/empty.txt ")
            && !["pyc", "node_modules", "hidden", ".github"].iter().any(|x| has("skill", x))
            && lock_ok
            && starts("skill", "./skills/foo/tool -rwx"),
        &[&r("skill")],
    );
    let json_bad: Vec<&str> = ["several_look", "deep_look", "plug_look", "own_look", "notallowed_look", "host_look"]
        .into_iter()
        .filter(|c| {
            let o = part(c, "== stdout", "== stderr");
            kit_rs::json::Doc::parse(o.as_bytes()).is_err() || o.trim().is_empty()
        })
        .collect();
    t.check(
        "kit collect by kit-rs: --look prints only JSON on stdout (skills, a plugin, an error)",
        json_bad.is_empty() && has("own_look", "\"allowed\": false, \"can_allow\": true") && has("plug_look", "\"kind\": \"plugin\"") && has("host_look", "{\"error\": {\"code\": \"host_not_allowed\""),
        &[&json_bad.join(" "), &r("own_look")],
    );
    let ai = format!("name: src\npush: direct\ncollect_sources: [file://{up}/two, {up}/foo]   # authors\n").replace(&s(&td), "T");
    let ai = format!(" {}", cksum(ai.as_bytes()));
    let ai_ok = r("allow_inline").lines().any(|l| l.starts_with("./kit.yaml ") && l.ends_with(&ai));
    t.check(
        "kit collect by kit-rs: --allow adds the author ([a, b], - lines, no list yet); one it cannot read: said",
        ai_ok && has("allow_odd", &format!("看不懂 {sp}/kit.yaml 的 collect_sources")) && has("allow_none", &format!("已把 {up}/one 加進 src/kit.yaml 的 collect_sources")),
        &[&r("allow_inline"), &ai],
    );
    t.check(
        "kit collect by kit-rs: a plugin with --skip (out of plugin.json too), no marketplace.json, the lock remembers it, again with it",
        rc("plug", 0)
            && !starts("plug", "./plugins/up/hooks/band")
            && !starts("plug", "./plugins/up/docs")
            && !has("plug", "marketplace")
            && r("plug").lines().any(|l| l.ends_with("\thooks/band.json,hooks/band\t2023-11-14"))
            && starts("plug_again", "./plugins/up/hooks/band.json.new ")
            && starts("plug", "./plugins/up/omp-ext/x.js "),
        &[&r("plug"), &r("plug_again")],
    );
    t.check(
        "kit collect --dates by kit-rs: filled, nothing to fill, an author gone or refused (said; --look: its error on stdout)",
        has("dates", "補了 1 個日期") && has("dates_none", "補了 0 個日期") && has("dates_gone", "foo：問不到") && has("dates_hostlook", "{\"error\": {\"code\": \"host_not_allowed\""),
        &[&r("dates"), &r("dates_gone")],
    );
    let lk_bad: Vec<&str> = ["lock_skip", "lock_skip_empty", "lock_skip_abs", "lock_url"].into_iter().filter(|c| !(rc(c, 1) && has(c, "什麼都沒收；請修好那一行"))).collect();
    let lsb = bash.get("lock_skip").cloned().unwrap_or_default();
    t.check(
        "kit collect (bash and kit-rs): a lock's skip with .., empty or from /, a lock's URL or commit starting with -: refused (exit 1), nothing removed outside, nothing run",
        lk_bad.is_empty()
            && line("lock_skip", "victim")
            && lsb.lines().any(|l| l == "victim")
            && has("lock_skip", "kit: src 的 third_party.lock 裡 up 的 skip（hooks/band,../../../victim）不對")
            && has("lock_url", &format!("的網址 --upload-pack=touch {ppp}/pwned 不對（不能以 - 開頭）"))
            && has("dates_dash", "y：問不到")
            && has("dates_dash", "w：問不到")
            && !["lock_url", "dates_dash"].iter().any(|c| starts(c, "pwned")),
        &[&lk_bad.join(" "), &r("lock_skip"), &r("lock_url")],
    );
    t.check(
        "kit collect by kit-rs: the kept download used (nothing downloaded), a new commit downloaded, one an hour old taken away",
        !has("again", "下載") && has("again_new", "下載") && !line("stale", "0123abc") && line("stale", "fresh"),
        &[&r("again"), &r("stale")],
    );
    let lb = bash.get("lic_link").cloned().unwrap_or_default();
    let ll = |x: &str| x.lines().any(|l| l.starts_with("== rc 1")) && x.contains("沒有 LICENSE，不知道能不能用，不收") && !x.lines().any(|l| l.starts_with("./skills/licl"));
    t.check("kit collect (bash and kit-rs): a LICENSE that is a link: not taken (no LICENSE, refused, nothing copied)", ll(&lb) && ll(&r("lic_link")), &[&lb, &r("lic_link")]);
    t.check("kit collect by kit-rs: --look with yaml errors in kit.yaml: said as bash, JSON on stdout", has("yamlerr_look", "expected key: value") && rc("yamlerr_look", 0), &[&r("yamlerr_look")]);
    rm_rf(&p);
}
}
