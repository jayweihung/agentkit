//! kit collect in Rust (#291): unix/kit's cmd_collect and what it leans on (collect_dates, collect_plugin, collect_allowed,
//! collect_scan, collect_license, collect_cached, collect_keep, remote_sha, skill_dirs, lock_get, lock_set, yaml_list_add,
//! web_repo, url_id, check_maintainer, target_dir): the same words, exit codes, files and git calls. Another author's skill
//! or plugin copied into a source (text files only, its LICENSE with it), third_party.lock written; --look: what it would
//! take, as JSON on stdout (all else on stderr); --dates: the upstream dates asked for. unix/kit hands it over at its top.
//! Exit 0; 1: stopped (said).
use crate::card::B;
use crate::check::{is_url, real_dir, url_host, Ck};
use crate::json::Doc;
use crate::sh::json_s as js;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const LOCK_HEAD: &[u8] = b"# third_party.lock - written by kit collect; name url path ref commit license date [skip] [upstream-date]";
const PARTS: [&[u8]; 8] = [b".claude-plugin", b".codex-plugin", b"skills", b"commands", b"agents", b"hooks", b".mcp.json", b"package.json"];
/// what kit collect counts as a file that runs (besides the executable ones)
const RUNS: [&[u8]; 11] = [b".sh", b".py", b".js", b".mjs", b".cjs", b".ts", b".ps1", b".rb", b".pl", b".bat", b".cmd"];

/// the top folders a plugin's files name as ${CLAUDE_PLUGIN_ROOT}/<folder>/.. (or ${<ITS OWN>_PLUGIN_ROOT}): the tools load them
/// too (prompts/, scripts/)
/// (a folder only, IS_DIR: "${CLAUDE_PLUGIN_ROOT}/run.sh" quoted inside JSON reads as run.sh\ (t1h); a top file is not taken)
fn root_refs(d: &[u8], parts: &mut Vec<B>, is_dir: &dyn Fn(&[u8]) -> bool) {
    // ${CLAUDE_PLUGIN_ROOT}/x/, "${CLAUDE_PLUGIN_ROOT}"/x/ (scripts, hooks), $CLAUDE_PLUGIN_ROOT/x/, and \ on Windows
    // (any *PLUGIN_ROOT: a skill may set its own, ${RUST_REVIEW_PLUGIN_ROOT}/scripts/)
    let pre = b"PLUGIN_ROOT";
    let mut at = 0;
    while let Some(j) = d[at..].windows(pre.len()).position(|w| w == pre) {
        at += j + pre.len();
        // after it: }, a quote (\" inside JSON), then / or \ (\\ inside JSON)
        for c in [&b"}"[..], b"\\\"", b"\""] {
            if d[at..].starts_with(c) {
                at += c.len();
            }
        }
        let sep = |at: usize| if d[at..].starts_with(b"\\\\") { 2 } else { usize::from(matches!(d.get(at), Some(b'/' | b'\\'))) };
        if sep(at) > 0 {
            at += sep(at);
            let n: B = d[at..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"-_.".contains(c)).copied().collect();
            // a folder: ${CLAUDE_PLUGIN_ROOT}/x.md is a file named in the text, not a part to take
            if sep(at + n.len()) > 0 && !n.iter().all(|&c| c == b'.') && n != b".git" && !parts.contains(&n) && is_dir(&n) {
                parts.push(n);
            }
        }
    }
}

/// Err: the exit code (1: stopped, said)
type R<T> = Result<T, i32>;

pub(crate) fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
pub(crate) fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
pub(crate) fn pb(p: &Path) -> B {
    p.as_os_str().as_encoded_bytes().to_vec()
}
pub(crate) fn env(n: &str) -> B {
    std::env::var_os(n).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
pub(crate) fn is_file(p: &[u8]) -> bool {
    bp(p).is_file()
}
pub(crate) fn is_dir(p: &[u8]) -> bool {
    bp(p).is_dir()
}
/// [ -e P ] (a link: what it points at)
pub(crate) fn exists(p: &[u8]) -> bool {
    bp(p).exists()
}
pub(crate) fn is_link(p: &[u8]) -> bool {
    std::fs::symlink_metadata(bp(p)).is_ok_and(|m| m.file_type().is_symlink())
}
fn has(s: &[u8], t: &[u8]) -> bool {
    crate::sh::index_of(s, t).is_some()
}
/// basename X (Windows: a \ ends a folder's name too, as Split-Path -Leaf)
pub(crate) fn basename(x: &[u8]) -> B {
    let sep = |c: &u8| *c == b'/' || (cfg!(windows) && *c == b'\\');
    let mut s = x;
    while s.len() > 1 && s.last().is_some_and(sep) {
        s = &s[..s.len() - 1];
    }
    if s.len() == 1 && sep(&s[0]) {
        return s.to_vec();
    }
    s.rsplit(sep).next().unwrap_or(s).to_vec()
}
/// printf %.12s
fn p12(v: &[u8]) -> &[u8] {
    &v[..v.len().min(12)]
}
fn glob_ch(s: &[u8]) -> bool {
    s.iter().any(|c| b"*?[".contains(c))
}
/// $x unquoted: its words (blanks, tabs and new lines between)
fn words(s: &[u8]) -> Vec<B> {
    s.split(|&c| c == b' ' || c == b'\t' || c == b'\n').filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect()
}
/// awk's records: the lines, the last one without its new line too
fn recs(d: &[u8]) -> Vec<&[u8]> {
    if d.is_empty() {
        return Vec::new();
    }
    d.strip_suffix(b"\n").unwrap_or(d).split(|&c| c == b'\n').collect()
}
/// cut -f K of one line (no tab in it: the whole line)
fn cut_f(l: &[u8], k: usize) -> B {
    if !l.contains(&b'\t') {
        return l.to_vec();
    }
    l.split(|&c| c == b'\t').nth(k - 1).unwrap_or(b"").to_vec()
}
fn non_ascii(s: &[u8]) -> bool {
    s.iter().any(|&c| c >= 0x80)
}

/// url_id: host/path of a git URL, without scheme, user, .git or trailing /
pub(crate) fn url_id(u: &[u8]) -> B {
    let mut s = u;
    let i = s.iter().take_while(|c| c.is_ascii_lowercase() || **c == b'+').count();
    if i > 0 && s[i..].starts_with(b"://") {
        s = &s[i + 3..];
    }
    if let Some(k) = s.iter().position(|&c| c == b'@' || c == b'/') {
        if s[k] == b'@' {
            s = &s[k + 1..];
        }
    }
    let mut v = s.to_vec();
    if let Some(k) = v.iter().position(|&c| c == b'/' || c == b':') {
        if v[k] == b':' && k > 0 {
            v[k] = b'/';
        }
    }
    while v.last() == Some(&b'/') {
        v.pop();
    }
    if v.ends_with(b".git") {
        v.truncate(v.len() - 4);
    }
    v
}

/// web_repo: a repo page's address (GitHub /tree/<ref>/<folder>, /blob/…; GitLab /-/tree/…; Gitea /src/branch/<ref>/…) ->
/// (repo URL, ref, folder) (a SKILL.md link: its folder)
fn web_repo(u: &[u8]) -> Option<(B, B, B)> {
    let s = &u[..u.iter().position(|&c| c == b'?' || c == b'#').unwrap_or(u.len())];
    // match(re): its leftmost start, the longest there: (start, length)
    let find = |pre: &[&[u8]], kinds: &[&[u8]]| -> Option<(usize, usize)> {
        (0..s.len()).find_map(|i| {
            let mut best: Option<usize> = None;
            for p in pre {
                for k in kinds {
                    let head = cat(&[p, k, b"/"]);
                    if s[i..].starts_with(&head) {
                        let n = s[i + head.len()..].iter().take_while(|&&c| c != b'/').count();
                        if n > 0 {
                            best = Some(best.map_or(head.len() + n, |b: usize| b.max(head.len() + n)));
                        }
                    }
                }
            }
            best.map(|l| (i, l))
        })
    };
    let (st, len) = find(&[b"/-/"], &[b"tree", b"blob"]).or_else(|| find(&[b"/"], &[b"tree", b"blob"])).or_else(|| find(&[b"/src/"], &[b"branch", b"tag", b"commit"]))?;
    let repo = &s[..st];
    let m = &s[st + 1..st + len];
    let r = m.rsplit(|&c| c == b'/').next().unwrap_or(m).to_vec();
    let mut tail = &s[st + len..];
    tail = tail.strip_prefix(b"/").unwrap_or(tail);
    if let Some(t) = tail.strip_suffix(b"SKILL.md") {
        tail = t.strip_suffix(b"/").unwrap_or(t);
    }
    while tail.last() == Some(&b'/') {
        tail = &tail[..tail.len() - 1];
    }
    // ^https?://[^/]+/[^/]+/[^/]+$
    let rest = repo.strip_prefix(b"https://").or_else(|| repo.strip_prefix(b"http://"))?;
    let ps: Vec<&[u8]> = rest.split(|&c| c == b'/').collect();
    (ps.len() == 3 && ps.iter().all(|p| !p.is_empty())).then(|| (repo.to_vec(), r, tail.to_vec()))
}

/// license_kind FILE's text -> its short name (grep -qiE, line by line)
fn license_kind(d: &[u8]) -> &'static str {
    let ls: Vec<B> = d.split(|&c| c == b'\n').map(|l| l.to_ascii_lowercase()).collect();
    let any = |ts: &[&[u8]]| ls.iter().any(|l| ts.iter().any(|t| has(l, t)));
    let gpl = ls.iter().any(|l| {
        (0..l.len()).any(|i| {
            l[i..].starts_with(b"gnu ")
                && [&b"affero"[..], b"lesser", b""].iter().any(|alt| {
                    let r = &l[i + 4..];
                    r.starts_with(alt) && {
                        let r = &r[alt.len()..];
                        r[r.iter().take_while(|&&c| c == b' ').count()..].starts_with(b"general public license")
                    }
                })
        })
    });
    if any(&[b"apache license"]) {
        "Apache-2.0"
    } else if any(&[b"mit license", b"permission is hereby granted, free of charge"]) {
        "MIT"
    } else if any(&[b"mozilla public license"]) {
        "MPL-2.0"
    } else if gpl {
        "GPL"
    } else if any(&[b"redistribution and use in source and binary forms"]) {
        "BSD"
    } else if any(&[b"cc0", b"creative commons"]) {
        "CC"
    } else {
        "unknown"
    }
}
/// access(P, MODE) == 0 (1: [ -x P ], 2: [ -w P ], 4: [ -r P ]). Windows (no such bits): there, and for 2 a file not
/// read-only (a folder's read-only attribute does not stop writing in it); 1: never (what runs there is told by its name, RUNS)
pub(crate) fn access(p: &[u8], mode: i32) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(c) = std::ffi::CString::new(std::ffi::OsStr::from_bytes(p).as_bytes()) else { return false };
        extern "C" {
            fn access(path: *const std::os::raw::c_char, mode: i32) -> i32;
        }
        unsafe { access(c.as_ptr(), mode) == 0 }
    }
    #[cfg(windows)]
    {
        let Ok(m) = std::fs::metadata(bp(p)) else { return false };
        if mode & 1 != 0 && !m.is_dir() {
            return false;
        }
        if mode & 4 != 0 && m.is_file() && crate::nf::File::open(bp(p)).is_err() {
            return false;
        }
        mode & 2 == 0 || m.is_dir() || !m.permissions().readonly()
    }
}
/// [ -x FILE ]
fn is_exec(p: &[u8]) -> bool {
    access(p, 1)
}
/// [ -w P ] && [ -x P ]
pub(crate) fn w_ok(p: &[u8]) -> bool {
    access(p, 3)
}
/// mkdir -p P, then files written in it: P a folder this user can write, or the nearest folder there above it
pub(crate) fn can_make(p: &[u8]) -> bool {
    if std::fs::symlink_metadata(bp(p)).is_ok() {
        return is_dir(p) && w_ok(p);
    }
    // (Windows: \ too: the account's folder is C:\Users\..., kit's parts below it joined with /)
    let i = p.iter().rposition(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).unwrap_or(0);
    i > 0 && can_make(&p[..i])
}
/// rm -rf P (its folder's part: can_make) takes all of it
pub(crate) fn deletable(p: &[u8]) -> bool {
    match std::fs::symlink_metadata(bp(p)) {
        Ok(m) if m.is_dir() => {
            w_ok(p)
                && match crate::nf::read_dir(bp(p)) {
                    Ok(r) => r.into_iter().all(|e| e.is_ok_and(|e| deletable(&cat(&[p, b"/", &e.file_name().into_encoded_bytes()])))),
                    Err(_) => false,
                }
        }
        _ => true,
    }
}
/// cd P && pwd -P (None: it could not). Windows: canonicalize's \\?\ off, its \ made /, so the paths kit-rs makes under it
/// with / stay comparable with it
pub(crate) fn canon(p: &[u8]) -> Option<B> {
    let c = pb(&std::fs::canonicalize(bp(p)).ok()?);
    #[cfg(windows)]
    let c = {
        let c = if let Some(r) = c.strip_prefix(br"\\?\UNC\") { cat(&[br"\\", r]) } else { c.strip_prefix(br"\\?\").map_or(c.clone(), |r| r.to_vec()) };
        c.iter().map(|&x| if x == b'\\' { b'/' } else { x }).collect()
    };
    Some(c)
}
/// LC_ALL=C grep -qI . FILE: text (grep -I) with a line that has a character
fn text(d: &[u8]) -> bool {
    !crate::check::binary(d) && d.iter().any(|&c| c != b'\n')
}
/// rm -rf P
pub(crate) fn rm_rf(p: &[u8]) {
    let q = bp(p);
    match std::fs::symlink_metadata(&q) {
        Ok(m) if m.is_dir() => {
            let _ = crate::nf::remove_dir_all(&q);
        }
        Ok(_) => {
            let _ = crate::nf::remove_file(&q);
        }
        Err(_) => {}
    }
}
/// cp FILE OUT (a new file): FILE's mode, less the umask
pub(crate) fn copy_new(data: &[u8], mode: u32, to: &[u8]) -> bool {
    use crate::os::OpenOptionsExt;
    let t = bp(to);
    if let Some(d) = t.parent() {
        let _ = crate::nf::create_dir_all(d);
    }
    crate::nf::OpenOptions::new().write(true).create(true).truncate(true).mode(mode & 0o777).open(&t).and_then(|mut f| f.write_all(data)).is_ok()
}
/// cp -R FROM TO (TO not there): FROM's folders and files
pub(crate) fn cp_tree(from: &[u8], to: &[u8]) -> bool {
    if crate::nf::create_dir(bp(to)).is_err() {
        return false;
    }
    let Ok(rd) = crate::nf::read_dir(bp(from)) else { return false };
    rd.into_iter().all(|e| {
        let Ok(e) = e else { return false };
        let n = e.file_name().into_encoded_bytes();
        let (a, b) = (cat(&[from, b"/", &n]), cat(&[to, b"/", &n]));
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            cp_tree(&a, &b)
        } else {
            crate::nf::read(bp(&a)).is_ok_and(|d| copy_new(&d, mode_of(&a), &b))
        }
    })
}
/// mktemp -d "${TMPDIR:-/tmp}/PRE.XXXXXX" (none: it could not)
pub(crate) fn mktemp_d(pre: &str) -> Option<B> {
    crate::os::mktemp_d(pre).map(|d| d.into_os_string().into_encoded_bytes())
}
pub(crate) fn mode_of(p: &[u8]) -> u32 {
    use crate::os::PermissionsExt;
    std::fs::metadata(bp(p)).map_or(0o644, |m| m.permissions().mode())
}
/// $(json_get FILE PATH) of FILE's bytes ("" when not JSON or not there)
fn jget(d: Option<&[u8]>, path: &[u8]) -> B {
    d.and_then(|d| Doc::parse(d).ok()).and_then(|doc| doc.get(path, b"")).map(chomp).unwrap_or_default()
}
/// sed 's/^"//; s/"$//'
fn unq(v: &[u8]) -> B {
    chomp(
        v.split(|&c| c == b'\n')
            .map(|l| {
                let l = l.strip_prefix(b"\"").unwrap_or(l);
                l.strip_suffix(b"\"").unwrap_or(l).to_vec()
            })
            .collect::<Vec<_>>()
            .join(&b'\n'),
    )
}
/// sed s/FROM/TO/g
fn replace_all(s: &[u8], from: &[u8], to: &[u8]) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(from) {
            o.extend_from_slice(to);
            i += from.len();
        } else {
            o.push(s[i]);
            i += 1;
        }
    }
    o
}
/// unjs: a JSON string's text as it is (sed's three replacements, in order)
fn unjs(v: &[u8]) -> B {
    replace_all(&replace_all(&replace_all(v, b"\\\\", b"\\"), b"\\\"", b"\""), b"\\/", b"/")
}
/// fm_val (fm_of FILE) KEY: the frontmatter's values of KEY, a line each
fn fm_val(f: &[u8], key: &[u8]) -> B {
    let d = crate::nf::read(bp(f)).unwrap_or_default();
    let (ls, _) = crate::check::yaml(f, &d, true);
    let (k1, k2) = (cat(&[key, b"\t"]), cat(&[key, b"[]\t"]));
    let v: Vec<&[u8]> = ls.iter().filter_map(|l| l.strip_prefix(&k1[..]).or_else(|| l.strip_prefix(&k2[..]))).collect();
    chomp(v.join(&b'\n'))
}
/// LC_ALL=C grep -oE '"[A-Za-z]+"[[:space:]]*:[[:space:]]*"\./[^"]*"' | sed 's/^"//; s/".*//': the keys
fn path_keys(d: &[u8]) -> Vec<B> {
    let sp = |c: u8| matches!(c, b' ' | b'\t' | b'\r' | 0x0b | 0x0c);
    let mut out = Vec::new();
    for l in d.split(|&c| c == b'\n') {
        let mut i = 0;
        while i < l.len() {
            let m = (|| {
                let s = &l[i..];
                if s.first() != Some(&b'"') {
                    return None;
                }
                let n = s[1..].iter().take_while(|c| c.is_ascii_alphabetic()).count();
                if n == 0 || s.get(1 + n) != Some(&b'"') {
                    return None;
                }
                let mut j = 2 + n;
                j += s[j..].iter().take_while(|&&c| sp(c)).count();
                if s.get(j) != Some(&b':') {
                    return None;
                }
                j += 1;
                j += s[j..].iter().take_while(|&&c| sp(c)).count();
                if !s[j..].starts_with(b"\"./") {
                    return None;
                }
                j += 3;
                let k = s[j..].iter().position(|&c| c == b'"')?;
                Some((s[1..1 + n].to_vec(), j + k + 1))
            })();
            match m {
                Some((k, len)) => {
                    out.push(k);
                    i += len;
                }
                None => i += 1,
            }
        }
    }
    out
}

/// what collect_scan finds in a folder
#[derive(Default)]
struct Scan {
    /// the files it takes: (path relative to the folder, bytes, mode)
    keep: Vec<(B, B, u32)>,
    /// what it says when it copies (跳過…)
    warns: Vec<B>,
    /// COL_SCRIPTS (its words)
    scripts: Vec<B>,
    skipped: usize,
}

struct Col {
    json: bool,
    quiet: bool,
    conf: B,
    /// stderr held until kit-rs is sure it does this one (then said, and what follows straight out)
    held: Option<B>,
    tmp: Option<B>,
}

/// what cmd_collect has worked out before collect_plugin (its variables)
struct Ctx {
    dir: B,
    url: B,
    rf: B,
    path: B,
    name: B,
    skip: B,
    sha: B,
    repo: B,
    tmp: B,
    ok: bool,
    can: bool,
    look: bool,
    force: bool,
    add: bool,
}

impl Col {
    fn new(json: bool) -> Col {
        let k = crate::Kit::from_env();
        Col { json, quiet: !env("QUIET").is_empty(), conf: pb(&k.conf), held: Some(B::new()), tmp: None }
    }
    fn machine(&self) -> B {
        cat(&[&self.conf, b"/machine.yaml"])
    }
    fn have_machine(&self) -> bool {
        is_file(&self.machine())
    }

    // ---------- what it says ----------
    fn err(&mut self, b: &[u8]) {
        match &mut self.held {
            Some(h) => h.extend_from_slice(b),
            None => {
                let _ = std::io::stderr().lock().write_all(b);
            }
        }
    }
    fn commit(&mut self) {
        if let Some(h) = self.held.take() {
            let _ = std::io::stderr().lock().write_all(&h);
        }
    }
    /// fd 1: stdout, stderr with --look (json_mode)
    fn out1(&mut self, b: &[u8]) {
        self.commit();
        if self.json {
            let _ = std::io::stderr().lock().write_all(b);
        } else {
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(b).and_then(|_| o.flush());
        }
    }
    /// fd 3 (--look): stdout
    fn out3(&mut self, b: &[u8]) {
        self.commit();
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(b).and_then(|_| o.flush());
    }
    fn say(&mut self, m: &[u8]) {
        if !self.quiet {
            self.out1(&cat(&[m, b"\n"]));
        }
    }
    fn warn(&mut self, m: &[u8]) {
        self.commit();
        self.err(&cat(&[b"kit: ", m, b"\n"]));
    }
    fn die<T>(&mut self, code: &str, m: &[u8]) -> R<T> {
        self.warn(m);
        if self.json {
            self.out3(&cat(&[b"{\"error\": {\"code\": ", &js(code.as_bytes()), b", \"message\": ", &js(m), b"}}\n"]));
        }
        Err(1)
    }
    /// what it cannot read, write or take: said, stopped (bash went its own way there, till #357)
    fn no<T>(&mut self, m: &[&[u8]]) -> R<T> {
        self.die("error", &cat(m))
    }

    // ---------- the programs it runs ----------
    fn git_cmd(a: &[&[u8]]) -> Command {
        let mut c = Command::new("git");
        for x in a {
            c.arg(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(x) });
        }
        c.env_remove("KIT_RS_PID").env_remove("KIT_LIB");
        c
    }
    /// $(git ARGS 2>/dev/null): ok, its stdout (new lines at the end off)
    fn git_q(a: &[&[u8]]) -> (bool, B) {
        match Self::git_cmd(a).stdin(Stdio::inherit()).stderr(Stdio::null()).output() {
            Ok(o) => (o.status.success(), chomp(o.stdout)),
            Err(_) => (false, B::new()),
        }
    }
    /// git_safe's environment: no prompts, no LFS downloads; ssh in batch mode unless one is set
    fn safe(c: &mut Command) {
        if env("GIT_SSH_COMMAND").is_empty() && Self::git_q(&[b"config", b"core.sshCommand"]).1.is_empty() {
            c.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
        }
        c.env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never").env("GIT_LFS_SKIP_SMUDGE", "1");
    }
    /// PROG ARGS, its stderr said (held until said). Windows (no cp, mv there): cp FILE TO, cp -R FROM TO (TO not there), mv
    /// FROM TO done here, what could not be done said
    fn run(&mut self, prog: &str, a: &[&[u8]]) -> bool {
        #[cfg(windows)]
        {
            let ok = match (prog, a) {
                ("cp", [b"-R", f, t]) => cp_tree(f, t),
                ("cp", [f, t]) => crate::nf::read(bp(f)).is_ok_and(|d| copy_new(&d, mode_of(f), t)),
                ("mv", [f, t]) => crate::nf::rename(bp(f), bp(t)).is_ok(),
                _ => false,
            };
            if !ok {
                self.err(&cat(&[prog.as_bytes(), b": ", &a.join(&b' '), " 沒有成功\n".as_bytes()]));
            }
            ok
        }
        #[cfg(unix)]
        {
            let mut c = Command::new(prog);
            for x in a {
                c.arg(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(x) });
            }
            match c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).output() {
                Ok(o) => {
                    self.err(&o.stderr);
                    o.status.success()
                }
                Err(_) => false,
            }
        }
    }
    /// OUT copied in DST's place (a skill's or a plugin's folder): beside it first (DST.kit-new), then the one there moved aside
    /// (DST.kit-old) and taken away only once the new one is in. A DST.kit-old with no DST (a collect stopped half way) is
    /// the only copy: put back first, never taken away. Whatever cannot be done said, with where the old one is
    fn swap_in(&mut self, out: &[u8], dst: &[u8]) -> R<()> {
        let there = |x: &[u8]| std::fs::symlink_metadata(bp(x)).is_ok();
        let (new, old) = (cat(&[dst, b".kit-new"]), cat(&[dst, b".kit-old"]));
        if !there(dst) && there(&old) && crate::nf::rename(bp(&old), bp(dst)).is_err() {
            return self.no(&["上次收到一半，舊的在 ".as_bytes(), &old, "，放不回 ".as_bytes(), dst, "：沒有收，請先把它改回來".as_bytes()]);
        }
        rm_rf(&new);
        if !self.run("cp", &[b"-R", out, &new]) {
            rm_rf(&new);
            return self.no(&["沒辦法複製到 ".as_bytes(), &new, "，沒有收（原本的沒動）".as_bytes()]);
        }
        rm_rf(&old); // (DST there: an old one left beside it is not the only copy)
        let had = there(dst);
        if had && crate::nf::rename(bp(dst), bp(&old)).is_err() {
            rm_rf(&new);
            return self.no(&["沒辦法換掉 ".as_bytes(), dst, "，沒有收（原本的沒動）".as_bytes()]);
        }
        if crate::nf::rename(bp(&new), bp(dst)).is_err() {
            rm_rf(&new);
            if had && crate::nf::rename(bp(&old), bp(dst)).is_err() {
                return self.no(&["沒辦法換上 ".as_bytes(), dst, "，沒有收；原本的在 ".as_bytes(), &old, "，放不回去，請把它改回 ".as_bytes(), dst]);
            }
            return self.no(&["沒辦法換上 ".as_bytes(), dst, "，沒有收（原本的沒動）".as_bytes()]);
        }
        rm_rf(&old);
        if there(&old) {
            self.warn(&cat(&["收好了，但舊的 ".as_bytes(), &old, " 刪不掉，請自己刪".as_bytes()]));
        }
        Ok(())
    }
    /// mktemp -d "${TMPDIR:-/tmp}/PRE.XXXXXX"
    fn mktemp(&mut self, pre: &str) -> R<B> {
        match mktemp_d(pre) {
            Some(d) => Ok(d),
            None => self.no(&["開不了暫存資料夾".as_bytes()]),
        }
    }

    // ---------- kit.yaml, the sources ----------
    /// yget FILE KEY (yaml.awk's errors said, each time, as bash's)
    fn yget(&mut self, f: &[u8], key: &[u8]) -> Vec<B> {
        let mut ck = Ck::from_env();
        let v = ck.yget(f, key);
        let e = std::mem::take(&mut ck.err);
        self.err(&e);
        v
    }
    /// $(yget FILE KEY)
    fn yval(&mut self, f: &[u8], key: &[u8]) -> B {
        chomp(self.yget(f, key).join(&b'\n'))
    }
    /// src_dirs (machine.yaml's errors said); looked at first (pre)
    fn src_dirs(&mut self) -> Vec<B> {
        if !self.have_machine() {
            return Vec::new();
        }
        let mut ck = Ck::from_env();
        let v = ck.src_dirs_pub().unwrap_or_default();
        let e = std::mem::take(&mut ck.err);
        self.err(&e);
        v
    }
    /// an empty source line in machine.yaml (not every source's collect_sources read): stopped before anything
    fn pre(&mut self) -> R<()> {
        if self.have_machine() && Ck::from_env().src_dirs_pub().is_err() {
            return self.no(&["machine.yaml 的 sources 有空的一行，先修好再試".as_bytes()]);
        }
        Ok(())
    }
    fn push_mode(&mut self, dir: &[u8]) -> B {
        let m = self.yval(&cat(&[dir, b"/kit.yaml"]), b"push");
        if m.is_empty() {
            b"pr".to_vec()
        } else {
            m
        }
    }
    /// target_dir TO: --to <source name|folder>, else the folder you are in if it has kit.yaml, else the first source
    fn target_dir(&mut self, to: &[u8]) -> R<B> {
        if !to.is_empty() {
            for d in self.src_dirs() {
                if !d.is_empty() && basename(&d) == to {
                    return Ok(d);
                }
            }
            if !is_dir(to) {
                return self.die("no_source", &cat(&["找不到 --to ".as_bytes(), to, "（要是來源名字或資料夾）".as_bytes()]));
            }
            return match real_dir(to) {
                Some(d) => Ok(d),
                None => self.no(&["進不了資料夾 ".as_bytes(), to]),
            };
        }
        if is_file(b"./kit.yaml") {
            return match std::env::current_dir() {
                Ok(d) => Ok(pb(&d)),
                Err(_) => self.no(&["找不到現在的資料夾".as_bytes()]),
            };
        }
        if !self.have_machine() {
            return self.die("not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
        }
        match self.src_dirs().into_iter().next() {
            Some(d) if !d.is_empty() => Ok(d),
            _ => self.die("no_source", "還沒有來源：先打  kit init <網址或資料夾>，或用 --to 說放哪個資料夾".as_bytes()),
        }
    }
    /// check_maintainer DIR: when kit.yaml lists maintainers, you must be one
    fn check_maintainer(&mut self, dir: &[u8]) -> R<()> {
        let m = self.yval(&cat(&[dir, b"/kit.yaml"]), b"maintainers");
        if m.is_empty() {
            return Ok(());
        }
        let me = Self::git_q(&[b"-C", dir, b"config", b"user.email"]).1;
        let user = me.split(|&c| c == b'@').next().unwrap_or(b"").to_vec();
        let id = crate::sh::cmd_out("id", &["-un"]).unwrap_or_default();
        let id2 = if cfg!(windows) { env("USERNAME") } else { id.clone() }; // (Windows: no id, kit.ps1's $env:USERNAME)
        let pats = [me, user, env("USER"), id, id2];
        if m.split(|&c| c == b'\n').any(|l| pats.iter().any(|p| p.split(|&c| c == b'\n').any(|p| p == l))) {
            return Ok(());
        }
        self.die("not_maintainer", "只有維護者能用 collect／outdated（kit.yaml 的 maintainers）".as_bytes())
    }
    /// collect_allowed URL DIR: the URL must be (inside) one of collect_sources (DIR's, every source's)
    fn allowed(&mut self, url: &[u8], dir: &[u8]) -> bool {
        let id = url_id(url);
        let mut ds = vec![dir.to_vec()];
        ds.extend(self.src_dirs());
        for d in ds {
            for e in words(&self.yget(&cat(&[&d, b"/kit.yaml"]), b"collect_sources").join(&b'\n')) {
                let e = url_id(&e);
                if id == e || id.starts_with(&cat(&[&e, b"/"])) {
                    return true;
                }
            }
        }
        false
    }
    /// allowed_hosts with PUSH_DIR=DIR: its own list, else every source's and its own (lower case, once each)
    fn hosts(&mut self, dir: &[u8], said: bool) -> Vec<B> {
        let held = if said { None } else { Some(self.held.replace(B::new())) };
        let ky = cat(&[dir, b"/kit.yaml"]);
        let mut raw: Vec<B> = self.yget(&ky, b"allowed_hosts").into_iter().filter(|l| l.iter().any(|c| !b" \t".contains(c))).collect();
        if raw.is_empty() {
            for d in self.src_dirs() {
                raw.extend(self.yget(&cat(&[&d, b"/kit.yaml"]), b"allowed_hosts"));
            }
            raw.extend(self.yget(&ky, b"allowed_hosts"));
        }
        if let Some(h) = held {
            self.held = h;
        }
        let mut out: Vec<B> = Vec::new();
        for l in raw.join(&b'\n').split(|&c| c == b'\n') {
            let l = l.to_ascii_lowercase();
            if l.iter().any(|c| !b" \t".contains(c)) && !out.contains(&l) {
                out.push(l);
            }
        }
        out
    }
    /// check_host URL (PUSH_DIR=DIR): Err((code, words)): refused; said: its yaml errors said (not in a subshell 2>/dev/null)
    fn host_ok(&mut self, url: &[u8], dir: &[u8], said: bool) -> Result<(), (&'static str, B)> {
        if !is_url(url) {
            return Ok(());
        }
        let hosts = self.hosts(dir, said);
        if hosts.is_empty() {
            return Ok(());
        }
        if !(url.len() >= 8 && url[..8].eq_ignore_ascii_case(b"file:///")) {
            let h = url_host(url);
            if !hosts.contains(&h) {
                return Err(("host_not_allowed", cat(&[&h, " 不在允許的主機清單：".as_bytes(), &hosts.join(&b' ')])));
            }
        }
        let real = Self::git_q(&[b"ls-remote", b"--get-url", url]).1;
        if !real.is_empty() && real != url && is_url(&real) {
            let h = url_host(&real);
            if !hosts.contains(&h) {
                return Err(("host_not_allowed", cat(&["git 設定把網址改到 ".as_bytes(), &h, "，不在允許的主機清單".as_bytes()])));
            }
        }
        Ok(())
    }

    // ---------- third_party.lock ----------
    fn lock_file(dir: &[u8]) -> B {
        cat(&[dir, b"/third_party.lock"])
    }
    /// $(lock_get DIR NAME): its lines (awk $1 == n)
    fn lock_get(&mut self, dir: &[u8], n: &[u8]) -> R<B> {
        let f = Self::lock_file(dir);
        if !is_file(&f) {
            return Ok(B::new());
        }
        let d = crate::nf::read(bp(&f)).unwrap_or_default();
        if d.contains(&0) {
            return self.no(&[&f, " 裡有 NUL，讀不懂".as_bytes()]);
        }
        let v: Vec<&[u8]> = recs(&d).into_iter().filter(|l| l.split(|&c| c == b'\t').next().unwrap_or(b"") == n).collect();
        Ok(chomp(v.join(&b'\n')))
    }
    /// lock_set DIR LINE(name first): its line replaced (or added), sorted, kit's head line first
    fn lock_set(&mut self, dir: &[u8], line: &[u8]) {
        let f = Self::lock_file(dir);
        let n = line.split(|&c| c == b'\t').next().unwrap_or(b"");
        let mut rest: Vec<B> = Vec::new();
        if is_file(&f) {
            let d = crate::nf::read(bp(&f)).unwrap_or_default();
            for l in recs(&d) {
                if l.first() != Some(&b'#') && !l.is_empty() && l.split(|&c| c == b'\t').next().unwrap_or(b"") != n {
                    rest.push(l.to_vec());
                }
            }
        }
        rest.push(line.to_vec());
        rest.sort();
        let mut o = cat(&[LOCK_HEAD, b"\n"]);
        for l in rest {
            o.extend_from_slice(&l);
            o.push(b'\n');
        }
        let t = cat(&[&f, b".tmp"]);
        if crate::nf::write(bp(&t), &o).is_ok() {
            let _ = crate::nf::rename(bp(&t), bp(&f));
        }
    }

    /// yaml_list_add FILE KEY VALUE: VALUE goes into the list KEY ([a, b] on its line, or "- x" lines under it); no KEY: a new
    /// line KEY: [VALUE]
    fn yaml_list_add(&mut self, f: &[u8], k: &[u8], v: &[u8]) -> R<()> {
        let d = crate::nf::read(bp(f)).ok();
        let kc = cat(&[k, b":"]);
        let found = d.as_ref().is_some_and(|d| d.split(|&c| c == b'\n').any(|l| l.starts_with(&kc)));
        let t = if !found {
            let mut o = d.clone().unwrap_or_default();
            if is_file(f) && o.last().is_some_and(|&c| c != b'\n') {
                o.push(b'\n');
            }
            o.extend_from_slice(&cat(&[k, b": [", v, b"]\n"]));
            Some(o)
        } else {
            ylist(d.as_deref().unwrap_or(b""), k, v)
        };
        let Some(t) = t else {
            return self.die("error", &cat(&["看不懂 ".as_bytes(), f, " 的 ".as_bytes(), k, "，請自己把 ".as_bytes(), v, " 加進去".as_bytes()]));
        };
        let tf = cat(&[f, format!(".tmp.{}", std::process::id()).as_bytes()]);
        if crate::nf::write(bp(&tf), &t).is_ok() {
            let _ = crate::nf::rename(bp(&tf), bp(f));
        }
        if !self.yget(f, k).iter().any(|x| x == v) {
            return self.die("error", &cat(&["加進 ".as_bytes(), f, " 的 ".as_bytes(), k, " 沒成功，請自己把 ".as_bytes(), v, " 加進去".as_bytes()]));
        }
        Ok(())
    }

    // ---------- the download, kept ----------
    fn cache(&self) -> B {
        cat(&[&self.conf, b"/cache/collect"])
    }
    /// remote_sha URL REF: the commit the remote has for REF (a branch, or a tag's commit), or HEAD
    fn remote_sha(url: &[u8], rf: &[u8]) -> B {
        let run = |a: &[&[u8]]| -> B {
            let mut c = Self::git_cmd(a);
            Self::safe(&mut c);
            c.stdin(Stdio::inherit()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default()
        };
        let f2 = |l: &[u8]| -> (B, B) {
            let w: Vec<&[u8]> = l.split(|c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).collect();
            (w.first().map_or(B::new(), |x| x.to_vec()), w.get(1).map_or(B::new(), |x| x.to_vec()))
        };
        if rf.is_empty() {
            let o = run(&[b"ls-remote", url, b"HEAD"]);
            return recs(&o).into_iter().map(f2).find(|(_, r)| r == b"HEAD").map(|(s, _)| s).unwrap_or_default();
        }
        let (h, t, p) = (cat(&[b"refs/heads/", rf]), cat(&[b"refs/tags/", rf]), cat(&[b"refs/tags/", rf, b"^{}"]));
        let o = run(&[b"ls-remote", url, &h, &t, &p]);
        let (mut b, mut tt, mut pp) = (B::new(), B::new(), B::new());
        for l in recs(&o) {
            let (s, r) = f2(l);
            if r == h {
                b = s.clone();
            }
            if r == t {
                tt = s.clone();
            }
            if r == p {
                pp = s;
            }
        }
        if !b.is_empty() {
            b
        } else if !pp.is_empty() {
            pp
        } else {
            tt
        }
    }
    /// collect_cached URL REF: the kept download of what the remote has now (its time refreshed); the ones not used for an
    /// hour taken away first
    fn cached(&mut self, url: &[u8], rf: &[u8]) -> Option<B> {
        let c = self.cache();
        if !is_dir(&c) {
            return None;
        }
        let now = std::time::SystemTime::now();
        if let Ok(r) = crate::nf::read_dir(bp(&c)) {
            for e in r.filter_map(|e| e.ok()) {
                let old = std::fs::symlink_metadata(e.path()).and_then(|m| m.modified()).is_ok_and(|t| now.duration_since(t).is_ok_and(|d| d.as_secs_f64() > 3600.0));
                if old {
                    rm_rf(&pb(&e.path()));
                }
            }
        }
        let sha = Self::remote_sha(url, rf);
        if sha.is_empty() {
            return None;
        }
        let k = cat(&[&c, b"/", &sha]);
        let r = cat(&[&k, b"/repo"]);
        if !(is_dir(&r) && Self::git_q(&[b"-C", &r, b"rev-parse", b"-q", b"--verify", b"HEAD"]).1 == sha) {
            return None;
        }
        #[cfg(unix)]
        let f = crate::nf::File::open(bp(&k));
        #[cfg(windows)] // (a folder opened as one: FILE_FLAG_BACKUP_SEMANTICS, to write its times FILE_WRITE_ATTRIBUTES)
        let f = std::os::windows::fs::OpenOptionsExt::custom_flags(std::os::windows::fs::OpenOptionsExt::access_mode(&mut crate::nf::OpenOptions::new(), 0x100), 0x0200_0000).open(bp(&k));
        let _ = f.and_then(|f| f.set_times(std::fs::FileTimes::new().set_modified(now).set_accessed(now)));
        Some(r)
    }
    /// collect_keep URL DIR: DIR kept for next time (moved there; its new place), else DIR itself
    fn keep(&mut self, d: &[u8]) -> B {
        let c = self.cache();
        let sha = Self::git_q(&[b"-C", d, b"rev-parse", b"-q", b"--verify", b"HEAD"]).1;
        if sha.is_empty() || crate::nf::create_dir_all(bp(&c)).is_err() {
            return d.to_vec();
        }
        let k = cat(&[&c, b"/", &sha]);
        let kt = cat(&[&k, format!(".{}", std::process::id()).as_bytes()]);
        rm_rf(&k);
        rm_rf(&kt);
        if crate::nf::create_dir_all(bp(&kt)).is_ok() && self.run("mv", &[d, &cat(&[&kt, b"/repo"])]) && self.run("mv", &[&kt, &k]) {
            cat(&[&k, b"/repo"])
        } else {
            rm_rf(&kt);
            d.to_vec()
        }
    }

    // ---------- what it takes ----------
    /// collect_license SRC REPO: the skill's own LICENSE, else the repo's (None: none); more than one: the first by its bytes,
    /// said
    fn license(&mut self, src: &[u8], repo: &[u8]) -> R<Option<B>> {
        for d in [src, repo] {
            for pre in [&b"LICENSE"[..], b"LICENCE", b"COPYING"] {
                let mut c: Vec<B> = match crate::nf::read_dir(bp(d)) {
                    Ok(r) => r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.starts_with(pre) && is_file(&cat(&[d, b"/", n])) && !is_link(&cat(&[d, b"/", n]))).collect(), // (never a link: a file of this machine)
                    Err(_) => Vec::new(),
                };
                if c.is_empty() {
                    continue;
                }
                c.sort();
                if c.len() > 1 {
                    self.warn(&cat(&["有好幾個授權檔（".as_bytes(), &c.join(&b' '), "），用 ".as_bytes(), &c[0], "；請自己看過".as_bytes()]));
                }
                return Ok(Some(cat(&[d, b"/", &c[0]])));
            }
        }
        Ok(None)
    }
    fn kind_of(&mut self, lic: &[u8]) -> R<&'static str> {
        match crate::nf::read(bp(lic)) {
            Ok(d) => Ok(license_kind(&d)),
            Err(_) => self.no(&["讀不到 ".as_bytes(), lic]),
        }
    }
    /// collect_scan SRC: what collect takes (text files, no links, no dot folders); out: the words it says when it copies
    fn scan(&mut self, src: &[u8], out: bool) -> R<Scan> {
        let mut s = Scan::default();
        match canon(src) {
            Some(c) if c == src => {}
            _ => return self.no(&["進不了 ".as_bytes(), src, "，或它的路徑裡有捷徑".as_bytes()]), // (rel would not be the path in it)
        }
        let top = basename(src);
        if top == b".git" || top == b"node_modules" {
            return Ok(s);
        }
        fn walk(d: &[u8], acc: &mut Vec<B>) -> Result<(), ()> {
            for e in crate::nf::read_dir(bp(d)).map_err(|_| ())? {
                let e = e.map_err(|_| ())?;
                let n = e.file_name().into_encoded_bytes();
                if n.contains(&b'\n') {
                    return Err(());
                }
                if n == b".git" || n == b"node_modules" {
                    continue;
                }
                let p = cat(&[d, b"/", &n]);
                let m = std::fs::symlink_metadata(bp(&p)).map_err(|_| ())?;
                if m.is_dir() {
                    walk(&p, acc)?;
                } else if m.is_file() || m.file_type().is_symlink() {
                    acc.push(p);
                }
            }
            Ok(())
        }
        let mut all = Vec::new();
        if walk(src, &mut all).is_err() {
            return self.no(&[src, " 裡有讀不了的資料夾，或名字含換行的檔，不收".as_bytes()]);
        }
        let cache = |p: &B| p.split(|&c| c == b'/').any(|x| x == b"__pycache__") || p.ends_with(b".pyc") || p.ends_with(b".pyo");
        all.retain(|p| !cache(p));
        all.sort();
        let pre = cat(&[src, b"/"]);
        for f in all {
            let rel = f[pre.len()..].to_vec();
            // (#601) kit's secret/ and Claude login tokens are never collected
            if has(&cat(&[b"/", &rel]), b"/.") || crate::claude_token::secret_path(&rel) {
                continue;
            }
            if is_link(&f) {
                s.skipped += 1;
                if out {
                    s.warns.push(cat(&["跳過捷徑 ".as_bytes(), &rel]));
                }
                continue;
            }
            let Ok(d) = crate::nf::read(bp(&f)) else { return self.no(&["讀不到 ".as_bytes(), &f]) };
            if !d.is_empty() && !text(&d) {
                s.skipped += 1;
                if out {
                    s.warns.push(cat(&["跳過非文字檔 ".as_bytes(), &rel]));
                }
                continue;
            }
            if RUNS.iter().any(|x| rel.ends_with(x)) || is_exec(&f) {
                s.scripts.push(rel.clone());
            }
            let m = mode_of(&f);
            s.keep.push((rel, d, m));
        }
        Ok(s)
    }
    /// what scan said and copies: into OUT
    fn put(&mut self, s: &Scan, out: &[u8]) {
        for w in &s.warns {
            self.warn(w);
        }
        for (rel, d, m) in &s.keep {
            copy_new(d, *m, &cat(&[out, b"/", rel]));
        }
    }
    /// skill_dirs REPO: the folders that hold a SKILL.md, relative ("." = the top); not inside dot folders or node_modules
    fn skill_dirs(&mut self, repo: &[u8]) -> R<Vec<B>> {
        fn walk(d: &[u8], rel: &[u8], acc: &mut Vec<B>) -> Result<(), ()> {
            for e in crate::nf::read_dir(bp(d)).map_err(|_| ())? {
                let e = e.map_err(|_| ())?;
                let n = e.file_name().into_encoded_bytes();
                if n.contains(&b'\n') {
                    return Err(());
                }
                if (n.len() >= 2 && n[0] == b'.') || n == b"node_modules" {
                    continue;
                }
                let p = cat(&[d, b"/", &n]);
                let m = std::fs::symlink_metadata(bp(&p)).map_err(|_| ())?;
                if m.is_dir() {
                    walk(&p, &if rel.is_empty() { n.clone() } else { cat(&[rel, b"/", &n]) }, acc)?;
                } else if m.is_file() && n == b"SKILL.md" {
                    acc.push(if rel.is_empty() { b".".to_vec() } else { rel.to_vec() });
                }
            }
            Ok(())
        }
        let mut v = Vec::new();
        if walk(repo, b"", &mut v).is_err() {
            return self.no(&["下載的 repo 裡有讀不了的資料夾，或名字含換行的檔，不收".as_bytes()]);
        }
        v.sort();
        Ok(v)
    }
    /// check_dirs DIR >/dev/null 2>&1: problems
    fn check_bad(dir: &[u8]) -> bool {
        let mut ck = Ck::from_env();
        ck.check_dirs(&[dir.to_vec()]).is_err() || ck.probs > 0
    }

    // ---------- kit collect ----------
    fn main(&mut self, a: &[B]) -> R<()> {
        let (mut arg, mut path, mut name, mut rf, mut to, mut skip) = (B::new(), B::new(), B::new(), B::new(), B::new(), B::new());
        let (mut force, mut allow, mut look, mut dates) = (false, false, false, false);
        let mut i = 0;
        while i < a.len() {
            let x = a[i].as_slice();
            match x {
                b"--path" | b"--name" | b"--ref" | b"--to" => {
                    let Some(v) = a.get(i + 1) else {
                        let m = match x {
                            b"--path" => "--path 後面要接 repo 裡的資料夾",
                            b"--name" => "--name 後面要接名字",
                            b"--ref" => "--ref 後面要接分支或 tag",
                            _ => "--to 後面要接來源",
                        };
                        return self.die("error", m.as_bytes());
                    };
                    match x {
                        b"--path" => path = v.clone(),
                        b"--name" => name = v.clone(),
                        b"--ref" => rf = v.clone(),
                        _ => to = v.clone(),
                    }
                    i += 2;
                    continue;
                }
                b"--force" => force = true,
                b"--allow" => allow = true,
                b"--look" => look = true,
                b"--dates" => dates = true,
                b"--skip" => {
                    let v = a.get(i + 1).cloned().unwrap_or_default();
                    if v.is_empty() || v[0] == b'/' || has(&v, b"..") || v.contains(&b',') {
                        return self.die("error", "--skip 後面要接外掛裡不要的檔案或資料夾（相對路徑）".as_bytes());
                    }
                    if !skip.is_empty() {
                        skip.push(b',');
                    }
                    skip.extend_from_slice(v.strip_suffix(b"/").unwrap_or(&v));
                    i += 2;
                    continue;
                }
                _ if x.first() == Some(&b'-') => return self.die("usage", &cat(&["不認得 ".as_bytes(), x])),
                _ => {
                    if !arg.is_empty() {
                        return self.die("usage", &cat(&["多了一個參數：".as_bytes(), x]));
                    }
                    arg = x.to_vec();
                }
            }
            i += 1;
        }
        if [&arg, &path, &name, &rf, &to, &skip].iter().any(|v| v.contains(&b'\n')) {
            return self.die("usage", "參數裡不能有換行".as_bytes());
        }
        self.pre()?;
        if dates {
            if !arg.is_empty() {
                return self.die("usage", "用法：kit collect --dates [--to 來源]".as_bytes());
            }
            let dd = self.target_dir(&to)?;
            return self.dates(&dd);
        }
        if arg.is_empty() {
            return self.die("usage", "用法：kit collect <原作者的 repo 網址> [--path repo 裡的資料夾] [--name 名字] [--ref 分支或 tag] [--allow]，或 kit collect <名字>（再收一次）".as_bytes());
        }
        let dir = self.target_dir(&to)?;
        self.check_maintainer(&dir)?;
        let mut url;
        if is_url(&arg) {
            url = arg.clone();
            if let Some((u, r, p)) = web_repo(&url) {
                url = u;
                if rf.is_empty() {
                    rf = r;
                }
                if path.is_empty() {
                    path = p;
                }
            }
        } else {
            let line = self.lock_get(&dir, &arg)?;
            if line.is_empty() {
                return self.die("error", &cat(&[&basename(&dir), " 的 third_party.lock 裡沒有 ".as_bytes(), &arg, "（第一次收要給網址）".as_bytes()]));
            }
            if line.contains(&b'\n') {
                return self.no(&[&basename(&dir), " 的 third_party.lock 裡 ".as_bytes(), &arg, " 有兩行以上，請留一行".as_bytes()]);
            }
            name = arg.clone();
            url = cut_f(&line, 2);
            if path.is_empty() {
                path = cut_f(&line, 3);
            }
            if rf.is_empty() {
                rf = cut_f(&line, 4);
            }
            if rf == b"-" {
                rf.clear();
            }
            if skip.is_empty() {
                skip = cut_f(&line, 8);
            }
            if skip == b"-" {
                skip.clear();
            }
            // the lock is the source's (a PR may change it): a URL git would take for an option, a skip that leaves the
            // plugin (rm -rf of tmp/out/<skip>) stop it before anything is downloaded or removed
            if url.first() == Some(&b'-') {
                return self.die("error", &cat(&[&basename(&dir), " 的 third_party.lock 裡 ".as_bytes(), &arg, " 的網址 ".as_bytes(), &url, " 不對（不能以 - 開頭），什麼都沒收；請修好那一行".as_bytes()]));
            }
            let w = cat(&[b",", &skip, b","]);
            // (Windows, as kit.ps1's: ,\ and : too: \x is the drive's top, C:x the drive's own folder: out of the plugin)
            let win = cfg!(windows) && (has(&w, b",\\") || skip.contains(&b':'));
            if !skip.is_empty() && (has(&w, b",,") || has(&w, b",/") || has(&w, b"..") || win) {
                return self.die("error", &cat(&[&basename(&dir), " 的 third_party.lock 裡 ".as_bytes(), &arg, " 的 skip（".as_bytes(), &skip, "）不對（要是外掛裡的相對路徑：不能空、不能以 / 開頭、不能有 ..），什麼都沒收；請修好那一行".as_bytes()]));
            }
        }
        if non_ascii(&url) {
            return self.no(&["網址只能用英文、數字和符號：".as_bytes(), &url]);
        }
        if rf.contains(&b'\\') {
            return self.no(&["分支或 tag 的名字不能有反斜線：".as_bytes(), &rf]);
        }
        if !skip.is_empty() && skip.split(|&c| c == b',').any(|x| glob_ch(x) || x.ends_with(b"/") || has(x, b"//") || x.iter().any(|c| b"\\]^$".contains(c) || (cfg!(windows) && *c == b':')) || x == b"." || x.starts_with(b"./") || has(x, b"/./") || x.ends_with(b"/.")) {
            return self.no(&["不收的檔案或資料夾（".as_bytes(), &skip, "）要是外掛裡的相對路徑，不能有 * ? [ ] \\ ^ $、// 或 ./".as_bytes()]);
        }
        if path == b"." {
            path.clear();
        }
        // collect_sources: who may be collected from. --allow adds this author to it, only in your own source (push: direct)
        let mut ok = self.allowed(&url, &dir);
        let real = Self::git_q(&[b"ls-remote", b"--get-url", &url]).1;
        if non_ascii(&real) {
            return self.no(&["git 設定把網址改到 ".as_bytes(), &real, "：網址只能用英文、數字和符號".as_bytes()]);
        }
        let rw = !real.is_empty() && real != url;
        if rw && !self.allowed(&real, &dir) {
            if !look {
                return self.die("not_allowed", &cat(&["git 設定把 ".as_bytes(), &url, " 改到 ".as_bytes(), &real, "，不在 collect_sources".as_bytes()]));
            }
            ok = false;
        }
        let own = self.push_mode(&dir) == b"direct";
        if let Err((c, m)) = self.host_ok(&url, &dir, true) {
            return self.die(c, &m);
        }
        let id = url_id(&url);
        let src_name = basename(&dir);
        if !ok && look {
            if rw {
                return self.die("not_allowed", &cat(&["git 設定把 ".as_bytes(), &url, " 改到 ".as_bytes(), &real, "，不在 collect_sources，不下載".as_bytes()]));
            }
            if !own {
                return self.die("not_allowed", &cat(&[&id, " 不在 collect_sources（".as_bytes(), &src_name, "/kit.yaml），不下載；這是團隊的來源，要請維護者把它加進 kit.yaml 的 collect_sources".as_bytes()]));
            }
        }
        let mut add = false;
        if !ok && !look {
            if !allow {
                if own {
                    return self.die("error", &cat(&[&id, " 不在 collect_sources（".as_bytes(), &src_name, "/kit.yaml），不能收；確定要收就加 --allow，一起加進清單".as_bytes()]));
                }
                return self.die("error", &cat(&[&id, " 不在 collect_sources（".as_bytes(), &src_name, "/kit.yaml），不能收".as_bytes()]));
            }
            if !own {
                return self.die("error", &cat(&["--allow 只能用在你自己的來源（kit.yaml 寫 push: direct 的）；團隊來源請維護者把 ".as_bytes(), &id, " 加進 kit.yaml 的 collect_sources".as_bytes()]));
            }
            if rw {
                return self.die("error", &cat(&["git 設定把 ".as_bytes(), &url, " 改到 ".as_bytes(), &real, "：--allow 不幫這種網址加清單".as_bytes()]));
            }
            add = true;
            if id.contains(&b'\\') {
                return self.no(&["網址不能有反斜線：".as_bytes(), &url]);
            }
        }
        path = path.strip_prefix(b"/").unwrap_or(&path).to_vec();
        path = path.strip_suffix(b"/").unwrap_or(&path).to_vec();
        let sl = cat(&[b"/", &path, b"/"]);
        if has(&sl, b"/../") || has(&sl, b"/./") {
            return self.die("error", "--path 不能有 .. 或 .".as_bytes());
        }

        // a yaml error (said: the lists not all read), a folder it could not write: stopped before anything is downloaded
        if !look {
            if self.held.as_ref().is_some_and(|h| !h.is_empty()) {
                return self.no(&["有一份 yaml 寫壞了（上面說是哪一份），先修好再收".as_bytes()]);
            }
            let ds = [cat(&[&dir, b"/skills"]), cat(&[&dir, b"/plugins"])];
            if let Some(d) = [&self.cache(), &dir, &ds[0], &ds[1]].into_iter().find(|d| !can_make(d)) {
                return self.no(&["沒辦法寫 ".as_bytes(), d]);
            }
            if let Some(d) = ds.iter().map(|d| cat(&[d, b"/", &name])).find(|d| !name.is_empty() && !deletable(d)) {
                return self.no(&["沒辦法換掉 ".as_bytes(), &d, "（裡面有不能寫的資料夾）".as_bytes()]);
            }
        }
        let tmp = self.mktemp("kit-collect")?;
        self.tmp = Some(tmp.clone());
        let mut repo = cat(&[&tmp, b"/repo"]);
        if let Some(k) = self.cached(&url, &rf) {
            repo = k;
        } else {
            if !look {
                let r = if rf.is_empty() { B::new() } else { cat(&["（".as_bytes(), &rf, "）".as_bytes()]) };
                self.say(&cat(&["從 ".as_bytes(), &id, " 下載".as_bytes(), &r, "…".as_bytes()]));
            }
            let mut av: Vec<&[u8]> = vec![b"-c", b"protocol.file.allow=always", b"clone", b"-q", b"--depth", b"1", b"--no-recurse-submodules"];
            if !rf.is_empty() {
                av.extend_from_slice(&[b"--branch", &rf]);
            }
            av.extend_from_slice(&[&url, &repo]);
            let mut c = Self::git_cmd(&av);
            Self::safe(&mut c);
            // (--look: git's words on stderr, stdout is the JSON's)
            let err2 = || -> std::io::Result<Stdio> {
                #[cfg(unix)]
                let h = std::os::fd::AsFd::as_fd(&std::io::stderr()).try_clone_to_owned();
                #[cfg(windows)]
                let h = std::os::windows::io::AsHandle::as_handle(&std::io::stderr()).try_clone_to_owned();
                h.map(Stdio::from)
            };
            let so = if self.json { err2().unwrap_or_else(|_| Stdio::inherit()) } else { Stdio::inherit() };
            let o = c.stdin(Stdio::inherit()).stdout(so).stderr(Stdio::piped()).output();
            let ok = o.as_ref().is_ok_and(|o| o.status.success());
            if !ok {
                // sed 's/^/  /' "$tmp/err" >&2
                let e = o.map(|o| o.stderr).unwrap_or_default();
                let (mut ind, mut st) = (B::new(), true);
                for &ch in &e {
                    if st {
                        ind.extend_from_slice(b"  ");
                    }
                    ind.push(ch);
                    st = ch == b'\n';
                }
                self.commit();
                self.err(&ind);
                return self.die("download_failed", &cat(&["沒辦法下載 ".as_bytes(), &url]));
            }
            repo = self.keep(&repo);
        }
        let sha = match Self::git_cmd(&[b"-C", &repo, b"rev-parse", b"HEAD"]).stdin(Stdio::inherit()).stderr(Stdio::piped()).output() {
            Ok(o) => {
                self.err(&o.stderr);
                chomp(o.stdout)
            }
            Err(_) => B::new(),
        };
        repo = match canon(&repo) {
            Some(r) => r,
            None => return self.no(&["進不了下載好的資料夾 ".as_bytes(), &repo]),
        };
        let pre = if path.is_empty() { B::new() } else { cat(&[b"/", &path]) };
        let mut cx = Ctx { dir, url, rf, path, name, skip, sha, repo, tmp, ok, can: !ok && own && !rw, look, force, add };
        // a plugin (.claude-plugin/plugin.json at the top, or in --path): the whole plugin, not its skills one by one
        if is_file(&cat(&[&cx.repo, &pre, b"/.claude-plugin/plugin.json"])) {
            return self.plugin(&mut cx);
        }
        self.skill(cx)
    }

    fn skill(&mut self, mut cx: Ctx) -> R<()> {
        let id = url_id(&cx.url);
        let found: Vec<B> = if !cx.path.is_empty() || is_file(&cat(&[&cx.repo, b"/SKILL.md"])) {
            vec![if cx.path.is_empty() { b".".to_vec() } else { cx.path.clone() }]
        } else {
            self.skill_dirs(&cx.repo)?
        };
        if found.is_empty() {
            return self.die("no_skill", &cat(&[&id, " 裡找不到 SKILL.md".as_bytes()]));
        }
        let dir = cx.dir.clone();
        if cx.look {
            // what kit would collect, as JSON (a screen program shows it before you collect)
            let pm = self.push_mode(&dir);
            let mut out = cat(&[
                b"{\"source\": ", &js(&basename(&dir)), b", \"dir\": ", &js(&dir), b", \"push\": ", &js(&pm), b", \"url\": ", &js(&cx.url), b", \"ref\": ", &js(&cx.rf),
                b", \"id\": ", &js(&id), b", \"commit\": ", &js(&cx.sha), b", \"allowed\": ", if cx.ok { b"true" } else { b"false" }, b", \"can_allow\": ",
                if cx.can { b"true" } else { b"false" }, b", \"skills\": [",
            ]);
            for (k, d) in found.iter().enumerate() {
                let src = if d == b"." { cx.repo.clone() } else { cat(&[&cx.repo, b"/", d]) };
                if !is_file(&cat(&[&src, b"/SKILL.md"])) {
                    return self.die("no_skill", &cat(&[&id, b"/", d, " 裡沒有 SKILL.md".as_bytes()]));
                }
                let sm = cat(&[&src, b"/SKILL.md"]);
                let mut n = cx.name.clone();
                if n.is_empty() {
                    n = fm_val(&sm, b"name");
                }
                let desc = fm_val(&sm, b"description");
                if n.is_empty() {
                    n = if d == b"." { basename(&id) } else { basename(d) };
                }
                let lic = self.license(&src, &cx.repo)?;
                let kind = match &lic {
                    Some(l) => self.kind_of(l)?,
                    None => "",
                };
                let s = self.scan(&src, false)?;
                let mut ex: &[u8] = b"";
                if exists(&cat(&[&dir, b"/skills/", &n])) {
                    ex = if self.lock_get(&dir, &n)?.is_empty() { b"own" } else { b"collected" };
                }
                if k > 0 {
                    out.push(b',');
                }
                out.extend_from_slice(&cat(&[
                    b"\n  {\"path\": ", &js(d), b", \"name\": ", &js(&n), b", \"valid\": ", if crate::sh::valid_name(&n) { b"true" } else { b"false" },
                    b", \"description\": ", &js(&desc), b", \"license\": ", &js(kind.as_bytes()), b", \"scripts\": ", &js(&s.scripts.join(&b' ')),
                    b", \"skipped\": ", s.skipped.to_string().as_bytes(), b", \"exists\": ", &js(ex), b", \"dest\": ", &js(&cat(&[&dir, b"/skills/", &n, b"/SKILL.md"])), b"}",
                ]));
            }
            out.extend_from_slice(b"\n]}\n");
            self.out3(&out);
            return Ok(());
        }
        if found.len() > 1 {
            let l: Vec<B> = found.iter().map(|f| cat(&[b"  ", f])).collect();
            return self.die("error", &cat(&[&id, " 裡有好幾個 skill，用 --path 選一個：\n".as_bytes(), &l.join(&b'\n')]));
        }
        cx.path = if found[0] == b"." { B::new() } else { found[0].clone() };
        let mut src = if cx.path.is_empty() { cx.repo.clone() } else { cat(&[&cx.repo, b"/", &cx.path]) };
        if is_dir(&src) {
            src = match canon(&src) {
                Some(c) => c,
                None => return self.no(&["進不了 ".as_bytes(), &src]),
            };
        }
        if !cat(&[&src, b"/"]).starts_with(&cat(&[&cx.repo, b"/"])) {
            return self.die("error", "--path 要在 repo 裡面".as_bytes());
        }
        let pp = if cx.path.is_empty() { B::new() } else { cat(&[b"/", &cx.path]) };
        let sm = cat(&[&src, b"/SKILL.md"]);
        if !is_file(&sm) {
            return self.die("error", &cat(&[&id, &pp, " 裡沒有 SKILL.md（用 --path 指出 skill 的資料夾）".as_bytes()]));
        }
        let mut name = cx.name.clone();
        if name.is_empty() {
            name = fm_val(&sm, b"name");
        }
        if name.is_empty() {
            name = if cx.path.is_empty() { basename(&id) } else { basename(&src) };
        }
        if !crate::sh::valid_name(&name) {
            return self.die("error", &cat(&["名字 ".as_bytes(), &name, " 不行（只能小寫英文、數字和 -），用 --name 給一個".as_bytes()]));
        }
        let dst = cat(&[&dir, b"/skills/", &name]);
        if exists(&dst) && self.lock_get(&dir, &name)?.is_empty() && !cx.force {
            return self.die("error", &cat(&[&basename(&dir), " 已經有 skill:".as_bytes(), &name, "，而且不是 collect 收的（要整份換掉加 --force，或用 --name 換名字）".as_bytes()]));
        }
        if !deletable(&dst) {
            return self.no(&["沒辦法換掉 ".as_bytes(), &dst, "（裡面有不能寫的資料夾）".as_bytes()]);
        }
        // license: the skill's own, else the repo's
        let Some(lic) = self.license(&src, &cx.repo)? else {
            return self.die("error", &cat(&[&id, " 沒有 LICENSE，不知道能不能用，不收".as_bytes()]));
        };
        let kind = self.kind_of(&lic)?;
        // copy: everything text, no links, no binaries, no git
        let s = self.scan(&src, true)?;
        let out = cat(&[&cx.tmp, b"/out"]);
        let _ = crate::nf::create_dir_all(bp(&out));
        self.put(&s, &out);
        let lb = basename(&lic);
        if lic != cat(&[&src, b"/", &lb]) {
            self.run("cp", &[&lic, &cat(&[&out, b"/", &lb])]);
        }
        let _ = crate::nf::create_dir_all(bp(&cat(&[&dir, b"/skills"])));
        self.swap_in(&out, &dst)?;
        let line = cat(&[&name, b"\t", &cx.url, b"\t", if cx.path.is_empty() { b"." } else { &cx.path }, b"\t", if cx.rf.is_empty() { b"-" } else { &cx.rf }, b"\t", &cx.sha, b"\t", kind.as_bytes(), b"\t", &today(), b"\t-\t", &commit_day(&cx.repo, &cx.sha)]);
        self.lock_set(&dir, &line);
        if let Some(t) = self.tmp.take() {
            rm_rf(&t);
        }
        if cx.add {
            self.yaml_list_add(&cat(&[&dir, b"/kit.yaml"]), b"collect_sources", &id)?;
            self.say(&cat(&["已把 ".as_bytes(), &id, " 加進 ".as_bytes(), &basename(&dir), "/kit.yaml 的 collect_sources".as_bytes()]));
        }
        self.say(&cat(&["已收 skill:".as_bytes(), &name, " ← ".as_bytes(), &id, &pp, b" @ ", p12(&cx.sha), "（授權 ".as_bytes(), kind.as_bytes(), "）".as_bytes()]));
        if kind == "unknown" {
            self.warn(&cat(&["認不出授權種類，請自己看 skills/".as_bytes(), &name, b"/", &lb]));
        }
        if kind == "GPL" {
            self.warn("GPL 類授權：改了再發布要公開原始碼，請確認可以用".as_bytes());
        }
        if !s.scripts.is_empty() {
            self.warn(&cat(&["這個 skill 有會執行的檔案，送出前請看過：".as_bytes(), &s.scripts.join(&b' ')]));
        }
        if Self::check_bad(&dir) {
            self.warn("kit check 有問題，送出前請先打  kit check  看看".as_bytes());
        }
        self.next(&dir, b"skill", &name);
        Ok(())
    }
    fn next(&mut self, dir: &[u8], kind: &[u8], n: &[u8]) {
        if self.push_mode(dir) == b"direct" {
            self.say(&cat(&["下一步：用 git diff 看收進來的檔案；沒問題就  kit push  送出，要用它就  kit add ".as_bytes(), kind, b" ", n]));
        } else {
            self.say("下一步：kit diff 看不到第三方的差異，請用 git diff 看；沒問題就  kit push  開 PR".as_bytes());
        }
    }

    /// collect_plugin: the plugin in REPO/PATH -> DIR/plugins/<name>: only what the tools load (the manifests, skills,
    /// commands, agents, hooks, MCP, package.json and the extension folders its pi/omp key names), text only; --skip leaves
    /// out more (and takes it out of plugin.json's hooks); the lock remembers --skip
    fn plugin(&mut self, cx: &mut Ctx) -> R<()> {
        let id = url_id(&cx.url);
        let dir = cx.dir.clone();
        let src0 = if cx.path.is_empty() { cx.repo.clone() } else { cat(&[&cx.repo, b"/", &cx.path]) };
        let src = match canon(&src0) {
            Some(c) => c,
            None => return self.no(&["進不了 ".as_bytes(), &src0]),
        };
        if !cat(&[&src, b"/"]).starts_with(&cat(&[&cx.repo, b"/"])) {
            return self.die("error", "--path 要在 repo 裡面".as_bytes());
        }
        let pj = cat(&[&src, b"/.claude-plugin/plugin.json"]);
        let pjd = crate::nf::read(bp(&pj)).ok();
        let n = if cx.name.is_empty() { unq(&jget(pjd.as_deref(), b"name")) } else { cx.name.clone() };
        let desc = unjs(&unq(&jget(pjd.as_deref(), b"description")));
        let lic = self.license(&src, &cx.repo)?;
        let kind = match &lic {
            Some(l) => self.kind_of(l)?,
            None => "",
        };
        let mut parts: Vec<B> = PARTS.iter().map(|p| p.to_vec()).collect();
        let pkg = crate::nf::read(bp(&cat(&[&src, b"/package.json"]))).ok();
        for x in [&b"pi"[..], b"omp"] {
            // the extension folders package.json names (./pi-extension/index.js -> pi-extension)
            let g = jget(pkg.as_deref(), &cat(&[x, b".extensions"]));
            let mut caps = Vec::new();
            for l in g.split(|&c| c == b'\n') {
                let t = &l[l.iter().take_while(|&&c| c == b' ').count()..];
                if let Some(r) = t.strip_prefix(b"\"./") {
                    caps.push(r[..r.iter().position(|&c| c == b'/' || c == b'"').unwrap_or(r.len())].to_vec());
                }
            }
            for e in words(&caps.join(&b'\n')) {
                // (a \ or : too: on Windows ..\..\x or C:x is a path out of the download, read and written as a file)
                if glob_ch(&e) || e.iter().any(|c| b"\\:".contains(c)) || e == b"." || e == b".." {
                    return self.no(&["package.json 的 extensions 指到的資料夾名字不行：".as_bytes(), &e, "，不收".as_bytes()]);
                }
                if !parts.contains(&e) {
                    parts.push(e);
                }
            }
        }
        let skips: Vec<B> = if cx.skip.is_empty() { Vec::new() } else { cx.skip.split(|&c| c == b',').map(|x| x.to_vec()).collect() };
        enum P {
            Dir(B, Scan),
            File(B, B, u32),
        }
        let mut ps: Vec<P> = Vec::new();
        let (mut scripts, mut skipped): (Vec<B>, usize) = (Vec::new(), 0);
        let mut pj_out: Option<B> = None;
        let folder = |n: &[u8]| {
            let p = cat(&[&src, b"/", n]);
            is_dir(&p) && !is_link(&p)
        };
        let mut i = 0;
        while i < parts.len() {
            let e = &parts[i].clone();
            i += 1;
            let p = cat(&[&src, b"/", e]);
            if !exists(&p) || skips.contains(e) {
                continue;
            }
            if is_dir(&p) && !is_link(&p) {
                let s = self.scan(&p, true)?;
                scripts.extend(s.scripts.iter().map(|x| cat(&[e, b"/", x])));
                skipped += s.skipped;
                if e == b".claude-plugin" {
                    pj_out = s.keep.iter().find(|(r, _, _)| r == b"plugin.json").map(|(_, d, _)| d.clone());
                }
                for (_, d, _) in &s.keep {
                    root_refs(d, &mut parts, &folder);
                }
                ps.push(P::Dir(e.clone(), s));
            } else if is_file(&p) && !is_link(&p) {
                let Ok(d) = crate::nf::read(bp(&p)) else { return self.no(&["讀不到 ".as_bytes(), &p]) };
                if d.is_empty() || text(&d) {
                    root_refs(&d, &mut parts, &folder);
                    // a top file that runs (package.json's, PARTS'): in 送出前請看過 too
                    if RUNS.iter().any(|x| e.ends_with(x)) || is_exec(&p) {
                        scripts.push(e.clone());
                    }
                    ps.push(P::File(e.clone(), d, mode_of(&p)));
                } else {
                    skipped += 1;
                }
            } else {
                skipped += 1;
            }
        }
        // --skip: out, and out of plugin.json's hooks (and a key whose value is a file in it, "types": "./x/..")
        let mut ops = B::new();
        let mut present = pj_out.is_some();
        for x in &skips {
            let pre = cat(&[x, b"/"]);
            scripts.retain(|s| s != x && !s.starts_with(&pre));
            if x == b".claude-plugin" || x == b".claude-plugin/plugin.json" {
                present = false;
            }
            if !cx.look && present {
                let d = pj_out.as_deref().unwrap_or(b"");
                ops.extend_from_slice(&cat(&[b"rmstr\thooks\t./", x, b"\n"]));
                for k in path_keys(d) {
                    let v = jget(Some(d), &k);
                    if v == cat(&[b"\"./", x, b"\""]) || v.starts_with(&cat(&[b"\"./", x, b"/"])) {
                        ops.extend_from_slice(&cat(&[b"del\t", &k, b"\n"]));
                    }
                }
            }
        }
        let new_pj = if ops.is_empty() {
            None
        } else {
            let r = Doc::parse(pj_out.as_deref().unwrap_or(b"")).and_then(|mut d| d.apply_ops(&ops, b"").map(|_| d.to_bytes()));
            match r {
                Ok(b) if Doc::parse(&b).is_ok() => Some(b),
                _ => return self.no(&["沒辦法把不收的（".as_bytes(), &cx.skip, "）從 plugin.json 拿掉：它的 hooks 不是清單，或檔案寫壞了；不收".as_bytes()]),
            }
        };
        let dst = cat(&[&dir, b"/plugins/", &n]);
        if !cx.look && !deletable(&dst) {
            return self.no(&["沒辦法換掉 ".as_bytes(), &dst, "（裡面有不能寫的資料夾）".as_bytes()]);
        }
        let mut ex: &[u8] = b"";
        if exists(&dst) {
            ex = if self.lock_get(&dir, &n)?.is_empty() { b"own" } else { b"collected" };
        }
        let scripts = scripts.join(&b' ');
        if cx.look {
            let pm = self.push_mode(&dir);
            let o = cat(&[
                b"{\"source\": ", &js(&basename(&dir)), b", \"dir\": ", &js(&dir), b", \"push\": ", &js(&pm), b", \"url\": ", &js(&cx.url), b", \"ref\": ", &js(&cx.rf),
                b", \"id\": ", &js(&id), b", \"commit\": ", &js(&cx.sha), b", \"allowed\": ", if cx.ok { b"true" } else { b"false" }, b", \"can_allow\": ",
                if cx.can { b"true" } else { b"false" }, b", \"skills\": [\n  {\"kind\": \"plugin\", \"path\": ", &js(if cx.path.is_empty() { b"." } else { &cx.path }),
                b", \"name\": ", &js(&n), b", \"valid\": ", if crate::sh::valid_name(&n) { b"true" } else { b"false" }, b", \"description\": ", &js(&desc),
                b", \"license\": ", &js(kind.as_bytes()), b", \"scripts\": ", &js(&scripts), b", \"skipped\": ", skipped.to_string().as_bytes(), b", \"exists\": ", &js(ex),
                b", \"dest\": ", &js(&cat(&[&dst, b"/.claude-plugin/plugin.json"])), b"}\n]}\n",
            ]);
            self.out3(&o);
            return Ok(());
        }
        let out = cat(&[&cx.tmp, b"/out"]);
        let _ = crate::nf::create_dir_all(bp(&out));
        for p in &ps {
            match p {
                P::Dir(e, s) => self.put(s, &cat(&[&out, b"/", e])),
                P::File(e, d, m) => {
                    copy_new(d, *m, &cat(&[&out, b"/", e]));
                }
            }
        }
        for x in &skips {
            rm_rf(&cat(&[&out, b"/", x]));
        }
        if !crate::sh::valid_name(&n) {
            return self.die("error", &cat(&["名字 ".as_bytes(), &n, " 不行（只能小寫英文、數字和 -），用 --name 給一個".as_bytes()]));
        }
        if exists(&dst) && self.lock_get(&dir, &n)?.is_empty() && !cx.force {
            return self.die("error", &cat(&[&basename(&dir), " 已經有 plugin:".as_bytes(), &n, "，而且不是 collect 收的（要整份換掉加 --force，或用 --name 換名字）".as_bytes()]));
        }
        if exists(&cat(&[&dir, b"/skills/", &n])) {
            if !exists(&dst) && self.lock_get(&dir, &n)?.split(|&c| c == b'\t').nth(1) == Some(&cx.url[..]) {
                return self.die("error", &cat(&[&basename(&dir), " 已經有了：".as_bytes(), &n, " 就是從這個網址收的，收成技能，不用再收成外掛".as_bytes()]));
            }
            return self.die("error", &cat(&[&basename(&dir), " 已經有同名的 skill:".as_bytes(), &n, "（外掛和 skill 不能同名：先拿掉那個 skill，或用 --name 換名字）".as_bytes()]));
        }
        let Some(lic) = lic else {
            return self.die("error", &cat(&[&id, " 沒有 LICENSE，不知道能不能用，不收".as_bytes()]));
        };
        let lb = basename(&lic);
        if !exists(&cat(&[&out, b"/", &lb])) {
            self.run("cp", &[&lic, &cat(&[&out, b"/", &lb])]);
        }
        let opj = cat(&[&out, b"/.claude-plugin/plugin.json"]);
        if let Some(b) = new_pj {
            if let Ok(mut f) = crate::nf::OpenOptions::new().write(true).truncate(true).open(bp(&opj)) {
                let _ = f.write_all(&b);
            }
            rm_rf(&cat(&[&opj, b".kit-backup"]));
        }
        rm_rf(&cat(&[&out, b"/.claude-plugin/marketplace.json"])); // the author's own list (where to download it): kit has its own
        let _ = crate::nf::create_dir_all(bp(&cat(&[&dir, b"/plugins"])));
        self.swap_in(&out, &dst)?;
        let line = cat(&[
            &n, b"\t", &cx.url, b"\t", if cx.path.is_empty() { b"." } else { &cx.path }, b"\t", if cx.rf.is_empty() { b"-" } else { &cx.rf }, b"\t", &cx.sha, b"\t", kind.as_bytes(), b"\t",
            &today(), b"\t", if cx.skip.is_empty() { b"-" } else { &cx.skip }, b"\t", &commit_day(&cx.repo, &cx.sha),
        ]);
        self.lock_set(&dir, &line);
        if let Some(t) = self.tmp.take() {
            rm_rf(&t);
        }
        if cx.add {
            self.yaml_list_add(&cat(&[&dir, b"/kit.yaml"]), b"collect_sources", &id)?;
            self.say(&cat(&["已把 ".as_bytes(), &id, " 加進 ".as_bytes(), &basename(&dir), "/kit.yaml 的 collect_sources".as_bytes()]));
        }
        let pp = if cx.path.is_empty() { B::new() } else { cat(&[b"/", &cx.path]) };
        let sk = if cx.skip.is_empty() { B::new() } else { cat(&["；沒收：".as_bytes(), &cx.skip]) };
        self.say(&cat(&["已收外掛 plugin:".as_bytes(), &n, " ← ".as_bytes(), &id, &pp, b" @ ", p12(&cx.sha), "（授權 ".as_bytes(), kind.as_bytes(), &sk, "）".as_bytes()]));
        if kind == "unknown" {
            self.warn(&cat(&["認不出授權種類，請自己看 plugins/".as_bytes(), &n, b"/", &lb]));
        }
        if kind == "GPL" {
            self.warn("GPL 類授權：改了再發布要公開原始碼，請確認可以用".as_bytes());
        }
        if !scripts.is_empty() {
            self.warn(&cat(&["這個外掛有會執行的檔案（hook 會在 agent 開始、送出訊息時自動跑），送出前請看過：".as_bytes(), &scripts]));
        }
        if Self::check_bad(&dir) {
            self.warn("kit check 有問題，送出前請先打  kit check  看看".as_bytes());
        }
        self.next(&dir, b"plugin", &n);
        Ok(())
    }

    /// collect_dates DIR: kit collect --dates: the upstream date of the lines of DIR's third_party.lock that have none
    /// (collected before kit 0.9.0), asked from each author's repo: only that commit, without its files
    fn dates(&mut self, dir: &[u8]) -> R<()> {
        self.check_maintainer(dir)?;
        let lf = Self::lock_file(dir);
        if !is_file(&lf) {
            self.say(&cat(&[&basename(dir), " 沒有 third_party.lock（還沒用 kit collect 收過東西）".as_bytes()]));
            return Ok(());
        }
        let d = crate::nf::read(bp(&lf)).unwrap_or_default();
        if d.contains(&0) {
            return self.no(&[&lf, " 裡有 NUL，讀不懂".as_bytes()]);
        }
        // while read: whole lines only, a CR at the end taken off
        let mut ls: Vec<B> = d.split(|&c| c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec()).collect();
        ls.pop();
        let todo = |l: &B| !(l.is_empty() || l[0] == b'#') && {
            let d9 = cut_f(l, 9);
            d9.is_empty() || d9 == b"-"
        };
        if ls.iter().any(&todo) && !can_make(dir) {
            return self.no(&["沒辦法寫 ".as_bytes(), dir]);
        }
        let tmp = self.mktemp("kit-dates")?;
        self.tmp = Some(tmp.clone());
        let r = cat(&[&tmp, b"/r"]);
        let (mut got, mut miss) = (0, 0);
        for l in ls.iter().filter(|l| todo(l)) {
            let n = l.split(|&c| c == b'\t').next().unwrap_or(b"").to_vec();
            let (url, sha) = (cut_f(l, 2), cut_f(l, 5));
            let mut day = B::new();
            if url.first() != Some(&b'-') && sha.first() != Some(&b'-') && self.allowed(&url, dir) && self.host_sub(&url, dir) {
                rm_rf(&r);
                let init = Self::git_cmd(&[b"init", b"-q", &r]).stdin(Stdio::inherit()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
                if init {
                    let mut c = Self::git_cmd(&[b"-C", &r, b"-c", b"protocol.file.allow=always", b"fetch", b"-q", b"--depth", b"1", b"--filter=blob:none", b"--no-tags", &url, &sha]);
                    Self::safe(&mut c);
                    if c.stdin(Stdio::inherit()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
                        day = Self::git_q(&[b"-C", &r, b"log", b"-1", b"--format=%cd", b"--date=short", b"FETCH_HEAD"]).1;
                    }
                }
            }
            if !day.is_empty() {
                let mut f: Vec<B> = l.split(|&c| c == b'\t').map(|x| x.to_vec()).collect();
                while f.len() < 8 {
                    f.push(b"-".to_vec());
                }
                if f.len() < 9 {
                    f.push(day.clone());
                } else {
                    f[8] = day.clone();
                }
                self.lock_set(dir, &f.join(&b'\t'));
                self.say(&cat(&[b"  ", &n, "：".as_bytes(), &day]));
                got += 1;
            } else {
                self.warn(&cat(&[&n, "：問不到 ".as_bytes(), &url_id(&url), " 的 ".as_bytes(), p12(&sha), "（不在 collect_sources、連不到，或那個 commit 不在了），日期留空".as_bytes()]));
                miss += 1;
            }
        }
        if let Some(t) = self.tmp.take() {
            rm_rf(&t);
        }
        let m = if miss == 0 { String::new() } else { format!("，{miss} 個問不到") };
        self.say(format!("kit：補了 {got} 個日期{m}").as_bytes());
        Ok(())
    }
    /// ( PUSH_DIR=DIR check_host URL ) 2>/dev/null: its stop's JSON still on stdout (fd 3) with --look
    fn host_sub(&mut self, url: &[u8], dir: &[u8]) -> bool {
        match self.host_ok(url, dir, false) {
            Ok(()) => true,
            Err((c, m)) => {
                if self.json {
                    self.out3(&cat(&[b"{\"error\": {\"code\": ", &js(c.as_bytes()), b", \"message\": ", &js(&m), b"}}\n"]));
                }
                false
            }
        }
    }
}

/// yaml_list_add's awk, a KEY: line there: VALUE in its [ ] on that line, or a "- VALUE" line after its - lines; None: a KEY
/// line it cannot read (exit 3)
fn ylist(d: &[u8], k: &[u8], v: &[u8]) -> Option<B> {
    let kc = cat(&[k, b":"]);
    let lead = |l: &[u8]| l.iter().take_while(|&&c| c == b' ' || c == b'\t').count();
    let blank = |l: &[u8]| {
        let t = &l[lead(l)..];
        t.is_empty() || t == b"\r" || t[0] == b'#'
    };
    let item_l = |l: &[u8]| {
        let t = &l[lead(l)..];
        t.len() >= 2 && t[0] == b'-' && (t[1] == b' ' || t[1] == b'\t')
    };
    let (mut o, mut st, mut ind, mut eol, mut hold) = (B::new(), 0u8, B::new(), B::new(), Vec::<B>::new());
    let pr = |o: &mut B, l: &[u8]| {
        o.extend_from_slice(l);
        o.push(b'\n');
    };
    for l in recs(d) {
        if st == 1 && item_l(l) {
            for h in hold.drain(..) {
                pr(&mut o, &h);
            }
            ind = l[..l.iter().position(|&c| c == b'-').unwrap_or(0)].to_vec();
            pr(&mut o, l);
            continue;
        }
        if st == 1 && blank(l) {
            hold.push(l.to_vec());
            continue;
        }
        if st == 1 {
            pr(&mut o, &cat(&[&ind, b"- ", v, &eol]));
            for h in hold.drain(..) {
                pr(&mut o, &h);
            }
            st = 2;
        }
        if st == 0 && l.starts_with(&kc) {
            eol = if l.ends_with(b"\r") { b"\r".to_vec() } else { B::new() };
            let rest = &l[kc.len()..];
            if rest[lead(rest)..].starts_with(b"[") {
                if !rest.contains(&b']') {
                    return None;
                }
                let a = l.iter().position(|&c| c == b'[').unwrap_or(0);
                let b = l.iter().position(|&c| c == b']').unwrap_or(0);
                let inner = &l[a + 1..b.max(a + 1)];
                let iv = if inner.iter().all(|&c| c == b' ' || c == b'\t') { v.to_vec() } else { cat(&[inner, b", ", v]) };
                pr(&mut o, &cat(&[&l[..a + 1], &iv, &l[b..]]));
                st = 2;
                continue;
            }
            if !blank(rest) {
                return None;
            }
            st = 1;
            ind = b"  ".to_vec();
            pr(&mut o, l);
            continue;
        }
        pr(&mut o, l);
    }
    if st == 1 {
        pr(&mut o, &cat(&[&ind, b"- ", v, &eol]));
        for h in hold.drain(..) {
            pr(&mut o, &h);
        }
        st = 2;
    }
    (st != 0).then_some(o)
}
/// date +%Y-%m-%d
fn today() -> B {
    crate::sh::date(&["+%Y-%m-%d"]).map(|s| s.trim_end().as_bytes().to_vec()).unwrap_or_default()
}
/// commit_day REPO COMMIT: its date (YYYY-MM-DD), else -
fn commit_day(repo: &[u8], sha: &[u8]) -> B {
    let (ok, o) = Col::git_q(&[b"-C", repo, b"log", b"-1", b"--format=%cd", b"--date=short", sha]);
    if ok {
        o
    } else {
        b"-".to_vec()
    }
}

/// kit-rs collect ARGS: cmd_collect's (its bash went, #357; with unix/kit's json_mode for --look)
pub fn main(a: &[B]) -> i32 {
    let json = a.iter().any(|x| x == b"--look");
    let mut c = Col::new(json);
    let r = c.main(a);
    if let Some(t) = c.tmp.take() {
        rm_rf(&t);
    }
    match r {
        Ok(()) => {
            c.commit();
            0
        }
        Err(x) => {
            c.commit();
            x
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn root_refs_takes_folders_however_written() {
        let mut p = vec![b"skills".to_vec()];
        root_refs(b"${CLAUDE_PLUGIN_ROOT}/prompts/a.md \"${CLAUDE_PLUGIN_ROOT}\"/scripts/x.sh $CLAUDE_PLUGIN_ROOT\\win\\y ${CLAUDE_PLUGIN_ROOT}/README.md ${CLAUDE_PLUGIN_ROOT}/../up/x ${CLAUDE_PLUGIN_ROOT}/.git/c ${CLAUDE_PLUGIN_ROOT}/skills/z", &mut p, &|_| true);
        assert_eq!(p, [&b"skills"[..], b"prompts", b"scripts", b"win"]);
        // inside hooks.json: \"${CLAUDE_PLUGIN_ROOT}\"/hooks/a.sh, ${CLAUDE_PLUGIN_ROOT}\\bin\\b.cmd
        root_refs(br#"{"command": "\"${CLAUDE_PLUGIN_ROOT}\"/hooks/a.sh", "w": "${CLAUDE_PLUGIN_ROOT}\\bin\\b.cmd"}"#, &mut p, &|_| true);
        assert_eq!(p, [&b"skills"[..], b"prompts", b"scripts", b"win", b"hooks", b"bin"]);
        root_refs(b"uv run \"${RUST_REVIEW_PLUGIN_ROOT}/scripts/a.py\" ${X_PLUGIN_ROOT}/lib/b", &mut p, &|_| true);
        // "${CLAUDE_PLUGIN_ROOT}/run.sh" quoted in JSON: run.sh\ looks like a folder; not one, not taken
        root_refs(br#"{"command": "\"${CLAUDE_PLUGIN_ROOT}/run.sh\""}"#, &mut p, &|n| n != b"run.sh");
        assert!(!p.contains(&b"run.sh".to_vec()));
        assert_eq!(p, [&b"skills"[..], b"prompts", b"scripts", b"win", b"hooks", b"bin", b"lib"]);
    }
    #[test]
    fn helpers() {
        assert_eq!(url_id(b"https://u:p@git.example/a/r.git/"), b"git.example/a/r");
        assert_eq!(url_id(b"git@host:a/r.git"), b"host/a/r");
        assert_eq!(url_id(b"file:///x/y"), b"/x/y");
        let w = web_repo(b"https://git.example.org/a/r/blob/v1/x/SKILL.md?plain=1").unwrap();
        assert_eq!((w.0.as_slice(), w.1.as_slice(), w.2.as_slice()), (&b"https://git.example.org/a/r"[..], &b"v1"[..], &b"x"[..]));
        assert!(web_repo(b"https://gitlab.com/a/r/-/tree/dev").is_some_and(|w| w.0 == b"https://gitlab.com/a/r" && w.1 == b"dev" && w.2.is_empty()));
        assert!(web_repo(b"https://git.example.org/a/r").is_none());
        for (u, r, p) in [(&b"https://git.example.org/a/r/tree/main/skills/tdd/"[..], &b"main"[..], &b"skills/tdd"[..]), (b"https://git.example.org/a/r/src/branch/main/s", b"main", b"s")] {
            assert!(web_repo(u).is_some_and(|w| w.0 == b"https://git.example.org/a/r" && w.1 == r && w.2 == p));
        }
        assert_eq!(license_kind(b"x\n  GNU Lesser General Public License\n"), "GPL");
        assert_eq!(license_kind(b"GNU   GENERAL PUBLIC LICENSE"), "GPL");
        assert_eq!(ylist(b"a: 1\ncollect_sources: [x]  # c\n", b"collect_sources", b"y").unwrap(), b"a: 1\ncollect_sources: [x, y]  # c\n");
        assert_eq!(ylist(b"collect_sources:\n  - a\n\n# m\nb: 2\n", b"collect_sources", b"y").unwrap(), b"collect_sources:\n  - a\n  - y\n\n# m\nb: 2\n");
        assert!(ylist(b"collect_sources: x\n", b"collect_sources", b"y").is_none());
        assert_eq!(path_keys(b"{\"types\": \"./hooks/t\", \"a\":\"./b\"}"), vec![b"types".to_vec(), b"a".to_vec()]);
        assert_eq!(unjs(b"a\\\\\\\"b\\/c"), b"a\\\"b/c");
    }
}
