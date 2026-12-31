//! kit 0.32.40: what the cells said was awkward in the kit's mechanisms (#152, 12/10): waits, wakes, long words, two sends
//! (tests/sh/mech.sh; Linux and Mac only, as before). Its kit.ps1 steps (the same, kit.ps1 …) and the old bash's run again
//! with a newer bash (unix/kit's KIT_REBASH) are gone with kit.ps1 and unix/kit.
use crate::ctx::{json, json_keys, Ctx, Out};
use std::collections::BTreeMap;

/// kit ARGS with ENVS set for it (2>&1; OUT: stdout alone)
fn ke(t: &mut Ctx, envs: &[(&str, &str)], out: bool, a: &[&str]) -> Out {
    for (k, v) in envs {
        t.env(k, v);
    }
    let o = if out { t.kit_out(a) } else { t.kit(a) };
    for (k, _) in envs {
        t.unenv(k);
    }
    o
}
/// JSON TEXT's leaves, in order (path TAB-joined, its JSON text)
fn leaves(s: &str) -> Vec<(String, String)> {
    let Ok(d) = kit_rs::json::Doc::parse(s.as_bytes()) else { return Vec::new() };
    String::from_utf8_lossy(&d.leaves()).lines().filter_map(|l| l.rsplit_once('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
fn leaf(l: &[(String, String)], k: &str) -> Option<String> {
    l.iter().find(|x| x.0 == k).map(|x| x.1.clone())
}
/// python's print of sorted(x[KEY] for x in d[ARR] if x[FK] == FV) (numbers)
fn ids(s: &str, arr: &str, key: &str, fk: &str, fv: &str) -> String {
    let l = leaves(s);
    let mut v: Vec<i64> = Vec::new();
    for i in 1.. {
        let Some(k) = leaf(&l, &format!("{arr}\t{i}\t{key}")) else { break };
        if fk.is_empty() || leaf(&l, &format!("{arr}\t{i}\t{fk}")).as_deref() == Some(format!("\"{fv}\"").as_str()) {
            v.push(k.parse().unwrap_or(-1));
        }
    }
    if !fk.is_empty() {
        v.sort();
    }
    format!("[{}]", v.iter().map(i64::to_string).collect::<Vec<_>>().join(", "))
}
/// a value's leaves under PATH (JSON equality, object keys in any order)
fn sub(s: &str, path: &str) -> BTreeMap<String, String> {
    let v = kit_rs::json::Doc::parse(s.as_bytes()).ok().and_then(|d| d.get(path.as_bytes(), b"")).unwrap_or_default();
    leaves(&String::from_utf8_lossy(&v)).into_iter().collect()
}
fn now_s() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}
/// field N (1-based) of a TAB line
fn f(l: &str, n: usize) -> &str {
    l.split('\t').nth(n - 1).unwrap_or("")
}
/// kit task sendcheck --hook's stdout alone (2>/dev/null) for a Bash command CMD, in tab TAB
fn hk(t: &mut Ctx, tab: &str, cmd: &str) -> String {
    let j = format!("{{\"tool_name\":\"Bash\",\"tool_input\":{{\"command\":\"{}\"}}}}", cmd.replace('\\', "\\\\").replace('"', "\\\""));
    t.env("HC_TERMINAL_ID", tab);
    let k = t.kit_rs().display().to_string();
    let o = t.run("sh", &["-c", "printf '%s' \"$1\" | \"$0\" task sendcheck --hook 2>/dev/null", &k, &j]);
    t.unenv("HC_TERMINAL_ID");
    o.text().to_string()
}
/// the same in a Claude conversation SID, whatever tool TOOL (#1120's rule counts by it)
fn ask(t: &mut Ctx, sid: &str, tool: &str, cmd: &str) -> String {
    let j = format!("{{\"session_id\":\"{sid}\",\"tool_name\":\"{tool}\",\"tool_input\":{{\"command\":\"{}\"}}}}", cmd.replace('\\', "\\\\").replace('"', "\\\""));
    raw(t, &j)
}
fn raw(t: &mut Ctx, j: &str) -> String {
    t.env("HC_TERMINAL_ID", "t5");
    let k = t.kit_rs().display().to_string();
    let o = t.run("sh", &["-c", "printf '%s' \"$1\" | \"$0\" task sendcheck --hook 2>/dev/null; printf '%s' \"rc=$?\"", &k, j]);
    t.unenv("HC_TERMINAL_ID");
    o.text().to_string()
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only (Linux, Mac)");
    }
    let td0 = t.dir();
    t.task_setup();
    t.unenv("TASK_ACTMANY"); // (mech.sh's own setup: no TASK_ACTMANY)
    let tk = t.task_dir();
    let (w, conf, log) = (tk.join("My.Repo"), tk.join("conf"), tk.join("fakehc/log"));
    let td = conf.join("notes/tasks");
    let back = |t: &mut Ctx| {
        t.cd(&w);
        t.env("AGENTKIT_CONFIG", &conf);
    };

    // ---------- kit status --json --lite, --since-hash (the phone: 348 KB, 265 KB of it actions) ----------
    t.kit(&["task", "new", "大卡"]);
    t.kit(&["task", "act", "1", &"做".repeat(100)]);
    t.kit(&["task", "act", "1", "還沒做"]);
    t.kit(&["task", "act", "1", "1", "done", "--proof", "跑了 tests/sh/mech.sh 看到全過 #1"]);
    let s1 = t.kit_out(&["status", "--json", "--fields", "tasks"]);
    let s2 = t.kit_out(&["status", "--json", "--fields", "tasks", "--lite"]);
    let l = leaves(s2.text());
    let mut k0: Vec<String> = Vec::new();
    for (p, _) in &l {
        if let Some(r) = p.strip_prefix("tasks\t1\tacts\t1\t") {
            let k = r.split('\t').next().unwrap().to_string();
            if !k0.contains(&k) {
                k0.push(k);
            }
        }
    }
    let tx = leaf(&l, "tasks\t1\tacts\t1\ttext").unwrap_or_default();
    let tx = tx.trim_matches('"');
    t.check(
        "status --lite: a done action only k, text (80 characters), agent, after, done; one not done in full; smaller",
        k0 == ["k", "text", "agent", "after", "done"] && tx.chars().count() == 81 && tx.ends_with('…') && l.iter().any(|x| x.0 == "tasks\t1\tacts\t2\tnow" || x.0.starts_with("tasks\t1\tacts\t2\tnow\t")) && s2.text().chars().count() < s1.text().chars().count(),
        &[&s2],
    );
    let h = t.kit_out(&["status", "--json", "--fields", "tasks,office", "--since-hash", ""]).json("hash");
    let o1 = t.kit_out(&["status", "--json", "--fields", "tasks,office", "--since-hash", &h]);
    t.kit(&["task", "say", "1", "改了"]);
    let o2 = t.kit_out(&["status", "--json", "--fields", "tasks,office", "--since-hash", &h]);
    let h2 = o2.json("hash");
    t.check(
        "status --since-hash: the same: only same and the hash; changed: all of it with the new hash",
        o1.text() == format!("{{\"same\": true, \"hash\": \"{h}\"}}") && h2 != h && h2.len() == 16 && !matches!(o2.json("tasks").as_str(), "" | "[]"),
        &[&o1, &o2],
    );

    // ---------- --wait time: people's times (t1cy, t6f); shown as 12/10 15:30, not Unix seconds ----------
    t.kit(&["task", "new", "時間"]);
    let n0 = now_s();
    // (the day after tomorrow: a day already gone is refused)
    let two = (n0 + 2 * 86400).to_string();
    let mut day = t.run("date", &["-d", &format!("@{two}"), "+%Y %m %d"]);
    if day.rc != 0 {
        day = t.run("date", &["-r", &two, "+%Y %m %d"]);
    }
    let [y, mo, da] = [0, 1, 2].map(|i| day.text().split_whitespace().nth(i).unwrap_or("").to_string());
    let mut refused = String::new();
    for wt in [format!("time:{y}-{mo}-{da} 15:30"), format!("time:{mo}/{da} 9:05"), "time:明天 09:00".into(), "time:今天 23:59".into()] {
        if t.kit(&["task", "act", "2", &format!("等 {wt}"), "--wait", &wt]).rc != 0 {
            refused += &format!("refused {wt}\n");
        }
    }
    // (#693) a day alone: 09:00 that day
    let od = t.kit(&["task", "act", "2", "x", "--wait", &format!("time:{y}-{mo}-{da}")]);
    let o1 = t.kit(&["task", "act", "2", "x", "--wait", &format!("time:{y}-02-30 10:00")]);
    let o2 = t.kit(&["task", "act", "2", "x", "--wait", "time:13/1 10:00"]);
    let o3 = t.kit(&["task", "act", "2", "x", "--wait", "time:後天 10:00"]);
    let c2 = t.read(&td.join("2.tsv"));
    let ks: Vec<i64> = c2.lines().filter(|l| l.contains("\twait\t")).map(|l| f(l, 5).strip_prefix("time:").unwrap_or(f(l, 5)).parse().unwrap_or(0)).collect();
    // (the local time's seconds: GNU date -d, else BSD date -j)
    let mut e1 = t.run("date", &["-d", &format!("{y}-{mo}-{da} 15:30"), "+%s"]);
    if e1.rc != 0 {
        e1 = t.run("date", &["-j", "-f", "%Y-%m-%d %H:%M:%S", &format!("{y}-{mo}-{da} 15:30:00"), "+%s"]);
    }
    let e1: i64 = e1.text().trim().parse().unwrap_or(0);
    t.check(
        "task act --wait time: YYYY-MM-DD HH:MM, M/D H:MM, 明天 HH:MM, 今天 HH:MM, a day alone (09:00) kept as Unix seconds here; 2/30, 13/1, 後天: refused",
        refused.is_empty()
            && ks.len() >= 5
            && ks[0] == e1
            && ks[1] - e1 == -6 * 3600 - 25 * 60
            && ks[2] > n0
            && ks[2] <= n0 + 2 * 86400
            && (ks[2] - ks[3]) % 60 == 0
            && od.rc == 0
            && ks[4] == e1 - 6 * 3600 - 30 * 60
            && o1.rc != 0
            && o2.rc != 0
            && o3.rc != 0
            && o1.has("明天 HH:MM"),
        &[&refused, &c2, &o1],
    );
    let o1 = t.kit(&["task", "show", "2"]);
    let o2 = t.kit(&["task", "act", "2", "再等", "--wait", &format!("time:{mo}/{da} 08:00")]);
    // (#1150) a time gone by: refused, nothing kept (41 of one card's 938 woke their cell at once); 1 minute ago: still taken
    let before = t.read(&td.join("2.tsv"));
    let gone: Vec<_> = ["time:2020-01-01 10:00", "time:2020-01-01T10:00", "time:2020-01-01"].iter().map(|w| t.kit(&["task", "act", "2", "過去的", "--wait", w])).collect();
    let kept = t.read(&td.join("2.tsv")) == before;
    let secs_ago = t.kit(&["task", "act", "2", "剛過", "--wait", &format!("time:{}", now_s() - 600)]);
    t.check(
        "task act --wait time: a day and time already gone is refused, saying what time it is now, nothing kept; Unix seconds as before (#1150)",
        kept && gone.iter().all(|o| o.rc != 0 && o.has(" 已經過了，現在是 ") && o.has("time:+30m")) && secs_ago.rc == 0,
        &[&gone[0], &gone[2], &secs_ago],
    );
    let secs = o1.text().match_indices("time:").any(|(i, _)| o1.text()[i + 5..].bytes().take(9).filter(u8::is_ascii_digit).count() == 9);
    let md = format!("{}/{}", mo.trim_start_matches('0'), da.trim_start_matches('0'));
    t.check(
        "task show and act: the time waited for as M/D HH:MM (no Unix seconds)",
        o1.lines().any(|l| l.starts_with("行動 #1：") && l.ends_with(&format!("等 time:{md} 15:30）")))
            && o1.lines().any(|l| l.starts_with("行動 #2：") && l.ends_with(&format!("等 time:{md} 09:05）")))
            && !secs
            && o2.text() == format!("任務 #2 記下行動 #6：再等（等 time:{md} 08:00，到了就叫醒）"),
        &[&o1, &o2],
    );
    // (#492) a bare HH:MM 15 hours away (12/19: a GitHub log's UTC 20:19 read as Taipei's, an urgent card waiting 15 hours): said;
    // one an hour away, and 明天 HH:MM, not
    let hm = t.run("date", &["+%H %M"]).text().split_whitespace().map(|v| v.parse::<i64>().unwrap_or(0)).fold(0, |a, v| a * 60 + v);
    let at = |m: i64| format!("{:02}:{:02}", (hm + m) % 1440 / 60, (hm + m) % 60);
    let far = t.kit(&["task", "act", "2", "遠", "--wait", &format!("time:{}", at(15 * 60 + 2))]);
    let near = t.kit(&["task", "act", "2", "近", "--wait", &format!("time:{}", at(62))]);
    let tm = t.kit(&["task", "act", "2", "明天", "--wait", &format!("time:明天 {}", at(15 * 60 + 2))]);
    t.check(
        "task act --wait time:HH:MM over 12 hours away: the hours said with a word on UTC; an hour away or 明天 HH:MM: not (#492)",
        far.rc == 0
            && far.text().ends_with("，到了就叫醒；那是 15 小時後：時間若是照 UTC 看的（GitHub 的 log），台灣要 +8）")
            && near.rc == 0
            && !near.has("小時後")
            && tm.rc == 0
            && !tm.has("小時後"),
        &[&far, &near, &tm],
    );

    // ---------- a wait changed: the old wake still queued dropped, also in the tab that wrote it (no --agent: whom it wakes; t1cy #77) ----------
    t.hc_on();
    ke(t, &[("HC_TERMINAL_ID", "t8")], false, &["task", "act", "2", "t8 自己的", "--wait", "time:23:59"]);
    let k = t.read(&td.join("2.tsv")).lines().filter(|l| l.contains("\tact\t")).count().to_string();
    t.w(&log, "");
    ke(t, &[("HC_TERMINAL_ID", "t7")], false, &["task", "act", "2", &k, "--wait", "time:明天 10:00"]);
    t.hc_off();
    let lg = t.read(&log);
    t.check(
        "task act K --wait again: hc unqueue of its wake in the tab that wrote it (t8), not only the tabs that took the card",
        lg.lines().any(|l| l == format!("unqueue t8 --key task:2:act:{k}")),
        &[&lg],
    );

    // ---------- an event that comes after the action waiting for it was done: kept, no one woken (t1d #234 action 26) ----------
    // (card 3 taken by t7, action 1 waits on:late-x, done; then the event: its output, what hc took)
    t.hc_on();
    let t7 = [("HC_TERMINAL_ID", "t7")];
    let c = ke(t, &t7, true, &["task", "new", "晚到", "--json"]).json("id");
    ke(t, &t7, false, &["task", "take", &c]);
    ke(t, &t7, false, &["task", "act", &c, "等跑完", "--wait", "on:late-x"]);
    ke(t, &t7, false, &["task", "act", &c, "1", "done", "--proof", "看了 /etc/hosts"]);
    t.w(&log, "");
    let mut l1: Vec<String> = Vec::new();
    let sends = |t: &Ctx| t.read(&log).lines().filter(|l| l.starts_with("send")).count().to_string();
    let e = t.kit(&["event", "on", "late-x", "done"]);
    l1.extend(e.lines().map(String::from));
    l1.push(sends(&*t));
    ke(t, &t7, false, &["task", "act", &c, "等 PR", "--wait", "pr:4711"]);
    t.kit(&["event", "pr", "4711", "merged"]);
    ke(t, &t7, false, &["task", "act", &c, "2", "done", "--proof", "合了 #4711"]);
    t.w(&log, "");
    let e = t.kit(&["event", "pr", "4711", "fail"]);
    l1.extend(e.lines().last().map(String::from));
    l1.push(sends(&*t));
    t.hc_off();
    let n = l1.len();
    let l1s = l1.join("\n");
    t.check(
        "event for an action already done: 只記下來，不叫醒 (nothing sent); a red after it: still told",
        l1.iter().any(|l| l == "  行動 #1 等的就是它，已經做完了：只記下來，不叫醒") && n >= 3 && l1[n - 3] == "0" && l1[n - 2..] == ["  叫醒 dev（送給 t7）".to_string(), "1".to_string()],
        &[&l1s],
    );

    // ---------- --wait ask:<a name no one answers>: refused at once, with what it may be (t1j) ----------
    t.w(&conf.join("notes/pending/key-tradetest-link3"), "");
    let o1 = t.kit(&["task", "act", "2", "x", "--wait", "ask:key-tradetest-link"]);
    let o2 = t.kit(&["task", "act", "2", "x", "--wait", "ask:nobody-key"]);
    let o3 = t.kit(&["task", "act", "2", "x", "--wait", "ask:key-tradetest-link3"]);
    let o4 = t.kit(&["task", "act", "2", "x", "--wait", "ask:qa"]);
    t.check(
        "--wait ask: not a question, tab or agent: refused (usage), the near names; a question, an agent: taken",
        o1.rc != 0 && o1.has("是不是 key-tradetest-link3？") && o2.rc != 0 && o2.has("等不到") && o3.rc == 0 && o4.rc == 0,
        &[&o1, &o2, &o3, &o4],
    );
    let oc = conf.join("office.conf");
    t.w(&oc, t.read(&oc) + "machine=mac1\n");
    t.hc_on();
    let a7 = t.kit(&["task", "act", "2", "等 t7", "--wait", "ask:mac1/t7"]);
    t.hc_off();
    let c2 = t.read(&td.join("2.tsv"));
    let s = t.kit(&["task", "show", "2"]);
    t.check(
        "--wait ask:<this machine>/<tab>: kept as the tab here, shown as <machine>/<tab>",
        c2.lines().filter(|l| l.contains("\twait\t")).last().map(|l| f(l, 5)) == Some("ask:t7")
            && a7.has("（等 ask:mac1/t7）")
            && s.lines().any(|l| {
                l.strip_prefix("行動 #").is_some_and(|r| {
                    let r = r.trim_start_matches(|c: char| c.is_ascii_digit());
                    r.starts_with("：等 t7（") && r.ends_with("等 ask:mac1/t7）")
                })
            }),
        &[&a7, &s],
    );

    // ---------- a question taken back or replaced is not an answer (t1d6, t1d, home/t1: tradetest-auth → link2 → link3 → link6) ----------
    // (t8 asks q-old, t7's action waits for it; pending done of another (no wake); t7 asks q-new --replaces q-old: the wait moves, t8 told;
    // KIT_RS_AS_BASH: as kit.ps1 did it, kit-rs's own wake of who wrote the action is tests/sh/rs-write.sh's)
    let rp = td0.join("rp");
    t.w(&rp.join("tabs/t7/tab.tsv"), "agent\tdev\n");
    t.w(&rp.join("tabs/t8/tab.tsv"), "agent\tqa\n");
    std::fs::create_dir_all(td0.join("rpw")).unwrap();
    t.cd(td0.join("rpw"));
    t.env("AGENTKIT_CONFIG", &rp);
    t.env("KIT_RS_AS_BASH", "1");
    t.hc_on();
    let mut r1: Vec<String> = Vec::new();
    let mut add = |o: &Out| r1.extend(o.lines().map(String::from));
    ke(t, &[("KIT_TAB", "t7")], false, &["task", "new", "換題"]);
    ke(t, &[("KIT_TAB", "t8")], false, &["pending", "add", "--choice", "可以", "要你同意：建金鑰", "--id", "q-old", "--keep", "--task", "1"]);
    add(&ke(t, &[("KIT_TAB", "t8")], false, &["pending", "add", "--choice", "可以", "要你看：撤掉的", "--id", "q-gone", "--keep", "--task", "1"]));
    ke(t, &[("KIT_TAB", "t7")], false, &["task", "act", "1", "等金鑰", "--wait", "ask:q-old"]);
    ke(t, &[("KIT_TAB", "t7")], false, &["task", "act", "1", "等撤掉的", "--wait", "ask:q-gone"]);
    t.w(&log, "");
    add(&t.kit(&["pending", "done", "q-gone"]));
    r1.push(format!("sent: {}", t.read(&log).lines().filter(|l| l.starts_with("send")).count()));
    t.w(&log, "");
    let mut add = |o: &Out| r1.extend(o.lines().map(String::from));
    add(&ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "可以", "要你同意：建金鑰（新連結）", "--id", "q-new", "--keep", "--task", "1", "--replaces", "q-old"]));
    for l in t.read(&log).lines().filter(|l| l.starts_with("send")) {
        // (sed 's/--key [^ ]* //': the first)
        r1.push(match l.find("--key ") {
            Some(i) => match l[i + 6..].find(' ') {
                Some(j) => format!("{}{}", &l[..i], &l[i + 6 + j + 1..]),
                None => l.to_string(),
            },
            None => l.to_string(),
        });
    }
    if rp.join("notes/pending/q-old").exists() {
        r1.push("q-old still there".into());
    }
    let o = ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "可以", "--no-task", "t", "要你同意：x", "--id", "q-x", "--keep", "--replaces", "nope"]);
    r1.extend(o.lines().map(String::from));
    r1.push(format!("rc={}", o.rc));
    let sj = t.kit_out(&["task", "show", "1", "--json"]);
    let l = leaves(sj.text());
    let mut acts = Vec::new();
    for i in 1.. {
        let Some(k) = leaf(&l, &format!("acts\t{i}\tk")) else { break };
        let wv = match (leaf(&l, &format!("acts\t{i}\twait\tkind")), leaf(&l, &format!("acts\t{i}\twait\tkey"))) {
            (Some(a), Some(b)) => format!("'{}:{}'", a.trim_matches('"'), b.trim_matches('"')),
            _ => "None".into(),
        };
        let st = leaf(&l, &format!("acts\t{i}\tnow\tstate")).unwrap_or_default();
        acts.push(format!("({k}, {wv}, '{}')", st.trim_matches('"')));
    }
    r1.push(format!("[{}]", acts.join(", ")));
    // (#297) a signed question is never swapped for an unsigned one (--replaces, 取代 in the words, the same name); from another
    // machine: never over another tab's question, and 取代 in its words takes nothing
    let mut r2: Vec<String> = Vec::new();
    let mut a2 = |o: Out| r2.push(format!("{} {}", o.rc, o.text().trim_end()));
    ke(t, &[("KIT_TAB", "t8")], false, &["pending", "add", "--choice", "可以", "要你簽：放行", "--id", "q-sig", "--sign", "--keep", "--no-task", "t"]);
    a2(ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "可以", "要你看：y", "--id", "q-s2", "--keep", "--no-task", "t", "--replaces", "q-sig"]));
    a2(ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "可以", "要你看：取代「q-sig」", "--id", "q-s3", "--keep", "--no-task", "t"]));
    a2(ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "可以", "要你看：y", "--id", "q-sig", "--keep", "--no-task", "t"]));
    a2(ke(t, &[("KIT_TAB", "m2/t9")], false, &["pending", "add", "--choice", "可以", "要你看：z", "--id", "q-new", "--keep", "--no-task", "t"]));
    a2(ke(t, &[("KIT_TAB", "m2/t9")], false, &["pending", "add", "--choice", "可以", "要你看：取代「q-new」", "--id", "q-f2", "--keep", "--no-task", "t"]));
    a2(ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "可以", "要你同意：裝 setup 728。同意就在 t2 那格打「728 可以」", "--id", "q-t2", "--keep", "--no-task", "t"]));
    a2(ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "要你同意：裝 setup 728。同意就在 t2 那格打「728 可以」", "--id", "q-t2", "--keep", "--no-task", "t", "--by-hand", "root 的終端機"]));
    // (#492 12/18 prod-readonly-245) 「那格放行」 is going to that tab too
    let o = ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "同意", "要你同意：只讀查詢。同意請在 home/t2h 那格放行", "--id", "q-t3", "--keep", "--no-task", "t"]);
    assert!(o.rc != 0 && o.text().contains("不要叫站長去某一格打字") && !rp.join("notes/pending/q-t3").exists(), "{} {}", o.rc, o.text());
    // (#492 12/19 book-curator-reconnect) an MCP reconnect is a relaunch, not his
    let o = ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "已重連", "重連書籍策展員的 wiki 連線，讓它叫得到新的兩個查詢工具", "--id", "q-t4", "--keep", "--no-task", "t"]);
    assert!(o.rc != 0 && o.text().contains("kit tab relaunch") && !rp.join("notes/pending/q-t4").exists(), "{} {}", o.rc, o.text());
    // (#866) merging a PR is the repo's release path: the words in a step and its link count too; --by-hand still lets one through
    let o = ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "合了", "要你做：基底映像更新", "--step", "打開按 Merge", "--open", "https://git.example/o/r/pull/77", "--id", "q-t5", "--keep", "--no-task", "t"]);
    assert!(o.rc != 0 && o.text().contains("合併 PR 不用站長按") && !rp.join("notes/pending/q-t5").exists(), "{} {}", o.rc, o.text());
    let o = ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "合了", "合併 PR #77", "--id", "q-t5", "--keep", "--no-task", "t", "--by-hand", "只有他有這個 repo 的寫入權"]);
    assert!(o.rc == 0 && rp.join("notes/pending/q-t5").exists(), "{} {}", o.rc, o.text());
    let _ = std::fs::remove_file(rp.join("notes/pending/q-t5"));
    for x in ["q-sig", "q-s2", "q-s3", "q-new", "q-f2"] {
        r2.push(format!("{x} {}", rp.join("notes/pending").join(x).exists()));
    }
    let o = ke(t, &[("KIT_TAB", "t7")], false, &["pending", "add", "--choice", "可以", "要你簽：放行（新）", "--id", "q-s4", "--sign", "--keep", "--no-task", "t", "--replaces", "q-sig"]);
    r2.push(format!("{} q-sig {}", o.rc, rp.join("notes/pending/q-sig").exists()));
    t.hc_off();
    t.unenv("KIT_RS_AS_BASH");
    back(&mut *t);
    let r1 = r1.join("\n");
    let x1 = "記下了：q-gone（等到了跑 kit pending done q-gone）
拿掉了：q-gone
sent: 0
記下了：q-new（等到了跑 kit pending done q-new）；取代 q-old：收掉了，等它的 1 個行動改等 q-new，已告訴 t8
send --json --queue t8 [題目換了] 你掛的 q-old（要你同意：建金鑰）被 dev 換成 q-new，舊的收掉了；等它的行動改等 q-new
kit: --replaces：沒有 nope 這一題在等（kit pending 看有哪些）
rc=1
[(1, 'ask:q-new', 'waiting'), (2, 'ask:q-gone', 'waiting')]";
    t.check(
        "pending add: only it said; pending done (taken back): no one woken; --replaces: the waits move to the new one, a notice, the asker of the old told; a name not waiting: not_found",
        r1 == x1,
        &[&r1],
    );
    let r2 = r2.join("\n");
    let x2 = r#"1 kit: q-sig 要站長簽章才收：換掉它的題也要 --sign
1 kit: q-sig 要站長簽章才收：換掉它的題也要 --sign
1 kit: q-sig 要站長簽章才收：換掉它的題也要 --sign
1 kit: q-new 是 t7 掛的：別台的格不能蓋掉或取代它，換個 --id
0 記下了：q-f2（等到了跑 kit pending done q-f2）
1 kit: 不要叫站長去某一格打字：給 --choice 讓他在 App 按（要簽章的加 --sign，App 用指紋），你的格用 --wait ask:<題名> 等他按；真的只能他手做才加 --by-hand "為什麼"
0 記下了：q-t2（等到了跑 kit pending done q-t2）
q-sig true
q-s2 false
q-s3 false
q-new true
q-f2 true
0 q-sig false"#;
    t.check(
        "pending add (#297): a signed question not swapped for an unsigned one (--replaces, 取代, same name); from another machine not over another tab's, its 取代 takes nothing; --sign may",
        r2 == x2,
        &[&r2],
    );
    let o1 = t.kit(&["pending", "list"]);
    let o2 = t.kit(&["pending", "done"]);
    let o3 = t.kit(&["pending", "answer"]);
    let o4 = t.kit(&["pending", "list", "--task", "1"]);
    for id in ["q-show", "q-show2"] {
        t.kit(&["pending", "add", &format!("合併 {id}"), "--choice", "合了", "--id", id, "--keep", "--no-task", "t"]);
    }
    let (s1, s2, s3) = (t.kit(&["pending", "show", "q-show"]), t.kit(&["pending", "show", "q-sho"]), t.kit(&["pending", "show"]));
    t.check(
        "kit pending show ID: that question's lines only; one not there, a part of its name: said, exit 1; no name: the usage (#693)",
        s1.rc == 0 && s1.has("合併 q-show（") && s1.has("  選項：合了") && !s1.has("q-show2") && !s1.has("【") && s2.rc == 1 && s2.has("沒有在等的題「q-sho」") && s3.rc == 1 && s3.has("用法：kit pending"),
        &[&s1, &s2, &s3],
    );
    for id in ["q-show", "q-show2"] {
        t.kit(&["pending", "done", id]);
    }
    t.check(
        "kit pending list: as kit pending; a usage error: that subcommand's usage only",
        o1.rc == 0 && o4.rc == 1 && o4.has("用法：kit pending") && o2.text() == "kit: 用法：kit pending done <名字>" && o3.text().starts_with("kit: 用法：kit pending answer <名字> <你的回答> ") && !o3.has("pending add"),
        &[&o1, &o2, &o3],
    );

    // ---------- kit office mine (找我的): stuck only the cards for jay; every action waiting with reason: not stuck (01:18 #77, t1cy) ----------
    let mc = td0.join("mine");
    let (p, fu) = (now_s() - 10800, now_s() + 7200);
    t.w(&mc.join("notes/tasks/1.tsv"), format!("{p}\tnew\tdev\tt7\t內部卡卡住\tweb\n{p}\ttake\tdev\tt7\t\t\n{p}\tact\tdev\tt7\t做事\t|\n"));
    t.w(&mc.join("notes/tasks/2.tsv"), format!("{p}\tnew\t\t\t站長開的卡住\tweb\n{p}\ttake\tdev\tt7\t\t\n{p}\tact\tdev\tt7\t做事\t|\n"));
    t.w(& &mc.join("notes/tasks/3.tsv"),
        format!("{p}\tnew\tdev\tt7\t都在等\tweb\n{p}\ttake\tdev\tt7\t\t\n{p}\tact\tdev\tt7\t等時間\t|\n{p}\twait\tdev\tt7\ttime:{fu}\t1|{fu}\n{p}\tact\tdev\tt7\t等上一項\t1|\n"),
    );
    std::fs::create_dir_all(mc.join("w")).unwrap();
    t.cd(mc.join("w"));
    t.env("AGENTKIT_CONFIG", &mc);
    let mi = t.kit_out(&["office", "mine", "--json"]);
    let pa = t.kit_out(&["office", "patrol", "--json"]);
    let (m1, m2) = (ids(mi.text(), "items", "card", "kind", "stuck"), ids(pa.text(), "stuck", "id", "why", "idle"));
    t.check(
        "office mine: stuck only a card for jay (for_you not none); patrol: idle not when every action waits (time to come, another action not done)",
        m1 == "[2]" && m2 == "[1, 2]",
        &[&m1, &m2],
    );
    // ---------- kit status --json --with patrol,mine: one exec for the panel and the phone (was status, patrol, mine every 5-15 s) ----------
    let pa = t.kit_out(&["office", "patrol", "--json"]);
    let mi = t.kit_out(&["office", "mine", "--json"]);
    let sw = t.kit_out(&["status", "--json", "--fields", "tasks", "--lite", "--with", "patrol,mine"]);
    let h = t.kit_out(&["status", "--json", "--fields", "tasks", "--with", "patrol,mine", "--since-hash", ""]).json("hash");
    let o2 = t.kit_out(&["status", "--json", "--fields", "tasks", "--with", "patrol,mine", "--since-hash", &h]);
    let o3 = t.kit(&["status", "--json", "--with", "nope"]);
    // (#1451) --lite: no card's pages (the list draws none); without it as before.
    let pg = t.dir().join("small-page.md");
    t.w(&pg, "x\n");
    let pn = t.kit(&["task", "new", "附檔很多的任務", "--channel", "dev"]);
    let pk: String = pn.text().split('#').nth(1).unwrap_or("").chars().take_while(|c| c.is_ascii_digit()).collect();
    let ps = t.kit(&["task", "say", &pk, "附檔", "--page", &pg.display().to_string()]);
    let full = t.kit_out(&["status", "--json", "--fields", "tasks"]);
    let small = t.kit_out(&["status", "--json", "--fields", "tasks", "--lite"]);
    let sw1 = t.kit_out(&["task", "show", &pk, "--json"]);
    t.check(
        "status --lite: the cards without their pages, status and the card itself with them",
        full.has("\"pages\": [{") && !small.has("\"pages\": [{") && small.has("附檔很多的任務") && sw1.has("small-page.md"),
        &[&pn, &ps, &full, &small, &sw1],
    );
    back(&mut *t);
    let keys = json_keys(sw.text(), "");
    let whole = |s: &str| leaves(s).into_iter().collect::<BTreeMap<_, _>>();
    t.check(
        "status --with patrol,mine: the same JSON as office patrol --json and office mine --json; with --since-hash: the hash over all of it; a wrong name: usage",
        sub(sw.text(), "patrol") == whole(pa.text()) && sub(sw.text(), "mine") == whole(mi.text()) && keys.len() >= 2 && keys[keys.len() - 2..] == ["patrol".to_string(), "mine".to_string()] && o2.text() == format!("{{\"same\": true, \"hash\": \"{h}\"}}") && o3.rc != 0,
        &[&sw, &pa, &mi, &o2],
    );

    // ---------- --proof, say too long: cut (a character whole) and kept, the whole as a notice on the card (t6f, t1p, t2, t10v) ----------
    let lgd = td0.join("lg");
    std::fs::create_dir_all(lgd.join("c")).unwrap();
    std::fs::create_dir_all(lgd.join("w")).unwrap();
    t.cd(lgd.join("w"));
    t.env("AGENTKIT_CONFIG", lgd.join("c"));
    t.kit(&["task", "new", "長的"]);
    t.kit(&["task", "act", "1", "寫長的"]);
    let mut g1: Vec<String> = Vec::new();
    g1.extend(t.kit(&["task", "say", "1", &format!("{}尾", "長".repeat(533))]).lines().map(String::from));
    g1.extend(t.kit(&["task", "act", "1", "1", "done", "--proof", &format!("看了 /etc/hosts {}", "證".repeat(130))]).lines().map(String::from));
    t.kit(&["task", "new", "收掉長的"]);
    t.kit(&["task", "act", "2", "不做的"]);
    let dl = t.kit(&["task", "act", "2", "1", "drop", "--why", &format!("跟 #1 重複{}尾", "，那邊做了".repeat(30))]);
    let dc = t.kit(&["task", "show", "2", "--all"]);
    back(&mut *t);
    let card = std::fs::read(lgd.join("c/notes/tasks/1.tsv")).unwrap_or_default();
    // (cut -f2,5 | LC_ALL=C awk '{ print $1, length($2), substr($2, length($2) - 17) }': bytes)
    for l in card.split(|&c| c == b'\n').filter(|l| !l.is_empty()) {
        let fl: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let (k, x) = (fl.get(1).copied().unwrap_or(b""), fl.get(4).copied().unwrap_or(b""));
        let tail = &x[x.len().saturating_sub(18)..];
        g1.push(format!("{} {} {}", String::from_utf8_lossy(k), x.len(), String::from_utf8_lossy(tail)));
    }
    let done = card.split(|&c| c == b'\n').map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>()).find(|v| v.get(1) == Some(&b"actdone".as_slice()));
    let proof_ok = done.map_or(true, |v| v.get(6).is_some_and(|p| p.len() <= 300 && p.ends_with("全文另存）".as_bytes())));
    let num_line = |l: &str, pre: &str, post: &str| l.strip_prefix(pre).and_then(|r| r.strip_suffix(post)).is_some_and(|d| d.bytes().all(|c| c.is_ascii_digit()));
    let g1s = g1.join("\n");
    t.check(
        "say over 1500 bytes, --proof over 300: kept cut with …（全文另存）, the whole a notice after it, said once each",
        g1.iter().filter(|l| l.contains("全文另存成卡上一則")).count() == 2
            && g1.iter().any(|l| l == "reply 1500 （全文另存）")
            && g1.iter().any(|l| num_line(l.as_str(), "notice ", " 長長長長長尾"))
            && g1.iter().any(|l| l.strip_prefix("notice 4").and_then(|r| r.strip_suffix(" 證證證證證證")).is_some_and(|d| d.len() == 2 && d.bytes().all(|c| c.is_ascii_digit())))
            && proof_ok,
        &[&g1s],
    );

    t.check(
        "drop --why over 300 bytes: kept cut, the whole a notice after it",
        dl.text().contains("--why 超過 300 bytes：") && dc.text().contains("…（全文另存）") && dc.text().contains("收掉的理由全文：") && dc.text().contains("那邊做了尾"),
        &[&dl, &dc],
    );

    // ---------- kit task say --to several (t1d6) ----------
    t.w(&log, "");
    t.hc_on();
    let o1 = ke(t, &[("HC_TERMINAL_ID", "t9")], true, &["task", "say", "2", "兩格都看", "--to", "qa", "--to", "dev", "--json"]);
    ke(t, &[("HC_TERMINAL_ID", "t9")], false, &["task", "say", "2", "逗號也行", "--to", "qa,dev,qa"]);
    t.hc_off();
    let lg = t.read(&log);
    let l = leaves(o1.text());
    let mut to: Vec<String> = l.iter().filter(|x| x.0.starts_with("to\t")).map(|x| x.1.clone()).collect();
    to.sort();
    let cnt = |s: &str, p: &str| s.lines().filter(|l| l.contains(p)).count();
    t.check(
        "say --to a --to b, --to a,b: one line on the card, sent to each (once)",
        to == ["\"t7\"", "\"t8\""] && cnt(&lg, "兩格都看") == 2 && cnt(&t.read(&td.join("2.tsv")), "\t兩格都看\t") == 1 && cnt(&lg, "逗號也行") == 2,
        &[&o1, &lg],
    );

    // ---------- kit task list --state done --since 2h (t4yj: to see what was closed) ----------
    let ls = td0.join("ls");
    let (p, q) = (now_s() - 3 * 3600, now_s() - 600);
    t.w(&ls.join("notes/tasks/1.tsv"), format!("{p}\tnew\t\t\t早收的\tweb\n{p}\tdone\t\t\t好\t\t證\n"));
    t.w(&ls.join("notes/tasks/2.tsv"), format!("{p}\tnew\t\t\t剛收的\tweb\n{q}\tdone\t\t\t好\t\t證\n"));
    t.w(&ls.join("notes/tasks/3.tsv"), format!("{q}\tnew\t\t\t還在做\tweb\n"));
    std::fs::create_dir_all(ls.join("w")).unwrap();
    t.cd(ls.join("w"));
    t.env("AGENTKIT_CONFIG", &ls);
    let tl = |t: &mut Ctx, a: &[&str]| {
        let a: Vec<&str> = ["task", "list"].into_iter().chain(a.iter().copied()).chain(["--json"]).collect();
        ids(t.kit_out(&a).text(), "tasks", "id", "", "")
    };
    let (l1, l2, l3) = (tl(&mut *t, &["--state", "done", "--since", "2h"]), tl(&mut *t, &["--state", "done"]), tl(&mut *t, &["--since", "1h"]));
    let o4 = t.kit(&["task", "list", "--since", "2x"]);
    t.check(
        "task list --state done --since 2h: the done ones closed in 2 hours; --state alone; --since alone (done too); a bad --since: usage",
        l1 == "[2]" && l2 == "[2, 1]" && l3 == "[3, 2]" && o4.rc != 0,
        &[&l1, &l2, &l3, &o4],
    );

    // ---------- kit task show: a split meeting's replies folded into one line, its conclusion shown; --all: every one (t1cy) ----------
    let p = now_s() - 600;
    t.w(& &ls.join("notes/tasks/4.tsv"),
        format!("{p}\tnew\tdev\tt7\t分工卡\tweb\n{p}\ttake\tdev\tt7\t\t\n{p}\tmeet\tdev\tt7\t分工\tqa,ops\n{p}\treply\tqa\tt8\t不歸我\t\n{p}\treply\tops\tt5\t不是我的事\t\n{p}\tmeetend\tdev\tt7\t照原計畫\t1\n{p}\tact\tdev\tt7\t做下去\t|\n{p}\treply\tqa\tt8\t後來的話\t\n"),
    );
    let s1 = t.kit(&["task", "show", "4"]);
    let s2 = t.kit(&["task", "show", "4", "--all"]);
    back(&mut *t);
    t.check(
        "task show: 分工 replies one line (N 則分工會議回覆), the conclusion, other words kept; --all: each reply",
        s1.lines().any(|l| l == "  2 則分工會議回覆（kit task show 4 --all 看全部）") && s1.lines().any(|l| l == "  結論：照原計畫") && !s1.has("不歸我") && s1.has("後來的話") && s2.has("不歸我") && !s2.has("則分工會議回覆"),
        &[&s1, &s2],
    );

    // ---------- hc send of what the card sent already (kit task say --to, 10 minutes): refused; to another machine: told kit task say (seven cells) ----------
    t.hc_on();
    ke(t, &[("HC_TERMINAL_ID", "t7")], false, &["task", "say", "2", "請看 parser 那一段", "--to", "qa"]);
    t.hc_off();
    let d1 = hk(t, "t7", "hc send t8 \"[#my-repo #2] 請看 parser 那一段\"");
    let d2 = hk(t, "t7", "hc send t8 \"[#my-repo #2] 別的話\"");
    let d3 = hk(t, "t8", "hc send t8 \"[#my-repo #2] 請看 parser 那一段\"");
    let d4 = hk(t, "t7", "hc send home/t2 \"[#my-repo #2] 跨機器\"");
    let (m1, m2) = (hk(t, "t7", "hc send t8 \"[#my-repo #2] PR 802 併了（標示保留）。\""), hk(t, "t7", "hc send t8 \"[#my-repo #2] PR 802 併了，請接著存下一頁\""));
    t.check(
        "sendcheck: only that a PR is merged: refused, kit task say told; with something to do in it: nothing (#1149)",
        json(&m1, "hookSpecificOutput.permissionDecision") == "deny" && m1.contains("kit task say 2") && m2.is_empty(),
        &[&m1, &m2],
    );
    t.check(
        "sendcheck: the same words to the same cell (its agent named in --to) said on the card by this tab: refused 已經用卡片送到了; other words, another tab: nothing; another machine: kit task say told",
        json(&d1, "hookSpecificOutput.permissionDecision") == "deny"
            && json(&d1, "hookSpecificOutput.permissionDecisionReason").trim_start_matches('"').starts_with("已經用卡片送到了")
            && d2.is_empty()
            && d3.is_empty()
            && json(&d4, "hookSpecificOutput.additionalContext").contains("kit task say 2 --to home/t2"),
        &[&d1, &d2, &d3, &d4],
    );

    // ---------- commit-msg: a Task: line written wrong, Task: not in the last paragraph: said how (t6f) ----------
    let (cm1, cm2) = (td0.join("cm1"), td0.join("cm2"));
    t.w(&cm1, "fix\n\nTask: #2 (parser)\nCo-Authored-By: a <b@c>\n");
    t.w(&cm2, "fix\n\nTask: 2\n\nCo-Authored-By: a <b@c>\n");
    let c1 = t.kit(&["task", "check-commit", &cm1.to_string_lossy()]);
    let c2 = t.kit(&["task", "check-commit", &cm2.to_string_lossy()]);
    t.check(
        "check-commit: Task: written wrong: says Task: N; in its own paragraph: Task: 要放在最後一段（跟 Co-Authored-By 同一段，中間不要空行）",
        c1.text() == "kit: 「Task: #2 (parser)」寫錯了：要寫成 Task: N（只有卡號），放在最後一段（跟 Co-Authored-By 同一段，中間不要空行）" && c2.text().starts_with("kit: Task: 要放在最後一段（跟 Co-Authored-By 同一段，中間不要空行）"),
        &[&c1, &c2],
    );

    // ---------- kit event on <name> with no action waiting: the on: names cards wait for (t1p: spelled another way) ----------
    t.kit(&["task", "act", "2", "等背景", "--wait", "on:build-x"]);
    let v1 = t.kit(&["event", "on", "buildx", "done"]);
    let v2 = t.kit(&["event", "on", "other-thing", "done"]);
    t.check(
        "event on <name> no one waits for: a name like it that is waited for said (#N 行動 k), others not",
        v1.lines().any(|l| {
            l.strip_prefix("  名字很像、正在等的 on: build-x（#2 行動 ").is_some_and(|r| r.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with("）（拼錯的話"))
        }) && !v2.text().contains("正在等的 on:"),
        &[&v1, &v2],
    );

    // ---------- #377 B: --wait on:<name> no other open action names: said then, and the patrol lists it ----------
    let w1 = t.kit(&["task", "act", "2", "等沒人發的", "--wait", "on:nobody-y"]);
    t.kit(&["task", "act", "2", "做完跑 kit event on nobody-z done"]);
    let w2 = t.kit(&["task", "act", "2", "等有人發的", "--wait", "on:nobody-z"]);
    // (#492 action 355) a live every on:<name> rule: a script outside the cards sends it, so no 提醒
    let r3 = t.kit(&["task", "act", "2", "寫日報", "--every", "on:nobody-r", "--agent", "t7"]);
    let w3 = t.kit(&["task", "act", "2", "等規則那邊發的", "--wait", "on:nobody-r"]);
    let pj = t.kit_out(&["office", "patrol", "--json"]);
    t.check(
        "--wait on:<name> no open action names (#377 B): 提醒 then; the patrol's on_nobody lists it, not one an action or a live every on: rule names",
        w1.has("提醒：沒有哪項沒做完的行動提到 nobody-y")
            && r3.has("記下定期")
            && !w2.has("提醒：沒有哪項")
            && !w3.has("提醒：沒有哪項")
            && pj.text().contains("等 on:nobody-y：等沒人發的")
            && !pj.text().contains("on:nobody-z")
            && !pj.text().contains("on:nobody-r"),
        &[&w1, &w2, &r3, &w3, &pj],
    );
    // (#492 action 357) a second live rule for the same on: event: said, with how to stop the first
    let r4 = t.kit(&["task", "act", "2", "寫日報（新格）", "--every", "on:nobody-r", "--agent", "t8"]);
    t.check(
        "a second every on:<name> rule on the card: 提醒 names the first one and its cell; the first rule alone had none",
        !r3.has("提醒：定期") && r4.has("記下定期") && r4.has("也是 on:nobody-r（給 t7），每次這個事件會開兩項") && r4.has("stop --why"),
        &[&r3, &r4],
    );

    // ---------- this kit older than the newest signed one: stopcheck says so (t1d6: a Mac on 0.32.33 a day) ----------
    // (a kit installed from a clone: its folder's .repo, its VERSION above it; kit-rs told its folder, KIT_RS_LIB)
    let (inst, ks, appr, kc) = (td0.join("inst"), td0.join("ksrc"), td0.join("appr"), td0.join("kc"));
    t.w(&inst.join("VERSION"), t.read(&t.repo().join("VERSION")));
    let head = t.git(&t.repo(), &["rev-parse", "HEAD"]);
    t.w(&inst.join("unix/.rev"), format!("{head}\n"));
    t.w(&ks.join("VERSION"), "99.0.0\n");
    t.git(&ks, &["init", "-q"]);
    t.git_commit(&ks, "v");
    t.git(&ks, &["remote", "add", "origin", "https://example.com/me/agentkit.git"]);
    t.w(&inst.join("unix/.repo"), format!("{}\n", ks.display()));
    t.w(&appr.join("approved.txt"), format!("serial: 1\nagentkit {}\n", t.git(&ks, &["rev-parse", "HEAD"])));
    t.w(&kc.join("machine.yaml"), format!("approvals: {}\n", appr.display()));
    let u = t.repo().join("unix");
    t.cd(&td0);
    t.env("AGENTKIT_CONFIG", &kc);
    for (k, v) in [("KIT_RS_LIB", inst.join("unix")), ("KIT_LIB", inst.join("unix"))] {
        t.env(k, v);
    }
    let b1 = t.kit(&["task", "stopcheck"]);
    for (k, v) in [("KIT_RS_LIB", u.clone()), ("KIT_LIB", u.clone())] {
        t.env(k, v);
    }
    let want = format!("這台 kit {}，最新 99.0.0：kit self-update", t.ver());
    t.check("stopcheck: 這台 kit <this>，最新 99.0.0：kit self-update", b1.lines().any(|l| l == want), &[&b1]);

    // ---------- kit note for an agent of another user (sudo -u jay kit note from root's tab): ps sees it; --tab names the tab (home/t2) ----------
    t.env("AGENTKIT_CONFIG", &conf);
    let n1 = t.kit_out(&["note", "--pid", "1", "--tab", "t5", "--json", "root 的格寫進度"]);
    back(&mut *t);
    t.check("note --pid of a process kill -0 is refused for (pid 1): written; --tab: its tab", n1.json("tab") == "t5" && n1.json("text") == "root 的格寫進度", &[&n1]);

    // ---------- #1120: a way of writing that stops the cell at "Do you want to proceed?" ----------
    let z = "for f in ${(f)L}; do wc -l $f; done";
    let quiet = |x: &str| x == "rc=0";
    let no = |x: &str| x.contains("\"permissionDecision\": \"deny\"") && x.contains("while IFS= read -r") && x.contains("就停下來，不要再換寫法") && x.ends_with("rc=0");
    let r: Vec<String> = [z, z, z, "ls", z].iter().map(|c| ask(t, "s-1", "Bash", c)).collect();
    let l = t.read(conf.join("asks.tsv"));
    t.check(
        "sendcheck: ${(f)x}: refused with the plain way to write it; twice in a row, the third let by (its question asked); another command in between: refused again; asks.tsv: when, the tab, the rule, never the command (#1120)",
        no(&r[0]) && no(&r[1]) && quiet(&r[2]) && quiet(&r[3]) && no(&r[4]) && l.lines().count() == 3 && l.lines().all(|x| x.split('\t').skip(1).eq(["t5", "zsh"])),
        &[&r.join("\n"), &l],
    );
    let mut said = Vec::new();
    // what a person has to allow, whatever its writing; the other tool; a like shape in bash's own; what can't be read
    for (tool, c) in [("Bash", "for f in ${(f)L}; do rm -f $f; done"), ("Bash", "chmod 600 ${(f)L}"), ("Bash", "cat ~/.ssh/${(f)L}"), ("Bash", "git push ${(f)L}"), ("PowerShell", z), ("PowerShell", "foreach ($f in $L) { gc ${f} }"), ("Bash", "echo ${x#*:} ${x:-${y}}")] {
        said.push(ask(t, "s-2", tool, c));
    }
    for j in ["", "{", "[]", "{\"tool_name\":\"Bash\"}", "{\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"echo ${(f)L}\"}}", "{\"session_id\":\"../x\",\"tool_name\":\"Bash\",\"tool_input\":{\"command\":\"echo ${(f)L}\"}}"] {
        said.push(raw(t, j));
    }
    // (it can't be counted: a file where its folder goes)
    let _ = std::fs::remove_dir_all(conf.join("asks"));
    t.w(conf.join("asks"), "");
    said.push(ask(t, "s-3", "Bash", z));
    let _ = std::fs::remove_file(conf.join("asks"));
    t.check("sendcheck: nothing said of a delete, rights, a key, a push, PowerShell, bash's own ${…}, an input it can't read or count (#1120)", said.iter().all(|x| quiet(x)), &[&said.join("\n")]);
    t.check("sendcheck: none of it ever allows (#1120)", !r.iter().chain(&said).any(|x| x.contains("allow") || x.contains("\"ask\"")), &[]);
}
