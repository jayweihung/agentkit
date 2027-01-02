//! the script files themselves (tests/sh/code.sh, tests/ps/code.ps1): what stays once unix/kit and windows/kit.ps1 are gone
//! (#291) is unix/install.sh (macOS' /bin/sh is a bash 3.2) and windows/install.ps1 (Windows PowerShell 5.1); the two kits
//! are checked while they are still there. And the CI's own test step on the Mac (.ci/mac/kit-test.sh): what it does when it could not test.
use crate::ctx::Ctx;

pub fn run(t: &mut Ctx) {
    let r = t.repo();
    if !t.win() {
        // ($var right before a byte that is not ASCII: bash 3.2 reads it as part of the name; grep -nE "\$[A-Za-z_][A-Za-z0-9_]*[^ -~]")
        let bad = |s: &[u8]| {
            (0..s.len()).any(|i| {
                if s[i] != b'$' || !(s.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')) {
                    return false;
                }
                let mut j = i + 2;
                while s.get(j).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                    j += 1;
                }
                s.get(j).is_some_and(|&c| !(b' '..=b'~').contains(&c))
            })
        };
        let files: Vec<String> = ["unix/kit-gone.sh", "unix/install.sh"].iter().filter_map(|f| std::fs::read(r.join(f)).ok().filter(|b| b.split(|&c| c == b'\n').any(bad)).map(|_| f.to_string())).collect();
        t.check("no $var directly before non-ASCII (bash 3.2 reads it as part of the name)", files.is_empty(), &[&files.join(" ")]);
        mac_step(t, &r);
        return;
    }
    let nobom: Vec<&str> = ["windows/kit.ps1", "windows/install.ps1"]
        .into_iter()
        .filter(|f| std::fs::read(r.join(f)).is_ok_and(|b| !b.starts_with(b"\xef\xbb\xbf")))
        .collect();
    t.check("kit.ps1 and install.ps1 start with a UTF-8 BOM (needed by PowerShell 5.1)", nobom.is_empty() && r.join("windows/install.ps1").is_file(), &[&nobom.join(" ")]);
    // (Select-String '\?\?|\?\.|\s&&\s|\s\|\|\s', a comment line left out)
    let ps7 = |l: &str| {
        let b = l.as_bytes();
        let ws = |c: u8| c.is_ascii_whitespace();
        l.contains("??") || l.contains("?.") || (1..b.len().saturating_sub(2)).any(|i| ws(b[i - 1]) && ws(b[i + 2]) && (&b[i..i + 2] == b"&&" || &b[i..i + 2] == b"||"))
    };
    let mut bad = Vec::new();
    for f in ["windows/kit.ps1", "windows/install.ps1"] {
        for (n, l) in t.read(&r.join(f)).lines().enumerate() {
            if !l.trim_start().starts_with('#') && ps7(l) {
                bad.push(format!("{f}:{}: {l}", n + 1));
            }
        }
    }
    t.check("no PowerShell 7-only syntax (?? ?. && ||)", bad.is_empty(), &[&bad.join("\n")]);
}

/// (#1044) the Mac's test step with a runner that never ends, then as an account it does not know: red both times (10 is "not run",
/// and the CI publishes all the same), saying which sections had not ended
fn mac_step(t: &mut Ctx, r: &std::path::Path) {
    let d = t.dir().join("mac-step");
    let (repo, bin) = (d.join("repo"), d.join("tools/rust-1.99.1/bin"));
    let sh = |f: std::path::PathBuf, s: &str| {
        t.w(&f, format!("#!/bin/sh\n{s}\n"));
        t.run("chmod", &["755", &f.to_string_lossy()]);
    };
    t.w(repo.join(".ci/mac/kit-test.sh"), std::fs::read(r.join(".ci/mac/kit-test.sh")).unwrap_or_default());
    sh(repo.join(".ci/mac/kit-rs.sh"), "exit 0");
    sh(d.join("runner"), "case \" $* \" in *' --list '*) echo one-done; echo never-ends; exit 0 ;; esac\necho '  one-done         1s  ok'\nexec sleep 60");
    sh(bin.join("cargo"), &format!("case \" $* \" in *message-format*) echo '{{\"name\":\"e2e\",\"executable\":\"{}\"}}' ;; esac", d.join("runner").display()));
    sh(bin.join("rustc"), "exit 0");
    let g = t.run("sh", &["-c", "cd \"$0\" && git init -q . && for m in a b; do git -c user.name=t -c user.email=t@t commit -q --allow-empty -m $m; done && git rev-parse HEAD~1 HEAD", &repo.to_string_lossy()]);
    let (base, head) = g.text().trim().split_once('\n').unwrap_or_default();
    let step = |user: &str| {
        let (h, c) = (format!("HOME={}", d.display()), format!("CI_TOOLS={}", d.join("tools").display()));
        let (b, s, u) = (format!("CI_PUSHED={base}"), format!("CI_SHA={head}"), format!("USER={user}"));
        t.run("env", &[&h, &c, &b, &s, &u, "KIT_MAC_SEC=2", "/bin/bash", &repo.join(".ci/mac/kit-test.sh").to_string_lossy()])
    };
    let (late, who) = (step("qtmt"), step("someone"));
    t.check("the Mac's test step out of time: red, the section that had not ended named, not the one that had", late.rc == 1 && late.has("沒跑完的： never-ends") && !late.has("沒跑完的： one-done"), &[&g, &late]);
    t.check("the Mac's test step as an account it does not know: red, its name said", who.rc == 1 && who.has("不認得的帳號 someone"), &[&who]);
}
