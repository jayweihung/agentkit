//! status, hold, decisions, approve, pending answer's --check, task stopcheck --hook, handoff-hook, codex-guard on Windows
//! (tests/ps/win-same-a.ps1; #291 action 174 A): what it compared with kit.ps1 is the gold now, what not one second to the next
//! is the same made so first; what kit.ps1 did not do, written out here.
use super::win_same::{go, rm, same, shown};
use super::win_same_d::like;
use crate::ctx::{Ctx, Out2};
use std::path::Path;

/// each run of digits after every KEY in S: T
fn digits_out(s: &str, key: &str) -> String {
    let (mut r, mut s) = (String::new(), s);
    while let Some(i) = s.find(key) {
        let j = i + key.len();
        let n = s[j..].bytes().take_while(u8::is_ascii_digit).count();
        r += &s[..j];
        r += if n > 0 { "T" } else { "" };
        s = &s[j + n..];
    }
    r + s
}
/// the days in every "N 天前" out: they grow a day each day (decisions.log's times are fixed, signed)
fn days_out(s: &str) -> String {
    let v: Vec<&str> = s.split(" 天前").collect();
    let mut r = String::new();
    for (i, p) in v.iter().enumerate() {
        let k = p.trim_end_matches(|c: char| c.is_ascii_digit());
        r += k;
        if i + 1 < v.len() {
            r += if k.len() < p.len() { "N 天前" } else { " 天前" };
        }
    }
    r
}
/// kit status --json: when, the hash of it all (its paths are this run's) out
fn status(t: &mut Ctx, label: &str, args: &[&str]) {
    let mut o = t.kit2(args);
    o.out = digits_out(&o.out, "\"at\": ");
    if let Some(i) = o.out.find("\"hash\": \"") {
        let i = i + 9;
        let n = o.out[i..].find('"').unwrap_or(0);
        o.out.replace_range(i..i + n, "HASH");
    }
    same(t, label, &o, "");
}
fn json_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}
/// sha1 of S, its first 16 letters, in capitals
fn sha16(s: &str) -> String {
    kit_rs::sha::sha1(s.as_bytes())[..8].iter().map(|b| format!("{b:02X}")).collect()
}
/// a hook: IN on stdin
fn hook(t: &mut Ctx, input: impl AsRef<[u8]>, args: &[&str]) -> Out2 {
    t.kit2_in(input.as_ref(), args)
}
fn gold_in(t: &mut Ctx, label: &str, o: &Out2, after: &str) {
    t.gold(&format!("same (stdin): {label}"), &shown(t, o, after));
}

pub fn run(t: &mut Ctx) {
    if !t.win() {
        return t.skip("Windows only");
    }
    let (d, team, h) = (t.dir(), t.dir().join("team"), t.home());
    let s = |p: &Path| p.display().to_string();
    let src = t.team();
    t.kit(&["init", &src]);
    let c = h.join(".config/agentkit");

    // ---------- status ----------
    status(t, "status --json", &["status", "--json"]);
    status(t, "status --json --lite --fields self,tasks,pending", &["status", "--json", "--lite", "--fields", "self,tasks,pending"]);
    status(t, "status --json --fields sources,approvals", &["status", "--json", "--fields", "sources,approvals"]);
    status(t, "status --json --with patrol", &["status", "--json", "--with", "patrol", "--fields", "self"]);
    for w in [&["status"][..], &["status", "--fields"], &["status", "--json", "--fields", "nope"], &["status", "--json", "--with", "x"], &["status", "--json", "--with"], &["status", "--json", "--since-hash"], &["status", "--json", "--bogus"]] {
        go(t, &format!("usage: {}", w.join(" ")), w);
    }
    super::api::packed(t);
    status(t, "status --since-hash: another", &["status", "--json", "--since-hash", "abc"]);
    let o = t.kit_out(&["status", "--json", "--since-hash", "x"]);
    let hh = o.text().split("\"hash\": \"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
    t.check("status --since-hash: a hash to give back (test setup)", hh.len() == 16 && hh.bytes().all(|b| b.is_ascii_hexdigit()), &[&o]);
    status(t, "status --since-hash: the same", &["status", "--json", "--since-hash", &hh]);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    t.w(&c.join("relaunch.tsv"), format!("home/t1\tclaude\tplugin x\t{}\nhome/t2\tcodex\trule y\t999999\nhome/t3\tomp\tthree\nhome/t4\tclaude\tno pid\t\n", std::process::id()));
    t.w(&c.join("compact.tsv"), format!("home/t1\tqueued\t{now}\nhome/t2\tdone\t1\n"));
    status(t, "status: relaunch, compact", &["status", "--json", "--fields", "relaunch,compact"]);
    let oc = c.join("office.conf");
    t.w(&oc, "hold=00:00-23:59 1-7\n");
    status(t, "status: hold= all day", &["status", "--json", "--fields", "relaunch"]);
    t.w(&oc, "hold=soon\n");
    status(t, "status: hold= not read", &["status", "--json", "--fields", "relaunch"]);
    rm(&oc);

    // approvals (machine.yaml approvals=, signers=): a list not signed, then one signed with ssh-keygen (where it is)
    let my = c.join("machine.yaml");
    let m0 = t.read(&my);
    let ap = d.join("appr");
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let list = |n: u32, more: &str| format!("serial: {n}\nteam {commit}\n{more}");
    t.w(&ap.join("approved.txt"), list(7, "# x y\n"));
    let (a, sg) = (s(&ap), format!("{}/signers", s(&ap)));
    t.w(&my, format!("{m0}approvals: {a}\nsigners: {sg}\n"));
    status(t, "status: approvals, no signature", &["status", "--json"]);
    if t.run("ssh-keygen", &["-?"]).rc >= 0 {
        // (a key with no passphrase; the list signed with it)
        t.run("ssh-keygen", &["-q", "-t", "ed25519", "-N", "", "-f", &s(&ap.join("key"))]);
        let sign = |t: &mut Ctx, at: &Path| {
            t.run("ssh-keygen", &["-Y", "sign", "-f", &s(&at.join("key")), "-n", "agentkit", &s(&at.join("approved.txt"))]);
        };
        let who = format!("tester {}\n", t.read(&ap.join("key.pub")).trim());
        t.w(&ap.join("signers"), &who);
        sign(t, &ap);
        t.check("approvals signed (test setup)", ap.join("approved.txt.sig").exists(), &[]);
        status(t, "status: approvals, signed", &["status", "--json"]);
        t.w(&ap.join("approved.txt"), list(8, ""));
        status(t, "status: approvals, changed after it was signed", &["status", "--json"]);
        // a folder with & and a blank (cmd would cut ssh-keygen's words there): signed again there
        let aq = d.join("a & b");
        std::fs::create_dir_all(&aq).unwrap();
        for x in ["key", "key.pub"] {
            std::fs::copy(ap.join(x), aq.join(x)).unwrap();
        }
        t.w(&aq.join("signers"), &who);
        t.w(&aq.join("approved.txt"), list(9, ""));
        sign(t, &aq);
        let q = s(&aq);
        t.w(&my, format!("{m0}approvals: '{q}'\nsigners: '{q}\\signers'\n"));
        let o = t.kit_out(&["status", "--json", "--fields", "approvals"]);
        t.check("status: approvals in a folder with & and a blank: valid (kit-rs.exe)", o.has("\"approvals\": {\"serial\": 9, \"used\": ") && o.has("\"valid\": true}"), &[&o]);
    }
    t.w(&my, &m0);

    // ---------- hold ----------
    let st = c.join("state.tsv");
    let s0 = t.read(&st);
    let held = |t: &mut Ctx| -> String {
        // (a held line's time)
        t.read(&st).lines().map(|l| if like(l, "held\t…\t§") { format!("{}\tT\n", l.rsplit_once('\t').unwrap().0) } else { format!("{l}\n") }).collect()
    };
    for w in [
        &["hold", "skill", "gerrit-workflow"][..],
        &["hold", "rule", "security", "--off"],
        &["hold"],
        &["hold", "skill"],
        &["hold", "skill", ""],
        &["hold", "thing", "x"],
        &["hold", "skill", "x", "--of"],
        &["hold", "skill", "nope"],
        &["hold", "skill", "..\\x"],
        &["hold", "skill", "gerrit-workflow."],
    ] {
        let off = w.contains(&"--off");
        t.w(&st, if off { format!("{s0}held\trule:security\t5\n") } else { s0.clone() });
        let o = t.kit2(w);
        let a = held(t);
        let label = match w {
            _ if off => "hold rule --off".into(),
            [_, _, "gerrit-workflow"] => "hold skill".into(),
            _ => format!("hold: {}", w.join(" ")),
        };
        same(t, &label, &o, &a);
    }
    t.w(&st, &s0);
    rm(&my);
    let o = t.kit2(&["hold", "skill", "gerrit-workflow"]);
    let a = held(t);
    same(t, "hold: no machine.yaml", &o, &a);
    t.w(&my, &m0);
    t.w(&st, &s0);

    // ---------- decisions verify ----------
    let spub = "BCr68IH9reNoM5LoYHqp0riE0WxIOBhgmKMsQCS53RJpUCsCI9f01kNL86AtzYZBnT3rdcNN2mkJGDHUB9G7uA4=";
    let ssig = "MEYCIQCbit6UHyiup6VWWseZbB4d1wNW8oFiqYqHGruGuROMHAIhAOMvNO2zz3uGoMv85uyVpGfdWLK20a4tFBFHGzVysvIK";
    let dl = c.join("decisions.log");
    let good = format!("1765000000\ts1\t要你同意：買 100 股\t買\tmac1\t\t\t-\t{ssig}\tterminal\t\n");
    t.w(
        &dl,
        format!("{good}1765000001\ts2\tq2\t不買\tmac1\t\t\t-\t{ssig}\tterminal\t\n1765000002\ts3\tq3\t好\tmac1\t\t\t-\t\tterminal\t\n1765000003\ts4\tq4\t好\tmac1\t\t\t-\tAAAA\tterminal\t\n1765000004\ts5\tq5\t好\tmac1\t\t\t-\tMEQCIA==\tterminal\t\nnot a decision\n"),
    );
    let v = ["decisions", "verify"];
    let cwd = d.join("cwd");
    std::fs::create_dir_all(&cwd).unwrap();
    t.cd(&cwd);
    let mut o = t.kit2(&[v[0], v[1], "--pub", spub]);
    o.out = days_out(&o.out);
    same(t, "decisions verify --pub", &o, "");
    go(t, "decisions verify --pub --json", &[v[0], v[1], "--pub", spub, "--json"]);
    go(t, "decisions verify: no key", &v);
    let pf = h.join(".config/herdr-app/sign/pub.txt");
    t.w(&pf, format!("{spub}\r\n"));
    go(t, "decisions verify: pub.txt (not pinned)", &[v[0], v[1], "--json"]);
    let mut o = t.kit2(&[v[0], v[1], "--pub", &format!("@{}", s(&pf))]);
    o.out = days_out(&o.out);
    same(t, "decisions verify --pub @file", &o, "");
    go(t, "decisions verify: a key not on the curve", &[v[0], v[1], "--pub", &format!("B{}=", "A".repeat(86)), "--json"]);
    for w in [&["decisions"][..], &["decisions", "x"], &["decisions", "verify", "--bogus"], &["decisions", "verify", "--pub"], &["decisions", "verify", "--pub", "xyz", "--json"], &["decisions", "verify", "--pub", "@nofile", "--json"], &["decisions", "verify", "--pub", "B*"]] {
        go(t, &format!("decisions: {}", w.join(" ")), w);
    }
    t.w(&dl, &good);
    go(t, "decisions verify: all good", &[v[0], v[1], "--pub", spub]);
    rm(&dl);
    go(t, "decisions verify: none", &[v[0], v[1], "--pub", spub]);

    // ---------- pending answer 做好了 with a --check (Windows PowerShell runs it, 10 s at most) ----------
    let pd = c.join("notes/pending");
    // (the decision's id, question and answer)
    let said = |t: &mut Ctx| -> String {
        let l = t.read(&dl);
        l.split('\t').skip(1).take(3).collect::<Vec<_>>().join(",")
    };
    let ask = |t: &mut Ctx, check: &str| {
        rm(&pd);
        rm(&dl);
        t.w(&pd.join("ck"), format!("\n\n\n1765000000\n要你做：裝好它\n\nt8\nqa\n做好了\n\tcheck\t{check}\n\tcheckwhat\t裝好了\n"));
        t.w(&c.join("ctx/checks/ck"), super::rs::g::check_kept("ck", check, ""));
    };
    let slow = "Write-Progress -Activity a -Status b; Write-Output \"還沒裝\"; exit 3";
    for (label, check, json) in [
        ("the check passes", "exit 0", false),
        ("the check says why not", "Write-Output \"還沒裝\"; exit 3", true),
        ("a check that shows progress first: why is its last line, not PowerShell's CLIXML", slow, true),
        ("a check past 10 s", "Start-Sleep 20", false),
    ] {
        ask(t, check);
        let mut w = vec!["pending", "answer", "ck", "做好了"];
        w.extend(json.then_some("--json"));
        let o = t.kit2(&w);
        let q = pd.join("ck");
        let mut a = if q.exists() { t.read(&q) } else { "gone".into() };
        for k in ["pass", "fail", "timeout", "ok", "no"] {
            a = digits_out(&a, &format!("\tcheckres\t{k}\t"));
        }
        a = format!("{a}|{}", said(t));
        same(t, &format!("pending answer 做好了: {label}"), &o, &a);
    }
    ask(t, slow);
    let o = t.kit(&["pending", "answer", "ck", "做好了", "--json"]);
    t.check("pending answer 做好了: progress in the check, why says 還沒裝 (kit-rs.exe)", o.has("還沒裝") && !o.has("<Objs"), &[&o]);
    rm(&pd);
    rm(&dl);

    // ---------- approve (Windows never signs) ----------
    go(t, "approve", &["approve"]);
    go(t, "approve x --yes", &["approve", "x", "--yes"]);

    // ---------- task stopcheck --hook ----------
    let (td, tab) = (c.join("notes/tasks"), c.join("tabs/t9/tab.tsv"));
    let stop = ["task", "stopcheck", "--hook"];
    // a card with an action left for t9's agent
    let card = |t: &mut Ctx| {
        rm(&td);
        rm(&c.join("tabs/t9"));
        t.w(&tab, "agent\tdev\n");
        t.w(&td.join("1.tsv"), "1765000000\tnew\tdev\tt9\t做一件事\tqa\n1765000001\ttake\tdev\tt9\t\t\n1765000002\tact\tdev\tt9\t寫測試\t\n");
    };
    let tr = |t: &mut Ctx| digits_out(&t.read(&tab), "stopat\t");
    t.env("HC_TERMINAL_ID", "t9");
    card(t);
    let o = hook(t, "{}", &stop);
    let a = tr(t);
    gold_in(t, "stopcheck --hook: an action left (blocked)", &o, &a);
    card(t);
    t.w(&tab, "agent\tdev\nstopcheck\t1:act:1\n");
    let o = hook(t, "{}", &stop);
    let a = tr(t);
    gold_in(t, "stopcheck --hook: blocked once", &o, &a);
    card(t);
    let o = hook(t, "{\"stop_hook_active\": true}", &stop);
    let a = tr(t);
    gold_in(t, "stopcheck --hook: stop_hook_active", &o, &a);
    card(t);
    rm(&td);
    let o = hook(t, "{}", &stop);
    let a = tr(t);
    gold_in(t, "stopcheck --hook: nothing left", &o, &a);
    // its last words name two questions (Said-Nudge): the transcript
    let last = "還在等你：q-one 和 q-two";
    let f = d.join("tr.jsonl");
    t.w(&f, format!("{{\"type\":\"assistant\",\"message\":{{\"role\":\"assistant\",\"content\":[{{\"type\":\"text\",\"text\":\"{last}\"}}]}}}}\n"));
    let input = format!("{{\"transcript_path\": {}}}", json_str(&s(&f)));
    for once in [false, true] {
        card(t);
        rm(&td);
        for q in ["q-one", "q-two"] {
            t.w(&pd.join(q), format!("\n\n\n1765000000\n要你同意：{q}\n\nt8\nqa\n"));
        }
        if once {
            // (sha1 of LAST, its first 16 letters in capitals: what the first told leaves)
            t.w(&tab, "agent\tdev\nsaidnudge\tSHA1\n".replace("SHA1", &sha16(last)));
        }
        let o = hook(t, &input, &stop);
        let a = format!("{}|{}", tr(t), if pd.join("q-one").exists() { "q" } else { "" });
        gold_in(t, if once { "stopcheck --hook: Said-Nudge once" } else { "stopcheck --hook: question names (Said-Nudge)" }, &o, &a);
    }
    rm(&pd);
    // a --default whose time came: answered (Pend-Expire), quietly
    card(t);
    rm(&td);
    rm(&dl);
    t.w(&pd.join("old"), "\n\n\n1765000000\n要你同意：old\n\nt8\nqa\n\tdefault\t好\n\tauto\t1765000100\n");
    let o = hook(t, "{}", &stop);
    let a = format!("{}|{}|{}", tr(t), pd.join("old").exists(), said(t));
    gold_in(t, "stopcheck --hook: a --default whose time came", &o, &a);
    t.unenv("HC_TERMINAL_ID");
    for p in [&td, &c.join("tabs/t9"), &pd] {
        rm(p);
    }

    // ---------- handoff-hook: omp's and Codex's sessions ----------
    let os = h.join(".omp/agent/sessions/x/2026-12-12T10-00-00-000Z_s1.jsonl");
    t.w(
        &os,
        format!(
            "{{\"type\":\"session\",\"cwd\":\"C:/x\"}}\n{{\"type\":\"message\",\"message\":{{\"role\":\"assistant\",\"provider\":\"anthropic\",\"model\":\"claude-sonnet-4\",\"usage\":{{\"input\":160000,\"cacheRead\":5000,\"cacheWrite\":0}},\"stopReason\":\"stop\"}}}}\n{{\"type\":\"message\",\"message\":{{\"role\":\"toolResult\",\"content\":[{{\"type\":\"text\",\"text\":\"{}\"}},{{\"type\":\"image\",\"data\":\"zz\"}}]}},\"details\":{{\"text\":\"{}\"}}}}\n",
            "x".repeat(4000),
            "y".repeat(900)
        ),
    );
    let cx = h.join(".codex/sessions/2026/12/12/rollout-2026-12-12T10-00-00-s2.jsonl");
    let tokens = |n: u32| format!("{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"last_token_usage\":{{\"total_tokens\":{n}}},\"model_context_window\":200000}}}}}}\n");
    t.w(&cx, tokens(190000));
    let (k1, k2) = (c.join("ctx/handoff-s1"), c.join("ctx/handoff-s2"));
    let hin = |id: &str, f: &str| format!("{{\"session_id\":\"{id}\",\"transcript_path\":{},\"prompt\":\"[x] go on\"}}", json_str(f));
    for (label, id, f) in [
        ("omp, 85%", "s1", s(&os)),
        ("omp, told already", "s1", s(&os)),
        ("omp, / in its path", "s1", s(&os).replace('\\', "/")),
        ("Codex, 95%", "s2", s(&cx)),
        ("Codex, below 80 (its mark gone)", "s2", s(&cx)),
        ("no file", "s1", format!("{}/.omp/agent/sessions/none.jsonl", s(&h))),
    ] {
        rm(&k1);
        rm(&k2);
        if label == "omp, told already" {
            t.w(&k1, "80\n");
        }
        if label.starts_with("Codex, below") {
            t.w(&k2, "90\n");
            t.w(&cx, tokens(1000));
        }
        let o = hook(t, hin(id, &f), &["handoff-hook"]);
        let a = format!("{}|{}", t.read(&k1), t.read(&k2));
        gold_in(t, &format!("handoff-hook: {label}"), &o, &a);
    }

    // ---------- codex-guard ----------
    let cg = |tool: &str, cmd: &str| format!("{{\"tool_name\":\"{tool}\",\"tool_input\":{{\"command\":{}}}}}", json_str(cmd));
    let rd = c.join("ctx/required-deny.txt");
    let g = ["codex-guard"];
    t.w(&rd, "Bash(git push:*)\n");
    let o = hook(t, cg("Bash", "ls && git push origin"), &g);
    gold_in(t, "codex-guard: required-deny.txt", &o, "");
    rm(&rd);
    let o = hook(t, cg("Bash", "ls"), &g);
    gold_in(t, "codex-guard: from the sources (kit.yaml)", &o, "");
    t.env("KIT_CODEX_DENY", "Bash(rm:*)");
    t.env("KIT_CODEX_ONLY", "Bash,Edit");
    for (label, tool, cmd) in [("KIT_CODEX_DENY", "Bash", "rm -rf x"), ("KIT_CODEX_ONLY, a new file", "apply_patch", "*** Begin Patch\n*** Add File: a"), ("allowed", "Bash", "git status")] {
        let o = hook(t, cg(tool, cmd), &g);
        gold_in(t, &format!("codex-guard: {label}"), &o, "");
    }
    t.unenv("KIT_CODEX_DENY");
    t.unenv("KIT_CODEX_ONLY");
    let o = hook(t, cg("Read", "x"), &g);
    gold_in(t, "codex-guard: another tool", &o, "");
    // the team's rules there but not read: no. What Codex sent and kit cannot read: denied as 讀不懂, each; another tool: let
    // through; a machine surely without tools.only and tools.deny: let through all the same
    let ls = cg("Bash", "ls");
    let no = "\"permissionDecision\": \"deny\", \"permissionDecisionReason\": \"kit: the team's tool rules";
    let odd = "\"permissionDecision\": \"deny\", \"permissionDecisionReason\": \"kit: codex-guard 讀不懂 Codex 送來的內容（";
    let deny = "\"deny\"";
    rm(&rd);
    let o = t.kit_in(&ls, &g);
    t.check("codex-guard: the sources read, nothing denied (kit-rs.exe)", !o.has(deny), &[&o]);
    for (w, x) in [
        ("不是 JSON 物件", "not json"),
        ("不是 JSON 物件", "[]"),
        ("沒有 tool_name", "{}"),
        ("沒有 tool_name", r#"{"tool_input":{"command":"git push"}}"#),
        ("沒有 tool_name", r#"{"tool_name":5,"tool_input":{"command":"git push"}}"#),
        ("沒有 tool_input.command", r#"{"tool_name":"Bash","tool_input":{}}"#),
        ("tool_input.command 不是字串", r#"{"tool_name":"Bash","tool_input":{"command":5}}"#),
        ("tool_input.command 不是字串", r#"{"tool_name":"Bash","tool_input":{"command":null}}"#),
        ("tool_input.command 是空的", r#"{"tool_name":"apply_patch","tool_input":{"command":""}}"#),
    ] {
        let o = t.kit_in(x, &g);
        t.check(&format!("codex-guard: {w} ({x}): denied (kit-rs.exe)"), o.has(&format!("{odd}{w}），不讓它執行")), &[&o]);
    }
    let o = t.kit_in(r#"{"tool_name":"Read","tool_input":{"path":"x"}}"#, &g);
    t.check("codex-guard: another tool (Read): let through (kit-rs.exe)", !o.has(deny), &[&o]);
    let e0 = d.join("cg0");
    std::fs::create_dir_all(&e0).unwrap();
    t.env("AGENTKIT_CONFIG", &e0);
    let o = t.kit_in("not json", &g);
    t.unenv("AGENTKIT_CONFIG");
    t.check("codex-guard: no tools.only, no tools.deny here: not JSON let through (kit-rs.exe)", !o.has(deny), &[&o]);
    // a UTF-8 BOM in front: read past it (before, codex-guard and sendcheck read nothing and let it all through)
    let bom = |x: &str| format!("\u{feff}{x}");
    t.w(&rd, "Bash(git push:*)\n");
    let o = t.kit_in(&bom(&cg("Bash", "ls && git push origin")), &g);
    t.check("codex-guard: a BOM in front, git push: denied by tools.deny, not as 讀不懂 (kit-rs.exe)", o.has("kit: Bash(git push:*) is not allowed (tools.deny)"), &[&o]);
    let o = t.kit_in(&bom(&cg("Bash", "git status")), &g);
    t.check("codex-guard: a BOM in front, git status: not denied (kit-rs.exe)", !o.has(deny), &[&o]);
    rm(&rd);
    for m in ["--deny", "--hook"] {
        let o = t.kit_in(&bom(&cg("Bash", "claude plugin install foo")), &["task", "sendcheck", m]);
        t.check(&format!("task sendcheck {m}: a BOM in front, claude plugin install: denied (kit-rs.exe)"), o.has(deny), &[&o]);
    }
    t.w(&my, format!("{m0}not yaml here\n"));
    let o = t.kit_in(&ls, &g);
    t.check("codex-guard: machine.yaml with an error: denied", o.has(no), &[&o]);
    t.w(&my, &m0);
    let ky = team.join("kit.yaml");
    let ky0 = t.read(&ky);
    t.w(&ky, format!("{ky0}  oops\n bad: [\n"));
    let o = t.kit_in(&ls, &g);
    t.check("codex-guard: a source's kit.yaml with an error: denied", o.has(no), &[&o]);
    t.w(&ky, &ky0);
    let lk = locked(&ky);
    let o = t.kit_in(&ls, &g);
    drop(lk);
    t.check("codex-guard: a source's kit.yaml it cannot read (locked): denied", o.has(no), &[&o]);
    t.w(&rd, "Bash(git push:*)\n");
    let lk = locked(&rd);
    let o = t.kit_in(&ls, &g);
    drop(lk);
    t.check("codex-guard: ctx/required-deny.txt it cannot read (locked): denied", o.has(no), &[&o]);
    rm(&rd);
}

/// F open, no one else let in (Windows' sharing)
fn locked(f: &Path) -> std::fs::File {
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut o, 0);
    o.open(f).unwrap()
}
