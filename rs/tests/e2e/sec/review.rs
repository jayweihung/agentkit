//! Review fixes (tests/sh/review.sh, tests/ps/review.ps1): the user's own MCP, state only after writing, CRLF / links / markers,
//! URLs with a password, kit check's package index hosts, kit push (pr) against an origin read over plain http.
use crate::ctx::Ctx;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn jget_text(s: &str, path: &str) -> Option<String> {
    let d = kit_rs::json::Doc::parse(s.as_bytes()).ok()?;
    d.get(path.as_bytes(), b"").map(|v| String::from_utf8_lossy(&v).trim_end_matches('\n').to_string())
}
/// a LF with no CR before it
fn bare_lf(s: &str) -> bool {
    let b = s.as_bytes();
    b.iter().enumerate().any(|(i, &c)| c == b'\n' && (i == 0 || b[i - 1] != b'\r'))
}
/// sed 's/$/\r/' of S without its CRs
fn crlf(s: &str) -> String {
    let s = s.replace('\r', "");
    match s.strip_suffix('\n') {
        Some(x) => x.split('\n').map(|l| format!("{l}\r\n")).collect(),
        None => s.split('\n').map(|l| format!("{l}\r")).collect::<Vec<_>>().join("\n"),
    }
}
/// a plain http server of ROOT's files on 127.0.0.1 (python's http.server before: git's dumb http reads it); its port, and
/// what stops it
fn serve(root: PathBuf) -> (u16, Arc<AtomicBool>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().unwrap().port();
    let stop = Arc::new(AtomicBool::new(false));
    let s2 = stop.clone();
    std::thread::spawn(move || {
        for c in l.incoming() {
            if s2.load(Ordering::SeqCst) {
                break;
            }
            let Ok(mut c) = c else { continue };
            let mut r = BufReader::new(match c.try_clone() {
                Ok(x) => x,
                Err(_) => continue,
            });
            let mut req = String::new();
            let _ = r.read_line(&mut req);
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).map_or(true, |n| n == 0) || h.trim().is_empty() {
                    break;
                }
            }
            let p = req.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap_or("/");
            let f = root.join(p.trim_start_matches('/'));
            let body = if p.split('/').any(|x| x == "..") { None } else { std::fs::read(&f).ok().filter(|_| f.is_file()) };
            let _ = match body {
                Some(b) => c.write_all(format!("HTTP/1.0 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\n\r\n", b.len()).as_bytes()).and_then(|_| c.write_all(&b)),
                None => c.write_all(b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\n\r\n"),
            };
        }
    });
    (port, stop)
}

pub fn run(t: &mut Ctx) {
    // ---------- review fixes: the user's own MCP, state only after writing, CRLF / links / markers, URLs, push ----------
    let rf = t.dir().join("rf");
    let rs = rf.join("src dir");
    let rss = rs.to_string_lossy().into_owned();
    t.set_home("rf/home");
    let h = t.home();
    let cfg = h.join(".config/agent kit"); // (a space: kit's copy of the rule is under it)
    t.env("AGENTKIT_CONFIG", &cfg);
    t.env("AGENTKIT_SOURCES", h.join("agentkit"));
    let (cj, st, md) = (h.join(".claude.json"), cfg.join("state.tsv"), h.join(".claude/CLAUDE.md"));
    t.w(&rs.join("kit.yaml"), "name: rfsrc\nrequired:\n  rules: [r1]\n");
    t.w(&rs.join("rules/r1.md"), "Rule one.\n");
    t.w(&rs.join("mcp/m1.yaml"), "command: theirs\n");
    t.w(&rs.join("mcp/m2.yaml"), "command: kits\n");
    let cj0 = "{\n  \"mcpServers\": {\n    \"m1\": {\n      \"command\": \"mine\"\n    }\n  }\n}\n";
    t.w(&cj, cj0);
    let crlf_md = "My line one\r\nMy line two\r\n";
    t.w(&md, crlf_md);
    let o = t.kit(&["init", &rss]);
    let imp = format!("@{}/rules/r1.md", cfg.join("store").to_string_lossy().replace('\\', "/").replace(' ', "\\ "));
    let m = t.read(&md);
    t.check(
        "@import: a folder with a space is escaped (Claude's @path stops at a space)",
        m.replace('\r', "").lines().any(|l| l == imp) && (!t.win() || (o.rc == 0 && m.contains(&format!("{imp}\r\n")))),
        &[&m, &imp],
    );
    if !t.win() {
        let n = m.split('\n').filter(|l| l.contains("agentkit:begin") && l.ends_with('\r')).count();
        t.check("CLAUDE.md with CRLF: kit's lines get CRLF too, the user's kept", m.as_bytes().starts_with(b"My line one\r\nMy line two") && n == 1, &[&m]);
    }
    t.kit(&["sync"]);
    let m = t.read(&md);
    let n = m.lines().filter(|l| l.contains("agentkit:begin")).count();
    t.check("CLAUDE.md with CRLF: one kit block after another sync", n == 1 && (!t.win() || !bare_lf(&m)), &[&m]);
    let o = t.kit(&["add", "mcp", "m1"]);
    t.check(
        "the user's own MCP with the same name is not replaced (warned)",
        o.rc == 0 && jget_text(&t.read(&cj), "mcpServers.m1.command").as_deref() == Some("\"mine\"") && o.has("已經有自己的 MCP m1"),
        &[&o, &t.read(&cj)],
    );
    t.kit(&["add", "mcp", "m2"]);
    t.kit(&["rm", "mcp", "m2"]);
    let bk = std::fs::read(h.join(".claude.json.kit-backup")).unwrap_or_default();
    t.check("the backup is the file before kit first changed it", bk == cj0.as_bytes(), &[&t.read(&h.join(".claude.json.kit-backup"))]);
    let good = t.read(&cj);
    t.w(&cj, "{\"mcpServers\": {");
    let o = t.kit(&["add", "mcp", "m2"]);
    let s = t.read(&st);
    t.check("a file kit cannot write stops kit, and state.tsv does not say it was done", o.rc != 0 && !s.lines().any(|l| l.starts_with("mcp\tm2\t")), &[&o, &s]);
    t.w(&cj, [&b"\xef\xbb\xbf"[..], crlf(&good).as_bytes()].concat());
    let o = t.kit(&["sync"]);
    let b = std::fs::read(&cj).unwrap_or_default();
    let read_m = |b: &[u8], k: &str| {
        let s: Vec<u8> = b.iter().copied().filter(|&c| c != b'\r').skip(3).collect();
        jget_text(&String::from_utf8_lossy(&s), k)
    };
    let c = String::from_utf8_lossy(&b).into_owned();
    t.check(
        "the next sync adds it; a BOM and CRLF in .claude.json are kept",
        o.rc == 0 && read_m(&b, "mcpServers.m2.command").as_deref() == Some("\"kits\"") && b.starts_with(b"\xef\xbb\xbf") && c.split('\n').any(|l| l.ends_with('\r')) && (!t.win() || !bare_lf(&c)),
        &[&o, &c],
    );
    t.kit(&["uninstall"]);
    let b = std::fs::read(&cj).unwrap_or_default();
    t.check(
        "uninstall leaves the user's own MCP",
        read_m(&b, "mcpServers.m1.command").as_deref() == Some("\"mine\"") && (!t.win() || !String::from_utf8_lossy(&b).contains("\"kits\"")),
        &[&t.read(&cj)],
    );
    t.check("uninstall gives the CRLF CLAUDE.md back byte for byte", std::fs::read(&md).unwrap_or_default() == crlf_md.as_bytes(), &[&t.read(&md)]);
    #[cfg(unix)]
    {
        // (making a link needs admin rights or developer mode on Windows)
        let dc = rf.join("dot-claude.md");
        std::fs::rename(&md, &dc).unwrap();
        std::os::unix::fs::symlink(&dc, &md).unwrap();
        t.kit(&["init", &rss]);
        let link = std::fs::symlink_metadata(&md).is_ok_and(|m| m.file_type().is_symlink());
        t.check("a linked CLAUDE.md stays a link; the file it points to gets the block", link && t.read(&dc).contains("agentkit:begin"), &[&t.read(&dc)]);
        t.kit(&["uninstall"]);
        let _ = std::fs::remove_file(&md);
    }
    let half = "Mine\n<!-- agentkit:begin (managed by kit, do not edit) -->\nkeep me\n";
    t.w(&md, half);
    let o = t.kit(&["init", &rss]);
    t.check(
        "a begin marker without an end: the file is not touched, kit says so",
        std::fs::read(&md).unwrap_or_default() == half.as_bytes() && o.has("找不到結束標記"),
        &[&o, &t.read(&md)],
    );
    let o = t.kit(&["uninstall"]);
    t.check("uninstall with such a file: stops, state kept for another try", o.rc != 0 && st.is_file(), &[&o]);
    t.w(&md, crlf_md);
    t.kit(&["uninstall"]);
    let lock = cfg.join("sync.lock");
    std::fs::create_dir_all(&lock).unwrap();
    t.env("KIT_LOCK_WAIT", "1");
    let o = t.kit(&["add", "mcp", "m2"]);
    t.check("another kit running (the lock): waits, then stops", o.rc != 0 && o.has("另一個 kit 正在跑"), &[&o]);
    t.unenv("KIT_LOCK_WAIT");
    let _ = std::fs::remove_dir_all(&lock);
    let o = t.kit(&["init", "https://me:s3cr3t-tok@gitea.example/acme/team.git"]);
    t.check(
        "init: a URL with a password or token is refused, the token never printed",
        o.rc != 0 && o.has("https://gitea.example/acme/team.git") && !o.has("s3cr3t"),
        &[&o],
    );
    let o = t.kit(&["init", "https://me:s3cr@3t-tok@gitea.example/acme/team.git"]);
    t.check(
        "init: a password with an @ in it: refused, none of it printed (to the last @)",
        o.rc != 0 && o.has("（https://gitea.example/acme/team.git）") && !o.has("s3cr") && !o.has("3t-tok"),
        &[&o],
    );
    let o = t.kit(&["init", "ssh://me:s3cr3t@gitea.example/acme/team.git"]);
    t.check(
        "init: ssh:// with a password is refused too, the password never printed",
        o.rc != 0 && o.has("（ssh://gitea.example/acme/team.git）") && !o.has("s3cr3t"),
        &[&o],
    );
    // kit check: URLs in MCP args only to listed hosts
    t.w(&rs.join("mcp/m3.yaml"), "command: uvx\nargs: [--index-url, \"https://PyPI.corp.example/simple\", srv]\n");
    let o = t.kit(&["check", &rss]);
    t.check("check: an MCP package index not in allowed_hosts / content_hosts is a problem", o.rc != 0 && o.has("pypi.corp.example 不在 allowed_hosts"), &[&o]);
    t.w(&rs.join("kit.yaml"), "name: rfsrc\ncontent_hosts: [pypi.corp.example]\n");
    let o = t.kit(&["check", &rss]);
    t.check("check: a listed package index is fine", o.rc == 0, &[&o]);

    // push (pr): origin's default branch from origin itself; no token to a host the source does not list; names with spaces
    // origin is read over plain http from a local folder (so it is a URL, host 127.0.0.1) and pushed to that folder directly
    let pr = rf.join("pr");
    let (po, pw) = (pr.join("srv/acme/team.git"), pr.join("w"));
    let (pos, pws) = (po.to_string_lossy().into_owned(), pw.to_string_lossy().into_owned());
    std::fs::create_dir_all(pr.join("srv/acme")).unwrap();
    let d = t.dir();
    t.git(&d, &["-c", "init.defaultBranch=master", "init", "-q", "--bare", &pos]);
    t.git(&d, &["-c", "init.defaultBranch=master", "init", "-q", &pws]);
    t.w(&pw.join("kit.yaml"), "name: prsrc\nauthor_domains: [corp.example]\n");
    t.w(&pw.join("rules/b.md"), "base\n");
    for (k, v) in [("user.name", "t"), ("user.email", "me@CORP.example"), ("core.autocrlf", "false")] {
        t.git(&pw, &["config", k, v]);
    }
    t.git(&pw, &["add", "-A"]);
    t.git(&pw, &["commit", "-qm", "init"]);
    t.git(&pw, &["push", "-q", &pos, "master"]);
    t.git(&po, &["update-server-info"]);
    let (port, stop) = serve(pr.join("srv"));
    t.git(&pw, &["remote", "add", "origin", &format!("http://127.0.0.1:{port}/acme/team.git")]);
    t.git(&pw, &["config", "remote.origin.pushurl", &pos]);
    t.w(&pw.join("skills/sp/SKILL.md"), "---\nname: sp\ndescription: s\n---\nx\n");
    t.w(&pw.join("skills/sp/my file.md"), "y\n");
    t.cd(&pw);
    t.env("GIT_AUTHOR_EMAIL", "x@home.example");
    let o = t.kit(&["push", "--dry-run"]);
    t.unenv("GIT_AUTHOR_EMAIL");
    t.check("push: the author email git really uses (GIT_AUTHOR_EMAIL) is checked", o.rc != 0 && o.has("x@home.example 不是公司網域"), &[&o]);
    t.unenv("KIT_GITEA_API");
    t.env("KIT_GITEA_TOKEN", "tok-777");
    let o = t.kit(&["push"]);
    t.unenv("KIT_GITEA_TOKEN");
    t.cd(&d);
    let day = kit_rs::sh::date(&["+%Y%m%d"]).unwrap_or_default();
    t.check("push: the PR goes to origin's default branch (master), asked from origin", o.rc == 0 && o.has("PR 到 master"), &[&o]);
    let ls = t.git(&po, &["ls-tree", "-r", "--name-only", &format!("kit/sp-{day}")]);
    t.check("push: a file name with a space is sent", ls.lines().any(|l| l == "skills/sp/my file.md"), &[&ls]);
    t.check(
        "push: no token to a host this source does not list in allowed_hosts",
        o.has("不把 Gitea token 送過去") && o.has(&format!("開 PR：https://127.0.0.1/acme/team/compare/master...kit/sp-{day}")) && !o.has("tok-777"),
        &[&o],
    );
    let br = t.git(&pw, &["config", &format!("branch.kit/sp-{day}.remote")]);
    t.check("push: the kit branch does not track origin", br.is_empty(), &[&br]);
    stop.store(true, Ordering::SeqCst);
    let _ = TcpStream::connect(("127.0.0.1", port)); // (its accept back, to see it is stopped)
    if t.mac() {
        t.set_home("rf/ih");
        let ih = t.home();
        t.w(&ih.join(".profile"), "# mine\n");
        t.env("SHELL", "/bin/bash");
        t.env("PATH", "/usr/bin:/bin");
        t.env("AGENTKIT_HOME", ih.join("share"));
        let ins = t.repo().join("unix/install.sh");
        t.run("sh", &[&ins.to_string_lossy(), "--quiet"]);
        t.unenv("AGENTKIT_HOME");
        let p = std::env::join_paths([t.bin(), t.fakes()].into_iter().chain(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()))).unwrap_or_default();
        t.env("PATH", p);
        match std::env::var_os("SHELL") {
            Some(s) => t.env("SHELL", s),
            None => t.unenv("SHELL"),
        }
        t.check(
            "install.sh (Mac, bash): no new .bash_profile hiding .profile; .profile gets the PATH line",
            !ih.join(".bash_profile").exists() && t.read(&ih.join(".profile")).contains("added by agentkit"),
            &[&t.read(&ih.join(".profile"))],
        );
    }
    t.set_home("home");
    t.unenv("AGENTKIT_CONFIG");
    t.unenv("AGENTKIT_SOURCES");
}
