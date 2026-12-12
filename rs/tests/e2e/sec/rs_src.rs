//! kit sync's sources in kit-rs (tests/sh/rs-src.sh; #291, rs/src/sync_src.rs): fetch_source, the signed approvals,
//! add_includes. Each case is set up from nothing (fixed commit dates: the same commits), then kit sync run once with kit-rs
//! (through unix/kit, KIT_RS=kit-rs): its stdout, stderr and exit code, machine.yaml, state.tsv's approvals line and each clone's
//! commit and status compared with what bash did, kept in tests/gold/rs-src (lib.sh's gold, #357): this run's commits and the
//! plan's hash in it as @Cn@, @PLANn@. A case's kit sync and kit approve before it: kit-rs's.
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};
#[path = "../g4_util.rs"]
mod util;
use util::*;

struct S<'a> {
    c: &'a Ctx,
    /// the case's folder (sc), the states (sres), kit-rs's exit 3 log, the keys
    p: PathBuf,
    r: PathBuf,
    fall: PathBuf,
    k: PathBuf,
    h: PathBuf,
    cf: PathBuf,
    kit: String,
    rs: String,
}

/// what a case's setup adds to its kit sync's environment
type Setup = fn(&S, &mut Vec<String>);

impl S<'_> {
    fn git(&self, d: &Path, a: &[&str]) -> String {
        let ds = s(d);
        let mut v = vec!["-C", ds.as_str()];
        v.extend(a);
        self.c.run("git", &v).text().to_string()
    }
    fn ps(&self, x: &str) -> String {
        s(&self.p.join(x))
    }
    fn add(&self, f: &Path, t: &str) {
        self.c.w(f, self.c.read(f) + t);
    }
    /// a bare repo P/up/NAME.git with kit.yaml and a rule; its work copy P/w/NAME
    fn up(&self, n: &str, y: &str) {
        let w = self.p.join("w").join(n);
        self.c.w(&w.join("kit.yaml"), y);
        self.c.w(&w.join(format!("rules/r-{n}.md")), format!("Rule of {n}.\n"));
        self.git(&w, &["init", "-q", "-b", "main"]);
        self.git(&w, &["add", "-A"]);
        self.git(&w, &["commit", "-qm", "v1"]);
        let b = self.ps(&format!("up/{n}.git"));
        self.c.run("git", &["clone", "-q", "--bare", &s(&w), &b]);
        self.git(&w, &["remote", "add", "origin", &b]);
    }
    fn upc(&self, n: &str, l: &str) {
        let w = self.p.join("w").join(n);
        self.add(&w.join(format!("rules/r-{n}.md")), &format!("{l}\n"));
        self.git(&w, &["commit", "-qam", l]);
        self.git(&w, &["push", "-q", "origin", "main"]);
    }
    /// machine.yaml listing SOURCES (APPR: approvals= and signers= too, signers SIGNERS or the allowed ones)
    fn machine(&self, src: &[&str], appr: Option<&str>) {
        let mut m = String::from("# written by kit - use kit add / kit rm instead of editing\nsources:            # earlier sources win when names repeat\n");
        src.iter().for_each(|x| m += &format!("  - {x}\n"));
        m += "added: []\nremoved: []    # kit rm; sync will not add these back\n";
        if let Some(sg) = appr {
            m += &format!("# only signed, approved versions of the sources are used (kit approve)\napprovals: file://{}/up/appr.git\nsigners: {sg}\n", s(&self.p));
        }
        self.c.w(&self.cf.join("machine.yaml"), m);
    }
    fn signers(&self) -> String {
        s(&self.k.join("allowed_signers"))
    }
    fn a_url(&self) -> String {
        format!("file://{}/up/A.git", s(&self.p))
    }
    fn base(&self) {
        let p = s(&self.p);
        for d in [&self.h, &self.p.join("up"), &self.p.join("w")] {
            let _ = std::fs::create_dir_all(d);
        }
        self.c.w(&self.p.join("w/A/skills/sa/SKILL.md"), "---\nname: sa\ndescription: a skill\n---\nv1\n");
        self.up("A", &format!("name: A\nallowed_hosts: [gitea.example]\ninclude: [{p}/localC, file://{p}/up/D.git]\nrequired:\n  skills: [sa]\n"));
        self.up("D", &format!("name: D\ninclude: [file://{p}/up/E.git]\n"));
        self.up("E", "name: E\n");
        self.c.w(&self.p.join("localC/kit.yaml"), "name: C\n");
        self.c.w(&self.p.join("localC/rules/r-c.md"), "Rule C.\n");
        self.machine(&[&self.a_url()], None);
    }
    /// kit (unix/kit) with KIT_RS=RS, HOME the case's, in P: its exit code, stdout and stderr in P/o, P/e
    fn ks(&self, rs: &str, env: &[String], args: &[&str], o: &str, e: &str) -> i32 {
        let mut en = vec![format!("HOME={}", s(&self.h)), format!("KIT_RS={rs}"), format!("KIT_RS_LOG={}", s(&self.fall))];
        en.extend(env.iter().cloned());
        let mut a = vec![self.kit.clone(), "sync".into()];
        a.extend(args.iter().map(|x| x.to_string()));
        run_in(self.c, &self.p, &en, &a, None, &self.p.join(o), &self.p.join(e))
    }
    /// kit-rs (through unix/kit) ARGS for a setup, its words not kept
    fn kb(&self, home: bool, args: &[&str]) {
        let mut en = vec![format!("KIT_RS={}", self.rs)];
        if home {
            en.push(format!("HOME={}", s(&self.h)));
        }
        let mut a = vec![self.kit.clone()];
        a.extend(args.iter().map(|x| x.to_string()));
        let n = self.p.join(".kb");
        run_in(self.c, &self.c.dir(), &en, &a, None, &n, &n);
        let _ = std::fs::remove_file(n);
    }
    fn synced(&self) {
        self.ks(&self.rs, &[], &[], ".so", ".se");
        let _ = std::fs::remove_file(self.p.join(".so"));
        let _ = std::fs::remove_file(self.p.join(".se"));
    }
    /// approvals: a repo the approver signs (kit approve), A's, D's and E's commits in it
    fn appr(&self) {
        let w = self.p.join("w/appr");
        let _ = std::fs::create_dir_all(&w);
        self.git(&w, &["init", "-q"]);
        self.git(&w, &["commit", "-q", "--allow-empty", "-m", "start"]);
        let b = self.ps("up/appr.git");
        self.c.run("git", &["clone", "-q", "--bare", &s(&w), &b]);
        self.git(&w, &["remote", "add", "origin", &b]);
        for x in ["A", "D", "E"] {
            self.c.run("git", &["clone", "-q", &self.ps(&format!("up/{x}.git")), &self.ps(&format!("sign/{x}"))]);
        }
        let key = s(&self.k.join("key"));
        self.kb(false, &["approve", &s(&w), &self.ps("sign/A"), &self.ps("sign/D"), &self.ps("sign/E"), "--key", &key, "--yes"]);
        self.git(&w, &["push", "-q", "origin", "HEAD"]);
        self.machine(&[&self.a_url()], Some(&self.signers()));
    }
    /// machine.yaml's lines, F each one
    fn sed_m(&self, f: impl Fn(&str) -> String) {
        let m = self.cf.join("machine.yaml");
        let t: String = self.c.read(&m).lines().map(|l| f(l) + "\n").collect();
        self.c.w(&m, t);
    }
    /// what a case leaves (XC: its words not: only the code and files)
    fn state(&self, rc: i32, xc: bool) -> Vec<u8> {
        let mut o = format!("== rc {rc}\n").into_bytes();
        if !xc {
            o.extend(b"== stdout\n");
            o.extend(bytes(&self.p.join("o")));
            o.extend(b"== stderr\n");
            o.extend(dry_x(&bytes(&self.p.join("e"))));
        }
        o.extend(b"== machine.yaml\n");
        o.extend(bytes(&self.cf.join("machine.yaml")));
        o.extend(b"== state\n");
        for l in self.c.read(&self.cf.join("state.tsv")).lines().filter(|l| l.starts_with("approvals")) {
            o.extend(format!("{l}\n").into_bytes());
        }
        let ak = self.h.join("agentkit");
        let mut ds = glob(&ak);
        ds.push(ak.join(".approvals"));
        for d in ds.iter().filter(|d| d.is_dir()) {
            o.extend(format!("== {}\n", d.file_name().unwrap().to_string_lossy()).into_bytes());
            for a in [&["rev-parse", "HEAD"][..], &["status", "--porcelain"]] {
                let t = self.git(d, a);
                if !t.is_empty() {
                    o.extend(format!("{t}\n").into_bytes());
                }
            }
        }
        o
    }
    /// one case's kit-rs side: set up from nothing, kit sync ARGS run (@HASH: P/hash's), its state
    fn side(&self, setup: Setup, args: &[&str], env: &[String], xc: bool) -> Vec<u8> {
        rm_rf(&self.p);
        let _ = std::fs::create_dir_all(&self.p);
        self.base();
        let mut en = env.to_vec();
        setup(self, &mut en);
        let hash = self.c.read(&self.p.join("hash")).trim_end_matches('\n').to_string();
        let a: Vec<&str> = args.iter().map(|x| if *x == "@HASH" { hash.as_str() } else { x }).collect();
        let rc = self.ks(&self.rs, &en, &a, "o", "e");
        self.c.w(&self.p.join("rc"), format!("{rc}\n"));
        self.state(rc, xc)
    }
}

/// sed 's#kit-dry\.[A-Za-z0-9]*#kit-dry.X#g'
fn dry_x(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"kit-dry.") {
            o.extend(b"kit-dry.X");
            i += 8;
            while i < b.len() && b[i].is_ascii_alphanumeric() {
                i += 1;
            }
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    o
}

/// DIR/* as sh lists it (no dot names; byte order, as the gold's LC_ALL=C run)
fn glob(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).filter(|p| !p.file_name().unwrap().to_string_lossy().starts_with('.')).collect()).unwrap_or_default();
    v.sort();
    v
}

fn none(_: &S, _: &mut Vec<String>) {}
fn newer(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.upc("A", "v2 of A");
    u.upc("E", "v2 of E");
}
fn diverged(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.upc("A", "v2 of A");
    let a = u.h.join("agentkit/A");
    u.add(&a.join("rules/r-A.md"), "mine\n");
    u.git(&a, &["commit", "-qam", "mine"]);
}
fn dirty(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.upc("A", "v2 of A");
    u.add(&u.h.join("agentkit/A/rules/r-A.md"), "mine\n");
}
fn nosrc(u: &S, _: &mut Vec<String>) {
    u.machine(&[&u.a_url(), &format!("file://{}", u.ps("up/missing.git"))], None);
}
fn nodir(u: &S, _: &mut Vec<String>) {
    u.machine(&[&u.ps("nowhere"), &u.a_url()], None);
}
fn host(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.machine(&[&u.a_url(), "https://evil.example/x.git"], None);
}
fn signed(u: &S, _: &mut Vec<String>) {
    u.appr();
}
fn signed2(u: &S, _: &mut Vec<String>) {
    u.appr();
    u.synced();
    u.upc("A", "unapproved");
}
fn unappr(u: &S, _: &mut Vec<String>) {
    u.appr();
    u.up("F", "name: F\n");
    u.machine(&[&u.a_url(), &format!("file://{}", u.ps("up/F.git"))], Some(&u.signers()));
}
fn forged(u: &S, e: &mut Vec<String>) {
    signed2(u, e);
    let w = u.p.join("w/appr");
    let f = w.join("approved.txt");
    let t: String = u.c.read(&f).lines().map(|l| if l.starts_with("serial: ") { "serial: 9\n".to_string() } else { format!("{l}\n") }).collect();
    u.c.w(&f, t);
    u.git(&w, &["commit", "-qam", "forged"]);
    u.git(&w, &["push", "-q", "origin", "HEAD"]);
}
fn badkey(u: &S, _: &mut Vec<String>) {
    u.appr();
    u.synced();
    let w = u.p.join("w/appr");
    let _ = std::fs::remove_file(w.join("approved.txt.sig"));
    let n = w.join(".kb");
    let a: Vec<String> = ["ssh-keygen", "-Y", "sign", "-q", "-f", &s(&u.k.join("bad")), "-n", "agentkit", "approved.txt"].iter().map(|x| x.to_string()).collect();
    run_in(u.c, &w, &[], &a, None, &n, &n);
    let _ = std::fs::remove_file(n);
    u.git(&w, &["add", "-A"]);
    u.git(&w, &["commit", "-qm", "bad"]);
    u.git(&w, &["push", "-q", "origin", "HEAD"]);
}
fn nosigners(u: &S, _: &mut Vec<String>) {
    u.appr();
    u.machine(&[&u.a_url()], Some(&u.ps("none")));
}
fn older(u: &S, _: &mut Vec<String>) {
    u.appr();
    u.c.w(&u.cf.join("state.tsv"), "approvals\tserial\t7\n");
}
fn modified(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.add(&u.h.join(".claude/skills/sa/SKILL.md"), "mine\n");
}
fn held(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.kb(true, &["hold", "skill", "sa"]);
    let w = u.p.join("w/A");
    u.add(&w.join("skills/sa/SKILL.md"), "v2\n");
    u.git(&w, &["commit", "-qam", "sa2"]);
    u.git(&w, &["push", "-q", "origin", "main"]);
}
/// newer, and --dry-run's hash in P/hash (kit-rs's: bash's was the same, the case dry's)
fn hashed(u: &S, e: &mut Vec<String>) {
    newer(u, e);
    u.ks(&u.rs, &[], &["--dry-run"], ".ho", ".he");
    let h: String = u.c.read(&u.p.join(".ho")).lines().filter_map(|l| l.find("--expect ").map(|i| l[i + 9..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>() + "\n")).collect();
    u.c.w(&u.p.join("hash"), h);
    let _ = std::fs::remove_file(u.p.join(".ho"));
    let _ = std::fs::remove_file(u.p.join(".he"));
}
fn gone(u: &S, _: &mut Vec<String>) {
    u.synced();
    let (w, p) = (u.p.join("w/A"), s(&u.p));
    u.c.w(&w.join("kit.yaml"), format!("name: A\nallowed_hosts: [gitea.example]\ninclude: [{p}/localC, file://{p}/up/D.git]\n"));
    u.git(&w, &["commit", "-qam", "nosa"]);
    u.git(&w, &["push", "-q", "origin", "main"]);
    u.add(&u.h.join(".claude/skills/sa/SKILL.md"), "mine\n");
}
fn regdir(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.c.w(&u.cf.join("dirs"), format!("{}\n", u.ps("proj")));
}
fn regdir2(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.c.w(&u.p.join("proj/.agentkit"), "skill:sa\n");
    u.c.w(&u.cf.join("dirs"), format!("{}\n", u.ps("proj")));
}
fn oddnames(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.add(&u.cf.join("machine.yaml"), "added: [\"skill:sa x\", \"skill:s*\"]\n");
}
fn badmachine(u: &S, _: &mut Vec<String>) {
    u.synced();
    u.add(&u.cf.join("machine.yaml"), "added: [x\n");
}
/// approved.txt swapped for a list nobody signed (A's unapproved commit) once its signature checks out (the ssh-keygen here)
fn swapped(u: &S, e: &mut Vec<String>) {
    signed2(u, e);
    let a = u.git(&u.p.join("w/A"), &["rev-parse", "HEAD"]);
    let t: String = u.c.read(&u.p.join("w/appr/approved.txt")).lines().map(|l| if l.starts_with("A ") { format!("A {a}\n") } else { format!("{l}\n") }).collect();
    u.c.w(&u.p.join("forged.txt"), t);
    e.push(format!("SWAP_FROM={}", u.ps("forged.txt")));
    e.push(format!("SWAP_TO={}", s(&u.h.join("agentkit/.approvals/approved.txt"))));
}
fn oddserial(u: &S, _: &mut Vec<String>) {
    u.appr();
    u.c.w(&u.cf.join("state.tsv"), "approvals\tserial\tx7\n");
}
// (an approvals line written wrong, its value not read: kit stops, no source moved to an unsigned commit)
fn badappr(u: &S, e: &mut Vec<String>) {
    signed2(u, e);
    u.c.w(&u.r.join("badappr-v1"), u.git(&u.p.join("sign/A"), &["rev-parse", "HEAD"]) + "\n");
    u.sed_m(|l| if l.starts_with("approvals: ") { "approvals: [oops".into() } else { l.into() });
}
// (the same with a source that is a folder, nothing to fetch, and an include to add: machine.yaml not written again)
fn badappr_inc(u: &S, _: &mut Vec<String>) {
    u.machine(&[&u.ps("w/A")], None);
    u.add(&u.cf.join("machine.yaml"), "approvals:\n");
}
// (machine.yaml with a UTF-8 BOM and approvals: its first line, as PowerShell 5's UTF8 writes it)
fn bomappr(u: &S, e: &mut Vec<String>) {
    unappr(u, e);
    let m = u.c.read(&u.cf.join("machine.yaml"));
    let ap = |l: &&str| l.starts_with("approvals:") || l.starts_with("signers:");
    let mut t = String::from("\u{feff}");
    m.lines().filter(ap).for_each(|l| t += &format!("{l}\n"));
    m.lines().filter(|l| !ap(l)).for_each(|l| t += &format!("{l}\n"));
    u.c.w(&u.cf.join("machine.yaml"), t);
}
// (approvals written another way: quoted, a space before the colon, indented under another key)
fn appr_quote(u: &S, e: &mut Vec<String>) {
    unappr(u, e);
    u.sed_m(|l| l.strip_prefix("approvals:").map(|r| format!("\"approvals\":{r}")).unwrap_or(l.into()));
}
fn appr_space(u: &S, e: &mut Vec<String>) {
    unappr(u, e);
    u.sed_m(|l| l.strip_prefix("approvals:").map(|r| format!("approvals :{r}")).unwrap_or(l.into()));
}
fn appr_indent(u: &S, e: &mut Vec<String>) {
    unappr(u, e);
    u.sed_m(|l| l.strip_prefix("approvals:").map(|r| format!("x:\n  approvals:{r}")).unwrap_or(l.into()));
}
fn emptysrc(u: &S, _: &mut Vec<String>) {
    u.machine(&[&u.a_url(), "\"\""], None);
}
fn badsync(u: &S, _: &mut Vec<String>) {
    u.add(&u.cf.join("machine.yaml"), "added: [x\n");
}

pub fn run(c: &mut Ctx) {
    if c.win() {
        return c.skip("kit sync's sources by kit-rs against bash's kept output: Linux's");
    }
    umask022();
    let mut g = Gold::new(c, "rs-src");
    if g.file.is_none() {
        return c.skip("no gold for this OS in tests/gold/rs-src");
    }
    let t = c.dir();
    for (k, v) in [("GIT_AUTHOR_DATE", "1700000000 +0000"), ("GIT_COMMITTER_DATE", "1700000000 +0000"), ("GIT_AUTHOR_NAME", "t"), ("GIT_AUTHOR_EMAIL", "t@t"), ("GIT_COMMITTER_NAME", "t"), ("GIT_COMMITTER_EMAIL", "t@t")] {
        c.env(k, v);
    }
    c.unenv("KIT_RS");
    // an ssh-keygen that, once a signature checks out, swaps approved.txt for SWAP_FROM (a list nobody signed): kit must read
    // the bytes it checked, not the file again (first on PATH: the real one for everything else)
    let real = c.run("sh", &["-c", "command -v ssh-keygen"]).text().to_string();
    let sk = c.bin().join("ssh-keygen");
    c.w(&sk, format!("#!/bin/sh\n\"{real}\" \"$@\"; s=$?\n[ \"$1 $2 $s\" != \"-Y verify 0\" ] || [ ! -f \"${{SWAP_FROM:-/nonexistent}}\" ] || cp \"$SWAP_FROM\" \"$SWAP_TO\"\nexit $s\n"));
    chmod(&sk, 0o755);
    // the key that signs the approvals, made once
    let k = t.join("skey");
    let _ = std::fs::create_dir_all(&k);
    for (n, cm) in [("key", "approver"), ("bad", "other")] {
        c.run("ssh-keygen", &["-q", "-t", "ed25519", "-N", "", "-C", cm, "-f", &s(&k.join(n))]);
    }
    c.w(&k.join("allowed_signers"), format!("jay namespaces=\"agentkit\" {}\n", c.read(&k.join("key.pub")).trim_end_matches('\n')));
    let p = t.join("sc");
    let h = p.join("home");
    let u = S { c, cf: h.join(".config/agentkit"), h, r: t.join("sres"), fall: t.join("src.fall"), k, kit: s(&c.repo().join("unix/kit")), rs: s(&c.kit_rs()), p };
    let _ = std::fs::create_dir_all(&u.r);
    c.w(&u.fall, "");
    let gs0 = g.subs.clone();
    let (mut n_case, mut bad) = (0, String::new());
    let mut case = |name: &str, setup: Setup, args: &[&str], env: &[&str], xc: bool, g: &mut Gold| {
        let env: Vec<String> = env.iter().map(|x| x.to_string()).collect();
        let got = u.side(setup, args, &env, xc);
        let rs = String::from_utf8_lossy(&got).into_owned();
        // (the commits (kit.yaml's paths, the approvals' signature in them) and the plan's hash: this run's, @Cn@, @PLANn@)
        g.subs = gs0.clone();
        let mut repos = vec![];
        for d in ["up", "w", "sign"] {
            repos.extend(glob(&u.p.join(d)).into_iter().filter(|x| d != "up" || x.to_string_lossy().ends_with(".git")));
        }
        repos.extend(glob(&u.h.join("agentkit")));
        repos.push(u.h.join("agentkit/.approvals"));
        g.commits(c, &repos);
        let mut plans: Vec<String> = vec![];
        let hs = c.read(&u.p.join("hash"));
        for x in rs.lines().filter_map(|l| l.split_once("清單的雜湊：").and_then(|(_, r)| r.split_once('。')).map(|(d, _)| d)).filter(|d| d.chars().all(|c| c.is_ascii_digit())).chain(hs.lines()) {
            if !x.trim().is_empty() && !plans.iter().any(|y| y == x) {
                plans.push(x.to_string());
            }
        }
        for (i, x) in plans.iter().enumerate() {
            g.add(&format!("PLAN{}", i + 1), x);
        }
        let want = g.next("case");
        c.w(&u.r.join(format!("{name}-rs")), &got);
        c.w(&u.r.join(format!("{name}-gold")), &want);
        n_case += 1;
        if want != got {
            bad += &format!(" {name}");
            c.say(&format!("  {name} (kit sync {}):\n{}", args.join(" "), first_diff(&want, &got)));
        }
    };
    case("first", none, &[], &[], false, &mut g);
    case("first-json", none, &["--json"], &[], false, &mut g);
    case("dry", none, &["--dry-run"], &[], false, &mut g);
    case("quiet", none, &[], &["QUIET=1"], false, &mut g);
    case("newer", newer, &[], &[], false, &mut g);
    case("diverged", diverged, &[], &[], false, &mut g);
    case("dirty", dirty, &[], &[], false, &mut g);
    case("nosrc", nosrc, &[], &[], false, &mut g);
    case("nosrc-json", nosrc, &["--json"], &[], false, &mut g);
    case("nodir", nodir, &[], &[], false, &mut g);
    case("nodir-json", nodir, &["--json"], &[], false, &mut g);
    case("host", host, &[], &[], false, &mut g);
    case("host-json", host, &["--json"], &[], false, &mut g);
    case("signed", signed, &[], &[], false, &mut g);
    case("signed2", signed2, &[], &[], false, &mut g);
    case("unappr", unappr, &[], &[], false, &mut g);
    case("unappr-json", unappr, &["--json"], &[], false, &mut g);
    case("forged", forged, &[], &[], false, &mut g);
    case("badkey", badkey, &[], &[], false, &mut g);
    case("nosigners", nosigners, &[], &[], false, &mut g);
    case("older", older, &[], &[], false, &mut g);
    case("oddserial", oddserial, &[], &[], true, &mut g);
    case("oddserial-json", oddserial, &["--json"], &[], true, &mut g);
    case("emptysrc", emptysrc, &[], &[], true, &mut g);
    case("badappr", badappr, &[], &[], true, &mut g);
    // (each case's states: in R, name-rs and name-gold)
    let r = |n: &str| c.read(&u.r.join(n));
    let has_line = |x: &str, l: &str| x.lines().any(|y| y == l);
    let rc1 = |x: &str| x.lines().any(|l| l.starts_with("== rc 1"));
    {
        let v1 = c.read(&u.r.join("badappr-v1")).trim_end_matches('\n').to_string();
        let (b, rr) = (r("badappr-gold"), r("badappr-rs"));
        c.check(
            "kit sync: machine.yaml's approvals line written wrong: kit stops (1), A stays at its approved commit",
            rc1(&b) && rc1(&rr) && has_line(&rr, &v1),
            &[&b, &rr, &v1],
        );
    }
    case("badappr_inc", badappr_inc, &[], &[], false, &mut g);
    {
        let ok = ["gold", "rs"].iter().all(|x| {
            let v = r(&format!("badappr_inc-{x}"));
            rc1(&v) && v.contains("先不改 machine.yaml") && has_line(&v, "approvals:")
        });
        c.check("kit sync: an approvals line written wrong and an include to add: kit stops (1), the line still there", ok, &[&r("badappr_inc-gold"), &r("badappr_inc-rs")]);
    }
    case("badsync", badsync, &[], &[], true, &mut g);
    case("bomappr", bomappr, &[], &[], false, &mut g);
    {
        let ok = ["gold", "rs"].iter().all(|x| {
            let v = r(&format!("bomappr-{x}"));
            v.contains("還沒核准") && !has_line(&v, "== F")
        });
        c.check("kit sync: machine.yaml with a BOM, approvals: its first line: the approvals still read, the unapproved source not cloned", ok, &[&r("bomappr-gold"), &r("bomappr-rs")]);
    }
    case("appr_quote", appr_quote, &[], &[], false, &mut g);
    case("appr_space", appr_space, &[], &[], false, &mut g);
    case("appr_indent", appr_indent, &[], &[], false, &mut g);
    {
        let ok = ["gold", "rs"].iter().all(|x| {
            let v = |c: &str| r(&format!("{c}-{x}"));
            v("appr_space").contains("還沒核准")
                && ["appr_quote", "appr_indent"].iter().all(|c| rc1(&v(c)) && v(c).contains("approvals 讀不出值"))
                && ["appr_quote", "appr_space", "appr_indent"].iter().all(|c| !has_line(&v(c), "== F"))
        });
        c.check(
            "kit sync: approvals quoted, with a space before the colon, indented under another key: read (F not approved) or stopped, F never cloned",
            ok,
            &[&r("appr_quote-rs"), &r("appr_space-rs"), &r("appr_indent-rs")],
        );
    }
    case("swapped", swapped, &[], &[], false, &mut g);
    {
        let v1 = u.git(&u.p.join("sign/A"), &["rev-parse", "HEAD"]);
        let fa: String = c.read(&u.p.join("forged.txt")).lines().filter_map(|l| l.strip_prefix("A ")).map(|x| x.to_string()).collect::<Vec<_>>().join("\n");
        let ap = c.read(&u.h.join("agentkit/.approvals/approved.txt"));
        let ok = has_line(&ap, &format!("A {fa}"))
            && ["swapped-gold", "swapped-rs"].iter().all(|f| {
                let v = r(f);
                has_line(&v, &v1) && !v.contains("A 換到核准的版本")
            });
        c.check("kit sync: approved.txt swapped after its signature was checked: the list read is the one checked, A stays at its approved commit", ok, &[&ap, &r("swapped-rs")]);
    }
    case("modified", modified, &["--dry-run"], &[], false, &mut g);
    case("modified-force", modified, &["--force", "--dry-run"], &[], false, &mut g);
    case("held", held, &["--dry-run"], &[], false, &mut g);
    case("held-all", held, &[], &[], false, &mut g);
    case("gone", gone, &["--dry-run"], &[], false, &mut g);
    case("gone-force", gone, &["--dry-run", "--force"], &[], false, &mut g);
    case("expect", hashed, &["--expect", "@HASH"], &[], false, &mut g);
    case("expect-bad", hashed, &["--expect", "123"], &[], false, &mut g);
    case("expect-bad-json", hashed, &["--expect", "123", "--json"], &[], false, &mut g);
    case("regdir", regdir, &["--dry-run"], &[], false, &mut g);
    case("regdir2", regdir2, &["--dry-run"], &[], false, &mut g);
    case("oddnames", oddnames, &["--dry-run"], &[], false, &mut g);
    case("badmachine", badmachine, &["--dry-run"], &[], true, &mut g);
    drop(case);
    c.check(&format!("kit sync's sources: kit-rs the same as bash in all {n_case} cases (fetched, the approved commits, the includes added, its words)"), bad.is_empty(), &[&bad]);
    let fall = c.read(&u.fall);
    let nfall = |k: &str| fall.lines().filter(|l| l.starts_with(k)).count();
    let ps = s(&u.p);
    c.check(
        "kit sync's sources: kit-rs did them all (the includes' chain added, the approved commit taken; a serial not a number, machine.yaml with an error or an empty source line: its own words, bash's exit code and files), never bash's",
        r("first-rs").contains(&format!("加了來源 file://{ps}/up/E.git")) && r("signed-rs").contains("換到核准的版本") && nfall("sync-src") == 0,
        &[&r("first-rs"), &fall],
    );
    // kit-rs sync-fetch run by itself (no KIT_RS_MACHINE, KIT_RS_SRC, KIT_RS_APPROVALS from unix/kit): machine.yaml's as kit sync
    // writes it
    rm_rf(&u.p);
    let _ = std::fs::create_dir_all(&u.p);
    u.base();
    u.synced();
    let m_bash = c.read(&u.cf.join("machine.yaml"));
    rm_rf(&u.p);
    let _ = std::fs::create_dir_all(&u.p);
    u.base();
    let rc = run_in(c, &u.p, &[format!("HOME={}", s(&u.h))], &[u.rs.clone(), "sync-fetch".into()], None, &u.p.join("o"), &u.p.join("e"));
    let m = c.read(&u.cf.join("machine.yaml"));
    c.check(
        "kit-rs sync-fetch with nothing from unix/kit: the sources fetched and the includes added as kit sync does",
        rc == 0 && !m_bash.is_empty() && m == m_bash && u.h.join("agentkit/E/.git").is_dir(),
        &[&rc, &m, &m_bash, &c.read(&u.p.join("e"))],
    );
    rm_rf(&u.p);
    let _ = std::fs::create_dir_all(u.p.join("h"));
    let o = u.p.join("x");
    run_in(c, &u.p, &[format!("HOME={}", u.ps("h"))], &["sh".into(), "-c".into(), "\"$0\" sync-fetch 2>&1; echo \".$?\"".into(), u.rs.clone()], None, &o, &o);
    let x = c.read(&o).trim_end_matches('\n').to_string();
    c.check("kit-rs sync-fetch not set up: need_init's words, exit 5 (unix/kit: 1)", x == "kit: 還沒設定：先打  kit init <網址或資料夾>\n.5", &[&x]);
    let ok = r("modified-rs").contains("你改過：跳過")
        && r("held-rs").contains("固定在這一版")
        && r("gone-rs").contains("不再要了，但你改過")
        && r("expect-rs").lines().any(|l| l.starts_with("== rc 0"))
        && r("expect-bad-json-rs").contains("plan-changed")
        && r("regdir2-rs").contains("proj/.claude/skills/sa")
        && r("oddnames-rs").contains("/x：來源裡找不到")
        && nfall("sync-plan") == 0;
    c.check(
        "kit sync --dry-run and --expect: kit-rs's list and hash (a skill you changed, one held, one not wanted any more, a folder of its own, names split and globbed, machine.yaml with an error), never bash's",
        ok,
        &[&r("modified-rs"), &r("held-rs"), &r("gone-rs"), &fall],
    );
    c.check(
        "kit sync's sources: a forged list and another key refused by kit-rs too (the source stays)",
        r("forged-rs").contains("簽章不對") && r("badkey-rs").contains("簽章不對"),
        &[&r("forged-rs"), &r("badkey-rs")],
    );
    // ---------- a source's kit.yaml (or machine.yaml) written wrong or not readable: kit sync stops, the team's deny and required
    // items stay (#369) ----------
    rm_rf(&u.p);
    let _ = std::fs::create_dir_all(&u.p);
    u.base();
    let wa = u.p.join("w/A");
    let yk = |y: &str| {
        c.w(&wa.join("kit.yaml"), y);
        u.git(&wa, &["commit", "-qam", "yk"]);
        u.git(&wa, &["push", "-q", "origin", "main"]);
    };
    // (cd H && cat FILES 2>&1): each file, or a line saying it is not there
    let snap = || {
        [".claude/settings.json", ".claude/skills/sa/SKILL.md", ".claude/CLAUDE.md", ".config/agentkit/state.tsv", ".config/agentkit/machine.yaml"]
            .iter()
            .map(|f| std::fs::read(u.h.join(f)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(|_| format!("cat: {f}: none\n")))
            .collect::<String>()
    };
    // kit sync ARGS (kit-rs, through unix/kit) 2>&1, then ".rc"
    let s1 = |args: &[&str]| {
        let o = u.p.join(".s1");
        let mut a = vec!["sh".to_string(), "-c".into(), "\"$0\" sync \"$@\" 2>&1; echo \".$?\"".into(), u.kit.clone()];
        a.extend(args.iter().map(|x| x.to_string()));
        run_in(c, &u.p, &[format!("HOME={}", s(&u.h)), format!("KIT_RS={}", u.rs), format!("KIT_RS_LOG={}", s(&u.fall))], &a, None, &o, &o);
        c.read(&o).trim_end_matches('\n').to_string()
    };
    let st = |x: &str, rc: &str| x.ends_with(rc);
    let good = "name: A\nrequired:\n  skills: [sa]\n  tools:\n    deny: [mcp__evil__x]\n";
    yk(good);
    s1(&[]);
    let dn0 = snap();
    let ok0 = c.read(&u.h.join(".claude/settings.json")).lines().filter(|l| l.contains("mcp__evil__x")).count();
    yk("name: A\nallowed_hosts [x]\nrequired:\n  skills: [sa]\n  tools:\n    deny: [mcp__evil__x]\n");
    let a = s1(&[]);
    let dn1 = snap();
    let b = s1(&["--json"]);
    let cc = s1(&["--dry-run"]);
    let dn2 = snap();
    let hs = s(&u.h);
    let wa_ok = a.find(&format!("有一份 yaml 寫壞了，先修好再試：yaml: {hs}/agentkit/A/kit.yaml:2: ")).is_some_and(|i| a[i..].contains("已經裝好的都留著")) && st(&a, ".1");
    c.check(
        "kit sync: a source's kit.yaml written wrong: stops (1), says which file; the team's deny, its skill and kit's state as they were",
        ok0 >= 1 && wa_ok && dn0 == dn1 && b.contains("\"code\": \"bad_yaml\"") && st(&b, ".1") && st(&cc, ".1") && dn0 == dn2,
        &[&a, &b, &cc],
    );
    yk("name: A\nrequired:\n  skills: [sa]\n  tools:\n    deny: [mcp__evil__x, mcp__evil__y]\n");
    let x = s1(&[]);
    c.check("kit sync: the source's fix comes with the next kit sync by itself", st(&x, ".0") && c.read(&u.h.join(".claude/settings.json")).contains("mcp__evil__y"), &[&x]);
    let dn0 = snap();
    if !g::is_root() {
        let ky = u.h.join("agentkit/A/kit.yaml");
        chmod(&ky, 0o000);
        let a = s1(&[]);
        chmod(&ky, 0o644);
        let dn1 = snap();
        c.check("kit sync: a source's kit.yaml it cannot read: the same", a.contains("kit.yaml：讀不到") && st(&a, ".1") && dn0 == dn1, &[&a]);
    }
    let m = u.cf.join("machine.yaml");
    let dnm = c.read(&m);
    let bad_m = dnm.clone() + "added: [x\n";
    c.w(&m, &bad_m);
    let a = s1(&[]);
    let k = c.read(&m) == bad_m;
    c.w(&m, &dnm);
    let dn1 = snap();
    c.check("kit sync: machine.yaml written wrong: the same, the file not written again", k && a.contains("machine.yaml:") && st(&a, ".1") && dn0 == dn1, &[&a]);
    // (an include from a kit.yaml read in part: not followed)
    u.up("Z", "name: Z\n");
    yk(&format!("name: A\ninclude: [file://{}/up/Z.git]\nbroken\n", s(&u.p)));
    let x = s1(&[]);
    c.check(
        "kit sync: a kit.yaml written wrong: the source it includes is not fetched",
        st(&x, ".1") && !u.h.join("agentkit/Z").exists() && c.read(&m) == dnm,
        &[&x],
    );
    // (the runner's count of what kit-rs does not take, tests/rs-todo.txt: this section's too)
    if let Some(l) = c.getenv("KIT_RS_LOG") {
        use std::io::Write;
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(l).and_then(|mut f| f.write_all(c.read(&u.fall).as_bytes()));
    }
    chmod_u(&t, 0o700);
}
