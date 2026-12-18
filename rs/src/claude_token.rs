//! (#601) kit claude-token: Claude's one-year login tokens (claude setup-token), one a slot (1-3: jay's three accounts), so a
//! machine logs in once and not each cell. Nothing kept or sent before jay signed key-claude-token-<slot> (kit asks it). Kept in secret/claude-oauth-<slot> (folder 700, file 600, written to a temporary
//! file and renamed), sent over ssh on stdin to the machines that open Claude cells (office.conf claude_token.send=, the ssh
//! aliases; default home; "-": none). kit open gives the slot in use (claude-token/current, a number only) to Claude as
//! CLAUDE_CODE_OAUTH_TOKEN in its environment alone (never argv, run/, tab.tsv, relaunch.tsv, a log; root's cells none). The
//! patrol moves to the next slot when a cell on the one in use shows Claude's usage limit, and the tabs on it are restarted
//! (relaunch.tsv: the same conversation when its account is known the same, else a new one); it asks for a new one 80 days after setup. A token is never printed: its sha256's
//! first 8 hex alone. kit itself drops the variable at its start (main.rs), so nothing kit runs (hc, ssh, git) carries it.
use crate::sh::{cat, p, put, Sh, B};
use std::path::{Path, PathBuf};

pub const ENV: &str = "CLAUDE_CODE_OAUTH_TOKEN";
const SLOTS: [u32; 3] = [1, 2, 3];
/// days after which the patrol asks for a new one (a 90-day change, t10v ⑥)
pub(crate) const OLD_DAYS: i64 = 80;
/// a slot found at its limit is not moved to again for this long (Claude's 5-hour window)
const FULL_FOR: i64 = 5 * 3600;
const USE: &str = "用法：kit claude-token setup [--slot 1|2|3] | status | next | revoke --slot N|--all";

fn file(conf: &Path, n: u32) -> PathBuf {
    conf.join("secret").join(format!("claude-oauth-{n}"))
}
fn st_get(conf: &Path, k: &str) -> Option<i64> {
    std::fs::read_to_string(conf.join("claude-token").join(k)).ok()?.trim().parse().ok()
}
fn st_set(conf: &Path, k: &str, v: i64) {
    let d = conf.join("claude-token");
    let _ = std::fs::create_dir_all(&d).and_then(|_| std::fs::write(d.join(k), format!("{v}\n")));
}
fn st_rm(conf: &Path, k: &str) {
    let _ = std::fs::remove_file(conf.join("claude-token").join(k));
}

/// the shape of a setup-token token: sk-ant-oat…, letters, digits, - and _ (its length a sane one)
pub(crate) fn valid(t: &[u8]) -> bool {
    t.starts_with(b"sk-ant-oat") && (50..=400).contains(&t.len()) && t.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}
/// what is said of a token: its sha256's first 8 hex
pub(crate) fn sha8(t: &[u8]) -> String {
    crate::sha::sha256(t)[..4].iter().map(|b| format!("{b:02x}")).collect()
}
/// a path of a source or a collected repo that is a token's (a secret/ at its top, a claude-oauth* anywhere): never sent or copied
pub(crate) fn secret_path(rel: &[u8]) -> bool {
    rel.starts_with(b"secret/") || rel.split(|&c| c == b'/' || c == b'\\').any(|x| x.starts_with(b"claude-oauth"))
}
fn read(conf: &Path, n: u32) -> Option<B> {
    let t = std::fs::read(file(conf, n)).ok()?;
    let t = t.trim_ascii();
    valid(t).then(|| t.to_vec())
}
fn have(conf: &Path) -> Vec<u32> {
    SLOTS.into_iter().filter(|&n| file(conf, n).is_file()).collect()
}
/// the slot in use: claude-token/current when its file is here, else the first one here
pub(crate) fn current(conf: &Path) -> Option<u32> {
    let h = have(conf);
    st_get(conf, "current").map(|v| v as u32).filter(|c| h.contains(c)).or(h.first().copied())
}
/// the next slot after CUR (round) that is HAVE and not FULL
fn pick_next(have: &[u32], cur: Option<u32>, full: impl Fn(u32) -> bool) -> Option<u32> {
    let s = cur.unwrap_or(0);
    (1..=3).map(|i| (s + i - 1) % 3 + 1).find(|&n| Some(n) != cur && have.contains(&n) && !full(n))
}

#[cfg(unix)]
extern "C" {
    fn geteuid() -> u32;
}
/// the slot and token kit open gives this time: the tab's own account when its file is here, else the one in use; root: none
fn pick(conf: &Path, tab: Option<(&Sh, &[u8])>) -> Option<(u32, B)> {
    #[cfg(unix)]
    let root = unsafe { geteuid() } == 0;
    #[cfg(not(unix))]
    let root = false;
    let own = tab.and_then(|(sh, id)| fixed(sh, id)).filter(|&n| file(conf, n).is_file());
    if root {
        return None;
    }
    own.or_else(|| current(conf)).and_then(|n| Some((n, read(conf, n)?)))
}
/// kit open's Claude (C): the slot picked put in its environment, the tab (sh, id) noted with its number (oauth, the patrol's);
/// none here, or root: none, and none noted
pub(crate) fn give(c: &mut std::process::Command, conf: &Path, tab: Option<(&Sh, &[u8])>) {
    // (review) a tab's own account that cannot be read: said, not a silent /login
    if let Some((sh, id)) = tab {
        if let Some(n) = fixed(sh, id).filter(|&n| read(conf, n).is_none()) {
            put(true, format!("kit：這格指定用第 {n} 份 Claude 登入，但讀不到（沒有檔或格式不對），這次照全辦公室在用的那份；kit claude-token setup --slot {n} 重設，或 kit tab claude <格> --account auto\n").as_bytes());
        }
    }
    let got = pick(conf, tab);
    c.env_remove(ENV);
    if let Some((_, t)) = &got {
        c.env(ENV, p(t));
    }
    if let Some((sh, id)) = tab {
        sh.tab_set(id, b"oauth", got.map(|g| g.0.to_string()).unwrap_or_default().as_bytes());
    }
}

/// (#601 review) which login a conversation was opened with, kept beside it in claude-token/sessions ("<id>\t<label>"): "0" the
/// /login (no token), else "<slot>@<its setup time>" (a slot set up again may be another account). Never the token or its sha
fn label(conf: &Path, n: Option<u32>) -> String {
    n.map_or("0".into(), |n| format!("{n}@{}", st_get(conf, &format!("made-{n}")).unwrap_or(0)))
}
/// the label of the login kit open gives TAB this time
pub(crate) fn label_now(conf: &Path, tab: Option<(&Sh, &[u8])>) -> String {
    label(conf, pick(conf, tab).map(|g| g.0))
}
fn sessions(conf: &Path) -> B {
    std::fs::read(conf.join("claude-token").join("sessions")).unwrap_or_default()
}
/// the label conversation SID was opened with; none kept (before #601, or not opened by kit): "0", the /login
pub(crate) fn session_label(conf: &Path, sid: &[u8]) -> String {
    let s = sessions(conf);
    let l = crate::sh::lines(&s).filter_map(|r| r.strip_prefix(sid)?.strip_prefix(b"\t")).last();
    l.map_or("0".into(), |l| String::from_utf8_lossy(l).into_owned())
}
/// the conversations opened with LABEL, newest first
pub(crate) fn sessions_of(conf: &Path, label: &str) -> Vec<B> {
    let s = sessions(conf);
    let mut v: Vec<B> = crate::sh::lines(&s).filter_map(|r| r.strip_suffix(label.as_bytes())?.strip_suffix(b"\t").map(<[u8]>::to_vec)).collect();
    v.reverse();
    v
}
/// Claude's SessionStart in a tab: conversation SID now runs on the tab's login (tab.tsv oauth, the slot give noted)
pub(crate) fn note_session(conf: &Path, sid: &[u8], oauth: &[u8]) {
    let n = std::str::from_utf8(oauth).ok().and_then(|s| s.parse().ok());
    let row = cat(&[sid, b"\t", label(conf, n).as_bytes()]);
    let s = sessions(conf);
    let mut rows: Vec<&[u8]> = crate::sh::lines(&s).filter(|r| !r.is_empty() && r.split(|&c| c == b'\t').next() != Some(sid)).collect();
    if rows.len() >= 500 {
        rows.drain(..rows.len() - 499);
    }
    rows.push(&row);
    let d = conf.join("claude-token");
    let t = d.join(".sessions.tmp");
    let mut out = rows.join(&b'\n');
    out.push(b'\n');
    let _ = std::fs::create_dir_all(&d).and_then(|_| std::fs::write(&t, out)).and_then(|_| std::fs::rename(&t, d.join("sessions")));
}

/// the remote shell's words keeping stdin as secret/F there: umask 077, secret/ 700 and not a link, a temporary file renamed
#[cfg_attr(not(unix), allow(dead_code))]
fn put_cmd(f: &str) -> String {
    format!("umask 077; d={RDIR}; [ ! -L \"$d\" ] || {{ echo \"$d 是連結，不寫\" >&2; exit 1; }}; mkdir -p \"$d\" && chmod 700 \"$d\" && cat > \"$d/.{f}.tmp\" && mv -f \"$d/.{f}.tmp\" \"$d/{f}\"")
}
/// (t10v ⑦) the question jay signs before slot N is kept or sent, and the answer that lets it
#[cfg_attr(not(unix), allow(dead_code))]
fn sign_id(n: u32) -> String {
    format!("key-claude-token-{n}")
}
#[cfg_attr(not(unix), allow(dead_code))]
const SIGN_OK: &str = "同意";
/// a row of decisions.log LOG answering ID with 同意 after SINCE (the slot's last revoke), its signature one VERIFY finds good
/// (the message kit pending answer --sig checks: herdr-decision-v1, id, card, question, answer, time, host)
#[cfg_attr(not(unix), allow(dead_code))]
fn approved_in(log: &[u8], id: &[u8], since: i64, verify: &mut dyn FnMut(&[u8], &[u8]) -> bool) -> bool {
    crate::sh::lines(log).any(|l| {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let g = |i: usize| f.get(i).copied().unwrap_or(b"");
        let at = std::str::from_utf8(g(0)).ok().and_then(|x| x.parse::<i64>().ok());
        g(1) == id && g(3) == SIGN_OK.as_bytes() && !g(8).is_empty() && at.is_some_and(|a| a > since)
            && verify(&cat(&[b"herdr-decision-v1\n", id, b"\n", g(7), b"\n", g(2), b"\n", g(3), b"\n", g(0), b"\n", g(4)]), g(8))
    })
}

/// the ssh aliases a token goes to (office.conf claude_token.send=, "," or blank between; default home; "-": none); never this
/// machine, never a name ssh would read as an option
fn machines(sh: &Sh) -> Vec<B> {
    let v = sh.office_get("claude_token.send");
    let v = if v.is_empty() { b"home".to_vec() } else { v };
    let me = sh.this_machine();
    let ok = |x: &[u8]| !x.is_empty() && x[0] != b'-' && x.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    v.split(|&c| c == b',' || c == b' ').filter(|x| ok(x) && *x != me.as_slice()).map(<[u8]>::to_vec).collect()
}
/// ssh ALIAS CMD with IN on its stdin (the token's variable never with it): ok, or its first line of error
#[cfg(unix)]
fn ssh(alias: &[u8], cmd: &str, input: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut c = Command::new("ssh");
    c.args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=15"]).arg(p(alias)).arg(cmd).env_remove(ENV);
    let mut ch = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    if let Some(mut i) = ch.stdin.take() {
        let _ = i.write_all(input);
    }
    let o = ch.wait_with_output().map_err(|e| e.to_string())?;
    if o.status.success() {
        return Ok(());
    }
    let e = String::from_utf8_lossy(&o.stderr);
    Err(e.lines().next().unwrap_or("").chars().take(160).collect::<String>() + &format!("（ssh 結束碼 {}）", o.status.code().unwrap_or(-1)))
}
const RDIR: &str = "\"$HOME/.config/agentkit/secret\"";

#[cfg_attr(not(unix), allow(dead_code))]
/// secret/claude-oauth-N := T: the folder 700 (not a link), the file 600 through a temporary one renamed
fn store(conf: &Path, n: u32, t: &[u8]) -> std::io::Result<()> {
    let d = conf.join("secret");
    if std::fs::symlink_metadata(&d).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(std::io::Error::other(format!("{} 是連結，kit 不寫進去", d.display())));
    }
    std::fs::create_dir_all(&d)?;
    let tmp = d.join(format!(".claude-oauth-{n}.{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700))?;
        o.mode(0o600);
    }
    let r = o.open(&tmp).and_then(|mut f| std::io::Write::write_all(&mut f, &cat(&[t, b"\n"]))).and_then(|_| std::fs::rename(&tmp, file(conf, n)));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// kit claude-token ARGS: its exit code
pub fn main(a: &[B]) -> i32 {
    let k = crate::Kit::from_env();
    let sh = Sh::new(k.conf.clone());
    let say = |m: &str| put(false, format!("{m}\n").as_bytes());
    let die = |m: &str| {
        put(true, format!("kit: {m}\n").as_bytes());
        1
    };
    let a: Vec<&[u8]> = a.iter().map(|x| x.as_slice()).collect();
    let slot = |a: &[&[u8]]| -> Result<Option<u32>, i32> {
        match a {
            [] => Ok(None),
            [b"--slot", n] => match *n {
                b"1" | b"2" | b"3" => Ok(Some((n[0] - b'0') as u32)),
                _ => Err(die("--slot 只能是 1、2、3")),
            },
            _ => Err(die(USE)),
        }
    };
    match a.first().copied() {
        Some(b"status") if a.len() == 1 => {
            let cur = current(&sh.conf);
            for n in SLOTS {
                let f = file(&sh.conf, n);
                let Some(t) = read(&sh.conf, n) else {
                    say(&format!("第 {n} 份：{}", if f.exists() { "檔案在，但不是 token 的樣子（重跑 kit claude-token setup --slot N）" } else { "沒有" }));
                    continue;
                };
                let days = f.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| (sh.now() - d.as_secs() as i64).max(0) / 86400);
                let old = if days > OLD_DAYS { "（超過 80 天，建議換新）" } else { "" };
                say(&format!("第 {n} 份：有，sha256 前 8 碼 {}，存了 {days} 天{old}{}", sha8(&t), if cur == Some(n) { "　← 在用" } else { "" }));
            }
            let m = machines(&sh);
            say(&format!("送到：{}（office.conf 的 claude_token.send=）", if m.is_empty() { "不送別台".into() } else { String::from_utf8_lossy(&m.join(&b' ')).into_owned() }));
            0
        }
        Some(b"next") if a.len() == 1 => {
            let cur = current(&sh.conf);
            let Some(n) = pick_next(&have(&sh.conf), cur, |_| false) else { return die("沒有別份 token 可以換（kit claude-token status 看有哪幾份）") };
            st_set(&sh.conf, "current", n as i64);
            let q = restart(&sh, n, &[]);
            say(&format!("kit：Claude 換到第 {n} 份 token；{q}"));
            0
        }
        Some(b"revoke") => {
            let ns: Vec<u32> = match &a[1..] {
                [b"--all"] => SLOTS.to_vec(),
                r => match slot(r) {
                    Ok(Some(n)) => vec![n],
                    Ok(None) => return die(USE),
                    Err(c) => return c,
                },
            };
            for &n in &ns {
                let _ = std::fs::remove_file(file(&sh.conf, n));
                for x in ["made", "full", "asked"] {
                    st_rm(&sh.conf, &format!("{x}-{n}"));
                }
                st_set(&sh.conf, &format!("revoked-{n}"), sh.now()); // (a signed yes before this no longer counts)
            }
            let fs: Vec<String> = ns.iter().map(|n| format!("{RDIR}/claude-oauth-{n}")).collect();
            say(&format!("kit：刪掉這台的第 {} 份", ns.iter().map(u32::to_string).collect::<Vec<_>>().join("、")));
            #[cfg(unix)]
            for m in machines(&sh) {
                let ms = String::from_utf8_lossy(&m).into_owned();
                match ssh(&m, &format!("rm -f {}", fs.join(" ")), b"") {
                    Ok(()) => say(&format!("kit：刪掉 {ms} 的")),
                    Err(e) => say(&format!("kit：沒刪到 {ms} 的：{e}；到那台跑 kit claude-token revoke 再刪一次")),
                }
            }
            let _ = fs;
            say("kit：檔案刪了，token 本身還有效：到 claude.ai 的設定裡把它撤銷（登入那個帳號，設定裡的 Claude Code／OAuth token），才真的不能用");
            0
        }
        Some(b"setup") => {
            let n = match slot(&a[1..]) {
                Err(c) => return c,
                Ok(Some(n)) => n,
                Ok(None) => match SLOTS.into_iter().find(|&n| !file(&sh.conf, n).exists()) {
                    Some(n) => n,
                    None => return die("三份都有了：加 --slot N 說要換掉哪一份"),
                },
            };
            setup(&sh, n)
        }
        _ => die(USE),
    }
}

/// kit claude-token setup's: claude setup-token in kit's own pty (never on a screen: what it prints is not shown, only its
/// web address), the token caught, kept, sent
#[cfg(not(unix))]
fn setup(_: &Sh, _: u32) -> i32 {
    put(true, "kit: kit claude-token setup 只在 Mac、Linux 跑（Windows 那台不放 token）\n".as_bytes());
    1
}
#[cfg(unix)]
fn setup(sh: &Sh, n: u32) -> i32 {
    let say = |m: &str| put(true, format!("kit：{m}\n").as_bytes());
    // (t10v ⑦) nothing kept or sent before jay signed key-claude-token-N (his fingerprint; the patrol's claude-token-N reminder is no yes)
    let id = sign_id(n);
    let since = st_get(&sh.conf, &format!("revoked-{n}")).unwrap_or(0);
    let log = std::fs::read(sh.conf.join("decisions.log")).unwrap_or_default();
    if !approved_in(&log, id.as_bytes(), since, &mut |m, g| crate::pend_ans::pinned_good(m, g)) {
        if !sh.conf.join("notes/pending").join(&id).is_file() {
            let to = machines(sh).iter().map(|m| String::from_utf8_lossy(m).into_owned()).collect::<Vec<_>>().join("、");
            let q = format!("要你簽：kit 存第 {n} 份 Claude 一年期登入 token（你在瀏覽器選的帳號）到這台 secret/{}；kit 開的 Claude 格從環境變數拿到它", if to.is_empty() { String::new() } else { format!("、送到 {to}") });
            let o = std::process::Command::new(crate::hooks::kit_exe())
                .args(["pending", "add", "--keep", "--sign", "--id", &id, &q, "--choice", SIGN_OK, "--choice", "不要", "--no-task", "kit 這台自己的事（#601）", "--then", "簽了再跑一次 kit claude-token setup 才存"])
                .env("QUIET", "1")
                .env_remove(ENV)
                .stdin(std::process::Stdio::null())
                .output();
            if !o.as_ref().is_ok_and(|o| o.status.success()) {
                say(&format!("掛不上 {id} 這題：{}", o.map_or_else(|e| e.to_string(), |o| String::from_utf8_lossy(&o.stderr).trim().to_string())));
                return 1;
            }
        }
        say(&format!("等站長簽 {id}（App 裡按指紋同意）；簽了再跑一次 kit claude-token setup --slot {n}。這次沒存、沒送"));
        return 1;
    }
    let Some(claude) = crate::sh::in_path("claude") else {
        say("找不到 claude（Claude Code）");
        return 1;
    };
    say("開 claude setup-token（在 kit 自己的終端機裡，畫面不顯示）：瀏覽器會打開，用要存的那個帳號按同意；頁面給你一串代碼的話，貼在這裡按 Enter");
    let t = match pty::run(&claude, |u| say(&format!("瀏覽器沒打開的話，打開這個網址：{u}"))) {
        Ok(t) => t,
        Err(e) => {
            say(&e);
            return 1;
        }
    };
    if let Err(e) = store(&sh.conf, n, &t) {
        say(&format!("存不進去：{e}"));
        return 1;
    }
    st_set(&sh.conf, &format!("made-{n}"), sh.now());
    st_rm(&sh.conf, &format!("full-{n}"));
    if st_get(&sh.conf, "current").is_none() {
        st_set(&sh.conf, "current", n as i64);
    }
    say(&format!("已存第 {n} 份 Claude token（sha256 前 8 碼 {}）", sha8(&t)));
    let f = format!("claude-oauth-{n}");
    for m in machines(sh) {
        let ms = String::from_utf8_lossy(&m).into_owned();
        match ssh(&m, &put_cmd(&f), &cat(&[&t, b"\n"])) {
            Ok(()) => say(&format!("送到 {ms} 了")),
            Err(e) => say(&format!("沒送到 {ms}：{e}；那台可以等一下再跑一次 kit claude-token setup --slot {n}")),
        }
    }
    say(&format!("之後 kit 開的 Claude 格用第 {} 份登入；開著的格重開才換（kit claude-token status 看）", current(&sh.conf).unwrap_or(n)));
    0
}

/// relaunch.tsv rows for this machine's Claude tabs still running that are not on slot N (only those of HIT among the ones
/// without a slot: on their own /login); what is said
fn restart(sh: &Sh, n: u32, hit: &[B]) -> String {
    let Ok(rd) = std::fs::read_dir(sh.conf.join("tabs")) else { return "沒有開著的格要重開".into() };
    let (mut rows, mut names) = (B::new(), Vec::new());
    let ns = n.to_string();
    for e in rd.flatten() {
        let id = e.file_name().into_encoded_bytes();
        if id.starts_with(b".") || crate::agents::tab_bad(&id).is_some() {
            continue;
        }
        let (tool, pid, o) = (sh.tab_get(&id, b"tool"), sh.tab_get(&id, b"pid"), sh.tab_get(&id, b"oauth"));
        let want = if o.is_empty() { hit.contains(&id) || hit.is_empty() } else { o != ns.as_bytes() };
        if tool == b"claude" && !pid.is_empty() && crate::pending::alive(&pid) && want && fixed(sh, &id).is_none() {
            rows.extend_from_slice(&cat(&[&id, b"\tclaude\t", format!("Claude 換到第 {n} 份 token").as_bytes(), b"\t", &pid, b"\n"]));
            names.push(id);
        }
    }
    queue(sh, rows, names, "換到另一份 Claude token")
}
/// ROWS (relaunch.tsv's, of the tabs NAMES) queued: the patrol restarts each when idle (relaunch=ask: a question first); what is said
fn queue(sh: &Sh, rows: B, mut names: Vec<B>, why: &str) -> String {
    if names.is_empty() {
        return "沒有開著的格要重開".into();
    }
    names.sort();
    let l = names.join("、".as_bytes());
    if sh.office_get("relaunch") == b"ask" {
        crate::sync_hooks::pending_ask(b"relaunch", &cat(&["要你同意：重開 ".as_bytes(), &l, format!("，{why}").as_bytes()]));
        return format!("重開 {} 要你同意（kit pending）", String::from_utf8_lossy(&l));
    }
    crate::addrm::relaunch_put(&sh.conf.join("relaunch.tsv"), &rows);
    format!("排了重開 {}（閒著才重開；帳號沒變的接回同一個對話，換了帳號的開新對話）", String::from_utf8_lossy(&l))
}

/// a tab's own account (tab.tsv claude.account: 1-3), none: auto (the office's one in use)
pub(crate) fn fixed(sh: &Sh, id: &[u8]) -> Option<u32> {
    match sh.tab_get(id, b"claude.account").as_slice() {
        b"1" => Some(1),
        b"2" => Some(2),
        b"3" => Some(3),
        _ => None,
    }
}
/// a tab's own model (tab.tsv claude.model), "default" when none
pub(crate) fn model(sh: &Sh, id: &[u8]) -> B {
    let m = sh.tab_get(id, b"claude.model");
    if m.is_empty() {
        b"default".to_vec()
    } else {
        m
    }
}
/// kit open's words for a tab's model: --model M, none for default
pub(crate) fn model_args(sh: &Sh, id: &[u8]) -> Vec<B> {
    let m = model(sh, id);
    if m == b"default" {
        vec![]
    } else {
        vec![b"--model".to_vec(), m]
    }
}
/// kit status --json's: "claude_accounts" (each slot: here, days kept; never a token or its sha) and "claude_tabs" (each Claude
/// tab's account, model)
pub(crate) fn status_json(sh: &Sh) -> B {
    let mut o = B::from(&b",\n  \"claude_accounts\": ["[..]);
    for n in SLOTS {
        let f = file(&sh.conf, n);
        let days = f.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| ((sh.now() - d.as_secs() as i64).max(0) / 86400).to_string());
        let has = days.is_some() && read(&sh.conf, n).is_some();
        o.extend_from_slice(format!("{}{{\"slot\": {n}, \"has\": {has}, \"days\": {}}}", if n == 1 { "" } else { ", " }, if has { days.unwrap_or_default() } else { "null".into() }).as_bytes());
    }
    let cur = current(&sh.conf).map_or("null".into(), |n| n.to_string());
    o.extend_from_slice(format!("],\n  \"claude_current\": {cur},\n  \"claude_tabs\": {{").as_bytes());
    let mut ids: Vec<B> = std::fs::read_dir(sh.conf.join("tabs")).map(|r| r.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|i| crate::agents::tab_bad(i).is_none()).collect()).unwrap_or_default();
    ids.sort();
    let mut first = true;
    for id in ids {
        if sh.tab_get(&id, b"tool") != b"claude" {
            continue;
        }
        let a = fixed(sh, &id).map_or("auto".into(), |n| n.to_string());
        o.extend_from_slice(&cat(&[if first { b"" } else { b"," }, b"\n    ", &crate::sh::json_s(&id), b": {\"account\": ", &crate::sh::json_s(a.as_bytes()), b", \"model\": ", &crate::sh::json_s(&model(sh, &id)), b"}"]));
        first = false;
    }
    o.extend_from_slice(if first { b"}" } else { b"\n  }" });
    o
}
const TUSE: &str = "用法：kit tab claude <分頁> [--account 1|2|3|auto] [--model opus|sonnet|default]";
/// kit tab claude TAB [--account A] [--model M]: the tab's own account and model kept (tab.tsv, not secret/), it restarted
/// (relaunch.tsv) when they changed; none: said as they are
pub fn tab_main(a: &[B]) -> i32 {
    let die = |m: &str| {
        put(true, format!("kit: {m}\n").as_bytes());
        2
    };
    let (mut id, mut acc, mut mo): (Option<&B>, Option<&B>, Option<&B>) = (None, None, None);
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--account" if i + 1 < a.len() => {
                acc = Some(&a[i + 1]);
                i += 1;
            }
            b"--model" if i + 1 < a.len() => {
                mo = Some(&a[i + 1]);
                i += 1;
            }
            x if !x.starts_with(b"-") && id.is_none() => id = Some(&a[i]),
            _ => return die(TUSE),
        }
        i += 1;
    }
    let Some(id) = id else { return die(TUSE) };
    if let Some(m) = crate::agents::tab_bad(id) {
        return die(&String::from_utf8_lossy(&m));
    }
    let k = crate::Kit::from_env();
    let sh = Sh::new(k.conf.clone());
    if !sh.tab_dir(id).join("tab.tsv").is_file() {
        return die(&format!("沒有分頁 {}（kit open --tab 開過、還沒清掉的才有）", String::from_utf8_lossy(id)));
    }
    let (a0, m0) = (fixed(&sh, id), model(&sh, id));
    if let Some(x) = acc {
        match x.as_slice() {
            b"auto" => {}
            b"1" | b"2" | b"3" => {
                let n = (x[0] - b'0') as u32;
                if read(&sh.conf, n).is_none() {
                    return die(&format!("這台沒有第 {n} 份 Claude token（先 kit claude-token setup --slot {n}；kit claude-token status 看有哪幾份）"));
                }
            }
            _ => return die(TUSE),
        }
        sh.tab_set(id, b"claude.account", if x == b"auto" { b"" } else { x });
    }
    if let Some(x) = mo {
        if !matches!(x.as_slice(), b"opus" | b"sonnet" | b"default") {
            return die(TUSE);
        }
        sh.tab_set(id, b"claude.model", if x == b"default" { b"" } else { x });
    }
    let (a1, m1) = (fixed(&sh, id), model(&sh, id));
    let acs = |a: Option<u32>| a.map_or_else(|| format!("auto（現在第 {} 份）", current(&sh.conf).map_or("-".into(), |n| n.to_string())), |n| format!("第 {n} 份"));
    let mut said = format!("{}：帳號 {}、模型 {}", String::from_utf8_lossy(id), acs(a1), String::from_utf8_lossy(&m1));
    if (a0, &m0) != (a1, &m1) {
        let (tool, pid) = (sh.tab_get(id, b"tool"), sh.tab_get(id, b"pid"));
        let what = format!("帳號／模型換成 {}、{}", a1.map_or("auto".into(), |n| format!("第 {n} 份")), String::from_utf8_lossy(&m1));
        if tool == b"claude" && !pid.is_empty() && crate::pending::alive(&pid) {
            let q = queue(&sh, cat(&[id, b"\tclaude\t", what.as_bytes(), b"\t", &pid, b"\n"]), vec![id.clone()], &what);
            said = format!("{said}；{q}");
        } else {
            said = format!("{said}；下次開這格時用");
        }
    }
    put(false, format!("{said}\n").as_bytes());
    0
}

/// the patrol's (LIM: the cells it saw at Claude's usage limit, this machine's hc ls): one on the slot in use moves this machine
/// to the next slot not at its limit and queues the tabs on the old one; one on its own /login is queued onto the slot in use.
/// What is said, once
pub(crate) fn turn(sh: &Sh, lim: &[(B, B)]) -> Option<String> {
    let cur = current(&sh.conf)?;
    let now = sh.now();
    let hit: Vec<B> = lim.iter().map(|x| x.0.clone()).filter(|a| crate::agents::tab_bad(a).is_none() && sh.tab_get(a, b"tool") == b"claude" && fixed(sh, a).is_none()).collect();
    if hit.is_empty() {
        return None;
    }
    let full = |n: u32| st_get(&sh.conf, &format!("full-{n}")).is_some_and(|t| now - t < FULL_FOR);
    if !hit.iter().any(|a| sh.tab_get(a, b"oauth") == cur.to_string().as_bytes()) {
        let own: Vec<B> = hit.into_iter().filter(|a| sh.tab_get(a, b"oauth").is_empty()).collect();
        if !own.is_empty() && !full(cur) {
            restart(sh, cur, &own);
        }
        return None;
    }
    if full(cur) {
        return None; // (its move done already)
    }
    st_set(&sh.conf, &format!("full-{cur}"), now);
    let Some(n) = pick_next(&have(&sh.conf), Some(cur), full) else {
        return Some(format!("Claude 第 {cur} 份 token 用完額度，沒有別份可以換（kit claude-token setup 加一份）"));
    };
    st_set(&sh.conf, "current", n as i64);
    Some(format!("Claude 第 {cur} 份 token 用完額度，換到第 {n} 份；{}", restart(sh, n, &hit)))
}

/// the patrol's: the slots set up on this machine more than 80 days ago not asked about yet (made-N; asked-N: the made it was
/// asked for): (slot, days); and the ones whose question can go (set up again, or revoked)
pub(crate) fn old(sh: &Sh) -> (Vec<(u32, i64)>, Vec<u32>) {
    let (mut ask, mut gone) = (Vec::new(), Vec::new());
    for n in SLOTS {
        let made = st_get(&sh.conf, &format!("made-{n}"));
        let days = made.map_or(0, |m| (sh.now() - m) / 86400);
        if made.is_some() && file(&sh.conf, n).is_file() && days > OLD_DAYS {
            if st_get(&sh.conf, &format!("asked-{n}")) != made {
                ask.push((n, days));
            }
        } else {
            gone.push(n);
        }
    }
    (ask, gone)
}
/// slot N's question asked (for the setup it has now)
pub(crate) fn asked(sh: &Sh, n: u32) {
    if let Some(m) = st_get(&sh.conf, &format!("made-{n}")) {
        st_set(&sh.conf, &format!("asked-{n}"), m);
    }
}

/// claude setup-token in a pty of kit's own: nothing it prints shown (the web addresses in it said through URL), jay's typing
/// passed to it (a code the web page gives); its token, or what went wrong. 10 minutes at most
#[cfg(unix)]
mod pty {
    use std::io::{Read, Write};
    use std::os::raw::{c_char, c_int, c_ulong};
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::FromRawFd;
    use std::os::unix::process::CommandExt;
    use std::sync::{Arc, Mutex};
    extern "C" {
        fn posix_openpt(f: c_int) -> c_int;
        fn grantpt(fd: c_int) -> c_int;
        fn unlockpt(fd: c_int) -> c_int;
        fn ptsname(fd: c_int) -> *const c_char;
        fn setsid() -> c_int;
        fn ioctl(fd: c_int, req: c_ulong, ...) -> c_int;
    }
    #[cfg(target_os = "macos")]
    const NOCTTY: c_int = 0x20000;
    #[cfg(target_os = "macos")]
    const SCTTY: c_ulong = 0x2000_7461;
    #[cfg(target_os = "macos")]
    const SWINSZ: c_ulong = 0x8008_7467;
    #[cfg(not(target_os = "macos"))]
    const NOCTTY: c_int = 0o400;
    #[cfg(not(target_os = "macos"))]
    const SCTTY: c_ulong = 0x540E;
    #[cfg(not(target_os = "macos"))]
    const SWINSZ: c_ulong = 0x5414;

    /// what a terminal shows of B: its escape sequences out, CR as a new line
    pub(super) fn plain(b: &[u8]) -> Vec<u8> {
        let (mut o, mut i) = (Vec::with_capacity(b.len()), 0);
        while i < b.len() {
            match b[i] {
                0x1b => {
                    i += 1;
                    match b.get(i) {
                        Some(b'[') => {
                            i += 1;
                            while i < b.len() && !(0x40..=0x7e).contains(&b[i]) {
                                i += 1;
                            }
                            i += 1;
                        }
                        Some(b']') => {
                            while i < b.len() && b[i] != 7 && !(b[i] == 0x1b && b.get(i + 1) == Some(&b'\\')) {
                                i += 1;
                            }
                            i += if b.get(i) == Some(&7) { 1 } else { 2 };
                        }
                        _ => i += 1,
                    }
                }
                b'\r' => {
                    o.push(b'\n');
                    i += 1;
                }
                c => {
                    o.push(c);
                    i += 1;
                }
            }
        }
        o
    }
    /// the last sk-ant-oat… in T and whether something follows it (else it may still be coming)
    pub(super) fn token_in(t: &[u8]) -> Option<(Vec<u8>, bool)> {
        let i = (0..t.len()).rev().find(|&i| t[i..].starts_with(b"sk-ant-oat"))?;
        let n = t[i..].iter().take_while(|&&c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_').count();
        Some((t[i..i + n].to_vec(), i + n < t.len()))
    }

    pub(super) fn run(claude: &std::path::Path, url: impl Fn(&str)) -> Result<Vec<u8>, String> {
        let m = unsafe { posix_openpt(2 | NOCTTY) };
        if m < 0 || unsafe { grantpt(m) } != 0 || unsafe { unlockpt(m) } != 0 {
            return Err("開不了終端機（pty）".into());
        }
        let master = unsafe { std::fs::File::from_raw_fd(m) };
        let name = unsafe { std::ffi::CStr::from_ptr(ptsname(m)) }.to_string_lossy().into_owned();
        // wide: Claude's lines (the token) not wrapped
        let ws: [u16; 4] = [50, 500, 0, 0];
        unsafe { ioctl(m, SWINSZ, ws.as_ptr()) };
        let slave = std::fs::OpenOptions::new().read(true).write(true).custom_flags(NOCTTY).open(&name).map_err(|e| format!("開不了 {name}：{e}"))?;
        let mut c = std::process::Command::new(claude);
        c.arg("setup-token").env_remove(super::ENV);
        let io = |f: &std::fs::File| f.try_clone().map_err(|e| e.to_string());
        c.stdin(io(&slave)?).stdout(io(&slave)?).stderr(slave);
        unsafe {
            c.pre_exec(|| {
                setsid();
                ioctl(0, SCTTY, 0 as c_int);
                Ok(())
            });
        }
        let mut ch = c.spawn().map_err(|e| format!("claude setup-token 開不起來：{e}"))?;
        drop(c); // (its copies of the pty's other end: closed here, so the end of claude is the end of what is read)
        let buf = Arc::new(Mutex::new(Vec::new()));
        {
            let (mut r, b) = (master.try_clone().map_err(|e| e.to_string())?, buf.clone());
            std::thread::spawn(move || {
                let mut x = [0u8; 4096];
                while let Ok(k) = r.read(&mut x) {
                    if k == 0 {
                        break;
                    }
                    b.lock().unwrap().extend_from_slice(&x[..k]);
                }
            });
        }
        {
            let mut w = master.try_clone().map_err(|e| e.to_string())?;
            std::thread::spawn(move || {
                let mut x = [0u8; 1024];
                let mut i = std::io::stdin();
                while let Ok(k) = i.read(&mut x) {
                    if k == 0 {
                        break;
                    }
                    let v: Vec<u8> = x[..k].iter().map(|&c| if c == b'\n' { b'\r' } else { c }).collect();
                    if w.write_all(&v).is_err() {
                        break;
                    }
                }
            });
        }
        let t0 = std::time::Instant::now();
        let (mut said, mut done) = (Vec::<String>::new(), None);
        let mut look = |end: bool| -> Option<Vec<u8>> {
            let t = plain(&buf.lock().unwrap());
            for l in String::from_utf8_lossy(&t).split_whitespace().filter(|w| w.starts_with("https://")) {
                if !said.iter().any(|s| s == l) {
                    said.push(l.to_string());
                    url(l);
                }
            }
            token_in(&t).filter(|(_, more)| *more || end).map(|x| x.0)
        };
        loop {
            std::thread::sleep(std::time::Duration::from_millis(200));
            look(false); // (its web addresses said as they come)
            if let Ok(Some(s)) = ch.try_wait() {
                std::thread::sleep(std::time::Duration::from_millis(300));
                done = Some(s);
                break;
            }
            if t0.elapsed().as_secs() > 600 {
                let _ = ch.kill();
                let _ = ch.wait();
                break;
            }
        }
        let t = look(true);
        drop(master);
        match (t, done) {
            (Some(t), _) if super::valid(&t) => Ok(t),
            (Some(_), _) => Err("claude setup-token 印出來的不像 token（格式不對），沒存".into()),
            (None, Some(s)) => Err(format!("claude setup-token 結束了（結束碼 {}），沒接到 token；再跑一次", s.code().unwrap_or(-1))),
            (None, None) => Err("等了 10 分鐘沒接到 token，關掉了；再跑一次".into()),
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn shapes() {
        let tk = format!("sk-ant-oat01-{}", "aB3_-".repeat(18));
        assert!(valid(tk.as_bytes()));
        assert!(!valid(b"sk-ant-oat01-short"));
        assert!(!valid(format!("{tk} x").as_bytes()));
        assert!(!valid(format!("sk-ant-api03-{}", "a".repeat(80)).as_bytes()));
        assert_eq!(sha8(b"abc"), "ba7816bf");
        for (r, y) in [("secret/claude-oauth-1", true), ("skills/x/claude-oauth-2", true), ("secret/x", true), ("skills/secret/SKILL.md", false), ("rules/a.md", false)] {
            assert_eq!(secret_path(r.as_bytes()), y, "{r}");
        }
    }
    #[cfg(unix)]
    #[test]
    fn kept_600() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("kit-ct-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let tk = format!("sk-ant-oat01-{}", "t".repeat(80));
        store(&d, 2, tk.as_bytes()).unwrap();
        let m = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((m(&d.join("secret")), m(&file(&d, 2))), (0o700, 0o600));
        assert_eq!(read(&d, 2), Some(tk.into_bytes()));
        let _ = std::fs::remove_dir_all(d.join("secret"));
        std::os::unix::fs::symlink(std::env::temp_dir(), d.join("secret")).unwrap();
        assert!(store(&d, 1, b"x").is_err()); // (secret/ a link: refused)
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn remote_put() {
        let c = put_cmd("claude-oauth-2");
        assert!(c.starts_with("umask 077; d=\"$HOME/.config/agentkit/secret\"; [ ! -L \"$d\" ] || {"), "{c}");
        assert!(c.find("[ ! -L").unwrap() < c.find("mkdir").unwrap() && c.ends_with("mv -f \"$d/.claude-oauth-2.tmp\" \"$d/claude-oauth-2\""), "{c}");
    }
    #[test]
    fn signed_yes() {
        let row = |at: &str, id: &str, an: &str, sig: &str| format!("{at}\t{id}\t要你簽：…\t{an}\tmac1\t\t\t-\t{sig}\tphone\t\n");
        let good = |m: &[u8], s: &[u8]| s == b"GOOD" && m == "herdr-decision-v1\nkey-claude-token-2\n-\n要你簽：…\n同意\n1800\nmac1".as_bytes();
        let ok = |log: String, since| approved_in(log.as_bytes(), b"key-claude-token-2", since, &mut |m, s| good(m, s));
        assert!(ok(row("1800", "key-claude-token-2", "同意", "GOOD"), 0));
        assert!(!ok(row("1800", "key-claude-token-2", "同意", "GOOD"), 1800)); // (revoked since)
        assert!(!ok(row("1800", "key-claude-token-2", "同意", ""), 0)); // (not signed)
        assert!(!ok(row("1800", "key-claude-token-2", "同意", "BAD"), 0));
        assert!(!ok(row("1800", "key-claude-token-2", "不要", "GOOD"), 0));
        assert!(!ok(row("1800", "key-claude-token-1", "同意", "GOOD"), 0));
        assert!(!ok(row("1800", "claude-token-2", "同意", "GOOD"), 0)); // (the patrol's reminder)
        assert!(ok(format!("{}{}", row("1700", "key-claude-token-2", "不要", "X"), row("1800", "key-claude-token-2", "同意", "GOOD")), 0));
    }
    #[test]
    fn sessions_kept() {
        let d = std::env::temp_dir().join(format!("kit-ct-sessions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        st_set(&d, "made-2", 1700);
        note_session(&d, b"s1", b"");
        note_session(&d, b"s2", b"2");
        note_session(&d, b"s3", b"2");
        note_session(&d, b"s1", b"2");
        assert_eq!(session_label(&d, b"s2"), "2@1700");
        assert_eq!(session_label(&d, b"s1"), "2@1700");
        assert_eq!(session_label(&d, b"s"), "0");
        assert_eq!(sessions_of(&d, "2@1700"), vec![b"s1".to_vec(), b"s3".to_vec(), b"s2".to_vec()]);
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn next() {
        assert_eq!(pick_next(&[1, 2, 3], Some(1), |_| false), Some(2));
        assert_eq!(pick_next(&[1, 3], Some(1), |_| false), Some(3));
        assert_eq!(pick_next(&[1, 2, 3], Some(3), |_| false), Some(1));
        assert_eq!(pick_next(&[1, 2, 3], Some(1), |n| n == 2), Some(3));
        assert_eq!(pick_next(&[1], Some(1), |_| false), None);
        assert_eq!(pick_next(&[2], None, |_| false), Some(2));
    }
    #[cfg(unix)]
    #[test]
    fn screen() {
        let tk = format!("sk-ant-oat01-{}", "x".repeat(90));
        let s = format!("\x1b[2K\x1b[1G\x1b]8;;https://a\x07Your token:\x1b[0m\r\n\x1b[32m{tk}\x1b[39m\r\n");
        let t = pty::plain(s.as_bytes());
        assert_eq!(pty::token_in(&t), Some((tk.clone().into_bytes(), true)));
        assert_eq!(pty::token_in(tk.as_bytes()), Some((tk.into_bytes(), false)));
    }
}
