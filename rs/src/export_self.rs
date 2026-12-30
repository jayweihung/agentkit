//! kit export-self <folder> [--version <version>] in Rust (#291): unix/kit's cmd_export_self, the same words, files and exit
//! codes. The files git tracks in kit's own clone (kit_repo), copied from its working folder (not .github, .ci, CHANGELOG, LICENSE,
//! private-words.txt; never a link or a submodule), INSTALL.md and VERSION added, then scanned: no executables or archives,
//! text only, no GitHub, none of the private words (in a file or a file's name). Any problem: the folder made is taken away.
//! kit's folder: status.rs's kit_lib (Windows: kit-rs.exe's own folder, kit.ps1's KitLib). Exit 0;
//! 1: stopped (said).
use crate::card::B;
use crate::check::{binary, grep_files, has_ci, Ck};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
fn say(m: &[u8]) {
    if std::env::var_os("QUIET").is_none_or(|v| v.is_empty()) {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(&cat(&[m, b"\n"])).and_then(|_| o.flush());
    }
}
fn err(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(m);
}
fn warn(m: &[u8]) {
    err(&cat(&[b"kit: ", m, b"\n"]));
}
fn die(m: &[u8]) -> i32 {
    warn(m);
    1
}
fn is_file(p: &[u8]) -> bool {
    std::fs::metadata(bp(p)).is_ok_and(|m| m.is_file())
}
fn dirname(x: &[u8]) -> B {
    let mut s = x;
    while s.len() > 1 && s.ends_with(b"/") {
        s = &s[..s.len() - 1];
    }
    let Some(i) = s.iter().rposition(|&c| c == b'/') else { return b".".to_vec() };
    let mut d = &s[..i];
    while d.len() > 1 && d.ends_with(b"/") {
        d = &d[..d.len() - 1];
    }
    if d.is_empty() { b"/".to_vec() } else { d.to_vec() }
}
fn basename(x: &[u8]) -> &[u8] {
    let mut s = x;
    while s.len() > 1 && s.ends_with(b"/") {
        s = &s[..s.len() - 1];
    }
    if s == b"/" {
        return s;
    }
    s.rsplit(|&c| c == b'/').next().unwrap_or(s)
}
fn git(a: &[&[u8]]) -> (bool, B) {
    match Command::new("git").args(a.iter().map(|x| bp(x))).stdin(Stdio::null()).stderr(Stdio::null()).output() {
        Ok(o) => (o.status.success(), o.stdout),
        Err(_) => (false, B::new()),
    }
}

/// kit_repo: the clone kit was installed from (.repo), else the folder above KIT_LIB that has unix/install.sh and rs/Cargo.toml (kit-rs's source)
fn kit_repo(lib: &[u8]) -> Option<B> {
    let ok = |d: &[u8]| is_file(&cat(&[d, b"/unix/install.sh"])) && is_file(&cat(&[d, b"/rs/Cargo.toml"]));
    let d = crate::nf::read(bp(&cat(&[lib, b"/.repo"]))).map(chomp).unwrap_or_default();
    #[cfg(windows)]
    let d = d.strip_suffix(b"\r").map(<[u8]>::to_vec).unwrap_or(d); // (kit.ps1's Trim(): a .repo written with CR LF)
    if !d.is_empty() && ok(&d) {
        return Some(d);
    }
    if cfg!(windows) {
        return bp(lib).ancestors().map(|a| a.as_os_str().as_encoded_bytes().to_vec()).find(|a| !a.is_empty() && ok(a)); // (each folder up to the drive's root)
    }
    let mut d = lib.to_vec();
    while !d.is_empty() && d != b"/" && d != b"." {
        if ok(&d) {
            return Some(d);
        }
        d = dirname(&d);
    }
    None
}
/// export_skip REL: .github, .ci (its own CI's steps), CHANGELOG*, LICENSE*, LICENCE*, private-words.txt stay out
fn export_skip(rel: &[u8]) -> bool {
    if crate::sh::index_of(&cat(&[b"/", rel]), b"/.github/").is_some() || rel.starts_with(b".ci/") {
        return true;
    }
    let b = basename(rel).to_ascii_lowercase();
    b.starts_with(b"changelog") || b.starts_with(b"license") || b.starts_with(b"licence") || b == b"private-words.txt"
}
/// mask_paths WORDS: the paths with a word in a part, each such part shown as <不公開>
fn mask_paths(words: &[B], paths: &[B]) -> Vec<B> {
    let mut out = Vec::new();
    for p in paths {
        let mut hit = false;
        let parts: Vec<B> = p
            .split(|&c| c == b'/')
            .map(|q| if words.iter().any(|w| has_ci(q, w)) { hit = true; "<不公開>".as_bytes().to_vec() } else { q.to_vec() })
            .collect();
        if hit {
            out.push(parts.join(&b'/'));
        }
    }
    out
}
const INSTALL_MD: &str = include_str!("export_install.md");

/// cp SRC DST (the mode of SRC, less the umask, as cp without -p makes it)
#[cfg(unix)]
fn cp(src: &[u8], dst: &[u8]) -> bool {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let Ok(d) = crate::nf::read(bp(src)) else { return false };
    let mode = std::fs::metadata(bp(src)).map(|m| m.permissions().mode() & 0o777).unwrap_or(0o644);
    crate::nf::OpenOptions::new().write(true).create(true).truncate(true).mode(mode).open(bp(dst)).is_ok_and(|mut f| f.write_all(&d).is_ok())
}

/// [IO.File]::Copy (Windows: no modes)
#[cfg(windows)]
fn cp(src: &[u8], dst: &[u8]) -> bool {
    crate::nf::copy(bp(src), bp(dst)).is_ok()
}
/// $(cd DIR && pwd); Windows: kit.ps1's Full-Path (the folder from the current one, . and .. taken off); None: not a folder
fn full_dir(d: &[u8]) -> Option<B> {
    #[cfg(unix)]
    return crate::approve::cd_pwd(d);
    #[cfg(windows)]
    return std::path::absolute(bp(d)).ok().filter(|p| p.is_dir()).map(|p| p.into_os_string().into_encoded_bytes());
}

pub fn main(a: &[B]) -> i32 {
    let lib = crate::tool::kit_lib().into_os_string().into_encoded_bytes();
    if lib.is_empty() {
        return die("找不到 kit 的程式資料夾：先跑 kit self-update".as_bytes());
    }
    let (mut out, mut ver) = (B::new(), B::new());
    let mut i = 0;
    while i < a.len() {
        let x = &a[i];
        if x == b"--version" {
            ver = a.get(i + 1).cloned().unwrap_or_default();
            if ver.is_empty() {
                return die("--version 後面要接版本，例：0.2.0+gitea.1".as_bytes());
            }
            i += 2;
        } else if x.first() == Some(&b'-') {
            return die(&cat(&["不認得 ".as_bytes(), x]));
        } else {
            if !out.is_empty() {
                return die(&cat(&["多了一個參數：".as_bytes(), x]));
            }
            out = x.clone();
            i += 1;
        }
    }
    if out.is_empty() {
        return die("用法：kit export-self <資料夾> [--version <版本>]".as_bytes());
    }
    if ver.iter().any(|&c| !(c.is_ascii_alphanumeric() || b".+_-".contains(&c))) {
        return die(&cat(&["版本只能用英文、數字和 . + - _：".as_bytes(), &ver]));
    }
    let Some(repo) = kit_repo(&lib) else { return die("找不到 kit 的原始碼（有 unix/install.sh 和 rs/Cargo.toml 的 git clone）".as_bytes()) };
    if !git(&[b"-C", &repo, b"rev-parse", b"--git-dir"]).0 {
        return die(&cat(&[&repo, " 不是 git repo".as_bytes()]));
    }
    let (ok, ls) = git(&[b"-C", &repo, b"-c", b"core.quotepath=off", b"ls-files", b"-s", b"-z"]);
    let ents: Vec<&[u8]> = ls.split(|&c| c == 0).filter(|e| !e.is_empty()).collect();
    if !ok {
        return die(&cat(&["git 列不出 ".as_bytes(), &repo, " 的檔案".as_bytes()]));
    }
    if ents.iter().any(|e| e.contains(&b'\n')) || out.contains(&b'\n') {
        return die("有檔案或資料夾的名字含換行，kit 不匯出".as_bytes());
    }
    let op = bp(&out);
    if std::fs::symlink_metadata(&op).is_ok() {
        let empty_dir = std::fs::symlink_metadata(&op).is_ok_and(|m| m.is_dir()) && crate::nf::read_dir(&op).is_ok_and(|mut r| r.next().is_none());
        if !empty_dir {
            return die(&cat(&[&out, " 已經存在而且不是空的；請給一個新的資料夾".as_bytes()]));
        }
    }
    // the private words worked out before the folder is made (not all of them read: no copy made that was never scanned);
    // what they say (machine.yaml's errors) said where bash says it
    let mut ck = Ck::from_env();
    let Ok((pw, bad)) = ck.private_words(&[repo.clone()]) else { return die("machine.yaml 的 sources 有空的一行，私人字眼讀不完整：先修好再匯出".as_bytes()) };
    if let Some(b) = bad.first() {
        return die(b);
    }
    let made = std::fs::symlink_metadata(&op).is_err();
    if crate::nf::create_dir_all(&op).is_err() {
        return die(&cat(&["沒辦法建立資料夾 ".as_bytes(), &out]));
    }
    let Some(out) = full_dir(&out).ok_or(&out).map_err(|o| cat(&["進不了資料夾 ".as_bytes(), o])).map_err(|m| die(&m)).ok() else {
        if made {
            let _ = crate::nf::remove_dir(&op); // (just made, empty: a path with a link and .. never takes more)
        }
        return 1;
    };
    let st = git(&[b"-C", &repo, b"status", b"--porcelain", b"--untracked-files=no"]).1;
    if !st.is_empty() {
        warn(&cat(&[&repo, " 有還沒 commit 的改動，匯出的是資料夾裡現在的檔案".as_bytes()]));
    }
    let mut probs: Vec<B> = Vec::new();
    let problem = |probs: &mut Vec<B>, m: B| {
        err(&cat(&[b"kit export-self: ", &m, b"\n"]));
        probs.push(m);
    };
    for e in &ents {
        let mode = &e[..e.iter().position(|&c| c == b' ').unwrap_or(e.len())];
        let rel = &e[e.iter().position(|&c| c == b'\t').map_or(e.len(), |t| t + 1)..];
        if export_skip(rel) {
            continue;
        }
        match mode {
            b"120000" => {
                problem(&mut probs, cat(&[rel, ": 不能放捷徑（symlink）".as_bytes()]));
                continue;
            }
            b"160000" => {
                problem(&mut probs, cat(&[rel, ": 不能用 git submodule".as_bytes()]));
                continue;
            }
            _ => {}
        }
        let f = cat(&[&repo, b"/", rel]);
        if !(is_file(&f) && !std::fs::symlink_metadata(bp(&f)).is_ok_and(|m| m.file_type().is_symlink())) {
            warn(&cat(&[rel, " 在 git 裡有、資料夾裡沒有，跳過".as_bytes()]));
            continue;
        }
        let dst = cat(&[&out, b"/", rel]);
        if !(crate::nf::create_dir_all(bp(&dirname(&dst))).is_ok() && cp(&f, &dst)) {
            let _ = crate::nf::remove_dir_all(bp(&out));
            return die(&cat(&["沒辦法複製 ".as_bytes(), rel]));
        }
        #[cfg(unix)]
        if mode == b"100755" {
            use std::os::unix::fs::PermissionsExt;
            let _ = crate::nf::set_permissions(bp(&dst), std::fs::Permissions::from_mode(0o755));
        }
    }
    let _ = crate::nf::write(bp(&cat(&[&out, b"/INSTALL.md"])), INSTALL_MD);
    if !ver.is_empty() {
        let _ = crate::nf::write(bp(&cat(&[&out, b"/VERSION"])), cat(&[&ver, b"\n"]));
    }

    // nothing that points back to GitHub or names private things; text files only
    // (split so the export does not flag itself)
    let gh: Vec<B> = vec![cat(&[b"github", b".com"]), cat(&[b"github", b"usercontent"]), cat(&[b"noreply", b".github"])];
    err(&ck.err);
    // ( cd "$out" && find . -type f | sed 's#^\./##' | LC_ALL=C sort )
    let mut files: Vec<B> = Vec::new();
    fn walk(base: &[u8], rel: &[u8], out: &mut Vec<B>) {
        let Ok(r) = crate::nf::read_dir(bp(&cat(&[base, b"/", rel]))) else { return };
        for e in r.filter_map(|e| e.ok()) {
            let n = e.file_name().into_encoded_bytes();
            let r2 = if rel.is_empty() { n } else { cat(&[rel, b"/", &n]) };
            match e.file_type() {
                Ok(t) if t.is_dir() => walk(base, &r2, out),
                Ok(t) if t.is_file() => out.push(r2),
                _ => {}
            }
        }
    }
    walk(&out, b"", &mut files);
    files.sort();
    let exts: [&[u8]; 17] = [b".exe", b".dll", b".so", b".dylib", b".msi", b".bin", b".jar", b".class", b".pyc", b".o", b".a", b".lib", b".zip", b".gz", b".tgz", b".7z", b".rar"];
    for rel in &files {
        let l = rel.to_ascii_lowercase();
        if exts.iter().any(|x| l.ends_with(x)) {
            problem(&mut probs, cat(&[rel, ": 不能放執行檔或壓縮檔".as_bytes()]));
            continue;
        }
        let d = crate::nf::read(bp(&cat(&[&out, b"/", rel]))).unwrap_or_default();
        if !d.is_empty() && binary(&d) {
            problem(&mut probs, cat(&[rel, ": 只能放文字檔".as_bytes()]));
        }
    }
    // find . -type f | sort -z | xargs grep -nHIiF -f WORDS | cut -d: -f1,2 | sed 's#^\./##': the files in byte order, not
    // the file system's (ext4's hash order is not tmpfs's; Windows keeps the walk's)
    let scan = |probs: &mut Vec<B>, words: &[B], what: &str| {
        let mut fs = grep_files(&out, false, false);
        if !cfg!(windows) {
            fs.sort_by(|x, y| x.0.cmp(&y.0));
        }
        for (path, lines) in fs {
            let rel = &path[out.len() + 1..];
            for (no, l) in lines {
                if words.iter().any(|w| has_ci(&l, w)) {
                    let g = cat(&[b"./", rel, b":", no.to_string().as_bytes(), b":"]);
                    let f2: Vec<&[u8]> = g.splitn(3, |&c| c == b':').take(2).collect();
                    let c = f2.join(&b':');
                    problem(probs, cat(&[c.strip_prefix(b"./").unwrap_or(&c), b": ", what.as_bytes()]));
                }
            }
        }
    };
    scan(&mut probs, &gh, "有 GitHub 的字");
    for p in mask_paths(&gh, &files) {
        problem(&mut probs, cat(&[&p, ": 檔名有 GitHub 的字".as_bytes()]));
    }
    if !pw.is_empty() {
        scan(&mut probs, &pw, "有不該公開的字");
        for p in mask_paths(&pw, &files) {
            problem(&mut probs, cat(&[&p, ": 檔名有不該公開的字".as_bytes()]));
        }
    }
    let n = files.len();
    if !probs.is_empty() {
        let _ = crate::nf::remove_dir_all(bp(&out));
        return die(&cat(&["匯出失敗：".as_bytes(), probs.len().to_string().as_bytes(), " 個問題，已刪掉 ".as_bytes(), &out, "。在 kit 的 repo 改好再匯出一次".as_bytes()]));
    }
    if ver.is_empty() {
        ver = crate::nf::read(bp(&cat(&[&out, b"/VERSION"]))).map(chomp).unwrap_or_default();
    }
    if ver.is_empty() {
        ver = "（沒有 VERSION）".as_bytes().to_vec();
    }
    say(&cat(&["kit：已匯出 ".as_bytes(), n.to_string().as_bytes(), " 個檔案到 ".as_bytes(), &out, "（版本 ".as_bytes(), &ver, "）".as_bytes()]));
    say("下一步（在公司）：在 Gitea 的 agentkit repo clone 裡，刪掉 .git 以外的舊檔案，".as_bytes());
    say(&cat(&["  放進這個資料夾的內容後 commit，訊息只寫：kit ".as_bytes(), &ver]));
    0
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn parts() {
        assert!(export_skip(b"a/.github/x") && export_skip(b".ci/mac/kit-rs.sh") && !export_skip(b"docs/.ci.md") && export_skip(b"LICENSE.txt") && export_skip(b"docs/ChangeLog") && !export_skip(b"README.md"));
        assert_eq!(mask_paths(&[b"sec".to_vec()], &[b"a/SECRET/b".to_vec(), b"c".to_vec()]), vec!["a/<不公開>/b".as_bytes().to_vec()]);
    }
}
