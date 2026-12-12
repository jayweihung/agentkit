//! kit export-self (tests/sh/export-self.sh, tests/ps/export-self.ps1): a fake kit repo exported, what stays out, INSTALL.md,
//! VERSION, GitHub and private words stopping it; from an installed kit (.repo); kit's own repo.
use crate::ctx::Ctx;
use std::path::Path;

#[cfg(unix)]
fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn chmod(_: &Path, _: u32) {}
/// kit's folder LIB as its launcher gives it to kit-rs (unix/kit: KIT_RS_SH, KIT_RS_LIB, KIT_LIB; Windows: KIT_RS_LIB, a test's)
fn lib(t: &mut Ctx, l: &Path) {
    t.env("KIT_RS_LIB", l);
    if !t.win() {
        t.env("KIT_RS_SH", l.join("kit"));
        t.env("KIT_LIB", l);
    }
}
/// ... and back to the repo's (Ctx::new's)
fn lib_back(t: &mut Ctx) {
    if t.win() {
        t.unenv("KIT_RS_LIB");
    } else {
        let u = t.repo().join("unix");
        lib(t, &u);
    }
}
/// '://' or '@host:' in S (grep -E '://|@[A-Za-z0-9.-]+:')
fn has_url(s: &str) -> bool {
    let b = s.as_bytes();
    s.contains("://")
        || b.iter().enumerate().any(|(i, &c)| {
            if c != b'@' {
                return false;
            }
            let n = b[i + 1..].iter().take_while(|&&x| x.is_ascii_alphanumeric() || x == b'.' || x == b'-').count();
            n > 0 && b.get(i + 1 + n) == Some(&b':')
        })
}

pub fn run(t: &mut Ctx) {
    let ac = t.home().join(".config/agentkit");
    t.w(&ac.join("private-words.txt"), "# mine\nTopSecretName\n");
    // ---------- export-self (a fake kit repo; the private word list of this HOME is still set) ----------
    let (fk, ex, ex2) = (t.dir().join("fakekit"), t.dir().join("export"), t.dir().join("export2"));
    for (f, s) in [
        ("unix/kit", "#!/bin/sh\n"),
        ("unix/json.awk", "# json\n"),
        ("unix/yaml.awk", "# yaml\n"),
        ("unix/mcp.awk", "# mcp\n"),
        ("windows/kit.cmd", "@echo off\n"),
        ("rs/Cargo.toml", "[package]\nname = \"kit-rs\"\n"),
        ("VERSION", "0.3.0\n"),
        ("README.md", "# kit\n"),
        ("CHANGELOG.md", "notes\n"),
        ("LICENSE", "MIT\n"),
        (".github/workflows/ci.yml", "on: push\n"),
        ("tests/t.sh", "echo test\n"),
        (".gitattributes", "* text=auto\n"),
        (".gitignore", "*.tmp\n"),
        ("docs/guide.md", "guide\n"),
        ("private-words.txt", "repoword\n"),
    ] {
        t.w(&fk.join(f), s);
    }
    chmod(&fk.join("unix/kit"), 0o755);
    t.git(&fk, &["init", "-q"]);
    t.git(&fk, &["config", "core.autocrlf", "false"]);
    let commit = |t: &Ctx| {
        t.git(&fk, &["add", "-A"]);
        t.git(&fk, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "x"]);
    };
    commit(&*t);
    t.w(&fk.join("untracked.md"), "not tracked\n");
    let fl = fk.join(if t.win() { "windows" } else { "unix" });
    lib(t, &fl);
    let o = t.kit(&["export-self", &ex.to_string_lossy(), "--version", "0.4.0+gitea.12"]);
    t.check("export-self succeeds, says the commit message", o.rc == 0 && o.has("kit 0.4.0+gitea.12"), &[&o]);
    t.check(
        "export-self drops CHANGELOG, LICENSE, .github, private-words.txt; keeps README (the manual)",
        ex.join("README.md").is_file() && !ex.join("LICENSE").exists() && !ex.join("CHANGELOG.md").exists() && !ex.join(".github").exists() && !ex.join("private-words.txt").exists(),
        &[],
    );
    #[cfg(unix)]
    let exe = {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(ex.join("unix/kit")).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    #[cfg(not(unix))]
    let exe = ex.join("unix/kit").exists();
    t.check(
        "export-self keeps tests, .gitattributes, .gitignore, kit",
        ex.join("tests/t.sh").is_file() && ex.join(".gitattributes").is_file() && ex.join(".gitignore").is_file() && exe && ex.join("windows/kit.cmd").is_file(),
        &[],
    );
    // kit's own repo must export too (a GitHub host in a test or an example once stopped every company update)
    if !t.win() && t.repo().join(".git").exists() {
        lib_back(t);
        t.set_home("exhome");
        let es = t.dir().join("exself");
        let o = t.kit(&["export-self", &es.to_string_lossy()]);
        t.set_home("home");
        t.check("export-self: kit's own repo exports (nothing in it names GitHub)", o.rc == 0 && es.join("VERSION").is_file(), &[&o]);
        let mut n: Vec<String> = std::fs::read_dir(&es).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        n.sort();
        let n = n.iter().map(|x| format!("{x} ")).collect::<String>();
        t.check(
            "export-self: kit's own repo exports only kit (no screen program's add-ons)",
            n == ".gitattributes .gitignore INSTALL.md README.md VERSION docs rs templates tests tools unix windows ",
            &[&n],
        );
        lib(t, &fl);
    }
    t.check("export-self leaves out untracked files", !ex.join("untracked.md").exists(), &[]);
    let v = t.read(&ex.join("VERSION"));
    t.check("export-self writes VERSION", if t.win() { v == "0.4.0+gitea.12\n" } else { v.trim_end_matches('\n') == "0.4.0+gitea.12" }, &[&v]);
    let m = t.read(&ex.join("INSTALL.md"));
    t.check("export-self INSTALL.md, no URL", m.contains("sh unix/install.sh") && m.contains("windows\\install.ps1") && !has_url(&m), &[&m]);
    t.check("export-self INSTALL.md: first use is docs/company.md, the manual README.md", m.contains("照 docs/company.md 從頭做一次") && m.contains("用法看 README.md"), &[&m]);
    let o = t.kit(&["export-self", &ex.to_string_lossy()]);
    t.check("export-self stops when the folder is not empty", o.rc != 0 && o.has("不是空的") && ex.join("VERSION").is_file(), &[&o]);
    std::fs::create_dir_all(&ex2).unwrap();
    let g = fk.join("docs/guide.md");
    t.w(&g, t.read(&g) + concat!("see https://github", ".com/x\n"));
    commit(&*t);
    let e2 = ex2.to_string_lossy().into_owned();
    let o = t.kit(&["export-self", &e2]);
    t.check("export-self: GitHub word fails, folder deleted", o.rc != 0 && o.has("docs/guide.md:2: 有 GitHub 的字") && !ex2.exists(), &[&o]);
    t.w(&g, "guide\n");
    t.w(&fk.join("tests/t.sh"), "by TopSecretName\n");
    t.w(&fk.join("docs/my-repoword.md"), "x\n");
    t.w(&fk.join("docs/logo.png"), [0u8, 1]);
    commit(&*t);
    let o = t.kit(&["export-self", &e2]);
    t.check(
        "export-self: private words (this machine and the repo's list), file names, binaries",
        o.rc != 0 && o.has("tests/t.sh:1: 有不該公開的字") && o.has("docs/<不公開>: 檔名有不該公開的字") && o.has("docs/logo.png: 只能放文字檔") && !ex2.exists(),
        &[&o],
    );
    let lo = o.text().to_lowercase();
    t.check("export-self never prints the private word", !lo.contains("topsecret") && !lo.contains("repoword"), &[&o]);
    t.git(&fk, &["rm", "-q", "docs/my-repoword.md", "docs/logo.png"]);
    t.w(&fk.join("tests/t.sh"), "echo test\n");
    commit(&*t);
    // an installed kit: its folder has .repo, the clone it came from
    let inst = if t.win() { t.dir().join("inst/lib") } else { t.dir().join("inst") };
    t.w(&inst.join(".repo"), fk.to_string_lossy().as_bytes());
    t.w(&inst.join(".rev"), "0123abc\n");
    lib(t, &inst);
    let o = t.kit(&["export-self", &e2]);
    let v = t.read(&ex2.join("VERSION"));
    let vok = if t.win() { v == "0.3.0\n" } else { v.trim_end_matches('\n') == "0.3.0" };
    t.check("export-self from an installed kit uses the clone in .repo", o.rc == 0 && vok && ex2.join("docs/guide.md").is_file(), &[&o, &v]);
    lib(t, &fl);
    if !t.win() {
        // a private word list it cannot read (a folder by its name: root cannot either), a broken machine.yaml: stops, no copy made
        let _ = std::fs::remove_dir_all(&ex2);
        let (pw, pk) = (ac.join("private-words.txt"), t.dir().join("pw.keep"));
        std::fs::rename(&pw, &pk).unwrap();
        std::fs::create_dir(&pw).unwrap();
        let o = t.kit(&["export-self", &e2]);
        let rc = if ex2.exists() { 0 } else { o.rc };
        std::fs::remove_dir(&pw).unwrap();
        std::fs::rename(&pk, &pw).unwrap();
        let (my, mk) = (ac.join("machine.yaml"), t.dir().join("my.keep"));
        if my.exists() {
            std::fs::rename(&my, &mk).unwrap();
        }
        t.w(&my, format!("broken\nsources:\n  - {}\n", t.dir().display()));
        let o2 = t.kit(&["export-self", &e2]);
        let r2 = if ex2.exists() { 0 } else { o2.rc };
        let _ = std::fs::remove_file(&my);
        if mk.exists() {
            std::fs::rename(&mk, &my).unwrap();
        }
        t.check(
            "export-self: private words it cannot read, a broken machine.yaml: stops, no folder made",
            rc != 0 && o.has("private-words.txt 讀不到，沒辦法檢查私人字眼") && r2 != 0 && o2.has("machine.yaml 寫壞了或讀不到"),
            &[&o, &o2],
        );
    }
    lib_back(t);
}
