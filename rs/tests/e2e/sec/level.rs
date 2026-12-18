//! kit task levels (#300, #355): 緊急 優先 一般 不急; 緊急 and 優先 the owner's and the supervisor's only, three 優先 at most; the
//! list, show --json, stopcheck in that order; the cards kit opens itself with theirs (#305 ③) (tests/sh/level.sh; Linux and
//! Mac only, as before)
use crate::ctx::{json, Ctx, Out};

/// kit task ARGS in tab TAB ("": the owner, no tab), 2>&1 (OUT: stdout alone)
fn tk(t: &mut Ctx, tab: &str, out: bool, a: &[&str]) -> Out {
    if tab.is_empty() {
        t.unenv("KIT_TAB");
    } else {
        t.env("KIT_TAB", tab);
    }
    let a: Vec<&str> = ["task"].into_iter().chain(a.iter().copied()).collect();
    let o = if out { t.kit_out(&a) } else { t.kit(&a) };
    t.unenv("KIT_TAB");
    o
}
fn lv(t: &mut Ctx, n: &str) -> String {
    json(tk(t, "", true, &["show", n, "--json"]).text(), "level")
}
/// the glob *A*B*… of a case
fn in_order(s: &str, p: &[&str]) -> bool {
    let mut r = s;
    p.iter().all(|x| match r.find(x) {
        Some(i) => {
            r = &r[i + x.len()..];
            true
        }
        None => false,
    })
}
/// the card numbers in FOLDER (NUMBER.tsv)
fn cards(d: &std::path::Path) -> Vec<u32> {
    let mut v: Vec<u32> = std::fs::read_dir(d).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".tsv")?.parse().ok()).collect();
    v.sort();
    v
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only (Linux, Mac)");
    }
    t.unenv("HC_TERMINAL_ID");
    let tkd = t.dir().join("task");
    let w = tkd.join("repo");
    std::fs::create_dir_all(&w).unwrap();
    t.git(&w, &["init", "-q"]);
    t.w(&tkd.join("conf/tabs/t7/tab.tsv"), "agent\tdev\n");
    t.w(&tkd.join("conf/tabs/t9/tab.tsv"), "agent\tboss\n");
    t.w(&tkd.join("conf/office.conf"), "boss=boss\n");
    t.env("AGENTKIT_CONFIG", tkd.join("conf"));
    t.cd(&w);
    let td = tkd.join("conf/notes/tasks");

    tk(t, "", false, &["new", "一"]);
    tk(t, "", false, &["new", "二"]);
    let e1 = tk(t, "t7", false, &["set", "1", "level", "緊急"]);
    let e2 = tk(t, "t7", false, &["set", "1", "level", "優先"]);
    let r3 = tk(t, "t7", false, &["set", "2", "level", "不急"]).rc;
    let e4 = tk(t, "", false, &["set", "1", "level", "很急"]);
    tk(t, "", false, &["act", "2", "做別的", "--agent", "dev"]);
    let o5 = tk(t, "", false, &["set", "1", "level", "緊急"]);
    let o5b = tk(t, "", false, &["set", "1", "level", "緊急"]);
    // (dropped again: dev's open actions are counted below)
    tk(t, "", false, &["act", "2", "1", "drop", "--why", "只是讓 dev 在別張卡有事"]);
    let r5 = o5.rc;
    let j1 = tk(t, "t7", true, &["set", "1", "level", "優先", "--json"]);
    let (l2, l1) = (lv(t, "2"), lv(t, "1"));
    t.check(
        "level: none set 一般; a cell may set 一般 or 不急, not 緊急 or 優先 (said who may); a word not one of the four: usage; the owner sets 緊急; --json: the error's code",
        e1.rc == 1 && e2.rc == 1 && e1.has("只有站長和主管（boss）能設 緊急") && r3 == 0 && l2 == "不急" && e4.rc == 1 && e4.has("等級只能是 緊急、優先、一般、不急") && r5 == 0 && l1 == "緊急" && j1.json("error.code") == "not_allowed",
        &[&e1, &e2, &e4, &j1, &l1, &l2],
    );
    // (#492 action 139 ③) set 緊急: each cell with an action open on another card told to let it go first (here no hc: not sent,
    // said by name), noted on the card; set again: not told again
    let c1 = std::fs::read_to_string(td.join("1.tsv")).unwrap_or_default();
    t.check(
        "level 緊急: the cells working on other cards told to yield (no hc here: 沒送到 dev), on the card; again: not again",
        o5.has("標成緊急：告訴了 0 格先讓") && o5.has("沒送到：dev") && c1.contains("標成緊急") && !o5b.has("標成緊急"),
        &[&o5, &o5b],
    );

    for x in ["三", "四", "五"] {
        tk(t, "t9", false, &["new", x, "--level", "優先"]);
    }
    let e6 = tk(t, "t9", false, &["new", "六", "--level", "優先"]);
    let r7 = tk(t, "", false, &["set", "2", "level", "優先"]).rc;
    tk(t, "", false, &["set", "3", "level", "一般"]);
    let r8 = tk(t, "", false, &["set", "2", "level", "優先"]).rc;
    let n = cards(&td).len();
    let (l3, l4, l2) = (lv(t, "3"), lv(t, "4"), lv(t, "2"));
    t.check(
        "level: the supervisor sets 優先 (kit task new --level); a fourth 優先 refused, the three named, no card made; one made 一般, then another may be",
        l3 == "一般" && l4 == "優先" && e6.rc == 1 && in_order(e6.text(), &["優先同時最多 3 張", "#5 五", "#4 四", "#3 三"]) && r7 == 1 && r8 == 0 && l2 == "優先" && n == 5,
        &[&e6, &l2, &l3, &l4],
    );

    let lj = tk(t, "", true, &["list", "--json"]);
    // (each card's id and level: the leaves tasks TAB i TAB key)
    let lf: Vec<(String, String)> = kit_rs::json::Doc::parse(lj.text().as_bytes())
        .map(|d| String::from_utf8_lossy(&d.leaves()).lines().filter_map(|x| x.rsplit_once('\t')).map(|(k, v)| (k.to_string(), v.trim_matches('"').to_string())).collect())
        .unwrap_or_default();
    let g = |i: usize, k: &str| lf.iter().find(|(p, _)| *p == format!("tasks\t{i}\t{k}")).map(|x| x.1.clone());
    let mut l = Vec::new();
    for i in 1.. {
        let (Some(id), Some(lvl)) = (g(i, "id"), g(i, "level")) else { break };
        l.push(format!("{id}{lvl}"));
    }
    let l = l.join(" ");
    let tl = tk(t, "", true, &["list"]);
    let tn: Vec<String> = tl
        .lines()
        .filter_map(|x| {
            // (sed -n 's/^\(【[^】]*】\)\{0,1\}#\([0-9]*\) .*/\2/p')
            let x = match x.strip_prefix('【').and_then(|r| r.find('】').map(|i| &r[i + '】'.len_utf8()..])) {
                Some(r) if r.starts_with('#') => r,
                _ => x,
            };
            let r = x.strip_prefix('#')?;
            let n: String = r.chars().take_while(char::is_ascii_digit).collect();
            r[n.len()..].starts_with(' ').then_some(n)
        })
        .collect();
    let tn = tn.join(" ");
    t.check("task list (--json too): 緊急 → 優先 → 一般 → 不急, the same level newest first; every card its level", l == "1緊急 5優先 4優先 2優先 3一般" && tn == "1 5 4 2 3", &[&l, &tn]);

    tk(t, "", false, &["set", "2", "level", "不急"]);
    for c in ["2", "1", "3"] {
        tk(t, "", false, &["act", c, &format!("卡 {c} 的事"), "--agent", "dev"]);
    }
    let so = tk(t, "t7", true, &["stopcheck"]);
    let s: Vec<String> = so.lines().filter_map(|x| x.strip_prefix("任務 #")).filter_map(|r| {
        let n: String = r.chars().take_while(char::is_ascii_digit).collect();
        r[n.len()..].starts_with(' ').then_some(n)
    }).collect();
    let s = s.join(" ");
    t.check("stopcheck: what is left on 緊急 cards first, 不急 last", s == "1 3 2", &[&so]);

    // (#300 action 4) giving a cell its 21st open action (every card): said, still given; giving oneself one: not
    for i in 0..17 {
        let o = tk(t, "", false, &["act", "3", &format!("多的 {i}"), "--agent", "dev"]);
        if i == 16 {
            t.check("act --agent: 20 open actions: no word of the load", o.rc == 0 && !o.has("手上還有"), &[&o]);
        }
    }
    let o21 = tk(t, "", false, &["act", "3", "第 21 件", "--agent", "dev"]);
    let os = tk(t, "t7", false, &["act", "3", "自己的", "--agent", "dev"]);
    t.check(
        "act --agent: the 21st open action of a cell: 提醒 how many and what to do, still given; one given to oneself: no word",
        o21.rc == 0 && o21.has("提醒：dev 手上還有 21 件沒做完的行動") && os.rc == 0 && !os.has("手上還有"),
        &[&o21, &os],
    );

    // the cards kit opens itself (#305 ③): a CI red no one waits for 緊急
    t.kit(&["event", "ci", "9a9a9a9", "fail", "--channel", "web"]);
    let c = cards(&td).last().copied().unwrap_or(0);
    let l6 = lv(t, "6");
    t.check("a CI red no one waits for: its card 緊急", c == 6 && l6 == "緊急", &[&l6]);

    // (#492 action 139 ③, review 2355cc9a) who is told, with a fake hc keeping what it was asked: dev (t7, open actions on
    // card 3), not the boss setting it (t9, one there too), nor root's cell (server-root, one there too); a private card: its number, not its title.
    // shortcut: the fake hc is a sh script, so not on Windows; who is told is the same code there
    if cfg!(windows) {
        return;
    }
    let fh = t.dir().join("fakehc");
    let hc = t.bin().join("hc");
    t.w(&hc, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FH/log\"\necho '{\"queued\":true}'\n");
    t.run("chmod", &["755", &hc.to_string_lossy()]);
    let _ = std::fs::create_dir_all(&fh);
    t.env("FH", &fh);
    tk(t, "", false, &["act", "3", "boss 的", "--agent", "boss"]);
    tk(t, "", false, &["act", "3", "root 的", "--agent", "server-root"]);
    let u1 = tk(t, "t9", false, &["set", "5", "level", "緊急"]);
    let u2 = tk(t, "t9", false, &["new", "秘密的事", "--private", "--level", "緊急"]);
    let lg = t.read(&fh.join("log"));
    let told: Vec<&str> = lg.split('\n').filter(|l| l.starts_with("send ") && l.contains("標成緊急")).collect();
    let _ = std::fs::remove_file(&hc);
    t.unenv("FH");
    t.check(
        "level 緊急 with hc: dev's tab told (#5 and its title), not the boss who set it, nor root's cell; a private card: #7 told without its title",
        u1.rc == 0 && u2.rc == 0 && told.len() == 2 && !lg.contains("server-root")
            && told.iter().all(|l| l.contains(" t7 ") && !l.contains(" t9 "))
            && told[0].contains("#5 標成緊急（五）") && told[1].contains("#7 標成緊急：") && !lg.contains("秘密的事"),
        &[&u1, &u2, &lg],
    );
}
