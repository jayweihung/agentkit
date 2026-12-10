//! kit office mine (#291): what waits on the owner, one list for the Kit panel and the phone, the bytes unix/kit's office_mine
//! prints (its questions, a tab's reply after an answer, the patrol's stuck cards one each, a repo's red CI run).

use crate::awk::{self, num};
use crate::card::{Patrol, B};
use crate::sh::{self, lines};
use crate::task_w::fallback;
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
    let mut t = std::fs::read(&b).unwrap_or_default();
    while t.last() == Some(&b'\n') {
        t.pop();
    }
    if sh::digits(&t) {
        let gap = std::env::var("KIT_DOWN_GAP").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "1800".into());
        let lt = bash_int(gap.as_bytes()).is_some_and(|g| n - sh::n10(&t) < g);
        if !lt {
            use std::io::Write;
            if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
                let _ = o.write_all(&[&t[..], b"\t", n.to_string().as_bytes(), b"\n"].concat());
            }
        }
    }
    let tmp = k.conf.join(format!("patrol.beat.{}", std::process::id()));
    if std::fs::write(&tmp, format!("{n}\n")).is_ok() {
        let _ = std::fs::rename(&tmp, &b);
    }
    let d = std::fs::read(&f).unwrap_or_default();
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

/// event_kinds : the kinds ever sent, "a,b," (cut -f2 | sort -u)
pub fn event_kinds(k: &Kit) -> B {
    let d = std::fs::read(k.task_dir().join("events.tsv")).unwrap_or_default();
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
        if id.is_empty() || matches!(why, b"timeup" | b"unwired" | b"splitx" | b"assigned" | b"repeat" | b"held" | b"ask") {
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

/// each repo (else who sent it): its newest finished CI run, when it is red and less than a day old
fn red(k: &Kit, now: i64) -> Vec<B> {
    let d = std::fs::read(k.task_dir().join("events.tsv")).unwrap_or_default();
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
    let Ok(log) = std::fs::read(k.conf.join("decisions.log")) else { return Vec::new() };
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
        let d = std::fs::read(&p).unwrap_or_default();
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
    let Ok(r) = std::fs::read_dir(k.task_dir()) else { return m };
    for e in r.filter_map(|e| e.ok()) {
        let name = e.file_name().into_encoded_bytes();
        let Some(n) = name.strip_suffix(b".tsv") else { continue };
        if n.is_empty() || !n[0].is_ascii_digit() || !e.path().is_file() {
            continue;
        }
        let d = std::fs::read(e.path()).unwrap_or_default();
        if d.is_empty() {
            continue;
        }
        let l = d.split(|&c| c == b'\n').next().unwrap_or(b"");
        let f = fields(l, b'\t');
        m.insert(n.to_vec(), (fi(&f, 6).to_vec(), fi(&f, 5).to_vec()));
    }
    m
}

/// kit office mine [--json] | --cleared [--json]: 0 done, else fallback's 3 (--clear, a word it does not take, a --default
/// whose time came: bash answers it first)
pub fn mine_main(a: &[&str]) -> i32 {
    let (mut json, mut cleared) = (false, false);
    for x in a {
        match *x {
            "--json" => json = true,
            "--cleared" => cleared = true,
            "--clear" => return fallback("mine-clear"),
            _ => return fallback("office-usage"),
        }
    }
    let k = Kit::from_env();
    let now = k.now as i64;
    let cf = k.task_dir().join("mine-cleared.tsv");
    let quiet = std::env::var_os("QUIET").is_some_and(|v| !v.is_empty());
    if cleared {
        let d = std::fs::read(&cf).unwrap_or_default();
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
    let items = pending::read_all(&pd);
    for p in items.iter().filter(|p| !p.def.is_empty()) {
        let raw = std::fs::read(pd.join(sh::p(&p.id))).unwrap_or_default();
        if !lines(&raw).any(|l| l.starts_with(b"\tauto\t")) {
            continue;
        }
        let au: &[u8] = if p.auto.is_empty() { b"0" } else { &p.auto };
        if bash_int(au).is_some_and(|v| v <= now) {
            return fallback("mine-expire");
        }
    }
    let files = k.task_files();
    let mut all = asks(&items, &pending::cards_index(&files));
    all.extend(replies(&k, &files, now));
    let dw = down_win(&k);
    let down = std::str::from_utf8(&dw).ok().and_then(|s| s.split_once('\t')).map(|(a, b)| (num(a.as_bytes()), num(b.as_bytes())));
    let actidle = std::env::var("TASK_ACTIDLE").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(1800.0);
    let p = Patrol { idle: 7200.0, actidle, evs: [b",", &event_kinds(&k)[..]].concat(), down, mine: true };
    all.extend(stuck(&k.task_patrol(&p)));
    all.extend(red(&k, now));
    let hd = heads(&k);
    let cl: std::collections::HashSet<B> = lines(&std::fs::read(&cf).unwrap_or_default()).map(|l| fi(&fields(l, b'\t'), 3).to_vec()).collect();
    out(&all, &hd, &cl, json, now)
}

fn out(all: &[B], hd: &HashMap<B, (B, B)>, cl: &std::collections::HashSet<B>, json: bool, now: i64) -> i32 {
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

