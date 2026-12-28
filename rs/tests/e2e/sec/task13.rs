//! kit task say --decision / --update (#300): what was decided and the progress, listed at the card's top (kit task show,
//! --json's decisions and health); jay's answer to a question on the card a decision of itself.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::Ctx;
use task_env::*;

/// the 7th field of the card's last line of KIND
fn mark(t: &Ctx, x: &Tk, c: &str, kind: &str) -> String {
    let _ = t;
    kind_lines(&x.card(c), kind).last().map(|l| cut(l, &[7])).unwrap_or_default()
}

pub fn run(t: &mut Ctx) {
    let x = task_setup(t);
    let c = new_id(t, &["決定卡"]);
    at(t, "t7", &["task", "take", &c]);

    // ---------- a decision: marked on the message, sent with its number, said back ----------
    x.log_clear();
    t.hc_on();
    let o1 = at_out(t, "t8", &["task", "say", &c, "--decision", "選 a：指紋通行證，因為不用記密碼", "--json"]);
    t.hc_off();
    let sent = t.hc_log();
    let o2 = at(t, "t7", &["task", "say", &c, "--decision", "--kind", "notice", "部署在 home"]);
    t.check(
        "say --decision: the message's 7th field decision, --json's decision K, the words sent start 【決定 #K】, said back 是決定 #K",
        jp(&o1).at("decision").is_n(1.0)
            && mark(t, &x, &c, "reply") == "decision"
            && sent.iter().any(|l| l.contains(" t7 ") && l.contains("【決定 #1】選 a：指紋通行證"))
            && o2.rc == 0
            && o2.text() == format!("記在任務 #{c} 了，是決定 #2")
            && mark(t, &x, &c, "notice") == "decision",
        &[&o1, &o2, &sent.join("\n")],
    );

    // ---------- a progress update: at-risk ----------
    let u1 = at(t, "t7", &["task", "say", &c, "--update", "--health", "at-risk", "--kind", "notice", "測試機被占，可能晚一天"]);
    let j = show(t, &c);
    t.check(
        "say --update --health at-risk: marked update at-risk; show --json's health {state, color yellow, label, text, agent, tab, at}",
        u1.rc == 0
            && u1.text() == format!("記在任務 #{c} 了，是進度更新（有風險）")
            && mark(t, &x, &c, "notice") == "update at-risk"
            && j.at("health").keys_are(&["state", "color", "label", "text", "agent", "tab", "at"])
            && j.at("health.state").is_s("at-risk")
            && j.at("health.color").is_s("yellow")
            && j.at("health.label").is_s("有風險")
            && j.at("health.text").is_s("測試機被占，可能晚一天")
            && j.at("health.tab").is_s("t7")
            && j.at("health.at").n() > 1e12,
        &[&u1, &format!("{j:?}")],
    );

    // ---------- replaced: --replaces K; K replaced already, or not there: refused ----------
    let r1 = at_out(t, "t7", &["task", "say", &c, "--decision", "--replaces", "1", "--kind", "notice", "改選 b：硬體金鑰", "--json"]);
    let r2 = at(t, "t7", &["task", "say", &c, "--decision", "--replaces", "1", "--kind", "notice", "再改"]);
    let r3 = at(t, "t7", &["task", "say", &c, "--decision", "--replaces", "9", "--kind", "notice", "沒有的"]);
    let r4 = at(t, "t7", &["task", "say", &c, "--replaces", "x", "--kind", "notice", "壞的"]);
    t.check(
        "say --decision --replaces K: marked decision K, numbered next; K already replaced, no such K, not a number: refused, nothing written",
        jp(&r1).at("decision").is_n(3.0)
            && mark(t, &x, &c, "notice") == "decision 1"
            && r2.rc == 1
            && r2.has("決定 #1 已經被 #3 取代了：要改就 --replaces 3")
            && r3.rc == 1
            && r3.has(&format!("任務 #{c} 沒有決定 #9"))
            && r4.rc == 1
            && r4.has("--replaces 要給卡上決定的編號")
            && count_in(&x.card(&c), "再改") == 0
            && count_in(&x.card(&c), "沒有的") == 0,
        &[&r1, &r2, &r3, &r4],
    );

    // ---------- jay's answers: a decision of themselves (the question with it); taken back: withdrawn; kit's check: not ----------
    t.kit(&["pending", "add", "--keep", "--id", "d1", "--task", &c, "要你同意：用 home 的編譯機"]);
    let a1 = t.kit(&["pending", "answer", "d1", "可以"]);
    t.kit(&["pending", "add", "--keep", "--id", "d2", "--task", &c, "要你決定：週末上線嗎"]);
    t.kit(&["pending", "answer", "d2", "不要"]);
    let a2 = t.kit(&["pending", "undo", "d2"]);
    t.kit(&["pending", "done", "d2"]);
    t.kit(&["pending", "add", "--keep", "--id", "d3", "--task", &c, "要你選：卡頂排法", "--choice", "a", "--choice", "b", "--default", "a"]);
    let d3 = x.conf.join("notes/pending/d3");
    let l: Vec<String> = t.read(&d3).split('\n').map(|l| if l.starts_with("\tauto\t") { "\tauto\t1000".into() } else { l.to_string() }).collect();
    t.w(&d3, l.join("\n"));
    t.kit(&["pending", "answer", "d3", "--from", "auto", "a"]);
    t.kit(&["pending", "add", "--keep", "--id", "d4", "--task", &c, "要你按：信任資料夾", "--step", "按一下", "--check", "exit 0"]);
    t.kit(&["pending", "answer", "d4", "--from", "check", "做好了"]);
    let ans: Vec<String> = kind_lines(&x.card(&c), "answer").iter().map(|l| cut(l, &[5, 6, 7])).collect();
    let j = show(t, &c);
    let d = j.at("decisions");
    t.check(
        "pending answer on the card: its answer line marked decision (auto: decision auto; --from check: none); show --json's decisions: the question with it; undo: withdrawn",
        a1.rc == 0
            && a2.rc == 0
            && ans == ["可以\td1\tdecision", "不要\td2\tdecision", "收回：不要\td2", "a\td3\tdecision auto", "做好了\td4"]
            && d.arr().len() == 6
            && d.at("3").keys_are(&["k", "text", "kind", "agent", "tab", "at", "ask", "question", "auto", "replaces", "replaced_by", "withdrawn", "live"])
            && d.at("3.kind").is_s("answer")
            && d.at("3.ask").is_s("d1")
            && d.at("3.question").is_s("要你同意：用 home 的編譯機")
            && d.at("3.text").is_s("可以")
            && d.at("3.live").t()
            && d.at("4.withdrawn").t()
            && d.at("4.live").f()
            && d.at("5.auto").t()
            && d.at("5.question").is_s("要你選：卡頂排法"),
        &[&a1, &a2, &ans.join("\n"), &format!("{d:?}")],
    );

    // ---------- the rest of show --json's decisions; the thread's marked lines ----------
    let th = j.at("thread");
    let dec3 = th.arr().iter().find(|e| e.at("decision").is_n(3.0));
    let hl = th.arr().iter().find(|e| e.at("health").there());
    t.check(
        "show --json decisions: k, text, replaces, replaced_by, live; the thread's decision line has decision K, the update's health (only those)",
        d.ids("k") == [1, 2, 3, 4, 5, 6]
            && d.at("0.text").is_s("選 a：指紋通行證，因為不用記密碼")
            && d.at("0.kind").is_s("reply")
            && d.at("0.agent").is_s("qa")
            && d.at("0.ask").null()
            && d.at("0.question").null()
            && d.at("0.replaced_by").is_n(3.0)
            && d.at("0.live").f()
            && d.at("0.withdrawn").f()
            && d.at("2.replaces").is_n(1.0)
            && d.at("2.replaced_by").null()
            && d.at("2.live").t()
            && dec3.is_some_and(|e| e.at("text").is_s("改選 b：硬體金鑰"))
            && hl.is_some_and(|e| e.at("health").is_s("at-risk"))
            && th.arr().iter().filter(|e| e.at("decision").there()).count() == 6
            && th.at("0").keys_are(EV),
        &[&format!("{th:?}")],
    );

    // ---------- on-track, off-track: the newest one at the top ----------
    at(t, "t7", &["task", "say", &c, "--on-track", "--kind", "notice", "編譯機回來了"]);
    let g = show(t, &c);
    let s1 = tko(t, &["show", &c]);
    at(t, "t8", &["task", "say", &c, "--update", "--health", "偏離", "--kind", "notice", "金鑰廠商延後兩週"]);
    let r = show(t, &c);
    t.check(
        "--on-track: green 正常; --health 偏離 (its words too): red off-track, the newest one shown",
        g.at("health.state").is_s("on-track")
            && g.at("health.color").is_s("green")
            && s1.has("\n進度：正常（dev，剛剛）：編譯機回來了\n")
            && r.at("health.state").is_s("off-track")
            && r.at("health.color").is_s("red")
            && r.at("health.label").is_s("偏離")
            && r.at("health.agent").is_s("qa")
            && r.at("health.text").is_s("金鑰廠商延後兩週")
            && mark(t, &x, &c, "notice") == "update off-track",
        &[&format!("{g:?}"), &s1, &format!("{r:?}")],
    );

    // ---------- the card's top in words: what holds; --all: the replaced and taken back too ----------
    let s = tko(t, &["show", &c]);
    let a = tko(t, &["show", &c, "--all"]);
    let top: Vec<&str> = s.lines().skip(1).take_while(|l| !l.starts_with("  ") || l.starts_with("  決定") || l.contains("則已取代")).collect();
    let want = [
        "狀態：doing　頻道：#my-repo　接的：dev",
        "進度：偏離（qa，剛剛）：金鑰廠商延後兩週",
        "定了的事：",
        "  決定 #2：部署在 home（dev，剛剛）",
        "  決定 #3：改選 b：硬體金鑰（dev，剛剛；取代 #1）",
        "  決定 #4：站長答「要你同意：用 home 的編譯機」：可以（剛剛）",
        "  決定 #6：沒人按，時間到照預設答「要你選：卡頂排法」：a（剛剛）",
        &format!("  2 則已取代或收回沒列（kit task show {c} --all 看全部）"),
    ];
    t.check(
        "show: 進度 under 狀態 (its health in words), 定了的事 the decisions that hold; --all: the replaced and taken back marked",
        top == want
            && a.has("\n  決定 #1：選 a：指紋通行證，因為不用記密碼（qa，剛剛；已被 #3 取代）\n")
            && a.has("\n  決定 #5：站長答「要你決定：週末上線嗎」：不要（剛剛；已收回）\n")
            && !a.has("則已取代或收回沒列"),
        &[&s, &a],
    );

    // ---------- what is refused ----------
    let e1 = at(t, "t7", &["task", "say", &c, "--update", "沒給健康"]);
    let e2 = at(t, "t7", &["task", "say", &c, "--decision", "--health", "at-risk", "兩個都是"]);
    let e3 = at(t, "t7", &["task", "say", &c, "--health", "blue", "壞的"]);
    let e4 = at(t, "t7", &["task", "act", &c, "x", "--decision"]);
    let e5 = at_out(t, "t7", &["task", "say", &c, "--decision", "--kind", "notice", "下一則", "--json"]);
    t.check(
        "--update without --health, --decision with --health, a health not known, --decision on act: usage, nothing written; the next decision: 7",
        e1.rc == 1
            && e1.has("--update 要給 --health on-track|at-risk|off-track")
            && e2.rc == 1
            && e2.has("不能兩個都是")
            && e3.rc == 1
            && e3.has("--health 只能是 on-track、at-risk、off-track")
            && e4.rc == 1
            && count_in(&x.card(&c), "沒給健康") + count_in(&x.card(&c), "兩個都是") + count_in(&x.card(&c), "壞的") == 0
            && jp(&e5).at("decision").is_n(7.0),
        &[&e1, &e2, &e3, &e4, &e5],
    );

    // ---------- (#300-7) jay's decision: a tab's --replaces refused (answered, defaulted, said in jay's terminal); jay's own: kept ----------
    let o1 = at(t, "t7", &["task", "say", &c, "--decision", "--replaces", "4", "--kind", "notice", "改成不用編譯機"]);
    let o2 = at(t, "t8", &["task", "say", &c, "--decision", "--replaces", "6", "改排法"]);
    let o3 = t.kit(&["task", "say", &c, "--decision", "--replaces", "4", "--to", "t7", "改用 Mac 的編譯機"]);
    let o4 = at(t, "t7", &["task", "say", &c, "--decision", "--replaces", "8", "--kind", "notice", "再改回 home"]);
    let o5 = at(t, "t7", &["task", "say", &c, "--decision", "--replaces", "7", "--kind", "notice", "格自己的可以換"]);
    t.check(
        "--replaces jay's decision (an answer, a default, said in jay's terminal) from a tab: refused, nothing written; jay replaces it; a tab's own: replaced",
        o1.rc == 1
            && o1.has("決定 #4 是站長定的，只有站長能取代")
            && o1.has(&format!("kit pending add --task {c}"))
            && o2.rc == 1
            && o2.has("決定 #6 是站長定的")
            && o3.rc == 0
            && mark(t, &x, &c, "reply") == "decision 4"
            && o4.rc == 1
            && o4.has("決定 #8 是站長定的")
            && o5.rc == 0
            && count_in(&x.card(&c), "改成不用編譯機") + count_in(&x.card(&c), "改排法") + count_in(&x.card(&c), "再改回 home") == 0,
        &[&o1, &o2, &o3, &o4, &o5],
    );

    // a card with none: decisions [], health null; the words of show unchanged
    let z = new_id(t, &["沒有決定的卡"]);
    let jz = show(t, &z);
    let sz = tko(t, &["show", &z]);
    t.check(
        "a card without decisions or updates: decisions [], health null, no 定了的事 or 進度 line",
        jz.at("decisions").is_arr() && jz.at("decisions").arr().is_empty() && jz.at("health").null() && !sz.has("定了的事") && !sz.has("進度："),
        &[&format!("{jz:?}"), &sz],
    );

    // ---------- #629: a recurring rule on a card (act --every), fired by the patrol and by kit event on ----------
    let e = new_id(t, &["定期卡"]);
    at(t, "t7", &["task", "take", &e]);
    let bad = at(t, "t7", &["task", "act", &e, "巡一次", "--every", "5m"]);
    let bad2 = at(t, "t7", &["task", "act", &e, "巡一次", "--every", "1h", "--wait", "time:10:00"]);
    let r1 = at(t, "t7", &["task", "act", &e, "巡一次", "--every", "1h"]);
    let r2 = at(t, "t7", &["task", "act", &e, "看建置結果", "--every", "on:build-x", "--agent", "t8"]);
    let t0: i64 = kind_lines(&x.card(&e), "every").first().map(|l| cut(l, &[1])).unwrap_or_default().get(..10).and_then(|v| v.parse().ok()).unwrap_or(0);
    let je = show(t, &e);
    let se = tko(t, &["show", &e]);
    let acts = |x: &Tk| kind_lines(&x.card(&e), "act").len();
    t.check(
        "act --every: a rule, not an action; said back with its number and next time; show lists it (text and --json every); a spec under 10m or with --wait: refused",
        bad.rc != 0
            && bad.has("10 分到 30 天")
            && bad2.rc != 0
            && r1.rc == 0
            && r1.has(&format!("任務 #{e} 記下定期 #1：巡一次（每小時，給 t7"))
            && r2.has("記下定期 #2：看建置結果（每次 on:build-x，給 t8")
            && acts(&x) == 0
            && t0 > 0
            && je.at("every").ids("r") == vec![1, 2]
            && je.at("every.0.spec").is_s("1h")
            && je.at("every.0.agent").is_s("t7")
            && je.at("every.0.next").is_n(((t0 + 3600) * 1000) as f64)
            && je.at("every.1.next").null()
            && je.at("every.1.stopped").null()
            && se.has("定期 #1：巡一次（每小時 → t7；下次 ")
            && se.has("定期 #2：看建置結果（每次 on:build-x → t8）"),
        &[&bad, &bad2, &r1, &r2, &format!("t0 {t0} {je:?}"), &se],
    );

    // #656: kit task list --every: only the cards with a rule (the Kit mod's 定期 page), each rule with its spec in words
    let le0 = jp(&tko(t, &["list", "--every", "--json"]));
    let la = jp(&tko(t, &["list", "--json"]));
    let en: i64 = e.parse().unwrap_or(0);
    let other = la.at("tasks").arr().iter().find(|c| !c.at("id").is_n(en as f64)).map(|c| c.at("every").there());
    let lt = tko(t, &["list", "--every"]);
    t.check(
        "list --every --json: only the card with rules, its every as show's (words: the spec in words); list --json: every on that card only; list --every: its line",
        le0.at("tasks").ids("id") == vec![en]
            && le0.at("tasks.0.title").is_s("定期卡")
            && le0.at("tasks.0.tabs").strs_are(&["t7"])
            && le0.at("tasks.0.every.0.words").is_s("每小時")
            && le0.at("tasks.0.every.1.words").is_s("每次 on:build-x")
            && le0.at("tasks.0.every.1.agent").is_s("t8")
            && le0.at("tasks.0.every.0.next").is_n(((t0 + 3600) * 1000) as f64)
            && je.at("every.0.words").is_s("每小時")
            && la.at("tasks").find("id", en as f64).at("every").arr().len() == 2
            && other == Some(false)
            && lt.has("定期卡")
            && lt.text().lines().count() == 1,
        &[&format!("{le0:?}"), &format!("{other:?}"), &lt],
    );

    // #693: a card's done actions, more each round, made the list 16 MB; the phone reads 8 at most: a broken 定期 page
    let el = new_id(t, &["做完的很多"]);
    at(t, "t7", &["task", "act", &el, &"長".repeat(100)]);
    at(t, "t7", &["task", "act", &el, "還沒做的"]);
    at(t, "t7", &["task", "act", &el, "1", "done", "--proof", "看過 #1"]);
    at(t, "t7", &["task", "act", &el, "再巡", "--every", "1h"]);
    let eln = el.parse::<i64>().unwrap_or(0) as f64;
    let (ll, le) = (jp(&tko(t, &["list", "--json"])), jp(&tko(t, &["list", "--every", "--json"])));
    let (ll, le) = (ll.at("tasks").find("id", eln).at("acts"), le.at("tasks").find("id", eln).at("acts"));
    at(t, "t7", &["task", "every", &el, "1", "stop", "--why", "這題看完了"]);
    t.check(
        "list --json: a done action's text cut at 80 characters, no proof, no now; one not done in full; list --every --json: no done action",
        ll.ids("k") == vec![1, 2]
            && ll.at("0.text").is_s(&format!("{}…", "長".repeat(80)))
            && !ll.at("0.proof").there()
            && !ll.at("0.now").there()
            && ll.at("1.now.state").there()
            && le.ids("k") == vec![2]
            && le.at("0.text").is_s("還沒做的"),
        &[&format!("{ll:?}"), &format!("{le:?}")],
    );

    // the patrol at the due time: one action, the owner woken; again before the next: none; the last one still open: none, a notice once
    x.log_clear();
    t.hc_on();
    t.env("KIT_RS_NOW", (t0 + 3599).to_string());
    t.kit(&["office", "patrol"]);
    let p0 = acts(&x);
    t.env("KIT_RS_NOW", (t0 + 3600).to_string());
    t.kit(&["office", "patrol"]);
    let p1 = acts(&x);
    let woke = t.hc_log();
    t.env("KIT_RS_NOW", (t0 + 3700).to_string());
    t.kit(&["office", "patrol"]);
    let p2 = acts(&x);
    t.env("KIT_RS_NOW", (t0 + 7300).to_string());
    t.kit(&["office", "patrol"]);
    t.kit(&["office", "patrol"]);
    let p3 = acts(&x);
    let held = count_in(&x.card(&e), "定期 #1 這輪沒開：上一項（行動 #1）還沒做完");
    // (#693) the 2nd round in a row not opened: its owner told, once however many more
    let mut st0 = vec![count_in(&x.card(&e), "定期 #1 停住了")];
    for s in [10900, 14500, 18100] {
        t.env("KIT_RS_NOW", (t0 + s).to_string());
        t.kit(&["office", "patrol"]);
        st0.push(count_in(&x.card(&e), "定期 #1 停住了：行動 #1 沒做完，後面每一輪都不開"));
    }
    let told = t.hc_log().iter().filter(|l| l.contains(" t7 ") && l.contains("定期 #1 停住了")).count();
    t.hc_off();
    t.check(
        "a rule's rounds not opened twice in a row: said on the card and to its owner once, not again for each after (#693)",
        st0 == [0, 1, 1, 1] && told == 1,
        &[&format!("{st0:?} told {told}"), &t.read(&x.card(&e))],
    );
    t.check(
        "the patrol: before due nothing; at due one action (same words, the owner's), the owner woken; again before the next none; due with the last one open: none, a notice once",
        p0 == 0
            && p1 == 1
            && kind_lines(&x.card(&e), "act").first().is_some_and(|l| cut(l, &[5, 6]) == "巡一次\t|t7")
            && woke.iter().any(|l| l.contains(" t7 ") && l.contains("巡一次"))
            && p2 == 1
            && p3 == 1
            && held == 1,
        &[&format!("{p0} {p1} {p2} {p3} held {held}"), &woke.join("\n"), &t.read(&x.card(&e))],
    );

    // that one done: the next round opens again; a round missed opens once
    // (#693) a round's action with nothing found: 「沒有…」 is its proof; other words with nothing to point at: not
    let q1 = at(t, "t7", &["task", "act", &e, "1", "done", "--proof", "改好了，沒有問題"]);
    let q2 = at(t, "t7", &["task", "act", &e, "1", "done", "--proof", "沒有新的事"]);
    t.check("a rule's round marked done: 「沒有…」 at the start is enough, elsewhere in the words not (#693)", q1.has("只寫一句話不算驗證") && q2.has("行動 #1 做完了"), &[&q1, &q2]);
    t.env("KIT_RS_NOW", (t0 + 30000).to_string());
    t.kit(&["office", "patrol"]);
    t.kit(&["office", "patrol"]);
    let p4 = acts(&x);
    // kit event on: the rule waiting for it opens one, the note after its words; stopped: never again
    let ev = t.kit(&["event", "on", "build-x", "done", "--note", "紅了 3 個"]);
    let p5 = kind_lines(&x.card(&e), "act").last().map(|l| cut(l, &[5, 6])).unwrap_or_default();
    let st = at(t, "t7", &["task", "every", &e, "1", "stop", "--why", "不用巡了"]);
    let st2 = at(t, "t7", &["task", "every", &e, "1", "stop", "--why", "又停"]);
    // the tool it asked had nothing: enough for a round, not for an action someone gave
    let q3 = at(t, "t7", &["task", "act", &e, "2", "done", "--proof", "library_open_classify limit=10 回空清單"]);
    let one = jp(&tko(t, &["new", "一次的事", "--json"])).at("id").n().to_string();
    tko(t, &["act", &one, "看一次", "--agent", "t7"]);
    let q4 = at(t, "t7", &["task", "act", &one, "1", "done", "--proof", "library_open_classify limit=10 回空清單"]);
    at(t, "t7", &["task", "act", &one, "1", "drop", "--why", "測完了"]);
    t.check("a rule's round marked done with the tool it asked and that it had nothing: enough; an action someone gave: not (#693)", q3.has("行動 #2 做完了") && q4.has("只寫一句話不算驗證"), &[&q3, &q4]);
    t.env("KIT_RS_NOW", (t0 + 90000).to_string());
    t.kit(&["office", "patrol"]);
    let p6 = acts(&x);
    let le = tko(t, &["every", &e]);
    let (sh, sa) = (tko(t, &["show", &e]), tko(t, &["show", &e, "--all"]));
    t.unenv("KIT_RS_NOW");
    t.check(
        "the last one done: the next round opens once; kit event on NAME done --note: an action <words>：<note> to the rule's owner; stop: listed stopped, no more rounds, stopping again refused",
        p4 == 2
            && ev.rc == 0
            && p5 == "看建置結果：紅了 3 個\t|t8"
            && st.rc == 0
            && st2.rc != 0
            && p6 == 3
            && le.has("定期 #1：巡一次（每小時 → t7；停了：不用巡了）"),
        &[&format!("{p4} {p6}"), &ev, &p5, &st, &st2, &le, &t.read(&x.card(&e))],
    );
    t.check(
        "task show: a stopped rule only counted, with the command that lists it; --all: there (#693)",
        !sh.has("定期 #1：") && sh.has("定期 #2：看建置結果") && sh.has(&format!("  1 條停了的定期沒列（kit task every {e} 看全部）")) && sa.has("定期 #1：巡一次") && !sa.has("沒列（kit task every"),
        &[&sh, &sa],
    );

    // #910: a rule whose time is changed is a new rule and the old one stopped; the old one's last round still open is this one's
    // too: no second one of the same work. That one done: the next round opens
    let mv = jp(&tko(t, &["new", "換時間的定期", "--json"])).at("id").n().to_string();
    let t1 = t0 + 200_000;
    t.env("KIT_RS_NOW", t1.to_string());
    at(t, "t7", &["task", "act", &mv, "備一課", "--every", "1h"]);
    t.env("KIT_RS_NOW", (t1 + 3600).to_string());
    t.kit(&["office", "patrol"]);
    at(t, "t7", &["task", "act", &mv, "備一課", "--every", "2h"]);
    at(t, "t7", &["task", "every", &mv, "1", "stop", "--why", "改時間"]);
    t.env("KIT_RS_NOW", (t1 + 10800).to_string());
    t.kit(&["office", "patrol"]);
    let m1 = kind_lines(&x.card(&mv), "act").len();
    let mh = count_in(&x.card(&mv), "定期 #2 這輪沒開：上一項（行動 #1）還沒做完");
    at(t, "t7", &["task", "act", &mv, "1", "done", "--proof", "沒有新的事"]);
    t.env("KIT_RS_NOW", (t1 + 18000).to_string());
    t.kit(&["office", "patrol"]);
    let m2 = kind_lines(&x.card(&mv), "act").len();
    at(t, "t7", &["task", "every", &mv, "2", "stop", "--why", "測完了"]);
    t.unenv("KIT_RS_NOW");
    t.check("a rule's time changed (a new rule, the old one stopped): the old one's round still open holds the new one's, done: the next opens (#910)", m1 == 1 && mh == 1 && m2 == 2, &[&format!("{m1} {mh} {m2}"), &t.read(&x.card(&mv))]);

    // #641 --fresh: each round /clear typed to the owner's Claude before it is woken; working: not cut off, a line on the card
    let fb = at(t, "t7", &["task", "act", &e, "巡一次", "--fresh"]);
    let r3 = at(t, "t7", &["task", "act", &e, "總管醒來", "--every", "on:fresh-x", "--fresh", "--agent", "t8"]);
    let ls = t.task_dir().join("fakehc/ls.json");
    t.w(&ls, "{\"terminals\":[{\"address\":\"t8\",\"agent\":\"claude-code\",\"status\":\"idle\"}]}\n");
    x.log_clear();
    t.hc_on();
    t.kit(&["event", "on", "build-x", "done"]);
    // (fired from a cell: /clear typed as is, not as that cell (hc's <hc from=…> around it is only words to Claude, 12/19))
    t.w(t.task_dir().join("fakehc/as"), "");
    at(t, "t7", &["event", "on", "fresh-x", "done"]);
    let _ = std::fs::remove_file(t.task_dir().join("fakehc/as"));
    let fl = t.hc_log();
    t.w(&ls, "{\"terminals\":[{\"address\":\"t8\",\"agent\":\"claude-code\",\"status\":\"working\"}]}\n");
    x.log_clear();
    let a_w = acts(&x);
    let ew = t.kit(&["event", "on", "fresh-x", "done", "--json"]);
    t.kit(&["event", "on", "fresh-x", "done"]); // (sent again: the same reason said once)
    // no such cell, not at its input box, not Claude: no round either, each said
    let mut no_clear = Vec::new();
    for l in ["", "{\"address\":\"t8\",\"agent\":\"claude-code\",\"status\":\"blocked\"}", "{\"address\":\"t8\",\"agent\":\"codex\",\"status\":\"idle\"}"] {
        t.w(&ls, format!("{{\"terminals\":[{l}]}}\n"));
        no_clear.push(t.kit(&["event", "on", "fresh-x", "done"]).rc);
    }
    let a_w = acts(&x) - a_w;
    let fw = t.hc_log();
    t.hc_off();
    let _ = std::fs::remove_file(&ls);
    let cl = fl.iter().position(|l| l == "send t8 /clear [as ]");
    let wk = fl.iter().position(|l| l.contains(" t8 ") && l.contains("總管醒來"));
    let le3 = tko(t, &["every", &e]);
    let sj = show(t, &e);
    t.check(
        "--every … --fresh: recorded and listed; each round /clear to the owner (Claude, idle) before the wake, once, none for a rule without it; the owner working: no /clear and no round (#854), said on the card, kit event on ends 5 and counts it; --fresh without --every refused",
        fb.rc != 0
            && fb.has("--fresh 只跟 --every 一起用")
            && r3.has("記下定期 #3：總管醒來（每次 on:fresh-x，每輪先清脈絡，給 t8")
            && le3.has("定期 #3：總管醒來（每次 on:fresh-x，先清脈絡 → t8）")
            && sj.at("every.2.fresh").t()
            && sj.at("every.1.fresh").f()
            && fl.iter().filter(|l| l.contains("/clear")).count() == 1
            && cl.zip(wk).is_some_and(|(c, w)| c < w)
            && !fw.iter().any(|l| l.contains("/clear"))
            && !fw.iter().any(|l| l.contains("總管醒來"))
            && a_w == 0
            && ew.rc == 5
            && ew.has("\"rounds\": 0, \"skipped\": 1")
            && no_clear == [5, 5, 5]
            && ["正在做事，不打斷", "找不到這一格", "不是停在輸入框", "不是 Claude 格"].iter().all(|w| count_in(&x.card(&e), &format!("定期 #3 這輪沒開：清不掉脈絡（t8：{w}）")) == 1),
        &[&ew, &fb, &r3, &le3, &fl.join("\n"), &fw.join("\n"), &t.read(&x.card(&e))],
    );

    // (#854) a --fresh rule's cell that cannot mark its round done (MCP tools only): stopped by the next round, that one is
    // dropped and the next opens; at work, or the round waiting for something: held as any rule's
    let state = |t: &mut Ctx, st: &str| t.w(&ls, format!("{{\"terminals\":[{{\"address\":\"t8\",\"agent\":\"claude-code\",\"status\":\"{st}\"}}]}}\n"));
    t.env("KIT_RS_NOW", (t0 + 100000).to_string());
    at(t, "t7", &["task", "act", &e, "領一件", "--every", "10m", "--fresh", "--agent", "t8"]);
    t.hc_on();
    let round = |t: &mut Ctx, st: &str, m: i64| {
        state(t, st);
        t.env("KIT_RS_NOW", (t0 + 100000 + m * 600).to_string());
        t.kit(&["office", "patrol"]);
        acts(&x)
    };
    let a0 = acts(&x);
    let a1 = round(t, "idle", 1);
    let a2 = round(t, "working", 2);
    let a3 = round(t, "idle", 3);
    let dropped = count_in(&x.card(&e), "不做：那格停下來了，沒記做完");
    let told = t.hc_log().iter().filter(|l| l.contains("收掉不做")).count(); // (on the card only: 11 at once were 11 messages)
    let wt = at(t, "t8", &["task", "act", &e, &a3.to_string(), "--wait", "on:never-x"]);
    let a4 = round(t, "idle", 4);
    // given to another cell: no longer the rule's to end
    let gv = at(t, "t7", &["task", "act", &e, "領兩件", "--every", "10m", "--fresh", "--agent", "t8"]);
    let g1 = round(t, "idle", 5);
    let gg = at(t, "t7", &["task", "act", &e, &g1.to_string(), "--agent", "t7"]);
    let g2 = round(t, "idle", 6);
    t.hc_off();
    t.unenv("KIT_RS_NOW");
    let _ = std::fs::remove_file(&ls);
    t.check("--fresh: the last round given to another cell: not dropped, held (#854)", gv.rc == 0 && gg.rc == 0 && g1 == a4 + 1 && g2 == g1, &[&format!("{g1} {g2}"), &gv, &gg, &t.read(&x.card(&e))]);
    t.check(
        "--fresh: the last round still open and its cell stopped: dropped, the next opened; the cell at work, or that round waiting: held (#854)",
        a1 == a0 + 1 && a2 == a1 && a3 == a2 + 1 && dropped == 1 && told == 0 && wt.rc == 0 && a4 == a3 && count_in(&x.card(&e), "不做：那格停下來了，沒記做完") == 1,
        &[&format!("{a0} {a1} {a2} {a3} {a4} dropped {dropped}"), &wt, &t.read(&x.card(&e))],
    );

    // (#956) a card with a rule not stopped is not done: closed by hand refused, set state done too; --all: its rules stopped with it
    let e = new_id(t, &["還有定期"]);
    at(t, "t7", &["task", "take", &e]);
    at(t, "t7", &["task", "act", &e, "看建置結果", "--every", "on:build-y", "--agent", "t8"]);
    let no = at(t, "t7", &["task", "done", &e, "收", "--proof", "測過 #3"]);
    let no2 = at(t, "t7", &["task", "set", &e, "state", "done"]);
    let still = show(t, &e).at("state").is_s("doing");
    let dn = at(t, "t7", &["task", "done", &e, "收", "--proof", "測過 #3", "--all"]);
    let le = tko(t, &["every", &e]);
    t.check(
        "a card with a live rule: kit task done and set state done refused, naming it; --all: closed, its rules stopped (#956)",
        no.rc == 1 && no.has("還有沒停的定期 #1 看建置結果") && no2.rc == 1 && no2.has("還有沒停的定期 #1") && still && dn.rc == 0 && dn.has("定期 #1 跟著停了") && le.has("定期 #1：看建置結果（每次 on:build-y → t8；停了：整張卡收了）"),
        &[&no, &no2, &dn, &le],
    );

    // (#956) nor does kit close it: every action done 2 hours (the patrol), jay's 通過 on its 驗收. One closed before: open again, its
    // round opened, once. A round that cannot be opened: said once; 30 minutes on, said for its owner, once
    let put = |t: &mut Ctx, title: &str, more: &str| {
        let id = new_id(t, &[title]);
        t.w(x.card(&id), format!("{t0}\tnew\tdev\tt7\t{title}\t\n{t0}\ttake\tdev\tt7\t\t\n{more}"));
        id
    };
    let done1 = format!("{t0}\tact\tdev\tt7\t做\t|\n{t0}\tactdone\tdev\tt7\t做\t1\t#3 過\n");
    let auto = put(t, "自動收", &format!("{t0}\tevery\tdev\tt7\t巡\t7d|t7\n{done1}"));
    let plain = put(t, "沒定期", &done1);
    let acc = put(t, "驗收過", &format!("{t0}\tevery\tdev\tt7\t巡\t7d|t7\n{t0}\tact\tdev\tt7\t還在做\t|\n"));
    let old = put(t, "早收了", &format!("{t0}\tevery\tdev\tt7\t巡早收的\t1h|t7\n{t0}\tdone\t\t\t內部卡做完自動收\t\n"));
    let gone = put(t, "開不了", &format!("{t0}\tevery\tdev\tt7\t巡\t1h|No_Such\n"));
    t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "v-every", "--task", &acc, "驗收：看一下", "--choice", "通過", "--choice", "要改"]);
    let av = t.kit(&["pending", "answer", "v-every", "通過"]);
    let mut seen = Vec::new();
    for s in [3600, 3700, 5399, 7100, 7200, 8000] {
        t.env("KIT_RS_NOW", (t0 + s).to_string());
        t.kit(&["office", "patrol"]);
        let g = t.read(&x.card(&gone));
        seen.push((g.matches("這輪開不了行動給").count(), g.matches("過了時間還沒開").count()));
    }
    t.unenv("KIT_RS_NOW");
    let sts = [&auto, &plain, &acc, &old].map(|id| show(t, id).at("state").s().to_string());
    let oc = t.read(&x.card(&old));
    let (n_acc, n_old) = (kind_lines(&x.card(&acc), "act").len(), kind_lines(&x.card(&old), "act").len());
    t.check(
        "a card with a live rule is not closed by the patrol (every action done 2 hours) nor by 通過 on its 驗收, one without is (#956)",
        sts[0] == "doing" && sts[1] == "done" && sts[2] == "doing" && n_acc == 1 && av.rc == 0 && av.has("站長驗收通過；卡上還有定期在跑，卡留著"),
        &[&format!("{sts:?} {n_acc}"), &av],
    );
    t.check(
        "a card closed with a live rule: the patrol opens it again, said once, its round opened once (#956)",
        sts[3] == "doing" && n_old == 1 && oc.matches("還沒停：改回 doing").count() == 1,
        &[&oc],
    );
    t.check(
        "a round that cannot be opened: said once; 30 minutes past its time, once more for its owner (#956)",
        seen == [(1, 0), (1, 0), (1, 0), (1, 1), (1, 1), (1, 1)],
        &[&format!("{seen:?}"), &t.read(&x.card(&gone))],
    );

    // (#492 action 326) a question like one still waiting for jay: asked, and the other named; unlike ones: nothing said
    let q1 = t.kit(&["pending", "add", "--keep", "--id", "eod-a", "--no-task", "測", "要你看：EODHD 金鑰全回 401，日線、即時、REST 都停了（訂閱到期嗎）"]);
    let q2 = t.kit(&["pending", "add", "--keep", "--id", "eod-b", "--no-task", "測", "要你同意：續訂 EODHD（訂閱到期，即時、日線、REST 全 401）"]);
    let q3 = t.kit(&["pending", "add", "--keep", "--id", "eod-c", "--no-task", "測", "要你選：卡頂排法換成兩欄"]);
    t.kit(&["pending", "add", "--keep", "--id", "eod-d", "--no-task", "測", "要你決定 X"]);
    let q5 = t.kit(&["pending", "add", "--keep", "--id", "eod-e", "--no-task", "測", "要你決定 Y"]);
    for q in ["eod-a", "eod-b", "eod-c", "eod-d", "eod-e"] {
        t.kit(&["pending", "done", q]);
    }
    t.check(
        "pending add: one still waiting that asks the same named, the new one still asked; none alike: nothing (#492)",
        q2.rc == 0
            && q2.has("記下了：eod-b")
            && q2.has("站長還沒答的 eod-a（EODHD 金鑰全回 401，日線、即時、REST 都停了）像在問同一件事：是同一件就 kit pending done eod-b，改等 --wait ask:eod-a")
            && q1.rc == 0
            && !q1.has("像在問同一件事")
            && q3.rc == 0
            && !q3.has("像在問同一件事")
            && q5.rc == 0
            && !q5.has("像在問同一件事"),
        &[&q1, &q2, &q3, &q5],
    );

    // (#492 action 318) office.conf tasks-ssh=: the cards' kit over `ssh <alias>` (a forced command: home's kit-relay), one line
    // it splits; its refusal passed on as kit's own words; an alias that is not a name refused, nothing run
    let sc = t.dir().join("sshc");
    let sl = t.dir().join("ssh.log");
    crate::fake::place(&t.dir().join("sshbin"), "ssh", "ssh-relay", &sl.to_string_lossy()).expect("fake ssh");
    t.path_first(&[&t.dir().join("sshbin")]);
    t.w(&sc.join("office.conf"), "machine=gpu1\ntasks=cards1\ntasks-ssh=kit-home\n");
    t.env("AGENTKIT_CONFIG", &sc);
    t.unenv("KIT_TASKS_HERE");
    let s1 = t.kit(&["task", "show", "5"]);
    let s2 = t.kit(&["channel", "reply", "infra", "3", "two words"]);
    let sd = t.kit2(&["task", "design", "5", "--cat"]);
    t.env("FSRC", "2");
    let s3 = t.kit(&["task", "show", "5"]);
    t.unenv("FSRC");
    t.w(&sc.join("office.conf"), "machine=gpu1\ntasks=cards1\ntasks-ssh=-oProxyCommand=x\n");
    let s4 = t.kit(&["task", "show", "5"]);
    let lg: Vec<String> = t.read(&sl).lines().map(String::from).collect();
    t.path_reset();
    t.check(
        "tasks-ssh=: kit over ssh <alias> as one line (a word with spaces in '…'), its output; the relay's refusal said, its exit; a bad alias refused, not run (#492)",
        s1.rc == 0
            && s1.has("relayed: kit task show 5")
            && s2.rc == 0
            && s2.has("relayed: kit channel reply infra 3 'two words'")
            && s3.rc == 2
            && s3.has("kit-relay: 拒絕：只能跑 kit task show|list|say|act")
            && s4.rc == 1
            && s4.has("office.conf 的 tasks-ssh= 只能是 ssh 的別名：-oProxyCommand=x")
            && sd.out == if cfg!(windows) { "relayed: kit task design 5 --cat\r\n" } else { "relayed: kit task design 5 --cat\n" } // (#1150: a page's last line end as it is)
            && lg.len() == 4
            && lg[0] == "-o|BatchMode=yes|-o|ConnectTimeout=20|--|kit-home|kit task show 5",
        &[&s1, &s2, &s3, &s4, &sd.out, &lg.join("\n")],
    );
}
