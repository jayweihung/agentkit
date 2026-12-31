//! (#601) kit claude-token: Claude's one-year login tokens (claude setup-token), one a slot (1-3: jay's three accounts), so a
//! machine logs in once and not each cell. Nothing kept or sent before jay signed key-claude-token-<slot> (kit asks it). Kept in secret/claude-oauth-<slot> (folder 700, file 600, written to a temporary
//! file and renamed), sent over ssh on stdin to the machines that open Claude cells (office.conf claude_token.send=, the ssh
//! aliases; default home; "-": none). kit open gives the slot in use (claude-token/current, a number only) to Claude as
//! CLAUDE_CODE_OAUTH_TOKEN in its environment alone (never argv, run/, tab.tsv, relaunch.tsv, a log; root's cells none). The
//! patrol moves to the next slot when a cell on the one in use shows Claude's usage limit, and the tabs on it are restarted
//! (relaunch.tsv: the same conversation when its account is known the same, else carried on with --fork-session); it asks for a new one 80 days after setup.
//! omp keeps logins of its own and moves between them itself: the patrol gives it each slot once (to_omp). Codex: none (not Claude). A token is never printed: its sha256's
//! first 8 hex alone. kit itself drops the variable at its start (main.rs), so nothing kit runs (hc, ssh, git) carries it.
use crate::llm::{does, Llm};
use crate::sh::{cat, p, put, Sh, B};
use std::path::{Path, PathBuf};

pub const ENV: &str = "CLAUDE_CODE_OAUTH_TOKEN";
/// the number of the open file Claude reads its login from instead
pub const FD_ENV: &str = "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR";
const SLOTS: [u32; 3] = [1, 2, 3];
/// days after which the patrol asks for a new one (a 90-day change, t10v ⑥)
pub(crate) const OLD_DAYS: i64 = 80;
/// a slot found at its limit is not moved to again for this long (Claude's 5-hour window)
const FULL_FOR: i64 = 5 * 3600;
/// how often the patrol asks each slot's use: each run of a timer of 5 minutes (jay 12/22 「5分鐘吧」), a bit less so that one a
/// second early is not left for the next
const USAGE_EVERY: i64 = 4 * 60;
/// how far back the pace of the slot in use is taken from
const PACE_FOR: i64 = 6 * 3600;
/// a window this full (%) is at its limit (jay 12/18: a slot is used to 100% before it is left)
const NEAR_FULL: f64 = 100.0;
/// a 7-day window this full (%) when Claude stopped at a limit: it was that one (else the 5-hour one, FULL_FOR)
const REFUSED_AT: f64 = 95.0;
const USE: &str = "用法：kit claude-token setup [--slot 1|2|3] | send [--slot N] | status | check | here [--files] | name N <名字> | use N | next | omp | revoke --slot N|--all | hit --hook|--all|<格>（內部用：額度用完的 hook；--all：這台停在額度的格）";

fn file(conf: &Path, n: u32) -> PathBuf {
    conf.join("secret").join(format!("claude-oauth-{n}"))
}
fn st_get(conf: &Path, k: &str) -> Option<i64> {
    crate::nf::read_to_string(conf.join("claude-token").join(k)).ok()?.trim().parse().ok()
}
fn st_set(conf: &Path, k: &str, v: i64) {
    let d = conf.join("claude-token");
    let _ = crate::nf::create_dir_all(&d).and_then(|_| crate::nf::write(d.join(k), format!("{v}\n")));
}
fn st_rm(conf: &Path, k: &str) {
    let _ = crate::nf::remove_file(conf.join("claude-token").join(k));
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
    let t = crate::nf::read(file(conf, n)).ok()?;
    let t = t.trim_ascii();
    valid(t).then(|| t.to_vec())
}
fn have(conf: &Path) -> Vec<u32> {
    SLOTS.into_iter().filter(|&n| file(conf, n).is_file()).collect()
}
/// (#633) a tab of this machine kit itself moves off a used-up Claude account (its patrol and StopFailure hook): a Claude tab kit
/// opened, with a slot set up here that still has room; jay is not asked about it
pub(crate) fn switches(sh: &Sh, tab: &[u8]) -> bool {
    let now = sh.now();
    does(&sh.tab_get(tab, b"tool"), Llm::account_by_kit) && have(&sh.conf).into_iter().any(|n| !spent(&sh.conf, n, now))
}
/// the slots' tokens, to look for (claude_pipe.rs)
pub(crate) fn all(conf: &Path) -> Vec<B> {
    have(conf).into_iter().filter_map(|n| read(conf, n)).collect()
}
/// the slot in use: claude-token/current when its file is here, else the first one here
pub(crate) fn current(conf: &Path) -> Option<u32> {
    let h = have(conf);
    st_get(conf, "current").map(|v| v as u32).filter(|c| h.contains(c)).or(h.first().copied())
}
/// the slot other than CUR that is HAVE and not FULL with the least KEY (its 7-day window's reset: the one to use up first), the
/// first after CUR (round) among equals
fn pick_next(have: &[u32], cur: Option<u32>, full: impl Fn(u32) -> bool, key: impl Fn(u32) -> i64) -> Option<u32> {
    let s = cur.unwrap_or(0);
    (1..=3).map(|i| (s + i - 1) % 3 + 1).filter(|&n| Some(n) != cur && have.contains(&n) && !full(n)).min_by_key(|&n| key(n))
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
    // (#601 action 51) a tab's own slot at its limit: the one in use until it resets (pins() moves it back)
    let own = tab.and_then(|(sh, id)| fixed(sh, id).filter(|&n| file(conf, n).is_file() && !spent(conf, n, sh.now())));
    if root {
        return None;
    }
    own.or_else(|| current(conf)).and_then(|n| Some((n, read(conf, n)?)))
}
/// tab ID's Claude runs on another slot than kit open would give it now
pub(crate) fn to_other(sh: &Sh, id: &[u8]) -> bool {
    pick(&sh.conf, Some((sh, id))).is_some_and(|g| g.0.to_string().as_bytes() != sh.tab_get(id, b"oauth"))
}
/// the slot tab ID's Claude runs on is not at its limit
pub(crate) fn has_room(sh: &Sh, id: &[u8]) -> bool {
    on_slot(sh, id).is_some_and(|n| !spent(&sh.conf, n, sh.now()))
}
/// (#932) the slot tab ID's Claude runs on is at its limit, or LOW % of a window of it is used: a cell may put its work off
pub(crate) fn low(sh: &Sh, id: &[u8]) -> bool {
    let Some(n) = on_slot(sh, id) else { return false };
    let now = sh.now();
    spent(&sh.conf, n, now) || usage_get(&sh.conf, n).is_some_and(|f| [(3, 4), (5, 6)].iter().any(|&(u, r)| f[u].parse::<f64>().is_ok_and(|u| u >= LOW) && f[r].parse::<f64>().is_ok_and(|r| r as i64 > now)))
}
const LOW: f64 = 90.0;
/// the slot tab ID's Claude runs on; none: its own /login
pub(crate) fn on_slot(sh: &Sh, id: &[u8]) -> Option<u32> {
    p(&sh.tab_get(id, b"oauth")).to_str().and_then(|o| o.parse().ok())
}
/// a slot set up here is not at its limit
pub(crate) fn any_room(sh: &Sh) -> bool {
    have(&sh.conf).into_iter().any(|n| !spent(&sh.conf, n, sh.now()))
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
    if let Some((sh, id)) = tab {
        if let Some(n) = fixed(sh, id).filter(|&n| read(conf, n).is_some() && spent(conf, n, sh.now())) {
            put(true, format!("kit：這格指定用第 {n} 份 Claude 登入，那份用量滿了或不能用，這次照全辦公室在用的那份；那份能用後巡邏換回\n").as_bytes());
        }
    }
    let got = pick(conf, tab);
    c.env_remove(ENV).env_remove(FD_ENV);
    if let Some((_, t)) = &got {
        // (#1362) claude_pipe.rs: read once, in no environment
        let piped = match tab {
            Some((sh, id)) => crate::claude_pipe::give(c, sh, Some(id), t),
            None => crate::claude_pipe::give(c, &Sh::new(conf.to_path_buf()), None, t),
        };
        if !piped {
            c.env(ENV, p(t));
            match tab {
                Some((sh, id)) => crate::claude_pipe::note_env(sh, Some(id)),
                None => crate::claude_pipe::note_env(&Sh::new(conf.to_path_buf()), None),
            }
        }
        if let Some((sh, id)) = tab {
            sh.tab_set(id, b"oauth_pipe", if piped { b"1" } else { b"" });
        }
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
    crate::nf::read(conf.join("claude-token").join("sessions")).unwrap_or_default()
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
    let _ = crate::nf::create_dir_all(&d).and_then(|_| crate::nf::write(&t, out)).and_then(|_| crate::nf::rename(&t, d.join("sessions")));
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
            && verify(&crate::pend_ans::row_msg(&f), g(8))
    })
}

/// where a token goes (office.conf claude_token.send=, "," or blank between; default home; "-": none): an ssh alias, or a
/// route through one ("home/win-build": ssh home, then ssh win-build there); never this machine, never a name ssh would read
/// as an option
fn machines(sh: &Sh) -> Vec<B> {
    let v = sh.office_get("claude_token.send");
    let v = if v.is_empty() { b"home".to_vec() } else { v };
    let me = sh.this_machine();
    let ok = |x: &[u8]| !x.is_empty() && x[0] != b'-' && x.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    v.split(|&c| c == b',' || c == b' ').filter(|x| x.split(|&c| c == b'/').all(ok) && last(x) != me.as_slice()).map(<[u8]>::to_vec).collect()
}
/// a route's last machine (the one the file lands on)
fn last(m: &[u8]) -> &[u8] {
    m.rsplit(|&c| c == b'/').next().unwrap_or(m)
}
#[cfg_attr(not(unix), allow(dead_code))]
const SSH_O: &str = "-o BatchMode=yes -o ConnectTimeout=15";
#[cfg_attr(not(unix), allow(dead_code))]
/// ssh's arguments for running CMD at the end of ROUTE ("a" or "a/b/…"): each hop after the first an ssh run by the one before,
/// its command in single quotes. OWN: the options that say where the first hop is (Own::args), none: ~/.ssh/config does
fn ssh_args(route: &[u8], cmd: &str, own: &[String]) -> Vec<String> {
    let hops: Vec<String> = route.split(|&c| c == b'/').map(|h| String::from_utf8_lossy(h).into_owned()).collect();
    let cmd = hops[1..].iter().rev().fold(cmd.to_string(), |c, h| format!("ssh {SSH_O} {h} '{}'", c.replace('\'', r"'\''")));
    own.iter().cloned().chain(SSH_O.split(' ').map(String::from)).chain([hops[0].clone(), cmd]).collect()
}
#[cfg_attr(not(unix), allow(dead_code))]
/// (#945) where a route's first machine is, for one ~/.ssh/config doesn't name: office.conf ssh_config.<machine>=<file>. Agents can
/// write both, so what was read (the file and the host keys it names) is what jay signs (to_id) and what ssh is given: read
/// once, never the files again
#[derive(Default)]
struct Own {
    path: String,
    host: String,
    /// its lines, each an ssh -o
    opts: Vec<String>,
    /// its UserKnownHostsFile's bytes
    known: B,
    /// both files' bytes, as signed for
    sum: B,
}
#[cfg_attr(not(unix), allow(dead_code))]
/// what such a file may set: nothing that runs a program, reads another file of settings or goes by way of another machine
const OWN_KEYS: [&str; 14] = [
    "hostname", "user", "port", "addressfamily", "identityfile", "identitiesonly", "identityagent", "hostkeyalias", "batchmode",
    "preferredauthentications", "connecttimeout", "serveraliveinterval", "serveralivecountmax", "controlpath",
];
#[cfg_attr(not(unix), allow(dead_code))]
impl Own {
    /// HOP's settings, from the file at PATH (READ: a file's bytes)
    fn new(hop: &str, path: &str, read: &dyn Fn(&str) -> Result<B, String>) -> Result<Own, String> {
        let bad = |w: &str| Err(format!("ssh_config.{hop} 的 {path}：{w}"));
        if !path.starts_with('/') {
            return bad("要寫完整路徑");
        }
        let d = read(path)?;
        let Ok(t) = std::str::from_utf8(&d) else { return bad("不是文字檔") };
        let (mut o, mut hosts, mut kh) = (Own { path: path.into(), ..Own::default() }, 0, Vec::new());
        for l in t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (k, v) = l.split_once(|c: char| c.is_whitespace() || c == '=').unwrap_or((l, ""));
            let v = v.trim_start_matches(|c: char| c.is_whitespace() || c == '=');
            match k.to_ascii_lowercase().as_str() {
                "host" if v == hop => hosts += 1,
                "userknownhostsfile" => kh.push(v),
                "stricthostkeychecking" => {} // (always yes: args)
                k if OWN_KEYS.contains(&k) => {
                    if k == "hostname" {
                        if !o.host.is_empty() {
                            return bad("HostName 只能寫一行");
                        }
                        o.host = v.into();
                    }
                    o.opts.push(format!("{k}={v}"));
                }
                _ => return bad(&format!("不能有「{l}」（只收一個 Host {hop} 和連線用的設定）")),
            }
        }
        if hosts != 1 || o.host.is_empty() {
            return bad(&format!("要剛好一行 Host {hop}，和一行 HostName"));
        }
        match kh[..] {
            [k] if k.starts_with('/') && !k.contains(|c: char| c.is_whitespace() || "\"'%$\\".contains(c)) => o.known = read(k)?,
            _ => return bad("要剛好一行 UserKnownHostsFile，寫一個完整路徑"),
        }
        o.sum = cat(&[&crate::sha::sha256(&d), &crate::sha::sha256(&o.known)]);
        Ok(o)
    }
    /// ssh's options, no settings file read; KNOWN: the file the host keys were put in. The host must have one of them
    fn args(&self, known: &str) -> Vec<String> {
        let fixed = ["ControlPath=none".to_string(), "StrictHostKeyChecking=yes".into(), format!("UserKnownHostsFile=\"{known}\""), "GlobalKnownHostsFile=/dev/null".into()];
        let o = fixed.iter().chain(&self.opts).flat_map(|o| ["-o".to_string(), o.clone()]);
        ["-F".to_string(), "none".into()].into_iter().chain(o).collect()
    }
}
/// ROUTE's Own, None: ~/.ssh/config names its first machine
#[cfg(unix)]
fn place(sh: &Sh, route: &[u8]) -> Result<Option<Own>, String> {
    let hop = String::from_utf8_lossy(route.split(|&c| c == b'/').next().unwrap_or(route)).into_owned();
    let f = String::from_utf8_lossy(&sh.office_get(&format!("ssh_config.{hop}"))).into_owned();
    if f.is_empty() {
        return Ok(None);
    }
    Own::new(&hop, &f, &|x| crate::nf::read(x).map_err(|e| format!("讀不到 {x}：{e}"))).map(Some)
}
/// ssh ROUTE CMD with IN on its stdin (the token's variable never with it): its stdout, or its first line of error
#[cfg(unix)]
fn ssh(sh: &Sh, route: &[u8], own: Option<&Own>, cmd: &str, input: &[u8]) -> Result<B, String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    use std::process::{Command, Stdio};
    let mut a = Vec::new();
    let known = sh.conf.join(format!("claude-token/known-{}", std::process::id()));
    if let Some(o) = own {
        let _ = crate::nf::create_dir_all(sh.conf.join("claude-token"));
        let _ = crate::nf::remove_file(&known);
        let w = crate::nf::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&known).and_then(|mut f| f.write_all(&o.known));
        w.map_err(|e| format!("寫不了 {}：{e}", known.display()))?;
        a = o.args(&known.to_string_lossy());
    }
    let run = || {
        let mut c = Command::new("ssh");
        c.args(ssh_args(route, cmd, &a)).env_remove(ENV);
        let mut ch = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        if let Some(mut i) = ch.stdin.take() {
            let _ = i.write_all(input);
        }
        ch.wait_with_output()
    };
    let o = run().map_err(|e| e.to_string());
    if own.is_some() {
        let _ = crate::nf::remove_file(&known);
    }
    let o = o?;
    if o.status.success() {
        return Ok(o.stdout);
    }
    let e = String::from_utf8_lossy(&o.stderr);
    Err(e.lines().next().unwrap_or("").chars().take(160).collect::<String>() + &format!("（ssh 結束碼 {}）", o.status.code().unwrap_or(-1)))
}
#[cfg_attr(not(unix), allow(dead_code))]
/// the remote shell is Windows' (cmd or PowerShell): what `echo $env:OS %OS%` printed there (sh prints ":OS %OS%")
fn is_windows(echo: &[u8]) -> bool {
    echo.windows(10).any(|w| w == b"Windows_NT")
}
#[cfg_attr(not(unix), allow(dead_code))]
/// a PowerShell script run by Windows' default ssh shell (cmd or pwsh): no quotes to get wrong, the script UTF-16LE in base64
/// (no progress records: they come as CLIXML on stderr and hide the error's first line)
fn ps_cmd(script: &str) -> String {
    let u: B = format!("$ProgressPreference = 'SilentlyContinue'\n{script}").encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    format!("powershell -NoProfile -NonInteractive -EncodedCommand {}", String::from_utf8_lossy(&crate::task_w::meet::b64(&u)))
}
#[cfg_attr(not(unix), allow(dead_code))]
/// Windows kit's secret/ (kit.cmd's AGENTKIT_CONFIG: %USERPROFILE%/.config/agentkit)
const WDIR: &str = "$d = Join-Path $env:USERPROFILE '.config\\agentkit\\secret'\n";
#[cfg_attr(not(unix), allow(dead_code))]
/// put_cmd on Windows: stdin kept as secret/F, secret/ not a link, a temporary file moved over it. No chmod there: the user
/// profile folder's ACL keeps it to that user
fn win_put(f: &str) -> String {
    ps_cmd(&format!(
        "$ErrorActionPreference = 'Stop'\n{WDIR}if ((Test-Path -LiteralPath $d) -and ((Get-Item -LiteralPath $d -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {{ [Console]::Error.WriteLine('secret folder is a link, not written'); exit 1 }}\nNew-Item -ItemType Directory -Force -Path $d | Out-Null\n$t = [Console]::In.ReadToEnd()\n$p = Join-Path $d '.{f}.tmp'\n[IO.File]::WriteAllText($p, $t, (New-Object Text.UTF8Encoding $false))\nMove-Item -LiteralPath $p -Destination (Join-Path $d '{f}') -Force\n"
    ))
}
#[cfg_attr(not(unix), allow(dead_code))]
/// rm -f secret/F… on Windows
fn win_rm(fs: &[String]) -> String {
    let fs: Vec<String> = fs.iter().map(|f| format!("(Join-Path $d '{f}')")).collect();
    ps_cmd(&format!("{WDIR}Remove-Item -LiteralPath {} -Force -ErrorAction SilentlyContinue\n", fs.join(",")))
}
#[cfg_attr(not(unix), allow(dead_code))]
/// what send runs on a machine after its tokens: kit claude-token hit --all there, the restarts in this ssh session (Windows'
/// sshd ends what a session started with it: a restart left in the background there dies, its lock left; KIT_RELAUNCH_WAIT,
/// relaunch.rs). On sh: kit where install.sh puts it (no ~/.local/bin in a non-interactive ssh's PATH)
fn after_send(win: bool) -> String {
    if win {
        ps_cmd("$env:KIT_RELAUNCH_WAIT = '1'\nkit claude-token hit --all\n")
    } else {
        "KIT_RELAUNCH_WAIT=1 \"$HOME/.local/bin/kit\" claude-token hit --all".into()
    }
}
#[cfg_attr(not(unix), allow(dead_code))]
const RDIR: &str = "\"$HOME/.config/agentkit/secret\"";

#[cfg_attr(not(unix), allow(dead_code))]
/// secret/claude-oauth-N := T: the folder 700 (not a link), the file 600 through a temporary one renamed
fn store(conf: &Path, n: u32, t: &[u8]) -> std::io::Result<()> {
    let d = conf.join("secret");
    if std::fs::symlink_metadata(&d).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(std::io::Error::other(format!("{} 是連結，kit 不寫進去", d.display())));
    }
    crate::nf::create_dir_all(&d)?;
    let tmp = d.join(format!(".claude-oauth-{n}.{}", std::process::id()));
    let _ = crate::nf::remove_file(&tmp);
    let mut o = crate::nf::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        crate::nf::set_permissions(&d, std::fs::Permissions::from_mode(0o700))?;
        o.mode(0o600);
    }
    let r = o.open(&tmp).and_then(|mut f| std::io::Write::write_all(&mut f, &cat(&[t, b"\n"]))).and_then(|_| crate::nf::rename(&tmp, file(conf, n)));
    if r.is_err() {
        let _ = crate::nf::remove_file(&tmp);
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
                let who = name_get(&sh.conf, n).map_or(String::new(), |x| format!("{x}，"));
                let u = usage_words(&sh.conf, n, sh.now());
                let u = if u.is_empty() { String::new() } else { format!("；{u}") };
                say(&format!("第 {n} 份：有，{who}sha256 前 8 碼 {}，存了 {days} 天{old}{u}{}", sha8(&t), if cur == Some(n) { "　← 在用" } else { "" }));
            }
            let at = |t| crate::sh::date_at(t, "+%m/%d %H:%M").unwrap_or_default();
            if let Some((dry, back)) = cur.and_then(|c| runs_dry(&sh.conf, &have(&sh.conf), c, sh.now())) {
                say(&format!("照最近的用量，約 {} 全部用完；最早 {} 才有一份能再用，中間 Claude 的格都會停", at(dry), at(back)));
            }
            // (#1362) only said where some tab has it the other way
            let old = crate::claude_pipe::in_env(&sh);
            if !old.is_empty() && !sh.office_get("claude_token.pipe").is_empty() {
                say(&format!("登入還放在環境變數的格（舊做法，重開後才換）：{}", String::from_utf8_lossy(&old.join("、".as_bytes()))));
            }
            for (t, why, cut) in crate::relaunch::left(&sh) {
                say(&format!("{}：{}：{why}", if cut { "額度滿停下、還沒接著做" } else { "沒停，等它做完手上的就換" }, String::from_utf8_lossy(&t)));
            }
            // (#601 action 93, t10v) the folder's and each slot's mode, so no one has to measure them (never the contents)
            #[cfg(unix)]
            {
                use std::os::unix::fs::{MetadataExt, PermissionsExt};
                let me = std::fs::metadata(&sh.conf).map(|m| m.uid()).ok();
                let one = |p: &Path, want: u32| {
                    let m = std::fs::symlink_metadata(p).ok()?;
                    if m.file_type().is_symlink() {
                        return Some("是連結 ✗".to_string());
                    }
                    let md = m.permissions().mode() & 0o777;
                    Some(if md == want && Some(m.uid()) == me { format!("{md:o}") } else { format!("{md:o} ✗（應是 {want:o}、擁有者是這個帳號）") })
                };
                if let Some(d) = one(&sh.conf.join("secret"), 0o700) {
                    let f: Vec<String> = SLOTS.iter().filter_map(|&n| one(&file(&sh.conf, n), 0o600).map(|x| format!("第 {n} 份 {x}"))).collect();
                    say(&format!("權限：secret 目錄 {d}{}", if f.is_empty() { String::new() } else { format!("；{}", f.join("、")) }));
                }
            }
            let m = machines(&sh);
            say(&format!("送到：{}（office.conf 的 claude_token.send=）", if m.is_empty() { "不送別台".into() } else { String::from_utf8_lossy(&m.join(&b' ')).into_owned() }));
            0
        }
        Some(b"check") if a.len() == 1 => check(&sh),
        Some(b"here") if a.len() == 1 || (a.len() == 2 && a[1] == b"--files") => crate::claude_pipe::here(&sh.conf, a.len() == 2, &say),
        Some(b"name") if a.len() == 3 => {
            let n = match a[1] {
                b"1" | b"2" | b"3" => (a[1][0] - b'0') as u32,
                _ => return die("用法：kit claude-token name 1|2|3 <名字或 email>"),
            };
            let v = String::from_utf8_lossy(a[2]).trim().to_string();
            if v.is_empty() || v.len() > 200 || v.chars().any(char::is_control) {
                return die("名字要一行、200 字以內");
            }
            name_set(&sh.conf, n, &v);
            say(&format!("kit：第 {n} 份叫「{v}」"));
            0
        }
        Some(b"use") if a.len() == 2 => {
            let n = match a[1] {
                b"1" | b"2" | b"3" => (a[1][0] - b'0') as u32,
                _ => return die("用法：kit claude-token use 1|2|3"),
            };
            if read(&sh.conf, n).is_none() {
                return die(&format!("這台沒有第 {n} 份（kit claude-token status 看有哪幾份）"));
            }
            st_set(&sh.conf, "current", n as i64);
            st_set(&sh.conf, "held", n as i64); // (the patrol leaves it only when it is full: review 4aef508)
            say(&format!("kit：Claude 用第 {n} 份 token（巡邏用到滿才換走）；{}", restart(&sh, n, &[])));
            0
        }
        Some(b"next") if a.len() == 1 => {
            let cur = current(&sh.conf);
            let Some(n) = pick_next(&have(&sh.conf), cur, |_| false, |_| 0) else { return die("沒有別份 token 可以換（kit claude-token status 看有哪幾份）") };
            st_set(&sh.conf, "current", n as i64);
            st_rm(&sh.conf, "held"); // (a use N before: by hand again, the patrol's to move as usual; review 1698bbaf)
            let q = restart(&sh, n, &[]);
            say(&format!("kit：Claude 換到第 {n} 份 token；{q}"));
            0
        }
        Some(b"omp") if a.len() == 1 => {
            if crate::sh::in_path("omp").is_none() {
                return die("這台沒有 omp");
            }
            if !omp_on(&sh) {
                return die("Claude 登入沒有交給 omp：Anthropic 規定訂閱的登入只給 Claude Code 和它自己的程式用，用在別的工具可能被停帳號。要站長決定，他答應後才在 office.conf 寫 claude_token.omp=yes");
            }
            say(&to_omp(&sh.conf, sh.now()).unwrap_or_else(|| "kit：omp 已經有這台每一份 Claude 登入".into()));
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
                let _ = crate::nf::remove_file(file(&sh.conf, n));
                for x in ["made", "full", "asked", "usage", "name", "omp"] {
                    st_rm(&sh.conf, &format!("{x}-{n}"));
                }
                st_set(&sh.conf, &format!("revoked-{n}"), sh.now()); // (a signed yes before this no longer counts)
            }
            let fs: Vec<String> = ns.iter().map(|n| format!("claude-oauth-{n}")).collect();
            say(&format!("kit：刪掉這台的第 {} 份", ns.iter().map(u32::to_string).collect::<Vec<_>>().join("、")));
            #[cfg(unix)]
            for m in machines(&sh) {
                let ms = String::from_utf8_lossy(&m).into_owned();
                let rm = |o: B| if is_windows(&o) { win_rm(&fs) } else { format!("rm -f {}", fs.iter().map(|f| format!("{RDIR}/{f}")).collect::<Vec<_>>().join(" ")) };
                match place(&sh, &m).and_then(|w| ssh(&sh, &m, w.as_ref(), "echo $env:OS %OS%", b"").and_then(|o| ssh(&sh, &m, w.as_ref(), &rm(o), b""))) {
                    Ok(_) => say(&format!("kit：刪掉 {ms} 的")),
                    Err(e) => say(&format!("kit：沒刪到 {ms} 的：{e}；到那台跑 kit claude-token revoke 再刪一次")),
                }
            }
            let _ = fs;
            // (#601 action 64, t10v) omp keeps its own copy (to_omp), which kit does not delete
            if crate::sh::in_path("omp").is_some() {
                say("kit：omp 自己也存了一份（kit 給的），kit 刪不到：在 omp 裡把那個帳號的登入登出；撤銷之後 omp 第一次被拒也會自己登出");
            }
            say("kit：檔案刪了，token 本身還有效：到 claude.ai 的設定裡把它撤銷（登入那個帳號，設定裡的 Claude Code／OAuth token），才真的不能用");
            0
        }
        Some(b"hit") if a.len() == 2 && a[1] == b"--hook" => {
            let mut hin = Vec::new();
            let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut hin);
            let tab = [crate::hooks::env("KIT_TAB"), crate::hooks::env("HC_TERMINAL_ID")].into_iter().find(|t| !t.is_empty()).unwrap_or_default();
            if limit_err(&hin) && crate::agents::tab_bad(&tab).is_none() {
                if let Ok(me) = std::env::current_exe() {
                    hit_bg(&me, &tab);
                }
            }
            say("{}");
            0
        }
        Some(b"keep") if a.len() == 1 => {
            crate::relaunch::keep(&sh);
            0
        }
        Some(b"hit") if a.len() == 2 && a[1] == b"--all" => {
            if let Some(m) = hit_all(&sh) {
                say(&m);
            }
            0
        }
        Some(b"hit") if a.len() == 2 => match crate::agents::tab_bad(a[1]) {
            Some(m) => die(&String::from_utf8_lossy(&m)),
            None => {
                hit(&sh, a[1]);
                0
            }
        },
        Some(b"send") => match slot(&a[1..]) {
            Err(c) => c,
            Ok(s) => send_cmd(&sh, s),
        },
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

/// what one small request with a token found: its account's organization (first 8), and each window's (5h, 7d) use in % and
/// reset time (Anthropic's anthropic-ratelimit-unified-* headers)
pub(crate) struct Probe {
    pub org: String,
    pub win: Vec<(&'static str, f64, Option<i64>)>,
    /// allowed, allowed_warning, rejected (at its limit), and when the limit it names resets
    pub status: String,
    pub reset: Option<i64>,
    /// the account is refused as a whole (its subscription over, unpaid, the token revoked), not at a limit: Anthropic's words
    pub no: Option<String>,
}
/// curl with token T and the rest of its config REST (url, what to send) on its stdin, never argv: its output with headers (-i)
fn curl(t: &[u8], rest: &[u8]) -> Result<String, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let conf = cat(&[b"header = \"Authorization: Bearer ", t, b"\"\nheader = \"anthropic-version: 2023-06-01\"\nheader = \"anthropic-beta: oauth-2025-04-20\"\n", rest]);
    let mut ch = Command::new("curl").args(["-sS", "-i", "--max-time", "30", "-K", "-"]).env_remove(ENV)
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("curl 開不起來：{e}"))?;
    if let Some(mut i) = ch.stdin.take() {
        let _ = i.write_all(&conf);
    }
    let o = ch.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("curl 失敗").chars().take(160).collect());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}
/// the email of the account whose organization is ORG, when it is the one Claude's /login is (its .claude.json): a token
/// itself cannot read its account (setup-token's are for inference only)
fn email_of(org: &str) -> Option<String> {
    let ps = crate::sync_files::Paths::from_env();
    let d = crate::json::Doc::parse(&crate::nf::read(p(&ps.claude_json)).ok()?).ok()?;
    let g = |k: &[u8]| -> String { String::from_utf8_lossy(&d.get(k, b"").unwrap_or_default()).trim().trim_matches('"').to_string() };
    let e = g(b"oauthAccount.emailAddress");
    (!org.is_empty() && g(b"oauthAccount.organizationUuid") == org && e.contains('@') && e.len() < 200).then_some(e)
}
/// the request: one token of Haiku asked
fn probe(t: &[u8]) -> Result<Probe, String> {
    let body = r#"{"model":"claude-haiku-4-5","max_tokens":1,"system":"You are Claude Code, Anthropic's official CLI for Claude.","messages":[{"role":"user","content":"hi"}]}"#;
    said(&curl(t, &cat(&[b"url = \"https://api.anthropic.com/v1/messages\"\nheader = \"content-type: application/json\"\ndata = \"", body.replace('"', "\\\"").as_bytes(), b"\"\n"]))?)
}
/// what Anthropic's answer OUT (its headers and body) says of the token's account
fn said(out: &str) -> Result<Probe, String> {
    let (head, rest) = out.split_once("\r\n\r\n").or_else(|| out.split_once("\n\n")).unwrap_or((out, ""));
    let h = |k: &str| head.lines().find_map(|l| { let (n, v) = l.split_once(':')?; n.trim().eq_ignore_ascii_case(k).then(|| v.trim().to_string()) });
    let code = head.lines().next().unwrap_or("").split(' ').nth(1).unwrap_or("").to_string();
    let org = h("anthropic-organization-id").unwrap_or_default();
    // (a token that is no good, revoked: 401 with no organization named)
    let no = refused(&code, rest);
    if org.is_empty() && no.is_none() {
        let why: String = rest.chars().filter(|c| !c.is_control()).take(160).collect();
        return Err(format!("HTTP {code}，回應沒有帳號資訊：{why}"));
    }
    // (a window not in use now has no headers: Anthropic gave 7d alone on 12/18)
    let win = ["5h", "7d"].into_iter().filter_map(|k| {
        let u = h(&format!("anthropic-ratelimit-unified-{k}-utilization"))?.parse::<f64>().ok()? * 100.0;
        Some((k, u, h(&format!("anthropic-ratelimit-unified-{k}-reset")).and_then(|v| v.parse::<i64>().ok())))
    }).collect();
    let reset = h("anthropic-ratelimit-unified-reset").and_then(|v| v.parse::<i64>().ok());
    // (429 of another kind, 5xx: no use in it, so it says nothing of the account)
    if no.is_none() && code != "200" && h("anthropic-ratelimit-unified-status").is_none() {
        return Err(format!("HTTP {code}，回應沒有用量"));
    }
    Ok(Probe { org, win, status: h("anthropic-ratelimit-unified-status").unwrap_or_default(), reset, no })
}
/// an answer CODE BODY that says no to the account itself: 401, 402, 403 (429 is a limit, 5xx Anthropic's own trouble): its words
fn refused(code: &str, body: &str) -> Option<String> {
    let m = crate::hooks::str_of(b"message", body.as_bytes());
    ["401", "402", "403"].contains(&code).then(|| format!("HTTP {code} {}", String::from_utf8_lossy(&m).chars().filter(|c| !c.is_control()).take(160).collect::<String>()))
}
/// (jay 12/18「codex/omp都要考慮好」) omp keeps Claude logins of its own and uses them before any variable (tried 12/18), and
/// at a usage limit moves to the next one it keeps by itself: each slot here given to omp's store too (omp auth import, the
/// JSON on its stdin, never argv), once a token (claude-token/omp-N: its sha256's first 8 hex as a number); what is said,
/// none when nothing new. shortcut: a revoked slot stays in omp until omp signs it out at its first refusal
pub(crate) fn to_omp(conf: &Path, now: i64) -> Option<String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let omp = crate::sh::in_path("omp")?;
    let (mut cr, mut give) = (Vec::new(), Vec::new());
    for n in SLOTS {
        let Some(t) = read(conf, n) else { continue };
        let id = i64::from_str_radix(&sha8(&t), 16).unwrap_or(0);
        if st_get(conf, &format!("omp-{n}")) == Some(id) {
            continue;
        }
        let em = name_get(conf, n).map_or(String::new(), |e| format!(", \"email\": {}", String::from_utf8_lossy(&crate::sh::json_s(e.as_bytes()))));
        // (valid(): sk-ant-oat, letters, digits, - and _ only: nothing to escape; a setup-token has no refresh, a year's life)
        cr.push(format!("{{\"provider\": \"anthropic\", \"credential\": {{\"type\": \"oauth\", \"access\": \"{}\", \"refresh\": \"\", \"expires\": {}{em}}}}}", String::from_utf8_lossy(&t), (now + 365 * 86400) * 1000));
        give.push((n, id));
    }
    if give.is_empty() {
        return None;
    }
    let ns = give.iter().map(|g| g.0.to_string()).collect::<Vec<_>>().join("、");
    let j = format!("{{\"version\": 1, \"credentials\": [{}]}}", cr.join(", "));
    let run = || -> Result<(), String> {
        let mut ch = Command::new(omp).args(["auth", "import", "-"]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        ch.stdin.take().ok_or("沒有 stdin")?.write_all(j.as_bytes()).map_err(|e| e.to_string())?;
        let o = ch.wait_with_output().map_err(|e| e.to_string())?;
        // (what omp said, its first line; a line with a token in it never)
        let e = String::from_utf8_lossy(&o.stderr).lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(160).collect::<String>();
        if o.status.success() { Ok(()) } else { Err(if e.contains("sk-ant") { format!("omp 結束碼 {:?}", o.status.code()) } else { e }) }
    };
    Some(match run() {
        Ok(()) => {
            for (n, id) in give {
                st_set(conf, &format!("omp-{n}"), id);
            }
            st_rm(conf, "omp-fail");
            omp_private();
            format!("kit：omp 也用第 {ns} 份 Claude 登入了（omp 用到額度滿會自己換下一份）")
        }
        Err(e) => {
            st_set(conf, "omp-fail", now); // (the patrol: again a day later, not each round)
            format!("kit：第 {ns} 份 Claude 登入給 omp 沒成功：{e}")
        }
    })
}
/// (#601 action 64, t10v) omp's store (~/.omp/agent) now holds the tokens too: this account's alone, as omp makes it (0700);
/// one opened wider is closed again. Windows: the user profile's ACL, as kit's own secret folder
fn omp_private() {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let Some(h) = std::env::var_os("HOME") else { return };
        let d = Path::new(&h).join(".omp/agent");
        if let Ok(m) = std::fs::symlink_metadata(&d) {
            if m.is_dir() && m.permissions().mode() & 0o077 != 0 {
                let _ = crate::nf::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
            }
        }
    }
}
/// (#1362) omp is given the Claude logins only where office.conf says claude_token.omp=yes: Anthropic keeps a subscription's login
/// to its own programs, and may stop an account used in another. Jay's to say, not an install of omp's
fn omp_on(sh: &Sh) -> bool {
    sh.office_get("claude_token.omp") == b"yes"
}
/// the patrol's turn to give omp the slots: not within a day of a failed try
pub(crate) fn omp_due(sh: &Sh, now: i64) -> bool {
    omp_on(sh) && st_get(&sh.conf, "omp-fail").is_none_or(|t| now - t >= 86400)
}
/// claude-token/NAME := TEXT, only this account reads it (an email, use: t10v 12/18): the folder 700, the file 600 through a
/// temporary one renamed
fn put_private(conf: &Path, name: &str, text: &str) {
    let d = conf.join("claude-token");
    let t = d.join(format!(".{name}.tmp"));
    let mut o = crate::nf::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        o.mode(0o600);
        let _ = crate::nf::create_dir_all(&d).and_then(|_| crate::nf::set_permissions(&d, std::fs::Permissions::from_mode(0o700)));
    }
    // (Windows: no modes; the profile folder's ACL keeps it to the account)
    let _ = crate::nf::create_dir_all(&d);
    let _ = crate::nf::remove_file(&t);
    let _ = o.open(&t).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes())).and_then(|_| crate::nf::rename(&t, d.join(name)));
}
/// (#601) slot N's use as last asked, claude-token/usage-N: "<at>\t<status>\t<reset>\t<5h %>\t<5h reset>\t<7d %>\t<7d reset>"
/// ("-": none; a request that failed: the last answer kept, its time now, so it is tried again after USAGE_EVERY and one
/// failure moves no tab (review 9268e3a)). An account refused as a whole: "refusing" with the last answer's use, "refused" when it
/// is so again a minute or more later (one 403 moves no tab either) or it was at its limit already
fn usage_put(conf: &Path, n: u32, now: i64, p: Option<&Probe>) {
    if p.is_none() {
        if let Some(mut f) = usage_get(conf, n) {
            f[0] = now.to_string();
            return put_private(conf, &format!("usage-{n}"), &(f.join("\t") + "\n"));
        }
    }
    if p.is_some_and(|p| p.no.is_some()) {
        let mut f = usage_get(conf, n).unwrap_or_else(|| vec!["-".into(); 7]);
        if f[1] == "refusing" && f[0].parse::<i64>().is_ok_and(|at| now - at < 60) {
            return; // (kit claude-token check right after the patrol's: the same trouble seen twice)
        }
        f[1] = if f[1] == "refusing" || spent(conf, n, now) { "refused" } else { "refusing" }.into();
        f[0] = now.to_string();
        return put_private(conf, &format!("usage-{n}"), &(f.join("\t") + "\n"));
    }
    let o = |x: Option<String>| x.unwrap_or_else(|| "-".into());
    let w = |k: &str| p.and_then(|p| p.win.iter().find(|x| x.0 == k)).map(|x| (format!("{:.1}", x.1), o(x.2.map(|r| r.to_string()))));
    let [w5, w7] = ["5h", "7d"].map(|k| w(k).unwrap_or(("-".into(), "-".into())));
    let row = format!("{now}\t{}\t{}\t{}\t{}\t{}\t{}\n", o(p.map(|p| p.status.clone()).filter(|s| !s.is_empty())), o(p.and_then(|p| p.reset).map(|r| r.to_string())), w5.0, w5.1, w7.0, w7.1);
    put_private(conf, &format!("usage-{n}"), &row);
}
/// slot N's usage-N fields (7), none kept: none
fn usage_get(conf: &Path, n: u32) -> Option<Vec<String>> {
    let s = crate::nf::read_to_string(conf.join("claude-token").join(format!("usage-{n}"))).ok()?;
    let f: Vec<String> = s.trim_end().split('\t').map(str::to_string).collect();
    (f.len() == 7).then_some(f)
}
/// slot N at its limit at NOW: a Claude stopped at it in the last FULL_FOR (marked), or as last asked: Anthropic said
/// rejected, or a window NEAR_FULL, until that resets. (#809, 12/20: Claude stopped at 99% of the week, a patrol that counted
/// only 100% put the slot back a second after the hook had left it, and its cells restarted onto it) stopped at it in this
/// 7-day window, that window REFUSED_AT or more: until it resets too. An account refused as a whole: until it answers again
fn spent(conf: &Path, n: u32, now: i64) -> bool {
    if marked(conf, n, now) || refused_now(conf, n) {
        return true;
    }
    let Some(f) = usage_get(conf, n) else { return false };
    let num = |i: usize| f[i].parse::<f64>().ok();
    let later = |i: usize| num(i).is_some_and(|r| r as i64 > now);
    let week = later(6) && num(5).is_some_and(|u| u >= REFUSED_AT) && num(6).zip(st_get(conf, &format!("full-{n}"))).is_some_and(|(r, t)| t > r as i64 - 7 * 86400);
    week || (f[1] == "rejected" && later(2)) || [(3, 4), (5, 6)].iter().any(|&(u, r)| num(u).is_some_and(|u| u >= NEAR_FULL) && later(r))
}
/// slot N's account was refused as a whole when last asked, twice in a row (usage_put)
fn refused_now(conf: &Path, n: u32) -> bool {
    usage_get(conf, n).is_some_and(|f| f[1] == "refused")
}
const REFUSED: &str = "Anthropic 不收這個帳號（訂閱到期、付款沒過，或登入被撤銷）";
/// slot N's 7-day window's reset as last asked, still ahead of NOW; none: i64::MAX (the last to use up)
fn reset7(conf: &Path, n: u32, now: i64) -> i64 {
    usage_get(conf, n).and_then(|f| f[6].parse::<i64>().ok()).filter(|&r| r > now).unwrap_or(i64::MAX)
}
/// the patrol's, each round: the slots not asked for USAGE_EVERY asked (at once); then the slot in use left for another not
/// spent when it is spent, or when the other's 7-day window resets over an hour sooner (its use would be lost: jay 12/18 「快到
/// 日期的帳號用滿 100% 再切」): this machine moved to it and its Claude tabs on auto queued. What is said
pub(crate) fn watch(sh: &Sh) -> Option<String> {
    let now = sh.now();
    let have = have(&sh.conf);
    let due: Vec<(u32, B)> = have.iter().filter(|&&n| usage_get(&sh.conf, n).and_then(|f| f[0].parse::<i64>().ok()).is_none_or(|at| now - at >= USAGE_EVERY))
        .filter_map(|&n| Some((n, read(&sh.conf, n)?))).collect();
    let conf: &Path = &sh.conf;
    let was: Vec<u32> = have.iter().copied().filter(|&n| refused_now(conf, n)).collect();
    std::thread::scope(|s| {
        for (n, t) in &due {
            s.spawn(move || usage_put(conf, *n, now, probe(t).ok().as_ref()));
        }
    });
    // (12/26: a slot whose subscription was over looked like one never used, the next to move to)
    let no: Vec<String> = have.iter().filter(|&&n| refused_now(conf, n) && !was.contains(&n)).map(|n| format!("Claude 第 {n} 份不能用了：{REFUSED}，不會換過去")).collect();
    let mv = watch_move(sh, &have, now);
    let said: Vec<String> = no.into_iter().chain(mv).collect();
    (!said.is_empty()).then(|| said.join("；"))
}
/// watch's move off the slot in use, by the use just asked
fn watch_move(sh: &Sh, have: &[u32], now: i64) -> Option<String> {
    let conf: &Path = &sh.conf;
    let cur = current(&sh.conf)?;
    pace_put(conf, cur, now);
    let key = |n| reset7(&sh.conf, n, now);
    let n = pick_next(have, Some(cur), |n| spent(&sh.conf, n, now), key)?;
    let why = if refused_now(conf, cur) {
        format!("Claude 第 {cur} 份不能用")
    } else if spent(&sh.conf, cur, now) {
        format!("Claude 第 {cur} 份用量滿了")
    } else if key(n).saturating_add(3600) < key(cur) && st_get(&sh.conf, "held") != Some(cur as i64) {
        format!("Claude 第 {n} 份比在用的第 {cur} 份先重置，先把它用完")
    } else {
        return None;
    };
    st_set(&sh.conf, "current", n as i64);
    st_rm(&sh.conf, "held");
    Some(format!("{why}，換到第 {n} 份；{}", restart(sh, n, &[])))
}
/// (#492, 12/20: two slots full, the third at 14% and 2.5% an hour, seen only by hand) the slot in use's 7-day use over the last
/// PACE_FOR, claude-token/pace: a line "<n>\t<at>\t<%>" each time the patrol has a new one; another slot, or less used than
/// before (its window reset): begun again
fn pace_put(conf: &Path, n: u32, now: i64) {
    let Some((at, u)) = usage_get(conf, n).and_then(|f| Some((f[0].parse::<i64>().ok()?, f[5].parse::<f64>().ok()?))) else { return };
    let mut v = pace_get(conf, n);
    if v.last().is_some_and(|l| l.0 >= at) {
        return;
    }
    if v.last().is_some_and(|l| l.1 > u) {
        v.clear();
    }
    v.retain(|l| now - l.0 <= PACE_FOR);
    v.push((at, u));
    put_private(conf, "pace", &v.iter().map(|l| format!("{n}\t{}\t{}\n", l.0, l.1)).collect::<String>());
}
fn pace_get(conf: &Path, n: u32) -> Vec<(i64, f64)> {
    let s = crate::nf::read_to_string(conf.join("claude-token/pace")).unwrap_or_default();
    s.lines().filter_map(|l| {
        let mut f = l.split('\t');
        (f.next()?.parse::<u32>().ok()? == n).then_some(())?;
        Some((f.next()?.parse().ok()?, f.next()?.parse().ok()?))
    }).collect()
}
/// CUR the last slot with use left: when it is used up at its pace (an hour of it or more, 2% or more), and when the first slot
/// can be used again (free_at); another slot has use left, too little known, or one is back by then: none
fn runs_dry(conf: &Path, have: &[u32], cur: u32, now: i64) -> Option<(i64, i64)> {
    if spent(conf, cur, now) || have.iter().any(|&n| n != cur && !spent(conf, n, now)) {
        return None;
    }
    let v = pace_get(conf, cur);
    let (a, b) = (v.first()?, v.last()?);
    let (dt, du) = (b.0 - a.0, b.1 - a.1);
    if dt < 3600 || du < 2.0 {
        return None;
    }
    let dry = (b.0 + ((100.0 - b.1) * dt as f64 / du) as i64).max(now);
    let back = have.iter().filter_map(|&n| if n == cur { Some(reset7(conf, n, now)).filter(|&r| r != i64::MAX) } else { free_at(conf, n, now) }).min()?;
    (dry < back).then_some((dry, back))
}
/// when slot N, at its limit at NOW, is not any more: the first of its windows' resets and its mark's end at which spent() says so
fn free_at(conf: &Path, n: u32, now: i64) -> Option<i64> {
    let f = usage_get(conf, n);
    let mut v: Vec<i64> = [2, 4, 6].iter().filter_map(|&i| f.as_ref()?[i].parse().ok()).chain(st_get(conf, &format!("full-{n}")).map(|t| t + FULL_FOR)).collect();
    v.sort_unstable();
    v.into_iter().find(|&t| t > now && !spent(conf, n, t))
}
/// status --json's use of slot N: "five_h", "seven_d" ({"pct", "resets"} or null), "limited", "seen" (when asked, or null), "refused" (true: the account
/// is refused as a whole, not at a limit; else left out)
fn usage_json(conf: &Path, n: u32, now: i64) -> String {
    let Some(f) = usage_get(conf, n) else { return "\"five_h\": null, \"seven_d\": null, \"limited\": false, \"seen\": null".into() };
    let w = |u: usize, r: usize| match f[u].parse::<f64>() {
        Ok(p) => format!("{{\"pct\": {}, \"resets\": {}}}", p.round() as i64, f[r].parse::<i64>().map_or("null".into(), |r| r.to_string())),
        Err(_) => "null".into(),
    };
    let no = if f[1] == "refused" { ", \"refused\": true" } else { "" };
    format!("\"five_h\": {}, \"seven_d\": {}, \"limited\": {}, \"seen\": {}{no}", w(3, 4), w(5, 6), spent(conf, n, now), f[0].parse::<i64>().map_or("null".into(), |a| a.to_string()))
}

/// slot N's account as jay knows it (claude-token/name-N: its email, read from Anthropic or given by kit claude-token name; this
/// machine and the ones a token goes to only, never git or a card)
fn name_get(conf: &Path, n: u32) -> Option<String> {
    Some(crate::nf::read_to_string(conf.join("claude-token").join(format!("name-{n}"))).ok()?.trim().to_string()).filter(|x| !x.is_empty())
}
fn name_set(conf: &Path, n: u32, v: &str) {
    put_private(conf, &format!("name-{n}"), &format!("{v}\n"));
}
/// slot N's use as last asked, in words: "7 天 96%（12/23 14:00 重置）　5 小時 …　已滿"; none asked: ""
fn usage_words(conf: &Path, n: u32, now: i64) -> String {
    let Some(f) = usage_get(conf, n) else { return String::new() };
    let mut w: Vec<String> = [("5 小時", 3, 4), ("7 天", 5, 6)].iter().filter_map(|&(k, u, r)| {
        let u: f64 = f[u].parse().ok()?;
        let r = f[r].parse::<i64>().ok().and_then(|r| crate::sh::date_at(r, "+%m/%d %H:%M")).map_or(String::new(), |r| format!("（{r} 重置）"));
        Some(format!("{k} {u:.0}%{r}"))
    }).collect();
    if f[1] == "refused" {
        w.push(format!("不能用：{REFUSED}"));
    } else if spent(conf, n, now) {
        w.push("已滿".into());
    }
    // (asked every USAGE_EVERY: older, no one asks here, or Anthropic does not answer)
    if let Some(m) = f[0].parse::<i64>().ok().map(|at| (now - at) / 60).filter(|&m| m >= 15) {
        w.push(format!("（{m} 分鐘前查的）"));
    }
    w.join("　")
}

/// kit claude-token check: each slot's account (organization) and use, said; slots on one account named
fn check(sh: &Sh) -> i32 {
    let say = |m: &str| put(false, format!("{m}\n").as_bytes());
    let mut orgs: Vec<(u32, String)> = Vec::new();
    for n in SLOTS {
        let Some(t) = read(&sh.conf, n) else {
            say(&format!("第 {n} 份：沒有"));
            continue;
        };
        let got = probe(&t);
        usage_put(&sh.conf, n, sh.now(), got.as_ref().ok());
        if let Some(e) = got.as_ref().ok().filter(|_| name_get(&sh.conf, n).is_none()).and_then(|p| email_of(&p.org)) {
            name_set(&sh.conf, n, &e);
        }
        let who = name_get(&sh.conf, n).map_or(String::new(), |x| format!("{x}，"));
        match got {
            Err(e) => say(&format!("第 {n} 份（{who}sha256 前 8 碼 {}）：查不到：{e}", sha8(&t))),
            Ok(p) => {
                let w: Vec<String> = p.win.iter().map(|(k, u, r)| {
                    let name = if *k == "5h" { "5 小時" } else { "7 天" };
                    let r = r.and_then(|r| crate::sh::date_at(r, "+%m/%d %H:%M")).map_or(String::new(), |r| format!("（{r} 重置）"));
                    format!("{name} {u:.0}%{r}")
                }).collect();
                let full = p.no.as_ref().map_or(if p.status == "rejected" { "　已滿".to_string() } else { String::new() }, |m| format!("不能用：{m}"));
                say(&format!("第 {n} 份（{who}sha256 前 8 碼 {}）：帳號 org {}　{}{full}", sha8(&t), p.org.chars().take(8).collect::<String>(), w.join("　")));
                if !p.org.is_empty() {
                    orgs.push((n, p.org));
                }
            }
        }
    }
    let mut same = Vec::new();
    for (i, a) in orgs.iter().enumerate() {
        for b in &orgs[i + 1..] {
            if a.1 == b.1 {
                same.push(format!("第 {} 份和第 {} 份", a.0, b.0));
            }
        }
    }
    match (orgs.len(), same.is_empty()) {
        (0, _) => say("一份都沒查到"),
        (k, true) => say(&format!("查到的 {k} 份是 {k} 個不同的帳號")),
        (_, false) => say(&format!("同一個帳號：{}（換到另一份不會多額度：到那個帳號以外的帳號重跑 kit claude-token setup --slot N）", same.join("、"))),
    }
    if same.is_empty() && !orgs.is_empty() { 0 } else { 1 }
}

/// kit claude-token setup's: claude setup-token in kit's own pty (never on a screen: what it prints is not shown, only its
/// web address), the token caught, kept, sent
/// kit claude-token send [--slot N]: this machine's slots (N, else all) sent to machines() again
#[cfg(not(unix))]
fn send_cmd(_: &Sh, _: Option<u32>) -> i32 {
    put(true, "kit: kit claude-token send 只在 Mac、Linux 跑（Windows 那台不放出 token）\n".as_bytes());
    1
}
#[cfg(unix)]
fn send_cmd(sh: &Sh, n: Option<u32>) -> i32 {
    let ts: Vec<(u32, B)> = n.map_or(SLOTS.to_vec(), |n| vec![n]).into_iter().filter_map(|n| Some((n, read(&sh.conf, n)?))).collect();
    if ts.is_empty() {
        put(true, "kit: 這台沒有可以送的 Claude token（kit claude-token status 看有哪幾份）\n".as_bytes());
        return 1;
    }
    if machines(sh).is_empty() {
        put(true, "kit: office.conf 的 claude_token.send= 是「-」，不送別台\n".as_bytes());
        return 1;
    }
    send(sh, &ts, &|m| put(true, format!("kit：{m}\n").as_bytes()));
    0
}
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
    let log = crate::nf::read(sh.conf.join("decisions.log")).unwrap_or_default();
    if !approved_in(&log, id.as_bytes(), since, &mut |m, g| crate::pend_ans::pinned_good(m, g)) {
        if !hung(sh, &id) {
            let to = machines(sh).iter().map(|m| String::from_utf8_lossy(m).into_owned()).collect::<Vec<_>>().join("、");
            let q = format!("要你簽：kit 存第 {n} 份 Claude 一年期登入 token（你在瀏覽器選的帳號）到這台 secret/{}；kit 開的 Claude 格從環境變數拿到它", if to.is_empty() { String::new() } else { format!("、送到 {to}") });
            if let Err(e) = ask(&id, &q, "簽了 kit 自己接著開登入頁（在等的那個分頁或終端機），你在瀏覽器按同意") {
                say(&format!("掛不上 {id} 這題：{e}"));
                return 1;
            }
        }
        // (#492 action 140) nobody has to run it again once signed: in a terminal it waits here and goes on; run without one
        // (an agent's Bash) inside Herdr, a tab of its own is opened that does so (the code the web page gives is pasted there)
        use std::io::IsTerminal;
        let waits = || st_get(&sh.conf, &format!("waiting-{n}")).is_some_and(|p| crate::pending::alive(p.to_string().as_bytes()));
        if std::io::stdin().is_terminal() {
            st_set(&sh.conf, &format!("waiting-{n}"), std::process::id() as i64);
            say(&format!("等站長簽 {id}（App 裡按指紋同意）：簽了這裡自己接著開登入頁，最多等 30 分鐘（Ctrl+C 不等）"));
            let t0 = sh.now();
            let ok = loop {
                let log = crate::nf::read(sh.conf.join("decisions.log")).unwrap_or_default();
                if approved_in(&log, id.as_bytes(), since, &mut |m, g| crate::pend_ans::pinned_good(m, g)) {
                    break true;
                }
                if sh.now() - t0 >= SIGN_WAIT {
                    break false;
                }
                std::thread::sleep(std::time::Duration::from_secs(3));
            };
            st_rm(&sh.conf, &format!("waiting-{n}"));
            if !ok {
                say(&format!("30 分鐘沒簽：這次沒存、沒送；簽了再跑一次 kit claude-token setup --slot {n}"));
                return 1;
            }
        } else if waits() {
            say(&format!("等站長簽 {id}：已經有一個 kit claude-token setup --slot {n} 開著在等，簽了它自己接著開登入頁。這次沒存、沒送"));
            return 1;
        } else if let Some(m) = (!std::env::var_os("HC_TERMINAL_ID").unwrap_or_default().is_empty()).then(|| open_tab(n)).flatten() {
            say(&format!("等站長簽 {id}（App 裡按指紋同意）：{m}，簽了它自己接著開登入頁（最多等 30 分鐘）。這次沒存、沒送"));
            return 1;
        } else {
            say(&format!("等站長簽 {id}（App 裡按指紋同意）；簽了再在終端機跑一次 kit claude-token setup --slot {n}（在終端機裡跑的話它會等簽章、簽了自己接著做）。這次沒存、沒送"));
            return 1;
        }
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
    st_rm(&sh.conf, &format!("usage-{n}"));
    st_rm(&sh.conf, &format!("name-{n}"));
    if st_get(&sh.conf, "current").is_none() {
        st_set(&sh.conf, "current", n as i64);
    }
    say(&format!("已存第 {n} 份 Claude token（sha256 前 8 碼 {}）", sha8(&t)));
    send(sh, &[(n, t)], &say);
    say(&format!("之後 kit 開的 Claude 格用第 {} 份登入；開著的格重開才換（kit claude-token status 看）", current(&sh.conf).unwrap_or(n)));
    0
}

/// kit pending add of a question only jay's fingerprint answers (同意／不要), kit's own (no card); THEN what is done once signed
#[cfg(unix)]
fn ask(id: &str, q: &str, then: &str) -> Result<(), String> {
    let o = std::process::Command::new(crate::hooks::kit_exe())
        .args(["pending", "add", "--keep", "--sign", "--id", id, q, "--choice", SIGN_OK, "--choice", "不要", "--no-task", "kit 這台自己的事（#601）", "--then", then])
        .env("QUIET", "1")
        .env_remove(ENV)
        .stdin(std::process::Stdio::null())
        .output();
    match o {
        Ok(o) if o.status.success() => Ok(()),
        o => Err(o.map_or_else(|e| e.to_string(), |o| String::from_utf8_lossy(&o.stderr).trim().to_string())),
    }
}
/// (#601) the question jay signs before tokens go to M (beyond home, the one he first agreed to). Its id has the whole route and
/// what says where its first machine is (OWN) in it: another way there, another host or other host keys need another yes (#945)
#[cfg_attr(not(unix), allow(dead_code))]
fn to_id(m: &[u8], own: Option<&Own>) -> String {
    let h = crate::rootd::hex(&crate::sha::sha256(&cat(&[m, b"\n", own.map_or(b"", |o| &o.sum)])));
    format!("key-claude-token-to-{}-{}", String::from_utf8_lossy(last(m)), &h[..32])
}
/// question ID is up already: here, or on the cards' machine (tasks=, #961: looked for here only, it was asked again and again)
#[cfg(unix)]
fn hung(sh: &Sh, id: &str) -> bool {
    sh.conf.join("notes/pending").join(id).is_file() || (!sh.office_get("tasks").is_empty() && has_id(&crate::task_w::far::far_pend_json(sh), id))
}
/// kit pending --json X has a question ID
#[cfg_attr(not(unix), allow(dead_code))]
fn has_id(x: &[u8], id: &str) -> bool {
    let Ok(d) = crate::json::Doc::parse(x) else { return false };
    let want = format!("\"{id}\"");
    d.leaves().split(|&c| c == b'\n').any(|l| {
        let f: Vec<&[u8]> = l.splitn(4, |&c| c == b'\t').collect();
        f.len() == 4 && f[0] == b"pending" && f[2] == b"id" && f[3] == want.as_bytes()
    })
}
/// tokens may go to M: home as ~/.ssh/config has it, or one jay signed to_id(M) for in LOG after SINCE
#[cfg_attr(not(unix), allow(dead_code))]
fn may_send(m: &[u8], own: Option<&Own>, log: &[u8], since: i64, verify: &mut dyn FnMut(&[u8], &[u8]) -> bool) -> bool {
    (m == b"home" && own.is_none()) || approved_in(log, to_id(m, own).as_bytes(), since, verify)
}
/// the slots' tokens TS sent to each machines(): one not signed for is skipped (its question put up once); a Windows one gets
/// them through PowerShell
#[cfg(unix)]
fn send(sh: &Sh, ts: &[(u32, B)], say: &dyn Fn(&str)) {
    let since = SLOTS.iter().filter_map(|n| st_get(&sh.conf, &format!("revoked-{n}"))).max().unwrap_or(0);
    let log = crate::nf::read(sh.conf.join("decisions.log")).unwrap_or_default();
    for m in machines(sh) {
        let ms = String::from_utf8_lossy(&m).into_owned();
        let own = match place(sh, &m) {
            Ok(o) => o,
            Err(e) => {
                say(&format!("沒送 {ms}：{e}"));
                continue;
            }
        };
        let own = own.as_ref();
        if !may_send(&m, own, &log, since, &mut |x, g| crate::pend_ans::pinned_good(x, g)) {
            let id = to_id(&m, own);
            let at = own.map_or(String::new(), |o| format!("；連到 {}", o.host));
            let q = format!("要你簽：kit 把 Claude 一年期登入 token 也送到 {}（office.conf 的 claude_token.send= 寫了 {ms}{at}），那台 kit 開的 Claude 格額度用完時自己換份", String::from_utf8_lossy(last(&m)));
            let r = if hung(sh, &id) { Ok(()) } else {
                // (the question holds 300 bytes: a long path goes here)
                ask(&id, &q, &own.map_or("簽了 kit 自己送過去".into(), |o| format!("簽了 kit 自己送過去。照 {} 連，這份設定或對方的主機金鑰一改就要重簽", o.path)))
            };
            match r {
                Ok(()) => say(&format!("沒送 {ms}：要站長簽 {id}（App 裡按指紋同意）；簽了跑 kit claude-token send")),
                Err(e) => say(&format!("沒送 {ms}：要站長簽 {id}，題目掛不上：{e}")),
            }
            continue;
        }
        let win = match ssh(sh, &m, own, "echo $env:OS %OS%", b"") {
            Ok(o) => is_windows(&o),
            Err(e) => {
                say(&format!("沒送到 {ms}：{e}；等一下再跑一次 kit claude-token send"));
                continue;
            }
        };
        let mut got = false;
        for (n, t) in ts {
            let f = format!("claude-oauth-{n}");
            match ssh(sh, &m, own, &if win { win_put(&f) } else { put_cmd(&f) }, &cat(&[t, b"\n"])) {
                Ok(_) => {
                    got = true;
                    say(&format!("第 {n} 份送到 {ms} 了"))
                }
                Err(e) => say(&format!("第 {n} 份沒送到 {ms}：{e}；等一下再跑一次 kit claude-token send --slot {n}")),
            }
        }
        // (#601 action 69) its tabs stopped at the limit switched now, not at a limit hit that may never come again
        if got {
            match ssh(sh, &m, own, &after_send(win), b"") {
                Ok(o) => say(&format!("{ms} 停在額度的格：{}", String::from_utf8_lossy(o.trim_ascii()).lines().last().filter(|l| !l.is_empty()).unwrap_or("沒有"))),
                Err(e) => say(&format!("{ms} 停在額度的格沒當場換：{e}（token 已送到；那邊下次額度用完時會換）")),
            }
        }
    }
}

/// (#492 action 140) how long a setup in a terminal waits for jay's signature
#[cfg(unix)]
const SIGN_WAIT: i64 = 30 * 60;
/// a Herdr tab of its own running kit claude-token setup --slot N (it waits for the signature there, then the web page;
/// the code that page gives is pasted in it): what is said, or None (no herdr-app, or it said no)
#[cfg(unix)]
fn open_tab(n: u32) -> Option<String> {
    let app = crate::sh::in_path("herdr-app")?;
    let name = format!("Claude 第 {n} 份登入");
    let o = std::process::Command::new(app)
        .args(["do", "tab.new", "--name", &name, "--argv", &format!(r#"["kit","claude-token","setup","--slot","{n}"]"#)])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    o.status.success().then(|| format!("開了一個 Herdr 分頁「{name}」在等"))
}
/// relaunch.tsv rows for this machine's Claude tabs still running that are not on slot N (only those of HIT among the ones
/// without a slot: on their own /login); what is said
fn restart(sh: &Sh, n: u32, hit: &[B]) -> String {
    let Ok(rd) = crate::nf::read_dir(sh.conf.join("tabs")) else { return "沒有開著的格要重開".into() };
    let (mut rows, mut names) = (B::new(), Vec::new());
    let ns = n.to_string();
    for e in rd.flatten() {
        let id = e.file_name().into_encoded_bytes();
        if id.starts_with(b".") || crate::agents::tab_bad(&id).is_some() {
            continue;
        }
        let (tool, o) = (sh.tab_get(&id, b"tool"), sh.tab_get(&id, b"oauth"));
        let want = if o.is_empty() { hit.contains(&id) || hit.is_empty() } else { o != ns.as_bytes() };
        let pid = if does(&tool, Llm::account_by_kit) && want && fixed(sh, &id).is_none() { crate::relaunch::live_pid(sh, &id) } else { None };
        if let Some(pid) = pid {
            rows.extend_from_slice(&cat(&[&id, b"\tclaude\t", format!("Claude 換到第 {n} 份 token").as_bytes(), b"\t", &pid, b"\n"]));
            names.push(id);
        }
    }
    queue(sh, rows, names, "換到另一份 Claude token")
}
/// ROWS (relaunch.tsv's, of the tabs NAMES) queued: the patrol restarts each when idle (relaunch=ask: a question first); what is said
pub(crate) fn queue(sh: &Sh, rows: B, mut names: Vec<B>, why: &str) -> String {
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
    format!("排了重開 {}（閒著才重開，接回原本的對話）", String::from_utf8_lossy(&l))
}

/// (#601 action 51) the patrol's, each round: a Claude tab running on a slot at its limit that is not the one in use (its own,
/// the choice kept; or any other: #809, none is left behind), queued onto the one in use; one with its own slot running on
/// another while its own is not at its limit, queued back onto its own. Tabs queued for it already are left. What is said
pub(crate) fn pins(sh: &Sh) -> Option<String> {
    let (now, cur) = (sh.now(), current(&sh.conf)?);
    let queued = crate::nf::read(sh.conf.join("relaunch.tsv")).unwrap_or_default();
    let rd = crate::nf::read_dir(sh.conf.join("tabs")).ok()?;
    let (mut away, mut back): (Vec<(B, B)>, Vec<(B, B)>) = (Vec::new(), Vec::new());
    for e in rd.flatten() {
        let id = e.file_name().into_encoded_bytes();
        if id.starts_with(b".") || crate::agents::tab_bad(&id).is_some() {
            continue;
        }
        let (tool, o) = (sh.tab_get(&id, b"tool"), sh.tab_get(&id, b"oauth"));
        let Some(f) = fixed(sh, &id).or_else(|| p(&o).to_str()?.parse().ok()) else { continue };
        if !does(&tool, Llm::account_by_kit) || read(&sh.conf, f).is_none() {
            continue;
        }
        let Some(pid) = crate::relaunch::live_pid(sh, &id) else { continue };
        if crate::relaunch::queued_move(&queued, &id, &pid) {
            continue;
        }
        let r: u32 = p(&o).to_str().and_then(|o| o.parse().ok()).unwrap_or(f); // (the one it runs on)
        if !spent(&sh.conf, f, now) && o != f.to_string().as_bytes() {
            back.push((id, pid));
        } else if spent(&sh.conf, r, now) && r != cur && !spent(&sh.conf, cur, now) {
            away.push((id, pid)); // (its own at its limit, and the one it went to instead since)
        }
    }
    let mut said = Vec::new();
    for (l, n, why) in [(away, cur, "指定的那份用量滿了，先用在用的那份"), (back, 0, "指定的那份重置了，換回")] {
        if l.is_empty() {
            continue;
        }
        let mut rows = B::new();
        for (id, pid) in &l {
            let to = if n == 0 { fixed(sh, id).unwrap_or(cur) } else { n };
            rows.extend_from_slice(&cat(&[id, b"\tclaude\t", format!("Claude 換到第 {to} 份 token（{why}）").as_bytes(), b"\t", pid, b"\n"]));
        }
        said.push(format!("{why}：{}", queue(sh, rows, l.into_iter().map(|x| x.0).collect(), why)));
    }
    (!said.is_empty()).then(|| said.join("；"))
}
/// a tab's own account (tab.tsv claude.account: 1-3), none: auto (the office's one in use)
pub(crate) fn fixed(sh: &Sh, id: &[u8]) -> Option<u32> {
    let t = crate::claude_task::now(sh, id).acc; // (#927 the card's it works on now, before its own)
    if t.is_empty() || !has(sh, &t) { own(sh, id) } else { slot(&t) }
}
/// its own, whatever a card says now
fn own(sh: &Sh, id: &[u8]) -> Option<u32> {
    slot(&sh.tab_get(id, b"claude.account"))
}
fn slot(x: &[u8]) -> Option<u32> {
    match x {
        b"1" => Some(1),
        b"2" => Some(2),
        b"3" => Some(3),
        _ => None,
    }
}
/// the slot N ("1") is set up here; none named: yes
pub(crate) fn has(sh: &Sh, n: &[u8]) -> bool {
    n.is_empty() || std::str::from_utf8(n).ok().and_then(|n| n.parse().ok()).is_some_and(|n| read(&sh.conf, n).is_some())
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
    // (#927) the card's it works on now; back from one: the family it had (claude.back), when it has none of its own
    let t = crate::claude_task::now(sh, id).model;
    let m = if t.is_empty() { model(sh, id) } else { t };
    let m = if m == b"default" { sh.tab_get(id, b"claude.back") } else { m };
    if m.is_empty() {
        vec![]
    } else {
        vec![b"--model".to_vec(), m]
    }
}
/// kit status --json's: "claude_accounts" (each slot: here, days kept; never a token or its sha) and "claude_tabs" (each Claude
/// tab's account, model; talked: when he last typed there, ms, no key before he did)
pub(crate) fn status_json(sh: &Sh) -> B {
    let mut o = B::from(&b",\n  \"claude_accounts\": ["[..]);
    for n in SLOTS {
        let f = file(&sh.conf, n);
        let days = f.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| ((sh.now() - d.as_secs() as i64).max(0) / 86400).to_string());
        let has = days.is_some() && read(&sh.conf, n).is_some();
        let name = name_get(&sh.conf, n).map_or(B::from(&b"null"[..]), |x| crate::sh::json_s(x.as_bytes()));
        o.extend_from_slice(format!("{}{{\"slot\": {n}, \"has\": {has}, \"days\": {}, \"name\": {}, {}}}", if n == 1 { "" } else { ", " }, if has { days.unwrap_or_default() } else { "null".into() }, String::from_utf8_lossy(&name), usage_json(&sh.conf, n, sh.now())).as_bytes());
    }
    let cur = current(&sh.conf).map_or("null".into(), |n| n.to_string());
    o.extend_from_slice(format!("],\n  \"claude_current\": {cur},\n  \"claude_tabs\": {{").as_bytes());
    let mut ids: Vec<B> = crate::nf::read_dir(sh.conf.join("tabs")).map(|r| r.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|i| crate::agents::tab_bad(i).is_none()).collect()).unwrap_or_default();
    ids.sort();
    let mut first = true;
    for id in ids {
        if !does(&sh.tab_get(&id, b"tool"), Llm::account_by_kit) {
            continue;
        }
        let a = own(sh, &id).map_or("auto".into(), |n| n.to_string());
        // (#927) what it runs on now: a card's pick starts from it
        let on = Some(sh.tab_get(&id, b"pid")).filter(|p| !p.is_empty() && crate::pending::alive(p)).map(|p| (crate::claude_model::family(sh, &p), slot(&sh.tab_get(&id, b"oauth"))));
        let on = match on {
            Some((m, s)) if m.is_some() || s.is_some() => format!(", \"on\": {{\"model\": {}, \"account\": {}}}", m.map_or("null".into(), |m| format!("\"{m}\"")), s.map_or("null".into(), |s| format!("\"{s}\""))),
            _ => String::new(),
        };
        let talked = Some(sh.tab_get(&id, b"typed")).filter(|t| crate::sh::digits(t)).map_or(B::new(), |t| cat(&[b", \"talked\": ", &t, b"000"]));
        o.extend_from_slice(&cat(&[if first { b"" } else { b"," }, b"\n    ", &crate::sh::json_s(&id), b": {\"account\": ", &crate::sh::json_s(a.as_bytes()), b", \"model\": ", &crate::sh::json_s(&model(sh, &id)), on.as_bytes(), &talked, b"}"]));
        first = false;
    }
    o.extend_from_slice(if first { b"}" } else { b"\n  }" });
    // (#809) the tabs the usage limit stopped that are not at work again yet, and why
    let l: Vec<B> = crate::relaunch::left(sh).into_iter().map(|(t, w, cut)| cat(&[b"{\"tab\": ", &crate::sh::json_s(&t), b", \"why\": ", &crate::sh::json_s(w.as_bytes()), b", \"cut\": ", if cut { b"true" } else { b"false" }, b"}"])).collect();
    o.extend_from_slice(&cat(&[b",\n  \"claude_left\": [", &l.join(&b", "[..]), b"]"]));
    o
}
const TUSE: &str = "用法：kit tab claude [<分頁>] [--account 1|2|3|auto] [--model opus|sonnet|haiku|default]";
/// kit tab claude TAB [--account A] [--model M]: the tab's own account and model kept (tab.tsv, not secret/), it restarted
/// (relaunch.tsv) when they changed; none: said as they are. No TAB: every running one's model (#878, claude_model.rs)
pub fn tab_main(a: &[B]) -> i32 {
    if a.is_empty() {
        return crate::claude_model::list(&Sh::new(crate::Kit::from_env().conf));
    }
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
    let (a0, m0) = (own(&sh, id), model(&sh, id));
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
        if x != b"default" && !crate::claude_task::MODELS.iter().any(|m| m.as_bytes() == x.as_slice()) {
            return die(TUSE);
        }
        sh.tab_set(id, b"claude.model", if x == b"default" { b"" } else { x });
    }
    let (a1, m1) = (own(&sh, id), model(&sh, id));
    let acs = |a: Option<u32>| a.map_or_else(|| format!("auto（現在第 {} 份）", current(&sh.conf).map_or("-".into(), |n| n.to_string())), |n| format!("第 {n} 份"));
    let mut said = format!("{}：帳號 {}、模型 {}", String::from_utf8_lossy(id), acs(a1), String::from_utf8_lossy(&m1));
    if (a0, &m0) != (a1, &m1) {
        let tool = sh.tab_get(id, b"tool");
        let what = format!("{} {}、{}", crate::relaunch::SET, a1.map_or("auto".into(), |n| format!("第 {n} 份")), String::from_utf8_lossy(&m1));
        if let Some(pid) = if does(&tool, Llm::account_by_kit) { crate::relaunch::live_pid(&sh, id) } else { None } {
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
    let (pinned, hit): (Vec<B>, Vec<B>) = lim.iter().map(|x| x.0.clone()).filter(|a| crate::agents::tab_bad(a).is_none() && does(&sh.tab_get(a, b"tool"), Llm::account_by_kit)).partition(|a| fixed(sh, a).is_some());
    for a in hit.iter().chain(&pinned) {
        crate::relaunch::cut(sh, a);
    }
    // (#809 12/20 18:57) a cell restarted onto slot 2 (8% used) still had slot 1's limit line on its screen: slot 2 was marked
    // full for 5 hours, so no slot had room and nobody was told to go on. Anthropic is asked before a slot is marked: room
    // there, the line is an old one (go_on tells the cell). Not asked of a cell stopped again on that slot after it was told to
    // go on: a limit the question does not see (of one model only)
    let on = |n: u32| hit.iter().chain(&pinned).filter(|a| sh.tab_get(a, b"oauth") == n.to_string().as_bytes()).collect::<Vec<_>>();
    let old_line = |n: u32| !marked(&sh.conf, n, now) && !on(n).into_iter().any(|a| crate::relaunch::told(sh, a)) && roomy(sh, n, now);
    // (#809) stopped on its own slot: that slot at its limit (pins moves the tab)
    for f in pinned.iter().filter_map(|a| fixed(sh, a).filter(|f| *f != cur && sh.tab_get(a, b"oauth") == f.to_string().as_bytes())).collect::<std::collections::BTreeSet<_>>() {
        if !marked(&sh.conf, f, now) && !old_line(f) {
            st_set(&sh.conf, &format!("full-{f}"), now);
        }
    }
    if on(cur).is_empty() {
        // on its /login, or left on a slot this machine is off already
        if !hit.is_empty() && !spent(&sh.conf, cur, now) {
            restart(sh, cur, &hit);
        }
        return None;
    }
    if old_line(cur) {
        return None;
    }
    let was = marked(&sh.conf, cur, now);
    let Some(n) = advance(sh, cur, now) else {
        if was {
            return None; // (said once)
        }
        return Some(format!("Claude 第 {cur} 份 token 用完額度，沒有別份可以換（kit claude-token setup 加一份）"));
    };
    Some(format!("Claude 第 {cur} 份 token 用完額度，換到第 {n} 份；{}", restart(sh, n, &hit)))
}
/// slot N asked of Anthropic now (its use kept): allowed, and no window of it REFUSED_AT or more (Claude is refused there at
/// 99% though this says allowed); no answer: false
fn roomy(sh: &Sh, n: u32, now: i64) -> bool {
    let p = read(&sh.conf, n).and_then(|t| probe(&t).ok());
    usage_put(&sh.conf, n, now, p.as_ref());
    p.is_some_and(|p| p.status.starts_with("allowed") && p.win.iter().all(|w| w.1 < REFUSED_AT))
}
/// slot N was seen at its limit in the last FULL_FOR
fn marked(conf: &Path, n: u32, now: i64) -> bool {
    st_get(conf, &format!("full-{n}")).is_some_and(|t| now - t < FULL_FOR)
}
/// the slot in use CUR at its limit: marked so, this machine moved to the next one not at its limit (None: none to move to)
fn advance(sh: &Sh, cur: u32, now: i64) -> Option<u32> {
    // (not renewed while it holds: with no other slot to go to it would never end)
    if !marked(&sh.conf, cur, now) {
        st_set(&sh.conf, &format!("full-{cur}"), now);
    }
    let n = pick_next(&have(&sh.conf), Some(cur), |n| spent(&sh.conf, n, now), |n| reset7(&sh.conf, n, now))?;
    st_set(&sh.conf, "current", n as i64);
    st_rm(&sh.conf, "held");
    Some(n)
}

/// a StopFailure hook's input (Claude Code: the turn ended on an API error): at a usage or rate limit, or an error not known
/// (the screen decides in hit); not for the errors that are no limit
fn limit_err(hin: &[u8]) -> bool {
    let l = hin.to_ascii_lowercase();
    let has = |n: &str| l.windows(n.len()).any(|w| w == n.as_bytes());
    has("limit") || !["authentication_failed", "invalid_request", "server_error", "max_output_tokens"].iter().any(|e| has(e))
}
/// kit claude-token hit TAB in the background, out of the hook's process group (Claude doesn't wait for it, nor kill it)
fn hit_bg(me: &Path, tab: &[u8]) {
    #[cfg(unix)]
    {
        let mut c = std::process::Command::new(me);
        c.args(["claude-token", "hit"]).arg(p(tab)).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        std::os::unix::process::CommandExt::process_group(&mut c, 0);
        let _ = c.spawn();
    }
    #[cfg(windows)]
    crate::os::spawn_detached(me, &format!("claude-token hit {}", String::from_utf8_lossy(tab)));
}
/// (#601) kit claude-token hit TAB: its Claude stopped at the usage limit (the StopFailure hook): the switch and its restart
/// now, not at the next patrol; once a minute a tab at most; what it did in claude-token/hit.log
pub(crate) fn hit(sh: &Sh, tab: &[u8]) {
    let k = format!("hit-{}", String::from_utf8_lossy(tab));
    let now = sh.now();
    if st_get(&sh.conf, &k).is_some_and(|t| now - t < 60) {
        return;
    }
    st_set(&sh.conf, &k, now);
    std::thread::sleep(std::time::Duration::from_secs(5)); // (the limit's lines on its screen first)
    let read = || crate::office::hc_reads(sh, &[tab.to_vec()]).into_iter().next().flatten().unwrap_or_default();
    let mut sc = read();
    if crate::relaunch::agents_view(&String::from_utf8_lossy(&sc)) && !crate::relaunch::busy(sh, tab) {
        crate::relaunch::agents_back(sh, tab);
        std::thread::sleep(std::time::Duration::from_secs(2));
        sc = read();
    }
    if !crate::relaunch::stopped(sh, tab, &String::from_utf8_lossy(&sc)) {
        return;
    }
    switch(sh, &[(tab.to_vec(), B::new())], &String::from_utf8_lossy(tab));
    keep_bg(sh);
}
/// kit claude-token keep in the background (relaunch::keep), when a tab the limit stopped is left
pub(crate) fn keep_bg(sh: &Sh) {
    if std::env::var_os("KIT_RELAUNCH_WAIT").is_some_and(|v| v == "1") || (crate::relaunch::left(sh).is_empty() && !crate::relaunch::task_left(sh)) {
        return;
    }
    #[cfg(unix)]
    {
        let mut c = crate::hooks::kit_self();
        // (out of the tab whose hook started it, and of an hc exec that ends with its scope)
        for k in ["HC_SCOPE", "HC_TERMINAL_ID", "KIT_TAB"] {
            c.env_remove(k);
        }
        c.args(["claude-token", "keep"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        std::os::unix::process::CommandExt::process_group(&mut c, 0);
        let _ = c.spawn();
    }
    #[cfg(windows)]
    if let Ok(me) = std::env::current_exe() {
        crate::os::spawn_detached(&me, "claude-token keep");
    }
}
/// (#601 action 69) kit claude-token hit --all: hit for each Claude tab here stopped at the usage limit, and the restarts queued
/// before run (tokens just sent here: a tab stopped already fires no hook again, and Windows has no patrol timer)
fn hit_all(sh: &Sh) -> Option<String> {
    let tabs: Vec<B> = crate::nf::read_dir(sh.conf.join("tabs")).into_iter().flatten().flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|id| {
        !id.starts_with(b".") && crate::agents::tab_bad(id).is_none() && does(&sh.tab_get(id, b"tool"), Llm::account_by_kit) && crate::relaunch::live_pid(sh, id).is_some()
    }).collect();
    let sc = crate::office::hc_reads(sh, &tabs);
    // (#601) at Claude's list of background sessions: back to its conversation, its limit seen at the next round
    for (t, s) in tabs.iter().zip(&sc) {
        if s.as_ref().is_some_and(|s| crate::relaunch::agents_view(&String::from_utf8_lossy(s))) && !crate::relaunch::busy(sh, t) {
            crate::relaunch::agents_back(sh, t);
        }
    }
    let lim: Vec<(B, B)> = tabs.into_iter().zip(sc).filter(|(t, s)| s.as_ref().is_some_and(|s| crate::relaunch::stopped(sh, t, &String::from_utf8_lossy(s)))).map(|(t, _)| (t, B::new())).collect();
    let mine = if lim.is_empty() {
        crate::relaunch::patrol(sh);
        None
    } else {
        let names: Vec<String> = lim.iter().map(|x| String::from_utf8_lossy(&x.0).into_owned()).collect();
        Some(switch(sh, &lim, &names.join(",")))
    };
    keep_bg(sh);
    mine
}
/// (#1009) root's cell stopped on slot N (root-claude's word for it): this machine still on that slot, and Anthropic gives it no room
/// there (its limit, or a login it refuses): moved to the next one, which root-claude takes by itself
#[cfg(unix)]
pub(crate) fn root_held(sh: &Sh, n: u32) {
    let now = sh.now();
    if current(&sh.conf) == Some(n) && (spent(&sh.conf, n, now) || !roomy(sh, n, now)) {
        if let Some(m) = advance(sh, n, now) {
            log_hit(sh, "root", &format!("root 的格停在第 {n} 份，換到第 {m} 份（root-claude 自己接回）"));
        }
    }
}
/// LIM's tabs at the limit: the switch, the restarts (relaunch.rs), a line in claude-token/hit.log; what it did
fn switch(sh: &Sh, lim: &[(B, B)], who: &str) -> String {
    let m: Vec<String> = [turn(sh, lim), pins(sh)].into_iter().flatten().collect();
    crate::relaunch::patrol(sh);
    let did = if m.is_empty() { "沒換（已經換過或沒得換）".into() } else { m.join("；") };
    log_hit(sh, who, &did)
}
/// a line in claude-token/hit.log; "WHO：DID"
fn log_hit(sh: &Sh, who: &str, did: &str) -> String {
    let line = format!("{}\t{who}\t{did}\n", sh.now());
    let _ = crate::nf::OpenOptions::new().create(true).append(true).open(sh.conf.join("claude-token").join("hit.log")).and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
    format!("{who}：{did}")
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
        let slave = crate::nf::OpenOptions::new().read(true).write(true).custom_flags(NOCTTY).open(&name).map_err(|e| format!("開不了 {name}：{e}"))?;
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
    fn asked_there() {
        let x = br#"{"pending": [{"kind": "owner", "id": "key-claude-token-2", "what": "key-claude-token-1"}]}"#;
        assert!(has_id(x, "key-claude-token-2"));
        assert!(!has_id(x, "key-claude-token-1") && !has_id(b"", "key-claude-token-2"));
    }
    #[test]
    fn stop_failure() {
        assert!(limit_err(br#"{"hook_event_name":"StopFailure","error":"rate_limit"}"#));
        assert!(limit_err(br#"{"hook_event_name":"StopFailure"}"#)); // (not known: the screen decides)
        assert!(!limit_err(br#"{"hook_event_name":"StopFailure","error":"server_error"}"#));
        assert!(!limit_err(br#"{"hook_event_name":"StopFailure","error":"max_output_tokens"}"#));
    }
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
        let _ = crate::nf::remove_dir_all(&d);
        let tk = format!("sk-ant-oat01-{}", "t".repeat(80));
        store(&d, 2, tk.as_bytes()).unwrap();
        let m = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((m(&d.join("secret")), m(&file(&d, 2))), (0o700, 0o600));
        assert_eq!(read(&d, 2), Some(tk.into_bytes()));
        let _ = crate::nf::remove_dir_all(d.join("secret"));
        std::os::unix::fs::symlink(std::env::temp_dir(), d.join("secret")).unwrap();
        assert!(store(&d, 1, b"x").is_err()); // (secret/ a link: refused)
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn remote_put() {
        let c = put_cmd("claude-oauth-2");
        assert!(c.starts_with("umask 077; d=\"$HOME/.config/agentkit/secret\"; [ ! -L \"$d\" ] || {"), "{c}");
        assert!(c.find("[ ! -L").unwrap() < c.find("mkdir").unwrap() && c.ends_with("mv -f \"$d/.claude-oauth-2.tmp\" \"$d/claude-oauth-2\""), "{c}");
    }
    #[test]
    fn routes() {
        let o = "-o BatchMode=yes -o ConnectTimeout=15";
        let v = |r: &str, c: &str| ssh_args(r.as_bytes(), c, &[]).join(" ");
        assert_eq!(v("home", "rm -f 'x'"), format!("{o} home rm -f 'x'"));
        assert_eq!(v("home/win-build", "echo 'a' b"), format!(r"{o} home ssh {o} win-build 'echo '\''a'\'' b'"));
        assert_eq!(ssh_args(b"home/win-build", "x", &[]).len(), 6); // (the hops' command one argument)
        assert_eq!(v("a/b/c", "x'y"), format!(r"{o} a ssh {o} b 'ssh {o} c '\''x'\''\'\'''\''y'\'''"));
        assert_eq!(last(b"home/win-build"), b"win-build");
        assert_eq!(last(b"home"), b"home");
    }
    #[test]
    fn windows_put() {
        assert_eq!(crate::task_w::meet::b64(b"hello"), b"aGVsbG8=");
        assert_eq!(crate::task_w::meet::b64(b"hi!"), b"aGkh");
        assert_eq!(crate::task_w::meet::b64(b"h"), b"aA==");
        assert_eq!(ps_cmd("ab"), "powershell -NoProfile -NonInteractive -EncodedCommand JABQAHIAbwBnAHIAZQBzAHMAUAByAGUAZgBlAHIAZQBuAGMAZQAgAD0AIAAnAFMAaQBsAGUAbgB0AGwAeQBDAG8AbgB0AGkAbgB1AGUAJwAKAGEAYgA=");
        // (cmd prints the line as is, PowerShell Windows_NT and %OS%, sh :OS %OS%)
        assert!(is_windows(b"$env:OS Windows_NT\r\n") && is_windows(b"Windows_NT\r\n%OS%\r\n"));
        assert!(!is_windows(b":OS %OS%\n") && !is_windows(b""));
        let s = "$ErrorActionPreference = 'Stop'\n$d = Join-Path $env:USERPROFILE '.config\\agentkit\\secret'\nif ((Test-Path -LiteralPath $d) -and ((Get-Item -LiteralPath $d -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) { [Console]::Error.WriteLine('secret folder is a link, not written'); exit 1 }\nNew-Item -ItemType Directory -Force -Path $d | Out-Null\n$t = [Console]::In.ReadToEnd()\n$p = Join-Path $d '.claude-oauth-2.tmp'\n[IO.File]::WriteAllText($p, $t, (New-Object Text.UTF8Encoding $false))\nMove-Item -LiteralPath $p -Destination (Join-Path $d 'claude-oauth-2') -Force\n";
        assert_eq!(win_put("claude-oauth-2"), ps_cmd(s));
        assert!(s.find("ReparsePoint").unwrap() < s.find("New-Item").unwrap() && s.contains("Move-Item -LiteralPath $p"));
        let r = "$d = Join-Path $env:USERPROFILE '.config\\agentkit\\secret'\nRemove-Item -LiteralPath (Join-Path $d 'claude-oauth-1'),(Join-Path $d 'claude-oauth-3') -Force -ErrorAction SilentlyContinue\n";
        assert_eq!(win_rm(&["claude-oauth-1".into(), "claude-oauth-3".into()]), ps_cmd(r));
    }
    #[test]
    fn after_send_cmd() {
        // (#601 action 69) the restarts waited for in the ssh session; sh's kit by its path
        assert_eq!(after_send(false), r#"KIT_RELAUNCH_WAIT=1 "$HOME/.local/bin/kit" claude-token hit --all"#);
        assert_eq!(after_send(true), ps_cmd("$env:KIT_RELAUNCH_WAIT = '1'\nkit claude-token hit --all\n"));
    }
    #[test]
    fn send_signed() {
        let row = |id: &str| format!("1800\t{id}\t要你簽：…\t同意\tmac1\t\t\t-\tGOOD\tphone\t\n");
        let ok = |m: &str, o: Option<&Own>, log: String, since| may_send(m.as_bytes(), o, log.as_bytes(), since, &mut |_, s| s == b"GOOD");
        let win = to_id(b"home/win-build", None);
        assert!(win.starts_with("key-claude-token-to-win-build-"), "{win}");
        assert!(ok("home", None, String::new(), 0)); // (what jay first agreed to)
        assert!(!ok("home/win-build", None, String::new(), 0));
        assert!(!ok("home/win-build", None, row("key-claude-token-2"), 0)); // (a slot's yes is not a machine's)
        assert!(!ok("home/win-build", None, row("key-claude-token-to-win-build"), 0)); // (one that didn't say by way of what)
        assert!(ok("home/win-build", None, row(&win), 0));
        assert!(!ok("home/win-build", None, row(&win), 1800)); // (revoked since)
        assert!(!ok("mac2/win-build", None, row(&win), 0)); // (another way there)
        assert!(!ok("win-build", None, row(&win), 0));
        // a machine office.conf says the place of: signed for with that file and its host keys, home too
        let at = |hop: &str, conf: &str, keys: &str| Own::new(hop, "/c", &|x| Ok(if x == "/c" { conf } else { keys }.into())).ok().unwrap();
        let conf = |hop: &str, ip: &str| format!("# mine\nHost {hop}\n  HostName {ip}\n  UserKnownHostsFile /k\n");
        let a = at("mac2", &conf("mac2", "10.0.0.2"), "mac2 ssh-ed25519 A\n");
        let yes = row(&to_id(b"mac2", Some(&a)));
        assert!(ok("mac2", Some(&a), yes.clone(), 0));
        assert!(!ok("mac2", None, yes.clone(), 0));
        assert!(!ok("mac2", Some(&at("mac2", &conf("mac2", "10.0.0.3"), "mac2 ssh-ed25519 A\n")), yes.clone(), 0));
        assert!(!ok("mac2", Some(&at("mac2", &conf("mac2", "10.0.0.2"), "mac2 ssh-ed25519 B\n")), yes, 0));
        assert!(!ok("home", Some(&at("home", &conf("home", "10.0.0.2"), "")), String::new(), 0));
    }
    #[test]
    fn own_conf() {
        let get = |path: &str, conf: &str| Own::new("m", path, &|x| if x == "/k" { Ok(b"m ssh-ed25519 A\n".to_vec()) } else { Ok(conf.into()) });
        let good = "Host m\n  HostName 10.0.0.2\n  User=jay\n  StrictHostKeyChecking no\n  UserKnownHostsFile /k\n";
        let o = get("/c", good).ok().unwrap();
        assert_eq!((o.host.as_str(), o.known.as_slice()), ("10.0.0.2", &b"m ssh-ed25519 A\n"[..]));
        assert_eq!(
            ssh_args(b"m", "x", &o.args("/t/known")).join(" "),
            "-F none -o ControlPath=none -o StrictHostKeyChecking=yes -o UserKnownHostsFile=\"/t/known\" -o GlobalKnownHostsFile=/dev/null -o hostname=10.0.0.2 -o user=jay -o BatchMode=yes -o ConnectTimeout=15 m x"
        );
        assert!(get("c", good).is_err()); // (not a full path)
        for l in ["Include /x", "ProxyCommand nc x 1", "ProxyJump x", "KnownHostsCommand /x", "Match exec true", "Host *", "HostName 10.0.0.3", "UserKnownHostsFile /k2"] {
            assert!(get("/c", &format!("{good}{l}\n")).is_err(), "{l}");
        }
        for l in ["Host m\n", "  HostName 10.0.0.2\n", "  UserKnownHostsFile /k\n"] {
            assert!(get("/c", &good.replace(l, "")).is_err(), "{l}");
        }
        assert!(get("/c", &good.replace("/k", "/k /k2")).is_err());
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
        let _ = crate::nf::remove_dir_all(&d);
        st_set(&d, "made-2", 1700);
        note_session(&d, b"s1", b"");
        note_session(&d, b"s2", b"2");
        note_session(&d, b"s3", b"2");
        note_session(&d, b"s1", b"2");
        assert_eq!(session_label(&d, b"s2"), "2@1700");
        assert_eq!(session_label(&d, b"s1"), "2@1700");
        assert_eq!(session_label(&d, b"s"), "0");
        assert_eq!(sessions_of(&d, "2@1700"), vec![b"s1".to_vec(), b"s3".to_vec(), b"s2".to_vec()]);
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn spent_by_use() {
        let d = std::env::temp_dir().join(format!("kit-ct-use-{}", std::process::id()));
        let _ = crate::nf::remove_dir_all(&d);
        let p = |st: &str, w7: f64, r7: i64| Probe { org: "o".into(), win: vec![("7d", w7, Some(r7))], status: st.into(), reset: Some(r7), no: None };
        usage_put(&d, 1, 100, Some(&p("allowed_warning", 96.0, 5000)));
        usage_put(&d, 2, 100, Some(&p("allowed", 100.0, 5000)));
        usage_put(&d, 3, 100, Some(&p("rejected", 100.0, 5000)));
        assert_eq!([1, 2, 3].map(|n| spent(&d, n, 1000)), [false, true, true]);
        assert_eq!([1, 2, 3].map(|n| spent(&d, n, 6000)), [false, false, false]); // (reset passed)
        usage_put(&d, 3, 200, None); // (a request that failed: the last answer kept, its time now)
        assert!(spent(&d, 3, 1000) && usage_get(&d, 3).unwrap()[0] == "200");
        assert_eq!((reset7(&d, 2, 1000), reset7(&d, 2, 6000), reset7(&d, 1, 1000)), (5000, i64::MAX, 5000));
        assert_eq!(usage_json(&d, 2, 1000), "\"five_h\": null, \"seven_d\": {\"pct\": 100, \"resets\": 5000}, \"limited\": true, \"seen\": 100");
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn refused_account() {
        let d = std::env::temp_dir().join(format!("kit-ct-refused-{}", std::process::id()));
        let _ = crate::nf::remove_dir_all(&d);
        let body = r#"{"type":"error","error":{"type":"permission_error","message":"OAuth authentication is currently not allowed for this organization."}}"#;
        assert_eq!(refused("403", body).as_deref(), Some("HTTP 403 OAuth authentication is currently not allowed for this organization."));
        assert_eq!(["200", "429", "500", "529"].map(|c| refused(c, body)), [None, None, None, None]);
        // (what it really says: a dead subscription names the organization, a bad token does not; neither has use in it)
        let ans = |code: &str, h: &str| said(&format!("HTTP/2 {code} \r\ncontent-type: application/json\r\n{h}\r\n{body}"));
        assert!(ans("403", "anthropic-organization-id: o\r\n").unwrap().no.is_some() && ans("401", "").unwrap().no.is_some());
        assert!(["429", "500", "529"].iter().all(|c| ans(c, "anthropic-organization-id: o\r\n").is_err()) && ans("200", "").is_err());
        assert!(ans("429", "anthropic-organization-id: o\r\nanthropic-ratelimit-unified-status: rejected\r\n").is_ok_and(|p| p.status == "rejected" && p.no.is_none()));
        let no = |c: &str| Probe { org: "o".into(), win: vec![], status: String::new(), reset: None, no: refused(c, body) };
        let ok = |w7: f64| Probe { org: "o".into(), win: vec![("7d", w7, Some(900_000))], status: "allowed".into(), reset: Some(900_000), no: None };
        usage_put(&d, 1, 100, Some(&ok(87.0)));
        usage_put(&d, 2, 100, Some(&no("403")));
        usage_put(&d, 2, 130, Some(&no("403"))); // (asked again at once: still once)
        assert!(!spent(&d, 2, 130));
        usage_put(&d, 2, 400, None); // (no answer between: still once)
        assert!(!spent(&d, 2, 400));
        usage_put(&d, 2, 700, Some(&no("403")));
        assert!(spent(&d, 2, 700) && spent(&d, 2, 99_000_000)); // (no time at which it is back by itself)
        assert_eq!(pick_next(&[1, 2], Some(1), |n| spent(&d, n, 700), |_| 0), None);
        assert_eq!((free_at(&d, 2, 700), usage_json(&d, 2, 700).ends_with("\"limited\": true, \"seen\": 700, \"refused\": true")), (None, true));
        assert!(usage_words(&d, 2, 700).starts_with("不能用：") && !usage_words(&d, 2, 700).contains("已滿"));
        usage_put(&d, 2, 1000, Some(&ok(3.0))); // (paid: used again at the next answer)
        assert_eq!((spent(&d, 2, 1000), pick_next(&[1, 2], Some(1), |n| spent(&d, n, 1000), |_| 0)), (false, Some(2)));
        usage_put(&d, 1, 1000, Some(&ok(100.0)));
        usage_put(&d, 1, 1300, Some(&no("401"))); // (at its limit already: at once)
        assert_eq!(usage_get(&d, 1).unwrap()[1], "refused");
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn dry_before_a_reset() {
        let d = std::env::temp_dir().join(format!("kit-ct-pace-{}", std::process::id()));
        let _ = crate::nf::remove_dir_all(&d);
        let p = |w7: f64, r7: i64| Probe { org: "o".into(), win: vec![("7d", w7, Some(r7))], status: "allowed".into(), reset: Some(r7), no: None };
        let (full, h) = (300_000, 3600);
        usage_put(&d, 1, 0, Some(&p(100.0, full)));
        let at = |t: i64, u: f64| {
            usage_put(&d, 2, t, Some(&p(u, 600_000)));
            pace_put(&d, 2, t);
            runs_dry(&d, &[1, 2], 2, t)
        };
        assert_eq!(at(1000, 10.0), None);
        assert_eq!(at(1000 + h, 11.0), None); // (1%: too little to tell)
        assert_eq!(at(1000 + 2 * h, 15.0), Some((1000 + 2 * h + 34 * h, full))); // (2.5% an hour, 85% left: 34 h)
        assert_eq!(at(1000 + 3 * h, 2.0), None); // (its window reset: begun again)
        assert_eq!(pace_get(&d, 2), vec![(1000 + 3 * h, 2.0)]);
        assert_eq!(at(1000 + 13 * h, 4.0), None); // (the line of 10 hours before is gone)
        assert_eq!(at(1000 + 15 * h, 6.0), None); // (1% an hour, 94 h: slot 1 is back by then)
        assert_eq!(at(1000 + 16 * h, 40.0), Some((1000 + 16 * h + 18_000, full)));
        let now = 1000 + 16 * h;
        assert_eq!(runs_dry(&d, &[1, 2], 2, now + 10 * h), Some((now + 10 * h, full))); // (not asked since: never a time gone by)
        // (slot 1 full for its 5 hours only: back with those, not with its week)
        let five = |r5: i64| Probe { org: "o".into(), win: vec![("5h", 100.0, Some(r5)), ("7d", 50.0, Some(full))], status: "rejected".into(), reset: Some(r5), no: None };
        usage_put(&d, 1, 0, Some(&five(now + 2 * h)));
        assert_eq!((free_at(&d, 1, now), runs_dry(&d, &[1, 2], 2, now)), (Some(now + 2 * h), None));
        usage_put(&d, 1, 0, Some(&five(now + 6 * h)));
        assert_eq!(runs_dry(&d, &[1, 2], 2, now), Some((now + 18_000, now + 6 * h)));
        usage_put(&d, 1, 0, Some(&p(50.0, full)));
        assert_eq!(runs_dry(&d, &[1, 2], 2, now), None); // (another slot has use left)
        st_set(&d, "full-1", now - h); // (a Claude stopped at it an hour ago: marked 5 hours)
        assert_eq!(free_at(&d, 1, now), Some(now + 4 * h));
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn next() {
        let z = |_| 0;
        assert_eq!(pick_next(&[1, 2, 3], Some(1), |_| false, z), Some(2));
        assert_eq!(pick_next(&[1, 3], Some(1), |_| false, z), Some(3));
        assert_eq!(pick_next(&[1, 2, 3], Some(3), |_| false, z), Some(1));
        assert_eq!(pick_next(&[1, 2, 3], Some(1), |n| n == 2, z), Some(3));
        assert_eq!(pick_next(&[1], Some(1), |_| false, z), None);
        assert_eq!(pick_next(&[2], None, |_| false, z), Some(2));
        // (the one whose 7-day window resets first, not the next in turn)
        assert_eq!(pick_next(&[1, 2, 3], Some(1), |_| false, |n| [0, 0, 900, 500][n as usize]), Some(3));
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
