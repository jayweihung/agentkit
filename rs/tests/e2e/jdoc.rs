//! g7's helpers for dir, list-json and files (not a section: each includes it, #[path = "../jdoc.rs"] mod jdoc;): JSON read
//! as python3's json.load and kit.ps1's JGet read it, cmp -s, ln -s
#![allow(dead_code)]
use std::path::Path;

/// a JSON value (shortcut: a number kept as its text, no arithmetic: enough for kit's JSON these sections compare)
#[derive(Debug, PartialEq, Clone)]
pub enum J {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}
impl J {
    pub fn parse(s: &str) -> Option<J> {
        let b = s.as_bytes();
        let mut i = 0;
        let v = J::val(b, &mut i)?;
        J::ws(b, &mut i);
        (i == b.len()).then_some(v)
    }
    pub fn file(p: impl AsRef<Path>) -> Option<J> {
        J::parse(std::fs::read_to_string(p).ok()?.trim_start_matches('\u{feff}'))
    }
    fn ws(b: &[u8], i: &mut usize) {
        while *i < b.len() && matches!(b[*i], b' ' | b'\t' | b'\n' | b'\r') {
            *i += 1;
        }
    }
    fn val(b: &[u8], i: &mut usize) -> Option<J> {
        J::ws(b, i);
        match *b.get(*i)? {
            b'{' => {
                *i += 1;
                let mut o = Vec::new();
                J::ws(b, i);
                if b.get(*i) == Some(&b'}') {
                    *i += 1;
                    return Some(J::Obj(o));
                }
                loop {
                    J::ws(b, i);
                    let J::Str(k) = J::val(b, i)? else { return None };
                    J::ws(b, i);
                    (b.get(*i) == Some(&b':')).then_some(())?;
                    *i += 1;
                    o.push((k, J::val(b, i)?));
                    J::ws(b, i);
                    match b.get(*i)? {
                        b',' => *i += 1,
                        b'}' => {
                            *i += 1;
                            return Some(J::Obj(o));
                        }
                        _ => return None,
                    }
                }
            }
            b'[' => {
                *i += 1;
                let mut a = Vec::new();
                J::ws(b, i);
                if b.get(*i) == Some(&b']') {
                    *i += 1;
                    return Some(J::Arr(a));
                }
                loop {
                    a.push(J::val(b, i)?);
                    J::ws(b, i);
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
            b'"' => {
                *i += 1;
                let mut s: Vec<u8> = Vec::new();
                loop {
                    let c = *b.get(*i)?;
                    *i += 1;
                    match c {
                        b'"' => return String::from_utf8(s).ok().map(J::Str),
                        b'\\' => {
                            let e = *b.get(*i)?;
                            *i += 1;
                            let ch = match e {
                                b'"' => '"',
                                b'\\' => '\\',
                                b'/' => '/',
                                b'b' => '\u{8}',
                                b'f' => '\u{c}',
                                b'n' => '\n',
                                b'r' => '\r',
                                b't' => '\t',
                                b'u' => {
                                    let h = |i: &mut usize| -> Option<u32> {
                                        let x = u32::from_str_radix(std::str::from_utf8(b.get(*i..*i + 4)?).ok()?, 16).ok()?;
                                        *i += 4;
                                        Some(x)
                                    };
                                    let mut u = h(i)?;
                                    if (0xD800..0xDC00).contains(&u) && b.get(*i..*i + 2) == Some(b"\\u") {
                                        *i += 2;
                                        u = 0x10000 + ((u - 0xD800) << 10) + (h(i)? - 0xDC00);
                                    }
                                    char::from_u32(u)?
                                }
                                _ => return None,
                            };
                            s.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                        c if c < 0x20 => return None,
                        c => s.push(c),
                    }
                }
            }
            b't' if b[*i..].starts_with(b"true") => {
                *i += 4;
                Some(J::Bool(true))
            }
            b'f' if b[*i..].starts_with(b"false") => {
                *i += 5;
                Some(J::Bool(false))
            }
            b'n' if b[*i..].starts_with(b"null") => {
                *i += 4;
                Some(J::Null)
            }
            b'-' | b'0'..=b'9' => {
                let st = *i;
                while *i < b.len() && matches!(b[*i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    *i += 1;
                }
                Some(J::Num(String::from_utf8_lossy(&b[st..*i]).into_owned()))
            }
            _ => None,
        }
    }
    /// KEY of an object, or the N-th (from 0) of an array
    pub fn get(&self, k: &str) -> Option<&J> {
        match self {
            J::Obj(o) => o.iter().rev().find(|(x, _)| x == k).map(|(_, v)| v),
            J::Arr(a) => a.get(k.parse::<usize>().ok()?),
            _ => None,
        }
    }
    pub fn at(&self, path: &[&str]) -> Option<&J> {
        path.iter().try_fold(self, |j, k| j.get(k))
    }
    pub fn s(&self) -> Option<&str> {
        if let J::Str(s) = self {
            Some(s)
        } else {
            None
        }
    }
    pub fn arr(&self) -> &[J] {
        if let J::Arr(a) = self {
            a
        } else {
            &[]
        }
    }
    /// python's json.dumps of it (ensure_ascii; indent None: ", " and ": " between, else that many blanks a level)
    pub fn py(&self, indent: Option<usize>) -> String {
        self.py_at(indent, 0)
    }
    fn py_at(&self, ind: Option<usize>, lv: usize) -> String {
        let (open, sep, close) = match ind {
            None => (String::new(), ", ".to_string(), String::new()),
            Some(n) => (format!("\n{}", " ".repeat(n * (lv + 1))), format!(",\n{}", " ".repeat(n * (lv + 1))), format!("\n{}", " ".repeat(n * lv))),
        };
        match self {
            J::Str(s) => {
                let mut o = String::from("\"");
                for c in s.chars() {
                    match c {
                        '"' => o.push_str("\\\""),
                        '\\' => o.push_str("\\\\"),
                        '\n' => o.push_str("\\n"),
                        '\r' => o.push_str("\\r"),
                        '\t' => o.push_str("\\t"),
                        '\u{8}' => o.push_str("\\b"),
                        '\u{c}' => o.push_str("\\f"),
                        c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                            let mut b = [0u16; 2];
                            for u in c.encode_utf16(&mut b) {
                                o.push_str(&format!("\\u{:04x}", u));
                            }
                        }
                        c => o.push(c),
                    }
                }
                o + "\""
            }
            J::Arr(a) if !a.is_empty() => format!("[{open}{}{close}]", a.iter().map(|v| v.py_at(ind, lv + 1)).collect::<Vec<_>>().join(&sep)),
            J::Obj(o) if !o.is_empty() => format!("{{{open}{}{close}}}", o.iter().map(|(k, v)| format!("{}: {}", J::Str(k.clone()).py_at(ind, lv + 1), v.py_at(ind, lv + 1))).collect::<Vec<_>>().join(&sep)),
            J::Arr(_) => "[]".into(),
            J::Obj(_) => "{}".into(),
            x => x.compact(),
        }
    }
    /// the value as JSON without blanks between its parts (PowerShell's Flat of kit.ps1's JGet; a string's own blanks kept)
    pub fn compact(&self) -> String {
        match self {
            J::Null => "null".into(),
            J::Bool(b) => b.to_string(),
            J::Num(n) => n.clone(),
            J::Str(s) => {
                let mut o = String::from("\"");
                for c in s.chars() {
                    match c {
                        '"' => o.push_str("\\\""),
                        '\\' => o.push_str("\\\\"),
                        '\n' => o.push_str("\\n"),
                        '\t' => o.push_str("\\t"),
                        c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                        c => o.push(c),
                    }
                }
                o + "\""
            }
            J::Arr(a) => format!("[{}]", a.iter().map(J::compact).collect::<Vec<_>>().join(",")),
            J::Obj(o) => format!("{{{}}}", o.iter().map(|(k, v)| format!("{}:{}", J::Str(k.clone()).compact(), v.compact())).collect::<Vec<_>>().join(",")),
        }
    }
}

/// jget FILE PATH (json.awk's -v get=PATH, sep ".", or the one given): the value there, compact; None: not there
pub fn jget(f: impl AsRef<Path>, path: &str, sep: char) -> Option<String> {
    Some(J::file(f)?.at(&path.split(sep).collect::<Vec<_>>())?.compact())
}
/// cmp -s A B
pub fn same_bytes(a: impl AsRef<Path>, b: impl AsRef<Path>) -> bool {
    matches!((std::fs::read(a), std::fs::read(b)), (Ok(x), Ok(y)) if x == y)
}
/// ln -s TO LINK (Windows: a file link, false when this account may not make one)
pub fn symlink(to: impl AsRef<Path>, l: impl AsRef<Path>) -> bool {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(to, l).is_ok();
    #[cfg(windows)]
    return std::os::windows::fs::symlink_file(to, l).is_ok();
}

/// kit ARGS: its stdout, and its stderr apart (unix: sh's 2>FILE)
#[cfg(unix)]
pub fn kit_err(t: &crate::ctx::Ctx, args: &[&str]) -> (crate::ctx::Out, String) {
    let e = t.dir().join(".kit-err");
    let mut a = vec!["-c", "f=$1; shift; exec \"$@\" 2>\"$f\""];
    let (es, k) = (e.to_string_lossy().into_owned(), t.kit_rs().to_string_lossy().into_owned());
    a.extend(["sh", &es, &k]);
    a.extend(args);
    let o = t.run("sh", &a);
    let err = t.read(&e);
    let _ = std::fs::remove_file(&e);
    (o, err)
}
#[cfg(not(unix))]
pub fn kit_err(t: &crate::ctx::Ctx, args: &[&str]) -> (crate::ctx::Out, String) {
    (t.kit_out(args), String::new())
}
#[cfg(unix)]
pub fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
pub fn chmod(_: &Path, _: u32) {}

/// write an executable script
pub fn wx(t: &crate::ctx::Ctx, p: &Path, text: &str) {
    t.w(p, text);
    #[cfg(unix)]
    chmod(p, 0o755);
}


/// kit ARGS through unix/kit (2>&1): what kit-rs gives back to bash (exit 3, a code of tests/rs-todo.txt) bash does, as the old
/// section's kit did; shortcut: bash's until kit-rs does these, then t.kit
pub fn kit_sh(t: &crate::ctx::Ctx, args: &[&str]) -> crate::ctx::Out {
    t.run(&t.repo().join("unix/kit").to_string_lossy(), args)
}
/// the same, stdout alone (2>/dev/null)
pub fn kit_sh_out(t: &crate::ctx::Ctx, args: &[&str]) -> crate::ctx::Out {
    let k = t.repo().join("unix/kit").to_string_lossy().into_owned();
    let mut a = vec!["-c", "exec \"$@\" 2>/dev/null", "sh", &k];
    a.extend(args);
    t.run("sh", &a)
}
