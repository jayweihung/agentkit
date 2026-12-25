//! only through kit: what kit did not put there and is not the company's is turned off, put back by kit uninstall
//! (tests/sh/only-kit.sh, tests/ps/only-kit.ps1)
use crate::ctx::{json, Ctx};
use std::path::{Path, PathBuf};

#[cfg(unix)]
fn chmod_x(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
}
#[cfg(not(unix))]
fn chmod_x(_: &Path) {}
/// grep -A N PAT: each line with PAT and the N after it
fn after(s: &str, pat: &str, n: usize) -> Vec<String> {
    let l: Vec<&str> = s.lines().collect();
    let mut o = Vec::new();
    for (i, x) in l.iter().enumerate() {
        if x.contains(pat) {
            o.extend(l[i..(i + n + 1).min(l.len())].iter().map(|y| y.to_string()));
        }
    }
    o
}
/// awk "/^HEAD/{t=1;next} /^\[/{t=0} t && /^enabled/": the enabled lines of the table whose header starts with HEAD
fn enabled_in(s: &str, head: &str) -> String {
    let mut t = false;
    let mut o = Vec::new();
    for l in s.lines() {
        if l.starts_with(head) {
            t = true;
            continue;
        }
        if l.starts_with('[') {
            t = false;
        }
        if t && l.starts_with("enabled") {
            o.push(l);
        }
    }
    o.join("\n")
}
fn sk(t: &Ctx, d: &Path) {
    let n = d.file_name().unwrap().to_string_lossy();
    t.w(&d.join("SKILL.md"), format!("---\nname: {n}\ndescription: x\n---\nx\n"));
}

pub fn run(t: &mut Ctx) {
    t.team_later();
    let tm = t.dir().join("team");
    let rv = tm.join("skills/gerrit-review/SKILL.md");
    t.w(&rv, t.read(&rv) + "review v2\n");
    let team = t.team();
    t.set_home("home-block");
    let (hb, pb, d) = (t.home(), t.dir().join("blockproj"), t.dir());
    let cr = |s: String| if cfg!(windows) { s.replace('\r', "") } else { s };
    for s in [".claude/skills/npxed", ".codex/skills/.system/sysskill", ".codex/skills/cxown"] {
        sk(t, &hb.join(s));
    }
    t.w(&hb.join(".claude/skills/gerrit-review/SKILL.md"), "mine\n"); // a team skill's name
    sk(t, &hb.join(".claude/skills/synced/org1_u1/vendor1"));
    sk(t, &hb.join(".claude/skills/synced/org1_u1/mine1"));
    t.w(&hb.join(".claude/skills/synced/org1_u1/manifest.json"), "{\"skills\": [{\"name\": \"vendor1\", \"source\": \"anthropic\"}, {\"name\": \"mine1\", \"source\": \"user\"}]}\n");
    t.w(&hb.join(".claude/settings.json"), "{\n  \"model\": \"opus\",\n  \"skillOverrides\": {\n    \"npxed\": \"on\"\n  }\n}\n");
    t.w(&hb.join(".claude.json"), "{\n  \"mcpServers\": {\n    \"selfmcp\": {\n      \"command\": \"x\"\n    }\n  }\n}\n");
    t.w(&hb.join(".claude/plugins/installed_plugins.json"), "{\"version\": 2, \"plugins\": {\"pl@mkt\": [{\"scope\": \"user\"}]}}\n");
    let cx_orig = "model = \"gpt-5\"\n\n[mcp_servers.cxmcp]\ncommand = \"x\"\n\n[plugins.\"foo@mkt\"]\nenabled = true\n";
    let omp_orig = "theme: dark\ndisabledExtensions:\n  - context-file:user:CLAUDE.md\n";
    t.w(&hb.join(".codex/config.toml"), cx_orig);
    t.w(&hb.join(".omp/agent/config.yml"), omp_orig);
    sk(t, &pb.join(".claude/skills/committed"));
    sk(t, &pb.join(".claude/skills/loose"));
    t.w(&pb.join(".mcp.json"), "{\"mcpServers\": {\"projmcp\": {\"command\": \"x\"}}}\n");
    t.git(&pb, &["init", "-q"]);
    t.git(&pb, &["config", "user.name", "t"]);
    t.git(&pb, &["config", "user.email", "t@t"]);
    t.git(&pb, &["add", ".claude/skills/committed"]);
    t.git(&pb, &["commit", "-qm", "c"]);
    if !t.win() {
        // omp's plugins: one omp has turned off already ("enabled": false in its first entry), one on; a fake omp logs what kit asks
        t.w(&hb.join(".omp/plugins/installed_plugins.json"), "{\"version\": 2, \"plugins\": {\"off@mkt\": [{\"scope\": \"user\", \"enabled\": false}], \"on@mkt\": [{\"scope\": \"user\"}]}}\n");
        let omp = t.bin().join("omp");
        t.w(&omp, format!("#!/bin/sh\necho \"$*\" >> \"{}/omp.log\"\n", d.display()));
        chmod_x(&omp);
    }
    t.env("KIT_HOOK_DIR", &pb);
    let o1 = t.kit(&["init", &team]);
    t.unenv("KIT_HOOK_DIR");
    let o2 = t.kit(&["add", "skill", "gerrit-review"]);
    let out = format!("{}{}", o1.text(), o2.text());
    let (s, cx, slb, oy) = (hb.join(".claude/settings.json"), hb.join(".codex/config.toml"), pb.join(".claude/settings.local.json"), hb.join(".omp/agent/config.yml"));
    let sj = t.read(&s);
    t.check(
        "block: a skill kit did not put there is off in Claude, your own setting for it kept to put back",
        json(&sj, "skillOverrides.npxed") == "off" && json(&sj, "model") == "opus" && out.contains("已經讓工具不載入"),
        &[&sj, &out],
    );
    t.check(
        "block: Claude synced: anthropic's left alone, the user's own off",
        json(&sj, "skillOverrides.vendor1").is_empty() && json(&sj, "skillOverrides.mine1") == "off",
        &[&sj],
    );
    let den: String = json(&sj, "deniedMcpServers").chars().filter(|c| !c.is_whitespace()).collect();
    let cj = t.read(&hb.join(".claude.json"));
    t.check(
        "block: Claude MCP and plugin off (deniedMcpServers, enabledPlugins); ~/.claude.json untouched",
        den == "[{\"serverName\":\"selfmcp\"}]" && json(&sj, "enabledPlugins.pl@mkt") == "false" && !json(&cj, "mcpServers.selfmcp").is_empty(),
        &[&sj, &cj],
    );
    let c = cr(t.read(&cx));
    t.check(
        "block: Codex skills off in kit's block (not Claude's folder: Codex does not read it), its .system left alone",
        after(&c, "[[skills.config]]", 1).iter().any(|l| l == "name = \"cxown\"") && !c.contains("\"npxed\"") && !c.contains("\"sysskill\""),
        &[&c],
    );
    t.check(
        "block: Codex MCP and plugin enabled = false in their own tables",
        enabled_in(&c, "[mcp_servers.cxmcp]") == "enabled = false" && enabled_in(&c, "[plugins.\"foo@mkt\"]") == "enabled = false",
        &[&c],
    );
    // (sh read it with unix/yaml.awk: disabledExtensions[] TAB skill:npxed; the list's lines here, as the ps section read them)
    let y = cr(t.read(&oy));
    let mj = t.read(&hb.join(".omp/agent/mcp.json"));
    t.check(
        "block: omp skills in disabledExtensions (yours kept), MCP in disabledServers",
        y.lines().any(|l| l == "  - skill:npxed") && y.lines().any(|l| l == "  - context-file:user:CLAUDE.md") && !y.contains("sysskill") && json(&mj, "disabledServers").contains("\"selfmcp\""),
        &[&y, &mj],
    );
    let lj = t.read(&slb);
    t.check(
        "block: the project: what git tracks left alone, the rest off in its settings.local.json",
        json(&lj, "skillOverrides.loose") == "off" && json(&lj, "skillOverrides.committed").is_empty() && json(&sj, "skillOverrides.committed").is_empty() && json(&lj, "disabledMcpjsonServers").contains("\"projmcp\""),
        &[&lj],
    );
    let bk = std::fs::read_dir(hb.join(".config/agentkit/backups/skills")).into_iter().flatten().flatten();
    let backed = bk.filter(|e| e.file_name().to_string_lossy().starts_with("gerrit-review-")).any(|e| t.read(&e.path().join("SKILL.md")).lines().any(|l| l == "mine"));
    let gr = t.read(&hb.join(".claude/skills/gerrit-review/SKILL.md"));
    t.check(
        "block: a folder that is not kit's where kit puts a skill: backed up, then kit's (never blocked)",
        backed && gr.contains("how to review") && json(&sj, "skillOverrides.gerrit-review").is_empty(),
        &[&gr],
    );
    let out = t.kit_out(&["list", "--json"]);
    // (a path as kit writes it in JSON)
    let js = |p: PathBuf| p.display().to_string().replace('\\', "\\\\");
    let np = js(hb.join(".claude").join("skills").join("npxed"));
    let lp = js(pb.join(".claude").join("skills").join("loose"));
    t.check(
        "block: kit list --json has blocked",
        out.has(&format!("{{\"kind\": \"skill\", \"name\": \"npxed\", \"tool\": \"claude\", \"path\": \"{np}\", \"scope\": \"account\"}}"))
            && out.has(&format!("\"name\": \"loose\", \"tool\": \"claude\", \"path\": \"{lp}\", \"scope\": \"folder\", \"dir\": \"{}\"}}", js(pb.clone()))),
        &[&out],
    );
    if !t.win() {
        let ol = t.read(&d.join("omp.log"));
        t.check(
            "block: an omp plugin omp has off already is left alone (not disabled, not in blocked); the other one is",
            !ol.contains("off@mkt") && ol.lines().any(|l| l == "plugin disable --scope user on@mkt") && !out.has("\"name\": \"off@mkt\"") && out.has("{\"kind\": \"plugin\", \"name\": \"on@mkt\", \"tool\": \"omp\""),
            &[&ol, &out],
        );
    }
    std::fs::rename(hb.join(".claude/skills/npxed"), d.join("npxed.away")).unwrap();
    std::fs::rename(pb.join(".claude"), d.join("pbclaude.away")).unwrap();
    let out2 = t.kit_out(&["list", "--json"]);
    t.check(
        "block: kit list --json: blocked from what kit sync kept, less what is gone since (removed by hand)",
        !out2.has("\"name\": \"npxed\"") && !out2.has("\"name\": \"loose\"") && out2.has("\"name\": \"selfmcp\"") && out2.has("\"name\": \"cxown\""),
        &[&out2],
    );
    std::fs::rename(d.join("npxed.away"), hb.join(".claude/skills/npxed")).unwrap();
    std::fs::rename(d.join("pbclaude.away"), pb.join(".claude")).unwrap();
    // a tab's own folder, a cell opened right in it: the skill kit put there for its role stays on, any other is off
    let tb = hb.join(".config/agentkit/tabs/t9");
    t.w(&tb.join("tab.tsv"), "agent\tdesigner\nitem\tskill\trole-skill\tagent\n");
    sk(t, &tb.join(".claude/skills/role-skill"));
    sk(t, &tb.join(".claude/skills/stray"));
    t.env("KIT_HOOK_DIR", &tb);
    let o = t.kit(&["sync"]);
    t.unenv("KIT_HOOK_DIR");
    let tj = t.read(&tb.join(".claude/settings.local.json"));
    t.check(
        "block: a tab's own folder: its role's skill stays on, one kit did not put there is off",
        json(&tj, "skillOverrides.role-skill").is_empty() && json(&tj, "skillOverrides.stray") == "off",
        &[&tj, &o],
    );
    // turned off by the kit before this one: on again at the next sync
    std::fs::remove_file(tb.join("tab.tsv")).unwrap();
    t.kit(&["sync"]);
    let was = json(&t.read(&tb.join(".claude/settings.local.json")), "skillOverrides.role-skill");
    t.w(&tb.join("tab.tsv"), "agent\tdesigner\nitem\tskill\trole-skill\tagent\n");
    let o = t.kit(&["sync"]);
    let tj = t.read(&tb.join(".claude/settings.local.json"));
    t.check(
        "block: a role's skill an older kit turned off there is on again after a sync",
        was == "off" && json(&tj, "skillOverrides.role-skill").is_empty() && json(&tj, "skillOverrides.stray") == "off",
        &[&was, &tj, &o],
    );
    std::fs::remove_dir_all(&tb).unwrap();
    let sj: String = t.read(&s).split_inclusive('\n').filter(|l| !l.contains("\"npxed\": \"off\"")).collect();
    t.w(&s, &sj);
    let o = t.kit(&["sync"]);
    let (sj, lj) = (t.read(&s), t.read(&slb));
    t.check(
        "block: told once; taken out by hand: back on the next sync (the project too)",
        !o.has("已經讓工具不載入") && json(&sj, "skillOverrides.npxed") == "off" && json(&lj, "skillOverrides.loose") == "off",
        &[&o, &sj],
    );
    sk(t, &tm.join("skills/npxed"));
    let o = t.kit(&["add", "skill", "npxed"]);
    let (sj, c, y) = (t.read(&s), cr(t.read(&cx)), t.read(&oy));
    t.check(
        "block: once kit has it, kit's entry goes and yours is back",
        json(&sj, "skillOverrides.npxed") == "on" && !after(&c, "[[skills.config]]", 1).iter().any(|l| l.contains("\"npxed\"")) && !y.contains("skill:npxed") && o.has("不再擋"),
        &[&o, &sj, &c],
    );
    std::fs::remove_dir_all(hb.join(".codex/skills/cxown")).unwrap();
    let o = t.kit(&["sync"]);
    let c = t.read(&cx);
    t.check(
        "block: removed by hand: kit sync says it is gone (not that it is kit's now)",
        after(o.text(), "已經刪掉了", 3).iter().any(|l| l.contains("cxown")) && !after(o.text(), "不再擋", 3).iter().any(|l| l.contains("cxown")) && !c.contains("\"cxown\""),
        &[&o, &c],
    );
    t.kit(&["uninstall"]);
    let sj = t.read(&s);
    let same = |p: &Path, w: &str| std::fs::read(p).is_ok_and(|b| b == w.as_bytes());
    t.check(
        "block: uninstall puts everything back",
        json(&sj, "skillOverrides.npxed") == "on"
            && format!("{}{}{}", json(&sj, "skillOverrides.mine1"), json(&sj, "deniedMcpServers"), json(&sj, "enabledPlugins")).is_empty()
            && same(cx.as_path(), cx_orig)
            && same(oy.as_path(), omp_orig)
            && !slb.exists()
            && !hb.join(".config/agentkit/blocked.tsv").exists(),
        &[&sj, &t.read(&cx), &t.read(&oy)],
    );
}
