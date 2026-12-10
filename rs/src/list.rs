//! kit list --json from the last one (unix/kit's list_cached: $KIT_CONF/cache/list-<key>.json) when nothing it reads changed
//! since: what a screen like the Kit panel asks every few minutes. Anything else (not there, changed, --fields, words bash
//! says no to): exit 3 before a byte is written, and unix/kit works it out (cmd_list_json) and keeps it for the next time.
use crate::card::B;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn envb(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}

/// cksum: POSIX's CRC (the length after the bytes), and the length
pub fn cksum(d: &[u8]) -> (u32, usize) {
    fn step(c: u32, b: u8) -> u32 {
        let mut c = c ^ ((b as u32) << 24);
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
        c
    }
    let mut c = d.iter().fold(0u32, |c, &b| step(c, b));
    let mut n = d.len();
    while n > 0 {
        c = step(c, (n & 0xff) as u8);
        n >>= 8;
    }
    (!c, d.len())
}

fn mtime(m: &std::fs::Metadata) -> (i64, i64) {
    (m.mtime(), m.mtime_nsec())
}
/// find P \( -name .git -o -name node_modules \) -prune -o -newer F -print | head -n 1 : any
fn newer_in(p: &Path, t: (i64, i64)) -> bool {
    if p.file_name().is_some_and(|n| n == ".git" || n == "node_modules") {
        return false;
    }
    let Ok(m) = std::fs::symlink_metadata(p) else { return false };
    if mtime(&m) > t {
        return true;
    }
    m.is_dir() && std::fs::read_dir(p).is_ok_and(|r| r.filter_map(|e| e.ok()).any(|e| newer_in(&e.path(), t)))
}

/// list_cached's hit: the cached bytes; None: bash works it out
fn hit(conf: &Path, here: &[B; 3], now: i64) -> Option<B> {
    let machine = conf.join("machine.yaml");
    if !machine.is_file() {
        return None; // (need_init: bash says it)
    }
    // the key: --dir, --pid, --tool, PATH, HOME, CLAUDE_CONFIG_DIR, the AGENTKIT_ and KIT_ variables (env | grep | sort),
    // as bash has them (KIT_RS_SH: what unix/kit gives kit-rs only)
    let mut k = cat(&[&here[0], b"|", &here[1], b"|", &here[2], b"|", &envb("PATH"), b"|", &envb("HOME"), b"|", &envb("CLAUDE_CONFIG_DIR"), b"\n"]);
    let mut ev: Vec<B> = Vec::new();
    for (n, v) in std::env::vars_os() {
        if n == "KIT_RS_SH" {
            continue;
        }
        let l = cat(&[n.as_encoded_bytes(), b"=", v.as_encoded_bytes()]);
        ev.extend(l.split(|&c| c == b'\n').filter(|x| x.starts_with(b"KIT_") || x.starts_with(b"AGENTKIT_")).map(|x| x.to_vec()));
    }
    ev.sort();
    for l in ev {
        k.extend_from_slice(&l);
        k.push(b'\n');
    }
    let f = conf.join(format!("cache/list-{}.json", cksum(&k).0));
    let unsent = conf.join("unsent.tsv");
    let mut h = B::new();
    for p in [conf.join("state.tsv"), machine, conf.join("blocked.tsv"), unsent.clone()] {
        h.extend(std::fs::read(p).unwrap_or_default());
    }
    let (c, n) = cksum(&h);
    let fw = PathBuf::from(format!("{}.watch", f.display()));
    let watch = std::fs::read(&fw).ok()?;
    let mut wl = watch.split(|&c| c == b'\n');
    if wl.next()? != format!("{c} {n}").as_bytes() {
        return None;
    }
    let fm = std::fs::metadata(&f).ok().filter(|m| m.len() > 0)?;
    // find F -mmin -60 (BSD find: the minutes rounded up)
    if now - fm.mtime() >= 3540 {
        return None;
    }
    let t = mtime(&fm);
    for l in wl {
        let (kind, p) = match l {
            [b'r', b' ', p @ ..] => (b'r', p),
            [b'0', b' ', p @ ..] => (b'0', p),
            _ => continue,
        };
        let p = bp(p);
        if !p.exists() {
            continue;
        }
        let new = if kind == b'0' { std::fs::symlink_metadata(&p).is_ok_and(|m| mtime(&m) > t) } else { newer_in(&p, t) };
        if new {
            return None;
        }
    }
    let out = std::fs::read(&f).ok()?;
    if std::fs::metadata(&unsent).is_ok_and(|m| m.len() > 0) {
        unsent_step(&unsent, now * 1000)?;
    }
    Some(out)
}

/// unsent_step NOW_MS OLD OLD (the hit's): the sources not sent reminded when due (hc doc set notice.kit-unsent), unsent.tsv
/// written when that changed it; None (nothing done): a line bash would read in its own way
fn unsent_step(f: &Path, now: i64) -> Option<()> {
    let mut old = std::fs::read(f).ok()?;
    while old.last() == Some(&b'\n') {
        old.pop();
    }
    let tabs = |s: &[u8]| -> B {
        let a = s.iter().position(|&c| c != b'\t').unwrap_or(s.len());
        let e = s.iter().rposition(|&c| c != b'\t').map_or(a, |i| i + 1);
        s[a..e.max(a)].to_vec()
    };
    let field = |s: &[u8]| -> (B, B) {
        let i = s.iter().position(|&c| c == b'\t').unwrap_or(s.len());
        (s[..i].to_vec(), tabs(&s[i..]))
    };
    let num = |s: &[u8]| -> Option<i64> { (!s.is_empty() && s.iter().all(u8::is_ascii_digit)).then(|| std::str::from_utf8(s).ok()?.parse().ok())? };
    let hc = crate::sh::in_path("hc");
    let mut out = B::new();
    let mut rows = Vec::new();
    for l in old.split(|&c| c == b'\n') {
        let (n, r) = field(&tabs(l));
        if n.is_empty() {
            continue;
        }
        let (since, until) = field(&r);
        rows.push((n, num(&since)?, num(&until)?));
    }
    for (n, since, mut until) in rows {
        if now - since >= 1_800_000 && now >= until {
            if let Some(hc) = &hc {
                let m = (now - since) / 60000;
                let id = crate::sh::json_s(format!("{}:{since}", String::from_utf8_lossy(&n)).as_bytes());
                let body = crate::sh::json_s(&cat(&[&n, format!(" 有改動 {m} 分鐘還沒送出：其他機器拿不到（kit push --to ").as_bytes(), &n, "）".as_bytes()]));
                let j = cat(&[b"{\"id\":", &id, ",\"title\":\"Kit 來源還沒送出\",\"body\":".as_bytes(), &body, b"}"]);
                let ok = Command::new(hc).args(["doc", "set", "notice.kit-unsent", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok_and(|mut c| {
                    use std::io::Write;
                    if let Some(mut i) = c.stdin.take() {
                        let _ = i.write_all(&j);
                    }
                    c.wait().is_ok_and(|s| s.success())
                });
                if ok {
                    until = now + 7_200_000;
                }
            }
        }
        out.extend_from_slice(&cat(&[&n, format!("\t{since}\t{until}\n").as_bytes()]));
    }
    let was = if old.is_empty() { B::new() } else { cat(&[&old, b"\n"]) };
    if out != was {
        if out.is_empty() {
            let _ = std::fs::remove_file(f);
        } else {
            let t = PathBuf::from(format!("{}.{}", f.display(), std::process::id()));
            if std::fs::write(&t, &out).and_then(|_| std::fs::rename(&t, f)).is_err() {
                let _ = std::fs::remove_file(&t);
            }
        }
    }
    Some(())
}

/// kit-rs list --json [--dir D] [--pid N] [--tool T]: the cached one, printed; 3: bash's
pub fn main(a: &[B]) -> i32 {
    let no = || crate::task_w::fallback("list-json");
    if a.first().map(|x| x.as_slice()) != Some(b"--json") {
        return no();
    }
    let mut here: [B; 3] = Default::default();
    let mut i = 1;
    while i < a.len() {
        let v = a.get(i + 1).cloned();
        let Some(v) = v else { return no() };
        match a[i].as_slice() {
            b"--dir" => {
                here[0] = v.clone();
                if bp(&v).is_dir() {
                    let cdpath = !envb("CDPATH").is_empty() && !v.starts_with(b"/") && !v.starts_with(b".");
                    if cdpath {
                        return no(); // (bash's cd looks in CDPATH)
                    }
                    here[0] = crate::check::real_dir(&v).unwrap_or_default();
                }
            }
            b"--pid" if !v.is_empty() && v.iter().all(u8::is_ascii_digit) => here[1] = v,
            b"--tool" => here[2] = v,
            _ => return no(), // (--fields, and words bash says no to)
        }
        i += 2;
    }
    let k = crate::Kit::from_env();
    match hit(&k.conf, &here, k.now as i64) {
        Some(o) => {
            use std::io::Write;
            let mut so = std::io::stdout().lock();
            let _ = so.write_all(&o).and_then(|_| so.flush());
            0
        }
        None => no(),
    }
}

#[cfg(test)]
mod t {
    #[test]
    fn cksum_as_posix() {
        assert_eq!(super::cksum(b"abc"), (1219131554, 3));
        assert_eq!(super::cksum(b""), (4294967295, 0));
        assert_eq!(super::cksum(b"hello world\n"), (3733384285, 12));
    }
}
