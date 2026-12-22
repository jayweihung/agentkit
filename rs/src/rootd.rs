//! (#781) kit rootd: the Mac's root service. jay's fingerprint on his phone takes the place of his password at the Mac for an
//! install that needs root: `kit pending add --root <script>` asks him (kit writes the question itself, `compose`), and the
//! service, run by launchd as root every 30 s (`kit rootd run --uid U --gid G --home H`), finds his signed 「裝」 in his
//! decisions.log, checks it against root's pinned key, and runs the script whose sha256 the signed words name, on the machine
//! they name (v2, #1002: the log's own host only says where the cards are). t10v's ten
//! conditions (781-rootd-review-t10v.md on the card): the whole signed text parsed, nothing else from the log trusted; this
//! machine's name; signed within 10 minutes; each signed message run once (its sha256 kept before it runs: ECDSA's signature
//! bytes are not unique); his files read as him (`kit rootd read`, O_NOFOLLOW, his own regular file, 1 MiB at most), the copy
//! root runs root's own; a clean environment, a time limit, one at a time (launchd's); each run and each refusal said on the
//! card, as him. Stop it: sudo launchctl bootout system/dev.qt.rootd and remove its plist.
#![cfg_attr(not(unix), allow(dead_code))]
use crate::sh::{p, put, B};
use std::path::{Path, PathBuf};

pub const LABEL: &str = "dev.qt.rootd";
pub const PLIST: &str = "/Library/LaunchDaemons/dev.qt.rootd.plist";
const PUB: &str = "/etc/herdr/decision-sign.pub";
const STATE: &str = "/var/db/qt-sec";
const LOGD: &str = "/var/log/qt-sec";
/// the id every question for it starts with
pub const ID: &str = "root-mac-";
/// (the phone's fingerprint box shows its first 110 characters: the machine comes first)
fn head(host: &[u8]) -> B {
    ["要你簽：在 ".as_bytes(), host, " 用 root 跑 ".as_bytes()].concat()
}
pub const TAG: &str = "root-mac-run v2";
pub const STOP: &str = "停用：sudo launchctl bootout system/dev.qt.rootd";
pub const SEP: &str = "｜";
pub const YES: &str = "裝";
pub const NO: &str = "先不要";
/// the most a script may be
pub const MAX: u64 = 1 << 20;
/// the longest a script may run
const LIMIT: u64 = 600;
/// what of its output jay reads at most
const OUT_MAX: usize = 64 << 10;
const USE: &str = "用法：kit rootd run --uid <jay 的 uid> --gid <gid> --home <家目錄>（launchd 用 root 跑）| plist --uid … --gid … --home …（印 LaunchDaemon 設定）| read <檔>（內部用）";
/// where root puts this binary
pub const BIN: &str = "/usr/local/libexec/qt-sec/rootd";

/// the LaunchDaemon (/Library/LaunchDaemons/dev.qt.rootd.plist, root:wheel 644): BIN rootd run every 30 s
pub fn plist(uid: u32, gid: u32, home: &[u8]) -> B {
    let x = |s: &[u8]| String::from_utf8_lossy(s).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let args: Vec<String> = [BIN.as_bytes(), b"rootd", b"run", b"--uid", uid.to_string().as_bytes(), b"--gid", gid.to_string().as_bytes(), b"--home", home]
        .iter()
        .map(|a| format!("    <string>{}</string>\n", x(a)))
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key>\n  <string>{LABEL}</string>\n  <key>ProgramArguments</key>\n  <array>\n{}  </array>\n  <key>StartInterval</key>\n  <integer>30</integer>\n  <key>RunAtLoad</key>\n  <true/>\n  <key>ProcessType</key>\n  <string>Background</string>\n  <key>StandardOutPath</key>\n  <string>{LOGD}/rootd.out</string>\n  <key>StandardErrorPath</key>\n  <string>{LOGD}/rootd.out</string>\n</dict>\n</plist>\n",
        args.concat()
    )
    .into_bytes()
}

/// what a question names
#[derive(Debug, PartialEq)]
pub struct Q {
    pub path: B,
    pub sha: String,
    pub size: u64,
    pub lines: u64,
}

fn split<'a>(t: &'a [u8], sep: &[u8]) -> Vec<&'a [u8]> {
    let mut o = Vec::new();
    let mut s = 0;
    let mut i = 0;
    while i + sep.len() <= t.len() {
        if &t[i..i + sep.len()] == sep {
            o.push(&t[s..i]);
            i += sep.len();
            s = i;
        } else {
            i += 1;
        }
    }
    o.push(&t[s..]);
    o
}
fn digits(x: &[u8]) -> Option<u64> {
    (!x.is_empty() && x.len() <= 12 && x.iter().all(u8::is_ascii_digit) && (x == b"0" || x[0] != b'0')).then(|| std::str::from_utf8(x).ok()?.parse().ok())?
}
/// a path root may read as jay: absolute under HOME, one name after another (no . .. or empty ones), nothing below a space
pub fn path_ok(x: &[u8], home: &[u8]) -> bool {
    let Some(r) = x.strip_prefix(home).and_then(|r| r.strip_prefix(b"/")) else { return false };
    home.starts_with(b"/") && x.len() <= 1024 && x.iter().all(|&c| c >= 0x20 && c != 0x7f) && r.split(|&c| c == b'/').all(|n| !n.is_empty() && n != b"." && n != b"..")
}
pub fn lines_of(d: &[u8]) -> u64 {
    d.iter().filter(|&&c| c == b'\n').count() as u64
}
pub fn hex(h: &[u8]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

/// the question kit asks for SCRIPT at PATH (its bytes D) on machine HOST (its hostname -s), named first and as a part of its own: what it is for (USE, from its header: the agent's words, said so),
/// its review (the record's name and its sha256's first 16 hex: a reminder only, jay's account can write it), how to stop it
pub fn compose(path: &[u8], d: &[u8], use_: &[u8], review: &[u8], review_sha: &str, host: &[u8]) -> B {
    let name = path.rsplit(|&c| c == b'/').next().unwrap_or(path);
    let mut o = B::new();
    for x in [
        head(host).as_slice(),
        name,
        "（用途，agent 寫的：".as_bytes(),
        use_,
        "）".as_bytes(),
        SEP.as_bytes(),
        TAG.as_bytes(),
        SEP.as_bytes(),
        "機器:".as_bytes(),
        host,
        SEP.as_bytes(),
        "檔:".as_bytes(),
        path,
        SEP.as_bytes(),
        format!("sha256:{}", hex(&crate::sha::sha256(d))).as_bytes(),
        SEP.as_bytes(),
        format!("大小:{}", d.len()).as_bytes(),
        SEP.as_bytes(),
        format!("行數:{}", lines_of(d)).as_bytes(),
        SEP.as_bytes(),
        "審查:".as_bytes(),
        review,
        format!(" sha256:{}（紀錄在 jay 帳號寫得動，只是提醒）", &review_sha[..16.min(review_sha.len())]).as_bytes(),
        SEP.as_bytes(),
        STOP.as_bytes(),
    ] {
        o.extend_from_slice(x);
    }
    o
}

/// the question's words WHAT read back on HOST, whole: the nine parts compose writes, in order, nothing more, HOST named in
/// both places
pub fn parse(what: &[u8], home: &[u8], host: &[u8]) -> Result<Q, &'static str> {
    let f = split(what, SEP.as_bytes());
    if f.get(1) == Some(&b"root-mac-run v1".as_slice()) {
        return Err("舊格式（v1）沒寫是哪一台，不跑：用新版 kit 重掛");
    }
    if f.len() != 9 || f[1] != TAG.as_bytes() || f[8] != STOP.as_bytes() || !f[7].starts_with("審查:".as_bytes()) {
        return Err("題目不是 kit --root 組的格式");
    }
    if host.is_empty() || !f[0].starts_with(&head(host)) || f[2].strip_prefix("機器:".as_bytes()) != Some(host) {
        return Err("題目寫的不是這台");
    }
    let path = f[3].strip_prefix("檔:".as_bytes()).filter(|x| path_ok(x, home)).ok_or("檔的路徑不對（要在家目錄底下、絕對路徑、沒有 . .. 或控制字元）")?;
    let sha = f[4].strip_prefix(b"sha256:").filter(|x| x.len() == 64 && x.iter().all(|&c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))).ok_or("sha256 要是 64 碼小寫 hex")?;
    let size = f[5].strip_prefix("大小:".as_bytes()).and_then(digits).filter(|&n| n <= MAX).ok_or("大小不對")?;
    let lines = f[6].strip_prefix("行數:".as_bytes()).and_then(digits).ok_or("行數不對")?;
    Ok(Q { path: path.to_vec(), sha: String::from_utf8_lossy(sha).into_owned(), size, lines })
}

/// one decisions.log line L as rootd takes it: (the signed message, its signature, id, card, the question) when it is a
/// signed 裝 to a root-mac- question made on HOST, at a time within [NOW-600, NOW+60]; Ok(None): not one for it, or too old
/// (never tried again); Err: one for it that is refused, with why (its message, to be kept as done)
#[allow(clippy::type_complexity)]
pub fn line(l: &[u8], now: i64, host: &[u8]) -> Result<Option<(B, B, B, B, B)>, (B, &'static str)> {
    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
    let g = |i: usize| f.get(i).copied().unwrap_or(b"");
    if !g(1).starts_with(ID.as_bytes()) || g(8).is_empty() {
        return Ok(None);
    }
    let msg = [b"herdr-decision-v1\n", g(1), b"\n", g(7), b"\n", g(2), b"\n", g(3), b"\n", g(0), b"\n", g(4)].concat();
    let Some(at) = digits(g(0)).map(|x| x as i64) else { return Err((msg, "時間不對")) };
    if at < now - 600 {
        return Ok(None);
    }
    if at > now + 60 {
        return Err((msg, "簽的時間在未來"));
    }
    if g(4) != host {
        return Err((msg, "簽的不是這台"));
    }
    if g(3) != YES.as_bytes() {
        return Err((msg, "答的不是「裝」"));
    }
    // (its output goes to LOGD/<id>.log: one name, no folder)
    if g(1).iter().any(|&c| c == b'/' || c < 0x20 || c == 0x7f) {
        return Err((msg, "題名有 / 或控制字元"));
    }
    Ok(Some((msg.clone(), g(8).to_vec(), g(1).to_vec(), g(7).to_vec(), g(2).to_vec())))
}

/// out of jay's text to show: no control characters but new lines and tabs, at most OUT_MAX bytes
pub fn clean(d: &[u8]) -> B {
    let mut o: B = d.iter().copied().filter(|&c| c == b'\n' || c == b'\t' || (c >= 0x20 && c != 0x7f)).collect();
    if o.len() > OUT_MAX {
        o.truncate(OUT_MAX);
        o.extend_from_slice("\n…（後面截掉）\n".as_bytes());
    }
    o
}

#[cfg(unix)]
mod sys {
    extern "C" {
        pub fn geteuid() -> u32;
        pub fn getuid() -> u32;
        pub fn kill(pid: i32, sig: i32) -> i32;
    }
    #[cfg(target_os = "macos")]
    pub const NOFOLLOW: i32 = 0x0100;
    #[cfg(target_os = "macos")]
    pub const NONBLOCK: i32 = 0x0004;
    #[cfg(not(target_os = "macos"))]
    pub const NOFOLLOW: i32 = 0o400000;
    #[cfg(not(target_os = "macos"))]
    pub const NONBLOCK: i32 = 0o4000;
}

/// kit rootd read F (run as jay by rootd): F's bytes on stdout when it is his own regular file, not a link, 1 MiB at most
/// (decisions.log: its last MiB)
#[cfg(unix)]
fn read_own(f: &[u8]) -> i32 {
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let Ok(mut h) = std::fs::OpenOptions::new().read(true).custom_flags(sys::NOFOLLOW | sys::NONBLOCK).open(p(f)) else { return 1 };
    let Ok(m) = h.metadata() else { return 1 };
    if !m.is_file() || m.uid() != unsafe { sys::getuid() } {
        return 1;
    }
    let tail = f.ends_with(b"/decisions.log");
    if m.len() > MAX && !tail {
        return 1;
    }
    if m.len() > MAX && h.seek(SeekFrom::Start(m.len() - MAX)).is_err() {
        return 1;
    }
    let mut d = Vec::new();
    if h.take(MAX + 1).read_to_end(&mut d).is_err() || d.len() as u64 > MAX {
        return 1;
    }
    if std::io::stdout().write_all(&d).is_err() {
        return 1;
    }
    0
}

#[cfg(unix)]
struct Run {
    uid: u32,
    gid: u32,
    home: B,
    me: PathBuf,
}

#[cfg(unix)]
impl Run {
    /// F's bytes as jay reads them (kit rootd read, as him)
    fn read(&self, f: &[u8]) -> Option<B> {
        use std::os::unix::process::CommandExt;
        let o = std::process::Command::new(&self.me)
            .arg("rootd")
            .arg("read")
            .arg(p(f))
            .uid(self.uid)
            .gid(self.gid)
            .env_clear()
            .current_dir("/")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        o.status.success().then_some(o.stdout)
    }
    /// WHAT said on card CARD, as jay (his kit), and kept in rootd's own log
    fn tell(&self, card: &[u8], what: &str) {
        use std::os::unix::process::CommandExt;
        let _ = append(&Path::new(LOGD).join("rootd.log"), format!("{} {}\n", now(), what).as_bytes());
        if card.is_empty() || card == b"-" || !card.iter().all(u8::is_ascii_digit) {
            return;
        }
        let kit = [&self.home[..], b"/.local/bin/kit"].concat();
        let _ = std::process::Command::new(p(&kit))
            .args(["task", "say"])
            .arg(p(card))
            .arg(format!("rootd：{what}"))
            .uid(self.uid)
            .gid(self.gid)
            .env_clear()
            .env("HOME", p(&self.home))
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .current_dir("/")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[cfg(unix)]
fn append(f: &Path, l: &[u8]) -> bool {
    use std::io::Write;
    std::fs::OpenOptions::new().append(true).create(true).open(f).and_then(|mut o| o.write_all(l).and_then(|_| o.sync_all())).is_ok()
}

/// root's file and folder, neither writable by group or others
#[cfg(unix)]
fn root_only(f: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let ok = |x: &Path| std::fs::symlink_metadata(x).is_ok_and(|m| m.uid() == 0 && m.mode() & 0o022 == 0 && !m.file_type().is_symlink());
    ok(f) && f.parent().is_some_and(ok)
}

#[cfg(unix)]
fn run(r: &Run) -> i32 {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
    if unsafe { sys::geteuid() } != 0 {
        put(true, "kit rootd run 只給 launchd 用 root 跑\n".as_bytes());
        return 2;
    }
    // (dec_check finds openssl on PATH and keeps its files under TMPDIR: the system's tools, root's own folder)
    std::env::set_var("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
    std::env::set_var("TMPDIR", STATE);
    let (st, lg) = (Path::new(STATE), Path::new(LOGD));
    for d in [st, lg] {
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o755).create(d);
    }
    if !root_only(Path::new(PUB)) || !root_only(st) || !root_only(lg) {
        put(true, format!("kit rootd：{PUB}、{STATE}、{LOGD} 要是 root 的、別人寫不了，什麼都沒跑\n").as_bytes());
        return 1;
    }
    let keys = std::fs::read(PUB).unwrap_or_default();
    let keys: Vec<B> = keys.split(|&c| c == b'\n').map(|k| k.iter().copied().filter(|&c| !matches!(c, b' ' | b'\r' | 0)).collect::<B>()).filter(|k| !k.is_empty()).collect();
    let host = std::process::Command::new("/bin/hostname").arg("-s").output().map(|o| o.stdout.trim_ascii().to_vec()).unwrap_or_default();
    let Some(log) = r.read(&[&r.home[..], b"/.config/agentkit/decisions.log"].concat()) else { return 0 };
    let used_f = st.join("used");
    let now = now();
    // (t10v on b35f41d: only a line the phone signed is kept in used and said on the card; others, which jay's account can
    // write by the thousand, are counted on rootd.log when the count changes; all are checked: a cap would let them hide a signed one)
    let signed = |msg: &[u8], sig: &[u8]| keys.iter().any(|k| crate::pend_ans::dec_check(msg, sig, k) == 0);
    let mut bad = 0;
    for l in crate::sh::lines(&log) {
        let used = std::fs::read(&used_f).unwrap_or_default();
        let seen = |h: &str| crate::sh::lines(&used).any(|u| u.split(|&c| c == b' ').nth(1) == Some(h.as_bytes()));
        let (msg, sig, id, card, what) = match line(l, now, &host) {
            Ok(None) => continue,
            Ok(Some(x)) => x,
            Err((msg, why)) => {
                let h = hex(&crate::sha::sha256(&msg));
                if seen(&h) {
                    continue;
                }
                if !signed(&msg, l.split(|&c| c == b'\t').nth(8).unwrap_or(b"")) {
                    bad += 1;
                    continue;
                }
                if append(&used_f, format!("refused {h} {why}\n").as_bytes()) {
                    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                    r.tell(f.get(7).copied().unwrap_or(b""), &format!("{} 沒跑：{why}", String::from_utf8_lossy(f.get(1).copied().unwrap_or(b""))));
                }
                continue;
            }
        };
        let h = hex(&crate::sha::sha256(&msg));
        if seen(&h) {
            continue;
        }
        let ids = String::from_utf8_lossy(&id).into_owned();
        let refuse = |why: &str| {
            if append(&used_f, format!("refused {h} {why}\n").as_bytes()) {
                r.tell(&card, &format!("{ids} 沒跑：{why}"));
            }
        };
        if !signed(&msg, &sig) {
            bad += 1;
            continue;
        }
        let q = match parse(&what, &r.home, &host) {
            Ok(q) => q,
            Err(why) => {
                refuse(why);
                continue;
            }
        };
        let Some(d) = r.read(&q.path) else {
            refuse("讀不到那支檔（不是 jay 自己的一般檔、是連結，或超過 1 MiB）");
            continue;
        };
        if hex(&crate::sha::sha256(&d)) != q.sha || d.len() as u64 != q.size || lines_of(&d) != q.lines {
            refuse("檔的 sha256、大小或行數跟簽的不一樣");
            continue;
        }
        // kept before it runs: never twice, whatever happens next; not kept: not run
        if !append(&used_f, format!("ran {h} {ids}\n").as_bytes()) {
            return 1;
        }
        let dir = st.join("run").join(&h[..16]);
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).is_err() {
            r.tell(&card, &format!("{ids} 沒跑：開不了暫存目錄"));
            continue;
        }
        let sf = dir.join("script");
        let w = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o500).open(&sf).and_then(|mut o| std::io::Write::write_all(&mut o, &d));
        let of = dir.join("out");
        let out = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&of);
        let (Ok(()), Ok(out)) = (w, out) else {
            r.tell(&card, &format!("{ids} 沒跑：寫不了暫存檔"));
            continue;
        };
        let _ = std::fs::set_permissions(&sf, std::fs::Permissions::from_mode(0o500));
        let err = out.try_clone();
        // its own process group: past the limit, what it started stops with it
        let ch = std::os::unix::process::CommandExt::process_group(&mut std::process::Command::new("/bin/sh"), 0)
            .args(["-c", "umask 077; exec /bin/bash ./script"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .current_dir(&dir)
            .stdin(std::process::Stdio::null())
            .stdout(out)
            .stderr(err.map(std::process::Stdio::from).unwrap_or_else(|_| std::process::Stdio::null()))
            .spawn();
        let res = match ch {
            Err(e) => format!("開不了 bash：{e}"),
            Ok(mut c) => {
                let t0 = std::time::Instant::now();
                loop {
                    match c.try_wait() {
                        Ok(Some(s)) => break if s.success() { "成功".to_string() } else { format!("失敗（結束碼 {}）", s.code().map_or("訊號".into(), |x| x.to_string())) },
                        Ok(None) if t0.elapsed().as_secs() < LIMIT => std::thread::sleep(std::time::Duration::from_millis(500)),
                        _ => {
                            unsafe { sys::kill(-(c.id() as i32), 9) };
                            let _ = c.kill();
                            let _ = c.wait();
                            break format!("超過 {} 分鐘，停掉了", LIMIT / 60);
                        }
                    }
                }
            }
        };
        // (its output may say what only jay should read: root's and jay's group's, t10v on b35f41d)
        let lf = lg.join(format!("{ids}.log"));
        let _ = std::fs::remove_file(&lf);
        if let Ok(mut o) = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&lf) {
            let _ = std::os::unix::fs::chown(&lf, Some(0), Some(r.gid));
            let _ = std::fs::set_permissions(&lf, std::fs::Permissions::from_mode(0o640));
            let _ = std::io::Write::write_all(&mut o, &clean(&std::fs::read(&of).unwrap_or_default()));
        }
        let _ = std::fs::remove_dir_all(&dir);
        r.tell(&card, &format!("{ids} 跑了，{res}：{}（sha256 {}，jay 指紋簽的；輸出 {}）", String::from_utf8_lossy(&q.path), &q.sha[..16], lf.display()));
    }
    let bf = st.join("unsigned");
    if std::fs::read(&bf).unwrap_or_default() != bad.to_string().as_bytes() {
        let _ = std::fs::write(&bf, bad.to_string());
        if bad > 0 {
            let _ = append(&lg.join("rootd.log"), format!("{now} 略過 {bad} 行簽章對不上的（root-mac-，10 分鐘內）\n").as_bytes());
        }
    }
    0
}

pub fn main(a: &[B]) -> i32 {
    let a: Vec<&[u8]> = a.iter().map(|x| x.as_slice()).collect();
    #[cfg(unix)]
    {
        if let [b"read", f] = a[..] {
            return read_own(f);
        }
        if a.first().is_some_and(|x| *x == b"run" || *x == b"plist") {
            let (mut uid, mut gid, mut home) = (None, None, B::new());
            let mut i = 1;
            while i + 1 < a.len() {
                match a[i] {
                    b"--uid" => uid = digits(a[i + 1]).map(|x| x as u32),
                    b"--gid" => gid = digits(a[i + 1]).map(|x| x as u32),
                    b"--home" => home = a[i + 1].to_vec(),
                    _ => break,
                }
                i += 2;
            }
            if let (Some(uid), Some(gid), true, true) = (uid, gid, i == a.len(), home.starts_with(b"/") && home.len() > 1 && !home.ends_with(b"/")) {
                if uid == 0 {
                    put(true, "kit rootd：--uid 不能是 root\n".as_bytes());
                    return 2;
                }
                if a[0] == b"plist" {
                    put(false, &plist(uid, gid, &home));
                    return 0;
                }
                let Ok(me) = std::env::current_exe() else { return 1 };
                return run(&Run { uid, gid, home, me });
            }
        }
    }
    let _ = &a;
    put(true, format!("{USE}\n").as_bytes());
    2
}

#[cfg(test)]
mod tests {
    use super::*;
    const H: &[u8] = b"/Users/u";
    const M: &[u8] = b"host-studio";
    fn q(path: &[u8]) -> B {
        compose(path, b"echo hi\n", "裝 svc".as_bytes(), b"kit-1-rev.txt", "0123456789abcdef0123", b"host-studio")
    }
    #[test]
    fn composed_reads_back() {
        let got = parse(&q(b"/Users/u/.local/share/x/install"), H, M).unwrap();
        assert_eq!(got, Q { path: b"/Users/u/.local/share/x/install".to_vec(), sha: hex(&crate::sha::sha256(b"echo hi\n")), size: 8, lines: 1 });
    }
    #[test]
    fn not_whole_refused() {
        let t = q(b"/Users/u/x");
        // one more part, one less, the path elsewhere, a .. in it, an upper-case sha
        assert!(parse(&[&t[..], SEP.as_bytes(), b"x"].concat(), H, M).is_err());
        assert!(parse(&t[..t.len() - STOP.len() - SEP.len()], H, M).is_err());
        assert!(parse(&q(b"/etc/sudoers"), H, M).is_err());
        assert!(parse(&q(b"/Users/u/../root/x"), H, M).is_err());
        assert!(parse(&q(b"/Users/ux/x"), H, M).is_err());
        let up = String::from_utf8(t.clone()).unwrap().replace(&hex(&crate::sha::sha256(b"echo hi\n")), &hex(&crate::sha::sha256(b"echo hi\n")).to_uppercase());
        assert!(parse(up.as_bytes(), H, M).is_err());
    }
    #[test]
    fn this_machine_only() {
        let sh = "a".repeat(64);
        let t = |a: &str, b: &str| format!("要你簽：在 {a} 用 root 跑 x.sh（用途，agent 寫的：u）｜root-mac-run v2｜機器:{b}｜檔:/Users/u/x.sh｜sha256:{sh}｜大小:1｜行數:1｜審查:r sha256:0｜停用：sudo launchctl bootout system/dev.qt.rootd").into_bytes();
        let (air, st) = ("host-air", "host-studio");
        assert!(parse(&t(st, st), H, st.as_bytes()).is_ok());
        assert!(parse(&t(air, air), H, air.as_bytes()).is_ok());
        for (a, b, on) in [(air, air, st), (st, st, air), (air, st, st), (st, air, st), ("host-studio2", st, st), (st, "host-studio2", st), ("", "", "")] {
            assert_eq!(parse(&t(a, b), H, on.as_bytes()), Err("題目寫的不是這台"), "{a} / {b} on {on}");
        }
        let v1 = format!("要你簽：Mac 用 root 跑 x.sh（用途，agent 寫的：u）｜root-mac-run v1｜檔:/Users/u/x.sh｜sha256:{sh}｜大小:1｜行數:1｜審查:r sha256:0｜停用：sudo launchctl bootout system/dev.qt.rootd");
        assert_eq!(parse(v1.as_bytes(), H, M), Err("舊格式（v1）沒寫是哪一台，不跑：用新版 kit 重掛"));
        assert!(parse(String::from_utf8(t(st, st)).unwrap().replace("run v2", "run v1").as_bytes(), H, M).is_err());
    }
    #[test]
    fn lines_taken() {
        let l = |at: &str, id: &str, ans: &str, host: &str, sig: &str| format!("{at}\t{id}\tW\t{ans}\t{host}\tt1\ta\t781\t{sig}\tphone\tt1").into_bytes();
        let ok = line(&l("1000", "root-mac-x", "裝", "mac", "SIG"), 1100, b"mac").unwrap().unwrap();
        assert_eq!(ok.0, b"herdr-decision-v1\nroot-mac-x\n781\nW\n\xe8\xa3\x9d\n1000\nmac".to_vec());
        assert_eq!(line(&l("1000", "sec-x", "裝", "mac", "SIG"), 1100, b"mac").unwrap(), None, "not its prefix");
        assert_eq!(line(&l("1000", "root-mac-x", "裝", "mac", ""), 1100, b"mac").unwrap(), None, "unsigned");
        assert_eq!(line(&l("1000", "root-mac-x", "裝", "mac", "SIG"), 1601, b"mac").unwrap(), None, "too old");
        assert!(line(&l("1000", "root-mac-x", "裝", "mac", "SIG"), 900, b"mac").is_err(), "the future");
        assert!(line(&l("1000", "root-mac-x", "裝", "home", "SIG"), 1100, b"mac").is_err(), "another machine");
        assert!(line(&l("1000", "root-mac-x", "先不要", "mac", "SIG"), 1100, b"mac").is_err(), "not 裝");
        assert!(line(&l("1000", "root-mac-a/../../x", "裝", "mac", "SIG"), 1100, b"mac").is_err(), "a folder in its name");
    }
    #[test]
    fn plist_runs_it() {
        let p = String::from_utf8(plist(501, 20, b"/Users/u")).unwrap();
        assert!(p.contains("<string>dev.qt.rootd</string>"));
        assert!(p.contains("<string>/usr/local/libexec/qt-sec/rootd</string>\n    <string>rootd</string>\n    <string>run</string>\n    <string>--uid</string>\n    <string>501</string>\n    <string>--gid</string>\n    <string>20</string>\n    <string>--home</string>\n    <string>/Users/u</string>\n  </array>"));
        assert!(p.contains("<integer>30</integer>"));
    }
    #[test]
    fn output_cleaned() {
        assert_eq!(clean(b"a\x1b[31mb\tc\n"), b"a[31mb\tc\n".to_vec());
    }
}
