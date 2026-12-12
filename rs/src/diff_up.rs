//! kit diff and kit update in Rust (#291): unix/kit's cmd_diff_update and what it leans on (parse_item_args, target_dir,
//! guess_kind, stage_from, item_hash, put_item, state_get, state_from_old, state_set): the same words, exit codes and
//! files; diff itself run as bash runs it (its own output). An item brought in from a local folder (kit new --from) is
//! compared or replaced; kit update stops when the source's copy changed since (--force: replaced anyway).
//! Exit 0; 1: stopped (said); 3: bash's (update-odd), before anything is said or written.
use crate::card::B;
use crate::check::{is_url, real_dir, Ck};
use crate::collect::{basename, bp, can_make, cat, copy_new, deletable, env, exists, is_dir, is_file, is_link, mktemp_d, mode_of, rm_rf};
use crate::items::{item_path, State};
use std::io::Write;
use std::process::{Command, Stdio};

/// Err: the exit code (1: stopped, said; 3: bash's)
type R<T> = Result<T, i32>;
const KINDS: [&[u8]; 4] = [b"rule", b"skill", b"mcp", b"agent"];

fn odd<T>() -> R<T> {
    Err(crate::task_w::fallback("update-odd"))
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
fn die<T>(m: &[u8]) -> R<T> {
    warn(m);
    Err(1)
}
fn s(x: &str) -> &[u8] {
    x.as_bytes()
}
/// access(P, MODE) == 0 (2: [ -w P ], 4: [ -r P ])
fn acc(p: &[u8], mode: i32) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(std::ffi::OsStr::from_bytes(p).as_bytes()) else { return false };
    extern "C" {
        fn access(path: *const std::os::raw::c_char, mode: i32) -> i32;
    }
    unsafe { access(c.as_ptr(), mode) == 0 }
}
/// dirname of an item file (DIR/skills/NAME/SKILL.md: DIR/skills/NAME)
fn dirname(p: &[u8]) -> B {
    p[..p.iter().rposition(|&c| c == b'/').unwrap_or(0)].to_vec()
}
/// not_cache on a path: (^|/)__pycache__(/|$) or ending in .pyc, .pyo
fn cache(p: &[u8]) -> bool {
    p.ends_with(b".pyc") || p.ends_with(b".pyo") || p.split(|&c| c == b'/').any(|x| x == b"__pycache__")
}
/// every folder under P readable, every file there readable (cksum, diff -rq say nothing of their own)
fn readable(p: &[u8]) -> bool {
    let Ok(rd) = std::fs::read_dir(bp(p)) else { return false };
    rd.into_iter().all(|e| {
        let Ok(e) = e else { return false };
        let q = cat(&[p, b"/", &e.file_name().into_encoded_bytes()]);
        match e.file_type() {
            Ok(t) if t.is_dir() => readable(&q),
            Ok(t) if t.is_file() => acc(&q, 4),
            Ok(_) => true,
            Err(_) => false,
        }
    })
}
/// find ROOT -name .git -prune -o \( -type f -o -type l \) -print | not_cache: the files and links under ROOT (a folder it
/// cannot read, a name with a new line: bash's)
fn find_files(root: &[u8], out: &mut Vec<B>) -> R<()> {
    let Ok(rd) = std::fs::read_dir(bp(root)) else { return odd() };
    for e in rd {
        let Ok(e) = e else { return odd() };
        let n = e.file_name().into_encoded_bytes();
        if n.contains(&b'\n') {
            return odd();
        }
        if n == b".git" {
            continue;
        }
        let p = cat(&[root, b"/", &n]);
        match e.file_type() {
            Ok(t) if t.is_dir() => find_files(&p, out)?,
            Ok(t) if t.is_file() || t.is_symlink() => {
                if !cache(&p) {
                    out.push(p)
                }
            }
            Ok(_) => {}
            Err(_) => return odd(),
        }
    }
    Ok(())
}
/// cp FILE OUT (a new file): FILE's mode less the umask (set-id bits: bash's)
fn cp_new(f: &[u8], to: &[u8]) -> R<()> {
    let m = mode_of(f);
    let Ok(d) = std::fs::read(bp(f)) else { return odd() };
    if m & 0o7000 != 0 || !copy_new(&d, m, to) {
        return odd();
    }
    Ok(())
}
/// cp -R FROM TO (TO not there): FROM's folders and files
fn cp_tree(from: &[u8], to: &[u8]) -> bool {
    if std::fs::create_dir(bp(to)).is_err() {
        return false;
    }
    let Ok(rd) = std::fs::read_dir(bp(from)) else { return false };
    rd.into_iter().all(|e| {
        let Ok(e) = e else { return false };
        let n = e.file_name().into_encoded_bytes();
        let (a, b) = (cat(&[from, b"/", &n]), cat(&[to, b"/", &n]));
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            cp_tree(&a, &b)
        } else {
            std::fs::read(bp(&a)).is_ok_and(|d| copy_new(&d, mode_of(&a), &b))
        }
    })
}
/// item_hash KIND FILE: a skill's folder's dir_hash, else the file's cksum
fn item_hash(kind: &[u8], f: &[u8]) -> B {
    if kind == b"skill" {
        crate::sync_skills::dir_hash(&bp(&dirname(f)))
    } else {
        crate::list::cksum(&std::fs::read(bp(f)).unwrap_or_default()).0.to_string().into_bytes()
    }
}
/// diff ARGS, its output and words its own; its exit code (out: its stdout, else none)
fn run_diff(a: &[&[u8]], out: bool) -> i32 {
    let mut c = Command::new("diff");
    for x in a {
        c.arg(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(x) });
    }
    c.stdout(if out { Stdio::inherit() } else { Stdio::null() });
    c.status().ok().and_then(|s| s.code()).unwrap_or(2)
}
fn diff_args<'a>(skill: bool, a: &'a [u8], b: &'a [u8], q: bool) -> Vec<&'a [u8]> {
    if !skill {
        return vec![b"-u", a, b];
    }
    vec![if q { b"-rq" } else { b"-ru" }, b"-x", b"__pycache__", b"-x", b"*.py[co]", a, b]
}

struct Up {
    conf: B,
    tmp: Option<B>,
}

impl Up {
    fn machine(&self) -> B {
        cat(&[&self.conf, b"/machine.yaml"])
    }
    /// src_dirs (machine.yaml with an error or an empty source line: bash's, which says its errors each time)
    fn src_dirs(&self) -> R<Vec<B>> {
        let mut ck = Ck::from_env();
        match ck.src_dirs_pub() {
            Ok(v) if ck.err.is_empty() => Ok(v),
            _ => odd(),
        }
    }
    /// target_dir TO: --to <source name|folder>, else the folder you are in if it has kit.yaml, else the first source
    fn target_dir(&self, to: &[u8]) -> R<B> {
        if !to.is_empty() {
            if is_file(&self.machine()) {
                for d in self.src_dirs()? {
                    if !d.is_empty() && basename(&d) == to {
                        return Ok(d);
                    }
                }
            }
            if !is_dir(to) {
                return die(&cat(&[s("找不到 --to "), to, s("（要是來源名字或資料夾）")]));
            }
            if to.starts_with(b"-") {
                return odd(); // (an option to cd)
            }
            return real_dir(to).map_or_else(odd, Ok);
        }
        if is_file(b"./kit.yaml") {
            return std::env::current_dir().map_or_else(|_| odd(), |d| Ok(d.into_os_string().into_encoded_bytes()));
        }
        if !is_file(&self.machine()) {
            return die(s("還沒設定：先打  kit init <網址或資料夾>"));
        }
        match self.src_dirs()?.into_iter().next() {
            Some(d) if !d.is_empty() => Ok(d),
            _ => odd(),
        }
    }
    /// stage_from KIND NAME FROM OUT: what kit takes from a local folder or file copied into OUT; the item's file there
    fn stage(&self, kind: &[u8], name: &[u8], from: &[u8], out: &[u8]) -> R<B> {
        if is_url(from) {
            return die(s("--from 只吃本機的資料夾或檔案（先自己 git clone 到暫存資料夾）"));
        }
        if !exists(from) {
            return die(&cat(&[s("找不到 "), from]));
        }
        let from = if is_dir(from) {
            // (cd "$from" && pwd -P: one starting with - is an option to cd)
            if from.starts_with(b"-") {
                return odd();
            }
            real_dir(from).map_or_else(odd, Ok)?
        } else {
            from.to_vec()
        };
        if kind == b"skill" {
            let sk = cat(&[&from, b"/SKILL.md"]);
            if !(is_dir(&from) && is_file(&sk)) {
                return die(&cat(&[&from, s(" 要是有 SKILL.md 的資料夾")]));
            }
            if basename(&from) == b".git" {
                return odd();
            }
            let Ok(md) = std::fs::read(bp(&sk)) else { return odd() };
            let scripts = crate::sh::index_of(&md, b"scripts/").is_some();
            let mut fs = Vec::new();
            find_files(&from, &mut fs)?;
            fs.sort();
            let dst = cat(&[out, b"/", name]);
            if std::fs::create_dir_all(bp(&dst)).is_err() {
                return odd();
            }
            let mut skipped = 0;
            for f in fs {
                let rel = &f[from.len() + 1..];
                let base = basename(rel);
                if base == b".DS_Store" {
                    continue;
                }
                if [&b"LICENSE"[..], b"LICENCE", b"COPYING", b"README", b"CHANGELOG"].iter().any(|p| base.starts_with(p)) || is_link(&f) {
                    skipped += 1;
                    continue;
                }
                if if rel.starts_with(b"scripts/") { !scripts } else { !rel.ends_with(b".md") } {
                    skipped += 1;
                    continue;
                }
                cp_new(&f, &cat(&[&dst, b"/", rel]))?;
            }
            if skipped > 0 {
                let w = format!("跳過 {skipped} 個檔案（只帶 .md{}；不帶 LICENSE、README、.git）", if scripts { "、scripts/" } else { "" });
                warn(w.as_bytes());
            }
            return Ok(cat(&[&dst, b"/SKILL.md"]));
        }
        let ext: &[u8] = if kind == b"mcp" { b"yaml" } else { b"md" };
        let f = if is_dir(&from) { cat(&[&from, b"/", name, b".", ext]) } else { from.clone() };
        if !(is_file(&f) && !is_link(&f)) {
            return die(&cat(&[&from, s(" 要是一個 ."), ext, s(" 檔（或有 "), name, b".", ext, s(" 的資料夾）")]));
        }
        if !f.ends_with(&cat(&[b".", ext])) {
            return die(&cat(&[&f, s(" 要是 ."), ext, s(" 檔")]));
        }
        let to = cat(&[out, b"/", name, b".", ext]);
        cp_new(&f, &to)?;
        Ok(to)
    }
    /// state_from_old KIND:NAME DIR: a "from" line written before 0.3.0 with the folder as typed (links in it)
    fn state_from_old(&self, st: &State, kn: &[u8], dir: &[u8]) -> R<B> {
        let p = cat(&[kn, b"@"]);
        let d = std::fs::read(&st.0).unwrap_or_default();
        for l in crate::sh::lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if f[0] != b"from" || !f.get(1).is_some_and(|x| x.starts_with(&p)) {
                continue;
            }
            let at = &f[1][p.len()..];
            if at.is_empty() || at.starts_with(b"-") {
                return odd(); // (cd "" stays here; one starting with -: an option to cd)
            }
            if real_dir(at).as_deref() == Some(dir) {
                return Ok(f.get(2).map(|x| x.to_vec()).unwrap_or_default());
            }
        }
        Ok(B::new())
    }

    fn main(&mut self, mode: &[u8], a: &[B]) -> R<()> {
        if !env("CDPATH").is_empty() || a.iter().any(|x| x.contains(&b'\n')) {
            return odd();
        }
        // parse_item_args
        let (mut kind, mut name, mut from, mut to, mut force) = (B::new(), B::new(), B::new(), B::new(), false);
        let mut i = 0;
        while i < a.len() {
            let x = a[i].as_slice();
            let val = |m: &str| -> R<B> { a.get(i + 1).cloned().map_or_else(|| die(s(m)), Ok) };
            match x {
                b"--from" => from = val("--from 後面要接資料夾")?,
                b"--to" => to = val("--to 後面要接來源")?,
                b"--config" => drop(val("--config 後面要接檔案（或 - 從標準輸入讀）")?),
                b"--look" | b"--force" => {
                    force |= x == b"--force";
                    i += 1;
                    continue;
                }
                _ => {
                    if x.is_empty() || (x[0] == b'-' && name.is_empty() && kind.is_empty()) {
                        return odd(); // (grep -qxF "": an empty NAME; one starting with -: an option to grep)
                    }
                    if name.is_empty() && kind.is_empty() && KINDS.contains(&x) {
                        kind = x.to_vec();
                    } else if name.is_empty() {
                        name = x.to_vec();
                    } else {
                        return die(&cat(&[s("多了一個參數："), x]));
                    }
                    i += 1;
                    continue;
                }
            }
            i += 2;
        }
        let m = String::from_utf8_lossy(mode).into_owned();
        if name.is_empty() || from.is_empty() {
            return die(format!("用法：kit {m} [種類] <名字> --from 本機資料夾 [--to 來源]").as_bytes());
        }
        if !crate::sh::valid_name(&name) {
            return die(&cat(&[s("名字只能用小寫英文、數字和 -："), &name]));
        }
        let dir = self.target_dir(&to)?;
        if dir.contains(&b'\\') || dir.contains(&b'\t') || std::str::from_utf8(&dir).is_err() {
            return odd(); // (awk -v reads a backslash its own way; state.tsv's line)
        }
        if kind.is_empty() {
            let found: Vec<&[u8]> = KINDS.iter().copied().filter(|k| item_path(&dir, k, &name).is_some_and(|p| is_file(&p))).collect();
            match found.len() {
                1 => kind = found[0].to_vec(),
                0 => return die(&cat(&[&basename(&dir), s(" 裡沒有 "), &name])),
                _ => return die(&cat(&[&name, s(" 有好幾種（"), &found.join(&b' '), s("），請寫出種類，例：kit diff skill "), &name])),
            }
        }
        let dst = item_path(&dir, &kind, &name).unwrap_or_default();
        if !is_file(&dst) {
            return die(&cat(&[&basename(&dir), s(" 裡沒有 "), &kind, b":", &name, s("（新的用 kit new）")]));
        }
        let skill = kind == b"skill";
        let st = State::from_conf(&bp(&self.conf));
        let upd = mode == b"update";
        let sp = crate::collect::pb(&st.0);
        if upd {
            // what bash would write with its own words (state.tsv, the item): bash's
            let item_ok = if skill { readable(&dirname(&dst)) && deletable(&dirname(&dst)) && can_make(&dirname(&dirname(&dst))) } else { acc(&dst, 4) && acc(&dst, 2) };
            if !item_ok || !can_make(&self.conf) || (exists(&sp) && !(is_file(&sp) && acc(&sp, 2))) {
                return odd();
            }
        }
        if (skill || !upd) && crate::sh::in_path("diff").is_none() {
            return odd();
        }
        let Some(tmp) = mktemp_d("kit-diff") else { return odd() };
        self.tmp = Some(tmp.clone());
        let f = self.stage(&kind, &name, &from, &tmp)?;
        let (a1, b1) = if skill { (dirname(&dst), dirname(&f)) } else { (dst.clone(), f.clone()) };
        if !upd {
            if run_diff(&diff_args(skill, &a1, &b1, false), true) == 0 {
                say(s("一樣，沒有要更新的"));
            }
            return Ok(());
        }
        let kn = cat(&[&kind, b":", &name]);
        let key = cat(&[&kn, b"@", &dir]);
        let mut old = st.get(b"from", &key);
        if old.is_empty() {
            old = self.state_from_old(&st, &kn, &dir)?;
        }
        if !force && old != item_hash(&kind, &dst) {
            if old.is_empty() {
                return die(&cat(&[&kn, s(" 不是這台用 kit new --from 帶進來的，不知道有沒有人改過。先 kit diff 看清楚，確定要蓋掉再加 --force")]));
            }
            return die(&cat(&[&kn, s(" 在 "), &basename(&dir), s(" 被改過（跟上次帶進來的不一樣）。先 kit diff 看差在哪；要保留別人的修改就手動合併，確定要蓋掉再加 --force")]));
        }
        let same = if skill { run_diff(&diff_args(true, &a1, &b1, true), false) == 0 } else { std::fs::read(bp(&dst)).ok() == std::fs::read(bp(&f)).ok() };
        if same {
            say(s("一樣，沒有要更新的"));
            return Ok(());
        }
        // put_item
        let ok = if skill {
            rm_rf(&a1);
            cp_tree(&b1, &a1)
        } else {
            std::fs::read(bp(&f)).is_ok_and(|d| std::fs::OpenOptions::new().write(true).truncate(true).open(bp(&dst)).and_then(|mut o| o.write_all(&d)).is_ok())
        };
        if !ok || !st.set(b"from", &key, Some(&item_hash(&kind, &dst))) {
            return die(&cat(&[s("沒辦法寫 "), if ok { &sp } else { &dst }]));
        }
        say(&cat(&[s("已更新 "), &dst[dir.len() + 1..], s("（在 "), &basename(&dir), s("）。記得刪掉暫存的資料夾："), &from]));
        Ok(())
    }
}

/// kit-rs diff|update ARGS: cmd_diff_update's; 3: bash's
pub fn main(mode: &[u8], a: &[B]) -> i32 {
    let k = crate::Kit::from_env();
    let mut u = Up { conf: crate::collect::pb(&k.conf), tmp: None };
    let r = u.main(mode, a);
    if let Some(t) = u.tmp.take() {
        rm_rf(&t);
    }
    match r {
        Ok(()) => 0,
        Err(x) => x,
    }
}

#[cfg(test)]
mod t {
    #[test]
    fn helpers() {
        assert!(super::cache(b"/a/__pycache__/x") && super::cache(b"/a/x.pyc") && !super::cache(b"/a/__pycache__x/y"));
        assert_eq!(super::dirname(b"/s/skills/x/SKILL.md"), b"/s/skills/x");
        assert_eq!(super::diff_args(true, b"a", b"b", true)[0], b"-rq");
    }
}
