//! kit list --json worked out (#291): unix/kit's cmd_list_json and what it leans on (ver_list_prep with ver_scan's versions,
//! tool_cache, needs_json, packages_json, parts_json, mcp_list_json, desc_zh_fill, sign_json), byte for byte as bash prints it,
//! for a miss of list_cached (list.rs keeps it as bash does). None: what bash reads in its own way (a [list-json] case of
//! tests/rs-todo.txt), nothing written or said yet: unix/kit works it out.
use crate::card::B;
use crate::check::{glob, is_file, yaml, Ck};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    crate::sh::p(b)
}
fn is_dir(p: &[u8]) -> bool {
    std::fs::metadata(bp(p)).is_ok_and(|m| m.is_dir())
}
fn base(p: &[u8]) -> &[u8] {
    p.rsplit(|&c| c == b'/').next().unwrap_or(p)
}
fn lines(d: &[u8]) -> Vec<&[u8]> {
    crate::sh::lines(d).collect()
}
/// json_s (bash's json_sv): \ " TAB LF CR escaped, the other control characters dropped, the rest byte for byte
pub(crate) fn bj(x: &[u8]) -> B {
    let mut o = vec![b'"'];
    for &c in x {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\r' => o.extend_from_slice(b"\\r"),
            0..=0x1f => {}
            _ => o.push(c),
        }
    }
    o.push(b'"');
    o
}
/// ver_list_prep's js: \ " TAB CR escaped, \001-\037 dropped (a new line too)
fn ajs(x: &[u8]) -> B {
    let x: B = x.iter().copied().filter(|&c| c != b'\n').collect();
    bj(&x)
}
/// jn: "" and "-" null
fn jn(x: &[u8]) -> B {
    if x.is_empty() || x == b"-" {
        b"null".to_vec()
    } else {
        ajs(x)
    }
}
/// json_arr: ["a", "b"] of the lines not empty
fn jarr(v: &[B]) -> B {
    let x: Vec<B> = v.iter().filter(|x| !x.is_empty()).map(|x| bj(x)).collect();
    cat(&[b"[", &x.join(&b", "[..]), b"]"])
}
/// IFS=TAB read -r a b : the first field, the rest (tabs at either end off)
fn read2(l: &[u8]) -> (B, B) {
    let t = |s: &[u8]| -> B {
        let a = s.iter().position(|&c| c != b'\t').unwrap_or(s.len());
        let e = s.iter().rposition(|&c| c != b'\t').map_or(a, |i| i + 1);
        s[a..e.max(a)].to_vec()
    };
    let l = t(l);
    let i = l.iter().position(|&c| c == b'\t').unwrap_or(l.len());
    (l[..i].to_vec(), t(&l[i..]))
}
/// a value awk -v reads its own way (a backslash) or a word bash's for would split or glob
fn odd(x: &[u8]) -> bool {
    x.iter().any(|c| b"\\\t\n".contains(c))
}
/// one awk compares as a number ($1 == n: both look like numbers)
fn numish(x: &[u8]) -> bool {
    x.iter().any(u8::is_ascii_digit) && x.iter().all(|c| c.is_ascii_digit() || b".+-eE \t".contains(c))
}
/// fm_starts FILE : its first line (CR and NUL taken out, as bash's read) is ---
fn fm_starts(f: &[u8]) -> bool {
    let d = std::fs::read(bp(f)).unwrap_or_default();
    let l: B = d.split(|&c| c == b'\n').next().unwrap_or(b"").iter().copied().filter(|&c| c != b'\r' && c != 0).collect();
    !d.is_empty() && l == b"---"
}
/// git hash-object --no-filters --stdin-paths of these bytes (each a file of kit's own): a line each, as many as git gave
fn hashes(v: &[B]) -> Vec<B> {
    if v.is_empty() {
        return Vec::new();
    }
    let Some(t) = crate::os::mktemp_d("kit-verl") else { return Vec::new() };
    let mut inp = B::new();
    for (i, x) in v.iter().enumerate() {
        let f = t.join(format!("d{}", i + 1));
        let _ = std::fs::write(&f, x);
        inp.extend_from_slice(&cat(&[f.as_os_str().as_encoded_bytes(), b"\n"]));
    }
    let o = std::process::Command::new("git")
        .args(["hash-object", "--no-filters", "--stdin-paths"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .and_then(|mut c| {
            if let Some(mut si) = c.stdin.take() {
                use std::io::Write;
                let _ = si.write_all(&inp);
            }
            c.wait_with_output()
        })
        .map(|o| o.stdout)
        .unwrap_or_default();
    let _ = std::fs::remove_dir_all(&t);
    lines(&o).into_iter().map(|x| x.to_vec()).collect()
}

// ---------- needs (skill_needs, needs_json) ----------
fn wsk(l: &[u8], i: usize) -> usize {
    i + l[i.min(l.len())..].iter().take_while(|&&c| c == b' ' || c == b'\t').count()
}
/// [./A-Za-z0-9_-]+\.EXT([^A-Za-z0-9]|$) at J
fn path_ext(l: &[u8], j: usize, exts: &[&[u8]]) -> bool {
    let pc = |c: u8| c.is_ascii_alphanumeric() || b"./_-".contains(&c);
    let end = j + l[j..].iter().take_while(|&&c| pc(c)).count();
    (j + 1..=end).any(|e| exts.iter().any(|x| e > j + x.len() && l[..e].ends_with(x)) && (e == l.len() || !l[e].is_ascii_alphanumeric()))
}
/// node's after its blanks: (-[A-Za-z-]+[ \t]+)* then a .mjs, .cjs or .js file
fn node_rest(l: &[u8], j: usize) -> bool {
    if path_ext(l, j, &[b".mjs", b".cjs", b".js"]) {
        return true;
    }
    if l.get(j) == Some(&b'-') {
        let k = j + 1 + l[j + 1..].iter().take_while(|c| c.is_ascii_alphabetic() || **c == b'-').count();
        let e = wsk(l, k);
        return k > j + 1 && e > k && node_rest(l, e);
    }
    false
}
/// skill_needs' awk over SKILL.md: a line that runs node (node x.mjs, npx, npm run…), one that runs python (python3 x.py, -m,
/// pip install, uv run), each after no name character
fn runs(md: &[u8]) -> (bool, bool) {
    let (mut js, mut py) = (false, false);
    for l in lines(md) {
        for i in 0..l.len() {
            if i > 0 && (l[i - 1].is_ascii_alphanumeric() || l[i - 1] == b'_' || l[i - 1] == b'-') {
                continue;
            }
            let r = &l[i..];
            let after = |n: usize, opt3: bool| -> Vec<usize> {
                let mut v = vec![i + n];
                if opt3 && l.get(i + n) == Some(&b'3') {
                    v.push(i + n + 1);
                }
                v.into_iter().filter_map(|j| Some(wsk(l, j)).filter(|&k| k > j)).collect()
            };
            if r.starts_with(b"node") && after(4, false).into_iter().any(|k| node_rest(l, k)) {
                js = true;
            }
            if r.starts_with(b"npx") && after(3, false).into_iter().any(|k| l.get(k).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'@')) {
                js = true;
            }
            if r.starts_with(b"npm")
                && after(3, false).into_iter().any(|k| [&b"run"[..], b"install", b"ci", b"exec"].iter().any(|w| l[k..].starts_with(w) && l.get(k + w.len()).is_none_or(|c| !c.is_ascii_alphabetic())))
            {
                js = true;
            }
            if r.starts_with(b"python")
                && after(6, true).into_iter().any(|k| {
                    (l[k..].starts_with(b"-m") && {
                        let e = wsk(l, k + 2);
                        e > k + 2 && l.get(e).is_some_and(|c| c.is_ascii_alphabetic())
                    }) || path_ext(l, k, &[b".py"])
                })
            {
                py = true;
            }
            if r.starts_with(b"pip") && after(3, true).into_iter().any(|k| l[k..].starts_with(b"install")) {
                py = true;
            }
            if r.starts_with(b"uv") && after(2, false).into_iter().any(|k| l[k..].starts_with(b"run")) {
                py = true;
            }
        }
    }
    (js, py)
}
/// grep -qE '"(command|bash)"[[:space:]]*:[[:space:]]*"PROG[ \\]' (PROG: node, or python3?)
fn hook_runs(d: &[u8], py: bool) -> bool {
    let sp = |c: u8| b" \t\n\r\x0b\x0c".contains(&c);
    for l in lines(d) {
        for (i, _) in l.iter().enumerate() {
            let r = &l[i..];
            let n = if r.starts_with(b"\"command\"") {
                9
            } else if r.starts_with(b"\"bash\"") {
                6
            } else {
                continue;
            };
            let mut j = i + n;
            while j < l.len() && sp(l[j]) {
                j += 1;
            }
            if l.get(j) != Some(&b':') {
                continue;
            }
            j += 1;
            while j < l.len() && sp(l[j]) {
                j += 1;
            }
            let r = &l[j..];
            let ok = |k: usize| r.get(k).is_some_and(|&c| c == b' ' || c == b'\\');
            if if py { r.starts_with(b"\"python") && (ok(7) || (r.get(7) == Some(&b'3') && ok(8))) } else { r.starts_with(b"\"node") && ok(5) } {
                return true;
            }
        }
    }
    false
}
/// grep -oE '[0-9]+(\.[0-9]+)*' | head -n 1
fn first_num(s: &[u8]) -> B {
    for l in s.split(|&c| c == b'\n') {
        if let Some(i) = l.iter().position(u8::is_ascii_digit) {
            let mut j = i + l[i..].iter().take_while(|c| c.is_ascii_digit()).count();
            while j + 1 < l.len() && l[j] == b'.' && l[j + 1].is_ascii_digit() {
                j += 1 + l[j + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
            }
            return l[i..j].to_vec();
        }
    }
    B::new()
}
/// newer A B : A's numbers past B's (part by part)
fn newer(a: &[u8], b: &[u8]) -> bool {
    let x: Vec<f64> = a.split(|&c| c == b'.').map(crate::awk::num).collect();
    let y: Vec<f64> = b.split(|&c| c == b'.').map(crate::awk::num).collect();
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (x.get(i).copied().unwrap_or(0.0), y.get(i).copied().unwrap_or(0.0));
        if p != q {
            return p > q;
        }
    }
    false
}
fn vnum(m: &[u8]) -> bool {
    !m.is_empty() && m.split(|&c| c == b'.').all(|p| !p.is_empty() && p.iter().all(u8::is_ascii_digit))
}
/// skill_needs' last awk: "NAME[>=MIN]" lines -> (name, min) once each, in order (MIN.min: package.json's lowest Node)
fn needs_of(raw: &[B]) -> Vec<(B, B)> {
    let (mut ord, mut min, mut low): (Vec<B>, HashMap<B, B>, HashMap<B, B>) = Default::default();
    for l in raw {
        let i = crate::sh::index_of(l, b">=");
        let (a, b) = match i {
            Some(i) => {
                let r = &l[i + 2..];
                (&l[..i], &r[..crate::sh::index_of(r, b">=").unwrap_or(r.len())])
            }
            None => (&l[..], &b""[..]),
        };
        let n: B = a.iter().copied().filter(|&c| c != b' ' && c != b'\t').collect();
        let mut m: B = b.iter().copied().filter(|&c| c != b' ' && c != b'\t').collect();
        if n.is_empty() || !(n[0].is_ascii_lowercase() || n[0].is_ascii_digit()) || !n.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-') {
            continue;
        }
        if m.ends_with(b".min") {
            m.truncate(m.len() - 4);
            if !m.is_empty() {
                low.insert(n, m);
            }
            continue;
        }
        if !ord.contains(&n) {
            ord.push(n.clone());
        }
        if vnum(&m) && min.get(&n).is_none_or(|x| x.is_empty() || newer(&m, x)) {
            min.insert(n, m);
        }
    }
    ord.into_iter()
        .map(|n| {
            let mut m = min.get(&n).cloned().unwrap_or_default();
            if let Some(lw) = low.get(&n) {
                if m.is_empty() || newer(lw, &m) {
                    m = lw.clone();
                }
            }
            (n, m)
        })
        .collect()
}

struct L<'a> {
    ck: &'a mut Ck,
    conf: B,
    lib: PathBuf,
    tc: HashMap<B, crate::gen::Tc>,
    reqs: Vec<B>,       // KIT_REQS: "SOURCE/kit.yaml:" and its requires. lines
    fm: Option<Vec<B>>, // KIT_FM: the last skill's frontmatter
}

impl L<'_> {
    /// skill_needs DIR SOURCE (with KIT_FM, KIT_REQS as cmd_list_json has them)
    fn skill_needs(&mut self, d: &[u8], src: &[u8]) -> Vec<(B, B)> {
        let mut raw: Vec<B> = Vec::new();
        let md = cat(&[d, b"/SKILL.md"]);
        if is_file(&md) {
            let fm = self.fm.clone().unwrap_or_else(|| crate::agents::fm_of(&md).0);
            raw.extend(crate::agents::fm_val(&fm, b"requires"));
        }
        let v = base(d.strip_suffix(b"/").unwrap_or(d));
        let key = cat(&[src, b"/kit.yaml:requires.", v]);
        raw.extend(crate::agents::fm_val(&self.reqs, &key));
        if is_file(&md) {
            let (js, py) = runs(&std::fs::read(bp(&md)).unwrap_or_default());
            if js {
                raw.push(b"node".to_vec());
            }
            if py {
                raw.push(b"python".to_vec());
            }
        }
        let pj = cat(&[d, b"/package.json"]);
        if is_file(&pj) {
            let g = std::fs::read(bp(&pj)).ok().and_then(|x| crate::json::Doc::parse(&x).ok()).and_then(|x| x.get(b"engines.node", b"")).unwrap_or_default();
            let g: B = g.into_iter().filter(|&c| c != b'"').collect();
            let v = first_num(&g);
            if !v.is_empty() {
                raw.push(cat(&[b"node>=", &v, b".min"]));
            }
        }
        if is_file(&cat(&[d, b"/requirements.txt"])) || is_file(&cat(&[d, b"/pyproject.toml"])) {
            raw.push(b"python".to_vec());
        }
        for h in glob(d, "hooks", ".json", "") {
            if !is_file(&h) {
                continue;
            }
            let t = std::fs::read(bp(&h)).unwrap_or_default();
            if hook_runs(&t, false) {
                raw.push(b"node".to_vec());
            }
            if hook_runs(&t, true) {
                raw.push(b"python".to_vec());
            }
        }
        needs_of(&raw)
    }
    /// needs_json : [{"tool", "title", "min", "have", "ok", "install"}] (tool_cache's)
    fn needs_json(&self, v: &[(B, B)]) -> B {
        let mut o = b"[".to_vec();
        for (i, (n, m)) in v.iter().enumerate() {
            let t = self.tc.get(n);
            let h = t.map(|t| t.have.clone()).unwrap_or_default();
            let ok = !h.is_empty() && (m.is_empty() || crate::sync_cmcp::ver_ge(&h, m));
            let ins = if ok {
                B::new()
            } else if !h.is_empty() {
                t.map(|t| t.upg.clone()).unwrap_or_default()
            } else {
                t.map(|t| t.inst.clone()).unwrap_or_default()
            };
            let title = t.map(|t| t.title.clone()).unwrap_or_else(|| n.clone());
            if i > 0 {
                o.extend_from_slice(b", ");
            }
            o.extend_from_slice(&cat(&[b"{\"tool\": ", &bj(n), b", \"title\": ", &bj(&title), b", \"min\": ", &bj(m), b", \"have\": ", &bj(&h), b", \"ok\": ", if ok { b"true" } else { b"false" }, b", \"install\": ", &bj(&ins), b"}"]));
        }
        o.push(b']');
        o
    }
    /// packages_json DIR NAME : ', "packages": [...]' when the skill has packages to install; None: grep's own way
    fn packages_json(&self, d: &[u8], n: &[u8]) -> Option<B> {
        let tf = |b: bool| -> &[u8] { if b { b"true" } else { b"false" } };
        let mut items: Vec<B> = Vec::new();
        if crate::deps::pkgs_need(d) {
            let s = cat(&[&self.conf, b"/deps/", n]);
            let ok = crate::deps::deps_fresh(d, &s);
            let had = is_dir(&cat(&[&s, b"/node_modules"]));
            let c = if crate::sh::in_path("npm").is_some() { crate::deps::pkgs_cmd(d).join(&b' ') } else { B::new() };
            let bad = if ok { B::new() } else { crate::deps::npm_bad(d) };
            items.push(cat(&[b"{\"kind\": \"npm\", \"ok\": ", tf(ok), b", \"had\": ", tf(had), b", \"install\": ", &bj(&c), b", \"bad\": ", &bj(&bad), b"}"]));
        }
        if crate::deps::pypkgs_need(d)? {
            let s = cat(&[&self.conf, b"/pydeps/", n]);
            let ok = crate::deps::pydeps_fresh(d, &s);
            let had = is_dir(&cat(&[&s, b"/venv"]));
            let c = if python3() { cat(&[b"python3 -m venv venv; venv/bin/python ", crate::deps::PIP_ARGS.as_bytes()]) } else { B::new() };
            let bad = crate::deps::py_reqs_bad(&std::fs::read(bp(&cat(&[d, b"/requirements.txt"]))).unwrap_or_default());
            items.push(cat(&[b"{\"kind\": \"pip\", \"ok\": ", tf(ok), b", \"had\": ", tf(had), b", \"install\": ", &bj(&c), b", \"bad\": ", &bj(&bad), b"}"]));
        }
        Some(if items.is_empty() { B::new() } else { cat(&[b", \"packages\": [", &items.join(&b", "[..]), b"]"]) })
    }
    /// mcp_list_json FILE NAME : ', "type": .., "vars": [..], "needs": [..], "packages": [..]'; None: bash's own way
    fn mcp_list_json(&mut self, f: &[u8], n: &[u8]) -> Option<B> {
        let mn = base(f);
        let mn = mn.strip_suffix(b".yaml").unwrap_or(mn);
        let info = self.ck.mcp_info(f, mn, true).ok()?;
        let ls = |t: &[u8]| crate::gen::mcp_lines(&info, t);
        let t = ls(b"T").into_iter().next().unwrap_or_default();
        let mut o = cat(&[b", \"type\": ", &bj(if t.is_empty() { b"stdio" } else { &t }), b", \"vars\": ["]);
        let vs = ls(b"V").join(&b'\n');
        if vs.iter().any(|c| b"*?[=\0".contains(c)) {
            return None; // (for v in $(…): globbed; printenv's own way)
        }
        for (i, v) in vs.split(|c| b" \t\n".contains(c)).filter(|v| !v.is_empty()).enumerate() {
            let mut x = std::env::var_os(crate::sh::p(v)).map(|x| x.into_encoded_bytes()).unwrap_or_default();
            while x.last() == Some(&b'\n') {
                x.pop();
            }
            o.extend_from_slice(&cat(&[if i > 0 { b", " } else { b"" }, b"{\"name\": ", &bj(v), b", \"set\": ", if x.is_empty() { b"false" } else { b"true" }, b"}"]));
        }
        // needs: the R lines (no lowest version), then the yaml's requires (NAME>=MIN); a good name, once
        let mut rows: Vec<B> = ls(b"R").into_iter().map(|r| cat(&[&r, b"\t"])).collect();
        for r in self.ck.yget(f, b"requires") {
            let i = crate::sh::index_of(&r, b">=");
            let (a, b) = match i {
                Some(i) => {
                    let x = &r[i + 2..];
                    (r[..i].to_vec(), x[..crate::sh::index_of(x, b">=").unwrap_or(x.len())].to_vec())
                }
                None => (r.clone(), B::new()),
            };
            let s = |x: B| -> B { x.into_iter().filter(|&c| c != b' ' && c != b'\t').collect() };
            rows.push(cat(&[&s(a), b"\t", &s(b)]));
        }
        let mut seen: HashSet<B> = HashSet::new();
        let mut nd: Vec<(B, B)> = Vec::new();
        for r in rows {
            let f1 = r.split(|&c| c == b'\t').next().unwrap_or(b"").to_vec();
            if f1.is_empty() || !(f1[0].is_ascii_lowercase() || f1[0].is_ascii_digit()) || !f1.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-') || !seen.insert(f1) {
                continue;
            }
            nd.push(read2(&r));
        }
        o.extend_from_slice(&cat(&[b"], \"needs\": ", &self.needs_json(&nd)]));
        let p = ls(b"P").into_iter().next().unwrap_or_default();
        let mut fl: Vec<B> = p.splitn(7, |&c| c == b'\t').map(|x| x.to_vec()).collect();
        fl.resize(7, B::new());
        let (kind, pkg, ver, bin) = (&fl[0], &fl[1], &fl[2], &fl[4]);
        let mut bad: B = fl[6].iter().copied().filter(|&c| c != b'\t').collect(); // (tr '\t' US: json_s drops US)
        let mut out = B::new();
        if !kind.is_empty() {
            let s = cat(&[&self.conf, b"/mcp-deps/", n]);
            let conf = bp(&self.conf);
            let ok = crate::list::mcp_installed(&conf, &self.lib, &[n.to_vec(), kind.clone(), pkg.clone(), ver.clone(), bin.clone()]);
            let had = is_dir(&cat(&[&s, b"/node_modules"])) || is_dir(&cat(&[&s, b"/venv"]));
            if fl[6].is_empty() && ver.is_empty() {
                bad = cat(&["沒有固定版本：kit 只裝固定的版本（寫成 ".as_bytes(), pkg, "@版本）".as_bytes()]);
            }
            let c: B = if kind == b"npm" {
                if crate::sh::in_path("npm").is_some() { b"npm install --ignore-scripts --omit=dev --no-audit --no-fund".to_vec() } else { B::new() }
            } else if python3() {
                cat(&[b"python3 -m venv venv; venv/bin/python ", crate::deps::PIP_ARGS.as_bytes()])
            } else {
                B::new()
            };
            let tf = |b: bool| -> &[u8] { if b { b"true" } else { b"false" } };
            out = cat(&[b"{\"kind\": ", &bj(kind), b", \"package\": ", &bj(pkg), b", \"version\": ", &bj(ver), b", \"ok\": ", tf(ok), b", \"had\": ", tf(had), b", \"install\": ", &bj(&c), b", \"bad\": ", &bj(&bad), b"}"]);
        }
        o.extend_from_slice(&cat(&[b", \"packages\": [", &out, b"]"]));
        Some(o)
    }
}
/// prog_path python3: on PATH, not the Mac's install stub
fn python3() -> bool {
    crate::sh::in_path("python3").is_some_and(|p| !crate::gen::clt_stub_pub(&crate::sh::pb(&p)))
}
/// parts_json DIR : {"skills", "commands", "agents", "mcp": [names], "hooks": bool}: what a plugin brings
fn parts_json(d: &[u8]) -> B {
    let names = |sub: &str, suf: &str, rest: &str, cut: usize| -> B {
        let mut v: Vec<B> = glob(d, sub, suf, rest).into_iter().filter(|f| is_file(f)).map(|f| base(&f[..f.len() - cut]).to_vec()).collect();
        v.sort();
        jarr(&v)
    };
    let mcp = cat(&[d, b"/.mcp.json"]);
    let m = if is_file(&mcp) {
        let k = std::fs::read(bp(&mcp)).ok().and_then(|x| crate::json::Doc::parse(&x).ok()).and_then(|x| x.keys(b"mcpServers", b"\t")).unwrap_or_default();
        jarr(&lines(&k).into_iter().map(|x| x.to_vec()).collect::<Vec<_>>())
    } else {
        b"[]".to_vec()
    };
    cat(&[
        b"{\"skills\": ", &names("skills", "", "/SKILL.md", 9), b", \"commands\": ", &names("commands", ".md", "", 3), b", \"agents\": ", &names("agents", ".md", "", 3),
        b", \"mcp\": ", &m, b", \"hooks\": ", if crate::addrm::plugin_hooks(d) { b"true" } else { b"false" }, b"}",
    ])
}
/// sign_json : ',\n  "sign": …' the approvals repo this computer signs with (kit approve remembered it); nothing when none
fn sign_json(st: &crate::items::State) -> B {
    let d = st.get(b"sign", b"approvals");
    let f = cat(&[&d, b"/approved.txt"]);
    if d.is_empty() || !is_file(&f) {
        return B::new();
    }
    let t = std::fs::read(bp(&f)).unwrap_or_default();
    let w = |l: &[u8]| -> Vec<B> { l.split(|&c| c == b' ' || c == b'\t').filter(|x| !x.is_empty()).map(|x| x.to_vec()).collect() };
    let ls = lines(&t);
    let serial = ls.iter().map(|l| w(l)).find(|x| x.first().is_some_and(|y| y == b"serial:")).and_then(|x| x.get(1).cloned()).unwrap_or_default();
    let ap: Vec<B> = ls
        .iter()
        .map(|l| w(l))
        .filter(|x| x.len() == 2 && !x[0].starts_with(b"#") && x[0] != b"serial:")
        .map(|x| cat(&[b"{\"name\": ", &bj(&x[0]), b", \"commit\": ", &bj(&x[1]), b"}"]))
        .collect();
    cat(&[b",\n  \"sign\": {\"approvals\": ", &bj(&d), b", \"serial\": ", &crate::status::json_uint(&serial), b", \"approved\": [", &ap.join(&b", "[..]), b"]}"])
}

/// what cmd_list_json printed, and unsent_step's OLD and NEW (done by the caller, after it: a write)
pub(crate) struct Out {
    pub json: B,
    pub un_old: B,
    pub un_new: B,
    pub a_log: B,
}

/// cmd_list_json (HERE: --dir as list_cached has it, --pid, --tool); None: bash's
pub(crate) fn work(ck: &mut Ck, now_ms: i64, here: &[B; 3]) -> Option<Out> {
    let k = crate::Kit::from_env();
    let conf = crate::sh::pb(&k.conf);
    let lib = ck.lib.clone()?;
    let st = crate::items::State::from_conf(&k.conf);
    let srcs = ck.src_dirs().ok()?;
    if srcs.iter().any(|d| odd(d)) {
        return None;
    }
    let want = ck.wanted().ok()?;
    let req = ck.required_items().ok()?;
    let rows = std::fs::read(&st.0).unwrap_or_default();
    let rows: Vec<Vec<&[u8]>> = lines(&rows).into_iter().map(|l| l.split(|&c| c == b'\t').collect()).collect();
    let f = |r: &Vec<&[u8]>, i: usize| -> B { r.get(i).map(|x| x.to_vec()).unwrap_or_default() };
    let seen: HashSet<B> = rows.iter().filter(|r| r[0] == b"seen" && !f(r, 2).is_empty()).map(|r| f(r, 1)).collect();
    let mut reqs: Vec<B> = Vec::new();
    for d in &srcs {
        let y = cat(&[d, b"/kit.yaml"]);
        if !is_file(&y) {
            continue;
        }
        let (ls, e) = yaml(&y, &std::fs::read(bp(&y)).unwrap_or_default(), false);
        if let Some(e) = e {
            ck.err.extend_from_slice(&e);
        }
        reqs.extend(ls.into_iter().filter(|l| l.starts_with(b"requires.")).map(|l| cat(&[&y, b":", &l])));
    }
    let (tc, skipped) = crate::gen::tool_cache(ck)?;
    if !skipped.is_empty() {
        return None; // (bash says the yaml error each time it reads it)
    }
    let tc = tc.into_iter().map(|t| (t.name.clone(), t)).collect();
    let all = ck.available().ok()?;
    if all.iter().any(|i| i.iter().any(|c| b" \t\n*?[".contains(c))) {
        return None; // (for i in $ALL: split, globbed)
    }
    // ver_list_prep: each item's source and file, its ', "version" …' part, its line of descriptions-zh.txt
    let mut ver: HashMap<B, (B, crate::sync_ver::Ver)> = HashMap::new();
    for d in &srcs {
        for (k, v) in crate::sync_ver::ver_scan(d, true).ok()? {
            ver.entry(k).or_insert((d.clone(), v));
        }
    }
    // --dir: the folder kit uses for it (dir_root), what it has (fitems), what each tool has of it (F rows of state.tsv)
    let hd = &here[0];
    if odd(hd) || (!hd.is_empty() && !is_dir(hd) && (!hd.starts_with(b"/") || hd.ends_with(b"/") || crate::sh::index_of(hd, b"//").is_some())) {
        return None; // (awk -v; list_cached's dirname up to / from one that is no folder)
    }
    let mut froot = B::new();
    let mut fit: Vec<B> = Vec::new();
    if !hd.is_empty() && is_dir(hd) {
        froot = crate::addrm::dir_root(hd)?;
        if odd(&froot) {
            return None;
        }
        fit = crate::sync_dirs::dir_items(ck, &conf, &froot).ok()?;
    }
    let fk = cat(&[b"dir:", &froot, b":ver"]);
    let inst: HashMap<B, B> = rows.iter().filter(|r| r[0] == b"ver" || r[0] == &fk[..]).map(|r| (cat(&[if r[0] == b"ver" { b"A" } else { b"F" }, &f(r, 1)]), f(r, 2))).collect();
    let mut lk: HashMap<(B, B), [B; 3]> = HashMap::new();
    let mut zh: HashMap<(B, B), B> = HashMap::new();
    for d in &srcs {
        let t = std::fs::read(bp(&cat(&[d, b"/third_party.lock"]))).unwrap_or_default();
        for l in lines(&t) {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            if l.is_empty() || l.starts_with(b"#") {
                continue;
            }
            let x: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let g = |i: usize| x.get(i).map(|y| y.to_vec()).unwrap_or_default();
            lk.insert((d.clone(), g(0)), [g(4), g(6), g(8)]);
        }
        let z = cat(&[d, b"/descriptions-zh.txt"]);
        if is_file(&z) {
            for l in lines(&std::fs::read(bp(&z)).unwrap_or_default()) {
                let l: B = l.iter().copied().filter(|&c| c != b'\r').collect();
                let i = l.iter().position(|&c| c == b'\t').unwrap_or(l.len());
                zh.entry((d.clone(), l[..i].to_vec())).or_insert_with(|| l.get(i + 1..).unwrap_or(b"").to_vec());
            }
        }
    }
    let held: HashSet<B> = rows.iter().filter(|r| r[0] == b"held").map(|r| f(r, 1)).collect();
    // --pid: that agent's tool and start; the skills its conversation read (its log only when a skill changed after it started)
    let pid = &here[1];
    let (mut lt, mut ls, mut nouse, mut used, mut a_log): (B, B, bool, HashMap<B, f64>, B) = Default::default();
    if !pid.is_empty() {
        let mut t = if here[2].is_empty() { crate::hooks::guess_tool(pid) } else { here[2].clone() };
        match t.as_slice() {
            b"claude-code" => t = b"claude".to_vec(),
            b"pi" => t = b"omp".to_vec(),
            _ => {}
        }
        if matches!(t.as_slice(), b"claude" | b"codex" | b"omp") {
            ls = proc_epoch(pid);
            let (p, q) = (cat(&[b"A", &t, b":skill:"]), cat(&[b"F", &t, b":skill:"]));
            let need = rows.iter().filter(|r| r[0] == b"ver" || r[0] == &fk[..]).any(|r| {
                let k = cat(&[if r[0] == b"ver" { b"A" } else { b"F" }, &f(r, 1)]);
                let at = f(r, 2);
                let at = at.split(|c| b" \t\n".contains(c)).filter(|x| !x.is_empty()).nth(1).unwrap_or(b"");
                (k.starts_with(&p) || k.starts_with(&q)) && (ls.is_empty() || crate::awk::num(at) > crate::awk::num(&ls))
            });
            if need {
                let ag = crate::files::agent(pid, t.clone(), hd.clone())?;
                if ag.log.is_empty() {
                    nouse = true;
                } else {
                    used = used_first(&conf, &t, &ag.log)?;
                    a_log = ag.log;
                }
            }
            lt = t;
        }
    }
    let tl: [&[u8]; 3] = [b"claude", b"codex", b"omp"];
    let mut items: Vec<(B, B, B, B, B)> = Vec::new(); // (kind:name, source, file, VO, VZ)
    for i in &all {
        let c = i.iter().position(|&c| c == b':').unwrap_or(0);
        let (kd, n) = (&i[..c], &i[c + 1..]);
        let Some(rel) = crate::items::item_path(b"", kd, n) else { continue };
        let Some(d) = srcs.iter().find(|d| is_file(&cat(&[d, &rel]))) else { continue };
        let p = cat(&[d, &rel]);
        let v = ver.get(i).filter(|x| x.0 == *d).map(|x| &x.1);
        let mut o = B::new();
        let (vid, vdate, vn, vcm, vmsg, vdirty) = match v {
            Some(v) => (v.v.clone(), v.date.clone(), v.n.to_string().into_bytes(), v.commit.clone(), v.msg.clone(), v.dirty),
            None => Default::default(),
        };
        o.extend_from_slice(&cat(&[
            b", \"version\": {\"id\": ", &jn(&vid), b", \"date\": ", &jn(&vdate), b", \"n\": ", if vdate.is_empty() { b"null" } else { &vn }, b", \"commit\": ", &jn(&vcm),
            b", \"message\": ", &jn(&vmsg), b", \"dirty\": ", if vdirty { b"true" } else { b"false" }, b"}, \"upstream\": ",
        ]));
        match lk.get(&(d.clone(), n.to_vec())).filter(|_| kd == b"skill" || kd == b"plugin") {
            Some(u) => o.extend_from_slice(&cat(&[b"{\"commit\": ", &jn(&u[0]), b", \"date\": ", &jn(&u[2]), b", \"collected\": ", &jn(&u[1]), b"}"])),
            None => o.extend_from_slice(b"null"),
        }
        o.extend_from_slice(b", \"installed\": {");
        let (mut lgot, mut lat) = (false, B::new());
        for (j, t) in tl.iter().enumerate() {
            let fg = inst.get(&cat(&[b"F", t, b":", i])).filter(|_| fit.contains(i));
            let got = if kd == b"agent" { None } else { fg.or_else(|| inst.get(&cat(&[b"A", t, b":", i]))) };
            o.extend_from_slice(&cat(&[if j > 0 { b", " } else { b"" }, b"\"", t, b"\": "]));
            match got {
                Some(x) => {
                    let w: Vec<&[u8]> = x.split(|c| b" \t\n".contains(c)).filter(|y| !y.is_empty()).collect();
                    let at = w.get(1).copied().unwrap_or(b"");
                    o.extend_from_slice(&cat(&[b"{\"id\": ", &jn(w.first().copied().unwrap_or(b"")), b", \"at\": ", if at.is_empty() { b"null" } else { at }, b"}"]));
                    if *t == &lt[..] {
                        lgot = true;
                        lat = at.to_vec();
                    }
                }
                None => o.extend_from_slice(b"null"),
            }
        }
        o.extend_from_slice(&cat(&[b"}, \"held\": ", if held.contains(i) { b"true" } else { b"null" }]));
        if !pid.is_empty() {
            // rules, MCP and plugins are read when the conversation starts, a skill when it is used
            let num = crate::awk::num;
            let l: &[u8] = if lt.is_empty() {
                b"unknown"
            } else if !lgot {
                b""
            } else if ls.is_empty() || lat.is_empty() {
                b"unknown"
            } else if num(&ls) >= num(&lat) {
                b"new"
            } else if kd != b"skill" {
                b"old"
            } else if nouse {
                b"unknown"
            } else if used.get(n).is_some_and(|&u| u < num(&lat)) {
                b"old"
            } else {
                b"new"
            };
            o.extend_from_slice(&cat(&[b", \"loaded\": ", &jn(l)]));
        }
        let vz = zh.get(&(d.clone(), i.clone())).cloned().unwrap_or_default();
        items.push((i.clone(), d.clone(), p, o, vz));
    }
    // the sources: what kit push would send from each, since when (unsent.tsv)
    let mut out = cat(&[b"{\n  \"kit\": ", &bj(&crate::items::kit_version(&ck.lib)), b",\n  \"sources\": ["]);
    let mut chg: Vec<B> = Vec::new();
    let un_old = {
        let mut x = std::fs::read(k.conf.join("unsent.tsv")).unwrap_or_default();
        while x.last() == Some(&b'\n') {
            x.pop();
        }
        x
    };
    let mut un_new = B::new();
    let m = crate::sh::pb(&ck.machine);
    let mut first = true;
    for s in ck.yget(&m, b"sources") {
        if s.is_empty() {
            continue;
        }
        let d0 = if crate::check::is_url(&s) { cat(&[&ck.src, b"/", crate::check::src_name(&s)]) } else { s.clone() };
        let d = crate::check::real_dir(&d0).unwrap_or(d0);
        let sf = if is_dir(&d) { crate::push::send_files(&d) } else { Vec::new() };
        chg.extend(sf.iter().map(|x| cat(&[b"\t", &d, b"/", x, b"\n"])));
        let n = crate::check::src_name(&s).to_vec();
        let mut since: B = b"null".to_vec();
        if !sf.is_empty() {
            if odd(&n) || numish(&n) {
                return None; // (awk -v n; $1 == n)
            }
            let found = lines(&un_old).into_iter().map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>()).find(|x| x[0] == &n[..]);
            let (a, b) = match found {
                Some(x) => (x.get(1).map(|y| y.to_vec()).unwrap_or_default(), x.get(2).map(|y| y.to_vec()).unwrap_or_default()),
                None => (now_ms.to_string().into_bytes(), b"0".to_vec()),
            };
            if a.is_empty() || !a.iter().all(u8::is_ascii_digit) || b.is_empty() || !b.iter().all(u8::is_ascii_digit) {
                return None; // (unsent_step's $(( )))
            }
            un_new.extend_from_slice(&cat(&[&n, b"\t", &a, b"\t", &b, b"\n"]));
            since = a;
        }
        let mut pm = ck.yget(&cat(&[&d, b"/kit.yaml"]), b"push").join(&b'\n');
        while pm.last() == Some(&b'\n') {
            pm.pop();
        }
        if pm.is_empty() {
            pm = b"pr".to_vec();
        }
        out.extend_from_slice(&cat(&[
            if first { b"" } else { b"," }, b"\n    {\"name\": ", &bj(&n), b", \"source\": ", &bj(&crate::status::url_safe(&s)), b", \"dir\": ", &bj(&d), b", \"push\": ", &bj(&pm), b", \"changed\": ", &jarr(&sf),
            b", \"dirty_since\": ", &since, b"}",
        ]));
        first = false;
    }
    let ps = crate::sync_files::Paths::from_env();
    let tools = cat(&[b"\"claude\"", if ps.has_codex() { b", \"codex\"" } else { b"" }, if ps.has_omp() { b", \"omp\"" } else { b"" }]);
    let mut cm = st.get(b"claude_mcp", b"account");
    if cm.is_empty() {
        cm = b"config".to_vec();
    }
    out.extend_from_slice(&cat(&[b"\n  ],\n  \"tools\": [", &tools, b"],\n  \"claude_mcp\": \"", &cm, b"\",\n  \"items\": ["]));
    let mut l = L { ck, conf: conf.clone(), lib: lib.clone(), tc, reqs, fm: None };
    // each item; a Chinese description only when written for this very description (desc_zh_fill: one git hashes them all)
    let mut parts: Vec<(B, Option<(usize, B)>, B)> = Vec::new(); // (up to its description, (desc's n, HASH TAB 中文), the rest)
    let mut descs: Vec<B> = Vec::new();
    for (i, d, p, vo, vz) in items {
        let c = i.iter().position(|&c| c == b':').unwrap_or(0);
        let (kd, n) = (&i[..c], &i[c + 1..]);
        let mut status: &[u8] = b"unused";
        if want.contains(&i) {
            status = b"used";
        }
        if req.contains(&i) {
            status = b"required";
        }
        if kd == b"agent" {
            status = b"agent";
        }
        let new: &[u8] = if seen.contains(&i) { b"false" } else { b"true" };
        let rel = &p[d.len()..];
        let has = |x: &[u8]| chg.iter().any(|y| crate::sh::index_of(y, x).is_some());
        let changed = match kd {
            b"skill" => {
                let r = &rel[..rel.iter().rposition(|&c| c == b'/').unwrap_or(0)];
                has(&cat(&[b"\t", &d, r, b"/"]))
            }
            b"plugin" => has(&cat(&[b"\t", &d, b"/plugins/", n, b"/"])),
            _ => has(&cat(&[b"\t", &d, rel, b"\n"])),
        };
        let desc = if kd == b"skill" {
            let fm = crate::agents::fm_of(&p).0;
            let x = if fm_starts(&p) { crate::agents::fm_val(&fm, b"description").into_iter().next().unwrap_or_default() } else { B::new() };
            l.fm = Some(fm);
            x
        } else {
            crate::gen::item_desc(kd, &p)?
        };
        let head = cat(&[
            b"\n    {\"kind\": ", &bj(kd), b", \"name\": ", &bj(n), b", \"status\": ", &bj(status), b", \"new\": ", new, b", \"changed\": ", if changed { b"true" } else { b"false" },
            b", \"source\": ", &bj(base(&d)), b", \"description\": ", &bj(&desc),
        ]);
        let z = match vz.iter().position(|&c| c == b'\t') {
            Some(t) if t + 1 < vz.len() && !desc.is_empty() => {
                descs.push(desc.clone());
                Some((descs.len() - 1, vz))
            }
            _ => None,
        };
        let mut rest = cat(&[b", \"path\": ", &bj(&p)]);
        match kd {
            b"skill" => {
                let sd = &p[..p.len() - 9];
                let nd = l.skill_needs(sd, &d);
                rest.extend_from_slice(&cat(&[b", \"needs\": ", &l.needs_json(&nd), &l.packages_json(sd, n)?]));
            }
            b"plugin" => {
                let pd = &p[..p.len() - 27];
                let nd = l.skill_needs(pd, &d);
                rest.extend_from_slice(&cat(&[b", \"needs\": ", &l.needs_json(&nd), b", \"parts\": ", &parts_json(pd)]));
            }
            b"mcp" => rest.extend_from_slice(&l.mcp_list_json(&p, n)?),
            _ => {}
        }
        rest.extend_from_slice(&vo);
        rest.push(b'}');
        parts.push((head, z, rest));
    }
    let h = hashes(&descs);
    for (j, (head, z, rest)) in parts.into_iter().enumerate() {
        out.extend_from_slice(&cat(&[if j > 0 { b"," } else { b"" }, &head]));
        if let Some((x, vz)) = z {
            let t = vz.iter().position(|&c| c == b'\t').unwrap_or(0);
            let hn = h.get(x).map(|y| y[..y.len().min(12)].to_vec()).unwrap_or_default();
            if vz[..t] == hn[..] {
                out.extend_from_slice(&cat(&[b", \"description_zh\": ", &bj(&vz[t + 1..])]));
            }
        }
        out.extend_from_slice(&rest);
    }
    let ck = l.ck;
    // blocked: what kit sync found and kept out, still where it was found
    out.extend_from_slice(b"\n  ],\n  \"blocked\": [");
    let mut bl = std::fs::read(k.conf.join("blocked.tsv")).unwrap_or_default();
    bl.truncate(bl.iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1)); // (while read: a last line with no new line not read)
    let mut first = true;
    for r in lines(&bl) {
        let x: Vec<&[u8]> = r.split(|&c| c == b'\t').filter(|y| !y.is_empty()).collect();
        let g = |i: usize| x.get(i).copied().unwrap_or(b"");
        let (tool, kd, n, sc, d, p) = (g(0), g(1), g(2), g(3), g(4), g(5));
        if tool.is_empty() {
            continue;
        }
        let there = p.is_empty() || is_dir(p) || (is_file(p) && (n.is_empty() || std::fs::read(bp(p)).is_ok_and(|t| crate::sh::index_of(&t, n).is_some())));
        if !there {
            continue;
        }
        out.extend_from_slice(&cat(&[
            if first { b"" } else { b"," }, b"\n    {\"kind\": ", &bj(kd), b", \"name\": ", &bj(n), b", \"tool\": ", &bj(tool), b", \"path\": ", &bj(p), b", \"scope\": ",
            if sc == b"folder" { b"\"folder\"" } else { b"\"account\"" }, &if d == b"-" { B::new() } else { cat(&[b", \"dir\": ", &bj(d)]) }, b"}",
        ]));
        first = false;
    }
    let have = crate::items::kit_version(&ck.lib);
    let wv = ck.wanted_version(&have).ok()?;
    out.extend_from_slice(&cat(&[b"\n  ],\n  \"kit_version_wanted\": ", &bj(&wv), &sign_json(&st)]));
    if !hd.is_empty() {
        out.extend_from_slice(&here_json(ck, &conf, &st, hd, pid)?);
    }
    out.extend_from_slice(b"\n}\n");
    if !ck.err.is_empty() {
        return None; // (yaml.awk's words, said each time bash reads it)
    }
    Some(Out { json: out, un_old, un_new, a_log })
}

// ---------- here (kit list --json --dir) ----------
/// "$D"/SUB/*SUFFIX then REST, sorted bytewise (here_rows' LC_ALL=C), not .names; those that are files
fn cglob(d: &[u8], sub: &str, suffix: &str, rest: &str) -> Vec<B> {
    let dir = cat(&[d, b"/", sub.as_bytes()]);
    let mut v: Vec<B> = match std::fs::read_dir(bp(&dir)) {
        Ok(r) => r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.first() != Some(&b'.') && n.ends_with(suffix.as_bytes())).collect(),
        Err(_) => Vec::new(),
    };
    v.sort();
    v.into_iter().map(|n| cat(&[&dir, b"/", &n, rest.as_bytes()])).filter(|f| is_file(f)).collect()
}
fn dirname(a: &[u8]) -> B {
    match a.iter().rposition(|&c| c == b'/') {
        Some(0) => b"/".to_vec(),
        Some(i) => a[..i].to_vec(),
        None => b".".to_vec(),
    }
}
/// [ -s F ]
fn non_empty(f: &[u8]) -> bool {
    std::fs::metadata(bp(f)).is_ok_and(|m| m.len() > 0)
}
/// here_short DIR F : inside DIR relative to it, else with ~ for the home folder
fn here_short(dir: &[u8], f: &[u8], home: &[u8]) -> B {
    if let Some(r) = f.strip_prefix(&cat(&[dir, b"/"])[..]) {
        return r.to_vec();
    }
    if let Some(r) = f.strip_prefix(&cat(&[home, b"/"])[..]) {
        return cat(&[b"~/", r]);
    }
    f.to_vec()
}
/// kit_only F : F has nothing but kit's block (kit made it for a folder's own)
fn kit_only(f: &[u8]) -> bool {
    let d = std::fs::read(bp(f)).unwrap_or_default();
    let mut s = false;
    for l in lines(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        if l == crate::sync_files::BEGIN_MARK {
            s = true;
        }
        if !s && l.iter().any(|c| !b" \t".contains(c)) {
            return false;
        }
        if l == crate::sync_files::END_MARK {
            s = false;
        }
    }
    true
}
/// omp_levels DIR : the folders omp looks in for a folder's AGENTS.md / CLAUDE.md, DIR first
fn omp_levels(dir: &[u8], home: &[u8]) -> Vec<B> {
    let under = cat(&[dir, b"/"]).starts_with(&cat(&[home, b"/"]));
    let (mut a, mut git, mut v) = (dir.to_vec(), false, Vec::new());
    loop {
        if under && a == home {
            if !git {
                v.push(a.clone());
            }
            break;
        }
        v.push(a.clone());
        if std::fs::symlink_metadata(bp(&cat(&[&a, b"/.git"]))).is_ok() && std::fs::metadata(bp(&cat(&[&a, b"/.git"]))).is_ok() {
            git = true;
            if !under {
                break;
            }
        }
        if a == b"/" {
            break;
        }
        a = dirname(&a);
    }
    v
}
/// omp_nat DIR : the nearest folder (from DIR up) whose .omp has something in it (ls -A says something)
fn omp_nat(lev: &[B], home: &[u8]) -> B {
    for d in lev {
        let o = cat(&[d, b"/.omp"]);
        if d.is_empty() || o == cat(&[home, b"/.omp"]) {
            continue;
        }
        let some = match std::fs::metadata(bp(&o)) {
            Ok(m) if m.is_dir() => std::fs::read_dir(bp(&o)).is_ok_and(|mut r| r.next().is_some()),
            Ok(_) => true,
            Err(_) => false,
        };
        if some {
            return d.clone();
        }
    }
    B::new()
}
/// omp_pick FOLDER DIR NAT : the one file omp reads at FOLDER's level
fn omp_pick(a: &[u8], dir: &[u8], nat: &[u8]) -> B {
    let c = [
        if a == nat { cat(&[a, b"/.omp/AGENTS.md"]) } else { B::new() },
        if a == dir { cat(&[a, b"/.claude/CLAUDE.md"]) } else { B::new() },
        cat(&[a, b"/.agents/AGENTS.md"]),
        cat(&[a, b"/AGENTS.md"]),
        cat(&[a, b"/CLAUDE.md"]),
    ];
    c.into_iter().find(|f| !f.is_empty() && non_empty(f)).unwrap_or_default()
}
/// json_keys FILE PATH (TAB between its keys): the keys of the object there
fn json_keys(f: &[u8], path: &[u8]) -> Vec<B> {
    let k = std::fs::read(bp(f)).ok().and_then(|x| crate::json::Doc::parse(&x).ok()).and_then(|x| x.keys(path, b"\t")).unwrap_or_default();
    lines(&k).into_iter().map(|x| x.to_vec()).collect()
}
/// here_rows DIR : what an agent started in DIR gets that kit does not manage: (scope, kind, name, path, tools)
fn here_rows(ck: &mut Ck, conf: &[u8], st: &crate::items::State, dir: &[u8]) -> Option<Vec<[B; 5]>> {
    let ps = crate::sync_files::Paths::from_env();
    let home = ps.home.clone();
    let agents_skills = cat(&[&home, b"/.agents/skills"]);
    let root = crate::addrm::dir_root(dir)?;
    let mine = crate::sync_dirs::dir_items(ck, conf, &root).ok()?;
    let lev = omp_levels(dir, &home);
    let nat = omp_nat(&lev, &home);
    let mut o: Vec<[B; 5]> = Vec::new();
    let mut put = |sc: &[u8], k: &[u8], n: &[u8], f: &[u8], t: &[u8]| o.push([sc.to_vec(), k.to_vec(), n.to_vec(), f.to_vec(), t.to_vec()]);
    let sk = |f: &[u8]| -> B { base(&f[..f.len() - 9]).to_vec() };
    let mut a = dir.to_vec();
    loop {
        let (mut ow, mut om): (B, &[u8]) = (B::new(), b"");
        if lev.contains(&a) {
            om = b" omp";
            ow = omp_pick(&a, dir, &nat);
        }
        let also = |f: &[u8], t: &[u8]| -> B { cat(&[t, if f == &ow[..] { b" omp" } else { b"" }]) };
        for x in [&b"/CLAUDE.md"[..], b"/CLAUDE.local.md", b"/.claude/CLAUDE.md"] {
            let f = cat(&[&a, x]);
            if is_file(&f) && f != cat(&[&ps.claude_dir, b"/CLAUDE.md"]) && !kit_only(&f) {
                put(b"dir", b"rule", &here_short(dir, &f, &home), &f, &also(&f, b"claude"));
            }
        }
        if cat(&[&a, b"/.claude"]) != ps.claude_dir {
            for f in cglob(&a, ".claude/rules", ".md", "") {
                put(b"dir", b"rule", &here_short(dir, &f, &home), &f, b"claude");
            }
            for f in cglob(&a, ".claude/skills", "", "/SKILL.md") {
                let n = sk(&f);
                if a == root && mine.contains(&cat(&[b"skill:", &n])) {
                    continue;
                }
                put(b"dir", b"skill", &n, &f, &cat(&[b"claude", om]));
            }
        }
        let f = cat(&[&a, b"/AGENTS.md"]);
        if is_file(&f) && !kit_only(&f) {
            put(b"dir", b"rule", &here_short(dir, &f, &home), &f, &also(&f, b"codex"));
        }
        if cat(&[&a, b"/.agents/skills"]) != agents_skills {
            if cat(&[&a, b"/.agents/AGENTS.md"]) == ow {
                put(b"dir", b"rule", &here_short(dir, &ow, &home), &ow, b"omp");
            }
            for f in cglob(&a, ".agents/skills", "", "/SKILL.md") {
                let n = sk(&f);
                if a == root && mine.contains(&cat(&[b"skill:", &n])) {
                    continue;
                }
                put(b"dir", b"skill", &n, &f, &cat(&[b"codex", om]));
            }
        }
        if !nat.is_empty() && a == nat {
            if cat(&[&a, b"/.omp/AGENTS.md"]) == ow {
                put(b"dir", b"rule", &here_short(dir, &ow, &home), &ow, b"omp");
            }
            let r = cat(&[&a, b"/.omp/RULES.md"]);
            if non_empty(&r) {
                put(b"dir", b"rule", &here_short(dir, &r, &home), &r, b"omp");
            }
            for f in cglob(&a, ".omp/skills", "", "/SKILL.md") {
                put(b"dir", b"skill", &sk(&f), &f, b"omp");
            }
        }
        if a == b"/" {
            break;
        }
        a = dirname(&a);
    }
    for x in [&b"/.mcp.json"[..], b"/mcp.json", b"/.omp/mcp.json", b"/.claude/mcp.json", b"/.claude/.mcp.json"] {
        let f = cat(&[dir, x]);
        if !is_file(&f) || f == cat(&[&ps.omp_dir, b"/mcp.json"]) {
            continue;
        }
        let own = x == b"/.mcp.json";
        for n in json_keys(&f, b"mcpServers") {
            if own && dir == &root[..] && mine.contains(&cat(&[b"mcp:", &n])) {
                continue;
            }
            put(b"dir", b"mcp", &n, &f, if own { b"claude omp" } else { b"omp" });
        }
    }
    let cx = cat(&[dir, b"/.codex/config.toml"]);
    if is_file(&cx) && cat(&[dir, b"/.codex"]) != ps.codex_dir {
        for n in crate::sync_blocks::toml_mcp_names(&cx) {
            put(b"dir", b"mcp", &n, &cx, b"codex omp");
        }
    }
    if is_file(&ps.claude_json) {
        for n in json_keys(&ps.claude_json, &cat(&[b"projects\t", dir, b"\tmcpServers"])) {
            put(b"dir", b"mcp", &n, &ps.claude_json, b"claude");
        }
    }
    // ks: the skills kit put (state.tsv's first skill line of each name, its value not empty)
    let rows = std::fs::read(&st.0).unwrap_or_default();
    let (mut s1, mut ks): (HashSet<B>, HashSet<B>) = Default::default();
    for l in lines(&rows) {
        let x: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if x[0] == b"skill" && s1.insert(x.get(1).unwrap_or(&&b""[..]).to_vec()) && !x.get(2).unwrap_or(&&b""[..]).is_empty() {
            ks.insert(x[1].to_vec());
        }
    }
    for f in cglob(&ps.claude_dir, "skills", "", "/SKILL.md") {
        let n = sk(&f);
        if !ks.contains(&n) {
            put(b"user", b"skill", &n, &f, b"claude");
        }
    }
    if is_file(&ps.claude_json) {
        for n in json_keys(&ps.claude_json, b"mcpServers") {
            if st.get(b"mcp", &n).is_empty() {
                put(b"user", b"mcp", &n, &ps.claude_json, b"claude");
            }
        }
    }
    for f in cglob(&home, ".agents/skills", "", "/SKILL.md") {
        let n = sk(&f);
        if !ks.contains(&n) {
            put(b"user", b"skill", &n, &f, b"codex omp");
        }
    }
    for f in cglob(&ps.omp_dir, "skills", "", "/SKILL.md") {
        put(b"user", b"skill", &sk(&f), &f, b"omp");
    }
    let r = cat(&[&ps.omp_dir, b"/RULES.md"]);
    if non_empty(&r) {
        put(b"user", b"rule", &here_short(dir, &r, &home), &r, b"omp");
    }
    let om = cat(&[&ps.omp_dir, b"/mcp.json"]);
    if is_file(&om) {
        for n in json_keys(&om, b"mcpServers") {
            if st.get(b"mcp.omp", &n).is_empty() {
                put(b"user", b"mcp", &n, &om, b"omp");
            }
        }
    }
    Some(o)
}
/// here_json DIR PID : ',\n  "here": {…}'
fn here_json(ck: &mut Ck, conf: &[u8], st: &crate::items::State, dir: &[u8], pid: &[u8]) -> Option<B> {
    let (user, agent) = if pid.is_empty() { (B::new(), B::new()) } else { (crate::hooks::other_user(pid), run_agent(conf, pid)) };
    let aj = if agent.is_empty() { b"null".to_vec() } else { agent_json(ck, &agent)? };
    let mut o = cat(&[b",\n  \"here\": {\"dir\": ", &bj(dir), b", \"user\": ", &if user.is_empty() { b"null".to_vec() } else { bj(&user) }, b", \"agent\": ", &aj]);
    if !user.is_empty() {
        o.extend_from_slice(b", \"items\": []}");
        return Some(o);
    }
    if !is_dir(dir) {
        o.extend_from_slice(&cat(&[b", \"error\": ", &bj("找不到這個資料夾".as_bytes()), b", \"items\": []}"]));
        return Some(o);
    }
    let froot = crate::addrm::dir_root(dir)?;
    let items = crate::sync_dirs::dir_items(ck, conf, &froot).ok()?;
    let mut fp: Vec<B> = Vec::new();
    let pl: B = items.iter().filter_map(|x| x.strip_prefix(b"plugin:")).flat_map(|x| cat(&[x, b"\n"])).collect();
    if pl.iter().any(|c| b"*?[".contains(c)) {
        return None; // (for pn in $(…): globbed)
    }
    for pn in pl.split(|c| b" \t\n".contains(c)).filter(|x| !x.is_empty()) {
        if numish(pn) {
            return None; // (state_get's awk -v n; $2 == n)
        }
        let t: Vec<B> = [&b"claude"[..], b"omp"].iter().filter(|t| !st.get(&cat(&[b"dir:", &froot, b":plugin.", t]), pn).is_empty()).map(|t| t.to_vec()).collect();
        fp.push(cat(&[b"{\"name\": ", &bj(pn), b", \"tools\": ", &jarr(&t), b", \"note\": ", &bj("Codex 只能整個帳號裝".as_bytes()), b"}"]));
    }
    o.extend_from_slice(&cat(&[
        b", \"folder\": {\"dir\": ", &bj(&froot), b", \"why\": ", &bj(crate::addrm::dir_why_not(&froot).as_bytes()), b", \"items\": ", &jarr(&items), b", \"agent\": null, \"plugins\": [", &fp.join(&b", "[..]), b"]}",
        b", \"items\": [",
    ]));
    let mut first = true;
    for r in here_rows(ck, conf, st, dir)? {
        // (IFS=TAB read -r sc k n f t: empty fields run together)
        let line = r.join(&b'\t');
        let x: Vec<&[u8]> = line.split(|&c| c == b'\t').filter(|y| !y.is_empty()).collect();
        let g = |i: usize| x.get(i).map(|y| y.to_vec()).unwrap_or_default();
        let t = x.get(4..).map(|y| y.join(&b'\t')).unwrap_or_default();
        let (sc, k, n, f) = (g(0), g(1), g(2), g(3));
        if k.is_empty() {
            continue;
        }
        let d = if k == b"skill" || k == b"rule" { crate::gen::item_desc(&k, &f)? } else { B::new() };
        o.extend_from_slice(&cat(&[
            if first { b"" } else { b"," }, b"\n    {\"scope\": ", &bj(&sc), b", \"kind\": ", &bj(&k), b", \"name\": ", &bj(&n), b", \"path\": ", &bj(&f), b", \"tools\": ", &bj(&t), b", \"description\": ", &bj(&d), b"}",
        ]));
        first = false;
    }
    o.extend_from_slice(b"\n  ]}");
    Some(o)
}

// ---------- --pid (the agent: its tool, user, kit run's agent; what its conversation loaded) ----------
fn out_of(c: &str, a: &[&str]) -> B {
    std::process::Command::new(c).args(a).env("LC_ALL", "C").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| o.stdout).unwrap_or_default()
}
/// proc_epoch PID : when the process started (seconds since 1970), or nothing (ps -o lstart=, read by date)
fn proc_epoch(pid: &[u8]) -> B {
    let p = String::from_utf8_lossy(pid).into_owned();
    let mut s = B::new();
    for &c in &out_of("ps", &["-o", "lstart=", "-p", &p]) {
        if !(c == b' ' && s.last() == Some(&b' ')) {
            s.push(c);
        }
    }
    while s.last() == Some(&b'\n') {
        s.pop();
    }
    let s = s.strip_prefix(b" ").unwrap_or(&s);
    let s = String::from_utf8_lossy(s.strip_suffix(b" ").unwrap_or(s)).into_owned();
    if s.is_empty() {
        return B::new();
    }
    let mut e = out_of("date", &["-d", &s, "+%s"]);
    if e.is_empty() {
        e = out_of("date", &["-j", "-f", "%a %b %d %T %Y", &s, "+%s"]);
    }
    while e.last() == Some(&b'\n') {
        e.pop();
    }
    e
}
/// pid_tree PID : PID and every process under it
fn pid_tree(top: &[u8]) -> Vec<B> {
    let o = out_of("ps", &["-A", "-o", "pid=", "-o", "ppid="]);
    let mut p: HashMap<B, B> = HashMap::new();
    for l in lines(&o) {
        let w: Vec<&[u8]> = l.split(|c| b" \t".contains(c)).filter(|x| !x.is_empty()).collect();
        if w.first().is_some_and(|x| x.iter().all(u8::is_ascii_digit)) {
            p.insert(w[0].to_vec(), w.get(1).map(|x| x.to_vec()).unwrap_or_default());
        }
    }
    let mut v = vec![top.to_vec()];
    for x in p.keys() {
        let mut y = x.clone();
        for _ in 0..64 {
            if y == top {
                break;
            }
            match p.get(&y) {
                Some(z) => y = z.clone(),
                None => break,
            }
        }
        if y == top && x != top {
            v.push(x.clone());
        }
    }
    v
}
/// run_agent PID : the agent kit run started at or under PID (its marker in $KIT_CONF/run), if any; the markers of kit runs
/// that ended taken out
fn run_agent(conf: &[u8], pid: &[u8]) -> B {
    let d = cat(&[conf, b"/run"]);
    if !is_dir(&d) {
        return B::new();
    }
    let tree = pid_tree(pid);
    let mut fs: Vec<B> = std::fs::read_dir(bp(&d)).map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.first() != Some(&b'.')).collect()).unwrap_or_default();
    crate::check::coll_sort(&mut fs);
    let mut found = B::new();
    for p in fs {
        let f = cat(&[&d, b"/", &p]);
        if !is_file(&f) || p.is_empty() || !p.iter().all(u8::is_ascii_digit) {
            continue;
        }
        let ps = String::from_utf8_lossy(&p).into_owned();
        if !std::process::Command::new("ps").args(["-p", &ps]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success()) {
            let _ = std::fs::remove_file(bp(&f)); // (that kit run has ended)
            continue;
        }
        if found.is_empty() && tree.contains(&p) {
            found = f;
        }
    }
    if found.is_empty() {
        return B::new();
    }
    let t = std::fs::read(bp(&found)).unwrap_or_default();
    t.split(|&c| c == b'\n').next().unwrap_or(b"").to_vec()
}
/// agent_json NAME : {"name", "source", "rules", "skills", "mcp", "plugins"} of a kit agent; None: bash's
fn agent_json(ck: &mut Ck, n: &[u8]) -> Option<B> {
    let (mut fm, mut src) = (Vec::new(), B::new());
    if let Some(f) = ck.find_item(b"agent", n).ok()? {
        fm = crate::agents::fm_of(&f).0;
        let i = (0..f.len()).rev().find(|&i| f[i..].starts_with(b"/agents/")).unwrap_or(f.len());
        src = base(&f[..i]).to_vec();
    }
    let a = |k: &[u8]| jarr(&crate::agents::fm_val(&fm, k));
    Some(cat(&[b"{\"name\": ", &bj(n), b", \"source\": ", &bj(&src), b", \"rules\": ", &a(b"rules"), b", \"skills\": ", &a(b"skills"), b", \"mcp\": ", &a(b"mcp"), b", \"plugins\": ", &a(b"plugins"), b"}"]))
}
/// USED_EP's ep: a time's digits (YYYYMMDDHHMMSS…) as seconds since 1970; None: too short, or all zeros
fn ep(x: &[u8]) -> Option<f64> {
    let d: B = x.iter().copied().filter(u8::is_ascii_digit).collect();
    if d.len() < 14 || d.iter().all(|&c| c == b'0') {
        return None;
    }
    let g = |a: usize, b: usize| -> i64 { std::str::from_utf8(&d[a..b]).ok().and_then(|s| s.parse().ok()).unwrap_or(0) };
    let (mut y, m, dd) = (g(0, 4), g(4, 6), g(6, 8));
    y -= (m <= 2) as i64;
    let era = y / 400;
    let yoe = y - era * 400;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + dd - 1;
    Some(((era * 146097 + doe - 719468) * 86400 + g(8, 10) * 3600 + g(10, 12) * 60 + g(12, 14)) as f64)
}
fn fmt_num(v: f64) -> B {
    crate::awk::fmt(v).into_bytes()
}
/// used_first TOOL LOG : each skill and the first time that conversation read it (seconds since 1970). Each file (a Claude's
/// sub-agents' too) read on from where the last kit list --pid stopped ($KIT_CONF/cache/used: what was found and how far it
/// read); only whole lines. None: bash's (NUL bytes)
fn used_first(conf: &[u8], tool: &[u8], log: &[u8]) -> Option<HashMap<B, f64>> {
    let mut all: HashMap<B, f64> = HashMap::new();
    if !is_file(log) || !matches!(tool, b"claude" | b"codex") {
        return if tool == b"omp" && is_file(log) { None } else { Some(all) };
    }
    let c = cat(&[conf, b"/cache/used"]);
    if std::fs::create_dir_all(bp(&c)).is_err() {
        return Some(all);
    }
    let mut fs: Vec<B> = vec![log.to_vec()];
    if tool == b"claude" {
        // ls -tr LOG LOG's/subagents/*.jsonl: the oldest first (the same time: by name, backwards)
        let sd = cat(&[log.strip_suffix(b".jsonl").unwrap_or(log)]);
        fs.extend(glob(&sd, "subagents", ".jsonl", ""));
        let mt = |p: &[u8]| std::fs::metadata(bp(p)).and_then(|m| m.modified()).ok();
        let mut k: Vec<(Option<std::time::SystemTime>, B)> = fs.into_iter().filter(|p| std::fs::symlink_metadata(bp(p)).is_ok()).map(|p| (mt(&p), p)).collect();
        k.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        k.reverse();
        fs = k.into_iter().map(|x| x.1).collect();
    }
    let mut i = 0;
    for f in fs {
        if !is_file(&f) {
            continue;
        }
        i += 1;
        let (ck, n) = crate::list::cksum(&f);
        let cf = cat(&[&c, b"/", format!("{ck}-{n}").as_bytes()]);
        let old = std::fs::read(bp(&cf)).unwrap_or_default();
        let first = old.split(|&c| c == b'\n').next().unwrap_or(b"");
        let w: Vec<&[u8]> = first.split(|&c| c == b'\t').filter(|x| !x.is_empty()).collect();
        let (p, mut off, mut ta) = (w.get(1).copied().unwrap_or(b""), w.get(2).copied().unwrap_or(b"").to_vec(), w.get(3..).map(|x| x.join(&b'\t')).unwrap_or_default());
        let Ok(data) = std::fs::read(bp(&f)) else { continue };
        let sz = data.len();
        if off.is_empty() || !off.iter().all(u8::is_ascii_digit) {
            off = b"0".to_vec();
        }
        let mut offn: usize = std::str::from_utf8(&off).ok()?.parse().ok()?;
        let mut seen: HashMap<B, B> = HashMap::new();
        let mut order: Vec<B> = Vec::new();
        if p != &f[..] || sz < offn {
            offn = 0;
            ta = B::new();
            let _ = std::fs::write(bp(&cf), b"");
        } else {
            for l in lines(&old) {
                let a: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                if a[0] == b"S" {
                    let k = a.get(1).copied().unwrap_or(b"").to_vec();
                    if !seen.contains_key(&k) {
                        order.push(k.clone());
                    }
                    seen.insert(k, a.get(2).copied().unwrap_or(b"").to_vec());
                }
            }
        }
        if sz != offn {
            // a line still being written: read next time
            let mut end = sz;
            if sz > offn && data.last() != Some(&b'\n') {
                let t = &data[sz.saturating_sub(65536)..];
                let part = t.len() - t.iter().rposition(|&c| c == b'\n').map_or(0, |x| x + 1);
                end = (sz - part).max(offn);
            }
            let rows = if end > offn { crate::files::used_chunk(tool, &data[offn..end], i, f == log)? } else { Vec::new() };
            let mut tn: Option<f64> = if ta.is_empty() { None } else { Some(crate::awk::num(&ta)) };
            let mut tas = ta.clone();
            for r in rows {
                let x: Vec<&[u8]> = r.split(|&c| c == b'\t').collect();
                let g = |i: usize| x.get(i).copied().unwrap_or(b"");
                if g(4) == b"turn" {
                    tn = ep(g(5));
                    tas = tn.map(fmt_num).unwrap_or_default();
                    continue;
                }
                if g(4) == b"skill" {
                    let Some(e) = ep(g(0)).or(tn) else { continue };
                    let k = g(5).to_vec();
                    if seen.get(&k).is_none_or(|v| e < crate::awk::num(v)) {
                        if !seen.contains_key(&k) {
                            order.push(k.clone());
                        }
                        seen.insert(k, fmt_num(e));
                    }
                }
            }
            let mut o = cat(&[b"P\t", &f, b"\t", end.to_string().as_bytes(), b"\t", &tas, b"\n"]);
            order.sort();
            for k in &order {
                o.extend_from_slice(&cat(&[b"S\t", k, b"\t", &seen[k], b"\n"]));
            }
            let nf = cat(&[&cf, b".new"]);
            if std::fs::write(bp(&nf), &o).is_ok() {
                let _ = std::fs::rename(bp(&nf), bp(&cf));
            }
        }
        for k in &order {
            let v = crate::awk::num(&seen[k]);
            if all.get(k).is_none_or(|&x| v < x) {
                all.insert(k.clone(), v);
            }
        }
    }
    Some(all)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn needs_and_times() {
        assert_eq!(runs(b"Run node --flag -x scripts/x.mjs now\nuse npx @a/b\n"), (true, false));
        assert_eq!(runs(b"mynode x.js\nnode x.jsx\nnpm runner\n"), (false, false));
        assert_eq!(runs(b"python3 -m http.server\n"), (false, true));
        assert_eq!(runs(b"python x.pyc\npip3 install y\n"), (false, true));
        assert_eq!(runs(b"uv  run z\n"), (false, true));
        assert!(hook_runs(br#"{"command" : "node run.js"}"#, false) && !hook_runs(br#"{"command": "nodejs x"}"#, false));
        assert!(hook_runs(br#"{"bash":"python3\\ x"}"#, true));
        let v = needs_of(&[b"git>=2.50".to_vec(), b"frob >= 1.2".to_vec(), b"node>=18.2.min".to_vec(), b"node".to_vec(), b"Bad".to_vec(), b"git>=2.9".to_vec()]);
        assert_eq!(v, vec![(b"git".to_vec(), b"2.50".to_vec()), (b"frob".to_vec(), b"1.2".to_vec()), (b"node".to_vec(), b"18.2".to_vec())]);
        assert_eq!(ep(b"2026-11-13T04:00:01Z"), Some(1794542401.0));
        assert_eq!(ep(b"00000000000000000"), None);
        assert_eq!(first_num(b"\">=18.2 <20\"\n"), b"18.2");
        assert_eq!(bj(b"a\"\\\t\x01\xff"), b"\"a\\\"\\\\\\t\xff\"");
    }
}
