//! kit task, continued from task10 (tests/sh/task11.sh): jay's 驗收 通過 closes a card, its open actions moved to 「#N 的後續」;
//! patrol asks for a way to do an old 要你做 (#259); an action waiting only for the 驗收 done with it (#152 action 58); ask:<cell>
//! met only by its reply (#152 action 64, 65).
#[path = "../task_env.rs"]
mod task_env;
#[path = "../task_sh.rs"]
mod task_sh;
use crate::ctx::Ctx;
use task_env::*;
use task_sh::*;

/// sed -E 's/.* (t[0-9]+) \[/\1 [/': from the last " tN [" on
fn from_last_tab(l: &str) -> String {
    let b = l.as_bytes();
    for i in (0..b.len()).rev() {
        if b[i] == b' ' && b.get(i + 1) == Some(&b't') {
            let d = b[i + 2..].iter().take_while(|c| c.is_ascii_digit()).count();
            if d > 0 && l[i + 2 + d..].starts_with(" [") {
                return l[i + 1..].to_string();
            }
        }
    }
    l.to_string()
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only before (Linux, Mac): its fake hc programs are sh");
    }
    let x = task_setup(t);
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n"); // (the supervisor's tab)

    // ---------- #259: jay's 通過 on a card's 驗收 closes it; patrol asks the tab of an old 要你做 with no way to do it ----------
    let ac = t.dir().join("ac259");
    let (cc, cw) = (ac.join("conf"), ac.join("w"));
    fresh(&ac);
    std::fs::create_dir_all(cc.join("notes/pending")).unwrap();
    t.w(&cc.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    let n = now();
    sub(t, &x, &cc, &cw, true);
    let mut b = Buf::default();
    kt(t, "t1", &["task", "new", "--channel", "ops", "修好登入頁的錯字，順便把按鈕顏色和間距都調整成新的設計稿再上線"]);
    kt(t, "t1", &["task", "take", "1"]);
    kt(t, "t1", &["task", "act", "1", "改錯字"]);
    kt(t, "t1", &["task", "act", "1", "1", "done", "--proof", "#3 過"]);
    kt(t, "t1", &["task", "act", "1", "部署", "--agent", "dev", "--wait", "ci:abc1234"]);
    kt(t, "t1", &["task", "act", "1", "寫說明", "--after", "2", "--wait", "act:1#2"]);
    t.kit(&["task", "act", "1", "站長自己看"]);
    kt(t, "t1", &["task", "new", "--channel", "ops", "全做完了"]);
    kt(t, "t1", &["task", "act", "2", "做"]);
    kt(t, "t1", &["task", "act", "2", "1", "done", "--proof", "#4 過"]);
    kt(t, "t1", &["task", "new", "--channel", "ops", "要改的"]);
    kt(t, "t1", &["task", "act", "3", "還在做", "--agent", "dev"]);
    for i in 1..=3 {
        let (id, q) = (format!("v{i}"), format!("驗收：第 {i} 張"));
        kt(t, "t1", &["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", &id, "--task", &i.to_string(), &q, "--choice", "通過", "--choice", "要改"]);
    }
    // (#365 action 10) jay's 驗收 not answered yet: kit task done refuses, the card and the question stay
    let dv = t.kit(&["task", "done", "2", "下次一樣", "--proof", "#4 過"]);
    t.check(
        "task done with jay's 驗收 still open: refused, says which question",
        dv.rc == 1 && dv.has("的驗收題站長還沒答：v2") && !rd(&cc.join("notes/tasks/2.tsv")).contains("\tdone\t") && cc.join("notes/pending/v2").is_file(),
        &[&dv],
    );
    x.log_clear();
    b.o(&t.kit(&["pending", "answer", "v1", "通過", "--from", "desktop"]));
    b.o(&t.kit(&["pending", "answer", "v2", "通過"]));
    b.o(&t.kit(&["pending", "answer", "v3", "要改"]));
    for i in 1..=4 {
        let d = jp(&t.kit_out(&["task", "show", &i.to_string(), "--json"]));
        let acts: Vec<String> = d
            .at("acts")
            .arr()
            .iter()
            .filter(|a| !truthy(a.at("done")))
            .map(|a| {
                let after = a.at("after").arr().iter().map(py).collect::<Vec<_>>().join(",");
                let w = if truthy(a.at("wait")) { format!("{}:{}", a.at("wait.kind").s(), a.at("wait.key").s()) } else { py(a.at("wait")) };
                format!("{}:{}:{}:{}:{}", a.at("k").n() as i64, py(a.at("text")), py(a.at("agent")), after, w)
            })
            .collect();
        b.s(&format!("#{} {} {} {} {} | {}", d.at("id").n() as i64, py(d.at("title")), py(d.at("channel")), py(d.at("state")), py(d.at("for_you")), acts.join(" ")));
    }
    for i in [1, 2, 4] {
        for l in rd(&cc.join(format!("notes/tasks/{i}.tsv"))).lines() {
            let f: Vec<&str> = l.split('\t').collect();
            if f.get(1) == Some(&"notice") && f.get(4).is_some_and(|v| v.starts_with("站長驗收通過") || v.starts_with("從 #")) {
                b.s(&format!("#{i} {}", f[4]));
            }
        }
    }
    for l in rd(&cc.join("notes/tasks/1.tsv")).lines().filter(|l| l.contains("\tdone\t")) {
        b.s(&cut(l, &[5, 7]));
    }
    for l in rd(&cc.join("notes/tasks/4.tsv")).lines().filter(|l| l.contains("\ttake\t")) {
        b.s(&cut(l, &[4]));
    }
    for l in rd(&cc.join("tabs/t1/tab.tsv")).lines().filter(|l| l.starts_with("task\t")) {
        b.s(l);
    }
    for l in t.hc_log().iter().filter(|l| l.contains("站長驗收通過 #1")) {
        b.s(&from_last_tab(l));
    }
    // B: questions kept by hand (add refuses a 要你做 with no way to do it); h1 told, h6 (an agent, no tab) told to its tab, the rest not
    let q = |at: i64, text: &str, tab: &str, agent: &str, step: &str, id: &str| {
        std::fs::write(cc.join("notes/pending").join(id), format!("\n\n\n{at}\n{text}\n\n{tab}\n{agent}\n做好了\n{step}")).unwrap();
    };
    q(n - 90000, "要你做：把金鑰放進去", "t7", "", "", "h1");
    q(n - 90000, "要你做：打開 https://x.example/a 按同意", "t7", "", "", "h2");
    q(n - 90000, "要你做：按一下", "t7", "", "\tstep\t打開\t\t\thttps://x.example/b", "h3");
    q(n - 3600, "要你做：剛掛的", "t7", "", "", "h4");
    q(n - 90000, "要你同意：舊的", "t7", "", "", "h5");
    q(n - 90000, "要你做：沒有格只有名字的題目，字很多很多很多很多很多很多很多很多很多很多很多很多很多很多很多", "", "dev", "", "h6");
    x.log_clear();
    for _ in 0..2 {
        for l in t.kit(&["office", "patrol"]).lines().filter(|l| l.contains("沒寫怎麼做")) {
            b.s(l);
        }
    }
    for l in t.hc_log().iter().filter(|l| l.contains("站長不知道怎麼做")) {
        b.s(&l.rfind(" t7 ").map_or(l.to_string(), |i| l[i + 1..].to_string()));
    }
    t.kit(&["pending", "done", "h1"]);
    t.kit(&["office", "patrol"]);
    let mut st: Vec<String> = std::fs::read_dir(cc.join("notes/stuck")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.contains("howto")).collect();
    st.sort();
    for s in st {
        b.s(&s);
    }
    back(t, &x);
    let ac1 = b.get();
    let want = "#1 站長驗收通過，收卡了；還沒做完的 2 項搬到 #4
記下了你的回答：v1（已告訴 t1）
#2 站長驗收通過，收卡了
記下了你的回答：v2（已告訴 t1）
記下了你的回答：v3（已告訴 t1）
#1 修好登入頁的錯字，順便把按鈕顏色和間距都調整成新的設計稿再上線 ops done none | 2:部署:dev::ci:abc1234 3:寫說明:None:2:act:1#2 4:站長自己看:None::None
#2 全做完了 ops done none |\x20
#3 要改的 ops new none | 1:還在做:dev::None
#4 #1 的後續：修好登入頁的錯字，順便把按鈕顏色和間距都調整成新的設計稿再上 ops doing none | 1:部署:dev::ci:abc1234 2:寫說明:None:1:act:4#1
#1 站長驗收通過，這張收了；還沒做完的 2 項搬到 #4
#2 站長驗收通過，這張收了
#4 從 #1 搬過來：站長驗收通過 v1，那張收了
站長驗收通過\t站長驗收通過：v1（#1 的驗收題）
t1
task\t4
t7 [#ops #4] 站長驗收通過 #1，那張收了；你還沒做完的行動搬到 #4（#2→#1），之後用 kit task act 4 <新編號> …
t1 [#ops #4] 站長驗收通過 #1，那張收了；你還沒做完的行動搬到 #4（#3→#2），之後用 kit task act 4 <新編號> …
題目 h1 沒寫怎麼做：提醒了 t7
題目 h6 沒寫怎麼做：提醒了 t7
t7 題目 h1『要你做：把金鑰放進去』站長不知道怎麼做：補一個按了就打開的連結或步驟（kit pending add --id h1 … --step/--open），不用他做了就 kit pending done h1
t7 題目 h6『要你做：沒有格只有名字的題目，字很多很多很多很多很多很多很多很多很多很多很多很多』站長不知道怎麼做：補一個按了就打開的連結或步驟（kit pending add --id h6 … --step/--open），不用他做了就 kit pending done h6
howto-h6";
    t.check(
        "#259 驗收 通過: the card done (proof 站長驗收通過 + its id), the open actions not jay's on #4 「#1 的後續：<30 characters>」 (channel, takers, owner, after, wait kept; a wait for one moved with it: its new number), not for jay, each owner told; no open action: closed; 要改: left; patrol: an old 要你做 with no step, page, link: the tab that asked (an agent: its tab) told once a day, not a new one, one with a link or a step, another label; its mark gone with it",
        same(&ac1, want),
        &[&ac1],
    );

    // ---------- #152 action 58: 驗收 通過: the action that waited for it done with the card, not moved; nothing else left: no 後續 card ----------
    let a8 = t.dir().join("ac58");
    let (ac8, aw8) = (a8.join("conf"), a8.join("w"));
    fresh(&a8);
    std::fs::create_dir_all(ac8.join("notes/pending")).unwrap();
    sub(t, &x, &ac8, &aw8, true);
    kt(t, "t1", &["task", "new", "--channel", "ops", "有別的事"]);
    kt(t, "t1", &["task", "take", "1"]); // (taken: its 後續 card taken by the same, doing)
    kt(t, "t1", &["task", "act", "1", "寫說明"]);
    kt(t, "t1", &["task", "new", "--channel", "ops", "只等驗收"]);
    for i in 1..=2 {
        let (id, q, w) = (format!("w{i}"), format!("驗收：第 {i} 張"), format!("ask:w{i}"));
        kt(t, "t1", &["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", &id, "--task", &i.to_string(), &q, "--choice", "通過", "--choice", "要改"]);
        kt(t, "t1", &["task", "act", &i.to_string(), "等站長按", "--wait", &w]);
    }
    kt(t, "t1", &["task", "act", "1", "站長驗收後上線說明"]);
    kt(t, "t1", &["task", "act", "1", "站長驗收 w1 通過後：收回權限", "--wait", "ask:w1"]);
    // (#1034) the model and account set on an action and on a member go along; #3 of #1 is #2 of its 後續
    kt(t, "t1", &["task", "set", "1", "claude", "#3", "--model", "sonnet"]);
    kt(t, "t1", &["task", "set", "1", "claude", "#3", "--model", "haiku"]);
    kt(t, "t1", &["task", "set", "1", "claude", "t1", "--account", "2"]);
    // (#1262) what it is for, its limits and how it is checked go along too, as last set
    kt(t, "t1", &["task", "set", "1", "goal", "使用者打開說明就看得懂怎麼上線"]);
    kt(t, "t1", &["task", "set", "1", "goal", "使用者照說明自己上線一次"]);
    kt(t, "t1", &["task", "set", "1", "bounds", "不改上線的程式"]);
    kt(t, "t1", &["task", "set", "1", "verify", "換一個人照著做，十分鐘內上線"]);
    t.kit(&["pending", "answer", "w1", "通過"]);
    t.kit(&["pending", "answer", "w2", "通過"]);
    let mut b = Buf::default();
    for i in 1..=3 {
        let d = jp(&t.kit_out(&["task", "show", &i.to_string(), "--json"]));
        let acts: Vec<String> = d.at("acts").arr().iter().map(|a| format!("{}:{}:{}", a.at("k").n() as i64, py(a.at("text")), if truthy(a.at("done")) { "True" } else { "False" })).collect();
        b.s(&format!("#{} {} {} | {}", d.at("id").n() as i64, py(d.at("title")), py(d.at("state")), acts.join(" ")));
    }
    kt(t, "t1", &["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "w3", "--task", "3", "驗收：第 3 張", "--choice", "通過", "--choice", "要改"]);
    t.kit(&["pending", "answer", "w3", "通過"]);
    let t4 = py(jp(&t.kit_out(&["task", "show", "4", "--json"])).at("title"));
    let d3 = jp(&t.kit_out(&["task", "show", "3", "--json"]));
    let three = ["goal", "bounds", "verify"].map(|k| py(d3.at(k)));
    let cl: Vec<String> = rd(&ac8.join("notes/tasks/3.tsv")).lines().filter(|l| l.contains("\tset\t")).map(|l| cut(l, &[4, 5, 6])).filter(|l| l.contains("claude")).collect();
    back(t, &x);
    let a8o = b.get();
    t.check(
        "#152 action 58 驗收 通過: an action that only waits for it (等站長按, ask:<id>) done with the card; one with something to do after it (驗收後…, 通過後：…, even waiting for ask:<id>) moved, its wait met; a card with nothing else: no 後續 card (t1h's review)",
        a8o == "#1 有別的事 done | 1:寫說明:False 2:等站長按:True 3:站長驗收後上線說明:False 4:站長驗收 w1 通過後：收回權限:False\n#2 只等驗收 done | 1:等站長按:True\n#3 #1 的後續：有別的事 doing | 1:寫說明:False 2:站長驗收後上線說明:False 3:站長驗收 w1 通過後：收回權限:False",
        &[&a8o],
    );
    t.check("#1034 驗收 通過: the Claude model and account set on an action moved, and on a member, are on the 後續 card (the action's new number), set by the same", cl == ["t1\tsonnet -\tclaude#2", "t1\thaiku -\tclaude#2", "t1\t- 2\tclaude:t1"], &[&cl.join("\n")]);
    t.check("驗收 通過: the 後續 card has the first one's 目標, 邊界條件, 驗收方式, as last set (#1262)", three == ["使用者照說明自己上線一次", "不改上線的程式", "換一個人照著做，十分鐘內上線"], &[&three.join("\n")]);
    t.check("驗收 通過 on a 後續 card: its 後續 is 「#3 的後續：<the first title>」, not 「#3 的後續：#1 的後續：…」", t4 == "#3 的後續：有別的事", &[&t4]);

    // ---------- #1322: all that is left says it closes the card: no 後續 card; with a thing to do left too: moved as before ----------
    let ao = t.dir().join("ac1322");
    let (ac9, aw9) = (ao.join("conf"), ao.join("w"));
    fresh(&ao);
    std::fs::create_dir_all(ac9.join("notes/pending")).unwrap();
    x.log_clear();
    sub(t, &x, &ac9, &aw9, true);
    for (i, more) in [(1, None), (2, Some("寫說明")), (3, None)] {
        let (n, id) = (i.to_string(), format!("accept-{i}"));
        kt(t, "t7", &["task", "new", "--channel", "ops", &format!("捲不動 {i}")]);
        kt(t, "t7", &["task", "take", &n]);
        kt(t, "t7", &["pending", "add", "--how", "身分：使用者；在哪：這台；跑了：滑到頂", "--no-shot", "t", "--keep", "--id", &id, "--task", &n, &format!("驗收：第 {i} 張"), "--choice", "通過", "--choice", "要改"]);
        // (#1268's own words: 寫 in the brackets read as a thing to do); 3: the plain ones, closed by kit as before
        let tx = if i == 3 { "驗收過了就收卡" } else { "驗收過了就收卡（第一句寫真的原因：認對話結尾只靠輸入框兩條線；離開時沒帶回最新）" };
        kt(t, "t7", &["task", "act", &n, tx, "--wait", &format!("ask:{id}")]);
        if let Some(m) = more {
            kt(t, "t7", &["task", "act", &n, m]);
        }
    }
    x.log_clear();
    for i in 1..=3 {
        t.kit(&["pending", "answer", &format!("accept-{i}"), "通過"]);
    }
    let one = |t: &mut Ctx, i: u32| {
        let d = jp(&t.kit_out(&["task", "show", &i.to_string(), "--json"]));
        format!("{} {} {}", py(d.at("title")), py(d.at("state")), d.at("acts").arr().iter().filter(|a| !truthy(a.at("done"))).count())
    };
    let left: Vec<String> = (1..=4).map(|i| one(t, i)).collect();
    let note = rd(&ac9.join("notes/tasks/1.tsv"));
    let five = ac9.join("notes/tasks/5.tsv").exists();
    let log = hc_text(t);
    let done = kt(t, "t7", &["task", "done", "1", "線被亂碼蓋掉；下次先查畫面最後幾列", "--proof", "看了 #1", "--all"]);
    let last = one(t, 1);
    back(t, &x);
    t.check(
        "驗收 通過: what is left only closes the card (「驗收過了就收卡（第一句寫真的原因…）」): the card stays for its cell to close with the reason, no 後續 card; with other work left: moved, and closed by kit as before, its taker asked for the reason (#1322)",
        left == ["捲不動 1 doing 1", "捲不動 2 done 2", "捲不動 3 done 0", "#2 的後續：捲不動 2 doing 2"]
            && !five
            && note.contains("行動 #1 做完由那一格收卡，卡留著")
            && [2, 3].iter().all(|i| log.lines().any(|l| l.contains(&format!("--key task:{i}:alldone t7 ")) && l.contains("真的原因；下次先查哪裡")))
            && !log.contains("[#ops #1] 站長驗收通過，kit 收了")
            && done.rc == 0
            && last.starts_with("捲不動 1 done "),
        &[&left.join("\n"), &note, &log, &done],
    );

    // ---------- ask:<cell> met only by its reply that answers the action (--answers K) or is to the one waiting (--to) ----------
    let eo = t.dir().join("ev270");
    let (ec, ew) = (eo.join("conf"), eo.join("w"));
    fresh(&eo);
    sub(t, &x, &ec, &ew, true);
    let f = ec.join("notes/tasks/1.tsv");
    let mt = |w: &str| format!("{w}: {}", rd(&f).lines().filter(|l| l.split('\t').nth(1) == Some("met")).map(|l| format!("{} ", l.split('\t').nth(5).unwrap_or(""))).collect::<String>());
    let mut b = Buf::default();
    kt(t, "t1", &["task", "new", "首頁"]);
    kt(t, "t1", &["task", "act", "1", "改手機", "--agent", "t2"]);
    let hint = kt(t, "t1", &["task", "act", "1", "看手機", "--wait", "ask:t2"]);
    kt(t, "t1", &["task", "act", "1", "看平板", "--wait", "ask:t2"]);
    kt(t, "t1", &["task", "act", "1", "看桌機", "--agent", "t3", "--wait", "ask:t2"]);
    kt(t, "t2", &["task", "act", "1", "1", "done", "--proof", "做好了 #1"]);
    b.s(&mt("done"));
    kt(t, "t2", &["task", "say", "1", "還在改"]);
    b.s(&mt("progress"));
    kt(t, "t2", &["task", "say", "1", "手機好了", "--answers", "2"]);
    b.s(&mt("answers"));
    kt(t, "t2", &["task", "say", "1", "桌機好了", "--to", "home/t3"]);
    b.s(&mt("to-owner"));
    kt(t, "t2", &["task", "say", "1", "平板也好了", "--to", "t1"]);
    b.s(&mt("to-waiter"));
    let oc = ec.join("office.conf");
    std::fs::write(&oc, rd(&oc) + "machine=mac1\n").unwrap(); // ask:<this machine by office.conf's name>/t2 is t2 here (#152)
    kt(t, "t1", &["task", "act", "1", "看手錶", "--wait", "ask:mac1/t2"]);
    kt(t, "t2", &["task", "say", "1", "手錶好了", "--answers", "5"]);
    b.s(&mt("alias"));
    back(t, &x);
    let o8 = b.get();
    t.check(
        "ask:<cell>: not met by that cell closing its own action, nor a reply with neither --answers nor --to; met by --answers K, --to the action's owner or who set the wait (#152 action 64); ask:<this machine>/<tab> is that tab",
        o8 == "done: \nprogress: \nanswers: 2|answered \nto-owner: 2|answered 4|answered \nto-waiter: 2|answered 4|answered 3|answered \nalias: 2|answered 4|answered 3|answered 5|answered ",
        &[&o8],
    );
    t.check(
        "ask:<cell> set while an open action here is given to that cell: told its being done is no answer, act:#K waits for it (#377)",
        hint.has("提醒：行動 #1 是給 t2 的，它標完成不算回答；要等它做完那項，改成 kit task act 1 2 --wait act:#1"),
        &[&hint],
    );

    // ---------- #152 action 65: the same ask:<cell> set again within the hour: not told again; set again after its answer: said ----------
    fresh(&eo);
    x.log_clear();
    sub(t, &x, &ec, &ew, true);
    let mut b = Buf::default();
    kt(t, "t1", &["task", "new", "首頁"]);
    kt(t, "t1", &["task", "act", "1", "看手機", "--wait", "ask:t2"]);
    kt(t, "t1", &["task", "act", "1", "1", "--wait", "ask:t2"]);
    b.s(&grep_c(&hc_text(t), "在等你回").to_string());
    kt(t, "t2", &["task", "say", "1", "好了", "--answers", "1"]);
    b.s(&grep_c(kt(t, "t1", &["task", "act", "1", "1", "--wait", "ask:t2"]).text(), "；它剛回過，要等的是哪件？改用 --wait act:#k 或 time:").to_string());
    b.s(&grep_c(kt(t, "t1", &["task", "act", "1", "1", "--wait", "ask:t2"]).text(), "它剛回過").to_string());
    b.s(&grep_c(&hc_text(t), "在等你回").to_string());
    // another cell spoke last: the answer still goes to the one that waits with the action
    kt(t, "t3", &["task", "say", "1", "插一句", "--to", "t2"]);
    let an = kt(t, "t2", &["task", "say", "1", "行了", "--answers", "1"]);
    back(t, &x);
    let oa = b.get();
    t.check("ask:<cell> set again within the hour: told once; set again after its answer: 它剛回過 said once (#152 action 65)", oa == "1\n1\n0\n1", &[&oa]);
    t.check("--answers K: the words go to who waits with action K, not to who spoke last on the card (#492)", an.has("記在任務 #1 了（送給 t1）"), &[&an]);
}
