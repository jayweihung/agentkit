//! kit open --tab, kit add|rm --tab, kit tab: each terminal its own rules, skills, MCP, plugins (kit 0.17.0, kit api 1.22)
//! (tests/sh/tabs.sh, tests/ps/tabs.ps1). A program that shows terminals starts each through kit open with the terminal's id:
//! the tab has its own copy of what its agent has (--agent; taken again on every open, #385) and what was added to it (kit add --tab); what the account or the
//! folder already has is left out. The sh side's steps (its "sh:" run; the "ps:" run was kit.ps1's) on Linux and macOS; the
//! ps side's own (what Windows does its own way: no exec, the tool a .cmd, Windows' quoting) on Windows.
use crate::ctx::{json_keys, Ctx, Out};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// a JSON string's text (its quotes off, \ escapes read); anything else as it is
fn uq(v: &str) -> String {
    let Some(s) = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) else { return v.to_string() };
    let (mut o, mut c) = (String::new(), s.chars());
    while let Some(x) = c.next() {
        if x != '\\' {
            o.push(x);
            continue;
        }
        match c.next() {
            Some('n') => o.push('\n'),
            Some('t') => o.push('\t'),
            Some('r') => o.push('\r'),
            Some('b') => o.push('\u{8}'),
            Some('f') => o.push('\u{c}'),
            Some('u') => {
                let h: String = c.by_ref().take(4).collect();
                let mut n = u32::from_str_radix(&h, 16).unwrap_or(0xFFFD);
                if (0xD800..0xDC00).contains(&n) && c.as_str().starts_with("\\u") {
                    let l: String = c.by_ref().skip(2).take(4).collect();
                    n = 0x10000 + ((n - 0xD800) << 10) + (u32::from_str_radix(&l, 16).unwrap_or(0xDC00) - 0xDC00);
                }
                o.push(char::from_u32(n).unwrap_or('\u{FFFD}'));
            }
            Some(y) => o.push(y),
            None => {}
        }
    }
    o
}
/// the value at PATH (keys joined by ".") of JSON J: a string's text, anything else its JSON; None: not there
fn jv(j: &str, path: &str) -> Option<String> {
    let d = kit_rs::json::Doc::parse(j.as_bytes()).ok()?;
    let v = d.get(path.as_bytes(), b".")?;
    let v = String::from_utf8_lossy(&v);
    Some(uq(v.strip_suffix('\n').unwrap_or(&v)))
}
/// the array at KEYS of JSON J: each element's leaves (keys below it joined by "."; strings without their quotes), in order;
/// None: not JSON or nothing there
fn objs(j: &str, keys: &[&str]) -> Option<Vec<BTreeMap<String, String>>> {
    let d = kit_rs::json::Doc::parse(j.as_bytes()).ok()?;
    let mut r: BTreeMap<usize, BTreeMap<String, String>> = BTreeMap::new();
    let mut there = false;
    for l in String::from_utf8_lossy(&d.leaves()).lines() {
        let mut p: Vec<&str> = l.split('\t').collect();
        let Some(v) = p.pop() else { continue };
        if p.len() < keys.len() || p[..keys.len()] != *keys {
            continue;
        }
        there = true;
        if let Some(i) = p.get(keys.len()).and_then(|x| x.parse::<usize>().ok()) {
            r.entry(i).or_default().insert(p[keys.len() + 1..].join("."), uq(v));
        }
    }
    there.then(|| r.into_values().collect())
}
fn m(kv: &[(&str, &str)]) -> BTreeMap<String, String> {
    kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
/// the array of strings at KEY of a flat map (KEY.1, KEY.2 …; "[]": none); None: no KEY
fn strs(x: &BTreeMap<String, String>, key: &str) -> Option<Vec<String>> {
    if x.get(key).map(String::as_str) == Some("[]") {
        return Some(vec![]);
    }
    let v: Vec<String> = (1..).map_while(|i| x.get(&format!("{key}.{i}")).cloned()).collect();
    (!v.is_empty()).then_some(v)
}
/// grep -qx
fn line(s: &str, l: &str) -> bool {
    s.split('\n').any(|x| x == l)
}
/// KIT_DRY_RUN=1 kit ARGS
fn dry(t: &mut Ctx, args: &[&str]) -> Out {
    t.env("KIT_DRY_RUN", "1");
    let o = t.kit(args);
    t.unenv("KIT_DRY_RUN");
    o
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return win(t);
    }
    let tag = "sh";
    let d = t.dir();
    let (s, w, fb) = (d.join(format!("src-{tag}")), d.join(format!("work-{tag}")), d.join(format!("fake-{tag}")));
    t.set_home(&format!("home-{tag}"));
    let h = t.home();
    for x in [h.join(".codex"), w.clone(), fb.clone()] {
        let _ = std::fs::create_dir_all(x);
    }
    for n in ["ta", "tb", "tc"] {
        t.w(&s.join("skills").join(n).join("SKILL.md"), format!("---\nname: {n}\ndescription: skill {n}\n---\n{n} body\n"));
    }
    t.w(&s.join("rules/ra.md"), "Rule RA.\n");
    t.w(&s.join("mcp/ma.yaml"), "command: echo\nargs:\n  - ma\n");
    t.w(&s.join("plugins/pa/.claude-plugin/plugin.json"), "{\"name\": \"pa\", \"description\": \"p\"}\n");
    t.w(&s.join("agents/hello.md"), "---\nname: hello\ndescription: h\nrules: [ra]\nskills: [ta]\nmcp: [ma]\ntools:\n  only: [Read]\n---\nYou are hello.\n");
    let fc = fb.join("claude");
    t.w(&fc, format!("#!/bin/sh\nprintf \"%s|%s|%s\\n\" \"$KIT_TAB\" \"$$\" \"$*\" > \"{}/args\"\n", fb.display()));
    t.run("chmod", &["755", &fc.to_string_lossy()]);
    let tb = h.join(".config/agentkit/tabs");
    let tbs = |x: &str| tb.join(x).display().to_string();
    let (ss, ws) = (s.to_string_lossy().into_owned(), w.to_string_lossy().into_owned());
    t.kit(&["init", &ss]);
    t.kit(&["add", "skill", "tb"]);
    t.kit(&["add", "--dir", &ws, "skill", "tc"]);
    t.cd(&w);
    let o = dry(t, &["open", "claude", "--agent", "hello", "--tab", "t1"]);
    let pr = t.read(&tb.join("t1/run/prompt.md"));
    t.check(
        &format!("{tag}: open --agent --tab: the tab gets the agent's skill, rule, MCP; Claude reads them from it, memory in it"),
        tb.join("t1/.claude/skills/ta/SKILL.md").is_file()
            && line(&t.read(&tb.join("t1/rules/ra.md")), "Rule RA.")
            && tb.join("t1/mcp/ma.yaml").is_file()
            && tb.join("t1/agent.md").is_file()
            && line(o.text(), "--add-dir")
            && line(o.text(), &tbs("t1"))
            && pr.contains("Rule RA.")
            && pr.contains("You are hello.")
            && o.has("autoMemoryDirectory")
            && o.has(&tbs("t1/memory"))
            && line(o.text(), "Read")
            && t.read(&tb.join("t1/run/mcp.json")).contains("\"ma\""),
        &[&o, &pr],
    );
    // (#825, t10v) kit open --tab checks tools.allow too (the way a Herdr tab starts an agent): the exact MCP names its own
    // --allowedTools each, a built-in refused before Claude starts
    t.w(&s.join("agents/al.md"), "---\nname: al\ndescription: a\nmcp: [ma]\ntools:\n  allow: [mcp__ma__get]\n---\nYou are al.\n");
    let o = dry(t, &["open", "claude", "--agent", "al", "--tab", "al0"]);
    t.check(&format!("{tag}: open --agent --tab: tools.allow with no signed list for the source refused"), o.rc != 0 && o.has("tools.allow 不收 mcp__ma__get") && !o.has("--allowedTools"), &[&o]);
    t.w(&s.join("security/tools-allow.txt"), "mcp__ma__get\n");
    if t.sign_src(&s) {
        let o = dry(t, &["open", "claude", "--agent", "al", "--tab", "al1"]);
        t.check(&format!("{tag}: open --agent --tab: tools.allow's name (on the signed list) as its own --allowedTools="), o.rc == 0 && line(o.text(), "--allowedTools=mcp__ma__get"), &[&o]);
    } else {
        t.skip("open --tab: tools.allow signed list (no ssh-keygen -Y sign here)");
    }
    t.w(&s.join("agents/al.md"), "---\nname: al\ndescription: a\nmcp: [ma]\ntools:\n  allow: [mcp__ma__get, Bash]\n---\nYou are al.\n");
    let o = dry(t, &["open", "claude", "--agent", "al", "--tab", "al2"]);
    t.check(&format!("{tag}: open --agent --tab: a built-in in tools.allow refused, no --allowedTools"), o.rc != 0 && o.has("tools.allow 不收 Bash") && !o.has("--allowedTools"), &[&o]);
    let _ = std::fs::remove_file(s.join("agents/al.md"));
    let _ = std::fs::remove_file(s.join("security/tools-allow.txt"));
    for x in ["al0", "al1", "al2"] {
        let _ = std::fs::remove_dir_all(tb.join(x)); // (the tab list later counts t1's alone)
    }
    let tt = |t: &Ctx, x: &str| t.read(&tb.join(x).join("tab.tsv"));
    let t1 = tt(t, "t1");
    t.check(
        &format!("{tag}: tab.tsv: the agent, the tool, the folder, what came from the agent"),
        line(&t1, "agent\thello") && line(&t1, "tool\tclaude") && t1.split('\n').any(|l| l.starts_with("dir\t")) && line(&t1, "item\tskill\tta\tagent") && line(&t1, "item\tmcp\tma\tagent"),
        &[&t1],
    );
    let (a1, a2) = (t.kit(&["add", "--tab", "t1", "skill", "tb"]), t.kit(&["add", "--tab", "t1", "skill", "tc"]));
    t.check(
        &format!("{tag}: add --tab: not what the account has, nor the folder"),
        a1.rc != 0 && a1.has("整個帳號已經有") && a2.rc != 0 && a2.has("已經有 skill:tc") && !tt(t, "t1").contains("item\tskill\ttb"),
        &[&a1, &a2],
    );
    let a3 = t.kit(&["add", "--tab", "t1", "plugin", "pa"]);
    let o = dry(t, &["open", "claude", "--tab", "t1"]);
    t.check(
        &format!("{tag}: add --tab plugin: the tab's copy, --plugin-dir; said it needs a restart"),
        tb.join("t1/plugins/pa/.claude-plugin/plugin.json").is_file() && line(&tt(t, "t1"), "item\tplugin\tpa\ttab") && line(o.text(), "--plugin-dir") && line(o.text(), &tbs("t1/plugins/pa")) && a3.has("重開"),
        &[&a3, &o],
    );
    // (#743) the agent's rule also in the tab's own items (added by hand before the role had it): in the prompt once
    let mut t1 = tt(t, "t1");
    t1.push_str("item\trule\tra\ttab\n");
    t.w(&tb.join("t1/tab.tsv"), t1);
    let o = dry(t, &["open", "claude", "--tab", "t1"]);
    let pr = t.read(&tb.join("t1/run/prompt.md"));
    t.check(&format!("{tag}: a rule from the agent and the tab both: once in the prompt"), o.rc == 0 && pr.matches("Rule RA.").count() == 1, &[&o, &pr]);
    // (#385) the agent changed after its tab was made: the next open takes it again, kit add --tab's kept
    t.w(&s.join("rules/rb.md"), "Rule RB.\n");
    t.w(&s.join("agents/rf.md"), "---\nname: rf\ndescription: r\nrules: [ra]\nmcp: [ma]\n---\nYou are rf.\n");
    dry(t, &["open", "claude", "--agent", "rf", "--tab", "rf1"]);
    t.kit(&["add", "--tab", "rf1", "plugin", "pa"]);
    // (t1h) the tab's own skill named as the agent's rule going: kept (only that kind's copy goes)
    t.w(&s.join("skills/ra/SKILL.md"), "---\nname: ra\ndescription: skill ra\n---\nra body\n");
    t.kit(&["add", "--tab", "rf1", "skill", "ra"]);
    t.w(&s.join("agents/rf.md"), "---\nname: rf\ndescription: r\nrules: [rb]\n---\nYou are rf, changed.\n");
    let o = dry(t, &["open", "claude", "--tab", "rf1"]);
    let (pr, r1) = (t.read(&tb.join("rf1/run/prompt.md")), tt(t, "rf1"));
    t.check(
        &format!("{tag}: open again: the agent's file and items as they are now, gone ones taken out (that kind only), the tab's own kept"),
        o.rc == 0 && pr.contains("You are rf, changed.") && pr.contains("Rule RB.") && !pr.contains("Rule RA.")
            && !tb.join("rf1/rules/ra.md").exists() && !tb.join("rf1/mcp/ma.yaml").exists()
            && line(&r1, "item\trule\trb\tagent") && !r1.contains("item\trule\tra\t") && !r1.contains("item\tmcp\tma\t")
            && line(&r1, "item\tplugin\tpa\ttab") && line(&r1, "item\tskill\tra\ttab") && tb.join("rf1/.claude/skills/ra/SKILL.md").is_file() && line(&r1, "agent\trf") && r1.split('\n').any(|l| l.starts_with("made\t")),
        &[&o, &pr, &r1],
    );
    std::fs::remove_dir_all(tb.join("rf1")).unwrap();
    std::fs::remove_dir_all(s.join("skills/ra")).unwrap();
    let sj = t.kit_out(&["tab", "show", "t1", "--json"]).text().to_string();
    let items: BTreeMap<(String, String), BTreeMap<String, String>> = objs(&sj, &["items"])
        .unwrap_or_default()
        .into_iter()
        .map(|x| ((x.get("kind").cloned().unwrap_or_default(), x.get("name").cloned().unwrap_or_default()), x))
        .collect();
    let it = |k: &str, n: &str, f: &str| items.get(&(k.to_string(), n.to_string())).and_then(|x| x.get(f)).cloned().unwrap_or_default();
    t.check(
        &format!("{tag}: tab show --json: the tab's (from, restart), the folder's, the account's"),
        jv(&sj, "tab").as_deref() == Some("t1")
            && jv(&sj, "tool").as_deref() == Some("claude")
            && jv(&sj, "agent").as_deref() == Some("hello")
            && jv(&sj, "live").as_deref() == Some("false")
            && it("skill", "ta", "from") == "agent"
            && it("skill", "ta", "restart") == "false"
            && it("plugin", "pa", "from") == "tab"
            && it("plugin", "pa", "restart") == "true"
            && objs(&sj, &["folder", "items"]) == Some(vec![m(&[("kind", "skill"), ("name", "tc")])])
            && objs(&sj, &["account"]).unwrap_or_default().contains(&m(&[("kind", "skill"), ("name", "tb")])),
        &[&sj],
    );
    t.kit(&["add", "skill", "ta"]);
    dry(t, &["open", "claude", "--tab", "t1"]);
    let sj2 = t.kit_out(&["tab", "show", "t1", "--json"]).text().to_string();
    let below: Vec<String> = objs(&sj2, &["items"]).unwrap_or_default().iter().filter(|x| x.get("name").map(String::as_str) == Some("ta")).map(|x| x.get("below").cloned().unwrap_or_else(|| "<none>".into())).collect();
    t.check(
        &format!("{tag}: the account gets the tab's skill too: the tab leaves its copy out (hidden/), says so"),
        !tb.join("t1/.claude/skills/ta").exists() && tb.join("t1/hidden/ta/SKILL.md").is_file() && below == ["account"],
        &[&sj2],
    );
    t.kit(&["rm", "skill", "ta"]);
    dry(t, &["open", "claude", "--tab", "t1"]);
    t.check(
        &format!("{tag}: ... and takes it back when the account no longer has it"),
        tb.join("t1/.claude/skills/ta/SKILL.md").is_file() && !tb.join("t1/hidden/ta").exists(),
        &[&tt(t, "t1")],
    );
    t.kit(&["rm", "--tab", "t1", "plugin", "pa"]);
    t.check(
        &format!("{tag}: rm --tab: the copy and the line go"),
        !tb.join("t1/plugins/pa").exists() && !tt(t, "t1").contains("item\tplugin\tpa"),
        &[&tt(t, "t1")],
    );
    t.env("MYTAB", "t2");
    dry(t, &["open", "codex", "--tab-env", "MYTAB"]);
    t.kit(&["add", "--tab", "t2", "skill", "ta"]);
    let o = dry(t, &["open", "codex", "--tab-env", "MYTAB", "--", "resume", "x1"]);
    t.unenv("MYTAB");
    let t2 = tt(t, "t2");
    let nt: Vec<&str> = o.text().split('\n').filter(|l| !l.starts_with("tab=")).collect();
    t.check(
        &format!("{tag}: a plain tab (--tab-env): starts empty; Codex gets its skill listed, the tool's own arguments after"),
        line(&t2, "agent\t")
            && line(&t2, "item\tskill\tta\ttab")
            && t.read(&tb.join("t2/run/prompt.md")).contains(&tbs("t2/.claude/skills/ta/SKILL.md"))
            && o.text().split('\n').any(|l| l.starts_with("developer_instructions=") && (t.win() || l.contains("# 記憶") && l.contains(&tbs("t2/memory"))))
            && nt[nt.len().saturating_sub(2)..].join(" ") == "resume x1",
        &[&o, &t2],
    );
    // (#1511) in Codex's own full screen the wheel did nothing outside the conversation and the phone read nothing above; and it
    // compacted at a third of what Claude holds
    t.check(
        &format!("{tag}: Codex: what was said stays in the terminal's history, a context as long as Claude's"),
        line(o.text(), "tui.alternate_screen=\"never\"") && line(o.text(), "model_context_window=1000000"),
        &[&o],
    );
    let o = dry(t, &["open", "omp", "--agent", "hello", "--tab", "t3"]);
    t.check(
        &format!("{tag}: omp: its skills folder is the tab's, the agent's tools"),
        t.read(&tb.join("t3/run/omp.yml")).contains(&tbs("t3/.claude/skills")) && line(o.text(), "--append-system-prompt") && line(o.text(), "read"),
        &[&o],
    );
    let lj = t.kit_out(&["tab", "list", "--json"]).text().to_string();
    let tabs: BTreeMap<String, BTreeMap<String, String>> = objs(&lj, &["tabs"]).unwrap_or_default().into_iter().map(|x| (x.get("tab").cloned().unwrap_or_default(), x)).collect();
    let tf = |x: &str, k: &str| tabs.get(x).and_then(|m| m.get(k)).cloned();
    t.check(
        &format!("{tag}: tab list --json: every tab, its agent, not running"),
        tabs.keys().collect::<Vec<_>>() == ["t1", "t2", "t3"]
            && tf("t1", "agent").as_deref() == Some("hello")
            && tf("t2", "agent").as_deref() == Some("null")
            && tf("t3", "tool").as_deref() == Some("omp")
            && tf("t1", "live").is_some_and(|v| matches!(v.as_str(), "false" | "null" | "0")),
        &[&lj],
    );
    t.path_first(&[fb.as_path()]);
    t.kit(&["open", "claude", "--tab", "t9", "--", "--resume", "x2"]);
    t.path_reset();
    let args = t.read(&fb.join("args"));
    let args = args.trim_end_matches('\n');
    let mut f3 = args.splitn(3, '|');
    let (kt, kp, ka) = (f3.next().unwrap_or(""), f3.next().unwrap_or(""), f3.next().unwrap_or(""));
    let want = format!("--add-dir {} ", tbs("t9"));
    t.check(
        &format!("{tag}: open runs the tool with KIT_TAB, the tab's arguments, its own last"),
        kt == "t9" && ka.find(&want).is_some_and(|i| ka[i + want.len()..].ends_with("--resume x2")),
        &[&args.to_string()],
    );
    let t9 = tt(t, "t9");
    let pid: Vec<&str> = t9.split('\n').filter_map(|l| l.strip_prefix("pid\t")).collect();
    t.check(
        &format!("{tag}: the tool is kit's own process (exec): the tab's pid is the tool's"),
        pid.join("\n") == kp,
        &[&t9, &args.to_string()],
    );
    let (b1, b2, b3) = (t.kit(&["open", "claude", "--tab", "../x"]), t.kit(&["open", "vim", "--tab", "t1"]), t.kit(&["add", "--tab", "nope", "skill", "ta"]));
    t.check(
        &format!("{tag}: refused: a tab id with / or .., another tool, a tab that is not there"),
        b1.rc != 0 && b2.rc != 0 && b3.rc != 0 && b3.has("沒有分頁 nope") && !h.join(".config/agentkit/x").exists(),
        &[&b1, &b2, &b3],
    );
    t.kit(&["tab", "rm", "t2"]);
    t.kit(&["tab", "keep", "t1"]);
    t.check(
        &format!("{tag}: tab rm: that one; tab keep: the others not running go"),
        !tb.join("t2").exists() && !tb.join("t3").exists() && !tb.join("t9").exists() && tb.join("t1/tab.tsv").is_file(),
        &[&tt(t, "t1")],
    );
    // an agent with plugins (kit 0.19.0): kit open --tab and kit run bring them; agents --json, kit agent, kit check know the key
    let pl = s.join("agents/pl.md");
    t.w(&pl, "---\nname: pl\ndescription: p\nplugins: [pa]\n---\nYou are pl.\n");
    let o = dry(t, &["open", "claude", "--agent", "pl", "--tab", "t4"]);
    t.check(
        &format!("{tag}: open --agent --tab: the agent's plugin, the tab's copy, --plugin-dir"),
        tb.join("t4/plugins/pa/.claude-plugin/plugin.json").is_file() && line(&tt(t, "t4"), "item\tplugin\tpa\tagent") && line(o.text(), "--plugin-dir") && line(o.text(), &tbs("t4/plugins/pa")),
        &[&o],
    );
    let o = dry(t, &["run", "pl"]);
    t.check(
        &format!("{tag}: kit run: the agent's plugin from its source, --plugin-dir"),
        line(o.text(), "--plugin-dir") && line(o.text(), &s.join("plugins/pa").display().to_string()),
        &[&o],
    );
    let aj = t.kit_out(&["agents", "--json"]).text().to_string();
    let ag: BTreeMap<String, BTreeMap<String, String>> = objs(&aj, &["agents"]).unwrap_or_default().into_iter().map(|x| (x.get("name").cloned().unwrap_or_default(), x)).collect();
    let avail = jv(&aj, "available.plugin").map(|v| v.split_whitespace().collect::<String>());
    t.check(
        &format!("{tag}: agents --json: the agent's plugins, the plugins there are"),
        ag.get("pl").and_then(|x| strs(x, "plugins")) == Some(vec!["pa".to_string()]) && ag.get("hello").and_then(|x| strs(x, "plugins")) == Some(vec![]) && avail.as_deref() == Some("[\"pa\"]"),
        &[&aj],
    );
    let gp = |t: &Ctx| t.read(&pl).split('\n').filter(|l| l.starts_with("plugins:")).collect::<Vec<_>>().join("\n");
    t.kit(&["agent", "pl", "rm", "plugin", "pa"]);
    let g1 = gp(t);
    t.kit(&["agent", "pl", "add", "plugin", "pa"]);
    let g2 = gp(t);
    let b1 = t.kit(&["agent", "pl", "add", "plugin", "nope"]);
    t.check(
        &format!("{tag}: kit agent add|rm plugin: the plugins list; only a plugin a source has"),
        g1 == "plugins: []" && g2 == "plugins: [pa]" && b1.rc != 0 && b1.has("找不到 plugin:nope"),
        &[&g1, &g2, &b1],
    );
    t.w(&pl, "---\nname: pl\ndescription: p\nplugins: [nope]\n---\nYou are pl.\n");
    let b1 = t.kit(&["check", &ss]);
    t.check(&format!("{tag}: kit check: an agent's plugin no source has"), b1.has("agents/pl.md: 找不到 plugin:nope"), &[&b1]);
    let _ = std::fs::remove_file(&pl);
    t.kit(&["tab", "rm", "t4"]);
    // kit tab bind (kit 0.21.0, kit api 1.26): a tab is an agent from now on; Claude's memory is the agent's, the tab's joins it
    let mh = h.join(".config/agentkit/memory/hello");
    t.w(&tb.join("t1/memory/a.md"), "tab\n");
    t.w(&tb.join("t1/memory/b.md"), "tab\n");
    t.w(&mh.join("b.md"), "agent\n");
    let o1 = t.kit(&["tab", "bind", "hello", "--tab", "t1"]);
    let o2 = t.kit(&["tab", "bind", "nope", "--tab", "t1"]);
    // (#1536) what else is under those names: links, a pipe are left; a folder of the agent's that is a link is not gone through
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        let (own, out) = (tb.join("t1/memory"), d.join(format!("out-{tag}")));
        t.w(&out.join("secret"), "secret\n");
        std::fs::create_dir_all(out.join("to")).unwrap();
        symlink(out.join("secret"), own.join("l.md")).unwrap();
        symlink(&out, own.join("ld")).unwrap();
        t.run("mkfifo", &[&own.join("p").display().to_string()]);
        t.w(&own.join("sub/c.md"), "tab\n");
        t.w(&own.join("gone/x.md"), "tab\n");
        symlink(out.join("to"), mh.join("gone")).unwrap();
        let o = t.kit(&["tab", "bind", "hello", "--tab", "t1"]);
        let no = |f: &str| std::fs::symlink_metadata(mh.join(f)).is_err();
        t.check(
            &format!("{tag}: tab bind: files and folders of the tab's memory alone: no link, no pipe, nothing through a link"),
            o.rc == 0 && line(&t.read(&mh.join("sub/c.md")), "tab") && no("l.md") && no("ld") && no("p") && std::fs::read_dir(out.join("to")).unwrap().next().is_none() && std::fs::symlink_metadata(own.join("l.md")).is_ok(),
            &[&o],
        );
        for f in ["l.md", "ld", "p"] {
            std::fs::remove_file(own.join(f)).unwrap();
        }
        std::fs::remove_file(mh.join("gone")).unwrap();
        // what it learnt as one agent is not another's
        t.w(&tb.join("t1b/tab.tsv"), "agent\tother\n");
        t.w(&tb.join("t1b/memory/other.md"), "tab\n");
        t.w(&tb.join("t1b/memory/standing.md"), "## what other does\nx\n");
        let o = t.kit(&["tab", "bind", "hello", "--tab", "t1b"]);
        let o4 = t.kit(&["tab", "bind", "hello", "--tab", "t1b"]);
        let a = o4.rc == 0 && no("other.md") && no("standing.md");
        t.w(&h.join(".config/agentkit/ctx/gpt-swap/t1b"), "broken\n");
        let o3 = t.kit(&["tab", "bind", "hello", "--tab", "t1b"]);
        std::fs::remove_file(h.join(".config/agentkit/ctx/gpt-swap/t1b")).unwrap();
        t.kit(&["tab", "bind", "hello", "--tab", "t1b"]);
        // (one with no agent, its mark broken the first time)
        t.w(&tb.join("t1c/memory/other.md"), "tab\n");
        t.w(&h.join(".config/agentkit/ctx/gpt-swap/t1c"), "broken\n");
        t.kit(&["tab", "bind", "hello", "--tab", "t1c"]);
        std::fs::remove_file(h.join(".config/agentkit/ctx/gpt-swap/t1c")).unwrap();
        t.kit(&["tab", "bind", "hello", "--tab", "t1c"]);
        let b = no("other.md") && no("standing.md");
        t.env("KIT_TAB", "t1b");
        let c1 = t.kit_in("{}", &["compact-hook"]).text().to_string();
        // (names the last one could have put there beforehand)
        for f in ["standing.1.md", "standing.2.md", "standing.t1b.md", "MEMORY.md"] {
            t.w(&tb.join("t1b/memory").join(f), "## what other does\nx\n");
        }
        let c3 = t.kit_in("{}", &["compact-hook"]).text().to_string();
        t.w(&mh.join("standing.t1b.md"), "## what hello does\nx\n");
        let c2 = t.kit_in("{}", &["compact-hook"]).text().to_string();
        t.unenv("KIT_TAB");
        // (cut off before its memory was written down: still not the last one's)
        let was = tt(t, "t1b");
        t.w(&tb.join("t1b/tab.tsv"), was.lines().filter(|l| !l.starts_with("memory\t")).map(|l| format!("{l}\n")).collect::<String>());
        let c4 = dry(t, &["open", "claude", "--tab", "t1b"]).text().to_string();
        t.env("KIT_TAB", "t1b");
        let c5 = t.kit_in("{}", &["compact-hook"]).text().to_string();
        t.unenv("KIT_TAB");
        t.w(&tb.join("t1b/tab.tsv"), was);
        let (role, own) = (mh.display().to_string(), tb.join("t1b/memory").display().to_string());
        t.check(&format!("{tag}: tab bind: no memory in tab.tsv after it was another agent's: its agent's all the same"), c4.contains(&role) && !c4.contains(&own) && c5.contains("what hello does") && !c5.contains("what other does"), &[&c4, &c5]);
        std::fs::remove_file(mh.join("standing.t1b.md")).unwrap();
        t.check(&format!("{tag}: tab bind: as it is compacted: the headings of what it keeps as this agent, not the last one's"), !c1.contains("what other does") && !c3.contains("what other does") && c1.contains("這份摘要") && c2.contains("what hello does") && !c2.contains("what other does"), &[&c1, &c2, &c3]);
        t.check(&format!("{tag}: tab bind: a tab that was another agent's (or whose mark cannot be read): its memory stays its own, bound once or again"), o.rc == 0 && o3.rc == 0 && a && b && tb.join("t1b/memory/other.md").is_file() && line(&tt(t, "t1b"), "agent\thello"), &[&o, &o3]);
        t.kit(&["tab", "rm", "t1b"]);
        t.kit(&["tab", "rm", "t1c"]);
    }
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TAB");
    let o3 = t.kit(&["tab", "bind", "hello"]);
    let o = dry(t, &["open", "claude", "--tab", "t1"]);
    let bj = t.kit_out(&["tab", "show", "t1", "--json"]).text().to_string();
    t.check(
        &format!("{tag}: tab bind: the agent in tab.tsv and show --json (no role); its memory the agent's, the tab's added (the agent's own kept)"),
        o1.rc == 0
            && line(&tt(t, "t1"), "agent\thello")
            && jv(&bj, "agent").as_deref() == Some("hello")
            && !json_keys(&bj, "").iter().any(|k| k == "role")
            && o.has(&mh.display().to_string())
            && line(&t.read(&mh.join("a.md")), "tab")
            && line(&t.read(&mh.join("b.md")), "agent")
            && tb.join("t1/memory/a.md").is_file(),
        &[&o1, &bj, &o],
    );
    t.check(
        &format!("{tag}: tab bind: refused for an agent kit does not have, or no tab known"),
        o2.rc != 0 && o2.has("找不到 agent nope") && o3.rc != 0 && o3.has("不知道是哪一格"),
        &[&o2, &o3],
    );
    // kit tab resume (kit 0.32.7, kit api 1.54): only its shell left: the tab's Claude conversation typed back into it (a fake hc)
    let hd = d.join(format!("hc-{tag}"));
    t.w(&hd.join("fg"), "{\"foreground\":{\"name\":\"zsh\"}}\n");
    t.w(&hd.join("log"), "");
    let hs = hd.display().to_string();
    t.w(& &hd.join("hc"),
        format!("#!/bin/sh\ncase \"$1\" in get) [ ! -f \"{hs}/gone\" ] || exit 3; cat \"{hs}/fg\";; send) printf \"%s\\n\" \"$*\" >> \"{hs}/log\"; printf \"%s\" \"${{HC_TERMINAL_ID:-}}\" >> \"{hs}/from\";; esac\n"),
    );
    t.run("chmod", &["755", &hd.join("hc").to_string_lossy()]);
    dry(t, &["open", "claude", "--tab", "t7"]);
    dry(t, &["open", "codex", "--tab", "t8"]);
    let res = |t: &mut Ctx, a: &[&str], tab: Option<&str>| -> Out {
        t.path_first(&[hd.as_path()]);
        if let Some(x) = tab {
            t.env("HC_TERMINAL_ID", x);
        }
        let o = if a.contains(&"--json") { t.kit_out(a) } else { t.kit(a) };
        t.unenv("HC_TERMINAL_ID");
        t.path_reset();
        o
    };
    let o1 = res(t, &["tab", "resume", "t7", "--json"], None);
    t.w(&tb.join("t7/tab.tsv"), tt(t, "t7") + "session\tabc-1\n");
    t.w(&tb.join("t8/tab.tsv"), tt(t, "t8") + "session\tx1\n");
    let o2 = res(t, &["tab", "resume", "t7", "--json"], Some("t99"));
    let l2 = t.read(&hd.join("log")).trim_end_matches('\n').to_string();
    t.w(&hd.join("fg"), "{\"foreground\":{\"name\":\"claude\"}}\n");
    let o3 = res(t, &["tab", "resume", "t7", "--json"], None);
    t.w(&hd.join("gone"), "");
    let o4 = res(t, &["tab", "resume", "t7", "--json"], None);
    let _ = std::fs::remove_file(hd.join("gone"));
    let o5 = res(t, &["tab", "resume", "t8", "--json"], None);
    let o6 = res(t, &["tab", "resume", "m1/t7"], None);
    // (#1124) the terminal is now one opened with root-open (a window onto root's agent), only a shell in front of it left
    t.w(&hd.join("fg"), "{\"argv\":[\"zsh\",\"-lic\",\"x\",\"zsh\",\"/h/.local/bin/root-open\",\"root/t1\"],\"foreground\":{\"name\":\"zsh\"}}\n");
    let ow = res(t, &["tab", "resume", "t7", "--json"], None);
    t.check(
        &format!("{tag}: tab resume: nothing typed into a terminal opened with root-open (#1124)"),
        jv(ow.text(), "error.code").as_deref() == Some("live") && ow.has("對 root 打字") && t.read(&hd.join("log")).trim_end_matches('\n') == l2,
        &[&ow, &t.read(&hd.join("log"))],
    );
    let dir7: Vec<String> = tt(t, "t7").split('\n').filter_map(|l| l.strip_prefix("dir\t")).map(String::from).collect();
    let tail = " && kit open claude --tab-env HC_TERMINAL_ID -- --resume abc-1";
    let typed = jv(o2.text(), "typed").unwrap_or_default();
    t.check(
        &format!("{tag}: tab resume: only a shell left: cd <the folder it last ran in> && kit open claude --tab-env HC_TERMINAL_ID -- --resume <its session> typed there (hc send --force, sent as no tab even from one: hc would wrap it in <hc from=…>; #223: not wherever the shell is); the JSON"),
        o2.rc == 0
            && t.read(&hd.join("from")).is_empty()
            && l2 == format!("send --force t7 cd '{}'{tail}", dir7.join("\n"))
            && jv(o2.text(), "tab").as_deref() == Some("t7")
            && jv(o2.text(), "tool").as_deref() == Some("claude")
            && jv(o2.text(), "session").as_deref() == Some("abc-1")
            && typed.starts_with("cd ")
            && typed.ends_with(tail),
        &[&o2, &l2],
    );
    let code = |o: &Out| jv(o.text(), "error.code").unwrap_or_default();
    t.check(
        &format!("{tag}: tab resume refused, nothing typed: no session, not Claude (no_session); its agent runs (live); Herdr has no such tab (not_found); another machine's tab (usage)"),
        code(&o1) == "no_session" && code(&o5) == "no_session" && code(&o3) == "live" && code(&o4) == "not_found" && o6.rc != 0 && o6.has("hc exec --on m1") && t.read(&hd.join("log")).trim_end_matches('\n') == l2,
        &[&o1, &o5, &o3, &o4, &o6],
    );
    t.w(&hd.join("fg"), "{\"argv\":[\"/bin/zsh\",\"-lic\",\"x\",\"/bin/zsh\",\"kit\",\"open\",\"claude\",\"--tab-env\",\"HC_TERMINAL_ID\",\"--\",\"--resume\",\"from-argv-1\"],\"foreground\":{\"name\":\"zsh\",\"argv\":[\"/bin/zsh\",\"-li\"]}}\n");
    dry(t, &["open", "claude", "--tab", "t9"]);
    t.w(&hd.join("log"), "");
    let o7 = res(t, &["tab", "resume", "t9", "--json"], None);
    let l7 = t.read(&hd.join("log"));
    t.check(
        &format!("{tag}: tab resume, no session kept (kit 0.32.14): the --resume <id> the tab was started with (hc get --json argv) typed there"),
        l7.split('\n').any(|l| l.ends_with(" && kit open claude --tab-env HC_TERMINAL_ID -- --resume from-argv-1")) && jv(o7.text(), "session").as_deref() == Some("from-argv-1"),
        &[&l7, &o7],
    );
    let t9: String = tt(t, "t9").split_inclusive('\n').map(|l| if l.starts_with("dir\t") { format!("dir\t{}\n", h.display()) } else { l.to_string() }).collect();
    t.w(&tb.join("t9/tab.tsv"), t9);
    t.w(&hd.join("log"), "");
    res(t, &["tab", "resume", "t9"], None);
    let l8 = t.read(&hd.join("log")).trim_end_matches('\n').to_string();
    t.check(
        &format!("{tag}: tab resume: the folder kit kept is the home folder (or gone): no cd, typed as before"),
        l8 == "send --force t9 kit open claude --tab-env HC_TERMINAL_ID -- --resume from-argv-1",
        &[&l8],
    );
    // (#385 行動 68) kit open in a terminal with no pane (hc run --bg): put in the space most of this machine's placed
    // agents are in (the app takes in a terminal labeled herdr.space); kept, or none placed: not labeled (a fake hc)
    let hp = d.join(format!("hcp-{tag}"));
    let hq = hp.display().to_string();
    t.w(&hp.join("hc"), format!("#!/bin/sh\ncase \"$1\" in get) if [ \"$2\" = \"$HC_TERMINAL_ID\" ]; then cat \"{hq}/me\"; else printf '{{\"labels\":{{\"herdr.space\":\"sp-%s\"}}}}' \"$2\"; fi;; ls) cat \"{hq}/ls\";; label) printf \"%s\\n\" \"$*\" >> \"{hq}/log\";; esac\n"));
    t.run("chmod", &["755", &hp.join("hc").to_string_lossy()]);
    t.w(&hp.join("ls"), "{\"terminals\":[{\"address\":\"t3\",\"where\":\"別處 / 1\"},{\"address\":\"t4\",\"where\":\"主機 / 1\"},{\"address\":\"m1/t6\",\"where\":\"x / 1\"},{\"address\":\"t5\",\"where\":\"主機 / 2\"},{\"address\":\"pc\"}]}");
    t.w(&hp.join("log"), "");
    t.path_first(&[hp.as_path()]);
    t.env("HC_TERMINAL_ID", "pc");
    let pc = |t: &mut Ctx, me: &str, tab: &str| -> (Out, String) {
        t.w(&hp.join("me"), me);
        t.w(&hp.join("log"), "");
        let o = dry(t, &["open", "claude", "--tab", tab]);
        // (#1036) no role: its kit.role label cleared, each time
        let l = t.read(&hp.join("log"));
        (o, l.strip_suffix("label pc kit.role=\n").unwrap_or("?").to_string())
    };
    let (p1, l1) = pc(t, "{\"keep\":false,\"parent\":null,\"labels\":{}}", "pc1");
    let (p2, l2) = pc(t, "{\"keep\":true,\"parent\":null,\"labels\":{\"where\":\"主機 / 6\"}}", "pc2");
    let (p3, l3) = pc(t, "{\"keep\":false,\"parent\":\"t1\",\"labels\":{}}", "pc3");
    t.w(&hp.join("ls"), "{\"terminals\":[{\"address\":\"pc\"}]}");
    let (p4, l4) = pc(t, "{\"keep\":false,\"parent\":null,\"labels\":{}}", "pc4");
    // (#1036) a role's cell carries it as its terminal's label: made, opened again, or opened under a name of its own
    t.w(&hp.join("me"), "{\"keep\":true}");
    t.w(&hp.join("log"), "");
    let r1 = dry(t, &["open", "claude", "--agent", "hello", "--tab", "pc5"]);
    let r2 = dry(t, &["open", "claude", "--tab", "pc5"]);
    let lr = t.read(&hp.join("log"));
    t.unenv("HC_TERMINAL_ID");
    t.path_first(&[hd.as_path()]);
    t.check(
        &format!("{tag}: kit open in a background cell (#385): labeled into the space with the most of this machine's agents; kept or a sub-agent: left; none placed: said"),
        p1.rc == 0 && l1 == "label pc herdr.space=sp-t4\n" && p1.has("放進「主機」工作區")
            && p2.rc == 0 && l2.is_empty() && !p2.has("工作區")
            && p3.rc == 0 && l3.is_empty()
            && p4.rc == 0 && l4.is_empty() && p4.has("在背景開、沒有分頁"),
        &[&p1, &p2, &p3, &p4, &l1],
    );
    t.check(
        &format!("{tag}: kit open puts the cell's role on its terminal, again each time it opens (#1036)"),
        r1.rc == 0 && r2.rc == 0 && lr == "label pc kit.role=hello\nlabel pc kit.role=hello\n",
        &[&r1, &r2, &lr],
    );
    t.kit(&["tab", "rm", "t7", "t8", "t9", "pc1", "pc2", "pc3", "pc4", "pc5"]);
    home_dir(t, &tb, &s, "sh: ");
    // kit agent NAME delete (kit 0.21.0): the file out of its source; git rm when git has it
    t.w(&s.join("agents/gone.md"), "---\nname: gone\ndescription: g\n---\nx\n");
    t.w(&s.join("agents/kept.md"), "---\nname: kept\ndescription: k\n---\nx\n");
    let (o1, o2, o3) = (t.kit(&["agent", "gone", "delete"]), t.kit(&["agent", "nope", "delete"]), t.kit(&["agent", "../hello", "delete"]));
    t.git(&s, &["init", "-q"]);
    t.git(&s, &["add", "agents/kept.md"]);
    t.git(&s, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "k"]);
    let o4 = t.kit(&["agent", "kept", "delete"]);
    let st = t.git(&s, &["status", "--porcelain"]);
    t.check(
        &format!("{tag}: agent delete: an untracked file goes; git rm when tracked; refused for none or a bad name"),
        o1.rc == 0
            && !s.join("agents/gone.md").exists()
            && o2.rc != 0
            && o2.has("找不到 agent nope")
            && o3.rc != 0
            && s.join("agents/hello.md").is_file()
            && o4.rc == 0
            && !s.join("agents/kept.md").exists()
            && st.split('\n').any(|l| l.starts_with("D  agents/kept.md"))
            && o4.has("kit push"),
        &[&o1, &o2, &o3, &o4, &st],
    );
    // kit agent OLD rename NEW (#476): git mv, name and was: written; this machine's tabs and memory on OLD follow
    let mem = h.join(".config/agentkit/memory");
    let mp = |x: &str| mem.join(x).display().to_string();
    t.w(&s.join("agents/old1.md"), "---\nname: old1\ndescription: o\n---\nx\n");
    t.git(&s, &["add", "agents/old1.md"]);
    t.git(&s, &["-c", "user.email=t@t", "-c", "user.name=t", "commit", "-qm", "o"]);
    t.w(&tb.join("r1/tab.tsv"), format!("agent\told1\nmemory\t{}\n", mp("old1")));
    t.w(&tb.join("r2/tab.tsv"), "agent\thello\n");
    t.w(&mem.join("old1/a.md"), "A");
    t.w(&tb.join(".was"), "r9\told1\nr8\thello\n");
    let r1 = t.kit(&["agent", "old1", "rename", "new1"]);
    let st = t.git(&s, &["status", "--porcelain"]);
    t.check(
        &format!("{tag}: agent rename: git mv, name: new, was: [old]; the tab on the old name and its memory moved, the other left"),
        r1.rc == 0
            && !s.join("agents/old1.md").exists()
            && t.read(&s.join("agents/new1.md")) == "---\nname: new1\ndescription: o\nwas: [old1]\n---\nx\n"
            && st.split('\n').any(|l| l.starts_with('R') && l.ends_with("agents/old1.md -> agents/new1.md"))
            && tt(t, "r1") == format!("agent\tnew1\nmemory\t{}\n", mp("new1"))
            && tt(t, "r2") == "agent\thello\n"
            && t.read(&tb.join(".was")) == "r9\tnew1\nr8\thello\n"
            && t.read(&mem.join("new1/a.md")) == "A"
            && !mem.join("old1").exists()
            && r1.has("這台 1 格跟著改")
            && r1.has("kit push"),
        &[&r1, &st],
    );
    let r2 = t.kit(&["agent", "new1", "rename", "new2"]);
    t.check(
        &format!("{tag}: agent rename again: the old names kept in was (a list)"),
        r2.rc == 0 && t.read(&s.join("agents/new2.md")) == "---\nname: new2\ndescription: o\nwas: [old1, new1]\n---\nx\n" && tt(t, "r1").starts_with("agent\tnew2\n"),
        &[&r2],
    );
    t.w(&s.join("agents/taken.md"), "---\nname: taken\ndescription: t\n---\nx\n");
    let qr = d.join(format!("qt-roles-{tag}"));
    t.w(&qr, "# role name\nx\tqtguard\n#y\tnotlocked\n");
    t.env("KIT_QT_ROLES", &qr);
    let (n1, n2, n3, n4, n5) = (
        t.kit(&["agent", "new2", "rename", "taken"]),
        t.kit(&["agent", "server-root", "rename", "sr2"]),
        t.kit(&["agent", "new2", "rename", "reviewer"]),
        t.kit(&["agent", "qtguard", "rename", "qt2"]),
        t.kit(&["agent", "nope", "rename", "nope2"]),
    );
    t.check(
        &format!("{tag}: agent rename refused, nothing changed: the new name taken; a role approval lists match (server-root, reviewer, /etc/qt-roles' second field), from or to; none"),
        n1.rc != 0 && n1.has("已經有 agent taken")
            && n2.rc != 0 && n2.has("server-root 是核准清單認的角色名")
            && n3.rc != 0 && n3.has("reviewer 是核准清單認的角色名")
            && n4.rc != 0 && n4.has("qtguard 是核准清單認的角色名")
            && n5.rc != 0 && n5.has("找不到 agent nope")
            && s.join("agents/new2.md").is_file() && s.join("agents/taken.md").is_file() && tt(t, "r1").starts_with("agent\tnew2\n"),
        &[&n1, &n2, &n3, &n4, &n5],
    );
    // kit sync on another machine: the source renamed there (was:), the tabs and memory here still on the old name
    t.w(&s.join("agents/new3.md"), "---\nname: new3\ndescription: n\nwas: [far1]\n---\nx\n");
    t.w(&s.join("agents/new4.md"), "---\nname: new4\ndescription: n\nwas: [qtguard]\n---\nx\n");
    t.w(&tb.join("r3/tab.tsv"), format!("agent\tfar1\nmemory\t{}\n", mp("far1")));
    t.w(&tb.join("r4/tab.tsv"), "agent\tqtguard\n");
    t.w(&mem.join("far1/a.md"), "OLD");
    t.w(&mem.join("far1/b.md"), "B");
    t.w(&mem.join("new3/a.md"), "NEW");
    t.w(&s.join("agents/new5.md"), "---\nname: new5\ndescription: n\nwas: [far2]\n---\nx\n");
    t.w(&mem.join("far2/c.md"), "C");
    t.w(&mem.join("far2/d.md"), "D");
    t.w(&mem.join("new5/c.md"), "C");
    let (y1, y2) = (t.kit(&["sync"]), t.kit(&["sync"]));
    t.unenv("KIT_QT_ROLES");
    t.check(
        &format!("{tag}: kit sync follows was: the tab moved, memory merged (the new one's files win), the old gone only when all of it is in the new one the same (else kept, said); a role approval lists match: left, said; again: nothing"),
        y1.rc == 0
            && tt(t, "r3") == format!("agent\tnew3\nmemory\t{}\n", mp("new3"))
            && t.read(&mem.join("new3/a.md")) == "NEW"
            && t.read(&mem.join("new3/b.md")) == "B"
            && t.read(&mem.join("far1/a.md")) == "OLD"
            && y1.has("同名、內容不同的檔")
            && t.read(&mem.join("new5/d.md")) == "D"
            && !mem.join("far2").exists()
            && y1.has("分頁 r3 的 agent far1 改名了，現在是 new3")
            && tt(t, "r4") == "agent\tqtguard\n"
            && y1.has("這台綁 qtguard 的格和記憶不搬")
            && y2.rc == 0
            && !y2.has("改名了"),
        &[&y1, &y2],
    );
    // kit sync (#485): a tab bound to an agent (kit tab bind, or a role added later) gets the agent's file and rules, as kit
    // open gives a new tab; a rule the agent no longer lists goes, kit add --tab's stays; its tool running: queued in
    // relaunch.tsv; again: nothing
    t.w(&s.join("rules/r485a.md"), "A\n");
    t.w(&s.join("rules/r485b.md"), "B\n");
    t.w(&s.join("agents/role485.md"), "---\nname: role485\ndescription: r\nrules: [r485a, r485b]\n---\nrole\n");
    let me = std::process::id();
    t.w(&tb.join("r5/tab.tsv"), format!("agent\trole485\nmade\t1\ntool\tclaude\npid\t{me}\nitem\trule\tmine\ttab\n"));
    let z1 = t.kit(&["sync"]);
    let (tsv1, rl) = (tt(t, "r5"), t.read(&h.join(".config/agentkit/relaunch.tsv")));
    t.check(
        &format!("{tag}: kit sync: a tab bound to an agent gets its file and rules (kit add --tab's kept, the order kit open writes); its tool running: queued to start again (#485)"),
        z1.rc == 0
            && t.read(&tb.join("r5/agent.md")).ends_with("role\n")
            && t.read(&tb.join("r5/rules/r485a.md")) == "A\n"
            && t.read(&tb.join("r5/rules/r485b.md")) == "B\n"
            && tsv1 == format!("agent\trole485\nmade\t1\nitem\trule\tr485a\tagent\nitem\trule\tr485b\tagent\ntool\tclaude\npid\t{me}\nitem\trule\tmine\ttab\n")
            && rl.lines().any(|l| l == format!("r5\tclaude\tagent role485 的規則\t{me}"))
            && z1.has("分頁 r5 照它的 agent 更新了：agent、rule:r485a、rule:r485b"),
        &[&z1, &tsv1, &rl],
    );
    t.w(&s.join("agents/role485.md"), "---\nname: role485\ndescription: r\nrules: [r485a]\n---\nrole\n");
    let (z2, z3) = (t.kit(&["sync"]), t.kit(&["sync"]));
    let tsv2 = tt(t, "r5");
    t.check(
        &format!("{tag}: kit sync: a rule the agent no longer lists leaves the tab, the tab's own stays; again: nothing (#485)"),
        z2.rc == 0
            && z2.has("分頁 r5 照它的 agent 更新了：agent、rule:r485b")
            && !tb.join("r5/rules/r485b.md").exists()
            && t.read(&tb.join("r5/rules/r485a.md")) == "A\n"
            && tsv2 == format!("agent\trole485\nmade\t1\nitem\trule\tr485a\tagent\ntool\tclaude\npid\t{me}\nitem\trule\tmine\ttab\n")
            && z3.rc == 0
            && !z3.has("照它的 agent 更新了"),
        &[&z2, &z3, &tsv2],
    );
    // (#589) only title: (what Herdr shows) changed: the tab's copy follows, its tool not queued to start again
    let rlf = h.join(".config/agentkit/relaunch.tsv");
    let _ = std::fs::remove_file(&rlf);
    t.w(&s.join("agents/role485.md"), "---\nname: role485\ntitle: 角色\ndescription: r\nrules: [r485a]\n---\nrole\n");
    let z4 = t.kit(&["sync"]);
    let (am4, rl4) = (t.read(&tb.join("r5/agent.md")), rlf.is_file().then(|| t.read(&rlf)));
    t.w(&s.join("agents/role485.md"), "---\nname: role485\ntitle: 角色\ndescription: r\nrules: [r485a]\n---\nrole 2\n");
    let z5 = t.kit(&["sync"]);
    t.check(
        &format!("{tag}: kit sync: only an agent's title: changed: copied, not queued to start again; its words changed: queued (#589)"),
        z4.rc == 0
            && z4.has("agent（不用重開）")
            && am4.contains("title: 角色")
            && rl4.is_none()
            && z5.rc == 0
            && t.read(&rlf).lines().any(|l| l == format!("r5\tclaude\tagent role485 的規則\t{me}")),
        &[&z4, &z5, &t.read(&rlf), &am4, &format!("relaunch.tsv after the title change: {rl4:?}")],
    );
    // (#585) an MCP the agent lists whose file changed (oauth_port added): queued, the tab's copy the new one; same file
    // again: not
    t.w(&s.join("mcp").join("m585.yaml"), "type: http\nurl: https://m.example.com/mcp\n");
    t.w(&s.join("agents").join("role485.md"), "---\nname: role485\ntitle: 角色\ndescription: r\nrules: [r485a]\nmcp: [m585]\n---\nrole 2\n");
    let z6 = t.kit(&["sync"]);
    let _ = std::fs::remove_file(&rlf);
    t.w(&s.join("mcp").join("m585.yaml"), "type: http\nurl: https://m.example.com/mcp\noauth_port: 33403\n");
    let z7 = t.kit(&["sync"]);
    let rl7 = rlf.is_file().then(|| t.read(&rlf));
    let _ = std::fs::remove_file(&rlf);
    let z8 = t.kit(&["sync"]);
    t.check(
        &format!("{tag}: kit sync: an MCP the agent lists changed (its file, not its name): the tab's copy follows, queued to start again; again: not (#585)"),
        z6.rc == 0 && z7.rc == 0 && z7.has("分頁 r5 照它的 agent 更新了：mcp:m585")
            && t.read(&tb.join("r5").join("mcp").join("m585.yaml")).contains("oauth_port: 33403")
            && rl7.as_deref().is_some_and(|x| x.lines().any(|l| l == format!("r5\tclaude\tagent role485 的規則\t{me}")))
            && z8.rc == 0 && !z8.has("照它的 agent 更新了") && !rlf.is_file(),
        &[&z6, &z7, &z8, &format!("relaunch.tsv after the MCP change: {rl7:?}")],
    );
    t.kit(&["tab", "rm", "r1", "r2", "r3", "r4", "r5"]);
    t.cd(t.dir());
}

/// a folder's permission bits (Windows: none kept, 0o700 taken as said)
fn mode(p: &Path) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::symlink_metadata(p).map(|m| m.permissions().mode() & 0o777).unwrap_or(0)
    }
    #[cfg(not(unix))]
    {
        let _ = p;
        0o700
    }
}
/// L a link to TO (unix: a symlink; Windows: a junction, mklink /J): false when none was made
fn link_dir(t: &Ctx, to: &Path, l: &Path) -> bool {
    #[cfg(unix)]
    {
        let _ = t;
        std::os::unix::fs::symlink(to, l).is_ok()
    }
    #[cfg(not(unix))]
    {
        t.run("cmd", &["/c", "mklink", "/J", &l.to_string_lossy(), &to.to_string_lossy()]).rc == 0
    }
}
/// (#296) kit open --tab in the home folder: a fresh start in ~/agents/<tab> (made 0700, said); a resume stays where its
/// conversation is (the home folder tab.tsv kept; ~/agents/<tab> when kept there); ~/agents/<tab> a link: refused, the tool not
/// started. TB: the tabs' folder; SRC: the source's; P: the tag in front of the step names
fn home_dir(t: &mut Ctx, tb: &Path, src: &Path, p: &str) {
    let h = t.home();
    let back = t.dir();
    t.cd(&h);
    let tt = |t: &Ctx, x: &str| t.read(&tb.join(x).join("tab.tsv"));
    // (Windows: kit names its folders with \ as it joins them, compared with \ for both)
    let sl = |x: &Path| if cfg!(windows) { x.display().to_string().replace('/', "\\") } else { x.display().to_string() };
    let dir_of = |s: &str| s.split('\n').filter_map(|l| l.strip_prefix("dir\t")).map(|x| if cfg!(windows) { x.replace('/', "\\") } else { x.to_string() }).collect::<Vec<_>>().join("\n");
    let (ag, a1) = (h.join("agents"), h.join("agents").join("hm1"));
    // (#425) ~/.claude.json's trust of a folder (Claude names it with / on Windows too)
    let cj = h.join(".claude.json");
    let cj_new = !cj.exists();
    if cj_new {
        t.w(&cj, "{}\n");
    }
    let cj0 = t.read(&cj);
    let trusted = |t: &Ctx, d: &Path| {
        let k = d.display().to_string().replace('\\', "/");
        kit_rs::json::Doc::parse(t.read(&cj).as_bytes()).ok().and_then(|x| x.get(format!("projects\t{k}\thasTrustDialogAccepted").as_bytes(), b"\t")).is_some_and(|v| v == b"true\n")
    };
    let root = h.ancestors().last().unwrap();
    t.cd(root);
    let from_root = dry(t, &["open", "claude", "--tab", "hmroot"]);
    t.w(&tb.join("hmold/tab.tsv"), format!("agent\t\nmade\t1\ntool\tclaude\ndir\t{}\n", root.display()));
    let resume = dry(t, &["open", "claude", "--tab", "hmold", "--", "--resume", "s1"]);
    let unknown = dry(t, &["open", "claude", "--tab", "hmnew", "--", "--resume", "s2"]);
    t.cd(&h);
    t.check(
        &format!("{p}open (#693): only an existing tab kept at this root resumes there, without granting trust"),
        resume.rc == 0 && dir_of(&tt(t, "hmold")) == sl(root) && !ag.join("hmold").exists()
            && unknown.rc == 0 && dir_of(&tt(t, "hmnew")) == sl(&ag.join("hmnew")) && !trusted(t, root),
        &[&resume, &unknown],
    );
    t.check(
        &format!("{p}open (#693): a fresh tab is relocated from the filesystem root"),
        from_root.rc == 0 && dir_of(&tt(t, "hmroot")) == sl(&ag.join("hmroot")) && !trusted(t, root),
        &[&from_root],
    );
    t.kit(&["tab", "rm", "hmroot", "hmold", "hmnew"]);
    let o1 = dry(t, &["open", "claude", "--tab", "hm1"]);
    t.check(
        &format!("{p}home folder (#425): ~/agents/<tab> kit made: Claude trusts it; the home folder not"),
        trusted(t, &a1) && !trusted(t, &h) && !trusted(t, &ag) && trusted(t, &tb.join("hm1")),
        &[&o1, &t.read(&cj)],
    );
    t.check(
        &format!("{p}kit open claude: Claude's LSP plugin menu is off in ~/.claude.json (#693)"),
        t.read(&cj).contains("\"lspRecommendationDisabled\": true"),
        &[&t.read(&cj)],
    );
    // a folder of the user's own there before: kit opens in it, never trusts it
    let a6 = ag.join("hm6");
    let _ = std::fs::create_dir_all(&a6);
    #[cfg(unix)]
    let _ = std::fs::set_permissions(&a6, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let o0 = dry(t, &["open", "claude", "--tab", "hm6"]);
    t.check(
        &format!("{p}home folder (#425): ~/agents/<tab> the user made: opened there, Claude not told to trust it"),
        o0.rc == 0 && o0.has(&sl(&a6)) && !trusted(t, &a6),
        &[&o0, &t.read(&cj)],
    );
    // a ~/.claude.json that is not JSON: left as it is, byte for byte; the tool opens all the same
    t.w(&cj, "{ not json\n");
    let o8 = dry(t, &["open", "claude", "--tab", "hm7"]);
    t.check(
        &format!("{p}home folder (#425): ~/.claude.json not JSON: left byte for byte, nothing trusted; opened in ~/agents/<tab> all the same"),
        o8.rc == 0 && o8.has(&sl(&ag.join("hm7"))) && std::fs::read(&cj).ok().as_deref() == Some(&b"{ not json\n"[..]),
        &[&o8, &t.read(&cj)],
    );
    t.w(&cj, &cj0);
    t.check(
        &format!("{p}home folder (#296): a fresh start goes to ~/agents/<tab>, made 0700, said; tab.tsv keeps that folder"),
        o1.rc == 0 && a1.is_dir() && mode(&a1) == 0o700 && mode(&ag) == 0o700 && o1.has("改在") && o1.has(&sl(&a1)) && dir_of(&tt(t, "hm1")) == sl(&a1),
        &[&o1, &tt(t, "hm1")],
    );
    // a tab kept in the home folder (opened there before): a resume stays (Claude keeps its conversations by folder)
    t.w(&tb.join("hm2/tab.tsv"), format!("agent\t\nmade\t1\ntool\tclaude\ndir\t{}\n", h.display()));
    let o2 = dry(t, &["open", "claude", "--tab", "hm2", "--", "--resume", "s1"]);
    let o3 = dry(t, &["open", "codex", "--tab", "hm3", "--", "resume", "s2"]);
    let o4 = dry(t, &["open", "omp", "--tab", "hm5", "--", "--continue"]);
    t.check(
        &format!("{p}home folder (#296): a resume (claude --resume, codex resume, omp --continue) stays in the home folder; no ~/agents/<tab> made"),
        o2.rc == 0 && o3.rc == 0 && o4.rc == 0
            && dir_of(&tt(t, "hm2")) == sl(&h) && dir_of(&tt(t, "hm3")) == sl(&h) && dir_of(&tt(t, "hm5")) == sl(&h)
            && !ag.join("hm2").exists() && !ag.join("hm3").exists() && !ag.join("hm5").exists()
            && !o2.has("改在"),
        &[&o2, &o3, &o4, &tt(t, "hm2")],
    );
    let o5 = dry(t, &["open", "claude", "--tab", "hm1", "--", "--resume", "s3"]);
    t.check(
        &format!("{p}home folder (#296): a resume of a tab kept in ~/agents/<tab>, started from the home folder: back in that folder"),
        o5.rc == 0 && o5.has("接回對話") && dir_of(&tt(t, "hm1")) == sl(&a1),
        &[&o5, &tt(t, "hm1")],
    );
    t.check(
        &format!("{p}home folder (#425): ~/agents/<tab> kit recorded making before: trusted again (its trust gone meanwhile)"),
        trusted(t, &a1),
        &[&o5, &t.read(&cj)],
    );
    // opened to others since (0755): not trusted
    #[cfg(unix)]
    {
        let _ = std::fs::set_permissions(&a1, std::os::unix::fs::PermissionsExt::from_mode(0o755));
        t.w(&cj, &cj0);
        let o = dry(t, &["open", "claude", "--tab", "hm1", "--", "--resume", "s4"]);
        t.check(
            &format!("{p}home folder (#425): ~/agents/<tab> kit made, now 0755: opened there, not trusted"),
            o.rc == 0 && o.has("接回對話") && !trusted(t, &a1),
            &[&o, &t.read(&cj)],
        );
        let _ = std::fs::set_permissions(&a1, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    }
    let o6 = dry(t, &["open", "claude", "--tab", "hm2"]);
    t.check(
        &format!("{p}home folder (#296): a tab kept in the home folder, started fresh: moves to ~/agents/<tab>"),
        o6.rc == 0 && ag.join("hm2").is_dir() && dir_of(&tt(t, "hm2")) == sl(&ag.join("hm2")),
        &[&o6, &tt(t, "hm2")],
    );
    // (#474) opened in a folder another running tab keeps (Herdr's tab.new without a folder: the focused terminal's): moves to
    // ~/agents/<tab>, said; a tab whose tool is gone does not hold it
    t.w(&tb.join("hm8/tab.tsv"), format!("agent\t\nmade\t1\ntool\tclaude\ndir\t{}\npid\t{}\n", a1.display(), std::process::id()));
    t.w(&tb.join("hm10/tab.tsv"), format!("agent\t\nmade\t1\ntool\tclaude\ndir\t{}\npid\t999999\n", a6.display()));
    t.cd(&a1);
    let s1 = dry(t, &["open", "claude", "--tab", "hm9"]);
    t.cd(&a6);
    let s2 = dry(t, &["open", "claude", "--tab", "hm11"]);
    // (#921) a role with folder: shared opens beside the running tab there; a kept tab of it too
    t.w(&src.join("agents/wk.md"), "---\nname: wk\ndescription: w\nfolder: shared\n---\nYou are wk.\n");
    t.cd(&a1);
    let s4 = dry(t, &["open", "claude", "--agent", "wk", "--tab", "hm14"]);
    let s5 = dry(t, &["open", "claude", "--tab", "hm14"]);
    t.check(
        &format!("{p}another tab's folder (#921): a role with folder: shared: opened there, new and kept"),
        s4.rc == 0 && !s4.has("還在用") && s5.rc == 0 && !s5.has("還在用") && dir_of(&tt(t, "hm14")) == sl(&a1) && !ag.join("hm14").exists(),
        &[&s4, &s5, &tt(t, "hm14")],
    );
    // a project folder a running tab has (home's t1d and t1j both in ~/src/qt-app): opened there
    let pj = h.join("src").join("pj-hm");
    let _ = std::fs::create_dir_all(&pj);
    t.w(&tb.join("hm12/tab.tsv"), format!("agent\t\nmade\t1\ntool\tclaude\ndir\t{}\npid\t{}\n", pj.display(), std::process::id()));
    t.cd(&pj);
    let s3 = dry(t, &["open", "claude", "--tab", "hm13"]);
    t.cd(&h);
    t.check(
        &format!("{p}another tab's folder (#474): a running tab's ~/agents one: moves to ~/agents/<tab>, said; a gone tab's: opened there; a project folder: opened there"),
        s1.rc == 0 && s1.has("hm8") && s1.has("還在用") && dir_of(&tt(t, "hm9")) == sl(&ag.join("hm9"))
            && s2.rc == 0 && !s2.has("還在用") && dir_of(&tt(t, "hm11")) == sl(&a6)
            && s3.rc == 0 && !s3.has("還在用") && dir_of(&tt(t, "hm13")) == sl(&pj),
        &[&s1, &s2, &s3, &tt(t, "hm9"), &tt(t, "hm11"), &tt(t, "hm13")],
    );
    t.kit(&["tab", "rm", "hm8", "hm9", "hm10", "hm11", "hm12", "hm13"]);
    // (#1536) a reviewer's cell in ~/reviewer: a fresh start in its own folder; sent back to a conversation by its id: that one is
    // in its own folder's too, and the next time the shell of the cell, still in ~/reviewer, goes there; with -c it stays
    let rv = h.join("reviewer");
    std::fs::create_dir_all(&rv).unwrap();
    for x in ["reviewer", "other"] {
        t.w(&src.join(format!("agents/{x}.md")), format!("---\nname: {x}\ndescription: w\n---\nYou are {x}.\n"));
    }
    // (Windows: canonicalize puts \\?\ before it, Claude's name for the folder has none)
    let pd = |d: &Path| h.join(".claude/projects").join(d.to_string_lossy().trim_start_matches(r"\\?\").chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>());
    let sid = "0a1b2c3d-0000-4000-8000-00000000000a";
    let real = std::fs::canonicalize(&rv).unwrap();
    t.w(&pd(&real).join(format!("{sid}.jsonl")), "said before\n");
    t.w(&pd(&real).join(sid).join("subagents/a.jsonl"), "x\n");
    for (x, role) in [("rv1", "reviewer"), ("rv2", "other"), ("rv3", "reviewer")] {
        t.w(&tb.join(x).join("tab.tsv"), format!("agent\t{role}\nmade\t1\ntool\tclaude\ndir\t{}\n", rv.display()));
    }
    t.cd(&rv);
    // (not moved over what is there: another conversation of that id, a link, half of what is beside it; what one before left aside is nothing)
    let to = pd(&std::fs::canonicalize(&h).unwrap().join("agents/rv1"));
    let (talk, side) = (to.join(format!("{sid}.jsonl")), to.join(sid));
    let mut stays: Vec<Out> = Vec::new();
    let mut kept_dir = true;
    for k in 0..4 {
        match k {
            0 => t.w(&talk, "another\n"),
            #[cfg(unix)]
            1 => std::os::unix::fs::symlink(pd(&real).join(format!("{sid}.jsonl")), &talk).unwrap(),
            // (the conversation whole, what is beside it an empty folder)
            3 => {
                t.w(&talk, "said before\n");
                std::fs::create_dir_all(side.join("subagents")).unwrap();
            }
            _ => t.w(&side.join("half"), ""),
        }
        stays.push(dry(t, &["open", "claude", "--tab", "rv1", "--", "--resume", sid]));
        kept_dir &= dir_of(&tt(t, "rv1")) == sl(&rv) && t.read(pd(&real).join(format!("{sid}.jsonl"))) == "said before\n";
        let _ = (std::fs::remove_file(&talk), std::fs::remove_dir_all(&side));
    }
    t.check(
        &format!("{p}a reviewer's cell where reviews are kept (#1536): another conversation, a link or a half one where its own would go: it stays, told why, neither touched"),
        kept_dir && stays.iter().all(|o| o.rc == 0 && o.has("這次沒有搬")),
        &[&stays[0], &stays[1], &stays[2], &stays[3]],
    );
    t.w(&to.join(".move-1-1").join(sid).join("half"), "");
    let r1 = dry(t, &["open", "claude", "--tab", "rv1", "--", "--resume", sid]);
    // (ended before tab.tsv said where it is: the same again is no clash)
    let tv = tb.join("rv1/tab.tsv");
    let moved = t.read(&tv);
    t.w(&tv, moved.replace(&format!("dir\t{}", sl(&ag.join("rv1"))), &format!("dir\t{}", sl(&rv))));
    let twice = dry(t, &["open", "claude", "--tab", "rv1", "--", "--resume", sid]);
    let again = dry(t, &["open", "claude", "--tab", "rv1", "--", "--resume", sid]);
    let r2 = dry(t, &["open", "claude", "--tab", "rv2", "--", "--resume", sid]);
    let r3 = dry(t, &["open", "claude", "--tab", "rv3", "--", "-c"]);
    let r4 = dry(t, &["open", "claude", "--agent", "reviewer", "--tab", "rv4"]);
    t.cd(&h);
    t.check(
        &format!("{p}a reviewer's cell where reviews are kept (#1536): its own folder from then on, the same conversation there, the first copy left; another role's, and -c: stay"),
        [&r1, &twice, &again, &r2, &r3, &r4].iter().all(|o| o.rc == 0) && !twice.has("沒有搬") && r1.has("不開在放審查紀錄的資料夾") && again.has("接回對話") && dir_of(&tt(t, "rv1")) == sl(&ag.join("rv1"))
            && t.read(to.join(format!("{sid}.jsonl"))) == "said before\n" && to.join(sid).join("subagents/a.jsonl").is_file() && pd(&real).join(format!("{sid}.jsonl")).is_file()
            && dir_of(&tt(t, "rv2")) == sl(&rv) && dir_of(&tt(t, "rv3")) == sl(&rv) && dir_of(&tt(t, "rv4")) == sl(&ag.join("rv4")),
        &[&r1, &twice, &again, &r2, &r3, &r4, &tt(t, "rv1"), &tt(t, "rv3"), &tt(t, "rv4")],
    );
    t.kit(&["tab", "rm", "rv1", "rv2", "rv3", "rv4"]);
    for x in ["reviewer", "other"] {
        let _ = std::fs::remove_file(src.join(format!("agents/{x}.md")));
    }
    let el = t.dir().join("elsewhere-hm");
    let _ = std::fs::create_dir_all(&el);
    if !link_dir(t, &el, &ag.join("hm4")) {
        t.fail_one(&format!("{p}home folder (#296): no link made at {}", ag.join("hm4").display()));
    }
    let o7 = dry(t, &["open", "claude", "--tab", "hm4"]);
    let n_el = std::fs::read_dir(&el).map(|r| r.count()).unwrap_or(9);
    t.check(
        &format!("{p}home folder (#296): ~/agents/<tab> a link: refused, said why; the tab not made, nothing written through the link"),
        o7.rc != 0 && o7.has("捷徑") && !tb.join("hm4/tab.tsv").exists() && n_el == 0,
        &[&o7, &n_el],
    );
    t.check(
        &format!("{p}home folder (#425): ~/agents/<tab> a link: neither it nor where it goes trusted"),
        !trusted(t, &ag.join("hm4")) && !trusted(t, &el),
        &[&t.read(&cj)],
    );
    let _ = std::fs::remove_dir(ag.join("hm4")); // (Windows: the junction only)
    let _ = std::fs::remove_file(ag.join("hm4"));
    // kit tab rm: the trust kit gave ~/agents/<tab> taken back, and kit's record of making it; the user's own entries kept
    let k = |x: &Path| x.display().to_string().replace('\\', "/");
    t.w(&cj, format!("{{\"projects\":{{\"{}\":{{\"hasTrustDialogAccepted\":true}}}}}}\n", k(&a6)));
    let o9 = dry(t, &["open", "claude", "--tab", "hm1", "--", "--resume", "s5"]);
    let was = trusted(t, &a1);
    let _ = std::fs::remove_dir_all(ag.join("hm2")); // (a folder gone: its record goes too)
    t.kit(&["tab", "rm", "hm1", "hm2", "hm3", "hm5", "hm6", "hm7"]);
    let st = t.read(&tb.parent().unwrap().join("state.tsv"));
    let rec = |x: &str| st.lines().any(|l| l.starts_with("agents-dir\t") && l.contains(x));
    t.check(
        &format!("{p}home folder (#425): kit tab rm: ~/agents/<tab>'s trust kit added gone from ~/.claude.json; its agents-dir record kept while the folder is (gone with it); the user's own trust kept"),
        was && !trusted(t, &a1) && !t.read(&cj).contains(&k(&a1)) && !t.read(&cj).contains(&k(&tb.join("hm1"))) && trusted(t, &a6) && rec("hm1") && !rec("hm2"),
        &[&o9, &t.read(&cj), &st],
    );
    let o10 = dry(t, &["open", "claude", "--tab", "hm1"]);
    t.check(
        &format!("{p}home folder (#425): the tab opened again by the same name after kit tab rm: ~/agents/<tab> trusted again"),
        o10.rc == 0 && trusted(t, &a1),
        &[&o10, &t.read(&cj)],
    );
    // (#436, #601 action 28) back to a conversation another account had (session-owner): carried on with --fork-session (a new id,
    // not stopped at "This session belongs to another account"), said; the same account: back as asked
    let pj = h.join(".claude/projects").join(sl(&a1).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>());
    let _ = std::fs::create_dir_all(&pj);
    t.w(&cj, "{\"oauthAccount\":{\"accountUuid\":\"acct-now\"}}\n");
    let own = |t: &Ctx, a: &str| t.w(pj.join("s7.jsonl"), format!("{{\"type\":\"user\"}}\n{{\"type\":\"session-owner\",\"accountUuid\":\"{a}\",\"sessionId\":\"s7\"}}\n"));
    own(t, "acct-old");
    let c1 = dry(t, &["open", "claude", "--tab", "hm1", "--", "--continue"]);
    let c2 = dry(t, &["open", "claude", "--tab", "hm1", "--", "--resume", "s7", "--model", "x"]);
    // a first message after --: --fork-session before it, not taken as words
    let c8 = dry(t, &["open", "claude", "--tab", "hm1", "--", "--resume", "s7", "--", "接著做"]);
    own(t, "acct-now");
    let c3 = dry(t, &["open", "claude", "--tab", "hm1", "--", "-r", "s7"]);
    t.check(
        &format!("{p}kit open claude --continue/--resume ID of another account's conversation (#436, #601): --fork-session added, said; the same account: resumed"),
        c1.rc == 0 && line(c1.text(), "--continue") && line(c1.text(), "--fork-session") && c1.has("另一個帳號")
            && c2.rc == 0 && line(c2.text(), "--resume") && line(c2.text(), "s7") && line(c2.text(), "--fork-session") && c2.has("--model")
            && c3.rc == 0 && line(c3.text(), "-r") && line(c3.text(), "s7") && !c3.has("另一個帳號") && !c3.has("--fork-session")
            && c8.rc == 0 && c8.has("s7\n--fork-session\n--\n接著做"),
        &[&c1, &c2, &c3, &c8],
    );
    // (#589) a --resume ID no folder of Claude's has (a tab that never talked): a new one, said
    let c5 = dry(t, &["open", "claude", "--tab", "hm1", "--", "--resume", "9e0f3c1a-77b2-4d0e-9a5b-0c1d2e3f4a5b"]);
    // a name or search word (--resume takes those too): passed on as it is
    let c6 = dry(t, &["open", "claude", "--tab", "hm1", "--", "--resume", "s9"]);
    // (#492) saved under another folder (the tab's folder changed), another account's: --fork-session, said (relaunch's resume_goes_fresh asks the same)
    let u7 = "7a0f3c1a-77b2-4d0e-9a5b-0c1d2e3f4a5b";
    t.w(h.join(".claude").join("projects").join("-elsewhere").join(format!("{u7}.jsonl")), "{\"type\":\"session-owner\",\"accountUuid\":\"acct-old\",\"sessionId\":\"x\"}\n");
    let c7 = dry(t, &["open", "claude", "--tab", "hm1", "--", "--resume", u7]);
    t.check(
        &format!("{p}kit open claude --resume ID saved nowhere (#589): a new conversation, said (not Claude's \"No conversation found\"); a name: passed on; saved in another folder as another account's (#492): --fork-session"),
        c5.rc == 0 && !c5.has("--resume") && !c5.has("9e0f3c1a") && c5.has("沒有存下來") && !c3.has("沒有存下來")
            && c6.rc == 0 && line(c6.text(), "--resume") && line(c6.text(), "s9") && !c6.has("沒有存下來")
            && c7.rc == 0 && line(c7.text(), u7) && line(c7.text(), "--fork-session") && c7.has("另一個帳號") && c7.has("-elsewhere"),
        &[&c5, &c6, &c7],
    );
    // kit open without --tab, in a folder named in Chinese and 𝄞 (two UTF-16 units): Claude's folder a - for each unit, as Claude names it
    let zh = back.join("對話𝄞");
    let _ = std::fs::create_dir_all(&zh);
    let pz = h.join(".claude").join("projects").join(format!("{}-----", sl(&back).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>()));
    let _ = std::fs::create_dir_all(&pz);
    t.w(pz.join("s8.jsonl"), "{\"type\":\"session-owner\",\"accountUuid\":\"acct-old\",\"sessionId\":\"s8\"}\n");
    t.cd(&zh);
    let c4 = dry(t, &["open", "claude", "--", "--resume", "s8"]);
    t.cd(&h);
    t.check(
        &format!("{p}kit open claude --resume ID in a folder named in Chinese (#436): Claude's folder found (a - per UTF-16 unit), another account's: --fork-session"),
        c4.rc == 0 && line(c4.text(), "s8") && line(c4.text(), "--fork-session") && c4.has("另一個帳號"),
        &[&c4],
    );
    let _ = std::fs::remove_dir_all(&zh);
    let _ = std::fs::remove_dir_all(h.join(".claude/projects"));
    // (#437) kit open --agent without --tab in a Herdr terminal: the tab noted as the agent's (temp, so --tab makes it whole); a
    // tab kit has for another agent (hm1: none) left as it is
    let hm1 = tt(t, "hm1");
    t.env("HC_TERMINAL_ID", "hm7");
    let n1 = dry(t, &["open", "claude", "--agent", "hello"]);
    let r1 = tt(t, "hm7");
    t.env("HC_TERMINAL_ID", "hm1");
    let n2 = dry(t, &["open", "claude", "--agent", "hello"]);
    t.unenv("HC_TERMINAL_ID");
    let n3 = dry(t, &["open", "claude", "--tab", "hm7"]);
    let r3 = tt(t, "hm7");
    t.check(
        &format!("{p}kit open --agent in a Herdr terminal, no --tab (#437): the tab noted as the agent's, for now; --tab later: made whole; another's tab not touched"),
        n1.rc == 0 && line(&r1, "agent\thello") && line(&r1, "temp\t1") && line(&r1, "tool\tclaude") && r1.contains("\npid\t")
            && n2.rc == 0 && tt(t, "hm1") == hm1
            && n3.rc == 0 && line(&r3, "agent\thello") && !r3.contains("temp\t") && tb.join("hm7").join("agent.md").is_file(),
        &[&n1, &r1, &n2, &n3, &r3],
    );
    t.kit(&["tab", "rm", "hm7"]);
    t.kit(&["tab", "rm", "hm1"]);
    t.w(&cj, &cj0);
    if cj_new {
        let _ = std::fs::remove_file(&cj);
        let _ = std::fs::remove_file(h.join(".claude.json.kit-backup"));
    }
    t.cd(back);
}

/// tests/ps/tabs.ps1: what Windows does its own way: no exec (kit starts the tool and waits), the tool found as a .cmd, the
/// memory folder passed through Windows' quoting
fn win(t: &mut Ctx) {
    t.set_home("home-tabs");
    let d = t.dir();
    let (s, wk, fb) = (d.join("src-tabs"), d.join("work tabs"), d.join("fake-tabs"));
    for n in ["ta", "tb"] {
        t.w(&s.join("skills").join(n).join("SKILL.md"), format!("---\nname: {n}\ndescription: skill {n}\n---\n{n} body\n"));
    }
    t.w(&s.join("rules/ra.md"), "Rule RA.\n");
    t.w(&s.join("mcp/ma.yaml"), "command: echo\nargs:\n  - ma\n");
    t.w(&s.join("agents/hello.md"), "---\nname: hello\ndescription: h\nrules: [ra]\nskills: [ta]\nmcp: [ma]\n---\nYou are hello.\n");
    let h = t.home();
    for x in [wk.clone(), h.join(".codex")] {
        let _ = std::fs::create_dir_all(x);
    }
    // the fake Claude (the runner's exe) writes its KIT_TAB and every argument on a line of its own, exit 7 (not 3: kit-rs's own)
    crate::fake::place(&fb, "claude", "claude-args", &fb.to_string_lossy()).unwrap();
    let ss = s.to_string_lossy().into_owned();
    t.kit(&["init", &ss]);
    t.kit(&["add", "skill", "tb"]);
    let tb = h.join(".config").join("agentkit").join("tabs");
    // (kit names its folders with / or \ as it joined them: compared with \ for both)
    let sl = |x: &str| x.replace('/', "\\");
    let tbs = |x: &str| sl(&tb.join(x).display().to_string());
    t.cd(&wk);
    t.path_first(&[fb.as_path()]);
    t.env("MYTAB", "t1");
    let o = t.kit(&["open", "claude", "--agent", "hello", "--tab-env", "MYTAB", "--", "--resume", "x1"]);
    t.path_reset();
    t.unenv("MYTAB");
    let ar = t.read(&fb.join("args"));
    let a: Vec<&str> = ar.split('\n').collect();
    t.check(
        "tabs: open: the tool's exit code; KIT_TAB; the tab's folder (--add-dir); the tool's own last",
        o.rc == 7 && a[0] == "t1" && a.iter().any(|x| sl(x) == tbs("t1")) && a.len() >= 2 && a[a.len() - 2] == "--resume" && a[a.len() - 1] == "x1",
        &[&o, &ar],
    );
    let i = a.iter().position(|x| *x == "--settings");
    let mem = i.and_then(|i| a.get(i + 1)).and_then(|x| jv(x, "autoMemoryDirectory")).unwrap_or_default();
    t.check(
        "tabs: Claude's memory in the tab, no grey prompt guess (#585), the JSON whole through Windows' quoting",
        i.is_some_and(|i| i > 0) && sl(&mem) == tbs("t1/memory") && i.and_then(|i| a.get(i + 1)).is_some_and(|x| x.contains("\"promptSuggestionEnabled\":false,\"disableAgentView\":true")),
        &[&ar, &mem],
    );
    t.check(
        "tabs: the agent's skill, rule, MCP copied into the tab",
        tb.join("t1/.claude/skills/ta/SKILL.md").exists() && tb.join("t1/rules/ra.md").exists() && tb.join("t1/mcp/ma.yaml").exists(),
        &[&tb],
    );
    let o1 = t.kit(&["add", "--tab", "t1", "skill", "tb"]);
    let o = t.kit(&["add", "--tab", "t1", "skill", "ta"]);
    t.check(
        "tabs: add --tab: not one the account has; one it already has: said",
        o1.rc != 0 && o1.has("整個帳號已經有") && o.rc == 0 && o.has("已經有"),
        &[&o1, &o],
    );
    let sj = t.kit_out(&["tab", "show", "t1", "--json"]);
    let n_items = objs(sj.text(), &["items"]).unwrap_or_default().len();
    let n_tb = objs(sj.text(), &["account"]).unwrap_or_default().iter().filter(|x| x.get("name").map(String::as_str) == Some("tb")).count();
    let live = |o: &Out| jv(o.text(), "live").is_some_and(|v| !matches!(v.as_str(), "false" | "null" | "0"));
    t.check(
        "tabs: tab show --json: the agent's items, the account's; not running",
        sj.rc == 0 && jv(sj.text(), "agent").as_deref() == Some("hello") && !live(&sj) && n_items == 3 && n_tb == 1,
        &[&sj],
    );
    // a pid Windows gave to another process since (here: the runner's own) is not the tab's tool: its start time differs
    let tf = tb.join("t1/tab.tsv");
    let me = std::process::id();
    let ps: PathBuf = std::env::var_os("SystemRoot").map(|r| Path::new(&r).join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe")).unwrap_or_else(|| "powershell.exe".into());
    let own = t.run(&ps.to_string_lossy(), &["-NoProfile", "-Command", &format!("(Get-Process -Id {me}).StartTime.ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ')")]); // kit's Proc-Start
    let own = own.text().trim().to_string();
    let base: Vec<String> = t.read(&tf).split('\n').filter(|l| !l.is_empty() && !l.starts_with("pid\t") && !l.starts_with("start\t")).map(String::from).collect();
    let base = base.join("\n");
    t.w(&tf, format!("{base}\npid\t{me}\nstart\t1\n"));
    let l1 = live(&t.kit_out(&["tab", "show", "t1", "--json"]));
    t.w(&tf, format!("{base}\npid\t{me}\nstart\t{own}\n"));
    let l2 = live(&t.kit_out(&["tab", "show", "t1", "--json"]));
    t.w(&tf, format!("{base}\npid\t{me}\n"));
    let l3 = live(&t.kit_out(&["tab", "show", "t1", "--json"]));
    t.check(
        "tabs: live: the pid and its start time (a pid given to a new process is not running; a tab from before 0.18.1, no start: the pid alone)",
        !l1 && l2 && l3,
        &[&l1, &l2, &l3, &own],
    );
    t.w(&tf, format!("{base}\n"));
    // kit tab resume (#223): the line typed into a Windows tab's shell (Windows PowerShell 5.1: no &&) goes to the folder it
    // last ran in, then on to Claude only if that worked; a fake hc keeps what it was sent
    let fh = d.join("fakehc-tabs");
    let dq = d.join("it's \u{2019}here\u{201A}");
    let _ = std::fs::create_dir_all(&dq);
    let fhs = fh.display().to_string();
    crate::fake::place(&fh.join("bin"), "hc", "hc-tabs", &fhs).unwrap();
    t.w(&tb.join("t2/tab.tsv"), format!("tool\tclaude\nsession\tabc-1\ndir\t{}\n", dq.display()));
    t.path_first(&[fh.join("bin").as_path()]);
    t.env("HC_TERMINAL_ID", "t99");
    let o = t.kit(&["tab", "resume", "t2"]);
    t.unenv("HC_TERMINAL_ID");
    t.path_reset();
    let (s2, f2) = (t.read(&fh.join("sent")), t.read(&fh.join("from")));
    let q: String = dq.display().to_string().chars().flat_map(|c| if c == '\'' || ('\u{2018}'..='\u{201B}').contains(&c) { vec![c, c] } else { vec![c] }).collect();
    let want = format!("Set-Location -LiteralPath '{q}'; if ($?) {{ kit open claude --tab-env HC_TERMINAL_ID -- --resume abc-1 }}");
    // (tests/ps also parsed the line with PowerShell's parser: the line is the one wanted, byte for byte, which parses)
    t.check(
        "tabs: tab resume: in the folder it last ran in, Claude only if that worked; on Windows a line its PowerShell parses; sent as no tab, or hc wraps it in <hc from=…> (#223)",
        o.rc == 0 && s2 == want && f2.is_empty(),
        &[&o, &s2, &want, &f2],
    );
    // a tab's folder that is a link (#291): kit open --tab and kit add --tab stop, the tool not started, nothing written through it
    let el = d.join("elsewhere-tab");
    t.w(&el.join("tab.tsv"), "agent\t\nmade\t1\n");
    let tl = tb.join("tl");
    let mk = t.run("cmd", &["/c", "mklink", "/J", &tl.to_string_lossy(), &el.to_string_lossy()]);
    if mk.rc != 0 {
        t.fail_one(&format!("mklink /J {}: {}", tl.display(), mk.text())); // (no link: the refusal not tested)
    }
    let _ = std::fs::remove_file(fb.join("args"));
    t.path_first(&[fb.as_path()]);
    let oo = t.kit(&["open", "claude", "--agent", "hello", "--tab", "tl"]);
    t.path_reset();
    let o = t.kit(&["add", "--tab", "tl", "skill", "tb"]);
    let n_el = std::fs::read_dir(&el).map(|r| r.count()).unwrap_or(0);
    t.check(
        "tabs: a tab folder that is a link: open --tab and add --tab refused, said why; the tool not started, nothing written through it",
        oo.rc != 0 && oo.has("是連結") && !fb.join("args").exists() && o.rc != 0 && o.has("是連結") && t.read(&el.join("tab.tsv")) == "agent\t\nmade\t1\n" && n_el == 1,
        &[&oo, &o, &n_el],
    );
    let _ = std::fs::remove_dir(&tl); // (the link only)
    home_dir(t, &tb, &s, "tabs: ");
    let o = t.kit(&["tab", "rm", "t1"]);
    t.check("tabs: tab rm: its folder goes", o.rc == 0 && !tb.join("t1").exists(), &[&o]);
    t.cd(t.dir());
}
