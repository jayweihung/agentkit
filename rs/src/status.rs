//! kit status --json in Rust (#291): what the Kit panel and the phone ask every few seconds, the same bytes as unix/kit's
//! cmd_status. unix/kit hands it over before it reads the rest of itself. machine.yaml approvals= (signed lists, root's kind of account): the list here already, checked as
//! approvals_sig_ok does, the approved commits, what waits for the signer (sign_pending).
//! --with patrol,mine: kit office patrol|mine --json run as unix/kit (its own process), as bash runs cmd_office for them.

use crate::card::Card;
use crate::sh::*;
use crate::Kit;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
/// $(cat FILE): its bytes, the new lines at the end off; none when it is not there
fn cat_file(f: &Path) -> Option<B> {
    crate::nf::read(f).ok().map(chomp)
}
fn chomp(mut b: B) -> B {
    while b.last() == Some(&b'\n') {
        b.pop();
    }
    b
}
/// awk's NF: some field (not only blanks)
fn nf(l: &[u8]) -> bool {
    l.iter().any(|&c| !matches!(c, b' ' | b'\t'))
}
fn or_null(x: &[u8]) -> B {
    if x.is_empty() {
        b"null".to_vec()
    } else {
        json_s(x)
    }
}
/// chan_list's q: \ and " escaped, control bytes out
fn q(s: &[u8]) -> B {
    let mut o = vec![b'"'];
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            0..=0x1f => {}
            _ => o.push(c),
        }
    }
    o.push(b'"');
    o
}
/// "\n    a,\n    b\n  " of the lines with something in them (kit status's lists)
fn items(lines: &[u8]) -> B {
    let mut o = B::new();
    let mut n = 0;
    for l in lines.split(|&c| c == b'\n').filter(|l| nf(l)) {
        o.extend_from_slice(if n > 0 { b",\n    " } else { b"\n    " });
        o.extend_from_slice(l);
        n += 1;
    }
    if n > 0 {
        o.extend_from_slice(b"\n  ");
    }
    o
}
fn git(d: &Path, a: &[&str]) -> Option<B> {
    let o = Command::new("git").arg("-C").arg(d).args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| chomp(o.stdout))
}
/// head_sha DIR : HEAD when DIR is a git clone
fn head_sha(d: &Path) -> B {
    if !d.join(".git").exists() {
        return B::new();
    }
    git(d, &["rev-parse", "-q", "--verify", "HEAD"]).unwrap_or_default()
}
/// basename X [.git]
fn basename(x: &[u8], suf: &[u8]) -> B {
    let mut s = x;
    while s.len() > 1 && s.last() == Some(&b'/') {
        s = &s[..s.len() - 1];
    }
    if s == b"/" {
        return s.to_vec();
    }
    let b = &s[s.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..];
    match b.strip_suffix(suf) {
        Some(r) if !r.is_empty() && !suf.is_empty() => r.to_vec(),
        _ => b.to_vec(),
    }
}
/// is_url : scheme://..., user@host:path, host:path (git's scp form; C: a drive)
fn is_url(x: &[u8]) -> bool {
    if index_of(x, b"://").is_some() || x.iter().position(|&c| c == b'@').is_some_and(|a| x[a + 1..].contains(&b':')) {
        return true;
    }
    let drive = x.len() >= 2 && x[0].is_ascii_alphabetic() && x[1] == b':' && (x.len() == 2 || matches!(x[2], b'\\' | b'/'));
    if drive || x.starts_with(b"/") || x.starts_with(b"./") || x.starts_with(b"../") || x.starts_with(b"~") {
        return false;
    }
    match x.iter().position(|&c| c == b':') {
        Some(i) => i > 0 && !x[..i].contains(&b'/'),
        None => false,
    }
}

/// url_safe : a URL without user:password@ (to the last @ before its path; kit sync's too)
pub(crate) fn url_safe(u: &[u8]) -> B {
    if u.first().is_some_and(|c| c.is_ascii_alphabetic()) {
        let i = 1 + u[1..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"+.-".contains(c)).count();
        if u[i..].starts_with(b"://") {
            let s = i + 3;
            // (to the last @ before the path: a password with an @ in it goes whole)
            let h = u[s..].iter().position(|&c| c == b'/').unwrap_or(u.len() - s);
            if let Some(k) = u[s..s + h].iter().rposition(|&c| c == b'@') {
                return cat(&[&u[..s], &u[s + k + 1..]]);
            }
        }
    }
    u.to_vec()
}

/// yaml.awk F's lines and what it said on stderr: check.rs's yaml.awk in Rust (kit.ps1's Yaml-Lines reads the same lines)
fn yaml_of(f: &Path) -> (B, B) {
    let (l, e) = crate::check::yaml(&pb(f), &crate::nf::read(f).unwrap_or_default(), false);
    (l.iter().flat_map(|x| [&x[..], b"\n"].concat()).collect(), e.unwrap_or_default())
}
/// yget machine.yaml KEY (yaml.awk's lines): its values, a line each, and what it said on stderr
pub(crate) fn yget(conf: &Path, k: &[u8]) -> (B, B) {
    let f = conf.join("machine.yaml");
    if !f.is_file() {
        return (B::new(), B::new());
    }
    let (out, err) = yaml_of(&f);
    let mut v = B::new();
    for l in lines(&out) {
        let t = l.iter().position(|&c| c == b'\t');
        let p = &l[..t.unwrap_or(l.len())];
        if p == k || p == cat(&[k, b"[]"]).as_slice() {
            v.extend_from_slice(t.map_or(&b""[..], |t| &l[t + 1..]));
            v.push(b'\n');
        }
    }
    (chomp(v), err)
}
/// src_dir SOURCE : its checkout (a URL: under AGENTKIT_SOURCES, ~/agentkit), links resolved
pub(crate) fn src_dir(src: &[u8]) -> PathBuf {
    let ksrc = match std::env::var_os("AGENTKIT_SOURCES").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("agentkit"),
    };
    let d0 = if is_url(src) { ksrc.join(p(&basename(src, b".git"))) } else { p(src) };
    std::fs::canonicalize(&d0).ok().filter(|x| x.is_dir()).unwrap_or(d0)
}
/// KIT_LIB: kit's folder, the one this kit-rs is in (~/.local/bin/kit links to it: the link followed); Windows: kit.ps1's
/// $KitLib, the folder of the kit.ps1 that handed this over (KIT_RS_PS1), else kit-rs.exe's own (lib\ of an installed kit).
/// KIT_RS_LIB first, when it is given (a test's)
pub(crate) fn kit_lib() -> PathBuf {
    if let Some(d) = std::env::var_os("KIT_RS_LIB").filter(|v| !v.is_empty()) {
        return PathBuf::from(d);
    }
    #[cfg(windows)]
    if let Some(d) = std::env::var_os("KIT_RS_PS1").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::current_exe().ok()).and_then(|f| f.parent().map(|p| p.to_path_buf())) {
        return d;
    }
    let e = std::env::current_exe().unwrap_or_default();
    std::fs::canonicalize(&e).unwrap_or(e).parent().map(|p| p.to_path_buf()).unwrap_or_default()
}

struct St {
    kit: Kit,
    sh: Sh,
    lib: PathBuf,
    now: i64,
    lite: bool,
    fl: Option<B>,
    yaml: std::cell::OnceCell<(B, B)>,
}

impl St {
    fn want(&self, x: &str) -> bool {
        match &self.fl {
            None => true,
            Some(f) if f.is_empty() => true,
            Some(f) => index_of(&cat(&[b",", f, b","]), format!(",{x},").as_bytes()).is_some(),
        }
    }
    /// yget machine.yaml KEY (yaml.awk, as bash runs it): (its lines, what it said on stderr)
    fn yget(&self, k: &[u8]) -> (B, B) {
        let (out, err) = self.yaml.get_or_init(|| {
            let f = self.kit.conf.join("machine.yaml");
            if !f.is_file() {
                return (B::new(), B::new());
            }
            yaml_of(&f)
        });
        let mut v = B::new();
        for l in lines(out) {
            let t = l.iter().position(|&c| c == b'\t');
            let p = &l[..t.unwrap_or(l.len())];
            if p == k || p == cat(&[k, b"[]"]).as_slice() {
                v.extend_from_slice(t.map_or(&b""[..], |t| &l[t + 1..]));
                v.push(b'\n');
            }
        }
        (chomp(v), err.clone())
    }

    /// chan_list json: each channel office.conf names or a card has, in channel.order= then by name
    fn channels(&self) -> B {
        let (ob, _) = self.sh.boss();
        let conf = crate::nf::read(self.kit.conf.join("office.conf")).unwrap_or_default();
        // chan_conf: "name TAB repos TAB agents TAB lead" (a key twice: the first), sorted
        let mut seen: Vec<(B, B)> = Vec::new();
        let mut vals: Vec<((B, B), B)> = Vec::new();
        for l in lines(&conf) {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            let Some(r) = l.strip_prefix(b"channel.") else { continue };
            let nl = r.iter().take_while(|&&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-').count();
            if nl == 0 || r[0] == b'-' || r.get(nl) != Some(&b'.') {
                continue;
            }
            let (n, rest) = (&r[..nl], &r[nl + 1..]);
            let Some(f) = [&b"repos"[..], b"agents", b"lead"].into_iter().find(|f| rest.starts_with(f) && rest.get(f.len()) == Some(&b'=')) else { continue };
            let key = (n.to_vec(), f.to_vec());
            if vals.iter().any(|(k, _)| *k == key) {
                continue;
            }
            vals.push((key, rest[f.len() + 1..].to_vec()));
            if !seen.iter().any(|(x, _)| x == n) {
                seen.push((n.to_vec(), B::new()));
            }
        }
        let get = |n: &[u8], f: &[u8]| vals.iter().find(|(k, _)| k.0 == n && k.1 == f).map(|x| x.1.clone()).unwrap_or_default();
        let mv = crate::sh::chan_moves(&self.kit.conf);
        let mut cc: Vec<B> = seen.iter().filter(|(n, _)| !mv.contains_key(n)).map(|(n, _)| cat(&[n, b"\t", &get(n, b"repos"), b"\t", &get(n, b"agents"), b"\t", &get(n, b"lead")])).collect();
        cc.sort();
        // the records chan_list's awk reads: c (conf), t (each card's channel and state), l (each lead's tab)
        let mut recs: Vec<B> = cc.iter().map(|l| cat(&[b"c\t", l])).collect();
        for (n, d) in self.kit.task_files() {
            if let Some((ch, st)) = Card::from_bytes(&n, &d).chan() {
                recs.push(cat(&[b"t\t", mv.get(ch).map_or(ch, |x| x), b"\t", &st]));
            }
        }
        let mut leads: Vec<B> = Vec::new();
        for l in cc.iter().map(|l| l.as_slice()).chain(std::iter::once(&b"\x00"[..])) {
            let x = if l == b"\x00" {
                ob.clone()
            } else {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                let mut x = if f.get(3).is_some_and(|v| !v.is_empty()) { f[3] } else { f.get(2).copied().unwrap_or(b"") };
                if let Some(i) = x.iter().position(|&c| c == b',') {
                    x = &x[..i];
                }
                if x.is_empty() {
                    ob.clone()
                } else {
                    x.to_vec()
                }
            };
            if nf(&x) && !x.contains(&b'\n') && !leads.contains(&x) {
                leads.push(x);
            }
        }
        for x in &leads {
            if let Some(t) = self.sh.agent_tab(x) {
                recs.push(cat(&[b"l\t", x, b"\t", &t]));
            }
        }
        // the awk: by channel
        let mut names: Vec<B> = Vec::new();
        let (mut cf, mut lt): (Vec<(B, [B; 3])>, Vec<(B, B)>) = (Vec::new(), Vec::new());
        let mut cnt: Vec<((B, B), i64)> = Vec::new();
        for r in &recs {
            let f: Vec<&[u8]> = r.split(|&c| c == b'\t').collect();
            let g = |i: usize| f.get(i).copied().unwrap_or(b"").to_vec();
            match f[0] {
                b"c" => {
                    cf.retain(|x| x.0 != g(1));
                    cf.push((g(1), [g(2), g(3), g(4)]));
                    if !names.contains(&g(1)) {
                        names.push(g(1));
                    }
                }
                b"t" if !g(1).is_empty() => {
                    if !names.contains(&g(1)) {
                        names.push(g(1));
                    }
                    match cnt.iter_mut().find(|x| x.0 == (g(1), g(2))) {
                        Some(x) => x.1 += 1,
                        None => cnt.push(((g(1), g(2)), 1)),
                    }
                }
                b"l" => {
                    lt.retain(|x| x.0 != g(1));
                    lt.push((g(1), g(2)));
                }
                _ => {}
            }
        }
        let arr = |s: &[u8]| {
            let mut o = b"[".to_vec();
            let mut n = 0;
            for a in s.split(|&c| c == b',').filter(|a| !a.is_empty() && !s.is_empty()) {
                if n > 0 {
                    o.extend_from_slice(b", ");
                }
                o.extend_from_slice(&q(a));
                n += 1;
            }
            o.push(b']');
            o
        };
        let mut out: Vec<B> = Vec::new();
        let pa = crate::office::chan_parents(&self.kit);
        let (ord, mo) = crate::office::chan_orders(&self.kit.conf);
        for c in &names {
            let conf = cf.iter().find(|x| &x.0 == c);
            let (r, g, l) = conf.map_or((B::new(), B::new(), B::new()), |x| (x.1[0].clone(), x.1[1].clone(), x.1[2].clone()));
            let mut ld = if l.is_empty() { g.clone() } else { l };
            if let Some(i) = ld.iter().position(|&x| x == b',') {
                ld.truncate(i);
            }
            if ld.is_empty() {
                ld = ob.clone();
            }
            let mut t = B::new();
            for (i, st) in ["new", "doing", "review", "verify", "done"].iter().enumerate() {
                let k = cnt.iter().find(|x| x.0 .0 == *c && x.0 .1 == st.as_bytes()).map_or(0, |x| x.1);
                t.extend_from_slice(format!("{}\"{st}\": {k}", if i > 0 { ", " } else { "" }).as_bytes());
            }
            let ltab = lt.iter().find(|x| x.0 == ld).map_or(b"null".to_vec(), |x| q(&x.1));
            let o = cat(&[
                b"{\"name\": ",
                &q(c),
                b", \"repos\": ",
                &arr(&r),
                b", \"agents\": ",
                &arr(&g),
                b", \"configured\": ",
                if conf.is_some() { b"true" } else { b"false" },
                b", \"tasks\": {",
                &t,
                b"}, \"lead\": ",
                &q(&ld),
                b", \"lead_tab\": ",
                &ltab,
                &pa.get(c).map_or(B::new(), |p| cat(&[b", \"parent\": ", &q(p)])), // (#575: only a sub-channel has it)
                &mo.get(c).map_or(B::new(), |m| cat(&[b", \"order\": ", &arr(m)])), // (#599: only when kit channel order set it)
                b"}",
            ]);
            out.push(cat(&[&crate::office::chan_rank(&ord, c), b"\t", &o])); // (#599) in channel.order=, the rest by name
        }
        out.sort();
        let mut o = B::new();
        for l in &out {
            let x = &l[l.iter().position(|&c| c == b'\t').unwrap() + 1..];
            if !nf(x) {
                continue;
            }
            if !o.is_empty() {
                o.extend_from_slice(b", ");
            }
            o.extend_from_slice(x);
        }
        o
    }

    /// hold_conf, and hold_now: inside it (one it cannot read: inside too)
    fn hold(&self) -> (B, bool) {
        let (h, inside, _) = hold_now(&self.sh);
        (h, inside)
    }

    /// relaunch_json: the agents to start again (relaunch.tsv, their program still there); none inside hold=
    fn relaunch(&self, held: bool) -> B {
        let d = crate::nf::read(self.kit.conf.join("relaunch.tsv")).unwrap_or_default(); // (none: still the failed tries, rows_json)
        if held {
            return B::new();
        }
        if cfg!(windows) {
            return crate::relaunch::rows_json(&self.sh, &relaunch_win(&d));
        }
        let mut o: Vec<[B; 4]> = Vec::new();
        let mut rest = d.as_slice();
        while let Some(e) = rest.iter().position(|&c| c == b'\n') {
            let l = &rest[..e];
            rest = &rest[e + 1..];
            // IFS=TAB read -r a t w p: tabs at the ends off, a run of them one break, the last one takes the rest
            let mut f: Vec<B> = Vec::new();
            let mut s = l;
            while s.first() == Some(&b'\t') {
                s = &s[1..];
            }
            for k in 0..4 {
                if k == 3 {
                    let mut e = s.len();
                    while e > 0 && s[e - 1] == b'\t' {
                        e -= 1;
                    }
                    f.push(s[..e].to_vec());
                    break;
                }
                let i = s.iter().position(|&c| c == b'\t').unwrap_or(s.len());
                f.push(s[..i].to_vec());
                s = &s[i..];
                while s.first() == Some(&b'\t') {
                    s = &s[1..];
                }
            }
            let l: Vec<B> = f.into_iter().map(|x| x.into_iter().filter(|&c| c != 0).collect()).collect();
            if l[0].is_empty() {
                continue;
            }
            if !l[3].is_empty() && !Command::new("kill").arg("-0").arg(s_(&l[3])).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|x| x.success()) {
                continue;
            }
            o.push([l[0].clone(), l[1].clone(), l[2].clone(), l[3].clone()]);
        }
        crate::relaunch::rows_json(&self.sh, &o)
    }

    /// (#839) cells: each cell with something open, what it waits for in one line (its address, you|todo|wait, the words, since,
    /// eta): a question it asked jay first, then an action it can do now, then its newest wait. No open action, no question: not listed
    fn cells(&self, lines: Vec<crate::card::CellLine>) -> B {
        let mach = self.sh.office_get("machine");
        let full = |t: &[u8]| if t.contains(&b'/') || mach.is_empty() { t.to_vec() } else { cat(&[&mach, b"/", t]) };
        let mut m: std::collections::BTreeMap<B, (u8, &'static str, f64, f64, B)> = Default::default();
        let mut add = |t: B, k: &'static str, since: f64, eta: f64, x: B| {
            let r = match k { "you" => 3, "todo" => 2, _ => 1 };
            if m.get(&t).is_none_or(|o| (r, since) > (o.0, o.2)) {
                m.insert(t, (r, k, since, eta, x));
            }
        };
        let asked = crate::pending::read_all(&self.kit.pend_dir());
        let ask = |q: &crate::pending::Item| cat(&["等你回答：".as_bytes(), &crate::card::cc(&q.what, 80)]);
        for q in &asked {
            let t = if q.tab.is_empty() { self.sh.agent_tab(&q.agent).unwrap_or_default() } else { q.tab.clone() };
            if !t.is_empty() && !q.fyi {
                add(full(&t), "you", crate::awk::num(&q.at), 0.0, ask(q));
            }
        }
        let mut roles: std::collections::HashMap<B, B> = Default::default();
        for ((a, t), k, since, eta, x) in lines {
            let t = if t.is_empty() && !crate::card::unbound_management(&a, &t) { roles.entry(a).or_insert_with_key(|a| self.sh.agent_tab(a).unwrap_or_default()).clone() } else { t };
            let x = if k == "you" { asked.iter().find(|q| q.id == x).map(ask).unwrap_or_default() } else { x };
            if !t.is_empty() && !x.is_empty() {
                add(full(&t), k, since, eta, x);
            }
        }
        let ms = |v: f64| if v > 0.0 { format!("{}", (v * 1000.0) as i64) } else { "null".into() };
        m.into_iter()
            .map(|(t, (_, k, since, eta, x))| cat(&[b"{\"cell\": ", &json_s(&t), b", \"kind\": \"", k.as_bytes(), b"\", \"text\": ", &json_s(&x), format!(", \"since\": {}, \"eta\": {}}}\n", ms(since), ms(eta)).as_bytes()]))
            .collect::<Vec<B>>()
            .concat()
    }

    /// compact_json: the 自動壓縮 states of the last 30 minutes
    fn compact(&self) -> B {
        let Ok(d) = crate::nf::read(self.kit.conf.join("compact.tsv")) else { return B::new() };
        let mut o = B::new();
        for l in lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if f.len() >= 3 && digits(f[2]) && self.now as f64 - crate::awk::num(f[2]) <= 1800.0 {
                if !o.is_empty() {
                    o.extend_from_slice(b", ");
                }
                o.extend_from_slice(&cat(&[b"{\"address\": \"", f[0], b"\", \"state\": \"", f[1], b"\", \"at\": ", f[2], b"}"]));
            }
        }
        o
    }

    /// the signed list (machine.yaml approvals=, only what is here already: the clone kit sync keeps, or the folder): its
    /// "approvals" block, whether it is good, its "name sha" lines
    fn approvals(&self, ksrc: &Path) -> (B, bool, Vec<B>) {
        // (Windows: kit.ps1's M-Approvals, the first value of each)
        let first = |k: &[u8]| -> B { let v = self.yget(k).0; if cfg!(windows) { v.split(|&c| c == b'\n').find(|x| !x.is_empty()).unwrap_or(b"").to_vec() } else { chomp(v) } };
        let ap = first(b"approvals");
        if ap.is_empty() || !(self.want("self") || self.want("approvals") || self.want("pending") || self.want("sources")) {
            return (b"null".to_vec(), false, Vec::new());
        }
        let sg = first(b"signers");
        let f = if is_url(&ap) { ksrc.join(".approvals") } else { p(&ap) }.join("approved.txt");
        let ok = f.is_file() && f.with_file_name("approved.txt.sig").is_file() && p(&sg).is_file();
        let text = if ok { sig_ok(&f, &sg) } else { None };
        let field = |t: &[u8], k: &[u8]| -> B {
            lines(t).find_map(|l| {
                let w: Vec<&[u8]> = l.split(|c| matches!(c, b' ' | b'\t')).filter(|x| !x.is_empty()).collect();
                (w.first() == Some(&k)).then(|| w.get(1).map(|x| x.to_vec()).unwrap_or_default())
            }).unwrap_or_default()
        };
        let (sr, appr) = match &text {
            Some(t) => (field(t, b"serial:"), lines(t).filter_map(|l| {
                let w: Vec<&[u8]> = l.split(|c| matches!(c, b' ' | b'\t')).filter(|x| !x.is_empty()).collect();
                (w.len() == 2 && w[0][0] != b'#' && w[0] != b"serial:").then(|| l.to_vec())
            }).collect()),
            None => {
                let d = crate::nf::read(&f).unwrap_or_default();
                let d: Vec<B> = lines(&d).map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec()).collect();
                (field(&d.join(&b'\n'), b"serial:"), Vec::new())
            }
        };
        let used = crate::items::State::from_conf(&self.kit.conf).get(b"approvals", b"serial");
        let j = cat(&[b"{\"serial\": ", &json_uint(&sr), b", \"used\": ", &json_uint(&used), b", \"valid\": ", if text.is_some() { b"true" } else { b"false" }, b"}"]);
        (j, text.is_some(), appr)
    }

    fn build(&self, with: &[B]) -> B {
        // patrol and mine are their own processes (seconds each: they ask every tab): start them now, all at once, and take them at the end
        let lite = self.lite;
        let office: Vec<_> = with.iter().map(|w| { let w = w.clone(); std::thread::spawn(move || office_json(&w, lite)) }).collect();
        let (aj, valid, appr) = self.approvals(&ksrc());
        // awk -v n=NAME '$1 == n { print $2; exit }' on the approved lines (kit.ps1's Appr-Sha)
        let approved = |n: &[u8]| -> B {
            appr.iter().find_map(|l| {
                let w: Vec<&[u8]> = l.split(|c| matches!(c, b' ' | b'\t')).filter(|x| !x.is_empty()).collect();
                (w[0] == n).then(|| w[1].to_vec())
            }).unwrap_or_default()
        };
        let mut pend = B::new();
        let ver = cat_file(&self.lib.join("VERSION")).or_else(|| cat_file(&self.lib.join("../VERSION"))).unwrap_or_else(|| b"dev".to_vec());
        // (Windows: kit.ps1's $KitVersion, the file's .Trim(); [Environment]::UserName)
        let ver = if cfg!(windows) { ver.trim_ascii().to_vec() } else { ver };
        let user = if cfg!(windows) { env("USERNAME") } else { cmd_out("id", &["-un"]).unwrap_or_default() };
        let mut o = cat(&[b"{\n  \"kit\": ", &json_s(&ver), b",\n  \"api\": ", &json_s(crate::tabs::KIT_API.as_bytes()), b",\n  \"user\": ", &json_s(&user), b",\n  \"at\": ", self.now.to_string().as_bytes()]);
        let repo = cat_file(&self.lib.join(".repo")).unwrap_or_default();
        let repo = if cfg!(windows) { repo.trim_ascii().to_vec() } else { repo };
        if self.want("self") {
            let mut sf = b"null".to_vec();
            if !repo.is_empty() {
                let rp = p(&repo);
                let name = self_name(&repo);
                let rev = cat_file(&self.lib.join(".rev")).map(|r| if cfg!(windows) { r.trim_ascii().to_vec() } else { r });
                let c = rev.unwrap_or_else(|| head_sha(&rp));
                sf = cat(&[b"{\"name\": ", &json_s(&name), b", \"commit\": ", &or_null(&c), b", \"approved\": ", &or_null(&approved(&name)), b"}"]);
            }
            o.extend_from_slice(&cat(&[b",\n  \"self\": ", &sf]));
        }
        if self.want("pending") && valid {
            // what waits for the signer: kit's own clone, then each source from a URL (a valid list only: else nothing is known)
            if !repo.is_empty() {
                let name = self_name(&repo);
                pend.extend_from_slice(&sign_pending(&name, &p(&repo), &approved(&name)));
            }
            let (src, _) = self.yget(b"sources");
            for s in src.split(|&c| c == b'\n').filter(|s| !s.is_empty() && is_url(s)) {
                let name = name_of(s, b".git");
                pend.extend_from_slice(&sign_pending(&name, &sdir(s), &approved(&name)));
            }
        }
        if self.want("approvals") {
            o.extend_from_slice(&cat(&[b",\n  \"approvals\": ", &aj]));
            // (#370) kit itself only from signed versions: machine.yaml's self_update_approvals and self_update_signers, as
            // written there; only when it has either line (a line whose value is not read: null)
            let m = pb(&self.kit.conf.join("machine.yaml"));
            if crate::sync_src::SELF_UPDATE_KEYS.iter().any(|k| crate::sync_files::key_broken(&m, k)) {
                for k in crate::sync_src::SELF_UPDATE_KEYS {
                    let v = chomp(self.yget(k).0);
                    o.extend_from_slice(&cat(&[b",\n  \"", k, b"\": ", &or_null(&v)]));
                }
            }
        }
        if self.want("pending") {
            pend.extend_from_slice(&self.kit.pending_lines());
            o.extend_from_slice(&cat(&[b",\n  \"pending\": [", &items(&pend), b"]"]));
        }
        // (#839) cells: not where kit-rs is compared with bash's bytes
        let cells = self.want("cells") && env("KIT_RS_AS_BASH").is_empty();
        let mut lines = Vec::new();
        if self.want("tasks") {
            let t = self.kit.task_status_each(self.lite, |k, c| {
                if cells {
                    lines.extend(k.cell_lines(c));
                }
            });
            o.extend_from_slice(&cat(&[b",\n  \"tasks\": [", &items(&t), b"]"]));
        } else if cells {
            let c = self.kit.ctx();
            lines = self.kit.task_files().iter().flat_map(|(n, d)| crate::card::Card::from_bytes(n, d).cell_lines(&c)).collect();
        }
        if self.want("office") {
            let (ob, ok) = self.sh.boss();
            let t = if ok { self.sh.agent_tab(&ob).unwrap_or_default() } else { B::new() };
            o.extend_from_slice(&cat(&[b",\n  \"office\": {\"boss\": ", &json_s(&ob), b", \"tab\": ", &or_null(&t), b"}"]));
        }
        // (#961) the cards on another machine: which one (the Kit panel asks this machine's kit about those, not that one's), and what
        // they call this machine (their laptop/t3 is t3 here)
        let on = self.sh.office_get("tasks");
        if !on.is_empty() && self.fl.is_none() && env("KIT_RS_AS_BASH").is_empty() {
            o.extend_from_slice(&cat(&[b",\n  \"tasks_on\": ", &json_s(&on), b",\n  \"tasks_as\": ", &json_s(&self.sh.office_get("machine"))]));
        }
        if self.want("channels") {
            o.extend_from_slice(&cat(&[b",\n  \"channels\": [", &self.channels(), b"]"]));
        }
        // (#601) the Claude tokens (no token, no sha) and each Claude tab's account and model, what is not moved yet (#809, Windows
        // too: home's and the Mac's tokens are sent there); not where kit-rs is compared with bash's bytes
        if self.want("claude") && env("KIT_RS_AS_BASH").is_empty() {
            o.extend_from_slice(&crate::claude_token::status_json(&self.sh));
            // status before init must not create a configuration or probe the CLI.
            if self.sh.conf.join("machine.yaml").is_file() {
                o.extend_from_slice(b",\n  \"codex_account\": ");
                o.extend_from_slice(&crate::provider_usage::status_json(&self.sh, false));
                o.extend_from_slice(&crate::swap::status_json(&self.sh));
            }
        }
        if self.want("sources") {
            let (src, err) = self.yget(b"sources");
            put(true, &err);
            o.extend_from_slice(b",\n  \"sources\": [");
            let mut first = true;
            for s in src.split(|&c| c == b'\n').filter(|s| !s.is_empty()) {
                if !first {
                    o.push(b',');
                }
                first = false;
                let name = name_of(s, b".git");
                let d = sdir(s);
                o.extend_from_slice(&cat(&[
                    b"\n    {\"name\": ",
                    &json_s(&name),
                    b", \"source\": ",
                    &json_s(&url_safe(s)),
                    b", \"dir\": ",
                    &json_s(&pb(&d)),
                    b", \"commit\": ",
                    &or_null(&head_sha(&d)),
                    b", \"approved\": ",
                    &or_null(&approved(&name)),
                    b"}",
                ]));
            }
            o.extend_from_slice(if first { b"]" } else { b"\n  ]" });
        }
        if self.want("answered") {
            let log = crate::nf::read(self.kit.conf.join("decisions.log")).unwrap_or_default();
            o.extend_from_slice(&cat(&[b",\n  \"answered\": [", &crate::pending::answered(&log, self.now as f64, None), b"]"]));
        }
        if self.want("relaunch") {
            let (h, held) = self.hold();
            o.extend_from_slice(&cat(&[b",\n  \"hold\": ", &if held { json_s(&h) } else { b"null".to_vec() }]));
            o.extend_from_slice(&cat(&[b",\n  \"relaunch\": [", &self.relaunch(held), b"]"]));
        }
        if self.want("compact") {
            o.extend_from_slice(&cat(&[b",\n  \"compact\": [", &self.compact(), b"]"]));
        }
        if cells {
            o.extend_from_slice(&cat(&[b",\n  \"cells\": [", &items(&self.cells(lines)), b"]"]));
        }
        for (w, h) in with.iter().zip(office) {
            o.extend_from_slice(&cat(&[b",\n  \"", w, b"\": "]));
            let h = h.join().unwrap_or_default();
            o.extend_from_slice(if h.is_empty() { b"null" } else { &h });
        }
        o.extend_from_slice(b"\n}\n");
        o
    }
}
fn s_(b: &[u8]) -> String {
    s(b)
}
/// basename X [SUF]; Windows: kit.ps1's [IO.Path]::GetFileName(X.TrimEnd('/', '\\')), SUF (.git) off its end (Src-Name)
fn name_of(x: &[u8], suf: &[u8]) -> B {
    if !cfg!(windows) {
        return basename(x, suf);
    }
    let mut e = x.len();
    while e > 0 && matches!(x[e - 1], b'/' | b'\\') {
        e -= 1;
    }
    let b = &x[x[..e].iter().rposition(|&c| matches!(c, b'/' | b'\\')).map_or(0, |i| i + 1)..e];
    let b = if b.len() == 2 && b[1] == b':' { &b[2..] } else { b }; // (C: alone: GetFileName's "")
    b.strip_suffix(suf).filter(|_| !suf.is_empty()).unwrap_or(b).to_vec()
}
/// kit.ps1's Relaunch-Live and Relaunch-Json: each line with 4 fields and an address, its pid (digits) still there
fn relaunch_win(d: &[u8]) -> Vec<[B; 4]> {
    let mut o = Vec::new();
    for l in d.split(|&c| c == b'\n') {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f.len() < 4 || f[0].is_empty() || (digits(f[3]) && !crate::pending::alive(f[3])) {
            continue;
        }
        o.push([f[0].to_vec(), f[1].to_vec(), f[2].to_vec(), f[3].to_vec()]);
    }
    o
}
/// kit.ps1's $KitSrc: AGENTKIT_SOURCES, else ~/agentkit
fn ksrc() -> PathBuf {
    match std::env::var_os("AGENTKIT_SOURCES").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("agentkit"),
    }
}
/// a source's folder: src_dir; Windows: kit.ps1's Src-Dir (Canon-Dir: the folder a junction or link stands for, without \\?\)
fn sdir(s: &[u8]) -> PathBuf {
    if !cfg!(windows) {
        return src_dir(s);
    }
    let d0 = if is_url(s) { ksrc().join(p(&name_of(s, b".git"))) } else { p(s) };
    p(&crate::check::real_dir(&pb(&d0)).unwrap_or_else(|| pb(&d0)))
}
/// self's name: kit's clone's folder, else its origin's (.git off)
fn self_name(repo: &[u8]) -> B {
    let rp = p(repo);
    let mut name = name_of(repo, b"");
    if rp.join(".git").exists() {
        if let Some(u) = git(&rp, &["remote", "get-url", "origin"]).filter(|u| !u.is_empty()) {
            name = name_of(if cfg!(windows) { u.trim_ascii() } else { &u }, b".git");
        }
    }
    name
}
/// json_uint N : a number (its leading zeros off), or null
pub(crate) fn json_uint(n: &[u8]) -> B {
    if n.is_empty() || !n.iter().all(u8::is_ascii_digit) {
        return b"null".to_vec();
    }
    let i = n.iter().position(|&c| c != b'0').unwrap_or(n.len() - 1);
    n[i..].to_vec()
}
/// approvals_sig_ok FILE : FILE.sig a good signature of FILE (CR taken out of both) by SIGNERS; the bytes that were checked
/// ($(cat): its new lines at the end off). kit sync's (sync_src.rs) and a plugin signed here (sync_plugins.rs) too: one check
pub(crate) fn sig_ok(f: &Path, signers: &[u8]) -> Option<B> {
    let nocr = |x: &Path| crate::nf::read(x).ok().map(|d| d.into_iter().filter(|&c| c != b'\r').collect::<B>());
    let (a, b) = (nocr(f)?, nocr(&f.with_file_name("approved.txt.sig"))?);
    let t = crate::os::mktemp_d("kit-appr")?;
    let (tf, ts) = (t.join("f"), t.join("f.sig"));
    let sg = p(signers);
    let mut ok = None;
    if cfg!(windows) && crate::nf::write(&tf, &a).is_ok() && crate::nf::write(&ts, &b).is_ok() {
        ok = win_sig_ok(&tf, &ts, &sg).then(|| chomp(a.clone()));
    } else if !cfg!(windows) && crate::nf::write(&tf, &a).is_ok() && crate::nf::write(&ts, b).is_ok() {
        let pr = Command::new("ssh-keygen").args(["-Y", "find-principals", "-s"]).arg(&ts).arg("-f").arg(&sg).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default();
        let pr = pr.split(|&c| c == b'\n').next().unwrap_or(b"").to_vec();
        if !pr.is_empty() {
            let v = Command::new("ssh-keygen").args(["-Y", "verify", "-f"]).arg(&sg).arg("-I").arg(p(&pr)).args(["-n", "agentkit", "-s"]).arg(&ts)
                .stdin(crate::nf::File::open(&tf).map(Stdio::from).unwrap_or(Stdio::null())).stdout(Stdio::null()).stderr(Stdio::null()).status();
            if v.is_ok_and(|x| x.success()) {
                ok = Some(chomp(a));
            }
        }
    }
    let _ = crate::nf::remove_dir_all(&t);
    ok
}
/// (Windows) kit.ps1's Approvals-SigOk on the copies without CR: each principal ssh-keygen finds (else each one the signers file
/// lists), one that verifies: good; anything it cannot run or read: not
fn win_sig_ok(tf: &Path, ts: &Path, signers: &Path) -> bool {
    #[cfg(windows)]
    {
        let (sp, sg) = (pb(signers), pb(ts));
        let (c, out) = ssh_keygen(&[b"-Y", b"find-principals", b"-s", &sg, b"-f", &sp], None);
        let mut ps: Vec<B> = if c == 0 { out.split(|&c| c == b'\n').map(|x| x.trim_ascii().to_vec()).filter(|x| !x.is_empty()).take(1).collect() } else { Vec::new() };
        if ps.is_empty() {
            for l in crate::nf::read(signers).unwrap_or_default().split(|&c| c == b'\n') {
                let l = l.trim_ascii();
                if l.is_empty() || l.starts_with(b"#") {
                    continue;
                }
                let w = l.split(|c| c.is_ascii_whitespace()).next().unwrap_or(b"");
                ps.extend(w.split(|&c| c == b',').filter(|x| !x.is_empty()).map(|x| x.to_vec()));
            }
        }
        ps.iter().any(|pr| ssh_keygen(&[b"-Y", b"verify", b"-f", &sp, b"-I", pr, b"-n", b"agentkit", b"-s", &sg], Some(tf)).0 == 0)
    }
    #[cfg(unix)]
    {
        let _ = (tf, ts, signers);
        false
    }
}
/// kit.ps1's Ssh-Keygen ARGS IN: (exit code, stdout); -1: not there or it could not run. Windows: through cmd with IN given by
/// < (Win32-OpenSSH misreads a pipe), stderr to NUL
#[cfg(windows)]
fn ssh_keygen(a: &[&[u8]], inp: Option<&Path>) -> (i32, B) {
    let Some(exe) = in_path("ssh-keygen") else { return (-1, B::new()) };
    // each one quoted (cmd reads & | < > ^ ( ) outside quotes: a path with & would be cut), \ before " doubled as Ctx-Arg does
    let q = |x: &[u8]| -> B {
        let mut o = b"\"".to_vec();
        let mut bs = 0;
        for &c in x {
            if c == b'\\' {
                bs += 1;
            } else {
                if c == b'"' {
                    o.extend(std::iter::repeat_n(b'\\', bs + 1));
                }
                bs = 0;
            }
            o.push(c);
        }
        o.extend(std::iter::repeat_n(b'\\', bs));
        o.push(b'"');
        o
    };
    let args: Vec<B> = a.iter().map(|x| q(x)).collect();
    {
        use std::os::windows::process::CommandExt;
        let line = cat(&[b"/d /s /c \"\"", &pb(&exe), b"\" ", &args.join(&b' '), b" < \"", &inp.map(pb).unwrap_or_else(|| b"NUL".to_vec()), b"\" 2>NUL\""]);
        let cs = std::env::var_os("ComSpec").unwrap_or_else(|| "cmd.exe".into());
        let mut c = Command::new(cs);
        c.raw_arg(String::from_utf8_lossy(&line).into_owned()).stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_0000);
        c.output().map(|o| (o.status.code().unwrap_or(-1), o.stdout)).unwrap_or((-1, B::new()))
    }
}
/// sign_pending NAME DIR APPROVED : {"kind": "sign", ...} and a new line when the source's remote (as kit's last fetch saw it) is
/// past the commit approved.txt names: commits waiting for the signer. Nothing else
fn sign_pending(n: &[u8], d: &Path, a: &[u8]) -> B {
    if !d.join(".git").exists() {
        return B::new();
    }
    let Some(head) = ["refs/remotes/origin/HEAD", "refs/remotes/origin/main", "refs/remotes/origin/master"].iter().find_map(|r| git(d, &["rev-parse", "-q", "--verify", r])) else { return B::new() };
    if head == a {
        return B::new();
    }
    let hs = s(&head);
    let (c, since, what);
    if !a.is_empty() && git(d, &["cat-file", "-e", &format!("{}^{{commit}}", s(a))]).is_some() {
        let r = format!("{}..{hs}", s(a));
        c = git(d, &["rev-list", "--count", &r]).unwrap_or_default();
        if !std::str::from_utf8(&c).ok().and_then(|x| x.trim().parse::<i64>().ok()).is_some_and(|x| x > 0) {
            return B::new(); // (approved is ahead: nothing to sign)
        }
        since = git(d, &["log", "--format=%ct", &r]).unwrap_or_default().rsplit(|&x| x == b'\n').next().unwrap_or(b"").to_vec();
        what = cat(&[n, " 有 ".as_bytes(), &c, " 個新 commit 等核准".as_bytes()]);
    } else {
        c = git(d, &["rev-list", "--count", &hs]).unwrap_or_default();
        since = git(d, &["log", "-1", "--format=%ct", &hs]).unwrap_or_default();
        what = cat(&[n, " 還沒核准過".as_bytes()]);
    }
    // (Windows: kit.ps1's [Environment]::MachineName)
    let host = if cfg!(windows) { env("COMPUTERNAME") } else { cmd_out("hostname", &["-s"]).filter(|h| !h.is_empty()).or_else(|| cmd_out("uname", &["-n"])).unwrap_or_default() };
    cat(&[
        b"{\"kind\": \"sign\", \"name\": ", &json_s(n), b", \"what\": ", &json_s(&what), b", \"commits\": ", &json_uint(&c), b", \"head\": ", &json_s(&head),
        b", \"since\": ", &if since.is_empty() { b"null".to_vec() } else { cat(&[&since, b"000"]) }, b", \"machine\": ", &json_s(&host), b"}\n",
    ])
}

/// kit office patrol|mine --json (kit itself): its output, else nothing
fn office_json(w: &[u8], lite: bool) -> B {
    use crate::os::OsStrExt;
    if cfg!(windows) {
        // (kit.ps1's Cmd-Office in its own process: kit-rs.exe's, patrol and mine both (never 3); {"error": …}: none)
        let mut c = Command::new(std::env::current_exe().unwrap_or_default());
        c.arg("office").arg(std::ffi::OsStr::from_bytes(w)).arg("--json").stdin(Stdio::null()).stderr(Stdio::null());
        if lite {
            c.env("TASK_LITE", "1");
        }
        let h = c.output().ok().map(|o| o.stdout.trim_ascii().to_vec()).unwrap_or_default();
        return if h.starts_with(b"{\"error\"") { B::new() } else { h };
    }
    let mut c = crate::hooks::kit_self();
    c.arg("office").arg(std::ffi::OsStr::from_bytes(w)).arg("--json").stdin(Stdio::null()).stderr(Stdio::null());
    if lite {
        c.env("TASK_LITE", "1");
    }
    c.output().map(|o| chomp(o.stdout)).unwrap_or_default()
}

/// sha256 of stdin's first 16 (str_hash: sha256sum, else shasum -a 256; kit.ps1's Text-Hash, lower case)
fn str_hash(b: &[u8]) -> B {
    crate::sha::hash16(b).to_ascii_lowercase().into_bytes()
}

/// cmd_status's die: "kit: M" on stderr, {"error": …} on stdout (status prints only JSON), exit 1
fn die_json(code: &str, m: &[u8]) -> i32 {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
    put(false, &cat(&[b"{\"error\": {\"code\": ", &json_s(code.as_bytes()), b", \"message\": ", &json_s(m), b"}}\n"]));
    1
}
const USE: &str = "用法：kit status --json [--fields self,approvals,pending,tasks,office,channels,sources,answered,relaunch,compact,cells] [--lite] [--since-hash 上次的 hash] [--with patrol,mine] [--gzip]";
const BLOCKS: [&[u8]; 11] = [b"self", b"approvals", b"pending", b"tasks", b"office", b"channels", b"sources", b"answered", b"relaunch", b"compact", b"cells"];
/// cmd_status's words: (lite, --fields, --with's, --since-hash, --gzip), or its usage said (Err: exit code)
fn args(args: &[B]) -> Result<(bool, Option<B>, Vec<B>, Option<B>, bool), i32> {
    let mut gz = false;
    let (mut js, mut lite, mut fl, mut wi, mut since) = (false, cfg!(unix) && !env("TASK_LITE").is_empty(), None::<B>, Vec::<B>::new(), None::<B>);
    let sep = |c: &u8| b", \t\n".contains(c);
    let mut i = 0;
    while i < args.len() {
        let has = i + 1 < args.len();
        match args[i].as_slice() {
            b"--json" => js = true,
            b"--fields" if !has => return Err(die_json("usage", "--fields 後面要接區塊".as_bytes())),
            b"--fields" => {
                i += 1;
                fl = Some(args[i].clone());
            }
            b"--lite" => lite = true,
            b"--gzip" => gz = true,
            b"--with" if !has => return Err(die_json("usage", "--with 後面要接 patrol、mine（用 , 隔開）".as_bytes())),
            b"--with" => {
                i += 1;
                for o in args[i].split(sep).filter(|o| !o.is_empty()) {
                    if o != b"patrol" && o != b"mine" {
                        return Err(die_json("usage", &cat(&["--with 只能是 patrol、mine：".as_bytes(), o])));
                    }
                    if !wi.iter().any(|x| x == o) {
                        wi.push(o.to_vec());
                    }
                }
            }
            b"--since-hash" if !has => return Err(die_json("usage", "--since-hash 後面要接上次的 hash（第一次給空字串）".as_bytes())),
            b"--since-hash" => {
                i += 1;
                since = Some(args[i].clone());
            }
            _ => return Err(die_json("usage", USE.as_bytes())),
        }
        i += 1;
    }
    if !js {
        return Err(die_json("usage", USE.as_bytes()));
    }
    for x in fl.as_deref().unwrap_or(b"").split(sep).filter(|x| !x.is_empty()) {
        if !BLOCKS.contains(&x) {
            return Err(die_json("usage", &cat(&["--fields 沒有這一塊：".as_bytes(), x, "（有 self、approvals、pending、tasks、office、channels、sources、answered、relaunch、compact、cells）".as_bytes()])));
        }
    }
    Ok((lite, fl, wi, since, gz))
}

pub fn main(a: &[B]) -> i32 {
    // Optional second machine.exec. Never hold up tasks or pending on Codex.
    if matches!(a, [json, arg] if json == b"--json" && arg == b"--refresh-codex") {
        let conf = Kit::from_env().conf;
        if conf.join("machine.yaml").is_file() {
            let account = crate::provider_usage::status_json(&Sh::new(conf), true);
            put(false, &cat(&[b"{\"codex_account\":", &account, b"}\n"]));
        } else {
            put(false, b"{}\n");
        }
        return 0;
    }
    crate::sh::json_out(false);
    match args(a) {
        Ok((lite, fl, with, since, gz)) => run(lite, fl, &with, since, gz),
        Err(c) => c,
    }
}
/// (#1451: a phone on a slow line, 1.2 MB each time a card changed) through gzip, a sixth; without gzip here, as it is: who
/// reads tells by the first two bytes
fn out(gz: bool, b: &[u8]) {
    match if gz { gzip(b) } else { None } {
        // (as they are: put() makes each \n of text \r\n on Windows)
        Some(z) => {
            use std::io::Write;
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(&z).and_then(|_| o.flush());
        }
        None => put(false, b),
    }
}
fn gzip(b: &[u8]) -> Option<B> {
    use std::io::Write;
    let mut c = Command::new("gzip").args(["-c", "-n"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut i = c.stdin.take()?;
    let r = std::thread::scope(|s| {
        s.spawn(move || {
            let _ = i.write_all(b);
        });
        c.wait_with_output()
    });
    r.ok().filter(|o| o.status.success() && o.stdout.starts_with(&[0x1f, 0x8b])).map(|o| o.stdout)
}
fn run(lite: bool, fl: Option<B>, with: &[B], since: Option<B>, gz: bool) -> i32 {
    let kit = Kit::from_env();
    let sh = Sh::new(kit.conf.clone());
    let lib = kit_lib();
    let now = sh.now();
    let st = St { kit, sh, lib, now, lite, fl, yaml: std::cell::OnceCell::new() };
    let o = st.build(with);
    match since {
        None => out(gz, &o),
        Some(sh) => {
            let o = chomp(o);
            let mut h = B::new();
            for l in o.split(|&c| c == b'\n').filter(|l| !l.starts_with(b"  \"at\": ")) {
                h.extend_from_slice(l);
                h.push(b'\n');
            }
            let h = str_hash(&h);
            if h == sh {
                out(gz, &cat(&[b"{\"same\": true, \"hash\": \"", &h, b"\"}\n"]));
            } else {
                let body = o.strip_suffix(b"\n}").unwrap_or(&o);
                out(gz, &cat(&[body, b",\n  \"hash\": \"", &h, b"\"\n}\n"]));
            }
        }
    }
    0
}

/// hold_conf, and hold_now: inside it (one it cannot read: inside too, and said so: the third)
pub(crate) fn hold_now(sh: &Sh) -> (B, bool, bool) {
    let h = sh.office_get("hold");
    let h: Vec<&[u8]> = h.split(|&c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).collect();
    let h = h.join(&b' ');
    if h.is_empty() {
        return (h, false, false);
    }
    let t = &h[..h.iter().position(|&c| c == b' ').unwrap_or(h.len())];
    let mut d = &h[t.len()..];
    d = d.strip_prefix(b" ").unwrap_or(d);
    let d: &[u8] = if d.is_empty() { b"1-5" } else { d };
    let hm = |x: &[u8]| x.len() == 5 && x[2] == b':' && ((x[0] <= b'1' && x[0].is_ascii_digit() && x[1].is_ascii_digit()) || (x[0] == b'2' && (b'0'..=b'3').contains(&x[1]))) && (b'0'..=b'5').contains(&x[3]) && x[4].is_ascii_digit();
    let tok = t.len() == 11 && t[5] == b'-' && hm(&t[..5]) && hm(&t[6..]);
    let dok = d.len() == 3 && d[1] == b'-' && (b'1'..=b'7').contains(&d[0]) && (b'1'..=b'7').contains(&d[2]);
    if !tok || !dok {
        return (h.clone(), true, true);
    }
    let n: i64 = date(&["+%u"]).unwrap_or_default().trim().parse().unwrap_or(0);
    let (a, b) = ((d[0] - b'0') as i64, (d[2] - b'0') as i64);
    let day = if a <= b { n >= a && n <= b } else { n >= a || n <= b };
    if !day {
        return (h.clone(), false, false);
    }
    let n = date(&["+%H:%M"]).unwrap_or_default().into_bytes();
    let (a, b) = (&t[..5], &t[6..]);
    let n = n.as_slice();
    let inside = if a > b { n >= a || n <= b } else { n >= a && n <= b };
    (h.clone(), inside, false)
}

#[cfg(test)]
mod t {
    use super::*;
    // (#1451) more than a pipe holds, there and back
    #[cfg(unix)]
    #[test]
    fn gzip_there_and_back() {
        use std::io::Write;
        let b: B = (0..400_000u32).flat_map(|i| (i ^ (i >> 7)).to_le_bytes()).collect();
        let z = gzip(&b).unwrap();
        assert!(z.starts_with(&[0x1f, 0x8b]) && z.len() < b.len());
        let mut c = Command::new("gzip").arg("-dc").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut i = c.stdin.take().unwrap();
        let h = std::thread::spawn(move || i.write_all(&z).unwrap());
        assert!(c.wait_with_output().unwrap().stdout == b);
        h.join().unwrap();
    }
    #[test]
    fn small() {
        assert!(is_url(b"https://x/y.git") && is_url(b"git@h:a/b") && is_url(b"h:a/b") && !is_url(b"/a/b") && !is_url(b"C:/x") && !is_url(b"a/b:c") && !is_url(b"~/x"));
        assert_eq!(url_safe(b"https://u:p@h/x"), b"https://h/x".to_vec());
        assert_eq!(url_safe(b"git@h:x"), b"git@h:x".to_vec());
        assert_eq!(basename(b"https://h/a/kit.git", b".git"), b"kit".to_vec());
        assert_eq!(basename(b"/a/b/", b""), b"b".to_vec());
        assert_eq!(basename(b".git", b".git"), b".git".to_vec());
        assert_eq!(items(b"a\n \nb\n"), b"\n    a,\n    b\n  ".to_vec());
    }
}
