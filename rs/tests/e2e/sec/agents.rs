//! kit agents --json, kit agent NAME add|rm, an agent's header in kit check; on Windows also kit list --json --pid, kit api,
//! kit help (tests/sh/agents.sh, tests/ps/agents.ps1).
use crate::ctx::Ctx;
use std::path::Path;

/// grep -qx (a CR kept: a CRLF file's lines end with it)
fn line(s: &str, l: &str) -> bool {
    s.split('\n').any(|x| x == l)
}

pub fn run(t: &mut Ctx) {
    let team = t.team();
    let tp = Path::new(&team).to_path_buf();
    let g = tp.join("agents/gerrit.md");
    t.kit(&["init", &team]);
    if t.win() {
        t.w(&tp.join("skills/team-build/SKILL.md"), "---\nname: team-build\ndescription: b\n---\nx\n");
    } else {
        t.w(&tp.join("skills/quote/SKILL.md"), "---\nname: quote\ndescription: 中文 \"引號\" \\ 和\ttab\n---\nx\n");
    }
    let g_bak = t.read(&g);
    // ---------- agents --json / agent add|rm (for programs that show agents) ----------
    if !t.win() {
        let o = t.kit(&["agents", "--json"]);
        let j = o.text().to_string();
        let skill_l = j.split('\n').any(|l| l.find("\"skill\": [").is_some_and(|i| l[i..].contains("\"gerrit-workflow\"]")));
        t.check(
            "agents --json: valid JSON, what is available",
            o.rc == 0 && kit_rs::json::Doc::parse(j.as_bytes()).is_ok() && j.contains("\"rule\": [\"coding-style\", \"gerrit-flow\", \"security\"]") && skill_l,
            &[&o],
        );
        t.check(
            "agents --json: an agent with its rules, skills, MCP, tools, prompt",
            j.contains(&format!("{{\"name\": \"gerrit\", \"description\": \"Gerrit helper\", \"source\": \"team\", \"path\": \"{}\", \"git\": \"no-git\",", g.display()))
                && j.contains("\"rules\": [\"gerrit-flow\"], \"skills\": [\"gerrit-review\"], \"mcp\": [\"gerrit\"], \"plugins\": [], \"tools_only\": [\"Read\", \"Grep\", \"Glob\"], \"tools_deny\": [\"mcp__gerrit__submit_change\"],")
                && j.contains("\"prompt\": \"You are the Gerrit helper.\"}"),
            &[&o],
        );
        // #570: an agent file's channels (a template shown under its channels while none of its cells is open); none: []
        let tc = tp.join("agents/teacher.md");
        t.w(&tc, "---\nname: teacher\ndescription: t\nchannels: [nook, herdr]\nmachine: home\ntitle: 英文老師\non_demand: true\n---\nx\n");
        let o = t.kit(&["agents", "--json"]);
        let jc = o.text().to_string();
        t.check(
            "agents --json: an agent's channels; on_demand (#613: true only when the file says so)",
            jc.contains("\"tools_deny\": [], \"channels\": [\"nook\", \"herdr\"], \"machine\": \"home\", \"title\": \"英文老師\", \"on_demand\": true,")
                && jc.contains("\"tools_deny\": [\"mcp__gerrit__submit_change\"], \"channels\": [], \"machine\": \"\", \"title\": \"\", \"on_demand\": false,"),
            &[&o],
        );
        let _ = std::fs::remove_file(&tc);
        let o = t.kit(&["agent", "gerrit", "add", "skill", "gerrit-workflow"]);
        let f = t.read(&g);
        t.check(
            "agent add: list grows, the rest of the file kept",
            o.rc == 0 && line(&f, "skills: [gerrit-review, gerrit-workflow]") && line(&f, "  deny: [mcp__gerrit__submit_change]") && line(&f, "You are the Gerrit helper.") && o.has("kit push --to team"),
            &[&o, &f],
        );
        let o = t.kit(&["agent", "gerrit", "rm", "mcp", "gerrit"]);
        t.check("agent rm: empty list", o.rc == 0 && line(&t.read(&g), "mcp: []"), &[&o, &t.read(&g)]);
        let o = t.kit(&["agent", "gerrit", "add", "mcp", "nope"]);
        t.check("agent add: only what the sources have", o.rc != 0 && o.has("找不到 mcp:nope"), &[&o]);
        let o = t.kit(&["agent", "gerrit", "add", "tool", "Bash"]);
        t.check("agent add: kinds checked", o.rc != 0 && o.has("種類只能是"), &[&o]);
        t.w(&g, "---\nname: gerrit\ndescription: Gerrit helper\nskills:\n  - gerrit-review\n  - team-build\nrules: [gerrit-flow]\n---\nbody\n");
        let o = t.kit(&["agent", "gerrit", "rm", "skill", "team-build"]);
        let f = t.read(&g);
        t.check(
            "agent rm: a block list becomes [..], other keys kept",
            o.rc == 0 && line(&f, "skills: [gerrit-review]") && !f.split('\n').any(|l| l.starts_with("  - ")) && line(&f, "rules: [gerrit-flow]"),
            &[&o, &f],
        );
        let o = t.kit(&["agent", "gerrit", "add", "mcp", "gerrit"]);
        let f = t.read(&g);
        let nth = |n: usize| f.split('\n').nth(n - 1).unwrap_or("").to_string();
        t.check("agent add: a missing key is added to the header", o.rc == 0 && nth(6) == "mcp: [gerrit]" && nth(7) == "---", &[&o, &f]);
    }
    // a block list with blank and comment lines in it
    t.w(&g, "---\nname: gerrit\ndescription: Gerrit helper\nskills:\n  - gerrit-review\n\n  # the team one\n  - team-build\n\n# next\nrules: [gerrit-flow]\n---\nbody\n");
    let o = t.kit(&["agent", "gerrit", "rm", "skill", "team-build"]);
    let f = t.read(&g);
    t.check(
        "agent rm: a block list with blank and comment lines in it is replaced whole",
        o.rc == 0 && f == "---\nname: gerrit\ndescription: Gerrit helper\nskills: [gerrit-review]\n\n# next\nrules: [gerrit-flow]\n---\nbody\n" && (!t.win() || o.has("kit push --to team")),
        &[&o, &f],
    );
    // a CRLF file (from a Windows editor)
    t.w(&g, "---\r\nname: gerrit\r\ndescription: Gerrit helper\r\nskills: [gerrit-review]\r\nrules: [gerrit-flow]\r\n---\r\nYou are the Gerrit helper.\r\n");
    let o1 = t.kit(&["agent", "gerrit", "add", "skill", "gerrit-workflow"]);
    let o2 = t.kit(&["agent", "gerrit", "add", "mcp", "gerrit"]);
    let f = t.read(&g);
    let ok = if t.win() {
        f == "---\r\nname: gerrit\r\ndescription: Gerrit helper\r\nskills: [gerrit-review, gerrit-workflow]\r\nrules: [gerrit-flow]\r\nmcp: [gerrit]\r\n---\r\nYou are the Gerrit helper.\r\n"
    } else {
        line(&f, "skills: [gerrit-review, gerrit-workflow]\r") && line(&f, "mcp: [gerrit]\r") && f.matches('\r').count() == 8 && f.matches('\n').count() == 8
    };
    t.check("agent add: a CRLF file is read and stays CRLF", o1.rc == 0 && o2.rc == 0 && ok, &[&o1, &o2, &f]);
    let o = t.kit(&["agents", "--json"]);
    t.check("agents --json: a CRLF agent's prompt without CR", o.has("\"prompt\": \"You are the Gerrit helper.\"}"), &[&o]);
    let o = t.kit(&["check", &team]);
    t.check("check: a CRLF agent's header is read", !o.has("agents/gerrit.md: 開頭要有"), &[&o]);
    // a header kit cannot read: stop, change nothing
    let bad = "---\nname: gerrit\ndescription: Gerrit helper\njust words\nskills: [gerrit-review]\n---\nbody\n";
    t.w(&g, bad);
    let o = t.kit(&["agent", "gerrit", "add", "skill", "gerrit-workflow"]);
    t.check(
        "agent add: a header kit cannot read stops it, the file is not changed",
        o.rc != 0 && o.has("讀不懂") && t.read(&g) == bad,
        &[&o, &t.read(&g)],
    );
    // kit check: what an agent uses must exist (rules, skills and mcp)
    t.w(&g, "---\nname: gerrit\ndescription: Gerrit helper\nmcp: [nope]\n---\nbody\n");
    let o = t.kit(&["check", &team]);
    t.check("check: an agent's missing MCP is reported", o.has("agents/gerrit.md: 找不到 mcp:nope"), &[&o]);
    // (#1150) a tool on the MCP's own list and not in tools.only: said; all there, prefix*, or none of the server's: nothing
    let my = tp.join("mcp/chat.yaml");
    t.w(&my, "command: true\nenv:\n  CHAT_MCP_ONLY: \"next, answer,partial\"\n  CHAT_READ_ONLY: \"1\"\n");
    for (only, want) in [
        ("mcp__chat__next, mcp__chat__answer", "agents/gerrit.md: tools.only 少了 mcp__chat__partial（mcp/chat.yaml 的 CHAT_MCP_ONLY 有開）"),
        ("mcp__chat__next, mcp__chat__answer, mcp__chat__partial", ""),
        ("mcp__chat__next, mcp__chat__answer]\n  deny: [mcp__chat__partial", ""),
        ("mcp__chat__*", ""),
        ("Read", ""),
    ] {
        t.w(&g, format!("---\nname: gerrit\ndescription: Gerrit helper\nmcp: [chat]\ntools:\n  only: [{only}]\n---\nbody\n"));
        let o = t.kit(&["check", &team]);
        t.check(&format!("check: tools.only [{only}] against the MCP's own list"), if want.is_empty() { !o.has("tools.only 少了") } else { o.has(want) && !o.has("少了 mcp__chat__next") && !o.has("少了 mcp__chat__answer") && !o.has("少了 mcp__chat__1") }, &[&o]);
    }
    let _ = std::fs::remove_file(&my);
    t.w(&g, &g_bak);
    let _ = std::fs::remove_dir_all(tp.join("skills/quote"));
    let o = t.kit(&["check", &team]);
    t.check("check: an agent with tools.only: fine, nothing said (kit run, kit open hand Claude --tools)", !o.has("tools.only"), &[&o]);
    if t.win() {
        win(t);
    }
}

/// tests/ps/agents.ps1's own: kit list --json --pid, kit api, kit list --json's errors, kit help
fn win(t: &mut Ctx) {
    let d = t.dir().to_string_lossy().into_owned();
    // kit run leaves a marker (process -> agent): kit list --json --pid tells the pane's agent
    let rund = t.home().join(".config/agentkit/run");
    let me = std::process::id().to_string();
    t.w(&rund.join(&me), "gerrit\n");
    // (#774) a pid no process has: one that ran and ended came back under load as a process this test started (Windows
    // hands pids out again at once), its marker kept and found first
    let dead = "4294967292".to_string();
    t.w(&rund.join(&dead), "gone\n");
    let o = t.kit(&["list", "--json", "--dir", &d, "--pid", &me]);
    t.check(
        "list --json --pid: the agent kit run started there",
        o.has("\"agent\": {\"name\": \"gerrit\", \"source\": \"team\", \"rules\": [\"gerrit-flow\"], \"skills\": [\"gerrit-review\"], \"mcp\": [\"gerrit\"], \"plugins\": []}, \"folder\": {"),
        &[&o],
    );
    t.check(
        "list --json --pid: the marker of a kit run that ended is dropped",
        !rund.join(&dead).exists() && rund.join(&me).exists(),
        &[&dead],
    );
    let _ = std::fs::remove_file(rund.join(&me));
    let o = t.kit(&["list", "--json", "--dir", &d, "--pid", &me]);
    t.check("list --json --pid: no agent there", o.has("\"user\": null, \"agent\": null, \"folder\": {"), &[&o]);
    let o = t.kit(&["api"]);
    t.check("api: one line, major.minor (1.76)", o.rc == 0 && o.text() == "1.76", &[&o]);
    t.env("AGENTKIT_CONFIG", t.dir().join("noconf"));
    let o = t.kit_out(&["list", "--json"]);
    t.check(
        "list --json before kit init: error not_init, only JSON on stdout",
        o.rc != 0 && o.text() == "{\"error\": {\"code\": \"not_init\", \"message\": \"還沒設定：先打  kit init <網址或資料夾>\"}}",
        &[&o],
    );
    t.unenv("AGENTKIT_CONFIG");
    let o = t.kit_out(&["list", "--json", "--bad"]);
    t.check("list --json with a wrong option: error usage", o.rc != 0 && o.text().starts_with("{\"error\": {\"code\": \"usage\", "), &[&o]);
    let o = t.kit(&["help"]);
    let l: Vec<&str> = o.lines().collect();
    t.check("help: kit api is there", l.iter().any(|x| x.starts_with("  kit api  ")), &[&o]);
    let after = |p: &str| l.windows(2).any(|w| w[0].starts_with(p) && w[1].starts_with("     --json --dir"));
    t.check("help: --json --dir is under kit list", after("  kit list ") && !after("  kit agent "), &[&o]);
}
