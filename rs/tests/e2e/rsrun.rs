//! What the kit-rs gold sections (rs-write, rs-office: tests/sh/rs-*.sh, kit-rs's output against what bash left) share: kit-rs run
//! with its stdout and stderr apart and its stdin from a file, in an environment of the step's own (the old scripts' env VAR=...);
//! the fake date; grep's regular expressions (the old checks' greps, written as they were); JSON arrays of objects. On top of
//! rs_gold.rs (g3's: lib.sh's environment, gold, cp_r, rm_rf): a section brings both in, #[path = "../rs_gold.rs"] mod g; first, then
//! #[path = "../rsrun.rs"] mod rsrun;
#![allow(dead_code)]
use super::g;
use crate::ctx::Ctx;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const B0: i64 = 1796700000;
/// the steps' time zones (step I: ZS[I % 3])
pub const ZS: [&str; 3] = ["Asia/Taipei", "UTC", "America/Los_Angeles"];

/// a program's run: its exit code (-1: killed by a signal, not started), its stdout and stderr apart, as bytes
pub struct Ran {
    pub rc: i32,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}
impl Ran {
    /// stdout as text, the new lines at its end gone ($(...))
    pub fn o(&self) -> String {
        String::from_utf8_lossy(&self.out).trim_end_matches('\n').to_string()
    }
    /// stdout then stderr (2>&1 into a file: what a grep reads)
    pub fn all(&self) -> String {
        String::from_utf8_lossy(&[&self.out[..], &self.err[..]].concat()).into_owned()
    }
}

pub type Env = BTreeMap<String, String>;

/// lib.sh's environment (g::cmd's: the runner's PATH with the section's bin and fakes first, HOME, the fixed KIT_ ones) and
/// tests/run.sh's KIT_RS_AS_BASH=1 for these sections (kit-rs as bash: what only kit-rs does left out where compared)
pub fn base(t: &Ctx) -> Env {
    let c = g::cmd(t, "true");
    let mut e: Env = c.get_envs().filter_map(|(k, v)| Some((k.to_string_lossy().into_owned(), v?.to_string_lossy().into_owned()))).collect();
    e.insert("KIT_RS_AS_BASH".into(), "1".into());
    e
}
/// E with KV set
pub fn set(e: &Env, kv: &[(&str, &str)]) -> Env {
    let mut e = e.clone();
    for (k, v) in kv {
        e.insert(k.to_string(), v.to_string());
    }
    e
}
/// kit as the agents run it (ctx.rs kit_sh: kit-rs, KIT_RS's)
pub fn unix_kit(t: &Ctx) -> String {
    t.kit_sh().display().to_string()
}

/// PROG ARGS in DIR with ENV only, stdin from IN (None: nothing): g::run_in with a stdin (the Stop hook's input)
pub fn exec(prog: impl AsRef<std::ffi::OsStr>, args: &[&str], dir: &Path, env: &Env, input: Option<&Path>) -> Ran {
    let mut c = Command::new(prog);
    c.args(args).env_clear().envs(env).current_dir(dir);
    c.stdin(match input.and_then(|p| std::fs::File::open(p).ok()) {
        Some(f) => Stdio::from(f),
        None => Stdio::null(),
    });
    match c.output() {
        Ok(o) => Ran { rc: g::rc_of(o.status), out: o.stdout, err: o.stderr },
        Err(e) => Ran { rc: -1, out: Vec::new(), err: format!("(not started: {e})").into_bytes() },
    }
}

/// the old sections' fake date in DIR: date +FORMAT (and yesterday: -v-1d, -d yesterday) at KIT_RS_NOW (bash's own steps read it)
pub fn fake_date(t: &Ctx, dir: &Path) {
    let gnu = Command::new("/bin/date").args(["-d", "@0", "+%s"]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    let da = if gnu { "-d @$KIT_RS_NOW" } else { "-r $KIT_RS_NOW" };
    let s = format!(
        "#!/bin/sh\ncase \"$1\" in +*) [ -n \"$KIT_RS_NOW\" ] && exec /bin/date {da} \"$@\";; -v-1d) [ -n \"$KIT_RS_NOW\" ] && {{ shift; KIT_RS_NOW=$((KIT_RS_NOW - 86400)); exec /bin/date {da} \"$@\"; }};; -d) [ -n \"$KIT_RS_NOW\" ] && [ \"$2\" = yesterday ] && {{ shift 2; KIT_RS_NOW=$((KIT_RS_NOW - 86400)); exec /bin/date {da} \"$@\"; }};; esac\nexec /bin/date \"$@\"\n"
    );
    script(t, &dir.join("date"), &s);
}
/// TEXT written to P, made runnable
pub fn script(t: &Ctx, p: &Path, text: &str) {
    t.w(p, text);
    #[cfg(unix)]
    g::chmod(p, 0o755);
}

/// FROM made TO (TO taken away first): mv
pub fn mv(from: &Path, to: &Path) {
    g::rm_rf(to);
    let _ = std::fs::rename(from, to);
}
pub fn read_b(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap_or_default()
}
/// TEXT added at the end of P
pub fn append(p: &Path, text: impl AsRef<[u8]>) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = f.write_all(text.as_ref());
    }
}
/// the fields with a tab between, a new line after (the old sections' tl)
pub fn tl(f: &[&str]) -> String {
    f.join("\t") + "\n"
}
/// printf '%s\n' ARGS...
pub fn lines(a: &[&str]) -> String {
    a.iter().map(|x| format!("{x}\n")).collect()
}

pub fn sha(b: &[u8]) -> String {
    g::sha256_hex(b)
}
/// perl's s/(?<!B)\QV\E(?!A)/TO/g on X (B, A: the bytes that may not be next to it; none: plain)
pub fn sub(x: &[u8], v: &[u8], to: &[u8], before: fn(u8) -> bool, after: fn(u8) -> bool) -> Vec<u8> {
    if v.is_empty() {
        return x.to_vec();
    }
    let (mut o, mut i) = (Vec::new(), 0);
    while i < x.len() {
        if x[i..].starts_with(v) && (i == 0 || !before(x[i - 1])) && x.get(i + v.len()).is_none_or(|&c| !after(c)) {
            o.extend_from_slice(to);
            i += v.len();
        } else {
            o.push(x[i]);
            i += 1;
        }
    }
    o
}
/// [A-Za-z0-9.-]
pub fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'.' || c == b'-'
}
pub fn never(_: u8) -> bool {
    false
}

// ---------- grep: the old checks' patterns as written (BRE: grep; ERE: grep -E), a line at a time ----------
enum N {
    C(char),
    Any,
    Cls(Vec<(char, char)>, bool),
    G(Vec<Vec<(N, usize, usize)>>),
    Bol,
    Eol,
}
type Seq = Vec<(N, usize, usize)>;
fn parse(p: &[char], i: &mut usize, ere: bool) -> Vec<Seq> {
    let mut alts: Vec<Seq> = vec![Vec::new()];
    while *i < p.len() {
        let c = p[*i];
        *i += 1;
        let first = alts.last().is_some_and(|s| s.is_empty());
        let n = match c {
            '|' if ere => {
                alts.push(Vec::new());
                continue;
            }
            ')' if ere => return alts,
            '(' if ere => N::G(parse(p, i, ere)),
            '.' => N::Any,
            '^' if first => N::Bol,
            '$' if *i == p.len() || (ere && matches!(p[*i], ')' | '|')) => N::Eol,
            '\\' => {
                *i += 1;
                N::C(p[*i - 1])
            }
            '[' => {
                let neg = p[*i] == '^';
                if neg {
                    *i += 1;
                }
                let (mut v, mut first) = (Vec::new(), true);
                while first || p[*i] != ']' {
                    first = false;
                    let a = p[*i];
                    *i += 1;
                    if p[*i] == '-' && p[*i + 1] != ']' {
                        v.push((a, p[*i + 1]));
                        *i += 2;
                    } else {
                        v.push((a, a));
                    }
                }
                *i += 1;
                N::Cls(v, neg)
            }
            c => N::C(c),
        };
        let q = match p.get(*i) {
            Some('*') => (0, usize::MAX),
            Some('+') if ere => (1, usize::MAX),
            Some('?') if ere => (0, 1),
            _ => (1, 1),
        };
        if q != (1, 1) {
            *i += 1;
        }
        alts.last_mut().unwrap().push((n, q.0, q.1));
    }
    alts
}
fn m_seq(q: &[(N, usize, usize)], s: &[char], i: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    match q.split_first() {
        None => k(i),
        Some(((n, lo, hi), rest)) => m_rep(n, *lo, *hi, 0, rest, s, i, k),
    }
}
#[allow(clippy::too_many_arguments)]
fn m_rep(n: &N, lo: usize, hi: usize, c: usize, rest: &[(N, usize, usize)], s: &[char], i: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    if c < hi && m_one(n, s, i, &mut |j| (j > i || hi == 1) && m_rep(n, lo, hi, c + 1, rest, s, j, k)) {
        return true;
    }
    c >= lo && m_seq(rest, s, i, k)
}
fn m_one(n: &N, s: &[char], i: usize, k: &mut dyn FnMut(usize) -> bool) -> bool {
    match n {
        N::C(c) => s.get(i) == Some(c) && k(i + 1),
        N::Any => i < s.len() && k(i + 1),
        N::Cls(v, neg) => s.get(i).is_some_and(|c| v.iter().any(|&(a, b)| a <= *c && *c <= b) != *neg) && k(i + 1),
        N::G(alts) => alts.iter().any(|q| m_seq(q, s, i, k)),
        N::Bol => i == 0 && k(i),
        N::Eol => i == s.len() && k(i),
    }
}
/// line L matches P (ERE: grep -E's; FULL: grep -x)
pub fn rx(p: &str, l: &str, ere: bool, full: bool) -> bool {
    let (pc, s): (Vec<char>, Vec<char>) = (p.chars().collect(), l.chars().collect());
    let ast = parse(&pc, &mut 0, ere);
    let n = s.len();
    (0..=if full { 0 } else { n }).any(|st| ast.iter().any(|q| m_seq(q, &s, st, &mut |j| !full || j == n)))
}
/// TEXT's lines (a last one without its new line too)
pub fn text_lines(text: &str) -> impl Iterator<Item = &str> {
    text.strip_suffix('\n').unwrap_or(text).split('\n').filter(move |_| !text.is_empty())
}
/// grep -q P (BRE) on TEXT
pub fn grep(text: &str, p: &str) -> bool {
    text_lines(text).any(|l| rx(p, l, false, false))
}
/// grep -qE P
pub fn grep_e(text: &str, p: &str) -> bool {
    text_lines(text).any(|l| rx(p, l, true, false))
}
/// grep -qx P
pub fn grep_x(text: &str, p: &str) -> bool {
    text_lines(text).any(|l| rx(p, l, false, true))
}
/// grep -c P
pub fn grep_c(text: &str, p: &str) -> usize {
    text_lines(text).filter(|l| rx(p, l, false, false)).count()
}
/// the file at P as text ("" when not there)
pub fn rd(p: &Path) -> String {
    String::from_utf8_lossy(&read_b(p)).into_owned()
}
/// -s P: there and not empty
pub fn nonempty(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.len() > 0)
}
/// the regular expressions above, checked once (a wrong one would pass a check that should fail)
pub fn selfcheck() {
    assert!(rx("^a.c$", "abc", false, false) && !rx("^a.c$", "abcd", false, false));
    assert!(rx("t[0-9]* task=", "label t12 task=3", false, false) && rx("^20.(idle|ask)", "20\task", true, false) && !rx("^20.(idle|ask)", "20\tact", true, false));
    assert!(rx("2am (UTC)$", "x 2am (UTC)", false, false) && !rx("2am (UTC)$", "x 2am UTC", false, false));
    assert!(rx(r"\[你的回答\] x", "send t7 [你的回答] x", false, false) && rx("a|b", "x a|b", false, false) && !rx("a|b", "a", false, false));
    assert!(rx("[0-9]+ 題", "等站長 12 題", true, false) && !rx("[0-9]+ 題", "等站長 題", true, false) && rx("agent", "agent", false, true) && !rx("agent", "agents", false, true));
    assert!(!grep("", "^") && grep("a\n", "^a$") && grep_c("x\ny\nx", "x") == 2);
}

// ---------- JSON (kit_rs::json's leaves: a value a line, its keys and 1-based indexes before it with tabs) ----------
fn leaves(text: &str) -> Vec<Vec<String>> {
    let Ok(d) = kit_rs::json::Doc::parse(text.as_bytes()) else { return Vec::new() };
    String::from_utf8_lossy(&d.leaves()).lines().map(|l| l.split('\t').map(String::from).collect()).collect()
}
fn unq(v: &str) -> String {
    match v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        Some(x) => x.replace("\\\"", "\"").replace("\\\\", "\\"),
        None => v.to_string(),
    }
}
/// the objects of the array at KEY (the top's): each its keys (a nested one's joined by tabs) to their values, a string's quotes off
pub fn recs(text: &str, key: &str) -> Vec<BTreeMap<String, String>> {
    let mut v: Vec<BTreeMap<String, String>> = Vec::new();
    for l in leaves(text) {
        if l.len() < 4 || l[0] != key {
            continue;
        }
        let Ok(i) = l[1].parse::<usize>() else { continue };
        while v.len() < i {
            v.push(BTreeMap::new());
        }
        v[i - 1].insert(l[2..l.len() - 1].join("\t"), unq(&l[l.len() - 1]));
    }
    v
}
/// the values of the array at KEY (the top's), a string's quotes off
pub fn arr(text: &str, key: &str) -> Vec<String> {
    leaves(text).into_iter().filter(|l| l.len() == 3 && l[0] == key).map(|l| unq(&l[2])).collect()
}
/// an object of K V pairs (recs' kind)
pub fn obj(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
pub fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}
/// an hc log with the folder of its own a file is put from (conf/ctx/put.XXXXXX, another name each time) written put.X
pub fn put_x(b: &[u8]) -> Vec<u8> {
    const D: &[u8] = b"/ctx/put.";
    let (mut o, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let n = i + D.len();
        if b[i..].starts_with(D) && b.get(n + 6) == Some(&b'/') && b[n..n + 6].iter().all(u8::is_ascii_alphanumeric) {
            o.extend_from_slice(D);
            o.push(b'X');
            i = n + 6;
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    o
}
