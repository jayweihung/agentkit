//! HC_PEER (#297): kit run by another machine's core (hc exec sets HC_PEER=<that machine>). It is one of that machine's tabs,
//! its answers are the terminal's, and no flag runs a command, opens or reads a file here (but an agent's own reads for the Kit
//! mod's chips); without HC_PEER nothing changes.
use crate::ctx::{json, Ctx, Val};

pub fn run(t: &mut Ctx) {
    for v in ["HC_TERMINAL_ID", "HC_PEER", "HC_PEER_OK", "HC_PEER_CI", "KIT_TAB", "KIT_TASKS_HERE", "KIT_SHOT_IN", "KIT_ANSWER_FROM", "CLAUDECODE"] {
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

    // only what a far call or home's CI asks (a list of commands), each in plain words; home's bare ones need no tab
    let v1 = t.kit(&["--version"]);
    let c1 = t.kit(&["--commit"]); // (#297 399: self-update's check of the new kit-rs, kit.cmd's every run, by CI's hc exec)
    // (#659) the Kit mod's asks of a machine: kit api, status --json --since-hash; with another flag after it refused
    let a1 = t.kit(&["api"]);
    // (#1215) the pictures of a cell's conversation: whole, by its id; and only a picture
    let ch = t.dir().join("cl");
    let log = r#"{"message":{"content":[{"type":"image","source":{"type":"base64","data":"R0lGODlhQAHwAAAA","media_type":"image/gif"}}]}}"#;
    t.w(&ch.join("projects/x/s-1.jsonl"), log);
    t.w(&pc.join("tabs/t1/tab.tsv"), "tool\tclaude\nsession\ts-1\n");
    t.env("CLAUDE_CONFIG_DIR", &ch);
    let (g1, g2, g3) = (t.kit_out(&["tab", "pics", "t1", "--json"]), t.kit_out(&["tab", "pics", "t1", "73.16"]), t.kit(&["tab", "pics", "t1", "9.4"]));
    t.unenv("CLAUDE_CONFIG_DIR");
    t.check(
        "a far kit tab pics: the pictures listed, one given whole, nothing else of the record",
        g1.text() == r#"{"pics": [{"id": "73.16", "width": 320, "height": 240, "bytes": 12, "type": "image/gif", "name": null}]}"# && g2.text() == "R0lGODlhQAHwAAAA" && g3.rc == 1,
        &[&g1, &g2, &g3],
    );
    let s1 = t.kit(&["status", "--json", "--since-hash", ""]);
    let s2 = t.kit(&["status", "--json", "--since-hash", "", "--with", "patrol"]);
    // (#693) and --lite before it: that form only
    let s3 = t.kit(&["status", "--json", "--lite", "--since-hash", ""]);
    let s4 = t.kit(&["status", "--json", "--lite", "--with", "patrol"]);
    let s5 = t.kit(&["status", "--json", "--lite", "--since-hash", "", "--with", "patrol"]);
    t.check(
        "HC_PEER: kit api and status --json [--lite] --since-hash taken without a tab; one more flag after it, or another in its place, refused",
        a1.rc == 0 && a1.text().starts_with("1.") && [&s1, &s3].iter().all(|o| o.rc == 0 && !o.has("這台不做")) && [&s2, &s4, &s5].iter().all(|o| o.rc == 1 && o.has("這台不做")),
        &[&a1, &s1, &s2, &s3, &s4, &s5],
    );
    // (#1362) Separate machine.exec calls. Windows ends each Job at exit:
    // no child of the first command can supply the next poll's result.
    let root = t.dir().join("quota");
    let cx = root.join("codex-home");
    t.env("AGENTKIT_CONFIG", &root);
    t.env("CODEX_HOME", &cx);
    t.w(root.join("machine.yaml"), "");
    let args = ["status", "--json", "--refresh-codex"];
    t.unenv("HC_SCOPE");
    let outside = t.kit(&args);
    t.env("HC_SCOPE", "poll");
    let extra = t.kit(&["status", "--json", "--refresh-codex", "--with", "patrol"]);
    let missing = t.kit_out(&["status", "--json"]);
    t.check("HC_PEER: no scope or extra refresh arguments refused; no Codex home leaves login unknown",
        outside.rc == 1 && extra.rc == 1 && missing.json("codex_account.logged_in") == "null" && missing.json("codex_account.refresh") == "false" && !cx.exists(),
        &[&outside, &extra, &missing]);
    t.w(cx.join("reply"), concat!(
        "{\"id\":1,\"result\":{}}\n",
        "{\"id\":2,\"result\":{\"account\":{\"type\":\"chatgpt\"},\"workspaceRouting\":{\"chatgptAccountId\":\"x\"},\"userId\":\"y\"}}\n",
        "{\"id\":3,\"result\":{\"accountId\":\"x\",\"ordinaryUsageAllowed\":true,\"rateLimits\":{\"limitId\":\"codex\",\"primary\":{\"usedPercent\":37,\"windowDurationMins\":300,\"resetsAt\":4000000000},\"secondary\":null}}}\n"));
    if t.win() {
        t.w(root.join("codex.cmd"), "@echo off\r\nif not \"%HC_SCOPE%\"==\"refresh\" exit /b 1\r\nset /p init=\r\ntype \"%CODEX_HOME%\\reply\"\r\nmore >nul\r\n");
    } else {
        let exe = root.join("codex");
        t.w(&exe, "#!/bin/sh\n[ \"$HC_SCOPE\" = refresh ] || exit 1\nread -r init\ncat \"$CODEX_HOME/reply\"\nwhile read -r line; do :; done\n");
        #[cfg(unix)]
        std::fs::set_permissions(&exe, <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o700)).unwrap();
    }
    t.path_first(&[&root]);
    let first = t.kit_out(&["status", "--json"]);
    let untouched = !root.join("ctx").exists();
    t.env("HC_SCOPE", "refresh");
    let second = t.kit_out(&args);
    t.env("HC_SCOPE", "next");
    let next = t.kit_out(&["status", "--json", "--lite", "--since-hash", ""]);
    t.check("HC_PEER: status requests separate refresh, next lite poll has login and quota",
        untouched && first.json("codex_account.refresh") == "true" && first.json("codex_account.logged_in") == "null"
        && [&second, &next].iter().all(|x| x.rc == 0 && x.json("codex_account.logged_in") == "true" && x.json("codex_account.windows.0.pct") == "37" && x.json("codex_account.refresh") == "false"),
        &[&first, &second, &next]);
    t.path_reset();
    t.unenv("HC_SCOPE");
    t.unenv("CODEX_HOME");
    t.env("AGENTKIT_CONFIG", &pc);
    // (#492) the Kit mod's reads of one agent here (its pane's chips): list --json --dir/--pid/--tool, context --pid (#796:
    // --detail last too, from the transcript only), note --pid --json; a flag twice, a relative --dir or a write is still refused
    let me = "12345".to_string(); // (any digits: only whether it is let through is checked)
    let dir = t.dir().to_string_lossy().to_string();
    let r: Vec<_> = [
        &["list", "--json", "--dir", &dir, "--pid", &me, "--tool", "claude"][..],
        &["context", "--pid", &me, "--tool", "claude", "--dir", &dir],
        &["note", "--pid", &me, "--json"],
        &["context", "--pid", &me, "--detail"],
        &["context", "--pid", &me, "--detail", "--fresh"],
        &["context", "--pid", &me, "--fresh"],
        &["list", "--json", "--pid", &me, "--pid", &me],
        &["list", "--json", "--dir", "rel"],
        &["list", "--json", "--dir", "/no/such/folder"],
        &["note", "x"],
    ]
    .iter()
    .map(|a| t.kit(a))
    .collect();
    t.check(
        "HC_PEER: an agent's list --json/context/note --pid --json and context --detail [--fresh] taken without a tab; --fresh alone, a flag twice, a relative or missing --dir, note text refused",
        r[..5].iter().all(|o| !o.has("這台不做") && !o.has("別台叫的")) && r[5..].iter().all(|o| o.rc == 1 && o.has("這台不做")),
        &[&r.iter().map(|o| format!("{}: {}", o.rc, o.text())).collect::<Vec<_>>().join("\n")],
    );
    t.env("KIT_TAB", "far1/t3"); // (refused for what they are, not for a tab not said)
    let refused: Vec<_> = [&["approve", "x", "y"][..], &["push"], &["collect", "https://example.com/r"], &["sync", "--all"], &["task", "check-commit", "/etc/hostname"], &["task", "sendcheck"], &["task", "stopcheck", "--hook"], &["task", "stopcheck", "--put-off", "5x"], &["task", "stopcheck", "--put-off", "5", "--hook"], &["task", "list", "--patrol"], &["task", "list", "--autodone"], &["task", "list", "--status"], &["channel", "join", "x", "--agent", "far1/t4"], &["office", "mine", "--clear", "a1"], &["office", "report"], &["office", "report", "--json", "x"], &["office", "metrics", "--json", "--days", "3"], &["office", "say", "--by-owner", "--", "x"], &["event", "review", "abc", "ok"], &["tab", "bind", "t1"]]
        .iter()
        .map(|a| t.kit(a))
        .collect();
    let po = t.kit(&["task", "stopcheck", "--put-off", "5"]);
    t.check(
        "HC_PEER: --version, --commit taken without a tab; approve, push, collect, sync with words (bare sync is let through), task check-commit/sendcheck/stopcheck --hook, stopcheck --put-off with no number or more words, task list --patrol/--autodone/--status, channel join --agent another tab, office mine --clear, office report (but --json alone), metrics with more, office say --by-owner, event review, tab bind refused",
        po.rc == 0 && v1.rc == 0 && c1.rc == 0 && !c1.has("這台不做") && refused.len() == 20 && refused.iter().all(|o| o.rc == 1 && (o.has("這台不做") || o.has("別台叫的"))) && refused[0].has("「kit approve x」") && refused[4].has("「kit task check-commit」"),
        &[&po, &v1, &c1, &refused.iter().map(|o| format!("{}: {}", o.rc, o.text())).collect::<Vec<_>>().join("\n")],
    );
    // (t10v 15:38) its own tab joins and leaves a channel, office mine is read; another tab's --agent, a --clear refused above
    let own = [
        t.kit(&["channel", "join", "x", "--agent", "far1/t3"]),
        t.kit(&["channel", "leave", "x", "--agent", "far1/t3"]),
        t.kit(&["channel", "join", "x", "--agent", "far1/t3", "--agent", "far1/t4"]),
        t.kit(&["office", "mine", "--json"]),
        t.kit(&["office", "report", "--json"]),
        t.kit(&["office", "metrics", "--json"]),
        t.kit(&["office", "mine", "--cleared"]),
    ];
    t.check(
        "HC_PEER: channel join/leave --agent its own tab taken, with another tab's too refused; office mine --json/--cleared, report --json, metrics --json taken",
        own[0].rc == 0 && own[1].rc == 0 && own[2].rc == 1 && own[2].has("只能加減自己") && own[3..].iter().all(|o| o.rc == 0),
        &[&own.iter().map(|o| format!("{}: {}", o.rc, o.text())).collect::<Vec<_>>().join("\n")],
    );
    // (#150) a step of the sync the checked one runs (HC_PEER_OK=<the same HC_PEER>, which core never takes from another machine)
    // is not checked again; another machine's name in it, or any other command, is no pass
    let k0 = t.kit(&["sync-want"]);
    t.env("HC_PEER_OK", "far1");
    let k1 = t.kit(&["sync-want"]);
    let k3 = t.kit(&["tab", "bind", "t1"]);
    t.env("HC_PEER_OK", "far2");
    let k2 = t.kit(&["sync-want"]);
    t.unenv("HC_PEER_OK");
    t.check(
        "HC_PEER: HC_PEER_OK of the same machine passes sync's own steps (sync-want), not another command (tab bind), another machine's none",
        k0.has("這台不做") && !k1.has("這台不做") && k3.rc == 1 && k3.has("這台不做") && k2.rc == 1 && k2.has("這台不做"),
        &[&k0, &k1, &k3, &k2],
    );
    t.unenv("KIT_TAB");
    // no KIT_TAB: not this machine's tab it was started in (HC_TERMINAL_ID), refused
    t.env("HC_TERMINAL_ID", "t5");
    let e1 = t.kit(&["pending", "add", "要你同意：沒說哪格", "--id", "e1", "--no-task", "t", "--choice", "好"]);
    t.unenv("HC_TERMINAL_ID");
    t.check("HC_PEER: no KIT_TAB (a core started in a tab here) refused, nothing kept", e1.rc == 1 && e1.has("要說是 far1 的哪一格") && !pd.join("e1").exists(), &[&e1]);
    t.env("KIT_TAB", "far1/t3");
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
    let c4b = add(t, "c4b", &["--step", "開", "--open", "http://example.com/a"]);
    t.check(
        "HC_PEER: --open / --page of a file here (a path, this machine's name:path) or an http URL refused",
        [&c2, &c3, &c4, &c4b].iter().all(|o| o.rc == 1 && o.has("只收 https 網址或 far1:<路徑>")) && !["c2", "c3", "c4", "c4b"].iter().any(|x| pd.join(x).exists()),
        &[&c2, &c3, &c4, &c4b],
    );
    let c5 = add(t, "c5", &["--page", "far1:/x.html", "--page", "https://example.com/a"]);
    t.check("HC_PEER: --page far1:<path> and a URL taken", c5.rc == 0 && t.read(pd.join("c5")).contains("far1:/x.html") && t.read(pd.join("c5")).contains("https://example.com/a"), &[&c5]);
    // (#829) a card's kept page by its plain name (design); a path, or say's --page, still refused
    let dp = |f: &str| t.kit(&["task", "design", "1", "--cat", "--page", f]);
    let (d1, d2) = (dp("清單.md"), ["../1.tsv", &sp, "..", "C:x.md", "a\\b.md"].map(dp));
    let d3 = t.kit(&["task", "say", "1", "附檔", "--page", "清單.md"]);
    t.check(
        "HC_PEER: task design --page <plain name> let through, a path or say --page <name> refused (#829)",
        !d1.has("只收 https 網址") && !d1.has("別台叫的") && d2.iter().chain([&d3]).all(|o| o.rc == 1 && o.has("只收 https 網址或 far1:<路徑>")),
        &[&d1, &d2[0], &d2[1], &d2[2], &d2[3], &d2[4], &d3],
    );
    let c6 = add(t, "c6", &["--pid", "1"]);
    let c7 = add(t, "c7", &["--in", "cards1/t2"]);
    t.check("HC_PEER: --pid refused, --in another machine's tab refused", c6.rc == 1 && c6.has("--pid") && c7.rc == 1 && c7.has("只能是 far1/<格>"), &[&c6, &c7]);

    t.env("KIT_TAB", "other1/t9");
    let d1 = add(t, "d1", &[]);
    t.env("KIT_TAB", "far1/t 3");
    let d1b = add(t, "d1b", &[]);
    t.env("KIT_TAB", "far1/t3");
    let d2 = add(t, "d2", &[]);
    t.check("HC_PEER: KIT_TAB far1/<a name with a space> refused", d1b.rc == 1 && d1b.has("只能是 far1 的格") && !pd.join("d1b").exists(), &[&d1b]);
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
    // (t10v 2bba786) a -- is not where the check stops: it may be a flag's value
    let g2 = [
        t.kit(&["task", "say", &cn, "--", "--check"]),
        t.kit(&["pending", "add", "要你同意：x", "--id", "g2", "--then", "--", "--check", "true"]),
        t.kit(&["pending", "add", "要你同意：y", "--id", "g3", "--say", "--", "--page", "/etc/hosts"]),
    ];
    t.check(
        "HC_PEER: --check, --page after a -- refused all the same (say -- --check, --then -- --check, --say -- --page), nothing kept",
        g2[0].rc == 1 && g2[0].has("--check 會在這台用 sh 跑") && g2[1].rc == 1 && g2[1].has("--check 會在這台用 sh 跑") && g2[2].rc == 1 && g2[2].has("只收 https") && !pd.join("g2").exists() && !pd.join("g3").exists(),
        &[&g2[0], &g2[1], &g2[2]],
    );
    // (#961) what its kit saw there and this one can't: the repo it was called in (the card's channel), a proof that is only a sentence
    t.env("KIT_REPO", "far-repo");
    let p0 = json(t.kit_out(&["task", "new", "那台 repo 的事", "--json"]).text(), "id");
    t.unenv("KIT_REPO");
    let p1 = t.kit(&["task", "show", &p0]);
    let p2 = t.kit(&["task", "act", &p0, "那台的事", "--agent", "far1/t3"]);
    t.env("KIT_PROOF_WEAK", "1");
    let p3 = t.kit(&["task", "act", &p0, "1", "done", "--proof", "看過了沒問題"]);
    t.unenv("KIT_PROOF_WEAK");
    t.check("HC_PEER: KIT_REPO is the card's channel, KIT_PROOF_WEAK=1 refuses a proof that is only a sentence", p1.has("#far-repo") && p2.rc == 0 && p3.rc == 1 && p3.has("只寫一句話不算驗證"), &[&p1, &p2, &p3]);
    // (#961) and the cells that pushed the commit, read there: told of their open actions
    t.env("KIT_EVENT_CELLS", "far1/t3");
    let e0 = t.kit(&["event", "ci", &"ef".repeat(20), "ok", "--task", &p0]);
    t.unenv("KIT_EVENT_CELLS");
    t.check("HC_PEER: KIT_EVENT_CELLS, the cells that pushed it, taken", e0.rc == 0 && e0.has("提示 far1/t3："), &[&e0]);
    // what the caller says it answered from (--from, KIT_ANSWER_FROM): the terminal
    let a1 = t.kit_out(&["pending", "answer", "d2", "好", "--from", "desktop", "--json"]);
    t.env("KIT_ANSWER_FROM", "phone");
    let a2 = t.kit_out(&["pending", "answer", "c5", "好", "--json"]);
    t.check("HC_PEER: an answer --from desktop / KIT_ANSWER_FROM=phone kept as terminal", json(a1.text(), "from") == "terminal" && json(a2.text(), "from") == "terminal", &[&a1, &a2]);
    // (#1012) its --default come there, answered here by its patrol: auto, not as jay's in the terminal
    t.unenv("KIT_ANSWER_FROM");
    let past = |t: &Ctx, id: &str| {
        let f = pc.join("notes/pending").join(id);
        let l: Vec<String> = t.read(&f).split('\n').map(|l| if l.starts_with("\tauto\t") { "\tauto\t1000".into() } else { l.to_string() }).collect();
        t.w(&f, l.join("\n"));
    };
    let two = ["--choice", "好", "--choice", "不好", "--default", "好"];
    for (id, more) in [("au1", &two[..]), ("au2", &two[..2]), ("au3", &two[..]), ("au4", &two[..])] {
        add(t, id, more);
    }
    past(t, "au1");
    past(t, "au4");
    let a3 = t.kit_out(&["pending", "answer", "au1", "好", "--from", "auto", "--json"]);
    let dl = t.read(pc.join("decisions.log"));
    t.check("HC_PEER: an answer --from auto kept as auto", json(a3.text(), "from") == "auto" && dl.lines().any(|l| l.contains("\tau1\t") && l.contains("\tauto\t")), &[&a3, &dl]);
    // auto said of anything else is whoever ran it: no --default, its time not come, not the default's words
    let n: Vec<String> = [("au2", "好"), ("au3", "好"), ("au4", "不好")].iter().map(|(id, w)| json(t.kit_out(&["pending", "answer", id, w, "--from", "auto", "--json"]).text(), "from")).collect();
    t.check("pending answer --from auto: only a question's own --default, its time come; else terminal", n == ["terminal"; 3], &[&n.join(" ")]);

    // (#1012) kit office mine read from another machine answers what came due: auto there too (its env is dropped), and the card of a
    // 驗收 closed as no one's press, not as 站長's
    let mc = json(t.kit_out(&["task", "new", "沒人按的驗收", "--json"]).text(), "id");
    let q1 = t.kit(&["pending", "add", "驗收：看一下", "--id", "au5", "--task", &mc, "--no-shot", "t", "--how", "身分：我；在哪：這台；跑了：全部", "--choice", "通過", "--choice", "要改", "--default", "通過"]);
    past(t, "au5");
    let q2 = t.kit_out(&["office", "mine", "--json"]);
    let (dl, cd) = (t.read(pc.join("decisions.log")), t.read(pc.join(format!("notes/tasks/{mc}.tsv"))));
    t.check(
        "HC_PEER: a --default come due, answered by a far kit office mine: kept as auto; its card done as 沒人按，照預設通過",
        dl.lines().any(|l| l.contains("\tau5\t") && l.contains("\tauto\t")) && cd.contains("\tdone\t") && cd.contains("沒人按，照預設通過：au5") && !cd.contains("站長驗收通過"),
        &[&q1, &q2, &dl, &cd],
    );

    // (#150, t1h) event ci ok --task --action from another machine's tab: kit's own task act done after it (no tab, KIT_AUTODONE)
    // is checked again, so an action of another tab's is not marked done
    t.unenv("HC_PEER");
    t.unenv("KIT_TAB");
    t.env("KIT_TASKS_HERE", "1");
    let e0 = t.kit(&["task", "act", &cn, "這台的事"]);
    // (t10v on d42f0ea5) one whose act: wait has arrived (#3 waits on #2, done): its turn to be reviewed, still not marked
    let p0 = t.kit(&["task", "act", &cn, "先做"]);
    let p1 = t.kit(&["task", "act", &cn, "等先做", "--wait", &format!("act:{cn}#2")]);
    let p2 = t.kit(&["task", "act", &cn, "2", "done", "--proof", "跑了 tests/sh/peer.sh 看到全過 #2"]);
    let pm = t.read(&pc.join(format!("notes/tasks/{cn}.tsv"))).lines().any(|l| l.split('\t').nth(1) == Some("met"));
    t.unenv("KIT_TASKS_HERE");
    t.env("HC_PEER", "far1");
    t.env("KIT_TAB", "far1/t3");
    let e1 = t.kit(&["event", "ci", &"cd".repeat(20), "ok", "--task", &cn, "--action", "1"]);
    let e2 = t.kit(&["task", "show", &cn]);
    t.check("HC_PEER: event ci ok --task --action does not mark an action not its tab's done", e0.rc == 0 && e2.text().lines().any(|l| l.contains("這台的事") && !l.contains("做完了")), &[&e0, &e1, &e2]);
    // (#583) an action this far tab wrote for another tab (a web template with no kit): it may mark it done; one it did not
    // write, given to someone else: not
    let o1 = t.kit(&["task", "act", &cn, "替範本格開的", "--agent", "far1/t9"]);
    let no = t.kit(&["task", "act", &cn, "1", "done", "--proof", "看了 #1"]);
    let yes = t.kit(&["task", "act", &cn, "4", "done", "--proof", "範本格交了 #4"]);
    let e3 = t.kit(&["task", "show", &cn]);
    t.check(
        "HC_PEER: an action this far tab wrote (given to far1/t9) marked done by it; one it did not write still refused (#583)",
        o1.rc == 0 && no.rc == 1 && no.has("別台的格只能標派給自己、或自己開的行動") && yes.rc == 0 && e3.text().lines().any(|l| l.contains("替範本格開的") && l.contains("做完了")),
        &[&o1, &no, &yes, &e3],
    );
    // (t10v on b21eed5) but not a review it opened: 「審…」, or given to the reviewer (office.conf reviewer=); what waits on it stays
    let oc = t.read(&pc.join("office.conf"));
    t.w(&pc.join("office.conf"), &format!("{oc}reviewer=far1/t8\n"));
    let r1 = t.kit(&["task", "act", &cn, "審 X abcdef1234567890", "--agent", "far1/t9"]);
    let r2 = t.kit(&["task", "act", &cn, "看看這個", "--agent", "far1/t8"]);
    let r3 = t.kit(&["task", "act", &cn, "等審完", "--agent", "far1/t9", "--wait", &format!("act:{cn}#5")]);
    let (n5, n6) = (t.kit(&["task", "act", &cn, "5", "done", "--proof", "審完了 #5"]), t.kit(&["task", "act", &cn, "6", "done", "--proof", "看完了 #6"]));
    let e4 = t.kit(&["task", "show", &cn]);
    t.w(&pc.join("office.conf"), &oc);
    t.check(
        "HC_PEER: a review this far tab opened (審…, or given to reviewer=) not marked done by it, what waits on it not woken (t10v)",
        r1.rc == 0 && r2.rc == 0 && r3.rc == 0 && n5.rc == 1 && n5.has("別台的格只能標派給自己、或自己開的行動") && n6.rc == 1
            && e4.text().lines().any(|l| l.contains("審 X") && !l.contains("做完了")) && e4.text().lines().any(|l| l.contains("等審完") && l.contains("行動 5 做完") && !l.contains("到了")),
        &[&r1, &r2, &r3, &n5, &n6, &e4],
    );
    // (t25, t10v on 7fa1fdc) 審 anywhere in it (請再審…), given to the reviewer role by name, worded 審 then --text away, or 審 with
    // no --agent (its own by default): none marked done by the far tab that wrote it
    let s1 = t.kit(&["task", "act", &cn, "請再審 Y", "--agent", "far1/t9"]);
    let s2 = t.kit(&["task", "act", &cn, "看一下", "--agent", "reviewer"]);
    let s3 = t.kit(&["task", "act", &cn, "審 Z", "--agent", "far1/t9"]);
    let s4 = t.kit(&["task", "act", &cn, "10", "--text", "看 Z"]);
    let s5 = t.kit(&["task", "act", &cn, "審 W"]);
    let m: Vec<_> = ["8", "9", "10", "11"].iter().map(|k| t.kit(&["task", "act", &cn, k, "done", "--proof", &format!("好了 #{k}")])).collect();
    // but its own 送審…／等審過／審過後… with no --agent are its to mark (t10v on d2a5448; #918)
    let s6 = t.kit(&["task", "act", &cn, "送審 PR 9，等審過，審過後合併"]);
    let y6 = t.kit(&["task", "act", &cn, "12", "done", "--proof", "送了 #12"]);
    let e5 = t.kit(&["task", "show", &cn]);
    let mut all: Vec<&dyn Val> = vec![&s1, &s2, &s3, &s4, &s5, &s6, &y6, &e5];
    all.extend(m.iter().map(|r| r as &dyn Val));
    t.check(
        "HC_PEER: 審 anywhere, the reviewer role by name, 審 --text'd away, 審 with no --agent: not marked done by the far tab that wrote it (t25, t10v on 7fa1fdc); its own 送審／等審／審過後 still are",
        [&s1, &s2, &s3, &s4, &s5].iter().all(|r| r.rc == 0) && m[..3].iter().all(|r| r.rc == 1 && r.has("別台的格只能標派給自己、或自己開的行動"))
            && m[3].rc == 1 && m[3].has("的字裡有「審」，又沒寫給誰")
            && ["請再審 Y", "看一下", "看 Z", "審 W"].iter().all(|w| e5.text().lines().any(|l| l.contains(w) && !l.contains("做完了")))
            && s6.rc == 0 && y6.rc == 0 && e5.text().lines().any(|l| l.contains("送審 PR 9") && l.contains("做完了")),
        &all,
    );
    // (#337) what kit wrote in a reviewer's own name when nobody waited for its review (「沒驗（審 … 時說）：…」), and what a reviewer
    // opened for itself: its to mark; a review behind the same words still not
    t.w(&pc.join("office.conf"), &format!("{oc}reviewer=far1/t3\n"));
    let u: Vec<_> = ["沒驗（審 abcdef12 時說）：沒跑 y", "記一下", "沒驗（審 abcdef12 時說）：審 V"].iter().map(|w| t.kit(&["task", "act", &cn, w])).collect();
    let v: Vec<_> = ["13", "14", "15"].iter().map(|k| t.kit(&["task", "act", &cn, k, "done", "--proof", &format!("好了 #{k}")])).collect();
    t.w(&pc.join("office.conf"), &oc);
    let mut all: Vec<&dyn Val> = u.iter().map(|r| r as &dyn Val).collect();
    all.extend(v.iter().map(|r| r as &dyn Val));
    t.check(
        "HC_PEER: a reviewer's own 沒驗（審 …） action and its own plain one marked done by it; 審 behind the same start not (#337)",
        u.iter().all(|r| r.rc == 0) && v[0].rc == 0 && v[1].rc == 0 && v[2].rc == 1 && v[2].has("的字裡有「審」，又沒寫給誰"),
        &all,
    );
    // (#150, t10v) ci_from=home here: event ci／deploy from far1 refused, event pr still taken; far1 listed: taken
    t.w(&pc.join("office.conf"), "machine=cards1\ntasks=cards1\nci_from=home, far9\n");
    let c1 = t.kit(&["event", "ci", &"cd".repeat(20), "ok"]);
    let c2 = t.kit(&["event", "deploy", &"cd".repeat(20), "ok"]);
    let c3 = t.kit(&["event", "pr", "5", "merged"]);
    t.w(&pc.join("office.conf"), "machine=cards1\ntasks=cards1\nci_from=home,far1\n");
    // (#150 action 70) a listed machine's green marks the action its --task --action names done (the CI's Action:)
    // (t1h on 273ad38e) but not one waiting on a review
    let c6 = t.kit(&["task", "act", &cn, "等人審", "--wait", &format!("review:{}", "ef".repeat(20))]);
    let c8 = add(t, "q150", &[]);
    let c7 = t.kit(&["task", "act", &cn, "等題", "--wait", "ask:q150"]);
    let c4 = t.kit(&["event", "ci", &"ce".repeat(20), "ok", "--task", &cn, "--action", "1,3,4,5"]);
    let c5 = t.kit(&["task", "show", &cn]);
    t.w(&pc.join("office.conf"), "machine=cards1\ntasks=cards1\n");
    t.check(
        "HC_PEER: ci_from=home: event ci／deploy from far1 refused, event pr taken; ci_from listing far1: taken, its green marks the action done (its tabs told), not one waiting on a review, an answer or another action (arrived or not)",
        c1.rc == 1 && c1.has("只收 CI 那台自己發的") && c2.rc == 1 && c2.has("只收 CI 那台自己發的") && !c3.has("只收 CI") && c4.rc == 0 && c5.text().lines().any(|l| l.contains("這台的事") && l.contains("做完了")) && c6.rc == 0 && c8.rc == 0 && c7.rc == 0 && p0.rc == 0 && p1.rc == 0 && p2.rc == 0 && pm && ["等人審", "等題", "等先做"].iter().all(|w| c5.text().lines().any(|l| l.contains(w) && !l.contains("做完了"))) && c5.has("由 far1 的 CI（event ci cecece") && c5.has("通知派給的格和寫的格"),
        &[&p0, &p1, &p2, &c1, &c2, &c3, &c6, &c8, &c7, &c4, &c5],
    );
    let r1 = t.kit(&["channel", "say", "x", "--file", &lp, "--", "hi"]);
    let r2 = t.kit(&["task", "set", "1", "sent", "abc", "--file", &lp]);
    t.check("HC_PEER: --file (a file here read) refused", r1.rc == 1 && r1.has("--file、--read") && r2.rc == 1 && r2.has("--file、--read"), &[&r1, &r2]);
    // (#150 action 31 ②) --record reads a review record here: checked on the caller's machine and sent as its --page, never taken
    let rr = t.kit(&["task", "say", &cn, "--pass", &"ab".repeat(20), "--record", &lp, "--", "紀錄帶來了"]);
    let cf = pc.join(format!("notes/tasks/{cn}.tsv"));
    t.check(
        "HC_PEER: say --record (a record here read) refused, nothing kept",
        rr.rc == 1 && rr.has("--record 在你那台核過紀錄、轉成 --page 送來") && !t.read(&cf).contains("紀錄帶來了"),
        &[&rr, &t.read(&cf)],
    );

    // (#297 action 289, t10v) relay.far1=far2 here: far2's tabs carried by far1, never this machine's (cards1, even listed) nor
    // an unlisted one's; a review a carried tab says not counted
    t.w(&pc.join("office.conf"), "machine=cards1\ntasks=cards1\nrelay.far1=far2, cards1\n");
    let rv = "0123456789abcdef0123456789abcdef01234567";
    let x0 = t.kit(&["task", "act", &cn, "送審", "--wait", &format!("review:{rv}")]);
    t.env("KIT_TAB", "far2/t18");
    let x1 = add(t, "x1", &[]);
    let x4 = t.kit(&["task", "say", &cn, "--pass", rv, "--", "看過"]);
    t.env("KIT_TAB", "cards1/t1");
    let x2 = add(t, "x2", &[]);
    t.env("KIT_TAB", "far3/t1");
    let x3 = add(t, "x3", &[]);
    t.check(
        "HC_PEER relay.far1=far2: far2/<tab> taken, its --pass not a review; cards1 (this machine) and far3 refused",
        x0.rc == 0 && x1.rc == 0 && pd.join("x1").exists() && x4.has("代傳的格") && x2.rc == 1 && x2.has("只能是 far1 的格") && !pd.join("x2").exists() && x3.rc == 1 && !pd.join("x3").exists(),
        &[&x0, &x1, &x4, &x2, &x3],
    );
    // (#150, t1h on c554af3e) ci_from=far1: a far2 tab far1 carries is not far1's CI
    t.w(&pc.join("office.conf"), "machine=cards1\ntasks=cards1\nrelay.far1=far2\nci_from=far1\n");
    t.env("KIT_TAB", "far2/t18");
    let y1 = t.kit(&["event", "ci", &"cd".repeat(20), "ok"]);
    t.env("KIT_TAB", "far1/t3");
    let y2 = t.kit(&["event", "ci", &"cd".repeat(20), "ok"]);
    t.check("HC_PEER ci_from=far1, relay.far1=far2: event ci of far2/<tab> refused, far1/<tab> taken", y1.rc == 1 && y1.has("經它轉送的別台") && y2.rc == 0, &[&y1, &y2]);
    t.w(&pc.join("office.conf"), "machine=cards1\ntasks=cards1\n");

    // a machine core names with _ (core's names: a-z 0-9 - _ .): taken, but its <name>:<path> is not a page (page_arg would read it
    // as a path here); a name core would not give: refused
    t.env("HC_PEER", "far_1");
    t.env("KIT_TAB", "far_1/t3");
    let u1 = add(t, "u1", &["--page", "far_1:/x.html"]);
    let u2 = add(t, "u2", &["--page", "https://example.com/u"]);
    t.env("HC_PEER", "Far1");
    let u3 = t.kit(&["--version"]);
    t.check("HC_PEER far_1: far_1:<path> refused, https taken; HC_PEER Far1 refused", u1.rc == 1 && u1.has("只收 https 網址或 far_1:") && u2.rc == 0 && u3.rc == 1 && u3.has("不是機器名稱"), &[&u1, &u2, &u3]);

    // (#150 action 51) HC_PEER a core id (a line far1's core dialed in on is named so here): far1, the name this core's machine list
    // gives it; an id not on the list refused
    let fm = t.dir().join("fakehc-m");
    let mj = fm.join("machines.json");
    t.w(&mj, "{\"machines\": [{\"id\": \"0123456789abcdef0123456789abcdef\", \"name\": \"far1\", \"state\": \"connected\"}]}\n");
    crate::fake::place(&fm.join("bin"), "hc", "hc-machines", &mj.to_string_lossy()).expect("fake hc");
    t.path_first(&[&fm.join("bin")]);
    t.env("HC_PEER", "0123456789abcdef0123456789abcdef");
    t.env("KIT_TAB", "far1/t3");
    let i1 = add(t, "i1", &[]);
    t.env("HC_PEER", "fedcba9876543210fedcba9876543210");
    let i2 = add(t, "i2", &[]);
    t.path_reset();
    t.check(
        "HC_PEER a core id: the machine this core's list names for it (far1), its tab taken; an id not on the list refused",
        i1.rc == 0 && pd.join("i1").exists() && i2.rc == 1 && i2.has("hc machine ls 沒有這一台") && !pd.join("i2").exists(),
        &[&i1, &i2],
    );

    // (#961) peer.<the core's name>=<the cards' name>: a machine that dialed in as desk-core is laptop; desk=laptop: its owner's
    // calls (KIT_DESK=1, no tab found there) are the owner's here. Its tabs' calls, a machine not listed, and one it carries: as before
    let dc = t.dir().join("desk");
    let dp = dc.join("notes/pending");
    t.env("AGENTKIT_CONFIG", &dc);
    t.w(&dc.join("office.conf"), "machine=cards1\ntasks=cards1\npeer.desk-core=laptop\n");
    t.env("HC_PEER", "desk-core");
    t.env("KIT_TAB", "laptop/t6");
    let d1 = add(t, "d1", &["--choice", "可以"]);
    t.env("KIT_TAB", "desk-core/t6");
    let d2 = add(t, "d2", &[]);
    t.check("HC_PEER with a peer. line: its tab under the name the cards use taken, under the core's name refused", d1.rc == 0 && dp.join("d1").exists() && d2.rc == 1 && !dp.join("d2").exists(), &[&d1, &d2]);

    let owner = |t: &Ctx| {
        [&["pending", "answer", "d1", "可以", "--from", "desktop", "--json"][..], &["office", "mine", "--clear", "--json"], &["office", "patrol", "--json"], &["recommend", "list", "--json"]].iter().map(|a| t.kit(a)).collect::<Vec<_>>()
    };
    let far = |o: &crate::ctx::Out| o.has("這台不做") || o.has("別台叫的") || o.has("清的是全辦公室");
    let says = |v: &[crate::ctx::Out]| v.iter().map(|o| format!("{}: {}", o.rc, o.text())).collect::<Vec<_>>().join("\n");
    // the user's name as the tab, as far.rs sends it when it found none
    t.env("KIT_TAB", "laptop/jay");
    t.env("KIT_DESK", "1");
    let n1 = owner(t); // (desk= not written)
    t.w(&dc.join("office.conf"), "machine=cards1\ntasks=cards1\npeer.desk-core=laptop\ndesk=other, laptop\n");
    t.unenv("KIT_DESK");
    let n2 = owner(t); // (a tab's own call)
    let d3 = add(t, "d3", &["--choice", "可以"]);
    let answered = [&n1[0], &n2[0]].iter().all(|o| !o.has("desktop")) && n1[0].has("terminal");
    t.check(
        "HC_PEER: KIT_DESK from a machine desk= does not list, and a listed one's call without it: --clear, patrol, recommend refused, an answer the terminal's",
        answered && n1[1..].iter().chain(&n2[1..]).all(|o| o.rc == 1 && far(o)) && d3.rc == 0,
        &[&says(&n1), &says(&n2), &d3],
    );
    t.env("KIT_DESK", "1");
    let y1 = t.kit_out(&["pending", "answer", "d3", "可以", "--from", "desktop", "--json"]);
    let y2 = [&["office", "mine", "--clear", "--json"][..], &["office", "patrol", "--json"], &["office", "metrics", "--json"], &["channel", "order", "a"], &["recommend", "list", "--json"]].iter().map(|a| t.kit(a)).collect::<Vec<_>>();
    let z = [&["office", "patrol"][..], &["office", "patrol", "--json", "--nudge"], &["push"], &["approve", "x", "y"], &["pending", "add", "x", "--id", "d4", "--check", "true"], &["task", "check-commit", "/etc/hostname"], &["task", "new", "x", "--file", "/etc/hostname"]]
        .iter()
        .map(|a| t.kit(a))
        .collect::<Vec<_>>();
    t.check(
        "HC_PEER: a desk= machine's owner: the answer desktop's, --clear, patrol --json, metrics, channel order, recommend list let through; patrol with more, push, approve, --check, a file here still refused",
        y1.rc == 0 && json(y1.text(), "from") == "desktop" && y2.iter().all(|o| !far(o)) && z.iter().all(|o| o.rc == 1 && far(o)) && !dp.join("d4").exists(),
        &[&y1, &says(&y2), &says(&z)],
    );
    // a machine carried by it is not its owner
    t.w(&dc.join("office.conf"), "machine=cards1\ntasks=cards1\npeer.desk-core=laptop\ndesk=laptop,box\nrelay.laptop=box\n");
    t.env("KIT_TAB", "box/t1");
    let r1 = t.kit(&["office", "mine", "--clear", "--json"]);
    t.check("HC_PEER: a machine a desk= one carries: not its owner", r1.rc == 1 && far(&r1), &[&r1]);
    t.unenv("KIT_DESK");

    // (#1045) kit channel order from another machine's panel (its user's name as the tab), no desk=: written here; a name with a
    // line break or = and a call with no tab refused, office.conf as it was
    let oc = "machine=cards1\ntasks=cards1\npeer.desk-core=laptop\nchannel.a.repos=\nchannel.b.repos=\n";
    let conf = |t: &Ctx| t.read(&dc.join("office.conf"));
    t.w(&dc.join("office.conf"), oc);
    t.env("KIT_TAB", "laptop/jay");
    let bad = [&["channel", "order", "b\ndesk=laptop"][..], &["channel", "order", "b=1"], &["channel", "order", "a", "--member", "t1\ndesk=laptop"], &["channel", "order", "a", "--member", "t1", "--before", "t2=x"]].iter().map(|a| t.kit(a)).collect::<Vec<_>>();
    t.unenv("KIT_TAB");
    let m1 = t.kit(&["channel", "order", "b", "--before", "a"]);
    let c1 = conf(t);
    t.env("KIT_TAB", "laptop/jay");
    let m2 = t.kit(&["channel", "order", "b", "--before", "a"]);
    let c2 = conf(t);
    t.check(
        "HC_PEER channel order: another machine's panel moves a channel, that line alone added; a line break or = in a name, no tab: refused, nothing written",
        bad.iter().all(|o| o.rc == 1 && o.has("只能")) && m1.rc == 1 && m1.has("要說是") && c1 == oc && m2.rc == 0 && c2.replace("channel.order=b,a\n", "") == oc && c2 != oc,
        &[&says(&bad), &m1, &m2, &c1, &c2],
    );

    // (#150, t1h C / t10v ③) a listed machine's green marking an action done: the tab it is for and the one who wrote it each
    // told once (hc send, not only the line on the card); the two the same tab: once
    for v in ["HC_PEER", "HC_PEER_CI", "KIT_TAB", "KIT_TASKS_HERE"] {
        t.unenv(v);
    }
    t.task_setup();
    let tc = t.task_dir().join("conf");
    t.w(&tc.join("office.conf"), "machine=cards1\ntasks=cards1\nci_from=far1\n");
    t.env("KIT_TASKS_HERE", "1");
    let wn = json(t.kit_out(&["task", "new", "通知卡", "--json"]).text(), "id");
    t.env("HC_TERMINAL_ID", "t8");
    let w1 = t.kit(&["task", "act", &wn, "派給 dev 的事", "--agent", "dev"]);
    t.env("HC_TERMINAL_ID", "t7");
    let w2 = t.kit(&["task", "act", &wn, "dev 自己的事", "--agent", "dev"]);
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TASKS_HERE");
    t.w(&t.task_dir().join("fakehc").join("log"), "");
    t.hc_on();
    t.env("HC_PEER", "far1");
    t.env("KIT_TAB", "far1/t3");
    let w3 = t.kit(&["event", "ci", &"ab".repeat(20), "ok", "--task", &wn, "--action", "1,2"]);
    t.hc_off();
    t.unenv("HC_PEER");
    t.unenv("KIT_TAB");
    let sent = t.hc_log();
    let told = |k: &str, tab: &str| sent.iter().filter(|l| l.starts_with("send") && l.contains(&format!(" {tab} ")) && l.contains(&format!("行動 #{k} 被 far1 的 CI 結果標成做完"))).count();
    t.check(
        "HC_PEER: a listed machine's green: the tab an action is for and the one who wrote it each sent one notice, one tab both: one",
        w1.rc == 0 && w2.rc == 0 && w3.rc == 0 && told("1", "t7") == 1 && told("1", "t8") == 1 && told("2", "t7") == 1 && told("2", "t8") == 0,
        &[&w1, &w2, &w3, &sent.join("\n")],
    );
}
