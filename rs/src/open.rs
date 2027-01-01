//! kit agents --open --json (#291): this machine's open agents, who waits for you and what still runs: the bytes of unix/kit's
//! open_json (Herdr's Kit panel's agents.js waitingNow and said.js busyOf, for a screen without the panel: the phone). What each
//! agent said: Claude Code's reply hook files, omp's session, Codex's rollouts; what still runs: ps, their own files.

use crate::llm::Llm;
use crate::sh::{self, json_s, lines, B};
use std::path::{Path, PathBuf};

const LONG: i64 = 600000; // OPEN_LONG: waiting this long is hot

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    sh::p(b)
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

// ---------- OPEN_AWK (LC_ALL=C: bytes) ----------
fn clen(b: u8) -> usize {
    if b < 0x80 { 1 } else if b < 0xe0 { 2 } else if b < 0xf0 { 3 } else { 4 }
}
/// squash : runs of [ \t\r\n\f\v] one space, none at the ends
fn squash(s: &[u8]) -> B {
    let mut o = B::new();
    let mut sp = false;
    for &c in s {
        if matches!(c, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x0b) {
            sp = true;
        } else {
            if sp {
                o.push(b' ');
            }
            sp = false;
            o.push(c);
        }
    }
    if sp {
        o.push(b' ');
    }
    let st = usize::from(o.first() == Some(&b' '));
    let mut o = o[st..].to_vec();
    if o.last() == Some(&b' ') {
        o.pop();
    }
    o
}
/// ucut S N : at most N characters (squashed), a longer one its first N-1 and …
fn ucut(s: &[u8], n: usize) -> B {
    let s = squash(s);
    let (mut i, mut k, mut m) = (0, 0, 0);
    while i < s.len() {
        k += 1;
        if k == n {
            m = i;
        }
        i += clen(s[i]);
    }
    if k <= n { s } else { cat(&[&s[..m], "…".as_bytes()]) }
}
/// uhead S N : its first N characters
fn uhead(s: &[u8], n: usize) -> B {
    let (mut i, mut k) = (0, 0);
    while i < s.len() && k < n {
        i += clen(s[i]);
        k += 1;
    }
    s[..i.min(s.len())].to_vec()
}
fn hex(h: &[u8]) -> i64 {
    let mut v = 0i64;
    for i in 0..4 {
        let d = h.get(i).map(|c| c.to_ascii_lowercase()).and_then(|c| b"0123456789abcdef".iter().position(|&x| x == c)).map_or(-1, |p| p as i64);
        v = v * 16 + d;
    }
    v
}
fn uchr(n: i64) -> B {
    if n < 1 {
        B::new()
    } else if n < 128 {
        vec![n as u8]
    } else if n < 2048 {
        vec![(192 + n / 64) as u8, (128 + n % 64) as u8]
    } else {
        vec![(224 + n / 4096) as u8, (128 + (n / 64) % 64) as u8, (128 + n % 64) as u8]
    }
}
/// jdec : a JSON string's text (its escapes undone)
fn jdec(s: &[u8]) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if c != b'\\' {
            o.push(c);
            i += 1;
            continue;
        }
        i += 1;
        match s.get(i) {
            Some(b'n') => o.push(b'\n'),
            Some(b't') => o.push(b'\t'),
            Some(b'r') => o.push(b'\r'),
            Some(b'b' | b'f') => o.push(b' '),
            Some(b'u') => {
                o.extend_from_slice(&uchr(hex(&s[(i + 1).min(s.len())..(i + 5).min(s.len())])));
                i += 4;
            }
            Some(&x) => o.push(x),
            None => {}
        }
        i += 1;
    }
    o
}
fn any_of(s: &[u8], ws: &[&str]) -> bool {
    ws.iter().any(|w| has(s, w.as_bytes()))
}
/// later : words that say "tell me later", not a question now
fn later(x: &[u8]) -> bool {
    if any_of(x, &["之後", "以後", "隨時", "有需要", "有問題", "再跟我說", "再告訴我", "再回我"]) {
        return true;
    }
    let done = ["到了", "到貨", "來了", "收到", "好了", "弄好", "裝好", "做完", "完成"];
    let mut r = 0;
    loop {
        let Some((p, l)) = (r..x.len()).find_map(|p| done.iter().find(|w| x[p..].starts_with(w.as_bytes())).map(|w| (p, w.len()))) else { break };
        let mut w = &x[p + l..];
        r = p + 1;
        for _ in 0..=4 {
            if ["跟我說", "告訴我", "回我"].iter().any(|t| w.starts_with(t.as_bytes())) {
                return true;
            }
            if w.is_empty() {
                break;
            }
            let c = &w[..clen(w[0]).min(w.len())];
            if c == "，".as_bytes() || c == b"," {
                break;
            }
            w = &w[c.len()..];
        }
    }
    false
}
/// asks : a line of it asks you something (said.js asks)
fn asks(line: &[u8]) -> bool {
    // gsub(/(。|！|!|；|;|\n)+/, "\n"), then split on "\n": a run of them one cut
    let mut parts: Vec<B> = vec![B::new()];
    let seps: [&[u8]; 6] = ["。".as_bytes(), "！".as_bytes(), b"!", "；".as_bytes(), b";", b"\n"];
    let (mut i, mut run) = (0, false);
    while i < line.len() {
        if let Some(s) = seps.iter().find(|s| line[i..].starts_with(s)) {
            if !run {
                parts.push(B::new());
            }
            run = true;
            i += s.len();
            continue;
        }
        run = false;
        parts.last_mut().unwrap().push(line[i]);
        i += 1;
    }
    for p in &parts {
        if has(p, "？".as_bytes()) || has(p, b"?") {
            return true;
        }
        let st = p.iter().take_while(|&&c| c == b' ' || c == b'\t').count();
        let en = p.len() - p[st..].iter().rev().take_while(|&&c| c == b' ' || c == b'\t').count();
        let t = &p[st..en.max(st)];
        let hit = any_of(t, &["跟我說", "告訴我", "回我", "要不要", "你決定", "你選", "請確認", "請決定", "請選", "請你確認", "請你決定", "請你選"]) || t.ends_with("嗎".as_bytes());
        if hit && !later(p) {
            return true;
        }
    }
    false
}
fn open_line(t: &[u8]) -> B {
    uhead(&squash(t), 200)
}
/// iso T : an ISO time's milliseconds (UTC), 0 when not one
pub(crate) fn iso(t: &[u8]) -> i64 {
    let d = |i: usize, n: usize| t.get(i..i + n).filter(|x| x.iter().all(u8::is_ascii_digit)).map(|x| sh::s(x).parse::<i64>().unwrap_or(0));
    let shape = t.len() >= 19 && t[4] == b'-' && t[7] == b'-' && t[10] == b'T' && t[13] == b':' && t[16] == b':';
    let (Some(mut y), Some(m), Some(dd), Some(h), Some(mi), Some(se)) = (d(0, 4), d(5, 2), d(8, 2), d(11, 2), d(14, 2), d(17, 2)) else { return 0 };
    if !shape {
        return 0;
    }
    let mut ms = 0;
    if t.get(19) == Some(&b'.') {
        let f: B = t[20..].iter().take_while(|c| c.is_ascii_digit()).copied().collect();
        let f = cat(&[&f, b"000"]);
        ms = sh::s(&f[..3]).parse().unwrap_or(0);
    }
    if m <= 2 {
        y -= 1;
    }
    let e = y.div_euclid(400);
    let yoe = y - e * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + dd - 1;
    let days = e * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    ((days * 24 + h) * 60 + mi) * 60000 + se * 1000 + ms
}

/// the JSON strings in L after each PRE (its text up to the quote that ends it), in order: (their text, where each ended)
fn strs(l: &[u8], pre: &[u8], open: bool) -> Vec<(B, usize)> {
    let mut v = Vec::new();
    let mut i = 0;
    while let Some(j) = idx(&l[i..], pre) {
        let st = i + j + pre.len();
        let mut k = st;
        let mut end = None;
        while k < l.len() {
            match l[k] {
                b'"' => {
                    end = Some(k);
                    break;
                }
                b'\\' if k + 1 < l.len() => k += 2,
                b'\\' => break,
                _ => k += 1,
            }
        }
        match end {
            Some(e) => {
                v.push((l[st..e].to_vec(), e + 1));
                i = e + 1;
            }
            None if open => {
                v.push((l[st..k.min(l.len())].to_vec(), l.len()));
                break;
            }
            None => i = i + j + 1,
        }
    }
    v
}
/// OPEN_SAID_AWK over D : what that agent said last (whole: all of it; else the line that asks, else the last one, 200 at most)
fn said_of(d: &[u8], whole: bool) -> B {
    let mut last = B::new();
    let texts = |l: &[u8], pre: &[u8]| -> B { strs(l, pre, false).into_iter().map(|(x, _)| jdec(&x)).collect::<Vec<B>>().join(&b'\n') };
    for l in lines(d) {
        if has(l, br#""type":"event_msg""#) && has(l, br#""type":"task_complete""#) {
            if let Some((x, _)) = strs(l, br#""last_agent_message":""#, false).into_iter().next() {
                last = jdec(&x);
            }
            continue;
        }
        if has(l, br#""type":"response_item""#) {
            if has(l, br#""type":"message""#) && has(l, br#""role":"assistant""#) {
                let t = texts(l, br#""text":""#);
                if !t.is_empty() {
                    last = t;
                }
            }
            continue;
        }
        if has(l, br#""type":"progress""#) {
            continue;
        }
        if has(l, br#""type":"assistant""#) || (has(l, br#""type":"message""#) && has(l, br#""role":"assistant""#)) {
            let t = texts(l, br#""type":"text","text":""#);
            if !t.is_empty() {
                last = t;
            }
        }
    }
    if whole {
        return last;
    }
    let (mut pick, mut ask) = (B::new(), B::new());
    for l in last.split(|&c| c == b'\n') {
        let mut l = del(&del(l, b"**"), b"`");
        // sub(/^[ \t]*[#>*-]+[ \t]*/, "")
        let a = l.iter().take_while(|&&c| c == b' ' || c == b'\t').count();
        let b = l[a..].iter().take_while(|c| b"#>*-".contains(c)).count();
        if b > 0 {
            let c = l[a + b..].iter().take_while(|&&c| c == b' ' || c == b'\t').count();
            l = l[a + b + c..].to_vec();
        }
        // sub(/^[ \t]*[0-9]+[.)][ \t]+/, "")
        let a = l.iter().take_while(|&&c| c == b' ' || c == b'\t').count();
        let b = l[a..].iter().take_while(|c| c.is_ascii_digit()).count();
        if b > 0 && l.get(a + b).is_some_and(|c| *c == b'.' || *c == b')') {
            let c = l[a + b + 1..].iter().take_while(|&&c| c == b' ' || c == b'\t').count();
            if c > 0 {
                l = l[a + b + 1 + c..].to_vec();
            }
        }
        let a = l.iter().take_while(|c| matches!(c, b' ' | b'\t' | b'\r')).count();
        let e = l.len() - l[a..].iter().rev().take_while(|c| matches!(c, b' ' | b'\t' | b'\r')).count();
        let l = l[a..e.max(a)].to_vec();
        if l.is_empty() || l[0] == b'|' {
            continue;
        }
        if has(&l, "？".as_bytes()) || has(&l, b"?") {
            ask = l.clone();
        }
        pick = l;
    }
    ucut(if ask.is_empty() { &pick } else { &ask }, 200)
}
/// gsub(PAT, "") : PAT gone
fn del(s: &[u8], pat: &[u8]) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(pat) {
            i += pat.len();
        } else {
            o.push(s[i]);
            i += 1;
        }
    }
    o
}
/// open_said FILE... : what that agent said last (each file: its last 64 KiB, the first line then cut)
fn open_said(fs: &[B]) -> B {
    said(fs, false)
}
/// open_said (OPEN_WHOLE: all its last words; kit.ps1's Open-Said [-Whole])
pub(crate) fn said(fs: &[B], whole: bool) -> B {
    let mut d = B::new();
    for f in fs {
        let Ok(x) = crate::nf::read(bp(f)) else { continue };
        if !std::fs::metadata(bp(f)).is_ok_and(|m| m.is_file()) {
            continue;
        }
        if x.len() > 65536 {
            let t = &x[x.len() - 65536..];
            let i = t.iter().position(|&c| c == b'\n').map_or(t.len(), |i| i + 1);
            d.extend_from_slice(&t[i..]);
        } else {
            d.extend_from_slice(&x);
        }
        d.push(b'\n');
    }
    let mut o = said_of(&d, whole);
    if whole && cfg!(windows) {
        return o; // (kit.ps1's Open-Said -Whole: its last words as they are)
    }
    while o.last() == Some(&b'\n') {
        o.pop();
    }
    o
}

fn mtime(p: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}
fn mtime_s(p: &Path) -> i64 {
    mtime(p).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}
fn age_s(p: &Path) -> f64 {
    mtime(p).and_then(|t| t.elapsed().ok()).map_or(f64::MAX, |d| d.as_secs_f64())
}
/// find DIR -type f -name GLOB (a* or *b, *.jsonl; the files under it, not following links)
fn find_files(d: &Path, ok: &dyn Fn(&[u8]) -> bool, depth: Option<(usize, usize)>, lvl: usize, out: &mut Vec<PathBuf>) {
    let Ok(r) = crate::nf::read_dir(d) else { return };
    for e in r.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let p = e.path();
        if ft.is_dir() {
            if depth.is_none_or(|(_, mx)| lvl < mx) {
                find_files(&p, ok, depth, lvl + 1, out);
            }
        } else if ft.is_file() && depth.is_none_or(|(mn, _)| lvl >= mn) && ok(&e.file_name().into_encoded_bytes()) {
            out.push(p);
        }
    }
}
/// newest_files DIR NAME : changed in the last 7 days, newest first (ls -t), 40 at most
fn newest_files(d: &Path, ok: &dyn Fn(&[u8]) -> bool) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if d.is_dir() {
        find_files(d, ok, None, 1, &mut v);
    }
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = v.into_iter().filter(|p| age_s(p) < 7.0 * 86400.0).filter_map(|p| mtime(&p).map(|t| (t, p))).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.into_iter().take(40).map(|x| x.1).collect()
}
fn head_n(p: &Path, n: usize) -> B {
    use std::io::Read;
    let mut b = vec![0u8; 65536];
    let Ok(mut f) = crate::nf::File::open(p) else { return B::new() };
    let k = f.read(&mut b).unwrap_or(0);
    let b = &b[..k];
    let mut c = 0;
    for (i, &x) in b.iter().enumerate() {
        if x == b'\n' {
            c += 1;
            if c == n {
                return b[..=i].to_vec();
            }
        }
    }
    b.to_vec()
}
fn tail_c(p: &Path, n: u64) -> B {
    use std::io::{Read, Seek};
    let Ok(mut f) = crate::nf::File::open(p) else { return B::new() };
    let len = f.metadata().map_or(0, |m| m.len());
    let _ = f.seek(std::io::SeekFrom::Start(len.saturating_sub(n)));
    let mut b = B::new();
    let _ = f.read_to_end(&mut b);
    b
}
/// ps -o etime= -p PID as seconds
pub(crate) fn etime(pid: &[u8]) -> Option<i64> {
    let e: B = sh::cmd_out("ps", &["-o", "etime=", "-p", &sh::s(pid)])?.into_iter().filter(|c| !c.is_ascii_whitespace()).collect();
    if e.is_empty() {
        return None;
    }
    let p: Vec<i64> = e.split(|&c| c == b'-' || c == b':').map(|x| sh::s(x).parse().unwrap_or(0)).collect();
    Some(match p.len() { 4 => p[0] * 86400 + p[1] * 3600 + p[2] * 60 + p[3], 3 => p[0] * 3600 + p[1] * 60 + p[2], 2 => p[0] * 60 + p[1], _ => 0 })
}

/// open_bg PID TOOL : the newest background shell that process runs (Claude Code: sh -c of its shell-snapshots; Codex: <shell> -lc)
fn open_bg(pid: &[u8], codex: bool) -> B {
    let o = sh::cmd_out("ps", &["-A", "-ww", "-o", "ppid=,command="]).unwrap_or_default();
    for l in lines(&o) {
        let c = &l[l.iter().take_while(|&&c| c == b' ' || c == b'\t').count()..];
        let pp = &c[..c.iter().position(|&x| x == b' ' || x == b'\t').unwrap_or(c.len())];
        if pp != pid {
            continue;
        }
        let d = c.iter().take_while(|x| x.is_ascii_digit()).count();
        let w = c[d..].iter().take_while(|&&x| x == b' ' || x == b'\t').count();
        let c = if d > 0 && w > 0 { &c[d + w..] } else { c };
        let j: B;
        if codex {
            let sep = |i: usize| i == 0 || matches!(c[i - 1], b' ' | b'\t' | b'/');
            let lc = (0..c.len()).find_map(|i| {
                if !sep(i) {
                    return None;
                }
                let r = &c[i..];
                let pre = [&b"zsh"[..], b"bash", b"dash", b"ksh", b"fish", b"sh"].into_iter().find(|p| r.starts_with(p))?;
                let r = &r[pre.len()..];
                let a = r.iter().take_while(|&&x| x == b' ' || x == b'\t').count();
                if a == 0 || !r[a..].starts_with(b"-lc") {
                    return None;
                }
                let r = &r[a + 3..];
                let b = r.iter().take_while(|&&x| x == b' ' || x == b'\t').count();
                (b > 0).then(|| r[b..].to_vec())
            });
            j = match lc {
                Some(x) => x,
                None => {
                    let box_ = (0..c.len()).any(|i| {
                        sep(i) && [&b"sandbox-exec"[..], b"codex-linux-sandbox"].iter().any(|w| c[i..].starts_with(w) && c.get(i + w.len()).is_none_or(|x| *x == b' ' || *x == b'\t'))
                    });
                    if !box_ {
                        continue;
                    }
                    b"shell".to_vec()
                }
            };
        } else {
            let shc = (0..c.len()).any(|i| {
                if !(i == 0 || c[i - 1] == b'/') {
                    return false;
                }
                let r = &c[i..];
                let Some(pre) = [&b"zsh"[..], b"bash", b"sh"].into_iter().find(|p| r.starts_with(p)) else { return false };
                let r = &r[pre.len()..];
                let a = r.iter().take_while(|&&x| x == b' ' || x == b'\t').count();
                a > 0 && r[a..].starts_with(b"-c") && r.get(a + 2).is_some_and(|x| *x == b' ' || *x == b'\t')
            });
            if !has(c, b"shell-snapshots") || !shc {
                continue;
            }
            let mut x = b"shell".to_vec();
            if let Some(i) = idx(c, b"eval '") {
                let r = &c[i + 6..];
                if let Some(e) = idx(r, b"' < /dev/null") {
                    let mut y = r[..e].to_vec();
                    let q = b"'\"'\"'";
                    while let Some(k) = idx(&y, q) {
                        y = cat(&[&y[..k], b"'", &y[k + q.len()..]]);
                    }
                    x = y;
                }
            }
            j = x;
        }
        return ucut(&j, 60);
    }
    B::new()
}

/// omp_session PID DIR : the session its terminal points at, else the one it started, else the newest of that folder
pub(crate) fn omp_session(omp: &Path, pid: &[u8], dir: &[u8], now: i64) -> Option<PathBuf> {
    let tty: B = sh::cmd_out("ps", &["-o", "tty=", "-p", &sh::s(pid)]).unwrap_or_default().into_iter().filter(|&c| c != b' ' && c != b'\n').collect();
    let tty = tty.strip_prefix(b"/dev/").unwrap_or(&tty).iter().map(|&c| if c == b'/' { b'-' } else { c }).collect::<B>();
    let mut f = None;
    if !tty.is_empty() && tty != b"?" && tty != b"??" {
        let t = omp.join("terminal-sessions").join(bp(&tty));
        if t.is_file() {
            f = crate::nf::read(&t).ok().and_then(|d| lines(&d).nth(1).map(|l| l.to_vec())).filter(|x| !x.is_empty());
        }
    }
    if let Some(x) = &f {
        if std::fs::metadata(bp(x)).is_ok_and(|m| m.is_file()) {
            return Some(bp(x));
        }
    }
    if dir.is_empty() {
        return None;
    }
    let want = cat(&[b"\"cwd\":", &json_s(dir)]);
    let sess = |p: &Path| head_n(p, 3).split(|&c| c == b'\n').any(|l| has(l, br#""type":"session""#) && has(l, &want));
    if !pid.is_empty() {
        // omp_started: written since it started, named from a minute before its start to 5 minutes after
        if let Some(e) = etime(pid) {
            let s = now - e;
            let fmt = |t: i64| {
                let f = "+%Y-%m-%dT%H-%M-%S";
                sh::date(&["-u", "-r", &t.to_string(), f]).or_else(|| sh::date(&["-u", "-d", &format!("@{t}"), f])).map(|x| x.into_bytes())
            };
            let (t0, t1) = (fmt(s - 60), fmt(s + 300));
            if let (Some(t0), Some(t1)) = (t0, t1) {
                let mut v = Vec::new();
                find_files(&omp.join("sessions"), &|n| n.ends_with(b".jsonl"), None, 1, &mut v);
                let lim = ((now - s) / 60 + 2) as f64 * 60.0;
                let (mut best, mut bn): (Option<PathBuf>, B) = (None, B::new());
                for x in v.into_iter().filter(|p| age_s(p) < lim) {
                    let n = x.file_name().map(|n| n.as_encoded_bytes().to_vec()).unwrap_or_default();
                    let n = n[..n.len().min(19)].to_vec();
                    if n < t0 || n > t1 || (!bn.is_empty() && n >= bn) {
                        continue;
                    }
                    if sess(&x) {
                        best = Some(x);
                        bn = n;
                    }
                }
                if best.is_some() {
                    return best;
                }
            }
        }
    }
    newest_files(&omp.join("sessions"), &|n| n.ends_with(b".jsonl")).into_iter().find(|x| sess(x))
}

/// open_omp SESSION : (running sub-agents, its newest background job)
fn open_omp(s: &Path, now_ms: i64) -> (i64, B) {
    let ss = sh::pb(s);
    let d = bp(ss.strip_suffix(b".jsonl").unwrap_or(&ss));
    let mut run = 0;
    if d.is_dir() {
        let mut v = Vec::new();
        find_files(&d, &|n| n.ends_with(b".jsonl"), Some((1, 1)), 1, &mut v);
        for x in v.into_iter().filter(|p| age_s(p) < 1800.0).take(20) {
            let n = x.file_name().map(|n| n.as_encoded_bytes().to_vec()).unwrap_or_default();
            let n = &n[..n.len() - 6];
            let md = d.join(bp(&cat(&[n, b".md"])));
            let over = d.join(bp(&cat(&[n, b".tombstone"]))).exists() || has(&tail_c(&x, 4096), br#""customType":"session_exit""#) || (md.exists() && !(mtime(&x) > mtime(&md)));
            if !over {
                run += 1;
            }
        }
    }
    let data = crate::nf::read(s).unwrap_or_default();
    let pats: [&[u8]; 5] = [br#""toolName":"bash","startedAt""#, br#""async":{"state""#, br#""customType":"async-result""#, br#""op":"wait""#, b"proc://"];
    let ls: Vec<&[u8]> = lines(&data).filter(|l| pats.iter().any(|p| has(l, p))).collect();
    let ls = &ls[ls.len().saturating_sub(400)..];
    let mut ev: Vec<Vec<B>> = Vec::new();
    let mut cmd: std::collections::HashMap<B, B> = std::collections::HashMap::new();
    let q1 = |l: &[u8], pre: &[u8]| -> Option<B> {
        let i = idx(l, pre)?;
        let r = &l[i + pre.len()..];
        let e = r.iter().position(|&c| c == b'"')?;
        Some(r[..e].to_vec())
    };
    for l in ls {
        if has(l, br#""customType":"tool_execution_start""#) {
            if let Some(id) = q1(l, br#""toolCallId":""#) {
                if let Some(i) = idx(l, br#""command":""#) {
                    // "command":"([^"\\]|\\.)* : the longest
                    let mut k = i + 11;
                    while k < l.len() {
                        match l[k] {
                            b'"' => break,
                            b'\\' if k + 1 < l.len() => k += 2,
                            b'\\' => break,
                            _ => k += 1,
                        }
                    }
                    let m = &l[i..k.min(l.len())];
                    cmd.insert(id, crate::sh::office_cut(m, 220));
                }
            }
            continue;
        }
        if has(l, br#""async":{"state":""#) {
            let id = q1(l, br#""toolCallId":""#).unwrap_or_default();
            let ts = q1(l, br#""timestamp":""#).unwrap_or_default();
            let to = idx(l, br#""timeoutSeconds":"#).map(|i| l[i + 17..].iter().take_while(|c| c.is_ascii_digit()).copied().collect::<B>()).filter(|x| !x.is_empty()).unwrap_or_default();
            // "async":{"state":"[a-z]*","jobId":"[^"]*","type":"[a-z]*"
            let mut i = 0;
            while let Some(j) = idx(&l[i..], br#""async":{"state":""#) {
                let st = i + j + 18;
                let a = l[st..].iter().take_while(|c| c.is_ascii_lowercase()).count();
                let r = &l[st + a..];
                if let Some(r) = r.strip_prefix(br#"","jobId":""#) {
                    if let Some(b) = r.iter().position(|&c| c == b'"') {
                        if let Some(r2) = r[b..].strip_prefix(br#"","type":""#) {
                            let c = r2.iter().take_while(|c| c.is_ascii_lowercase()).count();
                            if r2.get(c) == Some(&b'"') {
                                ev.push(vec![b"start".to_vec(), r[..b].to_vec(), l[st..st + a].to_vec(), r2[..c].to_vec(), ts.clone(), to.clone(), cmd.get(&id).cloned().unwrap_or_default()]);
                                break;
                            }
                        }
                    }
                }
                i = i + j + 1;
            }
            continue;
        }
        // "(id|jobId)":"[^"]*","type":"[a-z]*","status":"[a-z]*"
        let mut i = 0;
        while i < l.len() {
            let Some((p, pl)) = (i..l.len()).find_map(|p| [&br#""id":""#[..], br#""jobId":""#].iter().find(|x| l[p..].starts_with(x)).map(|x| (p, x.len()))) else { break };
            let r = &l[p + pl..];
            let ok = (|| {
                let b = r.iter().position(|&c| c == b'"')?;
                let r2 = r[b..].strip_prefix(br#"","type":""#)?;
                let c = r2.iter().take_while(|c| c.is_ascii_lowercase()).count();
                let r3 = r2[c..].strip_prefix(br#"","status":""#)?;
                let s = r3.iter().take_while(|c| c.is_ascii_lowercase()).count();
                (r3.get(s) == Some(&b'"')).then(|| (r[..b].to_vec(), r3[..s].to_vec(), r3.as_ptr() as usize - l.as_ptr() as usize + s + 1))
            })();
            match ok {
                Some((id, st, e)) => {
                    ev.push(vec![b"end".to_vec(), id, st]);
                    i = e;
                }
                None => i = p + 1,
            }
        }
        let mut i = 0;
        while let Some(j) = idx(&l[i..], b"proc://") {
            let st = i + j + 7;
            let n = l[st..].iter().take_while(|&&c| c != b'"' && c != b'/').count();
            if l[st + n..].starts_with(b"/kill") {
                ev.push(vec![b"kill".to_vec(), l[st..st + n].to_vec()]);
                i = st + n + 5;
            } else {
                i = i + j + 1;
            }
        }
    }
    let mut u: std::collections::HashMap<B, (i64, B, i64)> = std::collections::HashMap::new();
    let mut k = 0;
    for e in ev {
        match e[0].as_slice() {
            b"start" if !e[1].is_empty() => {
                u.remove(&e[1]);
                if e[2] != b"running" || e[3] == b"task" {
                    continue;
                }
                let to: i64 = if e[5].is_empty() { 600 } else { let v: i64 = sh::s(&e[5]).parse().unwrap_or(0); if v > 0 { v } else { 21600 } };
                let mut at = iso(&e[4]);
                if at == 0 {
                    at = now_ms;
                }
                let c = &e[6];
                let mut b = B::new();
                if c.first() == Some(&b'"') {
                    let n = c[1..].iter().take_while(|x| x.is_ascii_alphanumeric() || **x == b'_').count();
                    if n > 0 && c[1 + n..].starts_with(b"\":\"") {
                        b = c[n + 4..].to_vec();
                        if b.last() == Some(&b'"') {
                            b.pop();
                        }
                        // sub(/\\u[0-9a-fA-F]?[0-9a-fA-F]?[0-9a-fA-F]?$/, "")
                        if let Some(p) = (b.len().saturating_sub(5)..b.len()).find(|&p| b[p..].starts_with(b"\\u") && b[p + 2..].iter().all(u8::is_ascii_hexdigit) && b.len() - p - 2 <= 3) {
                            b.truncate(p);
                        }
                        let bs = b.iter().rev().take_while(|&&x| x == b'\\').count();
                        if bs % 2 == 1 {
                            b.pop();
                        }
                        b = jdec(&b);
                        if let Some(p) = b.iter().position(|&x| x == b'\n') {
                            b.truncate(p);
                        }
                    }
                }
                let b = ucut(&b, 60);
                k += 1;
                u.insert(e[1].clone(), (at + to * 1000 + 60000, if b.is_empty() { e[1].clone() } else { b }, k));
            }
            b"end" if e.len() > 2 && !e[2].is_empty() && e[2] != b"running" => {
                u.remove(&e[1]);
            }
            b"kill" => {
                u.remove(&e[1]);
            }
            _ => {}
        }
    }
    let job = u.values().filter(|x| x.0 > now_ms).max_by_key(|x| x.2).map(|x| x.1.clone()).unwrap_or_default();
    (run, job)
}

/// open_codex PID DIR : its own threads' rollouts, and its running sub-agents (None: no sessions folder, or none of its own)
pub(crate) fn open_codex(cx: &Path, pid: &[u8], dir: &[u8], now: i64) -> (Vec<PathBuf>, i64) {
    let ses = cx.join("sessions");
    if !ses.is_dir() {
        return (Vec::new(), 0);
    }
    let roll = |x: &[u8]| {
        // /sessions/.*/rollout-[^/]*\.jsonl$
        let Some(i) = idx(x, b"/sessions/") else { return false };
        let n = x.rsplit(|&c| c == b'/').next().unwrap_or(b"");
        n.starts_with(b"rollout-") && n.ends_with(b".jsonl") && x.len() - n.len() > i + 10
    };
    let mut own: Vec<B> = Vec::new();
    if !pid.is_empty() && pid.iter().all(u8::is_ascii_digit) {
        let fd = PathBuf::from(format!("/proc/{}/fd", sh::s(pid)));
        let mut ls: Vec<B> = if fd.is_dir() {
            crate::nf::read_dir(&fd).into_iter().flatten().flatten().filter_map(|e| std::fs::read_link(e.path()).ok()).map(|p| sh::pb(&p)).collect()
        } else if let Some(l) = sh::in_path("lsof").map(|_| "lsof").or(Some("/usr/sbin/lsof").filter(|f| Path::new(f).is_file())) {
            // (a timer's PATH has no /usr/sbin)
            let o = sh::cmd_out(l, &["-n", "-P", "-b", "-w", "-a", "-p", &sh::s(pid), "-d", "^txt,^mem", "-Fn"]).unwrap_or_default();
            lines(&o).filter_map(|l| l.strip_prefix(b"n").map(|x| x.to_vec())).collect()
        } else {
            Vec::new()
        };
        ls.retain(|x| roll(x));
        ls.sort();
        ls.dedup();
        own = ls.into_iter().filter(|x| !has(&head_n(&bp(x), 1), br#""parent_thread_id""#)).collect();
    }
    if own.is_empty() && !dir.is_empty() {
        let want = cat(&[b"\"cwd\":", &json_s(dir)]);
        if let Some(x) = newest_files(&ses, &|n| n.starts_with(b"rollout-") && n.ends_with(b".jsonl")).into_iter().find(|x| {
            let h = head_n(x, 1);
            has(&h, &want) && !has(&h, br#""parent_thread_id""#)
        }) {
            own.push(sh::pb(&x));
        }
    }
    if own.is_empty() {
        return (Vec::new(), 0);
    }
    let id_of = |h: &[u8], k: &[u8]| -> B {
        let pre = cat(&[b"\"", k, b"\":\""]);
        idx(h, &pre).map(|i| h[i + pre.len()..].iter().take_while(|&&c| c != b'"').copied().collect()).unwrap_or_default()
    };
    let roots: Vec<B> = own.iter().map(|x| id_of(&head_n(&bp(x), 1), b"id")).filter(|x| !x.is_empty()).collect();
    let mut ds = Vec::new();
    find_dirs3(&ses, 1, &mut ds);
    let mut recs: Vec<(B, B, bool)> = Vec::new();
    let mut nfile = 0;
    'o: for d in ds.into_iter().filter(|d| age_s(d) < 2.0 * 86400.0) {
        let mut v = Vec::new();
        find_files(&d, &|n| n.starts_with(b"rollout-") && n.ends_with(b".jsonl"), None, 1, &mut v);
        for x in v.into_iter().filter(|p| age_s(p) < 1800.0) {
            nfile += 1;
            if nfile > 40 {
                break 'o;
            }
            let h = head_n(&x, 1);
            if !has(&h, br#""parent_thread_id":""#) {
                continue;
            }
            let t = tail_c(&x, 16384);
            let (mut s, mut e) = (0, 0);
            for (n, l) in lines(&t).enumerate() {
                if has(l, br#""type":"task_started""#) {
                    s = n + 1;
                }
                if has(l, br#""type":"task_complete""#) || has(l, br#""type":"turn_aborted""#) {
                    e = n + 1;
                }
            }
            let dflag = if e > s { 1 } else if s > 0 { 0 } else { -1 };
            let dn = dflag == 1 || (dflag == -1 && now - mtime_s(&x) > 600);
            recs.push((id_of(&h, b"id"), id_of(&h, b"parent_thread_id"), dn));
        }
    }
    let mut ok: std::collections::HashSet<B> = roots.iter().cloned().collect();
    loop {
        let mut g = false;
        for r in &recs {
            if !ok.contains(&r.0) && ok.contains(&r.1) {
                ok.insert(r.0.clone());
                g = true;
            }
        }
        if !g {
            break;
        }
    }
    let run = recs.iter().filter(|r| ok.contains(&r.0) && !roots.contains(&r.0) && !r.2).count() as i64;
    (own.into_iter().map(|x| bp(&x)).collect(), run)
}
/// find DIR -mindepth 3 -maxdepth 3 -type d
fn find_dirs3(d: &Path, lvl: usize, out: &mut Vec<PathBuf>) {
    for e in crate::nf::read_dir(d).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if lvl == 3 {
                out.push(e.path());
            } else {
                find_dirs3(&e.path(), lvl + 1, out);
            }
        }
    }
}

/// hc_terms, then hc_get of each: this machine's live terminals that run an agent (address, kit's tool, its status, pid, its
/// program's pid, folder, status state, status_ms, msg); no hc: none
pub(crate) fn hc_terms(shh: &sh::Sh) -> Vec<[B; 9]> {
    let mut terms: Vec<[B; 9]> = Vec::new();
    if shh.hc_path().is_some() {
        let (_, o, _) = shh.hc(&[b"ls", b"--json"]);
        let mut rows: std::collections::BTreeMap<i64, [B; 4]> = std::collections::BTreeMap::new();
        let mut views = std::collections::BTreeSet::new();
        for (p, v) in sh::leaves(&o) {
            if p.len() != 3 || p[0] != b"terminals" {
                continue;
            }
            // `hc attach <t>` in front: a window on another terminal, not an agent (#351)
            if p[2] == b"attach" {
                views.insert(crate::awk::num(&p[1]) as i64);
            }
            let j = match p[2].as_slice() { b"address" => 0, b"agent" => 1, b"state" => 2, b"status" => 3, _ => continue };
            rows.entry(crate::awk::num(&p[1]) as i64).or_default()[j] = crate::office::unq(&v);
        }
        for (i, r) in &rows {
            if r[0].is_empty() || r[0].contains(&b'/') || r[1].is_empty() || r[2] != b"live" || views.contains(i) {
                continue;
            }
            let Some(tool) = Llm::of_app(&r[1]) else { continue };
            let (_, g, _) = shh.hc(&[b"get", &r[0], b"--json"]);
            let (mut p, mut fp, mut fc, mut c, mut st, mut ms, mut rm, mut sm) = Default::default();
            let lv = sh::leaves(&g);
            if crate::relaunch::window(&lv) {
                continue;
            }
            for (kk, v) in lv {
                let kk = kk.join(&b'\t');
                match kk.as_slice() {
                    b"pid" => p = v,
                    b"foreground\tpid" => fp = v,
                    b"foreground\tcwd" => fc = crate::office::unq(&v),
                    b"cwd" => c = crate::office::unq(&v),
                    b"status\tstate" | b"status" => st = crate::office::unq(&v),
                    b"status_ms" => ms = v,
                    b"report\tmsg" => rm = crate::office::unq(&v),
                    b"status\tmsg" => sm = crate::office::unq(&v),
                    _ => {}
                }
            }
            let m: B = (if rm.is_empty() { sm } else { rm }).into_iter().map(|x| if matches!(x, b'\t' | b'\r' | b'\n') { b' ' } else { x }).collect();
            terms.push([r[0].clone(), tool.bytes().to_vec(), r[3].clone(), p, fp, if fc.is_empty() { c } else { fc }, st, ms, m]);
        }
    }
    terms
}

/// kit agents --open --json : the agents, as open_json prints them
pub fn open_json(ver: &[u8]) -> B {
    let k = crate::Kit::from_env();
    let shh = sh::Sh::new(k.conf.clone());
    let now_s = shh.now();
    let now = now_s * 1000;
    let home = env("HOME");
    let dir_or = |v: &str, d: B| { let x = env(v); if x.is_empty() { d } else { x } };
    let omp = bp(&dir_or("PI_CODING_AGENT_DIR", cat(&[&home, b"/.omp/agent"])));
    let cx = bp(&dir_or("CODEX_HOME", cat(&[&home, b"/.codex"])));
    let terms = hc_terms(&shh);
    // each kit pending's terminal: the one whose process (or its program's) is the agent's or above it, one in its folder first
    let mut pend: Vec<(B, i64, B)> = Vec::new();
    for it in crate::pending::read_all(&k.conf.join("notes/pending")) {
        let up = cat(&[b" ", &it.pid, b" ", &it.up, b" "]);
        let inup = |x: &B| !x.is_empty() && has(&up, &cat(&[b" ", x, b" "]));
        let mut who: Option<&B> = None;
        for t in &terms {
            if inup(&t[3]) || inup(&t[4]) {
                if t[5] == it.dir {
                    who = Some(&t[0]);
                    break;
                }
                if who.is_none() {
                    who = Some(&t[0]);
                }
            }
        }
        if let Some(w) = who {
            pend.push((w.clone(), (crate::awk::num(&it.at) as i64) * 1000, it.what.clone()));
        }
    }
    let mut o = cat(&[b"{\"kit\": ", &json_s(ver), b", \"agents\": ["]);
    let mut first = true;
    for [a, tool, st0, pid, fp, cwd, hst, ms, msg] in &terms {
        let st = if st0.is_empty() { hst.clone() } else { st0.clone() };
        let ms: i64 = if !ms.is_empty() && ms.iter().all(u8::is_ascii_digit) { sh::s(ms).parse().unwrap_or(0) } else { 0 };
        let (mut said, mut sat, mut run, mut job) = (B::new(), 0i64, 0i64, B::new());
        let fpid = if fp.is_empty() { pid } else { fp };
        match Llm::of(tool) {
            Some(Llm::Claude) => {
                let x = PathBuf::from(sh::s(&home)).join(".cache/nvim-jay/said").join(bp(a));
                if x.is_file() {
                    let b = crate::nf::read(&x).unwrap_or_default();
                    let b = cat(&[lines(&b).collect::<Vec<_>>().join(&b'\n').as_slice(), b"\n"]);
                    let t = strs(&b, br#""text":""#, false).into_iter().next().map(|(x, _)| ucut(&jdec(&x), 200)).unwrap_or_default();
                    // match(b, /"at":[0-9.]+/)
                    let mut at = None;
                    let mut i = 0;
                    while let Some(j) = idx(&b[i..], b"\"at\":") {
                        let r: B = b[i + j + 5..].iter().take_while(|c| c.is_ascii_digit() || **c == b'.').copied().collect();
                        if !r.is_empty() {
                            at = Some(crate::awk::num(&r));
                            break;
                        }
                        i += j + 1;
                    }
                    if let Some(at) = at.filter(|v| *v > 0.0 && !t.is_empty()) {
                        let line = cat(&[format!("{at:.0}").as_bytes(), b"\t", &t]);
                        let mut line = line;
                        while line.last() == Some(&b'\n') {
                            line.pop();
                        }
                        let i = line.iter().position(|&c| c == b'\t').unwrap_or(line.len());
                        sat = sh::s(&line[..i]).parse().unwrap_or(0);
                        said = line.get(i + 1..).map(|x| x.to_vec()).unwrap_or_default();
                        if said.is_empty() {
                            sat = 0;
                        }
                    }
                }
                let x = PathBuf::from(sh::s(&home)).join(".cache/nvim-jay/subs").join(bp(a));
                if x.is_file() {
                    let (mut at, mut n) = (0f64, 0i64);
                    let (mut id, mut dn): (std::collections::HashSet<i64>, std::collections::HashSet<i64>) = Default::default();
                    for (kk, v) in sh::leaves(&crate::nf::read(&x).unwrap_or_default()) {
                        if kk.len() == 1 && kk[0] == b"at" {
                            at = crate::awk::num(&v);
                        } else if kk.len() == 3 && kk[0] == b"list" {
                            let i = crate::awk::num(&kk[1]) as i64;
                            n = n.max(i);
                            if kk[2] == b"id" && v.first() == Some(&b'"') {
                                id.insert(i);
                            }
                            if kk[2] == b"done" && v == b"true" {
                                dn.insert(i);
                            }
                        }
                    }
                    run = 0;
                    if !(at <= 0.0 || now as f64 - at > 1800000.0) {
                        let mut kq = 0;
                        for i in 0..=n {
                            if id.contains(&i) {
                                kq += 1;
                                if kq <= 12 && !dn.contains(&i) {
                                    run += 1;
                                }
                            }
                        }
                    }
                }
                if st == b"done" {
                    job = open_bg(fpid, false);
                }
            }
            Some(Llm::Omp) => {
                if let Some(x) = omp_session(&omp, fpid, cwd, now_s).filter(|x| x.is_file()) {
                    let (r, j) = open_omp(&x, now);
                    run = r;
                    job = j;
                    if st == b"done" || st == b"idle" {
                        said = open_said(&[sh::pb(&x)]);
                        sat = mtime_s(&x) * 1000;
                    }
                }
            }
            Some(Llm::Codex) | None => {
                let (fs, r) = open_codex(&cx, fp, cwd, now_s);
                run = r;
                if !fs.is_empty() && (st == b"done" || st == b"idle") {
                    said = open_said(&fs.iter().map(|p| sh::pb(p)).collect::<Vec<_>>());
                    sat = fs.iter().map(|p| mtime_s(p)).max().unwrap_or(0) * 1000;
                }
                if st == b"done" {
                    job = open_bg(fpid, true);
                }
            }
        }
        // agents.js waitingNow
        let (mut ws, mut wh, mut wy): (Option<i64>, bool, B) = (None, false, B::new());
        if st == b"blocked" && ms > 0 && now - ms >= LONG {
            ws = Some(ms);
            wh = true;
            wy = "在等你允許或回答它（畫面上的提問）".as_bytes().to_vec();
        }
        if st == b"done" && job.is_empty() {
            let mut t = msg.clone();
            if !said.is_empty() && (ms == 0 || sat >= ms - 120000) {
                t = said.clone();
            }
            if asks(&t) {
                ws = Some(ms);
                wh = ms > 0 && now - ms >= LONG;
                wy = open_line(&t);
            }
        }
        if st == b"idle" && !said.is_empty() && asks(&said) {
            let w = if sat > 0 { sat } else { ms };
            ws = Some(w);
            wh = w > 0 && now - w >= LONG;
            wy = open_line(&said);
        }
        for (who, x, t) in &pend {
            if who != a {
                continue;
            }
            if *x > 0 && now - x >= LONG {
                wh = true;
            }
            ws = Some(*x);
            let t = open_line(t);
            if !t.is_empty() {
                wy = t;
            }
        }
        if !first {
            o.extend_from_slice(b", ");
        }
        first = false;
        o.extend_from_slice(&cat(&[b"{\"address\": ", &json_s(a), b", \"tool\": ", &json_s(tool), b", \"waiting\": "]));
        match ws {
            Some(w) => o.extend_from_slice(&cat(&[b"{\"since\": ", w.to_string().as_bytes(), b", \"hot\": ", if wh { b"true" } else { b"false" }, b", \"why\": ", &json_s(&wy), b"}"])),
            None => o.extend_from_slice(b"null"),
        }
        // said.js busyOf: a done agent whose own work still runs
        let busy = if st != b"done" { B::new() } else if !job.is_empty() { job.clone() } else if run > 0 { cat(&["子 agent ".as_bytes(), run.to_string().as_bytes(), " 個".as_bytes()]) } else { B::new() };
        o.extend_from_slice(&cat(&[b", \"busy\": ", &crate::task_w::json_or_null(&busy), b"}"]));
    }
    o.extend_from_slice(b"]}\n");
    o
}
