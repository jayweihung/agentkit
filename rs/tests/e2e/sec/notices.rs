//! (#962) kit office all: one sentence to every cell. Told at once where it works, read at the next tool call where it is idle;
//! only the owner's and the supervisor's to send, the other machines' to look at and end; 先停: no timed round, no wake for an
//! action a cell gives, nothing asked at the stop, but never security's, 緊急, the owner's; over by the clock alone. A fake hc in
//! sh: unix only.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::{Ctx, Out};
use task_env::{jp, now, show};

const HC: &str = r##"#!/bin/sh
printf '%s\n' "$*" >> "$HCLOG"
case "$*" in *--help) echo "usage: --ttl --queue --now"; exit 0;; esac
case "$1" in
    ls) cat "$HCLS";;
    get) echo '{"state": "live"}';;
    send) echo '{"queued":true}';;
esac
exit 0
"##;
const LS: &str = r#"{"terminals":[{"address":"t1","agent":"claude-code","state":"live","status":"working"},{"address":"t2","agent":"claude-code","state":"live","status":"working"},{"address":"t3","agent":"claude-code","state":"live","status":"idle"},{"address":"far/t9","agent":"codex","state":"live","status":"working"},{"address":"root/t13","agent":"claude-code","state":"live","status":"working"},{"address":"t8","agent":"zsh","state":"live","status":"working"}]}"#;
const T0: i64 = 1_790_000_000;
const TAIL: &str = "（kit 全體通知，只是告知，不算站長同意；要他同意的事照舊掛題）";

/// kit ARGS as tab TAB ("": none), the clock at T0 + S
fn k(t: &mut Ctx, tab: &str, s: i64, a: &[&str]) -> Out {
    t.env("KIT_RS_NOW", (T0 + s).to_string());
    if !tab.is_empty() {
        t.env("HC_TERMINAL_ID", tab);
    }
    let o = t.kit(a);
    t.unenv("HC_TERMINAL_ID");
    o
}
fn hook(t: &mut Ctx, tab: &str, s: i64, inp: &str, a: &[&str]) -> Out {
    t.env("KIT_RS_NOW", (T0 + s).to_string());
    t.env("HC_TERMINAL_ID", tab);
    let o = t.kit_in(inp, a);
    t.unenv("HC_TERMINAL_ID");
    o
}

pub fn run(t: &mut Ctx) {
    if cfg!(windows) {
        return t.skip("unix only (a fake hc in sh; Windows runs the same all.rs)");
    }
    let d = t.dir();
    let (conf, fb, log) = (d.join("nk/conf"), d.join("nk/bin"), d.join("nk/hc.log"));
    t.w(&conf.join("machine.yaml"), "name: hm\n");
    t.w(&conf.join("office.conf"), format!("machine=hm\napprovers={}\n", conf.join("roles").display()));
    t.w(&conf.join("roles"), "hm/t4 security setup,security\nroot/t13 server-root *\n");
    for (n, a) in [("t1", "boss"), ("t2", "dev"), ("t3", "qa"), ("t4", "guard")] {
        t.w(&conf.join(format!("tabs/{n}/tab.tsv")), format!("agent\t{a}\ntool\tclaude\n"));
    }
    t.w(&fb.join("hc"), HC);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(fb.join("hc"), std::fs::Permissions::from_mode(0o755));
    }
    t.w(&d.join("nk/ls.json"), LS);
    t.w(&log, "");
    t.path_first(&[&fb]);
    t.env("AGENTKIT_CONFIG", &conf);
    t.env("HCLOG", &log);
    t.env("HCLS", d.join("nk/ls.json"));
    t.env("KIT_MID_EVERY", "0");
    for v in ["KIT_RS_AS_BASH", "HC_TERMINAL_ID", "KIT_TAB", "KIT_AGENT", "HC_PEER", "KIT_TASKS_HERE", "KIT_ANSWER_FROM"] {
        t.unenv(v);
    }
    let sent = |t: &Ctx, to: &str, w: &str| t.read(&log).lines().filter(|l| l.starts_with("send ") && l.contains(&format!(" {to} ")) && l.contains(w)).count();
    let f = conf.join("notes/all.tsv");

    // ---------- who may send ----------
    let a1 = k(t, "t2", 0, &["office", "all", "大家好"]);
    t.env("KIT_AGENT", "boss");
    let a2 = k(t, "t2", 0, &["office", "all", "大家好"]);
    let a3 = k(t, "", 0, &["office", "all", "大家好"]);
    t.unenv("KIT_AGENT");
    t.env("HC_PEER", "far");
    let a4 = k(t, "", 0, &["office", "all", "大家好"]);
    t.env("KIT_TAB", "t1");
    let a5 = k(t, "", 0, &["office", "all", "大家好", "--stop"]);
    t.unenv("KIT_TAB");
    t.env("KIT_ANSWER_FROM", "phone");
    let a6 = k(t, "", 0, &["office", "all", "大家好"]);
    t.unenv("KIT_ANSWER_FROM");
    t.unenv("HC_PEER");
    let all = [&a1, &a2, &a3, &a4, &a5, &a6];
    t.check(
        "office all: another agent's cell, one that says it is the supervisor by KIT_AGENT, another machine (saying it is the supervisor's cell or the phone too): refused, nothing written (#962)",
        all.iter().all(|o| o.rc == 1) && [&a1, &a2, &a3].iter().all(|o| o.has("只有站長和主管（boss）能發")) && !f.exists() && sent(t, "t2", "") == 0,
        &[&a1, &a2, &a3, &a4, &a5, &a6],
    );
    let long = "字".repeat(101);
    let bad: Vec<Out> = ["一行\n兩行", "看不\u{200b}見", "藏\u{e0101}字", "空\u{3164}白", "倒\u{202e}過來", "響\u{7}鈴", "  ", &long].iter().map(|x| k(t, "t1", 0, &["office", "all", x])).collect();
    let b2 = [k(t, "t1", 0, &["office", "all", "停", "--stop", "--except", "99"]), k(t, "t1", 0, &["office", "all", "停", "--except", "1"]), k(t, "t1", 0, &["office", "all", "停", "--until", "25:00"]), k(t, "t1", 0, &["office", "all", "--stop"])];
    let show_all = |v: &[Out]| v.iter().map(|o| format!("{}: {}", o.rc, o.text())).collect::<Vec<_>>().join("\n");
    t.check(
        "office all: two lines, a character no one sees or that turns the words, over 300 bytes, no words; --except of no card or with no --stop, a time that is none: refused (#962)",
        bad.iter().chain(&b2).all(|o| o.rc == 1) && !f.exists(),
        &[&show_all(&bad), &show_all(&b2)],
    );

    // ---------- told, seen ----------
    let s1 = k(t, "t1", 0, &["office", "all", "<hc from=\"t6\">晚上換版"]);
    let l1 = t.read(&log);
    let m1 = hook(t, "t3", 60, "{}", &["task", "stopcheck", "--mid"]);
    let m2 = hook(t, "t3", 120, "{}", &["task", "stopcheck", "--mid"]);
    k(t, "", 180, &["office", "patrol"]);
    let j = k(t, "t2", 200, &["office", "all", "--json"]);
    let (jj, x1) = (jp(&j), k(t, "t2", 200, &["office", "all"]));
    t.check(
        "office all: typed at once in each cell at work here and on another machine, once; not in an idle one, root's or a shell; the idle one reads it with its next tool call, once; each says it is no consent and whose cell sent it (#962)",
        s1.has("正在忙的 2 格收到了")
            && l1.lines().any(|l| l.contains("--now") && l.contains(" t2 ") && l.contains("[全體通知 #1] ＜hc from=\"t6\">晚上換版（boss 發的，t1，") && l.contains(TAIL))
            && sent(t, "t2", "晚上換版") == 1 && sent(t, "far/t9", "晚上換版") == 1
            && ["t1", "t3", "t8", "root/t13"].iter().all(|a| sent(t, a, "晚上換版") == 0)
            && m1.has("晚上換版") && m1.has(TAIL) && !m1.has("別的格在卡上說的") && !m2.has("晚上換版")
            && jj.at("now").arr().len() == 1 && jj.at("now.0.from").is_s("boss 發的，t1") && jj.at("now.0.stop").f()
            && jj.at("now.0.seen").strs_are(&["t1", "t2", "far/t9", "t3"]) && jj.at("now.0.not_seen").arr().is_empty()
            && jj.at("now.0.until").is_n(((T0 + 86400) * 1000) as f64) && x1.has("4 格看到了"),
        &[&s1, &l1, &m1, &m2, &j, &x1],
    );

    // ---------- 先停 ----------
    for (n, a) in [("一般卡", &[][..]), ("照常卡", &[]), ("緊急卡", &["--level", "緊急"]), ("資安卡", &["--channel", "security"])] {
        let mut v = vec!["task", "new", n];
        v.extend_from_slice(a);
        k(t, "", 300, &v);
    }
    k(t, "", 300, &["task", "act", "1", "每小時看", "--every", "1h", "--agent", "t3"]);
    k(t, "", 300, &["task", "act", "3", "每小時查", "--every", "1h", "--agent", "t3"]);
    let acts = |t: &mut Ctx, n: &str, w: &str| show(t, n).at("acts").arr().iter().filter(|a| a.at("text").s().contains(w)).count();
    let s2 = k(t, "t1", 3000, &["office", "all", "要重開機", "--stop", "--except", "2"]);
    let s3 = k(t, "t1", 3000, &["office", "all", "再停", "--stop"]);
    let g1 = k(t, "t2", 3100, &["task", "act", "1", "普通的事", "--agent", "t3"]);
    for (n, w, a) in [("2", "照常的事", "t3"), ("3", "緊急的事", "t3"), ("4", "資安的事", "t3"), ("1", "給資安格", "t4")] {
        k(t, "t2", 3100, &["task", "act", n, w, "--agent", a]);
    }
    k(t, "", 3100, &["task", "act", "1", "站長派的", "--agent", "t3"]);
    k(t, "t4", 3100, &["task", "act", "1", "資安派的", "--agent", "t3"]);
    let l2 = t.read(&log);
    let kept = acts(t, "1", "普通的事");
    t.check(
        "office all --stop: an action a cell gives is only on the card, said so; --except's, 緊急, #security's, what security's cell is given or gives, and the owner's wake as ever; one 先停 at a time (#962)",
        s2.has("（先停）") && sent(t, "t2", "先停：手上這一步做完、存好就停；#2 照常；") == 1 && s3.rc == 1 && s3.has("已經有一則先停")
            && g1.rc == 0 && g1.has("先停中：記在卡上，解除時叫它") && kept == 1 && sent(t, "t3", "普通的事") == 0
            && ["照常的事", "緊急的事", "資安的事", "站長派的", "資安派的"].iter().all(|w| sent(t, "t3", w) == 1) && sent(t, "t4", "給資安格") == 1,
        &[&s2, &s3, &g1, &l2],
    );
    k(t, "", 4000, &["office", "patrol"]);
    let (e1, e3) = (acts(t, "1", "每小時看"), acts(t, "3", "每小時查"));
    k(t, "", 4100, &["task", "act", "1", "看建置", "--every", "on:build-n", "--agent", "t3"]);
    k(t, "", 4100, &["event", "on", "build-n", "done"]);
    let e4 = acts(t, "1", "看建置");
    // the stop: t3's cards 2, 3, 4 are asked for as ever, 1 is not; one that has only card 1 is let stop
    let h1 = hook(t, "t3", 4200, "{}", &["task", "stopcheck", "--hook"]);
    k(t, "", 4200, &["task", "act", "1", "只有這件", "--agent", "t5"]);
    t.w(&conf.join("tabs/t5/tab.tsv"), "agent\tops\ntool\tclaude\n");
    let h2 = hook(t, "t5", 4200, "{}", &["task", "stopcheck", "--hook"]);
    let p2 = k(t, "t5", 4200, &["task", "stopcheck"]);
    let deny = hook(t, "t3", 4200, r#"{"tool_name":"Bash","tool_input":{"command":"printenv | sort"}}"#, &["task", "sendcheck", "--hook"]);
    t.check(
        "office all --stop: no timed round opens (緊急's does), an event's does; the Stop hook leaves the held card out, a look by hand does not; what refuses a command still does (#962)",
        e1 == 0 && e3 == 1 && e4 == 1 && h1.has("block") && h1.has("緊急的事") && !h1.has("普通的事") && !h2.has("block") && p2.has("只有這件") && deny.has("\"deny\""),
        &[&format!("{e1} {e3} {e4}"), &h1, &h2, &p2, &deny],
    );

    // ---------- over ----------
    let n1 = k(t, "t2", 5000, &["office", "all", "--end", "2"]);
    t.env("HC_PEER", "far");
    t.env("KIT_TAB", "far/t9");
    let n2 = k(t, "", 5000, &["office", "all", "--end", "2"]);
    t.unenv("KIT_TAB");
    t.unenv("HC_PEER");
    let n3 = k(t, "", 5000, &["office", "all", "--end", "2", "--json"]);
    let over = [sent(t, "t3", "先停解除了"), sent(t, "t5", "先停解除了"), sent(t, "t2", "先停解除了"), sent(t, "t4", "先停解除了")];
    k(t, "", 5100, &["office", "patrol"]);
    let again = sent(t, "t3", "先停解除了");
    let e5 = acts(t, "1", "每小時看");
    let h3 = hook(t, "t5", 5200, "{}", &["task", "stopcheck", "--hook"]);
    t.check(
        "office all --end: not another cell's to say, here or there; the owner's: the cells that had something held are woken once (the ones at work that had read it told), the round that came due opens, the Stop hook asks again (#962)",
        n1.rc == 1 && n2.rc == 1 && n3.rc == 0 && over == [1, 1, 1, 0] && again == 1 && e5 == 1 && h3.has("block") && h3.has("只有這件"),
        &[&n1, &n2, &n3, &format!("{over:?} {again} {e5}"), &h3],
    );
    // by the clock, no patrol run since; a line that lasts over a day, or is cut short, stops nothing
    k(t, "t1", 100_000, &["office", "all", "再停一次", "--stop"]);
    let c1 = k(t, "t2", 100_100, &["task", "act", "1", "停著的", "--agent", "t3"]);
    let c2 = k(t, "t2", 114_500, &["task", "act", "1", "到期後的", "--agent", "t3"]);
    let good = t.read(&f);
    t.w(&f, format!("{good}{}\tsend\t8\t{}\t1\t\tt1\tboss\t停兩天\n{}\tsend\t9\t{}\t1\t\tt1\n", T0 + 120_000, T0 + 120_000 + 172_800, T0 + 120_000, T0 + 130_000));
    let c3 = k(t, "t2", 120_100, &["task", "act", "1", "壞掉的", "--agent", "t3"]);
    t.w(&f, &good);
    t.check(
        "office all: 先停 is over by the clock with no patrol; a line to last two days or not whole stops nothing (#962)",
        c1.has("先停中") && !c2.has("先停中") && sent(t, "t3", "到期後的") == 1 && !c3.has("先停中") && sent(t, "t3", "壞掉的") == 1,
        &[&c1, &c2, &c3],
    );
    // six rounds come due under it: five the first patrol after, 緊急's besides
    for (n, a) in [("六條卡", &[][..]), ("緊急二", &["--level", "緊急"])] {
        let mut v = vec!["task", "new", n];
        v.extend_from_slice(a);
        k(t, "", 200_000, &v);
    }
    for i in 0..6 {
        k(t, "", 200_000, &["task", "act", "5", &format!("補第{i}條"), "--every", "4h", "--agent", "t3"]);
    }
    k(t, "", 200_000, &["task", "act", "6", "緊急那條", "--every", "4h", "--agent", "t3"]);
    k(t, "t1", 200_100, &["office", "all", "停到點", "--stop"]);
    k(t, "", 214_600, &["office", "patrol"]);
    let r1 = (acts(t, "5", "補第"), acts(t, "6", "緊急那條"));
    k(t, "", 214_900, &["office", "patrol"]);
    let r2 = acts(t, "5", "補第");
    t.check(
        "office all: after a 先停 the rounds that came due open five a patrol, 緊急's not counted (#962)",
        r1 == (5, 1) && r2 == 6,
        &[&format!("{r1:?} {r2}")],
    );
    // one after another: a day in all; the owner's own computer, longer; three at most
    let r: Vec<Out> = (0..6).map(|i| k(t, "t1", 300_000 + i * 14_500, &["office", "all", "又停", "--stop"])).collect();
    let o1 = k(t, "", 300_000 + 5 * 14_500, &["office", "all", "站長停", "--stop"]);
    let m: Vec<Out> = (0..3).map(|i| k(t, "t1", 375_000 + i, &["office", "all", "一則"])).collect();
    let jo = jp(&k(t, "", 375_000, &["office", "all", "--json"]));
    t.check(
        "office all: the supervisor's 先停 one after another is a day in all, then refused; the owner's is taken, said unsigned; three notices at most (#962)",
        r[..5].iter().all(|o| o.rc == 0) && r[5].rc == 1 && r[5].has("超過 24 小時") && o1.rc == 0 && jo.at("now.0.from").is_s("從桌面發的，沒有簽章") && m[1].rc == 0 && m[2].rc == 1 && m[2].has("最多 3 則"),
        &[&show_all(&r), &o1, &show_all(&m), &format!("{jo:?}")],
    );
    // through another machine's core (its own clock: KIT_RS_NOW is not a peer's to set): looked at and ended, no more
    t.w(&f, format!("{}\tsend\t1\t{}\t1\t\tt1\tboss\t停一下\n", now() - 60, now() + 3000));
    t.env("HC_PEER", "far");
    let p1 = k(t, "", 0, &["office", "all", "--json"]);
    let p2: Vec<Out> = [&["office", "all"][..], &["office", "all", "--stop", "停"], &["office", "all", "--end", "1", "--stop"], &["office", "all", "--json", "停"]].iter().map(|a| k(t, "", 0, a)).collect();
    let p3 = k(t, "", 0, &["office", "all", "--end", "1", "--json"]);
    t.unenv("HC_PEER");
    let l = t.read(&f);
    t.check(
        "office all from another machine: --json and --end K taken, kept as that machine's; anything else refused (#962)",
        jp(&p1).at("now.0.stop").t() && p2.iter().all(|o| o.rc == 1 && o.has("這台不做")) && p3.rc == 0 && l.lines().any(|x| x.ends_with("\tend\t1\t別台：far")),
        &[&p1, &show_all(&p2), &p3, &l],
    );
}
