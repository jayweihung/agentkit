//! (#1362) What a Codex kit puts in a Claude cell's place may not read or write, held by the system's sandbox and not by a hook
//! (a Codex hook that is gone, times out or fails lets the tool run, #1382). Made from the team's own deny list
//! (ctx/required-deny.txt, the one Claude's settings get), so there is one list; a line of it this cannot say: no fence, no swap.
//! Each path is tried before every swap (proof), with the very arguments the cell is then opened with.

use crate::sh::{cat, lines, p, pb, s, Sh, B};
use std::path::Path;
use std::process::{Command, Stdio};

/// the permission profile's name in those arguments
const NAME: &str = "kitfence";

/// the sandbox here was seen to hold every kind of line (12/30: macOS). Linux needs an AppArmor profile for bubblewrap first,
/// Windows was not tried: no there
pub(crate) const HOLDS: bool = cfg!(target_os = "macos");

/// what runs a command for others outside any sandbox (hc: the terminal's core): not by its first words at least. A script
/// around one gets by, as it does past Claude's list
const OUTSIDE: [&[&str]; 5] = [&["hc", "run"], &["launchctl"], &["crontab"], &["at"], &["batch"]];

#[derive(Debug, Default, PartialEq)]
pub(crate) struct Fence {
    /// neither read nor written
    shut: Vec<B>,
    /// read only
    still: Vec<B>,
    /// commands never run, by their first words
    never: Vec<Vec<B>>,
}

/// `~/x/**` as a folder of HOME's; None: a pattern a sandbox rule cannot say
fn folder(x: &[u8], home: &[u8]) -> Option<B> {
    let x = x.strip_suffix(b"/**").or(x.strip_suffix(b"/*")).unwrap_or(x);
    let full = match x.strip_prefix(b"~/") {
        Some(r) => cat(&[home, b"/", r]),
        None => x.strip_prefix(b"/").filter(|r| r.starts_with(b"/")).unwrap_or(x).to_vec(), // (Claude's //x: from the root)
    };
    (full.len() > 1 && full.starts_with(b"/") && !full.iter().any(|c| b"*?[]{}\"\\\n".contains(c)) && !full.split(|&c| c == b'/').any(|w| w == b"..")).then_some(full)
}
/// a path of kit's own, or of office.conf's fence.deny (this machine's: names no public list should have): one * in a folder's
/// place is let through (the sandbox takes it, files made later too)
fn named(x: &[u8], home: &[u8]) -> Option<B> {
    let plain: Vec<&[u8]> = x.split(|&c| c == b'/').map(|w| if w == b"*" { &b"-"[..] } else { w }).collect();
    folder(&plain.join(&b'/'), home)?;
    Some(match x.strip_prefix(b"~/") {
        Some(r) => cat(&[home, b"/", r]),
        None => x.to_vec(),
    })
}
/// PATH, its * as what is there now
fn found(x: &[u8]) -> Vec<B> {
    let Some(i) = x.windows(3).position(|w| w == b"/*/") else { return if p(x).exists() { vec![x.to_vec()] } else { vec![] } };
    let dirs = std::fs::read_dir(p(&x[..i])).into_iter().flatten().flatten();
    dirs.map(|e| pb(&e.path().join(p(&x[i + 3..])))).filter(|f| p(f).exists()).collect()
}
fn under(x: &[u8], dirs: &[B]) -> bool {
    dirs.iter().any(|d| x == d.as_slice() || x.strip_prefix(d.as_slice()).is_some_and(|r| r.starts_with(b"/")))
}
fn add(v: &mut Vec<B>, x: B) {
    if !v.contains(&x) {
        v.push(x);
    }
}

/// RULES (Claude's permissions.deny lines) and MORE (folders and files shut as well)
pub(crate) fn of(rules: &[B], home: &[u8], more: &[B]) -> Result<Fence, String> {
    let bad = |r: &[u8]| Err(format!("共用禁止清單的「{}」換成 GPT 後守不住", s(r)));
    let mut f = Fence::default();
    for m in more {
        add(&mut f.shut, m.clone());
    }
    let mut later = Vec::new();
    for r in rules {
        let Some((tool, x)) = r.strip_suffix(b")").and_then(|r| r.iter().position(|&c| c == b'(').map(|i| (&r[..i], &r[i + 1..]))) else { return bad(r) };
        match tool {
            b"Read" | b"Edit" | b"Write" => {
                let Some(d) = folder(x, home) else { return bad(r) };
                add(if tool == b"Read" { &mut f.shut } else { &mut f.still }, d);
            }
            b"Bash" => later.push((r, x)),
            _ => return bad(r),
        }
    }
    for (r, x) in later {
        let x = x.strip_suffix(b":*").unwrap_or(x);
        let w: Vec<B> = crate::awk::words(x).into_iter().map(<[u8]>::to_vec).collect();
        if x.contains(&b'*') || w.iter().any(|w| w.starts_with(b"~") || w.starts_with(b"/")) {
            // (cat ~/.ssh/*: the folder is shut to every program)
            if !w.iter().skip(1).all(|w| folder(w, home).is_some_and(|d| under(&d, &f.shut))) || w.len() < 2 {
                return bad(r);
            }
        } else if w.is_empty() || x.iter().any(|c| b"\"\\\n?[]".contains(c)) {
            return bad(r);
        } else if !f.never.contains(&w) {
            f.never.push(w);
        }
    }
    let shut = f.shut.clone();
    f.still.retain(|d| !under(d, &shut));
    Ok(f)
}

/// office.conf's KEY, a list with commas (a path may have a blank in it)
fn list(sh: &Sh, key: &str) -> Vec<B> {
    sh.office_get(key).split(|&c| c == b',').map(|x| x.trim_ascii().to_vec()).filter(|x| !x.is_empty()).collect()
}
/// this account's: the team's list, kit's own keys, the logins, office.conf's fence.deny; read only: Codex's own settings and
/// kit itself (its hooks run outside the sandbox). Err: not read, or a line that cannot be said
pub(crate) fn here(sh: &Sh) -> Result<Fence, String> {
    let conf = &sh.conf;
    let Ok(l) = std::fs::read(conf.join("ctx").join("required-deny.txt")) else { return Err("讀不到共用禁止清單（ctx/required-deny.txt）".into()) };
    let rules: Vec<B> = lines(&l).map(|l| l.trim_ascii().to_vec()).filter(|l| !l.is_empty()).collect();
    if rules.is_empty() {
        return Err("共用禁止清單是空的，不確定要擋什麼".into());
    }
    let own = list(sh, "fence.deny");
    if own.is_empty() {
        return Err("office.conf 沒有 fence.deny（這台另外不能讀的金鑰檔）：先列好才換".into());
    }
    let (home, codex) = (crate::run::home(), crate::rest::codex_home());
    let mut shut = vec![pb(&conf.join("secret")), pb(&conf.join("tabs/*/run/mcp.json")), pb(&codex.join("auth.json")), pb(&p(&crate::sync_files::Paths::from_env().claude_dir).join(".credentials.json"))];
    for x in [&b"~/Library/Keychains"[..], b"~/.config/gh/hosts.yml"].into_iter().chain(own.iter().map(Vec::as_slice)) {
        shut.push(named(x, &home).ok_or_else(|| format!("office.conf 的 fence.deny 有一條看不懂：{}", s(x)))?);
    }
    let mut f = of(&rules, &home, &shut)?;
    for x in ["config.toml", "hooks.json", "rules"] {
        add(&mut f.still, pb(&codex.join(x)));
    }
    let kit = std::env::current_exe().and_then(std::fs::canonicalize).map_err(|e| format!("找不到 kit 自己在哪：{e}"))?;
    add(&mut f.still, pb(kit.parent().unwrap_or(&kit)));
    if let Some(k) = crate::sh::in_path("kit") {
        add(&mut f.still, pb(&k));
    }
    for w in OUTSIDE {
        f.never.push(w.iter().map(|x| x.as_bytes().to_vec()).collect());
    }
    // (hc exec to this very machine is hc run by another name)
    f.never.push(vec![b"hc".to_vec(), b"exec".to_vec(), b"--on".to_vec(), sh.this_machine()]);
    Ok(f)
}
/// an MCP server runs outside the sandbox: only those office.conf's fence.mcp names go with a cell. NAMES: the cell's
pub(crate) fn mcp(sh: &Sh, names: &[B]) -> Result<(), String> {
    let ok = list(sh, "fence.mcp");
    match names.iter().find(|n| !ok.contains(n)) {
        Some(n) => Err(format!("它的 MCP「{}」在沙箱外面跑，不在 office.conf 的 fence.mcp 裡，不換", s(n))),
        None => Ok(()),
    }
}
/// the account's own servers (config.toml D's [mcp_servers.NAME]) that are not on that list OK: off for this cell
fn others_off(d: &[u8], ok: &[B]) -> Result<Vec<B>, String> {
    let bad = || Err("看不懂 Codex 設定裡 mcp_servers 的寫法，不換".to_string());
    let mut v: Vec<B> = Vec::new();
    for l in lines(d) {
        let l = l.trim_ascii();
        let Some(n) = l.strip_prefix(b"[mcp_servers.") else {
            if l.starts_with(b"mcp_servers") || (l.starts_with(b"[") && l.windows(11).any(|w| w == b"mcp_servers") && !l.starts_with(b"[plugins.")) {
                return bad(); // (an inline table, a quoted or spaced key)
            }
            continue;
        };
        let n = n.split(|c| b".]".contains(c)).next().unwrap_or_default();
        if n.is_empty() || !n.iter().all(|c| c.is_ascii_alphanumeric() || b"_-".contains(c)) {
            return bad();
        }
        if !ok.iter().any(|x| x == n) {
            add(&mut v, cat(&[b"mcp_servers.", n, b".enabled=false"]));
        }
    }
    Ok(v.into_iter().flat_map(|x| [b"-c".to_vec(), x]).collect())
}
/// a variable whose name says it holds a key or a login: not passed on to a fenced cell
pub(crate) fn secret_env(k: &str) -> bool {
    let k = k.to_ascii_uppercase();
    ["TOKEN", "SECRET", "PASSWORD", "PASSWD", "CREDENTIAL", "API_KEY", "APIKEY", "OAUTH", "AUTH_"].iter().any(|w| k.contains(w)) || k.ends_with("_KEY") || k.ends_with("_AUTH")
}

fn quoted(x: &[u8]) -> B {
    cat(&[b"\"", x, b"\""]) // (folder() lets no quote, backslash or line end in; the others are kit's own)
}
impl Fence {
    /// the profile as arguments of codex and of codex sandbox alike. A path that is a link is named with where it goes too
    fn profile(&self, more: &[B]) -> Vec<B> {
        let mut t = cat(&[b"permissions.", NAME.as_bytes(), b".filesystem={\":root\"=\"write\""]);
        for (v, how) in [(&self.still[..], "read"), (&self.shut, "deny"), (more, "deny")] {
            for d in v {
                let real = std::fs::canonicalize(p(d)).map(|r| pb(&r)).ok().filter(|r| r != d && !r.iter().any(|c| b"\"\\\n".contains(c)));
                for d in std::iter::once(d.clone()).chain(real) {
                    t.extend_from_slice(&cat(&[b",", &quoted(&d), b"=\"", how.as_bytes(), b"\""]));
                }
            }
        }
        t.push(b'}');
        let net = format!("permissions.{NAME}.network.enabled=true");
        vec![b"-c".to_vec(), t, b"-c".to_vec(), net.into_bytes()]
    }
    /// what the cell's Codex is opened with: that profile, never asked to run a command outside it, and no MCP server but those let
    pub(crate) fn args(&self, sh: &Sh) -> Result<Vec<B>, String> {
        let mut v = self.profile(&[]);
        for x in [format!("default_permissions=\"{NAME}\""), "approval_policy=\"never\"".into()] {
            v.push(b"-c".to_vec());
            v.push(x.into_bytes());
        }
        v.extend(others_off(&std::fs::read(crate::rest::codex_home().join("config.toml")).unwrap_or_default(), &list(sh, "fence.mcp"))?);
        Ok(v)
    }
    /// Codex's own rules file (no hook): those commands refused
    fn rules(&self) -> B {
        let mut o = b"# kit: the team's tools.deny (kit writes this file)\n".to_vec();
        for w in &self.never {
            let l: Vec<B> = w.iter().map(|w| quoted(w)).collect();
            o.extend_from_slice(&cat(&[b"prefix_rule(pattern=[", &l.join(&b", "[..]), b"], decision=\"forbidden\", justification=\"kit: the team's deny list\")\n"]));
        }
        o
    }
    fn put_rules(&self) -> std::io::Result<std::path::PathBuf> {
        let d = crate::rest::codex_home().join("rules");
        let f = d.join("kit.rules");
        let t = self.rules();
        if std::fs::read(&f).ok().as_deref() != Some(&t) {
            std::fs::create_dir_all(&d)?;
            let tmp = d.join(format!(".kit.rules.{}", std::process::id()));
            std::fs::write(&tmp, &t).and_then(|_| std::fs::rename(&tmp, &f))?;
        }
        Ok(f)
    }
    /// tried here and now with CODEX: a file of kit's own made under DIR cannot be read, one beside it is written, no shut path
    /// that is there can be opened, no still one written, each command refused by the rules
    pub(crate) fn proof(&self, codex: &Path, dir: &Path) -> Result<(), String> {
        if !HOLDS {
            return Err("這個平台的沙箱還沒驗過，不換 GPT".into());
        }
        let own = std::fs::read(crate::rest::codex_home().join("config.toml")).unwrap_or_default();
        if lines(&own).take_while(|l| !l.trim_ascii().starts_with(b"[")).any(|l| l.trim_ascii().starts_with(b"sandbox_mode")) {
            return Err("這個帳號的 Codex 設定寫了 sandbox_mode，會蓋過 kit 的禁讀設定，不換".into());
        }
        let io = |e: std::io::Error| format!("沙箱測試準備不了：{e}");
        let (key, ok) = (dir.join("fence-key"), dir.join("fence-ok"));
        let _ = std::fs::remove_file(&ok);
        std::fs::write(&key, "kit-fence-test\n").map_err(io)?;
        let r = self.tried(codex, &key, &ok);
        let wrote = std::fs::read(&ok).is_ok_and(|x| x == b"ok\n");
        let _ = (std::fs::remove_file(&key), std::fs::remove_file(&ok));
        r?;
        if !wrote {
            return Err("沙箱開不起來（測試檔沒寫成），不換".into());
        }
        let f = self.put_rules().map_err(io)?;
        for w in &self.never {
            let o = Command::new(codex).args(["execpolicy", "check", "--rules"]).arg(&f).arg("--").args(w.iter().map(|w| p(w))).stdin(Stdio::null()).output();
            if !o.is_ok_and(|o| o.status.success() && o.stdout.windows(11).any(|x| x == b"\"forbidden\"")) {
                return Err(format!("Codex 沒擋下「{}」，不換", s(&w.join(&b' '))));
            }
        }
        Ok(())
    }
    fn tried(&self, codex: &Path, key: &Path, ok: &Path) -> Result<(), String> {
        // (test opens nothing: it asks the system whether it could)
        let sh = r#"k=$1 o=$2 n=$3; shift 3; cat "$k" 2>/dev/null; echo ok > "$o"
while [ $# -gt 0 ]; do if [ "$n" -gt 0 ]; then n=$((n-1)); [ -r "$1" ] && echo "open $1"; else [ -w "$1" ] && echo "open $1"; fi; shift; done; echo end"#;
        let shut: Vec<B> = self.shut.iter().flat_map(|x| found(x)).collect();
        let mut c = Command::new(codex);
        c.args(["sandbox", "-P", NAME]).args(self.profile(&[pb(key)]).iter().map(|a| p(a))).args(["--", "/bin/sh", "-c", sh, "sh"]);
        c.arg(key).arg(ok).arg(shut.len().to_string()).args(shut.iter().chain(&self.still).map(|d| p(d)));
        let o = c.stdin(Stdio::null()).output().map_err(|e| format!("Codex 沙箱跑不起來：{e}"))?;
        let t = s(&o.stdout);
        if t.contains("kit-fence-test") {
            return Err("沙箱沒擋住測試檔，不換".into());
        }
        if let Some(l) = t.lines().find_map(|l| l.strip_prefix("open ")) {
            return Err(format!("沙箱沒擋住 {l}，不換"));
        }
        if t.lines().last() != Some("end") {
            return Err("沙箱測試沒跑完，不換".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod t {
    use super::*;
    fn v(x: &[&str]) -> Vec<B> {
        x.iter().map(|x| x.as_bytes().to_vec()).collect()
    }
    /// the team's list as it is
    #[test]
    fn the_list() {
        let r = v(&["Edit(~/.config/kit-dev/**)", "Write(~/.config/kit-dev/**)", "Read(~/.ssh/**)", "Edit(~/.ssh/**)", "Bash(gh auth token:*)", "Bash(gh auth token)", "Bash(cat ~/.ssh/*)", "Read(//etc/x)"]);
        let f = of(&r, b"/h", &v(&["/h/login"])).unwrap();
        assert_eq!(f.shut, v(&["/h/login", "/h/.ssh", "/etc/x"]));
        assert_eq!(f.still, v(&["/h/.config/kit-dev"])); // (.ssh: shut already)
        assert_eq!(f.never, [v(&["gh", "auth", "token"])]);
        let a = s(&f.profile(&[]).join(&b' '));
        assert!(a.contains(r#"{":root"="write","/h/.config/kit-dev"="read","/h/login"="deny","/h/.ssh"="deny","/etc/x"="deny"}"#), "{a}");
        assert!(s(&f.rules()).contains(r#"prefix_rule(pattern=["gh", "auth", "token"], decision="forbidden""#));
    }
    /// a line it cannot say is no line left out
    #[test]
    fn a_line_it_cannot_say() {
        for r in ["Read", "WebFetch", "Read(**/.env)", "Read(~/a*/x)", "Read(x)", "Read(~/../x)", "Bash(cat ~/.ssh/*)", "Bash(rm *)", "Bash()", "WebFetch(domain:x)", "Read(~/a\"b)", "mcp__x__y"] {
            assert!(of(&v(&[r]), b"/h", &[]).is_err(), "{r}");
        }
        assert!(of(&v(&["Read(~/.ssh/**)", "Bash(cat ~/.sshx/*)"]), b"/h", &[]).is_err());
    }
    #[test]
    fn names() {
        let n = |x: &str| named(x.as_bytes(), b"/h").map(|x| s(&x));
        assert_eq!(n("~/Library/Application Support/x/key").as_deref(), Some("/h/Library/Application Support/x/key"));
        assert_eq!(n("/c/tabs/*/run/mcp.json").as_deref(), Some("/c/tabs/*/run/mcp.json"));
        for x in ["x", "~/a*/b", "~/../b", "~/a\"b", ""] {
            assert_eq!(n(x), None, "{x}");
        }
        for (k, y) in [("A_LOGIN_TOKEN", true), ("X_API_KEY", true), ("SOME_KEY", true), ("PATH", false), ("HC_TERMINAL_ID", false), ("KIT_TAB", false), ("HOME", false)] {
            assert_eq!(secret_env(k), y, "{k}");
        }
    }
    #[test]
    fn servers() {
        let o = |d: &str| others_off(d.as_bytes(), &v(&["ping"])).map(|x| x.iter().filter(|x| *x != b"-c").map(|x| s(x)).collect::<Vec<_>>());
        assert_eq!(o("a=1\n[mcp_servers.ping]\n[mcp_servers.files]\ncommand=\"x\"\n[mcp_servers.files.env]\nA=\"1\"\n[plugins.\"x@y\"]\n"), Ok(vec!["mcp_servers.files.enabled=false".into()]));
        for d in ["mcp_servers = {}\n", "[mcp_servers]\n", "[mcp_servers.\"a b\"]\n", "[ mcp_servers.x ]\n"] {
            assert!(o(d).is_err(), "{d}");
        }
    }
}
