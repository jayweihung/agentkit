//! kit files, kit used (#291): the bytes of unix/kit's cmd_files and cmd_used, its awk (FILES_AWK, FILES_CLAUDE, FILES_CODEX,
//! USED_CLAUDE, USED_CODEX, FILES_PICK, USED_SUM) read the same way over the same lines. Not done here (exit 3, nothing said
//! yet): omp (omp_session, its awk), a Claude found by the daemon's roster or its folder's newest transcript, a log with NUL
//! bytes, what bash reads in its own way ([files-other] in tests/rs-todo.txt).

use crate::check::{glob, Ck};
use crate::sh::{self, json_s, put, B};
use crate::task_w::fallback;
use std::path::{Path, PathBuf};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn idx(s: &[u8], t: &[u8]) -> Option<usize> {
    sh::index_of(s, t)
}
fn has(s: &[u8], t: &[u8]) -> bool {
    idx(s, t).is_some()
}
const T0: &[u8] = b"00000000000000000";

// ---------- CTX_AWK, FILES_AWK's functions ----------
/// the end of a JSON string's body from I (after its opening quote): its closing quote's index; None: not closed
fn str_end(s: &[u8], mut i: usize) -> Option<usize> {
    while i < s.len() {
        match s[i] {
            b'"' => return Some(i),
            b'\\' if i + 1 < s.len() => i += 2,
            b'\\' => return None,
            _ => i += 1,
        }
    }
    None
}
/// strv S K : the text of the first "K":"..." (still escaped)
fn strv(s: &[u8], k: &[u8]) -> B {
    let pre = cat(&[b"\"", k, b"\":\""]);
    let mut from = 0;
    while let Some(p) = idx(&s[from..], &pre) {
        let st = from + p + pre.len();
        if let Some(e) = str_end(s, st) {
            return s[st..e].to_vec();
        }
        from += p + 1;
    }
    B::new()
}
/// unesc: JSON escapes undone (\uXXXX kept), control characters a space
fn unesc(s: &[u8]) -> B {
    let rep = |v: &[u8], f: &dyn Fn(&[u8]) -> Option<(usize, &'static [u8])>| -> B {
        let mut o = B::new();
        let mut i = 0;
        while i < v.len() {
            match f(&v[i..]) {
                Some((n, r)) => {
                    o.extend_from_slice(r);
                    i += n;
                }
                None => {
                    o.push(v[i]);
                    i += 1;
                }
            }
        }
        o
    };
    let a = rep(s, &|x| x.starts_with(b"\\\\").then_some((2, &b"\x01"[..])));
    let a = rep(&a, &|x| x.starts_with(b"\\\"").then_some((2, &b"\""[..])));
    let a = rep(&a, &|x| x.starts_with(b"\\/").then_some((2, &b"/"[..])));
    let a = rep(&a, &|x| (x.len() >= 2 && x[0] == b'\\' && b"nrtbf".contains(&x[1])).then_some((2, &b" "[..])));
    let a = rep(&a, &|x| (x[0] == 1).then_some((1, &b"\\"[..])));
    a.into_iter().map(|c| if (1..=0x1f).contains(&c) { b' ' } else { c }).collect()
}
/// lastts S : the last "timestamp":"..." text
fn lastts(s: &[u8]) -> Option<B> {
    let pre = b"\"timestamp\":\"";
    let mut x = None;
    let mut from = 0;
    while let Some(p) = idx(&s[from..], pre) {
        let st = from + p + pre.len();
        let Some(e) = s[st..].iter().position(|&c| c == b'"') else { break };
        x = Some(s[st..st + e].to_vec());
        from = st + e + 1;
    }
    x
}
fn firstts(s: &[u8]) -> B {
    let pre = b"\"timestamp\":\"";
    idx(s, pre).and_then(|p| {
        let st = p + pre.len();
        s[st..].iter().position(|&c| c == b'"').map(|e| s[st..st + e].to_vec())
    }).unwrap_or_default()
}
fn sortt(x: &[u8]) -> B {
    let mut d: B = x.iter().copied().filter(u8::is_ascii_digit).collect();
    d.extend_from_slice(T0);
    d.truncate(17);
    d
}
fn p2(n: i64) -> String {
    format!("{}{}", if n < 10 { "0" } else { "" }, n)
}
/// tsnorm : a timestamp as YYYY-MM-DDTHH:MM:SSZ (UTC), else empty
fn tsnorm(x: &[u8]) -> B {
    let dg = |i: usize| x.get(i).is_some_and(u8::is_ascii_digit);
    let ok_head = x.len() >= 19 && (0..4).all(dg) && x[4] == b'-' && dg(5) && dg(6) && x[7] == b'-' && dg(8) && dg(9) && x[10] == b'T' && dg(11) && dg(12) && x[13] == b':' && dg(14) && dg(15) && x[16] == b':' && dg(17) && dg(18);
    if !ok_head {
        return B::new();
    }
    let mut i = 19;
    if x.get(i) == Some(&b'.') {
        let j = i + 1 + x[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if j == i + 1 {
            return B::new();
        }
        i = j;
    }
    let z = &x[i..];
    let zok = z.is_empty() || z == b"Z" || ((z[0] == b'+' || z[0] == b'-') && {
        let r = &z[1..];
        (r.len() == 4 && r.iter().all(u8::is_ascii_digit)) || (r.len() == 5 && r[2] == b':' && r[..2].iter().chain(&r[3..]).all(u8::is_ascii_digit))
    });
    if !zok {
        return B::new();
    }
    if z.is_empty() || z == b"Z" {
        return cat(&[&x[..19], b"Z"]);
    }
    let num = |b: &[u8]| -> i64 { std::str::from_utf8(b).ok().and_then(|v| v.parse().ok()).unwrap_or(0) };
    let o = (num(&z[1..3]) * 60 + num(&z[z.len() - 2..])) * if z[0] == b'-' { -1 } else { 1 };
    let (mut y, mut m, mut d) = (num(&x[..4]), num(&x[5..7]), num(&x[8..10]));
    y -= (m <= 2) as i64;
    let mut era = y / 400;
    let mut yoe = y - era * 400;
    let mut doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let mut mi = (era * 146097 + doe - 719468) * 1440 + num(&x[11..13]) * 60 + num(&x[14..16]) - o;
    let mut dd = mi / 1440;
    if dd * 1440 > mi {
        dd -= 1;
    }
    mi -= dd * 1440;
    dd += 719468;
    era = dd / 146097;
    doe = dd - era * 146097;
    yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    y = yoe + era * 400;
    doe -= 365 * yoe + yoe / 4 - yoe / 100;
    let mp = (5 * doe + 2) / 153;
    d = doe - (153 * mp + 2) / 5 + 1;
    m = if mp < 10 { mp + 3 } else { mp - 9 };
    y += (m <= 2) as i64;
    cat(&[format!("{}-{}-{}T{}:{}:", y, p2(m), p2(d), p2(mi / 60), p2(mi % 60)).as_bytes(), &x[17..19], b"Z"])
}
/// ttext : the start of a message (still escaped) for a turn; None: not a message the person sent ("\001")
fn ttext(s0: &[u8]) -> Option<B> {
    let mut s = s0;
    loop {
        loop {
            if s.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                s = &s[1..];
            } else if s.len() >= 2 && s[0] == b'\\' && b"nrtf".contains(&s[1]) {
                s = &s[2..];
            } else {
                break;
            }
        }
        if !s.starts_with(b"<system-reminder>") {
            break;
        }
        let Some(i) = idx(s, b"</system-reminder>") else { return Some(B::new()) };
        s = &s[i + 18..];
    }
    const NOT: [&[u8]; 12] = [
        b"<command-name>", b"<command-message>", b"<local-command-stdout>", b"<local-command-caveat>", b"Caveat:", b"[Request interrupted", b"<task-notification>", b"<bash-input>", b"<bash-stdout>", b"<bash-stderr>",
        b"<environment_context>", b"<user_instructions>",
    ];
    if NOT.iter().any(|p| s.starts_with(p)) {
        return None;
    }
    let hc;
    if s.starts_with(b"<hc from=\\\"") {
        if let Some(i) = idx(&s[11..], b"\\\">") {
            let x = &s[11..11 + i];
            let rest = &s[11 + i + 3..];
            let mut r = B::new();
            let mut k = 0;
            while k < rest.len() {
                if rest[k..].starts_with(b"</hc>") {
                    k += 5;
                } else {
                    r.push(rest[k]);
                    k += 1;
                }
            }
            hc = cat(&[b"hc ", x, "：".as_bytes(), &r]);
            s = &hc;
        }
    }
    let (mut o, mut n, mut sp, mut cut) = (B::new(), 0, false, false);
    let l = s.len();
    let mut i = 0;
    while i < l {
        let mut c: B = vec![s[i]];
        let (mut w, mut st) = (false, true);
        if s[i] == b'\\' {
            let e = s.get(i + 1).copied();
            if e == Some(b'u') {
                let h: B = s[(i + 2).min(l)..(i + 6).min(l)].to_ascii_lowercase();
                if h.len() != 4 || !h.iter().all(|c| c.is_ascii_hexdigit()) {
                    i += 2;
                    continue;
                }
                i += 6;
                if h.starts_with(b"000") || h.starts_with(b"001") || h == b"007f" {
                    if h.as_slice() >= &b"0009"[..] && h.as_slice() <= &b"000d"[..] {
                        w = true;
                    } else {
                        continue;
                    }
                } else {
                    c = cat(&[b"\\u", &h]);
                    if h[0] == b'd' && matches!(h[1], b'c'..=b'f') {
                        st = false;
                    }
                }
            } else if matches!(e, Some(b'n' | b'r' | b't' | b'f')) {
                w = true;
                i += 2;
            } else if e == Some(b'b') {
                i += 2;
                continue;
            } else if matches!(e, Some(b'"' | b'\\')) {
                c = vec![b'\\', e.unwrap()];
                i += 2;
            } else {
                c = e.map(|x| vec![x]).unwrap_or_default();
                i += 2;
            }
        } else {
            let b = s[i];
            i += 1;
            if b == b' ' || (0x09..=0x0d).contains(&b) {
                w = true;
            } else if b < b' ' || b == 0x7f {
                continue;
            } else if (0x80..0xc0).contains(&b) {
                st = false;
            }
        }
        if w {
            sp = true;
            continue;
        }
        if st {
            if sp && n > 0 {
                if n == 30 {
                    cut = true;
                    break;
                }
                o.push(b' ');
                n += 1;
            }
            sp = false;
            if n == 30 {
                cut = true;
                break;
            }
            n += 1;
        }
        o.extend_from_slice(&c);
    }
    if cut {
        if o.last() == Some(&b' ') {
            o.pop();
        }
        o.extend_from_slice("…".as_bytes());
    }
    Some(o)
}
/// firsttext : the first text item in S that has words (still escaped)
fn firsttext(mut s: &[u8]) -> B {
    let pre = b"{\"type\":\"text\",\"text\":\"";
    while let Some(i) = idx(s, pre) {
        s = &s[i + 14..];
        let x = strv(s, b"text");
        if ttext(&x).is_none_or(|t| !t.is_empty()) {
            return x;
        }
    }
    B::new()
}
fn msgtext(s: &[u8]) -> B {
    if s.first() == Some(&b'"') {
        return str_end(s, 1).map(|e| s[1..e].to_vec()).unwrap_or_default();
    }
    firsttext(s)
}
/// jblocks : the objects right inside the JSON array S starts with: each its text and its own string fields (still escaped)
fn jblocks(s: &[u8]) -> Vec<(B, Vec<(B, B)>)> {
    let mut bl: Vec<(B, Vec<(B, B)>)> = Vec::new();
    if s.is_empty() {
        return bl;
    }
    let q: Vec<&[u8]> = s.split(|&c| c == b'"').collect();
    let m = q.len();
    let (mut d, mut n, mut ins, mut pos, mut ss, mut b0) = (0i64, 0usize, false, 1usize, 0usize, 0usize);
    let mut key: B = B::new();
    let sub = |a: usize, len: usize| -> B { s[(a - 1).min(s.len())..(a - 1 + len).min(s.len())].to_vec() };
    for i in 0..m {
        let seg = q[i];
        let l = seg.len();
        if ins {
            let bs = seg.iter().rev().take_while(|&&c| c == b'\\').count();
            if i + 1 < m && bs % 2 == 1 {
                pos += l + 1;
                continue;
            }
            ins = false;
            let sv = sub(ss + 1, pos + l - ss - 1);
            if d == 2 && n > 0 {
                let next_colon = i + 1 < m && q[i + 1].iter().find(|c| !b" \t\r\n".contains(c)) == Some(&b':');
                if next_colon {
                    key = sv;
                } else if !key.is_empty() {
                    let f = &mut bl[n - 1].1;
                    f.retain(|(k, _)| *k != key);
                    f.push((std::mem::take(&mut key), sv));
                }
            }
            pos += l + 1;
            continue;
        }
        for j in 1..=l {
            let c = seg[j - 1];
            if c == b'{' || c == b'[' {
                key.clear();
                d += 1;
                if d == 2 && c == b'{' {
                    n += 1;
                    bl.push((B::new(), Vec::new()));
                    b0 = pos + j - 1;
                }
            } else if c == b'}' || c == b']' {
                if d == 2 && c == b'}' && n > 0 {
                    bl[n - 1].0 = sub(b0, pos + j - b0);
                }
                d -= 1;
                if d <= 0 {
                    return bl;
                }
            }
        }
        if i + 1 < m {
            ins = true;
            ss = pos + l;
        }
        pos += l + 1;
    }
    bl
}
fn field<'a>(f: &'a [(B, B)], k: &[u8]) -> &'a [u8] {
    f.iter().find(|(x, _)| x == k).map_or(&b""[..], |(_, v)| v)
}

// ---------- the producers (one log file each): rows "time TAB file TAB n TAB turn TAB tag TAB ..." ----------
struct Row {
    t: B,
    fi: usize,
    r: usize,
    line: B,
}
struct Scan<'a> {
    fi: usize,
    main: bool,
    used: bool,
    r: usize,
    tn: usize,
    t: B,
    last: B,
    touched: bool,
    rows: &'a mut Vec<Row>,
    mcps: &'a [B],
}
impl Scan<'_> {
    fn tno(&self) -> B {
        if self.main { self.tn.to_string().into_bytes() } else { b"-".to_vec() }
    }
    fn row(&mut self, t: &[u8], rest: &[&[u8]]) {
        self.r += 1;
        let mut line = cat(&[t, b"\t", self.fi.to_string().as_bytes(), b"\t", self.r.to_string().as_bytes()]);
        for x in rest {
            line.push(b'\t');
            line.extend_from_slice(x);
        }
        self.rows.push(Row { t: t.to_vec(), fi: self.fi, r: self.r, line });
    }
    fn set_t(&mut self, l: &[u8]) -> Option<B> {
        let x = lastts(l);
        match &x {
            Some(v) if !v.is_empty() => self.t = sortt(v),
            _ if self.t.is_empty() => self.t = T0.to_vec(),
            _ => {}
        }
        x
    }
    /// turn : a turn starts (RAW: the message, still escaped); false: it is not one
    fn turn(&mut self, t: &[u8], at: &[u8], raw: &[u8]) -> bool {
        let Some(x) = ttext(raw).filter(|x| !x.is_empty()) else { return false };
        self.r += 1;
        self.tn += 1;
        let line = cat(&[t, b"\t0\t", self.r.to_string().as_bytes(), b"\t", self.tn.to_string().as_bytes(), b"\tturn\t", &tsnorm(at), b"\t", &x]);
        self.rows.push(Row { t: t.to_vec(), fi: 0, r: self.r, line });
        true
    }

    fn claude(&mut self, l: &[u8]) {
        let api = l.starts_with(b"{\"type\":\"api-request");
        if self.used {
            // USED_CLAUDE: a skill it loaded, its MCP calls
            let pre = b"[{\"type\":\"text\",\"text\":\"Base directory for this skill: ";
            if !api && has(l, b"\"type\":\"user\"") {
                if let Some(k) = idx(l, pre) {
                    self.set_t(l);
                    let mut s = &l[k + pre.len()..];
                    if let Some(i) = idx(s, b"\\n") {
                        s = &s[..i];
                    }
                    let mut s = unesc(s);
                    while s.last().is_some_and(|&c| c == b'/' || c == b'\\') {
                        s.pop();
                    }
                    let s = match s.iter().rposition(|&c| c == b'/' || c == b'\\') { Some(i) => s[i + 1..].to_vec(), None => s };
                    if !s.is_empty() {
                        let (t, tn) = (self.t.clone(), self.tno());
                        self.row(&t, &[&tn, b"skill", &s]);
                    }
                }
            }
            if !api && has(l, b"\"type\":\"assistant\"") && has(l, b"\"name\":\"mcp__") && has(l, b"\"type\":\"tool_use\"") {
                self.set_t(l);
                for n in mcp_names(l) {
                    let (t, tn) = (self.t.clone(), self.tno());
                    self.row(&t, &[&tn, b"mcp", &n]);
                }
            }
        }
        if api {
            return;
        }
        let pre = b"\"message\":{\"role\":\"user\",\"content\":";
        if self.main && has(l, b"\"type\":\"user\"") && !has(l, b"\"isMeta\":true") && !has(l, b"\"isCompactSummary\":true") {
            if let Some(k) = idx(l, pre) {
                let x = self.set_t(l).unwrap_or_default();
                let s = &l[k + pre.len()..];
                if s.first() == Some(&b'[') && has(s, b"\"type\":\"tool_result\"") {
                    return;
                }
                let t = self.t.clone();
                self.turn(&t, &x, &msgtext(s));
                return;
            }
        }
        if has(l, b"\"type\":\"assistant\"") && has(l, b"\"type\":\"tool_use\"") {
            self.set_t(l);
            let Some(i) = idx(l, b"\"content\":[") else { return };
            for (seg, f) in jblocks(&l[i + 10..]) {
                if field(&f, b"type") != b"tool_use" {
                    continue;
                }
                let g: &[u8] = match field(&f, b"name") {
                    b"Read" => b"read",
                    b"Write" => b"write",
                    b"Edit" | b"MultiEdit" | b"NotebookEdit" => b"edit",
                    _ => continue,
                };
                let mut p = strv(&seg, b"file_path");
                if p.is_empty() {
                    p = strv(&seg, b"notebook_path");
                }
                if !p.is_empty() {
                    let (t, tn) = (self.t.clone(), self.tno());
                    self.row(&t, &[&tn, g, &unesc(&p)]);
                }
            }
        }
    }

    fn out(&mut self, g: &[u8], p: &[u8]) {
        if !p.is_empty() {
            let tn = self.tno();
            self.row(T0, &[&tn, g, p]);
            self.touched = true;
        }
    }
    fn cturn(&mut self, l: &[u8], raw: &[u8]) {
        if raw == self.last.as_slice() && !self.touched {
            return;
        }
        if self.turn(T0, &firstts(l), raw) {
            self.last = raw.to_vec();
            self.touched = false;
        }
    }
    /// omp (kit.ps1's Files-Scan, Used-Line): its user messages start turns; read, write, edit calls (an edit's hashline [path#hash]
    /// lines too); kit used: skill://NAME or .../skills/NAME/SKILL.md it read, mcp__ tools it called
    fn omp(&mut self, l: &[u8]) {
        let calls = |l: &[u8]| -> Vec<B> {
            let mut v = Vec::new();
            let mut s = l;
            while let Some(i) = idx(s, b"{\"type\":\"toolCall\"") {
                s = &s[i + 18..];
                v.push(idx(s, b"{\"type\":\"toolCall\"").map_or(s, |j| &s[..j]).to_vec());
            }
            v
        };
        let arg_path = |seg: &[u8]| idx(seg, b"\"arguments\":{").map(|k| unesc(&strv(&seg[k + 12..], b"path")));
        if self.used && has(l, b"\"role\":\"assistant\"") && has(l, b"{\"type\":\"toolCall\"") {
            for seg in calls(l) {
                let n = strv(&seg, b"name");
                let p = arg_path(&seg).unwrap_or_default();
                let u: Option<(&[u8], B)> = if n == b"read" && p.starts_with(b"skill://") {
                    let x = &p[8..];
                    let x = &x[..x.iter().position(|c| b"/:?#".contains(c)).unwrap_or(x.len())];
                    (!x.is_empty()).then(|| (&b"skill"[..], x.to_vec()))
                } else if n == b"read" && omp_skill(&p).is_some() {
                    omp_skill(&p).map(|x| (&b"skill"[..], x))
                } else if let Some(x) = n.strip_prefix(b"mcp__") {
                    Some((&b"mcp"[..], omp_mcp(x, self.mcps)))
                } else if n == b"write" && p.starts_with(b"xd://mcp__") {
                    Some((&b"mcp"[..], omp_mcp(&p[10..], self.mcps)))
                } else {
                    None
                };
                if let Some((k, x)) = u {
                    let tn = self.tno();
                    self.row(T0, &[&tn, k, &x]);
                }
            }
        }
        if has(l, b"\"type\":\"message\"") {
            let pre = b"\"message\":{\"role\":\"user\",\"content\":";
            if let Some(k) = idx(l, pre) {
                self.turn(T0, &firstts(l), &msgtext(&l[k + pre.len()..]));
                return;
            }
        }
        if !has(l, b"\"role\":\"assistant\"") || !has(l, b"{\"type\":\"toolCall\"") {
            return;
        }
        for seg in calls(l) {
            let n = strv(&seg, b"name");
            if !matches!(n.as_slice(), b"read" | b"edit" | b"write") {
                continue;
            }
            let Some(mut p) = arg_path(&seg) else { continue };
            if n == b"read" {
                // :[0-9][0-9,-]*$ (the lines it read)
                if let Some(c) = p.iter().rposition(|&c| c == b':') {
                    let r = &p[c + 1..];
                    if r.first().is_some_and(u8::is_ascii_digit) && r.iter().all(|&x| x.is_ascii_digit() || x == b',' || x == b'-') {
                        p.truncate(c);
                    }
                }
            }
            self.omp_out(&n, &p);
            if n != b"edit" {
                continue;
            }
            let k = idx(&seg, b"\"arguments\":{").unwrap_or(0);
            for x in hashlines(&strv(&seg[k + 12..], b"input")) {
                self.omp_out(b"edit", &unesc(&x));
            }
        }
    }
    fn omp_out(&mut self, g: &[u8], p: &[u8]) {
        // (a URI, skill:// xd:// …: not a file)
        let s = p.iter().take_while(|c| c.is_ascii_alphanumeric() || b"+.-".contains(c)).count();
        if p.first().is_some_and(u8::is_ascii_alphabetic) && s >= 2 && p[s..].starts_with(b"://") {
            return;
        }
        self.out(g, p);
    }
    fn codex(&mut self, l: &[u8]) {
        let call = has(l, b"\"type\":\"custom_tool_call\"") || has(l, b"\"type\":\"function_call\"");
        if self.used {
            // USED_CODEX: .../skills/<name>/SKILL.md in its tool calls, its MCP calls
            if call && !has(l, b"*** Begin Patch") {
                let mut seen: Vec<B> = Vec::new();
                for n in skill_reads(l) {
                    if !seen.contains(&n) {
                        let tn = self.tno();
                        self.row(T0, &[&tn, b"skill", &n]);
                        seen.push(n);
                    }
                }
            }
            if has(l, b"\"type\":\"item_completed\"") {
                if let Some(i) = idx(l, b"\"item\":{\"type\":\"McpToolCall\"") {
                    let n = unesc(&strv(&l[i..], b"server"));
                    if !n.is_empty() {
                        let tn = self.tno();
                        self.row(T0, &[&tn, b"mcp", &n]);
                    }
                }
            }
            if has(l, b"\"type\":\"mcp_tool_call_end\"") {
                if let Some(i) = idx(l, b"\"invocation\":{") {
                    let n = unesc(&strv(&l[i..], b"server"));
                    if !n.is_empty() {
                        let tn = self.tno();
                        self.row(T0, &[&tn, b"mcp", &n]);
                    }
                }
            }
        }
        if has(l, b"\"type\":\"event_msg\"") {
            if let Some(i) = idx(l, b"\"payload\":{\"type\":\"user_message\"") {
                let s = &l[i + 10..];
                let k = strv(s, b"kind");
                if k.is_empty() || k == b"plain" {
                    self.cturn(l, &strv(s, b"message"));
                }
                return;
            }
        }
        if has(l, b"\"type\":\"item_completed\"") {
            if let Some(i) = idx(l, b"\"item\":{\"type\":\"UserMessage\"") {
                let s = &l[i..];
                if let Some(j) = idx(s, b"\"content\":[") {
                    self.cturn(l, &firsttext(&s[j + 11..]));
                }
                return;
            }
        }
        if has(l, b"\"type\":\"FileChange\"") || has(l, b"\"type\":\"patch_apply_") {
            if let Some(i) = idx(l, b"\"changes\":") {
                let s = &l[i + 10..];
                for (add, p) in changes_keyed(s) {
                    self.out(if add { b"write" } else { b"edit" }, &unesc(&p));
                }
                for (add, p) in changes_path(s) {
                    self.out(if add { b"write" } else { b"edit" }, &unesc(&p));
                }
                let pre = b"\"move_path\":\"";
                let mut from = 0;
                while let Some(p) = idx(&s[from..], pre) {
                    let st = from + p + pre.len();
                    match str_end(s, st) {
                        Some(e) => {
                            self.out(b"edit", &unesc(&s[st..e]));
                            from = e + 1;
                        }
                        None => from += p + 1,
                    }
                }
                return;
            }
        }
        if call {
            // *** Add File: / Update File: / Delete File: / Move to: in its patches
            let mut s = l;
            loop {
                let mut best: Option<(usize, usize, bool)> = None;
                for (w, add) in [(&b"*** Add File: "[..], true), (b"*** Update File: ", false), (b"*** Delete File: ", false), (b"*** Move to: ", false)] {
                    if let Some(p) = idx(s, w) {
                        if best.is_none_or(|(bp, _, _)| p < bp) {
                            best = Some((p, w.len(), add));
                        }
                    }
                }
                let Some((p, n, add)) = best else { break };
                let lv = if p >= 3 && &s[p - 3..p] == b"\\\\n" { 2 } else { 1 };
                s = &s[p + n..];
                let path = ptxt(s, lv);
                self.out(if add { b"write" } else { b"edit" }, &path);
            }
        }
    }
}
/// mcp__<server>__<tool> names of its tool_use calls: the servers (plugin_kit-mcp(-hash)_ off)
fn mcp_names(l: &[u8]) -> Vec<B> {
    let pre = b"\"type\":\"tool_use\",\"id\":\"";
    let mid = b"\",\"name\":\"mcp__";
    let mut v = Vec::new();
    let mut from = 0;
    while let Some(p) = idx(&l[from..], pre) {
        let st = from + p + pre.len();
        let ok = l[st..].iter().position(|&c| c == b'"').and_then(|q| {
            let a = st + q;
            l[a..].starts_with(mid).then_some(a + mid.len())
        });
        let Some(b) = ok else {
            from += p + 1;
            continue;
        };
        let Some(e) = str_end(l, b) else {
            from += p + 1;
            continue;
        };
        let n = &l[b..e];
        from = e + 1;
        if let Some(i) = idx(n, b"__").filter(|&i| i > 0) {
            let mut x = unesc(&n[..i]);
            if let Some(r) = x.strip_prefix(b"plugin_kit-mcp") {
                let h = r.strip_prefix(b"-").map(|h| h.iter().take_while(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)).count());
                let cut = match h {
                    Some(k) if k > 0 && r.get(1 + k) == Some(&b'_') => Some(14 + 1 + k + 1),
                    _ if r.first() == Some(&b'_') => Some(15),
                    _ => None,
                };
                if let Some(c) = cut {
                    x = x[c..].to_vec();
                }
            }
            v.push(x);
        }
    }
    v
}
/// [/\\]skills[/\\]([^/\\]+)[/\\]SKILL\.md(:[0-9,-]*)?$ : the name (kit.ps1's UsedOmpSkillRx)
fn omp_skill(p: &[u8]) -> Option<B> {
    let sep = |c: u8| c == b'/' || c == b'\\';
    (0..p.len()).find_map(|i| {
        if !sep(p[i]) || !p[i + 1..].starts_with(b"skills") || !p.get(i + 7).is_some_and(|&c| sep(c)) {
            return None;
        }
        let st = i + 8;
        let k = p[st..].iter().take_while(|&&c| !sep(c)).count();
        let e = st + k;
        let r = p.get(e + 1..)?;
        let r = r.strip_prefix(b"SKILL.md").filter(|_| k > 0 && sep(p[e]))?;
        (r.is_empty() || (r[0] == b':' && r[1..].iter().all(|&c| c.is_ascii_digit() || c == b',' || c == b'-'))).then(|| p[st..e].to_vec())
    })
}
/// Used-OmpMcp: the server of an omp tool name (after mcp__): the longest MCP server it starts with, else up to its last _
fn omp_mcp(x: &[u8], mcps: &[B]) -> B {
    let low = |b: &[u8]| String::from_utf8_lossy(b).to_lowercase();
    let lx = low(x);
    let mut best: Option<(&B, String)> = None;
    for m in mcps {
        let u: String = low(m).chars().flat_map(|c| std::iter::repeat_n(if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' { c } else { '_' }, if c.is_ascii() { 1 } else { c.len_utf16() })).collect();
        if !u.is_empty() && lx.starts_with(&format!("{u}_")) && best.as_ref().is_none_or(|b| u.len() > b.1.len()) {
            best = Some((m, u));
        }
    }
    match best {
        Some((m, _)) => m.clone(),
        None => x[..x.iter().rposition(|&c| c == b'_').unwrap_or(x.len())].to_vec(),
    }
}
/// (?:^|\\n)\[([^\]]+)#[0-9A-Za-z]+\]\\n in an omp edit's input (still escaped): each [path#hash] line's path
fn hashlines(x: &[u8]) -> Vec<B> {
    let mut v = Vec::new();
    let mut q = 0;
    while q <= x.len() {
        let hit = (q..x.len()).find_map(|i| {
            let b = if i == 0 && x[0] == b'[' { 1 } else if x[i..].starts_with(b"\\n[") { i + 3 } else { return None };
            let c = b + x[b..].iter().position(|&c| c == b']')?;
            let h = b + x[b..c].iter().rposition(|&c| c == b'#')?;
            (h > b && h + 1 < c && x[h + 1..c].iter().all(u8::is_ascii_alphanumeric) && x[c + 1..].starts_with(b"\\n")).then(|| (x[b..h].to_vec(), c + 3))
        });
        let Some((p, end)) = hit else { break };
        v.push(p);
        q = end - 2;
    }
    v
}
/// [/\]skills[/\]<name>[/\]SKILL.md in a line: the names
fn skill_reads(l: &[u8]) -> Vec<B> {
    let mut v = Vec::new();
    let mut i = 0;
    while i + 7 < l.len() {
        if (l[i] == b'/' || l[i] == b'\\') && l[i + 1..].starts_with(b"skills") && l.get(i + 7).is_some_and(|&c| c == b'/' || c == b'\\') {
            let st = i + 8;
            let k = l[st..].iter().take_while(|c| !b"/\\\"* ".contains(c)).count();
            let e = st + k;
            if k > 0 && l.get(e).is_some_and(|&c| c == b'/' || c == b'\\') && l[e + 1..].starts_with(b"SKILL.md") {
                v.push(l[st..e].to_vec());
                i = e + 9;
                continue;
            }
        }
        i += 1;
    }
    v
}
/// "<path>":{"type":"add|update|delete" (or "<path>":{"add": ...) after "changes":
fn changes_keyed(s: &[u8]) -> Vec<(bool, B)> {
    let mut v = Vec::new();
    let mut from = 0;
    while let Some(p) = s[from..].iter().position(|&c| c == b'"') {
        let q = from + p;
        let found = str_end(s, q + 1).and_then(|e| {
            let r = &s[e..];
            let r = r.strip_prefix(b"\":{")?;
            let (r, skip) = match r.strip_prefix(b"\"type\":") { Some(x) => (x, 7), None => (r, 0) };
            for w in [&b"\"add\""[..], b"\"update\"", b"\"delete\""] {
                if r.starts_with(w) {
                    return Some((e + 3 + skip + w.len(), w == b"\"add\""));
                }
            }
            None
        });
        match found {
            Some((end, add)) => {
                let m = &s[q..end];
                let k = idx(m, b"\":{").unwrap_or(1);
                v.push((add, m[1..k.max(1)].to_vec()));
                from = end;
            }
            None => from = q + 1,
        }
    }
    v
}
/// "path":"<path>","kind":{"type":"add|update|delete"
fn changes_path(s: &[u8]) -> Vec<(bool, B)> {
    let pre = b"\"path\":\"";
    let mid = b"\",\"kind\":{\"type\":";
    let mut v = Vec::new();
    let mut from = 0;
    while let Some(p) = idx(&s[from..], pre) {
        let q = from + p;
        let found = str_end(s, q + pre.len()).and_then(|e| {
            let r = s[e..].strip_prefix(mid)?;
            for w in [&b"\"add\""[..], b"\"update\"", b"\"delete\""] {
                if r.starts_with(w) {
                    return Some((e + mid.len() + w.len(), w == b"\"add\""));
                }
            }
            None
        });
        match found {
            Some((end, add)) => {
                let m = &s[q..end];
                let k = idx(m, b"\",\"kind\":").unwrap_or(8);
                v.push((add, m[8..k.max(8)].to_vec()));
                from = end;
            }
            None => from = q + 1,
        }
    }
    v
}
/// ptxt : the path after "*** Add File: " to the end of its line (LV 2: the patch a string in a string)
fn ptxt(s: &[u8], lv: u8) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c == b'"' {
            break;
        }
        if c == b'\\' {
            if lv == 1 && s.get(i + 1) == Some(&b'\\') {
                o.push(b'\\');
                i += 2;
                continue;
            }
            if lv == 1 && s.get(i + 1) == Some(&b'/') {
                o.push(b'/');
                i += 2;
                continue;
            }
            if lv == 2 && s[i..].starts_with(b"\\\\\\\\") {
                o.push(b'\\');
                i += 4;
                continue;
            }
            break;
        }
        o.push(c);
        i += 1;
    }
    while o.last().is_some_and(|&c| c == b' ' || c == b'\t') {
        o.pop();
    }
    o
}

/// the lines grep -E U_PAT keeps (kit used: only the lines that can matter)
fn used_line(tool: &[u8], l: &[u8]) -> bool {
    if tool == b"claude" {
        let pre = b"\"message\":{\"role\":\"user\",\"content\":";
        let mut from = 0;
        while let Some(p) = idx(&l[from..], pre) {
            let r = &l[from + p + pre.len()..];
            if r.starts_with(b"\"") || r.starts_with(b"[{\"type\":\"text\"") {
                return true;
            }
            from += p + 1;
        }
        let pre = b"\"type\":\"tool_use\",\"id\":\"";
        let mut from = 0;
        while let Some(p) = idx(&l[from..], pre) {
            let st = from + p + pre.len();
            if let Some(q) = l[st..].iter().position(|&c| c == b'"') {
                if l[st + q..].starts_with(b"\",\"name\":\"mcp__") {
                    return true;
                }
            }
            from += p + 1;
        }
        false
    } else if tool == b"omp" {
        [&b"\"role\":\"user\""[..], b"skill://", b"SKILL.md", b"mcp__"].iter().any(|w| has(l, w))
    } else {
        [&b"\"user_message\""[..], b"\"UserMessage\"", b"SKILL.md", b"\"McpToolCall\"", b"\"mcp_tool_call_end\""].iter().any(|w| has(l, w))
    }
}

/// files_rows TOOL LOG [used] [MCPS]: every row of the log (Claude: and its sub-agents'), sorted as sort -t TAB -k1,1 -k2,2n -k3,3n;
/// None (unix): bash's. MCPS: omp's MCP servers (kit used)
fn files_rows(tool: &[u8], log: &Path, used: bool, mcps: &[B]) -> Option<Vec<B>> {
    if !matches!(tool, b"claude" | b"codex" | b"omp") || (tool == b"omp" && !cfg!(windows)) || !log.is_file() {
        return Some(Vec::new());
    }
    let mut fs: Vec<PathBuf> = vec![log.to_path_buf()];
    if tool == b"claude" {
        let lb = sh::pb(log);
        let sd = cat(&[lb.strip_suffix(b".jsonl").unwrap_or(&lb), b"/subagents"]);
        for f in glob(&sd[..sd.len() - 10], "subagents", ".jsonl", "") {
            fs.push(sh::p(&f));
        }
        // ls -tr: the oldest first (the same time: by name, backwards)
        let mt = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let mut k: Vec<(Option<std::time::SystemTime>, B, PathBuf)> = fs.into_iter().filter(|p| p.exists()).map(|p| (mt(&p), sh::pb(&p), p)).collect();
        k.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        k.reverse();
        fs = k.into_iter().map(|x| x.2).collect();
    }
    let tail: u64 = {
        let v = env("KIT_CTX_TAIL");
        if v.is_empty() {
            8388608
        } else if v.iter().all(u8::is_ascii_digit) {
            std::str::from_utf8(&v).ok().and_then(|x| x.parse().ok()).or(cfg!(windows).then_some(8388608))?
        } else if cfg!(windows) {
            8388608 // (kit.ps1's $CtxTail: KIT_CTX_TAIL only when it is digits)
        } else {
            return None; // ([ "$n" -gt 0 ]: the shell's own error)
        }
    };
    let mut rows: Vec<Row> = Vec::new();
    let mut i = 0;
    for f in fs {
        if !f.is_file() {
            continue;
        }
        i += 1;
        let main = f == log;
        let Ok(data) = std::fs::read(&f) else { continue };
        if data.contains(&0) && !cfg!(windows) {
            return None; // (awk, grep: a binary file; kit.ps1 reads its lines as they are)
        }
        let (body, cut): (&[u8], bool) = if !used && tail > 0 && data.len() as u64 > tail { (&data[data.len() - tail as usize..], true) } else { (&data[..], false) };
        let mut sc = Scan { fi: i, main, used, r: 0, tn: 0, t: B::new(), last: B::new(), touched: false, rows: &mut rows, mcps };
        let lines: Vec<&[u8]> = sh::lines(body).collect();
        for (n, l) in lines.into_iter().enumerate() {
            if cut && n == 0 {
                continue;
            }
            if used && !used_line(tool, l) {
                continue;
            }
            match tool {
                b"claude" => sc.claude(l),
                b"codex" => sc.codex(l),
                _ => sc.omp(l),
            }
        }
    }
    rows.sort_by(|a, b| a.t.cmp(&b.t).then(a.fi.cmp(&b.fi)).then(a.r.cmp(&b.r)).then_with(|| a.line.cmp(&b.line)));
    Some(rows.into_iter().map(|r| r.line).collect())
}

/// (used_first's) the rows of a part of one log (FI: its number, MAIN: the conversation's own): only the lines U_PAT keeps, sorted
/// as sort -t TAB -k1,1 -k2,2n -k3,3n; None: NUL bytes (grep's binary file)
#[cfg(unix)]
pub(crate) fn used_chunk(tool: &[u8], body: &[u8], fi: usize, main: bool) -> Option<Vec<B>> {
    if body.contains(&0) {
        return None;
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut sc = Scan { fi, main, used: true, r: 0, tn: 0, t: B::new(), last: B::new(), touched: false, rows: &mut rows, mcps: &[] };
    for l in sh::lines(body) {
        if !used_line(tool, l) {
            continue;
        }
        if tool == b"claude" {
            sc.claude(l);
        } else {
            sc.codex(l);
        }
    }
    rows.sort_by(|a, b| a.t.cmp(&b.t).then(a.fi.cmp(&b.fi)).then(a.r.cmp(&b.r)).then_with(|| a.line.cmp(&b.line)));
    Some(rows.into_iter().map(|r| r.line).collect())
}

// ---------- which agent, its log ----------
pub(crate) struct Agent {
    pub tool: B,
    pub dir: B,
    pub log: B,
    note: B,
}
/// agent_guess, agent_log; None: bash's (omp, a Claude found another way)
pub(crate) fn agent(pid: &[u8], tool: B, dir: B) -> Option<Agent> {
    let mut tool = if tool.is_empty() { crate::hooks::guess_tool(pid) } else { tool };
    match tool.as_slice() {
        b"claude-code" => tool = b"claude".to_vec(),
        b"pi" => tool = b"omp".to_vec(),
        _ => {}
    }
    let dir = if dir.is_empty() { sh::proc_cwd(pid) } else { dir };
    let (mut log, mut note) = (B::new(), B::new());
    match tool.as_slice() {
        b"claude" => {
            #[cfg(unix)]
            {
                log = claude_where(pid, &dir)?;
            }
            #[cfg(windows)]
            {
                // (kit.ps1's Claude-Where: the daemon's roster, its folder's newest since it started, a folder past ASCII)
                log = crate::hooks::claude_where(pid, &dir).map(|w| w.2).unwrap_or_default();
            }
            if log.is_empty() {
                note = "找不到這個 Claude 的對話紀錄（~/.claude/projects）".as_bytes().to_vec();
            }
        }
        b"codex" => match crate::hooks::codex_rollout(&dir, pid) {
            Some(f) => log = sh::pb(&f),
            None => note = "找不到這個資料夾的 Codex 對話紀錄（~/.codex/sessions）".as_bytes().to_vec(),
        },
        #[cfg(unix)]
        b"omp" => return None,
        #[cfg(windows)]
        b"omp" => match crate::open::omp_session(&sh::p(&crate::ctx_detail::omp_home()), pid, &dir, crate::Kit::from_env().now as i64).filter(|f| f.is_file()) {
            Some(f) => log = sh::pb(&f),
            None => note = "找不到這個 omp 的 session（~/.omp/agent/sessions）".as_bytes().to_vec(),
        },
        b"" => note = "看不出是哪種 agent（用 --tool claude|codex|omp 指定）".as_bytes().to_vec(),
        _ => note = cat(&["不認得這種 agent：".as_bytes(), &tool, "（只認得 claude、codex、omp）".as_bytes()]),
    }
    Some(Agent { tool, dir, log, note })
}
#[cfg(unix)]
fn mangle(cwd: &[u8]) -> Option<B> {
    cwd.is_ascii().then(|| cwd.iter().map(|&c| if c.is_ascii_alphanumeric() { c } else { b'-' }).collect())
}
/// claude_where PID DIR : its transcript (empty: none); None: bash's way (the daemon's roster, the folder's newest)
#[cfg(unix)]
fn claude_where(pid: &[u8], dir: &[u8]) -> Option<B> {
    let cd = crate::hooks::claude_dir();
    let cdb = sh::pb(&cd);
    let conf = crate::Kit::from_env().conf;
    let (mut sid, mut cwd, mut tp) = (B::new(), B::new(), B::new());
    if let Ok(j) = std::fs::read(conf.join("ctx").join(format!("claude-{}.json", sh::s(pid)))) {
        let j = crate::hooks::chomp(j);
        sid = crate::hooks::str_of(b"session", &j);
        cwd = crate::hooks::unjs(&crate::hooks::str_of(b"cwd", &j));
        tp = crate::hooks::unjs(&crate::hooks::str_of(b"transcript", &j));
    }
    if sid.is_empty() {
        if let Ok(j) = std::fs::read(cd.join("sessions").join(format!("{}.json", sh::s(pid)))) {
            let j = crate::hooks::chomp(j);
            sid = crate::hooks::str_of(b"sessionId", &j);
            cwd = crate::hooks::unjs(&crate::hooks::str_of(b"cwd", &j));
        }
    }
    if sid.is_empty() && cd.join("daemon/roster.json").is_file() {
        return None;
    }
    if cwd.is_empty() {
        cwd = dir.to_vec();
    }
    if sid.is_empty() && !cwd.is_empty() && cd.join("projects").join(sh::s(&mangle(&cwd)?)).is_dir() {
        return None; // (the newest transcript of its folder: find -mmin, ls -t)
    }
    if sid.is_empty() || !sid.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-') {
        return Some(B::new());
    }
    let pre = cat(&[&cdb, b"/projects/"]);
    if !(tp.starts_with(&pre) && tp.ends_with(b".jsonl") && sh::p(&tp).is_file()) {
        tp = B::new();
    }
    if tp.is_empty() {
        tp = cat(&[&pre, &mangle(&cwd)?, b"/", &sid, b".jsonl"]);
    }
    if !sh::p(&tp).is_file() {
        tp = B::new();
    }
    Some(tp)
}

/// files_git DIR : "git TAB path" for what git status shows (a rename: its new name); None: bash's (a new line in a name)
fn files_git(dir: &[u8]) -> Option<Vec<B>> {
    if dir.is_empty() || !sh::p(dir).is_dir() {
        return Some(Vec::new());
    }
    let Some(g) = sh::in_path("git") else { return Some(Vec::new()) };
    if crate::gen::clt_stub_pub(&sh::pb(&g)) {
        return Some(Vec::new());
    }
    let run = |a: &[&str]| -> Option<B> {
        let o = std::process::Command::new(&g).arg("-C").arg(sh::p(dir)).args(a).env("GIT_OPTIONAL_LOCKS", "0").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()?;
        o.status.success().then_some(o.stdout)
    };
    let Some(top) = run(&["rev-parse", "--show-toplevel"]).map(crate::hooks::chomp).filter(|t| !t.is_empty()) else { return Some(Vec::new()) };
    if top.contains(&b'\n') && !cfg!(windows) {
        return None;
    }
    let st = run(&["status", "--porcelain", "-z", "--ignore-submodules=all"]).unwrap_or_default();
    let mut v = Vec::new();
    let mut skip = false;
    let recs: Vec<&[u8]> = st.split(|&c| c == 0).collect();
    let n = if st.ends_with(&[0]) { recs.len() - 1 } else { recs.len() };
    for r in &recs[..n] {
        if r.contains(&b'\n') && !cfg!(windows) {
            return None; // (kit.ps1 takes the name as git gives it)
        }
        if skip {
            skip = false;
            continue;
        }
        if r.len() > 3 {
            if r[..2].iter().any(|&c| c == b'R' || c == b'C') {
                skip = true;
            }
            v.push(cat(&[b"git\t", &top, b"/", &r[3..]]));
        }
    }
    Some(v)
}

/// FILES_PICK's abs, key
fn abs(p: &[u8], dir: &[u8], home: &[u8]) -> B {
    let mut p = p.to_vec();
    if p.starts_with(b"~/") && !home.is_empty() {
        p = cat(&[home, &p[1..]]);
    }
    let drive = |p: &[u8]| p.len() >= 3 && p[0].is_ascii_alphabetic() && p[1] == b':' && (p[2] == b'\\' || p[2] == b'/');
    if !p.starts_with(b"/") && !drive(&p) && !p.starts_with(b"\\\\") {
        if dir.is_empty() {
            return B::new();
        }
        while p.starts_with(b"./") {
            p.drain(..2);
        }
        let mut d = dir.to_vec();
        while d.last().is_some_and(|&c| c == b'/' || c == b'\\') {
            d.pop();
        }
        p = cat(&[&d, b"/", &p]);
    }
    if drive(&p) || p.starts_with(b"\\\\") {
        p = p.into_iter().map(|c| if c == b'\\' { b'/' } else { c }).collect();
    }
    while let Some(i) = idx(&p, b"/./") {
        p.drain(i + 1..i + 3);
    }
    p
}
fn key(p: &[u8]) -> B {
    if (p.len() >= 3 && p[0].is_ascii_alphabetic() && p[1] == b':' && p[2] == b'/') || p.starts_with(b"//") {
        p.to_ascii_lowercase()
    } else {
        p.to_vec()
    }
}

fn die(json: bool, code: &str, m: &[u8]) -> i32 {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
    if json {
        put(false, &cat(&[b"{\"error\": {\"code\": ", &json_s(code.as_bytes()), b", \"message\": ", &json_s(m), b"}}\n"]));
    }
    1
}
fn warn(m: &[u8]) {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
}
/// the words both take: --pid PID [--tool T] [--dir D] [--json] (files: [--git] too); Err: its exit (usage said)
fn args(a: &[B], git_ok: bool, use_: &str) -> Result<(B, B, B, bool, bool), i32> {
    let json = a.iter().any(|x| x == b"--json");
    sh::json_out(json);
    let (mut pid, mut tool, mut dir, mut git) = (B::new(), B::new(), B::new(), false);
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--pid" | b"--tool" | b"--dir" => {
                if i + 1 >= a.len() {
                    return Err(die(json, "usage", use_.as_bytes()));
                }
                let v = a[i + 1].clone();
                match a[i].as_slice() {
                    b"--pid" => pid = v,
                    b"--tool" => tool = v,
                    _ => dir = v,
                }
                i += 2;
            }
            b"--git" if git_ok => {
                git = true;
                i += 1;
            }
            b"--json" => i += 1,
            _ => return Err(die(json, "usage", use_.as_bytes())),
        }
    }
    if !sh::digits(&pid) {
        return Err(die(json, "usage", use_.as_bytes()));
    }
    Ok((pid, tool, dir, git, json))
}

/// kit files --pid PID [--tool claude|codex|omp] [--dir DIR] [--git] [--json]
pub fn files_main(a: &[B]) -> i32 {
    let (pid, tool, dir, git, json) = match args(a, true, "用法：kit files --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--git] [--json]") {
        Ok(x) => x,
        Err(c) => return c,
    };
    let Some(ag) = agent(&pid, tool, dir) else { return fallback("files-other") };
    let Some(rows) = files_rows(&ag.tool, &sh::p(&ag.log), false, &[]) else { return fallback("files-other") };
    let gits = if git {
        match files_git(&ag.dir) {
            Some(v) => v,
            None => return fallback("files-other"),
        }
    } else {
        Vec::new()
    };
    // FILES_PICK: the rows (cut -f 1,4-) -> F lines, then the turns newest first with their files
    let home = env("HOME");
    let (mut cur, mut top) = (0i64, 0i64);
    let mut at: std::collections::HashMap<i64, (B, B)> = std::collections::HashMap::new();
    let mut fr: Vec<(B, B, i64)> = Vec::new(); // tag, path, turn
    for l in &rows {
        let f: Vec<&[u8]> = l.splitn(7, |&c| c == b'\t').collect();
        if f.len() >= 5 && f[4] == b"turn" {
            let n: i64 = sh::s(f[3]).parse().unwrap_or(0);
            cur = n;
            top = top.max(n);
            at.insert(n, (f.get(5).unwrap_or(&&b""[..]).to_vec(), f.get(6).unwrap_or(&&b""[..]).to_vec()));
            continue;
        }
        let rest: Vec<&[u8]> = l.splitn(6, |&c| c == b'\t').collect();
        let tu = if f[3] == b"-" { cur } else { sh::s(f[3]).parse().unwrap_or(0) };
        fr.push((rest[4].to_vec(), rest.get(5).unwrap_or(&&b""[..]).to_vec(), tu));
    }
    let mut picked: Vec<(u8, B, B)> = Vec::new(); // F / T / P
    let mut seen: Vec<B> = Vec::new();
    let mut pick = |g: &[u8], p: &[u8], picked: &mut Vec<(u8, B, B)>| {
        let p = abs(p, &ag.dir, &home);
        if p.is_empty() {
            return;
        }
        let k = key(&p);
        if seen.contains(&k) {
            return;
        }
        seen.push(k);
        picked.push((b'F', g.to_vec(), p));
    };
    for (g, p, _) in fr.iter().rev() {
        pick(g, p, &mut picked);
    }
    for g in &gits {
        pick(b"git", &g[4..], &mut picked);
    }
    let mut tl: std::collections::BTreeMap<i64, Vec<(B, B)>> = std::collections::BTreeMap::new();
    let mut ts: std::collections::HashSet<(i64, B)> = std::collections::HashSet::new();
    for (g, p, tu) in fr.iter().rev() {
        let p = abs(p, &ag.dir, &home);
        if p.is_empty() || !ts.insert((*tu, key(&p))) {
            continue;
        }
        tl.entry(*tu).or_default().push((g.clone(), p));
    }
    for (u, fs) in tl.iter().rev() {
        if *u > top || *u < 0 {
            continue;
        }
        let (a, x) = at.get(u).cloned().unwrap_or_default();
        picked.push((b'T', u.to_string().into_bytes(), cat(&[&a, b"\t", &x])));
        for (g, p) in fs {
            picked.push((b'P', g.clone(), p.clone()));
        }
    }
    // cmd_files: the newest 200, 30 turns of 50 files each
    let (mut n, mut tn, mut tf) = (0usize, 0usize, 0usize);
    let (mut out, mut human, mut turns, mut th, mut tlist) = (B::new(), B::new(), B::new(), B::new(), B::new());
    let turn_end = |turns: &mut B, th: &B, tlist: &mut B, tn: &mut usize| {
        if !tlist.is_empty() {
            if !turns.is_empty() {
                turns.extend_from_slice(b", ");
            }
            turns.extend_from_slice(&cat(&[th, tlist, b"]}"]));
            *tn += 1;
        }
        tlist.clear();
    };
    for (k, g, p) in &picked {
        match k {
            b'F' if n >= 200 => continue,
            b'T' => {
                turn_end(&mut turns, &th, &mut tlist, &mut tn);
                if tn >= 30 {
                    break;
                }
                let (a, x) = p.split_at(p.iter().position(|&c| c == b'\t').unwrap_or(p.len()));
                th = cat(&[b"{\"n\": ", g, b", \"at\": \"", a, b"\", \"text\": \"", x.get(1..).unwrap_or(b""), b"\", \"files\": ["]);
                tf = 0;
                continue;
            }
            b'P' if tf >= 50 => continue,
            _ => {}
        }
        if p.is_empty() {
            continue;
        }
        let e = if sh::p(p).is_file() {
            true
        } else {
            if matches!(g.as_slice(), b"read" | b"git") {
                continue;
            }
            false
        };
        let ent = cat(&[b"{\"path\": ", &json_s(p), b", \"tag\": \"", g, b"\", \"exists\": ", if e { b"true" } else { b"false" }, b"}"]);
        if *k == b'P' {
            tf += 1;
            if !tlist.is_empty() {
                tlist.extend_from_slice(b", ");
            }
            tlist.extend_from_slice(&ent);
            continue;
        }
        n += 1;
        if !out.is_empty() {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(&ent);
        human.extend_from_slice(&cat(&[p, b"  ", g, if e { b"" } else { "（已經不在）".as_bytes() }, b"\n"]));
    }
    turn_end(&mut turns, &th, &mut tlist, &mut tn);
    if json {
        let note = if ag.note.is_empty() { B::new() } else { cat(&[b", \"note\": ", &json_s(&ag.note)]) };
        put(false, &cat(&[b"{\"tool\": ", &json_s(&ag.tool), b", \"log\": ", &json_s(&ag.log), b", \"dir\": ", &json_s(&ag.dir), b", \"files\": [", &out, b"], \"turns\": [", &turns, b"]", &note, b"}\n"]));
    } else {
        if !ag.note.is_empty() {
            warn(&ag.note);
        }
        if human.is_empty() {
            warn("沒有看到讀過或改過的檔案".as_bytes());
        } else {
            put(false, &human);
        }
    }
    0
}

/// used_plugin NAME : the kit plugin (in any source) whose skills/ has a skill NAME; Err: bash's (its sources' errors said)
fn used_plugin(n: &[u8]) -> Result<B, ()> {
    let mut ck = Ck::from_env();
    let ds = ck.src_dirs_pub();
    if cfg!(windows) {
        // (kit.ps1's Src-Dirs: what it has to say about a source said, the others looked in)
        put(true, &ck.err);
        ck.err.clear();
    }
    let ds = match ds {
        Ok(d) => d,
        Err(_) if cfg!(windows) => return Ok(B::new()),
        Err(_) => return Err(()),
    };
    if !ck.err.is_empty() {
        return Err(());
    }
    for d in ds {
        for p in glob(&d, "plugins", "", "") {
            if sh::p(&cat(&[&p, b"/skills/", n])).is_dir() {
                return Ok(p[p.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..].to_vec());
            }
        }
    }
    Ok(B::new())
}

/// kit used --pid PID [--tool claude|codex|omp] [--dir DIR] [--json]
pub fn used_main(a: &[B]) -> i32 {
    let (pid, tool, dir, _, json) = match args(a, false, "用法：kit used --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--json]") {
        Ok(x) => x,
        Err(c) => return c,
    };
    let Some(ag) = agent(&pid, tool, dir) else { return fallback("files-other") };
    #[cfg(windows)]
    let mcps = if ag.tool == b"omp" { crate::ctx_detail::omp_mcp_names(&ag.dir) } else { Vec::new() };
    #[cfg(unix)]
    let mcps: Vec<B> = Vec::new();
    let Some(rows) = files_rows(&ag.tool, &sh::p(&ag.log), true, &mcps) else { return fallback("files-other") };
    // USED_SUM over the rows (cut -f 4-): the last turn, each skill and MCP server: count, last turn; the last used first
    let (mut cur, mut top) = (0i64, 0i64);
    let mut o: Vec<(B, B)> = Vec::new();
    let mut c: std::collections::HashMap<(B, B), (i64, i64, usize)> = std::collections::HashMap::new();
    let mut seq = 0;
    for l in &rows {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let (t1, t2, t3) = (f.get(3).copied().unwrap_or(b""), f.get(4).copied().unwrap_or(b""), f.get(5).copied().unwrap_or(b""));
        let num = |x: &[u8]| -> i64 { sh::s(x).parse().unwrap_or(0) };
        if t2 == b"turn" {
            cur = num(t1);
            top = top.max(cur);
            continue;
        }
        if t2 == b"skill" || t2 == b"mcp" {
            let k = (t2.to_vec(), t3.to_vec());
            let u = if t1 == b"-" { cur } else { num(t1) };
            if !c.contains_key(&k) {
                o.push(k.clone());
            }
            seq += 1;
            let e = c.entry(k).or_insert((0, 0, 0));
            e.0 += 1;
            if u >= e.1 {
                e.1 = u;
            }
            e.2 = seq;
        }
    }
    o.sort_by(|a, b| {
        let (x, y) = (c[a], c[b]);
        y.1.cmp(&x.1).then(y.2.cmp(&x.2))
    });
    let (mut sk, mut mc, mut human) = (B::new(), B::new(), B::new());
    for k in &o {
        let (n, u) = (c[k].0, c[k].1);
        let (cs, us) = (n.to_string(), u.to_string());
        if k.0 == b"skill" {
            let Ok(pl) = used_plugin(&k.1) else { return fallback("files-other") };
            let e = cat(&[
                b"{\"name\": ",
                &json_s(&k.1),
                b",",
                &if pl.is_empty() { B::new() } else { cat(&[b" \"plugin\": ", &json_s(&pl), b","]) },
                b" \"count\": ",
                cs.as_bytes(),
                b", \"turn\": ",
                us.as_bytes(),
                b"}",
            ]);
            if !sk.is_empty() {
                sk.extend_from_slice(b", ");
            }
            sk.extend_from_slice(&e);
            human.extend_from_slice(&cat(&[b"skill ", &k.1, &if pl.is_empty() { B::new() } else { cat(&["（外掛 ".as_bytes(), &pl, "）".as_bytes()]) }, b"  ", cs.as_bytes(), " 次，第 ".as_bytes(), us.as_bytes(), " 輪\n".as_bytes()]));
        } else {
            if !mc.is_empty() {
                mc.extend_from_slice(b", ");
            }
            mc.extend_from_slice(&cat(&[b"{\"name\": ", &json_s(&k.1), b", \"count\": ", cs.as_bytes(), b", \"turn\": ", us.as_bytes(), b"}"]));
            human.extend_from_slice(&cat(&[b"MCP ", &k.1, b"  ", cs.as_bytes(), " 次，第 ".as_bytes(), us.as_bytes(), " 輪\n".as_bytes()]));
        }
    }
    if json {
        let note = if ag.note.is_empty() { B::new() } else { cat(&[b", \"note\": ", &json_s(&ag.note)]) };
        put(false, &cat(&[b"{\"tool\": ", &json_s(&ag.tool), b", \"log\": ", &json_s(&ag.log), b", \"dir\": ", &json_s(&ag.dir), b", \"turn\": ", top.to_string().as_bytes(), b", \"skills\": [", &sk, b"], \"mcp\": [", &mc, b"]", &note, b"}\n"]));
    } else {
        if !ag.note.is_empty() {
            warn(&ag.note);
        }
        if human.is_empty() {
            warn("這次對話還沒用到 skill 或 MCP".as_bytes());
        } else {
            put(false, &human);
        }
    }
    0
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn awk_bits() {
        assert_eq!(strv(br#"{"a":"x\"y","name":"Read"}"#, b"a"), br#"x\"y"#);
        assert_eq!(unesc(br#"a\\b\"c\/d\ne"#), b"a\\b\"c/d e");
        assert_eq!(tsnorm(b"2026-11-13T02:00:00.000+08:00"), b"2026-11-12T18:00:00Z");
        assert_eq!(tsnorm(b"2026-01-01T00:30:00-0100"), b"2026-01-01T01:30:00Z");
        assert_eq!(tsnorm(b"2026-11-13T01:00:00.500Z"), b"2026-11-13T01:00:00Z");
        assert_eq!(tsnorm(b"t"), b"");
        assert_eq!(ttext(br#"<system-reminder>\nx\n</system-reminder>\n  a  b"#).unwrap(), b"a b");
        assert!(ttext(b"<command-name>/x").is_none());
        assert_eq!(ttext(br#"<hc from=\"pc\">ok</hc>"#).unwrap(), "hc pc：ok".as_bytes());
        let b = jblocks(br#"[{"type":"text","text":"look"},{"id":"s1","input":{"file_path":"/b"},"name":"Read","type":"tool_use"}]"#);
        assert_eq!(b.len(), 2);
        assert_eq!(field(&b[1].1, b"name"), b"Read");
        assert_eq!(field(&b[1].1, b"type"), b"tool_use");
        assert_eq!(skill_reads(b"cat /h/skills/pt-review/SKILL.md; x\\\\skills\\\\a\\\\SKILL.md"), vec![b"pt-review".to_vec()]);
        assert_eq!(mcp_names(br#""type":"tool_use","id":"x","name":"mcp__plugin_kit-mcp-ab12_srv__go""#), vec![b"srv".to_vec()]);
        assert_eq!(abs(b"./sub/./c.txt", b"/p/", b"/h"), b"/p/sub/c.txt");
        assert_eq!(abs(b"C:\\Work\\X.txt", b"", b""), b"C:/Work/X.txt");
    }
    #[test]
    fn omp_bits() {
        assert_eq!(omp_skill(b"/h/.omp/skills/pt-review/SKILL.md:1-20"), Some(b"pt-review".to_vec()));
        assert_eq!(omp_skill(b"C:\\h\\skills\\a\\SKILL.md"), Some(b"a".to_vec()));
        assert_eq!(omp_skill(b"/h/skills/a/SKILL.md.bak"), None);
        let m = vec![b"kit".to_vec(), b"kit-ping".to_vec()];
        assert_eq!(omp_mcp(b"kit_ping_go", &m), b"kit-ping");
        assert_eq!(omp_mcp(b"other_srv_go", &m), b"other_srv");
        assert_eq!(hashlines(br"[a.txt#ab12]\nx\n[b/c.txt#Z9]\ny"), vec![b"a.txt".to_vec(), b"b/c.txt".to_vec()]);
    }
}
