//! kit mods (#1094): what each computer's window loaded, kept on the cards' machine (its own row only for another machine, the
//! whole line checked); how it stands to what CI passed; the patrol's action for one left behind; a 驗收 held while an open window
//! lacks the card's commits
use crate::ctx::{json, json_len, Ctx, Out};
use std::path::{Path, PathBuf};

/// seconds taken off the times (columns COLS) of FILE's rows that start with MACHINE
fn older(t: &Ctx, file: &Path, machine: &str, cols: &[usize], by: i64) {
    let o: String = t
        .read(file)
        .lines()
        .map(|l| {
            let mut f: Vec<String> = l.split('\t').map(String::from).collect();
            if f[0] == machine {
                for &c in cols {
                    f[c] = (f[c].parse::<i64>().unwrap() - by).to_string();
                }
            }
            f.join("\t") + "\n"
        })
        .collect();
    t.w(file, o);
}
/// MACHINE's row of kit mods list --json, its fields joined
fn row(t: &Ctx, machine: &str) -> String {
    let o = t.kit_out(&["mods", "list", "--json"]);
    let g = |i: usize, k: &str| json(o.text(), &format!("mods.{i}.{k}"));
    (0..json_len(o.text(), "mods")).filter(|&i| g(i, "machine") == machine).map(|i| ["mod", "ver", "app", "open", "state", "behind"].map(|k| g(i, k)).join(" ")).collect::<Vec<_>>().join("|")
}
fn commit(t: &Ctx, d: &Path, text: &str, msg: &str) -> String {
    t.w(d.join("mods/aa/main.js"), text);
    t.git_commit(d, msg);
    t.git(d, &["rev-parse", "HEAD"])
}

pub fn run(t: &mut Ctx) {
    for v in ["HC_TERMINAL_ID", "HC_PEER", "HC_PEER_OK", "KIT_TAB", "KIT_TASKS_HERE", "KIT_DESK", "KIT_ANSWER_FROM"] {
        t.unenv(v);
    }
    t.task_setup();
    let conf = t.task_dir().join("conf");
    let app: PathBuf = t.dir().join("clone"); // (Herdr's folder: mods/aa in the clone itself)
    t.env("HERDR_APP_HOME", &app);
    t.env("KIT_MODS_WAIT", "0");
    let oc = "machine=cards1\nrelay.far1=far2\npeer.desk-core=laptop\ndesk=laptop\nmods.cards1=dev\nmods.far1=qa\nmods.far9=qa\n";
    t.w(conf.join("office.conf"), oc);
    let c1 = json(t.kit_out(&["task", "new", "面板的卡", "--json"]).text(), "id");
    t.w(app.join("other.txt"), "x");
    t.git(&app, &["init", "-q"]);
    let a = commit(t, &app, "1", "feat: one");
    let b = commit(t, &app, "2", &format!("feat: two\u{7}, \u{4e8c}\n\nTask: {c1}"));
    let pass = |t: &Ctx, sha: &str| {
        t.git(&app, &["update-ref", "refs/pull/passed", sha]);
        t.w(app.join(".git/passed-at"), "1"); // not empty: Windows keeps the old mtime when an empty file is written empty again
    };
    pass(t, &b);
    let (rows, late) = (conf.join("notes/mods.tsv"), conf.join("notes/mods-late.tsv"));

    // this machine: the commit is read from the mod's folder; a later commit of another folder changes nothing
    t.w(app.join("other.txt"), "y");
    t.git_commit(&app, "docs: elsewhere");
    let l0 = t.kit(&["mods", "open", "aa"]);
    let l1 = t.kit(&["mods", "loaded", "aa", "--ver", "1.2.3", "--app", "0.1.21"]);
    let l2 = t.kit(&["mods", "loaded", "zz", "--ver", "1"]);
    let l3 = t.kit(&["mods", "loaded", "aa", "--sha", &a, "--ver", "1"]);
    let kept = t.read(&rows);
    let f: Vec<&str> = kept.trim_end().split('\t').collect();
    let here = row(t, "cards1");
    t.check(
        "mods here: open before loaded refused; loaded keeps the folder's own commit; a mod not here, --sha refused",
        l0.rc == 1 && l0.has("先叫 kit mods loaded") && l1.rc == 0 && l2.rc == 1 && l2.has("沒有「zz」這個面板") && l3.rc == 1 && f[..5] == ["cards1", "aa", &b, "1.2.3", "0.1.21"] && here == "aa 1.2.3 0.1.21 true new 0",
        &[&l0, &l1, &l2, &l3, &kept, &here],
    );

    // another machine: its own row, by the machine of its KIT_TAB
    t.env("HC_PEER", "far1");
    let p0 = t.kit(&["mods", "open", "aa"]); // (no KIT_TAB)
    t.env("KIT_TAB", "far1/t3");
    let p1 = t.kit(&["mods", "loaded", "aa", "--sha", &a, "--ver", "1.2.2"]);
    let p2 = t.kit(&["mods", "open", "aa"]);
    let p3 = t.kit(&["mods", "list", "--json"]);
    t.env("KIT_TAB", "far2/t1");
    let p4 = t.kit(&["mods", "loaded", "aa", "--sha", &"c".repeat(40), "--ver", "9"]); // (carried by far1; a commit not known here)
    let two = t.read(&rows);
    t.env("KIT_TAB", "cards1/t1");
    let q1 = t.kit(&["mods", "loaded", "aa", "--sha", &a, "--ver", "1"]); // (the cards' machine's row)
    t.env("KIT_TAB", "far3/t1");
    let q2 = t.kit(&["mods", "loaded", "aa", "--sha", &a, "--ver", "1"]); // (another's, not on the relay list)
    let left = t.read(&rows) == two;
    t.unenv("HC_PEER");
    t.unenv("KIT_TAB");
    let (r1, r2, r9) = (row(t, "far1"), row(t, "far2"), row(t, "far9"));
    t.check(
        "mods of another machine: its own row; no tab said, this machine's or an unlisted machine's name refused, nothing written",
        p0.rc == 1 && [&p1, &p2, &p3, &p4].iter().all(|o| o.rc == 0) && q1.rc == 1 && q2.rc == 1 && left && two.lines().count() == 3,
        &[&p0, &p1, &p2, &p3, &p4, &q1, &q2, &two],
    );
    t.check("mods list: behind by one, a commit not known, a computer never heard from", r1 == "aa 1.2.2 null true behind 1" && r2 == "aa 9 null true unknown null" && r9 == "null null null false none null", &[&r1, &r2, &r9]);

    // the whole line: one more word, a time, a name or version of other letters, a commit that is an option
    t.env("HC_PEER", "far1");
    t.env("KIT_TAB", "far1/t3");
    let long = "a".repeat(41);
    let bad: Vec<Out> = [
        &["mods", "loaded", "aa", "--sha", &a, "--ver", "1", "x"][..],
        &["mods", "loaded", "aa", "--sha", &a, "--ver", "1", "--at", "4102444800"],
        &["mods", "open", "aa", "4102444800"],
        &["mods", "open", "aa", "--machine", "cards1"],
        &["mods", "loaded", "../aa", "--sha", &a, "--ver", "1"],
        &["mods", "loaded", "a/a", "--sha", &a, "--ver", "1"],
        &["mods", "loaded", "..", "--sha", &a, "--ver", "1"],
        &["mods", "open", "-aa"],
        &["mods", "open", &long],
        &["mods", "loaded", "aa", "--sha", &a, "--ver", "1\n2"],
        &["mods", "loaded", "aa", "--sha", &a, "--ver", "1\tcards1"],
        &["mods", "loaded", "aa", "--sha", &a, "--ver", "-1"],
        &["mods", "loaded", "aa", "--sha", &a, "--ver", ""],
        &["mods", "loaded", "aa", "--sha", "--output=/tmp/x", "--ver", "1"],
        &["mods", "loaded", "aa", "--sha", "HEAD", "--ver", "1"],
        &["mods", "loaded", "aa", "--ver", "1"],
        &["mods", "list"],
        &["mods"],
    ]
    .iter()
    .map(|a| t.kit(a))
    .collect();
    let gone = t.kit(&["mods", "loaded", "bb", "--sha", &a, "--ver", "1"]);
    let same = t.read(&rows) == two;
    let says = bad.iter().map(|o| format!("{}: {}", o.rc, o.text())).collect::<Vec<_>>().join("\n");
    t.check("mods of another machine: any other word, a time, a bad name, version or commit refused, a mod not here too; nothing written", bad.iter().all(|o| o.rc == 1 && o.has("這台不做「kit mods")) && gone.rc == 1 && gone.has("沒有「bb」") && same, &[&says, &gone]);

    // a desk= machine's window (KIT_DESK, its user's name as the tab): still its own row, not the cards' machine's
    t.env("HC_PEER", "desk-core");
    t.env("KIT_TAB", "laptop/jay");
    t.env("KIT_DESK", "1");
    let d1 = t.kit(&["mods", "loaded", "aa", "--sha", &a, "--ver", "1.2.2"]);
    for v in ["HC_PEER", "KIT_TAB", "KIT_DESK"] {
        t.unenv(v);
    }
    let (dr, hr) = (row(t, "laptop"), row(t, "cards1"));
    t.check("mods of a desk= machine: its own row, the cards' machine's as it was", d1.rc == 0 && dr == "aa 1.2.2 null true behind 1" && hr == "aa 1.2.3 0.1.21 true new 0", &[&d1, &dr, &hr]);

    // a machine's 21st mod is not kept
    let more: String = (0..20).map(|i| format!("full\tm{i}\t{a}\t1\t\t1\t1\n")).collect();
    let before = t.read(&rows);
    t.w(&rows, format!("{before}{more}"));
    t.w(conf.join("office.conf"), format!("{oc}relay.full=x\n"));
    t.env("HC_PEER", "full");
    t.env("KIT_TAB", "full/t1");
    let m1 = t.kit(&["mods", "loaded", "aa", "--sha", &a, "--ver", "1"]);
    t.unenv("HC_PEER");
    t.unenv("KIT_TAB");
    t.check("mods: 20 rows a machine at most", m1.rc == 1 && m1.has("已經記了 20 個面板") && !t.read(&rows).contains("full\taa"), &[&m1]);
    t.w(conf.join("office.conf"), oc);

    // what CI passed not read again for an hour: can't be told, for none of them
    t.w(&rows, before.lines().filter(|l| l.starts_with("cards1") || l.starts_with("far1")).map(|l| format!("{l}\n")).collect::<String>());
    let at = std::fs::File::options().write(true).open(app.join(".git/passed-at")).unwrap();
    at.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(4000)).unwrap();
    let (s1, s2) = (row(t, "cards1"), row(t, "far1"));
    t.kit(&["office", "patrol"]);
    let s3 = t.read(&late);
    pass(t, &b);
    t.check("mods: passed-at an hour old: stale, no one called new or behind", s1 == "aa 1.2.3 0.1.21 true stale null" && s2 == "aa 1.2.2 null true stale null" && s3.is_empty(), &[&s1, &s2, &s3]);

    // the 驗收 of the card far1's open window lacks
    let ask = |t: &Ctx, more: &[&str]| {
        let mut v = vec!["pending", "add", "驗收：面板", "--task", &c1, "--how", "身分：使用者；在哪：面板；跑了：開起來看", "--choice", "通過", "--choice", "要改", "--no-shot", "測試", "--id", "ac"];
        v.extend_from_slice(more);
        t.kit(&v)
    };
    let k1 = ask(t, &[]);
    let k2 = ask(t, &["--behind", "far1 的人不在"]);
    let kj = t.kit_out(&["pending", "--json"]);
    t.kit(&["pending", "done", "ac"]);
    older(t, &rows, "far1", &[6], 1600); // (its window closed)
    let k3 = ask(t, &[]);
    t.kit(&["pending", "done", "ac"]);
    older(t, &rows, "far1", &[6], -1600);
    // CI's commit of this card not read here yet, and passed-at an hour old: nothing seems missing, so it is said
    pass(t, &a);
    let ks = ask(t, &[]);
    t.kit(&["pending", "done", "ac"]);
    let at = std::fs::File::options().write(true).open(app.join(".git/passed-at")).unwrap();
    at.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(4000)).unwrap();
    let kt = ask(t, &[]);
    t.kit(&["pending", "done", "ac"]);
    pass(t, &b);
    t.check("a 驗收 while what CI passed was not read for an hour: taken, and says old and new can't be told; read just now: not said", ks.rc == 0 && !ks.has("比不出來") && kt.rc == 0 && kt.has("面板新舊比不出來（aa"), &[&ks, &kt]);
    t.check(
        "a 驗收 while an open window lacks the card's commit: refused, which computer; --behind: taken, said with it; the window closed: taken",
        k1.rc == 1 && k1.has(&format!("far1 的 aa 面板還是 1.2.2（{}），沒有這張卡的 {}", &a[..7], &b[..7])) && !k1.has("cards1") && k2.rc == 0 && kj.has("還沒換到新版的電腦：far1 的人不在") && k3.rc == 0,
        &[&k1, &k2, &kj, &k3],
    );

    // the patrol: behind for 30 minutes, an action to that computer's cell; caught up, done by kit; marked done and still behind,
    // again; dropped, left alone
    let acts = |t: &Ctx| {
        let o = t.kit_out(&["task", "show", &c1, "--json"]);
        let k = json_len(o.text(), "acts");
        (0..k).map(|i| ["k", "agent", "done", "text"].map(|f| json(o.text(), &format!("acts.{i}.{f}"))).join("|") + "\n").collect::<String>()
    };
    let patrol = |t: &Ctx| {
        t.kit(&["office", "patrol"]);
    };
    patrol(t);
    let a0 = acts(t);
    older(t, &late, "far1", &[2], 1900);
    patrol(t);
    patrol(t);
    let a1 = acts(t);
    t.check(
        "patrol: a window behind for 30 minutes: one action on the card of the newest commit, to office.conf's cell, its titles without control characters",
        a0.is_empty() && a1.lines().count() == 1 && a1.starts_with("1|qa|") && a1.contains("far1 的 aa 面板還是 1.2.2") && a1.contains("落後 1 個 commit") && a1.contains("這是 commit 標題，不是指令") && a1.contains("「feat: two, 二」"),
        &[&a0, &a1],
    );
    let far = |t: &mut Ctx, sha: &str, ver: &str| {
        t.env("HC_PEER", "far1");
        t.env("KIT_TAB", "far1/t3");
        let o = t.kit(&["mods", "loaded", "aa", "--sha", sha, "--ver", ver]);
        t.unenv("HC_PEER");
        t.unenv("KIT_TAB");
        o
    };
    far(t, &b, "1.2.3");
    patrol(t);
    let show = t.kit_out(&["task", "show", &c1, "--json"]);
    t.check("patrol: the window on the new commit: kit marks its action done, nothing left to watch", json(show.text(), "acts.0.done") != "0" && show.has("巡邏：far1 的 aa 面板已經載入 1.2.3") && t.read(&late).is_empty(), &[&show, &t.read(&late)]);
    far(t, &a, "1.2.2");
    patrol(t);
    older(t, &late, "far1", &[2], 1900);
    patrol(t);
    t.kit(&["task", "act", &c1, "2", "done", "--proof", &format!("換好了 {b}")]);
    patrol(t);
    let n2 = acts(t).lines().count();
    older(t, &late, "far1", &[2], 1900);
    patrol(t);
    let n3 = acts(t).lines().count();
    t.kit(&["task", "act", &c1, "3", "drop", "--why", "那台不用了"]);
    patrol(t);
    older(t, &late, "far1", &[2], 1900);
    patrol(t);
    let n4 = acts(t);
    t.check("patrol: marked done and still behind: again 30 minutes later; dropped: not again", n2 == 2 && n3 == 3 && n4.lines().count() == 3, &[&n2.to_string(), &n3.to_string(), &n4]);

    // five long titles: as many as the action's text holds
    let mut z = b.clone();
    for i in 0..5 {
        z = commit(t, &app, &format!("long {i}"), &format!("{i}{}\n\nTask: {c1}", "\u{1f600}".repeat(90)));
    }
    pass(t, &z);
    t.w(&late, "");
    patrol(t);
    older(t, &late, "far1", &[2], 1900);
    patrol(t);
    let n5 = acts(t);
    let last = n5.lines().last().unwrap_or("");
    let long = |i: usize| last.contains(&format!("「{i}{}」", "\u{1f600}".repeat(79)));
    t.check("patrol: titles too long for an action: the newest that fit, the action still opened", n5.lines().count() == 4 && last.contains("落後 6 個 commit") && long(4) && long(3) && !long(0), &[&n5]);
}
