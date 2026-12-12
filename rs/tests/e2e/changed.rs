//! --changed [BASE]: the sections that test what changed since BASE (tests/run.sh's and tests/run.ps1's, one code for both):
//! one key per changed file (uncommitted and untracked ones too), per changed function in unix/kit and windows/kit.ps1
//! ("FILE:" for code outside one), each looked up in tests/sections.txt. A file no line names, or what every section runs on
//! (tests/lib.*, run.*, sections.txt, the runner's own files): every section.
use std::path::Path;
use std::process::{Command, Stdio};

fn git(repo: &Path, a: &[&str]) -> Option<String> {
    let o = Command::new("git").arg("-C").arg(repo).args(a).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// the sections (of ALL) for what changed since BASE (none: where this branch left master), why each said on stderr; Err: said
pub fn sections(repo: &Path, base: Option<&str>, all: &[String]) -> Result<Vec<String>, String> {
    self_check();
    let base = match base {
        Some(b) => b.to_string(),
        None => git(repo, &["merge-base", "HEAD", "master"]).or_else(|| git(repo, &["merge-base", "HEAD", "origin/master"])).map(|s| s.trim().to_string()).ok_or("--changed: 找不到 master（給一個 <base>）")?,
    };
    git(repo, &["rev-parse", "-q", "--verify", &format!("{base}^{{commit}}")]).ok_or(format!("--changed: 沒有 {base} 這個 commit"))?;
    let mut files: Vec<String> = git(repo, &["diff", "--name-only", &base, "--"]).unwrap_or_default().lines().chain(git(repo, &["ls-files", "--others", "--exclude-standard"]).unwrap_or_default().lines()).map(String::from).collect();
    files.sort();
    files.dedup();
    let mut keys = Vec::new();
    for f in files {
        if f != "unix/kit" && f != "windows/kit.ps1" {
            keys.push(f);
            continue;
        }
        let old = regions(&git(repo, &["show", &format!("{base}:{f}")]).unwrap_or_default());
        let new = regions(&std::fs::read(repo.join(&f)).map(|b| String::from_utf8_lossy(&b).replace('\r', "")).unwrap_or_default());
        let mut ks: Vec<String> = Vec::new();
        for h in git(repo, &["diff", "-U0", &base, "--", &f]).unwrap_or_default().lines().filter(|l| l.starts_with("@@ ")) {
            let w: Vec<&str> = h.split(' ').collect();
            for (part, fns) in [(w.get(1).copied().unwrap_or(""), &old), (w.get(2).copied().unwrap_or(""), &new)] {
                let (s, c) = part[1..].split_once(',').map(|(s, c)| (s, c.parse().unwrap_or(0))).unwrap_or((&part[1..], 1usize));
                let s: usize = s.parse().unwrap_or(0);
                for i in s..s + c {
                    ks.push(format!("{f}:{}", fns.get(i).map(String::as_str).unwrap_or("")));
                }
            }
        }
        ks.sort();
        ks.dedup();
        keys.extend(ks);
    }
    if keys.is_empty() {
        eprintln!("--changed: 跟 {base} 比沒有改東西");
        return Ok(Vec::new());
    }
    // tests/sections.txt: "<sections> : <patterns>", a line starting with a blank goes on
    let mut map: Vec<(String, Vec<String>)> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    for l in std::fs::read_to_string(repo.join("tests/sections.txt")).unwrap_or_default().lines() {
        let t = l.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let pats = if l.starts_with([' ', '\t']) {
            t
        } else {
            let Some((s, p)) = l.split_once(" : ") else { continue };
            cur = s.split_whitespace().map(String::from).collect();
            p
        };
        for p in pats.split_whitespace() {
            map.push((p.to_string(), cur.clone()));
        }
    }
    let win = cfg!(windows);
    let mut pick: Vec<(String, String)> = Vec::new();
    let add = |pick: &mut Vec<(String, String)>, s: &str, why: &str| {
        if s != "-" && all.iter().any(|x| x == s) && !pick.iter().any(|(x, _)| x == s) {
            pick.push((s.to_string(), why.to_string()));
        }
    };
    let mut every = String::new();
    let (own, other) = if win { (("tests/ps/", ".ps1"), ["tests/sh/", "tests/lib.sh", "tests/run.sh"]) } else { (("tests/sh/", ".sh"), ["tests/ps/", "tests/lib.ps1", "tests/run.ps1"]) };
    for k in &keys {
        if let Some(s) = k.strip_prefix(own.0).and_then(|x| x.strip_suffix(own.1)).filter(|s| !s.contains('/')) {
            add(&mut pick, s, k);
            continue;
        }
        if let Some(s) = k.strip_prefix("rs/tests/e2e/sec/").and_then(|x| x.strip_suffix(".rs")).filter(|s| !s.contains('/')) {
            add(&mut pick, &s.replace('_', "-"), k);
            continue;
        }
        if other.iter().any(|o| if o.ends_with('/') { k.starts_with(o) } else { k == o }) {
            continue; // (the other OS's suite)
        }
        if k.ends_with(':') || k.starts_with("rs/tests/e2e/") || ["tests/sections.txt", "tests/lib.sh", "tests/run.sh", "tests/lib.ps1", "tests/run.ps1"].iter().any(|x| k == x) {
            if every.is_empty() {
                every = k.clone();
            }
            continue;
        }
        let mut hit = false;
        for (p, secs) in &map {
            // (Windows: rs/* names tests/sh's sections; kit-rs.exe does all of kit there, so a file of rs/ with no line of its own runs every section)
            if p == "always" || (win && p == "rs/*") || !glob(p.as_bytes(), k.as_bytes()) {
                continue;
            }
            hit = true;
            for s in secs {
                add(&mut pick, s, k);
            }
        }
        if !hit && every.is_empty() {
            every = format!("{k} (not in tests/sections.txt)");
        }
        // a function of kit.ps1: the sections that run kit.ps1 against kit-rs.exe too
        if win && k.starts_with("windows/kit.ps1:") {
            for s in ["win-same", "win-same-a", "win-same-c", "win-sync", "win-hands"] {
                add(&mut pick, s, k);
            }
        }
    }
    if !every.is_empty() {
        eprintln!("every section: {every}");
        return Ok(all.to_vec());
    }
    for (p, secs) in &map {
        if p == "always" {
            for s in secs {
                add(&mut pick, s, "every change");
            }
        }
    }
    for (s, why) in &pick {
        eprintln!("{s} <- {why}");
    }
    Ok(pick.into_iter().map(|(s, _)| s).collect())
}

/// FILE's function at each line (1-based; [0] none): "name() {" or "function Name" to the next "}" at the start of a line (or
/// that line alone when its braces close there); "" outside any
fn regions(text: &str) -> Vec<String> {
    let mut fns = vec![String::new()];
    let (mut name, mut open) = (String::new(), false);
    for l in text.lines() {
        let f = l.strip_prefix("function ").map(|r| r.trim_start()).filter(|r| r.starts_with(|c: char| c.is_ascii_alphabetic()));
        let sh = l.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && {
            let n = l.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(l.len());
            l[n..].starts_with("()")
        };
        if f.is_some() || sh {
            let r = f.unwrap_or(l);
            name = r[..r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(r.len())].to_string();
            open = l.matches('{').count() > l.matches('}').count();
            fns.push(name.clone());
            continue;
        }
        if open {
            fns.push(name.clone());
            if l.starts_with('}') {
                open = false;
            }
        } else {
            fns.push(String::new());
        }
    }
    fns
}

/// P (* anything, ? one character) matching the whole of S
fn glob(p: &[u8], s: &[u8]) -> bool {
    match p.split_first() {
        None => s.is_empty(),
        Some((b'*', r)) => (0..=s.len()).any(|i| glob(r, &s[i..])),
        Some((&c, r)) => s.split_first().is_some_and(|(&d, t)| (c == b'?' || c == d) && glob(r, t)),
    }
}

/// (harness = false runs no #[test]: checked on each --changed instead, a few microseconds)
fn self_check() {
    assert!(glob(b"unix/kit:tab_*", b"unix/kit:tab_list"));
    assert!(glob(b"rs/*", b"rs/src/a/b.rs"));
    assert!(!glob(b"tests/gold/rs/*", b"tests/gold/rs-push/x"));
    let r = regions("a\nfoo() {\n  x\n}\nfunction Bar-Baz {\n y\n}\nz\nq() { :; }\n");
    assert_eq!(r, ["", "", "foo", "foo", "foo", "Bar-Baz", "Bar-Baz", "Bar-Baz", "", "q"]);
}
