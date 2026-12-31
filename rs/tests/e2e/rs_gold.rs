//! What the rs-* gold sections share (sec/rs_col.rs, rs_gen.rs, rs_sec.rs, rs_tool.rs): bash's side of a kit-rs comparison as
//! lib.sh's gold kept it (tests/gold/<section>/<OS>.txt, gold_pl's unpack, den, norm and tree, gold_commits), the state lists'
//! ls modes and cksum, programs run in lib.sh's environment with stdout and stderr apart. A section: #[path = "../rs_gold.rs"] mod g;
#![allow(dead_code)]
use crate::ctx::Ctx;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_os = "macos")]
type Mode = u16;
#[cfg(all(unix, not(target_os = "macos")))]
type Mode = u32;
#[cfg(unix)]
extern "C" {
    fn umask(m: Mode) -> Mode;
    fn kill(pid: i32, sig: i32) -> i32;
    fn getuid() -> u32;
}
/// umask 022 (lib.sh, a section with gold: the modes kept there the same wherever it is made or read)
pub fn umask022() {
    #[cfg(unix)]
    unsafe {
        umask(0o022);
    }
}
/// SIG to process group PID (kill -SIG -- -PID)
pub fn kill_group(pid: u32, sig: i32) {
    #[cfg(unix)]
    unsafe {
        kill(-(pid as i32), sig);
    }
    #[cfg(not(unix))]
    let _ = (pid, sig);
}
pub fn is_root() -> bool {
    #[cfg(unix)]
    return unsafe { getuid() } == 0;
    #[cfg(not(unix))]
    false
}

/// what of the runner's environment a program gets (Ctx's KEEP_ENV, unix's part)
const KEEP: &[&str] = &["PATH", "LANG", "LC_ALL", "LC_CTYPE", "TZ", "TMPDIR", "USER", "LOGNAME", "SHELL", "TERM"];
/// PROG in lib.sh's environment (the runner's KEEP part; HOME the section's; Ctx's bin and fakes (its fake hc) first on PATH;
/// lib.sh's settings), in the section's folder
pub fn cmd(t: &Ctx, prog: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(prog);
    c.env_clear();
    for k in KEEP {
        if let Some(v) = std::env::var_os(k) {
            c.env(k, v);
        }
    }
    let path = std::env::join_paths([t.bin(), t.fakes()].into_iter().chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))).unwrap_or_default();
    c.env("PATH", path).env("HOME", t.home()).current_dir(t.dir());
    // (#653) KIT_DUE_TIMER as Ctx's: rs-write's act --wait time: (a time already come) left a detached kit office due behind,
    // which now and then answered the --default question dq1 before the step's state was read (step 292 on, under load)
    for (k, v) in [("KIT_TAB_PARENTS", "0"), ("KIT_TRANSCRIPT_CHECK", "0"), ("KIT_PUSH_AUTO", "0"), ("KIT_RECHECK_SEC", "0"), ("KIT_DUE_TIMER", "0"), ("KIT_PATROL_KEEP", "0")] {
        c.env(k, v);
    }
    c.env("KIT_PROC_TOP", std::process::id().to_string());
    c
}
/// DIRS then PATH as cmd gives it
pub fn path_with(t: &Ctx, dirs: &[&Path]) -> std::ffi::OsString {
    let p = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect::<Vec<_>>();
    std::env::join_paths(dirs.iter().map(|d| d.to_path_buf()).chain([t.bin(), t.fakes()]).chain(p)).unwrap_or_default()
}

/// a program's run: its exit code (a signal: 128 + it, as sh's $?), stdout, stderr
pub struct Run {
    pub rc: i32,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}
pub fn rc_of(s: std::process::ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(n) = s.signal() {
            return 128 + n;
        }
    }
    s.code().unwrap_or(-1)
}
/// C run, its stdin nothing, its stdout and stderr each into a file in DIR (as sh's > o 2> e: waited for it, not for
/// what it left running with them)
pub fn run_in(mut c: Command, dir: &Path) -> Run {
    let (o, e) = (dir.join(".run-o"), dir.join(".run-e"));
    let _ = std::fs::create_dir_all(dir);
    let rc = match (std::fs::File::create(&o), std::fs::File::create(&e)) {
        (Ok(fo), Ok(fe)) => match c.stdin(Stdio::null()).stdout(fo).stderr(fe).status() {
            Ok(s) => rc_of(s),
            Err(x) => {
                let _ = std::fs::write(&e, format!("(not started: {x})\n"));
                127
            }
        },
        _ => -1,
    };
    let r = Run { rc, out: std::fs::read(&o).unwrap_or_default(), err: std::fs::read(&e).unwrap_or_default() };
    let _ = std::fs::remove_file(&o);
    let _ = std::fs::remove_file(&e);
    r
}
/// C run, its output thrown away (a setup step); its exit code
pub fn quiet(mut c: Command) -> i32 {
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(rc_of).unwrap_or(-1)
}
/// C's stdout ($(…): the new lines at its end taken off), stderr thrown away
pub fn capture(mut c: Command) -> String {
    let o = c.stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default();
    let mut s = String::from_utf8_lossy(&o).into_owned();
    while s.ends_with('\n') {
        s.pop();
    }
    s
}

/// git -C DIR ARGS in the section's environment plus ENV (a setup step: its output thrown away); its exit code
pub fn git(t: &Ctx, env: &[(&str, &str)], dir: &Path, args: &[&str]) -> i32 {
    let mut c = cmd(t, "git");
    c.envs(env.iter().copied()).arg("-C").arg(dir).args(args);
    quiet(c)
}
pub fn git_out(t: &Ctx, env: &[(&str, &str)], dir: &Path, args: &[&str]) -> String {
    let mut c = cmd(t, "git");
    c.envs(env.iter().copied()).arg("-C").arg(dir).args(args);
    capture(c)
}

// ---------- files ----------
pub fn w(p: impl AsRef<Path>, b: impl AsRef<[u8]>) {
    let p = p.as_ref();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(p, b).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
}
pub fn add(p: impl AsRef<Path>, b: impl AsRef<[u8]>) {
    use std::io::Write;
    let p = p.as_ref();
    let mut f = std::fs::OpenOptions::new().append(true).create(true).open(p).unwrap_or_else(|e| panic!("append {}: {e}", p.display()));
    f.write_all(b.as_ref()).unwrap();
}
pub fn rd(p: impl AsRef<Path>) -> Vec<u8> {
    std::fs::read(p).unwrap_or_default()
}
pub fn rds(p: impl AsRef<Path>) -> String {
    String::from_utf8_lossy(&rd(p)).into_owned()
}
pub fn mkdir(p: impl AsRef<Path>) {
    let _ = std::fs::create_dir_all(p);
}
#[cfg(unix)]
pub fn chmod(p: impl AsRef<Path>, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(unix)]
pub fn ln_s(to: impl AsRef<Path>, at: impl AsRef<Path>) {
    let _ = std::os::unix::fs::symlink(to, at);
}
/// chmod -R u+w DIR, then rm -rf it
// (the rs-* sections that use these stop first on Windows, but must build there)
#[cfg(not(unix))]
pub fn chmod(_: impl AsRef<Path>, _: u32) {}
#[cfg(not(unix))]
pub fn ln_s(_: impl AsRef<Path>, _: impl AsRef<Path>) {}
#[cfg(not(unix))]
pub fn ls_mode(_: &Path) -> String {
    String::new()
}
pub fn rm_rf(d: &Path) {
    #[cfg(unix)]
    fn uw(p: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let Ok(m) = std::fs::symlink_metadata(p) else { return };
        if m.file_type().is_symlink() {
            return;
        }
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m.permissions().mode() | 0o200));
        if m.is_dir() {
            for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
                uw(&e.path());
            }
        }
    }
    #[cfg(unix)]
    uw(d);
    let _ = std::fs::remove_dir_all(d);
    let _ = std::fs::remove_file(d);
}
/// cp -R FROM TO (TO not there: FROM's contents as TO); links kept as links, modes kept
pub fn cp_r(from: &Path, to: &Path) {
    let m = match std::fs::symlink_metadata(from) {
        Ok(m) => m,
        Err(_) => return,
    };
    if m.file_type().is_symlink() {
        #[cfg(unix)]
        if let Ok(l) = std::fs::read_link(from) {
            ln_s(l, to);
        }
    } else if m.is_dir() {
        mkdir(to);
        let _ = std::fs::set_permissions(to, m.permissions());
        for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
            cp_r(&e.path(), &to.join(e.file_name()));
        }
    } else {
        let _ = std::fs::copy(from, to);
    }
}

// ---------- what the state lists say of a file ----------
/// ls -ld's first 10 characters (the link itself, not what it points to)
#[cfg(unix)]
pub fn ls_mode(p: &Path) -> String {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    let Ok(m) = std::fs::symlink_metadata(p) else { return String::new() };
    let ft = m.file_type();
    let k = if ft.is_symlink() {
        'l'
    } else if ft.is_dir() {
        'd'
    } else if ft.is_fifo() {
        'p'
    } else if ft.is_socket() {
        's'
    } else if ft.is_char_device() {
        'c'
    } else if ft.is_block_device() {
        'b'
    } else {
        '-'
    };
    let b = m.permissions().mode();
    let mut s = String::from(k);
    for (i, sp, on, off) in [(6, 0o4000, 's', 'S'), (3, 0o2000, 's', 'S'), (0, 0o1000, 't', 'T')] {
        s.push(if b >> (i + 2) & 1 == 1 { 'r' } else { '-' });
        s.push(if b >> (i + 1) & 1 == 1 { 'w' } else { '-' });
        let x = b >> i & 1 == 1;
        s.push(match (b & sp != 0, x) {
            (true, true) => on,
            (true, false) => off,
            (false, true) => 'x',
            (false, false) => '-',
        });
    }
    s
}
/// cksum's line for B (CRC and size)
pub fn cksum(b: &[u8]) -> String {
    let (c, n) = kit_rs::list::cksum(b);
    format!("{c} {n}")
}
/// what kit keeps in conf/ctx/checks/ID when question ID is asked with CHECK to run in DIR: a question a test writes by hand
pub fn check_kept(id: &str, check: &str, dir: &str) -> String {
    sha256_hex(format!("{id}\0{check}\0{dir}\0").as_bytes())
}
/// sha256 of B in hex
pub fn sha256_hex(b: &[u8]) -> String {
    kit_rs::sha::sha256(b).iter().map(|x| format!("{x:02x}")).collect()
}
/// every name under DIR as find . -print | LC_ALL=C sort prints it ("." first; links not followed)
pub fn find_sorted(dir: &Path) -> Vec<String> {
    fn walk(d: &Path, rel: &str, v: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let r = format!("{rel}/{}", e.file_name().to_string_lossy());
            v.push(r.clone());
            if e.file_type().map(|f| f.is_dir()).unwrap_or(false) {
                walk(&e.path(), &r, v);
            }
        }
    }
    let mut v = vec![".".to_string()];
    walk(dir, ".", &mut v);
    v.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    v
}
/// the names in DIR as ls (ALL: ls -A) lists them, a line each; DIR not there: nothing
pub fn ls(dir: &Path, all: bool) -> String {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| all || !n.starts_with('.')).collect();
    v.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    v.iter().map(|n| format!("{n}\n")).collect()
}
/// every non-overlapping A in B as TO
pub fn rep(b: &[u8], a: &[u8], to: &[u8]) -> Vec<u8> {
    if a.is_empty() {
        return b.to_vec();
    }
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(a) {
            o.extend_from_slice(to);
            i += a.len();
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    o
}
pub fn reps(s: &str, a: &str, to: &str) -> String {
    if a.is_empty() {
        s.to_string()
    } else {
        s.replace(a, to)
    }
}

// ---------- lib.sh's gold ----------
/// bash's side of each case (lib.sh's gold, read mode): tests/gold/<section>/<OS>.txt unpacked, each one given back as the
/// N-th call of its tag gets it, with this run's values for its @NAME@ (GSUB: KIT, T, TB, H, U, VER and the section's)
pub struct Gold {
    files: BTreeMap<String, Vec<u8>>,
    n: BTreeMap<String, u32>,
    pub subs: Vec<(String, String)>,
    /// KIT_GOLD=update: the file, what this run got for each next() (got), the last one's name
    file: PathBuf,
    new: BTreeMap<String, Vec<u8>>,
    last: String,
}
/// uname -s's name for this OS (the gold's file)
fn os_name() -> &'static str {
    if cfg!(target_os = "linux") {
        "Linux"
    } else if cfg!(target_os = "macos") {
        "Darwin"
    } else {
        "Windows"
    }
}
impl Gold {
    /// SECTION's gold for this OS (None: none kept for it); GSUB's first values for T's folder
    pub fn load(t: &Ctx, section: &str) -> Option<Gold> {
        let f = t.repo().join("tests/gold").join(section).join(format!("{}.txt", os_name()));
        let b = std::fs::read(&f).ok()?;
        let h = {
            let mut c = Command::new("hostname");
            c.arg("-s");
            let h = capture(c);
            if h.is_empty() {
                let mut c = Command::new("uname");
                c.arg("-n");
                capture(c)
            } else {
                h
            }
        };
        let u = {
            let mut c = Command::new("id");
            c.arg("-un");
            capture(c)
        };
        let d = t.dir();
        let tb = d.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let ver = String::from_utf8_lossy(&rd(t.repo().join("VERSION"))).trim_end_matches('\n').to_string();
        let subs = vec![
            ("KIT".into(), t.repo().to_string_lossy().into_owned()),
            ("T".into(), d.to_string_lossy().into_owned()),
            ("TB".into(), tb),
            ("H".into(), h),
            ("U".into(), u),
            ("VER".into(), ver),
        ];
        Some(Gold { files: unpack(&b), n: BTreeMap::new(), subs, file: f, new: BTreeMap::new(), last: String::new() })
    }
    /// gold [@TAG] …: the next one of TAG, its @NAME@ given back this run's values
    pub fn next(&mut self, tag: &str) -> Vec<u8> {
        let n = self.n.entry(tag.to_string()).or_insert(0);
        *n += 1;
        let f = format!("{tag}.{n}");
        self.last = f.clone();
        match self.files.get(&f) {
            Some(b) => self.den(b),
            None => format!("(no gold {f}: KIT_GOLD=update makes it)\n").into_bytes(),
        }
    }
    /// KIT_GOLD=update: GOT, what this run gave for the last next(), kept as the gold (nm's), written when the Gold goes: a
    /// tag got this run has only what it got (one past the cases run now: gone)
    pub fn got(&mut self, got: &[u8]) {
        if std::env::var("KIT_GOLD").as_deref() == Ok("update") {
            let v = self.nm(got);
            self.new.insert(self.last.clone(), v);
        }
    }
    /// gold_pl den: each @NAME@ its value (GSUB's order; empty values left out)
    pub fn den(&self, b: &[u8]) -> Vec<u8> {
        let mut x = b.to_vec();
        for (n, v) in &self.subs {
            if !v.is_empty() {
                x = rep(&x, format!("@{n}@").as_bytes(), v.as_bytes());
            }
        }
        x
    }
    /// gold_pl norm: each value as @NAME@ (H: not after a letter, digit, . / or -, nor before a letter, digit, . or -; U,
    /// VER, PID: the same but / before it; the others anywhere)
    pub fn nm(&self, b: &[u8]) -> Vec<u8> {
        let mut x = b.to_vec();
        for (n, v) in &self.subs {
            if v.is_empty() {
                continue;
            }
            let to = format!("@{n}@");
            x = match n.as_str() {
                "H" => bounded(&x, v.as_bytes(), to.as_bytes(), true),
                "U" | "VER" | "PID" => bounded(&x, v.as_bytes(), to.as_bytes(), false),
                _ => rep(&x, v.as_bytes(), to.as_bytes()),
            };
        }
        x
    }
    /// gold_pl tree DIR: DIR's files and folders, a line each in name order (d NAME; f NAME sha256 of its normalized
    /// bytes; x NAME: neither, or not readable), links followed as diff -r would
    pub fn tree(&self, dir: &Path) -> String {
        fn walk(d: &Path, rel: &str, v: &mut Vec<String>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let r = if rel.is_empty() { e.file_name().to_string_lossy().into_owned() } else { format!("{rel}/{}", e.file_name().to_string_lossy()) };
                v.push(r.clone());
                if e.file_type().map(|f| f.is_dir()).unwrap_or(false) {
                    walk(&e.path(), &r, v);
                }
            }
        }
        let mut v = Vec::new();
        walk(dir, "", &mut v);
        v.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        let mut o = String::new();
        for f in v {
            let p = dir.join(&f);
            if p.is_dir() {
                o += &format!("d {f}\n");
            } else if let (true, Ok(b)) = (p.is_file(), std::fs::read(&p)) {
                o += &format!("f {f} {}\n", sha256_hex(&self.nm(&b)));
            } else {
                o += &format!("x {f}\n");
            }
        }
        o
    }
}
/// V in B as TO where the byte before is none of [A-Za-z0-9.-] (and /, SLASH) and the byte after none of [A-Za-z0-9.-]
fn bounded(b: &[u8], v: &[u8], to: &[u8], slash: bool) -> Vec<u8> {
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'.' || c == b'-';
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(v) && (i == 0 || !(word(b[i - 1]) || (slash && b[i - 1] == b'/'))) && b.get(i + v.len()).is_none_or(|&c| !word(c)) {
            o.extend_from_slice(to);
            i += v.len();
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    o
}
/// gold_pl unpack: "@@gold NAME BYTES\n" then BYTES of text (\xHH: that byte) and "\n", each
fn unpack(b: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut m = BTreeMap::new();
    let mut i = 0;
    while b[i..].starts_with(b"@@gold ") {
        let Some(nl) = b[i..].iter().position(|&c| c == b'\n') else { break };
        let head = String::from_utf8_lossy(&b[i + 7..i + nl]).into_owned();
        let Some((name, len)) = head.rsplit_once(' ') else { break };
        let Ok(len) = len.parse::<usize>() else { break };
        let s = i + nl + 1;
        let c = &b[s..(s + len).min(b.len())];
        let mut o = Vec::with_capacity(c.len());
        let mut j = 0;
        while j < c.len() {
            if c[j] == b'\\' && j + 3 < c.len() + 0 && c[j + 1] == b'x' {
                if let Ok(x) = u8::from_str_radix(&String::from_utf8_lossy(&c[j + 2..j + 4]), 16) {
                    o.push(x);
                    j += 4;
                    continue;
                }
            }
            o.push(c[j]);
            j += 1;
        }
        m.insert(name.to_string(), o);
        i = s + len + 1;
        if i >= b.len() {
            break;
        }
    }
    m
}
/// gold_commits REPO…: their commits (each one's HEAD and refs, first parents), in that order, as GSUB's C1… then CS1…
/// (the first 12 of each)
pub fn gold_commits(t: &Ctx, env: &[(&str, &str)], repos: &[PathBuf]) -> Vec<(String, String)> {
    let mut seen = Vec::<String>::new();
    for x in repos {
        if !(x.join(".git").exists() || x.join("HEAD").is_file()) {
            continue;
        }
        let refs = git_out(t, env, x, &["for-each-ref", "--format=%(refname)"]);
        let mut a = vec!["rev-list", "--first-parent", "HEAD"];
        a.extend(refs.lines());
        for c in git_out(t, env, x, &a).lines() {
            if !seen.iter().any(|s| s == c) {
                seen.push(c.to_string());
            }
        }
    }
    let mut v: Vec<(String, String)> = seen.iter().enumerate().map(|(i, c)| (format!("C{}", i + 1), c.clone())).collect();
    v.extend(seen.iter().enumerate().map(|(i, c)| (format!("CS{}", i + 1), c.chars().take(12).collect())));
    v
}
/// the first lines where A and B differ (for a case that failed): diff's view, 30 lines
pub fn diff(t: &Ctx, a: &[u8], b: &[u8]) -> String {
    let d = t.dir().join(".diff");
    mkdir(&d);
    w(d.join("a"), a);
    w(d.join("b"), b);
    let mut c = Command::new("diff");
    c.arg(d.join("a")).arg(d.join("b"));
    let o = c.output().map(|o| o.stdout).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&d);
    String::from_utf8_lossy(&o).lines().take(30).map(|l| format!("    {l}\n")).collect()
}
/// the folder T's paths are in, as text
pub fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

impl Drop for Gold {
    fn drop(&mut self) {
        if self.new.is_empty() {
            return;
        }
        let tag = |k: &str| k.rsplit_once('.').map(|x| x.0.to_string()).unwrap_or_default();
        let tags: std::collections::BTreeSet<String> = self.new.keys().map(|k| tag(k)).collect();
        let b = std::fs::read(&self.file).unwrap_or_default();
        let mut o: Vec<u8> = Vec::new();
        let pack = |o: &mut Vec<u8>, k: &str, v: &[u8]| {
            let mut e = Vec::new();
            // (bytes that are not UTF-8 escaped too: the file stays text for awk and the hooks)
            for ch in v.utf8_chunks() {
                for &c in ch.valid().as_bytes() {
                    if c == b'\\' || c == b'\r' || c == 0x7f || (c < 0x20 && c != b'\t' && c != b'\n') {
                        e.extend(format!("\\x{c:02X}").into_bytes());
                    } else {
                        e.push(c);
                    }
                }
                for &c in ch.invalid() {
                    e.extend(format!("\\x{c:02X}").into_bytes());
                }
            }
            o.extend(format!("@@gold {k} {}\n", e.len()).into_bytes());
            o.extend(e);
            o.push(b'\n');
        };
        // the file's own order; the tags got this run: their entries where the first one was, in the order got
        let mut i = 0;
        let mut done = std::collections::BTreeSet::new();
        while b[i..].starts_with(b"@@gold ") {
            let Some(nl) = b[i..].iter().position(|&c| c == b'\n') else { break };
            let head = String::from_utf8_lossy(&b[i + 7..i + nl]).into_owned();
            let Some((name, len)) = head.rsplit_once(' ') else { break };
            let Ok(len) = len.parse::<usize>() else { break };
            let end = (i + nl + 1 + len + 1).min(b.len());
            let tg = tag(name);
            if tags.contains(&tg) {
                if done.insert(tg.clone()) {
                    let mut ks: Vec<&String> = self.new.keys().filter(|k| tag(k) == tg).collect();
                    ks.sort_by_key(|k| k.rsplit_once('.').and_then(|x| x.1.parse::<u32>().ok()).unwrap_or(0));
                    for k in ks {
                        pack(&mut o, k, &self.new[k]);
                    }
                }
            } else {
                o.extend_from_slice(&b[i..end]);
            }
            i = end;
        }
        for tg in tags.iter().filter(|t| !done.contains(*t)) {
            for (k, v) in self.new.iter().filter(|(k, _)| tag(k) == *tg) {
                pack(&mut o, k, v);
            }
        }
        let _ = std::fs::write(&self.file, o);
    }
}
