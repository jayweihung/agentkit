//! kit agents --open --json: this machine's open agents, who waits for you, what still runs (kit 0.16.0, kit api 1.21)
//! (tests/sh/open.sh, tests/ps/open.ps1). A fake hc (ls, get from files); the agents are sleeps (one with a background shell
//! under it, as Claude Code's and Codex's look in ps); what they said in the reply hook's files (Claude Code) or their own
//! (omp's session, Codex's rollouts). Windows: the hook's files only (the ps section's part).
use crate::ctx::Ctx;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Child, Command, Stdio};

#[cfg(unix)]
fn chmod_x(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
}
#[cfg(not(unix))]
fn chmod_x(_: &Path) {}
fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}
/// date -u +%Y-%m-%dT%H:%M:%S.000Z of MS
fn utc(ms: i64) -> String {
    let (s, d) = (ms / 1000 % 86400, ms / 86_400_000);
    // (days to a date: H. Hinnant's civil_from_days)
    let z = d + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{day:02}T{:02}:{:02}:{:02}.000Z", s / 3600, s / 60 % 60, s % 60)
}
/// each agent of kit agents --open --json: its address's JSON text -> its leaves (the path under it TAB-joined -> JSON text), in order
fn agents(s: &str) -> Vec<(String, BTreeMap<String, String>)> {
    let Ok(d) = kit_rs::json::Doc::parse(s.as_bytes()) else { return Vec::new() };
    let mut v: Vec<(String, BTreeMap<String, String>)> = Vec::new();
    let mut at: BTreeMap<String, usize> = BTreeMap::new();
    for l in String::from_utf8_lossy(&d.leaves()).lines() {
        let Some((p, val)) = l.rsplit_once('\t') else { continue };
        let Some(r) = p.strip_prefix("agents\t") else { continue };
        let (i, k) = r.split_once('\t').unwrap_or((r, ""));
        let n = *at.entry(i.to_string()).or_insert_with(|| {
            v.push((String::new(), BTreeMap::new()));
            v.len() - 1
        });
        if k == "address" {
            v[n].0 = val.to_string();
        }
        v[n].1.insert(k.to_string(), val.to_string());
    }
    v
}
fn get<'a>(a: &'a [(String, BTreeMap<String, String>)], addr: &str) -> BTreeMap<String, String> {
    a.iter().find(|x| x.0 == format!("\"{addr}\"")).map(|x| x.1.clone()).unwrap_or_default()
}
/// a's waiting: {} for null, else its keys -> JSON texts
fn waiting(a: &BTreeMap<String, String>) -> Option<BTreeMap<String, String>> {
    if a.get("waiting").map(String::as_str) == Some("null") {
        return None;
    }
    Some(a.iter().filter_map(|(k, v)| Some((k.strip_prefix("waiting\t")?.to_string(), v.clone()))).collect())
}
fn w3(since: i64, hot: bool, why: &str) -> Option<BTreeMap<String, String>> {
    Some([("since", since.to_string()), ("hot", hot.to_string()), ("why", format!("\"{why}\""))].into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
fn val<'a>(a: &'a BTreeMap<String, String>, k: &str) -> &'a str {
    a.get(k).map(String::as_str).unwrap_or("")
}

pub fn run(t: &mut Ctx) {
    let (td, h) = (t.dir(), t.home());
    let fh = td.join("fakehc");
    t.env("FH", &fh);
    let now = now_ms();
    let (m1, m3) = (now - 60000, now - 11 * 60000);
    let c = h.join(".cache/nvim-jay");
    if t.win() {
        let _ = std::fs::remove_file(t.bin().join("hc.cmd"));
        t.w(&t.bin().join("hc.cmd"),
            "@if \"%~1\"==\"ls\" (type \"%FH%\\ls.json\" & exit /b 0)\r\n@if \"%~1\"==\"get\" if exist \"%FH%\\get-%~2.json\" (type \"%FH%\\get-%~2.json\" & exit /b 0)\r\n@exit /b 1\r\n",
        );
        t.w(&fh.join("ls.json"), "{\"terminals\":[{\"address\":\"t1\",\"agent\":\"claude-code\",\"cwd\":\"/x\",\"state\":\"live\",\"status\":\"done\"},{\"address\":\"t3\",\"agent\":\"claude-code\",\"cwd\":\"/x\",\"state\":\"live\",\"status\":\"blocked\"},{\"address\":\"t4\",\"agent\":\"claude-code\",\"cwd\":\"/x\",\"state\":\"live\",\"status\":\"idle\"},{\"address\":\"m/t9\",\"agent\":\"claude-code\",\"cwd\":\"/x\",\"state\":\"live\",\"status\":\"blocked\"}]}");
        for (a, m) in [("t1", m1), ("t3", m3), ("t4", m1)] {
            t.w(&fh.join(format!("get-{a}.json")), format!("{{\"address\":\"{a}\",\"pid\":1,\"foreground\":{{\"pid\":1,\"cwd\":\"/x\"}},\"status\":{{\"app\":\"x\",\"state\":\"x\"}},\"status_ms\":{m}}}"));
        }
        t.w(&c.join("said/t1"), format!("{{\"text\":\"要推上去嗎？\",\"at\":{}}}", m1 + 1000));
        t.w(&c.join("subs/t1"), format!("{{\"at\":{now},\"list\":[{{\"id\":\"a1\",\"done\":false}}]}}"));
        t.w(&c.join("said/t4"), format!("{{\"text\":\"好了。機器到了跟我說。\",\"at\":{}}}", m1 + 1000));
        let o = t.kit_out(&["agents", "--open", "--json"]);
        let a = agents(o.text());
        let mut ad: Vec<&str> = a.iter().map(|x| x.0.trim_matches('"')).collect();
        ad.sort();
        t.check("open: kit agents --open --json: this machine's agents (not m/t9)", o.rc == 0 && ad.join(",") == "t1,t3,t4", &[&o]);
        let (a1, a3, a4) = (get(&a, "t1"), get(&a, "t3"), get(&a, "t4"));
        let w1 = waiting(&a1).unwrap_or_default();
        t.check(
            "open: done and its last words ask: waiting; its sub-agent runs: busy",
            val(&w1, "since") == m1.to_string() && val(&w1, "hot") == "false" && val(&w1, "why") == "\"要推上去嗎？\"" && val(&a1, "busy") == "\"子 agent 1 個\"",
            &[&o],
        );
        let w3_ = waiting(&a3).unwrap_or_default();
        t.check(
            "open: blocked 10 minutes: hot; idle with words that do not ask: not waiting",
            val(&w3_, "hot") == "true" && val(&w3_, "why") == "\"在等你允許或回答它（畫面上的提問）\"" && waiting(&a4).is_none() && val(&a4, "busy") == "null",
            &[&o],
        );
        return;
    }
    let hc = t.bin().join("hc");
    let _ = std::fs::remove_file(&hc);
    t.w(&hc, "#!/bin/sh\ncase $1 in\n  ls) cat \"$FH/ls.json\";;\n  get) cat \"$FH/get-$2.json\" 2>/dev/null || exit 1;;\n  *) exit 1;;\nesac\n");
    chmod_x(&hc);
    let bg = td.join("bg");
    t.w(&bg, "#!/bin/bash\nexec -a \"$1\" sleep \"$2\"\n");
    chmod_x(&bg);
    let quiet = |c: &mut Command| -> Child { c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("spawn") };
    let sleep = || quiet(Command::new("sleep").arg("300"));
    let under = |name: &str, n: &str| quiet(Command::new("bash").arg("-c").arg(format!("\"$0\" \"$1\" {n} & wait")).arg(&bg).arg(name));
    let mut p: Vec<Child> = Vec::new();
    p.push(sleep());
    p.push(under(&format!("/bin/zsh -c source {}/.claude/shell-snapshots/snapshot-zsh-1.sh && eval 'npm run dev' < /dev/null", h.display()), "301"));
    p.push(sleep());
    p.push(sleep());
    p.push(sleep());
    p.push(under("/bin/zsh -lc npm test --watch", "302"));
    p.push(sleep());
    p.push(sleep());
    let pid: Vec<u32> = p.iter().map(Child::id).collect();
    let d = td.join("w");
    for i in 1..=8 {
        std::fs::create_dir_all(d.join(i.to_string())).unwrap();
    }
    let dd = |i: u32| d.join(i.to_string()).display().to_string();
    let term = |a: &str, ag: &str, cwd: &str, st: &str| format!("{{\"address\":\"{a}\",\"agent\":\"{ag}\",\"cwd\":\"{cwd}\",\"state\":\"live\",\"status\":\"{st}\"}}");
    let terms = [
        term("t1", "claude-code", &dd(1), "done"),
        term("t2", "claude-code", &dd(2), "done"),
        term("t3", "claude-code", &dd(3), "blocked"),
        term("t4", "claude-code", &dd(4), "idle"),
        term("t5", "codex", &dd(5), "done"),
        term("t6", "codex", &dd(6), "done"),
        term("t7", "pi", &dd(7), "done"),
        term("t8", "claude-code", &dd(8), "idle"),
        term("m/t9", "claude-code", "/x", "blocked"),
        "{\"address\":\"t10\",\"cwd\":\"/x\",\"state\":\"live\",\"status\":\"idle\"}".to_string(),
    ];
    t.w(&fh.join("ls.json"), format!("{{\"terminals\":[{}]}}\n", terms.join(",")));
    let get_f = |a: &str, pid: u32, cwd: &str, st: &str, ms: i64, msg: &str| {
        t.w(&fh.join(format!("get-{a}.json")), format!("{{\"address\":\"{a}\",\"pid\":{pid},\"foreground\":{{\"pid\":{pid},\"cwd\":\"{cwd}\"}},\"status\":{{\"app\":\"x\",\"state\":\"{st}\",\"msg\":\"{msg}\"}},\"status_ms\":{ms}}}\n"))
    };
    get_f("t1", pid[0], &dd(1), "done", m1, "");
    get_f("t2", pid[1], &dd(2), "done", m1, "");
    get_f("t3", pid[2], &dd(3), "blocked", m3, "");
    get_f("t4", pid[3], &dd(4), "idle", m1, "");
    get_f("t5", pid[4], &dd(5), "done", m1, "");
    get_f("t6", pid[5], &dd(6), "done", m1, "要我繼續嗎？");
    get_f("t7", pid[6], &dd(7), "done", m1, "");
    get_f("t8", pid[7], &dd(8), "idle", m1, "");
    t.w(&c.join("said/t1"), format!("{{\"text\":\"要推上去嗎？\",\"at\":{}}}", m1 + 1000));
    t.w(&c.join("subs/t1"), format!("{{\"at\":{now},\"list\":[{{\"id\":\"a1\",\"type\":\"general-purpose\",\"done\":false}},{{\"id\":\"a2\",\"done\":true}}]}}"));
    t.w(&c.join("said/t2"), format!("{{\"text\":\"要推上去嗎？\",\"at\":{}}}", m1 + 1000));
    t.w(&c.join("said/t4"), format!("{{\"text\":\"好了。機器到了跟我說。之後有需要再告訴我。\",\"at\":{}}}", m1 + 1000));
    t.w(&c.join("said/t8"), format!("{{\"text\":\"要不要我順便改 README\",\"at\":{}}}", now - 20 * 60000));
    let r = h.join(".codex/sessions/2026/11/26");
    t.w(&r.join("rollout-2026-11-26T00-00-00-r5.jsonl"),
        format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"r5\",\"cwd\":\"{}\"}}}}\n{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"task_started\"}}}}\n{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"task_complete\",\"last_agent_message\":\"**改好了**。\\n\\n1. 要我推上去嗎\"}}}}\n", dd(5)),
    );
    t.w(&r.join("rollout-2026-11-26T00-00-01-s5.jsonl"),
        format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"s5\",\"parent_thread_id\":\"r5\",\"cwd\":\"{}\",\"agent_nickname\":\"Ada\"}}}}\n{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"task_started\"}}}}\n", dd(5)),
    );
    let om = h.join(".omp/agent/sessions/-w-7");
    t.w(&om.join("2026-11-26T00-00-00_s7.jsonl"),
        format!(
            "{{\"type\":\"session\",\"version\":3,\"id\":\"s7\",\"timestamp\":\"2026-11-26T00:00:00.000Z\",\"cwd\":\"{}\"}}\n{{\"type\":\"custom\",\"customType\":\"tool_execution_start\",\"data\":{{\"toolCallId\":\"c1\",\"toolName\":\"bash\",\"startedAt\":1,\"args\":{{\"command\":\"npm run build\\nx\"}}}}}}\n{{\"type\":\"message\",\"message\":{{\"role\":\"toolResult\",\"toolCallId\":\"c1\",\"details\":{{\"async\":{{\"state\":\"running\",\"jobId\":\"j1\",\"type\":\"bash\"}},\"timeoutSeconds\":0}},\"timestamp\":\"{}\"}}}}\n{{\"type\":\"message\",\"message\":{{\"role\":\"assistant\",\"content\":[{{\"type\":\"text\",\"text\":\"建好了，要我部署嗎？\"}}]}}}}\n",
            dd(7),
            utc(now_ms())
        ),
    );
    t.w(&om.join("2026-11-26T00-00-00_s7/sub1.jsonl"), "{\"type\":\"session_init\",\"task\":\"x\",\"agent\":\"task\"}\n");
    t.kit(&["pending", "add", "--no-task", "t", "要你同意：上線", "--id", "deploy", "--pid", &pid[3].to_string()]);
    t.check("open: kit pending add for t4's agent", h.join(".config/agentkit/notes/pending/deploy").is_file(), &[]);
    let o = t.kit_out(&["agents", "--open", "--json"]);
    let a = agents(o.text());
    let ad: Vec<&str> = a.iter().map(|x| x.0.as_str()).collect();
    let tl: Vec<&str> = a.iter().map(|x| val(&x.1, "tool")).collect();
    t.check(
        "open: kit agents --open --json: every open agent here (not m/t9 on another machine, not t10 with no agent)",
        o.rc == 0
            && ad == ["\"t1\"", "\"t2\"", "\"t3\"", "\"t4\"", "\"t5\"", "\"t6\"", "\"t7\"", "\"t8\""]
            && tl == ["\"claude\"", "\"claude\"", "\"claude\"", "\"claude\"", "\"codex\"", "\"codex\"", "\"omp\"", "\"claude\""],
        &[&o],
    );
    let ag = |x: &str| get(&a, x);
    let (a1, a2, a3, a4, a5, a6, a7, a8) = (ag("t1"), ag("t2"), ag("t3"), ag("t4"), ag("t5"), ag("t6"), ag("t7"), ag("t8"));
    t.check(
        "open: done, its last words ask (the reply hook's said file): waiting since it stopped; its sub-agent running: busy",
        waiting(&a1) == w3(m1, false, "要推上去嗎？") && val(&a1, "busy") == "\"子 agent 1 個\"",
        &[&o],
    );
    t.check(
        "open: done but its background shell still runs (Claude Code: sh -c of its shell-snapshots): not waiting, busy says what runs",
        waiting(&a2).is_none() && val(&a2, "busy") == "\"npm run dev\"",
        &[&o],
    );
    t.check(
        "open: blocked 10 minutes and more: hot",
        waiting(&a3) == w3(m3, true, "在等你允許或回答它（畫面上的提問）") && val(&a3, "busy") == "null",
        &[&o],
    );
    let w4 = waiting(&a4).unwrap_or_default();
    t.check(
        "open: idle with words that don't ask (機器到了跟我說, 之後有需要再告訴我); its kit pending waits",
        val(&w4, "why") == "\"要你同意：上線\"" && val(&w4, "since").parse::<i64>().is_ok_and(|x| x > 0) && val(&w4, "hot") == "false" && val(&a4, "busy") == "null",
        &[&o],
    );
    t.check(
        "open: Codex: its rollout's last words (by its folder), its sub-agent (parent_thread_id) running",
        waiting(&a5) == w3(m1, false, "要我推上去嗎") && val(&a5, "busy") == "\"子 agent 1 個\"",
        &[&o],
    );
    t.check(
        "open: Codex: a -lc shell still running: busy, not waiting (Herdr's message asks, but it isn't your turn)",
        waiting(&a6).is_none() && val(&a6, "busy") == "\"npm test --watch 302\"",
        &[&o],
    );
    t.check("open: omp: its bash job (async) from its session: busy, not waiting", waiting(&a7).is_none() && val(&a7, "busy") == "\"npm run build\"", &[&o]);
    t.check("open: idle, its words ask (要不要…) 20 minutes ago: hot, since then", waiting(&a8) == w3(now - 20 * 60000, true, "要不要我順便改 README"), &[&o]);
    let o = t.kit(&["agents", "--open"]);
    t.check("open: without --json: usage", o.rc != 0, &[&o]);
    let _ = std::fs::remove_file(fh.join("ls.json"));
    let o = t.kit_out(&["agents", "--open", "--json"]);
    t.check("open: hc lists nothing: agents []", o.json("agents") == "[]", &[&o]); // (python's d["agents"] == [])
    for i in [1, 5] {
        let _ = Command::new("pkill").args(["-P", &pid[i].to_string()]).status();
    }
    for mut c in p {
        let _ = c.kill();
        let _ = c.wait();
    }
}
