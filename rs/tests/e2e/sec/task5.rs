//! kit task, continued from task4 (tests/sh/task5.sh): the office's goal numbers (goals=, goal.<key>=: patrol opens a goal card,
//! kit closes it, metrics shows them), an answer sent from another machine, sendcheck finding hc send where a command starts.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::Ctx;
use std::path::Path;
use task_env::*;

/// json.dumps(S, ensure_ascii=False)
fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\t' => o.push_str("\\t"),
            '\r' => o.push_str("\\r"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
/// date -r TS +%H:%M (local time, as the sh did)
fn hhmm(t: &Ctx, ts: i64) -> String {
    let o = t.run("date", &["-r", &ts.to_string(), "+%H:%M"]);
    if o.rc == 0 && o.text().len() == 5 {
        return o.text().to_string();
    }
    t.run("date", &["-d", &format!("@{ts}"), "+%H:%M"]).text().to_string()
}
fn read_dir_n(p: &Path) -> usize {
    std::fs::read_dir(p).map(|d| d.count()).unwrap_or(0)
}
/// s2c TAB COMMAND: kit task sendcheck --hook on a Bash tool call of COMMAND, as tab TAB
fn s2c(t: &mut Ctx, tab: &str, cmd: &str) -> String {
    let i = format!("{{\"tool_name\":\"Bash\",\"tool_input\":{{\"command\":{}}}}}", json_str(cmd));
    t.env("HC_TERMINAL_ID", tab);
    let o = t.kit_in(&i, &["task", "sendcheck", "--hook"]);
    t.unenv("HC_TERMINAL_ID");
    o.text().to_string()
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("Linux/Mac only (tests/sh/task5.sh)");
    }
    let x = task_setup(t);
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n"); // (the supervisor's tab)

    // ---------- the office's goal numbers: office.conf's goals= and goal.<key>=; patrol opens a goal card over the max, kit closes it 2 hours back under; metrics shows them (kit 0.32.14, kit api 1.59; #79) ----------
    let gl = t.dir().join("goals");
    let gt = gl.join("conf/notes/tasks");
    let g0: i64 = 1796692079;
    t.w(&gl.join("conf/tabs/t7/tab.tsv"), "agent\tdev\n");
    std::fs::create_dir_all(gl.join("w")).unwrap();
    let gj = gl.join("goals.json");
    t.w(&gl.join("conf/office.conf"), &format!("machine=gm\ngoals=gm:{}\ngoal.merge_min=30 dev 合併到上線中位數（分）\ngoal.reruns=1 dev main CI 重跑（次）\ngoal.gone=5 dev 沒量到的\ngoal.bad=x dev 壞的\ngoals_channel=ops\n", gj.display()));
    t.w(&gj, &format!("{{\"merge_min\": 59.9, \"reruns\": 0, \"gone\": null, \"at\": {g0}}}\n"));
    t.cd(&gl.join("w"));
    t.env("AGENTKIT_CONFIG", gl.join("conf"));
    let gk = |t: &mut Ctx, n: i64, a: &[&str], both: bool| {
        t.env("KIT_NOW", n.to_string());
        let o = if both { t.kit(a) } else { t.kit_out(a) };
        t.unenv("KIT_NOW");
        o
    };
    let gm0 = jp(&gk(t, g0, &["office", "metrics", "--json"], false));
    let p1 = gk(t, g0, &["office", "patrol"], true);
    let m1o = gk(t, g0, &["office", "metrics", "--json"], false);
    let m1 = jp(&m1o);
    let t1 = gk(t, g0, &["office", "metrics"], false);
    let s1o = gk(t, g0, &["task", "show", "1", "--json"], false);
    let s1 = jp(&s1o);
    t.w(&gj, &format!("{{\"merge_min\": 70, \"reruns\": 0, \"at\": {}}}\n", g0 + 60));
    gk(t, g0 + 60, &["office", "patrol"], true);
    let og = gl.join("conf/office-goals.tsv");
    let v1 = cut_file(&og, &[1, 2]);
    gk(t, g0 + 300, &["office", "patrol"], true);
    let n1 = read_dir_n(&gt);
    let v2 = t.read(&og).lines().nth(1).map(|l| cut(l, &[1, 2])).unwrap_or_default();
    t.w(&gj, &format!("{{\"merge_min\": 12.5, \"reruns\": 0, \"at\": {}}}\n", g0 + 600));
    gk(t, g0 + 600, &["office", "patrol"], true);
    gk(t, g0 + 7000, &["office", "patrol"], true);
    let d1 = cut(&last_line(&gt.join("1.tsv")), &[2]);
    let p2 = gk(t, g0 + 7800, &["office", "patrol"], true);
    let d2 = cut(&last_line(&gt.join("1.tsv")), &[2, 5, 7]);
    let m2 = jp(&gk(t, g0 + 7800, &["office", "metrics", "--json"], false));
    t.w(&gj, &format!("{{\"merge_min\": 31, \"reruns\": 0, \"at\": {}}}\n", g0 + 8200));
    gk(t, g0 + 8200, &["office", "patrol"], true);
    let n2 = read_dir_n(&gt);
    let g3 = cut_file(&gt.join("2.tsv"), &[2, 5, 6]);
    // #347 (12/14): kit closed the goal card, then an act added to it opened it again: watched again, closed again, no third card
    t.w(&gj, &format!("{{\"merge_min\": 12.5, \"reruns\": 0, \"at\": {}}}\n", g0 + 8600));
    gk(t, g0 + 8600, &["office", "patrol"], true);
    gk(t, g0 + 16000, &["office", "patrol"], true);
    let r1 = cut(&last_line(&gt.join("2.tsv")), &[2]);
    let ra = gk(t, g0 + 16100, &["task", "act", "2", "後來加的", "--agent", "dev"], true);
    let r2 = cut(&last_line(&gt.join("2.tsv")), &[2]);
    gk(t, g0 + 16500, &["office", "patrol"], true);
    let r3 = cut(&last_line(&gt.join("2.tsv")), &[2, 5]);
    gk(t, g0 + 16900, &["office", "patrol"], true);
    let r3b = t.read(&gt.join("2.tsv")).matches("做完 kit 就收卡").count().to_string();
    gk(t, g0 + 17000, &["task", "act", "2", "1", "done", "--proof", "#2 過"], true);
    gk(t, g0 + 17300, &["office", "patrol"], true);
    let r4 = cut(&last_line(&gt.join("2.tsv")), &[2]);
    // a card opened by hand under a goal card's title: not taken for it (not closed by kit)
    gk(t, g0 + 17400, &["task", "new", "目標超標：合併到上線中位數（分） 手開的", "--channel", "ops"], true);
    gk(t, g0 + 17700, &["office", "patrol"], true);
    let r5 = if t.read(&gt.join("3.tsv")).contains("\tdone\t") { "done" } else { "new" }.to_string();
    let n3 = std::fs::read_dir(&gt).map(|d| d.flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".tsv")).count()).unwrap_or(0);
    t.cd(&x.w);
    t.env("AGENTKIT_CONFIG", &x.conf);
    let (n1s, v1s) = (n1.to_string(), v1.clone());
    t.check(
        "goals: patrol over the max: a card (goals_channel=) with kit task goal for its owner, said; ok, null, a bad line: none; read once in 5 minutes; still over: no second card",
        p1.lines().any(|l| l == "目標超標：合併到上線中位數（分） 59.9（上限 30）→ 開了任務 #1，負責 dev")
            && s1.at("title").is_s("目標超標：合併到上線中位數（分） 59.9（上限 30）")
            && s1.at("channel").is_s("ops")
            && s1.at("goal_card.owner").is_s("dev")
            && s1.at("goal_card.when").is_s("合併到上線中位數（分） 連續 2 小時 ≤ 30")
            && v1 == format!("at\t{g0}\nmerge_min\t59.9\nreruns\t0\ngone\t")
            && n1 == 1
            && v2 == "merge_min\t70",
        &[&p1, &s1o, &v1s, &n1s, &v2],
    );
    let want = J::parse(&format!(
        r#"[{{"key":"merge_min","label":"合併到上線中位數（分）","value":59.9,"max":30,"ok":false,"owner":"dev","card":1,"at":{g0}000}},{{"key":"reruns","label":"main CI 重跑（次）","value":0,"max":1,"ok":true,"owner":"dev","card":null,"at":{g0}000}},{{"key":"gone","label":"沒量到的","value":null,"max":5,"ok":null,"owner":"dev","card":null,"at":{g0}000}}]"#
    ));
    let t1h: Vec<String> = t1.lines().take(4).map(String::from).collect();
    let t1w = format!("目標數字（{} 量）\n合併到上線中位數（分）：59.9，上限 30，沒到，負責 dev，任務 #1\nmain CI 重跑（次）：0，上限 1，到了，負責 dev\n沒量到的：沒量到，上限 5，負責 dev", hhmm(t, g0));
    t.check(
        "goals: metrics --json: goals (key, label, value, max, ok, owner, card, at ms; null: not measured); none read yet: value null; text: the goals first",
        m1.at("goals").py_eq(&want) && gm0.at("goals").arr().len() == 3 && gm0.at("goals").each("value").iter().all(|v| v.null()) && gm0.at("goals.0.at").null() && t1h.join("\n") == t1w,
        &[&m1o, &t1, &t1w],
    );
    let d2w = format!("done\t目標數字回到上限內 2 小時，kit 自動結卡\t合併到上線中位數（分） 從 {} 起 ≤ 30（現在 12.5；{}）", hhmm(t, g0 + 600), og.display());
    t.check(
        "goals: back at or under the max 2 hours (not sooner): kit marks the card done (--proof since HH:MM, now), the goals card off; over again: a new card",
        d1 != "done" && d2 == d2w && p2.has("任務 #1 做完了") && m2.at("goals.0.card").null() && m2.at("goals.0.ok").t() && n2 == 2 && g3.lines().next() == Some("new\t目標超標：合併到上線中位數（分） 31（上限 30）\tops"),
        &[&d1, &d2, &d2w, &p2, &g3],
    );
    let n3s = n3.to_string();
    t.check(
        "goals (#347): a goal card kit closed and an act opened again is found again (its title and goal) and, the number back, kept while that act is open (said once) and closed once it is done, no new card; one opened by hand under its title: not it",
        r1 == "done" && r2 != "done" && r3 == format!("notice\t合併到上線中位數（分） 從 {} 起 ≤ 30：目標達成，等行動 #1 做完 kit 就收卡", hhmm(t, g0 + 8600)) && r3b == "1" && r4 == "done" && r5 == "new" && n3 == 3,
        &[&r1, &ra, &r2, &r3, &r3b, &r4, &r5, &n3s],
    );

    // ---------- an answer sent from another machine (KIT_TASKS_HERE on the cards' machine): its --from desktop/phone is whoever ran it there, kept as terminal; here: as given; kit's own --default: auto (#152 action 25) ----------
    let pf = t.dir().join("pfrom");
    t.w(&pf.join("conf/office.conf"), "machine=pm\n");
    std::fs::create_dir_all(pf.join("w")).unwrap();
    t.cd(&pf.join("w"));
    t.env("AGENTKIT_CONFIG", pf.join("conf"));
    t.hc_on(); // (a fake hc: nothing sent for real)
    t.kit(&["pending", "add", "--no-task", "t", "轉送來的", "--id", "fw1", "--keep"]);
    t.kit(&["pending", "add", "--no-task", "t", "這台的", "--id", "own1", "--keep"]);
    t.kit(&["pending", "add", "--no-task", "t", "預設的", "--id", "df1", "--keep", "--choice", "好", "--default", "好", "--after", "1m"]);
    if let Some(d) = find_file(&pf.join("conf"), "df1") {
        // (its time already came)
        let s = t.read(&d);
        let o: Vec<String> = s.split('\n').map(|l| { let mut c: Vec<&str> = l.split('\t').collect(); if c.get(1) == Some(&"auto") && c.len() > 2 { c[2] = "1"; } c.join("\t") }).collect();
        t.w(&d, &o.join("\n"));
    }
    t.env("KIT_TASKS_HERE", "1");
    t.kit(&["pending", "answer", "fw1", "--from", "desktop", "--", "好"]);
    t.unenv("KIT_TASKS_HERE");
    t.kit(&["pending", "answer", "own1", "--from", "phone", "--", "好"]);
    // (t1h on d37e76c3) a question a kit took to answer (.taking-ID) and died with, 20 minutes ago: the patrol puts it back
    t.kit(&["pending", "add", "--no-task", "t", "答到一半的", "--id", "tk1", "--keep"]);
    let tk = find_file(&pf.join("conf"), "tk1").map(|d| { let g = d.with_file_name(".taking-tk1"); std::fs::rename(&d, &g).unwrap(); std::fs::File::options().write(true).open(&g).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(1200)).unwrap(); d });
    t.env("KIT_TASKS_HERE", "1");
    let pt = t.kit(&["office", "patrol"]);
    t.unenv("KIT_TASKS_HERE");
    t.hc_off();
    t.check(
        "pending: a question left in .taking- by a kit that died half way is put back by the patrol after 10 minutes",
        tk.as_ref().is_some_and(|d| d.is_file()) && pt.lines().any(|l| l == "tk1 上次答到一半就停了：題目放回去"),
        &[&pt],
    );
    let mut dl: Vec<String> = cut_file(&pf.join("conf/decisions.log"), &[2, 10]).lines().map(String::from).collect();
    dl.sort();
    if pt.lines().any(|l| l == "df1 沒人按，時間到照預設答「好」") && !pt.has("記下了你的回答") {
        dl.push("said".into()); // (only kit's line, not the answer's own)
    }
    let pf1 = dl.join("\n");
    t.cd(&x.w);
    t.env("AGENTKIT_CONFIG", &x.conf);
    t.check(
        "pending answer sent from another machine: desktop kept as terminal; here: phone as given; a --default due in a kit sent from there: auto",
        pf1 == "df1\tauto\nfw1\tterminal\nown1\tphone\nsaid",
        &[&pf1, &pt],
    );

    // ---------- sendcheck: hc send only where a command starts; in quotes, a heredoc's lines, a comment: not a send (#152 action 27) ----------
    let hit = ["hc send t2 \"x\"", "cd a && hc send t2 \"x\"", "X=1 Y=\"a b\" hc send t2 x", "sudo hc send t2 x", "echo $(hc send t2 x)", "if x; then hc send t2 y; fi", "for i in 1; do hc send t2 y; done", "git status\nhc send t2 y", "cat <<EOF\nnot\nEOF\nhc send t2 y"];
    let miss = ["kit task act 3 2 done --proof \"送出去了（hc send 回 queued）\"", "echo \"說明 hc send x\"", "cat <<EOF\nhc send t2 x\nEOF", "cat > f <<'EOF'\nhc send t2 x\nEOF", "echo 'a' # hc send t2 x"];
    let (mut sh_hit, mut sh_miss) = (String::new(), String::new());
    for c in hit {
        if !s2c(t, "t90", c).contains("\"deny\"") {
            sh_hit += &format!(" [{c}]");
        }
    }
    for c in miss {
        let o = s2c(t, "t90", c);
        if !o.is_empty() {
            sh_miss += &format!(" [{c}] {o}");
        }
    }
    t.check(
        "task sendcheck: hc send at the start, after && ; $( newline then do, after X=1 sudo: refused (no card); in --proof \"…\", echo \"…\", a heredoc's lines, a comment: nothing",
        sh_hit.is_empty() && sh_miss.is_empty(),
        &[&sh_hit, &sh_miss],
    );
}

/// find DIR -type f -name NAME | head -n 1
fn find_file(d: &Path, name: &str) -> Option<std::path::PathBuf> {
    for e in std::fs::read_dir(d).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if e.file_name() == name {
            return Some(p);
        }
    }
    None
}
