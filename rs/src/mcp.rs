//! unix/mcp.awk -v mode=yaml (an MCP yaml kit has, yaml.awk's lines in): its lines, byte for byte as awk under LC_ALL=C
//! prints them (T, X, R, G, P, V; E with a bad name), so kit-rs needs no awk for it (Windows has none; kit.ps1's Mcp-Read).
//! Not here: the paste's modes (json, cmd, toml) and -v pin (kit new mcp --config: gen.rs runs mcp.awk).
use crate::card::B;
use std::collections::{HashMap, HashSet};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn has(h: &[u8], n: &[u8]) -> bool {
    h.windows(n.len()).any(|w| w == n)
}
fn index(s: &[u8], c: u8) -> Option<usize> {
    s.iter().position(|&x| x == c)
}
fn num(n: usize) -> B {
    n.to_string().into_bytes()
}
/// [A-Za-z][A-Za-z0-9+.-]*:// at the start: its length
fn scheme(s: &[u8]) -> Option<usize> {
    if !s.first()?.is_ascii_alphabetic() {
        return None;
    }
    let e = 1 + s[1..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"+.-".contains(c)).count();
    s[e..].starts_with(b"://").then_some(e + 3)
}
/// ${NAME at I: where NAME ends
fn var_name(s: &[u8], i: usize) -> Option<usize> {
    if !s[i..].starts_with(b"${") || !s.get(i + 2).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') {
        return None;
    }
    Some(i + 3 + s[i + 3..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count())
}
/// match(s, /\$\{[A-Za-z_][A-Za-z0-9_]*(:-[^}]*)?\}/) (MUST: the :- part too): where it starts and ends
fn braced(s: &[u8], must: bool) -> Option<(usize, usize)> {
    (0..s.len()).find_map(|i| {
        let e = var_name(s, i)?;
        if s[e..].starts_with(b":-") {
            index(&s[e + 2..], b'}').map(|p| (i, e + 3 + p))
        } else {
            (!must && s.get(e) == Some(&b'}')).then_some((i, e + 1))
        }
    })
}
/// sec_name: a name that holds a secret (API_KEY, apiKey, X-Auth-Token, PAT, DB_PASS ...)
fn sec_name(k: &[u8]) -> bool {
    let mut s = B::new();
    for (i, &c) in k.iter().enumerate() {
        if c.is_ascii_uppercase() && i > 0 && (k[i - 1].is_ascii_lowercase() || k[i - 1].is_ascii_digit()) {
            s.push(b'_');
        }
        s.push(c.to_ascii_uppercase());
    }
    s.split(|c| !c.is_ascii_uppercase() && !c.is_ascii_digit()).any(|p| {
        ["KEY", "TOKEN", "SECRET", "PASSWORD", "PASSWD", "PASSPHRASE", "CREDENTIAL", "COOKIE", "SESSION"].iter().any(|w| has(p, w.as_bytes()))
            || matches!(p, b"PAT" | b"PASS" | b"PWD" | b"PW")
            || (has(p, b"AUTH") && p != b"AUTHOR" && p != b"AUTHORS")
    })
}
/// sec_plain: a value that is not a secret, whatever its name: empty, ${VAR}, yes/no, a number, a path, a URL
fn sec_plain(v: &[u8]) -> bool {
    v.is_empty()
        || has(v, b"${")
        || matches!(&v.to_ascii_lowercase()[..], b"true" | b"false" | b"yes" | b"no" | b"on" | b"off" | b"null" | b"none")
        || (v[0].is_ascii_digit() && v.iter().all(|c| c.is_ascii_digit() || *c == b'.'))
        || [&b"/"[..], b"~/", b"./", b"../"].iter().any(|p| v.starts_with(p))
        || (v.len() >= 3 && v[0].is_ascii_alphabetic() && v[1] == b':' && (v[2] == b'\\' || v[2] == b'/'))
        || scheme(v).is_some()
}
/// runs: how many runs of one kind of character (upper, lower, digit, other) V has
fn runs(v: &[u8]) -> usize {
    let k = |c: &u8| if c.is_ascii_uppercase() { 0 } else if c.is_ascii_lowercase() { 1 } else if c.is_ascii_digit() { 2 } else { 3 };
    v.iter().enumerate().filter(|(i, c)| *i == 0 || k(c) != k(&v[i - 1])).count()
}
/// sec_token: a value that looks like a token by itself
fn sec_token(v: &[u8]) -> bool {
    if has(v, b"${") || v.is_empty() || !v.iter().all(|c| c.is_ascii_alphanumeric() || b"_+=/.-".contains(c)) {
        return false;
    }
    let n = v.len();
    let xox = v.len() >= 5 && v.starts_with(b"xox") && b"abprs".contains(&v[3]) && v[4] == b'-';
    let pre = ["sk-", "sk_live_", "sk_test_", "rk_live_", "ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_", "glpat-", "AKIA", "ASIA", "AIza", "eyJ"].iter().find(|p| v.starts_with(p.as_bytes())).map(|p| p.len());
    if let Some(l) = pre.or(xox.then_some(5)) {
        if n - l >= 8 {
            return true;
        }
    }
    // long and random: upper and lower case and digits, mixed up (words are not: AcmeCorpProduction2024 is 7 runs in 22)
    let any = |f: fn(&u8) -> bool| v.iter().any(f);
    if n >= 20 && v[0] != b'/' && any(u8::is_ascii_uppercase) && any(u8::is_ascii_lowercase) && any(u8::is_ascii_digit) && runs(v) * 5 >= n * 2 && v.iter().filter(|c| b"._/-".contains(c)).count() <= 3 {
        return true;
    }
    n >= 32 && v.iter().all(u8::is_ascii_hexdigit) && any(u8::is_ascii_digit) && any(u8::is_ascii_alphabetic)
}
/// toupper, then gsub(/[^A-Z0-9]+/, "_")
fn under(k: &[u8]) -> B {
    let mut o = B::new();
    for c in k.to_ascii_uppercase() {
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            o.push(c);
        } else if o.last() != Some(&b'_') {
            o.push(b'_');
        }
    }
    o
}
/// vname: an option or key as a variable's name (--api-key: API_KEY)
fn vname(k: &[u8]) -> B {
    let o = under(&k[k.iter().take_while(|&&c| c == b'-').count()..]);
    let a = o.iter().take_while(|&&c| c == b'_').count();
    let e = o.len() - o[a..].iter().rev().take_while(|&&c| c == b'_').count();
    o[a..e].to_vec()
}

struct M {
    sv: B,
    out: B,
    used: HashSet<B>,
    notsec: HashSet<B>,
}
impl M {
    fn emit(&mut self, s: &[&[u8]]) {
        self.out.extend_from_slice(&s.concat());
        self.out.push(b'\n');
    }
    fn newvar(&mut self, base: &[u8]) -> B {
        let mut v = base.to_vec();
        for i in 2.. {
            if !self.used.contains(&v) {
                break;
            }
            v = cat(&[base, b"_", &num(i)]);
        }
        self.used.insert(v.clone());
        v
    }
    /// secret WHERE BASE: ${…} of a new variable (an X line, unless the yaml calls WHERE not_secret)
    fn secret(&mut self, w: &[u8], base: &[u8]) -> B {
        let v = self.newvar(base);
        if !self.notsec.contains(w) {
            self.emit(&[b"X\t", w, b"\t", &v]);
        }
        cat(&[b"${", &v, b"}"])
    }
    fn used_vars(&mut self, s: &[u8]) {
        let mut i = 0;
        while i < s.len() {
            match var_name(s, i) {
                Some(e) => {
                    self.used.insert(s[i + 2..e].to_vec());
                    i = e;
                }
                None => i += 1,
            }
        }
    }
    /// defaults: ${VAR:-default} with a secret as the default -> ${VAR} (an X line)
    fn defaults(&mut self, mut v: &[u8], w: &[u8]) -> B {
        let mut o = B::new();
        while let Some((a, e)) = braced(v, true) {
            let r = &v[a..e];
            let c = r.windows(2).position(|x| x == b":-").unwrap_or(0);
            let (nm, d) = (&r[2..c], &r[c + 2..r.len() - 1]);
            o.extend_from_slice(&v[..a]);
            if (sec_name(nm) && !sec_plain(d)) || sec_token(d) {
                if !self.notsec.contains(w) {
                    self.emit(&[b"X\t", w, b"\t", nm]);
                }
                o.extend_from_slice(&cat(&[b"${", nm, b"}"]));
            } else {
                o.extend_from_slice(r);
            }
            v = &v[e..];
        }
        cat(&[&o, v])
    }
    fn url_strip(&mut self, u: &[u8], w: &[u8]) -> B {
        let sv = self.sv.clone();
        let Some(sl) = scheme(u) else { return u.to_vec() };
        let (sch, mut rest) = u.split_at(sl);
        let mut frag: &[u8] = b"";
        if let Some(i) = index(rest, b'#') {
            (rest, frag) = rest.split_at(i);
        }
        let mut q: Option<&[u8]> = None;
        if let Some(i) = index(rest, b'?') {
            q = Some(&rest[i + 1..]);
            rest = &rest[..i];
        }
        let (auth, path) = rest.split_at(index(rest, b'/').unwrap_or(rest.len()));
        let mut a = auth.to_vec();
        if let Some(at) = auth.iter().rposition(|&c| c == b'@') {
            let ui = &auth[..at];
            let ui = match index(ui, b':') {
                Some(c) if c + 1 < ui.len() && !has(&ui[c + 1..], b"${") => cat(&[&ui[..=c], &self.secret(w, &cat(&[&sv, b"_PASSWORD"]))]),
                None if sec_token(ui) => self.secret(w, &cat(&[&sv, b"_TOKEN"])),
                _ => ui.to_vec(),
            };
            a = cat(&[&ui, &auth[at..]]);
        }
        let mut p: Vec<B> = Vec::new();
        for x in path.split(|&c| c == b'/') {
            p.push(if sec_token(x) { self.secret(w, &cat(&[&sv, b"_SECRET"])) } else { x.to_vec() });
        }
        let mut o = cat(&[sch, &a, &p.join(&b'/')]);
        if let Some(q) = q {
            let mut qs: Vec<B> = Vec::new();
            for x in q.split(|&c| c == b'&') {
                qs.push(match index(x, b'=') {
                    Some(c) if c + 1 < x.len() && !has(&x[c + 1..], b"${") && (sec_name(&x[..c]) || sec_token(&x[c + 1..])) => {
                        let s = self.secret(w, &cat(&[&sv, b"_", &vname(&x[..c])]));
                        cat(&[&x[..=c], &s])
                    }
                    _ => x.to_vec(),
                });
            }
            o = cat(&[&o, b"?", &qs.join(&b'&')]);
        }
        cat(&[&o, frag])
    }
}

/// --?[A-Za-z0-9][A-Za-z0-9_-]*= or [A-Za-z_][A-Za-z0-9_]*= at the start
fn kv_arg(v: &[u8]) -> bool {
    let rest = |s: &[u8], ok: fn(&u8) -> bool| s.iter().position(|c| !ok(c)).is_some_and(|i| s[i] == b'=');
    if v.first() == Some(&b'-') {
        let s = &v[if v.get(1) == Some(&b'-') { 2 } else { 1 }..];
        s.first().is_some_and(u8::is_ascii_alphanumeric) && rest(&s[1..], |c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
    } else {
        v.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') && rest(&v[1..], |c| c.is_ascii_alphanumeric() || *c == b'_')
    }
}
/// --?[A-Za-z] at the start
fn opt_arg(v: &[u8]) -> bool {
    v.first() == Some(&b'-') && v.get(if v.get(1) == Some(&b'-') { 2 } else { 1 }).is_some_and(u8::is_ascii_alphabetic)
}
fn npm_name(s: &[u8]) -> bool {
    let part = |p: &[u8]| p.first().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) && p.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._~-".contains(c));
    match s.strip_prefix(b"@") {
        Some(r) => index(r, b'/').is_some_and(|i| part(&r[..i]) && part(&r[i + 1..])),
        None => part(s),
    }
}
/// [0-9]+.[0-9]+.[0-9]+([-+][0-9A-Za-z.+-]+)?
fn semver(v: &[u8]) -> bool {
    let mut i = 0;
    for k in 0..3 {
        let d = v[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if d == 0 {
            return false;
        }
        i += d;
        if k < 2 {
            if v.get(i) != Some(&b'.') {
                return false;
            }
            i += 1;
        }
    }
    i == v.len() || (b"-+".contains(&v[i]) && v.len() > i + 1 && v[i + 1..].iter().all(|c| c.is_ascii_alphanumeric() || b".+-".contains(c)))
}

/// mcp_info's mcp.awk -v mode=yaml -v name=NAME, IN its input (yaml.awk's lines): its output.
/// shortcut: NAME as given, not with awk -v's backslash escapes; a file name with a \ in it, when that ever matters.
pub fn yaml_info(input: &[u8], name: &[u8]) -> B {
    let (mut env, mut hdr, mut args): (Vec<(B, B)>, Vec<(B, B)>, Vec<B>) = (Vec::new(), Vec::new(), Vec::new());
    let (mut ty, mut command, mut url) = (B::new(), B::new(), B::new());
    let mut notsec = HashSet::new();
    for l in crate::check::recs(input) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let Some(e) = index(l, b'\t') else { continue };
        let (k, v) = (&l[..e], l[e + 1..].to_vec());
        if k == b"args[]" {
            args.push(v);
        } else if let Some(k) = k.strip_prefix(b"env.") {
            env.push((k.to_vec(), v));
        } else if let Some(k) = k.strip_prefix(b"headers.") {
            hdr.push((k.to_vec(), v));
        } else if k == b"type" {
            ty = v;
        } else if k == b"command" {
            command = v;
        } else if k == b"url" {
            url = v;
        } else if k == b"not_secret[]" || k == b"not_secret" {
            notsec.insert(v);
        }
    }
    if name.is_empty() {
        return "E\tno_name\t這個設定沒有名字：請寫成 kit new mcp <名字> --config …\n".as_bytes().to_vec();
    }
    if !(name[0].is_ascii_lowercase() || name[0].is_ascii_digit()) || !name.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-') {
        return cat(&["E\tbad_name\t名字只能用小寫英文、數字和 -：".as_bytes(), name, b"\n"]);
    }
    let mut sv = under(name);
    if sv[0].is_ascii_digit() {
        sv = cat(&[b"MCP_", &sv]); // (a variable never starts with a digit)
    }
    let mut m = M { sv, out: B::new(), used: HashSet::new(), notsec };
    let t = if !ty.is_empty() { ty } else if !url.is_empty() && command.is_empty() { b"http".to_vec() } else { b"stdio".to_vec() };
    m.emit(&[b"T\t", &t]);
    for x in env.iter().map(|e| &e.1).chain(hdr.iter().map(|h| &h.1)).chain(args.iter()).chain([&url]) {
        m.used_vars(x);
    }
    // strip: first a secret as the default of a ${VAR:-…}; a field the yaml calls not_secret is put back as it was at the end
    let mut b: HashMap<B, B> = HashMap::new();
    for (k, v) in env.iter_mut() {
        let w = cat(&[b"env.", k]);
        b.insert(w.clone(), v.clone());
        *v = m.defaults(v, &w);
    }
    for (k, v) in hdr.iter_mut() {
        let w = cat(&[b"headers.", k]);
        b.insert(w.clone(), v.clone());
        *v = m.defaults(v, &w);
    }
    for (i, a) in args.iter_mut().enumerate() {
        let w = cat(&[b"args[", &num(i + 1), b"]"]);
        b.insert(w.clone(), a.clone());
        *a = m.defaults(a, &w);
    }
    b.insert(b"url".to_vec(), url.clone());
    url = m.defaults(&url, b"url");
    let sv = m.sv.clone();
    for (k, v) in env.iter_mut() {
        let w = cat(&[b"env.", k]);
        if has(v, b"${") {
            continue;
        }
        if scheme(v).is_some() {
            *v = m.url_strip(v, &w);
        } else if (sec_name(k) && !sec_plain(v)) || sec_token(v) {
            *v = m.secret(&w, k);
        }
    }
    for (k, v) in hdr.iter_mut() {
        let w = cat(&[b"headers.", k]);
        if has(v, b"${") || v.is_empty() {
            continue;
        }
        let lk = k.to_ascii_lowercase();
        if lk == b"authorization" || lk == b"proxy-authorization" {
            let p = ["Bearer", "Basic", "Token", "Bot", "bearer", "basic", "token"].iter().find(|p| v.starts_with(p.as_bytes()) && v.get(p.len()) == Some(&b' ')).map_or(0, |p| p.len() + v[p.len()..].iter().take_while(|&&c| c == b' ').count());
            *v = cat(&[&v[..p], &m.secret(&w, &cat(&[&sv, b"_TOKEN"]))]);
        } else if lk == b"cookie" {
            *v = m.secret(&w, &cat(&[&sv, b"_COOKIE"]));
        } else if (sec_name(k) && !sec_plain(v)) || sec_token(v) {
            let n = vname(k);
            *v = m.secret(&w, &cat(&[&sv, b"_", n.strip_prefix(b"X_").unwrap_or(&n)]));
        }
    }
    if !url.is_empty() {
        url = m.url_strip(&url, b"url");
    }
    let mut prev = B::new();
    for i in 0..args.len() {
        let (v, w) = (args[i].clone(), cat(&[b"args[", &num(i + 1), b"]"]));
        if has(&v, b"${") {
            prev = v;
            continue;
        }
        if scheme(&v).is_some() {
            args[i] = m.url_strip(&v, &w);
        } else if kv_arg(&v) {
            let e = index(&v, b'=').unwrap_or(0);
            let (k, x) = (&v[..e], &v[e + 1..]);
            if scheme(x).is_some() {
                args[i] = cat(&[k, b"=", &m.url_strip(x, &w)]);
            } else if (sec_name(k) && !sec_plain(x)) || sec_token(x) {
                let base = if k.starts_with(b"-") { cat(&[&sv, b"_", &vname(k)]) } else { k.to_vec() };
                args[i] = cat(&[k, b"=", &m.secret(&w, &base)]);
            }
        } else if opt_arg(&prev) && index(&prev, b'=').is_none() && !v.starts_with(b"-") && sec_name(&prev) && !sec_plain(&v) {
            args[i] = m.secret(&w, &cat(&[&sv, b"_", &vname(&prev)]));
        } else if sec_token(&v) {
            args[i] = m.secret(&w, &cat(&[&sv, b"_SECRET"]));
        }
        prev = args[i].clone();
    }
    for (k, v) in env.iter_mut() {
        let w = cat(&[b"env.", k]);
        if m.notsec.contains(&w) {
            *v = b[&w].clone();
        }
    }
    for (k, v) in hdr.iter_mut() {
        let w = cat(&[b"headers.", k]);
        if m.notsec.contains(&w) {
            *v = b[&w].clone();
        }
    }
    for (i, a) in args.iter_mut().enumerate() {
        let w = cat(&[b"args[", &num(i + 1), b"]"]);
        if m.notsec.contains(&w) {
            *a = b[&w].clone();
        }
    }
    if m.notsec.contains(&b"url"[..]) {
        url = b[&b"url"[..]].clone();
    }
    if t == b"stdio" {
        pkg(&mut m, &command, &args);
    }
    // vlist: V lines for ${VAR} without a default, over the values put together as awk does
    let mut s = B::new();
    for x in env.iter().map(|e| &e.1).chain(hdr.iter().map(|h| &h.1)).chain(args.iter()).chain([&url, &command]) {
        s.push(b' ');
        s.extend_from_slice(x);
    }
    let (mut rest, mut seen) = (&s[..], HashSet::new());
    while let Some((a, e)) = braced(rest, false) {
        let r = &rest[a + 2..e - 1];
        if !has(r, b":-") && seen.insert(r.to_vec()) {
            m.emit(&[b"V\t", r]);
        }
        rest = &rest[e..];
    }
    m.out
}

/// pkg: the R line (a program it needs), the G line (a range to look up) and the P line (its npm or PyPI package)
fn pkg(m: &mut M, command: &[u8], a: &[B]) {
    let c = command.rsplit(|&c| c == b'/' || c == b'\\').next().unwrap_or(command).to_ascii_lowercase();
    let c = [&b".exe"[..], b".cmd", b".bat"].iter().find_map(|x| c.strip_suffix(*x)).map_or(c.clone(), |x| x.to_vec());
    let python = c.strip_prefix(b"python").is_some_and(|r| r.is_empty() || r == b"3" || (r.len() > 2 && r.starts_with(b"3.") && r[2..].iter().all(u8::is_ascii_digit)));
    let need = match &c[..] {
        b"npx" | b"node" | b"npm" => "node",
        b"uvx" | b"uv" => "uv",
        b"py" => "python",
        b"docker" => "docker",
        _ if python => "python",
        _ => "",
    };
    if !need.is_empty() {
        m.emit(&[b"R\t", need.as_bytes()]);
    }
    let arg = |i: usize| a.get(i - 1).cloned().unwrap_or_default(); // (awk's A[j, i], 1 up; past the end: "")
    let (mut bad, mut nm, mut ver, mut bin, mut ex, mut argno, mut fi) = (B::new(), B::new(), B::new(), B::new(), B::new(), 0, 0);
    let kind;
    if c == b"npx" {
        kind = "npm";
        let mut spec = B::new();
        let mut i = 1;
        while i <= a.len() {
            let x = arg(i);
            if matches!(&x[..], b"-y" | b"--yes" | b"-q" | b"--quiet") {
            } else if x == b"-p" || x == b"--package" {
                i += 1;
                spec = arg(i);
                argno = i;
            } else if let Some(s) = x.strip_prefix(b"--package=") {
                spec = s.to_vec();
                argno = i;
            } else if x.starts_with(b"-") {
                bad = cat(&["npx 的 ".as_bytes(), &x, " kit 不認得".as_bytes()]);
                break;
            } else {
                if spec.is_empty() {
                    spec = x;
                    argno = i;
                } else {
                    bin = x;
                }
                fi = i + 1;
                break;
            }
            i += 1;
        }
        if bad.is_empty() && spec.is_empty() {
            return;
        }
        if !spec.is_empty() {
            match spec.iter().rposition(|&c| c == b'@').filter(|&p| p > 0) {
                Some(p) => (nm, ver) = (spec[..p].to_vec(), spec[p + 1..].to_vec()),
                None => nm = spec.clone(),
            }
            if bad.is_empty() && !npm_name(&nm) {
                bad = cat(&["套件 ".as_bytes(), &nm, " 不是 npm registry 上的名字".as_bytes()]);
            }
        }
        // a range or tag (^1, ~1.2, next): kit pins the newest version that matches it (a G line says what to look up)
        if !semver(&ver) {
            let raw = std::mem::take(&mut ver);
            if !raw.is_empty() && raw.iter().all(|c| c.is_ascii_alphanumeric() || b".^~<>=*+ |-".contains(c)) && bad.is_empty() {
                m.emit(&[b"G\t", &raw]);
            }
        }
    } else if c == b"uvx" || (c == b"uv" && arg(1) == b"tool" && arg(2) == b"run") {
        kind = "pip";
        let (mut spec, mut fno) = (B::new(), 0);
        let mut i = if c == b"uv" { 3 } else { 1 };
        while i <= a.len() {
            let x = arg(i);
            if x == b"-q" || x == b"--quiet" || x.starts_with(b"--python=") {
            } else if x == b"--from" {
                i += 1;
                spec = arg(i);
                fno = i;
            } else if let Some(s) = x.strip_prefix(b"--from=") {
                spec = s.to_vec();
                fno = i;
            } else if x == b"--python" || x == b"-p" {
                i += 1;
            } else if x.starts_with(b"-") {
                bad = cat(&["uvx 的 ".as_bytes(), &x, " kit 不幫它裝（照樣在啟動時下載）".as_bytes()]);
                break;
            } else {
                bin = x;
                argno = i;
                fi = i + 1;
                break;
            }
            i += 1;
        }
        if bad.is_empty() && bin.is_empty() {
            return;
        }
        if fno > 0 {
            argno = fno;
            bin.truncate(index(&bin, b'@').unwrap_or(bin.len()));
        } else {
            spec = std::mem::take(&mut bin);
        }
        if !spec.is_empty() {
            match spec.windows(2).position(|w| w == b"==") {
                Some(p) => (nm, ver) = (spec[..p].to_vec(), spec[p + 2..].to_vec()),
                None => match index(&spec, b'@') {
                    Some(p) => (nm, ver) = (spec[..p].to_vec(), spec[p + 1..].to_vec()),
                    None => nm = spec.clone(),
                },
            }
            if nm.ends_with(b"]") {
                if let Some(p) = nm.iter().rposition(|&c| c == b'[').filter(|&p| nm[p + 1..nm.len() - 1].iter().all(|c| c.is_ascii_alphanumeric() || b"._,-".contains(c))) {
                    ex = nm.split_off(p);
                }
            }
            let pypi = nm.first().is_some_and(u8::is_ascii_alphanumeric) && nm.last().is_some_and(u8::is_ascii_alphanumeric) && nm.iter().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(c));
            if bad.is_empty() && !pypi {
                bad = cat(&["套件 ".as_bytes(), &nm, " 不是 PyPI 上的名字".as_bytes()]);
            }
            if !(ver.first().is_some_and(u8::is_ascii_digit) && ver.iter().all(|c| c.is_ascii_alphanumeric() || b".!+".contains(c))) {
                ver.clear();
            }
            if bin.is_empty() {
                bin = nm.clone();
            }
        }
    } else {
        return;
    }
    m.emit(&[b"P\t", kind.as_bytes(), b"\t", &nm, &ex, b"\t", &ver, b"\t", &num(argno), b"\t", &bin, b"\t", &num(fi), b"\t", &bad]);
}

#[cfg(test)]
mod t {
    use super::yaml_info;
    fn s(b: &[u8]) -> String {
        String::from_utf8_lossy(b).into_owned()
    }
    #[test]
    fn like_mcp_awk() {
        let o = yaml_info(b"command\tnpx\nargs[]\t-y\nargs[]\t@scope/srv@^1.2\nargs[]\t--api-key\nargs[]\tAbC123xyz\nenv.GITHUB_TOKEN\tghp_abcdefgh12345678\nenv.HOME_DIR\t${HOME}/x\nnot_secret[]\targs[4]\n", b"gh-x");
        assert_eq!(s(&o), "T\tstdio\nX\tenv.GITHUB_TOKEN\tGITHUB_TOKEN\nR\tnode\nG\t^1.2\nP\tnpm\t@scope/srv\t\t2\t\t3\t\nV\tGITHUB_TOKEN\nV\tHOME\n");
        let o = yaml_info(b"url\thttps://u:pw@h.io/a?token=x&b=1\nheaders.Authorization\tBearer  abc\n", b"9z");
        assert_eq!(s(&o), "T\thttp\nX\theaders.Authorization\tMCP_9Z_TOKEN\nX\turl\tMCP_9Z_PASSWORD\nX\turl\tMCP_9Z_TOKEN_2\nV\tMCP_9Z_TOKEN\nV\tMCP_9Z_PASSWORD\nV\tMCP_9Z_TOKEN_2\n");
        assert_eq!(s(&yaml_info(b"", b"Bad_N")), "E\tbad_name\t名字只能用小寫英文、數字和 -：Bad_N\n");
    }
    /// the same lines as awk -f unix/mcp.awk, for many made-up yaml files (where awk is: not on Windows)
    #[test]
    fn same_as_awk() {
        use std::io::Write;
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../unix/mcp.awk");
        if !lib.is_file() || std::process::Command::new("awk").arg("BEGIN{}").status().is_err() {
            return;
        }
        let keys: &[&str] = &["command", "type", "url", "args[]", "args[]", "args[]", "args[]", "env.API_KEY", "env.apiToken", "env.DB_URL", "env.PATH_X", "headers.Authorization", "headers.Cookie", "headers.X-Api-Key", "headers.X-Author", "not_secret[]", "description"];
        let vals: &[&str] = &[
            "npx", "uvx", "uv", "tool", "run", "python3.11", "C:\\bin\\NPX.CMD", "docker", "-y", "-p", "--package=@a/b@1.2.3", "@modelcontextprotocol/server-x@latest", "pkg@~1.2", "Bad_Pkg", "--from", "mcp-srv[cli]==1.0", "x@2.0", "--python=3.11", "--weird",
            "--api-key", "--token=abcdEFGH1234ijklMNOP", "KEY=sk-abcdefgh12345", "https://user:pa55@host.io/p/0123456789abcdef0123456789abcdef?api_key=zz&x=1#f", "http://tok3nABCdef456GHIjkl789@h/x", "${HOME}", "${A:-sk_live_1234567890}", "${B:-plain}", "${C",
            "Bearer abc", "token  xyz", "AcmeCorpProduction2024", "aB3dE6gH9jK2mN5pQ8rS", "/usr/bin/x", "true", "1.2", "", "env.API_KEY", "args[2]", "url", "http", "stdio", "sse", "a b", "ghp_short", "eyJhbGciOiJIUzI1NiJ9xx",
        ];
        let mut r: u64 = 12345;
        let mut next = |n: usize| {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((r >> 33) as usize) % n
        };
        for case in 0..1500 {
            let mut input = String::new();
            for _ in 0..1 + next(9) {
                input += &format!("{}\t{}\n", keys[next(keys.len())], vals[next(vals.len())]);
            }
            let name = ["x", "my-mcp", "9a", "Bad_N", ""][next(5)];
            let mut c = std::process::Command::new("awk").env("LC_ALL", "C").arg("-f").arg(&lib).args(["-v", "mode=yaml", "-v", &format!("name={name}")]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
            c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
            let want = c.wait_with_output().unwrap().stdout;
            assert_eq!(s(&yaml_info(input.as_bytes(), name.as_bytes())), s(&want), "case {case}, name {name:?}:\n{input}");
        }
    }
}
