//! kit sync --hook (Claude's SessionStart hook, sync_hook): the warning when this Claude saves no transcript (transcript_check),
//! its session in its tab (tab_session), Herdr told it is idle (herdr_state idle), as unix/kit does them; a sync due (not synced
//! in the last 10 minutes): kit's lock taken, last-sync touched, and unix/kit's kit sync --hook-run started in the background
//! (sync_run.rs: kit-rs's), its words in sync.log.
use crate::card::B;
use crate::llm::{does, Llm};
use crate::sh::{cmd_out, proc_env, proc_ppid, Sh};
use std::path::Path;

fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}

/// whoever ran kit: this one's parent
fn bash_ppid() -> i64 {
    crate::os::parent_id() as i64
}
/// ps -o comm= -p P, its last part after /
pub(crate) fn comm(p: i64) -> B {
    #[cfg(windows)]
    {
        // (kit.ps1's Proc-Name: Get-Process's name, no .exe)
        let e = crate::os::procs().into_iter().find(|x| x.0 as i64 == p).map(|x| x.2).unwrap_or_default();
        return e.strip_suffix(".exe").unwrap_or(&e).as_bytes().to_vec();
    }
    #[allow(unreachable_code)]
    let c = cmd_out("ps", &["-o", "comm=", "-p", &p.to_string()]).unwrap_or_default();
    c[c.iter().rposition(|&x| x == b'/').map_or(0, |i| i + 1)..].to_vec()
}
/// the program above (6 at most, from bash's $PPID) that does F: its pid
fn above(f: fn(Llm) -> bool) -> Option<i64> {
    let (mut p, mut i) = (bash_ppid(), 0);
    let mut c = B::new();
    while i < 6 && p > 1 {
        c = comm(p);
        if does(&c, f) {
            break;
        }
        p = proc_ppid(p);
        i += 1;
    }
    does(&c, f).then_some(p)
}

const NO_TRANSCRIPT: &str = r#"{"systemMessage":"⚠ 這個 session 沒有在存對話紀錄：關掉之後 /resume 找不回來。請先叫它寫交接檔，再用會存檔的方式重開（env -u CLAUDE_CODE_CHILD_SESSION CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 claude）。","hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"WARNING: transcript saving is OFF for this session (the claude process was started with CLAUDE_CODE_CHILD_SESSION=1 and without CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1). If the user closes it, the conversation is lost and cannot be resumed. Tell the user this in your first reply (in Traditional Chinese), commit work often, and before the user closes it write a HANDOFF.md. Any Claude you launch yourself (in a new terminal or pane) must be started with: env -u CLAUDE_CODE_CHILD_SESSION CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 claude ..."}}
"#;

/// transcript_check : the SessionStart JSON (a warning) when the claude above saves no transcript
fn transcript_check() {
    if env("KIT_TRANSCRIPT_CHECK") == b"0" {
        return;
    }
    let cd = env("CLAUDE_CONFIG_DIR");
    let cd = if cd.is_empty() { [env("HOME"), b"/.claude".to_vec()].concat() } else { cd };
    let st = crate::nf::read(Path::new(&String::from_utf8_lossy(&cd).into_owned()).join("settings.json")).unwrap_or_default();
    if st.windows(16).any(|w| w == b"transcript-check") {
        return;
    }
    let Some(p) = above(Llm::session_kept) else { return };
    let e = proc_env(p.to_string().as_bytes());
    let has = |x: &[u8]| e.split(|&c| c == b'\n').any(|l| l == x);
    if !has(b"CLAUDE_CODE_CHILD_SESSION=1") || has(b"CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1") {
        return;
    }
    use std::io::Write;
    let mut o = std::io::stdout().lock();
    // (Windows: kit.ps1's words, how to start it again there)
    let t = if cfg!(windows) { NO_TRANSCRIPT.replace("env -u CLAUDE_CODE_CHILD_SESSION CLAUDE_CODE_FORCE_SESSION_PERSISTENCE=1 claude", "$env:CLAUDE_CODE_FORCE_SESSION_PERSISTENCE='1'; claude").replace("\n", "\r\n") } else { NO_TRANSCRIPT.to_string() };
    let _ = o.write_all(t.as_bytes()).and_then(|_| o.flush());
}

/// IFS= read -r -t 2 -d '' : stdin up to a NUL or its end, 2 seconds at most (what came by then)
fn read_stdin() -> B {
    use std::io::Read;
    use std::sync::{Arc, Mutex};
    let buf = Arc::new(Mutex::new(B::new()));
    let b2 = buf.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut i = std::io::stdin().lock();
        let mut c = [0u8; 4096];
        loop {
            match i.read(&mut c) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let mut g = b2.lock().unwrap();
                    if let Some(z) = c[..n].iter().position(|&x| x == 0) {
                        g.extend_from_slice(&c[..z]);
                        break;
                    }
                    g.extend_from_slice(&c[..n]);
                }
            }
        }
        let _ = tx.send(());
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
    let g = buf.lock().unwrap();
    crate::hooks::no_bom(g.clone())
}

/// herdr_state idle : Herdr told (OSC 7501) on the terminal of the first parent that has one
fn herdr_idle() {
    if env("CLAUDECODE") != b"1" {
        return;
    }
    if cfg!(windows) {
        // (Claude's hooks run in a hidden console there: hc report, as kit.ps1's Herdr-State)
        if !env("HC_TERMINAL_ID").is_empty() {
            let _ = Sh::new(crate::Kit::from_env().conf).hc(&[b"report", b"idle", b"--app", b"claude-code"]);
        }
        return;
    }
    if env("HC_TERMINAL_ID").is_empty() && crate::sh::tab_of_parents().is_empty() {
        return;
    }
    let (mut p, mut i) = (bash_ppid(), 0);
    let mut t = B::new();
    while i < 6 && p > 1 {
        t = cmd_out("ps", &["-o", "tty=", "-p", &p.to_string()]).unwrap_or_default().into_iter().filter(|&c| c != b' ').collect();
        if matches!(t.as_slice(), b"" | b"?" | b"??") {
            t.clear();
            p = proc_ppid(p);
            i += 1;
        } else {
            break;
        }
    }
    if t.is_empty() {
        return;
    }
    let dev = format!("/dev/{}", String::from_utf8_lossy(&t));
    if let Ok(mut f) = crate::nf::OpenOptions::new().append(true).open(&dev) {
        use std::io::Write;
        let _ = f.write_all(b"\x1b]7501;state=idle:app=claude-code\x1b\\");
    }
}

/// (#308) what a summary loses, given back after Claude's compact (SessionStart's stdout goes into its context): this tab's
/// actions due, its last 3 notes (#693: its own, not those of another cell in the same folder), the commits here that are on no remote
fn after_compact(sh: &Sh, tab: &[u8], j: &[u8]) -> B {
    let kit = |a: &[&[u8]]| crate::hooks::kit_cmd(a).stdout(std::process::Stdio::piped()).output().map(|o| o.stdout).unwrap_or_default();
    let notes = kit(&[b"note", b"--history", b"--tab", tab]);
    // (a note: "<when>（who）", then its lines two spaces in)
    let end = notes.split_inclusive(|&c| c == b'\n').scan(0, |n, l| {
        *n += !l.starts_with(b"  ") as usize;
        (*n <= 3).then_some(l.len())
    });
    let notes = if notes.starts_with("（".as_bytes()) { &[] } else { &notes[..end.sum()] }; // （… 還沒有人寫過進度）
    // (a folder with no remote has nothing to push to: none listed)
    let git = cmd_out("git", &["remote"]).filter(|r| !r.is_empty()).and_then(|_| cmd_out("git", &["log", "--oneline", "-n", "10", "HEAD", "--not", "--remotes"])).unwrap_or_default();
    back_words(&[("輪到你的行動（kit task stopcheck）", &kit(&[b"task", b"stopcheck"])), ("最近的進度（kit note）", notes), ("這個資料夾還沒推的 commit", &git), ("長期的做法和習慣", &standing(sh, tab).map_or_else(B::new, |f| keep_words(&f, summary_len(&crate::task_w::str_of(b"transcript_path", j)))))])
}
/// each part that has something, under its name; nothing at all: nothing
fn back_words(v: &[(&str, &[u8])]) -> B {
    let mut o = B::new();
    for (h, x) in v {
        let x = x.trim_ascii_end();
        if !x.is_empty() {
            if o.is_empty() {
                o.extend_from_slice("（kit：對話剛壓縮過，下面是現在查到的，跟摘要不同時以這裡為準）\n".as_bytes());
            }
            o.extend_from_slice(&[b"\n", h.as_bytes(), "：\n".as_bytes(), x, b"\n"].concat());
        }
    }
    o
}

/// the tab this runs in: KIT_TAB, else Herdr's; none, or no name for a folder: None
fn this_tab() -> Option<B> {
    let id = Some(env("KIT_TAB")).filter(|v| !v.is_empty()).unwrap_or_else(|| env("HC_TERMINAL_ID"));
    let ok = !id.is_empty() && id[0] != b'.' && id[0] != b'-' && id.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    ok.then_some(id)
}
/// (#1432) the tab's own file of what stays true (how things are done, how its person wants them, what lies behind), beside its
/// memory: a summary that copies all of it from the last one grows each time (12/31: 70 to 130 thousand letters in three cells).
/// Never the limits: what may not be done, what to ask first stays in each summary word for word, read or not. In its role's memory,
/// where the one in the cell can write whichever program it is, under the tab's name; one in the tab's own folder goes on, unless
/// the tab was another role's since (agents.rs bind: moved). None: whose the tab is cannot be read
fn standing(sh: &Sh, tab: &[u8]) -> Option<std::path::PathBuf> {
    let d = crate::swap::memory(sh, tab, &crate::swap::role_now(sh, tab).ok()?);
    let own = sh.tab_dir(tab).join("memory");
    let old = own.join("standing.md");
    if d == own || sh.tab_get(tab, b"moved").is_empty() && old.is_file() {
        return Some(old);
    }
    Some(d.join(format!("standing.{}.md", String::from_utf8_lossy(tab))))
}
/// its headings (## …), 、 between; none: no such file, or nothing in it
fn standing_heads(f: &Path) -> Option<String> {
    let d = String::from_utf8_lossy(&crate::nf::read_some(f, 256 << 10).ok()?).into_owned();
    (!d.trim().is_empty()).then(|| d.lines().filter_map(|l| l.strip_prefix("## ")).map(|l| l.trim().chars().take(40).collect::<String>()).take(20).collect::<Vec<_>>().join("、"))
}
/// a summary of more letters than this: its cell is asked to move what stays true into its file
const LONG: usize = 15_000;
/// the letters of the last summary in the transcript's last 8 MB (Claude may write the new one after its hooks: the one before)
fn summary_len(f: &[u8]) -> usize {
    use std::io::{Read, Seek, SeekFrom};
    let mut d = B::new();
    let _ = crate::nf::File::open(crate::sync_files::bp(f)).and_then(|mut h| {
        let n = h.metadata()?.len();
        h.seek(SeekFrom::Start(n.saturating_sub(8 << 20)))?;
        h.read_to_end(&mut d)
    });
    let l = d.split(|&c| c == b'\n').rev().find(|l| l.windows(23).any(|w| w == b"\"isCompactSummary\":true"));
    l.map_or(0, |l| String::from_utf8_lossy(&crate::hook::json_unq(&crate::hook::json_at(l, &[b"message", b"content"]))).chars().count())
}
/// what the cell of TAB remembers, as Claude reads it by itself: its index, 200 lines at most. Nothing: none yet, or a role that
/// opens no file (KIT_ONLY)
fn remembered(sh: &Sh, tab: &[u8]) -> B {
    if !env("KIT_ONLY").is_empty() {
        return B::new();
    }
    let Ok(role) = crate::swap::role_now(sh, tab) else { return B::new() };
    let f = crate::swap::memory(sh, tab, &role).join("MEMORY.md");
    let d = crate::nf::read_some(&f, 32 << 10).unwrap_or_default();
    let l: B = d.split_inclusive(|&c| c == b'\n').take(200).flatten().copied().collect();
    if l.trim_ascii().is_empty() {
        return B::new();
    }
    [format!("（kit：這格記得的事，{}：每行指到同一個資料夾的一個檔，跟手上的事有關的先打開讀；是寫的時候的情況，用之前核對）\n", f.display()).as_bytes(), &l, b"\n"].concat()
}
/// after the compact: where the file is; none yet and a long summary: to write it
fn keep_words(f: &Path, n: usize) -> B {
    let at = f.display();
    match standing_heads(f) {
        Some(h) => format!("在 {at}（{h}）：做跟那幾類有關的事之前先讀那一節\n").into_bytes(),
        None if n > LONG => format!("這份摘要約 {n} 字，每一輪都要重讀，下次還會更長。手上的事做到一個段落時，把長期有效的做法、這個人的習慣、背景搬到 {at}，每類一個「## 標題」，金鑰和密碼不寫；之後的摘要只寫一行指過去。不能做的事、要先問的事、別人給的條件不搬，照原文留在摘要\n").into_bytes(),
        None => B::new(),
    }
}
/// kit compact-hook : Claude's PreCompact, its words are taken as instructions for the summary (/compact and by itself)
pub fn compact_hook_main() -> i32 {
    let Some(id) = this_tab() else { return 0 };
    let f = standing(&Sh::new(crate::Kit::from_env().conf), &id);
    let keep = match f.and_then(|f| Some((standing_heads(&f)?, f))) {
        Some((h, f)) => format!("- 做法、這個人的習慣、背景：{}（{h}）裡有的不要再抄，寫一行「長期的做法和習慣在 {}，做有關的事前先讀」；標題是限制、安全、條件的不算，照上一行原文留在摘要\n", f.display(), f.display()),
        None => String::new(),
    };
    crate::sh::put(false, format!("這份摘要不要比上一份長（上一份整份抄進來，會一次比一次長）：
- 做完、收掉的事：每件一行，寫結果和卡號或 commit；細節在卡上，不用抄
- 還沒做完的事、改到一半的檔、在等什麼、下一步：照樣寫清楚
- 這個人說的話：還沒做完的照原文；他同意過什麼、限到哪裡，還有效的照原文留；已經做完的不用再列
- 不能做的事、要先問的事、別人給的條件：一條都不能少，照原文留在摘要裡，別的檔裡有寫也一樣
{keep}").as_bytes());
    0
}

/// tab_session : the session_id of Claude's SessionStart JSON (stdin) in the tab.tsv of the tab whose agent this claude is. Codex's:
/// what it is told there alone (after a compaction; its memory, which it does not look at by itself)
fn tab_session(sh: &Sh) {
    let Some(id) = this_tab() else { return };
    let q = sh.tab_get(&id, b"pid");
    let tool = sh.tab_get(&id, b"tool");
    let kept = does(&tool, Llm::session_kept);
    let f = if kept { Llm::session_kept } else { Llm::told_at_start };
    if q.is_empty() || !does(&tool, f) {
        return;
    }
    let Some(mut p) = above(f) else { return };
    loop {
        if p.to_string().as_bytes() == q.as_slice() {
            break;
        }
        let i = proc_ppid(p);
        if i.to_string().as_bytes() == q.as_slice() {
            break;
        }
        if !(i > 1 && does(&comm(i), f)) {
            return;
        }
        p = i;
    }
    let j = read_stdin();
    let say = |x: B| {
        use std::io::Write;
        let _ = std::io::stdout().lock().write_all(&x);
    };
    if crate::task_w::str_of(b"source", &j) == b"compact" {
        say(after_compact(sh, &id, &j));
    } else if kept {
        herdr_idle();
    }
    if !kept {
        return say(remembered(sh, &id));
    }
    let s = crate::task_w::str_of(b"session_id", &j);
    if s.is_empty() || s.iter().any(|&c| !(c.is_ascii_alphanumeric() || c == b'_' || c == b'-')) {
        return;
    }
    // (#809) --fork-session gives a new id that is saved only once it is spoken to: parent, the last saved one before it, is what
    // kit open resumes when the tab is restarted before that (12/20: five cells came back blank). A new conversation has none
    let was = sh.tab_get(&id, b"session");
    if was != s {
        // (Claude says fork for one now, resume before; a word it has yet to say is taken for one too: a parent too many is only
        // looked at while the new one is saved nowhere)
        let new = matches!(crate::task_w::str_of(b"source", &j).as_slice(), b"" | b"startup" | b"clear");
        if new {
            sh.tab_set(&id, b"parent", b"");
        } else if !was.is_empty() && crate::run::conv_file(&crate::sync_files::Paths::from_env(), &was).is_some() {
            sh.tab_set(&id, b"parent", &was);
        }
    }
    sh.tab_set(&id, b"session", &s);
    // (#601 review) the login this conversation now runs on, for kit open's resume
    crate::claude_token::note_session(&sh.conf, &s, &sh.tab_get(&id, b"oauth"));
}

/// find STAMP -mmin +10 : more than 10 minutes old (BSD find: the minutes rounded up; GNU: more than 600 s)
fn older_10min(p: &Path, now: f64) -> bool {
    use crate::os::MetadataExt;
    let Ok(m) = std::fs::symlink_metadata(p) else { return false };
    if cfg!(target_os = "macos") {
        (now as i64 - m.mtime() + 59).div_euclid(60) > 10
    } else {
        now - (m.mtime() as f64 + m.mtime_nsec() as f64 / 1e9) > 600.0
    }
}

/// kit-rs sync --hook
pub fn hook_main() -> i32 {
    let k = crate::Kit::from_env();
    let stamp = k.conf.join("last-sync");
    let due = k.conf.join("machine.yaml").is_file() && !(stamp.is_file() && !older_10min(&stamp, k.now));
    transcript_check();
    let sh = Sh::new(k.conf.clone());
    tab_session(&sh);
    moved_bg(&sh);
    if due {
        start_bg(&k);
    }
    0
}

/// (#633) a tab of an agent kit opened, the cards here: kit office patrol --moved TAB in the background (Claude's hook does not
/// wait for it): what the cards gave the cell its agent was in goes to this tab now, not at the next patrol
fn moved_bg(sh: &Sh) {
    let mut id = env("KIT_TAB");
    if id.is_empty() {
        id = env("HC_TERMINAL_ID");
    }
    if !crate::sh::valid_name(&id) || sh.tab_get(&id, b"agent").is_empty() || !sh.office_get("tasks").is_empty() {
        return;
    }
    let mut c = std::process::Command::new(crate::hooks::kit_exe());
    c.args(["office", "patrol", "--moved"]).arg(crate::sh::p(&id)).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000 | 0x0000_0200); // CREATE_NO_WINDOW (why: task_w/patrol.rs detached), CREATE_NEW_PROCESS_GROUP
    }
    let _ = c.spawn();
}

/// sync_hook's background sync: kit's lock (none: another sync is running), last-sync touched, sync.log kept short, then
/// kit sync --hook-run in the background, its words in sync.log after a "== time" line
fn start_bg(k: &crate::Kit) {
    let (lock, log) = (k.conf.join("sync.lock"), k.conf.join("sync.log"));
    if lock.is_dir() {
        crate::agents::lock_stale(&lock, older_10min(&lock, k.now));
    }
    if crate::nf::create_dir(&lock).is_err() {
        return;
    }
    let _ = crate::nf::OpenOptions::new().create(true).append(true).open(k.conf.join("last-sync")).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    if std::fs::metadata(&log).is_ok_and(|m| m.is_file() && m.len() > 100000) {
        let _ = crate::nf::rename(&log, k.conf.join("sync.log.old"));
    }
    // (Windows: this kit-rs again, on its own: Claude's hook does not wait for it; its words as they are, LF, as kit.ps1's Sync-Bg)
    let sh = Some(crate::hooks::kit_exe());
    let started = sh.zip(crate::nf::OpenOptions::new().create(true).append(true).open(&log).ok()).is_some_and(|(sh, mut f)| {
        use std::io::Write;
        let d = crate::sh::date(&["+%Y-%m-%d %H:%M:%S"]).unwrap_or_default();
        let _ = f.write_all(&[b"== ".as_slice(), d.trim_end().as_bytes(), b"\n"].concat());
        let Ok(e) = f.try_clone() else { return false };
        let here = std::env::current_dir().unwrap_or_default();
        let here = if cfg!(windows) { crate::check::real_dir(&crate::sh::pb(&here)).map(|x| crate::sh::p(&x)).unwrap_or(here) } else { here };
        let mut c = std::process::Command::new(sh);
        c.args(["sync", "--hook-run"]).stdin(std::process::Stdio::null()).stdout(f).stderr(e)
            .env("KIT_LOCKED", "1").env("KIT_HOOK_DIR", here).env("GIT_HTTP_LOW_SPEED_LIMIT", "1000").env("GIT_HTTP_LOW_SPEED_TIME", "20").env("NO_NAG", "1").env("KIT_RS_LF", "all");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000 | 0x0000_0200); // CREATE_NO_WINDOW (why: task_w/patrol.rs detached), CREATE_NEW_PROCESS_GROUP
        }
        c.spawn().is_ok()
    });
    if !started {
        let _ = crate::nf::remove_dir(&lock);
    }
}

/// kit-rs sync-want : unix/kit's wanted (required, then added but not removed), a line each
pub fn want_main() -> i32 {
    let mut ck = crate::check::Ck::from_env();
    let v = match ck.wanted() {
        Ok(v) => v,
        Err(c) => return crate::task_w::refuse_code(c),
    };
    crate::sync_files::said(&mut ck);
    let o: B = v.iter().flat_map(|x| [x.as_slice(), b"\n"].concat()).collect();
    crate::sh::put(false, &o);
    0
}

/// kit-rs sync-compact : unix/kit's team_compact (kit.yaml compact: N, the first source that has one, 1 to 99; another value said)
pub fn compact_main() -> i32 {
    let mut ck = crate::check::Ck::from_env();
    let ds = match ck.src_dirs_pub() {
        Ok(v) => v,
        Err(c) => return crate::task_w::refuse_code(c),
    };
    let mut v: Option<B> = None;
    for d in ds {
        for x in ck.yget(&[d.as_slice(), b"/kit.yaml"].concat(), b"compact") {
            // awk 'NF { print; exit }' (every source still read: its yaml errors said)
            if v.is_none() && x.iter().any(|c| !matches!(c, b' ' | b'\t')) {
                v = Some(x);
            }
        }
    }
    crate::sync_files::said(&mut ck);
    let Some(v) = v else { return 0 };
    let ok = match v.as_slice() {
        [a] => (b'1'..=b'9').contains(a),
        [a, b] => (b'1'..=b'9').contains(a) && b.is_ascii_digit(),
        _ => false,
    };
    if ok {
        crate::sh::put(false, &[v.as_slice(), b"\n"].concat());
    } else {
        crate::sh::put(true, &["kit: kit.yaml 的 compact 要是 1 到 99 的整數（對話用到幾 % 就壓縮），".as_bytes(), &v, " 不算：kit 不動各工具的設定\n".as_bytes()].concat());
    }
    0
}

#[cfg(test)]
mod t {
    #[test]
    fn after_compact_says_only_what_there_is() {
        assert!(super::back_words(&[("甲", b""), ("乙", b"\n")]).is_empty());
        let o = super::back_words(&[("甲", b""), ("乙", b"x\n")]);
        let o = String::from_utf8(o).unwrap();
        assert!(o.starts_with("（kit：") && o.ends_with("\n乙：\nx\n") && !o.contains('甲'));
    }

    // (#1432) the last summary's length from the transcript; long with no standing.md: asked to write one; there: only pointed to
    #[test]
    fn a_long_summary_is_asked_to_move_what_stays_true() {
        let d = std::env::temp_dir().join(format!("kit-standing-{}", std::process::id()));
        crate::nf::create_dir_all(&d).unwrap();
        let (tr, f) = (d.join("s.jsonl"), d.join("standing.md"));
        let line = |n: usize| format!("{{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":\"{}\"}},\"isCompactSummary\":true}}\n", "字".repeat(n));
        crate::nf::write(&tr, format!("{}{}{{\"type\":\"user\"}}\n", line(9), line(20_000))).unwrap();
        let n = super::summary_len(tr.to_str().unwrap().as_bytes());
        assert_eq!((n, super::summary_len(b"/none")), (20_000, 0));
        let w = |n| String::from_utf8(super::keep_words(&f, n)).unwrap();
        assert!(w(20_000).contains("別人給的條件不搬，照原文留在摘要") && w(20_000).contains("約 20000 字") && w(20_000).contains("金鑰和密碼不寫") && w(15_000).is_empty());
        crate::nf::write(&f, "# t\n## 限制\n- 甲\n").unwrap();
        assert!(w(0).contains("（限制）") && !w(0).contains('甲'));
        crate::nf::remove_dir_all(&d).unwrap();
    }
}
