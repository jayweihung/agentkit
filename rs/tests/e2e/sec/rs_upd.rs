//! kit diff and kit update by kit-rs (tests/sh/rs-upd.sh; #291, rs/src/diff_up.rs) against what bash did, kept in
//! tests/gold/rs-upd (lib.sh's gold, #357). Each case is set up from nothing in the same folders (a source, a folder of the
//! author's own copies, items brought in with kit new --from), then kit diff or kit update run once: its exit code, stdout,
//! stderr (the temp folder's name and diff's times taken out), the source (each file's mode and cksum), state.tsv, what is left
//! in TMPDIR and outside compared with bash's. Every way it stops, what it takes, the same, rule, mcp, agent, a link to the item,
//! an old state line under a link, --force, QUIET, and what bash read its own way (what kit-rs says there).
use crate::ctx::Ctx;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
#[path = "../g4_util.rs"]
mod util;
use util::*;

struct U<'a> {
    c: &'a Ctx,
    p: PathBuf,
    h: PathBuf,
    cf: PathBuf,
    s: PathBuf,
    l: PathBuf,
    fall: PathBuf,
}

/// what a case's setup changes of the run: where it runs (CWD), more environment (ENV)
struct Run {
    cwd: Option<PathBuf>,
    env: Vec<String>,
}

type Setup = fn(&U, &mut Run);

impl U<'_> {
    fn sk(&self, d: &Path, name: &str, body: &str) {
        self.c.w(&d.join("SKILL.md"), format!("---\nname: {name}\ndescription: d\n---\n{body}\n"));
    }
    /// kit (kit-rs) in the source, for a setup
    fn kb(&self, args: &[&str]) {
        let mut a = vec![s(&self.c.kit_rs())];
        a.extend(args.iter().map(|x| x.to_string()));
        let n = self.p.join(".kb");
        run_in(self.c, &self.s, &self.envs(), &a, None, &n, &n);
        let _ = std::fs::remove_file(n);
    }
    fn envs(&self) -> Vec<String> {
        vec![format!("HOME={}", s(&self.h)), format!("AGENTKIT_CONFIG={}", s(&self.cf)), format!("TMPDIR={}", s(&self.p.join("tmp")))]
    }
    fn base(&self) {
        let (c, p, l) = (self.c, &self.p, &self.l);
        for d in [&self.h, &self.s, l, &p.join("tmp"), &p.join("victim")] {
            let _ = std::fs::create_dir_all(d);
        }
        c.w(&self.s.join("kit.yaml"), "name: src\n");
        c.w(&p.join("victim/keep"), "keep\n");
        self.sk(&p.join("victim"), "victim", "Run scripts/x.sh");
        c.w(&self.cf.join("machine.yaml"), format!("# written by kit - use kit add / kit rm instead of editing\nsources:\n  - {}\nadded: []\nremoved: []\n", s(&self.s)));
        // the author's copies: a skill (scripts, LICENSE, README, CHANGELOG, a binary, a link, .git, .DS_Store, Python's caches, a
        // folder of .md, a file that is not .md), a rule, an MCP, an agent
        let f = l.join("skills/foo");
        self.sk(&f, "foo", "Run scripts/x.sh");
        for d in ["scripts/__pycache__", ".git", "sub/.git", "docs"] {
            let _ = std::fs::create_dir_all(f.join(d));
        }
        c.w(&f.join("scripts/x.sh"), "echo hi\n");
        chmod(&f.join("scripts/x.sh"), 0o755);
        for (n, t) in [("scripts/__pycache__/x.pyc", "c\n"), ("y.pyo", "c\n"), ("LICENSE", "MIT\n"), ("README.md", "r\n"), ("CHANGELOG.md", "c\n"), ("logo.png", "\0\x01")] {
            c.w(&f.join(n), t);
        }
        ln_s("SKILL.md", &f.join("link.md"));
        for (n, t) in [(".git/config", "x\n"), ("sub/.git/HEAD", "x\n"), (".DS_Store", "d\n"), ("docs/a.md", "d\n"), ("notes.txt", "n\n")] {
            c.w(&f.join(n), t);
        }
        c.w(&l.join("rules/r.md"), "# r\n");
        c.w(&l.join("mcp/m.yaml"), "command: uvx\n");
        c.w(&l.join("agents/a.md"), "---\nname: a\ndescription: a\n---\nhi\n");
        c.w(&l.join("notes.txt"), "t\n");
        ln_s("r.md", &l.join("rules/lr.md"));
        let ls = |x: &str| s(&l.join(x));
        self.kb(&["new", "skill", "foo", "--from", &ls("skills/foo")]);
        self.kb(&["new", "rule", "r", "--from", &ls("rules/r.md")]);
        self.kb(&["new", "mcp", "m", "--from", &ls("mcp")]);
        self.kb(&["new", "agent", "a", "--from", &ls("agents")]);
    }
    /// tree DIR: each name, its mode, a file's cksum
    fn tree(&self, d: &Path) -> String {
        if !d.is_dir() {
            return String::new();
        }
        find(d).iter().map(|f| {
            let p = d.join(f);
            if plain_file(&p) { format!("{f} {} {}\n", mode(&p), cksum(&bytes(&p))) } else { format!("{f} {}\n", mode(&p)) }
        }).collect()
    }
    /// the state a case leaves: its words (nz), the source, state.tsv, TMPDIR, outside
    fn state(&self, rc: i32) -> Vec<u8> {
        let p = &self.p;
        let mut o = format!("== rc {rc}\n== stdout\n").into_bytes();
        o.extend(nz(&bytes(&p.join("o"))));
        o.extend(b"== stderr\n");
        o.extend(nz(&bytes(&p.join("e"))));
        o.extend(format!("== src\n{}== state\n", self.tree(&self.s)).into_bytes());
        o.extend(bytes(&self.cf.join("state.tsv")));
        o.extend(b"== tmp\n");
        ls_a(&p.join("tmp")).iter().for_each(|x| o.extend(format!("{x}\n").into_bytes()));
        o.extend(format!("== outside\n{}", self.tree(&p.join("victim"))).into_bytes());
        ls_a(p).iter().for_each(|x| o.extend(format!("{x}\n").into_bytes()));
        if plain_file(&p.join("real-r.md")) {
            o.extend(format!("{}\n", cksum(&bytes(&p.join("real-r.md")))).into_bytes());
        }
        o
    }
    /// one case: set up from nothing, kit-rs run; its exit code and state
    fn side(&self, setup: Setup, args: &[String]) -> (i32, Vec<u8>) {
        rm_rf(&self.p);
        let _ = std::fs::create_dir_all(&self.p);
        self.base();
        let mut r = Run { cwd: None, env: vec![] };
        setup(self, &mut r);
        let mut env = r.env;
        env.extend(self.envs());
        env.push(format!("KIT_RS_LOG={}", s(&self.fall)));
        let mut a = vec![s(&self.c.kit_rs())];
        a.extend(args.iter().cloned());
        let rc = run_in(self.c, r.cwd.as_ref().unwrap_or(&self.s), &env, &a, None, &self.p.join("o"), &self.p.join("e"));
        self.c.w(&self.p.join("rc"), format!("{rc}\n"));
        chmod_u(&self.p, 0o700);
        (rc, self.state(rc))
    }
}

/// the temp folder's name; diff's times
fn nz(b: &[u8]) -> Vec<u8> {
    let t = String::from_utf8_lossy(b);
    let mut o = String::new();
    for l in t.split_inclusive('\n') {
        let (body, nl) = l.strip_suffix('\n').map(|x| (x, "\n")).unwrap_or((l, ""));
        let mut x = String::new();
        let mut rest = body;
        while let Some(i) = rest.find("kit-diff.") {
            x += &rest[..i + 9];
            rest = &rest[i + 9..];
            let n = rest.bytes().take_while(|c| c.is_ascii_alphanumeric()).count();
            if n > 0 {
                x += "X";
                rest = &rest[n..];
            }
        }
        x += rest;
        if (x.starts_with("--- ") || x.starts_with("+++ ")) && x[4..].contains('\t') {
            let i = 4 + x[4..].find('\t').unwrap();
            x.truncate(i);
        }
        o += &x;
        o += nl;
    }
    o.into_bytes()
}

fn none(_: &U, _: &mut Run) {}
fn out(u: &U, r: &mut Run) {
    r.cwd = Some(u.p.clone());
}
fn notinit(u: &U, r: &mut Run) {
    r.cwd = Some(u.p.clone());
    let _ = std::fs::remove_file(u.cf.join("machine.yaml"));
}
fn two(u: &U, _: &mut Run) {
    u.c.w(&u.s.join("rules/foo.md"), "x\n");
}
fn chg(u: &U, _: &mut Run) {
    let f = u.l.join("skills/foo");
    u.c.w(&f.join("SKILL.md"), u.c.read(&f.join("SKILL.md")) + "new line\n");
    u.c.w(&f.join("docs/b.md"), "e\n");
    let _ = std::fs::remove_file(f.join("scripts/x.sh"));
}
fn rel(u: &U, r: &mut Run) {
    chg(u, r);
    r.cwd = Some(u.s.join("rules"));
}
fn rchg(u: &U, _: &mut Run) {
    let f = u.l.join("rules/r.md");
    u.c.w(&f, u.c.read(&f) + "more\n");
}
fn other(u: &U, r: &mut Run) {
    chg(u, r);
    let f = u.s.join("skills/foo/SKILL.md");
    u.c.w(&f, u.c.read(&f) + "colleague\n");
}
fn never(u: &U, r: &mut Run) {
    chg(u, r);
    u.sk(&u.s.join("skills/bar"), "bar", "Run scripts/x.sh");
    u.sk(&u.l.join("skills/bar"), "bar", "new");
}
fn mchg(u: &U, _: &mut Run) {
    let f = u.l.join("mcp/m.yaml");
    u.c.w(&f, u.c.read(&f) + "args: [x]\n");
}
fn achg(u: &U, _: &mut Run) {
    let f = u.l.join("agents/a.md");
    u.c.w(&f, u.c.read(&f) + "more\n");
}
fn quiet(u: &U, r: &mut Run) {
    chg(u, r);
    r.env.push("QUIET=1".into());
}
fn noscr(u: &U, r: &mut Run) {
    chg(u, r);
    u.c.w(&u.l.join("skills/foo/SKILL.md"), "---\nname: foo\ndescription: d\n---\nno scripts\n");
}
// the item a link to a file elsewhere (written through it); an old "from" line with the source as typed (a link to it)
fn lnk(u: &U, r: &mut Run) {
    rchg(u, r);
    let _ = std::fs::rename(u.s.join("rules/r.md"), u.p.join("real-r.md"));
    ln_s(u.p.join("real-r.md"), &u.s.join("rules/r.md"));
}
fn oldst(u: &U, r: &mut Run) {
    rchg(u, r);
    ln_s(&u.s, &u.p.join("srclink"));
    let l = s(&u.p.join("srclink"));
    let st = u.c.read(&u.cf.join("state.tsv"));
    let st: String = st.lines().map(|x| {
        let mut f: Vec<String> = x.split('\t').map(String::from).collect();
        if f[0] == "from" && f.len() > 1 && f[1].starts_with("rule:r@") {
            f[1] = format!("rule:r@{l}");
        }
        f.join("\t") + "\n"
    }).collect();
    u.c.w(&u.cf.join("state.tsv"), st);
}
// what bash read its own way (kit-rs gave it back, till #357): what kit-rs says
fn cdp(u: &U, r: &mut Run) {
    chg(u, r);
    r.env.push(format!("CDPATH={}", s(&u.p)));
}
fn merr(u: &U, r: &mut Run) {
    r.cwd = Some(u.p.clone());
    let f = u.cf.join("machine.yaml");
    u.c.w(&f, u.c.read(&f) + "oops\n");
}
fn rost(u: &U, r: &mut Run) {
    chg(u, r);
    chmod(&u.cf.join("state.tsv"), 0o444);
}
fn rodst(u: &U, r: &mut Run) {
    chg(u, r);
    chmod(&u.s.join("skills/foo/scripts"), 0o555);
}
fn rorule(u: &U, r: &mut Run) {
    rchg(u, r);
    chmod(&u.s.join("rules/r.md"), 0o444);
}
fn unrd(u: &U, r: &mut Run) {
    chg(u, r);
    chmod(&u.l.join("skills/foo/docs/a.md"), 0o000);
}

pub fn run(c: &mut Ctx) {
    if c.win() {
        return c.skip("kit diff, update by kit-rs against bash's kept output: Linux's and macOS'");
    }
    umask022();
    as_umask022(&c.dir());
    let mut g = Gold::new(c, "rs-upd");
    if g.file.is_none() {
        return c.skip("no gold for this OS in tests/gold/rs-upd");
    }
    let t = c.dir();
    let p = t.join("upd");
    let h = p.join("home");
    let u = U { c, cf: h.join(".config/agentkit"), h, s: p.join("src"), l: p.join("lib"), fall: t.join("upd.fall"), p };
    c.w(&u.fall, "");
    let (l, sp) = (s(&u.l), s(&u.s));
    let lf = |x: &str| format!("{l}/{x}");
    let root = c.run("id", &["-u"]).text() == "0";
    let mut cases: Vec<(&str, Setup, Vec<String>)> = vec![];
    let mut add = |n: &'static str, f: Setup, a: &[&str]| cases.push((n, f, a.iter().map(|x| x.to_string()).collect()));
    // what it is told
    add("usage", none, &["update"]);
    add("usage_diff", none, &["diff", "foo"]);
    add("from_noval", none, &["update", "foo", "--from"]);
    add("to_noval", none, &["update", "foo", "--from", &l, "--to"]);
    add("config_noval", none, &["diff", "foo", "--from", &l, "--config"]);
    add("extra", none, &["update", "foo", "bar", "--from", &l]);
    add("badname", none, &["diff", "Foo", "--from", &lf("skills/foo")]);
    // a name with / or ..: refused, nothing outside removed or written
    add("dotdot", none, &["update", "skill", "../../victim", "--from", &lf("skills/foo"), "--force"]);
    add("dotdot_diff", none, &["diff", "skill", "../../victim", "--from", &lf("skills/foo")]);
    add("noto", none, &["diff", "foo", "--from", &lf("skills/foo"), "--to", "nowhere"]);
    add("to_name", out, &["diff", "foo", "--from", &lf("skills/foo"), "--to", "src"]);
    add("to_dir", out, &["diff", "foo", "--from", &lf("skills/foo"), "--to", &sp]);
    add("first_source", out, &["diff", "foo", "--from", &lf("skills/foo")]);
    add("notinit", notinit, &["diff", "foo", "--from", &lf("skills/foo")]);
    add("nokind", none, &["diff", "nothere", "--from", &l]);
    add("twokinds", two, &["update", "foo", "--from", &lf("skills/foo")]);
    add("nosuch", none, &["update", "rule", "nope", "--from", &lf("rules")]);
    add("url", none, &["diff", "foo", "--from", "https://git.example/x/y"]);
    add("scp", none, &["diff", "foo", "--from", "git@git.example:x/y.git"]);
    add("from_missing", none, &["diff", "foo", "--from", &s(&u.p.join("none"))]);
    add("skill_notdir", none, &["diff", "skill", "foo", "--from", &lf("rules/r.md")]);
    add("rule_nofile", none, &["diff", "rule", "r", "--from", &l]);
    add("rule_ext", none, &["diff", "rule", "r", "--from", &lf("notes.txt")]);
    add("rule_link", none, &["diff", "rule", "r", "--from", &lf("rules/lr.md")]);
    add("mcp_dir", none, &["diff", "m", "--from", &lf("mcp")]);
    // diff
    add("diff_same", none, &["diff", "foo", "--from", &lf("skills/foo")]);
    add("diff_skill", chg, &["diff", "foo", "--from", &lf("skills/foo")]);
    add("diff_rel", rel, &["diff", "skill", "foo", "--from", "../../lib/skills/foo"]);
    add("diff_rule", rchg, &["diff", "r", "--from", &lf("rules/r.md")]);
    add("diff_rule_same", none, &["diff", "rule", "r", "--from", &lf("rules")]);
    // update
    add("upd_skill", chg, &["update", "foo", "--from", &lf("skills/foo")]);
    add("upd_same", none, &["update", "foo", "--from", &lf("skills/foo")]);
    add("upd_changed", other, &["update", "foo", "--from", &lf("skills/foo")]);
    add("upd_force", other, &["update", "skill", "foo", "--from", &lf("skills/foo"), "--force"]);
    add("upd_never", never, &["update", "bar", "--from", &lf("skills/bar")]);
    add("upd_never_force", never, &["update", "bar", "--from", &lf("skills/bar"), "--force"]);
    add("upd_rule", rchg, &["update", "r", "--from", &lf("rules/r.md")]);
    add("upd_mcp", mchg, &["update", "mcp", "m", "--from", &lf("mcp")]);
    add("upd_agent", achg, &["update", "a", "--from", &lf("agents")]);
    add("upd_quiet", quiet, &["update", "foo", "--from", &lf("skills/foo")]);
    add("upd_noscripts", noscr, &["update", "foo", "--from", &lf("skills/foo")]);
    add("upd_link", lnk, &["update", "r", "--from", &lf("rules/r.md"), "--force"]);
    add("upd_oldstate", oldst, &["update", "r", "--from", &lf("rules/r.md")]);
    add("odd_cdpath", cdp, &["diff", "foo", "--from", &lf("skills/foo")]);
    add("odd_empty", none, &["diff", "", "foo", "--from", &lf("skills/foo")]);
    add("odd_dash", none, &["diff", "--bogus", "--from", &lf("skills/foo")]);
    add("odd_machine", merr, &["diff", "foo", "--from", &lf("skills/foo"), "--to", "src"]);
    if !root {
        add("odd_rostate", rost, &["update", "foo", "--from", &lf("skills/foo")]);
        add("odd_rodst", rodst, &["update", "foo", "--from", &lf("skills/foo")]);
        add("odd_rorule", rorule, &["update", "r", "--from", &lf("rules/r.md")]);
        add("odd_unreadable", unrd, &["diff", "foo", "--from", &lf("skills/foo")]);
    } else {
        c.say("skip: root (every file readable and writable to it)");
    }
    let (mut rs, mut bash): (HashMap<&str, String>, HashMap<&str, String>) = (HashMap::new(), HashMap::new());
    let (mut bad, mut did, mut n_case) = (String::new(), String::new(), 0);
    for (name, setup, args) in &cases {
        let want = g.next("case");
        let (rc, got) = u.side(*setup, args);
        if rc == 3 {
            did += &format!(" {name}({rc})");
        }
        n_case += 1;
        if want != got {
            bad += &format!(" {name}");
            c.say(&format!("  {name}:\n{}", first_diff(&want, &got)));
        }
        rs.insert(name, String::from_utf8_lossy(&got).into_owned());
        bash.insert(name, String::from_utf8_lossy(&want).into_owned());
    }
    let fall = c.read(&u.fall);
    c.check(&format!("kit diff, update: kit-rs the same as bash in all {n_case} cases (words, exit code, the source, state.tsv, TMPDIR, outside)"), bad.is_empty(), &[&bad]);
    c.check(&format!("kit diff, update: kit-rs did each itself (none 3){did}"), did.is_empty() && fall.is_empty(), &[&fall]);
    let r = |n: &str| rs.get(n).cloned().unwrap_or_default();
    let rc_is = |x: &str, n: i32| x.lines().any(|l| l == format!("== rc {n}"));
    // the source and state.tsv as after B
    let part = |x: &str| x.lines().skip_while(|l| *l != "== src").take_while(|l| *l != "== tmp").collect::<Vec<_>>().join("\n");
    let (cf, sf) = (s(&u.cf), s(&u.s));
    let odd = rc_is(&r("odd_cdpath"), 0)
        && r("odd_cdpath").lines().any(|l| l.starts_with('+'))
        && rc_is(&r("odd_empty"), 0)
        && rc_is(&r("odd_dash"), 1)
        && r("odd_dash").contains("kit: 名字只能用小寫英文、數字和 -：--bogus")
        && rc_is(&r("odd_machine"), 1)
        && r("odd_machine").contains("kit: 有一份 yaml 寫壞了，先修好再試：yaml: ")
        && (root
            || (["odd_rostate", "odd_rodst", "odd_rorule", "odd_unreadable"].iter().all(|x| rc_is(&r(x), 1))
                && r("odd_rostate").contains(&format!("kit: 沒辦法寫 {cf}/state.tsv"))
                && r("odd_rodst").contains(&format!("kit: 沒辦法讀或寫 {sf}/skills/foo/SKILL.md"))
                && r("odd_rorule").contains(&format!("kit: 沒辦法讀或寫 {sf}/rules/r.md"))
                && r("odd_unreadable").contains(&format!("kit: 讀不到 {l}/skills/foo/docs/a.md"))
                && part(&r("odd_unreadable")) == part(&r("diff_same"))));
    c.check(
        "kit diff, update: CDPATH and an empty word change nothing; a name starting with -, a yaml error, a file it cannot read or write: said, exit 1, the source and state.tsv as they were",
        odd,
        &[&r("odd_cdpath"), &r("odd_dash"), &r("odd_machine"), &r("odd_rostate"), &r("odd_unreadable")],
    );
    let dd = ["dotdot", "dotdot_diff"].iter().all(|n| {
        [bash.get(n).cloned().unwrap_or_default(), r(n)].iter().all(|x| rc_is(x, 1) && x.contains("名字只能用小寫英文、數字和 -：../../victim") && x.lines().any(|l| l.starts_with("./keep ")))
    });
    c.check("kit update (bash and kit-rs): a name with .. refused (exit 1), the folder outside it untouched, nothing written next to TMPDIR", dd, &[&r("dotdot"), &r("dotdot_diff")]);
    let nb = bash.get("nokind").cloned().unwrap_or_default();
    c.check(
        "kit diff (bash and kit-rs): no such item in the source: the source named (bash had set -u stop on $1)",
        nb.lines().any(|l| l == "kit: src 裡沒有 nothere") && !nb.contains("unbound") && r("nokind").lines().any(|l| l == "kit: src 裡沒有 nothere"),
        &[&nb, &r("nokind")],
    );
    let ds = r("diff_skill");
    c.check(
        "kit diff by kit-rs: diff -ru's own output (a line added, a file only in one), the same said",
        ds.lines().any(|l| l == "+new line")
            && ds.lines().any(|l| l.starts_with("Only in ") && l.contains("kit-diff.X/foo/docs: b.md"))
            && r("diff_same").lines().any(|l| l == "一樣，沒有要更新的")
            && r("diff_rule").lines().any(|l| l == "+more"),
        &[&ds, &r("diff_same"), &r("diff_rule")],
    );
    let us = r("upd_skill");
    let src_state = us.lines().skip_while(|l| *l != "== src").take_while(|l| *l != "== state").collect::<Vec<_>>().join("\n");
    let tmp = us.lines().skip_while(|l| *l != "== tmp").skip(1).take_while(|l| *l != "== outside").count();
    c.check(
        "kit update by kit-rs: the skill replaced (.md and scripts/ only, said), state.tsv its new hash, the temp folder taken away",
        us.lines().any(|x| x == format!("已更新 skills/foo/SKILL.md（在 src）。記得刪掉暫存的資料夾：{l}/skills/foo"))
            && us.contains("kit: 跳過 6 個檔案（只帶 .md、scripts/；不帶 LICENSE、README、.git）")
            && us.lines().any(|x| x.starts_with("./skills/foo/docs/b.md "))
            && !["LICENSE", "README", "CHANGELOG", "logo", "link.md", "notes", "pyc", "pyo", ".git", "DS_Store"].iter().any(|x| src_state.contains(x))
            && us.lines().any(|x| x.starts_with(&format!("from\tskill:foo@{sf}\t")))
            && tmp == 0,
        &[&us],
    );
    c.check(
        "kit update by kit-rs: changed since, never brought in: stopped (exit 1), nothing replaced; --force replaces",
        rc_is(&r("upd_changed"), 1)
            && r("upd_changed").contains("skill:foo 在 src 被改過")
            && r("upd_never").contains("skill:bar 不是這台用 kit new --from 帶進來的")
            && rc_is(&r("upd_force"), 0)
            && r("upd_never_force").lines().any(|x| x.starts_with("from\tskill:bar@")),
        &[&r("upd_changed"), &r("upd_never"), &r("upd_force"), &r("upd_never_force")],
    );
    chmod_u(&t, 0o700);
}
