//! kit task, continued from task7 (tests/sh/task8.sh): a wait set again unqueues the old wake, fyi 不用回 (#193); act K drop
//! --why (#185); pending --step/--copy/--check and 做好了 checked (#198); a card no one took taken by its action's tab.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::Ctx;
use std::path::Path;
use task_env::*;

/// the fake hc of #185 (FH5): t81 runs a shell, t82 and t83 an agent; its log in LOG
fn fh5(t: &mut Ctx, log: &Path) {
    let s = format!(
        "#!/bin/sh\ncase \"$*\" in \"get t81 --json\") echo \"{{\\\"foreground\\\":{{\\\"name\\\":\\\"bash\\\"}}}}\"; exit 0;; \"get t82 --json\"|\"get t83 --json\") echo \"{{\\\"foreground\\\":{{\\\"name\\\":\\\"2.1.0\\\"}}}}\"; exit 0;; *--help) echo \"--ttl\"; exit 0;; esac\nprintf \"%s\\n\" \"$*\" | sed -E \"s/ [0-2][0-9]:[0-5][0-9] / /\" >> \"{}\"\necho \"{{\\\"queued\\\":true}}\"\n",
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
/// python's repr of a value (strings without quotes in them)
fn repr(j: &J) -> String {
    match j {
        J::Null | J::No => "None".into(),
        J::Bool(b) => (if *b { "True" } else { "False" }).into(),
        J::Num(n) => format!("{}", n),
        J::Str(s) => format!("'{s}'"),
        J::Arr(v) => format!("[{}]", v.iter().map(repr).collect::<Vec<_>>().join(", ")),
        J::Obj(_) => "{…}".into(),
    }
}
/// sed -n 's/.*PRE//p' (greedy: after the last PRE)
fn after_last(s: &str, pre: &str) -> Vec<String> {
    s.lines().filter_map(|l| l.rfind(pre).map(|i| l[i + pre.len()..].to_string())).collect()
}
fn ok_if(o: &crate::ctx::Out, w: &str, out: &mut Vec<String>) {
    if o.rc == 0 {
        out.push(w.into());
    }
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("Linux/Mac only (tests/sh/task8.sh)");
    }
    let x = task_setup(t);
    let fl = x.tk.join("fhc5/log");
    fh5(t, &fl);
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n"); // (the supervisor's tab)

    // #193: a wait set again drops the old wait's wake still queued; a --kind fyi with no question says 不用回 (the reply check leaves it)
    let c = new_id(t, &["193 卡"]);
    at(t, "t82", &["task", "take", &c]);
    at(t, "t82", &["task", "act", &c, "等 land", "--wait", "ci:5555aaa"]);
    t.kit(&["event", "ci", "5555aaa", "fail"]);
    t.w(&fl, "");
    at(t, "t82", &["task", "act", &c, "1", "--wait", "ci:6666bbb"]);
    let mut st: Vec<String> = t.read(&fl).lines().filter(|l| l.starts_with("unqueue ")).map(|l| l.replace(&format!("task:{c}:"), "task:N:")).collect();
    t.w(&fl, "");
    at(t, "t83", &["task", "say", &c, "做好了", "--kind", "fyi"]);
    at(t, "t83", &["task", "say", &c, "這樣可以嗎？", "--kind", "fyi"]);
    for l in t.read(&fl).lines() {
        // sed -n "s/.* t82 \[#[a-z0-9-]* #N\] //p"
        let tail = format!(" #{c}] ");
        let mut best = None;
        let mut from = 0;
        while let Some(i) = l[from..].find(" t82 [#") {
            let s = from + i;
            let r = &l[s + 7..];
            let n = r.bytes().take_while(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-').count();
            if r[n..].starts_with(&tail) {
                best = Some(r[n + tail.len()..].to_string());
            }
            from = s + 1;
        }
        st.extend(best);
    }
    let sj = st.join("\n");
    t.check(
        "act K --wait again: the old wait's wake still queued dropped (hc unqueue its event key); say --kind fyi with no question: （通知，不用回） at its end, one that asks: not (#193)",
        st.iter().any(|l| l == "unqueue t82 --key task:N:event:ci:5555aaa") && st.iter().any(|l| l == "做好了（通知，不用回）") && st.iter().any(|l| l == "這樣可以嗎？"),
        &[&sj],
    );

    // drop refused (no --why, lazy, short, --why on a done), then a real one: what it said, who hc told; the report's dropped line
    let c = new_id(t, &["drop 卡"]);
    at(t, "t82", &["task", "take", &c]);
    at(t, "t83", &["task", "act", &c, "寫 drop 文件", "--agent", "t84"]);
    t.env("HC_TERMINAL_ID", "t84");
    let mut out = Vec::new();
    let o = t.kit(&["task", "act", &c, "1", "drop"]);
    ok_if(&o, "no-why ok", &mut out);
    let o = t.kit(&["task", "act", &c, "1", "drop", "--why", "不做了，算了！"]);
    ok_if(&o, "lazy ok", &mut out);
    let o = t.kit(&["task", "act", &c, "1", "drop", "--why", "沒必要"]);
    ok_if(&o, "short ok", &mut out);
    let o = t.kit(&["task", "act", &c, "1", "done", "--why", "跟 #3 重複，那邊做了"]);
    ok_if(&o, "done-why ok", &mut out);
    t.w(&fl, "");
    let o = t.kit(&["task", "act", &c, "1", "drop", "--why", "跟 #3 重複，那邊做了"]);
    out.extend(o.lines().map(|l| l.replacen(&format!("#{c} "), "#N ", 1)));
    let mut told: Vec<String> = Vec::new();
    for l in t.read(&fl).lines() {
        // sed -n 's/.* \(t8[0-9]\) \[#N\] \(.*收掉不做\)/\1 \2/p' (the last such place; the rest of the line kept)
        let key = format!(" [#{c}] ");
        let mut best = None;
        for (i, _) in l.match_indices(&key) {
            let rest = &l[i + key.len()..];
            if i >= 4 && l[i - 4..i].starts_with(" t8") && l.as_bytes()[i - 1].is_ascii_digit() && rest.contains("收掉不做") {
                best = Some(format!("{} {}", &l[i - 3..i], rest));
            }
        }
        told.extend(best.map(|b| b.replacen(&format!("say {c} "), "say N ", 1)));
    }
    told.sort();
    out.extend(told);
    let o = t.kit(&["task", "act", &c, "1", "drop", "--why", "跟 #3 重複，那邊做了"]);
    ok_if(&o, "again ok", &mut out);
    let p = x.card(&c);
    let l: Vec<String> = t
        .read(&p)
        .split('\n')
        .map(|l| {
            let mut f: Vec<String> = l.split('\t').map(String::from).collect();
            if f.get(1).map(String::as_str) == Some("actdone") {
                f[0] = (f[0].parse::<i64>().unwrap_or(0) - 86400).to_string();
            }
            f.join("\t")
        })
        .collect();
    t.w(&p, l.join("\n"));
    let rep = t.kit_out(&["office", "report"]);
    let mut on = false;
    for l in rep.lines() {
        // sed -n "/^昨天收掉/,/^  #/p" | sed "s/#N /#N /"
        if !on && l.starts_with("昨天收掉") {
            on = true;
            out.push(l.replacen(&format!("#{c} "), "#N ", 1));
            continue;
        }
        if on {
            out.push(l.replacen(&format!("#{c} "), "#N ", 1));
            if l.starts_with("  #") {
                on = false;
            }
        }
    }
    let rj = jp(&t.kit_out(&["office", "report", "--json"]));
    let tu: Vec<String> = rj.at("dropped").arr().iter().map(|d| format!("({}, {}, {}, {})", repr(d.at("k")), repr(d.at("text")), repr(d.at("why")), repr(d.at("by")))).collect();
    out.push(format!("[{}]", tu.join(", ")));
    t.unenv("HC_TERMINAL_ID");
    let st = out.join("\n");
    let want = "  告訴 t83（送給 t83）\n  告訴 t82（送給 t82）\n任務 #N 的行動 #1 收掉了（不做：跟 #3 重複，那邊做了）：寫 drop 文件\n  行動都做完了：告訴接卡的 t82（送給 t82）\nt82 t84 把行動 #1 收掉不做：寫 drop 文件。原因：跟 #3 重複，那邊做了。不同意就在卡上說（kit task say N …），要做就再開一項\nt83 t84 把行動 #1 收掉不做：寫 drop 文件。原因：跟 #3 重複，那邊做了。不同意就在卡上說（kit task say N …），要做就再開一項\n昨天收掉沒做的行動（原因合不合理，不合理就重開）：\n  #N 行動 1：寫 drop 文件（t84 收的；跟 #3 重複，那邊做了）\n[(1, '寫 drop 文件', '跟 #3 重複，那邊做了', 't84')]";
    t.check(
        "act K drop --why: refused with no reason, a lazy or short one, --why on a done; a real one recorded as 不做：<why>, the writer and the taker told, again refused; the report lists it (#185)",
        st == want,
        &[&st],
    );

    // a 要你做 with steps and a check: its JSON, 做好了 refused while not done, a card action waiting on it; the patrol's check passes: answered from check, the action woken; pending done does not wake (withdrawn, 0.32.40)
    let flag = x.tk.join("do198-flag");
    t.env("HC_TERMINAL_ID", "t82");
    let c = new_id(t, &["do 卡"]);
    t.kit(&["task", "take", &c]);
    let chk = format!("test -f '{}' || {{ echo 還沒有 flag 檔; exit 1; }}", flag.display());
    t.kit(&["pending", "add", "--by-hand", "rootd 壞了", "要你做：建 flag", "--id", "do198", "--keep", "--task", &c, "--step", "到終端機貼上", "--copy", "sudo touch flag", "--note", "建一個空檔", "--step", "看說明", "--open", "https://example.com/do.html", "--check", &chk, "--check-what", "flag 檔在不在"]);
    t.kit(&["pending", "add", "--no-task", "t", "請你看一下", "--id", "do198b", "--keep"]);
    t.kit(&["pending", "add", "--no-task", "t", "選一個", "--id", "do198c", "--keep", "--choice", "A", "--choice", "B"]);
    let mut out = Vec::new();
    if t.kit(&["pending", "add", "--no-task", "t", "--by-hand", "t", "x", "--id", "do198d", "--keep", "--copy", "y"]).rc != 0 {
        out.push("copy-before-step refused".to_string());
    }
    if t.kit(&["pending", "add", "--no-task", "t", "x", "--id", "do198e", "--keep", "--check-what", "y"]).rc != 0 {
        out.push("check-what-alone refused".to_string());
    }
    t.kit(&["task", "act", &c, "建好 flag 之後接著做", "--wait", "ask:do198"]);
    let pj = jp(&t.kit_out(&["pending", "--json"]));
    let mut ps: Vec<&J> = pj.at("pending").arr().iter().filter(|p| p.at("id").s().starts_with("do198")).collect();
    ps.sort_by(|a, b| a.at("id").s().cmp(b.at("id").s()));
    for p in ps {
        let s: Vec<String> = p.at("steps").arr().iter().map(|x| format!("({}, {}, {}, {})", repr(x.at("text")), repr(x.at("copy")), repr(x.at("note")), repr(if x.at("open").null() { &J::Null } else { x.at("open.url") }))).collect();
        let ck = if p.at("check").null() { "None".to_string() } else { p.at("check").s().to_string() };
        let cr = if p.at("check_result").null() { "None".to_string() } else { repr(p.at("check_result")) };
        out.push(format!("{} {} [{}] {} {}", p.at("id").s(), repr(p.at("choices")), s.join(", "), ck, cr));
    }
    let o = t.kit2(&["pending", "answer", "do198", "做好了"]); // (2>&1 >/dev/null: stderr only)
    out.extend(o.err.lines().map(String::from));
    out.push(format!("rc={}", o.rc));
    let pj = jp(&t.kit_out(&["pending", "--json"]));
    let cr: Vec<String> = pj.at("pending").arr().iter().filter(|p| p.at("id").is_s("do198")).map(|p| format!("({}, {})", repr(p.at("check_result.state")), repr(p.at("check_result.why")))).collect();
    out.push(format!("[{}]", cr.join(", ")));
    t.w(&flag, "");
    t.w(&fl, "");
    t.env("KIT_PEND_CHECK_SEC", "0");
    let pa = t.kit_out(&["office", "patrol"]);
    t.unenv("KIT_PEND_CHECK_SEC");
    out.extend(pa.lines().filter_map(|l| l.find("do198 檢查過了").map(|i| l[i..].to_string())));
    out.push(cut(&last_line(&x.conf.join("decisions.log")), &[2, 4, 10]));
    out.extend(after_last(&t.read(&fl), " t82 ").into_iter().filter(|r| r.starts_with("[kit 檢查過了]")));
    let states = |t: &mut Ctx| repr(&J::Arr(show(t, &c).at("acts").arr().iter().map(|a| a.at("now.state").clone()).collect()));
    // (woken: idle once a second has gone by since its owner last spoke, doing within it (#300): a slow run gave either)
    out.push(states(t).replace("idle", "doing"));
    t.kit(&["task", "act", &c, "等 b", "--wait", "ask:do198b"]);
    t.kit(&["pending", "done", "do198b"]);
    out.push(states(t));
    t.kit(&["pending", "done", "do198c"]);
    t.unenv("HC_TERMINAL_ID");
    let st = out.join("\n");
    let want = "copy-before-step refused\ncheck-what-alone refused\ndo198 ['做好了'] [('到終端機貼上', 'sudo touch flag', '建一個空檔', None), ('看說明', None, None, 'https://example.com/do.html')] flag 檔在不在 None\ndo198b ['做好了'] [] None None\ndo198c ['A', 'B'] [] None None\nkit: 還沒好：還沒有 flag 檔（題目留著，好了再按一次）\nrc=1\n[('fail', '還沒有 flag 檔')]\ndo198 檢查過了（flag 檔在不在）：當成你答「做好了」\ndo198\t做好了\tcheck\n[kit 檢查過了] 要你做：建 flag：做好了\n['doing']\n['doing', 'waiting']";
    // #433: a check that exits 3 is part done: its last line the progress, check_result partial (not fail), the question stays
    t.kit(&["pending", "add", "--by-hand", "t", "--no-task", "t", "要你做：按三台", "--id", "do433", "--keep", "--step", "每台按一次", "--check", "echo 2/3 已到，再按一次給 Mac; exit 10"]);
    let o = t.kit2(&["pending", "answer", "do433", "做好了"]);
    let pj = jp(&t.kit_out(&["pending", "--json"]));
    let p433: Vec<String> = pj.at("pending").arr().iter().filter(|p| p.at("id").is_s("do433")).map(|p| format!("({}, {})", repr(p.at("check_result.state")), repr(p.at("check_result.why")))).collect();
    t.kit(&["pending", "done", "do433"]);
    let s433 = format!("{} rc={} [{}]", o.err.trim(), o.rc, p433.join(", "));
    t.check("pending --check exit 10: part done, kept as partial with its last line, the question stays (#433)", s433 == "kit: 還沒好：2/3 已到，再按一次給 Mac（題目留著，好了再按一次） rc=1 [('partial', '2/3 已到，再按一次給 Mac')]", &[&s433]);
    // #433: kit pending recheck runs the check now: not yet, 1; once it passes, answered 做好了 from check, 0
    let f5 = x.tk.join("re433-flag");
    t.kit(&["pending", "add", "--by-hand", "t", "--no-task", "t", "要你做：送金鑰", "--id", "re433", "--keep", "--step", "按同意", "--check", &format!("test -f '{}' || {{ echo 還沒收到; exit 1; }}", f5.display())]);
    let r1 = t.kit2(&["pending", "recheck", "re433"]);
    t.w(&f5, "");
    let r2 = t.kit2(&["pending", "recheck", "re433", "--for", "10"]);
    let left = jp(&t.kit_out(&["pending", "--json"])).at("pending").arr().iter().any(|p| p.at("id").is_s("re433"));   // not .has: the answered list names it too
    let s5 = format!("{}|{}|{}|{}|{}", r1.rc, r1.err.trim(), r2.rc, r2.out.trim(), left);
    // #433: his 做好了 not passed yet: kit rechecks on its own (KIT_RECHECK_SEC; 0 in the tests but here), the question goes once done
    let f6 = x.tk.join("re433c-flag");
    t.kit(&["pending", "add", "--by-hand", "t", "--no-task", "t", "要你做：送三把", "--id", "re433c", "--keep", "--step", "按同意", "--check", &format!("test -f '{}'", f6.display())]);
    t.env("KIT_RECHECK_SEC", "30");
    t.env("KIT_RECHECK_EVERY", "1");
    let a6 = t.kit2(&["pending", "answer", "re433c", "做好了"]).rc;
    t.env("KIT_RECHECK_SEC", "0");
    t.w(&f6, "");
    let gone6 = (0..40).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(500));
        !jp(&t.kit_out(&["pending", "--json"])).at("pending").arr().iter().any(|p| p.at("id").is_s("re433c"))
    });
    t.check("pending answer 做好了 not passed yet: kit rechecks on its own, the question goes once its check passes, no patrol (#433)", a6 != 0 && gone6, &[&a6, &gone6]);
    // (t1h on 345cd3f) one recheck loop per question: a lock whose end is ahead: 0, not run; one whose end is past (that loop
    // died): runs. Answered meanwhile (here the check itself takes the question away): it stops, the lock gone
    let pd = x.conf.join("notes/pending");
    t.kit(&["pending", "add", "--by-hand", "t", "--no-task", "t", "要你做：送四把", "--id", "re433d", "--keep", "--step", "按同意", "--check", &format!("rm -f '{}'; exit 1", pd.join("re433d").display())]);
    t.w(&pd.join(".recheck-re433d"), "99999999999");
    let l1 = t.kit2(&["pending", "recheck", "re433d", "--for", "10"]);
    let still = jp(&t.kit_out(&["pending", "--json"])).at("pending").arr().iter().any(|p| p.at("id").is_s("re433d"));
    t.w(&pd.join(".recheck-re433d"), "1");
    t.env("KIT_RECHECK_EVERY", "1");
    let l2 = t.kit2(&["pending", "recheck", "re433d", "--for", "10"]);
    let s7 = format!("{}|{}|{}|{}|{}|{}", l1.rc, l1.out.trim(), still, l2.rc, l2.out.trim(), pd.join(".recheck-re433d").exists());
    t.check("pending recheck --for: one loop per question (a live lock: not run; a past one: runs); answered meanwhile: stops, lock gone (#433)", s7 == "0|re433d 已經有一支在重查|true|0|re433d 已經答掉了，不再查|false", &[&s7]);
    // #433: one he signs: recheck runs its check and keeps the progress, never answers it (he signs himself)
    let f8 = x.tk.join("key433-flag");
    t.kit(&["pending", "add", "--by-hand", "t", "--no-task", "t", "要你簽：三把金鑰", "--id", "key-re433", "--keep", "--sign", "--check", &format!("test -f '{}' && exit 0; echo 2/3 已到; exit 10", f8.display())]);
    t.env("KIT_RECHECK_EVERY", "1");
    let k1 = t.kit2(&["pending", "recheck", "key-re433"]);
    let res = |t: &mut Ctx| jp(&t.kit_out(&["pending", "--json"])).at("pending").arr().iter().filter(|p| p.at("id").is_s("key-re433")).map(|p| format!("{}:{}", repr(p.at("check_result.state")), repr(p.at("check_result.why")))).collect::<Vec<_>>().join(",");
    let p1 = res(t);
    t.w(&f8, "");
    let k2 = t.kit2(&["pending", "recheck", "key-re433"]);
    let p2 = res(t);
    t.kit(&["pending", "done", "key-re433"]);
    let s8 = format!("{}|{}|{}|{}|{}|{}", k1.rc, k1.err.trim(), p1, k2.rc, k2.out.trim(), p2);
    t.check(
        "pending recheck on one he signs: its check run, progress kept (partial, then ok), never answered: the question stays (#433)",
        s8 == "1|kit: 還沒好：2/3 已到|'partial':'2/3 已到'|0|key-re433 檢查過了：要站長自己簽章才收，沒替他答|'ok':None",
        &[&s8],
    );
    t.check("pending recheck: the check run now; not yet: 1 with why; passed: answered from check, 0, the question gone (#433)", s5 == "1|kit: 還沒好：還沒收到|0|re433 檢查過了（做好了）：當成站長答「做好了」|false", &[&s5]);
    t.check(
        "pending add --step/--copy/--note/--open/--check: steps and check in its JSON, 做好了 its choice (要你做／請你 too, not one with choices); 做好了 checked first: refused with why while not done; the patrol runs the check: passed, answered 做好了 from check, the waiting action woken; pending done (taken back, not answered) does not wake: still waiting (#198; 0.32.40)",
        st == want,
        &[&st],
    );

    // a card no one took: another tab marks t84's action done (no take); t84 waits on its action 2: takes it; what it said, the card's takers
    t.env("HC_TERMINAL_ID", "t83");
    let c = new_id(t, &["take 卡"]);
    for a in ["一", "二", "三"] {
        t.kit(&["task", "act", &c, a, "--agent", "t84"]);
    }
    let o = t.kit_out(&["task", "act", &c, "1", "done", "--proof", "看了 https://example.com/1"]);
    let mut out = vec![o.lines().filter(|l| l.contains("這張卡還沒人接")).count().to_string()];
    t.env("HC_TERMINAL_ID", "t84");
    let o = t.kit_out(&["task", "act", &c, "2", "--wait", "on:take198"]);
    out.extend(o.lines().filter(|l| l.contains("這張卡還沒人接")).map(String::from));
    let o = t.kit_out(&["task", "act", &c, "3", "done", "--proof", "看了 https://example.com/3"]);
    out.push(o.lines().filter(|l| l.contains("這張卡還沒人接")).count().to_string());
    t.unenv("HC_TERMINAL_ID");
    let j = show(t, &c);
    out.push(format!("{} {}", j.at("state").s(), repr(j.at("tabs"))));
    let st = out.join("\n");
    t.check(
        "a card no one took: its action's own tab marking it done or waiting takes it (said once; another tab's done: not) (#198: #158 said 沒人接 while t1d did 8 of 10)",
        st == "0\n  這張卡還沒人接：記成 t84 接（做它的行動）\n0\ndoing ['t84']",
        &[&st],
    );

    // (#693) the reviewer of a card no one took, done with its part: the card is its opener's, who has an action there too
    t.env("HC_TERMINAL_ID", "t83");
    let c = new_id(t, &["開卡的自己也做"]);
    t.kit(&["task", "act", &c, "審", "--agent", "t84"]);
    t.kit(&["task", "act", &c, "推", "--agent", "t83"]);
    t.env("HC_TERMINAL_ID", "t84");
    let o = t.kit_out(&["task", "act", &c, "1", "done", "--proof", "看了 https://example.com/1"]);
    let tabs = repr(show(t, &c).at("tabs"));
    t.check("a card no one took whose opener has an action on it: another's done gives it to the opener", o.has("這張卡還沒人接：記成開卡的 t83 接") && tabs == "['t83']", &[&o, &tabs]);

    // (#693) a wrong number: a closed card keeps what its own cell wrote; that cell can still change it
    t.env("HC_TERMINAL_ID", "t83");
    t.kit(&["task", "act", &c, "2", "done", "--proof", "看了 https://example.com/2"]);
    let d0 = t.kit_out(&["task", "done", &c, "先看紀錄", "--proof", "看了 https://example.com/2"]);
    t.env("HC_TERMINAL_ID", "t84");
    let no = t.kit_in("", &["task", "done", &c, "別張卡的話", "--proof", "看了 https://example.com/3"]);
    let kept = !t.kit_out(&["task", "show", &c]).has("別張卡的話");
    t.env("HC_TERMINAL_ID", "t83");
    let own = t.kit_out(&["task", "done", &c, "先看紀錄和 log", "--proof", "看了 https://example.com/2"]);
    t.unenv("HC_TERMINAL_ID");
    t.check("task done on a card closed already: refused to a cell that is not on it, its own cell can", d0.rc == 0 && no.rc == 1 && no.has("早就收了，也不是這一格接的（開卡的自己也做）") && kept && own.rc == 0, &[&d0, &no, &own]);
}
