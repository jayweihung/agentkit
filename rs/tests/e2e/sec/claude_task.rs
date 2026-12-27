//! (#927) a card says which Claude model and account each one on it works with (claude_task.rs): set apart for each member and
//! action; the Stop hook of a cell whose next action wants another one queues its restart (its own setting kept beside), the
//! patrol restarts it into the same conversation and tells it to go on; done: back to its own; a reviewer's is the owner's to
//! set. A fake hc in sh, real processes as the agents: unix only.
use crate::ctx::Ctx;
use std::process::{Command, Stdio};

const HC: &str = r##"#!/bin/sh
printf '%s\n' "$*" >> "$HCLOG"
case "$*" in *--help) echo "usage: --ttl --queue"; exit 0;; esac
mvp() { [ -f "$HS/$1-$3" ] && mv "$HS/$1-$3" "$HS/$2-$3"; return 0; }
case "$1" in
    ls) echo '{"terminals": []}';;
    get) [ -f "$HS/get-$2" ] || exit 3; cat "$HS/get-$2";;
    read) [ -f "$HS/read-$2" ] && cat "$HS/read-$2";;
    send) [ "$2" = --force ] && mvp res-get get "$3" && mvp res-read read "$3"
        echo '{"queued":true}';;
    keys) if [ "$3 $4 $5 $6 $7 $8" = "/ e x i t enter" ]; then mvp exit-get get "$2"; mvp exit-read read "$2"; sed "s/^pid	.*/pid	$(cat "$HS/pid2")/" "$AGENTKIT_CONFIG/tabs/$2/tab.tsv" > "$HS/tsv" && cp "$HS/tsv" "$AGENTKIT_CONFIG/tabs/$2/tab.tsv"; fi;;
esac
exit 0
"##;
const IDLE: &str = "⏺ 好了\n\n────────\n❯ \n────────\n  Opus 5.5 · context 17%\n  ⏵⏵ auto mode on (shift+tab to cycle)\n";
const SID: &str = "00000001-1111-2222-3333-444455556666";

fn get(fpid: u32, fname: &str) -> String {
    format!(r#"{{"state": "live", "status": {{"app": "claude-code", "state": "idle"}}, "cwd": "/x", "foreground": {{"name": "{fname}", "pid": {fpid}, "cwd": "/x"}}, "keep": true}}"#)
}
/// kit ARGS with IN on stdin, as tab TAB's hook: its stdout
fn hook(t: &mut Ctx, tab: &str, a: &str, inp: &str) -> String {
    t.env("HC_TERMINAL_ID", tab);
    let k = t.kit_rs().display().to_string();
    let o = t.run("sh", &["-c", &format!("printf '%s' \"$1\" | \"$0\" {a} 2>/dev/null"), &k, inp]).text().to_string();
    t.unenv("HC_TERMINAL_ID");
    o
}

pub fn run(t: &mut Ctx) {
    if cfg!(windows) {
        return t.skip("unix only (a fake hc in sh; Windows runs the same claude_task.rs)");
    }
    let d = t.dir();
    let (conf, hs, fb, log) = (d.join("ck/conf"), d.join("ck/hs"), d.join("ck/bin"), d.join("ck/hc.log"));
    t.w(&conf.join("machine.yaml"), "name: hm\n");
    t.w(&conf.join("office.conf"), "machine=hm\nrelaunch.patrol=on\n");
    t.w(fb.join("hc"), HC);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(fb.join("hc"), std::fs::Permissions::from_mode(0o755));
    }
    t.w(conf.join("secret/claude-oauth-2"), "sk-ant-oat01-testSECONDxxxxyyyyzzzz0000111122223333444455556666777788889999aaaabbbb");
    t.w(&log, "");
    t.path_first(&[&fb]);
    for (k, v) in [("AGENTKIT_CONFIG", conf.as_os_str()), ("HS", hs.as_os_str()), ("HCLOG", log.as_os_str())] {
        t.env(k, v);
    }
    t.env("KIT_RELAUNCH_WAIT", "1");
    for k in ["KIT_RS_AS_BASH", "HC_TERMINAL_ID", "KIT_TAB"] {
        t.unenv(k);
    }
    let sp = || Command::new("sleep").arg("120").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
    let mut kids = vec![sp(), sp()];
    let (p1, p2) = (kids[0].id(), kids[1].id());
    let ctx = |t: &Ctx, p: u32, m: &str| t.w(conf.join(format!("ctx/claude-{p}.json")), format!("{{\"session\": \"{SID}\", \"cwd\": \"/x\", \"model\": \"claude-{m}-5-6\"}}"));
    t.w(conf.join("tabs/t1/tab.tsv"), format!("agent\tdev\ntool\tclaude\ndir\t/x\nsession\t{SID}\npid\t{p1}\n"));
    t.w(conf.join("tabs/t2/tab.tsv"), "agent\tqa\ntool\tclaude\n");
    t.w(conf.join("tabs/t3/tab.tsv"), "agent\treviewer\ntool\tclaude\n");
    ctx(t, p1, "opus");
    t.w(t.home().join(format!(".claude/projects/-x/{SID}.jsonl")), "{}\n");
    for n in ["t1", "t2", "t3"] {
        t.w(hs.join(format!("get-{n}")), get(p1, "claude"));
        t.w(hs.join(format!("read-{n}")), IDLE);
    }
    t.w(hs.join("pid2"), p2.to_string());
    t.w(hs.join("exit-get-t1"), get(p1, "zsh"));
    t.w(hs.join("exit-read-t1"), format!("Resume this session with:\nclaude --resume {SID}\njay@hm ~ % \n"));
    t.w(hs.join("res-get-t1"), get(p2, "claude"));
    t.w(hs.join("res-read-t1"), IDLE);
    let tsv = |t: &Ctx, k: &str| t.read(conf.join("tabs/t1/tab.tsv")).lines().find_map(|l| l.strip_prefix(&format!("{k}\t")).map(str::to_string)).unwrap_or_default();
    let rows = |t: &Ctx| t.read(conf.join("relaunch.tsv"));

    // ---------- each member's and action's own setting ----------
    t.kit(&["task", "new", "一張卡"]);
    for (x, a) in [("甲", "t1"), ("乙", "t2"), ("丙", "t1")] {
        t.kit(&["task", "act", "1", x, "--agent", a]);
    }
    let s1 = t.kit(&["task", "set", "1", "claude", "t1", "--model", "sonnet"]);
    let s2 = t.kit(&["task", "set", "1", "claude", "t2", "--model", "haiku", "--account", "2"]);
    t.env("KIT_TAB", "t2");
    let s3 = t.kit(&["task", "set", "1", "claude", "#3", "--model", "opus"]);
    let g1 = t.kit(&["task", "set", "1", "claude", "t3", "--model", "haiku"]);
    let g2 = t.kit(&["task", "act", "1", "看一下", "--agent", "t3", "--model", "haiku"]);
    t.unenv("KIT_TAB");
    let g3 = t.kit(&["task", "set", "1", "claude", "t3", "--model", "opus"]);
    let bad = t.kit(&["task", "set", "1", "claude", "t1", "--model", "gpt"]);
    let (j, x) = (t.kit_out(&["task", "show", "1", "--json"]), t.kit(&["task", "show", "1"]));
    t.check(
        "claude-task: each member's model and account on one card, an action's own; show and --json have them (#927)",
        s1.rc == 0 && s2.has("t2 用：haiku、第 2 份帳號") && s3.rc == 0 && bad.rc != 0 && bad.has("--model 只能是")
            && j.has("\"claude\": [{\"who\": \"t1\", \"model\": \"sonnet\", \"account\": null, \"by\": null}, {\"who\": \"t2\", \"model\": \"haiku\", \"account\": \"2\", \"by\": null}, {\"who\": \"t3\", \"model\": \"opus\", \"account\": null, \"by\": null}]")
            && j.has("\"claude\": {\"model\": \"opus\", \"account\": null, \"by\": \"qa\"}, \"now\"")
            && x.has("Claude：t1 用 sonnet；t2 用 haiku、第 2 份帳號") && x.has("行動 #3：丙（t1，用 opus）"),
        &[&s1, &s2, &s3, &bad, &j, &x],
    );
    t.check(
        "claude-task: a reviewer's cell: only the owner sets it, no other cell (its action neither, nothing written)",
        g1.rc != 0 && g1.has("只有站長能設") && g2.rc != 0 && !j.has("看一下") && g3.rc == 0,
        &[&g1, &g2, &g3],
    );
    t.env("KIT_TAB", "t2");
    t.env("KIT_TASKS_HERE", "1");
    let fr = t.kit_out(&["task", "stopcheck"]);
    t.unenv("KIT_TASKS_HERE");
    let near = t.kit_out(&["task", "stopcheck"]);
    t.unenv("KIT_TAB");
    t.check("claude-task: another machine's cell reads its setting from the cards' machine's stopcheck; not shown to one here", fr.has("（#1 行動 #2：一般，用 haiku 2）") && !near.has("haiku"), &[&fr, &near]);

    // ---------- the stop: restarted into it, told to go on ----------
    let stop = "{\"stop_hook_active\":false}";
    let o = hook(t, "t1", "task stopcheck --hook", stop);
    t.check(
        "claude-task: the stop of a cell whose next action wants sonnet: not asked to go on, its restart queued, its own setting kept",
        o.is_empty() && tsv(t, "claude.task") == "sonnet -" && tsv(t, "claude.back") == "opus" && tsv(t, "claude.model").is_empty()
            && rows(t).contains(&format!("t1\tclaude\t任務指定用 sonnet（任務 #1 行動 #1）\t{p1}")),
        &[&o, &rows(t), &t.read(conf.join("tabs/t1/tab.tsv"))],
    );
    let now0 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let patrol = |t: &mut Ctx, at: i64| {
        t.w(&log, "");
        t.env("KIT_RS_NOW", (now0 + at).to_string());
        let o = t.kit_capped(240, &["office", "patrol"]);
        t.unenv("KIT_RS_NOW");
        (o, t.read(&log))
    };
    let (o1, l1) = patrol(t, 5);
    let (o2, l2) = patrol(t, 30);
    t.check(
        "claude-task: the patrol restarts it into the same conversation, then tells it to go on with that action",
        l1.contains("keys t1 / e x i t enter") && l1.contains(&format!("--resume {SID}")) && tsv(t, "pid") == p2.to_string()
            && l2.contains("換好 任務 #1 行動 #1 指定的 model 或帳號了") && !l2.contains("/ e x i t"),
        &[&o1, &l1, &o2, &l2],
    );
    ctx(t, p2, "sonnet");
    let o = hook(t, "t1", "task stopcheck --hook", stop);
    t.check(
        "claude-task: on sonnet: the stop goes on with its action, the opus one said not to be started yet; no restart",
        o.contains("block") && o.contains("行動 #1 甲；") && o.contains("行動 #3 丙（指定用 opus：先不要動手") && tsv(t, "claude.task") == "sonnet -",
        &[&o],
    );
    // a message that gives an action: its setting on it; the cell on another: told to end its turn
    let w = t.kit(&["task", "act", "1", "丁", "--agent", "t2", "--model", "sonnet"]);
    let sent = t.read(&log);
    let m = "09:41 [#x #1] 行動 #3 派給你了：丙〔指定用 opus -〕";
    let (h1, h2) = (hook(t, "t1", "handoff-hook", &format!("{{\"prompt\":\"{m}\"}}")), hook(t, "t1", "handoff-hook", "{\"prompt\":\"[#x #1] 行動 #1 派給你了：甲〔指定用 sonnet -〕\"}"));
    t.check(
        "claude-task: the message that gives an action says its setting (the member's account kept); a cell on another is told not to start it",
        w.has("（用 sonnet）") && sent.contains("派給你了：丁〔指定用 sonnet 2〕") && h1.contains("這件行動指定用 opus") && !h2.contains("指定用"),
        &[&w, &sent, &h1, &h2],
    );
    // as herdr-core hands it over, two of them waiting: each in <hc from="…">, a blank line apart
    let h4 = hook(t, "t1", "handoff-hook", &format!(r#"{{"hook_event_name": "UserPromptSubmit", "prompt": "<hc from=\"t2\" channel=\"x\">好了\n看一下</hc>\n\n<hc from=\"t2\" channel=\"x\">{m}</hc>"}}"#));
    t.check("claude-task: … in herdr-core's <hc from=\"…\"> too", h4.contains("這件行動指定用 opus"), &[&h4]);
    // (#1272) when he last typed there: not a message of another cell's or kit's
    let k1 = tsv(t, "typed");
    let n1 = hook(t, "t1", "handoff-hook", "{\"prompt\":\"Another Claude session sent a message:\\n好\"}");
    let n2 = hook(t, "t1", "handoff-hook", "{\"prompt\":\"沒看到啊\"}");
    t.check("handoff-hook: \"the user just typed this\" only for his own words (#693)", !n1.contains("just typed") && n2.contains("just typed"), &[&n1, &n2]);
    let (k2, st) = (tsv(t, "typed"), t.kit(&["status", "--json"]));
    // a claude -p in that cell: its conversation is not the tab's
    t.env("KIT_RS_NOW", "4000000000");
    hook(t, "t1", "handoff-hook", "{\"session_id\":\"other-1\",\"prompt\":\"查一下\"}");
    let k3 = tsv(t, "typed");
    hook(t, "t1", "handoff-hook", &format!("{{\"session_id\":\"{SID}\",\"prompt\":\"查一下\"}}"));
    let k4 = tsv(t, "typed");
    t.unenv("KIT_RS_NOW");
    t.check("handoff-hook: a claude -p in the cell is not him, its own conversation is", k3 == k2 && k4 == "4000000000", &[&k2, &k3, &k4]);
    t.check(
        "handoff-hook: he types: when is kept, kit status --json's claude_tabs says it (talked, ms); others' messages: not",
        k1.is_empty() && !k2.is_empty() && st.has(&format!(", \"talked\": {k2}000}}")),
        &[&k1, &k2, &st],
    );

    // ---------- done: the next one's, then its own ----------
    t.env("KIT_TAB", "t1");
    t.kit(&["task", "act", "1", "1", "done", "--proof", "#1 跑過了，看到對的結果"]);
    t.unenv("KIT_TAB");
    let o = hook(t, "t1", "task stopcheck --hook", stop);
    let r = rows(t);
    t.check("claude-task: its sonnet one done: on to the opus one", o.is_empty() && tsv(t, "claude.task") == "opus -" && r.contains("任務指定用 opus（任務 #1 行動 #3）"), &[&o, &r]);
    t.env("KIT_TAB", "t1");
    t.kit(&["task", "act", "1", "3", "done", "--proof", "#1 跑過了，看到對的結果"]);
    t.unenv("KIT_TAB");
    hook(t, "t1", "task stopcheck --hook", stop);
    let r = rows(t);
    t.check(
        "claude-task: nothing left with a setting: back to its own (the family it had before), told nothing",
        tsv(t, "claude.task").is_empty() && tsv(t, "claude.back") == "opus" && r.contains("換回來") && !conf.join("relaunch/.task-t1").exists(),
        &[&r, &t.read(conf.join("tabs/t1/tab.tsv"))],
    );
    ctx(t, p2, "opus"); // (as after that restart)
    t.w(conf.join("relaunch.tsv"), "");
    hook(t, "t1", "task stopcheck --hook", stop);
    hook(t, "t1", "task stopcheck --hook", stop);
    t.check("claude-task: on its own again: nothing kept of it", tsv(t, "claude.back").is_empty(), &[&t.read(conf.join("tabs/t1/tab.tsv"))]);
    // ---------- told that its restart is held (#1034, a machine with no patrol timer): keep stays for it, and tells it at once ----------
    let mark = |x: &str| conf.join(format!("relaunch/.task-{x}"));
    t.w(mark("t1"), format!("1\t3\t{now0}\t{now0}\t0\t1\n"));
    t.w(mark("t9"), format!("1\t3\t{now0}\t0\t0\t0\n")); // (its tab closed)
    t.w(conf.join("relaunch.tsv"), format!("t1\tclaude\t任務指定用 sonnet（任務 #1 行動 #3）\t{p2}\n"));
    t.w(hs.join("get-t1"), get(p2, "claude").replace("\"idle\"", "\"working\""));
    t.w(&log, "");
    let kp = t.kit_capped(8, &["claude-token", "keep"]);
    let (l0, m0) = (t.read(&log), (mark("t1").exists(), mark("t9").exists()));
    let _ = std::fs::remove_dir_all(conf.join("relaunch/.keep-on"));
    // (restarted by then: another program, no row of its)
    t.w(conf.join("relaunch.tsv"), "");
    t.w(hs.join("get-t1"), get(p2, "claude"));
    let (o1, l1) = patrol(t, 20);
    let (o2, l2) = patrol(t, 40);
    t.check(
        "claude-task: told that it is held: kit claude-token keep goes on for it, a closed tab's mark goes; restarted: told at once to go on, once (#1034)",
        kp.rc != 0 && m0 == (true, false) && !l0.contains("換好") && l1.contains("換好 任務 #1 行動 #3 指定的 model 或帳號了") && !l2.contains("換好"),
        &[&kp, &format!("{m0:?}"), &l0, &o1, &l1, &o2, &l2],
    );
    let _ = std::fs::remove_file(mark("t1"));
    // ---------- idle on sonnet when another cell marks its action done: the patrol takes it back ----------
    t.kit(&["task", "act", "1", "己", "--agent", "t1", "--model", "sonnet"]);
    let was = t.read(conf.join("tabs/t1/tab.tsv"));
    t.w(conf.join("tabs/t1/tab.tsv"), was.replace("claude.task\t\n", "claude.task\tsonnet -\n").replace("claude.back\t\n", "claude.back\topus\n"));
    ctx(t, p2, "sonnet");
    t.w(hs.join("get-t1"), get(p2, "claude"));
    let (o1, l1) = patrol(t, 4000);
    let (k1, r1) = (tsv(t, "claude.task"), rows(t));
    t.env("KIT_TAB", "t2");
    let dn = t.kit(&["task", "act", "1", "5", "done", "--proof", "#1 跑過了，看到對的結果"]);
    t.unenv("KIT_TAB");
    let (o2, l2) = patrol(t, 4300);
    t.check(
        "claude-task: idle on sonnet, its action still open: left there; marked done by another cell: the patrol queues the way back",
        k1 == "sonnet -" && !r1.contains("t1\t") && dn.rc == 0 && tsv(t, "claude.task").is_empty() && tsv(t, "claude.back") == "opus" && (rows(t).contains("換回來") || l2.contains("keys t1 / e x i t")),
        &[&o1, &l1, &r1, &dn, &o2, &l2, &rows(t), &t.read(conf.join("tabs/t1/tab.tsv"))],
    );
    t.w(conf.join("relaunch.tsv"), "");
    ctx(t, p2, "opus");
    // ---------- a cell that cannot be on it: said on the card once, its action done as it is ----------
    t.w(conf.join("tabs/t4/tab.tsv"), "agent\tcx\ntool\tcodex\n");
    t.w(hs.join("get-t4"), get(p2, "codex"));
    let a4 = t.kit(&["task", "act", "1", "戊", "--agent", "t4", "--model", "sonnet"]);
    t.kit(&["task", "set", "1", "claude", "t2", "--account", "3"]);
    t.w(conf.join("tabs/t2/tab.tsv"), format!("agent\tqa\ntool\tclaude\npid\t{p2}\n"));
    let o4 = hook(t, "t4", "task stopcheck --hook", stop);
    let o2 = hook(t, "t2", "task stopcheck --hook", stop);
    let mut j = t.kit_out(&["task", "show", "1", "--json"]);
    for _ in 0..40 {
        if j.has("不是 Claude") && j.has("沒有第 3 份") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
        j = t.kit_out(&["task", "show", "1", "--json"]);
    }
    hook(t, "t4", "task stopcheck --hook", "{\"stop_hook_active\":true}");
    std::thread::sleep(std::time::Duration::from_millis(500));
    let x = t.kit(&["task", "show", "1"]);
    // that account is here now; a message that only talks about a mark
    t.w(conf.join("secret/claude-oauth-3"), "sk-ant-oat01-testTHIRDDxxxxyyyyzzzz0000111122223333444455556666777788889999aaaabbbb");
    let h3 = hook(t, "t1", "handoff-hook", "{\"prompt\":\"[#x #1] 看到〔指定用 opus -〕會停下來\"}");
    hook(t, "t2", "task stopcheck --hook", stop);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let j2 = t.kit_out(&["task", "show", "1", "--json"]);
    t.check(
        "claude-task: a Codex cell, an account not on this machine: the card says why, once; the action is not held back; another setting: said no more",
        a4.rc == 0 && o4.contains("戊") && !o4.contains("先不要動手") && !o2.contains("第 3 份")
            && j.has("\"claude_cant\": \"這格是 codex，不是 Claude\"") && j.has("\"claude_cant\": \"這台沒有第 3 份帳號\"")
            && x.text().matches("t4 換不了：這格是 codex").count() == 1 && x.has("，換不了 model 或帳號：這台沒有第 3 份帳號")
            && !h3.contains("指定用") && !j2.has("\"claude_cant\": \"這台沒有第 3") && j2.has("不是 Claude\""),
        &[&a4, &o4, &o2, &j, &x, &j2],
    );
    for k in &mut kids {
        let _ = k.kill();
        let _ = k.wait();
    }
}
