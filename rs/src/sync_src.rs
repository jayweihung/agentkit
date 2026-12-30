//! kit sync's sources (unix/kit's fetch_source for each source, then add_includes; #291): git pull or clone each one, or,
//! with signed approvals (machine.yaml approvals=, signers=), the approved commit only (read_approvals, approvals_sig_ok,
//! fetch_approved: read and checked as bash does, with the same ssh-keygen calls; the rules of signing are kit approve's,
//! not here); the sources a source includes added to machine.yaml. The same words, git calls and files as bash's.
//! For unix/kit's rs_fetch: KIT_RS_SRC, KIT_RS_MACHINE (kit sync --dry-run: its copies), KIT_RS_APPROVALS, KIT_RS_SIGNERS
//! (machine.yaml's, as bash read them when it started), JSON_OUT, KIT_INIT, QUIET. Exit 0: done; 3 (nothing said or done):
//! bash's; 5: kit stops (said, as bash's die or its exit 1): unix/kit ends 1.
use crate::card::B;
use crate::check::{is_url, real_dir, url_host, Ck};
use crate::items::State;
use crate::sh::json_s;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn env(n: &str) -> B {
    std::env::var_os(n).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
fn nf(l: &[u8]) -> bool {
    l.iter().any(|&c| c != b' ' && c != b'\t')
}
/// awk's fields (blanks between)
fn fields(l: &[u8]) -> Vec<&[u8]> {
    l.split(|c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).collect()
}
fn is_dir(p: &[u8]) -> bool {
    bp(p).is_dir()
}
fn is_file(p: &[u8]) -> bool {
    bp(p).is_file()
}
// url_safe: a URL without user:password@ (status.rs: Windows has it too)
pub(crate) use crate::status::url_safe;
/// git_err: git's last 3 lines, user:password@ taken out, indented
fn git_err(e: &[u8]) -> B {
    if e.is_empty() {
        return B::new();
    }
    let mut o = B::new();
    for l in e.strip_suffix(b"\n").unwrap_or(e).split(|&c| c == b'\n') {
        let mut i = 0;
        while i < l.len() {
            if l[i..].starts_with(b"://") {
                // (to the last @ before the path: a password with an @ in it goes whole, as url_safe)
                let h = l[i + 3..].iter().take_while(|&&c| c != b'/' && c != b' ').count();
                if let Some(k) = l[i + 3..i + 3 + h].iter().rposition(|&c| c == b'@') {
                    o.extend_from_slice(b"://");
                    i += 3 + k + 1;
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

pub(crate) enum Err {
    Null,
    Show,
    Keep,
}

pub(crate) struct Src {
    machine: B,
    src: B,
    conf: B,
    approvals: B,
    signers: B,
    json: bool,
    quiet: bool,
    init: bool,
    state: State,
    /// approved_sha runs in a subshell in bash: a die there ends only it (said, its code), DIE_CODE not kept
    sub: bool,
    /// APPROVALS_STALE: the approvals repo could not be pulled (the list read is the last one; kit self-update stops on it)
    pub(crate) stale: std::cell::Cell<bool>,
    /// 2>/dev/null: nothing it or git says shown (plugin_signed's read_approvals)
    mute: bool,
}

impl Src {
    /// for kit self-update (self_up.rs): machine.yaml's approvals= and signers= as bash read them when it started
    pub(crate) fn for_self(approvals: B, signers: B) -> Src {
        let k = crate::Kit::from_env();
        let ck = crate::check::Ck::from_env();
        Src {
            machine: ck.machine.as_os_str().as_encoded_bytes().to_vec(),
            src: ck.src.clone(),
            conf: k.conf.as_os_str().as_encoded_bytes().to_vec(),
            approvals,
            signers,
            json: false,
            quiet: !env("QUIET").is_empty(),
            init: false,
            state: State::from_conf(&k.conf),
            sub: false,
            stale: std::cell::Cell::new(false),
            mute: false,
        }
    }
    fn say(&self, m: &[u8]) {
        if !self.quiet {
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(&cat(&[m, b"\n"])).and_then(|_| o.flush());
        }
    }
    fn err(&self, b: &[u8]) {
        if !self.mute {
            let _ = std::io::stderr().lock().write_all(b);
        }
    }
    fn warn(&self, m: &[u8]) {
        self.err(&cat(&[b"kit: ", m, b"\n"]));
    }
    /// die: said, with --json on fd 3 too; Err(()) in approved_sha's subshell, else kit ends (5: unix/kit exits 1)
    fn die(&self, code: &str, m: &[u8]) -> Result<(), ()> {
        self.warn(m);
        // (Windows: no fd 3; the file kit-rs sync named (KIT_RS_JSONERR), printed on its stdout)
        #[cfg(windows)]
        if self.json {
            if let Some(f) = std::env::var_os("KIT_RS_JSONERR").filter(|v| !v.is_empty()) {
                let _ = crate::nf::write(f, cat(&[b"{\"error\": {\"code\": ", &json_s(code.as_bytes()), b", \"message\": ", &json_s(m), b"}}\n"]));
            }
        }
        #[cfg(unix)]
        if self.json {
            use std::os::fd::FromRawFd;
            let mut f = unsafe { std::fs::File::from_raw_fd(3) };
            let _ = f.write_all(&cat(&[b"{\"error\": {\"code\": ", &json_s(code.as_bytes()), b", \"message\": ", &json_s(m), b"}}\n"]));
            std::mem::forget(f);
        }
        if self.sub {
            return Err(());
        }
        // (kit self-update, in this process: kit ends 1; a part of kit sync: 5) kit's lock, if this kit holds it, given back
        crate::agents::let_held_go();
        std::process::exit(if std::env::var_os("KIT_RS_DIE1").is_some() { 1 } else { 5 })
    }
    fn ck(&self) -> Ck {
        let mut c = Ck::from_env();
        c.machine = bp(&self.machine);
        c.src = self.src.clone();
        c
    }
    /// yget FILE KEY (yaml.awk's errors said)
    fn yget(&self, f: &[u8], key: &[u8]) -> Vec<B> {
        let mut c = self.ck();
        let v = c.yget(f, key);
        self.err(&c.err);
        v
    }
    fn src_dirs(&self) -> Vec<B> {
        // (an empty source line: none; bash's cd "" is the folder it runs in or fails, as its version has it: said once, fetch_main)
        self.m(b"sources").into_iter().filter(|s| !s.is_empty()).map(|s| self.src_dir(&s)).collect()
    }
    fn src_dir(&self, s: &[u8]) -> B {
        let d = if is_url(s) { crate::sh::join(&self.src, crate::check::src_name(s)) } else { s.to_vec() };
        real_dir(&d).unwrap_or(d)
    }
    fn m(&self, k: &[u8]) -> Vec<B> {
        if !is_file(&self.machine) {
            return Vec::new();
        }
        self.yget(&self.machine.clone(), k)
    }

    fn run(&self, prog: &str, a: &[&[u8]], e: Err, cap: bool, stdin: Option<&std::path::Path>) -> (bool, B, B) {
        let mut c = Command::new(prog);
        for x in a {
            c.arg(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(x) });
        }
        c.env_remove("KIT_RS_SRC").env_remove("KIT_RS_MACHINE").env_remove("KIT_RS_APPROVALS").env_remove("KIT_RS_SIGNERS");
        c.stdout(if cap { Stdio::piped() } else { Stdio::inherit() });
        c.stderr(match e {
            Err::Null => Stdio::null(),
            Err::Show if self.mute => Stdio::null(),
            Err::Show => Stdio::inherit(),
            Err::Keep => Stdio::piped(),
        });
        match stdin.and_then(|p| crate::nf::File::open(p).ok()) {
            Some(f) => c.stdin(f),
            None => c.stdin(Stdio::inherit()),
        };
        match c.output() {
            Ok(o) => (o.status.success(), chomp(o.stdout), o.stderr),
            Err(_) => (false, B::new(), B::new()),
        }
    }
    pub(crate) fn git(&self, a: &[&[u8]], e: Err) -> (bool, B, B) {
        self.run("git", a, e, true, None)
    }
    /// git_safe (its stdout as it is)
    pub(crate) fn git_safe(&self, a: &[&[u8]], e: Err) -> (bool, B) {
        let mut c = Command::new("git");
        for x in a {
            c.arg(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(x) });
        }
        c.env_remove("KIT_RS_SRC").env_remove("KIT_RS_MACHINE").env_remove("KIT_RS_APPROVALS").env_remove("KIT_RS_SIGNERS");
        if env("GIT_SSH_COMMAND").is_empty() && self.git(&[b"config", b"core.sshCommand"], Err::Null).1.is_empty() {
            c.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
        }
        c.env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never").env("GIT_LFS_SKIP_SMUDGE", "1");
        c.stdin(Stdio::inherit()).stdout(if self.mute { Stdio::null() } else { Stdio::inherit() }).stderr(match e {
            Err::Null => Stdio::null(),
            Err::Show if self.mute => Stdio::null(),
            Err::Show => Stdio::inherit(),
            Err::Keep => Stdio::piped(),
        });
        match c.output() {
            Ok(o) => (o.status.success(), o.stderr),
            Err(_) => (false, B::new()),
        }
    }

    /// allowed_hosts (no PUSH_DIR: every source's), lower case, once each
    fn allowed_hosts(&self) -> Vec<B> {
        let mut raw: Vec<B> = Vec::new();
        if is_file(&self.machine) {
            for d in self.src_dirs() {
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
    /// check_host URL
    pub(crate) fn check_host(&self, url: &[u8]) -> Result<(), ()> {
        if !is_url(url) {
            return Ok(());
        }
        let hosts = self.allowed_hosts();
        if hosts.is_empty() {
            return Ok(());
        }
        if !(url.len() >= 8 && url[..8].eq_ignore_ascii_case(b"file:///")) {
            let h = url_host(url);
            if !hosts.contains(&h) {
                return self.die("host_not_allowed", &cat(&[&h, " 不在允許的主機清單：".as_bytes(), &hosts.join(&b' ')]));
            }
        }
        let real = self.git(&[b"ls-remote", b"--get-url", url], Err::Null).1;
        if !real.is_empty() && real != url && is_url(&real) {
            let h = url_host(&real);
            if !hosts.contains(&h) {
                return self.die("host_not_allowed", &cat(&["git 設定把網址改到 ".as_bytes(), &h, "，不在允許的主機清單".as_bytes()]));
            }
        }
        Ok(())
    }

    // ---------- signed approvals: read and checked, as bash does ----------
    /// approvals_sig_ok FILE: FILE.sig a good signature of FILE (CR taken out of both) by the signers file; the bytes that were
    /// checked (the caller reads those, not FILE again: it could be swapped in between)
    fn sig_ok(&self, f: &[u8]) -> Option<B> {
        // (status.rs's: on Windows ssh-keygen's CRLF, each principal, the signers file's names when find-principals cannot)
        crate::status::sig_ok(&bp(f), &self.signers)
    }
    /// read_approvals: the approved "name sha" lines; None: no good signed list (said why)
    pub(crate) fn read_approvals(&self) -> Option<Vec<B>> {
        let d;
        if is_url(&self.approvals) {
            self.check_host(&self.approvals).ok()?;
            d = crate::sh::join(&self.src, b".approvals");
            if is_dir(&cat(&[&d, b"/.git"])) {
                if !self.git_safe(&[b"-C", &d, b"pull", b"--ff-only", b"-q", b"--no-recurse-submodules"], Err::Show).0 {
                    self.stale.set(true);
                    self.warn("沒辦法更新核准紀錄（沒網路？）".as_bytes());
                }
            } else {
                let _ = crate::nf::create_dir_all(bp(&self.src));
                if !self.git_safe(&[b"clone", b"-q", b"--no-recurse-submodules", &self.approvals, &d], Err::Show).0 {
                    self.warn(&cat(&["沒辦法 clone 核准紀錄 ".as_bytes(), &self.approvals]));
                    return None;
                }
            }
        } else {
            d = self.approvals.clone();
        }
        let f = cat(&[&d, b"/approved.txt"]);
        if !(is_file(&f) && is_file(&cat(&[&f, b".sig"]))) {
            self.warn("核准紀錄裡沒有 approved.txt 和 approved.txt.sig".as_bytes());
            return None;
        }
        if !is_file(&self.signers) {
            self.warn(&cat(&["找不到 signers 檔：".as_bytes(), &self.signers]));
            return None;
        }
        let Some(data) = self.sig_ok(&f) else {
            self.warn("核准紀錄的簽章不對，不換版本（有人改過 approved.txt？）".as_bytes());
            return None;
        };
        // ($(cat) of the checked copy: its new lines at the end taken off)
        let data = chomp(data);
        let ls: Vec<B> = crate::sh::lines(&data).map(|l| l.to_vec()).collect();
        let serial = ls.iter().find_map(|l| { let x = fields(l); (x.first() == Some(&&b"serial:"[..])).then(|| x.get(1).map(|v| v.to_vec()).unwrap_or_default()) }).unwrap_or_default();
        let old = self.state.get(b"approvals", b"serial");
        if serial.is_empty() || !serial.iter().all(u8::is_ascii_digit) {
            self.warn("核准紀錄沒有 serial".as_bytes());
            return None;
        }
        // [ "$serial" -lt "$old" ]
        // (old not a number, or either past 18 digits: [ ]'s own error in bash, then not older; said in kit-rs's words)
        let int = |s: &[u8]| std::str::from_utf8(s).ok().and_then(|x| x.trim_ascii().parse::<i64>().ok());
        if !old.is_empty() && (int(&old).is_none() || int(&serial).is_none()) {
            self.warn(&cat(&["state.tsv 的 approvals serial（".as_bytes(), &old, "）或核准紀錄的 serial（".as_bytes(), &serial, "）不是能比大小的數字，當成不比上次舊".as_bytes()]));
        } else if !old.is_empty() && int(&serial) < int(&old) {
            self.warn(&cat(&["核准紀錄比上次用的舊（serial ".as_bytes(), &serial, b" < ", &old, "），不換版本".as_bytes()]));
            return None;
        }
        self.state.set(b"approvals", b"serial", Some(&serial));
        let ap: Vec<B> = ls.into_iter().filter(|l| { let x = fields(l); x.len() == 2 && x[0][0] != b'#' && x[0] != b"serial:" }).collect();
        (!ap.is_empty()).then_some(ap)
    }
    /// approved_sha NAME (in bash's subshell: read again each time, a die there said and only that fails)
    fn approved_sha(&mut self, n: &[u8]) -> Option<B> {
        self.sub = true;
        let a = self.read_approvals();
        self.sub = false;
        a?.iter().find_map(|l| { let x = fields(l); (x[0] == n).then(|| x[1].to_vec()) })
    }
    /// fetch_approved URL DIR: the approved commit of a source, never anything else
    fn fetch_approved(&mut self, s: &[u8], d: &[u8]) {
        let n = crate::check::src_name(s).to_vec();
        let Some(sha) = self.approved_sha(&n) else {
            if is_dir(&cat(&[d, b"/.git"])) {
                self.warn(&cat(&[&n, " 沒有有效的核准，繼續用現在的版本".as_bytes()]));
                return;
            }
            let _ = self.die("error", &cat(&[&n, " 還沒核准，不能用（先在簽核的機器上 kit approve）".as_bytes()]));
            return;
        };
        if is_dir(&cat(&[d, b"/.git"])) {
            if !self.git_safe(&[b"-C", d, b"fetch", b"-q", b"--no-recurse-submodules", b"origin"], Err::Show).0 {
                self.warn(&cat(&["沒辦法更新 ".as_bytes(), &n, "（沒網路？）".as_bytes()]));
            }
        } else {
            let _ = crate::nf::create_dir_all(bp(&self.src));
            if !self.git_safe(&[b"clone", b"-q", b"--no-checkout", b"--no-recurse-submodules", s, d], Err::Show).0 {
                let _ = self.die("error", &cat(&["沒辦法 clone ".as_bytes(), s]));
            }
        }
        let cur = self.git(&[b"-C", d, b"rev-parse", b"-q", b"--verify", b"HEAD"], Err::Null).1;
        if cur == sha && self.git(&[b"-C", d, b"status", b"--porcelain"], Err::Null).1.is_empty() {
            return;
        }
        let short = &sha[..sha.len().min(12)];
        if !self.git(&[b"-C", d, b"-c", b"advice.detachedHead=false", b"checkout", b"-q", b"-f", b"--detach", &sha], Err::Null).0 {
            self.warn(&cat(&[&n, " 找不到核准的版本 ".as_bytes(), short, "（還沒 push？），繼續用現在的版本".as_bytes()]));
            return;
        }
        self.run("git", &[b"-C", d, b"clean", b"-qfdx"], Err::Show, false, None);
        self.say(&cat(&["kit：".as_bytes(), &n, " 換到核准的版本 ".as_bytes(), short]));
    }

    /// pull_why DIR: why git pull --ff-only did not work there
    fn pull_why(&self, d: &[u8]) -> B {
        if !self.git_safe(&[b"-C", d, b"fetch", b"--quiet", b"--no-recurse-submodules"], Err::Null).0 {
            return "沒網路？".as_bytes().to_vec();
        }
        if !self.git(&[b"-C", d, b"status", b"--porcelain"], Err::Null).1.is_empty() {
            return cat(&[d, " 裡有自己改過、還沒送出的檔案；先送出或拿掉".as_bytes()]);
        }
        let (ok, n, _) = self.git(&[b"-C", d, b"rev-list", b"--count", b"@{u}..HEAD"], Err::Null);
        let n = if ok { n } else { b"0".to_vec() };
        if n != b"0" {
            return cat(&[d, " 有 ".as_bytes(), &n, " 個來源沒有的 commit，跟來源分岔了".as_bytes()]);
        }
        cat(&["到 ".as_bytes(), d, " 打 git pull 看原因".as_bytes()])
    }
    /// (#492) a source left on another branch (12/19: a rules source on a merged branch with no upstream, so no role on
    /// that machine updated): back on its default branch when nothing is lost (no changes, the branch already in it); said
    fn back_home(&self, d: &[u8], s: &[u8]) -> bool {
        let (ok, def, _) = self.git(&[b"-C", d, b"symbolic-ref", b"--short", b"refs/remotes/origin/HEAD"], Err::Null);
        let Some(br) = def.strip_prefix(b"origin/").filter(|b| ok && !b.is_empty()) else { return false };
        let cur = self.git(&[b"-C", d, b"symbolic-ref", b"-q", b"--short", b"HEAD"], Err::Null).1;
        if cur == br
            || !self.git_safe(&[b"-C", d, b"fetch", b"--quiet", b"--no-recurse-submodules"], Err::Null).0
            || !self.git(&[b"-C", d, b"status", b"--porcelain"], Err::Null).1.is_empty()
            || !self.git(&[b"-C", d, b"merge-base", b"--is-ancestor", b"HEAD", &def], Err::Null).0
            // (t1h) at its tip: maybe a branch just made to work on, and nothing to update anyway
            || self.git(&[b"-C", d, b"rev-parse", b"HEAD"], Err::Null).1 == self.git(&[b"-C", d, b"rev-parse", &def], Err::Null).1
            || !self.git(&[b"-C", d, b"checkout", b"-q", br], Err::Null).0
        {
            return false;
        }
        let was = if cur.is_empty() { "沒有分支的 commit".as_bytes().to_vec() } else { cat(&["分支 ".as_bytes(), &cur]) };
        self.say(&cat(&["kit：".as_bytes(), crate::check::src_name(s), " 停在".as_bytes(), &was, "（已經在 ".as_bytes(), br, " 裡），切回 ".as_bytes(), br]));
        true
    }
    /// fetch_source: clone or fast-forward one source
    fn fetch(&mut self, s: &[u8]) {
        if !is_url(s) {
            if !is_dir(s) {
                let _ = self.die("error", &cat(&["找不到來源資料夾：".as_bytes(), s]));
            }
            return self.behind(s, s);
        }
        let _ = self.check_host(s);
        let d = self.src_dir(s);
        if crate::sync_files::approvals_broken(&self.machine, &self.approvals) {
            let _ = self.die("error", crate::sync_files::APPROVALS_BROKEN.as_bytes());
            return;
        }
        if !self.approvals.is_empty() {
            return self.fetch_approved(s, &d);
        }
        if is_dir(&cat(&[&d, b"/.git"])) {
            let pull: [&[u8]; 6] = [b"-C", &d, b"pull", b"--ff-only", b"--quiet", b"--no-recurse-submodules"];
            let (mut ok, mut e) = self.git_safe(&pull, Err::Keep);
            if !ok && self.back_home(&d, s) {
                (ok, e) = self.git_safe(&pull, Err::Keep);
            }
            if !ok {
                let why = self.pull_why(&d);
                self.warn(&cat(&["沒辦法更新 ".as_bytes(), crate::check::src_name(s), "（".as_bytes(), &why, "）".as_bytes()]));
                self.err(&git_err(&e));
            }
        } else {
            let _ = crate::nf::create_dir_all(bp(&self.src));
            let (ok, e) = self.git_safe(&[b"clone", b"--quiet", b"--no-recurse-submodules", s, &d], Err::Keep);
            if !ok {
                self.warn(&cat(&["沒辦法 clone ".as_bytes(), &url_safe(s), "，git 說：".as_bytes()]));
                self.err(&git_err(&e));
                crate::agents::let_held_go();
                std::process::exit(5);
            }
        }
        self.behind(s, &d);
    }
    /// (#693) kit itself from signed versions only, the sources as they are (self_update_approvals:): a source whose own remote
    /// stopped (a file:// copy on this machine nothing brings on) pulls nothing and says nothing. Past the commit the signed
    /// list here names for it (the copy kit self-update keeps; none, or not signed right: nothing said), it is said
    fn behind(&self, s: &[u8], d: &[u8]) {
        let Ok([ap, sg]) = self_update_kept(&self.machine) else { return };
        if ap.is_empty() {
            return;
        }
        let dir = if is_url(&ap) { crate::sh::join(&self.src, b".approvals") } else { ap };
        let Some(list) = crate::status::sig_ok(&bp(&crate::sh::join(&dir, b"approved.txt")), &sg) else { return };
        let n = crate::check::src_name(s);
        let Some(sha) = crate::sh::lines(&list).find_map(|l| { let x = fields(l); (x.len() == 2 && x[0] == n).then(|| x[1].to_vec()) }) else { return };
        let (ok, head, _) = self.git(&[b"-C", d, b"rev-parse", b"-q", b"--verify", b"HEAD"], Err::Null);
        if !ok || head == sha {
            return;
        }
        let (ok, c, _) = self.git(&[b"-C", d, b"rev-list", b"--count", &cat(&[b"HEAD..", &sha])], Err::Null);
        if ok && c == b"0" {
            return; // (newer than the signed one: not signed yet)
        }
        let what = if ok { cat(&["落後核准的版本 ".as_bytes(), &c, " 個 commit".as_bytes()]) } else { "裡沒有核准的版本".as_bytes().to_vec() };
        self.warn(&cat(&[n, b" ", &what, "（".as_bytes(), &sha[..sha.len().min(8)], "），這台用的還是舊的：它的來源 ".as_bytes(), &url_safe(s), " 沒跟上，先把那邊更新".as_bytes()]));
    }
    /// includes: every source's include: entries (a folder relative to the source that lists it), once each
    fn includes(&self) -> Vec<B> {
        let mut out: Vec<B> = Vec::new();
        for d in self.src_dirs() {
            for i in self.yget(&cat(&[&d, b"/kit.yaml"]), b"include") {
                if i.is_empty() {
                    continue;
                }
                let x = if is_url(&i) {
                    i
                } else {
                    let i = if crate::sh::rooted(&i) { i } else { crate::sh::join(&d, &i) };
                    real_dir(&i).unwrap_or(i)
                };
                // (a value with a new line: its lines, as bash prints it)
                for l in x.split(|&c| c == b'\n') {
                    if nf(l) && !out.iter().any(|o| o == l) {
                        out.push(l.to_vec());
                    }
                }
            }
        }
        out
    }
    /// write_machine SOURCES ADDED REMOVED
    fn write_machine(&self, src: &[B], added: &[B], removed: &[B]) {
        if crate::sync_files::approvals_broken(&self.machine, &self.approvals) {
            let _ = self.die("error", crate::sync_files::APPROVALS_BROKEN_W.as_bytes());
            return;
        }
        if let Err(k) = self_update_kept(&self.machine) {
            let _ = self.die("error", &self_update_broken_w(k));
            return;
        }
        if !write_machine(&self.conf, &self.machine, src, added, removed, &self.approvals, &self.signers) {
            let _ = self.die("error", &cat(&["沒辦法寫 ".as_bytes(), &self.machine]));
        }
    }
    /// add_includes: the sources a source includes that machine.yaml does not list yet (chains too, 5 deep)
    fn add_includes(&mut self) {
        for _ in 0..5 {
            self.readable();
            let mut more: Vec<B> = Vec::new();
            for s in self.includes() {
                let sd = self.src_dirs();
                if !sd.contains(&self.src_dir(&s)) {
                    more.push(s);
                }
            }
            let ms = self.m(b"sources");
            more.retain(|s| !ms.contains(s));
            if more.is_empty() {
                return;
            }
            let all: Vec<B> = ms.iter().chain(more.iter()).cloned().collect();
            let (a, r) = (self.m(b"added"), self.m(b"removed"));
            self.write_machine(&all, &a, &r);
            for s in &more {
                self.fetch(s);
                if !self.init {
                    self.say(&cat(&["kit：加了來源 ".as_bytes(), s, "（某個來源的 kit.yaml 引用它）".as_bytes()]));
                }
            }
        }
        self.readable();
    }
    /// a yaml of the sources kit cannot read: kit stops here, before anything of it is used
    fn readable(&self) {
        if let Some(m) = self.ck().sources_bad() {
            let _ = self.die("bad_yaml", &m);
        }
    }
}

/// plugin_signed's half with approvals= (machine.yaml's APPROVALS and SIGNERS): read_approvals 2>/dev/null, once a run (as
/// bash's APPROVED_READ: the approvals repo pulled once), then the commit approved for the source NAME; None: no good signed
/// list or none for it (a die there only fails it)
pub(crate) fn approved_for(approvals: B, signers: B, name: &[u8]) -> Option<B> {
    static READ: std::sync::OnceLock<Option<Vec<B>>> = std::sync::OnceLock::new();
    let ap = READ.get_or_init(|| {
        let mut s = Src::for_self(approvals, signers);
        s.mute = true;
        s.sub = true;
        s.read_approvals()
    });
    ap.as_ref()?.iter().find_map(|l| {
        let x = fields(l);
        (x[0] == name).then(|| x[1].to_vec())
    })
}

/// (#370) kit itself only from signed versions, the sources as they are (self_up.rs reads them): machine.yaml written again
/// keeps them as they are (kit add, kit rm, a source's include: once dropped them, self-update then unsigned)
pub(crate) const SELF_UPDATE_KEYS: [&[u8]; 2] = [b"self_update_approvals", b"self_update_signers"];
/// YAML lines (yaml.awk's) KEY's values, as $(yget F KEY)
fn yaml_val(lines: &[B], key: &[u8]) -> B {
    let k2 = cat(&[key, b"[]"]);
    let v: Vec<B> = lines
        .iter()
        .filter_map(|l| {
            let t = l.iter().position(|&c| c == b'\t')?;
            (l[..t] == *key || l[..t] == *k2).then(|| l[t + 1..].to_vec())
        })
        .collect();
    chomp(v.join(&b'\n'))
}
/// machine.yaml's self_update_approvals and self_update_signers (none: empty); Err(KEY): a line of KEY there whose value kit
/// cannot read (indented, quoted, UTF-16): never rewritten then (the line would be lost, self-update unsigned from then on)
pub(crate) fn self_update_kept(machine: &[u8]) -> Result<[B; 2], &'static [u8]> {
    let data = crate::nf::read(bp(machine)).unwrap_or_default();
    let (lines, _) = crate::check::yaml(machine, &data, false);
    let mut out: [B; 2] = Default::default();
    for (i, k) in SELF_UPDATE_KEYS.iter().enumerate() {
        out[i] = yaml_val(&lines, k);
        if out[i].is_empty() && crate::sync_files::key_broken(machine, k) {
            return Err(*k);
        }
    }
    Ok(out)
}
/// the words when it stops: machine.yaml not written, as APPROVALS_BROKEN_W
pub(crate) fn self_update_broken_w(key: &[u8]) -> B {
    cat(&["machine.yaml 的 ".as_bytes(), key, " 讀不出值（那一行寫壞了？）：先不改 machine.yaml（重寫會弄丟那一行）；修好它再試".as_bytes()])
}

/// write_machine SOURCES ADDED REMOVED (unix/kit's, M_APPROVALS and M_SIGNERS given; self_update_approvals and
/// self_update_signers kept from the machine.yaml there): false, not written (one of those two not read, or not read back
/// the same from what would be written)
pub(crate) fn write_machine(conf: &[u8], machine: &[u8], src: &[B], added: &[B], removed: &[B], approvals: &[u8], signers: &[u8]) -> bool {
    let Ok(su) = self_update_kept(machine) else { return false };
    let list = |v: &[B]| -> B { v.iter().filter(|l| nf(l)).cloned().collect::<Vec<B>>().join(&b',').iter().flat_map(|&c| if c == b',' { b", ".to_vec() } else { vec![c] }).collect() };
    let mut o = b"# written by kit - use kit add / kit rm instead of editing\nsources:            # earlier sources win when names repeat\n".to_vec();
    for l in src.iter().filter(|l| nf(l)) {
        o.extend_from_slice(&cat(&[b"  - ", l, b"\n"]));
    }
    o.extend_from_slice(&cat(&[b"added: [", &list(added), b"]\nremoved: [", &list(removed), b"]    # kit rm; sync will not add these back\n"]));
    if !approvals.is_empty() {
        o.extend_from_slice(&cat(&[b"# only signed, approved versions of the sources are used (kit approve)\napprovals: ", approvals, b"\nsigners: ", signers, b"\n"]));
    }
    if su.iter().any(|v| !v.is_empty()) {
        o.extend_from_slice(b"# kit itself only from signed, approved versions (kit self-update); the sources as they are\n");
        for (k, v) in SELF_UPDATE_KEYS.iter().zip(&su) {
            if !v.is_empty() {
                o.extend_from_slice(&cat(&[k, b": ", v, b"\n"]));
            }
        }
        // (a value that would not read back the same, e.g. two lines or a " #" in it: not written, never changed)
        let (lines, _) = crate::check::yaml(machine, &o, false);
        if SELF_UPDATE_KEYS.iter().zip(&su).any(|(k, v)| yaml_val(&lines, k) != *v) {
            return false;
        }
    }
    let _ = crate::nf::create_dir_all(bp(conf));
    let t = bp(&cat(&[machine, format!(".rs{}", std::process::id()).as_bytes()]));
    if crate::nf::write(&t, &o).is_ok() && crate::nf::rename(&t, bp(machine)).is_ok() {
        return true;
    }
    let _ = crate::nf::remove_file(&t);
    false
}

/// kit-rs sync-fetch (unix/kit's rs_fetch): each source fetched, then add_includes
pub fn fetch_main() -> i32 {
    let k = crate::Kit::from_env();
    let ck = Ck::from_env();
    // KIT_RS_*: what unix/kit has (its MACHINE, KIT_SRC, M_APPROVALS and M_SIGNERS); none (not from unix/kit): kit-rs's own
    let given = |n: &str| std::env::var_os(n).map(|v| v.into_encoded_bytes());
    let machine = given("KIT_RS_MACHINE").filter(|v| !v.is_empty()).unwrap_or_else(|| ck.machine.as_os_str().as_encoded_bytes().to_vec());
    let src = given("KIT_RS_SRC").filter(|v| !v.is_empty()).unwrap_or_else(|| ck.src.clone());
    let mval = |key: &[u8]| {
        let mut c = Ck::from_env();
        c.machine = bp(&machine);
        c.yget(&machine, key).join(&b'\n') // ($(yget "$MACHINE" approvals 2>/dev/null))
    };
    let approvals = given("KIT_RS_APPROVALS").unwrap_or_else(|| mval(b"approvals"));
    let signers = given("KIT_RS_SIGNERS").unwrap_or_else(|| mval(b"signers"));
    let mut s = Src {
        machine,
        src,
        conf: k.conf.as_os_str().as_encoded_bytes().to_vec(),
        approvals,
        signers,
        json: !env("JSON_OUT").is_empty(),
        quiet: !env("QUIET").is_empty(),
        init: !env("KIT_INIT").is_empty(),
        state: State::from_conf(&k.conf),
        sub: false,
        stale: std::cell::Cell::new(false),
        mute: false,
    };
    if !is_file(&s.machine) {
        let _ = s.die("not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes()); // (need_init's)
        return 5;
    }
    // machine.yaml not read whole: stopped before the fetch (a source's kit.yaml after it: the fetch may bring the fix); its
    // approvals line written wrong: fetch's own words
    let mut c = s.ck();
    if !crate::sync_files::approvals_broken(&s.machine, &s.approvals) && (c.src_dirs_pub().is_err() || !c.err.is_empty()) {
        let _ = s.die("bad_yaml", &c.bad());
    }
    for x in s.m(b"sources") {
        if !x.is_empty() {
            s.fetch(&x);
        }
    }
    s.add_includes();
    0
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn parts() {
        assert_eq!(url_safe(b"https://u:p@h.io/x@y"), b"https://h.io/x@y");
        assert_eq!(url_safe(b"https://h.io/a@b"), b"https://h.io/a@b");
        assert_eq!(url_safe(b"git@h.io:x"), b"git@h.io:x");
        assert_eq!(url_safe(b"https://u:p@ss@h.io/x@y"), b"https://h.io/x@y");
        assert_eq!(url_safe(b"ssh://u:pw@h.io"), b"ssh://h.io");
        assert_eq!(git_err(b"fatal: https://u:p@ss@h.io/x: no\n"), b"    fatal: https://h.io/x: no\n");
        assert_eq!(git_err(b"fatal: https://u:p@h/x\n"), b"    fatal: https://h/x\n");
    }
    /// (#370) machine.yaml written again (kit add, kit rm, an include added): self_update_approvals and self_update_signers kept
    #[test]
    fn keeps_self_update() {
        let d = std::env::temp_dir().join(format!("kit-rs-wm-{}", std::process::id()));
        let _ = crate::nf::remove_dir_all(&d);
        crate::nf::create_dir_all(&d).unwrap();
        let conf = crate::sh::pb(&d);
        let m = crate::sh::join(&conf, b"machine.yaml");
        let read = || String::from_utf8(crate::nf::read(bp(&m)).unwrap()).unwrap();
        let src = [b"/s/team".to_vec()];
        // none: as before, no line of them
        crate::nf::write(bp(&m), "sources:\n  - /s/team\n").unwrap();
        assert!(write_machine(&conf, &m, &src, &[], &[], b"", b""));
        assert!(!read().contains("self_update"), "{}", read());
        // kit add, then kit rm: both lines still there, the values as they were (a quoted one, a comment after one)
        crate::nf::write(bp(&m), "sources:\n  - /s/team\nself_update_approvals: \"/a/appr\"\nself_update_signers: /a/signers   # the key\n").unwrap();
        assert!(write_machine(&conf, &m, &src, &[b"rule:r1".to_vec()], &[], b"", b""));
        assert!(write_machine(&conf, &m, &src, &[], &[b"rule:r1".to_vec()], b"", b""));
        let x = read();
        assert!(x.lines().any(|l| l == "self_update_approvals: /a/appr") && x.lines().any(|l| l == "self_update_signers: /a/signers"), "{x}");
        assert!(x.lines().any(|l| l.starts_with("removed: [rule:r1]")), "{x}");
        assert_eq!(self_update_kept(&m), Ok([b"/a/appr".to_vec(), b"/a/signers".to_vec()]));
        // next to approvals: both kept
        assert!(write_machine(&conf, &m, &src, &[], &[], b"/a/all", b"/a/s2"));
        let x = read();
        assert!(x.lines().any(|l| l == "approvals: /a/all") && x.lines().any(|l| l == "self_update_approvals: /a/appr") && x.lines().any(|l| l == "self_update_signers: /a/signers"), "{x}");
        // a line kit cannot read (indented, quoted): Err, not written, the file as it was
        for (y, k) in [("x:\n  self_update_approvals: /a/appr\nself_update_signers: /a/s\n", &b"self_update_approvals"[..]), ("self_update_approvals: /a/appr\n'self_update_signers': /a/s\n", b"self_update_signers")] {
            let y = format!("sources:\n  - /s/team\n{y}");
            crate::nf::write(bp(&m), &y).unwrap();
            assert_eq!(self_update_kept(&m), Err(k));
            assert!(!write_machine(&conf, &m, &src, &[], &[], b"", b""));
            assert_eq!(read(), y);
        }
        // a value that would not read back the same (a list of two): not written
        let y = "sources:\n  - /s/team\nself_update_approvals: [/a, /b]\nself_update_signers: /a/s\n";
        crate::nf::write(bp(&m), y).unwrap();
        assert!(!write_machine(&conf, &m, &src, &[], &[], b"", b""));
        assert_eq!(read(), y);
        let _ = crate::nf::remove_dir_all(&d);
    }
}
