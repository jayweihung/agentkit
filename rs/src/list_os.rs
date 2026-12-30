//! kit list --json: where Windows differs from unix, all in one place (#371; list.rs and list_json.rs lean on it). Paths: \ as
//! well as / separates, a drive's C:\ is the top, names are the same whatever their case; processes: asked of Windows itself,
//! not of ps; Python: python.exe and its venv's Scripts\python.exe; ~/.claude.json's projects: a folder's key may have / in it.
use crate::card::B;

/// the separator a joined path gets (sh::join's)
pub(crate) const SEP: &[u8] = if cfg!(windows) { b"\\" } else { b"/" };

/// a folder separator: /, and on Windows \ too
pub(crate) fn is_sep(c: u8) -> bool {
    c == b'/' || (cfg!(windows) && c == b'\\')
}
/// basename
pub(crate) fn base(p: &[u8]) -> &[u8] {
    p.rsplit(|&c| is_sep(c)).next().unwrap_or(p)
}
/// dirname: / at the top (Windows: a drive's C:\ too), . when there is no folder
pub(crate) fn dirname(a: &[u8]) -> B {
    match a.iter().rposition(|&c| is_sep(c)) {
        Some(0) => a[..1].to_vec(),
        // (Windows: C:\x's folder is C:\, and C:\'s is itself)
        Some(2) if cfg!(windows) && a[1] == b':' => a[..3].to_vec(),
        Some(i) => a[..i].to_vec(),
        None => b".".to_vec(),
    }
}
/// A has no folder above it (/, C:\, .)
pub(crate) fn is_top(a: &[u8]) -> bool {
    dirname(a) == a
}
/// Windows: \ for /, lower case, no separator at the end
fn norm(p: &[u8]) -> B {
    let mut v: B = p.iter().map(|&c| if c == b'/' { b'\\' } else { c.to_ascii_lowercase() }).collect();
    while v.last() == Some(&b'\\') {
        v.pop();
    }
    v
}
/// the same file or folder (Windows: whatever the case, / or \)
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    if cfg!(windows) { norm(a) == norm(b) } else { a == b }
}
/// A is folder D or inside it
pub(crate) fn within(a: &[u8], d: &[u8]) -> bool {
    if cfg!(windows) {
        let (a, d) = (norm(a), norm(d));
        a == d || a.starts_with(&[&d[..], b"\\"].concat())
    } else {
        [a, b"/"].concat().starts_with(&[d, b"/"].concat())
    }
}
/// F inside folder D: the rest of F after D and a separator (Windows: whatever the case, / or \)
pub(crate) fn rest_in<'a>(f: &'a [u8], d: &[u8]) -> Option<&'a [u8]> {
    if cfg!(windows) {
        let n = norm(d);
        (f.len() > n.len() && is_sep(f[n.len()]) && norm(&f[..n.len()]) == n).then(|| &f[n.len() + 1..])
    } else {
        f.strip_prefix(d).and_then(|r| r.strip_prefix(b"/"))
    }
}
/// PATH's folders in order (blank ones and repeats left out)
pub(crate) fn path_dirs() -> Vec<B> {
    let mut v: Vec<B> = Vec::new();
    for d in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        let d = d.into_os_string().into_encoded_bytes();
        if !d.iter().all(|c| b" \t".contains(c)) && !v.contains(&d) {
            v.push(d);
        }
    }
    v
}
/// the keys ~/.claude.json's projects may have for folder DIR (Windows: Claude Code writes C:/x as well as C:\x)
pub(crate) fn project_keys(dir: &[u8]) -> Vec<B> {
    let mut v = vec![dir.to_vec()];
    if cfg!(windows) && dir.contains(&b'\\') {
        v.push(dir.iter().map(|&c| if c == b'\\' { b'/' } else { c }).collect());
    }
    v
}

/// the Python install-deps runs is there (python3, not the Mac's install stub; Windows: python.exe, not the Store's stub)
pub(crate) fn python() -> bool {
    crate::tool::prog_path(crate::tool::PY).is_some()
}
/// what install-deps runs for a requirements.txt (in the folder it keeps for it)
pub(crate) fn pip_cmd() -> B {
    let v: &[u8] = if cfg!(windows) { b"python -m venv venv; venv\\Scripts\\python.exe " } else { b"python3 -m venv venv; venv/bin/python " };
    [v, crate::deps::PIP_ARGS.as_bytes()].concat()
}

/// the process PID is there
pub(crate) fn alive(pid: &[u8]) -> bool {
    if cfg!(windows) || crate::pending::blind() {
        return crate::pending::alive(pid);
    }
    // (ps -p: another account's process too, which kill -0 is not let see)
    let p = String::from_utf8_lossy(pid).into_owned();
    !p.is_empty() && crate::sh::cmd_out("ps", &["-p", &p]).is_some()
}
/// every process: (pid, its parent)
pub(crate) fn procs() -> Vec<(B, B)> {
    #[cfg(windows)]
    return crate::os::procs().into_iter().map(|(p, q, _)| (p.to_string().into_bytes(), q.to_string().into_bytes())).collect();
    #[cfg(not(windows))]
    {
        let o = out_of("ps", &["-A", "-o", "pid=", "-o", "ppid="]);
        crate::sh::lines(&o)
            .filter_map(|l| {
                let w: Vec<&[u8]> = l.split(|c| b" \t".contains(c)).filter(|x| !x.is_empty()).collect();
                w.first().filter(|x| x.iter().all(u8::is_ascii_digit)).map(|x| (x.to_vec(), w.get(1).map(|y| y.to_vec()).unwrap_or_default()))
            })
            .collect()
    }
}
/// when the process started (seconds since 1970), or nothing
pub(crate) fn proc_epoch(pid: &[u8]) -> B {
    #[cfg(windows)]
    return crate::sh::s(pid).parse::<u32>().ok().and_then(crate::os::proc_start).and_then(|t| crate::list_json::ep(t.as_bytes())).map_or(B::new(), |e| format!("{}", e as i64).into_bytes());
    // (ps -o lstart=, read by date)
    #[cfg(not(windows))]
    {
        let p = String::from_utf8_lossy(pid).into_owned();
        let mut s = B::new();
        for &c in &out_of("ps", &["-o", "lstart=", "-p", &p]) {
            if !(c == b' ' && s.last() == Some(&b' ')) {
                s.push(c);
            }
        }
        while s.last() == Some(&b'\n') {
            s.pop();
        }
        let s = s.strip_prefix(b" ").unwrap_or(&s);
        let s = String::from_utf8_lossy(s.strip_suffix(b" ").unwrap_or(s)).into_owned();
        if s.is_empty() {
            return B::new();
        }
        let mut e = out_of("date", &["-d", &s, "+%s"]);
        if e.is_empty() {
            e = out_of("date", &["-j", "-f", "%a %b %d %T %Y", &s, "+%s"]);
        }
        while e.last() == Some(&b'\n') {
            e.pop();
        }
        e
    }
}
#[cfg(not(windows))]
pub(crate) fn out_of(c: &str, a: &[&str]) -> B {
    match std::process::Command::new(c).args(a).env("LC_ALL", "C").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output() {
        Ok(o) if o.status.success() => o.stdout,
        Ok(_) => B::new(),
        Err(e) => crate::sh::ps_shut(c, a, &e).unwrap_or_default(),
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn paths() {
        if cfg!(windows) {
            assert_eq!(dirname(b"C:\\a\\b"), b"C:\\a");
            assert_eq!(dirname(b"C:\\a"), b"C:\\");
            assert!(is_top(b"C:\\") && !is_top(b"C:\\a"));
            assert!(same(b"C:\\Users\\X", b"c:/users/x\\") && !same(b"C:\\a", b"C:\\ab"));
            assert!(within(b"C:\\Users\\x\\p", b"c:\\users\\X") && !within(b"C:\\Users\\xy", b"C:\\Users\\x"));
            assert_eq!(base(b"C:\\a/b\\c"), b"c");
            assert_eq!(project_keys(b"C:\\a\\b"), vec![b"C:\\a\\b".to_vec(), b"C:/a/b".to_vec()]);
            assert_eq!(rest_in(b"C:\\Users\\X\\.claude/a", b"c:/users/x\\"), Some(&b".claude/a"[..]));
            assert_eq!(rest_in(b"C:\\Users\\Xy\\a", b"C:\\Users\\X"), None);
            assert_eq!(rest_in(b"C:\\Users\\X", b"C:\\Users\\X"), None);
        } else {
            assert_eq!(dirname(b"/a/b"), b"/a");
            assert_eq!(dirname(b"/a"), b"/");
            assert!(is_top(b"/") && !is_top(b"/a") && is_top(b"."));
            assert!(same(b"/a", b"/a") && !same(b"/a", b"/A"));
            assert!(within(b"/h/x", b"/h") && within(b"/h", b"/h") && !within(b"/hx", b"/h"));
            assert_eq!(base(b"/a/b\\c"), b"b\\c");
            assert_eq!(project_keys(b"/a/b"), vec![b"/a/b".to_vec()]);
            assert_eq!(rest_in(b"/h/x/y", b"/h"), Some(&b"x/y"[..]));
            assert_eq!(rest_in(b"/H/x", b"/h"), None);
            assert_eq!(rest_in(b"/hx", b"/h"), None);
            assert_eq!(rest_in(b"/h", b"/h"), None);
        }
        assert_eq!(ep_secs(b"2026-11-13T04:00:01.250Z"), Some(1794542401));
    }
    fn ep_secs(t: &[u8]) -> Option<i64> {
        crate::list_json::ep(t).map(|e| e as i64)
    }
}
