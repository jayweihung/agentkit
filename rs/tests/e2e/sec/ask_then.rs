//! kit pending add --then, Herdr's notice.kit-ask, the Stop hook on its last words (kit 0.32.34, kit api 1.63, #256)
//! (tests/sh/ask-then.sh, tests/ps/ask-then.ps1). jay 12/9: tabs ended on a bare 「還在等你：1. … 2. …」 and sat idle. A fake hc
//! keeps what it was asked (log) and hc doc set's document (doc, on stdin). The sh side's steps on Linux and macOS, the ps
//! side's own on Windows.
use crate::ctx::{json, Ctx};
use std::collections::BTreeMap;

/// a JSON string's text (its quotes off, \ escapes read); anything else as it is
fn uq(v: &str) -> String {
    let Some(s) = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) else { return v.to_string() };
    let (mut o, mut c) = (String::new(), s.chars());
    while let Some(x) = c.next() {
        if x != '\\' {
            o.push(x);
            continue;
        }
        match c.next() {
            Some('n') => o.push('\n'),
            Some('t') => o.push('\t'),
            Some('r') => o.push('\r'),
            Some('b') => o.push('\u{8}'),
            Some('f') => o.push('\u{c}'),
            Some('u') => {
                let h: String = c.by_ref().take(4).collect();
                let mut n = u32::from_str_radix(&h, 16).unwrap_or(0xFFFD);
                if (0xD800..0xDC00).contains(&n) && c.as_str().starts_with("\\u") {
                    let l: String = c.by_ref().skip(2).take(4).collect();
                    n = 0x10000 + ((n - 0xD800) << 10) + (u32::from_str_radix(&l, 16).unwrap_or(0xDC00) - 0xDC00);
                }
                o.push(char::from_u32(n).unwrap_or('\u{FFFD}'));
            }
            Some(y) => o.push(y),
            None => {}
        }
    }
    o
}
/// TEXT as a JSON string, quotes and all
fn jstr(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
/// JSON J's leaves: keys joined by "." -> value (a string without its quotes); None: not JSON
fn flat(j: &str) -> Option<BTreeMap<String, String>> {
    let d = kit_rs::json::Doc::parse(j.as_bytes()).ok()?;
    let mut r = BTreeMap::new();
    for l in String::from_utf8_lossy(&d.leaves()).lines() {
        let mut p: Vec<&str> = l.split('\t').collect();
        let v = p.pop()?;
        r.insert(p.join("."), uq(v));
    }
    Some(r)
}
/// kit pending --json's "pending": each question by its id: its leaves (keys below it joined by "."), and its keys in order
fn pend(j: &str) -> BTreeMap<String, (BTreeMap<String, String>, Vec<String>)> {
    let Ok(d) = kit_rs::json::Doc::parse(j.as_bytes()) else { return BTreeMap::new() };
    let mut by: BTreeMap<usize, (BTreeMap<String, String>, Vec<String>)> = BTreeMap::new();
    for l in String::from_utf8_lossy(&d.leaves()).lines() {
        let mut p: Vec<&str> = l.split('\t').collect();
        let Some(v) = p.pop() else { continue };
        if p.len() < 3 || p[0] != "pending" {
            continue;
        }
        let Ok(i) = p[1].parse::<usize>() else { continue };
        let e = by.entry(i).or_default();
        e.0.insert(p[2..].join("."), uq(v));
        if e.1.last().map(String::as_str) != Some(p[2]) {
            e.1.push(p[2].to_string());
        }
    }
    by.into_values().map(|(m, k)| (m.get("id").cloned().unwrap_or_default(), (m, k))).collect()
}
/// the array of strings at KEY (KEY.1, KEY.2 … in a flat map; "[]": none)
fn strs(m: &BTreeMap<String, String>, key: &str) -> Vec<String> {
    (1..).map_while(|i| m.get(&format!("{key}.{i}")).cloned()).collect()
}

const IDS: &str = "站長看不懂只列題名：一次帶他做一件——這是什麼（白話）、在哪裡按什麼、按了之後會怎樣；其他的在 Kit『等你』那頁排好就好。";
const ASK: &str = "要站長做的事掛成題目，App 才能帶他一題一題做：kit pending add \"<白話一句是什麼>\" --task <卡號> --then \"<按了之後會怎樣>\" --choice …（只能他手做的加 --by-hand）；回覆裡不要列題名，說『在等你那頁』就好。這一格別的題不算；同一件事已經掛了就把話說成跟那題一樣。";

pub fn run(t: &mut Ctx) {
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TAB");
    t.unenv("CLAUDECODE");
    if t.win() {
        return win(t);
    }
    let fh = t.dir().join("fakehc");
    let hc = t.bin().join("hc");
    t.w(&hc, "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FH/log\"\n[ \"$1\" = doc ] && { cat >> \"$FH/doc\"; echo >> \"$FH/doc\"; }\nexit 0\n");
    t.run("chmod", &["755", &hc.to_string_lossy()]);
    let _ = std::fs::create_dir_all(&fh);
    t.env("FH", &fh);
    let (log, doc) = (fh.join("log"), fh.join("doc"));
    let kc = t.home().join(".config/agentkit");
    let pd = kc.join("notes/pending");
    let c = json(t.kit_out(&["task", "new", "上線的卡", "--json"]).text(), "id");
    let r1 = t.kit(&["pending", "add", "要你同意：上線新版", "--id", "q1", "--keep", "--choice", "好", "--task", &c, "--then", "新版會在 5 分鐘內上線"]);
    t.kit(&["pending", "add", "--no-task", "t", "要你看：沒寫按了之後", "--id", "q2", "--keep", "--choice", "好"]);
    t.kit(&["pending", "add", "--no-task", "t", "看就好的事", "--id", "q3", "--keep", "--fyi"]);
    let q4 = format!("要你同意：{}", "字".repeat(90));
    t.kit(&["pending", "add", "--no-task", "t", &q4, "--id", "q4", "--keep", "--choice", "好"]);
    let o1 = t.kit(&["pending"]);
    let pj = t.kit_out(&["pending", "--json"]).text().to_string();
    let e1 = t.kit(&["pending", "add", "--no-task", "t", "x", "--id", "q5", "--keep", "--then", ""]);
    let p = pend(&pj);
    // (grep -A3 "^q1：": the line and the three after it)
    let ol: Vec<&str> = o1.text().split('\n').collect();
    let a3 = ol.iter().enumerate().filter(|(_, l)| l.starts_with("q1：")).any(|(i, _)| ol[i..(i + 4).min(ol.len())].contains(&"  按了之後：新版會在 5 分鐘內上線"));
    let then_ok = p.get("q1").is_some_and(|(m, k)| m.get("then").map(String::as_str) == Some("新版會在 5 分鐘內上線") && k.len() >= 4 && k[k.len() - 4] == "then")
        && p.get("q2").is_some_and(|(m, _)| m.get("then").map(String::as_str) == Some("null"));
    t.check(
        "pending add --then: kept with the question (a TAB then line), 按了之後 in kit pending, then in --json (null without); empty: usage",
        r1.rc == 0 && t.read(&pd.join("q1")).split('\n').any(|l| l == "\tthen\t新版會在 5 分鐘內上線") && a3 && then_ok && e1.rc != 0 && !pd.join("q5").exists(),
        &[&r1, &o1, &pj, &e1],
    );
    let s1 = p.get("q1").and_then(|(m, _)| m.get("since").cloned()).unwrap_or_default();
    let doc1 = t.read(&doc);
    let lg = t.read(&log);
    let d: Vec<BTreeMap<String, String>> = doc1.split('\n').filter(|l| !l.trim().is_empty()).filter_map(flat).collect();
    let want0: BTreeMap<String, String> = [
        ("id", format!("q1@{s1}")),
        ("title", "有一件要你做".into()),
        ("body", format!("#{c} 上線的卡：要你同意：上線新版")),
        ("task", c.clone()),
        ("ask", "q1".into()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let g = |i: usize, k: &str| d.get(i).and_then(|m| m.get(k)).cloned().unwrap_or_default();
    t.check(
        "pending add: a question for jay writes Herdr's notice.kit-ask (on stdin: id@since, 有一件要你做, the question cut to 80, card, ask); --fyi: not",
        lg.split('\n').filter(|l| *l == "doc set notice.kit-ask -").count() == 3
            && d.len() >= 3
            && d[0] == want0
            && g(1, "ask") == "q2"
            && g(1, "task") == "null"
            && g(2, "ask") == "q4"
            && g(2, "body").chars().count() == 80
            && g(2, "body").ends_with("字…"),
        &[&lg, &doc1],
    );
    // #152 action 60: two or more asked in 10 minutes: 「有 N 件要你做」; the cards' machine's core (tasks=) and the asking tab's too. #295: kit pending notify
    let ntc = t.dir().join("ntc");
    t.w(&log, "");
    t.w(&doc, "");
    t.w(&ntc.join("office.conf"), "machine=me1\ntasks=cards1\n");
    t.env("AGENTKIT_CONFIG", &ntc);
    t.env("KIT_TASKS_HERE", "1");
    t.kit(&["pending", "add", "--no-task", "t", "要你同意：留在這台", "--id", "n1", "--keep", "--choice", "好"]);
    t.env("KIT_TAB", "far1/t3");
    t.kit(&["pending", "add", "--no-task", "t", "要你同意：別台問的", "--id", "n2", "--keep", "--choice", "好"]);
    t.unenv("KIT_TAB");
    let a = t.kit(&["pending", "notify", "n1"]);
    let ra = a.rc;
    let b = t.kit(&["pending", "notify", "n1", "--json"]);
    let rc_none = t.kit(&["pending", "notify", "nosuch"]).rc;
    let mut n1 = {
        // (in order: notify's words, its rc, --json's line, nosuch's rc)
        let mut v: Vec<String> = a.text().split('\n').filter(|_| !a.text().is_empty()).map(String::from).collect();
        v.push(format!("rc={ra}"));
        v.extend(b.text().split('\n').filter(|_| !b.text().is_empty()).map(String::from));
        v.push(format!("rc={rc_none}"));
        v
    };
    t.unenv("AGENTKIT_CONFIG");
    t.unenv("KIT_TASKS_HERE");
    n1.extend(t.read(&log).split('\n').filter(|l| l.starts_with("doc set")).map(String::from));
    for m in t.read(&doc).split('\n').filter(|l| !l.trim().is_empty()).filter_map(flat) {
        let id = m.get("id").cloned().unwrap_or_default();
        n1.push(format!("{} {} {}", m.get("title").cloned().unwrap_or_default(), m.get("ask").cloned().unwrap_or_default(), id.split('@').next().unwrap_or("")));
    }
    let n1 = n1.join("\n");
    let want = [
        "再提醒一次了：n1",
        "rc=0",
        "{\"id\": \"n1\", \"notified\": true}",
        "rc=1",
        "doc set notice.kit-ask -",
        "doc set notice.kit-ask - --on cards1",
        "doc set notice.kit-ask -",
        "doc set notice.kit-ask - --on cards1",
        "doc set notice.kit-ask - --on far1",
        "doc set notice.kit-ask -",
        "doc set notice.kit-ask - --on cards1",
        "doc set notice.kit-ask -",
        "doc set notice.kit-ask - --on cards1",
        "有一件要你做 n1 n1",
        "有一件要你做 n1 n1",
        "有 2 件要你做 n2 n2",
        "有 2 件要你做 n2 n2",
        "有 2 件要你做 n2 n2",
        "有 2 件要你做 n1 n1",
        "有 2 件要你做 n1 n1",
        "有 2 件要你做 n1 n1",
        "有 2 件要你做 n1 n1",
    ]
    .join("\n");
    let titles: Vec<String> = d.iter().take(3).map(|m| m.get("title").cloned().unwrap_or_default()).collect();
    t.check(
        "pending add: 2 or more in 10 minutes 有 N 件要你做 (a --fyi not counted); tasks=: the cards' machine's core too, a far tab's: its machine's; notify ID: written again (#152 action 60, #295)",
        titles == ["有一件要你做", "有 2 件要你做", "有 3 件要你做"] && n1 == want,
        &[&doc1, &n1],
    );

    // the Stop hook: its last words (the transcript) name question ids, or ask jay with no question of this tab open
    t.w(&kc.join("tabs/t9/tab.tsv"), "agent\tops\n");
    let tr = t.dir().join("tr.jsonl");
    let said = |t: &Ctx, s: &str| t.w(&tr, format!("{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":{}}}]}}}}\n", jstr(s)));
    // (echo {…} | HC_TERMINAL_ID=t9 kit task stopcheck --hook 2>/dev/null: its stdout, the new lines at the end gone)
    let inp = t.dir().join("hook-in.json");
    let hks = |t: &mut Ctx, x: &str| -> String {
        t.w(&inp, format!("{{\"session_id\":\"s\",\"transcript_path\":\"{}\"{x}}}\n", tr.display()));
        t.env("HC_TERMINAL_ID", "t9");
        let k = t.kit_rs().to_string_lossy().into_owned();
        let o = t.run("sh", &["-c", "\"$0\" task stopcheck --hook < \"$1\" 2>/dev/null", &k, &inp.to_string_lossy()]);
        t.unenv("HC_TERMINAL_ID");
        o.text().to_string()
    };
    let block = |h: &str, why: &str| flat(h).is_some_and(|m| m.len() == 2 && m.get("decision").map(String::as_str) == Some("block") && m.get("reason").map(String::as_str) == Some(why));
    said(t, "做完了。\n還在等你：\n1. q1\n2. q2");
    let (h1, h2) = (hks(t, ""), hks(t, ""));
    said(t, "還差一步：q4");
    let h3 = hks(t, "");
    said(t, "請在手機『找我的』最上面那題 q1 按『同意』，按了之後新版就會上線，大約五分鐘後可以看。");
    let h4 = hks(t, "");
    said(t, "版本 q10、q11 和 xq1 都測過了。");
    let h5 = hks(t, "");
    let tt = t.read(&kc.join("tabs/t9/tab.tsv"));
    t.check(
        "stopcheck --hook: its last words name 2+ open questions, or one on a short line: blocked once (that message); one explained, ids only inside other words: not",
        block(&h1, IDS) && h2.is_empty() && flat(&h3).and_then(|m| m.get("reason").cloned()).as_deref() == Some(IDS) && h4.is_empty() && h5.is_empty() && tt.split('\n').any(|l| l.starts_with("saidnudge\t")),
        &[&h1, &h2, &h3, &h4, &h5, &tt],
    );
    said(t, "要你決定要不要上線 A 版，選好跟我說。");
    let (a1, a2, a3) = (hks(t, ", \"stop_hook_active\": true"), hks(t, ""), hks(t, ""));
    t.env("HC_TERMINAL_ID", "t9");
    t.kit(&["pending", "add", "--no-task", "t", "要你決定：上線 A 版還是 B 版", "--id", "q9", "--keep", "--choice", "A", "--choice", "B"]);
    t.unenv("HC_TERMINAL_ID");
    said(t, "要你決定要不要上線 B 版，在找我的。");
    let a4 = hks(t, "");
    // (#921) the same words from a cell with no way to mark or ask (tools.only without Bash): not blocked
    said(t, "要你決定要不要上線 C 版，選好跟我說。");
    t.env("KIT_ONLY", "Read,Grep,Glob");
    let a6 = hks(t, "");
    t.unenv("KIT_ONLY");
    said(t, "還在等你按 q1");
    let _ = std::fs::remove_file(&tr);
    let a5 = hks(t, "");
    t.check(
        "stopcheck --hook: asks jay (要你決定) with no question of this tab open: blocked once, kit pending add --then; right after a block (stop_hook_active), a question of its own open, no transcript, a cell without Bash (#921): not",
        a1.is_empty() && block(&a2, &format!("是這句：「要你決定要不要上線 A 版，選好跟我說」。{ASK}")) && a3.is_empty() && a4.is_empty() && a5.is_empty() && a6.is_empty(),
        &[&a1, &a2, &a3, &a4, &a5, &a6],
    );
    // ---------- --no-task: not put on the card this tab took (#492 action 458) ----------
    // 12/21: kit link's own question (--no-task) was asked from a cell that had taken #859; closing #859 took it too.
    let c2 = json(t.kit_out(&["task", "new", "這格接的卡", "--json"]).text(), "id");
    t.w(&kc.join("tabs/t9/tab.tsv"), &format!("task\t{c2}\n"));
    t.env("HC_TERMINAL_ID", "t9");
    t.kit(&["pending", "add", "--no-task", "kit 自己的事", "要你按：允許新機器登記", "--id", "nt1", "--keep", "--choice", "好"]);
    t.kit(&["pending", "add", "要你同意：這張卡的事", "--id", "nt2", "--keep", "--choice", "好"]);
    t.unenv("HC_TERMINAL_ID");
    let sj = t.kit_out(&["task", "show", &c2, "--json"]).text().to_string();
    let pf = inp.to_string_lossy().into_owned();
    let dn = t.kit(&["task", "done", &c2, "沒有", "--proof", &pf, "--met"]);
    let left = t.kit_out(&["pending", "--json"]).text().to_string();
    t.check(
        "pending add --no-task from a tab that took a card: not on that card (closing it leaves the question); without --no-task: on it",
        !sj.contains("\"nt1\"") && sj.contains("\"nt2\"") && left.contains("\"nt1\"") && !left.contains("\"nt2\""),
        &[&sj, &dn, &left],
    );
    t.kit(&["pending", "done", "nt1"]);
    t.w(&kc.join("tabs/t9/tab.tsv"), "agent\tops\n");
    // ---------- a question asking for a word (回『可以』) has that word as a button (#253) ----------
    // jay 12/9: 「…回『可以』就做」 showed 做好了／你自己決定, not 可以.
    t.kit(&["pending", "add", "--no-task", "t", "要你同意：重開網站，回『可以』就做", "--id", "rw1", "--keep", "--step", "看說明頁"]);
    t.kit(&["pending", "add", "--no-task", "t", "要你決定：換不換，回「換」就換", "--id", "rw2", "--keep", "--choice", "不換"]);
    t.kit(&["pending", "add", "--no-task", "t", "要你決定：已有那個字，回「好」", "--id", "rw3", "--keep", "--choice", "好", "--choice", "不要"]);
    let rj = t.kit_out(&["pending", "--json"]).text().to_string();
    let p = pend(&rj);
    let ch = |id: &str| p.get(id).map(|(m, _)| strs(m, "choices")).unwrap_or_default();
    t.check(
        "pending add: the word a question asks for (回『可以』) is the first button, 做好了 not added; with --choice it comes first; already there: once",
        ch("rw1") == ["可以"] && ch("rw2") == ["換", "不換"] && ch("rw3") == ["好", "不要"],
        &[&rj],
    );
    waits(t);
}

/// tests/ps/ask-then.ps1: a fake hc that keeps hc doc set's document (on stdin)
fn win(t: &mut Ctx) {
    let fh = t.dir().join("fakehc");
    let kc = t.home().join(".config/agentkit");
    let pd = kc.join("notes/pending");
    // (the runner's exe as hc: hc doc keeps its stdin in $FH/doc)
    crate::fake::place(&t.bin(), "hc", "hc-doc", "").unwrap();
    std::fs::create_dir_all(&fh).unwrap();
    t.env("FH", &fh);
    let r1 = t.kit(&["pending", "add", "--no-task", "t", "要你同意：上線新版", "--id", "q1", "--keep", "--choice", "好", "--then", "新版會在 5 分鐘內上線"]);
    t.kit(&["pending", "add", "--no-task", "t", "要你看：沒寫按了之後", "--id", "q2", "--keep", "--choice", "好"]);
    let o1 = t.kit(&["pending"]);
    let pj = t.kit_out(&["pending", "--json"]).text().to_string();
    let p = pend(&pj);
    let f = |id: &str, k: &str| p.get(id).and_then(|(m, _)| m.get(k).cloned());
    t.check(
        "pending add --then: a TAB then line, 按了之後 in kit pending, then in --json (null without)",
        r1.rc == 0
            && t.read(&pd.join("q1")).contains("\tthen\t新版會在 5 分鐘內上線\n")
            && o1.has("  按了之後：新版會在 5 分鐘內上線")
            && f("q1", "then").as_deref() == Some("新版會在 5 分鐘內上線")
            && f("q2", "then").is_none_or(|v| v == "null"),
        &[&r1, &o1, &pj],
    );
    let dj = t.read(&fh.join("doc"));
    let d = flat(&dj).unwrap_or_default();
    let dg = |k: &str| d.get(k).cloned();
    t.check(
        "pending add: hc doc set notice.kit-ask (id@since, 有 2 件要你做: q1 was asked just before, the question, task, ask)",
        dg("id") == Some(format!("q2@{}", f("q2", "since").unwrap_or_default()))
            && dg("title").as_deref() == Some("有 2 件要你做")
            && dg("body").as_deref() == Some("要你看：沒寫按了之後")
            && dg("task").is_none_or(|v| v == "null")
            && dg("ask").as_deref() == Some("q2"),
        &[&dj, &pj],
    );
    t.w(&kc.join("tabs/t9/tab.tsv"), "agent\tops\n");
    let tr = t.dir().join("tr.jsonl");
    let said = |t: &Ctx, s: &str| t.w(&tr, format!("{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":{}}}]}}}}\n", jstr(s)));
    // (tests/ps ran kit.ps1 here; kit-rs.exe now, its stdin the hook's JSON)
    let hook = |t: &mut Ctx| -> String {
        t.env("HC_TERMINAL_ID", "t9");
        let o = t.kit_in(&format!("{{\"session_id\":\"s\",\"transcript_path\":{}}}", jstr(&tr.to_string_lossy())), &["task", "stopcheck", "--hook"]);
        t.unenv("HC_TERMINAL_ID");
        o.text().to_string()
    };
    said(t, "還在等你：\n1. q1\n2. q2");
    let (h1, h2) = (hook(t), hook(t));
    said(t, "要你決定要不要上線 A 版。");
    let h3 = hook(t);
    said(t, "請在手機『找我的』最上面那題 q1 按『同意』，按了之後新版就會上線，大約五分鐘後可以看。");
    let h4 = hook(t);
    let reason = |h: &str| flat(h).and_then(|m| m.get("reason").cloned()).unwrap_or_default();
    t.check(
        "stopcheck --hook: question names listed: blocked once; asks jay with no question of this tab: blocked once; one explained: not",
        reason(&h1).starts_with("站長看不懂只列題名：") && h2.is_empty() && reason(&h3).starts_with("是這句：「要你決定要不要上線 A 版」。要站長做的事掛成題目") && h4.is_empty(),
        &[&h1, &h2, &h3, &h4],
    );
    waits(t);
}

/// (#839) the Stop hook with other questions open, and what kit status --json says each cell waits for; on every system
fn waits(t: &mut Ctx) {
    let kc = t.home().join(".config/agentkit");
    let pd = kc.join("notes/pending");
    let tr = t.dir().join("tr.jsonl");
    let said = |t: &Ctx, s: &str| t.w(&tr, format!("{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"text\",\"text\":{}}}]}}}}\n", jstr(s)));
    let hook = |t: &mut Ctx| -> String {
        t.env("HC_TERMINAL_ID", "t9");
        let o = t.kit_in(&format!("{{\"session_id\":\"s\",\"transcript_path\":{}}}", jstr(&tr.to_string_lossy())), &["task", "stopcheck", "--hook"]);
        t.unenv("HC_TERMINAL_ID");
        o.text().to_string()
    };
    let reason = |h: &str| flat(h).and_then(|m| m.get("reason").cloned()).unwrap_or_default();
    // (#839) q40 is t9's only question, about something else: it lets no other ask through; one about the same thing does
    t.kit(&["pending", "done", "q9"]);
    t.env("HC_TERMINAL_ID", "t9");
    let q40 = t.kit(&["pending", "add", "要你決定：備份檔案放哪一台", "--id", "q40", "--keep", "--no-task", "測試", "--choice", "這台", "--choice", "家裡"]);
    t.unenv("HC_TERMINAL_ID");
    said(t, "原因找到了。\n\n我先改編輯器支援新版，可以嗎？");
    let (h5, h6) = (hook(t), hook(t));
    said(t, "查完了。\n\n備份檔案放哪一台，要你決定。");
    let h7 = hook(t);
    t.check(
        "stopcheck --hook: asks jay with only a question about something else open: blocked once; its question is about that: not",
        reason(&h5).starts_with("是這句：「我先改編輯器支援新版，可以嗎？」。要站長做的事掛成題目") && h6.is_empty() && h7.is_empty() && t.read(&pd.join("q40")).contains("t9"),
        &[&q40, &h5, &h6, &h7, &t.read(&pd.join("q40"))],
    );
    // (#492) a question another tab put up counts when the message sends jay to 找我的 for that same matter; not for another one
    t.env("HC_TERMINAL_ID", "t7");
    let q41 = t.kit(&["pending", "add", "要你決定：舊相簿要不要搬到新硬碟", "--id", "q41", "--keep", "--no-task", "測試", "--choice", "搬", "--choice", "不搬"]);
    t.unenv("HC_TERMINAL_ID");
    said(t, "查完了。\n\n在等你：舊相簿要不要搬到新硬碟，在「找我的」那題按。");
    let o1 = hook(t);
    said(t, "查完了。\n\n在等你：鍵盤換成哪一種，在「找我的」那題按。");
    let o2 = hook(t);
    // (#1272) the page's name since Kit mod 1.119
    said(t, "查完了。\n\n在等你：舊相簿要不要搬到新硬碟，在「等你」那頁按。");
    let o3 = hook(t);
    said(t, "查完了。\n\n在等你：鍵盤要換成哪一種，在「等你」那頁按。");
    let o4 = hook(t);
    // (#693) its own question (q40) in other words: enough when he is sent to that page, not without; another tab's: not
    said(t, "查完了。\n\n在等你：檔案的備份要放在哪裡，在「等你」那頁按。");
    let o5 = hook(t);
    said(t, "查完了。\n\n在等你：檔案的備份要放在哪裡，跟我說。");
    let o6 = hook(t);
    said(t, "查完了。\n\n在等你：新硬碟買來了，相簿搬不搬，在「等你」那頁按。");
    let o7 = hook(t);
    t.kit(&["pending", "done", "q41"]);
    t.check(
        "stopcheck --hook: he is sent to the page with the questions, one of this tab's there says it in other words: not blocked; not sent there, or another tab's in other words: blocked (#693)",
        o5.is_empty() && !o6.is_empty() && !o7.is_empty(),
        &[&o5, &o6, &o7],
    );
    t.check(
        "stopcheck --hook: sends jay to another tab's question about the same matter: not blocked; to one nobody put up: blocked",
        o1.is_empty() && reason(&o2).contains("要站長做的事掛成題目") && o3.is_empty() && reason(&o4).starts_with("是這句：「在等你：鍵盤要換成哪一種"),
        &[&q41, &o1, &o2, &o3, &o4],
    );
    // (#839) the cards on another machine: each of its questions read (t9's is the second, all on one line)
    let oc = kc.join("office.conf");
    let oc0 = std::fs::read(&oc).ok();
    let sl = t.dir().join("ssh.log");
    crate::fake::place(&t.dir().join("sshbin"), "ssh", "ssh-relay", &sl.to_string_lossy()).expect("fake ssh");
    t.path_first(&[&t.dir().join("sshbin")]);
    t.w(&oc, "machine=far1\ntasks=cards1\ntasks-ssh=kit-home\n");
    t.env("FSOUT", "{\"pending\": [{\"id\": \"card-layout-two\", \"what\": \"要你選：卡片排法\", \"tab\": \"far1/t2\", \"agent\": null}, {\"id\": \"r2\", \"what\": \"要你同意：把照片搬到新硬碟\", \"tab\": \"far1/t9\", \"agent\": null}], \"answered\": []}");
    said(t, "查完了。\n\n照片搬到新硬碟，可以嗎？");
    let f1 = hook(t);
    said(t, "查完了。\n\n卡片排法換成兩欄，可以嗎？");
    let f2 = hook(t);
    // (#492) one hung there, by the name only a cell knows: say what it is, not hang it again
    said(t, "查完了。\n\n照片要不要搬由你決定，題目是剛才那個 card-layout-two 沒有錯。");
    let f3 = hook(t);
    t.unenv("FSOUT");
    t.path_reset();
    match &oc0 {
        Some(b) => std::fs::write(&oc, b).unwrap(),
        None => std::fs::remove_file(&oc).unwrap(),
    }
    t.check(
        "stopcheck --hook, the cards on another machine: its own question is the second there: not blocked; only another tab's about it: blocked once",
        f1.is_empty() && reason(&f2).starts_with("是這句：「卡片排法換成兩欄，可以嗎？」。要站長做的事掛成題目"),
        &[&f1, &f2, &t.read(&sl)],
    );
    t.check("stopcheck --hook: a question hung on the cards' machine named by its id: told to say what it is, not to hang it (#492)", reason(&f3).contains("站長看不懂只列題名"), &[&f3]);
    // (#839) kit status --json's cells: what each cell waits for, jay's question first
    t.w(&kc.join("tabs/t7/tab.tsv"), "agent\tdocs\n");
    t.w(&kc.join("tabs/t8/tab.tsv"), "agent\tcore\n");
    let n = t.kit_out(&["task", "new", "換新版", "--to", "t8", "--json"]);
    let c = json(n.text(), "id");
    t.check("task new --to a cell here by its address: taken by its role in that cell, as its own kit task take (#492)", (json(n.text(), "agents.0"), json(n.text(), "tabs.0")) == ("core".into(), "t8".into()), &[&n]);
    let a1 = t.kit(&["task", "act", &c, "等測試跑完就換上", "--agent", "t8", "--wait", "ci:0123456789abcdef0123456789abcdef01234567"]);
    let a2 = t.kit(&["task", "act", &c, "寫更新說明", "--agent", "t7"]);
    let a3 = t.kit(&["task", "act", &c, "寫備份說明", "--agent", "t9"]);
    let sj = t.kit(&["status", "--json"]);
    let m = flat(&sj.text()).unwrap_or_default();
    let cell = |x: &str| -> (String, String) {
        (1..).map_while(|i| m.get(&format!("cells.{i}.cell")).map(|c| (i, c))).find(|(_, c)| *c == x).map_or(Default::default(), |(i, _)| {
            let g = |k: &str| m.get(&format!("cells.{i}.{k}")).cloned().unwrap_or_default();
            (g("kind"), g("text"))
        })
    };
    let w = |k: &str, x: String| (k.to_string(), x);
    t.check(
        "status --json cells: one line a cell: its question, an action it can do, what its action waits for",
        cell("t9") == w("you", "等你回答：要你決定：備份檔案放哪一台".into())
            && cell("t7") == w("todo", format!("還沒做：寫更新說明（#{c}）"))
            && cell("t8") == w("wait", format!("等 CI 跑完：等測試跑完就換上（#{c}）")),
        &[&n, &a1, &a2, &a3, &format!("{:?}", m.iter().filter(|(k, _)| k.starts_with("cells")).collect::<Vec<_>>())],
    );
}
