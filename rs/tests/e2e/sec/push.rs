//! kit push to a Gitea, a PR (tests/sh/push.sh, tests/ps/push.ps1): a bare repo as origin, a fake Gitea on 127.0.0.1 (here
//! a thread of the runner: no python), what is sent, what stops it, the token from the environment or a file.
use crate::ctx::{json, Ctx, Out};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// what the fake Gitea was sent: (path, Authorization, body), a POST each
type Log = Arc<Mutex<Vec<(String, String, String)>>>;
struct Gitea {
    port: u16,
    log: Log,
    stop: Arc<AtomicBool>,
}
impl Drop for Gitea {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.port)); // (its accept: woken to see stop)
    }
}
/// tests/sh/push.sh's fake-gitea: a POST logged, answered 201 with PR 1
fn gitea() -> Gitea {
    let l = TcpListener::bind("127.0.0.1:0").expect("fake Gitea");
    let port = l.local_addr().unwrap().port();
    let (log, stop): (Log, _) = (Arc::default(), Arc::new(AtomicBool::new(false)));
    let (lg, st) = (log.clone(), stop.clone());
    std::thread::spawn(move || {
        for s in l.incoming() {
            if st.load(Ordering::SeqCst) {
                break;
            }
            if let Ok(mut s) = s {
                let _ = serve(&mut s, &lg);
            }
        }
    });
    Gitea { port, log, stop }
}
fn serve(s: &mut TcpStream, log: &Log) -> std::io::Result<()> {
    let (mut b, mut buf) = (Vec::new(), [0u8; 4096]);
    let he = loop {
        let n = s.read(&mut buf)?;
        if n == 0 {
            return Ok(());
        }
        b.extend_from_slice(&buf[..n]);
        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let head = String::from_utf8_lossy(&b[..he]).into_owned();
    let hdr = |k: &str| head.lines().skip(1).find_map(|l| l.split_once(':').filter(|(a, _)| a.trim().eq_ignore_ascii_case(k)).map(|(_, v)| v.trim().to_string()));
    if !head.starts_with("POST ") {
        return s.write_all(b"HTTP/1.1 501 Not Implemented\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    }
    let len: usize = hdr("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if hdr("expect").is_some_and(|v| v.eq_ignore_ascii_case("100-continue")) {
        s.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
    }
    while b.len() < he + len {
        let n = s.read(&mut buf)?;
        if n == 0 {
            break;
        }
        b.extend_from_slice(&buf[..n]);
    }
    let path = head.split(' ').nth(1).unwrap_or("").to_string();
    log.lock().unwrap().push((path, hdr("authorization").unwrap_or_default(), String::from_utf8_lossy(&b[he..]).into_owned()));
    let out = r#"{"number": 1, "html_url": "http://127.0.0.1/acme/team/pulls/1"}"#;
    write!(s, "HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len())
}

/// a path as it is in kit's JSON
fn jesc(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"")
}
fn append(p: &Path, s: &str) {
    let mut f = std::fs::OpenOptions::new().append(true).create(true).open(p).unwrap();
    f.write_all(s.as_bytes()).unwrap();
}
#[cfg(unix)]
fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn chmod(_: &Path, _: u32) {}

pub fn run(t: &mut Ctx) {
    let team = t.team();
    t.kit(&["init", &team]);
    let kc = t.home().join(".config/agentkit");
    t.w(&kc.join("private-words.txt"), "# mine\nTopSecretName\n");
    // ---------- push (local bare repo as origin, fake Gitea on localhost) ----------
    let p = t.dir().join("push");
    let (w, origin) = (p.join("work"), p.join("remote").join("acme").join("team.git"));
    let (ws, os) = (w.to_string_lossy().into_owned(), origin.to_string_lossy().into_owned());
    let day = kit_rs::sh::date(&["+%Y%m%d"]).unwrap_or_default();
    std::fs::create_dir_all(p.join("remote").join("acme")).unwrap();
    t.git(&p, &["-c", "init.defaultBranch=main", "init", "-q", "--bare", &os]);
    t.git(&p, &["-c", "init.defaultBranch=main", "init", "-q", &ws]);
    t.w(&w.join("kit.yaml"), "name: team\nallowed_hosts: [gitea.example, 127.0.0.1]\nauthor_domains: [corp.example]\n");
    t.w(&w.join("rules/base.md"), "Be kind.\n");
    for a in [&["config", "user.name", "tester"][..], &["config", "user.email", "me@corp.example"], &["add", "-A"], &["commit", "-qm", "init"], &["remote", "add", "origin", os.as_str()], &["push", "-q", "origin", "main"], &["fetch", "-q", "origin"], &["remote", "set-head", "origin", "main"]] {
        t.git(&w, a);
    }
    let g = gitea();
    let web = format!("http://127.0.0.1:{}", g.port);
    t.env("KIT_GITEA_API", format!("{web}/api/v1"));
    t.unenv("KIT_GITEA_TOKEN");
    let heads = |t: &Ctx| t.git(&origin, &["for-each-ref", "--format=%(refname:short)", "refs/heads"]);
    let reqs = |g: &Gitea| g.log.lock().unwrap().clone();
    let last = |g: &Gitea| g.log.lock().unwrap().last().cloned().unwrap_or_default();
    let (wj, kb) = (jesc(&w), |t: &Ctx| t.git(&w, &["branch", "--list", "kit/*"]));
    t.cd(&w);

    let o = t.kit(&["push"]);
    t.check("push: nothing to send", o.rc == 0 && o.has("沒有要送的") && !o.has("還沒推到 origin"), &[&o]);
    t.git(&w, &["commit", "-q", "--allow-empty", "-m", "by hand"]);
    let o = t.kit(&["push"]);
    t.git(&w, &["reset", "-q", "--hard", "HEAD~1"]);
    t.check("push: nothing to send, but one committed here and not pushed: said (#693)", o.rc == 0 && o.has("沒有要送的") && o.has("另外有 1 個 commit 還沒推到 origin"), &[&o]);
    t.w(&w.join("notes.txt"), "not an item\n");
    let o = t.kit_out(&["push", "--dry-run", "--json"]);
    let want = format!("{{\"source\": \"work\", \"dir\": \"{wj}\", \"push\": \"pr\", \"dry_run\": true, \"files\": [], \"skipped\": [\"notes.txt\"], \"commit\": null, \"branch\": null, \"into\": null, \"remotes\": [], \"sent\": false, \"pr_url\": null, \"compare_url\": null}}");
    t.check("push --json: nothing to send, said in JSON (what is left out too)", o.rc == 0 && o.text() == want, &[&o, &want]);
    let _ = std::fs::remove_file(w.join("notes.txt"));
    t.kit(&["new", "skill", "pfoo"]);
    let head0 = t.git(&w, &["rev-parse", "HEAD"]);
    let o = t.kit(&["push", "--dry-run"]);
    let (h, kbr, rh) = (t.git(&w, &["rev-parse", "HEAD"]), kb(t), heads(t));
    t.check(
        "push --dry-run lists files and branch, sends nothing",
        o.rc == 0 && o.has("skills/pfoo/SKILL.md") && o.has(&format!("kit/pfoo-{day}")) && h == head0 && kbr.is_empty() && rh == "main",
        &[&o, &h, &kbr, &rh],
    );
    let o = t.kit_out(&["push", "--dry-run", "--json"]);
    let want = format!("{{\"source\": \"work\", \"dir\": \"{wj}\", \"push\": \"pr\", \"dry_run\": true, \"files\": [\"skills/pfoo/SKILL.md\"], \"skipped\": [], \"commit\": \"kit: add skill:pfoo\", \"branch\": \"kit/pfoo-{day}\", \"into\": \"main\", \"remotes\": [\"origin\"], \"sent\": false, \"pr_url\": null, \"compare_url\": \"{web}/acme/team/compare/main...kit/pfoo-{day}\"}}");
    let h = t.git(&w, &["rev-parse", "HEAD"]);
    t.check("push --dry-run --json: only one JSON line on stdout: files, commit, branch, where the PR goes", o.rc == 0 && o.text() == want && h == head0, &[&o, &want]);
    let pj = o.text().to_string();
    std::fs::create_dir_all(w.join("skills/pfoo/scripts/__pycache__")).unwrap();
    std::fs::write(w.join("skills/pfoo/scripts/__pycache__/x.cpython-314.pyc"), [0u8, 1, 2]).unwrap();
    let o = t.kit_out(&["push", "--dry-run", "--json"]);
    t.check("push: Python caches in a skill are not sent, not listed as left out, do not stop kit check", o.rc == 0 && o.text() == pj, &[&o, &pj]);
    let _ = std::fs::remove_dir_all(w.join("skills/pfoo/scripts"));
    append(&w.join("skills/pfoo/SKILL.md"), "TopSecretName here\n");
    let o = t.kit(&["push"]);
    let (kbr, rh) = (kb(t), heads(t));
    t.check("push: check problem stops, nothing sent", o.rc != 0 && o.has("什麼都沒送") && kbr.is_empty() && rh == "main", &[&o, &kbr, &rh]);
    let o = t.kit_out(&["push", "--dry-run", "--json"]);
    t.check(
        "push --json: a check problem is error check_failed",
        o.rc != 0 && o.text() == r#"{"error": {"code": "check_failed", "message": "kit check 有問題，什麼都沒送（改好再 kit push）"}}"#,
        &[&o],
    );
    t.w(&w.join("skills/pfoo/SKILL.md"), "---\nname: pfoo\ndescription: p\n---\nok\n");
    // a kit.yaml written wrong: its content_hosts unknown, so the URL check is off: kit check's problem, nothing sent (#373)
    let ky0 = t.read(&w.join("kit.yaml"));
    t.w(&w.join("kit.yaml"), format!("{ky0}not a key\n"));
    let o = t.kit(&["push"]);
    let (kbr, rh) = (kb(t), heads(t));
    t.check("push: a kit.yaml written wrong stops it, nothing sent", o.rc != 0 && o.has("yaml: ") && o.has("什麼都沒送") && kbr.is_empty() && rh == "main", &[&o, &kbr, &rh]);
    t.w(&w.join("kit.yaml"), ky0);
    t.git(&w, &["config", "user.email", "me@home.example"]);
    let o = t.kit(&["push"]);
    let rh = heads(t);
    t.check("push: author domain must be company", o.rc != 0 && o.has("不是公司網域") && rh == "main", &[&o, &rh]);
    if !t.win() {
        let o = t.kit_out(&["push", "--dry-run", "--json"]);
        t.check(
            "push --json: error author_not_allowed",
            o.rc != 0 && o.lines().any(|l| l.starts_with(r#"{"error": {"code": "author_not_allowed", "message": "git 的作者信箱 me@home.example 不是公司網域"#)),
            &[&o],
        );
    }
    t.git(&w, &["config", "user.email", "me@corp.example"]);
    t.git(&w, &["remote", "set-url", "origin", "https://public-git.example/acme/team.git"]);
    let o = t.kit(&["push"]);
    let rh = heads(t);
    t.check("push: origin host not allowed", o.rc != 0 && o.has("public-git.example 不在允許的主機清單") && rh == "main", &[&o, &rh]);
    if !t.win() {
        let o = t.kit_out(&["push", "--dry-run", "--json"]);
        t.check(
            "push --json: error host_not_allowed",
            o.rc != 0 && o.lines().any(|l| l.starts_with(r#"{"error": {"code": "host_not_allowed", "#)) && o.lines().count() == 1,
            &[&o],
        );
    }
    t.git(&w, &["remote", "set-url", "origin", &os]);
    t.w(&w.join("notes.txt"), "local only\n");
    t.git(&w, &["add", "notes.txt"]);
    t.git(&w, &["commit", "-qm", "local only"]); // an unpushed commit on main
    let o = t.kit(&["push"]);
    t.check("push: no token -> compare URL", o.rc == 0 && o.has(&format!("開 PR：{web}/acme/team/compare/main...kit/pfoo-{day}")), &[&o]);
    let mut hl: Vec<String> = heads(t).lines().map(String::from).collect();
    hl.sort();
    let (hl, om) = (hl.join(" "), t.git(&origin, &["rev-parse", "main"]));
    t.check("push: only the kit branch is pushed", hl == format!("kit/pfoo-{day} main") && om == head0, &[&hl, &om]);
    let br = format!("kit/pfoo-{day}");
    let (s, n) = (t.git(&origin, &["log", "-1", "--format=%s", &br]), t.git(&origin, &["diff", "--name-only", "main", &br]));
    t.check("push: commit has only the item, message", s == "kit: add skill:pfoo" && n == "skills/pfoo/SKILL.md", &[&s, &n]);
    let s = t.git(&w, &["symbolic-ref", "--short", "HEAD"]);
    t.check("push: back on main, no PR request", s == "main" && reqs(&g).is_empty(), &[&s]);
    t.w(&w.join("rules/base.md"), "Be kinder.\n");
    t.kit(&["new", "rule", "pnew"]);
    t.w(&w.join("rules/pnew.md"), "x\n");
    t.env("KIT_GITEA_TOKEN", "fake-tok-123");
    let o = t.kit(&["push"]);
    t.unenv("KIT_GITEA_TOKEN");
    let (rp, ra, rb) = last(&g);
    t.check("push: PR opened, URL printed", o.rc == 0 && o.has("已開 PR：http://127.0.0.1/acme/team/pulls/1"), &[&o]);
    t.check(
        "push: PR request path, token header, head/base",
        rp == "/api/v1/repos/acme/team/pulls" && ra == "token fake-tok-123" && json(&rb, "head") == format!("kit/base-pnew-{day}") && json(&rb, "base") == "main",
        &[&rp, &ra, &rb],
    );
    // (Windows: the body read as UTF-8 too, tests/ps/push.ps1's)
    t.check(
        "push: PR title is the commit message",
        json(&rb, "title") == "kit: add rule:pnew; update rule:base" && (!t.win() || json(&rb, "body").contains("由 kit push 送出")),
        &[&rb],
    );
    t.check("push: token never printed", !o.has("fake-tok"), &[&o]);
    let tf = kc.join("gitea-token");
    t.w(&tf, "file-tok-456\n");
    chmod(&tf, 0o644);
    t.kit(&["new", "skill", "pfoo"]);
    t.w(&w.join("skills/pfoo/SKILL.md"), "---\nname: pfoo\ndescription: p\n---\nagain\n");
    let o = t.kit(&["push"]);
    let rh = heads(t);
    t.check("push: same branch name taken -> -2", o.rc == 0 && rh.lines().any(|l| l == format!("kit/pfoo-{day}-2")), &[&o, &rh]);
    let ra = last(&g).1;
    if !t.win() {
        t.check("push: token file used, loose permission warned", ra == "token file-tok-456" && o.has("chmod 600") && !o.has("file-tok"), &[&o, &ra]);
    } else {
        t.check("push: token file used, never printed", ra == "token file-tok-456" && !o.has("file-tok"), &[&o, &ra]);
        // a token file Notepad saved: UTF-8 with a BOM, UTF-16 (read as text on Windows)
        std::fs::write(&tf, [&[0xEF, 0xBB, 0xBF][..], b"bom-tok-789\r\n"].concat()).unwrap();
        t.kit(&["new", "skill", "pbom"]);
        t.w(&w.join("skills/pbom/SKILL.md"), "---\nname: pbom\ndescription: p\n---\nbom\n");
        let o = t.kit(&["push"]);
        let ra = last(&g).1;
        t.check("push: a token file with a UTF-8 BOM: the token without it", o.rc == 0 && ra == "token bom-tok-789", &[&o, &ra]);
        let u16: Vec<u8> = [0xFF, 0xFE].into_iter().chain("u16-tok-321\r\n".encode_utf16().flat_map(|c| c.to_le_bytes())).collect();
        std::fs::write(&tf, u16).unwrap();
        t.kit(&["new", "skill", "pu16"]);
        t.w(&w.join("skills/pu16/SKILL.md"), "---\nname: pu16\ndescription: p\n---\nu16\n");
        let o = t.kit(&["push"]);
        let ra = last(&g).1;
        t.check("push: a token file in UTF-16: read as text", o.rc == 0 && ra == "token u16-tok-321" && !o.has("u16-tok"), &[&o, &ra]);
    }
    let _ = std::fs::remove_file(&tf);
    if !t.win() {
        t.w(&w.join("rules/base.md"), "Be kindest.\n");
        t.env("KIT_GITEA_TOKEN", "fake-tok-123");
        let o: Out = t.kit_out(&["push", "--json"]);
        t.unenv("KIT_GITEA_TOKEN");
        let rh = heads(t);
        t.check(
            "push --json: sent, the PR's URL; nothing else on stdout",
            o.rc == 0
                && o.lines().count() == 1
                && o.has(r#""dry_run": false, "files": ["rules/base.md"], "#)
                && o.has(&format!(r#""branch": "kit/base-{day}", "into": "main", "remotes": ["origin"], "sent": true, "pr_url": "http://127.0.0.1/acme/team/pulls/1", "compare_url": "#))
                && rh.lines().any(|l| l == format!("kit/base-{day}")),
            &[&o, &rh],
        );
    }
    t.unenv("KIT_GITEA_API");
    let d = t.dir();
    t.cd(d);
}
