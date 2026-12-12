//! kit place is gone (0.18.0): a folder it made becomes a plain one, keeping what it had; kit codex-guard's limits
//! (tests/sh/place.sh, tests/ps/place.ps1)
use crate::ctx::{json, Ctx};
use std::path::Path;
#[path = "../kit_sh.rs"]
mod kit_sh;

/// grep -v "^#" FILE, as $(…) has it (the new lines at the end gone)
fn not_comments(t: &Ctx, f: &Path) -> String {
    let s: Vec<String> = t.read(&f).lines().filter(|l| !l.starts_with('#')).map(String::from).collect();
    s.join("\n").trim_end_matches('\n').to_string()
}

pub fn run(t: &mut Ctx) {
    t.team_later();
    let team = t.team();
    t.set_home("home6");
    let h = t.home();
    if t.win() {
        t.w(&h.join(".codex/config.toml"), "model = \"gpt-5\"\n");
        t.w(&h.join(".omp/agent/x"), "");
    } else {
        std::fs::create_dir_all(h.join(".codex")).unwrap();
        std::fs::create_dir_all(h.join(".omp/agent")).unwrap();
    }
    let w = t.dir().join("spaces");
    std::fs::create_dir_all(&w).unwrap();
    t.kit(&["init", &team]);
    let o = t.kit(&["place", "gerrit", &w.join("new").to_string_lossy()]);
    t.check("place: gone, says what to use instead, makes nothing", o.rc != 0 && o.has("kit open <工具> --agent <名字>") && !w.join("new").exists(), &[&o]);
    // a folder as kit place left it: agent:/tool: lines, one of the agent's taken out (not:), one you added, and the
    // agent's prompt in kit's part of CLAUDE.md (kit add --dir makes the rest: the folder in kit's list, kit's part)
    let g = w.join("gerrit");
    let gs = g.to_string_lossy().into_owned();
    std::fs::create_dir_all(&g).unwrap();
    t.kit(&["add", "--dir", &gs, "rule", "coding-style"]);
    t.w(&g.join(".agentkit"), "# kit place：這個資料夾就是下面這個 agent。\nagent:gerrit\ntool:claude\nnot:skill:gerrit-review\nrule:coding-style\n");
    let c = t.read(&g.join("CLAUDE.md")).replace("<!-- agentkit:end -->", "<!-- agent: gerrit -->\nYou are the Gerrit helper.\n<!-- agentkit:end -->");
    t.w(&g.join("CLAUDE.md"), c);
    let (o1, o2) = (t.kit(&["sync"]), t.kit(&["sync"]));
    t.check("unplace: said once", o1.has(&format!("{gs} 不再是 agent gerrit")) && !o2.has("不再是 agent"), &[&o1, &o2]);
    let a = not_comments(t, &g.join(".agentkit"));
    t.check(
        "unplace: .agentkit lists what it had (the agent's less the one taken out, then yours), no agent line",
        a == "rule:gerrit-flow\nmcp:gerrit\nrule:coding-style",
        &[&a],
    );
    let c = t.read(&g.join("CLAUDE.md"));
    let at = |r: &str| c.lines().any(|l| l.starts_with('@') && l.contains(r));
    let mc = json(&t.read(&g.join(".mcp.json")), "mcpServers.gerrit.command");
    t.check(
        "unplace: the files follow it; the prompt is gone",
        at("rules/gerrit-flow.md") && at("rules/coding-style.md") && !c.contains("Gerrit helper") && !g.join(".claude/skills/gerrit-review").exists() && mc == "uvx",
        &[&c, &mc],
    );
    if !t.win() {
        let d = t.read(&h.join(".config/agentkit/dirs"));
        t.check("unplace: still kept up to date (kit sync)", d.lines().any(|l| l == gs), &[&d]);
    }
    let o = t.kit_out(&["list", "--json", "--dir", &gs]);
    let items: String = o.json("here.folder.items").chars().filter(|c| !c.is_whitespace()).collect();
    t.check(
        "list --json --dir: here.folder.agent null, items the folder's",
        o.json("here.folder.agent") == "null" && items == "[\"rule:gerrit-flow\",\"mcp:gerrit\",\"rule:coding-style\"]",
        &[&o],
    );
    // kit add|rm --dir before any kit sync turns it into a plain folder first
    let hp = w.join("helper");
    t.w(&hp.join(".agentkit"), "agent:gerrit\ntool:codex\nnot:mcp:gerrit\n");
    let a = ["rm", "--dir", &hp.to_string_lossy(), "rule", "gerrit-flow"];
    // (Linux, Mac: through unix/kit, as before: kit-rs gives kit place's folder back to bash, tests/rs-todo.txt [addrm-odd])
    if t.win() { t.kit(&a) } else { kit_sh::kit_sh(t, &a) };
    let a = not_comments(t, &hp.join(".agentkit"));
    t.check(
        "rm --dir on such a folder: plain first, then the one taken out",
        a == "skill:gerrit-review" && hp.join(".claude/skills/gerrit-review/SKILL.md").is_file(),
        &[&a],
    );
    if t.win() {
        t.kit(&["uninstall"]);
        let empty = |d: &Path| std::fs::read_dir(d).is_ok_and(|mut r| r.next().is_none());
        t.check("uninstall: the folders are empty again", empty(g.as_path()) && empty(hp.as_path()), &[]);
        return;
    }
    // Codex: kit codex-guard (its PreToolUse hook): kit run's limits come in its environment; a command a piece at a time
    let td = t.dir().to_string_lossy().into_owned();
    let cg = |tool: &str, cmd: &str, cwd: &str| format!("{{\"session_id\":\"s\",\"tool_name\":\"{tool}\",\"tool_input\":{{\"command\":\"{cmd}\"}},\"cwd\":\"{cwd}\"}}");
    let (cgp, cga) = (r"*** Begin Patch\n*** Update File: a.txt\n@@\n-x\n+y\n*** End Patch", r"*** Begin Patch\n*** Add File: b.txt\n+y\n*** End Patch");
    let calls: [(String, &str, &str); 10] = [
        (cg("Bash", "ls", &gs), "", ""),
        (cg("mcp__gerrit__get_change", "", &td), "KIT_CODEX_ONLY", "Read"),
        (cg("Bash", "cd x && git push origin", &td), "KIT_CODEX_DENY", "Bash(git push:*)"),
        (cg("Bash", "x=$(git push)", &td), "KIT_CODEX_DENY", "Bash(git push:*)"),
        (cg("Bash", "git status; git pushx", &td), "KIT_CODEX_DENY", "Bash(git status)\n"),
        (cg("Bash", "git log", &td), "KIT_CODEX_DENY", "Bash(git push:*)"),
        (cg("Bash", "ls", &td), "KIT_CODEX_ONLY", "Read,Edit"),
        (cg("apply_patch", cgp, &td), "KIT_CODEX_ONLY", "Read,Bash"),
        (cg("apply_patch", cga, &td), "KIT_CODEX_ONLY", "Read,Bash,Edit"),
        (cg("apply_patch", cgp, &td), "KIT_CODEX_DENY", "Write"),
    ];
    let mut out = String::new();
    let k = t.kit_rs().display().to_string();
    for (j, ek, v) in &calls {
        if !ek.is_empty() {
            t.env(ek, v);
        }
        // (its stdout alone, as the sh section's $(…) had it: kit_in has stderr too)
        let o = t.run("sh", &["-c", "printf '%s' \"$1\" | \"$0\" codex-guard 2>/dev/null", &k, j]);
        if !ek.is_empty() {
            t.unenv(ek);
        }
        if !o.text().is_empty() {
            out += o.text();
            out.push('\n');
        }
        out += ".\n";
    }
    let out = out.trim_end_matches('\n').to_string();
    let d = |r: &str| format!("{{\"hookSpecificOutput\": {{\"hookEventName\": \"PreToolUse\", \"permissionDecision\": \"deny\", \"permissionDecisionReason\": \"kit: {r}\"}}}}\n.\n");
    let push = d("Bash(git push:*) is not allowed (tools.deny)");
    let want = format!(
        ".\n.\n{push}{push}{}.\n{}{}{}.",
        d("Bash(git status) is not allowed (tools.deny)"),
        d("this agent does not use Bash (tools.only)"),
        d("this agent does not use Edit (tools.only): no changing files"),
        d("this agent does not use Write (tools.only): no new files")
    );
    t.check("codex-guard: kit run's limits, a piece at a time, patches as Edit / Write; a folder kit place made limits nothing now", out == want, &[&out, &want]);
}
