//! kit self-update in Rust (#291): unix/kit's cmd_self_update and rs_place, the same words, git calls and files. kit is
//! installed again from its clone (the approved commit with signed approvals: the list read and its signature checked by
//! sync_src.rs's Src, as kit sync does; else what the clone's upstream has, else its HEAD), never to a version whose kit-rs
//! cannot be placed; then the kit-rs of the commit installed is
//! placed only when it was built from that commit, its sha256 (worked out here) is the record's (approvals: the signed
//! approved.txt's kit-rs line naming the commit; else ~/src/kit-rs.git's SHA256SUMS) and it says that commit itself.
//! kit's folder: status.rs's kit_lib. Exit 0; 1: stopped (said).
use crate::card::B;
use crate::check::{src_name, Ck};
use crate::sync_src::{Err as E, Src};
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
/// $(cat FILE 2>/dev/null): None when cat fails
fn read(p: &[u8]) -> Option<B> {
    crate::nf::read(bp(p)).ok().map(chomp)
}
/// ${V:0:12}: characters in a UTF-8 locale (bash's), else bytes
fn cut12(v: &[u8]) -> &[u8] {
    if !v.is_ascii() {
        let loc = [env("LC_ALL"), env("LC_CTYPE"), env("LANG")].into_iter().find(|x| !x.is_empty()).unwrap_or_default().to_ascii_lowercase();
        if let (true, Ok(s)) = (crate::sh::index_of(&loc, b"utf-8").is_some() || crate::sh::index_of(&loc, b"utf8").is_some(), std::str::from_utf8(v)) {
            return s.char_indices().nth(12).map_or(v, |(i, _)| &v[..i]);
        }
    }
    &v[..v.len().min(12)]
}
fn say(m: &[u8]) {
    if env("QUIET").is_empty() {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(&cat(&[m, b"\n"])).and_then(|_| o.flush());
    }
}
fn warn(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
}
/// die (no --json here): said, kept as failed in the result file, kit's lock given back (taken in main; process::exit runs no
/// Drop), kit ends 1
fn die(m: &[u8]) -> ! {
    end_as("failed", m)
}
/// die, nothing tried (office.conf's hold=, no approval for kit yet, another kit running): kept as skipped
fn skip(m: &[u8]) -> ! {
    end_as("skipped", m)
}
fn end_as(kind: &str, m: &[u8]) -> ! {
    result(kind, m);
    warn(m);
    crate::agents::let_held_go();
    std::process::exit(1)
}

// ---------- what a self-update ended in (#422): <conf>/state/self-update.json, written at every end ----------
// (CI's kit-versions reads it: a machine that did not take a version says why, not only an exit code)
struct Res {
    conf: PathBuf,
    lib: B,
    before: B,
    want: B,
}
/// (#822) a machine that builds kit-rs itself, without Rust
const NO_CARGO: &str = "這台自己編 kit-rs，可是找不到 cargo（先裝 Rust：docs/company.md 第 1 節）";
static RES: std::sync::Mutex<Option<Res>> = std::sync::Mutex::new(None);
fn res_want(w: &[u8]) {
    if let Ok(mut g) = RES.lock() {
        if let Some(r) = g.as_mut() {
            r.want = w.to_vec();
        }
    }
}
/// the kit-rs in kit's folder: what it says it is (--commit; none: "")
fn rs_says(lib: &[u8]) -> B {
    let kr = crate::sh::join(lib, if cfg!(windows) { b"kit-rs.exe" } else { b"kit-rs" });
    if !bp(&kr).is_file() {
        return B::new();
    }
    Command::new(bp(&kr)).arg("--commit").stdin(Stdio::null()).stderr(Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| o.stdout.trim_ascii().to_vec()).unwrap_or_default()
}
/// SECS since 1970 as UTC's YYYY-MM-DDTHH:MM:SSZ
fn utc(secs: u64) -> String {
    let (d, s) = ((secs / 86400) as i64, secs % 86400);
    // (days to a civil date: Howard Hinnant's)
    let z = d + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{day:02}T{:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}
/// the result file: result ok|skipped|failed, why, want (the commit asked for; "" not known yet), have (kit's .rev now),
/// version (its VERSION now), kit_rs (what the kit-rs in kit's folder says it is, asked now), before (.rev when it started),
/// at, epoch. Written whole and moved in: a reader never sees half of one
fn result(kind: &str, why: &[u8]) {
    let Some((conf, lib, before, want)) = RES.lock().ok().and_then(|g| g.as_ref().map(|r| (r.conf.clone(), r.lib.clone(), r.before.clone(), r.want.clone()))) else { return };
    let rd = |n: &[u8]| read(&cat(&[&lib, b"/", n])).map(|v| v.trim_ascii().to_vec()).unwrap_or_default();
    let now = crate::Kit::from_env().now.max(0.0) as u64;
    let j = crate::sh::json_s;
    let o = cat(&[
        b"{\"result\": ",
        &j(kind.as_bytes()),
        b", \"why\": ",
        &j(why),
        b", \"want\": ",
        &j(&want),
        b", \"have\": ",
        &j(&rd(b".rev")),
        b", \"version\": ",
        &j(&rd(b"VERSION")),
        b", \"kit_rs\": ",
        &j(&rs_says(&lib)),
        b", \"before\": ",
        &j(&before),
        b", \"at\": ",
        &j(utc(now).as_bytes()),
        b", \"epoch\": ",
        now.to_string().as_bytes(),
        b"}\n",
    ]);
    let d = conf.join("state");
    let (f, t) = (d.join("self-update.json"), d.join(format!("self-update.json.{}", std::process::id())));
    if crate::nf::create_dir_all(&d).is_ok() && crate::nf::write(&t, &o).is_ok() && crate::nf::rename(&t, &f).is_err() {
        let _ = crate::nf::remove_file(&t);
    }
}

// ---------- the version before, kept while kit is installed again (#422) ----------
// kit's folder's own files in <lib>/.prev, kit-rs itself as kit-rs.prev (Windows: kit-rs.prev.exe) beside it: put back when
// the install, or the new kit-rs, does not go in, so kit is the version before as a whole (never a new .rev or VERSION with
// the old kit-rs: Windows' kit.cmd then runs no kit at all). Kept after, until the next self-update
fn prev_rs(lib: &[u8]) -> PathBuf {
    bp(&crate::sh::join(lib, if cfg!(windows) { b"kit-rs.prev.exe" } else { b"kit-rs.prev" }))
}
/// (Windows) the kit-rs.exe that self-updates moved aside, kit-rs.old*.exe: those nothing runs now removed (a running one stays)
fn clear_old(lib: &[u8]) {
    let Ok(rd) = crate::nf::read_dir(bp(lib)) else { return };
    for e in rd.flatten() {
        let n = e.file_name().into_encoded_bytes();
        if n.starts_with(b"kit-rs.old") && n.ends_with(b".exe") {
            let _ = crate::nf::remove_file(e.path());
        }
    }
}
/// a file of kit's folder install.sh, install.ps1 write (kit-rs itself and its .new, .old, .prev, the backup: not)
fn ours(n: &[u8]) -> bool {
    !(n == b"kit-rs" || n == b"kit-rs.exe" || n.starts_with(b".prev") || n.starts_with(b"install.new") || [&b"kit-rs.new"[..], b"kit-rs.old", b"kit-rs.prev", b"kit-rs.back"].iter().any(|p| n.starts_with(p)))
}
fn cp_r(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    if from.is_dir() {
        crate::nf::create_dir_all(to)?;
        for e in crate::nf::read_dir(from)? {
            let e = e?;
            cp_r(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        crate::nf::copy(from, to).map(|_| ())
    }
}
fn rm(p: &std::path::Path) {
    let _ = if std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) { crate::nf::remove_dir_all(p) } else { crate::nf::remove_file(p) };
}
/// kit's folder as it is now kept (<lib>/.prev, kit-rs.prev); Err: not kept (then nothing is changed)
fn keep_prev(lib: &[u8]) -> std::io::Result<()> {
    let l = bp(lib);
    let tmp = l.join(".prev.tmp");
    rm(&tmp);
    crate::nf::create_dir_all(&tmp)?;
    for e in crate::nf::read_dir(&l)? {
        let e = e?;
        let n = e.file_name();
        if ours(n.as_encoded_bytes()) {
            cp_r(&e.path(), &tmp.join(&n))?;
        }
    }
    let (kr, pr) = (bp(&crate::sh::join(lib, if cfg!(windows) { b"kit-rs.exe" } else { b"kit-rs" })), prev_rs(lib));
    if kr.is_file() {
        // (a copy: the one running is read, never moved; Windows lets a running .exe be read)
        let t = l.join(if cfg!(windows) { "kit-rs.prev.tmp.exe" } else { "kit-rs.prev.tmp" });
        crate::nf::copy(&kr, &t)?;
        crate::nf::rename(&t, &pr)?;
    } else {
        rm(&pr);
    }
    rm(&l.join(".prev"));
    crate::nf::rename(&tmp, l.join(".prev"))
}
/// kit's folder's own files put back as .prev has them (those the new version added: gone); .rev last
fn back_lib(lib: &[u8]) -> bool {
    let (l, p) = (bp(lib), bp(lib).join(".prev"));
    let Ok(kept) = crate::nf::read_dir(&p).map(|r| r.flatten().map(|e| e.file_name()).collect::<Vec<_>>()) else { return false };
    for e in crate::nf::read_dir(&l).into_iter().flatten().flatten() {
        let n = e.file_name();
        if ours(n.as_encoded_bytes()) && !kept.contains(&n) {
            rm(&e.path());
        }
    }
    let mut ok = true;
    let mut v = kept;
    v.sort_by_key(|n| n == ".rev");
    for n in v {
        rm(&l.join(&n));
        ok &= cp_r(&p.join(&n), &l.join(&n)).is_ok();
    }
    ok
}
/// kit-rs.prev put back as kit-rs (none kept: false, the new one left)
fn back_rs(lib: &[u8]) -> bool {
    let (kr, pr) = (bp(&crate::sh::join(lib, if cfg!(windows) { b"kit-rs.exe" } else { b"kit-rs" })), prev_rs(lib));
    if !pr.is_file() {
        return false;
    }
    let t = bp(&crate::sh::join(lib, &if cfg!(windows) { format!("kit-rs.back.{}.exe", std::process::id()).into_bytes() } else { b"kit-rs.back".to_vec() }));
    if crate::nf::copy(&pr, &t).is_err() {
        let _ = crate::nf::remove_file(&t);
        return false;
    }
    // (Windows: the new one is not running (it was only asked), but a virus scan may hold it a moment: tried 5 times)
    for i in 0..5 {
        if cfg!(windows) {
            let _ = crate::nf::remove_file(&kr);
        }
        if crate::nf::rename(&t, &kr).is_ok() {
            return true;
        }
        if i < 4 {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    let _ = crate::nf::remove_file(&t);
    false
}
/// kit's files put back from .prev (back_lib), then die: WHY, and the version kit is now
/// (WHOLE: kit had a kit-rs that ran as the commit installed, kept in .prev; else nothing to go back to, kit left as it is now)
fn back(lib: &[u8], whole: bool, why: &[u8]) -> ! {
    if !whole {
        die(why);
    }
    let ok = back_lib(lib);
    let v = read(&cat(&[lib, b"/VERSION"])).map(|v| v.trim_ascii().to_vec()).unwrap_or_default();
    let r = read(&cat(&[lib, b"/.rev"])).map(|v| v.trim_ascii().to_vec()).unwrap_or_default();
    let how: &[u8] = if ok { "：kit 換回原本的 ".as_bytes() } else { "：kit 沒能整個換回（.prev 放不回去），現在是 ".as_bytes() };
    die(&cat(&[why, how, &v, "（".as_bytes(), cut12(&r), "）".as_bytes()]))
}
/// how a run ended, for a why: 說「its first line」 when it ended 0, else 結束碼 N[：its first line on stderr]
fn ended(o: &std::process::Output) -> B {
    if o.status.success() {
        let l = o.stdout.split(|&c| c == b'\n').next().unwrap_or(b"");
        return cat(&["說「".as_bytes(), l.strip_suffix(b"\r").unwrap_or(l), "」".as_bytes()]);
    }
    let e = o.stderr.split(|&c| c == b'\n').next().unwrap_or(b"");
    let e = e.strip_suffix(b"\r").unwrap_or(e);
    cat(&["結束碼 ".as_bytes(), o.status.code().map_or("?".into(), |c| c.to_string()).as_bytes(), if e.is_empty() { b"" } else { "：".as_bytes() }, e])
}
/// P --version: Ok when it runs and ends 0; Err(its exit code and first line on stderr)
fn runs(p: &[u8]) -> Result<(), B> {
    match Command::new(bp(p)).arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(cat(&[b"--version ", &ended(&o)])),
        Err(e) => Err(cat(&["--version 跑不起來：".as_bytes(), e.to_string().as_bytes()])),
    }
}
/// (#370) the signed record behind what this clone has had from origin for over an hour (signed and not brought to this
/// machine, or not signed): origin's branch is not in the approved commit, and its reflog says when this clone first had
/// a commit past it. (origin's tip, minutes since); None: in step, newer than an hour, or not known (no reflog)
fn lagging(repo: &[u8], sha: &[u8]) -> Option<(B, u64)> {
    let (_, r) = run(b"git", &[b"-C", repo, b"symbolic-ref", b"-q", b"refs/remotes/origin/HEAD"], false);
    let r = if r.is_empty() { b"refs/remotes/origin/master".to_vec() } else { r };
    let (ok, tip) = run(b"git", &[b"-C", repo, b"rev-parse", b"-q", b"--verify", &cat(&[&r, b"^{commit}"])], false);
    // (an approved commit not here at all: said as before, 找不到核准的版本)
    let known = run(b"git", &[b"-C", repo, b"cat-file", b"-e", &cat(&[sha, b"^{commit}"])], false).0;
    if !ok || !known || tip.is_empty() || tip == sha || run(b"git", &[b"-C", repo, b"merge-base", b"--is-ancestor", &tip, sha], false).0 {
        return None;
    }
    // the first move past the approved commit, not the last (t1h: one new push an hour, and the last is never an hour old):
    // reflog newest first, the oldest entry still not in the approved commit
    let (_, g) = run(b"git", &[b"-C", repo, b"log", b"-g", b"--date=unix", b"--format=%H %gd", &r], false);
    let mut first = None;
    for l in std::str::from_utf8(&g).ok()?.lines() {
        let (h, d) = l.split_once(' ')?;
        if h.as_bytes() == sha || run(b"git", &[b"-C", repo, b"merge-base", b"--is-ancestor", h.as_bytes(), sha], false).0 {
            break;
        }
        first = Some(d.rsplit_once('{')?.1.trim_end_matches('}').parse::<u64>().ok()?);
    }
    let t = first?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    (now >= t + 3600).then(|| (tip, (now - t) / 60))
}
/// PROG ARGS: stdout taken (its new lines at the end off; Windows: CR LF too, as kit-rs.exe's own), stderr shown or not
fn run(prog: &[u8], a: &[&[u8]], show: bool) -> (bool, B) {
    let mut c = Command::new(bp(prog));
    for x in a {
        c.arg(bp(x));
    }
    c.stdin(Stdio::inherit()).stderr(if show { Stdio::inherit() } else { Stdio::null() });
    match c.output() {
        Ok(o) => {
            let mut v = chomp(o.stdout);
            while cfg!(windows) && matches!(v.last(), Some(b'\r' | b'\n')) {
                v.pop();
            }
            (o.status.success(), v)
        }
        Err(_) => (false, B::new()),
    }
}

struct Up {
    lib: B,
    src: Src,
    /// the approved list read once (bash: read_approvals, APPROVED kept), None: no approvals or no good list
    approved: Option<Vec<B>>,
    approvals: bool,
}

impl Up {
    fn version(&self) -> B {
        read(&cat(&[&self.lib, b"/VERSION"])).map(|v| if cfg!(windows) { v.trim_ascii().to_vec() } else { v }).unwrap_or_default()
    }
    /// approved_sha NAME (the list read once)
    fn approved_sha(&self, n: &[u8]) -> Option<B> {
        self.approved.as_ref()?.iter().find_map(|l| {
            let x: Vec<&[u8]> = l.split(|c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).collect();
            (x.first() == Some(&n)).then(|| x.get(1).map(|v| v.to_vec())).flatten()
        })
    }

    /// (#822) kit's folder has kit-rs.build: this machine builds kit-rs itself (written by the company's install steps)
    fn builds(&self) -> bool {
        bp(&crate::sh::join(&self.lib, b"kit-rs.build")).is_file()
    }
    /// (#822) C1's kit-rs built from the clone's source into T: git archive C1 rs into kit's cache, cargo build --release
    /// --locked there with KIT_COMMIT=C1 (its target kept, so the next build does only what changed); T says C1 or Err
    fn build(&self, c1: &[u8], t: &[u8]) -> Result<(), B> {
        let j = crate::sh::join;
        let repo = read(&cat(&[&self.lib, b"/.repo"])).map(|v| v.trim_ascii().to_vec()).unwrap_or_default();
        if repo.is_empty() {
            return Err("kit 的資料夾沒記它的 clone（.repo），編不了 kit-rs".as_bytes().to_vec());
        }
        let cache = if cfg!(windows) {
            env("LOCALAPPDATA")
        } else if env("XDG_CACHE_HOME").is_empty() {
            j(&env("HOME"), b".cache")
        } else {
            env("XDG_CACHE_HOME")
        };
        let base = bp(&j(&cache, b"agentkit/kit-rs-build"));
        let (src, tgt) = (base.join("src"), base.join("target"));
        let _ = crate::nf::remove_dir_all(&src);
        if let Err(e) = crate::nf::create_dir_all(&src) {
            return Err(cat(&["建不了 ".as_bytes(), src.as_os_str().as_encoded_bytes(), "（".as_bytes(), e.to_string().as_bytes(), "）".as_bytes()]));
        }
        say(&cat(&["kit：這台自己編 kit-rs（".as_bytes(), cut12(c1), "；第一次要幾分鐘）".as_bytes()]));
        let got = Command::new("git").arg("-C").arg(bp(&repo)).args(["-c", "core.autocrlf=false", "archive", "--format=tar"]).arg(bp(c1)).arg("rs").stdout(Stdio::piped()).stderr(Stdio::null()).spawn().is_ok_and(|mut g| {
            let x = g.stdout.take().is_some_and(|o| Command::new("tar").args(["-x", "-f", "-", "-C"]).arg(&src).stdin(o).status().is_ok_and(|s| s.success()));
            g.wait().is_ok_and(|s| s.success()) && x
        });
        if !got {
            return Err(cat(&["從 ".as_bytes(), &repo, " 取不出 ".as_bytes(), cut12(c1), " 的原始碼".as_bytes()]));
        }
        let mut c = Command::new("cargo");
        c.args(["build", "--release", "--locked"]).current_dir(src.join("rs")).env("KIT_COMMIT", bp(c1)).env("CARGO_TARGET_DIR", &tgt).stdin(Stdio::null()).stdout(Stdio::null());
        if !env("QUIET").is_empty() {
            c.arg("--quiet");
        }
        match c.status() {
            Err(_) => return Err(NO_CARGO.as_bytes().to_vec()),
            Ok(s) if !s.success() => return Err(format!("cargo build 沒成功（結束碼 {}，上面是它說的）", s.code().map_or("?".into(), |c| c.to_string())).into_bytes()),
            Ok(_) => {}
        }
        let _ = crate::nf::remove_dir_all(&src);
        if let Err(e) = crate::nf::copy(tgt.join("release").join(if cfg!(windows) { "kit-rs.exe" } else { "kit-rs" }), bp(t)) {
            return Err(cat(&["編好的 kit-rs 拿不到（".as_bytes(), e.to_string().as_bytes(), "）".as_bytes()]));
        }
        crate::os::chmod(&bp(t), 0o755);
        match Command::new(bp(t)).arg("--commit").stdin(Stdio::null()).output() {
            Ok(o) if o.stdout.trim_ascii_end() == c1 => Ok(()),
            Ok(o) => Err(cat(&["編好的 kit-rs 說它是 ".as_bytes(), cut12(o.stdout.trim_ascii_end()), "，不是 ".as_bytes(), cut12(c1)])),
            Err(e) => Err(cat(&["編好的 kit-rs 跑不起來（".as_bytes(), e.to_string().as_bytes(), "）".as_bytes()])),
        }
    }

    /// rs_place COMMIT [check]: Ok when placed (or could be); check: nothing placed, taken away or said, Err(why) when not
    fn place(&self, c1: &[u8], check: bool) -> Result<(), B> {
        let j = crate::sh::join;
        let g = j(&env("HOME"), b"src/kit-rs.git");
        let gd = cat(&[b"--git-dir=", &g]);
        // (Windows: kit.ps1's Rs-Place: kit-rs.exe, the new one beside it as kit-rs.new.PID.exe)
        let kr = j(&self.lib, if cfg!(windows) { b"kit-rs.exe" } else { b"kit-rs" });
        // (Windows: a name of its own, as kit.ps1's: another kit's never read, run or taken away)
        let t = j(&self.lib, &if cfg!(windows) { format!("kit-rs.new.{}.exe", std::process::id()).into_bytes() } else { b"kit-rs.new".to_vec() });
        if cfg!(windows) {
            clear_old(&self.lib);
        }
        if is_exec(&kr) && run(&kr, &[b"--commit"], false).1 == c1 {
            if !check {
                crate::items::State::from_conf(&crate::Kit::from_env().conf).set(b"rs", b"why", None); // (a why from a try before: gone)
            }
            return Ok(()); // (placed by an earlier self-update)
        }
        // (#822) a machine that builds kit-rs itself (the company takes in no built executables; kit's folder has kit-rs.build),
        // without approvals: ~/src/kit-rs.git never read; C1's kit-rs built here from the clone's source, then put in as one of CI's is
        // (t10v on a14ef6f7) a machine with approvals: the kit-rs put in is the one whose sha256 is signed, never one built here
        // (cargo would run build.rs and fetch crates, as root on root's); kit-rs.build there: said, the signed way taken
        if self.builds() && self.approvals && !check {
            say("kit：這台有核准紀錄，不從原始碼編 kit-rs（kit-rs.build 不算），照核准紀錄放".as_bytes());
        }
        if self.builds() && !self.approvals {
            if check {
                // (built once, when it is put in; here only whether it can be)
                return if run(b"cargo", &[b"--version"], false).0 { Ok(()) } else { Err(NO_CARGO.as_bytes().to_vec()) };
            }
            let why = self.build(c1, &t).err().unwrap_or_default();
            return self.put(c1, check, &t, &kr, why, cat(&["kit：kit-rs 放好了（這台從原始碼編的，".as_bytes(), cut12(c1), "）".as_bytes()]));
        }
        // a clone of CI's (e.g. root's, of jay's): its kit-rs branch fetched first; with approvals only (the signed sha256 decides)
        if !cfg!(windows) && self.approvals && run(b"git", &[&gd, b"remote", b"get-url", b"origin"], false).0 {
            run(b"git", &[&gd, b"fetch", b"-q", b"origin", b"+kit-rs:kit-rs"], false);
        }
        let un = |a: &[u8]| if cfg!(windows) { B::new() } else { run(b"uname", &[a], true).1 };
        let arch = |k: &str| env(k) == b"AMD64";
        let p: &[u8] = match (un(b"-s").as_slice(), un(b"-m").as_slice()) {
            _ if cfg!(windows) => if arch("PROCESSOR_ARCHITECTURE") || arch("PROCESSOR_ARCHITEW6432") { b"windows-x86_64" } else { b"" },
            (b"Linux", b"x86_64") => b"linux-x86_64",
            (b"Darwin", b"arm64") => b"darwin-aarch64",
            _ => b"",
        };
        let f = cat(&[b"kit-rs-", p]);
        let c: B = chomp(run(b"git", &[&gd, b"show", b"kit-rs:COMMIT"], false).1.into_iter().filter(|&x| x != b'\r').collect());
        let (rec, mut w, mut why): (&[u8], B, B) = (if self.approvals { "核准紀錄".as_bytes() } else { b"SHA256SUMS" }, B::new(), B::new());
        if p.is_empty() && cfg!(windows) {
            why = cat(&["這台（Windows ".as_bytes(), &env("PROCESSOR_ARCHITECTURE"), "）沒有 kit-rs".as_bytes()]);
        } else if p.is_empty() {
            why = cat(&["這台（".as_bytes(), &un(b"-s"), b" ", &un(b"-m"), "）沒有 kit-rs".as_bytes()]);
        } else if c.is_empty() {
            why = "這台的 ~/src/kit-rs.git 沒有 kit-rs（CI 還沒放過）".as_bytes().to_vec();
        } else if c != c1 {
            why = cat(&["~/src/kit-rs.git 的 kit-rs 是 ".as_bytes(), cut12(&c), " 編的，不是這一版".as_bytes()]);
        } else if self.approvals {
            match (self.approved_sha(b"kit-rs").as_deref() == Some(c1), self.approved_sha(&f)) {
                (true, Some(x)) => w = x,
                _ => why = cat(&["核准紀錄沒有這一版的 ".as_bytes(), &f]),
            }
        } else {
            let s = run(b"git", &[&gd, b"show", b"kit-rs:SHA256SUMS"], false).1;
            w = crate::sh::lines(&s)
                .find_map(|l| {
                    let l = l.strip_suffix(b"\r").unwrap_or(l);
                    let x: Vec<&[u8]> = l.split(|c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).collect();
                    (x.len() >= 2 && x[1] == f.as_slice()).then(|| x[0].to_vec())
                })
                .unwrap_or_default();
            if w.is_empty() {
                why = cat(&["kit-rs 的 SHA256SUMS 沒有 ".as_bytes(), &f]);
            }
        }
        if why.is_empty() {
            // git cat-file blob kit-rs:F > T (T made even when git fails, as the shell's > does; closed before it runs)
            let ok = crate::nf::File::create(bp(&t)).is_ok_and(|o| {
                let mut cmd = Command::new("git");
                cmd.arg(bp(&gd)).args(["cat-file", "blob"]).arg(bp(&cat(&[b"kit-rs:", &f]))).stdin(Stdio::inherit()).stdout(o).stderr(Stdio::null());
                cmd.status().is_ok_and(|s| s.success())
            });
            if !ok {
                why = cat(&["kit-rs 裡沒有 ".as_bytes(), &f]);
            }
        }
        if why.is_empty() && cfg!(windows) {
            // a new .exe the virus scan still holds: read and run again, a second apart, 5 times; the last try said in the why
            let (mut ok, mut last) = (false, B::new());
            for i in 0..5 {
                if i > 0 {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
                let Ok(d) = crate::nf::read(bp(&t)) else {
                    last = cat(&["讀不了 ".as_bytes(), &t]);
                    continue;
                };
                let s: B = crate::sha::sha256(&d).iter().map(|b| format!("{b:02x}")).collect::<String>().into_bytes();
                if s != w {
                    why = cat(&[&f, " 的 sha256 ".as_bytes(), cut12(&s), " 跟".as_bytes(), rec, "的 ".as_bytes(), cut12(&w), " 不一樣".as_bytes()]);
                    break;
                }
                last.clear(); // (one it cannot start at all: as kit.ps1's, nothing more said)
                if let Ok(o) = Command::new(bp(&t)).arg("--commit").stdin(Stdio::null()).output() {
                    ok = o.stdout.trim_ascii_end() == c1; // (Windows writes \r\n)
                    if ok {
                        break;
                    }
                    last = ended(&o);
                }
            }
            if why.is_empty() && !ok {
                why = cat(&[&f, " 在這台跑不起來，或說它不是這一版".as_bytes()]);
                if !last.is_empty() {
                    why = cat(&[&why, "（".as_bytes(), &last, "）".as_bytes()]);
                }
            }
        } else if why.is_empty() {
            let s = file_hash(&t);
            if s != w {
                why = cat(&[&f, " 的 sha256 ".as_bytes(), cut12(&s), " 跟".as_bytes(), rec, "的 ".as_bytes(), cut12(&w), " 不一樣".as_bytes()]);
            } else {
                crate::os::chmod(&bp(&t), 0o755);
                // (#297 399) what it said in the why: d0c2353's was empty when HC_PEER refused --commit
                let said = match Command::new(bp(&t)).arg("--commit").stdin(Stdio::null()).output() {
                    Ok(o) if chomp(o.stdout.clone()) == c1 => None,
                    Ok(o) => Some(ended(&o)),
                    Err(e) => Some(e.to_string().into_bytes()),
                };
                if let Some(e) = said {
                    why = cat(&[&f, " 在這台跑不起來，或說它不是這一版（".as_bytes(), &e, "）".as_bytes()]);
                }
            }
        }
        // (#422) it says the commit; it has to run too (kit --version: what kit is asked after it is placed)
        if why.is_empty() {
            if let Err(e) = runs(&t) {
                why = cat(&[&f, " 在這台跑不起來（".as_bytes(), &e, "）".as_bytes()]);
            }
        }
        self.put(c1, check, &t, &kr, why, cat(&["kit：kit-rs 放好了（".as_bytes(), &f, "，sha256 對過".as_bytes(), rec, "）".as_bytes()]))
    }

    /// T (checked, WHY empty) put in as KR, DONE said; else WHY said and kept, T gone. check: T gone, nothing else
    fn put(&self, c1: &[u8], check: bool, t: &[u8], kr: &[u8], mut why: B, done: B) -> Result<(), B> {
        let j = crate::sh::join;
        if check {
            let _ = crate::nf::remove_file(bp(&t));
            return if why.is_empty() { Ok(()) } else { Err(why) };
        }
        let st = crate::items::State::from_conf(&crate::Kit::from_env().conf);
        if why.is_empty() && cfg!(windows) {
            // a running kit-rs.exe (this one: it does kit self-update) cannot be written over, but can be renamed: moved aside, the
            // new one (checked above) moved in, the old one back if that fails (the kit-rs.old.*.exe go at a self-update once
            // nothing runs them). A name of its own each time: one moved aside before and still running (a kit left waiting)
            // can be neither removed nor renamed over, and every update after it failed
            let old = bp(&j(&self.lib, format!("kit-rs.old.{}.{}.exe", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())).as_bytes()));
            why = "kit-rs.exe 正在用，換不掉（下次 kit self-update 再放）".as_bytes().to_vec();
            for i in 0..5 {
                let aside = !bp(&kr).exists() || crate::nf::rename(bp(&kr), &old).is_ok();
                if aside && crate::nf::rename(bp(&t), bp(&kr)).is_ok() {
                    why.clear();
                    break;
                }
                if aside && old.exists() && !bp(&kr).exists() {
                    let _ = crate::nf::rename(&old, bp(&kr));
                }
                if i < 4 {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
            }
        }
        if why.is_empty() {
            if !cfg!(windows) {
                let _ = crate::nf::rename(bp(&t), bp(&kr));
            }
            st.set(b"rs", b"why", None);
            say(&done);
            Ok(())
        } else {
            let _ = crate::nf::remove_file(bp(&t)); // (the kit-rs there kept: an older kit-rs still runs, none does not)
            // (Windows: this version's own lib\install.ps1 with the clone and the commit: the clone's may be older, self-update never moves it)
            let repo = read(&cat(&[&self.lib, b"/.repo"])).map(|v| v.trim_ascii().to_vec()).unwrap_or_default();
            let win_fix = cat(&["）：kit 沒有它不能用，跑  powershell -NoProfile -ExecutionPolicy Bypass -File \"".as_bytes(), &crate::sh::join(&self.lib, b"install.ps1"), b"\" -Repo \"", &repo, b"\" -Rev ", c1, "  裝回來".as_bytes()]);
            st.set(b"rs", b"why", Some(&why));
            let fix: &[u8] = if self.builds() && !self.approvals {
                "）：kit 沒有它不能用，照上面說的修好後再 kit self-update".as_bytes()
            } else if cfg!(windows) {
                &win_fix
            } else {
                "）：kit 沒有它不能用，到 clone 裡跑 sh unix/install.sh 看怎麼裝回來".as_bytes()
            };
            say(&cat(&["kit：沒放 kit-rs（".as_bytes(), &why, fix]));
            Err(why)
        }
    }
}

/// [ -x FILE ] (Windows: a file)
#[cfg(windows)]
fn is_exec(p: &[u8]) -> bool {
    bp(p).is_file()
}
/// [ -x FILE ]
#[cfg(unix)]
fn is_exec(p: &[u8]) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(std::ffi::OsStr::from_bytes(p).as_bytes()).unwrap_or_default();
    extern "C" {
        fn access(path: *const std::os::raw::c_char, mode: i32) -> i32;
    }
    unsafe { access(c.as_ptr(), 1) == 0 }
}

/// file_hash PATH 64 (sha256sum, else shasum -a 256; one it cannot read: die_c not_found)
fn file_hash(p: &[u8]) -> B {
    let f = match crate::nf::File::open(bp(p)) {
        Ok(f) if bp(p).is_file() => f,
        _ => die(&cat(&["沒有這個檔（或讀不了）：".as_bytes(), p])),
    };
    if cfg!(windows) {
        // (no sha256sum there: kit.ps1's SHA256, lower case)
        drop(f);
        let d = crate::nf::read(bp(p)).unwrap_or_else(|_| die(&cat(&["沒有這個檔（或讀不了）：".as_bytes(), p])));
        return crate::sha::sha256(&d).iter().map(|b| format!("{b:02x}")).collect::<String>().into_bytes();
    }
    let (c, a): (&str, &[&str]) = if crate::sh::in_path("sha256sum").is_some() { ("sha256sum", &[]) } else { ("shasum", &["-a", "256"]) };
    let o = Command::new(c).args(a).stdin(f).stderr(Stdio::inherit()).output().map(|o| o.stdout).unwrap_or_default();
    let l = o.split(|&c| c == b'\n').next().unwrap_or(b"");
    l[..l.len().min(64)].to_vec()
}

/// kit-rs self-update (unix/kit's cmd_self_update)
pub fn main() -> i32 {
    let odd = || -> i32 { die("machine.yaml、state.tsv 或 kit 的 .repo、.rev 讀不懂：不更新 kit（kit check、kit status 看哪裡寫壞了）".as_bytes()) };
    // KIT_LIB: status.rs's kit_lib; Windows: the folder of the kit.ps1 next to kit-rs.exe (kit.cmd's KIT_RS_PS1)
    std::env::set_var("KIT_RS_DIE1", "1");
    let lib = if cfg!(windows) { bp(&env("KIT_RS_PS1")).parent().map(|d| crate::sh::pb(d)).unwrap_or_default() } else { crate::sh::pb(&crate::status::kit_lib()) };
    // (#422) every end from here on kept in <conf>/state/self-update.json (result(): die, skip, the end)
    if let Ok(mut g) = RES.lock() {
        let before = read(&cat(&[&lib, b"/.rev"])).map(|v| v.trim_ascii().to_vec()).unwrap_or_default();
        *g = Some(Res { conf: crate::Kit::from_env().conf, lib: lib.clone(), before, want: B::new() });
    }
    if lib.is_empty() {
        return odd();
    }
    let inst: &str = if cfg!(windows) { "windows\\install.ps1" } else { "unix/install.sh" };
    // what it does not take, before anything is done: machine.yaml with an error or an empty source line, a
    // serial kept that is not a number, NUL bytes in .repo or .rev, a .rev past ASCII (cut by bash's locale)
    let k = crate::Kit::from_env();
    let mut ck = Ck::from_env();
    let m = ck.machine.as_os_str().as_encoded_bytes().to_vec();
    let (mut appr, mut sign) = (B::new(), B::new());
    if ck.machine.is_file() {
        appr = chomp(ck.yget(&m, b"approvals").join(&b'\n'));
        sign = chomp(ck.yget(&m, b"signers").join(&b'\n'));
        // (#370) kit itself only from signed versions, its rules' and skills' sources as they are: a name of its own, so an older
        // kit does not take it for approvals (which holds every source to signed commits)
        // (a line there whose value is not read, approvals: below: stopped, never taken as none)
        if appr.is_empty() && !crate::sync_files::key_broken(&m, b"approvals") {
            appr = chomp(ck.yget(&m, b"self_update_approvals").join(&b'\n'));
            sign = chomp(ck.yget(&m, b"self_update_signers").join(&b'\n'));
            for (k, v) in [(&b"self_update_approvals"[..], &appr), (b"self_update_signers", &sign)] {
                if v.is_empty() && crate::sync_files::key_broken(&m, k) {
                    die(&cat(&["machine.yaml 的 ".as_bytes(), k, " 讀不出值（那一行寫壞了？）：不更新 kit；修好 machine.yaml 再 kit self-update".as_bytes()]));
                }
            }
        }
        if ck.src_dirs_pub().is_err() || !ck.err.is_empty() {
            return odd();
        }
    }
    let old = crate::items::State::from_conf(&k.conf).get(b"approvals", b"serial");
    if !appr.is_empty() && (!old.iter().all(u8::is_ascii_digit) || old.len() > 18) {
        return odd();
    }
    let rev_file = crate::nf::read(bp(&cat(&[&lib, b"/.rev"]))).ok();
    let repo_file = crate::nf::read(bp(&cat(&[&lib, b"/.repo"]))).ok();
    if [&rev_file, &repo_file].iter().any(|x| x.as_ref().is_some_and(|d| d.contains(&0))) || rev_file.as_ref().is_some_and(|d| !d.is_ascii()) {
        return odd();
    }

    if env("KIT_HOLD_OK") != b"1" {
        let (h, inside, unread) = crate::status::hold_now(&crate::sh::Sh::new(k.conf.clone()));
        if unread {
            warn(&cat(&["office.conf 的 hold= 看不懂（寫 HH:MM-HH:MM，可加 1-5），當成在時段裡（不重開、不更新）：".as_bytes(), &h]));
        }
        if inside {
            skip(&cat(&["現在在 office.conf 的 hold=".as_bytes(), &h, " 裡（例如盤中）：不更新 kit，時段過了再跑（真的要現在更新：KIT_HOLD_OK=1）".as_bytes()]));
        }
    }
    // one kit self-update at a time (kit's sync.lock, waited for): two at once checked out, installed and wrote kit-rs over
    // each other (12/13 win-build: four at once, one read a kit-rs.new.exe another had just taken away)
    if let Err(c) = crate::agents::take_lock(&k.conf) {
        result("skipped", "另一個 kit 正在跑，這次沒更新".as_bytes());
        return c;
    }
    let Some(repo) = repo_file.map(|x| if cfg!(windows) { x.trim_ascii().to_vec() } else { chomp(x) }) else { die(format!("不知道 kit 是從哪個 clone 裝的；請到 clone 裡 git pull 後重跑 {inst}").as_bytes()) };
    if !bp(&cat(&[&repo, b"/.git"])).is_dir() {
        die(&cat(&["找不到 clone：".as_bytes(), &repo]));
    }
    // kit-rs crashing here: how to have a newer one without it
    if !cfg!(windows) {
        let r = String::from_utf8_lossy(&repo).into_owned();
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |i| {
            prev(i);
            result("failed", "kit-rs 做 self-update 時當掉了".as_bytes());
            eprintln!("kit: kit-rs 做 self-update 時當掉了。換新版：git -C {r} fetch && s=$(git -C {r} show '@{{u}}:unix/install.sh') && sh -c \"$s\" sh --repo {r} --rev '@{{u}}'");
        }));
    }
    if env("KIT_TEST") == b"1" && !env("KIT_RS_TEST_SELF_UPDATE_PANIC").is_empty() {
        panic!("KIT_RS_TEST_SELF_UPDATE_PANIC: a test's crash");
    }
    let approvals = !appr.is_empty();
    let appr_at = appr.clone();
    let mut u = Up { lib: lib.clone(), src: Src::for_self(appr, sign), approved: None, approvals };
    let (ok, url, _) = u.src.git(&[b"-C", &repo, b"remote", b"get-url", b"origin"], E::Null);
    if ok {
        let _ = u.src.check_host(&url);
    }
    let before = match rev_file {
        Some(b) if cfg!(windows) => b.trim_ascii().to_vec(),
        Some(b) => chomp(b),
        None => u.src.git(&[b"-C", &repo, b"rev-parse", b"HEAD"], E::Null).1,
    };
    let (mut rev, mut up, mut ahead) = (B::new(), B::new(), b"0".to_vec());
    if !approvals && crate::sync_files::approvals_broken(&m, b"") {
        die("machine.yaml 的 approvals 讀不出值（那一行寫壞了？）：不更新 kit；修好 machine.yaml 再 kit self-update".as_bytes());
    }
    if approvals {
        if url.is_empty() {
            die(&cat(&[&repo, " 沒有 origin".as_bytes()]));
        }
        u.approved = u.src.read_approvals(); // (here, once: a stale pull must be known)
        let n = src_name(&url).to_vec();
        let Some(sha) = u.approved_sha(&n) else { skip(&cat(&["kit 本身（".as_bytes(), &n, "）沒有有效的核准，不更新".as_bytes()])) };
        res_want(&sha);
        // an old list says nothing about newer approvals: a failure, not "already the latest" (a schedule reads the code)
        if u.src.stale.get() {
            die(&cat(&["沒辦法更新核准紀錄，不知道有沒有新核准的版本；kit 維持 ".as_bytes(), &u.version()]));
        }
        if !u.src.git_safe(&[b"-C", &repo, b"fetch", b"-q", b"--no-recurse-submodules", b"origin"], E::Show).0 {
            die(&cat(&["沒辦法 fetch ".as_bytes(), &repo]));
        }
        // (#370) a record that origin has moved past for over an hour: not "already the latest" (svc-gpu's copy of the record
        // was never brought up to date and it said so for every new version). Only when what is installed is already the
        // approved one: a newer approved version is still installed (t1h: installed W, approved X, origin at Y goes to X)
        if let Some((tip, min)) = if before == sha { lagging(&repo, &sha) } else { None } {
            die(&cat(&[
                "核准紀錄過時：origin 的 ".as_bytes(),
                cut12(&tip),
                format!(" 這台 {min} 分鐘前就拿到了，核准紀錄（").as_bytes(),
                &appr_at,
                "）的 ".as_bytes(),
                &n,
                " 還停在 ".as_bytes(),
                cut12(&sha),
                "（簽了還沒送到這台，或還沒簽）。更新：讓這份核准紀錄跟簽章那份一樣新（推過來或 pull），再跑 kit self-update；kit 維持 ".as_bytes(),
                &u.version(),
            ]));
        }
        if !run(b"git", &[b"-C", &repo, b"-c", b"advice.detachedHead=false", b"checkout", b"-q", b"-f", b"--detach", &sha], true).0 {
            die(&cat(&["找不到核准的版本 ".as_bytes(), &sha]));
        }
    } else if let (true, x) = run(b"git", &[b"-C", &repo, b"rev-parse", b"-q", b"--abbrev-ref", b"--symbolic-full-name", b"@{u}"], false) {
        up = x;
    }
    if !approvals && !up.is_empty() {
        // a dev clone runs ahead of upstream with commits CI has not passed yet: install upstream's commit, the clone untouched
        if !u.src.git_safe(&[b"-C", &repo, b"fetch", b"-q", b"--no-recurse-submodules"], E::Show).0 {
            die(&cat(&["沒辦法 fetch ".as_bytes(), &repo, "（沒網路？）".as_bytes()]));
        }
        let (ok, r) = run(b"git", &[b"-C", &repo, b"rev-parse", b"@{u}"], true);
        if !ok {
            die(&cat(&["找不到 ".as_bytes(), &up]));
        }
        rev = r;
        if let (true, a) = run(b"git", &[b"-C", &repo, b"rev-list", b"--count", b"@{u}..HEAD"], false) {
            ahead = a;
        }
    } else if !approvals {
        say(&cat(&["kit：".as_bytes(), &repo, " 現在的分支沒有 upstream，裝的是本機的 HEAD（可能有還沒過 CI 的 commit）".as_bytes()]));
    }
    // (#291) kit is kit-rs: a version is not gone to without its kit-rs; kit as it is, why said. Windows: only a version whose
    // unix/kit says KIT_NEEDS_RS=1 (kit.cmd runs kit-rs.exe only while it says the commit installed, else says how to put it back)
    let head = if rev.is_empty() { b"HEAD".to_vec() } else { rev.clone() };
    let (ok, to) = run(b"git", &[b"-C", &repo, b"rev-parse", b"-q", b"--verify", &cat(&[&head, b"^{commit}"])], false);
    let to = if ok { to } else { B::new() };
    if !to.is_empty() {
        res_want(&to);
    }
    let needs = |to: &[u8]| !cfg!(windows) || run(b"git", &[b"-C", &repo, b"show", &cat(&[to, b":unix/kit"])], false).1.split(|&c| c == b'\n').any(|l| l.starts_with(b"KIT_NEEDS_RS=1"));
    if !to.is_empty() && to != before && needs(&to) {
        if let Err(why) = u.place(&to, true) {
            die(&cat(&["不更新到 ".as_bytes(), cut12(&to), "：那一版的 kit task、kit pending 只有新版 kit（kit-rs），可是它的 kit-rs 放不上來（".as_bytes(), &why, "）；kit 維持 ".as_bytes(), &u.version(), "（".as_bytes(), cut12(&before), "）".as_bytes()]));
        }
    }
    // (#422) kit as it is now kept first (.prev, kit-rs.prev): what goes wrong from here puts it back, never half a version. Only
    // a whole kit (its kit-rs says the commit installed): one already without a kit-rs that runs has nothing to go back to (the
    // .prev of the last whole one kept), it goes on to the new version as before
    let whole = !before.is_empty() && rs_says(&lib) == before;
    if let Err(e) = if whole { keep_prev(&lib) } else { Ok(()) } {
        die(&cat(&["留不了舊版的備份（".as_bytes(), &crate::sh::join(&lib, b".prev"), "：".as_bytes(), e.to_string().as_bytes(), "）：不更新 kit；kit 維持 ".as_bytes(), &u.version()]));
    }
    let mut a: Vec<&[u8]> = vec![&repo, b"/unix/install.sh"];
    let mut ins = if cfg!(windows) { crate::sh::join(&repo, b"windows/install.ps1") } else { a.concat() };
    // the install script of the version gone to, not the clone's: nothing moves the clone, its script stays as old as the clone and
    // copies files a newer version no longer has (12/13: 631 commits behind on three machines). One from before --repo: the clone's
    let own = crate::sh::join(&lib, if cfg!(windows) { b"install.new.ps1" } else { b"install.new.sh" });
    if !rev.is_empty() {
        let s = run(b"git", &[b"-C", &repo, b"show", &cat(&[&rev, b":", inst.replace('\\', "/").as_bytes()])], false).1;
        let knows = crate::sh::index_of(&s, if cfg!(windows) { b"[string]$Repo" } else { b"--repo)" }).is_some();
        if knows && crate::nf::write(bp(&own), cat(&[&s, b"\n"])).is_ok() {
            ins = own.clone();
        }
    }
    a = if cfg!(windows) { vec![b"-NoProfile", b"-ExecutionPolicy", b"Bypass", b"-File", &ins, b"-Quiet"] } else { vec![&ins, b"--quiet"] };
    if !rev.is_empty() {
        a.extend_from_slice(&[if cfg!(windows) { &b"-Rev"[..] } else { b"--rev" }, &rev]);
    }
    if ins == own {
        a.extend_from_slice(&[if cfg!(windows) { &b"-Repo"[..] } else { b"--repo" }, &repo]);
    }
    let ok = Command::new(if cfg!(windows) { "powershell" } else { "sh" }).args(a.iter().map(|x| bp(x))).status().is_ok_and(|s| s.success());
    let _ = crate::nf::remove_file(bp(&own));
    if !ok {
        back(&lib, whole, "重新安裝失敗".as_bytes());
    }
    let now = crate::nf::read(bp(&cat(&[&lib, b"/.rev"]))).ok().map(|x| if cfg!(windows) { x.trim_ascii().to_vec() } else { chomp(x) }).unwrap_or_default();
    if !rev.is_empty() && now != rev {
        let r = if cfg!(windows) { "-Rev" } else { "--rev" };
        back(&lib, whole, &cat(&[&repo, format!(" 的 {inst} 太舊，不認得 {r}（裝的不是 ").as_bytes(), &up, format!("）；請到 clone 裡 git pull 後重跑 {inst}").as_bytes()]));
    }
    if !before.is_empty() && before == now {
        say(&cat(&["kit：已經是最新（".as_bytes(), &u.version(), "，".as_bytes(), cut12(&now), "）".as_bytes()]));
    } else {
        say(&cat(&["kit：已更新到 ".as_bytes(), &u.version(), "（".as_bytes(), cut12(&now), "）".as_bytes()]));
    }
    if !rev.is_empty() {
        say(&cat(&["     裝的是 ".as_bytes(), &up, " 那一版；本機 clone 比它多 ".as_bytes(), &ahead, " 個 commit 沒裝".as_bytes()]));
    }
    if !now.is_empty() {
        // (#422) kit-rs not put in: kit's files back as they were (Windows' kit.cmd runs no kit-rs.exe that is not .rev's);
        // put in but it does not run, or says another commit: kit-rs.prev back too. Either: failed, exit 1
        if let Err(why) = u.place(&now, false) {
            back(&lib, whole, &cat(&["kit-rs 沒換成（".as_bytes(), &why, "）".as_bytes()]));
        }
        let kr = crate::sh::join(&lib, if cfg!(windows) { b"kit-rs.exe" } else { b"kit-rs" });
        let says = rs_says(&lib);
        let bad = if says != now { Some(cat(&["說它是 ".as_bytes(), if says.is_empty() { "（什麼都沒說）".as_bytes() } else { cut12(&says) }, "，不是 ".as_bytes(), cut12(&now)])) } else { runs(&kr).err() };
        if let Some(e) = bad {
            let rs_back = whole && back_rs(&lib);
            crate::items::State::from_conf(&k.conf).set(b"rs", b"why", Some(&cat(&["新的 kit-rs 跑不起來：".as_bytes(), &e])));
            back(&lib, whole, &cat(&["新的 kit-rs 放上去後跑不起來（".as_bytes(), &e, if rs_back { "）；kit-rs 換回 kit-rs.prev".as_bytes() } else { "）；kit-rs 沒換回".as_bytes() }]));
        }
    }
    // (#297) nothing changed: said, so CI's kit-versions tells "the newest approved/upstream is this one" from a failed update
    result("ok", &if !before.is_empty() && before == now { cat(&["已經是最新：".as_bytes(), if approvals { "核准紀錄裡最新的是 ".as_bytes() } else { "".as_bytes() }, cut12(&now)]) } else { B::new() });
    crate::agents::let_held_go();
    0
}
