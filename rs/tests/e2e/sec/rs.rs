//! kit-rs's reads and writes, byte for byte as bash printed and wrote them (tests/sh/rs.sh, #291), the same steps. kit is run as
//! the old section's kit-rs side ran it: "$KIT" (unix/kit) with KIT_RS, kit-rs alone where it ran "$RS". Bash's side, where the
//! old section read it from lib.sh's gold: tests/gold/rs/<OS>.txt as kept (rs_gold.rs: unpack, @NAME@ given back, compared
//! byte for byte; nothing made again), the state lists in their old shape; kit task and kit pending: the sha256s of what bash
//! printed, tests/sh/rs-gold.txt. Where the old section ran bash itself (KIT_RS=off, KIT_RS_CHECK, what unix/kit does when kit-rs
//! says 3 or 4 or crashes), it still does. Fixed time (KIT_RS_NOW) in three time zones. Unix only; no gold for this OS (the
//! Mac, where the old section ran bash live): skipped.
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[path = "../rs_gold.rs"]
pub mod g;
mod b {
    //! rs.sh 241–461: kit compact, ci-template, usage, place, decisions verify (rest.rs); unix/kit's switch; kit task
    //! check-commit's commits let through; the reads unix/kit hands to kit-rs; kit check (check.rs)
    use super::*;
    use crate::ctx::Ctx;

    /// cp -Rp A B: modes and modification times kept, links as links
    fn cprp(a: &Path, b: &Path) {
        let m = std::fs::symlink_metadata(a).unwrap();
        if m.file_type().is_symlink() {
            symlink(&ps(&std::fs::read_link(a).unwrap()), b);
            return;
        }
        if m.is_dir() {
            md(b);
            for e in std::fs::read_dir(a).unwrap().flatten() {
                cprp(&e.path(), &b.join(e.file_name()));
            }
            chmod(b, perm(&m));
        } else {
            std::fs::copy(a, b).unwrap();
        }
        if let (Ok(t), Ok(f)) = (m.modified(), std::fs::File::open(b)) {
            let _ = f.set_modified(t);
        }
    }
    /// touch -t (SECS ago) P
    fn mtime_ago(p: &Path, secs: u64) {
        if let Ok(f) = std::fs::File::options().write(true).open(p) {
            let _ = f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(secs));
        }
    }
    /// PROG ARGS with INPUT on stdin (the runner's environment): its stdout
    fn pipe(prog: &str, args: &[&str], input: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut c = Command::new(prog).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let mut i = c.stdin.take().unwrap();
        let inp = input.to_vec();
        let th = std::thread::spawn(move || {
            let _ = i.write_all(&inp);
        });
        let o = c.wait_with_output().unwrap();
        let _ = th.join();
        o.stdout
    }
    fn last_line(b: &[u8]) -> String {
        lossy(trim(b)).rsplit('\n').next().unwrap_or("").to_string()
    }
    fn first_line(p: &Path) -> String {
        rds(p).lines().next().unwrap_or("").to_string()
    }
    /// "$KIT" ARGS 2>ERRF (KIT_RS=$RS unless ENV says): its stdout and exit code
    fn kf(s: &mut S, cwd: &Path, env: &[(&str, &str)], args: &[&str], errf: &Path) -> R {
        let (rs, kit, ef) = (ps(&s.rs), ps(&s.kit.join("unix/kit")), ps(errf));
        let mut e: Vec<(&str, &str)> = vec![("KIT_RS", rs.as_str())];
        e.extend_from_slice(env);
        e.push(("KIT_TEST_ERRF", ef.as_str()));
        let mut a = vec!["-c", "f=$KIT_TEST_ERRF; unset KIT_TEST_ERRF; exec \"$0\" \"$@\" 2>\"$f\"", kit.as_str()];
        a.extend_from_slice(args);
        s.x(Path::new("/bin/sh"), cwd, &e, &a, How::Out, None)
    }
    fn words(a: &str) -> Vec<&str> {
        a.split(' ').filter(|w| !w.is_empty()).collect()
    }

    pub fn run(s: &mut S, t: &mut Ctx) {
        let c = rsconf(s);
        // (what part a leaves in qt-app.tsv: the channel lines it adds)
        add(
            &c.join("notes/channels/qt-app.tsv"),
            [tl(&[&tm(22), "say", "dev", "t2", "附檔的 \"x\"", "/a/b/c.png\u{1f}C:\\x\\y.txt", "t9"]), tl(&[&tm(23), "say", "", "t2", "[#qt-app #3] 開工：做。分工：dev 做", ""]), tl(&[&tm(24), "reply", "", "", "回 1.5", "1.5"]), tl(&[&tm(25), "deliver", "dev", "t2", "failed", "7"])].concat(),
        );
        let (cs, tdir, fxp, rev, rss) = (ps(&c), s.t.clone(), fx(s), s.rev.clone(), ps(&s.rs));

        // ---------- kit compact, ci-template, usage, place, decisions verify: kit-rs first (unix/kit's top), the bytes bash prints and writes ----------
        let rr = s.p("rrest");
        for d in ["conf/ctx", "home", "w"] {
            md(&rr.join(d));
        }
        // (no omp, no herdr-sign on PATH: usage's omp numbers asked again in the background; decisions: openssl)
        let nox: String = s.path.split(':').filter(|d| !(Path::new(d).join("omp").is_file() || Path::new(d).join("herdr-sign").is_file())).map(|d| format!("{d}:")).collect();
        let rpath = format!("{}:{nox}", ps(&s.p("fakedate")));
        let rrl = s.p("rr.log");
        let rrw = s.p("rrw");
        exe(&rrw, format!("#!/bin/sh\n\"{rss}\" \"$@\"; s=$?\n[ \"$1\" = --commit ] || echo \"$s $1\" >> \"{}\"\nexit $s\n", ps(&rrl)));
        wr(&rrl, "");
        let rrws = ps(&rrw);
        let (mut nc, mut nd) = (0u32, 0u32);
        let mut why = String::new();
        // cmpr [VAR=X...] -- ARGS: kit ARGS in T/rb/w by kit-rs, and what bash did there (gold rr, gtree)
        let cmpr = |s: &mut S, env: &[(&str, &str)], args: &[&str], pinned: bool, why: &mut String, nc: &mut u32, nd: &mut u32| {
            let (ra, rb) = (s.p("ra"), s.p("rb"));
            rm(&ra);
            rm(&rb);
            cprp(&rr, &ra);
            cprp(&rr, &rb);
            let a = rep(&s.g.next("rr"), ps(&ra).as_bytes(), b"X");
            let ta = s.g.next("gtree");
            let (h, cf, now) = (ps(&rb.join("home")), ps(&rb.join("conf")), (B0 + 5000).to_string());
            let mut e: Vec<(&str, &str)> = env.to_vec();
            e.extend([("HOME", h.as_str()), ("AGENTKIT_CONFIG", cf.as_str()), ("KIT_RS", rrws.as_str()), ("KIT_RS_NOW", now.as_str()), ("PATH", rpath.as_str())]);
            let o = s.k(&rb.join("w"), &e, args);
            let b = rep(&o.dot_rc(), ps(&rb).as_bytes(), b"X");
            let tb = s.gtree(&rb);
            *nc += 1;
            if trim(&a) == trim(&b) && trim(&ta) == trim(&tb) {
                return;
            }
            if pinned {
                println!("  not compared (this machine pins /etc/herdr/decision-sign.pub: kit-rs verifies with that key, the gold has none): kit {}", args.join(" "));
                return;
            }
            *nd += 1;
            *why += &format!("\n  differs: kit {}\n    bash:   {}\n    kit-rs: {}", args.join(" "), lossy(trim(&a)).replace('\n', "⏎"), lossy(trim(&b)).replace('\n', "⏎"));
            if trim(&ta) != trim(&tb) {
                *why += &format!("\n    files: bash {} / kit-rs {}", lossy(trim(&ta)).replace('\n', "⏎"), lossy(trim(&tb)).replace('\n', "⏎"));
            }
        };
        let pin = Path::new("/etc/herdr/decision-sign.pub").is_file();
        let ct = rr.join("conf/compact.tsv");
        wr(&ct, format!("t7\tsent\t{}\nold\tdone\t{}\n\nshort\tx\nm-test/t5\tqueued\t{}\nedge\tdone\t{}\r\nlast\tqueued\t{}", B0 + 4000, B0 + 1000, B0 + 3300, B0 + 3200, B0 + 4900));
        for a in ["t7 queued", "m-test/t5 clear", "new done", "t9 clear", "t7 sent extra", "t7", "t7 bogus", "a\"b done", "a\\b done", "5 done"] {
            let mut v = vec!["compact"];
            v.extend(words(a));
            cmpr(s, &[], &v, false, &mut why, &mut nc, &mut nd);
        }
        for a in ["", "a b", "a\tb"] {
            cmpr(s, &[], &["compact", a, "done"], false, &mut why, &mut nc, &mut nd);
        }
        rm(&ct);
        cmpr(s, &[], &["compact", "t7", "queued"], false, &mut why, &mut nc, &mut nd);
        rm(&rr.join("conf"));
        cmpr(s, &[], &["compact", "t7", "done"], false, &mut why, &mut nc, &mut nd);
        md(&rr.join("conf/ctx"));
        md(&ct);
        let rr_dir = s.r(&rr.join("w"), &[("AGENTKIT_CONFIG", &ps(&rr.join("conf")))], &["compact", "t7", "done"], How::Both).rc;
        let _ = std::fs::remove_dir(&ct);
        for (e, a) in [
            (&[][..], &["ci-template"][..]),
            (&[], &["ci-template", "", "x"]),
            (&[], &["ci-template", "out/sub/ci.yaml"]),
            (&[("QUIET", "1")], &["ci-template", "ci.yaml"]),
            (&[], &["ci-template", "-x"]),
        ] {
            cmpr(s, e, a, false, &mut why, &mut nc, &mut nd);
        }
        wr(&rr.join("w/there.yaml"), "");
        cmpr(s, &[], &["ci-template", "there.yaml"], false, &mut why, &mut nc, &mut nd);
        rm(&rr.join("w/there.yaml"));
        for (e, a) in [
            (&[][..], &["place"][..]),
            (&[], &["place", "--json"]),
            (&[], &["place", "x", "--json", "y"]),
            (&[("QUIET", "1")], &["place", "ag"]),
            (&[], &["usage"]),
            (&[], &["usage", "--json"]),
            (&[], &["usage", "--json", "x"]),
            (&[], &["usage", "x"]),
        ] {
            cmpr(s, e, a, false, &mut why, &mut nc, &mut nd);
        }
        wr(&rr.join("conf/ctx/claude-usage.json"), "{\"five_hour\": 12}\nsecond line\n");
        cmpr(s, &[], &["usage"], false, &mut why, &mut nc, &mut nd);
        let csd = rr.join("home/.codex/sessions/2026/12/10");
        md(&csd);
        md(&rr.join("home/.codex/sessions/2026/11/01"));
        let rl = "{\"type\":\"event_msg\",\"payload\":{\"info\":null,\"rate_limits\":{\"primary\":{\"used_percent\":12.5,\"window_minutes\":300,\"resets_at\":1796703600},\"secondary\":{\"used_percent\":3.49,\"window_minutes\":10080,\"resets_at\":1797000000}}}}";
        let rn = csd.join("rollout-new.jsonl");
        wr(&rn, format!("{rl}\n{{\"rate_limits\":{{\"primary\":{{\"used_percent\":99}}}},\"used_percent\":1}}\n{{\"type\":\"x\"}}\n"));
        wr(&csd.join("rollout-old.jsonl"), "{\"rate_limits\":{\"primary\":{\"used_percent\":50.0}},\"x\":\"used_percent\"}\n");
        mtime_ago(&csd.join("rollout-old.jsonl"), 7200);
        let gone = rr.join("home/.codex/sessions/2026/11/01/rollout-gone.jsonl");
        wr(&gone, format!("{rl}\n"));
        mtime_ago(&gone, 10 * 86400);
        cmpr(s, &[], &["usage"], false, &mut why, &mut nc, &mut nd);
        wr(&rn, format!("{rl}\n{{\"rate_limits\":{{\"primary\":{{\"window_minutes\":5,\"used_percent\":.}},\"secondary\":{{\"used_percent\":\"7\"}}}},\"used_percent\":0}}\n"));
        cmpr(s, &[], &["usage"], false, &mut why, &mut nc, &mut nd);
        let ys = "y".repeat(1100000);
        wr(&rn, format!("{rl}\n{ys}\n"));
        cmpr(s, &[], &["usage"], false, &mut why, &mut nc, &mut nd);
        wr(&rn, format!("{ys}{rl}\n"));
        cmpr(s, &[], &["usage"], false, &mut why, &mut nc, &mut nd);
        md(&rr.join("home/.omp"));
        let ou = rr.join("conf/ctx/omp-usage.json");
        wr(&ou, "{\"anthropic\": {\"at\": 1, \"windows\": []}}\n");
        cmpr(s, &[], &["usage"], false, &mut why, &mut nc, &mut nd);
        mtime_ago(&ou, 900);
        let romp = s.r(&rr.join("w"), &[("HOME", &ps(&rr.join("home"))), ("AGENTKIT_CONFIG", &ps(&rr.join("conf"))), ("PATH", &nox)], &["usage"], How::Both);
        // (asked again in the background: no omp here)
        for _ in 0..40 {
            let fresh = std::fs::metadata(&ou).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|d| d.as_secs() <= 300);
            if fresh && !rr.join("conf/ctx/omp-usage.lock").is_dir() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        let romp2 = rd(&ou);
        rm(&rr.join("home/.omp"));
        rm(&ou);
        if which("openssl").is_some() {
            let rk = s.p("rk.pem");
            let _ = Command::new("openssl").args(["ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", &ps(&rk)]).stderr(Stdio::null()).status();
            let der = pipe("openssl", &["ec", "-in", &ps(&rk), "-pubout", "-outform", "DER"], b"");
            let rpub = lossy(&pipe("openssl", &["base64", "-A"], &der[der.len().saturating_sub(65)..]));
            let k2 = pipe("openssl", &["ecparam", "-name", "prime256v1", "-genkey", "-noout"], b"");
            let der2 = pipe("openssl", &["ec", "-pubout", "-outform", "DER"], &k2);
            let other = lossy(&pipe("openssl", &["base64", "-A"], &der2[der2.len().saturating_sub(65)..]));
            // (new keys each run: as @PUB@, @OTHER@ in the gold)
            s.g.set("PUB", &rpub);
            s.g.set("OTHER", &other);
            let rsg = |f: [&str; 6]| -> String {
                let m = format!("herdr-decision-v1\n{}", f.join("\n"));
                let sig = pipe("openssl", &["dgst", "-sha256", "-sign", &ps(&rk)], m.as_bytes());
                lossy(&pipe("openssl", &["base64", "-A"], &sig))
            };
            let dl = rr.join("conf/decisions.log");
            let (t1, t2, t3) = ((B0 + 100).to_string(), (B0 + 200).to_string(), (B0 + 300).to_string());
            let sg = [rsg(["s1", "-", "要你同意：買 100 股", "買", &t1, "mac1"]), rsg(["s2", "12", "換金鑰 \"引號\" \\ 反斜線", "好", &t2, "mac1"]), rsg(["s3", "-", "改過的", "買", &t3, "mac1"])];
            wr(
                &dl,
                format!(
                    "{t1}\ts1\t要你同意：買 100 股\t買\tmac1\tt7\t\t-\t{}\tterminal\t\n{t2}\ts2\t換金鑰 \"引號\" \\ 反斜線\t好\tmac1\t\t\t12\t{}\tterminal\t\n{t3}\ts3\t改過的\t不買\tmac1\t\t\t-\t{}\tterminal\t\n{}\ts4\t沒簽的\t下\tphone\t\t\t-\t\n{}\tq1\t沒要簽\t好\tbox\tt7\tdev\t\t\tdesktop\t\n\ts5\t沒時間\t好\tbox\t\t\t-\tAAAA\nshort\tline\n{}\ts6\t壞簽章\t好\tmac1\t\t\t-\tAAAA\r\n",
                    sg[0],
                    sg[1],
                    sg[2],
                    B0 - 90000,
                    B0 + 400,
                    B0 + 4990
                ),
            );
            wr(&rr.join("w/two.pub"), format!("{other}\r\n\n {rpub}\n"));
            // (signed again each run: @SIGn@ in the gold)
            for (i, g) in sg.iter().enumerate() {
                s.g.set(&format!("SIG{}", i + 1), g);
            }
            let o = s.r(&rr.join("w"), &[("HOME", &ps(&rr.join("home"))), ("AGENTKIT_CONFIG", &ps(&rr.join("conf"))), ("KIT_RS_NOW", &(B0 + 5000).to_string()), ("PATH", &nox)], &["decisions", "verify", "--pub", &rpub, "--json"], How::Out);
            // ^{"pinned": false, "checked": 5, "ok": 2, "bad": [{"id": "s3", .*"why": "bad"}, {"id": "s4", .*"why": "missing"}, {"id": "s6", .*"why": "bad"}]}$ on a line
            let okv = o.s().lines().any(|l| {
                let Some(r) = l.strip_prefix("{\"pinned\": false, \"checked\": 5, \"ok\": 2, \"bad\": [{\"id\": \"s3\", ") else { return false };
                let Some(i) = r.find("\"why\": \"bad\"}, {\"id\": \"s4\", ") else { return false };
                let r = &r[i..];
                let Some(j) = r.find("\"why\": \"missing\"}, {\"id\": \"s6\", ") else { return false };
                r[j..].ends_with("\"why\": \"bad\"}]}")
            });
            t.check("kit-rs decisions verify (openssl): two good, one changed, made-up and unsigned ones bad or missing", okv, &[&o.s()]);
            let p1 = format!("--pub {rpub}");
            let p2 = format!("--pub {rpub} --json");
            let p5 = format!("--pub {other} --json");
            for a in [p1.as_str(), &p2, "--json --pub @two.pub", "--pub @two.pub", &p5, "--pub @nope.pub --json", "--pub abc --json", "--pub", "--pub --json", "--frob", "--json --frob"] {
                let mut v = vec!["decisions", "verify"];
                v.extend(words(a));
                cmpr(s, &[], &v, false, &mut why, &mut nc, &mut nd);
            }
            let both = format!("{rpub} {other}");
            cmpr(s, &[], &["decisions"], false, &mut why, &mut nc, &mut nd);
            cmpr(s, &[], &["decisions", "--json"], false, &mut why, &mut nc, &mut nd);
            cmpr(s, &[], &["decisions", "verify", "--pub", " ", "--json"], pin, &mut why, &mut nc, &mut nd);
            cmpr(s, &[], &["decisions", "verify", "--pub", &both], false, &mut why, &mut nc, &mut nd);
            cmpr(s, &[], &["decisions", "verify", "--pub", ""], pin, &mut why, &mut nc, &mut nd); // ($(printf '\n\n'): empty)
            cmpr(s, &[], &["decisions", "verify", "--json"], pin, &mut why, &mut nc, &mut nd);
            wr(&rr.join("home/.config/herdr-app/sign/pub.txt"), format!("{rpub}\n"));
            cmpr(s, &[], &["decisions", "verify"], pin, &mut why, &mut nc, &mut nd);
            cmpr(s, &[], &["decisions", "verify", "--json"], pin, &mut why, &mut nc, &mut nd);
            rm(&rr.join("home/.config/herdr-app"));
            let keep = rd(&dl);
            rm(&dl);
            cmpr(s, &[], &["decisions", "verify", "--pub", &rpub], false, &mut why, &mut nc, &mut nd);
            wr(&dl, keep.split_inclusive(|&x| x == b'\n').next().unwrap_or(b""));
            cmpr(s, &[], &["decisions", "verify", "--pub", &rpub, "--json"], false, &mut why, &mut nc, &mut nd);
            let a = s.r(&tdir, &[("PATH", "/nowhere"), ("AGENTKIT_CONFIG", &ps(&rr.join("conf")))], &["decisions", "verify", "--pub", &rpub, "--json"], How::Both);
            let ok = s.g.eq("rr", &a.dot_rc());
            let w = s.g.take();
            t.check("kit-rs decisions verify with nothing to verify with: bash's no-verifier, byte for byte", ok && has(&a.o, "no-verifier"), &[&a.s(), &w]);
            // (bash's $(( )): octal, wrapped past 64 bits; kit-rs's)
            add(&dl, "0123\ts8\t八進位\t好\tmac1\t\t\t-\tAAAA\n12345678901234567890123\ts9\t太長\t好\tmac1\t\t\t-\t\n00\ts10\t零\t好\tmac1\t\t\t-\tAAAA\n");
            cmpr(s, &[], &["decisions", "verify", "--pub", &rpub], false, &mut why, &mut nc, &mut nd);
            cmpr(s, &[], &["decisions", "verify", "--pub", &rpub, "--json"], false, &mut why, &mut nc, &mut nd);
            add(&dl, format!("0{}\ts7\t零開頭\t好\tmac1\t\t\t-\tAAAA\n", B0 + 1));
            cmpr(s, &[], &["decisions", "verify", "--pub", &rpub], false, &mut why, &mut nc, &mut nd);
        }
        t.check(&format!("kit compact, ci-template, usage, place, decisions verify: kit-rs the same out, err, exit code and files as bash ({nc} compared, {nd} differ)"), nd == 0 && nc >= 30, &[&why]);
        let rlog = rds(&rrl);
        let nrun = rlog.lines().count();
        t.check(&format!("kit-rs did them all itself ({nrun} runs, none given back)"), nrun >= 30 && !rlog.lines().any(|l| l.starts_with("3 ")), &[&rlog]);
        let ro = lossy(&romp.dot_rc());
        t.check(
            "kit compact: compact.tsv a folder: said, exit 1; kit usage: omp's numbers 15 minutes old printed, asked again in the background (no answer: kept)",
            rr_dir == 1 && romp.rc == 0 && ro.contains("\"omp\": {\"anthropic\": {\"at\": 1, \"windows\": []}}}") && has(&romp2, "\"at\": 1"),
            &[&format!("compact on a folder: {rr_dir}"), &ro, &lossy(&romp2)],
        );

        // ---------- the switch in unix/kit: kit-rs of this commit only; KIT_RS=off; KIT_RS_CHECK (kit tab list: still bash's too) ----------
        let swc = s.p("swconf");
        md(&swc.join("tabs/t2"));
        wr(&swc.join("machine.yaml"), "");
        wr(&swc.join("tabs/t2/tab.tsv"), "tool\tclaude\nagent\tdev\npid\t0\n");
        let sws = ps(&swc);
        let (one_log, one_err) = (s.p("one.log"), s.p("one.err"));
        let a = kf(s, &tdir, &[("AGENTKIT_CONFIG", &sws), ("KIT_RS_CHECK", "1"), ("KIT_RS_CHECK_LOG", &ps(&one_log))], &["tab", "list", "--json"], &one_err);
        t.check(
            "KIT_RS_CHECK=1: both ran, the same, said in the log",
            !trim(&a.o).is_empty() && rds(&one_log).lines().any(|l| l.starts_with("same\tkit tab list --json")) && rd(&one_err).is_empty(),
            &[&a.s(), &rds(&one_log), &rds(&one_err)],
        );
        let oldrs = s.p("oldrs");
        exe(&oldrs, "#!/bin/sh\n[ \"$1\" = --commit ] && { echo 0000000; exit 0; }\necho \"{\\\"tasks\\\": [\\\"wrong\\\"]}\"\n");
        let a = s.kh(&tdir, &[("AGENTKIT_CONFIG", &sws), ("KIT_RS", &ps(&oldrs))], &["tab", "list", "--json"], How::Out, None);
        let b = s.kh(&tdir, &[("AGENTKIT_CONFIG", &sws), ("KIT_RS", "off")], &["tab", "list", "--json"], How::Out, None);
        t.check("a kit-rs of another commit: not used (bash)", trim(&a.o) == trim(&b.o) && !has(&a.o, "wrong"), &[&a.s(), &b.s()]);
        let badrs = s.p("badrs");
        exe(&badrs, format!("#!/bin/sh\n[ \"$1\" = --commit ] && {{ echo {rev}; exit 0; }}\necho \"{{\\\"tasks\\\": [\\\"wrong\\\"]}}\"\n"));
        let (bad_log, bad_err) = (s.p("bad.log"), s.p("bad.err"));
        let a = kf(s, &tdir, &[("AGENTKIT_CONFIG", &sws), ("KIT_RS", &ps(&badrs)), ("KIT_RS_CHECK", "1"), ("KIT_RS_CHECK_LOG", &ps(&bad_log))], &["tab", "list", "--json"], &bad_err);
        t.check(
            "KIT_RS_CHECK=1: a difference said on stderr and in the log; bash's printed",
            trim(&a.o) == trim(&b.o) && rds(&bad_err).contains("not the same as bash") && rds(&bad_log).lines().any(|l| l.starts_with("DIFF")),
            &[&a.s(), &rds(&bad_err), &rds(&bad_log)],
        );
        // kit task, kit pending: kit-rs's only (#291, their bash went): none of this commit (another one, KIT_RS=off), or one that says 3
        let rs3 = s.p("rs3");
        exe(&rs3, format!("#!/bin/sh\n[ \"$1\" = --commit ] && {{ echo {rev}; exit 0; }}\nexit 3\n"));
        let x = lossy(&s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", &ps(&oldrs))], &["task", "list"]).dot_rc());
        let y = lossy(&s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", "off")], &["pending"]).dot_rc());
        let z = lossy(&s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", "off"), ("KIT_TAB", "t2")], &["task", "stopcheck"]).dot_rc());
        let j = lossy(&s.kh(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", "off")], &["pending", "--json"], How::Out, None).dot_rc());
        let w = lossy(&s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", &ps(&rs3)), ("KIT_TAB", "t2")], &["task", "say", "1", "x"]).dot_rc());
        let nors = "kit: 這台沒有新版 kit（kit-rs），先跑 kit self-update；還是不行就找 kit 的負責格\n.1";
        t.check(
            "kit task, kit pending with no kit-rs of this commit: kit self-update said, exit 1 (--json: the error as JSON too); kit-rs said 3: said so",
            x == nors
                && y == x
                && z == x
                && j == "{\"error\": {\"code\": \"no-kit-rs\", \"message\": \"這台沒有新版 kit（kit-rs），先跑 kit self-update；還是不行就找 kit 的負責格\"}}\n.1"
                && w == "kit: kit-rs 沒做 kit task say（它退回給 bash，bash 版已經拿掉了）：先跑 kit self-update；還是不行就找 kit 的負責格\n.1",
            &[&x, &y, &z, &j, &w],
        );
        // (#357) the ones whose bash went after: the same words, nothing written; the status line says it (exit 0)
        let g0 = s.gtree(&c);
        let mut nw = String::new();
        for a in [
            "event on x done",
            "subagent-hook",
            "channel set zz --agent dev",
            "channel join ops --agent dev",
            "channel leave ops --agent dev",
            "channel reply ops 1 x",
            "channel say ops x",
            "channel list",
            "channel show ops",
            "channel",
            "agents",
            "agents --open",
            "agent dev add rule x",
            "agent dev delete",
            "describe --todo",
            "describe rule x y",
            "new rule x",
            "tools",
            "approve x y",
            "export-self x",
            "install-tool node",
            "diff x --from y",
            "update x --from y",
            "collect x",
            "uninstall",
        ] {
            let w = lossy(&s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", "off"), ("KIT_TAB", "t2")], &words(a)).dot_rc());
            if w != x {
                nw += &format!(" [{a}: {w}]");
            }
        }
        let w = lossy(&s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", "off")], &["statusline"]).dot_rc());
        let g1 = s.gtree(&c);
        t.check(
            &format!("kit event, subagent-hook, kit channel with no kit-rs: kit self-update said, exit 1, nothing written; statusline: said in the line{nw}"),
            nw.is_empty() && g1 == g0 && w == "kit：這台沒有新版 kit（kit-rs），先跑 kit self-update\n.0",
            &[&w],
        );
        // the words kit channel does not take: kit-rs says them itself (bash's before)
        let mut nw = String::new();
        for (a, m) in [
            ("channel reply --json", "用法：kit channel list"),
            ("channel reply ops 1 --json", "用法：kit channel list"),
            ("channel reply ops 1 x --frob --json", "用法：kit channel list"),
            ("channel reply Bad 1 x --json", "頻道名稱只能有小寫英文字母、數字、-：Bad"),
            ("channel frob --json", "用法：kit channel list"),
            ("channel list x --json", "用法：kit channel list"),
            ("channel list --json --agent .x", "agent 只能是 agent 名稱、格子或 機器/格子：.x"),
            ("channel show --json", "用法：kit channel list"),
            ("channel show a b --json", "用法：kit channel list"),
            ("channel show Bad --json", "頻道名稱只能有小寫英文字母、數字、-：Bad"),
            ("channel show ops --json --limit x", "--limit 只能是數字：x"),
            ("channel show ops --json --limit 1234567", "--limit 太大：1234567"),
        ] {
            let w = s.kh(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_TAB", "t2")], &words(a), How::Out, None);
            let x = lossy(&w.dot_rc());
            if !(x.starts_with(&format!("{{\"error\": {{\"code\": \"usage\", \"message\": \"{m}")) && x.ends_with(".1")) {
                nw += &format!(" [{a}: {x}]");
            }
        }
        let w = s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_TAB", "t2")], &["channel", "reply", "ops", "1", "  "]);
        let x = lossy(&w.dot_rc());
        if !(x.starts_with("kit: 用法：kit channel list") && x.ends_with(".1")) {
            nw += &format!(" [blank: {x}]");
        }
        let g1 = s.gtree(&c);
        t.check(&format!("kit channel by kit-rs: words it does not take: usage (JSON too), exit 1, nothing written{nw}"), nw.is_empty() && g1 == g0, &[&lossy(&g0), &lossy(&g1)]);
        // kit task check-commit (git's commit-msg hook): kit-rs not there or broken (it dies): a warning, the commit let through, kept in
        // unchecked-commits.tsv with its tab; kit-rs back: kit task stopcheck checks this tab's, another tab's left, one added meanwhile kept
        let ur = s.p("ucrepo");
        let urs = ps(&ur);
        let _ = Command::new("git").args(["init", "-q", &urs]).status();
        let rscrash = s.p("rscrash");
        exe(&rscrash, format!("#!/bin/sh\n[ \"$1\" = --commit ] && {{ echo {rev}; exit 0; }}\nexit 139\n"));
        wr(&s.p("cm-none"), "no card here\n");
        wr(&s.p("cm-one"), "has a card\n\nTask: 1\n");
        wr(&s.p("cm-other"), "other tab\n");
        let (cmn, cmo, cmx) = (ps(&s.p("cm-none")), ps(&s.p("cm-one")), ps(&s.p("cm-other")));
        let cc = lossy(&s.k(&ur, &[("AGENTKIT_CONFIG", &cs), ("KIT_TAB", "t3"), ("KIT_RS", "off")], &["task", "check-commit", &cmn]).dot_rc());
        let cx = lossy(&s.k(&ur, &[("AGENTKIT_CONFIG", &cs), ("KIT_TAB", "t3"), ("KIT_RS", &ps(&rscrash))], &["task", "check-commit", &cmo]).dot_rc());
        s.k(&ur, &[("AGENTKIT_CONFIG", &cs), ("KIT_TAB", "t2"), ("KIT_RS", "off")], &["task", "check-commit", &cmx]);
        let cr = s.k(&ur, &[("AGENTKIT_CONFIG", &cs)], &["task", "check-commit", &cmn]).rc;
        let uc = c.join("unchecked-commits.tsv");
        let ucut: Vec<String> = rds(&uc).lines().map(|l| l.split_once('\t').map(|x| x.1).unwrap_or("").to_string()).collect();
        let want = format!("{urs}\tno card here\t沒有這一版的 kit-rs\tt3\n{urs}\thas a card\tkit-rs 壞了（結束碼 139）\tt3\n{urs}\tother tab\t沒有這一版的 kit-rs\tt2");
        t.check(
            "kit task check-commit with no kit-rs, or one that dies: warned, let through (exit 0), kept in unchecked-commits.tsv with its tab; with kit-rs: no card refused",
            cc == "kit: 這台的新版 kit 不在（kit-rs 沒有或壞了），這次沒檢查任務；跑 kit self-update\n.0" && cx == cc && cr == 1 && ucut.join("\n") == want,
            &[&cc, &cx, &cr.to_string(), &ucut.join("\n")],
        );
        for f in [&cmn, &cmo, &cmx] {
            let _ = Command::new("git").args(["-C", &urs, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-F", f]).status();
        }
        // (t9's hook, while t3 checks)
        let rsadd = s.p("rsadd");
        exe(
            &rsadd,
            format!(
                "#!/bin/sh\nif [ \"$1 $2\" = \"task check-commit\" ] && [ ! -e \"{a}.done\" ]; then : > \"{a}.done\"; printf \"%s\\t%s\\tlate one\\tx\\tt9\\n\" \"$(date +%s)\" \"{u}\" >> \"{f}\"; fi\nexec \"{r}\" \"$@\"\n",
                a = ps(&rsadd),
                u = urs,
                f = ps(&uc),
                r = rss
            ),
        );
        let us = s.k(&ur, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", &ps(&rsadd)), ("KIT_TAB", "t3")], &["task", "stopcheck"]);
        let u = us.s();
        let mut left: Vec<String> = rds(&uc)
            .lines()
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                format!("{}\t{}", f.get(2).unwrap_or(&""), f.get(4).unwrap_or(&""))
            })
            .collect();
        left.sort();
        let line_ok = u.lines().any(|l| l.strip_prefix("ucrepo ").is_some_and(|r| r.len() > 7 && r.as_bytes()[..7].iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)) && r[7..].starts_with("「no card here」：")));
        t.check(
            "kit-rs back: kit task stopcheck checks this tab's commits let through (the one with no card said); another tab's left, one added meanwhile kept",
            u.contains("kit-rs 不在時放行的 commit，補查任務沒過：") && line_ok && !u.contains("has a card") && !u.contains("other tab") && s.p("rsadd.done").exists() && left.join("\n") == "late one\tt9\nother tab\tt2",
            &[&u, &left.join("\n")],
        );
        rm(&uc);

        // ---------- unix/kit hands the reads to kit-rs before it reads the rest of itself (#291); the cards elsewhere: kit-rs forwards them ----------
        let rswl = s.p("rsw.log");
        let rsw = s.p("rsw");
        exe(&rsw, format!("#!/bin/sh\n[ \"$1\" = --commit ] || echo \"${{KIT_RS_SH:+early}} $*\" >> \"{l}\"\n\"{rss}\" \"$@\"; s=$?\n[ \"$1\" = --commit ] || echo \"exit $s\" >> \"{l}\"\nexit $s\n", l = ps(&rswl)));
        let rsws = ps(&rsw);
        let now4 = (B0 + 4000).to_string();
        let mut er = 0;
        let mut why = String::new();
        for a in ["task list --json", "task list", "task show 1 --json", "pending --json", "pending", "task stopcheck --json", "office mine --json", "office mine", "channel list --json"] {
            wr(&rswl, "");
            let v = words(a);
            let x = s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", &rsws), ("KIT_TAB", "t2"), ("KIT_RS_NOW", &now4), ("PATH", &fxp)], &v).dot_rc();
            // (kit task, kit pending, kit channel: kit-rs's only; bash's bytes: rs-gold.txt, the gold above; office mine: bash's, gold)
            let y = if a.starts_with("office") { s.g.next("early") } else { s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_TAB", "t2"), ("KIT_RS_NOW", &now4), ("PATH", &fxp)], &v).dot_rc() };
            let l = rds(&rswl);
            if !(trim(&x) == trim(&y) && l.trim_end_matches('\n') == format!("early {a}\nexit 0")) {
                er += 1;
                why += &format!("\n  not early or not the same: kit {a}: {l}\n    bash:   {}\n    kit-rs: {}", lossy(trim(&y)).replace('\n', "⏎"), lossy(trim(&x)).replace('\n', "⏎"));
            }
        }
        rm(&c.join("patrol.beat"));
        rm(&c.join("down.tsv"));
        t.check("unix/kit: task list, show, stopcheck --json, pending (--json), office mine: kit-rs first, once, the same bytes as bash (task, pending: as kit-rs through unix/kit)", er == 0, &[&why]);
        // the rest of kit pending, kit ls and list's words it does not take: kit-rs's at once too (#357); tasks=: pending's writes are
        // kit-rs's there, nothing written here; kit's own (KIT_TASKS_HERE: kit_pending_ask) here
        let ew = |s: &mut S, a: &[&str]| -> Vec<u8> {
            wr(&rswl, "");
            s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS", &rsws), ("KIT_TAB", "t2"), ("PATH", &fxp)], a).dot_rc()
        };
        let mut er = 0;
        let mut why = String::new();
        let g0 = s.gtree(&c.join("notes/pending"));
        for (a, want) in [
            ("pending list", ".0"),
            ("pending --lines", ".0"),
            ("pending frob", ".1"),
            ("pending done nosuch", "."),
            ("pending notify nosuch", "."),
            ("pending answer nosuch x", "."),
            ("pending undo nosuch", "."),
            ("pending sign-message nosuch", "."),
            ("ls", "."),
            ("ls --json", "."),
            ("list frob", "用法：kit list"),
            ("ls --json --frob", "用法：kit list --json"),
        ] {
            let x = lossy(&ew(s, &words(a)));
            let l = first_line(&rswl);
            let w = match a.strip_prefix("ls") {
                Some(r) => format!("list{r}"),
                None => a.to_string(),
            };
            if l != format!("early {w}") {
                er += 1;
                why += &format!("\n  not handed at once: kit {a}: {l}");
            }
            if !x.contains(want) {
                er += 1;
                why += &format!("\n  kit {a}: {x}");
            }
        }
        if ew(s, &["ls"]) != ew(s, &["list"]) || ew(s, &["ls", "--json"]) != ew(s, &["list", "--json"]) {
            er += 1;
            why += "\n  kit ls: not kit list's";
        }
        let okeep = rd(&c.join("office.conf"));
        add(&c.join("office.conf"), "tasks=far1\n");
        for a in ["pending add --no-task t --keep --id far9 要你看：x", "pending done nosuch", "pending notify nosuch", "pending answer nosuch x", "pending undo nosuch", "pending sign-message nosuch"] {
            ew(s, &words(a));
            let l = rds(&rswl);
            if !(l.lines().next() == Some(&format!("early {a}")) && !l.lines().any(|x| x.starts_with("exit 3"))) {
                er += 1;
                why += &format!("\n  tasks=: not kit-rs's at once: kit {a}: {l}");
            }
        }
        if s.gtree(&c.join("notes/pending")) != g0 {
            er += 1;
            why += "\n  tasks=: written here";
        }
        s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_TAB", "t2"), ("KIT_TASKS_HERE", "1"), ("PATH", &fxp)], &["pending", "add", "--no-task", "t", "--keep", "--id", "own9", "要你看：x"]);
        if !c.join("notes/pending/own9").is_file() {
            er += 1;
            why += "\n  kit's own question not here";
        }
        rm(&c.join("notes/pending/own9"));
        wr(&c.join("office.conf"), &okeep);
        let g1 = s.gtree(&c.join("notes/pending"));
        t.check(
            "unix/kit: pending list, --lines, done, notify, answer, undo, sign-message and odd words, ls, list's odd words: kit-rs at once; with tasks= too (forwarded, nothing written here), kit's own question stays here",
            er == 0 && g1 == g0,
            &[&why],
        );
        add(&c.join("office.conf"), "tasks=far1\n");
        let mut er = 0;
        let mut why = String::new();
        for a in ["task list --json", "task show 1 --json", "pending --json", "pending", "task stopcheck --json", "office mine --json", "channel list", "TASK_ON task list --json", "--on task list --json"] {
            wr(&rswl, "");
            let mut v = words(a);
            let mut e = "";
            if v[0] == "TASK_ON" {
                e = "far2";
                v.remove(0);
            } else if v[0] == "--on" {
                v.remove(0);
                v.extend(["--on", "far2"]);
            }
            if !e.is_empty() {
                wr(&c.join("office.conf"), &okeep);
            }
            let x = s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("TASK_ON", e), ("KIT_RS", &rsws), ("KIT_TAB", "t2"), ("PATH", &fxp)], &v).dot_rc();
            let y = if matches!(v[0], "task" | "pending" | "channel") { s.k(&tdir, &[("AGENTKIT_CONFIG", &cs), ("TASK_ON", e), ("KIT_TAB", "t2"), ("PATH", &fxp)], &v).dot_rc() } else { s.g.next("early") };
            if !e.is_empty() {
                add(&c.join("office.conf"), "tasks=far1\n");
            }
            let l = rds(&rswl);
            let ls: Vec<&str> = l.lines().collect();
            if !(trim(&x) == trim(&y) && ls.first().is_some_and(|f| f.starts_with("early ")) && ls.get(1) != Some(&"exit 3")) {
                er += 1;
                why += &format!("\n  kit-rs said 3, or not as bash: kit {a}: {l}\n  bash:   {}\n  kit-rs: {}", lossy(trim(&y)), lossy(trim(&x)));
            }
        }
        wr(&c.join("office.conf"), &okeep);
        t.check("the cards on another machine (tasks=, TASK_ON, --on): kit-rs forwards them itself (task_far), the same bytes as bash (task, pending: as kit-rs through unix/kit)", er == 0, &[&why]);

        // ---------- kit check (rs/src/check.rs, #291): its problems in bash's words and order, on stderr; check_dirs (push, new, collect) too ----------
        let (ck, ck2, cc) = (s.p("ck"), s.p("ck2"), s.p("ckconf"));
        for d in ["rules", "skills/Bad_Name", "skills/nofm", "skills/ok", "agents", "mcp", "plugins/P_x/.claude-plugin", "sub/inner/.git", "s/__pycache__"] {
            md(&ck.join(d));
        }
        md(&ck2.join("rules"));
        md(&cc);
        wr(&ck.join("rules/empty.md"), "");
        for f in ["Up", "A-b", "Ab", "dup"] {
            wr(&ck.join(format!("rules/{f}.md")), "x\n");
        }
        wr(&ck2.join("rules/dup.md"), "y\n");
        wr(&ck.join("rules/web.md"), "see https://Evil.example/a) and git@gh.example:x and ssh://ok.example/y\nThe SeCrEtWord here\n");
        wr(&ck.join("skills/Bad_Name/SKILL.md"), "---\nname: other\n---\nbody\n");
        wr(&ck.join("skills/nofm/SKILL.md"), "no header\n");
        wr(&ck.join("skills/ok/SKILL.md"), "---\r\nname: ok\r\ndescription: |\r\n  two\r\n  lines\r\n---\r\n");
        wr(&ck.join("agents/a1.md"), "---\nname: a1\ndescription: d\nrules: [nope, dup]\nskills: [ok, gone]\nmcp: [s]\n---\n");
        wr(&ck.join("agents/a2.md"), "---\nname: a2\ndescription: [unclosed\n---\n");
        wr(&ck.join("mcp/web.yaml"), "type: http\ncommand: x\n");
        wr(&ck.join("mcp/bad.yaml"), "type: foo\n");
        wr(&ck.join("mcp/s.yaml"), "args: [git+https://g.example/x, \"https://Pkg.example/simple\", github:a/b]\nurl: https://u:hunter2@ok.example/x\n");
        wr(&ck.join("mcp/broken.yaml"), "command: npx\nnot a yaml line\n");
        wr(&ck.join("plugins/P_x/.claude-plugin/plugin.json"), "{}\n");
        wr(&ck.join("kit.yaml"), "push: sideways\ncontent_hosts: [ok.example, OK2.example]\nallowed_hosts: [pkg.example]\nrequired:\n  rules: [dup, missing]\nrecommended:\n  skills: [ok, nah]\ninclude: [elsewhere]\nauthor_domains: [corp.example]\n");
        wr(&ck.join("logo.bin"), b"\0\x01\x02");
        wr(&ck.join("s/__pycache__/x.pyc"), b"\0\x01");
        symlink("/etc/hosts", &ck.join("link.md"));
        wr(&ck.join(".gitmodules"), "[submodule]\n");
        wr(&ck.join("secretword-notes.md"), "x\n");
        wr(&ck2.join("kit.yaml"), "name: ck2\ncontent_hosts: [more.example]\n");
        wr(&cc.join("machine.yaml"), format!("sources:\n  - {}\n  - {}\n", ps(&ck), ps(&ck2)));
        wr(&cc.join("private-words.txt"), "# words\n  SecretWord  \n\nhunter2 # pw\n");
        // (the zone written: the gold's commit the same on a +0000 machine; its commits fixed: the same each run, bash's words kept as gold)
        let g = |a: &[&str]| {
            let _ = Command::new("git").arg("-C").arg(&ck).args(a).env("GIT_AUTHOR_DATE", "@1796700000 +0800").env("GIT_COMMITTER_DATE", "@1796700000 +0800").status();
        };
        g(&["init", "-q"]);
        g(&["add", "-A"]);
        g(&["-c", "user.name=b", "-c", "user.email=b@CORP.example", "commit", "-qm", "x"]);
        g(&["-c", "user.name=a", "-c", "user.email=me@Home.example", "commit", "-q", "--allow-empty", "-m", "y"]);
        let ccs = ps(&cc);
        let ckerr = s.p("ck.err");
        // ckr W ARGS: kit check's stdout, ".CODE", then its stderr (2>"$T/ck.err"; cat)
        let ckr = |s: &mut S, cwd: &Path, w: &str, a: &[&str]| -> Vec<u8> {
            let mut v = vec!["check"];
            v.extend_from_slice(a);
            let o = kf(s, cwd, &[("AGENTKIT_CONFIG", &ccs), ("KIT_RS", w)], &v, &ckerr);
            let mut b = o.dot_rc();
            b.push(b'\n');
            b.extend(rd(&ckerr));
            b
        };
        // (kit check with no folder checks the one it runs in, T: what lib.sh's T held there, part a's two copies of the cards (pa, pb)
        // made when part a did not run; ctx.rs's fakes (its hc a binary, not lib.sh's script) out of T while it reads)
        for p in ["pa", "pb"] {
            if !s.p(p).exists() {
                cpr(&c, &s.p(p));
            }
        }
        let fk = s.p("fakes");
        let fk_away = s.t.with_file_name(format!("{}.fakes", s.t.file_name().unwrap().to_string_lossy()));
        let moved = fk.is_dir() && std::fs::rename(&fk, &fk_away).is_ok();
        let mut er = 0;
        let mut why = String::new();
        let (cks, ck2s, none) = (ps(&ck), ps(&ck2), ps(&s.p("none")));
        for a in [vec![cks.as_str()], vec!["--ci", &cks], vec![], vec!["--ci"], vec![ck2s.as_str()], vec![cks.as_str(), &ck2s, &none], vec!["-x"]] {
            wr(&rswl, "");
            let x = ckr(s, &tdir, &rsws, &a);
            let ok = s.g.eq("ckr", &x);
            if !(ok && first_line(&rswl).starts_with("early ")) {
                er += 1;
                why += &format!("\n  kit check {}: not the same, or not kit-rs's: {}{}", a.join(" "), rds(&rswl), s.g.take());
            }
        }
        if moved {
            let _ = std::fs::rename(&fk_away, &fk);
        }
        let x = ckr(s, &ck, &rss, &["--ci"]);
        let xok = s.g.eq("ckr", &x);
        why += &s.g.take();
        let z = s.k(&tdir, &[("AGENTKIT_CONFIG", &ps(&s.p("noconf")))], &["check"]);
        t.check(
            "kit check: kit-rs first, the same problems, words, order and exit as bash (names, front matter, MCP, kit.yaml, files, URLs, private words, --ci)",
            er == 0 && xok && lossy(&z.dot_rc()) == "kit: 還沒設定：先打  kit init <網址或資料夾>\n.1",
            &[&why, &z.s()],
        );
        let x = lossy(&ckr(s, &tdir, &rss, &[&cks]));
        let found = x.lines().any(|l| {
            l.strip_prefix("kit check：").is_some_and(|r| {
                let b = r.as_bytes();
                b.len() > 2 && (b'2'..=b'9').contains(&b[0]) && b[1].is_ascii_digit() && r[2..].starts_with(" 個問題")
            })
        });
        t.check("kit check: the problems there are all found", found, &[&x]);
        let ckl = s.p("ck.log");
        rm(&ckl);
        let x = s.k(&tdir, &[("AGENTKIT_CONFIG", &ccs), ("KIT_RS_CHECK", "1"), ("KIT_RS_CHECK_LOG", &ps(&ckl))], &["check", &cks]);
        t.check(
            "KIT_RS_CHECK=1: check_dirs both ways, the same, said in the log",
            rds(&ckl).lines().any(|l| l.starts_with(&format!("same\tkit check-dirs {cks}"))) && !x.s().contains("not the same"),
            &[&x.s(), &rds(&ckl)],
        );
        // what bash read its own way (#357): kit-rs's, each a problem (kit push stops), none given back: a name of two lines, a file and a
        // folder it cannot read (not as root), two names twice, a reference with a glob or regex character taken as it is
        let (od, od2) = (s.p("odd"), s.p("odd2"));
        for d in ["rules", "agents", "shut"] {
            md(&od.join(d));
        }
        md(&od2.join("rules"));
        for x in ["r1", "r2", "rab"] {
            wr(&od.join(format!("rules/{x}.md")), format!("{x}\n"));
            wr(&od2.join(format!("rules/{x}.md")), format!("{x}\n"));
        }
        rm(&od2.join("rules/rab.md"));
        wr(&od.join("a\nb.md"), "");
        wr(&od.join("closed.md"), "x\n");
        chmod(&od.join("closed.md"), 0);
        chmod(&od.join("shut"), 0);
        wr(&od.join("agents/ag.md"), "---\nname: ag\ndescription: d\nrules: [r*, r.b, rab]\n---\n");
        wr(&rswl, "");
        let o = s.k(&tdir, &[("AGENTKIT_CONFIG", &ps(&s.p("noconf"))), ("KIT_RS", &rsws)], &["check", &ps(&od), &ps(&od2)]);
        chmod(&od.join("closed.md"), 0o700);
        chmod(&od.join("shut"), 0o700);
        let x = o.s();
        let mut bad = String::new();
        let mut ws = vec!["a b.md: 名字裡不能有換行", "名字重複：rule:r1 在", "名字重複：rule:r2 在", "agents/ag.md: 找不到 rule:r*", "agents/ag.md: 找不到 rule:r.b"];
        if !super::g::is_root() {
            ws.extend(["closed.md:", "shut/:"]);
        }
        for w in ws {
            if !x.contains(w) {
                bad += &format!(" [{w}]");
            }
        }
        t.check(
            &format!("kit check: a name of two lines, what it cannot read, two names twice, a reference with * or . : each a problem, exit 1, none given back to bash{bad}"),
            bad.is_empty() && !x.contains("找不到 rule:rab") && o.rc == 1 && !rds(&rswl).lines().any(|l| l.starts_with("exit 3")),
            &[&x, &rds(&rswl)],
        );
        // a private word list that is there and cannot be read, machine.yaml broken before its sources (their lists not known): a problem,
        // never "none" (kit push sent the word); a list with no newline at its end is not joined to the next one
        let pw = s.p("pwt");
        for d in ["conf", "src/rules", "d/rules"] {
            md(&pw.join(d));
        }
        wr(&pw.join("d/rules/w.md"), "say zebrafish\nand quokka\n");
        wr(&pw.join("src/rules/s.md"), "x\n");
        wr(&pw.join("conf/private-words.txt"), "zebrafish");
        wr(&pw.join("src/private-words.txt"), "quokka\n");
        wr(&pw.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&pw.join("src"))));
        let (pwc, pwd) = (ps(&pw.join("conf")), ps(&pw.join("d")));
        // pwr: kit-rs's (through rsw), and bash's (a machine without kit-rs)
        let pwr = |s: &mut S| -> Vec<(&'static str, String)> {
            [("rsw", rsws.as_str()), ("off", "off")].into_iter().map(|(n, w)| (n, lossy(&s.k(&tdir, &[("AGENTKIT_CONFIG", &pwc), ("KIT_RS", w)], &["check", &pwd]).dot_rc()))).collect()
        };
        let pwh = |o: &[(&str, String)], w: &str, tag: &str, bad: &mut String| {
            for (n, x) in o {
                if !(x.contains(w) && last_line(x.as_bytes()) == ".1") {
                    *bad += &format!(" [{tag} {n}: {x}]");
                }
            }
        };
        let mut bad = String::new();
        let o = pwr(s);
        pwh(&o, "kit check：2 個問題", "both-words", &mut bad);
        let pwf = pw.join("conf/private-words.txt");
        std::fs::rename(&pwf, pw.join("keep")).unwrap();
        md(&pwf);
        let o = pwr(s);
        pwh(&o, &format!("{} 讀不到，沒辦法檢查私人字眼", ps(&pwf)), "here", &mut bad);
        let _ = std::fs::remove_dir(&pwf);
        symlink(&ps(&pw.join("nothing")), &pwf);
        let o = pwr(s);
        pwh(&o, &format!("{} 讀不到，沒辦法檢查私人字眼", ps(&pwf)), "link", &mut bad);
        rm(&pwf);
        let spw = pw.join("src/private-words.txt");
        std::fs::rename(&spw, pw.join("keep2")).unwrap();
        md(&spw);
        let o = pwr(s);
        pwh(&o, &format!("{} 讀不到，沒辦法檢查私人字眼", ps(&spw)), "source", &mut bad);
        let _ = std::fs::remove_dir(&spw);
        std::fs::rename(pw.join("keep2"), &spw).unwrap();
        wr(&pw.join("conf/machine.yaml"), format!("broken\nsources:\n  - {}\n", ps(&pw.join("src"))));
        let o = pwr(s);
        pwh(&o, "machine.yaml 寫壞了或讀不到，來源和它們的私人字眼讀不全", "yaml", &mut bad);
        wr(&pw.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&pw.join("src"))));
        rm(&spw);
        for (n, x) in pwr(s) {
            if last_line(x.as_bytes()) != ".0" {
                bad += &format!(" [no list {n}: {x}]");
            }
        }
        t.check(&format!("kit check: a private word list it cannot read, a broken machine.yaml: a problem, exit 1 (kit-rs and bash); no list: none; two lists never joined{bad}"), bad.is_empty(), &[]);
    }
}
mod c {
    //! tests/sh/rs.sh 463–616 (19 steps, as there): kit list --json, kit push --status and --auto, kit sync --hook and --hook-run, kit list, json.rs
    //! against json.awk, kit sync's ~/.claude/settings.json
    use super::*;
    use crate::ctx::Ctx;
    use std::path::Path;
    #[cfg_attr(not(unix), allow(unused_imports))]
    use std::process::{Command, Stdio};

    /// lines of FILE (BASE as W), the ver and seen ones left out, each ending in a new line (sed | grep -v)
    fn noverseen(f: &Path, base: &Path) -> Vec<u8> {
        let b = rd(f);
        let mut o = Vec::new();
        if b.is_empty() {
            return o;
        }
        let b = wsub(&b, base);
        let b = b.strip_suffix(b"\n").unwrap_or(&b);
        for l in b.split(|&c| c == b'\n') {
            if !l.starts_with(b"ver\t") && !l.starts_with(b"seen\t") {
                o.extend_from_slice(l);
                o.push(b'\n');
            }
        }
        o
    }
    fn lines_has(s: &[u8], l: &str) -> bool {
        s.split(|&c| c == b'\n').any(|x| x == l.as_bytes())
    }

    pub fn run(s: &mut S, t: &mut Ctx) {
        let tdir = s.t.clone();
        // (tests/sh/rs.sh's kit check part made it: the same here)
        let ck2 = s.p("ck2");
        wr(&ck2.join("rules/dup.md"), "y\n");
        wr(&ck2.join("kit.yaml"), "name: ck2\ncontent_hosts: [more.example]\n");

        // ---------- kit list --json (rs/src/list.rs): the one unix/kit kept (list_cached) when nothing it reads changed; else bash's ----------
        // (LW: the wrapper's files, not in T: T is a folder above --dir's, which list_cached watches)
        let (ls, lw) = (s.p("lsconf"), s.p("lsw"));
        md(&lw);
        wr(&ls.join("machine.yaml"), format!("sources:\n  - {}\n", ps(&ck2)));
        wr(&lw.join("ls.fall"), "");
        let (rson, rsl, rlog) = (lw.join("rson"), lw.join("rsl"), lw.join("rsl.log"));
        exe(&rsl, format!("#!/bin/sh\nif [ \"$1\" = --commit ]; then [ -f \"{}\" ] && echo {} || echo 0000000; exit 0; fi\necho \"${{KIT_RS_SH:+early}} $*\" >> \"{}\"\n\"{}\" \"$@\"; s=$?\necho \"exit $s\" >> \"{}\"\nexit $s\n", ps(&rson), s.rev, ps(&rlog), ps(&s.rs), ps(&rlog)));
        let (lss, fall, rsls) = (ps(&ls), ps(&lw.join("ls.fall")), ps(&rsl));
        let lj = |s: &mut S, a: &[&str]| -> Vec<u8> {
            let mut v = vec!["list", "--json"];
            v.extend_from_slice(a);
            s.k(&tdir, &[("AGENTKIT_CONFIG", &lss), ("KIT_RS", &rsls), ("KIT_RS_LOG", &fall)], &v).dot_rc()
        };
        let dir = format!("{}/rules/..", ps(&ck2));
        rm(&rson);
        let (a, b) = (lj(s, &[]), lj(s, &["--dir", &dir]));
        wr(&rson, "");
        wr(&rlog, "");
        let (x, y) = (lj(s, &[]), lj(s, &["--dir", &dir]));
        let l = lossy(trim(&rd(&rlog)));
        let pre = format!("early list --json\nexit 0\nearly list --json --dir {dir}\nexit ");
        let lok = l.strip_prefix(&pre).is_some_and(|r| r == "0" || r == "3");
        t.check("kit list --json: the one kept, from kit-rs (early, exit 0), the same bytes; --dir too (a folder above it changed, TMPDIR: 3, bash's)", trim(&a) == trim(&x) && trim(&b) == trim(&y) && lok, &[&lossy(&a), &lossy(&x), &lossy(&b), &lossy(&y), &l]);
        let lf5 = ["items.kind,items.name,summary", "items.status,items.new,items.nosuch", "sources,tools", "summary,here", "items", "kit_version_wanted,sign,blocked,claude_mcp", "items,items.path"];
        wr(&rlog, "");
        let mut xf = Vec::new();
        for f in lf5 {
            xf.extend_from_slice(trim(&lj(s, &["--fields", f])));
        }
        let l = rds(&rlog);
        rm(&rson);
        let mut yf = Vec::new();
        for _ in lf5 {
            yf.extend_from_slice(trim(&s.g.next("lf"))); // (bash's: gold)
        }
        wr(&rson, "");
        t.check(
            "kit list --json --fields: from the one kept, by kit-rs (list_fields: blocks, items' fields, summary), the same bytes as bash",
            xf == yf && l.lines().filter(|x| *x == "exit 0").count() == 7 && has(&xf, "\"summary\": {\"user\": null"),
            &[&lossy(&xf), &lossy(&yf), &l],
        );
        std::thread::sleep(std::time::Duration::from_secs(1));
        wr(&ck2.join("rules/new.md"), "z\n");
        wr(&rlog, "");
        let x = lj(s, &[]);
        rm(&rson);
        let ok = s.g.eq("lj", &x);
        let l = lossy(trim(&rd(&rlog)));
        let fl = rds(&lw.join("ls.fall"));
        t.check(
            "kit list --json: a source changed: kit-rs works it out (list_json.rs), the bytes bash prints",
            ok && l == "early list --json\nexit 0" && has(&x, "\"name\": \"new\"") && !fl.lines().any(|l| l.starts_with("list-json")),
            &[&lossy(&x), &l, &fl, &s.g.take()],
        );

        // ---------- kit push --status (rs/src/push.rs): each push's progress, as bash prints it ----------
        let pst = s.p("psconf");
        md(&pst.join("push"));
        wr(&s.p("ps.fall"), "");
        let (nw, pid) = (now().to_string(), std::process::id().to_string());
        let gs0 = s.g.gold.subs.len();
        s.g.set("NW", &nw);
        s.g.set("PID", &pid);
        let (pss, psf) = (ps(&pst), ps(&s.p("ps.fall")));
        let pr = |s: &mut S, a: &[&str]| -> R {
            let mut v = vec!["push"];
            v.extend_from_slice(a);
            s.k(&tdir, &[("AGENTKIT_CONFIG", &pss), ("KIT_RS_LOG", &psf)], &v)
        };
        let mut er = 0;
        for a in [&["--status", "--json"][..], &["--status"]] {
            let o = pr(s, a);
            er += !s.g.eq("pr", &o.dot_rc()) as u32;
        }
        wr(&pst.join("push/a.json"), "{\"source\": \"a\", \"dry_run\": false, \"step\": 6, \"of\": 6, \"text\": \"送出了\", \"started\": 1000, \"beat\": 2000, \"pid\": 1, \"done\": true, \"result\": {\"sent\": true, \"pr_url\": null, \"error\": null}}\n");
        wr(&pst.join("push/b.json"), format!("{{\"source\": \"b\", \"dry_run\": true, \"step\": 2, \"of\": 5, \"text\": \"跑 \\\"kit\\\" check\", \"started\": {nw}000, \"beat\": {nw}000, \"pid\": {pid}, \"done\": false, \"result\": null}}\n"));
        wr(&pst.join("push/c.json"), format!("{{\"source\": \"c\", \"step\": 3, \"of\": 5, \"text\": \"x\", \"beat\": {nw}000, \"pid\": 999999999, \"done\": false}}\n"));
        wr(&pst.join("push/e.json"), "not json\n");
        wr(&pst.join("push/f.json"), "{\"a\": 1,}\n");
        let toc = format!("{}/x/../c", ps(&tdir));
        for _ in 0..2 {
            for a in [&["--status", "--json"][..], &["--status"], &["--status", "--to", "b", "--json"], &["--status", "--to", &toc], &["--status", "--to", "none", "--json"]] {
                let o = pr(s, a);
                er += !s.g.eq("pr", &o.dot_rc()) as u32;
            }
            wr(&pst.join("push/D-x.json"), "{\"source\": \"d\", \"step\": {\"x\": 1}, \"done\": false}\n");
        }
        let x = pr(s, &["--status", "--json"]);
        let xs = x.s();
        let st = |src: &str, v: &str| xs.lines().any(|l| l.find(&format!("\"source\": \"{src}\"")).is_some_and(|i| l[i..].contains(&format!("\"stalled\": {v}"))));
        t.check("kit push --status: kit-rs the same bytes as bash (done, running, stalled, not JSON, --to)", er == 0 && st("b", "false") && st("c", "true"), &[&xs, &s.g.take()]);
        let x = pr(s, &["--status", "--auto"]);
        let ok = s.g.eq("pr", &x.dot_rc());
        t.check("kit push --status --auto: kit-rs says how to use it, as bash", ok && !rds(&s.p("ps.fall")).contains("push --status --auto"), &[&x.s(), &s.g.take()]);
        s.g.gold.subs.truncate(gs0);

        // ---------- kit push --auto (rs/src/push.rs): at most every 10 minutes, the same words ----------
        let pa = s.p("paconf");
        wr(&pa.join("machine.yaml"), format!("sources:\n  - {}\n", ps(&s.p("none-here"))));
        wr(&s.p("pa.fall"), "");
        let (pas, paf) = (ps(&pa), ps(&s.p("pa.fall")));
        let pac = |s: &mut S, a: &[&str]| -> R {
            let mut v = vec!["push"];
            v.extend_from_slice(a);
            s.k(&tdir, &[("AGENTKIT_CONFIG", &pas), ("KIT_RS_LOG", &paf)], &v)
        };
        let mut er = 0;
        for a in [&["--auto", "--force", "--json"][..], &["--auto", "--json"], &["--auto"], &["--auto", "--force"], &["--json", "--auto"]] {
            let o = pac(s, a);
            er += !s.g.eq("pa", &o.dot_rc()) as u32;
        }
        let x = pac(s, &["--auto", "--json"]);
        t.check("kit push --auto: kit-rs the same as bash (throttled, nothing to send, --force)", er == 0 && lines_has(&x.o, "{\"throttled\": true, \"sources\": []}"), &[&x.s(), &s.g.take()]);
        let x = pac(s, &["--auto", "--to", "x"]);
        let ok = s.g.eq("pa", &x.dot_rc());
        t.check("kit push --auto --to: kit-rs says how to use it, as bash", ok && !rds(&s.p("pa.fall")).contains("push --auto"), &[&x.s(), &s.g.take()]);

        // ---------- kit sync --hook (rs/src/sync.rs): nothing to sync: kit-rs; a sync due: kit-rs starts it in the background ----------
        let sy = s.p("syconf");
        wr(&sy.join("tabs/t9/tab.tsv"), "tool\tclaude\npid\t1\n");
        wr(&s.p("sy.fall"), "");
        let (sys, syf) = (ps(&sy), ps(&s.p("sy.fall")));
        let syc = |s: &mut S| -> R {
            let e = [("AGENTKIT_CONFIG", sys.as_str()), ("KIT_RS_LOG", syf.as_str()), ("KIT_TAB", "t9"), ("KIT_TRANSCRIPT_CHECK", "1")];
            s.kh(&tdir, &e, &["sync", "--hook"], How::Both, Some(b"{\"session_id\":\"s-1\",\"source\":\"startup\"}"))
        };
        let mut er = 0;
        let x = syc(s);
        er += !s.g.eq("sy", &x.dot_rc()) as u32;
        wr(&sy.join("machine.yaml"), "sources: []\n");
        wr(&sy.join("last-sync"), "");
        let x = syc(s);
        er += !s.g.eq("sy", &x.dot_rc()) as u32;
        let fl = rds(&s.p("sy.fall"));
        t.check("kit sync --hook: not set up, synced just now: kit-rs, the same as bash (nothing said, exit 0)", er == 0 && lossy(&x.dot_rc()) == ".0" && fl.is_empty(), &[&x.s(), &fl, &s.g.take()]);
        mtime(&sy.join("last-sync"), 1577836800);
        let x = syc(s);
        for _ in 0..60 {
            if !sy.join("sync.lock").is_dir() && rds(&sy.join("sync.log")).lines().any(|l| l.starts_with("== ")) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let fl = rds(&s.p("sy.fall"));
        let fresh = std::fs::metadata(sy.join("last-sync")).and_then(|m| m.modified()).map(|m| m.elapsed().map(|d| d.as_secs() < 300).unwrap_or(true)).unwrap_or(false);
        let log = rds(&sy.join("sync.log"));
        t.check(
            "kit sync --hook: a sync due: kit-rs takes the lock, touches last-sync and starts kit sync in the background (kit-rs's, never bash's), its words in sync.log, the lock given back",
            lossy(&x.dot_rc()) == ".0" && fl.is_empty() && fresh && !sy.join("sync.lock").is_dir() && log.lines().any(|l| l.starts_with("== 20")),
            &[&x.s(), &fl, &log],
        );
        hook_run(s, t);

        // ---------- kit list, the text one (rs/src/list.rs) ----------
        let (lb, lt) = (s.p("ltbase"), s.p("ltsrc"));
        md(&lb);
        wr(&s.p("lt.fall"), "");
        wr(&lt.join("mcp/np.yaml"), "command: npx\nargs: [-y, \"@acme/srv@1.2.3\"]\n");
        wr(&lt.join("mcp/uv.yaml"), "command: uvx\nargs: [thing]\n");
        wr(&lt.join("rules/zz.md"), "r\n");
        wr(&lt.join("agents/ag.md"), "---\nname: ag\ndescription: d\n---\n");
        wr(&lt.join("kit.yaml"), "name: lt\nkit_version: 99.1.0\nrequired:\n  rules: [zz]\n");
        wr(&lb.join("machine.yaml"), format!("sources:\n  - {}\n  - {}\nadded: [mcp:np, mcp:uv, rule:dup, \"mcp:np\"]\nremoved: [rule:dup]\n", ps(&lt), ps(&ck2)));
        wr(&lb.join("state.tsv"), "seen\trule:zz\t1\n");
        let ltf = ps(&s.p("lt.fall"));
        let ltr = |s: &mut S| -> R {
            let r = s.p("lt-r");
            rm(&r);
            cpr(&lb, &r);
            s.k(&tdir, &[("AGENTKIT_CONFIG", &ps(&r)), ("KIT_RS_LOG", &ltf)], &["list"])
        };
        let mut er = 0;
        let x = ltr(s);
        er += !(s.g.eq("lt", &x.dot_rc()) & s.g.eq("cat", &rd(&s.p("lt-r/state.tsv")))) as u32;
        add(&lb.join("state.tsv"), "nag\tkit_version\t99.1.0 x\n");
        let x3 = ltr(s);
        er += !(s.g.eq("lt", &x3.dot_rc()) & s.g.eq("cat", &rd(&s.p("lt-r/state.tsv")))) as u32;
        let fl = rds(&s.p("lt.fall"));
        t.check(
            "kit list: kit-rs the same as bash (marks, the MCP downloaded each start, the newer kit asked once, state.tsv)",
            er == 0 && fl.is_empty() && lines_has(&x.o, "R  rule:zz") && has(&x.o, "mcp:np 每次啟動時下載"),
            &[&x.s(), &x3.s(), &fl, &s.g.take()],
        );
        wr(&lb.join("machine.yaml"), "sources:\n  - \"\"\n");
        let x = ltr(s);
        let ok = s.g.eq("lt", &x.dot_rc());
        let fl = rds(&s.p("lt.fall"));
        t.check("kit list: a source line bash reads its own way: kit-rs says 3 (list-odd), bash's", ok && fl.lines().any(|l| l.starts_with("list-odd")), &[&x.s(), &fl, &s.g.take()]);

        // ---------- json.awk in Rust (rs/src/json.rs): every way kit reads and edits JSON with it ----------
        let jd = s.p("jd");
        for (f, c) in [
            ("1.json", &b"{\"a\": 1, \"b\": [true, null, -1.5e3, {\"c\": \"x\\\"y\", \"d\": []}], \"e\": {}, \"a\": 2}\n"[..]),
            ("2.json", b"\xef\xbb\xbf{\r\n  \"k\": \"v\",\r\n  \"n\": {\"m\": [1,2]}\r\n}\r\n"),
            ("3.json", b"[\"s\", \"t\\\\\", {\"u\": {\"v\": \"w\"}}]"),
            ("4.json", b""),
            ("5.json", b"\"just a string\""),
            ("e1.json", b"{\"a\": 1,}\n"),
            ("e2.json", b"{\"a\": \"open\n"),
            ("e3.json", b"{\"a\": tru}\n"),
            ("e4.json", b"{\"a\": 1} 2\n"),
            ("e5.json", b"{\"a\": \"x\\\""),
            ("e6.json", b"{\"a\" 1}"),
            ("e7.json", b"[1 2]"),
            ("6.json", b"{\"x.y\": {\"z\": 1}, \"hooks\": {\"Stop\": [{\"command\": \"kit\"}]}}\n"),
            ("ops1", b"set\tn.new.deep\t{\"q\": [1, \"r\"]}\nset\ta\t\"s\"\ndel\tb\ndel\tn.m\ndel\tnope.x\naddstr\tl\tone \"two\"\naddstr\tl\tone \"two\"\naddstr\tl\tthree\nrmstr\tl\tthree\nrmstr\tmissing\tx\naddjson\tj\t{\"command\": \"kit sync --hook\"}\naddjson\tj\t{\"command\":\"kit sync --hook\"}\nrmjson\tnone\t1\n\n"),
            ("ops2", b"rmjson\thooks.Stop\t{\"command\": \"kit\"}\naddjson\thooks.Stop\t[1]\n"),
            ("ops3", b"set\ta.b\t1\n"),
            ("ops4", b"addstr\ta\tx\n"),
            ("ops5", b"bogus\ta\t1\n"),
            ("ops6", b"set\tz\t{\"a\": }\n"),
            ("ops7", b"set\tz\t1 2\n"),
        ] {
            wr(&jd.join(f), c);
        }
        let (mut er, mut n) = (0, 0);
        let mut why = String::new();
        let jds = ps(&jd);
        let modes: Vec<String> = ["", "leaves", "keys_top", "keys=b", "keys=n", "get=a", "get=b.4", "get=n.m", "get=x.y", "get=hooks.Stop"].iter().map(|x| x.to_string()).chain((1..=7).map(|i| format!("ops={jds}/ops{i}"))).collect();
        // ("$JD"/*.json: the shell's order)
        for f in ["1", "2", "3", "4", "5", "6", "e1", "e2", "e3", "e4", "e5", "e6", "e7"] {
            let fp = format!("{jds}/{f}.json");
            for m in &modes {
                let mut a = vec!["json-awk"];
                if !m.is_empty() {
                    a.push(m);
                }
                a.push(&fp);
                let o = s.r(&tdir, &[], &a, How::Both);
                n += 1;
                if !s.g.eq("ja", &o.dot_rc()) {
                    er += 1;
                    if er <= 4 {
                        why += &format!("\n  json.awk {m} {f}.json:{}", s.g.take());
                    }
                }
            }
        }
        let o = s.r(&tdir, &[], &["json-awk", "get=x.y/z", "sep=/", &format!("{jds}/6.json")], How::Out);
        if !s.g.eq("ja", &o.dot_rc()) {
            er += 1;
            why += &s.g.take();
        }
        s.g.take();
        t.check(&format!("json.rs: json.awk's bytes, errors and exits for every mode and op ({n} tried)"), er == 0, &[&why]);

        // ---------- kit sync's ~/.claude/settings.json (rs/src/claude.rs): deny rules, hooks, statusLine, compact ----------
        let cs = s.p("cs");
        wr(&cs.join("src/rules/r1.md"), "r\n");
        wr(&s.p("cs.fall"), "");
        wr(&cs.join("src/kit.yaml"), "name: cs\ncompact: 70\nrequired:\n  rules: [r1]\n  tools:\n    deny: [mcp__gerrit__submit, \"Read(./secret.txt)\", WebFetch]\n");
        let r = cs.join("r");
        wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&cs.join("src"))));
        wr(&r.join("home/.claude/settings.json"), "{\n  \"permissions\": {\"deny\": [\"WebFetch\"], \"allow\": []},\n  \"env\": {\"X\": \"1\"}\n}\n");
        let csf_ = ps(&s.p("cs.fall"));
        let (rh, rc) = (ps(&r.join("home")), ps(&r.join("conf")));
        let csr = |s: &mut S, a: &[&str]| -> Vec<u8> {
            let mut v = vec!["sync"];
            v.extend_from_slice(a);
            let o = s.k(&tdir, &[("HOME", &rh), ("AGENTKIT_CONFIG", &rc), ("KIT_RS_LOG", &csf_)], &v);
            wsub(&o.dot_rc(), &r)
        };
        let csf = || -> Vec<u8> {
            let mut o = Vec::new();
            for f in ["home/.claude/settings.json", "home/.claude/settings.json.kit-backup", "conf/state.tsv"] {
                o.extend_from_slice(format!("== {f}\n").as_bytes());
                o.extend(noverseen(&r.join(f), &r));
            }
            o
        };
        let sfile = r.join("home/.claude/settings.json");
        let mut er = 0;
        let mut why = String::new();
        for step in 1..=4 {
            match step {
                3 => wr(&cs.join("src/kit.yaml"), "name: cs\nrequired:\n  rules: [r1]\n  tools:\n    deny: [WebFetch]\n"),
                4 => {
                    wr(&cs.join("ops"), "del\tstatusLine\n");
                    let o = s.r(&tdir, &[], &["json-awk", &format!("ops={}", ps(&cs.join("ops"))), &ps(&sfile)], How::Out);
                    assert_eq!(o.rc, 0, "json-awk ops: {}", o.s());
                    wr(&sfile, &o.o);
                }
                _ => {}
            }
            let x = csr(s, &[]);
            if !(s.g.eq("cs", &x) & s.g.eq("csf", &csf())) {
                er += 1;
                why += &format!("\n  kit sync step {step}:{}", s.g.take());
            }
        }
        let fl = rds(&s.p("cs.fall"));
        t.check(
            "kit sync: ~/.claude/settings.json by kit-rs, the same as bash's (file, backup, words, state.tsv; a rule taken out, a statusLine removed)",
            er == 0 && !fl.lines().any(|l| l.starts_with("sync-claude")) && rds(&sfile).contains("task sendcheck --hook"),
            &[&why, &fl],
        );
        // deny rules with blanks and * : one a line both ways
        wr(&cs.join("src/kit.yaml"), "name: cs\nrequired:\n  rules: [r1]\n  tools:\n    deny: [WebFetch, \"Bash(git push --force)\", \"Bash(rm -rf *)\"]\n");
        let mut er = 0;
        let mut why = String::new();
        for step in 1..=3 {
            if step == 3 {
                wr(&cs.join("src/kit.yaml"), "name: cs\nrequired:\n  rules: [r1]\n  tools:\n    deny: [WebFetch]\n");
            }
            let x = csr(s, &[]);
            if !(s.g.eq("cs", &x) & s.g.eq("csf", &csf())) {
                er += 1;
                why += &format!("\n  kit sync deny step {step}:{}", s.g.take());
            }
            // (bash's y: the same as x, compared above)
            let ok = match step {
                1 => rds(&sfile).contains("\"Bash(rm -rf *)\""),
                2 => !has(&x, "removed deny"),
                _ => lines_has(&x, "  removed deny Bash(git push --force)") && !rds(&sfile).contains("Bash(") && !rds(&r.join("conf/state.tsv")).contains("Bash("),
            };
            if !ok {
                er += 1;
                why += &format!("\n  step {step}: {}", lossy(&x));
            }
        }
        let fl = rds(&s.p("cs.fall"));
        t.check("kit sync: deny rules with blanks and * kept one a line (not \"removed deny Bash(git\" every sync), taken out whole; kit-rs the same", er == 0 && !fl.lines().any(|l| l.starts_with("sync-claude")), &[&why, &fl]);
        // a skill or plugin name in state.tsv that reaches out of its folder (an old kit's): nothing out there deleted or moved
        wr(&r.join("home/.claude/out/f"), "keep\n");
        wr(&r.join("conf/pout/f"), "keep\n");
        add(&r.join("conf/state.tsv"), "skill\t../out\t1\nskill\t../gone\t1\nplugin\t../pout\t1\nplugin\t\t1\n");
        wr(&r.join("conf/plugins/f"), "keep\n");
        let x = csr(s, &["--force"]);
        let ok = s.g.eq("cs", &x);
        let _ = s.g.eq("csf", &csf()); // (bash's files after it kept, not compared there either)
        t.check(
            "kit sync --force: a skill or plugin name with .. or empty in state.tsv (an old kit's) takes nothing out of the skills or plugins folder, said; kit-rs as bash",
            ok && has(&x, "state.tsv 裡的 skill「../out」") && has(&x, "state.tsv 裡的 skill「../gone」") && has(&x, "state.tsv 裡的 plugin「../pout」") && r.join("home/.claude/out/f").is_file() && r.join("conf/pout/f").is_file() && r.join("conf/plugins/f").is_file(),
            &[&lossy(&x), &s.g.take()],
        );
        rm(&r.join("conf/state.tsv"));
        wr(&sfile, "{\"permissions\": ");
        let x = csr(s, &[]);
        let ok = s.g.eq("cs", &x) & s.g.eq("csf", &csf());
        let fl = rds(&s.p("cs.fall"));
        t.check(
            "kit sync: a settings.json json.awk cannot read: kit-rs as bash (json.awk's words, it stops, nothing changed), never bash's",
            ok && !fl.lines().any(|l| l.starts_with("sync-claude")) && has(&x, "json.awk:") && has(&x, "沒辦法更新 W/home/.claude/settings.json（檔案沒有被改動）") && lines_has(&x, ".1"),
            &[&lossy(&x), &fl, &s.g.take()],
        );
        // json.awk's words for it: run in a folder of kit-rs's own, new and 0700, taken away after (an awk in front logs the folder)
        let rt = s.p("rt");
        md(&rt.join("kit-rs-refuse.decoy"));
        chmod(&rt.join("kit-rs-refuse.decoy"), 0o777);
        let rtl = format!("{}.log", ps(&rt));
        exe(&s.p("fa/awk"), format!("#!/bin/sh\nfor a; do l=$a; done\ncase $l in \"{}\"/kit-rs-refuse.*/*) ls -ld \"${{l%/*}}\" >> \"{rtl}\";; esac\nexec \"{}\" \"$@\"\n", ps(&rt), ps(&which("awk").expect("awk"))));
        let path = format!("{}:{}", ps(&s.p("fa")), s.path);
        let o = s.k(&tdir, &[("HOME", &rh), ("AGENTKIT_CONFIG", &rc), ("TMPDIR", &ps(&rt)), ("PATH", &path)], &["sync"]);
        let x = o.dot_rc();
        let log = rds(Path::new(&rtl));
        let left: Vec<String> = std::fs::read_dir(&rt).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("kit-rs-refuse.")).collect()).unwrap_or_default();
        t.check(
            "kit sync: json.awk's words for a settings.json it refuses: in a new 0700 folder of kit-rs's (not one there already), taken away after; kit stops the same",
            has(&x, "json.awk:") && lines_has(&x, ".1") && !log.is_empty() && log.lines().all(|l| l.starts_with("drwx------")) && !log.contains("decoy") && left == ["kit-rs-refuse.decoy"] && std::fs::read_dir(rt.join("kit-rs-refuse.decoy")).map(|mut r| r.next().is_none()).unwrap_or(false),
            &[&lossy(&x), &log, &left.join(" ")],
        );
        // a temp path put together anywhere but os.rs (tmp, mktemp_d) is a name someone else can guess (tests left out)
        fn rsfiles(d: &Path, o: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    rsfiles(&p, o);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("src/os.rs") {
                    o.push(p);
                }
            }
        }
        let mut fs = Vec::new();
        rsfiles(&s.kit.join("rs/src"), &mut fs);
        let mut bad = String::new();
        for f in fs {
            for l in rds(&f).lines().take_while(|l| !l.starts_with("#[cfg(test)]")) {
                if !l.trim_start_matches(' ').starts_with("//") && (l.contains("temp_dir()") || l.contains("var_os(\"TMPDIR\")")) {
                    bad += &format!("{}: {l}\n", f.display());
                }
            }
        }
        t.check("kit-rs: temp files and folders only from os.rs's tmp and mktemp_d", bad.is_empty(), &[&bad]);
    }

    /// kit sync --hook-run on sync --hook's lock (KIT_LOCKED): stopped (HUP, TERM) while git pulls a source, the lock given back; with
    /// no KIT_LOCKED: taken as kit sync takes it, another kit's never taken away
    #[cfg(unix)]
    fn hook_run(s: &mut S, t: &mut Ctx) {
        use std::os::unix::process::CommandExt;
        let lk = s.p("lk");
        md(&lk.join("conf"));
        md(&lk.join("src/lk/.git"));
        wr(&lk.join("src/lk/kit.yaml"), "name: lk\nallowed_hosts: [gitea.example]\n");
        wr(&lk.join("conf/machine.yaml"), "sources:\n  - https://gitea.example/x/lk.git\n");
        exe(&lk.join("bin/git"), format!("#!/bin/sh\ncase \"$*\" in *pull*) : > \"{}/pulling\"; sleep 30;; *) exec \"{}\" \"$@\";; esac\n", ps(&lk), ps(&which("git").expect("git"))));
        let path = format!("{}:{}", ps(&lk.join("bin")), s.path);
        let (conf, src) = (ps(&lk.join("conf")), ps(&lk.join("src")));
        let (pulling, lock) = (lk.join("pulling"), lk.join("conf/sync.lock"));
        let sleep = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
        // unix/kit sync --hook-run in the background, as the old section's ( cd T && … "$KIT" sync --hook-run ) &
        let bg = |s: &S, krs: &Path, setsid: bool| {
            let mut c = super::g::cmd(t, s.kit.join("unix/kit"));
            c.args(["sync", "--hook-run"]).current_dir(&s.t).env("HOME", s.t.join("home")).env("PATH", &path).env("AGENTKIT_CONFIG", &conf).env("AGENTKIT_SOURCES", &src).env("KIT_RS", krs).env("KIT_LOCKED", "1");
            c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            if setsid {
                c.process_group(0);
            }
            c.spawn().expect("unix/kit")
        };
        let mut why = String::new();
        let mut er = 0;
        for (name, sig) in [("HUP", 1), ("TERM", 15)] {
            rm(&pulling);
            md(&lock);
            let mut ch = bg(s, &s.rs.clone(), true);
            for _ in 0..120 {
                if pulling.exists() {
                    break;
                }
                sleep(500);
            }
            super::g::kill_group(ch.id(), sig);
            let _ = ch.wait();
            for _ in 0..20 {
                if !lock.is_dir() {
                    break;
                }
                sleep(250); // (unix/kit gone at once, kit-rs a moment after)
            }
            if !(pulling.exists() && !lock.is_dir()) {
                er += 1;
                why += &format!("\n  {name}: the lock left, or git never pulled");
            }
        }
        // kit-rs alone stopped by TERM (it gave the lock back) and another kit taking the lock right after: unix/kit leaves that one
        let (lrs, rspid) = (lk.join("rs"), lk.join("rspid"));
        exe(&lrs, format!("#!/bin/sh\n\"{}\" \"$@\" & echo $! > \"{}\"; wait $!; c=$?; [ \"$2\" != --hook-run ] || mkdir \"{}\"; exit $c\n", ps(&s.rs), ps(&rspid), ps(&lock)));
        rm(&pulling);
        rm(&rspid);
        md(&lock);
        let mut ch = bg(s, &lrs, false);
        for _ in 0..60 {
            if pulling.exists() {
                break;
            }
            sleep(500);
        }
        let _ = Command::new("kill").args(["-TERM", rds(&rspid).trim()]).stderr(Stdio::null()).status();
        let _ = ch.wait();
        let _ = Command::new("pkill").args(["-f", &ps(&lk.join("bin/git"))]).stderr(Stdio::null()).status(); // (its sync-fetch, left running: its git stopped)
        if !(pulling.exists() && lock.is_dir()) {
            er += 1;
            why += "\n  TERM to kit-rs alone: another kit's lock taken away";
        }
        rm(&pulling);
        let o = s.k(&s.t.clone(), &[("PATH", &path), ("AGENTKIT_CONFIG", &conf), ("AGENTKIT_SOURCES", &src), ("KIT_LOCK_WAIT", "1")], &["sync", "--hook-run"]);
        let x = o.dot_rc();
        t.check(
            "kit sync --hook-run: on sync --hook's lock, stopped by HUP or TERM while git pulls, the lock given back (kit-rs alone stopped: by it, so another kit's taken right after is left); with no KIT_LOCKED another kit's lock is not taken or taken away (busy, 1)",
            er == 0 && has(&x, "另一個 kit 正在跑") && lossy(&x).lines().last() == Some(".1") && lock.is_dir() && !pulling.exists(),
            &[&why, &lossy(&x)],
        );
        let _ = std::fs::remove_dir(&lock);
    }
    #[cfg(not(unix))]
    fn hook_run(_s: &mut S, _t: &mut Ctx) {}
}
mod d {
    //! kit sync's parts (tests/sh/rs.sh's MCP, skills, rules, Codex's config.toml, hooks, plugins): unix/kit with kit-rs, its
    //! output and the files after it as bash's were (tests/gold/rs/Linux.txt; the state lists in the old ones' format)
    use super::*;
    use crate::ctx::Ctx;

    /// lines of S (a file's) without those starting with PRE, and the rest of a line PRE-mcp…<tab>NAME<tab> said as "(its home in it)"
    /// (sed 's/^\(mcp[.a-z]*\tNAME\t\).*/\1(its home in it)/'; LEAD: [a-z:/W]* before mcp too)
    fn home_in(s: &[u8], names: &[&str], lead: bool) -> Vec<u8> {
        let mut o = Vec::new();
        for l in s.split_inclusive(|&c| c == b'\n') {
            let (body, nl) = match l.strip_suffix(b"\n") {
                Some(b) => (b, true),
                None => (l, false),
            };
            let mut out = body.to_vec();
            if let Some(tab) = body.iter().position(|&c| c == b'\t') {
                let pre = &body[..tab];
                let ok = (0..pre.len()).any(|i| {
                    pre[i..].starts_with(b"mcp")
                        && pre[..i].iter().all(|&c| lead && (c.is_ascii_lowercase() || c == b':' || c == b'/' || c == b'W'))
                        && pre[i + 3..].iter().all(|&c| c.is_ascii_lowercase() || c == b'.')
                });
                for n in names {
                    let k = format!("\t{n}\t");
                    if ok && body[tab..].starts_with(k.as_bytes()) {
                        out = body[..tab + k.len()].to_vec();
                        out.extend_from_slice(b"(its home in it)");
                    }
                }
            }
            o.extend(out);
            if nl {
                o.push(b'\n');
            }
        }
        o
    }
    /// sed 's#-20[0-9]{6}-[0-9]{6}(-[0-9]*)?#-TS#g'
    fn ts(s: &[u8]) -> Vec<u8> {
        let d = |b: &[u8], i: usize, n: usize| b.len() >= i + n && b[i..i + n].iter().all(|c| c.is_ascii_digit());
        let mut o = Vec::new();
        let mut i = 0;
        while i < s.len() {
            if s[i..].starts_with(b"-20") && d(s, i + 3, 6) && s.get(i + 9) == Some(&b'-') && d(s, i + 10, 6) {
                let mut j = i + 16;
                if s.get(j) == Some(&b'-') {
                    j += 1;
                    while s.get(j).is_some_and(|c| c.is_ascii_digit()) {
                        j += 1;
                    }
                }
                o.extend_from_slice(b"-TS");
                i = j;
            } else {
                o.push(s[i]);
                i += 1;
            }
        }
        o
    }
    /// "== F" and the file filtered (BASE as W, lines starting with DROP out) for each of FS that is there; nothing when it is not
    fn cat(base: &Path, fs: &[&str], drop: &[&str]) -> Vec<u8> {
        let mut o = Vec::new();
        for f in fs {
            o.extend_from_slice(format!("== {f}\n").as_bytes());
            let p = base.join(f);
            if p.is_file() {
                o.extend(grep_v(&wsub(&rd(&p), base), drop));
            }
        }
        o
    }
    fn last_line(s: &[u8]) -> Vec<u8> {
        trim(s).rsplit(|&c| c == b'\n').next().unwrap_or(b"").to_vec()
    }
    fn lines_with(s: &[u8], pre: &str, keep: bool) -> Vec<u8> {
        let v: Vec<&[u8]> = trim(s).split(|&c| c == b'\n').filter(|l| l.starts_with(pre.as_bytes()) == keep).collect();
        v.join(&b'\n')
    }
    const VS: &[&str] = &["ver\t", "seen\t"];

    /// GNU ls -R P (C order, no dot names) as P's caller sees it: its path as SHOWN; a file: its name; not there: nothing
    fn ls_r(p: &Path, shown: &str) -> String {
        fn names(d: &Path) -> Vec<String> {
            let mut v: Vec<String> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
            v.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
            v
        }
        fn dir(d: &Path, shown: &str, o: &mut String) {
            *o += &format!("{shown}:\n");
            let v = names(d);
            for n in &v {
                *o += &format!("{n}\n");
            }
            for n in &v {
                if std::fs::symlink_metadata(d.join(n)).is_ok_and(|m| m.is_dir()) {
                    *o += "\n";
                    dir(&d.join(n), &format!("{shown}/{n}"), o);
                }
            }
        }
        let mut o = String::new();
        match std::fs::metadata(p) {
            Ok(m) if m.is_dir() => dir(p, shown, &mut o),
            Ok(_) => o = format!("{shown}\n"),
            Err(_) => {}
        }
        o
    }
    /// ls -lR OPS 2>/dev/null | grep -v '^total ' | awk '{ print $1, $NF }' in BASE (C order; a link: where it points)
    fn ls_lr(base: &Path, ops: &[&str]) -> String {
        fn last(s: &str) -> &str {
            s.split_whitespace().last().unwrap_or("")
        }
        fn dir(base: &Path, rel: &str, o: &mut Vec<String>) {
            if !o.is_empty() {
                o.push(" ".into());
            }
            o.push(format!("{rel}: {}", last(&format!("{rel}:"))));
            let d = base.join(rel);
            let mut v: Vec<String> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
            v.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
            for n in &v {
                let p = d.join(n);
                let shown = match std::fs::read_link(&p) {
                    Ok(to) => ps(&to),
                    Err(_) => n.clone(),
                };
                #[cfg(unix)]
                let m = g::ls_mode(&p);
                #[cfg(not(unix))]
                let m = String::new(); // (unix only: the section skips Windows)
                o.push(format!("{} {}", m, last(&shown)));
            }
            for n in &v {
                if std::fs::symlink_metadata(d.join(n)).is_ok_and(|m| m.is_dir()) {
                    dir(base, &format!("{rel}/{n}"), o);
                }
            }
        }
        let mut ops: Vec<&str> = ops.iter().copied().filter(|x| std::fs::metadata(base.join(x)).is_ok_and(|m| m.is_dir())).collect();
        ops.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        let mut o = Vec::new();
        for x in ops {
            dir(base, x, &mut o);
        }
        o.iter().map(|l| format!("{l}\n")).collect()
    }
    /// B | od -c | sed 's/^[0-9]* *//' (the system's od)
    fn od_c(b: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut c = std::process::Command::new("od").arg("-c").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().expect("od");
        c.stdin.take().unwrap().write_all(b).unwrap();
        let o = c.wait_with_output().unwrap().stdout;
        let mut r = Vec::new();
        for l in o.split_inclusive(|&c| c == b'\n') {
            let i = l.iter().position(|c| !c.is_ascii_digit()).unwrap_or(l.len());
            let j = l[i..].iter().position(|&c| c != b' ').map_or(l.len(), |k| i + k);
            r.extend_from_slice(&l[j..]);
        }
        r
    }


    /// kit sync ARGS in D/r (HOME, AGENTKIT_CONFIG; PATH: BIN first when there is one), D/r as W, its codes in T/FALL
    fn sync(s: &mut S, d: &Path, conf: &str, bin: Option<&Path>, fall: &str, args: &[&str]) -> Vec<u8> {
        let r = d.join("r");
        let (h, c, f) = (ps(&r.join("home")), ps(&r.join(conf)), ps(&s.p(fall)));
        let path = bin.map(|b| format!("{}:{}", ps(b), s.path));
        let mut e = vec![("HOME", h.as_str()), ("AGENTKIT_CONFIG", c.as_str()), ("KIT_RS_LOG", f.as_str())];
        if let Some(p) = &path {
            e.push(("PATH", p.as_str()));
        }
        let mut a = vec!["sync"];
        a.extend_from_slice(args);
        // (cwd: not T but a folder with the names tests/sh/rs.sh's T had then that the names bash's for globs here match: g*, p*,
        // s*, t*; nothing else of T's)
        let cwd = s.p("dcwd");
        if !cwd.is_dir() {
            for n in ["gold", "pa", "pa.fall", "paconf", "pb", "ps.fall", "psconf", "pwt", "sk", "sk.fall", "sm", "sm.fall", "stubhc", "swconf", "sy.fall", "syconf", "tabconf", "team", "third-party"] {
                wr(&cwd.join(n), "");
            }
        }
        let o = s.k(&cwd, &e, &a);
        wsub(&o.dot_rc(), &r)
    }
    fn fell(s: &S, fall: &str, pre: &str) -> bool {
        rds(&s.p(fall)).lines().any(|l| l.starts_with(pre))
    }
    fn root() -> bool {
        std::process::Command::new("id").arg("-u").output().map(|o| lossy(&o.stdout).trim() == "0").unwrap_or(false)
    }
    fn deps_pk(c: &Path) {
        let d = c.join("mcp-deps/pk");
        wr(&d.join(".kit-src/package.json"), "{\"name\": \"kit-mcp-pk\", \"private\": true, \"dependencies\": {\"@x/pk\": \"1.2.3\"}}\n");
        wr(&d.join("node_modules/@x/pk/package.json"), "{\"name\": \"@x/pk\", \"bin\": {\"pk\": \"cli.js\"}}\n");
        wr(&d.join("node_modules/@x/pk/cli.js"), "x\n");
    }

    pub fn run(s: &mut S, t: &mut Ctx) {
        mcp(s, t);
        skills(s, t);
        rules(s, t);
        codex(s, t);
        hooks(s, t);
        plugins(s, t);
    }

    // ---------- kit sync's MCP in the tools' JSON (rs/src/sync_mcp.rs: sync_mcp_json): ~/.claude.json, omp's mcp.json ----------
    fn mcp(s: &mut S, t: &mut Ctx) {
        let sm = s.p("sm");
        let r = sm.join("r");
        wr(&s.p("sm.fall"), "");
        wr(&sm.join("src/mcp/a.yaml"), "command: node\nargs: [\"${HOME}/x.js\", --flag, \"a \\\"q\\\"\"]\nenv:\n  K: v\n  T: \"${TOKEN}\"\n");
        wr(&sm.join("src/mcp/h.yaml"), "type: http\nurl: https://e.example/mcp\nheaders:\n  Authorization: \"Bearer ${T}\"\n");
        wr(&sm.join("src/mcp/bad.yaml"), "type: ws\nurl: x\n");
        wr(&sm.join("src/mcp/nocmd.yaml"), "description: none\n");
        wr(&sm.join("src/mcp/mine.yaml"), "command: mine\n");
        let smy = |m: &str| wr(&sm.join("src/kit.yaml"), format!("name: sm\nrequired:\n  mcps: [{m}]\n"));
        md(&r.join("home/.omp/agent"));
        wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&sm.join("src"))));
        wr(&r.join("home/.claude.json"), "{\"mcpServers\": {\"mine\": {\"command\": \"own\"}}, \"x\": 1}\n");
        let smf = |r: &Path| -> Vec<u8> {
            let mut o = Vec::new();
            for f in ["home/.claude.json", "home/.claude.json.kit-backup", "home/.omp/agent/mcp.json", "conf/state.tsv"] {
                o.extend(home_in(&cat(r, &[f], VS), &["a", "pk"], false));
            }
            o.extend(wsub(ls_r(&r.join("conf/store"), &ps(&r.join("conf/store"))).as_bytes(), r));
            o
        };
        let (mut er, mut why) = (0, String::new());
        let mut last = Vec::new();
        for step in 1..=4 {
            match step {
                1 => smy("a, h, bad, nocmd, mine, ghost"),
                3 => {
                    smy("h, mine");
                    wr(&sm.join("src/mcp/h.yaml"), "url: https://e.example/v2\ntype: http\n");
                }
                4 => smy(""),
                _ => {}
            }
            let x = sync(s, &sm, "conf", None, "sm.fall", if step == 3 { &["--force"] } else { &[] });
            let f = smf(&r);
            if !(s.g.eq("sm", &x) & s.g.eq("smf", &f)) {
                er += 1;
                why += &format!("\n  kit sync mcp step {step}:{}", s.g.take());
            }
            last = x;
        }
        t.check(
            "kit sync: MCP in ~/.claude.json and omp's mcp.json by kit-rs, the same as bash's (stdio, http, a bad one, yours, missing, taken out)",
            er == 0 && !fell(s, "sm.fall", "sync-mcp") && has(&last, "removed mcp h"),
            &[&why, &lossy(&last)],
        );
        // what bash says its own way, kit-rs the same: an MCP yaml with an error (said at each read), names its for splits and
        // globs, a package kit installed for one, machine.yaml with an error, kit's store a file, a ~/.claude.json json.awk refuses
        wr(&sm.join("src/mcp/pk.yaml"), "command: npx\nargs: [-y, \"@x/pk@1.2.3\", --port, \"1\"]\n");
        deps_pk(&r.join("conf"));
        let (mut er, mut why, mut all) = (0, String::new(), Vec::new());
        for step in 1..=5 {
            match step {
                1 => {
                    wr(&sm.join("src/mcp/h.yaml"), "type: http\nurl: [x\n");
                    wr(&sm.join("src/mcp/a.yaml"), "command: [x\n");
                    smy("h, a, \"mine ghost2\", \"m*\"");
                }
                2 => {
                    wr(&sm.join("src/mcp/a.yaml"), "command: node\n");
                    smy("pk, a");
                }
                3 => {
                    wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\nadded: [x\n", ps(&sm.join("src"))));
                    smy("a, ghost");
                }
                4 => {
                    wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&sm.join("src"))));
                    rm(&r.join("conf/store"));
                    wr(&r.join("conf/store"), "x\n");
                    smy("h, a");
                }
                _ => {
                    rm(&r.join("conf/store"));
                    wr(&r.join("home/.claude.json"), "{\"mcpServers\": [1,\n");
                    wr(&sm.join("src/mcp/a.yaml"), "command: node2\n");
                }
            }
            let x = sync(s, &sm, "conf", None, "sm.fall", if step == 4 { &["--force"] } else { &[] });
            let f = smf(&r);
            all.extend_from_slice(&x);
            all.extend_from_slice(&f);
            if !(s.g.eq("sm", &x) & s.g.eq("smf", &f)) {
                er += 1;
                why += &format!("\n  kit sync odd mcp step {step}:{}", s.g.take());
            }
        }
        let no: Vec<&str> = ["h.yaml:2:", "mcp ghost2 not found", "mcp-deps/pk/node_modules/@x/pk/cli.js", "沒辦法複製 mcp a 到", "json.awk:", "沒辦法更新"].into_iter().filter(|w| !has(&all, w)).collect();
        t.check(
            "kit sync: MCP bash says its own way (a yaml error at each read, names split and globbed, a package kit installed, machine.yaml with an error, kit's store a file, a ~/.claude.json json.awk refuses): kit-rs the same, never bash's",
            er == 0 && !fell(s, "sm.fall", "sync-mcp") && no.is_empty(),
            &[&why, &format!("no: {no:?}")],
        );
        wr(&r.join("home/.claude.json"), "{}\n");
    }

    // ---------- kit sync's skills (rs/src/sync_skills.rs: skills_plan, sync_skills, backup_skill, link_deps) ----------
    fn skills(s: &mut S, t: &mut Ctx) {
        let sk = s.p("sk");
        let (src, r) = (sk.join("src/skills"), sk.join("r"));
        wr(&s.p("sk.fall"), "");
        wr(&src.join("s1/SKILL.md"), "---\nname: s1\ndescription: one\n---\n");
        wr(&src.join("s1/run.py"), "print(1)\n");
        wr(&src.join("s1/__pycache__/run.pyc"), "x\n");
        let two = "---\nname: s2\ndescription: two\n---\n";
        for n in ["s2", "f1", "dp"] {
            wr(&src.join(n).join("SKILL.md"), two);
        }
        wr(&src.join("dp/package.json"), "{\"dependencies\": {\"x\": \"1\"}}\n");
        wr(&src.join("dp/requirements.txt"), "req==1\n");
        let sky = |m: &str| wr(&sk.join("src/kit.yaml"), format!("name: sk\nrequired:\n  skills: [{m}]\n"));
        for d in ["home/.omp/agent", "home/.claude/skills/s2", "home/.claude/skills/f1", "conf/deps/dp/node_modules", "conf/deps/dp/.kit-src", "conf/pydeps/dp/venv/bin", "conf/pydeps/dp/.kit-src"] {
            md(&r.join(d));
        }
        wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&sk.join("src"))));
        wr(&r.join("home/.claude/skills/s2/old.txt"), "mine\n");
        let f1 = r.join("home/.claude/skills/f1");
        wr(&f1.join("x"), "own\n");
        t.git(&f1, &["init", "-q"]);
        t.git(&f1, &["add", "x"]);
        std::fs::copy(src.join("dp/package.json"), r.join("conf/deps/dp/.kit-src/package.json")).unwrap();
        std::fs::copy(src.join("dp/requirements.txt"), r.join("conf/pydeps/dp/.kit-src/requirements.txt")).unwrap();
        exe(&r.join("conf/pydeps/dp/venv/bin/python"), "#!/bin/sh\n");
        let skf = |r: &Path| -> Vec<u8> {
            let mut o = ts(&wsub(ls_lr(r, &["home/.claude/skills", "home/.agents/skills", "conf/backups"]).as_bytes(), r));
            o.extend(grep_v(&wsub(&rd(&r.join("conf/state.tsv")), r), VS));
            o
        };
        let go = |s: &mut S, args: &[&str]| ts(&sync(s, &sk, "conf", None, "sk.fall", args));
        let (mut er, mut why, mut all) = (0, String::new(), Vec::new());
        for step in 1..=5 {
            match step {
                1 => sky("s1, s2, f1, dp, ghost"),
                2 => {
                    add(&r.join("home/.claude/skills/s1/SKILL.md"), "mod\n");
                    add(&src.join("s2/SKILL.md"), "v2\n");
                }
                4 => {
                    add(&r.join("home/.claude/skills/s1/SKILL.md"), "mod2\n");
                    if r.join("home/.agents/skills/s1").is_dir() {
                        add(&r.join("home/.agents/skills/s1/SKILL.md"), "mod\n");
                    }
                    sky("f1, dp");
                }
                _ => {}
            }
            let x = go(s, if step == 3 { &["--force"] } else { &[] });
            all.extend_from_slice(&x);
            let f = skf(&r);
            if !(s.g.eq("sk", &x) & s.g.eq("skf", &f)) {
                er += 1;
                why += &format!("\n  kit sync skills step {step}:{}", s.g.take());
            }
        }
        let lk = |p: &str| std::fs::symlink_metadata(r.join(p)).is_ok_and(|m| m.file_type().is_symlink());
        let no: Vec<&str> = ["不是 kit 放的：備份在", "已經存在，不是 kit 放的", "被手動改過，跳過", "你改過的 skill s1 備份在", "沒有刪", "removed skill s2", "skill ghost not found"].into_iter().filter(|w| !has(&all, w)).collect();
        t.check(
            "kit sync: skills by kit-rs, the same as bash's (add, takeover, foreign, missing, modified, update, --force's replace, keep, remove, the packages linked)",
            er == 0 && !fell(s, "sk.fall", "sync-skills") && no.is_empty() && lk("home/.claude/skills/dp/node_modules") && lk("home/.claude/skills/dp/.venv") && !r.join("home/.claude/skills/s1/__pycache__").exists(),
            &[&why, &format!("no: {no:?}")],
        );
        // names bash's for splits and globs (a blank; s* matched against the files here), one out of the skills folder (not found),
        // then a skills folder kit cannot make (mkdir's and cp's own words): kit-rs the same as bash
        let (mut er, mut why) = (0, String::new());
        for step in 1..=2 {
            if step == 1 {
                sky("\"s1 s2\", \"s*\", \"../skills/s2\", \"-x\"");
            } else {
                sky("dp");
                rm(&r.join("home/.agents"));
                wr(&r.join("home/.agents"), "x\n");
            }
            let x = go(s, &[]);
            all.extend_from_slice(&x);
            let f = skf(&r);
            if !(s.g.eq("sk", &x) & s.g.eq("skf", &f)) {
                er += 1;
                why += &format!("\n  kit sync odd skills step {step}:{}", s.g.take());
            }
        }
        rm(&r.join("home/.agents"));
        t.check(
            "kit sync: skill names with a blank or * (split, globbed as bash's for), one out of the skills folder (not found), a skills folder kit cannot make: kit-rs, the same as bash",
            er == 0 && !fell(s, "sk.fall", "sync-skills") && has(&all, "skill ../skills/s2 not found") && has(&all, "沒辦法複製 skill dp 到"),
            &[&why],
        );
        // a skills folder kit cannot write in, the old skills in it ones it can: never touched, said, tried again when kit can write
        // there; one not wanted any more the same. root writes there anyway: skipped
        if root() {
            println!("kit sync, a skills folder it cannot write in: root writes anyway, skipped");
            return;
        }
        for n in ["s3", "s4"] {
            wr(&src.join(n).join("SKILL.md"), format!("---\nname: {n}\ndescription: d\n---\n"));
        }
        let (sd, st) = (r.join("home/.claude/skills"), r.join("conf/state.tsv"));
        let s3 = sd.join("s3");
        let line = |p: &Path, pre: &str| rds(p).lines().find(|l| l.starts_with(pre)).map(String::from);
        let (mut er, mut why, mut h3) = (0, String::new(), None);
        for step in 1..=3 {
            match step {
                1 => sky("dp, s3, s4"),
                2 => {
                    add(&src.join("s3/SKILL.md"), "v2\n");
                    sky("dp, s3");
                    chmod(&sd, 0o555);
                }
                _ => chmod(&sd, 0o755),
            }
            let x = go(s, &[]);
            all.extend_from_slice(&x);
            let f = skf(&r);
            if !(s.g.eq("sk", &x) & s.g.eq("skf", &f)) {
                er += 1;
                why += &format!("\n  kit sync skills, a folder it cannot write in, step {step}:{}", s.g.take());
            }
            let stl = rds(&st);
            let ok = match step {
                1 => {
                    h3 = line(&st, "skill\ts3\t");
                    true
                }
                2 => s3.join("SKILL.md").is_file() && !rds(&s3.join("SKILL.md")).contains("v2") && h3.as_ref().is_some_and(|h| stl.lines().any(|l| l == h)) && sd.join("s4/SKILL.md").is_file() && line(&st, "skill\ts4\t").is_some(),
                _ => rds(&s3.join("SKILL.md")).contains("v2") && !s3.join("s3").exists() && line(&st, "skill\ts3\t").is_some() && !h3.as_ref().is_some_and(|h| stl.lines().any(|l| l == h)) && !sd.join("s4").exists() && line(&st, "skill\ts4\t").is_none(),
            };
            if !ok {
                er += 1;
                why += &format!("\n  step {step}: not as it should be");
            }
        }
        t.check(
            "kit sync: a skills folder kit cannot write in, the old skill in it one it can: left as it was (not emptied, not <name>/<name>, state.tsv the same), said (one not wanted any more too), updated once kit can write there; kit-rs the same as bash",
            er == 0 && !fell(s, "sk.fall", "sync-skills") && has(&all, "沒辦法刪掉舊的 skill s3（W/home/.claude/skills），沒有更新") && has(&all, "沒辦法刪掉 skill s4（W/home/.claude/skills）"),
            &[&why],
        );
    }

    // ---------- kit sync's instruction files (rs/src/sync_files.rs: apply_rules, set_rules, replace_block) ----------
    fn rules(s: &mut S, t: &mut Ctx) {
        let ru = s.p("ru");
        let r = ru.join("r");
        let c = r.join("my conf");
        wr(&s.p("ru.fall"), "");
        wr(&ru.join("src/rules/r1.md"), "# one\nno new line at the end");
        wr(&ru.join("src/rules/r2.md"), "# two\n\n");
        wr(&ru.join("src/skills/py/SKILL.md"), "---\nname: py\ndescription: p\n---\n");
        wr(&ru.join("src/skills/py/requirements.txt"), "req==1\n");
        let ruy = |a: &str, b: &str| wr(&ru.join("src/kit.yaml"), format!("name: ru\nrequired:\n  rules: [{a}]\n  skills: [{b}]\n"));
        md(&r.join("home/.omp/agent"));
        wr(&c.join("machine.yaml"), format!("sources:\n  - {}\n", ps(&ru.join("src"))));
        wr(&r.join("home/.claude/CLAUDE.md"), "mine\r\n\r\n");
        wr(&r.join("home/.codex/AGENTS.md"), "own\n<!-- agentkit:begin (managed by kit, do not edit) -->\nx\n");
        wr(&c.join("pydeps/py/.kit-src/requirements.txt"), "req==1\n");
        exe(&c.join("pydeps/py/venv/bin/python"), "#!/bin/sh\n");
        let ruf = |r: &Path| -> Vec<u8> {
            let mut o = Vec::new();
            for f in ["home/.claude/CLAUDE.md", "home/.codex/AGENTS.md", "home/.omp/agent/AGENTS.md", "my conf/store/rules/r1.md"] {
                o.extend_from_slice(format!("== {f}\n").as_bytes());
                if r.join(f).is_file() {
                    o.extend(od_c(&wsub(&rd(&r.join(f)), r)));
                }
            }
            o
        };
        let (mut er, mut why, mut all) = (0, String::new(), Vec::new());
        for step in 1..=4 {
            match step {
                1 => ruy("r1, r2, ghost", "py"),
                2 => wr(&r.join("home/.codex/AGENTS.md"), "own\n"),
                3 => ruy("r2", ""),
                _ => ruy("", ""),
            }
            let x = sync(s, &ru, "my conf", None, "ru.fall", &[]);
            let f = ruf(&r);
            if !(s.g.eq("ru", &x) & s.g.eq("ruf", &f)) {
                er += 1;
                why += &format!("\n  kit sync rules step {step}:{}", s.g.take());
            }
            if step == 1 {
                all = x;
            }
        }
        t.check(
            "kit sync: CLAUDE.md, Codex's and omp's AGENTS.md by kit-rs, the same as bash's (import with a blank in the path, inline, the python line, CRLF, a begin with no end, a rule missing, taken out)",
            er == 0 && !fell(s, "ru.fall", "sync-") && has(&all, "找不到結束標記") && has(&all, "rule ghost not found") && !r.join("home/.omp/agent/AGENTS.md").exists(),
            &[&why, &lossy(&all)],
        );
        // what bash says there in the shell's or yaml.awk's own way: kit-rs's own words; the exit code (the gold: its last line) and
        // the files the same, never bash's
        let rum = |more: &str| wr(&c.join("machine.yaml"), format!("sources:\n  - {}\n{more}", ps(&ru.join("src"))));
        let (mut er, mut why) = (0, String::new());
        for step in 1..=3 {
            match step {
                1 => {
                    ruy("r1", "py");
                    rum("added: [x\n");
                }
                2 => {
                    rum("");
                    ruy("r2", "\"p y\", \"p*\"");
                }
                _ => {
                    ruy("r1", "");
                    chmod(&r.join("home/.claude"), 0o555);
                }
            }
            let x = sync(s, &ru, "my conf", None, "ru.fall", &[]);
            let f = ruf(&r);
            let y = s.g.next("ru");
            if !((last_line(&x) == last_line(&y)) & s.g.eq("ruf", &f)) {
                why += &format!("\n  exit: {} (bash's: {})", lossy(&last_line(&x)), lossy(&last_line(&y)));
                er += 1;
                why += &format!("\n  kit sync rules (own words) step {step}:{}", s.g.take());
            }
            let writable = std::fs::metadata(r.join("home/.claude")).is_ok_and(|m| perm(&m) & 0o200 != 0) || root();
            let ok = match step {
                1 => has(&x, "machine.yaml:3:"),
                3 => writable || has(&x, "沒辦法寫 W/home/.claude/CLAUDE.md"),
                _ => true,
            };
            if !ok {
                er += 1;
                why += &format!("\n  step {step}: {}", lossy(&x));
            }
        }
        chmod(&r.join("home/.claude"), 0o755);
        t.check(
            "kit sync's rules and settings.json where bash says the shell's or yaml.awk's words (machine.yaml with an error, names split and globbed, a folder it cannot write in): kit-rs's own words, bash's exit code and files, never bash's",
            er == 0 && !fell(s, "ru.fall", "sync-"),
            &[&why],
        );
    }

    // ---------- kit sync's Codex config.toml (rs/src/sync_codex.rs) ----------
    fn codex(s: &mut S, t: &mut Ctx) {
        let cx = s.p("cx");
        let r = cx.join("r");
        wr(&s.p("cx.fall"), "");
        wr(&cx.join("src/mcp/a.yaml"), "command: node\nargs: [\"${HOME}/a.js\", \"--t=${TOKEN}\"]\nenv:\n  TOKEN: \"${TOKEN}\"\n  X: \"a${OTHER}\"\n  P: plain\n");
        wr(&cx.join("src/mcp/h.yaml"), "type: http\nurl: https://e.example/mcp\nheaders:\n  Authorization: \"Bearer ${T}\"\n  X-Key: \"${K}\"\n  X-Lit: v\n  X-Mix: \"a${B}\"\n");
        wr(&cx.join("src/mcp/s.yaml"), "type: sse\nurl: https://e.example/s\n");
        wr(&cx.join("src/mcp/own.yaml"), "command: own\n");
        let cxy = |m: &str, more: &str| wr(&cx.join("src/kit.yaml"), format!("name: cx\n{more}required:\n  mcps: [{m}]\n  tools:\n    deny: [mcp__a__danger, \"mcp__a__two three\", Read]\n"));
        let ct = r.join("home/.codex/config.toml");
        wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&cx.join("src"))));
        wr(&r.join("home/.agents/skills/zz/SKILL.md"), "---\nname: zz\ndescription: not kit's\n---\n");
        wr(&r.join("proj/.agentkit"), "mcp:a\n");
        wr(&r.join("conf/dirs"), format!("{}\n", ps(&r.join("proj"))));
        wr(&ct, "model = \"x\"\n\n[mcp_servers.own]\ncommand = \"mine\"\n\n# agentkit:begin (managed by kit, do not edit)\n[mcp_servers.old]\ncommand = \"o\"\n\n[projects.\"/x\"]\ntrust_level = \"trusted\"\n# agentkit:end\n");
        let cxf = |r: &Path| -> Vec<u8> {
            let mut o = Vec::new();
            for f in ["home/.codex/config.toml", "conf/codex-block.toml", "conf/state.tsv"] {
                o.extend_from_slice(format!("== {f}\n").as_bytes());
                if r.join(f).is_file() {
                    let b = grep_v(&wsub(&rd(&r.join(f)), r), VS);
                    let b: Vec<&[u8]> = b.split_inclusive(|&c| c == b'\n').filter(|l| !l.windows(5).any(|w| w == b":ver\t")).collect();
                    o.extend(home_in(&b.concat(), &["a", "pk"], true));
                }
            }
            // (ls -d's: the folder, or its words when there is none)
            let n = r.join("conf/notes");
            let l = std::process::Command::new("ls").arg("-d").arg(&n).output().map(|x| [x.stdout, x.stderr].concat()).unwrap_or_default();
            o.extend(wsub(&l, r));
            o
        };
        // (5: names bash's for splits and globs or grep -E and sed read as a pattern, an MCP yaml with an error, a package kit
        // installed for one, a deny rule with * in it; 6: machine.yaml with an error, its errors said at each of bash's reads)
        wr(&cx.join("src/mcp/a.b.yaml"), "command: z\n");
        wr(&cx.join("src/mcp/bad.yaml"), "command: [x\n");
        wr(&cx.join("src/mcp/pk.yaml"), "command: npx\nargs: [-y, \"@x/pk@1.2.3\"]\n");
        deps_pk(&r.join("conf"));
        let (mut er, mut why, mut all) = (0, String::new(), Vec::new());
        for step in 1..=6 {
            match step {
                1 => cxy("a, h, s, own, ghost", "compact: 70\n"),
                2 => add(&ct, "model_post_turn_compact_threshold_percent = 50\nproject_root_markers = [\".git\"]\n[sandbox_workspace_write]\nwritable_roots = []\n"),
                3 => {
                    cxy("h", "");
                    add(&ct, "[projects.\"/y\"]\ntrust_level = \"trusted\"\n");
                }
                4 => {
                    cxy("", "");
                    wr(&r.join("conf/dirs"), "");
                    let k: String = rds(&ct).lines().filter(|l| !l.contains("agentkit:end")).map(|l| format!("{l}\n")).collect();
                    wr(&ct, k);
                }
                5 => {
                    wr(&cx.join("src/kit.yaml"), "name: cx\nrequired:\n  mcps: [\"a.b\", \"own x\", pk, bad, \"g*\"]\n  tools:\n    deny: [\"mcp__pk__t*\", \"mcp__a.b__q r\", \"mcp__aXb__s\"]\n");
                    wr(&ct, "model = \"x\"\n");
                }
                _ => wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\nadded: [x\n", ps(&cx.join("src")))),
            }
            let x = sync(s, &cx, "conf", None, "cx.fall", &[]);
            let f = cxf(&r);
            if !(s.g.eq("cx", &x) & s.g.eq("cxf", &f)) {
                er += 1;
                why += &format!("\n  kit sync codex step {step}:{}", s.g.take());
            }
            all.extend_from_slice(&x);
            if step == 1 {
                let (b, c) = (rds(&r.join("conf/codex-block.toml")), rds(&ct));
                let ok = b.contains("disabled_tools = [\"danger\", \"two\", \"three\"]")
                    && b.contains("name = \"zz\"")
                    && c.lines().any(|l| l.starts_with("env_http_headers = { X-Key = \"K\" }"))
                    && c.lines().any(|l| l.starts_with("env_vars = [\"TOKEN\"]"))
                    && b.contains("trust_level")
                    && c.lines().next().is_some_and(|l| l.contains("top:begin"));
                if !ok {
                    er += 1;
                    why += "\n  step 1: config.toml or codex-block.toml not as it should be";
                }
            }
        }
        let no: Vec<&str> = ["bad.yaml:1:", "machine.yaml:3:", "搬到那段外面", "已經有自己的 mcp_servers.own", "不能用 SSE", "找不到結束標記", "model_post_turn_compact_threshold_percent：kit 不動它", "project_root_markers：請自己加上"].into_iter().filter(|w| !has(&all, w)).collect();
        t.check(
            "kit sync: Codex's config.toml by kit-rs, the same as bash's (stdio, http, sse, yours, a deny, trust, sandbox, a skill off, compact, Codex's tables moved out, a begin with no end; names split, globbed, read as patterns, a yaml error, a package kit installed, machine.yaml with an error)",
            er == 0 && !fell(s, "cx.fall", "sync-codex") && rds(&r.join("conf/codex-block.toml")).contains("mcp-deps/pk") && no.is_empty(),
            &[&why, &format!("no: {no:?}")],
        );
    }

    // ---------- kit sync's hooks for Codex and omp (rs/src/sync_hooks.rs) ----------
    fn hooks(s: &mut S, t: &mut Ctx) {
        let hx = s.p("hx");
        let (r, bin) = (hx.join("r"), hx.join("bin"));
        wr(&s.p("hx.fall"), "");
        wr(&hx.join("src/rules/r.md"), "r\n"); // (a source with no items: bash's ver_scan has no rows file)
        exe(&bin.join("codex"), "#!/bin/sh\n[ \"$1\" = app-server ] || exit 1\nwhile IFS= read -r l; do case $l in *'\"id\":2'*) s=untrusted; [ -f \"$HOME/trusted\" ] && s=trusted; printf '{\"id\":2,\"result\":{\"data\":[{\"hooks\":[{\"key\":\"a\",\"source\":\"user\",\"command\":\"x sync --hook\",\"trustStatus\":\"%s\"}]}]}}\\n' $s;; esac; done\n");
        exe(&bin.join("omp"), "#!/bin/sh\nf=$HOME/.omp/agent/config.yml; echo \"omp $*\" >> $HOME/omp.log\ncase $2 in set) printf \"compaction:\\n  thresholdPercent: %s\\n\" \"$4\" > $f;; reset) rm -f $f;; esac\n");
        let hxy = |more: &str| wr(&hx.join("src/kit.yaml"), format!("name: hx\n{more}required:\n  tools:\n    deny: [mcp__a__x, Read]\n"));
        md(&r.join("home/.codex"));
        md(&r.join("home/.omp/agent"));
        wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&hx.join("src"))));
        let hxf = |r: &Path| cat(r, &["home/.codex/hooks.json", "home/.omp/agent/hooks/pre/kit.js", "home/.omp/agent/config.yml", "home/omp.log", "conf/ctx/required-deny.txt", "conf/state.tsv"], VS);
        let (mut er, mut why, mut all) = (0, String::new(), Vec::new());
        for step in 1..=6 {
            match step {
                1 => hxy("compact: 70\n"),
                2 => wr(&r.join("home/trusted"), ""),
                3 => {
                    wr(&r.join("home/.omp/agent/config.yml"), "compaction:\n  thresholdPercent: 50\n");
                    wr(&r.join("home/.omp/agent/hooks/pre/kit.js"), "// mine\n");
                    hxy("compact: 60\n");
                }
                4 => {
                    hxy("");
                    rm(&r.join("home/.omp/agent/hooks/pre/kit.js"));
                    rm(&r.join("home/.omp/agent/config.yml"));
                }
                5 => {
                    wr(&hx.join("src/kit.yaml"), "name: hx\nrequired:\n  tools:\n    deny: [a\n");
                    wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\nadded: [x\n", ps(&hx.join("src"))));
                    wr(&r.join("home/.omp/agent/config.yml"), "compaction: [x\n");
                }
                _ => {
                    hxy("");
                    wr(&r.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&hx.join("src"))));
                    rm(&r.join("home/.omp/agent/config.yml"));
                    wr(&r.join("home/.codex/hooks.json"), "{\"hooks\": [1,\n");
                    // (sed -i.o '/^hook\.codex\t/d')
                    let st = r.join("conf/state.tsv");
                    let b = rd(&st);
                    wr(&r.join("conf/state.tsv.o"), &b);
                    wr(&st, grep_v(&b, &["hook.codex\t"]));
                }
            }
            let x = sync(s, &hx, "conf", Some(&bin), "hx.fall", &[]);
            // (5: yaml.awk's words, kit-rs's wanted says them in its own order: the set of them, the rest as it is)
            let ok = if step == 5 {
                let y = s.g.next("hx");
                let ys = |b: &[u8]| {
                    let mut v: Vec<Vec<u8>> = trim(b).split(|&c| c == b'\n').filter(|l| l.starts_with(b"yaml: ")).map(|l| l.to_vec()).collect();
                    v.sort();
                    v.dedup();
                    v
                };
                let ok = ys(&x) == ys(&y) && lines_with(&x, "yaml: ", false) == lines_with(&y, "yaml: ", false);
                if !ok {
                    why += &format!("\n  step 5: kit-rs {} / bash {}", lossy(&x), lossy(&y));
                }
                ok
            } else {
                s.g.eq("hx", &x)
            };
            let f = hxf(&r);
            if !(ok & s.g.eq("hxf", &f)) {
                er += 1;
                why += &format!("\n  kit sync hooks step {step}:{}", s.g.take());
            }
            all.extend_from_slice(&x);
            if step == 1 && !(rds(&r.join("home/.codex/hooks.json")).contains("codex-guard") && rds(&r.join("home/.omp/agent/hooks/pre/kit.js")).contains("\"mcp__a__x\", \"Read\"") && r.join("conf/notes/pending/codex-hooks").is_file()) {
                er += 1;
                why += "\n  step 1: hooks.json, kit.js or the question not there";
            }
        }
        let no: Vec<&str> = ["在 Codex 打 /hooks", "是你自己的檔", "已經有自己的 compaction.thresholdPercent（50）", "config.yml:1:", "kit.yaml:4:", "json.awk:", "沒辦法更新 W/home/.codex/hooks.json"].into_iter().filter(|w| !has(&all, w)).collect();
        t.check(
            "kit sync: Codex's hooks.json, its trust, omp's hook and compact by kit-rs, the same as bash's (new, trusted, your own kit.js, your own compact; yaml errors, a hooks.json json.awk refuses)",
            er == 0 && !fell(s, "hx.fall", "sync-hooks") && no.is_empty() && !r.join("conf/notes/pending/codex-hooks").exists(),
            &[&why, &format!("no: {no:?}")],
        );
    }

    // ---------- kit sync's plugins (rs/src/sync_plugins.rs) ----------
    fn plugins(s: &mut S, t: &mut Ctx) {
        let px = s.p("px");
        let (r, bin) = (px.join("r"), px.join("bin"));
        wr(&s.p("px.fall"), "");
        wr(&px.join("src/rules/r.md"), "r\n");
        wr(&px.join("src/plugins/p1/.claude-plugin/plugin.json"), "{\"name\": \"p1\"}\n");
        wr(&px.join("src/plugins/p1/.claude-plugin/__pycache__/a.pyc"), "x\n");
        wr(&px.join("src/plugins/bad/.claude-plugin/plugin.json"), "{\"name\": \"bad\"}\n");
        for tool in ["claude", "omp"] {
            exe(&bin.join(tool), format!("#!/bin/sh\necho \"{tool} $*\" >> \"$HOME/tools.log\"\ncase \"$*\" in *\"install bad@kit\"*) echo \"Error one\"; echo; echo \"  \"; echo \"Error two\" >&2; exit 1;; esac\n"));
        }
        let pxy = |m: &str| wr(&px.join("src/kit.yaml"), format!("name: px\nrequired:\n  plugins: [{m}]\n"));
        md(&r.join("home/.claude/plugins/cache/kit"));
        let my = format!("sources:\n  - {}\n", ps(&px.join("src")));
        wr(&r.join("conf/machine.yaml"), &my);
        // (claude --version left out: bash asks it once a kit, each kit-rs part that needs it once more)
        let pxf = |r: &Path| -> Vec<u8> {
            let mut o: Vec<u8> = g::find_sorted(&r.join("conf/plugins")).iter().map(|l| format!("conf/plugins{}\n", &l[1..])).collect::<String>().into_bytes();
            for f in ["conf/plugins/.claude-plugin/marketplace.json", "conf/plugins/.agents/plugins/marketplace.json"] {
                o.extend(rd(&r.join(f)));
            }
            o.extend(rds(&r.join("home/tools.log")).lines().filter(|l| *l != "claude --version").map(|l| format!("{l}\n")).collect::<String>().bytes());
            let st = grep_v(&rd(&r.join("conf/state.tsv")), VS);
            o.extend(st.split_inclusive(|&c| c == b'\n').filter(|l| !l.windows(5).any(|w| w == b":ver\t")).collect::<Vec<_>>().concat());
            wsub(&o, r)
        };
        let (mut er, mut why, mut all) = (0, String::new(), Vec::new());
        for step in 1..=6 {
            match step {
                1 => pxy("p1, bad, ghost"),
                2 => wr(&px.join("src/plugins/p1/x.txt"), "more\n"),
                3 => pxy(""),
                4 => pxy("\"p1 ghost2\", \"g*\""),
                5 => {
                    pxy("p1, ghost");
                    wr(&r.join("conf/machine.yaml"), format!("{my}added: [x\n"));
                }
                _ => {
                    pxy("");
                    wr(&r.join("conf/machine.yaml"), &my);
                    wr(&r.join("proj/.agentkit"), "plugin:p1\n");
                    wr(&r.join("conf/dirs"), format!("{}\n", ps(&r.join("proj"))));
                }
            }
            let x = sync(s, &px, "conf", Some(&bin), "px.fall", &[]);
            let f = pxf(&r);
            if !(s.g.eq("px", &x) & s.g.eq("pxf", &f)) {
                er += 1;
                why += &format!("\n  kit sync plugins step {step}:{}", s.g.take());
            }
            all.extend_from_slice(&x);
        }
        let no: Vec<&str> = ["plugin p1 → claude", "plugin ghost not found", "claude plugin install bad@kit 沒成功：Error one Error two", "removed plugin p1 ← omp", "plugin ghost2 not found", "machine.yaml:3:"].into_iter().filter(|w| !has(&all, w)).collect();
        t.check(
            "kit sync: plugins by kit-rs, the same as bash's (copied, the marketplace, installed in Claude and omp, one failing, one missing, changed, taken out; names split and globbed, machine.yaml with an error, a folder's own)",
            er == 0 && !fell(s, "px.fall", "sync-plugins") && no.is_empty() && r.join("conf/plugins/p1").is_dir(),
            &[&why, &format!("no: {no:?}")],
        );
    }
}
mod e {
    //! kit sync's parts by kit-rs (tests/sh/rs.sh's second half): only-through-kit, Claude's MCP, its end, the parts kit-rs once
    //! gave back, Codex installing a plugin, kit-rs killed after its N-th file, a crash's leftovers, kit-rs crashing, the version
    //! record and kit init, folders with their own, kit sync itself. Bash's side: its gold (s.g); the state lists in the old
    //! section's own form (ls -l and ls -R: the system's ls, as the old section ran it)
    use super::*;
    use crate::ctx::Ctx;

    /// lines of S that start with none of PRE and hold none of HAS (grep -v)
    fn filt(s: &[u8], pre: &[&str], hs: &[&str]) -> Vec<u8> {
        let mut o = Vec::new();
        for l in s.split_inclusive(|&c| c == b'\n') {
            if !pre.iter().any(|p| l.starts_with(p.as_bytes())) && !hs.iter().any(|h| has(l, h)) {
                o.extend_from_slice(l);
            }
        }
        o
    }
    /// grep -v … FILE in DIR: its lines, or grep's words for a file that is not there
    fn grep_v_file(dir: &Path, f: &str, pre: &[&str], hs: &[&str]) -> Vec<u8> {
        match std::fs::read(dir.join(f)) {
            Ok(b) => filt(&b, pre, hs),
            Err(_) => format!("grep: {f}: No such file or directory\n").into_bytes(),
        }
    }
    /// cat FILE in DIR (2>&1): it, or cat's words for one that is not there
    fn cat_e(dir: &Path, f: &str) -> Vec<u8> {
        std::fs::read(dir.join(f)).unwrap_or_else(|_| format!("cat: {f}: No such file or directory\n").into_bytes())
    }
    /// the system's ls ARGS in DIR, 2>&1 (the old state lists' own form)
    fn ls(s: &mut S, dir: &Path, args: &[&str]) -> R {
        s.x(Path::new("ls"), dir, &[], args, How::Both, None)
    }
    fn git(d: &Path, a: &[&str]) {
        let st = Command::new("git").arg("-C").arg(d).args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(a).stdout(Stdio::null()).stderr(Stdio::null()).status();
        assert!(st.is_ok_and(|s| s.success()), "git {a:?} in {}", d.display());
    }
    fn skill(d: &Path, n: &str) {
        wr(&d.join(n).join("SKILL.md"), format!("---\nname: {n}\ndescription: d\n---\n"));
    }
    /// ( cd T && [PATH=BIN:$PATH] HOME=HOME AGENTKIT_CONFIG=CONF [KIT_RS_LOG=FALL] EXTRA kit ARGS 2>&1; echo ".$?" ) | sed "s#W_OF#W#g"
    #[allow(clippy::too_many_arguments)]
    fn kit(s: &mut S, home: &Path, conf: &Path, bin: Option<&Path>, fall: Option<&Path>, w_of: &Path, extra: &[(&str, &str)], args: &[&str]) -> Vec<u8> {
        let (h, c) = (ps(home), ps(conf));
        let f = fall.map(ps);
        let p = bin.map(|b| format!("{}:{}", ps(b), s.path));
        let mut e = vec![("HOME", h.as_str()), ("AGENTKIT_CONFIG", c.as_str())];
        if let Some(f) = &f {
            e.push(("KIT_RS_LOG", f.as_str()));
        }
        if let Some(p) = &p {
            e.push(("PATH", p.as_str()));
        }
        e.extend_from_slice(extra);
        let t = s.t.clone();
        wsub(&s.k(&t, &e, args).dot_rc(), w_of)
    }
    fn last_line(s: &[u8]) -> &[u8] {
        trim(s).rsplit(|&c| c == b'\n').next().unwrap_or(b"")
    }
    fn lines(s: &[u8]) -> Vec<&[u8]> {
        let s = trim(s);
        if s.is_empty() {
            vec![]
        } else {
            s.split(|&c| c == b'\n').collect()
        }
    }
    /// ysame: yaml.awk's words, sorted, once each; noy: the rest
    fn ysame(s: &[u8]) -> Vec<u8> {
        let mut v: Vec<&[u8]> = lines(s).into_iter().filter(|l| l.starts_with(b"yaml: ")).collect();
        v.sort();
        v.dedup();
        v.join(&b'\n')
    }
    fn noy(s: &[u8]) -> Vec<u8> {
        lines(s).into_iter().filter(|l| !l.starts_with(b"yaml: ")).collect::<Vec<_>>().join(&b'\n')
    }
    /// sed 's/kit-mcp-[0-9a-f]*/kit-mcp-X/g' (FIRST: only the first of each line)
    fn kitmcp(s: &[u8], first: bool) -> Vec<u8> {
        let mut o = Vec::new();
        for l in s.split_inclusive(|&c| c == b'\n') {
            let mut done = false;
            let mut i = 0;
            while i < l.len() {
                if !(first && done) && l[i..].starts_with(b"kit-mcp-") {
                    o.extend_from_slice(b"kit-mcp-X");
                    i += 8;
                    while i < l.len() && (l[i].is_ascii_digit() || (b'a'..=b'f').contains(&l[i])) {
                        i += 1;
                    }
                    done = true;
                } else {
                    o.push(l[i]);
                    i += 1;
                }
            }
        }
        o
    }
    /// per line, the first PRE and the digits after it: PRE then H (sed "s/PRE[0-9]*/PREH/")
    fn first_num(s: &[u8], pre: &str) -> Vec<u8> {
        let p = pre.as_bytes();
        let mut o = Vec::new();
        for l in s.split_inclusive(|&c| c == b'\n') {
            match l.windows(p.len()).position(|w| w == p) {
                Some(i) => {
                    let mut j = i + p.len();
                    while j < l.len() && l[j].is_ascii_digit() {
                        j += 1;
                    }
                    o.extend_from_slice(&l[..i + p.len()]);
                    o.push(b'H');
                    o.extend_from_slice(&l[j..]);
                }
                None => o.extend_from_slice(l),
            }
        }
        o
    }
    /// LC_ALL=C comm -23 A B: the lines of A not in B (both as sets of lines)
    fn missing<'a>(a: &'a [u8], b: &[u8]) -> Vec<&'a [u8]> {
        let bl = lines(b);
        lines(a).into_iter().filter(|l| !bl.contains(l)).collect()
    }
    fn fall_has(f: &Path, pre: &str) -> bool {
        rds(f).lines().any(|l| l.starts_with(pre))
    }
    /// "$RS" json-awk leaves FILE (2>/dev/null): its output, and whether it read it
    fn leaves(s: &mut S, f: &Path) -> R {
        let t = s.t.clone();
        s.r(&t, &[], &["json-awk", "leaves", &ps(f)], How::Out)
    }

    pub fn run(s: &mut S, t: &mut Ctx) {
        only_kit(s, t);
        claude_mcp(s, t);
        tail(s, t);
        fall_back(s, t);
        codex_plugin(s, t);
        killed(s, t);
        leftovers(s, t);
        crashing(s, t);
        ver(s, t);
        dirs(s, t);
        sync_itself(s, t);
    }

    // ---------- kit sync's only-through-kit (rs/src/sync_blocks.rs) ----------
    fn only_kit(s: &mut S, t: &mut Ctx) {
        let bx = s.p("bx");
        let fall = s.p("bx.fall");
        wr(&fall, "");
        wr(&bx.join("src/rules/r.md"), "r\n");
        wr(&bx.join("src/kit.yaml"), "name: bx\nrequired:\n  rules: [r]\n");
        exe(&bx.join("bin/omp"), "#!/bin/sh\necho \"omp $*\" >> \"$HOME/tools.log\"\n");
        let w = bx.join("r");
        let h = w.join("home");
        md(&w.join("conf"));
        md(&h.join(".claude/plugins"));
        md(&h.join(".omp/plugins"));
        md(&w.join("proj"));
        wr(&w.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&bx.join("src"))));
        skill(&h.join(".claude/skills"), "foreign");
        skill(&h.join(".claude/skills"), "two words");
        skill(&h.join(".codex/skills"), "cx1");
        skill(&h.join(".codex/skills/.system"), "sys");
        skill(&h.join(".agents/skills"), "ag");
        skill(&h.join(".omp/agent/skills"), "os");
        let p = w.join("proj");
        wr(&h.join(".claude.json"), format!("{{\"mcpServers\": {{\"mine\": {{\"command\": \"x\"}}}}, \"projects\": {{\"{}\": {{\"mcpServers\": {{\"pm\": {{}}}}}}}}}}\n", ps(&p)));
        wr(&h.join(".codex/config.toml"), "[mcp_servers.cm]\ncommand = \"x\"\n\n[plugins.\"p@other\"]\nenabled = true # on\n");
        wr(&h.join(".omp/agent/mcp.json"), "{\"mcpServers\": {\"om\": {\"command\": \"y\"}}, \"disabledServers\": [\"z\"]}\n");
        wr(&h.join(".omp/agent/config.yml"), "disabledExtensions:\n  - skill:old\nother: 1\n");
        wr(&h.join(".claude/plugins/installed_plugins.json"), "{\"plugins\": {\"x@mkt\": [{\"scope\": \"user\"}]}}\n");
        wr(&h.join(".omp/plugins/installed_plugins.json"), "{\"plugins\": {\"op@mkt\": [{\"enabled\": true}], \"off@mkt\": [{\"enabled\": false}]}}\n");
        skill(&p.join(".claude/skills"), "fs");
        skill(&p.join(".agents/skills"), "tr");
        wr(&p.join(".mcp.json"), "{\"mcpServers\": {\"fm\": {}}}\n");
        wr(&p.join(".codex/config.toml"), "[mcp_servers.pc]\ncommand = \"c\"\n");
        git(&p, &["init", "-q"]);
        git(&p, &["add", ".agents"]);
        git(&p, &["commit", "-qm", "x"]);
        wr(&w.join("conf/dirs"), format!("{}\n", ps(&p)));
        wr(&p.join(".agentkit"), "rule:r\n");
        let bxf = |w: &Path| {
            let mut o = files(w, &["home/.claude/settings.json", "proj/.claude/settings.local.json", "home/.codex/config.toml", "home/.omp/agent/config.yml", "home/.omp/agent/mcp.json", "home/tools.log", "conf/blocked.tsv"]);
            o.extend(wsub(&filt(&rd(&w.join("conf/state.tsv")), &["ver\t", "seen\t"], &[":ver\t"]), w));
            o
        };
        let (mut er, mut all, mut why) = (0, Vec::new(), String::new());
        for step in 1..=3 {
            if step == 2 {
                rm(&h.join(".claude/skills/foreign"));
                wr(&h.join(".omp/agent/mcp.json"), "{\"mcpServers\": {\"om\": {\"command\": \"y\"}}}\n");
                let c = rd(&h.join(".codex/config.toml"));
                wr(&h.join(".codex/config.toml.o"), &c); // (sed -i.o)
                let c = lossy(&c).lines().map(|l| if l == "[mcp_servers.cm]" { "[mcp_servers.cm2]\n".to_string() } else { format!("{l}\n") }).collect::<String>();
                wr(&h.join(".codex/config.toml"), c);
            }
            let x = kit(s, &h, &w.join("conf"), Some(&bx.join("bin")), Some(&fall), &w, &[], &["sync"]);
            let f = bxf(&w);
            if !(s.g.eq("bx", &x) & s.g.eq("bxf", &f)) {
                er += 1;
                why += &format!("\n  kit sync blocks step {step}:{}", s.g.take());
            }
            all.extend(x);
        }
        let bl = rds(&w.join("conf/blocked.tsv"));
        t.check(
            "kit sync: only-through-kit by kit-rs, the same as bash's (skills, MCP and plugins of each tool and a folder, a tracked one the company's, turned off, put back when gone)",
            er == 0 && !fall_has(&fall, "sync-") && ["已經讓工具不載入", "Claude skill foreign", "不用再擋", "Codex mcp cm"].iter().all(|x| has(&all, x)) && bl.contains("\tfs\t") && bl.contains("\tpc\t") && !bl.contains("\ttr\t"),
            &[&why, &lossy(&all), &bl, &rds(&fall)],
        );
    }

    // ---------- kit sync's MCP for Claude (rs/src/sync_cmcp.rs) ----------
    fn claude_mcp(s: &mut S, t: &mut Ctx) {
        let qx = s.p("qx");
        let fall = s.p("qx.fall");
        wr(&fall, "");
        wr(&qx.join("src/mcp/a.yaml"), "command: node\nargs: [a.js]\nenv:\n  T: \"${QX_TOKEN_UNSET}\"\n");
        wr(&qx.join("src/mcp/mine.yaml"), "command: m\n");
        wr(&qx.join("src/kit.yaml"), "name: qx\nrequired:\n  mcps: [a, mine]\n");
        exe(
            &qx.join("bin/claude"),
            "#!/bin/sh\n[ \"$1\" = --version ] && { cat \"$HOME/claude.ver\"; exit 0; }\necho \"claude $*\" >> \"$HOME/tools.log\"; f=$HOME/.claude/plugins/installed_plugins.json; mkdir -p \"${f%/*}\"\ncase \"$*\" in \"plugin install kit-mcp@kit\"*) echo '{\"plugins\": {\"kit-mcp@kit\": [{}]}}' > \"$f\";; \"plugin uninstall kit-mcp@kit\"*) echo '{\"plugins\": {}}' > \"$f\";; esac\n",
        );
        let w = qx.join("r");
        let (h, c) = (w.join("home"), w.join("conf"));
        md(&h.join(".claude"));
        md(&c);
        wr(&c.join("machine.yaml"), format!("sources:\n  - {}\n", ps(&qx.join("src"))));
        wr(&h.join(".claude.json"), "{\"mcpServers\": {\"mine\": {\"command\": \"own\"}}}\n");
        wr(&qx.join("src/mcp/pk.yaml"), "command: npx\nargs: [-y, \"@x/pk@1.2.3\"]\n");
        wr(&qx.join("src/mcp/b.yaml"), "command: [x\n");
        let d = c.join("mcp-deps/pk");
        wr(&d.join(".kit-src/package.json"), "{\"name\": \"kit-mcp-pk\", \"private\": true, \"dependencies\": {\"@x/pk\": \"1.2.3\"}}\n");
        wr(&d.join("node_modules/@x/pk/package.json"), "{\"name\": \"@x/pk\", \"bin\": {\"pk\": \"cli.js\"}}\n");
        wr(&d.join("node_modules/@x/pk/cli.js"), "x\n");
        let qxf = |w: &Path| {
            let mut o = files(w, &["home/.claude.json", "conf/plugins/kit-mcp/.mcp.json", "conf/plugins/kit-mcp/.claude-plugin/plugin.json", "conf/plugins/.claude-plugin/marketplace.json", "home/tools.log"]);
            o.extend(wsub(&filt(&rd(&w.join("conf/state.tsv")), &["ver\t", "seen\t"], &[]), w));
            o
        };
        // qxv: sed 's/"version":"[0-9]*"/"version":"(its home in it)"/' (5, 6: .mcp.json names mcp-deps in each home: its cksum)
        let qxv = |o: &[u8]| {
            let mut r = Vec::new();
            for l in o.split_inclusive(|&c| c == b'\n') {
                let pre = b"\"version\":\"";
                let mut done = false;
                let mut i = 0;
                while i < l.len() {
                    if !done && l[i..].starts_with(pre) {
                        let mut j = i + pre.len();
                        while j < l.len() && l[j].is_ascii_digit() {
                            j += 1;
                        }
                        if l.get(j) == Some(&b'"') {
                            r.extend_from_slice(b"\"version\":\"(its home in it)\"");
                            i = j + 1;
                            done = true;
                            continue;
                        }
                    }
                    r.push(l[i]);
                    i += 1;
                }
            }
            r
        };
        let (mut er, mut all, mut why) = (0, Vec::new(), String::new());
        for step in 1..=6 {
            wr(&h.join("claude.ver"), format!("{} (Claude Code)\n", if step == 2 { "2.1.9" } else { "2.1.400" }));
            match step {
                4 => wr(&qx.join("src/kit.yaml"), "name: qx\n"),
                5 => wr(&qx.join("src/kit.yaml"), "name: qx\nrequired:\n  mcps: [\"a b\", \"m*\", pk]\n"),
                6 => wr(&c.join("machine.yaml"), format!("sources:\n  - {}\nadded: [x\n", ps(&qx.join("src")))),
                _ => {}
            }
            let x = kit(s, &h, &c, Some(&qx.join("bin")), Some(&fall), &w, &[], &["sync"]);
            let ok = s.g.eq("qx", &x);
            let yf = s.g.next("qxf");
            let f = qxf(&w);
            if !(ok && trim(&qxv(&f)) == trim(&qxv(&yf))) {
                er += 1;
                why += &format!("\n  kit sync claude mcp step {step}:{}\n  files:\n{}\n  bash's:\n{}", s.g.take(), lossy(&qxv(&f)), lossy(&qxv(&yf)));
            }
            all.extend(x);
            if step == 1 && !has(&rd(&c.join("plugins/kit-mcp/.mcp.json")), "\"a\":{\"command\"") {
                er += 1;
            }
        }
        t.check(
            "kit sync: Claude's MCP by kit-rs, the same as bash's (kit's plugin, Claude too old: ~/.claude.json, back, yours left, a variable not set; names split and globbed, a yaml or machine.yaml with an error, a package kit installed)",
            er == 0 && !fall_has(&fall, "sync-cmcp") && ["→ claude（kit 的外掛 kit-mcp", "比 2.1.330 舊", "已經有自己的 MCP mine", "QX_TOKEN_UNSET", "b.yaml:1:", "machine.yaml:3:"].iter().all(|x| has(&all, x)) && has(&rd(&c.join("plugins/kit-mcp/.mcp.json")), "mcp-deps/pk"),
            &[&why, &lossy(&all), &rds(&fall)],
        );
    }

    // ---------- kit sync's end (rs/src/sync_tail.rs) ----------
    fn tail(s: &mut S, t: &mut Ctx) {
        let tx = s.p("tx");
        let fall = s.p("tx.fall");
        wr(&fall, "");
        wr(&tx.join("src/rules/r.md"), "r\n");
        wr(&tx.join("src/rules/s.md"), "s\n");
        wr(&tx.join("src/kit.yaml"), "name: tx\nkit_version: 99.1.0\nrequired:\n  rules: [r]\n");
        let w = tx.join("r");
        let (h, c) = (w.join("home"), w.join("conf"));
        md(&c);
        wr(&c.join("machine.yaml"), format!("sources:\n  - {}\n", ps(&tx.join("src"))));
        wr(&c.join("office.conf"), "channel.dev.repos=repo1,repo2\nchannel.ops.repos=repo3, bad_name\nchannel.dev.repos=ignored\n");
        for r in ["src/repo1", "repo2", "code/repo3"] {
            md(&h.join(r));
            git(&h.join(r), &["init", "-q"]);
        }
        wr(&h.join("repo2/.git/hooks/commit-msg"), "#!/bin/sh\nexit 0\n");
        wr(&h.join("code/repo3/hk/commit-msg"), "x\n");
        git(&h.join("code/repo3"), &["config", "core.hooksPath", "hk"]);
        git(&h.join("code/repo3"), &["add", "hk"]);
        md(&s.p("repo4"));
        md(&h.join("projects"));
        git(&h, &["init", "-q", "projects/repo4"]);
        // txf: ( cd home && ls -l src/repo1/.git/hooks/commit-msg* repo2/.git/hooks/commit-msg* code/repo3/hk | awk '{ print $1, $NF }';
        // cat src/repo1/.git/hooks/commit-msg; grep -v '^ver\t\|:ver\t' ../conf/state.tsv ) 2>&1 | sed W
        let txf = |s: &mut S, w: &Path| {
            let h = w.join("home");
            let mut a: Vec<String> = Vec::new();
            for d in ["src/repo1/.git/hooks", "repo2/.git/hooks"] {
                let mut v: Vec<String> = std::fs::read_dir(h.join(d)).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("commit-msg")).map(|n| format!("{d}/{n}")).collect();
                v.sort();
                a.extend(v);
            }
            a.push("code/repo3/hk".into());
            let ar: Vec<&str> = a.iter().map(|x| x.as_str()).collect();
            let mut args = vec!["-l"];
            args.extend(ar);
            let l = ls(s, &h, &args);
            let mut o = Vec::new();
            for ln in lossy(&l.o).lines() {
                let f: Vec<&str> = ln.split_whitespace().collect();
                o.extend(format!("{} {}\n", f.first().unwrap_or(&""), f.last().unwrap_or(&"")).bytes());
            }
            o.extend(cat_e(&h, "src/repo1/.git/hooks/commit-msg"));
            o.extend(grep_v_file(&h, "../conf/state.tsv", &["ver\t"], &[":ver\t"]));
            wsub(&o, w)
        };
        let (mut er, mut all, mut why) = (0, Vec::new(), String::new());
        for step in 1..=6 {
            match step {
                2 => wr(&tx.join("src/rules/t.md"), "t\n"),
                3 => wr(&tx.join("src/kit.yaml"), "name: tx\nrequired:\n  rules: [r]\n"),
                4 => {
                    wr(&tx.join("src/rules/a b.md"), "g\n");
                    wr(&tx.join("src/rules/g*.md"), "g\n");
                    add(&c.join("office.conf"), "channel.qa.repos=repo[4]\n");
                }
                5 => {
                    wr(&c.join("machine.yaml"), format!("sources:\n  - {}\nadded: [x\n", ps(&tx.join("src"))));
                    wr(&tx.join("src/kit.yaml"), "name: tx\nkit_version: [99\n");
                }
                6 => {
                    wr(&c.join("machine.yaml"), format!("sources:\n  - {}\n", ps(&tx.join("src"))));
                    add(&c.join("office.conf"), "tasks=elsewhere\nmachine=here\n");
                }
                _ => {}
            }
            let x = kit(s, &h, &c, None, Some(&fall), &w, &[], &["sync"]);
            let y = s.g.next("tx");
            let yf = s.g.next("txf");
            let f = txf(s, &w);
            // (5: yaml.awk's words: kit-rs's wanted says them in its own order)
            let same = if step == 5 { ysame(&x) == ysame(&y) && noy(&x) == noy(&y) } else { trim(&x) == trim(&y) };
            if !(same && trim(&f) == trim(&yf)) {
                er += 1;
                why += &format!("\n  kit sync end step {step}:\n{}\n---\n{}\n  files:\n{}\n---\n{}", lossy(&x), lossy(&y), lossy(&f), lossy(&yf));
            }
            all.extend(x);
        }
        let st = rds(&c.join("state.tsv"));
        t.check(
            "kit sync: its end by kit-rs, the same as bash's (commit hooks: new, one moved to .pre-kit, one in git, a name bash globs; what is new, a name with a blank; the version nag once, then gone; yaml errors at each read; the channels asked on another machine)",
            er == 0
                && !fall_has(&fall, "sync-tail")
                && ["repo1 的 commit 要對到任務卡", "commit-msg 鉤子在 git 裡", "新： rule:t", "團隊要 kit 99.1.0 以上", "repo4 的 commit 要對到任務卡", "新： rule:a b rule:g*", "kit.yaml:2:"].iter().all(|x| has(&all, x))
                && h.join("repo2/.git/hooks/commit-msg.pre-kit").is_file()
                && !st.lines().any(|l| l.starts_with("nag\t"))
                && c.join("cache/chan-repos").is_file(),
            &[&why, &lossy(&all), &rds(&fall)],
        );
    }

    // ---------- kit sync's parts that kit-rs gives back to bash (exit 3): the same words and files, the code in KIT_RS_LOG ----------
    fn fall_back(s: &mut S, t: &mut Ctx) {
        let fb = s.p("fb");
        let fall = s.p("fb.fall");
        wr(&fall, "");
        wr(&fb.join("src/rules/r.md"), "r\n");
        wr(&fb.join("src/mcp/a.b.yaml"), "command: x\n");
        exe(&fb.join("bin/omp"), "#!/bin/sh\nexit 0\n");
        let w = fb.join("r");
        let (h, c) = (w.join("home"), w.join("conf"));
        md(&h.join(".codex"));
        md(&h.join(".omp/agent"));
        md(&c);
        wr(&c.join("machine.yaml"), format!("sources:\n  - {}\n", ps(&fb.join("src"))));
        let fbf = |w: &Path| {
            let mut o = files(w, &["home/.codex/config.toml", "home/.claude/settings.json", "conf/blocked.tsv"]);
            o.extend(wsub(&filt(&rd(&w.join("conf/state.tsv")), &["ver\t", "seen\t"], &[":ver\t"]), w));
            o
        };
        // fbn: grep -vE '^(claude|codex|omp)\t(skill|mcp|plugin)\t'
        let fbn = |b: &[u8]| {
            let mut pre = Vec::new();
            for a in ["claude", "codex", "omp"] {
                for k in ["skill", "mcp", "plugin"] {
                    pre.push(format!("{a}\t{k}\t"));
                }
            }
            let p: Vec<&str> = pre.iter().map(|x| x.as_str()).collect();
            filt(b, &p, &[])
        };
        let (mut er, mut why) = (0, String::new());
        for cc in ["sync-plugins", "sync-blocks", "sync-blocks-omp"] {
            match cc {
                "sync-plugins" => {
                    rm(&h.join(".omp/agent/config.yml"));
                    wr(&fb.join("src/kit.yaml"), "name: fb\nrequired:\n  plugins: [p]\n");
                    wr(&fb.join("src/plugins/p/.claude-plugin/plugin.json"), "{\"name\": \"p\"}\n");
                    exe(&fb.join("bin/codex"), "#!/bin/sh\nexit 0\n");
                }
                "sync-blocks" => {
                    rm(&fb.join("bin/codex"));
                    rm(&c.join("office.conf"));
                    wr(&h.join(".claude/skills/foreign/SKILL.md"), "---\nname: foreign\n---\n");
                    wr(&h.join(".claude/settings.json"), "{\"x\": [1,\n");
                }
                _ => {
                    rm(&h.join(".claude/skills/foreign"));
                    rm(&h.join(".claude/settings.json"));
                    rm(&c.join("blocked.tsv"));
                    wr(&h.join(".omp/agent/skills/fo/SKILL.md"), "---\nname: fo\n---\n");
                    wr(&h.join(".omp/agent/config.yml"), "disabledExtensions: oops\nx: [1\n");
                }
            }
            wr(&fall, "");
            let x = kit(s, &h, &c, Some(&fb.join("bin")), Some(&fall), &w, &[], &["sync"]);
            let (y, yf) = (s.g.next("fb"), s.g.next("fbf"));
            let f = fbf(&w);
            let ok = if cc == "sync-plugins" {
                trim(&x) == trim(&y) && trim(&f) == trim(&yf) && !fall_has(&fall, &format!("{cc}\t")) && has(&x, "外掛 p 的 hook 在 Codex 打 /hooks 信任一次（這個版本沒有簽章")
            } else {
                // (sync-blocks: json.awk's, yaml.awk's and a subshell's words bash's own, kit-rs's its own: the exit code and files;
                // blocked.tsv's rows not compared where kit stops: kit-rs keeps them true as it goes, bash's die leaves the file as it was)
                let words = if cc == "sync-blocks" { has(&x, "沒辦法更新 W/home/.claude/settings.json") && last_line(&x) == b".1" } else { has(&x, "disabledExtensions，請自己把 skill:fo 加進去") };
                last_line(&x) == last_line(&y) && trim(&fbn(&f)) == trim(&fbn(&yf)) && !fall_has(&fall, "sync-blocks") && words
            };
            if !ok {
                er += 1;
                why += &format!("\n  kit sync {cc}: {}\n{}\n---\n{}\n  files:\n{}\n---\n{}", rds(&fall), lossy(&x), lossy(&y), lossy(&f), lossy(&yf));
            }
        }
        t.check(
            "kit sync: Codex installing a plugin by kit-rs (not signed: a question), the same words and files as bash; sync-blocks never gives back to bash either (a settings.json json.awk cannot read: kit stops, 1; a config.yml list kit cannot add to: said, kept for next time): bash's exit code and files",
            er == 0,
            &[&why],
        );
    }

    // ---------- Codex installing a plugin: its hooks trusted only for the version kit approve signed ----------
    fn codex_plugin(s: &mut S, t: &mut Ctx) {
        let cp = s.p("cp");
        let fall = s.p("cp.fall");
        wr(&fall, "");
        wr(&cp.join("src/plugins/p/.claude-plugin/plugin.json"), "{\"name\": \"p\"}\n");
        wr(&cp.join("src/kit.yaml"), "name: src\nrequired:\n  plugins: [p]\n");
        let src = cp.join("src");
        git(&src, &["init", "-q"]);
        git(&src, &["add", "-A"]);
        git(&src, &["commit", "-qm", "v1"]);
        md(&cp.join("bin"));
        md(&cp.join("key"));
        md(&cp.join("appr"));
        let kg = |a: &[&str]| Command::new("ssh-keygen").args(a).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
        let head = lossy(trim(&Command::new("git").arg("-C").arg(&src).args(["rev-parse", "HEAD"]).output().unwrap().stdout));
        wr(&cp.join("appr/approved.txt"), format!("src {head}\nserial: 1\n"));
        let ok = kg(&["-q", "-t", "ed25519", "-N", "", "-C", "me", "-f", &ps(&cp.join("key/k"))]) && kg(&["-Y", "sign", "-q", "-f", &ps(&cp.join("key/k")), "-n", "agentkit", &ps(&cp.join("appr/approved.txt"))]);
        assert!(ok, "ssh-keygen");
        exe(
            &cp.join("bin/codex"),
            r#"#!/bin/sh
    c=$AGENTKIT_CONFIG
    case "$1 $2" in
        "plugin marketplace") exit 0;;
        "plugin add") n=${3%@kit}; mkdir -p "$c/cxcopy"; rm -rf "$c/cxcopy/$n"; cp -R "$c/plugins/$n" "$c/cxcopy/$n"; echo "Installed plugin root: $c/cxcopy/$n"; exit 0;;
    esac
    [ "$1" = app-server ] || exit 0
    while IFS= read -r l; do case $l in
        *'"method":"hooks/list"'*) i=$(printf '%s' "$l" | sed 's/.*"id":\([0-9]*\).*/\1/'); if [ -f "$c/cxtrust" ]; then s=trusted; else s=untrusted; fi
            printf '{"id":%s,"result":{"data":[{"cwd":"/","hooks":[{"key":"pk1","source":"plugin","pluginId":"p@kit","command":"x","trustStatus":"%s","currentHash":"h1/h2"}]}]}}\n' "$i" "$s";;
        *'"method":"config/batchWrite"'*) printf '%s\n' "$l" > "$c/cxtrust"; printf '{"id":3,"result":{}}\n';;
    esac; done
    "#,
        );
        let w = cp.join("r");
        let (h, c) = (w.join("home"), w.join("conf"));
        // cpf: echo "== conf/cxtrust"; grep -o 'pk1[^}]*}' conf/cxtrust; grep '^plugin' conf/state.tsv
        let cpf = |w: &Path| {
            let mut o = b"== conf/cxtrust\n".to_vec();
            for l in rds(&w.join("conf/cxtrust")).lines() {
                let mut rest = l;
                while let Some(i) = rest.find("pk1") {
                    match rest[i..].find('}') {
                        Some(j) => {
                            o.extend_from_slice(rest[i..i + j + 1].as_bytes());
                            o.push(b'\n');
                            rest = &rest[i + j + 1..];
                        }
                        None => break,
                    }
                }
            }
            for l in rds(&w.join("conf/state.tsv")).lines().filter(|l| l.starts_with("plugin")) {
                o.extend_from_slice(format!("{l}\n").as_bytes());
            }
            wsub(&o, w)
        };
        let (mut er, mut why) = (0, String::new());
        for step in 1..=3 {
            match step {
                1 => {
                    rm(&w);
                    md(&h);
                    md(&c);
                    wr(&c.join("machine.yaml"), format!("sources:\n  - {}\n", ps(&src)));
                }
                2 => add(&c.join("state.tsv"), format!("sign\tapprovals\t{}\nsign\tkey\t{}\n", ps(&cp.join("appr")), ps(&cp.join("key/k")))),
                _ => {
                    rm(&c.join("cxtrust"));
                    add(&c.join("state.tsv"), "plugin\tp\t1\nplugin.codex\tp\t1\n");
                    wr(&src.join("plugins/p/new.txt"), "x\n");
                }
            }
            let x = kit(s, &h, &c, Some(&cp.join("bin")), Some(&fall), &w, &[], &["sync"]);
            let f = cpf(&w);
            if !(s.g.eq("cpk", &x) & s.g.eq("cpf", &f)) {
                er += 1;
                why += &format!("\n  kit sync codex plugin step {step}:{}", s.g.take());
            }
            let q = c.join("notes/pending/codex-hooks-p");
            let ok = match step {
                2 => has(&x, "外掛 p 的 hook：Codex 已信任（簽過的版本）") && has(&rd(&c.join("cxtrust")), "\"pk1\":{\"trusted_hash\":\"h1\",\"trusted_content_hash\":\"h2\"}") && !q.is_file(),
                _ => has(&x, "這個版本沒有簽章") && !c.join("cxtrust").is_file() && q.is_file(),
            };
            if !ok {
                er += 1;
                why += &format!("\n  step {step}: {}", lossy(&x));
            }
        }
        rm(&src.join("plugins/p/new.txt"));
        t.check(
            "kit sync: Codex installing a plugin by kit-rs: its hooks trusted (Codex's app-server) only for the version kit approve signed, else a question (not signed, changed since); the same words and files as bash, never bash's",
            er == 0 && !fall_has(&fall, "sync-plugins"),
            &[&why, &rds(&fall)],
        );
    }

    // ---------- kit-rs killed after its N-th file (KIT_TEST=1 KIT_RS_TEST_PANIC_AFTER=N): bash does the part again; never wider than
    // bash alone, settings.json always JSON, then and after the next kit sync ----------
    fn killed(s: &mut S, t: &mut Ctx) {
        let pz = s.p("pz");
        let fall = s.p("pz.fall");
        wr(&fall, "");
        wr(&pz.join("src/rules/r.md"), "r\n");
        for i in [1, 2] {
            wr(&pz.join(format!("src/skills/s{i}/SKILL.md")), format!("---\nname: s{i}\ndescription: d\n---\n"));
        }
        wr(&pz.join("src/mcp/a.yaml"), "command: node\nargs: [a.js]\n");
        wr(&pz.join("src/mcp/b.yaml"), "command: node\nargs: [b.js]\n");
        wr(&pz.join("src/kit.yaml"), "name: pz\ncompact: 70\nrequired:\n  rules: [r]\n  skills: [s1, s2]\n  mcps: [a, b]\n  tools:\n    deny: [WebFetch, mcp__a__x, \"Bash(rm -rf:*)\"]\n");
        let src = pz.join("src");
        let pzw = |w: &Path| {
            rm(w);
            md(&w.join("home/.omp/agent"));
            wr(&w.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&src)));
            wr(&w.join("home/.claude/skills/foreign/SKILL.md"), "---\nname: foreign\n---\n");
            wr(&w.join("home/.codex/skills/cx/SKILL.md"), "---\nname: cx\n---\n");
            wr(&w.join("dots/settings.json"), "{\n  \"permissions\": {\"deny\": [\"Read(./.env)\"]},\n  \"env\": {\"X\": \"1\"}\n}\n");
            symlink("../../dots/settings.json", &w.join("home/.claude/settings.json"));
        };
        let w = pz.join("r");
        // bash's: its deny rules, hooks, what kit turns off, blocked.tsv, kept (gold)
        s.g.next("pz");
        let keys = ["permissions\tdeny\t", "hooks\t", "skillOverrides\t"];
        let pzb: Vec<Vec<u8>> = keys.iter().map(|_| s.g.next("pzl")).collect();
        let pzbl = s.g.next("pzbl");
        let pzbf = s.g.next("pzbf");
        // pzl: "$RS" json-awk leaves settings.json | grep -E K | sed (an array's index out) | sed W | sort
        let pzl = |s: &mut S, k: &str| -> Vec<u8> {
            let o = leaves(s, &w.join("dots/settings.json"));
            let mut v: Vec<Vec<u8>> = Vec::new();
            for l in lines(&o.o) {
                if !l.starts_with(k.as_bytes()) {
                    continue;
                }
                let f: Vec<&[u8]> = l.splitn(4, |&c| c == b'\t').collect();
                let alpha = |x: &[u8]| x.iter().all(|c| c.is_ascii_alphabetic());
                let l2 = if f.len() == 4 && alpha(f[0]) && alpha(f[1]) && !f[2].is_empty() && f[2].iter().all(|c| c.is_ascii_digit()) { [f[0], f[1], f[3]].join(&b'\t') } else { l.to_vec() };
                v.push(wsub(&l2, &w));
            }
            v.sort();
            v.join(&b'\n')
        };
        let mut er = 0;
        let mut why = String::new();
        let pzc = |s: &mut S, n: u32, when: &str, er: &mut u32, why: &mut String| {
            let lk = std::fs::symlink_metadata(w.join("home/.claude/settings.json")).is_ok_and(|m| m.file_type().is_symlink());
            if leaves(s, &w.join("dots/settings.json")).rc != 0 || !lk {
                *er += 1;
                *why += &format!("\n  N={n} {when}: settings.json not JSON (or no longer a link)");
            }
            for (i, k) in keys.iter().enumerate() {
                let r = pzl(s, k);
                let m = missing(&pzb[i], &r);
                if !m.is_empty() {
                    *er += 1;
                    *why += &format!("\n  N={n} {when}: {k} less than bash's: {}", m.iter().map(|x| lossy(x)).collect::<Vec<_>>().join(" | "));
                }
            }
            // (blocked.tsv: cut -f1-7, r's paths as b's)
            let bl: Vec<u8> = lines(&rd(&w.join("conf/blocked.tsv"))).iter().map(|l| l.split(|&c| c == b'\t').take(7).collect::<Vec<_>>().join(&b'\t')).collect::<Vec<_>>().join(&b'\n');
            let bl = rep(&bl, ps(&w).as_bytes(), ps(&pz.join("b")).as_bytes());
            if !missing(&pzbl, &bl).is_empty() {
                *er += 1;
                *why += &format!("\n  N={n} {when}: blocked.tsv less than bash's");
            }
        };
        let mut nn = 0;
        for n in [1u32, 2, 3, 4, 6, 9] {
            pzw(&w);
            let ns = n.to_string();
            let x = kit(s, &w.join("home"), &w.join("conf"), None, Some(&fall), &w, &[("KIT_TEST", "1"), ("KIT_RS_TEST_PANIC_AFTER", &ns)], &["sync"]);
            if has(&x, "當掉了") {
                nn += 1;
            }
            pzc(s, n, "crashed", &mut er, &mut why);
            kit(s, &w.join("home"), &w.join("conf"), None, Some(&fall), &w, &[], &["sync"]);
            pzc(s, n, "then a kit sync", &mut er, &mut why);
        }
        t.check("kit sync: kit-rs killed after its N-th file (N 1 to 9): settings.json JSON and still a link, deny rules, hooks and what kit holds back never less than bash's, then and after the next kit sync", er == 0 && nn >= 3, &[&why, &format!("crashed: {nn}")]);
        let lk = std::fs::symlink_metadata(w.join("home/.claude/settings.json")).is_ok_and(|m| m.file_type().is_symlink());
        let nk = std::fs::read_dir(w.join("dots")).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().contains("kit.")).count();
        t.check(
            "kit sync: a settings.json that is a link (dotfiles): kit's file renamed onto the one it points at, the link kept, nothing left next to it (bash's json_edit and kit-rs)",
            trim(&pzbf) == b"link\nWebFetch\n0" && lk && has(&rd(&w.join("dots/settings.json")), "WebFetch") && nk == 0,
            &[&lossy(&pzbf), &lsr(&w.join("dots"), false)],
        );
    }

    // ---------- a crash's leftovers (an older kit-rs's pid, over a minute old) cleared before kit-rs copies or writes; nothing else ----------
    fn leftovers(s: &mut S, t: &mut Ctx) {
        let lo = s.p("lo");
        wr(&lo.join("src/skills/s1/SKILL.md"), "---\nname: s1\ndescription: d\n---\n");
        wr(&lo.join("src/plugins/p1/.claude-plugin/plugin.json"), "{\"name\": \"p1\"}\n");
        wr(&lo.join("src/kit.yaml"), "name: lo\nrequired:\n  skills: [s1]\n  plugins: [p1]\n");
        wr(&lo.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&lo.join("src"))));
        let sk = lo.join("home/.claude/skills");
        for d in [".s1.kit-rs12345/x", ".s1.kit-rs999", ".keep.kit-rsx", "mine.kit-rs1"] {
            md(&sk.join(d));
        }
        md(&lo.join("conf/plugins/.p1.kit-rs4242"));
        wr(&lo.join("conf/state.tsv.rs777"), "");
        wr(&lo.join("conf/state.tsv.rs.bak"), "");
        wr(&lo.join("home/.claude/settings.json"), "{}\n");
        wr(&lo.join("home/.claude/settings.json.kit.rs31"), "");
        // (a big copy still going: its top old, a file deep in it new)
        let big = sk.join(".s1.kit-rs55555");
        md(&big.join("a/b"));
        let old = 1767225600; // (2026-01-01: touch -t 202601010000)
        mtime(&big.join("a/b"), old);
        mtime(&big.join("a"), old);
        wr(&big.join("a/b/f"), "");
        for p in [sk.join(".s1.kit-rs12345/x"), big.clone(), sk.join(".s1.kit-rs12345"), lo.join("conf/plugins/.p1.kit-rs4242"), sk.join(".keep.kit-rsx"), sk.join("mine.kit-rs1"), lo.join("conf/state.tsv.rs777"), lo.join("conf/state.tsv.rs.bak"), lo.join("home/.claude/settings.json.kit.rs31")] {
            mtime(&p, old);
        }
        let (h, c) = (ps(&lo.join("home")), ps(&lo.join("conf")));
        let tt = s.t.clone();
        let o = s.k(&tt, &[("HOME", &h), ("AGENTKIT_CONFIG", &c)], &["sync"]);
        let e = |p: &Path| std::fs::symlink_metadata(p).is_ok();
        t.check(
            "kit sync: a crash's leftovers (.<name>.kit-rs<pid>, <file>.rs<pid>, <file>.kit.rs<pid>, over a minute old: a folder's newest file too) cleared; a new one (another kit-rs's, or an old folder with a new file deep in it) and other names kept",
            !e(&sk.join(".s1.kit-rs12345"))
                && !e(&lo.join("conf/plugins/.p1.kit-rs4242"))
                && !e(&lo.join("conf/state.tsv.rs777"))
                && !e(&lo.join("home/.claude/settings.json.kit.rs31"))
                && sk.join(".s1.kit-rs999").is_dir()
                && big.join("a/b/f").is_file()
                && sk.join(".keep.kit-rsx").is_dir()
                && sk.join("mine.kit-rs1").is_dir()
                && e(&lo.join("conf/state.tsv.rs.bak"))
                && sk.join("s1/SKILL.md").is_file()
                && lo.join("conf/plugins/p1").is_dir(),
            &[&o.s(), &lsr(&lo, false)],
        );
    }

    // ---------- kit-rs crashing in a kit sync part (a panic's 101, killed by a signal: 128+): said, bash does that part again ----------
    fn crashing(s: &mut S, t: &mut Ctx) {
        let cr = s.p("cr");
        wr(&cr.join("src/skills/s1/SKILL.md"), "---\nname: s1\ndescription: one\n---\n");
        wr(&cr.join("src/mcp/m.yaml"), "command: node\n");
        wr(&cr.join("src/kit.yaml"), "name: cr\nrequired:\n  skills: [s1]\n  mcps: [m]\n  tools:\n    deny: [WebFetch]\n");
        exe(&cr.join("fake/kit-rs"), format!("#!/bin/sh\ncase $1 in --commit) echo {};; sync-skills) cat > /dev/null; echo half; exit 101;; claude-settings) kill -9 $$;; sync-rules) cat > /dev/null; exit 1;; *) exit 3;; esac\n", s.rev));
        for w in ["f", "b"] {
            md(&cr.join(w).join("home/.claude"));
            wr(&cr.join(w).join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&cr.join("src"))));
        }
        let w = cr.join("f");
        let fk = ps(&cr.join("fake/kit-rs"));
        let x = kit(s, &w.join("home"), &w.join("conf"), None, None, &w, &[("KIT_RS", &fk)], &["sync"]);
        let (y, yf) = (s.g.next("cr"), s.g.next("crf"));
        // crf: ( cd f && ls -R home/.claude && cat home/.claude/settings.json && grep -v '^ver\t\|^seen\t' conf/state.tsv ) 2>&1 | sed W
        let l = ls(s, &w, &["-R", "home/.claude"]);
        let mut f = l.o.clone();
        if l.rc == 0 {
            match std::fs::read(w.join("home/.claude/settings.json")) {
                Ok(b) => {
                    f.extend(b);
                    f.extend(grep_v_file(&w, "conf/state.tsv", &["ver\t", "seen\t"], &[]));
                }
                Err(_) => f.extend_from_slice(b"cat: home/.claude/settings.json: No such file or directory\n"),
            }
        }
        let f = wsub(&f, &w);
        let xs: Vec<&[u8]> = lines(&x).into_iter().filter(|l| !(has(l, "當掉了") || has(l, "沒做完") || *l == b"half" || has(l, "Killed"))).collect();
        let xs = xs.join(&b'\n');
        t.check(
            "kit sync: kit-rs crashing (sync-skills 101, claude-settings killed) or ending 1 (sync-rules) said, bash does that part again: the same files",
            xs == trim(&y) && has(&x, "kit-rs 做 sync-skills 時當掉了（結束碼 101）") && has(&x, "kit-rs 做 claude-settings 時當掉了（結束碼 137）") && has(&x, "kit-rs 做 sync-rules 時沒做完（結束碼 1）") && trim(&f) == trim(&yf) && has(&rd(&w.join("home/.claude/settings.json")), "WebFetch"),
            &[&lossy(&x), &lossy(&y), &lossy(&f), &lossy(&yf)],
        );
    }

    // ---------- kit sync's version record (rs/src/sync_ver.rs), wanted and team_compact, kit init's sources ----------
    fn ver(s: &mut S, t: &mut Ctx) {
        let vr = s.p("vr");
        let fall = s.p("vr.fall");
        wr(&fall, "");
        let src = vr.join("src");
        wr(&src.join("rules/r1.md"), "r1\n");
        wr(&src.join("rules/r2.md"), "r2\n");
        wr(&src.join("skills/s1/SKILL.md"), "---\nname: s1\ndescription: d\n---\n");
        wr(&src.join("skills/s1/sub/x.txt"), "x\n");
        wr(&src.join("mcp/m.yaml"), "command: node\n");
        wr(&src.join("mcp/m2.yaml"), "command: node\n");
        wr(&src.join("plugins/p1/.claude-plugin/plugin.json"), "{\"name\": \"p1\"}\n");
        wr(&src.join("kit.yaml"), "name: vr\ncompact: 150\nrequired:\n  rules: [r1]\n  skills: [s1]\n  mcps: [m]\n");
        git(&src, &["init", "-q"]);
        git(&src, &["add", "-A"]);
        git(&src, &["commit", "-qm", "one"]);
        add(&src.join("skills/s1/SKILL.md"), "more\n"); // (changes not committed: the working tree's id)
        wr(&src.join("skills/s1/new.txt"), "new\n");
        let w = vr.join("r");
        let (h, c) = (w.join("home"), w.join("conf"));
        for d in [".claude", ".codex", ".omp/agent"] {
            md(&h.join(d));
        }
        md(&c);
        wr(&c.join("machine.yaml"), format!("sources:\n  - {}\nadded:\n  - rule:r2\n  - mcp:m2\n", ps(&src)));
        wr(&w.join("d/.agentkit"), "rule:r2\nmcp:m2\nskill:s1\n");
        wr(&c.join("dirs"), format!("{}\n", ps(&w.join("d"))));
        // vrv: grep 'ver\t\|:ver\t' state.tsv | sed W | LC_ALL=C sort
        let vrv = |w: &Path| -> Vec<Vec<u8>> {
            let st = wsub(&rd(&w.join("conf/state.tsv")), w);
            let mut v: Vec<Vec<u8>> = lines(&st).into_iter().filter(|l| has(l, "ver\t")).map(|l| l.to_vec()).collect();
            v.sort();
            v
        };
        // vrf: vrt (the time out of each: awk split($3, a, " "); $3 = a[1] " T " a[3]); ( cd w && grep -v 'ver\t\|^seen\t'
        // conf/state.tsv; cat d/CLAUDE.md d/.mcp.json home/.claude/CLAUDE.md ) 2>&1 | sed W
        let vrf = |w: &Path| {
            let mut o = Vec::new();
            for l in vrv(w) {
                let mut f: Vec<Vec<u8>> = l.split(|&c| c == b'\t').map(|x| x.to_vec()).collect();
                while f.len() < 3 {
                    f.push(vec![]);
                }
                let a: Vec<&[u8]> = f[2].split(|&c| c == b' ').filter(|x| !x.is_empty()).collect();
                f[2] = [a.first().copied().unwrap_or(b""), b" T ", a.get(2).copied().unwrap_or(b"")].concat();
                o.extend(f.join(&b'\t'));
                o.push(b'\n');
            }
            let mut b = grep_v_file(w, "conf/state.tsv", &["seen\t"], &["ver\t"]);
            for f in ["d/CLAUDE.md", "d/.mcp.json", "home/.claude/CLAUDE.md"] {
                b.extend(cat_e(w, f));
            }
            o.extend(wsub(&b, w));
            o
        };
        let (mut er, mut why) = (0, String::new());
        let mut step = |s: &mut S, n: &str, why: &mut String| -> Vec<u8> {
            let x = kit(s, &h, &c, None, Some(&fall), &w, &[], &["sync"]);
            let f = vrf(&w);
            if !(s.g.eq("vr", &x) & s.g.eq("vrf", &f)) {
                er += 1;
                *why += &format!("\n  {n}:{}", s.g.take());
            }
            x
        };
        let x = step(s, "first sync", &mut why);
        let v1 = vrv(&w);
        if !(has(&x, "compact 要是 1 到 99") && v1.iter().any(|l| l.starts_with(b"dir:W/d:ver\tcodex:rule:r2\t")) && v1.iter().any(|l| l.starts_with(b"ver\tclaude:skill:s1\t"))) {
            why += "\n  first sync: no warning or no ver lines";
        }
        let first = has(&x, "compact 要是 1 到 99") && v1.iter().any(|l| l.starts_with(b"dir:W/d:ver\tcodex:rule:r2\t")) && v1.iter().any(|l| l.starts_with(b"ver\tclaude:skill:s1\t"));
        git(&src, &["add", "-A"]);
        git(&src, &["commit", "-qm", "two"]);
        wr(&src.join("rules/r1.md"), "r1b\n"); // (s1 committed, r1 changed: a new id; the rest kept, its time too)
        step(s, "second sync", &mut why);
        // (comm -12: the ver lines kept; how many stayed in bash's: gold)
        let kept = vrv(&w).iter().filter(|l| v1.contains(l)).count();
        let bk = s.g.next("vrn");
        let vrn = lossy(trim(&bk)).trim() == kept.to_string() && kept > 3;
        if !vrn {
            why += &format!("\n  second sync: kept ver lines differ ({kept}, bash's {})", lossy(trim(&bk)));
        }
        // kit init's sources
        let i = w.join("i");
        rm(&i);
        md(&i.join("conf"));
        md(&i.join("home"));
        let xi = kit(s, &i.join("home"), &i.join("conf"), None, Some(&fall), &w, &[], &["init", &ps(&src)]);
        let mut fi = cat_e(&i, "conf/machine.yaml");
        if i.join("conf/machine.yaml").is_file() {
            fi.extend(grep_v_file(&i, "conf/state.tsv", &["seen\t"], &["ver\t"]));
        }
        let fi = wsub(&fi, &w);
        let vi = s.g.eq("vi", &xi) & s.g.eq("vif", &fi);
        if !vi {
            why += &s.g.take();
        }
        wr(&src.join("skills/s1/q\"x.txt"), "q\n");
        wr(&src.join("skills/s 2/SKILL.md"), "---\nname: s 2\n---\n");
        git(&src, &["add", "-A"]);
        git(&src, &["commit", "-qm", "three"]);
        add(&src.join("skills/s1/q\"x.txt"), "q2\n"); // (git quotes q"x.txt: no item's; "skills/s 2" split as bash's -- $dp)
        add(&src.join("skills/s 2/SKILL.md"), "more\n");
        step(s, "a quoted path, a changed item with a blank", &mut why);
        t.check(
            "kit sync: state.tsv's ver lines by kit-rs (a committed and a changed skill, rules, MCP, a folder's own, Codex, omp; a path git quotes, a changed item's path with a blank), wanted, the team's compact (its warning), kit init's sources: bash's",
            er == 0 && first && vrn && vi && !fall_has(&fall, "sync-odd"),
            &[&why, &rds(&fall)],
        );
    }

    // ---------- kit sync's folders with their own (rs/src/sync_dirs.rs, kit-rs sync-dir); then kit-rs killed in a folder ----------
    fn dirs(s: &mut S, t: &mut Ctx) {
        let dr = s.p("dr");
        let fall = s.p("dr.fall");
        wr(&fall, "");
        let src = dr.join("src");
        wr(&src.join("rules/r1.md"), "r1\n");
        wr(&src.join("rules/r2.md"), "r2\n");
        wr(&src.join("skills/s1/SKILL.md"), "---\nname: s1\ndescription: d\n---\n");
        wr(&src.join("plugins/p1/.claude-plugin/plugin.json"), "{\"name\": \"p1\"}\n");
        wr(&src.join("mcp/a.yaml"), "command: node\nargs: [a.js]\nenv:\n  T: \"${DR_TOKEN_UNSET}\"\n");
        wr(&src.join("agents/ag.md"), "---\nname: ag\nrules: [r1]\nskills: [s1]\n---\nbody\n");
        wr(&src.join("kit.yaml"), "name: dr\nrequired:\n  tools:\n    deny: [mcp__a__x, WebFetch, \"Bash(rm -rf:*)\"]\n");
        exe(
            &dr.join("bin/claude"),
            r#"#!/bin/sh
    [ "$1" = --version ] && { cat "$HOME/claude.ver"; exit 0; }
    echo "claude $* ($(basename "$PWD"))" >> "$HOME/tools.log"; f=$HOME/.claude/plugins/installed_plugins.json; mkdir -p "${f%/*}"; [ -f "$f" ] || echo '{}' > "$f"
    case "$*" in "plugin install "*) n=${3%@kit}; grep -q "\"$n@kit\"" "$f" || echo "{\"plugins\": {\"$n@kit\": [{}]} , \"was\": $(cat "$f")}" > "$f";; "plugin uninstall "*) echo '{}' > "$f";; esac
    "#,
        );
        exe(&dr.join("bin/omp"), "#!/bin/sh\necho \"omp $* ($(basename \"$PWD\"))\" >> \"$HOME/tools.log\"\n");
        let w = dr.join("r");
        let (h, c) = (w.join("home"), w.join("conf"));
        let drw = |w: &Path| {
            rm(w);
            for d in ["home/.claude", "home/.codex", "home/.omp/agent", "conf", "d1", "d2"] {
                md(&w.join(d));
            }
            wr(&w.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&src)));
            wr(&w.join("home/.claude.json"), "{}\n");
            wr(&w.join("home/claude.ver"), "2.1.400 (Claude Code)\n");
            wr(&w.join("d1/.agentkit"), "rule:r2\nskill:s1\nmcp:a\nplugin:p1\n");
            wr(&w.join("d2/.agentkit"), "agent:ag\nrule:r2\n");
            wr(&w.join("conf/dirs"), format!("{}\n{}\n", ps(&w.join("d1")), ps(&w.join("d2"))));
        };
        // drf: the files, ls -R d1 d2, state.tsv's rest, 2>&1 | sed "s#W#; s/kit-mcp-[0-9a-f]*/kit-mcp-X/g"
        let drf = |s: &mut S, w: &Path| {
            let mut o = files(w, &["d1/.agentkit", "d1/CLAUDE.md", "d1/AGENTS.md", "d1/.mcp.json", "d1/.claude/settings.local.json", "d1/.codex/config.toml", "d2/.agentkit", "d2/CLAUDE.md", "home/.claude.json", "home/tools.log", "conf/dirs"]);
            o.extend(wsub(&ls(s, w, &["-R", "d1", "d2"]).o, w));
            o.extend(wsub(&grep_v_file(w, "conf/state.tsv", &["seen\t"], &["ver\t"]), w));
            kitmcp(&o, false)
        };
        drw(&w);
        let (mut er, mut all, mut why) = (0, Vec::new(), String::new());
        for step in 1..=6 {
            match step {
                2 => wr(&h.join("claude.ver"), "2.1.9 (Claude Code)\n"),
                3 => wr(&w.join("d1/.agentkit"), "rule:r2\n"),
                4 => rm(&w.join("d1/.agentkit")),
                5 => {
                    wr(&w.join("d1/.agentkit"), "rule:r2\nskill:-x\n"); // (a name starting with -: kit-rs's, grep -- both ways)
                    wr(&c.join("dirs"), format!("{}\n{}\n", ps(&w.join("d1")), ps(&w.join("d2"))));
                }
                6 => wr(&w.join("d1/.agentkit"), "rule:r2\nskill:g*zz\n"), // (a name bash's for would glob: bash's, all of kit sync, [sync-odd])
                _ => {}
            }
            let x = kitmcp(&kit(s, &h, &c, Some(&dr.join("bin")), Some(&fall), &w, &[], &["sync"]), false);
            let y = kitmcp(&s.g.next("dr"), false);
            let yf = s.g.next("drf");
            let f = drf(s, &w);
            all.extend(x.clone());
            if !(trim(&x) == trim(&y) && trim(&f) == trim(&yf)) {
                er += 1;
                why += &format!("\n  kit sync folders step {step}:\n{}\n---\n{}\n  files:\n{}\n---\n{}", lossy(&x), lossy(&y), lossy(&f), lossy(&yf));
            }
            if step == 1 && !has(&rd(&w.join("d1/.claude/settings.local.json")), "mcp__plugin_kit-mcp-") {
                er += 1;
                why += "\n  step 1: no deny rule for the folder's MCP plugin";
            }
        }
        if has(&all, "沒做完") || has(&all, "當掉了") {
            er += 1;
            why += "\n  kit-rs said 4 or crashed";
        }
        let fl = rds(&fall);
        t.check(
            "kit sync: folders with their own by kit-rs (sync-dir), the same as bash's (kit's MCP plugin and the team's denies there, Claude too old: allowed and trusted, taken out, the folder gone, a placed agent made plain, a name starting with -; one bash would glob: given back to bash, all of kit sync)",
            er == 0 && !fl.lines().filter(|l| !l.starts_with("sync-odd\t")).any(|l| l.starts_with("sync-")) && fl.lines().filter(|l| *l == "sync-odd\tsync").count() == 1 && ["不再是 agent ag", "→ claude（kit 的外掛 kit-mcp-", "Claude 信任這個資料夾了", "plugin p1 → claude"].iter().all(|x| has(&all, x)),
            &[&why, &fl],
        );
        // kit-rs killed after its N-th file in a folder: bash does the folder again; its deny rules never less than bash's, the file JSON.
        // (Killed after .mcp.json was written but before state.tsv says the server is kit's: bash and kit-rs take it as yours from then
        // on, kit's plugin for the folder not installed: then only that plugin's forms of the rules may be missing, never wider.)
        // drl: "$RS" json-awk leaves settings.local.json | grep '^permissions\tdeny\t' | cut -f4 | sed 's/kit-mcp-[0-9a-f]*/kit-mcp-X/' | sort
        let drl = |s: &mut S| -> Vec<u8> {
            let o = leaves(s, &w.join("d1/.claude/settings.local.json"));
            let mut v: Vec<Vec<u8>> = lines(&o.o).into_iter().filter(|l| l.starts_with(b"permissions\tdeny\t")).map(|l| kitmcp(l.split(|&c| c == b'\t').nth(3).unwrap_or(b""), true)).collect();
            v.sort();
            v.join(&b'\n')
        };
        drw(&w);
        s.g.next("dr"); // (bash's own run of it: gold)
        let drb = s.g.next("drl");
        let mcpc = format!("dir:{}:mcp.claude\t", ps(&w.join("d1")));
        let drk = |r: &[u8]| -> bool { !rds(&c.join("state.tsv")).lines().any(|l| l.starts_with(&mcpc)) && missing(&drb, r).iter().all(|l| l.starts_with(b"\"mcp__plugin_kit-mcp-X_")) };
        let (mut er, mut nn, mut why) = (0, 0, String::new());
        for n in [1u32, 2, 3, 4, 5, 6, 8] {
            drw(&w);
            let ns = n.to_string();
            let x = kit(s, &h, &c, Some(&dr.join("bin")), Some(&fall), &w, &[("KIT_TEST", "1"), ("KIT_RS_TEST_PANIC_AFTER", &ns)], &["sync"]);
            if has(&x, "當掉了") {
                nn += 1;
            }
            let f = w.join("d1/.claude/settings.local.json");
            let json = !f.exists() || leaves(s, &f).rc == 0;
            let r = drl(s);
            if !(json && (missing(&drb, &r).is_empty() || drk(&r))) {
                er += 1;
                why += &format!("\n  N={n}: deny rules less than bash's, or not JSON:\n{}\n---\n{}", lossy(&drb), lossy(&r));
            }
            kit(s, &h, &c, Some(&dr.join("bin")), Some(&fall), &w, &[], &["sync"]);
            let r = drl(s);
            if !(missing(&drb, &r).is_empty() || drk(&r)) {
                er += 1;
                why += &format!("\n  N={n} then a kit sync: deny rules less than bash's");
            }
        }
        t.check(
            "kit sync: kit-rs killed after its N-th file in a folder (N 1 to 8): bash does it again, the folder's deny rules never less than bash's, settings.local.json JSON, then and after the next kit sync",
            er == 0 && nn >= 3,
            &[&why, &format!("crashed: {nn}")],
        );
    }

    // ---------- kit sync itself (rs/src/sync_run.rs): its words, --dry-run's copy and list, --expect, the folders gone from the list;
    // a source fetched that bash would read its own way: bash does the rest (exit 4) ----------
    fn sync_itself(s: &mut S, t: &mut Ctx) {
        let sw = s.p("sw");
        let fall = s.p("sw.fall");
        wr(&fall, "");
        wr(&sw.join("src/rules/r.md"), "r\n");
        wr(&sw.join("src/skills/s1/SKILL.md"), "---\nname: s1\ndescription: d\n---\n");
        wr(&sw.join("src/kit.yaml"), "name: sw\nrequired:\n  rules: [r]\n  skills: [s1]\n");
        wr(&sw.join("inc/rules/g*zz.md"), "g\n");
        wr(&sw.join("inc/agents/ag.md"), "---\nname: ag\nrules: [g*zz]\n---\nbody\n");
        wr(&sw.join("inc/kit.yaml"), "name: inc\n");
        let w = sw.join("r");
        for d in ["home/.claude", "conf", "gone", "d", "c0"] {
            md(&w.join(d));
        }
        wr(&w.join("conf/machine.yaml"), format!("sources:\n  - {}\n", ps(&sw.join("src"))));
        wr(&w.join("conf/dirs"), format!("{}\n\n{}\n", ps(&w.join("gone")), ps(&w.join("none"))));
        // sw: … | sed "s#SW/r#W#g; s#sw/r/#W/#g; s/雜湊：[0-9]*/雜湊：H/; s/--expect [0-9]*/--expect H/" (the list's hash: of the paths)
        let swk = |s: &mut S, conf: &str, args: &[&str]| {
            let x = kit(s, &w.join("home"), &w.join(conf), None, Some(&fall), &w, &[], &[&["sync"][..], args].concat());
            let x = rep(&x, b"sw/r/", b"W/");
            first_num(&first_num(&x, "雜湊："), "--expect ")
        };
        // swf: ( cd r && cat conf/dirs d/.agentkit; ls -R home/.claude d; grep -v 'ver\t\|^seen\t' conf/state.tsv ) 2>&1 | sed W
        let swf = |s: &mut S| {
            let mut o = cat_e(&w, "conf/dirs");
            o.extend(cat_e(&w, "d/.agentkit"));
            o.extend(ls(s, &w, &["-R", "home/.claude", "d"]).o);
            o.extend(grep_v_file(&w, "conf/state.tsv", &["seen\t"], &["ver\t"]));
            wsub(&o, &w)
        };
        let (mut er, mut all, mut why) = (0, Vec::new(), String::new());
        let cases: &[(&str, &[&str])] = &[
            ("c0", &[]),
            ("c0", &["--json"]),
            ("c0", &["--only", "rule:r"]),
            ("conf", &["--bogus"]),
            ("conf", &["--only"]),
            ("conf", &["--only", "rule"]),
            ("conf", &["--only", "x:y"]),
            ("conf", &["--only", "rule:ghost"]),
            ("conf", &["--force", "--only", "rule:r"]),
            ("conf", &["--expect"]),
            ("conf", &["--dry-run", "--expect", "1"]),
            ("conf", &["--json", "--bogus"]),
            ("conf", &["--dry-run"]),
            ("conf", &["--force", "--dry-run", "--json"]),
            ("conf", &["--expect", "1"]),
            ("conf", &["--only", "rule:r", "--json"]),
            ("conf", &["--json"]),
            ("conf", &["--no-tell"]),
            ("conf", &[]),
        ];
        for (c, a) in cases {
            let x = swk(s, c, a);
            let f = swf(s);
            if !(s.g.eq("sw", &x) & s.g.eq("swf", &f)) {
                er += 1;
                why += &format!("\n  kit sync {} ({c}):{}", a.join(" "), s.g.take());
            }
            all.extend(x);
        }
        // --expect the --dry-run's hash: kit sync goes on
        let (h, cf) = (ps(&w.join("home")), ps(&w.join("conf")));
        let tt = s.t.clone();
        let d = s.kh(&tt, &[("HOME", &h), ("AGENTKIT_CONFIG", &cf)], &["sync", "--dry-run"], How::Out, None).s();
        let hx = d.lines().find_map(|l| l.split_once("--expect ").and_then(|(_, r)| r.split_once('（')).map(|(n, _)| n.to_string())).filter(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
        let y = hx.as_deref().map(|n| swk(s, "conf", &["--expect", n])).unwrap_or_default();
        if hx.is_none() || last_line(&y) != b".0" {
            er += 1;
            why += &format!("\n  --expect the --dry-run's hash: {}", lossy(&y));
        }
        let n = rds(&fall).lines().filter(|l| !l.is_empty()).count();
        // a source added that bash reads its own way: kit-rs fetches it, bash does the rest (4)
        wr(&w.join("d/.agentkit"), "agent:ag\n");
        add(&w.join("conf/dirs"), format!("{}\n", ps(&w.join("d"))));
        wr(&sw.join("src/kit.yaml"), format!("name: sw\ninclude: [{}]\nrequired:\n  rules: [r]\n", ps(&sw.join("inc"))));
        let x = swk(s, "conf", &[]);
        let f = swf(s);
        if !(s.g.eq("sw", &x) & s.g.eq("swf", &f)) {
            er += 1;
            why += &format!("\n  a source added that bash reads its own way:{}", s.g.take());
        }
        all.extend(x.clone());
        let fl = rds(&fall);
        // (W/gone: as the old one has it, the literal; conf/dirs holds the folder's real path, so this never fails: kept as it was)
        t.check(
            "kit sync by kit-rs, the same as bash's: usage, --only, not set up, --json, --dry-run (a copy of the sources), --expect, the folders gone from the list; a source fetched bash reads its own way: bash does the rest after it (4), the source added said once",
            er == 0
                && n == 0
                && fl.lines().filter(|l| *l == "sync-odd\tsync").count() == 1
                && lines(&x).iter().filter(|l| has(l, "加了來源")).count() == 1
                && has(&all, "清單的雜湊")
                && has(&all, "不一樣了")
                && has(&all, "{\"kit\": ")
                && !rds(&w.join("conf/dirs")).contains("W/gone"),
            &[&why, &fl, &lossy(&x)],
        );
    }
}

pub const B0: u64 = 1796700000;
/// an env value that takes the variable away
pub const UNSET: &str = "\u{0}unset";

// ---------- files ----------
pub fn ps(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
pub fn wr(p: &Path, b: impl AsRef<[u8]>) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::write(p, b).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
}
pub fn add(p: &Path, b: impl AsRef<[u8]>) {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(p).unwrap_or_else(|e| panic!("append {}: {e}", p.display()));
    f.write_all(b.as_ref()).unwrap();
}
pub fn rd(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap_or_default()
}
pub fn rds(p: &Path) -> String {
    String::from_utf8_lossy(&rd(p)).into_owned()
}
pub fn md(p: &Path) {
    std::fs::create_dir_all(p).unwrap_or_else(|e| panic!("mkdir {}: {e}", p.display()));
}
pub fn rm(p: &Path) {
    if std::fs::symlink_metadata(p).map(|m| m.is_dir()).unwrap_or(false) {
        let _ = std::fs::remove_dir_all(p);
    } else {
        let _ = std::fs::remove_file(p);
    }
}
pub fn chmod(p: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode));
    }
    #[cfg(not(unix))]
    let _ = (p, mode);
}
/// an executable script (unix)
pub fn exe(p: &Path, body: impl AsRef<[u8]>) {
    wr(p, body);
    chmod(p, 0o755);
}
pub fn symlink(to: &str, at: &Path) {
    #[cfg(unix)]
    let _ = std::os::unix::fs::symlink(to, at);
    #[cfg(not(unix))]
    let _ = (to, at);
}
/// cp -R A B (B not there: made as A's copy; links kept as links)
pub fn cpr(a: &Path, b: &Path) {
    let m = std::fs::symlink_metadata(a).unwrap_or_else(|e| panic!("cp {}: {e}", a.display()));
    if m.file_type().is_symlink() {
        symlink(&ps(&std::fs::read_link(a).unwrap()), b);
    } else if m.is_dir() {
        md(b);
        for e in std::fs::read_dir(a).unwrap().flatten() {
            cpr(&e.path(), &b.join(e.file_name()));
        }
        chmod(b, perm(&m));
    } else {
        std::fs::copy(a, b).unwrap();
    }
}
#[cfg(unix)]
pub fn perm(m: &std::fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    m.permissions().mode() & 0o7777
}
#[cfg(not(unix))]
pub fn perm(_m: &std::fs::Metadata) -> u32 {
    0o755
}
/// a file's modification time set to SECS since 1970
pub fn mtime(p: &Path, secs: u64) {
    if let Ok(f) = std::fs::File::options().write(true).open(p).or_else(|_| std::fs::File::open(p)) {
        let _ = f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs));
    }
}
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}
/// the program NAME on PATH, as command -v finds it
pub fn which(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_file())
}
/// every occurrence of A in S replaced by B (bytes)
pub fn rep(s: &[u8], a: &[u8], b: &[u8]) -> Vec<u8> {
    if a.is_empty() {
        return s.to_vec();
    }
    let mut o = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(a) {
            o.extend_from_slice(b);
            i += a.len();
        } else {
            o.push(s[i]);
            i += 1;
        }
    }
    o
}
/// sed "s#DIR#W#g" over S
pub fn wsub(s: &[u8], dir: &Path) -> Vec<u8> {
    rep(s, ps(dir).as_bytes(), b"W")
}
pub fn has(s: &[u8], w: &str) -> bool {
    s.windows(w.len().max(1)).any(|x| x == w.as_bytes())
}
/// S with its trailing new lines taken off, as $(…) gives it
pub fn trim(s: &[u8]) -> &[u8] {
    let mut e = s.len();
    while e > 0 && s[e - 1] == b'\n' {
        e -= 1;
    }
    &s[..e]
}
pub fn lossy(s: &[u8]) -> String {
    String::from_utf8_lossy(s).into_owned()
}
/// lines of S not starting with any of PRE
pub fn grep_v(s: &[u8], pre: &[&str]) -> Vec<u8> {
    let mut o = Vec::new();
    for l in s.split_inclusive(|&c| c == b'\n') {
        if !pre.iter().any(|p| l.starts_with(p.as_bytes())) {
            o.extend_from_slice(l);
        }
    }
    o
}
/// "== F" and the file (nothing when there is none) for each of FILES in BASE, BASE as W in them
pub fn files(base: &Path, fs: &[&str]) -> Vec<u8> {
    let mut o = Vec::new();
    for f in fs {
        o.extend_from_slice(format!("== {f}\n").as_bytes());
        o.extend(wsub(&rd(&base.join(f)), base));
    }
    o
}
/// the files and folders under DIR, a line each in byte order: d (a folder), f (a file) with its mode when MODE, l (a link) and
/// where it points; links not followed. None there: "none"
pub fn lsr(dir: &Path, mode: bool) -> String {
    fn walk(d: &Path, rel: &str, mode: bool, o: &mut Vec<(Vec<u8>, String)>) {
        let Ok(r) = std::fs::read_dir(d) else { return };
        for e in r.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let r2 = if rel.is_empty() { n.clone() } else { format!("{rel}/{n}") };
            let Ok(m) = std::fs::symlink_metadata(e.path()) else { continue };
            let p = if mode { format!(" {:o}", perm(&m)) } else { String::new() };
            if m.file_type().is_symlink() {
                o.push((r2.clone().into_bytes(), format!("l {r2} -> {}", std::fs::read_link(e.path()).map(|x| ps(&x)).unwrap_or_default())));
            } else if m.is_dir() {
                o.push((r2.clone().into_bytes(), format!("d{p} {r2}")));
                walk(&e.path(), &r2, mode, o);
            } else {
                o.push((r2.clone().into_bytes(), format!("f{p} {r2}")));
            }
        }
    }
    if std::fs::symlink_metadata(dir).is_err() {
        return "none\n".into();
    }
    let mut v = Vec::new();
    walk(dir, "", mode, &mut v);
    v.sort();
    v.into_iter().map(|(_, l)| l + "\n").collect()
}

// ---------- the gold: bash's side as lib.sh's gold kept it (tests/gold/rs/<OS>.txt), read with rs_gold.rs ----------
pub struct G {
    pub gold: g::Gold,
    pub log: String,
}
impl G {
    /// GSUB+=(N V)
    pub fn set(&mut self, n: &str, v: impl AsRef<[u8]>) {
        self.gold.subs.push((n.to_string(), lossy(v.as_ref())));
    }
    /// the next TAG of bash's gold, its @NAME@ given back this run's values, the same as GOT ($(…): their trailing new
    /// lines aside), as [ "$a" = "$b" ]
    pub fn eq(&mut self, tag: &str, got: &[u8]) -> bool {
        let w = self.gold.next(tag);
        let (a, b) = (trim(&w), trim(got));
        if a == b {
            return true;
        }
        let i = a.iter().zip(b.iter()).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        let cut = |s: &[u8]| lossy(&s[i.saturating_sub(60).min(s.len())..(i + 140).min(s.len())]).replace('\n', "⏎");
        self.log += &format!("\n  {tag} differs at byte {i}:\n    bash:   {}\n    kit-rs: {}", cut(a), cut(b));
        false
    }
    /// gold TAG …'s bytes themselves (bash's side, @NAME@ given back), for a step that compares them its own way
    pub fn next(&mut self, tag: &str) -> Vec<u8> {
        self.gold.next(tag)
    }
    /// what differed since the last take
    pub fn take(&mut self) -> String {
        std::mem::take(&mut self.log)
    }
}

// ---------- running ----------
/// what a program did: its exit code (-1: killed) and its output (2>&1, or stdout alone)
pub struct R {
    pub rc: i32,
    pub o: Vec<u8>,
}
impl R {
    /// out, then ".CODE" (…; echo ".$?")
    pub fn dot_rc(&self) -> Vec<u8> {
        let mut v = self.o.clone();
        v.extend_from_slice(format!(".{}", self.rc).as_bytes());
        v
    }
    /// out, then "." (…; echo .)
    pub fn dot(&self) -> Vec<u8> {
        let mut v = self.o.clone();
        v.push(b'.');
        v
    }
    pub fn s(&self) -> String {
        lossy(&self.o)
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum How {
    /// 2>&1
    Both,
    /// 2>/dev/null
    Out,
    /// stderr only (2>&1 >/dev/null)
    Err,
}

/// the section's state: T (its folder), kit-rs, kit's repo, the gold
pub struct S {
    pub t: PathBuf,
    pub rs: PathBuf,
    pub kit: PathBuf,
    pub rev: String,
    /// lib.sh's PATH: its fake hc (and claude, codex) first
    pub path: String,
    pub g: G,
    n: usize,
}
impl S {
    pub fn p(&self, rel: &str) -> PathBuf {
        self.t.join(rel)
    }
    /// PROG ARGS in CWD with lib.sh's environment, then ENV (UNSET: taken away)
    pub fn x(&mut self, prog: &Path, cwd: &Path, env: &[(&str, &str)], args: &[&str], how: How, input: Option<&[u8]>) -> R {
        let mut c = Command::new(prog);
        c.args(args).current_dir(cwd).env_clear();
        // (ctx.rs's KEEP_ENV: the rest of the runner's environment not given)
        for k in ["PATH", "LANG", "LC_ALL", "LC_CTYPE", "TZ", "TMPDIR", "USER", "LOGNAME", "SHELL", "TERM"] {
            if let Some(v) = std::env::var_os(k) {
                c.env(k, v);
            }
        }
        c.env("HOME", self.t.join("home")).env("PATH", &self.path).env("KIT_TAB_PARENTS", "0").env("KIT_TRANSCRIPT_CHECK", "0");
        c.env("KIT_PROC_TOP", std::process::id().to_string()).env("KIT_RS", &self.rs).env("KIT_PUSH_AUTO", "0").env("KIT_PS_RS", "off");
        // (tests/run.sh, this section: kit-rs as bash's, what only kit-rs does (#335 the patrol's jaywait) left out where they are compared)
        c.env("KIT_RS_AS_BASH", "1");
        for (k, v) in env {
            if *v == UNSET {
                c.env_remove(k);
            } else {
                c.env(k, v);
            }
        }
        self.go(c, how, input)
    }
    fn go(&mut self, mut c: Command, how: How, input: Option<&[u8]>) -> R {
        self.n += 1;
        let f = self.t.join(format!(".out{}", self.n));
        let o = std::fs::File::create(&f).unwrap();
        match how {
            How::Both => {
                c.stdout(o.try_clone().unwrap()).stderr(o);
            }
            How::Out => {
                c.stdout(o).stderr(Stdio::null());
            }
            How::Err => {
                c.stdout(Stdio::null()).stderr(o);
            }
        }
        c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() });
        let mut ch = c.spawn().unwrap_or_else(|e| panic!("{c:?}: {e}"));
        if let Some(i) = input {
            use std::io::Write;
            let mut si = ch.stdin.take().unwrap();
            let _ = si.write_all(i);
        }
        let st = ch.wait().unwrap();
        #[cfg(unix)]
        let rc = {
            use std::os::unix::process::ExitStatusExt;
            st.code().unwrap_or_else(|| 128 + st.signal().unwrap_or(0))
        };
        #[cfg(not(unix))]
        let rc = st.code().unwrap_or(-1);
        let b = rd(&f);
        let _ = std::fs::remove_file(&f);
        R { rc, o: b }
    }
    /// "$KIT" ARGS with KIT_RS=$RS (the old section's kit-rs side: unix/kit, which hands kit-rs what it does), in CWD; ENV's
    /// KIT_RS (off, a wrapper) wins
    pub fn kh(&mut self, cwd: &Path, env: &[(&str, &str)], args: &[&str], how: How, input: Option<&[u8]>) -> R {
        let rs = ps(&self.rs);
        let mut all: Vec<(&str, &str)> = vec![("KIT_RS", rs.as_str())];
        all.extend_from_slice(env);
        let kit = self.kit.join("unix/kit");
        self.x(&kit, cwd, &all, args, how, input)
    }
    /// "$KIT" ARGS (KIT_RS=$RS), 2>&1
    pub fn k(&mut self, cwd: &Path, env: &[(&str, &str)], args: &[&str]) -> R {
        self.kh(cwd, env, args, How::Both, None)
    }
    /// "$RS" ARGS: kit-rs itself, nothing of unix/kit's
    pub fn r(&mut self, cwd: &Path, env: &[(&str, &str)], args: &[&str], how: How) -> R {
        let rs = self.rs.clone();
        self.x(&rs, cwd, env, args, how, None)
    }
    /// lib.sh's gtree DIR (rs_gold.rs's tree)
    pub fn gtree(&self, dir: &Path) -> Vec<u8> {
        self.g.gold.tree(dir).into_bytes()
    }
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn sh_line(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd).args(args).output().ok().map(|o| lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("unix only: the gold is Linux's");
    }
    let kit = t.repo();
    // bash's side: what lib.sh's gold kept (tests/gold/rs/<OS>.txt); none for this OS (the Mac: the old section ran bash live there)
    let Some(gold) = g::Gold::load(t, "rs") else {
        return t.skip("no gold of bash's for this OS (tests/gold/rs): the old section runs bash live here");
    };
    g::umask022(); // (the gold's modes: made under 022)
    let tt = t.dir();
    // (ctx.rs's PATH: bin(), fakes() (its hc, and codex, claude when there are real ones: lib.sh's stubs), the system's)
    let path = format!("{}:{}:{}", ps(&t.bin()), ps(&t.fakes()), std::env::var("PATH").unwrap_or_default());

    let rev = std::fs::read_to_string(kit.join("unix/.rev")).map(|s| s.trim().to_string()).unwrap_or_else(|_| sh_line("git", &["-C", &ps(&kit), "rev-parse", "HEAD"]));
    let mut g = G { gold, log: String::new() };
    g.set("REV", &rev); // (rs.sh: GSUB+=(REV "$REV"))
    let mut s = S { t: tt, rs: t.kit_rs(), kit, rev, path, g, n: 0 };
    let only = std::env::var("RS_PARTS").unwrap_or_else(|_| "abcde".into());
    if only.contains('a') {
        part_a(&mut s, t);
    }
    if only.contains('b') {
        b::run(&mut s, t);
    }
    if only.contains('c') {
        c::run(&mut s, t);
    }
    if only.contains('d') {
        d::run(&mut s, t);
    }
    if only.contains('e') {
        e::run(&mut s, t);
    }
}

/// one card line: TIME KIND AGENT TAB TEXT [EXTRA [PROOF]]
pub fn tl(f: &[&str]) -> String {
    f.join("\t") + "\n"
}
pub fn tm(n: u64) -> String {
    (B0 + n).to_string()
}

/// the fixed-time cards, questions, decisions, channels and tabs in T/rsconf (C), as tests/sh/rs.sh makes them
pub fn rsconf(s: &S) -> PathBuf {
    let c = s.p("rsconf");
    let (td, pd) = (c.join("notes/tasks"), c.join("notes/pending"));
    md(&td);
    md(&pd);
    exe(&s.p("fakedate/date"), "#!/bin/sh\nif [ \"$1\" = +%s ] && [ -n \"$KIT_RS_NOW\" ]; then echo \"$KIT_RS_NOW\"; else exec /bin/date \"$@\"; fi\n");
    let t = tm;
    let mut c1 = String::new();
    for l in [
        tl(&[&t(0), "new", "", "", "大卡：每一種行 \"引號\" \\ 反斜線", "herdr"]),
        tl(&[&t(10), "take", "dev", "t2", "", ""]),
        tl(&[&t(11), "take", "", "m-test/t1h", "", ""]),
        tl(&[&t(12), "from", "rev", "", "", ""]),
        tl(&[&t(20), "set", "", "", "目標一句", "goal"]),
        tl(&[&t(21), "set", "", "", "跑 tests", "verify"]),
        tl(&[&t(22), "set", "", "", "因為", "why"]),
        tl(&[&t(23), "set", "", "", "不動 core", "bounds"]),
        tl(&[&t(30), "act", "dev", "t2", "第一件", "|"]),
        tl(&[&t(31), "act", "dev", "t2", "第二件，等第一件", "1|rev"]),
        tl(&[&t(32), "act", "", "", "第三件 等 CI", "|"]),
        tl(&[&t(33), "act", "dev", "t2", "第四件 waits for a question", "1,2|"]),
        tl(&[&t(34), "act", "dev", "t2", "第五件 等 t9 回", "|m-test/t9"]),
        tl(&[&t(35), "act", "", "t2", "第六件：時間到", "|"]),
        tl(&[&t(36), "give", "", "", "", "3|ops"]),
        tl(&[&t(40), "wait", "dev", "t2", "ci:0123456789abcdef", &format!("3|{}", t(4000))]),
        tl(&[&t(41), "prog", "", "", "跑了一半", "3|running"]),
        tl(&[&t(42), "wait", "dev", "t2", "ask:dbw-9", "4|"]),
        tl(&[&t(43), "wait", "dev", "t2", "ask:t9", "5|"]),
        tl(&[&t(44), "wait", "dev", "t2", &format!("time:{}", t(7200)), &format!("6|{}", t(7200))]),
        tl(&[&t(50), "reply", "dev", "t2", "我在做第一件", ""]),
        tl(&[&t(51), "reply", "", "m-test/t9", "好了，第五件的答案很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長很長", ""]),
        tl(&[&t(52), "fyi", "", "", "站長問：進度？", "dev"]),
        tl(&[&t(53), "notice", "", "", "事件：ci 0123456 queued 排隊", ""]),
        tl(&[&t(54), "notice", "", "", "事件：ci 0123456 running 在跑", ""]),
        tl(&[&t(55), "notice", "", "", "事件：ci 0123456 綠", ""]),
        tl(&[&t(56), "reply", "", "t2", "巡邏：第一件，現在卡在哪？", ""]),
        tl(&[&t(60), "actdone", "dev", "t2", "第一件", "1", "測過 #1"]),
        tl(&[&t(61), "met", "", "", "綠了", "3|ok"]),
        tl(&[&t(62), "page", "", "t2", "/x/y/1210-說明.html", "mac"]),
        tl(&[&t(63), "page", "", "t2", "https://example.com/a/b/?q=1#z", ""]),
        tl(&[&t(63), "page", "", "t2", "/x/y/1210-說明.html", "mac"]),
        tl(&[&t(64), "shot", "dev", "t2", "a.png", "2|1234"]),
        tl(&[&t(65), "shot", "dev", "", "b.png", "|99"]),
        tl(&[&t(70), "meet", "", "t2", "分工", "dev,rev,,m-test/t9"]),
        tl(&[&t(71), "reply", "dev", "t2", "我做 A", ""]),
        tl(&[&t(72), "act", "rev", "", "我做 B", "|"]),
        tl(&[&t(73), "meetstep", "", "", "2", "1"]),
        tl(&[&t(74), "meetopt", "", "", "做法甲", "1"]),
        tl(&[&t(75), "meetopt", "", "", "做法乙", "1"]),
        tl(&[&t(76), "meetrec", "", "", "2", "1"]),
        tl(&[&t(77), "meet", "", "t2", "要不要換", "dev,qa"]),
        tl(&[&t(78), "meetend", "", "", "換", "2"]),
        tl(&[&t(80), "set", "", "", "abc1234 tree1 - - read", "sent"]),
        tl(&[&t(81), "set", "", "", "abc1234def tree1", "reviewed"]),
        tl(&[&t(82), "set", "", "", "abc1234 tree1 - - read", "live:m1"]),
        tl(&[&t(83), "set", "", "", "file:deadbeef", "live:m2"]),
        tl(&[&t(84), "set", "", "", "abc12 - fff9 tree1", "live"]),
        tl(&[&t(90), "ask", "dev", "t2", "要你同意", "dbw-9"]),
        tl(&[&t(91), "ask", "dev", "t2", "驗收", "accept-9"]),
        tl(&[&t(92), "ask", "dev", "t2", "看就好", "fyi-9"]),
        tl(&[&t(93), "ask", "dev", "t2", "舊題", "gone-9"]),
        tl(&[&t(94), "note", "dev", "t2", "一行\u{1f}兩行", ""]),
        tl(&[&t(95), "hc", "dev", "t2", "hc 訊息", "t7"]),
    ] {
        c1 += &l;
    }
    wr(&td.join("1.tsv"), c1);
    wr(&td.join("2.tsv"), [tl(&[&t(100), "new", "", "", "做完的卡", "ops"]), tl(&[&t(101), "act", "dev", "t2", "一件", "|"]), tl(&[&t(102), "actdone", "dev", "t2", "一件", "1"]), tl(&[&t(103), "done", "dev", "t2", "下次早點", "", "測過"])].concat());
    wr(&td.join("3.tsv"), [tl(&[&t(200), "new", "dev", "t2", "私人的卡", ""]), tl(&[&t(201), "set", "", "", "1", "private"]), tl(&[&t(202), "act", "dev", "t2", "秘密", "|"]), tl(&[&t(203), "reply", "dev", "t2", "秘密的話", ""])].concat());
    wr(&td.join("4.tsv"), [tl(&[&t(300), "new", "", "", "目標超標：合併 59.9", "ops"]), tl(&[&t(301), "set", "", "", &format!("dev|{}|12/10 12:00|合併 ≤ 30", t(3600)), "goalcard"]), tl(&[&t(302), "set", "", "", "review", "state"]), tl(&[&t(303), "ask", "", "", "擋目標", "goal-q"])].concat());
    // bad data: a cut line, an unknown kind, cut UTF-8, CR, no new line at the end
    let mut c5: Vec<u8> = tl(&[&t(400), "new", "", "", "根因：壞資料的卡", ""]).into_bytes();
    c5.extend(format!("{}\tact\n", t(401)).bytes());
    c5.extend(tl(&[&t(402), "frobnicate", "dev", "t2", "不知道的動詞", "x"]).bytes());
    c5.extend(format!("{}\tact\tdev\tt2\t", t(403)).bytes());
    c5.extend_from_slice(b"\xe4\xb8\xad\xe6\x96\x87\xe4\xb8\t|\n");
    c5.extend(format!("{}\treply\tdev\tt2\t", t(404)).bytes());
    c5.extend_from_slice(b"\xff\xfe bad bytes \x80\t\n");
    c5.extend_from_slice(b"notatime\treply\tdev\tt2\tskipped\t\n");
    c5.extend(format!("{}\twait\tdev\tt2\tci:abc\t1|\r\n", t(405)).bytes());
    c5.extend(format!("{}\tmeetstep\t\t\t1.5\t1\n", t(406)).bytes());
    c5.extend(format!("{}\tset\t\t\tdoing\tstate", t(407)).bytes());
    wr(&td.join("5.tsv"), c5);
    wr(&td.join("6.tsv"), "");
    wr(&td.join("7.tsv"), tl(&[&t(500), "reply", "dev", "t2", "沒有 new 的卡", ""]));
    wr(&td.join("10.tsv"), [tl(&[&t(600), "new", "", "", "舊的卡", "infra"]), tl(&[&t(601), "take", "dev", "t2", "", ""]), tl(&[&t(602), "act", "dev", "t2", "沒動", "|"])].concat());
    wr(
        &td.join("11.tsv"),
        [tl(&[&t(700), "new", "", "", "等 t9 回", "herdr"]), tl(&[&t(701), "act", "dev", "t2", "問 t9", "|"]), tl(&[&t(702), "wait", "dev", "t2", "ask:t9", "1|"]), tl(&[&t(703), "reply", "", "m-test/t9", "回了，這是一句超過四十個字的回覆，看 kit 會不會在四十個字的地方切掉它，後面還有字", ""])].concat(),
    );
    let l = "重跑 CI abc1234def，這次還是紅的，看起來是同一個測試在 Windows 上逾時，要再查一次為什麼會這樣子";
    wr(
        &td.join("13.tsv"),
        [
            tl(&[&t(1300), "new", "dev", "t2", "重複的卡", "ops"]),
            tl(&[&t(1301), "take", "dev", "t2", "", ""]),
            tl(&[&t(1302), "act", "dev", "t2", &format!("{l} 第 1 次"), "|"]),
            tl(&[&t(1303), "reply", "dev", "t2", &format!("{l} 第 2 次！"), ""]),
            tl(&[&t(1304), "fyi", "", "t2", "重跑 CI 9876543210，這次還是紅的，看起來是同一個測試在 Windows 上逾時，要再查一次為什麼會這樣子 3", ""]),
            tl(&[&t(1305), "reply", "", "", "巡邏：#13 提醒 dev 2 次都沒動（行動 #1 派了還沒動：x），請改派或決定", ""]),
            tl(&[&t(1306), "reply", "", "", "巡邏：很久沒有動靜，現在卡在哪？", ""]),
            tl(&[&t(1307), "notice", "", "", "巡邏：很久沒有動靜，現在卡在哪？", ""]),
            tl(&[&t(1308), "act", "", "", "短的", "|"]),
            tl(&[&t(1309), "act", "", "", "短的", "|"]),
            tl(&[&t(1310), "act", "", "", "短的", "|"]),
        ]
        .concat(),
    );
    wr(
        &td.join("14.tsv"),
        [
            tl(&[&t(1400), "new", "dev", "t2", "做完沒收的卡", "ops"]),
            tl(&[&t(1401), "take", "dev", "t2", "", ""]),
            tl(&[&t(1402), "act", "dev", "t2", "一件", "|"]),
            tl(&[&t(1403), "act", "dev", "t2", "兩件", "|"]),
            tl(&[&t(1404), "actdone", "dev", "t2", "一件", "1", "測過 #1"]),
            tl(&[&t(1405), "actdone", "dev", "t2", "兩件", "2", "這是很長的證明，超過六十個字的話會被切掉，看看會不會切在對的地方，後面還有更多字更多字更多字"]),
        ]
        .concat(),
    );
    std::fs::copy(td.join("2.tsv"), td.join("02.tsv")).unwrap(); // (not a card's name: left out)
    let pq = |id: &str, ls: &[&str]| wr(&pd.join(id), ls.iter().map(|l| format!("{l}\n")).collect::<String>());
    pq("dbw-9", &["", "", "/w", &t(89), "要你同意：寫正式資料庫", "1 2 x3", "t2", "dev", "是", "否", "\tsign", "\tsay\t好", "\tin\tt2", "\tblocking"]);
    pq("accept-9", &["", "", "/w", &t(90), "驗收：大卡", "12 07", "t2", "dev", "通過", "要改", "\tdefault\t通過", &format!("\tauto\t{}", t(86400)), "\tpage\t/x/驗收.html", "\tpage\tmac:/y/z.htm", "\tpage\thttps://e.com/p/", "\tthen\t合併"]);
    pq("fyi-9", &["", "", "", &t(91), "看一下 \"這個\"\t有 tab", "", "", "dev", "\tfyi", "\tstep\t打開\tkit x\t\t/a/b.html", "\tstep\t只有字", "\tcheck\ttrue", "\tcheckres\tfail\t12\t還沒", "\tcheckwhat\t看檔案"]);
    pq("goal-q", &["", "", "", &t(300), "目標卡上的題", "", "", "dev"]);
    pq("dead-1", &["x", "999999", "", &t(5), "程式已經不在", "", "", ""]);
    pq("empty-1", &["", "", "", &t(5), "", "", "", "dev"]);
    pq("x.tmp", &["", "", "", &t(5), "暫存", "", "", "dev"]);
    pq("nt-1", &["", "", "", &t(95), "機器的事", "", "", "dev", "\tnotask\t整台的事", "\tsay\tkit x", "\tin\tt7", "\tthen\t會重開"]);
    wr(&c.join("decisions.log"), format!("{}\tdbw-1\t問\t是\th\tt2\tdev\t\tSIG\tphone\tjay\n{}\tq2\t問二\t否\th\t\t\t\t\t\t\nbad\tline\n{}\told\t很舊\t是\th\n", t(100), t(200), B0 - 90000));
    wr(&c.join("office.conf"), "machine=rsm\n");
    wr(&c.join("tabs/t2/tab.tsv"), "agent\tdev\ntask\t10\n");
    wr(&c.join("tabs/t3/tab.tsv"), "agent\trev\n");
    md(&c.join("notes/channels"));
    wr(
        &c.join("notes/channels/qt-app.tsv"),
        [
            tl(&[&t(10), "say", "", "", "可以了嗎", ""]),
            tl(&[&t(11), "deliver", "dev", "t2", "sent", "1"]),
            tl(&[&t(12), "say", "", "", "[#qt-app #3] 開工：x。分工：做後端（dev）", ""]),
            tl(&[&t(13), "deliver", "dev", "t2", "sent", "2"]),
            tl(&[&t(14), "say", "", "", "第三個", ""]),
            tl(&[&t(15), "deliver", "rev", "t3", "queued", "3"]),
            tl(&[&t(16), "say", "dev", "t2", "agent 說的", ""]),
            tl(&[&t(17), "deliver", "dev", "t2", "sent", "4"]),
            tl(&[&t(18), "reply", "dev", "t2", "回 1", "1"]),
            tl(&[&t(19), "say", "", "", "第六", ""]),
            tl(&[&t(20), "deliver", "", "t2", "sent", "6"]),
            tl(&[&t(21), "nudge", "", "", "", "6"]),
        ]
        .concat(),
    );
    wr(&c.join("notes/channels/ops.tsv"), [tl(&[&t(30), "say", "", "", "ops 的問題", ""]), tl(&[&t(31), "deliver", "dev", "", "sent", "1.0"])].concat());
    std::fs::copy(c.join("notes/channels/ops.tsv"), c.join("notes/channels/Bad.tsv")).unwrap();
    wr(
        &td.join("12.tsv"),
        [
            tl(&[&t(800), "new", "", "", "開會的卡", "ops"]),
            tl(&[&t(801), "take", "dev", "t2", "", ""]),
            tl(&[&t(802), "meet", "", "t2", "要不要改", "dev,qa"]),
            tl(&[&t(803), "act", "dev", "t2", "看 wait 的", "|"]),
            tl(&[&t(804), "act", "dev", "t2", "等 X", "|"]),
            tl(&[&t(805), "wait", "dev", "t2", "ask:gone-x", "2|"]),
            tl(&[&t(806), "act", "rev", "t3", "等 t3 回", "|"]),
            tl(&[&t(807), "wait", "rev", "t3", "act:5#1", &format!("3|{}", t(900))]),
            tl(&[&t(808), "met", "", "", "好了", "3|done"]),
            tl(&[&t(809), "act", "", "", "給 rev", "|rev"]),
            tl(&[&t(810), "wait", "", "", "ask:dbw-9", "4|"]),
            tl(&[&t(811), "prog", "", "", "撤了", "4|withdrawn"]),
        ]
        .concat(),
    );
    c
}

/// PATH with the fake date first (FX)
pub fn fx(s: &S) -> String {
    format!("{}:{}", ps(&s.p("fakedate")), s.path)
}

fn part_a(s: &mut S, t: &mut Ctx) {
    let o = s.r(&s.t.clone(), &[], &["--commit"], How::Out);
    t.check("kit-rs --commit: this kit's commit", lossy(trim(&o.o)) == s.rev, &[&o.s(), &s.rev.clone()]);
    let c = rsconf(s);
    let (td, cs) = (c.join("notes/tasks"), ps(&c));
    let fxp = fx(s);
    let tdir = s.t.clone();
    let host = Some(sh_line("hostname", &["-s"])).filter(|x| !x.is_empty()).unwrap_or_else(|| sh_line("uname", &["-n"]));
    // goldk: kit-rs's bytes for kit ARGS, their sha256 a line (tests/sh/rs-gold.txt: what bash printed)
    let mut lines = String::new();
    let mut goldk = |s: &mut S, z: &str, now: u64, tab: Option<&str>, agent: Option<&str>, args: &[&str]| {
        let ns = now.to_string();
        let mut env = vec![("AGENTKIT_CONFIG", cs.as_str()), ("KIT_RS_AS_BASH", "1"), ("KIT_RS_NOW", ns.as_str()), ("TZ", z), ("PATH", fxp.as_str())];
        if let Some(tb) = tab {
            env.push(("KIT_TAB", tb));
        }
        if let Some(a) = agent {
            env.push(("KIT_AGENT", a));
        }
        if tab == Some("") {
            env.push(("HC_TERMINAL_ID", ""));
        }
        let o = s.r(&tdir, &env, args, How::Out);
        let o = rep(&o.dot_rc(), ps(&tdir).as_bytes(), b"T");
        // (this machine's name as H: not after or before a letter, digit, . or -; a card's level, #355: kit-rs's, bash never had it)
        let w = |c: u8| c.is_ascii_alphanumeric() || c == b'.' || c == b'-';
        let hb = host.as_bytes();
        let mut x = Vec::new();
        let mut i = 0;
        while i < o.len() {
            if !hb.is_empty() && o[i..].starts_with(hb) && !(i > 0 && w(o[i - 1])) && !o.get(i + hb.len()).is_some_and(|&c| w(c)) {
                x.push(b'H');
                i += hb.len();
            } else {
                x.push(o[i]);
                i += 1;
            }
        }
        for lv in ["緊急", "優先", "一般", "不急"] {
            x = rep(&x, format!(", \"level\": \"{lv}\"").as_bytes(), b"");
        }
        lines += &format!("{z} {} tab={} {}\t{}\n", now - B0, tab.unwrap_or(""), args.join(" "), hex(&kit_rs::sha::sha256(&x)));
    };
    let (mut nc, mut nd) = (0u32, 0u32);
    let mut why = String::new();
    for z in ["Asia/Taipei", "UTC", "America/Los_Angeles"] {
        for n in [100u64, 4000, 7300, 90000, 400000] {
            let now = B0 + n;
            goldk(s, z, now, None, None, &["pending", "--json"]);
            goldk(s, z, now, None, None, &["pending"]);
            goldk(s, z, now, None, None, &["task", "list", "--json"]);
            goldk(s, z, now, None, None, &["task", "list", "--json", "--all"]);
            goldk(s, z, now, None, None, &["task", "list"]);
            goldk(s, z, now, None, None, &["task", "list", "--json", "--find", "第五"]);
            goldk(s, z, now, None, None, &["task", "list", "--json", "--state", "review"]);
            goldk(s, z, now, None, None, &["task", "list", "--json", "--since", "2h"]);
            for cd in ["1", "2", "3", "4", "5", "7", "10", "11"] {
                goldk(s, z, now, None, None, &["task", "show", cd, "--json"]);
            }
            // cmps: kit status's tasks and pending (kit-rs's), the same as bash's
            for a in [&["status", "--json", "--fields", "tasks,pending"][..], &["status", "--json", "--fields", "tasks", "--lite"]] {
                let ns = now.to_string();
                let o = s.kh(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS_NOW", &ns), ("TZ", z), ("PATH", &fxp)], a, How::Out, None);
                nc += 1;
                // (bash's bad bytes as kit-rs's U+FFFD: u8)
                let w = lossy(&s.g.next("kb")).into_bytes();
                if trim(&w) != trim(&o.dot()) {
                    nd += 1;
                    why += &format!("\n  differs ({z}, now {now}): kit {}", a.join(" "));
                }
            }
            for tb in ["t2", "t3", "m-test/t9"] {
                goldk(s, z, now, Some(tb), Some("dev9"), &["task", "stopcheck"]);
                goldk(s, z, now, Some(tb), None, &["task", "stopcheck", "--json"]);
            }
            goldk(s, z, now, Some(""), None, &["task", "stopcheck", "--json"]);
        }
    }
    let rg = s.kit.join("tests/sh/rs-gold.txt");
    let want = rds(&rg);
    let ng = lines.lines().count();
    let gd: Vec<String> = want.lines().zip(lines.lines()).filter(|(a, b)| a != b).take(10).map(|(a, b)| format!("< {a}\n> {b}")).collect();
    println!("kit-rs: fixed time: {nc} compared, {nd} differ; {ng} against the bytes bash printed");
    t.check(
        &format!("fixed time, 3 time zones: task list, show, pending (--json and the list), stopcheck: kit-rs the bytes bash printed (rs-gold.txt, {ng}); status's tasks and pending: the same as bash ({nc} compared, {nd} differ)"),
        nd == 0 && nc == 30 && ng > 300 && rg.is_file() && gd.is_empty() && want.lines().count() == ng,
        &[&gd.join("\n"), &why],
    );

    // ---------- kit office patrol and mine (#291), on a copy of the state: the output and the files after the same as bash's ----------
    // cmpp: kit ARGS on two copies of the state: bash's reads (KIT_RS_CHECK: bash's printed, kit-rs's compared; its kit task,
    // kit pending: kit-rs's) and kit-rs's (KIT_RS_AS_BASH: kit-rs's cards as bash's), the same output and files after
    let cmpp = |s: &mut S, env: &[(&str, &str)], z: &str, now: u64, args: &[&str], why: &mut String| -> bool {
        let (pa, pb) = (s.p("pa"), s.p("pb"));
        let mut o = Vec::new();
        for (p, chk) in [(&pa, true), (&pb, false)] {
            rm(p);
            cpr(&c, p);
            let ns = now.to_string();
            let pss = ps(p);
            let mut e = vec![("AGENTKIT_CONFIG", pss.as_str()), ("KIT_RS_AS_BASH", "1"), ("KIT_RS_NOW", ns.as_str()), ("TZ", z), ("PATH", fxp.as_str())];
            if chk {
                e.push(("KIT_RS_CHECK", "1"));
            }
            e.extend_from_slice(env);
            let r = s.k(&tdir, &e, args);
            o.push(rep(&r.dot_rc(), pss.as_bytes(), b"X"));
        }
        let ok = o[0] == o[1] && s.gtree(&pa) == s.gtree(&pb);
        if !ok {
            *why += &format!("\n  differs ({z}, now {now}): kit {}\n    bash:   {}\n    kit-rs: {}", args.join(" "), lossy(&o[0]).replace('\n', "⏎"), lossy(&o[1]).replace('\n', "⏎"));
        }
        ok
    };
    let (mut nc, mut nd) = (0u32, 0u32);
    let mut why = String::new();
    wr(&c.join("patrol.beat"), format!("{}\n", B0 + 50));
    for z in ["Asia/Taipei", "UTC"] {
        for n in [100u64, 4000, 7300, 90000] {
            for a in [&["office", "patrol", "--json"][..], &["office", "patrol"], &["office", "patrol", "--json", "--idle", "1"], &["office", "patrol", "--nudge"], &["office", "patrol", "--json", "--nudge", "--idle", "1"], &["office", "mine", "--json"]] {
                nc += 1;
                if !cmpp(s, &[], z, B0 + n, a, &mut why) {
                    nd += 1;
                }
            }
        }
    }
    rm(&c.join("patrol.beat"));
    rm(&c.join("down.tsv"));
    t.check(&format!("kit office patrol (--nudge too), mine: with kit-rs's cards and parts the same output and files as bash alone ({nc} compared, {nd} differ)"), nd == 0 && nc == 48, &[&why]);
    // kit office mine in kit-rs: a red run a repo, a tab's reply after an answer from the App, one cleared, --cleared, --clear, a
    // --default whose time came
    let ev = [
        tl(&[&tm(60), "ci", "abc1234def5678", "fail", "#12 CI 紅（abc1234）：② Unit 2/2 沒過", "repo1", "app-ci"]),
        tl(&[&tm(61), "ci", "k2", "ok", "綠", "repo2", "app-ci"]),
        tl(&[&tm(62), "ci", "k3", "fail", "沒有冒號", "", "sender9"]),
        tl(&[&tm(63), "ci", "k4", "fail", "又紅：\"x\"", "repo3", "app-ci"]),
        tl(&[&tm(64), "deploy", "x", "ok", "y", "", ""]),
    ]
    .concat();
    wr(&td.join("events.tsv"), ev);
    let dkeep = rd(&c.join("decisions.log"));
    add(&c.join("decisions.log"), format!("{}\tdbw-9\t問\t是\th\tt2\tdev\t\t\tdesktop\tjay\n", tm(40)));
    wr(&td.join("mine-cleared.tsv"), format!("{}\tt2\tci:k3\n", tm(70)));
    let (mut nc, mut nd) = (0u32, 0u32);
    let mut why = String::new();
    wr(&c.join("patrol.beat"), format!("{}\n", B0 + 50));
    for z in ["Asia/Taipei", "UTC"] {
        for n in [100u64, 4000, 90000] {
            for a in [&["office", "mine", "--json"][..], &["office", "mine"], &["office", "mine", "--cleared"], &["office", "mine", "--cleared", "--json"]] {
                nc += 1;
                if !cmpp(s, &[], z, B0 + n, a, &mut why) {
                    nd += 1;
                }
            }
        }
    }
    let x81 = "x".repeat(81);
    for (e, a) in [
        (&[][..], &["office", "mine", "--clear", "ci:k2"][..]),
        (&[], &["office", "mine", "--json", "--frob"]),
        (&[], &["office", "mine", "--json", "--clear", "ask:q1"]),
        (&[], &["office", "mine", "--clear", "a b"]),
        (&[], &["office", "mine", "--clear"]),
        (&[], &["office", "mine", "--clear", &x81, "--json"]),
        (&[("QUIET", "1")], &["office", "mine", "--clear", "ci:k4"]),
    ] {
        nc += 1;
        if !cmpp(s, e, "UTC", B0 + 100, a, &mut why) {
            nd += 1;
        }
    }
    for f in ["patrol.beat", "down.tsv", "notes/tasks/events.tsv", "notes/tasks/mine-cleared.tsv"] {
        rm(&c.join(f));
    }
    wr(&c.join("decisions.log"), dkeep);
    t.check(&format!("kit office mine (kit-rs): the same output and files as bash alone, the list, --json, --cleared, --clear ({nc} compared, {nd} differ)"), nd == 0 && nc == 31, &[&why]);

    // ---------- kit channel list, show (kit-rs): office.conf's channels and the cards' ----------
    let okeep = rd(&c.join("office.conf"));
    add(&c.join("office.conf"), "channel.qt-app.repos=qt-app,herdr-jay\nchannel.qt-app.agents=dev,t3\r\nchannel.ops.agents=rev,,dev\nchannel.ops.lead=t2\nchannel.qt-app.repos=again\nchannel.Bad.repos=x\nchannel.empty.lead=\nchannel.q\"x.repos=a\\b\nboss=rev\n");
    let (mut nc, mut nd) = (0u32, 0u32);
    let mut why = String::new();
    let cmpk = |s: &mut S, now: u64, args: &[&str], why: &mut String, nc: &mut u32, nd: &mut u32| {
        let ns = now.to_string();
        let o = s.r(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS_NOW", &ns), ("TZ", "UTC"), ("PATH", &fxp)], args, How::Out);
        *nc += 1;
        if !s.g.eq("kb", &o.dot()) {
            *nd += 1;
            *why += &format!("\n  differs (UTC, now {now}): kit {}{}", args.join(" "), s.g.take());
        }
    };
    for a in [&[][..], &["--json"], &["--agent", "dev"], &["--json", "--agent", "rev"], &["--agent", "m-test/t9", "--json"], &["--agent", "Bad"]] {
        let mut v = vec!["channel", "list"];
        v.extend_from_slice(a);
        cmpk(s, B0 + 4000, &v, &mut why, &mut nc, &mut nd);
    }
    for a in [&["status", "--json", "--fields", "channels"][..], &["status", "--json", "--fields", "tasks,channels"]] {
        let ns = (B0 + 4000).to_string();
        let o = s.kh(&tdir, &[("AGENTKIT_CONFIG", &cs), ("KIT_RS_NOW", &ns), ("TZ", "UTC"), ("PATH", &fxp)], a, How::Out, None);
        nc += 1;
        if trim(lossy(&s.g.next("kb")).as_bytes()) != trim(&o.dot()) {
            nd += 1;
            why += &format!("\n  differs: kit {}", a.join(" "));
        }
    }
    add(
        &c.join("notes/channels/qt-app.tsv"),
        [tl(&[&tm(22), "say", "dev", "t2", "附檔的 \"x\"", "/a/b/c.png\u{1f}C:\\x\\y.txt", "t9"]), tl(&[&tm(23), "say", "", "t2", "[#qt-app #3] 開工：做。分工：dev 做", ""]), tl(&[&tm(24), "reply", "", "", "回 1.5", "1.5"]), tl(&[&tm(25), "deliver", "dev", "t2", "failed", "7"])].concat(),
    );
    for n in [30u64, 4000, 90000] {
        for ch in ["qt-app", "ops", "empty", "none"] {
            cmpk(s, B0 + n, &["channel", "show", ch, "--json"], &mut why, &mut nc, &mut nd);
            cmpk(s, B0 + n, &["channel", "show", ch], &mut why, &mut nc, &mut nd);
        }
    }
    cmpk(s, B0 + 4000, &["channel", "show", "qt-app", "--limit", "2", "--json"], &mut why, &mut nc, &mut nd);
    cmpk(s, B0 + 4000, &["channel", "show", "qt-app", "--limit", "0"], &mut why, &mut nc, &mut nd);
    cmpk(s, B0 + 4000, &["channel", "show", "qt-app", "--limit", "x"], &mut why, &mut nc, &mut nd);
    wr(&c.join("office.conf"), okeep);
    cmpk(s, B0 + 4000, &["channel", "list", "--json"], &mut why, &mut nc, &mut nd);
    cmpk(s, B0 + 4000, &["channel", "list"], &mut why, &mut nc, &mut nd);
    t.check(&format!("kit channel list, show (kit-rs), kit status's channels: the same bytes as bash ({nc} compared, {nd} differ)"), nd == 0 && nc == 37, &[&why]);

    // ---------- kit tab list (kit-rs): the tabs kit opened, live or not, items; KIT_VERSION and KIT_API read from unix/kit ----------
    let tc = s.p("tabconf");
    for d in ["tabs/t2", "tabs/t10", "tabs/home", "tabs/.x", "tabs/a b"] {
        md(&tc.join(d));
    }
    wr(&tc.join("machine.yaml"), "");
    wr(&tc.join("tabs/t2/tab.tsv"), format!("tool\tclaude\nagent\tdev\ndir\t/w/a \"q\"\nmade\t1796700000\npid\t{}\nitem\trule\tr1\tagent\nitem\tskill\ts1\ttab\nagent\tother\n", std::process::id()));
    wr(&tc.join("tabs/t10/tab.tsv"), "tool\tcodex\npid\t999999\n");
    wr(&tc.join("tabs/a b/tab.tsv"), "tool\tomp\n");
    wr(&tc.join("tabs/.x/tab.tsv"), "tool\tx\n");
    let tcs = ps(&tc);
    let (mut nc, mut nd) = (0u32, 0u32);
    let mut why = String::new();
    for a in [&[][..], &["--json"], &["--bogus"], &["t2"]] {
        let mut v = vec!["tab", "list"];
        v.extend_from_slice(a);
        let o = s.k(&tdir, &[("AGENTKIT_CONFIG", &tcs)], &v);
        nc += 1;
        if !s.g.eq("tab", &o.dot_rc()) {
            nd += 1;
            why += &format!("\n  differs: kit {}{}", v.join(" "), s.g.take());
        }
    }
    let o = s.r(&tdir, &[("AGENTKIT_CONFIG", &tcs), ("KIT_RS_SH", &ps(&s.kit.join("unix/kit")))], &["tab", "list", "--json"], How::Out);
    nc += 1;
    if !s.g.eq("tab", &o.o) {
        nd += 1;
        why += &s.g.take();
    }
    rm(&tc.join("machine.yaml"));
    let o = s.k(&tdir, &[("AGENTKIT_CONFIG", &tcs)], &["tab", "list", "--json"]);
    nc += 1;
    if !s.g.eq("tab", &o.o) {
        nd += 1;
        why += &s.g.take();
    }
    t.check(&format!("kit tab list (kit-rs): the same bytes as bash ({nc} compared, {nd} differ)"), nd == 0 && nc == 6, &[&why]);
    let o = s.r(&tdir, &[("AGENTKIT_CONFIG", &cs), ("TZ", "UTC"), ("KIT_RS_NOW", &(B0 + 4000).to_string())], &["task", "show", "11", "--json"], How::Out);
    let hm = (B0 + 703) % 86400;
    let o5 = s.r(&tdir, &[("AGENTKIT_CONFIG", &cs)], &["task", "show", "5", "--json"], How::Out);
    t.check(
        "kit-rs: cut UTF-8 kept, bad bytes U+FFFD in --json (#152: strict UTF-8), the stuck line with the reply's time here",
        has(&o.o, &format!("等 t9 回（dev，t9 {:02}:{:02} 回了：", hm / 3600, hm / 60 % 60)) && has(&o5.o, "\"text\": \"\u{fffd}\u{fffd} bad bytes \u{fffd}\"") && !o5.o.contains(&0xff),
        &[&o.s(), &o5.s()],
    );
    let o = s.r(&tdir, &[("AGENTKIT_CONFIG", &cs)], &["task", "show", "99", "--json"], How::Out);
    let e = s.r(&tdir, &[("AGENTKIT_CONFIG", &cs)], &["task", "frob"], How::Err);
    let use_ = format!("kit: {}", lossy(trim(&rd(&s.kit.join("rs/src/task_use.txt")))));
    t.check(
        "kit-rs: no such card, a word kit task does not take: bash's words, exit 1",
        o.rc == 1 && lossy(trim(&o.o)) == "{\"error\": {\"code\": \"not_found\", \"message\": \"沒有任務 #99（打 kit task list 看有哪些）\"}}" && e.rc == 1 && lossy(trim(&e.o)) == use_,
        &[&o.s(), &e.s()],
    );
}
