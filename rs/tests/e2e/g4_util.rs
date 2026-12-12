//! What the rs-* sections that compare kit-rs with bash's kept output share (tests/lib.sh's gold, gold_pl, gtree, gold_commits,
//! and the sections' own state listings: ls -ld's mode, cksum): a section takes it in with  #[path = "../g4_util.rs"] mod util;
#![allow(dead_code)]
use crate::ctx::Ctx;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// PATH's text as a String (these sections' paths are UTF-8)
pub fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

/// ARGV in the section's environment with ENV more (env's words: K=V, -u K, -i), run in CWD, stdin from IN (none: /dev/null),
/// stdout and stderr to the files O and E (umask 022 as lib.sh's gold sections): its exit code (a signal: 128 + it, as sh says)
pub fn run_in(c: &Ctx, cwd: &Path, env: &[String], argv: &[String], input: Option<&Path>, o: &Path, e: &Path) -> i32 {
    let (cw, os, es) = (s(cwd), s(o), s(e));
    let i = input.map(s).unwrap_or_else(|| "/dev/null".into());
    let mut a: Vec<&str> = vec!["-c", "umask 022; cd \"$1\" || exit 99; o=$2 e=$3 i=$4; shift 4; \"$@\" < \"$i\" > \"$o\" 2> \"$e\"", "sh", &cw, &os, &es, &i, "env"];
    a.extend(env.iter().map(|x| x.as_str()));
    a.extend(argv.iter().map(|x| x.as_str()));
    c.run("sh", &a).rc
}

/// a file's bytes (none: empty)
pub fn bytes(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap_or_default()
}

/// POSIX cksum of D: "CRC SIZE"
pub fn cksum(d: &[u8]) -> String {
    let mut t = [0u32; 256];
    for (i, x) in t.iter_mut().enumerate() {
        let mut c = (i as u32) << 24;
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
        *x = c;
    }
    let mut crc = 0u32;
    let mut add = |b: u8| crc = (crc << 8) ^ t[(((crc >> 24) as u8) ^ b) as usize];
    d.iter().for_each(|&b| add(b));
    let mut n = d.len();
    while n > 0 {
        add((n & 0xff) as u8);
        n >>= 8;
    }
    format!("{} {}", !crc, d.len())
}

/// ls -ld P | cut -c1-10 (a link: its own)
#[cfg(unix)]
pub fn mode(p: &Path) -> String {
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    let Ok(m) = std::fs::symlink_metadata(p) else { return String::new() };
    let ft = m.file_type();
    let k = if ft.is_dir() { 'd' } else if ft.is_symlink() { 'l' } else if ft.is_fifo() { 'p' } else if ft.is_socket() { 's' } else if ft.is_char_device() { 'c' } else if ft.is_block_device() { 'b' } else { '-' };
    let b = m.permissions().mode();
    let mut o = String::from(k);
    for (i, sp) in [(6, 0o4000), (3, 0o2000), (0, 0o1000)] {
        let (r, w, x) = (b >> (i + 2) & 1, b >> (i + 1) & 1, b >> i & 1);
        o.push(if r == 1 { 'r' } else { '-' });
        o.push(if w == 1 { 'w' } else { '-' });
        let st = b & sp != 0;
        o.push(match (x == 1, st, i) {
            (true, true, 0) => 't',
            (false, true, 0) => 'T',
            (true, true, _) => 's',
            (false, true, _) => 'S',
            (true, false, _) => 'x',
            _ => '-',
        });
    }
    o
}
#[cfg(not(unix))]
pub fn mode(_: &Path) -> String {
    String::new()
}

/// find DIR -print | LC_ALL=C sort, relative ("." and "./x"; links not followed)
pub fn find(d: &Path) -> Vec<String> {
    fn walk(d: &Path, rel: &str, v: &mut Vec<String>) {
        let mut es: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().collect();
        es.sort_by_key(|e| e.file_name());
        for e in es {
            let r = format!("{rel}/{}", e.file_name().to_string_lossy());
            v.push(r.clone());
            if std::fs::symlink_metadata(e.path()).is_ok_and(|m| m.is_dir()) {
                walk(&e.path(), &r, v);
            }
        }
    }
    let mut v = vec![".".to_string()];
    if std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) {
        walk(d, ".", &mut v);
    } else if std::fs::symlink_metadata(d).is_err() {
        return vec![];
    }
    v.sort();
    v
}

/// a file (not a link) there: [ -f P ] && [ ! -L P ]
pub fn plain_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

/// ls -A DIR (names, LC_ALL=C order: ls sorts by the locale, the CI's C.UTF-8 is by bytes)
pub fn ls_a(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// chmod -R u+rwx P (what a case left unwritable, before it is taken away)
#[cfg(unix)]
pub fn chmod_u(p: &Path, bits: u32) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(m) = std::fs::symlink_metadata(p) else { return };
    if m.file_type().is_symlink() {
        return;
    }
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m.permissions().mode() | bits));
    if m.is_dir() {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            chmod_u(&e.path(), bits);
        }
    }
}
#[cfg(not(unix))]
pub fn chmod_u(_: &Path, _: u32) {}

#[cfg(unix)]
pub fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
pub fn chmod(_: &Path, _: u32) {}

/// rm -rf P (its unwritable folders made writable first)
pub fn rm_rf(p: &Path) {
    chmod_u(p, 0o700);
    let _ = std::fs::remove_dir_all(p);
    let _ = std::fs::remove_file(p);
}

/// cp -R FROM TO (cp -Rp: modes kept, as std::fs::copy does; links copied as links)
pub fn cp_r(from: &Path, to: &Path) {
    let Ok(m) = std::fs::symlink_metadata(from) else { return };
    if m.file_type().is_symlink() {
        if let Ok(t) = std::fs::read_link(from) {
            #[cfg(unix)]
            let _ = std::os::unix::fs::symlink(t, to);
        }
    } else if m.is_dir() {
        let _ = std::fs::create_dir_all(to);
        for e in std::fs::read_dir(from).into_iter().flatten().flatten() {
            cp_r(&e.path(), &to.join(e.file_name()));
        }
        let _ = std::fs::set_permissions(to, m.permissions());
    } else {
        let _ = std::fs::copy(from, to);
    }
}

/// ln -s TARGET LINK
pub fn ln_s(target: impl AsRef<Path>, link: &Path) {
    #[cfg(unix)]
    let _ = std::os::unix::fs::symlink(target, link);
}

// ---------- tests/lib.sh's gold (#357): bash's side of a comparison, kept in tests/gold/<section>/<OS>.txt ----------

/// The kept output of bash in a section: its steps (TAG.N), read back with this run's values for @NAME@ (GSUB)
pub struct Gold {
    kept: HashMap<String, Vec<u8>>,
    n: HashMap<String, usize>,
    pub sub: Vec<(String, String)>,
    /// where it came from (none here: this OS has no gold)
    pub file: Option<PathBuf>,
}

impl Gold {
    /// SECTION's gold for this OS (tests/gold/<section>/Linux.txt; Darwin.txt…), its GSUB: KIT, T, TB, H, U, VER
    pub fn new(c: &Ctx, section: &str) -> Gold {
        let os = if cfg!(target_os = "linux") { "Linux" } else if cfg!(target_os = "macos") { "Darwin" } else { "Windows" };
        let f = c.repo().join("tests/gold").join(section).join(format!("{os}.txt"));
        let kept = std::fs::read(&f).ok().map(|b| unpack(&b));
        let cmd = |p: &str, a: &[&str]| c.run(p, a).text().trim_end().to_string();
        let t = s(&c.dir());
        let mut sub = vec![("KIT".to_string(), s(&c.repo())), ("T".into(), t.clone()), ("TB".into(), t.rsplit('/').next().unwrap_or("").to_string())];
        sub.push(("H".into(), cmd("sh", &["-c", "hostname -s 2>/dev/null || uname -n"])));
        sub.push(("U".into(), cmd("id", &["-un"])));
        sub.push(("VER".into(), c.read(&c.repo().join("VERSION")).trim_end_matches('\n').to_string()));
        Gold { file: kept.as_ref().map(|_| f), kept: kept.unwrap_or_default(), n: HashMap::new(), sub }
    }
    /// GSUB+=(NAME VALUE)
    pub fn add(&mut self, name: &str, v: &str) {
        self.sub.push((name.into(), v.into()));
    }
    /// gold @TAG: bash's output of TAG's next step, this run's values put back (none kept: a line saying so)
    pub fn next(&mut self, tag: &str) -> Vec<u8> {
        let n = self.n.entry(tag.into()).or_insert(0);
        *n += 1;
        let k = format!("{tag}.{n}");
        match self.kept.get(&k) {
            Some(x) => self.den(x),
            None => format!("(no gold {k}: KIT_GOLD=update makes it)\n").into_bytes(),
        }
    }
    /// gold_pl den: @NAME@ as its value, in GSUB's order
    pub fn den(&self, x: &[u8]) -> Vec<u8> {
        let mut x = x.to_vec();
        for (n, v) in &self.sub {
            if !v.is_empty() {
                x = replace(&x, format!("@{n}@").as_bytes(), v.as_bytes());
            }
        }
        x
    }
    /// gold_pl norm: each GSUB value as @NAME@ (H: not after a letter, digit, . / -, not before a letter, digit, . -; U, VER,
    /// PID: not after or before a letter, digit, . -; the rest anywhere)
    pub fn norm(&self, x: &[u8]) -> Vec<u8> {
        let mut x = x.to_vec();
        for (n, v) in &self.sub {
            if v.is_empty() {
                continue;
            }
            let w = |c: u8| c.is_ascii_alphanumeric() || c == b'.' || c == b'-';
            let (before, after): (Option<&dyn Fn(u8) -> bool>, Option<&dyn Fn(u8) -> bool>) = match n.as_str() {
                "H" => (Some(&|c| w(c) || c == b'/'), Some(&w)),
                "U" | "VER" | "PID" => (Some(&w), Some(&w)),
                _ => (None, None),
            };
            let (v, to) = (v.as_bytes(), format!("@{n}@").into_bytes());
            let mut o = Vec::with_capacity(x.len());
            let mut i = 0;
            while i < x.len() {
                if x[i..].starts_with(v)
                    && before.is_none_or(|f| i == 0 || !f(x[i - 1]))
                    && after.is_none_or(|f| i + v.len() >= x.len() || !f(x[i + v.len()]))
                {
                    o.extend_from_slice(&to);
                    i += v.len();
                } else {
                    o.push(x[i]);
                    i += 1;
                }
            }
            x = o;
        }
        x
    }
    /// gold_pl tree DIR (gtree): a line each, in name order: "d NAME", "f NAME <sha256 of its bytes normalized>", "x NAME"
    /// (links followed to say what it is, not gone into)
    pub fn tree(&self, d: &Path) -> String {
        let mut v: Vec<String> = find(d).into_iter().filter(|x| x != ".").map(|x| x[2..].to_string()).collect();
        v.sort();
        let mut o = String::new();
        for f in v {
            let p = d.join(&f);
            match std::fs::metadata(&p) {
                Ok(m) if m.is_dir() => o += &format!("d {f}\n"),
                Ok(m) if m.is_file() => match std::fs::read(&p) {
                    Ok(b) => o += &format!("f {f} {}\n", hex(&kit_rs::sha::sha256(&self.norm(&b)))),
                    Err(_) => o += &format!("x {f}\n"),
                },
                _ => o += &format!("x {f}\n"),
            }
        }
        o
    }
    /// gold_commits REPO...: their commits (HEAD and refs, first parents) as @Cn@, the first 12 as @CSn@, in that order
    pub fn commits(&mut self, c: &Ctx, repos: &[PathBuf]) {
        let mut seen = std::collections::HashSet::new();
        let mut cs = vec![];
        for r in repos {
            if !r.join(".git").exists() && !r.join("HEAD").is_file() {
                continue;
            }
            let rs = s(r);
            let refs = c.run("git", &["-C", &rs, "for-each-ref", "--format=%(refname)"]);
            let mut a = vec!["-C", &rs, "rev-list", "--first-parent", "HEAD"];
            let rl: Vec<String> = refs.lines().map(String::from).collect();
            a.extend(rl.iter().map(|x| x.as_str()));
            for x in c.run("git", &a).lines() {
                if x.len() == 40 && seen.insert(x.to_string()) {
                    cs.push(x.to_string());
                }
            }
        }
        for (i, x) in cs.iter().enumerate() {
            self.add(&format!("C{}", i + 1), x);
        }
        for (i, x) in cs.iter().enumerate() {
            self.add(&format!("CS{}", i + 1), &x[..12]);
        }
    }
}

pub fn hex(h: &[u8]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
}

/// every FROM in X as TO
pub fn replace(x: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    if from.is_empty() {
        return x.to_vec();
    }
    let mut o = Vec::with_capacity(x.len());
    let mut i = 0;
    while i < x.len() {
        if x[i..].starts_with(from) {
            o.extend_from_slice(to);
            i += from.len();
        } else {
            o.push(x[i]);
            i += 1;
        }
    }
    o
}

/// gold_pl unpack: "@@gold NAME BYTES" and BYTES of text (\xHH: a byte) after each
fn unpack(b: &[u8]) -> HashMap<String, Vec<u8>> {
    let mut m = HashMap::new();
    let mut i = 0;
    while b[i..].starts_with(b"@@gold ") {
        let Some(nl) = b[i..].iter().position(|&c| c == b'\n') else { break };
        let h = String::from_utf8_lossy(&b[i + 7..i + nl]).into_owned();
        let Some((name, len)) = h.split_once(' ') else { break };
        let Ok(len) = len.parse::<usize>() else { break };
        let st = i + nl + 1;
        let Some(raw) = b.get(st..st + len) else { break };
        let mut c = Vec::with_capacity(len);
        let mut j = 0;
        while j < raw.len() {
            if raw[j] == b'\\' && raw.get(j + 1) == Some(&b'x') && j + 4 <= raw.len() {
                if let Ok(v) = u8::from_str_radix(&String::from_utf8_lossy(&raw[j + 2..j + 4]), 16) {
                    c.push(v);
                    j += 4;
                    continue;
                }
            }
            c.push(raw[j]);
            j += 1;
        }
        m.insert(name.to_string(), c);
        i = st + len + 1;
        if i >= b.len() {
            break;
        }
    }
    m
}

/// the first lines where A and B differ, for a failed step (diff's view, cut)
pub fn first_diff(a: &[u8], b: &[u8]) -> String {
    let (a, b) = (String::from_utf8_lossy(a), String::from_utf8_lossy(b));
    let (al, bl): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    let i = al.iter().zip(&bl).position(|(x, y)| x != y).unwrap_or(al.len().min(bl.len()));
    let mut o = format!("line {}:\n", i + 1);
    for l in al.iter().skip(i).take(6) {
        o += &format!("< {l}\n");
    }
    for l in bl.iter().skip(i).take(6) {
        o += &format!("> {l}\n");
    }
    o
}

/// umask 022 for this process (the gold's modes; lib.sh's gold sections set it before anything is written)
pub fn umask022() {
    #[cfg(target_os = "linux")]
    {
        extern "C" {
            fn umask(m: u32) -> u32;
        }
        unsafe { umask(0o022) };
    }
}

/// what the runner wrote before umask022 (Ctx's fixture sources and the user's own files, under the runner's umask): as if
/// written under 022 (no group or other write), as lib.sh's were
#[cfg(unix)]
pub fn as_umask022(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(m) = std::fs::symlink_metadata(p) else { return };
    if m.file_type().is_symlink() {
        return;
    }
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m.permissions().mode() & !0o022));
    if m.is_dir() {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            as_umask022(&e.path());
        }
    }
}
#[cfg(not(unix))]
pub fn as_umask022(_: &Path) {}
