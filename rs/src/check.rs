//! kit check (cmd_check) and check_dirs (kit push, new and collect run it too): the same problems, in the same order,
//! with the same words as unix/kit's. What it cannot read: said, exit 1.
use crate::card::B;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type R<T> = Result<T, &'static str>;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn pb(p: &Path) -> B {
    p.as_os_str().as_encoded_bytes().to_vec()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n')
}
/// $(…): the new lines at its end taken off
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
/// unquoted $(…) in a for: its words (IFS: space, tab, new line)
fn words(b: &[u8]) -> Vec<B> {
    b.split(|&c| ws(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect()
}
/// awk's records: the lines, the last one without its new line too
pub(crate) fn recs(d: &[u8]) -> Vec<&[u8]> {
    if d.is_empty() {
        return Vec::new();
    }
    let d = d.strip_suffix(b"\n").unwrap_or(d);
    d.split(|&c| c == b'\n').collect()
}
fn trim_st(s: &[u8]) -> &[u8] {
    let a = s.iter().position(|&c| c != b' ' && c != b'\t').unwrap_or(s.len());
    let e = s.iter().rposition(|&c| c != b' ' && c != b'\t').map_or(a, |i| i + 1);
    &s[a..e.max(a)]
}
fn lower(s: &[u8]) -> B {
    s.to_ascii_lowercase()
}
fn has(h: &[u8], n: &[u8]) -> bool {
    n.is_empty() || h.windows(n.len()).any(|w| w == n)
}
pub(crate) fn has_ci(h: &[u8], n: &[u8]) -> bool {
    n.is_empty() || h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
}
fn base(p: &[u8]) -> &[u8] {
    // (Windows: \ too, as kit.ps1's [IO.Path]::GetFileName($s.TrimEnd('/', '\')): C:\x\team is team)
    let sep = |c: &u8| *c == b'/' || (cfg!(windows) && *c == b'\\');
    let p = if p.last().is_some_and(sep) { &p[..p.len() - 1] } else { p };
    p.rsplit(sep).next().unwrap_or(p)
}
fn strip_pre<'a>(s: &'a [u8], p: &[u8]) -> &'a [u8] {
    s.strip_prefix(p).unwrap_or(s)
}

// ---------- yaml.awk ----------
/// yaml.awk FILE (frontmatter: -v frontmatter=1): its "path TAB value" lines, and its error line (it stopped there, exit 2)
pub fn yaml(name: &[u8], data: &[u8], frontmatter: bool) -> (Vec<B>, Option<B>) {
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data); // (a UTF-8 BOM off its first line, as yaml.awk: else <BOM>approvals is no approvals)
    let mut out: Vec<B> = Vec::new();
    let (mut ind_s, mut key_s): (Vec<usize>, Vec<B>) = (Vec::new(), Vec::new());
    let (mut in_block, mut block_ind, mut block_path, mut block_text) = (false, 0usize, B::new(), B::new());
    let mut fm_state = if frontmatter { 0 } else { 1 };
    let unquote = |s: &[u8]| -> B {
        if s.len() >= 2 && ((s[0] == b'"' && s[s.len() - 1] == b'"') || (s[0] == b'\'' && s[s.len() - 1] == b'\'')) {
            s[1..s.len() - 1].to_vec()
        } else {
            s.to_vec()
        }
    };
    let lead = |s: &[u8]| s.iter().take_while(|&&c| c == b' ').count();
    let blank = |s: &[u8]| s.iter().all(|&c| c == b' ' || c == b'\t');
    let err = |n: usize, m: &str| Some(cat(&[b"yaml: ", name, format!(":{n}: {m}\n").as_bytes()]));
    let mut fail = None;
    'recs: for (i, l0) in recs(data).into_iter().enumerate() {
        let fnr = i + 1;
        let line = l0.strip_suffix(b"\r").unwrap_or(l0);
        if in_block {
            if blank(line) || lead(line) > block_ind {
                let t = trim_st(line);
                if !t.is_empty() {
                    if !block_text.is_empty() {
                        block_text.push(b' ');
                    }
                    block_text.extend_from_slice(t);
                }
                continue;
            }
            out.push(cat(&[&block_path, b"\t", &block_text]));
            in_block = false;
        }
        if frontmatter {
            if line == b"---" {
                fm_state += 1;
                if fm_state == 2 {
                    break 'recs;
                }
                continue;
            }
            if fm_state == 0 {
                if blank(line) {
                    continue;
                }
                fail = err(fnr, "expected --- at top");
                break;
            }
        }
        // ^[ \t]*(#.*)?$ : blank, or a comment
        if line.iter().find(|&&c| c != b' ' && c != b'\t').map_or(true, |&c| c == b'#') {
            continue;
        }
        let line = strip_comment(line);
        let ind = lead(line);
        let text = &line[ind..];
        while !ind_s.is_empty() && ind <= *ind_s.last().unwrap() {
            ind_s.pop();
            key_s.pop();
        }
        let path_at = |k: &Vec<B>| k.last().cloned().unwrap_or_default();
        if text.starts_with(b"- ") || text == b"-" {
            let item: &[u8] = if text == b"-" { b"" } else { &text[2..] };
            out.push(cat(&[&path_at(&key_s), b"[]\t", &unquote(trim_st(item))]));
            continue;
        }
        let Some(c) = text.iter().position(|&c| c == b':') else {
            fail = err(fnr, "expected key: value");
            break;
        };
        let key = trim_st(&text[..c]);
        let val = trim_st(&text[c + 1..]);
        let p = if key_s.is_empty() { key.to_vec() } else { cat(&[&path_at(&key_s), b".", key]) };
        if val.is_empty() {
            ind_s.push(ind);
            key_s.push(p);
        } else if block_head(val) {
            in_block = true;
            block_ind = ind;
            block_path = p;
            block_text.clear();
        } else if val[0] == b'[' {
            if val[val.len() - 1] != b']' || val.len() == 1 {
                fail = err(fnr, "list must end with ]");
                break;
            }
            flow_list(&mut out, &p, &val[1..val.len() - 1], &unquote);
        } else {
            out.push(cat(&[&p, b"\t", &unquote(val)]));
        }
    }
    if fail.is_none() && in_block {
        out.push(cat(&[&block_path, b"\t", &block_text]));
    }
    (out, fail)
}
/// ^[|>][-+]?[0-9]?$
fn block_head(v: &[u8]) -> bool {
    let mut i = 1;
    if v.is_empty() || !matches!(v[0], b'|' | b'>') {
        return false;
    }
    if i < v.len() && matches!(v[i], b'-' | b'+') {
        i += 1;
    }
    if i < v.len() && v[i].is_ascii_digit() {
        i += 1;
    }
    i == v.len()
}
fn strip_comment(s: &[u8]) -> &[u8] {
    let mut q = 0u8;
    for i in 0..s.len() {
        let c = s[i];
        if q != 0 {
            if c == q {
                q = 0;
            }
            continue;
        }
        if c == b'"' || c == b'\'' {
            q = c;
            continue;
        }
        if c == b'#' && (i == 0 || s[i - 1] == b' ' || s[i - 1] == b'\t') {
            return &s[..i];
        }
    }
    s
}
fn flow_list(out: &mut Vec<B>, p: &[u8], body: &[u8], unquote: &dyn Fn(&[u8]) -> B) {
    if trim_st(body).is_empty() {
        return;
    }
    let (mut q, mut cur) = (0u8, B::new());
    for &c in body {
        if q != 0 {
            cur.push(c);
            if c == q {
                q = 0;
            }
            continue;
        }
        if c == b'"' || c == b'\'' {
            q = c;
            cur.push(c);
            continue;
        }
        if c == b',' {
            out.push(cat(&[p, b"[]\t", &unquote(trim_st(&cur))]));
            cur.clear();
            continue;
        }
        cur.push(c);
    }
    if !trim_st(&cur).is_empty() {
        out.push(cat(&[p, b"[]\t", &unquote(trim_st(&cur))]));
    }
}

// ---------- the glob order: bash sorts what a * matched with strcoll ----------
extern "C" {
    fn setlocale(cat: i32, loc: *const std::ffi::c_char) -> *mut std::ffi::c_char;
    fn strcoll(a: *const std::ffi::c_char, b: *const std::ffi::c_char) -> i32;
}
#[cfg(target_os = "macos")]
const LC_COLLATE: i32 = 1;
#[cfg(not(target_os = "macos"))]
const LC_COLLATE: i32 = 3;
pub(crate) fn coll_sort(v: &mut [B]) {
    static L: std::sync::Once = std::sync::Once::new();
    L.call_once(|| unsafe {
        setlocale(LC_COLLATE, c"".as_ptr());
    });
    let mut cs: Vec<(std::ffi::CString, B)> = v.iter().map(|x| (std::ffi::CString::new(x.clone()).unwrap_or_default(), x.clone())).collect();
    cs.sort_by(|a, b| unsafe { strcoll(a.0.as_ptr(), b.0.as_ptr()) }.cmp(&0));
    for (i, (_, x)) in cs.into_iter().enumerate() {
        v[i] = x;
    }
}
#[cfg(unix)]
extern "C" {
    fn fnmatch(p: *const std::ffi::c_char, s: *const std::ffi::c_char, flags: i32) -> i32;
}
/// fnmatch(P, NAME, 0) == 0
#[cfg(unix)]
fn fnm(p: &std::ffi::CStr, n: &std::ffi::CStr) -> bool {
    unsafe { fnmatch(p.as_ptr(), n.as_ptr(), 0) == 0 }
}
// shortcut: Windows has no fnmatch (and no bash to match): there a word with * ? [ matches only a name the same as it
#[cfg(not(unix))]
fn fnm(p: &std::ffi::CStr, n: &std::ffi::CStr) -> bool {
    p == n
}
#[cfg(target_os = "macos")]
const LC_CTYPE: i32 = 2;
#[cfg(not(target_os = "macos"))]
const LC_CTYPE: i32 = 0;
fn has_glob(w: &[u8]) -> bool {
    w.iter().any(|c| b"*?[".contains(c))
}
/// one word's pathname expansion as bash does it (no nullglob, no dotglob, . and .. never): the matches in strcoll order;
/// none: empty (the word stays as it is)
fn glob_word(w: &[u8]) -> Vec<B> {
    static L: std::sync::Once = std::sync::Once::new();
    L.call_once(|| unsafe {
        setlocale(LC_CTYPE, c"".as_ptr());
    });
    let abs = w.first() == Some(&b'/');
    let parts: Vec<&[u8]> = w.split(|&c| c == b'/').filter(|p| !p.is_empty()).collect();
    let mut have: Vec<B> = vec![if abs { b"/".to_vec() } else { B::new() }];
    for (i, p) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        let mut next = Vec::new();
        for pre in &have {
            if !has_glob(p) {
                let x = cat(&[pre, p]);
                if !last || std::fs::symlink_metadata(bp(&x)).is_ok() {
                    next.push(if last { x } else { cat(&[&x, b"/"]) });
                }
                continue;
            }
            let Ok(cp) = std::ffi::CString::new(p.to_vec()) else { return Vec::new() };
            let dir = if pre.is_empty() { b".".to_vec() } else { pre.clone() };
            let Ok(r) = crate::nf::read_dir(bp(&dir)) else { continue };
            for e in r.filter_map(|e| e.ok()) {
                let n = e.file_name().into_encoded_bytes();
                if n.first() == Some(&b'.') && p.first() != Some(&b'.') {
                    continue;
                }
                let Ok(cn) = std::ffi::CString::new(n.clone()) else { continue };
                if !fnm(&cp, &cn) {
                    continue;
                }
                if !last && !e.path().is_dir() {
                    continue;
                }
                next.push(if last { cat(&[pre, &n]) } else { cat(&[pre, &n, b"/"]) });
            }
        }
        have = next;
    }
    coll_sort(&mut have);
    have
}
/// bash's for x in $V (V unquoted): the words split on blanks and new lines (IFS), each with * ? [ in it expanded against
/// the files here (its matches; none: the word as it is)
pub(crate) fn bash_words(s: &[u8]) -> Vec<B> {
    let mut o = Vec::new();
    for w in s.split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()) {
        let m = if has_glob(w) { glob_word(w) } else { Vec::new() };
        if m.is_empty() {
            o.push(w.to_vec());
        } else {
            o.extend(m);
        }
    }
    o
}
/// "$d"/SUB/*SUFFIX (then REST after the *): the matches, in bash's order (not .names); bash keeps those [ -f ] (or a folder: dir)
pub(crate) fn glob(d: &[u8], sub: &str, suffix: &str, rest: &str) -> Vec<B> {
    let dir = cat(&[d, b"/", sub.as_bytes()]);
    let mut v: Vec<B> = match crate::nf::read_dir(bp(&dir)) {
        Ok(r) => r
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().into_encoded_bytes())
            .filter(|n| n.first() != Some(&b'.') && n.ends_with(suffix.as_bytes()))
            .map(|n| cat(&[&dir, b"/", &n, rest.as_bytes()]))
            .collect(),
        Err(_) => Vec::new(),
    };
    coll_sort(&mut v);
    v
}
pub(crate) fn is_file(p: &[u8]) -> bool {
    std::fs::metadata(bp(p)).is_ok_and(|m| m.is_file())
}
fn is_dir(p: &[u8]) -> bool {
    std::fs::metadata(bp(p)).is_ok_and(|m| m.is_dir())
}

/// grep -I (LC_ALL=C): binary when a NUL comes in what it reads first (BSD grep 32 KiB, GNU 96 KiB), or before its first line ends
pub(crate) fn binary(d: &[u8]) -> bool {
    let first: usize = if cfg!(target_os = "macos") { 32768 } else { 98304 };
    let e = match d.iter().position(|&c| c != b'\n') {
        Some(p) => d[p..].iter().position(|&c| c == b'\n').map_or(d.len(), |q| p + q),
        None => 0,
    };
    d[..d.len().min(first.max(e))].contains(&0)
}

// ---------- check ----------
pub struct Ck {
    pub(crate) machine: PathBuf,
    pub(crate) src: B,
    pub(crate) lib: Option<PathBuf>,
    ci: bool,
    tag: B,
    pub err: B,
    pub probs: usize,
    /// the yaml files a yaml error was said for, each counted once a problem (kit check, push: never "沒問題" past one)
    ybad: Vec<B>,
}

impl Ck {
    pub fn from_env() -> Ck {
        let k = crate::Kit::from_env();
        let env = |n: &str| std::env::var_os(n).map(|v| v.into_encoded_bytes()).filter(|v| !v.is_empty());
        let home = env("HOME").unwrap_or_default();
        let src = env("AGENTKIT_SOURCES").unwrap_or_else(|| crate::sh::join(&home, b"agentkit"));
        // KIT_LIB (status.rs's kit_lib; Windows: kit.ps1's KitLib, the folder of the kit.ps1 that handed this over)
        #[cfg(windows)]
        let lib = env("KIT_RS_PS1").and_then(|s| bp(&s).parent().map(|d| d.to_path_buf()));
        #[cfg(unix)]
        let lib = Some(crate::status::kit_lib()).filter(|d| !d.as_os_str().is_empty());
        Ck {
            machine: k.conf.join("machine.yaml"),
            src,
            lib,
            ci: env("CHECK_CI").is_some(),
            tag: env("PROBLEM_TAG").unwrap_or_else(|| b"kit check".to_vec()),
            err: B::new(),
            probs: 0,
            ybad: Vec::new(),
        }
    }
    fn problem(&mut self, m: &[u8]) {
        self.probs += 1 + m.iter().filter(|&&c| c == b'\n').count();
        self.err.extend_from_slice(&cat(&[&self.tag, b": ", m, b"\n"]));
    }
    fn warn(&mut self, m: &[u8]) {
        self.err.extend_from_slice(&cat(&[b"kit: ", m, b"\n"]));
    }
    /// F's yaml error (or F unreadable), said already: one problem, however many times F is read
    fn yaml_bad(&mut self, f: &[u8]) {
        // (./kit.yaml and its whole path: the same file)
        let k = std::fs::canonicalize(bp(f)).map(|x| pb(&x)).unwrap_or_else(|_| f.to_vec());
        if !self.ybad.contains(&k) {
            self.ybad.push(k);
            self.probs += 1;
        }
    }
    /// yget FILE KEY (its yaml error said, each time, as bash's; a file that is there but cannot be read: an error too)
    pub(crate) fn yget(&mut self, f: &[u8], key: &[u8]) -> Vec<B> {
        let data = match crate::hooks::there(&bp(f)) {
            Ok(Some(d)) => d,
            Ok(None) => return Vec::new(),
            Err(()) => {
                self.err.extend_from_slice(&cat(&[b"yaml: ", f, "：讀不到（權限？）\n".as_bytes()]));
                self.yaml_bad(f);
                return Vec::new();
            }
        };
        let (lines, e) = yaml(f, &data, false);
        if let Some(e) = e {
            self.err.extend_from_slice(&e);
            self.yaml_bad(f);
        }
        let k2 = cat(&[key, b"[]"]);
        lines
            .into_iter()
            .filter_map(|l| {
                let t = l.iter().position(|&c| c == b'\t')?;
                (l[..t] == *key || l[..t] == *k2).then(|| l[t + 1..].to_vec())
            })
            .collect()
    }
    /// $(yget FILE KEY)
    fn yval(&mut self, f: &[u8], key: &[u8]) -> B {
        chomp(self.yget(f, key).join(&b'\n'))
    }
    fn m_file(&self) -> B {
        pb(&self.machine)
    }
    /// src_dirs (its lines)
    pub(crate) fn src_dirs(&mut self) -> R<Vec<B>> {
        let m = self.m_file();
        let mut v = Vec::new();
        for s in self.yget(&m, b"sources") {
            if s.is_empty() {
                return Err("check-odd");
            }
            let d = if is_url(&s) { crate::sh::join(&self.src, src_name(&s)) } else { s };
            v.push(real_dir(&d).unwrap_or(d));
        }
        Ok(v)
    }
    /// why machine.yaml or a source could not be read (a yaml error in err, else src_dirs'), for the words of who stops at it
    pub fn bad(&self) -> B {
        match crate::sh::lines(&self.err).next() {
            Some(e) => cat(&["有一份 yaml 寫壞了，先修好再試：".as_bytes(), e]),
            None => "machine.yaml 的 sources 有空的一行，先修好再試".as_bytes().to_vec(),
        }
    }
    /// machine.yaml and each source's kit.yaml read whole; else why not: what the team asks for (deny rules, required items)
    /// is not known then, and kit sync would take away what it cannot see
    pub(crate) fn sources_bad(&mut self) -> Option<B> {
        self.err.clear();
        let d = self.src_dirs();
        for x in d.iter().flatten() {
            self.yget(&crate::sh::join(x, b"kit.yaml"), b"name");
        }
        (d.is_err() || !self.err.is_empty()).then(|| cat(&[&self.bad(), "（這次沒有套用，已經裝好的都留著）".as_bytes()]))
    }
    /// src_dirs, for the others (its yaml errors in err)
    pub fn src_dirs_pub(&mut self) -> R<Vec<B>> {
        self.src_dirs()
    }
    fn have_machine(&self) -> bool {
        self.machine.is_file()
    }
    /// $(hosts lines … | tr A-Z a-z | awk 'NF && !seen[$0]++')
    fn hosts(&mut self, d: &[u8], allowed: bool) -> R<Vec<B>> {
        let mut raw: Vec<B> = Vec::new();
        let ky = cat(&[d, b"/kit.yaml"]);
        if allowed {
            raw.extend(self.yget(&ky, b"allowed_hosts"));
        }
        raw.extend(self.yget(&ky, b"content_hosts"));
        if self.have_machine() {
            for v in self.src_dirs()? {
                let ky = cat(&[&v, b"/kit.yaml"]);
                if allowed {
                    raw.extend(self.yget(&ky, b"allowed_hosts"));
                }
                raw.extend(self.yget(&ky, b"content_hosts"));
            }
        }
        let mut out: Vec<B> = Vec::new();
        for l in raw.join(&b'\n').split(|&c| c == b'\n') {
            let l = lower(l);
            if l.iter().any(|&c| !ws(c)) && !out.contains(&l) {
                out.push(l);
            }
        }
        Ok(out)
    }

    /// check_dirs DIR... : the problems counted (self.probs), said in self.err. What it cannot read is a problem too (kit push stops
    /// at one), never left out. Err: Windows only (an MCP's yaml: mcp.awk needs awk; kit.ps1 does it)
    pub fn check_dirs(&mut self, dirs: &[B]) -> R<()> {
        match self.check_in(dirs) {
            Err("check-odd") => self.problem("machine.yaml 的 sources 有空的一行，來源和它們的私人字眼讀不全：先修好".as_bytes()),
            r => return r,
        }
        Ok(())
    }
    fn check_in(&mut self, dirs: &[B]) -> R<()> {
        // every item name, from the folders checked and the configured sources
        let mut all: Vec<B> = dirs.to_vec();
        if self.have_machine() {
            all.extend(self.src_dirs()?);
        }
        let mut names: Vec<(B, B)> = Vec::new();
        for d in &all {
            if !is_dir(d) {
                continue;
            }
            let mut add = |k: &str, n: &[u8]| {
                let x = (cat(&[k.as_bytes(), b":", n]), d.clone());
                if !names.contains(&x) {
                    names.push(x);
                }
            };
            for f in glob(d, "rules", ".md", "") {
                if is_file(&f) {
                    add("rule", base(&f).strip_suffix(b".md").unwrap_or(base(&f)));
                }
            }
            for f in glob(d, "skills", "", "/SKILL.md") {
                if is_file(&f) {
                    add("skill", base(&f[..f.len() - 9]));
                }
            }
            for f in glob(d, "mcp", ".yaml", "") {
                if is_file(&f) {
                    add("mcp", base(&f).strip_suffix(b".yaml").unwrap_or(base(&f)));
                }
            }
            for f in glob(d, "agents", ".md", "") {
                if is_file(&f) {
                    add("agent", base(&f).strip_suffix(b".md").unwrap_or(base(&f)));
                }
            }
            for f in glob(d, "plugins", "", "/.claude-plugin/plugin.json") {
                if is_file(&f) {
                    add("plugin", base(&f[..f.len() - 27]));
                }
            }
        }
        let has_name = |k: &str, r: &[u8]| {
            let w = cat(&[k.as_bytes(), b":", r]);
            names.iter().any(|(n, _)| *n == w)
        };
        // the same name in two places
        let mut dup: Vec<(B, B)> = Vec::new();
        for (n, _) in &names {
            if dup.iter().any(|(k, _)| k == n) {
                continue;
            }
            let ds: Vec<&B> = names.iter().filter(|(m, _)| m == n).map(|(_, d)| d).collect();
            if ds.len() > 1 {
                dup.push((n.clone(), ds.iter().flat_map(|d| cat(&[b" ", d])).collect()));
            }
        }
        for (k, v) in dup {
            self.problem(&cat(&["名字重複：".as_bytes(), &k, " 在".as_bytes(), &v]));
        }
        let (pw, bad) = self.private_words(&[])?;
        for b in bad {
            self.problem(&b);
        }
        for d in dirs {
            let d = d.as_slice();
            if !is_dir(d) {
                self.problem(&cat(&["找不到資料夾 ".as_bytes(), d]));
                continue;
            }
            let mhosts = self.hosts(d, true)?;
            let dpre = cat(&[d, b"/"]);
            // format of each item
            let mut fs = glob(d, "skills", "", "/SKILL.md");
            fs.extend(glob(d, "agents", ".md", ""));
            for f in fs {
                if !is_file(&f) {
                    continue;
                }
                let rel = strip_pre(&f, &dpre).to_vec();
                let n: B = if f.ends_with(b"/SKILL.md") { base(&f[..f.len() - 9]).to_vec() } else { base(&f).strip_suffix(b".md").unwrap_or(base(&f)).to_vec() };
                if !crate::sh::valid_name(&n) {
                    self.problem(&cat(&[&rel, ": 名字只能用小寫英文、數字和 -".as_bytes()]));
                }
                let data = crate::nf::read(bp(&f)).unwrap_or_default();
                let first: B = data.split(|&c| c == b'\n').next().unwrap_or(b"").iter().copied().filter(|&c| c != 0 && c != b'\r').collect();
                let fm = if first == b"---" {
                    let (l, e) = yaml(&f, &data, true);
                    e.is_none().then_some(l)
                } else {
                    None
                };
                let Some(fm) = fm else {
                    self.problem(&cat(&[&rel, ": 開頭要有 --- 包起來的 name、description".as_bytes()]));
                    continue;
                };
                let fv = |k: &[u8]| -> B {
                    let k2 = cat(&[k, b"[]\t"]);
                    let k1 = cat(&[k, b"\t"]);
                    chomp(fm.iter().filter_map(|l| if l.starts_with(&k1) { Some(l[k1.len()..].to_vec()) } else if l.starts_with(&k2) { Some(l[k2.len()..].to_vec()) } else { None }).collect::<Vec<B>>().join(&b'\n'))
                };
                if fv(b"name") != n {
                    self.problem(&cat(&[&rel, ": name 要寫 ".as_bytes(), &n]));
                }
                if fv(b"description").is_empty() {
                    self.problem(&cat(&[&rel, ": 少了 description".as_bytes()]));
                }
                if has(&f, b"/agents/") {
                    if let Err(why) = crate::wake::said(&fm) {
                        self.problem(&cat(&[&rel, ": wake: ".as_bytes(), why.as_bytes()]));
                    }
                    for (k, v) in [("rule", "rules"), ("skill", "skills"), ("mcp", "mcp"), ("plugin", "plugins")] {
                        for r in words(&fv(v.as_bytes())) {
                            if !has_name(k, &r) {
                                self.problem(&cat(&[&rel, ": 找不到 ".as_bytes(), k.as_bytes(), b":", &r]));
                            }
                        }
                    }
                    // (#756, t10v on 937389d4) tools.only takes WebFetch(domain:host) and no other ( ): kit run refuses the rest
                    if let Some(t) = crate::run::only_bad(&fv(b"tools.only").split(|c| *c == b'\n').collect::<Vec<_>>().join(&b',')) {
                        self.problem(&cat(&[&rel, ": tools.only 只認 WebFetch(domain:網域) 這一種括號寫法：".as_bytes(), &t]));
                    }
                    // (#825, t10v) tools.allow: kit run refuses what allow_bad refuses; said here before it reaches a tab
                    let lines = |k: &[u8]| fv(k).split(|c| *c == b'\n').map(<[u8]>::to_vec).collect::<Vec<_>>();
                    let ms = words(&fv(b"mcp"));
                    // (#1150) a tool on the MCP's own list (env: …_MCP_ONLY: a,b) and not in tools.only is denied at each call (run.rs
                    // only_hooks), and a plugin that calls it says nothing: found only when a person asked why. None of the
                    // server's in tools.only: all run. In tools.deny: left out on purpose
                    let only = lines(b"tools.only").join(&b',');
                    if let Some((t, why)) = crate::seen::bad(&lines(b"tools.seen_urls"), &only, &ms.iter().map(|m| m.as_slice()).collect::<Vec<_>>()) {
                        self.problem(&cat(&[&rel, ": tools.seen_urls 不收 ".as_bytes(), &t, "：".as_bytes(), why.as_bytes()]));
                    }
                    let only: Vec<&[u8]> = only.split(|c| *c == b',').map(<[u8]>::trim_ascii).collect();
                    let deny = lines(b"tools.deny").join(&b',');
                    let deny: Vec<&[u8]> = deny.split(|c| *c == b',').map(<[u8]>::trim_ascii).collect();
                    for m in &ms {
                        let pre = cat(&[b"mcp__", m, b"__"]);
                        if !only.iter().any(|o| o.starts_with(&pre)) {
                            continue;
                        }
                        let mf = cat(&[d, b"/mcp/", m, b".yaml"]);
                        let listed = crate::nf::read(bp(&mf)).map(|t| yaml(&mf, &t, false).0).unwrap_or_default();
                        for l in listed.iter().filter(|l| l.starts_with(b"env.")) {
                            let Some((k, v)) = l.iter().position(|c| *c == b'\t').map(|i| (&l[..i], &l[i + 1..])) else { continue };
                            if !k.ends_with(b"_MCP_ONLY") {
                                continue;
                            }
                            for t in v.split(|c| *c == b',').map(<[u8]>::trim_ascii).filter(|t| !t.is_empty()) {
                                let t = cat(&[&pre, t]);
                                if !only.iter().chain(&deny).any(|o| *o == t || o.strip_suffix(b"*").is_some_and(|p| t.starts_with(p))) {
                                    self.problem(&cat(&[&rel, ": tools.only 少了 ".as_bytes(), &t, "（mcp/".as_bytes(), m, ".yaml 的 ".as_bytes(), &k[4..], " 有開）：叫了會被擋。要用就加進 tools.only，不用就從那個名單拿掉".as_bytes()]));
                                }
                            }
                        }
                    }
                    if let Some((t, why)) = crate::run::allow_bad(&lines(b"tools.allow"), &lines(b"tools.deny"), &ms.iter().map(|m| m.as_slice()).collect::<Vec<_>>()) {
                        self.problem(&cat(&[&rel, ": tools.allow 不收 ".as_bytes(), &t, "：".as_bytes(), why.as_bytes()]));
                    } else if let Some((t, why)) = crate::run::allow_unlisted(self, d, &lines(b"tools.allow")) {
                        // (kit run's second check: the names on the list this source signed)
                        self.problem(&cat(&[&rel, ": tools.allow 不收 ".as_bytes(), &t, "：".as_bytes(), why.as_bytes()]));
                    }
                }
            }
            for f in glob(d, "plugins", "", "/") {
                if !is_file(&cat(&[&f, b".claude-plugin/plugin.json"])) {
                    continue;
                }
                let rel = strip_pre(&f, &dpre).to_vec();
                if !crate::sh::valid_name(base(&f)) {
                    self.problem(&cat(&[rel.strip_suffix(b"/").unwrap_or(&rel), ": 名字只能用小寫英文、數字和 -".as_bytes()]));
                }
            }
            for f in glob(d, "rules", ".md", "") {
                if !is_file(&f) {
                    continue;
                }
                let rel = strip_pre(&f, &dpre).to_vec();
                if !crate::sh::valid_name(base(&f).strip_suffix(b".md").unwrap_or(base(&f))) {
                    self.problem(&cat(&[&rel, ": 名字只能用小寫英文、數字和 -".as_bytes()]));
                }
                if std::fs::metadata(bp(&f)).map_or(0, |m| m.len()) == 0 {
                    self.problem(&cat(&[&rel, ": 是空的".as_bytes()]));
                }
            }
            for f in glob(d, "mcp", ".yaml", "") {
                if !is_file(&f) {
                    continue;
                }
                let rel = strip_pre(&f, &dpre).to_vec();
                let n = base(&f).strip_suffix(b".yaml").unwrap_or(base(&f)).to_vec();
                if !crate::sh::valid_name(&n) {
                    self.problem(&cat(&[&rel, ": 名字只能用小寫英文、數字和 -".as_bytes()]));
                }
                let t = self.yget(&f, b"type").into_iter().next().unwrap_or_default();
                match if t.is_empty() { &b"stdio"[..] } else { &t[..] } {
                    b"stdio" => {
                        if self.yval(&f, b"command").is_empty() {
                            self.problem(&cat(&[&rel, ": 少了 command".as_bytes()]));
                        }
                    }
                    b"http" | b"sse" => {
                        if self.yval(&f, b"url").is_empty() {
                            self.problem(&cat(&[&rel, ": 少了 url".as_bytes()]));
                        }
                        if !self.yval(&f, b"command").is_empty() {
                            self.problem(&cat(&[&rel, ": 有 type: http 或 sse（網址的 MCP）就不要 command".as_bytes()]));
                        }
                    }
                    _ => self.problem(&cat(&[&rel, ": type 只能是 stdio、http 或 sse".as_bytes()])),
                }
                // a secret written in the source (the value is never printed): it goes in an environment variable
                let xs = self.mcp_x(&f, &n)?;
                for x in xs {
                    // while IFS=TAB read -r w v
                    let t = |s: &[u8]| -> B { let a = s.iter().position(|&c| c != b'\t').unwrap_or(s.len()); let e = s.iter().rposition(|&c| c != b'\t').map_or(a, |i| i + 1); s[a..e.max(a)].to_vec() };
                    let x = t(&x);
                    let (w, v) = match x.iter().position(|&c| c == b'\t') {
                        Some(i) => (x[..i].to_vec(), t(&x[i..])),
                        None => (x.clone(), B::new()),
                    };
                    let (w, v) = (&w[..], &v[..]);
                    self.problem(&cat(&[&rel, b": ", w, " 看起來是密碼或 token，不能寫在來源裡：改成 ${".as_bytes(), v, "}，值放在每台電腦自己的環境變數".as_bytes()]));
                }
                let mut vs = words(&self.yval(&f, b"command"));
                vs.extend(words(&self.yval(&f, b"args")));
                for v in vs {
                    if v.starts_with(b"git+") || v.starts_with(b"github:") || v.starts_with(b"git@") {
                        self.problem(&cat(&[&rel, ": MCP 只能從公司允許的套件來源裝，不能用 ".as_bytes(), &v, " 這種寫法".as_bytes()]));
                    } else if let Some(i) = crate::sh::index_of(&v, b"://") {
                        let mut h = &v[i + 3..];
                        if let Some(a) = h.iter().position(|&c| c == b'@' || c == b'/') {
                            if h[a] == b'@' {
                                h = &h[a + 1..];
                            }
                        }
                        let h = lower(&h[..h.iter().position(|c| b":/?#".contains(c)).unwrap_or(h.len())]);
                        let ok = if h.is_empty() { mhosts.is_empty() } else { mhosts.contains(&h) };
                        if !ok {
                            self.problem(&cat(&[&rel, ": MCP 只能從公司允許的套件來源裝：".as_bytes(), &h, " 不在 allowed_hosts 或 content_hosts".as_bytes()]));
                        }
                    }
                }
            }
            let ky = cat(&[d, b"/kit.yaml"]);
            if is_file(&ky) {
                let m = self.yval(&ky, b"push");
                if !(m.is_empty() || m == b"pr" || m == b"direct") {
                    self.problem("kit.yaml: push 只能是 pr 或 direct".as_bytes());
                }
                for k in ["rule", "skill", "mcp", "plugin"] {
                    let mut refs = words(&self.yval(&ky, format!("required.{k}s").as_bytes()));
                    refs.extend(words(&self.yval(&ky, format!("recommended.{k}s").as_bytes())));
                    for r in refs {
                        if has_name(k, &r) {
                            continue;
                        }
                        if self.ci && !self.yval(&ky, b"include").is_empty() {
                            self.warn(&cat(&[b"kit.yaml: ", k.as_bytes(), b":", &r, " 不在這個 repo（應該在 include 的來源）".as_bytes()]));
                        } else {
                            self.problem(&cat(&["kit.yaml: 找不到 ".as_bytes(), k.as_bytes(), b":", &r]));
                        }
                    }
                }
            }
            // files: no git inside, no links, text only
            let mut w = Walk::default();
            w.walk(&bp(d), b"", 1, false);
            let ix = if cfg!(windows) { ps_order(d) } else { Default::default() };
            if cfg!(windows) {
                w.a.sort_by_key(|(r, _, _)| ix.get(r).copied().unwrap_or(usize::MAX)); // (kit.ps1's Walk-Tree order)
            } else {
                // (bash's find | sort: byte order, not the file system's (ext4's is not tmpfs's))
                w.a.sort_by(|x, y| x.0.cmp(&y.0));
                w.git.sort();
            }
            let mut lines: Vec<B> = std::mem::take(&mut w.bad);
            for (rel, link, file) in &w.a {
                if cached(rel) {
                    continue;
                }
                if *link {
                    lines.push(cat(&[rel, ": 不能放捷徑（symlink）".as_bytes()]));
                } else if *file {
                    if base(rel) == b".gitmodules" {
                        lines.push(cat(&[rel, ": 不能用 git submodule".as_bytes()]));
                    }
                    match crate::nf::read(bp(&cat(&[&dpre, rel]))) {
                        Ok(d) if !d.is_empty() && binary(&d) => lines.push(cat(&[rel, ": 只能放文字檔".as_bytes()])),
                        Ok(_) => {}
                        Err(_) => lines.push(cat(&[rel, ": 讀不到，沒辦法檢查".as_bytes()])),
                    }
                }
            }
            for g in &w.git {
                lines.push(cat(&[g, ": 裡面不能有別的 git repo".as_bytes()]));
            }
            for l in lines {
                self.problem(&l);
            }
            // URLs only to content_hosts (when the source lists them); private words (only the place, never the word), not
            // in a source its kit.yaml calls private. bash: grep's two passes; Windows: kit.ps1's one, each file in its Walk-Tree
            // order, a line's URLs then its words
            let hosts = self.hosts(d, false)?;
            let pw_on = !pw.is_empty() && self.yval_quiet(&ky, b"private") != b"true";
            let pw_line = |l: &[u8]| pw.iter().any(|w| has_ci(l, w));
            if cfg!(windows) {
                let mut fs = grep_files(d, false, true);
                fs.sort_by_key(|(p, _)| ix.get(strip_pre(p, &dpre)).copied().unwrap_or(usize::MAX));
                for (path, lines) in fs {
                    let pw_here = pw_on && base(&path) != b"private-words.txt";
                    for (no, l) in lines {
                        if !hosts.is_empty() {
                            self.url_problems(&hosts, &dpre, &path, no, &l);
                        }
                        if pw_here && pw_line(&l) {
                            self.problem(&cat(&[strip_pre(&path, &dpre), b":", no.to_string().as_bytes(), ": 有不該公開的字".as_bytes()]));
                        }
                    }
                }
            } else {
                // (bash's tree_files | xargs grep: the files in byte order)
                let sorted = |pw: bool| {
                    let mut f = grep_files(d, pw, true);
                    f.sort_by(|x, y| x.0.cmp(&y.0));
                    f
                };
                if !hosts.is_empty() {
                    for (path, lines) in sorted(false) {
                        for (no, l) in lines {
                            self.url_problems(&hosts, &dpre, &path, no, &l);
                        }
                    }
                }
                if pw_on {
                    for (path, lines) in sorted(true) {
                        for (no, l) in lines {
                            if pw_line(&l) {
                                let line = cat(&[&path, b":", no.to_string().as_bytes()]);
                                self.problem(&cat(&[strip_pre(&line, &dpre), ": 有不該公開的字".as_bytes()]));
                            }
                        }
                    }
                }
            }
            if pw_on {
                for (rel, _, _) in &w.a {
                    if !cached(rel) && pw.iter().any(|w| has_ci(rel, w)) {
                        self.problem(&cat(&[rel, ": 檔名有不該公開的字".as_bytes()]));
                    }
                }
            }
            // --ci: commit author emails
            if self.ci && is_dir(&cat(&[d, b"/.git"])) {
                let v = self.yval(&ky, b"author_domains");
                if !v.is_empty() {
                    let range = match std::env::var("KIT_CI_BASE").ok().filter(|s| !s.is_empty()) {
                        Some(b) => format!("{b}..HEAD"),
                        None => "-1".into(),
                    };
                    let o = Command::new("git").arg("-C").arg(bp(d)).args(["log", "--format=%h %ae", &range]).stdin(Stdio::null()).stderr(Stdio::null()).output();
                    let o = o.map(|o| o.stdout).unwrap_or_default();
                    for l in recs(&o) {
                        // while read -r h line
                        let t = trim_ifs(l);
                        let i = t.iter().position(|&c| ws(c)).unwrap_or(t.len());
                        let (h, rest) = (t[..i].to_vec(), trim_ifs(&t[i..]).to_vec());
                        let dom = rest.rsplit(|&c| c == b'@').next().unwrap_or(&rest).to_vec();
                        if !v.split(|&c| c == b'\n').any(|x| x.eq_ignore_ascii_case(&dom)) {
                            self.problem(&cat(&[b"commit ", &h, ": 作者 email 不是公司網域".as_bytes()]));
                        }
                    }
                }
            }
        }
        Ok(())
    }
    /// $(yget FILE KEY 2>/dev/null)
    fn yval_quiet(&mut self, f: &[u8], key: &[u8]) -> B {
        let n = self.err.len();
        let v = self.yval(f, key);
        self.err.truncate(n);
        v
    }
    /// private_words [DIR...]: nonblank lines of the private word lists (this machine, the sources, DIRs), # and on taken off, trimmed,
    /// once each; and why a list could not be read (a list not there: none), for the caller to stop at
    pub(crate) fn private_words(&mut self, more: &[B]) -> R<(Vec<B>, Vec<B>)> {
        let m = self.m_file();
        let mut bad: Vec<B> = Vec::new();
        match read_if_there(&m) {
            Ok(Some(d)) if yaml(&m, &d, false).1.is_none() => {}
            Ok(None) => {}
            _ => bad.push(cat(&[&m, " 寫壞了或讀不到，來源和它們的私人字眼讀不全：先修好".as_bytes()])),
        }
        let mut dirs: Vec<B> = vec![pb(&crate::Kit::from_env().conf)];
        if self.have_machine() {
            dirs.extend(self.src_dirs()?);
        }
        dirs.extend_from_slice(more);
        let mut all = B::new();
        for d in dirs {
            let f = cat(&[&d, b"/private-words.txt"]);
            match read_if_there(&f) {
                Ok(w) => all.extend(w.unwrap_or_default()),
                Err(_) => bad.push(cat(&[&f, " 讀不到，沒辦法檢查私人字眼：先修好".as_bytes()])),
            }
            all.push(b'\n'); // (a list whose last line has no newline: the next one's first word is not part of it)
        }
        let mut out: Vec<B> = Vec::new();
        for l in recs(&all) {
            let l = &l[..l.iter().position(|&c| c == b'#').unwrap_or(l.len())];
            let sp = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r');
            let a = l.iter().position(|c| !sp(c)).unwrap_or(l.len());
            let e = l.iter().rposition(|c| !sp(c)).map_or(a, |i| i + 1);
            let l = l[a..e.max(a)].to_vec();
            if l.iter().any(|&c| !ws(c)) && !out.contains(&l) {
                out.push(l);
            }
        }
        Ok((out, bad))
    }
    /// a line's URLs whose host is not in HOSTS: said (bash's grep … | while read -r f n h)
    fn url_problems(&mut self, hosts: &[B], dpre: &[u8], path: &B, no: usize, l: &[u8]) {
        for u in urls(l) {
            let line = cat(&[&path, b":", no.to_string().as_bytes(), b":", &u]);
            // (Windows: kit.ps1's, the path, line and URL as they are: C:\… has a colon of its own)
            let v = if cfg!(windows) { &u[..] } else { line.splitn(3, |&c| c == b':').nth(2).unwrap_or(b"") }; // ${line#*:*:}
            let h = url_host(v);
            if hosts.contains(&h) {
                continue;
            }
            // echo "${line%%:*}" "$(… | cut -d: -f2)" "$h" | while read -r f n h
            let f1 = line.split(|&c| c == b':').next().unwrap_or(b"");
            let f2 = line.split(|&c| c == b':').nth(1).unwrap_or(b"");
            let e = cat(&[f1, b" ", f2, b" ", &h]);
            let (f, n, h) = if cfg!(windows) { (path.clone(), no.to_string().into_bytes(), h) } else { read3(&e) };
            self.problem(&cat(&[strip_pre(&f, &dpre), b":", &n, ": 網址 ".as_bytes(), &h, " 不在 content_hosts".as_bytes()]));
        }
    }
    /// mcp_info FILE 2>/dev/null | its X lines' "where TAB var"
    fn mcp_x(&mut self, f: &[u8], name: &[u8]) -> R<Vec<B>> {
        let o = self.mcp_info(f, name, false)?;
        Ok(recs(&o)
            .into_iter()
            .filter_map(|l| {
                let mut p = l.split(|&c| c == b'\t');
                (p.next()? == b"X").then(|| cat(&[p.next().unwrap_or(b""), b"\t", p.next().unwrap_or(b"")]))
            })
            .collect())
    }
    /// mcp_info FILE : yaml.awk's lines through mcp.awk -v mode=yaml (mcp.rs, no awk); SAY: yaml.awk's error said (in err)
    pub(crate) fn mcp_info(&mut self, f: &[u8], name: &[u8], say: bool) -> R<B> {
        let data = crate::nf::read(bp(f)).unwrap_or_default();
        let (lines, e) = yaml(f, &data, false);
        if let (true, Some(e)) = (say, e) {
            self.err.extend_from_slice(&e);
        }
        let mut input = B::new();
        for l in lines {
            input.extend_from_slice(&l);
            input.push(b'\n');
        }
        Ok(crate::mcp::yaml_info(&input, name))
    }
}

/// FILE's bytes; None: not there (a link to nothing is there, and not read)
fn read_if_there(f: &[u8]) -> std::io::Result<Option<B>> {
    match std::fs::symlink_metadata(bp(f)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => crate::nf::read(bp(f)).map(Some),
    }
}
fn trim_ifs(s: &[u8]) -> &[u8] {
    let a = s.iter().position(|&c| !ws(c)).unwrap_or(s.len());
    let e = s.iter().rposition(|&c| !ws(c)).map_or(a, |i| i + 1);
    &s[a..e.max(a)]
}
/// read -r a b c (IFS default): the first two words, the rest
fn read3(s: &[u8]) -> (B, B, B) {
    let mut t = trim_ifs(s);
    let w = |t: &mut &[u8]| -> B {
        let i = t.iter().position(|&c| ws(c)).unwrap_or(t.len());
        let x = t[..i].to_vec();
        *t = trim_ifs(&t[i..]);
        x
    };
    let a = w(&mut t);
    let b = w(&mut t);
    (a, b, t.to_vec())
}
/// url_host: the scheme, user@, and from : or / on taken off, lower case
pub(crate) fn url_host(u: &[u8]) -> B {
    let mut s = u;
    // ^[A-Za-z][A-Za-z0-9+.-]*://
    if s.first().is_some_and(|c| c.is_ascii_alphabetic()) {
        let i = 1 + s[1..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"+.-".contains(c)).count();
        if s[i..].starts_with(b"://") {
            s = &s[i + 3..];
        }
    }
    if let Some(a) = s.iter().position(|&c| c == b'@' || c == b'/') {
        if s[a] == b'@' {
            s = &s[a + 1..];
        }
    }
    lower(&s[..s.iter().position(|c| b":/".contains(c)).unwrap_or(s.len())])
}
/// grep -oE '(https?|ssh|git)://[^][ "<>()`']+|git@[A-Za-z0-9.-]+:' on one line: the matches, leftmost longest
fn urls(l: &[u8]) -> Vec<B> {
    let mut out = Vec::new();
    let mut i = 0;
    let rest = |c: u8| !b"[] \"<>()`'".contains(&c);
    while i < l.len() {
        let s = &l[i..];
        let mut m = 0;
        for p in [&b"https://"[..], b"http://", b"ssh://", b"git://"] {
            if s.starts_with(p) {
                let n = s[p.len()..].iter().take_while(|&&c| rest(c)).count();
                if n > 0 {
                    m = m.max(p.len() + n);
                }
            }
        }
        if s.starts_with(b"git@") {
            let n = s[4..].iter().take_while(|c| c.is_ascii_alphanumeric() || b".-".contains(c)).count();
            if n > 0 && s.get(4 + n) == Some(&b':') {
                m = m.max(4 + n + 1);
            }
        }
        if m > 0 {
            out.push(s[..m].to_vec());
            i += m;
        } else {
            i += 1;
        }
    }
    out
}
/// a Python cache (CACHE_RE): __pycache__ a part of its path, or .pyc / .pyo
fn cached(rel: &[u8]) -> bool {
    rel.split(|&c| c == b'/').any(|p| p == b"__pycache__") || rel.ends_with(b".pyc") || rel.ends_with(b".pyo")
}
/// grep -rnI[iF] … --exclude-dir=.git --exclude-dir=__pycache__ --exclude='*.py[co]' [--exclude=private-words.txt] DIR:
/// each file it reads (in its order) and its lines (numbered from 1); EX false: none of those --exclude (kit export-self's)
pub(crate) fn grep_files(d: &[u8], pw: bool, ex: bool) -> Vec<(B, Vec<(usize, B)>)> {
    let mut out = Vec::new();
    fn go(dir: &[u8], pw: bool, ex: bool, out: &mut Vec<(B, Vec<(usize, B)>)>) {
        let Ok(r) = crate::nf::read_dir(bp(dir)) else { return };
        for e in r.filter_map(|e| e.ok()) {
            let n = e.file_name().into_encoded_bytes();
            let p = cat(&[dir, b"/", &n]);
            let Ok(m) = std::fs::symlink_metadata(bp(&p)) else { continue };
            if m.is_dir() {
                if !ex || (n != b".git" && n != b"__pycache__") {
                    go(&p, pw, ex, out);
                }
            } else if m.is_file() {
                if ex && (n.ends_with(b".pyc") || n.ends_with(b".pyo") || (pw && n == b"private-words.txt")) {
                    continue;
                }
                let data = crate::nf::read(bp(&p)).unwrap_or_default();
                if binary(&data) {
                    continue;
                }
                let ls: Vec<(usize, B)> = recs(&data).into_iter().enumerate().map(|(i, l)| (i + 1, l.to_vec())).collect();
                out.push((p, ls));
            }
        }
    }
    go(d, pw, ex, &mut out);
    out
}
/// (Windows) kit.ps1's Walk-Tree order, each path to its place: a folder's entries (its folders, then its files), then the
/// last folder of them first (a stack); .git, links and Python's caches not entered
fn ps_order(d: &[u8]) -> std::collections::HashMap<B, usize> {
    let (mut o, mut st) = (std::collections::HashMap::new(), vec![B::new()]);
    while let Some(pre) = st.pop() {
        let Ok(r) = crate::nf::read_dir(bp(&cat(&[d, b"/", &pre]))) else { continue };
        let mut es: Vec<(B, bool, bool)> = r.filter_map(|e| e.ok()).map(|e| (e.file_name().into_encoded_bytes(), e.path().is_dir(), e.file_type().is_ok_and(|t| t.is_symlink()))).collect();
        es.sort_by_key(|e| !e.1); // (Get-ChildItem: folders first, each part in the folder's own order)
        for (n, dir, link) in es {
            let rel = cat(&[&pre, &n]);
            if cached(&rel) {
                continue;
            }
            let k = o.len();
            o.insert(rel.clone(), k);
            if dir && n != b".git" && !link {
                st.push(cat(&[&rel, b"/"]));
            }
        }
    }
    o
}
#[derive(Default)]
struct Walk {
    /// find . -mindepth 1 \( -name .git -prune -o -print \): (path, a link, a file)
    a: Vec<(B, bool, bool)>,
    /// find . -mindepth 2 -name .git
    git: Vec<B>,
    /// what it could not read, or a name of two lines: problems
    bad: Vec<B>,
}
impl Walk {
    fn walk(&mut self, dir: &Path, pre: &[u8], depth: usize, in_git: bool) {
        let Ok(r) = crate::nf::read_dir(dir) else {
            self.bad.push(cat(&[if pre.is_empty() { b"." } else { pre }, ": 讀不了這個資料夾，沒辦法檢查".as_bytes()]));
            return;
        };
        for e in r {
            let Ok(e) = e else {
                self.bad.push(cat(&[if pre.is_empty() { b"." } else { pre }, ": 這個資料夾沒讀完，沒辦法檢查".as_bytes()]));
                break;
            };
            let n = e.file_name().into_encoded_bytes();
            let rel = cat(&[pre, &n]);
            if n.contains(&b'\n') && !in_git {
                self.bad.push(cat(&[&rel.iter().map(|&c| if c == b'\n' { b' ' } else { c }).collect::<B>(), ": 名字裡不能有換行".as_bytes()]));
            }
            let Ok(m) = std::fs::symlink_metadata(e.path()) else {
                self.bad.push(cat(&[&rel, ": 讀不到，沒辦法檢查".as_bytes()]));
                continue;
            };
            let git = in_git || n == b".git";
            if n == b".git" && depth >= 2 {
                self.git.push(rel.clone());
            }
            if !git {
                self.a.push((rel.clone(), m.file_type().is_symlink(), m.is_file()));
            }
            if m.is_dir() {
                self.walk(&e.path(), &cat(&[&rel, b"/"]), depth + 1, git);
            }
        }
    }
}

/// is_url: scheme://…, user@host:path, host:path (not C:, a path)
pub fn is_url(s: &[u8]) -> bool {
    if crate::sh::index_of(s, b"://").is_some() {
        return true;
    }
    if let Some(a) = s.iter().position(|&c| c == b'@') {
        if s[a + 1..].contains(&b':') {
            return true;
        }
    }
    let drive = s.len() >= 2 && s[0].is_ascii_alphabetic() && s[1] == b':' && (s.len() == 2 || s[2] == b'\\' || s[2] == b'/');
    if drive || s.starts_with(b"/") || s.starts_with(b"./") || s.starts_with(b"../") || s.starts_with(b"~") {
        return false;
    }
    match s.iter().position(|&c| c == b':') {
        Some(i) => !(i == 0 || s[..i].contains(&b'/')),
        None => false,
    }
}
/// basename X .git
pub(crate) fn src_name(s: &[u8]) -> &[u8] {
    let b = base(s);
    match b.strip_suffix(b".git") {
        Some(x) if !x.is_empty() => x,
        _ => b,
    }
}
/// Windows: canonicalize's \\?\ taken off (\\?\UNC\ made \\), as kit.ps1's Canon-Dir has the path; elsewhere as it is
fn plain(b: B) -> B {
    #[cfg(windows)]
    {
        if let Some(r) = b.strip_prefix(br"\\?\UNC\") {
            return cat(&[br"\\", r]);
        }
        if let Some(r) = b.strip_prefix(br"\\?\") {
            return r.to_vec();
        }
    }
    b
}
/// real_dir: (CDPATH= cd DIR && pwd -P)
pub fn real_dir(d: &[u8]) -> Option<B> {
    if d.is_empty() {
        return None;
    }
    let p = bp(d);
    // (bash's cd: a .. taken off the logical path first)
    let lp = if d.split(|&c| c == b'/').any(|x| x == b"..") {
        let mut v: Vec<&[u8]> = Vec::new();
        let pwd = crate::sh::pwd();
        let full = if d[0] == b'/' { d.to_vec() } else { cat(&[&pwd, b"/", d]) };
        for x in full.split(|&c| c == b'/') {
            match x {
                b"" | b"." => {}
                b".." => {
                    v.pop();
                }
                _ => v.push(x),
            }
        }
        Some(bp(&cat(&[b"/", &v.join(&b'/')])))
    } else {
        None
    };
    for q in lp.iter().chain(std::iter::once(&p)) {
        if q.is_dir() {
            if let Ok(c) = std::fs::canonicalize(q) {
                return Some(plain(pb(&c)));
            }
        }
    }
    None
}

fn put(o: &[u8], e: &[u8]) {
    use std::io::Write;
    let _ = std::io::stderr().lock().write_all(e);
    let mut so = std::io::stdout().lock();
    let _ = so.write_all(o).and_then(|_| so.flush());
}

/// kit-rs check-dirs DIR... (check_dirs, for unix/kit): the problems said on stderr, their count on stdout
pub fn dirs_main(a: &[B]) -> i32 {
    let mut c = Ck::from_env();
    match c.check_dirs(a) {
        Ok(()) => {
            put(format!("{}\n", c.probs).as_bytes(), &c.err);
            0
        }
        Err(code) => crate::task_w::refuse_code(code),
    }
}

/// kit-rs check [--ci] [DIR...] (cmd_check); kit check --diff [--cached | BASE]: what the change adds, for Windows (winlint.rs)
pub fn main(a: &[B]) -> i32 {
    if a.first().is_some_and(|x| x == b"--diff") {
        return crate::winlint::main(&a[1..]);
    }
    let mut c = Ck::from_env();
    let mut dirs: Vec<B> = Vec::new();
    for x in a {
        if x == b"--ci" {
            c.ci = true;
        } else if x.first() == Some(&b'-') {
            put(b"", &cat(&["kit: 不認得 ".as_bytes(), x, b"\n"]));
            return 1;
        } else {
            dirs.push(real_dir(x).unwrap_or_else(|| x.clone()));
        }
    }
    if dirs.is_empty() {
        if Path::new("./kit.yaml").is_file() || c.ci {
            let cd = pb(&std::env::current_dir().unwrap_or_default());
            // (Windows: kit.ps1's Canon-Dir: the folder a junction or link here stands for, as src_dirs has it)
            dirs.push(if cfg!(windows) { real_dir(&cd).unwrap_or(cd) } else { cd });
        } else {
            if !c.have_machine() {
                put(b"", "kit: 還沒設定：先打  kit init <網址或資料夾>\n".as_bytes());
                return 1;
            }
            match c.src_dirs() {
                Ok(v) if v.is_empty() => dirs.push(B::new()),
                Ok(v) => dirs = v,
                Err(_) => {} // (check_dirs says it)
            }
        }
    }
    if let Err(code) = c.check_dirs(&dirs) {
        return crate::task_w::refuse_code(code);
    }
    if c.probs == 0 {
        let quiet = std::env::var_os("QUIET").is_some_and(|v| !v.is_empty());
        let o = if quiet { String::new() } else { format!("kit check：沒問題（{} 個來源）\n", dirs.len()) };
        put(o.as_bytes(), &c.err);
        0
    } else {
        let e = cat(&[&c.err, format!("kit check：{} 個問題\n", c.probs).as_bytes()]);
        put(b"", &e);
        1
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn yaml_like_awk() {
        let (l, e) = yaml(b"f", b"a: 1 # c\nb:\n  - x\n  - 'y z'\nc: [p, \"q, r\", ]\nd: |\n  one\n  two\ne:\n  f: g\n", false);
        assert!(e.is_none());
        let s: Vec<String> = l.iter().map(|x| String::from_utf8_lossy(x).into()).collect();
        assert_eq!(s, ["a\t1", "b[]\tx", "b[]\ty z", "c[]\tp", "c[]\tq, r", "d\tone two", "e.f\tg"]);
        let (_, e) = yaml(b"f", b"a: 1\nnope\n", false);
        assert_eq!(e.unwrap(), b"yaml: f:2: expected key: value\n");
        let (l, e) = yaml(b"f", b"---\nname: x\n---\nbody: no\n", true);
        assert!(e.is_none());
        assert_eq!(l, vec![b"name\tx".to_vec()]);
    }
    #[test]
    fn url_parts() {
        assert_eq!(urls(b"see https://A.com/x) and git@h.io:r.git"), vec![b"https://A.com/x".to_vec(), b"git@h.io:".to_vec()]);
        assert_eq!(url_host(b"https://u:p@A.com:8/x"), b"a.com");
        assert_eq!(url_host(b"git@h.io:"), b"h.io");
        assert!(is_url(b"git@x:y") && is_url(b"h:p") && !is_url(b"/a:b") && !is_url(b"C:/x"));
        assert!(binary(b"a\0b") && !binary(b"text\n") && !binary(b""));
    }
}
