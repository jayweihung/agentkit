//! What the tools get changes only when asked: kit sync --only, kit hold (tests/sh/hold.sh, tests/ps/hold.ps1). The sh side's
//! steps (its "sh:" run; the "ps:" run was kit.ps1's) on Linux and macOS, the ps side's own steps on Windows.
use crate::ctx::Ctx;
use std::path::Path;

/// grep -qx
fn line(s: &str, l: &str) -> bool {
    s.split('\n').any(|x| x == l)
}
/// the item KIND NAME of kit list --json's items: its value at PATH (keys joined by "."), as lib.sh's hj printed it (a string
/// without its quotes; "null" when not there)
fn hj(j: &str, kind: &str, name: &str, path: &str) -> String {
    let Ok(d) = kit_rs::json::Doc::parse(j.as_bytes()) else { return String::new() };
    let l = String::from_utf8_lossy(&d.leaves()).into_owned();
    let lv: Vec<Vec<&str>> = l.lines().map(|x| x.split('\t').collect()).collect();
    let at = |i: &str, k: &[&str]| lv.iter().find(|p| p.len() == k.len() + 3 && p[0] == "items" && p[1] == i && p[2..p.len() - 1] == *k).map(|p| p[p.len() - 1]);
    let Some(i) = lv.iter().filter(|p| p.len() == 4 && p[0] == "items" && p[2] == "kind" && p[3] == format!("\"{kind}\"")).map(|p| p[1]).find(|i| at(i, &["name"]) == Some(format!("\"{name}\"").as_str()))
    else {
        return String::new();
    };
    let k: Vec<&str> = path.split('.').collect();
    match at(i, &k) {
        None => "null".into(),
        Some(v) => v.strip_prefix('"').and_then(|x| x.strip_suffix('"')).unwrap_or(v).to_string(),
    }
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return win(t);
    }
    // ---------- what the tools get changes only when asked (kit 0.13.0, kit api 1.18) ----------
    // The automatic sync, kit add / rm and kit run keep the version this machine has; kit sync typed brings everything (held
    // ones not), kit sync --only KIND:NAME just that one. Rules and MCP come from kit's copy (store/), Claude's rules too.
    let tag = "sh";
    let s = t.dir().join(format!("src-{tag}"));
    t.set_home(&format!("home-{tag}"));
    let h = t.home();
    let st = h.join(".config/agentkit/store");
    let _ = std::fs::create_dir_all(h.join(".codex"));
    let sk = |t: &Ctx, n: &str, b: &str| t.w(&s.join("skills").join(n).join("SKILL.md"), format!("---\nname: {n}\ndescription: d\n---\n{b}\n"));
    let ver = |t: &Ctx, v: &str| {
        sk(t, "ha", v);
        sk(t, "hb", v);
        t.w(&s.join("rules/hr.md"), format!("Rule {v}.\n"));
        t.w(&s.join("mcp/hm.yaml"), format!("command: echo\nargs:\n  - {v}\n"));
        t.w(&s.join("plugins/hp/.claude-plugin/plugin.json"), format!("{{\"name\": \"hp\", \"description\": \"{v}\"}}\n"));
    };
    ver(t, "v1");
    sk(t, "hc", "v1");
    let ss = s.to_string_lossy().into_owned();
    t.kit(&["init", &ss]);
    t.kit(&["add", "skill", "ha", "hb"]);
    t.kit(&["add", "rule", "hr"]);
    t.kit(&["add", "mcp", "hm"]);
    t.kit(&["add", "plugin", "hp"]);
    let r = |t: &Ctx, p: &str| t.read(&h.join(p));
    let hr = st.join("rules/hr.md");
    let (cm, hrs, ag) = (r(t, ".claude/CLAUDE.md"), t.read(&hr), r(t, ".codex/AGENTS.md"));
    t.check(
        &format!("{tag}: Claude reads the rule from kit's copy, not the source; Codex gets its text"),
        line(&cm, &format!("@{}", hr.display())) && !cm.contains(&format!("@{}/", s.display())) && line(&hrs, "Rule v1.") && line(&ag, "Rule v1."),
        &[&cm, &hrs, &ag],
    );
    ver(t, "v2");
    t.kit(&["add", "skill", "hc"]); // (kit add syncs: in the way the automatic one does)
    let cj = r(t, ".claude.json");
    let plj = ".config/agentkit/plugins/hp/.claude-plugin/plugin.json";
    t.check(
        &format!("{tag}: kit add (as the automatic sync): the new one comes; what this machine has stays (rule, skills, MCP, plugin)"),
        r(t, ".claude/skills/hc/SKILL.md").contains("v1")
            && line(&t.read(&hr), "Rule v1.")
            && line(&r(t, ".codex/AGENTS.md"), "Rule v1.")
            && r(t, ".claude/skills/ha/SKILL.md").contains("v1")
            && r(t, ".agents/skills/hb/SKILL.md").contains("v1")
            && cj.contains("\"v1\"")
            && !cj.contains("\"v2\"")
            && r(t, plj).contains("v1"),
        &[&cj],
    );
    let j1 = t.kit_out(&["list", "--json"]).text().to_string();
    let rid = t.git(&t.dir(), &["hash-object", &hr.to_string_lossy()]);
    let rid = rid.get(..8).unwrap_or("").to_string();
    t.check(
        &format!("{tag}: kit list: installed is kit's copy (Claude's rule too), not the source's newest"),
        hj(&j1, "rule", "hr", "installed.claude.id") == rid
            && hj(&j1, "rule", "hr", "installed.codex.id") == rid
            && hj(&j1, "rule", "hr", "version.id") != rid
            && hj(&j1, "skill", "ha", "installed.claude.id") != hj(&j1, "skill", "ha", "version.id")
            && hj(&j1, "mcp", "hm", "installed.claude.id") != hj(&j1, "mcp", "hm", "version.id"),
        &[&j1, &rid],
    );
    let (a, b, c) = (t.kit(&["sync", "--only", "agent:x"]), t.kit(&["sync", "--only", "skill:nope"]), t.kit(&["sync", "--only", "skill:ha", "--force"]));
    t.check(
        &format!("{tag}: kit sync --only: wrong ones refused (a kind, not there, another option with it)"),
        a.rc != 0 && b.rc != 0 && c.rc != 0,
        &[&a, &b, &c],
    );
    t.kit(&["sync", "--only", "rule:hr"]);
    t.check(
        &format!("{tag}: kit sync --only rule:hr: the rule is the newest (Claude's copy, Codex); the rest stays"),
        line(&t.read(&hr), "Rule v2.") && line(&r(t, ".codex/AGENTS.md"), "Rule v2.") && r(t, ".claude/skills/ha/SKILL.md").contains("v1") && r(t, ".claude.json").contains("\"v1\""),
        &[&t.read(&hr)],
    );
    t.kit(&["sync", "--only", "mcp:hm"]);
    t.kit(&["sync", "--only", "skill:ha"]);
    t.check(
        &format!("{tag}: kit sync --only mcp:hm, skill:ha: those two; hb and the plugin stay"),
        r(t, ".claude.json").contains("\"v2\"")
            && r(t, ".claude/skills/ha/SKILL.md").contains("v2")
            && r(t, ".agents/skills/ha/SKILL.md").contains("v2")
            && r(t, ".claude/skills/hb/SKILL.md").contains("v1")
            && r(t, plj).contains("v1"),
        &[&r(t, ".claude.json")],
    );
    t.kit(&["hold", "skill", "hb"]);
    t.kit(&["hold", "mcp", "hm"]);
    ver(t, "v3");
    let j2 = t.kit_out(&["list", "--json"]).text().to_string();
    t.check(
        &format!("{tag}: kit list: held true for the held ones (a skill, an MCP), null for the rest"),
        hj(&j2, "skill", "hb", "held") == "true" && hj(&j2, "mcp", "hm", "held") == "true" && hj(&j2, "skill", "ha", "held") == "null",
        &[&j2],
    );
    let dry = t.kit(&["sync", "--dry-run"]);
    t.check(
        &format!("{tag}: kit sync --dry-run: the held one is not changed, the other one is"),
        dry.has("hb：固定在這一版") && dry.has("ha：更新"),
        &[&dry],
    );
    t.kit(&["sync"]);
    let pl = r(t, plj);
    t.check(
        &format!("{tag}: kit sync (typed): everything the newest but the held ones"),
        r(t, ".claude/skills/ha/SKILL.md").contains("v3")
            && line(&t.read(&hr), "Rule v3.")
            && pl.contains('p')
            && pl.contains("v3")
            && r(t, ".claude/skills/hb/SKILL.md").contains("v1")
            && r(t, ".claude.json").contains("\"v2\""),
        &[&pl, &r(t, ".claude.json")],
    );
    t.kit(&["sync", "--only", "skill:hb"]);
    t.kit(&["hold", "mcp", "hm", "--off"]);
    t.kit(&["sync"]);
    let sts = r(t, ".config/agentkit/state.tsv");
    t.check(
        &format!("{tag}: kit sync --only takes a held one too; kit hold --off: kit sync brings it"),
        r(t, ".claude/skills/hb/SKILL.md").contains("v3")
            && r(t, ".claude.json").contains("\"v3\"")
            && !sts.split('\n').any(|l| l.starts_with("held\tmcp:hm\t"))
            && sts.split('\n').any(|l| l.starts_with("held\tskill:hb\t")),
        &[&sts],
    );
    t.kit(&["rm", "rule", "hr"]);
    t.w(&s.join("rules/hr.md"), "Rule v4.\n");
    t.kit(&["add", "rule", "hr"]);
    t.check(
        &format!("{tag}: a rule taken away and added again: the source's newest"),
        line(&t.read(&hr), "Rule v4.") && line(&r(t, ".codex/AGENTS.md"), "Rule v4."),
        &[&t.read(&hr)],
    );
    recommend(t);
}

/// #615 kit recommend: what tool-scout found, the Agents panel's list; take/drop only change its status (no card here: no action)
fn recommend(t: &mut Ctx) {
    let f = t.home().join(".config/agentkit/recommend.tsv");
    let a = t.kit(&["recommend", "add", "https://example.org/reg-cli", "--role", "qt-app", "--saves", "截圖前後\t對照", "--license", "MIT"]);
    let b = t.kit(&["recommend", "add", "https://example.org/other", "--saves", "x"]);
    let a2 = t.kit(&["recommend", "add", "https://example.org/reg-cli", "--role", "qt-app", "--saves", "新的說法"]);
    let bad = [t.kit(&["recommend", "add", "http://example.org/x", "--saves", "x"]), t.kit(&["recommend", "add", "https://example.org/x"]), t.kit(&["recommend", "add", "https://example.org/x", "--saves", "x", "--role", "a/b"]), t.kit(&["recommend", "add", "https://example.org/\u{202e}x", "--saves", "x"]), t.kit(&["recommend", "add", &format!("https://example.org/{}", "a".repeat(300)), "--saves", "x"])];
    t.check(
        "recommend add: #1, #2; the same url and role again keeps #1 with the newer words; not https, no --saves, a bad role, a url not plain ASCII or over 300 -> usage",
        a.rc == 0 && a.text() == "kit：記下推薦 #1（Agents 面板看得到）" && b.rc == 0 && b.has("#2") && a2.has("#1") && bad.iter().all(|o| o.rc == 1 && o.has("用法：kit recommend")) && t.read(&f).lines().count() == 2 && t.read(&f).lines().all(|x| x.split('\t').count() == 10),
        &[&a, &b, &a2, &bad[0], &t.read(&f)],
    );
    let l = t.kit_out(&["recommend", "list", "--json", "--role", "qt-app"]);
    let d = t.kit(&["recommend", "drop", "2"]);
    let tk = t.kit(&["recommend", "take", "1"]);
    let l2 = t.kit_out(&["recommend", "list", "--json"]);
    let all = t.kit(&["recommend", "list", "--all"]);
    let no = t.kit(&["recommend", "take", "9"]);
    t.check(
        "recommend list --json: the role's and the ones for any role; drop, take change the status (list: only new; --all: every one); no such id -> 1",
        l.has(r#"{"recommend": [{"id": 1, "status": "new", "role": "qt-app", "url": "https://example.org/reg-cli", "saves": "新的說法", "license": "", "#) && l.has(r#""id": 2, "status": "new", "role": """#),
        &[&l],
    );
    t.check(
        "recommend take/drop: status written, list skips them, --all shows them, an unknown id -> not found",
        d.rc == 0 && d.text() == "kit：推薦 #2 不要了" && tk.rc == 0 && tk.text() == "kit：推薦 #1 要收進來" && l2.text() == r#"{"recommend": []}"# && all.has("#1 [take] qt-app https://example.org/reg-cli：新的說法") && all.has("#2 [drop] (all) https://example.org/other：x") && no.rc == 1 && no.has("沒有推薦 #9"),
        &[&d, &tk, &l2, &all, &no],
    );
}

/// tests/ps/hold.ps1: kit hold KIND NAME [--off], its words and state.tsv line
fn win(t: &mut Ctx) {
    let team = t.team();
    let stf = t.home().join(".config/agentkit/state.tsv");
    let held = |t: &Ctx| -> Vec<String> { t.read(&stf).split('\n').filter(|l| l.starts_with("held\t")).map(String::from).collect() };
    let o = t.kit(&["hold", "skill", "gerrit-review"]);
    t.check("hold: before kit init -> not_init, exit 1", o.rc == 1 && o.has("還沒設定：先打  kit init"), &[&o]);
    t.kit(&["init", &team]);
    t.kit(&["add", "skill", "gerrit-review"]);
    let o = t.kit(&["hold", "skill", "gerrit-review"]);
    let h1 = held(t);
    let epoch = |l: &str| l.strip_prefix("held\tskill:gerrit-review\t").is_some_and(|x| x.len() == 10 && x.bytes().all(|c| c.is_ascii_digit()));
    t.check(
        "hold: exit 0, says it is kept at this version, state.tsv has held<TAB>skill:NAME<TAB>when (epoch)",
        o.rc == 0 && o.text() == "kit：skill gerrit-review 固定在這台現在用的這一版：kit sync 也不換它；要換：kit sync --only skill:gerrit-review" && h1.len() == 1 && epoch(&h1[0]),
        &[&o, &h1.join("|")],
    );
    let sf = Path::new(&team).join("skills/gerrit-review/SKILL.md");
    t.w(&sf, t.read(&sf) + "held change\n");
    t.kit(&["sync"]);
    let hs = t.home().join(".claude/skills/gerrit-review/SKILL.md");
    t.check("hold: kit sync (typed) leaves the held skill as it was", !t.read(&hs).contains("held change"), &[&t.read(&hs)]);
    let o = t.kit(&["hold", "skill", "gerrit-review", "--off"]);
    let h2 = held(t);
    t.check(
        "hold --off: exit 0, says kit sync brings the newest, the held line gone",
        o.rc == 0 && o.text() == "kit：skill gerrit-review 不再固定，kit sync 會換成來源最新的" && h2.is_empty(),
        &[&o, &h2.join("|")],
    );
    t.kit(&["sync"]);
    t.check("hold --off: kit sync brings it", t.read(&hs).contains("held change"), &[&t.read(&hs)]);
    let st = t.read(&stf);
    let o1 = t.kit(&["hold", "agent", "gerrit"]);
    let o2 = t.kit(&["hold", "skill", "gerrit-review", "--of"]);
    let o3 = t.kit(&["hold", "skill"]);
    let o = t.kit(&["hold", "skill", "nope"]);
    t.check(
        "hold: a kind it does not take, a word not --off, no name -> usage, exit 1; one no source has -> 找不到; state.tsv untouched",
        o1.rc == 1 && o1.has("用法：kit hold rule|skill|mcp|plugin <名字> [--off]") && o2.rc == 1 && o2.has("用法：kit hold") && o3.rc == 1 && o.rc == 1 && o.has("找不到 skill:nope（打 kit list 看有哪些）") && t.read(&stf) == st,
        &[&o1, &o2, &o3, &o],
    );
}
