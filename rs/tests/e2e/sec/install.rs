//! unix/install.sh, kit self-update and kit uninstall --self (tests/sh/install.sh): a clone of kit installed to ~/.local, the
//! PATH line in the shell's startup file, self-update from the clone's upstream, kit-rs from ~/src/kit-rs.git checked before it
//! is placed (#372: ~/.local/bin/kit links to it, no kit without it). The kit-rs placed (~/src/kit-rs.git's, a fake CI put there)
//! says the commit it is of and runs the kit-rs built here in the installed kit's folder.
//! tests/ps/install.ps1 is not here: install.ps1 and the kit.ps1 it installs (removed, #291), and the user PATH in the registry.
use crate::ctx::{Ctx, Out};
use std::path::{Path, PathBuf};

#[cfg(unix)]
fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn chmod(_: &Path, _: u32) {}
#[cfg(unix)]
fn is_exe(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
#[cfg(not(unix))]
fn is_exe(p: &Path) -> bool {
    p.is_file()
}
fn s256(p: &Path) -> String {
    kit_rs::sha::sha256(&std::fs::read(p).unwrap_or_default()).iter().map(|b| format!("{b:02x}")).collect()
}
fn cp_r(from: &Path, to: &Path) {
    if from.is_dir() {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            cp_r(&e.path(), &to.join(e.file_name()));
        }
    } else {
        std::fs::copy(from, to).unwrap();
    }
}
/// sh ARGS with PATH=/usr/bin:/bin
fn sh_bare(t: &mut Ctx, args: &[&str]) -> Out {
    t.env("PATH", "/usr/bin:/bin");
    let o = t.run("sh", args);
    t.path_reset();
    o
}
fn on_path(p: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(p)).find(|f| is_exe(f))
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("install.ps1 and self-update on Windows: in win-install");
    }
    let rp = if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-x86_64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "darwin-aarch64"
    } else {
        return t.skip("no kit-rs for this machine: install.sh stops without one");
    };
    let (d, repo, home, team) = (t.dir(), t.repo(), t.home(), t.team());
    // (the installed kit as the user runs it: ~/.local/bin/kit, nothing of the repo's or the test's)
    for k in ["KIT_RS", "KIT_RS_LIB", "KIT_LIB"] {
        t.unenv(k);
    }
    // ---------- install / self-update / uninstall --self ----------
    let (r, u) = (d.join("clone"), d.join("clone2"));
    for x in ["unix", "templates", "tools", "VERSION"] {
        cp_r(&repo.join(x), &r.join(x));
    }
    t.git(&r, &["init", "-q"]);
    t.git_commit(&r, "v1");
    let (rs, us) = (r.to_string_lossy().into_owned(), u.to_string_lossy().into_owned());
    t.git(&d, &["clone", "-q", &rs, &us]);
    let ins_sh = u.join("unix/install.sh").to_string_lossy().into_owned();
    let kit = home.join(".local/bin/kit");
    let ks = kit.to_string_lossy().into_owned();
    let kl = home.join(".local/share/agentkit");
    // ~/src/kit-rs.git (in H) as CI keeps it: its kit-rs branch, COMMIT C, kit-rs-<this machine> that says C and runs the kit-rs
    // built here in the installed kit's folder, SHA256SUMS with SUM (none: its own)
    let krsd = d.join("krs");
    let krf = krsd.join(format!("kit-rs-{rp}"));
    let real = t.kit_rs().to_string_lossy().into_owned();
    // (BODY: the lines it has between saying C and running the real one)
    let krs_in = |t: &Ctx, h: &Path, c: &str, sum: Option<&str>, body: &str| {
        let kb = h.join("src/kit-rs.git");
        let _ = std::fs::remove_dir_all(&krsd);
        t.w(&krsd.join("COMMIT"), format!("{c}\n"));
        t.w(&krf, format!("#!/bin/sh\n[ \"$1\" = --commit ] && {{ echo {c}; exit 0; }}\n{body}KIT_RS_LIB=$HOME/.local/share/agentkit; export KIT_RS_LIB\nexec \"{real}\" \"$@\"\n"));
        chmod(&krf, 0o755);
        let sum = sum.map(String::from).unwrap_or_else(|| s256(&krf));
        t.w(&krsd.join("SHA256SUMS"), format!("{sum}  kit-rs-{rp}\n"));
        if !kb.is_dir() {
            t.git(&d, &["init", "-q", "--bare", &kb.to_string_lossy()]);
        }
        t.git(&krsd, &["init", "-q"]);
        t.git_commit(&krsd, "kit-rs");
        t.git(&krsd, &["push", "-q", "-f", &kb.to_string_lossy(), "HEAD:refs/heads/kit-rs"]);
    };
    let krs = |t: &Ctx, c: &str, sum: Option<&str>| krs_in(t, &home, c, sum, "");
    let kb = home.join("src/kit-rs.git");
    let kbs = kb.to_string_lossy().into_owned();
    let v1 = t.git(&r, &["rev-parse", "HEAD"]);
    t.w(&home.join(".bashrc"), "");
    // no kit-rs of this commit: nothing installed
    let o = sh_bare(t, &[&ins_sh]);
    t.check("install with no kit-rs of this commit: stopped, nothing installed", o.rc == 1 && !kit.exists() && !kl.join(".rev").exists() && o.has("沒有 kit-rs，kit 不能用"), &[&o]);
    krs(&*t, &v1, None);
    // (an older kit's launcher and awk files: taken away)
    t.w(&kl.join("kit"), "#!/usr/bin/env bash\n");
    t.w(&kl.join("json.awk"), "");
    sh_bare(t, &[&ins_sh]);
    let ver = |t: &Ctx| t.run(&ks, &["--version"]);
    let o = ver(&*t);
    t.check(
        "install: ~/.local/bin/kit links to kit-rs (of this commit, ~/src/kit-rs.git's), kit-gone.sh beside it, an older kit's launcher gone",
        std::fs::read_link(&kit).ok() == Some(kl.join("kit-rs")) && is_exe(&kl.join("kit-rs")) && kl.join("kit-gone.sh").is_file() && !kl.join("kit").exists() && !kl.join("json.awk").exists() && o.has(&format!("kit {}", t.ver())),
        &[&o],
    );
    // an older kit (~/.local/bin/kit its launcher) and install.sh stopping halfway (its templates folder a file): kit still runs;
    // the launcher goes only once the link is kit-rs (t1h on 6405f9c)
    let _ = std::fs::remove_file(&kit);
    t.w(&kl.join("kit"), "#!/bin/sh\necho older kit\n");
    chmod(&kl.join("kit"), 0o755);
    #[cfg(unix)]
    let _ = std::os::unix::fs::symlink(kl.join("kit"), &kit);
    let _ = std::fs::remove_dir_all(kl.join("templates"));
    t.w(&kl.join("templates"), "");
    let o = sh_bare(t, &[&ins_sh]);
    let still = t.run(&ks, &["--version"]);
    let _ = std::fs::remove_file(kl.join("templates"));
    t.check(
        "install.sh stopping halfway (its templates folder a file) leaves an older kit working: its launcher kept until the link is kit-rs",
        o.rc != 0 && still.has("older kit") && kl.join("kit").is_file(),
        &[&o, &still],
    );
    sh_bare(t, &[&ins_sh]);
    let added = |t: &Ctx, f: &Path| t.read(&f).lines().filter(|l| l.contains("added by agentkit")).count();
    let n = added(&*t, &home.join(".bashrc"));
    t.check("install adds PATH once", n == 1, &[&n]);
    t.w(&kl.join("herdr/kit-panel/main.js"), "old\n");
    let ha = home.join(".config/herdr-app/mods/kit");
    t.w(&ha.join("main.js"), "old\n");
    t.w(&ha.join(".kit-panel"), "");
    sh_bare(t, &[&ins_sh]);
    let n = added(&*t, &home.join(".bashrc"));
    t.check("reinstall does not add PATH twice", n == 1, &[&n]);
    t.check("reinstall removes the panel files kit 0.2 left in its own folder", !kl.join("herdr").exists() && is_exe(&kl.join("kit-rs")), &[]);
    t.check(
        "reinstall leaves a panel installed in a screen program alone",
        t.read(&ha.join("main.js")).trim_end_matches('\n') == "old" && ha.join(".kit-panel").is_file(),
        &[],
    );
    let _ = std::fs::remove_dir_all(home.join(".config/herdr-app"));
    let o = t.run(&ks, &["init", &team]);
    t.check("installed kit works", o.rc == 0 && t.read(&home.join(".claude/CLAUDE.md")).contains("agentkit:begin"), &[&o]);
    let tf = "templates/gitea-kit-check.yaml";
    t.check(
        "installed kit has the ci template",
        kl.join(tf).is_file() && std::fs::read(kl.join(tf)).ok() == std::fs::read(r.join(tf)).ok(),
        &[],
    );
    t.w(&r.join("VERSION"), "0.1.1\n");
    t.git(&r, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "v2"]);
    let rh = t.git(&r, &["rev-parse", "HEAD"]);
    krs(&*t, &rh, None); // (CI put its kit-rs there)
    let up = t.git(&u, &["rev-parse", "--abbrev-ref", "@{u}"]);
    let rev = |t: &Ctx| t.read(&kl.join(".rev")).trim_end_matches('\n').to_string();
    let was = ver(&*t);
    let (o, o2) = (t.run(&ks, &["self-update", "--help"]), t.run(&ks, &["self-update", "x"]));
    t.check("self-update --help, an unknown word: how to use it, nothing updated (#693)", o.rc == 0 && o.has("用法：kit self-update") && o2.rc == 1 && o2.has("用法") && ver(&*t).text() == was.text(), &[&o, &o2]);
    let o = t.run(&ks, &["self-update"]);
    let v = ver(&*t);
    t.check("self-update pulls new version", v.has("kit 0.1.1"), &[&v]);
    let short = t.git(&r, &["rev-parse", "--short=12", "HEAD"]);
    t.check("self-update shows the commit", o.has(&format!("已更新到 0.1.1（{short}）")), &[&o]);
    let st = t.git(&u, &["status", "--porcelain"]);
    t.check(
        "self-update installs upstream's commit (kit 0.31.1); the clone's branch and folder untouched; kit-rs of that commit",
        t.git(&u, &["rev-parse", "HEAD"]) == v1 && st.is_empty() && rev(&*t) == rh && t.run(&kl.join("kit-rs").to_string_lossy(), &["--commit"]).text() == rh && o.lines().any(|l| l == format!("     裝的是 {up} 那一版；本機 clone 比它多 0 個 commit 沒裝")),
        &[&o, &st],
    );
    let ug = u.join("unix/kit-gone.sh");
    t.w(&ug, t.read(&ug) + "# half-done edit\n");
    t.w(&u.join("VERSION"), "9.9.9\n");
    t.run(&ks, &["self-update"]);
    let v = ver(&*t);
    t.check(
        "self-update in a clone with uncommitted edits installs what is committed",
        v.has("kit 0.1.1") && !t.read(&kl.join("kit-gone.sh")).contains("half-done edit") && t.read(&ug).contains("half-done edit"),
        &[&v],
    );
    t.git(&u, &["checkout", "-q", "--", "unix/kit-gone.sh", "VERSION"]);
    t.w(&u.join("VERSION"), "9.9.9\n");
    t.git(&u, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "not pushed yet"]);
    let o = t.run(&ks, &["self-update"]);
    let v = ver(&*t);
    t.check(
        "self-update with nothing new says so; a commit only in the clone (not pushed, CI has not passed it) is not installed, only counted",
        o.has("已經是最新") && v.has("kit 0.1.1") && o.lines().any(|l| l == format!("     裝的是 {up} 那一版；本機 clone 比它多 1 個 commit 沒裝")),
        &[&o, &v],
    );
    let o = t.run(&ks, &["status", "--json"]);
    let want = format!("  \"self\": {{\"name\": \"clone\", \"commit\": \"{rh}\", \"approved\": null}},");
    t.check("status --json: self is the clone kit was installed from (name from its origin) and the commit installed", o.lines().any(|l| l == want), &[&o]);
    // kit-rs (#291, t1h ①): ~/src/kit-rs.git's kit-rs (CI keeps it there: the public repo takes no executables) built from the
    // commit installed, its sha256 the one in its SHA256SUMS (no approvals here); else none, and why. (kit-rs taken away: kit
    // run as the kit-rs built here in the installed kit's folder)
    let kc = rev(&*t);
    let krs_rs = kl.join("kit-rs");
    let krs_s = krs_rs.to_string_lossy().into_owned();
    let klib = format!("KIT_RS_LIB={}", kl.display());
    let bare = |t: &Ctx, a: &[&str]| t.run("env", &[&[klib.as_str(), real.as_str()][..], a].concat());
    let _ = std::fs::remove_file(&krs_rs);
    let _ = std::fs::remove_dir_all(&kb);
    let o = bare(&*t, &["self-update"]);
    t.check(
        "self-update, no ~/src/kit-rs.git: none placed, said why",
        !krs_rs.exists() && o.has("沒放 kit-rs（這台的 ~/src/kit-rs.git 沒有 kit-rs（CI 還沒放過））：kit 沒有它不能用"),
        &[&o],
    );
    krs(&*t, &kc, None);
    let o = bare(&*t, &["self-update"]);
    let c = t.run(&krs_s, &["--commit"]);
    t.check(
        "self-update: the kit-rs built from the commit installed, sha256 as SHA256SUMS says: kit-rs next to kit",
        c.text() == kc && o.has(&format!("kit-rs 放好了（kit-rs-{rp}，sha256 對過SHA256SUMS）")) && !kl.join("kit-rs.new").exists(),
        &[&o, &c],
    );
    let zero = "0123456789012345678901234567890123456789012345678901234567890123";
    let ones = "1111111111111111111111111111111111111111";
    let _ = std::fs::remove_file(&krs_rs);
    krs(&*t, &kc, Some(zero));
    let o = bare(&*t, &["self-update"]);
    t.check(
        "self-update: a kit-rs whose sha256 is not the one in its SHA256SUMS is not placed",
        !krs_rs.exists() && !kl.join("kit-rs.new").exists() && o.has(&format!("kit-rs-{rp} 的 sha256 ")) && o.has("跟SHA256SUMS的 012345678901 不一樣"),
        &[&o],
    );
    t.w(&krs_rs, "#!/bin/sh\necho old\n");
    chmod(&krs_rs, 0o755);
    krs(&*t, ones, None);
    let o = bare(&*t, &["self-update"]);
    t.check(
        "self-update: kit-rs built from another commit is not placed; the one there from before kept (an older kit-rs runs, none does not)",
        t.read(&krs_rs).contains("echo old") && o.has("~/src/kit-rs.git 的 kit-rs 是 111111111111 編的，不是這一版"),
        &[&o],
    );
    // install.sh run by hand places kit-rs itself (how a kit whose kit-rs broke is mended); --quiet (kit self-update): left to it
    let ins = |t: &Ctx, a: &[&str]| t.run("sh", &[&[ins_sh.as_str()][..], a].concat());
    krs(&*t, &kc, None);
    t.w(&krs_rs, format!("#!/bin/sh\n[ \"$1\" = --commit ] && {{ echo {kc}; exit 0; }}\nexit 101\n"));
    chmod(&krs_rs, 0o755);
    let b0 = s256(&krs_rs);
    ins(&*t, &["--quiet", "--rev", &kc]);
    let q = s256(&krs_rs);
    let o = ins(&*t, &["--rev", &kc]);
    t.check(
        "install.sh: kit-rs of this commit put there even over one that says the same commit; --quiet leaves it alone",
        q == b0 && o.rc == 0 && s256(&krs_rs) == s256(&krf) && is_exe(&krs_rs) && o.has("kit-rs 也放好了（sha256 對過SHA256SUMS）"),
        &[&o],
    );
    krs(&*t, &v1, Some(zero));
    let b0 = s256(&krs_rs);
    let o = ins(&*t, &["--rev", &v1]);
    t.check(
        "install.sh: a kit-rs whose sha256 is not SHA256SUMS': stopped, kit and kit-rs as they were",
        o.rc == 1 && rev(&*t) == kc && s256(&krs_rs) == b0 && !kl.join("kit-rs.new").exists() && o.has("的 sha256 跟SHA256SUMS的不一樣，不放。停在這裡，kit 沒有動"),
        &[&o],
    );
    krs(&*t, ones, None);
    t.w(&krsd.join("COMMIT"), format!("{kc}\n"));
    t.git(&d, &[&format!("--git-dir={kbs}"), "update-ref", "-d", &format!("refs/tags/kit-rs-{kc}")]);
    t.git_commit(&krsd, "other");
    t.git(&krsd, &["push", "-q", "-f", &kbs, "HEAD:refs/heads/kit-rs"]);
    let o = ins(&*t, &["--rev", &kc]);
    t.check(
        "install.sh: a kit-rs that does not say this commit: stopped",
        o.rc == 1 && s256(&krs_rs) == b0 && o.has("在這台跑不起來，或說它不是這一版。停在這裡"),
        &[&o],
    );
    krs(&*t, ones, None);
    let o = ins(&*t, &["--rev", &kc]);
    let hint = format!("~/src/kit-rs.git 沒有這一版（{}）的；它有的那一版這樣裝：sh unix/install.sh --rev {ones}", &kc[..12.min(kc.len())]);
    t.check(
        "install.sh: no kit-rs of this commit to place, the one there is of it: kit installed, that one kept and said used, nothing said of ~/src/kit-rs.git (#822: a machine that builds its own has none)",
        o.rc == 0 && s256(&krs_rs) == b0 && o.has("kit-rs 用這裡已有的這一版（例如自己編的），kit 可以用") && !o.has("kit-rs.git"),
        &[&o],
    );
    let keep = t.read(&krs_rs);
    let _ = std::fs::remove_file(&krs_rs);
    let o = ins(&*t, &["--rev", &kc]);
    t.check(
        "install.sh: no kit-rs of this commit at all: stopped, nothing installed (no kit without kit-rs)",
        o.rc == 1 && !krs_rs.exists() && o.has(&format!("{hint}：沒有 kit-rs，kit 不能用")),
        &[&o],
    );
    t.w(&krs_rs, keep);
    chmod(&krs_rs, 0o755);
    krs(&*t, &v1, None);
    t.git(&d, &[&format!("--git-dir={kbs}"), "tag", &format!("kit-rs-{v1}"), "kit-rs"]);
    krs(&*t, &kc, None);
    let o = ins(&*t, &["--rev", &v1]);
    let c = t.run(&krs_s, &["--commit"]);
    t.check("install.sh --rev an older version: its kit-rs from the tag kit-rs-<commit>", o.rc == 0 && rev(&*t) == v1 && c.text() == v1, &[&o, &c]);
    ins(&*t, &["--rev", &kc]);
    // a version with no kit-rs of it to place: not gone to, kit as it was, why said
    krs(&*t, ones, None);
    t.w(&r.join("VERSION"), "0.1.2\n");
    t.git(&r, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "no kit-rs yet"]);
    let kn = t.git(&r, &["rev-parse", "HEAD"]);
    let v = ver(&*t);
    let o = t.run(&ks, &["self-update"]);
    let v2 = ver(&*t);
    t.check(
        "self-update to a version whose kit-rs is not there: not updated (exit 1), kit as it was, why said",
        o.rc == 1 && v2.text() == v.text() && rev(&*t) == kc && o.has(&format!("不更新到 {}：那一版的 kit task、kit pending 只有新版 kit（kit-rs），可是它的 kit-rs 放不上來（~/src/kit-rs.git 的 kit-rs 是 111111111111 編的，不是這一版）", &kn[..12.min(kn.len())])),
        &[&o, &v, &v2],
    );
    krs(&*t, &kn, None);
    t.run(&ks, &["self-update"]);
    let (v, c) = (ver(&*t), t.run(&krs_s, &["--commit"]));
    t.check("self-update to a version whose kit-rs is there: updated, kit-rs placed", v.has("kit 0.1.2") && c.text() == kn, &[&v, &c]);
    // (#422) every self-update's end in <conf>/state/self-update.json (CI's kit-versions reads it); kit as it was kept first
    // (.prev, kit-rs.prev) and put back when the new kit-rs does not run once in place
    let conf = t.getenv("AGENTKIT_CONFIG").map(PathBuf::from).unwrap_or_else(|| home.join(".config/agentkit"));
    let res = |t: &Ctx| t.read(&conf.join("state/self-update.json"));
    let jv = |j: &str, k: &str| crate::ctx::json(j, k);
    let j = res(&*t);
    t.check(
        "self-update's result file: ok, the commit asked for, the one installed and what its kit-rs says, the version, when",
        jv(&j, "result") == "ok" && jv(&j, "want") == kn && jv(&j, "have") == kn && jv(&j, "kit_rs") == kn && jv(&j, "version") == "0.1.2" && jv(&j, "why").is_empty() && jv(&j, "at").ends_with('Z') && !jv(&j, "epoch").is_empty(),
        &[&j],
    );
    // (#297) the same again: ok, and why says it already is the newest (CI tells that from an update that did not go)
    t.run(&ks, &["self-update"]);
    let j = res(&*t);
    t.check("self-update with nothing newer: ok, why says already the newest", jv(&j, "result") == "ok" && jv(&j, "have") == kn && jv(&j, "why") == format!("已經是最新：{}", &kn[..12]), &[&j]);
    t.w(&r.join("VERSION"), "0.1.3\n");
    t.git(&r, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "a kit-rs that breaks once in place"]);
    let kb = t.git(&r, &["rev-parse", "HEAD"]);
    // (it runs as kit-rs.new, where it is checked, not as kit-rs: as one that needs what only the place it was checked in has)
    krs_in(&*t, &home, &kb, None, "case $0 in */kit-rs) echo broken in place >&2; exit 7;; esac\n");
    let o = t.run(&ks, &["self-update"]);
    let (v, c, j) = (ver(&*t), t.run(&krs_s, &["--commit"]), res(&*t));
    t.check(
        "self-update, the new kit-rs placed but not running there: kit-rs.prev and kit's files put back (the version before, whole), exit 1, why said; result failed",
        o.rc == 1
            && v.has("kit 0.1.2")
            && rev(&*t) == kn
            && c.text() == kn
            && kl.join("kit-rs.prev").is_file()
            && kl.join(".prev/.rev").is_file()
            && !kl.join("kit-rs.back").exists()
            && o.has("新的 kit-rs 放上去後跑不起來（--version 結束碼 7：broken in place）；kit-rs 換回 kit-rs.prev：kit 換回原本的 0.1.2")
            && jv(&j, "result") == "failed"
            && jv(&j, "want") == kb
            && jv(&j, "have") == kn
            && jv(&j, "kit_rs") == kn
            && jv(&j, "before") == kn
            && jv(&j, "why").contains("跑不起來"),
        &[&o, &v, &c, &j],
    );
    // one that does not run anywhere: refused before anything is changed
    krs_in(&*t, &home, &kb, None, "[ \"$1\" = --version ] && exit 9\n");
    let o = t.run(&ks, &["self-update"]);
    let (v, j) = (ver(&*t), res(&*t));
    t.check(
        "self-update, a new kit-rs whose --version fails: not gone to (exit 1), kit as it was; result failed with why",
        o.rc == 1 && v.has("kit 0.1.2") && rev(&*t) == kn && o.has("在這台跑不起來（--version 結束碼 9）") && jv(&j, "result") == "failed" && jv(&j, "want") == kb && jv(&j, "have") == kn && jv(&j, "why").contains("不更新到"),
        &[&o, &v, &j],
    );
    // kit --version: this kit-rs's own commit after the one installed (here the real one runs behind the fake: they differ, said)
    t.check(
        "kit --version: the version, the commit installed and the running kit-rs's own commit",
        v.lines().next().is_some_and(|l| l.starts_with(&format!("kit 0.1.2 ({}) kit-rs ", &kn[..7]))),
        &[&v],
    );
    t.git(&r, &["reset", "-q", "--hard", "HEAD~1"]);
    t.git(&r, &["reset", "-q", "--hard", "HEAD~1"]);
    krs(&*t, &kc, None);
    t.run(&ks, &["self-update"]); // (back to 0.1.1, for what follows)
    let o1 = t.run("sh", &[&ins_sh, "--quiet", "--rev", "nosuch"]);
    let v = ver(&*t);
    t.git(&u, &["branch", "-q", "--unset-upstream"]);
    let uh = t.git(&u, &["rev-parse", "HEAD"]);
    krs(&*t, &uh, None);
    let o = t.run(&ks, &["self-update"]);
    let v_ok = v.lines().any(|l| {
        l.strip_prefix("kit 0.1.1 (").and_then(|x| x.split_once(") kit-rs ")).is_some_and(|(h, _)| h.len() == 7 && h.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
    });
    let v9 = ver(&*t);
    t.check(
        "install.sh --rev not a commit: refused, kit as it was; self-update without an upstream: the clone's HEAD, said so",
        o1.rc != 0 && v_ok && o.has("現在的分支沒有 upstream，裝的是本機的 HEAD") && v9.has("kit 9.9.9") && rev(&*t) == uh,
        &[&o1, &v, &o, &v9],
    );
    t.run(&ks, &["uninstall", "--self"]);
    // a new Mac: zsh, no startup files at all
    t.set_home("home2");
    let h2 = t.home();
    krs_in(&*t, &h2, &uh, None, "");
    t.env("SHELL", "/bin/zsh");
    sh_bare(t, &[&ins_sh]);
    t.check("zsh user without rc gets ~/.zshrc", t.read(&h2.join(".zshrc")).contains("added by agentkit"), &[]);
    match on_path("zsh") {
        Some(z) => {
            t.env("PATH", "/usr/bin:/bin");
            let o = t.run(&z.to_string_lossy(), &["-c", &format!(". \"{}/.zshrc\"; command -v kit", h2.display())]);
            t.path_reset();
            t.check("zsh PATH line works", o.text() == h2.join(".local/bin/kit").to_string_lossy(), &[&o]);
        }
        None => t.skip("zsh not installed"),
    }
    t.set_home("home3");
    let h3 = t.home();
    krs_in(&*t, &h3, &uh, None, "");
    t.env("SHELL", "/bin/bash");
    sh_bare(t, &[&ins_sh]);
    if t.mac() {
        t.check("mac bash user gets ~/.bash_profile", t.read(&h3.join(".bash_profile")).contains("added by agentkit"), &[]);
    } else {
        t.check("linux bash user gets ~/.bashrc", t.read(&h3.join(".bashrc")).contains("added by agentkit"), &[]);
    }
    match std::env::var_os("SHELL") {
        Some(s) => t.env("SHELL", s),
        None => t.unenv("SHELL"),
    }
    t.set_home("home");
    t.check(
        "uninstall --self removes kit",
        !kit.exists() && !kl.exists() && !t.read(&home.join(".claude/CLAUDE.md")).contains("agentkit:begin"),
        &[],
    );
    let u = repo.join("unix");
    t.env("KIT_RS", t.kit_rs());
    t.env("KIT_RS_LIB", &u);
    t.env("KIT_LIB", &u);
}
