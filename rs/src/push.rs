//! kit push --status [--to SOURCE] [--json] (unix/kit's push_status): each push's progress, read only (the panel asks every
//! 2 s). The rest of kit push is bash's: exit 3 (tests/rs-todo.txt [push-args]).
use crate::card::B;
use std::path::PathBuf;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}

/// json.awk -v get=KEY FILE, a key at the top: Some(its raw text) when it is a string, number, true, false or null;
/// Some(None) when it is an object or array; None: not there, or the file is not JSON to json.awk
fn json_get(d: &[u8], key: &[u8]) -> Option<Option<B>> {
    let d = d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(d);
    let mut t: Vec<&[u8]> = Vec::new();
    let mut i = 0;
    let mut lit = i;
    let mut r: Vec<(usize, usize)> = Vec::new();
    while i < d.len() {
        let c = d[i];
        if c == b'"' {
            if i > lit {
                r.push((lit, i));
            }
            let mut j = i + 1;
            loop {
                if j >= d.len() {
                    return None; // unterminated string
                }
                if d[j] == b'"' {
                    let mut n = 0;
                    while j - n > i + 1 && d[j - 1 - n] == b'\\' {
                        n += 1;
                    }
                    if n % 2 == 0 {
                        break;
                    }
                }
                j += 1;
            }
            r.push((i, j + 1));
            i = j + 1;
            lit = i;
            continue;
        }
        if b"{}[]:,".contains(&c) || b" \t\r\n".contains(&c) {
            if i > lit {
                r.push((lit, i));
            }
            if !b" \t\r\n".contains(&c) {
                r.push((i, i + 1));
            }
            lit = i + 1;
        }
        i += 1;
    }
    if d.len() > lit {
        r.push((lit, d.len()));
    }
    t.extend(r.iter().map(|&(a, b)| &d[a..b]));
    if t.is_empty() {
        t = vec![b"{", b"}"];
    }
    // parse it all (json.awk does, and fails on any of it); the top's KEY, the first one
    fn val(t: &[&[u8]], p: &mut usize) -> Option<bool> {
        let x = *t.get(*p)?;
        match x {
            b"{" | b"[" => {
                let o = x == b"{";
                *p += 1;
                if t.get(*p) == Some(&(if o { &b"}"[..] } else { b"]" })) {
                    *p += 1;
                    return Some(false);
                }
                loop {
                    if o {
                        if t.get(*p)?.first() != Some(&b'"') {
                            return None;
                        }
                        *p += 1;
                        if *t.get(*p)? != b":" {
                            return None;
                        }
                        *p += 1;
                    }
                    val(t, p)?;
                    match *t.get(*p)? {
                        b"," => *p += 1,
                        b"}" if o => {
                            *p += 1;
                            return Some(false);
                        }
                        b"]" if !o => {
                            *p += 1;
                            return Some(false);
                        }
                        _ => return None,
                    }
                }
            }
            b"}" | b"]" | b":" | b"," => None,
            _ => {
                let ok = x[0] == b'"' || matches!(x, b"true" | b"false" | b"null") || {
                    let y = x.strip_prefix(b"-").unwrap_or(x);
                    !y.is_empty() && y[0].is_ascii_digit() && y.iter().all(|c| c.is_ascii_digit() || b".eE+-".contains(c))
                };
                *p += 1;
                ok.then_some(true)
            }
        }
    }
    let mut p = 0;
    val(&t, &mut p)?;
    if p < t.len() || t[0] != b"{" {
        return None;
    }
    // the top's pairs: walk again, one level
    let mut p = 1;
    let q = cat(&[b"\"", key, b"\""]);
    while p < t.len() && t[p] != b"}" {
        let k = t[p];
        p += 2;
        let s = p;
        let scalar = val(&t, &mut p)?;
        if k == q.as_slice() {
            return Some(scalar.then(|| t[s].to_vec()));
        }
        if t.get(p) == Some(&&b","[..]) {
            p += 1;
        }
    }
    None
}

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

/// kit-rs push --status [--to SOURCE] [--json]
pub fn main(a: &[B]) -> i32 {
    let no = || crate::task_w::fallback("push-args");
    let (mut to, mut st, mut json) = (B::new(), false, false);
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--to" if i + 1 < a.len() => {
                to = a[i + 1].clone();
                i += 1;
            }
            b"--status" => st = true,
            b"--json" => json = true,
            _ => return no(), // (--auto, --dry-run, kit push itself, words bash says no to)
        }
        i += 1;
    }
    if !st {
        return no();
    }
    let k = crate::Kit::from_env();
    let now = k.now as i64;
    let mut n = to;
    if n.contains(&b'/') {
        let r = crate::check::real_dir(&n).unwrap_or(n);
        let r = r.strip_suffix(b"/").unwrap_or(&r).to_vec();
        n = r.rsplit(|&c| c == b'/').next().unwrap_or(&r).to_vec();
    }
    let dir = k.conf.join("push");
    let mut fs: Vec<B> = match std::fs::read_dir(&dir) {
        Ok(r) => r
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().into_encoded_bytes())
            .filter(|x| x.first() != Some(&b'.') && x.ends_with(b".json"))
            .map(|x| cat(&[dir.as_os_str().as_encoded_bytes(), b"/", &x]))
            .collect(),
        Err(_) => Vec::new(),
    };
    crate::check::coll_sort(&mut fs);
    let (mut arr, mut out) = (B::new(), B::new());
    let quiet = std::env::var_os("QUIET").is_some_and(|v| !v.is_empty());
    for f in fs {
        let p = PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(&f) });
        if !p.is_file() {
            continue;
        }
        let name = f.rsplit(|&c| c == b'/').next().unwrap_or(&f);
        let name = &name[..name.len() - 5];
        if !n.is_empty() && name != n.as_slice() {
            continue;
        }
        let d = std::fs::read(&p).unwrap_or_default();
        let l = d.split(|&c| c == b'\n').next().unwrap_or(b"");
        if !(l.len() >= 2 && l[0] == b'{' && l[l.len() - 1] == b'}') {
            continue;
        }
        let g = |key: &[u8]| -> B { json_get(&d, key).flatten().unwrap_or_default() };
        let digits = |s: &B| !s.is_empty() && s.iter().all(u8::is_ascii_digit);
        let num = |s: &B| std::str::from_utf8(s).ok().and_then(|x| x.parse::<i128>().ok());
        let live = {
            let (dn, b, pid) = (g(b"done"), g(b"beat"), g(b"pid"));
            dn == b"false" && digits(&pid) && num(&pid).is_some_and(|p| p <= i32::MAX as i128 && unsafe { kill(p as i32, 0) } == 0) && digits(&b) && num(&b).is_some_and(|b| now as i128 * 1000 - b <= 45000)
        };
        let s = !(g(b"done") == b"true" || live);
        arr.extend_from_slice(&cat(&[if arr.is_empty() { b"" } else { b", " }, &l[..l.len() - 1], format!(", \"stalled\": {s}}}").as_bytes()]));
        if !json {
            // $(json_get F K): not there, or not JSON: nothing; an object or array: bash prints it its way
            let gv = |k: &[u8]| -> Option<B> { json_get(&d, k).map_or(Some(B::new()), |v| v) };
            let (Some(step), Some(of), Some(text)) = (gv(b"step"), gv(b"of"), gv(b"text")) else { return no() };
            if text.contains(&b'\n') {
                return no();
            }
            let text = text.strip_prefix(b"\"").unwrap_or(&text);
            let text = text.strip_suffix(b"\"").unwrap_or(text);
            if !quiet {
                out.extend_from_slice(&cat(&[name, "：".as_bytes(), &step, b"/", &of, b" ", text, if s { "（卡住了：45 秒沒動靜，或 kit 已經不在）".as_bytes() } else { b"" }, b"\n"]));
            }
        }
    }
    if json {
        out = cat(&[b"{\"pushes\": [", &arr, b"]}\n"]);
    } else if arr.is_empty() && !quiet {
        out.extend_from_slice("沒有送出的紀錄\n".as_bytes());
    }
    use std::io::Write;
    let mut so = std::io::stdout().lock();
    let _ = so.write_all(&out).and_then(|_| so.flush());
    0
}

#[cfg(test)]
mod t {
    #[test]
    fn get_like_json_awk() {
        let d = b"{\"a\": \"x\\\"y\", \"done\": false, \"r\": {\"b\": 1}, \"done\": true}\n";
        assert_eq!(super::json_get(d, b"a"), Some(Some(b"\"x\\\"y\"".to_vec())));
        assert_eq!(super::json_get(d, b"done"), Some(Some(b"false".to_vec())));
        assert_eq!(super::json_get(d, b"r"), Some(None));
        assert_eq!(super::json_get(d, b"zz"), None);
        assert_eq!(super::json_get(b"{\"a\": 1,}", b"a"), None);
        assert_eq!(super::json_get(b"", b"a"), None);
    }
}
