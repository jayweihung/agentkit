//! compact, usage, ci-template, api, version, help, a command kit does not have, office's and channel's words it does not take,
//! diff, update, collect, task stopcheck, ls, list's and pending's words, event with none, on Windows
//! (tests/ps/win-same-d2b.ps1; #291 D2): kit-rs.exe's alone, never a 3.
use super::win_same_d::{like, own, this_commit};
use crate::ctx::Ctx;

pub fn run(t: &mut Ctx) {
    if !t.win() {
        return t.skip("Windows only");
    }
    let (team, c, d) = (t.dir().join("team"), t.home().join(".config/agentkit"), t.dir());
    let s = t.team();
    t.kit(&["init", &s]);
    this_commit(t);
    t.cd(&d);

    // ---------- compact ----------
    let o = t.kit(&["compact", "t3", "queued"]);
    let ok = o.rc == 0 && o.text().is_empty() && like(&t.read(&c.join("compact.tsv")), "t3\tqueued\t§\n");
    own(t, "compact (written)", &o, ok);
    let o = t.kit(&["compact", "t3", "bogus"]);
    let ok = o.rc == 1 && o.text() == "kit: 用法：kit compact <位址> queued|sent|done|clear" && t.read(&c.join("compact.tsv")).starts_with("t3\tqueued\t");
    own(t, "compact: a state it does not take", &o, ok);

    // ---------- usage ----------
    let o = t.kit_out(&["usage"]);
    own(t, "usage (JSON)", &o, o.rc == 0 && o.lines().count() == 1 && like(o.text(), "{\"claude\": …, \"codex\": …, \"omp\": …}"));
    let o = t.kit(&["usage", "x"]);
    own(t, "usage: a word it does not take", &o, o.rc == 1 && o.text() == "kit: 用法：kit usage");

    // ---------- ci-template ----------
    let tpl = t.read(&t.repo().join("templates/gitea-kit-check.yaml")).replace('\r', "");
    let o = t.kit_out(&["ci-template"]);
    own(t, "ci-template (printed)", &o, o.rc == 0 && o.text() == tpl.trim_end_matches('\n'));
    let cf = d.join("ci\\wf\\kit-check.yaml");
    let o = t.kit(&["ci-template", &cf.display().to_string()]);
    let ok = o.rc == 0 && o.text() == format!("已寫到 {}", cf.display()) && t.read(&cf).replace('\r', "") == tpl;
    own(t, "ci-template FILE (written, its folders made: a \\ in the path)", &o, ok);
    let o = t.kit(&["ci-template", &d.display().to_string()]);
    own(t, "ci-template: a folder, not written", &o, o.rc == 1 && o.text() == format!("kit: {} 是資料夾：要給檔名", d.display()));

    // ---------- api, version, help, a command kit does not have ----------
    let o = t.kit(&["api"]);
    own(t, "api", &o, o.rc == 0 && o.text() == "1.71");
    let v = t.ver();
    for w in ["version", "--version"] {
        let o = t.kit(&[w]);
        let hex = |h: &str| h.len() == 7 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        // ([ (commit installed)] kit-rs <its own commit>[, said when they differ], #422)
        let ok = o.text().strip_prefix(&format!("kit {v}")).is_some_and(|r| {
            let r = r.strip_prefix(" (").and_then(|r| r.split_once(')')).map_or(Some(r), |(h, r)| hex(h).then_some(r));
            r.and_then(|r| r.strip_prefix(" kit-rs ")).is_some_and(|k| k.chars().take(7).count() == 7)
        });
        own(t, w, &o, o.rc == 0 && ok);
    }
    for w in [Some("help"), Some("-h"), Some("--help"), None] {
        let o = t.kit(w.as_slice());
        let ok = o.rc == 0 && o.text().starts_with("kit - 管理 AI 寫程式工具的 rule、skill、MCP 和 agent\n") && o.lines().any(|l| l.starts_with("  kit api  "));
        own(t, &format!("help ({})", w.unwrap_or("no word")), &o, ok);
    }
    let o = t.kit(&["nosuchcmd"]);
    own(t, "a command kit does not have", &o, o.rc == 1 && o.text() == "kit: 沒有這個指令：nosuchcmd（打 kit help）");

    // ---------- office, channel: no word, or one they do not take ----------
    let ouse = "用法：kit office say \"一句話\" [--channel 頻道] [--tab 格子] [--by-owner] [--json] | kit office report [\"早報\" | --file 檔案] [--json] | kit office patrol [--nudge] [--idle 分鐘] [--here] [--json] | kit office metrics [--days 天數] [--json] | kit office mine [--clear 編號 | --cleared] [--json]";
    let o = t.kit(&["office"]);
    own(t, "office (no word): its usage", &o, o.rc == 1 && o.text() == format!("kit: {ouse}"));
    let o = t.kit_out(&["office", "bogus", "--json"]);
    let ok = o.rc == 1 && o.text() == format!("{{\"error\": {{\"code\": \"usage\", \"message\": \"{}\"}}}}", ouse.replace('"', "\\\""));
    own(t, "office bogus --json: its usage as JSON", &o, ok);
    let o = t.kit(&["channel"]);
    own(t, "channel (no word): its usage", &o, o.rc == 1 && o.text().starts_with("kit: 用法：kit channel list [--agent agent] [--json] | "));
    let o = t.kit(&["channel", "bogus"]);
    own(t, "channel bogus: its usage", &o, o.rc == 1 && o.text().starts_with("kit: 用法：kit channel list "));

    // ---------- ls, list's words ----------
    let o = t.kit(&["ls"]);
    own(t, "ls: kit list", &o, o.rc == 0 && o.lines().any(|l| l == "R  rule:security" || l == "RN rule:security"));
    let o = t.kit_out(&["ls", "--json"]);
    own(t, "ls --json", &o, o.rc == 0 && o.text().starts_with('{') && o.has("\"sources\": ["));
    let o = t.kit(&["list", "x"]);
    own(t, "list x: its usage", &o, o.rc == 1 && o.text() == "kit: 用法：kit list [--json [--dir 資料夾] [--pid 程式編號]]");

    // ---------- diff, update (git diff --no-index: Windows has no diff) ----------
    let g = team.join("skills/gerrit-review/SKILL.md");
    let g0 = t.read(&g);
    let g1 = format!("{g0}d2b line\n");
    let from = d.join("from\\gerrit-review");
    let f = from.display().to_string();
    t.w(&from.join("SKILL.md"), &g0);
    let o = t.kit(&["diff", "skill", "gerrit-review", "--from", &f]);
    own(t, "diff: the same", &o, o.rc == 0 && o.text() == "一樣，沒有要更新的");
    t.w(&from.join("SKILL.md"), &g1);
    let o = t.kit(&["diff", "gerrit-review", "--from", &f]);
    let ok = o.rc == 0 && o.lines().any(|l| l == "+d2b line") && t.read(&g) == g0;
    own(t, "diff: what changed (its kind found)", &o, ok);
    let o = t.kit(&["update", "gerrit-review", "--from", &f]);
    let ok = o.rc == 1 && o.has("skill:gerrit-review 不是這台用 kit new --from 帶進來的") && t.read(&g) == g0;
    own(t, "update: not brought in by kit new --from, not written", &o, ok);
    let o = t.kit(&["update", "gerrit-review", "--from", &f, "--force"]);
    let ok = o.rc == 0 && o.text().starts_with("已更新 skills/gerrit-review/SKILL.md（在 team）") && t.read(&g) == g1 && t.read(&c.join("state.tsv")).contains("from\tskill:gerrit-review@");
    own(t, "update --force (written, state.tsv's from)", &o, ok);
    let o = t.kit(&["update", "gerrit-review", "--from", &f]);
    own(t, "update: the same now", &o, o.rc == 0 && o.text() == "一樣，沒有要更新的");
    let o = t.kit(&["diff", "gerrit-review"]);
    own(t, "diff with no --from: its usage", &o, o.rc == 1 && o.text() == "kit: 用法：kit diff [種類] <名字> --from 本機資料夾 [--to 來源]");
    t.w(&g, &g0);

    // ---------- collect (a local repo plays the author) ----------
    let (up, co) = (d.join("upstream"), d.join("collector"));
    t.w(&up.join("skills/foo/SKILL.md"), "---\nname: foo\ndescription: Upstream foo.\n---\nfoo v1\n");
    t.w(&up.join("skills/foo/scripts/run.sh"), "echo hi\n");
    t.w(&up.join("LICENSE"), "MIT License\n\nPermission is hereby granted, free of charge, ...\n");
    t.git(&up, &["init", "-q"]);
    t.git_commit(&up, "v1");
    let p = up.display().to_string().replace('\\', "/");
    let url = if p.starts_with('/') { format!("file://{p}") } else { format!("file:///{p}") };
    t.w(&co.join("kit.yaml"), &format!("name: collector\ncollect_sources: [{url}]\n"));
    t.cd(&co);
    let o = t.kit_out(&["collect", &url, "--look"]);
    let ok = o.rc == 0 && o.text().starts_with("{\"source\": \"collector\", ") && o.has("\"name\": \"foo\"") && o.has("\"license\": \"MIT\"") && !co.join("skills").exists();
    own(t, "collect --look (JSON, nothing written)", &o, ok);
    let o = t.kit(&["collect", &url, "--path", "skills/foo"]);
    let v1 = t.git(&up, &["rev-parse", "HEAD"]);
    let foo = co.join("skills/foo");
    let lock = t.read(&co.join("third_party.lock"));
    let rows = lock.lines().map(|l| l.split('\t').collect::<Vec<_>>()).filter(|f| f.len() > 5 && f[0] == "foo" && f[4] == v1 && f[5] == "MIT").count();
    let ok = o.rc == 0 && o.has("已收 skill:foo") && t.read(&foo.join("SKILL.md")).contains("foo v1") && t.read(&foo.join("LICENSE")).starts_with("MIT License") && foo.join("scripts/run.sh").exists() && o.has("scripts/run.sh") && rows == 1;
    own(t, "collect (the skill and its LICENSE copied, third_party.lock)", &o, ok);
    let o = t.kit(&["collect", "--dates"]);
    own(t, "collect --dates: none to ask", &o, o.rc == 0 && o.has("補了 0 個日期"));
    let o = t.kit(&["collect", "nosuch"]);
    own(t, "collect a name never collected", &o, o.rc == 1 && o.text() == "kit: collector 的 third_party.lock 裡沒有 nosuch（第一次收要給網址）");

    // ---------- task stopcheck (text; --hook --json), pending's words, event with none ----------
    t.task_setup(); // (the cards of its own, the fake hc, the folder now its repo)
    let o = t.kit_out(&["task", "new", "d2b 卡", "--json"]);
    let e = o.json("id");
    t.env("HC_TERMINAL_ID", "t7");
    t.kit(&["task", "take", &e]);
    t.kit(&["task", "act", &e, "寫 d2b 測試"]);
    let left = format!("任務 #{e} 還有：行動 #1 寫 d2b 測試");
    let o = t.kit(&["task", "stopcheck"]);
    own(t, "task stopcheck (text)", &o, o.rc == 0 && o.text() == left);
    let o = t.kit(&["task", "stopcheck", "--bogus"]);
    own(t, "task stopcheck --bogus: kit task stopcheck's usage (#377)", &o, o.rc == 1 && o.text().starts_with("kit: 用法：kit task stopcheck "));
    let o = t.kit_in("{}\n", &["task", "stopcheck", "--hook", "--json"]);
    let ok = o.rc == 0 && o.text().starts_with("{\"decision\": \"block\", \"reason\": \"這格還有任務上的事沒做完：") && o.has(&left);
    own(t, "task stopcheck --hook --json: blocked once, as JSON", &o, ok);
    t.unenv("HC_TERMINAL_ID");
    let o = t.kit(&["pending", "list"]);
    own(t, "pending list", &o, o.rc == 0 && !o.has("用法"));
    let o = t.kit(&["pending", "--lines"]);
    own(t, "pending --lines", &o, o.rc == 0 && o.text().is_empty());
    let o = t.kit(&["pending", "bogus"]);
    own(t, "pending bogus: its usage", &o, o.rc == 1 && o.text().starts_with("kit: 用法：kit pending"));
    let o = t.kit(&["event"]);
    own(t, "event with no words: its usage", &o, o.rc == 1 && o.text().starts_with("kit: 用法：kit event ci|scratch|pr|deploy|review|ask|on|act "));
}
