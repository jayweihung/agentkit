//! unix/json.awk in Rust (#291): read a JSON file as json.awk reads it (its records split at each ", strings byte for byte,
//! a BOM and CRLF kept), and print, get, list keys, dump leaves, or apply its ops (set, del, addstr, rmstr, addjson, rmjson),
//! with the same bytes and the same errors (json.awk: <why>, exit 2). kit sync, add, rm, new write the tools' JSON with these.
use crate::card::B;

#[derive(Clone)]
enum T {
    O,
    A,
    V(B),
}
struct Node {
    t: T,
    /// (raw key with its quotes, child; None: deleted)
    c: Vec<(B, Option<usize>)>,
}

pub struct Doc {
    n: Vec<Node>,
    root: usize,
    bom: bool,
    crlf: bool,
    had_nl: bool,
}

type R<T> = Result<T, String>;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// json.awk's tokens of a file: awk records at each " (the last one dropped when empty), strings joined again across an
/// escaped quote; outside them { } [ ] : , and the words between blanks
fn lex(d: &[u8]) -> R<(Vec<B>, bool, bool, bool)> {
    let (mut t, mut bom, mut crlf, mut had_nl) = (Vec::new(), false, false, false);
    if d.is_empty() {
        return Ok((t, bom, crlf, had_nl));
    }
    let mut recs: Vec<&[u8]> = d.split(|&c| c == b'"').collect();
    if recs.last().is_some_and(|r| r.is_empty()) {
        recs.pop();
    }
    let (mut instr, mut buf, mut cont, mut lastout) = (false, B::new(), false, false);
    for (i, r) in recs.into_iter().enumerate() {
        let mut r = r;
        if i == 0 && r.starts_with(b"\xef\xbb\xbf") {
            bom = true;
            r = &r[3..];
        }
        if !instr {
            let mut lit = B::new();
            for &c in r {
                if b"{}[]:,".contains(&c) {
                    if !lit.is_empty() {
                        t.push(std::mem::take(&mut lit));
                    }
                    t.push(vec![c]);
                } else if b" \t\r\n".contains(&c) {
                    if !lit.is_empty() {
                        t.push(std::mem::take(&mut lit));
                    }
                    if c == b'\r' {
                        crlf = true;
                    }
                } else {
                    lit.push(c);
                }
            }
            if !lit.is_empty() {
                t.push(lit);
            }
            had_nl = r.last() == Some(&b'\n');
            instr = true;
            buf.clear();
            lastout = true;
        } else {
            lastout = false;
            if buf.is_empty() && !cont {
                buf = r.to_vec();
            } else {
                buf.extend_from_slice(r);
            }
            let n = buf.iter().rev().take_while(|&&c| c == b'\\').count();
            if n % 2 == 1 {
                buf.push(b'"');
                cont = true;
            } else {
                t.push(cat(&[b"\"", &buf, b"\""]));
                instr = false;
                buf.clear();
                cont = false;
            }
        }
    }
    if instr && !lastout {
        return Err("unterminated string".into());
    }
    Ok((t, bom, crlf, had_nl))
}
/// lex_small : an ops line's JSON value
fn lex_small(v: &[u8]) -> Vec<B> {
    let mut t = Vec::new();
    let mut lit = B::new();
    let mut i = 0;
    while i < v.len() {
        let c = v[i];
        if c == b'"' {
            if !lit.is_empty() {
                t.push(std::mem::take(&mut lit));
            }
            let mut st = vec![b'"'];
            i += 1;
            while i < v.len() {
                let c = v[i];
                st.push(c);
                if c == b'\\' {
                    i += 1;
                    if i < v.len() {
                        st.push(v[i]);
                    }
                } else if c == b'"' {
                    break;
                }
                i += 1;
            }
            t.push(st);
        } else if b"{}[]:,".contains(&c) {
            if !lit.is_empty() {
                t.push(std::mem::take(&mut lit));
            }
            t.push(vec![c]);
        } else if b" \t\r\n".contains(&c) {
            if !lit.is_empty() {
                t.push(std::mem::take(&mut lit));
            }
        } else {
            lit.push(c);
        }
        i += 1;
    }
    if !lit.is_empty() {
        t.push(lit);
    }
    t
}

impl Doc {
    fn new_node(&mut self, t: T) -> usize {
        self.n.push(Node { t, c: Vec::new() });
        self.n.len() - 1
    }
    fn value(&mut self, t: &[B], p: &mut usize) -> R<usize> {
        let Some(x) = t.get(*p) else { return Err("unexpected end".into()) };
        match x.as_slice() {
            b"{" => {
                let n = self.new_node(T::O);
                *p += 1;
                if t.get(*p).map(|x| x.as_slice()) == Some(b"}") {
                    *p += 1;
                    return Ok(n);
                }
                loop {
                    let k = t.get(*p).cloned().unwrap_or_default();
                    if k.first() != Some(&b'"') {
                        return Err("expected key".into());
                    }
                    *p += 1;
                    if t.get(*p).map(|x| x.as_slice()) != Some(b":") {
                        return Err("expected :".into());
                    }
                    *p += 1;
                    let v = self.value(t, p)?;
                    self.n[n].c.push((k, Some(v)));
                    match t.get(*p).map(|x| x.as_slice()) {
                        Some(b",") => *p += 1,
                        Some(b"}") => {
                            *p += 1;
                            return Ok(n);
                        }
                        _ => return Err("expected , or }".into()),
                    }
                }
            }
            b"[" => {
                let n = self.new_node(T::A);
                *p += 1;
                if t.get(*p).map(|x| x.as_slice()) == Some(b"]") {
                    *p += 1;
                    return Ok(n);
                }
                loop {
                    let v = self.value(t, p)?;
                    self.n[n].c.push((B::new(), Some(v)));
                    match t.get(*p).map(|x| x.as_slice()) {
                        Some(b",") => *p += 1,
                        Some(b"]") => {
                            *p += 1;
                            return Ok(n);
                        }
                        _ => return Err("expected , or ]".into()),
                    }
                }
            }
            b"}" | b"]" | b":" | b"," => Err(format!("unexpected {}", s(x))),
            _ => {
                let lit = matches!(x.as_slice(), b"true" | b"false" | b"null") || {
                    let y = x.strip_prefix(b"-").unwrap_or(x);
                    !y.is_empty() && y[0].is_ascii_digit() && y.iter().all(|c| c.is_ascii_digit() || b".eE+-".contains(c))
                };
                if x[0] != b'"' && !lit {
                    return Err(format!("bad literal {}", s(x)));
                }
                *p += 1;
                Ok(self.new_node(T::V(x.clone())))
            }
        }
    }

    /// json.awk's reading of a file (exit 2 and its words: Err)
    pub fn parse(d: &[u8]) -> R<Doc> {
        let (mut t, bom, crlf, had_nl) = lex(d)?;
        if t.is_empty() {
            t = vec![b"{".to_vec(), b"}".to_vec()];
        }
        let mut doc = Doc { n: Vec::new(), root: 0, bom, crlf, had_nl };
        let mut p = 0;
        doc.root = doc.value(&t, &mut p)?;
        if p < t.len() {
            return Err("extra data after JSON".into());
        }
        Ok(doc)
    }

    /// ser : its text, JSON.stringify(v, null, 2)'s layout
    fn ser(&self, n: usize, ind: &[u8]) -> B {
        let nd = &self.n[n];
        let (o, cl) = match &nd.t {
            T::V(v) => return v.clone(),
            T::O => (b'{', b'}'),
            T::A => (b'[', b']'),
        };
        let ind2 = cat(&[ind, b"  "]);
        let mut out = vec![o, b'\n'];
        let mut any = false;
        for (k, c) in &nd.c {
            let Some(c) = c else { continue };
            if any {
                out.extend_from_slice(b",\n");
            }
            any = true;
            out.extend_from_slice(&ind2);
            if matches!(nd.t, T::O) {
                out.extend_from_slice(k);
                out.extend_from_slice(b": ");
            }
            out.extend_from_slice(&self.ser(*c, &ind2));
        }
        if !any {
            return vec![o, cl];
        }
        out.push(b'\n');
        out.extend_from_slice(ind);
        out.push(cl);
        out
    }
    fn child(&self, n: usize, key: &[u8]) -> Option<usize> {
        if !matches!(self.n[n].t, T::O) {
            return None;
        }
        let q = cat(&[b"\"", key, b"\""]);
        self.n[n].c.iter().position(|(k, c)| c.is_some() && *k == q)
    }
    fn find_path(&self, path: &[u8], sep: &[u8]) -> Option<usize> {
        let mut n = self.root;
        for part in split(path, sep) {
            let j = self.child(n, &part)?;
            n = self.n[n].c[j].1?;
        }
        Some(n)
    }
    /// make_parent : the object PATH goes in (objects made on the way), and its last key
    fn make_parent(&mut self, path: &[u8], sep: &[u8]) -> R<(usize, B)> {
        let parts = split(path, sep);
        let mut n = self.root;
        for part in &parts[..parts.len().saturating_sub(1)] {
            if !matches!(self.n[n].t, T::O) {
                return Err(format!("not an object at {}", s(part)));
            }
            n = match self.child(n, part) {
                Some(j) => self.n[n].c[j].1.unwrap_or(0),
                None => {
                    let m = self.new_node(T::O);
                    self.n[n].c.push((cat(&[b"\"", part, b"\""]), Some(m)));
                    m
                }
            };
        }
        let last = parts.last().cloned().unwrap_or_default();
        if !matches!(self.n[n].t, T::O) {
            return Err(format!("not an object at {}", s(&last)));
        }
        Ok((n, last))
    }
    fn set_path(&mut self, path: &[u8], v: usize, sep: &[u8]) -> R<()> {
        let (p, k) = self.make_parent(path, sep)?;
        match self.child(p, &k) {
            Some(j) => self.n[p].c[j].1 = Some(v),
            None => self.n[p].c.push((cat(&[b"\"", &k, b"\""]), Some(v))),
        }
        Ok(())
    }
    fn parse_text(&mut self, v: &[u8]) -> R<usize> {
        let t = lex_small(v);
        let mut p = 0;
        let n = self.value(&t, &mut p)?;
        if p < t.len() {
            return Err("extra data in value".into());
        }
        Ok(n)
    }
    fn ensure_array(&mut self, path: &[u8], rm: bool, sep: &[u8]) -> R<Option<usize>> {
        let a = match self.find_path(path, sep) {
            Some(a) => a,
            None if rm => return Ok(None),
            None => {
                let a = self.new_node(T::A);
                self.set_path(path, a, sep)?;
                a
            }
        };
        if !matches!(self.n[a].t, T::A) {
            return Err(format!("{} is not an array", s(path)));
        }
        Ok(Some(a))
    }

    /// apply_ops : the ops file's lines (op TAB path TAB value), in order
    pub fn apply_ops(&mut self, ops: &[u8], sep: &[u8]) -> R<()> {
        for line in crate::sh::lines(ops) {
            if line.is_empty() {
                continue;
            }
            let f: Vec<&[u8]> = line.split(|&c| c == b'\t').collect();
            let g = |i: usize| f.get(i).copied().unwrap_or(b"");
            match f[0] {
                b"set" => {
                    let v = self.parse_text(g(2))?;
                    self.set_path(g(1), v, sep)?;
                }
                b"del" => {
                    let parts = split(g(1), sep);
                    let last = parts.last().cloned().unwrap_or_default();
                    let n = if parts.len() > 1 { self.find_path(&g(1)[..g(1).len() - last.len() - 1], sep) } else { Some(self.root) };
                    if let Some(n) = n {
                        if let Some(j) = self.child(n, &last) {
                            self.n[n].c[j].1 = None;
                        }
                    }
                }
                b"addstr" | b"rmstr" => {
                    let rm = f[0] == b"rmstr";
                    let mut st = vec![b'"'];
                    for &c in g(2) {
                        if c == b'\\' || c == b'"' {
                            st.push(b'\\');
                        }
                        st.push(c);
                    }
                    st.push(b'"');
                    let Some(a) = self.ensure_array(g(1), rm, sep)? else { continue };
                    let found = self.n[a].c.iter().position(|(_, c)| c.is_some_and(|c| matches!(&self.n[c].t, T::V(v) if *v == st)));
                    match (rm, found) {
                        (false, None) => {
                            let n = self.new_node(T::V(st));
                            self.n[a].c.push((B::new(), Some(n)));
                        }
                        (true, Some(i)) => self.n[a].c[i].1 = None,
                        _ => {}
                    }
                }
                b"addjson" | b"rmjson" => {
                    let rm = f[0] == b"rmjson";
                    let n = self.parse_text(g(2))?;
                    let sv = self.ser(n, b"");
                    let Some(a) = self.ensure_array(g(1), rm, sep)? else { continue };
                    let mut found = false;
                    for i in 0..self.n[a].c.len() {
                        if let Some(c) = self.n[a].c[i].1 {
                            if self.ser(c, b"") == sv {
                                found = true;
                                if rm {
                                    self.n[a].c[i].1 = None;
                                }
                            }
                        }
                    }
                    if !rm && !found {
                        self.n[a].c.push((B::new(), Some(n)));
                    }
                }
                x => return Err(format!("unknown op {}", s(x))),
            }
        }
        Ok(())
    }

    /// the file again: a BOM, CRLF and its last new line as it had them
    pub fn to_bytes(&self) -> B {
        let mut out = self.ser(self.root, b"");
        if self.crlf {
            let mut o = B::new();
            for &c in &out {
                if c == b'\n' {
                    o.push(b'\r');
                }
                o.push(c);
            }
            out = o;
        }
        let mut r = B::new();
        if self.bom {
            r.extend_from_slice(b"\xef\xbb\xbf");
        }
        r.extend_from_slice(&out);
        if self.had_nl {
            r.extend_from_slice(if self.crlf { b"\r\n" } else { b"\n" });
        }
        r
    }
    /// -v get=PATH : its text and a new line; None: not there (exit 1)
    pub fn get(&self, path: &[u8], sep: &[u8]) -> Option<B> {
        let n = self.find_path(path, sep)?;
        Some(cat(&[&self.ser(n, b""), b"\n"]))
    }
    /// each value of the array at PATH, as get gives one; None: no array there
    pub(crate) fn items(&self, path: &[u8], sep: &[u8]) -> Option<Vec<B>> {
        let n = &self.n[self.find_path(path, sep)?];
        matches!(n.t, T::A).then(|| n.c.iter().filter_map(|(_, c)| c.map(|c| self.ser(c, b""))).collect())
    }
    /// -v keys=PATH (empty: the top) : its keys without their quotes, a line each; None: not an object there (exit 1)
    pub fn keys(&self, path: &[u8], sep: &[u8]) -> Option<B> {
        let n = if path.is_empty() { self.root } else { self.find_path(path, sep)? };
        if !matches!(self.n[n].t, T::O) {
            return None;
        }
        let mut o = B::new();
        for (k, c) in &self.n[n].c {
            if c.is_some() {
                o.extend_from_slice(&k[1..k.len() - 1]);
                o.push(b'\n');
            }
        }
        Some(o)
    }
    /// -v leaves=1 : every value that is not an object or array (and every empty one): its keys TAB its text
    pub fn leaves(&self) -> B {
        let mut o = B::new();
        self.dump(self.root, b"", &mut o);
        o
    }
    fn dump(&self, n: usize, path: &[u8], o: &mut B) {
        let nd = &self.n[n];
        match &nd.t {
            T::V(v) => return o.extend_from_slice(&cat(&[path, b"\t", v, b"\n"])),
            _ if nd.c.is_empty() => return o.extend_from_slice(&cat(&[path, b"\t", if matches!(nd.t, T::O) { b"{}" } else { b"[]" }, b"\n"])),
            _ => {}
        }
        for (i, (k, c)) in nd.c.iter().enumerate() {
            let Some(c) = c else { continue };
            let key = if matches!(nd.t, T::O) { k[1..k.len() - 1].to_vec() } else { (i + 1).to_string().into_bytes() };
            let p = if n == self.root { key } else { cat(&[path, b"\t", &key]) };
            self.dump(*c, &p, o);
        }
    }
}

/// awk's split(path, parts, sep): sep one character (or "."); a longer one is a regular expression to awk: taken as text
fn split(p: &[u8], sep: &[u8]) -> Vec<B> {
    if p.is_empty() {
        return Vec::new();
    }
    let sep: &[u8] = if sep.is_empty() { b"." } else { sep };
    let mut v = Vec::new();
    let mut i = 0;
    let mut st = 0;
    while i + sep.len() <= p.len() {
        if &p[i..i + sep.len()] == sep {
            v.push(p[st..i].to_vec());
            i += sep.len();
            st = i;
        } else {
            i += 1;
        }
    }
    v.push(p[st..].to_vec());
    v
}

/// kit-rs json-awk [get=PATH | keys=PATH | keys_top | leaves | ops=FILE] [sep=X] FILE : as awk -f json.awk -v ... FILE
pub fn main(a: &[B]) -> i32 {
    use std::io::Write;
    let (mut get, mut keys, mut keys_top, mut leaves, mut ops, mut sep, mut file) = (None, None, false, false, None, B::new(), None);
    for x in a {
        if let Some(v) = x.strip_prefix(b"get=") {
            get = Some(v.to_vec());
        } else if let Some(v) = x.strip_prefix(b"keys=") {
            keys = Some(v.to_vec());
        } else if x == b"keys_top" {
            keys_top = true;
        } else if x == b"leaves" {
            leaves = true;
        } else if let Some(v) = x.strip_prefix(b"ops=") {
            ops = Some(v.to_vec());
        } else if let Some(v) = x.strip_prefix(b"sep=") {
            sep = v.to_vec();
        } else {
            file = Some(x.clone());
        }
    }
    let path = |b: &[u8]| std::path::PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) });
    let d = file.and_then(|f| crate::nf::read(path(&f)).ok()).unwrap_or_default();
    let fail = |m: String| {
        let _ = writeln!(std::io::stderr(), "json.awk: {m}");
        2
    };
    let mut doc = match Doc::parse(&d) {
        Ok(x) => x,
        Err(m) => return fail(m),
    };
    let out = |b: &[u8]| {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(b).and_then(|_| o.flush());
    };
    if leaves {
        out(&doc.leaves());
        return 0;
    }
    if keys.as_ref().is_some_and(|k| !k.is_empty()) || keys_top {
        return match doc.keys(&keys.unwrap_or_default(), &sep) {
            Some(o) => {
                out(&o);
                0
            }
            None => 1,
        };
    }
    if let Some(g) = get.filter(|g| !g.is_empty()) {
        return match doc.get(&g, &sep) {
            Some(o) => {
                out(&o);
                0
            }
            None => 1,
        };
    }
    if let Some(o) = ops.filter(|o| !o.is_empty()) {
        let od = crate::nf::read(path(&o)).unwrap_or_default();
        if let Err(m) = doc.apply_ops(&od, &sep) {
            return fail(m);
        }
    }
    out(&doc.to_bytes());
    0
}

#[cfg(test)]
mod t {
    use super::Doc;
    #[test]
    fn round_trip_and_ops() {
        let d = Doc::parse(b"{\"a\":1,\"b\":[1, {\"c\":\"x\\\"y\"}],\"e\":{}}\n").unwrap();
        assert_eq!(d.to_bytes(), b"{\n  \"a\": 1,\n  \"b\": [\n    1,\n    {\n      \"c\": \"x\\\"y\"\n    }\n  ],\n  \"e\": {}\n}\n");
        let mut d = Doc::parse(b"{\"a\": 1}").unwrap();
        d.apply_ops(b"set\tx.y\t[1,2]\ndel\ta\naddstr\tl\tq\"\naddstr\tl\tq\"\nrmjson\tx.y\t1\n", b"").unwrap();
        assert_eq!(d.to_bytes(), b"{\n  \"x\": {\n    \"y\": [\n      2\n    ]\n  },\n  \"l\": [\n    \"q\\\"\"\n  ]\n}");
        assert!(Doc::parse(b"{\"a\" 1}").is_err());
        assert_eq!(Doc::parse(b"").unwrap().to_bytes(), b"{}");
    }
}
