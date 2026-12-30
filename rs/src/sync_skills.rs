//! kit sync's skills (unix/kit's skills_plan and sync_skills DIR STATEKIND, names on stdin): each wanted skill's folder
//! copied into DIR as the plan says (add, update, same, held, missing, foreign, takeover, modified, replace, remove, keep,
//! drop), a hand-edited copy backed up first (backup_skill), the packages kit installed linked in (link_deps), state.tsv
//! as bash writes it. The plan is worked out before anything is said or written; the names as bash's for n in $names takes
//! them (split, globbed), machine.yaml's errors not said (find_item 2>/dev/null). Copying and Python's caches go through cp,
//! find and chmod as bash's do; a skills folder kit cannot make: mkdir's and cp's own words, as bash's.
use crate::card::B;
use crate::check::Ck;
use crate::items::State;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type R<T> = Result<T, &'static str>;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn pb(p: &Path) -> B {
    p.as_os_str().as_encoded_bytes().to_vec()
}
fn is_dir(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_dir())
}
#[cfg(unix)]
extern "C" {
    fn access(p: *const std::ffi::c_char, m: i32) -> i32;
}
/// a folder this user can write in (access W_OK)
#[cfg(unix)]
pub(crate) fn writable(d: &[u8]) -> bool {
    std::ffi::CString::new(d.to_vec()).is_ok_and(|c| unsafe { access(c.as_ptr(), 2) } == 0)
}
/// a folder this user can write in (Windows: no access(), and a folder's read-only attribute does not stop a write in it
/// (its ACL does): a file made there and taken away again)
#[cfg(not(unix))]
pub(crate) fn writable(d: &[u8]) -> bool {
    let f = bp(d).join(format!(".kit-w{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.subsec_nanos())));
    let ok = crate::nf::OpenOptions::new().write(true).create_new(true).open(&f).is_ok();
    if ok {
        let _ = crate::nf::remove_file(&f);
    }
    ok
}

/// dir_hash DIR : cksum of "./FILE CRC LEN" lines (find -type f, not .DS_Store nor Python's caches, sorted bytewise);
/// Windows: kit.ps1's Dir-Hash (its state.tsv has those)
pub fn dir_hash(d: &Path) -> B {
    if cfg!(windows) {
        return ps_dir_hash(d).unwrap_or_else(|| crate::sha::hash16(b"").into_bytes());
    }
    fn walk(d: &Path, rel: &[u8], out: &mut Vec<B>) {
        let Ok(rd) = crate::nf::read_dir(d) else { return };
        for e in rd.flatten() {
            let Ok(t) = e.file_type() else { continue };
            let name = e.file_name().into_encoded_bytes();
            let r = cat(&[rel, b"/", &name]);
            if t.is_dir() {
                walk(&e.path(), &r, out);
            } else if t.is_file() && name != b".DS_Store" {
                out.push(r);
            }
        }
    }
    fn cache(p: &[u8]) -> bool {
        p.ends_with(b".pyc") || p.ends_with(b".pyo") || p.split(|&c| c == b'/').any(|x| x == b"__pycache__")
    }
    let mut fs = Vec::new();
    if is_dir(d) {
        walk(d, b".", &mut fs);
    }
    fs.retain(|f| !cache(f));
    fs.sort();
    let mut all = B::new();
    for f in fs {
        let p = d.join(bp(&f[2..]));
        let data = crate::nf::read(&p).unwrap_or_default();
        let (c, n) = crate::list::cksum(&data);
        all.extend_from_slice(&cat(&[&f, b" ", c.to_string().as_bytes(), b" ", n.to_string().as_bytes(), b"\n"]));
    }
    crate::list::cksum(&all).0.to_string().into_bytes()
}

/// kit.ps1's Dir-Hash: Text-Hash of "path SHA-256" lines (the path with /, the SHA-256 as BitConverter writes it), sorted, each
/// file but in a link (a reparse point), a Python cache, .DS_Store or a folder with kit's .kit-copy in it; none: one unreadable
pub fn ps_dir_hash(d: &Path) -> Option<B> {
    use crate::sha::{dashed, hash16, sha256};
    let mut lines: Vec<String> = Vec::new();
    let mut stack = vec![d.to_path_buf()];
    while let Some(x) = stack.pop() {
        for e in crate::nf::read_dir(&x).ok()?.flatten() {
            let m = std::fs::symlink_metadata(e.path()).ok()?;
            let n = e.file_name().to_string_lossy().into_owned();
            if m.file_type().is_symlink() || reparse(&m) || crate::os::is_cache(n.as_bytes()) {
                continue;
            }
            if m.is_dir() {
                if !e.path().join(".kit-copy").is_file() {
                    stack.push(e.path());
                }
                continue;
            }
            if n == ".DS_Store" {
                continue;
            }
            let rel = e.path().strip_prefix(d).ok()?.to_string_lossy().replace('\\', "/");
            lines.push(format!("{rel} {}", dashed(&sha256(&crate::nf::read(e.path()).ok()?))));
        }
    }
    lines.sort();
    Some(hash16(lines.join("\n").as_bytes()).into_bytes())
}
#[cfg(windows)]
fn reparse(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x400 != 0
}
#[cfg(unix)]
fn reparse(_: &std::fs::Metadata) -> bool {
    false
}

/// skills_plan's rows: (ACTION, NAME, SUM, SOURCE)
pub(crate) fn plan(ck: &mut Ck, st: &State, dir: &[u8], kind: &[u8], names: &[B], lines: &[B]) -> R<Vec<(&'static str, B, B, B)>> {
    let (only, all, force) = (env("ONLY"), env("ALL"), !env("FORCE").is_empty());
    let mut rows = Vec::new();
    for n in names {
        let p = ck.find_item(b"skill", n)?;
        ck.err.clear(); // (p=$(find_item skill "$n" 2>/dev/null): machine.yaml's errors not said)
        let Some(p) = p else {
            rows.push(("missing", n.clone(), B::new(), B::new()));
            continue;
        };
        let dst = bp(&crate::sh::join(dir, n));
        let old = st.get(kind, n);
        let takes = if !only.is_empty() { only == cat(&[b"skill:", n]) } else { !all.is_empty() && st.get(b"held", &cat(&[b"skill:", n])).is_empty() };
        if !old.is_empty() && is_dir(&dst) && !takes {
            rows.push(("held", n.clone(), old, B::new()));
            continue;
        }
        let p = p[..p.iter().rposition(|&c| c == b'/').unwrap_or(0)].to_vec();
        let h = dir_hash(&bp(&p));
        if dst.exists() && old.is_empty() {
            let tracked = Command::new("git").arg("-C").arg(&dst).arg("ls-files").stdin(Stdio::null()).stderr(Stdio::null()).output().is_ok_and(|o| o.stdout.first().is_some_and(|&c| c != b'\n'));
            rows.push(if tracked { ("foreign", n.clone(), B::new(), B::new()) } else { ("takeover", n.clone(), h, p) });
            continue;
        }
        if !old.is_empty() && is_dir(&dst) {
            let cur = dir_hash(&dst);
            if cur != old && cur != h {
                rows.push(if force { ("replace", n.clone(), cat(&[&cur, b" ", &h]), p) } else { ("modified", n.clone(), cur, B::new()) });
                continue;
            }
        }
        let act = if h == old && is_dir(&dst) {
            "same"
        } else if !old.is_empty() && is_dir(&dst) {
            "update"
        } else {
            "add"
        };
        rows.push((act, n.clone(), h, p));
    }
    for n in crate::check::bash_words(&st.list(kind).join(&b'\n')) {
        if lines.contains(&n) {
            continue;
        }
        let dst = bp(&crate::sh::join(dir, &n));
        let old = st.get(kind, &n);
        let cur = is_dir(&dst).then(|| dir_hash(&dst)).filter(|c| *c != old);
        rows.push(match cur {
            Some(c) => (if force { "drop" } else { "keep" }, n, c, B::new()),
            None => ("remove", n, old, B::new()),
        });
    }
    Ok(rows)
}

use crate::os::rm_rf;
fn ok(c: &mut Command) -> bool {
    c.stdin(Stdio::null()).status().is_ok_and(|s| s.success())
}
/// backup_skill DST NAME : the copy moved to kit's backups; where
fn backup(conf: &Path, dst: &Path, n: &[u8]) -> Option<PathBuf> {
    let d = conf.join("backups").join("skills"); // (Windows: backups\skills, as kit.ps1 says it)
    let t = crate::sh::date(&["+%Y%m%d-%H%M%S"]).unwrap_or_default();
    let t = t.trim_end();
    let base = cat(&[n, b"-", t.as_bytes()]);
    let mut b = d.join(bp(&base));
    let mut i = 1;
    while std::fs::symlink_metadata(&b).is_ok() {
        b = d.join(bp(&cat(&[&base, b"-", i.to_string().as_bytes()])));
        i += 1;
    }
    for x in ["node_modules", ".venv"] {
        let l = dst.join(x);
        if std::fs::symlink_metadata(&l).is_ok_and(|m| m.file_type().is_symlink()) {
            let _ = crate::nf::remove_file(&l);
        }
    }
    (crate::nf::create_dir_all(&d).is_ok() && crate::os::mv(dst, &b)).then_some(b)
}
/// link_deps NAME DST : the packages kit installed for the skill, linked into its copy
pub(crate) fn link_deps(conf: &Path, n: &[u8], dst: &Path) {
    let same = |a: &Path, b: &Path| matches!((crate::nf::read(a), crate::nf::read(b)), (Ok(x), Ok(y)) if x == y);
    let free = |l: &Path| !(l.exists() && !std::fs::symlink_metadata(l).is_ok_and(|m| m.file_type().is_symlink()));
    let link = |to: &Path, l: &Path| {
        if std::fs::symlink_metadata(l).is_ok_and(|m| m.file_type().is_symlink()) {
            let _ = crate::nf::remove_file(l);
        }
        let _ = crate::os::symlink(to, l);
    };
    let s = conf.join("deps").join(bp(n));
    let fresh = is_dir(&s.join("node_modules"))
        && same(&dst.join("package.json"), &s.join(".kit-src/package.json"))
        && if dst.join("package-lock.json").is_file() { same(&dst.join("package-lock.json"), &s.join(".kit-src/package-lock.json")) } else { !s.join(".kit-src/package-lock.json").is_file() };
    if cfg!(windows) && dst.join("package.json").is_file() && fresh {
        copy_deps(&dst.join("node_modules"), &s.join("node_modules"));
    } else if dst.join("package.json").is_file() && fresh && free(&dst.join("node_modules")) {
        link(&s.join("node_modules"), &dst.join("node_modules"));
    }
    let s = conf.join("pydeps").join(bp(n));
    let py = std::fs::metadata(s.join("venv/bin/python")).is_ok_and(|m| {
        use crate::os::PermissionsExt;
        m.is_file() && m.permissions().mode() & 0o111 != 0
    });
    if dst.join("requirements.txt").is_file() && py && same(&dst.join("requirements.txt"), &s.join(".kit-src/requirements.txt")) && free(&dst.join(".venv")) {
        link(&s.join("venv"), &dst.join(".venv"));
    }
}

/// (Windows) kit.ps1's Link-One: L a copy of kit's packages TARGET with kit's mark (.kit-copy: TARGET and the hash of what
/// they were installed for); one the skill brings itself (no mark) left alone, kit's copy of other packages put again
fn copy_deps(l: &Path, target: &Path) {
    let up = target.parent().unwrap_or(target).join(".kit-src");
    let want = format!("{}\n{}", target.to_string_lossy(), String::from_utf8_lossy(&ps_dir_hash(&up).unwrap_or_default()));
    let m = l.join(".kit-copy");
    let norm = |x: &str| x.replace('\\', "/"); // (kit.ps1's install-deps writes the path its own way: \ or /)
    match std::fs::symlink_metadata(l) {
        Ok(md) if md.is_dir() && !md.file_type().is_symlink() && !reparse(&md) => {
            if !m.is_file() {
                return; // the skill brings its own
            }
            if crate::nf::read(&m).is_ok_and(|x| norm(&String::from_utf8_lossy(&x)) == norm(&want)) {
                return;
            }
            rm_rf(l);
        }
        Ok(_) => rm_rf(l),
        Err(_) => {}
    }
    let mut t = l.as_os_str().to_owned();
    t.push(".kit-tmp");
    let t = PathBuf::from(t);
    rm_rf(&t);
    if !(crate::os::cp_r(target, &t) && crate::nf::write(t.join(".kit-copy"), &want).is_ok() && crate::nf::rename(&t, l).is_ok()) {
        rm_rf(&t);
        use std::io::Write;
        let _ = std::io::stderr().lock().write_all(format!("kit: 沒辦法複製套件到 {}\n", l.to_string_lossy()).as_bytes());
    }
}

/// kit-rs sync-skills DIR STATEKIND (names on stdin; env ONLY, ALL, FORCE, QUIET as bash has them)
pub fn main(a: &[B]) -> i32 {
    match run(a) {
        Ok(()) => 0,
        Err(c) => crate::task_w::refuse_code(c),
    }
}

fn run(a: &[B]) -> R<()> {
    let [dir, kind] = a else { crate::sync_files::bad_call("sync-skills") };
    let mut si = B::new();
    crate::sync_files::read_in("sync-skills", &mut si);
    sync(dir, kind, si)
}

/// sync_skills DIR STATEKIND, the names (SI: as on its stdin)
pub(crate) fn sync(dir: &[u8], kind: &[u8], mut si: B) -> R<()> {
    use std::io::Write;
    let dir = &dir.to_vec();
    let k = crate::Kit::from_env();
    let mut ck = Ck::from_env();
    let st = State::from_conf(&k.conf);
    let quiet = !env("QUIET").is_empty();
    while si.last() == Some(&b'\n') {
        si.pop();
    }
    let lines: Vec<B> = si.split(|&c| c == b'\n').map(|x| x.to_vec()).collect();
    let names = crate::check::bash_words(&si);
    let rows = plan(&mut ck, &st, dir, kind, &names, &lines)?;
    if !si.is_empty() && crate::nf::create_dir_all(bp(dir)).is_err() {
        crate::os::mkdir_p(&bp(dir)); // (its own words, as bash's)
    }
    // a folder kit cannot write in: cp straight to the skill's folder, as bash (its words name that folder)
    let direct = !is_dir(&bp(dir)) || !writable(dir);
    let say = |m: &[u8]| {
        if !quiet {
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(&cat(&[m, b"\n"])).and_then(|_| o.flush());
        }
    };
    let warn = |m: &[u8]| {
        let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
    };
    let d = dir.as_slice();
    for (act, n, mut sum, p) in rows {
        let dst = bp(&crate::sh::join(d, &n));
        let db = pb(&dst);
        if act != "foreign" && act != "missing" {
            st.del(b"skipped", &db);
        }
        if matches!(act, "remove" | "drop") && crate::items::name_out(&n) {
            // (a name state.tsv has, never find_item's: rm -rf or mv would reach out of the skills folder)
            warn(&cat(&["state.tsv 裡的 skill「".as_bytes(), &n, "」不是 skill 的名字（空的、.、.. 或有 /），沒有刪（".as_bytes(), d, "）".as_bytes()]));
            continue;
        }
        match act {
            "missing" => warn(&cat(&[b"skill ", &n, b" not found in any source"])),
            "foreign" => {
                if st.get(b"skipped", &db).is_empty() {
                    warn(&cat(&[&db, " 已經存在，不是 kit 放的，跳過（只提醒這一次）".as_bytes()]));
                    st.set(b"skipped", &db, Some(b"1"));
                }
            }
            "modified" => warn(&cat(&[b"skill ", &n, "（".as_bytes(), d, "）被手動改過，跳過（kit sync --force 會蓋掉，你改的會先備份）".as_bytes()])),
            "same" | "held" => link_deps(&k.conf, &n, &dst),
            "add" | "update" | "replace" | "takeover" => {
                if std::fs::symlink_metadata(&dst).is_ok() && !writable(d) {
                    // (a skills folder kit cannot write in: rm -rf would empty the old one, never take it out; left as it was, tried again next sync)
                    warn(&cat(&["沒辦法刪掉舊的 skill ".as_bytes(), &n, "（".as_bytes(), d, "），沒有更新".as_bytes()]));
                    continue;
                }
                if act == "replace" {
                    let Some(b) = backup(&k.conf, &dst, &n) else {
                        warn(&cat(&["沒辦法備份你改過的 skill ".as_bytes(), &n, "（".as_bytes(), d, "），沒有蓋掉".as_bytes()]));
                        continue;
                    };
                    say(&cat(&["  你改過的 skill ".as_bytes(), &n, " 備份在 ".as_bytes(), &pb(&b)]));
                    if let Some(i) = sum.iter().position(|&c| c == b' ') {
                        sum = sum[i + 1..].to_vec();
                    }
                } else if act == "takeover" {
                    let Some(b) = backup(&k.conf, &dst, &n) else {
                        warn(&cat(&[&db, " 不是 kit 放的，沒辦法備份，沒有換成 kit 的".as_bytes()]));
                        continue;
                    };
                    say(&cat(&["  ".as_bytes(), &db, " 不是 kit 放的：備份在 ".as_bytes(), &pb(&b), "，換成 kit 的".as_bytes()]));
                }
                let drop_caches = crate::os::drop_caches;
                let rm = |x: &Path| if cfg!(windows) { rm_rf(x); true } else { ok(Command::new("rm").arg("-rf").arg(x)) };
                if direct {
                    // (a folder kit cannot write in: rm, cp and their words as bash's, straight to the skill's folder)
                    rm(&dst);
                    if std::fs::symlink_metadata(&dst).is_ok() {
                        // (still there all the same: cp would put the new one in it, <name>/<name>)
                        warn(&cat(&["沒辦法刪掉舊的 skill ".as_bytes(), &n, "（".as_bytes(), d, "），沒有更新".as_bytes()]));
                        continue;
                    }
                    if !crate::os::cp_r(&bp(&p), &dst) {
                        warn(&cat(&["沒辦法複製 skill ".as_bytes(), &n, " 到 ".as_bytes(), d]));
                        rm(&dst);
                        continue;
                    }
                    drop_caches(&dst);
                } else {
                    // cp -R next to it (a dot folder the tools skip), then drop_caches (Python's caches out, only you can write
                    // it), then renamed: a crash leaves the old copy or the new one, never half of one
                    crate::sync_files::clear_copies(&bp(d)); // (a crash's: an older run's pid)
                    let tmp = bp(&cat(&[d, b"/.", &n, format!(".kit-rs{}", std::process::id()).as_bytes()]));
                    rm_rf(&tmp);
                    let copied = crate::os::cp_r(&bp(&p), &tmp) && {
                        drop_caches(&tmp);
                        rm_rf(&dst);
                        crate::nf::rename(&tmp, &dst).is_ok()
                    };
                    if !copied {
                        warn(&cat(&["沒辦法複製 skill ".as_bytes(), &n, " 到 ".as_bytes(), d]));
                        rm_rf(&tmp);
                        rm_rf(&dst);
                        continue;
                    }
                }
                st.set(kind, &n, Some(&sum));
                say(&cat(&[b"  skill ", &n, " → ".as_bytes(), d]));
                link_deps(&k.conf, &n, &dst);
            }
            "drop" => {
                let Some(b) = backup(&k.conf, &dst, &n) else {
                    warn(&cat(&["沒辦法備份你改過的 skill ".as_bytes(), &n, "（".as_bytes(), d, "），沒有刪".as_bytes()]));
                    continue;
                };
                say(&cat(&[b"  removed skill ", &n, " ← ".as_bytes(), d, "（你改過的那份備份在 ".as_bytes(), &pb(&b), "）".as_bytes()]));
                st.del(kind, &n);
            }
            "keep" => {
                warn(&cat(&[b"skill ", &n, "（".as_bytes(), d, "）被手動改過，沒有刪；kit 之後不再管它，不要了請自己刪".as_bytes()]));
                st.del(kind, &n);
            }
            _ => {
                if std::fs::symlink_metadata(&dst).is_ok() && !writable(d) {
                    warn(&cat(&["沒辦法刪掉 skill ".as_bytes(), &n, "（".as_bytes(), d, "）".as_bytes()]));
                    continue;
                }
                if direct {
                    if cfg!(windows) {
                        rm_rf(&dst);
                    } else {
                        let _ = Command::new("rm").arg("-rf").arg(&dst).stdin(Stdio::null()).status(); // (its own words, as bash's)
                    }
                } else {
                    rm_rf(&dst);
                }
                if std::fs::symlink_metadata(&dst).is_ok() {
                    warn(&cat(&["沒辦法刪掉 skill ".as_bytes(), &n, "（".as_bytes(), d, "）".as_bytes()]));
                    continue;
                }
                st.del(kind, &n);
                say(&cat(&[b"  removed skill ", &n, " ← ".as_bytes(), d]));
            }
        }
    }
    Ok(())
}
