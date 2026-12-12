//! kit sync says why a source could not be updated (tests/sh/sync-why.sh, tests/ps/sync-why.ps1)
use crate::ctx::Ctx;
use std::path::Path;

/// file:// URL of a folder (Windows: file:///C:/…)
fn file_url(p: &Path) -> String {
    let p = p.to_string_lossy().replace('\\', "/");
    if p.starts_with('/') { format!("file://{p}") } else { format!("file:///{p}") }
}
/// a line of TEXT has A and then B (grep -q "A.*B")
fn has_then(s: &str, a: &str, b: &str) -> bool {
    s.lines().any(|l| l.find(a).is_some_and(|i| l[i + a.len()..].contains(b)))
}

pub fn run(t: &mut Ctx) {
    let sy = t.dir().join("syncwhy");
    let (sw, bare) = (sy.join("w"), sy.join("s.git"));
    std::fs::create_dir_all(&sw).unwrap();
    t.git(&sw, &["-c", "init.defaultBranch=main", "init", "-q"]);
    t.w(&sw.join("kit.yaml"), "name: s\n");
    t.w(&sw.join("rules/a.md"), "v1\n");
    t.git_commit(&sw, "v1");
    t.git(&sy, &["clone", "-q", "--bare", &sw.to_string_lossy(), &bare.to_string_lossy()]);
    t.set_home("syncwhy/home"); // (sh: HOME, AGENTKIT_CONFIG, AGENTKIT_SOURCES under it: kit's own defaults)
    t.kit(&["init", &file_url(&bare)]);
    let c = t.home().join("agentkit/s");
    t.w(&sw.join("rules/a.md"), "v2\n");
    t.git_commit(&sw, "v2");
    t.git(&sw, &["push", "-q", &bare.to_string_lossy(), "HEAD:main"]);
    t.w(&c.join("rules/a.md"), "mine\n");
    let o = t.kit(&["sync"]);
    t.check("sync: a source with your own changes in the way says so", has_then(o.text(), "沒辦法更新 s（", "自己改過"), &[&o]);
    t.git(&c, &["checkout", "-q", "--", "rules/a.md"]);
    t.git(&c, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "local"]);
    let o = t.kit(&["sync"]);
    t.check("sync: a source with its own commits says it went its own way", has_then(o.text(), "沒辦法更新 s（", "分岔"), &[&o]);
    t.git(&c, &["remote", "set-url", "origin", &file_url(&sy.join("gone.git"))]);
    let o = t.kit(&["sync"]);
    t.check("sync: no network is told apart", o.has("沒辦法更新 s（沒網路？）"), &[&o]);
}
