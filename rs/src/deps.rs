//! kit install-deps [skill] <skill> [npm|pip] and kit install-deps mcp <name> in Rust (#291): unix/kit's cmd_install_deps,
//! install_npm, install_pip, link_copies and mcp_install. A skill's own packages (package.json's npm dependencies,
//! requirements.txt) or an MCP's pinned package go in kit's folders ($KIT_CONF/deps, pydeps, mcp-deps/<name>), never the
//! source: npm ci / npm install --ignore-scripts in a folder of its own next to the store, swapped in when it worked (only
//! registry versions: npm_bad); a venv of its own, pip wheels only (only names and versions: py_reqs_bad), the old venv back
//! when it fails or is stopped. The skill's copies get node_modules / .venv linked (link_copies). It holds kit's lock (sync.lock)
//! the whole time, as bash's main does for install-deps. The same words, commands (mkdir, mktemp, cp, rm, mv as bash runs
//! them: their own words when they fail), files and exit codes. unix/kit hands it over at its top. Exit 0; 1: stopped (said);
//! 130: a signal (what was half made taken away first, as bash's on_exit); 4: a skill's installed and linked, unix/kit does
//! the rest (apply_rules, kit sync's) with the lock kit-rs took; 6: an MCP's installed, unix/kit does apply_dirs and
//! apply_claude (kit sync's) the same way; 3 (nothing said or written, the lock let go): bash's.
//! Windows (kit.ps1's Cmd-InstallDeps, Mcp-Install): mkdir, cp, rm, mv and mktemp done here (no such commands there), npm
//! as npm.cmd, python and venv\Scripts\python.exe; what bash would read its own way said, exit 1 (no bash to hand back
//! to); after an install the lock let go and kit sync run by the kit.cmd beside lib\ (kit.ps1: Apply-Rules, Apply-Dirs and
//! Apply-All), exit 0.
use crate::card::B;
use crate::check::Ck;
use crate::tool::{bp, cat, cmd_v, env, is_file, is_x, prog_path, run, say, stopped, traps, warn, PY};
use std::path::{Path, PathBuf};

const C: &str = "deps-odd";
const USAGE: &str = "用法：kit install-deps <skill 名字> [npm|pip]";
/// venv's own python (kit.ps1's Venv-Python)
const VPY: &[u8] = if cfg!(windows) { b"/venv/Scripts/python.exe" } else { b"/venv/bin/python" };
pub(crate) const PIP_ARGS: &str = "-m pip install --only-binary=:all: --no-input --disable-pip-version-check -r requirements.txt";
const NPM_FLAGS: [&str; 4] = ["--ignore-scripts", "--omit=dev", "--no-audit", "--no-fund"];

/// how a step stopped: 1 (said, as die), 130 (a signal)
type R<T> = Result<T, i32>;

fn is_dir(p: &[u8]) -> bool {
    std::fs::metadata(bp(p)).is_ok_and(|m| m.is_dir())
}
/// [ -e P ]
fn exists(p: &[u8]) -> bool {
    std::fs::metadata(bp(p)).is_ok()
}
/// cmp -s A B
fn same(a: &[u8], b: &[u8]) -> bool {
    matches!((std::fs::read(bp(a)), std::fs::read(bp(b))), (Ok(x), Ok(y)) if x == y)
}
#[cfg(unix)]
fn strip_nl(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
/// the lines of a file as awk reads them (the last one without its new line too)
fn lines(d: &[u8]) -> Vec<&[u8]> {
    let mut v: Vec<&[u8]> = d.split(|&c| c == b'\n').collect();
    if d.last() == Some(&b'\n') || d.is_empty() {
        v.pop();
    }
    v
}
/// a name bash and awk read their own way: a path (/), . or .., a new line, a backslash (awk -v), one awk compares as a number
fn odd_name(n: &[u8]) -> bool {
    n.contains(&b'/') || n == b"." || n == b".." || n.iter().any(|c| b"\n\\".contains(c)) || std::str::from_utf8(n).ok().and_then(|s| s.trim().parse::<f64>().ok()).is_some()
}

// ---------- what bash's awk and grep say about the files (pure) ----------

/// unq: a JSON text's quotes taken off
fn unq(v: &[u8]) -> &[u8] {
    if v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"' {
        &v[1..v.len() - 1]
    } else {
        v
    }
}
fn quoted(v: &[u8]) -> bool {
    v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"'
}
fn all_in(s: &[u8], extra: &[u8]) -> bool {
    s.iter().all(|&c| c.is_ascii_alphanumeric() || extra.contains(&c))
}
/// a version or dist-tag from the registry (an npm:name@version alias too)
fn spec_ok(v: &[u8]) -> bool {
    if !quoted(v) {
        return false;
    }
    let mut s = unq(v);
    if let Some(r) = s.strip_prefix(b"npm:") {
        let at = if r.len() > 1 { r[1..].iter().position(|&c| c == b'@').map(|i| i + 1) } else { None };
        let nm = match at {
            None => {
                s = b"";
                r
            }
            Some(i) => {
                s = &r[i + 1..];
                &r[..i]
            }
        };
        let cls: &[u8] = b"._~-";
        let ok = match nm.strip_prefix(b"@") {
            Some(x) => match x.iter().position(|&c| c == b'/') {
                Some(i) => i > 0 && all_in(&x[..i], cls) && !x[i + 1..].is_empty() && all_in(&x[i + 1..], cls),
                None => false,
            },
            None => !nm.is_empty() && all_in(nm, cls),
        };
        if !ok || nm.first().is_some_and(|c| b"._".contains(c)) {
            return false;
        }
    }
    all_in(s, b" .*^~<>=|+-") && s.first() != Some(&b'.')
}
/// npm_registry : the registry in your own ~/.npmrc (an https URL, ending in /), if you set one
fn npm_registry() -> B {
    let Ok(d) = std::fs::read(bp(&cat(&[&env("HOME"), b"/.npmrc"]))) else { return B::new() };
    let ws = |c: &u8| *c == b' ' || *c == b'\t';
    let mut r: Option<B> = None;
    for l in lines(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let t = &l[l.iter().position(|c| !ws(c)).unwrap_or(l.len())..];
        let Some(t) = t.strip_prefix(b"registry") else { continue };
        let t = &t[t.iter().position(|c| !ws(c)).unwrap_or(t.len())..];
        if t.first() != Some(&b'=') {
            continue;
        }
        let i = l.iter().position(|&c| c == b'=').unwrap_or(0) + 1;
        let mut v = &l[i..];
        v = &v[v.iter().position(|c| !ws(c)).unwrap_or(v.len())..];
        while v.last().is_some_and(ws) {
            v = &v[..v.len() - 1];
        }
        r = Some(v.to_vec());
    }
    let Some(r) = r else { return B::new() };
    // ^https://[A-Za-z0-9.-]+(:[0-9]+)?(/[A-Za-z0-9._~%/-]*)?$
    let Some(h) = r.strip_prefix(b"https://") else { return B::new() };
    let e = h.iter().position(|c| !(c.is_ascii_alphanumeric() || b".-".contains(c))).unwrap_or(h.len());
    if e == 0 {
        return B::new();
    }
    let mut x = &h[e..];
    if let Some(p) = x.strip_prefix(b":") {
        let e = p.iter().position(|c| !c.is_ascii_digit()).unwrap_or(p.len());
        if e == 0 {
            return B::new();
        }
        x = &p[e..];
    }
    if !(x.is_empty() || (x[0] == b'/' && all_in(&x[1..], b"._~%/-"))) {
        return B::new();
    }
    if r.ends_with(b"/") {
        r
    } else {
        cat(&[&r, b"/"])
    }
}
/// json.awk -v leaves=1 FILE: its lines; None: it cannot read it
fn leaves(f: &[u8]) -> Option<B> {
    let d = std::fs::read(bp(f)).ok()?;
    crate::json::Doc::parse(&d).ok().map(|x| x.leaves())
}
/// npm_bad SKILLDIR : why kit does not install its npm packages (the first reason; empty: fine)
pub(crate) fn npm_bad(d: &[u8]) -> B {
    let Some(o) = leaves(&cat(&[d, b"/package.json"])) else { return "package.json: 讀不懂".as_bytes().to_vec() };
    for l in lines(&o) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let (nf, val) = (f.len(), f[f.len() - 1]);
        let empty = nf == 2 && (val == b"{}" || val == b"[]");
        if matches!(f[0], b"dependencies" | b"optionalDependencies" | b"peerDependencies" | b"devDependencies") && !empty && (nf != 3 || !spec_ok(val)) {
            return cat(&[b"package.json: ", f[0], b".", f.get(1).copied().unwrap_or(b""), b" = ", unq(val)]);
        }
        if f[0] == b"workspaces" && !empty {
            return cat(&[b"package.json: ", &f[..nf - 1].join(&b'.'), b" = ", unq(val)]); // (folders of their own, anywhere)
        }
        if f[0] == b"overrides" && nf >= 3 && !spec_ok(val) {
            let u = unq(val);
            if !(u.len() >= 2 && u[0] == b'$' && all_in(&u[1..], b"@._/~-")) {
                return cat(&[b"package.json: ", &f[..nf - 1].join(&b'.'), b" = ", u]);
            }
        }
    }
    if !is_file(&cat(&[d, b"/package-lock.json"])) {
        return B::new();
    }
    let Some(o) = leaves(&cat(&[d, b"/package-lock.json"])) else { return "package-lock.json: 讀不懂".as_bytes().to_vec() };
    let reg = npm_registry();
    // every package (lockfile v2/v3 "packages", or v1 "dependencies"): a tarball on registry.npmjs.org (or your ~/.npmrc
    // registry), with integrity; never a link; bundled ones come inside their parent's tarball
    struct E {
        v1: bool,
        lab: B,
        f: Vec<(B, B)>,
    }
    let mut ord: Vec<E> = Vec::new();
    let mut has = false;
    let at = |v1: bool, lab: &[u8], ord: &mut Vec<E>| -> usize {
        match ord.iter().position(|e| e.v1 == v1 && e.lab == lab) {
            Some(i) => i,
            None => {
                ord.push(E { v1, lab: lab.to_vec(), f: Vec::new() });
                ord.len() - 1
            }
        }
    };
    let set = |e: &mut E, k: &[u8], v: &[u8]| match e.f.iter_mut().find(|x| x.0 == k) {
        Some(x) => x.1 = v.to_vec(),
        None => e.f.push((k.to_vec(), v.to_vec())),
    };
    for l in lines(&o) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let nf = f.len();
        if f[0] == b"packages" && nf >= 3 {
            if f[1].is_empty() {
                continue;
            }
            let i = at(false, f[1], &mut ord);
            if nf == 4 {
                set(&mut ord[i], f[2], f[3]);
            }
            has = true;
            continue;
        }
        if f[0] == b"dependencies" && nf >= 4 {
            let mut lab = cat(&[b"node_modules/", f[1]]);
            let mut i = 3; // awk's $i
            while i + 2 < nf && f[i - 1] == b"dependencies" {
                lab = cat(&[&lab, b"/node_modules/", f[i]]);
                i += 2;
            }
            let j = at(true, &lab, &mut ord);
            if i == nf - 1 {
                set(&mut ord[j], f[i - 1], f[nf - 1]);
            }
        }
    }
    let tarball_ok = |v: &[u8]| -> bool {
        if !quoted(v) {
            return false;
        }
        let s = unq(v);
        let s = if let Some(x) = s.strip_prefix(b"https://registry.npmjs.org/") {
            x
        } else if !reg.is_empty() && s.starts_with(&reg) {
            &s[reg.len()..]
        } else {
            return false;
        };
        s.len() >= 5 && s.ends_with(b".tgz") && all_in(s, b"@._~%+/-") && s.windows(3).any(|w| w == b"/-/")
    };
    for e in &ord {
        if has == e.v1 {
            continue; // (a lock with "packages": only those count)
        }
        let g = |k: &[u8]| e.f.iter().find(|x| x.0 == k).map_or(&b""[..], |x| &x.1[..]);
        if g(b"link") == b"true" {
            return cat(&[b"package-lock.json: ", &e.lab, b": link"]);
        }
        if g(if e.v1 { b"bundled" } else { b"inBundle" }) == b"true" {
            continue;
        }
        let r = g(b"resolved");
        if !tarball_ok(r) {
            return cat(&[b"package-lock.json: ", &e.lab, b": resolved ", if r.is_empty() { "（沒有）".as_bytes() } else { unq(r) }]);
        }
        let it = g(b"integrity");
        let sha = it.strip_prefix(b"\"sha").map(|x| (x.iter().take_while(|c| c.is_ascii_digit()).count(), x));
        if !sha.is_some_and(|(n, x)| n > 0 && x.get(n) == Some(&b'-')) {
            return cat(&[b"package-lock.json: ", &e.lab, ": 沒有 integrity".as_bytes()]);
        }
    }
    B::new()
}
/// py_reqs_bad FILE : the first line that is not a plain requirement (name[extras] versions ; markers), "N: line"
pub(crate) fn py_reqs_bad(d: &[u8]) -> B {
    let ws = |c: u8| c == b' ' || c == b'\t';
    for (i, raw) in lines(d).into_iter().enumerate() {
        let mut l = raw.strip_suffix(b"\r").unwrap_or(raw);
        // sub(/(^|[ \t])#.*$/, "", l)
        if let Some(h) = (0..l.len()).find(|&j| (j == 0 && l[0] == b'#') || (ws(l[j]) && l.get(j + 1) == Some(&b'#'))) {
            l = &l[..h];
        }
        let st = l.iter().position(|&c| !ws(c)).unwrap_or(l.len());
        let en = l.iter().rposition(|&c| !ws(c)).map_or(st, |e| e + 1);
        let l = &l[st..en.max(st)];
        if l.is_empty() {
            continue;
        }
        let dash = (0..l.len()).any(|j| l[j] == b'-' && (j == 0 || ws(l[j - 1])));
        if dash || !req_ok(l) {
            return cat(&[(i + 1).to_string().as_bytes(), b": ", raw]);
        }
    }
    B::new()
}
/// ^NAME[ \t]*(\[[A-Za-z0-9._, -]*\])?[ \t]*(V([ \t]*,[ \t]*V)*)?[ \t]*(;[marker chars]*)?$
/// NAME [A-Za-z0-9]([A-Za-z0-9._-]*[A-Za-z0-9])?, V (===|==|>=|<=|~=|!=|<|>)[ \t]*[A-Za-z0-9.*+!_-]+
fn req_ok(l: &[u8]) -> bool {
    let ws = |c: &u8| *c == b' ' || *c == b'\t';
    let skip = |i: usize| i + l[i..].iter().take_while(|c| ws(c)).count();
    // the name: none of what can follow it ([ blanks = < > ~ ! , ;) is a name character, so the longest run is it
    let n = l.iter().take_while(|c| c.is_ascii_alphanumeric() || b"._-".contains(c)).count();
    if n == 0 || !l[0].is_ascii_alphanumeric() || !l[n - 1].is_ascii_alphanumeric() {
        return false;
    }
    let mut i = skip(n);
    if l.get(i) == Some(&b'[') {
        let e = i + 1 + l[i + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"._, -".contains(c)).count();
        if l.get(e) != Some(&b']') {
            return false;
        }
        i = skip(e + 1);
    }
    // the versions: an operator (the longest that leaves a version after it), a version (its longest run)
    let ver = |i: usize| -> Option<usize> {
        let ops: [&[u8]; 8] = [b"===", b"==", b">=", b"<=", b"~=", b"!=", b"<", b">"];
        let op = ops.iter().find(|o| l[i..].starts_with(o))?;
        let j = skip(i + op.len());
        let k = l[j..].iter().take_while(|c| c.is_ascii_alphanumeric() || b".*+!_-".contains(c)).count();
        (k > 0).then_some(j + k)
    };
    if let Some(e) = ver(i) {
        i = e;
        loop {
            let j = skip(i);
            if l.get(j) != Some(&b',') {
                break;
            }
            match ver(skip(j + 1)) {
                Some(e) => i = e,
                None => return false,
            }
        }
    }
    i = skip(i);
    if l.get(i) == Some(&b';') {
        return l[i + 1..].iter().all(|c| c.is_ascii_alphanumeric() || b"_.<>=!~\"() \t'".contains(c));
    }
    i == l.len()
}
/// pkgs_need SKILLDIR : it has npm packages to install (and does not bring them itself)
pub(crate) fn pkgs_need(d: &[u8]) -> bool {
    if !is_file(&cat(&[d, b"/package.json"])) || is_dir(&cat(&[d, b"/node_modules"])) {
        return false;
    }
    let v = std::fs::read(bp(&cat(&[d, b"/package.json"]))).ok().and_then(|x| crate::json::Doc::parse(&x).ok()).and_then(|x| x.get(b"dependencies", b"")).unwrap_or_default();
    let v: B = v.into_iter().filter(|c| !b" \t\r\n".contains(c)).collect();
    !v.is_empty() && v != b"{}"
}
/// pypkgs_need SKILLDIR : it has a requirements.txt naming something (and no .venv of its own); None: one grep reads its
/// own way (a NUL, not UTF-8)
pub(crate) fn pypkgs_need(d: &[u8]) -> Option<bool> {
    let f = cat(&[d, b"/requirements.txt"]);
    if !is_file(&f) {
        return Some(false);
    }
    let v = cat(&[d, b"/.venv"]);
    if is_dir(&v) && !std::fs::symlink_metadata(bp(&v)).is_ok_and(|m| m.file_type().is_symlink()) {
        return Some(false);
    }
    let t = std::fs::read(bp(&f)).unwrap_or_default();
    if t.contains(&0) || std::str::from_utf8(&t).is_err() {
        return None;
    }
    // grep -qvE '^[[:space:]]*(#.*)?$'
    Some(lines(&t).iter().any(|l| {
        let r = &l[l.iter().position(|c| !b" \t\n\x0b\x0c\r".contains(c)).unwrap_or(l.len())..];
        !r.is_empty() && r[0] != b'#'
    }))
}
/// deps_fresh SKILLDIR STORE : the store has this skill's npm packages, for this package.json (and lock)
pub(crate) fn deps_fresh(d: &[u8], s: &[u8]) -> bool {
    is_dir(&cat(&[s, b"/node_modules"]))
        && same(&cat(&[d, b"/package.json"]), &cat(&[s, b"/.kit-src/package.json"]))
        && if is_file(&cat(&[d, b"/package-lock.json"])) {
            same(&cat(&[d, b"/package-lock.json"]), &cat(&[s, b"/.kit-src/package-lock.json"]))
        } else {
            !is_file(&cat(&[s, b"/.kit-src/package-lock.json"]))
        }
}
pub(crate) fn pydeps_fresh(d: &[u8], s: &[u8]) -> bool {
    is_x(&cat(&[s, VPY])) && same(&cat(&[d, b"/requirements.txt"]), &cat(&[s, b"/.kit-src/requirements.txt"]))
}
/// pkgs_cmd : npm ci with a lock (the exact versions), else npm install
pub(crate) fn pkgs_cmd(d: &[u8]) -> Vec<B> {
    let mut v: Vec<B> = vec![b"npm".to_vec(), if is_file(&cat(&[d, b"/package-lock.json"])) { b"ci".to_vec() } else { b"install".to_vec() }];
    v.extend(NPM_FLAGS.iter().map(|x| x.as_bytes().to_vec()));
    v
}

// ---------- what it does ----------

/// mkdir -p, cp, rm -rf, mv as bash runs them (their own words when they fail); Windows: done here, as kit.ps1's
/// Ensure-Dir, Copy-Item, Remove-Store and Move-Item (a link never followed: std's remove_dir_all takes a junction out)
fn shell(a: &[B]) -> bool {
    #[cfg(windows)]
    {
        let last = bp(a.last().map_or(&b""[..], |x| &x[..]));
        let ok = match a[0].as_slice() {
            b"mkdir" => std::fs::create_dir_all(&last).map(|_| ()),
            b"rm" => match std::fs::symlink_metadata(&last) {
                Ok(m) if m.is_dir() => std::fs::remove_dir_all(&last),
                Ok(_) => std::fs::remove_file(&last),
                Err(_) => Ok(()),
            },
            b"cp" => {
                let src = bp(&a[1]);
                let dst = if a[2].ends_with(b"/") { last.join(src.file_name().unwrap_or_default()) } else { last };
                std::fs::copy(&src, &dst).map(|_| ())
            }
            b"mv" => std::fs::rename(bp(&a[1]), &last),
            _ => return run(a, None),
        };
        if let Err(e) = &ok {
            warn(&cat(&[&a[0], b": ", a.last().map_or(&b""[..], |x| &x[..]), b": ", e.to_string().as_bytes()]));
        }
        ok.is_ok()
    }
    #[cfg(unix)]
    run(a, None)
}
/// $(mktemp -d T) on Windows: T's XXXXXX each a letter or digit, a folder that was not there; None: it could not
#[cfg(windows)]
fn mktemp_win(t: &[u8]) -> Option<B> {
    let pre = t.strip_suffix(b"XXXXXX")?;
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()) as u64 ^ ((std::process::id() as u64) << 20);
    const AL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    (0..100u64).find_map(|n| {
        let mut x = seed.wrapping_add(n.wrapping_mul(0x9e3779b97f4a7c15)).wrapping_mul(6364136223846793005);
        let mut d = pre.to_vec();
        for _ in 0..6 {
            d.push(AL[(x % AL.len() as u64) as usize]);
            x /= AL.len() as u64;
        }
        std::fs::create_dir(bp(&d)).is_ok().then_some(d)
    })
}
/// a name or file bash reads its own way: Ok(3) (bash's); Windows: the source's own words (find_item's) said, Ok(3)
/// (main says it, exit 1)
fn odd3(e: &[u8]) -> R<i32> {
    if cfg!(windows) {
        use std::io::Write;
        let _ = std::io::stderr().lock().write_all(e);
    }
    Ok(3)
}

/// what on_exit takes away (KIT_TMPDIR, KIT_STAGE, KIT_PIP_STORE's venv back) and the lock
struct D {
    conf: B,
    lock: Option<PathBuf>,
    tmp: Option<B>,
    stage: Option<B>,
    pip: Option<B>,
    dry: bool,
}
impl D {
    fn die<T>(&self, m: &[u8]) -> R<T> {
        warn(m);
        Err(1)
    }
    /// a command as bash runs it (its words straight out), then bash's trap: Err(130) after a signal
    fn sh(&self, a: &[&[u8]]) -> R<bool> {
        let v: Vec<B> = a.iter().map(|x| x.to_vec()).collect();
        let ok = shell(&v);
        if stopped() {
            return Err(130);
        }
        Ok(ok)
    }
    fn sh_in(&self, a: &[B], dir: &[u8]) -> R<bool> {
        let ok = run(a, Some(dir));
        if stopped() {
            return Err(130);
        }
        Ok(ok)
    }
    /// $(mktemp -d TEMPLATE): its words straight out; None: it failed
    fn mktemp(&self, t: &[u8]) -> R<Option<B>> {
        #[cfg(windows)]
        return Ok(mktemp_win(t));
        #[cfg(unix)]
        let o = crate::tool::cmd(b"mktemp").arg("-d").arg(bp(t)).stderr(std::process::Stdio::inherit()).output();
        #[cfg(unix)]
        if stopped() {
            return Err(130);
        }
        #[cfg(unix)]
        Ok(o.ok().filter(|o| o.status.success()).map(|o| strip_nl(o.stdout)))
    }
    /// pip_back STORE : a pip install that did not finish: the venv kit had before goes back in its place
    fn pip_back(&self, s: &[u8]) {
        shell(&[b"rm".to_vec(), b"-rf".to_vec(), s.to_vec()]);
        let old = cat(&[s, b".old"]);
        if exists(&old) {
            shell(&[b"mv".to_vec(), old, s.to_vec()]);
        }
    }
    /// on_exit: the temporary folders, a venv half made (the old one back), the lock unless unix/kit goes on with it
    fn on_exit(&mut self, keep_lock: bool) {
        for t in [self.tmp.take(), self.stage.take()].into_iter().flatten() {
            shell(&[b"rm".to_vec(), b"-rf".to_vec(), t]);
        }
        if let Some(s) = self.pip.take() {
            self.pip_back(&s);
        }
        if let Some(l) = self.lock.take() {
            if keep_lock {
                let _ = std::fs::remove_file(l.with_file_name("sync.lock.rs")); // (unix/kit's now: it lets it go)
            } else {
                crate::agents::lock_free(&l);
            }
        }
    }

    /// install_npm SKILLDIR STORE
    fn install_npm(&mut self, d: &[u8], s: &[u8]) -> R<()> {
        let bad = npm_bad(d);
        if !bad.is_empty() {
            return self.die(&cat(&["kit 不裝這些 npm 套件（只能裝 npm registry 上的版本，不能是 git、網址、檔案或連結）：".as_bytes(), &bad]));
        }
        if cmd_v(b"npm").is_none() {
            return self.die("要先有 Node.js（npm）：Kit 清單上按 Node.js 的「安裝」，或打 kit install-tool node".as_bytes());
        }
        let argv = pkgs_cmd(d);
        say(&cat(&["kit：在 ".as_bytes(), s, " 執行 ".as_bytes(), &argv.join(&b' '), "（不跑套件自己的安裝程式）".as_bytes()]));
        if self.dry {
            return Ok(());
        }
        // built in a folder of its own next to the store (gone again when npm fails or kit is stopped), then swapped in
        let up = &s[..s.iter().rposition(|&c| c == b'/').unwrap_or(s.len())];
        let new = if self.sh(&[b"mkdir", b"-p", up])? { self.mktemp(&cat(&[s, b".new.XXXXXX"]))? } else { None };
        let Some(new) = new else { return self.die(&cat(&["沒辦法在 ".as_bytes(), up, " 建立暫存資料夾".as_bytes()])) };
        self.tmp = Some(new.clone());
        if !(self.sh(&[b"mkdir", b"-p", &cat(&[&new, b"/.kit-src"])])? && self.sh(&[b"cp", &cat(&[d, b"/package.json"]), &cat(&[&new, b"/"])])?) {
            return self.die(&cat(&["沒辦法寫 ".as_bytes(), &new]));
        }
        let lock = cat(&[d, b"/package-lock.json"]);
        if is_file(&lock) {
            self.sh(&[b"cp", &lock, &cat(&[&new, b"/"])])?;
        }
        if !self.sh_in(&argv, &new)? {
            return self.die("裝套件失敗（上面是 npm 說的原因）".as_bytes());
        }
        self.sh(&[b"cp", &cat(&[d, b"/package.json"]), &cat(&[&new, b"/.kit-src/"])])?;
        if is_file(&lock) {
            self.sh(&[b"cp", &lock, &cat(&[&new, b"/.kit-src/"])])?;
        }
        self.sh(&[b"rm", b"-rf", s])?;
        if !self.sh(&[b"mv", &new, s])? {
            return self.die(&cat(&["沒辦法把套件放到 ".as_bytes(), s]));
        }
        self.tmp = None;
        Ok(())
    }
    /// install_pip SKILLDIR STORE
    fn install_pip(&mut self, d: &[u8], s: &[u8]) -> R<()> {
        let bad = py_reqs_bad(&std::fs::read(bp(&cat(&[d, b"/requirements.txt"]))).unwrap_or_default());
        if !bad.is_empty() {
            return self.die(&cat(&["requirements.txt 有 kit 不接受的寫法（只能寫套件名和版本）：第 ".as_bytes(), &bad]));
        }
        if prog_path(PY).is_none() {
            return self.die("要先有 Python：Kit 清單上按 Python 的「安裝」，或打 kit install-tool python".as_bytes());
        }
        say(&cat(&["kit：在 ".as_bytes(), s, " 執行 ".as_bytes(), PY, " -m venv venv，再用它的 python ".as_bytes(), PIP_ARGS.as_bytes(), "（只裝現成的 wheel，不跑套件的安裝程式）".as_bytes()]));
        if self.dry {
            return Ok(());
        }
        // a venv remembers its own path: built where it stays, the old one kept until it works; failing or stopped, the old
        // one goes back (on_exit). An .old left over: that install never finished.
        let old = cat(&[s, b".old"]);
        if exists(&old) {
            self.pip_back(s);
            if stopped() {
                return Err(130);
            }
        }
        if exists(s) && !self.sh(&[b"mv", s, &old])? {
            return self.die(&cat(&["沒辦法搬開舊的 ".as_bytes(), s]));
        }
        self.pip = Some(s.to_vec());
        let req = cat(&[d, b"/requirements.txt"]);
        if !(self.sh(&[b"mkdir", b"-p", &cat(&[s, b"/.kit-src"])])? && self.sh(&[b"cp", &req, &cat(&[s, b"/"])])?) {
            return self.die(&cat(&["沒辦法建立 ".as_bytes(), s]));
        }
        let w = |x: &str| x.split(' ').map(|w| w.as_bytes().to_vec()).collect::<Vec<B>>();
        if !self.sh_in(&[PY.to_vec(), b"-m".to_vec(), b"venv".to_vec(), b"venv".to_vec()], s)? {
            return self.die("沒辦法建立 Python 的 venv（上面是原因；Debian/Ubuntu 可能要先裝 python3-venv）".as_bytes());
        }
        // venv/bin/python in the store: given as a path from / (where a relative one is looked for is Rust's own choice)
        let abs = if cfg!(windows) { bp(s).is_absolute() } else { s.first() == Some(&b'/') };
        let mut py = vec![cat(&[&if abs { B::new() } else { cat(&[&crate::sh::pwd(), b"/"]) }, s, VPY])];
        py.extend(w(PIP_ARGS));
        if !self.sh_in(&py, s)? {
            return self.die("裝套件失敗（上面是 pip 說的原因；只能裝有現成 wheel 的套件）".as_bytes());
        }
        if !self.sh(&[b"cp", &req, &cat(&[s, b"/.kit-src/"])])? {
            return self.die(&cat(&["沒辦法寫 ".as_bytes(), s]));
        }
        self.pip = None;
        self.sh(&[b"rm", b"-rf", &old])?;
        Ok(())
    }
    /// link_copies NAME : every copy of skill NAME kit put (the account, Codex and omp, each folder's own) gets the links
    fn link_copies(&self, n: &[u8], dirs: &[B]) {
        let conf = bp(&self.conf);
        let st = crate::items::State::from_conf(&conf);
        let home = env("HOME");
        let cd = env("CLAUDE_CONFIG_DIR");
        let claude = if cd.is_empty() { cat(&[&home, b"/.claude"]) } else { cd };
        let link = |dst: B| crate::sync_skills::link_deps(&conf, n, &bp(&dst));
        if !st.get(b"skill", n).is_empty() {
            link(cat(&[&claude, b"/skills/", n]));
        }
        if !st.get(b"skill.agents", n).is_empty() {
            link(cat(&[&home, b"/.agents/skills/", n]));
        }
        for d in dirs {
            if !st.get(&cat(&[b"dir:", d, b":skill"]), n).is_empty() {
                link(cat(&[d, b"/.claude/skills/", n]));
            }
            if !st.get(&cat(&[b"dir:", d, b":skill.agents"]), n).is_empty() {
                link(cat(&[d, b"/.agents/skills/", n]));
            }
        }
    }

    /// cmd_install_deps ARGS : its exit code (3: bash's, nothing said or written yet)
    fn go(&mut self, a: &[B]) -> R<i32> {
        if a.len() == 2 && a[0] == b"mcp" && a[1] != b"npm" && a[1] != b"pip" {
            return self.mcp(&a[1]);
        }
        let a = if a.len() >= 2 && a[0] == b"skill" { &a[1..] } else { a };
        let (mut n, mut only) = (B::new(), B::new());
        for x in a {
            if x == b"npm" || x == b"pip" {
                if !only.is_empty() || n.is_empty() {
                    return self.die(USAGE.as_bytes());
                }
                only = x.clone();
            } else if x.is_empty() || x[0] == b'-' {
                return self.die(USAGE.as_bytes());
            } else {
                if !n.is_empty() {
                    return self.die(USAGE.as_bytes());
                }
                n = x.clone();
            }
        }
        if n.is_empty() {
            return self.die(USAGE.as_bytes());
        }
        if !crate::sh::valid_name(&n) {
            return self.die(&cat(&["名字只能用小寫英文、數字和 -：".as_bytes(), &n])); // (deps/, pydeps/: kit's folders named by it)
        }
        let dirs = crate::sync_codex::dirs_registered(&self.conf);
        if cfg!(unix) && (odd_name(&n) || dirs.iter().any(|d| d.contains(&b'\\'))) {
            return Ok(3);
        }
        let mut ck = Ck::from_env();
        let p = match ck.find_item(b"skill", &n) {
            Ok(p) if ck.err.is_empty() => p,
            _ => return odd3(&ck.err),
        };
        let Some(p) = p else { return self.die(&cat(&["找不到 skill ".as_bytes(), &n, "（打 kit list 看有哪些）".as_bytes()])) };
        let d = p[..p.len() - b"/SKILL.md".len()].to_vec();
        let (store, pystore) = (cat(&[&self.conf, b"/deps/", &n]), cat(&[&self.conf, b"/pydeps/", &n]));
        let npm_on = only != b"pip" && pkgs_need(&d);
        let py_on = if only != b"npm" {
            match pypkgs_need(&d) {
                Some(x) => x,
                None => return Ok(3),
            }
        } else {
            false
        };
        if npm_on {
            if deps_fresh(&d, &store) {
                say(&cat(&["kit：".as_bytes(), &n, " 的 npm 套件已經裝好了".as_bytes()]));
            } else {
                self.install_npm(&d, &store)?;
                if !self.dry {
                    say(&cat(&["kit：".as_bytes(), &n, " 的 npm 套件裝好了".as_bytes()]));
                }
            }
        }
        if py_on {
            if pydeps_fresh(&d, &pystore) {
                say(&cat(&["kit：".as_bytes(), &n, " 的 Python 套件已經裝好了".as_bytes()]));
            } else {
                self.install_pip(&d, &pystore)?;
                if !self.dry {
                    say(&cat(&["kit：".as_bytes(), &n, " 的 Python 套件裝好了".as_bytes()]));
                }
            }
        }
        if !npm_on && !py_on {
            say(&cat(&["kit：".as_bytes(), &n, " 不用另外裝套件".as_bytes()]));
            return Ok(0);
        }
        if self.dry || !is_file(&cat(&[&self.conf, b"/machine.yaml"])) {
            return Ok(0);
        }
        // every copy kit put gets the links; the account's instructions the python line: unix/kit (apply_rules)
        self.link_copies(&n, &dirs);
        Ok(4)
    }
    /// mcp_install NAME : its npm or Python package, the pinned version, in $KIT_CONF/mcp-deps/<name>
    fn mcp(&mut self, n: &[u8]) -> R<i32> {
        if !crate::sh::valid_name(n) {
            return self.die(&cat(&["名字只能用小寫英文、數字和 -：".as_bytes(), n])); // (mcp-deps/: kit's folder named by it)
        }
        if cfg!(unix) && odd_name(n) {
            return Ok(3);
        }
        let mut ck = Ck::from_env();
        let p = match ck.find_item(b"mcp", n) {
            Ok(p) if ck.err.is_empty() => p,
            _ => return odd3(&ck.err),
        };
        let Some(p) = p else { return self.die(&cat(&["找不到 mcp ".as_bytes(), n, "（打 kit list 看有哪些）".as_bytes()])) };
        let base = p.rsplit(|&c| c == b'/').next().unwrap_or(&p);
        let name = base.strip_suffix(b".yaml").unwrap_or(base);
        let info = match ck.mcp_info(&p, name, true) {
            Ok(i) if ck.err.is_empty() => i,
            _ => return odd3(&ck.err),
        };
        let line = info.split(|&c| c == b'\n').find(|l| l.split(|&c| c == b'\t').next() == Some(b"P"));
        let f: Vec<B> = match line {
            Some(l) => match l.strip_prefix(b"P\t") {
                Some(r) => r.split(|&c| c == b'\t').map(|x| x.to_vec()).collect(),
                None => return Ok(3),
            },
            None => vec![B::new(); 7],
        };
        if f.len() != 7 {
            return Ok(3); // (a field with a tab in it: read's last name takes the rest)
        }
        let (kind, pkg, ver, bin, bad) = (&f[0], &f[1], &f[2], &f[4], &f[6]);
        if kind.is_empty() {
            say(&cat(&["kit：mcp ".as_bytes(), n, " 不用另外裝套件".as_bytes()]));
            return Ok(0);
        }
        if !bad.is_empty() {
            return self.die(&cat(&["kit 不幫 mcp ".as_bytes(), n, " 裝套件：".as_bytes(), bad, "（它照樣在啟動時下載）".as_bytes()]));
        }
        if ver.is_empty() {
            return self.die(&cat(&["mcp ".as_bytes(), n, " 的套件 ".as_bytes(), pkg, " 沒有固定版本：kit 只裝固定的版本（在 mcp/".as_bytes(), n, ".yaml 寫成 ".as_bytes(), pkg, "@版本）".as_bytes()]));
        }
        let s = cat(&[&self.conf, b"/mcp-deps/", n]);
        let lib = crate::tool::kit_lib();
        let conf = bp(&self.conf);
        let key = [n.to_vec(), kind.clone(), pkg.clone(), ver.clone(), bin.clone()];
        if crate::list::mcp_installed(&conf, &lib, &key) {
            say(&cat(&["kit：mcp ".as_bytes(), n, " 的套件已經裝好了（".as_bytes(), pkg, b" ", ver, "）".as_bytes()]));
        } else {
            let t = crate::os::tmp().into_os_string().into_encoded_bytes(); // (${TMPDIR:-/tmp}; Windows: TMPDIR, else %TEMP%)
            let Some(stage) = self.mktemp(&cat(&[&t, b"/kit-mcp.XXXXXX"]))? else { return self.die("沒辦法建立暫存資料夾".as_bytes()) };
            self.stage = Some(stage.clone());
            // json_str: \ " and TAB escaped
            let js = |x: &[u8]| {
                let mut o = vec![b'"'];
                for &c in x {
                    match c {
                        b'\\' => o.extend_from_slice(b"\\\\"),
                        b'"' => o.extend_from_slice(b"\\\""),
                        b'\t' => o.extend_from_slice(b"\\t"),
                        _ => o.push(c),
                    }
                }
                o.push(b'"');
                o
            };
            if kind == b"npm" {
                let pj = cat(&[b"{\"name\": \"kit-mcp-", n, b"\", \"private\": true, \"dependencies\": {", &js(pkg), b": ", &js(ver), b"}}\n"]);
                let _ = std::fs::write(bp(&cat(&[&stage, b"/package.json"])), pj);
                self.install_npm(&stage, &s)?;
            } else {
                let _ = std::fs::write(bp(&cat(&[&stage, b"/requirements.txt"])), cat(&[pkg, b"==", ver, b"\n"]));
                self.install_pip(&stage, &s)?;
            }
            self.sh(&[b"rm", b"-rf", &stage])?;
            self.stage = None;
            if self.dry {
                return Ok(0);
            }
            if !crate::list::mcp_installed(&conf, &lib, &key) {
                let b: &[u8] = if bin.is_empty() { "package.json 的 bin".as_bytes() } else { bin };
                return self.die(&cat(&["裝好了，但找不到 ".as_bytes(), pkg, " 要跑的程式（".as_bytes(), b, "）：照樣在啟動時下載".as_bytes()]));
            }
            say(&cat(&["kit：mcp ".as_bytes(), n, " 的套件裝好了（".as_bytes(), pkg, b" ", ver, "）".as_bytes()]));
        }
        if !is_file(&cat(&[&self.conf, b"/machine.yaml"])) {
            return Ok(0);
        }
        Ok(6) // every tool's MCP setup runs it from there: unix/kit (apply_dirs, apply_claude)
    }
}

/// take_lock : one kit at a time changes state.tsv and the tools' files: $KIT_CONF/sync.lock (one older than 10 minutes:
/// left by a kit that was killed), waited for KIT_LOCK_WAIT seconds (60); Err: busy (said, 1) or a signal (130)
fn take_lock(conf: &Path) -> Result<Option<PathBuf>, i32> {
    if !env("KIT_LOCKED").is_empty() || std::fs::create_dir_all(conf).is_err() {
        return Ok(None);
    }
    let l = conf.join("sync.lock");
    let max: u64 = crate::sh::s(&env("KIT_LOCK_WAIT")).parse().unwrap_or(60);
    let mut i = 0;
    while std::fs::create_dir(&l).is_err() {
        let old = l.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 600);
        if old && std::fs::remove_dir(&l).is_ok() {
            continue;
        }
        i += 1;
        if i > max {
            warn(&cat(&["另一個 kit 正在跑（".as_bytes(), &crate::sh::pb(&l), "），等它跑完再試一次".as_bytes()]));
            return Err(1);
        }
        if i == 3 {
            warn("等另一個 kit 跑完…".as_bytes());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        if stopped() {
            return Err(130);
        }
    }
    crate::agents::lock_mark(&l);
    Ok(Some(l))
}

/// kit-rs install-deps ARGS
pub fn main(a: &[B]) -> i32 {
    traps();
    // what bash reads its own way before anything: its lock's wait, cd's CDPATH, no unix/kit beside kit-rs
    let lw = env("KIT_LOCK_WAIT");
    if cfg!(windows) && !lw.is_empty() && !lw.iter().all(u8::is_ascii_digit) {
        warn("KIT_LOCK_WAIT 要是秒數（只有數字）".as_bytes());
        return 1;
    }
    if (!lw.is_empty() && !lw.iter().all(u8::is_ascii_digit)) || !env("CDPATH").is_empty() || crate::status::kit_lib().as_os_str().is_empty() {
        if cfg!(unix) {
            return crate::task_w::fallback(C);
        }
    }
    let k = crate::Kit::from_env();
    let conf = k.conf.clone().into_os_string().into_encoded_bytes();
    // the lock (not for --hook, as bash's main)
    let lock = if a.first().map(|x| x.as_slice()) == Some(b"--hook") {
        None
    } else {
        match take_lock(&k.conf) {
            Ok(l) => l,
            Err(c) => return c,
        }
    };
    let mut d = D { conf, lock, tmp: None, stage: None, pip: None, dry: !env("KIT_DRY_RUN").is_empty() };
    let c = d.go(a).unwrap_or_else(|c| c);
    if cfg!(windows) {
        d.on_exit(false);
        return match c {
            3 => {
                warn("kit 讀不懂這個 skill 或 MCP 的設定（上面有說的照著修）：什麼都沒裝".as_bytes());
                1
            }
            4 | 6 => {
                // (kit.ps1's Apply-Rules, or Apply-Dirs and Apply-All: kit sync, the lock let go first)
                #[cfg(windows)]
                crate::run::win_sync();
                0
            }
            c => c,
        };
    }
    if c == 3 {
        d.on_exit(false);
        return crate::task_w::fallback(C);
    }
    d.on_exit(c == 4 || c == 6);
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requirements() {
        for ok in [&b"requests==2.32.0"[..], b"rich[jupyter] >=13, <15 ; python_version >= \"3.9\"", b"a", b"a.b-c_d ===1.0", b"x[]"] {
            assert!(req_ok(ok), "{}", String::from_utf8_lossy(ok));
        }
        for bad in [&b"a."[..], b"-e x", b"a @ http://x", b"a==", b"a[b", b"a==1,", b"a;x|y", b"a b"] {
            assert!(!req_ok(bad), "{}", String::from_utf8_lossy(bad));
        }
        assert_eq!(py_reqs_bad(b"# x\nrequests\n--index-url http://e/\n"), b"3: --index-url http://e/");
        assert_eq!(py_reqs_bad(b"a # x\r\n  b  \n"), b"");
        assert!(spec_ok(b"\"^1.2.3\"") && spec_ok(b"\"npm:@s/x@1\"") && !spec_ok(b"\"github:a/b\"") && !spec_ok(b"\"npm:.x@1\"") && !spec_ok(b"1"));
    }
}
