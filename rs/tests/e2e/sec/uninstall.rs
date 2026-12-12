//! kit uninstall gives back what kit changed (tests/sh/uninstall.sh, tests/ps/uninstall.ps1)
use crate::ctx::{json, Ctx};

pub fn run(t: &mut Ctx) {
    let team = t.team();
    let (h, orig) = (t.home(), t.dir().join("claude.json.orig"));
    let st = h.join(".claude/settings.json");
    let flat = |s: String| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    t.kit(&["init", &team]);
    t.kit(&["add", "skill", "gerrit-review"]);
    t.kit(&["add", "mcp", "gerrit"]);
    t.kit(&["uninstall"]);
    let md = t.read(&h.join(".claude/CLAUDE.md"));
    // (sh: $(cat), its new lines at the end gone; ps: the text as it is)
    let ok = if t.win() { md == "# My notes\nBe brief.\n" } else { md.trim_end_matches('\n') == "# My notes\nBe brief." };
    t.check("uninstall restores CLAUDE.md", ok, &[&md]);
    t.check(
        "uninstall removes kit skills",
        !h.join(".claude/skills/gerrit-review").exists() && h.join(".claude/skills/my-own/SKILL.md").is_file(),
        &[],
    );
    let s = t.read(&st);
    t.check("uninstall removes hook", !s.contains("sync --hook") && !s.contains("stopcheck"), &[&s]);
    let deny = flat(json(&s, "permissions.deny"));
    t.check("uninstall removes only kit deny", deny == "[\"Bash(rm-rf:*)\"]", &[&deny]);
    if !t.win() {
        t.check("uninstall leaves no empty deny", deny == "[\"Bash(rm-rf:*)\"]", &[&deny]);
    }
    if t.win() {
        let (a, b) = (std::fs::read(h.join(".claude.json")).ok(), std::fs::read(&orig).ok());
        t.check("uninstall: claude.json byte-identical", a.is_some() && a == b, &[]);
    }
    let so = "{\n  \"model\": \"opus\",\n  \"hooks\": {\n    \"SessionStart\": [\n      {\n        \"hooks\": [\n          {\n            \"type\": \"command\",\n            \"command\": \"my-hook\"\n          }\n        ]\n      }\n    ]\n  }\n}\n";
    t.w(&st, so);
    t.kit(&["init", &team]);
    let v = json(&t.read(&st), "hooks.SessionStart");
    // (sh: grep -c "my-hook\|sync --hook": two lines)
    let n = v.lines().filter(|l| l.contains("my-hook") || l.contains("sync --hook")).count();
    t.check("user hook kept next to kit hook", n == 2, &[&v]);
    t.kit(&["uninstall"]);
    let s = t.read(&st);
    t.check("settings.json byte-identical after init+uninstall", s == so, &[&s]);
    if !t.win() {
        let cj = t.read(&h.join(".claude.json"));
        t.check("uninstall leaves no empty mcpServers", !cj.contains("mcpServers"), &[&cj]);
        let (a, b) = (std::fs::read(h.join(".claude.json")).ok(), std::fs::read(&orig).ok());
        t.check("claude.json byte-identical after everything", a.is_some() && a == b, &[&cj]);
        t.check("uninstall removes mcp", json(&cj, "mcpServers.gerrit").is_empty(), &[&cj]);
    }
}
