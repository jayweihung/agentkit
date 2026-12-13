//! the script files themselves (tests/sh/code.sh, tests/ps/code.ps1): what stays once unix/kit and windows/kit.ps1 are gone
//! (#291) is unix/install.sh (macOS' /bin/sh is a bash 3.2) and windows/install.ps1 (Windows PowerShell 5.1); the two kits
//! are checked while they are still there.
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
        return;
    }
    let nobom: Vec<&str> = ["windows/kit.ps1", "windows/install.ps1", "tests/run.ps1"]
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
