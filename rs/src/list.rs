//! kit list --json from the last one (unix/kit's list_cached: $KIT_CONF/cache/list-<key>.json) when nothing it reads changed
//! since: what a screen like the Kit panel asks every few minutes, --fields too (list_fields of it). Anything else (not there,
//! changed, words bash says no to): exit 3 before a byte is written, and unix/kit works it out (cmd_list_json) and keeps it for
//! the next time.
use crate::card::B;
use crate::os::MetadataExt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn envb(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}

/// cksum: POSIX's CRC (the length after the bytes), and the length
pub fn cksum(d: &[u8]) -> (u32, usize) {
    fn step(c: u32, b: u8) -> u32 {
        let mut c = c ^ ((b as u32) << 24);
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
        c
    }
    let mut c = d.iter().fold(0u32, |c, &b| step(c, b));
    let mut n = d.len();
    while n > 0 {
        c = step(c, (n & 0xff) as u8);
        n >>= 8;
    }
    (!c, d.len())
}

fn mtime(m: &std::fs::Metadata) -> (i64, i64) {
    (m.mtime(), m.mtime_nsec())
}
/// find P \( -name .git -o -name node_modules \) -prune -o -newer F -print | head -n 1 : any
fn newer_in(p: &Path, t: (i64, i64)) -> bool {
    if p.file_name().is_some_and(|n| n == ".git" || n == "node_modules") {
        return false;
    }
    let Ok(m) = std::fs::symlink_metadata(p) else { return false };
    if mtime(&m) > t {
        return true;
    }
    m.is_dir() && std::fs::read_dir(p).is_ok_and(|r| r.filter_map(|e| e.ok()).any(|e| newer_in(&e.path(), t)))
}

/// list_cached's hit: the cached bytes; None: bash works it out
fn hit(conf: &Path, here: &[B; 3], now: i64) -> Option<B> {
    let machine = conf.join("machine.yaml");
    if !machine.is_file() {
        return None; // (need_init: bash says it)
    }
    // the key: --dir, --pid, --tool, PATH, HOME, CLAUDE_CONFIG_DIR, the AGENTKIT_ and KIT_ variables (env | grep | sort),
    // as bash has them (KIT_RS_SH, KIT_RS_PID: what unix/kit gives kit-rs only)
    let mut k = cat(&[&here[0], b"|", &here[1], b"|", &here[2], b"|", &envb("PATH"), b"|", &envb("HOME"), b"|", &envb("CLAUDE_CONFIG_DIR"), b"\n"]);
    let mut ev: Vec<B> = Vec::new();
    for (n, v) in std::env::vars_os() {
        if n == "KIT_RS_SH" || n == "KIT_RS_PID" {
            continue;
        }
        let l = cat(&[n.as_encoded_bytes(), b"=", v.as_encoded_bytes()]);
        ev.extend(l.split(|&c| c == b'\n').filter(|x| x.starts_with(b"KIT_") || x.starts_with(b"AGENTKIT_")).map(|x| x.to_vec()));
    }
    ev.sort();
    for l in ev {
        k.extend_from_slice(&l);
        k.push(b'\n');
    }
    let f = conf.join(format!("cache/list-{}.json", cksum(&k).0));
    let unsent = conf.join("unsent.tsv");
    let mut h = B::new();
    for p in [conf.join("state.tsv"), machine, conf.join("blocked.tsv"), unsent.clone()] {
        h.extend(std::fs::read(p).unwrap_or_default());
    }
    let (c, n) = cksum(&h);
    let fw = PathBuf::from(format!("{}.watch", f.display()));
    let watch = std::fs::read(&fw).ok()?;
    let mut wl = watch.split(|&c| c == b'\n');
    if wl.next()? != format!("{c} {n}").as_bytes() {
        return None;
    }
    let fm = std::fs::metadata(&f).ok().filter(|m| m.len() > 0)?;
    // find F -mmin -60 (BSD find: the minutes rounded up)
    if now - fm.mtime() >= 3540 {
        return None;
    }
    let t = mtime(&fm);
    for l in wl {
        let (kind, p) = match l {
            [b'r', b' ', p @ ..] => (b'r', p),
            [b'0', b' ', p @ ..] => (b'0', p),
            _ => continue,
        };
        let p = bp(p);
        if !p.exists() {
            continue;
        }
        let new = if kind == b'0' { std::fs::symlink_metadata(&p).is_ok_and(|m| mtime(&m) > t) } else { newer_in(&p, t) };
        if new {
            return None;
        }
    }
    let out = std::fs::read(&f).ok()?;
    if std::fs::metadata(&unsent).is_ok_and(|m| m.len() > 0) {
        unsent_step(&unsent, now * 1000)?;
    }
    Some(out)
}

/// unsent_step NOW_MS OLD OLD (the hit's): the sources not sent reminded when due (hc doc set notice.kit-unsent), unsent.tsv
/// written when that changed it; None (nothing done): a line bash would read in its own way
fn unsent_step(f: &Path, now: i64) -> Option<()> {
    let mut old = std::fs::read(f).ok()?;
    while old.last() == Some(&b'\n') {
        old.pop();
    }
    let tabs = |s: &[u8]| -> B {
        let a = s.iter().position(|&c| c != b'\t').unwrap_or(s.len());
        let e = s.iter().rposition(|&c| c != b'\t').map_or(a, |i| i + 1);
        s[a..e.max(a)].to_vec()
    };
    let field = |s: &[u8]| -> (B, B) {
        let i = s.iter().position(|&c| c == b'\t').unwrap_or(s.len());
        (s[..i].to_vec(), tabs(&s[i..]))
    };
    let num = |s: &[u8]| -> Option<i64> { (!s.is_empty() && s.iter().all(u8::is_ascii_digit)).then(|| std::str::from_utf8(s).ok()?.parse().ok())? };
    let hc = crate::sh::in_path("hc");
    let mut out = B::new();
    let mut rows = Vec::new();
    for l in old.split(|&c| c == b'\n') {
        let (n, r) = field(&tabs(l));
        if n.is_empty() {
            continue;
        }
        let (since, until) = field(&r);
        rows.push((n, num(&since)?, num(&until)?));
    }
    for (n, since, mut until) in rows {
        if now - since >= 1_800_000 && now >= until {
            if let Some(hc) = &hc {
                let m = (now - since) / 60000;
                let id = crate::sh::json_s(format!("{}:{since}", String::from_utf8_lossy(&n)).as_bytes());
                let body = crate::sh::json_s(&cat(&[&n, format!(" 有改動 {m} 分鐘還沒送出：其他機器拿不到（kit push --to ").as_bytes(), &n, "）".as_bytes()]));
                let j = cat(&[b"{\"id\":", &id, ",\"title\":\"Kit 來源還沒送出\",\"body\":".as_bytes(), &body, b"}"]);
                let ok = Command::new(hc).args(["doc", "set", "notice.kit-unsent", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok_and(|mut c| {
                    use std::io::Write;
                    if let Some(mut i) = c.stdin.take() {
                        let _ = i.write_all(&j);
                    }
                    c.wait().is_ok_and(|s| s.success())
                });
                if ok {
                    until = now + 7_200_000;
                }
            }
        }
        out.extend_from_slice(&cat(&[&n, format!("\t{since}\t{until}\n").as_bytes()]));
    }
    let was = if old.is_empty() { B::new() } else { cat(&[&old, b"\n"]) };
    if out != was {
        if out.is_empty() {
            let _ = std::fs::remove_file(f);
        } else {
            let t = PathBuf::from(format!("{}.{}", f.display(), std::process::id()));
            if std::fs::write(&t, &out).and_then(|_| std::fs::rename(&t, f)).is_err() {
                let _ = std::fs::remove_file(&t);
            }
        }
    }
    Some(())
}

/// kit-rs list --json [--dir D] [--pid N] [--tool T] [--fields A,B]: the cached one, printed (--fields: list_fields of it); 3: bash's
pub fn main(a: &[B]) -> i32 {
    #[cfg(windows)]
    {
        // (Windows: kit.ps1's kit list --json, all of it, list_win.rs)
        if a.first().map(|x| x.as_slice()) != Some(b"--json") {
            use std::io::Write;
            let _ = std::io::stderr().lock().write_all("kit: 用法：kit list [--json [--dir 資料夾] [--pid 程式編號]]\n".as_bytes());
            return 1;
        }
        return crate::list_win::main(a);
    }
    #[allow(unreachable_code)]
    let no = || crate::task_w::fallback("list-json");
    if a.first().map(|x| x.as_slice()) != Some(b"--json") {
        return no();
    }
    let mut here: [B; 3] = Default::default();
    let mut fl = B::new();
    let mut i = 1;
    while i < a.len() {
        let v = a.get(i + 1).cloned();
        let Some(v) = v else { return no() };
        match a[i].as_slice() {
            b"--dir" => {
                here[0] = v.clone();
                if bp(&v).is_dir() {
                    let cdpath = !envb("CDPATH").is_empty() && !v.starts_with(b"/") && !v.starts_with(b".");
                    if cdpath {
                        return no(); // (bash's cd looks in CDPATH)
                    }
                    here[0] = crate::check::real_dir(&v).unwrap_or_default();
                }
            }
            b"--pid" if !v.is_empty() && v.iter().all(u8::is_ascii_digit) => here[1] = v,
            b"--tool" => here[2] = v,
            b"--fields" => {
                // (for x in ${fl//,/ }: a block bash does not know: bash says so; a word it would glob: bash's)
                let ok = |x: &[u8]| {
                    matches!(x, b"summary" | b"kit" | b"sources" | b"tools" | b"claude_mcp" | b"items" | b"blocked" | b"kit_version_wanted" | b"sign" | b"here")
                        || x.strip_prefix(b"items.").is_some_and(|r| r.first().is_some_and(|c| c.is_ascii_lowercase() || *c == b'_'))
                };
                if v.iter().any(|c| b"*?[".contains(c)) || !v.split(|c| b", \t\n".contains(c)).filter(|x| !x.is_empty()).all(ok) {
                    return no();
                }
                fl = v;
            }
            _ => return no(), // (words bash says no to)
        }
        i += 2;
    }
    let k = crate::Kit::from_env();
    match hit(&k.conf, &here, k.now as i64) {
        Some(o) => {
            let o = if fl.is_empty() { o } else { list_fields(&o, &fl) };
            use std::io::Write;
            let mut so = std::io::stdout().lock();
            let _ = so.write_all(&o).and_then(|_| so.flush());
            0
        }
        None => no(),
    }
}

/// list_fields A,B : kit list --json (as cmd_list_json prints it: a block a line, an item a line) with only those blocks; items.F:
/// only those fields of each item; summary: the used (status used or required) and new ones counted by kind, here's user and
/// agent (unix/kit's awk, LC_ALL=C)
fn list_fields(inp: &[u8], fl: &[u8]) -> B {
    let find = |l: &[u8], t: &[u8]| -> Vec<usize> { (0..l.len()).filter(|&i| l[i..].starts_with(t)).collect() };
    // match(l, /PRE("[^"]*"|null)/) or /PRE"[^"]*"/: the value after PRE (its quotes kept)
    let value = |l: &[u8], pre: &[u8], null: bool| -> Option<B> {
        for i in find(l, pre) {
            let r = &l[i + pre.len()..];
            if null && r.starts_with(b"null") {
                return Some(b"null".to_vec());
            }
            if r.first() == Some(&b'"') {
                if let Some(e) = r[1..].iter().position(|&c| c == b'"') {
                    return Some(r[..e + 2].to_vec());
                }
            }
        }
        None
    };
    // obj: the top-level keys and values (as text) of one JSON object
    let obj = |s: &[u8]| -> Vec<(B, B)> {
        let mut kv = Vec::new();
        let mut put = |x: &[u8]| {
            let x = &x[x.iter().position(|&c| c != b' ').unwrap_or(x.len())..];
            let p = crate::sh::index_of(x, b"\": ").map_or(0, |i| i + 1);
            let k = if p >= 2 { x[1..p - 1].to_vec() } else { B::new() };
            kv.push((k, x.get(p + 2..).unwrap_or(b"").to_vec()));
        };
        let (mut d, mut q, mut st, mut i) = (0i32, false, 1usize, 1usize);
        while i + 1 < s.len() {
            let c = s[i];
            if q {
                if c == b'\\' {
                    i += 1;
                } else if c == b'"' {
                    q = false;
                }
            } else if c == b'"' {
                q = true;
            } else if c == b'{' || c == b'[' {
                d += 1;
            } else if c == b'}' || c == b']' {
                d -= 1;
            } else if c == b',' && d == 0 {
                put(&s[st..i]);
                st = i + 1;
            }
            i += 1;
        }
        if i > st {
            put(&s[st..i.min(s.len())]);
        }
        kv
    };
    let (mut w, mut fi): (Vec<B>, Vec<B>) = (Vec::new(), Vec::new());
    for f in fl.split(|&c| c == b',') {
        match f.strip_prefix(b"items.") {
            Some(r) => {
                fi.push(r.to_vec());
                w.push(b"items".to_vec());
            }
            None => w.push(f.to_vec()),
        }
    }
    let wants = |b: &[u8]| w.iter().any(|x| x == b);
    let (mut blocks, mut texts): (Vec<B>, Vec<B>) = (Vec::new(), Vec::new());
    let (mut kd, mut hu, mut ha) = (B::new(), B::new(), B::new());
    let mut cnt: HashMap<(B, bool), i64> = HashMap::new();
    for l in crate::sh::lines(inp) {
        if l.len() > 4 && l.starts_with(b"  \"") {
            let r = &l[3..];
            let n = r.iter().take_while(|c| c.is_ascii_lowercase() || **c == b'_').count();
            if n > 0 && r[n..].starts_with(b"\": ") {
                blocks.push(r[..n].to_vec());
                texts.push(B::new());
            }
        }
        if l == b"{" || l == b"}" {
            continue;
        }
        let mut line = l.to_vec();
        let b = blocks.last().map(|x| x.as_slice()).unwrap_or(b"");
        if b == b"items" && line.starts_with(b"    {") {
            let cm = line.last() == Some(&b',');
            if cm {
                line.pop();
            }
            if wants(b"summary") {
                if let Some(i) = find(&line, b"\"kind\": \"").into_iter().find(|&i| {
                    let r = &line[i + 9..];
                    let n = r.iter().take_while(|c| c.is_ascii_lowercase()).count();
                    n > 0 && r.get(n) == Some(&b'"')
                }) {
                    let r = &line[i + 9..];
                    kd = r[..r.iter().take_while(|c| c.is_ascii_lowercase()).count()].to_vec();
                }
                if !find(&line, b"\"status\": \"used\"").is_empty() || !find(&line, b"\"status\": \"required\"").is_empty() {
                    *cnt.entry((kd.clone(), true)).or_default() += 1;
                }
                if !find(&line, b"\"new\": true").is_empty() {
                    *cnt.entry((kd.clone(), false)).or_default() += 1;
                }
            }
            if !fi.is_empty() {
                let s = &line[line.iter().position(|&c| c != b' ').unwrap_or(line.len())..];
                let kv = obj(s);
                let pick: Vec<B> = kv.iter().filter(|(k, _)| fi.contains(k)).map(|(k, v)| cat(&[b"\"", k, b"\": ", v])).collect();
                line = cat(&[b"    {", &pick.join(&b", "[..]), b"}"]);
            }
            if cm {
                line.push(b',');
            }
        }
        if b == b"here" && line.starts_with(b"  \"here\": ") {
            if let Some(v) = value(&line, b"\"user\": ", true) {
                hu = v;
            }
            if let Some(v) = value(&line, b"\"agent\": {\"name\": ", false) {
                ha = v;
            } else if !find(&line, b"\"agent\": null").is_empty() {
                ha = b"null".to_vec();
            }
        }
        if let Some(t) = texts.last_mut() {
            if !t.is_empty() {
                t.push(b'\n');
            }
            t.extend_from_slice(&line);
        }
    }
    let mut o = b"{".to_vec();
    let mut x = 0;
    let c = |k: &[u8], u: bool| cnt.get(&(k.to_vec(), u)).copied().unwrap_or(0);
    for (b, t) in blocks.iter().zip(&texts) {
        if !wants(b) && b != b"kit" {
            continue;
        }
        let t = t.strip_suffix(b",").unwrap_or(t);
        o.extend_from_slice(&cat(&[if x > 0 { b"," } else { b"" }, b"\n", t]));
        x += 1;
        if b == b"kit" && wants(b"summary") {
            let nl = |v: &B| if v.is_empty() { b"null".to_vec() } else { v.clone() };
            o.extend_from_slice(&cat(&[
                b",\n  \"summary\": {\"user\": ", &nl(&hu), b", \"agent\": ", &nl(&ha),
                format!(", \"used\": {{\"rule\": {}, \"skill\": {}, \"mcp\": {}}}, \"new\": {{\"rule\": {}, \"skill\": {}, \"mcp\": {}}}}}", c(b"rule", true), c(b"skill", true), c(b"mcp", true), c(b"rule", false), c(b"skill", false), c(b"mcp", false)).as_bytes(),
            ]));
        }
    }
    o.extend_from_slice(b"\n}\n");
    o
}

/// a source line kit-rs cannot read (machine.yaml's sources: an empty line): bash's (3); Windows: said, exit 1
fn odd_win(ck: &crate::check::Ck) -> i32 {
    if !cfg!(windows) {
        return crate::task_w::fallback("list-odd");
    }
    use std::io::Write;
    let _ = std::io::stderr().lock().write_all(&cat(&[&ck.err, "kit: machine.yaml 的 sources 有空的一行（打 kit status 看）\n".as_bytes()]));
    1
}

// ---------- kit list (the text one, cmd_list) ----------
fn is_x(p: &Path) -> bool {
    use crate::os::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}
/// mcp_npm_bin PKGDIR [BIN] : the file its package.json "bin" names (BIN, or its own name, or the only one)
fn npm_bin(lib: &Path, dir: &[u8], want: &[u8]) -> Option<B> {
    // (Windows: no awk; json.rs's leaves, as kit.ps1's Json-LeavesOf: not JSON, none)
    let o = if cfg!(windows) { crate::json::Doc::parse(&std::fs::read(bp(&cat(&[dir, b"/package.json"]))).ok()?).ok()?.leaves() } else { Command::new("awk").env("LC_ALL", "C").arg("-f").arg(lib.join("json.awk")).args(["-v", "leaves=1"]).arg(bp(&cat(&[dir, b"/package.json"])))
        .stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default() };
    let own = dir.rsplit(|&c| c == b'/').next().unwrap_or(dir);
    let (mut s, mut kv): (B, Vec<(B, B)>) = (B::new(), Vec::new());
    for l in crate::sh::lines(&o) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f[0] == b"bin" && f.len() == 2 {
            s = f[1].to_vec();
        }
        if f[0] == b"bin" && f.len() == 3 {
            kv.push((f[1].to_vec(), f[2].to_vec()));
        }
    }
    if s.is_empty() {
        for (k, v) in &kv {
            if k == want || (want.is_empty() && k == own) {
                s = v.clone();
            }
        }
        if s.is_empty() && kv.len() == 1 && want.is_empty() {
            s = kv[0].1.clone();
        }
    }
    if !(s.len() >= 3 && s[0] == b'"' && s[s.len() - 1] == b'"' && !s[1..s.len() - 1].iter().any(|&c| c == b'"' || c == b'\\')) {
        return None;
    }
    let mut s = &s[1..s.len() - 1];
    s = s.strip_prefix(b"./").unwrap_or(s);
    if s.first() == Some(&b'/') || s.split(|&c| c == b'/').any(|p| p == b"..") {
        return None;
    }
    let p = cat(&[dir, b"/", s]);
    bp(&p).is_file().then_some(p)
}
/// mcp_installed NAME KIND PACKAGE VERSION BIN : kit installed exactly this
pub(crate) fn mcp_installed(conf: &Path, lib: &Path, f: &[B]) -> bool {
    installed_bin(conf, lib, f).is_some()
}
/// mcp_installed's output: the program to run, when kit installed exactly this
pub(crate) fn installed_bin(conf: &Path, lib: &Path, f: &[B]) -> Option<B> {
    let g = |i: usize| f.get(i).cloned().unwrap_or_default();
    let (n, kind, pkg, ver, bin) = (g(0), g(1), g(2), g(3), g(4));
    let st = cat(&[conf.as_os_str().as_encoded_bytes(), b"/mcp-deps/", &n]);
    if ver.is_empty() {
        return None;
    }
    let read = |x: &[u8]| {
        let mut v = std::fs::read(bp(&cat(&[&st, x]))).unwrap_or_default();
        while v.last() == Some(&b'\n') {
            v.pop();
        }
        v
    };
    let js = |x: &[u8]| -> B {
        let mut o = vec![b'"'];
        for &c in x {
            match c {
                b'\\' => o.extend_from_slice(b"\\\\"),
                b'"' => o.extend_from_slice(b"\\\""),
                b'\t' => o.extend_from_slice(b"\\t"),
                _ => o.push(c),
            }
        }
        o.push(b'"');
        o
    };
    match kind.as_slice() {
        b"npm" => {
            if !(bp(&cat(&[&st, b"/node_modules"])).is_dir() && read(b"/.kit-src/package.json") == cat(&[b"{\"name\": \"kit-mcp-", &n, b"\", \"private\": true, \"dependencies\": {", &js(&pkg), b": ", &js(&ver), b"}}"])) {
                return None;
            }
            npm_bin(lib, &cat(&[&st, b"/node_modules/", &pkg]), &bin)
        }
        b"pip" if cfg!(windows) => {
            // (kit.ps1's Venv-Python, Venv-Bin: venv\\Scripts\\NAME.exe)
            let x = cat(&[&st, b"/venv/Scripts/", &bin, b".exe"]);
            (bp(&cat(&[&st, b"/venv/Scripts/python.exe"])).is_file() && read(b"/.kit-src/requirements.txt") == cat(&[&pkg, b"==", &ver]) && bp(&x).is_file()).then_some(x)
        }
        b"pip" => {
            let x = cat(&[&st, b"/venv/bin/", &bin]);
            (is_x(&bp(&cat(&[&st, b"/venv/bin/python"]))) && read(b"/.kit-src/requirements.txt") == cat(&[&pkg, b"==", &ver]) && is_x(&bp(&x))).then_some(x)
        }
        _ => None,
    }
}

/// kit-rs list (no words): the items, marked (* in use, R required, N new), the MCP downloaded at each start, the legend,
/// where it writes, and once the newer kit the sources want
pub fn text_main() -> i32 {
    use std::io::Write;
    let no = || crate::task_w::fallback("list-odd");
    let k = crate::Kit::from_env();
    let mut ck = crate::check::Ck::from_env();
    if !ck.machine.is_file() {
        let _ = std::io::stderr().lock().write_all("kit: 還沒設定：先打  kit init <網址或資料夾>\n".as_bytes()); // (need_init)
        return 1;
    }
    // (Windows: no awk, nothing read from unix/kit's folder; a source line it cannot read: said, as kit.ps1 skips nothing either)
    let Some(lib) = ck.lib.clone().or_else(|| cfg!(windows).then(PathBuf::new)) else { return no() };
    let st = crate::items::State::from_conf(&k.conf);
    let (Ok(want), Ok(req), Ok(all)) = (ck.wanted(), ck.required_items(), ck.available()) else { return odd_win(&ck) };
    let quiet = std::env::var_os("QUIET").is_some_and(|v| !v.is_empty());
    let mut out = B::new();
    for i in &all {
        let mut mark: B = b"  ".to_vec();
        if want.contains(i) {
            mark = b"* ".to_vec();
        }
        if req.contains(i) {
            mark = b"R ".to_vec();
        }
        if i.starts_with(b"agent:") {
            mark = b"  ".to_vec();
        }
        if st.get(b"seen", i).is_empty() {
            mark.pop();
            mark.push(b'N');
        }
        out.extend_from_slice(&cat(&[&mark, b" ", i, b"\n"]));
    }
    let say = |o: &mut B, m: &[u8]| {
        if !quiet {
            o.extend_from_slice(m);
            o.push(b'\n');
        }
    };
    // an MCP in use whose package is downloaded at each start (kit can install it once)
    let names: Vec<B> = want.iter().filter_map(|l| l.strip_prefix(b"mcp:")).flat_map(|n| n.split(|c| matches!(c, b' ' | b'\t' | b'\n')).filter(|w| !w.is_empty()).map(|w| w.to_vec()).collect::<Vec<B>>()).collect();
    for n in names {
        if n.iter().any(|c| b"*?[".contains(c)) && !cfg!(windows) {
            return no();
        }
        let Ok(p) = ck.find_item(b"mcp", &n) else { return odd_win(&ck) };
        let Some(p) = p else { continue };
        let mn = p.rsplit(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).next().unwrap_or(&p);
        let mn = mn.strip_suffix(b".yaml").unwrap_or(mn).to_vec();
        let Ok(o) = ck.mcp_info(&p, &mn, true) else { return odd_win(&ck) };
        let pl = crate::sh::lines(&o).find(|l| l.starts_with(b"P\t")).map(|l| l[2..].to_vec()).unwrap_or_default();
        let mut f: Vec<B> = pl.splitn(7, |&c| c == b'\t').map(|x| x.to_vec()).collect();
        f.resize(7, B::new());
        let (kind, pkg, ver, bin, bad) = (&f[0], &f[1], &f[2], &f[4], &f[6]);
        if kind.is_empty() || mcp_installed(&k.conf, &lib, &[n.clone(), kind.clone(), pkg.clone(), ver.clone(), bin.clone()]) {
            continue;
        }
        if !ver.is_empty() && bad.is_empty() {
            say(&mut out, &cat(&[b"   mcp:", &n, " 每次啟動時下載 ".as_bytes(), pkg, "（先裝好：kit install-deps mcp ".as_bytes(), &n, "）".as_bytes()]));
        } else {
            say(&mut out, &cat(&[b"   mcp:", &n, " 每次啟動時下載 ".as_bytes(), if pkg.is_empty() { "它的套件".as_bytes() } else { pkg }]));
        }
    }
    say(&mut out, b"");
    say(&mut out, "* 在用   R 團隊必備   N 新的   agent 用  kit run <名字>  開".as_bytes());
    let envb = |x: &str| std::env::var_os(x).map(|v| v.into_encoded_bytes()).filter(|v| !v.is_empty());
    let home = envb("HOME").unwrap_or_default();
    let codex = bp(&envb("CODEX_HOME").unwrap_or_else(|| cat(&[&home, b"/.codex"]))).is_dir() || crate::sh::in_path("codex").is_some();
    let omp = bp(&envb("PI_CODING_AGENT_DIR").unwrap_or_else(|| cat(&[&home, b"/.omp/agent"]))).is_dir() || bp(&cat(&[&home, b"/.omp"])).is_dir() || crate::sh::in_path("omp").is_some();
    let t = cat(&[b"Claude", if codex { "、Codex".as_bytes() } else { b"" }, if omp { "、omp".as_bytes() } else { b"" }]);
    say(&mut out, &cat(&["寫到：".as_bytes(), &t]));
    // version_nag
    if !quiet && envb("NO_NAG").is_none() {
        let have = crate::items::kit_version(&ck.lib);
        let Ok(need) = ck.wanted_version(&have) else { return odd_win(&ck) };
        if need.is_empty() {
            if !st.get(b"nag", b"kit_version").is_empty() {
                st.del(b"nag", b"kit_version");
            }
        } else if st.get(b"nag", b"kit_version") != cat(&[&need, b" ", &have]) {
            say(&mut out, &cat(&["kit：團隊要 kit ".as_bytes(), &need, " 以上，你的是 ".as_bytes(), &have, "。請打  kit self-update".as_bytes()]));
            st.set(b"nag", b"kit_version", Some(&cat(&[&need, b" ", &have])));
        }
    }
    let _ = std::io::stderr().lock().write_all(&ck.err);
    let mut so = std::io::stdout().lock();
    let _ = so.write_all(&out).and_then(|_| so.flush());
    0
}

#[cfg(test)]
mod t {
    #[test]
    fn cksum_as_posix() {
        assert_eq!(super::cksum(b"abc"), (1219131554, 3));
        assert_eq!(super::cksum(b""), (4294967295, 0));
        assert_eq!(super::cksum(b"hello world\n"), (3733384285, 12));
    }
}
