//! kit task show --json's members (#731): who is on a card and what each does: who took it, who wrote on it, the actions'
//! people (an action given to an agent's name is that agent's tab), the meetings'; this machine's "<it>/tN" is "tN"
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::Ctx;
use task_env::*;

/// a JSON array of numbers as "1,2"
fn ns(j: &J) -> String {
    j.arr().iter().map(|v| format!("{}", v.n())).collect::<Vec<_>>().join(",")
}

pub fn run(t: &mut Ctx) {
    let x = task_setup(t);
    // (jay 12/20 03:3x) qa's own channel #classroom sits under #nook (#575), its title 測試員: its label says all three
    t.w(&x.conf.join("office.conf"), "machine=box\nchannel.nook.repos=\nchannel.classroom.repos=\nchannel.classroom.parent=nook\n");
    let team = t.team();
    t.kit(&["init", &team]);
    t.w(&std::path::Path::new(&team).join("agents/qa.md"), "---\nname: qa\ndescription: q\ntitle: 測試員\nchannels: [classroom, nook]\n---\nx\n");
    at(t, "t7", &["task", "new", "做一件事"]);
    at(t, "t7", &["task", "take", "1"]);
    at(t, "t7", &["task", "act", "1", "寫程式", "--agent", "dev"]);
    at(t, "t7", &["task", "act", "1", "審", "--agent", "t8"]);
    at(t, "t7", &["task", "act", "1", "別台的事", "--agent", "home/t2"]);
    at(t, "t7", &["task", "act", "1", "這台的事", "--agent", "box/t8"]);
    at(t, "t8", &["task", "act", "1", "2", "done", "--proof", "測過#1"]);
    at(t, "t7", &["task", "meet", "1", "--with", "t8", "分工"]);
    let o = tk(t, &["show", "1", "--json"]);
    let j = J::parse(&o.text());
    let m = j.at("members");
    let mt = j.at("meets").arr().len();
    let tabs: Vec<&str> = m.arr().iter().map(|v| v.at("tab").s()).collect();
    t.check(
        "task show --json members: the taker first (its agent, its open action given by agent name), then who wrote, then an action's other machine's tab; box/t8 is t8",
        tabs == ["t7", "t8", "home/t2"]
            && m.at("0.agent").is_s("dev")
            && m.at("0.took").t()
            && ns(m.at("0.open")) == "1"
            && m.at("1.agent").is_s("qa")
            && !m.at("1.took").t()
            && ns(m.at("1.open")) == "4"
            && ns(m.at("1.done")) == "2"
            && ns(m.at("1.meets")) == format!("{mt}")
            && m.at("2.agent").null()
            && ns(m.at("2.open")) == "3"
            && m.at("2.done").arr().is_empty(),
        &[&o],
    );
    t.check(
        "task show --json members: its own channel, the parent it sits under, its title, and a label made of them; none known: the agent or the tab",
        m.at("1.channel").is_s("classroom")
            && m.at("1.parent").is_s("nook")
            && m.at("1.title").is_s("測試員")
            && m.at("1.label").is_s("#nook › #classroom › 測試員")
            && m.at("0.channel").null()
            && m.at("0.label").is_s("dev")
            && m.at("2.label").is_s("home/t2"),
        &[&o],
    );
    // (#731) another machine's tab: its agent from what the patrol saw there (tabs/.far); jay's App and CI: the names jay knows
    t.w(&x.conf.join("tabs").join(".far"), "home/t2\tqa\trun\n");
    at(t, "jay", &["task", "say", "1", "看過"]);
    at(t, "app-ci", &["task", "say", "1", "綠"]);
    let o = tk(t, &["show", "1", "--json"]);
    let m = J::parse(&o.text()).at("members").clone();
    let lb = |tab: &str| m.arr().iter().find(|v| v.at("tab").is_s(tab)).map(|v| v.at("label").s().to_string()).unwrap_or_default();
    t.check(
        "task show --json members: another machine's tab labeled by the agent .far says; jay 站長, app-ci CI",
        lb("home/t2") == "#nook › #classroom › 測試員" && lb("jay") == "站長" && lb("app-ci") == "CI",
        &[&o],
    );

    // ---------- verified: none, then the 驗收 question asked, answered 要改, then a second one 通過 closes the card ----------
    let v = |t: &mut Ctx| J::parse(&tk(t, &["show", "1", "--json"]).text()).at("verified").clone();
    let v0 = v(t);
    t.check("task show --json verified: nothing asked: none", v0.at("state").is_s("none") && v0.at("how").null(), &[]);
    let how = "身分：qa；在哪：box；跑了：全部";
    at(t, "t7", &["pending", "add", "--keep", "--id", "acc1", "--task", "1", "驗收：做好了", "--how", how, "--no-shot", "t", "--choice", "通過", "--choice", "要改"]);
    let v1 = v(t);
    t.check("task show --json verified: the 驗收 question still out: asking, with its how", v1.at("state").is_s("asking") && v1.at("how").is_s(how), &[]);
    t.kit(&["pending", "answer", "acc1", "要改"]);
    let v2 = v(t);
    t.check(
        "task show --json verified: answered 要改: answered, by jay, its how, the answer",
        v2.at("state").is_s("answered") && v2.at("by").is_s("jay") && v2.at("how").is_s(how) && v2.at("result").is_s("要改"),
        &[],
    );
    at(t, "t7", &["pending", "add", "--keep", "--id", "acc2", "--task", "1", "驗收：改好了", "--how", how, "--no-shot", "t", "--choice", "通過", "--choice", "要改"]);
    t.kit(&["pending", "answer", "acc2", "通過"]);
    let v3 = v(t);
    t.check(&format!("task show --json verified: 通過 closed the card: done ({:?})", v3.at("state")), v3.at("state").is_s("done"), &[]);

    // (#743 12/20) an action to each of ten cells: each one's report goes to the one who opened the card, not to the one
    // that reported before it (fifty cells answered each other that night)
    at(t, "t7", &["task", "new", "大家各跑一次"]);
    let card = "2".to_string(); // (card 1 above)
    for i in 10..20 {
        t.w(&x.conf.join(format!("tabs/t{i}/tab.tsv")), format!("agent\tw{i}\n"));
        at(t, "t7", &["task", "act", &card, "跑一次", "--agent", &format!("t{i}")]);
    }
    x.log_clear();
    t.hc_on();
    let r1 = at(t, "t10", &["task", "say", &card, "跑完了", "--kind", "reply"]);
    let l1 = t.hc_log();
    x.log_clear();
    let r2 = at(t, "t11", &["task", "say", &card, "我也跑完了", "--kind", "reply"]);
    let l2 = t.hc_log();
    t.hc_off();
    let to = |l: &[String], tb: &str| l.iter().any(|x| x.starts_with("send ") && x.contains(&format!(" {tb} ")));
    t.check(
        "a crowded card (#743): a reply goes to the one who opened it, not to the one who spoke last",
        to(&l1, "t7") && to(&l2, "t7") && !to(&l2, "t10") && (12..20).all(|i| !to(&l1, &format!("t{i}")) && !to(&l2, &format!("t{i}"))),
        &[&l1.join("\n"), &l2.join("\n"), &r1, &r2, &card],
    );

    // (#1149 12/30) two days on, the one who opened it did nothing on it since: not told (83 a day were); once it speaks again: told
    let real = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let late = |t: &mut Ctx, who: &str, h: u64| {
        t.env("KIT_RS_NOW", &(real + 48 * 3600 + h * 3600).to_string());
        x.log_clear();
        t.hc_on();
        at(t, who, &["task", "say", &card, "晚點才跑完", "--kind", "reply"]);
        t.hc_off();
        t.hc_log()
    };
    // (someone else has it, as home/t3f had #888: t7 only opened it)
    let cf = x.conf.join("notes").join("tasks").join(format!("{card}.tsv"));
    let had = t.read(&cf);
    t.w(&cf, had.replace("\ttake\tdev\tt7\t", "\ttake\tw10\tt10\t").replace("\tnew\tdev\t\t", "\tnew\tdev\tt7\t"));
    let l3 = late(t, "t12", 0);
    late(t, "t7", 1);
    let l4 = late(t, "t13", 2);
    t.unenv("KIT_RS_NOW");
    t.check(
        "a crowded card (#1149): the one who opened it and did nothing on it for a day is not told its replies; after a word of its own it is",
        !to(&l3, "t7") && to(&l4, "t7"),
        &[&l3.join("\n"), &l4.join("\n")],
    );

    // (#897 12/22) t7 opened a card and spoke on it, never took it: after take --off a word naming no one is not sent to it and
    // members leaves it out; named, given an action, or on the card again (doing its action takes it), it is told
    at(t, "t7", &["task", "new", "別的頻道的事"]);
    at(t, "t7", &["task", "say", "4", "交給你們"]);
    let said = |t: &mut Ctx, w: &str, more: &[&str]| {
        x.log_clear();
        t.hc_on();
        at(t, "t8", &[&["task", "say", "4", w, "--kind", "reply"], more].concat());
        t.hc_off();
        t.hc_log()
    };
    let there = |t: &mut Ctx| J::parse(&tk(t, &["show", "4", "--json"]).text()).at("members").arr().iter().any(|v| v.at("tab").is_s("t7"));
    let (a0, m0) = (said(t, "進度一", &[]), there(t));
    at(t, "t7", &["task", "take", "4", "--off"]);
    let (a1, m1) = (said(t, "進度二", &[]), there(t));
    let a2 = said(t, "問你", &["--to", "t7"]);
    at(t, "t8", &["task", "act", "4", "看一下", "--agent", "t7"]);
    let (a3, m3) = (said(t, "進度三", &[]), there(t));
    at(t, "t7", &["task", "act", "4", "1", "done", "--proof", "測過 #1"]);
    let a4 = said(t, "進度四", &[]);
    t.check(
        "take --off by one that only opened the card (#897): no more words that name no one, not in members; named, given an action, back on it: told",
        to(&a0, "t7") && m0 && !to(&a1, "t7") && !m1 && to(&a2, "t7") && to(&a3, "t7") && m3 && to(&a4, "t7"),
        &[&a0.join("\n"), &a1.join("\n"), &a2.join("\n"), &a3.join("\n"), &a4.join("\n"), &format!("{m0} {m1} {m3}")],
    );

    // (#693) t11 took card 5 and spoke on it, its action there dropped by another: no more words that name no one, till it speaks
    // again; t12, whose action was done, is told still
    t.env("KIT_RS_NOW", "1800000000");
    at(t, "t7", &["task", "new", "取消的那項"]);
    at(t, "t7", &["task", "take", "5"]);
    for w in ["t11", "t12"] {
        at(t, "t7", &["task", "act", "5", "寫一段", "--agent", w]);
        at(t, w, &["task", "take", "5"]);
        at(t, w, &["task", "say", "5", "接了", "--kind", "reply"]);
    }
    let say5 = |t: &mut Ctx, at_s: &str, w: &str| {
        t.env("KIT_RS_NOW", at_s);
        x.log_clear();
        t.hc_on();
        at(t, "t8", &["task", "say", "5", w, "--kind", "fyi"]);
        t.hc_off();
        t.hc_log()
    };
    let b0 = say5(t, "1800000060", "進度一");
    t.env("KIT_RS_NOW", "1800000120");
    at(t, "t7", &["task", "act", "5", "1", "drop", "--why", "需求取消：那段改由程式寫，跟 #5 的第 2 項同一件"]);
    at(t, "t12", &["task", "act", "5", "2", "done", "--proof", "測過 #5"]);
    let b1 = say5(t, "1800000180", "進度二");
    t.env("KIT_RS_NOW", "1800000240");
    at(t, "t11", &["task", "say", "5", "我還想看", "--kind", "reply"]);
    let b2 = say5(t, "1800000300", "進度三");
    t.unenv("KIT_RS_NOW");
    t.check(
        "an action dropped (#693): its cell hears no more words that name no one, till it speaks there again; one done: told still",
        to(&b0, "t11") && to(&b0, "t12") && !to(&b1, "t11") && to(&b1, "t12") && to(&b2, "t11"),
        &[&b0.join("\n"), &b1.join("\n"), &b2.join("\n")],
    );
}
