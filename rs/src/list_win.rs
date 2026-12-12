//! kit list --json on Windows (#291): kit.ps1's Cmd-List --json, List-Cached, Cmd-ListJson and List-Fields in kit-rs.exe,
//! the same JSON (unix/kit works its own out: list.rs hands it the cached one only). Paths as kit.ps1 joins them (Join-Path: \).
//! shortcut: what only omp configs or a conversation log can tell is not read: Here-Rows' omp levels (Omp-Levels, Omp-Nat:
//! none) and "loaded" when a skill changed after the agent started (Used-First: "unknown", as when kit.ps1 finds no log);
//! port them when a Windows machine runs omp with kit list --pid.
use crate::card::B;
use crate::check::{is_url, real_dir, src_name, yaml, Ck};
use crate::sh::json_s;
use crate::sha::sha1;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
#[cfg(windows)]
use crate::os;
/// (the unit tests run on Linux too: no processes there)
#[cfg(not(windows))]
mod os {
    pub fn proc_start(_: u32) -> Option<String> {
        None
    }
    pub fn proc_alive(_: u32) -> bool {
        false
    }
    pub fn procs() -> Vec<(u32, u32, String)> {
        Vec::new()
    }
    pub fn cmdline(_: u32) -> Option<String> {
        None
    }
}

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn pb(p: &Path) -> B {
    p.as_os_str().as_encoded_bytes().to_vec()
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn is_f(p: &[u8]) -> bool {
    bp(p).is_file()
}
fn is_d(p: &[u8]) -> bool {
    bp(p).is_dir()
}
/// the folder separator Join-Path writes (\\ on Windows; / where the unit tests run)
const SP: &[u8] = if cfg!(windows) { b"\\" } else { b"/" };
fn sep(c: &u8) -> bool {
    *c == b'/' || *c == b'\\'
}
/// Join-Path A B
fn join(a: &[u8], b: &[u8]) -> B {
    if a.is_empty() {
        return b.to_vec();
    }
    if a.last().is_some_and(sep) {
        cat(&[a, b])
    } else {
        cat(&[a, SP, b])
    }
}
/// Split-Path -Leaf
fn leaf(p: &[u8]) -> B {
    let t = &p[..p.iter().rposition(|c| !sep(c)).map_or(0, |i| i + 1)];
    t.rsplit(sep).next().unwrap_or(t).to_vec()
}
/// Split-Path -Parent ('' at the top)
fn parent(p: &[u8]) -> B {
    let t = &p[..p.iter().rposition(|c| !sep(c)).map_or(0, |i| i + 1)];
    match t.iter().rposition(sep) {
        Some(0) => p[..1].to_vec(),
        Some(i) if i == 2 && t[1] == b':' => t[..3].to_vec(),
        Some(i) => t[..i].to_vec(),
        None => B::new(),
    }
}
/// Read-Text: UTF-8, a BOM taken off
fn read(p: &[u8]) -> B {
    let d = std::fs::read(bp(p)).unwrap_or_default();
    d.strip_prefix(b"\xef\xbb\xbf").map(|x| x.to_vec()).unwrap_or(d)
}
fn lines(d: &[u8]) -> Vec<B> {
    d.split(|&c| c == b'\n').map(|l| l.to_vec()).collect()
}
fn trim_cr(l: &[u8]) -> &[u8] {
    l.strip_suffix(b"\r").unwrap_or(l)
}
/// Json-Arr: the values that are not empty
fn jarr(v: &[B]) -> B {
    cat(&[b"[", &v.iter().filter(|x| !x.is_empty()).map(|x| json_s(x)).collect::<Vec<_>>().join(&b", "[..]), b"]"])
}
/// Jn: '' or '-' null
fn jn(s: &[u8]) -> B {
    if s.is_empty() || s == b"-" {
        b"null".to_vec()
    } else {
        json_s(s)
    }
}
fn uniq(v: Vec<B>) -> Vec<B> {
    let mut seen = HashSet::new();
    v.into_iter().filter(|x| !x.is_empty() && seen.insert(x.clone())).collect()
}
fn sorted(mut v: Vec<B>) -> Vec<B> {
    v.sort();
    v
}
/// Yaml-Lines FILE (an error: none)
fn ylines(f: &[u8], fm: bool) -> Vec<B> {
    if !is_f(f) {
        return Vec::new();
    }
    yaml(f, &read(f), fm).0
}
fn yfrom(ls: &[B], k: &[u8]) -> Vec<B> {
    let (a, b) = (cat(&[k, b"\t"]), cat(&[k, b"[]\t"]));
    ls.iter().filter_map(|l| l.strip_prefix(&a[..]).or_else(|| l.strip_prefix(&b[..])).map(|x| x.to_vec())).collect()
}
fn yget(f: &[u8], k: &[u8]) -> Vec<B> {
    yfrom(&ylines(f, false), k)
}
/// names in DIR: its files ending in EXT (without it), or (DIRS) its folders with WITH in them; sorted as [StringComparer]::Ordinal
fn names_in(d: &[u8], ext: &[u8], dirs: Option<&[u8]>) -> Vec<B> {
    let Ok(r) = std::fs::read_dir(bp(d)) else { return Vec::new() };
    let mut v: Vec<B> = Vec::new();
    for e in r.flatten() {
        let n = e.file_name().into_encoded_bytes();
        let p = e.path();
        match dirs {
            Some(w) => {
                if p.is_dir() && (w.is_empty() || p.join(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(w) }).is_file()) {
                    v.push(n);
                }
            }
            None => {
                if p.is_file() && n.len() > ext.len() && n[n.len() - ext.len()..].eq_ignore_ascii_case(ext) {
                    v.push(n[..n.len() - ext.len()].to_vec());
                }
            }
        }
    }
    sorted(v)
}
fn hex(b: &[u8]) -> B {
    b.iter().flat_map(|x| format!("{x:02x}").into_bytes()).collect()
}
/// git's blob hash of T, its hex
fn blob(t: &[u8]) -> B {
    hex(&sha1(&cat(&[format!("blob {}\0", t.len()).as_bytes(), t])))
}
fn digits(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(u8::is_ascii_digit)
}
/// Ver-Ge A B
fn ver_ge(a: &[u8], b: &[u8]) -> bool {
    let x: Vec<&[u8]> = a.split(|&c| c == b'.').collect();
    let y: Vec<&[u8]> = b.split(|&c| c == b'.').collect();
    let num = |s: Option<&&[u8]>| -> u128 { s.map_or(0, |s| s.iter().filter(|c| c.is_ascii_digit()).fold(0u128, |n, c| n.saturating_mul(10).saturating_add((c - b'0') as u128))) };
    for i in 0..x.len().max(y.len()) {
        let (p, q) = (num(x.get(i)), num(y.get(i)));
        if p != q {
            return p > q;
        }
    }
    true
}
/// the first [0-9]+(\.[0-9]+)+ (MORE: at least one . part) or [0-9]+(\.[0-9]+)* in S
fn ver_in(s: &[u8], more: bool) -> B {
    let mut i = 0;
    while i < s.len() {
        if s[i].is_ascii_digit() {
            let st = i;
            let mut j = i;
            while j < s.len() && s[j].is_ascii_digit() {
                j += 1;
            }
            let mut parts = 0;
            while j + 1 < s.len() && s[j] == b'.' && s[j + 1].is_ascii_digit() {
                j += 1;
                while j < s.len() && s[j].is_ascii_digit() {
                    j += 1;
                }
                parts += 1;
            }
            if !more || parts > 0 {
                return s[st..j].to_vec();
            }
            i = j;
            continue;
        }
        i += 1;
    }
    B::new()
}
/// Get-Command NAME -CommandType Application (PATH, PATHEXT; not the Store's WindowsApps stubs): the first
fn prog_path(n: &[u8]) -> Option<B> {
    let path = std::env::var_os("PATH")?;
    let exts: Vec<String> = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into()).split(';').filter(|x| !x.is_empty()).map(|x| x.to_string()).collect();
    let n = String::from_utf8_lossy(n).into_owned();
    let has_ext = exts.iter().any(|e| n.to_ascii_lowercase().ends_with(&e.to_ascii_lowercase()));
    for d in std::env::split_paths(&path) {
        if d.as_os_str().is_empty() || d.to_string_lossy().to_ascii_lowercase().contains("windowsapps") {
            continue;
        }
        if (has_ext || !cfg!(windows)) && d.join(&n).is_file() {
            return Some(pb(&d.join(&n)));
        }
        for e in &exts {
            let f = d.join(format!("{n}{}", e.to_ascii_lowercase()));
            if f.is_file() {
                return Some(pb(&f));
            }
        }
    }
    None
}
fn has_cmd(n: &[u8]) -> bool {
    crate::sh::in_path(&String::from_utf8_lossy(n)).is_some()
}
/// Tool-Version EXE: what EXE --version says (stdout, then stderr; 4 KB each at most), given up after KIT_PROBE_WAIT s (5)
fn tool_version(p: &[u8]) -> B {
    use std::io::Read;
    let ms = std::env::var("KIT_PROBE_WAIT").ok().filter(|v| digits(v.as_bytes())).and_then(|v| v.parse::<u64>().ok()).map_or(5000, |s| s * 1000);
    let Ok(mut ch) = Command::new(bp(p)).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else { return B::new() };
    let rd = |o: Option<Box<dyn Read + Send>>| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut b = B::new();
            if let Some(o) = o {
                let _ = o.take(4096).read_to_end(&mut b);
            }
            let _ = tx.send(b);
        });
        rx
    };
    let ro = rd(ch.stdout.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    let re = rd(ch.stderr.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    let o = ro.recv_timeout(std::time::Duration::from_millis(ms)).unwrap_or_default();
    let _ = ch.kill();
    let e = re.recv_timeout(std::time::Duration::from_millis(1000)).unwrap_or_default();
    let _ = ch.wait();
    cat(&[&o, &e])
}

struct Tool {
    have: B,
    title: B,
    install: B,
    upgrade: B,
}

struct L {
    ck: Ck,
    conf: B,
    home: B,
    claude_dir: B,
    claude_json: B,
    codex_dir: B,
    omp_dir: B,
    agents_skills: B,
    kit_lib: B,
    state: Vec<B>,
    srcs: Vec<B>,
    dirs: Vec<B>,
    tools: Option<HashMap<B, Tool>>,
    py: Option<Option<B>>,
}

impl L {
    fn new() -> L {
        let k = crate::Kit::from_env();
        let conf = pb(&k.conf);
        let home = { let u = env("USERPROFILE"); if u.is_empty() { env("HOME") } else { u } };
        let ccd = env("CLAUDE_CONFIG_DIR");
        let (claude_dir, claude_json) = if ccd.is_empty() { (join(&home, b".claude"), join(&home, b".claude.json")) } else { (ccd.clone(), join(&ccd, b".claude.json")) };
        let or = |k: &str, d: B| { let v = env(k); if v.is_empty() { d } else { v } };
        let kit_lib = std::env::var_os("KIT_RS_PS1").filter(|v| !v.is_empty()).map(PathBuf::from).or_else(|| std::env::current_exe().ok()).and_then(|f| f.parent().map(pb)).unwrap_or_default();
        let mut ck = Ck::from_env();
        let state = lines(&read(&join(&conf, b"state.tsv"))).into_iter().filter(|l| !l.is_empty()).collect();
        let srcs: Vec<B> = ck.yget(&join(&conf, b"machine.yaml"), b"sources");
        let ksrc = or("AGENTKIT_SOURCES", join(&home, b"agentkit"));
        let dirs = srcs.iter().map(|s| {
            let d = if is_url(s) { join(&ksrc, src_name(s)) } else { s.clone() };
            real_dir(&d).unwrap_or(d)
        }).collect();
        L {
            ck,
            codex_dir: or("CODEX_HOME", join(&home, b".codex")),
            omp_dir: or("PI_CODING_AGENT_DIR", join(&home, b".omp/agent")),
            agents_skills: join(&home, b".agents/skills"),
            conf,
            home,
            claude_dir,
            claude_json,
            kit_lib,
            state,
            srcs,
            dirs,
            tools: None,
            py: None,
        }
    }
    fn state_get(&self, k: &[u8], n: &[u8]) -> Option<B> {
        for r in &self.state {
            let f: Vec<&[u8]> = r.split(|&c| c == b'\t').collect();
            if f[0].eq_ignore_ascii_case(k) && f.get(1).is_some_and(|x| x.eq_ignore_ascii_case(n)) {
                return Some(f.get(2).map(|x| x.to_vec()).unwrap_or_default());
            }
        }
        None
    }
    fn item_path(d: &[u8], k: &[u8], n: &[u8]) -> Option<B> {
        let r = match k {
            b"rule" => cat(&[b"rules/", n, b".md"]),
            b"skill" => cat(&[b"skills/", n, b"/SKILL.md"]),
            b"mcp" => cat(&[b"mcp/", n, b".yaml"]),
            b"agent" => cat(&[b"agents/", n, b".md"]),
            b"plugin" => cat(&[b"plugins/", n, b"/.claude-plugin/plugin.json"]),
            _ => return None,
        };
        // (Join-Path on Windows makes the child's / a \: team\rules\x.md, as kit.ps1's Item-Path prints it)
        let r: B = r.iter().map(|&c| if c == b'/' { SP[0] } else { c }).collect();
        Some(join(d, &r))
    }
    fn available(&self) -> Vec<B> {
        let mut v = Vec::new();
        for d in &self.dirs {
            for n in names_in(&join(d, b"rules"), b".md", None) {
                v.push(cat(&[b"rule:", &n]));
            }
            for n in names_in(&join(d, b"skills"), b"", Some(b"SKILL.md")) {
                v.push(cat(&[b"skill:", &n]));
            }
            for n in names_in(&join(d, b"mcp"), b".yaml", None) {
                v.push(cat(&[b"mcp:", &n]));
            }
            for n in names_in(&join(d, b"agents"), b".md", None) {
                v.push(cat(&[b"agent:", &n]));
            }
            for n in names_in(&join(d, b"plugins"), b"", Some(b".claude-plugin/plugin.json")) {
                v.push(cat(&[b"plugin:", &n]));
            }
        }
        uniq(v)
    }
    fn kit_items(&self, sec: &[u8]) -> Vec<B> {
        let mut v = Vec::new();
        for d in &self.dirs {
            let ls = ylines(&join(d, b"kit.yaml"), false);
            for k in [&b"rule"[..], b"skill", b"mcp", b"plugin"] {
                for n in yfrom(&ls, &cat(&[sec, b".", k, b"s"])) {
                    v.push(cat(&[k, b":", &n]));
                }
            }
        }
        uniq(v)
    }
    fn wanted(&self) -> Vec<B> {
        let m = join(&self.conf, b"machine.yaml");
        let ls = ylines(&m, false);
        let rm = yfrom(&ls, b"removed");
        let mut v = self.kit_items(b"required");
        v.extend(yfrom(&ls, b"added").into_iter().filter(|x| !rm.contains(x)));
        uniq(v)
    }
    fn py_path(&mut self) -> Option<B> {
        if self.py.is_none() {
            self.py = Some(prog_path(b"python.exe"));
        }
        self.py.clone().flatten()
    }
    fn tool_file(&self, n: &[u8]) -> Option<B> {
        if !tool_ok(n) {
            return None;
        }
        let f = cat(&[n, b".yaml"]);
        for d in [join(&self.kit_lib, b"tools"), join(&parent(&self.kit_lib), b"tools")] {
            let p = join(&d, &f);
            if is_f(&p) {
                return Some(p);
            }
        }
        if is_f(&join(&self.conf, b"machine.yaml")) {
            for d in &self.dirs {
                let p = join(&join(d, b"tools"), &f);
                if is_f(&p) {
                    return Some(p);
                }
            }
        }
        None
    }
    /// Tool-Cache
    fn tool_cache(&mut self) {
        if self.tools.is_some() {
            return;
        }
        let mut ds: Vec<B> = Vec::new();
        if is_f(&join(&self.conf, b"machine.yaml")) {
            ds.extend(self.dirs.iter().map(|d| join(d, b"tools")));
        }
        ds.push(join(&self.kit_lib, b"tools"));
        ds.push(join(&parent(&self.kit_lib), b"tools"));
        let mut all = Vec::new();
        for d in ds {
            all.extend(names_in(&d, b".yaml", None));
        }
        let mut m = HashMap::new();
        for n in uniq(all).into_iter().filter(|n| tool_ok(n)) {
            let f = self.tool_file(&n);
            let have = f.as_ref().map_or(B::new(), |f| {
                let mut bins = yget(f, b"bin");
                if bins.is_empty() {
                    bins.push(n.clone());
                }
                bins.iter().filter(|b| bin_ok(b)).find_map(|b| prog_path(b).map(|p| ver_in(&tool_version(&p), true)).filter(|v| !v.is_empty())).unwrap_or_default()
            });
            let title = f.as_ref().and_then(|f| yget(f, b"title").into_iter().next()).filter(|t| !t.is_empty()).unwrap_or_else(|| n.clone());
            let mut picks: Vec<(B, B)> = Vec::new();
            if let Some(f) = &f {
                for l in yget(f, b"install.windows") {
                    let w: Vec<&[u8]> = l.split(|c| c.is_ascii_whitespace()).filter(|w| !w.is_empty()).collect();
                    if w.len() != 2 || !pkg_ok(w[0], w[1]) {
                        continue;
                    }
                    let ok = match w[0] {
                        b"brew" | b"scoop" | b"winget" => has_cmd(w[0]),
                        b"pip" => self.py_path().is_some(),
                        _ => false,
                    };
                    if ok {
                        picks.push((w[0].to_vec(), w[1].to_vec()));
                    }
                }
            }
            let (install, upgrade) = picks.first().map_or((B::new(), B::new()), |(m, p)| (argv(b"install", m, p), argv(b"upgrade", m, p)));
            m.insert(n, Tool { have, title, install, upgrade });
        }
        self.tools = Some(m);
    }
    fn needs_one(&mut self, n: &[u8], m: &[u8]) -> B {
        self.tool_cache();
        let c = self.tools.as_ref().unwrap().get(n);
        let h = c.map_or(B::new(), |c| c.have.clone());
        let t = c.map_or(n.to_vec(), |c| c.title.clone());
        let ok = !h.is_empty() && (m.is_empty() || ver_ge(&h, m));
        let i = match c {
            Some(c) if !ok => if h.is_empty() { c.install.clone() } else { c.upgrade.clone() },
            _ => B::new(),
        };
        cat(&[b"{\"tool\": ", &json_s(n), b", \"title\": ", &json_s(&t), b", \"min\": ", &json_s(m), b", \"have\": ", &json_s(&h), b", \"ok\": ", if ok { b"true" } else { b"false" }, b", \"install\": ", &json_s(&i), b"}"])
    }
    /// Needs-Json D SRC
    fn needs_json(&mut self, d: &[u8], src: &[u8]) -> B {
        let v: Vec<B> = skill_needs(d, src).into_iter().map(|(n, m)| self.needs_one(&n, &m)).collect();
        cat(&[b"[", &v.join(&b", "[..]), b"]"])
    }
    /// Packages-Json D N
    fn packages_json(&mut self, d: &[u8], n: &[u8]) -> B {
        let mut items: Vec<B> = Vec::new();
        if pkgs_need(d) {
            let s = join(&join(&self.conf, b"deps"), n);
            let fresh = deps_fresh(d, &s);
            let had = is_d(&join(&s, b"node_modules"));
            let c = if prog_path(b"npm.cmd").is_some() {
                let sub: &[u8] = if is_f(&join(d, b"package-lock.json")) { b"ci" } else { b"install" };
                cat(&[b"npm ", sub, b" --ignore-scripts --omit=dev --no-audit --no-fund"])
            } else {
                B::new()
            };
            let bad = if fresh { B::new() } else { npm_bad(d, &self.home) };
            items.push(cat(&[b"{\"kind\": \"npm\", \"ok\": ", tf(fresh), b", \"had\": ", tf(had), b", \"install\": ", &json_s(&c), b", \"bad\": ", &json_s(&bad), b"}"]));
        }
        if pypkgs_need(d) {
            let s = join(&join(&self.conf, b"pydeps"), n);
            let ok = is_f(&join(&s, b"venv\\Scripts\\python.exe")) && same_bytes(&join(d, b"requirements.txt"), &join(&join(&s, b".kit-src"), b"requirements.txt"));
            let had = is_d(&join(&s, b"venv"));
            let c = if self.py_path().is_some() { PIP_CMD.as_bytes().to_vec() } else { B::new() };
            let bad = py_reqs_bad(&join(d, b"requirements.txt"));
            items.push(cat(&[b"{\"kind\": \"pip\", \"ok\": ", tf(ok), b", \"had\": ", tf(had), b", \"install\": ", &json_s(&c), b", \"bad\": ", &json_s(&bad), b"}"]));
        }
        if items.is_empty() {
            return B::new();
        }
        cat(&[b", \"packages\": [", &items.join(&b", "[..]), b"]"])
    }
    /// Mcp-ListJson F N
    fn mcp_json(&mut self, f: &[u8], n: &[u8]) -> B {
        let info = self.ck.mcp_info(f, n, false).unwrap_or_default();
        let get = |t: &[u8]| -> Vec<B> { info.split(|&c| c == b'\n').filter_map(|l| l.strip_prefix(&cat(&[t, b"\t"])[..]).map(|x| x.to_vec())).collect() };
        let t = get(b"T").into_iter().next().filter(|x| !x.is_empty()).unwrap_or_else(|| b"stdio".to_vec());
        let vars: Vec<B> = get(b"V").iter().map(|v| cat(&[b"{\"name\": ", &json_s(v), b", \"set\": ", tf(!env(&String::from_utf8_lossy(v)).is_empty()), b"}"])).collect();
        let mut needs: Vec<(B, B)> = Vec::new();
        let mut seen = HashSet::new();
        for r in get(b"R") {
            if seen.insert(r.clone()) {
                needs.push((r, B::new()));
            }
        }
        for r in yget(f, b"requires") {
            let (a, b) = match r.windows(2).position(|w| w == b">=") {
                Some(i) => (r[..i].to_vec(), r[i + 2..].to_vec()),
                None => (r.clone(), B::new()),
            };
            let nm: B = a.into_iter().filter(|c| *c != b' ' && *c != b'\t').collect();
            let mn: B = b.into_iter().filter(|c| *c != b' ' && *c != b'\t').collect();
            if tool_ok(&nm) && seen.insert(nm.clone()) {
                needs.push((nm, mn));
            }
        }
        let nj: Vec<B> = needs.iter().map(|(a, b)| self.needs_one(a, b)).collect();
        let mut pj = B::new();
        if let Some(pl) = get(b"P").into_iter().next() {
            let mut pk: Vec<B> = pl.split(|&c| c == b'\t').map(|x| x.to_vec()).collect();
            pk.resize(7, B::new());
            let s = join(&join(&self.conf, b"mcp-deps"), n);
            let ok = !pk[2].is_empty() && crate::list::installed_bin(&bp(&self.conf), Path::new(""), &[n.to_vec(), pk[0].clone(), pk[1].clone(), pk[2].clone(), pk[4].clone()]).is_some();
            let had = is_d(&join(&s, b"node_modules")) || is_d(&join(&s, b"venv"));
            let mut bad = pk[6].clone();
            if bad.is_empty() && pk[2].is_empty() {
                bad = cat(&["沒有固定版本：kit 只裝固定的版本（寫成 ".as_bytes(), &pk[1], "@版本）".as_bytes()]);
            }
            let c = if pk[0] == b"npm" {
                if prog_path(b"npm.cmd").is_some() { b"npm install --ignore-scripts --omit=dev --no-audit --no-fund".to_vec() } else { B::new() }
            } else if self.py_path().is_some() {
                PIP_CMD.as_bytes().to_vec()
            } else {
                B::new()
            };
            pj = cat(&[b"{\"kind\": ", &json_s(&pk[0]), b", \"package\": ", &json_s(&pk[1]), b", \"version\": ", &json_s(&pk[2]), b", \"ok\": ", tf(ok), b", \"had\": ", tf(had), b", \"install\": ", &json_s(&c), b", \"bad\": ", &json_s(&bad), b"}"]);
        }
        cat(&[b", \"type\": ", &json_s(&t), b", \"vars\": [", &vars.join(&b", "[..]), b"], \"needs\": [", &nj.join(&b", "[..]), b"], \"packages\": [", &pj, b"]"])
    }
}

const PIP_CMD: &str = "python -m venv venv; venv\\Scripts\\python.exe -m pip install --only-binary=:all: --no-input --disable-pip-version-check -r requirements.txt";

fn tf(b: bool) -> &'static [u8] {
    if b {
        b"true"
    } else {
        b"false"
    }
}
fn tool_ok(n: &[u8]) -> bool {
    n.first().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) && n.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}
fn bin_ok(b: &[u8]) -> bool {
    b.first().is_some_and(u8::is_ascii_alphanumeric) && b.iter().all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(c))
}
fn pkg_ok(m: &[u8], p: &[u8]) -> bool {
    let mut p = p;
    if m == b"scoop" {
        for x in [&b"main/"[..], b"extras/", b"versions/"] {
            if let Some(r) = p.strip_prefix(x) {
                p = r;
                break;
            }
        }
    }
    if m == b"apt" && p.last().is_some_and(|c| *c == b'-' || *c == b'+') {
        return false;
    }
    let extra: &[u8] = if m == b"brew" { b"@._+-" } else { b"._+-" };
    p.first().is_some_and(u8::is_ascii_alphanumeric) && p.iter().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
}
/// Tool-Argv MODE M PKG, joined with blanks
fn argv(mode: &[u8], m: &[u8], p: &[u8]) -> B {
    let up = mode == b"upgrade";
    let v: Vec<&[u8]> = match m {
        b"brew" => vec![b"brew", if up { b"upgrade" } else { b"install" }, p],
        b"apt" => vec![b"apt-get", b"install", b"-y", p],
        b"pip" => {
            let mut v: Vec<&[u8]> = vec![b"python", b"-m", b"pip", b"install", b"--user", b"--only-binary=:all:"];
            if up {
                v.push(b"--upgrade");
            }
            v.push(p);
            v
        }
        b"winget" if up => vec![b"winget", b"upgrade", b"--id", p, b"-e", b"--accept-source-agreements", b"--accept-package-agreements"],
        b"winget" => vec![b"winget", b"install", b"--id", p, b"-e", b"--scope", b"user", b"--accept-source-agreements", b"--accept-package-agreements"],
        b"scoop" => vec![b"scoop", if up { b"update" } else { b"install" }, p],
        _ => vec![],
    };
    v.join(&b' ')
}
fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}
fn blanks(l: &[u8], mut j: usize) -> Option<usize> {
    let s = j;
    while j < l.len() && (l[j] == b' ' || l[j] == b'\t') {
        j += 1;
    }
    (j > s).then_some(j)
}
fn path_c(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"./_-".contains(&c)
}
/// [./A-Za-z0-9_-]+\.(EXTS)([^A-Za-z0-9]|$) at J
fn file_with(l: &[u8], j: usize, exts: &[&[u8]]) -> bool {
    let e = j + l[j..].iter().take_while(|&&c| path_c(c)).count();
    (j + 1..=e).any(|k| exts.iter().any(|x| k >= j + 1 + x.len() && l[..k].ends_with(x) && k - x.len() > j) && l.get(k).is_none_or(|c| !c.is_ascii_alphanumeric()))
}
fn node_line(l: &[u8]) -> bool {
    (0..l.len()).any(|i| {
        if i > 0 && word(l[i - 1]) {
            return false;
        }
        let r = &l[i..];
        if r.starts_with(b"node") {
            let Some(mut j) = blanks(l, i + 4) else { return false };
            loop {
                if file_with(l, j, &[b".mjs", b".cjs", b".js"]) {
                    return true;
                }
                // -opt[ \t]+
                if l.get(j) == Some(&b'-') {
                    let k = j + 1 + l[j + 1..].iter().take_while(|c| c.is_ascii_alphabetic() || **c == b'-').count();
                    if k > j + 1 {
                        if let Some(n) = blanks(l, k) {
                            j = n;
                            continue;
                        }
                    }
                }
                return false;
            }
        }
        if r.starts_with(b"npx") {
            return blanks(l, i + 3).is_some_and(|j| l.get(j).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'@'));
        }
        if r.starts_with(b"npm") {
            return blanks(l, i + 3).is_some_and(|j| [&b"run"[..], b"install", b"ci", b"exec"].iter().any(|w| l[j..].starts_with(w) && l.get(j + w.len()).is_none_or(|c| !c.is_ascii_alphabetic())));
        }
        false
    })
}
fn py_line(l: &[u8]) -> bool {
    (0..l.len()).any(|i| {
        if i > 0 && word(l[i - 1]) {
            return false;
        }
        let r = &l[i..];
        if r.starts_with(b"python") {
            let s = i + 6 + usize::from(l.get(i + 6) == Some(&b'3'));
            let try_at = |s: usize| {
                blanks(l, s).is_some_and(|j| (l[j..].starts_with(b"-m") && blanks(l, j + 2).is_some_and(|k| l.get(k).is_some_and(u8::is_ascii_alphabetic))) || file_with(l, j, &[b".py"]))
            };
            if try_at(s) || (s != i + 6 && try_at(i + 6)) {
                return true;
            }
        }
        if r.starts_with(b"pip") {
            let s = i + 3 + usize::from(l.get(i + 3) == Some(&b'3'));
            if blanks(l, s).is_some_and(|j| l[j..].starts_with(b"install")) {
                return true;
            }
        }
        if r.starts_with(b"uv") && blanks(l, i + 2).is_some_and(|j| l[j..].starts_with(b"run")) {
            return true;
        }
        false
    })
}
/// "(command|bash)"[ \t\f\v\r]*:[ \t\f\v\r]*"PROG[ \\]
fn hook_runs(l: &[u8], progs: &[&[u8]]) -> bool {
    let ws = |c: u8| b" \t\x0c\x0b\r".contains(&c);
    for k in [&b"\"command\""[..], b"\"bash\""] {
        let mut from = 0;
        while let Some(p) = l[from..].windows(k.len()).position(|w| w == k) {
            let mut j = from + p + k.len();
            from += p + 1;
            while j < l.len() && ws(l[j]) {
                j += 1;
            }
            if l.get(j) != Some(&b':') {
                continue;
            }
            j += 1;
            while j < l.len() && ws(l[j]) {
                j += 1;
            }
            if l.get(j) != Some(&b'"') {
                continue;
            }
            if progs.iter().any(|x| l[j + 1..].starts_with(x) && matches!(l.get(j + 1 + x.len()), Some(b' ') | Some(b'\\'))) {
                return true;
            }
        }
    }
    false
}
fn json_get(f: &[u8], path: &[u8]) -> Option<B> {
    if !is_f(f) {
        return None;
    }
    crate::json::Doc::parse(&read(f)).ok()?.get(path, b".")
}
/// Skill-Needs D SRC : (name, min) per program
fn skill_needs(d: &[u8], src: &[u8]) -> Vec<(B, B)> {
    let sk = join(d, b"SKILL.md");
    let has = is_f(&sk);
    let mut raw: Vec<B> = Vec::new();
    if has {
        raw.extend(yfrom(&ylines(&sk, true), b"requires"));
    }
    if !src.is_empty() {
        raw.extend(yget(&join(src, b"kit.yaml"), &cat(&[b"requires.", &leaf(d)])));
    }
    if has {
        let t = read(&sk);
        let (mut node, mut py) = (false, false);
        for l in t.split(|&c| c == b'\n') {
            node = node || node_line(l);
            py = py || py_line(l);
        }
        if node {
            raw.push(b"node".to_vec());
        }
        if py {
            raw.push(b"python".to_vec());
        }
    }
    let mut low: HashMap<B, B> = HashMap::new();
    let pj = join(d, b"package.json");
    if is_f(&pj) {
        if let Some(e) = json_get(&pj, b"engines.node") {
            let v = ver_in(&e, false);
            if !e.is_empty() && !v.is_empty() {
                low.insert(b"node".to_vec(), v);
            }
        }
    }
    if bp(&join(d, b"requirements.txt")).exists() || bp(&join(d, b"pyproject.toml")).exists() {
        raw.push(b"python".to_vec());
    }
    let hd = join(d, b"hooks");
    if is_d(&hd) {
        let mut hf: Vec<B> = std::fs::read_dir(bp(&hd)).map(|r| r.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.len() > 5 && n[n.len() - 5..].eq_ignore_ascii_case(b".json")).collect()).unwrap_or_default();
        hf.sort();
        for f in hf {
            let t = read(&join(&hd, &f));
            let ls: Vec<&[u8]> = t.split(|&c| c == b'\n').collect();
            if ls.iter().any(|l| hook_runs(l, &[b"node"])) {
                raw.push(b"node".to_vec());
            }
            if ls.iter().any(|l| hook_runs(l, &[b"python", b"python3"])) {
                raw.push(b"python".to_vec());
            }
        }
    }
    let mut ord: Vec<B> = Vec::new();
    let mut min: HashMap<B, B> = HashMap::new();
    for r in raw {
        let (a, b) = match r.windows(2).position(|w| w == b">=") {
            Some(i) => (r[..i].to_vec(), r[i + 2..].to_vec()),
            None => (r.clone(), B::new()),
        };
        let n: B = a.into_iter().filter(|c| !c.is_ascii_whitespace()).collect();
        let m: B = b.into_iter().filter(|c| !c.is_ascii_whitespace()).collect();
        if !tool_ok(&n) {
            continue;
        }
        if !min.contains_key(&n) {
            ord.push(n.clone());
            min.insert(n.clone(), B::new());
        }
        let cur = min[&n].clone();
        let valid = !m.is_empty() && m[0].is_ascii_digit() && m.split(|&c| c == b'.').all(digits);
        if valid && (cur.is_empty() || !ver_ge(&cur, &m)) {
            min.insert(n, m);
        }
    }
    ord.into_iter()
        .map(|n| {
            let mut m = min[&n].clone();
            if let Some(l) = low.get(&n) {
                if m.is_empty() || (ver_ge(l, &m) && *l != m) {
                    m = l.clone();
                }
            }
            (n, m)
        })
        .collect()
}
fn same_bytes(a: &[u8], b: &[u8]) -> bool {
    matches!((std::fs::read(bp(a)), std::fs::read(bp(b))), (Ok(x), Ok(y)) if x == y)
}
fn pkgs_need(d: &[u8]) -> bool {
    let pj = join(d, b"package.json");
    if !is_f(&pj) || is_d(&join(d, b"node_modules")) {
        return false;
    }
    let Some(v) = json_get(&pj, b"dependencies") else { return false };
    let v: B = v.into_iter().filter(|c| !c.is_ascii_whitespace()).collect();
    !v.is_empty() && v != b"{}"
}
fn deps_fresh(d: &[u8], s: &[u8]) -> bool {
    let src = join(s, b".kit-src");
    if !is_d(&join(s, b"node_modules")) || !same_bytes(&join(d, b"package.json"), &join(&src, b"package.json")) {
        return false;
    }
    let lock = join(d, b"package-lock.json");
    if is_f(&lock) {
        same_bytes(&lock, &join(&src, b"package-lock.json"))
    } else {
        !bp(&join(&src, b"package-lock.json")).exists()
    }
}
fn pypkgs_need(d: &[u8]) -> bool {
    let rq = join(d, b"requirements.txt");
    if !is_f(&rq) {
        return false;
    }
    if std::fs::symlink_metadata(bp(&join(d, b".venv"))).is_ok_and(|m| !m.file_type().is_symlink()) {
        return false;
    }
    read(&rq).split(|&c| c == b'\n').any(|l| {
        let t = l.trim_ascii_start();
        !(t.is_empty() || t[0] == b'#') && !l.iter().all(|c| c.is_ascii_whitespace())
    })
}
/// Py-ReqsBad F : the first line that is not a plain requirement ("N: line"), else ''
fn py_reqs_bad(f: &[u8]) -> B {
    let t = read(f);
    let mut ls: Vec<&[u8]> = t.split(|&c| c == b'\n').collect();
    if ls.last() == Some(&&b""[..]) {
        ls.pop();
    }
    for (i, raw) in ls.iter().enumerate() {
        let l0 = trim_cr(raw);
        // -replace '(^|[ \t])#.*$', ''
        let cut = (0..l0.len()).find(|&k| l0[k] == b'#' && (k == 0 || l0[k - 1] == b' ' || l0[k - 1] == b'\t')).unwrap_or(l0.len());
        let l = &l0[..cut];
        let l = &l[l.iter().position(|c| *c != b' ' && *c != b'\t').unwrap_or(l.len())..];
        let l = &l[..l.iter().rposition(|c| *c != b' ' && *c != b'\t').map_or(0, |e| e + 1)];
        if l.is_empty() {
            continue;
        }
        let opt = (0..l.len()).any(|k| l[k] == b'-' && (k == 0 || l[k - 1] == b' ' || l[k - 1] == b'\t'));
        if opt || !req_ok(l) {
            return cat(&[(i + 1).to_string().as_bytes(), b": ", l0]);
        }
    }
    B::new()
}
fn req_ok(l: &[u8]) -> bool {
    let ws = |l: &[u8], mut j: usize| {
        while j < l.len() && (l[j] == b' ' || l[j] == b'\t') {
            j += 1;
        }
        j
    };
    if !l.first().is_some_and(u8::is_ascii_alphanumeric) {
        return false;
    }
    let mut j = 1 + l[1..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"._-".contains(c)).count();
    if !l[j - 1].is_ascii_alphanumeric() {
        return false;
    }
    j = ws(l, j);
    if l.get(j) == Some(&b'[') {
        let k = j + 1 + l[j + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"._, -".contains(c)).count();
        if l.get(k) != Some(&b']') {
            return false;
        }
        j = ws(l, k + 1);
    }
    let ver = |j: usize| -> Option<usize> {
        let op = [&b"==="[..], b"==", b">=", b"<=", b"~=", b"!=", b"<", b">"].into_iter().find(|o| l[j..].starts_with(o))?;
        let k = ws(l, j + op.len());
        let e = k + l[k..].iter().take_while(|c| c.is_ascii_alphanumeric() || b".*+!_-".contains(c)).count();
        (e > k).then_some(e)
    };
    if let Some(mut e) = ver(j) {
        loop {
            let k = ws(l, e);
            if l.get(k) == Some(&b',') {
                match ver(ws(l, k + 1)) {
                    Some(n) => {
                        e = n;
                        continue;
                    }
                    None => return false,
                }
            }
            break;
        }
        j = ws(l, e);
    }
    if l.get(j) == Some(&b';') {
        j += 1 + l[j + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || b"_.<>=!~\"() \t'".contains(c)).count();
    }
    j == l.len()
}
fn unq(v: &[u8]) -> B {
    if v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"' {
        v[1..v.len() - 1].to_vec()
    } else {
        v.to_vec()
    }
}
fn npm_spec_ok(v: &[u8]) -> bool {
    if !(v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"') {
        return false;
    }
    let mut s = unq(v);
    if let Some(r) = s.strip_prefix(b"npm:") {
        let r = r.to_vec();
        let j = if r.len() > 1 { r[1..].iter().position(|&c| c == b'@').map(|x| x + 1) } else { None };
        let (nm, rest) = match j {
            None => (r.clone(), B::new()),
            Some(j) => (r[..j].to_vec(), r[j + 1..].to_vec()),
        };
        let part = |x: &[u8]| !x.is_empty() && x.iter().all(|c| c.is_ascii_alphanumeric() || b"._~-".contains(c));
        let ok = match nm.strip_prefix(b"@") {
            Some(x) => x.iter().position(|&c| c == b'/').is_some_and(|i| part(&x[..i]) && part(&x[i + 1..])),
            None => part(&nm),
        };
        if !ok || nm.first().is_some_and(|c| *c == b'.' || *c == b'_') {
            return false;
        }
        s = rest;
    }
    s.iter().all(|c| c.is_ascii_alphanumeric() || b" .*^~<>=|+-".contains(c)) && !s.starts_with(b".")
}
fn npm_registry(home: &[u8]) -> B {
    let f = join(home, b".npmrc");
    if !is_f(&f) {
        return B::new();
    }
    let mut r = B::new();
    for l in read(&f).split(|&c| c == b'\n') {
        let l = trim_cr(l);
        let t = &l[l.iter().take_while(|c| **c == b' ' || **c == b'\t').count()..];
        if let Some(x) = t.strip_prefix(b"registry") {
            let x = &x[x.iter().take_while(|c| **c == b' ' || **c == b'\t').count()..];
            if x.first() == Some(&b'=') {
                let e = l.iter().position(|&c| c == b'=').unwrap_or(0) + 1;
                let v = &l[e..];
                let v = &v[v.iter().take_while(|c| **c == b' ' || **c == b'\t').count()..];
                r = v[..v.iter().rposition(|c| *c != b' ' && *c != b'\t').map_or(0, |i| i + 1)].to_vec();
            }
        }
    }
    let Some(rest) = r.strip_prefix(b"https://") else { return B::new() };
    let h = rest.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'.' || **c == b'-').count();
    if h == 0 {
        return B::new();
    }
    let mut k = h;
    if rest.get(k) == Some(&b':') {
        let n = rest[k + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if n == 0 {
            return B::new();
        }
        k += 1 + n;
    }
    if k < rest.len() && (rest[k] != b'/' || !rest[k..].iter().all(|c| c.is_ascii_alphanumeric() || b"._~%/-".contains(c))) {
        return B::new();
    }
    if !r.ends_with(b"/") {
        r.push(b'/');
    }
    r
}
fn tarball_ok(v: &[u8], reg: &[u8]) -> bool {
    if !(v.len() >= 2 && v[0] == b'"' && v[v.len() - 1] == b'"') {
        return false;
    }
    let s = unq(v);
    let s = if let Some(x) = s.strip_prefix(b"https://registry.npmjs.org/") {
        x.to_vec()
    } else if !reg.is_empty() && s.starts_with(reg) {
        s[reg.len()..].to_vec()
    } else {
        return false;
    };
    s.len() > 4 && s.ends_with(b".tgz") && s.iter().all(|c| c.is_ascii_alphanumeric() || b"@._~%+/-".contains(c)) && s.windows(3).any(|w| w == b"/-/")
}
/// Json-LeavesOf F: each leaf's keys and value; None: not JSON
fn leaves_of(f: &[u8]) -> Option<Vec<Vec<B>>> {
    let d = crate::json::Doc::parse(&read(f)).ok()?;
    Some(d.leaves().split(|&c| c == b'\n').filter(|l| !l.is_empty()).map(|l| l.split(|&c| c == b'\t').map(|x| x.to_vec()).collect()).collect())
}
/// Npm-Bad D
fn npm_bad(d: &[u8], home: &[u8]) -> B {
    let Some(rows) = leaves_of(&join(d, b"package.json")) else { return "package.json: 讀不懂".as_bytes().to_vec() };
    for r in &rows {
        let val = r.last().cloned().unwrap_or_default();
        let empty = r.len() == 2 && (val == b"{}" || val == b"[]");
        if [&b"dependencies"[..], b"optionalDependencies", b"peerDependencies", b"devDependencies"].contains(&&r[0][..]) && !empty && (r.len() != 3 || !npm_spec_ok(&val)) {
            return cat(&[b"package.json: ", &r[0], b".", r.get(1).map_or(&b""[..], |x| x), b" = ", &unq(&val)]);
        }
        if r[0] == b"workspaces" && !empty {
            return cat(&[b"package.json: ", &r[..r.len() - 1].join(&b'.'), b" = ", &unq(&val)]);
        }
        if r[0] == b"overrides" && r.len() >= 3 && !npm_spec_ok(&val) {
            let u = unq(&val);
            let ref_ok = u.len() > 1 && u[0] == b'$' && u[1..].iter().all(|c| c.is_ascii_alphanumeric() || b"@._/~-".contains(c));
            if !ref_ok {
                return cat(&[b"package.json: ", &r[..r.len() - 1].join(&b'.'), b" = ", &u]);
            }
        }
    }
    let lock = join(d, b"package-lock.json");
    if !is_f(&lock) {
        return B::new();
    }
    let Some(rows) = leaves_of(&lock) else { return "package-lock.json: 讀不懂".as_bytes().to_vec() };
    let reg = npm_registry(home);
    let mut lab: HashMap<B, B> = HashMap::new();
    let mut ord: Vec<B> = Vec::new();
    let mut f: HashMap<B, B> = HashMap::new();
    let mut has = false;
    for r in &rows {
        if r[0] == b"packages" && r.len() >= 3 {
            if r[1].is_empty() {
                continue;
            }
            let p = cat(&[b"p\t", &r[1]]);
            if !lab.contains_key(&p) {
                lab.insert(p.clone(), r[1].clone());
                ord.push(p.clone());
            }
            if r.len() == 4 {
                f.insert(cat(&[&p, b"\t", &r[2]]), r[3].clone());
            }
            has = true;
            continue;
        }
        if r[0] == b"dependencies" && r.len() >= 4 {
            let mut l = cat(&[b"node_modules/", &r[1]]);
            let mut i = 2;
            while i + 2 < r.len() - 1 && r[i] == b"dependencies" {
                l = cat(&[&l, b"/node_modules/", &r[i + 1]]);
                i += 2;
            }
            let p = cat(&[b"v\t", &l]);
            if !lab.contains_key(&p) {
                lab.insert(p.clone(), l.clone());
                ord.push(p.clone());
            }
            if i == r.len() - 2 {
                f.insert(cat(&[&p, b"\t", &r[i]]), r[r.len() - 1].clone());
            }
        }
    }
    for p in &ord {
        let v1 = p.starts_with(b"v");
        if has == v1 {
            continue;
        }
        let g = |k: &[u8]| f.get(&cat(&[p, b"\t", k])).cloned().unwrap_or_default();
        if g(b"link") == b"true" {
            return cat(&[b"package-lock.json: ", &lab[p], b": link"]);
        }
        if g(if v1 { b"bundled" } else { b"inBundle" }) == b"true" {
            continue;
        }
        let rs = g(b"resolved");
        if !tarball_ok(&rs, &reg) {
            return cat(&[b"package-lock.json: ", &lab[p], b": resolved ", &if rs.is_empty() { "（沒有）".as_bytes().to_vec() } else { unq(&rs) }]);
        }
        let ig = g(b"integrity");
        if !(ig.starts_with(b"\"sha") && ig.len() > 4 && { let k = 4 + ig[4..].iter().take_while(|c| c.is_ascii_digit()).count(); k > 4 && ig.get(k) == Some(&b'-') }) {
            return cat(&[b"package-lock.json: ", &lab[p], "：沒有 integrity".replace('：', ": ").as_bytes()]);
        }
    }
    B::new()
}
/// Json-Keys F PATH
fn json_keys(f: &[u8], path: &[&[u8]]) -> Vec<B> {
    if !is_f(f) {
        return Vec::new();
    }
    let Ok(d) = crate::json::Doc::parse(&read(f)) else { return Vec::new() };
    let p = path.join(&b'\x01');
    d.keys(&p, b"\x01").map(|k| k.split(|&c| c == b'\n').filter(|x| !x.is_empty()).map(|x| x.to_vec()).collect()).unwrap_or_default()
}
/// Parts-Json D
fn parts_json(d: &[u8]) -> B {
    let glob = |sub: &[u8], dirs: bool| -> Vec<B> {
        let base = join(d, sub);
        if dirs {
            names_in(&base, b"", Some(b"SKILL.md"))
        } else {
            names_in(&base, b".md", None)
        }
    };
    let hooks = std::fs::read_dir(bp(&join(d, b"hooks"))).is_ok_and(|r| r.flatten().any(|e| e.path().is_file() && e.file_name().as_encoded_bytes().to_ascii_lowercase().ends_with(b".json")))
        || { let pj = join(d, b".claude-plugin/plugin.json"); is_f(&pj) && json_get(&pj, b"hooks").is_some() };
    let mcp = if bp(&join(d, b".mcp.json")).exists() { json_keys(&join(d, b".mcp.json"), &[b"mcpServers"]) } else { Vec::new() };
    cat(&[b"{\"skills\": ", &jarr(&glob(b"skills", true)), b", \"commands\": ", &jarr(&glob(b"commands", false)), b", \"agents\": ", &jarr(&glob(b"agents", false)), b", \"mcp\": ", &jarr(&mcp), b", \"hooks\": ", tf(hooks), b"}"])
}
/// Item-Desc KIND F
fn item_desc(k: &[u8], f: &[u8]) -> B {
    match k {
        b"skill" | b"agent" => {
            let t = read(f);
            if trim_cr(t.split(|&c| c == b'\n').next().unwrap_or(b"")) != b"---" {
                return B::new();
            }
            let (ls, e) = yaml(f, &t, true);
            if e.is_some() {
                return B::new();
            }
            yfrom(&ls, b"description").into_iter().next().unwrap_or_default()
        }
        b"mcp" => {
            let (ls, e) = yaml(f, &read(f), false);
            if e.is_some() {
                return B::new();
            }
            yfrom(&ls, b"description").into_iter().next().unwrap_or_default()
        }
        b"plugin" => {
            // Npm-Unq, then Ctx-Unjs: \\\\ \\" \\/ undone (nothing else)
            let mut v = json_get(f, b"description").unwrap_or_default();
            while v.last() == Some(&b'\n') {
                v.pop();
            }
            let v = unq(&v);
            let r = |x: &[u8], a: &[u8], b: &[u8]| -> B {
                let mut o = B::new();
                let mut i = 0;
                while i < x.len() {
                    if x[i..].starts_with(a) {
                        o.extend_from_slice(b);
                        i += a.len();
                    } else {
                        o.push(x[i]);
                        i += 1;
                    }
                }
                o
            };
            r(&r(&r(&v, b"\\\\", b"\\"), b"\\\"", b"\""), b"\\/", b"/")
        }
        b"rule" => read(f).split(|&c| c == b'\n').find(|l| l.starts_with(b"# ")).map(|l| {
            let l = &l[1..];
            trim_cr(&l[l.iter().take_while(|&&c| c == b' ').count()..]).to_vec()
        }).unwrap_or_default(),
        _ => B::new(),
    }
}
/// Desc-Zh DIR KEY DESC
fn desc_zh(dir: &[u8], key: &[u8], desc: &[u8]) -> B {
    let f = join(dir, b"descriptions-zh.txt");
    if desc.is_empty() || !is_f(&f) {
        return B::new();
    }
    let h: B = blob(desc)[..12].to_vec();
    for l in read(&f).split(|&c| c == b'\n') {
        let c: Vec<&[u8]> = trim_cr(l).splitn(3, |&c| c == b'\t').collect();
        if c[0] == key {
            return if c.len() == 3 && c[1] == h.as_slice() { c[2].to_vec() } else { B::new() };
        }
    }
    B::new()
}

// ---------- versions (Ver-Scan, Ver-Prep, Ver-Json) ----------
const VER_DIRS: [&str; 5] = ["rules", "skills", "mcp", "agents", "plugins"];
/// Ver-Key P : (kind:name, path in its folder) of a path in a source
fn ver_key(p: &[u8]) -> Option<(B, B)> {
    let one = |pre: &[u8], suf: &[u8], k: &[u8]| -> Option<(B, B)> {
        let n = p.strip_prefix(pre)?.strip_suffix(suf)?;
        (!n.contains(&b'/')).then(|| (cat(&[k, b":", n]), B::new()))
    };
    if let Some(x) = one(b"rules/", b".md", b"rule").or_else(|| one(b"agents/", b".md", b"agent")).or_else(|| one(b"mcp/", b".yaml", b"mcp")) {
        return Some(x);
    }
    for (pre, k) in [(&b"skills/"[..], &b"skill"[..]), (b"plugins/", b"plugin")] {
        if let Some(r) = p.strip_prefix(pre) {
            let i = r.iter().position(|&c| c == b'/')?;
            let rel = &r[i + 1..];
            if rel.is_empty() || ver_skip(rel) {
                return None;
            }
            return Some((cat(&[k, b":", &r[..i]]), rel.to_vec()));
        }
    }
    None
}
fn ver_skip(rel: &[u8]) -> bool {
    rel == b".DS_Store" || rel.ends_with(b"/.DS_Store") || rel.starts_with(b"__pycache__/") || rel.windows(13).any(|w| w == b"/__pycache__/") || rel.ends_with(b".pyc") || rel.ends_with(b".pyo")
}
enum Vv {
    One(B),
    Many(Vec<(B, B)>),
}
/// Ver-Rows MAP LINES COL
fn ver_rows(map: &mut HashMap<B, Vv>, ls: &[B], col: usize) {
    for l in ls {
        let Some(t) = l.iter().position(|&c| c == b'\t') else { continue };
        if t == 0 {
            continue;
        }
        let Some((k, rel)) = ver_key(&l[t + 1..]) else { continue };
        let Some(b) = l[..t].split(|&c| c == b' ').nth(col) else { continue };
        if b.len() < 8 {
            continue;
        }
        if rel.is_empty() {
            map.insert(k, Vv::One(b[..8].to_vec()));
        } else {
            match map.entry(k).or_insert_with(|| Vv::Many(Vec::new())) {
                Vv::Many(v) => v.push((rel, b.to_vec())),
                x => *x = Vv::Many(vec![(rel, b.to_vec())]),
            }
        }
    }
}
fn ver_id(map: &HashMap<B, Vv>, k: &[u8]) -> B {
    match map.get(k) {
        None => B::new(),
        Some(Vv::One(v)) => v.clone(),
        Some(Vv::Many(v)) => {
            let mut a = v.clone();
            a.sort_by(|x, y| x.0.cmp(&y.0));
            let t: B = a.iter().flat_map(|(r, b)| cat(&[b, b" ", r, b"\n"])).collect();
            blob(&t)[..8].to_vec()
        }
    }
}
fn git_out(d: &[u8], a: &[&[u8]], input: Option<&[u8]>) -> (bool, B) {
    use std::io::Write;
    let mut c = Command::new("git");
    c.arg("-C").arg(bp(d));
    for x in a {
        c.arg(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(x) });
    }
    c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::null());
    let Ok(mut ch) = c.spawn() else { return (false, B::new()) };
    if let (Some(i), Some(mut s)) = (input, ch.stdin.take()) {
        let i = i.to_vec();
        std::thread::spawn(move || {
            let _ = s.write_all(&i);
        });
    }
    ch.wait_with_output().map_or((false, B::new()), |o| (o.status.success(), o.stdout))
}
fn git_lines(d: &[u8], a: &[&[u8]]) -> Vec<B> {
    let o = git_out(d, a, None).1;
    o.split(|&c| c == b'\n').map(|l| trim_cr(l).to_vec()).filter(|l| !l.is_empty()).collect()
}
/// Ver-Scan D : kind:name -> (id, wtid, date, n, commit, dirty, message)
fn ver_scan(d: &[u8]) -> HashMap<B, [B; 7]> {
    let (mut rmap, mut imap, mut wmap) = (HashMap::new(), HashMap::new(), HashMap::new());
    let mut dt: HashSet<B> = HashSet::new();
    let (mut lc, mut ld, mut lm, mut ln): (HashMap<B, B>, HashMap<B, B>, HashMap<B, B>, HashMap<B, u32>) = Default::default();
    let mut wt: Vec<B> = Vec::new();
    let vd: Vec<&[u8]> = VER_DIRS.iter().map(|x| x.as_bytes()).collect();
    fn with<'a>(pre: &[&'a [u8]]) -> Vec<&'a [u8]> {
        pre.iter().copied().chain(std::iter::once(&b"--"[..])).chain(VER_DIRS.iter().map(|x| x.as_bytes())).collect()
    }
    let g = !git_lines(d, &[b"rev-parse", b"-q", b"--verify", b"HEAD"]).is_empty();
    if g {
        let mut rf = git_lines(d, &[b"rev-parse", b"-q", b"--verify", b"@{upstream}"]).into_iter().next().unwrap_or_default();
        if !rf.is_empty() && !git_out(d, &[b"merge-base", b"--is-ancestor", b"HEAD", &rf], None).0 {
            rf.clear();
        }
        if rf.is_empty() {
            rf = b"HEAD".to_vec();
        }
        ver_rows(&mut rmap, &git_lines(d, &with(&[b"-c", b"core.quotePath=false", b"ls-tree", b"-r", &rf])), 2);
        ver_rows(&mut imap, &git_lines(d, &with(&[b"-c", b"core.quotePath=false", b"ls-files", b"-s"])), 1);
        let mut ch = git_lines(d, &with(&[b"-c", b"core.quotePath=false", b"diff", b"--name-only", b"--relative", b"HEAD"]));
        ch.extend(git_lines(d, &with(&[b"-c", b"core.quotePath=false", b"ls-files", b"-o", b"--exclude-standard"])));
        for l in ch {
            if let Some((k, _)) = ver_key(&l) {
                dt.insert(k);
            }
        }
        let dp: Vec<B> = dt.iter().map(|k| {
            let c = k.iter().position(|&x| x == b':').unwrap();
            let (kk, n) = (&k[..c], &k[c + 1..]);
            match kk {
                b"rule" => cat(&[b"rules/", n, b".md"]),
                b"agent" => cat(&[b"agents/", n, b".md"]),
                b"mcp" => cat(&[b"mcp/", n, b".yaml"]),
                _ => cat(&[kk, b"s/", n]),
            }
        }).collect();
        if !dp.is_empty() {
            let mut a: Vec<&[u8]> = vec![b"-c", b"core.quotePath=false", b"ls-files", b"-co", b"--exclude-standard", b"--"];
            a.extend(dp.iter().map(|x| x.as_slice()));
            wt.extend(uniq(git_lines(d, &a)));
        }
        let (mut cm, mut cd, mut ms) = (B::new(), B::new(), B::new());
        let mut seen: HashMap<B, B> = HashMap::new();
        for x in git_lines(d, &with(&[b"log", b"--format=%x01%H%x09%cd%x09%s", b"--date=short", b"--name-only", b"--relative", &rf])) {
            if let Some(r) = x.strip_prefix(b"\x01") {
                let c: Vec<&[u8]> = r.splitn(3, |&c| c == b'\t').collect();
                cm = c[0].to_vec();
                cd = c.get(1).map_or(B::new(), |x| x.to_vec());
                ms = c.get(2).map_or(B::new(), |x| x.to_vec());
                continue;
            }
            let Some((key, _)) = ver_key(&x) else { continue };
            if seen.get(&key) == Some(&cm) {
                continue;
            }
            seen.insert(key.clone(), cm.clone());
            if !lc.contains_key(&key) {
                lc.insert(key.clone(), cm.clone());
                ld.insert(key.clone(), cd.clone());
                lm.insert(key.clone(), ms.clone());
                ln.insert(key, 1);
            } else if ld.get(&key) == Some(&cd) {
                *ln.get_mut(&key).unwrap() += 1;
            }
        }
    } else {
        let mut all: Vec<B> = Vec::new();
        for v in &vd {
            let b = join(d, v);
            if is_d(&b) {
                walk(&bp(&b), v, &mut all);
            }
        }
        all.sort();
        wt.extend(all);
    }
    let wf: Vec<B> = wt.into_iter().filter(|x| is_f(&join(d, x))).collect();
    if !wf.is_empty() {
        let inp: B = wf.iter().flat_map(|x| cat(&[x, b"\n"])).collect();
        let hs: Vec<B> = git_out(d, &[b"hash-object", b"--stdin-paths"], Some(&inp)).1.split(|&c| c == b'\n').map(|l| trim_cr(l).to_vec()).filter(|l| !l.is_empty()).collect();
        if hs.len() == wf.len() {
            let ls: Vec<B> = hs.iter().zip(&wf).map(|(h, f)| cat(&[h.trim_ascii(), b"\t", f])).collect();
            ver_rows(&mut wmap, &ls, 0);
        }
    }
    let mut keys: Vec<B> = rmap.keys().chain(imap.keys()).chain(wmap.keys()).cloned().collect();
    keys = uniq(keys);
    let mut out = HashMap::new();
    for k in keys {
        let (v, w, dd) = if !g {
            let v = ver_id(&wmap, &k);
            (v.clone(), v, false)
        } else if dt.contains(&k) {
            let v = ver_id(&wmap, &k);
            (v.clone(), v, true)
        } else {
            (ver_id(&rmap, &k), ver_id(&imap, &k), false)
        };
        out.insert(k.clone(), [v, w, ld.get(&k).cloned().unwrap_or_default(), ln.get(&k).copied().unwrap_or(0).to_string().into_bytes(), if dd { B::new() } else { lc.get(&k).cloned().unwrap_or_default() }, if dd { b"true".to_vec() } else { b"false".to_vec() }, lm.get(&k).cloned().unwrap_or_default()]);
    }
    out
}
/// Walk-Tree's files (no links), relative with /
fn walk(p: &Path, rel: &[u8], out: &mut Vec<B>) {
    let Ok(r) = std::fs::read_dir(p) else { return };
    for e in r.flatten() {
        let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
        if m.file_type().is_symlink() {
            continue;
        }
        let n = cat(&[rel, b"/", e.file_name().as_encoded_bytes()]);
        if m.is_dir() {
            walk(&e.path(), &n, out);
        } else {
            out.push(n);
        }
    }
}

struct Vc {
    ver: HashMap<B, [B; 7]>,
    fit: HashSet<B>,
    inst: HashMap<B, B>,
    lk: HashMap<B, [B; 3]>,
    pid: B,
    lt: B,
    ls: B,
    held: HashSet<B>,
}

/// ISO yyyy-mm-ddTHH:MM:SS(.fff)Z: seconds since 1970
fn iso_epoch(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146097 + doe - 719468) * 86400 + hh * 3600 + mm * 60 + ss)
}

impl L {
    fn ver_prep(&mut self, here_dir: &[u8], pid: &[u8], tool: &[u8], want: &[B]) -> Vc {
        let mut ver = HashMap::new();
        let mut first: HashSet<B> = HashSet::new();
        for d in self.dirs.clone() {
            if d.is_empty() {
                continue;
            }
            for (k, v) in ver_scan(&d) {
                if first.insert(k.clone()) {
                    ver.insert(cat(&[&d, b"\t", &k]), v);
                }
            }
        }
        let _ = want;
        let mut c = Vc { ver, fit: HashSet::new(), inst: HashMap::new(), lk: HashMap::new(), pid: pid.to_vec(), lt: B::new(), ls: B::new(), held: HashSet::new() };
        for r in &self.state {
            let f: Vec<&[u8]> = r.split(|&x| x == b'\t').collect();
            if f[0].eq_ignore_ascii_case(b"held") {
                if let Some(n) = f.get(1) {
                    c.held.insert(n.to_vec());
                }
            }
        }
        let mut froot = B::new();
        if !here_dir.is_empty() && is_d(here_dir) {
            froot = self.dir_root(here_dir);
            let conf = bp(&self.conf);
            for i in crate::agents::dir_items(&mut self.ck, &conf, &froot).unwrap_or_default() {
                c.fit.insert(i);
            }
        }
        let fk = cat(&[b"dir:", &froot, b":ver"]);
        for r in &self.state {
            let f: Vec<&[u8]> = r.split(|&x| x == b'\t').collect();
            if f.len() < 2 {
                continue;
            }
            let v = f.get(2).map_or(B::new(), |x| x.to_vec());
            if f[0] == b"ver" {
                c.inst.insert(cat(&[b"A", f[1]]), v);
            } else if !froot.is_empty() && f[0] == fk.as_slice() {
                c.inst.insert(cat(&[b"F", f[1]]), v);
            }
        }
        for d in &self.dirs {
            let lf = join(d, b"third_party.lock");
            if !is_f(&lf) {
                continue;
            }
            for l in read(&lf).split(|&x| x == b'\n') {
                let l = trim_cr(l);
                if l.is_empty() || l.starts_with(b"#") {
                    continue;
                }
                let f: Vec<&[u8]> = l.split(|&x| x == b'\t').collect();
                let g = |j: usize| f.get(j).map_or(B::new(), |x| x.to_vec());
                c.lk.insert(cat(&[d, b"\t", f[0]]), [g(4), g(6), g(8)]);
            }
        }
        if !pid.is_empty() {
            let t = agent_guess(pid, tool);
            if matches!(t.as_slice(), b"claude" | b"codex" | b"omp") {
                c.lt = t;
                c.ls = std::str::from_utf8(pid).ok().and_then(|p| p.parse::<u32>().ok()).and_then(os::proc_start).and_then(|s| iso_epoch(&s)).map_or(B::new(), |e| e.to_string().into_bytes());
            }
        }
        c
    }
    fn ver_json(&self, c: &Vc, i: &[u8], k: &[u8], n: &[u8], d: &[u8]) -> B {
        let e: [B; 7] = [B::new(), B::new(), B::new(), B::new(), B::new(), b"false".to_vec(), B::new()];
        let v = c.ver.get(&cat(&[d, b"\t", i])).unwrap_or(&e);
        let mut o = cat(&[b", \"version\": {\"id\": ", &jn(&v[0]), b", \"date\": ", &jn(&v[2]), b", \"n\": ", if v[2].is_empty() { b"null" } else { &v[3] }, b", \"commit\": ", &jn(&v[4]), b", \"message\": ", &jn(&v[6]), b", \"dirty\": ", &v[5], b"}, \"upstream\": "]);
        match c.lk.get(&cat(&[d, b"\t", n])) {
            Some(x) if k == b"skill" || k == b"plugin" => o.extend_from_slice(&cat(&[b"{\"commit\": ", &jn(&x[0]), b", \"date\": ", &jn(&x[2]), b", \"collected\": ", &jn(&x[1]), b"}"])),
            _ => o.extend_from_slice(b"null"),
        }
        o.extend_from_slice(b", \"installed\": {");
        let (mut lgot, mut lat) = (false, B::new());
        for (j, t) in [&b"claude"[..], b"codex", b"omp"].into_iter().enumerate() {
            let mut s: Option<&B> = None;
            if k != b"agent" {
                if c.fit.contains(i) {
                    s = c.inst.get(&cat(&[b"F", t, b":", i]));
                }
                if s.is_none() {
                    s = c.inst.get(&cat(&[b"A", t, b":", i]));
                }
            }
            let got = s.is_some();
            let (mut id, mut at) = (B::new(), B::new());
            if let Some(s) = s {
                let r: Vec<&[u8]> = s.split(|&x| x == b' ').filter(|x| !x.is_empty()).collect();
                id = r.first().map_or(B::new(), |x| x.to_vec());
                at = r.get(1).map_or(B::new(), |x| x.to_vec());
                if s.first() == Some(&b' ') {
                    // -split ' +' keeps a leading empty field
                    id = B::new();
                    at = r.first().map_or(B::new(), |x| x.to_vec());
                }
            }
            o.extend_from_slice(&cat(&[if j > 0 { b", " } else { b"" }, b"\"", t, b"\": ", &if got { cat(&[b"{\"id\": ", &jn(&id), b", \"at\": ", if at.is_empty() { b"null" } else { &at }, b"}"]) } else { b"null".to_vec() }]));
            if got && t == c.lt.as_slice() {
                lgot = true;
                lat = at;
            }
        }
        o.extend_from_slice(&cat(&[b"}, \"held\": ", if c.held.iter().any(|h| h.eq_ignore_ascii_case(i)) { b"true" } else { b"null" }]));
        if !c.pid.is_empty() {
            let num = |x: &[u8]| std::str::from_utf8(x).ok().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
            let l: &[u8] = if c.lt.is_empty() {
                b"unknown"
            } else if !lgot {
                b""
            } else if c.ls.is_empty() || lat.is_empty() {
                b"unknown"
            } else if num(&c.ls) >= num(&lat) {
                b"new"
            } else if k != b"skill" {
                b"old"
            } else {
                b"unknown" // shortcut: Used-First (the conversation's log) not read: kit.ps1's answer when it finds no log
            };
            o.extend_from_slice(&cat(&[b", \"loaded\": ", &jn(l)]));
        }
        o
    }

    // ---------- here (--dir) ----------
    fn home_real(&self) -> B {
        if is_d(&self.home) {
            full(&self.home)
        } else {
            self.home.clone()
        }
    }
    /// Dir-Root D
    fn dir_root(&self, d: &[u8]) -> B {
        let d = full(d);
        let h = self.home_real();
        let mut a = d.clone();
        while !a.is_empty() && !is_root(&a) && a != h {
            if is_f(&join(&a, b".agentkit")) {
                return a;
            }
            a = parent(&a);
        }
        d
    }
    fn here_json(&mut self, dir: &[u8], hpid: &[u8]) -> B {
        let agent = if hpid.is_empty() { B::new() } else { self.run_agent(hpid) };
        let mut out = cat(&[b",\n  \"here\": {\"dir\": ", &json_s(dir), b", \"user\": null, \"agent\": ", &if agent.is_empty() { b"null".to_vec() } else { self.agent_json(&agent) }]);
        if !is_d(dir) {
            return cat(&[&out, b", \"error\": ", &json_s("找不到這個資料夾".as_bytes()), b", \"items\": []}"]);
        }
        let froot = self.dir_root(dir);
        let conf = bp(&self.conf);
        let items = crate::agents::dir_items(&mut self.ck, &conf, &froot).unwrap_or_default();
        let fp: Vec<B> = items.iter().filter_map(|i| i.strip_prefix(b"plugin:")).map(|pn| {
            let ts: Vec<B> = [&b"claude"[..], b"omp"].iter().filter(|t| self.state_get(&cat(&[b"dir:", &froot, b":plugin.", t]), pn).is_some()).map(|t| t.to_vec()).collect();
            cat(&[b"{\"name\": ", &json_s(pn), b", \"tools\": ", &jarr(&ts), b", \"note\": ", &json_s("Codex 只能整個帳號裝".as_bytes()), b"}"])
        }).collect();
        out.extend_from_slice(&cat(&[b", \"folder\": {\"dir\": ", &json_s(&froot), b", \"why\": ", &json_s(&self.dir_why_not(&froot)), b", \"items\": ", &jarr(&items), b", \"agent\": null, \"plugins\": [", &fp.join(&b", "[..]), b"]}"]));
        out.extend_from_slice(b", \"items\": [");
        let mut first = true;
        for r in self.here_rows(dir, &froot, &items) {
            let d = if r[1] == b"skill" || r[1] == b"rule" { item_desc(&r[1], &r[3]) } else { B::new() };
            if !first {
                out.push(b',');
            }
            first = false;
            out.extend_from_slice(&cat(&[b"\n    {\"scope\": ", &json_s(&r[0]), b", \"kind\": ", &json_s(&r[1]), b", \"name\": ", &json_s(&r[2]), b", \"path\": ", &json_s(&r[3]), b", \"tools\": ", &json_s(&r[4]), b", \"description\": ", &json_s(&d), b"}"]));
        }
        cat(&[&out, b"\n  ]}"])
    }
    fn dir_why_not(&self, d: &[u8]) -> B {
        let h = self.home_real();
        if is_root(d) || d.eq_ignore_ascii_case(&h) {
            return "這是家目錄（或根目錄）：放在這裡等於整個帳號，請用「加到整個帳號」，或換一個資料夾".as_bytes().to_vec();
        }
        let mut t = d.to_vec();
        while t.last().is_some_and(sep) {
            t.pop();
        }
        t.push(SP[0]);
        if h.len() >= t.len() && h[..t.len()].eq_ignore_ascii_case(&t) {
            return "家目錄在這個資料夾裡面：放在這裡等於整個帳號，請換一個資料夾".as_bytes().to_vec();
        }
        B::new()
    }
    fn run_agent(&self, top: &[u8]) -> B {
        let d = join(&self.conf, b"run");
        if !is_d(&d) {
            return B::new();
        }
        let tree = pid_tree(top);
        let mut found = B::new();
        for p in sorted(std::fs::read_dir(bp(&d)).map(|r| r.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| digits(n)).collect()).unwrap_or_default()) {
            if !digits(&p) {
                continue;
            }
            let f = join(&d, &p);
            if !is_f(&f) {
                continue;
            }
            let alive = std::str::from_utf8(&p).ok().and_then(|x| x.parse::<u32>().ok()).is_some_and(os::proc_alive);
            if !alive {
                let _ = std::fs::remove_file(bp(&f));
                continue;
            }
            if found.is_empty() && tree.contains(&p) {
                found = f;
            }
        }
        if found.is_empty() {
            return B::new();
        }
        trim_cr(read(&found).split(|&c| c == b'\n').next().unwrap_or(b"")).to_vec()
    }
    fn agent_json(&mut self, n: &[u8]) -> B {
        let f = self.ck.find_item(b"agent", n).ok().flatten();
        let (src, fm) = match &f {
            Some(f) => (leaf(&parent(&parent(f))), ylines(f, true)),
            None => (B::new(), Vec::new()),
        };
        cat(&[b"{\"name\": ", &json_s(n), b", \"source\": ", &json_s(&src), b", \"rules\": ", &jarr(&yfrom(&fm, b"rules")), b", \"skills\": ", &jarr(&yfrom(&fm, b"skills")), b", \"mcp\": ", &jarr(&yfrom(&fm, b"mcp")), b", \"plugins\": ", &jarr(&yfrom(&fm, b"plugins")), b"}"])
    }
    fn short(&self, dir: &[u8], f: &[u8]) -> B {
        let p = cat(&[dir, SP]);
        if let Some(r) = f.strip_prefix(&p[..]) {
            return r.to_vec();
        }
        let h = cat(&[&self.home, SP]);
        if f.starts_with(&h) {
            return cat(&[b"~", &f[self.home.len()..]]);
        }
        f.to_vec()
    }
    /// Here-Rows DIR (shortcut: no omp levels, see the top)
    fn here_rows(&self, dir: &[u8], root: &[u8], mine: &[B]) -> Vec<[B; 5]> {
        let mut rows: Vec<[B; 5]> = Vec::new();
        let r5 = |a: &[u8], b: &[u8], c: &[u8], d: &[u8], e: &[u8]| [a.to_vec(), b.to_vec(), c.to_vec(), d.to_vec(), e.to_vec()];
        let cd = join(&self.claude_dir, b"CLAUDE.md");
        let dirs_in = |d: &[u8]| -> Vec<B> { names_in(d, b"", Some(b"")) };
        let lev = self.omp_levels(dir);
        let nat = self.omp_nat(dir);
        let mut a = dir.to_vec();
        loop {
            let (om, ow): (&[u8], B) = if lev.contains(&a) { (b" omp", omp_pick(&a, dir, &nat)) } else { (b"", B::new()) };
            for f in [join(&a, b"CLAUDE.md"), join(&a, b"CLAUDE.local.md"), join(&join(&a, b".claude"), b"CLAUDE.md")] {
                if is_f(&f) && !f.eq_ignore_ascii_case(&cd) && !kit_only(&f) {
                    rows.push(r5(b"dir", b"rule", &self.short(dir, &f), &f, if f == ow { b"claude omp" } else { b"claude" }));
                }
            }
            let dc = join(&a, b".claude");
            if !dc.eq_ignore_ascii_case(&self.claude_dir) {
                let rd = join(&dc, b"rules");
                if is_d(&rd) {
                    for n in std::fs::read_dir(bp(&rd)).map(|r| sorted(r.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.to_ascii_lowercase().ends_with(b".md")).collect())).unwrap_or_default() {
                        let f = join(&rd, &n);
                        rows.push(r5(b"dir", b"rule", &self.short(dir, &f), &f, b"claude"));
                    }
                }
                let sd = join(&dc, b"skills");
                for n in dirs_in(&sd) {
                    if a.eq_ignore_ascii_case(root) && mine.contains(&cat(&[b"skill:", &n])) {
                        continue;
                    }
                    let f = join(&join(&sd, &n), b"SKILL.md");
                    if is_f(&f) {
                        rows.push(r5(b"dir", b"skill", &n, &f, &cat(&[b"claude", om])));
                    }
                }
            }
            let f = join(&a, b"AGENTS.md");
            if is_f(&f) && !kit_only(&f) {
                rows.push(r5(b"dir", b"rule", &self.short(dir, &f), &f, if f == ow { b"codex omp" } else { b"codex" }));
            }
            let sd = join(&join(&a, b".agents"), b"skills");
            if !sd.eq_ignore_ascii_case(&self.agents_skills) {
                let f = join(&join(&a, b".agents"), b"AGENTS.md");
                if f == ow {
                    rows.push(r5(b"dir", b"rule", &self.short(dir, &f), &f, b"omp"));
                }
                for n in dirs_in(&sd) {
                    if a.eq_ignore_ascii_case(root) && mine.contains(&cat(&[b"skill:", &n])) {
                        continue;
                    }
                    let f = join(&join(&sd, &n), b"SKILL.md");
                    if is_f(&f) {
                        rows.push(r5(b"dir", b"skill", &n, &f, &cat(&[b"codex", om])));
                    }
                }
            }
            if !nat.is_empty() && a == nat {
                let od = join(&a, b".omp");
                let f = join(&od, b"AGENTS.md");
                if f == ow {
                    rows.push(r5(b"dir", b"rule", &self.short(dir, &f), &f, b"omp"));
                }
                let f = join(&od, b"RULES.md");
                if size(&f) > 0 {
                    rows.push(r5(b"dir", b"rule", &self.short(dir, &f), &f, b"omp"));
                }
                let sd = join(&od, b"skills");
                for n in dirs_in(&sd) {
                    let f = join(&join(&sd, &n), b"SKILL.md");
                    if is_f(&f) {
                        rows.push(r5(b"dir", b"skill", &n, &f, b"omp"));
                    }
                }
            }
            let up = parent(&a);
            if up.is_empty() || up == a {
                break;
            }
            a = up;
        }
        let mj = join(dir, b".mcp.json");
        for f in [mj.clone(), join(dir, b"mcp.json"), join(&join(dir, b".omp"), b"mcp.json"), join(&join(dir, b".claude"), b"mcp.json"), join(&join(dir, b".claude"), b".mcp.json")] {
            if !is_f(&f) || f.eq_ignore_ascii_case(&join(&self.omp_dir, b"mcp.json")) {
                continue;
            }
            for n in json_keys(&f, &[b"mcpServers"]) {
                if f == mj && dir.eq_ignore_ascii_case(root) && mine.contains(&cat(&[b"mcp:", &n])) {
                    continue;
                }
                rows.push(r5(b"dir", b"mcp", &n, &f, if f == mj { b"claude omp" } else { b"omp" }));
            }
        }
        let f = join(&join(dir, b".codex"), b"config.toml");
        if is_f(&f) && !join(dir, b".codex").eq_ignore_ascii_case(&self.codex_dir) {
            for n in toml_mcp_names(&f) {
                rows.push(r5(b"dir", b"mcp", &n, &f, b"codex omp"));
            }
        }
        if is_f(&self.claude_json) {
            let mut pks = vec![dir.to_vec()];
            if dir.contains(&b'\\') {
                pks.push(dir.iter().map(|&c| if c == b'\\' { b'/' } else { c }).collect());
            }
            let mut seen = HashSet::new();
            for pk in pks {
                for n in json_keys(&self.claude_json, &[b"projects", &pk, b"mcpServers"]) {
                    if seen.insert(n.clone()) {
                        rows.push(r5(b"dir", b"mcp", &n, &self.claude_json, b"claude"));
                    }
                }
            }
        }
        let sd = join(&self.claude_dir, b"skills");
        for n in dirs_in(&sd) {
            let f = join(&join(&sd, &n), b"SKILL.md");
            if is_f(&f) && self.state_get(b"skill", &n).is_none() {
                rows.push(r5(b"user", b"skill", &n, &f, b"claude"));
            }
        }
        if is_f(&self.claude_json) {
            for n in json_keys(&self.claude_json, &[b"mcpServers"]) {
                if self.state_get(b"mcp", &n).is_none() {
                    rows.push(r5(b"user", b"mcp", &n, &self.claude_json, b"claude"));
                }
            }
        }
        for n in dirs_in(&self.agents_skills) {
            let f = join(&join(&self.agents_skills, &n), b"SKILL.md");
            if is_f(&f) && self.state_get(b"skill", &n).is_none() {
                rows.push(r5(b"user", b"skill", &n, &f, b"codex omp"));
            }
        }
        let sd = join(&self.omp_dir, b"skills");
        for n in dirs_in(&sd) {
            let f = join(&join(&sd, &n), b"SKILL.md");
            if is_f(&f) {
                rows.push(r5(b"user", b"skill", &n, &f, b"omp"));
            }
        }
        let f = join(&self.omp_dir, b"RULES.md");
        if std::fs::metadata(bp(&f)).is_ok_and(|m| m.is_file() && m.len() > 0) {
            rows.push(r5(b"user", b"rule", &self.short(dir, &f), &f, b"omp"));
        }
        let f = join(&self.omp_dir, b"mcp.json");
        if is_f(&f) {
            for n in json_keys(&f, &[b"mcpServers"]) {
                if self.state_get(b"mcp.omp", &n).is_none() {
                    rows.push(r5(b"user", b"mcp", &n, &f, b"omp"));
                }
            }
        }
        rows
    }
}
impl L {
    /// Omp-Levels D
    fn omp_levels(&self, d: &[u8]) -> Vec<B> {
        let mut list = Vec::new();
        let mut a = d.to_vec();
        let mut git = false;
        let under = same_path(d, &self.home) || ctx_under(d, &self.home);
        while !a.is_empty() {
            if under && same_path(&a, &self.home) {
                if !git {
                    list.push(a.clone());
                }
                break;
            }
            list.push(a.clone());
            if bp(&join(&a, b".git")).exists() {
                git = true;
                if !under {
                    break;
                }
            }
            let up = parent(&a);
            if up.is_empty() || up == a {
                break;
            }
            a = up;
        }
        list
    }
    /// Omp-Nat D
    fn omp_nat(&self, d: &[u8]) -> B {
        for x in self.omp_levels(d) {
            let o = join(&x, b".omp");
            if same_path(&o, &join(&self.home, b".omp")) || !is_d(&o) {
                continue;
            }
            if std::fs::read_dir(bp(&o)).is_ok_and(|mut r| r.next().is_some()) {
                return x;
            }
        }
        B::new()
    }
}
/// Omp-Pick A D NAT
fn omp_pick(a: &[u8], d: &[u8], nat: &[u8]) -> B {
    let mut c: Vec<B> = Vec::new();
    if !nat.is_empty() && same_path(a, nat) {
        c.push(join(&join(a, b".omp"), b"AGENTS.md"));
    }
    if same_path(a, d) {
        c.push(join(&join(a, b".claude"), b"CLAUDE.md"));
    }
    c.extend([join(&join(a, b".agents"), b"AGENTS.md"), join(a, b"AGENTS.md"), join(a, b"CLAUDE.md")]);
    c.into_iter().find(|f| size(f) > 0).unwrap_or_default()
}
/// Ctx-Size F: -1 when not a file that can be read
fn size(f: &[u8]) -> i64 {
    std::fs::File::open(bp(f)).and_then(|h| h.metadata()).map_or(-1, |m| if m.is_file() { m.len() as i64 } else { -1 })
}
fn norm_w(p: &[u8]) -> B {
    let mut v: B = p.iter().map(|&c| if c == b'/' { b'\\' } else { c }).collect();
    while v.last() == Some(&b'\\') {
        v.pop();
    }
    v
}
/// Ctx-SamePath
fn same_path(a: &[u8], b: &[u8]) -> bool {
    if cfg!(windows) {
        norm_w(a).eq_ignore_ascii_case(&norm_w(b))
    } else {
        a == b
    }
}
/// Ctx-Under P DIR
fn ctx_under(p: &[u8], dir: &[u8]) -> bool {
    if p.is_empty() {
        return false;
    }
    if cfg!(windows) {
        let (p, d) = (p.iter().map(|&c| if c == b'/' { b'\\' } else { c }).collect::<B>(), cat(&[&norm_w(dir), b"\\"]));
        p.len() >= d.len() && p[..d.len()].eq_ignore_ascii_case(&d)
    } else {
        p.starts_with(&cat(&[dir, b"/"]))
    }
}
/// [IO.Path]::GetFullPath, \ for /, no \ at the end
fn full(d: &[u8]) -> B {
    let p = std::path::absolute(bp(d)).map(|p| pb(&p)).unwrap_or_else(|_| d.to_vec());
    let mut p: B = p.into_iter().map(|c| if c == b'/' { SP[0] } else { c }).collect();
    while p.len() > 1 && p.last() == Some(&SP[0]) {
        p.pop();
    }
    p
}
fn is_root(d: &[u8]) -> bool {
    let p = parent(d);
    p.is_empty() || p == d
}
fn kit_only(f: &[u8]) -> bool {
    let (b, e) = (&b"<!-- agentkit:begin (managed by kit, do not edit) -->"[..], &b"<!-- agentkit:end -->"[..]);
    let mut inb = false;
    for l in read(f).split(|&c| c == b'\n') {
        let l = trim_cr(l);
        if l == b {
            inb = true;
        }
        if !inb && !l.trim_ascii().is_empty() {
            return false;
        }
        if l == e {
            inb = false;
        }
    }
    true
}
fn toml_mcp_names(f: &[u8]) -> Vec<B> {
    let mut inb = false;
    let mut v = Vec::new();
    for l in read(f).split(|&c| c == b'\n') {
        let l = trim_cr(l);
        if l == b"# agentkit:begin (managed by kit, do not edit)" {
            inb = true;
            continue;
        }
        if l == b"# agentkit:end" {
            inb = false;
            continue;
        }
        if inb {
            continue;
        }
        let t = &l[l.iter().take_while(|c| **c == b' ' || **c == b'\t').count()..];
        let t = &t[..t.iter().rposition(|c| *c != b' ' && *c != b'\t').map_or(0, |i| i + 1)];
        if let Some(r) = t.strip_prefix(b"[mcp_servers.").and_then(|r| r.strip_suffix(b"]")) {
            if !r.contains(&b']') && !r.contains(&b'.') {
                v.push(r.iter().copied().filter(|c| *c != b'"').collect());
            }
        }
    }
    v
}
fn pid_tree(top: &[u8]) -> Vec<B> {
    let ps = os::procs();
    let up: HashMap<u32, u32> = ps.iter().map(|x| (x.0, x.1)).collect();
    let t: u32 = std::str::from_utf8(top).ok().and_then(|x| x.parse().ok()).unwrap_or(u32::MAX);
    let mut out = vec![top.to_vec()];
    for &x in up.keys() {
        let (mut y, mut i) = (x, 0);
        while i < 64 && y != t {
            match up.get(&y) {
                Some(&p) => y = p,
                None => break,
            }
            i += 1;
        }
        if y == t && x != t {
            out.push(x.to_string().into_bytes());
        }
    }
    out
}
/// Agent-Guess PID TOOL: the tool (its command line's first two words)
fn agent_guess(pid: &[u8], tool: &[u8]) -> B {
    let mut t = tool.to_vec();
    if t.is_empty() {
        if let Some(pa) = std::str::from_utf8(pid).ok().and_then(|p| p.parse::<u32>().ok()).and_then(os::cmdline) {
            let w: Vec<&str> = pa.split_whitespace().collect();
            if !w.is_empty() {
                let s2 = format!("{}:{}", w[0], w.get(1).unwrap_or(&"")).to_ascii_lowercase();
                let b = w[0].trim_matches('"').rsplit(['/', '\\']).next().unwrap_or("").to_ascii_lowercase();
                let after = |k: &str| s2.split_once(':').is_some_and(|(_, r)| r.contains(k));
                t = if b.starts_with("claude") || after("claude") {
                    b"claude".to_vec()
                } else if b.starts_with("codex") || after("codex") {
                    b"codex".to_vec()
                } else if b.starts_with("omp") || after("omp") {
                    b"omp".to_vec()
                } else {
                    B::new()
                };
            }
        }
    }
    match t.as_slice() {
        b"claude-code" => b"claude".to_vec(),
        b"pi" => b"omp".to_vec(),
        _ => t,
    }
}

/// Cmd-ListJson
fn list_json(hd: &[u8], hp: &[u8], ht: &[u8]) -> B {
    let mut l = L::new();
    let want = l.wanted();
    let req = l.kit_items(b"required");
    let vc = l.ver_prep(hd, hp, ht, &want);
    let mut sb = cat(&[b"{\n  \"kit\": ", &json_s(&crate::items::kit_version(&None)), b",\n  \"sources\": ["]);
    let mut first = true;
    let mut chg: HashMap<B, Vec<B>> = HashMap::new();
    let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64 * 1000;
    let unsent = join(&l.conf, b"unsent.tsv");
    let un_old: Vec<B> = if bp(&unsent).exists() { read(&unsent).split(|&c| c == b'\n').filter(|x| !x.is_empty()).map(|x| x.to_vec()).collect() } else { Vec::new() };
    let mut un_new: Vec<B> = Vec::new();
    for (s, d) in l.srcs.clone().iter().zip(l.dirs.clone()) {
        if s.is_empty() {
            continue;
        }
        if !first {
            sb.push(b',');
        }
        first = false;
        let sf = crate::push::send_files(&d);
        chg.insert(d.clone(), sf.clone());
        let n = src_name(s).to_vec();
        let mut since = b"null".to_vec();
        if !sf.is_empty() {
            let row = un_old.iter().find(|r| r.starts_with(&cat(&[&n, b"\t"]))).cloned().unwrap_or_else(|| cat(&[&n, b"\t", now_ms.to_string().as_bytes(), b"\t0"]));
            since = row.split(|&c| c == b'\t').nth(1).unwrap_or(b"").to_vec();
            un_new.push(row);
        }
        let pm = yget(&join(&d, b"kit.yaml"), b"push").into_iter().next().filter(|x| !x.is_empty()).unwrap_or_else(|| b"pr".to_vec());
        sb.extend_from_slice(&cat(&[b"\n    {\"name\": ", &json_s(&n), b", \"source\": ", &json_s(&crate::status::url_safe(s)), b", \"dir\": ", &json_s(&d), b", \"push\": ", &json_s(&pm), b", \"changed\": ", &jarr(&sf), b", \"dirty_since\": ", &since, b"}"]));
    }
    unsent_step(&l.conf, now_ms, &un_old, &un_new);
    let mut tools = b"\"claude\"".to_vec();
    if bp(&l.codex_dir).exists() || has_cmd(b"codex") {
        tools.extend_from_slice(b", \"codex\"");
    }
    if bp(&l.omp_dir).exists() || bp(&join(&l.home, b".omp")).exists() || has_cmd(b"omp") {
        tools.extend_from_slice(b", \"omp\"");
    }
    sb.extend_from_slice(&cat(&[b"\n  ],\n  \"tools\": [", &tools, b"],\n  \"claude_mcp\": \"config\",\n  \"items\": ["]));
    first = true;
    for i in l.available() {
        let c = i.iter().position(|&x| x == b':').unwrap_or(0);
        let (k, n) = (i[..c].to_vec(), i[c + 1..].to_vec());
        let mut found = None;
        for d in l.dirs.clone() {
            if let Some(q) = L::item_path(&d, &k, &n) {
                if is_f(&q) {
                    found = Some((q, d));
                    break;
                }
            }
        }
        let Some((p, dir)) = found else { continue };
        let mut status: &[u8] = b"unused";
        if want.contains(&i) {
            status = b"used";
        }
        if req.contains(&i) {
            status = b"required";
        }
        if k == b"agent" {
            status = b"agent";
        }
        let new: &[u8] = if l.state_get(b"seen", &i).is_none() { b"true" } else { b"false" };
        let sf = chg.get(&dir).cloned().unwrap_or_default();
        let changed = match k.as_slice() {
            b"skill" => sf.iter().any(|f| f.starts_with(&cat(&[b"skills/", &n, b"/"]))),
            b"plugin" => sf.iter().any(|f| f.starts_with(&cat(&[b"plugins/", &n, b"/"]))),
            b"rule" => sf.contains(&cat(&[b"rules/", &n, b".md"])),
            b"mcp" => sf.contains(&cat(&[b"mcp/", &n, b".yaml"])),
            _ => sf.contains(&cat(&[b"agents/", &n, b".md"])),
        };
        let desc = item_desc(&k, &p);
        let zh = desc_zh(&dir, &i, &desc);
        let zj = if zh.is_empty() { B::new() } else { cat(&[b", \"description_zh\": ", &json_s(&zh)]) };
        if !first {
            sb.push(b',');
        }
        first = false;
        let nj = match k.as_slice() {
            b"skill" => {
                let pd = parent(&p);
                cat(&[b", \"needs\": ", &l.needs_json(&pd, &dir), &l.packages_json(&pd, &n)])
            }
            b"plugin" => {
                let pd = parent(&parent(&p));
                cat(&[b", \"needs\": ", &l.needs_json(&pd, &dir), b", \"parts\": ", &parts_json(&pd)])
            }
            b"mcp" => l.mcp_json(&p, &n),
            _ => B::new(),
        };
        sb.extend_from_slice(&cat(&[b"\n    {\"kind\": ", &json_s(&k), b", \"name\": ", &json_s(&n), b", \"status\": ", &json_s(status), b", \"new\": ", new, b", \"changed\": ", tf(changed), b", \"source\": ", &json_s(&leaf(&dir)), b", \"description\": ", &json_s(&desc), &zj, b", \"path\": ", &json_s(&p), &nj, &l.ver_json(&vc, &i, &k, &n, &dir), b"}"]));
    }
    sb.extend_from_slice(b"\n  ],\n  \"blocked\": [");
    first = true;
    for r in read(&join(&l.conf, b"blocked.tsv")).split(|&c| c == b'\n').map(trim_cr).filter(|x| !x.is_empty()) {
        let f: Vec<&[u8]> = r.split(|&c| c == b'\t').collect();
        if f.len() < 6 {
            continue;
        }
        let still = f[5].is_empty() || is_d(f[5]) || (is_f(f[5]) && read(f[5]).windows(f[2].len().max(1)).any(|w| w == f[2]));
        if !still {
            continue;
        }
        if !first {
            sb.push(b',');
        }
        first = false;
        let dj = if f[4] != b"-" { cat(&[b", \"dir\": ", &json_s(f[4])]) } else { B::new() };
        sb.extend_from_slice(&cat(&[b"\n    {\"kind\": ", &json_s(f[1]), b", \"name\": ", &json_s(f[2]), b", \"tool\": ", &json_s(f[0]), b", \"path\": ", &json_s(f[5]), b", \"scope\": ", if f[3] == b"folder" { b"\"folder\"" } else { b"\"account\"" }, &dj, b"}"]));
    }
    let wv = l.ck.wanted_version(&crate::items::kit_version(&None)).unwrap_or_default();
    sb.extend_from_slice(&cat(&[b"\n  ],\n  \"kit_version_wanted\": ", &json_s(&wv)]));
    sb.extend_from_slice(&l.sign_json());
    if !hd.is_empty() {
        let h = l.here_json(hd, hp);
        sb.extend_from_slice(&h);
    }
    sb.extend_from_slice(b"\n}");
    sb
}
impl L {
    fn sign_json(&self) -> B {
        let Some(d) = self.state_get(b"sign", b"approvals").filter(|d| !d.is_empty()) else { return B::new() };
        let f = join(&d, b"approved.txt");
        if !is_f(&f) {
            return B::new();
        }
        let mut serial: Option<B> = None;
        let mut ap: Vec<B> = Vec::new();
        for l in read(&f).split(|&c| c == b'\n') {
            let w: Vec<&[u8]> = l.split(|c| c.is_ascii_whitespace()).filter(|x| !x.is_empty()).collect();
            if w.len() >= 2 && w[0] == b"serial:" && serial.is_none() {
                serial = Some(w[1].to_vec());
                continue;
            }
            if w.len() == 2 && !w[0].starts_with(b"#") && w[0] != b"serial:" {
                ap.push(cat(&[b"{\"name\": ", &json_s(w[0]), b", \"commit\": ", &json_s(w[1]), b"}"]));
            }
        }
        let sj = match serial {
            Some(s) if digits(&s) => s.iter().skip_while(|c| **c == b'0').copied().collect::<B>().into_iter().chain(std::iter::empty()).collect::<B>(),
            _ => b"null".to_vec(),
        };
        let sj = if sj.is_empty() { b"0".to_vec() } else { sj };
        cat(&[b",\n  \"sign\": {\"approvals\": ", &json_s(&d), b", \"serial\": ", &sj, b", \"approved\": [", &ap.join(&b", "[..]), b"]}"])
    }
}
/// Unsent-Step NOW OLD NEW
fn unsent_step(conf: &[u8], now: i64, old: &[B], new: &[B]) {
    let f = join(conf, b"unsent.tsv");
    let hc = crate::sh::in_path("hc");
    let mut out: Vec<B> = Vec::new();
    for r in new {
        let x: Vec<&[u8]> = r.split(|&c| c == b'\t').collect();
        let num = |i: usize| x.get(i).and_then(|v| std::str::from_utf8(v).ok()).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0);
        let (n, since, mut until) = (x[0], num(1), num(2));
        if now - since >= 1_800_000 && now >= until {
            if let Some(hc) = &hc {
                let m = (now - since) / 60000;
                let j = cat(&[b"{\"id\":", &json_s(&cat(&[n, format!(":{since}").as_bytes()])), "{\"title\":\"Kit 來源還沒送出\",\"body\":".replace("{\"title\"", ",\"title\"").as_bytes(), &json_s(&cat(&[n, format!(" 有改動 {m} 分鐘還沒送出：其他機器拿不到（kit push --to ").as_bytes(), n, "）".as_bytes()])), b"}"]);
                let ok = Command::new(hc).args(["doc", "set", "notice.kit-unsent", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok_and(|mut c| {
                    use std::io::Write;
                    if let Some(mut i) = c.stdin.take() {
                        let _ = i.write_all(&cat(&[&j, b"\r\n"]));
                    }
                    c.wait().is_ok_and(|s| s.success())
                });
                if ok {
                    until = now + 7_200_000;
                }
            }
        }
        out.push(cat(&[n, format!("\t{since}\t{until}").as_bytes()]));
    }
    if out.join(&b'\n') == old.join(&b'\n') {
        return;
    }
    if out.is_empty() {
        let _ = std::fs::remove_file(bp(&f));
        return;
    }
    let _ = std::fs::create_dir_all(bp(conf));
    let t = cat(&[&f, format!(".kit.{}", std::process::id()).as_bytes()]);
    if std::fs::write(bp(&t), cat(&[&out.join(&b'\n'), b"\n"])).is_ok() {
        let _ = std::fs::rename(bp(&t), bp(&f));
    }
}

/// List-Newer AT W: one of them newer than AT
fn list_newer(at: std::time::SystemTime, w: &[B]) -> bool {
    let mut st: Vec<PathBuf> = Vec::new();
    for x in w {
        if x.len() < 3 {
            continue;
        }
        let p = bp(&x[2..]);
        let Ok(m) = std::fs::metadata(&p) else { continue };
        if m.modified().is_ok_and(|t| t > at) {
            return true;
        }
        if x[0] == b'r' && m.is_dir() {
            st.push(p);
        }
    }
    while let Some(d) = st.pop() {
        let Ok(r) = std::fs::read_dir(&d) else { continue };
        for e in r.flatten() {
            let n = e.file_name();
            if n == ".git" || n == "node_modules" {
                continue;
            }
            let Ok(m) = e.metadata() else { continue };
            if m.modified().is_ok_and(|t| t > at) {
                return true;
            }
            if m.is_dir() {
                st.push(e.path());
            }
        }
    }
    false
}
/// List-Cached HD HP HT
fn list_cached(hd: &[u8], hp: &[u8], ht: &[u8], locked: bool) -> B {
    let l = L::new();
    let cd = join(&l.conf, b"cache");
    let mut kenv: Vec<B> = std::env::vars_os().filter_map(|(k, v)| {
        let k = k.into_encoded_bytes();
        ((k.starts_with(b"AGENTKIT_") || k.starts_with(b"KIT_")) && k != b"KIT_RS_PID").then(|| cat(&[&k, b"=", v.as_encoded_bytes()]))
    }).collect();
    kenv.sort();
    let key = hex(&sha1(&cat(&[hd, b"|", hp, b"|", ht, b"|", &env("PATH"), b"|", &l.home, b"|", &env("CLAUDE_CONFIG_DIR"), b"\n", &kenv.join(&b'\n')])));
    let f = join(&cd, &cat(&[b"list-rs-", &key[..12], b".json"]));
    let watched = || -> B {
        let mut b = B::new();
        for x in [b"state.tsv".as_slice(), b"machine.yaml", b"blocked.tsv", b"unsent.tsv"] {
            b.extend(std::fs::read(bp(&join(&l.conf, x))).unwrap_or_default());
        }
        hex(&sha1(&b))
    };
    let fw = cat(&[&f, b".watch"]);
    let h = watched();
    if is_f(&f) && is_f(&fw) {
        let at = std::fs::metadata(bp(&f)).and_then(|m| m.modified()).ok();
        let w: Vec<B> = read(&fw).split(|&c| c == b'\n').map(|x| trim_cr(x).to_vec()).filter(|x| !x.is_empty()).collect();
        if let Some(at) = at {
            let fresh = at.elapsed().map_or(true, |e| e.as_secs() < 3600);
            if w.first() == Some(&h) && fresh && !list_newer(at, &w[1..]) {
                let unsent = join(&l.conf, b"unsent.tsv");
                let u: Vec<B> = if bp(&unsent).exists() { read(&unsent).split(|&c| c == b'\n').filter(|x| !x.is_empty()).map(|x| x.to_vec()).collect() } else { Vec::new() };
                if !u.is_empty() {
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64 * 1000;
                    unsent_step(&l.conf, now, &u, &u);
                }
                let mut j = read(&f);
                while j.last() == Some(&b'\n') {
                    j.pop();
                }
                return j;
            }
        }
    }
    if !locked {
        let _ = std::fs::create_dir_all(bp(&cd));
        let lk = cat(&[&f, b".lock"]);
        let mut n = 0;
        loop {
            if std::fs::create_dir(bp(&lk)).is_ok() {
                break;
            }
            if !bp(&lk).exists() {
                return list_cached(hd, hp, ht, true); // (no lock made and none there: the cache folder cannot be written, a sandbox: worked out, not waited 300 s for)
            }
            let op = std::fs::read(bp(&join(&lk, b"pid"))).map(|x| x.trim_ascii().to_vec()).unwrap_or_default();
            let gone = digits(&op) && !std::str::from_utf8(&op).ok().and_then(|x| x.parse::<u32>().ok()).is_some_and(os::proc_alive);
            if n >= 300 || gone {
                let _ = std::fs::remove_dir_all(bp(&lk));
                continue;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
            n += 1;
        }
        let _ = std::fs::write(bp(&join(&lk, b"pid")), std::process::id().to_string());
        if n > 0 {
            let _ = std::fs::remove_dir_all(bp(&lk));
        }
        let j = list_cached(hd, hp, ht, true);
        if n == 0 {
            let _ = std::fs::remove_dir_all(bp(&lk));
        }
        return j;
    }
    let t0 = std::time::SystemTime::now();
    let j = list_json(hd, hp, ht);
    let h = watched();
    let _ = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(bp(&cd))?;
        let me = std::env::var_os("KIT_RS_PS1").filter(|v| !v.is_empty()).map(|v| v.into_encoded_bytes()).or_else(|| std::env::current_exe().ok().map(|p| pb(&p))).unwrap_or_default();
        let mut w: Vec<B> = vec![h.clone(), cat(&[b"r ", &me]), cat(&[b"r ", &join(&l.claude_dir, b"skills")]), cat(&[b"r ", &l.agents_skills])];
        for x in &l.dirs {
            w.push(cat(&[b"r ", x]));
            for y in [&b"HEAD"[..], b"refs", b"packed-refs"] {
                w.push(cat(&[b"r ", &join(&join(x, b".git"), y)]));
            }
        }
        for x in [join(&l.home, b".npmrc"), join(&l.conf, b"deps"), join(&l.conf, b"plugins"), join(&l.conf, b"tools")] {
            w.push(cat(&[b"r ", &x]));
        }
        let mut seen = HashSet::new();
        for x in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
            let x = pb(&x);
            if !x.is_empty() && seen.insert(x.clone()) {
                w.push(cat(&[b"0 ", &x]));
            }
        }
        if !hd.is_empty() {
            let mut a = hd.to_vec();
            while !a.is_empty() {
                let h1 = a == l.home;
                if !h1 {
                    w.push(cat(&[b"0 ", &a]));
                    w.push(cat(&[b"0 ", &join(&a, b".claude")]));
                }
                for x in [&b"CLAUDE.md"[..], b"CLAUDE.local.md", b"AGENTS.md", b".agentkit", b".mcp.json", b"mcp.json", b".claude/CLAUDE.md", b".claude/mcp.json", b".claude/.mcp.json", b".claude/rules", b".agents/skills", b".agents/AGENTS.md", b".omp", b".codex/config.toml"] {
                    if h1 && [&b".claude"[..], b".agents", b".omp", b".codex"].iter().any(|p| x.starts_with(p)) {
                        continue;
                    }
                    w.push(cat(&[b"r ", &join(&a, x)]));
                }
                if !h1 {
                    w.push(cat(&[b"r ", &join(&a, b".claude/skills")]));
                }
                let p = parent(&a);
                if p.is_empty() || p == a {
                    break;
                }
                a = p;
            }
        }
        let tmp = cat(&[&f, format!(".{}", std::process::id()).as_bytes()]);
        std::fs::write(bp(&tmp), cat(&[&j, b"\n"]))?;
        if let Ok(fh) = std::fs::File::options().write(true).open(bp(&tmp)) {
            let _ = fh.set_modified(t0);
        }
        std::fs::write(bp(&fw), cat(&[&w.join(&b'\n'), b"\n"]))?;
        if std::fs::rename(bp(&tmp), bp(&f)).is_err() {
            let _ = std::fs::remove_file(bp(&tmp));
        }
        Ok(())
    })();
    j
}

/// List-Fields J FL
fn list_fields(j: &[u8], fl: &[u8]) -> B {
    let mut w: HashSet<B> = HashSet::new();
    let mut ifs: HashSet<B> = HashSet::new();
    for x in fl.split(|&c| c == b',').filter(|x| !x.is_empty()) {
        if let Some(r) = x.strip_prefix(b"items.") {
            ifs.insert(r.to_vec());
            w.insert(b"items".to_vec());
        } else {
            w.insert(x.to_vec());
        }
    }
    let (mut bk, mut bt): (Vec<B>, Vec<B>) = (Vec::new(), Vec::new());
    let mut u: HashMap<B, u32> = HashMap::new();
    let mut nn: HashMap<B, u32> = HashMap::new();
    let (mut hu, mut ha) = (b"null".to_vec(), b"null".to_vec());
    for l in j.split(|&c| c == b'\n') {
        let mut line = trim_cr(l).to_vec();
        if let Some(r) = line.strip_prefix(b"  \"") {
            let k = r.iter().take_while(|c| c.is_ascii_lowercase() || **c == b'_').count();
            if k > 0 && r[k..].starts_with(b"\": ") {
                bk.push(r[..k].to_vec());
                bt.push(B::new());
            }
        }
        if line == b"{" || line == b"}" || bk.is_empty() {
            continue;
        }
        let cur = bk.last().unwrap().clone();
        if cur == b"items" && line.starts_with(b"    {") {
            let cm = line.ends_with(b",");
            if cm {
                line.pop();
            }
            if w.contains(&b"summary"[..]) {
                if let Some(kd) = find_str(&line, b"\"kind\": \"") {
                    if find_str(&line, b"\"status\": \"").is_some_and(|s| s == b"used" || s == b"required") {
                        *u.entry(kd.clone()).or_insert(0) += 1;
                    }
                    if line.windows(11).any(|x| x == b"\"new\": true") {
                        *nn.entry(kd).or_insert(0) += 1;
                    }
                }
            }
            if !ifs.is_empty() {
                let s: B = line.iter().skip_while(|&&c| c == b' ').copied().collect();
                let mut o: Vec<B> = Vec::new();
                let (mut d, mut q, mut st) = (0i32, false, 1usize);
                let mut i = 1;
                while i < s.len() {
                    let c = s[i];
                    if q {
                        if c == b'\\' {
                            i += 1;
                        } else if c == b'"' {
                            q = false;
                        }
                        i += 1;
                        continue;
                    }
                    if c == b'"' {
                        q = true;
                        i += 1;
                        continue;
                    }
                    if c == b'{' || c == b'[' {
                        d += 1;
                    } else if c == b'}' || c == b']' {
                        d -= 1;
                    }
                    if (c == b',' && d == 0) || i == s.len() - 1 {
                        let x: B = s[st..i].iter().skip_while(|&&c| c == b' ').copied().collect();
                        if let Some(p) = x.windows(3).position(|w| w == b"\": ") {
                            if p > 0 && ifs.contains(&x[1..p]) {
                                o.push(x.clone());
                            }
                        }
                        st = i + 1;
                    }
                    i += 1;
                }
                line = cat(&[b"    {", &o.join(&b", "[..]), b"}"]);
            }
            if cm {
                line.push(b',');
            }
        }
        if cur == b"here" && line.starts_with(b"  \"here\": ") {
            if let Some(i) = line.windows(8).position(|x| x == b"\"user\": ") {
                let r = &line[i + 8..];
                if r.starts_with(b"null") {
                    hu = b"null".to_vec();
                } else if r.first() == Some(&b'"') {
                    if let Some(e) = r[1..].iter().position(|&c| c == b'"') {
                        hu = r[..e + 2].to_vec();
                    }
                }
            }
            if let Some(i) = line.windows(9).position(|x| x == b"\"agent\": ") {
                let r = &line[i + 9..];
                ha = b"null".to_vec();
                if let Some(r) = r.strip_prefix(b"{\"name\": \"") {
                    if let Some(e) = r.iter().position(|&c| c == b'"') {
                        ha = cat(&[b"\"", &r[..e], b"\""]);
                    }
                }
            }
        }
        let t = bt.last_mut().unwrap();
        *t = if t.is_empty() { line } else { cat(&[t, b"\n", &line]) };
    }
    let mut sb = b"{".to_vec();
    let mut x = 0;
    for (i, k) in bk.iter().enumerate() {
        if !w.contains(k) && k != b"kit" {
            continue;
        }
        let mut tx = bt[i].clone();
        if tx.ends_with(b",") {
            tx.pop();
        }
        sb.extend_from_slice(if x > 0 { b",\n" } else { b"\n" });
        x += 1;
        sb.extend_from_slice(&tx);
        if k == b"kit" && w.contains(&b"summary"[..]) {
            let g = |m: &HashMap<B, u32>, k: &[u8]| m.get(k).copied().unwrap_or(0);
            sb.extend_from_slice(format!(",\n  \"summary\": {{\"user\": {}, \"agent\": {}, \"used\": {{\"rule\": {}, \"skill\": {}, \"mcp\": {}}}, \"new\": {{\"rule\": {}, \"skill\": {}, \"mcp\": {}}}}}", String::from_utf8_lossy(&hu), String::from_utf8_lossy(&ha), g(&u, b"rule"), g(&u, b"skill"), g(&u, b"mcp"), g(&nn, b"rule"), g(&nn, b"skill"), g(&nn, b"mcp")).as_bytes());
        }
    }
    sb.extend_from_slice(b"\n}");
    sb
}
/// the [a-z]+ (or for status: the word) right after PRE in L
fn find_str(l: &[u8], pre: &[u8]) -> Option<B> {
    let i = l.windows(pre.len()).position(|w| w == pre)?;
    let r = &l[i + pre.len()..];
    let e = r.iter().take_while(|c| c.is_ascii_lowercase()).count();
    (e > 0 && r.get(e) == Some(&b'"')).then(|| r[..e].to_vec())
}

/// kit list --json [--dir D] [--pid N] [--tool T] [--fields F] (Windows: all of it, kit.ps1's words)
pub fn main(rest: &[B]) -> i32 {
    crate::sh::json_out(true);
    let die = |code: &str, m: &str| crate::push::die_now(true, code, m.as_bytes());
    let (mut hd, mut hp, mut ht, mut fl) = (B::new(), B::new(), B::new(), B::new());
    let mut i = 1;
    while i < rest.len() {
        let v = rest.get(i + 1);
        match rest[i].as_slice() {
            b"--dir" => {
                let Some(v) = v else { return die("usage", "--dir 後面要接資料夾") };
                hd = v.clone();
                if is_d(&hd) {
                    hd = full(&hd);
                }
            }
            b"--pid" => {
                let Some(v) = v.filter(|v| digits(v)) else { return die("usage", "--pid 後面要接數字") };
                hp = v.clone();
            }
            b"--tool" => {
                let Some(v) = v else { return die("usage", "--tool 後面要接 claude、codex 或 omp") };
                ht = v.clone();
            }
            b"--fields" => {
                let Some(v) = v else { return die("usage", "--fields 後面要接區塊") };
                fl = v.clone();
                for x in fl.split(|&c| c == b',').filter(|x| !x.is_empty()) {
                    let ok = [&b"summary"[..], b"kit", b"sources", b"tools", b"claude_mcp", b"items", b"blocked", b"kit_version_wanted", b"sign", b"here"].contains(&x)
                        || x.strip_prefix(b"items.").is_some_and(|r| !r.is_empty() && r.iter().all(|c| c.is_ascii_lowercase() || *c == b'_'));
                    if !ok {
                        return die("usage", &format!("--fields 沒有這一塊：{}（有 summary、kit、sources、tools、claude_mcp、items、items.<欄位>、blocked、kit_version_wanted、sign、here）", String::from_utf8_lossy(x)));
                    }
                }
            }
            _ => return die("usage", "用法：kit list --json [--dir 資料夾] [--pid 程式編號] [--fields 區塊,…]"),
        }
        i += 2;
    }
    if !crate::Kit::from_env().conf.join("machine.yaml").exists() {
        return die("not_init", "還沒設定：先打  kit init <網址或資料夾>");
    }
    let mut j = list_cached(&hd, &hp, &ht, false);
    if !fl.is_empty() {
        j = list_fields(&j, &fl);
    }
    crate::sh::put(false, &cat(&[&j, b"\n"]));
    0
}

#[cfg(test)]
mod t {
    #[test]
    fn sha1_known() {
        assert_eq!(super::hex(&super::sha1(b"abc")), b"a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(&super::blob(b"")[..], b"e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
    }
    /// LW_OUT=F [LW_DIR=D] [LW_PID=N] cargo test --lib list_win::t::dump -- --ignored: kit list --json as list_win.rs works it out
    /// here (for a look against unix/kit list --json)
    #[test]
    #[ignore]
    fn dump() {
        let g = |k: &str| std::env::var(k).unwrap_or_default();
        let j = super::list_json(g("LW_DIR").as_bytes(), g("LW_PID").as_bytes(), b"");
        std::fs::write(g("LW_OUT"), super::cat(&[&j, b"\n"])).unwrap();
    }
    #[test]
    fn fields() {
        let j = b"{\n  \"kit\": \"1\",\n  \"tools\": [\"claude\"],\n  \"items\": [\n    {\"kind\": \"skill\", \"name\": \"a\", \"status\": \"used\", \"new\": true, \"needs\": [{\"tool\": \"node\"}], \"path\": \"x,y\"},\n    {\"kind\": \"rule\", \"name\": \"b\", \"status\": \"unused\", \"new\": false}\n  ],\n  \"blocked\": []\n}";
        let o = super::list_fields(j, b"summary,items.name,items.needs");
        assert_eq!(String::from_utf8_lossy(&o), "{\n  \"kit\": \"1\",\n  \"summary\": {\"user\": null, \"agent\": null, \"used\": {\"rule\": 0, \"skill\": 1, \"mcp\": 0}, \"new\": {\"rule\": 0, \"skill\": 1, \"mcp\": 0}},\n  \"items\": [\n    {\"name\": \"a\", \"needs\": [{\"tool\": \"node\"}]},\n    {\"name\": \"b\"}\n  ]\n}");
    }
    #[test]
    fn small_parts() {
        assert!(super::ver_ge(b"20.1", b"18") && !super::ver_ge(b"1.9", b"1.10") && super::ver_ge(b"1.0", b"1"));
        assert_eq!(super::ver_in(b"node v20.11.1\n", true), b"20.11.1");
        assert_eq!(super::ver_in(b">=20", false), b"20");
        assert_eq!(super::ver_key(b"skills/a/b/c.md"), Some((b"skill:a".to_vec(), b"b/c.md".to_vec())));
        assert_eq!(super::ver_key(b"rules/r.md"), Some((b"rule:r".to_vec(), Vec::new())));
        assert_eq!(super::ver_key(b"skills/a/__pycache__/x.pyc"), None);
        assert!(super::npm_spec_ok(b"\"^1.2.3\"") && super::npm_spec_ok(b"\"npm:@a/b@1\"") && !super::npm_spec_ok(b"\"github:x/y\"") && !super::npm_spec_ok(b"\"file:../x\""));
        assert!(super::tarball_ok(b"\"https://registry.npmjs.org/a/-/a-1.0.0.tgz\"", b""));
        assert_eq!(super::parent(b"C:\\a\\b"), b"C:\\a");
        assert_eq!(super::parent(b"C:\\a"), b"C:\\");
        assert_eq!(super::leaf(b"C:\\a\\b\\"), b"b");
        assert_eq!(super::join(b"C:\\a", b"rules/x.md"), super::cat(&[b"C:\\a", super::SP, b"rules/x.md"]));
        assert_eq!(super::argv(b"install", b"winget", b"OpenJS.NodeJS"), b"winget install --id OpenJS.NodeJS -e --scope user --accept-source-agreements --accept-package-agreements");
        assert_eq!(super::iso_epoch("1970-01-02T00:00:01.000Z"), Some(86401));
    }
    #[test]
    fn needs_lines() {
        assert!(super::node_line(b"run node scripts/x.mjs now"));
        assert!(super::node_line(b"npx @scope/x"));
        assert!(!super::node_line(b"anode x.js"));
        assert!(super::py_line(b"python3 -m http.server"));
        assert!(super::py_line(b"pip install x"));
        assert!(super::req_ok(b"requests[socks]>=2.0, <3 ; python_version >= \"3.8\""));
        assert!(!super::req_ok(b"git+https://x"));
        assert!(super::req_ok(b"a==1,!=1.5") && !super::req_ok(b"a-") && !super::req_ok(b"a ==") && super::req_ok(b"x"));
        assert!(super::node_line(b"node --max-old -x scripts/a.js") && !super::node_line(b"node --max-old-space=1 scripts/a.js") && !super::node_line(b"node -x") && super::node_line(b"`node a.cjs`"));
        assert!(super::node_line(b"npm run build") && !super::node_line(b"npm runner") && !super::node_line(b"npx 1"));
        assert!(super::py_line(b"python x.py") && super::py_line(b"uv run x") && !super::py_line(b"python x.pyc") && super::py_line(b"python3 a.py."));
        assert!(super::hook_runs(b"{\"command\" : \"node x.js\"}", &[b"node"]) && !super::hook_runs(b"{\"command\": \"nodejs x\"}", &[b"node"]));
    }
}
