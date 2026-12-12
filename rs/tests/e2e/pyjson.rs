//! JSON as the old sections read it (python3's json.load and json.dumps(sort_keys=True); PowerShell's regexes over kit's
//! one-line items), for sections that compared that way (tools, versions, plugins, list-json; dir, files through jdoc.rs). A
//! section takes it with #[path = "../pyjson.rs"] mod pyjson;
#![allow(dead_code)]
use std::path::Path;

/// a JSON value, its objects' keys in kit's order
#[derive(Clone, PartialEq, Debug)]
pub enum J {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    /// TEXT's JSON (None: not JSON), the first line starting with { tried too (a warning on stderr before it)
    pub fn parse(text: &str) -> Option<J> {
        let one = |s: &str| {
            let mut p = Pj { b: s.as_bytes(), i: 0 };
            let v = p.val()?;
            p.ws();
            (p.i == p.b.len()).then_some(v)
        };
        one(text).or_else(|| text.find("\n{").and_then(|i| one(&text[i + 1..])))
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
    pub fn file(p: impl AsRef<Path>) -> Option<J> {
        J::parse(std::fs::read_to_string(p).ok()?.trim_start_matches('\u{feff}'))
    }
    pub fn arr(&self) -> &[J] {
        match self {
            J::Arr(v) => v,
            _ => &[],
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s),
            _ => None,
        }
    }
    /// python3's json.dumps(v, sort_keys=True)
    pub fn py(&self) -> String {
        self.dump(true)
    }
    /// as kit prints it on one line (its key order, ", " and ": ")
    pub fn kit(&self) -> String {
        self.dump(false)
    }
    fn dump(&self, py: bool) -> String {
        match self {
            J::Null => "null".into(),
            J::Bool(b) => b.to_string(),
            J::Num(n) => n.clone(),
            J::Str(s) => qs(s, py),
            J::Arr(v) => format!("[{}]", v.iter().map(|x| x.dump(py)).collect::<Vec<_>>().join(", ")),
            J::Obj(v) => {
                let mut v: Vec<&(String, J)> = v.iter().collect();
                if py {
                    v.sort_by(|a, b| a.0.cmp(&b.0));
                }
                format!("{{{}}}", v.iter().map(|(k, x)| format!("{}: {}", qs(k, py), x.dump(py))).collect::<Vec<_>>().join(", "))
            }
        }
    }
    /// kit list --json's item of that kind and name
    pub fn item(&self, kind: &str, name: &str) -> Option<&J> {
        self.get("items")?.arr().iter().find(|i| i.get("kind").and_then(J::str) == Some(kind) && i.get("name").and_then(J::str) == Some(name))
    }
    /// the old vj: that item's field A.B as python printed it ("null"; true/false; a string as it is); no such item: ""
    pub fn vj(&self, kind: &str, name: &str, path: &str) -> String {
        let Some(mut v) = self.item(kind, name) else { return String::new() };
        for k in path.split('.') {
            match v.get(k) {
                Some(x) => v = x,
                None => return "null".into(),
            }
        }
        match v {
            J::Null => "null".into(),
            J::Str(s) => s.clone(),
            x => x.py(),
        }
    }
    /// python's json.dumps of it (ensure_ascii; indent None: ", " and ": " between, else that many blanks a level)
    pub fn py_ind(&self, indent: Option<usize>) -> String {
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

/// a string as python3's json.dumps writes it (ascii only) or as kit does (UTF-8 kept)
fn qs(s: &str, py: bool) -> String {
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
            c if (c as u32) < 0x20 || (py && (c as u32) > 0x7e) => {
                let mut b = [0u16; 2];
                for u in c.encode_utf16(&mut b) {
                    o.push_str(&format!("\\u{:04x}", u));
                }
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

struct Pj<'a> {
    b: &'a [u8],
    i: usize,
}
impl Pj<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && b" \t\r\n".contains(&self.b[self.i]) {
            self.i += 1;
        }
    }
    fn lit(&mut self, w: &str, v: J) -> Option<J> {
        self.b[self.i..].starts_with(w.as_bytes()).then(|| {
            self.i += w.len();
            v
        })
    }
    fn val(&mut self) -> Option<J> {
        self.ws();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Some(J::Obj(v));
                }
                loop {
                    self.ws();
                    let k = self.s()?;
                    self.ws();
                    (self.b.get(self.i) == Some(&b':')).then_some(())?;
                    self.i += 1;
                    v.push((k, self.val()?));
                    self.ws();
                    match self.b.get(self.i)? {
                        b',' => self.i += 1,
                        b'}' => {
                            self.i += 1;
                            return Some(J::Obj(v));
                        }
                        _ => return None,
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Some(J::Arr(v));
                }
                loop {
                    v.push(self.val()?);
                    self.ws();
                    match self.b.get(self.i)? {
                        b',' => self.i += 1,
                        b']' => {
                            self.i += 1;
                            return Some(J::Arr(v));
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => self.s().map(J::Str),
            b't' => self.lit("true", J::Bool(true)),
            b'f' => self.lit("false", J::Bool(false)),
            b'n' => self.lit("null", J::Null),
            _ => {
                let st = self.i;
                while self.i < self.b.len() && b"+-.0123456789eE".contains(&self.b[self.i]) {
                    self.i += 1;
                }
                (self.i > st).then(|| J::Num(String::from_utf8_lossy(&self.b[st..self.i]).into_owned()))
            }
        }
    }
    fn s(&mut self) -> Option<String> {
        (self.b.get(self.i) == Some(&b'"')).then_some(())?;
        self.i += 1;
        let mut o: Vec<u16> = Vec::new();
        let mut raw: Vec<u8> = Vec::new();
        let flush = |raw: &mut Vec<u8>, o: &mut Vec<u16>| {
            o.extend(String::from_utf8_lossy(raw).encode_utf16());
            raw.clear();
        };
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => break,
                b'\\' => {
                    flush(&mut raw, &mut o);
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'u' => {
                            let h = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
                            o.push(u16::from_str_radix(h, 16).ok()?);
                            self.i += 4;
                        }
                        b'n' => o.push(10),
                        b't' => o.push(9),
                        b'r' => o.push(13),
                        b'b' => o.push(8),
                        b'f' => o.push(12),
                        x => o.push(x as u16),
                    }
                }
                c => raw.push(c),
            }
        }
        flush(&mut raw, &mut o);
        Some(String::from_utf16_lossy(&o))
    }
}
