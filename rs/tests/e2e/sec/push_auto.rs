//! kit push's progress (kit push --status), sending leftovers (kit push --auto), from the Stop hook (#252)
//! (tests/sh/push-auto.sh, tests/ps/push-auto.ps1).
use crate::ctx::Ctx;
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// touch -t 202001010000: changed long ago (kit push --auto leaves a file changed in the last 10 minutes)
fn old(p: &Path) {
    let f = std::fs::File::options().write(true).open(p).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_secs(1_577_836_800)).unwrap();
}
#[cfg(unix)]
fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn chmod(_: &Path, _: u32) {}
/// wait up to N × MS for F
fn wait(n: u32, ms: u64, f: impl Fn() -> bool) {
    for _ in 0..n {
        if f() {
            return;
        }
        std::thread::sleep(Duration::from_millis(ms));
    }
}

pub fn run(t: &mut Ctx) {
    let d = t.dir().join("pushauto");
    let (dw, r1, pst) = (d.join("work"), d.join("one.git"), t.home().join(".config/agentkit/push"));
    let (dws, r1s) = (dw.to_string_lossy().into_owned(), r1.to_string_lossy().into_owned());
    std::fs::create_dir_all(&d).unwrap(); // (git -C needs it there)
    t.git(&d, &["-c", "init.defaultBranch=main", "init", "-q", "--bare", &r1s]);
    t.git(&d, &["-c", "init.defaultBranch=main", "init", "-q", &dws]);
    t.w(&dw.join("kit.yaml"), "name: work\npush: direct\n");
    t.w(&dw.join("rules/mine.md"), "Mine.\n");
    for a in [&["config", "user.name", "tester"][..], &["config", "user.email", "me@home.example"], &["config", "core.autocrlf", "false"], &["add", "-A"], &["commit", "-qm", "init"], &["remote", "add", "one", r1s.as_str()], &["push", "-q", "one", "main"], &["fetch", "-q", "one"]] {
        t.git(&dw, a);
    }
    t.kit(&["init", &dws]);
    let o = t.kit_out(&["push", "--status", "--json"]);
    t.check("push --status: nothing sent yet: an empty list", o.rc == 0 && o.text() == r#"{"pushes": []}"#, &[&o]);
    // what --status makes of a push that runs, one quiet for a minute, one whose kit is gone, one done
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    let dead = {
        let mut c = std::process::Command::new(t.kit_rs()).arg("--commit").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        let id = c.id();
        let _ = c.wait();
        id
    };
    let me = std::process::id(); // (alive: lib.sh's $$, kit's KIT_PROC_TOP)
    let st = |n: &str, beat: u64, pid: u32, done: &str, res: &str| {
        t.w(&pst.join(format!("{n}.json")), format!("{{\"source\": \"{n}\", \"dry_run\": false, \"step\": 2, \"of\": 5, \"text\": \"跑 kit check\", \"started\": {now}000, \"beat\": {beat}000, \"pid\": {pid}, \"done\": {done}, \"result\": {res}}}\n"))
    };
    st("a", now, me, "false", "null");
    st("b", now - 60, me, "false", "null");
    st("c", now, dead, "false", "null");
    st("d", now - 600, dead, "true", r#"{"sent": true, "pr_url": null, "error": null}"#);
    let o = t.kit_out(&["push", "--status", "--json"]);
    t.check(
        "push --status: running, stalled by an old beat, stalled by a gone kit, done",
        o.rc == 0
            && o.has(&format!("\"pid\": {me}, \"done\": false, \"result\": null, \"stalled\": false}}, {{\"source\": \"b\""))
            && o.has(&format!("\"source\": \"b\", \"dry_run\": false, \"step\": 2, \"of\": 5, \"text\": \"跑 kit check\", \"started\": {now}000, \"beat\": {}000, \"pid\": {me}, \"done\": false, \"result\": null, \"stalled\": true}}", now - 60))
            && o.has(&format!("\"pid\": {dead}, \"done\": false, \"result\": null, \"stalled\": true}}"))
            && o.has(r#""error": null}, "stalled": false}]}"#),
        &[&o],
    );
    let o = t.kit_out(&["push", "--status", "--to", "a", "--json"]);
    t.check("push --status --to: that source only", o.text().matches("\"source\"").count() == 1 && o.has(r#"{"pushes": [{"source": "a""#), &[&o]);
    let o = t.kit(&["push", "--status"]);
    t.check(
        "push --status (for people): a line each, stalled said",
        o.lines().any(|l| l == "a：2/5 跑 kit check") && o.lines().any(|l| l.starts_with("b：2/5 跑 kit check（卡住了")),
        &[&o],
    );
    for x in ["a", "b", "c", "d"] {
        let _ = std::fs::remove_file(pst.join(format!("{x}.json")));
    }
    // a push writes its progress: done, sent, every step
    t.cd(&dw);
    let mine = dw.join("rules/mine.md");
    t.w(&mine, "Mine, changed.\n");
    t.kit(&["push", "--to", "work"]);
    let o = t.kit_out(&["push", "--status", "--to", "work", "--json"]);
    let (rm, h) = (t.git(&r1, &["rev-parse", "main"]), t.git(&dw, &["rev-parse", "HEAD"]));
    t.check(
        "push: its progress says done and sent",
        o.has(r#"{"pushes": [{"source": "work", "dry_run": false, "step": 5, "of": 5, "text": "送出了""#) && o.has(r#""done": true, "result": {"sent": true, "pr_url": null, "error": null}, "stalled": false}]}"#) && rm == h,
        &[&o, &rm, &h],
    );
    // --auto: not a file changed in the last 10 minutes
    t.w(&mine, "Mine, young.\n");
    let h0 = t.git(&dw, &["rev-parse", "HEAD"]);
    let head = |t: &Ctx| t.git(&dw, &["rev-parse", "HEAD"]);
    let o = t.kit_out(&["push", "--auto", "--json"]);
    let h = head(t);
    t.check(
        "push --auto: a file changed just now is left (someone may still be editing)",
        o.rc == 0 && o.text() == r#"{"throttled": false, "sources": [{"source": "work", "result": "skipped", "why": "rules/mine.md 10 分鐘內改過，可能還有人在改", "pr_url": null}]}"# && h == h0,
        &[&o, &h],
    );
    let o = t.kit_out(&["push", "--auto", "--json"]);
    t.check("push --auto: at most every 10 minutes", o.rc == 0 && o.text() == r#"{"throttled": true, "sources": []}"#, &[&o]);
    old(&mine);
    // waiting for the owner to let a file through (the commit hook's ask): left, nothing approved
    t.kit(&["pending", "add", "--no-task", "t", "要你同意：放行 work 的 1 個檔案", "--id", "allow-work"]);
    let o = t.kit_out(&["push", "--auto", "--force", "--json"]);
    let h = head(t);
    t.check("push --auto: a source waiting for the owner's 放行 is left", o.has(r#""result": "skipped", "why": "等站長放行檔案（kit pending 的 allow-work）""#) && h == h0, &[&o, &h]);
    t.kit(&["pending", "done", "allow-work"]);
    // a commit hook saying no: left as it was, said why
    let hk = dw.join(".git/hooks/pre-commit");
    t.w(&hk, "#!/bin/sh\necho \"hook: ask the owner\" >&2\nexit 1\n");
    chmod(&hk, 0o755);
    let o = t.kit_out(&["push", "--auto", "--force", "--json"]);
    let (h, c) = (head(t), t.git(&dw, &["diff", "--cached", "--name-only"]));
    t.check("push --auto: a commit hook refusing: skipped, nothing committed or staged", o.has(r#""result": "skipped", "why": "commit 失敗"#) && h == h0 && c.is_empty(), &[&o, &h, &c]);
    let o = t.kit_out(&["push", "--status", "--to", "work", "--json"]);
    t.check("push --status: a push that stopped says why", o.has(r#""text": "沒送出""#) && o.has(r#""done": true, "result": {"sent": false, "pr_url": null, "error": "commit 失敗"#), &[&o]);
    let _ = std::fs::remove_file(&hk);
    // kit check saying no: left
    let pw = t.home().join(".config/agentkit/private-words.txt");
    t.w(&pw, "TopSecretName\n");
    t.w(&mine, "TopSecretName\n");
    old(&mine);
    let o = t.kit_out(&["push", "--auto", "--force", "--json"]);
    let h = head(t);
    t.check("push --auto: kit check saying no: skipped, said why", o.has(r#""result": "skipped", "why": "kit check 有問題"#) && h == h0, &[&o, &h]);
    let _ = std::fs::remove_file(&pw);
    t.w(&mine, "Mine, old.\n");
    old(&mine);
    let o = t.kit(&["push", "--auto", "--force"]);
    let (rm, h, s) = (t.git(&r1, &["rev-parse", "main"]), head(t), t.git(&dw, &["log", "-1", "--format=%s"]));
    t.check("push --auto: an old clean change is sent", o.rc == 0 && o.lines().any(|l| l == "work：送出了") && rm == h && s == "kit: update rule:mine", &[&o, &rm, &h, &s]);
    // the Stop hook starts it in the background and never waits for it
    t.w(&hk, if t.win() { "#!/bin/sh\nsleep 12\n" } else { "#!/bin/sh\nsleep 6\n" });
    chmod(&hk, 0o755);
    t.w(&mine, "Mine, from the hook.\n");
    old(&mine);
    let _ = std::fs::remove_file(pst.join("auto.stamp"));
    t.env("KIT_PUSH_AUTO", "1");
    let s = Instant::now();
    let o = t.kit_in("{}", &["task", "stopcheck", "--hook"]);
    let e = s.elapsed();
    t.env("KIT_PUSH_AUTO", "0");
    // (sh: bash's $SECONDS, whole seconds, -le 3; ps: under 5)
    let fast = if t.win() { e.as_secs_f64() < 5.0 } else { e.as_secs() <= 3 };
    let es = format!("{e:?}");
    t.check("stop hook: kit push --auto in the background, not waited for", o.rc == 0 && o.text().is_empty() && fast, &[&o, &es]);
    let (wj, al) = (pst.join("work.json"), pst.join("auto.log"));
    wait(80, 250, || t.read(&wj).contains("\"text\": \"commit\""));
    let o = t.kit_out(&["push", "--status", "--to", "work", "--json"]);
    t.check("push --status: the hook's push, running at commit", o.has(r#""step": 4, "of": 5, "text": "commit""#) && o.has(r#""done": false, "result": null, "stalled": false}"#), &[&o]);
    wait(80, 500, || t.read(&al).lines().any(|l| l.starts_with("work："))); // (the line after the push is done)
    let (j, l, rm, h) = (t.read(&wj), t.read(&al), t.git(&r1, &["rev-parse", "main"]), head(t));
    t.check("stop hook: the push it started is sent, its log says so", j.contains("\"sent\": true") && l.lines().any(|x| x == "work：送出了") && rm == h, &[&j, &l, &rm, &h]);
    if !t.win() {
        t.env("KIT_PUSH_AUTO", "1");
        let o = t.kit_in("{}", &["task", "stopcheck", "--hook"]);
        t.env("KIT_PUSH_AUTO", "0");
        let l = t.read(&al);
        t.check("stop hook: again within 10 minutes: nothing started", o.rc == 0 && l.lines().filter(|x| x.starts_with("== ")).count() == 1, &[&o, &l]);
    }
    let _ = std::fs::remove_file(&hk);
    let d = t.dir();
    t.cd(d);
}
