//! kit's less often run commands in Rust (#291), each the same bytes as unix/kit's cmd_*: kit compact, kit ci-template,
//! kit usage, kit decisions verify, kit place's words. unix/kit hands them over at its top (decisions verify: rs_own too): what it
//! prints, its errors too, go straight out.
//! Exit 3 (unix/kit does it, before anything is written or said): what bash would do in ways kit-rs does not copy
//! byte for byte (the shell's own error words, awk comparing two numbers, find's rounding of days), each a [code] of
//! tests/rs-todo.txt.

use crate::awk;
use crate::sh::*;
use crate::task_w::fallback;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::{Command, Stdio};

fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn conf() -> PathBuf {
    match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => home().join(".config/agentkit"),
    }
}
fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}
fn now() -> i64 {
    Sh::new(conf()).now()
}
/// the clock itself (find's -mtime, -mmin: not the tests' KIT_RS_NOW)
fn clock() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
/// die (die_c CODE): "kit: MSG" on stderr; with --json the same on stdout as {"error": ...}; exit 1
fn die(json: bool, code: &str, m: &str) -> i32 {
    put(true, &cat(&[b"kit: ", m.as_bytes(), b"\n"]));
    if json {
        put(false, &cat(&[b"{\"error\": {\"code\": ", &json_s(code.as_bytes()), b", \"message\": ", &json_s(m.as_bytes()), b"}}\n"]));
    }
    1
}
fn say(m: &[u8]) {
    if env("QUIET").is_empty() {
        put(false, &cat(&[m, b"\n"]));
    }
}

pub fn main(a: &[B]) -> i32 {
    match a[0].as_slice() {
        b"compact" => compact(&a[1..]),
        b"ci-template" => ci_template(&a[1..]),
        b"usage" => usage(&a[1..]),
        b"decisions" => decisions(&a[1..]),
        // kit place went in 0.18.0: its words (--json anywhere: json_mode, the error on stdout too)
        b"place" => die(a.iter().any(|x| x == b"--json"), "error", "kit place 拿掉了（0.18.0）：開 agent 用  kit open <工具> --agent <名字>；放過的資料夾 kit sync 時變成普通資料夾，東西都留著"),
        _ => fallback("read-usage"),
    }
}

/// kit compact ADDRESS queued|sent|done|clear : compact.tsv, the marks of the last 30 minutes, this one's replaced
fn compact(a: &[B]) -> i32 {
    let use_ = "用法：kit compact <位址> queued|sent|done|clear";
    if a.len() != 2 || a[0].is_empty() || a[0].iter().any(|c| b" \t\n\x0b\x0c\r\"\\".contains(c)) {
        return die(false, "usage", use_);
    }
    if !matches!(a[1].as_slice(), b"queued" | b"sent" | b"done" | b"clear") {
        return die(false, "usage", use_);
    }
    // past ASCII: [[:space:]] is the locale's; a number to awk ($1 != a compares numbers then): bash
    let ad = &a[0];
    let d = if matches!(ad[0], b'+' | b'-') { &ad[1..] } else { &ad[..] };
    let low = d.to_ascii_lowercase();
    if !ad.is_ascii() || d.first().is_some_and(|c| c.is_ascii_digit() || *c == b'.') || low.starts_with(b"inf") || low.starts_with(b"nan") {
        return fallback("compact-odd");
    }
    let c = conf();
    if std::fs::create_dir_all(&c).is_err() {
        return fallback("compact-odd");
    }
    let f = c.join("compact.tsv");
    let old = match std::fs::metadata(&f) {
        Ok(m) if m.is_file() => match std::fs::read(&f) {
            Ok(d) => d,
            Err(_) => return fallback("compact-odd"),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        _ => return fallback("compact-odd"),
    };
    let n = now();
    let mut o = B::new();
    for l in lines(&old) {
        let fs: Vec<&[u8]> = if l.is_empty() { Vec::new() } else { l.split(|&b| b == b'\t').collect() };
        if fs.len() < 3 || fs[0] == ad.as_slice() {
            continue;
        }
        if fs[2].iter().any(|c| b"xXiInN".contains(c)) {
            return fallback("compact-odd"); // (awk's atof: hex, inf, nan in some awks)
        }
        if n as f64 - awk::num(fs[2]) <= 1800.0 {
            o.extend_from_slice(l);
            o.push(b'\n');
        }
    }
    if a[1] != b"clear" {
        o.extend_from_slice(&cat(&[ad, b"\t", &a[1], b"\t", n.to_string().as_bytes(), b"\n"]));
    }
    let tmp = c.join(format!("compact.tsv.{}", std::process::id()));
    if std::fs::write(&tmp, &o).is_err() || std::fs::rename(&tmp, &f).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return fallback("compact-odd");
    }
    0
}

/// where unix/kit is (KIT_LIB from it; else this program's folder, where install.sh puts it)
fn kit_lib() -> PathBuf {
    match std::env::var_os("KIT_LIB").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default(),
    }
}

/// kit ci-template [FILE] : the Gitea Actions workflow, printed or copied to FILE (cp: a new file only here)
fn ci_template(a: &[B]) -> i32 {
    let l = kit_lib();
    for f in [l.join("templates/gitea-kit-check.yaml"), l.join("../templates/gitea-kit-check.yaml")] {
        if !f.metadata().is_ok_and(|m| m.is_file()) {
            continue;
        }
        let Ok(d) = std::fs::read(&f) else { return fallback("ci-template-odd") };
        let to = a.first().filter(|x| !x.is_empty());
        let Some(to) = to else {
            put(false, &d);
            return 0;
        };
        if to[0] == b'-' {
            return fallback("ci-template-odd"); // (dirname, cp: an option)
        }
        // mkdir -p "$(dirname FILE)" && cp: a FILE there already (cp over it, into a folder), or one cp can't make: bash
        let t = p(to);
        if std::fs::symlink_metadata(&t).is_ok() {
            return fallback("ci-template-odd");
        }
        let dir = dirname(to);
        if std::fs::create_dir_all(p(&dir)).is_err() {
            return fallback("ci-template-odd");
        }
        use std::io::Write;
        use crate::os::{OpenOptionsExt, PermissionsExt};
        let mode = f.metadata().map(|m| m.permissions().mode() & 0o777).unwrap_or(0o644);
        let Ok(mut w) = std::fs::OpenOptions::new().write(true).create_new(true).mode(mode).open(&t) else { return fallback("ci-template-odd") };
        if w.write_all(&d).is_err() {
            drop(w);
            let _ = std::fs::remove_file(&t);
            return fallback("ci-template-odd");
        }
        say(&cat(&["已寫到 ".as_bytes(), to]));
        return 0;
    }
    die(false, "error", "找不到範本 gitea-kit-check.yaml（請重跑 unix/install.sh）")
}

/// dirname X (POSIX): "." with no slash, the slashes at the end not counted
fn dirname(x: &[u8]) -> B {
    let mut s = x;
    while s.len() > 1 && s.ends_with(b"/") {
        s = &s[..s.len() - 1];
    }
    let Some(i) = s.iter().rposition(|&c| c == b'/') else { return b".".to_vec() };
    let mut d = &s[..i];
    while d.len() > 1 && d.ends_with(b"/") {
        d = &d[..d.len() - 1];
    }
    if d.is_empty() {
        b"/".to_vec()
    } else {
        d.to_vec()
    }
}

/// head -n 1 FILE, as $(...) keeps it ([ -f ] first); None: not a file. Err: bytes bash would not keep as they are (NUL)
fn first_line(f: &Path) -> Result<Option<B>, ()> {
    if !f.metadata().is_ok_and(|m| m.is_file()) {
        return Ok(None);
    }
    let d = std::fs::read(f).map_err(|_| ())?;
    let mut l = match d.iter().position(|&c| c == b'\n') {
        Some(i) => d[..i].to_vec(),
        None => d,
    };
    if l.contains(&0) {
        return Err(());
    }
    while l.last() == Some(&b'\n') {
        l.pop();
    }
    Ok(Some(l))
}
fn braces(c: Option<B>) -> B {
    match c {
        Some(c) if c.len() >= 2 && c[0] == b'{' && c.ends_with(b"}") => c,
        _ => b"null".to_vec(),
    }
}

/// kit usage : {"claude": the statusline's numbers, "codex": the newest session's rate_limits, "omp": what omp said}
fn usage(a: &[B]) -> i32 {
    if !(a.is_empty() || (a.len() == 1 && a[0] == b"--json")) {
        return die(false, "error", "用法：kit usage");
    }
    let ctx = conf().join("ctx");
    let Ok(c) = first_line(&ctx.join("claude-usage.json")) else { return fallback("usage-odd") };
    let c = braces(c);
    let codex = std::env::var_os("CODEX_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".codex"));
    let x = match newest_rollout(&codex.join("sessions"), clock()) {
        Err(()) => return fallback("usage-odd"),
        Ok(None) => B::new(),
        Ok(Some(f)) => match codex_usage(&f) {
            Some(x) => x,
            None => return fallback("usage-odd"),
        },
    };
    let omp_dir = std::env::var_os("PI_CODING_AGENT_DIR").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".omp/agent"));
    let mut o = None;
    if omp_dir.is_dir() || home().join(".omp").is_dir() || in_path("omp").is_some() {
        let f = ctx.join("omp-usage.json");
        // asked again in the background when 5 minutes old (find -mmin +5: rounded differently here and there): bash
        let age = f.metadata().ok().and_then(|m| m.modified().ok()).map(|t| match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => clock() - d.as_secs() as i64,
            Err(_) => 0,
        });
        let link = std::fs::symlink_metadata(&f).is_ok_and(|m| m.file_type().is_symlink());
        if !f.is_file() || link || age.is_none_or(|s| s >= 240) {
            return fallback("usage-odd");
        }
        match first_line(&f) {
            Ok(v) => o = v,
            Err(()) => return fallback("usage-odd"),
        }
    }
    let o = braces(o);
    let x = if x.is_empty() { b"null".to_vec() } else { x };
    put(false, &cat(&[b"{\"claude\": ", &c, b", \"codex\": ", &x, b", \"omp\": ", &o, b"}\n"]));
    0
}

/// newest_files DIR 'rollout-*.jsonl' | head -n 1 : the newest of the last 7 days. Err: one near the 7 days (find rounds
/// them differently on macOS and Linux), two newest at the same time (ls -t), too many for one ls (xargs): bash
fn newest_rollout(d: &Path, now: i64) -> Result<Option<PathBuf>, ()> {
    if !d.is_dir() {
        return Ok(None);
    }
    if std::fs::symlink_metadata(d).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(()); // (find -P: the link itself)
    }
    let mut all: Vec<(i64, u32, PathBuf)> = Vec::new();
    let mut st = vec![d.to_path_buf()];
    let mut bytes = 0usize;
    while let Some(x) = st.pop() {
        let Ok(r) = std::fs::read_dir(&x) else { continue };
        for e in r.flatten() {
            let p = e.path();
            let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
            if m.is_dir() {
                st.push(p);
                continue;
            }
            let n = e.file_name().into_encoded_bytes();
            if !m.is_file() || n.len() < 14 || !n.starts_with(b"rollout-") || !n.ends_with(b".jsonl") {
                continue;
            }
            use crate::os::MetadataExt;
            bytes += p.as_os_str().len() + 1;
            all.push((m.mtime(), m.mtime_nsec() as u32, p));
        }
    }
    all.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    let Some(top) = all.first() else { return Ok(None) };
    let age = now - top.0;
    if age >= 7 * 86400 + 60 {
        return Ok(None);
    }
    if age >= 6 * 86400 - 60 || bytes > 65536 || all.get(1).is_some_and(|s| s.0 == top.0) || top.2.as_os_str().as_encoded_bytes().contains(&b'\n') {
        return Err(());
    }
    Ok(Some(top.2.clone()))
}

/// ctx_scan FILE "$CODEX_USAGE_AWK" 1048576 : the last line (of the last MiB) with rate_limits and used_percent, its
/// primary and secondary windows. Empty: none; None: bytes awks differ on (NUL), a number awk would print another way.
fn codex_usage(f: &Path) -> Option<B> {
    use std::io::{Read, Seek, SeekFrom};
    let mut h = std::fs::File::open(f).ok()?;
    let size = h.metadata().ok()?.len();
    let n = 1048576u64;
    if size > n {
        h.seek(SeekFrom::Start(size - n)).ok()?;
    }
    let mut d = Vec::new();
    h.read_to_end(&mut d).ok()?;
    if d.contains(&0) {
        return None;
    }
    let l = lines(&d).filter(|l| awk::index(l, b"\"rate_limits\"") > 0 && awk::index(l, b"\"used_percent\"") > 0).last();
    let Some(l) = l else { return Some(B::new()) };
    let r = &l[awk::index(l, b"\"rate_limits\"") - 1..];
    let mut out = B::new();
    for w in ["primary", "secondary"] {
        let k = format!("\"{w}\":{{");
        let pi = awk::index(r, k.as_bytes());
        if pi == 0 {
            continue;
        }
        let mut o = &r[pi - 1 + k.len()..];
        if let Some(j) = o.iter().position(|&c| c == b'}') {
            o = &o[..j];
        }
        let Some(pc) = after(o, b"\"used_percent\":", |c| c.is_ascii_digit() || c == b'.') else { continue };
        if pc.len() > 12 {
            return None;
        }
        let pc = (awk::num(pc) + 0.5).trunc() as i64;
        let mi = after(o, b"\"window_minutes\":", |c| c.is_ascii_digit()).map_or(b"null".to_vec(), |v| v.to_vec());
        let t = after(o, b"\"resets_at\":", |c| c.is_ascii_digit()).map_or(b"null".to_vec(), |v| cat(&[v, b"000"]));
        if !out.is_empty() {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(&cat(&[b"{\"id\": \"", w.as_bytes(), b"\", \"pct\": ", pc.to_string().as_bytes(), b", \"minutes\": ", &mi, b", \"resets_at\": ", &t, b"}"]));
    }
    if out.is_empty() {
        return Some(B::new());
    }
    Some(cat(&[b"{\"at\": null, \"windows\": [", &out, b"]}"]))
}
/// match(s, /KEY[chars]+/): the first KEY followed by at least one of them, those (leftmost, longest)
fn after<'a>(s: &'a [u8], key: &[u8], ok: impl Fn(u8) -> bool) -> Option<&'a [u8]> {
    let mut i = 0;
    while let Some(p) = index_of(&s[i..], key) {
        let v = &s[i + p + key.len()..];
        let e = v.iter().position(|&c| !ok(c)).unwrap_or(v.len());
        if e > 0 {
            return Some(&v[..e]);
        }
        i += p + 1;
    }
    None
}

/// note_ago EPOCH
fn ago(now: i64, t: i64) -> String {
    let d = now.wrapping_sub(t);
    if d < 60 {
        "剛剛".into()
    } else if d < 3600 {
        format!("{} 分鐘前", d / 60)
    } else if d < 86400 {
        format!("{} 小時前", d / 3600)
    } else {
        format!("{} 天前", d / 86400)
    }
}

/// kit decisions verify [--pub B64|@FILE] [--json] : each signed answer in decisions.log checked with herdr-sign, else openssl
fn decisions(a: &[B]) -> i32 {
    let use_ = "用法：kit decisions verify [--pub <公鑰 base64|@檔案>] [--json]";
    if a.first().map(|x| x.as_slice()) != Some(b"verify") {
        return die(false, "usage", use_);
    }
    let a = &a[1..];
    let json = a.iter().any(|x| x == b"--json");
    let mut pub_ = B::new();
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--json" => i += 1,
            b"--pub" if i + 1 < a.len() => {
                pub_ = a[i + 1].clone();
                i += 2;
            }
            _ => return die(json, "usage", use_),
        }
    }
    let pinned_f = "/etc/herdr/decision-sign.pub";
    let here_f = home().join(".config").join("herdr-app").join("sign").join("pub.txt"); // (Windows: kit.ps1's Join-Path, \ between)
    let mut pinned = false;
    let mut warn = B::new(); // (said after kit-rs knows it does not leave it to bash)
    if pub_.is_empty() {
        if !cfg!(windows) && Path::new(pinned_f).is_file() {
            pub_ = cat(&[b"@", pinned_f.as_bytes()]);
            pinned = true;
        } else if here_f.is_file() {
            pub_ = cat(&[b"@", &pb(&here_f)]);
            warn = cat(&["kit: 用的是這台的 ".as_bytes(), &pb(&here_f), "：沒有釘住（agent 改得到），只能當參考；要算數用伺服器上 root 釘住的 ".as_bytes(), pinned_f.as_bytes(), " 驗\n".as_bytes()]);
        } else {
            return die(json, "no-pub", &format!("沒有公鑰：給 --pub，或在釘了公鑰的伺服器上驗（{pinned_f}）"));
        }
    }
    if let Some(f) = pub_.strip_prefix(b"@") {
        let fp = p(f);
        let Ok(mut h) = std::fs::File::open(&fp) else {
            put(true, &warn);
            return die(json, "not_found", &format!("讀不到 {}", s(f)));
        };
        let mut d = Vec::new();
        use std::io::Read;
        if !fp.is_file() || h.read_to_end(&mut d).is_err() {
            if cfg!(windows) {
                put(true, &warn);
                return die(json, "not_found", &format!("讀不到 {}", s(f)));
            }
            return fallback("decisions-odd");
        }
        d.retain(|&c| c != b' ' && c != b'\r');
        pub_ = d;
    }
    if !cfg!(windows) && (pub_.contains(&0) || pub_.iter().any(|c| b"*?[".contains(c))) {
        return fallback("decisions-odd"); // (bash drops NUL; a glob in for k in $pub; Windows: kit.ps1's key check says no)
    }
    let log = conf().join("decisions.log");
    let mut rows: Vec<Vec<B>> = Vec::new();
    if log.is_file() {
        let Ok(d) = std::fs::read(&log) else {
            if cfg!(windows) {
                return die(json, "not_found", &format!("讀不到 {}", s(&pb(&log))));
            }
            return fallback("decisions-odd");
        };
        if d.contains(&0) && !cfg!(windows) {
            return fallback("decisions-odd");
        }
        for l in lines(&d) {
            let f: Vec<&[u8]> = if l.is_empty() { Vec::new() } else { l.split(|&c| c == b'\t').collect() };
            if f.len() < 8 || f[7].is_empty() {
                continue;
            }
            let r: Vec<B> = l.split(|&c| c == b'\t' || (c == 0x1f && !cfg!(windows))).map(|x| x.to_vec()).collect();
            if r[0].is_empty() {
                continue;
            }
            // note_ago's $(( )): a time that is not digits (a name) or a 0 then 8 or 9 (not octal) is bash's
            if cfg!(windows) && !digits(&r[0]) {
                return die(json, "error", &format!("decisions.log 有一行的時間看不懂：{}", s(&r[0])));
            }
            if !digits(&r[0]) || (r[0].len() > 1 && r[0][0] == b'0' && r[0].iter().any(|&c| c > b'7') && !cfg!(windows)) {
                return fallback("decisions-odd");
            }
            rows.push(r);
        }
    }
    put(true, &warn);
    // (Windows: kit.ps1's, a key a line)
    let keys: Vec<&[u8]> = pub_.split(|&c| if cfg!(windows) { c == b'\n' } else { matches!(c, b' ' | b'\t' | b'\n') }).filter(|k| !k.is_empty()).collect();
    let bad_key = "公鑰的格式不對（要 herdr-sign pub 印的 base64，一行一把）";
    for k in &keys {
        if !(k.len() == 88 && k[0] == b'B' && k.iter().all(|&c| c.is_ascii_alphanumeric() || b"+/=".contains(&c))) {
            return die(json, "usage", bad_key);
        }
    }
    if pub_.iter().all(|&c| c == b'\n') {
        return die(json, "usage", bad_key); // (no line but empty ones; " " alone: no key, each one bad)
    }
    let nov = if cfg!(windows) { "這台不能驗（這個 PowerShell 沒有 ECDsa）" } else { "這台不能驗（沒有 herdr-sign，也沒有 openssl）" };
    if !cfg!(windows) && in_path("herdr-sign").is_none() && in_path("openssl").is_none() {
        return die(json, "no-verifier", nov);
    }
    let now = now();
    let (mut n, mut ok) = (0, 0);
    let (mut bad, mut js) = (B::new(), B::new());
    let g = |r: &Vec<B>, i: usize| r.get(i).cloned().unwrap_or_default();
    for r in &rows {
        n += 1;
        let (t, id, q, an, h, tk, sg) = (g(r, 0), g(r, 1), g(r, 2), g(r, 3), g(r, 4), g(r, 7), g(r, 8));
        let why = if sg.is_empty() {
            "missing"
        } else {
            let msg = cat(&[b"herdr-decision-v1\n", &id, b"\n", &tk, b"\n", &q, b"\n", &an, b"\n", &t, b"\n", &h]);
            let mut res = 1;
            for k in &keys {
                res = dec_check(&msg, &sg, k);
                if res != 1 {
                    break;
                }
            }
            if res == 2 {
                return die(json, "no-verifier", nov);
            }
            if res == 0 {
                ok += 1;
                continue;
            }
            "bad"
        };
        // $(( N )): a 0 first octal, past 64 bits wrapped (bash's own arithmetic); json_uint: the digits, the 0s first off
        let base = if t.len() > 1 && t[0] == b'0' && !cfg!(windows) { 8 } else { 10 }; // (Windows: kit.ps1's [long], decimal)
        let at = t.iter().fold(0i64, |a, &c| a.wrapping_mul(base).wrapping_add((c - b'0') as i64));
        let ju = &t[t.iter().position(|&c| c != b'0').unwrap_or(t.len() - 1)..];
        bad.extend_from_slice(&cat(&[(if why == "bad" { "簽章不對" } else { "沒有簽章" }).as_bytes(), "：".as_bytes(), &id, "（".as_bytes(), ago(now, at).as_bytes(), "，".as_bytes(), &h, "）".as_bytes(), &q, " → ".as_bytes(), &an, b"\n"]));
        if !js.is_empty() {
            js.extend_from_slice(b", ");
        }
        js.extend_from_slice(&cat(&[b"{\"id\": ", &json_s(&id), b", \"at\": ", ju, b"000, \"host\": ", &json_s(&h), b", \"question\": ", &json_s(&q), b", \"answer\": ", &json_s(&an), b", \"why\": \"", why.as_bytes(), b"\"}"]));
    }
    if json {
        put(false, format!("{{\"pinned\": {pinned}, \"checked\": {n}, \"ok\": {ok}, \"bad\": [{}]}}\n", s(&js)).as_bytes());
    } else {
        put(false, &bad);
        if n == 0 {
            put(false, "（decisions.log 裡沒有要簽的決定）\n".as_bytes());
        } else {
            let more = if ok == n { String::new() } else { format!("，不對或沒簽 {} 筆", n - ok) };
            put(false, format!("簽過的決定 {n} 筆：對 {ok} 筆{more}\n").as_bytes());
        }
    }
    if ok == n {
        0
    } else {
        1
    }
}

/// run C ARGS with IN on stdin: its stdout (None: it could not start); its exit status
#[cfg(unix)]
fn pipe(c: &str, args: &[&[u8]], input: &[u8]) -> (Option<B>, bool) {
    use std::io::Write;
    use crate::os::OsStrExt;
    let a: Vec<&std::ffi::OsStr> = args.iter().map(|x| std::ffi::OsStr::from_bytes(x)).collect();
    let Ok(mut ch) = Command::new(c).args(&a).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return (None, false) };
    let mut i = ch.stdin.take();
    let inp = input.to_vec();
    let w = std::thread::spawn(move || {
        if let Some(i) = i.as_mut() {
            let _ = i.write_all(&inp);
        }
    });
    let o = ch.wait_with_output();
    let _ = w.join();
    match o {
        Ok(o) => (Some(o.stdout), o.status.success()),
        Err(_) => (None, false),
    }
}

#[cfg_attr(unix, allow(dead_code))]
/// base64 as .NET's FromBase64String takes it (blanks skipped, = only at the end, a whole number of 4s); None: it throws
fn unb64(x: &[u8]) -> Option<B> {
    let v = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let t: B = x.iter().copied().filter(|c| !matches!(c, b' ' | b'\t' | b'\r' | b'\n')).collect();
    let pad = t.iter().rev().take_while(|&&c| c == b'=').count();
    if t.len() % 4 != 0 || pad > 2 {
        return None;
    }
    let mut o = B::new();
    for (k, q) in t.chunks(4).enumerate() {
        let last = k == t.len() / 4 - 1;
        let n = if last { 4 - pad } else { 4 };
        let mut acc = 0u32;
        for (i, &c) in q.iter().enumerate() {
            acc = acc << 6 | if i < n { v(c)? } else { 0 };
        }
        let b = acc.to_be_bytes();
        o.extend_from_slice(&b[1..n]);
    }
    Some(o)
}
/// kit.ps1's Dec-Check on Windows: the DER signature as r and s (32 bytes each), .NET's ECDsa there (CNG here)
#[cfg(windows)]
fn dec_check_win(msg: &[u8], sig: &[u8], key: &[u8]) -> i32 {
    let (Some(p), Some(d)) = (unb64(key), unb64(sig)) else { return 1 };
    if p.len() != 65 || p[0] != 4 {
        return 1;
    }
    let mut rs = [0u8; 64];
    let mut i = 2;
    if d.len() < 8 || d[0] != 0x30 || d[1] as usize != d.len() - 2 {
        return 1;
    }
    for k in 0..2 {
        if i + 2 > d.len() || d[i] != 2 {
            return 1;
        }
        let mut n = d[i + 1] as usize;
        let mut s = i + 2;
        i = s + n;
        if n < 1 || i > d.len() {
            return 1;
        }
        while n > 32 && d[s] == 0 {
            s += 1;
            n -= 1;
        }
        if n > 32 {
            return 1;
        }
        rs[k * 32 + 32 - n..k * 32 + 32].copy_from_slice(&d[s..s + n]);
    }
    if i != d.len() {
        return 1;
    }
    match crate::os::p256_verify(&p, &crate::sha::sha256(msg), &rs) {
        Some(true) => 0,
        Some(false) => 1,
        None => 2,
    }
}
/// dec_check MSG SIG PUB : 0 good, 1 not, 2 nothing here to check it with (Windows: kit.ps1's)
fn dec_check(msg: &[u8], sig: &[u8], key: &[u8]) -> i32 {
    #[cfg(windows)]
    {
        dec_check_win(msg, sig, key)
    }
    #[cfg(unix)]
    {
        dec_check_unix(msg, sig, key)
    }
}
/// (as unix/kit: herdr-sign, else openssl)
#[cfg(unix)]
fn dec_check_unix(msg: &[u8], sig: &[u8], key: &[u8]) -> i32 {
    if in_path("herdr-sign").is_some() {
        let (_, ok) = pipe("herdr-sign", &[b"verify", b"--pub", key, b"--sig", sig], msg);
        return if ok { 0 } else { 1 };
    }
    if in_path("openssl").is_none() {
        return 2;
    }
    let tmp = crate::os::tmp();
    let Some(d) = (0..100).find_map(|i| {
        let d = tmp.join(format!("kit-sig.{}{}{}", std::process::id(), now() % 100000, i));
        use crate::os::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(&d).ok().map(|_| d)
    }) else {
        return 2;
    };
    // the public key as openssl reads it: P-256's SubjectPublicKeyInfo header (26 bytes of DER) and the 65-byte point
    let mut der = b"\x30\x59\x30\x13\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07\x03\x42\x00".to_vec();
    der.extend_from_slice(&pipe("openssl", &[b"base64", b"-d", b"-A"], &cat(&[key, b"\n"])).0.unwrap_or_default());
    let pem = cat(&[b"-----BEGIN PUBLIC KEY-----\n", &pipe("openssl", &[b"base64"], &der).0.unwrap_or_default(), b"-----END PUBLIC KEY-----\n"]);
    let sg = pipe("openssl", &[b"base64", b"-d", b"-A"], &cat(&[sig, b"\n"])).0.unwrap_or_default();
    let (pp, sp, mp) = (d.join("pem"), d.join("sig"), d.join("msg"));
    let _ = std::fs::write(d.join("der"), &der);
    let _ = std::fs::write(&pp, &pem);
    let _ = std::fs::write(&sp, &sg);
    let _ = std::fs::write(&mp, msg);
    let r = Command::new("openssl")
        .args(["dgst", "-sha256", "-verify"])
        .arg(&pp)
        .arg("-signature")
        .arg(&sp)
        .arg(&mp)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let _ = std::fs::remove_dir_all(&d);
    if r {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn small() {
        assert_eq!(unb64(b"TWFu"), Some(b"Man".to_vec()));
        assert_eq!(unb64(b"TWE=\r\n"), Some(b"Ma".to_vec()));
        assert_eq!(unb64(b"TQ=="), Some(b"M".to_vec()));
        assert_eq!(unb64(b""), Some(Vec::new()));
        assert!(unb64(b"TQ=").is_none() && unb64(b"T=Q=").is_none() && unb64(b"TQ===").is_none() && unb64(b"T*Q=").is_none());
        assert_eq!(dirname(b"a/b/c"), b"a/b");
        assert_eq!(dirname(b"c"), b".");
        assert_eq!(dirname(b"/c"), b"/");
        assert_eq!(dirname(b"a//b/"), b"a");
        assert_eq!(after(b"x\"k\":.\"k\":12,", b"\"k\":", |c| c.is_ascii_digit()), Some(&b"12"[..]));
        assert_eq!(after(b"\"k\":x", b"\"k\":", |c| c.is_ascii_digit()), None);
        assert_eq!(ago(1000, 1000 - 7200), "2 小時前");
    }
}
