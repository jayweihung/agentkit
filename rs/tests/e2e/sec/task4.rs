//! kit task, continued from task3 (tests/sh/task4.sh): split work (分工 meetings), --proof, goal cards and their patrol, pending
//! --default and its prefixes, each action's now, --wait deploy:N, handoff-hook's hc lines, event ci --covers, subagent-hook,
//! sendcheck, act duplicates, say --kind reply.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::{Ctx, Out};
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
    o + "\""
}
/// time.mktime((Y, M, D, h, m, 0, …)): local time, as date reads it
fn mktime(t: &Ctx, s: &str) -> i64 {
    let o = t.run("date", &["-d", s, "+%s"]);
    let o = if o.rc == 0 { o } else { t.run("date", &["-j", "-f", "%Y-%m-%d %H:%M:%S", &format!("{s}:00"), "+%s"]) };
    o.text().trim().parse().unwrap_or(0)
}
/// sq TAB [--json]: kit task stopcheck as TAB with the fake hc, stdout
fn sq(t: &mut Ctx, tab: &str, json: bool) -> String {
    t.hc_on();
    let a: &[&str] = if json { &["task", "stopcheck", "--json"] } else { &["task", "stopcheck"] };
    let o = at_out(t, tab, a);
    t.hc_off();
    o.text().to_string()
}
/// HC_TERMINAL_ID=TAB tk ARGS with the fake hc on PATH (2>&1)
fn at_hc(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    t.hc_on();
    let o = at(t, tab, a);
    t.hc_off();
    o
}
/// kit ARGS 2>&1 >/dev/null: stderr alone, its last new lines off
fn err(t: &Ctx, a: &[&str]) -> (i32, String) {
    let o = t.kit2(a);
    (o.rc, o.err.trim_end_matches('\n').to_string())
}
fn has_line(s: &str, l: &str) -> bool {
    s.lines().any(|x| x == l)
}
/// the fake hc's log, a line a call
fn log(t: &Ctx) -> String {
    t.hc_log().join("\n")
}
/// a line with " TAB [#<no blank> #N] TEXT" (END: TEXT at the line's end)
fn tab_msg(s: &str, tab: &str, n: &str, text: &str, end: bool) -> bool {
    let pre = format!(" {tab} [#");
    let post = format!(" #{n}] {text}");
    s.lines().any(|l| {
        l.match_indices(&pre).any(|(i, _)| {
            let r = &l[i + pre.len()..];
            let k = r.find(' ').unwrap_or(r.len());
            r[k..].starts_with(&post) && (!end || r[k..].len() == post.len())
        })
    })
}
/// the lines of a file whose column 2 is KIND, counted
fn n_kind(p: &Path, kind: &str) -> usize {
    kind_lines(p, kind).len()
}
fn append(p: &Path, b: &[u8]) {
    use std::io::Write;
    std::fs::OpenOptions::new().append(true).create(true).open(p).unwrap().write_all(b).unwrap();
}
/// does it hold A, then B, … in that order
fn in_order(s: &str, parts: &[&str]) -> bool {
    let mut r = s;
    parts.iter().all(|p| match r.find(p) {
        Some(i) => {
            r = &r[i + p.len()..];
            true
        }
        None => false,
    })
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("Linux/Mac only (tests/sh/task4.sh)");
    }
    let x = task_setup(t);
    let td = x.td.clone();
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n"); // (the supervisor's tab)

    // ---------- split work: kit task take (or new) in a channel with other members asks them who does what (a meeting 分工), the channel told; the taker's stopcheck until it closes, the others' until they answer; no one in ten minutes: closed; office report: yesterday's answered / all (kit 0.32.1, api 1.51) ----------
    for n in ["60", "61", "62"] {
        t.w(&x.conf.join(format!("tabs/t{n}/tab.tsv")), format!("agent\tdev{n}\n"));
    }
    let oc = x.conf.join("office.conf");
    append(&oc, b"channel.split.agents=dev60,dev61,dev62\nchannel.solo.agents=dev60\n");
    let split = x.conf.join("notes/channels/split.tsv");
    let f = new_id(t, &["分工卡", "--channel", "split"]);
    x.log_clear();
    let o1 = at_hc(t, "t60", &["task", "take", &f]);
    at_hc(t, "t60", &["task", "take", &f]);
    let (q0, q1, q2) = (sq(t, "t60", true), sq(t, "t61", false), sq(t, "t62", true));
    let lg = log(t);
    let meet: Vec<String> = kind_lines(&x.card(&f), "meet").iter().map(|l| cut(l, &[4, 5, 6])).collect();
    t.check(
        "task new --channel with no tab: no meeting; task take in a channel with others: a meeting 分工 due, opened at the taker's stopcheck with them (not itself), the channel told; taken again: not again; stopcheck: the taker closes it, the others answer (#140)",
        has_line(o1.text(), &format!("這一輪停下來時還沒派人，就在 #split 開分工會議（問 dev61、dev62）；先派好（kit task act {f} \"…\" --agent …）就不開會，只在 #split 說誰做什麼"))
            && count_in(&x.card(&f), "\tsplitdue\t") == 1
            && meet.join("\n") == "t60\t分工\tdev61,dev62"
            && lg.contains(&format!("t61 [#split #{f}] 開會：分工。這張卡：分工卡。請用"))
            && lg.contains(&format!(" t62 [#split #{f}] 開會：分工。"))
            && !lg.contains(" t60 ")
            && cut_file(&split, &[2, 5]) == format!("say\t[#split #{f}] 開工：分工卡。請回自己接哪塊：kit task act {f} \"…\" --agent <你>，或 kit task say {f} --kind reply 回意見")
            && J::parse(&q0).at("left").is(&format!(r#"[{{"id": {f}, "kind": "split", "m": 1, "channel": "split"}}]"#))
            && q1 == format!("#split #{f} 在問分工，回一句：kit task act {f} \"…\" --agent <你> 接一塊，或 kit task say {f} --kind reply '…'")
            && J::parse(&q2).at("left").is(&format!(r#"[{{"id": {f}, "kind": "splitq", "m": 1, "channel": "split"}}]"#)),
        &[&o1, &lg, &q0, &q1, &q2],
    );
    at(t, "t61", &["task", "act", &f, "做前端", "--agent", "dev61"]);
    let (q1, q2) = (sq(t, "t61", false), sq(t, "t62", false));
    at(t, "t60", &["task", "meet", &f, "--close", "dev61 做前端"]);
    let (q0, q2b) = (sq(t, "t60", false), sq(t, "t62", false));
    let sl = cut(&last_line(&split), &[2, 5, 6]);
    t.check(
        "split work: an action of its own answers it; the taker closes it: the channel hears who does what, no one is asked any more",
        !q1.contains("在問分工") && !q2.is_empty() && q0.is_empty() && q2b.is_empty() && sl == "reply\t分工：dev61 做前端\t1",
        &[&q1, &q2, &q0, &q2b, &sl],
    );
    // (#492) a card a tab with no agent opens (Natasha's questions from a script): no split meeting
    let o = at_hc(t, "t69", &["task", "new", "Natasha 問：要不要", "--channel", "split", "--json"]);
    let nb = format!("{}", jp(&o).at("id").n() as i64);
    t.check("task new from a tab with no agent: no split meeting due", count_in(&x.card(&nb), "\tsplitdue\t") == 0 && !o.text().contains("分工"), &[&o]);
    let g = new_id(t, &["沒人理", "--channel", "split"]);
    at(t, "t60", &["task", "take", &g]);
    let h = new_id(t, &["自己一人", "--channel", "solo"]);
    at(t, "t60", &["task", "take", &h]);
    sq(t, "t60", false); // (the taker stops: g's meeting opened)
    shift_times(&x.card(&g), -700);
    let (q2, q0) = (sq(t, "t62", false), sq(t, "t60", true));
    let (gl, sl) = (cut(&last_line(&x.card(&g)), &[2, 5, 6]), cut(&last_line(&split), &[2, 5]));
    t.check(
        "split work: no one answered in ten minutes: closed 沒人回，照原計畫 (any stopcheck), the channel told; a channel with only this agent: no meeting",
        q2.is_empty() && J::parse(&q0).at("left").is("[]") && gl == "meetend\t沒人回，照原計畫\t1" && sl == "reply\t分工：沒人回，照原計畫" && n_kind(&x.card(&h), "meet") == 0,
        &[&q2, &q0, &gl, &sl],
    );
    let go = at_hc(t, "t60", &["task", "take", &g]);
    t.check("split work: a card whose meeting already closed, taken again: no second meeting", !go.has("分工會議") && n_kind(&x.card(&g), "meet") == 1, &[&go]);
    t.kit(&["event", "ci", "abcabc1", "fail", "--note", "沒人等的紅", "--channel", "split"]);
    let ge = card_ids(&td).last().copied().unwrap_or(0).to_string();
    let gk = at_hc(t, "t60", &["task", "take", &ge]);
    let gev = file_lines(&x.card(&ge)).iter().any(|l| l.split('\t').nth(1) == Some("set") && l.ends_with("\tevent"));
    t.check(
        "split work: a card an event opened (a red no one waited for), taken in a channel with others: no meeting (the supervisor decides who)",
        gev && !gk.has("分工會議") && n_kind(&x.card(&ge), "meet") == 0,
        &[&gk],
    );
    let a = new_id(t, &["派工收會", "--channel", "split"]);
    at_hc(t, "t60", &["task", "take", &a]);
    let ao = at(t, "t60", &["task", "act", &a, "做後端", "--agent", "dev62"]);
    let (q0, q2) = (sq(t, "t60", false), sq(t, "t62", false));
    let sl = cut(&last_line(&split), &[2, 5]);
    let qq = format!("{q0}{q2}");
    t.check(
        "split work: the taker hands a piece out (act --agent) before it stops: no meeting, no one asked; at its stop the channel hears who does what (#140)",
        !ao.has("分工會議") && n_kind(&x.card(&a), "meet") == 0 && sl == format!("say\t[#split #{a}] 開工：派工收會。分工：做後端（dev62）") && !qq.contains(&format!("#{a} 先在")) && !qq.contains(&format!("#{a} 在問分工")),
        &[&ao, &sl, &qq],
    );
    tk(t, &["act", &a, "1", "done", "--proof", "測過#1"]); // (its action for dev62 would stay in t62's stopcheck below)
    let b = new_id(t, &["先派了", "--channel", "split"]);
    tk(t, &["act", &b, "修紅的測試", "--agent", "dev61"]);
    let bo = at_hc(t, "t60", &["task", "take", &b]);
    t.check("split work: an action already names who does it (act --agent before take): take opens no meeting", !bo.has("分工會議") && n_kind(&x.card(&b), "meet") == 0, &[&bo]);
    tk(t, &["act", &b, "1", "done", "--proof", "測過#1"]);
    let y = today0() - 43200;
    set_times(&x.card(&f), y);
    set_times(&x.card(&g), y);
    let r1 = t.kit_out(&["office", "report", "--json"]);
    let r2 = t.kit_out(&["office", "report"]);
    t.check(
        "office report: yesterday's split-work meetings, the ones answered / all",
        jp(&r1).at("split").is(r#"{"talked": 1, "all": 2}"#) && has_line(r2.text(), "昨天開工的卡有講分工：1/2"),
        &[&r1, &r2],
    );

    // ---------- --proof on a done; the goal card: kit task goal, stopcheck, patrol goal_overdue (kit 0.32.7, kit api 1.56) ----------
    let q = new_id(t, &["目標卡"]);
    tk(t, &["act", &q, "驗一下"]);
    let l0 = wc_l(&x.card(&q));
    let e1 = tko(t, &["act", &q, "1", "done", "--json"]);
    let e2 = tk(t, &["done", &q, "好", "--proof", " "]);
    let e3 = tk(t, &["act", &q, "x", "--proof", "y"]);
    let l1 = wc_l(&x.card(&q));
    tko(t, &["act", &q, "1", "done", "--proof", "跑了 a，看到 b #1", "--json"]);
    let o2 = show(t, &q);
    let o3 = tk(t, &["show", &q]);
    let ej = jp(&e1);
    let ql = cut(&last_line(&x.card(&q)), &[2, 6, 7]);
    t.check(
        "task act K done, task done: --proof needed (usage, says how; nothing written), kept as the line's 7th column; show: proof",
        e1.rc != 0
            && ej.at("error.code").is_s("usage")
            && ej.at("error.message").s().contains("標做完要附驗證")
            && e2.rc != 0
            && e2.has("標做完要附驗證：--proof \"跑了什麼、看到什麼\"")
            && e3.rc != 0
            && l0 == l1
            && ql == "actdone\t1\t跑了 a，看到 b #1"
            && o2.at("acts.0.proof").is_s("跑了 a，看到 b #1")
            && o2.at("proof").null()
            && o2.at("goal_card").null()
            && has_line(o3.text(), "行動 #1：驗一下（你，做完了，驗證過：跑了 a，看到 b #1）"),
        &[&e1, &e2, &e3, &ql, &o3],
    );
    let o4 = tk(t, &["goal", &q, "--owner", "dev60", "--due", "2026-12-31 09:30", "--when", "全部上線"]);
    let r5 = tk(t, &["goal", &q, "--owner", "dev60", "--due", "2026-02-30 10:00", "--when", "x"]).rc;
    let r6 = tk(t, &["goal", &q, "--owner", "dev60", "--due", "9:30", "--when", "x"]).rc;
    let r7 = tk(t, &["goal", &q, "--due", "10:00", "--when", "x"]).rc;
    let o5 = show(t, &q);
    let o6 = tk(t, &["show", &q]);
    let s1 = at(t, "t60", &["task", "stopcheck"]);
    let s2 = jp(&at_out(t, "t60", &["task", "stopcheck", "--json"]));
    let s3 = at(t, "t61", &["task", "stopcheck"]);
    at(t, "t60", &["task", "act", &q, "等 CI", "--wait", "ci:abcdef12"]);
    let s4 = at(t, "t60", &["task", "stopcheck"]);
    let due = mktime(t, "2026-12-31 09:30") * 1000;
    let goals: Vec<J> = s2.at("left").arr().iter().filter(|l| l.at("kind").is_s("goal")).cloned().collect();
    t.check(
        "task goal: a set goalcard line; show: 目標卡, goal_card {owner, due ms, when}; a bad --due, none: usage; stopcheck: its owner has it, another not; an action of its own waiting: not",
        o4.text() == format!("任務 #{q} 的目標卡：負責 dev60，期限 2026-12-31 09:30，完成條件 全部上線")
            && r5 != 0
            && r6 != 0
            && r7 != 0
            && o5.at("goal_card").is(&format!(r#"{{"owner":"dev60","due":{due},"when":"全部上線"}}"#))
            && has_line(o6.text(), "目標卡：負責 dev60，期限 2026-12-31 09:30，完成條件 全部上線")
            && has_line(s1.text(), &format!("目標卡 #{q} 還沒達成：全部上線（期限 2026-12-31 09:30）"))
            && J::Arr(goals).is(&format!(r#"[{{"id": {q}, "kind": "goal", "text": "全部上線"}}]"#))
            && !s3.has("目標卡")
            && !s4.has("目標卡"),
        &[&o4, &o6, &s1, &s3, &s4],
    );
    // (its own config: nothing before it matters)
    let gc = x.tk.join("goalconf");
    std::fs::create_dir_all(&gc).unwrap();
    t.env("AGENTKIT_CONFIG", &gc);
    let gp = gc.join("notes/pending");
    let gq = new_id(t, &["目標卡"]);
    let gtd = gc.join("notes/tasks");
    append(&gtd.join(format!("{gq}.tsv")), format!("{}\tset\t\t\tdev|1999999999|2033-05-18 11:33|全部上線\tgoalcard\n", now()).as_bytes());
    t.kit(&["pending", "add", "--keep", "--id", "g0", "--task", &gq, "要你同意：別的事"]);
    tk(t, &["new", "別張"]);
    t.kit(&["pending", "add", "--keep", "--id", "g1", "--task", &gq, "要你看：擋住目標的"]);
    let g2 = t.kit(&["pending"]);
    let g3 = jp(&t.kit_out(&["pending", "--json"]));
    let g4 = t.kit(&["pending", "add", "--keep", "--id", "sr1", "--task", &gq, "要你同意：我不能審自己的 PR，等你放行"]);
    let r9 = t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "sr2", "--task", &gq, "驗收：『不能審自己的 PR』不再掛給你", "--choice", "通過", "--choice", "要改"]).rc;
    let dq = new_id(t, &["做完又加"]);
    tk(t, &["done", &dq, "x", "--proof", "#1"]);
    let d1 = tk(t, &["act", &dq, "還有一件"]);
    let d2 = show(t, &dq);
    let dqf = gtd.join(format!("{dq}.tsv"));
    t.check(
        "task act on a card already done: back to doing, said on the card and to the caller (#223)",
        d2.at("state").is_s("doing") && d1.has("改回 doing") && t.read(&dqf).contains("改回 doing"),
        &[&d1],
    );
    let tt = tk(t, &["say", &dq, "--to", "dev1", "--to", "dev2", "兩格一起"]);
    t.check("task say --to twice: one line on the card for both (0.32.40, t1d6; was refused)", tt.rc == 0 && t.read(&dqf).contains("\t兩格一起\tdev1,dev2"), &[&tt]);
    let n0 = now();
    for e in ["queued — 沒有行動在等", "running — 沒有行動在等", "紅 — 沒有行動在等", "綠 → 叫醒 t1（行動 1）"] {
        append(&dqf, format!("{n0}\tnotice\thome/x\t\t事件：ci abc1234 {e}\t\n").as_bytes());
    }
    let f1 = show(t, &dq);
    let f2 = tko(t, &["show", &dq]);
    let sqc = new_id(t, &["誰的事"]);
    tk(t, &["act", &sqc, "等 CI", "--agent", "dev7", "--wait", "ci:abc1234"]);
    let y1 = show(t, &sqc);
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "yq1", "要你同意：試"]);
    tk(t, &["act", &sqc, "1", "--wait", "ask:yq1"]);
    let y2 = show(t, &sqc);
    let sr = new_id(t, &["你的事"]);
    tk(t, &["act", &sr, "你來做"]);
    let y3 = show(t, &sr);
    let yv = format!("{} / {} / {}", y1.at("stuck").s(), y2.at("stuck").s(), y3.at("stuck").s());
    t.check(
        "task show --json stuck_you: an action waiting for CI is not on you; one waiting for your question (kit pending), or one nobody has, is (#240: 等 CI showed as 卡在)",
        y1.at("stuck").s().starts_with("行動 #1 等") && y1.at("stuck_you").f() && y2.at("stuck_you").t() && y3.at("stuck_you").t(),
        &[&yv],
    );
    let b1 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "b152a", "要你做：在 App 按一鍵授權"]);
    let rb2 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "b152b", "要你做：在 App 按一鍵授權", "--step", "開 home/t2 給的連結，按同意"]).rc;
    let rb3 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "b152c", "要你做：開 https://example.com/ok 按同意"]).rc;
    // (#492) a 做好了 button of its own, nothing on how: as 要你做; with a step: posted
    let b4 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "b152d", "讓主機的更新只在週日重開", "--choice", "做好了", "--choice", "先不要"]);
    let rb5 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "b152e", "讓主機的更新只在週日重開", "--choice", "做好了", "--choice", "先不要", "--step", "在主機上點兩下桌面的 week.ps1，跳出管理員視窗按是"]).rc;
    t.check(
        "pending add 要你做, or its own 做好了 button, with no way to do it (no --step, --say, page or link): refused, says how; with a step or a link: posted (#152: 在 App 按一鍵 was a link and a page; #492)",
        b1.rc != 0 && b1.has("要寫怎麼做") && !gp.join("b152a").exists() && rb2 == 0 && rb3 == 0 && b4.rc != 0 && b4.has("要寫怎麼做") && !gp.join("b152d").exists() && rb5 == 0,
        &[&b1, &rb2, &rb3, &b4, &rb5],
    );
    let h1 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "h248a", "要你做：建金鑰", "--step", "開 home 終端機", "--copy", "kit key link", "--step", "瀏覽器按同意", "--step", "60 秒內把那行貼回"]);
    let rh2 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "h248b", "要你做：授權交易測試", "--step", "打開這個網址按同意", "--open", "https://example.test/ok"]).rc;
    let rh3 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "h248c", "要你做：改 BIOS", "--by-hand", "要人在主機前", "--step", "開機按 F2", "--step", "改 C-state", "--step", "存檔重開"]).rc;
    let rh4 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "h248d", "要你同意：推 ci", "--say", "允許 kit push"]).rc;
    t.check(
        "pending add by jay's hands: more than 2 steps, a command for him to paste (--copy, --say), a paste back against the clock: refused, says one link or button / --by-hand; one link: posted; --by-hand: posted (#248)",
        h1.rc != 0 && in_order(h1.text(), &["3 步", "要他貼指令", "要他限時貼回", "--by-hand"]) && rh2 == 0 && rh3 == 0 && rh4 != 0 && gp.join("h248b").exists() && !gp.join("h248a").exists(),
        &[&h1, &rh2, &rh3, &rh4],
    );
    let p1 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "p492a", "簽 agents 檔：要你在 Mac 貼一行 kit sign，好了按做好了", "--choice", "做好了", "--step", "開這個網址", "--open", "https://example.test/ok"]);
    let rp2 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "p492b", "簽 agents 檔：要你在 Mac 貼一行 kit sign", "--choice", "做好了", "--step", "開這個網址", "--open", "https://example.test/ok", "--by-hand", "只有他的指紋"]).rc;
    // (#492 行動 205) --by-hand does not make a command his to paste: a cell on that machine runs it; his password (sudo) or a tab's prompt (hc attach): his
    let p3 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "p492c", "簽 agents 檔", "--by-hand", "金鑰只在他的 Mac", "--step", "在 Mac 貼上這行", "--copy", "scripts/sign.sh && git push"]);
    let rp4 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "p492d", "裝更新", "--by-hand", "rootd 壞了，要他的管理員密碼", "--step", "在 Mac 貼上這行", "--copy", "sudo softwareupdate -i -a"]).rc;
    let rp5 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "p492e", "那格停在提示", "--by-hand", "選哪個只能他", "--step", "貼上這行接到那一格", "--copy", "hc attach t9"]).rc;
    t.check(
        "pending add telling him to paste a line mid-sentence (no --copy, --say or 要你做): refused as 要他貼指令; --by-hand: posted; --by-hand and a --copy a cell could run: refused, says send it to that machine's cell; sudo or hc attach: posted (#492)",
        p1.rc != 0 && p1.has("要他貼指令") && !gp.join("p492a").exists() && rp2 == 0 && gp.join("p492b").exists()
            && p3.rc != 0 && p3.has("派給那台的格") && !gp.join("p492c").exists() && rp4 == 0 && rp5 == 0,
        &[&p1, &rp2, &p3, &rp4, &rp5],
    );
    let dc = new_id(t, &["決定卡"]);
    t.kit(&["task", "say", &dc, "--decision", "後端不再自己叫 Claude，交給頻道的格"]);
    let d1 = t.kit(&["pending", "add", "--task", &dc, "--keep", "--id", "d177a", "要你同意：恢復每日自動日報"]);
    let nd = new_id(t, &["沒決定的卡"]);
    let d2 = t.kit(&["pending", "add", "--task", &nd, "--keep", "--id", "d177b", "要你同意：別的事"]);
    t.check(
        "pending add on a card with decisions: posted, the card's decisions listed under it for the asker to check against; a card without: none (#492)",
        d1.rc == 0
            && has_line(d1.text(), &format!("卡 #{dc} 定了的事（掛題前先對照，衝突就別掛）："))
            && has_line(d1.text(), "  後端不再自己叫 Claude，交給頻道的格")
            && gp.join("d177a").exists()
            && d2.rc == 0
            && !d2.has("定了的事"),
        &[&d1, &d2],
    );
    let n1 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "n433a", "要你做：三台授權", "--step", "同一個連結按三次", "--open", "https://example.test/ok"]);
    let rn2 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "n433b", "要你做：授權", "--step", "打開連結按一次", "--open", "https://example.test/ok"]).rc;
    t.check(
        "pending add: one step saying 按三次 counts as 3 steps, refused; 按一次: posted (#433)",
        n1.rc != 0 && n1.has("3 步") && !gp.join("n433a").exists() && rn2 == 0,
        &[&n1, &rn2],
    );
    let ev = gtd.join("events.tsv");
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "w251a", "要你同意：a"]);
    t.kit(&["pending", "done", "w251a"]);
    let w1 = last_line(&ev);
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "w251b", "要你同意：b"]);
    t.env("KIT_TAB", "t77");
    t.kit(&["pending", "done", "w251b"]);
    t.unenv("KIT_TAB");
    let w2 = last_line(&ev);
    t.check(
        "pending done: the event says who closed it: the tab (KIT_TAB / HC_TERMINAL_ID) and agent, else not in a tab (the panel, the phone, a terminal) (#251)",
        in_order(&w1, &["w251a", "withdrawn", "不是在格子裡收的"]) && in_order(&w2, &["w251b", "withdrawn", "t77"]),
        &[&w1, &w2],
    );
    let cq = new_id(t, &["收卡帶走題"]);
    t.kit(&["pending", "add", "--keep", "--id", "c152a", "--task", &cq, "要你同意：舊題"]);
    t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--keep", "--id", "c152v", "--task", &cq, "驗收：做好了", "--choice", "通過", "--choice", "要改"]);
    append(&gtd.join(format!("{cq}.tsv")), format!("{}\treply\t\t\t帳務也要對好\t\n", now()).as_bytes());
    let s1 = tk(t, &["show", &cq]);
    let d1 = tk(t, &["done", &cq, "x", "--proof", "#1"]);
    let e1 = gp.join("c152a").exists();
    let d2 = tk(t, &["done", &cq, "x", "--proof", "#1 對帳過", "--met", "--keep-ask"]);
    t.check(
        "task done: jay's own 也要 on the card listed, refused without --met (#152: 帳務也要對好 left out of 完成條件); with it: done, its open questions go with it, its 驗收 stays",
        d1.rc != 0 && d1.has("站長在卡上要求過：「帳務也要對好」") && e1 && d2.rc == 0 && d2.has("跟著收了：c152a") && !gp.join("c152a").exists() && gp.join("c152v").exists(),
        &[&d1, &d2],
    );
    let s2 = tk(t, &["show", &cq]);
    t.check(
        "task show: its questions still asked, in their own words (another machine can't read the question's file); one closed: not (#693)",
        s1.has("還沒答的題 c152a：要你同意：舊題\n") && s1.has("還沒答的題 c152v：驗收：做好了\n") && !s2.has("還沒答的題 c152a") && s2.has("還沒答的題 c152v：驗收：做好了\n"),
        &[&s1, &s2],
    );
    // (#693) the files kept with a card, on its text show: the newest of a name, by the name design --page takes
    let pf = new_id(t, &["附檔列名"]);
    let s3 = tk(t, &["show", &pf]);
    for d in ["pa", "pb"] {
        t.w(gtd.join(d).join("說明.md"), format!("{d}\n"));
        tk(t, &["say", &pf, "看這份", "--page", &gtd.join(d).join("說明.md").display().to_string()]);
    }
    let s4 = tk(t, &["show", &pf]);
    let c4 = tk(t, &["design", &pf, "--cat", "--page", "說明.md"]);
    let s4l = s4.text().lines().filter(|l| l.starts_with("附檔（")).collect::<Vec<_>>().join("\n");
    t.check(
        "task show: the files kept with the card, a name once, with the command that reads it from any machine; none: no line (#693)",
        !s3.has("附檔（") && s4l.starts_with(&format!("附檔（哪一台都讀得到：kit task design {pf} --cat --page <檔名>）：說明.md（")) && s4l.matches("說明.md").count() == 1 && c4.has("pb"),
        &[&s3, &s4, &c4],
    );
    let pt = new_id(t, &["證據有 tab"]);
    tk(t, &["act", &pt, "做一做"]);
    let p1 = tk(t, &["act", &pt, "1", "done", "--proof", "#1 甲\t乙\u{202e}丙"]);
    let pl = file_lines(&gtd.join(format!("{pt}.tsv"))).into_iter().filter(|l| l.contains("#1 甲")).collect::<Vec<_>>().join("\n");
    t.check("task act done --proof: a tab or a character not seen in it makes no new field on the card (#693)", p1.rc == 0 && pl.contains("#1 甲 乙?丙"), &[&p1, &pl]);
    let (ca, cb) = (new_id(t, &["收卡留題甲"]), new_id(t, &["收卡留題乙"]));
    t.kit(&["pending", "add", "--keep", "--id", "c377a", "--task", &ca, "要你同意：放行"]);
    t.kit(&["pending", "add", "--keep", "--id", "c377b", "--task", &ca, "要你決定：別的"]);
    tk(t, &["act", &cb, "等放行", "--wait", "ask:c377a"]);
    let d3 = tk(t, &["done", &ca, "x", "--proof", "#1"]);
    t.check(
        "task done: a question another open card's action waits for (--wait ask:K) stays, said; the rest go (#377 action 49: #152's close took allow-agentkit-library from #377)",
        d3.rc == 0 && d3.has(&format!("別張卡還在等的題留著：c377a（#{cb} 在等）")) && d3.has("跟著收了：c377b") && gp.join("c377a").exists() && !gp.join("c377b").exists(),
        &[&d3],
    );
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "a152a", "要你同意：甲"]);
    t.env("KIT_TAB", "t77");
    let a1 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "a152b", "要你同意：乙", "--choice", "可以"]);
    let a2 = t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "a152c", "要你同意：丙", "--choice", "可以"]);
    t.unenv("KIT_TAB");
    t.check(
        "pending add: only the one added said, not the tab's other questions (0.32.40, t1d6: looked like an error; the same thing twice: --replaces)",
        a1.text() == "記下了：a152b（等到了跑 kit pending done a152b）" && a2.text() == "記下了：a152c（等到了跑 kit pending done a152c）",
        &[&a1, &a2],
    );
    let evs: Vec<&str> = f1.at("thread").arr().iter().map(|e| e.at("text").s()).filter(|s| s.starts_with("事件：ci abc1234")).collect();
    let evj = evs.join("|");
    t.check(
        "task show: event notices of one CI run (事件：ci <sha> …): queued and running told again later go, its results (紅, 綠) stay (#171)",
        evs == ["事件：ci abc1234 紅 — 沒有行動在等", "事件：ci abc1234 綠 → 叫醒 t1（行動 1）"] && f2.lines().filter(|l| l.contains("事件：ci abc1234")).count() == 2,
        &[&evj, &f2],
    );
    let bl: Vec<J> = g3.at("pending").arr().iter().filter(|p| p.at("id").is_s("g1")).map(|p| p.at("blocking").clone()).collect();
    t.check(
        "pending on a goal card: under 卡住上線 with 擋住目標：#N <title>, blocking true in --json; one asking jay because a cell can't review its own PR: refused, says to have another cell open it; an acceptance ask (驗收…) that only names it: posted (#224)",
        has_line(g2.text(), &format!("  擋住目標：#{gq} 目標卡"))
            && g2.lines().any(|l| l.starts_with("【卡住上線】"))
            && J::Arr(bl).is("[true]")
            && g4.rc != 0
            && !gp.join("sr1").exists()
            && g4.has("請別格開同一支 PR")
            && r9 == 0
            && gp.join("sr2").exists(),
        &[&g2, &g4, &r9],
    );
    t.env("AGENTKIT_CONFIG", &x.conf);
    tk(t, &["goal", &q, "--owner", "dev60", "--due", "2026-01-02 03:04", "--when", "全部上線"]);
    let p1 = t.kit_out(&["office", "patrol", "--json"]);
    t.kit(&["office", "patrol", "--nudge"]);
    t.kit(&["office", "patrol", "--nudge"]);
    let n1 = file_lines(&x.card(&q)).iter().filter(|l| l.contains("\treply\t") && l.ends_with("巡邏：目標卡過了期限還沒達成（負責 dev60），現在卡在哪？\tboss")).count();
    tk(t, &["done", &q, "早點訂目標", "--proof", "show 看到全部上線 #1", "--all"]);
    let o7 = tk(t, &["show", &q]);
    let p2 = t.kit_out(&["office", "patrol", "--json"]);
    let s5 = at(t, "t60", &["task", "stopcheck"]);
    let since = mktime(t, "2026-01-02 03:04") * 1000;
    let gov: Vec<J> = jp(&p1).at("stuck").arr().iter().filter(|s| s.at("why").is_s("goal_overdue")).cloned().collect();
    t.check(
        "office patrol: a goal card past its due, not done: goal_overdue (since: its due); --nudge: to the supervisor, once a period; done (--proof kept): neither",
        J::Arr(gov).is(&format!(r#"[{{"id": {q}, "why": "goal_overdue", "since": {since}, "text": "全部上線", "nudged": 0, "escalated": false}}]"#))
            && n1 == 1
            && has_line(o7.text(), "驗證過：show 看到全部上線 #1")
            && !p2.has("goal_overdue")
            && !s5.has("目標卡"),
        &[&p1, &n1, &o7, &s5],
    );
    let gt = new_id(t, &["等時間的目標"]);
    tk(t, &["goal", &gt, "--owner", "dev60", "--due", "2026-01-02 03:04", "--when", "全部上線"]);
    let a1 = tk(t, &["act", &gt, "到時候再看一次", "--agent", "dev60", "--wait", "time:2099-01-02 03:04"]);
    let p3 = t.kit_out(&["office", "patrol", "--json"]);
    tk(t, &["act", &gt, "還能做的", "--agent", "dev60"]);
    let p4 = t.kit_out(&["office", "patrol", "--json"]);
    let over = |j: J| j.at("stuck").arr().iter().filter(|s| s.at("why").is_s("goal_overdue")).count();
    tk(t, &["done", &gt, "x", "--proof", "#1", "--all"]);
    t.check(
        "office patrol: a goal card past its due whose open actions all wait for a time to come: not goal_overdue; one that waits for nothing: is (#492)",
        a1.rc == 0 && over(jp(&p3)) == 0 && over(jp(&p4)) == 1,
        &[&a1, &p3, &p4],
    );

    // ---------- --proof evidence: a commit (its CI here: red, still running; one green: enough), #N, a URL or machine:/path (form only), a file here (it has to be there), another machine's (home ~/x); short of it: refused, said on stderr, counted (#79) ----------
    let v = new_id(t, &["證據"]);
    for i in 1..=28 {
        tk(t, &["act", &v, &format!("a{i}")]);
    }
    append(&td.join("events.tsv"), b"1\tci\tabc1234def0\tfail\tx\t\t\n2\tci\t5e51a0fc0f\tok\tx\t\t\n3\tci\t77aa001beef\trunning\tx\t\t\n4\tci\tc0ffee1aa\tfail\tx\t\t\n5\tci\tc0ffee1aa\trunning\tx\t\t\n6\tscratch\td00d1e5aa\tok\tx\t\t\n7\tci\td00d1e5aa\trunning\tx\t\t\n");
    t.w(&x.tk.join("shot.png"), "");
    let tkd = x.tk.display().to_string();
    let pv = |t: &mut Ctx, k: &str, p: &str| err(t, &["task", "act", &v, k, "done", "--proof", p]);
    let (q1, v1) = pv(t, "1", "測過");
    let (_, v2) = pv(t, "2", "跑了 abc1234 綠");
    let (_, v3) = pv(t, "3", "看 77aa001 全過");
    let (_, v4) = pv(t, "4", &format!("截圖 {tkd}/nope.png"));
    let (_, v5) = pv(t, "5", "打 /exit 接回");
    let mut gs = String::new();
    gs += &pv(t, "6", "abc1234 紅是偶發，重跑 qt-app@5e51a0f 綠").1;
    gs += &pv(t, "7", &format!("截圖（{tkd}/shot.png）")).1;
    gs += &pv(t, "8", "owner/repo#12 合併").1;
    gs += &pv(t, "9", "看 https://x.example/y").1;
    gs += &pv(t, "10", "日誌 home:/var/log/ci/1.log").1;
    gs += &pv(t, "11", "截圖 C:/Users/x/a.png").1;
    tk(t, &["act", &v, "12", "--agent", "far9/t9"]);
    t.env("KIT_TAB", "far9/t9");
    gs += &pv(t, "12", "截圖 /far/x/a.png").1;
    t.unenv("KIT_TAB");
    let e0 = tk(t, &["act", &v, "13", "done", "--proof", " "]);
    // (#79) CI now (a rerun after red: running), only the commit it says is green (a scratch run's green counts); a sha256, a
    // sha all digits, <machine>：/path, a file attached to the card (--shot, --page): evidence
    let (_, v14) = pv(t, "14", "c0ffee1 重跑綠了");
    let mut g79 = String::new();
    g79 += &pv(t, "15", "d00d1e5 試跑全綠").1;
    g79 += &pv(t, "16", "t1h 給過 abc1234，讀了 77aa001").1;
    g79 += &pv(t, "17", "裝好：home：/usr/local/bin/nope-79").1;
    g79 += &pv(t, "18", "對過 sha256 d379fe51bbfb80b6560db99a59e84c650482062a96ea3001ea19ac79df21c324").1;
    g79 += &pv(t, "19", "Kit 1.106（8560169）已推").1;
    t.w(&x.tk.join("order-pick.gif"), "GIF89a-79");
    t.w(&x.tk.join("design-79.html"), "x");
    tk(t, &["say", &v, "圖", "--shot", &x.tk.join("order-pick.gif").display().to_string()]);
    tk(t, &["say", &v, "設計稿", "--page", &x.tk.join("design-79.html").display().to_string()]);
    g79 += &pv(t, "20", "看了 order-pick 對").1;
    g79 += &pv(t, "21", "照 design-79.html 改好").1;
    let (_, v22) = pv(t, "22", "照設計稿改好");
    // (#79) a path right after a machine kit knows (tabs/.far's): that machine's file, not looked for here; another word: looked for
    t.w(&x.conf.join("tabs/.far"), "home/t2\tci79\trun\n");
    let mut gfar = String::new();
    gfar += &pv(t, "23", "裝好 home ~/nope-79/a").1;
    gfar += &pv(t, "24", "放上 home 的 ~/nope-79/b").1;
    gfar += &pv(t, "25", "換好（home /usr/local/bin/nope-79）").1;
    gfar += &pv(t, "26", "寫在 home:~/nope-79/c").1;
    let (q27, v27) = pv(t, "27", "裝好 nowhere ~/nope-79/a");
    let _ = std::fs::remove_file(x.conf.join("tabs/.far"));
    let n1 = n_kind(&x.card(&v), "actdone");
    // (#79 action 31) with a #N (or a sha, machine:/path) there too, a path not here is not refused
    let (q28, v28) = pv(t, "28", "照 #12 裝好 nowhere ~/nope-79/d");
    t.check("task act K done --proof (#79): a #N there too, a path not here: done, nothing said", q28 == 0 && v28.is_empty(), &[&v28]);
    let p1 = "kit: 只寫一句話不算驗證：";
    t.check(
        "task act K done --proof: one sentence, a red or running commit, a file not there: refused (says what counts), not done; a green commit, repo@sha, a file there, owner/repo#N, a URL, machine:/path, C:/path, another machine's file: nothing said; empty: usage",
        q1 != 0
            && v1.starts_with(p1)
            && v1[p1.len()..].contains("commit")
            && v2.contains("abc1234 CI 是紅的")
            && v3.contains("77aa001 CI 還在跑（等它：--wait ci:77aa001）")
            && v4.contains(&format!("檔案找不到：{tkd}/nope.png"))
            && v5.contains("只寫一句話不算驗證")
            && gs.is_empty()
            && e0.rc != 0
            && n1 == 18,
        &[&v1, &v2, &v3, &v4, &v5, &gs, &e0, &n1],
    );
    t.check(
        "task act K done --proof (#79): home ~/x, home 的 ~/x, home /x, home:~/x (home a machine kit knows): another machine's file, not looked for here; nowhere ~/x: looked for, refused",
        gfar.is_empty() && q27 != 0 && v27.contains("檔案找不到：") && v27.contains("nope-79/a"),
        &[&gfar, &v27],
    );
    t.check(
        "task act K done --proof (#79): CI as it is now (red, then a rerun: running), only the shas a clause says are green (綠, 全過, green; scratch's green too); a sha256, a sha all digits, home：/path (fullwidth colon), a --shot's or --page's name on the card: nothing said; a sentence: refused",
        v14.contains("c0ffee1 CI 還在跑") && !v14.contains("紅") && g79.is_empty() && v22.contains("只寫一句話不算驗證"),
        &[&v14, &g79, &v22],
    );
    let pw: Vec<String> = file_lines(&td.join("proof-warn.tsv")).into_iter().filter(|l| l.split('\t').nth(1) == Some(v.as_str())).collect();
    let pwj = pw.join("\n");
    t.check(
        "task act K done --proof short of evidence: each refusal counted in tasks/proof-warn.tsv (time, card, tab, what, the proof; #79)",
        pw.len() == 8 && pw.iter().any(|l| l.split('\t').nth(4) == Some("測過") && l.contains("只寫一句話不算驗證")),
        &[&pwj],
    );
    // KIT_AUTODONE (kit's own marks): let through, still counted as autodone (t1h on 55f90d1)
    t.env("KIT_AUTODONE", "1");
    let ad = t.kit(&["task", "act", &v, "1", "done", "--proof", "測過"]);
    t.unenv("KIT_AUTODONE");
    let pa: Vec<String> = file_lines(&td.join("proof-warn.tsv")).into_iter().filter(|l| l.split('\t').nth(1) == Some(v.as_str())).collect();
    t.check(
        "task act K done --proof short of evidence, KIT_AUTODONE=1: let through, still a line in proof-warn.tsv, its what autodone：…",
        ad.rc == 0 && pa.len() == 9 && pa.last().is_some_and(|l| l.split('\t').nth(3).is_some_and(|w| w.starts_with("autodone：") && w.contains("只寫一句話不算驗證")) && l.ends_with("\t測過")),
        &[&ad, &pa.join("\n")],
    );

    // ---------- kit pending add --default C [--after 24h]: no one answers by then, kit answers it (from auto); patrol and stopcheck --hook look (kit 0.32.11, kit api 1.57) ----------
    let pd2 = x.conf.join("notes/pending");
    let d0 = t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--no-task", "t", "驗收 A", "--id", "dfa", "--keep", "--choice", "通過", "--choice", "要改", "--default", "通過", "--after", "2m"]).rc;
    let y1 = t.kit(&["pending", "add", "--no-task", "t", "x", "--id", "dfx", "--keep", "--choice", "a", "--default", "b"]).rc;
    let y2 = t.kit(&["pending", "add", "--no-task", "t", "x", "--id", "dfx", "--keep", "--after", "2h"]).rc;
    let y3 = t.kit(&["pending", "add", "--no-task", "t", "x", "--id", "dfx", "--keep", "--choice", "a", "--default", "a", "--sign"]).rc;
    let y4 = t.kit(&["pending", "add", "--no-task", "t", "x", "--id", "dfx", "--keep", "--choice", "a", "--default", "a", "--after", "3d"]).rc;
    let dj = jp(&t.kit_out(&["pending", "--json"]));
    let dl = t.kit(&["pending"]);
    let dfa = pd2.join("dfa");
    let s: Vec<String> = t.read(&dfa).split('\n').map(|l| if l.starts_with("\tauto\t") { "\tauto\t1000".to_string() } else { l.to_string() }).collect();
    t.w(&dfa, s.join("\n"));
    t.kit_in("{}\n", &["task", "stopcheck", "--hook"]);
    let xa = dj.at("pending").find_s("id", "dfa");
    let left = xa.at("auto_at").n() - now() as f64 * 1000.0;
    let dlog = last_line(&x.conf.join("decisions.log"));
    let dc: Vec<&str> = dlog.split('\t').collect();
    t.check(
        "pending add --default: the choice and its time kept, listed, in --json (default, auto_at ms); a default not a choice, --after alone, --sign, 3d: usage; its time come: stopcheck --hook answers it from auto (decisions.log), the item gone",
        d0 == 0
            && y1 != 0
            && y2 != 0
            && y3 != 0
            && y4 != 0
            && !pd2.join("dfx").exists()
            && xa.at("default").is_s("通過")
            && left > 0.0
            && left <= 121000.0
            && dl.has("沒人按就照「通過」")
            && !dfa.exists()
            && dc.get(1) == Some(&"dfa")
            && dc.get(3) == Some(&"通過")
            && dc.get(9) == Some(&"auto"),
        &[&dl, &dlog],
    );
    // only jay himself answers these prefixes (home/t2, #95): real- key- secret- dbw- del- money- sec- need --sign
    let s1 = t.kit(&["pending", "add", "--no-task", "t", "換真券商", "--id", "real-broker", "--keep"]);
    let z2 = t.kit(&["pending", "add", "--no-task", "t", "換真券商", "--id", "real-broker2", "--keep", "--sign", "--choice", "同意"]).rc;
    let z3 = t.kit(&["pending", "add", "--no-task", "t", "一般的", "--id", "realistic", "--keep"]).rc;
    // (#945: refused on a Mac with rootd for the word sudo, as if he were to type his password)
    let z4 = t.kit(&["pending", "add", "--no-task", "t", "放寬權限：多一條免密碼 sudo", "--id", "root-home-x1", "--keep", "--sign", "--choice", "執行", "--choice", "不要"]);
    t.check("pending add --sign: a question whose words say sudo is kept, on a Mac with rootd too", z4.rc == 0 && pd2.join("root-home-x1").exists(), &[&z4]);
    t.check(
        "pending add: a real-/key-/…- id without --sign: usage (what the prefixes are); with --sign: kept; realistic (no dash): kept",
        s1.rc != 0 && s1.has("real- 開頭的題目要站長本人答：加 --sign") && !pd2.join("real-broker").exists() && z2 == 0 && pd2.join("real-broker2").exists() && z3 == 0,
        &[&s1, &z2, &z3],
    );

    // ---------- each action now (state, who, since, wait, next, last) and the card's stuck (kit 0.32.12, kit api 1.58; #93) ----------
    let z = new_id(t, &["現在"]);
    tk(t, &["act", &z, "一", "--agent", "qa"]);
    tk(t, &["act", &z, "二", "--agent", "dev", "--after", "1"]);
    tk(t, &["act", &z, "三", "--agent", "ops", "--wait", "ci:abd9e01", "--eta", "40"]);
    tk(t, &["act", &z, "四", "--agent", "far9/t9"]);
    t.env("KIT_TAB", "far9/t9");
    tk(t, &["say", &z, "四在做"]);
    t.unenv("KIT_TAB");
    let n0 = show(t, &z);
    tk(t, &["act", &z, "1", "done", "--proof", "#1 測"]);
    let n1 = show(t, &z);
    let a = n0.at("acts");
    let st: Vec<&str> = a.arr().iter().map(|x| x.at("now.state").s()).collect();
    let (sa, sb) = (n0.at("stuck").s().to_string(), n1.at("stuck").s().to_string());
    t.check(
        "task show --json: acts[].now (idle, waiting on an action before it or its --wait with next, doing once its owner said something), stuck: its first action not moving; done: stuck moves on",
        st == ["idle", "waiting", "waiting", "doing"]
            && a.at("1.now.wait").is_s("after:#1")
            && a.at("2.now.wait").is_s("ci:abd9e01")
            && a.at("2.now.next").py_eq(a.at("2.wait.eta"))
            && a.at("3.now.who").is_s("far9/t9")
            && a.at("3.now.last.text").is_s("四在做")
            && a.at("0.now.last").null()
            && sa.starts_with("行動 #1 還沒動（qa，")
            && n1.at("acts.0.now.state").is_s("done")
            && n1.at("acts.1.now.state").is_s("idle")
            && sb.starts_with("行動 #2 還沒動（dev，"),
        &[&sa, &sb],
    );
    tk(t, &["act", &z, "五", "--agent", "qa2"]);
    t.env("TASK_ACTIDLE", "0");
    let pj = t.kit_out(&["office", "patrol", "--json"]);
    t.unenv("TASK_ACTIDLE");
    let zn: f64 = z.parse().unwrap();
    let pjj = jp(&pj);
    let txt: Vec<&str> = pjj.at("stuck").arr().iter().filter(|s| s.at("id").is_n(zn) && s.at("why").is_s("act")).map(|s| s.at("text").s()).collect::<Vec<_>>();
    let ok = txt == ["五"];
    t.check(
        "office patrol: an action given and not moved for 30 min (TASK_ACTIDLE): act, 行動 #k 派了還沒動, to whose it is; one after others not done: not this one",
        ok,
        &[&pj],
    );
    // (#300) its --wait came and its owner said nothing since: 還沒動 from then, the patrol tells it; a word from it after: doing
    let mz = new_id(t, &["等到了沒動"]);
    tk(t, &["act", &mz, "等 CI 後做", "--agent", "qa", "--wait", "ci:abd9e02"]);
    t.kit(&["event", "ci", "abd9e02", "ok"]);
    let m0 = show(t, &mz);
    let mzn: f64 = mz.parse().unwrap();
    let mst = |p: &Out| jp(p).at("stuck").arr().iter().filter(|s| s.at("id").is_n(mzn) && s.at("why").is_s("act")).map(|s| s.at("text").s().to_string()).collect::<Vec<_>>();
    t.env("TASK_ACTIDLE", "0");
    let p0 = t.kit_out(&["office", "patrol", "--json"]);
    t.env("KIT_TAB", "qa");
    tk(t, &["say", &mz, "收到，在做"]);
    t.unenv("KIT_TAB");
    let p1 = t.kit_out(&["office", "patrol", "--json"]);
    t.unenv("TASK_ACTIDLE");
    let m1 = show(t, &mz);
    t.check(
        "an action whose --wait came, its owner silent since: idle (還沒動) and the patrol's act; once it says something: doing, not told",
        m0.at("acts.0.now.state").is_s("idle")
            && m0.at("stuck").s().starts_with("行動 #1 還沒動（qa，")
            && mst(&p0) == ["等 CI 後做"]
            && m1.at("acts.0.now.state").is_s("doing")
            && mst(&p1).is_empty(),
        &[&p0, &p1],
    );

    // ---------- --wait deploy:N: woken by kit event pr N deployed only, not by its CI or merge (qt-app #50 #134) ----------
    let dp = new_id(t, &["上線後驗"]);
    tk(t, &["act", &dp, "合併後", "--agent", "dev", "--wait", "pr:4401"]);
    tk(t, &["act", &dp, "上線後", "--agent", "dev", "--wait", "deploy:4401"]);
    t.kit(&["event", "pr", "4401", "merged"]);
    let m1 = n_kind(&x.card(&dp), "met");
    t.kit(&["event", "pr", "4401", "deployed", "--note", "批次 #9"]);
    let dpt = t.read(&x.card(&dp));
    t.check(
        "--wait deploy:N: pr merged wakes pr:N, not deploy:N; pr deployed wakes deploy:N (with the note), no second notice on the card",
        m1 == 1 && dpt.lines().any(|l| l.contains("\tmet\t") && l.ends_with("\t批次 #9\t2|deployed")) && !dpt.contains("沒有行動在等"),
        &[&m1, &dpt],
    );

    // ---------- an agent's word on a card no one took: to the tab that opened it (else the supervisor), not to no one (t18, #105) ----------
    let nq = format!("{}", jp(&at_out(t, "t8", &["task", "new", "沒人接的", "--json"])).at("id").n() as i64);
    x.log_clear();
    at_hc(t, "t7", &["task", "say", &nq, "這張誰接？"]);
    let n1 = log(t);
    x.log_clear();
    at_hc(t, "t8", &["task", "say", &nq, "我自己記一下"]);
    let n2 = log(t);
    x.log_clear();
    t.check(
        "task say on a card no one took: to the tab that opened it; its own word: not to itself",
        tab_msg(&n1, "t8", &nq, "這張誰接？", false) && !n2.contains(" t8 "),
        &[&n1, &n2],
    );

    // ---------- task done while an action is not done (another tab's waiting for an event, its own, one not waiting): refused, nothing would wake it; --all closes (qt-app #87, #152) ----------
    let dz = new_id(t, &["還在等上線"]);
    at(t, "t7", &["task", "take", &dz]);
    tk(t, &["act", &dz, "上線後驗", "--agent", "qa", "--wait", "pr:77"]);
    tk(t, &["act", &dz, "自己的", "--agent", "dev", "--wait", "pr:78"]);
    tk(t, &["act", &dz, "沒在等的", "--agent", "qa"]);
    let z1 = at(t, "t7", &["task", "done", &dz, "好", "--proof", "測過 #1"]);
    at(t, "t8", &["task", "act", &dz, "1", "done", "--proof", "驗過 #1"]);
    let z3 = at(t, "t7", &["task", "done", &dz, "好", "--proof", "測過 #1"]);
    let z4 = at(t, "t7", &["task", "done", &dz, "好", "--proof", "測過 #1", "--all"]);
    t.check(
        "task done: any action not done (another tab's waiting, its own, one not waiting): refused (which, who, what it waits for), not done; one done: the rest still; --all: closed, the rest said",
        z1.rc != 0
            && z1.has(&format!("任務 #{dz} 還有沒做完的行動：#1 上線後驗（qa，等 pr:77）、#2 自己的（dev，等 pr:78）、#3 沒在等的（qa）。先標做完"))
            && z3.rc != 0
            && z3.has("還有沒做完的行動：#2 自己的（dev，等 pr:78）、#3 沒在等的（qa）。")
            && z3.has("加 --all 一起關")
            && z4.rc == 0
            && n_kind(&x.card(&dz), "done") == 1
            && has_line(z4.text(), "沒做完的行動跟著關了（不會再叫醒、不會再列）：#2 自己的（dev，等 pr:78）、#3 沒在等的（qa）"),
        &[&z1, &z3, &z4],
    );

    // ---------- one card for one thing: adding past TASK_ACTMANY open actions reminds to open a new card (#90) ----------
    let yc = new_id(t, &["大雜燴"]);
    for i in 1..=2 {
        tk(t, &["act", &yc, &format!("事 {i}")]);
    }
    t.env("TASK_ACTMANY", "2");
    let (_, w2) = err(t, &["task", "act", &yc, "事 3"]);
    let (_, w4) = err(t, &["task", "act", &yc, "事 3b"]);
    t.env("TASK_ACTMANY", "1000");
    tk(t, &["act", &yc, "1", "done", "--proof", "x: #1"]);
    tk(t, &["act", &yc, "4", "done", "--proof", "x: #1"]);
    t.env("TASK_ACTMANY", "3");
    let (_, w3) = err(t, &["task", "act", &yc, "事 4"]);
    // (#377) down under it and past it again the same day: not said again
    t.env("TASK_ACTMANY", "1000");
    tk(t, &["act", &yc, "2", "done", "--proof", "x: #1"]);
    t.env("TASK_ACTMANY", "2");
    let (_, w5) = err(t, &["task", "act", &yc, "事 5"]);
    t.env("TASK_ACTMANY", "1000");
    t.check(
        "task act: more open actions than TASK_ACTMANY: reminded once to open a new card; a done one not counted; past it again the same day: once a day",
        w2.contains("已有 3 個沒做完的行動；跟這張卡不同的事，請 kit task new") && w4.is_empty() && w3.is_empty() && w5.is_empty(),
        &[&w2, &w3, &w4, &w5],
    );

    // a question kept with --task answered: the card's takers and the ones with an action on it hear the answer and where it was given, not only the one who asked (home/t2, #95)
    let pc = new_id(t, &["答了要知道"]);
    tk(t, &["act", &pc, "等答案再合", "--agent", "qa"]);
    let pch = show(t, &pc).at("channel").s().to_string();
    at(t, "t7", &["pending", "add", "--keep", "--id", "pc1", "--task", &pc, "要你確認：紙上帳本", "--choice", "可以"]);
    x.log_clear();
    t.hc_on();
    t.kit(&["pending", "answer", "pc1", "可以", "--from", "desktop"]);
    t.hc_off();
    let lg = log(t);
    t.check(
        "pending answer with --task: the one with an action on the card hears it (the answer, desktop, the question), keyed; the one who asked: as before",
        lg.contains(&format!(" t8 [#{pch} #{pc}] 站長答了 pc1：「可以」（在 desktop 答的；題目：要你確認：紙上帳本）")) && lg.contains(&format!("key task:{pc}:answer:pc1 t8")) && lg.contains("t7 [你的回答] 要你確認：紙上帳本：可以"),
        &[&lg],
    );
    // (#693) a crowded card (more than 8 with something on it): its first tab only
    let pm = new_id(t, &["很多格"]);
    at(t, "t7", &["task", "take", &pm]);
    let f = td.join(format!("{pm}.tsv"));
    let many: String = (20..29).map(|i| format!("1700000000\tact\tdev\tt7\t第 {i} 件\t|far/t{i}\n")).collect();
    t.w(&f, format!("{}{many}1700000000\tact\tdev\tt7\t給八\t|t8\n", t.read(&f)));
    at(t, "t3", &["pending", "add", "--keep", "--id", "pc9", "--task", &pm, "要你確認：很多格的卡", "--choice", "可以"]);
    x.log_clear();
    t.hc_on();
    t.kit(&["pending", "answer", "pc9", "可以", "--from", "desktop"]);
    t.hc_off();
    let lm = log(t);
    let to: Vec<&str> = lm.lines().filter(|l| l.contains("站長答了 pc9")).map(|l| l.split(" [#").next().unwrap_or("").rsplit(' ').next().unwrap_or("")).collect();
    t.check("pending answer: a crowded card: only its first tab hears the answer besides who asked (#693)", to == ["t7"], &[&lm, &t.read(&f)]);
    // (#1149) he is typing in the asker's terminal: hc send --now waits longer than his phone does: queued instead, the answer done
    // with; ended before it was sent: the patrol sends it, once
    at(t, "t7", &["pending", "add", "--keep", "--id", "ty1", "--no-task", "測", "要你決定：打字中", "--choice", "可以"]);
    x.log_clear();
    let fh = t.task_dir().join("fakehc");
    t.w(&fh.join("tiers"), " --now");
    t.w(&fh.join("typing"), "");
    t.env("KIT_NOW_SEC", "1");
    t.hc_on();
    let t0 = std::time::Instant::now();
    let ty = t.kit(&["pending", "answer", "ty1", "可以", "--from", "phone"]);
    let took = t0.elapsed().as_secs();
    let pd = x.conf.join("notes/pending");
    let answered = !pd.join("ty1").exists();
    let lg = log(t);
    let _ = std::fs::remove_file(fh.join("typing"));
    // taken back while it is still queued there: dropped from the queue before the word that it does not count
    let tu = t.kit(&["pending", "undo", "ty1", "--from", "phone"]);
    let lgu = log(t);
    let (uq, un) = (lgu.find("unqueue t7 --key answer:ty1"), lgu.find("[收回回答] 要你決定：打字中"));
    t.check("pending undo: the answer still queued for its asker is dropped first", tu.rc == 0 && uq.is_some() && un.is_some() && uq < un, &[&tu, &lgu]);
    let _ = std::fs::remove_file(fh.join("tiers"));
    x.log_clear();
    let left = pd.join(".tell-ty2");
    t.w(&left, "");
    let dl = x.conf.join("decisions.log");
    let at_ = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let row = format!("{}{at_}\tty2\t要你決定：斷掉的\t可以\th\tt7\tdev\t-\t\tphone\tt7\n", t.read(&dl));
    t.w(&dl, row);
    t.kit(&["office", "patrol"]);
    let early = log(t).contains("斷掉的");
    let ago = std::time::SystemTime::now() - std::time::Duration::from_secs(120);
    std::fs::File::options().write(true).open(&left).unwrap().set_modified(ago).unwrap();
    t.kit(&["office", "patrol"]);
    t.kit(&["office", "patrol"]);
    let lg2 = log(t);
    t.hc_off();
    t.env("KIT_NOW_SEC", "");
    t.check(
        "pending answer while he types in the asker's terminal: queued there, not waited for, nothing left half answered; one never sent: the patrol sends it once",
        ty.rc == 0 && took < 15 && lg.contains("send --queue --key answer:ty1 t7 [你的回答] 要你決定：打字中：可以") && !pd.join(".tell-ty1").exists() && !pd.join(".taking-ty1").exists() && answered
            && !early && lg2.matches("[你的回答] 要你決定：斷掉的：可以").count() == 1 && !left.exists(),
        &[&ty, &format!("{took}"), &lg, &lg2],
    );
    // (#1012) no one pressed, or kit's own check did: not said to be 站長's
    x.log_clear();
    for (id, from, w) in [("pc2", "auto", "可以"), ("pc3", "check", "做好了")] {
        if from == "auto" {
            at(t, "t7", &["pending", "add", "--keep", "--id", id, "--task", &pc, "要你確認：模擬帳本", "--choice", "可以", "--default", "可以"]);
        } else {
            at(t, "t7", &["pending", "add", "--keep", "--id", id, "--task", &pc, "要你做：開模擬帳本", "--step", "打開它", "--check", "exit 0"]);
        }
        let f = x.conf.join("notes/pending").join(id);
        let l: Vec<String> = t.read(&f).split('\n').map(|l| if l.starts_with("\tauto\t") { "\tauto\t1000".into() } else { l.to_string() }).collect();
        t.w(&f, l.join("\n"));
        t.hc_on();
        t.kit(&["pending", "answer", id, w, "--from", from]);
        t.hc_off();
    }
    let lg = log(t);
    t.check(
        "pending answer with --task, from auto or check: the card's others told no one pressed, or kit checked it",
        lg.contains(&format!(" t8 [#{pch} #{pc}] 沒人按，時間到照預設答 pc2：「可以」（題目：要你確認：模擬帳本）")) && lg.contains(&format!(" t8 [#{pch} #{pc}] kit 檢查過了 pc3：「做好了」（題目：要你做：開模擬帳本）")) && !lg.contains("站長答了"),
        &[&lg],
    );

    // (#1012) check said of a question with none: whoever ran it; of one whose check does not pass: refused, it stays; taken back
    // from auto or check: whoever ran it too
    at(t, "t7", &["pending", "add", "--keep", "--id", "ck1", "--no-task", "測", "要你決定：甲", "--choice", "可以", "--choice", "不要"]);
    at(t, "t7", &["pending", "add", "--keep", "--id", "ck2", "--no-task", "測", "要你做：乙", "--step", "開", "--check", "echo 沒開; exit 1"]);
    let c1 = t.kit_out(&["pending", "answer", "ck1", "可以", "--from", "check", "--json"]);
    let c2 = t.kit(&["pending", "answer", "ck2", "做好了", "--from", "check"]);
    let there = x.conf.join("notes/pending/ck2").is_file();
    let c3 = t.kit_out(&["pending", "undo", "ck1", "--from", "auto", "--json"]);
    t.kit(&["pending", "answer", "ck1", "可以"]);
    let c4 = t.kit_out(&["pending", "undo", "ck1", "--from", "check", "--json"]);
    for id in ["ck1", "ck2"] {
        t.kit(&["pending", "done", id]);
    }
    t.check(
        "pending answer --from check: a question with no --check: terminal; one whose check does not pass: refused, still asked; undo --from auto or check: terminal (#1012)",
        jp(&c1).at("from").is_s("terminal") && c2.rc == 1 && c2.has("還沒好：沒開") && there && jp(&c3).at("from").is_s("terminal") && jp(&c4).at("from").is_s("terminal"),
        &[&c1, &c2, &there.to_string(), &c3, &c4],
    );

    // ---------- <this machine>/<tab> is that tab here (#152: an action for <this machine>/<tab> was "unreachable"); a done card's channel post: no one's to answer ----------
    append(&oc, b"machine=store\n"); // (this machine, as hc elsewhere names it)
    let ad = new_id(t, &["本機位址"]);
    tk(t, &["act", &ad, "給本機", "--agent", "store/t8"]);
    tk(t, &["act", &ad, "給別台", "--agent", "far1/t5"]);
    let acts: Vec<String> = kind_lines(&x.card(&ad), "act").iter().map(|l| cut(l, &[6])).collect();
    let acts = acts.join("\n");
    t.check("act --agent <this machine>/<tab>: kept as the tab here; another machine's: as written", acts == "|t8\n|far1/t5", &[&acts]);
    let ocs: String = t.read(&oc).lines().filter(|l| *l != "machine=store").map(|l| format!("{l}\n")).collect();
    t.w(&oc, ocs);
    let cd1 = new_id(t, &["做完的"]);
    let cd2 = new_id(t, &["還沒做完"]);
    tk(t, &["done", &cd1, "好", "--proof", "測過 #1"]);
    t.w(&x.conf.join("notes/channels/oldch.tsv"), format!("1000\tsay\tboss\tt4\t[#oldch #{cd1}] 開工：做完的，誰接？\t\n1001\tsay\tboss\tt4\t[#oldch #{cd2}] 開工：還沒做完，誰接？\t\n"));
    let pj = t.kit_out(&["office", "patrol", "--json"]);
    let c: Vec<J> = jp(&pj).at("stuck").arr().iter().filter(|x| x.at("why").is_s("channel") && x.at("channel").is_s("oldch")).map(|x| x.at("msg").clone()).collect();
    t.check("patrol: a channel post of a card done: not stuck; of one not done: stuck", J::Arr(c).is("[2]"), &[&pj]);

    // ---------- an hc message naming a card, as the tab that got it reads it: kept on that card from who sent it (#152: decisions crossed in hc) ----------
    let hn = new_id(t, &["誰寫"]);
    let hch = show(t, &hn).at("channel").s().to_string();
    let hook = |t: &mut Ctx, prompt: &str| {
        let i = format!("{{\"session_id\": \"s\", \"prompt\": {}}}", json_str(prompt));
        t.hc_on();
        t.env("HC_TERMINAL_ID", "t8");
        t.kit_in(&i, &["handoff-hook"]);
        t.unenv("HC_TERMINAL_ID");
        t.hc_off();
    };
    let hnf = x.card(&hn);
    hook(t, &format!("<hc from=\"t7\">[#{hch} #{hn}] 定案：t8 寫\n第二行</hc>\n<hc from=\"t9\">沒有卡的</hc>"));
    x.log_clear();
    for _ in 0..10 {
        if n_kind(&hnf, "hc") > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    let sh = tko(t, &["show", &hn]);
    let want = format!("\thc\tqa\tt8\t[#{hch} #{hn}] 定案：t8 寫 第二行\tt7");
    let lg = log(t);
    t.check(
        "handoff-hook: an hc message naming a card kept there (hc line: the tab that got it, from whom), one line; one with no card: not; sent to no one; show: from → to",
        n_kind(&hnf, "hc") == 1 && file_lines(&hnf).iter().any(|l| l.ends_with(&want)) && lg.is_empty() && sh.lines().any(|l| l.ends_with(&format!(" t7 → t8（hc）：[#{hch} #{hn}] 定案：t8 寫 第二行"))),
        &[&lg, &sh],
    );
    // (#152) an hc message longer than kept (1400 bytes), the cut inside a Chinese character: kept whole characters only; a card line an
    // older kit cut in two: show --json still strict UTF-8
    let mut m = format!("[#{hch} #{hn}] ");
    m += &"x".repeat((1400 - m.len() - 1) % 3);
    m += &"中".repeat(500);
    hook(t, &format!("<hc from=\"t7\">{m}</hc>"));
    x.log_clear();
    for _ in 0..10 {
        if n_kind(&hnf, "hc") == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    std::thread::sleep(std::time::Duration::from_millis(500));
    append(&hnf, &[format!("{}\treply\tqa\tt8\t舊的 kit 切壞的：home-ci ", now()).as_bytes(), b"\xe4\xb8\t\n"].concat());
    let o = t.kit2(&["task", "show", &hn, "--json"]);
    // (strict: its bytes, not the lossy text, through iconv)
    let kr = t.kit_rs().to_string_lossy().into_owned();
    let strict = t.run("sh", &["-c", "\"$0\" task show \"$1\" --json 2>/dev/null | iconv -f UTF-8 -t UTF-8 >/dev/null && echo strict", &kr, &hn]).text() == "strict";
    let j = J::parse(&o.out);
    let last_hc = j.at("thread").arr().iter().filter(|e| e.at("kind").is_s("hc")).last().map(|e| e.at("text").s().to_string()).unwrap_or_default();
    let u8ok = strict && last_hc.len() <= 1400 && last_hc.contains('中');
    let raw = std::fs::read(&hnf).unwrap_or_default();
    let lines_ok = raw.split(|&b| b == b'\n').filter(|l| l.windows(4).any(|w| w == b"\thc\t")).all(|l| std::str::from_utf8(l).is_ok());
    t.check(
        "(#152) an hc message cut at 1400 bytes inside a character: whole characters kept on the card; a line an older kit cut in two: show --json strict UTF-8 all the same",
        u8ok && lines_ok,
        &[&o, &last_hc],
    );
    // (not left for the checks below)
    let keep: Vec<&[u8]> = raw.split(|&b| b == b'\n').filter(|l| !l.windows("舊的 kit 切壞的".len()).any(|w| w == "舊的 kit 切壞的".as_bytes()) && !l.windows(9).any(|w| w == "中中中".as_bytes())).collect();
    let mut nb = keep.join(&b'\n');
    if !nb.is_empty() && !nb.ends_with(b"\n") {
        nb.push(b'\n');
    }
    std::fs::write(&hnf, nb).unwrap();

    // ---------- CI tested older commits in a newer run: kit event ci --covers; a sub-agent done: kit subagent-hook (SubagentStop); hc send with no card: [無卡] (kit 0.32.14, #152) ----------
    for n in ["61", "62", "63"] {
        t.w(&x.conf.join(format!("tabs/t{n}/tab.tsv")), format!("agent\tdev{n}\n"));
    }
    let cv = new_id(t, &["併進別輪"]);
    tk(t, &["act", &cv, "舊的綠了就合", "--agent", "dev61", "--wait", "ci:c0c0aaa1"]);
    tk(t, &["act", &cv, "新的綠了就發", "--agent", "dev61", "--wait", "ci:c0c0bbb2"]);
    tk(t, &["act", &cv, "沒併進的", "--agent", "dev61", "--wait", "ci:c0c0ccc3"]);
    x.log_clear();
    t.hc_on();
    let o1 = t.kit_out(&["event", "ci", "c0c0bbb2", "ok", "--covers", "C0C0AAA1,c0c0bbb2", "--json"]);
    t.hc_off();
    let o2 = t.kit(&["event", "pr", "7", "ok", "--covers", "c0c0aaa1"]);
    let o3 = t.kit(&["event", "ci", "c0c0bbb2", "ok", "--covers", "c0c0aaa1 x"]);
    let mut ks = jp(&o1).at("matched").ids("k");
    ks.sort();
    let lg = log(t);
    t.check(
        "event ci --covers: who waits for an older sha tested in this run is woken too, by this run's result (one message, each action once); one not covered still waits; --covers only for ci, shas only (usage)",
        ks == [1, 2] && n_kind(&x.card(&cv), "met") == 2 && lg.contains("等的事到了：ci c0c0bbb 綠（一起測了 c0c0aaa、c0c0bbb）") && lg.lines().filter(|l| l.contains("等的事到了")).count() == 1 && o2.rc != 0 && o2.has("只給 ci") && o3.rc != 0 && o3.has("covers"),
        &[&o1, &lg, &o2, &o3],
    );
    let sa = new_id(t, &["等子 agent"]);
    tk(t, &["act", &sa, "子 agent 做完就整合", "--agent", "dev61", "--wait", "on:subagent-a018f326452274b7e"]);
    let evf = td.join("events.tsv");
    let n0 = wc_l(&evf);
    let o1 = t.kit_in(r#"{"session_id":"s","hook_event_name":"SubagentStop","agent_id":"zz9","agent_type":"Explore"}"#, &["subagent-hook"]);
    let n1 = wc_l(&evf);
    x.log_clear();
    t.hc_on();
    let o2 = t.kit_in(r#"{"session_id":"s","hook_event_name":"SubagentStop","stop_hook_active":false,"agent_id":"A018F326452274B7E","agent_type":"general-purpose","last_assistant_message":"\"agent_id\": \"x\""}"#, &["subagent-hook"]);
    t.hc_off();
    let lg = log(t);
    t.check(
        "subagent-hook (SubagentStop): kit event on subagent-<agent_id, lowercase> done: the action waiting for it woken; prints nothing; no one waits: not even kept",
        o1.text().is_empty() && o2.text().is_empty() && n0 == n1 && n_kind(&x.card(&sa), "met") > 0 && lg.contains("等的事到了：on subagent-a018f326452274b7e done（general-purpose）"),
        &[&o1, &o2, &n0, &n1, &lg],
    );
    // from another machine (its hook can't see the cards here) a sub-agent no action waits for: the others on the card not woken
    let sq = new_id(t, &["子 agent 沒人等"]);
    at(t, "t62", &["task", "take", &sq]);
    at(t, "t61", &["task", "take", &sq]);
    let n0 = wc_l(&x.card(&sq));
    x.log_clear();
    t.hc_on();
    let o1 = at(t, "t61", &["event", "on", "subagent-b0b0", "done", "--task", &sq, "--note", "general-purpose"]);
    t.hc_off();
    let lg = log(t);
    let n1 = wc_l(&x.card(&sq));
    let kept = t.read(&evf).contains("\ton\tsubagent-b0b0\tdone\t");
    t.check(
        "event on subagent-… no action waits for: kept for a --wait that comes later; nothing on the card, no one woken",
        o1.rc == 0 && kept && n0 == n1 && lg.is_empty(),
        &[&o1, &n0, &n1, &lg],
    );
    let nk = new_id(t, &["一張就好"]);
    at(t, "t66", &["task", "take", &nk]);
    let nkc = show(t, &nk).at("channel").s().to_string();
    let s2c = |t: &mut Ctx, tab: &str, cmd: &str, flag: &str| {
        let i = format!("{{\"tool_name\":\"Bash\",\"tool_input\":{{\"command\":{}}}}}", json_str(cmd));
        t.env("HC_TERMINAL_ID", tab);
        let o = t.kit2_in(i.as_bytes(), &["task", "sendcheck", flag]);
        t.unenv("HC_TERMINAL_ID");
        o.out.trim_end_matches('\n').to_string()
    };
    let s1 = s2c(t, "t66", &format!("hc send t2 \"[#{nkc}] 收到\""), "--hook");
    let s2 = s2c(t, "t66", "hc send t2 \"[無卡] 午餐\"", "--hook");
    let s3 = s2c(t, "t66", "hc send t2 \"[無卡] 午餐\"", "--deny");
    let s4 = s2c(t, "t67", "hc send t2 \"[無卡] 午餐\"", "--hook");
    let s5 = s2c(t, "t66", "hc send t2 \"午餐\"", "--hook");
    let s6 = s2c(t, "t67", "hc send t2 \"午餐\"", "--hook");
    t.check(
        "task sendcheck: one card, [#channel] only: let through, no card number put in; [無卡] at the start: let through (--hook, --deny, a tab with no card); without: the card put in; no card: told about [無卡]",
        s1.is_empty()
            && s2.is_empty()
            && s3.is_empty()
            && s4.is_empty()
            && J::parse(&s5).at("hookSpecificOutput.updatedInput.command").s().contains(&format!("[#{nkc} #{nk}] 午餐"))
            && J::parse(&s6).at("hookSpecificOutput.permissionDecisionReason").s().contains("[無卡]"),
        &[&s1, &s2, &s3, &s4, &s5, &s6],
    );

    // ---------- act: the same words open on the card: reminded, added still; act N K words: usage; a reply goes to who spoke last too; done --all (#152 actions 14-17) ----------
    let du = new_id(t, &["重複的行動"]);
    at(t, "t7", &["task", "act", &du, "修 parser，加測試"]);
    let (_, w1) = err(t, &["task", "act", &du, "修 parser 加測試。"]);
    let (_, w2) = err(t, &["task", "act", &du, "修 parser 加測試 2"]);
    at(t, "t7", &["task", "act", &du, "1", "done", "--proof", "測過 #1"]);
    at(t, "t7", &["task", "act", &du, "2", "done", "--proof", "測過 #1"]);
    let (_, w3) = err(t, &["task", "act", &du, "修 parser 加測試"]);
    let duf = x.card(&du);
    t.check(
        "act: the same words (spaces, punctuation aside) open on the card: reminded which and whose, added still; other digits, done ones: not",
        has_line(&w1, &format!("kit: 提醒：任務 #{du} 的行動 #1 已經有了（dev 的），一樣的事不用再開；還是記下了")) && w2.is_empty() && w3.is_empty() && n_kind(&duf, "act") == 4,
        &[&w1, &w2, &w3],
    );
    // (#377 A) wording alike: the open one listed
    let lk = new_id(t, &["相像的行動"]);
    at(t, "t7", &["task", "act", &lk, "kit task show 摺疊做完的行動"]);
    let (_, w4) = err(t, &["task", "act", &lk, "kit task show 要摺疊做完的行動"]);
    t.check(
        "act: wording alike an open action (#377 A): 提醒 lists it, the drop to run; added still",
        has_line(&w4, &format!("kit: 提醒：任務 #{lk} 有字面相像、還沒做完的行動：#1「kit task show 摺疊做完的行動」；是同一件事就收掉新的這項（kit task act {lk} 2 drop --why \"跟 #1 重複\"）；還是記下了")),
        &[&w4],
    );
    let n0 = wc_l(&duf);
    let e1 = tk(t, &["act", &du, "4", "補一句"]);
    let r2 = tk(t, &["act", &du, "9", "個檔案要改"]).rc;
    let dl = cut(&last_line(&duf), &[2, 5]);
    t.check(
        "act N K words (K an action there): usage, says the right use, nothing written; digits not an action there: the words of a new one",
        e1.rc != 0 && in_order(e1.text(), &[&format!("行動 #4 已經有了：kit task act {du} 4 後面只能接 done --proof"), "整句加引號"]) && dl == "act\t9 個檔案要改" && r2 == 0 && wc_l(&duf) == n0 + 1,
        &[&e1, &dl],
    );
    // (#377 action 12) K --text: the words of an open action changed: whose it is told, the old ones on the card
    let rt = new_id(t, &["改字"]);
    tk(t, &["act", &rt, "審 aaaa1111", "--agent", "dev"]);
    tk(t, &["act", &rt, "第二項"]);
    tk(t, &["act", &rt, "2", "done", "--proof", "測過#1"]);
    // (an hc with tiers: one it may be at, told now; one that waits for something, queued)
    let tiers = t.task_dir().join("fakehc/tiers");
    t.w(&tiers, " --now");
    tk(t, &["act", &rt, "等的事", "--agent", "dev", "--wait", "time:2030-01-01T10:00"]);
    x.log_clear();
    let r1 = at_hc(t, "t8", &["task", "act", &rt, "1", "--text", "審 bbbb2222"]);
    let r3 = at_hc(t, "t8", &["task", "act", &rt, "3", "--text", "等的事改了"]);
    let _ = std::fs::remove_file(&tiers);
    let (rl, rtf) = (log(t), x.card(&rt));
    let sh = tk(t, &["show", &rt, "--act", "1"]);
    let sj = tk(t, &["show", &rt, "--json"]);
    let nr = wc_l(&rtf);
    let bad: Vec<bool> = [["2", "做完的"], ["9", "沒有這項"], ["1", "審 bbbb2222"], ["1", "123"]].iter().map(|b| tk(t, &["act", &rt, b[0], "--text", b[1]]).rc != 0).collect();
    t.check(
        "act K --text: the action reads with its new words (show, --json), whose it is told, the old ones a line of the card; not a done one, one not there, the same words, only digits",
        r1.rc == 0
            && rl.contains(&format!("#{rt}] 行動 #1 改了文字，照新的做：審 bbbb2222"))
            && rl.lines().any(|l| l.contains("--now") && l.contains("改了文字，照新的做：審 bbbb2222"))
            && r3.rc == 0
            && rl.lines().any(|l| l.contains("--queue") && l.contains("改了文字，照新的做：等的事改了"))
            && sh.text().contains("審 bbbb2222")
            && !sh.text().lines().any(|l| l.starts_with("行動 #1") && l.contains("aaaa1111"))
            && sj.text().contains("\"text\": \"審 bbbb2222\"")
            && std::fs::read_to_string(&rtf).unwrap_or_default().contains("行動 #1 改了文字，原本是：審 aaaa1111")
            && bad.iter().all(|b| *b)
            && wc_l(&rtf) == nr,
        &[&r1, &rl, &sh, &format!("{bad:?}")],
    );
    let tw = t.read(&x.card(&rt));
    let same = tk(t, &["act", &rt, "1", "--text", "審 bbbb2222", "--wait", "on:both"]);
    let kept = t.read(&x.card(&rt)) == tw;
    tk(t, &["act", &rt, "又一項"]);
    let both = tk(t, &["act", &rt, "4", "--text", "又一項，改過", "--wait", "on:both", "--json"]);
    let bs = tk(t, &["show", &rt, "--act", "4"]);
    t.check(
        "act K --text with --wait: both taken, one --json; the words it has already: refused, neither changed (#693)",
        same.rc != 0 && same.has("跟現在一樣") && kept && both.rc == 0 && both.text().lines().filter(|l| l.starts_with("{\"id\"")).count() == 1 && bs.has("又一項，改過") && bs.has("on:both"),
        &[&same, &both, &bs],
    );
    let tw = t.read(&x.card(&rt));
    let two = tk(t, &["act", &rt, "4", "--text", "給別人做的", "--agent", "dev"]);
    t.check("act K --text with --agent: refused, neither changed (#693)", two.rc != 0 && two.has("--text 不能跟 --agent") && t.read(&x.card(&rt)) == tw, &[&two]);
    // (#363) a new action for another cell: it is told now, unless the action waits for something; a name with no tab is said
    let rn = new_id(t, &["派事"]);
    x.log_clear();
    let g1 = at_hc(t, "t8", &["task", "act", &rn, "做這個", "--agent", "dev"]);
    let gl = log(t);
    x.log_clear();
    let g2 = at_hc(t, "t8", &["task", "act", &rn, "之後做", "--agent", "dev", "--after", "1"]);
    let g3 = at_hc(t, "t8", &["task", "act", &rn, "綠了做", "--agent", "dev", "--wait", "ci:abd9e02"]);
    let g4 = at_hc(t, "t8", &["task", "act", &rn, "自己做"]);
    let gl2 = log(t);
    let g5 = at_hc(t, "t8", &["task", "say", &rn, "看一下", "--to", "nobody363"]);
    t.check(
        "act --agent another cell: told at once, the answer says to which tab; waiting (--after, --wait) or one's own: not; say --to a name with no tab says so",
        g1.text().contains("（送給 ")
            && gl.contains(&format!("#{rn}] 行動 #1 派給你了：做這個"))
            && [&g2, &g3, &g4].iter().all(|g| g.rc == 0 && !g.text().contains("送給"))
            && !gl2.contains("派給你了")
            && (g5.rc != 0 || g5.text().contains("沒送到 nobody363")),
        &[&g1, &gl, &g2, &g3, &g4, &gl2, &g5],
    );
    // (#492) 「要審…」 with --wait review: a review asked (as 「審…」), the wait dropped, told now; 「給過後…」 waiting for it: not
    let rv = new_id(t, &["審事"]);
    x.log_clear();
    let r6 = at_hc(t, "t8", &["task", "act", &rv, "要審 abcdef0123 這版", "--agent", "dev", "--wait", "review:abcdef0123456789abcdef0123456789abcdef01"]);
    let r7 = at_hc(t, "t8", &["task", "act", &rv, "給過後裝", "--agent", "dev", "--wait", "review:1234567890123456789012345678901234567890"]);
    let rl6 = log(t);
    t.check(
        "act --agent another cell 「要審…」 --wait review: told at once; 「給過後裝」 --wait review: waits",
        r6.text().contains("（送給 ") && rl6.contains("派給你了：要審 abcdef0123 這版") && r7.rc == 0 && !r7.text().contains("送給") && !rl6.contains("給過後裝"),
        &[&r6, &r7, &rl6],
    );
    // (#297 action 111) hc does not take it for a tab that is there (a root cell): an action for that cell, once
    let no = t.task_dir().join("fakehc/refuse");
    let _ = std::fs::write(&no, "");
    let w0 = at_hc(t, "t8", &["task", "say", &rn, "裝好了", "--to", "home/t2", "--kind", "fyi"]);
    let w1 = at_hc(t, "t8", &["task", "say", &rn, "幫我看紀錄", "--to", "home/t2"]);
    let w2 = at_hc(t, "t8", &["task", "say", &rn, "再一句", "--to", "home/t2"]);
    let _ = std::fs::remove_file(&no);
    let wc = tk(t, &["show", &rn]);
    t.check(
        "say --to a cell hc does not take it for: an action of that cell with the words, one only; a fyi: none",
        !w0.text().contains("改記成它的行動") && w1.text().contains("改記成它的行動 #5") && !w2.text().contains("改記成它的行動") && wc.text().contains("幫我看紀錄（home/t2") && n_kind(&x.card(&rn), "act") == 5,
        &[&w0, &w1, &w2, &wc],
    );
    // (#693) at work on that card already (its own action there): an action with the words all the same, nothing else would tell
    // it; a cell the approvers' list names server-root: 「不收訊息」, not 「沒送到」, given an action or told
    let ro = new_id(t, &["它正在做的卡"]);
    at_hc(t, "t8", &["task", "act", &ro, "裝這支", "--agent", "home/t2"]);
    let _ = std::fs::write(&no, "");
    let pq = new_id(t, &["巡邏問的卡"]);
    let v0 = at_hc(t, "t8", &["task", "say", &pq, "巡邏：行動 #1 派了還沒動，現在卡在哪？", "--to", "home/t2"]);
    t.check(
        "say --to a cell hc does not take it for: the patrol's question is not an action of that cell (#1265)",
        v0.text().contains("沒送到 home/t2") && !v0.text().contains("改記成它的行動") && n_kind(&x.card(&pq), "act") == 0,
        &[&v0],
    );
    let v1 = at_hc(t, "t8", &["task", "say", &ro, "先不要跑", "--to", "home/t2"]);
    let (cf, rl) = (x.conf.join("office.conf"), x.conf.join("roles693"));
    let was = t.read(&cf);
    t.w(&rl, "home/t2 server-root herdr\n");
    t.w(&cf, format!("{was}\napprovers={}\n", rl.display()));
    let v2 = at_hc(t, "t8", &["task", "say", &ro, "再一句", "--to", "home/t2", "--kind", "fyi"]);
    let v3 = at_hc(t, "t8", &["task", "act", &ro, "要 root：再裝一支", "--agent", "home/t2"]);
    t.w(&cf, was);
    let _ = std::fs::remove_file(&no);
    t.check(
        "say --to a cell hc does not take it for, at work on that card: still an action with the words; a root cell: 不收訊息, not 沒送到 (#693)",
        v1.text().contains("改記成它的行動 #2") && v1.text().contains("沒送到 home/t2")
            && v2.text().contains(&format!("home/t2 不收訊息（話已經記在任務 #{ro} 了）")) && !v2.text().contains("沒送到")
            && v3.text().contains(&format!("home/t2 不收訊息：記在任務 #{ro} 了，約一分鐘內它會看到這項")) && !v3.text().contains("沒送到"),
        &[&v1, &v2, &v3],
    );
    // (#377 action 46) a notice is kept, never sent: --to with it says so
    let nt = at_hc(t, "t8", &["task", "say", &rn, "只是記一下", "--to", "dev", "--kind", "notice"]);
    let nj = at_hc(t, "t8", &["task", "say", &rn, "只是記一下二", "--to", "dev", "--kind", "notice", "--json"]);
    t.check(
        "say --to with --kind notice: says it was only kept on the card, sent false",
        nt.text().contains("（只記在卡上，沒有送給 dev；要送用 --kind fyi）") && nj.text().contains("\"sent\": false"),
        &[&nt, &nj],
    );
    // (#152 action 77) given on a second after it was done (two cells at once): done all the same, the card can be closed
    let rg = new_id(t, &["做完又改派"]);
    at_hc(t, "t8", &["task", "act", &rg, "一件事"]);
    at_hc(t, "t8", &["task", "act", &rg, "1", "done", "--proof", "看過 #1"]);
    let gf = x.card(&rg);
    let _ = std::fs::write(&gf, std::fs::read_to_string(&gf).unwrap_or_default() + "1800000000\tgive\t\tt8\t改派\t1|dev\n");
    let gd = at_hc(t, "t8", &["task", "done", &rg, "沒事", "--proof", "看過 #1"]);
    t.check("task done: an action given on after it was done is done, the card closes", gd.rc == 0 && n_kind(&gf, "give") == 1, &[&gd]);
    // (#377 action 6) a second version sent for review: the review given for the first goes to it
    let ra = new_id(t, &["再送審"]);
    let (v1, v2, v3) = ("a1".repeat(20), "b2".repeat(20), "c3".repeat(20));
    at_hc(t, "t8", &["task", "act", &ra, "改好送審"]);
    at_hc(t, "t8", &["task", "act", &ra, &format!("審 {v1}（a1a1a1a）：看看"), "--agent", "dev"]);
    at_hc(t, "t8", &["task", "act", &ra, "1", "--wait", &format!("review:{v1}")]);
    let s2 = at_hc(t, "t8", &["task", "act", &ra, "1", "--wait", &format!("review:{v2}")]);
    let o2 = tk(t, &["show", &ra, "--act", "2"]);
    tk(t, &["act", &ra, "2", "done", "--proof", "要改 b2b2b2b"]);
    let s3 = at_hc(t, "t8", &["task", "act", &ra, "1", "--wait", &format!("review:{v3}")]);
    let o3 = tk(t, &["show", &ra, "--act", "3"]);
    let s4 = at_hc(t, "t8", &["task", "act", &ra, "1", "--wait", &format!("review:{v3}")]);
    let raf = x.card(&ra);
    t.check(
        "act K --wait review:NEW after review:OLD: the open review of OLD has NEW in its words; a done one: a new one to the same cell; the same sha again: nothing",
        s2.text().contains("dev 的審查也換成這個 sha 了（行動 #2）")
            && o2.text().contains(&format!("審 {v2}（b2b2b2b）：看看"))
            && s3.text().contains("dev 的審查也換成這個 sha 了（行動 #3）")
            && o3.text().contains(&format!("審 {v3}（c3c3c3c）：看看（dev"))
            && !s4.text().contains("也換成")
            && n_kind(&raf, "act") == 3
            && n_kind(&raf, "retext") == 1,
        &[&s2, &o2, &s3, &o3, &s4],
    );
    // waited for by 7 letters, named in full: the whole sha changes, no old tail; OLD given 給過: NEW is something else
    let rb = new_id(t, &["再送審二"]);
    at_hc(t, "t8", &["task", "act", &rb, "改好送審"]);
    at_hc(t, "t8", &["task", "act", &rb, &format!("審 {v1}：看看"), "--agent", "dev"]);
    // (#150-31: kit takes only the whole sha now; a wait on 7 letters is a card an older kit wrote)
    append(&x.card(&rb), format!("{}\twait\t\tt8\treview:{}\t1|\n", now(), &v1[..7]).as_bytes());
    at_hc(t, "t8", &["task", "act", &rb, "1", "--wait", &format!("review:{v2}")]);
    let b2 = tk(t, &["show", &rb, "--act", "2"]);
    let be = t.kit(&["event", "review", &v2, "ok"]);
    let b3 = at_hc(t, "t8", &["task", "act", &rb, "1", "--wait", &format!("review:{v3}")]);
    let rbf = x.card(&rb);
    t.check(
        "act K --wait review:NEW: a review waited for by 7 letters has its full sha changed whole; after 給過 no review is given for NEW",
        b2.text().contains(&format!("審 {v2}：看看")) && b3.rc == 0 && !b3.text().contains("也換成") && n_kind(&rbf, "act") == 2 && n_kind(&rbf, "retext") == 1,
        &[&b2, &be, &b3, &rbf],
    );
    let rq = new_id(t, &["誰問的"]);
    at(t, "t7", &["task", "take", &rq]);
    at(t, "t8", &["task", "say", &rq, "這要怎麼做？"]);
    x.log_clear();
    at_hc(t, "t7", &["task", "say", &rq, "--kind", "reply", "照 A 做"]);
    let q1 = log(t);
    tk(t, &["say", &rq, "站長也問"]);
    x.log_clear();
    at_hc(t, "t7", &["task", "say", &rq, "--kind", "reply", "好"]);
    let q2 = log(t);
    t.check(
        "say --kind reply: to the tab that spoke last on the card too (not only the taker); the last one you (no tab): no one more",
        tab_msg(&q1, "t8", &rq, "照 A 做", true) && q1.lines().filter(|l| l.starts_with("send ")).count() == 1 && !q2.lines().any(|l| l.starts_with("send ")),
        &[&q1, &q2],
    );
}
