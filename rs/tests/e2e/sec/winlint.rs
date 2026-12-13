//! kit check --diff and the commit-msg hook's Windows check (#431, winlint.rs): only the lines a change adds; B1–B5 block,
//! W1–W7 only said.
use crate::ctx::Ctx;

const B1: &str = "有中文等非 ASCII 字，要存成有 BOM 的 UTF-8：PowerShell 5.1 讀沒有 BOM 的 .ps1 用系統碼頁（cp950），字變亂碼";
const B2_ANDOR: &str = "PowerShell 5.1 沒有 && 和 ||（PS7 才有），整支腳本跑不起來：改成 ; if ($?) { … }";
const B2_NULL: &str = "PowerShell 5.1 沒有 ?? 和 ??=（PS7 才有）：改成 if ($null -eq $x) { … }";
const B2_TERN: &str = "PowerShell 5.1 沒有 a ? b : c（PS7 才有）：改成 if (a) { b } else { c }";
const B3: &str = "Set-Content／Add-Content／Out-File 要寫 -Encoding（例如 -Encoding UTF8）：PowerShell 5.1 預設 ANSI 或 UTF-16，別的程式讀不到";
const B4: &str = ".cmd、.bat 每一行都要 CRLF：cmd.exe 讀 LF 的檔會跳錯標籤";
const B5_PATH: &str = "tests/gold 不能有這台機器的路徑（/home/<人>、/Users/<人>、C:\\Users\\<人>）：用 @T@、@U@ 這類代號，別台一跑就紅";
const B5_NAME: &str = "tests/gold 不能有不該公開的字（private-words）：用 @H@、@U@ 這類代號";
const W8: &str = "tests/gold 有這台的主機名或帳號名：是在說這台就換成 @H@、@U@，別台一跑就紅；是路徑裡的一般字（例如 home）就不用管";
const B2_DOT: &str = "PowerShell 5.1 沒有 ?.（PS7 才有）：先判斷 $null 再取";
const B2_HASH: &str = "ConvertFrom-Json -AsHashtable 是 PS7 才有：5.1 用它給的 PSCustomObject";
const W2: &str = "讀進來的 stdin、設定檔開頭可能有 BOM：read_to_string 之後去掉 \\u{feff}";
const W5: &str = "跑 git 拿輸出：加 -c core.autocrlf=false，不然「LF will be replaced by CRLF」會混進輸出";
const W7: &str = "測試把 stdout 和 stderr 合起來逐字比：誰先到看時機，分開比（kit2）";
const W1: &str = "Windows 的輸出和檔案行尾帶 CR：別的程式的輸出、讀進來的檔用 .lines() 或 trim_end()，不要只切 \\n";
const W3: &str = "新增 #[cfg(unix)]，這個檔沒有 cfg(windows)／not(unix) 的那一邊：Windows 整塊沒有";
const W4: &str = "用 / 拼檔案路徑：Windows 要 \\，用 Path::join 一段一段接";
const W6: &str = "測試用了 sleep、現在的時間或真的 pid：每次結果不同，Windows 上時紅時綠";

// the cases written for #431 on Windows (each rule: <id>-hit flagged, <id>-ok not), byte for byte (BOM, CRLF, LF)
const CASES: &[(&str, &[u8])] = &[
    ("B1-hit.ps1", b"# \xe5\xae\x89\xe8\xa3\x9d kit\r\nWrite-Output \"\xe8\xa3\x9d\xe5\xa5\xbd\xe4\xba\x86\"\r\n"),
    ("B1-ok.ps1", b"\xef\xbb\xbf# \xe5\xae\x89\xe8\xa3\x9d kit\r\nWrite-Output \"\xe8\xa3\x9d\xe5\xa5\xbd\xe4\xba\x86\"\r\n"),
    ("B2-hit.ps1", b"git fetch origin && git status\r\n$v = $null ?? \"x\"\r\n$n = $obj?.Name\r\n$t = $ok ? \"y\" : \"n\"\r\n$h = Get-Content a.json | ConvertFrom-Json -AsHashtable\r\n"),
    ("B2-ok.ps1", b"git fetch origin; if ($?) { git status }\r\nif ($null -eq $v) { $v = \"x\" }\r\nif ($obj) { $n = $obj.Name }\r\n$t = if ($ok) { \"y\" } else { \"n\" }\r\n$h = Get-Content a.json | ConvertFrom-Json\r\n"),
    ("B3-hit.ps1", b"Set-Content -Path a.txt -Value \"x\"\r\nAdd-Content a.txt \"y\"\r\n\"z\" | Out-File b.txt\r\n"),
    ("B3-ok.ps1", b"Set-Content -Path a.txt -Value \"x\" -Encoding utf8\r\nAdd-Content a.txt \"y\" -Encoding utf8\r\n\"z\" | Out-File b.txt -Encoding utf8\r\n"),
    ("B4-hit.cmd", b"@echo off\ngoto :run\n:run\necho ok\n"),
    ("B4-hit2.cmd", b"@echo off\r\ngoto :run\n:run\r\necho ok\r\n"),
    ("B4-ok.cmd", b"@echo off\r\ngoto :run\r\n:run\r\necho ok\r\n"),
    ("W1-hit.rs", b"fn sha(out: &str) -> &str {\n    out.split('\\n').next().unwrap_or(\"\")\n}\nfn last(s: &str) -> &str { s.trim_end_matches('\\n') }\n"),
    ("W1-ok.rs", b"fn sha(out: &str) -> &str {\n    out.lines().next().unwrap_or(\"\").trim_end()\n}\nfn last(s: &str) -> &str { s.trim_end() }\n"),
    ("W2-hit.rs", b"use std::io::Read;\nfn hook_input() -> String {\n    let mut s = String::new();\n    std::io::stdin().read_to_string(&mut s).unwrap();\n    s\n}\n"),
    ("W2-ok.rs", b"use std::io::Read;\nfn hook_input() -> String {\n    let mut s = String::new();\n    std::io::stdin().read_to_string(&mut s).unwrap();\n    s.strip_prefix('\\u{feff}').map(str::to_string).unwrap_or(s)\n}\n"),
    ("W3-hit.rs", b"#[cfg(unix)]\nfn make_link(from: &str, to: &str) {\n    std::os::unix::fs::symlink(from, to).unwrap();\n}\n"),
    ("W3-ok.rs", b"#[cfg(unix)]\nfn make_link(from: &str, to: &str) {\n    std::os::unix::fs::symlink(from, to).unwrap();\n}\n#[cfg(windows)]\nfn make_link(from: &str, to: &str) {\n    std::os::windows::fs::symlink_dir(from, to).unwrap();\n}\n"),
    ("W4-hit.rs", b"fn skill_file(home: &str, name: &str) -> String {\n    format!(\"{}/.claude/skills/{}\", home, name)\n}\n"),
    ("W4-ok.rs", b"use std::path::{Path, PathBuf};\nfn skill_file(home: &Path, name: &str) -> PathBuf {\n    home.join(\".claude\").join(\"skills\").join(name)\n}\n"),
    ("W5-hit.rs", b"fn diff(a: &str, b: &str) -> std::process::Output {\n    std::process::Command::new(\"git\").args([\"diff\", \"--no-index\", a, b]).output().unwrap()\n}\n"),
    ("W5-ok.rs", b"fn diff(a: &str, b: &str) -> std::process::Output {\n    std::process::Command::new(\"git\").args([\"-c\", \"core.autocrlf=false\", \"diff\", \"--no-index\", a, b]).output().unwrap()\n}\n"),
    ("W6-hit.rs", b"fn wait_then_check(c: &Ctx) {\n    std::thread::sleep(std::time::Duration::from_secs(1));\n    let now = std::time::SystemTime::now();\n    let today = chrono::Local::now().format(\"%Y-%m-%d\").to_string();\n    c.gold(\"day\", &today);\n}\n"),
    ("W6-ok.rs", b"fn wait_then_check(c: &Ctx) {\n    c.set_env(\"KIT_NOW\", \"2023-11-14T09:00:00+08:00\");\n    c.wait_for(|| c.exists(\"done\"));\n    c.gold(\"day\", \"2023-11-14\");\n}\n"),
    ("W7-hit.rs", b"fn check(c: &Ctx, out: &Run) {\n    let all = format!(\"{}{}\", out.stdout, out.stderr);\n    c.gold(\"tab resume\", &all);\n}\n"),
    ("W7-ok.rs", b"fn check(c: &Ctx, out: &Run) {\n    c.gold(\"tab resume out\", &out.stdout);\n    c.gold(\"tab resume err\", &out.stderr);\n}\n"),
    ("tests-gold-B5-hit.txt", b"-- out\n/home/alice/.claude/skills/x/SKILL.md\nC:\\Users\\bob\\.claude\\skills\\x\\SKILL.md\n/Users/carol/.config/agentkit/machine.yaml\n"),
    ("tests-gold-B5-ok.txt", b"-- out\n@HOME@/.claude/skills/x/SKILL.md\n@T@\\cwd\\.claude\\skills\\x\\SKILL.md\nmade 2023-11-14 (the tests' fixed fake date)\n"),
];

/// where a case sits in a repo (the rules key on the path), and what kit check --diff says of it alone: (line, message) a hit each
fn case(n: &str) -> (String, Vec<(usize, &'static str)>) {
    let p = match &n[..2] {
        _ if n.starts_with("tests-gold-") => format!("tests/gold/{}", &n[11..]),
        "W6" | "W7" => format!("rs/tests/{n}"),
        "W1" | "W2" | "W3" | "W4" | "W5" => format!("rs/src/{n}"),
        _ => n.to_string(),
    };
    let want = match n {
        "B1-hit.ps1" => vec![(1, B1)],
        "B2-hit.ps1" => vec![(1, B2_ANDOR), (2, B2_NULL), (3, B2_DOT), (4, B2_TERN), (5, B2_HASH)],
        "B3-hit.ps1" => vec![(1, B3), (2, B3), (3, B3)],
        "B4-hit.cmd" => vec![(1, B4)],
        "B4-hit2.cmd" => vec![(2, B4)],
        "tests-gold-B5-hit.txt" => vec![(2, B5_PATH), (3, B5_PATH), (4, B5_PATH)],
        "W1-hit.rs" => vec![(2, W1), (4, W1)],
        "W2-hit.rs" => vec![(4, W2)],
        "W3-hit.rs" => vec![(1, W3)],
        "W4-hit.rs" => vec![(2, W4)],
        "W5-hit.rs" => vec![(2, W5)],
        "W6-hit.rs" => vec![(2, W6), (3, W6), (4, W6)],
        "W7-hit.rs" => vec![(2, W7)],
        _ => vec![],
    };
    (p, want)
}

pub fn run(t: &mut Ctx) {
    let r = t.dir().join("r");
    std::fs::create_dir_all(&r).unwrap();
    t.git(&r, &["init", "-q"]);
    t.git(&r, &["config", "core.autocrlf", "false"]);
    t.env("AGENTKIT_CONFIG", t.dir().join("conf"));
    t.w(t.dir().join("conf/private-words.txt"), "box7\n");
    // what was there before: not looked at
    t.w(r.join("old.ps1"), "a && b\r\n");
    t.git_commit(&r, "base");
    let base = t.git(&r, &["rev-parse", "HEAD"]);
    t.w(r.join("old.ps1"), "a && b\r\nWrite-Host ok\r\n");
    t.w(r.join("a.ps1"), "# 中文說明\r\na && b\r\n$x = $y ?? 1\r\nSet-Content $f $t\r\nSet-Content $f $t -Encoding UTF8\r\n# a && b\r\n$v = $c ? 1 : 2\r\nOut-File $f `\r\n  -Encoding UTF8\r\n");
    t.w(r.join("ok.ps1"), "\u{feff}Write-Host '中文 && ok' | ? { $_ }\r\n");
    t.w(r.join("x.cmd"), "@echo off\r\necho hi\n");
    t.w(r.join("y.cmd"), "@echo off\r\necho hi\r\n");
    t.w(r.join("tests/gold/s/unix.txt"), "/home/alice/x\nok @U@ line\nC:\\Users\\bob\nseen on box7\n@T@/home/src/x\n");
    t.w(r.join("rs/src/a.rs"), "#[cfg(unix)]\nfn f(s: &str) -> Vec<&str> { s.split('\\n').collect() }\nfn g(a: &str, b: &str) -> String { format!(\"{}/{}\", a, b) }\n// s.split('\\n')\n");
    t.w(r.join("rs/tests/b.rs"), "std::thread::sleep(d);\n");
    t.git_commit(&r, "change");
    t.cd(&r);
    // a user named home (t1h: the host home): @T@/home/src/x only said, not blocked
    let was: Vec<_> = ["USER", "USERNAME"].map(|k| (k, t.getenv(k).map(|v| v.to_owned()))).into();
    t.env("USER", "home");
    t.env("USERNAME", "home");
    let o = t.kit(&["check", "--diff", &base]);
    for (k, v) in was {
        match v {
            Some(v) => t.env(k, v),
            None => t.unenv(k),
        }
    }
    let want = [
        format!("kit: a.ps1:1: {B1}"),
        format!("kit: a.ps1:2: {B2_ANDOR}"),
        format!("kit: a.ps1:3: {B2_NULL}"),
        format!("kit: a.ps1:4: {B3}"),
        format!("kit: a.ps1:7: {B2_TERN}"),
        format!("kit: tests/gold/s/unix.txt:1: {B5_PATH}"),
        format!("kit: tests/gold/s/unix.txt:3: {B5_PATH}"),
        format!("kit: tests/gold/s/unix.txt:4: {B5_NAME}"),
        format!("kit: x.cmd:2: {B4}"),
        format!("kit: 提醒（不擋）rs/src/a.rs:1: {W3}"),
        format!("kit: 提醒（不擋）rs/src/a.rs:2: {W1}"),
        format!("kit: 提醒（不擋）rs/src/a.rs:3: {W4}"),
        format!("kit: 提醒（不擋）rs/tests/b.rs:1: {W6}"),
        format!("kit: 提醒（不擋）tests/gold/s/unix.txt:5: {W8}"),
        "kit check --diff：9 個 Windows 會壞的寫法（5 個提醒）".to_string(),
    ]
    .join("\n");
    t.check("check --diff BASE: the added lines' Windows breakers said, blocks first (exit 1); old lines, strings, comments, BOM'd .ps1, CRLF .cmd, @U@ / @T@ in gold: not; a user named home: only said", o.rc == 1 && o.text() == want, &[&o, &want]);

    // eol=crlf: stored LF, every checkout CRLF; only warnings: ok
    t.w(r.join(".gitattributes"), "z.cmd text eol=crlf\n");
    t.w(r.join("z.cmd"), "@echo off\n");
    t.w(r.join("rs/tests/b.rs"), "std::thread::sleep(d);\nstd::thread::sleep(e);\n");
    t.git_commit(&r, "two");
    let o2 = t.kit(&["check", "--diff", "HEAD~1"]);
    let o3 = t.kit(&["check", "--diff"]);
    t.check(
        "check --diff: a .cmd that .gitattributes writes CRLF: ok; only warnings: exit 0; no upstream: said how",
        o2.rc == 0 && o2.text() == format!("kit: 提醒（不擋）rs/tests/b.rs:2: {W6}\nkit check --diff：沒問題（1 個提醒）") && o3.rc == 1 && o3.has("找不到 @{upstream}"),
        &[&o2, &o3],
    );

    // git's commit-msg hook (kit task check-commit): the staged change; a merge: not looked at
    t.w(r.join("c.ps1"), "a || b\r\n");
    t.git(&r, &["add", "c.ps1"]);
    t.w(t.dir().join("m1"), "fix\n");
    t.w(t.dir().join("m2"), "Merge branch 'x'\n");
    t.w(t.dir().join("m5"), "fixup! fix\n");
    let m1 = t.dir().join("m1").to_string_lossy().into_owned();
    let m2 = t.dir().join("m2").to_string_lossy().into_owned();
    let m5 = t.dir().join("m5").to_string_lossy().into_owned();
    let c1 = t.kit(&["task", "check-commit", &m1]);
    let c2 = t.kit(&["task", "check-commit", &m2]);
    let c5 = t.kit(&["task", "check-commit", &m5]);
    let c3 = t.kit(&["check", "--diff", "--cached"]);
    t.git(&r, &["rm", "-q", "--cached", "c.ps1"]);
    let c4 = t.kit(&["task", "check-commit", &m1]);
    t.check(
        "task check-commit: a staged PS7 line: refused before the card is asked (says it); a merge: ok; a fixup!: refused too; check --diff --cached: the same; nothing staged: on to the Task: check",
        c1.rc == 1
            && c1.has(&format!("kit: c.ps1:1: {B2_ANDOR}"))
            && c1.has("改好再 commit")
            && c2.rc == 0
            && c5.rc == 1
            && c5.has(&format!("kit: c.ps1:1: {B2_ANDOR}"))
            && c3.rc == 1
            && c3.has(&format!("kit: c.ps1:1: {B2_ANDOR}"))
            && c4.rc != 0
            && !c4.has("c.ps1")
            && c4.has("Task: N"),
        &[&c1, &c2, &c5, &c3, &c4],
    );

    // the cases written on Windows, each alone in a commit of its own
    let r = t.dir().join("c");
    std::fs::create_dir_all(&r).unwrap();
    t.git(&r, &["init", "-q"]);
    t.git(&r, &["config", "core.autocrlf", "false"]);
    t.w(r.join("README"), "x\n");
    t.git_commit(&r, "base");
    t.cd(&r);
    let mut bad = Vec::new();
    for (n, b) in CASES {
        let (p, want) = case(n);
        t.w(r.join(&p), b);
        t.git_commit(&r, n);
        let o = t.kit(&["check", "--diff", "HEAD~1"]);
        let nb = want.iter().filter(|(_, m)| !W.contains(m)).count();
        let mut w: Vec<String> = want.iter().map(|(no, m)| format!("kit: {}{p}:{no}: {m}", if W.contains(m) { "提醒（不擋）" } else { "" })).collect();
        let nw = want.len() - nb;
        w.push(if nb > 0 { format!("kit check --diff：{nb} 個 Windows 會壞的寫法（{nw} 個提醒）") } else if nw > 0 { format!("kit check --diff：沒問題（{nw} 個提醒）") } else { "kit check --diff：沒問題".into() });
        let w = w.join("\n");
        if o.text() != w || o.rc != i32::from(nb > 0) {
            bad.push(format!("{n}: rc {}\n{}\nwanted\n{w}", o.rc, o.text()));
        }
    }
    t.check("the #431 cases from Windows: each -hit said on its lines (B: exit 1, W: a warning), each -ok not", bad.is_empty(), &[&bad.join("\n---\n")]);
}

const W: &[&str] = &[W1, W2, W3, W4, W5, W6, W7];
