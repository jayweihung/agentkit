//! HC_PEER (#297): kit run by another machine's core (hc exec sets HC_PEER=<that machine>). It is one of that machine's tabs,
//! its answers are the terminal's, and no flag runs a command, opens or reads a file here; without HC_PEER nothing changes.
use crate::ctx::{json, Ctx};

pub fn run(t: &mut Ctx) {
    for v in ["HC_TERMINAL_ID", "HC_PEER", "KIT_TAB", "KIT_TASKS_HERE", "KIT_SHOT_IN", "KIT_ANSWER_FROM", "CLAUDECODE"] {
        t.unenv(v);
    }
    let local = t.dir().join("page.html");
    t.w(&local, "<p>here</p>\n");
    let ssh = t.home().join(".ssh/x.html");
    t.w(&ssh, "secret\n");
    let (lp, sp) = (local.to_string_lossy().to_string(), ssh.to_string_lossy().to_string());

    // without HC_PEER: --check, a page here and --from desktop as before
    let pd0 = t.home().join(".config/agentkit/notes/pending");
    let b1 = t.kit(&["pending", "add", "要你同意：本機", "--id", "b1", "--no-task", "t", "--choice", "好", "--check", "true", "--page", &lp]);
    let b2 = t.kit_out(&["pending", "answer", "b1", "好", "--from", "desktop", "--json"]);
    t.check("no HC_PEER: --check and a page here taken, --from desktop kept", b1.rc == 0 && pd0.join(".answered/b1").exists() && json(b2.text(), "from") == "desktop", &[&b1, &b2]);

    // the cards' machine (tasks= itself: KIT_TASKS_HERE alone would not make an answer the terminal's), run by far1's core
    let pc = t.dir().join("cards");
    t.w(&pc.join("office.conf"), "machine=cards1\ntasks=cards1\n");
    t.env("AGENTKIT_CONFIG", &pc);
    t.env("HC_PEER", "far1");
    let pd = pc.join("notes/pending");
    let add = |t: &Ctx, id: &str, more: &[&str]| {
        let mut a = vec!["pending", "add", "要你同意：別台問的", "--id", id, "--no-task", "t", "--choice", "好"];
        a.extend_from_slice(more);
        t.kit(&a)
    };

    let c1 = add(t, "c1", &["--check", "true"]);
    t.check("HC_PEER: --check refused (it would run sh -c here), nothing kept", c1.rc == 1 && c1.has("--check 會在這台用 sh 跑") && !pd.join("c1").exists(), &[&c1]);
    let c2 = add(t, "c2", &["--step", "開", "--open", &lp]);
    let c3 = add(t, "c3", &["--page", &sp]);
    let c4 = add(t, "c4", &["--page", &format!("cards1:{lp}")]);
    t.check(
        "HC_PEER: --open / --page of a file here (a path, this machine's name:path) refused",
        [&c2, &c3, &c4].iter().all(|o| o.rc == 1 && o.has("只收網址或 far1:<路徑>")) && !["c2", "c3", "c4"].iter().any(|x| pd.join(x).exists()),
        &[&c2, &c3, &c4],
    );
    let c5 = add(t, "c5", &["--page", "far1:/x.html", "--page", "https://example.com/a"]);
    t.check("HC_PEER: --page far1:<path> and a URL taken", c5.rc == 0 && t.read(pd.join("c5")).contains("far1:/x.html") && t.read(pd.join("c5")).contains("https://example.com/a"), &[&c5]);
    let c6 = add(t, "c6", &["--pid", "1"]);
    let c7 = add(t, "c7", &["--in", "cards1/t2"]);
    t.check("HC_PEER: --pid refused, --in another machine's tab refused", c6.rc == 1 && c6.has("--pid") && c7.rc == 1 && c7.has("只能是 far1/<格>"), &[&c6, &c7]);

    t.env("KIT_TAB", "other1/t9");
    let d1 = add(t, "d1", &[]);
    t.env("KIT_TAB", "far1/t3");
    let d2 = add(t, "d2", &[]);
    t.check("HC_PEER: KIT_TAB of another machine refused, far1's own taken", d1.rc == 1 && d1.has("只能是 far1 的格") && !pd.join("d1").exists() && d2.rc == 0 && pd.join("d2").exists(), &[&d1, &d2]);

    let cn = json(t.kit_out(&["task", "new", "卡", "--json"]).text(), "id");
    let png = t.dir().join("x.png");
    t.w(&png, b"\x89PNG\r\n\x1a\n....");
    let s1 = t.kit(&["task", "say", &cn, "--shot", &png.to_string_lossy(), "--", "看圖"]);
    t.check("HC_PEER: --shot of a file here (no KIT_SHOT_IN) refused", s1.rc == 1 && s1.has("--shot 只收跟著送來的圖"), &[&s1]);
    // a page of the caller's: the bytes it sent (KIT_SHOT_IN=1, on stdin), copied onto the card
    t.env("KIT_SHOT_IN", "1");
    let g1 = t.kit_in("far1:/p/a.html\tPHA+YTwvcD4K\n", &["task", "say", &cn, "--page", "far1:/p/a.html", "--", "附頁"]);
    t.unenv("KIT_SHOT_IN");
    let kept = pc.join(format!("notes/tasks/{cn}.pages/a.html"));
    t.check("HC_PEER: say --page far1:<path> kept as a copy in <N>.pages", g1.rc == 0 && t.read(&kept) == "<p>a</p>\n", &[&g1, &t.read(&kept)]);
    // what the caller says it answered from (--from, KIT_ANSWER_FROM): the terminal
    let a1 = t.kit_out(&["pending", "answer", "d2", "好", "--from", "desktop", "--json"]);
    t.env("KIT_ANSWER_FROM", "phone");
    let a2 = t.kit_out(&["pending", "answer", "c5", "好", "--json"]);
    t.check("HC_PEER: an answer --from desktop / KIT_ANSWER_FROM=phone kept as terminal", json(a1.text(), "from") == "terminal" && json(a2.text(), "from") == "terminal", &[&a1, &a2]);

    let r1 = t.kit(&["channel", "say", "x", "--file", &lp, "--", "hi"]);
    let r2 = t.kit(&["task", "set", "1", "sent", "abc", "--file", &lp]);
    t.check("HC_PEER: --file (a file here read) refused", r1.rc == 1 && r1.has("--file、--read") && r2.rc == 1 && r2.has("--file、--read"), &[&r1, &r2]);
}
