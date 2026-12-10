//! kit approve [<approvals repo>] <source clone>... [--key <ssh key>] [--yes] [--push] in Rust (#291): unix/kit's cmd_approve,
//! the same words, git and ssh-keygen calls and files. Each clone's HEAD written in approved.txt ("<name> <commit>", sorted,
//! the other lines kept), its serial one more, signed with ssh-keygen -Y sign (namespace agentkit), committed (and pushed with
//! --push); asked first on the terminal unless --yes. The approvals repo and key of the last time kept in state.tsv (sign).
//! unix/kit hands it over at its top. Exit 0; 1: stopped (said); 3 (nothing said or done): bash's.
use crate::card::B;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn cat(a: &[&[u8]]) -> B {
    a.concat()
}
fn bp(b: &[u8]) -> PathBuf {
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) })
}
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
fn say(m: &[u8]) {
    if std::env::var_os("QUIET").is_none_or(|v| v.is_empty()) {
        out(&cat(&[m, b"\n"]));
    }
}
fn out(m: &[u8]) {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(m).and_then(|_| o.flush());
}
fn warn(m: &[u8]) {
    let _ = std::io::stderr().lock().write_all(&cat(&[b"kit: ", m, b"\n"]));
}
fn die(m: &[u8]) -> i32 {
    warn(m);
    1
}
/// git ARGS: (ok, stdout with its new lines at the end off); stderr shown or not
fn git(a: &[&[u8]], show: bool) -> (bool, B) {
    let mut c = Command::new("git");
    c.args(a.iter().map(|x| bp(x))).stdin(Stdio::inherit()).stderr(if show { Stdio::inherit() } else { Stdio::null() });
    match c.output() {
        Ok(o) => (o.status.success(), chomp(o.stdout)),
        Err(_) => (false, B::new()),
    }
}
/// PROG ARGS, its output straight out
fn run(prog: &str, a: &[&[u8]], err: bool) -> bool {
    Command::new(prog).args(a.iter().map(|x| bp(x))).stderr(if err { Stdio::inherit() } else { Stdio::null() }).status().is_ok_and(|s| s.success())
}
/// awk's fields (blanks between)
fn fields(l: &[u8]) -> Vec<&[u8]> {
    l.split(|c| matches!(c, b' ' | b'\t')).filter(|w| !w.is_empty()).collect()
}
/// $(cd DIR && pwd): the logical path, . and .. taken off as bash's cd does; None: not a folder there
pub(crate) fn cd_pwd(d: &[u8]) -> Option<B> {
    let full = if d.first() == Some(&b'/') { d.to_vec() } else { cat(&[&crate::sh::pwd(), b"/", d]) };
    let mut v: Vec<&[u8]> = Vec::new();
    for x in full.split(|&c| c == b'/') {
        match x {
            b"" | b"." => {}
            b".." => {
                v.pop();
            }
            _ => v.push(x),
        }
    }
    let p = cat(&[b"/", &v.join(&b'/')]);
    bp(&p).is_dir().then_some(p)
}
/// basename X
fn basename(x: &[u8]) -> B {
    let s = x.strip_suffix(b"/").map_or(x, |_| { let mut s = x; while s.len() > 1 && s.ends_with(b"/") { s = &s[..s.len() - 1]; } s });
    if s == b"/" {
        return s.to_vec();
    }
    s.rsplit(|&c| c == b'/').next().unwrap_or(s).to_vec()
}
/// dirname X
fn dirname(x: &[u8]) -> B {
    let mut s = x;
    while s.len() > 1 && s.ends_with(b"/") {
        s = &s[..s.len() - 1];
    }
    let Some(i) = s.iter().rposition(|&c| c == b'/') else { return b".".to_vec() };
    let mut d = &s[..i];
    while d.len() > 1 && d.ends_with(b"/") {
        d = &d[..d.len() - 1];
    }
    if d.is_empty() { b"/".to_vec() } else { d.to_vec() }
}
/// a word awk could take for a number (it would compare numbers then), or one some awk reads its own way (inf, nan, hex)
fn numish(w: &[u8]) -> bool {
    let l = w.to_ascii_lowercase();
    let l = l.strip_prefix(b"+").or_else(|| l.strip_prefix(b"-")).unwrap_or(&l);
    l.first().is_some_and(|c| c.is_ascii_digit() || *c == b'.') || l.starts_with(b"inf") || l.starts_with(b"nan")
}
/// $(( N + 1 )) of serial's value (empty: 0); None: what bash's $(( )) reads its own way (not digits, 0 then 8 or 9)
fn next_serial(s: &[u8]) -> Option<i64> {
    if s.is_empty() {
        return Some(1);
    }
    if !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let base: i64 = if s.len() > 1 && s[0] == b'0' { 8 } else { 10 };
    let mut v: i64 = 0;
    for &c in s {
        let d = (c - b'0') as i64;
        if d >= base {
            return None;
        }
        v = v.wrapping_mul(base).wrapping_add(d);
    }
    Some(v.wrapping_add(1))
}
/// printf %.12s
fn p12(v: &[u8]) -> &[u8] {
    &v[..v.len().min(12)]
}

pub fn main(a: &[B]) -> i32 {
    let odd = || crate::task_w::fallback("approve-odd");
    let k = crate::Kit::from_env();
    let st = crate::items::State::from_conf(&k.conf);
    let (mut key, mut yes, mut push, mut args) = (B::new(), false, false, Vec::<B>::new());
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--key" => {
                if i + 1 >= a.len() {
                    return die("--key 後面要接簽章用的 ssh 金鑰".as_bytes());
                }
                key = a[i + 1].clone();
                i += 2;
            }
            b"--yes" => (yes, i) = (true, i + 1),
            b"--push" => (push, i) = (true, i + 1),
            x => {
                args.push(x.to_vec());
                i += 1;
            }
        }
    }
    // what bash does in its own way, found before anything is said or written: cd's CDPATH, a clone's name awk reads its
    // own way (a backslash for awk -v, one that looks like a number), approved.txt's serial bash's $(( )) reads its own
    // way, a line's commit past ASCII (printf %.12s), NUL bytes
    if std::env::var_os("CDPATH").is_some_and(|v| !v.is_empty()) {
        return odd();
    }
    let was = st.get(b"sign", b"approvals");
    let (dir, repos): (B, Vec<B>) = if !args.is_empty()
        && (was.is_empty() || bp(&cat(&[&args[0], b"/approved.txt"])).is_file() || crate::check::real_dir(&args[0]).unwrap_or_default() == was)
    {
        (args[0].clone(), args[1..].to_vec())
    } else {
        (was, args)
    };
    if key.is_empty() {
        key = st.get(b"sign", b"key");
    }
    let f = cat(&[&dir, b"/approved.txt"]);
    let old = std::fs::read(bp(&f)).unwrap_or_default();
    let names: Vec<Option<B>> = repos.iter().map(|r| cd_pwd(r).map(|p| basename(&p))).collect();
    if old.contains(&0)
        || names.iter().flatten().any(|n| n.contains(&b'\\') || numish(n) || n.contains(&0))
        || repos.iter().any(|r| r.contains(&0) || r.first() == Some(&b'-'))
        || key.first() == Some(&b'-')
    {
        return odd();
    }
    let ls: Vec<&[u8]> = crate::sh::lines(&old).collect();
    let serial_v = ls.iter().find_map(|l| { let x = fields(l); (x.first() == Some(&&b"serial:"[..])).then(|| x.get(1).map(|v| v.to_vec()).unwrap_or_default()) }).unwrap_or_default();
    let Some(serial) = next_serial(&serial_v) else { return odd() };
    // awk 'NF == 2 && $1 !~ /^#/ && $1 != "serial:"' FILE (each line as it is)
    let mut tmp: Vec<B> = ls.iter().filter(|l| { let x = fields(l); x.len() == 2 && x[0][0] != b'#' && x[0] != b"serial:" }).map(|l| l.to_vec()).collect();
    if tmp.iter().any(|l| !fields(l)[1].is_ascii()) {
        return odd();
    }
    let kd = cd_pwd(&dirname(&key));
    if !key.is_empty() && bp(&key).is_file() && kd.is_none() {
        return odd();
    }

    if dir.is_empty() || repos.is_empty() || key.is_empty() {
        return die("用法：kit approve [核准紀錄的 repo] <來源的 clone>... [--key ssh 金鑰] [--push]（核准紀錄和金鑰沒給就用上次的）".as_bytes());
    }
    if !bp(&cat(&[&dir, b"/.git"])).is_dir() {
        return die(&cat(&[&dir, " 要是一個 git repo（放核准紀錄）".as_bytes()]));
    }
    if !bp(&key).is_file() {
        return die(&cat(&["找不到金鑰 ".as_bytes(), &key]));
    }
    for (r, n) in repos.iter().zip(&names) {
        if !bp(&cat(&[r, b"/.git"])).is_dir() {
            return die(&cat(&[r, " 不是 git clone".as_bytes()]));
        }
        if !git(&[b"-C", r, b"status", b"--porcelain"], true).1.is_empty() {
            return die(&cat(&[r, " 有還沒 commit 的改動".as_bytes()]));
        }
        let Some(n) = n else { return odd() }; // (a .git there and no cd into it: cd's own words)
        let sha = git(&[b"-C", r, b"rev-parse", b"HEAD"], true).1;
        let prev = tmp.iter().find_map(|l| { let x = fields(l); (x.first() == Some(&n.as_slice())).then(|| x.get(1).map(|v| v.to_vec()).unwrap_or_default()) }).unwrap_or_default();
        let pv: B = if prev.is_empty() { "第一次".as_bytes().to_vec() } else { p12(&prev).to_vec() };
        out(&cat(&[b"\n== ", n, b"  ", &pv, " → ".as_bytes(), p12(&sha), b"\n"]));
        if prev == sha {
            out("（沒有變）\n".as_bytes());
        } else if !prev.is_empty() && run("git", &[b"-C", r, b"cat-file", b"-e", &cat(&[&prev, b"^{commit}"])], false) {
            let range = cat(&[&prev, b"..", &sha]);
            run("git", &[b"-C", r, b"--no-pager", b"log", b"--oneline", &range], true);
            run("git", &[b"-C", r, b"--no-pager", b"diff", b"--stat", &prev, &sha], true);
        } else {
            run("git", &[b"-C", r, b"--no-pager", b"log", b"--oneline", b"-5", &sha], true);
        }
        if git(&[b"-C", r, b"branch", b"-r", b"--contains", &sha], false).1.is_empty() {
            warn(&cat(&[n, " 的 ".as_bytes(), p12(&sha), " 還沒 push 到任何遠端".as_bytes()]));
        }
        tmp.retain(|l| fields(l).first() != Some(&n.as_slice()));
        tmp.push(cat(&[n, b" ", &sha]));
    }
    if !yes {
        // printf '\n核准上面這些版本？[y/N] ' > /dev/tty && read -r a < /dev/tty (its errors not said)
        let asked = std::fs::OpenOptions::new().write(true).open("/dev/tty").is_ok_and(|mut t| t.write_all("\n核准上面這些版本？[y/N] ".as_bytes()).is_ok());
        let ans = asked.then(|| std::fs::File::open("/dev/tty").ok()).flatten().and_then(|mut t| {
            let mut l = B::new();
            let mut c = [0u8; 1];
            loop {
                match t.read(&mut c) {
                    Ok(1) if c[0] == b'\n' => return Some(l),
                    Ok(1) => l.push(c[0]),
                    _ => return None,
                }
            }
        });
        let Some(ans) = ans else {
            return die("沒辦法在這裡問你（沒有終端機）。看過上面的內容、確定要核准，就加 --yes 再打一次".as_bytes());
        };
        let w = fields(&ans); // (read's: the blanks at the ends off)
        if !(w.len() == 1 && matches!(w[0], b"y" | b"Y" | b"yes")) {
            return die("沒有核准".as_bytes());
        }
    }
    tmp.sort();
    let mut o = cat(&[b"# agentkit approvals - signed with kit approve; do not edit by hand\nserial: ", serial.to_string().as_bytes(), b"\n"]);
    for l in &tmp {
        o.extend_from_slice(l);
        o.push(b'\n');
    }
    if std::fs::write(bp(&f), &o).is_err() {
        return die(&cat(&["沒辦法寫 ".as_bytes(), &f, "，沒有簽章也沒有 commit".as_bytes()])); // (not the old list signed again)
    }
    let _ = std::fs::remove_file(bp(&cat(&[&f, b".sig"])));
    if !run("ssh-keygen", &[b"-Y", b"sign", b"-q", b"-f", &key, b"-n", b"agentkit", &f], true) {
        return die("簽章失敗".as_bytes());
    }
    if !(run("git", &[b"-C", &dir, b"add", b"approved.txt", b"approved.txt.sig"], true)
        && run("git", &[b"-C", &dir, b"commit", b"-q", b"-m", format!("approve serial {serial}").as_bytes()], true))
    {
        return die("commit 失敗".as_bytes());
    }
    st.set(b"sign", b"approvals", Some(&crate::check::real_dir(&dir).unwrap_or_default()));
    st.set(b"sign", b"key", Some(&cat(&[&kd.unwrap_or_default(), b"/", &basename(&key)])));
    if push {
        if !(run("git", &[b"-C", &dir, b"push", b"-q"], false) || run("git", &[b"-C", &dir, b"push", b"-q", b"origin", b"HEAD"], true)) {
            return die(&cat(&["已簽好 serial ".as_bytes(), serial.to_string().as_bytes(), "，但推不上去：修好再打  git -C ".as_bytes(), &dir, b" push"]));
        }
        say(format!("kit：已核准並簽章（serial {serial}），推上去了。用簽過版本的機器 kit sync 後就會用到").as_bytes());
    } else {
        say(&cat(&["kit：已核准並簽章（serial ".as_bytes(), serial.to_string().as_bytes(), "）。下一步：git -C ".as_bytes(), &dir, b" push"]));
    }
    0
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn parts() {
        assert_eq!(next_serial(b""), Some(1));
        assert_eq!(next_serial(b"41"), Some(42));
        assert_eq!(next_serial(b"017"), Some(16));
        assert_eq!(next_serial(b"08"), None);
        assert_eq!(next_serial(b"x"), None);
        assert_eq!(basename(b"/a/b/"), b"b");
        assert_eq!(basename(b"/"), b"/");
        assert_eq!(dirname(b"k"), b".");
        assert_eq!(dirname(b"/k"), b"/");
        assert!(numish(b"2024") && numish(b"-1") && numish(b"Inf") && !numish(b"agentkit"));
    }
}
