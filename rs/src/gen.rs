//! kit describe, kit new, kit tools (#291): the bytes, files and exit codes of unix/kit's cmd_describe, cmd_new, cmd_tools
//! (their bash went, #357: what they cannot read is said, exit 1). Not done here (exit 3, nothing written or said yet): what
//! kit outdated leaves to unix/kit, new --config and tools on Windows (kit.ps1's), each a [code] of tests/rs-todo.txt.
#![cfg_attr(not(unix), allow(dead_code))]

use crate::check::{is_file, yaml, Ck};
use crate::items::item_path;
use crate::sh::{self, put, B};
use crate::task_w::fallback;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    sh::p(b)
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
/// $(…): the trailing new lines taken off
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
/// die: "kit: M" on stderr, exit 1 (no --json here)
fn die(m: &[u8]) -> i32 {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
    1
}
fn say(m: &[u8]) {
    if env("QUIET").is_empty() {
        put(false, &cat(&[m, b"\n"]));
    }
}
fn warn(m: &[u8]) {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
}
/// a word bash's for x in $(…) would split or glob
fn odd_word(x: &[u8]) -> bool {
    x.iter().any(|c| b" \t\n*?[".contains(c))
}
fn base(p: &[u8]) -> &[u8] {
    p.rsplit(|&c| c == b'/' || (cfg!(windows) && c == b'\\')).next().unwrap_or(p) // (Windows: Split-Path -Leaf, kit.ps1's)
}
/// Windows: the path as kit.ps1's Join-Path makes it (its / made \\); elsewhere as it is
fn win(p: &[u8]) -> B {
    p.iter().map(|&c| if cfg!(windows) && c == b'/' { b'\\' } else { c }).collect()
}

pub fn main(a: &[B]) -> i32 {
    match a[0].as_slice() {
        b"describe" => describe_main(&a[1..]),
        b"new" => new_main(&a[1..]),
        b"tools" => tools_main(&a[1..]),
        b"outdated" => outdated_main(&a[1..]),
        _ => 3,
    }
}

// ---------- kit describe ----------
const DESC_ZH: &[u8] = b"descriptions-zh.txt";

/// item_desc KIND FILE : the description (as $(item_desc …) has it); None: what bash reads in its own way
pub(crate) fn item_desc(k: &[u8], f: &[u8]) -> Option<B> {
    let d = std::fs::read(bp(f)).unwrap_or_default();
    match k {
        b"rule" => {
            // grep -m 1 '^# ' | sed 's/^# *//' | tr -d '\r'
            let Some(l) = sh::lines(&d).find(|l| l.starts_with(b"# ")) else { return Some(B::new()) };
            let l = &l[1..];
            let l = &l[l.iter().position(|&c| c != b' ').unwrap_or(l.len())..];
            Some(chomp(l.iter().copied().filter(|&c| c != b'\r').collect()))
        }
        b"skill" | b"agent" => {
            // fm_starts: the first line (CR taken out) is ---
            let first = d.split(|&c| c == b'\n').next().unwrap_or(b"");
            if d.is_empty() || first.iter().copied().filter(|&c| c != b'\r' && c != 0).collect::<B>() != b"---" {
                return Some(B::new());
            }
            let (fm, _) = yaml(f, &d, true);
            Some(fm_first(&fm, b"description"))
        }
        b"mcp" => {
            let (l, _) = yaml(f, &d, false);
            Some(fm_first(&l, b"description"))
        }
        b"plugin" => {
            // unjs "$(json_get FILE description | sed 's/^"//; s/"$//')"
            let g = crate::json::Doc::parse(&d).ok().and_then(|x| x.get(b"description", b"")).unwrap_or_default();
            let g = chomp(g);
            let mut o = B::new();
            for (i, l) in g.split(|&c| c == b'\n').enumerate() {
                if i > 0 {
                    o.push(b'\n');
                }
                let l = l.strip_prefix(b"\"").unwrap_or(l);
                let l = l.strip_suffix(b"\"").unwrap_or(l);
                let l = replace(l, b"\\\\", b"\\");
                let l = replace(&l, b"\\\"", b"\"");
                o.extend_from_slice(&replace(&l, b"\\/", b"/"));
            }
            Some(chomp(o))
        }
        _ => Some(B::new()),
    }
}
/// $(fm_val … K) cut at its first line: the first value of K or K[]
fn fm_first(l: &[B], k: &[u8]) -> B {
    let (a, b) = (cat(&[k, b"\t"]), cat(&[k, b"[]\t"]));
    l.iter()
        .find_map(|x| x.strip_prefix(&a[..]).or_else(|| x.strip_prefix(&b[..])))
        .map(|x| x.to_vec())
        .unwrap_or_default()
}
/// sed's s/A/B/g
fn replace(s: &[u8], a: &[u8], b: &[u8]) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(a) {
            o.extend_from_slice(b);
            i += a.len();
        } else {
            o.push(s[i]);
            i += 1;
        }
    }
    o
}
/// desc_hash : git hash-object's first 12 (none without git, as bash's)
fn desc_hash(t: &[u8]) -> B {
    use std::io::Write;
    let Ok(mut c) = Command::new("git").args(["hash-object", "--stdin"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
        return B::new();
    };
    if let Some(mut i) = c.stdin.take() {
        let _ = i.write_all(t);
    }
    let o = c.wait_with_output().map(|o| o.stdout).unwrap_or_default();
    chomp(o).into_iter().take(12).collect()
}
fn has_cjk(t: &[u8]) -> bool {
    t.iter().any(|&c| (0xe3..=0xe9).contains(&c))
}
/// desc_zh DIR KIND:NAME DESC : its Chinese, when written for this very description (empty: none)
fn desc_zh(d: &[u8], i: &[u8], t: &[u8]) -> B {
    if t.is_empty() {
        return B::new();
    }
    let Ok(data) = std::fs::read(bp(&cat(&[d, b"/", DESC_ZH]))) else { return B::new() };
    let key = cat(&[i, b"\t"]);
    let data: B = data.into_iter().filter(|&c| c != b'\r').collect();
    let Some(r) = data.split(|&c| c == b'\n').find_map(|l| l.strip_prefix(&key[..])) else { return B::new() };
    match r.iter().position(|&c| c == b'\t') {
        Some(p) if r[..p] == desc_hash(t)[..] => r[p + 1..].to_vec(),
        _ => B::new(),
    }
}

pub fn describe_main(a: &[B]) -> i32 {
    let mut ck = Ck::from_env();
    if a.len() == 1 && a[0] == b"--todo" {
        let av = match ck.available() {
            Ok(v) if ck.err.is_empty() => v,
            _ => return die(&ck.bad()),
        };
        let mut o = B::new();
        for i in &av {
            let c = i.iter().position(|&c| c == b':').unwrap_or(0);
            let (k, n) = (&i[..c], &i[c + 1..]);
            let Ok(Some(p)) = ck.find_item(k, n) else { continue };
            let t = item_desc(k, &p).unwrap_or_default();
            if t.is_empty() || has_cjk(&t) {
                continue;
            }
            let rel = item_path(b"", k, n).unwrap_or_default();
            let d = &p[..p.len() - rel.len()];
            if desc_zh(d, i, &t).is_empty() {
                o.extend_from_slice(&cat(&[i, b"\t", &t.iter().map(|&c| if c == b'\t' { b' ' } else { c }).collect::<B>(), b"\n"]));
            }
        }
        put(false, &o);
        return 0;
    }
    if a.len() != 3 {
        return die("用法：kit describe --todo（還沒有中文說明的，一行一個：種類:名字 TAB 原本的說明）；kit describe <種類> <名字> \"<中文說明>\"".as_bytes());
    }
    let (k, n) = (&a[0], &a[1]);
    if !matches!(k.as_slice(), b"rule" | b"skill" | b"mcp" | b"agent" | b"plugin") {
        return die("種類要是 rule、skill、mcp、agent、plugin".as_bytes());
    }
    let p = match ck.find_item(k, n) {
        Ok(p) if ck.err.is_empty() => p,
        _ => return die(&ck.bad()),
    };
    let Some(p) = p else { return die(&cat(&["找不到 ".as_bytes(), k, b":", n, "（kit 的來源裡沒有）".as_bytes()])) };
    let orig = item_desc(k, &p).unwrap_or_default();
    if orig.is_empty() {
        return die(&cat(&[k, b":", n, " 沒有說明可以翻".as_bytes()]));
    }
    if std::str::from_utf8(&a[2]).is_err() {
        return die("中文說明要是 UTF-8 的字".as_bytes());
    }
    let t: B = a[2].iter().map(|&c| if matches!(c, b'\t' | b'\r' | b'\n') { b' ' } else { c }).collect();
    let s = t.iter().position(|&c| c != b' ').unwrap_or(t.len());
    let e = t.iter().rposition(|&c| c != b' ').map_or(s, |x| x + 1);
    let t = t[s..e.max(s)].to_vec();
    if t.is_empty() {
        return die("中文說明是空的".as_bytes());
    }
    let rel = item_path(b"", k, n).unwrap_or_default();
    let d = p[..p.len() - rel.len()].to_vec();
    let f = cat(&[&d, if cfg!(windows) { b"\\" } else { b"/" }, DESC_ZH]);
    let tmp = cat(&[&f, b".kit-tmp"]);
    // the lines but this item's (awk -F'\t' '$1 != k', CR then taken out), the new one; LC_ALL=C sort
    let mut ls: Vec<B> = Vec::new();
    match std::fs::symlink_metadata(bp(&f)).and_then(|_| std::fs::metadata(bp(&f))) {
        Ok(m) if m.is_file() => {
            let Ok(old) = std::fs::read(bp(&f)) else { return die(&cat(&["讀不到 ".as_bytes(), &f])) };
            let key = cat(&[k, b":", n]);
            for l in sh::lines(&old) {
                if l.split(|&c| c == b'\t').next().unwrap_or(b"") != &key[..] {
                    ls.push(l.iter().copied().filter(|&c| c != b'\r').collect());
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        _ => return die(&cat(&[&f, " 不是檔案，或讀不到".as_bytes()])),
    }
    ls.push(cat(&[k, b":", n, b"\t", &desc_hash(&orig), b"\t", &t]));
    ls.sort();
    let mut o = B::new();
    for l in ls {
        o.extend_from_slice(&l);
        o.push(b'\n');
    }
    let unwritten = || die(&cat(&["寫不進 ".as_bytes(), &f]));
    if std::fs::write(bp(&tmp), &o).is_err() {
        let _ = std::fs::remove_file(bp(&tmp));
        return unwritten();
    }
    if std::fs::rename(bp(&tmp), bp(&f)).is_err() {
        let _ = std::fs::remove_file(bp(&tmp));
        return unwritten();
    }
    say(&cat(&[
        "已寫好 ".as_bytes(),
        k,
        b":",
        n,
        " 的中文說明（".as_bytes(),
        &f,
        "；只給面板看，agent 還是讀原本的說明）。要給別台用：kit push --to ".as_bytes(),
        base(&d),
    ]));
    0
}

// ---------- kit new ----------
const KINDS: [&[u8]; 4] = [b"rule", b"skill", b"mcp", b"agent"];

/// die_c CODE M with kit new's --look (json_mode: its error JSON on stdout too; EXTRA after the message)
fn die_j(json: bool, code: &str, m: &[u8], extra: &[u8]) -> i32 {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
    if json {
        put(false, &cat(&[b"{\"error\": {\"code\": ", &sh::json_s(code.as_bytes()), b", \"message\": ", &sh::json_s(m), extra, b"}}\n"]));
    }
    1
}
/// target_dir TO: --to a source's name or a folder, else the folder here with kit.yaml, else the first source; Err: its exit (said)
fn target_dir(ck: &mut Ck, to: &[u8], json: bool) -> Result<B, i32> {
    let machine = ck.machine.is_file();
    if !to.is_empty() {
        let srcs = match if machine { ck.src_dirs_pub() } else { Ok(Vec::new()) } {
            Ok(s) if ck.err.is_empty() => s,
            _ => return Err(die_j(json, "bad_yaml", &ck.bad(), b"")),
        };
        if let Some(d) = srcs.into_iter().find(|d| !d.is_empty() && base(d) == to) {
            return Ok(d);
        }
        if !std::fs::metadata(bp(to)).is_ok_and(|m| m.is_dir()) {
            return Err(die_j(json, "no_source", &cat(&["找不到 --to ".as_bytes(), to, "（要是來源名字或資料夾）".as_bytes()]), b""));
        }
        return crate::check::real_dir(to).ok_or_else(|| die_j(json, "no_source", &cat(&["進不了資料夾 ".as_bytes(), to]), b""));
    }
    if is_file(b"./kit.yaml") {
        return Ok(here());
    }
    if !machine {
        return Err(die_j(json, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes(), b""));
    }
    match ck.src_dirs_pub() {
        Ok(s) if ck.err.is_empty() => match s.into_iter().next() {
            Some(d) => Ok(d),
            None => Err(die_j(json, "no_source", "還沒有來源：先打  kit init <網址或資料夾>，或用 --to 說放哪個資料夾".as_bytes(), b"")),
        },
        _ => Err(die_j(json, "bad_yaml", &ck.bad(), b"")),
    }
}

/// kit new KIND NAME [--from F] [--to T] | kit new mcp [NAME] --config FILE|- [--to T] [--look]
pub fn new_main(a: &[B]) -> i32 {
    let json = a.iter().any(|x| x == b"--look"); // (json_mode, before the words are read)
    let (mut kind, mut name, mut from, mut to, mut config, mut look) = (B::new(), B::new(), None::<B>, B::new(), None::<B>, false);
    let mut i = 0;
    while i < a.len() {
        let x = &a[i];
        match x.as_slice() {
            b"--from" | b"--to" => {
                if i + 1 >= a.len() {
                    return die_j(json, "error", if x == b"--from" { "--from 後面要接資料夾" } else { "--to 後面要接來源" }.as_bytes(), b"");
                }
                if x == b"--from" {
                    from = Some(a[i + 1].clone()).filter(|f| !f.is_empty()); // (FROM empty: the skeleton)
                } else {
                    to = a[i + 1].clone();
                }
                i += 2;
            }
            b"--config" => {
                // (Windows: no file after it, something piped in: stdin, as - ; Windows PowerShell 5.1's -File cannot pass a lone -)
                if cfg!(windows) && a.get(i + 1).is_none_or(|x| x.starts_with(b"--")) && !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
                    config = Some(b"-".to_vec());
                    i += 1;
                    continue;
                }
                if i + 1 >= a.len() {
                    return die_j(json, "usage", "--config 後面要接檔案（或 - 從標準輸入讀）".as_bytes(), b"");
                }
                config = Some(a[i + 1].clone());
                i += 2;
            }
            b"--look" => {
                look = true;
                i += 1;
            }
            b"--force" => i += 1,
            _ => {
                if name.is_empty() && kind.is_empty() && KINDS.contains(&x.as_slice()) {
                    kind = x.clone();
                } else if name.is_empty() {
                    name = x.clone();
                } else {
                    return die_j(json, "usage", &cat(&["多了一個參數：".as_bytes(), x]), b"");
                }
                i += 1;
            }
        }
    }
    if json && !look {
        return die_j(json, "usage", "--look 前面那個選項少了它的值".as_bytes(), b"");
    }
    let mut ck = Ck::from_env();
    if let Some(c) = config.filter(|c| !c.is_empty()) {
        if kind != b"mcp" || from.is_some() {
            return die_j(json, "usage", "用法：kit new mcp [名字] --config 檔案|- [--to 來源] [--look]".as_bytes(), b"");
        }
        return mcp_new_config(&mut ck, &name, &c, &to, look);
    }
    if look {
        return die_j(json, "usage", "--look 要和 --config 一起用：kit new mcp [名字] --config 檔案 --look".as_bytes(), b"");
    }
    if kind.is_empty() || name.is_empty() {
        return die("用法：kit new rule|skill|mcp|agent <名字> [--from 本機資料夾] [--to 來源]".as_bytes());
    }
    if !sh::valid_name(&name) {
        return die(&cat(&["名字只能用小寫英文、數字和 -：".as_bytes(), &name]));
    }
    let machine = ck.machine.is_file();
    let dir = match target_dir(&mut ck, &to, false) {
        Ok(d) => d,
        Err(c) => return c,
    };
    let dst = item_path(&dir, &kind, &name).unwrap_or_default();
    if std::fs::metadata(bp(&dst)).is_ok() {
        return die(&cat(&[base(&dir), " 已經有 ".as_bytes(), &kind, b":", &name, "（要更新用 kit update）".as_bytes()]));
    }
    if machine {
        match ck.find_item(&kind, &name) {
            Err(_) => return die(&ck.bad()),
            Ok(_) if !ck.err.is_empty() => return die(&ck.bad()),
            Ok(Some(f)) => return die(&cat(&["名字重複：別的來源已經有 ".as_bytes(), &kind, b":", &name, "（".as_bytes(), &win(&f), "）".as_bytes()])),
            Ok(None) => {}
        }
    }
    if let Some(from) = from {
        return new_from(&mut ck, &kind, &name, &from, &dir, &dst);
    }
    let body: B = match kind.as_slice() {
        b"rule" => cat(&[b"# ", &name, "\n\n（在這裡寫規則，一條一行。）\n".as_bytes()]),
        b"skill" => cat(&[b"---\nname: ", &name, "\ndescription: （什麼時候用這個 skill，一句話）\n---\n\n（在這裡寫步驟。）\n".as_bytes()]),
        b"mcp" => include_bytes!("mcp_skeleton.txt").to_vec(),
        _ => cat(&[
            b"---\nname: ",
            &name,
            "\ndescription: （這個 agent 做什麼）\nrules: []\nskills: []\nmcp: []\nplugins: []\n# tools:\n#   only: [Read, Grep, Glob]\n#   deny: []\n---\n（在這裡寫 agent 的角色和做法。）\n".as_bytes(),
        ]),
    };
    let parent = &dst[..dst.iter().rposition(|&c| c == b'/').unwrap_or(0)];
    if std::fs::create_dir_all(bp(parent)).is_err() || std::fs::write(bp(&dst), &body).is_err() {
        let _ = std::fs::remove_file(bp(&dst));
        return die(&cat(&["沒辦法寫 ".as_bytes(), &win(&dst)]));
    }
    say(&cat(&["已建立 ".as_bytes(), dst.strip_prefix(&cat(&[&dir, b"/"])[..]).unwrap_or(&dst), "（在 ".as_bytes(), base(&dir), "），打開它寫內容".as_bytes()]));
    new_check(&mut ck, &dir);
    0
}

// ---------- kit new mcp --config (mcp_new_config) ----------
/// mcp_lines OUT TYPE : those lines, without the type (a line of only the type: as it is, awk's sub found no tab)
pub(crate) fn mcp_lines(out: &[u8], t: &[u8]) -> Vec<B> {
    sh::lines(out)
        .filter(|l| l.split(|&c| c == b'\t').next() == Some(t))
        .map(|l| match l.iter().position(|&c| c == b'\t') { Some(i) => l[i + 1..].to_vec(), None => l.to_vec() })
        .collect()
}
fn json_arr(v: &[B]) -> B {
    let x: Vec<B> = v.iter().filter(|x| !x.is_empty()).map(|x| sh::json_s(x)).collect();
    cat(&[b"[", &x.join(&b", "[..]), b"]"])
}
/// ver_top : version lines (1.2.3, or pkg@1.2.3 '1.2.3') -> the highest (a release before its pre-releases)
fn ver_top(o: &[u8]) -> B {
    let (mut top, mut best) = (B::new(), B::new());
    for l in sh::lines(o) {
        let v: B = l.split(|c| b" \t".contains(c)).filter(|x| !x.is_empty()).last().unwrap_or(b"").iter().copied().filter(|&c| c != b'\'').collect();
        let d = |s: &[u8]| s.iter().take_while(|c| c.is_ascii_digit()).count();
        let (a1, r1) = (d(&v), &v[d(&v)..]);
        let ok = a1 > 0 && r1.first() == Some(&b'.') && d(&r1[1..]) > 0 && r1[1 + d(&r1[1..])..].first() == Some(&b'.') && d(&r1[2 + d(&r1[1..])..]) > 0;
        if !ok {
            continue;
        }
        let (k, p) = match v.iter().position(|&c| c == b'-' || c == b'+') { Some(i) => (&v[..i], &v[i..]), None => (&v[..], &b""[..]) };
        let n: Vec<u128> = k.split(|&c| c == b'.').take(3).map(|x| std::str::from_utf8(&x[..d(x)]).ok().and_then(|y| y.parse().ok()).unwrap_or(0)).collect();
        let g = |i: usize| n.get(i).copied().unwrap_or(0);
        let key = cat(&[format!("{:09}.{:09}.{:09}.", g(0), g(1), g(2)).as_bytes(), &if p.starts_with(b"-") { cat(&[b"0", p]) } else { b"1".to_vec() }]);
        if top.is_empty() || key > top {
            top = key;
            best = v.clone();
        }
    }
    best
}
/// npm view PKG version (30 seconds at most): the highest version it says
fn npm_view(stage: &std::path::Path, pkg: &[u8]) -> B {
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;
    #[cfg(unix)]
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    let Some(npm) = sh::in_path("npm") else { return B::new() };
    let mut c = Command::new(if cfg!(windows) { npm } else { PathBuf::from("npm") }); // (Windows: npm.cmd, PATHEXT's)
    c.arg("view").arg(bp(pkg)).arg("version").current_dir(stage).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(unix)]
    c.process_group(0);
    let Ok(mut c) = c.spawn() else { return B::new() };
    #[cfg(unix)]
    let pid = c.id() as i32;
    let mut so = c.stdout.take();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut v = B::new();
        if let Some(s) = so.as_mut() {
            use std::io::Read;
            let _ = s.read_to_end(&mut v);
        }
        let _ = tx.send(v);
    });
    let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        if let Ok(Some(_)) = c.try_wait() {
            break;
        }
        if std::time::Instant::now() >= end {
            #[cfg(unix)]
            {
                unsafe { kill(-pid, 15) };
                std::thread::sleep(std::time::Duration::from_secs(1));
                unsafe { kill(-pid, 9) };
            }
            #[cfg(windows)]
            kill_tree(&mut c);
            let _ = c.wait();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    // (Windows: a process npm.cmd started may still hold its output: not waited for past a second)
    let v = if cfg!(windows) { rx.recv_timeout(std::time::Duration::from_secs(1)).unwrap_or_default() } else { rx.recv().unwrap_or_default() };
    ver_top(&v)
}
/// (Windows) the process and the ones it started (npm.cmd's cmd.exe, its node): taskkill /T, then it
#[cfg(windows)]
fn kill_tree(c: &mut std::process::Child) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &c.id().to_string()]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(0x0800_0000).status();
    let _ = c.kill();
}
/// url_host : a URL's host, lower case
fn url_host(u: &[u8]) -> B {
    let mut s = u;
    if s.first().is_some_and(u8::is_ascii_alphabetic) {
        let k = s.iter().take_while(|c| c.is_ascii_alphanumeric() || b"+.-".contains(c)).count();
        if s[k..].starts_with(b"://") {
            s = &s[k + 3..];
        }
    }
    if let Some(i) = s.iter().position(|&c| c == b'@' || c == b'/') {
        if s[i] == b'@' {
            s = &s[i + 1..];
        }
    }
    let e = s.iter().position(|&c| c == b':' || c == b'/').unwrap_or(s.len());
    s[..e].to_ascii_lowercase()
}
/// mcp_latest npm|pip PKG[@RANGE] : its newest version (matching RANGE); empty when kit cannot tell; None: a source's yaml it cannot read (ck.bad)
fn mcp_latest(ck: &mut Ck, stage: &std::path::Path, kind: &[u8], pkg: &[u8], err: &mut B) -> Option<B> {
    let v = match kind {
        b"npm" => npm_view(stage, pkg),
        b"pip" => {
            if sh::in_path("curl").is_none() {
                return Some(B::new());
            }
            let base_u = env("KIT_PYPI_URL");
            let base_u = if base_u.is_empty() { b"https://pypi.org/pypi".to_vec() } else { base_u };
            let base_u = base_u.strip_suffix(b"/").unwrap_or(&base_u).to_vec();
            let p = &pkg[..pkg.iter().position(|&c| c == b'[').unwrap_or(pkg.len())];
            let u = cat(&[&base_u, b"/", p, b"/json"]);
            let h = url_host(&u);
            // allowed_hosts: each source's kit.yaml allowed_hosts, lower case, once each
            let mut hosts: Vec<B> = Vec::new();
            if ck.machine.is_file() {
                for d in ck.src_dirs_pub().ok()? {
                    for x in ck.yget(&cat(&[&d, b"/kit.yaml"]), b"allowed_hosts") {
                        let x = x.to_ascii_lowercase();
                        if x.iter().any(|c| !b" \t".contains(c)) && !hosts.contains(&x) {
                            hosts.push(x);
                        }
                    }
                }
            }
            if !ck.err.is_empty() {
                return None;
            }
            if !hosts.is_empty() && !hosts.contains(&h) {
                err.extend_from_slice(&cat(&[b"kit: ", &h, " 不在 allowed_hosts：不查最新版本\n".as_bytes()]));
                return Some(B::new());
            }
            let o = Command::new("curl").args(["-fsSL", "--max-time", "20"]).arg(bp(&u)).stdin(Stdio::null()).stderr(Stdio::null()).output().ok();
            match o {
                Some(o) if o.status.success() => {
                    let g = crate::json::Doc::parse(&o.stdout).ok().and_then(|d| d.get(b"info.version", b"")).unwrap_or_default();
                    chomp(g.into_iter().filter(|&c| c != b'"').collect())
                }
                _ => B::new(),
            }
        }
        _ => B::new(),
    };
    // grep -E '^[0-9][0-9A-Za-z.+!-]*$' | head -n 1
    Some(
        sh::lines(&cat(&[&v, b"\n"]))
            .find(|l| l.first().is_some_and(u8::is_ascii_digit) && l.iter().all(|c| c.is_ascii_alphanumeric() || b".+!-".contains(c)))
            .map(|l| l.to_vec())
            .unwrap_or_default(),
    )
}
/// mcp.awk -v mode=FORM -v name=NAME [-v pin=V] IN : its lines (as $(...) has them); Windows: mcp.rs's, the same
fn mcp_awk(lib: &std::path::Path, form: &str, name: &[u8], pin: Option<&[u8]>, input: &std::path::Path) -> Option<B> {
    if cfg!(windows) {
        return Some(chomp(crate::mcp::paste(form, &std::fs::read(input).ok()?, name, pin.unwrap_or_default())));
    }
    let mut c = Command::new("awk");
    c.env("LC_ALL", "C").arg("-f").arg(lib.join("mcp.awk")).args(["-v", &format!("mode={form}"), "-v"]).arg(bp(&cat(&[b"name=", name])));
    if let Some(p) = pin {
        c.arg("-v").arg(bp(&cat(&[b"pin=", p])));
    }
    let o = c.arg(input).stdin(Stdio::null()).stderr(Stdio::inherit()).output().ok()?;
    Some(chomp(o.stdout))
}
/// mcp_paste_err OUT : mcp.awk stopped (an E line): kit stops with its code (the servers' names too)
fn mcp_paste_err(out: &[u8], json: bool) -> Option<i32> {
    if !out.starts_with(b"E\t") {
        return None;
    }
    let first = out.split(|&c| c == b'\n').next().unwrap_or(b"");
    let code = first.split(|&c| c == b'\t').nth(1).unwrap_or(b"").to_vec();
    let mut msg = {
        let r = &first[2..];
        match r.iter().position(|&c| c == b'\t') { Some(i) => r[i + 1..].to_vec(), None => first.to_vec() }
    };
    let names: Vec<B> = sh::lines(out).filter_map(|l| {
        let mut f = l.split(|&c| c == b'\t');
        (f.next() == Some(b"L")).then(|| f.next().unwrap_or(b"").to_vec())
    }).collect();
    let mut names = names;
    while names.last().is_some_and(|n| n.is_empty()) {
        names.pop(); // ($(...): the empty ones at its end gone)
    }
    let mut extra = B::new();
    if !names.is_empty() {
        extra = cat(&[b", \"servers\": ", &json_arr(&names)]);
        msg = cat(&[&msg, "：".as_bytes(), &names.join("、".as_bytes())]);
    }
    let code = if code.is_empty() { "error".to_string() } else { String::from_utf8_lossy(&code).into_owned() };
    Some(die_j(json, &code, &msg, &extra))
}
fn mcp_new_config(ck: &mut Ck, name: &[u8], config: &[u8], to: &[u8], look: bool) -> i32 {
    let json = look;
    if !name.is_empty() && !sh::valid_name(name) {
        return die_j(json, "bad_name", &cat(&["名字只能用小寫英文、數字和 -：".as_bytes(), name]), b"");
    }
    // (Windows: no mcp.awk, mcp.rs's paste reads it)
    let lib = if cfg!(windows) { PathBuf::new() } else {
        let Some(lib) = ck.lib.clone() else { return die_j(json, "no-kit", "找不到 kit 的 mcp.awk：先跑 kit self-update".as_bytes(), b"") };
        lib
    };
    // new and 0700, never one already there: the paste may hold a token
    let Some(tmp) = crate::os::mktemp_d("kit-mcp") else { return die_j(json, "no-write", "開不了暫存資料夾".as_bytes(), b"") };
    let r = mcp_new_in(ck, &lib, &tmp, name, config, to, json);
    let _ = std::fs::remove_dir_all(&tmp);
    r
}
fn mcp_new_in(ck: &mut Ck, lib: &std::path::Path, tmp: &std::path::Path, name: &[u8], config: &[u8], to: &[u8], json: bool) -> i32 {
    // the paste (a BOM off its first line, each line ending in a new line), from stdin or the file
    let raw = if config == b"-" {
        let mut v = B::new();
        use std::io::Read;
        let _ = std::io::stdin().read_to_end(&mut v);
        v
    } else {
        if !is_file(config) {
            return die_j(json, "usage", &cat(&["找不到 ".as_bytes(), config]), b"");
        }
        match std::fs::read(bp(config)) {
            Ok(d) => d,
            Err(_) => return die_j(json, "not_found", &cat(&["讀不到 ".as_bytes(), config]), b""),
        }
    };
    if raw.contains(&0) {
        return die_j(json, "bad_config", "貼上的內容不是文字（裡面有 NUL）".as_bytes(), b"");
    }
    let raw = raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&raw);
    let mut paste = B::new();
    for l in sh::lines(raw) {
        paste.extend_from_slice(l);
        paste.push(b'\n');
    }
    // its first character that is not blank, # lines left out: { JSON, [ TOML, else a command
    let first = sh::lines(&paste)
        .filter(|l| {
            let t = &l[l.iter().position(|c| !b" \t\r".contains(c)).unwrap_or(l.len())..];
            !t.starts_with(b"#")
        })
        .flat_map(|l| l.iter().copied().filter(|c| !b" \t\r".contains(c)))
        .next();
    let input = tmp.join("in");
    let form = match first {
        None => return die_j(json, "bad_config", "貼上的內容是空的".as_bytes(), b""),
        Some(b'{') => {
            let Ok(d) = crate::json::Doc::parse(&paste) else { return die_j(json, "bad_config", "JSON 讀不懂（是不是少了括號、逗號或引號？）".as_bytes(), b"") };
            if std::fs::write(&input, d.leaves()).is_err() {
                return die_j(json, "no-write", "寫不進暫存資料夾".as_bytes(), b"");
            }
            "json"
        }
        Some(c) => {
            if std::fs::write(&input, &paste).is_err() {
                return die_j(json, "no-write", "寫不進暫存資料夾".as_bytes(), b"");
            }
            if c == b'[' { "toml" } else { "cmd" }
        }
    };
    let Some(mut out) = mcp_awk(lib, form, name, None, &input) else { return die_j(json, "no-awk", "跑不了 awk，讀不懂貼上的設定".as_bytes(), b"") };
    if let Some(c) = mcp_paste_err(&out, json) {
        return c;
    }
    let p1 = |out: &[u8]| -> Vec<B> {
        let mut f: Vec<B> = mcp_lines(out, b"P").into_iter().next().unwrap_or_default().splitn(7, |&c| c == b'\t').map(|x| x.to_vec()).collect();
        f.resize(7, B::new());
        f
    };
    let mut err = B::new();
    let mut notes = B::new();
    let f = p1(&out);
    let (kind, pkg, ver, bad) = (f[0].clone(), f[1].clone(), f[2].clone(), f[6].clone());
    if !kind.is_empty() && !pkg.is_empty() && ver.is_empty() && bad.is_empty() {
        let w = mcp_lines(&out, b"G").into_iter().next().unwrap_or_default();
        let q = if w.is_empty() { pkg.clone() } else { cat(&[&pkg, b"@", &w]) };
        let Some(v) = mcp_latest(ck, tmp, &kind, &q, &mut err) else { return die_j(json, "bad_yaml", &ck.bad(), b"") };
        put(true, &std::mem::take(&mut err));
        if !v.is_empty() {
            let Some(o2) = mcp_awk(lib, form, name, Some(&v), &input) else { return die_j(json, "no-awk", "跑不了 awk，讀不懂貼上的設定".as_bytes(), b"") };
            out = o2;
            if let Some(c) = mcp_paste_err(&out, json) {
                return c;
            }
        } else if !w.is_empty() {
            notes = cat(&["查不到 ".as_bytes(), &pkg, " 符合 ".as_bytes(), &w, " 的版本（沒網路，或沒有 npm？）：先不固定版本，照原本寫的 @".as_bytes(), &w, " 在每次啟動時下載".as_bytes()]);
        } else {
            notes = cat(&["查不到 ".as_bytes(), &pkg, " 的最新版本（沒網路，或沒有 ".as_bytes(), if kind == b"npm" { b"npm" } else { b"curl" }, "？）：先不固定版本，每次啟動時下載最新的".as_bytes()]);
        }
    }
    let n = mcp_lines(&out, b"N").into_iter().next().unwrap_or_default();
    let t = mcp_lines(&out, b"T").into_iter().next().unwrap_or_default();
    let dir = match target_dir(ck, to, json) {
        Ok(d) => d,
        Err(c) => return c,
    };
    let mut dst = item_path(&dir, b"mcp", &n).unwrap_or_default();
    let mut exists = std::fs::metadata(bp(&dst)).is_ok();
    if ck.machine.is_file() {
        match ck.find_item(b"mcp", &n) {
            Err(_) => return die_j(json, "bad_yaml", &ck.bad(), b""),
            Ok(_) if !ck.err.is_empty() => return die_j(json, "bad_yaml", &ck.bad(), b""),
            Ok(Some(f)) => {
                exists = true;
                dst = f;
            }
            Ok(None) => {}
        }
    }
    let ys = mcp_lines(&out, b"Y");
    let mut yaml = B::new();
    for (i, y) in ys.iter().enumerate() {
        if i > 0 {
            yaml.push(b'\n');
        }
        yaml.extend_from_slice(y);
    }
    let yaml = cat(&[&chomp(yaml), b"\n"]);
    if json {
        let up = |p: &[u8]| -> B { p[..p.iter().rposition(|&c| c == b'/').unwrap_or(0)].to_vec() };
        let src = up(&up(&dst));
        let src = if src.is_empty() { b".".to_vec() } else { src };
        let secrets: Vec<B> = mcp_lines(&out, b"X")
            .into_iter()
            .map(|l| {
                let (w, x) = read2(&l);
                cat(&[b"{\"where\": ", &sh::json_s(&w), b", \"var\": ", &sh::json_s(&x), b"}"])
            })
            .collect();
        let pk: B = mcp_lines(&out, b"P")
            .into_iter()
            .map(|l| {
                let mut f: Vec<B> = l.splitn(7, |&c| c == b'\t').map(|x| x.to_vec()).collect();
                f.resize(7, B::new());
                let j = sh::json_s;
                cat(&[b"{\"kind\": ", &j(&f[0]), b", \"package\": ", &j(&f[1]), b", \"version\": ", &j(&f[2]), b", \"bad\": ", &j(&f[6]), b"}"])
            })
            .collect::<Vec<B>>()
            .concat();
        let mut ws = mcp_lines(&out, b"W");
        if !notes.is_empty() {
            ws.push(notes);
        }
        let j = sh::json_s;
        put(false, &cat(&[
            b"{\"name\": ", &j(&n), b", \"source\": ", &j(base(&src)), b", \"path\": ", &j(&win(&dst)), b", \"exists\": ", if exists { b"true" } else { b"false" },
            b", \"type\": ", &j(&t), b", \"yaml\": ", &j(&yaml), b", \"secrets\": [", &secrets.join(&b", "[..]), b"], \"vars\": ", &json_arr(&mcp_lines(&out, b"V")),
            b", \"requires\": ", &json_arr(&mcp_lines(&out, b"R")), b", \"packages\": [", &pk, b"], \"warnings\": ", &json_arr(&ws), b"}\n",
        ]));
        return 0;
    }
    if exists {
        return die_j(false, "exists", &cat(&["已經有 mcp:".as_bytes(), &n, "（".as_bytes(), &win(&dst), "）：換個名字（kit new mcp 新名字 --config …），或先刪掉它".as_bytes()]), b"");
    }
    let parent = &dst[..dst.iter().rposition(|&c| c == b'/').unwrap_or(0)];
    let body: B = ys.iter().flat_map(|y| cat(&[y, b"\n"])).collect();
    if std::fs::create_dir_all(bp(parent)).is_err() || std::fs::write(bp(&dst), &body).is_err() {
        let _ = std::fs::remove_file(bp(&dst));
        return die(&cat(&["沒辦法寫 ".as_bytes(), &win(&dst)]));
    }
    say(&cat(&["已建立 ".as_bytes(), dst.strip_prefix(&cat(&[&dir, b"/"])[..]).unwrap_or(&dst), "（在 ".as_bytes(), base(&dir), "）".as_bytes()]));
    for l in mcp_lines(&out, b"X") {
        let (w, x) = read2(&l);
        say(&cat(&[b"  ", &w, " 像是密碼或 token：檔案裡寫成 ${".as_bytes(), &x, "}（值沒有寫進去）".as_bytes()]));
    }
    let v = mcp_lines(&out, b"V").join("、".as_bytes());
    if !v.is_empty() {
        say(&cat(&["  每台電腦要先設定環境變數：".as_bytes(), &v]));
    }
    for w in mcp_lines(&out, b"W") {
        warn(&w);
    }
    if !notes.is_empty() {
        warn(&notes);
    }
    let f = p1(&out);
    if !f[0].is_empty() && !f[2].is_empty() && f[6].is_empty() {
        say(&cat(&["  套件 ".as_bytes(), &f[1], " 固定在 ".as_bytes(), &f[2], " 版。先裝好（不然每次啟動時下載）：kit install-deps mcp ".as_bytes(), &n]));
    }
    say(&cat(&["要用它：kit add mcp ".as_bytes(), &n]));
    new_check(ck, &dir);
    0
}
/// IFS=TAB read -r w x : the first word, the rest (tabs at either end off)
fn read2(l: &[u8]) -> (B, B) {
    let t = &l[l.iter().position(|&c| c != b'\t').unwrap_or(l.len())..];
    let t = &t[..t.iter().rposition(|&c| c != b'\t').map_or(0, |x| x + 1)];
    match t.iter().position(|&c| c == b'\t') {
        Some(i) => {
            let r = &t[i..];
            (t[..i].to_vec(), r[r.iter().position(|&c| c != b'\t').unwrap_or(r.len())..].to_vec())
        }
        None => (t.to_vec(), B::new()),
    }
}

/// CACHE_RE: a Python cache (__pycache__ a part of its path, .pyc, .pyo)
fn cache(p: &[u8]) -> bool {
    p.ends_with(b".pyc") || p.ends_with(b".pyo") || p.split(|&c| c == b'/').any(|x| x == b"__pycache__")
}
/// find DIR (-name .git -prune: GIT) -type f|l : the paths below DIR, DIR's own words first; None: one bash reads its way (a new line)
fn find_files(d: &[u8], git: bool, links: bool, out: &mut Vec<B>) -> Option<()> {
    let r = std::fs::read_dir(bp(d)).ok()?;
    for e in r.flatten() {
        let n = e.file_name().into_encoded_bytes();
        if n.contains(&b'\n') {
            return None;
        }
        let p = cat(&[d, b"/", &n]);
        let ft = e.file_type().ok()?;
        if git && n == b".git" {
            continue;
        }
        if ft.is_dir() {
            find_files(&p, git, links, out)?;
        } else if ft.is_file() || (links && ft.is_symlink()) {
            out.push(p);
        }
    }
    Some(())
}
/// dir_hash DIR : cksum of "./path CRC SIZE" lines, each file (not .DS_Store, not a Python cache), sorted
#[cfg(unix)]
fn dir_hash(d: &[u8]) -> Option<B> {
    let mut v: Vec<B> = Vec::new();
    find_files(d, false, false, &mut v)?;
    let mut rel: Vec<B> = v.into_iter().map(|p| cat(&[b".", &p[d.len()..]])).filter(|r| base(r) != b".DS_Store" && !cache(r)).collect();
    rel.sort();
    let mut all = B::new();
    for r in rel {
        let data = std::fs::read(bp(&cat(&[d, &r[1..]]))).ok()?;
        let (c, n) = crate::list::cksum(&data);
        all.extend_from_slice(&cat(&[&r, b" ", c.to_string().as_bytes(), b" ", n.to_string().as_bytes(), b"\n"]));
    }
    Some(crate::list::cksum(&all).0.to_string().into_bytes())
}
/// kit.ps1's Item-Hash (Windows): a skill's folder's Dir-Hash (each file's path and SHA-256, sorted; not a link, a Python cache,
/// .DS_Store or a folder with kit's .kit-copy in it), else File-Hash: the first 16 hex digits of a SHA-256
#[cfg(windows)]
pub(crate) fn ps_item_hash(kind: &[u8], dst: &[u8]) -> Option<B> {
    if kind != b"skill" {
        return std::fs::read(bp(dst)).ok().map(|d| crate::sha::hash16(&d).into_bytes());
    }
    crate::sync_skills::ps_dir_hash(&bp(&dst[..dst.len() - b"/SKILL.md".len()]))
}
/// kit new KIND NAME --from FROM : stage_from (what kit takes from a local folder or file), put_item, its hash in state.tsv
fn new_from(ck: &mut Ck, kind: &[u8], name: &[u8], from0: &[u8], dir: &[u8], dst: &[u8]) -> i32 {
    if crate::check::is_url(from0) {
        return die("--from 只吃本機的資料夾或檔案（先自己 git clone 到暫存資料夾）".as_bytes());
    }
    if std::fs::metadata(bp(from0)).is_err() {
        return die(&cat(&["找不到 ".as_bytes(), from0]));
    }
    let isdir = std::fs::metadata(bp(from0)).is_ok_and(|m| m.is_dir());
    let from = if isdir {
        match crate::check::real_dir(from0) {
            Some(d) => d,
            None => return die(&cat(&["進不了資料夾 ".as_bytes(), from0])),
        }
    } else if cfg!(windows) {
        // (kit.ps1's Full-Path: the full name, no / or \\ at its end)
        let mut x = std::path::absolute(bp(from0)).map(|x| crate::sh::pb(&x)).unwrap_or_else(|_| from0.to_vec());
        while x.last().is_some_and(|c| *c == b'/' || *c == b'\\') {
            x.pop();
        }
        x
    } else {
        from0.to_vec()
    };
    // what goes in: (path in the item's folder or "", its bytes)
    let mut put: Vec<(B, B)> = Vec::new();
    let mut warned = B::new();
    if kind == b"skill" {
        if !isdir || !is_file(&cat(&[&from, b"/SKILL.md"])) {
            return die(&cat(&[&from, " 要是有 SKILL.md 的資料夾".as_bytes()]));
        }
        let scripts = std::fs::read(bp(&cat(&[&from, b"/SKILL.md"]))).is_ok_and(|d| sh::index_of(&d, b"scripts/").is_some());
        let mut fs = Vec::new();
        if find_files(&from, true, true, &mut fs).is_none() {
            return die(&cat(&[&from, " 裡有讀不了的資料夾，或名字有換行的檔".as_bytes()]));
        }
        let mut fs: Vec<B> = fs.into_iter().filter(|f| !cache(f)).collect();
        fs.sort();
        let mut skipped = 0;
        for f in fs {
            let rel = f[from.len() + 1..].to_vec();
            let sl = cat(&[b"/", &rel]);
            if sh::index_of(&sl, b"/.git/").is_some() || sl.ends_with(b"/.DS_Store") {
                continue;
            }
            let b = base(&rel);
            if [&b"LICENSE"[..], b"LICENCE", b"COPYING", b"README", b"CHANGELOG"].iter().any(|w| b.starts_with(w)) {
                skipped += 1;
                continue;
            }
            if std::fs::symlink_metadata(bp(&f)).is_ok_and(|m| m.file_type().is_symlink()) {
                skipped += 1;
                continue;
            }
            if rel.starts_with(b"scripts/") {
                if !scripts {
                    skipped += 1;
                    continue;
                }
            } else if !rel.ends_with(b".md") {
                skipped += 1;
                continue;
            }
            let Ok(data) = std::fs::read(bp(&f)) else { return die(&cat(&["讀不到 ".as_bytes(), &f])) };
            put.push((rel, data));
        }
        if skipped > 0 {
            warned = cat(&["kit: 跳過 ".as_bytes(), skipped.to_string().as_bytes(), " 個檔案（只帶 .md".as_bytes(), if scripts { "、scripts/".as_bytes() } else { b"" }, "；不帶 LICENSE、README、.git）\n".as_bytes()]);
        }
    } else {
        let ext: &[u8] = if kind == b"mcp" { b"yaml" } else { b"md" };
        let f = if isdir { cat(&[&from, b"/", name, b".", ext]) } else { from.clone() };
        let link = std::fs::symlink_metadata(bp(&f)).is_ok_and(|m| m.file_type().is_symlink());
        if !is_file(&f) || link {
            return die(&cat(&[&from, " 要是一個 .".as_bytes(), ext, " 檔（或有 ".as_bytes(), name, b".", ext, " 的資料夾）".as_bytes()]));
        }
        if !f.ends_with(&cat(&[b".", ext])) {
            return die(&cat(&[&f, " 要是 .".as_bytes(), ext, " 檔".as_bytes()]));
        }
        let Ok(data) = std::fs::read(bp(&f)) else { return die(&cat(&["讀不到 ".as_bytes(), &f])) };
        put.push((B::new(), data));
    }
    put_err(&warned);
    // put_item: the skill's folder replaced by what was taken, or the file
    let ok = if kind == b"skill" {
        let sd = &dst[..dst.len() - b"/SKILL.md".len()];
        let _ = std::fs::remove_dir_all(bp(sd));
        std::fs::create_dir_all(bp(sd)).is_ok()
            && put.iter().all(|(rel, data)| {
                let p = cat(&[sd, b"/", rel]);
                let parent = &p[..p.iter().rposition(|&c| c == b'/').unwrap_or(0)];
                std::fs::create_dir_all(bp(parent)).is_ok() && std::fs::write(bp(&p), data).is_ok()
            })
    } else {
        let parent = &dst[..dst.iter().rposition(|&c| c == b'/').unwrap_or(0)];
        std::fs::create_dir_all(bp(parent)).is_ok() && std::fs::write(bp(dst), &put[0].1).is_ok()
    };
    if !ok {
        return die(&cat(&["沒辦法寫 ".as_bytes(), &win(dst)])); // shortcut: bash's cp says its own words here (a folder it cannot write), rare
    }
    #[cfg(unix)]
    let h = if kind == b"skill" { dir_hash(&dst[..dst.len() - b"/SKILL.md".len()]) } else { std::fs::read(bp(dst)).ok().map(|d| crate::list::cksum(&d).0.to_string().into_bytes()) };
    #[cfg(windows)]
    let h = ps_item_hash(kind, dst); // (kit.ps1's kit update reads it)
    let st = crate::items::State::from_conf(&crate::Kit::from_env().conf);
    st.set(b"from", &cat(&[kind, b":", name, b"@", dir]), Some(&h.unwrap_or_default()));
    say(&cat(&["已從 ".as_bytes(), from0, " 帶進 ".as_bytes(), dst.strip_prefix(&cat(&[dir, b"/"])[..]).unwrap_or(dst), "（在 ".as_bytes(), base(dir), "）".as_bytes()]));
    say(&cat(&["記得刪掉暫存的資料夾：".as_bytes(), from0]));
    new_check(ck, dir);
    0
}
fn put_err(b: &[u8]) {
    if !b.is_empty() {
        put(true, b);
    }
}
/// check_dirs DIR, its words not said: problems, a warning
fn new_check(ck: &mut Ck, dir: &[u8]) {
    let bad = match ck.check_dirs(&[dir.to_vec()]) {
        Ok(()) => ck.probs > 0,
        // (a source kit check cannot read: a problem)
        Err(_) => true,
    };
    if bad {
        warn("kit check 有問題，送出前請先打  kit check  看看".as_bytes());
    }
}

// ---------- kit tools ----------
/// tool_os: KIT_OS, else uname -s
fn tool_os() -> B {
    if cfg!(windows) {
        return b"windows".to_vec(); // (kit.ps1's Tool-Os)
    }
    let k = env("KIT_OS");
    if !k.is_empty() {
        return k;
    }
    let u = sh::cmd_out("uname", &["-s"]).unwrap_or_default();
    if u.starts_with(b"Darwin") && u.len() == 6 {
        b"mac".to_vec()
    } else if u.starts_with(b"MINGW") || u.starts_with(b"MSYS") || u.starts_with(b"CYGWIN") {
        b"windows".to_vec()
    } else {
        b"linux".to_vec()
    }
}
fn tool_ok_name(n: &[u8]) -> bool {
    !n.is_empty() && n[0] != b'-' && n.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}
fn bin_ok(n: &[u8]) -> bool {
    !n.is_empty() && n[0].is_ascii_alphanumeric() && n.iter().all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(c))
}

/// pkg_ok MANAGER PACKAGE : a plain package name for that manager (brew: @ too; scoop: main/, extras/, versions/ before it)
pub(crate) fn pkg_ok(m: &[u8], p: &[u8]) -> bool {
    let mut p = p;
    if m == b"scoop" {
        for b in [&b"main/"[..], b"extras/", b"versions/"] {
            if let Some(r) = p.strip_prefix(b) {
                p = r;
                break;
            }
        }
    }
    if p.is_empty() || !p[0].is_ascii_alphanumeric() || (m == b"apt" && (p.ends_with(b"-") || p.ends_with(b"+"))) {
        return false; // (apt-get install -y foo- removes foo, as root)
    }
    let extra: &[u8] = if m == b"brew" { b"@._+-" } else { b"._+-" };
    p.iter().all(|&c| c.is_ascii_alphanumeric() || extra.contains(&c))
}

#[cfg(unix)]
mod probe {
    use super::*;
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    /// clt_stub: a Mac without the Command Line Tools, where /usr/bin/git and python3 only open an install window
    pub fn clt_stub(os: &[u8], p: &[u8]) -> bool {
        os == b"mac" && matches!(p, b"/usr/bin/git" | b"/usr/bin/python3") && !Command::new("xcode-select").arg("-p").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
    }
    /// tool_version PROGRAM : what PROGRAM --version says (stderr too): at most 4 KB, given up after KIT_PROBE_WAIT seconds
    /// (its process group killed then, as bash's set -m one)
    pub fn version(p: &[u8]) -> Option<B> {
        let wait: f64 = String::from_utf8_lossy(&env("KIT_PROBE_WAIT")).parse().unwrap_or(5.0);
        let (r, w) = std::io::pipe().ok()?;
        let w2 = w.try_clone().ok()?;
        let mut c = Command::new(bp(p)).arg("--version").stdin(Stdio::null()).stdout(w).stderr(w2).process_group(0).spawn().ok();
        let pid = c.as_ref().map_or(0, |c| c.id() as i32);
        // (the timer kills the group; its pipe ends here once it and what it started are gone)
        let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let d2 = done.clone();
        if pid > 0 {
            std::thread::spawn(move || {
                let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(wait.max(0.0));
                while std::time::Instant::now() < end {
                    if d2.load(std::sync::atomic::Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                unsafe { kill(-pid, 15) };
            });
        }
        let mut out = B::new();
        let mut buf = [0u8; 4096];
        let mut r = r;
        while out.len() < 4096 {
            match r.read(&mut buf[..4096 - out.len()]) {
                Ok(0) | Err(_) => break,
                Ok(n) => out.extend_from_slice(&buf[..n]),
            }
        }
        drop(r);
        if let Some(c) = c.as_mut() {
            let _ = c.wait();
        }
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        if pid > 0 {
            unsafe { kill(-pid, 15) };
        }
        if out.contains(&0) {
            return None; // (grep: a binary file)
        }
        Some(out)
    }
}

#[cfg(windows)]
mod probe {
    use super::*;
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    pub fn clt_stub(_: &[u8], _: &[u8]) -> bool {
        false
    }
    /// kit.ps1's Tool-Version: what PROGRAM --version says, stdout then stderr (4 KB of each at most), given up after
    /// KIT_PROBE_WAIT seconds (it killed then); a program that does not start: nothing
    pub fn version(p: &[u8]) -> Option<B> {
        let w = String::from_utf8_lossy(&env("KIT_PROBE_WAIT")).into_owned();
        let ms = if !w.is_empty() && w.bytes().all(|c| c.is_ascii_digit()) { w.parse::<u64>().unwrap_or(5).saturating_mul(1000) } else { 5000 };
        let Ok(mut c) = Command::new(bp(p)).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(0x0800_0000).spawn() else { return Some(B::new()) };
        let read = |r: Option<Box<dyn Read + Send>>| {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut out = B::new();
                if let Some(mut r) = r {
                    let mut buf = [0u8; 4096];
                    while out.len() < 4096 {
                        match r.read(&mut buf[..4096 - out.len()]) {
                            Ok(0) | Err(_) => break,
                            Ok(n) => out.extend_from_slice(&buf[..n]),
                        }
                    }
                }
                let _ = tx.send(out);
            });
            rx
        };
        let (o, e) = (read(c.stdout.take().map(|x| Box::new(x) as Box<dyn Read + Send>)), read(c.stderr.take().map(|x| Box::new(x) as Box<dyn Read + Send>)));
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        let mut so = o.recv_timeout(end.saturating_duration_since(std::time::Instant::now())).ok();
        if !matches!(c.try_wait(), Ok(Some(_))) {
            super::kill_tree(&mut c);
        }
        let _ = c.wait();
        let sec = std::time::Duration::from_secs(1);
        if so.is_none() {
            so = o.recv_timeout(sec).ok();
        }
        Some(cat(&[&so.unwrap_or_default(), &e.recv_timeout(sec).unwrap_or_default()]))
    }
}

/// clt_stub PATH (prog_path's): a Mac's install stub for git or python3
pub fn clt_stub_pub(p: &[u8]) -> bool {
    #[cfg(unix)]
    return probe::clt_stub(&tool_os(), p);
    #[cfg(not(unix))]
    return { let _ = p; false };
}

/// grep -oE '[0-9]+(\.[0-9]+)+' | head -n 1
fn first_version(s: &[u8]) -> B {
    for l in s.split(|&c| c == b'\n') {
        for i in 0..l.len() {
            if !l[i].is_ascii_digit() {
                continue;
            }
            let mut j = i;
            while j < l.len() && l[j].is_ascii_digit() {
                j += 1;
            }
            let mut end = 0;
            while j + 1 < l.len() && l[j] == b'.' && l[j + 1].is_ascii_digit() {
                j += 1;
                while j < l.len() && l[j].is_ascii_digit() {
                    j += 1;
                }
                end = j;
            }
            if end > 0 {
                return l[i..end].to_vec();
            }
        }
    }
    B::new()
}

/// tool_cache's, for a program kit has a recipe for: its title (else its name), the version here (empty: none), kit's install
/// and upgrade commands (tool_argv's words joined; empty: no way to install it here)
#[cfg_attr(windows, allow(dead_code))] // (title, upg: list --json's, not on Windows)
pub(crate) struct Tc {
    pub name: B,
    pub title: B,
    pub have: B,
    pub inst: B,
    pub upg: B,
}
/// tool_cache : each program kit has a recipe for (tool_names: the sources' tools/*.yaml, then kit's own; once each, a good
/// name), looked at once, and the recipes skipped (a yaml error: the words for it); None: no lib beside kit-rs, (Windows: kit.ps1's lib folder), or machine.yaml
/// or a source it cannot read (ck.bad says why)
pub(crate) fn tool_cache(ck: &mut Ck) -> Option<(Vec<Tc>, Vec<B>)> {
    #[cfg(windows)]
    let lib = sh::pb(&crate::tabs::ps_lib()?);
    #[cfg(not(windows))]
    let lib = sh::pb(&ck.lib.clone()?);
    let e0 = ck.err.len();
    let mut skipped: Vec<B> = Vec::new();
    let srcs = if ck.machine.is_file() {
        match ck.src_dirs_pub() {
            Ok(s) if ck.err.len() == e0 => s,
            _ => return None,
        }
    } else {
        Vec::new()
    };
    let own = [cat(&[&lib, b"/tools"]), cat(&[&lib, b"/../tools"])];
    let mut names: Vec<B> = Vec::new();
    for d in srcs.iter().chain(own.iter()) {
        let dir = if own.contains(d) { d.clone() } else { cat(&[d, b"/tools"]) };
        let mut fs: Vec<B> = match std::fs::read_dir(bp(&dir)) {
            Ok(r) => r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| n.first() != Some(&b'.') && n.ends_with(b".yaml")).collect(),
            Err(_) => Vec::new(),
        };
        fs.iter_mut().for_each(|n| *n = cat(&[&dir, b"/", n]));
        crate::check::coll_sort(&mut fs);
        for f in fs {
            if is_file(&f) {
                let n = base(&f);
                let n = n[..n.len() - 5].to_vec();
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
    }
    names.retain(|n| tool_ok_name(n));
    let os = tool_os();
    let mut o = Vec::new();
    for n in names {
        // tool_file: kit's own first, else the first source's
        let f = own.iter().map(|d| cat(&[d, b"/", &n, b".yaml"])).chain(srcs.iter().map(|d| cat(&[d, b"/tools/", &n, b".yaml"]))).find(|f| is_file(f));
        let Some(f) = f else { continue };
        let data = std::fs::read(bp(&f)).unwrap_or_default();
        let (ly, e) = yaml(&f, &data, false);
        if let Some(e) = e {
            skipped.push(cat(&["跳過 ".as_bytes(), &n, "，它的 yaml 寫壞了：".as_bytes(), sh::lines(&e).next().unwrap_or(b"")]));
            continue;
        }
        let get = |k: &[u8]| -> Vec<B> {
            let (a, b) = (cat(&[k, b"\t"]), cat(&[k, b"[]\t"]));
            ly.iter().filter_map(|x| x.strip_prefix(&a[..]).or_else(|| x.strip_prefix(&b[..])).map(|v| v.to_vec())).collect()
        };
        // tool_have: each bin (bash's for b in $bins: split on blanks), the first a version comes from
        let bins = chomp(get(b"bin").join(&b'\n'));
        let bins = if bins.is_empty() { n.clone() } else { bins };
        let mut have = B::new();
        for b in bins.split(|c| b" \t\n".contains(c)).filter(|b| !b.is_empty()) {
            if !bin_ok(b) {
                continue;
            }
            #[cfg(windows)]
            let Some(p) = sh::in_path_app(&String::from_utf8_lossy(b), false) else { continue };
            #[cfg(not(windows))]
            let Some(p) = sh::in_path(&String::from_utf8_lossy(b)) else { continue };
            let p = sh::pb(&p);
            if (!cfg!(windows) && !p.starts_with(b"/")) || probe::clt_stub(&os, &p) {
                continue;
            }
            let Some(out) = probe::version(&p) else { continue };
            let v = first_version(&out);
            if !v.is_empty() {
                have = v;
                break;
            }
        }
        // tool_picks | head -n 1: the first "manager package" this machine can use; tool_argv's commands for it
        let (mut inst, mut upg) = (B::new(), B::new());
        for l in get(&cat(&[b"install.", &os])) {
            let w: Vec<&[u8]> = l.split(|c| b" \t\n".contains(c)).filter(|x| !x.is_empty()).collect();
            if w.len() != 2 {
                continue; // (read -r m p rest: one word, no package; three, rest)
            }
            let (m, p) = (w[0], w[1]);
            if !pkg_ok(m, p) {
                continue;
            }
            let ok = match m {
                b"brew" | b"scoop" | b"winget" => sh::in_path(&String::from_utf8_lossy(m)).is_some(),
                b"apt" => !cfg!(windows) && sh::cmd_out("id", &["-u"]).is_some_and(|u| u == b"0") && sh::in_path("apt-get").is_some(),
                #[cfg(windows)]
                b"pip" => sh::in_path_app("python.exe", true).is_some(),
                #[cfg(not(windows))]
                b"pip" => sh::in_path("python3").is_some_and(|p| !probe::clt_stub(&os, &sh::pb(&p))),
                _ => false,
            };
            if !ok {
                continue;
            }
            let py: &[u8] = if cfg!(windows) { b"python" } else { b"python3" };
            let acc: &[&[u8]] = &[b"--accept-source-agreements", b"--accept-package-agreements"];
            let (i, u): (Vec<&[u8]>, Vec<&[u8]>) = match m {
                b"brew" => (vec![b"brew", b"install", p], vec![b"brew", b"upgrade", p]),
                b"apt" => (vec![b"apt-get", b"install", b"-y", p], vec![b"apt-get", b"install", b"-y", p]),
                b"pip" => (vec![py, b"-m", b"pip", b"install", b"--user", b"--only-binary=:all:", p], vec![py, b"-m", b"pip", b"install", b"--user", b"--only-binary=:all:", b"--upgrade", p]),
                b"winget" => ([&[&b"winget"[..], b"install", b"--id", p, b"-e", b"--scope", b"user"][..], acc].concat(), [&[&b"winget"[..], b"upgrade", b"--id", p, b"-e"][..], acc].concat()),
                _ => (vec![b"scoop", b"install", p], vec![b"scoop", b"update", p]),
            };
            inst = i.join(&b' ');
            upg = u.join(&b' ');
            break;
        }
        let t = get(b"title").into_iter().next().unwrap_or_default();
        o.push(Tc { title: if t.is_empty() { n.clone() } else { t }, name: n, have, inst, upg });
    }
    Some((o, skipped))
}

/// kit tools : each program kit has a recipe for, the version here, kit's install command
pub fn tools_main(a: &[B]) -> i32 {
    let _ = a; // (cmd_tools takes no words: any are left as they are)
    let mut ck = Ck::from_env();
    #[cfg(windows)]
    let no_lib = crate::tabs::ps_lib().is_none();
    #[cfg(not(windows))]
    let no_lib = ck.lib.is_none();
    if no_lib {
        return die("找不到 kit 的程式資料夾：先跑 kit self-update".as_bytes());
    }
    let Some((tc, skipped)) = tool_cache(&mut ck) else { return die(&ck.bad()) };
    for s in &skipped {
        warn(s);
    }
    let mut o = B::new();
    for t in tc {
        // (bash's printf %-Ns: bytes; kit.ps1's -f {0,-N}: characters)
        let wide = |s: &[u8]| if cfg!(windows) { String::from_utf8_lossy(s).encode_utf16().count() } else { s.len() };
        let pad = |s: &[u8], w: usize| -> B { cat(&[s, &vec![b' '; w.saturating_sub(wide(s))]]) };
        let h = if t.have.is_empty() { "（沒有）".as_bytes().to_vec() } else { t.have };
        let c = if t.inst.is_empty() { "（這台沒有可以用的安裝方式）".as_bytes().to_vec() } else { t.inst };
        o.extend_from_slice(&cat(&[&pad(&t.name, 8), b" ", &pad(&h, 12), b" ", &c, b"\n"]));
    }
    put(false, &o);
    0
}

// ---------- kit outdated ----------
/// url_id : host/path of a git URL, without scheme, user, .git or trailing /
fn url_id(u: &[u8]) -> B {
    let mut s = u.to_vec();
    let sch = s.iter().take_while(|c| c.is_ascii_lowercase() || **c == b'+').count();
    if sch > 0 && s[sch..].starts_with(b"://") {
        s.drain(..sch + 3);
    }
    if let Some(i) = s.iter().position(|&c| c == b'@' || c == b'/') {
        if s[i] == b'@' {
            s.drain(..=i);
        }
    }
    let h = s.iter().take_while(|&&c| c != b'/' && c != b':').count();
    if h > 0 && s.get(h) == Some(&b':') {
        s[h] = b'/';
    }
    while s.last() == Some(&b'/') {
        s.pop();
    }
    if s.ends_with(b".git") {
        s.truncate(s.len() - 4);
    }
    s
}
struct Outd {
    ck: Ck,
    tmp: PathBuf,
    shas: std::collections::HashMap<(B, B), B>,
    ssh: bool,
}
impl Outd {
    /// git_safe ARGS : git without prompts
    fn git(&self, a: &[&std::ffi::OsStr]) -> Option<std::process::Output> {
        let mut c = Command::new("git");
        c.args(a).env("GIT_TERMINAL_PROMPT", "0").env("GCM_INTERACTIVE", "never").env("GIT_LFS_SKIP_SMUDGE", "1").stdin(Stdio::null());
        if self.ssh {
            c.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
        }
        c.output().ok()
    }
    /// collect_allowed URL DIR : the URL is (inside) one of collect_sources; None: bash's way (its errors, words it splits)
    fn allowed(&mut self, url: &[u8], d: &[u8]) -> Option<bool> {
        let id = url_id(url);
        let mut ds = vec![d.to_vec()];
        if self.ck.machine.is_file() {
            ds.extend(self.ck.src_dirs_pub().ok()?);
        }
        for d in ds {
            if odd_word(&d) {
                return None;
            }
            let es = self.ck.yget(&cat(&[&d, b"/kit.yaml"]), b"collect_sources");
            if !self.ck.err.is_empty() {
                return None;
            }
            for e in es.join(&b'\n').split(|c| b" \t\n".contains(c)).filter(|x| !x.is_empty()) {
                if e.iter().any(|c| b"*?[".contains(c)) {
                    return None;
                }
                let e = url_id(e);
                if id == e || id.starts_with(&cat(&[&e, b"/"])) {
                    return Some(true);
                }
            }
        }
        Some(false)
    }
    /// outdated_ok URL COMMIT DIR : a lock line git may be asked about: neither starts with - (an option to git ls-remote,
    /// fetch), a host DIR allows (its own allowed_hosts, else every source's and its; git's insteadOf too). None: bash's way
    fn ok(&mut self, url: &[u8], sha: &[u8], d: &[u8]) -> Option<bool> {
        if url.starts_with(b"-") || sha.starts_with(b"-") {
            return Some(false);
        }
        if !crate::check::is_url(url) {
            return Some(true);
        }
        let nf = |l: &B| l.iter().any(|c| !b" \t".contains(c));
        let mut raw: Vec<B> = self.ck.yget(&cat(&[d, b"/kit.yaml"]), b"allowed_hosts").into_iter().filter(nf).collect();
        if raw.is_empty() {
            let mut ds = if self.ck.machine.is_file() { self.ck.src_dirs_pub().ok()? } else { Vec::new() };
            ds.push(d.to_vec());
            for x in ds {
                raw.extend(self.ck.yget(&cat(&[&x, b"/kit.yaml"]), b"allowed_hosts"));
            }
        }
        if !self.ck.err.is_empty() {
            return None;
        }
        let mut hosts: Vec<B> = Vec::new();
        for l in raw.join(&b'\n').split(|&c| c == b'\n').map(|l| l.to_ascii_lowercase()) {
            if nf(&l) && !hosts.contains(&l) {
                hosts.push(l);
            }
        }
        if hosts.is_empty() {
            return Some(true);
        }
        if !(url.len() >= 8 && url[..8].eq_ignore_ascii_case(b"file:///")) && !hosts.contains(&url_host(url)) {
            return Some(false);
        }
        let real = self.git(&["ls-remote".as_ref(), "--get-url".as_ref(), bp(url).as_os_str()]).map(|o| chomp(o.stdout)).unwrap_or_default();
        Some(real.is_empty() || real == url || !crate::check::is_url(&real) || hosts.contains(&url_host(&real)))
    }
    /// remote_sha_once URL REF
    fn remote(&mut self, url: &[u8], r: &[u8]) -> B {
        if let Some(v) = self.shas.get(&(url.to_vec(), r.to_vec())) {
            return v.clone();
        }
        let u = bp(url);
        let o = if r.is_empty() {
            self.git(&["ls-remote".as_ref(), u.as_os_str(), "HEAD".as_ref()])
        } else {
            let (h, t, p) = (bp(&cat(&[b"refs/heads/", r])), bp(&cat(&[b"refs/tags/", r])), bp(&cat(&[b"refs/tags/", r, b"^{}"])));
            self.git(&["ls-remote".as_ref(), u.as_os_str(), h.as_os_str(), t.as_os_str(), p.as_os_str()])
        };
        let o = o.map(|o| o.stdout).unwrap_or_default();
        let mut v = B::new();
        let (mut b, mut t, mut p) = (B::new(), B::new(), B::new());
        for l in sh::lines(&o) {
            let f: Vec<&[u8]> = l.split(|c| b" \t".contains(c)).filter(|x| !x.is_empty()).collect();
            let (a, k) = (f.first().copied().unwrap_or(b""), f.get(1).copied().unwrap_or(b""));
            if r.is_empty() {
                if k == b"HEAD" {
                    v = a.to_vec();
                    break;
                }
            } else if k == cat(&[b"refs/heads/", r]) {
                b = a.to_vec();
            } else if k == cat(&[b"refs/tags/", r]) {
                t = a.to_vec();
            } else if k == cat(&[b"refs/tags/", r, b"^{}"]) {
                p = a.to_vec();
            }
        }
        if !r.is_empty() {
            v = if !b.is_empty() { b } else if !p.is_empty() { p } else { t };
        }
        self.shas.insert((url.to_vec(), r.to_vec()), v.clone());
        v
    }
    /// same_tree URL OLD NOW PATH : PATH and the license files at the top the same in both commits
    fn same_tree(&self, url: &[u8], old: &[u8], now: &[u8], path: &[u8]) -> bool {
        if [url, old, now].iter().any(|x| x.starts_with(b"-")) {
            return false; // (git fetch would take it as an option)
        }
        let g = self.tmp.join(crate::list::cksum(url).0.to_string());
        let gs = g.as_os_str();
        let ok = |o: Option<std::process::Output>| o.is_some_and(|o| o.status.success());
        if !g.is_dir() && !ok(self.git(&["init".as_ref(), "-q".as_ref(), "--bare".as_ref(), gs])) {
            return false;
        }
        let c = |x: &[u8]| -> std::ffi::OsString { bp(&cat(&[x, b"^{commit}"])).into_os_string() };
        let have = ok(self.git(&["-C".as_ref(), gs, "cat-file".as_ref(), "-e".as_ref(), &c(old)])) && ok(self.git(&["-C".as_ref(), gs, "cat-file".as_ref(), "-e".as_ref(), &c(now)]));
        if !have && !ok(self.git(&["-C".as_ref(), gs, "fetch".as_ref(), "-q".as_ref(), "--no-tags".as_ref(), "--depth=1".as_ref(), "--filter=blob:none".as_ref(), bp(url).as_os_str(), bp(old).as_os_str(), bp(now).as_os_str()])) {
            return false;
        }
        let p = path.strip_prefix(b"./").unwrap_or(path);
        let p: &[u8] = if p == b"." { b"" } else { p };
        let rv = |x: &[u8]| -> Option<B> {
            let o = self.git(&["-C".as_ref(), gs, "rev-parse".as_ref(), "-q".as_ref(), "--verify".as_ref(), bp(&cat(&[x, b":", p])).as_os_str()])?;
            o.status.success().then(|| chomp(o.stdout))
        };
        match (rv(old), rv(now)) {
            (Some(a), Some(b)) if a == b => {}
            _ => return false,
        }
        self.lic(gs, old) == self.lic(gs, now)
    }
    /// git -C G ls-tree X | grep -iE '<TAB>(licen[cs]e|copying)': the license files at the top
    fn lic(&self, gs: &std::ffi::OsStr, x: &[u8]) -> B {
        let o = self.git(&["-C".as_ref(), gs, "ls-tree".as_ref(), bp(x).as_os_str()]).map(|o| o.stdout).unwrap_or_default();
        let mut v = B::new();
        for l in sh::lines(&o) {
            let lo = l.to_ascii_lowercase();
            let hit = lo.iter().enumerate().any(|(i, &c)| c == b'\t' && [&b"license"[..], b"licence", b"copying"].iter().any(|w| lo[i + 1..].starts_with(w)));
            if hit {
                v.extend_from_slice(l);
                v.push(b'\n');
            }
        }
        chomp(v)
    }
}
/// is_maintainer DIR : kit.yaml lists no maintainers, or you are one
fn is_maintainer(ck: &mut Ck, d: &[u8]) -> bool {
    let m = ck.yget(&cat(&[d, b"/kit.yaml"]), b"maintainers");
    let m = chomp(m.join(&b'\n'));
    if m.is_empty() {
        return true;
    }
    let me = Command::new("git").arg("-C").arg(bp(d)).args(["config", "user.email"]).stderr(Stdio::null()).output().map(|o| chomp(o.stdout)).unwrap_or_default();
    let user = env("USER");
    let id = sh::cmd_out("id", &["-un"]).unwrap_or_default();
    let at = me.iter().position(|&c| c == b'@').map_or(&me[..], |i| &me[..i]).to_vec();
    m.split(|&c| c == b'\n').any(|l| l == &me[..] || l == &at[..] || l == &user[..] || l == &id[..])
}
/// a lock's lines as bash's while IFS=TAB read -r reads them (a last line with no new line: not read; tabs in a row one)
fn lock_rows(d: &[u8]) -> Vec<Vec<B>> {
    let full = match d.iter().rposition(|&c| c == b'\n') { Some(i) => &d[..i + 1], None => &d[..0] };
    sh::lines(full)
        .map(|l| {
            let mut f: Vec<B> = Vec::new();
            let t: &[u8] = {
                let s = l.iter().position(|&c| c != b'\t').unwrap_or(l.len());
                let e = l.iter().rposition(|&c| c != b'\t').map_or(s, |x| x + 1);
                &l[s..e.max(s)]
            };
            let mut rest = t;
            while f.len() < 6 && !rest.is_empty() {
                let i = rest.iter().position(|&c| c == b'\t').unwrap_or(rest.len());
                f.push(rest[..i].to_vec());
                rest = &rest[i..];
                rest = &rest[rest.iter().position(|&c| c != b'\t').unwrap_or(rest.len())..];
            }
            if !rest.is_empty() {
                f.push(rest.to_vec());
            }
            f.resize(7, B::new());
            f
        })
        .collect()
}

/// kit outdated [--to SOURCE] [--json] | kit outdated --diff NAME [--file PATH] [--to SOURCE] [--json]
/// the folder kit runs in (a source with kit.yaml); Windows: a junction or link resolved, as kit.ps1's Canon-Dir
fn here() -> B {
    let cd = sh::pb(&std::env::current_dir().unwrap_or_default());
    if cfg!(windows) { crate::check::real_dir(&cd).unwrap_or(cd) } else { cd }
}
pub fn outdated_main(a: &[B]) -> i32 {
    let (mut to, mut json, mut diff, mut file) = (B::new(), false, B::new(), B::new());
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--to" | b"--diff" | b"--file" => {
                if i + 1 >= a.len() {
                    return die(match a[i].as_slice() { b"--to" => "--to 後面要接來源", b"--diff" => "--diff 後面要接收來的 skill 名字", _ => "--file 後面要接檔案" }.as_bytes());
                }
                match a[i].as_slice() {
                    b"--to" => to = a[i + 1].clone(),
                    b"--diff" => diff = a[i + 1].clone(),
                    _ => file = a[i + 1].clone(),
                }
                i += 2;
            }
            b"--json" => {
                json = true;
                i += 1;
            }
            _ => return die("用法：kit outdated [--to 來源] [--json]，或 kit outdated --diff <名字> [--file <檔案>] [--json]".as_bytes()),
        }
    }
    if !diff.is_empty() {
        return outdated_diff(&diff, &to, &file, json);
    }
    if !file.is_empty() {
        return die("--file 要跟 --diff 一起用".as_bytes());
    }
    let mut ck = Ck::from_env();
    // target_dir TO (json: only with --to)
    let target = |ck: &mut Ck, to: &[u8]| -> Result<B, i32> {
        let machine = ck.machine.is_file();
        if !to.is_empty() {
            let srcs = if machine { ck.src_dirs_pub().map_err(|_| 3)? } else { Vec::new() };
            if !ck.err.is_empty() {
                return Err(3);
            }
            if let Some(d) = srcs.into_iter().find(|d| !d.is_empty() && base(d) == to) {
                return Ok(d);
            }
            if !std::fs::metadata(bp(to)).is_ok_and(|m| m.is_dir()) {
                return Err(die(&cat(&["找不到 --to ".as_bytes(), to, "（要是來源名字或資料夾）".as_bytes()])));
            }
            return crate::check::real_dir(to).ok_or(3);
        }
        if is_file(b"./kit.yaml") {
            return Ok(here());
        }
        if !machine {
            return Err(die("還沒設定：先打  kit init <網址或資料夾>".as_bytes()));
        }
        match ck.src_dirs_pub() {
            Ok(s) if ck.err.is_empty() && s.first().is_some_and(|d| !d.is_empty()) => Ok(s[0].clone()),
            _ => Err(3),
        }
    };
    let one = if json && to.is_empty() { None } else {
        match target(&mut ck, &to) {
            Ok(d) => Some(d),
            Err(3) => return fallback("outdated-odd"),
            Err(c) => return c,
        }
    };
    let ssh = env("GIT_SSH_COMMAND").is_empty() && Command::new("git").args(["config", "core.sshCommand"]).stderr(Stdio::null()).output().map(|o| o.stdout.is_empty()).unwrap_or(true);
    let Some(tmp) = crate::os::mktemp_d("kit-outd") else { return fallback("outdated-odd") };
    let mut o = Outd { ck, tmp: tmp.clone(), shas: std::collections::HashMap::new(), ssh };
    let r = if json { outdated_json(&mut o, one) } else { outdated_text(&mut o, &one.unwrap_or_default()) };
    let _ = std::fs::remove_dir_all(&tmp);
    r
}
fn short12(s: &[u8]) -> &[u8] {
    &s[..s.len().min(12)]
}
fn outdated_text(o: &mut Outd, dir: &[u8]) -> i32 {
    if !is_maintainer(&mut o.ck, dir) {
        return die("只有維護者能用 collect／outdated（kit.yaml 的 maintainers）".as_bytes());
    }
    if !o.ck.err.is_empty() {
        return fallback("outdated-odd");
    }
    let lf = cat(&[dir, b"/third_party.lock"]);
    if !is_file(&lf) {
        say(&cat(&[base(dir), " 沒有 third_party.lock（還沒用 kit collect 收過東西）".as_bytes()]));
        return 0;
    }
    let rows = lock_rows(&std::fs::read(bp(&lf)).unwrap_or_default());
    let (mut out, mut err) = (B::new(), B::new());
    let mut new = 0;
    for f in rows {
        let (n, url, path, r, sha) = (&f[0], &f[1], &f[2], &f[3], &f[4]);
        if n.is_empty() || n[0] == b'#' {
            continue;
        }
        let Some(ok) = o.allowed(url, dir) else { return fallback("outdated-odd") };
        if !ok {
            err.extend_from_slice(&cat(&[b"kit: ", n, "：".as_bytes(), &url_id(url), " 已經不在 collect_sources，不檢查\n".as_bytes()]));
            continue;
        }
        let Some(ok) = o.ok(url, sha, dir) else { return fallback("outdated-odd") };
        if !ok {
            err.extend_from_slice(&cat(&[b"kit: ", n, "：third_party.lock 的網址或 commit 不能用（以 - 開頭，或主機不在允許的清單），不檢查\n".as_bytes()]));
            continue;
        }
        let rr: &[u8] = if r == b"-" { b"" } else { r };
        let now = o.remote(url, rr);
        if now.is_empty() {
            err.extend_from_slice(&cat(&[b"kit: ", n, "：連不到 ".as_bytes(), &url_id(url), b"\n"]));
        } else if &now == sha {
            out.extend_from_slice(&cat(&[b"  ", n, "：最新（".as_bytes(), short12(sha), "）\n".as_bytes()]));
        } else if o.same_tree(url, sha, &now, path) {
            out.extend_from_slice(&cat(&[b"  ", n, "：最新（原作者改的是 repo 裡別的地方，".as_bytes(), short12(&now), "）\n".as_bytes()]));
        } else {
            out.extend_from_slice(&cat(&[b"  ", n, "：有新版本 ".as_bytes(), short12(sha), " → ".as_bytes(), short12(&now), "，打  kit collect ".as_bytes(), n, "  收新的\n".as_bytes()]));
            new += 1;
        }
    }
    if new > 0 {
        out.extend_from_slice(&cat(&["kit：".as_bytes(), new.to_string().as_bytes(), " 個有新版本\n".as_bytes()]));
    }
    if !env("QUIET").is_empty() {
        out.clear();
    }
    put(true, &err);
    put(false, &out);
    0
}
fn outdated_json(o: &mut Outd, one: Option<B>) -> i32 {
    let dirs: Vec<B> = match one {
        Some(d) => vec![d],
        None => match lock_dirs(&mut o.ck) {
            Some(u) => u,
            None => return fallback("outdated-odd"),
        },
    };
    let Some((ver, api)) = crate::tabs::version_api() else { return fallback("outdated-odd") };
    let at = crate::sh::Sh::new(crate::Kit::from_env().conf).now();
    let mut out = cat(&[b"{\n  \"kit\": ", &sh::json_s(&ver), b",\n  \"api\": ", &sh::json_s(&api), b",\n  \"at\": ", at.to_string().as_bytes(), b",\n  \"skills\": ["]);
    let mut first = true;
    for d in dirs {
        if d.is_empty() || !is_file(&cat(&[&d, b"/third_party.lock"])) || !is_maintainer(&mut o.ck, &d) {
            continue;
        }
        let rows = lock_rows(&std::fs::read(bp(&cat(&[&d, b"/third_party.lock"]))).unwrap_or_default());
        for f in rows {
            let (n, url, path, r, sha) = (&f[0], &f[1], &f[2], &f[3], &f[4]);
            if n.is_empty() || n[0] == b'#' {
                continue;
            }
            let rr: &[u8] = if r == b"-" { b"" } else { r };
            let mut now = B::new();
            let ok = match o.allowed(url, &d) {
                Some(true) => o.ok(url, sha, &d),
                x => x,
            };
            let st: &[u8] = match ok {
                None => return fallback("outdated-odd"),
                Some(false) => b"skipped",
                Some(true) => {
                    now = o.remote(url, rr);
                    if now.is_empty() {
                        b"unreachable"
                    } else if &now == sha || o.same_tree(url, sha, &now, path) {
                        b"latest"
                    } else {
                        b"new"
                    }
                }
            };
            if !first {
                out.push(b',');
            }
            first = false;
            let j = sh::json_s;
            out.extend_from_slice(&cat(&[
                b"\n    {\"source\": ", &j(base(&d)), b", \"name\": ", &j(n), b", \"url\": ", &j(url), b", \"path\": ", &j(path), b", \"ref\": ", &j(rr), b", \"commit\": ", &j(sha), b", \"now\": ", &j(&now), b", \"state\": ", &j(st), b"}",
            ]));
        }
    }
    if !o.ck.err.is_empty() {
        return fallback("outdated-odd");
    }
    out.extend_from_slice(if first { b"]\n}\n" } else { b"\n  ]\n}\n" });
    put(false, &out);
    0
}
/// { [ -f kit.yaml ] && pwd -P; [ -f "$MACHINE" ] && src_dirs; } | awk 'NF && !seen[$0]++'; None: bash's way
fn lock_dirs(ck: &mut Ck) -> Option<Vec<B>> {
    let mut v = Vec::new();
    if is_file(b"./kit.yaml") {
        v.push(here());
    }
    if ck.machine.is_file() {
        v.extend(ck.src_dirs_pub().ok()?);
    }
    let mut u: Vec<B> = Vec::new();
    // (Windows: kit.ps1's $seen, a folder named two ways once: its links resolved, case aside)
    let key = |d: &[u8]| if cfg!(windows) { crate::check::real_dir(d).unwrap_or_else(|| d.to_vec()).to_ascii_lowercase() } else { d.to_vec() };
    let mut seen: Vec<B> = Vec::new();
    for d in v {
        if d.iter().any(|c| !b" \t\n".contains(c)) && !seen.contains(&key(&d)) {
            seen.push(key(&d));
            u.push(d);
        }
    }
    Some(u)
}
const OUTDATED_DIFF_MAX: usize = 200000; // bytes of one file's diff --diff --file gives (the rest: "diff_cut": true)
/// awk's j(): \ and " escaped, the control characters dropped (outdated_diff's commits and files)
fn awk_j(s: &[u8]) -> B {
    let mut o = vec![b'"'];
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            1..=0x1f => {}
            _ => o.push(c),
        }
    }
    o.push(b'"');
    o
}
/// outdated_diff NAME TO FILE JSON : what the author changed in collected NAME's folder since it was collected: the commits
/// that touched it and its files (+/- lines), or with FILE that file's diff. A partial clone kept COLLECT_KEEP minutes under
/// $KIT_CONF/cache/outdated (its history since then without file contents, then only the contents the diff needs)
/// rm -rf P
fn rm_rf(p: &[u8]) {
    let q = bp(p);
    match std::fs::symlink_metadata(&q) {
        Ok(m) if m.is_dir() => {
            let _ = std::fs::remove_dir_all(&q);
        }
        Ok(_) => {
            let _ = std::fs::remove_file(&q);
        }
        Err(_) => {}
    }
}
fn outdated_diff(name: &[u8], to: &[u8], file: &[u8], json: bool) -> i32 {
    // (a name awk -v reads its own way or compares as a number)
    if name.contains(&b'\\') || std::str::from_utf8(name).ok().and_then(|s| s.trim().parse::<f64>().ok()).is_some() {
        return fallback("outdated-odd");
    }
    let utf8 = |x: &[u8]| std::str::from_utf8(x).is_ok();
    let va = if json { crate::tabs::version_api() } else { Some((B::new(), B::new())) };
    let Some((ver, api)) = va.filter(|(v, a)| !json || (utf8(v) && utf8(a) && utf8(name) && utf8(file))) else { return fallback("outdated-odd") };
    let mut ck = Ck::from_env();
    let dirs = if !to.is_empty() {
        match target_dir(&mut ck, to, json) {
            Ok(d) => vec![d],
            Err(3) => return fallback("outdated-odd"),
            Err(c) => return c,
        }
    } else {
        match lock_dirs(&mut ck) {
            Some(u) if ck.err.is_empty() => u,
            _ => return fallback("outdated-odd"),
        }
    };
    // the lock's first line whose first field (to its first tab) is NAME (awk -F'\t' '$1 == n')
    let (mut d, mut row) = (B::new(), None);
    for x in dirs {
        let lf = cat(&[&x, b"/third_party.lock"]);
        if x.is_empty() || !is_file(&lf) {
            continue;
        }
        let t = std::fs::read(bp(&lf)).unwrap_or_default();
        if t.contains(&0) {
            return fallback("outdated-odd");
        }
        let l = sh::lines(&t).find(|l| l.split(|&c| c == b'\t').next() == Some(name)).map(|l| cat(&[l, b"\n"]));
        if let Some(l) = l {
            row = Some(lock_rows(&l).remove(0));
            d = x;
            break;
        }
    }
    let Some(f) = row else { return die_j(json, "not_found", &cat(&["沒有收過 ".as_bytes(), name, "（來源的 third_party.lock 裡沒有它）".as_bytes()]), b"") };
    let (url, path, sha) = (f[1].clone(), f[2].clone(), f[4].clone());
    let rf: B = if f[3] == b"-" { B::new() } else { f[3].clone() };
    if json && ![&url, &path, &rf, &sha, &d].iter().all(|x| utf8(x)) {
        return fallback("outdated-odd");
    }
    let ssh = env("GIT_SSH_COMMAND").is_empty() && Command::new("git").args(["config", "core.sshCommand"]).stderr(Stdio::null()).output().map(|o| o.stdout.is_empty()).unwrap_or(true);
    let conf = crate::Kit::from_env().conf;
    let mut o = Outd { ck, tmp: PathBuf::new(), shas: std::collections::HashMap::new(), ssh };
    match o.allowed(&url, &d) {
        None => return fallback("outdated-odd"),
        Some(false) => return die_j(json, "not_allowed", &cat(&[&url_id(&url), " 已經不在 ".as_bytes(), base(&d), " 的 collect_sources".as_bytes()]), b""),
        Some(true) => {}
    }
    match o.ok(&url, &sha, &d) {
        None => return fallback("outdated-odd"),
        Some(false) => return die_j(json, "not_allowed", &cat(&[base(&d), " 的 third_party.lock 裡 ".as_bytes(), name, " 的網址或 commit 不能用（以 - 開頭，或主機不在允許的清單）".as_bytes()]), b""),
        Some(true) => {}
    }
    let now = o.remote(&url, &rf);
    if now.is_empty() {
        return die_j(json, "unreachable", &cat(&["連不到 ".as_bytes(), &url_id(&url)]), b"");
    }
    let c = cat(&[&sh::pb(&conf), b"/cache/outdated"]);
    let g = cat(&[&c, b"/", crate::list::cksum(&url).0.to_string().as_bytes()]);
    let tnow = std::time::SystemTime::now();
    if let Ok(r) = std::fs::read_dir(bp(&c)) {
        // find C -mindepth 1 -maxdepth 1 -mmin +COLLECT_KEEP -exec rm -rf {} +
        for e in r.filter_map(|e| e.ok()) {
            if std::fs::symlink_metadata(e.path()).and_then(|m| m.modified()).is_ok_and(|t| tnow.duration_since(t).is_ok_and(|x| x.as_secs_f64() > 3600.0)) {
                rm_rf(&sh::pb(&e.path()));
            }
        }
    }
    let gs = bp(&g).into_os_string();
    let gs = gs.as_os_str();
    let run = |safe: bool, a: &[&std::ffi::OsStr]| -> Option<std::process::Output> {
        if safe {
            o.git(a)
        } else {
            Command::new("git").args(a).stdin(Stdio::null()).output().ok()
        }
    };
    let ok = |x: Option<std::process::Output>| x.is_some_and(|x| x.status.success());
    let quiet = |a: &[&str]| Command::new("git").args(a).stderr(Stdio::inherit()).stdout(Stdio::null()).status().is_ok_and(|s| s.success());
    if !bp(&g).is_dir() {
        let gx = gs.to_str().map(|s| s.to_owned());
        let made = std::fs::create_dir_all(bp(&c)).is_ok()
            && gx.as_deref().is_some_and(|gx| {
                quiet(&["init", "-q", "--bare", gx])
                    && Command::new("git").arg("-C").arg(gx).args(["remote", "add", "origin"]).arg(bp(&url)).status().is_ok_and(|s| s.success())
                    && quiet(&["-C", gx, "config", "core.repositoryformatversion", "1"])
                    && quiet(&["-C", gx, "config", "extensions.partialClone", "origin"])
                    && quiet(&["-C", gx, "config", "remote.origin.promisor", "true"])
                    && quiet(&["-C", gx, "config", "remote.origin.partialclonefilter", "blob:none"])
            });
        if !made {
            rm_rf(&g);
            return die_j(json, "error", &cat(&["沒辦法在 ".as_bytes(), &c, " 開暫存的 repo".as_bytes()]), b"");
        }
    }
    let _ = std::fs::File::open(bp(&g)).and_then(|x| x.set_times(std::fs::FileTimes::new().set_modified(tnow).set_accessed(tnow)));
    let cm = |x: &[u8]| -> std::ffi::OsString { bp(&cat(&[x, b"^{commit}"])).into_os_string() };
    let has = |x: &[u8]| ok(run(false, &["-C".as_ref(), gs, "cat-file".as_ref(), "-e".as_ref(), &cm(x)]));
    let date = |x: &[u8], f: &str| run(false, &["-C".as_ref(), gs, "log".as_ref(), "-1".as_ref(), f.as_ref(), bp(x).as_os_str()]).map(|x| chomp(x.stdout)).unwrap_or_default();
    if !(has(&sha) && has(&now)) {
        let (ps, pn) = (bp(&sha), bp(&now));
        let fetch = ["-C".as_ref(), gs, "fetch".as_ref(), "-q".as_ref(), "--no-tags".as_ref(), "--depth=1".as_ref(), "--filter=blob:none".as_ref(), "origin".as_ref(), ps.as_os_str(), pn.as_os_str()];
        if !ok(run(true, &fetch)) {
            return die_j(json, "unreachable", &cat(&["從 ".as_bytes(), &url_id(&url), " 抓不到這兩個版本".as_bytes()]), b"");
        }
        let since = date(&sha, "--format=%ct");
        if let Some(s) = std::str::from_utf8(&since).ok().and_then(|s| s.parse::<i64>().ok()) {
            let sv = format!("--shallow-since={}", s - 86400);
            run(true, &["-C".as_ref(), gs, "fetch".as_ref(), "-q".as_ref(), "--no-tags".as_ref(), "--filter=blob:none".as_ref(), sv.as_ref(), "origin".as_ref(), bp(&now).as_os_str()]);
        }
    }
    let p = path.strip_prefix(b"./").unwrap_or(&path);
    let p: &[u8] = if p == b"." { b"" } else { p };
    let rel = bp(&cat(&[b"--relative=", p])).into_os_string();
    let lic = o.lic(gs, &sha) != o.lic(gs, &now);
    let diff_args = |extra: &[&std::ffi::OsStr]| -> Vec<std::ffi::OsString> {
        let mut v: Vec<std::ffi::OsString> = vec!["-C".into(), gs.to_owned(), "-c".into(), "core.quotePath=false".into(), "diff".into(), "--no-renames".into()];
        v.extend(extra.iter().map(|x| x.to_os_string()));
        if !p.is_empty() {
            v.push(rel.clone());
        }
        v.push(bp(&sha).into_os_string());
        v.push(bp(&now).into_os_string());
        v
    };
    let say_on = env("QUIET").is_empty();
    if !file.is_empty() {
        if cat(&[b"/", file, b"/"]).windows(4).any(|w| w == b"/../") {
            return die_j(json, "error", "--file 不能有 ..".as_bytes(), b"");
        }
        let mut a = diff_args(&["--no-color".as_ref()]);
        a.push("--".into());
        a.push(bp(&if p.is_empty() { file.to_vec() } else { cat(&[p, b"/", file]) }).into_os_string());
        let a: Vec<&std::ffi::OsStr> = a.iter().map(|x| x.as_os_str()).collect();
        let mut out = run(true, &a).map(|x| x.stdout).unwrap_or_default();
        let cut = out.len() > OUTDATED_DIFF_MAX;
        // (bash's ${#out} counts characters in its locale, $(…) drops NUL bytes: only ASCII is the same here)
        if out.contains(&0) || (cut && !out.is_ascii()) || (json && !utf8(&out)) {
            return fallback("outdated-odd");
        }
        out.truncate(OUTDATED_DIFF_MAX);
        if !json {
            put(false, &out);
            if cut && say_on {
                put(false, &cat(&["（太長，只印前 ".as_bytes(), OUTDATED_DIFF_MAX.to_string().as_bytes(), " 個字元）\n".as_bytes()]));
            }
            return 0;
        }
        let j = sh::json_s;
        put(false, &cat(&[b"{\"kit\": ", &j(&ver), b", \"api\": ", &j(&api), b", \"name\": ", &j(name), b", \"file\": ", &j(file), b", \"commit\": ", &j(&sha), b", \"now\": ", &j(&now), b", \"diff\": ", &j(&out), b", \"diff_cut\": ", if cut { b"true" } else { b"false" }, b"}\n"]));
        return 0;
    }
    let (range, pp) = (bp(&cat(&[&sha, b"..", &now])).into_os_string(), bp(p).into_os_string());
    let mut lg: Vec<&std::ffi::OsStr> = vec!["-C".as_ref(), gs, "log".as_ref(), "--no-merges".as_ref(), "-n".as_ref(), "100".as_ref(), "--format=%H%x09%cs%x09%s".as_ref(), &range, "--".as_ref()];
    if !p.is_empty() {
        lg.push(&pp);
    }
    let cs = chomp(run(false, &lg).map(|x| x.stdout).unwrap_or_default());
    // the files: status from the trees alone, +/- lines from the contents (fetched now, only these files)
    let ns = diff_args(&["--name-status".as_ref()]);
    let ns = run(false, &ns.iter().map(|x| x.as_os_str()).collect::<Vec<_>>()).map(|x| x.stdout).unwrap_or_default();
    let nm = diff_args(&["--numstat".as_ref()]);
    let nm = run(true, &nm.iter().map(|x| x.as_os_str()).collect::<Vec<_>>()).map(|x| x.stdout).unwrap_or_default();
    let tabs = |l: &[u8]| -> Vec<B> { l.split(|&c| c == b'\t').map(|x| x.to_vec()).collect() };
    let fld = |f: &Vec<B>, i: usize| f.get(i).cloned().unwrap_or_default();
    let (mut order, mut st, mut ad, mut rm) = (Vec::<B>::new(), std::collections::HashMap::new(), std::collections::HashMap::new(), std::collections::HashMap::new());
    for l in sh::lines(&ns) {
        let f = tabs(l);
        let k = fld(&f, 1);
        st.insert(k.clone(), fld(&f, 0).first().map(|&c| vec![c]).unwrap_or_default());
        order.push(k);
    }
    for l in sh::lines(&nm) {
        let f = tabs(l);
        ad.insert(fld(&f, 2), fld(&f, 0));
        rm.insert(fld(&f, 2), fld(&f, 1));
    }
    let mut fs = B::new();
    for k in &order {
        let dash = b"-".to_vec();
        fs.extend_from_slice(&cat(&[&st[k], b"\t", ad.get(k).unwrap_or(&dash), b"\t", rm.get(k).unwrap_or(&dash), b"\t", k, b"\n"]));
    }
    let fs = chomp(fs);
    let csl: Vec<Vec<B>> = if cs.is_empty() { Vec::new() } else { cs.split(|&c| c == b'\n').map(tabs).collect() };
    let fsl: Vec<Vec<B>> = if fs.is_empty() { Vec::new() } else { fs.split(|&c| c == b'\n').map(tabs).collect() };
    let mut out = B::new();
    if !json {
        let sy = |out: &mut B, m: &[u8]| {
            if say_on {
                out.extend_from_slice(&cat(&[m, b"\n"]));
            }
        };
        sy(&mut out, &cat(&[name, "：".as_bytes(), &date(&sha, "--format=%cs"), " 的版本（".as_bytes(), short12(&sha), "）→ 原作者 ".as_bytes(), &date(&now, "--format=%cs"), "（".as_bytes(), short12(&now), "）".as_bytes()]));
        for f in &csl {
            let h = fld(f, 0);
            out.extend_from_slice(&cat(&[b"  ", &fld(f, 1), b"  ", &h[..h.len().min(7)], b"  ", &fld(f, 2), b"\n"]));
        }
        for f in &fsl {
            out.extend_from_slice(&cat(&[b"  ", &fld(f, 0), b"  +", &fld(f, 1), b" -", &fld(f, 2), b"  ", &fld(f, 3), b"\n"]));
        }
        if lic {
            sy(&mut out, "  原作者的授權檔也改了".as_bytes());
        }
        if cs.is_empty() && fs.is_empty() && !lic {
            sy(&mut out, "  這個資料夾沒有改".as_bytes());
        }
        sy(&mut out, &cat(&["看一個檔：kit outdated --diff ".as_bytes(), name, " --file <檔案>；要收新版：kit collect ".as_bytes(), name, b" --to ", base(&d)]));
        put(false, &out);
        return 0;
    }
    let j = sh::json_s;
    out.extend_from_slice(&cat(&[
        b"{\"kit\": ", &j(&ver), b", \"api\": ", &j(&api), b", \"source\": ", &j(base(&d)), b", \"name\": ", &j(name), b", \"url\": ", &j(&url), b", \"path\": ", &j(&path),
        b", \"ref\": ", &j(&rf), b", \"commit\": ", &j(&sha), b", \"commit_date\": ", &j(&date(&sha, "--format=%cs")), b", \"now\": ", &j(&now),
        b", \"now_date\": ", &j(&date(&now, "--format=%cs")), b", \"license\": ", if lic { b"true" } else { b"false" }, b",\n \"commits\": [",
    ]));
    let mut n = 0;
    for f in csl.iter().filter(|f| f.len() >= 3) {
        out.extend_from_slice(&cat(&[if n > 0 { b"," } else { b"" }, b"\n  {\"commit\": ", &awk_j(&f[0]), b", \"date\": ", &awk_j(&f[1]), b", \"subject\": ", &awk_j(&f[2]), b"}"]));
        n += 1;
    }
    out.extend_from_slice(b"],\n \"files\": [");
    let k = |v: &[u8]| -> B { if !v.is_empty() && v.iter().all(|c| c.is_ascii_digit()) { v.to_vec() } else { b"null".to_vec() } };
    let mut n = 0;
    for f in fsl.iter().filter(|f| f.len() >= 4) {
        out.extend_from_slice(&cat(&[if n > 0 { b"," } else { b"" }, b"\n  {\"path\": ", &awk_j(&f[3]), b", \"status\": ", &awk_j(&f[0]), b", \"added\": ", &k(&f[1]), b", \"removed\": ", &k(&f[2]), b"}"]));
        n += 1;
    }
    out.extend_from_slice(b"]}\n");
    put(false, &out);
    0
}

#[cfg(test)]
mod t {
    #[test]
    fn small() {
        assert_eq!(super::replace(b"a\\\\\\\"b", b"\\\\", b"\\"), b"a\\\\\"b");
        assert!(super::has_cjk("中".as_bytes()) && !super::has_cjk(b"abc"));
        assert_eq!(super::first_version(b"node v16.2.0\n"), b"16.2.0");
        assert_eq!(super::first_version(b"x 12 3.4.\n1.2"), b"3.4");
        assert_eq!(super::first_version(b"1..2 v9"), b"");
        assert_eq!(super::url_id(b"https://u@git.example.org/a/b.git/"), b"git.example.org/a/b");
        assert_eq!(super::url_id(b"git@git.example.org:a/b.git"), b"git.example.org/a/b");
        assert_eq!(super::url_id(b"file:///tmp/up"), b"/tmp/up");
        assert!(super::pkg_ok(b"brew", b"node@20") && !super::pkg_ok(b"apt", b"node@20") && super::pkg_ok(b"scoop", b"extras/x") && !super::pkg_ok(b"brew", b"u/t/x"));
    }
}
