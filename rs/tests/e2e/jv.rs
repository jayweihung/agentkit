// What the office, note, context and mcp sections share (each: `#[allow(dead_code)] mod jv { include!("../jv.rs"); }`): a JSON value to assert
// on as the old sections' python did (mj: d == {...}, an object's keys in any order), kit's stdout alone, kit run in a folder.
// shortcut: in this file, not ctx.rs, until P0's Ctx has them; move them there when it does.
use crate::ctx::{Ctx, Out};
use std::path::Path;

#[derive(Debug, Clone)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
    /// not JSON, or not there: equal to nothing
    Bad,
}
static BAD: J = J::Bad;

impl PartialEq for J {
    fn eq(&self, o: &J) -> bool {
        match (self, o) {
            (J::Null, J::Null) => true,
            (J::Bool(a), J::Bool(b)) => a == b,
            (J::Num(a), J::Num(b)) => a == b,
            (J::Str(a), J::Str(b)) => a == b,
            (J::Arr(a), J::Arr(b)) => a == b,
            // (python's dict ==: the same keys and values, in any order)
            (J::Obj(a), J::Obj(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.iter().any(|(k2, v2)| k == k2 && v == v2)),
            _ => false,
        }
    }
}
impl std::ops::Index<&str> for J {
    type Output = J;
    fn index(&self, k: &str) -> &J {
        match self {
            J::Obj(m) => m.iter().find(|(x, _)| x == k).map(|(_, v)| v).unwrap_or(&BAD),
            _ => &BAD,
        }
    }
}
impl std::ops::Index<usize> for J {
    type Output = J;
    fn index(&self, i: usize) -> &J {
        match self {
            J::Arr(a) => a.get(i).unwrap_or(&BAD),
            _ => &BAD,
        }
    }
}
impl std::fmt::Display for J {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl J {
    /// a string's text ("" for anything else)
    pub fn s(&self) -> &str {
        if let J::Str(s) = self { s } else { "" }
    }
    /// a number as i64 (i64::MIN for anything else)
    pub fn n(&self) -> i64 {
        if let J::Num(n) = self { *n as i64 } else { i64::MIN }
    }
    pub fn arr(&self) -> &[J] {
        if let J::Arr(a) = self { a } else { &[] }
    }
    /// an object's keys in their order
    pub fn keys(&self) -> Vec<&str> {
        if let J::Obj(m) = self { m.iter().map(|(k, _)| k.as_str()).collect() } else { Vec::new() }
    }
    pub fn has(&self, k: &str) -> bool {
        matches!(self, J::Obj(m) if m.iter().any(|(x, _)| x == k))
    }
    pub fn ok(&self) -> bool {
        !matches!(self, J::Bad)
    }
    pub fn is_null(&self) -> bool {
        matches!(self, J::Null)
    }
    pub fn len(&self) -> usize {
        match self {
            J::Arr(a) => a.len(),
            J::Obj(m) => m.len(),
            _ => 0,
        }
    }
}

/// JSON text as a value (blanks around it allowed); J::Bad when it is not one value
pub fn jp(s: &str) -> J {
    let b = s.as_bytes();
    let mut i = 0;
    match val(b, &mut i) {
        Some(v) => {
            ws(b, &mut i);
            if i == b.len() { v } else { J::Bad }
        }
        None => J::Bad,
    }
}
/// a file's JSON (J::Bad: none, or not JSON)
pub fn jf(p: &Path) -> J {
    std::fs::read_to_string(p).map(|s| jp(&s)).unwrap_or(J::Bad)
}
fn ws(b: &[u8], i: &mut usize) {
    while *i < b.len() && b" \t\r\n".contains(&b[*i]) {
        *i += 1;
    }
}
fn val(b: &[u8], i: &mut usize) -> Option<J> {
    ws(b, i);
    let c = *b.get(*i)?;
    let lit = |i: &mut usize, w: &[u8], v: J| -> Option<J> {
        if b[*i..].starts_with(w) {
            *i += w.len();
            Some(v)
        } else {
            None
        }
    };
    match c {
        b'n' => lit(i, b"null", J::Null),
        b't' => lit(i, b"true", J::Bool(true)),
        b'f' => lit(i, b"false", J::Bool(false)),
        b'"' => Some(J::Str(st(b, i)?)),
        b'[' => {
            *i += 1;
            let mut a = Vec::new();
            ws(b, i);
            if b.get(*i) == Some(&b']') {
                *i += 1;
                return Some(J::Arr(a));
            }
            loop {
                a.push(val(b, i)?);
                ws(b, i);
                match b.get(*i)? {
                    b',' => *i += 1,
                    b']' => {
                        *i += 1;
                        return Some(J::Arr(a));
                    }
                    _ => return None,
                }
            }
        }
        b'{' => {
            *i += 1;
            let mut m = Vec::new();
            ws(b, i);
            if b.get(*i) == Some(&b'}') {
                *i += 1;
                return Some(J::Obj(m));
            }
            loop {
                ws(b, i);
                if b.get(*i) != Some(&b'"') {
                    return None;
                }
                let k = st(b, i)?;
                ws(b, i);
                if b.get(*i) != Some(&b':') {
                    return None;
                }
                *i += 1;
                m.push((k, val(b, i)?));
                ws(b, i);
                match b.get(*i)? {
                    b',' => *i += 1,
                    b'}' => {
                        *i += 1;
                        return Some(J::Obj(m));
                    }
                    _ => return None,
                }
            }
        }
        _ => {
            let st0 = *i;
            while *i < b.len() && (b[*i].is_ascii_digit() || b"+-.eE".contains(&b[*i])) {
                *i += 1;
            }
            std::str::from_utf8(&b[st0..*i]).ok()?.parse::<f64>().ok().map(J::Num)
        }
    }
}
fn st(b: &[u8], i: &mut usize) -> Option<String> {
    *i += 1;
    let mut o: Vec<u8> = Vec::new();
    let hex = |i: usize| -> Option<u32> { u32::from_str_radix(std::str::from_utf8(b.get(i..i + 4)?).ok()?, 16).ok() };
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        match c {
            b'"' => return String::from_utf8(o).ok(),
            b'\\' => {
                let e = *b.get(*i)?;
                *i += 1;
                let ch = match e {
                    b'n' => '\n',
                    b't' => '\t',
                    b'r' => '\r',
                    b'b' => '\u{8}',
                    b'f' => '\u{c}',
                    b'u' => {
                        let mut u = hex(*i)?;
                        *i += 4;
                        if (0xD800..0xDC00).contains(&u) && b.get(*i..*i + 2) == Some(b"\\u") {
                            let l = hex(*i + 2)?;
                            *i += 6;
                            u = 0x10000 + ((u - 0xD800) << 10) + (l - 0xDC00);
                        }
                        char::from_u32(u)?
                    }
                    x => x as char,
                };
                let mut t = [0u8; 4];
                o.extend_from_slice(ch.encode_utf8(&mut t).as_bytes());
            }
            x => o.push(x),
        }
    }
}

/// kit run in folder D (the old sections' ( cd D && kit ... ), 2>&1)
pub fn kin(t: &mut Ctx, d: &Path, a: &[&str]) -> Out {
    t.cd(d);
    t.kit(a)
}
/// ... its stdout alone (2>/dev/null: what a program reads)
pub fn kin_out(t: &mut Ctx, d: &Path, a: &[&str]) -> Out {
    t.cd(d);
    t.kit_out(a)
}
/// kit run in folder D, PATH only folders P, the section's bin and fakes (Ctx::kit_path; the old PATH="$FHC:$PATH": P with the
/// runner's PATH after it), 2>&1
pub fn kin_path(t: &mut Ctx, d: &Path, p: &[&Path], a: &[&str]) -> Out {
    t.cd(d);
    t.kit_path(p, a)
}
/// ... its stdout alone
pub fn kin_path_out(t: &mut Ctx, d: &Path, p: &[&Path], a: &[&str]) -> Out {
    t.cd(d);
    let (bin, fk) = (t.bin(), t.fakes());
    let only = std::env::join_paths(p.iter().map(|x| x.to_path_buf()).chain([bin.clone(), fk.clone()])).unwrap_or_default();
    t.env("PATH", only);
    let o = t.kit_out(a);
    // (back to what Ctx::new gave: bin, fakes, then the runner's PATH)
    let rp = std::env::var_os("PATH").unwrap_or_default();
    let all = [bin, fk].into_iter().chain(std::env::split_paths(&rp));
    t.env("PATH", std::env::join_paths(all).unwrap_or_default());
    o
}
/// the runner's PATH, folder P first (PATH="$P:$PATH", for kin_path)
pub fn path_with(p: &Path) -> Vec<std::path::PathBuf> {
    std::iter::once(p.to_path_buf()).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())).collect()
}
/// a file's lines (none: no file)
pub fn flines(p: &Path) -> Vec<String> {
    std::fs::read_to_string(p).unwrap_or_default().lines().map(String::from).collect()
}
/// cut -f F1,F2… of a tab line (1-based), joined by tabs
pub fn cut(l: &str, f: &[usize]) -> String {
    let v: Vec<&str> = l.split('\t').collect();
    f.iter().filter_map(|&k| v.get(k - 1).copied()).collect::<Vec<_>>().join("\t")
}
/// another program P run in folder D with the section's environment (kit's own: an agent above kit, `sh -c`)
pub fn run_in(t: &mut Ctx, d: &Path, p: &str, a: &[&str]) -> Out {
    t.cd(d);
    t.run(p, a)
}
