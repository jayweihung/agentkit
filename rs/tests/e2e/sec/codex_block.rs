//! what Codex itself adds in kit's block of config.toml stays (it appends new tables at the end of the file)
//! (tests/sh/codex-block.sh, its sh half; Linux and Mac only, as before)
use crate::ctx::Ctx;
use std::path::Path;

/// TEXT put before "# agentkit:end" in F
fn cx_add(t: &Ctx, f: &Path, text: &str) {
    let s = t.read(&f).replace("# agentkit:end", &format!("{text}# agentkit:end"));
    t.w(&f, s);
}
/// F's text before and after "# agentkit:begin" (python's split: exactly one there)
fn split(t: &Ctx, f: &Path) -> Option<(String, String)> {
    let s = t.read(&f);
    let v: Vec<&str> = s.split("# agentkit:begin").collect();
    (v.len() == 2).then(|| (v[0].to_string(), v[1].to_string()))
}
/// the TOML of F as far as these tables go (no TOML parser here: tomllib's load checked by hand): no table twice, no key
/// twice in a table, and TABLE's KEY the string VAL
fn toml_ok(s: &str, want: &[(&str, &str, &str)]) -> bool {
    let (mut seen, mut keys, mut cur) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new(), String::new());
    let mut got = Vec::new();
    for l in s.lines().map(str::trim) {
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if l.starts_with('[') {
            cur = l.to_string();
            if !l.starts_with("[[") && !seen.insert(cur.clone()) {
                return false;
            }
            keys.clear();
            continue;
        }
        // (a line of a value over several lines: not a key)
        if l.starts_with('"') || l.starts_with(']') {
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        if !keys.insert(k.trim().to_string()) {
            return false;
        }
        got.push((cur.clone(), k.trim().to_string(), v.trim().to_string()));
    }
    want.iter().all(|(tb, k, v)| got.iter().any(|g| g.0 == *tb && g.1 == *k && g.2 == format!("\"{v}\"")))
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only (Linux, Mac)");
    }
    t.team_later();
    let tm = t.dir().join("team");
    let rv = tm.join("skills/gerrit-review/SKILL.md");
    t.w(&rv, t.read(&rv) + "review v2\n");
    let team = t.team();
    // (the kit.ps1 half, impl=ps, and "sh and ps: the same Codex config after the move": kit.ps1 is gone)
    let imp = "sh";
    t.set_home("home-cx-sh");
    let h = t.home();
    let (cx, cb) = (h.join(".codex/config.toml"), h.join(".config/agentkit/codex-block.toml"));
    t.w(&cx, "model = \"gpt-5\"\n");
    t.kit(&["init", &team]);
    let b = t.read(&cb);
    t.check(&format!("{imp}: kit remembers what it wrote in Codex's config.toml"), !b.is_empty() && b.lines().any(|l| l == "[sandbox_workspace_write]"), &[&b]);
    cx_add(t, &cx, "\n[projects.\"/x/y\"]\ntrust_level = \"trusted\"\n\n[mcp_servers.mine]\ncommand = \"z\"\n");
    let o = t.kit(&["sync"]);
    let moved = split(t, &cx).is_some_and(|(a, b)| a.contains("[projects.\"/x/y\"]") && a.contains("[mcp_servers.mine]") && !b.contains("/x/y") && !b.contains("mine") && b.contains("writable_roots"));
    t.check(&format!("{imp}: sync moves a table Codex put in kit's block out of it, says so"), o.has("搬到那段外面") && moved, &[&o, &t.read(&cx)]);
    let c1 = t.read(&cx);
    let o = t.kit(&["sync"]);
    // ([ "$(grep -vx "enabled = false" F)" = "$(cat F.1)" ]: both with their new lines at the end gone)
    let now = t.read(&cx);
    let c2: Vec<&str> = now.lines().filter(|l| *l != "enabled = false").collect();
    t.check(
        &format!("{imp}: the next sync leaves it as it is (only turns off the MCP that is not kit's), says nothing"),
        c2.join("\n").trim_end_matches('\n') == c1.trim_end_matches('\n') && !o.has("搬到那段外面"),
        &[&o, &now, &c1],
    );
    t.check(
        &format!("{imp}: Codex config valid TOML after the move"),
        toml_ok(&now, &[("[projects.\"/x/y\"]", "trust_level", "trusted"), ("[mcp_servers.mine]", "command", "z")]),
        &[&now],
    );
    let _ = std::fs::remove_file(&cb); // as kit 0.6.0 left it: only [projects."…"] counts as Codex's
    cx_add(t, &cx, "\n[projects.\"/p/q\"]\ntrust_level = \"trusted\"\n\n[notice]\nx = 1\n");
    t.kit(&["sync"]);
    let ok = split(t, &cx).is_some_and(|(a, b)| a.contains("/p/q") && !b.contains("/p/q") && !format!("{a}{b}").contains("[notice]"));
    t.check(&format!("{imp}: kit not yet remembering: a [projects] table moved, anything else kit's"), ok, &[&t.read(&cx)]);
    t.kit(&["uninstall"]);
    let c = t.read(&cx);
    t.check(
        &format!("{imp}: uninstall keeps what Codex added, forgets what kit wrote"),
        c.contains("[projects.\"/x/y\"]") && c.contains("[projects.\"/p/q\"]") && !c.contains("agentkit") && !cb.exists(),
        &[&c],
    );
}
