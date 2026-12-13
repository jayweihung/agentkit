//! kit new, diff, update, check: writing a source's content, local only (tests/sh/authoring.sh, tests/ps/authoring.ps1).
//! The two had the same steps; only the link kit check finds differs (Windows: when this account may make one).
use crate::ctx::Ctx;
use std::path::Path;

#[cfg(unix)]
fn symlink(to: &Path, at: &Path) -> bool {
    std::os::unix::fs::symlink(to, at).is_ok()
}
#[cfg(windows)]
fn symlink(to: &Path, at: &Path) -> bool {
    std::os::windows::fs::symlink_file(to, at).is_ok()
}

pub fn run(t: &mut Ctx) {
    t.kit(&["init", &t.team()]);
    // ---------- new / diff / update / check (authoring, local only) ----------
    let d = t.dir();
    let (au, lib) = (d.join("authoring"), d.join("lib"));
    let foo = lib.join("skills/foo");
    t.w(&au.join("kit.yaml"), "name: authoring\ncontent_hosts: [gitea.example]\nrequired:\n  rules: [sec]\n");
    t.w(&foo.join("SKILL.md"), "---\nname: foo\ndescription: foo skill\n---\nRun scripts/x.sh, see https://gitea.example/doc\n");
    t.w(&foo.join("scripts/x.sh"), "echo hi\n");
    t.w(&foo.join("LICENSE"), "MIT\n");
    t.w(&foo.join("README.md"), "readme\n");
    t.w(&foo.join("logo.png"), [0u8, 1, 2]);
    t.w(&foo.join(".git/config"), "x\n");
    t.w(&foo.join("scripts/__pycache__/x.cpython-314.pyc"), [0u8, 1, 2]);
    t.w(&lib.join("skills/bar/SKILL.md"), "---\nname: bar\ndescription: >-\n  Use for bar.\n  Two lines # not a comment\n\nlicense: MIT\n---\nbar\n");
    t.w(&lib.join("skills/bar/run.sh"), "echo no\n");
    t.cd(&au);
    let a = |p: &str| au.join(p);
    let fs = foo.to_string_lossy().into_owned();
    let o = t.kit(&["new", "rule", "sec"]);
    t.check("new rule skeleton in the folder with kit.yaml", o.rc == 0 && std::fs::metadata(a("rules/sec.md")).is_ok_and(|m| m.len() > 0), &[&o]);
    t.kit(&["new", "agent", "bot"]);
    let b = t.read(&a("agents/bot.md"));
    t.check("new agent skeleton has frontmatter", b.lines().take(2).any(|l| l == "name: bot"), &[&b]);
    let o = t.kit(&["new", "skill", "foo", "--from", &fs]);
    t.check(
        "new --from copies md and declared scripts",
        o.rc == 0 && a("skills/foo/SKILL.md").is_file() && a("skills/foo/scripts/x.sh").is_file(),
        &[&o],
    );
    t.check(
        "new --from skips LICENSE, README, binaries, .git, Python caches",
        ["LICENSE", "README.md", "logo.png", ".git", "scripts/__pycache__"].iter().all(|x| !a("skills/foo").join(x).exists()),
        &[&o],
    );
    t.check("new --from reminds to delete the temp folder", o.has("記得刪掉"), &[&o]);
    t.kit(&["new", "skill", "bar", "--from", &lib.join("skills/bar").to_string_lossy()]);
    t.check("undeclared extra files not copied", !a("skills/bar/run.sh").exists(), &[]);
    if !t.win() {
        let s = std::fs::read(a("skills/bar/SKILL.md")).unwrap_or_default();
        let (l, _) = kit_rs::check::yaml(b"SKILL.md", &s, true);
        let v: Vec<String> = l.iter().map(|x| String::from_utf8_lossy(x).trim_end_matches('\n').replace('\t', "|")).collect();
        let v = v.join("\n");
        t.check("yaml block text joined into one line", v == "name|bar\ndescription|Use for bar. Two lines # not a comment\nlicense|MIT", &[&v]);
    }
    let o = t.kit(&["new", "skill", "foo"]);
    t.check("new refuses an existing name", o.rc != 0, &[&o]);
    let o = t.kit(&["new", "skill", "gerrit-review"]);
    t.check("new refuses a name another source has", o.rc != 0 && o.has("名字重複"), &[&o]);
    let o = t.kit(&["new", "skill", "Bad_Name"]);
    t.check("new refuses bad names", o.rc != 0, &[&o]);
    for u in ["https://public-git.example/x/y", "git@public-git.example:x/y.git"] {
        let o = t.kit(&["new", "skill", "zz", "--from", u]);
        t.check(&format!("--from refuses {u}"), o.rc != 0 && o.has("本機"), &[&o]);
    }
    let app = |p: &Path, s: &str| t.w(&p, t.read(&p) + s);
    app(&foo.join("SKILL.md"), "new line\n");
    let o = t.kit(&["diff", "foo", "--from", &fs]);
    t.check("diff shows the change", o.lines().any(|l| l == "+new line"), &[&o]);
    let o = t.kit(&["update", "foo", "--from", &fs]);
    t.check("update applies it", o.rc == 0 && t.read(&a("skills/foo/SKILL.md")).contains("new line"), &[&o]);
    app(&a("skills/foo/SKILL.md"), "colleague edit\n");
    app(&foo.join("SKILL.md"), "second\n");
    let o = t.kit(&["update", "foo", "--from", &fs]);
    t.check(
        "update stops when someone changed it",
        o.rc != 0 && t.read(&a("skills/foo/SKILL.md")).contains("colleague edit") && o.has("被改過"),
        &[&o],
    );
    let o = t.kit(&["update", "skill", "foo", "--from", &fs, "--force"]);
    let s = t.read(&a("skills/foo/SKILL.md"));
    t.check("update --force overwrites", o.rc == 0 && !s.contains("colleague edit") && s.contains("second"), &[&o, &s]);
    t.w(&d.join("victim/SKILL.md"), "---\nname: victim\ndescription: v\n---\n");
    t.w(&d.join("victim/keep"), "keep\n");
    let o = t.kit(&["update", "skill", "../../victim", "--from", &fs, "--force"]);
    t.check(
        "update refuses a name with / or .. (nothing outside the source removed)",
        o.rc != 0 && d.join("victim/keep").is_file() && o.has("名字只能"),
        &[&o],
    );
    let o = t.kit(&["diff", "nothere", "--from", &lib.to_string_lossy()]);
    t.check("diff: no such item, the source named", o.rc != 0 && o.lines().any(|l| l == "kit: authoring 裡沒有 nothere"), &[&o]);
    t.w(&a("agents/bot.md"), "---\nname: bot\ndescription: b\nskills: [foo]\n---\nhi\n");
    let o = t.kit(&["check"]);
    t.check("check passes on clean content", o.rc == 0, &[&o]);
    let ky0 = t.read(&a("kit.yaml"));
    t.w(&a("kit.yaml"), format!("{ky0}not a key\n"));
    let o = t.kit(&["check"]);
    t.check("check: a kit.yaml written wrong is one problem, not 沒問題 (#373)", o.rc != 0 && o.has("yaml: ") && o.has("kit check：1 個問題") && !o.has("沒問題"), &[&o]);
    t.w(&a("kit.yaml"), ky0);
    t.w(&a("skills/foo/scripts/__pycache__/x.cpython-314.pyc"), [0u8, 1, 2]);
    t.w(&a("skills/foo/z.pyo"), [0u8, 1, 2]);
    let o = t.kit(&["check"]);
    t.check("check: Python caches (__pycache__, .pyc) are not part of a skill", o.rc == 0 && !o.has("只能放文字檔"), &[&o]);
    t.w(&a("agents/bot.md"), "---\nname: bot\ndescription: b\nskills: [foo, nope]\n---\nsee https://evil.example/x\n");
    t.w(&a("mcp/m.yaml"), "command: uvx\nargs: [git+https://gitea.example/x.git]\n");
    t.w(&a("skills/baz/SKILL.md"), "no header\n");
    std::fs::copy(foo.join("logo.png"), a("skills/foo/logo.png")).unwrap();
    // (Windows: a link only when this account may make one; else a plain file stands in, one problem less)
    let link_ok = if t.win() { symlink(&a("kit.yaml"), &a("rules/link.md")) } else { symlink(Path::new("/etc/hosts"), &a("rules/link.md")) };
    if !link_ok {
        t.w(&a("rules/link.md"), "stand-in\n");
    }
    t.w(&a("skills/foo/.git/x"), "x\n");
    t.w(&a(".gitmodules"), "[submodule]\n");
    t.w(&t.home().join(".config/agentkit/private-words.txt"), "# mine\nTopSecretName\n");
    app(&a("rules/sec.md"), "by topsecretname\n");
    let o = t.kit(&["check"]);
    t.check("check fails", o.rc != 0, &[&o]);
    t.check("check: missing reference", o.has("agents/bot.md: 找不到 skill:nope"), &[&o]);
    t.check("check: url not in content_hosts", o.has("agents/bot.md:6: 網址 evil.example"), &[&o]);
    t.check("check: mcp from git", o.has("mcp/m.yaml: MCP 只能"), &[&o]);
    t.check("check: skill header", o.has("skills/baz/SKILL.md: 開頭要有"), &[&o]);
    t.check(
        "check: binary, symlink, submodule, nested git",
        o.has("logo.png: 只能放文字檔") && (!link_ok || o.has("link.md: 不能放捷徑")) && o.has(".gitmodules: 不能用") && o.has("skills/foo/.git: 裡面不能有"),
        &[&o],
    );
    let found = o.lines().any(|l| {
        l.split_once("rules/sec.md:").is_some_and(|(_, r)| r.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(": 有不該公開的字"))
    });
    t.check("check: private word found, never printed", found && !o.text().to_lowercase().contains("topsecret"), &[&o]);
    t.check("check: counts every problem", o.has(if link_ok { "kit check：9 個問題" } else { "kit check：8 個問題" }), &[&o]);
    t.w(&a("skills/gerrit-review/SKILL.md"), "---\nname: gerrit-review\ndescription: x\n---\nx\n");
    let o = t.kit(&["check", &au.to_string_lossy()]);
    t.check("check: duplicate name across sources", o.has("名字重複：skill:gerrit-review"), &[&o]);
    // a source its kit.yaml calls private (never made public): its own private words are not problems
    let pv = d.join("private-src");
    std::fs::create_dir_all(pv.join("rules/topsecretname-notes")).unwrap();
    t.w(&pv.join("kit.yaml"), "name: pv\nprivate: true\n");
    t.w(&pv.join("rules/pvr.md"), "---\nname: pvr\ndescription: x\n---\nTopSecretName runs here\n");
    let pvs = pv.to_string_lossy().into_owned();
    let o = t.kit(&["check", &pvs]);
    t.check("check: private: true, its private words (content, file names) are not problems", o.rc == 0 && !o.has("不該公開"), &[&o]);
    t.w(&pv.join("kit.yaml"), "name: pv\n");
    let o = t.kit(&["check", &pvs]);
    t.check(
        "check: without private: true they are",
        o.rc != 0 && o.has("rules/pvr.md:5: 有不該公開的字") && o.has("rules/topsecretname-notes: 檔名有不該公開的字") && !o.has("runs here"),
        &[&o],
    );
    let _ = std::fs::remove_dir_all(&pv);
    // --ci: author emails from the company domain only
    for x in ["skills/gerrit-review", "skills/foo/.git", "skills/baz", "mcp", "skills/foo/scripts/__pycache__"] {
        let _ = std::fs::remove_dir_all(a(x));
    }
    for x in [".gitmodules", "rules/link.md", "skills/foo/logo.png", "skills/foo/z.pyo"] {
        let _ = std::fs::remove_file(a(x));
    }
    t.w(&a("agents/bot.md"), "---\nname: bot\ndescription: b\nskills: [foo]\n---\nhi\n");
    t.w(&a("rules/sec.md"), "Be safe.\n");
    app(&a("kit.yaml"), "author_domains: [corp.example]\n");
    t.git(&au, &["init", "-q"]);
    t.git(&au, &["add", "-A"]);
    t.git(&au, &["-c", "user.name=a", "-c", "user.email=me@home.example", "commit", "-qm", "x"]);
    let o = t.kit(&["check", "--ci"]);
    t.check("check --ci: author email must be company", o.rc != 0 && o.has("作者 email 不是公司網域"), &[&o]);
    t.git(&au, &["-c", "user.name=a", "-c", "user.email=me@corp.example", "commit", "-q", "--amend", "--reset-author", "-m", "x"]);
    let o = t.kit(&["check", "--ci"]);
    t.check("check --ci passes", o.rc == 0, &[&o]);
}
