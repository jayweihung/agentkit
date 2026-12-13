//! kit install-tool and kit install-deps in kit-rs (tests/sh/rs-tool.sh; #291, rs/src/tool.rs, rs/src/deps.rs). Each case is set
//! up from nothing, then run by kit-rs (unix/kit hands it over at its top, as the old section's kit-rs side: install-deps' 4 and
//! 6 leave kit sync's part to bash); stdout, stderr, the exit code, the programs run (fake brew, apt-get, winget, scoop, npm,
//! python3, id, uname, xcode-select, the venv's python: each says what it was asked in calls.log, none installs anything real),
//! the fake programs there afterwards (install-tool) or every file under the home, a folder with its own and TMPDIR
//! (install-deps) compared with bash's, kept in tests/gold/rs-tool/ (#357). PATH: the fakes, then the system's programs but the
//! ones a case fakes or takes away.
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
use std::process::Command;

/// a case's folders and what its setup asks of the run (lib.sh's names: P, H, C, S, FB; XENV, XOS, XPATH, SIG)
struct Tl {
    td: PathBuf,
    p: PathBuf,
    h: PathBuf,
    c: PathBuf,
    s: PathBuf,
    fb: PathBuf,
    pj: PathBuf,
    sys: PathBuf,
    kit: PathBuf,
    rs: PathBuf,
    fall: PathBuf,
    id: String,
    vpy: PathBuf,
    xenv: Vec<(String, String)>,
    xos: String,
    xpath: String,
    sig: bool,
}

type Setup = fn(&mut Tl, &Ctx);

impl Tl {
    fn xenv(&mut self, k: &str, v: &str) {
        self.xenv.push((k.into(), v.into()));
    }
    /// fake NAME BODY: a program in FB that says what it was asked (calls.log), then runs BODY
    fn fake(&self, name: &str, body: &str) {
        let f = self.fb.join(name);
        w(&f, format!("#!/bin/sh\necho \"{name} $*\" >> \"$LOG\"\n{body}"));
        chmod(&f, 0o755);
    }
    /// ver NAME VERSION: a program that says its version
    fn ver(&self, name: &str, v: &str) {
        self.fake(name, &format!("echo {name} {v}\n"));
    }
    /// recipe NAME LINES: a source's tools/NAME.yaml
    fn recipe(&self, name: &str, lines: &str) {
        w(self.s.join("tools").join(format!("{name}.yaml")), format!("{lines}\n"));
    }
    fn base(&self) {
        for d in [&self.h, &self.c, &self.s, &self.fb] {
            mkdir(d);
        }
        w(self.s.join("kit.yaml"), "name: s\n");
        w(self.c.join("machine.yaml"), format!("# written by kit - use kit add / kit rm instead of editing\nsources:\n  - {}\nadded: []\nremoved: []\n", s(&self.s)));
        w(self.fb.join("id"), format!("#!/bin/sh\n[ \"$1\" = -u ] && {{ echo \"${{FAKE_UID:-1000}}\"; exit 0; }}\nexec \"{}\" \"$@\"\n", self.id));
        chmod(self.fb.join("id"), 0o755);
        // brew: installs node (v26.1.0) or frob (1.2.3) as a fake program, a package named bad... fails
        self.fake(
            "brew",
            "case \"$1 $2\" in\n  *bad*|*\"$FAIL\"*) exit 1;;\n  \"upgrade node\"|\"install node\") [ -n \"$NOOP\" ] || { printf '#!/bin/sh\\necho v26.1.0\\n' > \"$FB/node\"; chmod +x \"$FB/node\"; };;\n  \"install frob\") printf '#!/bin/sh\\necho frob 1.2.3\\n' > \"$FB/frob\"; chmod +x \"$FB/frob\";;\nesac\nexit 0\n",
        );
    }
    /// kit ARGS (through unix/kit, kit-rs: SIDE) with the case's environment: install-tool's (DEPS false) or install-deps'
    fn kit_cmd(&self, t: &Ctx, side: &Path, deps: bool, xenv: &[(String, String)], args: &[&str]) -> Command {
        let mut c = cmd(t, &self.kit);
        c.env("HOME", &self.h).env("AGENTKIT_CONFIG", &self.c).env("AGENTKIT_SOURCES", self.h.join("agentkit")).env("KIT_RS", side).env("KIT_RS_LOG", &self.fall).env("LOG", self.p.join("calls.log")).env("FB", &self.fb);
        if deps {
            c.env("P", &self.p).env("TMPDIR", self.p.join("tmp"));
            for k in ["FAIL", "NOBIN", "PIPFAIL", "VENVFAIL", "SLEEPER"] {
                c.env(k, "");
            }
            c.env("KIT_OS", "linux");
            let mut p = self.fb.clone().into_os_string();
            p.push(":");
            p.push(&self.sys);
            c.env("PATH", p);
        } else {
            c.env("FAIL", "_none").env("NOOP", "").env("KIT_OS", &self.xos).env("PATH", format!("{}:{}", s(&self.fb), self.xpath));
        }
        for (k, v) in xenv {
            c.env(k, v);
        }
        c.args(args).current_dir(&self.p);
        c
    }
    fn tstate(&self, r: &Run) -> Vec<u8> {
        let mut o = format!("== rc {}\n== stdout\n", r.rc).into_bytes();
        o.extend(&r.out);
        o.extend(b"== stderr\n");
        o.extend(&r.err);
        o.extend(b"== calls\n");
        o.extend(rd(self.p.join("calls.log")));
        o.extend(b"== programs\n");
        o.extend(ls(&self.fb, false).into_bytes());
        o
    }
    /// side_: one install-tool case, its state
    fn side(&mut self, t: &Ctx, setup: Setup, args: &[&str]) -> Vec<u8> {
        rm_rf(&self.p);
        mkdir(&self.p);
        self.xenv.clear();
        self.xos = "linux".into();
        self.xpath = s(&self.sys);
        self.base();
        setup(self, t);
        let c = self.kit_cmd(t, &self.rs.clone(), false, &self.xenv.clone(), args);
        let r = run_in(c, &self.td.join(".o"));
        self.tstate(&r)
    }

    // ---------- install-deps ----------
    /// skill NAME [FILE CONTENT]…: a skill in the source
    fn skill(&self, n: &str, files: &[(&str, &str)]) {
        let d = self.s.join("skills").join(n);
        w(d.join("SKILL.md"), format!("---\nname: {n}\ndescription: x\n---\nx\n"));
        for (f, c) in files {
            w(d.join(f), format!("{c}\n"));
        }
    }
    /// copy NAME: kit's copies of it: the account's (Claude, Codex and omp's), a folder's own (Claude's)
    fn copy(&self, n: &str) {
        let from = self.s.join("skills").join(n);
        for d in [self.h.join(".claude/skills"), self.h.join(".agents/skills"), self.pj.join(".claude/skills")] {
            mkdir(&d);
            cp_r(&from, &d.join(n));
        }
        add(self.c.join("state.tsv"), format!("skill\t{n}\tx\nskill.agents\t{n}\tx\ndir:{}:skill\t{n}\tx\n", s(&self.pj)));
    }
    fn mcp(&self, n: &str, text: &str) {
        w(self.s.join("mcp").join(format!("{n}.yaml")), format!("{text}\n"));
    }
    fn dbase(&self) {
        mkdir(&self.pj);
        w(self.c.join("dirs"), format!("{}\n", s(&self.pj)));
        w(self.c.join("state.tsv"), format!("dir\t{}\tx\n", s(&self.pj)));
        w(self.pj.join(".agentkit"), "");
        w(self.c.join("machine.yaml"), format!("# written by kit - use kit add / kit rm instead of editing\nsources:\n  - {}\nadded: [skill:packed, skill:pyskill, skill:both]\nremoved: []\n", s(&self.s)));
        self.skill("packed", &[("package.json", PJSON), ("package-lock.json", LOCK3)]);
        self.copy("packed");
        self.skill("nolock", &[("package.json", PJSON)]);
        self.copy("nolock");
        self.skill("pyskill", &[("requirements.txt", REQS)]);
        self.copy("pyskill");
        self.skill("both", &[("package.json", PJSON), ("requirements.txt", "requests==2.32.0")]);
        self.copy("both");
        self.skill("drawer", &[("package.json", "{\"name\": \"drawer\", \"engines\": {\"node\": \">=18\"}}"), ("requirements.txt", "# nothing\n   ")]);
        self.skill("pyown", &[("requirements.txt", "requests")]);
        mkdir(self.s.join("skills/pyown/.venv"));
        self.skill("nodemod", &[("package.json", PJSON)]);
        mkdir(self.s.join("skills/nodemod/node_modules"));
        // npm: the copy changed by hand (its own node_modules): not linked; nolock's agents copy is another version: not linked
        mkdir(self.h.join(".claude/skills/nolock/node_modules"));
        w(self.h.join(".agents/skills/nolock/package.json"), "{\"name\": \"y\"}\n");
        w(self.fb.join("npm"), NPM);
        chmod(self.fb.join("npm"), 0o755);
        w(
            self.fb.join("python3"),
            format!("#!/bin/sh\necho \"python3 $* @ $(pwd)\" >> \"$LOG\"\n[ \"$1 $2\" = \"-m venv\" ] || exit 0\n[ -z \"$VENVFAIL\" ] || exit 1\nmkdir -p \"$3/bin\" && cp \"{}\" \"$3/bin/python\"\n", s(&self.vpy)),
        );
        chmod(self.fb.join("python3"), 0o755);
        mkdir(self.s.join("mcp"));
    }
    /// pre ARGS…: kit install-deps ARGS done before the case (by kit-rs), what it did not logged
    fn pre(&self, t: &Ctx, args: &[&str]) {
        let mut a = vec!["install-deps"];
        a.extend(args);
        quiet(self.kit_cmd(t, &self.rs, true, &[], &a));
        let _ = std::fs::remove_file(self.p.join("calls.log"));
    }
    /// dstate: rc, out, err, the calls, every file under home, proj and tmp (a link: where to; a file: its cksum, this run's
    /// folder and kit's taken out), CLAUDE.md, state.tsv (kit sync's ver_record time out); .new.XXXXXX, kit-mcp.XXXXXX
    fn dstate(&self, t: &Ctx, r: &Run) -> Vec<u8> {
        let mut o = format!("== rc {}\n== stdout\n", r.rc).into_bytes();
        o.extend(&r.out);
        o.extend(b"== stderr\n");
        o.extend(&r.err);
        o.extend(b"== calls\n");
        o.extend(rd(self.p.join("calls.log")));
        o.extend(b"== files\n");
        let mut v = Vec::new();
        for root in ["home", "proj", "tmp"] {
            if std::fs::symlink_metadata(self.p.join(root)).is_ok() {
                walk(&self.p, root, &mut v);
            }
        }
        v.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        let (tt, kd) = (s(&self.td), s(&t.repo()));
        for f in v {
            let p = self.p.join(&f);
            let m = std::fs::symlink_metadata(&p);
            if m.as_ref().map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                o.extend(format!("{f} -> {}\n", std::fs::read_link(&p).map(|l| s(&l)).unwrap_or_default()).into_bytes());
            } else if f == "home/.config/agentkit/state.tsv" {
                o.extend(format!("{f} (below)\n").into_bytes());
            } else if p.is_file() {
                let b = rep(&rep(&rd(&p), tt.as_bytes(), b"T"), kd.as_bytes(), b"KIT");
                o.extend(format!("{f} {}\n", cksum(&b)).into_bytes());
            } else {
                o.extend(format!("{f}/\n").into_bytes());
            }
        }
        o.extend(b"== CLAUDE.md\n");
        o.extend(rd(self.h.join(".claude/CLAUDE.md")));
        o.extend(b"== state.tsv\n");
        o.extend(ver_time(&rd(self.c.join("state.tsv"))));
        norm(&o)
    }
    /// dside: one install-deps case (SIG: in its own process group, Ctrl-C once its installer started), its state
    fn dside(&mut self, t: &Ctx, setup: Setup, args: &[&str]) -> Vec<u8> {
        rm_rf(&self.p);
        mkdir(self.p.join("tmp"));
        self.xenv.clear();
        self.sig = false;
        self.base();
        self.dbase();
        setup(self, t);
        let c = self.kit_cmd(t, &self.rs.clone(), true, &self.xenv.clone(), args);
        let r = if self.sig { sig_run(c, &self.td.join(".o"), &self.p.join("started")) } else { run_in(c, &self.td.join(".o")) };
        let _ = std::fs::remove_file(self.p.join("started"));
        self.dstate(t, &r)
    }
}

/// find ROOT (under P) without following links, each name P-relative
fn walk(p: &Path, rel: &str, v: &mut Vec<String>) {
    v.push(rel.to_string());
    let d = p.join(rel);
    if std::fs::symlink_metadata(&d).map(|m| m.is_dir()).unwrap_or(false) {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            walk(p, &format!("{rel}/{}", e.file_name().to_string_lossy()), v);
        }
    }
}
/// sed -E 's/\.new\.[A-Za-z0-9]{6}/.new.XXXXXX/g; s/kit-mcp\.[A-Za-z0-9]{6}/kit-mcp.XXXXXX/g'
fn norm(b: &[u8]) -> Vec<u8> {
    let mut x = b.to_vec();
    for pre in [&b".new."[..], &b"kit-mcp."[..]] {
        let mut o = Vec::with_capacity(x.len());
        let mut i = 0;
        while i < x.len() {
            if x[i..].starts_with(pre) && x.len() >= i + pre.len() + 6 && x[i + pre.len()..i + pre.len() + 6].iter().all(|c| c.is_ascii_alphanumeric()) {
                o.extend_from_slice(pre);
                o.extend_from_slice(b"XXXXXX");
                i += pre.len() + 6;
            } else {
                o.push(x[i]);
                i += 1;
            }
        }
        x = o;
    }
    x
}
/// sed -E 's/^(ver	[^	]*	[^ ]*) [0-9]+ /\1 T /' on each line (kit sync's ver_record: the time it ran)
fn ver_time(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len());
    for l in b.split_inclusive(|&c| c == b'\n') {
        let mut done = false;
        if let Some(r) = l.strip_prefix(b"ver\t") {
            if let Some(t1) = r.iter().position(|&c| c == b'\t') {
                let a = 4 + t1 + 1;
                if let Some(sp) = l[a..].iter().position(|&c| c == b' ') {
                    let d0 = a + sp + 1;
                    let n = l[d0..].iter().take_while(|c| c.is_ascii_digit()).count();
                    if n > 0 && l.get(d0 + n) == Some(&b' ') {
                        o.extend_from_slice(&l[..d0]);
                        o.extend_from_slice(b"T");
                        o.extend_from_slice(&l[d0 + n..]);
                        done = true;
                    }
                }
            }
        }
        if !done {
            o.extend_from_slice(l);
        }
    }
    o
}
/// C in a process group of its own (set -m, &), its stdout and stderr in files; once STARTED is there (10 s at most) and
/// 0.3 s more: Ctrl-C to the group; its exit code
fn sig_run(mut c: Command, dir: &Path, started: &Path) -> Run {
    use std::os::unix::process::CommandExt;
    let (o, e) = (dir.join(".run-o"), dir.join(".run-e"));
    mkdir(dir);
    let (fo, fe) = (std::fs::File::create(&o).unwrap(), std::fs::File::create(&e).unwrap());
    let rc = match c.process_group(0).stdin(std::process::Stdio::null()).stdout(fo).stderr(fe).spawn() {
        Ok(mut ch) => {
            for _ in 0..100 {
                if started.exists() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            std::thread::sleep(std::time::Duration::from_millis(300));
            kill_group(ch.id(), 2);
            ch.wait().map(rc_of).unwrap_or(-1)
        }
        Err(_) => 127,
    };
    let r = Run { rc, out: rd(&o), err: rd(&e) };
    let _ = std::fs::remove_file(&o);
    let _ = std::fs::remove_file(&e);
    r
}

const LOCK3: &str = "{\"lockfileVersion\": 3, \"packages\": {\"\": {\"dependencies\": {\"left-pad\": \"1.3.0\"}}, \"node_modules/left-pad\": {\"version\": \"1.3.0\", \"resolved\": \"https://registry.npmjs.org/left-pad/-/left-pad-1.3.0.tgz\", \"integrity\": \"sha512-XI5MPzVNApjAyhQzphX8BkmKsKUxD4LdyK24iZeQEGg9ylg3cs3KHoxHhvlaXRBmtqI9zaxOttfQ9EE5zORWb4w==\"}}}";
const PJSON: &str = "{\"name\": \"x\", \"dependencies\": {\"left-pad\": \"1.3.0\"}}";
const REQS: &str = "# what it needs\nrequests==2.32.0\nrich[jupyter] >=13, <15 ; python_version >= \"3.9\"\ncertifi ; sys_platform != 'win32' and python_version < \"4\"  # ok";
const NPM: &str = r#"#!/bin/sh
echo "npm $* @ $(pwd)" >> "$LOG"
[ "$FAIL" = npm ] && exit 3
[ -z "$SLEEPER" ] || { mkdir -p node_modules/left-pad; touch "$P/started"; exec sleep 30; }
mkdir -p node_modules/left-pad && echo x > node_modules/left-pad/index.js
p=$(sed -n 's/.*"dependencies": {"\([^"]*\)".*/\1/p' package.json)
case $p in mcp-*) mkdir -p "node_modules/$p"; if [ -n "$NOBIN" ]; then printf '{"name": "%s"}\n' "$p"; else printf '{"name": "%s", "bin": {"%s": "cli.js"}}\n' "$p" "$p"; echo x > "node_modules/$p/cli.js"; fi > "node_modules/$p/package.json";; esac
exit 0
"#;
const VPY: &str = r#"#!/bin/sh
echo "venv-python $* @ $(pwd)" >> "$LOG"
[ -z "$PIPFAIL" ] || exit 1
[ -z "$SLEEPER" ] || { touch "$P/started"; exec sleep 30; }
for b in $(grep -E '^[A-Za-z0-9]' requirements.txt | sed 's/[=<>~!;[ ].*//'); do printf '#!/bin/sh\n' > "venv/bin/$b"; chmod +x "venv/bin/$b"; done
"#;

// ---------- install-tool's setups ----------
fn none(_: &mut Tl, _: &Ctx) {}
fn old(x: &mut Tl, _: &Ctx) {
    x.ver("node", "v16.2.0");
}
fn oldq(x: &mut Tl, t: &Ctx) {
    old(x, t);
    x.xenv("QUIET", "1");
}
fn dry(x: &mut Tl, _: &Ctx) {
    x.xenv("KIT_DRY_RUN", "1");
}
fn olddry(x: &mut Tl, t: &Ctx) {
    old(x, t);
    dry(x, t);
}
fn stillold(x: &mut Tl, t: &Ctx) {
    old(x, t);
    x.xenv("NOOP", "1");
}
fn frob(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "title: Frob\nbin: [frob]\ninstall:\n  linux: [brew badfrob, brew frob]");
}
fn allfail(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "title: Frob\ninstall:\n  linux: [brew bad1, brew bad2]");
}
fn nobrew(x: &mut Tl, t: &Ctx) {
    allfail(x, t);
    let _ = std::fs::remove_file(x.fb.join("brew"));
}
fn apt(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "install:\n  linux: [apt frob]");
    let _ = std::fs::remove_file(x.fb.join("brew"));
    x.fake("apt-get", "printf '#!/bin/sh\\necho frob 2.0.1\\n' > \"$FB/frob\"; chmod +x \"$FB/frob\"\n");
    x.xenv.clear();
    x.xenv("FAKE_UID", "0");
}
fn apt_user(x: &mut Tl, t: &Ctx) {
    apt(x, t);
    x.xenv.clear();
}
fn aptbad(x: &mut Tl, t: &Ctx) {
    apt(x, t);
    x.recipe("frob", "install:\n  linux: [apt frob-, apt frob+, apt frob]");
}
fn pip(x: &mut Tl, _: &Ctx) {
    x.recipe("pyfrob", "bin: [pyfrob]\ninstall:\n  linux: [pip pyfrob]");
    x.fake("python3", "[ \"$1 $2 $3\" = \"-m pip install\" ] && { printf '#!/bin/sh\\necho pyfrob 0.9.1\\n' > \"$FB/pyfrob\"; chmod +x \"$FB/pyfrob\"; }\n");
}
fn pip_up(x: &mut Tl, t: &Ctx) {
    pip(x, t);
    x.fake("pyfrob", "echo pyfrob 0.1\n");
}
fn winget(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "title: Frob\ninstall:\n  windows: [winget Frob.Frob, scoop frob]\n  linux: [brew x]");
    x.xos = "windows".into();
    x.fake("winget", "case \"$*\" in *--scope*) exit 1;; esac\nprintf '#!/bin/sh\\necho frob 3.1\\n' > \"$FB/frob\"; chmod +x \"$FB/frob\"\n");
}
fn winget_fail(x: &mut Tl, t: &Ctx) {
    winget(x, t);
    x.fake("winget", "exit 1\n");
    x.fake("scoop", "exit 1\n");
}
fn winget_up(x: &mut Tl, t: &Ctx) {
    winget(x, t);
    x.fake("frob", "echo frob 1.0\n");
}
fn scoop(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "install:\n  windows: [scoop extras/frob]");
    x.xos = "windows".into();
    x.fake("scoop", "printf '#!/bin/sh\\necho frob 4.0.2\\n' > \"$FB/frob\"; chmod +x \"$FB/frob\"\n");
}
fn badlines(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "install:\n  linux: [brew user/tap/frob, curl frob, brew a b, brew, apt -frob, brew frob]");
}
fn missing(x: &mut Tl, _: &Ctx) {
    x.xenv("NOOP", "1");
}
// a probe that says its version, then hangs (kept: what it said before it was stopped); one that hangs first (not there)
fn late(x: &mut Tl, _: &Ctx) {
    x.fake("node", "echo v20.1.0\nexec sleep 30\n");
    x.xenv("KIT_PROBE_WAIT", "1");
}
fn slow(x: &mut Tl, _: &Ctx) {
    x.fake("node", "sleep 30\necho v20.1.0\n");
    x.xenv("KIT_PROBE_WAIT", "1.5");
}
fn oddwait(x: &mut Tl, t: &Ctx) {
    old(x, t);
    x.xenv.clear();
    x.xenv("KIT_PROBE_WAIT", "+1");
}
fn oddos(x: &mut Tl, _: &Ctx) {
    x.xos = "lin\\ux".into();
}
fn oddyaml(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "bin: [frob\ninstall:\n  linux: [brew frob]");
}
fn oddmachine(x: &mut Tl, _: &Ctx) {
    w(x.c.join("machine.yaml"), "sources: [x\n");
}
fn oddglob(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "bin: [fr*b]\ninstall:\n  linux: [brew frob]");
}
fn oddfn(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "bin: [say]\ninstall:\n  linux: [brew frob]");
}
fn oddbuiltin(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "bin: [echo]\ninstall:\n  linux: [brew frob]");
}
fn oddline(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "install:\n  linux: [brew fröb]");
}
fn own(x: &mut Tl, _: &Ctx) {
    x.recipe("node", "install:\n  linux: [scoop node]");
}
fn two(x: &mut Tl, _: &Ctx) {
    x.fake("python", "echo Python 3.11.4\n");
}
fn blank(x: &mut Tl, _: &Ctx) {
    x.recipe("frob", "bin: \" \"\ninstall:\n  linux: [brew frob]");
}
// no KIT_OS: uname -s's (a Mac here; not logged: asked as often as bash's subshells do)
fn uname(x: &mut Tl, _: &Ctx) {
    w(x.fb.join("uname"), "#!/bin/sh\necho Darwin\n");
    chmod(x.fb.join("uname"), 0o755);
    x.xos = String::new();
    x.recipe("frob", "install:\n  mac: [brew frob]\n  linux: [brew bad]");
}
// the Mac's /usr/bin/git without the Command Line Tools (KIT_CLT=no, or xcode-select -p failing): not there
fn xs(x: &Tl, body: &str) {
    w(x.fb.join("xcode-select"), format!("#!/bin/sh\n{body}\n"));
    chmod(x.fb.join("xcode-select"), 0o755);
}
fn clt(x: &mut Tl, _: &Ctx) {
    x.xpath = "/usr/bin:/bin".into();
    x.xos = "mac".into();
    x.xenv.clear();
    x.xenv("KIT_CLT", "no");
    x.xenv("NOOP", "1");
}
fn clt_ask(x: &mut Tl, _: &Ctx) {
    x.xpath = "/usr/bin:/bin".into();
    x.xos = "mac".into();
    x.xenv.clear();
    x.xenv("NOOP", "1");
    xs(x, "exit 1");
}
fn clt_ok(x: &mut Tl, _: &Ctx) {
    x.xpath = "/usr/bin:/bin".into();
    x.xos = "mac".into();
    xs(x, "echo /Library/Developer/CommandLineTools");
}
// stopped (TERM) while the installer runs: exit 130 once it is done
fn term(x: &mut Tl, _: &Ctx) {
    x.fake("brew", "kill -TERM $PPID; sleep 1\n");
}

// ---------- install-deps' setups ----------
fn d_dry(x: &mut Tl, _: &Ctx) {
    x.xenv.clear();
    x.xenv("KIT_DRY_RUN", "1");
}
fn quiet_(x: &mut Tl, _: &Ctx) {
    x.xenv.clear();
    x.xenv("QUIET", "1");
}
fn fail(x: &mut Tl, _: &Ctx) {
    x.xenv.clear();
    x.xenv("FAIL", "npm");
}
fn nonpm(x: &mut Tl, _: &Ctx) {
    let _ = std::fs::remove_file(x.fb.join("npm"));
}
fn nopy(x: &mut Tl, _: &Ctx) {
    let _ = std::fs::remove_file(x.fb.join("python3"));
}
fn again(x: &mut Tl, t: &Ctx) {
    x.pre(t, &["packed"]);
}
fn changed(x: &mut Tl, t: &Ctx) {
    x.pre(t, &["packed"]);
    w(x.s.join("skills/packed/package.json"), "{\"name\": \"x\", \"dependencies\": {\"left-pad\": \"1.3.1\"}}\n");
    let _ = std::fs::remove_file(x.s.join("skills/packed/package-lock.json"));
}
fn pyagain(x: &mut Tl, t: &Ctx) {
    x.pre(t, &["pyskill"]);
}
fn pychanged(x: &mut Tl, t: &Ctx) {
    x.pre(t, &["pyskill"]);
    w(x.s.join("skills/pyskill/requirements.txt"), "requests==2.33.0\n");
}
fn pyfail(x: &mut Tl, t: &Ctx) {
    pychanged(x, t);
    x.xenv.clear();
    x.xenv("PIPFAIL", "1");
}
fn venvfail(x: &mut Tl, t: &Ctx) {
    pychanged(x, t);
    x.xenv.clear();
    x.xenv("VENVFAIL", "1");
}
fn leftover(x: &mut Tl, t: &Ctx) {
    x.pre(t, &["pyskill"]);
    let _ = std::fs::rename(x.c.join("pydeps/pyskill"), x.c.join("pydeps/pyskill.old"));
    mkdir(x.c.join("pydeps/pyskill/half"));
}
fn nomachine(x: &mut Tl, _: &Ctx) {
    let _ = std::fs::remove_file(x.c.join("machine.yaml"));
}
// npm packages kit does not install, and ones it does (an alias, an override pointing at a dependency, a v1 lock, your registry)
fn npmbad(x: &mut Tl, _: &Ctx) {
    x.skill("npmgit", &[("package.json", r#"{"name": "g", "dependencies": {"left-pad": "1.3.0"}, "optionalDependencies": {"tool": "github:someone/tool"}}"#)]);
    x.skill(
        "npmlock",
        &[
            ("package.json", r#"{"name": "l", "dependencies": {"tool": "^1.0.0"}}"#),
            ("package-lock.json", r#"{"lockfileVersion": 3, "packages": {"": {}, "node_modules/tool": {"version": "1.0.0", "resolved": "git+ssh://git@git.example.org/someone/tool.git#abc", "integrity": "sha512-x"}}}"#),
        ],
    );
    x.skill(
        "npmreg",
        &[
            ("package.json", r#"{"name": "r", "dependencies": {"tool": "^1.0.0"}}"#),
            ("package-lock.json", r#"{"lockfileVersion": 3, "packages": {"": {}, "node_modules/tool": {"version": "1.0.0", "resolved": "https://npm.example.com/r/tool/-/tool-1.0.0.tgz", "integrity": "sha512-x"}}}"#),
        ],
    );
    x.skill(
        "npmlink",
        &[
            ("package.json", r#"{"name": "k", "dependencies": {"tool": "1"}}"#),
            ("package-lock.json", r#"{"lockfileVersion": 2, "packages": {"": {}, "node_modules/tool": {"link": true, "resolved": "../tool"}}, "dependencies": {"tool": {"version": "file:../tool"}}}"#),
        ],
    );
    x.skill(
        "npmint",
        &[("package.json", r#"{"name": "i", "dependencies": {"tool": "1"}}"#), ("package-lock.json", r#"{"lockfileVersion": 3, "packages": {"node_modules/tool": {"resolved": "https://registry.npmjs.org/tool/-/tool-1.0.0.tgz", "integrity": "md5-x"}}}"#)],
    );
    x.skill(
        "npmv1",
        &[
            ("package.json", r#"{"name": "v", "dependencies": {"a": "~1.2"}}"#),
            ("package-lock.json", r#"{"lockfileVersion": 1, "dependencies": {"a": {"version": "1.2.3", "resolved": "https://registry.npmjs.org/a/-/a-1.2.3.tgz", "integrity": "sha1-x", "dependencies": {"b": {"version": "2.0.0", "resolved": "https://registry.npmjs.org/b/-/b-2.0.0.tgz", "integrity": "sha512-y"}, "c": {"bundled": true}}}}}"#),
        ],
    );
    x.skill(
        "npmv1bad",
        &[
            ("package.json", r#"{"name": "v", "dependencies": {"a": "1"}}"#),
            ("package-lock.json", r#"{"lockfileVersion": 1, "dependencies": {"a": {"version": "1.2.3", "resolved": "https://registry.npmjs.org/a/-/a-1.2.3.tgz", "integrity": "sha1-x", "dependencies": {"b": {"version": "2.0.0", "resolved": "http://registry.npmjs.org/b/-/b-2.0.0.tgz", "integrity": "sha512-y"}}}}}"#),
        ],
    );
    x.skill("npmover", &[("package.json", r#"{"name": "o", "dependencies": {"x": "npm:@s/y@^2", "z": "latest"}, "overrides": {"x": {"q": "$x", "r": "1.0.0 || 2"}}}"#)]);
    x.skill("npmoverbad", &[("package.json", r#"{"name": "o", "dependencies": {"x": "1"}, "overrides": {"x": {"q": "file:../q"}}}"#)]);
    x.skill("npmalias", &[("package.json", r#"{"name": "a", "dependencies": {"x": "npm:.hidden@1"}}"#)]);
    x.skill("npmpeer", &[("package.json", r#"{"name": "p", "dependencies": {"x": "1"}, "peerDependencies": {"y": "https://x.example/y.tgz"}}"#)]);
    x.skill("npmodd", &[("package.json", r#"{"name": "o", "dependencies": {"x": {"version": "1"}}}"#)]);
    x.skill("npmws", &[("package.json", r#"{"name": "w", "dependencies": {"x": "1"}, "workspaces": ["../../elsewhere/*"]}"#)]);
    x.skill("npmdev", &[("package.json", r#"{"name": "d", "dependencies": {"x": "1"}, "devDependencies": {"y": "file:../y"}}"#)]);
    x.skill("npmjson", &[("package.json", PJSON), ("package-lock.json", r#"{"lockfileVersion": 3, "packages": {"#)]);
}
fn npmrc(x: &mut Tl, t: &Ctx) {
    npmbad(x, t);
    w(x.h.join(".npmrc"), "registry=https://npm.example.com/r\r\n");
}
// requirements kit does not take
fn pybad(x: &mut Tl, _: &Ctx) {
    x.skill("pybad", &[("requirements.txt", "requests\n--index-url http://elsewhere.invalid/")]);
    x.skill("pymark", &[("requirements.txt", "requests ; python_version >= \"3.8\" --config-settings=x=y")]);
    x.skill("pyurl", &[("requirements.txt", "x @ https://x.example/x.whl")]);
    x.skill("pyext", &[("requirements.txt", "a[b")]);
    x.skill("pyver", &[("requirements.txt", "a==1,")]);
    x.skill("pyname", &[("requirements.txt", "a.")]);
}
// the lock: busy (KIT_LOCK_WAIT 3 s), left by a killed kit (older than 10 minutes), KIT_LOCKED (a kit that holds it already)
fn busy(x: &mut Tl, _: &Ctx) {
    mkdir(x.c.join("sync.lock"));
    x.xenv.clear();
    x.xenv("KIT_LOCK_WAIT", "3");
}
fn stale(x: &mut Tl, t: &Ctx) {
    mkdir(x.c.join("sync.lock"));
    let mut c = cmd(t, "touch");
    c.args(["-t", "202001010000"]).arg(x.c.join("sync.lock"));
    quiet(c);
}
fn held(x: &mut Tl, _: &Ctx) {
    mkdir(x.c.join("sync.lock"));
    x.xenv.clear();
    x.xenv("KIT_LOCKED", "1");
}
fn sig(x: &mut Tl, _: &Ctx) {
    x.sig = true;
    x.xenv.clear();
    x.xenv("SLEEPER", "1");
}
fn pysig(x: &mut Tl, t: &Ctx) {
    x.pre(t, &["pyskill"]);
    w(x.s.join("skills/pyskill/requirements.txt"), "requests==2.33.0\n");
    sig(x, t);
}
// MCP packages: npm (npx PKG@VERSION), pip (uvx PKG==VERSION), none, a bad npx option, no version
fn mcps(x: &mut Tl, _: &Ctx) {
    x.mcp("mnpm", "command: npx\nargs: [-y, mcp-thing@1.2.3]");
    x.mcp("mpip", "command: uvx\nargs: [mcp-py==0.4.1]");
    x.mcp("mnone", "command: some-server");
    x.mcp("mbad", "command: npx\nargs: [--foo, mcp-thing@1.2.3]");
    x.mcp("mnover", "command: npx\nargs: [-y, mcp-thing]");
}
fn mcpagain(x: &mut Tl, t: &Ctx) {
    mcps(x, t);
    x.pre(t, &["mcp", "mnpm"]);
}
fn mcpnobin(x: &mut Tl, t: &Ctx) {
    mcps(x, t);
    x.xenv.clear();
    x.xenv("NOBIN", "1");
}
fn mcpfail(x: &mut Tl, t: &Ctx) {
    mcps(x, t);
    fail(x, t);
}
fn mcpdry(x: &mut Tl, t: &Ctx) {
    mcps(x, t);
    d_dry(x, t);
}
fn mcpnomachine(x: &mut Tl, t: &Ctx) {
    mcps(x, t);
    nomachine(x, t);
}
// what bash reads its own way: given back to it
fn o_wait(x: &mut Tl, _: &Ctx) {
    x.xenv.clear();
    x.xenv("KIT_LOCK_WAIT", "x");
}
fn o_cd(x: &mut Tl, _: &Ctx) {
    x.xenv.clear();
    x.xenv("CDPATH", "/tmp");
}
fn o_name(x: &mut Tl, _: &Ctx) {
    x.skill("15", &[("package.json", PJSON)]);
}
fn o_dir(x: &mut Tl, _: &Ctx) {
    add(x.c.join("dirs"), format!("{}/a\\b\n", s(&x.p)));
}
fn o_py(x: &mut Tl, _: &Ctx) {
    // ($(printf 'requests # caf\351'): latin-1, not UTF-8)
    let d = x.s.join("skills/pyodd");
    w(d.join("SKILL.md"), "---\nname: pyodd\ndescription: x\n---\nx\n");
    w(d.join("requirements.txt"), b"requests # caf\xe9\n");
}
fn o_yaml(x: &mut Tl, _: &Ctx) {
    w(x.c.join("machine.yaml"), "sources: [x\n");
}
fn o_mcp(x: &mut Tl, _: &Ctx) {
    x.mcp("modd", "command: npx\nargs: [-y, mcp-thing@1.2.3");
}

/// the system's programs, but the ones the cases fake or take away: links in SYS
fn sys_links(sys: &Path) {
    use std::os::unix::fs::PermissionsExt;
    mkdir(sys);
    for d in ["/usr/local/bin", "/usr/bin", "/bin"] {
        let mut v: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
        v.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        for n in v {
            let skip = matches!(n.as_str(), "node" | "nodejs" | "npm" | "npx" | "python" | "python3" | "pip" | "pip3" | "brew" | "apt" | "apt-get" | "winget" | "scoop" | "xcode-select" | "id" | "frob" | "pyfrob") || n.starts_with("python3.");
            let f = Path::new(d).join(&n);
            let x = std::fs::metadata(&f).map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false);
            if !skip && x && std::fs::symlink_metadata(sys.join(&n)).is_err() {
                ln_s(&f, sys.join(&n));
            }
        }
    }
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("bash's gold: unix only");
    }
    let Some(mut gd) = Gold::load(t, "rs-tool") else { return t.skip("no gold for this OS (tests/gold/rs-tool)") };
    umask022();
    let td = t.dir();
    let gitv = {
        let mut c = cmd(t, "git");
        c.arg("--version");
        capture(c).split_whitespace().nth(2).unwrap_or("").to_string()
    };
    gd.subs.push(("GITV".into(), gitv));
    let p = td.join("tl");
    let rdir = td.join("tlres");
    let fall = td.join("tl.fall");
    w(&fall, "");
    mkdir(&rdir);
    let h = p.join("home");
    let id = {
        let mut c = Command::new("sh");
        c.args(["-c", "command -v id"]);
        capture(c)
    };
    let mut x = Tl {
        td: td.clone(),
        c: h.join(".config/agentkit"),
        s: p.join("src"),
        fb: p.join("fb"),
        pj: p.join("proj"),
        h,
        p: p.clone(),
        sys: td.join("sys"),
        kit: t.kit_sh(),
        rs: t.kit_rs(),
        fall: fall.clone(),
        id,
        vpy: td.join("venv-python"),
        xenv: Vec::new(),
        xos: String::new(),
        xpath: String::new(),
        sig: false,
    };
    sys_links(&x.sys);

    let mut rs: BTreeMap<String, String> = BTreeMap::new();
    let (mut n_case, mut bad) = (0, String::new());
    let tool: &[(&str, Setup, &[&str])] = &[
        ("there", old, &["install-tool", "node"]),
        ("there_q", oldq, &["install-tool", "node"]),
        ("min_dry", olddry, &["install-tool", "node", "--min", "18"]),
        ("upgrade", old, &["install-tool", "node", "--min", "18"]),
        ("upgrade_q", oldq, &["install-tool", "node", "--min", "18.0.1"]),
        ("still_old", stillold, &["install-tool", "node", "--min", "18"]),
        ("install", none, &["install-tool", "node"]),
        ("install_dry", dry, &["install-tool", "node"]),
        ("installed_missing", missing, &["install-tool", "node"]),
        ("norecipe", none, &["install-tool", "frob"]),
        ("badname", none, &["install-tool", "Node"]),
        ("u_none", none, &["install-tool"]),
        ("u_two", none, &["install-tool", "node", "git"]),
        ("u_opt", none, &["install-tool", "-x"]),
        ("u_min", none, &["install-tool", "node", "--min"]),
        ("u_minbad", none, &["install-tool", "node", "--min", "1a"]),
        ("u_minempty", none, &["install-tool", "node", "--min", ""]),
        ("u_empty_first", old, &["install-tool", "", "node"]),
        ("u_empty_last", old, &["install-tool", "node", ""]),
        ("src", frob, &["install-tool", "frob"]),
        ("allfail", allfail, &["install-tool", "frob"]),
        ("nobrew", nobrew, &["install-tool", "frob"]),
        ("nobrew_min", nobrew, &["install-tool", "frob", "--min", "3"]),
        ("apt", apt, &["install-tool", "frob"]),
        ("apt_user", apt_user, &["install-tool", "frob"]),
        ("aptbad", aptbad, &["install-tool", "frob"]),
        ("pip", pip, &["install-tool", "pyfrob"]),
        ("pip_up", pip_up, &["install-tool", "pyfrob", "--min", "0.9"]),
        ("winget", winget, &["install-tool", "frob"]),
        ("winget_fail", winget_fail, &["install-tool", "frob"]),
        ("winget_up", winget_up, &["install-tool", "frob", "--min", "2"]),
        ("scoop", scoop, &["install-tool", "frob"]),
        ("badlines", badlines, &["install-tool", "frob"]),
        ("late", late, &["install-tool", "node"]),
        ("slow", slow, &["install-tool", "node"]),
        ("own", own, &["install-tool", "node"]),
        ("two", two, &["install-tool", "python"]),
        ("blank", blank, &["install-tool", "frob"]),
        ("uname", uname, &["install-tool", "frob"]),
        ("clt", clt, &["install-tool", "git"]),
        ("clt_ask", clt_ask, &["install-tool", "git"]),
        ("clt_ok", clt_ok, &["install-tool", "git"]),
        ("term", term, &["install-tool", "node"]),
        ("oddwait", oddwait, &["install-tool", "frob"]),
        ("oddos", oddos, &["install-tool", "frob"]),
        ("oddyaml", oddyaml, &["install-tool", "frob"]),
        ("oddmachine", oddmachine, &["install-tool", "frob"]),
        ("oddglob", oddglob, &["install-tool", "frob"]),
        ("oddfn", oddfn, &["install-tool", "frob"]),
        ("oddbuiltin", oddbuiltin, &["install-tool", "frob"]),
        ("oddline", oddline, &["install-tool", "frob"]),
    ];
    for (name, setup, args) in tool {
        let gold = gd.next("case");
        let got = x.side(t, *setup, args);
        gd.got(&got);
        n_case += 1;
        if gold != got {
            bad += &format!(" {name}");
            t.say(&format!("  {name}:\n{}", diff(t, &gold, &got)));
        }
        rs.insert(name.to_string(), String::from_utf8_lossy(&got).into_owned());
    }
    t.check(&format!("kit install-tool: kit-rs the same as bash in all {n_case} cases (words, exit code, the installers run and what they were asked)"), bad.is_empty(), &[&bad]);
    let r = |n: &str| rs.get(n).cloned().unwrap_or_default();
    let has = |n: &str, x: &str| r(n).contains(x);
    let line = |n: &str, x: &str| r(n).lines().any(|l| l == x);
    let starts = |n: &str, x: &str| r(n).lines().any(|l| l.starts_with(x));
    t.check(
        "kit install-tool by kit-rs: already there, too old (upgrade, then looked at again), not there (install), dry run (only said)",
        line("there", "kit：這台已經有 Node.js 16.2.0")
            && line("upgrade", "brew upgrade node")
            && line("upgrade", "kit：Node.js 26.1.0 裝好了")
            && line("install", "brew install node")
            && line("min_dry", "kit：執行 brew upgrade node")
            && !starts("min_dry", "brew ")
            && !has("there_q", "已經有"),
        &[&r("there"), &r("upgrade"), &r("min_dry")],
    );
    let ss = s(&x.s);
    let stop: Vec<&str> = ["still_old", "installed_missing", "norecipe", "badname", "u_none", "u_two", "u_opt", "u_min", "u_minbad", "u_minempty", "u_empty_last", "allfail", "nobrew", "apt_user", "winget_fail", "clt", "clt_ask"]
        .into_iter()
        .filter(|c| !starts(c, "== rc 1"))
        .collect();
    t.check(
        "kit install-tool by kit-rs: each way stops with its words and exit 1",
        stop.is_empty()
            && has("still_old", "還是 16.2.0，不到 18")
            && has("installed_missing", "裝完了，但還是找不到 Node.js")
            && has("norecipe", "tools/frob.yaml）")
            && has("allfail", "每一種裝法都沒有成功（最後是 brew）")
            && has("nobrew_min", &format!("請自己裝 Frob 3 以上（linux 的裝法寫在 {ss}/tools/frob.yaml）"))
            && line("clt", "brew install git"),
        &[&stop.join(" "), &r("still_old"), &r("nobrew_min")],
    );
    let aptbad: Vec<String> = r("aptbad").lines().filter(|l| l.starts_with("apt-get ")).map(String::from).collect();
    t.check(
        "kit install-tool by kit-rs: one way fails, the next; apt as root only; pip; winget for the whole machine when not for the account; scoop",
        has("src", "kit: 用 brew 裝失敗")
            && line("src", "kit：Frob 1.2.3 裝好了")
            && line("apt", "apt-get install -y frob")
            && aptbad.join("\n") == "apt-get install -y frob"
            && !starts("apt_user", "apt-get ")
            && line("pip", "python3 -m pip install --user --only-binary=:all: pyfrob")
            && has("pip_up", "--upgrade pyfrob")
            && has("winget", "改成一般安裝：winget install --id Frob.Frob -e --accept-source-agreements")
            && line("winget_up", "winget upgrade --id Frob.Frob -e --accept-source-agreements --accept-package-agreements")
            && line("scoop", "scoop install extras/frob")
            && r("badlines").lines().filter(|l| l.starts_with("brew ")).count() == 1,
        &[&r("src"), &r("apt"), &r("aptbad"), &r("winget"), &r("badlines")],
    );
    t.check(
        "kit install-tool by kit-rs: a probe that hangs is stopped after KIT_PROBE_WAIT (what it said kept), a Mac without the Command Line Tools has no git",
        line("late", "kit：這台已經有 Node.js 20.1.0") && line("slow", "brew install node") && has("clt_ok", "kit：這台已經有 git ") && line("uname", "brew install frob"),
        &[&r("late"), &r("slow"), &r("clt_ok"), &r("uname")],
    );
    t.check("kit install-tool by kit-rs: stopped (TERM) while it installs: exit 130, nothing more said", starts("term", "== rc 130") && !has("term", "用 brew 裝失敗"), &[&r("term")]);
    let fl = rds(&fall);
    let odd: Vec<&str> = ["oddwait", "oddyaml", "oddmachine"].into_iter().filter(|c| !(starts(c, "== rc 1") && !starts(c, "brew "))).collect();
    t.check(
        "kit install-tool: kit-rs did it all itself; a KIT_PROBE_WAIT that is no number, a yaml error: said, exit 1, nothing installed",
        !fl.lines().any(|l| l.starts_with("tool-odd\t"))
            && odd.is_empty()
            && has("oddwait", "kit: KIT_PROBE_WAIT 要是秒數")
            && has("oddyaml", "kit: 有一份 yaml 寫壞了，先修好再試：yaml: ")
            && has("oddmachine", "kit: 有一份 yaml 寫壞了"),
        &[&fl, &odd.join(" "), &r("oddwait"), &r("oddyaml")],
    );

    // ---------- install-deps ----------
    w(&x.vpy, VPY);
    chmod(&x.vpy, 0o755);
    let (mut n_case, mut bad) = (0, String::new());
    let mut deps: Vec<(String, Setup, Vec<&str>)> = vec![];
    let mut d = |n: &str, f: Setup, a: &[&'static str]| deps.push((n.to_string(), f, a.to_vec()));
    d("d_npm", none, &["install-deps", "packed"]);
    d("d_npm_skill", none, &["install-deps", "skill", "packed"]);
    d("d_npm_q", quiet_, &["install-deps", "packed"]);
    d("d_npm_dry", d_dry, &["install-deps", "packed"]);
    d("d_npm_again", again, &["install-deps", "packed"]);
    d("d_npm_changed", changed, &["install-deps", "packed"]);
    d("d_nolock", none, &["install-deps", "nolock"]);
    d("d_npm_fail", fail, &["install-deps", "packed"]);
    d("d_nonpm", nonpm, &["install-deps", "packed"]);
    d("d_pip", none, &["install-deps", "pyskill"]);
    d("d_pip_dry", d_dry, &["install-deps", "pyskill"]);
    d("d_pip_again", pyagain, &["install-deps", "pyskill"]);
    d("d_pip_changed", pychanged, &["install-deps", "pyskill"]);
    d("d_pip_fail", pyfail, &["install-deps", "pyskill", "pip"]);
    d("d_venv_fail", venvfail, &["install-deps", "pyskill"]);
    d("d_leftover", leftover, &["install-deps", "pyskill"]);
    d("d_nopy", nopy, &["install-deps", "pyskill"]);
    d("d_both", none, &["install-deps", "both"]);
    d("d_both_npm", none, &["install-deps", "both", "npm"]);
    d("d_both_pip", none, &["install-deps", "both", "pip"]);
    d("d_both_dry", d_dry, &["install-deps", "both"]);
    d("d_none", none, &["install-deps", "drawer"]);
    d("d_pyown", none, &["install-deps", "pyown"]);
    d("d_nodemod", none, &["install-deps", "nodemod"]);
    d("d_notfound", none, &["install-deps", "nosuch"]);
    d("d_nomachine", nomachine, &["install-deps", "packed"]);
    for c in ["npmgit", "npmlock", "npmreg", "npmlink", "npmint", "npmv1", "npmv1bad", "npmover", "npmoverbad", "npmalias", "npmpeer", "npmodd", "npmjson", "npmws", "npmdev"] {
        d(&format!("d_{c}"), npmbad, &["install-deps", c]);
    }
    d("d_npmrc", npmrc, &["install-deps", "npmreg"]);
    for c in ["pybad", "pymark", "pyurl", "pyext", "pyver", "pyname"] {
        d(&format!("d_{c}"), pybad, &["install-deps", c]);
    }
    d("u_none", none, &["install-deps"]);
    d("u_npm", none, &["install-deps", "npm"]);
    d("u_two", none, &["install-deps", "packed", "npm", "pip"]);
    d("u_opt", none, &["install-deps", "-x"]);
    d("u_empty", none, &["install-deps", ""]);
    d("u_names", none, &["install-deps", "packed", "nolock"]);
    d("u_badname", none, &["install-deps", "../../x"]);
    d("m_badname", mcps, &["install-deps", "mcp", "Bad.Name"]);
    d("u_skill", none, &["install-deps", "skill"]);
    d("u_mcp", none, &["install-deps", "mcp"]);
    d("u_mcp3", none, &["install-deps", "mcp", "a", "b"]);
    d("u_mcp_npm", none, &["install-deps", "mcp", "npm"]);
    d("u_hook", busy, &["install-deps", "--hook"]);
    d("l_busy", busy, &["install-deps", "packed"]);
    d("l_stale", stale, &["install-deps", "packed"]);
    d("l_held", held, &["install-deps", "packed"]);
    d("s_npm", sig, &["install-deps", "packed"]);
    d("s_pip", pysig, &["install-deps", "pyskill"]);
    d("m_npm", mcps, &["install-deps", "mcp", "mnpm"]);
    d("m_npm_again", mcpagain, &["install-deps", "mcp", "mnpm"]);
    d("m_pip", mcps, &["install-deps", "mcp", "mpip"]);
    d("m_none", mcps, &["install-deps", "mcp", "mnone"]);
    d("m_bad", mcps, &["install-deps", "mcp", "mbad"]);
    d("m_nover", mcps, &["install-deps", "mcp", "mnover"]);
    d("m_notfound", mcps, &["install-deps", "mcp", "nosuch"]);
    d("m_nobin", mcpnobin, &["install-deps", "mcp", "mnpm"]);
    d("m_fail", mcpfail, &["install-deps", "mcp", "mnpm"]);
    d("m_dry", mcpdry, &["install-deps", "mcp", "mpip"]);
    d("m_nomachine", mcpnomachine, &["install-deps", "mcp", "mnpm"]);
    d("o_wait", o_wait, &["install-deps", "packed"]);
    d("o_cdpath", o_cd, &["install-deps", "packed"]);
    d("o_name", o_name, &["install-deps", "15"]);
    d("o_dir", o_dir, &["install-deps", "packed"]);
    d("o_py", o_py, &["install-deps", "pyodd"]);
    d("o_yaml", o_yaml, &["install-deps", "packed"]);
    d("o_mcp", o_mcp, &["install-deps", "mcp", "modd"]);
    let mut rs: BTreeMap<String, String> = BTreeMap::new();
    for (name, setup, args) in &deps {
        let gold = gd.next("dcase");
        let got = x.dside(t, *setup, args);
        gd.got(&got);
        n_case += 1;
        if gold != got {
            bad += &format!(" {name}");
            t.say(&format!("  {name}:\n{}", diff(t, &gold, &got)));
        }
        rs.insert(name.clone(), String::from_utf8_lossy(&got).into_owned());
    }
    let r = |n: &str| rs.get(n).cloned().unwrap_or_default();
    let has = |n: &str, x: &str| r(n).contains(x);
    let line = |n: &str, x: &str| r(n).lines().any(|l| l == x);
    let starts = |n: &str, x: &str| r(n).lines().any(|l| l.starts_with(x));
    // rf: the files only ("== files" up to "== CLAUDE.md")
    let rf = |n: &str| {
        let x = r(n);
        let a = x.find("\n== files\n").map(|i| i + 1).unwrap_or(x.len());
        let b = x[a..].find("\n== CLAUDE.md\n").map(|i| a + i + 14).unwrap_or(x.len());
        x[a..b].to_string()
    };
    let (pp, cc) = (s(&p), s(&x.c));
    t.check(
        &format!("kit install-deps: kit-rs the same as bash in all {n_case} cases (words, exit code, npm and pip run and where, kit's stores, the copies' links, the lock, CLAUDE.md, kit sync's part after it)"),
        bad.is_empty(),
        &[&bad],
    );
    t.check(
        "kit install-deps by kit-rs: npm ci (a lock) or npm install in a folder next to kit's store, swapped in; each copy kit put linked, but one changed by hand or of another version; the python line for a venv",
        line("d_npm", &format!("npm ci --ignore-scripts --omit=dev --no-audit --no-fund @ {pp}/home/.config/agentkit/deps/packed.new.XXXXXX"))
            && line("d_npm", &format!("home/.claude/skills/packed/node_modules -> {cc}/deps/packed/node_modules"))
            && line("d_npm", &format!("home/.agents/skills/packed/node_modules -> {cc}/deps/packed/node_modules"))
            && line("d_npm", &format!("proj/.claude/skills/packed/node_modules -> {cc}/deps/packed/node_modules"))
            && starts("d_nolock", "npm install ")
            && line("d_nolock", "home/.claude/skills/nolock/node_modules/")
            && !has("d_nolock", "agents/skills/nolock/node_modules")
            && line("d_pip", &format!("home/.claude/skills/pyskill/.venv -> {cc}/pydeps/pyskill/venv"))
            && has("d_pip", ".venv/bin/python")
            && line("d_npm_again", "kit：packed 的 npm 套件已經裝好了")
            && !starts("d_npm_again", "npm "),
        &[&r("d_npm"), &r("d_nolock"), &r("d_pip")],
    );
    let half = |f: &str| f.contains(".new") || f.contains(".old") || f.contains("kit-mcp.") || f.contains("sync.lock");
    let stops: Vec<&str> = [
        "d_npm_fail", "d_nonpm", "d_pip_fail", "d_venv_fail", "d_nopy", "d_notfound", "d_nomachine", "d_npmgit", "d_npmlock", "d_npmreg", "d_npmlink", "d_npmint", "d_npmv1bad", "d_npmoverbad", "d_npmalias", "d_npmpeer", "d_npmodd",
        "d_npmjson", "d_npmws", "d_npmdev", "d_pybad", "d_pymark", "d_pyurl", "d_pyext", "d_pyver", "d_pyname", "u_none", "u_npm", "u_two", "u_opt", "u_empty", "u_names", "u_badname", "m_badname", "m_bad", "m_nover", "m_notfound", "m_nobin",
        "m_fail",
    ]
    .into_iter()
    .filter(|c| !(starts(c, "== rc 1") && !half(&rf(c))))
    .collect();
    t.check(
        "kit install-deps by kit-rs: each way stops with its words, exit 1, nothing half made, no lock left",
        stops.is_empty()
            && starts("u_hook", "== rc 1")
            && starts("l_busy", "== rc 1")
            && has("d_pip_fail", "裝套件失敗（上面是 pip 說的原因")
            && has("d_pip_fail", "pydeps/pyskill/.kit-src/requirements.txt")
            && has("d_npmjson", "package-lock.json: 讀不懂")
            && has("d_npmgit", "optionalDependencies.tool = github:someone/tool")
            && has("u_badname", "kit: 名字只能用小寫英文、數字和 -：../../x")
            && has("m_badname", "kit: 名字只能用小寫英文、數字和 -：Bad.Name")
            && has("d_npmws", "package.json: workspaces.1 = ../../elsewhere/*")
            && has("d_npmdev", "package.json: devDependencies.y = file:../y")
            && has("d_npmlink", "node_modules/tool: link")
            && has("d_npmint", "沒有 integrity")
            && has("d_npmv1bad", "node_modules/a/node_modules/b: resolved http://registry")
            && has("d_pymark", "第 1: requests ;")
            && has("l_busy", "kit: 等另一個 kit 跑完…"),
        &[&stops.join(" "), &r("d_pip_fail"), &r("l_busy")],
    );
    let inst: Vec<&str> = ["d_npmv1", "d_npmover", "d_npmrc"].into_iter().filter(|c| !(starts(c, "== rc 0") && starts(c, "npm "))).collect();
    t.check("kit install-deps by kit-rs: registry versions, an alias, an override to a dependency, a v1 lock, your own registry: installed", inst.is_empty(), &[&inst.join(" ")]);
    let (fn_, fp) = (rf("s_npm"), rf("s_pip"));
    t.check(
        "kit install-deps by kit-rs: stopped (Ctrl-C) while npm or pip runs: exit 130, no half-made folder, the old venv back, no lock left",
        starts("s_npm", "== rc 130")
            && !(fn_.contains("packed.new") || fn_.contains("sync.lock") || fn_.contains("deps/packed"))
            && starts("s_pip", "== rc 130")
            && !(fp.contains("pyskill.old") || fp.contains("sync.lock"))
            && fp.contains("pydeps/pyskill/venv/bin/python"),
        &[&r("s_npm"), &r("s_pip")],
    );
    t.check(
        "kit install-deps by kit-rs: --hook takes no lock; one left by a killed kit is taken; KIT_LOCKED: the caller's",
        line("u_hook", "kit: 用法：kit install-deps <skill 名字> [npm|pip]") && starts("l_stale", "== rc 0") && starts("l_held", "== rc 0") && line("l_held", "home/.config/agentkit/sync.lock/"),
        &[&r("u_hook"), &r("l_stale"), &r("l_held")],
    );
    t.check(
        "kit install-deps mcp by kit-rs: npm and pip in mcp-deps, already there, nothing to install, then kit sync's part (the installed copy run)",
        line("m_npm", "kit：mcp mnpm 的套件裝好了（mcp-thing 1.2.3）")
            && has("m_npm", "mcp-deps/mnpm/node_modules/mcp-thing/cli.js")
            && line("m_pip", "kit：mcp mpip 的套件裝好了（mcp-py 0.4.1）")
            && has("m_npm_again", "已經裝好了（mcp-thing 1.2.3）")
            && line("m_none", "kit：mcp mnone 不用另外裝套件")
            && has("m_nobin", "裝好了，但找不到 mcp-thing 要跑的程式（package.json 的 bin）"),
        &[&r("m_npm"), &r("m_pip"), &r("m_nobin")],
    );
    let fl = rds(&fall);
    let oc: Vec<&str> = ["o_wait", "o_py", "o_yaml", "o_mcp"].into_iter().filter(|c| !(starts(c, "== rc 1") && !r(c).lines().any(|l| l.starts_with("npm ") || l.contains("venv-python")))).collect();
    let od: Vec<&str> = ["o_name", "o_cdpath", "o_dir"].into_iter().filter(|c| !starts(c, "== rc 0")).collect();
    t.check(
        "kit install-deps: what kit does not take said, nothing installed (KIT_LOCK_WAIT not a number, a requirements.txt not UTF-8, a yaml error in machine.yaml or the MCP's); a name of digits, CDPATH, a folder with a backslash: done",
        fl.is_empty() && has("o_wait", "KIT_LOCK_WAIT 要是秒數（只有數字）") && oc.is_empty() && od.is_empty(),
        &[&fl, &oc.join(" "), &od.join(" ")],
    );
    rm_rf(&p);
}
}
