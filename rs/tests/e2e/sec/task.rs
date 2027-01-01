//! kit task: the cards the agents (and you) work on together, things attached to one (kit note, kit pending), actions woken
//! when what they wait for is done, meetings, stopcheck (tests/sh/task.sh and tests/ps/task.ps1, kit 0.23.0 – 0.32.x). The two
//! old scripts did their steps in their own order on their own cards, so each OS keeps its own flow: Linux/Mac's (sh) and
//! Windows' (ps). What compared kit.ps1 with kit (sh's if [ -n "$PWSH" ] blocks) is not here: kit.ps1 is gone.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::{Ctx, Out};
use task_env::*;

pub fn run(t: &mut Ctx) {
    let x = task_setup(t);
    if t.win() {
        ps(t, &x)
    } else {
        sh(t, &x)
    }
}

/// tk ARGS with HC_TERMINAL_ID=TAB (2>&1)
fn tt(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    let mut v = vec!["task"];
    v.extend_from_slice(a);
    at(t, tab, &v)
}
/// tk ARGS with HC_TERMINAL_ID=TAB (2>/dev/null)
fn tto(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    let mut v = vec!["task"];
    v.extend_from_slice(a);
    at_out(t, tab, &v)
}
/// the error code of a JSON error
fn code(o: &Out) -> String {
    jp(o).at("error.code").s().to_string()
}
fn zeros() -> String {
    "0".repeat(1501)
}
/// cut -d" " -f5 of the log, sort -u | wc -l
fn keys5(l: &[String]) -> usize {
    let mut v: Vec<&str> = l.iter().map(|x| x.split(' ').nth(4).unwrap_or("")).collect();
    v.sort();
    v.dedup();
    v.len()
}
/// grep "\tKIND\t" FILE | cut -f…
fn grep_cut(p: &std::path::Path, kind: &str, f: &[usize]) -> String {
    file_lines(p).iter().filter(|l| l.contains(&format!("\t{kind}\t"))).map(|l| cut(l, f)).collect::<Vec<_>>().join("\n")
}
/// the lines after the first one starting with PRE (grep -A2 PRE | tail -n 2)
fn after(s: &str, pre: &str, n: usize) -> Vec<String> {
    let l: Vec<&str> = s.lines().collect();
    match l.iter().position(|x| x.starts_with(pre)) {
        Some(i) => l[i + 1..(i + 1 + n).min(l.len())].iter().map(|x| x.to_string()).collect(),
        None => Vec::new(),
    }
}
/// stdin '{"session_id":"s","stop_hook_active":false}' | HC_TERMINAL_ID=TAB kit task stopcheck --hook
fn hook(t: &mut Ctx, tab: &str, input: &str) -> Out {
    t.env("HC_TERMINAL_ID", tab);
    let o = t.kit_in(input, &["task", "stopcheck", "--hook"]);
    t.unenv("HC_TERMINAL_ID");
    o
}
/// a list line for card N ("^(.*】)?#N ")
fn listed(o: &Out, n: u32) -> bool {
    let p = format!("#{n} ");
    o.lines().any(|l| l.starts_with(&p) || l.contains(&format!("】{p}")))
}

// ---------- Linux, Mac: tests/sh/task.sh ----------
fn sh(t: &mut Ctx, x: &Tk) {
    let c1 = x.card(1);
    // ---------- kit task: a task card the agents (and you) work on together ----------
    let out = tk(t, &["new", "修 parser 的 bug"]);
    let o2 = tko(t, &["new", "--json", "寫 README"]);
    let j = jp(&o2);
    let f1 = cut_file(&c1, &[2, 5, 6]);
    t.check(
        "task new: numbered 1 then 2, a line in its file, the channel from the git repo's name",
        out.rc == 0
            && out.text() == "開了任務 #1：修 parser 的 bug"
            && f1 == "new\t修 parser 的 bug\tmy-repo"
            && j.at("id").is_n(2.0)
            && j.at("title").is_s("寫 README")
            && j.at("channel").is_s("my-repo")
            && j.at("state").is_s("new")
            && j.at("since").n() > 1e12
            && j.at("last").null()
            && j.at("private").f()
            && j.at("thread").each("kind").iter().map(|k| k.s()).collect::<Vec<_>>() == ["new"],
        &[&out, &o2, &f1],
    );
    let out = tko(t, &["list", "--json"]);
    let j = jp(&out);
    t.check("task list --json: newest first, the card fields", j.at("tasks").ids("id") == [2, 1] && j.at("tasks").arr().iter().all(|c| c.keys_are(CARD)), &[&out]);
    let out = tko(t, &["show", "1", "--json"]);
    let j = jp(&out);
    t.check(
        "task show --json: the card, goal, verify, why, bounds, thread",
        j.keys_are(&card_show()) && j.at("goal").null() && j.at("why").null() && j.at("thread.0").keys_are(EV),
        &[&out],
    );
    let o1 = tk(t, &["set", "1", "state", "review"]);
    let o2 = tk(t, &["set", "1", "state", "bogus"]);
    let o3 = tk(t, &["set", "1", "channel", "Bad.Name"]);
    let o4 = tk(t, &["set", "1", "goal", &zeros(), "--json"]);
    let o5 = tk(t, &["set", "1", "color", "red"]);
    t.check(
        "task set: a state, a wrong state, channel name, too long, other fields refused",
        o1.rc == 0 && o1.text() == "任務 #1 的 state 改成：review" && o2.rc != 0 && o2.has("狀態只能是") && o3.rc != 0 && o3.has("頻道名稱") && o4.rc != 0 && o4.has("\"code\": \"too-long\"") && o5.rc != 0 && o5.has("用法"),
        &[&o1, &o2, &o3, &o4, &o5],
    );
    let o4 = tk(t, &["set", "1", "goal", &zeros()]);
    tk(t, &["set", "1", "goal", "測試 都過"]);
    tk(t, &["set", "1", "verify", "跑 api.sh"]);
    // why, bounds: set like goal, shown after it (kit 0.31.7, kit api 1.43)
    tk(t, &["set", "1", "why", "使用者卡住"]);
    tk(t, &["set", "1", "bounds", "不改畫面"]);
    let j = show(t, "1");
    let s = tko(t, &["show", "1"]);
    t.check(
        "task set why, bounds: in show --json, after 目標 in show",
        j.at("why").is_s("使用者卡住") && j.at("bounds").is_s("不改畫面") && after(s.text(), "目標：", 2) == ["為什麼：使用者卡住", "邊界：不改畫面"],
        &[&s],
    );
    let o1 = tko(t, &["show", "x", "--json"]);
    let o2 = tko(t, &["show", "99", "--json"]);
    let o3 = tk(t, &["show", "1", "2"]);
    t.check(
        "task: too long (too-long), a bad number (usage), one not there (not_found)",
        o4.rc != 0 && o4.has("太長") && o1.rc != 0 && code(&o1) == "usage" && o2.rc != 0 && code(&o2) == "not_found" && o3.rc != 0,
        &[&o4, &o1, &o2, &o3],
    );
    let o1 = tt(t, "t7", &["take", "1"]);
    let o2 = tk(t, &["take", "1"]);
    let out = tko(t, &["show", "1", "--json"]);
    let j = jp(&out);
    t.check(
        "task take: the tab and its agent have it, tab.tsv says task 1; outside a tab: no_tab",
        o1.rc == 0 && x.tab_task("t7") == "1" && o2.rc != 0 && o2.has("不知道是哪一格") && j.at("agents").strs_are(&["dev"]) && j.at("tabs").strs_are(&["t7"]) && j.at("state").is_s("review") && j.at("goal").is_s("測試 都過"),
        &[&o1, &o2, &out],
    );
    tt(t, "t7", &["take", "2"]);
    let j = show(t, "2");
    t.check("task take: a new one becomes doing", j.at("state").is_s("doing"), &[]);
    t.hc_on();
    let out = tko(t, &["say", "1", "看一下 #12", "--json"]);
    t.hc_off();
    let l = t.hc_log();
    let ll = cut(&last_line(&c1), &[2, 5, 6]);
    t.check(
        "task say: written first (yours: extra whom it went to), then sent to the tab that took it with hc, [#channel #N] in front (yours: 站長問 and how to answer)",
        out.rc == 0
            && jp(&out).is(r#"{"id":1,"kind":"reply","sent":true,"to":["t7"],"asked":"dev","auto_act":null}"#)
            && ll == "reply\t看一下 #12\tdev"
            && l.iter().any(|x| key_line(x, "send --json --queue --key task:1:", " t7 [#my-repo #1] 站長問：看一下 #12（回：kit task say 1 --kind reply '…'）")),
        &[&out, &ll, &l.join("\n")],
    );
    x.log_clear();
    t.hc_on();
    let out = tto(t, "t7", &["say", "1", "我改好了", "--kind", "fyi", "--json"]);
    let o2 = tko(t, &["say", "1", "只記下來", "--kind", "notice", "--json"]);
    t.hc_off();
    let (j, j2) = (jp(&out), jp(&o2));
    let ll = cut(&last_line(&c1), &[2, 5]);
    let raw = t.read(&x.fhc.join("log"));
    t.check(
        "task say: not to the tab that said it; notice: only kept",
        j.at("sent").f() && j.at("to").is_arr() && j.at("to").arr().is_empty() && j2.at("kind").is_s("notice") && j2.at("sent").f() && raw.is_empty() && ll == "notice\t只記下來",
        &[&out, &o2, &raw, &ll],
    );
    let out = tk(t, &["say", "1", "hc 不在", "--json"]);
    let j = json_in(&out);
    let ll = cut(&last_line(&c1), &[5]);
    t.check(
        "task say: a send that fails: sent false, the line kept",
        out.rc == 0 && j.at("sent").f() && j.at("to").is_arr() && j.at("to").arr().is_empty() && out.has("沒送到") && ll == "hc 不在",
        &[&out, &ll],
    );
    t.hc_on();
    let out = tko(t, &["say", "1", "qa 看一下", "--to", "qa", "--json"]);
    t.hc_off();
    let o2 = tk(t, &["say", "1", "x", "--kind", "bad"]);
    let o3 = tk(t, &["say", "1"]);
    let j = jp(&out);
    let l = t.hc_log();
    t.check(
        "task say --to: only that agent's bound tab; a wrong kind or nothing to say: refused",
        j.at("to").strs_are(&["t8"]) && j.at("sent").t() && l.iter().any(|x| x.contains(" t8 [#my-repo #1] 站長問：qa 看一下（回：")) && wc_l(&x.fhc.join("log")) == 1 && o2.rc != 0 && o3.rc != 0,
        &[&out, &l.join("\n"), &o2, &o3],
    );
    let out = tk(t, &["new", "私事", "--private", "--to", "qa", "--channel", "home"]);
    tk(t, &["say", "3", "秘密"]);
    let st = t.kit_out(&["status", "--json"]);
    let d = jp(&st);
    let ts = d.at("tasks");
    let p = ts.at("0");
    t.check(
        "task new --to: that agent and its bound tab (told, here without an hc: said); status --json: a private one's title hidden, no last",
        out.text() == "kit: 沒送到 t8（已經記在任務 #3 了）\n開了任務 #3：私事"
            && x.tab_task("t8") == "3"
            && ts.ids("id") == [3, 2, 1]
            && ts.arr().iter().all(|c| c.keys_are(&card_nolevel()))
            && p.at("title").is_s("（私人）")
            && p.at("last").null()
            && p.at("said").null()
            && p.at("private").t()
            && p.at("agents").strs_are(&["qa"])
            && p.at("tabs").strs_are(&["t8"])
            && p.at("channel").is_s("home")
            && ts.at("2.last.text").is_s("qa 看一下")
            && ts.at("2.last.extra").is_s("qa"),
        &[&out, &st],
    );
    let o = tko(t, &["list", "--json"]);
    t.check("task list --json: a private one in full (only status hides it)", jp(&o).at("tasks.0.title").is_s("私事"), &[&o]);
    let c2 = x.card(2);
    let keep = t.read(&c2);
    let n0 = now();
    t.w(&c2, format!("{keep}{n0}\treply\tdev\tt7\t照做了\t\n{n0}\treply\t\thome/jay\t#5 CI 綠\t\n{n0}\treply\tdev\tt7\t巡邏：還在嗎\t\n"));
    let o = tko(t, &["list", "--json"]);
    let c = jp(&o).at("tasks").find("id", 2.0).clone();
    t.check(
        "task list --json: said, the newest word of a tab (not a program's line like home/jay's, not the patrol); last stays the newest line",
        c.at("said.text").is_s("照做了") && c.at("said.tab").is_s("t7") && c.at("last.text").is_s("巡邏：還在嗎"),
        &[&o],
    );
    t.w(&c2, &keep);
    // pages on a card and a question (#180): --page, and the ones its words name (說明頁 <name>); a far tab gets them by hc put
    let pgd = t.home().join(".config/herdr-app/mods/agent-page/.pages/t5");
    t.w(&pgd.join("1208-1950-三分頁設計稿.html"), "<p>稿</p>\n");
    t.w(&x.w.join("草圖.html"), "x\n");
    x.log_clear();
    t.hc_on();
    let o1 = tk(t, &["say", "2", "看說明頁「1208-1950-三分頁設計稿」", "--page", "草圖.html", "--to", "far1/t5", "--json"]);
    t.hc_off();
    let e1 = tk(t, &["say", "2", "x", "--page", "nope.html"]);
    let j = show(t, "2");
    let pg = j.at("pages");
    let tm: Vec<(String, bool)> = pg.arr().iter().map(|p| (p.at("title").s().to_string(), p.at("machine").null())).collect();
    let l = t.hc_log();
    t.check(
        "task say --page: the card's pages (given, then named; each once), a far tab gets them by hc put; a file not there: not_found",
        o1.rc == 0
            && tm == [("草圖".to_string(), true), ("1208-1950-三分頁設計稿".to_string(), true)]
            && pg.at("0.path").s().ends_with("/My.Repo/草圖.html")
            && l.iter().any(|x| x.starts_with("put far1/t5 ") && x["put far1/t5 ".len()..].contains("草圖.html"))
            && e1.rc != 0
            && e1.has("沒有這個檔"),
        &[&o1, &e1, &l.join("\n")],
    );
    // (#1362) kit run by a GPT cell, in its sandbox: not let write in ctx, it sends from its own temporary folder
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ctx = x.conf.join("ctx");
        let _ = std::fs::create_dir_all(&ctx);
        let mode = |m: u32| std::fs::set_permissions(&ctx, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o555);
        x.log_clear();
        t.hc_on();
        let o = tk(t, &["say", "2", "看稿", "--page", "草圖.html", "--to", "far1/t5", "--json"]);
        t.hc_off();
        mode(0o755);
        let l = t.hc_log();
        let sent = l.iter().find_map(|x| x.strip_prefix("put far1/t5 ")).unwrap_or_default().to_string();
        t.check(
            "task say --page where kit may not write in ctx (a GPT cell's sandbox): sent from a temporary folder, gone after (#1362)",
            o.rc == 0 && !o.has("檔沒送") && sent.contains("/kit-put.") && sent.contains("草圖.html") && !std::path::Path::new(sent.trim()).exists(),
            &[&o, &l.join("\n")],
        );
    }
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "pg1", "要你看：說明頁 1208-1950-三分頁設計稿", "--page", "far1:/home/x/稿.html", "--page", "https://example.com/d/mock/?v=2"]);
    let d = status(t);
    let p = d.at("pending").find_s("id", "pg1").at("pages");
    t.check(
        "pending add --page: pages in status --json (another machine's: <machine>:<path>; a web address: url, path null), and the named one",
        p.at("0").is(r#"{"title":"稿","machine":"far1","path":"/home/x/稿.html","url":null}"#.trim()) && p.at("1.title").is_s("mock") && p.at("1.machine").null() && p.at("1.path").null() && p.at("1.url").is_s("https://example.com/d/mock/?v=2") && p.at("2.title").is_s("1208-1950-三分頁設計稿"),
        &[&format!("{p:?}")],
    );
    t.kit(&["pending", "done", "pg1"]);
    t.w(&c2, &keep);
    x.log_clear();
    let out = tko(t, &["list", "--find", "parser", "--json"]);
    let o2 = tk(t, &["list", "--find", "看一下 #12"]);
    t.check(
        "task list --find: the title or anything said",
        jp(&out).at("tasks").ids("id") == [1] && o2.lines().any(|l| l == "【你開的】#1 [review] 修 parser 的 bug（#my-repo，dev，剛剛）"),
        &[&out, &o2],
    );
    let o1 = tk(t, &["done", "2", "早點寫測試", "--proof", "測過#1"]);
    let o2 = tk(t, &["list"]);
    let o3 = tko(t, &["list", "--all", "--json"]);
    let st = t.kit_out(&["status", "--json"]);
    let ll = cut(&last_line(&c2), &[2, 5]);
    t.check(
        "task done: kept with what to do better, gone from list and status, in list --all",
        o1.rc == 0 && ll == "done\t早點寫測試" && !listed(&o2, 2) && listed(&o2, 3) && jp(&o3).at("tasks").each("state").iter().map(|s| s.s()).collect::<Vec<_>>() == ["doing", "done", "review"] && jp(&st).at("tasks").ids("id") == [3, 1],
        &[&o1, &o2, &o3, &st],
    );
    t.check("task done: the tabs that took it no longer say it in tab.tsv", x.tab_task("t7").is_empty(), &[]);
    let out = tk(t, &["show", "2"]);
    t.check("task show: for people", out.text() == "#2 寫 README\n狀態：done　頻道：#my-repo　接的：dev\n下次怎麼改：早點寫測試\n驗證過：測過#1", &[&out]);
    tt(t, "t7", &["take", "1"]);
    tt(t, "t7", &["take", "1", "--off"]);
    let j = show(t, "1");
    t.check(
        "task take --off: the tab let it go, tab.tsv no longer says it",
        j.at("tabs").is_arr() && j.at("tabs").arr().is_empty() && j.at("agents").is_arr() && j.at("agents").arr().is_empty() && x.tab_task("t7").is_empty(),
        &[],
    );
    t.check("task new --to: a take line for qa in its bound tab", count_in(&x.card(3), "\ttake\tqa\tt8\t") == 1, &[]);
    // ---------- things attached to a task (kit 0.24.0, kit api 1.29): kit note, kit pending; say: the same words twice ----------
    tt(t, "t7", &["take", "1"]);
    t.env("CODEX_THREAD_ID", "th1");
    let out = at_out(t, "t7", &["note", "--json", "改好了；下一步跑測試"]);
    let o2 = at_out(t, "t8", &["note", "--json", "--task", "1", "第二件\n目標：測試"]);
    let o3 = t.kit_out(&["note", "--json", "沒有格子"]);
    let o4 = t.kit(&["note", "--task", "99", "x"]);
    let o5 = t.kit(&["note", "--task", "1"]);
    t.unenv("CODEX_THREAD_ID");
    let (j1, j2, j3) = (jp(&out), jp(&o2), jp(&o3));
    let j = show(t, "1");
    let th = j.at("thread").arr().last().cloned().unwrap_or(J::No);
    t.check(
        "note: the tab's task, or --task: a note line there (two lines kept); --json: task at the end",
        j1.keys().last().map(String::as_str) == Some("task")
            && j1.at("task").is_n(1.0)
            && j2.at("task").is_n(1.0)
            && j2.at("tab").is_s("t8")
            && j3.at("task").null()
            && count_in(&c1, "\tnote\t") == 2
            && count_in(&x.card(3), "\tnote\t") == 0
            && file_lines(&c1).iter().any(|l| l.contains("\tnote\tdev\tt7\t改好了；下一步跑測試\t") && l.ends_with("\tnote\tdev\tt7\t改好了；下一步跑測試\t"))
            && th.at("text").is_s("第二件\n目標：測試")
            && th.at("kind").is_s("note")
            && o4.rc != 0
            && o4.has("沒有任務 #99")
            && o5.rc != 0,
        &[&out, &o2, &o3, &o4, &o5],
    );
    // (#492) a note that starts with a card: 「[#chan #N] …」 that card; a bare 「#N …」 only a card the tab is on (#2, taken
    // before), else (#3: qa's, before t7 wrote on it; #5914: a PR's) the tab's
    // (and task say --if-mine, what a far kit note asks there for a bare 「#N」: only a card the tab is on)
    let m1 = at(t, "t7", &["task", "say", "3", "--kind", "note", "--if-mine", "還不是我的"]);
    t.env("CODEX_THREAD_ID", "th1");
    let l1 = at_out(t, "t7", &["note", "#2 補一句"]);
    let l3 = at_out(t, "t7", &["note", "#3 不是我的卡"]);
    let l2 = at_out(t, "t7", &["note", "[#my-repo #3] 也是這張"]);
    let l4 = at_out(t, "t7", &["note", "#5914 PR 紅了"]);
    t.unenv("CODEX_THREAD_ID");
    let m2 = at(t, "t7", &["task", "say", "3", "--kind", "note", "--if-mine", "寫過了就是"]);
    t.check(
        "task say --if-mine: refused on a card the tab is not on, taken once it is",
        m1.rc != 0 && m1.has("這格不在任務 #3 上") && count_in(&x.card(3), "還不是我的") == 0 && m2.rc == 0 && count_in(&x.card(3), "寫過了就是") == 1,
        &[&m1, &m2],
    );
    t.check(
        "note 「[#chan #N] …」: on card N; bare 「#N …」: on N only when the tab is on it, else the tab's",
        count_in(&x.card(2), "\tnote\t") == 1 && count_in(&x.card(3), "\tnote\t") == 2 && count_in(&c1, "\tnote\t") == 4 && count_in(&c1, "#3 不是我的卡") == 1 && count_in(&c1, "#5914 PR 紅了") == 1,
        &[&l1, &l2, &l3, &l4, &t.read(&x.card(2)), &t.read(&x.card(3))],
    );
    let h = t.read(&x.conf.join("notes/history.tsv"));
    t.check("note: history.tsv as before (7 fields)", h.lines().filter(|l| !l.is_empty()).all(|l| l.split('\t').count() == 7), &[&h]);
    at(t, "t7", &["pending", "add", "--choice", "可以", "--keep", "--id", "a1", "要你同意：上線"]);
    at(t, "t7", &["pending", "add", "--choice", "可以", "--keep", "--id", "a2", "--task", "3", "要你看：私事"]);
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "a3", "沒有任務的"]);
    at(t, "t7", &["pending", "add", "--choice", "可以", "--keep", "--id", "a4", "等一下就拿掉"]);
    let o4 = t.kit(&["pending", "add", "--keep", "--id", "a5", "--task", "99", "x"]);
    let st = t.kit_out(&["status", "--json"]);
    let d = jp(&st);
    let pd = x.conf.join("notes/pending");
    let pa1 = d.at("pending").find_s("id", "a1");
    let k = pa1.keys();
    let tail: Vec<&str> = k.iter().skip(k.len().saturating_sub(16)).map(String::as_str).collect();
    let asks = grep_cut(&c1, "ask", &[2, 3, 4, 5, 6]);
    t.check(
        "pending add: the tab's task, or --task: an ask line; status --json: pending task (then sign) at the end, the cards' asks",
        asks == "ask\tdev\tt7\t要你同意：上線\ta1\nask\tdev\tt7\t等一下就拿掉\ta4"
            && file_lines(&x.card(3)).iter().any(|l| l.ends_with("\task\tdev\tt7\t要你看：私事\ta2"))
            && !pd.join("a5").is_file()
            && o4.rc != 0
            && tail == ["task", "sign", "fyi", "say", "in", "blocking", "default", "auto_at", "pages", "steps", "check", "check_result", "then", "task_title", "task_channel", "no_task"]
            && pa1.at("task").is_n(1.0)
            && d.at("pending").find_s("id", "a2").at("task").is_n(3.0)
            && d.at("pending").find_s("id", "a3").at("task").null()
            && d.at("tasks").find("id", 1.0).at("asks").strs_are(&["a1", "a4"])
            && d.at("tasks").find("id", 3.0).at("asks").strs_are(&["a2"]),
        &[&asks, &o4, &st],
    );
    t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "v1", "--task", "3", "驗收：一"]);
    let o6 = t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "v2", "--task", "3", "驗收：二"]);
    t.kit(&["pending", "add", "--keep", "--id", "v3", "--task", "3", "要你按：信任資料夾"]);
    let o7 = t.kit(&["pending", "add", "--keep", "--id", "v4", "--task", "3", "要你按：信任資料夾（另一格）"]);
    t.kit(&["pending", "add", "--keep", "--id", "v5", "--task", "3", "要你同意：別的事"]);
    t.check(
        "pending add: a second ask with the same label (before ：) on the same card is not asked, the first named; another label is (#152)",
        pd.join("v1").is_file() && !pd.join("v2").exists() && o6.rc == 0 && o6.has("#3 已經有一題「驗收」v1") && pd.join("v3").is_file() && !pd.join("v4").exists() && o7.has("「要你按」v3") && pd.join("v5").is_file(),
        &[&o6, &o7],
    );
    let two = ["sg1", "sg2"].map(|id| t.kit(&["pending", "add", "--keep", "--id", id, "--task", "3", "--sign", "--choice", "執行", &format!("要你簽：跑 {id}.sh")]));
    t.check(
        "pending add: two he signs on the same card, their words alike before ：, are both asked (#1448: the second was not, and its script waited)",
        ["sg1", "sg2"].iter().all(|x| pd.join(x).is_file()) && two.iter().all(|o| o.rc == 0 && !o.has("已經有一題")),
        &[&two[0], &two[1]],
    );
    for x in ["sg1", "sg2"] {
        t.kit(&["pending", "done", x]);
    }
    // (#703) a 驗收 says who ran it, where, and what: none, or one part with nothing after its colon, refused
    let h0 = t.kit(&["pending", "add", "--keep", "--id", "v6", "--task", "3", "驗收：沒寫怎麼驗"]);
    let h1 = t.kit(&["pending", "add", "--keep", "--id", "v6", "--task", "3", "驗收：跑了沒寫", "--how", "身分：t7；在哪：這台；跑了： "]);
    let h2 = t.kit(&["pending", "add", "--keep", "--id", "v6", "--task", "3", "要你驗收：字頭不是驗收"]);
    let (hj, ht) = (status(t), t.kit(&["pending"]));
    t.check(
        "pending add: a 驗收 without --how, or one of 身分／在哪／跑了 empty: refused, says what to write; one with all three: its how in the list and --json (#703)",
        h0.rc != 0 && h0.has("--how") && h1.rc != 0 && h2.rc != 0 && h2.has("--how") && !pd.join("v6").exists()
            && hj.at("pending").find_s("id", "v1").at("how").is_s("身分：t7；在哪：這台；跑了：kit task show")
            && ht.has("怎麼驗的：身分：t7；在哪：這台；跑了：kit task show"),
        &[&h0, &h1, &h2, &ht],
    );
    for v in ["v1", "v3", "v5"] {
        t.kit(&["pending", "done", v]);
    }
    t.hc_on();
    let o1 = t.kit(&["pending", "answer", "a1", "好，上吧"]);
    t.hc_off();
    t.kit(&["pending", "done", "a4"]);
    // "later": kit keeps whole seconds, so a1 again in the second of its old ask line would still be that task's; wait past it
    let at1: i64 = file_lines(&c1).iter().filter(|l| l.split('\t').nth(1) == Some("ask") && l.split('\t').nth(5) == Some("a1")).filter_map(|l| l.split('\t').next()?.parse().ok()).last().unwrap_or(0);
    while now() <= at1 {
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "a1", "同一個名字，沒有任務"]);
    let (j1, j3, st) = (show(t, "1"), show(t, "3"), status(t));
    let pa: Vec<&J> = st.at("pending").arr().iter().filter(|p| p.at("id").is_s("a1")).map(|p| p.at("task")).collect();
    t.check(
        "pending answer: an answer line in the task; answered, done: not in asks; the same id again later: not that task",
        o1.rc == 0 && file_lines(&c1).iter().any(|l| l.contains("\tanswer\t") && l.ends_with("\t好，上吧\ta1\tdecision")) && j1.at("asks").is_arr() && j1.at("asks").arr().is_empty() && j3.at("asks").strs_are(&["a2"]) && pa.len() == 1 && pa[0].null(),
        &[&o1],
    );
    x.log_clear();
    t.hc_on();
    tk(t, &["say", "1", "再一次"]);
    tk(t, &["say", "1", "再一次"]);
    t.hc_off();
    let l = t.hc_log();
    t.check("task say: the same words twice: two keys, both sent", l.iter().filter(|x| x.contains(" t7 [#my-repo #1] 站長問：再一次（")).count() == 2 && keys5(&l) == 2, &[&l.join("\n")]);
    // (#253) words already headed by the card's tag: sent with it once
    x.log_clear();
    t.hc_on();
    tt(t, "t8", &["say", "1", "[#my-repo #1] 回 t7：好"]);
    t.hc_off();
    let l = t.hc_log();
    t.check("task say: words already headed by [#channel #N]: the tag once", l.iter().any(|x| x.contains(" [#my-repo #1] 回 t7：好")) && !l.iter().any(|x| x.contains("[#my-repo #1] [#my-repo #1]")), &[&l.join("\n")]);
    // ---------- actions on a task, woken when what they wait for is done (kit 0.25.0, kit api 1.30) ----------
    let o1 = tko(t, &["act", "1", "寫測試", "--agent", "qa", "--json"]);
    let o2 = tt(t, "t7", &["act", "1", "改程式"]);
    let o3 = tto(t, "t7", &["act", "1", "上線", "--after", "1", "--after", "2", "--after", "1", "--json"]);
    let o4 = tk(t, &["act", "1", "通知 qa", "--agent", "qa", "--after", "2"]);
    let acts = grep_cut(&c1, "act", &[2, 3, 4, 5, 6]);
    t.check(
        "task act: numbered 1, 2, ... in the task, an act line (extra: after|agent)",
        jp(&o1).is(r#"{"id":1,"k":1}"#) && o2.text() == "任務 #1 記下行動 #2：改程式" && jp(&o3).at("k").is_n(3.0) && o4.text() == "任務 #1 記下行動 #4：通知 qa（等 #2 做完）" && acts == "act\t\t\t寫測試\t|qa\nact\tdev\tt7\t改程式\t|\nact\tdev\tt7\t上線\t1,2|\nact\t\t\t通知 qa\t2|qa",
        &[&o1, &o2, &o3, &o4, &acts],
    );
    let e1 = tko(t, &["act", "1", "x", "--after", "5", "--json"]);
    let e2 = tko(t, &["act", "1", "x", "--after", "9", "--json"]);
    let e3 = tk(t, &["act", "1", "x", "--after", "1x"]);
    let e4 = tk(t, &["act", "1", "x", "--agent", "Bad"]);
    let e5 = tko(t, &["act", "1", "9", "done", "--proof", "測過#1", "--json"]);
    let e6 = tk(t, &["act", "1", &zeros()]);
    let e7 = tk(t, &["act", "1"]);
    let e8 = tk(t, &["act", "1", "1", "done", "--proof", "測過#1", "--after", "2"]);
    let e9 = tko(t, &["act", "x", "y", "--json"]);
    t.check(
        "task act: waiting on itself, on one not there, bad numbers, a bad agent, too long, nothing: refused, nothing written",
        code(&e1) == "usage"
            && jp(&e1).at("error.message").s().contains("自己")
            && code(&e2) == "not_found"
            && e1.rc != 0
            && e2.rc != 0
            && e3.rc != 0
            && e3.has("只能是數字")
            && e4.rc != 0
            && e4.has("agent 名稱")
            && e5.rc != 0
            && code(&e5) == "not_found"
            && e6.rc != 0
            && e6.has("太長")
            && e7.rc != 0
            && e8.rc != 0
            && e9.rc != 0
            && code(&e9) == "usage"
            && count_in(&c1, "\tact\t") == 4
            && count_in(&c1, "\tactdone\t") == 0,
        &[&e1, &e2, &e3, &e4, &e5, &e6, &e7, &e8, &e9],
    );
    x.log_clear();
    t.hc_on();
    let out = tko(t, &["act", "1", "1", "done", "--proof", "測過#1", "--json"]);
    t.hc_off();
    let l = t.hc_log();
    let ll = cut(&last_line(&c1), &[2, 5, 6]);
    t.check(
        "task act K done: an actdone line; one that also waits for another not done is not woken; what is still queued for it dropped (hc unqueue)",
        jp(&out).is(r#"{"id":1,"k":1,"woken":[]}"#) && !l.iter().any(|x| x.starts_with("send ")) && l.iter().any(|x| x == "unqueue t8 --key task:1:act:1") && ll == "actdone\t寫測試\t1",
        &[&out, &l.join("\n"), &ll],
    );
    t.hc_on();
    let out = tto(t, "t7", &["act", "1", "2", "done", "--proof", "測過#1", "--json"]);
    t.hc_off();
    let l = t.hc_log();
    let c = file_lines(&c1);
    t.check(
        "task act K done: wakes each that waits only for done ones: its own tab, else the tab bound to its agent, over hc; a notice line each",
        jp(&out).is(r#"{"id":1,"k":2,"woken":[{"k":3,"agent":"dev","tab":"t7","sent":true},{"k":4,"agent":"qa","tab":"t8","sent":true}]}"#)
            && l.iter().filter(|x| x.starts_with("send ")).count() == 2
            && l.iter().any(|x| x == "send --json --queue --key task:1:act:3 --ttl 21600 t7 [#my-repo #1] 輪到你了：上線（等的 #2 做完了；結果：測過#1）")
            && l.iter().any(|x| x.contains(" t8 [#my-repo #1] 輪到你了：通知 qa（等的 #2 做完了；結果：測過#1）"))
            && c.iter().any(|x| x.contains("\tnotice\t") && x.ends_with("\t叫醒 dev 做行動 #3：上線\tdev"))
            && c.iter().any(|x| x.contains("\tnotice\t") && x.ends_with("\t叫醒 qa 做行動 #4：通知 qa\tqa")),
        &[&out, &l.join("\n")],
    );
    let o1 = tko(t, &["act", "1", "2", "done", "--proof", "測過#1", "--json"]);
    tk(t, &["act", "1", "收尾", "--agent", "nobody", "--after", "3"]);
    t.hc_on();
    let o2 = tt(t, "t7", &["act", "1", "3", "done", "--proof", "測過#1"]);
    t.hc_off();
    let l = t.hc_log();
    t.check(
        "task act K done: twice: exists; woken with no tab: not sent, still noted",
        o1.rc != 0 && code(&o1) == "exists" && o2.text() == "任務 #1 的行動 #3 做完了：上線\n  輪到行動 #5（nobody）：收尾（沒送到）" && l.iter().filter(|x| x.starts_with("send ")).count() == 2 && file_lines(&c1).iter().any(|x| x.ends_with("\t叫醒 nobody 做行動 #5：收尾\tnobody")),
        &[&o1, &o2, &l.join("\n")],
    );
    tk(t, &["act", "3", "私下做"]);
    let (j, st, j3) = (show(t, "1"), status(t), show(t, "3"));
    let a = j.at("acts");
    let k = j.keys();
    let t1 = st.at("tasks").find("id", 1.0);
    let t3 = st.at("tasks").find("id", 3.0);
    t.check(
        "task show --json, status --json: acts after asks (status: none for a private one)",
        k.get(14..16) == Some(&["asks".to_string(), "acts".to_string()][..])
            && a.arr().iter().all(|x| x.keys_are(ACT))
            && a.arr().iter().map(|x| x.at("done").t()).collect::<Vec<_>>() == [true, true, true, false, false]
            && a.arr().iter().all(|x| matches!(x.at("done"), J::Bool(_)))
            && a.at("2.after").is("[1,2]")
            && a.at("0.after").is("[]")
            && a.each("agent").iter().map(|x| x.s()).collect::<Vec<_>>() == ["qa", "dev", "dev", "qa", "nobody"]
            && a.at("0.at").n() > 1e12
            && j.at("thread").arr().last().is_some_and(|e| e.at("kind").is_s("notice"))
            && t1.at("acts").arr().len() == 5
            && t3.at("acts").is("[]")
            && j3.at("acts").each("text").iter().map(|x| x.s()).collect::<Vec<_>>() == ["私下做"]
            && j3.at("acts.0.agent").null(),
        &[&format!("{j:?}")],
    );
    let out = tk(t, &["show", "1"]);
    t.check(
        "task show: the actions for people",
        ["行動 #1：寫測試（qa，做完了，驗證過：測過#1）", "行動 #3：上線（dev，等 #1、#2，做完了，驗證過：測過#1）", "行動 #5：收尾（nobody，等 #3）"].iter().all(|w| out.lines().any(|l| l == *w)),
        &[&out],
    );
    // a big card folds what is done and the old thread unless --all; --act K is that one action (#377)
    let bn = jp(&tko(t, &["new", "大卡", "--json"])).at("id").n().to_string();
    for k in 1..=12 {
        tko(t, &["act", &bn, &format!("事 {k}"), "--agent", "qa"]);
    }
    for k in 1..=11 {
        tko(t, &["act", &bn, &k.to_string(), "done", "--proof", "測過#1"]);
    }
    for k in 1..=41 {
        tko(t, &["say", &bn, &format!("話 {k}")]);
    }
    let (sh, sa, s8, s99) = (tk(t, &["show", &bn]), tk(t, &["show", &bn, "--all"]), tk(t, &["show", &bn, "--act", "#8"]), tk(t, &["show", &bn, "--act", "99"]));
    let has = |o: &Out, w: &str| o.lines().any(|l| l.contains(w));
    let ends = |o: &Out, w: &str| o.lines().any(|l| l.ends_with(w));
    t.check(
        "task show on a big card: done actions and the old thread folded, --all shows all, --act K that one",
        !has(&sh, "事 1（") && has(&sh, "行動 #12：事 12（qa）") && has(&sh, &format!("  11 個做完的行動沒列（kit task show {bn} --all 看全部，--act K 看一項）"))
            && has(&sh, &format!("則較早的討論沒列（kit task show {bn} --all 看全部）")) && !ends(&sh, "：話 1") && ends(&sh, "：話 41")
            && has(&sa, "行動 #1：事 1（qa，做完了") && ends(&sa, "：話 1") && !has(&sa, "沒列")
            && has(&s8, "行動 #8：事 8（qa，做完了") && !has(&s8, "行動 #12") && !has(&s8, "：話")
            && has(&s99, "沒有行動 #99：這張卡有 12 項"),
        &[&sh, &s8, &s99],
    );
    // ---------- meetings on a task (kit 0.27.0, kit api 1.32) ----------
    x.log_clear();
    t.hc_on();
    let out = tko(t, &["meet", "1", "--with", "qa,dev,nobody,qa", "用 A 還是 B？", "--json"]);
    t.hc_off();
    let l = t.hc_log();
    let m = grep_cut(&c1, "meet", &[2, 5, 6]);
    t.check(
        "task meet: a meet line (extra: the agents, each once), the question to each agent's tab over hc with one key; no tab: not sent",
        jp(&out).is(r#"{"id":1,"meet":1,"sent":[{"agent":"qa","tab":"t8","sent":true},{"agent":"dev","tab":"t7","sent":true},{"agent":"nobody","tab":null,"sent":false}]}"#)
            && m == "meet\t用 A 還是 B？\tqa,dev,nobody"
            && wc_l(&x.fhc.join("log")) == 2
            && l.iter().any(|x| key_line(x, "send --json --queue --key task:1:", " t8 [#my-repo #1] 開會：用 A 還是 B？請用 kit task say 1 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。沒有終端機就用 kit-task 的 reply，卡號 1。"))
            && l.iter().any(|x| x.contains(" t7 [#my-repo #1] 開會："))
            && keys5(&l) == 1,
        &[&out, &m, &l.join("\n")],
    );
    x.log_clear();
    t.hc_on();
    let out = tt(t, "t7", &["meet", "1", "--with", "dev", "--", "-x 要不要"]);
    t.hc_off();
    let raw = t.read(&x.fhc.join("log"));
    t.check("task meet: not to the tab that runs it; after --: a topic starting with -; 。 added after the topic", out.text() == "任務 #1 開了會議 #2：-x 要不要\n  問 dev（沒送到）" && raw.is_empty(), &[&out, &raw]);
    tt(t, "t8", &["say", "1", "選 A"]);
    tt(t, "t8", &["say", "1", "真的選 A"]);
    tt(t, "t7", &["say", "1", "巡邏：不算"]);
    let out = tko(t, &["show", "1", "--json"]);
    let j = jp(&out);
    let m = j.at("meets");
    t.check(
        "task show --json: meets after acts; replies: the agents asked that said a reply after it (each once; a patrol line not)",
        j.keys().get(15..17) == Some(&["acts".to_string(), "meets".to_string()][..])
            && m.arr().iter().all(|x| x.keys_are(MEET))
            && m.at("0.at").n() > 1e12
            && m.arr().len() == 2
            && m.at("0.m").is_n(1.0)
            && m.at("0.topic").is_s("用 A 還是 B？")
            && m.at("0.with").strs_are(&["qa", "dev", "nobody"])
            && m.at("0.open").t()
            && m.at("0.replies").is_n(1.0)
            && m.at("1.m").is_n(2.0)
            && m.at("1.topic").is_s("-x 要不要")
            && m.at("1.with").strs_are(&["dev"])
            && m.at("1.open").t()
            && m.at("1.replies").is_n(0.0),
        &[&out],
    );
    let o1 = tk(t, &["meet", "1", "--close", "選 A"]);
    let o2 = tko(t, &["meet", "1", "--close", "--json", "--", "-第一個也結"]);
    let o3 = tko(t, &["meet", "1", "--close", "沒有了", "--json"]);
    let me = grep_cut(&c1, "meetend", &[2, 5, 6]);
    t.check(
        "task meet --close: the latest open meeting, a meetend line (extra: its number); none open: not_found",
        o1.text() == "任務 #1 會議 #2 的結論：選 A" && jp(&o2).is(r#"{"id":1,"meet":1}"#) && o3.rc != 0 && code(&o3) == "not_found" && me == "meetend\t選 A\t2\nmeetend\t-第一個也結\t1",
        &[&o1, &o2, &o3, &me],
    );
    tt(t, "t7", &["say", "1", "晚到的看法"]);
    let out = tk(t, &["show", "1"]);
    t.check(
        "task show: the meetings for people (a reply after the conclusion: not counted)",
        out.lines().any(|l| l == "會議 #1：用 A 還是 B？（qa、dev、nobody；回了 1/3；已結論）") && out.lines().any(|l| l == "會議 #2：-x 要不要（dev；回了 0/1；已結論）"),
        &[&out],
    );
    x.log_clear();
    t.hc_on();
    let out = tko(t, &["meet", "2", "--with", "qa,mach/t9", "跨機器看稿", "--json"]);
    t.hc_off();
    t.env("KIT_TAB", "mach/t9");
    tk(t, &["say", "2", "看過了", "--kind", "reply"]);
    t.unenv("KIT_TAB");
    let l = t.hc_log();
    let s2 = tk(t, &["show", "2"]);
    t.check(
        "task meet: a tab on another machine (machine/tab) is asked, sent to it, and its reply counts",
        jp(&out).at("sent.1").is(r#"{"agent":"mach/t9","tab":"mach/t9","sent":true}"#) && l.iter().any(|x| x.contains("mach/t9")) && s2.has("回了 1/2"),
        &[&out, &s2],
    );
    tk(t, &["meet", "2", "--close", "看完"]);
    let n0 = wc_l(&c1);
    let e1 = tko(t, &["meet", "1", "--with", "Bad", "x", "--json"]);
    let e2 = tk(t, &["meet", "1", "--with", "a,,b", "x"]);
    let e3 = tk(t, &["meet", "1", "--with", "a,b,c,d,e,f,g", "x"]);
    let e4 = tk(t, &["meet", "1", "x"]);
    let e5 = tko(t, &["meet", "1", "--with", "a", &zeros(), "--json"]);
    let e6 = tk(t, &["meet", "1", "--with", "a"]);
    let e7 = tk(t, &["meet", "1", "--close", "--with", "a", "x"]);
    let e8 = tko(t, &["meet", "x", "--with", "a", "y", "--json"]);
    let e9 = tko(t, &["meet", "1", "--close", &zeros(), "--json"]);
    let e10 = tk(t, &["meet", "1", "--with", "a b", "x"]);
    t.check(
        "task meet: a bad or empty agent name, 7 agents, no --with, too long, no topic, --close with --with, a bad number, a long conclusion: refused, nothing written",
        code(&e1) == "usage"
            && jp(&e1).at("error.message").s().contains("Bad")
            && e1.rc != 0
            && e2.rc != 0
            && e2.has("agent 名稱")
            && e3.rc != 0
            && e3.has("1 到 6 個")
            && e4.rc != 0
            && e4.has("用法")
            && e5.rc != 0
            && code(&e5) == "too-long"
            && e6.rc != 0
            && e7.rc != 0
            && e8.rc != 0
            && code(&e8) == "usage"
            && e9.rc != 0
            && code(&e9) == "too-long"
            && e10.rc != 0
            && wc_l(&c1) == n0,
        &[&e1, &e2, &e3, &e4, &e5, &e6, &e7, &e8, &e9, &e10],
    );
    tk(t, &["meet", "3", "--with", "qa", "私下開會"]);
    let (st, j3) = (status(t), show(t, "3"));
    t.check(
        "status --json: a private one's meets: []; show: there",
        st.at("tasks").find("id", 3.0).at("meets").is("[]") && st.at("tasks").find("id", 1.0).at("meets").ids("m") == [1, 2] && j3.at("meets").each("topic").iter().map(|x| x.s()).collect::<Vec<_>>() == ["私下開會"],
        &[],
    );
    let hp = t.kit(&["help"]);
    t.check("help: kit task meet", hp.lines().any(|l| l.starts_with("  kit task meet <編號> --with ")) && hp.lines().any(|l| l.starts_with("  kit task meet <編號> --close ")), &[&hp]);
    let api = t.kit_out(&["api"]);
    t.check("api: 1.77", api.text() == "1.77", &[&api]);
    // a tab on another machine (kit-relay) marks done only an action given to it
    let fr = new_id(t, &["別台標做完"]);
    tk(t, &["act", &fr, "給別台", "--agent", "mach/t9"]);
    tk(t, &["act", &fr, "給 qa", "--agent", "qa"]);
    t.env("KIT_TAB", "mach/t9");
    let fo1 = tko(t, &["act", &fr, "2", "done", "--proof", "看過#1", "--json"]);
    let fo2 = tk(t, &["act", &fr, "1", "done", "--proof", "看過#1"]);
    t.unenv("KIT_TAB");
    t.check(
        "task act K done from another machine's tab: only an action given to it (else usage, nothing written)",
        fo1.rc != 0 && code(&fo1) == "usage" && jp(&fo1).at("error.message").s().contains("只能標派給自己") && fo2.rc == 0 && count_in(&x.card(&fr), "\tactdone\t") == 1,
        &[&fo1, &fo2],
    );
    let fa = tk(t, &["act", &fr, "等別台回", "--wait", "ask:mach/t9"]);
    t.env("KIT_TAB", "mach/t9");
    t.kit(&["task", "say", &fr, "--kind", "reply", "--answers", "3", "好了"]);
    t.unenv("KIT_TAB");
    let w = show(t, &fr).at("acts.2.wait").clone();
    t.check(
        "--wait ask:<machine>/<tab>: taken; that tab's reply on the card answering it (--answers 3) meets it (answered)",
        fa.rc == 0 && w.at("kind").is_s("ask") && w.at("key").is_s("mach/t9") && w.at("met.result").is_s("answered"),
        &[&fa, &format!("{w:?}")],
    );
    // ---------- what is left for this tab before it stops; Claude's Stop hook (kit 0.27.1, kit api 1.34) ----------
    let t9 = x.conf.join("tabs/t9/tab.tsv");
    t.w(&t9, "agent\tops\n");
    let n = new_id(t, &["收尾的"]);
    let m = new_id(t, &["沒接的"]);
    tk(t, &["act", &m, "沒接的行動", "--agent", "ops"]);
    t.w(&t9, format!("{}task\t{m}\n", t.read(&t9)));
    let o1 = tt(t, "t9", &["stopcheck"]);
    tk(t, &["act", &m, "1", "done", "--proof", "測過#1"]); // (its --agent ops: listed on any card)
    tt(t, "t9", &["take", &n]);
    tk(t, &["act", &n, "給 ops", "--agent", "ops"]);
    tt(t, "t9", &["act", &n, "自己記的"]);
    tk(t, &["act", &n, "給別人", "--agent", "qa"]);
    tk(t, &["act", &n, "還在等", "--agent", "ops", "--after", "1"]);
    tk(t, &["meet", &n, "--with", "ops,qa", "選哪個？"]);
    let o2 = tt(t, "t9", &["stopcheck"]);
    let o3 = tto(t, "t9", &["stopcheck", "--json"]);
    let o4 = tko(t, &["stopcheck", "--json"]);
    let o5 = tt(t, "t9", &["stopcheck", "x"]);
    t.check(
        "task stopcheck: the tab's tasks (taken, or tab.tsv's task): its agent's actions and its own with no --agent that can start, open meetings its agent has not replied to",
        o1.text() == format!("任務 #{m} 還有：行動 #1 沒接的行動")
            && o2.rc == 0
            && o2.text() == format!("任務 #{n} 還有：行動 #1 給 ops\n任務 #{n} 還有：行動 #2 自己記的\n任務 #{n} 會議 #1 等你回覆：選哪個？")
            && jp(&o3).is(&format!(r#"{{"left":[{{"id":{n},"kind":"act","k":1,"text":"給 ops"}},{{"id":{n},"kind":"act","k":2,"text":"自己記的"}},{{"id":{n},"kind":"meet","m":1,"text":"選哪個？"}}]}}"#))
            && o4.rc == 0
            && o4.text() == "{\"left\": []}"
            && o5.rc != 0,
        &[&o1, &o2, &o3, &o4, &o5],
    );
    let hin = r#"{"session_id":"s","stop_hook_active":false}"#;
    let h1 = hook(t, "t9", hin);
    let h2 = hook(t, "t9", hin);
    let why = format!("這格還有任務上的事沒做完：任務 #{n} 還有：行動 #1 給 ops；任務 #{n} 還有：行動 #2 自己記的；任務 #{n} 會議 #1 等你回覆：選哪個？做完用 kit task act N k done --proof \"跑了什麼、看到什麼\" 標掉（目標卡：做到完成條件，kit task done N … --proof …）；真的要等，用 kit task act N k --wait 種類:鍵 記下等什麼（ci:<sha>、pr:<號碼>、review:<sha>、ask:<題名或格>、time:<HH:MM>、on:subagent-<Agent 工具給的 agentId>（背景助手做完自動到）、on:<名字>（背景 shell 指令後面加 ; kit event on <名字> done）；到了 kit 叫醒你），等別人就用 kit task say N 說等誰，再停。不用等的事直接做，不要拿 time: 當佔位。");
    let j = jp(&h1);
    t.check(
        "task stopcheck --hook: blocks the stop once (JSON decision block, the lines and what to do), not again for the same things left",
        h1.rc == 0 && j.at("decision").is_s("block") && j.at("reason").is_s(&why) && h2.text().is_empty() && file_lines(&t9).iter().any(|l| *l == format!("stopcheck\t{n}:act:1,{n}:act:2,{n}:meet:1")),
        &[&h1, &h2, &t.read(&t9)],
    );
    // (#854) a cell whose tools.only has no way to mark: not asked to; with kit-task's done: asked (t9's own stopcheck kept: another tab's key)
    let tf = t9.to_string_lossy().into_owned();
    let keep = std::fs::read_to_string(&t9).unwrap_or_default();
    let bare: String = keep.lines().filter(|l| !l.starts_with("stopcheck\t")).map(|l| format!("{l}\n")).collect();
    t.w(&tf, bare.clone());
    t.env("KIT_ONLY", "mcp__x__next_job,mcp__x__finish_job");
    let g1 = hook(t, "t9", hin);
    t.env("KIT_ONLY", "mcp__x__next_job,mcp__kit-task__done");
    let g2 = hook(t, "t9", hin);
    t.unenv("KIT_ONLY");
    t.w(&tf, keep);
    t.check("task stopcheck --hook: a cell with no way to mark an action (KIT_ONLY) is not blocked, one with kit-task's done is (#854)", g1.rc == 0 && g1.text().is_empty() && jp(&g2).at("decision").is_s("block"), &[&g1, &g2]);
    tk(t, &["act", &n, "1", "done", "--proof", "測過#1"]);
    let h3 = hook(t, "t9", hin);
    let h4 = hook(t, "t9", hin);
    let j = jp(&h3);
    t.check(
        "task stopcheck --hook: what is left changed (an action woken): blocks again, once",
        j.at("decision").is_s("block") && j.at("reason").s().contains("行動 #4 還在等") && !j.at("reason").s().contains("行動 #1 ") && h4.text().is_empty(),
        &[&h3, &h4],
    );
    tt(t, "t9", &["say", &n, "選 A"]);
    tk(t, &["act", &n, "2", "done", "--proof", "測過#1"]);
    tk(t, &["act", &n, "4", "done", "--proof", "測過#1"]);
    let h5 = hook(t, "t9", hin);
    let s9 = tt(t, "t9", &["stopcheck"]);
    t.check(
        "task stopcheck --hook: nothing left: no block, the key cleared",
        h5.rc == 0 && h5.text().is_empty() && file_lines(&t9).iter().any(|l| l == "stopcheck\t") && s9.text().is_empty(),
        &[&h5, &s9],
    );
    t.w(&x.tk.join("tr.jsonl"), "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"做好了\\n要不要合併？\"}]}}\n");
    x.log_clear();
    t.hc_on();
    t.env("CLAUDECODE", "1");
    hook(t, "t9", &format!("{{\"session_id\":\"s\",\"transcript_path\":\"{}\"}}", x.tk.join("tr.jsonl").display()));
    t.unenv("CLAUDECODE");
    t.hc_off();
    let l = t.hc_log();
    t.check("task stopcheck --hook in Claude: what it last said (its transcript, the line that asks) kept on its terminal: hc report --said", l.iter().any(|x| x == "report idle --app claude-code --said 要不要合併？"), &[&l.join("\n")]);
    // (#955) a permission prompt Herdr never heard of (Windows' own ConPTY): blocked said while it is on the screen, working again
    // once it is gone, allowed or refused; none on the screen, or Claude's own word that it waits: nothing said
    let fh = t.task_dir().join("fakehc");
    let mut seen = Vec::new();
    t.hc_on();
    t.env("HC_TERMINAL_ID", "t9");
    for (st, screens, min, miss) in [
        ("working", "Do you want to proceed?\nDo you want to proceed?\n❯ \n", "1", ""),
        ("working", "❯ \n", "0", ""),
        ("blocked", "Do you want to proceed?\n", "0", ""),
        ("working", "Do you want to proceed?\n❯ \n", "1", "011"), // (Herdr's core restarts meanwhile: hc gives nothing twice)
    ] {
        t.w(&fh.join("miss"), miss);
        t.w(&fh.join("state"), st);
        t.w(&fh.join("screens"), screens);
        t.env("KIT_PROMPT_MIN", min);
        x.log_clear();
        t.kit(&["office", "patrol", "--stuck-at", "t9"]);
        seen.push(t.hc_log().into_iter().filter(|l| l.starts_with("report ")).collect::<Vec<_>>().join("｜"));
    }
    for k in ["HC_TERMINAL_ID", "KIT_PROMPT_MIN"] {
        t.unenv(k);
    }
    t.hc_off();
    for f in ["state", "screens", "miss"] {
        let _ = std::fs::remove_file(fh.join(f));
    }
    t.check(
        "office patrol --stuck-at: Claude at a permission prompt Herdr has at working: blocked said, working again once the prompt is gone from the screen (Esc runs no hook); no prompt there, or Claude said so itself: nothing (#955)",
        seen == ["report blocked --app claude-code｜report working --app claude-code", "", "", "report blocked --app claude-code｜report working --app claude-code"],
        &[&seen.join("\n")],
    );
    let g = new_id(t, &["給格子的"]);
    tt(t, "t9", &["take", &g]);
    tk(t, &["act", &g, "給這格的", "--agent", "t9"]);
    let o6 = tt(t, "t9", &["stopcheck"]);
    t.check("task stopcheck: an action given to the tab by its id (--agent t9) is the tab's too", o6.lines().any(|l| l == format!("任務 #{g} 還有：行動 #1 給這格的")), &[&o6]);
    // ---------- --agent / --to a bare tab id hc here does not know: not taken, which machine has it (kit 0.32.2) ----------
    let rh = x.tk.join("rhc");
    t.w(&rh.join("hc"), "#!/bin/sh\ncase \"$1 $2\" in\n\"machine ls\") echo '{\"machines\":[{\"name\":\"off\",\"state\":\"disconnected\"},{\"name\":\"home\",\"state\":\"connected\"}]}';;\n\"get home/t77\") echo \"{}\";;\n*) exit 3;;\nesac\n");
    t.run("chmod", &["+x", &rh.join("hc").to_string_lossy()]);
    let rhp = rh.as_path();
    let q = new_id(t, &["叫得到嗎"]);
    let cq = x.card(&q);
    let nl = wc_l(&cq);
    let r1 = rhk(t, rhp, &["act", &q, "給別台的", "--agent", "t77"]);
    let r2 = rhk(t, rhp, &["say", &q, "問", "--to", "t78"]);
    let r3 = rhk(t, rhp, &["act", &q, "給這格", "--agent", "t9"]);
    let r4 = rhk(t, rhp, &["act", &q, "給角色", "--agent", "herdr-design"]);
    t.check(
        "task act/say: a bare tab id hc does not know is not taken (which connected machine has it); a tab here, a role name: taken",
        r1.rc != 0 && r1.text() == "kit: 叫不到 t77：這台的 hc 沒有這一格，是不是 home/t77？（別台的格子寫 機器/格子）" && r2.rc != 0 && r2.text() == "kit: 叫不到 t78：這台的 hc 沒有這一格（別台的格子寫 機器/格子）" && r3.rc == 0 && r4.rc == 0 && wc_l(&cq) == nl + 2,
        &[&r1, &r2, &r3, &r4],
    );
    let r8 = rhk(t, rhp, &["act", &q, "等兩審", "--agent", "t10v/t2j"]);
    t.check(
        "task act --agent <cell>/<cell> (two cells written as one, #492): not taken, said why",
        r8.rc != 0 && r8.text() == "kit: 叫不到 t10v/t2j：這台的 hc 沒有這一格：t10v 是格不是機器；一項派一格，要兩格就各開一項（別台的格子寫 機器/格子）" && wc_l(&cq) == nl + 2,
        &[&r8],
    );
    let pd = x.conf.join("notes/pending");
    t.w(&pd.join("t1d-26"), ""); // (a question's name: one waiting here, 0.32.40)
    let r5 = rhk(t, rhp, &["act", &q, "等別台", "--wait", "ask:t77"]);
    let r6 = rhk(t, rhp, &["act", &q, "等題", "--wait", "ask:t1d-26"]);
    let r7 = rhk(t, rhp, &["act", &q, "等那台", "--wait", "ask:home/t77"]);
    t.check(
        "task act --wait ask:<bare tab id> hc does not know: not taken (which machine has it); a pending's name, <machine>/<tab>: taken (kit 0.32.10)",
        r5.rc != 0 && r5.text() == "kit: 叫不到 ask:t77：這台的 hc 沒有這一格，是不是 home/t77？（別台的格子寫 ask:機器/格子）" && r6.rc == 0 && r7.rc == 0,
        &[&r5, &r6, &r7],
    );
    t.w(&pd.join("q-confirm-8"), "");
    let rhp2 = |t: &mut Ctx, a: &[&str]| {
        let mut v = vec!["task"];
        v.extend_from_slice(a);
        let sys: Vec<std::path::PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
        let p = |first: Vec<std::path::PathBuf>| std::env::join_paths(first.into_iter().chain(sys.iter().cloned())).unwrap_or_default();
        t.env("PATH", p(vec![rh.clone(), t.bin(), t.fakes()]));
        let o = t.kit2(&v); // (2>&1 >/dev/null: its stderr)
        t.env("PATH", p(vec![t.bin(), t.fakes()]));
        o
    };
    let k1 = rhp2(t, &["act", &q, "等沒人送的", "--wait", "ask:nobody-key"]);
    let k3 = rhp2(t, &["act", &q, "等掛的題", "--wait", "ask:q-confirm-8"]);
    let k4 = rhp2(t, &["act", &q, "等這格", "--wait", "ask:t9"]);
    t.check(
        "task act --wait ask:<key> not a pending here, not a tab or agent: refused (kit 0.32.40, t1j); a pending here: taken, no word; a tab: taken, told of the action given to it (kit 0.32.10, #377; the tab itself is told, 9858d8c)",
        k1.rc != 0
            && k1.err.trim_end_matches('\n') == "kit: ask:nobody-key 不是待答的題（kit pending），也不是叫得到的格或 agent：等不到。等站長答題先 kit pending add --id nobody-key 掛題；等別台的格寫 ask:機器/格子"
            && k3.err.is_empty()
            && k4.err.contains("kit: 提醒：行動 #1 是給 t9 的，它標完成不算回答")
            && !k4.err.contains("等不到"),
        &[&k1.err, &k3.err, &k4.err],
    );
    let hp = t.kit(&["help"]);
    t.check("help: kit task stopcheck", hp.lines().any(|l| l.starts_with("  kit task stopcheck ")), &[&hp]);
    // ---------- an action given to this tab on a task another tab took: in its stopcheck too (kit 0.31.3) ----------
    t.w(&x.conf.join("tabs/t11/tab.tsv"), "agent\taa\n");
    t.w(&x.conf.join("tabs/t12/tab.tsv"), "agent\tbe\n");
    let a = new_id(t, &["A 接的"]);
    tt(t, "t11", &["take", &a]);
    tk(t, &["act", &a, "給 B 的", "--agent", "be"]);
    tk(t, &["act", &a, "先做"]);
    tk(t, &["act", &a, "B 接著做", "--agent", "t12", "--after", "2"]);
    tk(t, &["act", &a, "B 等 CI", "--agent", "be", "--wait", "ci:abcdef1234"]);
    tt(t, "t12", &["act", &a, "B 記的沒 --agent"]);
    let o1 = tt(t, "t12", &["stopcheck"]);
    let o2 = tto(t, "t12", &["stopcheck", "--json"]);
    let h1 = hook(t, "t12", "{}");
    let j = jp(&h1);
    t.check(
        "task stopcheck: an action given to this tab (its agent, or its tab id) on a task another tab took; not one with its after not done, one waiting, one it wrote with no --agent; --hook blocks",
        o1.text() == format!("任務 #{a} 還有：行動 #1 給 B 的") && jp(&o2).is(&format!(r#"{{"left":[{{"id":{a},"kind":"act","k":1,"text":"給 B 的"}}]}}"#)) && j.at("decision").is_s("block") && j.at("reason").s().starts_with(&format!("這格還有任務上的事沒做完：任務 #{a} 還有：行動 #1 給 B 的。做完用")),
        &[&o1, &o2, &h1],
    );
    tk(t, &["act", &a, "1", "done", "--proof", "測過#1"]);
    let o3 = tt(t, "t12", &["stopcheck"]);
    t.hc_on();
    tk(t, &["act", &a, "2", "done", "--proof", "測過#1"]);
    t.hc_off();
    let o4 = tt(t, "t12", &["stopcheck"]);
    tk(t, &["act", &a, "3", "done", "--proof", "測過#1"]);
    let o5 = tt(t, "t12", &["stopcheck"]);
    t.check(
        "task stopcheck (another tab's task): done: not listed; its after done: listed; nothing left but a wait: none",
        o3.text().is_empty() && o4.text() == format!("任務 #{a} 還有：行動 #3 B 接著做") && o5.text().is_empty(),
        &[&o3, &o4, &o5],
    );
    // ---------- an action given to a tab by its id: woken, patrol nudges go to that tab (kit 0.29.0, kit api 1.36) ----------
    x.log_clear();
    let g = new_id(t, &["等格子的"]);
    tk(t, &["act", &g, "先做"]);
    tk(t, &["act", &g, "給 t9 的", "--agent", "t9", "--after", "1"]);
    tk(t, &["act", &g, "給遠端的", "--agent", "far1/t5", "--after", "1"]);
    let o1 = tk(t, &["act", &g, "壞的", "--agent", "far1/../x"]);
    t.hc_on();
    let out = tko(t, &["act", &g, "1", "done", "--proof", "測過#1", "--json"]);
    t.hc_off();
    let l = t.hc_log();
    t.check(
        "task act --agent <tab id> or <machine>/<tab>: K done wakes that tab over hc; a bad one refused",
        o1.rc != 0
            && jp(&out).at("woken").is(r#"[{"k":2,"agent":"t9","tab":"t9","sent":true},{"k":3,"agent":"far1/t5","tab":"far1/t5","sent":true}]"#)
            && l.iter().any(|x| x.contains(&format!(" t9 [#my-repo #{g}] 輪到你了：給 t9 的")))
            && l.iter().any(|x| x.contains(&format!(" far1/t5 [#my-repo #{g}] 輪到你了：給遠端的"))),
        &[&o1, &out, &l.join("\n")],
    );
    let h = new_id(t, &["巡邏遠端"]);
    tk(t, &["act", &h, "前一步"]);
    tk(t, &["act", &h, "卡住的", "--agent", "far1/t5", "--after", "1"]);
    tk(t, &["act", &h, "1", "done", "--proof", "測過#1"]);
    x.log_clear();
    t.hc_on();
    t.kit(&["office", "patrol", "--nudge", "--idle", "0"]);
    t.hc_off();
    let l = t.hc_log();
    let ll = last_line(&x.card(&h));
    t.check(
        "office patrol --nudge: an action waiting to start: said to whose it is (--agent far1/t5)",
        l.iter().any(|x| x.contains(&format!(" far1/t5 [#my-repo #{h}] 巡邏：等的行動都做完了還沒開始，現在卡在哪？"))) && ll.contains("\treply\t") && ll.ends_with("\t巡邏：等的行動都做完了還沒開始，現在卡在哪？\tfar1/t5"),
        &[&l.join("\n"), &ll],
    );
    // (#385 行動 73) the card shows it as kit's, not 「你」 (every reader took it as their own)
    let sh = tk(t, &["show", &h]);
    t.check(
        "office patrol --nudge: task show names it kit's line, not 你",
        sh.has(" kit：巡邏：等的行動都做完了還沒開始，現在卡在哪？") && !sh.has(" 你：巡邏："),
        &[&sh],
    );
    tk(t, &["act", &g, "3", "done", "--proof", "測過#1"]);
    tk(t, &["act", &h, "2", "done", "--proof", "測過#1"]); // (far1/t5's: would be in its stopcheck below too)
}

/// PATH="$RH:$PATH" tk ARGS (2>&1): the hc in RH (one that knows machine ls and home/t77) before any other; PATH back to
/// ctx's (bin, fakes, then the runner's)
fn rhk(t: &mut Ctx, rh: &std::path::Path, a: &[&str]) -> Out {
    let sys: Vec<std::path::PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let p = |first: Vec<std::path::PathBuf>| std::env::join_paths(first.into_iter().chain(sys.iter().cloned())).unwrap_or_default();
    t.env("PATH", p(vec![rh.to_path_buf(), t.bin(), t.fakes()]));
    let o = tk(t, a);
    t.env("PATH", p(vec![t.bin(), t.fakes()]));
    o
}

// ---------- Windows: tests/ps/task.ps1 ----------
/// a JSON array's values joined by , as PowerShell's -join ',' shows them (True, False; null: "")
fn pj(j: &J) -> String {
    j.arr().iter().map(|v| match v {
        J::Str(s) => s.clone(),
        J::Num(n) => format!("{n}"),
        J::Bool(true) => "True".into(),
        J::Bool(false) => "False".into(),
        _ => String::new(),
    }).collect::<Vec<_>>().join(",")
}
fn has(p: &std::path::Path, s: &str) -> bool {
    std::fs::read_to_string(p).unwrap_or_default().contains(s)
}
fn ps(t: &mut Ctx, x: &Tk) {
    let c1 = x.card(1);
    let card = CARD.join(",");
    let show_keys = card_show().join(",");
    let keys = |j: &J| j.keys().join(",");
    let o1 = tk(t, &["new", "修 parser 的 bug"]);
    let j = jp(&tko(t, &["new", "--json", "寫 README"]));
    t.check(
        "task new: numbered 1 then 2, the channel from the git repo name",
        o1.rc == 0 && o1.text() == "開了任務 #1：修 parser 的 bug" && j.at("id").is_n(2.0) && j.at("channel").is_s("my-repo") && j.at("state").is_s("new") && j.at("last").null() && j.at("thread").arr().len() == 1 && t.read(&c1).split('\t').nth(1) == Some("new"),
        &[&o1, &format!("{j:?}")],
    );
    let j = jp(&tko(t, &["list", "--json"]));
    t.check("task list --json: newest first, the card fields", pj(&J::Arr(j.at("tasks").each("id").into_iter().cloned().collect())) == "2,1" && keys(j.at("tasks.0")) == card, &[&format!("{j:?}")]);
    let j = show(t, "1");
    t.check("task show --json: the card, goal, verify, why, bounds, thread", keys(&j) == show_keys && keys(j.at("thread.0")) == EV.join(","), &[&format!("{j:?}")]);
    let o1 = tk(t, &["set", "1", "state", "review"]);
    let o2 = tk(t, &["set", "1", "state", "bogus"]);
    let o3 = tk(t, &["set", "1", "goal", &zeros()]);
    let r4 = tko(t, &["show", "x", "--json"]);
    let r5 = tko(t, &["show", "99", "--json"]);
    t.check(
        "task set: a state; a wrong state, too long, a bad number, one not there: refused",
        o1.rc == 0 && o1.text() == "任務 #1 的 state 改成：review" && o2.rc != 0 && o2.has("狀態只能是") && o3.rc != 0 && o3.has("太長") && r4.rc != 0 && code(&r4) == "usage" && r5.rc != 0 && code(&r5) == "not_found",
        &[&o1, &o2, &o3, &r4, &r5],
    );
    let r1 = tt(t, "t7", &["take", "1"]);
    let o2 = tk(t, &["take", "1"]);
    tk(t, &["set", "1", "why", "使用者卡住"]);
    tk(t, &["set", "1", "bounds", "不改畫面"]);
    let j = show(t, "1");
    let out = tk(t, &["show", "1"]);
    t.check(
        "task set why, bounds: in show --json, after 目標 in show (kit 0.31.7, kit api 1.43)",
        j.at("why").is_s("使用者卡住") && j.at("bounds").is_s("不改畫面") && out.has("為什麼：使用者卡住\n邊界：不改畫面"),
        &[&out],
    );
    t.check(
        "task take: the tab and its agent have it, tab.tsv says task 1; outside a tab: refused",
        r1.rc == 0 && x.tab_task("t7") == "1" && o2.rc != 0 && o2.has("不知道是哪一格") && pj(j.at("agents")) == "dev" && pj(j.at("tabs")) == "t7",
        &[&r1, &o2],
    );
    t.hc_on();
    let j = jp(&tko(t, &["say", "1", "看一下 #12", "--json"]));
    t.hc_off();
    let l = t.hc_log().join("\n");
    let ll = t.read(&c1).trim_end_matches('\n').rsplit('\n').next().unwrap_or("").to_string();
    t.check(
        "task say: written first, then sent to the tab that took it, [#channel #N] in front, this line as hc's key",
        j.at("sent").t() && pj(j.at("to")) == "t7" && l.contains("t7 [#my-repo #1] 站長問：看一下 #12（回：kit task say 1 --kind reply") && l.lines().any(|x| x.split_once("--key task:1:").is_some_and(|(_, r)| r.split_once(' ').is_some_and(|(k, rest)| key_line(&format!("p{k}q"), "p", "q") && rest.starts_with("t7 [")))) && ll.contains("\treply\t\t\t看一下 #12\t"),
        &[&l, &ll],
    );
    // (#291) a hc.exe in a later PATH folder: the first folder's hc (the fake hc.cmd) is the one asked, as Windows looks (kit-rs.exe too)
    let hx = x.tk.parent().unwrap().join("hcexe");
    let _ = std::fs::create_dir_all(&hx);
    let sr = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_default();
    let _ = std::fs::copy(sr.join("System32").join("whoami.exe"), hx.join("hc.exe"));
    let n0 = t.hc_log().len();
    let sys = std::env::var_os("PATH").unwrap_or_default();
    let p = [x.fhc.join("bin"), t.bin(), t.fakes()].into_iter().chain(std::env::split_paths(&sys)).chain([hx.clone()]);
    t.env("PATH", std::env::join_paths(p).unwrap_or_default()); // ($withHc, then the folder with hc.exe)
    tko(t, &["say", "1", "PATH 的順序", "--json"]);
    t.path_reset();
    let l = t.hc_log();
    t.check("task say: the first PATH folder's hc (a hc.cmd) before a hc.exe in a later one", l.len() > n0 && l.join("\n").contains("PATH 的順序"), &[&l.join("\n")]);
    let n = t.hc_log().len();
    t.hc_on();
    let j1 = jp(&tko(t, &["say", "1", "只記下來", "--kind", "notice", "--json"]));
    t.hc_off();
    let j2 = jp(&tko(t, &["say", "1", "hc 不在", "--json"]));
    t.check("task say: notice only kept; a send that fails: sent false, the line kept", j1.at("sent").f() && t.hc_log().len() == n && j2.at("sent").f() && has(&c1, "hc 不在"), &[&format!("{j1:?} {j2:?}")]);
    t.hc_on();
    let j = jp(&tko(t, &["say", "1", "qa 看一下", "--to", "qa", "--json"]));
    t.hc_off();
    let l = t.hc_log();
    t.check("task say --to: only that agent's bound tab", j.at("sent").t() && pj(j.at("to")) == "t8" && l.last().is_some_and(|x| x.contains("t8 [#my-repo #1] 站長問：qa 看一下（回：")), &[&l.join("\n")]);
    tk(t, &["new", "私事", "--private", "--to", "qa", "--channel", "home"]);
    tk(t, &["say", "3", "秘密"]);
    let j = status(t);
    let ts = j.at("tasks");
    t.check(
        "status --json: tasks not done, a private one's title hidden and no last",
        ts.ids("id") == [3, 2, 1] && ts.at("0.title").is_s("（私人）") && ts.at("0.last").null() && ts.at("0.private").t() && x.tab_task("t8") == "3" && ts.at("2.last.text").is_s("qa 看一下"),
        &[&format!("{j:?}")],
    );
    let j = jp(&tko(t, &["list", "--find", "parser", "--json"]));
    t.check("task list --find", j.at("tasks").ids("id") == [1], &[]);
    let r1 = tk(t, &["done", "2", "早點寫測試", "--proof", "測過#1"]);
    let o2 = tk(t, &["list"]);
    let j = status(t);
    t.check(
        "task done: gone from list and status, what to do better kept",
        r1.rc == 0 && !listed(&o2, 2) && o2.lines().any(|l| l.starts_with("【你開的】#1 [review] 修 parser 的 bug（#my-repo，dev，")) && j.at("tasks").ids("id") == [3, 1] && has(&x.card(2), "\tdone\t\t\t早點寫測試\t"),
        &[&r1, &o2],
    );
    let out = tk(t, &["show", "2"]);
    t.check("task show: for people", out.text() == "#2 寫 README\n狀態：done　頻道：#my-repo　接的：還沒有人\n下次怎麼改：早點寫測試\n驗證過：測過#1", &[&out]);
    // ---------- things attached to a task (kit 0.24.0, kit api 1.29): kit note, kit pending; done lets the tabs go ----------
    t.env("CODEX_THREAD_ID", "th1");
    let j1 = jp(&at_out(t, "t7", &["note", "--json", "改好了"]));
    let j2 = jp(&at_out(t, "t7", &["note", "--json", "--task", "3", "第二件"]));
    let j3 = jp(&t.kit_out(&["note", "--json", "沒有格子"]));
    let o4 = t.kit(&["note", "--task", "99", "x"]);
    t.unenv("CODEX_THREAD_ID");
    t.check(
        "note: the tab's task, or --task: a note line there; --json: task at the end; a task not there: refused",
        keys(&j1).ends_with(",tab,agent,task") && j1.at("task").is_n(1.0) && j2.at("task").is_n(3.0) && j3.at("task").null() && has(&c1, "\tnote\tdev\tt7\t改好了\t") && has(&x.card(3), "\tnote\tdev\tt7\t第二件\t") && o4.rc != 0 && o4.has("沒有任務 #99"),
        &[&o4],
    );
    at(t, "t7", &["pending", "add", "--choice", "可以", "--keep", "--id", "a1", "要你同意：上線"]);
    at(t, "t7", &["pending", "add", "--choice", "可以", "--keep", "--id", "a2", "--task", "3", "要你看：私事"]);
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "a3", "沒有任務的"]);
    let j = status(t);
    let pa = |id: &str| j.at("pending").find_s("id", id).clone();
    t.check(
        "pending add: the tab's task, or --task: an ask line; status --json: pending task at the end, the cards' asks",
        has(&c1, "\task\tdev\tt7\t要你同意：上線\ta1\n")
            && keys(&pa("a1")).ends_with(",choices,task,sign,fyi,say,in,blocking,default,auto_at,pages,steps,check,check_result,then,task_title,task_channel,no_task")
            && pa("a1").at("task").is_n(1.0)
            && pa("a2").at("task").is_n(3.0)
            && pa("a3").at("task").null()
            && pj(j.at("tasks").find("id", 1.0).at("asks")) == "a1"
            && pj(j.at("tasks").find("id", 3.0).at("asks")) == "a2",
        &[&format!("{j:?}")],
    );
    t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "v1", "--task", "3", "驗收：一"]);
    let o6 = t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "v2", "--task", "3", "驗收：二"]);
    t.kit(&["pending", "add", "--keep", "--id", "v3", "--task", "3", "要你按：信任資料夾"]);
    let o7 = t.kit(&["pending", "add", "--keep", "--id", "v4", "--task", "3", "要你按：信任資料夾（另一格）"]);
    t.kit(&["pending", "add", "--keep", "--id", "v5", "--task", "3", "要你同意：別的事"]);
    let pd = x.conf.join("notes/pending");
    let r8 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "s1", "要你同意：我不能審自己的 PR"]);
    let r9 = t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--no-task", "t", "--keep", "--id", "s2", "驗收：不能審自己的 PR 不再掛給你"]);
    t.check(
        "pending add: asking jay because a cell can't review its own PR: refused; an acceptance ask that only names it: posted (#224)",
        r8.rc != 0 && !pd.join("s1").exists() && r9.rc == 0 && pd.join("s2").exists(),
        &[&r8, &r9],
    );
    let dq = new_id(t, &["做完又加"]);
    tk(t, &["done", &dq, "x", "--proof", "#1"]);
    let d1 = tk(t, &["act", &dq, "還有一件"]);
    let d2 = show(t, &dq);
    t.check("task act on a card already done: back to doing, said on the card and to the caller (#223)", d2.at("state").is_s("doing") && d1.has("改回 doing") && has(&x.card(&dq), "改回 doing"), &[&d1]);
    let o = tk(t, &["say", &dq, "--to", "dev1", "--to", "dev2", "兩格一起"]);
    t.check("task say --to twice: one line on the card for both (0.32.40, t1d6; was refused)", o.rc == 0 && has(&x.card(&dq), "\t兩格一起\tdev1,dev2"), &[&o]);
    t.check(
        "pending add: a second ask with the same label (before ：) on the same card is not asked, the first named; another label is (#152)",
        pd.join("v1").exists() && !pd.join("v2").exists() && o6.rc == 0 && o6.has("#3 已經有一題「驗收」v1") && pd.join("v3").exists() && !pd.join("v4").exists() && o7.has("「要你按」v3") && pd.join("v5").exists(),
        &[&o6, &o7],
    );
    for v in ["v1", "v3", "v5"] {
        t.kit(&["pending", "done", v]);
    }
    t.hc_on();
    let r1 = t.kit(&["pending", "answer", "a1", "好，上吧"]);
    t.hc_off();
    t.kit(&["pending", "done", "a2"]);
    let (j1, j3) = (show(t, "1"), show(t, "3"));
    t.check(
        "pending answer: an answer line in the task; answered, done: not in asks",
        // (#300) jay's answer is marked a decision (this one runs on Windows only)
        r1.rc == 0 && has(&c1, "\t好，上吧\ta1\tdecision\n") && j1.at("asks").arr().is_empty() && j3.at("asks").arr().is_empty(),
        &[&r1],
    );
    x.log_clear();
    t.hc_on();
    tk(t, &["say", "1", "再一次"]);
    tk(t, &["say", "1", "再一次"]);
    t.hc_off();
    let l: Vec<String> = t.hc_log().into_iter().filter(|x| x.contains("t7 [#my-repo #1] 站長問：再一次（")).collect();
    t.check("task say: the same words twice: two keys, both sent", l.len() == 2 && l[0].split(' ').nth(4) != l[1].split(' ').nth(4), &[&l.join("\n")]);
    tk(t, &["done", "3", "先寫測試", "--proof", "測過#1"]);
    t.check("task done: the tabs that took it no longer say it in tab.tsv", x.tab_task("t8").is_empty() && x.tab_task("t7") == "1", &[]);
    // ---------- actions on a task, woken when what they wait for is done (kit 0.25.0, kit api 1.30) ----------
    let j1 = jp(&tko(t, &["act", "1", "寫測試", "--agent", "qa", "--json"]));
    let o2 = tt(t, "t7", &["act", "1", "上線", "--after", "1"]);
    let j3 = tko(t, &["act", "1", "x", "--after", "3", "--json"]);
    let j4 = tko(t, &["act", "1", "x", "--after", "9", "--json"]);
    let r5 = tk(t, &["act", "1", "x", "--agent", "Bad"]);
    let j6 = tko(t, &["act", "1", "5", "done", "--proof", "測過#1", "--json"]);
    t.check(
        "task act: numbered in the task, an act line; waiting on itself, on one not there, a bad agent, a K not there: refused",
        j1.at("id").is_n(1.0) && j1.at("k").is_n(1.0) && o2.text() == "任務 #1 記下行動 #2：上線（等 #1 做完）" && has(&c1, "\tact\tdev\tt7\t上線\t1|\n") && has(&c1, "\tact\t\t\t寫測試\t|qa\n") && j3.rc != 0 && code(&j3) == "usage" && j4.rc != 0 && code(&j4) == "not_found" && r5.rc != 0 && j6.rc != 0 && code(&j6) == "not_found",
        &[&o2, &j3, &j4, &r5, &j6],
    );
    x.log_clear();
    t.hc_on();
    let j = jp(&tko(t, &["act", "1", "1", "done", "--proof", "測過#1", "--json"]));
    t.hc_off();
    let r2 = tko(t, &["act", "1", "1", "done", "--proof", "測過#1", "--json"]);
    let l = t.hc_log().join("\n");
    let w = j.at("woken");
    t.check(
        "task act K done: wakes the one that waited, in its own tab over hc; a notice line; twice: exists",
        j.at("k").is_n(1.0) && w.arr().len() == 1 && w.at("0.k").is_n(2.0) && w.at("0.tab").is_s("t7") && w.at("0.agent").is_s("dev") && w.at("0.sent").t() && l.contains("t7 [#my-repo #1] 輪到你了：上線（等的 #1 做完了；結果：測過#1）") && has(&c1, "\t叫醒 dev 做行動 #2：上線\tdev\n") && r2.rc != 0 && code(&r2) == "exists",
        &[&l, &r2],
    );
    let j = show(t, "1");
    let a = j.at("acts");
    t.check(
        "task show --json: acts after asks",
        keys(&j) == show_keys && keys(a.at("0")) == ACT.join(",") && pj(&J::Arr(a.each("done").into_iter().cloned().collect())) == "True,False" && pj(a.at("1.after")) == "1" && a.at("0.agent").is_s("qa"),
        &[&format!("{j:?}")],
    );
    // ---------- meetings on a task (kit 0.27.0, kit api 1.32) ----------
    x.log_clear();
    t.hc_on();
    let j = jp(&tko(t, &["meet", "1", "--with", "qa,dev,nobody,qa", "用 A 還是 B？", "--json"]));
    t.hc_off();
    let l = t.hc_log();
    let sent: Vec<String> = j.at("sent").arr().iter().map(|s| format!("{}:{}:{}", s.at("agent").s(), s.at("tab").s(), if s.at("sent").t() { "True" } else { "False" })).collect();
    t.check(
        "task meet: a meet line (the agents each once), the question to each agent tab over hc; no tab: not sent",
        j.at("id").is_n(1.0) && j.at("meet").is_n(1.0) && sent.join(",") == "qa:t8:True,dev:t7:True,nobody::False" && has(&c1, "\tmeet\t\t\t用 A 還是 B？\tqa,dev,nobody\n") && l.iter().filter(|x| x.ends_with("t8 [#my-repo #1] 開會：用 A 還是 B？請用 kit task say 1 --kind reply 回你的看法（一兩句，有選項就列選項和你建議哪個）。沒有終端機就用 kit-task 的 reply，卡號 1。")).count() == 1 && l.len() == 2,
        &[&l.join("\n")],
    );
    tt(t, "t8", &["say", "1", "選 A"]);
    tt(t, "t8", &["say", "1", "真的選 A"]);
    // (#693) --with all: every agent cell hc lists, here or on another machine, six to a meeting; not a shell; one that ended
    // named, not asked
    let lsf = t.task_dir().join("fakehc/ls.json");
    let row = |a: &str, g: &str, s: &str| format!("{{\"address\": \"{a}\", \"agent\": \"{g}\", \"state\": \"{s}\", \"status\": \"idle\"}}");
    let mut rows: Vec<String> = (1..=7).map(|i| row(&format!("far/t{i}"), "claude-code", "live")).collect();
    rows.extend([row("far/t8", "zsh", "live"), row("far/t9", "claude-code", "exited"), row("far/ta", "codex", "live")]);
    t.w(&lsf, format!("{{\"terminals\": [{}]}}\n", rows.join(", ")));
    let na = new_id(t, &["問大家"]);
    t.hc_on();
    let ja = jp(&tt(t, "t7", &["meet", &na, "--with", "all", "卡到什麼？", "--json"]));
    t.hc_off();
    let _ = std::fs::remove_file(&lsf);
    let sa = show(t, &na);
    t.check(
        "task meet --with all: every agent cell of hc ls, six to a meeting; an ended one named (#693)",
        pj(ja.at("asked")) == "far/t1,far/t2,far/t3,far/t4,far/t5,far/t6,far/t7,far/ta" && pj(ja.at("not_asked")) == "far/t9" && pj(ja.at("meets")) == "1,2" && pj(sa.at("meets.1.with")) == "far/t7,far/ta",
        &[&format!("{ja:?} {sa:?}")],
    );
    let j = show(t, "1");
    let m = j.at("meets.0");
    t.check("task show --json: meets after acts, replies", keys(&j) == show_keys && keys(m) == MEET.join(",") && m.at("replies").is_n(1.0) && m.at("open").t() && pj(m.at("with")) == "qa,dev,nobody", &[&format!("{j:?}")]);
    let o1 = tk(t, &["meet", "1", "--close", "選 A"]);
    let r2 = tko(t, &["meet", "1", "--close", "再一次", "--json"]);
    let o3 = tk(t, &["show", "1"]);
    t.check(
        "task meet --close: a meetend line, then none open: not_found; show for people",
        o1.text() == "任務 #1 會議 #1 的結論：選 A" && has(&c1, "\tmeetend\t\t\t選 A\t1\n") && r2.rc != 0 && code(&r2) == "not_found" && o3.has("會議 #1：用 A 還是 B？（qa、dev、nobody；回了 1/3；已結論）"),
        &[&o1, &r2, &o3],
    );
    let r1 = tko(t, &["meet", "1", "--with", "Bad", "x", "--json"]);
    let o2 = tk(t, &["meet", "1", "--with", "a,b,c,d,e,f,g", "x"]);
    let r3 = tko(t, &["meet", "1", "--with", "a", &zeros(), "--json"]);
    let r4 = tk(t, &["meet", "1", "x"]);
    t.check(
        "task meet: a bad agent, 7 agents, too long, no --with: refused",
        r1.rc != 0 && code(&r1) == "usage" && o2.rc != 0 && o2.has("1 到 6 個") && r3.rc != 0 && code(&r3) == "too-long" && r4.rc != 0,
        &[&r1, &o2, &r3, &r4],
    );
    // ---------- signed decisions (kit 0.28.0, kit api 1.34): pending add --sign, answer --sig, kit decisions verify ----------
    // tests/sh/note.sh has the rest (keys made with openssl, herdr-sign --test-key); here a fixed P-256 public key and its
    // signature (DER, made with openssl; r and s both 33 bytes) of s1's message: herdr-decision-v1, s1, -, the question, 買, 1765000000, mac1
    for v in ["HC_TERMINAL_ID", "KIT_TAB", "CODEX_THREAD_ID"] {
        t.unenv(v);
    }
    let spub = "BCr68IH9reNoM5LoYHqp0riE0WxIOBhgmKMsQCS53RJpUCsCI9f01kNL86AtzYZBnT3rdcNN2mkJGDHUB9G7uA4=";
    let ssig = "MEYCIQCbit6UHyiup6VWWseZbB4d1wNW8oFiqYqHGruGuROMHAIhAOMvNO2zz3uGoMv85uyVpGfdWLK20a4tFBFHGzVysvIK";
    let pf = pd.join("s1");
    let dl = x.conf.join("decisions.log");
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "s1", "--sign", "--choice", "買", "--choice", "不買", "要你同意：買 100 股"]);
    let j = status(t);
    let p = j.at("pending").find_s("id", "s1").clone();
    let o1 = t.kit(&["pending"]);
    let r2 = t.kit_out(&["pending", "answer", "s1", "買", "--json"]);
    t.check(
        "pending add --sign: a TAB sign line, sign true in status --json (before fyi, last), said in the list; no --sig: need-sig, kept",
        has(&pf, "\n\tsign\n") && p.at("sign").t() && keys(&p).ends_with(",task,sign,fyi,say,in,blocking,default,auto_at,pages,steps,check,check_result,then,task_title,task_channel,no_task") && o1.has("  要按指紋簽（手機或 Mac）") && r2.rc != 0 && code(&r2) == "need-sig" && pf.exists(),
        &[&o1, &r2],
    );
    let r1 = t.kit_out(&["pending", "sign-message", "s1", " 買 ", "--at", "1765000000", "--host", "mac1", "--json"]);
    let j1 = jp(&r1);
    t.check(
        "pending sign-message (kit api 1.35): the message herdr-sign signs, the time and host it was built with; the item kept",
        r1.rc == 0 && j1.at("message").is_s("herdr-decision-v1\ns1\n-\n要你同意：買 100 股\n買\n1765000000\nmac1") && j1.at("at").is_n(1765000000.0) && j1.at("host").is_s("mac1") && pf.exists(),
        &[&r1],
    );
    let h = t.home();
    t.w(&h.join(".config/herdr-app/sign/pub.txt"), format!("{spub}\n"));
    let r1 = t.kit_out(&["pending", "answer", "s1", "不買", "--sig", ssig, "--at", "1765000000", "--host", "mac1", "--json"]);
    let r3 = t.kit_out(&["pending", "answer", "s1", "買", "--at", "1765000000", "--json"]);
    let r2 = t.kit_out(&["pending", "answer", "s1", "買", "--sig", ssig, "--at", "1765000000", "--host", "mac1", "--json"]); // (no root-pinned key here: no-pub, #177)
    let nw = now().to_string();
    let r4 = t.kit_out(&["pending", "answer", "s1", "買", "--sig", "AAAA", "--at", &nw, "--host", "mac1", "--json"]);
    let n0 = has(&dl, "\ts1\t"); // (none of them kept)
    t.kit(&["pending", "done", "s1"]);
    t.w(&dl, format!("{}1765000000\ts1\t要你同意：買 100 股\t買\tmac1\t\t\t-\t{ssig}\tterminal\t\n", t.read(&dl))); // (what kit keeps for it: the lines decisions verify reads)
    let last = last_line(&dl);
    let pn = !t.win() && std::path::Path::new("/etc/herdr/decision-sign.pub").exists();
    t.check(
        "pending answer --sig (#177, t1h): only root's pinned key counts, pub.txt not; none here: a wrong one, the right one, a made-up one (AAAA) all refused (no-pub), nothing kept; --at without --sig: usage",
        (pn || (r1.rc != 0 && code(&r1) == "no-pub" && r2.rc != 0 && code(&r2) == "no-pub" && r4.rc != 0 && code(&r4) == "no-pub")) && r3.rc != 0 && code(&r3) == "usage" && !n0 && last.starts_with("1765000000\ts1\t要你同意：買 100 股\t買\tmac1\t") && last.ends_with(&format!("\t-\t{ssig}\tterminal\t")) && !pf.exists(),
        &[&r1, &r2, &r3, &r4, &last],
    );
    let r1 = t.kit_out(&["decisions", "verify", "--pub", spub, "--json"]);
    let o3 = t.kit(&["decisions", "verify"]);
    t.w(&dl, format!("{}{}\n1765000001\ts2\t要你同意：換金鑰\t好\tmac1\t\t\t-\t\n", t.read(&dl), last.replace("\t買\t", "\t不買\t")));
    let at_pub = format!("@{}", h.join(".config/herdr-app/sign/pub.txt").display());
    let r2 = t.kit_out(&["decisions", "verify", "--pub", &at_pub, "--json"]);
    let o4 = t.kit(&["decisions", "verify", "--pub", spub]);
    let r5 = t.kit_out(&["decisions", "verify", "--pub", "xyz", "--json"]);
    let (j1, j2) = (jp(&r1), jp(&r2));
    let bad: Vec<String> = j2.at("bad").arr().iter().map(|b| format!("{}:{}:{}", b.at("id").s(), b.at("why").s(), b.at("answer").s())).collect();
    t.check(
        "decisions verify: good: exit 0 (no --pub: pub.txt, said not pinned); an answer changed: bad, no signature: missing, exit 1; a bad key: usage",
        r1.rc == 0
            && j1.at("checked").is_n(1.0)
            && j1.at("ok").is_n(1.0)
            && j1.at("bad").arr().is_empty()
            && j1.at("pinned").f()
            && ((o3.rc == 0 && o3.has("沒有釘住") && o3.has("簽過的決定 1 筆：對 1 筆")) || pn)
            && r2.rc == 1
            && j2.at("checked").is_n(3.0)
            && j2.at("ok").is_n(1.0)
            && bad.join(",") == "s1:bad:不買,s2:missing:好"
            && j2.at("bad.0.at").is_n(1765000000000.0)
            && o4.has("簽章不對：s1（")
            && o4.has("沒有簽章：s2（")
            && o4.has("簽過的決定 3 筆：對 1 筆，不對或沒簽 2 筆")
            && r5.rc != 0
            && code(&r5) == "usage",
        &[&r1, &o3, &r2, &o4, &r5],
    );
}
