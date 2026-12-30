//! kit push [--to SOURCE] [--dry-run] [--json] (unix/kit's cmd_push and push_direct, #291): what it sends and says, the
//! same git and curl calls with the same arguments, its progress file (kit push --status), in bash's order. A
//! file name that is not UTF-8 or has a control character is refused, said, before anything is written (odd_said).
//! The Gitea token: read where bash reads it (KIT_GITEA_TOKEN, else <conf>/gitea-token), only into a 600 file in a 700
//! folder curl reads it from (-H @file), never printed; sent only where bash sends it (KIT_GITEA_API, or origin's host
//! when the source's own kit.yaml lists it in allowed_hosts).
use crate::card::B;
use crate::check::{is_url, real_dir, url_host, Ck};
use crate::os::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use crate::push::{collect_only_yaml, item_file};
use crate::sh::json_s;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn pb(p: &Path) -> B {
    p.as_os_str().as_encoded_bytes().to_vec()
}
/// $(…): its new lines at the end taken off
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
/// the lines of $(…) (none when it is empty)
fn lines(v: &[u8]) -> Vec<B> {
    if v.is_empty() {
        return Vec::new();
    }
    v.split(|&c| c == b'\n').map(|l| l.to_vec()).collect()
}
/// basename X (Windows: kit.ps1's Split-Path -Leaf, / or \\)
fn basename(p: &[u8]) -> B {
    let sep = |c: &u8| *c == b'/' || (cfg!(windows) && *c == b'\\');
    let t = &p[..p.iter().rposition(|c| !sep(c)).map_or(0, |i| i + 1)];
    if t.is_empty() {
        return if p.is_empty() { B::new() } else { b"/".to_vec() };
    }
    t.rsplit(sep).next().unwrap_or(t).to_vec()
}
/// awk 'NF': a line with more than blanks
fn nf(l: &[u8]) -> bool {
    l.iter().any(|&c| c != b' ' && c != b'\t')
}
fn env(n: &str) -> B {
    std::env::var_os(n).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
/// printf '%s' LINES | paste -sd' ' -
fn spaced(v: &[B]) -> B {
    v.join(&b' ')
}
fn json_or_null(v: &[u8]) -> B {
    if v.is_empty() {
        b"null".to_vec()
    } else {
        json_s(v)
    }
}
/// json_arr: the lines that are not empty, as a JSON array
fn json_arr(v: &[B]) -> B {
    let a: Vec<B> = v.iter().filter(|x| !x.is_empty()).map(|x| json_s(x)).collect();
    cat(&[b"[", &a.join(&b", "[..]), b"]"])
}
/// json_str: \ " TAB escaped (not new lines: body's own are, before)
fn json_str(v: &[u8]) -> B {
    let mut o = vec![b'"'];
    for &c in v {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\t' => o.extend_from_slice(b"\\t"),
            _ => o.push(c),
        }
    }
    o.push(b'"');
    o
}
/// url_path: owner/repo of a git URL or folder (its last two parts, no .git)
pub(crate) fn url_path(u: &[u8]) -> B {
    let mut s = u.to_vec();
    if cfg!(windows) {
        // (kit.ps1's Url-Path: a folder's \\ as /, and none in user@host:)
        let n = s.iter().take_while(|c| c.is_ascii_lowercase() || **c == b'+').count();
        if !(n > 0 && s[n..].starts_with(b"://")) && !s.iter().take_while(|&&c| c != b':' && c != b'/' && c != b'\\').any(|&c| c == b'@') {
            s = s.iter().map(|&c| if c == b'\\' { b'/' } else { c }).collect();
        }
    }
    // s#^[a-z+]+://[^/]*/##
    let n = s.iter().take_while(|c| c.is_ascii_lowercase() || **c == b'+').count();
    if n > 0 && s[n..].starts_with(b"://") {
        if let Some(j) = s[n + 3..].iter().position(|&c| c == b'/') {
            s = s[n + 3 + j + 1..].to_vec();
        }
    }
    // s#^[^/]*@[^:/]*:## (the last @ before a / that has a : after it, with no / or : between)
    let lim = s.iter().position(|&c| c == b'/').unwrap_or(s.len());
    if let Some(at) = s[..lim].iter().rposition(|&c| c == b'@') {
        if let Some(k) = s[at + 1..].iter().position(|&c| c == b':' || c == b'/') {
            if s[at + 1 + k] == b':' {
                s = s[at + 1 + k + 1..].to_vec();
            }
        }
    }
    while s.last() == Some(&b'/') {
        s.pop();
    }
    if s.ends_with(b".git") {
        s.truncate(s.len() - 4);
    }
    let f: Vec<&[u8]> = if s.is_empty() { Vec::new() } else { s.split(|&c| c == b'/').collect() };
    match f.len() {
        0 => B::new(),
        1 => f[0].to_vec(),
        n => cat(&[f[n - 2], b"/", f[n - 1]]),
    }
}
/// git_err: git's last 3 lines, user:password@ taken out, indented (Windows: kit.ps1's Git-Err, each a Warn, empty lines out)
fn git_err(e: &[u8]) -> B {
    if e.is_empty() {
        return B::new();
    }
    if cfg!(windows) {
        let ls: Vec<&[u8]> = e.split(|&c| c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).filter(|l| !l.is_empty()).collect();
        let mut o = B::new();
        for l in &ls[ls.len().saturating_sub(3)..] {
            // -replace '(://)[^/ ]*@', '$1' (greedy: to the last @ before a / or blank)
            let mut x = B::new();
            let mut i = 0;
            while i < l.len() {
                if l[i..].starts_with(b"://") {
                    let j = i + 3;
                    let k = j + l[j..].iter().take_while(|&&c| c != b'/' && c != b' ').count();
                    if let Some(a) = l[j..k].iter().rposition(|&c| c == b'@') {
                        x.extend_from_slice(b"://");
                        i = j + a + 1;
                        continue;
                    }
                }
                x.push(l[i]);
                i += 1;
            }
            o.extend_from_slice(&cat(&[b"kit:     ", &x, b"\n"]));
        }
        return o;
    }
    let mut o = B::new();
    for l in e.strip_suffix(b"\n").unwrap_or(e).split(|&c| c == b'\n') {
        // s#(://)[^/@ ]*@#\1#g
        let mut i = 0;
        while i < l.len() {
            if l[i..].starts_with(b"://") {
                let j = i + 3;
                let k = j + l[j..].iter().take_while(|&&c| c != b'/' && c != b'@' && c != b' ').count();
                if k < l.len() && l[k] == b'@' {
                    o.extend_from_slice(b"://");
                    i = k + 1;
                    continue;
                }
            }
            o.push(l[i]);
            i += 1;
        }
        o.push(b'\n');
    }
    let ls: Vec<&[u8]> = o.strip_suffix(b"\n").unwrap_or(&o).split(|&c| c == b'\n').collect();
    ls[ls.len().saturating_sub(3)..].iter().map(|l| cat(&[b"    ", l, b"\n"])).collect::<Vec<_>>().concat()
}
/// push_items: each changed item's (kind:name, the file that says it is there), in order, a name once
fn item_of(f: &[u8]) -> Option<(B, B)> {
    let two = |pre: &[u8], k: &[u8], tail: &[u8]| -> Option<(B, B)> {
        let r = f.strip_prefix(pre)?;
        let n = &r[..r.iter().position(|&c| c == b'/')?];
        Some((cat(&[k, b":", n]), cat(&[pre, n, tail])))
    };
    let one = |pre: &[u8], suf: &[u8], k: &[u8]| -> Option<(B, B)> {
        let n = f.strip_prefix(pre)?.strip_suffix(suf)?;
        Some((cat(&[k, b":", n]), f.to_vec()))
    };
    one(b"rules/", b".md", b"rule")
        .or_else(|| two(b"skills/", b"skill", b"/SKILL.md"))
        .or_else(|| one(b"mcp/", b".yaml", b"mcp"))
        .or_else(|| one(b"agents/", b".md", b"agent"))
        .or_else(|| two(b"plugins/", b"plugin", b"/.claude-plugin/plugin.json"))
        .or_else(|| (f == b"third_party.lock" || f == b"descriptions-zh.txt").then(|| (f.to_vec(), f.to_vec())))
}
/// grep -x kit.yaml (a pattern: its . any one character)
fn kit_yaml_re(l: &[u8]) -> bool {
    l.len() >= 8 && l.starts_with(b"kit") && l.ends_with(b"yaml") && std::str::from_utf8(&l[3..l.len() - 4]).is_ok_and(|m| m.chars().count() == 1)
}

static INT: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
extern "C" fn on_sig(_: i32) {
    INT.store(true, Ordering::SeqCst);
}
#[cfg(unix)]
extern "C" {
    fn signal(sig: i32, h: usize) -> usize;
}
/// (Windows: kit.ps1 has no trap; Ctrl+C ends kit-rs.exe as it ended PowerShell)
#[cfg(windows)]
fn traps() {}
/// trap 'exit 130' INT TERM HUP: after the program kit waits for (bash runs its trap then too); one ignored when kit started
/// stays ignored, as in bash
#[cfg(unix)]
fn traps() {
    for s in [2, 15, 1] {
        unsafe {
            if signal(s, on_sig as *const () as usize) == 1 {
                signal(s, 1);
            }
        }
    }
}

enum Err {
    Null,
    Show,
    Keep,
}

struct Push {
    json: bool,
    quiet: bool,
    /// $KIT_CONF as bash spells it
    conf: B,
    /// what is said on stderr before kit-rs knows it does this push (held: none of it said if it does not take this push)
    held: Option<B>,
    ps_file: Option<PathBuf>,
    ps_name: B,
    ps_t0: u64,
    ps_step: B,
    ps_text: B,
    ps_of: u8,
    ps_sent: bool,
    ps_beat: std::time::Instant,
    pid: B,
    pj_dir: B,
    pj_mode: B,
    pj_dry: bool,
    pj_files: Vec<B>,
    pj_skipped: Vec<B>,
    pj_commit: B,
    pj_branch: B,
    pj_into: B,
    pj_remotes: Vec<B>,
    pj_pr: B,
    pj_compare: B,
    push_dir: B,
    tmp: Option<PathBuf>,
    lock: Option<PathBuf>,
    die_msg: Option<B>,
}

fn now_s() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Push {
    // ---------- what it says ----------
    /// fd 1: stdout, or stderr with --json (json_mode)
    fn out(&self, b: &[u8]) {
        if self.json {
            let _ = std::io::stderr().lock().write_all(b);
        } else {
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(b).and_then(|_| o.flush());
        }
    }
    fn say(&self, m: &[u8]) {
        if !self.quiet {
            self.out(&cat(&[m, b"\n"]));
        }
    }
    fn err(&mut self, b: &[u8]) {
        match &mut self.held {
            Some(h) => h.extend_from_slice(b),
            None => {
                let _ = std::io::stderr().lock().write_all(b);
            }
        }
    }
    fn warn(&mut self, m: &[u8]) {
        self.err(&cat(&[b"kit: ", m, b"\n"]));
    }
    fn unhold(&mut self) {
        if let Some(h) = self.held.take() {
            self.err(&h);
        }
    }
    /// fd 3 (--json): stdout
    fn out3(&self, b: &[u8]) {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(b).and_then(|_| o.flush());
    }
    fn die(&mut self, code: &str, m: &[u8]) -> ! {
        self.unhold();
        self.err(&cat(&[b"kit: ", m, b"\n"]));
        self.die_msg = Some(m.to_vec());
        if self.json {
            self.out3(&cat(&[b"{\"error\": {\"code\": ", &json_s(code.as_bytes()), b", \"message\": ", &json_s(m), b"}}\n"]));
        }
        self.end(1)
    }
    /// kit check over the source: any problem stops, nothing sent
    fn checked(&mut self) {
        let mut ck = Ck::from_env();
        let r = ck.check_dirs(&[self.push_dir.clone()]);
        let e = std::mem::take(&mut ck.err);
        self.err(&e);
        if ck.probs > 0 || r.is_err() {
            self.die("check_failed", "kit check 有問題，什麼都沒送（改好再 kit push）".as_bytes());
        }
    }
    /// on_exit: the progress says it ended, the temp folder (the token in it) and the lock go
    fn end(&mut self, rc: i32) -> ! {
        if self.ps_file.is_some() {
            self.st_done(rc);
        }
        if let Some(t) = self.tmp.take() {
            let _ = crate::nf::remove_dir_all(t);
        }
        if let Some(l) = self.lock.take() {
            crate::agents::lock_free(&l);
        }
        std::process::exit(rc)
    }
    /// a name kit does not take, found after the progress file was written: the lock let go, said
    fn give_back(&mut self, n: &[u8]) -> i32 {
        if let Some(l) = self.lock.take() {
            crate::agents::lock_free(&l);
        }
        crate::task_w::stop(self.json, "bad_name", &odd_said(n))
    }
    fn intr(&mut self) {
        if INT.load(Ordering::SeqCst) {
            self.end(130)
        }
    }
    fn push_json(&self, sent: bool) {
        if !self.json {
            return;
        }
        let l = cat(&[
            b"{\"source\": ", &json_s(&basename(&self.pj_dir)), b", \"dir\": ", &json_s(&self.pj_dir), b", \"push\": ", &json_s(&self.pj_mode),
            b", \"dry_run\": ", if self.pj_dry { b"true" } else { b"false" }, b", \"files\": ", &json_arr(&self.pj_files), b", \"skipped\": ", &json_arr(&self.pj_skipped),
            b", \"commit\": ", &json_or_null(&self.pj_commit), b", \"branch\": ", &json_or_null(&self.pj_branch), b", \"into\": ", &json_or_null(&self.pj_into),
            b", \"remotes\": ", &json_arr(&self.pj_remotes), b", \"sent\": ", if sent { b"true" } else { b"false" }, b", \"pr_url\": ", &json_or_null(&self.pj_pr),
            b", \"compare_url\": ", &json_or_null(&self.pj_compare), b"}\n",
        ]);
        self.out3(&l);
    }

    // ---------- its progress (push_st) ----------
    fn st(&mut self, step: &[u8], text: &[u8]) {
        if self.ps_file.is_none() {
            return;
        }
        self.ps_step = step.to_vec();
        self.ps_text = text.to_vec();
        self.st_write(false, b"null");
    }
    fn st_done(&mut self, rc: i32) {
        let res = if rc != 0 {
            self.ps_text = "沒送出".as_bytes().to_vec();
            cat(&[b"{\"sent\": false, \"pr_url\": null, \"error\": ", &json_s(self.die_msg.as_deref().unwrap_or("被中斷了".as_bytes())), b"}"])
        } else {
            if self.ps_sent {
                self.ps_step = self.ps_of.to_string().into_bytes();
                self.ps_text = "送出了".as_bytes().to_vec();
            } else if self.pj_files.is_empty() {
                self.ps_text = "沒有要送的".as_bytes().to_vec();
            } else {
                self.ps_text = "試跑完（沒有送）".as_bytes().to_vec();
            }
            cat(&[b"{\"sent\": ", if self.ps_sent { b"true" } else { b"false" }, b", \"pr_url\": ", &json_or_null(&self.pj_pr), b", \"error\": null}"])
        };
        self.st_write(true, &res);
        self.ps_file = None;
    }
    fn st_write(&mut self, done: bool, res: &[u8]) {
        let Some(f) = self.ps_file.clone() else { return };
        self.ps_beat = std::time::Instant::now();
        let l = cat(&[
            b"{\"source\": ", &json_s(&self.ps_name), b", \"dry_run\": ", if self.pj_dry { b"true" } else { b"false" }, b", \"step\": ", &self.ps_step,
            b", \"of\": ", self.ps_of.to_string().as_bytes(), b", \"text\": ", &json_s(&self.ps_text), format!(", \"started\": {}000, \"beat\": {}000, \"pid\": ", self.ps_t0, now_s()).as_bytes(),
            &self.pid, b", \"done\": ", if done { b"true" } else { b"false" }, b", \"result\": ", res, b"}\n",
        ]);
        let t = bp(&cat(&[&pb(&f), b".", &self.pid]));
        if f.parent().is_some_and(|d| crate::nf::create_dir_all(d).is_ok()) && crate::nf::write(&t, &l).is_ok() {
            let _ = crate::nf::rename(&t, &f);
        }
    }
    /// push_beat: a long wait still says it is alive
    fn beat(&mut self) {
        if self.ps_file.is_some() && self.ps_beat.elapsed().as_secs() >= 5 {
            let (s, t) = (self.ps_step.clone(), self.ps_text.clone());
            self.st(&s, &t);
        }
    }
    /// take_lock: one kit at a time (kit sync takes the same lock)
    fn take_lock(&mut self, max: i64) {
        if !env("KIT_LOCKED").is_empty() {
            return;
        }
        let lock = bp(&cat(&[&self.conf, if cfg!(windows) { b"\\sync.lock" } else { b"/sync.lock" }])); // (Windows: kit.ps1's Join-Path)
        if crate::nf::create_dir_all(bp(&self.conf)).is_err() {
            return;
        }
        let mut i = 0i64;
        loop {
            if crate::nf::create_dir(&lock).is_ok() {
                break;
            }
            // left by a kit that was killed: older than 10 minutes
            let old = std::fs::symlink_metadata(&lock).is_ok_and(|m| m.is_dir() && (now_s() as i64 - m.mtime()) > 600);
            if crate::agents::lock_stale(&lock, old) {
                continue;
            }
            i += 1;
            if i > max {
                let m = cat(&["另一個 kit 正在跑（".as_bytes(), &pb(&lock), "），等它跑完再試一次".as_bytes()]);
                self.die("busy", &m);
            }
            if i == 3 {
                self.warn("等另一個 kit 跑完…".as_bytes());
                self.st(b"1", "等另一個 kit 跑完".as_bytes());
            }
            self.beat();
            std::thread::sleep(std::time::Duration::from_secs(1));
            self.intr();
        }
        crate::agents::lock_mark(&lock);
        self.lock = Some(lock);
    }

    // ---------- the programs it runs ----------
    fn cmd(&self, prog: &str, args: &[&[u8]]) -> Command {
        let mut c = Command::new(prog);
        for a in args {
            c.arg(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(a) });
        }
        c.env_remove("KIT_RS_PID");
        c
    }
    /// git_safe's environment: no prompts, no LFS downloads; ssh in batch mode unless one is set
    fn safe(&mut self, c: &mut Command) {
        if env("GIT_SSH_COMMAND").is_empty() && self.cap(self.cmd("git", &[b"config", b"core.sshCommand"]), Err::Null).1.is_empty() {
            c.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
        }
        c.env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never").env("GIT_LFS_SKIP_SMUDGE", "1");
    }
    fn stderr_of(e: &Err) -> Stdio {
        match e {
            Err::Null => Stdio::null(),
            Err::Show if cfg!(windows) => Stdio::null(), // (kit.ps1's Git-Q: git's words dropped)
            Err::Show => Stdio::inherit(),
            Err::Keep => Stdio::piped(),
        }
    }
    /// $(CMD): ok, its stdout (new lines at the end taken off), its stderr (Keep)
    fn cap(&mut self, mut c: Command, e: Err) -> (bool, B, B) {
        let o = c.stdin(Stdio::inherit()).stdout(Stdio::piped()).stderr(Self::stderr_of(&e)).output();
        self.intr();
        match o {
            Ok(o) => (o.status.success(), chomp(o.stdout), o.stderr),
            Err(_) => (false, B::new(), B::new()),
        }
    }
    /// CMD as it is: its stdout on fd 1 (stderr with --json), stderr as E says; ok, its stderr (Keep)
    fn run(&mut self, mut c: Command, e: Err) -> (bool, B) {
        #[cfg(unix)]
        use std::os::fd::AsFd;
        #[cfg(unix)]
        let h = std::io::stderr().as_fd().try_clone_to_owned();
        #[cfg(windows)]
        use std::os::windows::io::AsHandle;
        #[cfg(windows)]
        let h = std::io::stderr().as_handle().try_clone_to_owned();
        let so = if cfg!(windows) {
            Stdio::null() // (kit.ps1's Git-Q, Git-Safe: what git prints kept, not said)
        } else if self.json {
            h.map(Stdio::from).unwrap_or_else(|_| Stdio::inherit())
        } else {
            Stdio::inherit()
        };
        let o = c.stdin(Stdio::inherit()).stdout(so).stderr(Self::stderr_of(&e)).output();
        self.intr();
        match o {
            Ok(o) => (o.status.success(), o.stderr),
            Err(_) => (false, B::new()),
        }
    }
    fn git(&mut self, a: &[&[u8]], e: Err) -> (bool, B, B) {
        let c = self.cmd("git", a);
        self.cap(c, e)
    }
    fn git_run(&mut self, a: &[&[u8]], e: Err) -> (bool, B) {
        let c = self.cmd("git", a);
        self.run(c, e)
    }
    fn git_safe(&mut self, a: &[&[u8]], e: Err) -> (bool, B, B) {
        let mut c = self.cmd("git", a);
        self.safe(&mut c);
        self.cap(c, e)
    }
    fn git_safe_run(&mut self, a: &[&[u8]], e: Err) -> (bool, B) {
        let mut c = self.cmd("git", a);
        self.safe(&mut c);
        self.run(c, e)
    }

    // ---------- kit.yaml, the hosts ----------
    /// yget FILE KEY (yaml.awk's errors said, each time, as bash's)
    fn yget(&mut self, f: &[u8], key: &[u8]) -> Vec<B> {
        let mut ck = Ck::from_env();
        let v = ck.yget(f, key);
        let e = std::mem::take(&mut ck.err);
        self.err(&e);
        v
    }
    fn src_dirs(&mut self) -> Vec<B> {
        let mut ck = Ck::from_env();
        // shortcut: a source line kit-rs cannot read: none here (said 3 before, when it read machine.yaml first)
        let v = ck.src_dirs_pub().unwrap_or_default();
        let e = std::mem::take(&mut ck.err);
        self.err(&e);
        v
    }
    fn machine(&self) -> bool {
        bp(&cat(&[&self.conf, b"/machine.yaml"])).is_file()
    }
    /// allowed_hosts: the source's own list, else every source's and its own (lower case, once each)
    fn allowed_hosts(&mut self) -> Vec<B> {
        let pd = self.push_dir.clone();
        let mut raw: Vec<B> = self.yget(&cat(&[&pd, b"/kit.yaml"]), b"allowed_hosts").into_iter().filter(|l| nf(l)).collect();
        if raw.is_empty() {
            let mut ds = if self.machine() { self.src_dirs() } else { Vec::new() };
            ds.push(pd);
            for d in ds {
                raw.extend(self.yget(&cat(&[&d, b"/kit.yaml"]), b"allowed_hosts"));
            }
        }
        let mut out: Vec<B> = Vec::new();
        for l in raw.join(&b'\n').split(|&c| c == b'\n') {
            let l = l.to_ascii_lowercase();
            if nf(&l) && !out.contains(&l) {
                out.push(l);
            }
        }
        out
    }
    /// check_host URL: refuse a host not allowed (git's insteadOf too)
    fn check_host(&mut self, url: &[u8]) {
        if !is_url(url) {
            return;
        }
        let hosts = self.allowed_hosts();
        if hosts.is_empty() {
            return;
        }
        if !(url.len() >= 8 && url[..8].eq_ignore_ascii_case(b"file:///")) {
            let h = url_host(url);
            if !hosts.contains(&h) {
                let m = cat(&[&h, " 不在允許的主機清單：".as_bytes(), &spaced(&hosts)]);
                self.die("host_not_allowed", &m);
            }
        }
        let real = self.git(&[b"ls-remote", b"--get-url", url], Err::Null).1;
        if !real.is_empty() && real != url && is_url(&real) {
            let h = url_host(&real);
            if !hosts.contains(&h) {
                let m = cat(&["git 設定把網址改到 ".as_bytes(), &h, "，不在允許的主機清單".as_bytes()]);
                self.die("host_not_allowed", &m);
            }
        }
    }
    /// check_push_urls REMOTE: every URL git may push it to (pushurl else url, pushInsteadOf too)
    fn check_push_urls(&mut self, r: &[u8]) {
        let us = self.git(&[b"remote", b"get-url", b"--push", b"--all", r], Err::Null).1;
        let mut all: Vec<B> = Vec::new();
        for u in lines(&us) {
            if u.is_empty() {
                continue;
            }
            all.push(u.clone());
            let kv = self.git(&[b"config", b"--get-regexp", b"^url\\..*\\.pushinsteadof$"], Err::Null).1;
            for l in lines(&kv) {
                // read -r k v
                let t = |c: &u8| *c == b' ' || *c == b'\t';
                let l = &l[l.iter().position(|c| !t(c)).unwrap_or(l.len())..];
                let i = l.iter().position(t).unwrap_or(l.len());
                let (k, v) = (&l[..i], &l[i..]);
                let v = &v[v.iter().position(|c| !t(c)).unwrap_or(v.len())..];
                let v = &v[..v.iter().rposition(|c| !t(c)).map_or(0, |e| e + 1)];
                if v.is_empty() || !u.starts_with(v) {
                    continue;
                }
                let k = k.strip_prefix(b"url.").unwrap_or(k);
                let s = b".pushinsteadof";
                let k = if k.len() >= s.len() && k[k.len() - s.len()..].eq_ignore_ascii_case(s) { &k[..k.len() - s.len()] } else { k };
                all.push(cat(&[k, &u[v.len()..]]));
            }
        }
        for u in all {
            if !u.is_empty() {
                self.check_host(&u);
            }
        }
    }
    /// author_check: with author_domains in kit.yaml, the author's and committer's mail must use one
    fn author_check(&mut self) {
        let doms: Vec<B> = self.yget(b"./kit.yaml", b"author_domains").join(&b'\n').to_ascii_lowercase().split(|&c| c == b'\n').map(|x| x.to_vec()).collect();
        if doms.len() == 1 && doms[0].is_empty() {
            return;
        }
        let mut id = self.git(&[b"var", b"GIT_AUTHOR_IDENT"], Err::Null).1;
        id.push(b'\n');
        id.extend(self.git(&[b"var", b"GIT_COMMITTER_IDENT"], Err::Null).1);
        // sed -n 's/.*<\([^>]*\)>.*/\1/p'
        let mut es: Vec<B> = Vec::new();
        for l in id.split(|&c| c == b'\n') {
            let m = (0..l.len()).rev().filter(|&i| l[i] == b'<').find_map(|i| l[i + 1..].iter().position(|&c| c == b'>').map(|j| l[i + 1..i + 1 + j].to_vec()));
            if let Some(e) = m {
                es.push(e);
            }
        }
        let words: Vec<B> = es.join(&b'\n').split(|c| matches!(c, b' ' | b'\t' | b'\n')).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect();
        if words.is_empty() {
            self.die("no_git_identity", "git 還不知道你的名字和信箱，什麼都沒送。請打  git config --global user.name \"你的名字\"  和  git config --global user.email 你的公司信箱".as_bytes());
        }
        for e in words {
            let d = e.rsplit(|&c| c == b'@').next().unwrap_or(&e).to_ascii_lowercase();
            if !doms.contains(&d) {
                let m = cat(&["git 的作者信箱 ".as_bytes(), &e, " 不是公司網域（要是 ".as_bytes(), &spaced(&doms), "），什麼都沒送。請打  git config user.email 你的公司信箱（也看看 GIT_AUTHOR_EMAIL、GIT_COMMITTER_EMAIL）".as_bytes()]);
                self.die("author_not_allowed", &m);
            }
        }
    }
    /// push_mode .: kit.yaml's push (each value a line), else pr
    fn push_mode(&mut self) -> B {
        let m = self.yget(b"./kit.yaml", b"push").join(&b'\n');
        if m.is_empty() {
            b"pr".to_vec()
        } else {
            m
        }
    }
    /// changed_files: what git status names (a rename: both), Python's caches and Claude login tokens (#601) left out
    fn changed(&mut self, e: Err) -> Vec<B> {
        let o = self.cap(self.cmd("git", &[b"status", b"--porcelain", b"-z", b"--untracked-files=all"]), e).1;
        let mut all: Vec<B> = Vec::new();
        let mut old = false;
        let o: B = o.iter().map(|&c| if c == 0 { b'\n' } else { c }).collect();
        if o.is_empty() {
            return all;
        }
        for l in o.strip_suffix(b"\n").unwrap_or(&o).split(|&c| c == b'\n') {
            if old {
                old = false;
                all.push(l.to_vec());
                continue;
            }
            if l.first() == Some(&b'R') {
                old = true;
            }
            all.push(l.get(3..).unwrap_or(b"").to_vec());
        }
        all.retain(|l| !(l.split(|&c| c == b'/').any(|p| p == b"__pycache__") || l.ends_with(b".pyc") || l.ends_with(b".pyo") || crate::claude_token::secret_path(l)));
        all
    }
    /// git_add_commit MSG FILE...: exactly these files; git (or a hook) says no: nothing left staged
    fn add_commit(&mut self, msg: &[u8], files: &[B]) -> bool {
        if cfg!(windows) {
            return self.add_commit_win(msg, files);
        }
        let mut add: Vec<B> = Vec::new();
        for f in files {
            let p = bp(f);
            let there = p.exists() || p.symlink_metadata().is_ok() || {
                let mut c = self.cmd("git", &[b"ls-files", b"--", f]);
                c.env("GIT_LITERAL_PATHSPECS", "1");
                !self.cap(c, Err::Show).1.is_empty()
            };
            if there {
                add.push(f.clone());
            }
        }
        let lit = |c: &mut Command| {
            c.env("GIT_LITERAL_PATHSPECS", "1");
        };
        let mut ok = true;
        if !add.is_empty() {
            let mut a: Vec<&[u8]> = vec![b"add", b"-A", b"--"];
            a.extend(add.iter().map(|x| x.as_slice()));
            let mut c = self.cmd("git", &a);
            lit(&mut c);
            ok = self.run(c, Err::Show).0;
        }
        if ok {
            let mut a: Vec<&[u8]> = vec![b"commit", b"-q", b"-m", msg, b"--"];
            a.extend(files.iter().map(|x| x.as_slice()));
            let mut c = self.cmd("git", &a);
            lit(&mut c);
            if self.run(c, Err::Show).0 {
                return true;
            }
        }
        let mut a: Vec<&[u8]> = vec![b"reset", b"-q", b"--"];
        a.extend(files.iter().map(|x| x.as_slice()));
        let mut c = self.cmd("git", &a);
        lit(&mut c);
        self.run(c, Err::Null);
        false
    }
}

impl Push {
    /// kit.ps1's Git-AddCommit: git add's words dropped; commit's (stdout and stderr) kept, said as Warn lines (40 at most)
    /// only when it says no, then the files reset
    fn add_commit_win(&mut self, msg: &[u8], files: &[B]) -> bool {
        let lit = |mut c: Command| {
            c.env("GIT_LITERAL_PATHSPECS", "1");
            c
        };
        let mut add: Vec<B> = Vec::new();
        for f in files {
            let there = bp(f).exists() || !self.cap(lit(self.cmd("git", &[b"ls-files", b"--", f])), Err::Null).1.is_empty();
            if there {
                add.push(f.clone());
            }
        }
        if !add.is_empty() {
            let mut a: Vec<&[u8]> = vec![b"add", b"-A", b"--"];
            a.extend(add.iter().map(|x| x.as_slice()));
            if !self.cap(lit(self.cmd("git", &a)), Err::Null).0 {
                return false;
            }
        }
        let mut a: Vec<&[u8]> = vec![b"commit", b"-q", b"-m", msg, b"--"];
        a.extend(files.iter().map(|x| x.as_slice()));
        let (ok, o, e) = self.cap(lit(self.cmd("git", &a)), Err::Keep);
        if ok {
            return true;
        }
        let all = chomp(cat(&[&o, if o.is_empty() { b"" } else { b"\n" }, &e]));
        let ls: Vec<&[u8]> = if all.is_empty() { Vec::new() } else { all.split(|&c| c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l)).collect() };
        for l in ls.iter().take(40) {
            self.warn(&cat(&[b"  ", l]));
        }
        if ls.len() > 40 {
            self.warn(format!("  …（還有 {} 行）", ls.len() - 40).as_bytes());
        }
        let mut a: Vec<&[u8]> = vec![b"reset", b"-q", b"--"];
        a.extend(files.iter().map(|x| x.as_slice()));
        self.cap(lit(self.cmd("git", &a)), Err::Null);
        false
    }
}

/// a changed file's name bash reads in its own way: not UTF-8 (grep says binary), a control character
fn odd_name(n: &[u8]) -> bool {
    std::str::from_utf8(n).is_err() || n.iter().any(|&c| c < 0x20 || c == 0x7f)
}
/// the words for a file name kit push does not take (odd_name)
fn odd_said(n: &[u8]) -> B {
    cat(&["檔名「".as_bytes(), &crate::sh::esc(n), "」有控制字元（tab、換行…）或不是 UTF-8：kit push 不送這種名字，改名或移走再 kit push（什麼都沒送）".as_bytes()])
}

/// kit push [--to SOURCE] [--dry-run] [--json], once its words are read (push::main)
/// a kit push killed (SIGKILL: no clean-up) leaves its temp folder, the Gitea token in it: TMPDIR's kit-push.* folders of
/// this user over a minute old go (find -maxdepth 1 -name 'kit-push.*' -type d -user $(id -u) -mmin +1, as unix/kit's)
/// (Windows: the account's own %TEMP%, its kit-push.* folders over a minute old)
#[cfg(windows)]
fn clear_stale() {
    let Ok(rd) = crate::nf::read_dir(crate::os::tmp()) else { return };
    for e in rd.flatten() {
        let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
        if e.file_name().as_encoded_bytes().starts_with(b"kit-push.") && m.is_dir() && m.modified().ok().and_then(|x| x.elapsed().ok()).is_some_and(|a| a.as_secs() > 60) {
            let _ = crate::nf::remove_dir_all(e.path());
        }
    }
}
#[cfg(unix)]
fn clear_stale() {
    extern "C" {
        fn getuid() -> u32;
    }
    let t = env("TMPDIR");
    let Ok(rd) = crate::nf::read_dir(bp(if t.is_empty() { b"/tmp" } else { &t })) else { return };
    let me = unsafe { getuid() };
    for e in rd.flatten() {
        let n = e.file_name().into_encoded_bytes();
        let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
        if n.starts_with(b"kit-push.") && m.is_dir() && m.uid() == me && m.modified().ok().and_then(|x| x.elapsed().ok()).is_some_and(|a| a.as_secs() > 60) {
            let _ = crate::nf::remove_dir_all(e.path());
        }
    }
}

pub fn send(to: &[u8], dry: bool, json: bool) -> i32 {
    clear_stale();
    let lw = env("KIT_LOCK_WAIT");
    let max: i64 = if lw.is_empty() { 60 } else {
        let ok = { let d = lw.strip_prefix(b"-").unwrap_or(&lw); !d.is_empty() && d.len() < 18 && d.iter().all(u8::is_ascii_digit) };
        if !ok {
            return crate::push::die_now(json, "usage", &cat(&["KIT_LOCK_WAIT 只能是數字：".as_bytes(), &lw]));
        }
        String::from_utf8_lossy(&lw).parse().unwrap_or(60)
    };
    let home = env("HOME");
    let ac = env("AGENTKIT_CONFIG");
    let conf = if ac.is_empty() { cat(&[&home, b"/.config/agentkit"]) } else { ac };
    let pid = { let p = env("KIT_RS_PID"); if !p.is_empty() && p.iter().all(u8::is_ascii_digit) { p } else { std::process::id().to_string().into_bytes() } };
    crate::sh::json_out(json);
    traps();
    let mut p = Push {
        json,
        quiet: !env("QUIET").is_empty(),
        conf,
        held: Some(B::new()),
        ps_file: None,
        ps_name: B::new(),
        ps_t0: 0,
        ps_step: B::new(),
        ps_text: B::new(),
        ps_of: 5,
        ps_sent: false,
        ps_beat: std::time::Instant::now(),
        pid,
        pj_dir: B::new(),
        pj_mode: B::new(),
        pj_dry: dry,
        pj_files: Vec::new(),
        pj_skipped: Vec::new(),
        pj_commit: B::new(),
        pj_branch: B::new(),
        pj_into: B::new(),
        pj_remotes: Vec::new(),
        pj_pr: B::new(),
        pj_compare: B::new(),
        push_dir: B::new(),
        tmp: None,
        lock: None,
        die_msg: None,
    };
    // a source line kit cannot read: before anything
    if p.machine() && Ck::from_env().src_dirs_pub().is_err() {
        return crate::push::die_now(json, "bad_machine", "machine.yaml 的 sources 有空的一行，什麼都沒送".as_bytes());
    }
    // target_dir
    let dir: B = if !to.is_empty() {
        let mut found = None;
        if p.machine() {
            found = p.src_dirs().into_iter().find(|d| !d.is_empty() && basename(d) == to);
        }
        match found {
            Some(d) => d,
            None => {
                if !bp(to).is_dir() {
                    p.die("no_source", &cat(&["找不到 --to ".as_bytes(), to, "（要是來源名字或資料夾）".as_bytes()]));
                }
                match real_dir(to) {
                    Some(d) => d,
                    None => p.die("no_source", &cat(&["找不到 --to ".as_bytes(), to, "（要是來源名字或資料夾）".as_bytes()])),
                }
            }
        }
    } else if Path::new("./kit.yaml").is_file() {
        match std::fs::canonicalize(".") {
            // (Windows: kit.ps1's Canon-Dir, no \\?\\)
            Ok(d) if cfg!(windows) => real_dir(&pb(&d)).unwrap_or_else(|| pb(&d)),
            Ok(d) => pb(&d),
            Err(_) => p.die("no_source", "找不到現在這個資料夾".as_bytes()),
        }
    } else {
        if !p.machine() {
            p.die("not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
        }
        p.src_dirs().into_iter().next().unwrap_or_default()
    };
    // cd "$dir" (bash's own words when it cannot)
    if dir.is_empty() || !bp(&dir).is_dir() || std::env::set_current_dir(bp(&dir)).is_err() {
        p.die("no_source", &cat(&["找不到 ".as_bytes(), &dir, "（要是來源名字或資料夾）".as_bytes()]));
    }
    let here = if cfg!(windows) { dir.clone() } else {
        std::fs::canonicalize(".").map(|d| pb(&d)).unwrap_or_else(|_| dir.clone())
    };
    std::env::set_var("PWD", bp(&here));
    let top = p.git(&[b"rev-parse", b"--show-toplevel"], Err::Null).1;
    // (Windows: git's top has / where the folder has \\: kit.ps1's, a top and no prefix)
    let not_top = if cfg!(windows) { top.is_empty() || !p.git(&[b"rev-parse", b"--show-prefix"], Err::Null).1.is_empty() } else { top != here };
    if not_top {
        p.die("not_git", &cat(&[&basename(&dir), " 不是 git repo（要先 git clone 團隊來源）".as_bytes()]));
    }
    p.push_dir = here.clone();
    p.pj_dir = dir.clone();
    p.pj_mode = p.push_mode();
    // a name git gives that is not UTF-8 or has a control character, looked at before anything is written
    let probe = if cfg!(windows) { Vec::new() } else { p.changed(Err::Null) }; // (Windows: kit.ps1 reads every name its own way)
    if let Some(n) = probe.iter().find(|n| odd_name(n)) {
        return crate::task_w::stop(json, "bad_name", &odd_said(n));
    }
    p.unhold();

    p.ps_name = basename(&dir);
    p.ps_file = Some(bp(&cat(&[&p.conf, b"/push/", &p.ps_name, b".json"])));
    p.ps_t0 = now_s();
    p.ps_of = if p.pj_mode == b"direct" { 5 } else { 6 };
    p.st(b"1", "列出要送的檔案".as_bytes());
    p.take_lock(max);

    // what changed: only item files are sent
    let all = p.changed(if cfg!(windows) { Err::Null } else { Err::Show }); // (kit.ps1's Git-Q: git's words dropped)
    if let Some(n) = all.iter().find(|n| !cfg!(windows) && odd_name(n)) {
        return p.give_back(&n.clone()); // (a name changed since it was looked at)
    }
    let mut files: Vec<B> = all.iter().filter(|f| item_file(f)).cloned().collect();
    let mut other: Vec<B> = all.iter().filter(|l| !files.contains(l) && nf(l)).cloned().collect();
    if files.is_empty() {
        p.say(&cat(&["沒有要送的（".as_bytes(), &basename(&dir), " 裡沒有改過的 rule、skill、mcp、agent）".as_bytes()]));
        // (#693) committed already and not on origin: kit push sends only what is not committed; left so, it is in the next one's way
        let (ok, n, _) = p.git(&[b"rev-list", b"--count", b"HEAD", b"--not", b"--remotes=origin"], Err::Null);
        if ok && !n.is_empty() && n != b"0" && !p.git(&[b"for-each-ref", b"--count=1", b"refs/remotes/origin"], Err::Null).1.is_empty() {
            p.say(&cat(&["另外有 ".as_bytes(), &n, " 個 commit 還沒推到 origin，kit push 不送已經 commit 的：在 ".as_bytes(), &dir, " 自己 git push（照那個庫的審查規矩）".as_bytes()]));
        }
        p.pj_skipped = other;
        p.push_json(false);
        p.end(0);
    }
    // push_items: verb, kind:name
    let mut items: Vec<(&'static str, B)> = Vec::new();
    for f in &files {
        let Some((kn, path)) = item_of(f) else { continue };
        let v = if p.git(&[b"cat-file", b"-e", &cat(&[b"HEAD:", &path])], Err::Null).0 {
            if bp(&path).exists() { "update" } else { "remove" }
        } else {
            "add"
        };
        if !items.iter().any(|(_, k)| *k == kn) {
            items.push((v, kn));
        }
    }
    // kit.yaml goes too when all that changed in it is collect_sources (kit collect --allow added an author)
    if other.iter().any(|l| kit_yaml_re(l)) && collect_only_yaml(b".") {
        files.push(b"kit.yaml".to_vec());
        other.retain(|l| !kit_yaml_re(l));
    }
    if !other.is_empty() {
        p.warn(&cat(&["這些不是 rule、skill、mcp、agent，不會送：".as_bytes(), &spaced(&other)]));
    }
    p.pj_files = files.clone();
    p.pj_skipped = other;

    // checks: any problem stops everything
    p.st(b"2", "跑 kit check".as_bytes());
    p.checked();
    p.author_check();
    let mut msg = B::new();
    for v in ["add", "update", "remove"] {
        let l: Vec<&[u8]> = items.iter().filter(|(x, _)| *x == v).map(|(_, n)| n.as_slice()).collect();
        if l.is_empty() {
            continue;
        }
        // paste -sd, - | sed 's/,/, /g' (a , in a name too)
        let l: B = l.join(&b',').iter().flat_map(|&c| if c == b',' { b", ".to_vec() } else { vec![c] }).collect();
        msg = if msg.is_empty() { cat(&[v.as_bytes(), b" ", &l]) } else { cat(&[&msg, b"; ", v.as_bytes(), b" ", &l]) };
    }
    let msg = cat(&[b"kit: ", &msg]);
    p.pj_commit = msg.clone();
    let mode = p.push_mode();
    match mode.as_slice() {
        b"pr" => {}
        b"direct" => direct(&mut p, &dir, &files, &msg, dry),
        _ => p.die("bad_push_mode", &cat(&["kit.yaml 的 push 只能是 pr 或 direct（現在是 ".as_bytes(), &mode, "）".as_bytes()])),
    }
    let (ok, origin, _) = p.git(&[b"remote", b"get-url", b"origin"], Err::Null);
    if !ok {
        p.die("no_origin", &cat(&[&basename(&dir), " 沒有 origin，不知道要開 PR 到哪，什麼都沒送（團隊來源要有 origin；自己的來源想直接推到它的 remote，在 kit.yaml 加一行  push: direct）".as_bytes()]));
    }
    p.check_host(&origin);
    p.check_push_urls(b"origin");
    let owner_repo = url_path(&origin);
    let (api, web, token_to);
    let ga = env("KIT_GITEA_API");
    if !ga.is_empty() {
        api = ga.strip_suffix(b"/").unwrap_or(&ga).to_vec();
        p.check_host(&api);
        web = api.strip_suffix(b"/api/v1").unwrap_or(&api).to_vec();
        token_to = true;
    } else if is_url(&origin) {
        web = cat(&[b"https://", &url_host(&origin)]);
        api = cat(&[&web, b"/api/v1"]);
        let h = url_host(&origin);
        token_to = p.yget(b"kit.yaml", b"allowed_hosts").join(&b'\n').to_ascii_lowercase().split(|&c| c == b'\n').any(|l| l == h.as_slice());
    } else {
        api = B::new();
        web = B::new();
        token_to = false;
    }

    // branch: kit/<names>-YYYYMMDD, -2, -3 ... when taken
    let names = {
        let mut n: B = items.iter().map(|(_, kn)| kn[kn.iter().position(|&c| c == b':').map_or(0, |i| i + 1)..].to_vec()).collect::<Vec<B>>().join(&b'-');
        if cfg!(windows) {
            // (kit.ps1: .Substring(0, 40), UTF-16 units)
            let t = String::from_utf8_lossy(&n).into_owned();
            let u: Vec<u16> = t.encode_utf16().collect();
            if u.len() > 40 {
                n = String::from_utf16_lossy(&u[..40]).into_bytes();
            }
        } else {
            // (cut -c1-40: its first 40 characters, as macOS's; UTF-8 here, odd_name)
            n = String::from_utf8_lossy(&n).chars().take(40).collect::<String>().into_bytes();
        }
        while n.last() == Some(&b'-') {
            n.pop();
        }
        n
    };
    let day = crate::sh::date(&["+%Y%m%d"]).unwrap_or_default();
    let base = cat(&[b"kit/", &names, b"-", day.as_bytes()]);
    let mut b = base.clone();
    p.st(b"3", "看 origin 的分支".as_bytes());
    let rl = p.git_safe(&[b"ls-remote", b"--heads", b"origin"], Err::Null).1;
    let remote: Vec<B> = lines(&rl)
        .iter()
        .map(|l| {
            let f: Vec<&[u8]> = l.split(|c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).collect();
            let r = f.get(1).copied().unwrap_or(b"");
            r.strip_prefix(b"refs/heads/").unwrap_or(r).to_vec()
        })
        .collect();
    let mut i = 1;
    loop {
        let local = p.git_run(&[b"show-ref", b"--verify", b"-q", &cat(&[b"refs/heads/", &b])], Err::Show).0;
        if !(local || remote.contains(&b)) {
            break;
        }
        i += 1;
        b = cat(&[&base, format!("-{i}").as_bytes()]);
    }
    // where the PR goes: origin's default branch (as this clone knows it, else as origin says)
    let mut into = p.git(&[b"symbolic-ref", b"--short", b"-q", b"refs/remotes/origin/HEAD"], Err::Show).1;
    if let Some(x) = into.strip_prefix(b"origin/") {
        into = x.to_vec();
    }
    if into.is_empty() {
        let o = p.git_safe(&[b"ls-remote", b"--symref", b"origin", b"HEAD"], Err::Null).1;
        for l in lines(&o) {
            let f: Vec<&[u8]> = l.split(|c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).collect();
            if f.first() == Some(&&b"ref:"[..]) && f.get(2) == Some(&&b"HEAD"[..]) {
                let r = f.get(1).copied().unwrap_or(b"");
                into = r.strip_prefix(b"refs/heads/").unwrap_or(r).to_vec();
                break;
            }
        }
    }
    if into.is_empty() {
        into = b"main".to_vec();
    }
    let compare = if web.is_empty() { B::new() } else { cat(&[&web, b"/", &owner_repo, b"/compare/", &into, b"...", &b]) };
    p.say(&cat(&["要送的檔案（".as_bytes(), &basename(&dir), "）：".as_bytes()]));
    p.out(&files.iter().map(|f| cat(&[b"  ", f, b"\n"])).collect::<Vec<B>>().concat());
    p.say(&cat(&["分支：".as_bytes(), &b, "（PR 到 ".as_bytes(), &into, "）".as_bytes()]));
    p.say(&cat(&["commit：".as_bytes(), &msg]));
    p.pj_branch = b.clone();
    p.pj_into = into.clone();
    p.pj_remotes = vec![b"origin".to_vec()];
    p.pj_compare = compare.clone();
    if dry {
        p.say("（--dry-run：沒有 commit，沒有送）".as_bytes());
        p.push_json(false);
        p.end(0);
    }

    // commit on the new branch, then go back to where you were; the branch starts from origin's base, so unpushed local
    // commits are never sent
    let (ok, mut orig, _) = p.git(&[b"symbolic-ref", b"--short", b"-q", b"HEAD"], Err::Show);
    if !ok {
        orig = p.git(&[b"rev-parse", b"HEAD"], Err::Show).1;
    }
    let ft = cat(&[b"+refs/heads/", &into, b":refs/remotes/origin/", &into]);
    if !p.git_safe(&[b"fetch", b"-q", b"--no-recurse-submodules", b"origin", &ft], Err::Null).0 {
        p.warn(&cat(&["沒辦法更新 origin/".as_bytes(), &into, "（沒網路？）".as_bytes()]));
    }
    let start = cat(&[b"refs/remotes/origin/", &into]);
    if !p.git(&[b"rev-parse", b"-q", b"--verify", &start], Err::Show).0 {
        p.die("push_failed", &cat(&["找不到 origin 的 ".as_bytes(), &into, " 分支（沒網路？還是 origin 的主分支不叫 ".as_bytes(), &into, "？），什麼都沒送".as_bytes()]));
    }
    if !p.git_run(&[b"checkout", b"-q", b"--no-track", b"-b", &b, &start], Err::Show).0 {
        p.die("push_failed", &cat(&["沒辦法開分支 ".as_bytes(), &b, "（你改的檔案跟 origin/".as_bytes(), &into, " 有衝突？），什麼都沒送".as_bytes()]));
    }
    p.st(b"4", b"commit");
    if !p.add_commit(&msg, &files) {
        p.git_run(&[b"checkout", b"-q", &orig], Err::Show);
        p.git_run(&[b"branch", b"-q", b"-D", &b], Err::Null);
        p.die("push_failed", "commit 失敗，什麼都沒送".as_bytes());
    }
    if !p.git_run(&[b"checkout", b"-q", &orig], Err::Show).0 {
        p.warn(&cat(&["沒辦法切回 ".as_bytes(), &orig, "，你現在在 ".as_bytes(), &b]));
    }
    p.st(b"5", "推到 origin".as_bytes());
    let (ok, e) = p.git_safe_run(&[b"push", b"-q", b"--no-recurse-submodules", b"origin", &cat(&[b"refs/heads/", &b, b":refs/heads/", &b])], Err::Keep);
    if !ok {
        p.warn(&cat(&["沒辦法 push 分支 ".as_bytes(), &b, "，git 說：".as_bytes()]));
        let g = git_err(&e);
        p.err(&g);
        p.die("push_failed", &cat(&["commit 留在本機的 ".as_bytes(), &b, "（沒網路？沒權限？）".as_bytes()]));
    }
    p.say(&cat(&["已送出分支 ".as_bytes(), &b, "。改的檔案已從這裡移到那個分支，PR 合併後打 git pull 就會回來；想先看可以  git checkout ".as_bytes(), &b]));
    p.ps_sent = true;
    p.st(b"6", "開 PR".as_bytes());

    // pull request
    let tf = cat(&[&p.conf, if cfg!(windows) { b"\\gitea-token" } else { b"/gitea-token" }]); // (Windows: kit.ps1's Join-Path)
    let mut tok = env("KIT_GITEA_TOKEN");
    if tok.is_empty() && bp(&tf).is_file() {
        // token_file_ok: ls -l's group and other columns all "-" (Windows: not looked at, as kit.ps1)
        let open = !cfg!(windows) && std::fs::symlink_metadata(bp(&tf)).map_or(true, |m| m.file_type().is_symlink() || m.permissions().mode() & 0o2077 != 0 || m.permissions().mode() & 0o1000 != 0);
        if open {
            p.warn(&cat(&[&tf, " 的權限太開放了，請打  chmod 600 ".as_bytes(), &tf]));
        }
        let d = crate::nf::read(bp(&tf)).unwrap_or_default();
        tok = if cfg!(windows) { token_text(&d) } else { d.into_iter().filter(|c| !matches!(c, b' ' | b'\r' | b'\n')).collect() };
    }
    if !tok.is_empty() && !api.is_empty() && !token_to {
        p.say(&cat(&["kit.yaml 的 allowed_hosts 沒有列 ".as_bytes(), &url_host(&origin), "，kit 不把 Gitea token 送過去；PR 請自己開（或設 KIT_GITEA_API）".as_bytes()]));
    } else if !tok.is_empty() && !api.is_empty() {
        if api.len() >= 7 && api[..7].eq_ignore_ascii_case(b"http://") {
            p.warn("KIT_GITEA_API 是 http://：Gitea token 會用明文送出（能用 https:// 就改用）".as_bytes());
        }
        let code = pr_open(&mut p, &tok, &api, &owner_repo, &items, &msg, &b, &into);
        tok.iter_mut().for_each(|c| *c = 0);
        if code.len() == 3 && code[0] == b'2' && !p.pj_pr.is_empty() {
            let pr = p.pj_pr.clone();
            p.say(&cat(&["已開 PR：".as_bytes(), &pr]));
        } else {
            p.pj_pr.clear();
            p.warn(&cat(&["沒辦法自動開 PR（Gitea 回 ".as_bytes(), if code.is_empty() { "沒回應".as_bytes() } else { &code }, "）".as_bytes()]));
        }
    } else if tok.is_empty() {
        p.say(&cat(&["沒有 Gitea token（KIT_GITEA_TOKEN 或 ".as_bytes(), &tf, "），PR 請自己開".as_bytes()]));
    }
    if p.pj_pr.is_empty() {
        if !compare.is_empty() {
            p.say(&cat(&["開 PR：".as_bytes(), &compare]));
        } else {
            p.say(&cat(&["請到 Gitea 用分支 ".as_bytes(), &b, " 開 PR".as_bytes()]));
        }
    }
    p.push_json(true);
    p.end(0)
}

/// the PR, by curl (the token in a file only it reads, never on its command line); its HTTP code; pj_pr its html_url
#[allow(clippy::too_many_arguments)]
fn pr_open(p: &mut Push, tok: &[u8], api: &[u8], owner_repo: &[u8], items: &[(&'static str, B)], msg: &[u8], b: &[u8], into: &[u8]) -> B {
    let td = pb(&crate::os::tmp());
    let mut tmp = None;
    for n in 0..100u32 {
        let d = bp(&cat(&[&td, format!("/kit-push.{:06x}", (std::process::id() ^ (now_s() as u32).rotate_left(7)).wrapping_add(n.wrapping_mul(2654435761)) & 0xffffff).as_bytes()]));
        if std::fs::DirBuilder::new().mode(0o700).create(&d).is_ok() {
            tmp = Some(d);
            break;
        }
    }
    // shortcut: no temp folder (TMPDIR not writable): no PR, said as curl's no answer (bash says mktemp's and curl's words too)
    let Some(tmp) = tmp else { return B::new() };
    p.tmp = Some(tmp.clone());
    let _ = crate::os::chmod(&tmp, 0o700);
    let h = tmp.join("h");
    let hl = cat(&[b"Authorization: token ", tok, b"\n"]);
    // (Windows: the header on curl's stdin, -H @-: the token never in a file a Ctrl+C would leave)
    let hw = if cfg!(windows) { Ok(()) } else { crate::nf::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&h).and_then(|mut f| f.write_all(&hl)) };
    let mut body = "由 kit push 送出：\n".as_bytes().to_vec();
    body.extend(items.iter().map(|(v, n)| cat(&[b"- ", v.as_bytes(), b" ", n])).collect::<Vec<B>>().join(&b'\n'));
    let mut esc = B::new();
    for &c in &body {
        match c {
            b'\\' => esc.extend_from_slice(b"\\\\"),
            b'"' => esc.extend_from_slice(b"\\\""),
            b'\n' => esc.extend_from_slice(b"\\n"),
            _ => esc.push(c),
        }
    }
    let j = cat(&[b"{\"title\":", &json_str(msg), b",\"head\":", &json_str(b), b",\"base\":", &json_str(into), b",\"body\":\"", &esc, b"\"}"]);
    let _ = crate::nf::write(tmp.join("body"), &j);
    let mut code = B::new();
    if hw.is_ok() {
        let (r, hh, bb) = (pb(&tmp.join("resp")), if cfg!(windows) { b"@-".to_vec() } else { cat(&[b"@", &pb(&h)]) }, cat(&[b"@", &pb(&tmp.join("body"))]));
        let url = cat(&[api, b"/repos/", owner_repo, b"/pulls"]);
        let c = p.cmd("curl", &[b"-sS", b"--max-time", b"30", b"-o", &r, b"-w", b"%{http_code}", b"-X", b"POST", b"-H", &hh, b"-H", b"Content-Type: application/json", b"--data-binary", &bb, &url]);
        code = if cfg!(windows) { curl_stdin(p, c, &hl) } else { p.cap(c, Err::Null).1 };
        // json_get resp html_url | sed 's/^"//; s/"$//'
        let d = crate::nf::read(bp(&r)).unwrap_or_default();
        let v = crate::json::Doc::parse(&d).ok().and_then(|x| x.get(b"html_url", b"")).unwrap_or_default();
        let v: Vec<B> = lines(&chomp(v)).into_iter().map(|l| { let l = l.strip_prefix(b"\"").unwrap_or(&l).to_vec(); l.strip_suffix(b"\"").unwrap_or(&l).to_vec() }).collect();
        p.pj_pr = chomp(v.join(&b'\n'));
    }
    let _ = crate::nf::remove_dir_all(&tmp);
    p.tmp = None;
    code
}

/// curl C with LINE on its stdin (its -H @-: the token never in a file or on the command line); its stdout (the HTTP code)
fn curl_stdin(p: &mut Push, mut c: Command, line: &[u8]) -> B {
    let ch = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
    let o = ch.and_then(|mut ch| {
        if let Some(mut i) = ch.stdin.take() {
            let _ = i.write_all(line);
        }
        ch.wait_with_output()
    });
    p.intr();
    o.map(|o| chomp(o.stdout)).unwrap_or_default()
}
/// kit.ps1's (Read-Text $tf) -replace '\s', '': the token file as text (a UTF-8 BOM dropped, UTF-16 with its BOM read as
/// such), every blank out
fn token_text(d: &[u8]) -> B {
    let t = match d {
        [0xff, 0xfe, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        [0xfe, 0xff, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(d)).into_owned(),
    };
    t.chars().filter(|c| !c.is_whitespace()).collect::<String>().into_bytes()
}

/// (#1274) this branch only behind, every remote at the same commit: brought on to it (a fast-forward, so nothing here is
/// lost: git itself refuses when a file changed here, or one it ignores, is in the new commits too). What was looked at
/// before is looked at again: the new commits may have changed kit.yaml. true: --dry-run, it would be brought on. Remotes
/// that differ, or a commit here not pushed: left to the checks after this.
fn catch_up(p: &mut Push, remotes: &[B], tips: &[B], files: &[B], dry: bool) -> bool {
    let tip = &tips[0];
    if tips.iter().any(|t| t != tip) || !p.git(&[b"merge-base", b"--is-ancestor", b"HEAD", tip], Err::Null).0 {
        return false;
    }
    let (ok, n, _) = p.git(&[b"rev-list", b"--count", &cat(&[b"HEAD..", tip])], Err::Null);
    if !ok || n == b"0" {
        return false;
    }
    let r = &remotes[0];
    if dry {
        p.say(&cat(&["送之前會先接上 ".as_bytes(), r, " 的 ".as_bytes(), &n, " 個新 commit".as_bytes()]));
        return true;
    }
    let theirs = p.git(&[b"-c", b"core.quotePath=false", b"diff", b"--name-only", b"--no-renames", b"HEAD", tip], Err::Null).1;
    let (ok, e) = p.git_safe_run(&[b"-c", b"merge.autostash=false", b"merge", b"-q", b"--ff-only", b"--no-overwrite-ignore", tip], Err::Keep);
    if !ok {
        let both: Vec<B> = lines(&theirs).into_iter().filter(|f| files.contains(f)).collect();
        if both.is_empty() {
            let g = git_err(&e);
            p.err(&g);
        }
        let why = if both.is_empty() { "git 接不上（原因在上面）".as_bytes().to_vec() } else { cat(&["也改了你改過的 ".as_bytes(), &spaced(&both[..both.len().min(5)]), if both.len() > 5 { " 等".as_bytes() } else { b"" }]) };
        p.die("out_of_sync", &cat(&[r, " 有 ".as_bytes(), &n, " 個新 commit，".as_bytes(), &why, "。什麼都沒送，你的改動都還在（請 agent 合好再送）".as_bytes()]));
    }
    p.say(&cat(&["先接上了 ".as_bytes(), r, " 的 ".as_bytes(), &n, " 個新 commit".as_bytes()]));
    if p.push_mode() != b"direct" {
        p.die("out_of_sync", "新的 commit 把 kit.yaml 的 push 改了，不再直接推。什麼都沒送，你的改動都還在（再送一次就照新的寫法）".as_bytes());
    }
    p.checked();
    p.author_check();
    for r in remotes {
        p.check_push_urls(r);
    }
    false
}

/// push_direct: kit.yaml says push: direct: commit on this branch, push to every remote
fn direct(p: &mut Push, dir: &[u8], files: &[B], msg: &[u8], dry: bool) -> ! {
    let rs = p.git(&[b"remote"], Err::Show).1;
    let remotes: Vec<B> = rs.split(|c| matches!(c, b' ' | b'\t' | b'\n')).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect();
    if rs.is_empty() {
        p.die("no_remote", &cat(&[&basename(dir), " 沒有 remote，不知道要送到哪".as_bytes()]));
    }
    let (ok, cur, _) = p.git(&[b"symbolic-ref", b"--short", b"-q", b"HEAD"], Err::Show);
    if !ok {
        p.die("not_on_branch", &cat(&[&basename(dir), " 現在不在分支上，什麼都沒送".as_bytes()]));
    }
    for r in &remotes {
        p.check_push_urls(r);
    }
    // only the new commit may go out: every remote has this branch already, with nothing unpushed here or new there
    let mut tips: Vec<B> = Vec::new();
    for r in &remotes {
        p.st(b"3", &cat(&["看 ".as_bytes(), r, " 有沒有新的 commit".as_bytes()]));
        let rr = cat(&[b"refs/remotes/", r, b"/", &cur]);
        if !p.git_safe(&[b"fetch", b"-q", b"--no-recurse-submodules", r, &cat(&[b"+refs/heads/", &cur, b":", &rr])], Err::Null).0 {
            p.warn(&cat(&["沒辦法更新 ".as_bytes(), r, b"/", &cur, "（沒網路？），用上次拿到的".as_bytes()]));
        }
        let (ok, tip, _) = p.git(&[b"rev-parse", b"-q", b"--verify", &rr], Err::Show);
        if !ok {
            p.die("out_of_sync", &cat(&[r, " 上沒有 ".as_bytes(), &cur, "，什麼都沒送（第一次請自己  git push ".as_bytes(), r, b" ", &cur, "）".as_bytes()]));
        }
        tips.push(tip);
    }
    let caught = catch_up(p, &remotes, &tips, files, dry);
    for r in &remotes {
        let rr = cat(&[b"refs/remotes/", r, b"/", &cur]);
        let (ok, n, _) = p.git(&[b"rev-list", b"--count", &cat(&[&rr, b"..HEAD"])], Err::Null);
        let n = if ok { n } else { b"1".to_vec() };
        if n != b"0" {
            p.die("out_of_sync", &cat(&[&cur, " 有 ".as_bytes(), &n, " 個 commit 還沒推到 ".as_bytes(), r, "，什麼都沒送（先自己  git push ".as_bytes(), r, b" ", &cur, "）".as_bytes()]));
        }
        let (ok, n, _) = p.git(&[b"rev-list", b"--count", &cat(&[b"HEAD..", &rr])], Err::Null);
        let n = if ok { n } else { b"1".to_vec() };
        if n != b"0" && !caught {
            p.die("out_of_sync", &cat(&[r, " 的 ".as_bytes(), &cur, " 有 ".as_bytes(), &n, " 個你這裡沒有的 commit，什麼都沒送（先  git pull ".as_bytes(), r, b" ", &cur, "）".as_bytes()]));
        }
    }
    p.say(&cat(&["要送的檔案（".as_bytes(), &basename(dir), "）：".as_bytes()]));
    p.out(&files.iter().map(|f| cat(&[b"  ", f, b"\n"])).collect::<Vec<B>>().concat());
    p.say(&cat(&["kit.yaml 寫 push: direct：直接 commit 到 ".as_bytes(), &cur, "，推到 ".as_bytes(), &lines(&rs).join(&b' '), "，不開 PR".as_bytes()]));
    p.say(&cat(&["commit：".as_bytes(), msg]));
    p.pj_branch = cur.clone();
    p.pj_remotes = lines(&rs);
    if dry {
        p.say("（--dry-run：沒有 commit，沒有送）".as_bytes());
        p.push_json(false);
        p.end(0);
    }
    let list: Vec<B> = files.iter().filter(|f| !f.is_empty()).cloned().collect();
    p.st(b"4", b"commit");
    if !p.add_commit(msg, &list) {
        p.die("push_failed", "commit 失敗，什麼都沒送".as_bytes());
    }
    let mut fail = false;
    for r in &remotes {
        p.st(b"5", &cat(&["推到 ".as_bytes(), r]));
        let (ok, e) = p.git_safe_run(&[b"push", b"-q", b"--no-recurse-submodules", r, &cat(&[b"HEAD:refs/heads/", &cur])], Err::Keep);
        if ok {
            p.say(&cat(&["已推到 ".as_bytes(), r]));
        } else {
            p.warn(&cat(&["沒辦法推到 ".as_bytes(), r, "（落後了要先 git pull？沒網路？），git 說：".as_bytes()]));
            let g = git_err(&e);
            p.err(&g);
            fail = true;
        }
    }
    if fail {
        p.die("push_failed", &cat(&["commit 已經在本機的 ".as_bytes(), &cur, "，有的 remote 沒推成功（看上面）".as_bytes()]));
    }
    p.ps_sent = true;
    p.push_json(true);
    p.end(0)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn parts() {
        assert_eq!(url_path(b"https://gitea.example/acme/team.git"), b"acme/team");
        assert_eq!(url_path(b"git@h.io:acme/team.git/"), b"acme/team");
        assert_eq!(url_path(b"/tmp/x/remote/acme/team.git"), b"acme/team");
        assert_eq!(url_path(b"team"), b"team");
        assert_eq!(url_path(b"/team"), b"/team");
        assert_eq!(basename(b"/a/b/"), b"b");
        assert_eq!(basename(b"/"), b"/");
        assert_eq!(git_err(b"a\nfatal: https://u:p@h/x and ssh://me@h y\nc\nd\n"), b"    fatal: https://h/x and ssh://h y\n    c\n    d\n");
        assert!(kit_yaml_re(b"kit.yaml") && kit_yaml_re(b"kitXyaml") && !kit_yaml_re(b"kit.yamlx"));
        assert_eq!(item_of(b"skills/a/b/c.md"), Some((b"skill:a".to_vec(), b"skills/a/SKILL.md".to_vec())));
        assert_eq!(item_of(b"third_party.lock"), Some((b"third_party.lock".to_vec(), b"third_party.lock".to_vec())));
        assert_eq!(json_str(b"a\"\\\tb"), b"\"a\\\"\\\\\\tb\"");
    }
}
