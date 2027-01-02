//! kit task, continued from task5 (tests/sh/task6.sh): a reviewer's "<sha> 給過" on the card wakes the action waiting
//! review:<sha> (#152, #234, #305; reviewer=); kit event ci … ok marks the commit's Action: done, check-commit checks it.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::Ctx;
use std::path::Path;
use task_env::*;

/// awk -F'\t' '$2 == "met" { print I, $6 }' (with WHAT between: "met " or "")
fn met(p: &Path, i: usize, what: &str) -> Vec<String> {
    file_lines(p).iter().filter(|l| l.split('\t').nth(1) == Some("met")).map(|l| format!("{i} {what}{}", cut(l, &[6]))).collect()
}
/// a fresh folder D: D/w the folder kit runs in, D/conf its AGENTKIT_CONFIG, the fake hc on PATH, no tab
fn fresh(t: &mut Ctx, d: &Path) {
    let _ = std::fs::remove_dir_all(d);
    std::fs::create_dir_all(d.join("w")).unwrap();
    t.cd(d.join("w"));
    t.env("AGENTKIT_CONFIG", d.join("conf"));
    t.hc_on();
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TAB");
}
/// VAR=TAB kit ARGS (stdout)
fn as_(t: &mut Ctx, var: &str, tab: &str, a: &[&str]) -> crate::ctx::Out {
    t.env(var, tab);
    let o = t.kit_out(a);
    t.unenv(var);
    o
}
/// s/任務(卡?) #N([^0-9]|$)/任務\1 #N\2/g
fn card_n(s: &str, n: &str) -> String {
    let mut o = s.to_string();
    for pre in ["任務 #", "任務卡 #"] {
        let k = format!("{pre}{n}");
        let mut r = String::new();
        let mut rest = o.as_str();
        while let Some(i) = rest.find(&k) {
            let after = &rest[i + k.len()..];
            r.push_str(&rest[..i]);
            if after.starts_with(|c: char| c.is_ascii_digit()) {
                r.push_str(&k);
            } else {
                r.push_str(pre);
                r.push('N');
            }
            rest = after;
        }
        r.push_str(rest);
        o = r;
    }
    o
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("Linux/Mac only (tests/sh/task6.sh)");
    }
    let x = task_setup(t);
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n"); // (the supervisor's tab)
    let rv = t.dir().join("rvsay");

    // ---------- a reviewer's "<sha> 給過" on the card (say: reply, fyi, hc): the action waiting review:<sha> woken as kit event review would (#152 action 30) ----------
    fresh(t, &rv);
    t.w(&rv.join("conf/tabs/t31/tab.tsv"), "agent\trv\n");
    t.w(&rv.join("conf/tabs/t32/tab.tsv"), "agent\trvw\n");
    t.env("HC_TERMINAL_ID", "t31");
    // (#150-31: a review waited for by its whole sha; the words name 16 of it, #150-38)
    let (sa, sa3) = (format!("abcdef1234567890{}", "0".repeat(24)), format!("1234567aa0123456{}", "0".repeat(24)));
    // (a sha of its own each card: a review said on one is met on every card waiting for it, #1150)
    let sc = |i: usize| if i == 1 { sa.clone() } else { format!("abcdef123456789{i}{}", "0".repeat(24)) };
    for i in 1..=8 {
        let (i, w) = (i.to_string(), format!("review:{}", sc(i)));
        t.kit(&["task", "new", &format!("審查 {i}")]);
        t.kit(&["task", "take", &i]);
        t.kit(&["task", "act", &i, "等審查", "--wait", &w]);
    }
    t.kit(&["task", "act", "3", "等另一個", "--wait", &format!("review:{sa3}")]);
    t.kit(&["task", "set", "6", "reviewed", &sc(6)]);
    let mut out: Vec<String> = Vec::new();
    let words_only = |c: usize, k: &str| format!("沒記成審查：只寫在話裡的給過、要改不算，要用 kit task say {c} \"…\" --pass {k}（要改用 --fail）");
    for (tab, a) in [
        ("t32", &["task", "say", "1", "abcdef1234567890 給過，可以發"][..]),
        ("t32", &["task", "say", "1", "看過了，可以發", "--pass", &sa]),
        ("t32", &["task", "say", "2", "ABCDEF1234567892 要改：少了測試"]),
        ("t32", &["task", "say", "2", "少了測試", "--fail", &sc(2)]),
        ("t32", &["task", "say", "3", "abcdef1234567893 和 1234567aa0123456 都給過"]),
        ("t32", &["task", "say", "4", "abcdef1234567894 我看一下"]),
        ("t32", &["task", "say", "4", format!("巡邏：等 review:{} 過了預計時間（行動 #1），現在卡在哪？", sc(4)).as_str()]),
        ("t32", &["task", "say", "4", "abcdef1234567894 可以合嗎？"]),
        ("t31", &["task", "say", "5", "--kind", "hc", "--to", "rvw", "--", "[#x #5] 給過 PR 12 abcdef1234567895"]),
        ("t32", &["task", "say", "6", "abcdef1234567896 給過"]),
        ("t32", &["task", "say", "7", "--kind", "notice", "abcdef1234567897 給過"]),
        ("t32", &["task", "say", "8", "--json", "看過了", "--pass", &sc(8)]),
        ("t32", &["task", "say", "1", "abcdef1234567890 給過"]),
    ] {
        let o = as_(t, "HC_TERMINAL_ID", tab, a);
        let s = if a.contains(&"--json") { o.text().replace(' ', "") } else { o.text().to_string() };
        out.extend(s.lines().map(String::from));
    }
    let td = rv.join("conf/notes/tasks");
    for i in 1..=8 {
        for l in file_lines(&td.join(format!("{i}.tsv"))) {
            let f: Vec<&str> = l.split('\t').collect();
            if f.get(1) == Some(&"met") {
                out.push(format!("{i} met {}", f.get(5).unwrap_or(&"")));
            }
            if f.get(1) == Some(&"set") && f.get(5) == Some(&"reviewed") {
                out.push(format!("{i} reviewed {}", f.get(4).unwrap_or(&"").split(' ').find(|w| !w.is_empty()).unwrap_or("")));
            }
        }
    }
    out.extend(file_lines(&td.join("events.tsv")).iter().map(|l| cut(l, &[2, 3, 4, 5, 8])));
    let rv1 = out.join("\n");
    let rv0 = [
        "記在任務 #1 了（送給 t31）",
        &words_only(1, &sa),
        "記在任務 #1 了（送給 t31）",
        "記下審查：abcdef12 給過 → 叫醒 rv（行動 1）",
        "記在任務 #2 了（送給 t31）",
        &words_only(2, &sc(2)),
        "記在任務 #2 了（送給 t31）",
        "記下審查：abcdef12 要改 → 叫醒 rv（行動 1）",
        &format!("（讀錯了、其實給過：被叫醒的格重新 kit task act 2 <行動> --wait review:{0}，審查的格再說一次 kit task say 2 \"…\" --pass {0}（要改用 --fail））", sc(2)),
        "記在任務 #3 了（送給 t31）",
        &words_only(3, "<完整 sha>"),
        "記在任務 #4 了（送給 t31）",
        "記在任務 #4 了（送給 t31）",
        "記在任務 #4 了（送給 t31）",
        &words_only(4, &sc(4)),
        "記在任務 #5 了",
        &words_only(5, &sc(5)),
        "記在任務 #6 了（送給 t31）",
        &words_only(6, &sc(6)),
        "記在任務 #7 了",
        "{\"id\":8,\"kind\":\"reply\",\"sent\":true,\"to\":[\"t31\"],\"asked\":null,\"auto_act\":null}",
        "記在任務 #1 了（送給 t31）",
        "1 met 1|ok",
        &format!("1 reviewed {sa}"),
        "2 met 1|fail",
        &format!("6 reviewed {}", sc(6)),
        "8 met 1|ok",
        &format!("8 reviewed {}", sc(8)),
        &format!("review\t{sa}\tok\t看過了，可以發\trvw"),
        &format!("review\t{}\tfail\t少了測試\trvw", sc(2)),
        &format!("review\t{}\tok\t看過了\trvw", sc(8)),
    ]
    .join("\n");
    t.check(
        "task say --pass <sha>: the one action waiting review:<sha> woken (met, reviewed), --fail: fail; 「<sha> 給過」, 「要改」 in the words alone, two shas, a question (可以合嗎？), kind hc: not a review, said how to say it (#150 action 41); no verdict word, kit's patrol (過了預計時間), notice: nothing; --json: no extra line",
        rv1 == rv0,
        &[&rv1],
    );

    // 「退一點，改好我就給過」, 「審過，退一點」 (#234), an answer about another version's 要改 (#1086: recorded as this one's): no verdict,
    // the reviewer told how to write one; 「要改 <sha>」, 「b870cff 給過」: each card's met line
    fresh(t, &rv);
    for i in 1..=5 {
        let i = i.to_string();
        as_(t, "KIT_TAB", "t31", &["task", "new", &format!("審 {i}")]);
        let w = if i == "3" { format!("review:b870cff012345678{}", "0".repeat(24)) } else if i == "5" { format!("review:{}", sc(5)) } else { format!("review:{sa}") };
        as_(t, "KIT_TAB", "t31", &["task", "act", &i, "等審查", "--wait", &w]);
    }
    let nr: Vec<String> = [("1", "abcdef1234567890 退一點，改好我就給過"), ("2", "abcdef1234567890 審過，退一點"), ("4", "回 t25：舊的要改（56df9370）我不改口，那版真的有問題，已經取代。行動 #1 現在等的是 review:abcdef1234567890")]
        .iter()
        .map(|(i, x)| as_(t, "KIT_TAB", "t32", &["task", "say", i, x]).text().to_string())
        .collect();
    as_(t, "KIT_TAB", "t32", &["task", "say", "5", "少了測試", "--fail", &sc(5)]);
    as_(t, "KIT_TAB", "t32", &["task", "say", "3", "看過了", "--pass", &format!("b870cff012345678{}", "0".repeat(24))]);
    let td = rv.join("conf/notes/tasks");
    let rb1 = (1..=5).flat_map(|i| met(&td.join(format!("{i}.tsv")), i, "")).collect::<Vec<_>>().join("\n");
    t.check(
        "review verdict: 「退一點，改好我就給過」, 「審過，退一點」 and an answer about another version's 要改: none (#1086); --pass ok, --fail fail (#234)",
        rb1 == "3 1|ok\n5 1|fail" && !nr.iter().any(|x| x.contains("記下審查")),
        &[&rb1, &nr.join("\n")],
    );

    // #152 (kit-rs): with office.conf reviewer= set, only a reviewer's verdict counts: reviewer=, reviewer.backup=, a cell given 「審…」
    // here; not the one whose action waits for that review (even the backup: its author passing on 「t6 給過」), not anyone else
    fresh(t, &rv);
    t.w(&rv.join("conf/office.conf"), "reviewer=t6\nreviewer.backup=t3\n");
    for (i, w) in [("1", sc(1)), ("2", sc(2))] {
        as_(t, "KIT_TAB", "t3", &["task", "new", &format!("PR {i}")]);
        as_(t, "KIT_TAB", "t3", &["task", "act", i, "送審", "--wait", &format!("review:{w}")]);
    }
    let both = |t: &mut Ctx, tab: &str, a: &[&str]| {
        t.env("KIT_TAB", tab);
        let o = t.kit(a);
        t.unenv("KIT_TAB");
        o.text().to_string()
    };
    let mut rr: Vec<String> = Vec::new();
    rr.push(both(t, "t3", &["task", "say", "1", "t6 說給過，新頭", "--pass", &sa]));
    both(t, "t5", &["task", "say", "1", "看過", "--pass", &sa]);
    both(t, "t3", &["task", "act", "1", "審 abcdef1234567890", "--agent", "t4"]);
    // (#492 part 0, t1h/t10v) bound as reviewer and given 「審…」: still not a reviewer (a role is for sending, not approving)
    both(t, "t4", &["tab", "bind", "reviewer"]);
    rr.push(both(t, "t4", &["task", "say", "1", "看過", "--pass", &sa]));
    rr.push(both(t, "t6", &["task", "say", "1", "看過", "--pass", &sa]));
    rr.push(both(t, "t6", &["task", "say", "2", "少測試", "--fail", &sc(2)]));
    let td = rv.join("conf/notes/tasks");
    for i in 1..=2 {
        rr.extend(met(&td.join(format!("{i}.tsv")), i, ""));
    }
    let rr = rr.join("\n");
    let ml: Vec<&str> = rr.lines().filter(|l| l.starts_with("1 ") || l.starts_with("2 ")).collect();
    t.check(
        "reviewer= set: the author's 「t6 給過」 (it the backup too) and another cell's: not a verdict, said why; a cell bound as reviewer and given 「審…」 here: not either (#492); the reviewer: woken (#152)",
        rr.lines().filter(|l| l.starts_with("沒記成審查：t3 自己的行動在等這個審查")).count() == 1
            && rr.lines().any(|l| l.starts_with("沒記成審查：t4") && l.contains("不是審查的格") && l.contains("綁成 reviewer 都不算")) && ml.join("\n") == "1 1|ok\n2 1|fail" && rr.lines().any(|l| l == "記下審查：abcdef12 給過 → 叫醒 t3（行動 1）"),
        &[&rr],
    );
    // (#385, t10v) reviewer= another machine's tab: a tab here with the same name after the / is not it (its 要改 not recorded)
    let rf = rv.with_file_name("rv-far");
    fresh(t, &rf);
    t.w(&rf.join("conf/office.conf"), "reviewer=far/t6\n");
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR far"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "送審", "--wait", &format!("review:{sa}")]);
    let fo = both(t, "t6", &["task", "say", "1", "再看一次", "--fail", &sa]);
    let fm = met(&rf.join("conf/notes/tasks/1.tsv"), 1, "").join("\n");
    t.cd(rv.join("w"));
    t.env("AGENTKIT_CONFIG", rv.join("conf"));
    t.check("reviewer=far/t6: this machine's t6 is not it, its 要改 not recorded, said why (#385)", fo.contains("沒記成審查：t6 不是審查的格") && fm.is_empty(), &[&fo, &fm]);

    // (#377 痛點 8) the reviewer's line not taken: which check it missed
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR 3"]);
    // (#150-31: kit takes only the whole sha now; a wait on 10 letters is a card an older kit wrote)
    as_(t, "KIT_TAB", "t3", &["task", "act", "3", "送審"]);
    let c3 = rv.join("conf/notes/tasks/3.tsv");
    t.w(&c3, std::fs::read_to_string(&c3).unwrap() + &format!("{}\twait\t\tt3\treview:fedcba9876\t1|\n", now()));
    let (n1, n2) = (both(t, "t6", &["task", "say", "3", "1234567 給過"]), both(t, "t6", &["task", "say", "3", "fedcba98 可以合嗎"]));
    t.check(
        "a reviewer's line not taken as a review (#377): the sha not one waited for (#275: which is which, how to send it again) / a question: said which, how to write it",
        n1.lines().any(|l| l == "沒記成審查：給過的 1234567 對不上卡上在等審的 sha（行動 #1 等 fedcba98）。審的是 fedcba98：看過再說 kit task say 3 \"…\" --pass <完整 sha>（要改用 --fail）；要審的其實是 1234567：送審的格重送（kit task act 3 1 --wait review:<1234567 的完整 sha>）")
            && n2.lines().any(|l| l == words_only(3, "<完整 sha>")),
        &[&n1, &n2],
    );

    // (#880) words that say they are no pass, and a 給過 not beside the sha: not recorded, said why
    let nv: Vec<String> = ["setup 928（fedcba98）：我只給意見，不算核准。自己提的不能自己給過，請 t1h 看", "fedcba98 給過這句不是核准", "fedcba98 看過了，可以合"].iter().map(|x| both(t, "t6", &["task", "say", "3", x])).collect();
    let mv = met(&rv.join("conf/notes/tasks/3.tsv"), 1, "");
    t.check(
        "「不算核准」「不是核准」 : no pass; 可以 away from the sha: told how to say one (#880)",
        !nv[..2].iter().any(|x| x.contains("記下審查")) && nv[2].lines().any(|l| l == words_only(3, "<完整 sha>")) && mv.is_empty(),
        &[&nv.join("\n"), &mv.join("\n")],
    );
    let ot = both(t, "t6", &["task", "say", "3", "t1h 給過 fedcba98，可以推了"]);
    let mo = met(&rv.join("conf/notes/tasks/3.tsv"), 1, "");
    t.check("a reviewer telling of another cell's 給過: not its own pass (#880)", ot.lines().any(|l| l == words_only(3, "<完整 sha>")) && mo.is_empty(), &[&ot, &mo.join("\n")]);
    // (#297-323) 給過 said of another sha, the waited one only named in passing: not recorded for it
    let n3 = both(t, "t6", &["task", "say", "3", "core 1234567 給過（fedcba98 是別的，不是 core）"]);
    let m3 = met(&rv.join("conf/notes/tasks/3.tsv"), 1, "").join("\n");
    t.check(
        "「<other sha> 給過」 naming the waited sha in passing: not its pass, said which is which (#297-323)",
        n3.lines().any(|l| l.starts_with("沒記成審查：給過的 1234567 對不上卡上在等審的 sha（行動 #1 等 fedcba98）")) && m3.is_empty(),
        &[&n3, &m3],
    );
    // (#297-323, t10v) the same with punctuation between: 「1234567：給過」「1234567（core）給過」「1234567、給過」, still not K's
    let n4: Vec<String> = ["core 1234567：給過。fedcba98 另外審", "1234567（core）給過，fedcba98 另外審", "1234567、給過；fedcba98 另外審"]
        .iter()
        .map(|x| both(t, "t6", &["task", "say", "3", x]))
        .collect();
    let m4 = met(&rv.join("conf/notes/tasks/3.tsv"), 1, "").join("\n");
    t.check(
        "a 給過 not written 「<sha> 給過」 with another sha in the words: not the waited sha's (#297-323)",
        n4.iter().all(|n| n.lines().any(|l| l.starts_with("沒記成審查："))) && m4.is_empty(),
        &[&n4.join("\n"), &m4],
    );
    // (#150-29) say --pass|--fail <whole sha>: the review in so many words, whatever the text says; a short sha: usage; the same
    // whole sha waited for only (t10v: 8 of 40 are found for another commit in minutes); a short wait: told to wait on the whole
    let full = format!("fedcba9876{}", "0".repeat(30));
    let other = "1234567a".repeat(5);
    let n5 = [
        both(t, "t6", &["task", "say", "3", "看過了", "--pass", "fedcba98"]),
        both(t, "t6", &["task", "say", "3", "看過了", "--pass", &full]),
    ];
    as_(t, "KIT_TAB", "t3", &["task", "act", "3", "送審 2", "--wait", &format!("review:{full}")]);
    let n6 = [
        both(t, "t6", &["task", "say", "3", "看過了", "--pass", &other]),
        both(t, "t6", &["task", "say", "3", "例如「fedcba98 要改」這種句子以後不讀了", "--pass", &full.to_uppercase()]),
    ];
    let m5 = met(&rv.join("conf/notes/tasks/3.tsv"), 1, "").join("\n");
    t.check(
        "say --pass <whole sha>: kept as that sha's pass whatever the words say; short, another or a wait on a short sha refused (#150-29)",
        n5[0].contains("--pass 只給一次，接完整的 sha")
            && n5[1].lines().any(|l| l.starts_with("沒記成審查：卡上等的是短的 review:fedcba9876"))
            && n6[0].lines().any(|l| l.starts_with("沒記成審查：1234567a… 不是卡上在等審的 sha"))
            && n6[1].lines().any(|l| l.starts_with("記下審查：fedcba98 給過"))
            && !m5.is_empty(),
        &[&n5[0], &n5[1], &n6[0], &n6[1], &m5],
    );

    // (#150-31 ④, t10v on 8d21ec0) --pass with --kind notice, note, hc or in the patrol's words: usage, nothing kept
    let n7: Vec<String> = [&["--kind", "notice"][..], &["--kind", "note"], &["--kind", "hc", "--to", "t6"], &[]]
        .iter()
        .map(|k| {
            let tx = if k.is_empty() { "巡邏：等 review 過了預計時間" } else { "看過了" };
            both(t, "t6", &[&["task", "say", "3", tx, "--pass", &full][..], k].concat())
        })
        .collect();
    let m7 = met(&rv.join("conf/notes/tasks/3.tsv"), 1, "").join("\n");
    t.check(
        "say --pass with --kind notice/note/hc or the patrol's 巡邏： refused as usage, nothing met (#150-31)",
        n7.iter().all(|o| o.contains("--pass／--fail 只用在審查的格自己說的一句")) && m7 == m5,
        &[&n7.join("\n"), &m7],
    );

    // (#150-31, t10v, t1h) a review waited for by its whole sha only (8 of 40 are made to collide in minutes): --wait review:<7-39>
    // refused; a short sha's event does not meet a whole-sha wait; an older kit's short wait (review:1234567 on the card) is met by
    // an event of a whole sha that starts with it, not by one that does not
    // (kit as t3: its exit code, then its words)
    let k3 = |t: &mut Ctx, a: &[&str]| {
        t.env("KIT_TAB", "t3");
        let o = t.kit(a);
        t.unenv("KIT_TAB");
        format!("{} {}", o.rc, o.text())
    };
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR 4"]);
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR 5"]);
    let ws = "2468ace0".repeat(5);
    let us: Vec<String> = [7, 8, 39].iter().map(|&n| k3(t, &["task", "act", "4", "送審", "--wait", &format!("review:{}", &ws[..n])])).collect();
    as_(t, "KIT_TAB", "t3", &["task", "act", "4", "送審", "--wait", &format!("review:{ws}")]);
    let c4 = rv.join("conf/notes/tasks/4.tsv");
    let g8 = both(t, "t6", &["task", "say", "4", &format!("{} 給過", &ws[..8])]);
    both(t, "t6", &["event", "review", &ws[..8], "ok"]);
    let s4 = met(&c4, 4, "").join("\n");
    both(t, "t6", &["event", "review", &ws, "ok"]);
    let w4 = met(&c4, 4, "").join("\n");
    as_(t, "KIT_TAB", "t3", &["task", "act", "5", "送審"]);
    let c5 = rv.join("conf/notes/tasks/5.tsv");
    t.w(&c5, std::fs::read_to_string(&c5).unwrap() + &format!("{}\twait\t\tt3\treview:1234567\t1|\n", now()));
    both(t, "t6", &["event", "review", &format!("1234568{}", "b".repeat(33)), "ok"]);
    let o5 = met(&c5, 5, "").join("\n");
    both(t, "t6", &["event", "review", &format!("1234567{}", "b".repeat(33)), "ok"]);
    let m5 = met(&c5, 5, "").join("\n");
    t.check(
        "--wait review:<7, 8 or 39 hex>: usage, the whole sha asked for (#150-31)",
        us.iter().all(|u| u.starts_with("1 ") && u.contains("完整的 sha")) && file_lines(&c4).iter().filter(|l| l.split('\t').nth(1) == Some("wait")).count() == 1,
        &[&us.join("\n")],
    );
    t.check(
        "a whole-sha review wait: 「<8 of it> 給過」 not a review, --pass of the whole asked for (#150-38); a short sha's kit event review not met, the whole sha's met (#150-31)",
        g8.lines().any(|l| l == format!("沒記成審查：{} 是行動 #1 等審的commit sha 開頭，但完整 sha 要整串：kit task say 4 \"…\" --pass {ws}（要改用 --fail）", &ws[..8])) && s4.is_empty() && w4 == "4 1|ok",
        &[&g8, &s4, &w4],
    );
    t.check("an older kit's short review wait (review:1234567): met by a whole sha starting with it, not by another (#150-31)", o5.is_empty() && m5 == "5 1|ok", &[&o5, &m5]);
    // (#693) nothing waits for K, but an open 「審 <K>」 is given to the reviewer: its --pass recorded, a wait set after it met at once;
    // given to another cell: not
    let k2 = "abcdef12".repeat(5);
    as_(t, "KIT_TAB", "t3", &["task", "act", "5", &format!("審 {} 的改動", &k2[..12]), "--agent", "t4"]);
    let x0 = both(t, "t6", &["task", "say", "5", "看過了", "--pass", &k2]);
    // (t1h on 32778a21) the reviewer writing 「審 <K>」 to itself (an author on the list): not recorded
    let xs = both(t, "t6", &["task", "act", "5", &format!("審 {} 我自己的", &k2[..12]), "--agent", "t6"]);
    let xs2 = both(t, "t6", &["task", "say", "5", "看過了", "--pass", &k2]);
    // its own 「審 <K>」 still open would stop another cell asking it (review_twice): dropped first
    let xd = both(t, "t6", &["task", "act", "5", "3", "drop", "--why", "自己寫的不算"]);
    let xa = as_(t, "KIT_TAB", "t3", &["task", "act", "5", &format!("審 {} 的改動", &k2[..12]), "--agent", "t6"]).text().to_string();
    let x1 = both(t, "t6", &["task", "say", "5", "看過了", "--pass", &k2]);
    let x2 = k3(t, &["task", "act", "5", "送審後接著做", "--wait", &format!("review:{k2}")]);
    // (t10v on 018690fb) a 「審 <K>」 written outside any tab (no writer named): not another cell's
    let k4 = "fedcba98".repeat(5);
    let xe = t.kit_out(&["task", "act", "5", &format!("審 {} 沒寫是誰", &k4[..12]), "--agent", "t6"]).text().to_string();
    let xe2 = both(t, "t6", &["task", "say", "5", "看過了", "--pass", &k4]);
    t.check(
        "--pass K with no wait for it: recorded when a 「審 <K>」 here is given to that reviewer by another cell, a later wait met at once; given to another, or written by the reviewer itself: not (#693)",
        x0.lines().any(|l| l.starts_with("沒記成審查：abcdef12… 不是卡上在等審的 sha（在等的：沒有）。話照樣記在卡上"))
            && xs.contains("記下行動")
            && xs2.lines().any(|l| l.starts_with("沒記成審查：abcdef12… 不是卡上在等審的 sha"))
            && x1.lines().any(|l| l == format!("記下審查：abcdef12 給過（卡上還沒有行動在等它：送審的格之後掛 --wait review:{k2} 會直接算到）"))
            && x2.starts_with("0 ")
            && x2.contains("不用等，現在就做")
            && xe.contains("記下行動")
            && xe2.lines().any(|l| l.starts_with("沒記成審查：fedcba98… 不是卡上在等審的 sha")),
        &[&x0, &xs, &xs2, &xd, &xa, &x1, &x2, &xe, &xe2],
    );

    // (#693) the 「審 <K>」 marked done first, then --pass: recorded; one the reviewer wrote itself, done: not
    let num = |o: &str| o.split("行動 #").nth(1).map(|x| x.chars().take_while(char::is_ascii_digit).collect::<String>()).unwrap_or_default();
    let (k5, k6b, k7) = ("a1b2c3d4".repeat(5), "d4c3b2a1".repeat(5), "0a1b2c3d".repeat(5));
    let a1 = num(as_(t, "KIT_TAB", "t3", &["task", "act", "5", &format!("審 {k5}"), "--agent", "t6"]).text());
    let z1 = both(t, "t6", &["task", "act", "5", &a1, "done", "--proof", "看過了 #5"]);
    let y1 = both(t, "t6", &["task", "say", "5", "看過了", "--pass", &k5]);
    let a2 = num(&both(t, "t6", &["task", "act", "5", &format!("審 {k6b}"), "--agent", "t6"]));
    both(t, "t6", &["task", "act", "5", &a2, "done", "--proof", "看過了 #5"]);
    let y2 = both(t, "t6", &["task", "say", "5", "看過了", "--pass", &k6b]);
    // another cell's 「審 <K>」, or one that asks for no review, marked done by the reviewer: neither
    let (k8, k9) = ("5e6f7a8b".repeat(5), "8b7a6f5e".repeat(5));
    let b1 = num(as_(t, "KIT_TAB", "t3", &["task", "act", "5", &format!("審 {k8}"), "--agent", "t4"]).text());
    let b2 = both(t, "t6", &["task", "act", "5", &b1, "done", "--proof", "看過了 #5"]);
    let b3 = both(t, "t6", &["task", "say", "5", "看過了", "--pass", &k8]);
    let b4 = num(as_(t, "KIT_TAB", "t3", &["task", "act", "5", &format!("把 {k9} 推上主線"), "--agent", "t6"]).text());
    let b5 = both(t, "t6", &["task", "act", "5", &b4, "done", "--proof", "推了 #5"]);
    let b6 = both(t, "t6", &["task", "say", "5", "看過了", "--pass", &k9]);
    // 要改, then done: what waits for that action is told it is no pass
    let a3 = num(as_(t, "KIT_TAB", "t3", &["task", "act", "5", &format!("審 {k7}"), "--agent", "t6"]).text());
    as_(t, "KIT_TAB", "t3", &["task", "act", "5", "審過就裝", "--agent", "t3", "--wait", &format!("act:#{a3}")]);
    let y3 = both(t, "t6", &["task", "say", "5", "有一處要改", "--fail", &k7]);
    both(t, "t6", &["task", "act", "5", &a3, "done", "--proof", "看過了 #5"]);
    let y4 = as_(t, "KIT_TAB", "t3", &["task", "show", "5"]).text().to_string();
    let y5 = as_(t, "KIT_TAB", "t3", &["task", "stopcheck"]).text().to_string();
    t.check(
        "「審 <K>」 done and then --pass: recorded, not one the reviewer wrote itself, nor another cell's, nor one that asks for no review; 要改 and then done: the one waiting reads that it is not a pass (#693)",
        y1.lines().any(|l| l.starts_with("記下審查：a1b2c3d4 給過"))
            && y2.lines().any(|l| l.starts_with("沒記成審查：d4c3b2a1… 不是卡上在等審的 sha"))
            && b2.contains("做完了")
            && b3.lines().any(|l| l.starts_with("沒記成審查：5e6f7a8b… 不是卡上在等審的 sha"))
            && b5.contains("做完了")
            && b6.lines().any(|l| l.starts_with("沒記成審查：8b7a6f5e… 不是卡上在等審的 sha"))
            && y4.contains(&format!("等 #5 行動 {a3} 做完（到了：done，但審查是要改）"))
            && y5.contains("審完了，但結果是要改（0a1b2c3d），不是給過。#5 行動 #"),
        &[&a1, &z1, &y1, &a2, &y2, &a3, &y3, &y4, &y5, &b2, &b3, &b5, &b6],
    );

    // (#150-31 ②, t10v) say --pass|--fail K --record FILE: the record's first line 「給過 K」 (--fail 「要改 K」), K whole, checked
    // before anything is kept, the record then on the card as its page; a wrong first line, no file, no --pass, two --record: nothing
    let wr = "13579bdf".repeat(5);
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR 6"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "6", "送審", "--wait", &format!("review:{wr}")]);
    let rec = |n: &str, l: &str| {
        let f = rv.join(n);
        std::fs::write(&f, format!("{l}\n審查紀錄的內文\n")).unwrap();
        f.display().to_string()
    };
    let (rok, rlong, roth) = (rec("rec-ok.txt", &format!("給過 {wr}")), rec("rec-long.txt", &format!("給過 {wr}a")), rec("rec-oth.txt", &format!("給過 {other}")));
    let rno = rv.join("rec-none.txt").display().to_string();
    let rword = rec("rec-word.txt", &format!("給過 {wr}了")); // (t10v a2803e5 ③: after K a space, 「（」 or the end, as setup-install)
    let k6 = |t: &mut Ctx, a: &[&str]| {
        t.env("KIT_TAB", "t6");
        let o = t.kit(a);
        t.unenv("KIT_TAB");
        format!("{} {}", o.rc, o.text())
    };
    let c6 = rv.join("conf/notes/tasks/6.tsv");
    let bad = [
        k6(t, &["task", "say", "6", "看過了", "--pass", &wr, "--record", &rlong]),
        k6(t, &["task", "say", "6", "看過了", "--pass", &wr, "--record", &roth]),
        k6(t, &["task", "say", "6", "看過了", "--fail", &wr, "--record", &rok]),
        k6(t, &["task", "say", "6", "看過了", "--pass", &wr, "--record", &rno]),
        k6(t, &["task", "say", "6", "看過了", "--record", &rok]),
        k6(t, &["task", "say", "6", "看過了", "--pass", &wr, "--record", &rok, "--record", &rlong]),
        k6(t, &["task", "say", "6", "看過了", "--pass", &wr, "--record", &rword]),
        k6(t, &["task", "say", "6", "看過了", "--pass", &wr, "--record", "zz9:~/reviewer/x.txt"]),
    ];
    let (m6a, s6a) = (met(&c6, 6, "").join("\n"), file_lines(&c6).iter().filter(|l| l.contains("看過了")).count());
    let want = [
        format!("1 kit: 審查紀錄 {rlong} 的第一行不是「給過 {wr}」開頭（是：給過 {wr}a）：紀錄寫好再說；沒記"),
        format!("1 kit: 審查紀錄 {roth} 的第一行不是「給過 {wr}」開頭（是：給過 {other}）：紀錄寫好再說；沒記"),
        format!("1 kit: 審查紀錄 {rok} 的第一行不是「要改 {wr}」開頭（是：給過 {wr}）：紀錄寫好再說；沒記"),
        format!("1 kit: 讀不到審查紀錄：{rno}（這台的檔，或 機器:/完整路徑）；沒記"),
        "1 kit: --record 要跟 --pass 或 --fail <完整 sha> 一起用：核紀錄第一行是不是那句".to_string(),
        format!("1 kit: --record 只給一次，接審查紀錄的檔（別台的寫 機器:/路徑）：{rlong}"),
        format!("1 kit: 審查紀錄 {rword} 的第一行不是「給過 {wr}」開頭（是：給過 {wr}了）：紀錄寫好再說；沒記"),
        "1 kit: 審查紀錄 zz9:~/reviewer/x.txt 在別台：寫完整路徑（zz9:/home/…/檔），~ 在那台不知道是誰的家；沒記".to_string(),
    ];
    t.check(
        "say --record: a first line with more hex or a word after K, another sha, 給過 for --fail, another machine's ~: usage; no file: not found; without --pass, twice: usage; nothing kept, nothing met (#150-31 ②)",
        bad.iter().zip(&want).all(|(o, w)| o.trim_end() == w) && m6a.is_empty() && s6a == 0,
        &[&bad.join("\n"), &m6a],
    );
    let g6 = k6(t, &["task", "say", "6", "看過了，紀錄在檔裡", "--pass", &wr, "--record", &rok]);
    let m6 = met(&c6, 6, "").join("\n");
    t.check(
        "say --pass K --record FILE whose first line is 「給過 K」: the review kept (met), the record a page on the card (#150-31 ②)",
        g6.starts_with("0 ") && g6.contains("記下審查：13579bdf 給過") && m6 == "6 1|ok"
            && file_lines(&c6).iter().any(|l| l.split('\t').nth(1) == Some("reply") && l.contains("看過了，紀錄在檔裡"))
            && file_lines(&c6).iter().any(|l| l.split('\t').nth(1) == Some("page") && l.contains(&rok)),
        &[&g6, &m6, &t.read(&c6)],
    );

    // (t1h e55cae3) this machine's name before the path: read here, the page the path itself
    let oc = rv.join("conf/office.conf");
    let o0 = t.read(&oc);
    t.w(&oc, &format!("{o0}machine=m1\n"));
    let g6b = k6(t, &["task", "say", "6", "再看一次", "--pass", &wr, "--record", &format!("m1:{rok}")]);
    t.w(&oc, &o0);
    let pages = file_lines(&c6).iter().filter(|l| l.split('\t').nth(1) == Some("page") && l.contains(&rok) && !l.contains("m1:")).count();
    t.check("say --record m1:FILE on m1: this machine's file, its page the path without m1: (t1h e55cae3)", g6b.starts_with("0 ") && pages == 2, &[&g6b, &t.read(&c6)]);

    // (#150-38) the reviewer's own 審 done --proof "<8 of a whole sha waited for> 給過": done, told it is too short, nothing met
    let wq = "97531fdb".repeat(5);
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR 7"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "7", "送審", "--wait", &format!("review:{wq}")]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "7", &format!("審 {wq}"), "--agent", "t6"]);
    let d7 = k6(t, &["task", "act", "7", "2", "done", "--proof", &format!("{} 給過", &wq[..8])]);
    let c7 = rv.join("conf/notes/tasks/7.tsv");
    as_(t, "KIT_TAB", "t3", &["task", "act", "7", &format!("再審 {wq}"), "--agent", "t6"]);
    let e7 = k6(t, &["task", "act", "7", "3", "done", "--proof", &format!("{wq} 給過")]);
    let m7d = met(&c7, 7, "").join("\n");
    t.check(
        "act K done --proof \"<whole sha> 給過\": done, not a review, --pass told (#150 action 41)",
        e7.starts_with("0 ") && e7.lines().any(|l| l == format!("  （{}）", words_only(7, &wq))) && m7d.is_empty(),
        &[&e7, &m7d],
    );
    t.check(
        "act K done --proof \"<8 of a whole commit sha> 給過\" by its reviewer: done, how to say it told, no review met (#150-38)",
        d7.starts_with("0 ")
            // (its words are not all said back: the first of them, and where the rest is)
            && d7.lines().any(|l| l == "任務 #7 的行動 #2 做完了：審 97531fdb97531fdb97…（kit task show 7 --act 2）")
            && d7.lines().any(|l| l == format!("  （沒記成審查：{} 是行動 #1 等審的commit sha 開頭，但完整 sha 要整串：kit task say 7 \"…\" --pass {wq}（要改用 --fail））", &wq[..8]))
            && m7d.is_empty()
            && file_lines(&c7).iter().any(|l| l.split('\t').nth(1) == Some("actdone")),
        &[&d7, &t.read(&c7)],
    );

    // #385: office.conf approvers= (who may approve what): a pass counts only from a cell listed for the card's channel (a file's
    // sha256: setup), not from its author's role, not over another listed cell's 要改; a channel nobody is listed for: as before
    fresh(t, &rv);
    let list = rv.join("conf/approvers.txt");
    t.w(&list, "# who role what\nm1/t6 reviewer setup,herdr\nm1/t7 security setup,herdr\nm1/t8 reviewer qt-app\nm1/t9 reviewer herdr\nm1/t5 server-root herdr\n");
    t.w(&rv.join("conf/office.conf"), &format!("machine=m1\nreviewer=t6\napprovers={}\nchannel.herdr.agents=t3\nchannel.qt-app.agents=t3\nchannel.jay.agents=t3\n", list.display()));
    let file = "ab".repeat(32);
    for (i, (ch, w, by)) in [("herdr", &sc(1), "t3"), ("herdr", &sc(2), "t9"), ("herdr", &file, "t3"), ("jay", &sc(4), "t3"), ("herdr", &sc(5), "t3")].into_iter().enumerate() {
        let i = (i + 1).to_string();
        as_(t, "KIT_TAB", by, &["task", "new", &format!("單 {i}"), "--channel", ch]);
        as_(t, "KIT_TAB", by, &["task", "act", &i, "送審", "--wait", &format!("review:{w}")]);
        for c in ["t4", "t7", "t8", "t5"] {
            as_(t, "KIT_TAB", by, &["task", "act", &i, if c == "t5" { "審（要 root：試它給過算不算）" } else { "審" }, "--agent", c]);
        }
    }
    let mut ap: Vec<String> = Vec::new();
    for (c, i, x) in [
        ("t4", "1", &sc(1)),
        ("t8", "1", &sc(1)),
        ("t6", "2", &sc(2)),
        ("t5", "2", &sc(2)),
        ("t8", "3", &file),
        ("t9", "3", &file),
        ("t4", "4", &sc(4)),
    ] {
        ap.push(both(t, c, &["task", "say", i, "看過", "--pass", x]));
    }
    ap.push(both(t, "t7", &["task", "say", "1", "少一個測試", "--fail", &sc(1)]));
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "1", "--wait", &format!("review:bbbbbb1234{}", "0".repeat(30))]);
    for c in ["t6", "t7"] {
        ap.push(both(t, c, &["task", "say", "1", "看過", "--pass", &format!("bbbbbb1234{}", "0".repeat(30))]));
    }
    // the list's reviewer for the card's channel, with no 審 action given to it and not office.conf's reviewer=: counts
    as_(t, "KIT_TAB", "t3", &["task", "new", "單 6", "--channel", "qt-app"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "6", "送審", "--wait", &format!("review:dddddd1234{}", "0".repeat(30))]);
    ap.push(both(t, "t8", &["task", "say", "6", "看過", "--pass", &format!("dddddd1234{}", "0".repeat(30))]));
    // (#492 行動 126) 「審…」 given by address to a reviewer the list doesn't have for the card's channel: said, with the one it has
    let (w9, w8) = (k3(t, &["task", "act", "6", "審 dddddd1234", "--agent", "t9"]), k3(t, &["task", "act", "6", "重審 dddddd5678", "--agent", "t8"]));
    // (#693) not sent unless meant so: half of those were (its reading only)
    let wy = k3(t, &["task", "act", "6", "審 dddddd1234 的核心那段", "--agent", "t9", "--why", "那段是它寫的"]);
    let wo = k3(t, &["task", "act", "6", "審 dddddd9012，只要意見", "--agent", "t9"]);
    t.check(
        "a review sent by address to the other channel's reviewer: not sent, said which one approves this card's channel; --why, or 意見 asked only: sent (#492 行動 126, #693)",
        w9.contains("t9 不核准 #qt-app 的卡（核准清單），它說給過也不算，沒有派。要核准：--agent t8。") && !w9.contains("記下行動") && w8.contains("記下行動") && wy.contains("記下行動") && wo.contains("記下行動"),
        &[&w9, &w8, &wy, &wo],
    );
    // (#492: #480 act 45) 「要審：…」 given the reviewer with --wait review: a review asked, as 「審…」: the wait dropped, its verdict taken
    let we = format!("review:eeeeee1234{}", "0".repeat(30));
    as_(t, "KIT_TAB", "t3", &["task", "new", "單 7", "--channel", "qt-app"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "7", "送審", "--wait", &we]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "7", "要審：eeeeee1234 這份", "--agent", "t8", "--wait", &we]);
    ap.push(both(t, "t8", &["task", "say", "7", "少一個測試", "--fail", &we[7..]]));
    // (#583) 「看 PR … <sha>」 to the reviewer (not 審…) with --wait review:, or the wait put on it after: not kept (its own verdict)
    let wf = format!("review:ffffff1234{}", "0".repeat(30));
    as_(t, "KIT_TAB", "t3", &["task", "new", "單 8", "--channel", "qt-app"]);
    let (v1, v2) = (k3(t, &["task", "act", "8", "看 PR 5959 ffffff1234", "--agent", "t8", "--wait", &wf]), k3(t, &["task", "act", "8", "再看一次 ffffff1234", "--agent", "t8"]));
    let v3 = k3(t, &["task", "act", "8", "2", "--wait", &wf]);
    let s8 = k3(t, &["task", "show", "8"]);
    // given over: the action as given now counts (t8's to t3: its wait kept; t3's to t8: not)
    as_(t, "KIT_TAB", "t3", &["task", "act", "8", "收這張", "--agent", "t3"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "8", "2", "--agent", "t3"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "8", "3", "--agent", "t8"]);
    let (v4, v5) = (k3(t, &["task", "act", "8", "2", "--wait", &wf]), k3(t, &["task", "act", "8", "3", "--wait", &wf]));
    t.check(
        "an action for a reviewer (any words, as given now) waiting for review:<sha>, made so or the wait put on after: not kept, refused with why; one given over to its sender: kept (#583)",
        v1.contains("不用等 review:") && v1.contains("記下行動") && v2.contains("記下行動")
            && v3.starts_with("1 ") && v3.contains("行動 #2 是請 t8 審，不用等 review:") && !v3.contains("的行動 #2 等 ") && !s8.contains("等 review:")
            && v4.contains("的行動 #2 等 review:") && v5.starts_with("1 ") && v5.contains("行動 #3 是請 t8 審"),
        &[&v1, &v2, &v3, &s8, &v4, &v5],
    );
    // (#693, t7bb) its own action whose words start with 審 (審查小記修正): its wait for review: kept, made so or put on after
    let v6 = k3(t, &["task", "act", "8", "審查小記修正", "--agent", "t3", "--wait", &wf]);
    k3(t, &["task", "act", "8", "審查紀錄補一段", "--agent", "t3"]);
    let v7 = k3(t, &["task", "act", "8", "5", "--wait", &wf]);
    t.check(
        "a 審… action of the cell's own: its wait for review: kept (#693)",
        v6.starts_with("0 ") && v6.contains("記下行動 #4") && v6.contains("等 review:") && !v6.contains("不用等") && v7.starts_with("0 ") && v7.contains("的行動 #5 等 review:"),
        &[&v6, &v7],
    );
    // (#585 action 48) a setup's sha256 on a qt-app card (「setup 833」): only setup's reviewer counts, as setup-install; sent to the
    // channel's reviewer: said which; a line handing a review on (轉給) is no verdict, whatever else it says (沒退)
    let (fs, cm) = ("cd".repeat(32), format!("c9c9c91234{}", "0".repeat(30)));
    as_(t, "KIT_TAB", "t3", &["task", "new", "單 9", "--channel", "qt-app"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "9", "要 root：裝 setup 833", "--agent", "t5", "--wait", &format!("review:{fs}")]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "9", "送審", "--wait", &format!("review:{cm}")]);
    let u1 = k3(t, &["task", "act", "9", &format!("審 setup 833（sha256 {fs}）"), "--agent", "t8"]);
    // (#1485) named by its file only; a date or a page is no setup's file
    let (f9, g9) = ("ce".repeat(32), "cf".repeat(32));
    let u9 = k3(t, &["task", "act", "9", &format!("審（setup）1095-mac-backup.sh sha256 {f9}"), "--agent", "t8"]);
    let v9 = k3(t, &["task", "act", "9", &format!("審 patrol.sh（見 1095-預看.md、2026-12-31.sh）sha256 {g9}"), "--agent", "t8"]);
    // (#693) ~/ci/bin's scripts have a sha256 too: the channel's reviewer's, no setup
    let u0 = k3(t, &["task", "act", "9", &format!("審 ~/ci/bin/app-ci.new（setup 833 那支叫的，sha256 {fs}）"), "--agent", "t8"]);
    let u2 = both(t, "t8", &["task", "say", "9", &format!("{fs} 轉給你：setup 不歸我核，我看過沒退回什麼")]);
    let u3 = both(t, "t8", &["task", "say", "9", "c9c9c91234000000 轉給 t9 看：我沒退"]);
    let u6 = both(t, "t8", &["task", "say", "9", "看過", "--pass", &fs]);
    let u4 = both(t, "t6", &["task", "say", "9", "看過", "--pass", &fs]);
    let u5 = both(t, "t8", &["task", "say", "9", "看過", "--pass", &cm]);
    // (t2j, t10v on 0c62a46) --fail with 轉給 in its words is still a verdict
    let u8_ = as_(t, "KIT_TAB", "t3", &["task", "act", "9", "再送", "--wait", &format!("review:c9c9c95678{}", "0".repeat(30))]);
    let u7 = both(t, "t8", &["task", "say", "9", "少測試，轉給作者", "--fail", &format!("c9c9c95678{}", "0".repeat(30))]);
    t.check(
        "a setup's sha256 (setup 833) on a qt-app card: sent to qt-app's reviewer said to be setup's; its line not kept (給過 too), setup's reviewer's 給過 is; a 轉給 line no verdict unless --fail (#585)",
        u1.contains("t8 不核准 setup（核准清單），它說給過也不算，沒有派。要核准：--agent ") && !u1.contains("記下行動") && u0.contains("記下行動")
            && u9.contains("t8 不核准 setup") && !u9.contains("記下行動") && v9.contains("記下行動")
            && !u2.contains("記下審查") && !u3.contains("記下審查") && !u6.contains("記下審查")
            && u4.contains("記下審查：cdcdcdcd 給過") && u5.contains("記下審查：c9c9c912 給過") && u7.contains("記下審查：c9c9c956 要改"),
        &[&u1, &u2, &u3, &u6, &u4, &u5, &u8_, &u7, &u9, &v9],
    );
    // a root cell only gets what needs root (#385)
    let r = [k3(t, &["task", "act", "2", "看 log", "--agent", "t5"]), k3(t, &["task", "act", "2", "裝 setup 700", "--agent", "t5"]), k3(t, &["task", "act", "2", "4", "--agent", "t5"])];
    let no = "1 kit: t5 是 root 格，只接要 root 的事（裝 setup、放 ok/、approved/ 的放行檔）：這件不用 root 就給頻道裡管它的格；真的要 root，文字裡寫「要 root：為什麼」";
    t.check(
        "a root cell (server-root on the list) gets only what needs root: 裝 setup yes, 看 log no, given over no (#385)",
        r[0] == no && r[1].starts_with("0 任務 #2 記下行動 #6：裝 setup 700") && r[2] == no,
        &[&r.join("\n")],
    );
    // (#1362) An ended tab with the same role is no longer exempt from #385 on reassignment (#492).
    let m0 = k3(t, &["task", "act", "2", "看 R2 的設定", "--agent", "t11"]);
    t.w(&rv.join("conf").join("tabs").join("t11").join("tab.tsv"), "agent\tserver-root\ntool\tclaude\npid\t999999999\n");
    let m1 = k3(t, &["task", "act", "2", "7", "--agent", "t5"]);
    let m2 = k3(t, &["task", "act", "2", "4", "--agent", "t5"]);
    std::fs::remove_file(rv.join("conf").join("tabs").join("t11").join("tab.tsv")).unwrap();
    t.check(
        "a root cell only takes work requiring root even from an ended tab of that role (#1362)",
        m0.starts_with("0 任務 #2 記下行動 #7：看 R2 的設定") && m1 == no && m2 == no,
        &[&m0, &m1, &m2],
    );
    // (t10v on b88faa6b) a channel's reviewer's pass of a file's sha256: said it is not setup's; a commit's: nothing said
    let su = ap.iter().any(|o| o.contains("記下審查：abababab 給過") && o.contains("若這是 setup：還要 setup 的審查格在 ~/reviewer 給過")) && !ap.iter().any(|o| o.contains("若這是 setup") && !o.contains("abababab"));
    t.check("approvers= : herdr's reviewer passing a file's sha256: told setup still needs setup's reviewer in ~/reviewer (t10v)", su, &[&ap.join("\n")]);
    std::fs::remove_file(&list).unwrap();
    ap.push(both(t, "t6", &["task", "say", "5", "看過", "--pass", &sc(5)]));
    let ap: Vec<String> = ap.iter().flat_map(|o| o.lines()).filter(|l| l.contains("記成審查") || l.starts_with("記下審查")).map(str::to_string).collect();
    let want = [
        format!("沒記成審查：m1/t4 不在核准清單（{}）上", list.display()),
        "沒記成審查：m1/t8 在核准清單上只能核准 qt-app，這件是 herdr".into(),
        "沒記成審查：送審的 m1/t9 跟 m1/t6 是同一個角色（reviewer），要別的角色審".into(),
        format!("沒記成審查：m1/t5 不在核准清單（{}）上", list.display()),
        "沒記成審查：m1/t8 在核准清單上只能核准 qt-app，這件是 herdr 或 setup".into(),
        // (#492 action 68) a file's sha256 on a herdr card: herdr's reviewer too (a ~/ci/bin script, ci-first), not only setup's
        "記下審查：abababab 給過 → 叫醒 t3（行動 1）".into(),
        // (#492 part 0) a channel nobody is listed for (jay): a cell given 「審…」 there is not a reviewer either
        "沒記成審查：t4 不是審查的格（office.conf 的 reviewer=、reviewer.backup=，或核准名單上這個頻道的格；派到「審…」、綁成 reviewer 都不算）".into(),
        "記下審查：abcdef12 要改 → 叫醒 t3（行動 1）".into(),
        "沒記成審查：m1/t7 在行動 1 說過要改，還沒收掉：要它自己說給過".into(),
        "記下審查：bbbbbb12 給過 → 叫醒 t3（行動 1）".into(),
        "記下審查：dddddd12 給過 → 叫醒 t3（行動 1）".into(),
        "記下審查：eeeeee12 要改 → 叫醒 t3（行動 1）".into(),
        format!("沒記成審查：讀不到核准清單 {}，也沒有上次的副本：等讀得到再說一次 kit task say 5 \"…\" --pass {}（要改用 --fail）", list.display(), sc(5)),
    ];
    t.check("approvers= : who may approve what; not the author's role, not over another's 要改, never server-root (#385); not who a 審 is given to (#492)", ap == want, &[&ap.join("\n")]);

    // the list's old channel name (channel.X.to=) counts as the new one, as the routing reads it (t10v on 596a2b7)
    fresh(t, &rv);
    t.w(&list, "m1/t6 reviewer setup,herdr\nm1/t8 reviewer orderline\n");
    t.w(&rv.join("conf/office.conf"), &format!("machine=m1\napprovers={}\nchannel.qt-app.agents=t3\nchannel.jay.agents=t3\nchannel.orderline.to=qt-app\nchannel.setup.to=qt-app\n", list.display()));
    as_(t, "KIT_TAB", "t3", &["task", "new", "單 1", "--channel", "qt-app"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "送審", "--wait", &format!("review:{sa}")]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "審", "--agent", "t8"]);
    let mv = both(t, "t8", &["task", "say", "1", "看過", "--pass", &sa]);
    // setup is not a channel: channel.setup.to= moves nothing (t1h on f53a890)
    let fs = "cd".repeat(32);
    as_(t, "KIT_TAB", "t3", &["task", "new", "單 2", "--channel", "jay"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "2", "送審", "--wait", &format!("review:{fs}")]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "2", "審", "--agent", "t8"]);
    let su = both(t, "t8", &["task", "say", "2", "看過", "--pass", &fs]);
    t.check(
        "approvers= : a list line with the old channel name passes the new channel's card; setup is never moved (#385)",
        mv.lines().any(|l| l == "記下審查：abcdef12 給過 → 叫醒 t3（行動 1）") && su.lines().any(|l| l == "沒記成審查：m1/t8 在核准清單上只能核准 orderline，這件是 jay 或 setup"),
        &[&mv, &su],
    );

    // (#1150 action 35) a review said on a qt-app card by qt-app's reviewer, its words naming the herdr card #2: qt-app's card's only;
    // the herdr card's action set to wait for that sha after it: still waiting, until herdr's reviewer passes it; that pass said on
    // another herdr card counts for a wait set later
    fresh(t, &rv);
    t.w(&list, "m1/t6 reviewer herdr\nm1/t7 security herdr\nm1/t8 reviewer qt-app\n");
    t.w(&rv.join("conf/office.conf"), &format!("machine=m1\nreviewer=t6\napprovers={}\nchannel.herdr.agents=t3\nchannel.qt-app.agents=t3\n", list.display()));
    for (i, ch) in [("1", "qt-app"), ("2", "herdr"), ("3", "herdr"), ("4", "herdr")] {
        as_(t, "KIT_TAB", "t3", &["task", "new", &format!("單 {i}"), "--channel", ch]);
    }
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("審 {sa}"), "--agent", "t8"]);
    let c0 = both(t, "t8", &["task", "say", "1", "給過，正式站那次由 #2 行動 1 看", "--pass", &sa]);
    let card = |i: &str| std::fs::read_to_string(rv.join(format!("conf/notes/tasks/{i}.tsv"))).unwrap_or_default();
    let rec = |i: &str| card(i).lines().filter(|l| l.contains("\tset\t") && l.contains("\treviewed")).count();
    let (r1, r2) = (rec("1"), rec("2"));
    t.check(
        "approvers= : a review said on one card, its words naming another (#2): kept on the card it was said on, not on #2 (#1150)",
        c0.contains("記下審查：abcdef12 給過") && r1 == 1 && r2 == 0 && !card("2").contains("事件：review"),
        &[&c0, &card("1"), &card("2")],
    );
    let w1 = k3(t, &["task", "act", "2", "合併", "--agent", "t3", "--wait", &format!("review:{sa}")]);
    let (r2, m2) = (rec("2"), card("2").contains("\tmet\t"));
    let c1 = both(t, "t6", &["task", "say", "2", "看過", "--pass", &sa]);
    let w2 = k3(t, &["task", "act", "3", "合併", "--agent", "t3", "--wait", &format!("review:{sa}")]);
    t.check(
        "approvers= : a wait set after another channel's reviewer passed the sha: not met, said why; met by this channel's reviewer, and that pass counts for a later wait on another card of the channel (#1150)",
        w1.contains("不算這張卡的審查：m1/t8 在核准清單上只能核准 qt-app，這件是 herdr。照舊等") && !w1.contains("不用等") && r2 == 0 && !m2
            && c1.contains("記下審查：abcdef12 給過 → 叫醒 t3（行動 1）") && w2.contains("不用等，現在就做") && rec("3") == 1,
        &[&w1, &c1, &w2, &card("2"), &card("3")],
    );
    // the author's own tab, listed: its pass on another card is none for the card where it waits
    let sb = format!("bbbbbb1234{}", "0".repeat(30));
    as_(t, "KIT_TAB", "t3", &["task", "act", "3", &format!("審 {sb}"), "--agent", "t7"]);
    let c2 = both(t, "t7", &["task", "say", "3", "給過", "--pass", &sb]);
    let w3 = k3(t, &["task", "act", "4", "合併", "--agent", "t7", "--wait", &format!("review:{sb}")]);
    t.check("approvers= : one's own pass said on another card does not meet its own wait (#1150)", c2.contains("記下審查：bbbbbb12 給過") && w3.contains("不算這張卡的審查") && !w3.contains("不用等，現在就做"), &[&c2, &w3]);

    // (#1150 action 37) kit event review, kit task set reviewed typed: by the author, by another channel's reviewer: no review, no one
    // woken; by the channel's reviewer: as said on the card
    let sc = format!("cccccc1234{}", "0".repeat(30));
    as_(t, "KIT_TAB", "t3", &["task", "act", "4", "推出去", "--agent", "t3", "--wait", &format!("review:{sc}")]);
    let evs = || std::fs::read_to_string(rv.join("conf/notes/tasks/events.tsv")).unwrap_or_default().matches(&sc[..]).count();
    let (e1, e2) = (k3(t, &["event", "review", &sc, "ok"]), both(t, "t8", &["event", "review", &sc, "ok"]));
    let (e3, n3) = (k3(t, &["task", "set", "4", "reviewed", &sc]), evs());
    let got = card("4").matches("\tmet\t").count() + rec("4");
    // (action 41) neither ok nor fail, KIT_EVENT_CARD from outside: no way round the list; a CI green with --action: not an action whose
    // review has not come
    let e5 = both(t, "t3", &["event", "review", &sc, "passed"]);
    t.env("KIT_EVENT_CARD", "4");
    let e6 = both(t, "t3", &["event", "--note", "x", "review", &sc, "ok"]);
    t.unenv("KIT_EVENT_CARD");
    let k4 = card("4").lines().filter(|l| l.contains("\tact\t")).count().to_string();
    let e7 = both(t, "t3", &["event", "ci", &sc, "ok", "--task", "4", "--action", &k4]);
    t.check(
        "approvers= : kit event review takes ok or fail only, no KIT_EVENT_CARD from outside; an action waiting for its review is not done by a CI green (#1150)",
        e5.contains("審查的結果只能是 ok（給過）或 fail（要改）：passed") && e6.contains("沒記成審查，沒叫醒誰。") && e7.contains("記下事件：ci ") && rec("4") == 0 && !card("4").contains("\tmet\t") && !card("4").contains("\tactdone\t"),
        &[&e5, &e6, &e7, &card("4")],
    );
    let evs0 = evs();
    let e4 = both(t, "t6", &["event", "review", &sc, "ok"]);
    t.check(
        "approvers= : kit event review and task set reviewed typed by the author or another channel's reviewer: refused with why, nothing kept, no one woken; by the channel's reviewer: counts (#1150)",
        e1.starts_with("1 ") && e1.contains("沒記成審查，沒叫醒誰。任務 #4：m1/t3 不在核准清單") && e2.contains("任務 #4：m1/t8 在核准清單上只能核准 qt-app，這件是 herdr") && e3.starts_with("1 ") && e3.contains("沒記成審查：m1/t3 不在核准清單")
            && n3 == 0 && got == 0 && e4.contains("記下事件：review cccccc1 ") && !e4.contains("沒記成審查") && rec("4") == 1 && evs() == evs0 + 1,
        &[&e1, &e2, &e3, &e4, &card("4")],
    );

    // asked for on one card, waited for on another (12/25: 8 of 8 looked at were not met, other cells of that card woken): met there
    // when that card's channel lets the reviewer; another channel's, one's own wait: not
    let (sd, se) = (format!("dddddd1234{}", "0".repeat(30)), format!("eeeeee1234{}", "0".repeat(30)));
    as_(t, "KIT_TAB", "t3", &["task", "act", "3", &format!("審 {sd}"), "--agent", "t6"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("審 {se}"), "--agent", "t8"]);
    for x in [&sd, &se] {
        as_(t, "KIT_TAB", "t3", &["task", "act", "4", "接著推", "--agent", "t3", "--wait", &format!("review:{x}")]);
    }
    let (b3, b4) = (rec("3"), card("4").matches("\tmet\t").count());
    let d1 = both(t, "t8", &["task", "say", "1", "給過", "--pass", &se]);
    let m1 = card("4").matches("\tmet\t").count();
    let sf = format!("ffffff1234{}", "0".repeat(30));
    as_(t, "KIT_TAB", "t3", &["task", "act", "3", &format!("審 {sf}"), "--agent", "t7"]);
    let d0 = both(t, "t3", &["task", "act", "4", "自己的", "--agent", "t7", "--wait", &format!("review:{sf}")]);
    let d3 = both(t, "t7", &["task", "say", "3", "給過", "--pass", &sf]);
    let d4 = both(t, "t7", &["task", "set", "4", "reviewed", &sf[..12]]);
    let (m3, r4) = (card("4").matches("\tmet\t").count(), card("4").lines().filter(|l| l.contains("\treviewed") && [&sd, &se, &sf].iter().any(|x| l.contains(&x[..12]))).count());
    let d2 = both(t, "t6", &["task", "say", "3", "給過", "--pass", &sd]);
    let c4 = card("4");
    t.check(
        "approvers= : a review said on the card it was asked on, waited for on another card: met and woken there, both cards keep it reviewed; not when that card's channel does not let the reviewer, nor one's own (#1150)",
        d1.contains("記下審查：eeeeee12 給過（在等它的 t3（#4 行動 4） 沒算到") && m1 == b4 && m3 == b4 && r4 == 0 && d3.contains("記下審查：ffffff12 給過（在等它的 t7（#4 行動 5） 沒算到") && d4.contains("沒記成審查：") && d2.contains("記下審查：dddddd12 給過 → 叫醒 t3（#4 行動 3）") && c4.matches("\tmet\t").count() == b4 + 1
            && c4.contains("事件：review dddddd1 綠 → 叫醒 t3（行動 3）") && !c4.lines().any(|l| l.contains("事件：review") && l.contains("沒有行動在等")) && rec("3") == b3 + 2,
        &[&d0, &d1, &d2, &d3, &d4, &c4, &card("3")],
    );

    // the words of a pass sent by hc: written down by the one they were sent to, no review on any card, at once or for a later wait (t27 on
    // aa1dfd41: t8's, written by t6, passed the herdr card; #150 action 41)
    let (sg, sh) = (format!("abababab1234{}", "0".repeat(28)), format!("cdcdcdcd1234{}", "0".repeat(28)));
    for (i, x) in [("1", &sg), ("3", &sh)] {
        as_(t, "KIT_TAB", "t3", &["task", "act", i, "送審", "--agent", "t3", "--wait", &format!("review:{x}")]);
    }
    for x in [&sg, &sh] {
        as_(t, "KIT_TAB", "t3", &["task", "act", "4", "hc 說的", "--agent", "t3", "--wait", &format!("review:{x}")]);
    }
    let mets = || card("4").matches("\tmet\t").count();
    let b0 = mets();
    let h1 = both(t, "t6", &["task", "say", "1", "--kind", "hc", "--to", "t8", "--", &format!("[#qt-app #1] 給過 {sg}")]);
    let b1 = mets();
    let h2 = both(t, "t8", &["task", "say", "3", "--kind", "hc", "--to", "t6", "--", &format!("[#herdr #3] 給過 {sh}")]);
    let b2 = mets();
    let h3 = k3(t, &["task", "act", "2", "晚掛", "--agent", "t3", "--wait", &format!("review:{sg}")]);
    let row = std::fs::read_to_string(rv.join("conf/notes/tasks/events.tsv")).unwrap_or_default();
    let tabs: Vec<&str> = row.lines().filter(|l| l.contains(&sg) || l.contains(&sh)).filter_map(|l| l.split('\t').nth(6)).collect();
    t.check(
        "approvers= : 「給過 K」 sent by hc: no review of the card nor of another that waits for K, at once or for a later wait (#1150, #150 action 41)",
        !h1.contains("記下審查") && !h2.contains("記下審查") && h1.contains(&format!("--pass {sg}")) && h2.contains(&format!("--pass {sh}")) && b1 == b0 && b2 == b0
            && h3.contains("記下行動") && !h3.contains("不用等") && tabs.is_empty() && rec("2") == 1,
        &[&h1, &h2, &h3, &row, &card("4")],
    );
    let wf = rv.join("moved.sh");
    t.w(&wf, "v1\n");
    as_(t, "KIT_TAB", "t3", &["task", "act", "4", "等檔", "--agent", "t3", "--wait", &format!("review:{}", wf.display())]);
    let fk = card("4").lines().rev().find_map(|l| l.split('\t').find_map(|x| x.strip_prefix("review:").map(|x| x.to_string()))).unwrap_or_default();
    as_(t, "KIT_TAB", "t3", &["task", "act", "3", &format!("審 {fk}"), "--agent", "t6"]);
    t.w(&wf, "v2\n");
    let f1 = both(t, "t6", &["task", "say", "3", "給過", "--pass", &fk]);
    let b3 = mets();
    t.w(&wf, "v1\n");
    let f2 = both(t, "t6", &["event", "review", &fk, "ok"]);
    t.check(
        "approvers= : a file changed since it was sent on another card: its earlier version passed is none there; back to that version: is (#1150)",
        fk.len() == 64 && f1.contains("給過（在等它的 t3（#4 行動 ") && b3 == b2 && mets() == b2 + 1 && !f2.contains("沒記成審查"),
        &[&f1, &f2, &card("4")],
    );

    // (#1149) t5's card, t3 asked t6 for each, no action waits: a verdict said to no one wakes t3, not t5; one said to t3: no one more.
    // Not told by another cell's words on it, nor by t6's before its verdict; an action on K given to neither (t4: once passed) asks for none
    fresh(t, &rv);
    t.w(&list, "m1/t6 reviewer herdr\n");
    t.w(&rv.join("conf/office.conf"), &format!("machine=m1\nreviewer=t6\napprovers={}\nchannel.herdr.agents=t5\n", list.display()));
    as_(t, "KIT_TAB", "t5", &["task", "new", "單 1", "--channel", "herdr"]);
    let mut said = vec![];
    for (k, before, res, to) in [
        ("a1b2c3d4", None, "--pass", false),
        ("b1c2d3e4", None, "--pass", true),
        ("c1d2e3f4", Some(("t4", "say", "資安沒問題", "t3")), "--fail", false),
        ("d1e2f3a4", Some(("t6", "say", "開始看", "t3")), "--fail", false),
        ("e1f2a3b4", Some(("t5", "act", "審過後裝上", "t4")), "--fail", false),
        ("f1a2b3c4", None, "--fail", true),
    ] {
        let full = k.repeat(5);
        as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("審 {full}"), "--agent", "t6"]);
        if let Some((by, how, w, x)) = before {
            as_(t, "KIT_TAB", by, &["task", how, "1", &format!("{k} {w}"), if how == "say" { "--to" } else { "--agent" }, x]);
        }
        let w = format!("{k} {}", if res == "--pass" { "給過" } else { "有兩處漏叫" });
        let mut v = vec!["task", "say", "1", &w, res, &full];
        v.extend_from_slice(if to { &["--to", "t3"] } else { &[] });
        said.push(both(t, "t6", &v));
    }
    let wo: Vec<String> = card("1").lines().filter_map(|l| l.split('\t').nth(4)).filter(|x| x.starts_with("叫醒 ") && x.contains("：review ")).map(|x| x.to_string()).collect();
    t.check(
        "a review no action waits for: the cell that asked is woken, not the one whose card it is; told the verdict by the reviewer already: no one (#1149)",
        rec("1") == 2 && wo == ["a1b2c3d 綠", "c1d2e3f 紅", "d1e2f3a 紅", "e1f2a3b 紅"].map(|x| format!("叫醒 t3：review {x} 沒有行動在等")),
        &[&said.join("\n"), &wo.join("\n"), &card("1")],
    );

    // (#1203, 12/25 #1195) a pass taken back, no action waiting: the card's OK stands no more (the one before it does), who asked is
    // told; by --fail, or 「K 收回給過」; not by a cell that is no reviewer; then it can be asked for and passed again
    let shown = |t: &mut Ctx| both(t, "t3", &["task", "show", "1"]).lines().find(|l| l.contains("審查 OK：")).unwrap_or_default().to_string();
    let (p1, p2) = ("a7b2c3d4".repeat(5), "b7c2d3e4".repeat(5));
    let ok1 = shown(t);
    for p in [&p1, &p2] {
        as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("審 {p}"), "--agent", "t6"]);
        both(t, "t6", &["task", "say", "1", "看過", "--pass", p]);
    }
    let ok2 = shown(t);
    let r0 = both(t, "t4", &["task", "say", "1", "不行", "--fail", &p2]);
    let ok3 = shown(t);
    let r1 = both(t, "t6", &["task", "say", "1", "漏看三處", "--fail", &p2]);
    let ok4 = shown(t);
    let told = card("1").lines().filter(|l| l.contains("叫醒 t3：review b7c2d3e 紅")).count();
    let r2 = both(t, "t6", &["task", "say", "1", "a7b2c3d4 收回給過：也漏看"]);
    let ok5 = shown(t);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("審 {p2}"), "--agent", "t6"]);
    both(t, "t6", &["task", "say", "1", "看過", "--pass", &p2]);
    let ok6 = shown(t);
    t.check(
        "a pass taken back (--fail, 「K 收回給過」): the card's 審查 OK is the one before it, who asked is told; not by a cell that is no reviewer; passed again: OK again (#1203)",
        ok2.contains("審查 OK：b7c2d3e") && r0.contains("不在核准清單") && ok3 == ok2 && r1.contains("記下審查：b7c2d3e4 收回給過，改成要改") && ok4.contains("審查 OK：a7b2c3d") && told == 1
            && r2.contains("記下審查：a7b2c3d4 收回給過，改成要改") && ok5 == ok1 && ok6 == ok2,
        &[&ok1, &ok2, &r0, &ok3, &r1, &ok4, &told, &r2, &ok5, &ok6],
    );
    // (t9 on 60e34c3e) as reviewers write it, each known; a pass whose words tell of 收回 stays; named and not known: said so
    let back: Vec<String> = ["1025（K）收回給過（t6）：多紅一項", "1025 K（和 65dd7033）收回給過", "1025 K 我收回給過", "K 我收回給過了", "收回 K", "K 我要收回，先不要裝", "收回我對 kit K 的給過：漏看", "K 的給過收回", "收回給過 K", "收回 app-ci K，先不要換", "收回：65dd7033 和 K（兩版都漏看，重送）", "收回我對 PR #3 的給過（65dd7033…、K）", "K 給過收回", "K 給過要收回", "撤回給過 K", "撤回 K"]
        .iter()
        .map(|w| {
            as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("審 {p2}"), "--agent", "t6"]);
            both(t, "t6", &["task", "say", "1", "看過", "--pass", &p2]);
            let r = both(t, "t6", &["task", "say", "1", &w.replace('K', "b7c2d3e4")]);
            format!("{}{} {w}", r.contains("記下審查：b7c2d3e4 收回給過，改成要改"), shown(t) == ok1)
        })
        .collect();
    let keep: Vec<String> = [
        "K 給過：收回給過只有審查格做得到",
        "K 不收回",
        "已收回的給過（K）不用再看",
        "K 要收回嗎？",
        "0c8c64e7 給過：收回路徑（t1h on K）兩個缺口補好了",
        "0c8c64e7 給過：收回缺口補上了（疊在 K 上）",
        "kit 收回給過的缺口已在 K 之後修好",
        "收回功能已隨 K 上線",
        "這版補收回路徑（父 K）",
        "收回測試在 K 上跑過 405 全過",
        "K 收回給過的缺口補好了",
        "K：收回給過那段沒問題",
    ]
        .iter()
        .map(|w| {
            both(t, "t6", &["task", "say", "1", "看過", "--pass", &p2]);
            let r = both(t, "t6", &["task", "say", "1", &w.replace('K', "b7c2d3e4")]);
            format!("{}{} {w}", r.contains("收回給過，改成要改"), shown(t) == ok2)
        })
        .collect();
    // (t9 on c9c2141d) said some other way: told so, not silent
    let hints: Vec<String> = ["K 改判重看（剛才的給過先收回）", "收回我的給過 K", "收回之前給過 K", "收回「給過 K」"]
        .iter()
        .map(|w| format!("{} {w}", both(t, "t6", &["task", "say", "1", &w.replace('K', "b7c2d3e4")]).contains("沒記成收回：b7c2d3e4")))
        .collect();
    let ok7 = shown(t);
    t.check(
        "a pass taken back in the words reviewers use: known; a pass or a rule telling of it, a question: not; named and not known: says how to write it (#1203)",
        back.iter().all(|x| x.starts_with("truetrue ")) && keep.iter().all(|x| x.starts_with("falsetrue ")) && hints.iter().all(|x| x.starts_with("true ")) && ok7 == ok2,
        &[&back.join("\n"), &keep.join("\n"), &hints.join("\n"), &ok7],
    );
    // (t9 on c9c2141d) the same words while K only waits for its review, no pass yet: none of them is one
    let mut one = |i: usize, w: &str| {
        let k = format!("d7e2f3a{i:x}").repeat(5);
        both(t, "t3", &["task", "act", "1", "等審", "--wait", &format!("review:{k}")]);
        let r = both(t, "t6", &["task", "say", "1", &w.replace('K', &k)]);
        format!("{} {w}", r.contains("記下審查") || card("1").contains(&format!("{k}\treviewed")))
    };
    let no: Vec<String> = ["收回我的給過 K", "收回之前給過 K", "撤回給過 K", "K 給過收回", "K 給過要收回", "收回「給過 K」", "收回 給過 K", "收回：K 給過", "給過 K 收回"].iter().enumerate().map(|(i, w)| one(i, w)).collect();
    let also: Vec<String> = ["K 給過（收回上一則要改）", "K 給過，收回之前的要改", "K 給過：收回給過的句子都對"].iter().enumerate().map(|(i, w)| one(i + 9, w)).collect();
    t.check(
        "收回 or 撤回 with 「K 給過」, in its clause or the next: no pass (#1203; the words alone are none, #150 action 41)",
        no.iter().chain(&also).all(|x| x.starts_with("false ")),
        &[&no.join("\n"), &also.join("\n")],
    );
    // the old one taken back in the words and the new one passed by --pass in one say: both; waited for again after it: the next review, not that 要改
    let p3 = "c7d2e3f4".repeat(5);
    let act_n = |t: &mut Ctx, w: &str, k: &str| {
        let r = both(t, "t3", &["task", "act", "1", w, "--wait", k]);
        r.split("行動 #").nth(1).unwrap_or_default().chars().take_while(char::is_ascii_digit).collect::<String>()
    };
    let n = act_n(t, "再審", &format!("review:{p3}"));
    let r2 = both(t, "t6", &["task", "say", "1", "收回給過 c7d2e3f4c7d2e3f4"]);
    let r3 = both(t, "t6", &["task", "say", "1", "b7c2d3e4 收回給過，這版可以", "--pass", &p3]);
    let ok8 = shown(t);
    let m = act_n(t, "等再審", &format!("review:{p2}"));
    let r4 = both(t, "t3", &["task", "show", "1", "--act", &m]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("審 {p2}"), "--agent", "t6"]);
    both(t, "t6", &["task", "say", "1", "看過", "--pass", &p2]);
    let r5 = both(t, "t3", &["task", "show", "1", "--act", &m]);
    t.check(
        "「<old> 收回給過」 --pass <new>: both; 「收回給過 <new>」 is no pass; a wait set after a pass is taken back waits for the next review (#1203)",
        !r2.contains("記下審查") && r3.contains("b7c2d3e4 收回給過") && r3.contains("c7d2e3f4 給過") && ok8.contains("審查 OK：c7d2e3f") && !r4.contains("到了") && r5.contains("到了：ok"),
        &[&n, &r2, &r3, &ok8, &r4, &r5],
    );

    // (#1149) an action waits for it and the verdict is said to its cell: the words whole with that action's number, one turn; the wake
    // kept for the cell (it takes them at its --mid), sent when it takes none; said to another cell, or to no one: the wake sent as ever
    for (tab, who) in [("t3", "t3"), ("t4", "t4")] {
        t.w(&rv.join(format!("conf/tabs/{tab}/tab.tsv")), format!("agent\t{who}\n"));
    }
    let hc = |t: &Ctx| t.hc_log().into_iter().filter(|l| l.starts_with("send ") && l.contains(" t3 ")).collect::<Vec<_>>();
    let mut got = vec![];
    for (k, to, mid) in [("a2b2c3d4", Some("t3"), false), ("b2c2d3e4", Some("t3"), true), ("c2d2e3f4", Some("t4"), true), ("d2e2f3a4", None, true)] {
        let full = k.repeat(5);
        as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("推 {k}"), "--wait", &format!("review:{full}")]);
        if mid {
            as_(t, "KIT_TAB", "t3", &["task", "stopcheck", "--mid"]);
        }
        t.hc_on();
        let w = format!("{k} 給過，三處都看過");
        let mut v = vec!["task", "say", "1", w.as_str(), "--pass", full.as_str()];
        v.extend(to.iter().flat_map(|x| ["--to", x]));
        let n0 = hc(t).len();
        let o = both(t, "t6", &v);
        let l = hc(t)[n0..].join("\n");
        t.path_reset();
        got.push((l.contains(&w) && l.contains("等的就是這個審查"), l.matches("等的事到了").count(), format!("{o}\n{l}")));
    }
    t.check(
        "a verdict said to the cell whose action waits for it: the words with the action's number, no second turn for the wake; to another, to no one, or a cell that takes none as it works: the wake sent (#1149)",
        got.iter().map(|g| (g.0, g.1)).eq([(true, 1), (true, 0), (false, 1), (false, 1)]),
        &[&got.iter().map(|g| format!("{} {} {}", g.0, g.1, g.2)).collect::<Vec<_>>().join("\n----\n"), &card("1")],
    );

    // (#1149) a cell at work reads what is queued when it stops, 5 to 15 minutes later: a 要改 said to it, and the verdict its action
    // waits for, are sent now; a 給過 nothing of its waits for is queued, and words that are not an approver's
    let tiers = t.task_dir().join("fakehc/tiers");
    let mut got = vec![];
    for (by, w, k, wait) in [("t6", "K 要改：第二處漏了", "a3b3c3d4", false), ("t6", "K 給過", "b3c3d3e4", true), ("t6", "PR 12 看完，沒問題", "c3d3e3f4", false), ("t4", "K 那版要改", "d3e3f3a4", false)] {
        let full = k.repeat(5);
        if wait {
            as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("推 {k}"), "--wait", &format!("review:{full}")]);
        }
        t.hc_on();
        t.w(&tiers, " --now");
        let n0 = hc(t).len();
        let w = w.replace('K', &full);
        let mut v = vec!["task", "say", "1", &w, "--to", "t3"];
        if wait {
            v.extend(["--pass", full.as_str()]);
        }
        both(t, by, &v);
        let l = hc(t)[n0..].iter().filter(|l| l.contains(&w)).cloned().collect::<Vec<_>>().join("\n");
        let _ = std::fs::remove_file(&tiers);
        t.path_reset();
        got.push(format!("{} {} {l}", l.contains("--now"), l.contains("--queue")));
    }
    t.check(
        "a 要改 said to a cell, the verdict its action waits for: sent now; another's 沒問題, words no approver said: queued (#1149)",
        got.iter().map(|g| g.split(' ').take(2).collect::<Vec<_>>().join(" ")).eq(["true false", "true false", "false true", "false true"]),
        &[&got.join("\n")],
    );

    // (#575, t10v) a sub-channel (channel.X.parent=) is approved as itself: the parent's listed cell does not pass its cards
    fresh(t, &rv);
    t.w(&list, "m1/t6 reviewer nook\nm1/t8 reviewer classroom\n");
    t.w(&rv.join("conf/office.conf"), &format!("machine=m1\napprovers={}\nchannel.nook.agents=t3\nchannel.classroom.agents=t3\nchannel.classroom.parent=nook\n", list.display()));
    as_(t, "KIT_TAB", "t3", &["task", "new", "單 1", "--channel", "classroom"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "送審", "--wait", &format!("review:{sa}")]);
    let pa = both(t, "t6", &["task", "say", "1", "看過", "--pass", &sa]);
    t.check(
        "approvers= : a sub-channel's card is not passed by its parent's listed reviewer (parent= is display and channel messages only)",
        pa.lines().any(|l| l == "沒記成審查：m1/t6 在核准清單上只能核准 nook，這件是 classroom"),
        &[&pa],
    );

    // 「<sha> 給過（…），對。不過請確認」 (#150 action 41: no words are one), 「<sha> 看了，還不過」 (#1086), a question, waited for, asked for, 給過前, 不會給過: no verdict
    fresh(t, &rv);
    for i in 1..=8 {
        let i = i.to_string();
        as_(t, "KIT_TAB", "t31", &["task", "new", &format!("審 {i}")]);
        as_(t, "KIT_TAB", "t31", &["task", "act", &i, "等審查", "--wait", &format!("review:82571fa4cc00000{}{}", if i == "1" { 1 } else { 0 }, "0".repeat(24))]);
    }
    for (i, s) in [
        ("1", "#5792 新頭 82571fa4cc000001 給過（紀錄在檔裡），對。不過請確認 PR 已推到 82571fa4cc000001"),
        ("2", "82571fa4cc000000 看了，還不過"),
        ("3", "82571fa4cc000000 給過了嗎？"),
        ("4", "等 t1h 給過 82571fa4cc000000 再合"),
        ("5", "請 t1h 給過 82571fa4cc000000"),
        ("6", "82571fa4cc000000 給過前請先 rebase"),
        ("7", "不會給過 82571fa4cc000000"),
        ("8", "82571fa4cc000000 給過的那版有 bug，要改"),
    ] {
        as_(t, "KIT_TAB", "t32", &["task", "say", i, s]);
    }
    let td = rv.join("conf/notes/tasks");
    let rc1 = (1..=8).flat_map(|i| met(&td.join(format!("{i}.tsv")), i, "")).collect::<Vec<_>>().join("\n");
    t.check(
        "review verdict: 「<sha> 給過…不過…」, 「還不過」, 給過了嗎？, 等…給過, 請…給過, 給過前, 不會給過, 給過的那版…要改: none (#305, #1086, #150 action 41)",
        rc1.is_empty(),
        &[&rc1],
    );
    t.hc_off();

    // ---------- kit event ci … ok: the commit's Action: K marked done on its Task: card; kit task check-commit checks Action: (卡 #71 行動 16) ----------
    t.cd(&x.w);
    t.env("AGENTKIT_CONFIG", &x.conf);
    let ar = t.dir().join("actrepo");
    std::fs::create_dir_all(&ar).unwrap();
    t.git(&ar, &["init", "-q"]);
    let f3 = x.tk.join("fhc3");
    t.w(&f3.join("log"), "");
    t.w(&x.tk.join("afar/office.conf"), "tasks=store\nmachine=far1\n");
    let acm = |t: &mut Ctx, m: &str| {
        t.git(&ar, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", m]);
        t.git(&ar, &["rev-parse", "HEAD"])
    };
    // ar: in the action repo, no tab, the fake hc on PATH
    let arun = |t: &mut Ctx, a: &[&str]| {
        t.cd(&ar);
        t.hc_on();
        let o = t.kit(a);
        t.hc_off();
        t.cd(&x.w);
        format!("{} {}", o.rc, o.text())
    };
    let c = new_id(t, &["Action 卡"]);
    for m in ["一", "二", "三", "四"] {
        tk(t, &["act", &c, m]);
    }
    tk(t, &["act", &c, "3", "done", "--proof", "#1 測"]);
    let mut out = String::new();
    let am = x.tk.join("am");
    for m in ["2, #1", "3", "9", "2 abc"] {
        t.w(&am, format!("fix\n\nTask: {c}\nAction: {m}\n"));
        let o = tk(t, &["check-commit", &am.to_string_lossy()]);
        out += &format!("\ncheck-commit {m}: {} {}", o.rc, o.text());
    }
    let s = acm(t, &format!("fix\n\nTask: {c}\nAction: 2, 3"));
    out += &format!("\nfail: {}", arun(t, &["event", "ci", &s, "fail"]));
    out += &format!("\nok: {}", arun(t, &["event", "ci", &s, "ok", "--task", &c]));
    let u = "1234abcd";
    let o = t.kit(&["event", "ci", u, "ok", "--task", &c, "--action", "1"]);
    out += &format!("\n--action: {} {}", o.rc, o.text());
    let cc = acm(t, &format!("old\n\nTask: {c}\nAction: 4"));
    let r = acm(t, "newest");
    out += &format!("\ncovers: {}", arun(t, &["event", "ci", &r, "ok", "--covers", &cc]));
    let b1 = t.kit(&["event", "ci", u, "ok", "--action", "1x"]).rc;
    let b2 = t.kit(&["event", "pr", "5", "ok", "--action", "1"]).rc;
    out += &format!("\nbad --action: {b1} {b2}");
    // cards on another machine: a fake hc that only logs (F3), the far office's config
    let hc = t.task_dir().join("fakehc/bin/hc");
    let keep = t.task_dir().join("fakehc/bin/hc.keep");
    std::fs::rename(&hc, &keep).unwrap(); // (the fake hc set aside as it is: a link to the runner is never written through)
    t.w(&hc, format!("#!/bin/sh\nprintf \"%s\\n\" \"$*\" >> \"{}\"\n", f3.join("log").display()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hc, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    t.cd(&ar);
    t.hc_on();
    t.env("AGENTKIT_CONFIG", x.tk.join("afar"));
    t.kit(&["event", "ci", &s, "ok"]);
    t.env("AGENTKIT_CONFIG", &x.conf);
    t.hc_off();
    t.cd(&x.w);
    std::fs::remove_file(&hc).unwrap();
    std::fs::rename(&keep, &hc).unwrap();
    let far: Vec<String> = t.read(&f3.join("log")).lines().filter_map(|l| l.rfind(" -- kit ").map(|i| l[i + 8..].to_string())).collect();
    let done: Vec<String> = kind_lines(&x.card(&c), "actdone").iter().map(|l| cut(l, &[5, 6, 7])).collect();
    out += &format!("\nfar: {}\n{}", far.join("\n"), done.join("\n"));
    let st: Vec<String> = out
        .split('\n')
        .map(|l| {
            let l = l.replace(&s, "S");
            let l = card_n(&l, &c);
            let l = l.replacen(&format!("task show {c} "), "task show N ", 1).replacen(&format!("--task {c} "), "--task N ", 1);
            l.replace(&s[..7], "S").replace(&cc[..7], "C").replace(&r[..7], "R").replace(&u[..7], "U")
        })
        .collect();
    let st = st.join("\n");
    let want = [
        "",
        "check-commit 2, #1: 0 ",
        "check-commit 3: 1 kit: 任務卡 #N 的行動 #3 已經做完了：改 commit 訊息的 Action: 那行",
        "check-commit 9: 1 kit: 任務卡 #N 沒有行動 #9：改 commit 訊息的 Action: 那行（kit task show N 看有哪些）",
        "check-commit 2 abc: 1 kit: Action: 那行只能寫任務卡 #N 的行動編號（1 到 4 位數字，用 , 或空白隔開，最多 10 個）：2 abc",
        "fail: 0 記下事件：ci S 紅",
        "  沒有行動在等：記在任務 #N",
        "ok: 0 記下事件：ci S 綠",
        "  任務 #N 行動 #2 做完了（commit 寫 Action: 2，CI 綠）",
        "--action: 0 記下事件：ci U 綠",
        "  任務 #N 行動 #1 做完了（commit 寫 Action: 1，CI 綠）",
        "covers: 0 記下事件：ci R 綠",
        "  任務 #N 行動 #4 做完了（commit 寫 Action: 4，CI 綠）",
        "bad --action: 1 1",
        "far: event ci S ok --task N --action 2,3",
        "三\t3\t#1 測",
        "二\t2\tCI S 全綠（commit 寫 Action: 2）",
        "一\t1\tCI U 全綠（commit 寫 Action: 1）",
        "四\t4\tCI R 全綠（一起測的 C 寫 Action: 4）",
    ]
    .join("\n");
    t.check(
        "event ci ok: the commit's Action: K (comma or space, # ok) done on its Task: card, --task N given too as app-ci does (proof: CI <sha> 全綠); fail, done ones, no such one: nothing; --action K; --covers: each one's own Task:, Action:; --action: ci only, digits and commas; cards on another machine: --task, --action passed on; check-commit: Action: not on the card, done, not a number: refused",
        st.trim_end_matches('\n') == want,
        &[&st],
    );

    // (#703 M2, t1h 12/19 「沒驗的項目沒人接」) say --pass K --unverified "…": each an action for the one waiting review:K, the card
    // not closed while they are open; --unverified without --pass／--fail: usage, nothing kept
    fresh(t, &rv);
    t.w(&rv.join("conf").join("office.conf"), "reviewer=t6\n");
    let k9 = "13579bdf".repeat(5);
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR 703"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "送審", "--wait", &format!("review:{k9}")]);
    let u0 = both(t, "t6", &["task", "say", "1", "看過了", "--unverified", "沒跑"]);
    let u1 = both(t, "t6", &["task", "say", "1", "看過了", "--pass", &k9, "--unverified", "沒在 root 實跑", "--unverified", "沒看 Windows"]);
    let ua: Vec<String> = file_lines(&rv.join("conf").join("notes").join("tasks").join("1.tsv")).iter().filter(|l| l.split('\t').nth(1) == Some("act")).map(|l| cut(l, &[4, 5, 6])).collect();
    let ud = as_(t, "KIT_TAB", "t3", &["task", "done", "1", "好了", "--proof", "CI 綠"]);
    t.check(
        "say --pass K --unverified: an action each for the one waiting review:K, said; the card not closed with them open; without --pass: usage (#703)",
        u0.contains("--unverified 要跟 --pass 或 --fail")
            && u1.contains("記下審查：13579bdf 給過")
            && u1.contains("沒驗的 2 項記成行動 #2–#3，派給 t3")
            && ua == ["t3\t送審\t|", "t6\t沒驗（審 13579bdf 時說）：沒在 root 實跑\t|t3", "t6\t沒驗（審 13579bdf 時說）：沒看 Windows\t|t3"]
            && ud.rc != 0 && !file_lines(&rv.join("conf").join("notes").join("tasks").join("1.tsv")).iter().any(|l| l.split('\t').nth(1) == Some("done")),
        &[&u0, &u1, &ua.join("\n"), &ud],
    );

    // (#1467) nobody waits for it and the 審 action is a program's (the CI, as home/jay: no cell there): the card's own tab
    fresh(t, &rv);
    t.w(&rv.join("conf").join("office.conf"), "reviewer=t6\n");
    let kc = "9ade1357".repeat(5);
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR 1467", "--to", "t3"]);
    as_(t, "KIT_TAB", "home/jay", &["task", "act", "1", &format!("審 qt-app {kc}（試跑綠了，還沒審過）"), "--agent", "t6"]);
    let uc = both(t, "t6", &["task", "say", "1", "看過了", "--pass", &kc, "--unverified", "沒看實機"]);
    t.check("--unverified where the review was asked by a program, not a cell: for the card's own tab (#1467)", uc.contains("派給 t3") && !uc.contains("jay"), &[&uc]);
    // (#1556) two on the card: for the one waiting for that commit's CI, not the first; told of a 要改 too
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR 1556", "--to", "t3"]);
    as_(t, "KIT_TAB", "t5", &["task", "take", "2"]);
    let mut uw = vec![];
    for (k, res) in [("2468ace1", "--pass"), ("3579bdf1", "--fail")] {
        let k = k.repeat(5);
        as_(t, "KIT_TAB", "t5", &["task", "act", "2", "看 CI", "--agent", "t5", "--wait", &format!("ci:{k}")]);
        as_(t, "KIT_TAB", "home/jay", &["task", "act", "2", &format!("審 qt-app {k}（試跑綠了，還沒審過）"), "--agent", "t6"]);
        uw.push(both(t, "t6", &["task", "say", "2", "看過了", res, &k, "--unverified", &format!("沒看手機 {res}")]));
    }
    let c2 = t.read(rv.join("conf/notes/tasks/2.tsv"));
    t.check(
        "a program's 審, two on the card: what is not verified, and a 要改, go to the one waiting for that commit's CI (#1556)",
        uw.iter().all(|x| x.contains("派給 t5")) && c2.contains("叫醒 t5：review 3579bdf 紅") && !c2.contains("叫醒 home/jay：review 3579bdf"),
        &[&uw.join("\n"), &c2],
    );
    // (#282) its first tab ended: the next one there; one that waited for this commit's own run, met by now: that one
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let hb = rv.join("hb");
        t.w(&hb.join("hc"), "#!/bin/sh\ncase \"$*\" in *--help) echo \"--ttl\"; exit 0;; \"get t3 \"*) echo '{\"finished_ms\":179}'; exit 0;; \"get \"*) echo '{\"finished_ms\":null}'; exit 0;; esac\nexit 0\n");
        std::fs::set_permissions(hb.join("hc"), std::fs::Permissions::from_mode(0o755)).unwrap();
        t.path_first(&[&hb]);
        as_(t, "KIT_TAB", "t3", &["task", "new", "PR 282"]);
        as_(t, "KIT_TAB", "t3", &["task", "take", "3"]);
        as_(t, "KIT_TAB", "t4", &["task", "take", "3"]);
        let ke = "5cbe1357".repeat(5);
        as_(t, "KIT_TAB", "home/jay", &["task", "act", "3", &format!("審 qt-app {ke}（試跑綠了，還沒審過）"), "--agent", "t6"]);
        let ub = both(t, "t6", &["task", "say", "3", "看過了", "--pass", &ke, "--unverified", "沒看手機"]);
        let kd = "7bde1357".repeat(5);
        as_(t, "KIT_TAB", "t5", &["task", "act", "3", "等試跑", "--agent", "t5", "--wait", &format!("scratch:{kd}")]);
        t.kit(&["event", "scratch", &kd, "ok"]);
        as_(t, "KIT_TAB", "home/jay", &["task", "act", "3", &format!("審 qt-app {kd}（試跑綠了，還沒審過）"), "--agent", "t6"]);
        let ud = both(t, "t6", &["task", "say", "3", "看過了", "--pass", &kd, "--unverified", "沒看網站"]);
        t.path_reset();
        t.check("--unverified of a program's 審: not for a tab that ended; for who waited for that commit's run (#282)", ub.contains("派給 t4") && ud.contains("派給 t5"), &[&ub, &ud]);
    }

    fresh(t, &rv);
    t.w(&rv.join("conf").join("office.conf"), "reviewer=t6\n");
    as_(t, "KIT_TAB", "t3", &["task", "new", "PR 703"]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "送審", "--wait", &format!("review:{k9}")]);
    both(t, "t6", &["task", "say", "1", "看過了", "--pass", &k9, "--unverified", "沒在 root 實跑", "--unverified", "沒看 Windows"]);
    // (#693) the next version's review says one of them again, word for word but its marks, the first still open: not twice; one
    // done, or a new one: an action
    let k8 = "2468ace0".repeat(5);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "再送審", "--wait", &format!("review:{k8}")]);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "2", "done", "--proof", "#1 在 root 跑了"]);
    let u2 = both(t, "t6", &["task", "say", "1", "看過新版", "--pass", &k8, "--unverified", "沒看 Windows。", "--unverified", "沒在 root 實跑"]);
    let k7 = "0eca8642".repeat(5);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "三送審", "--wait", &format!("review:{k7}")]);
    let u3 = both(t, "t6", &["task", "say", "1", "再看一次", "--pass", &k7, "--unverified", "沒看Windows"]);
    let a3 = both(t, "t3", &["task", "show", "1", "--act", "3"]);
    let ua: Vec<String> = file_lines(&rv.join("conf").join("notes").join("tasks").join("1.tsv")).iter().filter(|l| l.split('\t').nth(1) == Some("act")).skip(4).map(|l| cut(l, &[5, 6])).collect();
    t.check(
        "--unverified again for what an open action of the card already says: not a second one, said which; done, or new: one (#693)",
        u2.contains("沒驗的 1 項記成行動 #5，派給 t3") && u2.contains("沒驗的 1 項卡上已經有、還沒做完，不另開，改成驗這一版：行動 #3")
            && u3.contains("改成驗這一版：行動 #3") && !u3.contains("記成行動") && a3.contains("行動 #3：沒驗（審 0eca8642 時說）：沒看Windows（t3")
            && ua == ["沒驗（審 2468ace0 時說）：沒在 root 實跑\t|t3", "三送審\t|"],
        &[&u2, &u3, &a3, &ua.join("\n")],
    );
    // (#693 action 306) two reviewers of one version, the second with something of its own not looked at; no reviewer: nothing
    t.w(&rv.join("conf").join("office.conf"), "reviewer=t6\nreviewer.backup=t7\n");
    for x in ["t7", "t8"] {
        as_(t, "KIT_TAB", "t3", &["task", "act", "1", &format!("審 {k7}"), "--agent", x]);
    }
    let u4 = both(t, "t7", &["task", "say", "1", "我也看過", "--pass", &k7, "--unverified", "沒跑真機"]);
    let u5 = both(t, "t8", &["task", "say", "1", "我也看過", "--pass", &k7, "--unverified", "沒跑手機"]);
    let ua: Vec<String> = file_lines(&rv.join("conf").join("notes").join("tasks").join("1.tsv")).iter().filter(|l| l.split('\t').nth(1) == Some("act")).skip(8).map(|l| cut(l, &[5, 6])).collect();
    t.check(
        "a second pass of the same version: its --unverified are actions too, said; one who is no reviewer: none (#693)",
        u4.contains("這版已經給過") && u4.contains("沒驗的 1 項記成行動 #9，派給 t3") && !u4.contains("沒記成") && u5.contains("t8 不是審查的格") && ua == ["沒驗（審 0eca8642 時說）：沒跑真機\t|t3"],
        &[&u4, &u5, &ua.join("\n")],
    );

    // (#954) two files in review on one card: the 給過 of one, recorded, then said in the reviewer's own act done, is not the
    // other's old version; an old version of a waited one still is
    fresh(t, &rv);
    t.w(&rv.join("conf").join("office.conf"), "reviewer=t6\n");
    let (h1, h2, h3) = ("a1".repeat(32), "b2".repeat(32), "c3".repeat(32));
    as_(t, "KIT_TAB", "t3", &["task", "new", "兩個檔"]);
    let tw = |t: &mut Ctx, a: &str, h: &str| as_(t, "KIT_TAB", "t3", &["task", "act", "1", a, "--wait", &format!("review:{h}")]);
    tw(t, "送審甲", &h3);
    tw(t, "1", &h1);
    tw(t, "送審乙", &h2);
    as_(t, "KIT_TAB", "t3", &["task", "act", "1", "審乙", "--agent", "t6"]);
    let p2 = both(t, "t6", &["task", "say", "1", "看過", "--pass", &h2]);
    let old = both(t, "t6", &["task", "act", "1", "3", "done", "--proof", &format!("{h3} 給過")]);
    let own = both(t, "t6", &["task", "act", "1", "3", "done", "--proof", &format!("{h2} 給過")]);
    t.check(
        "two files in review on a card: the reviewer's act done naming the one it passed is done; the other's old version refused (#954)",
        p2.contains("記下審查：b2b2b2b2 給過") && own.contains("行動 #3 做完了") && old.contains("沒標做完"),
        &[&p2, &old, &own],
    );

    // (#1467, #1150) waits: a circle refused, all of it said; the way to an action on another card said; a recurring rule's round
    // only for a time
    fresh(t, &rv);
    let go = |t: &mut Ctx, a: &[&str]| both(t, "t3", a);
    for x in ["甲卡", "乙卡"] {
        go(t, &["task", "new", x, "--to", "t3"]);
    }
    for (c, x) in [("1", "一"), ("1", "二"), ("1", "三"), ("2", "別張卡的")] {
        go(t, &["task", "act", c, x]);
    }
    let w1 = go(t, &["task", "act", "1", "1", "--wait", "act:#2"]);
    let w2 = go(t, &["task", "act", "1", "2", "--wait", "act:2#1"]);
    let w3 = go(t, &["task", "act", "1", "3", "--wait", "act:#1"]);
    let c1 = go(t, &["task", "act", "2", "1", "--wait", "act:1#3"]);
    let c2 = go(t, &["task", "act", "1", "2", "--wait", "act:#2"]);
    go(t, &["task", "act", "2", "1", "done", "--proof", "#2 好了"]);
    let w4 = go(t, &["task", "act", "1", "3", "--wait", "act:#2"]);
    t.check(
        "act K --wait act: a circle refused, how it goes said; one that ends on another card: said, kept; its end done: nothing said (#1467)",
        !w1.contains("提醒") && !w2.contains("提醒") && w3.contains("#1 → #2 → #2#1") && w3.contains("行動 #3 等 ") && c1.contains("繞一圈") && c1.contains("#2#1 → #1#3 → #1#1 → #1#2 → #2#1") && c2.contains("繞一圈")
            && !w4.contains("提醒") && w4.contains("行動 #3 等 "),
        &[&w1, &w2, &w3, &c1, &c2, &w4],
    );
    go(t, &["task", "act", "2", "每週看", "--every", "on:wk1467", "--agent", "t3"]);
    go(t, &["event", "on", "wk1467", "done"]);
    let e1 = go(t, &["task", "act", "2", "2", "--wait", "act:1#1"]);
    let e2 = go(t, &["task", "act", "2", "2", "--wait", "time:+2h"]);
    let e3 = go(t, &["task", "act", "2", "2", "--wait", "on:subagent-a693"]);
    t.check(
        "a recurring rule's round: waits only for a time or an event of its own (#1467, #693)",
        e1.contains("定期 #1") && e1.contains("只能等時間") && e2.contains("行動 #2 等 ") && e3.contains("行動 #2 等 on:subagent-a693"),
        &[&e1, &e2, &e3],
    );

    // (#733) an action's now.last is what its owner said: kit's notice in its name is no word of it, and moves nothing
    let now = |t: &mut Ctx, k: &str| {
        let o = both(t, "t3", &["task", "show", "3", "--json"]);
        o.split_once(&format!("{{\"k\": {k}, \"text\": ")).and_then(|x| x.1.split_once("\"now\": ")).map_or(o.clone(), |x| x.1.split("}}").next().unwrap_or("").into())
    };
    go(t, &["task", "new", "丙卡", "--to", "t3"]);
    go(t, &["task", "act", "3", "沒說過話的", "--agent", "t7"]);
    both(t, "t7", &["task", "say", "3", "--kind", "notice", "行動 #1 等的到了，改等別的"]);
    let n0 = now(t, "1");
    both(t, "t7", &["task", "say", "3", "我在做了"]);
    let n1 = now(t, "1");
    both(t, "t7", &["task", "say", "3", "--kind", "notice", "行動 #1 等的又到了"]);
    let n2 = now(t, "1");
    t.check(
        "now of an action: a notice in its owner's name is not its last word, does not move it (#733)",
        n0.contains("\"state\": \"idle\"") && n0.contains("\"last\": null") && n1.contains("\"state\": \"doing\"") && n1.contains("我在做了") && n2 == n1,
        &[&n0, &n1, &n2],
    );
}
