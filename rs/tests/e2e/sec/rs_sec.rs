//! kit self-update, kit status --json's approvals, kit approve and kit export-self in kit-rs (tests/sh/rs-sec.sh; #291,
//! rs/src/self_up.rs, status.rs, approve.rs, export_self.rs). Each case is set up from nothing (fixed commit dates: the same
//! commits), then run by kit-rs through the entry the old section's kit-rs side used (self-update: the installed kit, KIT_RS a
//! kit-rs that says it is the commit installed; approve: unix/kit; export-self: the fake repo's or installed kit); its words,
//! exit code and what it leaves compared with bash's, kept in tests/gold/rs-sec/ (#357): the commits, kit-rs's fakes' sha256,
//! approve's signature as @Cn@, @KSn@, @SIG@.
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
use crate::ctx::Ctx;
use super::g::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const GENV: &[(&str, &str)] = &[
    ("GIT_AUTHOR_DATE", "1700000000 +0000"),
    ("GIT_COMMITTER_DATE", "1700000000 +0000"),
    ("GIT_AUTHOR_NAME", "t"),
    ("GIT_AUTHOR_EMAIL", "t@t"),
    ("GIT_COMMITTER_NAME", "t"),
    ("GIT_COMMITTER_EMAIL", "t@t"),
];
const BADSHA: &str = "0123456789012345678901234567890123456789012345678901234567890123";

/// PROG on the runner's PATH
fn which(prog: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|d| d.join(prog)).find(|p| p.is_file())
}
/// C run, its stdout and stderr into one file (2>&1, in the order written)
fn merged(mut c: Command, dir: &Path) -> Vec<u8> {
    mkdir(dir);
    let f = dir.join(".merged");
    let Ok(o) = std::fs::File::create(&f) else { return Vec::new() };
    let e = o.try_clone().unwrap();
    let _ = c.stdin(Stdio::null()).stdout(o).stderr(e).status();
    let b = rd(&f);
    let _ = std::fs::remove_file(&f);
    b
}
/// each line of file F as EDIT makes it (perl -pi)
fn edit_lines(f: &Path, edit: impl Fn(&str) -> String) {
    let x = rds(f);
    w(f, x.split_inclusive('\n').map(|l| edit(l)).collect::<String>());
}
/// DIR's names that KEEP takes, in name order (a shell glob: none starting with .)
fn glob(dir: &Path, keep: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.') && keep(n)).collect();
    v.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    v.into_iter().map(|n| dir.join(n)).collect()
}
/// printf %q's word for the shell
fn q(s: &str) -> String {
    if !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-=+:,@%".contains(&c)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}
fn state_text(rc: i32, out: &[u8], err: &[u8]) -> Vec<u8> {
    let mut o = format!("== rc {rc}\n== stdout\n").into_bytes();
    o.extend_from_slice(out);
    o.extend_from_slice(b"== stderr\n");
    o.extend_from_slice(err);
    o
}

struct Sec {
    td: PathBuf,
    repo: PathBuf,
    rs: PathBuf,
    p: PathBuf,
    h: PathBuf,
    c: PathBuf,
    kl: PathBuf,
    cl: PathBuf,
    k: PathBuf,
    rp: &'static str,
    wr: PathBuf,
    sk: PathBuf,
    fu: PathBuf,
    // the case's (lib.sh's globals)
    k1: String,
    k2: String,
    ks: String,
    ksall: Vec<String>,
    swap: Option<(PathBuf, PathBuf)>,
    xpath: bool,
    hold_ok: bool,
    // approve's and export-self's
    ap: PathBuf,
    ah: PathBuf,
    ac: PathBuf,
    ep: PathBuf,
    eh: PathBuf,
    fk: PathBuf,
    ew: PathBuf,
    kx: PathBuf,
}

impl Sec {
    /// PROG in the section's environment (the commits' dates and names; the swapping ssh-keygen first on PATH)
    fn c(&self, t: &Ctx, prog: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut c = cmd(t, prog);
        c.envs(GENV.iter().copied()).env("PATH", path_with(t, &[&self.sk]));
        c
    }
    fn git(&self, t: &Ctx, dir: &Path, args: &[&str]) -> i32 {
        let mut c = self.c(t, "git");
        c.arg("-C").arg(dir).args(args);
        quiet(c)
    }
    fn gout(&self, t: &Ctx, dir: &Path, args: &[&str]) -> String {
        let mut c = self.c(t, "git");
        c.arg("-C").arg(dir).args(args);
        capture(c)
    }
    fn gi(&self, t: &Ctx, d: &Path) {
        mkdir(d);
        if self.git(t, d, &["init", "-q", "-b", "main"]) != 0 {
            self.git(t, d, &["init", "-q"]);
            self.git(t, d, &["checkout", "-q", "-b", "main"]);
        }
    }
    /// machine.yaml: one source (a folder whose kit.yaml allows gitea.example), EXTRA lines after
    fn machine(&self, extra: &str) {
        w(self.c.join("machine.yaml"), format!("# written by kit - use kit add / kit rm instead of editing\nsources:\n  - {}/srcL\nadded: []\nremoved: []\n{extra}", s(&self.p)));
    }
    /// kit 0.1.0 (K1) in an upstream repo, cloned to ~/src/agentkit and installed from there
    fn base(&mut self, t: &Ctx) {
        let (p, wa) = (self.p.clone(), self.p.join("w/agentkit"));
        for d in [&self.h, &p.join("up"), &wa, &p.join("srcL")] {
            mkdir(d);
        }
        for d in ["unix", "templates", "tools"] {
            cp_r(&self.repo.join(d), &wa.join(d));
        }
        w(wa.join("VERSION"), "0.1.0\n");
        self.gi(t, &wa);
        self.git(t, &wa, &["add", "-A"]);
        self.git(t, &wa, &["commit", "-qm", "v1"]);
        let up = p.join("up/agentkit.git");
        let mut c = self.c(t, "git");
        c.args(["clone", "-q", "--bare"]).arg(&wa).arg(&up);
        quiet(c);
        self.git(t, &wa, &["remote", "add", "origin", &s(&up)]);
        let mut c = self.c(t, "git");
        c.args(["clone", "-q", &format!("file://{}", s(&up))]).arg(&self.cl);
        quiet(c);
        w(self.h.join(".bashrc"), "");
        let mut c = self.c(t, "sh");
        c.arg(self.cl.join("unix/install.sh")).arg("--quiet").env("HOME", &self.h).env("PATH", path_with(t, &[&self.h.join(".local/bin"), &self.sk]));
        quiet(c);
        w(p.join("srcL/kit.yaml"), "name: L\nallowed_hosts: [gitea.example]\n");
        self.machine("");
        self.k1 = self.gout(t, &wa, &["rev-parse", "HEAD"]);
    }
    /// kit 0.1.1 (K2) pushed upstream, KIT_NEEDS_RS=NEEDS
    fn v2(&mut self, t: &Ctx, needs: &str) {
        let wa = self.p.join("w/agentkit");
        edit_lines(&wa.join("unix/kit"), |l| if l.starts_with("KIT_NEEDS_RS=") { format!("KIT_NEEDS_RS={needs}\n") } else { l.to_string() });
        w(wa.join("VERSION"), "0.1.1\n");
        self.git(t, &wa, &["commit", "-qam", "v2"]);
        self.git(t, &wa, &["push", "-q", "origin", "main"]);
        self.k2 = self.gout(t, &wa, &["rev-parse", "HEAD"]);
    }
    /// ~/src/kit-rs.git's kit-rs: COMMIT, kit-rs-<this machine> saying SAYS (COMMIT), SHA256SUMS with SUM (its sha256; none: no
    /// line); NOFILE: no kit-rs-<this machine> in it
    fn krs(&mut self, t: &Ctx, commit: &str, says: Option<&str>, sum: Option<&str>, nofile: bool) {
        let d = self.p.join("krs");
        rm_rf(&d);
        mkdir(&d);
        w(d.join("COMMIT"), format!("{commit}\n"));
        let f = d.join(format!("kit-rs-{}", self.rp));
        w(&f, format!("#!/bin/sh\necho {}\n", says.unwrap_or(commit)));
        chmod(&f, 0o755);
        self.ks = sha256_hex(&rd(&f));
        self.ksall.push(self.ks.clone());
        w(
            d.join("SHA256SUMS"),
            match sum {
                Some("none") => "abc  kit-rs-other\n".to_string(),
                x => format!("{}  kit-rs-{}\n", x.unwrap_or(&self.ks), self.rp),
            },
        );
        if nofile {
            let _ = std::fs::remove_file(&f);
        }
        let kg = self.h.join("src/kit-rs.git");
        if !kg.is_dir() {
            mkdir(&kg);
            self.git(t, &kg, &["init", "-q", "--bare"]);
        }
        self.gi(t, &d);
        self.git(t, &d, &["add", "-A"]);
        self.git(t, &d, &["commit", "-qm", "kit-rs"]);
        self.git(t, &d, &["push", "-q", "-f", &s(&kg), "HEAD:refs/heads/kit-rs"]);
    }
    /// a kit-rs of COMMIT next to kit already
    fn placed(&self, commit: &str) {
        w(self.kl.join("kit-rs"), format!("#!/bin/sh\necho {commit}\n"));
        chmod(self.kl.join("kit-rs"), 0o755);
    }
    /// the approvals repo's approved.txt (signed with KEYF, the good key), pushed; machine.yaml uses it (SIGNERS)
    fn alist(&self, t: &Ctx, serial: &str, lines: &[String], keyf: Option<&Path>, signers: Option<&Path>) {
        let a = self.p.join("w/appr");
        let upa = self.p.join("up/appr.git");
        if !a.join(".git").exists() {
            self.gi(t, &a);
            self.git(t, &a, &["commit", "-q", "--allow-empty", "-m", "start"]);
            let mut c = self.c(t, "git");
            c.args(["clone", "-q", "--bare"]).arg(&a).arg(&upa);
            quiet(c);
            self.git(t, &a, &["remote", "add", "origin", &s(&upa)]);
        }
        let mut x = format!("# agentkit approvals - signed with kit approve; do not edit by hand\nserial: {serial}\n");
        for l in lines {
            x += &format!("{l}\n");
        }
        w(a.join("approved.txt"), x);
        let _ = std::fs::remove_file(a.join("approved.txt.sig"));
        let mut c = self.c(t, "ssh-keygen");
        c.args(["-Y", "sign", "-q", "-f"]).arg(keyf.map(Path::to_path_buf).unwrap_or_else(|| self.k.join("key"))).args(["-n", "agentkit"]).arg(a.join("approved.txt"));
        quiet(c);
        self.git(t, &a, &["add", "-A"]);
        self.git(t, &a, &["commit", "-qm", &format!("serial {serial}")]);
        self.git(t, &a, &["push", "-q", "origin", "main"]);
        let sg = signers.map(Path::to_path_buf).unwrap_or_else(|| self.k.join("allowed_signers"));
        self.machine(&format!("approvals: file://{}/up/appr.git\nsigners: {}\n", s(&self.p), s(&sg)));
    }
    fn signed_lines(&self, kit: &str, rs: &str, sha: Option<&str>) -> Vec<String> {
        let mut v = vec![format!("agentkit {kit}"), format!("kit-rs {rs}")];
        if let Some(x) = sha {
            v.push(format!("kit-rs-{} {x}", self.rp));
        }
        v
    }
    fn state(&self, t: &Ctx, r: &Run) -> Vec<u8> {
        let mut o = state_text(r.rc, &r.out, &r.err);
        o.extend(b"== installed\n");
        for f in ["kit", "VERSION", ".rev", ".repo", "kit-rs", "kit-rs.new"] {
            let p = self.kl.join(f);
            if !p.exists() {
                continue;
            }
            let x = match f {
                "kit" | "VERSION" => cksum(&rd(&p)).into_bytes(),
                _ => rd(&p).iter().take(300).map(|&c| if c == b'\n' { b'|' } else { c }).collect(),
            };
            o.extend(format!("{f} {} ", ls_mode(&p)).into_bytes());
            o.extend(x);
            o.push(b'\n');
        }
        o.extend(b"== state\n");
        o.extend(rd(self.c.join("state.tsv")));
        o.extend(b"== clone\n");
        for a in [&["rev-parse", "HEAD"][..], &["status", "--porcelain"]] {
            let mut c = self.c(t, "git");
            c.arg("-C").arg(&self.cl).args(a);
            o.extend(merged(c, &self.td.join(".o")));
        }
        let ap = self.h.join("agentkit/.approvals");
        if ap.is_dir() {
            o.extend(b"== approvals\n");
            let mut c = self.c(t, "git");
            c.arg("-C").arg(&ap).args(["rev-parse", "HEAD"]);
            o.extend(merged(c, &self.td.join(".o")));
        }
        o
    }
    fn reset(&mut self) {
        rm_rf(&self.p);
        mkdir(&self.p);
        self.swap = None;
        self.xpath = false;
        self.hold_ok = false;
        self.ksall.clear();
    }
    /// one self-update case: set up from nothing, SETUP, the installed kit's self-update (KIT_RS: the kit-rs that says it is
    /// the commit installed), its state
    fn side(&mut self, t: &Ctx, setup: Setup) -> Vec<u8> {
        self.reset();
        self.base(t);
        setup(self, t);
        let mut c = self.c(t, &self.wr);
        c.arg("self-update")
            .current_dir(&self.p)
            .env("HOME", &self.h)
            .env("AGENTKIT_CONFIG", &self.c)
            .env("AGENTKIT_SOURCES", self.h.join("agentkit"))
            .env("KIT_RS", &self.wr)
            .env("KIT_HOLD_OK", if self.hold_ok { "1" } else { "" });
        if self.xpath {
            c.env("PATH", path_with(t, &[&self.fu, &self.sk]));
        }
        if let Some((f, to)) = &self.swap {
            c.env("SWAP_FROM", f).env("SWAP_TO", to);
        }
        let r = run_in(c, &self.td.join(".o"));
        self.state(t, &r)
    }
    fn commit_repos(&self) -> Vec<PathBuf> {
        let mut v = glob(&self.p.join("up"), |n| n.ends_with(".git"));
        v.extend(glob(&self.p.join("w"), |_| true));
        v.extend([self.p.join("krs"), self.h.join("src/kit-rs.git"), self.cl.clone(), self.h.join("agentkit/.approvals")]);
        v
    }
    /// kit status --json (self, approvals, pending, sources) by KIT_RS, 2>&1, "rc N" after it, no "at" line, the new lines at
    /// its end taken off
    fn stj(&self, t: &Ctx) -> String {
        let mut c = self.c(t, &self.wr);
        c.args(["status", "--json", "--fields", "self,approvals,pending,sources"])
            .current_dir(&self.p)
            .env("HOME", &self.h)
            .env("AGENTKIT_CONFIG", &self.c)
            .env("AGENTKIT_SOURCES", self.h.join("agentkit"))
            .env("KIT_RS", &self.wr);
        let mkdirp = self.td.join(".o");
        mkdir(&mkdirp);
        let f = mkdirp.join(".st");
        let o = std::fs::File::create(&f).unwrap();
        let e = o.try_clone().unwrap();
        let rc = c.stdin(Stdio::null()).stdout(o).stderr(e).status().map(rc_of).unwrap_or(-1);
        let mut b = rd(&f);
        b.extend(format!("rc {rc}\n").into_bytes());
        let x: String = String::from_utf8_lossy(&b).split_inclusive('\n').filter(|l| !l.starts_with("  \"at\": ")).collect();
        x.trim_end_matches('\n').to_string()
    }

    // ---------- kit approve ----------
    fn abase(&self, t: &Ctx) {
        let ap = &self.ap;
        for d in [&self.ah, &self.ac, &ap.join("up")] {
            mkdir(d);
        }
        for sname in ["srcA", "srcB"] {
            let d = ap.join(sname);
            self.gi(t, &d);
            w(d.join("f"), "one\n");
            self.git(t, &d, &["add", "-A"]);
            self.git(t, &d, &["commit", "-qm", &format!("one of {sname}")]);
            add(d.join("f"), "two\n");
            self.git(t, &d, &["commit", "-qam", &format!("two of {sname}")]);
            let up = ap.join(format!("up/{sname}.git"));
            let mut c = self.c(t, "git");
            c.args(["clone", "-q", "--bare"]).arg(&d).arg(&up);
            quiet(c);
            self.git(t, &d, &["remote", "add", "origin", &s(&up)]);
            self.git(t, &d, &["fetch", "-q", "origin"]);
        }
        let a = ap.join("appr");
        self.gi(t, &a);
        self.git(t, &a, &["commit", "-q", "--allow-empty", "-m", "start"]);
        let up = ap.join("up/appr.git");
        let mut c = self.c(t, "git");
        c.args(["clone", "-q", "--bare"]).arg(&a).arg(&up);
        quiet(c);
        self.git(t, &a, &["remote", "add", "origin", &s(&up)]);
        self.git(t, &a, &["fetch", "-q", "origin"]);
        self.git(t, &a, &["branch", "-q", "-u", "origin/main"]);
    }
    /// kit approve ARGS (KIT_RS: kit-rs; ctx.rs kit_sh) as akit runs it
    fn akit(&self, t: &Ctx, args: &[&str]) -> Command {
        let mut c = self.c(t, t.kit_sh());
        c.env("HOME", &self.ah).env("AGENTKIT_CONFIG", &self.ac).env("KIT_RS", &self.rs).arg("approve").args(args).current_dir(&self.ap);
        c
    }
    fn once(&self, t: &Ctx) {
        let (a, sa, key) = (s(&self.ap.join("appr")), s(&self.ap.join("srcA")), s(&self.k.join("key")));
        quiet(self.akit(t, &[&a, &sa, "--key", &key, "--yes"]));
    }
    fn newc(&self, t: &Ctx, src: &str, text: &str) {
        add(self.ap.join(src).join("f"), format!("{text}\n"));
        self.git(t, &self.ap.join(src), &["commit", "-qam", text]);
    }
    fn serial(&self, v: &str) {
        w(self.ap.join("appr/approved.txt"), format!("# kept?\nserial: {v}\nkit-rs 0123456789abcdef\nthree fields here\n  srcB   abc\n"));
    }
    fn sig_ck(&self) -> String {
        std::fs::read(self.ap.join("appr/approved.txt.sig")).map(|b| cksum(&b)).unwrap_or_default()
    }
    fn astate(&self, t: &Ctx, r: &Run) -> Vec<u8> {
        let a = self.ap.join("appr");
        let mut o = state_text(r.rc, &r.out, &r.err);
        o.extend(b"== approved.txt\n");
        o.extend(rd(a.join("approved.txt")));
        let good = match std::fs::File::open(a.join("approved.txt")) {
            Ok(f) => {
                let mut c = self.c(t, "ssh-keygen");
                c.args(["-Y", "verify", "-f"]).arg(self.k.join("allowed_signers")).args(["-I", "jay", "-n", "agentkit", "-s"]).arg(a.join("approved.txt.sig"));
                c.stdin(f).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
            }
            Err(_) => false,
        };
        o.extend(format!("== sig {} {}\n== commits\n", self.sig_ck(), if good { "good" } else { "" }).into_bytes());
        let mut c = self.c(t, "git");
        c.arg("-C").arg(&a).args(["log", "--format=%s"]);
        o.extend(merged(c, &self.td.join(".o")));
        let mut c = self.c(t, "git");
        c.arg("-C").arg(&a).args(["status", "--porcelain"]);
        o.extend(capture_raw(c));
        o.extend(b"== pushed\n");
        let mut c = self.c(t, "git");
        c.arg(format!("--git-dir={}", s(&self.ap.join("up/appr.git")))).args(["log", "--format=%s"]);
        o.extend(merged(c, &self.td.join(".o")));
        o.extend(b"== state\n");
        for l in rds(self.ac.join("state.tsv")).split_inclusive('\n').filter(|l| l.starts_with("sign")) {
            o.extend(l.as_bytes());
            if !l.ends_with('\n') {
                o.push(b'\n');
            }
        }
        o
    }

    // ---------- kit export-self ----------
    fn ebase(&self, t: &Ctx) {
        let fk = &self.fk;
        for d in [&self.eh.join(".config/agentkit"), &fk.join("unix"), &fk.join("windows"), &fk.join("rs"), &fk.join(".github/workflows"), &fk.join("tests"), &fk.join("docs")] {
            mkdir(d);
        }
        w(self.eh.join(".config/agentkit/private-words.txt"), "# mine\nTopSecretName\n");
        // (not the repo's own: its every change would be a new gold)
        w(fk.join("unix/install.sh"), "#!/bin/sh\n");
        chmod(fk.join("unix/install.sh"), 0o755);
        w(fk.join("windows/kit.cmd"), "@echo off\n");
        w(fk.join("rs/Cargo.toml"), "[package]\nname = \"kit-rs\"\n");
        w(fk.join("VERSION"), "0.3.0\n");
        w(fk.join("README.md"), "# kit\n");
        w(fk.join("CHANGELOG.md"), "notes\n");
        w(fk.join("LICENSE"), "MIT\n");
        w(fk.join(".github/workflows/ci.yml"), "on: push\n");
        w(fk.join("tests/t.sh"), "echo test\n");
        chmod(fk.join("tests/t.sh"), 0o755);
        w(fk.join(".gitattributes"), "* text=auto\n");
        w(fk.join("docs/guide.md"), "guide\n");
        w(fk.join("private-words.txt"), "repoword\n");
        self.gi(t, fk);
        self.git(t, fk, &["-c", "core.safecrlf=false", "add", "-A"]);
        self.git(t, fk, &["commit", "-qm", "x"]);
        w(fk.join("untracked.md"), "not tracked\n");
    }
    fn fkc(&self, t: &Ctx) {
        self.git(t, &self.fk, &["-c", "core.safecrlf=false", "add", "-A"]);
        self.git(t, &self.fk, &["commit", "-qm", "y"]);
    }
    fn e_inst(&mut self) {
        let i = self.ep.join("inst");
        mkdir(&i);
        w(i.join(".repo"), format!("{}\n", s(&self.fk)));
        w(i.join(".rev"), "0123abc\n");
        self.kx = i.join("kit");
    }
    fn estate(&self, r: &Run) -> Vec<u8> {
        let mut o = state_text(r.rc, &r.out, &r.err);
        o.extend(b"== out\n");
        let out = self.ep.join("out");
        if out.is_dir() {
            let real = out.canonicalize().unwrap_or(out.clone());
            for f in find_sorted(&real) {
                let p = if f == "." { real.clone() } else { real.join(&f[2..]) };
                let ck = if p.is_file() { cksum(&rd(&p)) } else { String::new() };
                o.extend(format!("{f} {} {ck}\n", ls_mode(&p)).into_bytes());
            }
        }
        o
    }
    fn eside(&mut self, t: &Ctx, setup: ESetup, args: &[&str], cdpath: bool) -> Vec<u8> {
        rm_rf(&self.ep);
        mkdir(&self.ep);
        self.kx = self.fk.join("unix/kit-rs");
        self.ebase(t);
        setup(self, t);
        let kd = self.kx.parent().unwrap().to_path_buf();
        let ec = match std::fs::read(kd.join(".rev")) {
            Ok(b) => String::from_utf8_lossy(&b).trim_end_matches('\n').to_string(),
            Err(_) => self.gout(t, &kd, &["rev-parse", "HEAD"]),
        };
        let mut c = self.c(t, &self.ew);
        c.arg("export-self").args(args).current_dir(&self.ep).env("HOME", &self.eh).env("KIT_RS", &self.ew).env("KIT_RS_LIB", &kd).env("EXPECT_C", ec);
        if cdpath {
            c.env("CDPATH", &self.ep);
        }
        let r = run_in(c, &self.td.join(".o"));
        self.estate(&r)
    }
}

/// C's stdout as it is (stderr thrown away)
fn capture_raw(mut c: Command) -> Vec<u8> {
    c.stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default()
}

type Setup = fn(&mut Sec, &Ctx);
type ESetup = fn(&mut Sec, &Ctx);

// ---------- self-update's cases ----------
fn newer(x: &mut Sec, t: &Ctx) {
    x.v2(t, "1");
    let k2 = x.k2.clone();
    x.krs(t, &k2, None, None, false);
}
fn newer_nokrs(x: &mut Sec, t: &Ctx) {
    x.v2(t, "1");
}
fn newer0_nokrs(x: &mut Sec, t: &Ctx) {
    x.v2(t, "0");
}
const C111: &str = "1111111111111111111111111111111111111111";
const C222: &str = "2222222222222222222222222222222222222222";
fn other(x: &mut Sec, t: &Ctx) {
    x.v2(t, "1");
    x.krs(t, C111, None, None, false);
}
fn other0(x: &mut Sec, t: &Ctx) {
    x.v2(t, "0");
    x.krs(t, C111, None, None, false);
    x.placed("old");
}
fn badsum_(x: &mut Sec, t: &Ctx, needs: &str) {
    x.v2(t, needs);
    let k2 = x.k2.clone();
    x.krs(t, &k2, Some(&k2), Some(BADSHA), false);
}
fn badsum(x: &mut Sec, t: &Ctx) {
    badsum_(x, t, "1")
}
fn badsum0(x: &mut Sec, t: &Ctx) {
    badsum_(x, t, "0")
}
fn nosum(x: &mut Sec, t: &Ctx) {
    x.v2(t, "1");
    let k2 = x.k2.clone();
    x.krs(t, &k2, Some(&k2), Some("none"), false);
}
fn nofile(x: &mut Sec, t: &Ctx) {
    x.v2(t, "1");
    let k2 = x.k2.clone();
    x.krs(t, &k2, None, None, true);
}
fn lies(x: &mut Sec, t: &Ctx) {
    x.v2(t, "1");
    let k2 = x.k2.clone();
    x.krs(t, &k2, Some(C222), None, false);
}
fn lies0(x: &mut Sec, t: &Ctx) {
    x.v2(t, "0");
    let k2 = x.k2.clone();
    x.krs(t, &k2, Some(C222), None, false);
}
fn other_uname(x: &mut Sec, t: &Ctx) {
    newer(x, t);
    x.xpath = true;
}
fn latest(x: &mut Sec, t: &Ctx) {
    let k1 = x.k1.clone();
    x.krs(t, &k1, None, None, false);
    x.placed(&k1);
}
fn latest_place(x: &mut Sec, t: &Ctx) {
    let k1 = x.k1.clone();
    x.krs(t, &k1, None, None, false);
}
fn ahead(x: &mut Sec, t: &Ctx) {
    newer(x, t);
    w(x.cl.join("x"), "x\n");
    x.git(t, &x.cl, &["add", "x"]);
    x.git(t, &x.cl, &["commit", "-qm", "local"]);
}
fn noup(x: &mut Sec, t: &Ctx) {
    x.git(t, &x.cl, &["branch", "-q", "--unset-upstream"]);
    let k1 = x.k1.clone();
    x.krs(t, &k1, None, None, false);
}
fn norepo(x: &mut Sec, _: &Ctx) {
    let _ = std::fs::remove_file(x.kl.join(".repo"));
}
fn noclone(x: &mut Sec, _: &Ctx) {
    w(x.kl.join(".repo"), format!("{}/nowhere\n", s(&x.p)));
}
fn held(x: &mut Sec, t: &Ctx) {
    newer(x, t);
    w(x.c.join("office.conf"), "hold=00:00-23:59 1-7\n");
}
fn held_odd(x: &mut Sec, t: &Ctx) {
    newer(x, t);
    w(x.c.join("office.conf"), "hold=  25:00-x \n");
}
fn held_ok(x: &mut Sec, t: &Ctx) {
    held(x, t);
    x.hold_ok = true;
}
fn host(x: &mut Sec, t: &Ctx) {
    newer(x, t);
    x.git(t, &x.cl, &["remote", "set-url", "origin", "https://evil.example/agentkit.git"]);
}
fn host_rewrite(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    x.machine(&format!("approvals: https://gitea.example/appr.git\nsigners: {}\n", s(&x.k.join("allowed_signers"))));
    w(x.h.join(".gitconfig"), "[url \"https://other.example/\"]\n\tinsteadOf = https://gitea.example/\n");
}
fn fetchfail(x: &mut Sec, t: &Ctx) {
    newer(x, t);
    let _ = std::fs::rename(x.p.join("up/agentkit.git"), x.p.join("up/gone.git"));
}
/// (a version from before install.sh's --repo: the clone's own install.sh is the one run)
fn norepoopt(x: &Sec) {
    let f = x.p.join("w/agentkit/unix/install.sh");
    w(&f, rds(&f).split_inclusive('\n').filter(|l| !l.trim_start_matches([' ', '\t']).starts_with("--repo)") || !l.starts_with([' ', '\t'])).collect::<String>());
}
fn oldinstall(x: &mut Sec, t: &Ctx) {
    norepoopt(x);
    newer(x, t);
    edit_lines(&x.cl.join("unix/install.sh"), |l| l.replacen("REV=$2; shift 2", "shift 2", 1));
}
fn installfail(x: &mut Sec, t: &Ctx) {
    norepoopt(x);
    newer(x, t);
    w(x.cl.join("unix/install.sh"), "exit 1\n");
}
fn machine_odd(x: &mut Sec, t: &Ctx) {
    newer(x, t);
    w(x.c.join("machine.yaml"), "sources: [x\n");
}
fn nomachine(x: &mut Sec, t: &Ctx) {
    newer(x, t);
    let _ = std::fs::remove_file(x.c.join("machine.yaml"));
}
/// signed approvals: the kit's commit (agentkit), its kit-rs (kit-rs COMMIT, kit-rs-<this machine> SHA256)
fn signed_with(x: &mut Sec, t: &Ctx, kit: Option<&str>, rs: Option<&str>, sha: Option<Option<&str>>, keyf: Option<PathBuf>, signers: Option<PathBuf>, name: &str) {
    x.v2(t, "1");
    let k2 = x.k2.clone();
    x.krs(t, &k2, None, None, false);
    let ks = x.ks.clone();
    let mut l = x.signed_lines(kit.unwrap_or(&k2), rs.unwrap_or(&k2), sha.unwrap_or(Some(&ks)));
    l[0] = format!("{name} {}", kit.unwrap_or(&k2));
    x.alist(t, "1", &l, keyf.as_deref(), signers.as_deref());
}
fn signed(x: &mut Sec, t: &Ctx) {
    signed_with(x, t, None, None, None, None, None, "agentkit");
}
fn signed_nokit(x: &mut Sec, t: &Ctx) {
    signed_with(x, t, None, None, None, None, None, "other");
}
fn signed_rsline(x: &mut Sec, t: &Ctx) {
    let k1 = x.k1.clone();
    signed_with(x, t, None, Some(&k1), None, None, None, "agentkit");
}
fn signed_nosha(x: &mut Sec, t: &Ctx) {
    signed_with(x, t, None, None, Some(None), None, None, "agentkit");
}
fn signed_badsha(x: &mut Sec, t: &Ctx) {
    signed_with(x, t, None, None, Some(Some(BADSHA)), None, None, "agentkit");
}
fn signed_badsha0(x: &mut Sec, t: &Ctx) {
    x.v2(t, "0");
    let k2 = x.k2.clone();
    x.krs(t, &k2, None, None, false);
    let l = x.signed_lines(&k2, &k2, Some(BADSHA));
    x.alist(t, "1", &l, None, None);
}
fn signed_changed(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    let k2 = x.k2.clone();
    x.krs(t, &k2, Some(&format!("{k2}\n# changed after it was signed")), None, false);
}
fn forged(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    let a = x.p.join("w/appr");
    edit_lines(&a.join("approved.txt"), |l| if l.starts_with("serial: ") { "serial: 9\n".into() } else { l.to_string() });
    x.git(t, &a, &["commit", "-qam", "forged"]);
    x.git(t, &a, &["push", "-q", "origin", "main"]);
}
fn badkey(x: &mut Sec, t: &Ctx) {
    let kb = x.k.join("bad");
    signed_with(x, t, None, None, None, Some(kb), None, "agentkit");
}
fn nosigners(x: &mut Sec, t: &Ctx) {
    let sg = x.p.join("none");
    signed_with(x, t, None, None, None, None, Some(sg), "agentkit");
}
fn older(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    w(x.c.join("state.tsv"), "approvals\tserial\t7\n");
}
fn oddserial(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    w(x.c.join("state.tsv"), "approvals\tserial\tx7\n");
}
fn stale(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    let mut c = x.c(t, "git");
    c.args(["clone", "-q", &format!("file://{}/up/appr.git", s(&x.p))]).arg(x.h.join("agentkit/.approvals"));
    quiet(c);
    let _ = std::fs::rename(x.p.join("up/appr.git"), x.p.join("up/appr-gone.git"));
}
fn noorigin(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    x.git(t, &x.cl, &["remote", "remove", "origin"]);
}
fn notfound(x: &mut Sec, t: &Ctx) {
    signed_with(x, t, Some("3333333333333333333333333333333333333333"), None, None, None, None, "agentkit");
}
fn swapped(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    let k1 = x.k1.clone();
    let f = x.p.join("forged.txt");
    let a = rds(x.p.join("w/appr/approved.txt"));
    w(&f, a.split_inclusive('\n').map(|l| if l.starts_with("agentkit ") { format!("agentkit {k1}\n") } else { l.to_string() }).collect::<String>());
    x.swap = Some((f, x.h.join("agentkit/.approvals/approved.txt")));
}
// an approvals line its value cannot be read from (empty; a list never closed)
fn broken(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    edit_lines(&x.c.join("machine.yaml"), |l| if l.starts_with("approvals: ") { "approvals:\n".into() } else { l.to_string() });
}
fn broken_odd(x: &mut Sec, t: &Ctx) {
    signed(x, t);
    edit_lines(&x.c.join("machine.yaml"), |l| if l.starts_with("approvals: ") { "approvals: [oops\n".into() } else { l.to_string() });
}
/// machine.yaml with a UTF-8 BOM and approvals: its first line (PowerShell 5's UTF8)
fn bomline(x: &Sec) {
    let m = rds(x.c.join("machine.yaml"));
    let first = |l: &&str| l.starts_with("approvals:") || l.starts_with("signers:");
    let mut o = String::from("\u{feff}");
    o += &m.split_inclusive('\n').filter(first).collect::<String>();
    o += &m.split_inclusive('\n').filter(|l| !first(l)).collect::<String>();
    w(x.c.join("machine.yaml"), o);
}
fn bom(x: &mut Sec, t: &Ctx) {
    forged(x, t);
    bomline(x);
}
fn bom_broken(x: &mut Sec, t: &Ctx) {
    broken(x, t);
    bomline(x);
}
fn appr_edit(x: &mut Sec, t: &Ctx, to: &str) {
    forged(x, t);
    edit_lines(&x.c.join("machine.yaml"), |l| match l.strip_prefix("approvals:") {
        Some(r) => format!("{to}{r}"),
        None => l.to_string(),
    });
}
fn appr_quote(x: &mut Sec, t: &Ctx) {
    appr_edit(x, t, "\"approvals\":")
}
fn appr_space(x: &mut Sec, t: &Ctx) {
    appr_edit(x, t, "approvals :")
}
fn appr_indent(x: &mut Sec, t: &Ctx) {
    appr_edit(x, t, "x:\n  approvals:")
}
fn signed_latest(x: &mut Sec, t: &Ctx) {
    let k1 = x.k1.clone();
    x.krs(t, &k1, None, None, false);
    let ks = x.ks.clone();
    let l = x.signed_lines(&k1, &k1, Some(&ks));
    x.alist(t, "1", &l, None, None);
}

// ---------- export-self's ----------
fn e_none(_: &mut Sec, _: &Ctx) {}
const GH: &str = concat!("github", ".com");
fn e_ghword(x: &mut Sec, t: &Ctx) {
    add(x.fk.join("docs/guide.md"), format!("see https://{GH}/x\n"));
    w(x.fk.join("docs/c:d.md"), "a:b\n");
    add(x.fk.join("docs/c:d.md"), concat!("noreply", ".GITHUB\n"));
    x.fkc(t);
}
fn e_ghname(x: &mut Sec, t: &Ctx) {
    w(x.fk.join(concat!("docs/My-GitHub", "UserContent-notes.md")), "x\n");
    x.fkc(t);
}
fn e_private(x: &mut Sec, t: &Ctx) {
    w(x.fk.join("tests/t.sh"), "by TopSecretName\n");
    w(x.fk.join("docs/my-repoword.md"), "x\n");
    w(x.fk.join("docs/logo.png"), b"a\0b");
    w(x.fk.join("docs/tool.EXE"), "x\n");
    x.fkc(t);
}
fn e_srcword(x: &mut Sec, t: &Ctx) {
    let s1 = x.ep.join("src1");
    w(s1.join("kit.yaml"), "name: s\n");
    w(s1.join("private-words.txt"), "SourceWord\n");
    w(x.eh.join(".config/agentkit/machine.yaml"), format!("sources:\n  - {}\nadded: []\nremoved: []\n", s(&s1)));
    add(x.fk.join("README.md"), "a sourceword here\n");
    x.fkc(t);
}
fn e_link(x: &mut Sec, t: &Ctx) {
    ln_s("README.md", x.fk.join("docs/link.md"));
    x.fkc(t);
    let h = x.gout(t, &x.fk, &["rev-parse", "HEAD"]);
    x.git(t, &x.fk, &["update-index", "--add", "--cacheinfo", &format!("160000,{h},sub")]);
    x.git(t, &x.fk, &["commit", "-qm", "sub"]);
}
fn e_gone(x: &mut Sec, _: &Ctx) {
    let _ = std::fs::remove_file(x.fk.join("docs/guide.md"));
    add(x.fk.join("README.md"), "changed\n");
}
fn e_notempty(x: &mut Sec, _: &Ctx) {
    w(x.ep.join("out/f"), "x\n");
}
fn e_file(x: &mut Sec, _: &Ctx) {
    w(x.ep.join("out"), "x\n");
}
fn e_link2(x: &mut Sec, _: &Ctx) {
    mkdir(x.ep.join("empty"));
    ln_s(x.ep.join("empty"), x.ep.join("out"));
}
fn e_emptydir(x: &mut Sec, _: &Ctx) {
    mkdir(x.ep.join("out"));
}
fn e_nogit(x: &mut Sec, _: &Ctx) {
    x.e_inst();
    rm_rf(&x.fk.join(".git"));
}
fn e_norepo(x: &mut Sec, t: &Ctx) {
    let _ = std::fs::remove_file(x.fk.join("rs/Cargo.toml"));
    x.fkc(t);
}
fn e_inst(x: &mut Sec, _: &Ctx) {
    x.e_inst();
}
fn e_emptysrc(x: &mut Sec, _: &Ctx) {
    w(x.eh.join(".config/agentkit/machine.yaml"), "sources:\n  - \"\"\n");
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("bash's gold: unix only");
    }
    let rp = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x86_64",
        ("macos", "aarch64") => "darwin-aarch64",
        _ => return t.skip("kit-rs: no kit-rs for this machine"),
    };
    let Some(mut gd) = Gold::load(t, "rs-sec") else { return t.skip("no gold for this OS (tests/gold/rs-sec)") };
    let Some(skg) = which("ssh-keygen") else { return t.skip("no ssh-keygen") };
    umask022();
    let gs0 = gd.subs.clone();
    let td = t.dir();
    let p = td.join("su");
    let h = p.join("home");
    let mut x = Sec {
        td: td.clone(),
        repo: t.repo(),
        rs: t.kit_rs(),
        c: h.join(".config/agentkit"),
        kl: h.join(".local/share/agentkit"),
        cl: h.join("src/agentkit"),
        h,
        p: p.clone(),
        k: td.join("skey"),
        rp,
        wr: td.join("rswrap"),
        sk: td.join("swapbin"),
        fu: td.join("fakeuname"),
        k1: String::new(),
        k2: String::new(),
        ks: String::new(),
        ksall: Vec::new(),
        swap: None,
        xpath: false,
        hold_ok: false,
        ap: td.join("ap"),
        ah: td.join("ap/home"),
        ac: td.join("ap/home/conf"),
        ep: td.join("ex"),
        eh: td.join("ex/home"),
        fk: td.join("ex/fk"),
        ew: td.join("exwrap"),
        kx: PathBuf::new(),
    };
    // kit-rs as the one CI would place for the commit installed: says that commit (.rev), does the rest as the kit-rs built here
    // in the installed kit's folder (~/.local/bin/kit, a link to it)
    w(&x.wr, format!("#!/bin/sh\n[ \"$*\" = --commit ] && {{ cat \"{k}/.rev\"; exit 0; }}\nKIT_RS_LIB={k}; export KIT_RS_LIB\nexec \"{}\" \"$@\"\n", s(&x.rs), k = s(&x.kl)));
    chmod(&x.wr, 0o755);
    // an ssh-keygen that, once a signature checks out, swaps approved.txt for SWAP_FROM (a list nobody signed)
    w(x.sk.join("ssh-keygen"), format!("#!/bin/sh\n\"{}\" \"$@\"; s=$?\n[ \"$1 $2 $s\" != \"-Y verify 0\" ] || [ ! -f \"${{SWAP_FROM:-/nonexistent}}\" ] || cp \"$SWAP_FROM\" \"$SWAP_TO\"\nexit $s\n", s(&skg)));
    chmod(x.sk.join("ssh-keygen"), 0o755);
    // a uname for a machine kit-rs is not built for
    w(x.fu.join("uname"), "#!/bin/sh\ncase $1 in -s|\"\") echo Plan9;; -m) echo mips;; esac\n");
    chmod(x.fu.join("uname"), 0o755);
    mkdir(&x.k);
    for (f, cm) in [("key", "approver"), ("bad", "other")] {
        let mut c = Command::new(&skg);
        c.args(["-q", "-t", "ed25519", "-N", "", "-C", cm, "-f"]).arg(x.k.join(f));
        quiet(c);
    }
    w(x.k.join("allowed_signers"), format!("jay namespaces=\"agentkit\" {}\n", rds(x.k.join("key.pub")).trim_end_matches('\n')));

    // ---------- self-update ----------
    let cases: &[(&str, Setup)] = &[
        ("newer", newer),
        ("newer_nokrs", newer_nokrs),
        ("newer0_nokrs", newer0_nokrs),
        ("other", other),
        ("other0", other0),
        ("badsum", badsum),
        ("badsum0", badsum0),
        ("nosum", nosum),
        ("nofile", nofile),
        ("lies", lies),
        ("lies0", lies0),
        ("other_uname", other_uname),
        ("latest", latest),
        ("latest_place", latest_place),
        ("ahead", ahead),
        ("noup", noup),
        ("norepo", norepo),
        ("noclone", noclone),
        ("held", held),
        ("held_odd", held_odd),
        ("held_ok", held_ok),
        ("host", host),
        ("host_rewrite", host_rewrite),
        ("fetchfail", fetchfail),
        ("oldinstall", oldinstall),
        ("installfail", installfail),
        ("machine_odd", machine_odd),
        ("nomachine", nomachine),
        ("signed", signed),
        ("signed_nokit", signed_nokit),
        ("signed_rsline", signed_rsline),
        ("signed_nosha", signed_nosha),
        ("signed_badsha", signed_badsha),
        ("signed_badsha0", signed_badsha0),
        ("signed_changed", signed_changed),
        ("forged", forged),
        ("badkey", badkey),
        ("nosigners", nosigners),
        ("older", older),
        ("oddserial", oddserial),
        ("stale", stale),
        ("noorigin", noorigin),
        ("notfound", notfound),
        ("swapped", swapped),
        ("broken", broken),
        ("broken_odd", broken_odd),
        ("bom", bom),
        ("bom_broken", bom_broken),
        ("appr_quote", appr_quote),
        ("appr_space", appr_space),
        ("appr_indent", appr_indent),
        ("signed_latest", signed_latest),
    ];
    let mut rs: BTreeMap<String, String> = BTreeMap::new();
    let (mut n_case, mut bad) = (0, String::new());
    let mut lock: BTreeMap<String, String> = BTreeMap::new();
    for (name, setup) in cases {
        let got = x.side(t, *setup);
        // (kit's lock: given back however it ends, below)
        lock.insert(name.to_string(), ["sync.lock", "sync.lock.rs"].iter().filter(|f| x.c.join(f).exists()).map(|f| s(&x.c.join(f))).collect::<Vec<_>>().join("\n"));
        let mut subs = gs0.clone();
        subs.extend(gold_commits(t, GENV, &x.commit_repos()));
        for (i, k) in x.ksall.iter().enumerate() {
            subs.push((format!("KS{}", i + 1), k.clone()));
            subs.push((format!("KSS{}", i + 1), k[..12].to_string()));
        }
        gd.subs = subs;
        let gold = gd.next("su");
        gd.got(&got);
        n_case += 1;
        if gold != got {
            bad += &format!(" {name}");
            t.say(&format!("  {name}:\n{}", diff(t, &gold, &got)));
        }
        rs.insert(name.to_string(), String::from_utf8_lossy(&got).into_owned());
    }
    t.check(&format!("kit self-update: kit-rs the same as bash in all {n_case} cases (words, exit code, what is installed, kit-rs placed or not, state.tsv, the clone)"), bad.is_empty(), &[&bad]);
    // a clone whose install.sh is older than the version gone to (nothing moves a clone): that version's own is run
    fn oldclone(x: &mut Sec, t: &Ctx) {
        newer(x, t);
        w(x.cl.join("unix/install.sh"), "cp nothing-here /nowhere/ || exit 1\n");
    }
    let oc = String::from_utf8_lossy(&x.side(t, oldclone)).into_owned();
    t.check(
        "kit self-update: the new version's own install.sh, not the clone's (older, failing): updated, the clone as it was, no install.new.sh left",
        oc.lines().any(|l| l == "== rc 0") && oc.contains("kit：已更新到 0.1.1") && oc.lines().any(|l| l == " M unix/install.sh") && !x.kl.join("install.new.sh").exists(),
        &[&oc],
    );
    // (#370) self_update_approvals／self_update_signers: kit itself only from signed versions (the sources as they are)
    fn self_only(x: &Sec) {
        edit_lines(&x.c.join("machine.yaml"), |l| if l.starts_with("approvals: ") || l.starts_with("signers: ") { format!("self_update_{l}") } else { l.to_string() });
    }
    fn self_signed(x: &mut Sec, t: &Ctx) {
        signed(x, t);
        self_only(x);
    }
    fn self_forged(x: &mut Sec, t: &Ctx) {
        forged(x, t);
        self_only(x);
    }
    let (ss, sf) = (String::from_utf8_lossy(&x.side(t, self_signed)).into_owned(), String::from_utf8_lossy(&x.side(t, self_forged)).into_owned());
    t.check(
        "#370: self_update_approvals: self-update goes to the signed commit, its kit-rs checked by the record; a forged list: not updated, exit 1",
        ss.lines().any(|l| l == "== rc 0") && ss.contains("sha256 對過核准紀錄") && ss.lines().any(|l| l == x.k2) && sf.lines().any(|l| l == "== rc 1") && sf.contains("簽章不對"),
        &[&ss, &sf],
    );
    // a self_update_ line kit does not read (indented, quoted), or approvals: written wrong next to them: stopped, never "none"
    fn self_indent(x: &mut Sec, t: &Ctx) {
        self_signed(x, t);
        edit_lines(&x.c.join("machine.yaml"), |l| if l.starts_with("self_update_approvals:") { format!("x:\n  {l}") } else { l.to_string() });
    }
    fn self_nosigners(x: &mut Sec, t: &Ctx) {
        self_signed(x, t);
        edit_lines(&x.c.join("machine.yaml"), |l| match l.strip_prefix("self_update_signers:") {
            Some(r) => format!("\"self_update_signers\":{r}"),
            None => l.to_string(),
        });
    }
    fn self_appr_broken(x: &mut Sec, t: &Ctx) {
        self_signed(x, t);
        edit_lines(&x.c.join("machine.yaml"), |l| if l.starts_with("self_update_approvals:") { format!("{l}\nx:\n  approvals: ~/x") } else { l.to_string() });
    }
    let bad: Vec<String> = [self_indent as fn(&mut Sec, &Ctx), self_nosigners, self_appr_broken].into_iter().map(|f| String::from_utf8_lossy(&x.side(t, f)).into_owned()).collect();
    let stopped = |o: &str, k: &str| o.lines().any(|l| l == "== rc 1") && o.contains(&format!("{k} 讀不出值")) && !o.lines().any(|l| l == x.k2);
    t.check(
        "#370: self_update_approvals indented, self_update_signers quoted, approvals: indented next to them: not updated, exit 1",
        stopped(&bad[0], "self_update_approvals") && stopped(&bad[1], "self_update_signers") && stopped(&bad[2], "的 approvals"),
        &[&bad[0], &bad[1], &bad[2]],
    );
    let r = |n: &str| rs.get(n).cloned().unwrap_or_default();
    let has = |n: &str, s: &str| r(n).contains(s);
    let line = |n: &str, s: &str| r(n).lines().any(|l| l == s);
    let starts = |n: &str, s: &str| r(n).lines().any(|l| l.starts_with(s));
    let rc = |n: &str, c: u32| starts(n, &format!("== rc {c}"));
    let ver = |n: &str, v: &str| {
        let ck = format!(" {}", cksum(format!("{v}\n").as_bytes()));
        r(n).lines().any(|l| l.starts_with("VERSION ") && l.len() >= 8 + ck.len() && l.ends_with(&ck))
    };
    let (k2, k2s) = (x.k2.clone(), x.k2[..12].to_string());
    t.check(
        "kit self-update by kit-rs: updated and kit-rs placed (SHA256SUMS; signed: the record), the approved commit checked out",
        has("newer", &format!("kit：kit-rs 放好了（kit-rs-{rp}，sha256 對過SHA256SUMS）")) && rc("newer", 0) && has("signed", "sha256 對過核准紀錄") && line("signed", &k2),
        &[&r("newer"), &r("signed")],
    );
    // (#372: every version needs its kit-rs, one an older kit's unix/kit marks KIT_NEEDS_RS=0 too: the *0 cases)
    let l1: Vec<&str> = ["newer_nokrs", "newer0_nokrs", "other", "other0", "badsum", "badsum0", "nosum", "nofile", "lies", "lies0", "other_uname", "signed_rsline", "signed_nosha", "signed_badsha", "signed_badsha0", "signed_changed"]
        .into_iter()
        // (a *0 case's version is its own commit, not k2: the gold has which)
        .filter(|c| !(rc(c, 1) && (has(c, &format!("kit: 不更新到 {k2s}：")) || c.contains('0') && starts(c, "kit: 不更新到 ")) && ver(c, "0.1.0")))
        .collect();
    t.check("kit self-update by kit-rs: a version that needs kit-rs is not gone to without its own kit-rs (each reason said), kit as it was, exit 1", l1.is_empty(), &[&l1.join(" ")]);
    t.check(
        "kit self-update by kit-rs: a sha256 not as SHA256SUMS or the record says, another commit, not there, says another commit, no kit-rs here: said why",
        has("badsum", "跟SHA256SUMS的 012345678901 不一樣")
            && has("signed_badsha", "跟核准紀錄的 012345678901 不一樣")
            && has("signed_changed", "跟核准紀錄的 ")
            && has("other", "是 111111111111 編的")
            && has("nofile", &format!("kit-rs 裡沒有 kit-rs-{rp}"))
            && has("lies", "在這台跑不起來，或說它不是這一版")
            && has("other_uname", "這台（Plan9 mips）沒有 kit-rs")
            && has("signed_rsline", &format!("核准紀錄沒有這一版的 kit-rs-{rp}"))
            && has("nosum", &format!("kit-rs 的 SHA256SUMS 沒有 kit-rs-{rp}")),
        &[&r("badsum"), &r("other"), &r("lies")],
    );
    let l2: Vec<&str> = ["forged", "badkey", "older", "nosigners", "stale", "signed_nokit", "noorigin", "notfound", "broken", "broken_odd", "bom", "bom_broken", "appr_quote", "appr_space", "appr_indent"]
        .into_iter()
        .filter(|c| !(rc(c, 1) && ver(c, "0.1.0")))
        .collect();
    t.check(
        "kit self-update by kit-rs: the signed list forged, by another key, older, no signers, not pulled, no line for kit, an approvals line written wrong, machine.yaml with a BOM and approvals: first, approvals quoted, with a space before the colon, indented: not updated",
        l2.is_empty()
            && has("forged", "簽章不對")
            && has("appr_space", "簽章不對")
            && has("appr_quote", "approvals 讀不出值")
            && has("appr_indent", "approvals 讀不出值")
            && has("badkey", "簽章不對")
            && has("older", "比上次用的舊")
            && has("stale", "沒辦法更新核准紀錄，不知道有沒有新核准的版本")
            && has("signed_nokit", "kit 本身（agentkit）沒有有效的核准，不更新"),
        &[&l2.join(" "), &r("forged"), &r("appr_quote")],
    );
    t.check(
        "kit self-update by kit-rs: approved.txt swapped after its signature was checked: the list checked is the one used (the signed commit installed)",
        line("swapped", &k2) && ver("swapped", "0.1.1"),
        &[&r("swapped")],
    );
    t.check(
        "kit self-update by kit-rs: held (office.conf hold=; one it cannot read too, said), a host not allowed (exit 1), no clone: refused before anything",
        has("held", "kit: 現在在 office.conf 的 hold=00:00-23:59 1-7 裡（例如盤中）")
            && has("held_odd", "hold= 看不懂")
            && rc("held_ok", 0)
            && has("host", "kit: evil.example 不在允許的主機清單：gitea.example")
            && rc("host", 1)
            && has("host_rewrite", "kit: git 設定把網址改到 other.example，不在允許的主機清單")
            && rc("host_rewrite", 1)
            && has("norepo", "不知道 kit 是從哪個 clone 裝的"),
        &[&r("held"), &r("host"), &r("host_rewrite"), &r("norepo")],
    );
    let lk: Vec<String> = ["newer", "held", "host", "host_rewrite", "norepo"].iter().filter(|c| lock.get(**c).is_none_or(|l| !l.is_empty())).map(|c| format!("{c}: {}", lock.get(*c).cloned().unwrap_or_default())).collect();
    t.check("kit self-update by kit-rs: kit's lock (sync.lock, sync.lock.rs) given back however it ends: updated, held, a host not allowed (Src::die, t1h on 785bca2), no clone", lk.is_empty(), &[&lk.join("; ")]);
    // kit-rs crashing (a panic) in kit self-update: said, with how to have a newer kit without it, which then does; kit as it was till then
    x.reset();
    x.base(t);
    newer(&mut x, t);
    let v0 = rds(x.kl.join("VERSION"));
    let env = |c: &mut Command| {
        c.current_dir(&x.p).env("HOME", &x.h).env("AGENTKIT_CONFIG", &x.c).env("AGENTKIT_SOURCES", x.h.join("agentkit"));
    };
    let mut c = x.c(t, &x.wr);
    c.arg("self-update").env("KIT_TEST", "1").env("KIT_RS_TEST_SELF_UPDATE_PANIC", "1");
    env(&mut c);
    let (crc, mut out) = {
        let r = run_in(c, &td.join(".o"));
        (r.rc, String::from_utf8_lossy(&[r.out, r.err].concat()).into_owned())
    };
    while out.ends_with('\n') {
        out.pop();
    }
    let v1 = rds(x.kl.join("VERSION"));
    let cl = s(&x.cl);
    let how = format!("git -C {cl} fetch && s=$(git -C {cl} show '@{{u}}:unix/install.sh') && sh -c \"$s\" sh --repo {cl} --rev '@{{u}}'");
    w(x.cl.join("unix/install.sh"), "exit 1\n");
    let mut c = x.c(t, "sh");
    c.args(["-c", &how]);
    env(&mut c);
    merged(c, &td.join(".o"));
    // (no such script there: that line fails, not 0)
    let mut c = x.c(t, "sh");
    c.args(["-c", &how.replace(":unix/install", ":unix/none")]);
    env(&mut c);
    let no = quiet(c);
    let mut kc = x.c(t, x.kl.join("kit-rs"));
    kc.arg("--commit");
    let kc = capture(kc);
    t.check(
        "kit self-update, kit-rs crashed: said, kit as it was; the line it says puts the newer kit and its kit-rs there (no such script there: that line fails, not 0)",
        crc > 128 && no != 0 && out.ends_with(&format!("kit: kit-rs 做 self-update 時當掉了。換新版：{how}")) && v1 == v0 && rds(x.kl.join("VERSION")) == "0.1.1\n" && kc == x.k2,
        &[&crc.to_string(), &out, &v1, &kc],
    );
    // (#822) a machine that builds kit-rs itself (kit's folder has kit-rs.build; ~/src/kit-rs.git has none): kit self-update
    // builds the newer commit's kit-rs from the clone's rs/ (cargo build --release --locked, KIT_COMMIT) and puts it in; no
    // cargo there: kit not updated; cargo failing: kit as it was. A cargo of the test's: it writes a kit-rs saying KIT_COMMIT
    let fc = td.join("fakecargo");
    let built = |x: &mut Sec, t: &Ctx, cargo: &str| -> (i32, String, String, String, String) {
        x.reset();
        x.base(t);
        let wa = x.p.join("w/agentkit");
        w(wa.join("rs/Cargo.toml"), "[package]\nname = \"kit-rs\"\n");
        x.git(t, &wa, &["add", "rs"]);
        newer_nokrs(x, t);
        // (kit as built here before: a whole kit, its kit-rs saying the commit installed)
        w(x.kl.join("kit-rs"), format!("#!/bin/sh\necho {}\n", x.k1));
        chmod(x.kl.join("kit-rs"), 0o755);
        w(x.kl.join("kit-rs.build"), "");
        rm_rf(&fc);
        mkdir(&fc);
        w(fc.join("cargo"), cargo);
        chmod(fc.join("cargo"), 0o755);
        let mut c = x.c(t, &x.wr);
        c.arg("self-update").env("KIT_TEST", "1").current_dir(&x.p).env("HOME", &x.h).env("AGENTKIT_CONFIG", &x.c).env("AGENTKIT_SOURCES", x.h.join("agentkit"));
        c.env_remove("XDG_CACHE_HOME").env("PATH", path_with(t, &[&fc, &x.sk])).env("CARGO_LOG", fc.join("log"));
        let r = run_in(c, &td.join(".o"));
        let mut kc = x.c(t, x.kl.join("kit-rs"));
        kc.arg("--commit");
        (r.rc, String::from_utf8_lossy(&[r.out, r.err].concat()).into_owned(), rds(x.kl.join("VERSION")), capture(kc), rds(fc.join("log")))
    };
    let ok_cargo = "#!/bin/sh\n[ \"$1\" = --version ] && { echo cargo 1; exit 0; }\n[ -f Cargo.toml ] || exit 3\necho \"$* $KIT_COMMIT\" >>\"$CARGO_LOG\"\nmkdir -p \"$CARGO_TARGET_DIR/release\"\nprintf '#!/bin/sh\\necho %s\\n' \"$KIT_COMMIT\" >\"$CARGO_TARGET_DIR/release/kit-rs\"\nchmod +x \"$CARGO_TARGET_DIR/release/kit-rs\"\n";
    let (rc, out, v, kc, log) = built(&mut x, t, ok_cargo);
    let k2 = x.k2.clone();
    t.check(
        "kit self-update, a machine that builds kit-rs itself (#822): the newer commit's kit-rs built from the clone's rs/ (cargo build --release --locked, KIT_COMMIT) and put in, ~/src/kit-rs.git not needed",
        rc == 0 && v == "0.1.1\n" && kc == k2 && log == format!("build --release --locked {k2}\n") && out.contains(&format!("kit：kit-rs 放好了（這台從原始碼編的，{}）", &k2[..12])) && !x.h.join(".cache/agentkit/kit-rs-build/src").exists(),
        &[&rc.to_string(), &out, &v, &kc, &log],
    );
    let (rc, out, v, kc, _) = built(&mut x, t, "#!/bin/sh\nexit 1\n");
    let k1 = x.k1.clone();
    t.check(
        "kit self-update, builds kit-rs itself, no cargo that runs: said, kit not updated",
        rc == 1 && v == "0.1.0\n" && kc == k1 && out.contains("這台自己編 kit-rs，可是找不到 cargo"),
        &[&rc.to_string(), &out, &v, &kc],
    );
    let (rc, out, v, kc, _) = built(&mut x, t, "#!/bin/sh\n[ \"$1\" = --version ] && exit 0\necho 'error: could not compile' >&2\nexit 101\n");
    t.check(
        "kit self-update, builds kit-rs itself, cargo build failing: what cargo said shown, why said, kit and its kit-rs as they were",
        rc == 1 && v == "0.1.0\n" && kc == k1 && out.contains("error: could not compile") && out.contains("cargo build 沒成功（結束碼 101"),
        &[&rc.to_string(), &out, &v, &kc],
    );
    // (t10v on a14ef6f7) approvals and kit-rs.build both: no cargo run, the signed kit-rs put in (its sha256 checked), said
    fn signed_build(x: &mut Sec, t: &Ctx) {
        signed(x, t);
        w(x.kl.join("kit-rs.build"), "");
        w(x.sk.join("cargo"), "#!/bin/sh\n: > \"$(dirname \"$0\")/cargo.ran\"\nexit 0\n");
        chmod(x.sk.join("cargo"), 0o755);
    }
    let sb = String::from_utf8_lossy(&x.side(t, signed_build)).into_owned();
    let ran = x.sk.join("cargo.ran").exists();
    for f in ["cargo", "cargo.ran"] {
        let _ = std::fs::remove_file(x.sk.join(f));
    }
    t.check(
        "kit self-update, approvals and kit-rs.build both (t10v): no cargo run, the signed kit-rs put in, sha256 checked against the record; said",
        !ran && sb.lines().any(|l| l == "== rc 0") && sb.contains("kit：這台有核准紀錄，不從原始碼編 kit-rs（kit-rs.build 不算），照核准紀錄放") && sb.contains("sha256 對過核准紀錄"),
        &[&ran.to_string(), &sb],
    );

    // ---------- kit status --json with approvals (rs/src/status.rs): the signed list here already, its serial, the approved
    // commits next to the ones in use, what waits for the signer ----------
    let (mut bad_st, mut n_st, mut st_signed) = (String::new(), 0, String::new());
    let st_cases: &[(&str, Setup)] = &[("signed", signed), ("signed_nokit", signed_nokit), ("forged", forged), ("badkey", badkey), ("nosigners", nosigners), ("older", older), ("stale", stale), ("notfound", notfound), ("signed_latest", signed_latest), ("broken", broken)];
    for (name, setup) in st_cases {
        x.reset();
        x.base(t);
        setup(&mut x, t);
        let ap = x.h.join("agentkit/.approvals");
        if *name != "signed_nokit" && !ap.is_dir() {
            let mut c = x.c(t, "git");
            c.args(["clone", "-q", &format!("file://{}/up/appr.git", s(&x.p))]).arg(&ap);
            quiet(c);
        }
        let mut subs = gs0.clone();
        subs.extend(gold_commits(t, GENV, &x.commit_repos()));
        gd.subs = subs;
        let got = x.stj(t);
        let gold = String::from_utf8_lossy(&gd.next("st")).trim_end_matches('\n').to_string();
        gd.got(format!("{got}\n").as_bytes());
        n_st += 1;
        if got != gold {
            bad_st += &format!(" {name}");
            t.say(&format!("  status {name}:\n{}", diff(t, gold.as_bytes(), got.as_bytes())));
        }
        if *name == "signed" {
            st_signed = got;
        }
    }
    t.check(
        &format!("kit status --json with approvals: kit-rs the same as bash ({n_st} cases: good, no list here, forged, another key, no signers, older, stale, an approvals line written wrong)"),
        bad_st.is_empty() && st_signed.contains("\"approvals\": {\"serial\": 1, \"used\": null, \"valid\": true}") && st_signed.contains("\"kind\": \"sign\", \"name\": \"agentkit\""),
        &[&bad_st, &st_signed],
    );

    // ---------- kit approve (rs/src/approve.rs): each case set up from nothing, its words, exit code, approved.txt and its
    // signature, the approvals repo's commits and what it pushed, state.tsv's sign lines ----------
    mkdir(&x.ap);
    let (a, sa, sb, key) = (s(&x.ap.join("appr")), s(&x.ap.join("srcA")), s(&x.ap.join("srcB")), s(&x.k.join("key")));
    #[derive(Clone, Copy, PartialEq)]
    enum How {
        Plain,
        Setsid,
        Tty(&'static str),
    }
    let mut ars: BTreeMap<String, String> = BTreeMap::new();
    let (mut na, mut abad) = (0, String::new());
    let mut acase = |x: &mut Sec, t: &Ctx, name: &str, setup: Setup, args: &[&str], cwd: Option<PathBuf>, how: How, cdpath: bool| {
        rm_rf(&x.ap);
        mkdir(&x.ap);
        x.abase(t);
        setup(x, t);
        let mut c = match how {
            How::Plain => x.akit(t, args),
            How::Setsid => {
                let mut c = x.c(t, "setsid");
                c.args(["-w", "bash", "-c", "HOME=$0 AGENTKIT_CONFIG=$1 \"$2\" approve \"${@:3}\""]).arg(&x.ah).arg(&x.ac).arg(t.kit_sh()).args(args);
                c
            }
            How::Tty(_) => {
                let mut w_ = vec!["env".to_string(), format!("HOME={}", s(&x.ah)), format!("AGENTKIT_CONFIG={}", s(&x.ac)), s(&t.kit_sh()), "approve".into()];
                w_.extend(args.iter().map(|a| a.to_string()));
                let line: String = w_.iter().map(|a| format!("{} ", q(a))).collect();
                let mut c = x.c(t, "script");
                c.args(["-qec", &line, "/dev/null"]);
                c
            }
        };
        c.env("KIT_RS", &x.rs).current_dir(cwd.unwrap_or_else(|| x.ap.clone()));
        if cdpath {
            c.env("CDPATH", &x.ap);
        }
        let r = match how {
            How::Tty(ans) => {
                let od = x.td.join(".o");
                mkdir(&od);
                let (fo, fe) = (od.join(".to"), od.join(".te"));
                let mut ch = c.stdin(Stdio::piped()).stdout(std::fs::File::create(&fo).unwrap()).stderr(std::fs::File::create(&fe).unwrap()).spawn().unwrap();
                let mut si = ch.stdin.take().unwrap();
                let ans = ans.to_string();
                let th = std::thread::spawn(move || {
                    use std::io::Write;
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    let _ = si.write_all(format!("{ans}\n").as_bytes());
                });
                let rc = ch.wait().map(rc_of).unwrap_or(-1);
                let _ = th.join();
                Run { rc, out: rd(&fo), err: rd(&fe) }
            }
            _ => run_in(c, &x.td.join(".o")),
        };
        let got = x.astate(t, &r);
        let mut repos = vec![x.ap.join("appr")];
        repos.extend(glob(&x.ap.join("up"), |n| n.ends_with(".git")));
        repos.extend(glob(&x.ap, |n| n.starts_with("src")));
        let mut subs = gs0.clone();
        subs.extend(gold_commits(t, GENV, &repos));
        subs.push(("SIG".into(), x.sig_ck()));
        gd.subs = subs;
        let gold = gd.next("ap");
        gd.got(&got);
        na += 1;
        if gold != got {
            abad += &format!(" {name}");
            t.say(&format!("  {name}:\n{}", diff(t, &gold, &got)));
        }
        ars.insert(name.to_string(), String::from_utf8_lossy(&got).into_owned());
    };
    fn anone(_: &mut Sec, _: &Ctx) {}
    fn once(x: &mut Sec, t: &Ctx) {
        x.once(t);
    }
    let pl = How::Plain;
    acase(&mut x, t, "first", anone, &[&a, &sa, "--key", &key, "--yes"], None, pl, false);
    acase(&mut x, t, "same", once, &[&a, &sa, "--key", &key, "--yes"], None, pl, false);
    acase(
        &mut x,
        t,
        "changed",
        |x, t| {
            x.once(t);
            x.newc(t, "srcA", "three");
            x.newc(t, "srcA", "four");
            x.git(t, &x.ap.join("srcA"), &["push", "-q", "origin", "main"]);
        },
        &[&a, &sa, "--yes"],
        None,
        pl,
        false,
    );
    acase(
        &mut x,
        t,
        "unpushed",
        |x, t| {
            x.once(t);
            x.newc(t, "srcA", "three");
        },
        &[&sa, "--yes"],
        None,
        pl,
        false,
    );
    acase(&mut x, t, "push", once, &[&a, &sa, &sb, "--yes", "--push"], None, pl, false);
    acase(&mut x, t, "dup", anone, &[&a, &sa, &sa, "--key", &key, "--yes"], None, pl, false);
    acase(&mut x, t, "dirty", |x, _| add(x.ap.join("srcA/f"), "x\n"), &[&a, &sa, "--key", &key, "--yes"], None, pl, false);
    let nothere = s(&x.ap.join("nothere"));
    acase(&mut x, t, "notclone", anone, &[&a, &nothere, "--key", &key, "--yes"], None, pl, false);
    acase(&mut x, t, "nokey", anone, &[&a, &sa, "--yes"], None, pl, false);
    acase(&mut x, t, "keyarg", anone, &[&a, &sa, "--key"], None, pl, false);
    let nokey = s(&x.ap.join("nokey"));
    acase(&mut x, t, "keymissing", anone, &[&a, &sa, "--key", &nokey, "--yes"], None, pl, false);
    let upd = s(&x.ap.join("up"));
    acase(&mut x, t, "apprnotgit", anone, &[&upd, &sa, "--key", &key, "--yes"], None, pl, false);
    acase(&mut x, t, "usage", anone, &[], None, pl, false);
    acase(&mut x, t, "usage1", anone, &[&a], None, pl, false);
    let bk = s(&x.ap.join("badkey"));
    acase(
        &mut x,
        t,
        "badkey",
        |x, _| {
            w(x.ap.join("badkey"), "not a key\n");
            chmod(x.ap.join("badkey"), 0o600);
        },
        &[&a, &sa, "--key", &bk, "--yes"],
        None,
        pl,
        false,
    );
    acase(
        &mut x,
        t,
        "hook",
        |x, _| {
            w(x.ap.join("appr/.git/hooks/pre-commit"), "#!/bin/sh\nexit 1\n");
            chmod(x.ap.join("appr/.git/hooks/pre-commit"), 0o755);
        },
        &[&a, &sa, "--key", &key, "--yes"],
        None,
        pl,
        false,
    );
    acase(
        &mut x,
        t,
        "pushfail",
        |x, t| {
            x.once(t);
            let n = s(&x.ap.join("up/nowhere.git"));
            x.git(t, &x.ap.join("appr"), &["remote", "set-url", "origin", &n]);
        },
        &[&a, &sa, "--yes", "--push"],
        None,
        pl,
        false,
    );
    let std_ = [a.as_str(), sa.as_str(), "--key", key.as_str(), "--yes"];
    acase(&mut x, t, "s007", |x, _| x.serial("007"), &std_, None, pl, false);
    acase(&mut x, t, "swrap", |x, _| x.serial("99999999999999999999"), &std_, None, pl, false);
    acase(&mut x, t, "sempty", |x, _| x.serial(""), &std_, None, pl, false);
    acase(&mut x, t, "crlf2", |x, _| w(x.ap.join("appr/approved.txt"), "serial: 4\nsrcA 1111111111111111111111111111111111111111\r\nsrcB 2222\r\n"), &std_, None, pl, false);
    let se = s(&x.ap.join("srcE"));
    acase(
        &mut x,
        t,
        "empty",
        |x, t| {
            let d = x.ap.join("srcE");
            x.gi(t, &d);
        },
        &[&a, &se, "--key", &key, "--yes"],
        None,
        pl,
        false,
    );
    let sad = x.ap.join("srcA");
    acase(&mut x, t, "relative", anone, &[&a, ".", "--key", "../../skey/key", "--yes"], Some(sad.clone()), pl, false);
    acase(&mut x, t, "relative2", anone, &["../appr", "../srcB/", "--key", &key, "--yes"], Some(sad), pl, false);
    acase(&mut x, t, "s08", |x, _| x.serial("08"), &std_, None, pl, false);
    acase(&mut x, t, "sx", |x, _| x.serial("x7"), &std_, None, pl, false);
    acase(&mut x, t, "crlf", |x, _| w(x.ap.join("appr/approved.txt"), "serial: 4\r\nsrcA 1111111111111111111111111111111111111111\r\n"), &std_, None, pl, false);
    let n24 = s(&x.ap.join("2024"));
    acase(&mut x, t, "num", |x, _| cp_r(&x.ap.join("srcA"), &x.ap.join("2024")), &[&a, &sb, &n24, "--key", &key, "--yes"], None, pl, false);
    acase(&mut x, t, "cdpath", anone, &std_, None, pl, true);
    let root = is_root();
    if !root {
        acase(
            &mut x,
            t,
            "readonly",
            |x, t| {
                let ap = x.ap.join("appr");
                w(ap.join("approved.txt"), "serial: 3\nsrcB 2222\n");
                x.git(t, &ap, &["add", "-A"]);
                x.git(t, &ap, &["commit", "-qm", "old"]);
                chmod(ap.join("approved.txt"), 0o444);
            },
            &std_,
            None,
            pl,
            false,
        );
    }
    let has_setsid = which("setsid").is_some();
    if has_setsid {
        acase(&mut x, t, "notty", anone, &[&a, &sa, "--key", &key], None, How::Setsid, false);
    } else {
        t.say("skip: no setsid (kit approve with no terminal)");
    }
    let sv = {
        let mut c = Command::new("script");
        c.arg("--version");
        String::from_utf8_lossy(&merged(c, &td.join(".o"))).into_owned()
    };
    if sv.contains("util-linux") {
        acase(&mut x, t, "tty-yes", anone, &[&a, &sa, "--key", &key], None, How::Tty("y"), false);
        acase(&mut x, t, "tty-no", anone, &[&a, &sa, "--key", &key], None, How::Tty("n"), false);
    } else {
        t.say("skip: no util-linux script (kit approve answered on a terminal)");
    }
    t.check(&format!("kit approve: kit-rs the same as bash in all {na} cases (words, exit code, approved.txt and its signature, the commits, what was pushed, state.tsv)"), abad.is_empty(), &[&abad]);
    let ar = |n: &str| ars.get(n).cloned().unwrap_or_default();
    let ahas = |n: &str, s: &str| ar(n).contains(s);
    let aline = |n: &str, s: &str| ar(n).lines().any(|l| l == s);
    let arc1 = |n: &str| ar(n).lines().any(|l| l.starts_with("== rc 1"));
    let goodsig = |n: &str| ar(n).lines().any(|l| l.starts_with("== sig ") && l.ends_with(" good"));
    let kl = format!("sign\tkey\t{key}");
    t.check(
        "kit approve by kit-rs: signed (the signature checks out), committed, the key and approvals repo kept; the next one: what changed, serial 2",
        goodsig("first") && ar("first").lines().any(|l| l.starts_with("srcA ")) && aline("first", "serial: 1") && aline("first", &kl) && aline("relative", &kl) && aline("changed", "serial: 2") && ahas("changed", "four") && ahas("push", "推上去了"),
        &[&ar("first"), &ar("relative"), &ar("changed")],
    );
    let mut stops = vec!["dirty", "notclone", "nokey", "keyarg", "keymissing", "apprnotgit", "usage", "usage1", "badkey", "hook", "pushfail"];
    if has_setsid {
        stops.push("notty");
    }
    let sbad: Vec<&str> = stops.into_iter().filter(|c| !arc1(c)).collect();
    t.check(
        "kit approve by kit-rs: stops (exit 1, nothing signed) on uncommitted changes, no clone, no key, a key that is not one, a commit refused, no terminal or not yes",
        sbad.is_empty()
            && (root || (arc1("readonly") && ahas("readonly", &format!("kit: 沒辦法寫 {a}/approved.txt，沒有簽章也沒有 commit")) && aline("readonly", "== sig  ") && aline("readonly", "serial: 3")))
            && ahas("dirty", "有還沒 commit 的改動")
            && ahas("badkey", "kit: 簽章失敗")
            && ahas("hook", "kit: commit 失敗")
            && ahas("pushfail", "但推不上去")
            && ahas("unpushed", "還沒 push 到任何遠端"),
        &[&sbad.join(" "), &ar("readonly"), &ar("dirty")],
    );
    let nbad: Vec<&str> = ["s08", "sx", "crlf", "num"].into_iter().filter(|c| !(arc1(c) && aline(c, "== sig  "))).collect();
    t.check(
        "kit approve: CDPATH changes nothing; a serial it cannot read (08, x7, a CR after it), a clone named like a number: said, exit 1, approved.txt as it was, nothing signed",
        goodsig("cdpath")
            && ahas("s08", "的 serial 看不懂：08；沒有簽")
            && aline("s08", "serial: 08")
            && ahas("sx", "的 serial 看不懂：x7；沒有簽")
            && aline("sx", "serial: x7")
            && ahas("num", "kit: 資料夾名字 2024 有反斜線或像數字")
            && nbad.is_empty(),
        &[&nbad.join(" "), &ar("s08"), &ar("num")],
    );

    // ---------- kit export-self (rs/src/export_self.rs): a fake kit repo (unix/kit, windows/kit.cmd and rs/Cargo.toml in it), export-self by
    // kit-rs (a kit-rs that says it is the commit unix/kit expects); its words, exit code and the folder written ----------
    w(&x.ew, format!("#!/bin/sh\n[ \"$*\" = --commit ] && {{ printf \"%s\\n\" \"$EXPECT_C\"; exit 0; }}\nexec \"{}\" \"$@\"\n", s(&x.rs)));
    chmod(&x.ew, 0o755);
    let mut ers: BTreeMap<String, String> = BTreeMap::new();
    let (mut ne, mut ebad) = (0, String::new());
    let mut ecase = |x: &mut Sec, t: &Ctx, name: &str, setup: ESetup, args: &[&str], cdpath: bool| {
        let got = x.eside(t, setup, args, cdpath);
        let mut subs = gs0.clone();
        subs.extend(gold_commits(t, GENV, std::slice::from_ref(&x.fk)));
        gd.subs = subs;
        let gold = gd.next("ex");
        gd.got(&got);
        ne += 1;
        if gold != got {
            ebad += &format!(" {name}");
            t.say(&format!("  {name}:\n{}", diff(t, &gold, &got)));
        }
        ers.insert(name.to_string(), String::from_utf8_lossy(&got).into_owned());
    };
    let (out, more) = (s(&x.ep.join("out")), s(&x.ep.join("more")));
    let out_ = format!("{out}/");
    ecase(&mut x, t, "ok", e_none, &[&out, "--version", "0.4.0+gitea.12"], false);
    ecase(&mut x, t, "noversion", e_none, &["out"], false);
    ecase(&mut x, t, "gone", e_gone, &[&out], false);
    ecase(&mut x, t, "emptydir", e_emptydir, &[&out_], false);
    ecase(&mut x, t, "ghword", e_ghword, &[&out], false);
    ecase(&mut x, t, "ghname", e_ghname, &[&out], false);
    ecase(&mut x, t, "private", e_private, &[&out], false);
    ecase(&mut x, t, "srcword", e_srcword, &[&out], false);
    ecase(&mut x, t, "link", e_link, &[&out], false);
    ecase(&mut x, t, "notempty", e_notempty, &[&out], false);
    ecase(&mut x, t, "file", e_file, &[&out], false);
    ecase(&mut x, t, "link2", e_link2, &[&out], false);
    ecase(&mut x, t, "nogit", e_nogit, &[&out], false);
    ecase(&mut x, t, "norepo", e_norepo, &[&out], false);
    ecase(&mut x, t, "inst", e_inst, &[&out], false);
    ecase(&mut x, t, "usage", e_none, &[], false);
    ecase(&mut x, t, "usage2", e_none, &[&out, &more], false);
    ecase(&mut x, t, "usage3", e_none, &["--frob"], false);
    ecase(&mut x, t, "usage4", e_none, &[&out, "--version"], false);
    ecase(&mut x, t, "badver", e_none, &[&out, "--version", "a b"], false);
    ecase(&mut x, t, "odd-ver", e_none, &[&out, "--version", "版"], false);
    ecase(&mut x, t, "odd-cdpath", e_none, &["out"], true);
    ecase(&mut x, t, "odd-emptysrc", e_emptysrc, &[&out], false);
    // kit-rs alone on that (its private words cannot be worked out): stopped, no folder made, no copy left that was never scanned
    rm_rf(&x.ep);
    mkdir(&x.ep);
    x.ebase(t);
    e_emptysrc(&mut x, t);
    let mut c = x.c(t, &x.rs);
    c.args(["export-self", &out]).current_dir(&x.ep).env("HOME", &x.eh).env("KIT_RS_LIB", x.fk.join("unix"));
    let erc = quiet(c);
    t.check("kit export-self by kit-rs: private words it cannot work out: stopped before the folder is made (none left)", erc == 1 && std::fs::symlink_metadata(x.ep.join("out")).is_err(), &[&erc]);
    t.check(&format!("kit export-self: kit-rs the same as bash in all {ne} cases (words, exit code, the folder: each file and its mode)"), ebad.is_empty(), &[&ebad]);
    let xr = |n: &str| ers.get(n).cloned().unwrap_or_default();
    let xh = |n: &str, s: &str| xr(n).contains(s);
    let xst = |n: &str, s: &str| xr(n).lines().any(|l| l.starts_with(s));
    let xrc1 = |n: &str| xst(n, "== rc 1");
    // (nothing after "== out")
    let noout = |n: &str| xr(n).lines().skip_while(|l| !l.starts_with("== out")).count() == 1;
    let refused: Vec<&str> = ["ghword", "ghname", "private", "srcword", "link"].into_iter().filter(|c| !(xrc1(c) && noout(c))).collect();
    let pl_ = xr("private").to_lowercase();
    t.check(
        "kit export-self by kit-rs: exported (VERSION, INSTALL.md, the modes), refused on GitHub, private words, links, submodules, binaries (the folder taken away)",
        xh("ok", "kit：已匯出 ")
            && xst("ok", "./tests/t.sh -rwxr-xr-x")
            && xst("ok", "./INSTALL.md ")
            && !["LICENSE", "CHANGELOG", "private-words", "github"].iter().any(|w| xh("ok", w))
            && xh("ghword", "docs/guide.md:2: 有 GitHub 的字")
            && xr("ghword").lines().any(|l| l == "kit export-self: docs/c:d.md: 有 GitHub 的字")
            && xh("ghname", "docs/<不公開>: 檔名有 GitHub 的字")
            && xh("private", "tests/t.sh:1: 有不該公開的字")
            && xh("private", "docs/logo.png: 只能放文字檔")
            && xh("private", "docs/tool.EXE: 不能放執行檔或壓縮檔")
            && !pl_.contains("topsecret")
            && !pl_.contains("repoword")
            && xh("srcword", "README.md:2: 有不該公開的字")
            && xh("link", "docs/link.md: 不能放捷徑（symlink）")
            && xh("link", "sub: 不能用 git submodule")
            && refused.is_empty(),
        &[&refused.join(" "), &xr("ok"), &xr("ghword"), &xr("private")],
    );
    t.check(
        "kit export-self: CDPATH changes nothing; a version past ASCII, private words it cannot work out: said, exit 1, no folder",
        xh("odd-cdpath", "kit：已匯出 ") && xrc1("odd-ver") && xh("odd-ver", "kit: 版本只能用英文、數字和 . + - _：版") && xrc1("odd-emptysrc") && xh("odd-emptysrc", "私人字眼讀不完整"),
        &[&xr("odd-ver"), &xr("odd-emptysrc")],
    );
    rm_rf(&p);
    rm_rf(&x.ap);
    rm_rf(&x.ep);
}
}
