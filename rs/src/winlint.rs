//! kit check --diff [--cached | BASE] and git's commit-msg hook (kit task check-commit, the staged change): the lines a change
//! adds (git diff -U0's + lines, never the old code), checked for what breaks on Windows (#431). B1–B5 block: a .ps1 with
//! non-ASCII and no UTF-8 BOM, PowerShell 7's own syntax, Set-Content/Add-Content/Out-File without -Encoding, a .cmd/.bat
//! line without CRLF, this machine's paths and private words in tests/gold. W1–W7 (rs/) and W8 (this host's or user's
//! name in tests/gold) are only said.
use crate::sh::{cat, put, B};
use std::process::{Command, Stdio};

const B1: &str = "有中文等非 ASCII 字，要存成有 BOM 的 UTF-8：PowerShell 5.1 讀沒有 BOM 的 .ps1 用系統碼頁（cp950），字變亂碼";
const B2_ANDOR: &str = "PowerShell 5.1 沒有 && 和 ||（PS7 才有），整支腳本跑不起來：改成 ; if ($?) { … }";
const B2_NULL: &str = "PowerShell 5.1 沒有 ?? 和 ??=（PS7 才有）：改成 if ($null -eq $x) { … }";
const B2_DOT: &str = "PowerShell 5.1 沒有 ?.（PS7 才有）：先判斷 $null 再取";
const B2_TERN: &str = "PowerShell 5.1 沒有 a ? b : c（PS7 才有）：改成 if (a) { b } else { c }";
const B2_HASH: &str = "ConvertFrom-Json -AsHashtable 是 PS7 才有：5.1 用它給的 PSCustomObject";
const B2_PAR: &str = "ForEach-Object -Parallel 是 PS7 才有：5.1 用一般的 ForEach-Object 或 Start-Job";
const B3: &str = "Set-Content／Add-Content／Out-File 要寫 -Encoding（例如 -Encoding UTF8）：PowerShell 5.1 預設 ANSI 或 UTF-16，別的程式讀不到";
const B4: &str = ".cmd、.bat 每一行都要 CRLF：cmd.exe 讀 LF 的檔會跳錯標籤";
const B5_PATH: &str = "tests/gold 不能有這台機器的路徑（/home/<人>、/Users/<人>、C:\\Users\\<人>）：用 @T@、@U@ 這類代號，別台一跑就紅";
const B5_NAME: &str = "tests/gold 不能有不該公開的字（private-words）：用 @H@、@U@ 這類代號";
const W8: &str = "tests/gold 有這台的主機名或帳號名：是在說這台就換成 @H@、@U@，別台一跑就紅；是路徑裡的一般字（例如 home）就不用管";
const W1: &str = "Windows 的輸出和檔案行尾帶 CR：別的程式的輸出、讀進來的檔用 .lines() 或 trim_end()，不要只切 \\n";
const W2: &str = "讀進來的 stdin、設定檔開頭可能有 BOM：read_to_string 之後去掉 \\u{feff}";
const W3: &str = "新增 #[cfg(unix)]，這個檔沒有 cfg(windows)／not(unix) 的那一邊：Windows 整塊沒有";
const W4: &str = "用 / 拼檔案路徑：Windows 要 \\，用 Path::join 一段一段接";
const W5: &str = "跑 git 拿輸出：加 -c core.autocrlf=false，不然「LF will be replaced by CRLF」會混進輸出";
const W6: &str = "測試用了 sleep、現在的時間或真的 pid：每次結果不同，Windows 上時紅時綠";
const W7: &str = "測試把 stdout 和 stderr 合起來逐字比：誰先到看時機，分開比（kit2）";

pub struct Hit {
    pub block: bool,
    pub path: B,
    pub no: usize,
    pub msg: &'static str,
}

/// an added line: its number in the new file, its bytes (a CR at the end kept), the one before it is the line above (same hunk)
struct Add {
    no: usize,
    l: B,
    next_to_prev: bool,
}

fn git(a: &[&str]) -> Option<B> {
    let o = Command::new("git").args(a).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then_some(o.stdout)
}

/// git diff -U0 ARGS's added lines, file by file (a file gone: none)
fn added(range: &[&str]) -> Option<Vec<(B, Vec<Add>)>> {
    let mut a = vec!["-c", "core.quotePath=false", "diff", "--no-color", "--no-ext-diff", "-U0", "--src-prefix=a/", "--dst-prefix=b/"];
    a.extend_from_slice(range);
    let d = git(&a)?;
    let mut out: Vec<(B, Vec<Add>)> = Vec::new();
    let (mut hunk, mut no, mut prev) = (false, 0usize, None::<usize>);
    for l in d.split(|&c| c == b'\n') {
        if l.starts_with(b"diff --git ") {
            hunk = false;
            continue;
        }
        if !hunk {
            if let Some(p) = l.strip_prefix(b"+++ b/") {
                out.push((p.strip_suffix(b"\t").unwrap_or(p).to_vec(), Vec::new()));
            } else if l.starts_with(b"+++ ") {
                out.push((B::new(), Vec::new())); // (/dev/null: a file gone)
            }
        }
        if let Some(h) = l.strip_prefix(b"@@ ") {
            // @@ -a,b +c,d @@: the new lines start at c
            let p = h.split(|&c| c == b' ').find(|w| w.starts_with(b"+")).unwrap_or(b"+0");
            no = std::str::from_utf8(&p[1..]).ok().and_then(|s| s.split(',').next()?.parse().ok()).unwrap_or(0);
            (hunk, prev) = (true, None);
            continue;
        }
        if !hunk {
            continue;
        }
        if let (Some(t), Some(f)) = (l.strip_prefix(b"+"), out.last_mut()) {
            f.1.push(Add { no, l: t.to_vec(), next_to_prev: prev == Some(no.wrapping_sub(1)) });
            prev = Some(no);
            no += 1;
        } else if l.starts_with(b"\\") {
            // \ No newline at end of file: the line above has no line end at all
            if let Some(x) = out.last_mut().and_then(|f| f.1.last_mut()).filter(|x| prev == Some(x.no)) {
                x.l.push(0);
            }
        }
    }
    out.retain(|(p, v)| !p.is_empty() && !v.is_empty());
    Some(out)
}

/// PowerShell's code of a line, strings and comments blanked (here-strings and <# #> carried to the next added line)
#[derive(Default)]
struct Ps {
    here: Option<u8>,
    block: bool,
}
impl Ps {
    fn code(&mut self, l: &[u8]) -> B {
        let mut o = B::new();
        let mut i = 0;
        if let Some(q) = self.here {
            if l.starts_with(&[q, b'@']) {
                self.here = None;
                i = 2;
            } else {
                return o;
            }
        }
        while i < l.len() {
            if self.block {
                match l[i..].windows(2).position(|w| w == b"#>") {
                    Some(p) => (self.block, i) = (false, i + p + 2),
                    None => break,
                }
                continue;
            }
            let c = l[i];
            let n = l.get(i + 1).copied().unwrap_or(0);
            if c == b'<' && n == b'#' {
                (self.block, i) = (true, i + 2);
            } else if c == b'#' {
                break;
            } else if c == b'@' && (n == b'"' || n == b'\'') && l[i + 2..].iter().all(|c| c.is_ascii_whitespace()) {
                self.here = Some(n);
                break;
            } else if c == b'\'' || c == b'"' {
                // '…' ('' inside), "…" (`x and "" inside): blanked
                i += 1;
                while i < l.len() {
                    if c == b'"' && l[i] == b'`' {
                        i += 2;
                    } else if l[i] == c && l.get(i + 1) == Some(&c) {
                        i += 2;
                    } else if l[i] == c {
                        break;
                    } else {
                        i += 1;
                    }
                }
                o.extend_from_slice(b"  ");
                i += 1;
            } else {
                o.push(c);
                i += 1;
            }
        }
        o
    }
}

fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}
/// W, a whole token of L (L lower case)
fn token(l: &[u8], w: &[u8]) -> bool {
    (0..l.len().saturating_sub(w.len() - 1)).any(|i| l[i..].starts_with(w) && (i == 0 || !word(l[i - 1])) && l.get(i + w.len()).is_none_or(|&c| !word(c)))
}
fn has(h: &[u8], n: &[u8]) -> bool {
    h.windows(n.len()).any(|w| w == n)
}

/// B2 on a line's code: the first PS7-only thing in it
fn ps7(c: &[u8]) -> Option<&'static str> {
    let lc = c.to_ascii_lowercase();
    if has(c, b"&&") || has(c, b"||") {
        return Some(B2_ANDOR);
    }
    if has(c, b"??") {
        return Some(B2_NULL);
    }
    if (1..c.len()).any(|i| c[i] == b'?' && c.get(i + 1) == Some(&b'.') && (c[i - 1].is_ascii_alphanumeric() || b"_)]}".contains(&c[i - 1]))) {
        return Some(B2_DOT);
    }
    // a ? b : c (| ? { } is Where-Object)
    let t = (1..c.len()).find(|&i| c[i] == b'?' && c[i - 1] == b' ' && c.get(i + 1) == Some(&b' ') && c[..i].iter().rev().find(|x| !x.is_ascii_whitespace()).is_some_and(|&p| p != b'|' && p != b'('));
    if t.is_some_and(|i| has(&c[i..], b" : ")) {
        return Some(B2_TERN);
    }
    if token(&lc, b"-ashashtable") && has(&lc, b"convertfrom-json") {
        return Some(B2_HASH);
    }
    if token(&lc, b"-parallel") && (has(&lc, b"foreach") || has(&lc, b"%")) {
        return Some(B2_PAR);
    }
    None
}

/// B3 on a command's code (its ` continued lines joined): a write without -Encoding
fn no_enc(c: &[u8]) -> bool {
    let lc = c.to_ascii_lowercase();
    let writes = [&b"set-content"[..], b"add-content", b"out-file"].iter().any(|w| token(&lc, w));
    // -Enc…: PowerShell takes a parameter's start; @splat: its -Encoding not seen here
    let enc = (0..lc.len()).any(|i| lc[i..].starts_with(b"-enc") && (i == 0 || !word(lc[i - 1])));
    let splat = (0..lc.len()).any(|i| lc[i] == b'@' && lc.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()));
    writes && !enc && !splat
}

/// B5: a home folder's path with a real name after it (/home/x, /Users/x, C:\Users\x; @U@, $USER, <name> are not)
fn user_path(l: &[u8]) -> bool {
    let named = |r: &[u8]| {
        let r = &r[r.iter().take_while(|&&c| c == b'/' || c == b'\\').count()..];
        r.first().is_some_and(|c| c.is_ascii_alphanumeric())
    };
    let at_start = |i: usize| i == 0 || !(l[i - 1].is_ascii_alphanumeric() || b".-_@".contains(&l[i - 1]));
    for (i, _) in l.iter().enumerate() {
        let r = &l[i..];
        if (r.starts_with(b"/home/") || r.starts_with(b"/Users/")) && at_start(i) && named(&r[r[1..].iter().position(|&c| c == b'/').unwrap_or(0) + 1..]) {
            return true;
        }
        // C:\Users\, C:/Users/, C:\\Users\\ (JSON)
        if i > 0 && l[i - 1].is_ascii_alphabetic() && r.first() == Some(&b':') {
            let s = &r[1..];
            let k = s.iter().take_while(|&&c| c == b'/' || c == b'\\').count();
            if k > 0 && s[k..].len() >= 5 && s[k..k + 5].eq_ignore_ascii_case(b"users") && s.get(k + 5).is_some_and(|&c| c == b'/' || c == b'\\') && named(&s[k + 5..]) {
                return true;
            }
        }
    }
    false
}
/// W, a whole word of L (any case): not next to a letter, digit, . - _
fn has_word(l: &[u8], w: &[u8]) -> bool {
    let b = |c: u8| c.is_ascii_alphanumeric() || b".-_".contains(&c);
    w.len() <= l.len() && (0..=l.len() - w.len()).any(|i| l[i..i + w.len()].eq_ignore_ascii_case(w) && (i == 0 || !b(l[i - 1])) && l.get(i + w.len()).is_none_or(|&c| !b(c)))
}
/// this machine's short name and the user's (3 letters at least: shorter ones are everyday words)
fn here_names() -> Vec<B> {
    let mut v: Vec<B> = Vec::new();
    if let Some(h) = crate::sh::cmd_out("hostname", &[]) {
        v.push(h.split(|&c| c == b'.').next().unwrap_or(b"").trim_ascii().to_vec());
    }
    for k in ["USER", "USERNAME"] {
        v.push(std::env::var_os(k).map(|x| x.into_encoded_bytes()).unwrap_or_default());
    }
    v.retain(|x| x.len() >= 3);
    v
}

/// the hits of the change git diff ARGS shows; BLOB: how a file's new content is asked of git (:PATH, HEAD:PATH)
pub fn lint(range: &[&str], blob: &str) -> Option<Vec<Hit>> {
    let files = added(range)?;
    let mut hits: Vec<Hit> = Vec::new();
    let mut names: Option<(Vec<B>, Vec<B>)> = None;
    for (path, adds) in &files {
        let lp = path.to_ascii_lowercase();
        let mut hit = |block: bool, no: usize, msg: &'static str| hits.push(Hit { block, path: path.clone(), no, msg });
        let new = || git(&["cat-file", "blob", &format!("{blob}{}", String::from_utf8_lossy(path))]).unwrap_or_default();
        if lp.ends_with(b".ps1") {
            let f = new();
            let body = f.strip_prefix(b"\xef\xbb\xbf");
            if body.is_none() && !f.is_ascii() {
                let no = f.split(|&c| c == b'\n').position(|l| !l.is_ascii()).map_or(1, |i| i + 1);
                hit(true, no, B1);
            }
            let mut ps = Ps::default();
            let codes: Vec<B> = adds
                .iter()
                .map(|a| {
                    if !a.next_to_prev {
                        ps = Ps::default(); // shortcut: a here-string or <# #> begun above the hunk is not seen; its lines read as code
                    }
                    ps.code(&a.l)
                })
                .collect();
            for (i, a) in adds.iter().enumerate() {
                if let Some(m) = ps7(&codes[i]) {
                    hit(true, a.no, m);
                }
                // a command and the added lines its ` carries on to
                if i > 0 && adds[i].next_to_prev && adds[i - 1].l.trim_ascii_end().ends_with(b"`") {
                    continue;
                }
                let mut c = codes[i].clone();
                let mut j = i;
                while adds[j].l.trim_ascii_end().ends_with(b"`") && adds.get(j + 1).is_some_and(|n| n.next_to_prev) {
                    j += 1;
                    c.push(b' ');
                    c.extend_from_slice(&codes[j]);
                }
                if no_enc(&c) {
                    hit(true, a.no, B3);
                }
            }
        } else if lp.ends_with(b".cmd") || lp.ends_with(b".bat") {
            // eol=crlf in .gitattributes: stored LF, written CRLF in every checkout
            let eol = git(&["check-attr", "eol", "--", &String::from_utf8_lossy(path)]).unwrap_or_default();
            if !eol.trim_ascii_end().ends_with(b": crlf") {
                if let Some(a) = adds.iter().find(|a| a.l.last() != Some(&b'\r') && a.l.last() != Some(&0)) {
                    hit(true, a.no, B4);
                }
            }
        } else if path.starts_with(b"tests/gold/") {
            let (hn, pw) = names.get_or_insert_with(|| (here_names(), crate::check::Ck::from_env().private_words(&[]).map(|x| x.0).unwrap_or_default()));
            for a in adds {
                if user_path(&a.l) {
                    hit(true, a.no, B5_PATH);
                } else if pw.iter().any(|w| crate::check::has_ci(&a.l, w)) {
                    hit(true, a.no, B5_NAME);
                } else if hn.iter().any(|w| has_word(&a.l, w)) {
                    // only said: a host or user named home, src, test is a word every gold path has
                    hit(false, a.no, W8);
                }
            }
        } else if path.starts_with(b"rs/") && lp.ends_with(b".rs") {
            let test = path.starts_with(b"rs/tests/");
            // the file as it will be (W2: its BOM taken off anywhere in it; W3: a cfg(windows) side anywhere in it)
            let mut f = None::<B>;
            for a in adds {
                let l = &a.l;
                if l.trim_ascii_start().starts_with(b"//") {
                    continue;
                }
                let cut = ["split(", "trim_end_matches(", "strip_suffix("].iter().any(|m| {
                    l.windows(m.len()).enumerate().any(|(i, w)| w == m.as_bytes() && { let r = &l[i..]; let r = &r[..r.iter().position(|&c| c == b')').unwrap_or(r.len())]; has(r, b"\\n") && !has(r, b"\\r") })
                });
                if cut {
                    hit(false, a.no, W1);
                }
                if has(l, b"read_to_string") && !has(&f.get_or_insert_with(new).to_ascii_lowercase(), b"feff") {
                    hit(false, a.no, W2);
                }
                if has(l, b"#[cfg(unix)]") && path.starts_with(b"rs/src/") && !{ let f = f.get_or_insert_with(new); has(f, b"cfg(windows)") || has(f, b"cfg!(windows)") || has(f, b"not(unix)") } {
                    hit(false, a.no, W3);
                }
                let fm = l.windows(8).position(|w| w == b"format!(").map(|i| &l[i..]);
                if fm.is_some_and(|r| has(r, b"}/")) || l.windows(7).position(|w| w == b".join(\"").is_some_and(|i| l[i + 7..].iter().take_while(|&&c| c != b'"').any(|&c| c == b'/')) {
                    hit(false, a.no, W4);
                }
                if has(l, b"Command::new(\"git\")") && !has(l, b"autocrlf") {
                    hit(false, a.no, W5);
                }
                if test && ["thread::sleep", "Local::now", "SystemTime::now", "process::id()"].iter().any(|m| has(l, m.as_bytes())) {
                    hit(false, a.no, W6);
                }
                // the two put together (Stdio's set-up names both and is not that)
                if has(l, b"2>&1") || (has(l, b"stdout") && has(l, b"stderr") && !has(l, b"Stdio")) {
                    hit(false, a.no, W7);
                }
            }
        }
    }
    Some(hits)
}

/// the hits said, a line each (the blocks first); how many block
pub fn say(hits: &[Hit]) -> (B, usize) {
    let mut o = B::new();
    for b in [true, false] {
        for h in hits.iter().filter(|h| h.block == b) {
            let tag: &[u8] = if b { b"" } else { "提醒（不擋）".as_bytes() };
            o.extend_from_slice(&cat(&[b"kit: ", tag, &h.path, b":", h.no.to_string().as_bytes(), b": ", h.msg.as_bytes(), b"\n"]));
        }
    }
    (o, hits.iter().filter(|h| h.block).count())
}

/// kit task check-commit's part: the staged change; its lines said on stderr; how many block (git not there: 0)
pub fn staged() -> usize {
    let Some(h) = lint(&["--cached"], ":") else { return 0 };
    let (o, n) = say(&h);
    put(true, &o);
    n
}

/// kit check --diff [--cached | BASE] (BASE: the branch's upstream when not given; the lines BASE...HEAD adds)
pub fn main(a: &[B]) -> i32 {
    let s: Vec<String> = a.iter().map(|x| String::from_utf8_lossy(x).into_owned()).collect();
    let (range, blob): (Vec<String>, &str) = match s.as_slice() {
        [c] if c == "--cached" => (vec![c.clone()], ":"),
        [] | [_] => {
            let base = s.first().cloned().unwrap_or_else(|| "@{upstream}".into());
            if base.starts_with('-') || git(&["rev-parse", "-q", "--verify", &format!("{base}^{{commit}}")]).is_none() {
                put(true, format!("kit: kit check --diff：找不到 {base}（給一個 commit，例如 kit check --diff ci/master；或 --cached 看要 commit 的）\n").as_bytes());
                return 1;
            }
            (vec![format!("{base}...HEAD")], "HEAD:")
        }
        _ => {
            put(true, "kit: 用法：kit check --diff [--cached | <base>]\n".as_bytes());
            return 1;
        }
    };
    let r: Vec<&str> = range.iter().map(|x| x.as_str()).collect();
    let Some(h) = lint(&r, blob) else {
        put(true, "kit: kit check --diff：git diff 跑不起來（在 git repo 裡跑）\n".as_bytes());
        return 1;
    };
    let (o, n) = say(&h);
    let w = h.len() - n;
    let end = if n > 0 { format!("kit check --diff：{n} 個 Windows 會壞的寫法（{w} 個提醒）\n") } else if w > 0 { format!("kit check --diff：沒問題（{w} 個提醒）\n") } else { "kit check --diff：沒問題\n".into() };
    put(true, &cat(&[&o, end.as_bytes()]));
    i32::from(n > 0)
}

#[cfg(test)]
mod t {
    use super::*;
    fn code(l: &str) -> B {
        Ps::default().code(l.as_bytes())
    }
    #[test]
    fn ps_rules() {
        assert_eq!(ps7(&code("a && b")), Some(B2_ANDOR));
        assert_eq!(ps7(&code("Write-Host 'a && b' # c || d")), None);
        assert_eq!(ps7(&code("$x = $a ?? 1")), Some(B2_NULL));
        assert_eq!(ps7(&code("${a}?.b")), Some(B2_DOT));
        assert_eq!(ps7(&code("$v = $c ? 'y' : 'n'")), Some(B2_TERN));
        assert_eq!(ps7(&code("gci | ? { $_.x } | % { $_ }")), None);
        assert_eq!(ps7(&code("$j | ConvertFrom-Json -AsHashtable")), Some(B2_HASH));
        assert_eq!(ps7(&code("$l | Group-Object x -AsHashTable")), None);
        assert_eq!(ps7(&code("1..3 | ForEach-Object -Parallel { $_ }")), Some(B2_PAR));
        assert!(no_enc(&code("Set-Content $f $t")));
        assert!(!no_enc(&code("Set-Content $f $t -Encoding UTF8")));
        assert!(!no_enc(&code("Out-File -FilePath $f -enc ascii")));
        assert!(!no_enc(&code("Set-Content @p")));
        assert!(!no_enc(&code("# Set-Content $f")));
        let mut p = Ps::default();
        assert!(p.code(b"$h = @\"") == b"$h = " && p.code(b"a && b").is_empty() && p.code(b"\"@ ; x") == b" ; x");
    }
    #[test]
    fn gold_paths() {
        assert!(user_path(b"at /home/alice/x"));
        assert!(user_path(b"C:\\Users\\bob\\x") && user_path(b"c:/users/bob") && user_path(b"\"C:\\\\Users\\\\bob\""));
        assert!(!user_path(b"@T@/home/src/x") && !user_path(b"/home/@U@/x") && !user_path(b"C:\\Users\\@U@") && !user_path(b"example.com/home/x"));
        assert!(has_word(b"on Box7 now", b"box7") && !has_word(b"box77", b"box7"));
    }
}
