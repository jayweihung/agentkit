//! unix/mcp.awk -v mode=yaml (an MCP yaml kit has, yaml.awk's lines in): its lines, byte for byte as awk under LC_ALL=C
//! prints them (T, X, R, G, P, V; E with a bad name), so kit-rs needs no awk for it (Windows has none; kit.ps1's Mcp-Read).
//! paste: the paste's modes (json, cmd, toml) and -v pin, for kit new mcp --config on Windows (elsewhere gen.rs runs mcp.awk;
//! tests: the same lines as it, for many made-up pastes).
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
    strip(&mut m, &mut env, &mut hdr, &mut args, &mut url);
    if t == b"stdio" {
        pkg(&mut m, &command, &mut args, b"", &mut Vec::new());
    }
    // vlist over the values put together as awk does
    let mut s = B::new();
    for x in env.iter().map(|e| &e.1).chain(hdr.iter().map(|h| &h.1)).chain(args.iter()).chain([&url, &command]) {
        s.push(b' ');
        s.extend_from_slice(x);
    }
    vlist(&mut m, &s);
    m.out
}
/// vlist: V lines for ${VAR} without a default, each once; them joined by 、
fn vlist(m: &mut M, s: &[u8]) -> B {
    let (mut rest, mut seen, mut l) = (s, HashSet::new(), Vec::new());
    while let Some((a, e)) = braced(rest, false) {
        let r = &rest[a + 2..e - 1];
        if !has(r, b":-") && seen.insert(r.to_vec()) {
            m.emit(&[b"V\t", r]);
            l.push(r.to_vec());
        }
        rest = &rest[e..];
    }
    l.join("、".as_bytes())
}

/// strip: the secrets out of env, headers, url and args (their X lines); first a secret as the default of a ${VAR:-…}; a field
/// the yaml calls not_secret is put back as it was at the end
fn strip(m: &mut M, env: &mut [(B, B)], hdr: &mut [(B, B)], args: &mut [B], url: &mut B) {
    // first a secret as the default of a ${VAR:-…}; a field the yaml calls not_secret is put back as it was at the end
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
    *url = m.defaults(url, b"url");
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
        *url = m.url_strip(url, b"url");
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
        *url = b[&b"url"[..]].clone();
    }
}
/// pkg: the R line (a program it needs), the G line (a range to look up) and the P line (its npm or PyPI package); PIN (kit
/// looked the version up): its argument pinned to it, a W line (into WL) says so
fn pkg(m: &mut M, command: &[u8], args: &mut [B], pin: &[u8], wl: &mut Vec<B>) {
    let a: &[B] = args;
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
    let (mut pre, mut raw, mut rng, mut fno) = (B::new(), B::new(), false, 0);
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
                pre = b"--package=".to_vec();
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
            raw = std::mem::take(&mut ver);
            if !raw.is_empty() && raw.iter().all(|c| c.is_ascii_alphanumeric() || b".^~<>=*+ |-".contains(c)) && bad.is_empty() {
                rng = true;
                m.emit(&[b"G\t", &raw]);
            }
        }
    } else if c == b"uvx" || (c == b"uv" && arg(1) == b"tool" && arg(2) == b"run") {
        kind = "pip";
        let (mut spec, mut fpre) = (B::new(), B::new());
        let mut i = if c == b"uv" { 3 } else { 1 };
        while i <= a.len() {
            let x = arg(i);
            if x == b"-q" || x == b"--quiet" || x.starts_with(b"--python=") {
            } else if x == b"--from" {
                i += 1;
                spec = arg(i);
                fno = i;
                fpre.clear();
            } else if let Some(s) = x.strip_prefix(b"--from=") {
                spec = s.to_vec();
                fno = i;
                fpre = b"--from=".to_vec();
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
            pre = fpre;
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
    if !pin.is_empty() && bad.is_empty() && ver.is_empty() && argno > 0 {
        ver = pin.to_vec();
        let pip = kind == "pip";
        if let Some(x) = args.get_mut(argno - 1) {
            *x = cat(&[&pre, &nm, if pip { &ex[..] } else { &b""[..] }, if pip && fno > 0 { &b"=="[..] } else { &b"@"[..] }, &ver]);
        }
        let w = if rng {
            cat(&["套件 ".as_bytes(), &nm, " 原本寫 @".as_bytes(), &raw, "：固定在 ".as_bytes(), pin, " 版（符合 ".as_bytes(), &raw, " 的最新版本）".as_bytes()])
        } else if !raw.is_empty() {
            cat(&["套件 ".as_bytes(), &nm, " 原本寫 @".as_bytes(), &raw, "（kit 看不懂這種寫法）：改成固定在 ".as_bytes(), pin, " 版（現在最新的版本）".as_bytes()])
        } else {
            B::new()
        };
        if !w.is_empty() && !wl.contains(&w) {
            wl.push(w);
        }
    }
    m.emit(&[b"P\t", kind.as_bytes(), b"\t", &nm, &ex, b"\t", &ver, b"\t", &num(argno), b"\t", &bin, b"\t", &num(fi), b"\t", &bad]);
}

// ---------- the paste's modes (mcp.awk -v mode=json|cmd|toml [-v pin=V]), for kit new mcp --config where there is no awk ----------
#[derive(Default)]
struct Srv {
    name: B,
    ty: B,
    command: B,
    url: B,
    desc: B,
    a: std::collections::BTreeMap<i64, B>,
    an: i64,
    ca: std::collections::BTreeMap<i64, B>,
    cn: i64,
    env: Vec<(B, B)>,
    hdr: Vec<(B, B)>,
    wl: Vec<B>,
}
/// awk's state: the servers, the first error; the tokens of a line (T: kept past TN, as awk's global array); the TOML reader's
#[derive(Default)]
struct Paste {
    srv: Vec<Srv>,
    errc: B,
    errm: B,
    t: Vec<B>,
    tn: usize,
    pw: B,
    s: B,
    p: usize,
    vt: u8,
    vs: B,
    vi: Vec<B>,
    vk: Vec<B>,
    vv: Vec<B>,
    tk2: Vec<B>,
}
fn lower(s: &[u8]) -> B {
    s.to_ascii_lowercase()
}
/// norm: lower case, each run of other characters a -, none at the ends
fn norm(s: &[u8]) -> B {
    let mut o = B::new();
    for c in lower(s) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            o.push(c);
        } else if o.last() != Some(&b'-') || o.is_empty() {
            o.push(b'-');
        }
    }
    let a = o.iter().take_while(|&&c| c == b'-').count();
    let e = o.len() - o[a..].iter().rev().take_while(|&&c| c == b'-').count();
    o[a..e].to_vec()
}
fn hexv(s: &[u8]) -> i64 {
    s.iter().fold(0i64, |n, c| n.wrapping_mul(16) + b"0123456789abcdef".iter().position(|x| *x == c.to_ascii_lowercase()).map_or(-1, |i| i as i64))
}
/// utf8 N: its UTF-8 bytes, as awk's sprintf("%c") of each (the low byte past 255)
fn utf8(n: i64) -> B {
    let b = |x: i64| (x & 0xff) as u8;
    if n < 128 {
        vec![b(n)]
    } else if n < 2048 {
        vec![b(192 + n / 64), b(128 + n % 64)]
    } else if n < 65536 {
        vec![b(224 + n / 4096), b(128 + (n / 64) % 64), b(128 + n % 64)]
    } else {
        vec![b(240 + n / 262144), b(128 + (n / 4096) % 64), b(128 + (n / 64) % 64), b(128 + n % 64)]
    }
}
fn sub(s: &[u8], i: usize, n: usize) -> &[u8] {
    &s[i.min(s.len())..(i + n).min(s.len())]
}
fn junq(s: &[u8]) -> B {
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
        let c = s.get(i).copied();
        if c == Some(b'u') {
            let mut n = hexv(sub(s, i + 1, 4));
            i += 4;
            if (55296..56320).contains(&n) && sub(s, i + 1, 2) == b"\\u" {
                let lo = hexv(sub(s, i + 3, 4));
                n = 65536 + (n - 55296) * 1024 + (lo - 56320);
                i += 6;
            }
            o.extend_from_slice(&if n < 32 { vec![1] } else { utf8(n) });
        } else if matches!(c, Some(b'n' | b'r' | b't' | b'b' | b'f')) {
            o.push(1);
        } else if let Some(c) = c {
            o.push(c);
        }
        i += 1;
    }
    o
}
fn ws(c: u8) -> bool {
    c == b' ' || c == b'\t'
}
/// ^[A-Za-z_][A-Za-z0-9_]*
fn var_ok(s: &[u8]) -> bool {
    s.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') && s.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}
/// the length of [A-Za-z_][A-Za-z0-9_]* at the start
fn var_len(s: &[u8]) -> usize {
    if !s.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') {
        return 0;
    }
    s.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count()
}
/// yq: a value as kit's yaml writes it (plain, "…" or '…'); none: neither quote can hold it
fn yq(v: &[u8]) -> Option<B> {
    let first = |c: &u8| c.is_ascii_alphanumeric() || b"_$./=+-".contains(c);
    let rest = |c: &u8| c.is_ascii_alphanumeric() || b"_$./=+:{}@%~,-".contains(c);
    let word = matches!(&lower(v)[..], b"true" | b"false" | b"yes" | b"no" | b"on" | b"off" | b"null" | b"none" | b"y" | b"n");
    let num = { let r = if v.first().is_some_and(|c| b"-+.".contains(c)) { &v[1..] } else { v }; r.first().is_some_and(u8::is_ascii_digit) };
    if v.first().is_some_and(first) && v[1..].iter().all(rest) && v != b"-" && !v.ends_with(b":") && !word && !num {
        return Some(v.to_vec());
    }
    if !v.iter().any(|c| *c == b'"' || *c == b'\\') {
        return Some(cat(&[b"\"", v, b"\""]));
    }
    if !v.contains(&b'\'') {
        return Some(cat(&[b"'", v, b"'"]));
    }
    None
}
impl Paste {
    fn fail(&mut self, c: &str, m: &[u8]) {
        if self.errc.is_empty() {
            self.errc = c.as_bytes().to_vec();
            self.errm = m.to_vec();
        }
    }
    fn srv(&mut self, nm: &[u8]) -> usize {
        if let Some(j) = self.srv.iter().position(|x| x.name == nm) {
            return j;
        }
        self.srv.push(Srv { name: nm.to_vec(), ..Default::default() });
        self.srv.len() - 1
    }
    fn wn(&mut self, j: usize, w: &[u8]) {
        let l = &mut self.srv[j].wl;
        if !l.iter().any(|x| x == w) {
            l.push(w.to_vec());
        }
    }
    fn setenv(&mut self, j: usize, k: &[u8], v: &[u8]) {
        if !var_ok(k) {
            return self.wn(j, &cat(&["env 的 ".as_bytes(), k, " 不是環境變數的名字，略過".as_bytes()]));
        }
        let e = &mut self.srv[j].env;
        match e.iter_mut().find(|x| x.0 == k) {
            Some(x) => x.1 = v.to_vec(),
            None => e.push((k.to_vec(), v.to_vec())),
        }
    }
    fn sethdr(&mut self, j: usize, k: &[u8], v: &[u8]) {
        let a = v.iter().take_while(|c| ws(**c)).count();
        let v = &v[a..v.len() - v[a..].iter().rev().take_while(|c| ws(**c)).count()];
        if k.is_empty() || !k.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-') {
            return self.wn(j, &cat(&["header ".as_bytes(), k, " 的名字 kit 寫不下，略過".as_bytes()]));
        }
        let h = &mut self.srv[j].hdr;
        match h.iter_mut().find(|x| lower(&x.0) == lower(k)) {
            Some(x) => x.1 = v.to_vec(),
            None => h.push((k.to_vec(), v.to_vec())),
        }
    }
    fn settype(&mut self, j: usize, t: &[u8]) {
        let l = lower(t);
        match &l[..] {
            b"stdio" | b"http" | b"sse" => self.srv[j].ty = l.clone(),
            b"streamable-http" | b"streamable_http" | b"streamablehttp" | b"https" => self.srv[j].ty = b"http".to_vec(),
            _ => self.fail("bad_config", &cat(&["不認得的 type：".as_bytes(), t, "（只能是 stdio、http、sse）".as_bytes()])),
        }
    }
    fn ctl(&mut self, s: B) -> B {
        if s.iter().any(|&c| (1..=31).contains(&c) || c == 127) {
            self.fail("bad_config", "值裡有控制字元（換行、TAB 這些），kit 不收".as_bytes());
        }
        s
    }
    fn tk(&self, i: usize) -> B {
        self.t.get(i).cloned().unwrap_or_default()
    }

    // ---------- JSON (json.awk leaves: keys TAB-joined, TAB, raw value) ----------
    fn load_json(&mut self, ln: &[B]) {
        let wrap = |k: &[u8]| matches!(k, b"mcpServers" | b"servers" | b"mcp_servers");
        let mut form: &[u8] = b"";
        for l in ln {
            let k: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if k.len() < 2 {
                continue;
            }
            if wrap(k[0]) {
                form = b"wrap";
            } else if form.is_empty() && matches!(k[0], b"command" | b"url" | b"type" | b"args" | b"env" | b"headers" | b"serverUrl" | b"httpUrl" | b"transport") {
                form = b"bare";
            }
        }
        for l in ln {
            let k: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let n = k.len();
            if n < 2 {
                continue;
            }
            let (nm, p): (&[u8], usize) = match form {
                b"wrap" if !wrap(k[0]) || n < 4 => continue,
                b"wrap" => (k[1], 2),
                b"bare" => (b"", 0),
                _ if n < 3 => continue,
                _ => (k[0], 1),
            };
            let j = self.srv(nm);
            self.jfield(j, &k, p, n);
        }
    }
    fn jfield(&mut self, j: usize, k: &[&[u8]], p: usize, n: usize) {
        let (f, raw, d) = (k[p], k[n - 1], n - 1 - p);
        if raw.first().is_some_and(|c| *c == b'[' || *c == b'{') {
            if !matches!(f, b"args" | b"env" | b"headers" | b"command") {
                self.wn(j, &cat(&["略過 ".as_bytes(), f, "（kit 不帶這個設定）".as_bytes()]));
            }
            return;
        }
        let v = if raw.first() != Some(&b'"') {
            if raw == b"null" { B::new() } else { raw.to_vec() }
        } else {
            let u = junq(&raw[1.min(raw.len())..raw.len().saturating_sub(1).max(1.min(raw.len()))]);
            self.ctl(u)
        };
        let idx = || crate::awk::num(k[p + 1]) as i64;
        match f {
            b"type" | b"transport" => {
                if d == 1 {
                    self.settype(j, &v);
                }
            }
            b"command" => {
                if d == 1 {
                    self.srv[j].command = v;
                } else if d == 2 {
                    let i = idx();
                    let s = &mut self.srv[j];
                    s.ca.insert(i, v);
                    s.cn = s.cn.max(i);
                }
            }
            b"args" => {
                if d == 2 {
                    let i = idx();
                    let s = &mut self.srv[j];
                    s.a.insert(i, v);
                    s.an = s.an.max(i);
                }
            }
            b"env" => {
                if d == 2 {
                    self.setenv(j, k[p + 1], &v);
                }
            }
            b"headers" => {
                if d == 2 {
                    self.sethdr(j, k[p + 1], &v);
                }
            }
            b"url" | b"serverUrl" | b"httpUrl" => {
                if d == 1 {
                    self.srv[j].url = v;
                }
            }
            b"description" => {
                if d == 1 {
                    self.srv[j].desc = v;
                }
            }
            b"disabled" if v == b"true" => self.wn(j, "原本是停用的（disabled），kit 照樣帶進來".as_bytes()),
            _ => self.wn(j, &cat(&["略過 ".as_bytes(), f, "（kit 不帶這個設定）".as_bytes()])),
        }
    }

    // ---------- claude mcp add / codex mcp add lines ----------
    fn load_cmd(&mut self, ln: &[B]) {
        let mut l = B::new();
        for x in ln {
            let e = &x[..x.len() - x.iter().rev().take_while(|c| ws(**c)).count()];
            if e.last().is_some_and(|c| b"\\`^".contains(c)) {
                l.extend_from_slice(&e[..e.len() - 1]);
                l.push(b' ');
                continue;
            }
            l.extend_from_slice(e);
            let t = &l[l.iter().take_while(|c| ws(**c)).count()..];
            let te = &t[..t.len() - t.iter().rev().take_while(|c| ws(**c)).count()];
            let prompt = te == b"$" || te == b">" || (te.starts_with(b"PS") && te.ends_with(b">") && !te[2..te.len() - 1].contains(&b'>'));
            if t.is_empty() || t[0] == b'#' || prompt {
                l.clear();
                continue;
            }
            let s = std::mem::take(&mut l);
            self.cmdline(&s);
            if !self.errc.is_empty() {
                return;
            }
        }
        if !l.is_empty() {
            self.cmdline(&l);
        }
    }
    /// at a $ (index I): what it means, where to go on
    fn dollar(&mut self, s: &[u8], i: usize) -> (B, usize) {
        let r = &s[i..];
        if r.starts_with(b"$(") {
            self.fail("bad_config", "不接受 $( ) 指令替換".as_bytes());
            return (B::new(), s.len());
        }
        if let Some((0, e)) = braced(r, false).filter(|x| x.0 == 0) {
            return (r[..e].to_vec(), i + e);
        }
        if let Some(x) = r.strip_prefix(b"$env:") {
            let n = var_len(x);
            if n > 0 {
                return (cat(&[b"${", &x[..n], b"}"]), i + 5 + n);
            }
        }
        let n = var_len(&r[1..]);
        if n > 0 {
            return (cat(&[b"${", &r[1..1 + n], b"}"]), i + 1 + n);
        }
        (b"$".to_vec(), i + 1)
    }
    fn tokenize(&mut self, s: &[u8]) {
        self.tn = 0;
        let (mut w, mut inw, n) = (B::new(), false, s.len());
        let mut i = 0;
        let push = |me: &mut Paste, w: &mut B| {
            me.tn += 1;
            if me.t.len() <= me.tn {
                me.t.resize(me.tn + 1, B::new());
            }
            me.t[me.tn] = std::mem::take(w);
        };
        while i < n {
            let c = s[i];
            if ws(c) {
                if inw {
                    push(self, &mut w);
                    inw = false;
                }
                i += 1;
                continue;
            }
            inw = true;
            if c == b'\'' {
                let Some(j) = s[i + 1..].iter().position(|&x| x == b'\'') else { return self.fail("bad_config", "引號沒有關好".as_bytes()) };
                w.extend_from_slice(&s[i + 1..i + 1 + j]);
                i += j + 2;
                continue;
            }
            if c == b'"' {
                i += 1;
                while i < n && s[i] != b'"' {
                    let c = s[i];
                    if c == b'\\' && s.get(i + 1).is_some_and(|x| b"\"\\$`".contains(x)) {
                        w.push(s[i + 1]);
                        i += 2;
                        continue;
                    }
                    if c == b'`' {
                        return self.fail("bad_config", "不接受 ` 指令替換".as_bytes());
                    }
                    if c == b'$' {
                        let (v, e) = self.dollar(s, i);
                        w.extend_from_slice(&v);
                        i = e;
                        continue;
                    }
                    w.push(c);
                    i += 1;
                }
                if i >= n {
                    return self.fail("bad_config", "引號沒有關好".as_bytes());
                }
                i += 1;
                continue;
            }
            if c == b'\\' && s.get(i + 1).is_some_and(|x| b" \"'\\$".contains(x)) {
                w.push(s[i + 1]);
                i += 2;
                continue;
            }
            if c == b'`' {
                return self.fail("bad_config", "不接受 ` 指令替換".as_bytes());
            }
            if c == b'$' {
                let (v, e) = self.dollar(s, i);
                w.extend_from_slice(&v);
                i = e;
                continue;
            }
            if c == b'%' {
                let k = var_len(&s[i + 1..]);
                if k > 0 && s.get(i + 1 + k) == Some(&b'%') {
                    w.extend_from_slice(&cat(&[b"${", &s[i + 1..i + 1 + k], b"}"]));
                    i += k + 2;
                    continue;
                }
            }
            if b";&|<>()".contains(&c) {
                return self.fail("bad_config", "只接受 claude mcp add 或 codex mcp add（不接受 ; & | < > 這些）".as_bytes());
            }
            w.push(c);
            i += 1;
        }
        if inw {
            push(self, &mut w);
        }
    }
    fn cmdline(&mut self, s: &[u8]) {
        self.tokenize(s);
        if !self.errc.is_empty() || self.tn == 0 {
            return;
        }
        let mut p = 1;
        if matches!(&self.tk(1)[..], b"$" | b">") {
            p += 1;
        }
        let t = self.tk(p);
        let mut prog = &t[t.iter().rposition(|&c| c == b'/' || c == b'\\').map_or(0, |i| i + 1)..];
        if prog.ends_with(b".exe") || prog.ends_with(b".cmd") {
            prog = &prog[..prog.len() - 4];
        }
        let prog = prog.to_vec();
        if (prog != b"claude" && prog != b"codex") || self.tk(p + 1) != b"mcp" {
            return self.fail("bad_config", "看不懂貼上的內容：只接受 JSON、Codex 的 config.toml、claude mcp add 或 codex mcp add".as_bytes());
        }
        if self.tk(p + 2) == b"add-json" {
            return self.fail("bad_config", "claude mcp add-json：請直接貼它的 JSON（存成檔案）".as_bytes());
        }
        if self.tk(p + 2) != b"add" {
            return self.fail("bad_config", &cat(&["只接受 ".as_bytes(), &prog, " mcp add".as_bytes()]));
        }
        if prog == b"claude" {
            self.claude_add(p + 3)
        } else {
            self.codex_add(p + 3)
        }
    }
    /// opt T: the option, its value (--x=v), whether it had one
    fn opt(t: &[u8]) -> (B, B, bool) {
        if t.starts_with(b"--") {
            if let Some(e) = t.iter().position(|&c| c == b'=') {
                return (t[..e].to_vec(), t[e + 1..].to_vec(), true);
            }
        }
        (t.to_vec(), B::new(), false)
    }
    fn kv_env(&mut self, j: usize, s: &[u8]) {
        match s.iter().position(|&c| c == b'=') {
            None => self.fail("bad_config", "--env 要寫成 名字=值".as_bytes()),
            Some(e) => self.setenv(j, &s[..e], &s[e + 1..]),
        }
    }
    fn kv_hdr(&mut self, j: usize, s: &[u8]) {
        match s.iter().position(|&c| c == b':') {
            None => self.fail("bad_config", "--header 要寫成 \"名字: 值\"".as_bytes()),
            Some(e) => self.sethdr(j, &s[..e], &s[e + 1..]),
        }
    }
    fn claude_add(&mut self, mut p: usize) {
        let (mut ps, mut tr, mut pe, mut ph): (Vec<B>, B, Vec<B>, Vec<B>) = (Vec::new(), B::new(), Vec::new(), Vec::new());
        let tn = self.tn;
        let env_w = |x: &[u8]| x.iter().position(|&c| c == b'=').is_some_and(|e| var_ok(&x[..e]));
        let hdr_w = |x: &[u8]| x.iter().position(|&c| c == b':').is_some_and(|e| e > 0 && x[..e].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-'));
        while p <= tn {
            let t = self.tk(p);
            if t == b"--" {
                p += 1;
                break;
            }
            let (oo, ov, oh) = Self::opt(&t);
            if t.starts_with(b"-") && (ps.len() < 2 || matches!(&oo[..], b"-t" | b"--transport" | b"-s" | b"--scope" | b"-e" | b"--env" | b"-H" | b"--header")) {
                match &oo[..] {
                    b"-t" | b"--transport" => {
                        tr = if oh { ov } else { p += 1; self.tk(p) };
                    }
                    b"-s" | b"--scope" => {
                        if !oh {
                            p += 1;
                        }
                    }
                    b"-e" | b"--env" => {
                        if oh {
                            pe.push(ov);
                        } else {
                            while p < tn && env_w(&self.tk(p + 1)) {
                                p += 1;
                                pe.push(self.tk(p));
                            }
                        }
                    }
                    b"-H" | b"--header" => {
                        if oh {
                            ph.push(ov);
                        } else {
                            while p < tn && hdr_w(&self.tk(p + 1)) {
                                p += 1;
                                ph.push(self.tk(p));
                            }
                        }
                    }
                    b"--client-id" | b"--callback-port" => {
                        if !oh {
                            p += 1;
                        }
                        self.pw.extend_from_slice(&cat(&[&oo, b" "]));
                    }
                    b"--client-secret" => self.pw.extend_from_slice(&cat(&[&oo, b" "])),
                    _ => return self.fail("bad_config", &cat(&["claude mcp add 的 ".as_bytes(), &oo, " kit 不認得".as_bytes()])),
                }
                p += 1;
                continue;
            }
            ps.push(t);
            p += 1;
        }
        let mut l: Vec<B> = ps.iter().skip(1).cloned().collect();
        while p <= tn {
            l.push(self.tk(p));
            p += 1;
        }
        if ps.is_empty() || l.is_empty() {
            return self.fail("bad_config", "claude mcp add 要有名字和要跑的程式（或網址）".as_bytes());
        }
        let j = self.srv(&ps[0]);
        for x in &pe {
            self.kv_env(j, x);
        }
        for x in &ph {
            self.kv_hdr(j, x);
        }
        if !self.pw.is_empty() {
            let w = cat(&["略過 ".as_bytes(), &self.pw, "（OAuth 的設定 kit 不帶，第一次連線時 Claude 會自己問）".as_bytes()]);
            self.wn(j, &w);
            self.pw.clear();
        }
        if !tr.is_empty() {
            self.settype(j, &tr);
        } else if l[0].starts_with(b"http://") || l[0].starts_with(b"https://") {
            self.srv[j].ty = b"http".to_vec();
        }
        if matches!(&self.srv[j].ty[..], b"http" | b"sse") {
            self.srv[j].url = l[0].clone();
            if l.len() > 1 {
                self.wn(j, "網址後面多的參數略過".as_bytes());
            }
        } else {
            let s = &mut self.srv[j];
            s.command = l[0].clone();
            for x in &l[1..] {
                s.an += 1;
                s.a.insert(s.an, x.clone());
            }
        }
    }
    fn codex_add(&mut self, mut p: usize) {
        let (mut nm, mut url, mut bv, mut e3): (B, B, B, Vec<B>) = (B::new(), B::new(), B::new(), Vec::new());
        let tn = self.tn;
        while p <= tn {
            let t = self.tk(p);
            if t == b"--" {
                p += 1;
                break;
            }
            if t.starts_with(b"-") {
                let (oo, ov, oh) = Self::opt(&t);
                let mut val = || if oh { ov.clone() } else { p += 1; self.tk(p) };
                match &oo[..] {
                    b"--env" => e3.push(val()),
                    b"--url" => url = val(),
                    b"--bearer-token-env-var" => bv = val(),
                    _ => return self.fail("bad_config", &cat(&["codex mcp add 的 ".as_bytes(), &oo, " kit 不認得".as_bytes()])),
                }
                p += 1;
                continue;
            }
            if nm.is_empty() {
                nm = t;
                p += 1;
                continue;
            }
            break;
        }
        if nm.is_empty() {
            return self.fail("bad_config", "codex mcp add 要有名字".as_bytes());
        }
        let j = self.srv(&nm);
        for x in &e3 {
            self.kv_env(j, x);
        }
        if !url.is_empty() {
            self.srv[j].ty = b"http".to_vec();
            self.srv[j].url = url;
            if !bv.is_empty() {
                self.sethdr(j, b"Authorization", &cat(&[b"Bearer ${", &bv, b"}"]));
            }
            if p <= tn {
                self.wn(j, "網址後面多的參數略過".as_bytes());
            }
            return;
        }
        if p > tn {
            return self.fail("bad_config", "codex mcp add 要有 -- 後面要跑的程式（或 --url）".as_bytes());
        }
        let c = self.tk(p);
        let rest: Vec<B> = (p + 1..=tn).map(|i| self.tk(i)).collect();
        let s = &mut self.srv[j];
        s.command = c;
        for x in rest {
            s.an += 1;
            s.a.insert(s.an, x);
        }
    }

    // ---------- Codex config.toml ----------
    fn c(&self) -> u8 {
        self.s.get(self.p).copied().unwrap_or(0)
    }
    fn tws(&mut self) {
        while self.p < self.s.len() && b" \t\r".contains(&self.s[self.p]) {
            self.p += 1;
        }
    }
    fn teol(&mut self) {
        while self.p < self.s.len() && self.s[self.p] != b'\n' {
            self.p += 1;
        }
    }
    fn tgap(&mut self) {
        while self.p < self.s.len() {
            if b" \t\r\n,".contains(&self.s[self.p]) {
                self.p += 1;
            } else if self.s[self.p] == b'#' {
                self.teol();
            } else {
                break;
            }
        }
    }
    /// the keys there (a.b."c"), into K from its start: how many
    fn tkeys(&mut self, k: &mut Vec<B>) -> usize {
        let mut n = 0;
        loop {
            self.tws();
            let c = self.c();
            let key = if c == b'"' || c == b'\'' {
                self.tstr()
            } else {
                let m = self.s[self.p.min(self.s.len())..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_' || **c == b'-').count();
                if m == 0 {
                    return n;
                }
                self.p += m;
                self.s[self.p - m..self.p].to_vec()
            };
            if k.len() <= n {
                k.resize(n + 1, B::new());
            }
            k[n] = key;
            n += 1;
            self.tws();
            if self.c() != b'.' {
                return n;
            }
            self.p += 1;
        }
    }
    fn tstr(&mut self) -> B {
        let q = self.c();
        self.p += 1;
        let mut o = B::new();
        if sub(&self.s, self.p, 2) == [q, q] {
            self.fail("bad_config", "config.toml 的多行字串 kit 看不懂".as_bytes());
            return B::new();
        }
        while self.p < self.s.len() {
            let c = self.s[self.p];
            if c == q {
                self.p += 1;
                return self.ctl(o);
            }
            if c == b'\n' {
                break;
            }
            if q == b'"' && c == b'\\' {
                self.p += 1;
                let c = self.c();
                if c == b'u' || c == b'U' {
                    let n = if c == b'u' { 4 } else { 8 };
                    o.extend_from_slice(&utf8(hexv(sub(&self.s, self.p + 1, n))));
                    self.p += n + 1;
                    continue;
                }
                if c != 0 && b"nrtbf".contains(&c) {
                    o.push(1);
                } else if c != 0 {
                    o.push(c);
                }
                self.p += 1;
                continue;
            }
            o.push(c);
            self.p += 1;
        }
        self.fail("bad_config", "config.toml 的引號沒有關好".as_bytes());
        B::new()
    }
    fn tscalar(&mut self) -> B {
        let c = self.c();
        if c == b'"' || c == b'\'' {
            return self.tstr();
        }
        let m = self.s[self.p.min(self.s.len())..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"_.:+-".contains(c)).count();
        if m > 0 {
            self.p += m;
            return self.s[self.p - m..self.p].to_vec();
        }
        self.fail("bad_config", "config.toml 有 kit 看不懂的值".as_bytes());
        B::new()
    }
    fn tval(&mut self) {
        let c = self.c();
        self.vi.clear();
        self.vk.clear();
        self.vv.clear();
        if c == b'[' {
            self.vt = b'a';
            self.p += 1;
            loop {
                self.tgap();
                if self.c() == b']' {
                    self.p += 1;
                    return;
                }
                if self.p >= self.s.len() || !self.errc.is_empty() {
                    return self.fail("bad_config", "config.toml 的 [ ] 沒寫好".as_bytes());
                }
                let v = self.tscalar();
                self.vi.push(v);
            }
        }
        if c == b'{' {
            self.vt = b't';
            self.p += 1;
            loop {
                self.tgap();
                if self.c() == b'}' {
                    self.p += 1;
                    return;
                }
                if self.p >= self.s.len() || !self.errc.is_empty() {
                    return self.fail("bad_config", "config.toml 的 { } 沒寫好".as_bytes());
                }
                let mut tk2 = std::mem::take(&mut self.tk2);
                self.tkeys(&mut tk2);
                let k = tk2.first().cloned().unwrap_or_default();
                self.tk2 = tk2;
                self.tws();
                if self.c() != b'=' {
                    return self.fail("bad_config", "config.toml 的 { } 沒寫好".as_bytes());
                }
                self.p += 1;
                self.tws();
                let v = self.tscalar();
                self.vk.push(k);
                self.vv.push(v);
            }
        }
        self.vt = b's';
        self.vs = self.tscalar();
    }
    fn load_toml(&mut self, ln: &[B]) {
        self.s = ln.iter().flat_map(|l| cat(&[l, b"\n"])).collect();
        self.p = 0;
        let (mut tk, mut tn, mut k): (Vec<B>, usize, Vec<B>) = (Vec::new(), 0, Vec::new());
        while self.p < self.s.len() {
            self.tws();
            if self.p >= self.s.len() {
                break;
            }
            let c = self.c();
            if c == b'\n' {
                self.p += 1;
                continue;
            }
            if c == b'#' {
                self.teol();
                continue;
            }
            if c == b'[' {
                self.p += 1;
                if self.c() == b'[' {
                    return self.fail("bad_config", "config.toml 的 [[ ]] kit 看不懂".as_bytes());
                }
                tn = self.tkeys(&mut tk);
                self.tws();
                if self.c() != b']' {
                    return self.fail("bad_config", "config.toml 的 [ ] 沒寫好".as_bytes());
                }
                self.p += 1;
                self.teol();
                continue;
            }
            let n = self.tkeys(&mut k);
            self.tws();
            if self.c() != b'=' {
                return self.fail("bad_config", "config.toml 看不懂（要是 名字 = 值）".as_bytes());
            }
            self.p += 1;
            self.tws();
            self.tval();
            if !self.errc.is_empty() {
                return;
            }
            let kk: Vec<B> = tk[..tn].iter().chain(k[..n].iter()).cloned().collect();
            self.tassign(&kk);
            self.teol();
        }
    }
    fn tassign(&mut self, k: &[B]) {
        let n = k.len();
        if n < 3 || k[0] != b"mcp_servers" {
            return;
        }
        let j = self.srv(&k[1]);
        let f = &k[2][..];
        let (vs, vi, vk, vv) = (self.vs.clone(), self.vi.clone(), self.vk.clone(), self.vv.clone());
        let skip = cat(&["略過 ".as_bytes(), f, "（kit 不帶這個設定）".as_bytes()]);
        if n == 4 && self.vt == b's' {
            return match f {
                b"env" => self.setenv(j, &k[3], &vs),
                b"http_headers" => self.sethdr(j, &k[3], &vs),
                b"env_http_headers" => self.sethdr(j, &k[3], &cat(&[b"${", &vs, b"}"])),
                _ => self.wn(j, &skip),
            };
        }
        if n != 3 {
            return;
        }
        match (f, self.vt) {
            (b"command", b's') => self.srv[j].command = vs,
            (b"args", b'a') => {
                let s = &mut self.srv[j];
                for x in vi {
                    s.an += 1;
                    s.a.insert(s.an, x);
                }
            }
            (b"url", b's') => self.srv[j].url = vs,
            (b"env", b't') => {
                for (a, b) in vk.iter().zip(&vv) {
                    self.setenv(j, a, b);
                }
            }
            (b"env_vars", b'a') => {
                for a in &vi {
                    self.setenv(j, a, &cat(&[b"${", a, b"}"]));
                }
            }
            (b"http_headers", b't') => {
                for (a, b) in vk.iter().zip(&vv) {
                    self.sethdr(j, a, b);
                }
            }
            (b"env_http_headers", b't') => {
                for (a, b) in vk.iter().zip(&vv) {
                    self.sethdr(j, a, &cat(&[b"${", b, b"}"]));
                }
            }
            (b"bearer_token_env_var", b's') => self.sethdr(j, b"Authorization", &cat(&[b"Bearer ${", &vs, b"}"])),
            (b"enabled", _) if vs == b"false" => self.wn(j, "原本是停用的（enabled = false），kit 照樣帶進來".as_bytes()),
            _ => self.wn(j, &skip),
        }
    }

    /// finish J: the chosen server's lines (N, T, R, G, P, X, V, Y, W)
    fn finish(&mut self, j: usize, name: &[u8], pin: &[u8], sv: B) -> B {
        let mut s = std::mem::take(&mut self.srv[j]);
        let mut args: Vec<B> = (1..=s.an).map(|i| s.a.get(&i).cloned().unwrap_or_default()).collect();
        if s.cn > 0 {
            let ca: Vec<B> = (1..=s.cn).map(|i| s.ca.get(&i).cloned().unwrap_or_default()).collect();
            args = ca[1..].iter().cloned().chain(args).collect();
            s.command = ca[0].clone();
        }
        let t = if !s.ty.is_empty() { s.ty.clone() } else if !s.url.is_empty() && s.command.is_empty() { b"http".to_vec() } else { b"stdio".to_vec() };
        let wn = |s: &mut Srv, w: &str| {
            if !s.wl.iter().any(|x| x == w.as_bytes()) {
                s.wl.push(w.as_bytes().to_vec());
            }
        };
        if t == b"stdio" {
            if s.command.is_empty() {
                self.fail("bad_config", "少了要跑的程式（command）".as_bytes());
                return B::new();
            }
            if !s.url.is_empty() {
                wn(&mut s, "有 command 也有 url：kit 只帶 command");
            }
            if !s.hdr.is_empty() {
                wn(&mut s, "要跑程式的 MCP 不用 headers，略過");
                s.hdr.clear();
            }
        } else {
            if s.url.is_empty() {
                self.fail("bad_config", "少了網址（url）".as_bytes());
                return B::new();
            }
            if !s.command.is_empty() {
                wn(&mut s, "有 url 也有 command：kit 只帶 url");
            }
            if !s.env.is_empty() {
                wn(&mut s, "網址的 MCP 不用 env，略過");
                s.env.clear();
            }
            args.clear();
            s.command.clear();
        }
        let mut m = M { sv, out: B::new(), used: HashSet::new(), notsec: HashSet::new() };
        for x in s.env.iter().map(|e| e.1.clone()).chain(s.hdr.iter().map(|h| h.1.clone())).chain(args.iter().cloned()).collect::<Vec<B>>() {
            self.ctl(x.clone());
            m.used_vars(&x);
        }
        for x in [s.url.clone(), s.command.clone(), s.desc.clone()] {
            self.ctl(x);
        }
        m.used_vars(&s.url);
        if !self.errc.is_empty() {
            return B::new();
        }
        m.emit(&[b"N\t", name]);
        m.emit(&[b"T\t", &t]);
        if t == b"stdio" {
            pkg(&mut m, &s.command, &mut args, pin, &mut s.wl);
        }
        strip(&mut m, &mut s.env, &mut s.hdr, &mut args, &mut s.url);
        let mut y = B::new();
        let mut q = |v: &[u8]| match yq(v) {
            Some(x) => x,
            None => {
                self.fail("bad_config", "有個值同時有 ' 和 \" 或 \\，kit 的 yaml 寫不下".as_bytes());
                B::new()
            }
        };
        if !s.desc.is_empty() {
            y.extend_from_slice(&cat(&[b"description: ", &q(&s.desc), b"\n"]));
        }
        if t != b"stdio" {
            y.extend_from_slice(&cat(&[b"type: ", &t, b"\nurl: ", &q(&s.url), b"\n"]));
            if !s.hdr.is_empty() {
                y.extend_from_slice(b"headers:\n");
                for (k, v) in &s.hdr {
                    y.extend_from_slice(&cat(&[b"  ", k, b": ", &q(v), b"\n"]));
                }
            }
        } else {
            y.extend_from_slice(&cat(&[b"command: ", &q(&s.command), b"\n"]));
            if args.is_empty() {
                y.extend_from_slice(b"args: []\n");
            } else {
                y.extend_from_slice(b"args:\n");
                for a in &args {
                    y.extend_from_slice(&cat(&[b"  - ", &q(a), b"\n"]));
                }
            }
            if !s.env.is_empty() {
                y.extend_from_slice(b"env:\n");
                for (k, v) in &s.env {
                    y.extend_from_slice(&cat(&[b"  ", k, b": ", &q(v), b"\n"]));
                }
            }
        }
        let nv = vlist(&mut m, &y);
        let mut h = "# 用 kit new mcp --config 從貼上的設定建立。${名字} 是環境變數：值不放在這裡，每台電腦自己設定。\n".as_bytes().to_vec();
        if !nv.is_empty() {
            h.extend_from_slice(&cat(&["# 要先設定的環境變數：".as_bytes(), &nv, b"\n"]));
        }
        for l in sh_lines(&cat(&[&h, &y])) {
            m.emit(&[b"Y\t", l]);
        }
        for w in &s.wl {
            m.emit(&[b"W\t", w]);
        }
        m.out
    }
}
fn sh_lines(s: &[u8]) -> impl Iterator<Item = &[u8]> {
    s.strip_suffix(b"\n").unwrap_or(s).split(|&c| c == b'\n')
}

/// mcp.awk -v mode=FORM (json: json.awk's leaves; cmd; toml) -v name=NAME [-v pin=PIN], INPUT its input: its output
pub fn paste(form: &str, input: &[u8], name: &[u8], pin: &[u8]) -> B {
    let ln: Vec<B> = if input.is_empty() { Vec::new() } else { input.strip_suffix(b"\n").unwrap_or(input).split(|&c| c == b'\n').map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec()).collect() };
    let mut p = Paste::default();
    match form {
        "json" => p.load_json(&ln),
        "cmd" => p.load_cmd(&ln),
        _ => p.load_toml(&ln),
    }
    let e = |p: &Paste| cat(&[b"E\t", &p.errc, b"\t", &p.errm, b"\n"]);
    if !p.errc.is_empty() {
        return e(&p);
    }
    let ns = p.srv.len();
    if ns == 0 {
        p.fail("bad_config", "貼上的內容裡找不到 MCP server 的設定".as_bytes());
        return e(&p);
    }
    let lst = |p: &Paste| -> B { p.srv.iter().flat_map(|s| cat(&[b"L\t", &s.name, b"\n"])).collect() };
    let mut j = 0;
    if ns > 1 {
        if name.is_empty() {
            return cat(&["E\tseveral_servers\t貼上的設定有 ".as_bytes(), ns.to_string().as_bytes(), " 個 MCP server，請在 kit new mcp 後面寫要哪一個的名字\n".as_bytes(), &lst(&p)]);
        }
        match p.srv.iter().rposition(|s| s.name == name || norm(&s.name) == name) {
            Some(x) => j = x,
            None => return cat(&["E\tnot_found\t貼上的設定裡沒有 ".as_bytes(), name, b"\n", &lst(&p)]),
        }
    }
    let n = if name.is_empty() { norm(&p.srv[j].name) } else { name.to_vec() };
    if n.is_empty() {
        p.fail("no_name", "這個設定沒有名字：請寫成 kit new mcp <名字> --config …".as_bytes());
    }
    if !(n.first().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) && n.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')) {
        p.fail("bad_name", &cat(&["名字只能用小寫英文、數字和 -：".as_bytes(), &n]));
    }
    if !p.errc.is_empty() {
        return e(&p);
    }
    let mut sv = under(&n);
    if sv.first().is_some_and(u8::is_ascii_digit) {
        sv = cat(&[b"MCP_", &sv]);
    }
    let o = p.finish(j, &n, pin, sv);
    if !p.errc.is_empty() {
        return e(&p);
    }
    o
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
    /// kit new mcp --config's pastes (json: json.awk's leaves; cmd; toml), names and pins: the same lines as awk -f unix/mcp.awk
    #[test]
    fn paste_same_as_awk() {
        use std::io::Write;
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../unix/mcp.awk");
        if !lib.is_file() || std::process::Command::new("awk").arg("BEGIN{}").status().is_err() {
            return;
        }
        let mut r: u64 = 4242;
        let mut next = |n: usize| {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((r >> 33) as usize) % n
        };
        let toks: &[&str] = &[
            "claude", "claude", "codex", "mcp", "mcp", "add", "add", "add-json", "--", "-e", "--env", "FOO=bar", "API_KEY=sk-abcdefgh12345", "-H", "--header", "Authorization: Bearer abc", "X-Api-Key: zzz", "-t", "--transport", "http", "sse",
            "stdio", "weird", "-s", "user", "--scope=project", "--client-id", "cid", "--client-secret", "--url", "https://h.io/mcp?token=AbC123xyzQwErTy12345", "--bearer-token-env-var", "TOK", "npx", "-y", "@scope/pkg@^1.2", "pkg@latest",
            "uvx", "--from", "srv[cli]==1.0", "srv@2", "node", "x.js", "'quoted arg'", "\"dq $HOME x\"", "$env:PATH", "%APPDATA%", "${X:-y}", "$(rm)", "a;b", "`x`", "\\ ", "my-srv", "My_Srv", "https://u:pw@h.io/x", "--api-key",
            "AbC123xyzQwErTy12345XX", "C:\\bin\\claude.exe", "/usr/bin/codex", "$", ">", "--weird", "--env=A=1", "--header=X: y", "--transport=sse", "-p", "--package=@a/b@1.2.3", "\"unclosed", "'unclosed", "\"a\\\"b\"", "x$", "$9",
        ];
        let tomls: &[&str] = &[
            "[mcp_servers.x]", "[mcp_servers.\"y z\"]", "command = \"npx\"", "args = [\"-y\", \"pkg@1.0.0\", 'x']", "args = [\"--api-key\", \"AbC123xyzQwErTy12345XX\"]", "env = { API_KEY = \"sk-abcdefgh12345\", B = \"1\" }", "url = \"https://h/x\"",
            "env_vars = [\"A\", \"B\"]", "http_headers = { Authorization = \"Bearer x\" }", "env_http_headers = { X = \"Y\" }", "bearer_token_env_var = \"T\"", "enabled = false", "startup_timeout_sec = 10", "mcp_servers.z.command = \"uvx\"",
            "mcp_servers.z.args = [\"srv==1.0\"]", "[[x]]", "a = \"\"\"", "s = \"unterminated", "k = @", "[mcp_servers.x.env]", "API_TOKEN = \"ghp_abcdefgh12345678\"", "# c", "x.y = 'lit\\n'", "q = \"\\u00e9\\t\"", "arr = [1, 2,", "t = { a = 1",
            "", "  ", "[mcp_servers.w]", "command = 'docker'", "args = [ # c\n 'run', ]", "type = \"http\"", "[other]", "command = \"x\"", "[mcp_servers.x", "= 1", "url = \"https://a:b@h/p\"",
        ];
        let vals: &[&str] = &[
            "\"npx\"", "\"uvx\"", "\"node\"", "\"-y\"", "\"@scope/srv@^1.2\"", "\"pkg@next\"", "\"srv[x]==1.0\"", "\"--api-key\"", "\"AbC123xyzQwErTy12345XX\"", "\"https://h.io/x?api_key=zz\"", "\"sk-abcdefgh12345\"", "\"${HOME}/x\"",
            "\"a\\nb\"", "\"\\u00e9\\ud83d\\ude00\"", "\"Bearer abc\"", "true", "5", "null", "\"stdio\"", "\"http\"", "\"streamable-http\"", "\"bogus\"", "\"it's \\\"q\\\"\"", "\"\"", "\"x:\"", "\"yes\"", "\"1.5\"", "\"--x=y\"",
        ];
        let keys: &[&str] = &["command", "command", "args", "args", "env", "headers", "type", "url", "serverUrl", "transport", "disabled", "description", "timeout", "cwd", "x"];
        let json = |next: &mut dyn FnMut(usize) -> usize| -> String {
            let srv = |next: &mut dyn FnMut(usize) -> usize| -> String {
                let mut f = Vec::new();
                for _ in 0..1 + next(6) {
                    let k = keys[next(keys.len())];
                    let v = match k {
                        "args" | "command" if next(3) > 0 => format!("[{}]", (0..next(4)).map(|_| vals[next(vals.len())]).collect::<Vec<_>>().join(", ")),
                        "env" | "headers" => format!("{{{}}}", (0..next(3)).map(|i| format!("\"{}\": {}", ["API_KEY", "Authorization", "X-Token", "bad key", "B", "Cookie"][(i + next(6)) % 6], vals[next(vals.len())])).collect::<Vec<_>>().join(", ")),
                        "x" => "{\"a\": 1}".to_string(),
                        _ => vals[next(vals.len())].to_string(),
                    };
                    f.push(format!("\"{k}\": {v}"));
                }
                format!("{{{}}}", f.join(", "))
            };
            let names = ["x", "my-srv", "My Srv", "y_z"];
            match next(3) {
                0 => srv(next),
                1 => format!("{{\"mcpServers\": {{{}}}}}", (0..1 + next(2)).map(|i| format!("\"{}\": {}", names[(i + next(4)) % 4], srv(next))).collect::<Vec<_>>().join(", ")),
                _ => format!("{{{}}}", (0..1 + next(2)).map(|i| format!("\"{}\": {}", names[(i + next(4)) % 4], srv(next))).collect::<Vec<_>>().join(", ")),
            }
        };
        let mut seen = std::collections::HashMap::new(); // (each form: how many gave a yaml, a package pinned, an error)
        for case in 0..3000 {
            let form = ["json", "cmd", "toml"][case % 3];
            let pkgs = ["npx -y @scope/pkg@^1.2", "npx pkg@latest --api-key AbC123xyzQwErTy12345XX", "uvx srv@2", "uvx --from srv[cli]==1.0 srv", "node x.js", "npx --package=@a/b next-bin", "https://h.io/mcp?token=AbC123xyzQwErTy12345"];
            let good = next(2) == 0;
            let input: Vec<u8> = match form {
                "json" if good => {
                    let (c, a): (&str, &[&str]) = [("npx", &["-y", "pkg@^1.2", "--token", "AbC123xyzQwErTy12345XX"][..]), ("uvx", &["--from", "srv==1.0", "srv"]), ("npx", &["@s/p@next"]), ("node", &["x.js"])][next(4)];
                    let srv = format!("{{\"command\": \"{c}\", \"args\": [{}], \"env\": {{\"API_KEY\": \"sk-abcdefgh12345\", \"B\": \"${{X:-ghp_abcdefgh12345678}}\"}}}}", a.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(", "));
                    crate::json::Doc::parse(format!("{{\"mcpServers\": {{\"x\": {srv}}}}}").as_bytes()).unwrap().leaves()
                }
                "cmd" if good => {
                    let opts = ["-e API_KEY=sk-abcdefgh12345", "-e A=1 B=2", "-H \"Authorization: Bearer abc\"", "-t sse", "-s user", "--client-id cid", ""];
                    let p = pkgs[next(pkgs.len())];
                    if next(3) == 0 {
                        format!("codex mcp add my-srv --env API_KEY=sk-abcdefgh12345 -- {p}\n").into_bytes()
                    } else {
                        format!("claude mcp add My_Srv {} {} -- {p}\n", opts[next(opts.len())], opts[next(opts.len())]).into_bytes()
                    }
                }
                "toml" if good => {
                    let a = ["[\"-y\", \"pkg@^1\"]", "['srv@2']", "[\"--api-key\", \"AbC123xyzQwErTy12345XX\"]"][next(3)];
                    let c = ["npx", "uvx", "node"][next(3)];
                    format!("[mcp_servers.x]\ncommand = \"{c}\"\nargs = {a}\nenv = {{ API_KEY = \"sk-abcdefgh12345\" }}\n{}", tomls[next(tomls.len())]).into_bytes()
                }
                "json" => match crate::json::Doc::parse(json(&mut next).as_bytes()) {
                    Ok(d) => d.leaves(),
                    Err(_) => continue,
                },
                "cmd" => {
                    let mut t = String::new();
                    for _ in 0..1 + next(3) {
                        let mut l: Vec<&str> = Vec::new();
                        if next(2) == 0 {
                            l.extend(["claude", "mcp", "add"]);
                        } else if next(2) == 0 {
                            l.extend(["codex", "mcp", "add"]);
                        }
                        for _ in 0..next(9) {
                            l.push(toks[next(toks.len())]);
                        }
                        t += &l.join(" ");
                        t += ["\n", " \\\n", "\n", "^\n", "\r\n"][next(5)];
                    }
                    t.into_bytes()
                }
                _ => (0..1 + next(8)).map(|_| format!("{}\n", tomls[next(tomls.len())])).collect::<String>().into_bytes(),
            };
            let name = ["", "", "x", "my-srv", "y-z", "Bad_N", "9a"][next(7)];
            let pin = ["", "", "1.2.3"][next(3)];
            let mut c = std::process::Command::new("awk").env("LC_ALL", "C").arg("-f").arg(&lib).args(["-v", &format!("mode={form}"), "-v", &format!("name={name}"), "-v", &format!("pin={pin}")]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
            c.stdin.take().unwrap().write_all(&input).unwrap();
            let want = c.wait_with_output().unwrap().stdout;
            assert_eq!(s(&super::paste(form, &input, name.as_bytes(), pin.as_bytes())), s(&want), "case {case}, {form}, name {name:?}, pin {pin:?}:\n{}", String::from_utf8_lossy(&input));
            let w = s(&want);
            for (k, hit) in [("yaml", w.contains("\nY\t")), ("pin", w.contains("\nW\t套件")), ("secret", w.contains("\nX\t")), ("error", w.starts_with("E\t"))] {
                *seen.entry((form, k)).or_insert(0) += hit as usize;
            }
        }
        for f in ["json", "cmd", "toml"] {
            for k in ["yaml", "secret", "error"] {
                assert!(seen.get(&(f, k)).copied().unwrap_or(0) >= 20, "{f} {k}: {seen:?}");
            }
        }
        assert!(seen.get(&("cmd", "pin")).copied().unwrap_or(0) >= 5, "{seen:?}");
    }

}
