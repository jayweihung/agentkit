//! A source starts including another one; allowed_hosts (tests/sh/include.sh, tests/ps/include.ps1).
use crate::ctx::Ctx;

/// grep -c: the lines of S with W in them
fn count(s: &str, w: &str) -> usize {
    s.split('\n').filter(|l| l.contains(w)).count()
}
/// grep "^added": its lines
fn added(s: &str) -> Vec<String> {
    s.split('\n').filter(|l| l.starts_with("added")).map(String::from).collect()
}

pub fn run(t: &mut Ctx) {
    let team = t.team();
    let (d, kc) = (t.dir(), t.home().join(".config").join("agentkit"));
    let (mf, ky) = (kc.join("machine.yaml"), d.join("team").join("kit.yaml"));
    t.kit(&["init", &team]);
    // ---------- a source starts including another one ----------
    t.w(&d.join("extra-src/rules/extra-rule.md"), "Extra rule.\n");
    let before = added(&t.read(&mf));
    // (sed s#^include: \[\(.*\)\]#include: [\1, ../extra-src]#)
    let k: String = t.read(&ky).split_inclusive('\n').map(|l| match l.strip_prefix("include: [").and_then(|x| x.trim_end_matches('\n').strip_suffix(']')) {
        Some(x) => format!("include: [{x}, ../extra-src]\n"),
        None => l.to_string(),
    }).collect();
    t.w(&ky, &k);
    let o = t.kit(&["sync"]);
    let m = t.read(&mf);
    let want = format!("  - {}", d.join("extra-src").display());
    t.check(
        "sync adds a new include (relative to the source)",
        m.split('\n').any(|l| l.trim_end_matches('\r') == want) && o.has("加了來源"),
        &[&o, &m],
    );
    t.check("sync keeps what you added", added(&m) == before, &[&m]);
    t.check("items of the new source are announced", o.has("rule:extra-rule"), &[&o]);
    t.kit(&["sync"]);
    let m = t.read(&mf);
    t.check("include added only once", count(&m, "extra-src") == 1, &[&m]);
    // a clone of a URL source sits in ~/agentkit/<name>; an include pointing at that folder is the same source
    let (lc, lcg, clone) = (d.join("lc"), d.join("lc.git"), t.home().join("agentkit").join("lib-clone"));
    t.w(&lc.join("rules/lc.md"), "x\n");
    t.git(&lc, &["init", "-q"]);
    t.git_commit(&lc, "x");
    t.git(&d, &["clone", "-q", "--bare", &lc.to_string_lossy(), &lcg.to_string_lossy()]);
    t.git(&d, &["clone", "-q", &lcg.to_string_lossy(), &clone.to_string_lossy()]); // (as if kit had cloned the URL source)
    let mback = t.read(&mf);
    let m2: String = mback.split_inclusive('\n').map(|l| if l.starts_with("sources:") {
        format!("{l}  - https://gitea.example/team/lib-clone.git\n")
    } else {
        l.to_string()
    }).collect();
    t.w(&mf, &m2);
    let kback = t.read(&ky);
    t.w(&ky, kback.replace(", ../extra-src]", &format!(", ../extra-src, {}]", clone.display())));
    let o = t.kit(&["sync"]);
    let m = t.read(&mf);
    t.check(
        "include of a cloned source's folder is not added twice",
        o.rc == 0 && count(&m, "lib-clone") == 1 && o.has("rule:lc"),
        &[&o, &m],
    );
    t.w(&ky, &kback);
    t.w(&mf, &mback);
    let _ = std::fs::remove_dir_all(&clone);

    // ---------- allowed_hosts ----------
    let o = t.kit(&["init", &team, "https://public-git.example/someone/agentkit-library.git"]);
    t.check("host outside allowed_hosts refused", o.rc != 0 && o.has("public-git.example 不在允許的主機清單"), &[&o]);
    t.kit(&["init", &team]);
}
