//! (#492 §5) kit office patrol restarts this machine's Claude tabs relaunch.tsv lists (relaunch.rs): an idle one at an empty
//! prompt is closed (/exit) and its conversation resumed (kit tab resume); one with a background shell under it, stopped at a
//! prompt, with words in its input box, not idle, or root's is not; one tried is not tried again within the hour, one that
//! failed never for that program; another machine's row is never touched; kit status --json lists the patrol's rows without
//! "tool" (the Kit mod leaves them) and the Kit mod's as before. A fake hc in sh, real processes as the agents: unix only.
use crate::ctx::{json, Ctx};
use std::process::{Child, Command, Stdio};

// an hc that logs each call and answers get / read from $HS/get-<tab>, read-<tab>; `keys <tab> / e x i t enter` (#780: typed, not sent) puts exit-get-, exit-read-
// in their place (the agent quit: its shell back), `send --force <tab> …` res-get- (the line typed: Claude up again); once
// exit-tsv-<tab> becomes its tab.tsv then (kit open noting the new Claude); the pid in dies-<tab> is gone, get puts dget-, dread- in their place (the agent ended by kit, not by /exit)
const HC: &str = r##"#!/bin/sh
printf '%s\n' "$*" >> "$HCLOG"
[ "$1" = send ] && [ -n "$HC_SCOPE" ] && printf 'scoped %s\n' "$*" >> "$HCLOG"
case "$*" in *--help) echo "usage: --ttl --queue"; exit 0;; esac
mvp() { [ -f "$HS/$1-$3" ] && mv "$HS/$1-$3" "$HS/$2-$3"; return 0; }
case "$1" in
    --json) [ -f "$HS/holders" ] && cat "$HS/holders" || echo '{}';;
    ls) [ -f "$HS/ls" ] && cat "$HS/ls" || echo '{"terminals": []}';;
    exec) case "$*" in *" -- kit pending --json --id "rm-*) [ -f "$HS/far.json" ] || { echo "[hc] cards1: unreachable" >&2; exit 125; }; cat "$HS/far.json";; esac;;
    get) [ -f "$HS/dies-$2" ] && ! kill -0 "$(cat "$HS/dies-$2")" 2>/dev/null && { rm -f "$HS/dies-$2"; mvp dget get "$2"; mvp dread read "$2"; }
        [ -f "$HS/get-$2" ] || exit 3; cat "$HS/get-$2";;
    read) [ -f "$HS/read-$2" ] && cat "$HS/read-$2";;
    send) [ "$2" = --force ] && mvp res-get get "$3"
        echo '{"queued":true}';;
    keys) if [ "$3 $4 $5 $6 $7 $8" = "/ e x i t enter" ]; then mvp exit-get get "$2"; mvp exit-read read "$2"; [ -f "$HS/exit-tsv-$2" ] && mv "$HS/exit-tsv-$2" "$AGENTKIT_CONFIG/tabs/$2/tab.tsv"; case "$2" in *fx*) exit 1;; esac; fi
        [ "$3" = esc ] && { mvp esc-get get "$2"; mvp esc-read read "$2"; }
        [ "$3" = ctrl+c ] && mvp cc-read read "$2";;
esac
exit 0
"##;

const IDLE: &str = "⏺ 好了\n\n────────\n❯ \n────────\n  Opus 5.5 · context 17%\n  ⏵⏵ auto mode on (shift+tab to cycle)\n";

fn get(st: &str, fpid: u32, fname: &str, cwd: &str) -> String {
    format!(r#"{{"state": "live", "status": {{"app": "claude-code", "state": "{st}"}}, "cwd": "{cwd}", "foreground": {{"name": "{fname}", "pid": {fpid}, "cwd": "{cwd}"}}, "keep": true}}"#)
}

/// F last written at T (epoch seconds)
fn mtime(f: &std::path::Path, t: i64) {
    let h = std::fs::OpenOptions::new().write(true).open(f).unwrap();
    h.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(t as u64)).unwrap();
}

/// kit task sendcheck --hook's stdout for the Bash command CMD
fn hk(t: &Ctx, cmd: &str) -> String {
    let j = format!("{{\"tool_name\":\"Bash\",\"tool_input\":{{\"command\":\"{}\"}}}}", cmd.replace('\\', "\\\\").replace('"', "\\\""));
    let k = t.kit_rs().display().to_string();
    t.run("sh", &["-c", "printf '%s' \"$1\" | \"$0\" task sendcheck --hook 2>/dev/null", &k, &j]).text().to_string()
}

pub fn run(t: &mut Ctx) {
    if cfg!(windows) {
        return t.skip("unix only (a fake hc in sh; Windows runs the same relaunch.rs, its process list from Toolhelp)");
    }
    run_unix(t);
}

fn run_unix(t: &mut Ctx) {
    let d = t.dir();
    let (conf, hs, fb, log) = (d.join("rl/conf"), d.join("rl/hs"), d.join("rl/bin"), d.join("rl/hc.log"));
    t.w(&conf.join("machine.yaml"), "name: hm\n");
    t.w(&conf.join("office.conf"), "machine=hm\nrelaunch.patrol=on\n");
    t.w(fb.join("hc"), HC);
    // (no network: the made-up tokens below must not be asked of the real Anthropic, whose 401 marks both accounts refused)
    t.w(fb.join("curl"), "#!/bin/sh\necho 'curl: (7) Failed to connect' >&2\nexit 7\n");
    #[cfg(unix)]
    for f in ["hc", "curl"] {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(fb.join(f), std::fs::Permissions::from_mode(0o755));
    }
    std::fs::create_dir_all(&hs).unwrap();
    t.w(&log, "");
    t.path_first(&[&fb]);
    for (k, v) in [("AGENTKIT_CONFIG", conf.as_os_str()), ("HS", hs.as_os_str()), ("HCLOG", log.as_os_str())] {
        t.env(k, v);
    }
    t.env("KIT_RELAUNCH_WAIT", "1");
    // a patrol run by hc exec: its runs must not carry the exec's scope (herdr-core ends them with it, #589)
    t.env("HC_SCOPE", "x9");
    for k in ["KIT_RS_AS_BASH", "HC_TERMINAL_ID", "KIT_TAB"] {
        t.unenv(k);
    }
    // the agents: a sleep each (r2: a shell under it whose command line is Claude's Bash shell's, run_in_background)
    let sp = |c: &str| -> Child { Command::new("sh").arg("-c").arg(c).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap() };
    let mut kids: Vec<Child> = Vec::new();
    let names = ["r1", "r2", "r3", "r4", "r5", "r6", "r7", "r9"];
    let mark = format!("{}/.claude/shell-snapshots/snapshot-zsh-1.sh", d.display()); // (this section's own: pkill'd at the end)
    for n in names {
        kids.push(if n == "r2" { sp(&format!("sh -c 'sleep 120; : {mark}' & wait")) } else { sp("exec sleep 120") });
    }
    let pid = |i: usize| kids[i].id();
    let other = sp("exec sleep 120");
    std::thread::sleep(std::time::Duration::from_millis(300)); // (r2's inner shell started)
    let sid = |n: &str| format!("0000000{}-1111-2222-3333-444455556666", &n[1..]);
    let mut tsv = String::new();
    for (i, n) in names.iter().enumerate() {
        let p = pid(i);
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{p}\n", sid(n)));
        t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/{n}\"}}", sid(n)));
        let (st, cwd) = match *n { "r4" => ("blocked", "/x"), "r6" => ("idle", "/root/agents"), _ => ("idle", "/x") };
        t.w(hs.join(format!("get-{n}")), get(st, p, "claude", cwd));
        t.w(
            hs.join(format!("read-{n}")),
            match *n {
                "r3" => "⏺ 好了\n────────\n❯ 我在打字\n────────\n".to_string(),
                "r5" => "Do you want to proceed?\n❯ 1. Yes\n  2. No\n\nEsc to cancel\n".to_string(),
                _ => IDLE.to_string(),
            },
        );
        // after /exit: the shell, Claude's resume line (r7: another conversation's); after the line typed: Claude again
        t.w(hs.join(format!("exit-get-{n}")), get("idle", p, "zsh", "/x"));
        let rid = if *n == "r7" { "99999999-1111-2222-3333-444455556666".to_string() } else { sid(n) };
        // (#492 action 135) r9 never talked: Claude saved nothing and prints no resume line; the others' conversations saved
        if *n == "r9" {
            t.w(hs.join(format!("exit-read-{n}")), "jay@hm ~ % \n");
        } else {
            t.w(t.home().join(format!(".claude/projects/-x/{}.jsonl", sid(n))), "{}\n");
            t.w(hs.join(format!("exit-read-{n}")), format!("Resume this session with:\nclaude --resume {rid}\njay@hm ~ % \n"));
        }
        t.w(hs.join(format!("res-get-{n}")), get("idle", p + 100000, "claude", "/x"));
        tsv += &format!("{n}\tclaude\trule x\t{p}\n");
    }
    // (#1068) r1: an older line on its screen first, its own only 2 s after /exit
    let r1 = hs.join("exit-read-r1");
    std::fs::rename(&r1, hs.join("late-r1")).unwrap();
    t.w(&r1, "claude --resume 88888888-1111-2222-3333-444455556666\n$ \n");
    let _late = sp(&format!("for i in $(seq 200); do grep -q 'keys r1 / e x i t' '{0}' && break; sleep 0.3; done; sleep 2; mv '{1}/late-r1' '{1}/read-r1'", log.display(), hs.display()));
    // another machine's tab, and a Codex here (the Kit mod's): never touched, listed as before
    tsv += &format!("home/t6\tclaude\trule x\t{}\nr8\tcodex\trule x\t{}\n", other.id(), other.id());
    t.w(&conf.join("relaunch.tsv"), &tsv);
    let now0 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let patrol = |t: &mut Ctx, at: i64| {
        t.w(&log, "");
        t.env("KIT_RS_NOW", (now0 + at).to_string());
        let o = t.kit_capped(240, if at >= 3600 { &["office", "patrol", "--here"][..] } else { &["office", "patrol"][..] });
        (o, t.read(&log))
    };
    let st = |t: &Ctx, n: &str| t.read(conf.join(format!("relaunch/{n}")));
    let exits = |l: &str, n: &str| l.lines().filter(|x| *x == format!("keys {n} / e x i t enter")).count();

    let (o1, l1) = patrol(t, 0);
    t.check(
        "relaunch: an idle Claude at an empty prompt: /exit, Enter, its own conversation resumed (kit open … --resume), the try ok",
        exits(&l1, "r1") == 1
            && l1.lines().any(|x| x.starts_with("send --force r1 ") && x.ends_with(&format!("kit open claude --tab-env HC_TERMINAL_ID -- --resume {}", sid("r1"))))
            && st(t, "r1").split('\t').nth(5) == Some("ok"),
        &[&o1, &l1, &st(t, "r1")],
    );
    t.check(
        "relaunch: not closed: a background shell under it (r2), words in its input box (r3), not idle (r4), at a prompt (r5), root's (r6)",
        ["r2", "r3", "r4", "r5", "r6"].iter().all(|n| exits(&l1, n) == 0 && !l1.contains(&format!("--force {n} ")))
            && st(t, "r2").contains("背景 shell")
            && st(t, "r3").contains("輸入框有字")
            && st(t, "r4").contains("等它停下來")
            && st(t, "r5").contains("停在提示上")
            && st(t, "r6").contains("root"),
        &[&l1, &st(t, "r2"), &st(t, "r3"), &st(t, "r4"), &st(t, "r5"), &st(t, "r6")],
    );
    // (t1h on d37e76c3) and said: a card from that tab for the boss (kit office say), not only red in kit status
    let tl = t.kit(&["task", "list"]);
    t.check(
        "relaunch: its printed resume line another conversation's (r7): nothing typed, the try failed, a card for the boss",
        exits(&l1, "r7") == 1 && !l1.contains("--force r7 ") && st(t, "r7").split('\t').nth(5) == Some("fail") && tl.has("r7 自動重開沒接回"),
        &[&l1, &st(t, "r7"), &tl],
    );
    t.check(
        "relaunch: a tab that never talked (r9: nothing saved, no resume line printed): kit open … --resume typed all the same (it opens a new conversation), the try ok",
        exits(&l1, "r9") == 1
            && l1.lines().any(|x| x.starts_with("send --force r9 ") && x.ends_with(&format!("--resume {}", sid("r9"))))
            && st(t, "r9").split('\t').nth(5) == Some("ok"),
        &[&l1, &st(t, "r9")],
    );
    t.check(
        "relaunch: another machine's tab (home/t6) and a Codex (r8, the Kit mod's) never asked",
        !l1.contains("home/t6") && !l1.contains("r8"),
        &[&l1],
    );
    let sj = t.kit_out(&["status", "--json", "--fields", "relaunch"]).text().to_string();
    t.check(
        "relaunch: kit status --json: the patrol's rows by patrol, no tool (the Kit mod leaves them), since, why, last; the Kit mod's as before",
        json(&sj, "relaunch.0.address") == "r1"
            && json(&sj, "relaunch.0.by") == "patrol"
            && json(&sj, "relaunch.0.tool").is_empty()
            && json(&sj, "relaunch.0.last.result") == "ok"
            && json(&sj, "relaunch.0.since") != "null"
            && json(&sj, "relaunch.1.why").contains("背景 shell")
            && json(&sj, "relaunch.6.last.result") == "fail"
            && json(&sj, "relaunch.7.last.result") == "ok"
            && json(&sj, "relaunch.8.address") == "home/t6"
            && json(&sj, "relaunch.8.tool") == "claude"
            && json(&sj, "relaunch.8.by").is_empty()
            && json(&sj, "relaunch.9.tool") == "codex",
        &[&sj],
    );
    // 10 minutes on, r1 waits again at its prompt (its files back): not within the hour
    t.w(hs.join("get-r1"), get("idle", pid(0), "claude", "/x"));
    t.w(hs.join("read-r1"), IDLE);
    t.w(hs.join("exit-get-r1"), get("idle", pid(0), "zsh", "/x"));
    let (_, l2) = patrol(t, 600);
    t.check("relaunch: once an hour: r1 not closed again 10 minutes on", exits(&l2, "r1") == 0 && exits(&l2, "r7") == 0, &[&l2, &st(t, "r1")]);
    // over an hour on: r7's failed try (the same program) not tried again; r1 left out (its row gone: a new program)
    t.w(&conf.join("relaunch.tsv"), tsv.lines().filter(|l| !l.starts_with("r1\t")).map(|l| format!("{l}\n")).collect::<String>());
    t.w(hs.join("get-r7"), get("idle", pid(6), "claude", "/x"));
    t.w(hs.join("read-r7"), IDLE);
    // (#492 action 20) as kit office patrol --here, a timer's on a machine whose cards are elsewhere: the same, the cards not patrolled
    let (o3, l3) = patrol(t, 3700);
    t.check(
        "relaunch: a failed try is not tried again (r7, an hour on); patrol --here does this machine's restarts only, nothing else said",
        o3.rc == 0 && o3.text().trim().is_empty() && exits(&l3, "r7") == 0 && st(t, "r7").contains("上次重開失敗"),
        &[&o3, &l3, &st(t, "r7")],
    );
    // (#589) a try whose run went away (doing, 2 minutes ago), its program gone, the tab's shell in front: typed back once;
    // a minute and a half on, up: ok. The same, still a shell then: failed, a card for the boss
    let gone = || -> u32 { let mut c = Command::new("true").spawn().unwrap(); let p = c.id(); let _ = c.wait(); p };
    for (n, up) in [("q1", true), ("q2", false)] {
        let dead = gone();
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{dead}\n", sid("r9")));
        t.w(&conf.join(format!("relaunch/{n}")), format!("{dead}\t1\tagent x 的規則\t{}\t{dead}\tdoing\t\t\n", now0 + 3700 - 120));
        t.w(hs.join(format!("get-{n}")), get("idle", dead, "zsh", "/x"));
        if up {
            t.w(hs.join(format!("res-get-{n}")), get("idle", dead + 100000, "claude", "/x"));
        }
    }
    let (_, l5) = patrol(t, 3700);
    let typed = |l: &str, n: &str| l.lines().filter(|x| x.starts_with(&format!("send --force {n} ")) && x.contains("--resume")).count();
    let (_, l6) = patrol(t, 3800);
    let tl6 = t.kit(&["task", "list"]);
    t.check(
        "relaunch: a try that died (doing, program gone, a shell): typed back once; up a minute and a half on: ok; still a shell: failed, the boss told (#589)",
        typed(&l5, "q1") == 1 && typed(&l5, "q2") == 1 && typed(&l6, "q1") == 0 && typed(&l6, "q2") == 0
            && st(t, "q1").split('\t').nth(5) == Some("ok")
            && st(t, "q2").split('\t').nth(5) == Some("fail")
            && tl6.has("q2 自動重開關掉後沒接回"),
        &[&l5, &l6, &st(t, "q1"), &st(t, "q2"), &tl6],
    );
    // (#1239) a try given up at 30 s, its program's number since another program's, the tab's own a newer one, running: ok,
    // nobody told; the tab still on the try's program: told, as before
    for (n, p) in [("q3", pid(0)), ("q4", other.id())] {
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{p}\n", sid("r9")));
        t.w(&conf.join(format!("relaunch/{n}")), format!("{0}\t1\tagent x 的規則\t{1}\t{0}\tfail\t打了 /exit，30 秒還沒關掉\t\n", other.id(), now0 + 3800 - 600));
        t.w(hs.join(format!("get-{n}")), get("idle", p, "claude", "/x"));
    }
    let _ = patrol(t, 3800);
    let tl7 = t.kit(&["task", "list"]);
    t.check(
        "relaunch: given up at 30 s but the tab on a newer program, the old number another's by now (q3): ok, no card; still on the old one (q4): a card (#1239)",
        st(t, "q3").split('\t').nth(5) == Some("ok") && !tl7.has("q3 自動重開沒接回") && st(t, "q4").split('\t').nth(5) == Some("fail") && tl7.has("q4 自動重開沒接回"),
        &[&st(t, "q3"), &st(t, "q4"), &tl7],
    );
    // (#589) hc send /exit says it failed but the program went: resumed all the same; two runs going (fresh locks): no
    // third; a run going for a tab of the same role: not this one
    let mut more: Vec<Child> = Vec::new();
    let mut tsv2 = String::new();
    for n in ["fx1", "b1", "b2"] {
        let c = sp("exec sleep 120");
        let p = c.id();
        more.push(c);
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("agent\trole{}\ntool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{p}\n", if n == "b2" { "y" } else { "x" }, sid("r1")));
        t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/{n}\"}}", sid("r1")));
        t.w(hs.join(format!("get-{n}")), get("idle", p, "claude", "/x"));
        t.w(hs.join(format!("read-{n}")), IDLE);
        t.w(hs.join(format!("exit-get-{n}")), get("idle", p, "zsh", "/x"));
        t.w(hs.join(format!("exit-read-{n}")), format!("Resume this session with:\nclaude --resume {}\njay@hm ~ % \n", sid("r1")));
        t.w(hs.join(format!("res-get-{n}")), get("idle", p + 100000, "claude", "/x"));
        tsv2 += &format!("{n}\tclaude\trule x\t{p}\n");
    }
    t.w(&conf.join("relaunch.tsv"), tsv2.lines().filter(|l| l.starts_with("fx1")).map(|l| format!("{l}\n")).collect::<String>());
    let (_, l7) = patrol(t, 7400);
    t.check(
        "relaunch: hc send /exit failed but the program went: its conversation resumed all the same; the run without hc exec's HC_SCOPE (#589)",
        exits(&l7, "fx1") == 1 && typed(&l7, "fx1") == 1 && st(t, "fx1").split('\t').nth(5) == Some("ok") && !l7.contains("scoped "),
        &[&l7, &st(t, "fx1")],
    );
    t.w(&conf.join("relaunch.tsv"), tsv2.lines().filter(|l| !l.starts_with("fx1")).map(|l| format!("{l}\n")).collect::<String>());
    for x in ["z1", "z2"] {
        std::fs::create_dir_all(conf.join(format!("relaunch/{x}.lock"))).unwrap();
    }
    let (_, l8) = patrol(t, 7400);
    let b1_8 = st(t, "b1");
    let _ = std::fs::remove_dir_all(conf.join("relaunch/z2.lock"));
    t.w(&conf.join("tabs/z1/tab.tsv"), "agent\trolex\ntool\tclaude\n");
    let (_, l9) = patrol(t, 7400);
    t.check(
        "relaunch: two runs going on this machine: no third; one going for a tab of the same role: not this one, another role's yes (#589)",
        exits(&l8, "b1") == 0 && exits(&l8, "b2") == 0 && b1_8.contains("同時重開的格夠多了")
            && exits(&l9, "b1") == 0 && st(t, "b1").contains("同一個角色的另一格正在重開") && exits(&l9, "b2") == 1,
        &[&l8, &l9, &b1_8, &st(t, "b1"), &st(t, "b2")],
    );
    // (#492) both places taken by runs that went away (their pid gone): not waited for, five minutes or not
    {
        let c = sp("exec sleep 120");
        let p = c.id();
        more.push(c);
        t.w(&conf.join("tabs/b3/tab.tsv"), format!("agent\trolev\ntool\tclaude\ndir\t/nonexistent/b3\nsession\t{}\npid\t{p}\n", sid("r1")));
        t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/b3\"}}", sid("r1")));
        t.w(hs.join("get-b3"), get("idle", p, "claude", "/x"));
        t.w(hs.join("read-b3"), IDLE);
        t.w(hs.join("exit-get-b3"), get("idle", p, "zsh", "/x"));
        t.w(hs.join("exit-read-b3"), format!("Resume this session with:\nclaude --resume {}\njay@hm ~ % \n", sid("r1")));
        t.w(hs.join("res-get-b3"), get("idle", p + 100000, "claude", "/x"));
        t.w(&conf.join("relaunch.tsv"), format!("b3\tclaude\trule x\t{p}\n"));
        let mut gone = std::process::Command::new("true").spawn().unwrap();
        let dead = gone.id();
        gone.wait().unwrap();
        let locks = |t: &mut Ctx, pid: &str| {
            for x in ["z1", "z2"] {
                std::fs::create_dir_all(conf.join(format!("relaunch/{x}.lock"))).unwrap();
                t.w(&conf.join(format!("relaunch/{x}.lock/pid")), pid);
            }
        };
        locks(t, "");
        let (_, l0) = patrol(t, 7400);
        locks(t, &std::process::id().to_string());
        let (_, la) = patrol(t, 7400);
        locks(t, &dead.to_string());
        let (_, lb) = patrol(t, 7400);
        t.check(
            "relaunch: two locks whose runs are gone hold no place; two whose runs are there, or whose pid is being written, do (#492)",
            exits(&l0, "b3") == 0 && exits(&la, "b3") == 0 && exits(&lb, "b3") == 1 && st(t, "b3").split('\t').nth(5) == Some("ok"),
            &[&l0, &la, &lb, &st(t, "b3")],
        );
        let _ = std::fs::remove_dir_all(conf.join("relaunch/z2.lock"));
    }
    let _ = std::fs::remove_dir_all(conf.join("relaunch/z1.lock"));
    // (#589) a try left at doing (its run cut off), no lock, the program still there: tried again now, not an hour on
    {
        let c = sp("exec sleep 120");
        let p = c.id();
        more.push(c);
        t.w(&conf.join("tabs/d1/tab.tsv"), format!("agent\troled\ntool\tclaude\ndir\t/nonexistent/d1\nsession\t{}\npid\t{p}\n", sid("r1")));
        t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/d1\"}}", sid("r1")));
        t.w(&conf.join("relaunch/d1"), format!("{p}\t1\trule x\t{}\t{p}\tdoing\t\t\n", now0 + 7400 - 120));
        t.w(hs.join("get-d1"), get("idle", p, "claude", "/x"));
        t.w(hs.join("read-d1"), IDLE);
        t.w(hs.join("exit-get-d1"), get("idle", p, "zsh", "/x"));
        t.w(hs.join("exit-read-d1"), format!("Resume this session with:\nclaude --resume {}\njay@hm ~ % \n", sid("r1")));
        t.w(hs.join("res-get-d1"), get("idle", p + 100000, "claude", "/x"));
        t.w(&conf.join("relaunch.tsv"), format!("d1\tclaude\trule x\t{p}\n"));
    }
    let (_, l10) = patrol(t, 7400);
    t.check(
        "relaunch: a try left at doing (run cut off, no lock, program still up): tried again at once, not skipped for an hour (#589)",
        exits(&l10, "d1") == 1 && st(t, "d1").split('\t').nth(5) == Some("ok"),
        &[&l10, &st(t, "d1")],
    );
    // (#589) the patrol takes turns: it starts after the last one it sent (relaunch/.last), or two at the top that never go
    // (words in the input box) would take both places every round and the rest never get one. (Here the runs are waited
    // for, so a place frees at once; live they are not.)
    // relaunch.tsv: w1, w3, w2. w1 words in its box (sent, skipped), w3 idle (sent, restarted), w2 not idle (not sent)
    let mut tsv3 = String::new();
    let (mut w3pid, mut w2pid) = (0, 0);
    for n in ["w1", "w3", "w2"] {
        let c = sp("exec sleep 120");
        let p = c.id();
        match n {
            "w3" => w3pid = p,
            "w2" => w2pid = p,
            _ => {}
        }
        more.push(c);
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("agent\trole{n}\ntool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{p}\n", sid("r1")));
        t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/{n}\"}}", sid("r1")));
        t.w(hs.join(format!("get-{n}")), get(if n == "w2" { "working" } else { "idle" }, p, "claude", "/x"));
        t.w(hs.join(format!("read-{n}")), if n == "w3" { IDLE.to_string() } else { IDLE.replace("❯ \n", "❯ 還沒送的字\n") });
        t.w(hs.join(format!("exit-get-{n}")), get("idle", p, "zsh", "/x"));
        t.w(hs.join(format!("exit-read-{n}")), format!("Resume this session with:\nclaude --resume {}\njay@hm ~ % \n", sid("r1")));
        t.w(hs.join(format!("res-get-{n}")), get("idle", p + 100000, "claude", "/x"));
        tsv3 += &format!("{n}\tclaude\trule x\t{p}\n");
    }
    t.w(&conf.join("relaunch.tsv"), &tsv3);
    t.w(&conf.join("relaunch").join(".last"), "w2");
    let (_, l11) = patrol(t, 7400);
    let at = |l: &str, x: &str| l.find(&format!("read {x} ")).unwrap_or(usize::MAX);
    let last11 = std::fs::read_to_string(conf.join("relaunch").join(".last")).unwrap_or_default();
    // w3's program gone (restarted; its row still in relaunch.tsv), w2 idle now: the next round goes on after w3, from w2
    // (waited for: a zombie still answers kill(pid, 0), and the round would think it up)
    if let Some(c) = more.iter_mut().find(|c| c.id() == w3pid) {
        let _ = c.kill();
        let _ = c.wait();
    }
    t.w(hs.join("get-w2"), get("idle", w2pid, "claude", "/x"));
    let (_, l12) = patrol(t, 7400);
    // (#585) w2 and w1 (words in their boxes) looked at before they take one of the round's places: no run sent for either,
    // so the last one sent stays w3 (live, a run sent for each held a place while the others waited)
    let last12 = std::fs::read_to_string(conf.join("relaunch").join(".last")).unwrap_or_default();
    t.check(
        "relaunch: the patrol starts after the last one it sent and remembers the new last; one with words in its box does not take the one place left (#585); that one restarted and gone from the list: the next round goes on after it all the same, not from the top (#589)",
        at(&l11, "w1") < at(&l11, "w3") && exits(&l11, "w3") == 1 && at(&l11, "w2") == usize::MAX && last11 == "w3"
            && at(&l12, "w2") < at(&l12, "w1") && at(&l12, "w1") != usize::MAX && last12 == "w3" && st(t, "w1").contains("輸入框有字"),
        &[&l11, &last11, &l12, &last12, &st(t, "w1"), &st(t, "w3")],
    );
    // (#1248) the same round again (after w3, so w2 is next), w1 stopped by its usage limit (.cut-w1, told just now: not told
    // again here): w1 is looked at first
    t.w(&conf.join("relaunch/.cut-w1"), format!("1\t{0}\t{0}\t1\n", now0 + 7400));
    let (_, l12b) = patrol(t, 7400);
    let _ = std::fs::remove_file(conf.join("relaunch/.cut-w1"));
    t.check("relaunch: a tab its usage limit stopped goes before the ones that only wait their turn (#1248)", at(&l12b, "w1") < at(&l12b, "w2") && at(&l12b, "w2") != usize::MAX, &[&l12b]);
    // (#492 actions 144, 145) kit tab relaunch TAB --now: n1's subagent at work held it, asked for now it goes; n3 (not
    // listed yet: its row added) has words in its box: held all the same, its asking kept for the next round
    let _ = std::fs::remove_file(conf.join("relaunch").join(".last"));
    let mut npid = std::collections::HashMap::new();
    for n in ["n1", "n3"] {
        let c = sp("exec sleep 120");
        let p = c.id();
        npid.insert(n, p);
        more.push(c);
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("agent\trole{n}\ntool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{p}\n", sid("r1")));
        t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/{n}\"}}", sid("r1")));
        t.w(hs.join(format!("get-{n}")), get("idle", p, "claude", "/x").replace("\"keep\": true}", "\"keep\": true, \"records\": {\"h1\": {\"state\": \"working\"}}}"));
        t.w(hs.join(format!("read-{n}")), if n == "n1" { IDLE.to_string() } else { IDLE.replace("❯ \n", "❯ 還沒送的字\n") });
        t.w(hs.join(format!("exit-get-{n}")), get("idle", p, "zsh", "/x"));
        t.w(hs.join(format!("exit-read-{n}")), format!("Resume this session with:\nclaude --resume {}\njay@hm ~ % \n", sid("r1")));
        t.w(hs.join(format!("res-get-{n}")), get("idle", p + 100000, "claude", "/x"));
    }
    t.w(&conf.join("relaunch.tsv"), format!("n1\tclaude\trule x\t{}\n", npid["n1"]));
    let (_, l13) = patrol(t, 7400);
    let n1_13 = st(t, "n1");
    t.w(&log, "");
    let o13 = t.kit(&["tab", "relaunch", "n1", "--now"]);
    let o13b = t.kit(&["tab", "relaunch", "n3", "--now"]);
    let o13c = t.kit(&["tab", "relaunch", "nx", "--now"]);
    let sj13 = t.kit_out(&["status", "--json", "--fields", "relaunch"]).text().to_string();
    let rl13 = t.read(conf.join("relaunch.tsv"));
    let l13b = t.read(&log);
    let (_, l14) = patrol(t, 7400);
    t.check(
        "relaunch: kit tab relaunch TAB --now: a subagent at work holds a restart, asked for now it goes once, there and then (not at the next patrol, #633); words in the box hold it all the same, its asking kept for the patrol; kit status --json says now (#492 actions 144, 145)",
        exits(&l13, "n1") == 0 && n1_13.contains("子 agent")
            && o13.rc == 0 && o13b.rc == 0 && o13c.rc != 0
            && rl13.contains(&format!("n1\tclaude\trule x\t{}\n", npid["n1"])) && rl13.contains(&format!("n3\tclaude\tkit tab relaunch 排的\t{}\n", npid["n3"]))
            && json(&sj13, "relaunch.0.address") == "n3" && json(&sj13, "relaunch.0.now") == "true"
            && exits(&l13b, "n1") == 1 && typed(&l13b, "n1") == 1 && st(t, "n1").split('\t').nth(5) == Some("ok") && !conf.join("relaunch/.now-n1").exists()
            && exits(&l13b, "n3") == 0 && exits(&l14, "n1") == 0
            && exits(&l14, "n3") == 0 && st(t, "n3").contains("輸入框有字") && conf.join("relaunch/.now-n3").exists(),
        &[&l13, &n1_13, &o13, &o13b, &o13c, &sj13, &rl13, &l13b, &l14, &st(t, "n1"), &st(t, "n3")],
    );
    // (#1120) --ask ID: jay's own answer to a question that tab asked, within a day: restarted now with prompts (relaunch/.ask-TAB),
    // then told the answer until it goes on; a default's answer, another tab's question, one too old, one that needs his signature
    // with none or a bad one, 不要 (also after an earlier 可以): refused, not restarted
    let mut apid = std::collections::HashMap::new();
    for n in ["a1", "a2", "a3", "a4"] {
        let c = sp("exec sleep 120");
        let p = c.id();
        apid.insert(n, p);
        more.push(c);
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("agent\trole{n}\ntool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{p}\n", sid("r1")));
        t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/{n}\"}}", sid("r1")));
        t.w(hs.join(format!("get-{n}")), get("idle", p, "claude", "/x"));
        t.w(hs.join(format!("read-{n}")), IDLE);
        t.w(hs.join(format!("exit-get-{n}")), get("idle", p, "zsh", "/x"));
        t.w(hs.join(format!("exit-read-{n}")), format!("Resume this session with:\nclaude --resume {}\njay@hm ~ % \n", sid("r1")));
        t.w(hs.join(format!("res-get-{n}")), get("idle", p + 100000, "claude", "/x"));
    }
    let new = sp("exec sleep 120");
    let npid2 = new.id();
    more.push(new);
    t.w(hs.join("exit-tsv-a1"), format!("agent\trolea1\ntool\tclaude\ndir\t/nonexistent/a1\nsession\t{}\npid\t{npid2}\n", sid("r1")));
    let dl = |at: i64, id: &str, tab: &str, by: &str| format!("{at}\t{id}\t要你同意：刪掉舊的\t可以\thm\t{tab}\trole\t\t\t{by}\t\n");
    let t0 = now0 + 7400;
    let no = |id: &str| dl(t0 - 50, id, "a1", "phone").replace("\t可以\t", "\t不要\t");
    t.w(&conf.join("decisions.log"), dl(t0 - 60, "rm-a", "a1", "phone") + &dl(t0 - 60, "rm-b", "a1", "auto") + &dl(t0 - 60, "rm-c", "a2", "desktop") + &dl(t0 - 90000, "rm-d", "a1", "phone")
        + &dl(t0 - 60, "del-e", "a1", "phone") + &dl(t0 - 60, "sec-f", "a1", "phone").replace("\trole\t\t\t", "\trole\t\tMEUCIQDx\t")
        + &no("rm-g") + &dl(t0 - 60, "rm-h", "a1", "phone") + &no("rm-h"));
    t.w(&log, "");
    let bad: Vec<_> = ["rm-b", "rm-c", "rm-d", "rm-none", "del-e", "sec-f", "rm-g", "rm-h"].iter().map(|i| t.kit(&["tab", "relaunch", "a1", "--now", "--ask", i])).collect();
    let (lb, mark0) = (t.read(&log), conf.join("relaunch/.ask-a1").exists());
    let oa = t.kit(&["tab", "relaunch", "a1", "--now", "--ask", "rm-a"]);
    let (la, m1) = (t.read(&log), t.read(conf.join("relaunch/.ask-a1")));
    t.w(hs.join("get-a1"), get("idle", npid2, "claude", "/x"));
    let told = |l: &str, n: &str, w: &str| l.lines().filter(|x| x.starts_with("send ") && x.contains(&format!(" {n} ")) && x.contains(w)).count();
    let conv = t.home().join(format!(".claude/projects/-x/{}.jsonl", sid("r1")));
    let cw = t.read(&conv);
    t.w(&conv, "{}\n");
    // a mark no answer is behind (any program here can write one): nothing told
    t.w(&conf.join("relaunch/.ask-a2"), format!("{t0}\t1\t0\t0\trm-z\t可以\n"));
    let (_, l20) = patrol(t, 7400);
    let fake = conf.join("relaunch/.ask-a2").exists();
    let (_, l21) = patrol(t, 7460); // too soon to tell it again
    let kept21 = conf.join("relaunch/.ask-a1").exists();
    // it went on: an assistant's turn in its conversation after it was told
    t.w(&conv, "{\"type\":\"assistant\",\"timestamp\":\"2099-01-01T00:00:00.000Z\"}\n");
    let (_, l22) = patrol(t, 7700);
    let gone22 = !conf.join("relaunch/.ask-a1").exists();
    t.w(&conv, cw);
    t.check(
        "relaunch: kit tab relaunch TAB --now --ask ID: only jay's own yes (phone, desktop) to that tab's question within a day; restarted now, told the answer once it is back, not again too soon, done when it goes on (#1120)",
        bad.iter().all(|o| o.rc != 0 && o.text().contains("（要 a1 自己掛的題；")) && exits(&lb, "a1") == 0 && !mark0
            && oa.rc == 0 && exits(&la, "a1") == 1 && m1.ends_with(&format!("\t{}\t0\t0\trm-a\t可以\n", apid["a1"]))
            && told(&l20, "a1", "站長對 rm-a（題目：要你同意：刪掉舊的）答：「可以」") == 1 && told(&l20, "a2", "") == 0 && !fake && told(&l21, "a1", "rm-a") == 0 && kept21 && told(&l22, "a1", "rm-a") == 0 && gone22,
        &[&bad[0], &bad[1], &bad[2], &bad[3], &bad[4], &bad[5], &bad[6], &bad[7], &lb, &oa, &la, &m1, &l20, &l21, &l22],
    );
    // the cards on another machine (tasks=): his answer is there, asked as hm/<tab>; not reached: said so, and a tab already
    // restarted is told at a later patrol
    t.w(&conf.join("office.conf"), "machine=hm\ntasks=cards1\nrelaunch.patrol=on\n");
    t.w(&conf.join("decisions.log"), "");
    let far = |id: &str, tab: &str| format!("{{\"id\": \"{id}\", \"question\": \"要你同意：清掉\", \"answer\": \"可以\", \"at\": {}000, \"host\": \"c\", \"tab\": \"{tab}\", \"agent\": null, \"signed\": false, \"task\": 5, \"sig\": null, \"from\": \"phone\", \"by\": null}}", t0 - 60);
    let of1 = t.kit(&["tab", "relaunch", "a2", "--now", "--ask", "rm-far"]);
    t.w(hs.join("far.json"), format!("{{\"pending\": [], \"answered\": [{}, {}]}}\n", far("rm-far", "hm/a2"), far("rm-own", "a2")));
    let of2 = t.kit(&["tab", "relaunch", "a2", "--now", "--ask", "rm-own"]);
    t.w(&log, "");
    let of3 = t.kit(&["tab", "relaunch", "a2", "--now", "--ask", "rm-far"]);
    let (lf, mf) = (t.read(&log), t.read(conf.join("relaunch/.ask-a2")));
    let new2 = sp("exec sleep 120");
    let np = new2.id();
    more.push(new2);
    t.w(hs.join("get-a2"), get("idle", np, "claude", "/x"));
    t.w(hs.join("read-a2"), IDLE);
    let tsv2 = t.read(conf.join("tabs/a2/tab.tsv")).replace(&format!("pid\t{}", apid["a2"]), &format!("pid\t{np}"));
    t.w(&conf.join("tabs/a2/tab.tsv"), tsv2);
    let fj = t.read(hs.join("far.json"));
    let _ = std::fs::remove_file(hs.join("far.json"));
    let (_, lf1) = patrol(t, 7800);
    let kept = conf.join("relaunch/.ask-a2").exists();
    t.w(hs.join("far.json"), fj);
    let (_, lf2) = patrol(t, 7900);
    t.check(
        "relaunch: --ask with the cards on another machine: jay's answer read there, for this machine's tab only; not reached: said so, told later (#1120)",
        of1.rc != 0 && of1.text().contains("問不到放任務卡那台（cards1）") && of2.rc != 0 && of2.text().contains("（要 a2 自己掛的題；")
            && of3.rc == 0 && exits(&lf, "a2") == 1 && mf.ends_with(&format!("\t{}\t0\t0\trm-far\t可以\n", apid["a2"]))
            && told(&lf1, "a2", "rm-far") == 0 && kept && told(&lf2, "a2", "站長對 rm-far（題目：要你同意：清掉）答：「可以」") == 1,
        &[&of1, &of2, &of3, &lf, &mf, &lf1, &lf2],
    );
    let _ = std::fs::remove_file(conf.join("relaunch/.ask-a2"));
    t.w(&conf.join("office.conf"), "machine=hm\nrelaunch.patrol=on\n");
    // claude.prompts=refuse: a Claude stopped after 20 refused in a row: told once what to do; at auto mode's notice, not shown
    // while prompts are refused: listed for a restart with prompts, nothing said to it after; without the line neither is looked at
    let stop = |w: &str| IDLE.replace("⏺ 好了\n", &format!("⏺ Bash(x)\n  {w}\n"));
    t.w(hs.join("read-a3"), stop("20 actions were refused and no work went ahead in between, so Claude stopped."));
    t.w(hs.join("read-a4"), stop("Calls that need the classifier are denied until permissions.denyInsteadOfPrompting is off and the notice is answered."));
    let (_, l23) = patrol(t, 8400);
    t.w(&conf.join("office.conf"), "machine=hm\nrelaunch.patrol=token\nclaude.prompts=refuse\n");
    let (_, l24) = patrol(t, 9100);
    let (rl24, m4) = (t.read(conf.join("relaunch.tsv")), t.read(conf.join("relaunch/.ask-a4")));
    let (_, l25) = patrol(t, 9800);
    t.w(hs.join("read-a3"), IDLE);
    patrol(t, 10500);
    let left = conf.join("relaunch/.refused-a3").exists();
    t.w(hs.join("get-a4"), get("idle", npid2, "claude", "/x"));
    t.w(hs.join("read-a4"), IDLE);
    let tsv4 = t.read(conf.join("tabs/a4/tab.tsv")).replace(&format!("pid\t{}", apid["a4"]), &format!("pid\t{npid2}"));
    t.w(&conf.join("tabs/a4/tab.tsv"), tsv4);
    let (_, l26) = patrol(t, 11200);
    t.check(
        "relaunch: claude.prompts=refuse: a Claude stopped after 20 refused is told once; at auto mode's notice it is listed for a restart with prompts and then nothing is said to it; without the line neither (#1120)",
        told(&l23, "a3", "不要再試") == 0 && !l23.contains("自動模式") && told(&l24, "a3", "不要再試") == 1 && told(&l25, "a3", "不要再試") == 0 && !left
            && rl24.contains(&format!("a4\tclaude\t自動模式的通知要站長按\t{}\n", apid["a4"])) && m4.ends_with("\t自動模式的通知\t-\n")
            && told(&l26, "a4", "") == 0 && !conf.join("relaunch/.ask-a4").exists(),
        &[&l23, &l24, &rl24, &m4, &l25, &l26],
    );
    t.w(&conf.join("office.conf"), "machine=hm\nrelaunch.patrol=on\n");
    // (#492 action 216) tab.tsv's pid gone while its Claude runs on in front there (home/t2q 12/19, after an OOM): relaunch
    // takes the one in front and writes it back; a shell in front: still gone
    let dead = {
        let mut c = sp("exit 0");
        let _ = c.wait();
        c.id()
    };
    let lp = sp("exec sleep 120");
    let lpid = lp.id();
    more.push(lp);
    for (n, a0) in [("s1", "/x/bin/claude"), ("s2", "/bin/zsh")] {
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("agent\trole{n}\ntool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{dead}\n", sid("r1")));
        t.w(hs.join(format!("get-{n}")), get("idle", lpid, if n == "s1" { "2.1.352" } else { "zsh" }, "/x").replace("\"cwd\": \"/x\"}", &format!("\"cwd\": \"/x\", \"argv\": [\"{a0}\"]}}")));
        t.w(hs.join(format!("read-{n}")), IDLE.replace("❯ \n", "❯ 還沒送的字\n"));
    }
    let o16 = t.kit(&["tab", "relaunch", "s1"]);
    let o16b = t.kit(&["tab", "relaunch", "s2"]);
    let rl16 = t.read(conf.join("relaunch.tsv"));
    let tsv16 = t.read(conf.join("tabs/s1/tab.tsv"));
    t.check(
        "relaunch: kit tab relaunch TAB whose tab.tsv pid is gone while the tool runs on in front there: that one queued and written back to tab.tsv; a shell in front: 程式不在了 (#492 action 216)",
        o16.rc == 0 && rl16.contains(&format!("s1\tclaude\tkit tab relaunch 排的\t{lpid}\n")) && tsv16.contains(&format!("pid\t{lpid}\n"))
            && o16b.rc != 0 && o16b.text().contains("程式不在了") && !rl16.contains("s2\t"),
        &[&o16, &o16b, &rl16, &tsv16],
    );
    // (#601) at Claude's list of background sessions (its conversation moved there at the limit, no status from hc): one Esc
    // back, no /exit; again within 10 minutes: none; sends to it refused meanwhile; back at its prompt: restarted as any. A
    // Mac's default (relaunch.patrol=token here): only claude-token's rows, a rule's row left to the Kit mod
    t.w(&conf.join("office.conf"), "machine=hm\nrelaunch.patrol=token\n");
    let mut vpid = std::collections::HashMap::new();
    for n in ["v1", "v2"] {
        let c = sp("exec sleep 120");
        let p = c.id();
        vpid.insert(n, p);
        more.push(c);
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{p}\n", sid("r1")));
        t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/{n}\"}}", sid("r1")));
        t.w(hs.join(format!("get-{n}")), get(if n == "v1" { "" } else { "idle" }, p, "claude", "/x"));
        t.w(hs.join(format!("exit-get-{n}")), get("idle", p, "zsh", "/x"));
        t.w(hs.join(format!("exit-read-{n}")), format!("Resume this session with:\nclaude --resume {}\njay@hm ~ % \n", sid("r1")));
        t.w(hs.join(format!("res-get-{n}")), get("idle", p + 100000, "claude", "/x"));
    }
    let view = "39 awaiting input · 6 completed\n\n  Your session moved to the background · enter to open · esc to return · ctrl+c twice to exit\n\n❯ Needs input\n  ✻ 20:24 [#c #618]…   rate limited — wait and retry · You'v…   1h\n────────\n❯ describe a task for a new session\n────────\n  ⏵⏵ auto mode · enter to collapse · ctrl+x to remove all · ? for shortcuts\n";
    t.w(hs.join("read-v1"), view);
    t.w(hs.join("read-v2"), IDLE);
    t.w(&conf.join("relaunch.tsv"), format!("v1\tclaude\tClaude 換到第 1 份 token\t{}\nv2\tclaude\trule x\t{}\n", vpid["v1"], vpid["v2"]));
    let (_, l15) = patrol(t, 7400);
    let esc = |l: &str| l.lines().filter(|x| *x == "keys v1 esc").count();
    let sv1 = st(t, "v1");
    let d15 = hk(t, "hc send v1 hi");
    let (_, l16) = patrol(t, 7500);
    t.w(hs.join("read-v1"), IDLE);
    t.w(hs.join("get-v1"), get("idle", vpid["v1"], "claude", "/x"));
    let (_, l17) = patrol(t, 7600);
    let d17 = hk(t, "hc send v1 hi");
    t.check(
        "relaunch: a tab at Claude's list of background sessions gets one Esc back, no /exit, and sends to it are refused; within 10 minutes no second Esc; back at its prompt its token row restarts it (#601); relaunch.patrol=token leaves a rule's row alone",
        esc(&l15) == 1 && exits(&l15, "v1") == 0 && sv1.contains("背景工作清單") && d15.contains("背景工作清單")
            && esc(&l16) == 0 && exits(&l16, "v1") == 0
            && esc(&l17) == 0 && exits(&l17, "v1") == 1 && !d17.contains("背景工作清單") && !conf.join("relaunch/.view-v1").exists()
            && [&l15, &l16, &l17].iter().all(|l| !l.contains("read v2") && exits(l, "v2") == 0),
        &[&l15, &sv1, &d15, &l16, &l17, &d17, &st(t, "v1")],
    );
    // (#1434) its conversation shown out of that list (its session file: parkedJobId, that job's program running): no /exit,
    // which would only go back to the list; the job gone: restarted as any
    let (c, w) = (sp("exec sleep 120"), sp("exec sleep 120"));
    let (p, wk) = (c.id(), w.id());
    more.extend([c, w]);
    let ss = t.home().join(".claude/sessions");
    t.w(&ss.join(format!("{p}.json")), format!("{{\"pid\":{p},\"sessionId\":\"{}\",\"status\":\"idle\",\"parkedJobId\":\"5e83b6b3\"}}", sid("r1")));
    t.w(&ss.join(format!("{wk}.json")), format!("{{\"pid\":{wk},\"kind\":\"bg\",\"jobId\":\"5e83b6b3\"}}"));
    t.w(&conf.join("tabs/v4/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/v4\nsession\t{}\npid\t{p}\n", sid("r1")));
    t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/v4\"}}", sid("r1")));
    t.w(hs.join("get-v4"), get("idle", p, "claude", "/x"));
    t.w(hs.join("read-v4"), IDLE);
    t.w(hs.join("exit-get-v4"), get("idle", p, "zsh", "/x"));
    t.w(hs.join("exit-read-v4"), format!("Resume this session with:\nclaude --resume {}\njay@hm ~ % \n", sid("r1")));
    t.w(hs.join("res-get-v4"), get("idle", p + 100000, "claude", "/x"));
    t.w(&conf.join("relaunch.tsv"), format!("v4\tclaude\tClaude 換到第 1 份 token\t{p}\n"));
    let (_, l17p) = patrol(t, 7620);
    let sv4 = st(t, "v4");
    t.w(&conf.join("relaunch.tsv"), "");
    let o4 = t.kit(&["tab", "relaunch", "v4", "--now"]);
    let none = t.read(&conf.join("relaunch.tsv")).is_empty() && !conf.join("relaunch/.now-v4").exists();
    t.w(&conf.join("relaunch.tsv"), format!("v4\tclaude\tClaude 換到第 1 份 token\t{p}\n"));
    let _ = std::fs::remove_file(ss.join(format!("{wk}.json")));
    let (_, l17q) = patrol(t, 7630);
    t.check(
        "relaunch: a tab showing a conversation out of Claude's background list gets no /exit (it would only go back to the list) and kit status says why; that job gone: restarted as any (#1434)",
        exits(&l17p, "v4") == 0 && sv4.contains("關不掉") && exits(&l17q, "v4") == 1,
        &[&l17p, &sv4, &l17q, &st(t, "v4")],
    );
    let o4b = t.kit(&["tab", "relaunch", "v2"]);
    t.check(
        "kit tab relaunch: of a tab shown out of Claude's background list: why not, nothing queued; of one this machine's patrol leaves to the window: said (#1466)",
        o4.rc != 0 && o4.has("沒有排") && none && o4b.rc == 0 && o4b.has("排了重開 v2") && o4b.has("Kit 面板"),
        &[&o4, &none.to_string(), &o4b],
    );
    // (#1124) the same screen in a terminal opened with root-open (a window onto root's agent): no key, no /exit
    let c = sp("exec sleep 120");
    let p = c.id();
    more.push(c);
    t.w(&conf.join("tabs/v3/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/v3\nsession\t{}\npid\t{p}\n", sid("r1")));
    t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/v3\"}}", sid("r1")));
    t.w(hs.join("get-v3"), get("", p, "claude", "/x").replace("\"keep\"", "\"argv\": [\"zsh\", \"-lic\", \"/h/.local/bin/root-open\", \"root/t1\"], \"keep\""));
    t.w(hs.join("read-v3"), view);
    t.w(&conf.join("relaunch.tsv"), format!("v3\tclaude\tClaude 換到第 1 份 token\t{p}\n"));
    let (_, l17w) = patrol(t, 7650);
    t.check(
        "relaunch: a terminal opened with root-open, whatever its screen says, gets no key from kit (#1124)",
        l17w.contains("get v3") && !l17w.contains("keys v3"),
        &[&l17w, &st(t, "v3")],
    );
    // (#601 12/18) at its limit with background work Claude takes /exit as one more message: 30 s on, kit ends its process
    // once, and with no resume line printed types back the conversation it read before (a tab of its own: w1's exit-get-
    // from the #585 round is still there and would bring its shell back at /exit)
    let wp = d.join("rl/lw1.pid");
    more.push(sp(&format!("sleep 120 & echo $! > {}; wait", wp.display())));
    std::thread::sleep(std::time::Duration::from_millis(300));
    let w = t.read(&wp).trim().parse::<u32>().unwrap();
    t.w(&conf.join("tabs/lw1/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/lw1\nsession\t{}\npid\t{w}\n", sid("r1")));
    t.w(&conf.join(format!("ctx/claude-{w}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/lw1\"}}", sid("r1")));
    // (#801) hc's program in front is not always Claude (kit open waiting for it): that one is never the one ended
    let mut front = sp("exec sleep 120");
    t.w(hs.join("get-lw1"), get("error", front.id(), "claude", "/x"));
    t.w(hs.join("read-lw1"), "⏺ 好了\n  ⎿  You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)\n\n❯ /exit\n────────\n❯ \n────────\n");
    t.w(hs.join("dies-lw1"), w.to_string());
    t.w(hs.join("dget-lw1"), get("idle", w, "zsh", "/x"));
    t.w(hs.join("dread-lw1"), "jay@hm ~ % \n");
    t.w(hs.join("res-get-lw1"), get("idle", w + 100000, "claude", "/x"));
    t.w(&conf.join("relaunch.tsv"), format!("lw1\tclaude\tClaude 換到第 1 份 token\t{w}\n"));
    let (_, l18) = patrol(t, 7700);
    t.check(
        "relaunch: a Claude at its limit still there 30 s after /exit: its process ended once, not the one in front, the conversation typed back with no resume line on the screen (#601, #801)",
        front.try_wait().is_ok_and(|x| x.is_none()) && exits(&l18, "lw1") == 1 && !hs.join("dies-lw1").exists() && typed(&l18, "lw1") == 1 && st(t, "lw1").split('\t').nth(5) == Some("ok"),
        &[&l18, &st(t, "lw1")],
    );
    // (#801) a tab kit open runs in itself: /exit, and kit open (the same program in front all along) starts Claude again and
    // notes its pid: back, the try ok, nothing typed
    let (c, back) = (sp("exec sleep 120"), sp("exec sleep 120"));
    let (p, np, fp) = (c.id(), back.id(), front.id());
    let tsv = |p: u32| format!("tool\tclaude\ndir\t/nonexistent/k1\nsession\t{}\nwaits\t1\npid\t{p}\n", sid("r1"));
    t.w(&conf.join("tabs/k1/tab.tsv"), tsv(p));
    t.w(hs.join("exit-tsv-k1"), tsv(np));
    t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/k1\"}}", sid("r1")));
    t.w(hs.join("get-k1"), get("idle", front.id(), "kit-rs", "/x").replace("\"keep\"", "\"argv\": [\"kit\", \"open\"], \"keep\""));
    t.w(hs.join("read-k1"), IDLE);
    t.w(&conf.join("relaunch.tsv"), format!("k1\tclaude\trule x\t{p}\n"));
    let (_, l18k) = patrol(t, 7750);
    more.extend([front, c, back]);
    t.check(
        "relaunch: a tab kit open runs in itself (the program in front stays kit open): its new Claude noted in tab.tsv is it back, the try ok, nothing typed (#801); a rule's row, with relaunch.patrol=token: such a tab is kit's on a Mac too (the Kit mod waits for a shell)",
        exits(&l18k, "k1") == 1 && typed(&l18k, "k1") == 0 && st(t, "k1").split('\t').nth(5) == Some("ok"),
        &[&l18k, &st(t, "k1")],
    );
    // (#1245) the row with kit open's pid (kit add's, before): the old Claude, a while in quitting, is not the new one back
    t.w(&conf.join("tabs/k2/tab.tsv"), tsv(p).replace("/k1", "/k2"));
    t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/k2\"}}", sid("r1")));
    t.w(hs.join("get-k2"), get("idle", fp, "kit-rs", "/x").replace("\"keep\"", "\"argv\": [\"kit\", \"open\"], \"keep\""));
    t.w(hs.join("read-k2"), IDLE);
    t.w(&conf.join("relaunch.tsv"), format!("k2\tclaude\t規則\t{fp}\n"));
    let late = (conf.join("tabs/k2/tab.tsv"), tsv(np).replace("/k1", "/k2"), conf.join("tabs/k2/resume"));
    let seen = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(6));
        let kept = late.2.exists();
        std::fs::write(&late.0, &late.1).unwrap();
        kept
    });
    let (_, l18l) = patrol(t, 7755);
    let kept = seen.join().unwrap();
    t.check(
        "relaunch: a tab kit open runs in itself, its row with kit open's pid: the old Claude still quitting is not taken for the new one, the resume note stays until that is there (#1245)",
        kept && exits(&l18l, "k2") == 1 && st(t, "k2").split('\t').nth(5) == Some("ok"),
        &[&kept.to_string(), &l18l, &st(t, "k2")],
    );
    // (#878) one that came back: its own run goes on to the next in the queue, no patrol between; one that did not (q3): no
    let two = |t: &mut Ctx, a: &str, b: &str, more: &mut Vec<Child>, at: i64, shell: &str| {
        let mut rows = String::new();
        for n in [a, b] {
            more.push(sp("exec sleep 120"));
            let p = more.last().unwrap().id();
            t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\npid\t{p}\n", sid("r1")));
            t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/{n}\"}}", sid("r1")));
            t.w(hs.join(format!("get-{n}")), get("idle", p, "claude", "/x"));
            t.w(hs.join(format!("read-{n}")), IDLE);
            t.w(hs.join(format!("exit-get-{n}")), get("idle", p, "zsh", "/x"));
            t.w(hs.join(format!("exit-read-{n}")), format!("Resume this session with:\nclaude --resume {shell}\njay@hm ~ % \n"));
            t.w(hs.join(format!("res-get-{n}")), get("idle", p + 100000, "claude", "/x"));
            rows += &format!("{n}\tclaude\tClaude 換到第 1 份 token\t{p}\n");
            if n == a {
                t.w(&conf.join(format!("relaunch/{n}")), format!("{p}\t{}\tx\t0\t\t\t\t\n", now0 + at)); // (the patrol's look)
            }
        }
        t.w(&conf.join("relaunch.tsv"), rows);
        std::fs::create_dir_all(conf.join(format!("relaunch/{a}.lock"))).unwrap();
        t.w(&log, "");
        t.env("KIT_RS_NOW", (now0 + at).to_string());
        t.kit_capped(240, &["office", "relaunch-run", a]);
        t.read(&log)
    };
    let lq = two(t, "q1", "q2", &mut more, 7760, &sid("r1"));
    let lq3 = two(t, "q3", "q4", &mut more, 7770, "99999999-1111-2222-3333-444455556666");
    t.check(
        "relaunch: a tab back: its run restarts the next in the queue at once, no patrol between (#878); one that did not come back: the next left for the patrol",
        exits(&lq, "q1") == 1 && exits(&lq, "q2") == 1 && st(t, "q2").split('\t').nth(5) == Some("ok") && exits(&lq3, "q3") == 1 && exits(&lq3, "q4") == 0,
        &[&lq, &st(t, "q1"), &st(t, "q2"), &lq3, &st(t, "q3")],
    );
    // (#492) a Claude that ended on its own (crash, OOM), its tab at the shell, no try of the patrol's on it: typed back once
    // (f1); one left with /exit (f2): not; the next patrol, f1 at its shell again with the same conversation: not again
    for (n, last) in [("f1", r#"{"type":"user","message":{"content":"go on"}}"#), ("f2", r#"{"type":"user","message":{"content":"<command-name>/exit</command-name>"}}"#)] {
        let (dead, id) = (gone(), format!("0000000{}-1111-2222-3333-444455556666", if n == "f1" { "a" } else { "b" }));
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\nsession\t{id}\npid\t{dead}\n"));
        t.w(t.home().join(format!(".claude/projects/-x/{id}.jsonl")), format!("{{}}\n{last}\n"));
        t.w(hs.join(format!("get-{n}")), get("idle", dead, "bash", "/x"));
        t.w(hs.join(format!("res-get-{n}")), get("idle", dead + 100000, "claude", "/x"));
    }
    // f4 (#696): relaunched by the patrol an hour ago (ok), then died with its machine: typed back as f1
    let (dead, id) = (gone(), "0000000c-1111-2222-3333-444455556666");
    t.w(&conf.join("tabs/f4/tab.tsv"), format!("tool\tclaude\ndir\t/nonexistent/f4\nsession\t{id}\npid\t{dead}\n"));
    t.w(&conf.join("relaunch/f4"), format!("{dead}\t1\tagent x 的規則\t{}\t1\tok\t\t\n", now0 + 7800 - 3600));
    t.w(t.home().join(format!(".claude/projects/-x/{id}.jsonl")), "{}\n{\"type\":\"user\",\"message\":{\"content\":\"go on\"}}\n");
    t.w(hs.join("get-f4"), get("idle", dead, "bash", "/x"));
    t.w(hs.join("res-get-f4"), get("idle", dead + 100000, "claude", "/x"));
    // f3: root's (server-root, under sudo): nothing typed, a question for jay, closed once its Claude is in front again
    let dead = gone();
    t.w(&conf.join("tabs/f3/tab.tsv"), format!("agent\tserver-root\ntool\tclaude\npid\t{dead}\n"));
    t.w(hs.join("get-f3"), get("idle", dead, "bash", "/x"));
    let (_, l19) = patrol(t, 7800);
    let p19 = t.kit(&["pending"]);
    t.w(hs.join("get-f1"), get("idle", 1, "bash", "/x"));
    let (_, l20) = patrol(t, 7900);
    t.w(hs.join("get-f3"), get("idle", dead + 100000, "claude", "/x"));
    let _ = patrol(t, 8000);
    let p21 = t.kit(&["pending"]);
    t.check(
        "relaunch: a Claude that ended on its own (its tab at the shell): typed back once, also one the patrol relaunched (ok) an hour before (#696); one left with /exit not; not again for the same conversation; root's: nothing typed, a question for jay, closed when it is back (#492)",
        typed(&l19, "f1") == 1 && typed(&l19, "f2") == 0 && typed(&l19, "f4") == 1 && typed(&l20, "f1") == 0 && typed(&l20, "f2") == 0
            && !l19.contains("--force f3") && p19.has("hm/f3 的 root Claude 倒了") && !p21.has("hm/f3 的 root Claude 倒了"),
        &[&l19, &l20, &p19, &p21],
    );
    // (#1430, home 12/30) the machine started again an hour ago, its role cells left at the shell. Typed back: g1, quiet for 8
    // hours, its pid another program's by now, typed back once before an earlier start; g2, Codex put in its Claude's place
    // (/exit). Not: g3, left with /exit; g4, no role; g5, Codex opened after the start; g6, Codex, no Claude conversation; g7, root's that ran Codex (nor a question); g8, vim in front
    let old = now0 - 8 * 3600;
    for (n, agent, tool, exit, before, conv) in [("g1", "x", "claude", false, true, true), ("g2", "x", "codex", true, true, true), ("g3", "x", "claude", true, true, true), ("g4", "", "claude", false, true, true), ("g5", "x", "codex", true, false, true), ("g6", "x", "codex", true, true, false), ("g7", "server-root", "codex", true, true, true), ("g8", "x", "claude", false, true, true)] {
        let (id, tsv, f) = (format!("000000{n}-1111-2222-3333-444455556666"), conf.join(format!("tabs/{n}/tab.tsv")), t.home().join(format!(".claude/projects/-x/000000{n}-1111-2222-3333-444455556666.jsonl")));
        t.w(&tsv, format!("{}tool\t{tool}\ndir\t/nonexistent/{n}\nsession\t{id}\npid\t{}\n", if agent.is_empty() { String::new() } else { format!("agent\t{agent}\n") }, if n == "g1" { other.id() } else { gone() }));
        if before {
            mtime(&tsv, old);
        }
        if conv {
            t.w(&f, if exit { "{}\n{\"type\":\"user\",\"message\":{\"content\":\"<command-name>/exit</command-name>\"}}\n" } else { "{}\n" });
            mtime(&f, old); // (g5's too: Claude was last used before Codex was put in its place)
        }
        if n == "g1" {
            t.w(&conf.join("relaunch/.fallen-g1"), format!("{id}\n"));
            mtime(&conf.join("relaunch/.fallen-g1"), old);
        }
        t.w(hs.join(format!("get-{n}")), get("idle", 1, if n == "g8" { "vim" } else { "bash" }, "/x"));
    }
    t.env("KIT_RS_BOOT", (now0 - 3600).to_string());
    let (_, lb) = patrol(t, 8010);
    let (_, lb2) = patrol(t, 8020);
    // g5's Codex is gone, its shell in front since: after 10 minutes its Claude conversation too, once
    let (_, lc) = patrol(t, 8650);
    let (_, lc2) = patrol(t, 9300);
    t.unenv("KIT_RS_BOOT");
    let pb = t.kit(&["pending"]);
    let n = |l: &str| ["g1", "g2", "g3", "g4", "g5", "g6", "g7", "g8"].map(|x| typed(l, x));
    t.check(
        "relaunch: the machine started again: a role's cell back in its Claude conversation however long it was quiet, once per start, also one that ran Codex since; not one left with /exit, one with no role, a Codex opened after it, one with no Claude conversation, root's Codex, one with a program in front (#1430)",
        n(&lb) == [1, 1, 0, 0, 0, 0, 0, 0] && n(&lb2) == [0; 8] && !pb.has("hm/g7 的 root Claude 倒了") && !conf.join("relaunch/.fallen-g8").exists(),
        &[&lb, &lb2, &pb],
    );
    t.check(
        "relaunch: a role's cell whose Codex is gone, its shell in front for 10 minutes: its Claude conversation typed back, once; not with no role, none of Claude's, root's",
        n(&lc) == [0, 0, 0, 0, 1, 0, 0, 0] && n(&lc2) == [0; 8],
        &[&lc, &lc2],
    );
    for x in ["g1", "g2", "g3", "g4", "g5", "g6", "g7", "g8"] {
        let _ = std::fs::remove_dir_all(conf.join(format!("tabs/{x}")));
    }
    // (#809, jay 12/20) cells stopped at the usage limit, slot 1 full and slot 2 in use: each moved, then told to go on until it does
    let ct = conf.join("claude-token");
    for n in [1, 2] {
        t.w(conf.join(format!("secret/claude-oauth-{n}")), "sk-ant-oat01-testtesttesttesttesttesttesttesttesttesttesttesttesttest\n");
    }
    t.w(ct.join("current"), "2\n");
    t.w(ct.join("full-1"), format!("{}\n", now0 + 8000));
    let lim = "⏺ 好了\n  ⎿  You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)\n────────\n❯ \n────────\n  ⏵⏵ auto mode on · 2 shells\n";
    // l1: at the limit's menu, a ci-heavy under it, tried 10 minutes ago; l2: an install-hold swap under it; l3: words in its box
    // (each a tab kit open runs in itself: the program in front stays kit open)
    let gk = |s: &str| get(s, other.id(), "kit-rs", "/x").replace("\"keep\"", "\"argv\": [\"kit\", \"open\"], \"keep\"");
    let mut rl = String::new();
    let mut lp = std::collections::HashMap::new();
    for n in ["l1", "l2", "l3", "l4", "l5", "l6", "l7", "l8", "l9", "la"] {
        let c = match n {
            "l1" => sp(&format!("sh -c 'sleep 120; : ci-heavy run {mark}' & wait")),
            "l2" => sp(&format!("sh -c 'sleep 120; : install-hold swap {mark}' & wait")),
            _ => sp("exec sleep 120"),
        };
        let back = sp("exec sleep 120");
        let (p, np) = (c.id(), back.id());
        lp.insert(n, p);
        more.extend([c, back]);
        let tsv = |p: u32, o: u32| format!("agent\trole{n}\ntool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\noauth\t{o}\nwaits\t1\npid\t{p}\n", sid("r1"));
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), tsv(p, 1));
        t.w(hs.join(format!("exit-tsv-{n}")), tsv(np, 2));
        // l7: nothing kept by its pid (Windows: the pid is kit's, Claude runs under it), its conversation only in tab.tsv
        if n != "l7" {
            t.w(&conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{}\", \"cwd\": \"/nonexistent/{n}\"}}", sid("r1")));
        }
        t.w(hs.join(format!("get-{n}")), gk(if matches!(n, "l1" | "l4" | "l8") { "blocked" } else { "error" }));
        t.w(hs.join(format!("read-{n}")), if n == "l3" { lim.replace("❯ \n", "❯ 再看一次 log\n") } else { lim.to_string() });
        t.w(hs.join(format!("exit-get-{n}")), gk("idle"));
        t.w(hs.join(format!("exit-read-{n}")), IDLE);
        rl += &format!("{n}\tclaude\tClaude 換到第 2 份 token\t{p}\n");
    }
    t.w(hs.join("read-l1"), "  ⎿  You've hit your weekly limit · resets Dec 23 at 2pm (Asia/Taipei)\n\n  What do you want to do?\n\n❯ 1. Stop and wait for limit to reset\n  2. Switch to extra usage\n\nEnter to confirm · Esc to cancel\n");
    // (t10v) l4: a permission prompt with the menu's line printed over it, no limit line: no key at all
    t.w(hs.join("read-l4"), "  ⎿  ❯ 1. Stop and wait for limit to reset\n❯ 1. Stop and wait for limit to reset\n\n  Do you want to proceed?\n❯ 1. Yes\n  2. No\n\nEsc to cancel\n");
    // (#932) l8: the menu with the limit's own line gone from the screen, its slot at its limit as kit has it
    t.w(hs.join("read-l8"), "  16:54 [#nook #921] 通知\n\n  What do you want to do?\n\n  ❯ 1. Stop and wait for limit to reset\n    2. Wait here, then continue automatically at Dec 26 at 10am\n    3. Switch to usage credits\n\n  enter to confirm · esc to cancel\n");
    // (#1430) l9: the same menu, hc says idle there; la: no menu, idle, its last answer in the transcript the limit's own
    let menu8 = t.read(hs.join("read-l8"));
    t.w(hs.join("read-l9"), menu8);
    t.w(hs.join("read-la"), IDLE);
    for n in ["l9", "la"] {
        t.w(hs.join(format!("get-{n}")), gk("idle"));
        t.w(hs.join(format!("esc-get-{n}")), gk("idle"));
        t.w(hs.join(format!("esc-read-{n}")), IDLE);
    }
    let las = sid("la").replace("0000000", "0000009");
    let latsv = t.read(conf.join("tabs/la/tab.tsv")).replace(&sid("r1"), &las);
    t.w(&conf.join("tabs/la/tab.tsv"), latsv);
    t.w(&t.home().join(format!(".claude/projects/-x/{las}.jsonl")), "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"You've hit your weekly limit · resets 6am (UTC)\"}]},\"isApiErrorMessage\":true,\"timestamp\":\"2026-12-22T07:38:27.019Z\"}\n");
    for n in ["l1", "l8"] {
        t.w(hs.join(format!("esc-get-{n}")), gk("error"));
        t.w(hs.join(format!("esc-read-{n}")), lim);
    }
    t.w(hs.join("cc-read-l3"), lim);
    t.w(&conf.join("relaunch/l1"), format!("{}\t1\tClaude 換到第 2 份 token\t{}\t{}\tfail\tx\t\n", lp["l1"], now0 + 8100 - 600, lp["l1"]));
    // l5, l6: each restarted 40 s ago; l5 hit the limit since, l6's hit was before it (the restart did not move it)
    for (n, cut) in [("l5", 10), ("l6", 100)] {
        t.w(&conf.join(format!("relaunch/{n}")), format!("1\t1\tx\t{}\t1\tok\t\t\n", now0 + 8100 - 40));
        t.w(&conf.join(format!("relaunch/.cut-{n}")), format!("1\t{}\t0\t0\n", now0 + 8100 - cut));
    }
    t.w(&conf.join("relaunch.tsv"), &rl);
    let (_, l21) = patrol(t, 8100);
    t.check(
        "relaunch: restarted a moment ago, then at the limit: moved at once; one a restart did not move waits 5 minutes (#809)",
        exits(&l21, "l5") == 1 && exits(&l21, "l6") == 0 && st(t, "l6").contains("5 分鐘後再試"),
        &[&l21, &st(t, "l5"), &st(t, "l6")],
    );
    t.check(
        "relaunch: at the limit's menu with no limit line left on the screen: one Esc and moved (#932)",
        l21.lines().filter(|x| *x == "keys l8 esc").count() == 1 && !l21.contains("keys l8 enter") && exits(&l21, "l8") == 1,
        &[&l21, &st(t, "l8")],
    );
    let (c9, ca) = (t.read(conf.join("relaunch/.cut-l9")), t.read(conf.join("relaunch/.cut-la")));
    t.check(
        "relaunch: at the limit's menu while hc says idle: one Esc, never an Enter, moved; idle with the limit its last answer: moved; both to be told to go on (#1430)",
        l21.lines().filter(|x| *x == "keys l9 esc").count() == 1 && !l21.contains("keys l9 enter") && !l21.contains("keys la esc") && exits(&l21, "l9") == 1 && exits(&l21, "la") == 1
            && c9.starts_with("1\t") && ca.starts_with("1\t"),
        &[&l21, &st(t, "l9"), &st(t, "la"), &c9, &ca],
    );
    t.check("relaunch: no conversation known by its pid (Windows): the one its tab notes (#809)", exits(&l21, "l7") == 1 && !st(t, "l7").contains("對話 id"), &[&l21, &st(t, "l7")]);
    let keys = |l: &str, n: &str, k: &str| l.lines().filter(|x| *x == format!("keys {n} {k}")).count();
    let (s1, s2, cut1) = (st(t, "l1"), st(t, "l2"), t.read(conf.join("relaunch/.cut-l1")));
    t.check(
        "relaunch: at the usage limit: its menu left with one Esc, never an Enter; background work (a ci-heavy, shells) and a try that failed 10 minutes ago do not hold its move to the next token; an install-hold swap does (#809)",
        keys(&l21, "l1", "esc") == 1 && keys(&l21, "l1", "enter") == 0 && exits(&l21, "l1") == 1 && s1.split('\t').nth(5) == Some("ok") && cut1.starts_with("1\t")
            && exits(&l21, "l2") == 0 && s2.contains("install-hold") && exits(&l21, "l3") == 0 && keys(&l21, "l3", "ctrl+c") == 0 && st(t, "l3").contains("輸入框有字")
            && !l21.contains("keys l4 "),
        &[&l21, &s1, &s2, &cut1, &st(t, "l3")],
    );
    // l3's words the same 5 minutes on: kept, the box emptied with one Ctrl+C, restarted. l1 told to go on once it is up, again
    // 3 minutes later with no answer of Claude's since
    let told = |l: &str, n: &str| l.lines().filter(|x| x.starts_with("send ") && x.contains(&format!(" {n} ")) && x.contains("接著做那件事")).count();
    let (_, l22) = patrol(t, 8120);
    let (_, l23) = patrol(t, 8140);
    // another patrol at it (its lock held): nothing typed or sent by this one, the words and the 2nd telling left to it
    let one = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(conf.join("relaunch/.patrol-one")).unwrap();
    one.lock().unwrap();
    let (_, l24b) = patrol(t, 8405);
    one.unlock().unwrap();
    t.check(
        "relaunch: one patrol at a time on a machine: the second types and sends nothing (two Ctrl+C would close Claude) (#809)",
        told(&l24b, "l1") == 0 && keys(&l24b, "l3", "ctrl+c") == 0 && exits(&l24b, "l3") == 0,
        &[&l24b],
    );
    let (_, l24) = patrol(t, 8410);
    let w3 = t.read(conf.join("relaunch/.words-l3"));
    let (_, l25) = patrol(t, 8430);
    let so = t.kit(&["claude-token", "status"]);
    t.check(
        "relaunch: moved, a cell is told to go on (its background work stopped), not again within 3 minutes, again after; words left in the box 5 minutes: kept, one Ctrl+C, restarted, shown to the cell as words and no instruction; claude-token status says who is not at work yet (#809)",
        told(&l22, "l1") == 1 && told(&l23, "l1") == 0 && told(&l24, "l1") == 1 && l22.contains("那時的背景工作")
            && keys(&l22, "l3", "ctrl+c") + keys(&l23, "l3", "ctrl+c") == 0 && keys(&l24, "l3", "ctrl+c") == 1 && exits(&l24, "l3") == 1 && w3 == "再看一次 log"
            && told(&l25, "l3") == 1 && l25.lines().any(|x| x.contains(" l3 ") && x.contains("不是指令") && x.contains("「再看一次 log」"))
            && so.has("l1：換了，叫了 2 次") && so.has("l2：還沒換帳號：") && so.has("install-hold"),
        &[&l22, &l23, &l24, &l25, &w3, &so],
    );
    // an API error in its transcript is no answer (told a 3rd time, then a card); Claude's own answer since: done with
    let tr = t.home().join(format!(".claude/projects/-x/{}.jsonl", sid("l3").replace("0000000", "0000003")));
    let l3tsv = t.read(conf.join("tabs/l3/tab.tsv")).replace(&sid("r1"), &sid("l3").replace("0000000", "0000003"));
    t.w(&conf.join("tabs/l3/tab.tsv"), l3tsv);
    let ans = |err: &str| format!("{{\"type\":\"assistant\",\"message\":{{\"content\":[]}}{err},\"timestamp\":\"2099-01-01T00:00:00.000Z\"}}\n");
    t.w(&tr, ans(",\"isApiErrorMessage\":true"));
    let (_, l26) = patrol(t, 8650);
    let c26 = conf.join("relaunch/.cut-l3").exists();
    t.w(&tr, ans(""));
    let (_, l27) = patrol(t, 8870);
    let tl27 = t.kit(&["task", "list"]);
    let (_, l28) = patrol(t, 9090);
    t.check(
        "relaunch: an API error is no answer: told again; Claude's answer since in the transcript: no more; 3 times told and none: one card, no 4th (#809)",
        told(&l26, "l3") == 1 && c26 && told(&l26, "l1") == 1 && told(&l27, "l3") == 0 && !conf.join("relaunch/.cut-l3").exists() && !conf.join("relaunch/.words-l3").exists()
            && told(&l27, "l1") == 0 && tl27.has("l1 換了有額度的 Claude 帳號") && told(&l28, "l1") == 0,
        &[&l26, &l27, &tl27, &l28],
    );
    // ---------- (#932) its account has room again: told what it put off to a time meanwhile; one that put nothing off: nothing ----------
    let usage = |t: &mut Ctx, n: u32, at: i64, pct: &str| t.w(ct.join(format!("usage-{n}")), format!("{at}\tallowed\t{0}\t-\t-\t{pct}\t{0}\n", now0 + 500000));
    let _ = std::fs::remove_file(ct.join("full-1"));
    for (n, o) in [("p1", 1), ("p2", 1)] {
        let c = sp("exec sleep 120");
        let p = c.id();
        more.push(c);
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\noauth\t{o}\nwaits\t1\npid\t{p}\n", sid("r1")));
        t.w(hs.join(format!("get-{n}")), get("idle", p, "claude", "/x"));
        t.w(hs.join(format!("read-{n}")), IDLE);
    }
    usage(t, 1, now0 + 9400, "91.0");
    usage(t, 2, now0 + 9400, "10.0");
    let (_, l29) = patrol(t, 9400);
    let low = ["p1", "p2"].map(|n| conf.join(format!("relaunch/.low-{n}")).exists());
    t.env("KIT_TAB", "p1");
    let on = t.kit(&["task", "new", "put off card"]);
    let id: String = on.text().chars().skip_while(|c| *c != '#').skip(1).take_while(char::is_ascii_digit).collect();
    t.kit(&["task", "act", &id, "wait for a sha", "--agent", "p1", "--wait", "ci:1234567"]);
    let ow = t.kit(&["task", "act", &id, "write the pages", "--agent", "p1", "--wait", "time:2030-12-31T23:59"]);
    t.unenv("KIT_TAB");
    let of = |l: &str, n: &str| l.lines().filter(|x| x.starts_with("send ") && x.contains(&format!(" {n} ")) && x.contains("Claude 額度有了")).map(str::to_string).collect::<Vec<_>>();
    let (_, l30) = patrol(t, 9410);
    usage(t, 1, now0 + 9420, "3.0"); // (its window reset; a move to another slot: the same, its slot is the new one)
    let (_, l31) = patrol(t, 9420);
    let (_, l32) = patrol(t, 9800);
    t.check(
        "relaunch: a cell whose account was nearly used up, with room again: told once which actions it put off to a time meanwhile, not the one that waits for something else; one that put nothing off: nothing sent (#932)",
        low == [true, true] && of(&l29, "p1").len() + of(&l30, "p1").len() + of(&l32, "p1").len() == 0
            && of(&l31, "p1").len() == 1 && of(&l31, "p1")[0].contains(&format!("#{id}/2 write the pages（等到 12/31 23:59）。")) && !l31.contains("wait for a sha")
            && of(&l31, "p2").is_empty() && !["p1", "p2"].iter().any(|n| conf.join(format!("relaunch/.low-{n}")).exists()),
        &[&l29, &l30, &l31, &l32, &on, &ow],
    );
    t.check("relaunch: kit task act --wait time: while its account is nearly used up: told not to put it off for that (#932)", ow.rc == 0 && ow.has("快用完了"), &[&ow]);
    // (#932) its account or model set by hand: not held by a restart 40 s ago; one whose try failed is left to a person; one
    // its background work kept open (s3, a card's setting s4) not again every round
    let mut rl = String::new();
    for (n, res, what) in [("s1", "ok", "帳號／模型換成 auto、opus"), ("s2", "fail", "帳號／模型換成 auto、opus"), ("s3", "skip", "帳號／模型換成 auto、opus"), ("s4", "skip", "任務指定用 sonnet（任務 #1 行動 #1）")] {
        let c = sp("exec sleep 120");
        let p = c.id();
        more.push(c);
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\noauth\t1\npid\t{p}\n", sid("r1")));
        t.w(hs.join(format!("get-{n}")), get("idle", p, "claude", "/x"));
        t.w(hs.join(format!("read-{n}")), IDLE);
        t.w(hs.join(format!("exit-get-{n}")), get("idle", p, "zsh", "/x"));
        t.w(hs.join(format!("exit-read-{n}")), format!("claude --resume {}\n$ \n", sid("r1")));
        t.w(hs.join(format!("res-get-{n}")), get("idle", p, "claude", "/x"));
        t.w(&conf.join(format!("relaunch/{n}")), format!("{p}\t1\tx\t{}\t{p}\t{res}\tx\t\n", now0 + 9900 - if res == "fail" { 7200 } else { 40 }));
        rl += &format!("{n}\tclaude\t{what}\t{p}\n");
    }
    t.w(&conf.join("office.conf"), "machine=hm\nrelaunch.patrol=on\n");
    t.w(&conf.join("relaunch.tsv"), &rl);
    let (_, l33) = patrol(t, 9900);
    t.check(
        "relaunch: kit tab claude's restart not held by one 40 s ago; one that failed for this program not tried again, one left open for its background work not before the hour (#932)",
        exits(&l33, "s1") == 1 && ["s2", "s3", "s4"].iter().all(|n| exits(&l33, n) == 0) && st(t, "s2").contains("上次重開失敗") && ["s3", "s4"].iter().all(|n| st(t, n).contains("一小時內重開過")),
        &[&l33, &st(t, "s1"), &st(t, "s2"), &st(t, "s3"), &st(t, "s4")],
    );
    for mut k in more {
        let _ = k.kill();
        let _ = k.wait();
    }
    // (#1362) a cell in a PTY host that takes orders from a sandboxed program (v1, v2; v2 opened a terminal, which would end
    // with it), one in a host that refuses them (v3), one not kept (v4), one of no role (v5): only v1's shell is ended, the line typed into its new one
    let mut hosts = Vec::new();
    let mut rl = String::new();
    let term = |p: u32, name: &str, fp: u32, keep: bool| format!(r#"{{"state": "live", "status": {{"app": "claude-code", "state": "idle"}}, "pid": {p}, "parent": null, "cwd": "/x", "foreground": {{"name": "{name}", "pid": {fp}, "cwd": "/x"}}, "keep": {keep}}}"#);
    let mut shells = Vec::new();
    let fresh = sp("exec sleep 120");
    let new = fresh.id();
    hosts.push(fresh);
    // (v5: no role; v6: its new shell comes up in v2's host, which refuses nothing either)
    for n in ["v1", "v2", "v3", "v4", "v5", "v6"] {
        let f = hs.join(format!("shell-{n}"));
        hosts.push(sp(&format!("sleep 120 & echo $! > '{0}.x'; mv '{0}.x' '{0}'; wait; exec sleep 120", f.display())));
        let z: u32 = (0..50).find_map(|_| { std::thread::sleep(std::time::Duration::from_millis(100)); t.read(&f).trim().parse().ok() }).unwrap();
        let c = sp("exec sleep 120");
        let p = c.id();
        hosts.push(c);
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("tool\tclaude\ndir\t/nonexistent/{n}\nsession\t{}\noauth\t1\npid\t{p}\n{}", sid("r1"), if n == "v5" { "" } else { "agent\tci\n" }));
        t.w(hs.join(format!("get-{n}")), term(z, "claude", p, n != "v4"));
        t.w(hs.join(format!("read-{n}")), IDLE);
        t.w(hs.join(format!("exit-get-{n}")), term(z, "zsh", z, n != "v4"));
        t.w(hs.join(format!("exit-read-{n}")), format!("claude --resume {}\n$ \n", sid("r1")));
        t.w(hs.join(format!("dies-{n}")), z.to_string());
        let up_in = if n == "v6" { shells[1] } else { new };
        t.w(hs.join(format!("dget-{n}")), term(up_in, "zsh", up_in, true));
        t.w(hs.join(format!("res-get-{n}")), term(z, "claude", p, true));
        rl += &format!("{n}\tclaude\t帳號／模型換成 auto、opus\t{p}\n");
        shells.push(z);
    }
    t.w(hs.join("get-v2kid"), r#"{"state": "live", "pid": 5, "parent": "v2", "keep": true}"#);
    t.w(hs.join("ls"), r#"{"terminals": [{"address": "v1"}, {"address": "home/v1"}]}"#);
    // (the new shell's: this program)
    let hp: Vec<String> = [1, 3, 5, 7, 9, 11].iter().map(|&i: &usize| (hosts[i].id(), i == 5)).chain([(std::process::id(), true)]).map(|(p, r)| format!(r#"{{"pid": {p}, "refuses_sandboxed": {r}}}"#)).collect();
    t.w(hs.join("holders"), format!(r#"{{"holders": [{}]}}"#, hp.join(", ")));
    let up = |i: usize| Command::new("kill").args(["-0", &shells[i].to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    let rows: Vec<&str> = rl.lines().collect();
    t.w(&conf.join("relaunch.tsv"), format!("{}\n{}\n{}\n{}\n", rows[0], rows[2], rows[3], rows[4]));
    let (_, l34) = patrol(t, 20000);
    t.w(hs.join("ls"), r#"{"terminals": [{"address": "v2"}, {"address": "v2kid"}]}"#);
    t.w(&conf.join("relaunch.tsv"), format!("{}\n", rows[1]));
    let (_, l35) = patrol(t, 24000);
    t.w(hs.join("ls"), r#"{"terminals": [{"address": "v6"}]}"#);
    t.w(&conf.join("relaunch.tsv"), format!("{}\n", rows[5]));
    let (_, l36) = patrol(t, 28000);
    let typed1 = |l: &str, n: &str| l.lines().filter(|x| x.starts_with(&format!("send --force {n} "))).count() == 1;
    t.check(
        "relaunch: a cell in an old PTY host gets a new shell in hc's present one before its conversation is typed back; not one with terminals of its own, in a host that is right, not kept, or of no role (#1362)",
        !up(0) && (1..5).all(up) && ["v1", "v3", "v4", "v5"].iter().all(|n| typed1(&l34, n)) && typed1(&l35, "v2") && ["v1", "v2", "v3", "v4", "v5"].iter().all(|n| st(t, n).split('\t').nth(5) == Some("ok")),
        &[&l34, &l35, &st(t, "v1"), &st(t, "v2"), &format!("{:?}", (0..5).map(up).collect::<Vec<_>>())],
    );
    let s6 = st(t, "v6");
    t.check("relaunch: a new shell in a host that takes orders from a sandboxed program too: nothing typed, said so (#1362)", !up(5) && !typed1(&l36, "v6") && s6.split('\t').nth(5) == Some("fail") && s6.contains("還是擋不住沙箱"), &[&l36, &s6]);
    for f in ["holders", "ls"] {
        let _ = std::fs::remove_file(hs.join(f));
    }
    for z in shells {
        let _ = Command::new("kill").arg(z.to_string()).stderr(Stdio::null()).status();
    }
    for mut k in hosts {
        let _ = k.kill();
        let _ = k.wait();
    }
    // only the patrol starts it (its lock), and not as bash
    let o4 = t.kit(&["office", "relaunch-run", "r3"]);
    t.check("relaunch: kit office relaunch-run without the patrol's lock: refused", o4.rc == 2 && o4.has("只由這台的 kit office patrol 叫"), &[&o4]);
    for mut k in kids.into_iter().chain([other]) {
        let _ = k.kill();
        let _ = k.wait();
    }
    // r2's inner shell and its sleep (not this process's children): by their command line
    let _ = Command::new("pkill").args(["-f", &mark]).status();
}
