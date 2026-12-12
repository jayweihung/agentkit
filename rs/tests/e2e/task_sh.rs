//! The shell bits the kit task sections task9–task12 shared (tests/lib.sh's tnorm and same, sed's HH:MM, a subshell's output,
//! python's print), for #[path] use next to task_env: `#[path = "../task_sh.rs"] mod task_sh;`.
#![allow(dead_code)]
use super::task_env::*;
use crate::ctx::{Ctx, Out};
use std::path::Path;

// ---------- the task sections' shell bits (g5: for task_env when it moves into ctx) ----------
/// ( cd W; export AGENTKIT_CONFIG=CONF [PATH="$FHC:$PATH"] ): kit runs there with those cards
pub fn sub(t: &mut Ctx, _x: &Tk, conf: &Path, w: &Path, hc: bool) {
    std::fs::create_dir_all(w).unwrap();
    t.env("AGENTKIT_CONFIG", conf);
    t.cd(w);
    if hc {
        t.hc_on();
    }
}
/// out of sub: the section's cards, W, the stub hc, no KIT_TAB / HOME / PATH of its own
pub fn back(t: &mut Ctx, x: &Tk) {
    t.env("AGENTKIT_CONFIG", &x.conf);
    t.cd(&x.w);
    t.hc_off();
    t.unenv("KIT_TAB");
    let h = t.home();
    t.env("HOME", &h);
    path_back(t);
}
/// PATH="DIR:$PATH" (another fake hc first)
pub fn path_first(t: &mut Ctx, d: &Path) {
    let sep = if t.win() { ";" } else { ":" };
    let p = format!("{}{sep}{}{sep}{}{sep}{}", d.display(), t.bin().display(), t.fakes().display(), std::env::var("PATH").unwrap_or_default());
    t.env("PATH", p);
}
/// PATH as it was (the section's bin first)
pub fn path_back(t: &mut Ctx) {
    let sep = if t.win() { ";" } else { ":" };
    let p = format!("{}{sep}{}{sep}{}", t.bin().display(), t.fakes().display(), std::env::var("PATH").unwrap_or_default());
    t.env("PATH", p);
}
/// KIT_TAB=TAB kit ARGS 2>&1 (TAB "": no KIT_TAB)
pub fn kt(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    if !tab.is_empty() {
        t.env("KIT_TAB", tab);
    }
    let o = t.kit(a);
    t.unenv("KIT_TAB");
    o
}
/// KIT_TAB=TAB kit ARGS 2>/dev/null
pub fn kto(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    if !tab.is_empty() {
        t.env("KIT_TAB", tab);
    }
    let o = t.kit_out(a);
    t.unenv("KIT_TAB");
    o
}
/// what a subshell printed: each command's output after the other (as $(…) has it at the end: no last new lines)
#[derive(Default)]
pub struct Buf(pub String);
impl Buf {
    pub fn o(&mut self, o: &Out) {
        self.s(o.text());
    }
    /// a line or lines (nothing when empty)
    pub fn s(&mut self, s: &str) {
        if !s.is_empty() {
            self.0.push_str(s);
            self.0.push('\n');
        }
    }
    pub fn get(&self) -> String {
        self.0.trim_end_matches('\n').to_string()
    }
}
/// sed -E 's/[0-9]{2}:[0-9]{2}/HH:MM/g'
pub fn hm(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if i + 5 <= b.len() && b[i].is_ascii_digit() && b[i + 1].is_ascii_digit() && b[i + 2] == b':' && b[i + 3].is_ascii_digit() && b[i + 4].is_ascii_digit() {
            o.extend_from_slice(b"HH:MM");
            i += 5;
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(o).unwrap()
}
/// shn: a shot's time (sed -E 's/[0-9]{10}-(say|[0-9]+)-/T-\1-/g'), a clock time: the same in each run
pub fn shn(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    'outer: while i < b.len() {
        if i + 11 <= b.len() && b[i..i + 10].iter().all(u8::is_ascii_digit) && b[i + 10] == b'-' {
            let r = &b[i + 11..];
            let n = if r.starts_with(b"say") { 3 } else { r.iter().take_while(|c| c.is_ascii_digit()).count() };
            if n > 0 && r.get(n) == Some(&b'-') {
                o.extend_from_slice(b"T-");
                o.extend_from_slice(&r[..n]);
                o.push(b'-');
                i += 11 + n + 1;
                continue 'outer;
            }
        }
        o.push(b[i]);
        i += 1;
    }
    hm(&String::from_utf8(o).unwrap())
}
/// tests/lib.sh's tnorm, a line at a time: what is counted from now (N 分鐘), level, ci:next's usage words out
pub fn tnorm(s: &str) -> String {
    let mut o = Vec::new();
    for l in s.split('\n') {
        let f: Vec<&str> = l.split([' ', '\t']).collect();
        if f.len() == 3 && f[0] == "set" && !f[1].is_empty() && f[2] == "level" {
            continue;
        }
        let mut l = l.replace(" [--level 緊急|優先|一般|不急]", "").replace("|bounds|level <值>", "|bounds <值>");
        l = l.replacen("ci 還沒推：next@<repo>（英文字母、數字、. _ -）；", "", 1);
        l = drop_level(&l);
        l = over_n(&l);
        o.push(count_n(&l));
    }
    o.join("\n")
}
fn drop_level(l: &str) -> String {
    let mut s = l.to_string();
    let k = ", \"level\": \"";
    let mut from = 0;
    while let Some(i) = s[from..].find(k).map(|i| i + from) {
        match s[i + k.len()..].find('"') {
            Some(j) => s.replace_range(i..i + k.len() + j + 1, ""),
            None => break,
        }
        from = i;
    }
    s
}
fn over_n(l: &str) -> String {
    let k = "\"over\": ";
    let mut o = String::new();
    let mut r = l;
    while let Some(i) = r.find(k) {
        let d = r[i + k.len()..].bytes().take_while(u8::is_ascii_digit).count();
        o.push_str(&r[..i + k.len()]);
        if d > 0 {
            o.push('N');
        }
        r = &r[i + k.len() + d..];
    }
    o + r
}
/// s/(不到 )?[0-9]+ (分鐘|小時|天)/N \2/g
fn count_n(l: &str) -> String {
    let mut o = String::new();
    let mut i = 0;
    while i < l.len() {
        let r = &l[i..];
        let pre = if r.starts_with("不到 ") { "不到 ".len() } else { 0 };
        let try_at = |p: usize| -> Option<(usize, &str)> {
            let q = &r[p..];
            let d = q.bytes().take_while(u8::is_ascii_digit).count();
            if d == 0 || !q[d..].starts_with(' ') {
                return None;
            }
            ["分鐘", "小時", "天"].iter().find(|u| q[d + 1..].starts_with(**u)).map(|u| (p + d + 1 + u.len(), *u))
        };
        if let Some((n, u)) = try_at(pre) {
            o.push_str("N ");
            o.push_str(u);
            i += n;
            continue;
        }
        let c = r.chars().next().unwrap();
        o.push(c);
        i += c.len_utf8();
    }
    o
}
/// same A B: the same after tnorm (and $(…)'s last new lines off)
pub fn same(a: &str, b: &str) -> bool {
    tnorm(a).trim_end_matches('\n') == tnorm(b).trim_end_matches('\n')
}
/// grep -c TEXT
pub fn grep_c(s: &str, p: &str) -> usize {
    s.lines().filter(|l| l.contains(p)).count()
}
/// grep -qx LINE
pub fn has_line(s: &str, l: &str) -> bool {
    s.lines().any(|x| x == l)
}
/// a line with these parts in this order (a regex A.*B.*C)
pub fn seq(l: &str, parts: &[&str]) -> bool {
    let mut r = l;
    for p in parts {
        match r.find(p) {
            Some(i) => r = &r[i + p.len()..],
            None => return false,
        }
    }
    true
}
/// sed -n '/^A$/,/^B$/p'
pub fn between(s: &str, a: &str, b: &str) -> String {
    let mut o = Vec::new();
    let mut on = false;
    for l in s.lines() {
        if !on && l == a {
            on = true;
            o.push(l);
            continue;
        }
        if on {
            o.push(l);
            if l == b {
                on = false;
            }
        }
    }
    o.join("\n")
}
/// python's str() of a value print() shows
pub fn py(j: &J) -> String {
    match j {
        J::Str(s) => s.clone(),
        _ => pyr(j),
    }
}
/// python's repr()
pub fn pyr(j: &J) -> String {
    match j {
        J::Null | J::No => "None".into(),
        J::Bool(b) => (if *b { "True" } else { "False" }).into(),
        J::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", *n as i64),
        J::Num(n) => format!("{n}"),
        J::Str(s) => {
            let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
            let e = s.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t");
            let e = if q == '\'' { e.replace('\'', "\\'") } else { e };
            format!("{q}{e}{q}")
        }
        J::Arr(v) => format!("[{}]", v.iter().map(pyr).collect::<Vec<_>>().join(", ")),
        J::Obj(v) => format!("{{{}}}", v.iter().map(|(k, x)| format!("{}: {}", pyr(&J::Str(k.clone())), pyr(x))).collect::<Vec<_>>().join(", ")),
    }
}
/// python's bool()
pub fn truthy(j: &J) -> bool {
    match j {
        J::Null | J::No => false,
        J::Bool(b) => *b,
        J::Num(n) => *n != 0.0,
        J::Str(s) => !s.is_empty(),
        J::Arr(v) => !v.is_empty(),
        J::Obj(v) => !v.is_empty(),
    }
}
/// a file's lines (no last new line), "" when not there
pub fn rd(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}
/// cut -f F… of the lines whose column 2 is one of KINDS (cut … | grep -E '^(a|b)')
pub fn cut_kinds(p: &Path, f: &[usize], kinds: &[&str]) -> Vec<String> {
    rd(p).lines().filter(|l| kinds.iter().any(|k| l.split('\t').nth(1) == Some(k))).map(|l| cut(l, f)).collect()
}
/// rm -rf D; mkdir -p D
pub fn fresh(d: &Path) {
    let _ = std::fs::remove_dir_all(d);
    std::fs::create_dir_all(d).unwrap();
}
/// id -un, hostname -s (unix)
pub fn sh_out(cmd: &str, a: &[&str]) -> String {
    std::process::Command::new(cmd).args(a).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string()).unwrap_or_default()
}
#[cfg(unix)]
pub fn chmod_x(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}
#[cfg(not(unix))]
pub fn chmod_x(_: &Path) {}

/// the fake hc's log as cat shows it (a line a call)
pub fn hc_text(t: &Ctx) -> String {
    t.hc_log().iter().map(|l| format!("{l}\n")).collect()
}
