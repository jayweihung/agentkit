//! kit describe, kit new, kit tools (#291): the bytes, files and exit codes of unix/kit's cmd_describe, cmd_new, cmd_tools.
//! Not done here (exit 3, nothing written or said yet, unix/kit does it): what bash does in ways kit-rs does not copy byte for
//! byte, each a [code] of tests/rs-todo.txt.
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
    p.rsplit(|&c| c == b'/').next().unwrap_or(p)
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
fn item_desc(k: &[u8], f: &[u8]) -> Option<B> {
    let d = std::fs::read(bp(f)).unwrap_or_default();
    match k {
        b"rule" => {
            // grep -m 1 '^# ' | sed 's/^# *//' | tr -d '\r' (grep in the locale: a file not UTF-8 is binary to it)
            if d.contains(&0) || std::str::from_utf8(&d).is_err() {
                return None;
            }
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
        let Ok(av) = ck.available() else { return fallback("describe-odd") };
        if !ck.err.is_empty() || av.iter().any(|x| odd_word(x) || x.contains(&b'\\')) {
            return fallback("describe-odd"); // (machine.yaml's errors said each time it is read; a name bash splits or globs)
        }
        let mut o = B::new();
        for i in &av {
            let c = i.iter().position(|&c| c == b':').unwrap_or(0);
            let (k, n) = (&i[..c], &i[c + 1..]);
            let Ok(Some(p)) = ck.find_item(k, n) else { continue };
            let Some(t) = item_desc(k, &p) else { return fallback("describe-odd") };
            if t.is_empty() || has_cjk(&t) {
                continue;
            }
            let rel = item_path(b"", k, n).unwrap_or_default();
            let d = &p[..p.len() - rel.len()];
            if d.contains(&b'\n') || d.contains(&0x1f) {
                return fallback("describe-odd");
            }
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
        _ => return fallback("describe-odd"),
    };
    let Some(p) = p else { return die(&cat(&["找不到 ".as_bytes(), k, b":", n, "（kit 的來源裡沒有）".as_bytes()])) };
    let Some(orig) = item_desc(k, &p) else { return fallback("describe-odd") };
    if orig.is_empty() {
        return die(&cat(&[k, b":", n, " 沒有說明可以翻".as_bytes()]));
    }
    // t=$(printf '%s' "$3" | tr '\t\r\n' '   ' | sed 's/^ *//; s/ *$//') (sed in the locale: not UTF-8, its own way)
    if std::str::from_utf8(&a[2]).is_err() {
        return fallback("describe-odd");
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
    let f = cat(&[&d, b"/", DESC_ZH]);
    let tmp = cat(&[&f, b".kit-tmp"]);
    // the lines but this item's (awk -F'\t' '$1 != k', CR then taken out), the new one; LC_ALL=C sort
    let mut ls: Vec<B> = Vec::new();
    match std::fs::symlink_metadata(bp(&f)).and_then(|_| std::fs::metadata(bp(&f))) {
        Ok(m) if m.is_file() => {
            let Ok(old) = std::fs::read(bp(&f)) else { return fallback("describe-odd") };
            if old.contains(&0) || k.contains(&b'\\') || n.contains(&b'\\') {
                return fallback("describe-odd"); // (awk -v reads a \ its way)
            }
            let key = cat(&[k, b":", n]);
            for l in sh::lines(&old) {
                if l.split(|&c| c == b'\t').next().unwrap_or(b"") != &key[..] {
                    ls.push(l.iter().copied().filter(|&c| c != b'\r').collect());
                }
            }
        }
        Ok(_) => return fallback("describe-odd"), // (a folder: mv puts it in there)
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return fallback("describe-odd"),
    }
    ls.push(cat(&[k, b":", n, b"\t", &desc_hash(&orig), b"\t", &t]));
    ls.sort();
    let mut o = B::new();
    for l in ls {
        o.extend_from_slice(&l);
        o.push(b'\n');
    }
    if std::fs::write(bp(&tmp), &o).is_err() {
        let _ = std::fs::remove_file(bp(&tmp));
        return fallback("describe-odd"); // (the shell's own words for it)
    }
    if std::fs::rename(bp(&tmp), bp(&f)).is_err() {
        let _ = std::fs::remove_file(bp(&tmp));
        return fallback("describe-odd");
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

/// kit new KIND NAME [--to T] : the skeleton (--from, --config, --look: 3, bash's)
pub fn new_main(a: &[B]) -> i32 {
    if a.iter().any(|x| x == b"--look" || x.contains(&b'\n')) {
        return fallback("new-odd"); // (--look: its JSON; a new line: grep -F's patterns)
    }
    let (mut kind, mut name, mut from, mut to, mut config) = (B::new(), B::new(), None::<B>, B::new(), None::<B>);
    let mut i = 0;
    while i < a.len() {
        let x = &a[i];
        match x.as_slice() {
            b"--from" | b"--to" => {
                if i + 1 >= a.len() {
                    return die(if x == b"--from" { "--from 後面要接資料夾" } else { "--to 後面要接來源" }.as_bytes());
                }
                if x == b"--from" {
                    from = Some(a[i + 1].clone()).filter(|f| !f.is_empty()); // (FROM empty: the skeleton)
                } else {
                    to = a[i + 1].clone();
                }
                i += 2;
            }
            b"--config" => {
                if i + 1 >= a.len() {
                    return die("--config 後面要接檔案（或 - 從標準輸入讀）".as_bytes());
                }
                config = Some(a[i + 1].clone());
                i += 2;
            }
            b"--force" => i += 1,
            _ => {
                if name.is_empty() && kind.is_empty() && KINDS.contains(&x.as_slice()) {
                    kind = x.clone();
                } else if name.is_empty() {
                    name = x.clone();
                } else {
                    return die(&cat(&["多了一個參數：".as_bytes(), x]));
                }
                i += 1;
            }
        }
    }
    if config.is_some_and(|c| !c.is_empty()) {
        return fallback("new-odd"); // (mcp_new_config: bash's)
    }
    if kind.is_empty() || name.is_empty() {
        return die("用法：kit new rule|skill|mcp|agent <名字> [--from 本機資料夾] [--to 來源]".as_bytes());
    }
    if !sh::valid_name(&name) {
        return die(&cat(&["名字只能用小寫英文、數字和 -：".as_bytes(), &name]));
    }
    let mut ck = Ck::from_env();
    let machine = ck.machine.is_file();
    // target_dir: --to a source's name or a folder, else the folder here with kit.yaml, else the first source
    let dir = if !to.is_empty() {
        let srcs = if machine { ck.src_dirs_pub() } else { Ok(Vec::new()) };
        let Ok(srcs) = srcs.map_err(|_| ()).and_then(|s| if ck.err.is_empty() { Ok(s) } else { Err(()) }) else { return fallback("new-odd") };
        match srcs.into_iter().find(|d| !d.is_empty() && base(d) == &to[..]) {
            Some(d) => d,
            None => {
                if !std::fs::metadata(bp(&to)).is_ok_and(|m| m.is_dir()) {
                    return die(&cat(&["找不到 --to ".as_bytes(), &to, "（要是來源名字或資料夾）".as_bytes()]));
                }
                let Some(d) = crate::check::real_dir(&to) else { return fallback("new-odd") };
                d
            }
        }
    } else if is_file(b"./kit.yaml") {
        sh::pb(&std::env::current_dir().unwrap_or_default())
    } else {
        if !machine {
            return die("還沒設定：先打  kit init <網址或資料夾>".as_bytes());
        }
        match ck.src_dirs_pub() {
            Ok(s) if ck.err.is_empty() && s.first().is_some_and(|d| !d.is_empty()) => s[0].clone(),
            _ => return fallback("new-odd"),
        }
    };
    let dst = item_path(&dir, &kind, &name).unwrap_or_default();
    if std::fs::metadata(bp(&dst)).is_ok() {
        return die(&cat(&[base(&dir), " 已經有 ".as_bytes(), &kind, b":", &name, "（要更新用 kit update）".as_bytes()]));
    }
    if machine {
        match ck.find_item(&kind, &name) {
            Ok(_) if !ck.err.is_empty() => return fallback("new-odd"),
            Ok(Some(f)) => return die(&cat(&["名字重複：別的來源已經有 ".as_bytes(), &kind, b":", &name, "（".as_bytes(), &f, "）".as_bytes()])),
            Ok(None) => {}
            Err(_) => return fallback("new-odd"),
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
        return die(&cat(&["沒辦法寫 ".as_bytes(), &dst]));
    }
    say(&cat(&["已建立 ".as_bytes(), dst.strip_prefix(&cat(&[&dir, b"/"])[..]).unwrap_or(&dst), "（在 ".as_bytes(), base(&dir), "），打開它寫內容".as_bytes()]));
    new_check(&mut ck, &dir);
    0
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
            None => return fallback("new-odd"),
        }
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
            return fallback("new-odd");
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
            let Ok(data) = std::fs::read(bp(&f)) else { return fallback("new-odd") };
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
        let Ok(data) = std::fs::read(bp(&f)) else { return fallback("new-odd") };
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
        return die(&cat(&["沒辦法寫 ".as_bytes(), dst])); // shortcut: bash's cp says its own words here (a folder it cannot write), rare
    }
    let h = if kind == b"skill" { dir_hash(&dst[..dst.len() - b"/SKILL.md".len()]) } else { std::fs::read(bp(dst)).ok().map(|d| crate::list::cksum(&d).0.to_string().into_bytes()) };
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
/// check_dirs DIR, its words not said: problems, a warning (a case kit-rs leaves to bash: bash's kit check, KIT_RS=off)
fn new_check(ck: &mut Ck, dir: &[u8]) {
    let bad = match ck.check_dirs(&[dir.to_vec()]) {
        Ok(()) => ck.probs > 0,
        Err(_) => {
            let sh = env("KIT_RS_SH");
            sh.is_empty()
                || !Command::new(bp(&sh)).arg("check").arg(bp(dir)).env("KIT_RS", "off").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
        }
    };
    if bad {
        warn("kit check 有問題，送出前請先打  kit check  看看".as_bytes());
    }
}

// ---------- kit tools ----------
/// tool_os: KIT_OS, else uname -s
fn tool_os() -> B {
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
/// pkg_ok MANAGER PACKAGE : a plain package name for that manager
fn pkg_ok(m: &[u8], p: &[u8]) -> bool {
    let p = if m == b"scoop" && (p.starts_with(b"main/") || p.starts_with(b"extras/") || p.starts_with(b"versions/")) { &p[p.iter().position(|&c| c == b'/').unwrap_or(0) + 1..] } else { p };
    if p.is_empty() || !p[0].is_ascii_alphanumeric() {
        return false;
    }
    let extra: &[u8] = if m == b"brew" { b"@._+-" } else { b"._+-" };
    p.iter().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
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

/// a word bash takes for its own (a builtin, a keyword, a function of unix/kit): command -v says no path for it
fn bash_word(b: &[u8], script: &[u8]) -> bool {
    const W: &[&str] = &[
        "alias", "bg", "bind", "break", "builtin", "caller", "cd", "command", "compgen", "complete", "compopt", "continue", "declare", "dirs", "disown", "echo", "enable", "eval", "exec", "exit", "export", "false", "fc", "fg",
        "getopts", "hash", "help", "history", "jobs", "kill", "let", "local", "logout", "mapfile", "popd", "printf", "pushd", "pwd", "read", "readarray", "readonly", "return", "set", "shift", "shopt", "source", "suspend",
        "test", "times", "trap", "true", "type", "typeset", "ulimit", "umask", "unalias", "unset", "wait", "if", "then", "else", "elif", "fi", "case", "esac", "for", "select", "while", "until", "do", "done", "in",
        "function", "time", "coproc",
    ];
    W.iter().any(|w| w.as_bytes() == b) || sh::index_of(script, &cat(&[b"\n", b, b"()"])).is_some() || sh::index_of(script, &cat(&[b"\n", b, b" ()"])).is_some()
}

/// kit tools : each program kit has a recipe for, the version here, kit's install command
#[cfg(unix)]
pub fn tools_main(a: &[B]) -> i32 {
    let _ = a; // (cmd_tools takes no words: any are left as they are)
    let mut ck = Ck::from_env();
    let Some(lib) = ck.lib.clone() else { return fallback("tools-odd") };
    let lib = sh::pb(&lib);
    let script = std::fs::read(bp(&env("KIT_RS_SH"))).unwrap_or_default();
    let srcs = if ck.machine.is_file() {
        match ck.src_dirs_pub() {
            Ok(s) if ck.err.is_empty() => s,
            _ => return fallback("tools-odd"),
        }
    } else {
        Vec::new()
    };
    let own = [cat(&[&lib, b"/tools"]), cat(&[&lib, b"/../tools"])];
    // tool_names: the sources' tools/*.yaml, then kit's own; once each, a good name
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
                if n.contains(&b'\n') {
                    return fallback("tools-odd");
                }
                if !names.contains(&n) {
                    names.push(n);
                }
            }
        }
    }
    names.retain(|n| tool_ok_name(n));
    let os = tool_os();
    let mut o = B::new();
    for n in &names {
        // tool_file: kit's own first, else the first source's
        let f = own.iter().map(|d| cat(&[d, b"/", n, b".yaml"])).chain(srcs.iter().map(|d| cat(&[d, b"/tools/", n, b".yaml"]))).find(|f| is_file(f));
        let Some(f) = f else { continue };
        let data = std::fs::read(bp(&f)).unwrap_or_default();
        let (ly, e) = yaml(&f, &data, false);
        if e.is_some() {
            return fallback("tools-odd"); // (yaml's errors said each time it reads it)
        }
        let get = |k: &[u8]| -> Vec<B> {
            let (a, b) = (cat(&[k, b"\t"]), cat(&[k, b"[]\t"]));
            ly.iter().filter_map(|x| x.strip_prefix(&a[..]).or_else(|| x.strip_prefix(&b[..])).map(|v| v.to_vec())).collect()
        };
        // tool_have: each bin (bash's for b in $bins: split on blanks), the first a version comes from
        let bins = chomp(get(b"bin").join(&b'\n'));
        let bins = if bins.is_empty() { n.clone() } else { bins };
        if bins.iter().any(|c| b"*?[".contains(c)) {
            return fallback("tools-odd");
        }
        let mut have = B::new();
        for b in bins.split(|c| b" \t\n".contains(c)).filter(|b| !b.is_empty()) {
            if !bin_ok(b) {
                continue;
            }
            if bash_word(b, &script) {
                return fallback("tools-odd");
            }
            let Some(p) = sh::in_path(&String::from_utf8_lossy(b)) else { continue };
            let p = sh::pb(&p);
            if !p.starts_with(b"/") || probe::clt_stub(&os, &p) {
                continue;
            }
            let Some(out) = probe::version(&p) else { return fallback("tools-odd") };
            let v = first_version(&out);
            if !v.is_empty() {
                have = v;
                break;
            }
        }
        // tool_cmd: the first "manager package" this machine can use, kit's own command for it
        let mut cmd = B::new();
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
                b"apt" => sh::cmd_out("id", &["-u"]).is_some_and(|u| u == b"0") && sh::in_path("apt-get").is_some(),
                b"pip" => sh::in_path("python3").is_some_and(|p| !probe::clt_stub(&os, &sh::pb(&p))),
                _ => false,
            };
            if !ok {
                continue;
            }
            let ws: Vec<&[u8]> = match m {
                b"brew" => vec![b"brew", b"install", p],
                b"apt" => vec![b"apt-get", b"install", b"-y", p],
                b"pip" => vec![b"python3", b"-m", b"pip", b"install", b"--user", b"--only-binary=:all:", p],
                b"winget" => vec![b"winget", b"install", b"--id", p, b"-e", b"--scope", b"user", b"--accept-source-agreements", b"--accept-package-agreements"],
                _ => vec![b"scoop", b"install", p],
            };
            cmd = ws.join(&b' ');
            break;
        }
        let pad = |s: &[u8], w: usize| -> B { cat(&[s, &vec![b' '; w.saturating_sub(s.len())]]) };
        let h = if have.is_empty() { "（沒有）".as_bytes().to_vec() } else { have };
        let c = if cmd.is_empty() { "（這台沒有可以用的安裝方式）".as_bytes().to_vec() } else { cmd };
        o.extend_from_slice(&cat(&[&pad(n, 8), b" ", &pad(&h, 12), b" ", &c, b"\n"]));
    }
    put(false, &o);
    0
}
#[cfg(not(unix))]
pub fn tools_main(_: &[B]) -> i32 {
    fallback("tools-odd")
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
        let lic = |x: &[u8]| -> B {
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
        };
        lic(old) == lic(now)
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

/// kit outdated [--to SOURCE] [--json] (--diff: 3, bash's)
pub fn outdated_main(a: &[B]) -> i32 {
    let (mut to, mut json, mut diff, mut file) = (B::new(), false, false, false);
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--to" | b"--diff" | b"--file" => {
                if i + 1 >= a.len() {
                    return die(match a[i].as_slice() { b"--to" => "--to 後面要接來源", b"--diff" => "--diff 後面要接收來的 skill 名字", _ => "--file 後面要接檔案" }.as_bytes());
                }
                match a[i].as_slice() {
                    b"--to" => to = a[i + 1].clone(),
                    b"--diff" => diff = !a[i + 1].is_empty(),
                    _ => file = !a[i + 1].is_empty(),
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
    if diff {
        return fallback("outdated-odd"); // (outdated_diff: bash's)
    }
    if file {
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
            return Ok(sh::pb(&std::env::current_dir().unwrap_or_default()));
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
    let tmp = std::env::temp_dir().join(format!("kit-outd.rs{}", std::process::id()));
    if std::fs::create_dir_all(&tmp).is_err() {
        return fallback("outdated-odd");
    }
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
        None => {
            let mut v = Vec::new();
            if is_file(b"./kit.yaml") {
                v.push(sh::pb(&std::env::current_dir().unwrap_or_default()));
            }
            if o.ck.machine.is_file() {
                match o.ck.src_dirs_pub() {
                    Ok(s) => v.extend(s),
                    Err(_) => return fallback("outdated-odd"),
                }
            }
            let mut u: Vec<B> = Vec::new();
            for d in v {
                if d.iter().any(|c| !b" \t\n".contains(c)) && !u.contains(&d) {
                    u.push(d);
                }
            }
            u
        }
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
            let st: &[u8] = match o.allowed(url, &d) {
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

#[cfg(test)]
mod t {
    #[test]
    fn small() {
        assert_eq!(super::replace(b"a\\\\\\\"b", b"\\\\", b"\\"), b"a\\\\\"b");
        assert!(super::has_cjk("中".as_bytes()) && !super::has_cjk(b"abc"));
        assert_eq!(super::first_version(b"node v16.2.0\n"), b"16.2.0");
        assert_eq!(super::first_version(b"x 12 3.4.\n1.2"), b"3.4");
        assert_eq!(super::first_version(b"1..2 v9"), b"");
        assert_eq!(super::url_id(b"https://u@github.com/a/b.git/"), b"github.com/a/b");
        assert_eq!(super::url_id(b"git@github.com:a/b.git"), b"github.com/a/b");
        assert_eq!(super::url_id(b"file:///tmp/up"), b"/tmp/up");
        assert!(super::pkg_ok(b"brew", b"node@20") && !super::pkg_ok(b"apt", b"node@20") && super::pkg_ok(b"scoop", b"extras/x") && !super::pkg_ok(b"brew", b"u/t/x"));
    }
}
