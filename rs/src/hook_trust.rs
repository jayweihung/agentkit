//! kit's own three hooks in ~/.codex/hooks.json trusted by kit itself (#1382): Codex stops a cell at "Hooks need review" when
//! they are new or changed. Only on an account that says so (the file codex-own-hooks in kit's config folder, its first line
//! "trust"; no such file: the question for you, as before), never root, only by the kit installed there and written by nobody
//! else, and only for an entry of Codex's hooks/list that is, field for field, what this kit writes (WANT). One listed twice,
//! turned off, with a field kit does not know, or an answer not whole: not trusted, the question stays.
use crate::card::B;
use crate::sync_files::{bp, cat};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// where Codex says a hook given with its -c is from
pub(crate) const FLAGS: &[u8] = b"/<session-flags>/config.toml";

/// one of kit's hooks as kit sync writes it
pub(crate) struct Want {
    /// hooks.json's name of it: PreToolUse
    pub ev: &'static str,
    pub matcher: Option<&'static str>,
    pub cmd: B,
    pub secs: &'static str,
}
/// what Codex says of one of kit's hooks (exactly one entry is it)
#[derive(Debug, PartialEq, Clone)]
pub(crate) struct Row {
    pub ev: &'static str,
    /// its key's text in the answer, as JSON has it (without its quotes)
    pub key: B,
    pub hash: B,
    pub trust: Trust,
    pub on: bool,
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub(crate) enum Trust {
    Yes,
    New,
    Changed,
}

/// a JSON string's text ("…" with its quotes); None: not a string, or an escape that is not one
fn text(v: &[u8]) -> Option<B> {
    let v = v.strip_prefix(b"\"")?.strip_suffix(b"\"")?;
    let (mut o, mut i) = (B::new(), 0);
    while i < v.len() {
        if v[i] != b'\\' {
            o.push(v[i]);
            i += 1;
            continue;
        }
        let c = *v.get(i + 1)?;
        i += 2;
        match c {
            b'"' | b'\\' | b'/' => o.push(c),
            b'n' => o.push(b'\n'),
            b't' => o.push(b'\t'),
            b'r' => o.push(b'\r'),
            // (one of two halves is not a char: None, the question for you)
            b'u' => {
                let h = std::str::from_utf8(v.get(i..i + 4)?).ok()?;
                o.extend_from_slice(char::from_u32(u32::from_str_radix(h, 16).ok()?)?.to_string().as_bytes());
                i += 4;
            }
            _ => return None,
        }
    }
    Some(o)
}
/// A PATH as it is compared: on Windows / for \ and no upper case; a relative one or one with .. : None
fn plain(p: &[u8], win: bool) -> Option<B> {
    let q: B = if win { p.iter().map(|c| if *c == b'\\' { b'/' } else { c.to_ascii_lowercase() }).collect() } else { p.to_vec() };
    let abs = if win { q.len() > 2 && q[0].is_ascii_alphabetic() && &q[1..3] == b":/" } else { q.first() == Some(&b'/') };
    (abs && !q.split(|c| *c == b'/').any(|x| x == b".." || x == b".")).then_some(q)
}
/// Codex's hooks/list answer (one line) -> its hooks' fields as JSON text; None: not an answer without errors for one folder
fn hooks(a: &[u8]) -> Option<Vec<BTreeMap<B, B>>> {
    let doc = crate::json::Doc::parse(a).ok()?;
    let mut o: BTreeMap<usize, BTreeMap<B, B>> = BTreeMap::new();
    let mut fine = false;
    for l in doc.leaves().split(|c| *c == b'\n').filter(|l| !l.is_empty()) {
        let f: Vec<&[u8]> = l.split(|c| *c == b'\t').collect();
        match f.as_slice() {
            [b"result", b"data", b"1", b"errors", v] => fine = *v == b"[]",
            [b"result", b"data", b"1", b"hooks", n, k, v] => {
                let n = std::str::from_utf8(n).ok()?.parse().ok()?;
                // (a name twice in one entry: which one Codex means is not known)
                if o.entry(n).or_default().insert(k.to_vec(), v.to_vec()).is_some() {
                    return None;
                }
            }
            // (a field with fields of its own: one kit does not know, saying something)
            [b"result", b"data", b"1", b"hooks", n, k, ..] => {
                let n = std::str::from_utf8(n).ok()?.parse().ok()?;
                o.entry(n).or_default().insert(k.to_vec(), b"{}".to_vec());
            }
            [b"result", b"data", b"1", ..] => {}
            // (another folder's answer, an error, a layout kit does not know)
            [b"result", ..] | [b"error", ..] => return None,
            _ => {}
        }
    }
    fine.then(|| o.into_values().collect())
}
/// H is W, every field of it: its trust; None: it is not
fn is(h: &BTreeMap<B, B>, w: &Want, file: &[u8], win: bool) -> Option<Row> {
    let raw = |k: &str| h.get(k.as_bytes()).map(|v| v.as_slice());
    let s = |k: &str| raw(k).and_then(text);
    let ev = cat(&[&[w.ev.as_bytes()[0].to_ascii_lowercase()], &w.ev.as_bytes()[1..]]);
    let same = s("eventName")? == ev
        && s("handlerType")? == b"command"
        && s("command")? == w.cmd
        && raw("async")? == b"false"
        && match w.matcher {
            Some(m) => s("matcher")? == m.as_bytes(),
            None => raw("matcher")? == b"null",
        }
        && raw("timeoutSec")? == w.secs.as_bytes()
        && plain(&s("sourcePath")?, win)? == plain(file, win)?
        && s("source")? == if file == FLAGS { &b"sessionFlags"[..] } else { b"user" }
        && raw("pluginId")? == b"null"
        && raw("isManaged")? == b"false";
    if !same {
        return None;
    }
    // its key: FILE:pre_tool_use:0:0
    let key = s("key")?;
    let snake: B = w.ev.bytes().enumerate().flat_map(|(i, c)| if c.is_ascii_uppercase() && i > 0 { vec![b'_', c.to_ascii_lowercase()] } else { vec![c.to_ascii_lowercase()] }).collect();
    let nn = key.strip_prefix(cat(&[&s("sourcePath")?, b":", &snake, b":"]).as_slice())?;
    let n: Vec<&[u8]> = nn.split(|c| *c == b':').collect();
    if n.len() != 2 || n.iter().any(|x| x.is_empty() || !x.iter().all(u8::is_ascii_digit)) {
        return None;
    }
    // (a field a later Codex has, saying something: not what kit knows it wrote)
    const KNOWN: [&str; 14] = ["key", "eventName", "handlerType", "command", "async", "matcher", "timeoutSec", "sourcePath", "source", "pluginId", "isManaged", "displayOrder", "enabled", "currentHash"];
    if h.iter().any(|(k, v)| !KNOWN.iter().any(|x| x.as_bytes() == k.as_slice()) && k != b"trustStatus" && v != b"null") {
        return None;
    }
    let hash = s("currentHash")?;
    let hex = hash.strip_prefix(b"sha256:")?;
    if hex.len() != 64 || !hex.iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)) {
        return None;
    }
    let trust = match s("trustStatus")?.as_slice() {
        b"trusted" => Trust::Yes,
        b"untrusted" => Trust::New,
        b"modified" => Trust::Changed,
        _ => return None,
    };
    let on = match raw("enabled")? {
        b"true" => true,
        b"false" => false,
        _ => return None,
    };
    let k = raw("key")?;
    Some(Row { ev: w.ev, key: k[1..k.len() - 1].to_vec(), hash, trust, on })
}
/// kit's hooks in Codex's answer A (FILE: this account's hooks.json); one not there exactly once is left out
pub(crate) fn rows(a: &[u8], want: &[Want], file: &[u8], win: bool) -> Vec<Row> {
    let Some(hs) = hooks(a) else { return Vec::new() };
    want.iter()
        .filter_map(|w| {
            let mut m = hs.iter().filter_map(|h| is(h, w, file, win));
            m.next().filter(|_| m.next().is_none())
        })
        .collect()
}
/// those kit trusts: not trusted yet, or changed; one turned off stays as it is
pub(crate) fn picks(r: &[Row]) -> Vec<&Row> {
    r.iter().filter(|x| x.on && x.trust != Trust::Yes).collect()
}
/// config/batchWrite's hooks.state: the hash of the very answer that was compared
pub(crate) fn state(p: &[&Row]) -> B {
    p.iter().map(|x| cat(&[b"\"", &x.key, b"\":{\"trusted_hash\":\"", &x.hash, b"\"}"])).collect::<Vec<_>>().join(&b',')
}

/// may kit trust them here? Err: why not (None: not asked for on this account, nothing to say)
pub(crate) fn allowed(conf: &[u8], home: &[u8], lib: &Path, file: &[u8]) -> Result<(), Option<&'static str>> {
    let on = crate::nf::read(bp(&crate::sh::join(conf, b"codex-own-hooks"))).is_ok_and(|d| d.split(|c| *c == b'\n').next().is_some_and(|l| l.trim_ascii() == b"trust"));
    if !on {
        return Err(None);
    }
    let own = crate::sh::join(home, b".codex/hooks.json");
    if plain(file, cfg!(windows)).is_none() || plain(file, cfg!(windows)) != plain(&own, cfg!(windows)) {
        return Err(Some("hooks.json 不在這個帳號的 ~/.codex"));
    }
    let link = |p: &Path| std::fs::symlink_metadata(p).map_or(true, |m| m.file_type().is_symlink());
    if link(&bp(file)) || bp(file).parent().map_or(true, link) {
        return Err(Some("hooks.json 或它的資料夾是連結"));
    }
    installed(home, lib)
}
/// this kit is the one installed for the account (not a work tree's, not a test's), written by it and root only
#[cfg(unix)]
fn installed(home: &[u8], lib: &Path) -> Result<(), Option<&'static str>> {
    extern "C" {
        fn geteuid() -> u32;
    }
    installed_by(unsafe { geteuid() }, home, lib)
}
#[cfg(unix)]
fn installed_by(me: u32, home: &[u8], lib: &Path) -> Result<(), Option<&'static str>> {
    if me == 0 {
        return Err(Some("root 帳號不做"));
    }
    let not = Err(Some("這個 kit 不是正式安裝的那份"));
    let canon = |p: &Path| std::fs::canonicalize(p).ok();
    let home = bp(home);
    let at = home.join(".local/share/agentkit");
    let rs = canon(&at.join("kit-rs"));
    let exe = std::env::current_exe().ok().and_then(|e| canon(&e));
    if rs.is_none() || exe != rs || canon(lib) != canon(&at) || canon(&home.join(".local/bin/kit")) != rs {
        return not;
    }
    let sole = Sole::read(me);
    let up = |p: PathBuf| canon(&p).is_some_and(|p| p.ancestors().all(|x| sole.only_mine(x)));
    if !up(at.join("kit-rs")) || !up(at.join("kit-gone.sh")) || !up(home.join(".local/bin")) {
        return Err(Some("kit 的檔或它上層的資料夾別的帳號也能寫"));
    }
    Ok(())
}
/// who may write a file besides its owner: this account and the groups only it is in
#[cfg(unix)]
struct Sole {
    me: u32,
    groups: Vec<u32>,
}
#[cfg(unix)]
impl Sole {
    fn read(me: u32) -> Sole {
        let f = |p: &str| crate::nf::read(p).unwrap_or_default();
        Sole { me, groups: sole_groups(me, &f("/etc/passwd"), &f("/etc/group")) }
    }
    /// P (a folder above: a sticky one, as /tmp, lets nobody rename another's)
    fn only_mine(&self, p: &Path) -> bool {
        use crate::os::MetadataExt;
        std::fs::symlink_metadata(p).is_ok_and(|m| {
            let (o, md) = (m.uid(), m.mode());
            !m.file_type().is_symlink() && (o == self.me || o == 0) && ((md & 0o002 == 0 && (md & 0o020 == 0 || m.gid() == 0 || self.groups.contains(&m.gid()))) || (m.is_dir() && md & 0o1000 != 0))
        })
    }
}
/// the groups nobody but UID is in (PASSWD, GROUP: /etc's; an account that is not in them, as a Mac's: none)
#[cfg(any(unix, test))]
fn sole_groups(uid: u32, passwd: &[u8], group: &[u8]) -> Vec<u32> {
    let f = |l: &[u8]| -> Vec<String> { String::from_utf8_lossy(l).split(':').map(String::from).collect() };
    let pw: Vec<Vec<String>> = passwd.split(|c| *c == b'\n').map(f).filter(|x| x.len() >= 4).collect();
    let Some(me) = pw.iter().find(|x| x[2] == uid.to_string()).map(|x| x[0].clone()) else { return Vec::new() };
    group
        .split(|c| *c == b'\n')
        .map(f)
        .filter(|g| g.len() >= 4 && g[3].split(',').all(|n| n.is_empty() || n == me) && pw.iter().all(|x| x[3] != g[2] || x[0] == me) && pw.iter().any(|x| x[3] == g[2]))
        .filter_map(|g| g[2].parse().ok())
        .collect()
}
#[cfg(windows)]
fn installed(_: &[u8], lib: &Path) -> Result<(), Option<&'static str>> {
    let Some(at) = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Programs").join("agentkit")) else { return Err(Some("沒有 LOCALAPPDATA")) };
    let (dlib, rs) = (at.join("lib"), at.join("lib").join("kit-rs.exe"));
    let canon = |p: &Path| std::fs::canonicalize(p).ok();
    let exe = std::env::current_exe().ok().and_then(|e| canon(&e));
    if exe.is_none() || exe != canon(&rs) || canon(lib) != canon(&dlib) {
        return Err(Some("這個 kit 不是正式安裝的那份"));
    }
    let ps = [at.join("kit.cmd"), rs, at, dlib];
    if ps.iter().any(|p| std::fs::symlink_metadata(p).map_or(true, |m| m.file_type().is_symlink()) || p.components().any(|c| c == std::path::Component::ParentDir)) {
        return Err(Some("kit 的檔或資料夾是連結"));
    }
    if acl_ok(&acl(&ps), ps.len()) { Ok(()) } else { Err(Some("kit 的檔或資料夾別的帳號也能寫，或讀不到權限")) }
}
/// who may do what to each of PS: "me SID", then for each "path", "own SID" and "ace Allow|Deny FLAGS RIGHTS SID" lines, "end"
#[cfg(windows)]
fn acl(ps: &[PathBuf]) -> B {
    const S: &str = "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'\n$t = [Security.Principal.SecurityIdentifier]\n\"me $([Security.Principal.WindowsIdentity]::GetCurrent().User.Value)\"\nforeach ($p in $env:KIT_ACL_OF.Split('|')) { $a = Get-Acl -LiteralPath $p; 'path'; \"own $($a.GetOwner($t).Value)\"\nforeach ($r in $a.GetAccessRules($true, $true, $t)) { \"ace $($r.AccessControlType) $([int]$r.PropagationFlags) $([int]$r.FileSystemRights) $($r.IdentityReference.Value)\" }; 'end' }\n";
    let u: B = S.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    let list = ps.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("|");
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-EncodedCommand"]).arg(String::from_utf8_lossy(&crate::task_w::meet::b64(&u)).into_owned()).env("KIT_ACL_OF", list).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    c.output().ok().filter(|o| o.status.success()).map(|o| o.stdout).unwrap_or_default()
}
/// acl()'s words for N paths: only this account, SYSTEM and Administrators may own, write, delete or give rights to each
#[cfg(any(windows, test))]
fn acl_ok(a: &[u8], n: usize) -> bool {
    const SYSTEM: &str = "S-1-5-18";
    const ADMINS: &str = "S-1-5-32-544";
    // (write data, append, extended attributes, delete child, attributes, delete, change permissions, take ownership; the
    // generic all and write)
    const WRITE: u32 = 0x2 | 0x4 | 0x10 | 0x40 | 0x100 | 0x1_0000 | 0x4_0000 | 0x8_0000 | 0x1000_0000 | 0x4000_0000;
    let a = String::from_utf8_lossy(a);
    let mut l = a.lines().map(str::trim).filter(|x| !x.is_empty());
    let Some(me) = l.next().and_then(|x| x.strip_prefix("me ")).filter(|x| x.starts_with("S-1-5-21-")) else { return false };
    let fine = |s: &str| [me, SYSTEM, ADMINS].contains(&s);
    let mut seen = 0;
    while let Some(x) = l.next() {
        if x != "path" || !l.next().and_then(|x| x.strip_prefix("own ")).is_some_and(fine) {
            return false;
        }
        loop {
            let Some(x) = l.next() else { return false };
            if x == "end" {
                break;
            }
            let f: Vec<&str> = x.split(' ').collect();
            let ["ace", kind @ ("Allow" | "Deny"), flags, rights, sid] = f[..] else { return false };
            let (Ok(fl), Ok(r)) = (flags.parse::<i32>(), rights.parse::<i32>()) else { return false };
            // (CREATOR OWNER, for what is made in the folder only: whoever makes it, and that takes the right to write)
            if kind == "Allow" && r as u32 & WRITE != 0 && !fine(sid) && !(sid == "S-1-3-0" && fl & 2 != 0) {
                return false;
            }
        }
        seen += 1;
    }
    n > 0 && seen == n
}

#[cfg(test)]
mod t {
    use super::*;
    const F: &str = "/h/.codex/hooks.json";
    fn want() -> Vec<Want> {
        vec![
            Want { ev: "SessionStart", matcher: None, cmd: b"'/h/kit' sync --hook".to_vec(), secs: "10" },
            Want { ev: "PreToolUse", matcher: Some("Bash|apply_patch"), cmd: b"sh '/h/kit-gone.sh' '/h/kit' codex-guard".to_vec(), secs: "10" },
        ]
    }
    /// Codex 0.180.0's own words
    fn guard() -> String {
        format!(r#"{{"key":"{F}:pre_tool_use:0:0","eventName":"preToolUse","handlerType":"command","command":"sh '/h/kit-gone.sh' '/h/kit' codex-guard","async":false,"matcher":"Bash|apply_patch","timeoutSec":10,"statusMessage":null,"additionalContextLimit":null,"sourcePath":"{F}","source":"user","pluginId":null,"environmentId":null,"displayOrder":0,"enabled":true,"isManaged":false,"currentHash":"sha256:{}","trustStatus":"untrusted"}}"#, "a1".repeat(32))
    }
    fn ans(h: &[&str]) -> B {
        format!(r#"{{"id":2,"result":{{"data":[{{"cwd":"/h","hooks":[{}],"warnings":[],"errors":[]}}]}}}}"#, h.join(",")).into_bytes()
    }
    fn n(a: &[u8]) -> usize {
        rows(a, &want(), F.as_bytes(), false).len()
    }
    #[test]
    fn only_kits_own_words() {
        let g = guard();
        let r = rows(&ans(&[&g]), &want(), F.as_bytes(), false);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].ev, r[0].trust, r[0].on), ("PreToolUse", Trust::New, true));
        assert_eq!(String::from_utf8(state(&picks(&r))).unwrap(), format!("\"{F}:pre_tool_use:0:0\":{{\"trusted_hash\":\"sha256:{}\"}}", "a1".repeat(32)));
        // each field another: not kit's
        for (a, b) in [
            ("sh '/h/kit-gone.sh' '/h/kit' codex-guard", "'/tmp/evil' codex-guard"),
            ("\"preToolUse\"", "\"postToolUse\""),
            ("\"handlerType\":\"command\"", "\"handlerType\":\"prompt\""),
            ("\"async\":false", "\"async\":true"),
            ("Bash|apply_patch", "Bash"),
            ("\"timeoutSec\":10", "\"timeoutSec\":100"),
            ("\"sourcePath\":\"/h/", "\"sourcePath\":\"/p/"),
            ("\"source\":\"user\"", "\"source\":\"project\""),
            ("\"pluginId\":null", "\"pluginId\":\"x@y\""),
            ("\"isManaged\":false", "\"isManaged\":true"),
            ("pre_tool_use:0:0", "pre_tool_use:0"),
            ("pre_tool_use:0:0", "session_start:0:0"),
            ("\"statusMessage\":null", "\"statusMessage\":\"x\""),
            ("\"environmentId\":null", "\"env\":{\"A\":\"b\"}"),
            ("sha256:a1", "sha256:zz"),
            ("\"untrusted\"", "\"unknown\""),
            ("\"enabled\":true,", ""),
            ("\"timeoutSec\":10", "\"timeoutSec\":10,\"timeoutSec\":10"),
        ] {
            assert!(g.contains(a), "{a}");
            assert_eq!(n(&ans(&[&g.replacen(a, b, 1)])), 0, "{a} -> {b}");
        }
        // twice: neither; another's beside it does not matter
        assert_eq!(n(&ans(&[&g, &g.replace(":0:0", ":1:0")])), 0);
        assert_eq!(n(&ans(&[&g, &g.replace("/h/kit-gone.sh", "/tmp/evil")])), 1);
        assert_eq!(n(&ans(&[&g, &g.replace("\"user\"", "\"project\"")])), 1);
    }
    #[test]
    fn answers_not_whole() {
        let g = guard();
        let a = String::from_utf8(ans(&[&g])).unwrap();
        for b in [String::new(), "x".into(), a[..a.len() - 9].into(), a.replace("\"errors\":[]", "\"errors\":[{\"message\":\"x\"}]"), a.replace(",\"errors\":[]", ""), a.replace("\"result\":{", "\"error\":{\"code\":1},\"result\":{"), a.replace("]}}", "},{\"cwd\":\"/p\",\"hooks\":[],\"errors\":[]}]}}")] {
            assert_eq!(n(b.as_bytes()), 0, "{b}");
        }
    }
    #[test]
    fn off_and_trusted_left_alone() {
        let g = guard();
        for (x, y) in [("\"enabled\":true", "\"enabled\":false"), ("\"untrusted\"", "\"trusted\"")] {
            let r = rows(&ans(&[&g.replace(x, y)]), &want(), F.as_bytes(), false);
            assert_eq!((r.len(), picks(&r).len()), (1, 0), "{y}");
        }
        let r = rows(&ans(&[&g.replace("\"untrusted\"", "\"modified\"")]), &want(), F.as_bytes(), false);
        assert_eq!(picks(&r)[0].trust, Trust::Changed);
    }
    #[test]
    fn windows_paths() {
        assert_eq!(plain(br"C:\Users\B\.codex\hooks.json", true), plain(b"c:/users/b/.codex/hooks.json", true));
        for x in [&br"C:\Users\..\x"[..], b".codex/hooks.json", br"\\?\C:\x", b"C:x"] {
            assert_eq!(plain(x, true), None);
        }
        assert_eq!(plain(b"/h/../x", false), None);
        // (its command's \ compared as text)
        assert_eq!(text(br#""C:\\a \"b\" \u0041""#).unwrap(), br#"C:\a "b" A"#);
        assert_eq!(text(br#""\ud83d""#), None);
    }
    #[test]
    fn groups_of_one() {
        let pw = b"root:x:0:0::/:/bin/sh\nj:x:1000:1000::/h:/bin/sh\nk:x:1001:1002::/k:/bin/sh\nl:x:1003:1005::/l:/bin/sh\n";
        let gr = b"root:x:0:\nj:x:1000:\ndev:x:1001:j,k\nk:x:1002:j\nj2:x:1004:j\n";
        assert_eq!(sole_groups(1000, pw, gr), vec![1000]);
        assert_eq!(sole_groups(1000, pw, b"j:x:1000:k\n"), Vec::<u32>::new());
        assert_eq!(sole_groups(1000, b"j:x:1000:1000:::\nk:x:1001:1000:::\n", b"j:x:1000:\n"), Vec::<u32>::new());
        assert_eq!(sole_groups(501, pw, gr), Vec::<u32>::new());
    }
    #[cfg(unix)]
    #[test]
    fn root_never() {
        assert_eq!(installed_by(0, b"/h", Path::new("/h")), Err(Some("root 帳號不做")));
        assert_eq!(installed_by(1000, b"/h", Path::new("/h")), Err(Some("這個 kit 不是正式安裝的那份")));
    }
    #[test]
    fn windows_rights() {
        let me = "S-1-5-21-1-2-3-1001";
        let a = |own: &str, more: &str| format!("me {me}\r\npath\r\nown {own}\r\nace Allow 0 2032127 S-1-5-18\r\nace Allow 0 2032127 S-1-5-32-544\r\nace Allow 0 2032127 {me}\r\n{more}end\r\n").into_bytes();
        assert!(acl_ok(&a(me, ""), 1));
        assert!(acl_ok(&a("S-1-5-32-544", "ace Allow 0 1179817 S-1-5-32-545\r\n"), 1)); // (Users: read and run)
        assert!(acl_ok(&a(me, "ace Allow 2 268435456 S-1-3-0\r\nace Deny 0 2 S-1-1-0\r\n"), 1));
        assert!(!acl_ok(&a(me, "ace Allow 0 1245631 S-1-5-32-545\r\n"), 1)); // (modify)
        assert!(!acl_ok(&a(me, "ace Allow 0 262144 S-1-5-21-1-2-3-1002\r\n"), 1)); // (change its rights)
        assert!(!acl_ok(&a(me, "ace Allow 0 -536805376 S-1-1-0\r\n"), 1)); // (generic, its top bit set)
        assert!(!acl_ok(&a("S-1-5-21-1-2-3-1002", ""), 1));
        assert!(!acl_ok(&a(me, "ace Allow x 2 S\r\n"), 1));
        assert!(!acl_ok(&a(me, ""), 2)); // (one not answered)
        assert!(!acl_ok(b"", 1));
        assert!(!acl_ok(b"me S-1-5-18\npath\nown S-1-5-18\nend\n", 1)); // (SYSTEM itself: not done)
    }
}
