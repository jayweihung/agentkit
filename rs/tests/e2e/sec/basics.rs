//! kit init, add, rm, sync (hand edits, --dry-run / --expect, --force's backups), list (tests/sh/basics.sh,
//! tests/ps/basics.ps1). Linux and macOS take basics.sh's steps, Windows basics.ps1's; the ones both have are written once.
use crate::ctx::{json, Ctx};
use std::path::Path;

/// the files of HOME's .claude, .agents and kit's state.tsv, their bytes (basics.sh's hsnap)
fn hsnap(h: &Path) -> String {
    let mut v = Vec::new();
    let mut st = vec![h.join(".claude"), h.join(".agents")];
    while let Some(x) = st.pop() {
        for e in std::fs::read_dir(&x).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                st.push(p);
            } else {
                v.push(format!("{} {:?}", p.display(), std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    let s = h.join(".config/agentkit/state.tsv");
    v.push(format!("{} {:?}", s.display(), std::fs::read(&s).ok()));
    v.sort();
    v.join("\n")
}
/// the hash after --expect in kit sync --dry-run's words ("" when none)
fn hashof(s: &str) -> String {
    s.split("--expect ").skip(1).map(|x| x.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).find(|x| !x.is_empty()).unwrap_or_default()
}
/// a backup of skill NAME (backups/skills/NAME-*) whose SKILL.md has TEXT; LINE: as a whole line
fn backup_has(t: &Ctx, name: &str, text: &str, line: bool) -> bool {
    let d = t.home().join(".config/agentkit/backups/skills");
    let pre = format!("{name}-");
    std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| {
        let s = t.read(&e.path().join("SKILL.md"));
        e.file_name().to_string_lossy().starts_with(&pre) && if line { s.lines().any(|l| l == text) } else { s.contains(text) }
    })
}

pub fn run(t: &mut Ctx) {
    let (h, team, d) = (t.home(), t.dir().join("team"), t.dir());
    let tp = d.join("third-party");
    let my = h.join(".config/agentkit/machine.yaml");
    let settings = h.join(".claude/settings.json");
    let cj = h.join(".claude.json");
    // ---------- init ----------
    let o = t.kit(&["init", &t.team()]);
    t.check("init exit 0", o.rc == 0, &[&o]);
    t.env("KIT_OFF", "1");
    let (b, o) = (hsnap(&h), t.kit(&["sync"]));
    t.check("KIT_OFF=1: kit does nothing, exit 1", o.rc == 1 && o.has("KIT_OFF=1") && hsnap(&h) == b, &[&o]);
    let (o, o2, o3) = (t.kit(&["task", "stopcheck", "--hook"]), t.kit(&["handoff-hook"]), t.kit(&["codex-guard"]));
    t.check("KIT_OFF=1: a hook (--hook, *-hook, codex-guard) still runs (Claude only blocks on exit 2)", ![&o, &o2, &o3].iter().any(|x| x.has("KIT_OFF=1")), &[&o, &o2, &o3]);
    t.unenv("KIT_OFF");
    let m = t.read(&my);
    t.check("include pulled third-party", m.contains(&*tp.to_string_lossy()), &[&m]);
    t.check("recommended added", m.contains("added: [rule:coding-style, skill:gerrit-workflow]"), &[&m]);
    let cm = t.read(&h.join(".claude/CLAUDE.md"));
    t.check("CLAUDE.md keeps user text", cm.starts_with("# My notes\nBe brief.\n"), &[&cm]);
    let imp = |r: &str| format!("@{}", h.join(".config/agentkit/store/rules").join(r).to_string_lossy().replace('\\', "/").replace(' ', "\\ "));
    let st = h.join(".config/agentkit/store/rules/security.md");
    t.check(
        if t.win() {
            "CLAUDE.md imports required rule, kit's copy of it (forward slashes: Claude reads @C:/... not @C:\\...)"
        } else {
            "CLAUDE.md imports required rule (kit's copy of it, kit 0.13.0)"
        },
        cm.lines().any(|l| l == imp("security.md")) && std::fs::read(&st).ok() == std::fs::read(team.join("rules/security.md")).ok(),
        &[&cm],
    );
    t.check("CLAUDE.md imports recommended rule", cm.lines().any(|l| l == imp("coding-style.md")), &[&cm]);
    if t.win() {
        t.check("no BOM written", !cm.starts_with('\u{feff}'), &[&cm]);
    }
    t.check("third-party skill copied with LICENSE", h.join(".claude/skills/gerrit-workflow/LICENSE").is_file(), &[]);
    t.check("own skill untouched", t.read(&h.join(".claude/skills/my-own/SKILL.md")) == "my own skill\n", &[]);
    let sj = t.read(&settings);
    let deny: String = json(&sj, "permissions.deny").split_whitespace().collect();
    t.check("deny added, user deny kept", deny == "[\"Bash(rm-rf:*)\",\"mcp__gerrit__submit_change\"]", &[&sj]);
    t.check("settings other keys kept", json(&sj, "model") == "opus", &[&sj]);
    t.check("claude.json untouched (no mcp yet)", std::fs::read(&cj).ok() == std::fs::read(d.join("claude.json.orig")).ok(), &[&t.read(&cj)]);
    if t.win() {
        let v = json(&sj, "hooks.SessionStart");
        t.check("SessionStart hook added once", v.matches("sync --hook").count() == 1, &[&sj]);
        let v = json(&sj, "hooks.Stop");
        t.check("Stop hook (task stopcheck --hook) added once", v.matches("task stopcheck --hook").count() == 1, &[&sj]);
    }

    // ---------- add ----------
    t.kit(&["add", "skill", "gerrit-review"]);
    t.check("add skill", h.join(".claude/skills/gerrit-review/SKILL.md").is_file(), &[]);
    t.kit(&["add", "mcp", "gerrit"]);
    let c = t.read(&cj);
    t.check("mcp written", json(&c, "mcpServers.gerrit.command") == "uvx", &[&c]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::symlink_metadata(&cj).map(|m| m.is_file() && m.permissions().mode() & 0o777 == 0o600).unwrap_or(false);
        t.check("claude.json stays private (600)", m, &[]);
    }
    let tmp = std::fs::read_dir(&h).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.contains(if t.win() { "kit.tmp" } else { "kit." })).count();
    t.check("no temp files left", tmp == 0, &[&tmp]);
    t.check("mcp env not expanded", json(&c, "mcpServers.gerrit.env").contains("${HOME}/.config/gerrit"), &[&c]);
    if t.win() {
        t.check("claude.json other data kept byte for byte", c.contains("\"note\": \"中文 \\\"q\\\" <a&b>\""), &[&c]);
    } else {
        t.check("claude.json other data kept", json(&c, "projects").contains("中文 \\\"q\\\""), &[&c]);
    }
    let o = t.kit(&["add", "skill", "nope"]);
    t.check("add unknown fails with a message", o.rc != 0 && o.has("找不到 skill:nope"), &[&o]);
    if !t.win() {
        let keep = t.read(&my);
        let o = t.kit(&["add", "skill", "gerrit-review", "nope"]);
        t.check("add several: one not found, none added", o.rc != 0 && o.has("找不到 skill:nope") && t.read(&my) == keep, &[&o]);
        t.kit(&["rm", "skill", "gerrit-review"]);
        t.kit(&["rm", "skill", "gerrit-workflow"]);
        let o = t.kit(&["add", "skill", "gerrit-review", "gerrit-workflow"]);
        let m = t.read(&my);
        t.check(
            "add several at once (the whole account)",
            o.rc == 0
                && h.join(".claude/skills/gerrit-review/SKILL.md").is_file()
                && h.join(".claude/skills/gerrit-workflow/SKILL.md").is_file()
                && !m.lines().any(|l| l.starts_with("removed:") && l.contains("gerrit")),
            &[&o, &m],
        );
        let o = t.kit(&["add", "--dir", &d.to_string_lossy(), "skill", "gerrit-review", "gerrit-workflow"]);
        t.check("add --dir: one at a time", o.rc != 0 && o.has("用法"), &[&o]);
        t.w(&my, keep);
        t.kit(&["sync"]);
    }

    // ---------- rm ----------
    let o = t.kit(&["rm", "rule", "security"]);
    t.check("required cannot be removed", o.rc != 0 && o.has("團隊必備"), &[&o]);
    t.kit(&["rm", "skill", "gerrit-workflow"]);
    t.check("rm skill deletes copy", !h.join(".claude/skills/gerrit-workflow").exists(), &[]);
    t.kit(&["sync"]);
    t.check("removed stays removed after sync", !h.join(".claude/skills/gerrit-workflow").exists(), &[]);

    // ---------- hand edits and new items ----------
    let g = h.join(".claude/skills/gerrit-review");
    let tg = team.join("skills/gerrit-review");
    let app = |p: &Path, s: &str| t.w(&p, t.read(&p) + s);
    app(&g.join("SKILL.md"), "my change\n");
    app(&tg.join("SKILL.md"), "team change\n");
    let o = t.kit(&["sync"]);
    t.check("hand-edited skill not overwritten", t.read(&g.join("SKILL.md")).contains("my change") && o.has("手動改過"), &[&o]);
    // look first: kit sync --dry-run lists what it would do with skills and a hash; --expect HASH does it only while that list holds
    let bk = h.join(".config/agentkit/backups");
    let s0 = hsnap(&h);
    let o = t.kit(&["sync", "--force", "--dry-run"]);
    let hh = hashof(o.text());
    t.check(
        "sync --force --dry-run: your edited skill backed up then replaced, a hash, nothing changed",
        o.rc == 0 && o.has("/gerrit-review：你改過的先備份，再換新的") && !hh.is_empty() && o.has(&format!("kit sync --force --expect {hh}")) && hsnap(&h) == s0 && !bk.exists(),
        &[&o],
    );
    let o = t.kit(&["sync", "--dry-run"]);
    t.check(
        "sync --dry-run without --force: your edited skill skipped, another hash",
        o.has("/gerrit-review：你改過：跳過") && hashof(o.text()) != hh && hsnap(&h) == s0,
        &[&o],
    );
    if !t.win() {
        let (a, b) = (t.kit(&["sync", "--dry-run"]), t.kit(&["sync", "--dry-run"]));
        t.check("sync --dry-run twice: the same hash", hashof(a.text()) == hashof(b.text()), &[&a, &b]);
    }
    app(&g.join("SKILL.md"), "my change 2\n");
    let o = t.kit(&["sync", "--force", "--expect", &hh]);
    t.check(
        "sync --expect: you changed the skill after --dry-run: nothing changed, says look again",
        o.rc != 0 && o.has("清單跟 --dry-run") && t.read(&g.join("SKILL.md")).contains("my change 2") && !bk.is_dir(),
        &[&o],
    );
    let o = t.kit(&["sync", "--dry-run", "--expect", "1"]);
    if t.win() {
        t.check("sync: --dry-run with --expect: usage", o.rc != 0 && o.has("不能一起用"), &[&o]);
    } else {
        let (e, b) = (t.kit(&["sync", "--expect"]), t.kit(&["sync", "--bogus"]));
        t.check(
            "sync: --dry-run with --expect, or --expect alone without a hash: usage",
            o.rc != 0 && o.has("不能一起用") && e.rc != 0 && b.rc != 0,
            &[&o, &e, &b],
        );
    }
    let hh = hashof(t.kit(&["sync", "--force", "--dry-run"]).text());
    t.kit(&["sync", "--force", "--expect", &hh]);
    t.check("--force overwrites", t.read(&g.join("SKILL.md")).contains("team change"), &[]);
    t.check("--force keeps your edit as a backup (outside the skills folder)", backup_has(t, "gerrit-review", "my change", false), &[]);
    // Python's caches (written next to a skill's scripts when they run) are not part of the skill: not a hand edit, not copied
    t.w(&g.join("scripts/__pycache__/x.cpython-314.pyc"), [0u8, 1, 2]);
    t.w(&g.join("y.pyc"), [0u8, 1, 2]);
    t.w(&tg.join("scripts/__pycache__/x.cpython-314.pyc"), [0u8, 1, 2]);
    let o = t.kit(&["sync"]);
    t.check("python caches in a skill's copy: not a hand edit", !o.has("手動改過"), &[&o]);
    app(&tg.join("SKILL.md"), "team change 2\n");
    let o = t.kit(&["sync"]);
    t.check(
        "... the skill still updates; the source's caches are not copied",
        t.read(&g.join("SKILL.md")).contains("team change 2") && !g.join("scripts/__pycache__").exists() && !o.has("手動改過"),
        &[&o],
    );
    let _ = std::fs::remove_dir_all(tg.join("scripts"));
    // the copy already became the source's new version some other way (another tool, a copy by hand): not a hand edit
    app(&tg.join("SKILL.md"), "team change 3\n");
    std::fs::copy(tg.join("SKILL.md"), g.join("SKILL.md")).unwrap();
    let o = t.kit(&["sync"]);
    let again = t.kit(&["sync"]);
    if t.win() {
        t.check(
            "a copy that already equals the source's new version: not a hand edit, kit's again",
            !o.has("手動改過") && t.read(&g.join("SKILL.md")).contains("team change 3"),
            &[&o],
        );
        t.check("... and the next sync is quiet about it too", !again.has("手動改過"), &[&again]);
    } else {
        t.check(
            "a copy that already equals the source's new version: not a hand edit, kit's again",
            !o.has("手動改過") && t.read(&g.join("SKILL.md")).contains("team change 3") && !again.has("手動改過"),
            &[&o, &again],
        );
    }
    t.w(&team.join("skills/team-build/SKILL.md"), "---\nname: team-build\ndescription: b\n---\nx\n");
    let o = t.kit(&["sync"]);
    t.check("new item announced", o.has("新： skill:team-build"), &[&o]);
    let o = t.kit(&["sync"]);
    t.check("announced only once", !o.has("新："), &[&o]);
    // a skill you changed is never deleted: kit rm keeps it (yours from then on), sync --force backs it up first
    let tb = h.join(".claude/skills/team-build");
    t.kit(&["add", "skill", "team-build"]);
    app(&tb.join("SKILL.md"), "my build\n");
    let o = t.kit(&["rm", "skill", "team-build"]);
    t.check("rm of a hand-edited skill: kept, kit says so", t.read(&tb.join("SKILL.md")).contains("my build") && o.has("沒有刪"), &[&o]);
    let o = t.kit(&["sync", "--force"]);
    t.check(
        "... yours from then on: sync --force leaves it, says nothing",
        t.read(&tb.join("SKILL.md")).contains("my build") && !o.has("team-build"),
        &[&o],
    );
    let _ = std::fs::remove_dir_all(&tb);
    t.kit(&["add", "skill", "team-build"]);
    app(&tb.join("SKILL.md"), "my build 2\n");
    let m: String = t
        .read(&my)
        .lines()
        .map(|l| if l.starts_with("added:") { l.replace(", skill:team-build", "").replace("skill:team-build, ", "").replace("skill:team-build", "") } else { l.to_string() } + "\n")
        .collect();
    t.w(&my, m);
    let o = t.kit(&["sync", "--force"]);
    t.check(
        "taken out + sync --force: the copy goes, your edit kept as a backup",
        !tb.exists() && backup_has(t, "team-build", "my build 2", false) && o.has("備份在"),
        &[&o],
    );

    // ---------- a skill folder that is not kit's ----------
    t.w(&team.join("skills/clash/SKILL.md"), "---\nname: clash\ndescription: team\n---\nteam clash\n");
    t.w(&h.join(".claude/skills/clash/SKILL.md"), "mine\n");
    let o = t.kit(&["add", "skill", "clash"]);
    t.check(
        "someone else's skill folder: backed up, then kit's",
        o.has("不是 kit 放的：備份在") && backup_has(t, "clash", "mine", !t.win()) && t.read(&h.join(".claude/skills/clash/SKILL.md")).contains("team clash"),
        &[&o],
    );
    let o = t.kit(&["sync"]);
    t.check("... once: kit's from then on", !o.has("不是 kit 放的"), &[&o]);
    let _ = std::fs::remove_dir_all(team.join("skills/clash"));
    let o = t.kit(&["rm", "skill", "clash"]);
    if t.win() {
        t.check("rm: one the account has, though no source has it any more", o.rc == 0 && !o.has("找不到"), &[&o]);
    } else {
        let s = t.kit(&["sync"]);
        t.check("rm: one the account has, though no source has it any more", o.rc == 0 && !s.has("clash not found"), &[&o, &s]);
    }
    if t.win() {
        // a name that reaches out of skills/ (..\x, ../x) or Windows reads as another (x. is x): no source has it, nothing put beside
        // the skills folder (kit sync deletes "$dir\$n")
        t.w(&team.join("out1/SKILL.md"), "---\nname: out1\ndescription: team\n---\nout\n");
        let m0 = t.read(&my);
        let m1: String = m0
            .split_inclusive('\n')
            .map(|l| match l.strip_prefix("added: [") {
                Some(x) => format!("added: [skill:..\\out1, skill:../out1, skill:gerrit-workflow., {x}"),
                None => l.to_string(),
            })
            .collect();
        t.w(&my, m1);
        let o = t.kit(&["sync"]);
        t.check(
            "a skill named ..\\x, ../x or x.: not found, nothing copied out of the skills folder",
            !h.join(".claude/out1").exists() && o.has("skill ..\\out1 not found") && o.has("skill ../out1 not found") && o.has("skill gerrit-workflow. not found"),
            &[&o],
        );
        t.w(&my, m0);
        let _ = std::fs::remove_dir_all(team.join("out1"));
        // state.tsv with such a name (kit put none there): kit sync --force neither deletes nor moves the folder beside skills/
        let sf = h.join(".config/agentkit/state.tsv");
        let s0 = t.read(&sf);
        t.w(&h.join(".claude/out2/keep.txt"), "mine\n");
        t.w(&sf, format!("{s0}skill\t../out2\t1\n"));
        let o = t.kit(&["sync", "--force"]);
        t.check(
            "state.tsv: a skill named ../x is not removed (said), the folder beside skills/ kept",
            h.join(".claude/out2/keep.txt").is_file() && o.has("state.tsv 裡的 skill「../out2」不是 skill 的名字"),
            &[&o],
        );
        t.w(&sf, s0);
        let _ = std::fs::remove_dir_all(h.join(".claude/out2"));
    }

    // ---------- list ----------
    let o = t.kit(&["list"]);
    t.check("list marks required", o.lines().any(|l| l.starts_with("R  rule:security")), &[&o]);
    t.check("list marks in use", o.lines().any(|l| l.starts_with("*  skill:gerrit-review")), &[&o]);
    t.check("list shows unused", o.lines().any(|l| l.starts_with("   skill:gerrit-workflow")), &[&o]);
    t.check("list shows agent", o.has("agent:gerrit"), &[&o]);
    if t.win() {
        t.check("list shows targets (Claude only here)", o.lines().any(|l| l == "寫到：Claude"), &[&o]);
    }
}
