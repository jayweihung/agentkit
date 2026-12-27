//! kit task, continued from task8 (tests/sh/task9.sh): an action waiting for its own event, ask:<tab>, ci:<sha> already come,
//! check-commit's kit-ci.log, scratch:<sha>, --answers, 「等 t2 審」, event cards (#257 #258), ask:<cell>'s last word.
#[path = "../task_env.rs"]
mod task_env;
#[path = "../task_sh.rs"]
mod task_sh;
use crate::ctx::Ctx;
use std::path::PathBuf;
use task_env::*;
use task_sh::*;

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only before (Linux, Mac): its fake hc programs are sh");
    }
    let x = task_setup(t);
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n"); // (the supervisor's tab)
    let wa = t.dir().join("waitact");
    let (wc, ww): (PathBuf, PathBuf) = (wa.join("conf"), wa.join("w"));
    let renew = |_: &mut Ctx| {
        fresh(&wa);
        std::fs::create_dir_all(&wc).unwrap();
        std::fs::create_dir_all(&ww).unwrap();
    };

    // ---------- an action whose after are done but that waits for its own event (ask, ci): not 等的行動都做完了還沒開始 ----------
    renew(t);
    sub(t, &x, &wc, &ww, true);
    t.kit(&["task", "new", "等放行"]);
    t.kit(&["task", "act", "1", "先審"]);
    t.kit(&["pending", "add", "--no-task", "t", "放行嗎", "--id", "x", "--keep"]);
    t.kit(&["task", "act", "1", "放行後推", "--after", "1", "--wait", "ask:x"]);
    t.kit(&["task", "act", "1", "1", "done", "--proof", "#1 審過"]);
    let o = t.kit_out(&["office", "patrol", "--json", "--idle", "0"]);
    back(t, &x);
    let j = jp(&o);
    let acts: Vec<&J> = j.at("stuck").arr().iter().filter(|s| s.at("why").is_s("act")).collect();
    t.check("office patrol: an action whose after are done but waits for its own event: not said to be waiting to start", j.at("stuck").is_arr() && acts.is_empty(), &[&o]);

    renew(t);
    x.log_clear();
    sub(t, &x, &wc, &ww, true);
    t.kit(&["task", "new", "等人回"]);
    t.kit(&["pending", "add", "--no-task", "t", "要你定", "--id", "qid"]);
    t.kit(&["task", "act", "1", "等 t9 說用哪個", "--wait", "ask:t9"]);
    t.kit(&["task", "act", "1", "等站長", "--wait", "ask:qid"]);
    back(t, &x);
    let aw1 = hc_text(t);
    let want = "在等你回（行動 #1）：等 t9 說用哪個（回答時：kit task say 1 --kind reply --answers 1 ";
    t.check(
        "task act --wait ask:<tab>: that tab told who waits for its reply and how to answer; ask:<a pending question>: no one",
        grep_c(&aw1, "在等你回") == 1 && aw1.lines().any(|l| l.find(want).is_some_and(|i| l[..i].contains("t9 "))),
        &[&aw1],
    );

    renew(t);
    sub(t, &x, &wc, &ww, true);
    t.kit(&["task", "new", "等 CI"]);
    t.kit(&["event", "ci", "abcdef1", "ok"]);
    let mut b = Buf::default();
    b.o(&t.kit_out(&["task", "act", "1", "綠了推", "--wait", "ci:abcdef1"]));
    b.o(&t.kit_out(&["task", "act", "1", "還沒跑的", "--wait", "ci:1234567"]));
    back(t, &x);
    for l in rd(&wc.join("notes/tasks/1.tsv")).lines().map(|l| cut(l, &[2, 5, 6])).filter(|l| l.starts_with("met")) {
        b.s(&l);
    }
    let pe1 = b.get();
    t.check(
        "task act --wait ci:<sha> whose result came before: met now, said (not waited on forever); one never sent: waits",
        has_line(&hm(&pe1), "任務 #1 記下行動 #1：綠了推（等 ci:abcdef1；已經綠了（HH:MM），不用等，現在就做）") && pe1.lines().filter(|l| l.starts_with("met")).count() == 1 && has_line(&hm(&pe1), "met\t設等待前就到了：ci abcdef1 綠（HH:MM）\t1|ok"),
        &[&pe1],
    );

    renew(t);
    t.git(&ww, &["init", "-q"]);
    t.w(&wa.join("m"), "# a comment\nfix x\n\nno Task line\n");
    sub(t, &x, &wc, &ww, false);
    t.env("KIT_CI", "1");
    t.env("KIT_TAB", "t3");
    let o = t.kit(&["task", "check-commit", &wa.join("m").to_string_lossy()]);
    t.unenv("KIT_CI");
    back(t, &x);
    let log = rd(&wc.join("kit-ci.log"));
    let kc1 = format!("rc={}\n{}", o.rc, log.lines().map(|l| l.split_once('\t').map_or(l, |x| x.1).to_string()).collect::<Vec<_>>().join("\n"));
    let host = { let h = sh_out("hostname", &["-s"]); if h.is_empty() { sh_out("uname", &["-n"]) } else { h } };
    let top = t.git(&ww, &["rev-parse", "--show-toplevel"]);
    let want = format!("rc=0\nt3\t{}@{}\t{}\tfix x", sh_out("id", &["-un"]), host, top);
    t.check("task check-commit, KIT_CI=1: let through, the use kept in kit-ci.log (tab, user@host, repo, subject; t1h 385)", kc1 == want, &[&kc1, &want]);

    renew(t);
    sub(t, &x, &wc, &ww, true);
    t.kit(&["task", "new", "等 main"]);
    t.kit(&["task", "act", "1", "main 綠了才收", "--wait", "ci:abcdef1"]);
    t.kit(&["task", "act", "1", "試跑綠了就推", "--wait", "scratch:abcdef1"]);
    t.kit(&["event", "scratch", "abcdef1", "ok", "--note", "試跑"]);
    let c = wc.join("notes/tasks/1.tsv");
    let n1 = rd(&c).lines().filter(|l| cut(l, &[2, 6]).starts_with("met")).count();
    t.kit(&["event", "ci", "abcdef1", "ok", "--note", "main"]);
    let m2: String = rd(&c).lines().map(|l| cut(l, &[2, 6])).filter(|l| l.starts_with("met")).map(|l| format!("{} ", cut(&l, &[2]))).collect();
    back(t, &x);
    let sx1 = format!("after scratch: {n1}\nafter ci: {m2}");
    t.check("event scratch <sha>: wakes scratch:<sha> only; ci:<sha> (main) waits for main's (t1d6, #152)", sx1 == "after scratch: 1\nafter ci: 2|ok 1|ok ", &[&sx1]);

    renew(t);
    sub(t, &x, &wc, &ww, true);
    t.kit(&["task", "new", "等 t9"]);
    t.kit(&["task", "act", "1", "上線了才驗", "--wait", "ask:t9"]);
    t.kit(&["task", "act", "1", "欄位定了才寫", "--wait", "ask:t9"]);
    kt(t, "t9", &["task", "say", "1", "--kind", "reply", "合併了、等部署，上線我叫你"]);
    kt(t, "t9", &["task", "say", "1", "--kind", "reply", "--answers", "2", "欄位定了：a、b"]);
    let bad = kt(t, "t9", &["task", "say", "1", "--kind", "reply", "--answers", "2x", "x"]).rc;
    back(t, &x);
    let mut b = Buf::default();
    b.s(&format!("bad={bad}"));
    for l in rd(&c).lines().map(|l| cut(l, &[2, 6])).filter(|l| l.starts_with("met") || l.starts_with("prog")) {
        b.s(&l);
    }
    let an1 = b.get();
    t.check(
        "task say --kind reply: progress on the ask:<tab> waits (no one woken); --answers K: only K met; --answers not numbers: usage (t1d6, #152)",
        an1 == "bad=1\nprog\t1|progress\nprog\t2|progress\nmet\t2|answered",
        &[&an1],
    );

    // (#693) an answer given while a meeting is open proposes: no action of it; closed, the same words give one
    renew(t);
    sub(t, &x, &wc, &ww, true);
    t.w(&wc.join("tabs/t2/tab.tsv"), "agent\trev\n");
    kt(t, "t1", &["task", "new", "換不換"]);
    kt(t, "t1", &["task", "meet", "1", "--with", "t2", "要不要換"]);
    let a = kt(t, "t1", &["task", "say", "1", "--kind", "reply", "我看可以換，請 t2 先看"]);
    let n0 = kind_lines(&c, "act").len();
    kt(t, "t1", &["task", "meet", "1", "--close", "換"]);
    let z = kt(t, "t1", &["task", "say", "1", "--kind", "reply", "定了，請 t2 先看"]);
    let n1 = kind_lines(&c, "act").len();
    back(t, &x);
    t.check("task say 「請 t2 先看」 with a meeting of the card open: no action; after it closed: one (#693)", n0 == 0 && n1 == 1 && z.has("（已補給 t2 的行動 #1）"), &[&a, &z]);

    // ---------- #257 #258: 「等 t2 審」, ask:<cell>, an event no action waits for, event cards ----------
    let ek = t.dir().join("ev257");
    let (ec, ew) = (ek.join("conf"), ek.join("w"));
    fresh(&ek);
    t.w(&ec.join("tabs/t2/tab.tsv"), "agent\trev\n");
    x.log_clear();
    sub(t, &x, &ec, &ew, true);
    let mut b = Buf::default();
    kt(t, "t1", &["task", "new", "改 parser"]);
    b.o(&kt(t, "t1", &["task", "say", "1", "PR #5 開了，等 t2 審"]));
    b.o(&kt(t, "t1", &["task", "say", "1", "等 t2 回"]));
    b.o(&kt(t, "t2", &["task", "say", "1", "請 t2 自己看"]));
    b.o(&kt(t, "t1", &["task", "say", "1", "--kind", "notice", "請 home/t3 看"]));
    b.o(&kto(t, "t1", &["task", "say", "1", "--json", "給 home/t3 審"]));
    kt(t, "t1", &["task", "act", "1", "合併", "--wait", "ask:t2"]);
    kt(t, "t2", &["task", "act", "1", "1", "done", "--proof", "#5 審過"]);
    kt(t, "t2", &["task", "take", "1"]);
    x.log_clear();
    b.o(&t.kit(&["event", "pr", "7", "stale", "--task", "1", "--note", "12 小時沒動；審查 home/t5"]));
    b.o(&t.kit(&["event", "pr", "7", "stale", "--task", "1", "--note", "12 小時沒動；審查 home/t5"]));
    let hc = hc_text(t);
    b.o(&t.kit(&["event", "ci", "abc1234", "fail", "--channel", "ops", "--pr", "9"]));
    b.o(&t.kit(&["event", "pr", "9", "merged"]));
    t.kit(&["event", "pr", "11", "merged"]);
    b.o(&t.kit(&["event", "ci", "2222bbb", "fail", "--channel", "ops", "--pr", "11"]));
    t.kit(&["event", "ci", "3333ccc", "fail", "--channel", "ops"]);
    let ev = ec.join("notes/tasks/events.tsv");
    let s = rd(&ev) + &format!("{}\tci\t3333ccc\tok\t\t\t\n", now());
    std::fs::write(&ev, s).unwrap();
    let p = t.kit(&["office", "patrol"]);
    for l in p.lines().filter(|l| l.contains("自動收")) {
        b.s(l);
    }
    back(t, &x);
    let mut e = hm(&b.0);
    for f in 1..=4 {
        e.push_str(&format!("#{f}\n"));
        for l in cut_kinds(&ec.join(format!("notes/tasks/{f}.tsv")), &[2, 5, 6, 7], &["act", "met", "done", "actdone"]) {
            e.push_str(&hm(&l));
            e.push('\n');
        }
    }
    e.push_str("hc:\n");
    e.push_str(&hc);
    let e71 = e.trim_end_matches('\n').to_string();
    let s1 = between(&e71, "#1", "#2");
    let acts1: Vec<&str> = s1.lines().filter(|l| l.starts_with("act") && !l.starts_with("actd")).collect();
    t.check(
        "task say 「等 t2 審」「給 home/t3 審」: an action for that cell (one line said, JSON auto_act); not again while it has one, not the speaker, not a notice (#257)",
        e71.lines().filter(|l| *l == "（已補給 t2 的行動 #1）").count() == 1 && e71.contains("\"auto_act\": {\"agent\": \"home/t3\", \"k\": 2}") && acts1.join("\n") == "act\tPR #5 開了，等 t2 審\t|t2\nact\t給 home/t3 審\t|home/t3\nact\t合併\t|",
        &[&e71],
    );
    t.check("task act K done: an action waiting ask:<the owner of K> not met by it (#152 action 64: only its reply)", !s1.lines().any(|l| l.starts_with("met\t")), &[&s1]);
    let hcs = e71.split_once("\nhc:\n").map_or(String::new(), |x| x.1.to_string());
    t.check(
        "event no action waits for: who took the card and the cell in a pr event note woken, once in 2 hours (#257)",
        e71.lines().filter(|l| l.starts_with("  叫醒 ")).count() == 3 && has_line(&e71, "  叫醒 rev（送給 t2）") && has_line(&e71, "  叫醒 t1（送給 t1）") && grep_c(&hcs, "卡上沒有行動在等它") == 3 && e71.contains(" home/t5 [#1] 事件：pr 7 stale（12 小時沒動；審查 home/t5），卡上沒有行動在等它。"),
        &[&e71],
    );
    let s3 = between(&e71, "#3", "#4");
    t.check(
        "event cards: PR merged later, merged before it opened (not handed to the supervisor), CI green found by patrol: done with 自動收 proof (#258)",
        has_line(&e71, "  任務 #2 收了：PR #9 merged HH:MM（自動收）")
            && has_line(&e71, "  沒有行動在等：開了任務 #3，PR 已經合併了，收了：PR #11 merged HH:MM（自動收）")
            && has_line(&e71, "任務 #4 自動收了：CI 3333ccc 綠 HH:MM（自動收）")
            && s3.lines().filter(|l| l.starts_with("act") && !l.starts_with("actd")).count() == 0
            && e71.lines().filter(|l| l.starts_with("done\t自動收\t\t")).count() == 3,
        &[&e71],
    );

    // #152 action 71 (kit-rs): 「請 t2 …」 said, then the same tab gives t2 an action itself: the one kit added from the words dropped
    fresh(&ek);
    t.w(&ec.join("tabs/t2/tab.tsv"), "agent\trev\n");
    sub(t, &x, &ec, &ew, true);
    let mut b = Buf::default();
    kt(t, "t1", &["task", "new", "改 parser"]);
    kt(t, "t1", &["task", "say", "1", "v2 好了，請 t2 再看一次"]);
    b.o(&kt(t, "t1", &["task", "act", "1", "再審 v2", "--agent", "t2"]));
    kt(t, "t1", &["task", "say", "1", "請 t2 看 PR #6"]);
    kt(t, "t3", &["task", "act", "1", "t3 給的", "--agent", "t2"]);
    kt(t, "t1", &["task", "say", "1", "請 t4 看 PR #7"]);
    kt(t, "t1", &["task", "act", "1", "4", "--wait", "on:x"]);
    kt(t, "t1", &["task", "act", "1", "看 PR #7", "--agent", "t4"]);
    back(t, &x);
    for l in cut_kinds(&ec.join("notes/tasks/1.tsv"), &[2, 5, 6, 7], &["act", "actdone"]) {
        b.s(&l);
    }
    let e73 = b.get();
    t.check(
        "said 「請 t2 …」, then the same tab gives t2 one: kit's own from the words dropped, said so (#152 action 71)",
        has_line(&e73, "（行動 #1 是 kit 從你剛說的話補給 t2 的，跟這項重複：收掉了）") && has_line(&e73, "actdone\tv2 好了，請 t2 再看一次\t1\t不做：跟行動 #2 重複（kit 從說的話自動補的）"),
        &[&e73],
    );
    t.check("not dropped: one another tab gives, one that waits for something (#152 action 71)", e73.lines().filter(|l| l.starts_with("actdone")).count() == 1, &[&e73]);

    // ask:<cell> that said something on the card since: its time and first 40 characters, stuck from then
    fresh(&ek);
    let n = now();
    let hmv = sh_out("date", &["-d", &format!("@{}", n - 3600), "+%H:%M"]);
    let hmv = if hmv.is_empty() { sh_out("date", &["-r", &(n - 3600).to_string(), "+%H:%M"]) } else { hmv };
    t.w(
        &ec.join("notes/tasks/1.tsv"),
        &format!(
            "{}\tnew\t\tt1\t等審\t\n{}\tact\t\tt1\t合併\t|\n{}\twait\t\tt1\task:home/t2\t1|\n{}\treply\trev\tt2\t一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十多\t\n",
            n - 7300,
            n - 7300,
            n - 7200,
            n - 3600
        ),
    );
    sub(t, &x, &ec, &ew, false);
    let o = t.kit_out(&["task", "show", "1", "--json"]);
    back(t, &x);
    let j = jp(&o);
    let since = j.at("acts.0.now.since").n() as i64;
    let ad1 = format!("{}\n{}", py(j.at("stuck")), since.div_euclid(1000) - n);
    let want = format!("行動 #1 等 home/t2 回話（t1，home/t2 {hmv} 回了：一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十…）\n-3600");
    t.check("ask:<cell> that said something on the card since: its time and first 40 characters, stuck from then (#257)", j.there() && ad1 == want, &[&ad1, &want]);

    // (#633) an event card whose CI went green while an action of its own was open: that action marked done closes the card at
    // once, not at the next patrol; the green never came (the event missed): left open, for the patrol
    fresh(&ek);
    sub(t, &x, &ec, &ew, true);
    t.kit(&["event", "ci", "5555eee", "fail", "--channel", "ops"]);
    t.kit(&["event", "ci", "6666fff", "fail", "--channel", "ops"]);
    let k = |o: &str| o.split("記下行動 #").nth(1).map(|r| r.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).unwrap_or_default();
    let (k1, k2) = (k(t.kit(&["task", "act", "1", "看一下 log"]).text()), k(t.kit(&["task", "act", "2", "看一下 log"]).text()));
    let ev = ec.join("notes/tasks/events.tsv");
    std::fs::write(&ev, rd(&ev) + &format!("{}\tci\t5555eee\tok\t\t\t\n", now())).unwrap();
    let o1 = t.kit(&["task", "act", "1", &k1, "done", "--proof", "#1 看過 log"]);
    let o2 = t.kit(&["task", "act", "2", &k2, "done", "--proof", "#2 看過 log"]);
    back(t, &x);
    let (c1, c2) = (rd(&ec.join("notes/tasks/1.tsv")), rd(&ec.join("notes/tasks/2.tsv")));
    t.check(
        "act K done, the event card's CI green already: closed at once (自動收), said (#633)",
        !k1.is_empty() && o1.has("任務 #1 自動收了：CI 5555eee 綠 ") && c1.lines().any(|l| l.split('\t').nth(1) == Some("done")),
        &[&o1, &c1],
    );
    t.check(
        "act K done, no green came for that card: not closed (the patrol stays the backstop) (#633)",
        !k2.is_empty() && !o2.has("自動收了") && !c2.lines().any(|l| l.split('\t').nth(1) == Some("done")),
        &[&o2, &c2],
    );
}
