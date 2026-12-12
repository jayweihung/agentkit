//! What g4's rs-* sections (rs-upd, rs-uni, rs-addrm, rs-run, rs-src, rs-push, rs-hooks, rs-notab, rs-win) share on top of
//! rs_gold.rs (lib.sh's gold, the state lists' modes and cksum: one copy for all the rs-* sections): programs run through sh
//! with env's words, the old sections' small shell idioms. A section takes it in with  #[path = "../g4_util.rs"] mod util;
#![allow(dead_code)]
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};
#[path = "rs_gold.rs"]
pub mod g;
pub use g::{chmod, cksum, cp_r, ln_s, ls_mode as mode, rep as replace, rm_rf, s, sha256_hex, umask022};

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

/// a file's bytes (none: empty)
pub fn bytes(p: &Path) -> Vec<u8> {
    g::rd(p)
}

/// find DIR -print | LC_ALL=C sort, relative ("." and "./x"; links not followed); DIR not there: nothing
pub fn find(d: &Path) -> Vec<String> {
    if std::fs::symlink_metadata(d).is_ok_and(|m| m.is_dir()) { g::find_sorted(d) } else { vec![] }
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

/// ls -A DIR's names, in byte order
pub fn ls_a(d: &Path) -> Vec<String> {
    g::ls(d, true).lines().map(String::from).collect()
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

/// rs_gold's Gold (lib.sh's gold), with where it came from and GSUB's additions by name
pub struct Gold {
    g: Option<g::Gold>,
    /// where it came from (none: this OS has no gold)
    pub file: Option<PathBuf>,
}
impl std::ops::Deref for Gold {
    type Target = g::Gold;
    fn deref(&self) -> &g::Gold {
        self.g.as_ref().expect("no gold here (Gold.file is None)")
    }
}
impl std::ops::DerefMut for Gold {
    fn deref_mut(&mut self) -> &mut g::Gold {
        self.g.as_mut().expect("no gold here (Gold.file is None)")
    }
}
impl Gold {
    /// SECTION's gold for this OS (tests/gold/<section>/Linux.txt…)
    pub fn new(c: &Ctx, section: &str) -> Gold {
        let g = g::Gold::load(c, section);
        let os = if cfg!(target_os = "linux") { "Linux" } else if cfg!(target_os = "macos") { "Darwin" } else { "Windows" };
        Gold { file: g.as_ref().map(|_| c.repo().join("tests/gold").join(section).join(format!("{os}.txt"))), g }
    }
    /// GSUB+=(NAME VALUE)
    pub fn add(&mut self, name: &str, v: &str) {
        self.subs.push((name.into(), v.into()));
    }
    /// gold_pl norm
    pub fn norm(&self, x: &[u8]) -> Vec<u8> {
        self.nm(x)
    }
    /// gold_commits REPO...: added to GSUB
    pub fn commits(&mut self, c: &Ctx, repos: &[PathBuf]) {
        let v = g::gold_commits(c, &[], repos);
        self.subs.extend(v);
    }
}

pub fn hex(h: &[u8]) -> String {
    h.iter().map(|b| format!("{b:02x}")).collect()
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
