//! kit office mine (#291): what waits on the owner, one list for the Kit panel and the phone, the bytes unix/kit's office_mine
//! prints (its questions, a tab's reply after an answer, the patrol's stuck cards one each, a repo's red CI run).

use crate::awk::{self, num};
use crate::card::{Patrol, B};
use crate::sh::{self, lines};
use crate::task_w::chan::CUSE;
use crate::{pending, Kit};
use std::collections::HashMap;

const US: u8 = 0x1f;

fn fields(l: &[u8], c: u8) -> Vec<&[u8]> {
    if l.is_empty() {
        return Vec::new(); // (awk: an empty line has no fields)
    }
    l.split(|&x| x == c).collect()
}
/// awk's $i (1 from the left; none: empty)
fn fi<'a>(f: &[&'a [u8]], i: usize) -> &'a [u8] {
    f.get(i - 1).copied().unwrap_or(b"")
}
/// the last N lines (tail -n N)
fn tail(d: &[u8], n: usize) -> Vec<&[u8]> {
    let v: Vec<&[u8]> = lines(d).collect();
    v[v.len().saturating_sub(n)..].to_vec()
}
/// [ X -le Y ]'s number: blanks around, a sign, digits (else not one)
fn bash_int(s: &[u8]) -> Option<i64> {
    std::str::from_utf8(s).ok()?.trim_matches(|c: char| c == ' ' || c == '\t' || c == '\n').parse::<i64>().ok()
}
/// awk's truth of a field (a number that looks like one: not 0; else not empty)
fn truthy(s: &[u8]) -> bool {
    let t = std::str::from_utf8(s).unwrap_or("x").trim();
    match t.parse::<f64>() {
        Ok(v) if !t.chars().any(|c| c.is_ascii_alphabetic() && c != 'e' && c != 'E') => v != 0.0,
        _ => !s.is_empty(),
    }
}
/// the q() of office_mine's last awk: \ and " escaped, control bytes made spaces
fn qf(o: &mut B, s: &[u8]) {
    o.push(b'"');
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            1..=0x1f => o.push(b' '),
            _ => o.push(c),
        }
    }
    o.push(b'"');
}
fn qfn(o: &mut B, s: &[u8]) {
    if s.is_empty() {
        o.extend_from_slice(b"null")
    } else {
        qf(o, s)
    }
}
/// q() with \ and " only (the ci lines, --cleared)
fn qb(o: &mut B, s: &[u8]) {
    o.push(b'"');
    for &c in s {
        if c == b'\\' || c == b'"' {
            o.push(b'\\');
        }
        o.push(c);
    }
    o.push(b'"');
}

/// down_win : "from TAB to" of the last time patrol did not run for KIT_DOWN_GAP s (the last 2 days); this run's beat written
pub fn down_win(k: &Kit) -> B {
    let n = k.now as i64;
    let (b, f) = (k.conf.join("patrol.beat"), k.conf.join("down.tsv"));
    let mut t = crate::nf::read(&b).unwrap_or_default();
    while t.last() == Some(&b'\n') {
        t.pop();
    }
    if sh::digits(&t) {
        let gap = std::env::var("KIT_DOWN_GAP").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "1800".into());
        let lt = bash_int(gap.as_bytes()).is_some_and(|g| n - sh::n10(&t) < g);
        if !lt {
            use std::io::Write;
            if let Ok(mut o) = crate::nf::OpenOptions::new().create(true).append(true).open(&f) {
                let _ = o.write_all(&[&t[..], b"\t", n.to_string().as_bytes(), b"\n"].concat());
            }
        }
    }
    let tmp = k.conf.join(format!("patrol.beat.{}", std::process::id()));
    if crate::nf::write(&tmp, format!("{n}\n")).is_ok() {
        let _ = crate::nf::rename(&tmp, &b);
    }
    let d = crate::nf::read(&f).unwrap_or_default();
    match tail(&d, 1).first() {
        Some(l) => {
            let x = fields(l, b'\t');
            if num(fi(&x, 2)) > (n - 172800) as f64 {
                [fi(&x, 1), b"\t", fi(&x, 2)].concat()
            } else {
                B::new()
            }
        }
        None => B::new(),
    }
}

/// (#348) the times the office stalled at Claude's usage limit (kit office patrol: stall.tsv's "from TAB to" of the last 2 days,
/// stall.now's from: from then to now), not counted as no one moving, as down_win's; KIT_RS_AS_BASH: none (as bash)
pub fn stall_wins(k: &Kit) -> Vec<(f64, f64)> {
    if std::env::var_os("KIT_RS_AS_BASH").is_some_and(|v| !v.is_empty()) {
        return Vec::new();
    }
    let n = k.now;
    let d = crate::nf::read(k.conf.join("stall.tsv")).unwrap_or_default();
    let mut v: Vec<(f64, f64)> = lines(&d).map(|l| fields(l, b'\t')).map(|x| (num(fi(&x, 1)), num(fi(&x, 2)))).filter(|&(a, b)| b > a && b > n - 172800.0).collect();
    let c = crate::nf::read(k.conf.join("stall.now")).unwrap_or_default();
    if let Some(a) = lines(&c).next().map(|l| num(fi(&fields(l, b'\t'), 1))).filter(|&a| a > 0.0 && a < n) {
        v.push((a, n));
    }
    v
}

/// event_kinds : the kinds ever sent, "a,b," (cut -f2 | sort -u)
pub fn event_kinds(k: &Kit) -> B {
    let d = crate::nf::read(k.task_dir().join("events.tsv")).unwrap_or_default();
    let mut v: Vec<&[u8]> = lines(&d).map(|l| if l.contains(&b'\t') { fi(&fields(l, b'\t'), 2) } else { l }).collect();
    v.sort();
    v.dedup();
    v.iter().flat_map(|x| [*x, b","].concat()).collect()
}

/// mine_asks : the questions to you (not --fyi): kind US id US card US at US who US text US its JSON fields
fn asks(items: &[pending::Item], cards: &pending::Cards) -> Vec<B> {
    let mut v = Vec::new();
    for p in items.iter().filter(|p| !p.fyi) {
        let mut z = B::from(&b"\"say\": "[..]);
        let jn = |o: &mut B, s: &[u8]| if s.is_empty() { o.extend_from_slice(b"null") } else { pending::jsv(o, s) };
        jn(&mut z, &p.say);
        z.extend_from_slice(b", \"in\": ");
        jn(&mut z, &p.tin);
        z.extend_from_slice(if p.sign { b", \"sign\": true" } else { b", \"sign\": false" });
        z.extend_from_slice(b", \"default\": ");
        jn(&mut z, &p.def);
        z.extend_from_slice(b", \"due\": ");
        match (!p.def.is_empty() && sh::digits(&p.auto)).then(|| bash_int(&p.auto)).flatten().filter(|&a| a > 0) {
            Some(a) => z.extend_from_slice(format!("{a}000").as_bytes()),
            None => z.extend_from_slice(b"null"),
        }
        z.extend_from_slice(b", \"choices\": [");
        for (i, c) in p.choices.iter().filter(|c| !c.is_empty()).enumerate() {
            if i > 0 {
                z.extend_from_slice(b", ");
            }
            pending::jsv(&mut z, c);
        }
        z.extend_from_slice(b"], \"pages\": [");
        let pl: Vec<&[u8]> = p.pages.iter().map(|x| x.as_slice()).collect();
        pending::page_json(&mut z, &pl);
        z.extend_from_slice(b"], \"then\": ");
        jn(&mut z, &p.then);
        let k: &[u8] = if !p.choices.is_empty() && p.say.is_empty() && p.tin.is_empty() && !p.sign { b"ask" } else { b"turn" };
        let what: B = p.what.iter().map(|&c| if matches!(c, b'\t' | b'\n' | b'\r') { b' ' } else { c }).collect();
        let at: &[u8] = if p.at.is_empty() { b"0" } else { &p.at };
        let who: &[u8] = if p.agent.is_empty() { &p.tab } else { &p.agent };
        let card = pending::task_of(p, cards).unwrap_or_default();
        v.push([k, b"\x1fask:", &p.id, b"\x1f", &card, b"\x1f", at, b"\x1f", who, b"\x1f", &what, b"\x1f", &z].concat());
    }
    v
}

/// the patrol's lines for you: one per card (its oldest), sorted
fn stuck(out: &[u8]) -> Vec<B> {
    let mut m: HashMap<B, (i64, B, B, B)> = HashMap::new();
    for l in lines(out) {
        let f = fields(l, US);
        let (id, why) = (fi(&f, 1), fi(&f, 2));
        if id.is_empty() || matches!(why, b"timeup" | b"unwired" | b"splitx" | b"assigned" | b"repeat" | b"held" | b"ask" | b"jaywait") {
            continue;
        }
        let e = m.entry(id.to_vec()).or_insert((0, B::new(), B::new(), B::new()));
        e.0 += 1;
        if e.0 == 1 || num(fi(&f, 3)) < num(&e.1) {
            e.1 = fi(&f, 3).to_vec();
            e.2 = [fi(&f, 5), "：".as_bytes(), fi(&f, 4)].concat();
            let w = fi(&f, 9);
            let d = w.iter().take_while(|c| c.is_ascii_digit()).count();
            e.3 = if d > 0 && w.get(d) == Some(&b'|') { w[d + 1..].to_vec() } else { w.to_vec() };
        }
    }
    let mut v: Vec<B> = m
        .into_iter()
        .map(|(i, (n, s, t, w))| [b"stuck\x1fstuck:", &i[..], b":", &s, b"\x1f", &i, b"\x1f", &s, b"\x1f", &w, b"\x1f", &t, b"\x1f\"n\": ", n.to_string().as_bytes()].concat())
        .collect();
    v.sort();
    v
}

/// (#335) the patrol's jaywait lines (cards waiting for questions jay has to answer, not stuck): 等站長 N 題、最久 H 小時; none: nothing
pub fn jaywait(out: &[u8], now: i64) -> Option<B> {
    let mut q: HashMap<B, f64> = HashMap::new();
    for l in lines(out) {
        let f = fields(l, US);
        if fi(&f, 2) == b"jaywait" {
            q.insert(fi(&f, 3).to_vec(), num(fi(&f, 4)));
        }
    }
    let old = q.values().cloned().fold(f64::INFINITY, f64::min);
    let h = ((now as f64 - old) / 3600.0).max(0.0) as i64;
    (!q.is_empty() && std::env::var_os("KIT_RS_AS_BASH").is_none_or(|v| v.is_empty())).then(|| format!("等站長 {} 題、最久 {}", q.len(), if h < 1 { "不到 1 小時".to_string() } else { format!("{h} 小時") }).into_bytes())
}

/// each repo (else who sent it): its newest finished CI run, when it is red and less than a day old
fn red(k: &Kit, now: i64) -> Vec<B> {
    let d = crate::nf::read(k.task_dir().join("events.tsv")).unwrap_or_default();
    let mut last: HashMap<&[u8], &[u8]> = HashMap::new();
    for l in tail(&d, 3000) {
        let f = fields(l, b'\t');
        if fi(&f, 2) == b"ci" && matches!(fi(&f, 4), b"ok" | b"fail") {
            last.insert(if !fi(&f, 6).is_empty() { fi(&f, 6) } else { fi(&f, 7) }, l);
        }
    }
    let mut v = Vec::new();
    for (g, l) in last {
        let f = fields(l, b'\t');
        if fi(&f, 4) != b"fail" || now as f64 - num(fi(&f, 1)) >= 86400.0 {
            continue;
        }
        let p = awk::index(fi(&f, 5), "：".as_bytes());
        let st: &[u8] = if p > 0 { awk::substr(fi(&f, 5), p as i64 + 3, None) } else { b"" };
        let mut o = [b"ci\x1fci:", awk::substr(fi(&f, 3), 1, Some(12)), b"\x1f\x1f", fi(&f, 1), b"\x1f", fi(&f, 7), b"\x1f", fi(&f, 5), b"\x1f\"repo\": "].concat();
        qb(&mut o, g);
        o.extend_from_slice(b", \"step\": ");
        if st.is_empty() {
            o.extend_from_slice(b"null");
        } else {
            qb(&mut o, st);
        }
        o.push(US);
        o.extend_from_slice(st);
        v.push(o);
    }
    v.sort();
    v
}

/// (t)NN at the end of a tab's address: an agent's tab, not a program's
fn tab_like(s: &[u8]) -> bool {
    let t = match s.iter().rposition(|&c| c == b'/') {
        Some(p) => &s[p + 1..],
        None => s,
    };
    t.len() >= 2 && t[0] == b't' && t[1].is_ascii_digit() && t[2..].iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
}

/// mine_replies : a tab's reply on a card after you answered its question there (the App or the phone, a day back), the newest per card
fn replies(k: &Kit, files: &[(B, B)], now: i64) -> Vec<B> {
    let Ok(log) = crate::nf::read(k.conf.join("decisions.log")) else { return Vec::new() };
    let mut c: HashMap<&[u8], &[u8]> = HashMap::new();
    for (n, d) in files {
        for l in lines(d) {
            let f = fields(l, b'\t');
            if fi(&f, 2) == b"ask" && sh::digits(fi(&f, 1)) {
                c.insert(fi(&f, 6), n);
            }
        }
    }
    let mut t: HashMap<&[u8], &[u8]> = HashMap::new();
    for l in tail(&log, 200) {
        let f = fields(l, b'\t');
        let (tm, id) = (fi(&f, 1), fi(&f, 2));
        if sh::digits(tm) && (now as f64) - num(tm) < 86400.0 && matches!(fi(&f, 10), b"desktop" | b"phone") {
            if let Some(&n) = c.get(id) {
                if num(tm) > t.get(n).map_or(0.0, |x| num(x)) {
                    t.insert(n, tm);
                }
            }
        }
    }
    let mut v = Vec::new();
    for (n, tm) in t {
        let p = k.task_dir().join(format!("{}.tsv", sh::s(n)));
        if !p.is_file() {
            continue;
        }
        let d = crate::nf::read(&p).unwrap_or_default();
        let Some(l) = lines(&d).filter(|l| {
            let f = fields(l, b'\t');
            fi(&f, 2) == b"reply" && num(fi(&f, 1)) > num(tm) && tab_like(fi(&f, 4))
        }).last() else { continue };
        let f = fields(l, b'\t');
        let x: B = fi(&f, 5).iter().map(|&c| if (1..=0x1f).contains(&c) { b' ' } else { c }).collect();
        v.push([b"reply\x1freply:", n, b":", fi(&f, 1), b"\x1f", n, b"\x1f", fi(&f, 1), b"\x1f", fi(&f, 4), b"\x1f", &x, b"\x1f\"n\": 1"].concat());
    }
    v.sort();
    v
}

/// "N" -> (channel, title): each [0-9]*.tsv's first line (its new line)
fn heads(k: &Kit) -> HashMap<B, (B, B)> {
    let mut m = HashMap::new();
    let Ok(r) = crate::nf::read_dir(k.task_dir()) else { return m };
    for e in r.filter_map(|e| e.ok()) {
        let name = e.file_name().into_encoded_bytes();
        let Some(n) = name.strip_suffix(b".tsv") else { continue };
        if n.is_empty() || !n[0].is_ascii_digit() || !e.path().is_file() {
            continue;
        }
        let d = crate::nf::read(e.path()).unwrap_or_default();
        if d.is_empty() {
            continue;
        }
        let l = d.split(|&c| c == b'\n').next().unwrap_or(b"");
        let f = fields(l, b'\t');
        m.insert(n.to_vec(), (fi(&f, 6).to_vec(), fi(&f, 5).to_vec()));
    }
    m
}

pub(crate) const OUSE: &str = "用法：kit office say \"一句話\" [--channel 頻道] [--tab 格子] [--by-owner] [--json] | kit office report [\"早報\" | --file 檔案] [--json] | kit office patrol [--nudge] [--idle 分鐘] [--here] [--json] | kit office metrics [--days 天數] [--json] | kit office mine [--clear 編號 | --cleared] [--json]";
/// die_c CODE M: "kit: M" on stderr, with json_mode its {"error": …} on stdout too; exit 1
fn die_c(json: bool, code: &str, m: &[u8]) -> i32 {
    sh::put(true, &[b"kit: ", m, b"\n"].concat());
    if json {
        sh::put(false, &[&b"{\"error\": {\"code\": "[..], &sh::json_s(code.as_bytes()), b", \"message\": ", &sh::json_s(m), b"}}\n"].concat());
    }
    1
}
/// kit office mine [--clear ID | --cleared] [--json]: 0 done, 1 a word it does not take (its usage said)
pub fn mine_main(a: &[&str]) -> i32 {
    // (json_mode: any --json before a --, a --clear's value too)
    let json = a.iter().take_while(|x| **x != "--").any(|x| *x == "--json");
    crate::sh::json_out(json);
    let (mut cleared, mut mc) = (false, None);
    let mut i = 0;
    while i < a.len() {
        match a[i] {
            "--json" => {}
            "--cleared" => cleared = true,
            "--clear" => {
                let Some(v) = a.get(i + 1) else { return die_c(json, "usage", OUSE.as_bytes()) };
                if v.chars().count() > 80 {
                    return die_c(json, "usage", OUSE.as_bytes());
                }
                if v.is_empty() || v.bytes().any(|c| !(c.is_ascii_alphanumeric() || b":._-".contains(&c))) {
                    return die_c(json, "usage", format!("編號只能有英文字母、數字、: . _ -：{v}").as_bytes());
                }
                mc = Some(v.as_bytes().to_vec());
                i += 1;
            }
            _ => return die_c(json, "usage", OUSE.as_bytes()),
        }
        i += 1;
    }
    let k = Kit::from_env();
    let now = k.now as i64;
    let cf = k.task_dir().join("mine-cleared.tsv");
    let quiet = std::env::var_os("QUIET").is_some_and(|v| !v.is_empty());
    if let Some(mc) = mc {
        // time TAB its tab TAB id, appended (here_tab: a parent's tab when none is in the environment)
        let sh = sh::Sh::new(k.conf.clone());
        let (tab, _) = sh.here_tab();
        let _ = crate::nf::create_dir_all(k.task_dir());
        let l = [now.to_string().as_bytes(), b"\t", &tab, b"\t", &mc, b"\n"].concat();
        use std::io::Write as _;
        if crate::nf::OpenOptions::new().create(true).append(true).open(&cf).and_then(|mut f| f.write_all(&l)).is_err() {
            return die_c(json, "no-write", &["寫不進 ".as_bytes(), &sh::pb(&cf)].concat()); // (the shell's own words before it: bash's only)
        }
        let o = if json {
            [&b"{\"cleared\": "[..], &sh::json_s(&mc), b"}\n"].concat()
        } else if quiet {
            B::new()
        } else {
            ["清掉了：".as_bytes(), &mc, "（kit office mine --cleared 看）\n".as_bytes()].concat()
        };
        sh::put(false, &o);
        return 0;
    }
    if cleared {
        let d = crate::nf::read(&cf).unwrap_or_default();
        let mut l: Vec<B> = Vec::new();
        for x in tail(&d, 50) {
            let f = fields(x, b'\t');
            if f.len() < 3 {
                continue;
            }
            if json {
                let mut o = B::from(&b"{\"id\": "[..]);
                qb(&mut o, f[2]);
                o.extend_from_slice(b", \"at\": ");
                o.extend_from_slice(f[0]);
                o.extend_from_slice(b"000, \"tab\": ");
                qb(&mut o, f[1]);
                o.push(b'}');
                l.push(o);
            } else {
                l.push(f[2].to_vec());
            }
        }
        l.reverse();
        let mut x = l.join(if json { &b", "[..] } else { &b"\n"[..] });
        while x.last() == Some(&b'\n') {
            x.pop();
        }
        let o = if json {
            [b"{\"cleared\": [", &x[..], b"]}\n"].concat()
        } else if !x.is_empty() {
            [&x[..], b"\n"].concat()
        } else if quiet {
            B::new()
        } else {
            "（沒有清掉的）\n".as_bytes().to_vec()
        };
        sh::put(false, &o);
        return 0;
    }
    let pd = k.pend_dir();
    let mut items = pending::read_all(&pd);
    for p in items.iter().filter(|p| !p.def.is_empty()) {
        let raw = crate::nf::read(pd.join(sh::p(&p.id))).unwrap_or_default();
        if !lines(&raw).any(|l| l.starts_with(b"\tauto\t")) {
            continue;
        }
        let au: &[u8] = if p.auto.is_empty() { b"0" } else { &p.auto };
        if bash_int(au).is_some_and(|v| v <= now) {
            // pend_expire >/dev/null 2>&1: a --default whose time came answered, not listed (no tab in the environment: a
            // parent's looked up here, so kit-rs pending answer has it)
            let sh = sh::Sh::new(k.conf.clone());
            crate::task_w::patrol::pend_expire_quiet(&sh);
            items = pending::read_all(&pd);
            break;
        }
    }
    let files = k.task_files();
    let mut all = asks(&items, &pending::cards_index(&files));
    all.extend(replies(&k, &files, now));
    let dw = down_win(&k);
    let down = std::str::from_utf8(&dw).ok().and_then(|s| s.split_once('\t')).map(|(a, b)| (num(a.as_bytes()), num(b.as_bytes())));
    let actidle = std::env::var("TASK_ACTIDLE").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(1800.0);
    let p = Patrol { idle: 7200.0, actidle, evs: [b",", &event_kinds(&k)[..]].concat(), down, stall: stall_wins(&k), mine: true };
    let pt = k.task_patrol(&p);
    all.extend(stuck(&pt));
    all.extend(red(&k, now));
    let hd = heads(&k);
    let cl: std::collections::HashSet<B> = lines(&crate::nf::read(&cf).unwrap_or_default()).map(|l| fi(&fields(l, b'\t'), 3).to_vec()).collect();
    out(&all, &hd, &cl, json, now, jaywait(&pt, now))
}

fn out(all: &[B], hd: &HashMap<B, (B, B)>, cl: &std::collections::HashSet<B>, json: bool, now: i64, jw: Option<B>) -> i32 {
    let kinds: [&[u8]; 5] = [b"ask", b"turn", b"reply", b"ci", b"stuck"];
    let mut n: HashMap<&[u8], i64> = HashMap::new();
    let mut old: HashMap<&[u8], B> = HashMap::new();
    let (mut od, mut oi, mut rt, mut rs): (i64, B, Option<B>, B) = (0, B::new(), None, B::new());
    let (mut cn, mut ca, mut cs): (Vec<B>, HashMap<B, i64>, HashMap<B, i64>) = (Vec::new(), HashMap::new(), HashMap::new());
    let mut j: Vec<(&[u8], B)> = Vec::new();
    let ago = |s: &[u8]| {
        let d = now as f64 - num(s);
        if d < 3600.0 {
            format!("{} 分", awk::fmt(awk::int(d / 60.0)))
        } else if d < 86400.0 {
            format!("{} 小時", awk::fmt(awk::int(d / 3600.0)))
        } else {
            format!("{} 天", awk::fmt(awk::int(d / 86400.0)))
        }
    };
    for l in all {
        let f = fields(l, US);
        if f.len() < 7 || cl.contains(fi(&f, 2)) {
            continue;
        }
        let (k, c, at) = (fi(&f, 1), fi(&f, 3), fi(&f, 4));
        let (ch, ti): (&[u8], &[u8]) = match hd.get(c) {
            Some((h, t)) => (if c.is_empty() { b"" } else { h }, t),
            None => (b"", b""),
        };
        let first_older = |o: &HashMap<&[u8], B>, k: &[u8]| o.get(k).map_or(true, |x| !truthy(x) || num(at) < num(x));
        if k == b"ask" || k == b"turn" {
            *n.entry(k).or_default() += 1;
            if first_older(&old, k) {
                old.insert(kinds[if k == b"ask" { 0 } else { 1 }], at.to_vec());
            }
            if k == b"turn" && now as f64 - num(at) > 86400.0 {
                od += 1;
            }
        }
        if k == b"stuck" {
            *n.entry(b"stuck").or_default() += 1;
            if first_older(&old, k) {
                old.insert(b"stuck", at.to_vec());
                oi = c.to_vec();
            }
        }
        if k == b"ci" {
            *n.entry(b"ci").or_default() += 1;
            if num(at) >= rt.as_ref().map_or(0.0, |x| num(x)) {
                rt = Some(at.to_vec());
                rs = fi(&f, 8).to_vec();
            }
        }
        if k == b"reply" {
            *n.entry(b"reply").or_default() += 1;
        }
        if !ch.is_empty() && (k == b"ask" || k == b"turn" || k == b"stuck") {
            if !ca.contains_key(ch) {
                cn.push(ch.to_vec()); // (awk's "in" makes no element: a channel with only stuck cards comes once a card)
            }
            if k == b"stuck" {
                *cs.entry(ch.to_vec()).or_default() += 1;
            } else {
                *ca.entry(ch.to_vec()).or_default() += 1;
            }
        }
        let mut o = B::new();
        if json {
            o.extend_from_slice(b"{\"id\": ");
            qf(&mut o, fi(&f, 2));
            o.extend_from_slice(b", \"kind\": \"");
            o.extend_from_slice(k);
            o.extend_from_slice(b"\", \"card\": ");
            o.extend_from_slice(if c.is_empty() { b"null" } else { c });
            o.extend_from_slice(b", \"title\": ");
            qfn(&mut o, if c.is_empty() { b"" } else { ti });
            o.extend_from_slice(b", \"channel\": ");
            qfn(&mut o, ch);
            o.extend_from_slice(b", \"text\": ");
            qf(&mut o, fi(&f, 6));
            o.extend_from_slice(b", \"who\": ");
            qfn(&mut o, fi(&f, 5));
            o.extend_from_slice(b", \"at\": ");
            o.extend_from_slice(at);
            o.extend_from_slice(b"000, ");
            o.extend_from_slice(fi(&f, 7));
            o.push(b'}');
        } else {
            let lb = match k {
                b"ask" => "等你答",
                b"turn" => "要你做",
                b"reply" => "回你",
                b"stuck" => "卡住",
                _ => "CI 紅",
            };
            o.extend_from_slice(lb.as_bytes());
            if !c.is_empty() {
                o.extend_from_slice(b" #");
                o.extend_from_slice(c);
            }
            o.extend_from_slice("（".as_bytes());
            o.extend_from_slice(ago(at).as_bytes());
            if !fi(&f, 5).is_empty() {
                o.extend_from_slice("，".as_bytes());
                o.extend_from_slice(fi(&f, 5));
            }
            o.extend_from_slice("）：".as_bytes());
            if !c.is_empty() && (k == b"ask" || k == b"turn") {
                o.extend_from_slice(&[b"#", c, b" ", ti, "：".as_bytes()].concat());
            }
            o.extend_from_slice(fi(&f, 6));
            o.extend_from_slice("　[".as_bytes());
            o.extend_from_slice(fi(&f, 2));
            o.extend_from_slice(b"]");
        }
        j.push((kinds.iter().copied().find(|x| *x == k).unwrap_or(b"ci"), o));
    }
    let g = |k: &[u8]| n.get(k).copied().unwrap_or(0);
    let ordered: Vec<&B> = kinds.iter().flat_map(|kk| j.iter().filter(move |(x, _)| x == kk).map(|(_, o)| o)).collect();
    let mut o = B::new();
    if !json {
        o.extend_from_slice(format!("等你答 {}、要你做 {}（逾期 {}）、回你 {}、卡住 {}、CI 紅 {}\n", g(b"ask"), g(b"turn"), od, g(b"reply"), g(b"stuck"), g(b"ci")).as_bytes());
        if let Some(w) = &jw {
            o.extend_from_slice(&[&w[..], "（卡上在等你答的題，不算卡住）\n".as_bytes()].concat()); // (#335)
        }
        for x in &ordered {
            o.extend_from_slice(x);
            o.push(b'\n');
        }
        if !j.is_empty() {
            o.extend_from_slice("（清掉一則：kit office mine --clear <[] 裡的編號>）\n".as_bytes());
        }
    } else {
        let ol = |k: &[u8]| old.get(k).filter(|x| truthy(x)).map_or(b"null".to_vec(), |x| [&x[..], b"000"].concat());
        o.extend_from_slice(b"{\"items\": [");
        for (i, x) in ordered.iter().enumerate() {
            if i > 0 {
                o.extend_from_slice(b", ");
            }
            o.extend_from_slice(x);
        }
        o.extend_from_slice(format!("], \"counts\": {{\"ask\": {{\"n\": {}, \"oldest\": ", g(b"ask")).as_bytes());
        o.extend_from_slice(&ol(b"ask"));
        o.extend_from_slice(format!("}}, \"turn\": {{\"n\": {}, \"overdue\": {}, \"oldest\": ", g(b"turn"), od).as_bytes());
        o.extend_from_slice(&ol(b"turn"));
        o.extend_from_slice(format!("}}, \"stuck\": {{\"n\": {}, \"oldest\": ", g(b"stuck")).as_bytes());
        o.extend_from_slice(&ol(b"stuck"));
        o.extend_from_slice(b", \"card\": ");
        o.extend_from_slice(if oi.is_empty() { b"null" } else { &oi });
        o.extend_from_slice(format!("}}, \"red\": {{\"n\": {}, \"step\": ", g(b"ci")).as_bytes());
        qfn(&mut o, &rs);
        o.extend_from_slice(format!("}}, \"reply\": {{\"n\": {}}}}}, \"channels\": [", g(b"reply")).as_bytes());
        for (i, c) in cn.iter().enumerate() {
            if i > 0 {
                o.extend_from_slice(b", ");
            }
            o.extend_from_slice(b"{\"channel\": ");
            qf(&mut o, c);
            o.extend_from_slice(format!(", \"waits\": {}, \"stuck\": {}}}", ca.get(c).copied().unwrap_or(0), cs.get(c).copied().unwrap_or(0)).as_bytes());
        }
        o.extend_from_slice(b"]}\n");
    }
    sh::put(false, &o);
    0
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn small() {
        assert!(tab_like(b"t2") && tab_like(b"home/t1h") && !tab_like(b"t") && !tab_like(b"ci") && !tab_like(b"tx2") && !tab_like(b"t2X"));
        assert!(truthy(b"17") && !truthy(b"0") && truthy(b"abc") && !truthy(b""));
        assert_eq!(bash_int(b" 12 "), Some(12));
        let s = stuck(b"7\x1fidle\x1f200\x1fa\x1fz1\x1f\x1f\x1f\x1f3|t2\n7\x1fact\x1f100\x1fb\x1fz2\x1f\x1f\x1f\x1fdev\n\x1fx\n8\x1fask\x1f1\n");
        assert_eq!(s, vec![b"stuck\x1fstuck:7:100\x1f7\x1f100\x1fdev\x1fz2\xef\xbc\x9ab\x1f\"n\": 2".to_vec()]);
    }
}

/// chan_conf : "name -> (repos, agents, lead)" of each channel office.conf names (a key twice: the first), by name
pub fn chan_conf(k: &Kit) -> std::collections::BTreeMap<B, [B; 3]> {
    let mut m: std::collections::BTreeMap<B, [B; 3]> = std::collections::BTreeMap::new();
    let mut seen: std::collections::HashSet<(B, usize)> = std::collections::HashSet::new();
    let d = crate::nf::read(k.conf.join("office.conf")).unwrap_or_default();
    for l in lines(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let Some(r) = l.strip_prefix(b"channel.") else { continue };
        let n = r.iter().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || **c == b'-').count();
        if n == 0 || r[0] == b'-' || r.get(n) != Some(&b'.') {
            continue;
        }
        let rest = &r[n + 1..];
        let Some((i, kl)) = [&b"repos="[..], b"agents=", b"lead="].iter().enumerate().find(|(_, x)| rest.starts_with(x)).map(|(i, x)| (i, x.len())) else { continue };
        if !seen.insert((r[..n].to_vec(), i)) {
            continue;
        }
        m.entry(r[..n].to_vec()).or_default()[i] = rest[kl..].to_vec();
    }
    m
}

/// q() of chan_list: \ and " escaped, control bytes dropped
fn qd(o: &mut B, s: &[u8]) {
    o.push(b'"');
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            1..=0x1f => {}
            _ => o.push(c),
        }
    }
    o.push(b'"');
}

/// chan_list json|line [AGENT] : each channel office.conf names or a card has (done ones too), in channel.order= then by name, a line each
pub fn chan_list(k: &Kit, json: bool, who: &[u8]) -> Vec<B> {
    let sh = sh::Sh::new(k.conf.clone());
    let boss = sh.boss().0;
    // (#492 action 2) members whose cell is no longer among hc's live terminals (here, or a connected machine): "ended", so a
    // channel does not look staffed by a gone cell; hc not answering: none marked
    let gone = {
        let (ok, out, _) = sh.hc(&[b"ls", b"--json"]);
        let (mut live, mut up) = (Vec::<B>::new(), Vec::<B>::new());
        let mut mname = B::new();
        for (p, v) in sh::leaves(&out) {
            let v: B = v.into_iter().filter(|&c| c != b'"').collect();
            match p.iter().map(|x| x.as_slice()).collect::<Vec<_>>().as_slice() {
                [b"terminals", _, b"address"] => live.push(v),
                [b"machines", _, b"name"] => mname = v,
                [b"machines", _, b"state"] if v == b"connected" => up.push(mname.clone()),
                _ => {}
            }
        }
        let me = [&sh.this_machine()[..], b"/"].concat();
        move |m: &[u8]| -> bool {
            let a = m.strip_prefix(me.as_slice()).unwrap_or(m);
            let (mach, t) = match a.iter().rposition(|&c| c == b'/') { Some(i) => (&a[..i], &a[i + 1..]), None => (&b""[..], a) };
            ok && crate::card::is_tab(t) && (mach.is_empty() || up.iter().any(|u| u == mach)) && !live.iter().any(|l| l == a)
        }
    };
    let (mut conf, mv) = (chan_conf(k), sh::chan_moves(&k.conf));
    conf.retain(|c, _| !mv.contains_key(c));
    let first = |s: &[u8]| s.split(|&c| c == b',').next().unwrap_or(b"").to_vec();
    let mut lt: HashMap<B, B> = HashMap::new();
    if json {
        let mut ls: Vec<B> = conf.values().map(|v| first(if !v[2].is_empty() { &v[2] } else { &v[1] })).map(|x| if x.is_empty() { boss.clone() } else { x }).collect();
        ls.push(boss.clone());
        for x in ls {
            if !x.is_empty() && !lt.contains_key(&x) {
                if let Some(t) = sh.agent_tab(&x) {
                    lt.insert(x, t);
                }
            }
        }
    }
    let mut s: std::collections::BTreeSet<B> = conf.keys().cloned().collect();
    let pa = chan_parents(k);
    let (ord, mo) = chan_orders(&k.conf);
    let mut n: HashMap<(B, B), i64> = HashMap::new();
    for (id, d) in k.task_files() {
        let c = crate::card::Card::from_bytes(&id, &d);
        if let Some((ch, st)) = c.chan() {
            let ch = mv.get(ch).map_or(ch, |x| x);
            if !ch.is_empty() {
                s.insert(ch.to_vec());
                *n.entry((ch.to_vec(), st.to_vec())).or_default() += 1;
            }
        }
    }
    let sts: [&[u8]; 5] = [b"new", b"doing", b"review", b"verify", b"done"];
    let empty: [B; 3] = Default::default();
    let mut v: Vec<B> = Vec::new();
    for c in s {
        let (cf, g) = (conf.get(&c), conf.get(&c).unwrap_or(&empty));
        if !who.is_empty() && sh::index_of(&[b",", &g[1][..], b","].concat(), &[b",", who, b","].concat()).is_none() {
            continue;
        }
        let mut ld = first(if !g[2].is_empty() { &g[2] } else { &g[1] });
        if ld.is_empty() {
            ld = boss.clone();
        }
        let arr = |s: &[u8], w: bool| -> B {
            let items: Vec<&[u8]> = s.split(|&c| c == b',').filter(|x| !x.is_empty()).collect();
            if w {
                return if items.is_empty() { "（沒有）".as_bytes().to_vec() } else { items.join("、".as_bytes()) };
            }
            let mut o = B::from(&b"["[..]);
            for (i, x) in items.iter().enumerate() {
                if i > 0 {
                    o.extend_from_slice(b", ");
                }
                qd(&mut o, x);
            }
            o.push(b']');
            o
        };
        let cnt = |st: &[u8]| n.get(&(c.clone(), st.to_vec())).copied().unwrap_or(0);
        let mut o = B::new();
        if json {
            o.extend_from_slice(b"{\"name\": ");
            qd(&mut o, &c);
            o.extend_from_slice(b", \"repos\": ");
            o.extend_from_slice(&arr(&g[0], false));
            o.extend_from_slice(b", \"agents\": ");
            o.extend_from_slice(&arr(&g[1], false));
            let ended: B = g[1].split(|&c| c == b',').filter(|x| !x.is_empty() && gone(x)).collect::<Vec<_>>().join(&b',');
            if !ended.is_empty() {
                // (only when there are: the JSON as before otherwise, bash's and the readers' that compare it)
                o.extend_from_slice(b", \"ended\": ");
                o.extend_from_slice(&arr(&ended, false));
            }
            o.extend_from_slice(if cf.is_some() { b", \"configured\": true" } else { b", \"configured\": false" });
            o.extend_from_slice(b", \"tasks\": {");
            for (i, st) in sts.iter().enumerate() {
                o.extend_from_slice(format!("{}\"{}\": {}", if i > 0 { ", " } else { "" }, sh::s(st), cnt(st)).as_bytes());
            }
            o.extend_from_slice(b"}, \"lead\": ");
            qd(&mut o, &ld);
            o.extend_from_slice(b", \"lead_tab\": ");
            match lt.get(&ld) {
                Some(t) => qd(&mut o, t),
                None => o.extend_from_slice(b"null"),
            }
            if let Some(p) = pa.get(&c) {
                // (#575: only a sub-channel has it, the JSON as before otherwise)
                o.extend_from_slice(b", \"parent\": ");
                qd(&mut o, p);
            }
            if let Some(m) = mo.get(&c) {
                // (#599: only when kit channel order set it)
                o.extend_from_slice(b", \"order\": ");
                o.extend_from_slice(&arr(m, false));
            }
            o.push(b'}');
        } else {
            if pa.contains_key(&c) {
                o.extend_from_slice("　└ ".as_bytes());
            }
            o.push(b'#');
            o.extend_from_slice(&c);
            if cf.is_some() {
                o.extend_from_slice("　repo：".as_bytes());
                o.extend_from_slice(&arr(&g[0], true));
                o.extend_from_slice("　成員：".as_bytes());
                let mk: B = g[1].split(|&c| c == b',').filter(|x| !x.is_empty()).map(|x| if gone(x) { [x, "（已結束）".as_bytes()].concat() } else { x.to_vec() }).collect::<Vec<_>>().join(&b',');
                o.extend_from_slice(&arr(&mk, true));
            } else {
                o.extend_from_slice("（還沒設定）".as_bytes());
            }
            o.extend_from_slice("　負責：".as_bytes());
            o.extend_from_slice(&ld);
            o.extend_from_slice("　任務：".as_bytes());
            let t: Vec<B> = sts.iter().filter(|st| cnt(st) != 0).map(|st| [*st, b" ", cnt(st).to_string().as_bytes()].concat()).collect();
            o.extend_from_slice(&if t.is_empty() { "沒有".as_bytes().to_vec() } else { t.join("、".as_bytes()) });
        }
        // (#575) text: a sub-channel right under its parent (JSON: as kit status's); (#599) each by its place in channel.order=
        let rk = |c: &[u8]| chan_rank(&ord, c);
        let key = match pa.get(&c) { _ if json => rk(&c), Some(p) => [&rk(p)[..], b"\x02", &rk(&c)[..]].concat(), None => [&rk(&c)[..], b"\x01"].concat() };
        v.push([&key[..], b"\t", &o].concat());
    }
    v.sort();
    v.into_iter().map(|l| l[l.iter().position(|&c| c == b'\t').unwrap() + 1..].to_vec()).collect()
}

/// kit channel's words it does not take: said (A: the words, --json among them), 1
pub fn cstop(a: &[&str], m: &str) -> i32 {
    crate::task_w::stop(a.iter().take_while(|x| **x != "--").any(|x| *x == "--json"), "usage", m.as_bytes())
}

/// kit channel list [--agent A] [--json] | kit channel list --status (kit status's channels: the items, ", " between)
pub fn channel_main(a: &[&str]) -> i32 {
    let (mut json, mut status, mut who) = (false, false, "");
    let mut i = 0;
    while i < a.len() {
        match a[i] {
            "--json" => {
                json = true;
                crate::sh::json_out(true);
            }
            "--status" => status = true,
            "--agent" => {
                who = a.get(i + 1).copied().unwrap_or("");
                if !(sh::valid_name(who.as_bytes()) || sh::far_tab(who.as_bytes())) {
                    return cstop(a, &format!("agent 只能是 agent 名稱、格子或 機器/格子：{who}"));
                }
                i += 1;
            }
            _ => return cstop(a, CUSE),
        }
        i += 1;
    }
    let k = Kit::from_env();
    let l = chan_list(&k, json || status, who.as_bytes());
    let o = if status {
        l.join(&b", "[..])
    } else if json {
        [b"{\"channels\": [", &l.join(&b", "[..])[..], b"]}\n"].concat()
    } else if l.is_empty() {
        "（沒有頻道）\n".as_bytes().to_vec()
    } else {
        l.iter().flat_map(|x| [&x[..], b"\n"].concat()).collect()
    };
    sh::put(false, &o);
    0
}

/// chan_lead NAME : who answers in that channel: its lead=, else the first of its agents=, else the supervisor
pub(crate) fn chan_lead(k: &Kit, sh: &sh::Sh, nm: &[u8]) -> B {
    chan_lead_via(k, sh, nm).0
}
/// (#575) chan_lead, and the parent it was borrowed from: a sub-channel whose own lead= has no open tab (or has none) takes its
/// parent's lead= (only for a channel's own messages: say, show, the patrol's nudge; members, approval, cards never read parent)
pub(crate) fn chan_lead_via(k: &Kit, sh: &sh::Sh, nm: &[u8]) -> (B, Option<B>) {
    let cf = chan_conf(k);
    let first = |s: &[u8]| s.split(|&c| c == b',').next().unwrap_or(b"").to_vec();
    let g = cf.get(nm);
    if let Some(p) = chan_parents(k).remove(nm) {
        let own = g.map(|v| first(&v[2])).unwrap_or_default();
        if !own.is_empty() && sh.agent_tab(&own).is_some() {
            return (own, None);
        }
        let pl = cf.get(&p).map(|v| first(&v[2])).unwrap_or_default();
        if !pl.is_empty() {
            return (pl, Some(p));
        }
    }
    let x = g.map(|v| first(if !v[2].is_empty() { &v[2] } else { &v[1] })).unwrap_or_default();
    (if x.is_empty() { sh.boss().0 } else { x }, None)
}
/// (#575) office.conf's channel.X.parent= as written, the first of each X
pub(crate) fn chan_parents_raw(conf: &std::path::Path) -> std::collections::BTreeMap<B, B> {
    let d = crate::nf::read(conf.join("office.conf")).unwrap_or_default();
    let mut m = std::collections::BTreeMap::new();
    for l in lines(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let Some(r) = l.strip_prefix(b"channel.") else { continue };
        let Some(e) = r.iter().position(|&c| c == b'.') else { continue };
        if let Some(p) = r[e..].strip_prefix(b".parent=") {
            if sh::valid_name(&r[..e]) && sh::valid_name(p) {
                m.entry(r[..e].to_vec()).or_insert(p.to_vec());
            }
        }
    }
    m
}
/// (#575) sub-channel -> its parent, the ones that hold: a parent merged away (to=) read as where it went; dropped when the
/// sub-channel is merged away, the parent is itself, is not a channel office.conf names, or has a parent of its own (one level)
pub fn chan_parents(k: &Kit) -> std::collections::BTreeMap<B, B> {
    let (raw, mv, cf) = (chan_parents_raw(&k.conf), sh::chan_moves(&k.conf), chan_conf(k));
    raw.iter()
        .filter(|(c, _)| !mv.contains_key(*c))
        .map(|(c, p)| (c.clone(), mv.get(p).cloned().unwrap_or_else(|| p.clone())))
        .filter(|(c, p)| p != c && cf.contains_key(p) && !mv.contains_key(p) && !raw.contains_key(p))
        .collect()
}
/// (#599) kit channel order: office.conf's channel.order= (the channels, in order) and each channel.X.order= (X's members, in
/// order), the first line of each
pub(crate) fn chan_orders(conf: &std::path::Path) -> (Vec<B>, std::collections::BTreeMap<B, B>) {
    let d = crate::nf::read(conf.join("office.conf")).unwrap_or_default();
    let (mut all, mut m): (Option<Vec<B>>, std::collections::BTreeMap<B, B>) = (None, Default::default());
    for l in lines(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let Some(r) = l.strip_prefix(b"channel.") else { continue };
        if let Some(v) = r.strip_prefix(b"order=") {
            all.get_or_insert_with(|| v.split(|&c| c == b',').filter(|x| sh::valid_name(x)).map(|x| x.to_vec()).collect());
        } else if let Some(e) = r.iter().position(|&c| c == b'.') {
            if let Some(v) = r[e..].strip_prefix(b".order=") {
                if sh::valid_name(&r[..e]) {
                    m.entry(r[..e].to_vec()).or_insert(v.to_vec());
                }
            }
        }
    }
    (all.unwrap_or_default(), m)
}
/// (#599) a channel's sort key: its place in channel.order= (not in it: after them all), then its name
pub(crate) fn chan_rank(order: &[B], c: &[u8]) -> B {
    [format!("{:06}", order.iter().position(|x| x == c).unwrap_or(999_999)).as_bytes(), c].concat()
}

/// CHAN_AWK json|text over a channel's log: its newest LIM messages, a line each
fn chan_msgs(d: &[u8], json: bool, lim: i64, now: i64) -> Vec<B> {
    struct M<'a> { t: &'a [u8], k: &'a [u8], a: &'a [u8], b: &'a [u8], x: &'a [u8], e: &'a [u8], fo: &'a [u8] }
    let key = |s: &[u8]| awk::fmt(num(s));
    let (mut m, mut an, mut dst): (Vec<M>, std::collections::HashSet<String>, HashMap<String, (&[u8], &[u8], &[u8])>) = (Vec::new(), Default::default(), HashMap::new());
    for l in lines(d) {
        let f = fields(l, b'\t');
        if !sh::digits(fi(&f, 1)) || f.len() < 5 {
            continue;
        }
        match fi(&f, 2) {
            b"nudge" => continue,
            b"deliver" => {
                dst.insert(key(fi(&f, 6)), (fi(&f, 3), fi(&f, 4), fi(&f, 5)));
                continue;
            }
            b"say" | b"reply" => {}
            _ => continue,
        }
        m.push(M { t: fi(&f, 1), k: fi(&f, 2), a: fi(&f, 3), b: fi(&f, 4), x: fi(&f, 5), e: fi(&f, 6), fo: fi(&f, 7) });
        let n = m.len();
        if fi(&f, 2) == b"reply" {
            an.insert(key(fi(&f, 6)));
        }
        if fi(&f, 2) == b"say" && split_said(fi(&f, 5)) {
            an.insert(n.to_string());
        }
    }
    let n = m.len() as i64;
    let start = if n > lim { n - lim + 1 } else { 1 };
    let mut v = Vec::new();
    for i in start.max(1)..=n {
        let x = &m[(i - 1) as usize];
        let is = i.to_string();
        let by: &[u8] = if !x.a.is_empty() { x.a } else { x.b };
        let files: Vec<&[u8]> = if x.k == b"say" && !x.e.is_empty() { x.e.split(|&c| c == US).collect() } else { Vec::new() };
        let base = |p: &[u8]| p[p.iter().rposition(|&c| c == b'/' || c == b'\\').map_or(0, |q| q + 1)..].to_vec();
        let mut o = B::new();
        if json {
            o.extend_from_slice(format!("{{\"id\": {i}, \"from\": ").as_bytes());
            if by.is_empty() { o.extend_from_slice(b"null") } else { qd(&mut o, by) }
            o.extend_from_slice(b", \"tab\": ");
            if x.b.is_empty() { o.extend_from_slice(b"null") } else { qd(&mut o, x.b) }
            o.extend_from_slice(b", \"at\": ");
            o.extend_from_slice(x.t);
            o.extend_from_slice(b"000, \"text\": ");
            qd(&mut o, x.x);
            o.extend_from_slice(b", \"reply_to\": ");
            if x.k == b"reply" { o.extend_from_slice(awk::fmt(num(x.e)).as_bytes()) } else { o.extend_from_slice(b"null") }
            o.extend_from_slice(if an.contains(&is) { b", \"answered\": true, \"files\": [" } else { b", \"answered\": false, \"files\": [" });
            for (j, p) in files.iter().enumerate() {
                if j > 0 { o.extend_from_slice(b", ") }
                o.extend_from_slice(b"{\"name\": ");
                qd(&mut o, &base(p));
                o.extend_from_slice(b", \"path\": ");
                qd(&mut o, p);
                o.push(b'}');
            }
            o.extend_from_slice(b"], \"delivered\": ");
            match dst.get(&is) {
                None => o.extend_from_slice(b"null"),
                Some((to, tb, st)) => {
                    o.extend_from_slice(b"{\"to\": ");
                    if to.is_empty() { o.extend_from_slice(b"null") } else { qd(&mut o, to) }
                    o.extend_from_slice(b", \"tab\": ");
                    if tb.is_empty() { o.extend_from_slice(b"null") } else { qd(&mut o, tb) }
                    o.extend_from_slice(b", \"state\": ");
                    qd(&mut o, if an.contains(&is) { b"answered" } else { st });
                    o.push(b'}');
                }
            }
            o.extend_from_slice(b", \"for\": ");
            if x.fo.is_empty() { o.extend_from_slice(b"null") } else { qd(&mut o, x.fo) }
            o.push(b'}');
        } else {
            let d = now as f64 - num(x.t);
            let ago = if d < 60.0 { "剛剛".to_string() } else if d < 3600.0 { format!("{} 分鐘前", awk::fmt(awk::int(d / 60.0))) } else if d < 86400.0 { format!("{} 小時前", awk::fmt(awk::int(d / 3600.0))) } else { format!("{} 天前", awk::fmt(awk::int(d / 86400.0))) };
            o.extend_from_slice(format!("#{i} ").as_bytes());
            o.extend_from_slice(if by.is_empty() { "你".as_bytes() } else { by });
            if !x.fo.is_empty() {
                o.extend_from_slice(&[ "（代 ".as_bytes(), x.fo, "）".as_bytes()].concat());
            }
            o.extend_from_slice("（".as_bytes());
            o.extend_from_slice(ago.as_bytes());
            if x.k == b"reply" {
                o.extend_from_slice(&["，回 #".as_bytes(), x.e].concat());
            } else if !an.contains(&is) {
                o.extend_from_slice("，還沒回".as_bytes());
            }
            o.extend_from_slice("）：".as_bytes());
            o.extend_from_slice(x.x);
            if !files.is_empty() {
                let b: Vec<B> = files.iter().map(|p| base(p)).collect();
                o.extend_from_slice(&["（附檔：".as_bytes(), &b.join("、".as_bytes()), "）".as_bytes()].concat());
            }
        }
        v.push(o);
    }
    v
}

/// "[#ch #N] 開工：…。分工：…": split_open's post (the split made already, said, no one to answer it)
pub(crate) fn split_said(x: &[u8]) -> bool {
    let Some(r) = x.strip_prefix(b"[#") else { return false };
    let n = r.iter().take_while(|&&c| c != b']' && c != b' ').count();
    if n == 0 || !r[n..].starts_with(b" #") {
        return false;
    }
    let r = &r[n + 2..];
    let d = r.iter().take_while(|c| c.is_ascii_digit()).count();
    // (#492 12/17: the split meeting's own 「請回自己接哪塊」 line got nudged by the patrol after the meeting was answered on the card;
    // the meeting asks its members itself)
    d > 0 && r[d..].starts_with("] 開工：".as_bytes()) && (sh::index_of(x, "。分工：".as_bytes()).is_some() || sh::index_of(x, "。請回自己接哪塊：".as_bytes()).is_some())
}

/// kit channel show NAME [--limit N] [--json]
pub fn show_main(a: &[&str]) -> i32 {
    let (mut json, mut lim, mut nm): (bool, i64, Option<&str>) = (false, 50, None);
    let mut i = 0;
    while i < a.len() {
        match a[i] {
            "--json" => {
                json = true;
                crate::sh::json_out(true);
            }
            "--limit" => {
                let v = a.get(i + 1).copied().unwrap_or("");
                if v.is_empty() || !v.bytes().all(|c| c.is_ascii_digit()) {
                    return cstop(a, &format!("--limit 只能是數字：{v}"));
                }
                if v.len() > 6 {
                    return cstop(a, &format!("--limit 太大：{v}"));
                }
                lim = sh::n10(v.as_bytes());
                i += 1;
            }
            x if nm.is_none() && !x.starts_with('-') => nm = Some(x),
            _ => return cstop(a, CUSE),
        }
        i += 1;
    }
    let Some(nm) = nm else { return cstop(a, CUSE) };
    if !sh::valid_name(nm.as_bytes()) {
        return cstop(a, &format!("頻道名稱只能有小寫英文字母、數字、-：{nm}"));
    }
    let k = Kit::from_env();
    let sh = sh::Sh::new(k.conf.clone());
    let cl = chan_lead(&k, &sh, nm.as_bytes());
    if let Some(to) = sh::chan_moves(&k.conf).get(nm.as_bytes()) {
        sh::put(true, &["kit: #".as_bytes(), nm.as_bytes(), " 併進 #".as_bytes(), to, " 了：這是它以前的訊息，新的看 kit channel show ".as_bytes(), to, b"\n"].concat());
    }
    let d = crate::nf::read(k.conf.join("notes/channels").join(format!("{nm}.tsv"))).unwrap_or_default();
    let x = chan_msgs(&d, json, lim, k.now as i64);
    let o = if json {
        let mut o = B::from(&b"{\"channel\": "[..]);
        o.extend_from_slice(&sh::json_s(nm.as_bytes()));
        o.extend_from_slice(b", \"lead\": ");
        o.extend_from_slice(&sh::json_s(&cl));
        o.extend_from_slice(b", \"lead_tab\": ");
        match sh.agent_tab_in(&cl, nm.as_bytes()).filter(|t| !t.is_empty()) {
            Some(t) => o.extend_from_slice(&sh::json_s(&t)),
            None => o.extend_from_slice(b"null"),
        }
        o.extend_from_slice(b", \"messages\": [");
        o.extend_from_slice(&x.join(&b", "[..]));
        o.extend_from_slice(b"]}\n");
        o
    } else {
        let mut o = ["#".as_bytes(), nm.as_bytes(), "　負責：".as_bytes(), &cl, b"\n"].concat();
        if x.is_empty() {
            o.extend_from_slice("（還沒有人說話）\n".as_bytes());
        }
        for l in x {
            o.extend_from_slice(&l);
            o.push(b'\n');
        }
        o
    };
    sh::put(false, &o);
    0
}

/// hc get TAB --json of each tab at once: (exit code, stdout); no hc: none
pub(crate) fn hc_gets(sh: &sh::Sh, ts: &[B]) -> Option<Vec<(Option<i32>, B)>> {
    hc_each(sh, "get", ts, &["--json"])
}

/// (#348) hc read TAB --lines 12 of each TAB at once: its screen (None: not read)
pub fn hc_reads(sh: &sh::Sh, ts: &[B]) -> Vec<Option<B>> {
    hc_each(sh, "read", ts, &["--lines", "12"]).unwrap_or_default().into_iter().map(|(c, o)| (c == Some(0)).then_some(o)).collect()
}

/// hc SUB TAB TAIL... of each TAB at once: (its exit code, its stdout)
fn hc_each(sh: &sh::Sh, sub: &str, ts: &[B], tail: &[&str]) -> Option<Vec<(Option<i32>, B)>> {
    let hc = sh.hc_path()?;
    Some(std::thread::scope(|s| {
        let hs: Vec<_> = ts
            .iter()
            .map(|t| {
                let hc = &hc;
                s.spawn(move || {
                    use crate::os::OsStrExt;
                    let o = std::process::Command::new(hc).arg(sub).arg(std::ffi::OsStr::from_bytes(t)).args(tail).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
                    match o {
                        Ok(o) => (o.status.code(), o.stdout),
                        Err(_) => (Some(127), B::new()),
                    }
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap_or((Some(1), B::new()))).collect()
    }))
}

/// task_agent_tab NAME, else addr_here NAME: its tab
fn tab_of(sh: &sh::Sh, n: &str) -> B {
    sh.agent_tab(n.as_bytes()).unwrap_or_else(|| sh.addr_here(n.as_bytes()))
}

/// tab_state of each NAME at once (kit office patrol's actions given to a name no agent answers): "NAME TAB live|shell|gone"
/// lines; live: its tab runs something not a shell (or hc can't tell), shell: only its shell, gone: hc knows no such tab (3, 4);
/// (#1028) root's cell in root's own core, whole address (root/t9) server-root on the approvers' list: live, jay's hc never sees it
/// and that machine wakes it; one no longer on the list: gone
pub fn tab_states(names: &[&str]) -> B {
    let sh = sh::Sh::new(Kit::from_env().conf);
    let ts: Vec<B> = names.iter().map(|n| tab_of(&sh, n)).collect();
    let Some(g) = hc_gets(&sh, &ts) else { return names.iter().flat_map(|n| format!("{n}\tlive\n").into_bytes()).collect() };
    let mut o = B::new();
    for ((n, t), (c, out)) in names.iter().zip(&ts).zip(g) {
        let st = match c {
            Some(3 | 4) if t.starts_with(b"root/") && sh.root_cell(t) => "live",
            Some(0) => {
                let lv = sh::leaves(&out);
                // (#509: its program ended, no shell)
                let done = lv.iter().any(|(p, v)| p.len() == 1 && p[0] == b"state" && v == b"\"finished\"");
                if done {
                    "gone"
                } else if crate::relaunch::shell(&crate::relaunch::front(&lv)) { "shell" } else { "live" }
            }
            Some(3 | 4) => "gone",
            _ => "live",
        };
        o.extend_from_slice(format!("{n}\t{st}\n").as_bytes());
    }
    o
}

/// The machine NAME's tab is on, when hc can't reach it now (its exit 5: asleep, off)
pub fn machine_off(sh: &sh::Sh, name: &[u8]) -> Option<B> {
    let t = sh.agent_tab(name).unwrap_or_else(|| sh.addr_here(name));
    let m = t[..t.iter().position(|&c| c == b'/')?].to_vec();
    (hc_gets(sh, &[t])?.first()?.0 == Some(5)).then_some(m)
}

/// held_nudge's hc get of each owner's tab at once: "OWNER US TAB US status US status_ms" of the ones hc answered
pub fn hc_status(names: &[&str]) -> B {
    let sh = sh::Sh::new(Kit::from_env().conf);
    let ts: Vec<B> = names.iter().map(|n| tab_of(&sh, n)).collect();
    let mut o = B::new();
    for ((n, t), (c, out)) in names.iter().zip(&ts).zip(hc_gets(&sh, &ts).unwrap_or_default()) {
        if c != Some(0) {
            continue;
        }
        let (mut s, mut m) = (B::new(), B::new());
        for (p, v) in sh::leaves(&out) {
            if p.len() == 1 && p[0] == b"status" {
                s = v.into_iter().filter(|&c| c != b'"').collect();
            } else if p.len() == 1 && p[0] == b"status_ms" {
                m = v;
            }
        }
        o.extend_from_slice(&[n.as_bytes(), b"\x1f", t, b"\x1f", &s, b"\x1f", &m, b"\n"].concat());
    }
    o
}

/// split_due late's scan (kit office patrol): "id TAB agent TAB tab" of each card ([0-9]*.tsv) whose split-work meeting has been
/// due ten minutes (a splitdue line, no splitend or 分工 meeting after it) and is not done; sorted
pub fn split_due_scan() -> B {
    let k = Kit::from_env();
    let now = k.now;
    let mut v: Vec<B> = Vec::new();
    let Ok(r) = crate::nf::read_dir(k.task_dir()) else { return B::new() };
    let (mut ag, mut tb) = (B::new(), B::new()); // (awk's: kept from a card before when this one has no splitdue line)
    let mut names: Vec<B> = r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.first().is_some_and(u8::is_ascii_digit) && n.ends_with(b".tsv")).collect();
    names.sort();
    for name in names {
        let d = crate::nf::read(k.task_dir().join(sh::p(&name))).unwrap_or_default();
        if d.is_empty() {
            continue;
        }
        let (mut due, mut dn) = (0f64, false);
        for l in lines(&d) {
            let f = fields(l, b'\t');
            if !sh::digits(fi(&f, 1)) || f.len() < 5 {
                continue;
            }
            match fi(&f, 2) {
                b"splitdue" => {
                    due = num(fi(&f, 1));
                    ag = fi(&f, 3).to_vec();
                    tb = fi(&f, 4).to_vec();
                }
                b"splitend" => due = 0.0,
                b"meet" if fi(&f, 5) == "分工".as_bytes() => due = 0.0,
                b"done" => dn = true,
                b"set" if fi(&f, 6) == b"state" => dn = fi(&f, 5) == b"done",
                _ => {}
            }
        }
        if due != 0.0 && !dn && now - due >= 600.0 {
            v.push([&name[..name.len() - 4], b"\t", &ag, b"\t", &tb, b"\n"].concat());
        }
    }
    v.sort();
    v.concat()
}

/// The task folder's files whose name starts with FIRST and ends .tsv (unix/kit's globs [0-9]*.tsv, [1-9]*.tsv), not empty:
/// (name less .tsv, bytes), in byte order
fn cards_glob(k: &Kit, first: std::ops::RangeInclusive<u8>) -> Vec<(B, B)> {
    let Ok(r) = crate::nf::read_dir(k.task_dir()) else { return Vec::new() };
    let mut v: Vec<(B, B)> = r
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let n = e.file_name().into_encoded_bytes();
            let s = n.strip_suffix(b".tsv")?.to_vec();
            (s.first().is_some_and(|c| first.contains(c))).then(|| (s, crate::nf::read(e.path()).unwrap_or_default()))
        })
        .filter(|(_, d)| !d.is_empty())
        .collect();
    v.sort();
    v
}
/// a card's done (its done line, a set state line after it)
fn done_of(d: &[u8], strict: bool) -> bool {
    let mut dn = false;
    for l in lines(d) {
        let f = fields(l, b'\t');
        if strict && (!sh::digits(fi(&f, 1)) || f.len() < 5) {
            continue;
        }
        if fi(&f, 2) == b"done" {
            dn = true;
        } else if fi(&f, 2) == b"set" && fi(&f, 6) == b"state" {
            dn = fi(&f, 5) == b"done";
        }
    }
    dn
}

/// kit office patrol's scans of every card (rs_part; unix/kit's bash sorts the same): done (" N N " of the cards done), event (the
/// event cards not done, a line each), take (boss_take's: "id TAB opened" of each card not done no tab has TAKE_AGE after it opened)
pub fn scan(what: &str) -> Option<B> {
    let k = Kit::from_env();
    match what {
        "done" => {
            let mut o = B::new();
            for (n, d) in cards_glob(&k, b'0'..=b'9') {
                if done_of(&d, false) {
                    o.extend_from_slice(&[b" ", &n[..]].concat());
                }
            }
            o.extend_from_slice(b" \n");
            Some(o)
        }
        "event" => {
            let mut o = B::new();
            for (n, d) in cards_glob(&k, b'1'..=b'9') {
                let ev = lines(&d).any(|l| {
                    let f = fields(l, b'\t');
                    sh::digits(fi(&f, 1)) && f.len() >= 5 && fi(&f, 2) == b"set" && fi(&f, 6) == b"event"
                });
                if ev && !done_of(&d, true) {
                    o.extend_from_slice(&[&n[..], b"\n"].concat());
                }
            }
            Some(o)
        }
        "take" => {
            let age = std::env::var("KIT_TAKE_AGE").ok().filter(|v| !v.is_empty()).map_or(14400.0, |v| num(v.as_bytes()));
            let mut v: Vec<(f64, B)> = Vec::new();
            // (#150 action 83: #536, a Natasha question's card with nothing on it but her question to jay, handed to the supervisor
            // after 4 hours) as #527's jaywait: no open action, a question to jay asked on it still asked: waiting on jay, not untaken
            let nb = std::env::var_os("KIT_RS_AS_BASH").is_none_or(|v| v.is_empty());
            let live = if nb { k.ctx().live } else { HashMap::new() };
            for (id, d) in cards_glob(&k, b'0'..=b'9') {
                if !sh::digits(&id) {
                    continue;
                }
                let (mut s, mut dn, mut gc, mut kk, mut ja): (B, bool, bool, i64, bool) = (B::new(), false, false, 0, false);
                let mut on: std::collections::HashSet<B> = Default::default();
                let mut ag: HashMap<String, bool> = HashMap::new();
                for l in lines(&d) {
                    let f = fields(l, b'\t');
                    if !sh::digits(fi(&f, 1)) || f.len() < 5 {
                        continue;
                    }
                    let kd = fi(&f, 2);
                    if kd == b"new" {
                        s = fi(&f, 1).to_vec();
                    }
                    if kd == b"done" || (kd == b"set" && fi(&f, 6) == b"state") {
                        dn = kd == b"done" || fi(&f, 5) == b"done";
                    }
                    if matches!(kd, b"take" | b"off" | b"from") {
                        let w = if !fi(&f, 3).is_empty() { fi(&f, 3).to_vec() } else { [b"@", fi(&f, 4)].concat() };
                        if kd == b"off" {
                            on.remove(&w);
                        } else {
                            on.insert(w);
                        }
                    }
                    if kd == b"act" {
                        kk += 1;
                        let o = fi(&f, 6);
                        let given = o.iter().position(|&c| c == b'|').is_some_and(|p| p + 1 < o.len());
                        ag.insert(kk.to_string(), given);
                    }
                    if kd == b"give" {
                        let g = fi(&f, 6);
                        if let Some(p) = g.iter().position(|&c| c == b'|') {
                            ag.insert(awk::fmt(num(&g[..p])), true);
                        }
                    }
                    if kd == b"actdone" {
                        ag.remove(&awk::fmt(num(fi(&f, 6))));
                    }
                    if kd == b"set" && fi(&f, 6) == b"goalcard" {
                        gc = true;
                    }
                    if kd == b"ask" && live.contains_key(fi(&f, 6)) {
                        ja = true;
                    }
                }
                if on.is_empty() && !ag.values().any(|&x| x) && !(ja && ag.is_empty()) && !dn && !gc && !s.is_empty() && k.now - num(&s) >= age {
                    v.push((num(&id), [&id[..], b"\t", &s, b"\n"].concat()));
                }
            }
            v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
            Some(v.into_iter().flat_map(|x| x.1).collect())
        }
        _ => None,
    }
}

/// HC_UNQ's unq: a JSON value's text as kit's awk reads it (a string unquoted, \n \t \r made those, \X X; null: empty)
pub(crate) fn unq(s: &[u8]) -> B {
    if !s.starts_with(b"\"") {
        return if s == b"null" { B::new() } else { s.to_vec() };
    }
    let s = if s.len() >= 2 { &s[1..s.len() - 1] } else { &s[..0] };
    let mut o = B::new();
    let mut i = 0;
    while i < s.len() {
        let mut c = s[i];
        if c == b'\\' {
            i += 1;
            c = match s.get(i) {
                Some(b'n') => b'\n',
                Some(b't') => b'\t',
                Some(b'r') => b'\r',
                Some(&x) => x,
                None => break,
            };
        }
        o.push(c);
        i += 1;
    }
    o
}

/// kit office patrol's hc ls, once for start_stuck and start_limit: "address US agent US state US status US turn US where US cwd" of
/// each terminal with an address (TAB, CR, LF, US made spaces), in hc's order; not one with `hc attach <t>` in front (hc's
/// "attach": a window on another terminal, not an agent: #351), nor one opened with root-open (#1124)
pub fn hc_ls() -> B {
    let sh = sh::Sh::new(Kit::from_env().conf);
    let (_, out, _) = sh.hc(&[b"ls", b"--json"]);
    let keys: [&[u8]; 7] = [b"address", b"agent", b"state", b"status", b"turn", b"where", b"cwd"];
    let mut rows: std::collections::BTreeMap<i64, [B; 7]> = std::collections::BTreeMap::new();
    let mut views = std::collections::BTreeSet::new();
    for (p, v) in sh::leaves(&out) {
        if p.len() != 3 || p[0] != b"terminals" {
            continue;
        }
        if p[2] == b"attach" {
            views.insert(num(&p[1]) as i64);
        }
        let Some(j) = keys.iter().position(|k| *k == p[2].as_slice()) else { continue };
        let v: B = unq(&v).into_iter().map(|c| if matches!(c, b'\t' | b'\r' | b'\n' | 0x1f) { b' ' } else { c }).collect();
        rows.entry(num(&p[1]) as i64).or_default()[j] = v;
    }
    rows.iter()
        .filter(|(i, r)| !r[0].is_empty() && !views.contains(*i))
        .filter(|(_, r)| r[1].is_empty() || r[0].contains(&b'/') || !crate::relaunch::window(&sh::leaves(&sh.hc(&[b"get", &r[0], b"--json"]).1)))
        .flat_map(|(_, r)| [r.join(&b"\x1f"[..]), b"\n".to_vec()].concat())
        .collect()
}
