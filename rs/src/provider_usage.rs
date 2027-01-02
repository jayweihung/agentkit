//! Read the current ChatGPT account, usage through Codex. Never read credentials.
use crate::json::Doc;
use crate::sh::{Sh, B};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(crate) fn codex() -> Option<PathBuf> {
    crate::sh::in_path("codex")
}

// Use a single stdio server, with one deadline covering startup and all RPCs.
// No threads, turns or prompts are created in Codex. Closing stdin also tells
// a server under npm's .cmd shim to exit even if we can only kill its parent.
fn probe(exe: &Path, conf: &Path) -> Option<B> {
    let stamp = generation()?;
    let mut child = Command::new(exe)
        .arg("app-server")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let result = (|| {
        let mut input = child.stdin.take()?;
        let stdout = child.stdout.take()?;
        let (tx, rx) = std::sync::mpsc::sync_channel(4);
        std::thread::spawn(move || {
            let reader = BufReader::new(stdout.take(8 << 20));
            for line in reader.split(b'\n').map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let deadline = Instant::now() + Duration::from_secs(6);
        let mut call = |id: u8, msg: &str| {
            writeln!(input, "{msg}").ok()?;
            loop {
                let line = rx
                    .recv_timeout(deadline.checked_duration_since(Instant::now())?)
                    .ok()?;
                let reply = Doc::parse(&line).ok()?;
                if reply
                    .get(b"id", b".")
                    .is_some_and(|v| v.trim_ascii() == [b'0' + id])
                {
                    return reply.get(b"error", b".").is_none().then_some(reply);
                }
            }
        };
        call(
            1,
            r#"{"id":1,"method":"initialize","params":{"clientInfo":{"name":"kit","version":"1"},"capabilities":{"experimentalApi":true}}}"#,
        )?;
        let info = call(
            2,
            r#"{"method":"initialized"}
{"id":2,"method":"account/read","params":{"refreshToken":false}}"#,
        )?;
        if !logged_in(&info)? {
            return Some(b"false".to_vec());
        }
        // Workspace routing is experimental and nullable even when signed in.
        let Some((account, user)) = identity(&info) else {
            return Some(b"true".to_vec());
        };

        // Cache only sanitized numbers for display. Switching in either direction
        // requires fresh confirmation from the same server as account/read.
        let quota = latest(conf, &account, &user, false, || {
            let doc = call(3, r#"{"id":3,"method":"account/rateLimits/read"}"#)?;
            (generation()? == stamp).then_some(doc)
        });
        // Store only an opaque reference to the existing, independently expiring
        // numeric cache. Never extend its lifetime by copying the quota.
        Some(match quota {
            Ok(Some(_)) => fingerprint(&account, &user).into_bytes(),
            Ok(None) => b"true".to_vec(),
            Err(AccountConflict) => B::new(),
        })
    })();
    let _ = child.kill();
    let _ = child.wait();
    result.filter(|_| generation().as_ref() == Some(&stamp))
}

fn logged_in(info: &Doc) -> Option<bool> {
    if info.get(b"result.account", b".")?.trim_ascii() == b"null" {
        return Some(false);
    }
    match info.get(b"result.account.type", b".")?.trim_ascii() {
        br#""chatgpt""# => Some(true),
        br#""apiKey""# => Some(false),
        _ => None,
    }
}

fn id(doc: &Doc, path: &[u8]) -> Option<B> {
    let v = doc.get(path, b".")?;
    let name = v.trim_ascii().strip_prefix(b"\"")?.strip_suffix(b"\"")?;
    (!name.trim_ascii().is_empty()).then(|| name.to_vec())
}

fn identity(info: &Doc) -> Option<(B, B)> {
    Some((
        id(info, b"result.workspaceRouting.chatgptAccountId")?,
        id(info, b"result.userId")?,
    ))
}

fn plain(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 0x400 == 0 // neither a junction nor another reparse point
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        !m.is_symlink() && (m.is_dir() || m.nlink() == 1)
    }
}

// Refuse links at open time, including a dangling lock pointing outside ctx.
fn cache_file(path: &Path, lock: bool) -> io::Result<fs::File> {
    let mut opts = crate::nf::OpenOptions::new();
    opts.read(!lock).write(lock).create(lock);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(crate::os::NOFOLLOW_NONBLOCK);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        opts.custom_flags(0x00200000); // FILE_FLAG_OPEN_REPARSE_POINT
    }
    let file = opts.open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || !plain(&meta) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(file)
}

#[cfg(test)]
fn cached(conf: &Path, name: &str, seconds: u64, get: impl FnOnce() -> B) -> Option<B> {
    record(conf, name, seconds, b"", || Some(get()))
}

fn location(conf: &Path, name: &str, create: bool) -> Option<(PathBuf, String)> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut h = DefaultHasher::new();
    crate::rest::codex_home().hash(&mut h);
    let parent = conf.symlink_metadata().ok()?;
    if !parent.is_dir() || !plain(&parent) {
        return None;
    }
    let dir = conf.join("ctx");
    if create {
        match crate::nf::create_dir(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(_) => return None,
        }
    }
    let meta = dir.symlink_metadata().ok()?;
    if !meta.is_dir() || !plain(&meta) {
        return None;
    }
    let name = format!("codex-{name}-{:x}", h.finish());
    Some((dir, name))
}

// Atomic replacement lets a poll read the last complete snapshot even while
// another process holds the writer lock for the duration of an RPC.
fn read_record(path: &Path, generation: &[u8]) -> io::Result<Option<(B, u64)>> {
    let mut file = match cache_file(path, false) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let meta = file.metadata()?;
    let Ok(age) = meta.modified()?.elapsed() else {
        return Ok(None);
    };
    if meta.len() > 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = B::new();
    file.read_to_end(&mut data)?;
    Ok(data
        .strip_prefix(generation)
        .map(|v| (v.to_vec(), age.as_secs())))
}

fn record(
    conf: &Path,
    name: &str,
    seconds: u64,
    generation: &[u8],
    get: impl FnOnce() -> Option<B>,
) -> Option<B> {
    let (dir, name) = location(conf, name, true)?;
    let cache = dir.join(&name);
    let lock = cache_file(&cache.with_extension("lock"), true).ok()?;
    lock.try_lock().ok()?;
    if let Some((data, age)) = read_record(&cache, generation).ok()? {
        if age < seconds {
            return Some(data);
        }
    }
    let result = match get() {
        Some(data) => data,
        None if seconds == 0 => return None, // a switch always needs live evidence
        None => {
            // Keep the original timestamp, even across repeated failed probes.
            // A long RPC may have crossed the expiry boundary.
            if let Some((data, _)) = read_record(&cache, generation)
                .ok()?
                .filter(|(_, age)| *age < EXPIRE)
            {
                return Some(data);
            }
            B::new() // cold failure: throttle retries with an unknown result
        }
    };
    let saved = crate::provider::write_record(&dir, &name, &[generation, &result].concat());
    // A concurrent fork can briefly retain a duplicate of this open descriptor.
    lock.unlock().ok()?;
    saved.then_some(result)
}

struct Quota {
    windows: Vec<Window>,
}

struct Window {
    pct: f64,
    minutes: u32,
    reset: i64,
}

// Never infer quota from rollout events: a single Codex home can contain
// conversations for several accounts. A model's own limit is not account-wide.
fn limits(doc: &Doc) -> Option<B> {
    let get = |key: &str| doc.get(key.as_bytes(), b".");
    if get("result.rateLimits.limitId")?.trim_ascii() != br#""codex""# {
        return None;
    }
    let mut data = get("result.ordinaryUsageAllowed")?;
    if !matches!(data.trim_ascii(), b"true" | b"false") {
        return None;
    }
    for key in ["primary", "secondary"] {
        let path = format!("result.rateLimits.{key}");
        if get(&path)?.trim_ascii() == b"null" {
            continue;
        }
        for field in ["usedPercent", "windowDurationMins", "resetsAt"] {
            let value = get(&format!("{path}.{field}"))?;
            if !value
                .trim_ascii()
                .iter()
                .all(|b| b.is_ascii_digit() || *b == b'.')
            {
                return None;
            }
            data.extend_from_slice(&value);
        }
    }
    Some(data)
}

pub(crate) fn fingerprint(account: &[u8], user: &[u8]) -> String {
    crate::rootd::hex(&crate::sha::sha256(&crate::sh::cat(&[
        b"codex\0", account, b"\0", user,
    ])))
}

#[derive(Debug)]
struct AccountConflict;

fn latest(
    conf: &Path,
    account: &[u8],
    user: &[u8],
    switching: bool,
    read: impl FnOnce() -> Option<Doc>,
) -> Result<Option<Quota>, AccountConflict> {
    // A workspace can have multiple users. Keep only the digest in cache names and handoffs.
    let identity = fingerprint(account, user);
    let name = format!("usage-{identity}");
    let Some(stamp) = generation() else {
        return Ok(None);
    };
    let mut conflict = false;
    let data = record(
        conf,
        &name,
        if switching { 0 } else { REFRESH },
        &stamp,
        || {
            let doc = read()?;
            if id(&doc, b"result.accountId")? != account {
                // Discard the old numeric cache and its login pointer. A missing
                // or malformed reply alone still permits a same-login fallback.
                conflict = true;
                return Some(B::new());
            }
            let data = limits(&doc)?;
            // Two null windows leave just the boolean. Invalid numeric data
            // is a failed refresh, not an authoritative empty result.
            if !matches!(data.trim_ascii(), b"true" | b"false") {
                quota(&data)?;
            }
            (generation()? == stamp).then_some(data)
        },
    );
    if conflict {
        return Err(AccountConflict);
    }
    Ok(data.as_deref().and_then(quota))
}

fn quota(data: &[u8]) -> Option<Quota> {
    let mut fields = std::str::from_utf8(data).ok()?.lines();
    fields.next()?.parse::<bool>().ok()?;
    let mut windows = Vec::new();
    while let Some(p) = fields.next() {
        let pct = p.parse().ok()?;
        let minutes = fields.next()?.parse().ok()?;
        let reset = fields.next()?.parse::<i64>().ok()?.checked_mul(1000)?;
        if !(0.0..=100.0).contains(&pct) || minutes == 0 || reset <= 0 || windows.len() >= 2 {
            return None;
        }
        windows.push(Window {
            pct,
            minutes,
            reset,
        });
    }
    (!windows.is_empty()).then_some(Quota { windows })
}

// Follow existing links and identify the target, even across a same-mtime
// replacement. No credential contents. Keychain-only logins rely on the TTL.
fn generation() -> Option<B> {
    let path = crate::rest::codex_home().join("auth.json");
    #[cfg(unix)]
    let opened = path.metadata();
    #[cfg(windows)]
    let opened = {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_READ_ATTRIBUTES only. Use this same handle for the file type,
        // length, id and times, even when the path is replaced mid-query.
        crate::nf::OpenOptions::new().access_mode(0x80).open(&path)
    };
    let file = match opened {
        Ok(f) => f,
        Err(e)
            if e.kind() == io::ErrorKind::NotFound
                && path
                    .symlink_metadata()
                    .is_err_and(|e| e.kind() == io::ErrorKind::NotFound) =>
        {
            return Some(b"-\n".to_vec())
        }
        _ => return None,
    };
    #[cfg(unix)]
    let meta = file;
    #[cfg(windows)]
    let meta = file.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Some(
            format!(
                "{}:{}:{}:{}:{}:{}:{}\n",
                meta.dev(),
                meta.ino(),
                meta.ctime(),
                meta.ctime_nsec(),
                meta.mtime(),
                meta.mtime_nsec(),
                meta.len()
            )
            .into_bytes(),
        )
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::{AsRawHandle, RawHandle};
        #[link(name = "kernel32")]
        extern "system" {
            fn GetFileInformationByHandleEx(
                file: RawHandle,
                class: u32,
                info: *mut std::ffi::c_void,
                size: u32,
            ) -> i32;
        }
        let mut id = [0u64; 3];
        let mut basic = [0u64; 5];
        // SAFETY: FileIdInfo (18) holds the volume and 128-bit file id.
        // FileBasicInfo (0) has four 64-bit times and the attributes.
        for (class, buf) in [(18, &mut id[..]), (0, &mut basic[..])] {
            if unsafe {
                GetFileInformationByHandleEx(
                    file.as_raw_handle(),
                    class,
                    buf.as_mut_ptr().cast(),
                    std::mem::size_of_val(buf) as u32,
                )
            } == 0
            {
                return None;
            }
        }
        Some(
            format!(
                "{id:?}:{}:{}:{}:{}\n",
                basic[0],
                basic[2],
                basic[3],
                meta.len()
            )
            .into_bytes(),
        )
    }
}

// The phone polls every 30 seconds. Refresh ahead of expiry, and allow
// one missed poll. A login/logout still invalidates both values immediately.
const REFRESH: u64 = 20;
const EXPIRE: u64 = 65;

fn snapshot(conf: &Path, name: &str, stamp: &[u8]) -> Option<(B, u64)> {
    let (dir, key) = location(conf, name, false)?;
    read_record(&dir.join(key), stamp)
        .ok()?
        .filter(|(_, age)| *age < EXPIRE)
}

pub(crate) fn scoped() -> bool {
    std::env::var_os("HC_SCOPE").is_some_and(|scope| !scope.is_empty())
}

fn account(conf: &Path, worker: bool, refresh: &mut bool, stamp: &[u8]) -> Option<B> {
    if !crate::rest::codex_home().is_dir() {
        return None;
    }
    if worker {
        return record(conf, "login", REFRESH, stamp, || {
            let result = probe(&codex()?, conf)?;
            (generation()? == stamp).then_some(result)
        });
    }
    let login = snapshot(conf, "login", stamp);
    if login.as_ref().is_none_or(|(_, age)| *age >= REFRESH) {
        // machine.exec ends its entire Job when status exits. The caller
        // must request a separate exec, which stays alive until the probe ends.
        if scoped() {
            *refresh = true;
        } else if std::env::var_os("HC_PEER").is_none() {
            let mut cmd = crate::hooks::kit_self();
            cmd.args(["status", "--json", "--refresh-codex"]);
            crate::task_w::patrol::detached(&mut cmd);
        }
    }
    login.map(|(data, _)| data)
}

/// (#1362) the ChatGPT login here has room for a cell more: asked now (as fresh as the panel's numbers). Err: why not
pub(crate) fn room(conf: &Path) -> Result<(), String> {
    room_under(conf, 95.0)
}
/// room, FULL percent used or more: none
pub(crate) fn room_under(conf: &Path, full: f64) -> Result<(), String> {
    let stamp = generation().ok_or("讀不到 Codex 的登入")?;
    // (one answer that did not come is remembered as unknown for REFRESH: asked once more after that)
    let ask = || account(conf, true, &mut false, &stamp);
    let mut id = ask();
    if id.as_ref().is_none_or(|x| x.is_empty()) {
        std::thread::sleep(Duration::from_secs(REFRESH + 1));
        id = ask();
    }
    let id = id.filter(|id| id.len() == 64).ok_or("Codex 沒有用 ChatGPT 登入，或問不到")?;
    let (data, _) = snapshot(conf, &format!("usage-{}", crate::sh::s(&id)), &stamp).ok_or("問不到 ChatGPT 的額度")?;
    let q = quota(&data).ok_or("看不懂 ChatGPT 的額度")?;
    if !data.starts_with(b"true") || q.windows.iter().any(|w| w.pct >= full) {
        return Err("ChatGPT 的額度也快用完了".into());
    }
    Ok(())
}
pub(crate) fn status_json(sh: &Sh, worker: bool) -> B {
    let cells = || {
        crate::nf::read_dir(sh.conf.join("tabs"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.file_name().into_encoded_bytes())
            .filter(|id| {
                crate::agents::tab_bad(id).is_none()
                    && crate::llm::does(&sh.tab_get(id, b"tool"), crate::llm::Llm::usage_from_cli)
                    && crate::pending::alive(&sh.tab_get(id, b"pid"))
            })
            .count()
    };
    account_json(sh, worker, cells)
}

fn account_json(sh: &Sh, worker: bool, cells: impl FnOnce() -> usize) -> B {
    let mut refresh = false;
    let stamp = generation();
    let state = stamp
        .as_deref()
        .and_then(|s| account(&sh.conf, worker, &mut refresh, s));
    let (mut logged_in, usage) = match state.as_deref() {
        Some(b"false") => ("false", None),
        Some(b"true") => ("true", None),
        Some(id) if id.len() == 64 && id.iter().all(u8::is_ascii_hexdigit) => {
            let name = format!("usage-{}", crate::sh::s(id));
            let data = stamp
                .as_deref()
                .and_then(|s| snapshot(&sh.conf, &name, s))
                .map(|(data, _)| data);
            ("true", data.as_deref().and_then(quota))
        }
        _ => ("null", None),
    };
    let cells = cells();
    let mut windows = Vec::new();
    if let Some(q) = usage {
        let now = sh.now() * 1000;
        for w in q.windows.into_iter().filter(|w| w.reset > now) {
            windows.push(format!(
                r#"{{"minutes":{},"pct":{},"resets_at":{}}}"#,
                w.minutes,
                w.pct.floor(),
                w.reset
            ));
        }
    }
    // A login can change while reading the quota or checking many host PIDs.
    // Discard both account fields together, and request a fresh scoped poll.
    if generation() != stamp {
        logged_in = "null";
        windows.clear();
        refresh = true;
    }
    format!(r#"{{"logged_in":{logged_in},"host_cells":{cells},"refresh":{refresh},"windows":[{}],"opus":"GPT-6.3 Astra high","sonnet":"GPT-6.2 Sol medium"}}"#, windows.join(",")).into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_write_failure_does_not_authorize_switching() {
        let dir = std::env::temp_dir().join(format!("kit-usage-conflict-{}", std::process::id()));
        crate::nf::create_dir(&dir).unwrap();
        assert_eq!(cached(&dir, "quota", 0, || vec![1]), Some(vec![1]));
        let file = crate::nf::read_dir(dir.join("ctx"))
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_none())
            .unwrap();
        let result = cached(&dir, "quota", 0, || {
            crate::nf::remove_file(&file).unwrap();
            crate::nf::create_dir(&file).unwrap();
            vec![1]
        });
        assert_eq!(result, None);
        assert!(file.is_dir());
        crate::nf::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn cache_refuses_linked_directory_file_and_lock() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!("kit-usage-links-{}", std::process::id()));
        let ctx = dir.join("ctx");
        let outside = dir.join("outside");
        crate::nf::create_dir(&dir).unwrap();
        crate::nf::create_dir(&outside).unwrap();
        let read = |ttl| cached(&dir, "quota", ttl, || vec![1]);
        symlink(&outside, &ctx).unwrap();
        assert_eq!(read(60), None);
        assert_eq!(crate::nf::read_dir(&outside).unwrap().count(), 0);
        crate::nf::remove_file(&ctx).unwrap();
        assert_eq!(read(60), Some(vec![1]));
        let file = crate::nf::read_dir(&ctx)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_none())
            .unwrap();
        let target = outside.join("record");
        crate::nf::write(&target, [7]).unwrap();
        crate::nf::remove_file(&file).unwrap();
        symlink(&target, &file).unwrap();
        assert_eq!(read(60), None);
        assert_eq!(read(0), None);
        assert_eq!(crate::nf::read(&target).unwrap(), [7]);
        crate::nf::remove_file(&file).unwrap();
        let lock = file.with_extension("lock");
        crate::nf::remove_file(&lock).unwrap();
        symlink(outside.join("missing"), &lock).unwrap();
        assert_eq!(read(0), None);
        assert!(!outside.join("missing").exists());
        crate::nf::remove_dir_all(dir).unwrap();
    }

    const INFO: &str = r#"{"id":2,"result":{"account":{"type":"chatgpt"},"workspaceRouting":{"chatgptAccountId":"workspace"},"userId":"user"}}"#;
    const RATE: &str = r#"{"id":3,"result":{"accountId":"workspace","ordinaryUsageAllowed":true,"rateLimits":{"limitId":"codex","primary":{"usedPercent":99.9,"windowDurationMins":300,"resetsAt":200},"secondary":{"usedPercent":100,"windowDurationMins":10080,"resetsAt":100}}}}"#;

    #[test]
    fn only_the_chatgpt_login_counts() {
        let login = |s: &str| logged_in(&Doc::parse(s.as_bytes()).unwrap());
        assert_eq!(login(INFO), Some(true));
        assert_eq!(login(&INFO.replace("chatgpt\"", "apiKey\"")), Some(false));
        assert_eq!(login(r#"{"result":{"account":null}}"#), Some(false));
        assert!(
            identity(&Doc::parse(INFO.replace("workspace\"", "\"").as_bytes()).unwrap()).is_none()
        );
    }

    #[test]
    fn previous_login_cannot_supply_display_windows() {
        let dir = std::env::temp_dir().join(format!("kit-usage-account-{}", std::process::id()));
        crate::nf::create_dir(&dir).unwrap();
        // A different user previously exhausted this same Codex home.
        cached(&dir, "quota", 0, || b"100 300 2000000000000\n".to_vec()).unwrap();
        let (account, user) = identity(&Doc::parse(INFO.as_bytes()).unwrap()).unwrap();
        let read = || Doc::parse(RATE.as_bytes()).ok();
        let old = latest(&dir, &account, &user, false, read).unwrap().unwrap();
        assert_eq!(old.windows[1].pct, 100.0);
        // A new workspace or a different user of this workspace never gets these windows.
        assert!(latest(&dir, b"new", &user, false, read).is_err());
        assert!(latest(&dir, &account, b"new", false, || None)
            .unwrap()
            .is_none());
        // Even if the display is cached, failure of the live read defers both switches.
        assert!(latest(&dir, &account, &user, true, || None)
            .unwrap()
            .is_none());
        crate::nf::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn quota_needs_a_full_unexpired_account_window() {
        let dir = std::env::temp_dir().join(format!("kit-usage-rate-{}", std::process::id()));
        crate::nf::create_dir(&dir).unwrap();
        let (account, user) = identity(&Doc::parse(INFO.as_bytes()).unwrap()).unwrap();
        let load = |s: &str| {
            latest(&dir, &account, &user, true, || {
                Doc::parse(s.as_bytes()).ok()
            })
            .ok()
            .flatten()
        };
        let room = load(&RATE.replace(":100,", ":10,")).unwrap();
        assert_eq!(room.windows[1].pct, 10.0);
        assert!(load(&RATE.replace("codex", "other")).is_none());
        assert!(load(&RATE.replace(":100,", ":101,")).is_none());
        assert!(load(&RATE.replace("resetsAt", "missing")).is_none());
        assert!(load(&RATE.replace("workspace", "wrong")).is_none());
        assert!(load("{}").is_none());
        crate::nf::remove_dir_all(dir).unwrap();
    }

    fn fake_codex(dir: &Path) -> PathBuf {
        let exe = dir.join(if cfg!(windows) { "codex.cmd" } else { "codex" });
        // Older servers can omit workspace routing without the capability.
        crate::nf::write(dir.join("basic"), "{\"id\":1,\"result\":{}}\n{\"id\":2,\"result\":{\"account\":{\"type\":\"chatgpt\"},\"userId\":\"user\"}}\n").unwrap();
        #[cfg(windows)]
        crate::nf::write(
            &exe,
            concat!(
                "@echo off\r\nif not \"%*\"==\"app-server\" exit /b 1\r\n",
                "set /p kit_init=\r\nset kit_init | findstr /R \"experimentalApi.:true\" >nul\r\n",
                "if errorlevel 1 (type \"%~dp0basic\") else (type \"%~dp0reply\")\r\nmore >nul\r\n"
            ),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            crate::nf::write(
                &exe,
                r#"#!/bin/sh
[ "$*" = app-server ] || exit 1
read -r init
case "$init" in
    *'"experimentalApi":true'*) file=reply ;;
    *) file=basic ;;
esac
cat "$(dirname "$0")/$file"
while read -r msg; do :; done
"#,
            )
            .unwrap();
            crate::nf::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
        }
        exe
    }

    #[test]
    fn login_without_workspace_is_visible_with_unknown_quota() {
        let dir = crate::os::mktemp_d("login-only").unwrap();
        let exe = fake_codex(&dir);
        let rate = RATE
            .replace("At\":100", "At\":4000000000")
            .replace("At\":200", "At\":4000000000");
        for info in [
            r#"{"account":{"type":"chatgpt"},"userId":"user"}"#,
            r#"{"account":{"type":"chatgpt"},"userId":"user","workspaceRouting":null}"#,
            r#"{"account":{"type":"chatgpt"},"workspaceRouting":{"chatgptAccountId":"workspace"}}"#,
        ] {
            crate::nf::write(
                dir.join("reply"),
                format!("{{\"id\":1,\"result\":{{}}}}\n{{\"id\":2,\"result\":{info}}}\n{rate}\n"),
            )
            .unwrap();
            let login = probe(&exe, &dir).expect("still logged in");
            assert_eq!(login, b"true");
        }
        crate::nf::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn account_poll_does_not_wait_for_codex() {
        // Isolate PATH and CODEX_HOME. The test controls when the worker runs.
        let Ok(root) = std::env::var("KIT_TEST_ACCOUNT_POLL") else {
            let dir = crate::os::mktemp_d("account-poll").unwrap();
            fake_codex(&dir);
            let path = std::env::var_os("PATH").unwrap();
            let search = std::iter::once(dir.clone()).chain(std::env::split_paths(&path));
            let output = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "provider_usage::tests::account_poll_does_not_wait_for_codex",
                ])
                .env("PATH", std::env::join_paths(search).unwrap())
                .env("KIT_TEST_ACCOUNT_POLL", &dir)
                .env("HC_SCOPE", "machine-exec")
                .env("KIT_RS", dir.join("no-worker"))
                .env("AGENTKIT_CONFIG", &dir)
                .env("CODEX_HOME", &dir)
                .output()
                .unwrap();
            crate::nf::remove_dir_all(dir).unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
            return;
        };
        let dir = Path::new(&root);
        let sh = Sh::new(dir.to_owned());
        crate::nf::write(dir.join("machine.yaml"), "").unwrap();
        crate::nf::create_dir_all(dir.join("tabs/t4")).unwrap();
        crate::nf::write(
            dir.join("tabs/t4/tab.tsv"),
            format!("tool\tcodex\npid\t{}\n", std::process::id()),
        )
        .unwrap();
        let check = |login: &str, windows: bool| {
            let text = String::from_utf8(status_json(&sh, false)).unwrap();
            assert!(
                text.contains(&format!(r#""logged_in":{login},"host_cells":1"#)),
                "{text}"
            );
            assert_eq!(text.contains(r#""windows":[]"#), !windows, "{text}");
        };
        let valid = RATE
            .replace("At\":100", "At\":4000000000")
            .replace("At\":200", "At\":4000000000");
        for (info, rate, login, windows) in [
            (INFO, valid.as_str(), "true", true),
            (r#"{"id":2,"error":{"code":1}}"#, "", "null", false),
            (r#"{"id":2,"result":{"account":null}}"#, "", "false", false),
            (r#"{"id":2,"result":{}}"#, "", "null", false),
            (INFO, r#"{"id":3,"error":{"code":1}}"#, "true", false),
        ] {
            crate::nf::write(
                dir.join("reply"),
                format!("{{\"id\":1,\"result\":{{}}}}\n{info}\n{rate}\n"),
            )
            .unwrap();
            check("null", false);
            assert!(crate::sh::s(&status_json(&sh, false)).contains(r#""refresh":true"#));
            let refresh =
                || crate::status::main(&[b"--json".to_vec(), b"--refresh-codex".to_vec()]);
            assert_eq!(refresh(), 0);
            assert!(crate::sh::s(&status_json(&sh, false)).contains(r#""refresh":false"#));
            check(login, windows);
            if windows {
                // At the phone's next 30s poll, return the last good account
                // and let a second machine.exec do the refresh in its own Job.
                let find = |prefix: &str| {
                    crate::nf::read_dir(dir.join("ctx"))
                        .unwrap()
                        .flatten()
                        .find(|e| {
                            e.path().extension().is_none()
                                && e.file_name().to_string_lossy().starts_with(prefix)
                        })
                        .unwrap()
                        .path()
                };
                let files = [find("codex-login-"), find("codex-usage-")];
                let age = |secs| {
                    for path in &files {
                        crate::nf::OpenOptions::new()
                            .write(true)
                            .open(path)
                            .unwrap()
                            .set_modified(std::time::SystemTime::now() - Duration::from_secs(secs))
                            .unwrap();
                    }
                };
                age(30);
                let old = status_json(&sh, false);
                assert!(crate::sh::s(&old).contains(r#""pct":99"#));
                assert!(crate::sh::s(&old).contains(r#""refresh":true"#));
                let reply = crate::nf::read_to_string(dir.join("reply")).unwrap();
                let current = || String::from_utf8(status_json(&sh, false)).unwrap();
                let originals = || {
                    files
                        .each_ref()
                        .map(|file| file.metadata().unwrap().modified().unwrap())
                };
                let stamps = originals();
                crate::nf::write(dir.join("reply"), "bad JSON\n").unwrap();
                assert_eq!(refresh(), 0);
                assert!(current().contains(r#""pct":99"#));
                assert_eq!(
                    originals(),
                    stamps,
                    "a failed probe cannot renew a snapshot"
                );

                let failed_rate = reply.replace(&valid, r#"{"id":3,"error":{"code":1}}"#);
                crate::nf::write(dir.join("reply"), &failed_rate).unwrap();
                assert_eq!(refresh(), 0);
                assert!(current().contains(r#""pct":99"#));
                assert_eq!(originals()[1], stamps[1]);
                age(66);
                check("null", false);
                crate::nf::write(dir.join("reply"), &reply).unwrap();
                assert_eq!(refresh(), 0);
                check("true", true);
                age(30);
                // An explicit account conflict is not a transient transport error,
                // even with a keychain-only login and an unexpired quota for A.
                let other = reply.replace(&valid, &valid.replace("workspace", "other"));
                crate::nf::write(dir.join("reply"), other).unwrap();
                assert_eq!(refresh(), 0);
                check("null", false);
                age(30);
                crate::nf::write(dir.join("reply"), &failed_rate).unwrap();
                assert_eq!(refresh(), 0);
                check("true", false);
                age(30);
                crate::nf::write(dir.join("reply"), reply.replace("99.9", "28")).unwrap();
                assert_eq!(refresh(), 0);
                assert!(current().contains(r#""pct":28"#));
                age(30);
                let no_windows = r#"{"id":3,"result":{"accountId":"workspace","ordinaryUsageAllowed":true,"rateLimits":{"limitId":"codex","primary":null,"secondary":null}}}"#;
                crate::nf::write(dir.join("reply"), reply.replace(&valid, no_windows)).unwrap();
                assert_eq!(refresh(), 0);
                check("true", false);
                age(30);
                crate::nf::write(
                    dir.join("reply"),
                    reply.replace(INFO, r#"{"id":2,"result":{"account":null}}"#),
                )
                .unwrap();
                assert_eq!(refresh(), 0);
                check("false", false);
                age(30);
                crate::nf::write(dir.join("reply"), reply.replace("99.9", "37")).unwrap();
                assert_eq!(refresh(), 0);
                assert!(crate::sh::s(&status_json(&sh, false)).contains(r#""pct":37"#));
                // A login change suppresses even a fresh, unexpired quota.
                let changed = account_json(&sh, false, || {
                    crate::nf::File::create_new(dir.join("auth.json")).unwrap();
                    2
                });
                assert!(
                    crate::sh::s(&changed)
                        .contains(r#""logged_in":null,"host_cells":2,"refresh":true,"windows":[]"#),
                    "{}",
                    crate::sh::s(&changed)
                );
                check("null", false);
                // Replacing a file (including a link's target) while preserving
                // mtime and size must invalidate both the login and the quota.
                let path = dir.join("auth.json");
                for linked in [false, true] {
                    let target = if linked {
                        #[cfg(windows)]
                        break;
                        #[cfg(unix)]
                        {
                            let target = dir.join("target");
                            // (Linux's ctime moves 1 ms at a time: renamed in the same one, it looks like the login before)
                            std::thread::sleep(Duration::from_millis(20));
                            crate::nf::rename(&path, &target).unwrap();
                            std::os::unix::fs::symlink(&target, &path).unwrap();
                            target
                        }
                    } else {
                        path.clone()
                    };
                    crate::nf::write(dir.join("reply"), &reply).unwrap();
                    assert_eq!(refresh(), 0);
                    check("true", true);
                    let replacement = dir.join("replacement");
                    crate::nf::File::create_new(&replacement)
                        .unwrap()
                        .set_modified(target.metadata().unwrap().modified().unwrap())
                        .unwrap();
                    crate::nf::rename(&replacement, &target).unwrap();
                    check("null", false);
                    crate::nf::write(dir.join("reply"), &failed_rate).unwrap();
                    assert_eq!(refresh(), 0);
                    check("true", false);
                }
            }
            for entry in crate::nf::read_dir(dir.join("ctx")).unwrap().flatten() {
                let file = crate::nf::OpenOptions::new()
                    .write(true)
                    .open(entry.path())
                    .unwrap();
                file.set_modified(std::time::UNIX_EPOCH).unwrap();
            }
        }
    }
}
