//! (#1536) what kit's hooks do in a cell with Codex in it, from Codex's own stdin and record (rollout-….jsonl): the same as in one
//! with Claude. What is left asked as it stops, what came said in a long turn, what a compaction loses given back, its memory.
use crate::ctx::Ctx;

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("unix only (a shell by Codex's name; Windows runs the same stop.rs and sync.rs)");
    }
    #[cfg(unix)]
    unix(t);
}
#[cfg(unix)]
fn unix(t: &mut Ctx) {
    let (d, team) = (std::fs::canonicalize(t.dir()).unwrap(), t.team());
    t.task_setup();
    let conf = std::path::PathBuf::from(t.getenv("AGENTKIT_CONFIG").unwrap());
    t.kit(&["init", &team]);
    for k in ["KIT_RS_AS_BASH", "HC_TERMINAL_ID", "KIT_TAB", "HC_SCOPE", "HC_PEER", "CLAUDECODE", "KIT_ONLY"] {
        t.unenv(k);
    }
    t.env("KIT_MID_EVERY", "0");
    // g1: GPT in Claude's place (its mark), x1: a Codex opened as such, c1: Claude's
    let sid = "01a2cd68-437d-76b3-b166-ab1624318131";
    for (x, tool) in [("g1", "codex"), ("x1", "codex"), ("c1", "claude")] {
        t.w(conf.join(format!("tabs/{x}/tab.tsv")), format!("agent\tmaker\ntool\t{tool}\ndir\t{}\n", d.display()));
    }
    t.w(conf.join("ctx/gpt-swap/g1"), format!("in\tclaude\tcodex\t{sid}\t1\tabc\tmaker\t{}\twhy\n", d.display()));
    t.kit(&["task", "new", "a card", "--channel", "c", "--goal", "g", "--bounds", "b", "--verify", "v"]);
    for x in ["g1", "x1", "c1"] {
        t.kit(&["task", "act", "1", &format!("the work of {x}"), "--agent", x]);
    }
    // (what the hook of a cell in no sandbox also starts: kit push --auto, its stamp)
    t.unenv("KIT_PUSH_AUTO");
    let stamp = conf.join("push/auto.stamp");
    let roll = d.join("rollout-2027-01-01T00-00-00-x.jsonl");
    t.w(&roll, "{\"type\":\"session_meta\",\"payload\":{}}\n");
    let hook = |t: &mut Ctx, x: &str, a: &[&str], inp: &str| {
        t.env("KIT_TAB", x);
        let o = t.kit_in(inp, a).text().to_string();
        t.unenv("KIT_TAB");
        o
    };
    let (stop, mid) = (["task", "stopcheck", "--hook"], ["task", "stopcheck", "--mid"]);
    let at = |e: &str, more: &str| format!("{{\"session_id\":\"s\",\"turn_id\":\"1\",\"hook_event_name\":\"{e}\",\"transcript_path\":\"{}\"{more}}}", roll.display());

    let mut v = vec![];
    for x in ["g1", "x1"] {
        let _ = std::fs::remove_file(&stamp);
        let (a, b) = (hook(t, x, &stop, &at("Stop", ",\"stop_hook_active\":false")), hook(t, x, &stop, &at("Stop", ",\"stop_hook_active\":true")));
        let sent = stamp.exists();
        v.push((a.contains("\"decision\": \"block\"") && a.contains(&format!("the work of {x}")) && !b.contains("block") && sent == (x == "x1"), x, a, b, sent));
    }
    t.check("codex-hooks: a stop with work left: held once, told what; from the cell in a sandbox nothing else is done on this machine", v.iter().all(|x| x.0), &[&format!("{v:#?}")]);
    // (by hand in a Claude's cell, and kit's own look at its tools: no cell's work is theirs)
    let (a, b) = (hook(t, "c1", &stop, &at("Stop", ",\"stop_hook_active\":false")), hook(t, ".", &stop, &at("Stop", ",\"stop_hook_active\":false")));
    let c = hook(t, "c1", &stop, "{\"session_id\":\"s\",\"stop_hook_active\":false}");
    t.check("codex-hooks: a Codex run in a Claude's cell is not asked for that cell's work; its Claude is", a.is_empty() && b.is_empty() && c.contains("the work of c1"), &[&a, &b, &c]);

    // in a long turn: one that came as a message is not said again
    t.kit(&["task", "act", "1", "one more", "--agent", "g1"]);
    t.w(&roll, "{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"role\":\"user\",\"content\":[{\"type\":\"input_text\",\"text\":\"[#c #1] 行動 #5 派給你了：two more\"}]}}\n");
    t.kit(&["task", "act", "1", "two more", "--agent", "g1"]);
    let (a, b) = (hook(t, "g1", &mid, &at("PostToolUse", ",\"tool_name\":\"Bash\"")), hook(t, "g1", &mid, &at("PostToolUse", ",\"tool_name\":\"Bash\"")));
    t.check("codex-hooks: in a long turn: what came since is said, once; not what came as a message", a.contains("\"additionalContext\"") && a.contains("one more") && !a.contains("two more") && b.is_empty(), &[&a, &b]);

    // as it starts: by a shell of Codex's name, the cell's own program
    let sh = d.join("fb/codex");
    std::fs::create_dir_all(d.join("fb")).unwrap();
    let bash = t.run("sh", &["-c", "command -v bash"]).text().trim().to_string();
    std::os::unix::fs::symlink(bash, &sh).unwrap();
    let k = t.kit_rs().display().to_string();
    let start = |t: &mut Ctx, x: &str, why: &str| {
        t.env("KIT_TAB", x);
        let o = t.run(&sh.display().to_string(), &["-c", &format!("sed \"s/^pid\t.*//\" '{0}' > '{0}.n'; printf 'pid\\t%s\\n' $$ >> '{0}.n'; mv '{0}.n' '{0}'; printf '%s' \"$1\" | \"$0\" sync --hook; :", conf.join(format!("tabs/{x}/tab.tsv")).display()), &k, &at("SessionStart", &format!(",\"source\":\"{why}\""))]).text().to_string();
        t.unenv("KIT_TAB");
        o
    };
    let m = conf.join("tabs/g1/memory/MEMORY.md");
    let none = start(t, "g1", "startup");
    t.w(&m, "- [one](one.md) — what was learnt\n");
    let (a, b) = (start(t, "g1", "startup"), start(t, "g1", "compact"));
    t.check("codex-hooks: as it starts: what it remembers, from the folder a Claude in that cell has; after a compaction what is left to do too",
        none.is_empty() && a.contains("what was learnt") && a.contains("tabs/g1/memory/MEMORY.md") && !a.contains("the work of g1") && b.contains("對話剛壓縮過") && b.contains("the work of g1") && b.contains("what was learnt"), &[&none, &a, &b]);
    // (a link GPT left there is not followed)
    std::fs::remove_file(&m).unwrap();
    t.w(d.join("secret"), "not to be told\n");
    std::os::unix::fs::symlink(d.join("secret"), &m).unwrap();
    let a = start(t, "g1", "startup");
    t.check("codex-hooks: its memory a link to a file it cannot read: not said", a.is_empty(), &[&a]);

    // a subagent's end, its id longer than a key may be
    let id = "01a2cd68-437d-76b3-b166-ab1624318199";
    let w = t.kit(&["task", "act", "1", "wait for it", "--agent", "g1", "--wait", &format!("on:subagent-{id}")]);
    hook(t, "g1", &["subagent-hook"], &format!("{{\"hook_event_name\":\"SubagentStop\",\"agent_id\":\"{id}\",\"agent_type\":\"x\",\"agent_transcript_path\":\"{}\"}}", roll.display()));
    let c = t.kit(&["task", "show", "1"]);
    t.check("codex-hooks: the action that waits for its subagent goes on as that one ends", w.rc == 0 && c.text().lines().any(|l| l.contains("wait for it") && l.contains("到了")), &[&w, &c]);
}
