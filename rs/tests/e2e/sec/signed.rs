//! Signed approvals: root uses only versions signed on the Mac (tests/sh/signed.sh, tests/ps/signed.ps1). Linux and Mac sign
//! with kit approve; Windows (as tests/ps/signed.ps1) signs approved.txt with ssh-keygen itself. kit-rs placed by kit
//! self-update and install.sh only when the signed record names its sha256: Linux x86_64 and Mac arm64.
use crate::ctx::{Ctx, Out};
use std::path::{Path, PathBuf};

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
/// a path as it is in kit's JSON
fn jesc(p: &Path) -> String {
    s(p).replace('\\', "\\\\").replace('"', "\\\"")
}
/// file:// URL of a local path (Windows: file:///C:/...)
fn furl(p: &Path) -> String {
    let x = s(p).replace('\\', "/");
    if x.starts_with('/') {
        format!("file://{x}")
    } else {
        format!("file:///{x}")
    }
}
fn has_line(s: &str, l: &str) -> bool {
    s.lines().any(|x| x == l)
}
fn append(p: &Path, x: &str) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().append(true).create(true).open(p).unwrap();
    f.write_all(x.as_bytes()).unwrap();
}
#[cfg(unix)]
fn chmod(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn chmod(_: &Path, _: u32) {}
fn sha_hex(p: &Path) -> String {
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
/// find D -type f with each file's content: what kit wrote there (Windows: not PowerShell's or other caches)
fn snap(d: &Path) -> Vec<(String, String)> {
    fn walk(root: &Path, d: &Path, o: &mut Vec<(String, String)>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let (p, m) = (e.path(), e.file_type().unwrap());
            let rel = s(p.strip_prefix(root).unwrap()).replace('\\', "/");
            if cfg!(windows) && (rel.starts_with(".cache") || rel.starts_with(".local") || rel.starts_with("AppData/Local/Microsoft/Windows/PowerShell")) {
                continue;
            }
            if m.is_dir() {
                walk(root, &p, o);
            } else if m.is_file() {
                o.push((rel, sha_hex(&p)));
            }
        }
    }
    let mut o = Vec::new();
    walk(d, d, &mut o);
    o.sort();
    o
}
/// json.awk's leaves (python's json.load in sh): (keys joined by a tab, the value's JSON text)
fn leaves(text: &str) -> Vec<(String, String)> {
    let l = kit_rs::json::Doc::parse(text.as_bytes()).map(|d| d.leaves()).unwrap_or_default();
    String::from_utf8_lossy(&l).lines().filter_map(|x| x.rsplit_once('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
fn leaf<'a>(l: &'a [(String, String)], k: &str) -> &'a str {
    l.iter().find(|(x, _)| x == k).map_or("", |(_, v)| v.as_str())
}
/// sed -n 's/^KEY: *//p'
fn yval(y: &str, key: &str) -> String {
    y.lines().filter_map(|l| l.strip_prefix(key).and_then(|x| x.strip_prefix(':'))).map(|x| x.trim_start_matches(' ').to_string()).collect::<Vec<_>>().join("\n")
}
/// kit as root (lib.sh's rk: HOME, AGENTKIT_CONFIG, AGENTKIT_SOURCES of roothome; tests/ps: Set-Home $RH); stdout only when OUT
fn rk(t: &mut Ctx, out: bool, a: &[&str]) -> Out {
    t.set_home("roothome");
    let o = if out { t.kit_out(a) } else { t.kit(a) };
    t.set_home("home");
    o
}
/// rk, through kit (ctx.rs kit_sh, read by bash); Windows' kit-rs.exe says its own words
fn rk_sh(t: &mut Ctx, a: &[&str]) -> Out {
    t.set_home("roothome");
    let k = t.kit_sh().to_string_lossy().into_owned();
    let o = t.run("bash", &[&[k.as_str()][..], a].concat());
    t.set_home("home");
    o
}
/// a program as root, with the environment a person's shell has (not the test's KIT_RS_LIB)
fn root_run(t: &mut Ctx, prog: &str, a: &[&str]) -> Out {
    t.set_home("roothome");
    for k in ["KIT_RS_LIB", "KIT_LIB"] {
        t.unenv(k);
    }
    let o = t.run(prog, a);
    let u = t.repo().join("unix");
    t.env("KIT_RS_LIB", &u);
    t.env("KIT_LIB", &u);
    t.set_home("home");
    o
}
fn sign(t: &Ctx, key: &Path, f: &Path) -> i32 {
    t.run("ssh-keygen", &["-Y", "sign", "-q", "-f", &s(key), "-n", "agentkit", &s(f)]).rc
}
/// approved.txt with TEXT, signed by KEY (what kit approve writes: tests/ps/signed.ps1's ApprSign)
fn appr_sign(t: &Ctx, aw: &Path, key: &Path, text: &str) {
    t.w(&aw.join("approved.txt"), text);
    let _ = std::fs::remove_file(aw.join("approved.txt.sig"));
    sign(t, key, &aw.join("approved.txt"));
}
fn apush(t: &Ctx, aw: &Path, m: &str) {
    t.git(aw, &["add", "-A"]);
    t.git(aw, &["commit", "-qm", m]);
    t.git(aw, &["push", "-q", "origin", "HEAD"]);
}

pub fn run(t: &mut Ctx) {
    let win = t.win();
    // ---------- signed approvals (root uses only versions signed on the Mac) ----------
    let sa = t.dir().join("signed");
    std::fs::create_dir_all(&sa).unwrap();
    let (key, badkey, signers) = (sa.join("key"), sa.join("badkey"), sa.join("allowed_signers"));
    let kg = |t: &Ctx, c: &str, f: &Path| t.run("ssh-keygen", &["-q", "-t", "ed25519", "-N", "", "-C", c, "-f", &s(f)]).rc == 0;
    let ok = kg(t, "approver", &key) && kg(t, "mallory", &badkey);
    if win {
        t.w(&sa.join("try.txt"), "x\n");
        if !(ok && sign(t, &key, &sa.join("try.txt")) == 0 && sa.join("try.txt.sig").exists()) {
            return t.skip("signed approvals (no ssh-keygen -Y sign here)");
        }
    }
    t.w(&signers, format!("jay namespaces=\"agentkit\" {}\n", t.read(&sa.join("key.pub")).trim()));
    let sw = sa.join("work").join("srcA");
    t.w(&sw.join("rules/ar.md"), "Approved rule v1.\n");
    t.w(&sw.join("kit.yaml"), "name: srcA\nrequired:\n  rules: [ar]\n");
    let srca_git = sa.join("srcA.git");
    for a in [&["init", "-q"][..], &["config", "user.name", "t"], &["config", "user.email", "t@t"], &["add", "-A"], &["commit", "-qm", "v1"]] {
        t.git(&sw, a);
    }
    t.git(&sa, &["clone", "-q", "--bare", &s(&sw), &s(&srca_git)]);
    t.git(&sw, &["remote", "add", "origin", &s(&srca_git)]);
    t.git(&sw, &["fetch", "-q", "origin"]);
    let v1 = t.git(&sw, &["rev-parse", "HEAD"]);
    let aw = sa.join("appr-work");
    let appr_git = sa.join("approvals.git");
    std::fs::create_dir_all(&aw).unwrap();
    for a in [&["init", "-q"][..], &["config", "user.name", "t"], &["config", "user.email", "t@t"]] {
        t.git(&aw, a);
    }
    let approve = |t: &Ctx| t.kit(&["approve", &s(&aw), &s(&sw), "--key", &s(&key), "--yes"]);
    if !win {
        t.git(&aw, &["commit", "-q", "--allow-empty", "-m", "start"]);
        t.git(&sa, &["clone", "-q", "--bare", &s(&aw), &s(&appr_git)]);
        t.git(&aw, &["remote", "add", "origin", &s(&appr_git)]);
        let o = approve(t);
        let at = t.read(&aw.join("approved.txt"));
        t.check(
            "approve signs and commits",
            o.rc == 0 && aw.join("approved.txt.sig").exists() && has_line(&at, "serial: 1") && at.lines().any(|l| l.starts_with("srcA ")),
            &[&o, &at],
        );
        t.git(&aw, &["push", "-q", "origin", "HEAD"]);
    } else {
        appr_sign(t, &aw, &key, &format!("serial: 1\nsrcA {v1}\n"));
        t.git(&aw, &["add", "-A"]);
        t.git(&aw, &["commit", "-qm", "s1"]);
        t.git(&sa, &["clone", "-q", "--bare", &s(&aw), &s(&appr_git)]);
        t.git(&aw, &["remote", "add", "origin", &s(&appr_git)]);
        std::fs::copy(aw.join("approved.txt"), sa.join("old.txt")).unwrap();
        std::fs::copy(aw.join("approved.txt.sig"), sa.join("old.sig")).unwrap();
    }
    t.set_home("roothome");
    let rh: PathBuf = t.home();
    t.set_home("home");
    let (rsrc, mf) = (rh.join("agentkit").join("srcA"), rh.join(".config/agentkit/machine.yaml"));
    let o = rk(t, false, &["init", &furl(&srca_git), "--approvals", &furl(&appr_git), "--signers", &s(&signers)]);
    let (h, cm) = (t.git(&rsrc, &["rev-parse", "HEAD"]), t.read(&rh.join(".claude/CLAUDE.md")));
    t.check("signed init uses the approved commit", o.rc == 0 && h == v1 && cm.contains("ar.md"), &[&o, &h, &cm]);
    let m = t.read(&mf);
    t.check(
        "machine.yaml keeps approvals and signers",
        m.lines().any(|l| l.starts_with("approvals: file://")) && m.lines().any(|l| l.len() > 9 && l.starts_with("signers: ")),
        &[&m],
    );
    t.w(&sw.join("rules/ar.md"), "Unapproved v2.\n");
    t.git(&sw, &["commit", "-qam", "v2"]);
    t.git(&sw, &["push", "-q", "origin", "HEAD"]);
    let v2 = t.git(&sw, &["rev-parse", "HEAD"]);
    rk(t, false, &["sync"]);
    let (h, ar) = (t.git(&rsrc, &["rev-parse", "HEAD"]), t.read(&rsrc.join("rules/ar.md")));
    t.check("unapproved new commit is not used", h == v1 && ar.contains("v1"), &[&h, &ar]);
    rk(t, false, &["add", "skill", "nothing"]);
    let mok = t.read(&mf);
    let mut er: Vec<String> = Vec::new();
    // an approvals line written wrong: kit add (rm: the same check) does not write machine.yaml without it, kit sync stops
    for x in ["", " [oops"] {
        let bad: String = mok.lines().map(|l| if l.starts_with("approvals: ") { format!("approvals:{x}\n") } else { format!("{l}\n") }).collect();
        t.w(&mf, &bad);
        for a in [&["add", "rule", "ar"][..], &["sync"]] {
            let o = if !win && a[0] == "add" { rk_sh(t, a) } else { rk(t, false, a) }; // ([addrm-odd])
            // (Windows, tests/ps: a list never closed may say its yaml error, machine.yaml:N:, first)
            let said = o.has("approvals 讀不出值") || (win && o.text().split("machine.yaml:").skip(1).any(|r| r.split_once(": ").is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))));
            if !(o.rc == 1 && said && t.read(&mf) == bad) {
                er.push(format!("kit {} (approvals:{x}): {} {}", a.join(" "), o.rc, o.text()));
            }
        }
    }
    t.w(&mf, &mok);
    let ers = er.join("\n");
    t.check("an approvals line written wrong: kit add and sync stop, machine.yaml as it was", er.is_empty(), &[&ers]);
    let m = t.read(&mf);
    t.check("add/rm keep the approvals setting", m.lines().any(|l| l.starts_with("approvals: ")), &[&m]);
    if !win {
        let o = approve(t);
        t.check("approve shows what changed", o.has("v2") && o.has("rules/ar.md"), &[&o]);
        t.w(&sa.join("old.txt"), t.git(&aw, &["show", "HEAD~1:approved.txt"]) + "\n");
        t.w(&sa.join("old.sig"), t.git(&aw, &["show", "HEAD~1:approved.txt.sig"]) + "\n");
        t.git(&aw, &["push", "-q", "origin", "HEAD"]);
    } else {
        appr_sign(t, &aw, &key, &format!("serial: 2\nsrcA {v2}\n"));
        apush(t, &aw, "s2");
        std::fs::copy(aw.join("approved.txt"), sa.join("v2.txt")).unwrap();
        std::fs::copy(aw.join("approved.txt.sig"), sa.join("v2.sig")).unwrap();
    }
    let o = rk(t, false, &["sync"]);
    let h = t.git(&rsrc, &["rev-parse", "HEAD"]);
    t.check("approved v2 is used after approve", h == v2 && o.has("換到核准的版本"), &[&o, &h]);
    // (#693) only kit itself from the signed list (self_update_approvals:), the sources as they are: a source whose own remote
    // stopped before the commit signed for it is said at every kit sync (it pulled nothing and said nothing)
    let (stale, ap) = (sa.join("stale").join("srcA.git"), sa.join("su-appr"));
    std::fs::create_dir_all(sa.join("stale")).unwrap();
    std::fs::create_dir_all(&ap).unwrap();
    t.git(&sa, &["clone", "-q", "--bare", &s(&srca_git), &s(&stale)]);
    t.git(&stale, &["update-ref", "HEAD", &v1]);
    for f in ["approved.txt", "approved.txt.sig"] {
        std::fs::copy(aw.join(f), ap.join(f)).unwrap();
    }
    t.set_home("suhome");
    let suh = t.home();
    let (sm, sr) = (suh.join(".config/agentkit/machine.yaml"), suh.join("agentkit").join("srcA"));
    let o0 = t.kit(&["init", &furl(&stale)]);
    append(&sm, &format!("self_update_approvals: {}\nself_update_signers: {}\n", s(&ap), s(&signers)));
    let o = t.kit(&["sync"]);
    t.check(
        "self_update_approvals: a source without the signed commit is said, kit sync goes on",
        o0.rc == 0 && !o0.has("核准的版本") && o.rc == 0 && o.has(&format!("kit: srcA 裡沒有核准的版本（{}），這台用的還是舊的", &v2[..8])),
        &[&o0, &o],
    );
    t.git(&stale, &["update-ref", "HEAD", &v2]);
    let o = t.kit(&["sync"]);
    let h = t.git(&sr, &["rev-parse", "HEAD"]);
    t.check("self_update_approvals: the source at the signed commit: nothing said", o.rc == 0 && h == v2 && !o.has("核准的版本"), &[&o, &h]);
    t.git(&stale, &["update-ref", "HEAD", &v1]);
    t.git(&sr, &["reset", "-q", "--hard", &v1]);
    let o = t.kit(&["sync"]);
    t.check("self_update_approvals: a source behind the signed commit: by how many", o.rc == 0 && o.has(&format!("kit: srcA 落後核准的版本 1 個 commit（{}）", &v2[..8])), &[&o]);
    append(&ap.join("approved.txt"), "srcB x\n");
    let o = t.kit(&["sync"]);
    t.check("self_update_approvals: a list not signed right says nothing of a source", o.rc == 0 && !o.has("核准的版本"), &[&o]);
    t.set_home("home");
    // someone with write access to the approvals repo but without the key
    t.w(&aw.join("approved.txt"), format!("# x\nserial: 9\nsrcA {v1}\n"));
    apush(t, &aw, "forged");
    let o = rk(t, false, &["sync"]);
    let ar = t.read(&rsrc.join("rules/ar.md"));
    t.check("edited list without a new signature is refused", o.has("簽章不對") && ar.contains("Unapproved v2"), &[&o, &ar]);
    appr_sign(t, &aw, &badkey, &format!("# x\nserial: 9\nsrcA {v1}\n"));
    apush(t, &aw, "forged2");
    let o = rk(t, false, &["sync"]);
    let ar = t.read(&rsrc.join("rules/ar.md"));
    t.check("list signed by another key is refused", o.has("簽章不對") && ar.contains("Unapproved v2"), &[&o, &ar]);
    std::fs::copy(sa.join("old.txt"), aw.join("approved.txt")).unwrap();
    std::fs::copy(sa.join("old.sig"), aw.join("approved.txt.sig")).unwrap();
    apush(t, &aw, "replay");
    let o = rk(t, false, &["sync"]);
    let ar = t.read(&rsrc.join("rules/ar.md"));
    t.check("an older signed list (serial 1) cannot roll back", o.has("比上次用的舊") && ar.contains("Unapproved v2"), &[&o, &ar]);
    append(&rsrc.join("rules/ar.md"), "local edit\n");
    if !win {
        t.git(&aw, &["checkout", "-q", "HEAD~3", "--", "approved.txt", "approved.txt.sig"]);
    } else {
        std::fs::copy(sa.join("v2.txt"), aw.join("approved.txt")).unwrap();
        std::fs::copy(sa.join("v2.sig"), aw.join("approved.txt.sig")).unwrap();
    }
    apush(t, &aw, "restore");
    rk(t, false, &["sync"]);
    let ar = t.read(&rsrc.join("rules/ar.md"));
    t.check("local edits in the clone are reset to the approved commit", !ar.contains("local edit"), &[&ar]);
    // status --json with approvals: only the approvals clone that is here already (never pulled), nothing written
    let v2 = t.git(&sw, &["rev-parse", "HEAD"]);
    if !win {
        approve(t);
    } else {
        appr_sign(t, &aw, &key, &format!("serial: 3\nsrcA {v2}\n"));
        t.git(&aw, &["add", "-A"]);
        t.git(&aw, &["commit", "-qm", "s3"]);
    }
    t.git(&aw, &["push", "-q", "origin", "HEAD"]); // serial 3, not pulled here
    let s0 = snap(&rh);
    let o = rk(t, true, &["status", "--json"]);
    let src_line = |dir: &Path, c: &str, a: &str| format!("    {{\"name\": \"srcA\", \"source\": \"{}\", \"dir\": \"{}\", \"commit\": {c}, \"approved\": {a}}}", furl(&srca_git), jesc(dir));
    let (q2, l) = (format!("\"{v2}\""), src_line(&rsrc, &format!("\"{v2}\""), &format!("\"{v2}\"")));
    t.check(
        "status --json with approvals: serial, used, valid; the approved commit next to the one in use",
        o.rc == 0 && has_line(o.text(), r#"  "approvals": {"serial": 2, "used": 2, "valid": true},"#) && has_line(o.text(), &l),
        &[&o, &l],
    );
    let same = snap(&rh) == s0;
    t.check("status --json with approvals: nothing fetched or written", same, &[&same]);
    t.check("status --json with approvals: nothing waits for the signer (the remote is at the approved commit)", has_line(o.text(), r#"  "pending": [],"#), &[&o]);
    append(&rh.join("agentkit/.approvals/approved.txt"), "srcB 0123456789012345678901234567890123456789\n");
    let o = rk(t, true, &["status", "--json"]);
    let l = src_line(&rsrc, &q2, "null");
    t.check(
        "status --json: an edited approved.txt is not valid, no approved commits",
        o.rc == 0 && has_line(o.text(), r#"  "approvals": {"serial": 2, "used": 2, "valid": false},"#) && has_line(o.text(), &l),
        &[&o, &l],
    );
    t.git(&rh.join("agentkit/.approvals"), &["checkout", "-q", "--", "approved.txt"]);
    let nc = t.dir().join("noclone");
    std::fs::create_dir_all(nc.join("conf")).unwrap();
    std::fs::copy(&mf, nc.join("conf/machine.yaml")).unwrap();
    t.env("AGENTKIT_CONFIG", nc.join("conf"));
    t.env("AGENTKIT_SOURCES", nc.join("src"));
    let o = rk(t, true, &["status", "--json"]);
    t.unenv("AGENTKIT_CONFIG");
    t.unenv("AGENTKIT_SOURCES");
    let l = src_line(&nc.join("src").join("srcA"), "null", "null");
    let names: Vec<String> = std::fs::read_dir(nc.join("conf")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    t.check(
        "status --json: no approvals clone yet: not valid, none made",
        o.rc == 0 && has_line(o.text(), r#"  "approvals": {"serial": null, "used": null, "valid": false},"#) && has_line(o.text(), &l) && !nc.join("src").exists() && names == ["machine.yaml"],
        &[&o, &l],
    );
    // a new commit on the source, fetched by kit sync but not approved: kit status says it waits for the signer
    t.w(&sw.join("rules/ar.md"), "v3, not approved yet.\n");
    t.git(&sw, &["commit", "-qam", "v3"]);
    t.git(&sw, &["push", "-q", "origin", "HEAD"]);
    rk(t, false, &["sync"]);
    let v3 = t.git(&sw, &["rev-parse", "HEAD"]);
    let o = rk(t, true, &["status", "--json"]);
    let h = t.git(&rsrc, &["rev-parse", "HEAD"]);
    let lv = leaves(o.text());
    let mut idx: Vec<&str> = lv.iter().filter_map(|(k, _)| k.strip_prefix("pending\t")?.split('\t').next()).collect();
    idx.dedup();
    let since: f64 = leaf(&lv, "pending\t1\tsince").parse().unwrap_or(0.0);
    let mach = leaf(&lv, "pending\t1\tmachine");
    t.check(
        "status --json: a new commit kit sync fetched but nobody approved waits for the signer (pending, kind sign)",
        o.rc == 0
            && h == v2
            && idx == ["1"]
            && leaf(&lv, "pending\t1\tkind") == "\"sign\""
            && leaf(&lv, "pending\t1\tname") == "\"srcA\""
            && leaf(&lv, "pending\t1\tcommits") == "1"
            && leaf(&lv, "pending\t1\thead") == format!("\"{v3}\"")
            && leaf(&lv, "pending\t1\twhat") == "\"srcA 有 1 個新 commit 等核准\""
            && since > 1e12
            && !["", "null", "false", "0", "\"\""].contains(&mach),
        &[&o, &h],
    );
    if !win {
        approve(t);
        t.git(&aw, &["push", "-q", "origin", "HEAD"]);
    } else {
        appr_sign(t, &aw, &key, &format!("serial: 4\nsrcA {v3}\n"));
        apush(t, &aw, "s4");
    }
    rk(t, false, &["sync"]);
    let o = rk(t, true, &["status", "--json"]);
    let h = t.git(&rsrc, &["rev-parse", "HEAD"]);
    t.check("status --json: approved and synced: nothing pending", has_line(o.text(), r#"  "pending": [],"#) && h == v3, &[&o, &h]);
    t.env("AGENTKIT_SOURCES", rh.join("agentkit2"));
    let a = ["init", &furl(&srca_git), "--approvals", &s(&sa.join("nowhere")), "--signers", &s(&signers)];
    let o = if win { rk(t, false, &a) } else { rk_sh(t, &a) }; // ([init-odd])
    t.unenv("AGENTKIT_SOURCES");
    t.check("signed init without a valid list stops", o.rc != 0 && !rh.join("agentkit2/srcA/rules").exists(), &[&o]);
    if win {
        let o = rk(t, false, &["init", &furl(&srca_git), "--approvals", &furl(&appr_git)]);
        t.check("signed: --approvals without --signers refused", o.rc != 0 && o.has("要一起給"), &[&o]);
        return;
    }
    // the approvals repo and key are remembered: kit approve <clone> --push; kit list --json says what this computer signs
    t.w(&sw.join("rules/ar.md"), "v4.\n");
    t.git(&sw, &["commit", "-qam", "v4"]);
    t.git(&sw, &["push", "-q", "origin", "HEAD"]);
    let o = t.kit(&["approve", &s(&sw), "--yes", "--push"]);
    let (pa, sh) = (t.git(&appr_git, &["show", "HEAD:approved.txt"]), t.git(&sw, &["rev-parse", "HEAD"]));
    let pv = pa.lines().find_map(|l| l.split_whitespace().collect::<Vec<_>>().get(..2).filter(|f| f[0] == "srcA").map(|f| f[1].to_string())).unwrap_or_default();
    t.check("approve <clone>: the approvals repo and key of last time; --push pushes it", o.rc == 0 && o.has("推上去了") && pv == sh, &[&o, &pa, &sh]);
    let o = t.kit(&["approve"]);
    t.check("approve with no clone: usage", o.rc != 0 && o.has("用法"), &[&o]);
    let sc = t.dir().join("signconf");
    std::fs::create_dir_all(&sc).unwrap();
    let _ = std::fs::copy(t.home().join(".config/agentkit/state.tsv"), sc.join("state.tsv")); // (this HOME has no kit init: its own config, the same state)
    t.env("AGENTKIT_CONFIG", &sc);
    t.env("AGENTKIT_SOURCES", t.dir().join("signsrc"));
    t.kit(&["init", &s(&sw)]);
    let o = t.kit_out(&["list", "--json"]);
    t.unenv("AGENTKIT_CONFIG");
    t.unenv("AGENTKIT_SOURCES");
    let lv = leaves(o.text());
    let ap: Vec<&(String, String)> = lv.iter().filter(|(k, _)| k.starts_with("sign\tapproved\t") || k == "sign\tapproved").collect();
    let serial: f64 = leaf(&lv, "sign\tserial").parse().unwrap_or(0.0);
    let sh = t.git(&sw, &["rev-parse", "HEAD"]);
    t.check(
        "list --json: sign, the approvals this computer signs with",
        leaf(&lv, "sign\tapprovals").trim_matches('"').ends_with("/appr-work")
            && serial >= 4.0
            && ap.len() == 2
            && leaf(&lv, "sign\tapproved\t1\tname") == "\"srcA\""
            && leaf(&lv, "sign\tapproved\t1\tcommit") == format!("\"{sh}\""),
        &[&o],
    );
    // kit-rs with approvals (#291, t1h ①): kit self-update places kit-rs only when its sha256 is the one the signed record names
    // together with kit's commit (kit-rs <commit>, kit-rs-<os>-<cpu> <sha256>: lines put in approved.txt before kit approve, as
    // kit-autosign does); the SHA256SUMS next to it in ~/src/kit-rs.git is not trusted
    let rp = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x86_64",
        ("macos", "aarch64") => "darwin-aarch64",
        _ => return,
    };
    let (ks_dir, kb, kl) = (sa.join("work/agentkit"), t.dir().join("kitrs"), rh.join(".local/share/agentkit"));
    std::fs::create_dir_all(&kb).unwrap();
    for x in ["unix", "templates", "tools", "VERSION"] {
        cp_r(&t.repo().join(x), &ks_dir.join(x));
    }
    for a in [&["init", "-q"][..], &["config", "user.name", "t"], &["config", "user.email", "t@t"], &["add", "-A"], &["commit", "-qm", "k1"]] {
        t.git(&ks_dir, a);
    }
    let ak_git = sa.join("agentkit.git");
    t.git(&sa, &["clone", "-q", "--bare", &s(&ks_dir), &s(&ak_git)]);
    let kc = t.git(&ks_dir, &["rev-parse", "HEAD"]);
    let krb = rh.join("src/kit-rs.git");
    let bin = kb.join(format!("kit-rs-{rp}"));
    // root's ~/src/kit-rs.git's kit-rs: kc, a kit-rs-<this machine> that says kc (EXTRA: a line more), SHA256SUMS that agrees
    let krs = |t: &Ctx, extra: &str, to: &Path| {
        t.w(&kb.join("COMMIT"), format!("{kc}\n"));
        t.w(&bin, format!("#!/bin/sh\necho {kc}\n{extra}"));
        chmod(&bin, 0o755);
        t.w(&kb.join("SHA256SUMS"), format!("{}  kit-rs-{rp}\n", sha_hex(&bin)));
        if !kb.join(".git").exists() {
            t.git(&kb, &["init", "-q"]);
        }
        t.git(&kb, &["add", "-A"]);
        t.git(&kb, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "kit-rs"]);
        t.git(&kb, &["push", "-q", "-f", &s(to), "HEAD:refs/heads/kit-rs"]);
    };
    t.git(&t.dir(), &["init", "-q", "--bare", &s(&krb)]);
    krs(t, "", &krb);
    let ks = sha_hex(&bin);
    t.git(&t.dir(), &["clone", "-q", &furl(&ak_git), &s(&rh.join("src/agentkit"))]);
    let inst = s(&rh.join("src/agentkit/unix/install.sh"));
    root_run(t, "sh", &[&inst, "--quiet"]);
    let at: String = t.read(&aw.join("approved.txt")).lines().filter(|l| !l.split_whitespace().next().unwrap_or("").starts_with("kit-rs")).map(|l| format!("{l}\n")).collect();
    t.w(&aw.join("approved.txt"), format!("{at}kit-rs {kc}\nkit-rs-{rp} {ks}\n"));
    t.kit(&["approve", &s(&aw), &s(&ks_dir), "--key", &s(&key), "--yes"]);
    t.git(&aw, &["push", "-q", "origin", "HEAD"]);
    let krs_l = kl.join("kit-rs");
    let kv = |t: &Ctx| t.run(&s(&krs_l), &["--commit"]).text().to_string();
    // (the installed kit: the kit-rs built here, in the installed kit's folder; the kit-rs placed below are only names)
    let any = t.dir().join("kit-rs-any");
    t.w(&any, format!("#!/bin/sh\n[ \"$1\" = --commit ] && exec cat \"{k}/.rev\"\nKIT_RS_LIB={k}; export KIT_RS_LIB\nexec \"{}\" \"$@\"\n", s(&t.kit_rs()), k = s(&kl)));
    chmod(&any, 0o755);
    let any_s = s(&any);
    let rk2 = |t: &mut Ctx| {
        let real = t.kit_rs();
        t.env("KIT_RS", &any);
        let o = root_run(t, &any_s, &["self-update"]);
        t.env("KIT_RS", real);
        o
    };
    let o = rk2(t);
    let (v, at) = (kv(t), t.read(&aw.join("approved.txt")));
    t.check(
        "approvals: self-update places kit-rs whose sha256 the signed record names with kit's commit",
        v == kc && o.has(&format!("kit-rs 放好了（kit-rs-{rp}，sha256 對過核准紀錄）")) && has_line(&at, &format!("kit-rs-{rp} {ks}")),
        &[&o, &v],
    );
    let _ = std::fs::remove_file(&krs_l);
    krs(t, "# not what was signed", &krb);
    let o = rk2(t);
    t.check(
        "approvals: a kit-rs changed after signing (its SHA256SUMS changed with it) is refused: the record's sha256 counts",
        !krs_l.exists() && o.has(&format!("跟核准紀錄的 {} 不一樣", &ks[..12])),
        &[&o],
    );
    // install.sh run by hand (a kit-rs that broke): the same, the signed record decides, not SHA256SUMS
    let ri = |t: &mut Ctx| root_run(t, "sh", &[&inst]);
    let o = ri(t);
    t.check("approvals: install.sh refuses a kit-rs that is not the signed one", o.rc == 1 && !krs_l.exists() && o.has("的 sha256 跟簽過的核准紀錄的不一樣，不放。停在這裡"), &[&o]);
    krs(t, "", &krb);
    let o = ri(t);
    let v = kv(t);
    t.check("approvals: install.sh places the signed one", o.rc == 0 && v == kc && o.has("kit-rs 也放好了（sha256 對過簽過的核准紀錄）"), &[&o, &v]);
    let _ = std::fs::remove_file(&krs_l);
    let mut af = rh.join("agentkit/.approvals/approved.txt");
    if !af.is_file() {
        af = PathBuf::from(yval(&t.read(&mf), "approvals")).join("approved.txt");
    }
    let keep = t.read(&af);
    append(&af, "# changed\n");
    let o1 = ri(t);
    t.w(&af, &keep);
    let stf = rh.join(".config/agentkit/state.tsv");
    let keep = t.read(&stf);
    let st: String = keep
        .lines()
        .map(|l| {
            let mut f: Vec<&str> = l.split('\t').collect();
            if f.len() > 1 && f[0] == "approvals" && f[1] == "serial" {
                if f.len() < 3 {
                    f.resize(3, "");
                }
                f[2] = "999";
            }
            f.join("\t") + "\n"
        })
        .collect();
    t.w(&stf, st);
    let o2 = ri(t);
    t.w(&stf, &keep);
    let my = t.read(&mf);
    t.w(&mf, my.lines().map(|l| if l.starts_with("approvals:") { "approvals:\n".to_string() } else { format!("{l}\n") }).collect::<String>());
    let o3 = ri(t);
    t.w(&mf, &my);
    t.check(
        "approvals: install.sh places none with a record changed after signing, one older than the last used, an approvals line with no value",
        o1.rc == 1 && o2.rc == 1 && o3.rc == 1 && !krs_l.exists() && o1.has("簽過的核准紀錄沒有這一版") && o3.has("approvals 讀不出值"),
        &[&o1, &o2, &o3],
    );
    krs(t, "# not what was signed", &krb); // (its SHA256SUMS agrees: placed only if approvals were taken as none)
    let (av, sg) = (yval(&my, "approvals"), yval(&my, "signers"));
    let mut bad = String::new();
    for w in ["bom", "space", "indent", "quote"] {
        let y = match w {
            "bom" => format!("\u{feff}approvals: {av}\nsigners: {sg}\n"),
            "space" => format!("approvals : {av}\nsigners: {sg}\n"),
            "indent" => format!("  approvals: {av}\n  signers: {sg}\n"),
            _ => format!("\"approvals\": {av}\nsigners: {sg}\n"),
        };
        t.w(&mf, y);
        if ri(t).rc == 0 {
            bad += &format!(" {w}");
        }
        if krs_l.exists() {
            bad += &format!(" {w}:placed");
            let _ = std::fs::remove_file(&krs_l);
        }
    }
    t.w(&mf, &my);
    let name = format!(
        "approvals: install.sh, the key written another way (a UTF-8 BOM, a space before the colon, indented, quoted): not taken as none:{}",
        if bad.is_empty() { " ok" } else { bad.as_str() }
    );
    t.check(&name, bad.is_empty(), &[&bad]);
    // root's ~/src/kit-rs.git, a clone of CI's (jay's): its kit-rs branch fetched from origin first, so it is not stuck at the
    // version it was cloned at (12/12: root's kit had no kit-rs, every hook of home/t2 failed)
    let ci = t.dir().join("ci-kitrs.git");
    t.git(&t.dir(), &["init", "-q", "--bare", &s(&ci)]);
    t.git(&krb, &["remote", "add", "origin", &s(&ci)]);
    krs(t, "", &ci);
    let o = rk2(t);
    let v = kv(t);
    t.check(
        "approvals: ~/src/kit-rs.git a clone behind its origin: its kit-rs fetched first, then placed",
        v == kc && o.has(&format!("kit-rs 放好了（kit-rs-{rp}，sha256 對過核准紀錄）")),
        &[&o, &v],
    );
    // (#370) the record behind origin: a new commit not signed yet (just fetched here) is not installed, as before; one this
    // clone has had for over an hour (origin's reflog) is "核准紀錄過時", exit 1, said how to bring it up, never "已經是最新"
    let cl = rh.join("src/agentkit");
    let next = |t: &Ctx, m: &str| {
        t.w(&ks_dir.join("NEXT"), format!("{m}\n"));
        t.git(&ks_dir, &["add", "-A"]);
        t.git(&ks_dir, &["commit", "-qm", m]);
        t.git(&ks_dir, &["push", "-q", &s(&ak_git), "HEAD:refs/heads/master"]);
    };
    next(t, "k2");
    let o = rk2(t);
    let v = kv(t);
    t.check("approvals: origin has a commit not signed yet, fetched just now: kit stays at the signed one, not stale", o.rc == 0 && v == kc && !o.has("核准紀錄過時"), &[&o, &v]);
    next(t, "k3");
    // (this clone's first move past the record two hours ago: its reflog so far, k2 just now, dropped)
    t.git(&cl, &["reflog", "expire", "--expire=all", "refs/remotes/origin/master"]);
    let old = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() - 7200;
    let f = std::process::Command::new("git").args(["-C", &s(&cl), "fetch", "-q", "origin"]).env("GIT_COMMITTER_DATE", format!("{old} +0000")).status();
    let o = rk2(t);
    let (v, j) = (kv(t), t.read(&rh.join(".config/agentkit/state/self-update.json")));
    t.check(
        "approvals: origin past the signed record for over an hour (this clone's reflog): 核准紀錄過時, exit 1, how to bring it up; result file failed",
        f.is_ok_and(|x| x.success())
            && o.rc == 1
            && v == kc
            && o.has("核准紀錄過時：origin 的 ")
            && o.has(" 分鐘前就拿到了")
            && o.has(&format!("還停在 {}", &kc[..12]))
            && o.has("再跑 kit self-update")
            && !o.has("已經是最新")
            && j.contains("\"result\": \"failed\"")
            && j.contains("核准紀錄過時"),
        &[&o, &v, &j],
    );
    // (t1h) a new push since (its reflog entry just now): still stale, the first move past the record counts, not the last
    next(t, "k4");
    let f = t.run("git", &["-C", &s(&cl), "fetch", "-q", "origin"]);
    let o = rk2(t);
    t.check("approvals: a new push since, fetched just now: still 核准紀錄過時 (the first move past the record counts)", f.rc == 0 && o.rc == 1 && o.has("核准紀錄過時：origin 的 "), &[&f, &o]);
    // (t1h) installed W, approved X, origin at Y for over an hour: X installed as before, not stale
    let w = t.git(&ks_dir, &["rev-parse", "HEAD~1"]);
    t.w(&kl.join(".rev"), format!("{w}\n"));
    let o = rk2(t);
    let (v, r) = (kv(t), t.read(&kl.join(".rev")));
    t.check(
        "approvals: installed not the approved one, origin past the record for over an hour: the approved one installed, not stale",
        o.rc == 0 && v == kc && r.trim() == kc && o.has("kit：已更新到") && !o.has("核准紀錄過時"),
        &[&o, &v, &r],
    );
}
