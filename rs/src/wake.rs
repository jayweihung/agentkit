//! kit tab wake TAB (#1186): the Claude there starts a new conversation and is given its role's own line (agent file `wake:`),
//! nothing on a card, nobody told. For a cell that does one short job each time while a person waits (a chat answered by a
//! cell): a round of --every on:… --fresh opens an action and tells two cells for each, and its /clear waits out hc send's five
//! seconds (hc send looks for a turn to start; /clear starts none).
//! GPT there in its place (#1508): opened again with that line its first words (swap.rs, fresh).
//! The words are the role's, none are taken here: what woke it (a web page, a letter) never comes in with them. Not cleared: not
//! woken, as --fresh (#854: what it is to read would join the last one's words). Each call is a line in wake.tsv.

use crate::card::B;
use crate::llm::{does, Llm};
use crate::sh::{cat, put, s, Sh};
use std::time::{Duration, Instant};

const USE: &str = "用法：kit tab wake <分頁>";
/// not cleared (at work, at a prompt, another wake at it), or no turn started on the words: ask again later, as kit event on
/// says of a --fresh rule
const NOT_NOW: i32 = 5;
/// /clear to the new conversation's SessionStart
const CLEAR: Duration = Duration::from_secs(5);

/// a GPT opened again to its having read the line
const GPT: Duration = Duration::from_secs(100);

/// the longest line
const MOST: usize = 300;

/// an agent file's `wake:` (its front matter lines, yaml.awk's): the words typed into its cell. None: not one of these; Err:
/// written so that it would not be typed as words (/ a command, ! the shell, # @ & the box's own) or not be seen whole
pub(crate) fn said(fm: &[B]) -> Result<Option<B>, &'static str> {
    if fm.iter().any(|l| l.starts_with(b"wake[]\t")) {
        return Err("只能寫一句，不能是清單");
    }
    let v = crate::agents::fm_val(fm, b"wake");
    let [w] = v.as_slice() else {
        return if v.is_empty() { Ok(None) } else { Err("只能寫一句") };
    };
    let Ok(w) = std::str::from_utf8(w) else { return Err("不是 UTF-8") };
    let w = w.trim();
    if w.is_empty() {
        return Ok(None);
    }
    if w.len() > MOST {
        return Err("最長 300 bytes");
    }
    if w.contains(crate::sh::unseen) {
        return Err("只收一行，不收控制字元、看不見或會換方向的字");
    }
    if w.starts_with(['/', '!', '#', '@', '&']) {
        return Err("第一個字不能是 / ! # @ &（會變成指令）");
    }
    Ok(Some(w.as_bytes().to_vec()))
}
/// what TAB's role is told when woken (the copy of the agent file the cell runs with)
pub(crate) fn line(sh: &Sh, t: &[u8]) -> Result<Option<B>, &'static str> {
    let f = sh.tab_dir(t).join("agent.md");
    said(&crate::agents::fm_of(f.as_os_str().as_encoded_bytes()).0)
}

/// kit tab wake TAB: 0 woken (its turn started); 5 not now, call again; 1 it never will be, or the words did not go in
pub fn tab_main(a: &[B]) -> i32 {
    let no = |c: i32, m: String| {
        put(true, format!("kit: {m}\n").as_bytes());
        c
    };
    let [t] = a else { return no(1, USE.into()) };
    if let Some(m) = crate::agents::tab_bad(t) {
        return no(1, s(&m));
    }
    let sh = Sh::new(crate::Kit::from_env().conf);
    let c = wake(&sh, t, &no);
    // no card has it: when, which cell, who asked, how it went
    let who = std::env::var("HC_TERMINAL_ID").unwrap_or_default();
    let who: String = who.chars().filter(|c| c.is_ascii_alphanumeric() || "/._-".contains(*c)).take(80).collect();
    let l = format!("{}\t{}\t{}\t{c}\n", sh.now(), s(t), if who.is_empty() { "-" } else { &who });
    crate::hook::log_line(&sh.conf.join("wake.tsv"), l.as_bytes());
    c
}
fn wake(sh: &Sh, t: &[u8], no: &dyn Fn(i32, String) -> i32) -> i32 {
    let gpt = crate::swap::gpt_in(sh, t);
    if !gpt && !does(&sh.tab_get(t, b"tool"), Llm::cleared_by_kit) || sh.root_cell(t) {
        return no(1, format!("{} 不是這台 kit open 開的 Claude 格", s(t)));
    }
    let words = match line(sh, t) {
        Ok(Some(w)) => w,
        Ok(None) => return no(1, format!("{} 的角色檔沒寫 wake:（叫醒時要說的那一句），不能這樣叫", s(t))),
        Err(why) => return no(1, format!("{} 的角色檔 wake: {why}，沒叫", s(t))),
    };
    // one at a time: two /clear, the second would end the turn the first one started
    let lk = crate::nf::OpenOptions::new().create(true).truncate(false).write(true).open(sh.tab_dir(t).join(".wake"));
    let Ok(lk) = lk else { return no(1, format!("寫不了 {} 的分頁資料夾", s(t))) };
    if lk.try_lock().is_err() {
        return no(NOT_NOW, format!("正在叫醒 {}", s(t)));
    }
    let closing = || crate::relaunch::fresh(&crate::relaunch::lock(sh, t));
    if closing() {
        return no(NOT_NOW, format!("{} 正在重開，沒叫", s(t)));
    }
    // (its box is not on the screen: /clear would be typed at the list)
    if sh.at_agents_view(t) {
        return no(NOT_NOW, format!("{} 停在 Claude 的背景工作清單，沒叫", s(t)));
    }
    let st = crate::relaunch::status(sh, t);
    if !matches!(st.as_slice(), b"idle" | b"done") {
        return no(NOT_NOW, format!("{} 不是停在輸入框（{}），沒叫", s(t), if st.is_empty() { "讀不到".into() } else { s(&st) }));
    }
    // (its place taken by GPT: opened again, the line its first words; back once it has them, or Claude is there in its place)
    if gpt {
        let was = sh.tab_get(t, b"pid");
        crate::swap::fresh_run(sh, t, crate::swap::WOKEN);
        let t0 = Instant::now();
        while crate::relaunch::fresh(&crate::relaunch::lock(sh, t)) && t0.elapsed() < GPT {
            std::thread::sleep(Duration::from_millis(200));
        }
        if !crate::swap::gpt_in(sh, t) || sh.tab_get(t, b"pid") == was {
            return no(NOT_NOW, format!("{} 的 GPT 沒開成新對話，沒叫（原因在 kit 的 swap.log）", s(t)));
        }
        put(false, &cat(&["kit：叫醒 ".as_bytes(), t, b"\n"]));
        return 0;
    }
    let (was, pid) = (sh.tab_get(t, b"session"), sh.tab_get(t, b"pid"));
    // --queue: back at once; at work by then: it waits for that turn, and is dropped after the 5 seconds given here
    if !crate::relaunch::hc_anon(sh, &[b"send", b"--queue", b"--key", b"kit-wake", b"--ttl", b"5", t, b"/clear"]) {
        return no(NOT_NOW, format!("送 /clear 給 {} 失敗", s(t)));
    }
    let t0 = Instant::now();
    // the SessionStart hook writes the new conversation's id (sync.rs tab_session)
    let new = || Some(sh.tab_get(t, b"session")).filter(|x| !x.is_empty() && *x != was);
    while new().is_none() {
        if t0.elapsed() >= CLEAR {
            let _ = sh.hc(&[b"unqueue", t, b"--key", b"kit-wake"]);
            return no(NOT_NOW, format!("{} 沒開新對話，沒叫", s(t)));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // a restart (another login, --fork-session) gives a new id too, the old words all there: another program, or a parent
    if closing() || sh.tab_get(t, b"pid") != pid || !sh.tab_get(t, b"parent").is_empty() {
        return no(NOT_NOW, format!("{} 剛好重開，接的是舊對話，沒叫", s(t)));
    }
    // when it was woken, after the words: Claude drops a message that is the same as the last one from its sender, a new
    // conversation in between or not (2.1.358: two calls 5 seconds apart, the second's cell stayed empty)
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
    let at = crate::sh::date_at(ms / 1000, "+%H:%M:%S").unwrap_or_default();
    let words = cat(&[&words, format!("（{at}.{:03} 叫醒）", ms % 1000).as_bytes()]);
    let (ok, o, _) = sh.hc(&[b"send", b"--json", b"--now", t, &words]);
    if !ok {
        return no(1, format!("{} 清好了，但那一句沒送進去", s(t)));
    }
    // hc looks for a turn to start, 5 seconds at most; "started": null, it never says
    if crate::sh::leaves(&o).iter().any(|(k, v)| matches!(k.as_slice(), [x] if x == b"started") && v == b"false") {
        return no(NOT_NOW, format!("{} 清好了，但那一句送進去後它沒開始做，再叫一次", s(t)));
    }
    put(false, &cat(&[b"kit\xef\xbc\x9a", "叫醒 ".as_bytes(), t, b"\n"]));
    0
}
