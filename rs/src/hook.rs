//! kit task sendcheck --hook|--deny (the PreToolUse hook: every Bash command Claude or Codex runs) and kit task check-commit
//! (git's commit-msg hook) in Rust (#291): the same bytes as unix/kit's task_sendcheck and task_check_commit, which unix/kit
//! hands over before it reads the rest of itself. sendcheck never says 3 (it read stdin): the cards on another machine are asked
//! as bash asks them (unix/kit task mine), a parent's tab looked up here (tab_of_parents). check-commit: the cards on another
//! machine asked there (task_far).

use crate::card::Here;
use crate::sh::*;
use crate::task_w::{as_bash, awk_v, str_of, wants, Run};
use crate::Kit;

fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
/// [[:space:]] (ASCII)
fn sp(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}
fn bl(c: u8) -> bool {
    c == b' ' || c == b'\t'
}
/// the length of the run at the start of r whose bytes pass f
fn run(r: &[u8], f: impl Fn(u8) -> bool) -> usize {
    r.iter().position(|&c| !f(c)).unwrap_or(r.len())
}
/// $(...): its new lines at the end taken off
fn chomp(mut v: B) -> B {
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    v
}
/// the cards on another machine (office.conf tasks=, TASK_ON; KIT_TASKS_HERE: asked from there)
fn far_cards(sh: &Sh) -> bool {
    env("KIT_TASKS_HERE").is_empty() && !(env("TASK_ON").is_empty() && sh.office_get("tasks").is_empty())
}
fn die(m: &[u8]) -> i32 {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
    1
}

// ---------- the regular expressions unix/kit greps a command with (std only: no regex crate) ----------

/// grep -E '(^|[;&|(`]|then |do )[[:space:]]*CORE' on one line: CORE(r) at a command's start
fn at_start(l: &[u8], core: &dyn Fn(&[u8]) -> bool) -> bool {
    let try_at = |k: usize| core(&l[k + run(&l[k..], sp)..]);
    if try_at(0) {
        return true;
    }
    (0..l.len()).any(|i| {
        (b";&|(`".contains(&l[i]) && try_at(i + 1)) || (l[i..].starts_with(b"then ") && try_at(i + 5)) || (l[i..].starts_with(b"do ") && try_at(i + 3))
    })
}
/// W at r's start, then: the rest
fn w<'a>(r: &'a [u8], x: &str) -> Option<&'a [u8]> {
    r.strip_prefix(x.as_bytes())
}
/// [[:space:]]+
fn s1(r: &[u8]) -> Option<&[u8]> {
    let n = run(r, sp);
    (n > 0).then(|| &r[n..])
}
/// ([[:space:]]|$)
fn end(r: Option<&[u8]>) -> bool {
    r.is_some_and(|r| r.first().map_or(true, |&c| sp(c) || c == b')'))   // (x=$(… tests/run.sh): its ) ends the word too)
}
/// a word of X then ([[:space:]]|$)
fn one_of(r: Option<&[u8]>, xs: &[&str]) -> bool {
    r.is_some_and(|r| xs.iter().any(|x| end(w(r, x))))
}

/// PLUGIN_INSTALL_RE's: claude plugin install|add|marketplace add, claude mcp add, codex plugin add, omp plugin|skill install
fn plugin_core(r: &[u8]) -> bool {
    if let Some(r) = w(r, "claude").and_then(s1) {
        if let Some(r) = w(r, "plugin").and_then(s1) {
            return one_of(Some(r), &["install", "add"]) || end(w(r, "marketplace").and_then(s1).and_then(|r| w(r, "add")));
        }
        return end(w(r, "mcp").and_then(s1).and_then(|r| w(r, "add")));
    }
    if let Some(r) = w(r, "codex").and_then(s1) {
        return end(w(r, "plugin").and_then(s1).and_then(|r| w(r, "add")));
    }
    let r = w(r, "omp").and_then(s1);
    [w(r.unwrap_or(b"\0"), "plugin"), w(r.unwrap_or(b"\0"), "skill")].into_iter().any(|x| end(x.and_then(s1).and_then(|r| w(r, "install"))))
}

/// (\./)? : r, and r after ./
fn dot(r: &[u8]) -> Vec<&[u8]> {
    std::iter::once(r).chain(w(r, "./")).collect()
}
/// MAC_HEAVY_RE's: cargo build|test|..., gradle(w), xcodebuild, npm run build, tests/run.sh, pwsh ... tests/, node tests/
fn heavy_core(r: &[u8]) -> bool {
    if one_of(w(r, "cargo").and_then(s1), &["build", "test", "run", "check", "clippy", "bench", "install"]) {
        return true;
    }
    if dot(r).into_iter().any(|r| w(r, "gradle").is_some_and(|x| end(Some(x)) || end(w(x, "w")))) || end(w(r, "xcodebuild")) {
        return true;
    }
    if end(w(r, "npm").and_then(s1).and_then(|r| w(r, "run")).and_then(s1).and_then(|r| w(r, "build"))) {
        return true;
    }
    let mut b: Vec<&[u8]> = vec![r];
    b.extend(w(r, "bash").and_then(s1));
    if b.into_iter().flat_map(dot).any(|r| end(w(r, "tests/run.sh"))) {
        return true;
    }
    if let Some(x) = w(r, "pwsh").filter(|x| x.first().is_some_and(|&c| sp(c))) {
        let x = &x[1..];
        let x = &x[..x.iter().position(|c| b";&|".contains(c)).unwrap_or(x.len())];
        if index_of(x, b"tests/").is_some() {
            return true;
        }
    }
    w(r, "node").and_then(s1).is_some_and(|r| r.starts_with(b"tests/"))
}

/// grep -qE RE on each line of the command
fn grep_lines(cmd: &[u8], core: &dyn Fn(&[u8]) -> bool) -> bool {
    cmd.split(|&c| c == b'\n').any(|l| at_start(l, core))
}

/// mac_heavy CMD : a heavy job run on the Mac itself (a command's start: cargo build, tests/run.sh, …) without the lock and
/// taskpolicy -b (#152: a word in a string, a heredoc, grep's or ssh's arguments is no job here); lockf … mac-heavy.lock …
/// with no taskpolicy -b before the job: the efficiency cores missing
fn mac_heavy(cmd: &[u8]) -> bool {
    let u = env("KIT_UNAME");
    let mac = if u.is_empty() { std::env::consts::OS == "macos" } else { u == b"Darwin" };
    mac && !many_cores() && heavy_here(cmd)
}
/// A Mac with 16 cores or more (the Mac Studio: a fan, the agents' own machine) builds several things at once on all of them
/// (#945 action 373); the lock and the efficiency cores are for the MacBook Air, which overheated.
fn many_cores() -> bool {
    std::str::from_utf8(&env("KIT_NCPU")).ok().and_then(|n| n.parse().ok()).unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get())) >= 16
}
fn heavy_here(cmd: &[u8]) -> bool {
    // (bash -c, bash -lc, zsh -lc, sh -c "…": its string looked at too, one level; t1h's review S3)
    // (r is a part of cmd's line: shell_c gets the rest of the whole command from there, a string over several lines whole)
    cmd_starts(cmd, &mut |r| {
        heavy_core(r) || lockf_bare(r) || shell_c(&cmd[r.as_ptr() as usize - cmd.as_ptr() as usize..]).is_some_and(|x| cmd_starts(&x, &mut |r| heavy_core(r) || lockf_bare(r)))
    })
}
/// shell_c R : the string of a command R (the rest of the whole command from its start) that is sh, bash or zsh (a path too)
/// with an option -…c… among its options (-o NAME, +o NAME and --long ones too, on its line) and then a quoted string (up to
/// its closing quote, new lines and all, else the command's end; in "…" \ \" \$ \` as that character); None: not one
pub(crate) fn shell_c(r: &[u8]) -> Option<B> {
    let wd = |i: usize| r[i..].iter().position(|&c| bl(c) || c == b'\n').map_or(r.len(), |p| i + p);   // (a word's end)
    let n = wd(0);
    let name = &r[r[..n].iter().rposition(|&c| c == b'/').map_or(0, |p| p + 1)..n];
    if !matches!(name, b"sh" | b"bash" | b"zsh") {
        return None;
    }
    let (mut i, mut c_opt) = (n, false);
    let k = loop {
        let k = i + run(&r[i..], bl);
        if k == i {
            return None;
        }
        let o = wd(k);
        let w = &r[k..o];
        if w == b"-o" || w == b"+o" {
            let v = o + run(&r[o..], bl);
            if v > o && wd(v) > v {
                i = wd(v);
                continue;
            }
        } else if w.len() > 2 && w.starts_with(b"--") && w[2..].iter().all(|&c| c.is_ascii_alphanumeric() || c == b'-') {
            i = o;
            continue;
        } else if w.len() > 1 && w[0] == b'-' && w[1..].iter().all(u8::is_ascii_alphabetic) {
            c_opt |= w[1..].contains(&b'c');
            i = o;
            continue;
        }
        break k;
    };
    if !c_opt || !matches!(r.get(k), Some(b'\'' | b'"')) {
        return None;
    }
    let (q, x) = (r[k], &r[k + 1..]);
    if q == b'\'' {
        return Some(x[..x.iter().position(|&c| c == b'\'').unwrap_or(x.len())].to_vec());
    }
    let mut o = B::new();
    let mut j = 0;
    while j < x.len() {
        if x[j] == b'\\' && j + 1 < x.len() && b"\\\"$`".contains(&x[j + 1]) {
            o.push(x[j + 1]);
            j += 2;
            continue;
        }
        if x[j] == b'"' {
            break;
        }
        o.push(x[j]);
        j += 1;
    }
    Some(o)
}
/// (#601, t10v ⑤) a command that prints the whole environment, Claude's login token with it, into the conversation: env or
/// printenv, set with no words, export -p, declare/typeset with no name, ps's e, /proc/…/environ; the token's variable
/// named at all, or a name looked up through another (${!x}, ${(P)x}); kit's secret/ named. Where a command starts (not quoted words, a heredoc); bash -c '…' too,
/// and a heredoc a shell reads (#829). Text only written to a file is not looked at (written_only). The words that say so; none: fine
fn env_dump(cmd: &[u8]) -> Option<B> {
    let (mut c, mut k) = (B::new(), 0);
    cmd_walk(cmd, &mut |w| {
        if let Walk::Doc(d) = w {
            if written_only(cmd, &d) {
                c.extend_from_slice(&cmd[k..d.text.start]);
                k = d.text.end;
            }
        }
        false
    });
    c.extend_from_slice(&cmd[k..]);
    let n = crate::claude_token::ENV.as_bytes();
    // (t10v on 4cd0f5d) the variable named at all (declare -p / typeset -p / printenv NAME, $NAME), a name looked up through
    // another (bash ${!x}, zsh ${(P)x}): refused too
    // (#492: not ${NAME:+set}, which tells that it is set and never its value)
    if (0..c.len()).any(|i| c[i..].starts_with(n) && !(c[..i].ends_with(b"${") && c[i + n.len()..].starts_with(b":+"))) {
        return Some(n.to_vec());
    }
    if let Some(x) = [&b"${(P"[..], b"agentkit/secret"].into_iter().find(|x| index_of(&c, x).is_some()) {
        return Some(x.to_vec());
    }
    // (#829 action 702: not ${!list[@]}, an array's indexes and no value; #492: nor JavaScript's ${!x.y}, in no shell a name;
    // #693: nor its ${!a && b}, ${!f(x)}, ${!(a || b)}, ${!!a}: a blank or ( after the name, or no name there but ( ! a quote or
    // a blank, is "bad substitution" in bash 3.2 and 5, zsh, dash, ksh, tried 12/27. ${!v=x} and ${!v?.x} print v's: refused)
    let no_value = |r: &[u8]| {
        let k = run(r, |x| x == b'_' || x.is_ascii_alphanumeric());
        let next = r.get(k).copied().unwrap_or(0);
        next == b'(' || next == b'\n' || bl(next) || if k > 0 { [&b"[@]}"[..], b"[*]}", b"."].iter().any(|x| r[k..].starts_with(x)) } else { b"!\"'".contains(&next) }
    };
    if (0..c.len()).any(|i| c[i..].starts_with(b"${!") && !no_value(&c[i + 3..])) {
        return Some(b"${!".to_vec());
    }
    // (#829: "environment" beside a /proc/ path is prose, not /proc/…/environ; #492: Python's os.environ["X"] is one variable)
    let one = |i: usize| c[i + 7..].starts_with(b"ment") || c[..i].ends_with(b"os.") && (c[i + 7..].starts_with(b"[") || c[i + 7..].starts_with(b".get("));
    if index_of(&c, b"/proc/").is_some() && c.windows(7).enumerate().any(|(i, x)| x == b"environ" && !one(i)) {
        return Some("environ 和 /proc/".into());
    }
    if let Some(x) = prints_env(&c) {
        return Some(x);
    }
    // (N: how deep still, one shell's text in another's)
    fn at(c: &[u8], n: usize) -> Option<B> {
        if n == 0 {
            return Some("包太多層".into());
        }
        let mut why = None;
        cmd_walk(c, &mut |w| {
            why = match w {
                Walk::Start(r) => {
                    let o = r.as_ptr() as usize - c.as_ptr() as usize;
                    // (cmd_starts took sudo, env, VAR=x off: looked at again here, from the command's start)
                    let lead = &c[c[..o].iter().rposition(|x| b";&|(`\n".contains(x)).map_or(0, |i| i + 1)..o];
                    let seg = &r[..r.iter().position(|x| b";&|)`<>".contains(x)).unwrap_or(r.len())];
                    let v: Vec<&[u8]> = lead.split(|&x| bl(x)).chain(seg.split(|&x| bl(x))).filter(|x| !x.is_empty()).collect();
                    if dumps(&v) { Some(v.join(&b' ')) } else { shell_c(&c[o..]).and_then(|x| at(&x, n - 1)) }
                }
                Walk::Doc(d) if shell_reads(&c[..d.cmd.end]) => at(&c[d.text], n - 1),
                _ => None,
            };
            why.is_some()
        });
        why
    }
    at(&c, 50)
}
/// (#492 action 722) C runs python, node, ruby or perl and has it print its whole environment: print(os.environ), json.dumps(dict(os.environ)),
/// console.log(process.env), node -p process.env, p ENV, print %ENV. Not one variable, the names only, nor what is handed to a
/// program (env=dict(os.environ, X="1")). The words that say so
/// shortcut: only what is printed as it stands; put in a variable or looped over first, it is not seen
fn prints_env(c: &[u8]) -> Option<B> {
    let v: Vec<&[u8]> = c.split(|&x| bl(x) || b"\n\"'`;&|(){}<>,".contains(&x)).filter(|x| !x.is_empty()).collect();
    let runs = |p: &[u8]| v.iter().any(|w| w.rsplit(|&x| x == b'/').next().and_then(|w| w.strip_prefix(p)).is_some_and(|r| r.iter().all(|x| x.is_ascii_digit() || *x == b'.')));
    let starts = |r: &[u8], l: &[&str]| l.iter().any(|x| r.starts_with(x.as_bytes()));
    // B without the one of L it ends in
    fn cut<'a>(b: &'a [u8], l: &[&str]) -> Option<&'a [u8]> {
        l.iter().find_map(|x| b.trim_ascii_end().strip_suffix(x.as_bytes()))
    }
    let name = |x: &u8| *x == b'_' || x.is_ascii_alphanumeric();
    let langs = [
        (&b"python"[..], &b"environ"[..], &["pprint(", "print(", "pp(", "dumps("][..], &["dict(", "str(", "repr(", "**", "{"][..]),
        (b"node", b"process.env", &["console.log(", "console.error(", "console.info(", "console.dir(", "console.table(", "JSON.stringify("], &["...", "{", "Object.entries("]),
    ];
    for (prog, var, print, wrap) in langs {
        if !runs(prog) {
            continue;
        }
        for i in (0..c.len()).filter(|&i| c[i..].starts_with(var)) {
            let r = c[i + var.len()..].trim_ascii_start();
            let mut b = c[..i].strip_suffix(b"os.").unwrap_or(&c[..i]);
            if prog == b"node" && !r.first().is_some_and(|x| b".[?".contains(x) || name(x)) && cut(cut(b, &["\"", "'"]).unwrap_or(b), &[" -p", " -pe", " --print"]).is_some() {
                return Some(b"node -p process.env".to_vec());
            }
            let pairs = starts(r, &[".items()", ".values()"]);
            if b.last().is_some_and(|x| name(x) || *x == b'.' && prog == b"node" && !b.ends_with(b"...")) || !pairs && !starts(r, &[")", ",", "}", ".copy()"]) {
                continue;
            }
            while let Some(x) = cut(b, wrap).or_else(|| cut(b, &["sorted(", "list(", "*"]).filter(|_| pairs)) {
                b = x;
            }
            // (after other words: print("env", os.environ))
            if b.trim_ascii_end().ends_with(b",") {
                b = b.iter().rposition(|&x| x == b'(').filter(|&k| !b[k..].contains(&b')')).map_or(b, |k| &b[..=k]);
            }
            if let Some(x) = cut(b, print).filter(|x| !x.last().is_some_and(name)) {
                return Some(c[x.len()..i + var.len()].to_vec());
            }
        }
    }
    let hash = |w: &[u8]| w.strip_prefix(b"ENV").is_some_and(|r| r.is_empty() || r[0] == b'.' && r[1..].split(|&x| x == b'.').all(|x| matches!(x, b"to_h" | b"to_hash" | b"to_a" | b"to_json" | b"inspect")));
    let (ruby, perl) = (runs(b"ruby"), runs(b"perl"));
    v.windows(2).find(|w| ruby && matches!(w[0], b"p" | b"pp" | b"puts" | b"print") && hash(w[1]) || perl && matches!(w[0], b"print" | b"say" | b"Dumper") && matches!(w[1], b"%ENV" | b"\\%ENV" | b"\\\\%ENV")).map(|w| w.join(&b' '))
}
/// (#829) the last line of C, a heredoc's command, names a shell (bash <<'E', cat <<'E' | sh): the text is run
fn shell_reads(c: &[u8]) -> bool {
    let l = &c[c.iter().rposition(|&x| x == b'\n').map_or(0, |i| i + 1)..];
    l.split(|&x| bl(x) || b";&|(`<>".contains(&x)).any(|x| matches!(x.rsplit(|&c| c == b'/').next(), Some(b"sh" | b"bash" | b"zsh" | b"dash" | b"ksh")))
}
/// (#829: a reviewer's table with env, /proc/ in it was refused) cat > FILE <<'E': the text only goes to a document that nothing
/// else in CMD names. Its marker quoted (else $x, $(…) in it are read), no pipe, no (…), one >, a plain file name; else false.
/// (t10v: a document only: conftest.py, a Makefile are run by a pytest, a make that does not name them)
fn written_only(cmd: &[u8], d: &Doc) -> bool {
    let c = &cmd[d.cmd.clone()];
    if !d.quoted || !c.starts_with(b"cat") || !c.get(3).is_some_and(|&x| bl(x) || x == b'>') || c.iter().any(|x| b"|(`".contains(x)) {
        return false;
    }
    let Some(k) = c.iter().position(|&x| x == b'>') else { return false };
    let r = &c[k..];
    let r = &r[run(r, |x| x == b'>')..];
    let r = &r[run(r, bl)..];
    let m = marker(r);
    let f: B = r[..m].iter().copied().filter(|x| !b"\"'".contains(x)).collect();
    if index_of(&f, b"/dev/").is_some() || index_of(&f, b"/proc/").is_some() {
        return false; // (not a file: /dev/stdout goes on to what reads the command)
    }
    let f = &f[f.iter().rposition(|&x| x == b'/').map_or(0, |i| i + 1)..];
    if !(bl(c[k - 1]) || k == 3) || ![&b".md"[..], b".txt", b".html", b".csv"].iter().any(|x| f.ends_with(x)) || r[m..].contains(&b'>') || f.iter().any(|x| b"$*?[{~\\".contains(x)) {
        return false;
    }
    let n = |x: &[u8]| x.windows(f.len()).filter(|x| *x == f).count();
    n(&cmd[..d.text.start]) + n(&cmd[d.text.end..]) == 1
}
/// the words of one command (V) print the environment
fn dumps(v: &[&[u8]]) -> bool {
    let var = |w: &[u8]| w.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') && w.contains(&b'=');
    let i = v.iter().position(|w| !(matches!(*w, b"sudo" | b"command" | b"exec" | b"builtin" | b"then" | b"do" | b"else" | b"{" | b"time" | b"nohup") || var(w))).unwrap_or(v.len());
    let Some(&w0) = v.get(i) else { return false };
    let rest = &v[i + 1..];
    match w0.rsplit(|&c| c == b'/').next().unwrap_or(w0) {
        b"printenv" => true,
        b"env" => rest.iter().all(|x| x.starts_with(b"-") || var(x)),
        b"set" => rest.is_empty(),
        b"export" => rest.iter().all(|x| *x == b"-p"),
        b"declare" | b"typeset" => rest.iter().all(|x| x.starts_with(b"-")),
        b"ps" => rest.first().is_some_and(|x| if x.starts_with(b"-") { x.contains(&b'E') } else { x.iter().all(u8::is_ascii_alphabetic) && x.contains(&b'e') }),
        _ => false,
    }
}
/// lockf … mac-heavy.lock … JOB with no taskpolicy … -b (the command up to its first ; & |)
fn lockf_bare(r: &[u8]) -> bool {
    if !w(r, "lockf").is_some_and(|x| x.first().is_some_and(|&c| bl(c))) {
        return false;
    }
    let seg = &r[..r.iter().position(|c| b";&|".contains(c)).unwrap_or(r.len())];
    let tp = index_of(seg, b"taskpolicy").is_some_and(|j| (j + 10..seg.len()).any(|k| bl(seg[k]) && seg[k + 1..].starts_with(b"-b") && seg.get(k + 3).map_or(true, |&c| bl(c))));
    index_of(seg, b"mac-heavy.lock").is_some() && !tp && (1..seg.len()).any(|k| bl(seg[k - 1]) && heavy_core(&seg[k..]))
}
/// ci_heavy CMD : ssh to the build machines (home-ci-appbuild, home-ci-qtdev; through ssh home too) running a whole suite, not
/// in ci-heavy run (#314 action 116: it fills the disk's queue, CI's runs wait): tests/run.sh with no section or three or more,
/// full*.sh, xargs -P, cargo nextest with no -E and no filter, pytest -n; a whole build too (#492, 12/17 a cargo test fed the disk,
/// CI stalled): cargo build, cargo test with no filter, gradle(w) tasks with no --tests. One or two sections, cargo check, one
/// test file or test: fine.
/// shortcut: only the ssh's own line (a heredoc fed to it not read); a shell parser if that is missed
fn ci_heavy(cmd: &[u8]) -> bool {
    cmd_starts(cmd, &mut |r| {
        if !(w(r, "ssh").is_some_and(|x| x.first().is_some_and(|&c| bl(c))) && (index_of(r, b"home-ci-appbuild").is_some() || index_of(r, b"home-ci-qtdev").is_some())) {
            return false;
        }
        // (its words; quotes and ; & | ( ) ` a ";" of their own: where a command ends)
        let s: B = r.iter().flat_map(|&c| if b";&|()'\"`".contains(&c) { b" ; ".to_vec() } else { vec![c] }).collect();
        let v: Vec<&[u8]> = s.split(|&c| bl(c)).filter(|x| !x.is_empty()).collect();
        let after = |i: usize| v[i + 1..].iter().take_while(|x| **x != b";").copied().collect::<Vec<&[u8]>>();
        let name = |x: &[u8]| x.first().is_some_and(u8::is_ascii_lowercase) && x.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
        let base = |x: &[u8]| x[x.iter().rposition(|&c| c == b'/').map_or(0, |p| p + 1)..].to_vec();
        let wrap = v.windows(2).any(|p| p[0] == b"ci-heavy" && p[1] == b"run");
        let suite = (0..v.len()).any(|i| {
            let x = v[i];
            if x == b"tests/run.sh" || x.ends_with(b"/tests/run.sh") {
                let k = after(i).into_iter().filter(|y| name(y)).count();
                k == 0 || k >= 3
            } else if base(x).starts_with(b"full") && base(x).ends_with(b".sh") && base(x).len() >= 7 {
                true
            } else if x == b"xargs" {
                after(i).into_iter().any(|y| y.starts_with(b"-P"))
            } else if x == b"nextest" {
                !after(i).into_iter().any(|y| y.starts_with(b"-E") || (!y.starts_with(b"-") && y != b"run" && !y.iter().all(u8::is_ascii_digit)))
            } else if base(x) == b"pytest" {
                after(i).into_iter().any(|y| y.starts_with(b"-n"))
            } else if x == b"cargo" {
                // (its subcommand: the first word not a flag or a flag's value; a test filter, --test or --bin: one test)
                let a = after(i);
                let val = |k: usize| k > 0 && matches!(a[k - 1], b"-C" | b"--config" | b"-Z" | b"-p" | b"--package" | b"-j" | b"--jobs" | b"-F" | b"--features" | b"--target" | b"--manifest-path" | b"--profile" | b"--color" | b"--message-format" | b"--target-dir");
                let pos: Vec<usize> = (0..a.len()).filter(|&k| !a[k].starts_with(b"-") && !a[k].starts_with(b"+") && !val(k)).collect();
                match pos.first().map(|&k| a[k]) {
                    Some(b"build" | b"b") => true,
                    Some(b"test" | b"t") => pos.len() == 1 && !a.iter().any(|y| *y == b"--test" || *y == b"--bin"),
                    _ => false,
                }
            } else if x == b"gradle" || base(x) == b"gradlew" {
                let a = after(i);
                !a.iter().any(|y| *y == b"--tests") && a.iter().any(|y| !y.starts_with(b"-") && !matches!(*y, b"tasks" | b"help" | b"projects" | b"dependencies"))
            } else {
                false
            }
        });
        suite && !wrap
    })
}

/// own_emulator CMD (#823): ssh to the build machines (through ssh home too) that starts an Android emulator itself
/// (emulator -avd NAME, emulator @NAME): with no limit on memory, CPU and disk one had the whole machine stalled twice on 12/20.
/// emu-own does it; a grep, pgrep, pkill or echo of those words is fine. A script that starts one is not seen.
fn own_emulator(cmd: &[u8]) -> bool {
    cmd_starts(cmd, &mut |r| {
        if !(w(r, "ssh").is_some_and(|x| x.first().is_some_and(|&c| bl(c))) && (index_of(r, b"home-ci-appbuild").is_some() || index_of(r, b"home-ci-qtdev").is_some())) {
            return false;
        }
        // (its words; what ends a command as a ";" of its own, a quote as a "\"": what is quoted after grep is no command)
        let s: B = r.iter().flat_map(|&c| if b";&|()`\n".contains(&c) { b" ; ".to_vec() } else if c == b'\'' || c == b'"' { b" \" ".to_vec() } else { vec![c] }).collect();
        let v: Vec<&[u8]> = s.split(|&c| bl(c)).filter(|x| !x.is_empty() && *x != b"\\").collect();
        let cut = |x: &&[u8]| *x == b";" || *x == b"\"";
        let base = |x: &[u8]| x[x.iter().rposition(|&c| c == b'/').map_or(0, |p| p + 1)..].to_vec();
        (0..v.len()).filter(|&i| base(v[i]) == b"emulator").any(|i| {
            let a: Vec<&[u8]> = v[i + 1..].iter().take_while(|x| !cut(x)).copied().collect();
            let starts = a.iter().any(|x| x.starts_with(b"@")) || a.windows(2).any(|p| p[0] == b"-avd");
            let seg = v[..i].iter().rposition(|x| cut(x)).map_or(0, |k| k + 1);
            let before = if seg > 0 && v[seg - 1] == b"\"" { v[..seg - 1].iter().rposition(|x| cut(x)).map_or(0, |k| k + 1) } else { seg };
            let reads = |k: usize| v.get(k).is_some_and(|x| matches!(&base(x)[..], b"grep" | b"pgrep" | b"pkill" | b"rg" | b"echo"));
            starts && !reads(seg) && !reads(before)
        })
    })
}

/// role_bg CMD : a role's agent opened outside a tab of the window (hc run … kit open --agent, sh -c "kit open … --agent",
/// kit open --agent --tab NAME): no tab, the list shows its title and not the role, no logo (jay 12/14 20:19, t1y t23 t24).
/// The Agents panel's way (herdr-app do tab.new {argv: kit open … --agent X --tab-env HC_TERMINAL_ID}) and a quoted
/// mention are not.
fn role_bg(cmd: &[u8]) -> bool {
    cmd_starts(cmd, &mut |r| {
        let s: B = r.iter().flat_map(|&c| if b";&|()`".contains(&c) { b" ; ".to_vec() } else if c == b'\'' || c == b'"' { b" ".to_vec() } else { vec![c] }).collect();
        let v: Vec<&[u8]> = s.split(|&c| bl(c)).filter(|x| !x.is_empty()).collect();
        let seg: Vec<&[u8]> = v.iter().take_while(|x| **x != b";").copied().collect();
        let lead = seg.windows(2).next().is_some_and(|p| (p[0] == b"hc" && p[1] == b"run") || (p[0] == b"kit" && p[1] == b"open"));
        let opens = v.windows(2).any(|p| p[0] == b"kit" && p[1] == b"open") && v.iter().any(|x| *x == b"--agent" || x.starts_with(b"--agent="));
        lead && opens && !v.iter().any(|x| *x == b"--tab-env")
    })
}

/// in_subagent HIN (#829): the hook runs in a subagent of the cell, not in its main conversation. agent_id at the input's top is
/// there only then: Claude 2.1.355 (seen: PreToolUse, PostToolUse, PostToolUseFailure; a session opened with --agent has
/// agent_type alone), Codex 0.169 (its hooks' schema). omp's tool_call says nothing of it: its subagents are not told apart.
pub(crate) fn in_subagent(hin: &[u8]) -> bool {
    index_of(hin, b"\"agent_id\"").is_some() && json_at(hin, &[b"agent_id"]).starts_with(b"\"") && !json_unq(&json_at(hin, &[b"agent_id"])).is_empty()
}

/// takes_work CMD (#829): the kit task command in it that takes a card, closes it, or changes an action already on it (act N K …),
/// its words up to what is said; none: only looks, says, or adds an action
fn takes_work(cmd: &[u8]) -> Option<B> {
    let mut o = None;
    cmd_starts(cmd, &mut |r| {
        let e = r.iter().position(|&c| b";&|()`\n".contains(&c)).unwrap_or(r.len());
        let v: Vec<B> = r[..e].split(|&c| bl(c)).filter(|x| !x.is_empty()).map(|x| x.iter().copied().filter(|c| !b"'\"".contains(c)).collect()).collect();
        let is = |i: usize, x: &[u8]| v.get(i).is_some_and(|y| y == x);
        if !(v.first().is_some_and(|x| x == b"kit" || x.ends_with(b"/kit")) && is(1, b"task")) {
            return false;
        }
        // (an action's number, #K too, or a variable with done or drop after it)
        let num = |x: &B| digits(x.strip_prefix(b"#").unwrap_or(x));
        let n = if is(2, b"take") || is(2, b"done") {
            4
        } else if is(2, b"act") && (v.get(4).is_some_and(num) || is(5, b"done") || is(5, b"drop")) {
            6
        } else {
            return false;
        };
        o = Some(v[..n.min(v.len())].join(&b' '));
        true
    });
    o
}

/// sends_all CMD (#962): kit office all in it with more than --json: a notice to every cell, or one ended
fn sends_all(cmd: &[u8]) -> bool {
    cmd_starts(cmd, &mut |r| {
        let e = r.iter().position(|&c| b";&|()`\n".contains(&c)).unwrap_or(r.len());
        let v: Vec<B> = r[..e].split(|&c| bl(c)).filter(|x| !x.is_empty()).map(|x| x.iter().copied().filter(|c| !b"'\"".contains(c)).collect()).collect();
        v.len() > 3 && (v[0] == b"kit" || v[0].ends_with(b"/kit")) && v[1] == b"office" && v[2] == b"all" && v[3..].iter().any(|x| x != b"--json" && !x.contains(&b'>'))
    })
}

/// zsh_only CMD (#1120): a ${…} only zsh knows: its flags (${(f)x}) or one in another (${${x#a}%b}). Claude Code's own check
/// can't tell what the shell makes of it and stops the cell at "Do you want to proceed?" (13 of the 20 stops 12/20-24). Only what
/// stopped them is here: a new shape is added once it is seen to stop one
fn zsh_only(cmd: &[u8]) -> bool {
    cmd_walk(cmd, &mut |w| matches!(w, Walk::Exp(r) if r.starts_with(b"${(") || r.starts_with(b"${${")))
}
/// needs_yes CMD (#1120, security's rule): it may do what a person has to allow (delete, change rights or settings, stop a
/// program, reach a key, send out), or is not sure not to: its question is left to be asked. A word anywhere, in quotes too
fn needs_yes(cmd: &[u8]) -> bool {
    const DO: [&str; 55] = [
        "rm", "rmdir", "unlink", "shred", "truncate", "dd", "delete", "-delete", "clean", "reset", "restore", "prune", "drop", "mv", "remove", "uninstall", "del", "rd", "remove-item", "chmod", "chown", "chflags", "chgrp", "xattr", "icacls", "sudo", "su",
        "doas", "defaults", "launchctl", "systemctl", "kill", "pkill", "killall", "eval", "source", "push", "curl", "wget", "scp", "sftp", "rsync", "ssh", "nc", "security", "gh",
        "taskkill", "stop-process", "schtasks", "takeown", "reg", "sc", "crontab", "docker", "kubectl",
    ];
    const KEYS: [&str; 10] = [".ssh", ".env", "secret", ".tutor", "keychain", "credential", ".pem", ".age", "id_ed25519", "id_rsa"];
    let c = cmd.to_ascii_lowercase();
    KEYS.iter().any(|k| index_of(&c, k.as_bytes()).is_some())
        || c.split(|x| x.is_ascii_whitespace() || b";&|()`'\"{}<>,[]\\".contains(x)).any(|w| {
            let w = w.rsplit(|&x| x == b'/').next().unwrap_or(w);
            let w = [&b".exe"[..], b".cmd", b".bat", b".com"].iter().find_map(|x| w.strip_suffix(*x)).unwrap_or(w);
            DO.iter().any(|d| d.as_bytes() == w)
        })
}
/// ask_rule HIN CMD (#1120): a command whose way of writing alone would stop the cell at a question is refused, with the plain way
/// to write it. The same session twice in a row at it: the third is let by, its question asked. A line in asks.tsv: when, the
/// tab, the rule; never the command (it may hold a password). What can't be read, counted or kept: nothing said
fn ask_rule(sh: &Sh, hin: &[u8], cmd: &[u8]) -> Option<B> {
    let id: B = json_unq(&json_at(hin, &[b"session_id"]));
    if id.is_empty() || id.len() > 100 || !id.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-' || *c == b'_') {
        return None;
    }
    let d = sh.conf.join("asks");
    let f = d.join(p(&id));
    if !zsh_only(cmd) || needs_yes(cmd) {
        let _ = crate::nf::remove_file(&f); // (no longer in a row)
        return None;
    }
    let n = crate::nf::read(&f).map_or(0, |x| x.len());
    if n >= 2 {
        return None;
    }
    crate::nf::create_dir_all(&d).ok()?;
    crate::nf::write(&f, &b"xx"[..n + 1]).ok()?;
    let (htab, _) = sh.here_tab();
    log_line(&sh.conf.join("asks.tsv"), &cat(&[sh.now().to_string().as_bytes(), b"\t", &htab, b"\tzsh\n"]));
    Some("這個指令用了只有 zsh 才懂的寫法（${(f)x}、${${x#a}%b} 這類），Claude 的檢查看不懂，會停下來問站長、整格卡住（#1120）。同一件事換成 bash 也懂的寫法再跑：一行一個的清單用 printf '%s\\n' \"$x\" | while IFS= read -r f; do [ -n \"$f\" ] || continue; …; done；套兩層的分兩次寫 a=${x#*:}; a=${a%:*}。其他部分不要改。這是寫法的問題，不是同意你做：改一次還是被問或被擋，就停下來，不要再換寫法".as_bytes().to_vec())
}

/// home_8765 CMD ON_HOME (#501): a connection to the 8765 entry from inside home or home-ci (ssh home …, ssh home-ci…, or a
/// cell on home): setups 171a and 173 let only root and tailscaled reach it there, and every try is a security alarm
fn home_8765(cmd: &[u8], on_home: bool) -> bool {
    if index_of(cmd, b"8765").is_none() {
        return false;
    }
    let v: Vec<&[u8]> = cmd.split(|&c| bl(c) || b"'\";&|()`".contains(&c)).filter(|x| !x.is_empty()).collect();
    let net = index_of(cmd, b"/dev/tcp/").is_some() || v.iter().any(|w| [&b"curl"[..], b"wget", b"nc", b"ncat", b"socat", b"telnet", b"s_client"].contains(w));
    net && (on_home || (v.contains(&&b"ssh"[..]) && v.iter().any(|w| *w == b"home" || w.starts_with(b"home-ci"))))
}

/// rerun_of CMD (#441): a GitHub Actions rerun: gh run rerun RUN, gh run rerun --job JOB, gh api …/runs/RUN/rerun… or
/// …/jobs/JOB/rerun: ("runs"|"jobs", the id, the repo it names: -R/--repo, the API path, or none for the folder's)
fn rerun_of(cmd: &[u8]) -> Option<(&'static str, B, B)> {
    let v: Vec<&[u8]> = cmd.split(|&c| bl(c) || b"'\";&|()`".contains(&c)).filter(|x| !x.is_empty()).collect();
    let num = |x: &[u8]| !x.is_empty() && x.iter().all(u8::is_ascii_digit);
    for (i, w) in v.iter().enumerate() {
        if *w == b"rerun" && i >= 2 && v[i - 1] == b"run" && v[i - 2] == b"gh" {
            let rest = &v[i + 1..];
            let val = |k: &[u8], kk: &[u8]| -> B {
                rest.iter().position(|x| *x == k || *x == kk).and_then(|j| rest.get(j + 1)).map(|x| x.to_vec()).or_else(|| {
                    rest.iter().find_map(|x| x.strip_prefix(&[kk, b"="].concat()[..]).or_else(|| x.strip_prefix(&[k, b"="].concat()[..])).map(|y| y.to_vec()))
                }).unwrap_or_default()
            };
            let repo = val(b"-R", b"--repo");
            let job = val(b"--job", b"--job");
            if !job.is_empty() {
                return Some(("jobs", job, repo)).filter(|x| num(&x.1));
            }
            let skip = |x: &[u8]| x.starts_with(b"-") || x == repo.as_slice();
            return rest.iter().find(|x| !skip(x) && num(x)).map(|x| ("runs", x.to_vec(), repo));
        }
        for k in ["runs", "jobs"] {
            let pre = format!("/actions/{k}/");
            if let (Some(r), Some(a)) = (index_of(w, b"repos/"), index_of(w, pre.as_bytes())) {
                let t = &w[a + pre.len()..];
                let n = t.iter().take_while(|c| c.is_ascii_digit()).count();
                if n > 0 && t[n..].starts_with(b"/rerun") && r < a {
                    return Some((k, t[..n].to_vec(), w[r + 6..a].to_vec()));
                }
            }
        }
    }
    None
}

/// main_batch KIND ID REPO CWD : GitHub says that run (a job: its run) is main's or master's, started by hand or by a deploy
/// script (workflow_dispatch: a deploy batch, not a PR's CI); an error or no answer: not
fn main_batch(kind: &str, id: &[u8], repo: &[u8], cwd: &[u8]) -> bool {
    let gh = |a: &[&str]| -> B {
        let mut c = std::process::Command::new("gh");
        c.args(a).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        if !repo.is_empty() {
            c.env("GH_REPO", String::from_utf8_lossy(repo).as_ref());
        }
        let d = std::path::PathBuf::from(String::from_utf8_lossy(cwd).as_ref());
        if !cwd.is_empty() && d.is_dir() {
            c.current_dir(d);
        }
        c.output().ok().filter(|o| o.status.success()).map(|o| o.stdout.trim_ascii().to_vec()).unwrap_or_default()
    };
    let id = String::from_utf8_lossy(id).into_owned();
    let run = if kind == "jobs" { String::from_utf8_lossy(&gh(&["api", &format!("repos/{{owner}}/{{repo}}/actions/jobs/{id}"), "--jq", ".run_id"])).into_owned() } else { id };
    if run.is_empty() {
        return false;
    }
    let o = gh(&["api", &format!("repos/{{owner}}/{{repo}}/actions/runs/{run}"), "--jq", ".head_branch + \" \" + .event"]);
    o == b"main workflow_dispatch" || o == b"master workflow_dispatch"
}

// ---------- HC_SEND_AT: does the command run hc send where a command starts (not in quotes, a heredoc or a comment) ----------

/// /^((sudo|env|command|exec|then|do|else|[{])[ \t]+|[A-Za-z_][A-Za-z0-9_]*=("([^"\\]|\\.)*"|'[^']*'|[^ \t;&|()"']*)[ \t]+)/'s length (the longest)
fn lead_word(r: &[u8]) -> usize {
    let tail = |k: usize| -> usize {
        let n = run(&r[k.min(r.len())..], bl);
        if k <= r.len() && n > 0 {
            k + n
        } else {
            0
        }
    };
    let mut best = 0;
    for x in ["sudo", "env", "command", "exec", "then", "do", "else", "{"] {
        if r.starts_with(x.as_bytes()) {
            best = best.max(tail(x.len()));
        }
    }
    if r.first().is_some_and(|&c| c.is_ascii_alphabetic() || c == b'_') {
        let k = run(r, |c| c.is_ascii_alphanumeric() || c == b'_');
        if r.get(k) == Some(&b'=') {
            let v = k + 1;
            match r.get(v) {
                Some(b'"') => {
                    let mut j = v + 1;
                    while j < r.len() && r[j] != b'"' {
                        j += if r[j] == b'\\' { 2 } else { 1 };
                    }
                    if j < r.len() {
                        best = best.max(tail(j + 1));
                    }
                }
                Some(b'\'') => {
                    if let Some(e) = r[v + 1..].iter().position(|&c| c == b'\'') {
                        best = best.max(tail(v + e + 2));
                    }
                }
                _ => {}
            }
            best = best.max(tail(v + run(&r[v..], |c| !b" \t;&|()\"'".contains(&c))));
        }
    }
    best
}

/// A heredoc's end marker: /^('[^']*'|"[^"]*"|[^ \t;&|<>()]+)/'s length (the longest; 0: none)
fn marker(r: &[u8]) -> usize {
    let mut n = run(r, |c| !b" \t;&|<>()".contains(&c));
    if let Some(&q) = r.first().filter(|&&c| c == b'\'' || c == b'"') {
        if let Some(e) = r[1..].iter().position(|&c| c == q) {
            n = n.max(e + 2);
        }
    }
    n
}

/// HC_SEND_AT over the command's lines (awk's: the last one with no new line too). `hc send -h`, `--help` only prints how
fn runs_hc_send(cmd: &[u8]) -> bool {
    cmd_starts(cmd, &mut |r| {
        w(r, "hc").is_some_and(|x| {
            let n = run(x, bl);
            let how = || ["-h", "--help"].iter().filter_map(|h| w(&x[n + 4 + run(&x[n + 4..], bl)..], h)).any(|r| r.first().map_or(true, |c| b" \t;&|)".contains(c)));
            n > 0 && x[n..].starts_with(b"send") && x.get(n + 4).is_some_and(|&c| bl(c)) && !how()
        })
    })
}

/// HC_SEND_AT's walk (awk -v pr=1: each start printed): F at each place a command starts, not in quotes, a heredoc or a
/// comment, its leading sudo, env, VAR=x taken off (the rest of that line, 1000 bytes at most); true: F said so at one
pub(crate) fn cmd_starts(cmd: &[u8], f: &mut dyn FnMut(&[u8]) -> bool) -> bool {
    cmd_walk(cmd, &mut |w| matches!(w, Walk::Start(r) if f(r)))
}
/// what cmd_walk meets, in order
enum Walk<'a> {
    Start(&'a [u8]),
    Doc(Doc),
    /// ${…: the rest of its line from there (in "…" too; not in '…', a heredoc or a comment)
    Exp(&'a [u8]),
}
/// a heredoc: its command (from its start to that line's end), its text; QUOTED: its marker in quotes ('E') and its end found
struct Doc {
    cmd: std::ops::Range<usize>,
    text: std::ops::Range<usize>,
    quoted: bool,
}
fn cmd_walk(cmd: &[u8], f: &mut dyn FnMut(Walk) -> bool) -> bool {
    let (mut q, mut b, mut st) = (0u8, false, false);
    let at = |x: &[u8]| x.as_ptr() as usize - cmd.as_ptr() as usize;
    // (each heredoc: its marker, its command, quoted; CS: where the command now read starts; T0: where the text now read does)
    type H = (B, std::ops::Range<usize>, bool);
    let (mut h, mut hk, mut nh): (Vec<H>, usize, Vec<H>) = (Vec::new(), 0, Vec::new());
    let (mut cs, mut t0) = (0, None);
    for l in lines(cmd) {
        let mut s = l.strip_suffix(b"\r").unwrap_or(l);
        if hk < h.len() {
            let t = *t0.get_or_insert(at(l));
            s = &s[run(s, |c| c == b'\t')..];
            if s == h[hk].0.as_slice() {
                if f(Walk::Doc(Doc { cmd: h[hk].1.clone(), text: t..at(l), quoted: h[hk].2 })) {
                    return true;
                }
                hk += 1;
                t0 = None;
            }
            continue;
        }
        if q == 0 && !b {
            st = true;
        }
        b = false;
        let ln = s.len();
        let mut i = 0;
        while i < ln {
            let c = s[i];
            if q == b'\'' {
                match s[i..].iter().position(|&c| c == b'\'') {
                    Some(j) => {
                        i += j + 1;
                        q = 0;
                        continue;
                    }
                    None => break,
                }
            }
            if q == b'"' {
                if c == b'\\' {
                    i += 1;
                } else if c == b'"' {
                    q = 0;
                } else if s[i..].starts_with(b"${") && f(Walk::Exp(&s[i..])) {
                    return true;
                }
                i += 1;
                continue;
            }
            if st && bl(c) {
                i += 1;
                continue;
            }
            if st {
                st = false;
                let mut r = &s[i..(i + 1000).min(ln)];
                loop {
                    let n = lead_word(r);
                    if n == 0 {
                        break;
                    }
                    r = &r[n..];
                }
                cs = at(r);
                if f(Walk::Start(r)) {
                    return true;
                }
            }
            if c == b'\\' {
                i += 1;
                if i >= ln {
                    b = true;
                }
            } else if c == b'\'' || c == b'"' {
                q = c;
            } else if c == b'#' && (i == 0 || b" \t;&|(".contains(&s[i - 1])) {
                break;
            } else if s[i..].starts_with(b"<<") {
                if s.get(i + 2) == Some(&b'<') {
                    i += 2;
                } else {
                    let r = &s[i + 2..];
                    let m0 = usize::from(r.first() == Some(&b'-'));
                    let m0 = m0 + run(&r[m0..], bl);
                    i += 1 + m0;
                    let r = &r[m0..];
                    let ml = marker(r);
                    if ml > 0 {
                        let m = &r[..ml];
                        let quoted = ml > 2 && matches!(m[0], b'\'' | b'"') && m[ml - 1] == m[0] && m[1..ml - 1].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_');
                        nh.push((m.iter().copied().filter(|c| !b"\"'\\".contains(c)).collect(), cs..at(s) + ln, quoted));
                        i += ml;
                    }
                }
            } else if b";&|(`".contains(&c) {
                st = true;
            } else if s[i..].starts_with(b"${") && f(Walk::Exp(&s[i..])) {
                return true;
            }
            i += 1;
        }
        if !nh.is_empty() {
            h = std::mem::take(&mut nh);
            hk = 0;
        }
    }
    // (no end: read to the command's end)
    hk < h.len() && t0.is_some_and(|t| f(Walk::Doc(Doc { cmd: h[hk].1.clone(), text: t..cmd.len(), quoted: false })))
}

// ---------- HC_SEND_AWK, HC_SEND_MSG: the hc send in a command, its address and message ----------

/// match(s, /(^|[;&|(`[:space:]])hc[ \t]+send[ \t]+/): where it ends (the leftmost)
fn hc_send_in(s: &[u8]) -> Option<usize> {
    let core = |k: usize| -> Option<usize> {
        let r = w(&s[k..], "hc")?;
        let n = run(r, bl);
        let r = (n > 0).then(|| &r[n..])?.strip_prefix(b"send")?;
        let m = run(r, bl);
        (m > 0).then(|| s.len() - r.len() + m)
    };
    core(0).or_else(|| (0..s.len()).find_map(|i| if b";&|(`".contains(&s[i]) || sp(s[i]) { core(i + 1) } else { None }))
}
/// /^[^ \t]+[ \t]+/'s length (0: none)
fn word(s: &[u8]) -> usize {
    let a = run(s, |c| !bl(c));
    let b = run(&s[a..], bl);
    if a > 0 && b > 0 {
        a + b
    } else {
        0
    }
}
fn opt_with_value(t: &[u8]) -> bool {
    matches!(t, b"--key" | b"--if" | b"--ttl" | b"--on" | b"--timeout")
}
fn trim_bl(w: &[u8]) -> &[u8] {
    &w[..w.iter().rposition(|&c| !bl(c)).map_or(0, |e| e + 1)]
}

/// a card of `mine`: number, channel (may be empty: a card kit opened by itself, win-build 12/20, had its title put in as
/// the channel), title
fn card_line(l: &[u8]) -> (&[u8], &[u8], &[u8]) {
    let mut f = l.splitn(3, |&c| c == b'\t').map(|x| x.trim_ascii());
    (f.next().unwrap_or(b""), f.next().unwrap_or(b""), f.next().unwrap_or(b""))
}

/// HC_SEND_AWK : TAG put at the start of each hc send's message; none put: none
fn tag_sends(s0: &[u8], tag: &[u8]) -> Option<B> {
    let (mut o, mut s, mut n) = (B::new(), s0, 0);
    while let Some(e) = hc_send_in(s) {
        o.extend_from_slice(&s[..e]);
        s = &s[e..];
        let mut a = false;
        loop {
            let k = word(s);
            if k == 0 {
                break;
            }
            let t = trim_bl(&s[..k]);
            o.extend_from_slice(&s[..k]);
            s = &s[k..];
            if opt_with_value(t) {
                let k = word(s);
                o.extend_from_slice(&s[..k]);
                s = &s[k..];
                continue;
            }
            if !t.starts_with(b"-") {
                a = true;
                break;
            }
        }
        if !a {
            continue;
        }
        match s.first() {
            Some(&c) if c == b'"' || c == b'\'' => {
                o.push(c);
                o.extend_from_slice(tag);
                s = &s[1..];
            }
            _ => o.extend_from_slice(&cat(&[b"'", tag, b"' "])),
        }
        n += 1;
    }
    (n > 0).then(|| cat(&[&o, s]))
}

/// HC_SEND_MSG : the first hc send's address and message (its quotes off)
fn send_msg(s: &[u8]) -> Option<(B, B)> {
    let mut s = &s[hc_send_in(s)?..];
    let mut a: Option<&[u8]> = None;
    loop {
        let k = word(s);
        if k == 0 {
            break;
        }
        let t = trim_bl(&s[..k]);
        s = &s[k..];
        if opt_with_value(t) {
            s = &s[word(s)..];
            continue;
        }
        if !t.starts_with(b"-") {
            a = Some(t);
            break;
        }
    }
    let a = a.filter(|a| !a.is_empty())?;
    if let Some(&c) = s.first().filter(|&&c| c == b'"' || c == b'\'') {
        s = &s[1..];
        if let Some(p) = s.iter().position(|&x| x == c) {
            s = &s[..p];
        }
    }
    let a = a.iter().copied().filter(|&c| c != b'"' && c != b'\'').collect();
    Some((a, s.iter().map(|&c| if matches!(c, b'\t' | b'\r' | b'\n') { b' ' } else { c }).collect()))
}

// ---------- the JSON Claude hands over ----------

/// json_get - PATH (json.awk): the raw value at the keys (the first of a key twice); none: empty
pub(crate) fn json_at(j: &[u8], path: &[&[u8]]) -> B {
    leaves(j).into_iter().find(|(p, _)| p.len() == path.len() && p.iter().zip(path).all(|(a, b)| a == b)).map(|x| x.1).unwrap_or_default()
}
/// json_unq RAW : the text of a JSON string (\uXXXX: the ASCII ones; others left as they are, their hex in lower case)
pub(crate) fn json_unq(raw: &[u8]) -> B {
    if raw.is_empty() {
        return B::new();
    }
    let mut s = &raw[run(raw, |c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))..];
    s = s.strip_prefix(b"\"").unwrap_or(s);
    let e = s.iter().rposition(|&c| !matches!(c, b' ' | b'\t' | b'\r' | b'\n')).map_or(0, |e| e + 1);
    if e > 0 && s[e - 1] == b'"' {
        s = &s[..e - 1];
    }
    let mut o = B::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] != b'\\' {
            o.push(s[i]);
            i += 1;
            continue;
        }
        let c = s.get(i + 1).copied();
        match c {
            Some(b'n') => o.push(b'\n'),
            Some(b't') => o.push(b'\t'),
            Some(b'r') => o.push(b'\r'),
            Some(b'u') => {
                let h: B = s[(i + 2).min(s.len())..(i + 6).min(s.len())].to_ascii_lowercase();
                let mut v: i64 = 0;
                for k in 0..4 {
                    let d = h.get(k).and_then(|x| b"0123456789abcdef".iter().position(|y| y == x)).map_or(-1, |p| p as i64);
                    v = v * 16 + d;
                }
                if (32..127).contains(&v) {
                    o.push(v as u8);
                } else {
                    o.extend_from_slice(b"\\u");
                    o.extend_from_slice(&h);
                }
                i += 6;
                continue;
            }
            Some(x) => o.push(x),
            None => {}
        }
        i += 2;
    }
    o
}

// ---------- kit task sendcheck ----------

fn context(v: &[u8]) -> B {
    cat(&[b"{\"hookSpecificOutput\": {\"hookEventName\": \"PreToolUse\", \"additionalContext\": ", &json_s(v), b"}}\n"])
}
pub(crate) fn deny(why: &[u8]) -> B {
    cat(&[b"{\"hookSpecificOutput\": {\"hookEventName\": \"PreToolUse\", \"permissionDecision\": \"deny\", \"permissionDecisionReason\": ", &json_s(why), b"}}\n"])
}

/// kit task sendcheck --hook|--deny (ARGS: the words after sendcheck), its JSON on stdin: its exit code
pub fn sendcheck_main(args: &[B]) -> i32 {
    let claude = match args {
        [a] if a == b"--hook" => true,
        [a] if a == b"--deny" => false,
        _ => return die("用法：kit task sendcheck --hook|--deny".as_bytes()),
    };
    let hin = chomp(crate::hooks::stdin_all());
    let kit = Kit::from_env();
    let sh = Sh::new(kit.conf.clone());
    crate::sh::json_out(true); // (Windows: its JSON ends in LF, as kit.ps1's)
    put(false, &sendcheck(&kit, &sh, claude, &hin));
    0
}

pub(crate) fn sendcheck(kit: &Kit, sh: &Sh, claude: bool, hin: &[u8]) -> B {
    let tool = str_of(b"tool_name", hin);
    if tool != b"Bash" {
        return crate::shut::says(sh, !claude, &tool, hin).map_or_else(B::new, |x| deny(&x));
    }
    let cmd = chomp(json_unq(&json_at(hin, &[b"tool_input", b"command"])));
    if grep_lines(&cmd, &plugin_core) {
        return deny("裝外掛、MCP、skill 只能走 kit：別人寫的用 kit collect <原作者 repo> --to <來源> 再 kit add plugin|skill <名字>，MCP 用 kit new mcp --config；直接裝會讓每個開著的 Claude 停下來問要不要開（#246 12/9）".as_bytes());
    }
    if let Some(x) = env_dump(&cmd) {
        return deny(&cat(&["這個指令會把整個環境變數（或 kit 的 secret/）印進對話紀錄：Claude 格的環境裡有登入 token（CLAUDE_CODE_OAUTH_TOKEN），印出來就外洩了（#601）。要看某個變數用 echo \"$名字\"，看有沒有設用 [ -n \"$名字\" ] && echo 有；看有哪些名字、有幾個用 bash -c 'compgen -e'（只印名字）；token 本身用 kit claude-token status 看（只印 sha256 前 8 碼）。擋下的是這段：「".as_bytes(), &x, "」。只是要寫進檔案的文字，用 cat > 檔 <<'E'（E 要加引號；檔名 .md、.txt、.html 或 .csv），那個檔名在同一個指令裡不要再用到".as_bytes()]));
    }
    if let Some(x) = crate::shut::says(sh, !claude, &tool, hin) {
        return deny(&x);
    }
    if let Some(x) = takes_work(&cmd).filter(|_| in_subagent(hin)) {
        return deny(&cat(&["「".as_bytes(), &x, "」會改掉主對話手上的卡：你是它開的子代理，它不知道你接了或標了，會跟你同時做同一件（#829）。做完就把結果（做了什麼、看到什麼）回報給主對話，由它接、由它標。查卡（kit task show、list）、在卡上說話（kit task say）照常可以".as_bytes()]));
    }
    if in_subagent(hin) && sends_all(&cmd) {
        return deny("全體通知（kit office all）會送到每一格：子代理不能發、也不能解除，把要說的回報給主對話（#962）。看現在有哪幾則（kit office all）照常可以".as_bytes());
    }
    if mac_heavy(&cmd) {
        return deny("Mac 上的編譯和長測試要排鎖、只用省電核心：lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b <這個指令>（cargo 加 -j 2，gradle 加 --max-workers=2；有 cd 就先 cd 再接 lockf；幾秒的小測試也一樣包，hook 看不出多久，鎖被占著就加 -t 60 最多等一分鐘）。12/10 半夜幾個一起跑，沒風扇的 Mac 過熱、WindowServer 沒回應，整台當機重開（ci-first）；能交給 CI 的就推 ci，Linux 能跑的送編譯機（ssh home 'ssh -o BatchMode=yes home-ci-appbuild …'）".as_bytes());
    }
    if ci_heavy(&cmd) {
        // (N: this tab's card, when it has one)
        let (htab, hagent) = sh.here_tab();
        let m = mine(kit, sh, &htab, &hagent).unwrap_or_default();
        let l: Vec<&[u8]> = m.split(|&c| c == b'\n').filter(|l| !l.is_empty()).collect();
        let n: &[u8] = if l.len() == 1 { &l[0][..l[0].iter().position(|&c| c == b'\t').unwrap_or(l[0].len())] } else { b"N" };
        return deny(&cat(&["編譯機上整個編譯（cargo build／test、gradle）或跑整套測試要排 ci-heavy，不然會跟 CI 搶硬碟、CI 的批次跟著變慢（#314、#492）：遠端那段改成 ci-heavy run --task ".as_bytes(), n, " -- <原本的指令>（只跑一兩段、cargo check、單一測試或測試檔不用排）；整套能交給 CI 的就推 ci".as_bytes()]));
    }
    if own_emulator(&cmd) {
        return deny("home-ci 沒有模擬器了，要開只在 Mac Studio（#945）：先 export ANDROID_ADB_SERVER_PORT=5039（被占就往上挑，到 5099），再 ~/bin/emu-own start <avd> <5600–5680 的偶數埠> [--min 45]；看在跑的用 emu-own list，用完 emu-own stop <埠>。別台的格：在卡上派給 Mac Studio 上管那個 App 的格跑（ci-first）".as_bytes());
    }
    if role_bg(&cmd) {
        return deny("角色格要開成視窗裡的分頁（跟 Agents 面板一樣，名字是角色、有角色頭像），不要在背景 kit open：在 Mac 跑 herdr-app do tab.new '{\"name\":\"<角色>\",\"space\":\"<機器>/<space id>\",\"argv\":[\"kit\",\"open\",\"claude\",\"--agent\",\"<角色>\",\"--tab-env\",\"HC_TERMINAL_ID\"],\"icon\":\"data/kit/bots/v2/<角色檔 bot:>.icon.svg\"}'（space id 看 herdr-app ls；回的 terminal 就是新格），不在 Mac 的請 mac-main 開。站長 12/14：t1y、t23、t24 背景開的，左欄看不出角色（規則 open-cells）".as_bytes());
    }
    if home_8765(&cmd, sh.office_get("machine") == b"home") {
        return deny("不要從 home 或 home-ci 裡面連 8765 入口：setup 171a、173 只放 root 和 tailscaled，jay 連一次就是一次資安警報（#501，12/15 兩格各打了一次）。查入口改從 Mac 打 https://home.<tailnet>:8765/…，或在卡上請 home/t2 用 root 打".as_bytes());
    }
    if let Some((k, id, repo)) = rerun_of(&cmd) {
        if main_batch(k, &id, &repo, &str_of(b"cwd", hin)) {
            return deny("不要重跑 main 的上線批次（main 上 workflow_dispatch 的那一輪）：main 的重跑一天最多 1 次（目標 #441），12/15 兩次重跑都被下一批蓋過、白跑。main 紅了先修根因，或等下一批（會帶上同樣的 commit）；在卡上說一聲。PR 的 CI 照常可以重跑".as_bytes());
        }
    }
    // (Claude's: only its own check asks so)
    if claude {
        if let Some(x) = ask_rule(sh, hin, &cmd) {
            return deny(&x);
        }
    }
    if !runs_hc_send(&cmd) {
        return B::new();
    }
    if let Some((to, _)) = send_msg(&cmd).filter(|(to, _)| sh.at_agents_view(to)) {
        return deny(&cat(&[&to, " 停在 Claude 的背景工作清單（額度滿了），打進去會變成一個新的背景工作，不是給它的訊息（#601）。寫在卡上（kit task say N --to 它），或等幾分鐘：kit 的巡邏會送 Esc 讓它回到對話".as_bytes()]));
    }
    if let Some((to, _)) = send_msg(&cmd).filter(|(to, _)| sh.at_limit(to)) {
        return deny(&cat(&[&to, " 的 Claude 額度用完了（巡邏開了「限流」卡），打進去它收不到，白送。寫在卡上（kit task say N），它換到有額度的帳號接回後會看到（#648）".as_bytes()]));
    }
    let (htab, hagent) = sh.here_tab();
    if index_of(&cmd, b"[#").is_some() || index_of(&cmd, "[無卡]".as_bytes()).is_some() {
        send_log(sh, &htab, b"own");
        return send_dup(kit, sh, &cmd, &htab, &hagent);
    }
    if cmd.windows(2).any(|x| x[0] == b'#' && x[1].is_ascii_digit()) {
        send_log(sh, &htab, b"own");
        return B::new();
    }
    if htab.is_empty() {
        return B::new();
    }
    let Some(x) = mine(kit, sh, &htab, &hagent) else { return B::new() };
    let xl: Vec<&[u8]> = x.split(|&c| c == b'\n').collect();
    let n = xl.iter().filter(|l| !l.is_empty()).count();
    let why: B = if n == 1 {
        let (id, ch, ti) = card_line(xl[0]);
        let tg = if ch.is_empty() { cat(&[b"[#", id, b"]"]) } else { cat(&[b"[#", ch, b" #", id, b"]"]) };
        if claude {
            if let Some(u) = tag_sends(&cmd, &cat(&[&tg, b" "])) {
                let u = chomp(u);
                let mut more = B::new();
                for f in ["description", "timeout", "run_in_background", "dangerouslyDisableSandbox"] {
                    let v = json_at(hin, &[b"tool_input", f.as_bytes()]);
                    if !v.is_empty() {
                        more.extend_from_slice(&cat(&[b", \"", f.as_bytes(), b"\": ", &v]));
                    }
                }
                send_log(sh, &htab, b"auto");
                let ctx = cat(&["kit 在 hc send 的訊息前補了 ".as_bytes(), &tg, "（這格手上的卡 #".as_bytes(), id, b" ", ti, "）：交代的事對到卡".as_bytes()]);
                return cat(&[b"{\"hookSpecificOutput\": {\"hookEventName\": \"PreToolUse\", \"updatedInput\": {\"command\": ", &json_s(&u), &more, b"}, \"additionalContext\": ", &json_s(&ctx), b"}}\n"]);
            }
        }
        cat(&["hc send 的訊息要標是哪張卡：在訊息最前面加 ".as_bytes(), &tg, "（這格手上的卡 #".as_bytes(), id, b" ", ti, "）再送".as_bytes()])
    } else if n == 0 {
        "hc send 交代事情要對到任務卡，這格手上沒有卡：先 kit task new \"…\" --channel <頻道> 或 kit task take N，再在訊息最前面加 [#頻道 #N]；純回覆、確認，加 [#頻道] 就好；跟卡無關的，訊息開頭寫 [無卡]".as_bytes().to_vec()
    } else {
        let mut o = "hc send 的訊息要標是哪張卡，這格手上有：".as_bytes().to_vec();
        for (i, l) in xl.iter().enumerate() {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if i > 0 {
                o.extend_from_slice("、".as_bytes());
            }
            o.extend_from_slice(&cat(&[b"#", f[0], b" ", f.get(2).copied().unwrap_or(b"")]));
        }
        o.extend_from_slice("；在訊息最前面加 [#頻道 #N] 選一張".as_bytes());
        o
    };
    send_log(sh, &htab, b"deny");
    deny(&why)
}

/// kit task mine's output (its new lines at the end off): the cards this tab is on, "id TAB channel TAB title"; the cards on
/// another machine: unix/kit task mine (it asks there); none: it could not
fn mine(kit: &Kit, sh: &Sh, htab: &[u8], hagent: &[u8]) -> Option<B> {
    if far_cards(sh) {
        let o = crate::hooks::kit_cmd(&[b"task", b"mine"]).stdout(std::process::Stdio::piped()).output().ok()?; // (Windows: KIT_RS_PS1's)
        return o.status.success().then(|| chomp(o.stdout));
    }
    let hhave = if far_tab(htab) { env("KIT_TAB_TASK") } else { sh.tab_get(htab, b"task") };
    let h = Here { htab: htab.to_vec(), hagent: hagent.to_vec(), hhave, agents: B::new(), mach: B::new() };
    let l: Vec<B> = crate::stop::mine(kit, &h).into_iter().map(|l| l.into_iter().map(|c| if c == 0x1f { b'\t' } else { c }).collect()).collect();
    Some(chomp(l.join(&b'\n')))
}

/// send_log own|auto|deny : this tab's hc message in office-sends.tsv (kit office metrics), the newest 4000 kept
fn send_log(sh: &Sh, htab: &[u8], k: &[u8]) {
    if htab.is_empty() {
        return;
    }
    log_line(&sh.conf.join("office-sends.tsv"), &cat(&[sh.now().to_string().as_bytes(), b"\t", htab, b"\t", k, b"\n"]));
}
/// line L added to F, the newest 4000 kept
pub(crate) fn log_line(f: &std::path::Path, l: &[u8]) {
    use std::io::Write;
    if crate::nf::OpenOptions::new().append(true).create(true).open(f).and_then(|mut o| o.write_all(l)).is_err() {
        return;
    }
    let d = crate::nf::read(f).unwrap_or_default();
    let nl = d.iter().filter(|&&c| c == b'\n').count();
    if nl > 5000 {
        // tail -n 4000: the last 4000 lines (one with no new line at the end counted too)
        let body = d.strip_suffix(b"\n").unwrap_or(&d);
        let st = body.iter().enumerate().rev().filter(|x| *x.1 == b'\n').nth(3999).map_or(0, |x| x.0 + 1);
        let t = f.with_extension(format!("tsv.{}", std::process::id()));
        if crate::nf::write(&t, &d[st..]).is_ok() {
            let _ = crate::nf::rename(&t, f);
        }
    }
}

/// (#1149) M says only that a PR is merged (「PR 802 併了（標示保留）。」), 60 characters at most, nothing asked, nothing broken: 208 of them in a week
/// from one cell to one other, each a turn of its own, 9 in 10 of those did nothing
fn only_merged(m: &[u8]) -> bool {
    let m = String::from_utf8_lossy(m);
    let r = m.trim().trim_start_matches("PR").trim_start_matches([' ', '#']);
    let t = r.trim_start_matches(|c: char| c.is_ascii_digit() || "、, –-#".contains(c)).trim_start_matches('都');
    m.trim_start().starts_with("PR") && r.starts_with(|c: char| c.is_ascii_digit()) && ["併了", "已併", "合了", "已合", "合併了"].iter().any(|w| t.starts_with(w)) && m.chars().count() <= 60 && !wants(m.as_bytes()) && !["行動", "掛了", "壞", "失敗", "紅", "錯", "退回"].iter().any(|w| m.contains(w))
}

/// send_dup COMMAND : its hc send says, to the same cell, what this tab said on card N with kit task say --to it in the last
/// 10 minutes: refused; to a cell on another machine: told kit task say N --to it gets there when hc can't
fn send_dup(kit: &Kit, sh: &Sh, cmd: &[u8], htab: &[u8], hagent: &[u8]) -> B {
    let Some((a, m)) = send_msg(cmd) else { return B::new() };
    // sed 's/^\[#[^]]*#\([0-9][0-9]*\)\].*/\1/': the card's number; the [#...] and the blanks after it off the message
    let Some(r) = m.strip_prefix(b"[#") else { return B::new() };
    let Some(e) = r.iter().position(|&c| c == b']') else { return B::new() };
    let seg = &r[..e];
    let Some(h) = seg.iter().rposition(|&c| c == b'#') else { return B::new() };
    let n = &seg[h + 1..];
    if !digits(n) {
        return B::new();
    }
    let r = &r[e + 1..];
    let m = &r[run(r, |c| c == b' ')..];
    if !as_bash() && only_merged(m) {
        return deny(&cat(&["只說 PR 併了、沒有要對方做事的，不要打進它的格（會叫醒它一次，十次有九次沒事做，#1149）：寫在卡上 kit task say ".as_bytes(), n, " \"…\"（不加 --to），它下次做事時會順便看到；它在等這個 PR 的話用 --wait pr:<號碼>，合了 kit 會叫它。這條指令整個沒跑：別的步驟（例如合併）照常再跑一次。要它接著做什麼，就把那件事寫進訊息再送".as_bytes()]));
    }
    let nn = n10(n).to_string(); // shortcut: bash's $((10#N)) wraps past 18 digits, this one stops at the top; no card is numbered so
    let f = kit.task_dir().join(format!("{nn}.tsv"));
    if f.is_file() && !(htab.is_empty() && hagent.is_empty()) {
        let a2 = if a.is_empty() || a.contains(&b'/') { B::new() } else { sh.tab_get(&a, b"agent") };
        let (av, a2, t, g, mv) = (awk_v(&a), awk_v(&a2), awk_v(htab), awk_v(hagent), awk_v(m));
        let cut = |s: &[u8]| -> B {
            if s.len() <= 120 {
                return s.to_vec();
            }
            let mut p = 120;
            while p > 0 && (0x80..0xc0).contains(&s[p]) {
                p -= 1;
            }
            s[..p].to_vec()
        };
        let same = |x: &[u8], y: &[u8]| x == y || (x.len() > y.len() && x.ends_with(y) && x[x.len() - y.len() - 1] == b'/') || (y.len() > x.len() && y.ends_with(x) && y[y.len() - x.len() - 1] == b'/');
        let mc = cut(&mv);
        let now = sh.now() as f64;
        let d = crate::nf::read(&f).unwrap_or_default();
        let hit = lines(&d).any(|l| {
            let x: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            x.len() >= 6
                && digits(x[0])
                && (x[1] == b"reply" || x[1] == b"fyi")
                && now - crate::awk::num(x[0]) <= 600.0
                && ((!x[3].is_empty() && x[3] == t.as_slice()) || (!g.is_empty() && x[2] == g.as_slice()))
                && cut(x[4]) == mc
                && x[5].split(|&c| c == b',').any(|p| !p.is_empty() && (same(p, &av) || p == a2.as_slice()))
        });
        if hit {
            return deny(&cat(&["已經用卡片送到了：這段話 10 分鐘內在 #".as_bytes(), nn.as_bytes(), " 用 kit task say --to ".as_bytes(), &a, " 說過，卡片已經轉給它，不用再 hc send（同一件事對方會收兩則）".as_bytes()]));
        }
    }
    // <this machine>/<tab> is here, not on another machine (#353: home/t1 told home/t2 is elsewhere; KIT_RS_AS_BASH: bash's)
    let bash = std::env::var_os("KIT_RS_AS_BASH").is_some_and(|v| !v.is_empty());
    if (if bash { a.clone() } else { sh.addr_here(&a) }).contains(&b'/') {
        return context(&cat(&[&a, " 在別台：hc 跨機器送不到（例如回 only reach the terminals here）時，改用 kit task say ".as_bytes(), nn.as_bytes(), b" --to ", &a, " \"…\"，卡片送得到，不要兩邊都送".as_bytes()]));
    }
    B::new()
}

// ---------- kit task check-commit ----------

/// kit task check-commit MSGFILE (git's commit-msg hook): the message names a card not done; its exit code (3: the cards on
/// another machine, bash asks there)
pub fn check_commit_main(args: &[B]) -> i32 {
    let kit = Kit::from_env();
    let sh = Sh::new(kit.conf.clone());
    let use_ = "用法：kit task check-commit <commit 訊息檔>";
    let [f] = args else { return die(use_.as_bytes()) };
    let fp = p(f);
    if f.is_empty() || !fp.is_file() {
        return die(use_.as_bytes());
    }
    let d = crate::nf::read(&fp).unwrap_or_default();
    if env("KIT_CI") == b"1" {
        // anyone can set it: each use kept, kit-ci.log (time, tab, user@host, repo, subject)
        use std::io::Write;
        let mut tab = env("KIT_TAB");
        if tab.is_empty() {
            tab = env("HC_TERMINAL_ID");
        }
        let host = cmd_out("hostname", &["-s"]).or_else(|| cmd_out("uname", &["-n"])).unwrap_or_default();
        let top = cmd_out("git", &["rev-parse", "--show-toplevel"]).unwrap_or_default();
        let subj = lines(&d)
            .find(|l| !l.starts_with(b"#") && l.iter().any(|&c| !matches!(c, b' ' | b'\t')))
            .map(|l| {
                let l = l.strip_suffix(b"\r").unwrap_or(l);
                crate::sh::office_cut(l, 120)
            })
            .unwrap_or_default();
        let l = cat(&[sh.now().to_string().as_bytes(), b"\t", &tab, b"\t", &cmd_out("id", &["-un"]).unwrap_or_default(), b"@", &host, b"\t", &top, b"\t", &subj, b"\n"]);
        let _ = crate::nf::OpenOptions::new().append(true).create(true).open(kit.conf.join("kit-ci.log")).and_then(|mut o| o.write_all(&l));
        return 0;
    }
    let tl = task_line(&d);
    // what the commit adds, for Windows (#431): a merge's or revert's is the other branch's or old code, checked where it was
    // made; a fixup!, squash!, amend! is checked (t1h: autosquashed into the main line)
    let other = msg_lines(&d).into_iter().map(|(raw, _)| raw).find(|r| r.iter().any(|&c| !matches!(c, b' ' | b'\t'))).is_some_and(|r| r.starts_with(b"Merge ") || r.starts_with(b"Revert "));
    if !other && crate::winlint::staged() > 0 {
        return die("上面這些寫法到 Windows 會壞（#431）：改好再 commit；只看這次新增的行".as_bytes());
    }
    let n = match tl {
        TaskLine::Merge => return 0,
        TaskLine::Bad(b) => return die(&cat(&["「".as_bytes(), &b, "」寫錯了：要寫成 Task: N（只有卡號），放在最後一段（跟 Co-Authored-By 同一段，中間不要空行）".as_bytes()])),
        TaskLine::None => {
            let c = Run::new(&sh, true, true).task_chan();
            let c: B = if c.is_empty() { "<這個 repo 的頻道>".as_bytes().to_vec() } else { c };
            return die(&cat(&["這個 commit 沒有對到任務卡：先 kit task new \"…\" --channel ".as_bytes(), &c, "，或用已有的卡（kit task list），在 commit 訊息最後加一行 Task: N".as_bytes()]));
        }
        TaskLine::Card(n) => n,
    };
    // 12/09 #211: Task: in its own paragraph (a blank line before Co-Authored-By) is no trailer
    if in_path("git").is_some() {
        let o = std::process::Command::new("git").args(["interpret-trailers", "--parse"]).arg(&fp).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().map(|o| o.stdout).unwrap_or_default();
        if !o.split(|&c| c == b'\n').any(|l| l.starts_with(b"Task:")) {
            return die(&cat(&["Task: 要放在最後一段（跟 Co-Authored-By 同一段，中間不要空行）：現在 Task: ".as_bytes(), &n, " 跟最後一段之間隔了空行，git 只認最後一段，CI 和 kit 才對得到這張卡".as_bytes()]));
        }
    }
    let not_found = || die(&cat(&["任務卡 #".as_bytes(), &n, " 不存在：開新卡（kit task new \"…\"）或用已有的卡，改 commit 訊息的 Task: 那行".as_bytes()]));
    let o = if far_cards(&sh) {
        // kit task show N --json on the cards' machine (task_far); it could not be asked: let through, said
        match crate::task_w::far::far_show(&sh, &n) {
            Ok(o) => o,
            Err(o) if index_of(&o, b"\"code\": \"not_found\"").is_some() => return not_found(),
            Err(o) => {
                let m = index_of(&o, b"\"message\": \"").map(|i| &o[i + 12..]).map(|r| &r[..r.iter().position(|&c| c == b'"').unwrap_or(0)]).unwrap_or(b"");
                put(true, &cat(&["kit: 問不到任務卡 #".as_bytes(), &n, "（".as_bytes(), m, "），先放行\n".as_bytes()]));
                return 0;
            }
        }
    } else {
        // kit task show N --json (task_n: 9 digits at most, a card that is there)
        match if n.len() <= 9 { kit.task_show(n10(&n).to_string().as_bytes()) } else { None } {
            Some(o) => chomp(o),
            None => return not_found(),
        }
    };
    let acts_at = index_of(&o, b"\"acts\": [");
    if index_of(&o[..acts_at.unwrap_or(o.len())], b"\"state\": \"done\"").is_some() {
        return die(&cat(&["任務卡 #".as_bytes(), &n, " 已經做完了：開新卡（kit task new \"…\"）或用還在做的卡，改 commit 訊息的 Task: 那行".as_bytes()]));
    }
    let a = action_lines(&d);
    if a.iter().all(|&c| matches!(c, b' ' | b'\t' | b'\n')) {
        return 0;
    }
    let Some(acts) = act_list(&a) else {
        let a1: B = a.iter().map(|&c| if c == b'\n' { b' ' } else { c }).collect();
        return die(&cat(&["Action: 那行只能寫任務卡 #".as_bytes(), &n, " 的行動編號（1 到 4 位數字，用 , 或空白隔開，最多 10 個）：".as_bytes(), &a1]));
    };
    let x = match acts_at {
        Some(i) => &o[i + 9..],
        None => &o[..],
    };
    let x = &x[..index_of(x, b"], \"meets\": [").unwrap_or(x.len())];
    for k in acts {
        let pat = format!("{{\"k\": {k}, \"text\": ");
        let Some(i) = index_of(x, pat.as_bytes()) else {
            return die(&cat(&["任務卡 #".as_bytes(), &n, " 沒有行動 #".as_bytes(), k.to_string().as_bytes(), "：改 commit 訊息的 Action: 那行（kit task show ".as_bytes(), &n, " 看有哪些）".as_bytes()]));
        };
        let r = &x[i + pat.len()..];
        let r = match index_of(r, b", \"done\": ") {
            Some(j) => &r[j + 10..],
            None => r,
        };
        if r.starts_with(b"true") {
            return die(&cat(&["任務卡 #".as_bytes(), &n, " 的行動 #".as_bytes(), k.to_string().as_bytes(), " 已經做完了：改 commit 訊息的 Action: 那行".as_bytes()]));
        }
    }
    0
}

enum TaskLine {
    Merge,
    Bad(B),
    None,
    Card(B),
}
/// the lines git keeps of a message (up to the scissors line, comments not), each with its CR off; the first one's raw too
fn msg_lines(d: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut v = Vec::new();
    for l in lines(d) {
        if is_scissors(l) {
            break;
        }
        if l.starts_with(b"#") {
            continue;
        }
        v.push((l, l.strip_suffix(b"\r").unwrap_or(l)));
    }
    v
}
/// /^# -+ >8 -+$/
fn is_scissors(l: &[u8]) -> bool {
    let Some(r) = l.strip_prefix(b"# ") else { return false };
    let a = run(r, |c| c == b'-');
    let Some(r) = r[a..].strip_prefix(b" >8 ") else { return false };
    a > 0 && !r.is_empty() && r.iter().all(|&c| c == b'-')
}
/// the card a message names: its last line Task: N (#: ok), else the last Task:|task: line (written wrong); a merge, revert,
/// fixup, squash, amend: let through
fn task_line(d: &[u8]) -> TaskLine {
    let (mut t, mut b, mut s) = (B::new(), B::new(), false);
    for (raw, l) in msg_lines(d) {
        if !s && raw.iter().any(|&c| !matches!(c, b' ' | b'\t')) {
            s = true;
            if [&b"Merge "[..], b"Revert ", b"fixup! ", b"squash! ", b"amend! "].iter().any(|x| raw.starts_with(x)) {
                return TaskLine::Merge;
            }
        }
        if let Some(r) = l.strip_prefix(b"Task:") {
            let r = &r[run(r, bl)..];
            let r = r.strip_prefix(b"#").unwrap_or(r);
            let k = run(r, |c| c.is_ascii_digit());
            if k > 0 && r[k..].iter().all(|&c| bl(c)) {
                t = r[..k].to_vec();
            }
        }
        if l.starts_with(b"Task:") || l.starts_with(b"task:") {
            b = l.to_vec();
        }
    }
    if !t.is_empty() {
        TaskLine::Card(t)
    } else if !b.is_empty() {
        TaskLine::Bad(chomp(b))
    } else {
        TaskLine::None
    }
}
/// the Action: lines' values, a line each (the new lines at the end off)
fn action_lines(d: &[u8]) -> B {
    let v: Vec<&[u8]> = msg_lines(d).into_iter().filter_map(|(_, l)| l.strip_prefix(b"Action:").map(|r| &r[run(r, bl)..])).collect();
    chomp(v.join(&b'\n'))
}
/// act_list TEXT : its action numbers (1 to 4 digits; , # blanks between), each once, the first 10; none: a word that is not
/// one, or more than 10
fn act_list(a: &[u8]) -> Option<Vec<u32>> {
    let (mut o, mut bad): (Vec<u32>, bool) = (Vec::new(), false);
    let mut n = 0;
    for x in a.split(|&c| matches!(c, b',' | b'#' | b'\r' | b'\t' | b' ' | b'\n')).filter(|x| !x.is_empty()) {
        if !digits(x) || x.len() > 4 || n10(x) < 1 {
            bad = true;
            continue;
        }
        let k = n10(x) as u32;
        if o.contains(&k) {
            continue;
        }
        n += 1;
        if n > 10 {
            bad = true;
        } else {
            o.push(k);
        }
    }
    (!bad).then_some(o)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn asks_only_for_the_writing() {
        let hit = |c: &str| zsh_only(c.as_bytes()) && !needs_yes(c.as_bytes());
        // what stopped cells 12/20-24
        assert!(hit("L=$(ls -d ~/a/*/ | head -6); for j in ${(f)L}; do grep -l x $j/args.json; done"));
        assert!(hit("for x in qt:app:main; do a=${x%%:*}; r=${${x#*:}%:*}; echo $a $r; done"));
        assert!(hit("echo \"${(f)L}\"\nwc -l a"));
        // near them, never asked about
        for c in ["for f in $L; do wc -l ${f%/}; done", "echo ${x#*:} ${#x} ${x:-${y}} ${x[(r)a]}", "grep -n '${(f)x}' a.sh", "echo \\${(f)x}", "# ${(f)x}\nls", "cat > a.txt <<'E'\n${(f)x}\nE", "ls"] {
            assert!(!zsh_only(c.as_bytes()), "{c}");
        }
        // a person's yes: left alone, whatever its writing
        for c in ["rm -f", "find . -delete; echo", "xargs /bin/rm", "chmod 600", "sudo cat", "git push", "git clean -fd", "curl -T", "cat ~/.ssh/config", "cat ~/x/secret/a", "kill", "echo \"$(rm x)\"", "bash -c 'rm x'", "Remove-Item", "defaults write", "rm.exe -r x", "C:\\Windows\\RM.EXE x", "taskkill /F", "/c/x/taskkill.exe", "kubectl.cmd get", "Stop-Process"] {
            assert!(zsh_only(format!("{c} ${{(f)x}}").as_bytes()) && !hit(&format!("{c} ${{(f)x}}")), "{c}");
        }
    }
    #[test]
    fn env_dumps() {
        for c in ["env", "printenv", "printenv HOME", "cd x && env | grep A", "sudo env -0", "set", "x; set", "export -p", "export", "declare -x", "typeset -p",
            "ps auxe", "ps -E", "cat /proc/1/environ", "echo $CLAUDE_CODE_OAUTH_TOKEN", "echo \"${CLAUDE_CODE_OAUTH_TOKEN:0:5}\"",
            "python3 -c 'import os; print(os.environ)' /proc/self", "cat ~/.config/agentkit/secret/claude-oauth-1", "bash -c 'env'", "(env)", "FOO=1 env",
            "declare -p CLAUDE_CODE_OAUTH_TOKEN", "typeset -p CLAUDE_CODE_OAUTH_TOKEN", "v=CLAUDE_CODE_OAUTH_TOKEN; echo ${!v}", "echo ${!CLAUDE*}", "echo ${(P)v}",
            "echo ${CLAUDE_CODE_OAUTH_TOKEN:+$CLAUDE_CODE_OAUTH_TOKEN}", "echo ${CLAUDE_CODE_OAUTH_TOKEN:-x}", "x='CLAUDE_CODE_OAUTH_TOKEN:+'", "echo ${!v:+a.b}",
            "python3 -c 'import os; print(os.environ[\"A\"], dict(os.environ))' /proc/1", "python3 -c 'print(open(\"/proc/1/environ\").read()[0])'",
            "echo ${!a[@]} ${!v}", "echo ${!a[0]}", "echo ${!a[@]:0}", "echo ${!v@}", "echo ${![@]}", "echo ${!v=x}", "echo ${!v?.x}", "echo ${!v?x}", "echo ${!v|x}", "echo ${!v:-x}", "echo ${!#}", "echo ${!1}",
            "echo `${!a && b}` ${!v}",
            "printenv CLAUDE_CODE_OAUTH_TOKEN", "python3 -c 'import os; print(os.environ[\"CLAUDE_CODE_OAUTH_TOKEN\"])'"] {
            assert!(env_dump(c.as_bytes()).is_some(), "{c}");
        }
        for c in ["env FOO=1 cargo test", "env -i PATH=/bin sh x", "set -euo pipefail", "export FOO=1", "declare -A m", "ps aux", "ps -ef", "echo env",
            "grep -n printenv x.rs", "git commit -m 'set'", "echo \"$HOME\"", "kit claude-token status", "cat <<EOF\nenv\nEOF",
            "a=(x.md y.md); for i in \"${!a[@]}\"; do sed -n 1p \"${a[$i]}\"; done", "echo ${!a_1[*]}",
            "echo \"set: ${CLAUDE_CODE_OAUTH_TOKEN:+yes}\"", "node -e 'console.log(`${x.slot}${!x.has ? \"\" : 1}`)'",
            // (#693) JS templates; no shell reads a variable there (bad substitution)
            "node -e 'console.log(`${!a && b}`)'", "node -e 'console.log(`${!f(x)}`)'", "node -e 'console.log(`${!(a || b)}`)'", "node -e 'console.log(`${!!a}`)'",
            "python3 -c 'import os; print(open(os.environ[\"SRC\"]), os.environ.get(\"A\"), \"/proc/cpuinfo\")'"] {
            assert!(env_dump(c.as_bytes()).is_none(), "{c}");
        }
    }
    /// (#492) a program that prints its whole environment; one variable, the names, what is handed to a child: let through
    #[test]
    fn env_prints() {
        for c in ["python3 -c 'import os; print(os.environ)'", "python3 -c 'import os; print(dict(os.environ))'", "python3 - <<'E'\nimport os\nprint( os.environ )\nE", "/usr/bin/python3.11 -c 'import os,json; print(json.dumps(dict(os.environ), indent=1))'",
            "python -c 'import json,os\njson.dumps({**os.environ})'", "python3 -c 'from os import environ; print(environ)'", "python3 -c 'print(\"env\", os.environ)'", "python3 -c 'print(sorted(os.environ.items()))'", "python3 -c 'pprint.pprint(os.environ.copy())'",
            "ssh h \"python3 -c 'print(os.environ)'\"", "cat > a.py <<'E'\nprint(os.environ)\nE\npython3 a.py",
            "node -e 'console.log(process.env)'", "node -e 'console.log(JSON.stringify(process.env, null, 2))'", "node -p process.env", "node -p 'process.env'", "node -e 'console.log({...process.env})'", "node -e 'console.log(\"x\", process.env)'",
            "ruby -e 'p ENV'", "ruby -e 'puts ENV.to_h'", "ruby -e 'puts(ENV.inspect)'", "perl -e 'print %ENV'", "perl -MData::Dumper -e 'print Dumper(\\%ENV)'",
            // (/proc/…/environ read, an index after it: not Python's os.environ["X"])
            "python3 -c 'print(open(\"/proc/1/environ\")[0])'", "x=/proc/1/environ[0]"] {
            assert!(env_dump(c.as_bytes()).is_some(), "{c}");
        }
        for c in ["python3 -c 'import os; print(os.environ[\"HOME\"], os.environ.get(\"A\"))'", "python3 -c 'subprocess.run(a, env=dict(os.environ, X=\"1\"))'", "python3 -c 'print(subprocess.run(a, env={**os.environ, \"X\": \"1\"}).stdout)'",
            "python3 -c 'print(run([\"x\"], env=os.environ))'", "python3 -c 'print(\"A\" in os.environ, len(os.environ))'", "python3 -c 'print(sorted(os.environ))'", "python3 -c 'e = dict(os.environ); e[\"X\"] = \"1\"'", "python3 -c 'app(environ, start)'",
            "python3 -c 'my_environ = 1; print(my_environ)'", "grep -rn 'print(os.environ)' rs", "node -p process.env.HOME", "node -p 'process.env[\"A\"]'", "node -e 'console.log(process.env.HOME)'", "node -e 'console.log(Object.keys(process.env))'",
            "node -e 'console.log(spawnSync(\"x\", { env: { ...process.env, A: 1 } }))'", "ruby -e 'p ENV[\"HOME\"]'", "ruby -e 'puts ENV.fetch(\"A\")'", "ruby -e 'p ENV.keys'", "perl -e 'print $ENV{HOME}'", "perl -e 'print keys %ENV'"] {
            assert_eq!(env_dump(c.as_bytes()), None, "{c}");
        }
    }
    /// (#829) a subagent does not take, close or mark its cell's work
    #[test]
    fn subagent_takes_work() {
        for (c, x) in [("kit task done 888", "kit task done 888"), ("cd /x && kit task take 12 --force", "kit task take 12"), ("export PATH=$HOME/.local/bin:$PATH; kit task act 888 849 done --proof \"a b\"", "kit task act 888 849 done"),
            ("~/.local/bin/kit task act 7 '#3' --wait time:14:10", "~/.local/bin/kit task act 7 #3 --wait"), ("for k in 1 2; do kit task act 7 $k drop --why x; done", "kit task act 7 $k drop"), ("KIT_TAB=t1 kit task done 5 | tail -1", "kit task done 5")] {
            assert_eq!(takes_work(c.as_bytes()).map(|v| String::from_utf8(v).unwrap()).as_deref(), Some(x), "{c}");
        }
        for c in ["kit task show 888", "kit task list", "kit task say 888 'kit task done 888'", "kit task act 888 \"再查一次\" --agent t1", "echo kit task done 888", "grep -n 'kit task take' x.md", "cat > n.md <<'E'\nkit task done 888\nE", "kit note done"] {
            assert_eq!(takes_work(c.as_bytes()), None, "{c}");
        }
        for (j, x) in [(r#"{"agent_id":"a1b2","agent_type":"general-purpose","tool_name":"Bash"}"#, true), (r#"{"agent_type":"boss","tool_name":"Bash"}"#, false), (r#"{"agent_id":"","tool_name":"Bash"}"#, false),
            (r#"{"agent_id":null,"tool_name":"Bash"}"#, false), (r#"{"tool_name":"Agent","tool_response":{"agent_id":"a1b2"}}"#, false), (r#"{"tool_name":"Bash","tool_input":{"command":"echo '\"agent_id\":\"x\"'"}}"#, false)] {
            assert_eq!(in_subagent(j.as_bytes()), x, "{j}");
        }
    }
    /// (#962) a subagent only looks at the notices
    #[test]
    fn subagent_sends_all() {
        for c in ["kit office all \"大家先停\" --stop", "cd /x && ~/.local/bin/kit office all --end 3", "kit office all --json 停"] {
            assert!(sends_all(c.as_bytes()), "{c}");
        }
        for c in ["kit office all", "kit office all --json 2>&1 | head", "kit office say 'kit office all 停'", "echo kit office all 停"] {
            assert!(!sends_all(c.as_bytes()), "{c}");
        }
    }
    /// (#829) a heredoc's text only written to a file is let through; one that is run, or may be, is still refused
    #[test]
    fn env_dump_heredoc() {
        // (what a reviewer's table of a driver book's sentences had in it, and more)
        const T: &str = "| printk | env |\nenv\nset\n`env`\nthe environment, /proc/self/environ\n${!v}\n$CLAUDE_CODE_OAUTH_TOKEN\n~/.config/agentkit/secret/x\n";
        for c in ["cat > t.md <<'E'\n@E\n", "cd /x && cat >> \"$D/表 1.md\" <<\"E\"\n@E\nwc -l y", "cat <<'E' > d/t.md\n@E", "mkdir -p d; cat >t.md<<'E' && echo ok\n@E\n",
            "cat > a.md <<'E'\n@E\ncat > b.md <<'E'\n@E\nls -l"] {
            assert_eq!(env_dump(c.replace('@', T).as_bytes()), None, "{c}");
        }
        for c in ["cat > t.sh <<'E'\n@E\nbash t.sh", "cat > t.md <<E\n@E\n", "cat <<'E' | bash\n@E\n", "bash <<'E'\n@E\n", "cat > >(sh) <<'E'\n@E\n", "python3 - <<'E'\n@E\n",
            "cat > t.md <<'E'\nx\nE\nenv", "cat > \"$F\" <<'E'\n@E\nbash $F", "cat > t.md <<'E'\n@", "bash -c \"$(cat <<'E'\n@E\n)\"", "cat > a <<'E' > t.sh\n@E\n. ./t.sh", "cat > a <<'E'\nx\nE\n@",
            "{ cat > /dev/stdout <<'E'\n@E\n} | sh", "cat > /dev/fd/1.txt <<'E'\n@E\n", "cat > conftest.py <<'E'\n@E\npytest -q", "cat > Makefile <<'E'\n@E\nmake", "cat > mm.py <<'E'\n@E\npython3 -m mm"] {
            assert!(env_dump(c.replace('@', T).as_bytes()).is_some(), "{c}");
        }
        let deep: String = (0..5000).map(|i| format!("bash <<'E{i}'\n")).collect();
        assert!(env_dump(deep.as_bytes()).is_some());
        // (a shell reads it: only what a command there does)
        for (c, x) in [("bash <<'E'\ncd x\nenv\nE\n", Some("env")), ("cat <<'E' | sudo sh -s\nset\nE\n", Some("set")), ("/bin/zsh -s <<E\nexport -p\nE\n", Some("export -p")), ("bash <<'E'\nset -e\necho env\nE\n", None),
            ("cat <<'E'\nenv\nE\n", None), ("echo 'the environment in /proc/1/maps'", None), ("cat /proc/1/environ", Some("environ 和 /proc/"))] {
            assert_eq!(env_dump(c.as_bytes()), x.map(|x| x.as_bytes().to_vec()), "{c}");
        }
    }
    #[test]
    fn small() {
        assert!(grep_lines(b"cd /tmp && claude plugin install x@y", &plugin_core) && grep_lines(b"x\nomp  skill\tinstall", &plugin_core));
        assert!(!grep_lines(b"grep -n \"claude plugin install\" x", &plugin_core) && !grep_lines(b"claude plugin installs", &plugin_core));
        assert!(grep_lines(b"then claude mcp add", &plugin_core) && grep_lines(b"(codex plugin add z", &plugin_core));
        for c in ["cargo build", "cd rs && cargo test -q", "./gradlew x", "gradle", "bash tests/run.sh", "./tests/run.sh -j 6", "pwsh -File x tests/a.ps1", "node tests/x.js", "npm run build", "xcodebuild -x"] {
            assert!(grep_lines(c.as_bytes(), &heavy_core), "{c}");
        }
        for c in ["echo cargo build", "cargo builds", "pwsh x; tests/a", "gradlewx", "nodejs tests/"] {
            assert!(!grep_lines(c.as_bytes(), &heavy_core), "{c}");
        }
        // #152: run here (a command's start, under sudo or env), the lock without taskpolicy -b: heavy; named in a string, a heredoc,
        // grep's, ps's or ssh's arguments, under lockf … taskpolicy -b: not
        for c in ["cd rs && cargo build -q", "env X=1 cargo test", "x=$(bash tests/run.sh)", "lockf -k ~/.cache/qt-app/mac-heavy.lock cargo build", "lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b cargo build && cargo test",
            "bash -c \"cd rs && cargo build -j 2\"", "cd x; /bin/zsh -lc 'tests/run.sh rs'", "sh -ec \"echo \\\"a\\\"; cargo test\"", "bash -l -c 'lockf -k ~/.cache/qt-app/mac-heavy.lock cargo build'",
            // (t1h's review of c5d8a73) the string over several lines, -o NAME and --norc before -c
            "bash -c 'cd rs\ncargo build -j 2'", "echo x; bash -lc \"cd rs &&\n  cargo test\"", "bash -o pipefail -c 'cargo build | tee x'", "bash --norc -c \"cargo build\"", "zsh --no-rcs -o errexit -lc 'tests/run.sh'"] {
            assert!(heavy_here(c.as_bytes()), "{c}");
        }
        for c in ["kit task act 3 \"lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b cargo build 之後\" --agent t1", "grep -n mac-heavy.lock ~/x", "ps ax | grep 'mac-heavy.lock'",
            "cat > x.sh <<'EOF'\ncargo build -j 2\nbash tests/run.sh\nEOF", "ssh home 'ssh -o BatchMode=yes home-ci-appbuild \"cd k && tests/run.sh -j 2\"'", "lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b cargo build -j 2", "echo 'cargo build' # tests/run.sh",
            "bash -c \"echo cargo build\"", "grep -n \"bash -c 'cargo build'\" x", "bash -c cargo", "bash 'cargo build'", "bash -lc 'lockf -k ~/.cache/qt-app/mac-heavy.lock taskpolicy -b cargo build'",
            "bash -c 'echo hi\necho cargo build'", "bash -o -c 'cargo build'", "grep x <<'EOF'\nbash -c 'cargo build'\nEOF"] {
            assert!(!heavy_here(c.as_bytes()), "{c}");
        }
        // jay 12/14: a role's agent opened in the background is refused; the Agents panel's tab.new and a mention are not
        for c in ["hc run --bg -- kit open claude --agent reviewer --tab reviewer-qt-app", "hc run --outlive-parent -- sh -c 'kit open claude --agent reviewer --tab reviewer-security'",
            "cd ~/agents && kit open claude --agent=reviewer", "x=1; hc run -- sh -c \"kit open codex --agent ci\""] {
            assert!(role_bg(c.as_bytes()), "{c}");
        }
        for c in ["herdr-app do tab.new '{\"argv\":[\"kit\",\"open\",\"claude\",\"--agent\",\"reviewer\",\"--tab-env\",\"HC_TERMINAL_ID\"]}'", "kit open claude --agent reviewer --tab-env HC_TERMINAL_ID",
            "kit task say 3 \"hc run -- kit open claude --agent reviewer 不要這樣\"", "hc run --bg -- kit open claude", "grep -n 'kit open claude --agent' x", "hc run -- bash x.sh; echo --agent"] {
            assert!(!role_bg(c.as_bytes()), "{c}");
        }
        // #501: the 8765 entry reached from inside home or home-ci; from the Mac, or a mention, is not
        for c in ["ssh home 'curl -sk https://entry.example:8765/herdr/status'", "ssh home 'ssh -o BatchMode=yes home-ci-appbuild \"curl -k https://10.0.0.1:8765/\"'",
            "ssh -p 2 home \"nc -vz 127.0.0.1 8765\"", "ssh home-ci-qtdev 'exec 3<>/dev/tcp/127.0.0.1/8765'"] {
            assert!(home_8765(c.as_bytes(), false), "{c}");
        }
        assert!(home_8765(b"curl -s http://127.0.0.1:8765/x", true));
        // (#441) a rerun: the run or job id and the repo named, to ask GitHub about; no id or not a rerun: none
        for (c, want) in [
            ("gh run rerun 49344182829 -R owner/app", Some(("runs", "49344182829", "owner/app"))),
            ("gh run rerun -R owner/app 49344182829 --failed", Some(("runs", "49344182829", "owner/app"))),
            ("cd ~/src/app && gh run rerun --job 148271490995", Some(("jobs", "148271490995", ""))),
            ("gh run rerun --job=148271490995 --repo=owner/app", Some(("jobs", "148271490995", "owner/app"))),
            ("gh api -X POST repos/owner/app/actions/runs/49344182829/rerun-failed-jobs", Some(("runs", "49344182829", "owner/app"))),
            ("gh run view 49344182829 -R owner/app", None),
            ("gh run rerun -R owner/app", None),
            ("gh api repos/owner/app/actions/runs/49344182829", None),
        ] {
            let got = rerun_of(c.as_bytes()).map(|(k, i, r)| (k, String::from_utf8_lossy(&i).into_owned(), String::from_utf8_lossy(&r).into_owned()));
            assert_eq!(got, want.map(|(k, i, r)| (k, i.to_string(), r.to_string())), "{c}");
        }
        for c in ["curl -sk https://entry.example:8765/herdr/status", "ssh home 'grep -n 8765 /etc/nftables.conf'", "ssh home 'curl http://127.0.0.1:8080/'"] {
            assert!(!home_8765(c.as_bytes(), false), "{c}");
        }
        for (c, y) in [
            (&b"ssh home 'ssh -o BatchMode=yes home-ci-appbuild \"cd k && tests/run.sh -j 2\"'"[..], true),
            (b"ssh home 'ssh home-ci-appbuild \"bash tests/run.sh rs task task2\"'", true),
            (b"ssh home-ci-qtdev 'cd q && ./full-test.sh'", true),
            (b"ssh home-ci-qtdev 'ls t | xargs -P 4 -n 1 pytest'", true),
            (b"ssh home-ci-appbuild 'cargo nextest run --workspace'", true),
            (b"ssh home-ci-qtdev 'python -m pytest -n auto tests'", true),
            (b"ssh home 'ssh home-ci-appbuild \"cd k && tests/run.sh -j 2 rs-addrm place\"'", false),
            (b"ssh home-ci-appbuild 'ci-heavy run --task 5 -- tests/run.sh -j 2'", false),
            (b"ssh home-ci-appbuild 'cargo check -j 4 && cargo nextest run -E test(x)'", false),
            (b"ssh home-ci-qtdev 'pytest tests/test_a.py'", false),
            (b"ssh home 'ssh home-ci-appbuild \"bash tests/sh/rs.sh\"'", false),
            (b"ssh home 'cd k && tests/run.sh'", false),
            (b"ssh home 'ssh home-ci-appbuild \"cd r && cargo test -j 8\"'", true),
            (b"ssh home-ci-appbuild 'cargo build --release -p kit'", true),
            (b"ssh home-ci-appbuild 'cd a && ./gradlew assembleDebug'", true),
            (b"ssh home-ci-appbuild 'ci-heavy run --task 5 -- cargo test'", false),
            (b"ssh home-ci-appbuild 'cargo test -p kit hook::tests'", false),
            (b"ssh home-ci-appbuild 'cargo test --test cli'", false),
            (b"ssh home-ci-appbuild './gradlew testDebugUnitTest --tests a.B'", false),
            (b"ssh home-ci-appbuild './gradlew --stop'", false),
            (b"echo 'ssh home-ci-appbuild tests/run.sh'", false),
        ] {
            assert_eq!(ci_heavy(c), y, "{}", String::from_utf8_lossy(c));
        }
        for (c, y) in [
            (&b"ssh home 'ssh -o BatchMode=yes home-ci-appbuild \"nohup ~/android-sdk/emulator/emulator -avd fold8fz -port 5600 &\"'"[..], true),
            (b"ssh home-ci-appbuild 'sg kvm -c \"emulator @mine -no-window\"'", true),
            (b"ssh home-ci-appbuild 'pgrep -f x; emulator -avd mine'", true),
            (b"ssh home-ci-appbuild '~/bin/emu-own start mine 5600 --min 45'", false),
            (b"ssh home-ci-appbuild 'emulator -list-avds'", false),
            (b"ssh home 'ssh home-ci-appbuild \"pgrep -af \\\"emulator -avd fold8fz\\\"\"'", false),
            (b"ssh home-ci-appbuild 'ps ax | grep emulator -avd x'", false),
            (b"emulator -avd mine", false),
        ] {
            assert_eq!(own_emulator(c), y, "{}", String::from_utf8_lossy(c));
        }
        assert!(runs_hc_send(b"cd x && hc send t2 hi") && runs_hc_send(b"FOO=\"a b\" sudo hc send t2 x") && runs_hc_send(b"cat <<'EOF'\nhc send x\nEOF\nhc send t2 y"));
        assert!(!runs_hc_send(b"echo 'hc send t2'") && !runs_hc_send(b"cat <<EOF\nhc send t2 x\nEOF") && !runs_hc_send(b"x # hc send t2 y") && !runs_hc_send(b"hc send"));
        assert!(!runs_hc_send(b"hc send --help") && !runs_hc_send(b"hc send  -h 2>&1 | head -40") && !runs_hc_send(b"hc --version; hc send -h;"));
        assert!(runs_hc_send(b"hc send -h; hc send t2 hi") && runs_hc_send(b"hc send --helper t2 hi") && runs_hc_send(b"hc send t2 --help"));
        assert_eq!(tag_sends(b"cd x && hc send --key k t2 \"hi\"", b"[#c #5] "), Some(b"cd x && hc send --key k t2 \"[#c #5] hi\"".to_vec()));
        assert_eq!(tag_sends(b"hc send t2 hi", b"T "), Some(b"hc send t2 'T ' hi".to_vec()));
        assert_eq!(tag_sends(b"hc send --now", b"T "), None);
        assert_eq!(card_line(b"1\t\tt18 is back"), (&b"1"[..], &b""[..], &b"t18 is back"[..]));
        assert_eq!(card_line(b"492\therdr\tkit and core"), (&b"492"[..], &b"herdr"[..], &b"kit and core"[..]));
        assert_eq!(send_msg(b"hc send --ttl 5 home/t2 '[#c #3] a\tb' x"), Some((b"home/t2".to_vec(), b"[#c #3] a b".to_vec())));
        for (m, y) in [
            ("PR 802 併了（標示保留）。", true),
            ("PR 745、746 已合。", true),
            ("PR 715 併了（標示保留）。713 還開著，等化境第二位讀者。", true),
            ("PR 343 合併了，可以 rebase，請接著做", false),
            ("PR 572 還沒併", false),
            ("PR 367 已合。別推 368", false),
            ("PR 802 併了，正式站掛了", false),
            ("PR 803 併了，CI 紅", false),
            ("PR 543 合了。行動 2370 可以收", false),
            ("PR 754 併了（部位規模、接受風險拿掉標示）。順手（不擋）：部位規模的 case-chart/Figure 2-1、9-13 那幾句兩位裡至少組24甲核不了（要看圖），下次有看圖額度可核。", false),
            ("#6018 已合進 main，守門測試是雙向的", false),
        ] {
            assert_eq!(only_merged(m.as_bytes()), y, "{m}");
        }
        assert_eq!(json_unq(b"\"a\\\"b\\n\\u0041\\u4e2D\\\\\""), b"a\"b\nA\\u4e2d\\".to_vec());
        assert_eq!(lead_word(b"X='a b'  hc"), 9);
        assert_eq!(lead_word(b"done x"), 0);
        assert!(is_scissors(b"# ------------------------ >8 ------------------------") && !is_scissors(b"#  >8 --"));
        assert!(matches!(task_line(b"fix\n\nTask: #12 \nCo: x\n"), TaskLine::Card(n) if n == b"12"));
        assert!(matches!(task_line(b"Merge x\nTask: 1\n"), TaskLine::Merge));
        assert!(matches!(task_line(b"fix\n\ntask: 12\n"), TaskLine::Bad(_)));
        assert_eq!(act_list(b"1, #2 2\n3"), Some(vec![1, 2, 3]));
        assert_eq!(act_list(b"1 x"), None);
        assert_eq!(act_list(b"0"), None);
    }
}
