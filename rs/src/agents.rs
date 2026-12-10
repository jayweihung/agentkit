//! kit tab show ID --json, kit agents --json, kit agent NAME add|rm|delete (#291): the bytes, files and exit codes of unix/kit's
//! cmd_tab show, cmd_agents, cmd_agent and agent_delete. Not done here (3, nothing written or said): kit tab show's text, a
//! source or kit.yaml bash reads in its own way (its errors said), names bash would split or glob.

use crate::check::{is_file, real_dir, yaml, Ck};
use crate::sh::{self, json_s, lines, put, B};
use crate::task_w::fallback;
use std::path::{Path, PathBuf};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    sh::p(b)
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn tab_null(s: &[u8]) -> B {
    if s.is_empty() {
        b"null".to_vec()
    } else {
        json_s(s)
    }
}
/// a word bash's for x in $(…) would split or glob
fn odd_word(x: &[u8]) -> bool {
    x.iter().any(|c| b" \t\n*?[".contains(c))
}
/// the stop of a command: "kit: M" on stderr (and, --json, its error on stdout), exit 1
fn die(json: bool, code: &str, m: &[u8]) -> i32 {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
    if json {
        put(false, &cat(&[b"{\"error\": {\"code\": ", &json_s(code.as_bytes()), b", \"message\": ", &json_s(m), b"}}\n"]));
    }
    1
}

/// fm_of FILE : yaml.awk's frontmatter lines, and whether it read them all (its exit 0)
fn fm_of(f: &[u8]) -> (Vec<B>, bool) {
    match std::fs::read(bp(f)) {
        Ok(d) => {
            let (l, e) = yaml(f, &d, true);
            (l, e.is_none())
        }
        Err(_) => (Vec::new(), false),
    }
}
/// fm_val FM KEY : KEY's values
fn fm_val(fm: &[B], k: &[u8]) -> Vec<B> {
    let (a, b) = (cat(&[k, b"\t"]), cat(&[k, b"[]\t"]));
    fm.iter().filter_map(|l| if l.starts_with(&a) { Some(l[a.len()..].to_vec()) } else if l.starts_with(&b) { Some(l[b.len()..].to_vec()) } else { None }).collect()
}
/// json_arr : ["a", "b"] of the values not empty
fn json_arr(v: &[B]) -> B {
    let x: Vec<B> = v.iter().filter(|x| !x.is_empty()).map(|x| json_s(x)).collect();
    cat(&[b"[", &x.join(&b", "[..]), b"]"])
}

/// the folder a tab ran in, kit's own for it (dir_root: the nearest at or above it with .agentkit, not / or home); None: bash's way
fn tab_folder(dir: &[u8]) -> Option<B> {
    if !dir.starts_with(b"/") {
        return None; // (no dir, a relative one: cd's own way)
    }
    let Some(d) = real_dir(dir) else { return Some(B::new()) };
    let home = env("HOME");
    let h = real_dir(&home).unwrap_or(home);
    let d0 = d.clone();
    let mut a = d;
    while a != b"/" && a != h {
        if is_file(&cat(&[&a, b"/.agentkit"])) {
            return Some(a);
        }
        a = match a.iter().rposition(|&c| c == b'/') {
            Some(0) => b"/".to_vec(),
            Some(i) => a[..i].to_vec(),
            None => break,
        };
    }
    // (the folder itself home or /: dir_root gives it, tab_folder looks there)
    Some(if is_file(&cat(&[&d0, b"/.agentkit"])) { d0 } else { B::new() })
}
/// dir_lines DIR : its .agentkit's (not:)kind:name lines, each once
fn dir_lines(d: &[u8], marks: bool) -> Vec<B> {
    let Ok(x) = std::fs::read(bp(&cat(&[d, b"/.agentkit"]))) else { return Vec::new() };
    let mut v: Vec<B> = Vec::new();
    for l in lines(&x) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let r = if marks { l } else { l.strip_prefix(b"not:").unwrap_or(l) };
        let kinds: &[&[u8]] = if marks { &[b"agent:", b"tool:"] } else { &[b"rule:", b"skill:", b"mcp:", b"plugin:"] };
        let ok = kinds.iter().any(|k| r.starts_with(k) && r.len() > k.len() && !r[k.len()..].contains(&b' '));
        if ok && (marks || !v.contains(&l.to_vec())) {
            v.push(l.to_vec());
        }
    }
    v
}
/// cksum's first number of S (placed_copy's name)
fn placed_copy(conf: &Path, d: &[u8]) -> PathBuf {
    conf.join("placed").join(format!("{}.md", crate::list::cksum(d).0))
}
/// dir_items DIR : what the folder has: the placed agent's (less the ones you took out), then what you added; None: bash's way
fn dir_items(ck: &mut Ck, conf: &Path, d: &[u8]) -> Option<Vec<B>> {
    let dl = dir_lines(d, false);
    let nots: Vec<B> = dl.iter().filter_map(|l| l.strip_prefix(b"not:").map(|x| x.to_vec())).collect();
    let own: Vec<B> = dl.iter().filter(|l| !l.starts_with(b"not:")).cloned().collect();
    let mut v: Vec<B> = Vec::new();
    // placed_file: the agent kit place put there (its file, else kit's copy)
    let ag = dir_lines(d, true).into_iter().find_map(|l| l.strip_prefix(b"agent:").map(|x| x.to_vec()));
    if let Some(a) = ag {
        let mut f = ck.find_item(b"agent", &a).ok()?.filter(|f| fm_of(f).1);
        if f.is_none() {
            let c = placed_copy(conf, d);
            f = c.is_file().then(|| sh::pb(&c));
        }
        if let Some(f) = f {
            let fm = fm_of(&f).0;
            for (k, key) in [(&b"rule"[..], &b"rules"[..]), (b"skill", b"skills"), (b"mcp", b"mcp"), (b"plugin", b"plugins")] {
                for x in fm_val(&fm, key) {
                    for n in x.split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()) {
                        if n.iter().any(|c| b"*?[".contains(c)) {
                            return None;
                        }
                        if ck.find_item(k, n).ok()?.is_some() {
                            let i = cat(&[k, b":", n]);
                            if !nots.contains(&i) {
                                v.push(i);
                            }
                        }
                    }
                }
            }
        }
    }
    v.extend(own);
    let mut o: Vec<B> = Vec::new();
    for x in v {
        if !x.iter().all(|c| matches!(c, b' ' | b'\t')) && !o.contains(&x) {
            o.push(x);
        }
    }
    Some(o)
}
/// tab_kinds : kind:name lines (one : only) as JSON objects, not escaped (as bash's)
fn tab_kinds(v: &[B]) -> B {
    let mut o = B::new();
    for l in v {
        let f: Vec<&[u8]> = l.split(|&c| c == b':').collect();
        if f.len() == 2 {
            o.extend_from_slice(&cat(&[if o.is_empty() { b"" } else { b", " }, b"{\"kind\": \"", f[0], b"\", \"name\": \"", f[1], b"\"}"]));
        }
    }
    o
}
/// IFS=TAB read -r A B C (runs of tabs one, none at the ends)
fn read3(l: &[u8]) -> [B; 3] {
    let mut o: [B; 3] = Default::default();
    let mut s = &l[l.iter().take_while(|&&c| c == b'\t').count()..];
    for (k, x) in o.iter_mut().enumerate() {
        if k == 2 {
            let e = s.len() - s.iter().rev().take_while(|&&c| c == b'\t').count();
            *x = s[..e].to_vec();
            break;
        }
        let e = s.iter().position(|&c| c == b'\t').unwrap_or(s.len());
        *x = s[..e].to_vec();
        s = &s[e..];
        s = &s[s.iter().take_while(|&&c| c == b'\t').count()..];
    }
    o
}

/// kit tab show ID --json : 0, 1 (its error said); 3: bash's (its text, words it says itself)
pub fn tab_show_main(a: &[B]) -> i32 {
    let mut json = false;
    let mut ids: Vec<&B> = Vec::new();
    for x in a {
        if x == b"--json" {
            json = true;
        } else if x.starts_with(b"-") || x.is_empty() || x[0] == b'.' || x.len() > 64 || !x.iter().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(c)) {
            return fallback("tab-odd"); // (usage, a bad name: bash says it)
        } else {
            ids.push(x);
        }
    }
    if !json {
        return fallback("tab-odd");
    }
    sh::json_out(true);
    let k = crate::Kit::from_env();
    if !k.conf.join("machine.yaml").is_file() {
        return die(true, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
    }
    if ids.len() != 1 {
        return fallback("tab-odd");
    }
    let id = ids[0];
    let td = k.conf.join("tabs").join(bp(id));
    let Ok(d) = std::fs::read(td.join("tab.tsv")) else {
        if td.join("tab.tsv").is_file() {
            return fallback("tab-odd");
        }
        return die(true, "no_tab", &cat(&["沒有分頁 ".as_bytes(), id, "（kit open --tab 開過、還沒清掉的才有）".as_bytes()]));
    };
    let get = |key: &[u8]| -> B {
        lines(&d)
            .find_map(|l| {
                let mut f = l.split(|&c| c == b'\t');
                (f.next() == Some(key)).then(|| f.next().unwrap_or(b"").to_vec())
            })
            .unwrap_or_default()
    };
    let Some((ver, api)) = crate::tabs::version_api() else { return fallback("tab-odd") };
    let mut ck = Ck::from_env();
    let Ok(acct) = ck.wanted() else { return fallback("tab-odd") };
    let dir = get(b"dir");
    let Some(fo) = tab_folder(&dir) else { return fallback("tab-odd") };
    let fi = if fo.is_empty() { Vec::new() } else {
        match dir_items(&mut ck, &k.conf, &fo) {
            Some(v) => v,
            None => return fallback("tab-odd"),
        }
    };
    if !ck.err.is_empty() {
        return fallback("tab-odd"); // (a source's yaml bash reads in its own way: its errors said)
    }
    let (tool, ag) = (get(b"tool"), get(b"agent"));
    let mut out = B::new();
    for l in lines(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f[0] != b"item" {
            continue;
        }
        let [kd, nm, from] = read3(&cat(&[f.get(1).copied().unwrap_or(b""), b"\t", f.get(2).copied().unwrap_or(b""), b"\t", f.get(3).copied().unwrap_or(b"")]));
        if kd.is_empty() {
            continue;
        }
        let kn = cat(&[&kd, b":", &nm]);
        let below: &[u8] = if acct.contains(&kn) { b"account" } else if fi.contains(&kn) { b"folder" } else { b"" };
        let restart = !(tool == b"claude" && kd == b"skill");
        if !out.is_empty() {
            out.push(b',');
        }
        out.extend_from_slice(&cat(&[b"\n  {\"kind\": ", &json_s(&kd), b", \"name\": ", &json_s(&nm), b", \"from\": ", &json_s(&from), b", \"below\": ", &tab_null(below), b", \"restart\": ", if restart { b"true" } else { b"false" }, b"}"]));
    }
    let made = get(b"made");
    let p = get(b"pid");
    let live = !p.is_empty() && (p == b"0" || crate::pending::alive(&p));
    let o = cat(&[
        b"{\"kit\": ", &json_s(&ver), b", \"api\": ", &json_s(&api), b", \"tab\": ", &json_s(id), b", \"tool\": ", &tab_null(&tool), b", \"agent\": ", &tab_null(&ag),
        b", \"dir\": ", &tab_null(&dir), b", \"made\": ", if made.is_empty() { b"0" } else { &made }, b", \"live\": ", if live { b"true" } else { b"false" }, b",\n \"items\": [", &out,
        if out.is_empty() { b"" } else { b"\n " }, b"],\n \"folder\": {\"dir\": ", &tab_null(&fo), b", \"items\": [", &tab_kinds(&fi), b"]},\n \"account\": [", &tab_kinds(&acct), b"]}\n",
    ]);
    put(false, &o);
    0
}

/// git_state DIR FILE : new, changed, "" or no-git
fn git_state(d: &[u8], f: &[u8]) -> B {
    let g = |a: &[&[u8]]| {
        let mut c = std::process::Command::new("git");
        c.arg("-C").arg(bp(d));
        for x in a {
            c.arg(bp(x));
        }
        c.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok()
    };
    if !g(&[b"rev-parse", b"--git-dir"]).is_some_and(|o| o.status.success()) {
        return b"no-git".to_vec();
    }
    let o = g(&[b"status", b"--porcelain", b"--untracked-files=all", b"--", f]).map(|o| o.stdout).unwrap_or_default();
    let mut x: B = lines(&o).map(|l| l[..l.len().min(2)].to_vec()).collect::<Vec<_>>().join(&b'\n');
    while x.last() == Some(&b'\n') {
        x.pop();
    }
    if x.is_empty() {
        B::new()
    } else if x == b"??" || x.starts_with(b"A") {
        b"new".to_vec()
    } else {
        b"changed".to_vec()
    }
}
/// fm_body FILE : the lines after the frontmatter (CR taken off), its new lines at the end gone
fn fm_body(f: &[u8]) -> B {
    let d = std::fs::read(bp(f)).unwrap_or_default();
    let (mut c, mut o) = (0, B::new());
    for l in lines(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        if c >= 2 {
            o.extend_from_slice(l);
            o.push(b'\n');
        } else if l == b"---" {
            c += 1;
        }
    }
    while o.last() == Some(&b'\n') {
        o.pop();
    }
    o
}

/// kit agents --json : 0, 1 (its error said); 3: bash's (--open, a source bash reads in its own way)
pub fn agents_main(a: &[B]) -> i32 {
    let json = a.iter().any(|x| x == b"--json");
    if a.iter().any(|x| x == b"--open") {
        return fallback("agents-odd");
    }
    sh::json_out(json);
    if !(a.len() == 1 && json) {
        return die(json, "usage", "用法：kit agents --json | kit agents --open --json".as_bytes());
    }
    let k = crate::Kit::from_env();
    if !k.conf.join("machine.yaml").is_file() {
        return die(true, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes());
    }
    let Some((ver, _)) = crate::tabs::version_api() else { return fallback("agents-odd") };
    let mut ck = Ck::from_env();
    let Ok(items) = ck.available() else { return fallback("agents-odd") };
    let of = |p: &[u8]| -> Vec<B> { items.iter().filter_map(|x| x.strip_prefix(p).map(|y| y.to_vec())).collect() };
    let home = env("HOME");
    let dir_or = |v: &str, d: &[u8]| { let x = env(v); if x.is_empty() { d.to_vec() } else { x } };
    let has = |d: B, c: &str| std::fs::metadata(bp(&d)).is_ok_and(|m| m.is_dir()) || sh::in_path(c).is_some();
    let mut tools = b"\"claude\"".to_vec();
    if has(dir_or("CODEX_HOME", &cat(&[&home, b"/.codex"])), "codex") {
        tools.extend_from_slice(b", \"codex\"");
    }
    if has(dir_or("PI_CODING_AGENT_DIR", &cat(&[&home, b"/.omp/agent"])), "omp") || std::fs::metadata(bp(&cat(&[&home, b"/.omp"]))).is_ok_and(|m| m.is_dir()) {
        tools.extend_from_slice(b", \"omp\"");
    }
    let mut o = cat(&[
        b"{\n  \"kit\": ", &json_s(&ver), b",\n  \"tools\": [", &tools, b"],\n  \"available\": {\"rule\": ", &json_arr(&of(b"rule:")), b", \"skill\": ", &json_arr(&of(b"skill:")),
        b", \"mcp\": ", &json_arr(&of(b"mcp:")), b", \"plugin\": ", &json_arr(&of(b"plugin:")), b"},\n  \"agents\": [",
    ]);
    let mut first = true;
    for n in of(b"agent:") {
        if odd_word(&n) {
            return fallback("agents-odd");
        }
        let Ok(f) = ck.find_item(b"agent", &n) else { return fallback("agents-odd") };
        let Some(f) = f else { continue };
        let i = f.windows(8).rposition(|w| w == b"/agents/").unwrap_or(f.len());
        let d = f[..i].to_vec();
        let fm = fm_of(&f).0;
        let st = git_state(&d, &cat(&[b"agents/", &n, b".md"]));
        if !first {
            o.push(b',');
        }
        first = false;
        let base = d.rsplit(|&c| c == b'/').next().unwrap_or(b"").to_vec();
        let desc = fm_val(&fm, b"description").into_iter().next().unwrap_or_default();
        o.extend_from_slice(&cat(&[
            b"\n    {\"name\": ", &json_s(&n), b", \"description\": ", &json_s(&desc), b", \"source\": ", &json_s(&base), b", \"path\": ", &json_s(&f), b", \"git\": ", &json_s(&st),
            b",\n     \"rules\": ", &json_arr(&fm_val(&fm, b"rules")), b", \"skills\": ", &json_arr(&fm_val(&fm, b"skills")), b", \"mcp\": ", &json_arr(&fm_val(&fm, b"mcp")),
            b", \"plugins\": ", &json_arr(&fm_val(&fm, b"plugins")), b", \"tools_only\": ", &json_arr(&fm_val(&fm, b"tools.only")), b", \"tools_deny\": ", &json_arr(&fm_val(&fm, b"tools.deny")),
            b",\n     \"prompt\": ", &json_s(&fm_body(&f)), b"}",
        ]));
    }
    if !ck.err.is_empty() {
        return fallback("agents-odd");
    }
    o.extend_from_slice(b"\n  ]\n}\n");
    put(false, &o);
    0
}

/// take_lock : one kit at a time changes the sources (kit agent): $KIT_CONF/sync.lock, waited for; Err: busy (said)
fn take_lock(conf: &Path) -> Result<Option<PathBuf>, i32> {
    if !env("KIT_LOCKED").is_empty() || std::fs::create_dir_all(conf).is_err() {
        return Ok(None);
    }
    let l = conf.join("sync.lock");
    let max: i64 = sh::s(&env("KIT_LOCK_WAIT")).parse().unwrap_or(60);
    let mut i = 0;
    while std::fs::create_dir(&l).is_err() {
        let old = l.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 600);
        if old && std::fs::remove_dir(&l).is_ok() {
            continue;
        }
        i += 1;
        if i > max {
            return Err(die(false, "busy", &cat(&["另一個 kit 正在跑（".as_bytes(), &sh::pb(&l), "），等它跑完再試一次".as_bytes()])));
        }
        if i == 3 {
            put(true, "kit: 等另一個 kit 跑完…\n".as_bytes());
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    Ok(Some(l))
}

/// kit agent NAME add|rm KIND ITEM | kit agent NAME delete : its exit code; 3: bash's (nothing written or said)
pub fn agent_main(a: &[B]) -> i32 {
    if a.iter().any(|x| x.contains(&b'\n') || x.contains(&b'\\')) {
        return fallback("agents-odd");
    }
    let k = crate::Kit::from_env();
    let lock = match take_lock(&k.conf) {
        Ok(l) => l,
        Err(c) => return c,
    };
    let c = agent_run(&k, a);
    if let Some(l) = lock {
        let _ = std::fs::remove_dir(l);
    }
    c
}

fn agent_run(k: &crate::Kit, a: &[B]) -> i32 {
    let say = |m: &[u8]| {
        if env("QUIET").is_empty() {
            put(false, &cat(&[m, b"\n"]));
        }
    };
    let need = || if k.conf.join("machine.yaml").is_file() { None } else { Some(die(false, "not_init", "還沒設定：先打  kit init <網址或資料夾>".as_bytes())) };
    let mut ck = Ck::from_env();
    let tail = |ck: &mut Ck, d: &[u8], what: &str| {
        let ks = { let x = env("AGENTKIT_SOURCES"); if x.is_empty() { cat(&[&env("HOME"), b"/agentkit"]) } else { x } };
        let kr = real_dir(&ks).unwrap_or_else(|| ks.clone());
        let d2 = cat(&[d, b"/"]);
        if d2.starts_with(&cat(&[&ks, b"/"])) || d2.starts_with(&cat(&[&kr, b"/"])) {
            put(true, &cat(&["kit: 這個檔案在 kit 自己同步用的資料夾（".as_bytes(), &ks, "）裡：沒送出前，kit sync 可能沒辦法更新它；最好在你自己 clone 的來源改\n".as_bytes()]));
        }
        let m = sh::pb(&ck.machine);
        let ap = ck.yget(&m, b"approvals");
        if !ap.join(&b'\n').is_empty() {
            put(true, format!("kit: 這台只用簽過的版本（approvals）：{what}的要送出、合併、再簽過，這台才會用到\n").as_bytes());
        }
    };
    let src_of = |f: &[u8]| -> B {
        let i = f.windows(8).rposition(|w| w == b"/agents/").unwrap_or(f.len());
        f[..i].to_vec()
    };
    let base = |d: &[u8]| d.rsplit(|&c| c == b'/').next().unwrap_or(b"").to_vec();
    if a.len() == 2 && a[1] == b"delete" {
        if let Some(c) = need() {
            return c;
        }
        let n = &a[0];
        if !sh::valid_name(n) {
            return die(false, "usage", &cat(&["名字只能用小寫英文、數字和 -：".as_bytes(), n]));
        }
        let Ok(f) = ck.find_item(b"agent", n) else { return fallback("agents-odd") };
        let Some(f) = f else { return die(false, "not_found", &cat(&["找不到 agent ".as_bytes(), n, "（打 kit agents 看有哪些）".as_bytes()])) };
        if !ck.err.is_empty() {
            return fallback("agents-odd");
        }
        let d = src_of(&f);
        let rel = cat(&[b"agents/", n, b".md"]);
        let git = |x: &[&[u8]], quiet: bool| {
            let mut c = std::process::Command::new("git");
            c.arg("-C").arg(bp(&d));
            for y in x {
                c.arg(bp(y));
            }
            c.stdin(std::process::Stdio::null());
            if quiet {
                c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
            }
            c.status().is_ok_and(|s| s.success())
        };
        if git(&[b"ls-files", b"--error-unmatch", &rel], true) {
            if !git(&[b"rm", b"-q", b"--", &rel], false) {
                return die(false, "error", &cat(&["沒刪掉 ".as_bytes(), &f, "（git rm 失敗）".as_bytes()]));
            }
            say(&cat(&["agent ".as_bytes(), n, "：刪掉了 ".as_bytes(), &f, "（還沒送出：打  kit push --to ".as_bytes(), &base(&d), "；送出前要拿回來：git -C ".as_bytes(), &d, b" checkout HEAD -- agents/", n, ".md）".as_bytes()]));
        } else {
            if std::fs::remove_file(bp(&f)).is_err() && is_file(&f) {
                return die(false, "error", &cat(&["沒刪掉 ".as_bytes(), &f]));
            }
            say(&cat(&["agent ".as_bytes(), n, "：刪掉了 ".as_bytes(), &f, "（還沒送出過，git 裡沒有）".as_bytes()]));
        }
        tail(&mut ck, &d, "刪");
        return 0;
    }
    if a.len() != 4 {
        return die(false, "error", "用法：kit agent <名字> add|rm rule|skill|mcp|plugin <東西> | kit agent <名字> delete".as_bytes());
    }
    if let Some(c) = need() {
        return c;
    }
    let (n, verb, kd, item) = (&a[0], &a[1], &a[2], &a[3]);
    if verb != b"add" && verb != b"rm" {
        return die(false, "error", "用法：kit agent <名字> add|rm rule|skill|mcp|plugin <東西>".as_bytes());
    }
    let key: &[u8] = match kd.as_slice() {
        b"rule" => b"rules",
        b"skill" => b"skills",
        b"mcp" => b"mcp",
        b"plugin" => b"plugins",
        _ => return die(false, "error", "種類只能是 rule、skill、mcp、plugin".as_bytes()),
    };
    let Ok(f) = ck.find_item(b"agent", n) else { return fallback("agents-odd") };
    let Some(f) = f else { return die(false, "error", &cat(&["找不到 agent ".as_bytes(), n, "（打 kit list 看有哪些）".as_bytes()])) };
    let data = std::fs::read(bp(&f)).unwrap_or_default();
    let l1 = data.split(|&c| c == b'\n').next().unwrap_or(b"");
    if l1.iter().filter(|&&c| c != b'\r').copied().collect::<B>() != b"---" {
        return die(false, "error", &cat(&[&f, " 沒有開頭的 --- 區塊".as_bytes()]));
    }
    let (fm, ok) = fm_of(&f);
    if !ok {
        return die(false, "error", &cat(&[&f, " 開頭的 --- 區塊讀不懂，沒改（打 kit check 看哪裡錯）".as_bytes()]));
    }
    // printf '%s\n' "$cur" ($(fm_val …): its new lines at the end gone): its lines
    let mut cs = fm_val(&fm, key).join(&b'\n');
    while cs.last() == Some(&b'\n') {
        cs.pop();
    }
    let cl: Vec<B> = cs.split(|&c| c == b'\n').map(|x| x.to_vec()).collect();
    let has = cl.contains(item);
    let new: Vec<B> = if verb == b"add" {
        let Ok(it) = ck.find_item(kd, item) else { return fallback("agents-odd") };
        if it.is_none() {
            return die(false, "error", &cat(&["找不到 ".as_bytes(), kd, b":", item, "（kit 的來源裡沒有）".as_bytes()]));
        }
        if has {
            if !ck.err.is_empty() {
                return fallback("agents-odd");
            }
            say(&cat(&[b"agent ", n, " 已經有 ".as_bytes(), kd, b":", item]));
            return 0;
        }
        cl.iter().chain(std::iter::once(item)).filter(|x| !x.iter().all(|c| matches!(c, b' ' | b'\t'))).cloned().collect()
    } else {
        if !has {
            if !ck.err.is_empty() {
                return fallback("agents-odd");
            }
            say(&cat(&[b"agent ", n, " 本來就沒有 ".as_bytes(), kd, b":", item]));
            return 0;
        }
        cl.iter().filter(|x| *x != item && !x.iter().all(|c| matches!(c, b' ' | b'\t'))).cloned().collect()
    };
    if !ck.err.is_empty() {
        return fallback("agents-odd");
    }
    let val: B = new.join(&b',').iter().flat_map(|&c| if c == b',' { b", ".to_vec() } else { vec![c] }).collect();
    if fm_set_list(&f, key, &val).is_err() {
        return die(false, "error", &cat(&["沒辦法改 ".as_bytes(), &f]));
    }
    let d = src_of(&f);
    say(&cat(&["agent ".as_bytes(), n, "：".as_bytes(), if verb == b"add" { "加上".as_bytes() } else { "拿掉".as_bytes() }, b" ", kd, b":", item, "（改了 ".as_bytes(), &f, "，還沒送出：打  kit push --to ".as_bytes(), &base(&d), "）".as_bytes()]));
    tail(&mut ck, &d, "改");
    0
}

/// fm_set_list FILE KEY "a, b" : KEY: [a, b] in the file's frontmatter (block lists replaced, added if missing); its mode as mktemp's
fn fm_set_list(f: &[u8], key: &[u8], v: &[u8]) -> std::io::Result<()> {
    let d = std::fs::read(bp(f))?;
    let val = cat(&[b"[", v, b"]"]);
    let kc = cat(&[key, b":"]);
    let (mut o, mut eol, mut infm, mut skip, mut done, mut held) = (B::new(), B::new(), false, false, false, B::new());
    let blank_c = |l: &[u8]| {
        let t = &l[l.iter().take_while(|&&c| c == b' ' || c == b'\t').count()..];
        t.is_empty() || t[0] == b'#'
    };
    for (i, raw) in lines(&d).enumerate() {
        let (l, cr): (&[u8], &[u8]) = match raw.strip_suffix(b"\r") {
            Some(x) => (x, b"\r"),
            None => (raw, b""),
        };
        if i == 0 {
            eol = cr.to_vec();
        }
        if i == 0 && l == b"---" {
            infm = true;
            o.extend_from_slice(&cat(&[raw, b"\n"]));
            continue;
        }
        if infm && skip {
            if blank_c(l) {
                held.extend_from_slice(&cat(&[raw, b"\n"]));
                continue;
            }
            if l.first().is_some_and(|&c| c == b' ' || c == b'\t') {
                held.clear();
                continue;
            }
            skip = false;
            o.append(&mut held);
        }
        if infm && l == b"---" {
            if !done {
                o.extend_from_slice(&cat(&[&kc, b" ", &val, &eol, b"\n"]));
            }
            done = true;
            infm = false;
            o.extend_from_slice(&cat(&[raw, b"\n"]));
            continue;
        }
        if infm && l.starts_with(&kc) {
            o.extend_from_slice(&cat(&[&kc, b" ", &val, &eol, b"\n"]));
            done = true;
            if blank_c(&l[kc.len()..]) {
                skip = true;
            }
            continue;
        }
        o.extend_from_slice(&cat(&[raw, b"\n"]));
    }
    let dir = Path::new(std::ffi::OsStr::new(&*sh::s(f))).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let tmp = dir.join(format!("{}.kit.{}", sh::s(f).rsplit('/').next().unwrap_or("x"), std::process::id()));
    {
        use std::io::Write;
        let mut op = std::fs::OpenOptions::new();
        op.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut op, 0o600);
        let mut w = op.open(&tmp)?;
        w.write_all(&o)?;
    }
    std::fs::rename(&tmp, bp(f)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}
