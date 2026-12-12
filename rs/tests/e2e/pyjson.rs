//! JSON as the old sections read it (python3's json.load and json.dumps(sort_keys=True); PowerShell's regexes over kit's
//! one-line items), for sections that compared that way (tools, versions, plugins, list-json). A section takes it with
//! #[path = "../pyjson.rs"] mod pyjson;
#![allow(dead_code)]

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
    pub fn get(&self, k: &str) -> Option<&J> {
        match self {
            J::Obj(v) => v.iter().find(|(x, _)| x == k).map(|(_, j)| j),
            _ => None,
        }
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
