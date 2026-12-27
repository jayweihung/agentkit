//! kit task, continued from task6 (tests/sh/task7.sh): act --agent to a tab running only a shell, the last action done (#185);
//! stopcheck's ask:, a CI wait queued, what came first (#188); event --into; the stuck line in words (#171).
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::Ctx;
use std::path::Path;
use task_env::*;

/// the fake hc of #185 (FH5): t81 runs a shell, t82 an agent, t83 one kit opened on Windows (#822: cmd.exe in front); its log in LOG
fn fh5(t: &mut Ctx, log: &Path) {
    let s = format!(
        "#!/bin/sh\ncase \"$*\" in \"get t81 --json\") echo \"{{\\\"foreground\\\":{{\\\"name\\\":\\\"bash\\\"}}}}\"; exit 0;; \"get t82 --json\") echo \"{{\\\"foreground\\\":{{\\\"name\\\":\\\"2.1.0\\\"}}}}\"; exit 0;; \"get t83 --json\") echo \"{{\\\"foreground\\\":{{\\\"argv\\\":[\\\"cmd.exe\\\",\\\"/c\\\",\\\"C:/kit/kit.cmd open claude\\\"],\\\"name\\\":\\\"cmd.exe\\\"}}}}\"; exit 0;; *--help) echo \"--ttl\"; exit 0;; esac\nprintf \"%s\\n\" \"$*\" | sed -E \"s/ [0-2][0-9]:[0-5][0-9] / /\" >> \"{}\"\necho \"{{\\\"queued\\\":true}}\"\n",
        log.display()
    );
    let hc = t.task_dir().join("fakehc/bin/hc");
    let _ = std::fs::remove_file(&hc); // (a link to the runner there: never written through)
    t.w(&hc, s);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hc, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    t.w(log, "");
    t.hc_on();
}
/// sed 's/\[#[a-z0-9-]+ #/[#ch #/g'
fn ch(s: &str) -> String {
    let mut o = String::new();
    let mut r = s;
    while let Some(i) = r.find("[#") {
        o.push_str(&r[..i]);
        let rest = &r[i + 2..];
        let n = rest.bytes().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-').count();
        if n > 0 && rest[n..].starts_with(" #") {
            o.push_str("[#ch #");
            r = &rest[n + 2..];
        } else {
            o.push_str("[#");
            r = rest;
        }
    }
    o + r
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("Linux/Mac only (tests/sh/task7.sh)");
    }
    let x = task_setup(t);
    let fl = x.tk.join("fhc5/log");
    fh5(t, &fl);
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n"); // (the supervisor's tab)

    // ---------- #185: act --agent to a tab running only a shell: refused; the last action done: who took the card told to close it ----------
    let c = new_id(t, &["185 卡"]);
    let o = tk(t, &["act", &c, "給 shell", "--agent", "t81"]);
    let mut out = format!("shell: {} {}", o.rc, o.text());
    let o = tk(t, &["act", &c, "給 agent", "--agent", "t82"]);
    out += &format!("\nagent: {}", o.rc);
    at(t, "t82", &["task", "take", &c]);
    let o = tk(t, &["act", &c, "1", "--agent", "t83"]);
    out += &format!("\nwin agent: {}", o.rc);
    t.w(&fl, "");
    let o = at(t, "t83", &["task", "act", &c, "1", "done", "--proof", "測過#1"]);
    let sent: Vec<String> = t.read(&fl).lines().filter_map(|l| l.rfind(" t82 [").map(|i| l[i + 5..].to_string())).collect();
    out += &format!("\nother: {}\n{}", o.text(), sent.join("\n"));
    let y = new_id(t, &["185 卡二"]);
    at(t, "t82", &["task", "take", &y]);
    at(t, "t82", &["task", "act", &y, "自己的"]);
    let o = at(t, "t82", &["task", "act", &y, "1", "done", "--proof", "測過#1"]);
    out += &format!("\nself: {}", o.text());
    let st = ch(&out)
        .replace(&format!("任務 #{c} "), "任務 #N ")
        .replace(&format!(" #{c}]"), " #N]")
        .replace(&format!("task done {c} "), "task done N ")
        .replace(&format!("任務 #{y} "), "任務 #M ")
        .replace(&format!("task done {y} "), "task done M ");
    let want = "shell: 1 kit: t81 那格沒有 agent 在跑（只有 shell），派了沒人做：改派別格，或先在那格開 agent\nagent: 0\nwin agent: 0\nother: 任務 #N 的行動 #1 做完了：給 agent\n  行動都做完了：告訴接卡的 t82（送給 t82）\n[#ch #N] 行動都做完了（最後一項 #1：給 agent）：照卡上的驗證驗過就 kit task done N \"下次怎麼改\" --proof \"…\"，還有事就加下一項\nself: 任務 #M 的行動 #1 做完了：自己的\n  行動都做完了：照卡上的驗證驗過就 kit task done M \"下次怎麼改\" --proof \"…\"，還有事就加下一項";
    t.check(
        "act --agent to a tab running only a shell: refused (an agent's tab: fine); the last action done: the tab that took the card told over hc to close it or add the next, or told here when it is the one marking it (#185)",
        st.trim_end_matches('\n') == want,
        &[&st],
    );

    // ---------- #693: a card with a rule still going: a round done tells no one to close it; the rule stopped: told again ----------
    let c = new_id(t, &["693 定期卡"]);
    at(t, "t82", &["task", "take", &c]);
    at(t, "t82", &["task", "act", &c, "每小時看", "--every", "1h", "--agent", "t83"]);
    tk(t, &["act", &c, "這一輪", "--agent", "t83"]);
    t.w(&fl, "");
    let o = at(t, "t83", &["task", "act", &c, "1", "done", "--proof", "測過#1"]);
    let quiet = !t.read(&fl).contains("行動都做完了");
    at(t, "t82", &["task", "every", &c, "1", "stop", "--why", "不用看了"]);
    tk(t, &["act", &c, "最後一件", "--agent", "t83"]);
    t.w(&fl, "");
    let o2 = at(t, "t83", &["task", "act", &c, "2", "done", "--proof", "測過#1"]);
    let told = t.read(&fl).lines().any(|l| l.contains(" t82 [") && l.contains("行動都做完了"));
    t.check(
        "the last action done on a card with a rule still going: no one told to close it; its rules stopped: told (#693)",
        o.has("的行動 #1 做完了") && !o.has("行動都做完了") && quiet && o2.has("行動都做完了：告訴接卡的 t82") && told,
        &[&o, &o2],
    );

    // ---------- #188: stopcheck: an ask: no one answers listed; what came first; a CI wait still queued not overdue; a wait set again after it came: a notice ----------
    let c = new_id(t, &["188 卡"]);
    t.env("HC_TERMINAL_ID", "t82");
    for a in [
        &["task", "take", &c][..],
        &["pending", "add", "--no-task", "t", "會撤掉的題", "--id", "no-such-q", "--keep"],
        &["task", "act", &c, "等沒有的題", "--wait", "ask:no-such-q"],
        &["pending", "done", "no-such-q"],
        &["task", "act", &c, "等 dev 回", "--wait", "ask:dev"],
        &["task", "act", &c, "等 CI", "--wait", "ci:abcdef1"],
        &["task", "act", &c, "等排隊的 CI", "--wait", "ci:bcdef12", "--eta", "1"],
    ] {
        t.kit(a);
    }
    t.unenv("HC_TERMINAL_ID");
    let p = x.card(&c);
    let n = now();
    let l: Vec<String> = t
        .read(&p)
        .split('\n')
        .map(|l| {
            let mut c: Vec<String> = l.split('\t').map(String::from).collect();
            if c.len() > 5 && c[1] == "wait" && c[4] == "ci:bcdef12" {
                c[0] = (n - 7200).to_string();
                c[5] = format!("4|{}", n - 7140);
            }
            c.join("\t")
        })
        .collect();
    t.w(&p, l.join("\n"));
    let mut out = format!("1: {}", at(t, "t82", &["task", "stopcheck"]).text());
    t.kit(&["event", "ci", "bcdef12", "queued"]);
    t.kit(&["event", "ci", "abcdef1", "ok"]);
    out += &format!("\n2: {}", at(t, "t82", &["task", "stopcheck"]).text());
    at(t, "t82", &["task", "act", &c, "3", "--wait", "ci:cdef123"]);
    let notes: Vec<String> = kind_lines(&p, "notice").iter().map(|l| cut(l, &[5])).filter(|l| l.contains("改等")).collect();
    out += &format!("\n3: {}\n{}", at(t, "t82", &["task", "stopcheck"]).text(), notes.join("\n"));
    let st = out.replace(&format!("任務 #{c} "), "任務 #N ").replace(&format!("task act {c} "), "task act N ");
    let want = "1: 任務 #N 還有：行動 #1 等沒有的題（等的 ask:no-such-q 不是待答題，也不是哪一格或 agent：等不到。做完就標 done，還要等就改等別的）\n任務 #N 還有：行動 #4 等排隊的 CI（等的 ci:bcdef12 過了預計時間還沒到）\n2: 先做（等的到了）：任務 #N 還有：行動 #3 等 CI（等的 ci:abcdef1 到了：ok）\n任務 #N 還有：行動 #1 等沒有的題（等的 ask:no-such-q 不是待答題，也不是哪一格或 agent：等不到。做完就標 done，還要等就改等別的）\n3: 任務 #N 還有：行動 #1 等沒有的題（等的 ask:no-such-q 不是待答題，也不是哪一格或 agent：等不到。做完就標 done，還要等就改等別的）\n行動 #3 等的 ci:abcdef1 到了，改等 ci:cdef123";
    t.check(
        "stopcheck: an ask: that is no question, tab or agent listed (ask:dev, an agent: not); a CI wait past its eta: listed, once CI says queued: not; what came listed first; a wait set again after it came: a notice on the card (#188)",
        st.trim_end_matches('\n') == want,
        &[&st],
    );

    // kit event ci|scratch OLD merged --into NEW: the branch rebased or force-pushed, who waits for OLD waits for NEW (#188 point 2, app-ci 436)
    let c = new_id(t, &["into 卡"]);
    at(t, "t82", &["task", "take", &c]);
    at(t, "t82", &["task", "act", &c, "等 land", "--wait", "ci:1111aaa"]);
    let o = t.kit(&["event", "ci", "1111aaa", "merged", "--into", "2222bbb"]);
    let key = show(t, &c).at("acts.0.wait.key").s().to_string();
    let notes: Vec<String> = kind_lines(&x.card(&c), "notice").iter().map(|l| cut(l, &[5])).filter(|l| l.contains("換成")).collect();
    let mut out = format!("into: {} {}\n{}\n{}", o.rc, o.text(), key, notes.join("\n"));
    t.kit(&["event", "ci", "2222bbb", "ok"]);
    out += &format!("\nmet: {}", show(t, &c).at("acts.0.wait.met.result").s());
    let r1 = t.kit(&["event", "ci", "3333ccc", "ok", "--into", "4444ddd"]).rc;
    let r2 = t.kit(&["event", "pr", "5", "merged", "--into", "4444ddd"]).rc;
    out += &format!("\nmisused: {r1} {r2}");
    let st = out.replace(&format!("任務 #{c} "), "任務 #N ");
    let want = "into: 0 記下事件：ci 1111aaa merged\n  任務 #N 行動 #1（t82）：等 land→ 改等 ci 2222bbb\n2222bbb\n行動 #1 等的 ci:1111aaa 換成 2222bbb（rebase 或 force push），改等 ci:2222bbb\nmet: ok\nmisused: 1 1";
    t.check(
        "event ci OLD merged --into NEW: each action waiting ci:OLD waits ci:NEW now (a notice on the card), NEW green meets it; --into only on ci/scratch merged (#188)",
        st == want,
        &[&st],
    );

    // the card's stuck line in words, as the Kit panel's waitText (#171: it showed ci:<sha>)
    let a = new_id(t, &["stk 一"]);
    tk(t, &["act", &a, "等 CI", "--agent", "t82", "--wait", "ci:9e8d7c6b5a493827"]);
    let b = new_id(t, &["stk 二"]);
    tk(t, &["act", &b, "等 t82", "--agent", "t82", "--wait", "ask:t82"]);
    let z = new_id(t, &["stk 三"]);
    tk(t, &["act", &z, "先", "--agent", "t82", "--wait", "ci:1234567"]);
    tk(t, &["act", &z, "後", "--agent", "t82", "--after", "1"]);
    tk(t, &["act", &z, "1", "done", "--proof", "測過#1"]);
    let st: Vec<String> = [&a, &b, &z].iter().map(|n| show(t, n).at("stuck").s().split('（').next().unwrap_or("").to_string()).collect();
    let st = st.join("\n");
    t.check("task show --json stuck: the wait in words (等 CI 跑完, 等 <tab> 回話), not kind:key (#171)", st == "行動 #1 等 CI 跑完\n行動 #1 等 t82 回話\n行動 #2 還沒動", &[&st]);
    // (#253) every kind in words, never its key: 「等 act 945#20」 was shown to jay as it is
    let w = new_id(t, &["stk 四"]);
    tk(t, &["act", &w, "一", "--agent", "t82"]);
    let rv = format!("review:{}", "5eed".repeat(10));
    let act = format!("act:{a}#1");
    let mut got = String::new();
    for k in [act.as_str(), &rv, "scratch:1234567", "pr:41", "deploy:31", "on:some-key", "on:subagent-abc123", "time:2099-01-02 03:04", "ask:gone-q"] {
        tk(t, &["act", &w, "1", "--wait", k]);
        got += show(t, &w).at("stuck").s().split('（').next().unwrap_or("");
        got += "\n";
    }
    let want = format!("行動 #1 等 #{a} 行動 1 做完\n行動 #1 等審查\n行動 #1 等試跑跑完\n行動 #1 等 PR #41 合併\n行動 #1 等上線\n行動 #1 等事件\n行動 #1 等背景助手做完\n行動 #1 等到 1/2 03:04\n行動 #1 等回答\n");
    t.check("task show --json stuck: every kind of wait in words, no key (#253)", got == want, &[&got, &want]);
    let v = new_id(t, &["stk 五"]);
    tk(t, &["act", &v, "收尾", "--agent", "t82"]);
    tk(t, &["act", &v, "先一", "--agent", "t82"]);
    tk(t, &["act", &v, "先二", "--agent", "t82"]);
    let af = tk(t, &["act", &v, "1", "--after", "2", "--after", "3"]);
    let sv = show(t, &v).at("stuck").s().split('（').next().unwrap_or("").to_string();
    t.check("task show --json stuck: --after named as actions, not #N alone (a card's number looks the same)", sv == "行動 #1 等行動 2、3 做完", &[&sv, &af]);
}
