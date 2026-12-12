//! kit push --status [--to SOURCE] [--json] (unix/kit's push_status): each push's progress, read only (the panel asks every
//! 2 s); kit push --auto (push_auto); the words kit push takes. The sending itself: push_send.rs.
use crate::card::B;
use std::path::PathBuf;

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}

/// json.awk -v get=KEY FILE, a key at the top: Some(its raw text) when it is a string, number, true, false or null;
/// Some(None) when it is an object or array; None: not there, or the file is not JSON to json.awk
pub(crate) fn json_get(d: &[u8], key: &[u8]) -> Option<Option<B>> {
    let d = d.strip_prefix(b"\xef\xbb\xbf").unwrap_or(d);
    let mut t: Vec<&[u8]> = Vec::new();
    let mut i = 0;
    let mut lit = i;
    let mut r: Vec<(usize, usize)> = Vec::new();
    while i < d.len() {
        let c = d[i];
        if c == b'"' {
            if i > lit {
                r.push((lit, i));
            }
            let mut j = i + 1;
            loop {
                if j >= d.len() {
                    return None; // unterminated string
                }
                if d[j] == b'"' {
                    let mut n = 0;
                    while j - n > i + 1 && d[j - 1 - n] == b'\\' {
                        n += 1;
                    }
                    if n % 2 == 0 {
                        break;
                    }
                }
                j += 1;
            }
            r.push((i, j + 1));
            i = j + 1;
            lit = i;
            continue;
        }
        if b"{}[]:,".contains(&c) || b" \t\r\n".contains(&c) {
            if i > lit {
                r.push((lit, i));
            }
            if !b" \t\r\n".contains(&c) {
                r.push((i, i + 1));
            }
            lit = i + 1;
        }
        i += 1;
    }
    if d.len() > lit {
        r.push((lit, d.len()));
    }
    t.extend(r.iter().map(|&(a, b)| &d[a..b]));
    if t.is_empty() {
        t = vec![b"{", b"}"];
    }
    // parse it all (json.awk does, and fails on any of it); the top's KEY, the first one
    fn val(t: &[&[u8]], p: &mut usize) -> Option<bool> {
        let x = *t.get(*p)?;
        match x {
            b"{" | b"[" => {
                let o = x == b"{";
                *p += 1;
                if t.get(*p) == Some(&(if o { &b"}"[..] } else { b"]" })) {
                    *p += 1;
                    return Some(false);
                }
                loop {
                    if o {
                        if t.get(*p)?.first() != Some(&b'"') {
                            return None;
                        }
                        *p += 1;
                        if *t.get(*p)? != b":" {
                            return None;
                        }
                        *p += 1;
                    }
                    val(t, p)?;
                    match *t.get(*p)? {
                        b"," => *p += 1,
                        b"}" if o => {
                            *p += 1;
                            return Some(false);
                        }
                        b"]" if !o => {
                            *p += 1;
                            return Some(false);
                        }
                        _ => return None,
                    }
                }
            }
            b"}" | b"]" | b":" | b"," => None,
            _ => {
                let ok = x[0] == b'"' || matches!(x, b"true" | b"false" | b"null") || {
                    let y = x.strip_prefix(b"-").unwrap_or(x);
                    !y.is_empty() && y[0].is_ascii_digit() && y.iter().all(|c| c.is_ascii_digit() || b".eE+-".contains(c))
                };
                *p += 1;
                ok.then_some(true)
            }
        }
    }
    let mut p = 0;
    val(&t, &mut p)?;
    if p < t.len() || t[0] != b"{" {
        return None;
    }
    // KEY's parts (a.b): each an object's first such key, walked again one level at a time
    let mut start = 0;
    let parts: Vec<&[u8]> = key.split(|&c| c == b'.').collect();
    for (i, part) in parts.iter().enumerate() {
        if t[start] != b"{" {
            return None;
        }
        let q = cat(&[b"\"", part, b"\""]);
        let mut p = start + 1;
        let mut found = None;
        while p < t.len() && t[p] != b"}" {
            let k = t[p];
            p += 2;
            let s = p;
            let scalar = val(&t, &mut p)?;
            if k == q.as_slice() {
                found = Some((s, scalar));
                break;
            }
            if t.get(p) == Some(&&b","[..]) {
                p += 1;
            }
        }
        let (s, scalar) = found?;
        if i + 1 == parts.len() {
            return Some(scalar.then(|| t[s].to_vec()));
        }
        start = s;
    }
    None
}

#[cfg(unix)]
extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}
/// (Windows: kill -0 as kit.ps1's Proc-Alive)
#[cfg(windows)]
unsafe fn kill(p: i32, _: i32) -> i32 {
    if p > 0 && crate::os::proc_alive(p as u32) { 0 } else { -1 }
}
/// push_live FILE [NOW] : that push still runs (not done, its kit alive); with NOW: and its beat at most 45 s old
fn push_live(d: &[u8], now: Option<i64>) -> bool {
    let g = |key: &[u8]| -> B { json_get(d, key).flatten().unwrap_or_default() };
    let digits = |s: &B| !s.is_empty() && s.iter().all(u8::is_ascii_digit);
    let num = |s: &B| std::str::from_utf8(s).ok().and_then(|x| x.parse::<i128>().ok());
    let (dn, b, pid) = (g(b"done"), g(b"beat"), g(b"pid"));
    dn == b"false"
        && digits(&pid)
        && num(&pid).is_some_and(|p| p <= i32::MAX as i128 && unsafe { kill(p as i32, 0) } == 0)
        && now.map_or(true, |now| digits(&b) && num(&b).is_some_and(|b| now as i128 * 1000 - b <= 45000))
}

/// die_c CODE MSG before anything else was done (no progress file, no lock): said, and with --json on stdout too; 1
pub(crate) fn die_now(json: bool, code: &str, m: &[u8]) -> i32 {
    crate::sh::put(true, &cat(&[b"kit: ", m, b"\n"]));
    if json {
        crate::sh::json_out(true);
        crate::sh::put(false, &cat(&[b"{\"error\": {\"code\": ", &crate::sh::json_s(code.as_bytes()), b", \"message\": ", &crate::sh::json_s(m), b"}}\n"]));
    }
    1
}

/// kit-rs push [--to SOURCE] [--dry-run] [--json] | --status [--to SOURCE] [--json] | --auto [--force] [--json] (cmd_push's
/// words, its usage errors too); the sending: push_send.rs
pub fn main(a: &[B]) -> i32 {
    let json = a.iter().any(|x| x == b"--json"); // (unix/kit's json_mode: any --json, a --to's too)
    let usage = |m: &str| die_now(json, "usage", m.as_bytes());
    let u = "用法：kit push [--to 來源] [--dry-run] [--json] | kit push --status [--to 來源] [--json] | kit push --auto [--force] [--json]";
    let (mut to, mut dry, mut st, mut auto, mut force, mut bg) = (B::new(), false, false, false, false, false);
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--to" => {
                let Some(t) = a.get(i + 1) else { return usage("--to 後面要接來源") };
                to = t.clone();
                i += 1;
            }
            b"--dry-run" => dry = true,
            b"--status" => st = true,
            b"--auto" => auto = true,
            b"--force" => force = true,
            b"--json" => {}
            b"--bg" if cfg!(windows) => bg = true, // (kit.ps1's own: the Stop hook's push --auto --bg, its words in auto.log)
            _ => return usage(u),
        }
        i += 1;
    }
    if st {
        return if dry || auto || force || bg { usage(u) } else { status(to, json) };
    }
    if auto {
        return if dry || !to.is_empty() { usage(u) } else { auto_main(force, json, bg) };
    }
    if force || bg {
        return usage(u);
    }
    crate::push_send::send(&to, dry, json)
}

fn status(to: B, json: bool) -> i32 {
    let no = || crate::task_w::fallback("push-odd");
    let k = crate::Kit::from_env();
    let now = k.now as i64;
    let mut n = to;
    let sep = |c: &u8| *c == b'/' || (cfg!(windows) && *c == b'\\'); // (Windows: kit.ps1's [\\/] and Split-Path -Leaf)
    if n.iter().any(sep) {
        let r = crate::check::real_dir(&n).unwrap_or(n);
        let mut r = r.to_vec();
        while cfg!(windows) && r.last().is_some_and(sep) {
            r.pop();
        }
        let r = r.strip_suffix(b"/").unwrap_or(&r).to_vec();
        n = r.rsplit(sep).next().unwrap_or(&r).to_vec();
    }
    let dir = k.conf.join("push");
    let mut fs: Vec<B> = match std::fs::read_dir(&dir) {
        Ok(r) => r
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().into_encoded_bytes())
            .filter(|x| x.first() != Some(&b'.') && x.ends_with(b".json"))
            .map(|x| cat(&[dir.as_os_str().as_encoded_bytes(), b"/", &x]))
            .collect(),
        Err(_) => Vec::new(),
    };
    crate::check::coll_sort(&mut fs);
    let (mut arr, mut out) = (B::new(), B::new());
    let quiet = std::env::var_os("QUIET").is_some_and(|v| !v.is_empty());
    for f in fs {
        let p = PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(&f) });
        if !p.is_file() {
            continue;
        }
        let name = f.rsplit(|&c| c == b'/').next().unwrap_or(&f);
        let name = &name[..name.len() - 5];
        if !n.is_empty() && name != n.as_slice() {
            continue;
        }
        let d = std::fs::read(&p).unwrap_or_default();
        let l = d.split(|&c| c == b'\n').next().unwrap_or(b"");
        if !(l.len() >= 2 && l[0] == b'{' && l[l.len() - 1] == b'}') {
            continue;
        }
        let g = |key: &[u8]| -> B { json_get(&d, key).flatten().unwrap_or_default() };
        let live = push_live(&d, Some(now));
        let s = !(g(b"done") == b"true" || live);
        arr.extend_from_slice(&cat(&[if arr.is_empty() { b"" } else { b", " }, &l[..l.len() - 1], format!(", \"stalled\": {s}}}").as_bytes()]));
        if !json {
            // $(json_get F K): not there, or not JSON: nothing; an object or array: bash prints it its way
            let gv = |k: &[u8]| -> Option<B> { json_get(&d, k).map_or(Some(B::new()), |v| v) };
            // (Windows: kit.ps1's, whatever ConvertFrom-Json read; an object or array: shortcut: said as nothing, not as PowerShell prints it)
            let w = |v: Option<B>| if cfg!(windows) { Some(v.unwrap_or_default()) } else { v };
            let (Some(step), Some(of), Some(text)) = (w(gv(b"step")), w(gv(b"of")), w(gv(b"text"))) else { return no() };
            if text.contains(&b'\n') && !cfg!(windows) {
                return no();
            }
            let text = text.strip_prefix(b"\"").unwrap_or(&text);
            let text = text.strip_suffix(b"\"").unwrap_or(text);
            if !quiet {
                out.extend_from_slice(&cat(&[name, "：".as_bytes(), &step, b"/", &of, b" ", text, if s { "（卡住了：45 秒沒動靜，或 kit 已經不在）".as_bytes() } else { b"" }, b"\n"]));
            }
        }
    }
    if json {
        out = cat(&[b"{\"pushes\": [", &arr, b"]}\n"]);
    } else if arr.is_empty() && !quiet {
        out.extend_from_slice("沒有送出的紀錄\n".as_bytes());
    }
    use std::io::Write;
    let mut so = std::io::stdout().lock();
    let _ = so.write_all(&out).and_then(|_| so.flush());
    0
}

/// find F [-prune] -mmin -10 : changed in the last 10 minutes (BSD find: the minutes rounded up; GNU: less than 600 s)
pub(crate) fn in_10min(p: &std::path::Path, now: f64) -> bool {
    use crate::os::MetadataExt;
    let Ok(m) = std::fs::symlink_metadata(p) else { return false };
    if cfg!(target_os = "macos") {
        let age = now as i64 - m.mtime();
        (age + 59).div_euclid(60) < 10
    } else {
        now - (m.mtime() as f64 + m.mtime_nsec() as f64 / 1e9) < 600.0
    }
}
/// ITEM_RE: the files kit push sends
pub(crate) fn item_file(f: &[u8]) -> bool {
    let one = |s: &[u8], pre: &[u8], suf: &[u8]| s.strip_prefix(pre).and_then(|x| x.strip_suffix(suf)).is_some_and(|x| !x.is_empty() && !x.contains(&b'/'));
    let two = |s: &[u8], pre: &[u8]| s.strip_prefix(pre).and_then(|x| x.iter().position(|&c| c == b'/').map(|i| (i, x))).is_some_and(|(i, x)| i > 0 && i + 1 < x.len());
    one(f, b"rules/", b".md") || two(f, b"skills/") || two(f, b"plugins/") || one(f, b"mcp/", b".yaml") || one(f, b"agents/", b".md") || f == b"third_party.lock" || f == b"descriptions-zh.txt"
}
pub(crate) fn git(d: &[u8], a: &[&str]) -> Option<std::process::Output> {
    std::process::Command::new("git").args(a).current_dir(PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(d) })).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()
}
/// collect_only_yaml (in D): kit.yaml differs from the last commit only in collect_sources
pub(crate) fn collect_only_yaml(d: &[u8]) -> bool {
    fn strip(x: &[u8]) -> B {
        let (mut o, mut s) = (B::new(), false);
        let body = x.strip_suffix(b"\n").unwrap_or(x);
        if x.is_empty() {
            return o;
        }
        for l in body.split(|&c| c == b'\n') {
            if l.starts_with(b"collect_sources:") {
                s = true;
                continue;
            }
            let t = &l[l.iter().position(|&c| c != b' ' && c != b'\t').unwrap_or(l.len())..];
            if s && (t.starts_with(b"- ") || t.starts_with(b"-\t") || t.starts_with(b"#") || t.is_empty() || t == b"\r") {
                continue;
            }
            s = false;
            o.extend_from_slice(l);
            o.push(b'\n');
        }
        while o.last() == Some(&b'\n') {
            o.pop();
        }
        o
    }
    if !git(d, &["cat-file", "-e", "HEAD:kit.yaml"]).is_some_and(|o| o.status.success()) {
        return false;
    }
    let head = git(d, &["show", "HEAD:kit.yaml"]).map(|o| o.stdout).unwrap_or_default();
    let now = std::fs::read(PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(&cat(&[d, b"/kit.yaml"])) })).unwrap_or_default();
    strip(&head) == strip(&now)
}
/// send_files (in D): the changed item files, and kit.yaml when only its collect_sources changed
pub(crate) fn send_files(d: &[u8]) -> Vec<B> {
    let o = git(d, &["status", "--porcelain", "-z", "--untracked-files=all"]).map(|o| o.stdout).unwrap_or_default();
    let mut all: Vec<B> = Vec::new();
    let mut old = false;
    let o: B = o.iter().map(|&c| if c == 0 { b'\n' } else { c }).collect();
    for l in o.strip_suffix(b"\n").unwrap_or(&o).split(|&c| c == b'\n') {
        if o.is_empty() {
            break;
        }
        if old {
            old = false;
            all.push(l.to_vec());
            continue;
        }
        if l.first() == Some(&b'R') {
            old = true;
        }
        all.push(l.get(3..).unwrap_or(b"").to_vec());
    }
    all.retain(|l| !(l.split(|&c| c == b'/').any(|p| p == b"__pycache__") || l.ends_with(b".pyc") || l.ends_with(b".pyo")));
    let mut f: Vec<B> = all.iter().filter(|l| item_file(l)).cloned().collect();
    if !f.is_empty() && all.iter().any(|l| l == b"kit.yaml") && collect_only_yaml(d) {
        f.push(b"kit.yaml".to_vec());
    }
    f
}

/// kit push --auto [--force] [--json] (push_auto): what agents left in the sources sent, at most every 10 minutes; each
/// one sent by unix/kit's own kit push --to (KIT_RS_SH), as bash does; Windows: by kit-rs.exe itself (kit.ps1's words dropped
/// as there: its stderr nowhere).
/// BG (Windows, kit.ps1's Push-AutoBg starts it): its words in push/auto.log, kept under 100 kB, after a "== time" line
fn auto_main(force: bool, json: bool, bg: bool) -> i32 {
    use std::io::Write;
    let sh = if cfg!(windows) { std::env::current_exe().ok().map(|x| x.into_os_string()) } else { std::env::var_os("KIT_RS_SH").filter(|v| !v.is_empty()) };
    let Some(sh) = sh else { return if cfg!(windows) { die_now(json, "error", "找不到 kit-rs.exe 自己".as_bytes()) } else { crate::task_w::fallback("push-odd") } };
    let k = crate::Kit::from_env();
    let mut ck = crate::check::Ck::from_env();
    let dirs = match ck.src_dirs_pub() {
        Ok(d) => d,
        Err(_) if cfg!(windows) => return die_now(json, "bad_machine", "machine.yaml 的 sources 有空的一行".as_bytes()),
        Err(_) => return crate::task_w::fallback("push-odd"), // (before a word, auto.log's too)
    };
    let quiet = std::env::var_os("QUIET").is_some_and(|v| !v.is_empty());
    let pst = k.conf.join("push");
    let log = bg.then(|| pst.join("auto.log"));
    let to_log = |l: &[u8]| -> bool {
        let Some(f) = &log else { return false };
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(f).and_then(|mut o| o.write_all(l));
        true
    };
    let say = |m: &[u8]| {
        if quiet {
            return;
        }
        let l = cat(&[m, b"\n"]);
        if to_log(&l) {
            return;
        }
        if json {
            let _ = std::io::stderr().lock().write_all(&l);
        } else {
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(&l).and_then(|_| o.flush());
        }
    };
    let out = |m: &[u8]| {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(m).and_then(|_| o.flush());
    };
    // kit.ps1's Warn and Die: to the log when there is one
    let warn = |e: &[u8]| {
        if !to_log(e) {
            let _ = std::io::stderr().lock().write_all(e);
        }
    };
    let die = |code: &str, m: &[u8]| -> i32 {
        if !to_log(&cat(&[b"kit: ", m, b"\n"])) {
            return die_now(json, code, m);
        }
        if json {
            out(&cat(&[b"{\"error\": {\"code\": ", &crate::sh::json_s(code.as_bytes()), b", \"message\": ", &crate::sh::json_s(m), b"}}\n"]));
        }
        1
    };
    if let Some(f) = &log {
        let _ = std::fs::create_dir_all(&pst);
        if std::fs::metadata(f).is_ok_and(|m| m.len() > 100000) {
            let _ = std::fs::rename(f, pst.join("auto.log.old"));
        }
        say(format!("== {}", crate::sh::date(&["+%Y-%m-%d %H:%M:%S"]).unwrap_or_default()).as_bytes());
    }
    let stamp = pst.join("auto.stamp");
    if !force && in_10min(&stamp, k.now) {
        say("kit push --auto：10 分鐘內跑過了，這次不跑（加 --force 就跑）".as_bytes());
        if json {
            out(b"{\"throttled\": true, \"sources\": []}\n");
        }
        return 0;
    }
    if !k.conf.join("machine.yaml").is_file() {
        return die("not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
    }
    if std::fs::create_dir_all(&pst).and_then(|_| std::fs::write(&stamp, b"")).is_err() {
        return die("error", &cat(&["寫不進 ".as_bytes(), pst.as_os_str().as_encoded_bytes()]));
    }
    warn(&ck.err);
    let td = crate::os::mktemp_d("kit-auto"); // none: kit push is not run, said as it not answering
    let tmp = td.clone().unwrap_or_default().join("o");
    let mut a = B::new();
    let jn = |s: &[u8]| if s.is_empty() { b"null".to_vec() } else { crate::sh::json_s(s) };
    let unq = |s: B| -> B {
        // json_get … | sed 's/^"//; s/"$//' (a line at a time)
        let v: Vec<B> = s.split(|&c| c == b'\n').map(|l| { let l = l.strip_prefix(b"\"").unwrap_or(l); l.strip_suffix(b"\"").unwrap_or(l).to_vec() }).collect();
        v.join(&b'\n')
    };
    for d in dirs {
        if d.is_empty() {
            continue;
        }
        let top = git(&d, &["-C", ".", "rev-parse", "--show-toplevel"]).filter(|o| o.status.success()).map(|o| { let mut v = o.stdout; while v.last() == Some(&b'\n') { v.pop(); } v });
        // (Windows: git's top with / against the folder's \: kit.ps1's, a top and no prefix)
        let top_ok = if cfg!(windows) { top.is_some_and(|t| !t.is_empty()) && git(&d, &["rev-parse", "--show-prefix"]).is_some_and(|o| o.stdout.trim_ascii().is_empty()) } else { top.as_deref() == Some(&d[..]) };
        if !top_ok {
            continue;
        }
        let files = send_files(&d);
        if files.is_empty() {
            continue;
        }
        let n = d.rsplit(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).next().unwrap_or(&d).to_vec();
        let (mut why, mut res, mut pr) = (B::new(), "skipped", B::new());
        let dp = PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(&d) });
        let fresh = files.iter().find(|f| {
            let p = dp.join(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(f) });
            p.exists() && in_10min(&p, k.now)
        });
        let pj = pst.join(format!("{}.json", String::from_utf8_lossy(&n)));
        if let Some(f) = fresh {
            why = cat(&[f, " 10 分鐘內改過，可能還有人在改".as_bytes()]);
        } else if pj.is_file() && push_live(&std::fs::read(&pj).unwrap_or_default(), None) {
            why = "已經在送了".as_bytes().to_vec();
        } else if k.conf.join("notes/pending").join(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(&cat(&[b"allow-", &n])) }).is_file() {
            why = cat(&["等站長放行檔案（kit pending 的 allow-".as_bytes(), &n, "）".as_bytes()]);
        } else {
            let o = td.as_ref().and_then(|_| std::fs::File::create(&tmp).ok()).and_then(|f| {
                let mut c = std::process::Command::new(&sh);
                if cfg!(windows) {
                    c.env_remove("KIT_RS_PID").stderr(std::process::Stdio::null());
                }
                c.args(["push", "--to"]).arg(&dp).arg("--json").env_remove("KIT_RS_SH").stdin(std::process::Stdio::null()).stdout(f).status().ok()
            });
            let _ = o;
            let t = td.as_ref().and_then(|_| std::fs::read(&tmp).ok()).unwrap_or_default();
            let g = |key: &[u8]| -> B { unq(json_get(&t, key).flatten().unwrap_or_default()) };
            let (code, msg) = (g(b"error.code"), g(b"error.message"));
            if t.is_empty() {
                res = "failed";
                why = "kit push 沒有回答".as_bytes().to_vec();
            } else if !code.is_empty() {
                why = msg.clone();
                if !(code == b"check_failed" || (code == b"push_failed" && msg.starts_with("commit 失敗".as_bytes()))) {
                    res = "failed";
                }
            } else if json_get(&t, b"sent").flatten().as_deref() == Some(b"true") {
                res = "sent";
                pr = g(b"pr_url");
                if pr == b"null" {
                    pr.clear();
                }
            } else {
                why = "沒有要送的".as_bytes().to_vec();
            }
        }
        match res {
            "sent" => say(&cat(&[&n, "：送出了".as_bytes(), &if pr.is_empty() { B::new() } else { cat(&["（PR：".as_bytes(), &pr, "）".as_bytes()]) }])),
            "skipped" => say(&cat(&[&n, "：沒送（".as_bytes(), &why, "）".as_bytes()])),
            _ => say(&cat(&[&n, "：送出失敗（".as_bytes(), &why, "）".as_bytes()])),
        }
        a.extend_from_slice(&cat(&[if a.is_empty() { b"" } else { b", " }, b"{\"source\": ", &crate::sh::json_s(&n), b", \"result\": \"", res.as_bytes(), b"\", \"why\": ", &jn(&why), b", \"pr_url\": ", &jn(&pr), b"}"]));
    }
    if let Some(d) = td {
        let _ = std::fs::remove_dir_all(d);
    }
    if a.is_empty() && !json {
        say("kit push --auto：沒有要送的".as_bytes());
    }
    if json {
        out(&cat(&[b"{\"throttled\": false, \"sources\": [", &a, b"]}\n"]));
    }
    0
}

#[cfg(test)]
mod t {
    #[test]
    fn get_like_json_awk() {
        let d = b"{\"a\": \"x\\\"y\", \"done\": false, \"r\": {\"b\": 1}, \"done\": true}\n";
        assert_eq!(super::json_get(d, b"a"), Some(Some(b"\"x\\\"y\"".to_vec())));
        assert_eq!(super::json_get(d, b"done"), Some(Some(b"false".to_vec())));
        assert_eq!(super::json_get(d, b"r"), Some(None));
        assert_eq!(super::json_get(d, b"zz"), None);
        assert_eq!(super::json_get(b"{\"a\": 1,}", b"a"), None);
        assert_eq!(super::json_get(b"", b"a"), None);
    }
}
