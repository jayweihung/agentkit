//! (#679) kit link: a machine's cells reach an http MCP with a token jay grants in his app, not a /mcp login in each cell.
//! The machine has one key (ed25519 by ssh-keygen; secret/link/machine, 600), registered once at each site (jay approves it on
//! the site with a Passkey). Every call to the site after is signed with it: ssh-keygen -Y sign, namespace kit-link, over
//! METHOD, path, time, nonce and the body's sha256, a line each. kit link NAME asks a link for the MCP NAME (the site is its
//! yaml's url's origin) and waits for jay's yes; the token pair kept in secret/link/NAME.json (600). kit link header NAME is the
//! MCP's headersHelper (headers_helper: in its yaml): the Authorization header as JSON on stdout, refreshed first when near its
//! end (a lock: one refresh for every cell at once), a link started in the background when there is none. A token is never in
//! argv, a log or kit's output elsewhere.
use crate::sh::{put, B};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USE: &str = "用法：kit link <MCP 名字> | header <MCP 名字> | status";
const NS: &str = "kit-link";
const API_MACHINES: &str = "/api/v1/auth/machines";
/// (#1303) the one link no MCP and no cell has: kit talk pull (task_w/hand.rs) alone uses it, on the cards' machine. Its scope is
/// here, its site is office.conf's talk.site=; no yaml (every cell would load an MCP of it), and header does not give its token
pub(crate) const HAND: &str = "handoff";
/// an access token this near its end is refreshed before it is given
const EARLY: i64 = 60;
/// how long kit link waits for jay's yes (the site's request lives 10 minutes); KIT_LINK_WAIT seconds: the tests' shorter wait
fn wait() -> i64 {
    std::env::var("KIT_LINK_WAIT").ok().and_then(|x| x.parse().ok()).unwrap_or(600)
}
/// how long a refused machine key is offered again while jay has not opened the window (his question stays that long)
const OPEN_WAIT: i64 = 2 * 3600;

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
fn dir() -> PathBuf {
    crate::Kit::from_env().conf.join("secret").join("link")
}
fn say(m: &str) {
    put(true, format!("kit link: {m}\n").as_bytes());
}
/// a JSON value's text: a string without its quotes (one with an escape in it: none, kit's tokens and ids have none)
fn jv(d: &crate::json::Doc, k: &str) -> Option<String> {
    let v = String::from_utf8_lossy(&d.get(k.as_bytes(), b"")?).trim().to_string();
    match v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        Some(x) if x.contains('\\') => None,
        Some(x) => Some(x.to_string()),
        None => (v != "null").then_some(v),
    }
}
/// the error the site gave: error, detail.error or detail
fn err(d: &crate::json::Doc) -> Option<String> {
    jv(d, "error").or_else(|| jv(d, "detail.error")).or_else(|| jv(d, "detail").filter(|x| !x.starts_with('{')))
}
/// the scopes the MCP NAME's yaml asks (link_scopes: [a, b]); none: refused, the site takes one set only
fn scopes(name: &str) -> Result<Vec<String>, String> {
    if name == HAND {
        return Ok(vec![HAND.into()]);
    }
    let f = crate::check::Ck::from_env().find_item(b"mcp", name.as_bytes()).ok().flatten().ok_or(format!("沒有叫 {name} 的 MCP"))?;
    let (l, _) = crate::sync_mcp::yl(&f);
    let v: Vec<String> = crate::sync_mcp::yget(&l, b"link_scopes").iter().map(|x| String::from_utf8_lossy(x).trim().to_string()).filter(|x| !x.is_empty()).collect();
    if v.is_empty() || v.iter().any(|x| !x.bytes().all(|c| c.is_ascii_alphanumeric() || b":_-.".contains(&c))) {
        return Err(format!("{name} 的 yaml 沒寫 link_scopes（例如 [knowledge:read, classroom:read]）"));
    }
    Ok(v)
}
/// the site of the MCP NAME: its yaml's url, scheme and host only
fn site(name: &str) -> Result<String, String> {
    if name == HAND {
        let u = crate::sh::Sh::new(crate::Kit::from_env().conf).office_get("talk.site");
        return origin(name, &String::from_utf8_lossy(&u));
    }
    let f = crate::check::Ck::from_env().find_item(b"mcp", name.as_bytes()).ok().flatten().ok_or(format!("沒有叫 {name} 的 MCP"))?;
    let (l, _) = crate::sync_mcp::yl(&f);
    let u = String::from_utf8_lossy(&crate::sync_mcp::yget(&l, b"url").into_iter().next().unwrap_or_default()).to_string();
    origin(name, &u)
}
pub(crate) fn origin(name: &str, u: &str) -> Result<String, String> {
    // (http only to this machine itself: a site on it, or the tests')
    let (sch, rest) = u.split_once("://").ok_or(format!("{name} 的 url 看不出網站"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let local = matches!(host.split(':').next(), Some("127.0.0.1" | "localhost"));
    if host.is_empty() || host.contains(['@', '$', ' ', '\\', '"']) || !(sch == "https" || sch == "http" && local) {
        return Err(format!("{name} 的 url 要是 https"));
    }
    Ok(format!("{sch}://{host}"))
}
fn host(site: &str) -> String {
    site.split("://").nth(1).unwrap_or(site).replace(':', "_")
}

/// the question kit link hung (its name), taken back by unask when this kit link ends
static ASKED: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
/// a question for jay, hung once per kit link (ID; Q at most 300 bytes; WHY: kit pending's --no-task; AFTER: its --then; OPEN:
/// the page his one step opens), kept for unask
fn hang(id: &str, q: &str, why: &str, after: &str, open: Option<&str>) {
    let mut a = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if a.is_some() {
        return;
    }
    let id: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    let me = std::env::current_exe().map(|x| x.into_os_string()).unwrap_or_else(|_| "kit".into());
    let pid = std::process::id().to_string();
    let mut c = Command::new(me);
    c.args(["pending", "add", q, "--id", &id, "--pid", &pid, "--no-task", why]);
    if let Some(u) = open {
        c.args(["--step", "打開這頁，用 Passkey 按同意", "--open", u]);
    }
    let ok = c
        .args(["--by-hand", "機器登記和連結核准只認站長在 Nook 用 Passkey 按（#679）", "--then", after])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map(|o| {
            if !o.status.success() {
                say(&format!("掛不了題請站長按：{}", String::from_utf8_lossy(&o.stderr).trim()));
            }
            o.status.success()
        })
        .unwrap_or(false);
    if ok {
        say(&format!("已掛題 {id} 請站長在 Nook 按"));
        *a = Some(id);
    }
}
/// the first that fits kit pending's 300 bytes (a long host name and scope list on a Mac went over, 12/21; the scopes go first)
fn fit(long: String, short: String) -> String {
    Some(long).filter(|x| x.len() <= 300).unwrap_or(short)
}
/// (#831) the site refuses this machine's key until jay opens its window for a new machine: his two steps in Nook asked as
/// one question, once per kit link (12/21 a cell asked him for a yes that had nothing to press: the key was never registered);
/// the question opens the site's /links (the window's page), so he presses it from the phone, away from this machine (12/21 19:1x
/// "I'm not at the Mac, how do I approve?")
fn ask_open(site: &str, what: &str) {
    let hn = String::from_utf8_lossy(&crate::pending::host()).into_owned();
    let fp = fp().map(|f| format!("；指紋要是 {f}")).unwrap_or_default();
    let q = |w: &str| format!("要你按：{hn} 要連 {}{w}：打開這頁（手機也行）按「允許新機器登記」{fp}", host(site).replace('_', ":"));
    hang(&format!("link-open-{}", host(site)), &fit(q(&format!("（{what}）")), q("")), "kit link 自己掛的：這台的金鑰等站長開放登記", "這台登記上後，再掛一題給你核准那一頁；核准後用它的格自己連上", Some(&format!("{site}/links")));
}
/// (#829) a link this approved machine asked, waiting for jay's yes: asked of him with its page (the site's /links/ID) one
/// tap away, not only said in a cell's log (12/21 editor-fin's write scope waited hours for a question hung by hand)
fn ask_link(site: &str, name: &str, sc: &[String], lid: &str) {
    if lid.is_empty() || !lid.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
        return;
    }
    let hn = String::from_utf8_lossy(&crate::pending::host()).into_owned();
    let q = |w: &str| format!("要你按：{hn} 的 {name} 要連結{w}：在 Nook 用 Passkey 按同意");
    hang(&format!("link-ok-{name}"), &fit(q(&format!("（{}）", sc.join(", "))), q("")), "kit link 自己掛的：連結等站長核准", "核准後用它的格自己連上；kit link 結束時這題自己收掉", Some(&format!("{site}/links/{lid}")));
}
/// (#492 action 449) the machine registered, only jay's yes for it left: the window question (link-open) taken back and this
/// one hung with the machine's page (the site's /links/REG), so his first step done does not look like all done (12/21 12:31
/// he had opened the window and the question still read the same: "didn't I press it?")
fn ask_approve(site: &str, what: &str, reg: &str) {
    if reg.is_empty() || !reg.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-') {
        return;
    }
    unask();
    let hn = String::from_utf8_lossy(&crate::pending::host()).into_owned();
    let fp = fp().map(|f| format!("；指紋要是 {f}")).unwrap_or_default();
    let q = |w: &str| format!("要你按：{hn} 要連 {}{w}：登記已開好，只剩核准這台：打開這頁用 Passkey 按同意{fp}", host(site).replace('_', ":"));
    hang(&format!("link-approve-{}", host(site)), &fit(q(&format!("（{what}）")), q("")), "kit link 自己掛的：這台已送登記，等站長核准", "核准後用它的格自己連上；kit link 結束時這題自己收掉", Some(&format!("{site}/links/{reg}")));
}
/// the question ask_open hung, taken back (linked, refused or given up: nothing more for jay to press)
fn unask() {
    if let Some(id) = ASKED.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let me = std::env::current_exe().map(|x| x.into_os_string()).unwrap_or_else(|_| "kit".into());
        let _ = Command::new(me).args(["pending", "done", &id]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

/// secret/link, made (700)
fn mkdir() -> std::io::Result<PathBuf> {
    let d = dir();
    crate::nf::create_dir_all(&d)?;
    #[cfg(unix)]
    crate::nf::set_permissions(&d, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
    Ok(d)
}
/// write F (600 from its making, through a temporary file renamed)
fn keep(f: &Path, b: &[u8]) -> bool {
    let t = f.with_extension(format!("{}.tmp", std::process::id()));
    let _ = crate::nf::remove_file(&t);
    let mut o = crate::nf::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let ok = mkdir().is_ok() && o.open(&t).and_then(|mut w| std::io::Write::write_all(&mut w, b)).and_then(|_| crate::nf::rename(&t, f)).is_ok();
    let _ = crate::nf::remove_file(&t);
    ok
}

/// the machine key, made when there is none
fn key() -> Result<PathBuf, String> {
    let k = mkdir().map_err(|e| e.to_string())?.join("machine");
    if k.is_file() {
        return Ok(k);
    }
    let ok = Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-C", "kit-link", "-f"]).arg(&k).stdin(Stdio::null()).status().is_ok_and(|s| s.success());
    ok.then_some(k).ok_or("ssh-keygen 產不出機器金鑰".into())
}

/// the machine key's fingerprint as the site's approval page shows it (SHA256:…): jay tells this machine from another that
/// registered in the same window by it (#831)
fn fp() -> Option<String> {
    let k = key().ok()?.with_extension("pub");
    let o = Command::new("ssh-keygen").arg("-lf").arg(&k).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    String::from_utf8_lossy(&o.stdout).split_whitespace().nth(1).filter(|f| f.starts_with("SHA256:")).map(str::to_string)
}

/// the SSHSIG of MSG with the machine key: its base64 alone (the armor's lines joined)
fn sign(k: &Path, msg: &[u8]) -> Result<String, String> {
    let f = mkdir().map_err(|e| e.to_string())?.join(format!("msg.{}", std::process::id()));
    let sf = f.with_extension(format!("{}.sig", std::process::id())); // (ssh-keygen writes FILE.sig)
    let ok = crate::nf::write(&f, msg).is_ok()
        && Command::new("ssh-keygen").args(["-q", "-Y", "sign", "-n", NS, "-f"]).arg(k).arg(&f).stdin(Stdio::null()).stdout(Stdio::null()).status().is_ok_and(|s| s.success());
    let sig = crate::nf::read_to_string(&sf).unwrap_or_default();
    let _ = (crate::nf::remove_file(&f), crate::nf::remove_file(&sf));
    let b: String = sig.lines().filter(|l| !l.starts_with("-----")).collect();
    if !ok || b.is_empty() {
        return Err("ssh-keygen 簽不了".into());
    }
    Ok(b)
}

/// a call to SITE PATH (POST with BODY, else GET), signed as ID (none: unsigned) : its HTTP code and body. All of it to curl
/// on its stdin (its config), never argv.
fn call(site: &str, path: &str, body: Option<&str>, id: Option<&str>) -> Result<(u16, crate::json::Doc), String> {
    let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut c = format!("url = \"{}{}\"\nheader = \"accept: application/json\"\n", q(site), q(path));
    if let Some(b) = body {
        c += &format!("header = \"content-type: application/json\"\ndata = \"{}\"\n", q(b));
    }
    if let Some(id) = id {
        let ts = now().to_string();
        let nonce = crate::sha::dashed(&crate::sha::sha256(format!("{}.{}.{ts}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())).as_bytes())[..16]).replace('-', "").to_lowercase();
        let bh = crate::sha::dashed(&crate::sha::sha256(body.unwrap_or("").as_bytes())).replace('-', "").to_lowercase();
        let msg = format!("{}\n{path}\n{ts}\n{nonce}\n{bh}", if body.is_some() { "POST" } else { "GET" });
        let sig = sign(&key()?, msg.as_bytes())?;
        c += &format!("header = \"X-Machine-Id: {}\"\nheader = \"X-Machine-Ts: {ts}\"\nheader = \"X-Machine-Nonce: {nonce}\"\nheader = \"X-Machine-Sig: {sig}\"\n", q(id));
    }
    let (code, b) = curl(&c, 20)?;
    let d = crate::json::Doc::parse(if b.trim_ascii().is_empty() { b"{}" } else { &b }).map_err(|_| format!("網站回的不是 JSON（HTTP {code}）"))?;
    Ok((code, d))
}
/// curl with the config C (on its stdin) for at most SECS: the HTTP code and the body. Another address it is sent on to is not
/// followed
fn curl(c: &str, secs: i64) -> Result<(u16, B), String> {
    use std::io::Write;
    let mut ch = Command::new("curl").args(["-q", "-sS", "--max-time", &secs.to_string(), "--max-filesize", "8388608", "-w", "\n%{http_code}", "-K", "-"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("curl 開不起來：{e}"))?;
    if let Some(mut i) = ch.stdin.take() {
        let _ = i.write_all(c.as_bytes());
    }
    let o = ch.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("curl 失敗").chars().take(160).collect());
    }
    let i = o.stdout.iter().rposition(|&c| c == b'\n').unwrap_or(0);
    Ok((String::from_utf8_lossy(&o.stdout[i..]).trim().parse().unwrap_or(0), o.stdout[..i].to_vec()))
}
/// (#1303) METHOD PATH at the hand-over's site with its access token T, for at most SECS
pub(crate) fn hand(method: &str, path: &str, body: Option<&str>, t: &str, secs: i64) -> Result<(u16, B), String> {
    let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let mut c = format!("url = \"{}{}\"\nrequest = \"{method}\"\nheader = \"Authorization: Bearer {}\"\n", q(&site(HAND)?), q(path), q(t));
    if let Some(b) = body {
        c += &format!("header = \"content-type: application/json\"\ndata = \"{}\"\n", q(b));
    }
    curl(&c, secs)
}

/// (#1508) BODY (JSON on one line) posted to URL with the token T, for at most SECS: kit mcp-gate's
pub(crate) fn post_json(url: &str, body: &str, t: &str, secs: i64) -> Result<(u16, B), String> {
    let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    curl(&format!("url = \"{}\"\nheader = \"Authorization: Bearer {}\"\nheader = \"content-type: application/json\"\nheader = \"accept: application/json, text/event-stream\"\ndata-raw = \"{}\"\n", q(url), q(t), q(body)), secs)
}

/// poll SITE PATH (signed as ID, BODY) every interval until it is no longer pending: the last answer. A call that fails
/// (curl timed out, the site's proxy answered 5xx or not JSON) counts as still pending: the request at the site stays good,
/// and giving up would leave jay's yes with no one to take its token (#825)
fn poll(site: &str, path: &str, body: Option<&str>, id: &str, mut every: i64) -> Result<crate::json::Doc, String> {
    let end = now() + wait();
    let mut last = String::new();
    while now() < end {
        std::thread::sleep(std::time::Duration::from_secs(every.clamp(2, 60) as u64));
        let d = match call(site, path, body, Some(id)) {
            Ok((c, _)) if c >= 500 => {
                last = format!("HTTP {c}");
                continue;
            }
            Ok((_, d)) => d,
            Err(e) => {
                last = e;
                continue;
            }
        };
        match err(&d).or_else(|| jv(&d, "status")).as_deref() {
            Some("authorization_pending") | Some("pending") => {}
            Some("slow_down") => every += 5,
            _ => return Ok(d),
        }
    }
    Err(if last.is_empty() { "10 分鐘沒有人按同意".into() } else { format!("10 分鐘沒有人按同意（最後一次連不上：{last}）") })
}

/// the machine's id at SITE and whether jay approved it. None yet: registered, its reg_id (the machine id to be) kept in
/// HOST.reg and given at once: the links are asked with it before his yes, so his one Passkey on the site takes the machine
/// and its links together (the site queues a pending machine's links; #679)
fn machine(site: &str, what: &str) -> Result<(String, bool), String> {
    let f = dir().join(format!("{}.id", host(site)));
    let rf = f.with_extension("reg");
    let read = |f: &Path| crate::nf::read_to_string(f).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if let Some(id) = read(&f) {
        return Ok((id, true));
    }
    // (several links asked at once, one per MCP: one registers, the others wait and read its id)
    let lk = crate::nf::OpenOptions::new().create(true).truncate(false).write(true).open(mkdir().map_err(|e| e.to_string())?.join(format!("{}.lock", host(site)))).map_err(|e| e.to_string())?;
    lk.lock().map_err(|e| e.to_string())?;
    // (.reg before .id: approved() keeps .id then drops .reg without this lock, so .reg gone means .id is there)
    if let Some(reg) = read(&rf) {
        return Ok((reg, false));
    }
    if let Some(id) = read(&f) {
        return Ok((id, true));
    }
    let k = key()?;
    let pubk = crate::nf::read_to_string(k.with_extension("pub")).map_err(|e| e.to_string())?.trim().to_string();
    let sig = sign(&k, format!("register\n{pubk}").as_bytes())?;
    let body = format!("{{\"pubkey\":{},\"sig\":{}}}", json(&pubk), json(&sig));
    let (end, open_end) = (now() + wait(), now() + OPEN_WAIT);
    let (code, d) = loop {
        let (code, d) = call(site, API_MACHINES, Some(&body), None)?;
        // (403: jay has not opened the site's window for a new machine (a Passkey, 10 minutes): asked of him, tried again for
        // OPEN_WAIT; 429: its limit, 5 a minute: said, tried again)
        if !matches!(code, 403 | 429) || now() >= if code == 403 { open_end } else { end } {
            break (code, d);
        }
        if code == 403 {
            say(&format!("這台的金鑰還不能登記：{}", err(&d).unwrap_or_else(|| "請站長在 Nook 按「允許新機器登記」".into())));
            ask_open(site, what);
        }
        std::thread::sleep(std::time::Duration::from_secs(20)); // (the site takes 5 a minute)
    };
    let reg = jv(&d, "reg_id").ok_or(format!("網站不收這台的登記（HTTP {code}）：{}", err(&d).unwrap_or_default()))?;
    say(&format!("這台的金鑰{}要登記：到 Nook 按同意（或開 {}），連結會跟著一起核准", fp().map(|f| format!("（指紋 {f}）")).unwrap_or_default(), jv(&d, "approve_url").unwrap_or_default()));
    keep(&rf, format!("{reg}\n").as_bytes()).then_some((reg, false)).ok_or("存不了登記 id".into())
}
/// the registration REG waited for (jay's yes on the site): the machine id, kept; denied or expired: HOST.reg gone, asked anew
/// next time. No answer from the site (it could not be reached, or the wait ran out): HOST.reg kept, the next kit link asks
/// after the same one: the site knows this key now and refuses to register it twice (#831)
fn approved(site: &str, reg: &str) -> Result<String, String> {
    let f = dir().join(format!("{}.id", host(site)));
    let d = poll(site, &format!("{API_MACHINES}/{reg}"), None, reg, 5);
    let id = d.as_ref().ok().and_then(|d| jv(d, "machine_id").filter(|_| jv(d, "status").as_deref() == Some("approved")));
    let Some(id) = id else {
        return Err(match d {
            Ok(d) => {
                let _ = crate::nf::remove_file(f.with_extension("reg"));
                format!("登記沒成：{}", jv(&d, "status").or_else(|| err(&d)).unwrap_or_default())
            }
            Err(e) => e,
        });
    };
    if !keep(&f, format!("{id}\n").as_bytes()) {
        return Err("存不了機器 id".into());
    }
    let _ = crate::nf::remove_file(f.with_extension("reg"));
    Ok(id)
}
fn json(s: &str) -> String {
    String::from_utf8_lossy(&crate::claude::json_str(s.as_bytes())).into_owned()
}

/// the token pair in D kept as NAME's (its access token's end from expires_in; the scopes the site gave, its scope, kept too:
/// a refresh gives them, so a pair kept before is known within one access token's life)
fn store(name: &str, d: &crate::json::Doc) -> Result<String, String> {
    let (Some(a), Some(r)) = (jv(d, "access_token"), jv(d, "refresh_token")) else {
        return Err(format!("沒拿到 token：{}", err(d).unwrap_or_default()));
    };
    let exp = now() + jv(d, "expires_in").and_then(|x| x.parse::<i64>().ok()).unwrap_or(900);
    let sc = jv(d, "scope").map_or(String::new(), |x| format!(",\"scope\":{}", json(&x)));
    let j = format!("{{\"access_token\":{},\"refresh_token\":{},\"expires_at\":{exp}{sc}}}\n", json(&a), json(&r));
    keep(&dir().join(format!("{name}.json")), j.as_bytes()).then_some(a).ok_or("存不了 token".into())
}

/// (#829) the scopes of SC NAME's kept pair was not given (the role's yaml asks more since: 12/21 editor-fin's link had no
/// knowledge:write and its first save failed); empty: none missing, or not known (no pair, or kept before the site's scope was)
fn short(name: &str, sc: &[String]) -> Vec<String> {
    let d = crate::nf::read(dir().join(format!("{name}.json"))).ok().and_then(|b| crate::json::Doc::parse(&b).ok());
    let Some(have) = d.and_then(|d| jv(&d, "scope")) else { return Vec::new() };
    sc.iter().filter(|x| !have.split_whitespace().any(|h| h == x.as_str())).cloned().collect()
}

/// kit link NAME: a link asked and waited for, its tokens kept
fn link(name: &str) -> Result<(), String> {
    let (s, sc) = (site(name)?, scopes(name)?);
    // (one at a time per name: a cell's headers_helper and a loop asked together sent two links for one name, 12/19; the second
    // waits, then finds the pair kept)
    let lk = crate::nf::OpenOptions::new().create(true).truncate(false).write(true).open(mkdir().map_err(|e| e.to_string())?.join(format!("{name}.linking"))).map_err(|e| e.to_string())?;
    lk.lock().map_err(|e| e.to_string())?;
    let growing = dir().join(format!("{name}.json")).is_file();
    if growing {
        let m = short(name, &sc);
        if m.is_empty() {
            say(&format!("{name} 已經連上了"));
            return Ok(());
        }
        // (the pair kept is used until the new one comes: what it has keeps working meanwhile)
        say(&format!("{name} 的連結少了 {}：重新要一次", m.join(", ")));
    }
    // (#829) the larger set not had: kept in NAME.declined, so header does not ask it again by itself (t2j on 8c2db769: a
    // tired yes would undo his no, as with NAME.stopped); refused: until asked by hand or the yaml asks another set.
    // (#1303) The hand-over's: his no stands until someone starts it by hand; when it was asked, for again()
    if name == HAND {
        let _ = keep(&asked(), format!("{}\n", now()).as_bytes());
    }
    let no = |refused: bool, e: String| {
        if name == HAND && refused {
            stop(name);
        }
        if growing {
            let _ = keep(&declined(name), format!("{}\t{}\t{}\n", set(&sc), if refused { "refused" } else { "later" }, now()).as_bytes());
        }
        e
    };
    let what = format!("{name}：{}", sc.join(", "));
    let (mut id, ok) = machine(&s, &what)?;
    let (code, d) = call(&s, "/api/v1/auth/links", Some(&format!("{{\"scopes\":[{}]}}", sc.iter().map(|x| json(x)).collect::<Vec<_>>().join(","))), Some(&id))?;
    let Some(dc) = jv(&d, "device_code") else {
        if !ok && code == 401 {
            let _ = crate::nf::remove_file(dir().join(format!("{}.reg", host(&s)))); // (the registration expired or denied: anew next time)
        }
        // (400: the site gives no tier with just these scopes; asked again it says the same)
        return Err(no(code == 400, format!("網站不收連結請求（HTTP {code}）：{}", err(&d).unwrap_or_default())));
    };
    if ok {
        say(&format!("{name} 要連結：到 Nook 按同意"));
        ask_link(&s, name, &sc, &jv(&d, "link_id").unwrap_or_default());
    } else {
        ask_approve(&s, &what, &id);
        id = approved(&s, &id).map_err(|e| no(e.contains("denied"), e))?; // (his yes for the machine took this link too)
    }
    let d = poll(&s, "/api/v1/auth/links/token", Some(&format!("{{\"device_code\":{}}}", json(&dc))), &id, jv(&d, "interval").and_then(|x| x.parse().ok()).unwrap_or(5)).map_err(|e| no(false, e))?;
    store(name, &d).map_err(|e| no(matches!(err(&d).as_deref(), Some("access_denied" | "revoked")), e))?;
    let _ = crate::nf::remove_file(stopped(name)); // (asked by hand after jay stopped it: going again)
    let m = short(name, &sc);
    if !m.is_empty() {
        return Err(no(true, format!("{name} 連上了，但網站給的少了 {}", m.join(", "))));
    }
    let _ = crate::nf::remove_file(declined(name));
    say(&format!("{name} 連上了"));
    Ok(())
}

/// NAME.declined: a larger set of scopes asked for a kept pair and not had (SET, refused|later, when)
fn declined(name: &str) -> PathBuf {
    dir().join(format!("{name}.declined"))
}
/// scopes as one set: sorted, a space between
fn set(sc: &[String]) -> String {
    let mut v = sc.to_vec();
    v.sort();
    v.join(" ")
}
/// header may ask SC for NAME by itself: not refused for this same set, and not waited for in vain within a day
fn may_ask(name: &str, sc: &[String]) -> bool {
    let d = crate::nf::read_to_string(declined(name)).unwrap_or_default();
    let v: Vec<&str> = d.trim_end().split('\t').collect();
    match v[..] {
        [s, k, t] if s == set(sc) => k != "refused" && now() - t.parse::<i64>().unwrap_or(0) >= 86400,
        _ => true,
    }
}

/// NAME.stopped: jay stopped the link in Nook; none asked again by itself (a tired yes would undo his stop), only kit link NAME
fn stopped(name: &str) -> PathBuf {
    dir().join(format!("{name}.stopped"))
}
pub(crate) fn stop(name: &str) -> bool {
    keep(&stopped(name), format!("{}\n", now()).as_bytes())
}
pub(crate) fn is_stopped(name: &str) -> bool {
    stopped(name).is_file()
}
/// this machine is signed in to NAME, as far as its files say: nothing is asked
pub(crate) fn has(name: &str) -> bool {
    !is_stopped(name) && dir().join(format!("{name}.json")).is_file()
}
/// when the hand-over's link was last asked of him; none: never set up here
fn asked() -> PathBuf {
    dir().join(format!("{HAND}.asked"))
}
/// (#1303) the hand-over's link is gone (its 30 days up): asked of him again by itself, once a day; never set up: not asked
pub(crate) fn again() {
    let at = crate::nf::read_to_string(asked()).ok().and_then(|x| x.trim().parse::<i64>().ok());
    if at.is_some_and(|t| now() - t >= 86400) && !is_stopped(HAND) {
        asking(HAND);
    }
}
fn stopped_say(name: &str) -> String {
    format!("{name} 已被站長中止，要再連請手動跑 kit link {name}")
}

/// NAME's access token, refreshed when near its end, or when the one kept is BAD (the site just refused it); None: no link (none yet, or its 30 days up: asked again); stopped: Err
pub(crate) fn token(name: &str, bad: Option<&str>) -> Result<Option<String>, String> {
    let f = dir().join(format!("{name}.json"));
    if stopped(name).is_file() {
        return Err(stopped_say(name));
    }
    if !f.is_file() {
        return Ok(None);
    }
    let lk = crate::nf::OpenOptions::new().create(true).truncate(false).write(true).open(dir().join(format!("{name}.lock"))).map_err(|e| e.to_string())?;
    lk.lock().map_err(|e| e.to_string())?; // (one refresh for every cell: a second one waits, then reads the new pair)
    let d = crate::json::Doc::parse(&crate::nf::read(&f).map_err(|e| e.to_string())?).map_err(|_| "token 檔壞了".to_string())?;
    let exp = jv(&d, "expires_at").and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
    let have = jv(&d, "access_token");
    if exp - now() > EARLY && (bad.is_none() || have.as_deref() != bad) {
        return Ok(have);
    }
    let s = site(name)?;
    // (only an approved machine refreshes: registering here would ask jay again for a pair it cannot renew)
    let id = crate::nf::read_to_string(dir().join(format!("{}.id", host(&s)))).ok().map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).ok_or(format!("這台的機器號（{}.id）不見了，換不了 token：請把它找回來", host(&s)))?;
    let r = jv(&d, "refresh_token").unwrap_or_default();
    let (code, nd) = call(&s, "/api/v1/auth/links/refresh", Some(&format!("{{\"refresh_token\":{}}}", json(&r))), Some(&id))?;
    if jv(&nd, "access_token").is_some() {
        return store(name, &nd).map(Some);
    }
    match err(&nd).as_deref() {
        Some("revoked") => {
            // the mark first: unwritten, the (revoked) pair stays and the next call meets revoked again, never asks anew
            if !stop(name) {
                return Err(format!("{}（{} 寫不進去）", stopped_say(name), stopped(name).display()));
            }
            let _ = crate::nf::remove_file(&f);
            return Err(stopped_say(name));
        }
        Some("invalid_grant" | "expired_token") => {
            let _ = crate::nf::remove_file(&f); // (its 30 days are up: asked again, from the start)
            return Ok(None);
        }
        _ => {}
    }
    Err(format!("換不了 token（HTTP {code}）"))
}

const UNSENT: &str = "請求沒有送出：這裡寫不到連結的資料夾（agent 的沙箱裡本來就不行，用給你的 MCP 工具就好）";
/// kit link NAME started in the background, unless one is asking already (NAME.asking held); false: not asked, its
/// folder is not written to from here (an agent's sandbox)
fn asking(name: &str) -> bool {
    let Ok(f) = crate::nf::OpenOptions::new().create(true).truncate(false).write(true).open(mkdir().unwrap_or_else(|_| dir()).join(format!("{name}.asking"))) else { return false };
    if f.try_lock().is_err() {
        return true;
    }
    drop(f);
    let me = std::env::current_exe().map(|x| x.into_os_string()).unwrap_or_else(|_| "kit".into());
    Command::new(me).args(["link", name, "--asking"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok()
}

/// kit link header NAME (the MCP's headersHelper): {"Authorization":"Bearer …"} on stdout; none: a link started in the
/// background (jay's yes in Nook), and exit 1 so Claude says the MCP could not connect yet
fn header(name: &str) -> i32 {
    if name == HAND {
        say("這一條只給 kit talk pull 用，不印");
        return 1;
    }
    match token(name, None) {
        Ok(Some(t)) => {
            put(false, format!("{{\"Authorization\":{}}}\n", json(&format!("Bearer {t}"))).as_bytes());
            // (#829) the role's yaml asks scopes this pair has not: asked now, as the cell starts, not at its first failed call
            let sc = scopes(name).unwrap_or_default();
            let m = short(name, &sc);
            if !m.is_empty() && may_ask(name, &sc) {
                let sent = asking(name);
                say(&format!("{name} 少了 {}：{}", m.join(", "), if sent { "已送出請求，站長在 Nook 按同意後重連（/mcp）就有" } else { UNSENT }));
            } else if !m.is_empty() {
                say(&format!("{name} 少了 {}：上次站長沒核准（或沒按），不再自己問；真的要，手動跑 kit link {name}", m.join(", ")));
            }
            0
        }
        Ok(None) => {
            let sent = asking(name);
            say(&if sent { format!("{name} 還沒連結：已送出請求，到 Nook 按同意後重連（/mcp）") } else { format!("{name} 還沒連結，或這裡讀不到：{UNSENT}") });
            1
        }
        Err(e) => {
            say(&format!("{name}：{e}"));
            1
        }
    }
}

fn status() -> i32 {
    let Ok(rd) = crate::nf::read_dir(dir()) else {
        say("這台還沒有連結");
        return 0;
    };
    let mut v: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(str::to_string)).collect();
    v.sort();
    for n in &v {
        let d = crate::nf::read(dir().join(format!("{n}.json"))).ok().and_then(|b| crate::json::Doc::parse(&b).ok());
        let left = d.and_then(|d| jv(&d, "expires_at")).and_then(|x| x.parse::<i64>().ok()).map_or(0, |e| e - now());
        put(false, format!("{n}\t{}\n", if left > 0 { format!("access 還有 {} 分", left / 60) } else { "access 到期，下次用時換".into() }).as_bytes());
    }
    if v.is_empty() {
        say("這台還沒有連結");
    }
    0
}

pub fn main(a: &[B]) -> i32 {
    let a: Vec<String> = a.iter().map(|x| String::from_utf8_lossy(x).into_owned()).collect();
    let ok = |n: &str| !n.is_empty() && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_');
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["status"] => status(),
        // (a disk that takes HANDOFF.json for handoff.json: by another spelling it would be a link like any other, and be printed)
        [n] | [n, "--asking"] | ["header", n] if n != HAND && n.eq_ignore_ascii_case(HAND) => {
            put(true, format!("{USE}\n").as_bytes());
            2
        }
        ["header", n] if ok(n) => header(n),
        [n] | [n, "--asking"] if ok(n) && n != "header" => {
            // (--asking: started by header; held so a second cell does not ask again while this one waits)
            let _hold = (a.len() == 2).then(|| crate::nf::OpenOptions::new().create(true).truncate(false).write(true).open(mkdir().unwrap_or_else(|_| dir()).join(format!("{n}.asking"))).ok().filter(|f| f.try_lock().is_ok())).flatten();
            if a.len() == 2 && (_hold.is_none() || stopped(n).is_file()) {
                return 0;
            }
            let r = link(n);
            unask();
            match r {
                Ok(()) => 0,
                Err(e) => {
                    say(&e);
                    1
                }
            }
        }
        _ => {
            put(true, format!("{USE}\n").as_bytes());
            2
        }
    }
}
