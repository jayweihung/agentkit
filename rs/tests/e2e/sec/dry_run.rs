//! sync --dry-run on a git source: the clone and machine.yaml stay as they are (rules point into the clone)
//! (tests/sh/dry-run.sh; Linux and Mac only, as before)
use crate::ctx::Ctx;

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only (Linux, Mac)");
    }
    let (ds, dt) = (t.dir().join("drysrc"), t.dir().join("dtmp"));
    std::fs::create_dir_all(&dt).unwrap();
    t.set_home("homed");
    t.env("TMPDIR", &dt);
    let hd = t.home();
    t.w(&ds.join("rules/dr.md"), "One.\n");
    t.w(&ds.join("skills/da/SKILL.md"), "---\nname: da\ndescription: a\n---\na1\n");
    t.git(&ds, &["init", "-q"]);
    t.git_commit(&ds, "first");
    t.kit(&["init", &format!("file://{}", ds.display())]);
    t.kit(&["add", "rule", "dr"]);
    t.kit(&["add", "skill", "da"]);
    let (cd, my) = (hd.join("agentkit/drysrc"), hd.join(".config/agentkit/machine.yaml"));
    let h0 = t.git(&cd, &["rev-parse", "HEAD"]);
    let my0 = std::fs::read(&my).ok();
    t.w(&ds.join("rules/dr.md"), "Two.\n");
    t.w(&ds.join("skills/da/SKILL.md"), "---\nname: da\ndescription: a\n---\na2\n");
    t.git_commit(&ds, "second");
    let o = t.kit(&["sync", "--dry-run"]);
    // (sed -n 's/.*--expect \([0-9]*\).*/\1/p' | head -n 1: the last --expect of the first line that has one)
    let h: String = o.lines().find_map(|l| l.rfind("--expect ").map(|i| l[i + 9..].chars().take_while(char::is_ascii_digit).collect())).unwrap_or_default();
    let left = std::fs::read_dir(&dt).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("kit-dry."));
    let dr = t.read(&cd.join("rules/dr.md"));
    t.check(
        "sync --dry-run (git source): sees the new commit's skill, the clone and machine.yaml unchanged, no copy left",
        o.has("/da：更新") && t.git(&cd, &["rev-parse", "HEAD"]) == h0 && dr.lines().any(|l| l == "One.") && my0.is_some() && std::fs::read(&my).ok() == my0 && !left,
        &[&o, &dr],
    );
    let o = t.kit(&["sync", "--expect", &h]);
    let sk = t.read(&hd.join(".claude/skills/da/SKILL.md"));
    t.check(
        "sync --expect after a dry run: brings the clone up to date, the same plan",
        o.rc == 0 && t.git(&cd, &["rev-parse", "HEAD"]) == t.git(&ds, &["rev-parse", "HEAD"]) && sk.lines().any(|l| l == "a2"),
        &[&o, &sk],
    );
}
