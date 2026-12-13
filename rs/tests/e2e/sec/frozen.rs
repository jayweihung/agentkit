//! the repo's own files: unix/kit only a mark for older kits' self-update, tests/sections.txt well formed, the files of rs/ with
//! a line of their own used by main.rs alone, no conflict markers. Linux and Mac only.
use crate::ctx::Ctx;
use std::path::{Path, PathBuf};

fn rs_files(d: &Path, o: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_files(&p, o);
        } else if p.extension().is_some_and(|x| x == "rs") {
            o.push(p);
        }
    }
}
/// grep -E "(^|[^a-z_])M::": M:: at a line's start or after a byte not a-z or _
fn uses(s: &str, m: &str) -> bool {
    let pat = format!("{m}::");
    s.lines().any(|l| l.match_indices(&pat).any(|(i, _)| i == 0 || !matches!(l.as_bytes()[i - 1], b'a'..=b'z' | b'_')))
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("Linux and Mac only");
    }
    let r = t.repo();
    // ---------- unix/kit is not kit (#372: ~/.local/bin/kit is kit-rs): only KIT_NEEDS_RS=1, which an older kit's self-update
    // reads to place the new version's kit-rs first; not a program ----------
    let code: Vec<String> = t.read(r.join("unix/kit")).lines().filter(|l| !l.trim_start().is_empty() && !l.trim_start().starts_with('#')).map(String::from).collect();
    #[cfg(unix)]
    let x = {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(r.join("unix/kit")).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    };
    #[cfg(not(unix))]
    let x = false;
    t.check("unix/kit: only KIT_NEEDS_RS=1, not a program", code == ["KIT_NEEDS_RS=1"] && !x, &[&code.join("\n")]);
    let sec = t.read(&r.join("tests/sections.txt"));
    // ---------- tests/sections.txt: every line has its " : " (one left as "x :", its patterns on the next line: run.sh lost their
    // sections, run.ps1 -Changed stopped) ----------
    let bad: Vec<String> = sec
        .lines()
        .enumerate()
        .filter(|(_, l)| l.chars().next().is_some_and(|c| !c.is_whitespace() && c != '#') && !l.contains(" : "))
        .map(|(i, l)| format!("{}:{l}", i + 1).chars().take(60).collect())
        .collect();
    let bad = bad.join(";");
    let n = "each line of tests/sections.txt that names sections has ' : ' and a pattern after it";
    t.check(&if bad.is_empty() { n.to_string() } else { format!("{n}; not: {bad}") }, bad.is_empty(), &[]);
    // ---------- a file of rs/ with a line of its own in tests/sections.txt is used by no other module (main.rs, or another such
    // file), so its sections are all that can go red; one that came to be used elsewhere loses its line ----------
    let mut own: Vec<String> = Vec::new();
    // (grep -oE 'rs/src/[a-z_/]+\.rs')
    let b = sec.as_bytes();
    for (i, _) in sec.match_indices("rs/src/") {
        let mut j = i + 7;
        while j < b.len() && (b[j].is_ascii_lowercase() || b[j] == b'_' || b[j] == b'/') {
            j += 1;
        }
        if j > i + 7 && sec[j..].starts_with(".rs") {
            own.push(sec[i..j + 3].to_string());
        }
    }
    own.sort();
    own.dedup();
    let mut all = Vec::new();
    rs_files(&r.join("rs/src"), &mut all);
    let mut bad = String::new();
    for f in &own {
        let m = f.rsplit('/').next().unwrap().trim_end_matches(".rs");
        for p in &all {
            if !uses(&t.read(&p), m) {
                continue;
            }
            let u = format!("rs/{}", p.strip_prefix(r.join("rs")).unwrap().to_string_lossy());
            if u != "rs/src/main.rs" && !own.contains(&u) {
                bad += &format!(" {m}<-{u}");
            }
        }
    }
    let n = "the files of rs/ with a line of their own in tests/sections.txt are used by main.rs alone";
    t.check(&if bad.is_empty() { n.to_string() } else { format!("{n}; not:{bad}") }, !own.is_empty() && bad.is_empty(), &[&own.join(" ")]);
    // ---------- no merge left half done: a line of <<<<<<< or >>>>>>> in a file git keeps (rel-062's gold had some, a stack's
    // conflict committed as it was: no test reads those lines, so nothing else is red on them) ----------
    if t.git(&r, &["rev-parse", "--git-dir"]).is_empty() {
        return t.say("conflict markers: not a git checkout: not checked");
    }
    let l = t.git(&r, &["grep", "-lE", "^(<<<<<<<|>>>>>>>)( |$)", "--", "."]);
    let left: Vec<&str> = l.lines().take(5).collect();
    let left = left.iter().map(|x| format!("{x} ")).collect::<String>();
    let n = "no conflict markers left in the files git keeps";
    t.check(&if left.is_empty() { n.to_string() } else { format!("{n}: {left}") }, left.is_empty(), &[]);
}
