//! kit task in Rust: say, act, new, take, set, done, list, show, mine, page, meet, goal, shot (stopcheck: stop.rs): the same lines
//! appended to the same card file (a plain append, as bash's >>), the same hc messages, the same words on stdout and stderr and
//! the same exit code as unix/kit's cmd_task. What it does not do itself (kit event: an ask answered, a review's verdict) it
//! runs as bash does, through kit event (kit itself again, hooks.rs kit_self).

use crate::card::Card;
use crate::claude_task::Want;
use crate::sh::*;
use std::path::PathBuf;
use std::process::{Command, Stdio};

macro_rules! bb {
    ($($x:expr),* $(,)?) => {{ let mut v: Vec<u8> = Vec::new(); $( v.extend_from_slice(AsRef::<[u8]>::as_ref(&$x)); )* v }};
}

mod ev;
pub mod chan;
pub mod far;
pub mod meet;
pub mod office_w;
pub mod all;
#[cfg_attr(windows, allow(dead_code))] // (as metrics)
pub mod patrol;
pub mod every;
pub mod metrics;
pub mod mods;
pub mod talk;
pub mod tell;
mod hand;
pub use ev::event_main;

pub enum Stop {
    Die(&'static str, B),
    /// done, its words said already: that exit code (the cards' machine's own error, task_far)
    Exit(i32),
}
/// an input or a setting kit does not take, found before anything is written: M said (with --json, --look: as JSON on stdout
/// too, its CODE), exit 1
pub fn refuse(code: &str, m: &[u8]) -> i32 {
    stop(std::env::args_os().any(|x| x == "--json" || x == "--look"), code, m)
}
/// refuse with the words of an inner part's Err CODE (check.rs, items.rs, sync_*.rs)
pub fn refuse_code(code: &str) -> i32 {
    let (j, m) = match code {
        "check-odd" if crate::check::Ck::from_env().src_dirs_pub().is_err() => ("bad_yaml", "machine.yaml 的 sources 有空的一行：拿掉它再試（這次什麼都沒改）".to_string()),
        "check-odd" => ("no_lib", "找不到 kit 的 lib 資料夾（kit 沒裝完整）：先跑  kit self-update  再試（這次什麼都沒改）".to_string()),
        "sync-odd" => ("bad_state", "state.tsv 有一行 kit 不會寫的（資料夾的項目名字是空的或有空白）：打  kit sync  會說是哪一行，刪掉它再試（這次什麼都沒改）".to_string()),
        "sync-blocks" => ("bad_state", "blocked.tsv 有一行 kit 讀不懂，或它指到的設定檔（JSON、yaml）寫壞了：修好再試（這次沒擋也沒放回）".to_string()),
        c => ("error", format!("kit-rs 裡的一步回了 kit 不認得的錯（{c}）：這次什麼都沒改，請回報")),
    };
    refuse(j, m.as_bytes())
}
pub(crate) type R<T> = Result<T, Stop>;
/// kit's error words M (JSON: the error on stdout too), exit code 1 (bash's die_c)
pub(crate) fn stop(json: bool, code: &str, m: &[u8]) -> i32 {
    crate::sh::json_out(json);
    put(true, &bb!("kit: ", m, "\n"));
    if json {
        put(false, &bb!("{\"error\": {\"code\": ", json_s(code.as_bytes()), ", \"message\": ", json_s(m), "}}\n"));
    }
    1
}
pub(crate) fn die<T>(code: &'static str, m: B) -> R<T> {
    Err(Stop::Die(code, m))
}
/// this kit was run by a cell, not from the owner's screen, here or on the machine that asked (peer.rs)
fn in_cell(sh: &Sh) -> bool {
    let (t, a) = sh.here_tab();
    let far = !env("HC_PEER").is_empty() && far_tab(&t) && !crate::card::is_tab(&t);
    !a.is_empty() || !(t.is_empty() || far)
}
/// F, made at its first use, locked until it is dropped; none: ten seconds went by, or it cannot be written
fn lock_file(f: &std::path::Path) -> Option<std::fs::File> {
    // (write, not append: Windows locks no file opened only to add to)
    let f = crate::nf::OpenOptions::new().create(true).truncate(false).write(true).open(f).ok()?;
    for _ in 0..100 {
        match f.try_lock() {
            Ok(()) => return Some(f),
            Err(std::fs::TryLockError::WouldBlock) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(_) => break,
        }
    }
    None
}

const USE: &str = include_str!("task_use.txt");
const PEND_MAX: usize = 300;
const TASK_MAX: usize = 1500;
const SHOT_MAX: u64 = 5242880;
/// (#371) a --page kept on the cards' machine (<N>.pages) up to this; a bigger one: only its path, as before
const PAGE_MAX: u64 = 2097152;
/// --wait time:12/26, a day with no hour
const DAY_AT: &[u8] = b"09:00";
/// (#371) the kinds of --page a copy of is kept on the card (by the name's end, any case)
const PAGE_KINDS: [&[u8]; 11] = [b".html", b".htm", b".md", b".txt", b".pdf", b".svg", b".png", b".jpg", b".jpeg", b".gif", b".webp"];
/// self.tier: kept for the cell to see as it works, where it can be
const LATER: &str = "later";
const PROOF_HOW: &str = "要附查得到的證據：commit（repo@sha 也行）、#號碼（PR、CI 那一輪，owner/repo#PR 也行）、網址、草稿編號（草稿 1680）、或檔案路徑（截圖、CI 日誌；別台的寫 機器:/路徑），例如 --proof \"跑了 X，看到 Y：abc1234 CI 綠\"";
const DROP_HOW: &str = "寫為什麼不做、別人看得懂能判斷的，例如 --why \"跟 #3 重複，那邊做了\" 或 --why \"需求取消：站長 12/9 在 #herdr 說不要了\"";

/// kit task's usage for what was typed (#377: the whole 1,600 bytes on one line hid the part asked for): that subcommand's
/// forms, one a line; a word it does not take: the nearest one and the list; nothing typed: all of it
pub(crate) fn short_use(sub: &[u8]) -> B {
    let body = USE.trim_end().trim_start_matches("用法：");
    let forms: Vec<String> = body.split(" | kit task ").enumerate().map(|(i, f)| if i == 0 { f.to_string() } else { format!("kit task {f}") }).collect();
    let name = |f: &str| f.split(' ').nth(2).unwrap_or("").to_string();
    let sub = String::from_utf8_lossy(sub).to_string();
    let mine: Vec<&String> = forms.iter().filter(|f| name(f) == sub).collect();
    if !mine.is_empty() {
        // (#377 痛點 3: each --wait kind with one example)
        let ex = if mine.iter().any(|f| f.contains("--wait")) { "\n  --wait 例：ci:3328e69（CI 綠）、scratch:3328e69、review:3328e69、ci:next@agentkit、ci:pr/12@3328e69（GitHub 上 PR 的 checks 全綠）、pr:12、deploy:12、ask:home/t1h 或題名、on:build-done、act:#3 或 act:291#5、time:15:30、time:明天 09:00" } else { "" };
        return format!("用法：{}{ex}", mine.iter().map(|f| f.trim()).collect::<Vec<_>>().join("\n  ")).into_bytes();
    }
    if sub.is_empty() || sub.starts_with('-') {
        return USE.trim_end().as_bytes().to_vec();
    }
    let mut names: Vec<String> = forms.iter().map(|f| name(f)).collect();
    names.dedup();
    if sub.bytes().all(|c| c.is_ascii_digit()) {
        return format!("看任務要寫 kit task show {sub}（子指令：{}）", names.join(" ")).into_bytes();
    }
    let dist = |a: &str, b: &str| {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        let mut d: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut p = d[0];
            d[0] = i;
            for j in 1..=b.len() {
                let t = d[j];
                d[j] = (d[j] + 1).min(d[j - 1] + 1).min(p + usize::from(a[i - 1] != b[j - 1]));
                p = t;
            }
        }
        d[b.len()]
    };
    let near = names.iter().min_by_key(|n| dist(&sub, n)).filter(|n| dist(&sub, n) <= 2);
    let hint = near.map_or(String::new(), |n| format!("是不是 kit task {n}？"));
    format!("kit task 沒有 {sub}：{hint}子指令：{}（kit task <子指令> --help 看它的用法）", names.join(" ")).into_bytes()
}

fn usage<T>() -> R<T> {
    die("usage", USE.as_bytes().to_vec())
}
fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn n(x: impl ToString) -> B {
    x.to_string().into_bytes()
}
/// A card file's line as awk -F'\t' has it: its fields, and whether TASK_AWK takes it ($1 digits, NF >= 5).
fn fields(l: &[u8]) -> (Vec<&[u8]>, bool) {
    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
    let ok = f.len() >= 5 && digits(f[0]);
    (f, ok)
}
fn fd<'a>(f: &[&'a [u8]], i: usize) -> &'a [u8] {
    f.get(i).copied().unwrap_or(b"")
}
/// sub(/^[^|]*\|/, "", x): through the first |, else x as it is.
fn after_bar(x: &[u8]) -> &[u8] {
    match x.iter().position(|&c| c == b'|') {
        Some(p) => &x[p + 1..],
        None => x,
    }
}
/// split(x, P, "|"); P[i] (1-based)
fn pbar(x: &[u8], i: usize) -> &[u8] {
    if x.is_empty() {
        return b"";
    }
    x.split(|&c| c == b'|').nth(i - 1).unwrap_or(b"")
}
/// awk's X + 0 as a whole number (none: not a whole one)
fn k0(x: &[u8]) -> Option<i64> {
    crate::awk::key(x)
}
/// (#703) --how names each of 身分、在哪、跑了 with something after its colon (up to the next ；)
fn how_ok(h: &[u8]) -> bool {
    ["身分", "在哪", "跑了"].iter().all(|k| {
        let k = k.as_bytes();
        (0..h.len()).any(|i| {
            let Some(r) = h[i..].strip_prefix(k) else { return false };
            let Some(r) = r.strip_prefix("：".as_bytes()).or_else(|| r.strip_prefix(b":")) else { return false };
            let e = [index_of(r, "；".as_bytes()), r.iter().position(|&c| c == b';')].into_iter().flatten().min().unwrap_or(r.len());
            r[..e].iter().any(|c| !c.is_ascii_whitespace())
        })
    })
}

/// T after the 「沒驗（審 <8 hex> 時說）：」 unverified_acts opens an action with; T as it is with no such start
fn unverified_of(t: &[u8]) -> &[u8] {
    let (a, z) = ("沒驗（審 ".as_bytes(), " 時說）：".as_bytes());
    let r = t.strip_prefix(a).and_then(|r| (r.len() > 8 && r[..8].iter().all(u8::is_ascii_hexdigit)).then(|| &r[8..]));
    r.and_then(|r| r.strip_prefix(z)).unwrap_or(t)
}

/// (#1149) X asks for something, speaks to the one who reads it, says stop, or that something is wrong
pub(crate) fn wants(x: &[u8]) -> bool {
    let ask = ["?", "？", "請", "麻煩", "幫", "要不要", "你", "輪到", "沒過", "馬上", "急", "@"];
    // (12/26: 停 alone was in 56 a day, each a report: 停在等放行, 先停、12/27 接; none said stop)
    let stop = ["停：", "停！", "停:", "停!", "停手", "停下來", "停一下", "都停", "不要", "先別", "別再", "別裝", "別跑", "別動", "別推", "別用", "收回", "外流", "作廢"];
    // what a cell that reads the web finds wrong there, or what is down (security, 12/26); not 失敗: 9 a day, each about code
    let bad = ["可疑", "金鑰", "密碼", "叫我", "壞了", "掛了"];
    ask.iter().chain(&stop).chain(&bad).any(|w| has(x, w.as_bytes()))
}
/// X is how a review came out; not one of a wiki draft (#1149): its writer is given an action for it, the others told do nothing
fn verdict(x: &[u8]) -> bool {
    ["給過", "要改", "退回", "沒問題"].iter().any(|w| has(x, w.as_bytes())) && !of_draft(x)
}
/// X names a draft by its number (草稿 3697, 稿 #3697), and no commit, PR or setup: its verdict is that draft's
fn of_draft(x: &[u8]) -> bool {
    let code = x.split(|c| !c.is_ascii_hexdigit()).any(|w| w.len() >= 7)
        // (pr 975, PR975, commits, Setup: a word of its own, whatever its case)
        || x.split(|c| !c.is_ascii_alphanumeric()).any(|w| {
            let w = w.to_ascii_lowercase();
            [&b"pr"[..], b"setup", b"commit"].iter().any(|k| w.strip_prefix(*k).is_some_and(|r| r == b"s" || r.iter().all(u8::is_ascii_digit)))
        });
    !code && numbered(x, &["稿"], 2..=6)
}
/// one of WORDS in X and right after it (a blank, # or : between) a number of LEN digits
fn numbered(x: &[u8], words: &[&str], len: std::ops::RangeInclusive<usize>) -> bool {
    let x = replace_all(x, "：".as_bytes(), b":");
    let is = |r: &[u8]| {
        let j = r.iter().take_while(|c| b" #:".contains(c)).count();
        let n = r[j..].iter().take_while(|c| c.is_ascii_digit()).count();
        // (not a size: 圖 1200x800, 1200 張)
        len.contains(&n) && !r[j + n..].first().is_some_and(u8::is_ascii_alphabetic) && !["×", " 張", "張", " px"].iter().any(|w| r[j + n..].starts_with(w.as_bytes()))
    };
    words.iter().any(|w| (0..x.len()).any(|i| x[i..].strip_prefix(w.as_bytes()).is_some_and(is) && !(w.as_bytes()[0].is_ascii() && i > 0 && x[i - 1].is_ascii_alphanumeric())))
}
/// (#492) X has 試問, who was asked by name (natasha, teacher-hardware) and the question's number
fn asked_of(x: &[u8]) -> bool {
    let w = "試問".as_bytes();
    (0..x.len()).filter_map(|i| x[i..].strip_prefix(w)).any(|r| {
        let r = &r[r.iter().take_while(|c| **c == b' ').count()..];
        let n = r.iter().take_while(|c| c.is_ascii_alphabetic() || b"-_".contains(c)).count();
        n > 0 && r[n..].starts_with(b" ") && numbered(&bb!("試問", &r[n..]), &["試問"], 3..=6)
    })
}
/// (#693) X names a tool it called (library_open_classify) and says it came back with nothing: 回空清單, waiting 0, id=null
fn came_empty(x: &[u8]) -> bool {
    let tool = x.split(|c| !(c.is_ascii_alphanumeric() || *c == b'_')).any(|w| w.len() > 6 && w[0].is_ascii_alphabetic() && w[1..w.len() - 1].contains(&b'_'));
    let nil = |k: &str| (0..x.len()).any(|i| x[i..].strip_prefix(k.as_bytes()).is_some_and(|r| {
        let r = &r[r.iter().take_while(|c| b" =:\"\\".contains(c)).count()..];
        r.first() == Some(&b'0') && !r.get(1).is_some_and(|c| c.is_ascii_digit() || *c == b'.')
    }));
    tool && (["空清單", "回空", "id=null", "empty"].iter().any(|w| has(x, w.as_bytes())) || nil("waiting") || nil("pending_total"))
}
/// (#1149) X, an approver's words, says near its start that what was sent is not passed
fn refuses(x: &[u8]) -> bool {
    let h: String = s(x).chars().take(80).collect();
    ["要改", "退回", "收回", "不放行", "沒過"].iter().any(|w| h.contains(w))
}
/// TELL_TIER (#305, as bash's tell_send reads it): digest or now, else ""
fn tell_tier_env() -> &'static str {
    match env("TELL_TIER").as_slice() {
        b"digest" => "digest",
        b"now" => "now",
        _ => "",
    }
}
/// KIT_RS_AS_BASH: what bash left is compared with, none of what kit-rs added
pub(crate) fn as_bash() -> bool {
    std::env::var_os("KIT_RS_AS_BASH").is_some_and(|v| !v.is_empty())
}
/// the note of a review event that takes a pass back (#1203)
pub(crate) const TAKEN_BACK: &str = "收回給過：";
/// (#693) what a done 「審 K」 tells the action waiting for it, when the verdict on K was 要改
pub(crate) const SAID_NO: &str = "審完了，但結果是要改";
/// (#150 action 41) a verdict in the words alone: what it says, flag_how after it
const PASSED_BEFORE: &str = "這版已經給過，不重記；這次沒驗的照樣記";
const WORD_ONLY: &str = "沒記成審查：只寫在話裡的給過、要改不算，要用 ";
/// the shas passed on the card D and not taken back since (#1203: a 要改 after it), each with the tab whose word it was
pub(crate) fn passed(d: &[u8]) -> Vec<(B, B)> {
    let mut o: Vec<(B, B)> = Vec::new();
    for l in lines(d) {
        let (f, ok) = fields(l);
        if ok && f[1] == b"set" && matches!(fd(&f, 5), b"reviewed" | b"unreviewed") {
            let k = crate::awk::words(f[4]).first().copied().unwrap_or(b"");
            if fd(&f, 5) == b"reviewed" {
                o.push((k.to_vec(), f[3].to_vec()));
            } else {
                o.retain(|x| x.0 != k);
            }
        }
    }
    o
}
/// an action's words that ask for a review: 審… or 再審…
fn review_ask(x: &[u8]) -> bool {
    // (#492: #480 act 45 「要審：…」 was not one, waited for its own verdict, never told, its 要改 not taken)
    ["審", "再審", "要審", "請審", "重審"].iter().any(|w| x.starts_with(w.as_bytes()))
}
/// the shas X names, 7 hex at least
fn hexes(x: &[u8]) -> impl Iterator<Item = &[u8]> {
    x.split(|c| !c.is_ascii_alphanumeric()).filter(|w| w.len() >= 7 && w.iter().all(u8::is_ascii_hexdigit))
}
fn cell_same(a: &[u8], b: &[u8]) -> bool {
    let cut = |x: &[u8]| -> B { after_slash(x).to_vec() };
    !a.is_empty() && !b.is_empty() && (a == b || cut(a) == b || a == cut(b).as_slice())
}
/// ${x#*/}
fn after_slash(x: &[u8]) -> &[u8] {
    match x.iter().position(|&c| c == b'/') {
        Some(p) => &x[p + 1..],
        None => x,
    }
}
/// ${x##*/}
fn last_part(x: &[u8]) -> &[u8] {
    match x.iter().rposition(|&c| c == b'/') {
        Some(p) => &x[p + 1..],
        None => x,
    }
}
fn replace_all(s: &[u8], f: &[u8], t: &[u8]) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(f) && !f.is_empty() {
            o.extend_from_slice(t);
            i += f.len();
        } else {
            o.push(s[i]);
            i += 1;
        }
    }
    o
}
/// S with each whole hex run that is OLD (either may be the shorter, 7 at least) as NEW, no longer than the run was
fn resha(s: &[u8], old: &[u8], new: &[u8]) -> B {
    let mut o = B::new();
    for r in s.chunk_by(|a, b| a.is_ascii_hexdigit() == b.is_ascii_hexdigit()) {
        let same = r.len() >= 7 && (r.starts_with(old) || old.starts_with(r));
        o.extend_from_slice(if same { &new[..new.len().min(r.len())] } else { r });
    }
    o
}
fn has(s: &[u8], t: &[u8]) -> bool {
    index_of(s, t).is_some()
}
/// [a-z0-9][a-z0-9-]*:/* | [a-z0-9][a-z0-9-]*:[A-Za-z]:* (case patterns: two characters, then anything): <machine>:<path>
fn mach_path(x: &[u8]) -> bool {
    if x.len() < 4 || !(x[0].is_ascii_lowercase() || x[0].is_ascii_digit()) || !(x[1].is_ascii_lowercase() || x[1].is_ascii_digit() || x[1] == b'-') {
        return false;
    }
    (2..x.len()).any(|i| x[i] == b':' && (x.get(i + 1) == Some(&b'/') || (x.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) && x.get(i + 2) == Some(&b':'))))
}
fn before_colon(x: &[u8]) -> &[u8] {
    &x[..x.iter().position(|&c| c == b':').unwrap_or(x.len())]
}
fn after_colon(x: &[u8]) -> &[u8] {
    match x.iter().position(|&c| c == b':') {
        Some(p) => &x[p + 1..],
        None => x,
    }
}
fn event_word(r: &[u8]) -> B {
    match r {
        b"ok" => "綠".into(),
        b"fail" => "紅".into(),
        _ => r.to_vec(),
    }
}
fn wait_hm(t: &[u8]) -> B {
    let x = s(t);
    date(&["-d", &format!("@{x}"), "+%H:%M"]).or_else(|| date(&["-r", &x, "+%H:%M"])).map(|v| v.into_bytes()).unwrap_or_else(|| t.to_vec())
}
pub(crate) fn json_or_null(x: &[u8]) -> B {
    if x.is_empty() {
        b"null".to_vec()
    } else {
        json_s(x)
    }
}
/// shot_base PATH : its file name, safe in a path (A-Z a-z 0-9 . _ -, not first . or -, the last 80)
fn shot_base(pth: &[u8]) -> B {
    // (Windows: a \ ends a folder too, as kit.ps1's Split-Path -Leaf; elsewhere a \ is part of the name, as bash's ${p##*/})
    let lp = last_part(pth);
    let lp = if cfg!(windows) { lp.rsplit(|&c| c == b'\\').next().unwrap_or(lp) } else { lp };
    let mut b: B = lp.iter().map(|&c| if c.is_ascii_alphanumeric() || b"._-".contains(&c) { c } else { b'_' }).collect();
    if b.first().is_some_and(|c| *c == b'.' || *c == b'-') {
        b.remove(0);
    }
    if b.len() > 80 {
        b = b[b.len() - 80..].to_vec();
    }
    if b.is_empty() {
        b = b"shot".to_vec();
    }
    b
}
/// proof_shas : the words that look like a sha (7 or more hex with a digit: a commit, a file's sha256, one all digits; #79)
fn proof_shas(x: &[u8]) -> Vec<B> {
    x.split(|c| !c.is_ascii_alphanumeric()).filter(|w| w.len() >= 7 && w.iter().all(u8::is_ascii_hexdigit) && w.iter().any(u8::is_ascii_digit)).map(|w| w.to_vec()).collect()
}
/// said_green : the shas the proof says are green (綠, 全過, 都過, green, pass in the same clause), each once; others (a review's
/// sha, a commit read) are not CI's to judge (#79)
fn said_green(x: &[u8]) -> Vec<B> {
    let mut t = x.to_vec();
    for c in ["，", "；", "。", "、"] {
        t = replace_all(&t, c.as_bytes(), b",");
    }
    let mut o: Vec<B> = Vec::new();
    for cl in t.split(|&c| matches!(c, b',' | b';' | b'\n')) {
        let lo = cl.to_ascii_lowercase();
        // 「CI 過了」也算說綠；「審過了」是審查，不算（t1h 審 28301bc 附註 1）
        let past = index_of(&lo, "過了".as_bytes()).is_some() && index_of(&lo, "審過了".as_bytes()).is_none();
        if past || ["綠", "全過", "都過", "ci 過", "ci過", "green", "pass"].iter().any(|w| index_of(&lo, w.as_bytes()).is_some()) {
            // events.tsv 的 sha 是小寫（附註 2）
            for s in proof_shas(cl).into_iter().map(|s| s.to_ascii_lowercase()) {
                if !o.contains(&s) {
                    o.push(s);
                }
            }
        }
    }
    o
}
fn blank(x: &[u8]) -> bool {
    x.iter().all(|c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
}
/// word_before S : the name S ends with (spaces and a 的 after it skipped): home of "裝在 home 的 "
fn word_before(s: &[u8]) -> &[u8] {
    let te = |s: &[u8]| s.len() - s.iter().rev().take_while(|&&c| is_space(c)).count();
    let s = &s[..te(s)];
    let s = s.strip_suffix("的".as_bytes()).map_or(s, |x| &x[..te(x)]);
    &s[s.iter().rposition(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))).map_or(0, |k| k + 1)..]
}
fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// (#693) action K of a card (its lines D) was opened by a recurring rule (everyrun "R|K"): who set that rule (agent, tab).
/// (#1149) The act line of such a one has whoever's kit ran when it was due, no one to give it back to or to tell
fn round_by(d: &[u8], k: i64) -> Option<(B, B)> {
    let z = bb!("|", n(k));
    let l = || lines(d).map(fields).filter(|(_, ok)| *ok).map(|(f, _)| f);
    let r = l().find_map(|f| if f[1] == b"everyrun" { fd(&f, 5).strip_suffix(&z[..]).and_then(k0) } else { None })?;
    l().filter(|f| f[1] == b"every").nth(usize::try_from(r).ok()?.checked_sub(1)?).map(|f| (f[2].to_vec(), f[3].to_vec()))
}
/// (#693) X without what is in quotes (「」『』“”): an example or someone's words, not this cell asking
fn no_quoted(x: &[u8]) -> B {
    let mut o = s(x);
    for (a, z) in [('「', '」'), ('『', '』'), ('“', '”')] {
        while let Some(i) = o.find(a) {
            let Some(j) = o[i..].find(z) else { break };
            o.replace_range(i..i + j + z.len_utf8(), " ");
        }
    }
    o.into_bytes()
}
/// task_say_act's names: grep -oE '(等 *N(/N)? *(審|回)|給 *N(/N)? *審|請 *N(/N)?)' (N [a-z0-9][a-z0-9_-]*), the words around taken off
fn said_names(tx: &[u8]) -> Vec<B> {
    let name = |s: &[u8], mut i: usize| -> Option<usize> {
        let nm = |s: &[u8], i: usize| -> Option<usize> {
            if i < s.len() && (s[i].is_ascii_lowercase() || s[i].is_ascii_digit()) {
                let mut j = i + 1;
                while j < s.len() && (s[j].is_ascii_lowercase() || s[j].is_ascii_digit() || s[j] == b'_' || s[j] == b'-') {
                    j += 1;
                }
                Some(j)
            } else {
                None
            }
        };
        i = nm(s, i)?;
        if s.get(i) == Some(&b'/') {
            if let Some(j) = nm(s, i + 1) {
                i = j;
            }
        }
        Some(i)
    };
    let (deng, gei, qing, shen, hui) = ("等".as_bytes(), "給".as_bytes(), "請".as_bytes(), "審".as_bytes(), "回".as_bytes());
    let mut o = Vec::new();
    let mut i = 0;
    while i < tx.len() {
        let r = &tx[i..];
        let kind = if r.starts_with(deng) { 1 } else if r.starts_with(gei) { 2 } else if r.starts_with(qing) { 3 } else { 0 };
        if kind > 0 {
            let mut j = i + 3;
            while tx.get(j) == Some(&b' ') {
                j += 1;
            }
            let st = j;
            if let Some(e) = name(tx, j) {
                let mut m = e;
                while tx.get(m) == Some(&b' ') {
                    m += 1;
                }
                let end = match kind {
                    1 if tx[m..].starts_with(shen) || tx[m..].starts_with(hui) => Some(m + 3),
                    2 if tx[m..].starts_with(shen) => Some(m + 3),
                    3 => Some(e),
                    _ => None,
                };
                // a cell's name has a letter: 「請 12/14」 is a date, not a cell (#87: an action was given to 12/14)
                if let Some(end) = end.filter(|_| tx[st..e].iter().any(u8::is_ascii_lowercase)) {
                    o.push(tx[st..e].to_vec());
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    o
}

/// task_why's words taken out: the lazy ones and the punctuation (sed in a UTF-8 locale: 了* repeats 了)
fn why_left(w: &[u8]) -> B {
    let mut t: B = w.iter().copied().filter(|c| !b" \t\r\n.,!?;~".contains(c)).collect();
    for x in ["。", "，", "、", "！", "？", "；", "～", "…", "「", "」", "（", "）"] {
        t = replace_all(&t, x.as_bytes(), b"");
    }
    let le = "了".as_bytes();
    for (x, rep) in [("不做", true), ("不用", true), ("不需要", true), ("沒必要", false), ("不必要", false), ("算了", false), ("先不", false), ("不重要", false), ("沒空", false), ("太忙", false), ("跳過", false), ("略過", false), ("之後再說", false), ("以後再說", false), ("再說", false), ("不想", false), ("沒差", false)] {
        let f = x.as_bytes();
        let mut o = B::new();
        let mut i = 0;
        while i < t.len() {
            if t[i..].starts_with(f) {
                i += f.len();
                while rep && t[i..].starts_with(le) {
                    i += le.len();
                }
            } else {
                o.push(t[i]);
                i += 1;
            }
        }
        t = o;
    }
    // [Ss][Kk][Ii][Pp], [Ww][Oo][Nn][Tt][Ff][Ii][Xx], [Nn]\/*[Aa], [Nn][Oo][Nn][Ee], [Nn][Oo][Pp][Ee]
    let ci = |t: &B, w: &[u8]| -> B {
        let mut o = B::new();
        let mut i = 0;
        while i < t.len() {
            if i + w.len() <= t.len() && t[i..i + w.len()].eq_ignore_ascii_case(w) {
                i += w.len();
            } else {
                o.push(t[i]);
                i += 1;
            }
        }
        o
    };
    t = ci(&t, b"skip");
    t = ci(&t, b"wontfix");
    let mut o = B::new();
    let mut i = 0;
    while i < t.len() {
        if t[i] == b'N' || t[i] == b'n' {
            let mut j = i + 1;
            while t.get(j) == Some(&b'/') {
                j += 1;
            }
            if t.get(j).is_some_and(|c| *c == b'A' || *c == b'a') {
                i = j + 1;
                continue;
            }
        }
        o.push(t[i]);
        i += 1;
    }
    t = ci(&o, b"none");
    ci(&t, b"nope")
}

/// nw: spaces and punctuation out (the act dup check)
fn nw(s: &[u8]) -> B {
    let mut t: B = s.iter().copied().filter(|c| !(is_space(*c) || c.is_ascii_punctuation())).collect();
    for x in ["，", "。", "、", "：", "；", "！", "？", "「", "」", "『", "』", "（", "）", "【", "】", "《", "》", "〈", "〉", "…", "—", "～", "·", "　"] {
        t = replace_all(&t, x.as_bytes(), b"");
    }
    t
}

/// like: how alike two nw'd texts are (Dice over character pairs, 0..1); their digits differ: 0 (修 1 and 修 2 are two things)
fn like(a: &[u8], b: &[u8]) -> f64 {
    let (a, b) = (String::from_utf8_lossy(a).to_lowercase(), String::from_utf8_lossy(b).to_lowercase());
    let dg = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    if dg(&a) != dg(&b) {
        return 0.0;
    }
    let pairs = |s: &str| {
        let c: Vec<char> = s.chars().collect();
        c.windows(2).map(|w| (w[0], w[1])).collect::<std::collections::HashSet<_>>()
    };
    let (x, y) = (pairs(&a), pairs(&b));
    if x.len() < 3 || y.len() < 3 {
        return 0.0;
    }
    2.0 * x.intersection(&y).count() as f64 / (x.len() + y.len()) as f64
}

/// Names of kit event on that may be one misspelled: one in the other, or most letter pairs shared (digits not looked at)
fn alike(a: &[u8], b: &[u8]) -> bool {
    let (a, b) = (nw(a).to_ascii_lowercase(), nw(b).to_ascii_lowercase());
    let bare = |x: &[u8]| -> B { x.iter().copied().filter(|c| !c.is_ascii_digit()).collect() };
    !a.is_empty() && !b.is_empty() && (index_of(&a, &b).is_some() || index_of(&b, &a).is_some() || like(&bare(&a), &bare(&b)) >= 0.5)
}

/// wait_key's regexes, by hand: re2 ([01]?[0-9]|2[0-3]):([0-5][0-9])
fn hhmm(x: &[u8]) -> Option<(i64, i64)> {
    let c = x.iter().position(|&c| c == b':')?;
    let (h, m) = (&x[..c], &x[c + 1..]);
    let hok = match h.len() {
        1 => h[0].is_ascii_digit(),
        2 => (matches!(h[0], b'0' | b'1') && h[1].is_ascii_digit()) || (h[0] == b'2' && (b'0'..=b'3').contains(&h[1])),
        _ => false,
    };
    let mok = m.len() == 2 && (b'0'..=b'5').contains(&m[0]) && m[1].is_ascii_digit();
    (hok && mok).then(|| (n10(h), n10(m)))
}

/// (#274) a ci:pr/ key's "pr/<owner>/<repo>/<n>@<sha>": (owner/repo, n, sha); not one: none
fn pr_key(k: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let k = k.strip_prefix(b"pr/")?;
    let a = k.iter().rposition(|&c| c == b'@')?;
    let (l, sha) = (&k[..a], &k[a + 1..]);
    let f: Vec<&[u8]> = l.split(|&c| c == b'/').collect();
    let ok = |x: &[u8], m: usize, ext: &[u8]| !x.is_empty() && x.len() <= m && x[0] != b'.' && x[0] != b'-' && x.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'-' || ext.contains(&c));
    (f.len() == 3 && ok(f[0], 39, b"") && ok(f[1], 100, b"._") && digits(f[2]) && f[2][0] != b'0' && f[2].len() <= 9 && (7..=40).contains(&sha.len()) && sha.iter().all(u8::is_ascii_hexdigit))
        .then(|| (&l[..l.len() - f[2].len() - 1], f[2], sha))
}

/// gh ARGS in this folder, its output (its last new lines off); none: no gh, it failed or 20 seconds went by (stopped)
fn gh_out(a: &[&str]) -> Option<B> {
    let mut c = Command::new("gh").args(a).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut so = c.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut v = B::new();
        let _ = std::io::Read::read_to_end(&mut so, &mut v);
        let _ = tx.send(v);
    });
    let v = rx.recv_timeout(std::time::Duration::from_secs(20));
    if v.is_err() {
        let _ = c.kill();
    }
    let ok = c.wait().is_ok_and(|s| s.success());
    let mut v = v.ok().filter(|_| ok)?;
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    Some(v)
}

pub struct Run<'a> {
    pub(crate) sh: &'a Sh,
    pub(crate) td: PathBuf,
    pub(crate) pd: PathBuf,
    pub(crate) json: bool,
    quiet: bool,
    silent: bool,
    told: bool, // act: who it is for has just got these words (say_act): no wake; drop: no one told (every_end)
    pub(crate) htab: B,
    pub(crate) hagent: B,
    pub(crate) tn: B,
    pub(crate) tf: PathBuf,
    tt: i64,
    // the words
    p1: B,
    p2: B,
    p3: B,
    np: usize,
    w1: B,
    dd: bool,
    pg: Vec<B>,
    shots: Vec<B>,
    /// proof_ev found nothing here, the cards far: their machine looks at the card's attachments (#79)
    pweak: bool,
    shb: Vec<B>,
    to: B,
    kind: B,
    ans: B,
    // (#150-29) say --pass|--fail <sha>: the review said in so many words, not read from the text
    rvsaid: Option<(B, bool)>,
    /// (#1149) the tabs kit task say --to names: its words go to them whole, the review's own wake need not start a turn too
    said_to: Vec<B>,
    // (#150 action 31 ②) say --record <[machine:]file>: the review record whose first line is checked against --pass／--fail
    rec: B,
    // (#703) say --unverified "…" (with --pass／--fail): what the reviewer did not check, an action each for the one who sent it
    unv: Vec<B>,
    // (#492) say --if-mine: only a card this tab or agent is already on (kit note's bare 「#N」 from another machine)
    mine: bool,
    // (#492) say --if-open: a card already done: nothing written, 「done」 printed (a far tab's kit note: that tab let it go)
    open: bool,
    aft: Vec<B>,
    wt: B,
    eta: B,
    ntx: B, // act K --text
    evy: B, // act --every (#629)
    fresh: bool, // act --every … --fresh (#641)
    pf: B,
    wy: B,
    ch: B,
    fm: B,
    lvl: B, // kit task new --level
    brief: Vec<(&'static str, B)>, // its --goal, --bounds, --verify (#1262)
    once: B, // kit task new --once, --via (#1278)
    via: B,
    w2: B,
    flags: Vec<&'static str>,
    split: B,
    rvf: B,
    /// (#275) <machine>:<whole path> of the file sent for review (--wait review:<file>), kept on its sent line
    rvp: B,
    // a wait (wait_spec), a wake (task_wake1)
    wkind: B,
    wkey: B,
    weta: Option<i64>,
    wnext: bool,
    /// (#492) a bare time:HH:MM more than 12 hours away: its hours (12/19 a UTC time from a GitHub log read as Taipei's, 15 hours)
    wfar: i64,
    wsay: B,
    wtab: B,
    wok: bool,
    /// wake1 kept it for the cell to see as it works (later.rs), no turn of its own
    wlater: bool,
    /// (#962) wake1 did not wake it: a 先停 holds (its number); NOHOLD: a rule's round, an event's, never held
    wheld: B,
    nohold: bool,
    /// task_wake1's TELL_TIER (#305): "", digest or now
    tier: &'static str,
    /// kit task set N sent|reviewed|live's --from, --file, --read, --how, --machine, --tree
    so: ShaOpt,
    /// kit task show --act K
    sact: Option<usize>,
    /// kit task show|list --json --part (#1040): that part of what it prints (far.rs task_parts)
    part: B,
    /// --shot bytes sent from another machine (KIT_SHOT_IN=1): the folder they are put in, stdin's lines, how many taken
    shin: Option<(PathBuf, B)>,
    shn: usize,
    /// (#371) --page bytes sent from another machine: (the --page as it came, <machine>:<path>; its bytes)
    pgin: Vec<(B, B)>,
    /// TASK_ON, or --on's machine: where task_far sends it (empty: office.conf's tasks=)
    ton: B,
    /// what the cards' machine printed last (task_far's TFO)
    tfo: B,
    /// (#300) kit task say --decision [--replaces K], --update --health H
    dec: bool,
    rpl: B,
    hlt: B,
    /// (#308) kit event: the cells that pushed the commit, read here, sent to the cards' machine (KIT_EVENT_CELLS)
    fcells: B,
    /// (#927) --model, --account of kit task set N claude, act, new (empty: not given)
    cmo: B,
    cac: B,
    /// (#492) the number of the action act_new wrote last
    pub(crate) nact: i64,
}

#[derive(Default)]
struct ShaOpt {
    fr: B,
    ff: B,
    rd: B,
    hw: B,
    mc: B,
    tre: B,
}

/// git ARGS here (or in DIR), its stdout without the new line at its end; it failed: none
fn git(dir: Option<&[u8]>, a: &[&[u8]]) -> Option<B> {
    use crate::os::OsStrExt;
    let mut c = Command::new("git");
    if let Some(d) = dir {
        c.arg("-C").arg(std::ffi::OsStr::from_bytes(d));
    }
    for x in a {
        c.arg(std::ffi::OsStr::from_bytes(x));
    }
    let o = c.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let mut v = o.stdout;
    while v.last() == Some(&b'\n') {
        v.pop();
    }
    o.status.success().then_some(v)
}

/// kit task say|act ARGS (ARGS: the words after task) as unix/kit's cmd_task: its exit code; 3: not done here (nothing written).
pub fn main(args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    match r.task(args) {
        Ok(()) => 0,
        Err(Stop::Exit(c)) => c,
        Err(Stop::Die(c, m)) => {
            let m = if c == "usage" && m == USE.as_bytes() { short_use(args.first().map_or(&b""[..], |a| a)) } else { m };
            put(true, &bb!("kit: ", m, "\n"));
            if r.json {
                put(false, &bb!("{\"error\": {\"code\": ", json_s(c.as_bytes()), ", \"message\": ", json_s(&m), "}}\n"));
            }
            1
        }
    }
}

/// kit pending done ID (#291 step 3): the question taken back, as unix/kit's cmd_pending done; 3: not its (unix/kit does it)
pub fn pending_main(args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    if let Some(c) = pend_far_ps(&sh, b"done", args) {
        return c;
    }
    if let Some(c) = far::pend_far(&sh, b"done", args) {
        return c;
    }
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    match r.pending_done(args) {
        Ok(()) => 0,
        Err(Stop::Exit(c)) => c,
        Err(Stop::Die(_, m)) => {
            put(true, &bb!("kit: ", m, "\n"));
            1
        }
    }
}

/// kit pending recheck ID [--for SEC] (#433): its --check run now, not at the next patrol (a program that just did its
/// part, the App right after 打開: again every KIT_RECHECK_EVERY s, 5, for SEC); passed: answered 做好了, 0; 1: not yet
pub fn recheck_main(args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    if let Some(c) = far::pend_far(&sh, b"recheck", args) {
        return c;
    }
    let (mut id, mut sec) = (B::new(), 0i64);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_slice() {
            b"--for" if args.get(i + 1).is_some_and(|v| digits(v)) => {
                sec = n10(&args[i + 1]);
                i += 1;
            }
            x if id.is_empty() && !x.starts_with(b"-") => id = x.to_vec(),
            _ => {
                put(true, "kit: 用法：kit pending recheck <題名> [--for 秒]\n".as_bytes());
                return 1;
            }
        }
        i += 1;
    }
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    let Some(p) = crate::pending::read_all(&r.pd.clone()).into_iter().find(|p| p.id == id) else {
        put(true, &bb!("kit: 沒有 ", id, " 這題（答過了或題名打錯）\n"));
        return 1;
    };
    if p.check.is_empty() {
        put(true, &bb!("kit: ", id, " 沒有 --check，沒東西可查\n"));
        return 1;
    }
    let every = { let e = env("KIT_RECHECK_EVERY"); if digits(&e) { n10(&e).max(1) } else { 5 } };
    let end = sh.now() + sec;
    // (#492) the tries counted, not the clock: under a fixed KIT_RS_NOW (the tests) the clock never reaches end, and the loop
    // ran on for good (on home-ci it held the kit section until its 1 hour timeout)
    let mut left = sec / every;
    // one loop per question (t1h on 345cd3f: 做好了 pressed again started another): .recheck-<id> holds its end; a lock
    // whose end is past (that loop died) does not count. A single check (no --for) takes none
    let lock = r.pd.join(crate::sh::p(&bb!(".recheck-", id)));
    if sec > 0 {
        if crate::nf::read(&lock).is_ok_and(|v| digits(&v) && n10(&v) > sh.now()) {
            put(false, &bb!(id, " 已經有一支在重查\n"));
            return 0;
        }
        let _ = crate::nf::write(&lock, end.to_string());
    }
    let rc = loop {
        // (#433) one he signs: its check run and its progress (check_result) kept, never answered: he still signs it himself
        let got = if p.sign { crate::pend_ans::pend_check(&r, &p).map(|_| B::new()) } else { patrol::check_answer(&mut r, &p) };
        match got {
            Ok(_) if p.sign => {
                put(false, &bb!(id, " 檢查過了：要站長自己簽章才收，沒替他答\n"));
                break 0;
            }
            Ok(w) => {
                put(false, &bb!(id, " 檢查過了（", w, "）：當成站長答「做好了」\n"));
                break 0;
            }
            Err(why) if left <= 0 => {
                put(true, &bb!("kit: 還沒好：", why, "\n"));
                break 1;
            }
            Err(_) => {
                left -= 1;
                std::thread::sleep(std::time::Duration::from_secs(every as u64))
            }
        }
        // answered meanwhile (another loop, the patrol, him): nothing left to check
        if !crate::pending::ids(&r.pd).contains(&id) {
            put(false, &bb!(id, " 已經答掉了，不再查\n"));
            break 0;
        }
    };
    if sec > 0 {
        let _ = crate::nf::remove_file(&lock);
    }
    rc
}

/// kit pending notify ID [--json] (#291 step 4): the question's notice in Herdr again, under a new id; 3: not its
pub fn notify_main(args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    if let Some(c) = far::pend_far(&sh, b"notify", args) {
        return c;
    }
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    r.json = args.iter().any(|a| a == b"--json");
    crate::sh::json_out(r.json);
    match r.pending_notify(args) {
        Ok(()) => 0,
        Err(Stop::Exit(c)) => c,
        Err(Stop::Die(c, m)) => {
            put(true, &bb!("kit: ", m, "\n"));
            if r.json {
                put(false, &bb!("{\"error\": {\"code\": ", json_s(c.as_bytes()), ", \"message\": ", json_s(&m), "}}\n"));
            }
            1
        }
    }
}

/// ucut (OPEN_AWK): blanks made one space, ends trimmed, its first N-1 characters and … when it has more than N
pub fn ucut(s0: &[u8], n: usize) -> B {
    let mut s = B::new();
    for &c in s0 {
        let bl = matches!(c, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x0b);
        if bl {
            if s.last() != Some(&b' ') {
                s.push(b' ');
            }
        } else {
            s.push(c);
        }
    }
    if s.first() == Some(&b' ') {
        s.remove(0);
    }
    if s.last() == Some(&b' ') {
        s.pop();
    }
    let (mut i, mut k, mut m) = (0usize, 0usize, 0usize);
    while i < s.len() {
        k += 1;
        if k == n {
            m = i;
        }
        let b = s[i];
        i += if b < 0x80 { 1 } else if b < 0xe0 { 2 } else if b < 0xf0 { 3 } else { 4 };
    }
    if k <= n {
        return s;
    }
    bb!(&s[..m], "…")
}

/// kit pending add ... (#291 step 4): the question kept, its card told, Herdr's notice; 3: not its (unix/kit does it)
pub fn add_main(args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    if let Some(c) = pend_far_ps(&sh, b"add", args) {
        return c;
    }
    if let Some(c) = far::pend_far(&sh, b"add", args) {
        return c;
    }
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    match r.pending_add(args) {
        Ok(()) => 0,
        Err(Stop::Exit(c)) => c,
        Err(Stop::Die(_, m)) => {
            put(true, &bb!("kit: ", m, "\n"));
            1
        }
    }
}

/// kit pending add|done handed over by kit.ps1 (kit.cmd, Git Bash's kit: KIT_RS_PS1) with the questions on office.conf's tasks=
/// machine: forwarded there as kit.ps1's Pend-Far does (unix/kit's pend_far did before it got here): its exit code; None: run here
/// (not forwarded: a word without its value, a done whose id is not a name or is kept here)
fn pend_far_ps(sh: &Sh, sub: &[u8], args: &[B]) -> Option<i32> {
    if env("KIT_RS_PS1").is_empty() || !env("KIT_TASKS_HERE").is_empty() || sh.office_get("tasks").is_empty() {
        return None;
    }
    let json = args.iter().take_while(|a| a.as_slice() != b"--").any(|a| a == b"--json");
    let mut fw: Vec<B> = vec![b"pending".to_vec(), sub.to_vec()];
    let mut shots: Vec<B> = Vec::new();
    if sub == b"add" {
        let me = sh.office_get("machine");
        let mut i = 0;
        while i < args.len() {
            let a = args[i].as_slice();
            if matches!(a, b"--pid" | b"--in" | b"--id" | b"--task" | b"--choice" | b"--say" | b"--default" | b"--after" | b"--page" | b"--step" | b"--copy" | b"--note" | b"--open" | b"--check" | b"--check-what" | b"--by-hand" | b"--then" | b"--no-task" | b"--why" | b"--shot" | b"--no-shot" | b"--behind") {
                let mut v = args.get(i + 1)?.clone();
                i += 2;
                if a == b"--pid" {
                    continue; // (a program here: kept until done there)
                }
                if a == b"--shot" {
                    shots.push(v);
                    continue;
                }
                if matches!(a, b"--page" | b"--open") && !(v.starts_with(b"http://") || v.starts_with(b"https://")) {
                    let pt = p(&v);
                    let rooted = pt.has_root() || pt.is_absolute() || (cfg!(windows) && v.get(1) == Some(&b':'));
                    if !rooted {
                        v = pb(&std::env::current_dir().unwrap_or_default().join(pt));
                    }
                    v = bb!(me, ":", v); // (a page here: this machine's, there)
                }
                if a == b"--in" && v.first() == Some(&b't') && v.get(1).is_some_and(u8::is_ascii_digit) && !v.contains(&b'/') {
                    v = bb!(me, "/", v); // a tab here: <machine>/<tab> there
                }
                fw.push(a.to_vec());
                fw.push(v);
                continue;
            }
            if a == b"--" {
                fw.extend(args[i..].iter().cloned());
                break;
            }
            fw.push(a.to_vec());
            i += 1;
        }
    } else {
        // done: its id (the first word but --json), a name not kept here
        let mut id: &[u8] = b"";
        let mut i = 0;
        while i < args.len() {
            let a = args[i].as_slice();
            if a == b"--json" {
                i += 1;
                continue;
            }
            if matches!(a, b"--sig" | b"--at" | b"--host" | b"--from") {
                i += 2;
                continue;
            }
            if a != b"--" {
                id = a;
            }
            break;
        }
        let ok = !id.is_empty() && id[0] != b'.' && id.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
        if !ok || sh.conf.join("notes/pending").join(p(id)).exists() {
            return None; // (usage: said here; kept here: here)
        }
        fw.extend(args.iter().cloned());
    }
    Some(far::far_out(sh, fw, json, true, &shots))
}

/// tr '\t\r\n' '   ' | sed 's/^ *//; s/ *$//'
pub(crate) fn norm(x: &[u8]) -> B {
    let x: B = x.iter().map(|&c| if matches!(c, b'\t' | b'\r' | b'\n') { b' ' } else { c }).collect();
    let a = x.iter().position(|&c| c != b' ').unwrap_or(x.len());
    let b = x.iter().rposition(|&c| c != b' ').map_or(a, |e| e + 1);
    x[a..b.max(a)].to_vec()
}

/// awk -v VAR=X : X with awk's escapes taken (\\ \" \/ \n \t \r \a \b \f \v, octal); another: kept as it is
pub(crate) fn awk_v(x: &[u8]) -> B {
    let mut o = B::new();
    let mut i = 0;
    while i < x.len() {
        if x[i] != b'\\' || i + 1 >= x.len() {
            o.push(x[i]);
            i += 1;
            continue;
        }
        let c = x[i + 1];
        i += 2;
        match c {
            b'\\' | b'"' | b'/' => o.push(c),
            b'n' => o.push(b'\n'),
            b't' => o.push(b'\t'),
            b'r' => o.push(b'\r'),
            b'a' => o.push(7),
            b'b' => o.push(8),
            b'f' => o.push(12),
            b'v' => o.push(11),
            b'0'..=b'7' => {
                let mut v = (c - b'0') as u32;
                let mut k = 1;
                while k < 3 && i < x.len() && (b'0'..=b'7').contains(&x[i]) {
                    v = v * 8 + (x[i] - b'0') as u32;
                    i += 1;
                    k += 1;
                }
                o.push(v as u8);
            }
            _ => {
                o.push(b'\\');
                o.push(c);
            }
        }
    }
    o
}

impl<'a> Run<'a> {
    fn pending_done(&mut self, a: &[B]) -> R<()> {
        let id = match a {
            [x] if !x.is_empty() && x[0] != b'.' && x.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) => x.clone(),
            _ => return die("usage", "用法：kit pending done <名字>".into()),
        };
        let f = self.pd.join(p(&id));
        // (not known to be there or not is no answer: who asked keeps its note of it)
        if matches!(std::fs::metadata(&f), Err(e) if e.kind() != std::io::ErrorKind::NotFound) {
            return die("no-write", bb!("讀不到 ", self.pd.as_os_str().as_encoded_bytes()));
        }
        if !f.is_file() {
            self.say(bb!("（沒有 ", id, " 這一項）"));
            return Ok(());
        }
        // (the tab before anything goes)
        self.here_tab()?;
        if crate::nf::remove_file(&f).is_err() {
            return die("no-write", bb!("寫不進 ", self.pd.as_os_str().as_encoded_bytes()));
        }
        self.say(bb!("拿掉了：", id));
        let mut w: Vec<B> = [self.htab.clone(), self.hagent.clone(), env("KIT_ANSWER_FROM")].into_iter().filter(|x| !x.is_empty()).collect();
        if w.is_empty() {
            w.push("不是在格子裡收的：面板、手機或終端機".into());
        }
        // taken back, not answered: progress on who waits for it, no one woken as if it came (#152)
        self.event(&[b"ask", &id, b"withdrawn", b"--note", &bb!("題目收掉了，沒回答（kit pending done，", w.join(&b" "[..]), "）")], &[("KIT_EVENT_PROG", b"1"), ("JSON_OUT", b"")]);
        Ok(())
    }
    /// (#781) kit pending add --root SCRIPT --review RECORD --machine HOST (this one: #1002, jay reads which): the question rootd takes, from the script itself (its path under
    /// $HOME, its sha256, size and lines, its header's `# 用途：` line), the review's record (its first line 「給過 <that sha256>」:
    /// a reminder, jay's account writes it) and how to stop rootd; ID made root-mac-…; one such question waiting at a time
    #[allow(clippy::too_many_arguments)]
    fn root_question(&self, root: &[u8], rv: &[u8], mc: &[u8], id: &mut B, text: &[u8], ch: &[B], df: &[u8], stp: &[[B; 4]], sy: &[u8], bh: &[u8], ck: &[u8], fyi: bool) -> R<B> {
        let tl = |m: &str| die::<B>("usage", m.as_bytes().to_vec());
        if !norm(text).is_empty() || !ch.is_empty() || !df.is_empty() || !stp.is_empty() || !sy.is_empty() || !bh.is_empty() || !ck.is_empty() || fyi {
            return tl("--root 的題目由 kit 自己寫：不要給題目文字、--choice、--default、--step、--say、--by-hand、--check、--fyi（站長按「裝」或「先不要」，要簽章）");
        }
        if rv.is_empty() {
            return tl("--root 要帶 --review <審查紀錄檔>（第一行「給過 <腳本的 sha256>」）");
        }
        let here = crate::pending::host();
        if mc != here {
            return die("usage", bb!("--root 要帶 --machine <在哪台跑>，寫那台的 hostname -s；從這裡掛的只能在這台跑：--machine ", here));
        }
        let home = env("HOME");
        let path = std::fs::canonicalize(p(root)).map(|x| x.into_os_string().into_encoded_bytes()).unwrap_or_default();
        let link = std::fs::symlink_metadata(p(root)).map_or(true, |m| !m.is_file());
        if link || !crate::rootd::path_ok(&path, &home) {
            return die("usage", bb!("--root 要是家目錄底下的一般檔（不是連結，路徑沒有控制字元）：", root));
        }
        let d = crate::nf::read(p(&path)).map_err(|e| Stop::Die("usage", bb!("讀不到 ", root, "：", e.to_string())))?;
        if d.len() as u64 > crate::rootd::MAX {
            return tl("--root 的腳本最多 1 MiB");
        }
        // the Mac's bash 3.2 in UTF-8 reads "$L）" as a variable named L plus the full-width bytes: 'L�: unbound
        // variable' under set -u, after the work it did before (#781: two of jay's three root installs said ✗)
        if let Some(n) = lines(&d).position(|l| {
            (0..l.len()).any(|i| {
                let mut j = i + 1;
                if l[i] != b'$' || (i > 0 && l[i - 1] == b'\\') || !l.get(j).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') {
                    return false;
                }
                while l.get(j).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_') {
                    j += 1;
                }
                l.get(j).is_some_and(|&c| c >= 0x80)
            })
        }) {
            return die("usage", bb!("--root 的腳本第 ", (n + 1).to_string(), " 行有 $變數 後面緊接中文：Mac 的 bash 3.2 會把中文當成變數名（unbound variable），改寫成 ${變數}"));
        }
        let sha = crate::rootd::hex(&crate::sha::sha256(&d));
        let r = crate::nf::read(p(rv)).map_err(|e| Stop::Die("usage", bb!("讀不到審查紀錄 ", rv, "：", e.to_string())))?;
        if !lines(&r).next().is_some_and(|l| l.starts_with(format!("給過 {sha}").as_bytes())) {
            return die("usage", bb!("審查紀錄 ", rv, " 第一行要是「給過 ", sha, "」（這支腳本現在的 sha256）：先送審，給過再掛"));
        }
        let use_ = lines(&d).take(10).find_map(|l| l.strip_prefix("# 用途：".as_bytes())).map(|x| norm(x)).unwrap_or_default();
        if use_.is_empty() || use_.len() > 120 || index_of(&use_, crate::rootd::SEP.as_bytes()).is_some() || use_.iter().any(|&c| c < 0x20) {
            return tl("--root 的腳本前 10 行要有一行「# 用途：<一句話>」（最多 120 bytes，不能有「｜」）：站長在題目看到的就是這句");
        }
        let rname = rv.rsplit(|&c| c == b'/').next().unwrap_or(rv);
        let q = crate::rootd::compose(&path, &d, &use_, rname, &crate::rootd::hex(&crate::sha::sha256(&r)), mc);
        if crate::rootd::parse(&q, &home, mc).is_err() {
            return tl("--root：組出來的題目 rootd 讀不回來（檔名或用途有「｜」？）");
        }
        let stem = path.rsplit(|&c| c == b'/').next().unwrap_or(&path);
        let base: B = if id.is_empty() { stem.iter().copied().filter(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)).take(40).collect() } else { id.clone() };
        *id = if base.starts_with(crate::rootd::ID.as_bytes()) { base } else { bb!(crate::rootd::ID, base) };
        if let Some(x) = crate::pending::ids(&self.pd).into_iter().find(|x| x.starts_with(crate::rootd::ID.as_bytes()) && x != id) {
            return die("usage", bb!("已經有一題 ", x, " 在等站長按（rootd 一次一題）：等它答了或 kit pending done ", x, " 再掛"));
        }
        Ok(q)
    }
    fn pending_add(&mut self, a: &[B]) -> R<()> {
        const USE: &str = "用法：kit pending add \"在等你什麼\" [--id 名字] [--pid 程式編號 | --keep] [--choice 選項]... [--task 編號 [--why \"為什麼是你掛\"] | --no-task 為什麼] [--sign | --fyi] [--say \"你要打的那一句\" [--in 格子]] [--blocking] [--by-hand 為什麼] [--then \"按了之後會怎樣\"] [--replaces 舊題名] [--default 選項 [--after 24h]] [--shot 圖]... [--no-shot 為什麼] [--behind 哪台、為什麼] [--page 說明頁]... | kit pending add --root <腳本> --review <審查紀錄> --machine <hostname -s> [--id 名字] [--task 編號]（Mac：rootd 用 root 跑，站長手機按指紋）";
        let usage = || die::<()>("usage", USE.into());
        let tl = |c: &'static str, m: &str| die::<()>(c, m.as_bytes().to_vec());
        let (mut id, mut pid, mut tk, mut rpl, mut text, mut ch) = (B::new(), B::new(), B::new(), B::new(), B::new(), Vec::<B>::new());
        let (mut keep, mut sign, mut fyi, mut blk) = (false, false, false, false);
        let (mut bh, mut nt, mut th, mut df, mut af, mut sy, mut tin, mut ck, mut ckw) = (B::new(), B::new(), B::new(), B::new(), B::new(), B::new(), B::new(), B::new(), B::new());
        let (mut how, mut ns, mut bd) = (B::new(), B::new(), B::new());
        let (mut root, mut rv, mut mc) = (B::new(), B::new(), B::new());
        let mut stp: Vec<[B; 4]> = Vec::new();
        let mut i = 0;
        let add = |t: &mut B, w: &[u8]| {
            if !t.is_empty() {
                t.push(b' ');
            }
            t.extend_from_slice(w);
        };
        while i < a.len() {
            let f = a[i].as_slice();
            let v = a.get(i + 1);
            let need = matches!(
                f,
                b"--id" | b"--pid" | b"--task" | b"--replaces" | b"--by-hand" | b"--no-task" | b"--page" | b"--then" | b"--default" | b"--after" | b"--say" | b"--in" | b"--step" | b"--copy" | b"--note" | b"--open" | b"--check" | b"--check-what" | b"--choice" | b"--how" | b"--root" | b"--review" | b"--machine" | b"--why" | b"--shot" | b"--no-shot" | b"--behind"
            );
            if need && v.is_none() {
                return usage();
            }
            let v = v.map(|x| x.as_slice()).unwrap_or(b"");
            match f {
                b"--id" => id = v.to_vec(),
                b"--task" => tk = v.to_vec(),
                b"--replaces" => rpl = v.to_vec(),
                b"--pid" => pid = v.to_vec(),
                b"--keep" | b"--sign" | b"--fyi" | b"--blocking" => {
                    match f {
                        b"--keep" => keep = true,
                        b"--sign" => sign = true,
                        b"--fyi" => fyi = true,
                        _ => blk = true,
                    }
                    i += 1;
                    continue;
                }
                b"--by-hand" | b"--no-task" | b"--then" | b"--default" | b"--say" | b"--why" => {
                    let c = norm(v);
                    if c.is_empty() {
                        return usage();
                    }
                    match f {
                        b"--by-hand" => bh = c,
                        b"--no-task" => {
                            if c.len() > PEND_MAX {
                                return tl("too-long", "--no-task 太長（最多 300 bytes）");
                            }
                            nt = c
                        }
                        b"--then" => {
                            if c.len() > PEND_MAX {
                                return tl("too-long", "--then 太長（最多 300 bytes）：一句話說按了之後會怎樣");
                            }
                            th = c
                        }
                        b"--default" => df = c,
                        b"--why" => {
                            if c.len() > PEND_MAX {
                                return tl("too-long", "--why 太長（最多 300 bytes）");
                            }
                            self.wy = c
                        }
                        _ => sy = c,
                    }
                }
                b"--how" => {
                    how = norm(v);
                    if how.len() > 2 * PEND_MAX {
                        return tl("too-long", "--how 太長（最多 600 bytes）：身分、在哪、跑了什麼各一句");
                    }
                }
                b"--shot" => {
                    self.shot_arg(v)?;
                    if self.shots.len() > 6 {
                        return tl("usage", "--shot 最多 6 張");
                    }
                }
                b"--no-shot" => {
                    ns = norm(v);
                    if ns.is_empty() {
                        return usage();
                    }
                    if ns.len() > PEND_MAX {
                        return tl("too-long", "--no-shot 太長（最多 300 bytes）：一句話說為什麼沒有畫面可以附");
                    }
                }
                b"--behind" => {
                    bd = norm(v);
                    if bd.is_empty() {
                        return usage();
                    }
                    if bd.len() > PEND_MAX {
                        return tl("too-long", "--behind 太長（最多 300 bytes）：一句話說哪台還沒換到、為什麼照掛");
                    }
                }
                b"--after" => af = v.to_vec(),
                b"--root" => root = v.to_vec(),
                b"--review" => rv = v.to_vec(),
                b"--machine" => mc = v.to_vec(),
                b"--in" => tin = v.to_vec(),
                b"--page" => self.page_arg(v)?,
                b"--step" | b"--copy" | b"--note" | b"--open" | b"--check" | b"--check-what" => {
                    let mut c = norm(v);
                    if c.is_empty() {
                        return usage();
                    }
                    if c.len() > PEND_MAX {
                        return die("too-long", bb!(f, " 太長（最多 300 bytes）"));
                    }
                    match f {
                        b"--step" => {
                            if stp.len() >= 8 {
                                return tl("usage", "最多 8 步");
                            }
                            stp.push([c, B::new(), B::new(), B::new()]);
                        }
                        b"--check" => ck = c,
                        b"--check-what" => ckw = c,
                        _ => {
                            if stp.is_empty() {
                                return die("usage", bb!(f, " 要接在一個 --step 後面（那一步的）"));
                            }
                            if f == b"--open" {
                                let o0 = std::mem::take(&mut self.pg);
                                let r = self.page_arg(v);
                                c = std::mem::replace(&mut self.pg, o0).pop().unwrap_or_default();
                                r?;
                            }
                            let k = match f {
                                b"--copy" => 1,
                                b"--note" => 2,
                                _ => 3,
                            };
                            stp.last_mut().unwrap()[k] = awk_v(&c);
                        }
                    }
                }
                b"--choice" => {
                    let c = norm(v);
                    if c.is_empty() {
                        return usage();
                    }
                    if c.len() > 80 {
                        return die("too-long", bb!("選項太長（最多 80 bytes）：", c));
                    }
                    if ch.len() >= 6 {
                        return tl("usage", "最多 6 個選項");
                    }
                    ch.push(c);
                }
                b"--" => {
                    for w in &a[i + 1..] {
                        add(&mut text, w);
                    }
                    break;
                }
                _ if f.starts_with(b"-") => return usage(),
                _ => {
                    add(&mut text, f);
                    i += 1;
                    continue;
                }
            }
            i += 2;
        }
        // (#781) a script for the Mac's root service: the question is kit's own words (rootd reads it back whole), signed, 裝 or not
        let by_root = !root.is_empty();
        if by_root {
            // (#961) the script, its review and the rootd that runs it are on the machine that asked, not here
            let from = env("KIT_TAB");
            if far_tab(&from) {
                return die("usage", bb!(from, " 掛的 --root 收不了：任務卡在 ", crate::pending::host(), "，那台讀不到你的腳本，簽了你那台的 rootd 也不收。改請站長在那台的終端機自己跑（要送審的照送），或把腳本放到 ", crate::pending::host(), " 由那台的格掛"));
            }
            text = self.root_question(&root, &rv, &mc, &mut id, &text, &ch, &df, &stp, &sy, &bh, &ck, fyi)?;
            (sign, ch) = (true, vec![crate::rootd::YES.into(), crate::rootd::NO.into()]);
        } else if !rv.is_empty() || !mc.is_empty() {
            return tl("usage", "--review、--machine 要跟 --root 一起給");
        } else if id.starts_with(crate::rootd::ID.as_bytes()) {
            return tl("usage", "root-mac- 開頭的題只能由 kit pending add --root <腳本> --review <審查紀錄> --machine <hostname -s> 掛");
        }
        let text = norm(&text);
        if text.is_empty() {
            return usage();
        }
        if text.len() > PEND_MAX && !by_root {
            return tl("too-long", "太長（最多 300 bytes）：一句話說在等什麼就好");
        }
        if !pid.iter().all(u8::is_ascii_digit) || (keep && !pid.is_empty()) || (sign && fyi) {
            return usage();
        }
        if !tk.is_empty() && !nt.is_empty() {
            return tl("usage", "--task 和 --no-task 只能給一個");
        }
        if !self.shots.is_empty() && !ns.is_empty() {
            return tl("usage", "--shot 和 --no-shot 只能給一個");
        }
        if sy.len() > PEND_MAX {
            return tl("too-long", "--say 太長（最多 300 bytes）：只寫要打的那一句");
        }
        if !tin.is_empty() && sy.is_empty() {
            return tl("usage", "--in 要跟 --say 一起給（到哪一格打那一句）");
        }
        let mut pg: Vec<B> = Vec::new();
        for x in std::mem::take(&mut self.pg).into_iter().chain(self.page_find(&text)) {
            if !x.iter().all(|c| matches!(c, b' ' | b'\t')) && !pg.contains(&x) && pg.len() < 4 {
                pg.push(x);
            }
        }
        if !tin.is_empty() && !Self::task_who(&tin) && !(tin[0] != b'.' && tin[0] != b'-' && tin.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && tin.len() <= 64) {
            return die("usage", bb!("--in 只能是格子、機器/格子或 agent 名稱：", tin));
        }
        if !af.is_empty() && df.is_empty() {
            return tl("usage", "--after 要跟 --default 一起給（時間到照哪個選項答）");
        }
        if !ckw.is_empty() && ck.is_empty() {
            return tl("usage", "--check-what 要跟 --check 一起給（檢查在看什麼）");
        }
        // (#253) the word the question asks for (回「X」) is a button
        let mut rx = B::new();
        for (o, c) in [("回「", "」"), ("回『", "』"), ("回\"", "\"")] {
            if let Some(i) = index_of(&text, o.as_bytes()) {
                let r = &text[i + o.len()..];
                if let Some(j) = index_of(r, c.as_bytes()) {
                    if j >= 1 && j < 37 {
                        rx = r[..j].to_vec();
                        break;
                    }
                }
            }
        }
        if !rx.is_empty() && !fyi && !ch.contains(&rx) {
            ch.insert(0, rx);
        }
        let starts = |x: &str| text.starts_with(x.as_bytes());
        let has_ = |x: &str| index_of(&text, x.as_bytes()).is_some();
        // (#703, jay 12/19 22:1x「說可以，實際上會有漏」) a 驗收 says who ran it, where, and what: #570 was checked with the
        // machine's link, not as the teachers it named; each part written out, so jay and the reviewers see what was not tried
        // (t1h on 85629dcb ①) 「要你驗收：…」「[驗收] …：…」 too: 驗收 anywhere before the first ：
        let acc = starts("驗收") || index_of(&text[..index_of(&text, "：".as_bytes()).unwrap_or(text.len())], "驗收".as_bytes()).is_some();
        if acc && !how_ok(&how) {
            return tl("usage", "驗收題要帶 --how \"身分：…；在哪：…；跑了：…\"：用誰的身分（哪個角色或格，不是主機或你自己的登入代替）、在哪（哪台、哪個 App 或畫面）、跑了什麼（使用者那條路從頭到尾），三樣都要寫");
        }
        // (#492, 12/16 t18-win-update-window: 「做好了｜先不要」, nothing on how, for two hours) his own 做好了 button: he does something
        let told_done = ch.iter().any(|c| c == "做好了".as_bytes());
        if ch.is_empty() && !fyi && (!stp.is_empty() || !ck.is_empty() || starts("要你做") || starts("請你")) {
            ch.push("做好了".into());
        }
        // (#385, jay 12/14 on sec-728「同意就在 t2 那格打」; #492 12/18 prod-readonly-245「同意請在 home/t2h 那格放行」) he answers in the App: buttons, never "go type in that tab"
        if bh.is_empty() && ["那格打", "那一格打", "那格輸入", "格子裡打", "終端機打", "那格放行", "那一格放行", "那格同意", "那格按"].iter().any(|w| has_(w)) {
            return tl("usage", "不要叫站長去某一格打字：給 --choice 讓他在 App 按（要簽章的加 --sign，App 用指紋），你的格用 --wait ask:<題名> 等他按；真的只能他手做才加 --by-hand \"為什麼\"");
        }
        // (#492 12/19 book-curator-reconnect「重連…的連線，讓它叫得到新的兩個查詢工具」) a cell's MCP connects again when
        // it restarts, with the login kept: kit tab relaunch, not his hands
        if bh.is_empty() && ["重連", "重新連線", "重新連接"].iter().any(|w| has_(w)) {
            return tl("usage", "MCP 重連不用站長：kit tab relaunch <那格>（閒著才重開，存著的登入會重連、新工具就有）；還沒登入過的 MCP 走 kit link。真的只能他手做才加 --by-hand \"為什麼\"");
        }
        // (#866, jay 12/21「為什麼一直要手動」: six PRs held by a cell's own label, then orderline #77 he had already let go in the
        // App, each came back as "merge it on GitHub") merging is the reviewers' and the repo's release path, not his hands
        let qa = bb!(text, "\n", stp.iter().map(|t| bb!(t[0], " ", t[3], "\n")).collect::<Vec<B>>().concat());
        let qh = |w: &str| index_of(&qa, w.as_bytes()).is_some();
        if !fyi && bh.is_empty() && !starts("驗收") && (qh("合併") || qh("merge") || qh("Merge")) && (qh("PR") || qh("/pull/") || qh("pull request")) {
            return tl("usage", "合併 PR 不用站長按：審查格給過完整 head sha、CI 綠，由那個 repo 的放行程式合（不經過 agent，照審查紀錄和 CI 自己合）；那個 repo 還沒有放行程式，開卡給管它的格做一條（#866）。真的只能他合才加 --by-hand \"為什麼\"");
        }
        let wild = |a: &str, b: &str| index_of(&text, a.as_bytes()).is_some_and(|i| index_of(&text[i + a.len()..], b.as_bytes()).is_some());
        if !starts("驗收") && (has_("審自己") || has_("自己的 PR") || has_("自己的PR") || has_("自己開的 PR") || has_("自己開的PR") || wild("approve", "own") || wild("review", "own")) {
            return tl("self-review", "不能審、放行自己開的 PR 不用問站長：請別格開同一支 PR（kit task act <卡> \"重開這支 PR\" --agent <別格>），由你來審，或交給 t1h／t2 審");
        }
        if (starts("要你做") || (told_done && ck.is_empty())) && stp.is_empty() && sy.is_empty() && pg.is_empty() && !has_("http://") && !has_("https://") {
            return tl("usage", "「要你做」、選項有「做好了」的題要寫怎麼做：每一步一個 --step（要打的加 --copy \"指令\"，要開的加 --open 網址或說明頁），或把連結寫在題目裡");
        }
        // (#492: "…要你在 Mac 貼一行" mid-sentence passed) words telling him to paste count as a step wherever they are
        // (#492 行動 205, 12/19 sign-agents-624d: --by-hand 「金鑰只在他的 Mac」 and a line to paste; he pasted it into Windows'
        // PowerShell) a command is what a cell on that machine runs, not his hands: only one asking his password (sudo) or
        // taking him to a tab's prompt (hc attach, the patrol's) is his to paste
        if !fyi && !bh.is_empty() && stp.iter().any(|t| !t[1].is_empty() && !t[1].starts_with(b"hc attach") && index_of(&t[1], b"sudo").is_none()) {
            return tl("usage", "要貼的指令不用站長貼：派給那台的格在背景跑（kit task act <卡> \"跑：…\" --agent <那台的格>；Mac 是 mac-main），要他同意就掛 --choice 或 --sign 的題；只有要他密碼（sudo）或接到一格（hc attach）才給他貼");
        }
        // (#781, jay 12/20「那跟手機按指紋不一樣啊 下次別這樣」) a Mac with rootd: sudo is his fingerprint on the phone, not his
        // password at the Mac; --by-hand only when rootd itself is broken (said so).
        // A question he signs is that fingerprint already: what it is about may say sudo (#945), a line to paste may not
        if cfg!(target_os = "macos") && !by_root && std::path::Path::new(crate::rootd::PLIST).exists() && !fyi && index_of(&bh, b"rootd").is_none() && (has_("sudo") && !sign || stp.iter().any(|t| index_of(&t[1], b"sudo").is_some())) {
            return tl("usage", "這台 Mac 有 rootd：要 root 的事用 kit pending add --root <腳本> --review <審查紀錄> --machine <hostname -s> --task N，站長在手機按指紋就好，不用到 Mac 打密碼；rootd 壞了才用 --by-hand，理由寫 rootd 怎麼了");
        }
        let paste = ["貼一行", "貼上這", "貼這行", "貼到終端"].iter().any(|w| has_(w));
        if !fyi && bh.is_empty() && (!stp.is_empty() || !sy.is_empty() || starts("要你做") || paste) {
            let mut x: Vec<String> = Vec::new();
            // #433: 「同一連結按三次」 is three steps for him, not one
            let ns: usize = if stp.is_empty() { times(&text) } else { stp.iter().map(|t| times(&t[0])).sum() };
            if ns > 2 {
                x.push(format!("{} 步", ns));
            }
            if !sy.is_empty() || stp.iter().any(|t| !t[1].is_empty()) || paste {
                x.push("要他貼指令".into());
            }
            let all = bb!(text, " ", sy, " ", stp.iter().map(|t| bb!(t.join(&b'\t'), "\n")).collect::<Vec<B>>().concat());
            if ["秒內", "限時", "貼回"].iter().any(|w| index_of(&all, w.as_bytes()).is_some()) {
                x.push("要他限時貼回".into());
            }
            if !x.is_empty() {
                return die("usage", format!("站長親手做的題要簡單（現在：{}）：改成一個連結或一個按鈕——指令由 kit 或你的格在背景跑，他只要打開一個網址（--open）或按一下，做好了用 --check 自動偵測；真的只能他親手做（改 BIOS、要他的管理員密碼），加 --by-hand \"為什麼\"", x.join("、")).into_bytes());
            }
        }
        if !fyi && bh.is_empty() && !pg.is_empty() && (ch.is_empty() || ch == ["做好了".as_bytes().to_vec()]) && stp.iter().all(|t| t[3].is_empty()) && !(starts("要你看") || has_("http://") || has_("https://")) && (starts("要你") || starts("請你")) {
            return tl("usage", "把要他按的連結做成 --step \"…\" --open <網址>，不要叫他去說明頁裡找");
        }
        // (#467, 12/14: three of home/t2's had no button) he answers in the App: a question with nothing to press waits forever.
        // An agent's is refused; a script's (CI, setup: no agent: kit far gives one on another machine a tab, <machine>/<user>, but no agent) gets 知道了, not lost;
        // after the checks above, whose words name what is missing better
        if ch.is_empty() && !fyi && bh.is_empty() {
            // a signed 知道了 reads as a yes (t10v, t4yj 12/14): one to sign names what he signs (a prefix without --sign: refused below)
            if !self.sh.here_tab().1.is_empty() || sign {
                return tl("usage", "站長按不了：加 --choice 可以 --choice 先不要（他在 App 按一個）；只是告訴他的用 --fyi");
            }
            ch.push("知道了".into());
        }
        // #459: the phone signs root-connect / root-enroll only from the root screen; a question by that name would get the same signature
        if matches!(&id[..], b"root-connect" | b"root-enroll") {
            return die("usage", bb!(id, " 是手機連 root、登錄手機用的簽章名字，不能拿來掛題（--sign 也不行）：換個 --id"));
        }
        if let Some(pre) = crate::pending::sign_prefixes().iter().find(|x| id.starts_with(x)).filter(|_| !sign) {
            let pre = &pre[..pre.len() - 1];
            let root = if crate::pending::SIGN_BUILTIN.iter().any(|x| x.as_bytes() == bb!(pre, "-")) { B::new() } else { bb!("；", pre, "- 是 root 在 ", crate::pending::SIGN_LIST, " 加的") };
            return die("usage", bb!(pre, "- 開頭的題目要站長本人答：加 --sign（指紋簽章）。這些前綴是真錢（real-）、金鑰密碼（key-、secret-）、正式資料庫寫入（dbw-）、刪找不回的資料（del-）、花錢（money-）、放寬資安（sec-）", root));
        }
        let mut auto = B::new();
        if !df.is_empty() {
            if sign {
                return tl("usage", "--sign 的題目不能有預設：要站長本人簽");
            }
            if !ch.contains(&df) {
                return die("usage", bb!("--default 要是其中一個 --choice：", df));
            }
            let a0: B = if af.is_empty() { b"24h".to_vec() } else { af.clone() };
            let bad = || die::<()>("usage", bb!("--after 寫成 小時h 或 分鐘m（例如 24h、90m）：", af));
            let (num, u) = a0.split_at(a0.len() - 1);
            if !(matches!(u, b"h" | b"m") && num.first().is_some_and(|c| (b'1'..=b'9').contains(c)) && digits(num)) {
                return bad();
            }
            let secs = if num.len() > 12 { i64::MAX } else { n10(num) * if u == b"h" { 3600 } else { 60 } };
            if secs > 2592000 {
                return die("usage", bb!("--after 最多 30 天：", af));
            }
            auto = n(self.sh.now() + secs);
        }
        if !tk.is_empty() {
            let tf = (self.tn.clone(), self.tf.clone());
            self.task_n(&tk)?;
            (self.tn, self.tf) = tf;
        }
        let rw = !rpl.is_empty();
        // (#297) one asked from another machine names what it takes away with --replaces, never by 取代 in its words
        if rpl.is_empty() && !far_tab(&env("KIT_TAB")) {
            // sed -n 's/.*取代 *「*\([A-Za-z0-9][A-Za-z0-9._-]*\).*/\1/p' (LC_ALL=C): the last 取代 followed by 「 and a name
            let k = "取代".as_bytes();
            let mut at = text.len();
            while let Some(i) = text[..at].windows(k.len()).rposition(|w| w == k) {
                let mut r = &text[i + k.len()..];
                while r.first() == Some(&b' ') {
                    r = &r[1..];
                }
                // (C locale: 「* is E3 80 and any number of 8C after them)
                let ok = r.starts_with(b"\xe3\x80");
                if ok {
                    r = &r[2..];
                    while r.first() == Some(&0x8c) {
                        r = &r[1..];
                    }
                }
                if ok && r.first().is_some_and(u8::is_ascii_alphanumeric) {
                    let e = r.iter().position(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))).unwrap_or(r.len());
                    rpl = r[..e].to_vec();
                    break;
                }
                at = i + k.len() - 1;
            }
        }
        if !rpl.is_empty() {
            let ok = rpl[0] != b'.' && rpl.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && rpl != id && self.pd.join(p(&rpl)).is_file();
            if !ok {
                if rw {
                    return die("not_found", bb!("--replaces：沒有 ", rpl, " 這一題在等（kit pending 看有哪些）"));
                }
                rpl = B::new();
            }
        }
        let me = crate::hooks::kit_pid();
        if !id.is_empty() {
            if id.len() > 64 || id[0] == b'.' || !id.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) {
                return usage();
            }
        } else {
            id = bb!(n(self.sh.now()), "-", n(me));
        }
        let mut found = false;
        if !pid.is_empty() {
            if !crate::pending::alive(&pid) {
                return die("no-agent", bb!("沒有這個程序：", pid));
            }
        } else if !keep && !far_tab(&env("KIT_TAB")) {
            if let Some((ap, _)) = agent_pid(me) {
                pid = n(ap);
                found = true;
            }
        }
        if found || pid.is_empty() {
            self.here_tab()?;
        } else {
            // here_tab PID: the tab of that process's start environment
            let e = proc_env(&pid);
            let get = |k: &[u8]| lines(&e).find_map(|l| l.strip_prefix(k).map(|x| x.to_vec())).unwrap_or_default();
            let mut t = get(b"KIT_TAB=");
            if t.is_empty() {
                t = get(b"HC_TERMINAL_ID=");
            }
            if t.is_empty() || t[0] == b'.' || t[0] == b'-' || !t.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) {
                self.htab = B::new();
                self.hagent = B::new();
            } else {
                self.hagent = self.sh.tab_get(&t, b"agent");
                self.htab = t;
            }
        }
        // (jay 12/10) a question for jay names its card: --task N, or the card this tab took; none: --no-task "why"
        // (#492 action 458) --no-task: no card, not the one this tab took (12/21 kit link's own question rode on t6q5's #859
        // and went with it when that card was closed)
        let tn = if !tk.is_empty() { n(n10(&tk)) } else if !nt.is_empty() { B::new() } else { self.tab_card() };
        // (#492 action 55) one from another machine's cell too (KIT_TAB machine/cell over hc exec): root's kill-hc-orphan had none, so
        // nothing took it off once its processes were gone
        if nt.is_empty() && (!env("HC_TERMINAL_ID").is_empty() || far_tab(&env("KIT_TAB"))) && tn.is_empty() {
            return tl("usage", "要站長決定的題要寫是哪張卡：加 --task <卡號>（這個決定屬於哪張卡）；真的沒有卡（例如整台機器的事），加 --no-task \"為什麼\"");
        }
        // (#1061) a card of another product: its own cells ask there, unless this one is on it
        let mut why = B::new();
        if !tn.is_empty() {
            let tf = (std::mem::replace(&mut self.tn, tn.clone()), std::mem::replace(&mut self.tf, self.td.join(format!("{}.tsv", s(&tn)))));
            let far = if self.at_card() { Ok(B::new()) } else { self.me_far("題沒掛") };
            (self.tn, self.tf) = tf;
            if !far?.is_empty() {
                why = self.wy.clone();
            }
        }
        let _ = crate::nf::create_dir_all(&self.pd);
        let w = std::fs::metadata(&self.pd).is_ok_and(|m| m.is_dir()) && crate::pending::writable(&self.pd);
        if !w {
            return die("no-write", bb!("寫不進 ", pb(&self.pd)));
        }
        // pend_prune: the ones whose agent is gone (or no question) out
        let items = crate::pending::read_all(&self.pd);
        for x in crate::pending::ids(&self.pd) {
            if !items.iter().any(|p| p.id == x) {
                let _ = crate::nf::remove_file(self.pd.join(p(&x)));
            }
        }
        let lab: B = match index_of(&text, "：".as_bytes()) {
            Some(i) if i > 0 => text[..i].to_vec(),
            _ if starts("驗收") => "驗收".into(),
            _ => B::new(),
        };
        let files = crate::Kit { conf: self.sh.conf.clone(), now: 0.0 }.task_files();
        let cards = crate::pending::cards_index(&files);
        if tn.is_empty() && !self.shots.is_empty() {
            return tl("usage", "--shot 的圖存在卡上：加 --task <卡號>");
        }
        // (#1097, jay 12/24「像這種任務都沒附圖我哪知道成果」) one that shows him something done has its pictures on the card
        if crate::pending::shows_result(&text) && self.shots.is_empty() && ns.is_empty() && !cards.shots.contains_key(&tn) {
            return tl("usage", "要站長看成果的題（驗收、看一下）要附圖，他才看得到做成什麼樣子：加 --shot <截圖檔>（最多 6 張；或先 kit task say <卡> \"這是什麼\" --shot <圖> 附到卡上）；真的沒有畫面（例如只改背景程式）加 --no-shot \"為什麼\"");
        }
        // (#1262) nor of a card that does not say what done looks like: he has nothing to check it against
        if starts("驗收") {
            if let Some((_, d)) = files.iter().find(|x| x.0 == tn) {
                let l = self.brief_lacks(&tn, &Card::from_bytes(&tn, d));
                if !l.is_empty() {
                    return die("usage", bb!(l, "。寫好再請站長驗收，他才知道要對什麼"));
                }
            }
        }
        // (#1094, jay 12/24「以為都好了」) nor while a computer's open window has not loaded what this card changed in a Herdr mod
        if crate::pending::shows_result(&text) && !tn.is_empty() && !as_bash() {
            let (l, stale) = mods::lacks(self.sh, &tn);
            if !stale.is_empty() {
                self.warn(bb!("面板新舊比不出來（", stale.join("、".as_bytes()), "：放卡那台超過 1 小時沒讀到 CI 測過的版本），各台換了沒請自己看過再請他驗收"));
            }
            if !l.is_empty() && bd.is_empty() {
                return die("usage", bb!("還有開著的電腦沒換到這張卡的新版，站長在那台看到的還是舊的：", l.join("；".as_bytes()), "。等那台換好再掛（kit mods list --json 看各台）；真的要照掛，加 --behind \"哪台、為什麼\""));
            }
            if !l.is_empty() {
                how = bb!(how, if how.is_empty() { "" } else { "；" }, "還沒換到新版的電腦：", bd);
            }
        }
        // (#492 12/19) the patrol already asks jay to type a line in that cell (held-…, its messages held): that wakes it to its
        // cards; another 「go type in home/t2」 is the same trip for him (t2-wake-cards next to held-home-t2)
        // (only one sending him there to type: --by-hand; never one to sign, a signed prefix, or a 驗收)
        let trip = !bh.is_empty() && !sign && !crate::pending::needs_sign(&id) && !starts("驗收");
        for x in items.iter().filter(|x| trip && x.id != id && x.id.starts_with(b"held-")) {
            let Some(a) = x.what.strip_prefix("要你打一句：".as_bytes()).map(|r| &r[..r.iter().position(|&c| c == b' ').unwrap_or(r.len())]) else { continue };
            let hit = (0..text.len()).any(|i| text[i..].starts_with(a) && !text.get(i + a.len()).is_some_and(|c| c.is_ascii_alphanumeric()) && (i == 0 || !text[i - 1].is_ascii_alphanumeric()));
            if !a.is_empty() && hit {
                self.say(bb!("已經有一題 ", x.id, " 請站長到 ", a, " 打一句，它醒了就看卡：沒有再掛一題（要它做的寫成卡上給它的行動；要等就 --wait ask:", x.id, "）"));
                return Ok(());
            }
        }
        if !tk.is_empty() && !lab.is_empty() {
            // one ask per card and label (#152); one he signs is a thing of its own (a root script's: its words before ： are
            // all alike), and whoever asks waits for that id: the other's stands in its way for no reason (#1448, 12/30)
            for x in items.iter().filter(|_| !sign && !crate::pending::needs_sign(&id)) {
                if x.id != id && x.id != rpl && x.what.starts_with(&lab) && crate::pending::task_of(x, &cards).unwrap_or_default() == tk {
                    self.say(bb!("#", tk, " 已經有一題「", lab, "」", x.id, " 在等站長，沒有再掛一題（要等它就 --wait ask:", x.id, "；要換內容：kit pending done ", x.id, " 再掛）"));
                    return Ok(());
                }
            }
        }
        let old = items.iter().find(|x| x.id == id);
        // (#297) a question that needs the owner's signature is never swapped for one that doesn't (same name, 取代, --replaces);
        // asked from another machine: never over a question another tab asked
        for x in items.iter().filter(|x| x.id == id || (!rpl.is_empty() && x.id == rpl)) {
            if !sign && (x.sign || crate::pending::sign_prefixes().iter().any(|p| x.id.starts_with(p))) {
                return die("usage", bb!(x.id, " 要站長簽章才收：換掉它的題也要 --sign"));
            }
            if far_tab(&self.htab) && x.tab != self.htab {
                return die("usage", bb!(x.id, " 是 ", if x.tab.is_empty() { "別處".as_bytes().to_vec() } else { x.tab.clone() }, " 掛的：別台的格不能蓋掉或取代它，換個 --id"));
            }
        }
        let (since, new) = match old {
            Some(x) => (x.at.clone(), false),
            None => (n(self.sh.now()), true),
        };
        let far = far_tab(&self.htab);
        let mut o = B::new();
        o.extend_from_slice(&bb!(if pid.is_empty() { B::new() } else { proc_start(&pid) }, "\n", pid, "\n"));
        o.extend_from_slice(&if !pid.is_empty() { proc_cwd(&pid) } else if !far { pwd() } else { B::new() });
        let up = if far {
            B::new()
        } else if !pid.is_empty() {
            proc_up(n10(&pid))
        } else {
            proc_up(if cfg!(windows) { proc_ppid(me) } else { cmd_out("ps", &["-o", "ppid=", "-p", &me.to_string()]).map(|v| crate::awk::num(&v) as i64).unwrap_or(0) }) // (Windows: kit.ps1's Proc-Parent $PID, no ps)
        };
        o.extend_from_slice(&bb!("\n", since, "\n", text, "\n", up, "\n", self.htab, "\n", self.hagent, "\n"));
        for c in &ch {
            o.extend_from_slice(&bb!(c, "\n"));
        }
        let fl = |o: &mut B, k: &str, v: &[u8]| o.extend_from_slice(&bb!("\t", k, "\t", v, "\n"));
        if sign {
            o.extend_from_slice(b"\tsign\n");
        }
        if fyi {
            o.extend_from_slice(b"\tfyi\n");
        }
        if !sy.is_empty() {
            fl(&mut o, "say", &sy);
        }
        if !tin.is_empty() {
            fl(&mut o, "in", &tin);
        }
        if blk {
            o.extend_from_slice(b"\tblocking\n");
        }
        if !df.is_empty() {
            fl(&mut o, "default", &df);
            fl(&mut o, "auto", &auto);
        }
        for x in &pg {
            fl(&mut o, "page", x);
        }
        for t in &stp {
            fl(&mut o, "step", &t.join(&b'\t'));
        }
        if !ck.is_empty() {
            fl(&mut o, "check", &ck);
        }
        if !ckw.is_empty() {
            fl(&mut o, "checkwhat", &ckw);
        }
        if !th.is_empty() {
            fl(&mut o, "then", &th);
        }
        if !how.is_empty() {
            fl(&mut o, "how", &how);
        }
        if !nt.is_empty() {
            fl(&mut o, "notask", &nt);
        }
        if !ns.is_empty() {
            fl(&mut o, "noshot", &ns);
        }
        let shs = if self.shots.is_empty() {
            Vec::new()
        } else {
            self.tn = tn.clone();
            self.shots_copy(b"ask")?
        };
        for x in &shs {
            fl(&mut o, "shot", &x.0);
        }
        // (kept where a sandboxed GPT cannot write, before the question is there: only what is kept is ever run)
        if !crate::pend_ans::check_keep(self, &id, &ck, lines(&o).nth(2).unwrap_or(b"")) && !ck.is_empty() {
            return die("no-check", "這裡不能掛 --check（GPT 的沙箱裡，或 kit 的資料夾寫不進）：拿掉 --check 再掛，由你自己確認做好了沒".into());
        }
        let f = self.pd.join(p(&id));
        let tmp = self.pd.join(p(&bb!(id, ".tmp")));
        if crate::nf::write(&tmp, &o).is_err() || crate::nf::rename(&tmp, &f).is_err() {
            return die("no-write", bb!("寫不進 ", pb(&self.pd)));
        }
        if !auto.is_empty() {
            patrol::due_at(&self.sh, n10(&auto)); // (#633) answered with its --default when its time comes, not at the next patrol
        }
        if !tn.is_empty() && self.td.join(format!("{}.tsv", s(&tn))).metadata().is_ok_and(|m| m.len() > 0) {
            self.tn = tn.clone();
            self.tf = self.td.join(format!("{}.tsv", s(&tn)));
            // (#731) its --how kept on the card too (the question goes once answered): show --json's verified.how
            let hw: B = if as_bash() { B::new() } else { how.iter().map(|&c| if c == b'\t' || c == b'\n' || c == b'\r' { b' ' } else { c }).collect() };
            self.add(b"ask", &text, &id, None, &hw)?;
            for (b, e) in &shs {
                self.add(b"shot", b, e, None, b"")?;
            }
            if !why.is_empty() {
                self.notice(&bb!("題目 ", id, " 是別的頻道的格 ", self.htab, " 掛的，因為：", why), b"")?;
            }
        } else {
            self.tn = B::new();
        }
        if !fyi && new {
            let items = crate::pending::read_all(&self.pd);
            let tn = self.tn.clone();
            self.pend_notice(&items, &id, n10(&since), &tn, &text, &cards);
        }
        let (mut rpn, mut rpt) = (0, B::new());
        if !rpl.is_empty() {
            (rpn, rpt) = self.pend_replace(&rpl, &id)?;
        }
        let tail: B = if rpl.is_empty() { B::new() } else { bb!("；取代 ", rpl, "：收掉了，等它的 ", n(rpn), " 個行動改等 ", id, if rpt.is_empty() { B::new() } else { bb!("，已告訴 ", rpt) }) };
        self.say(bb!("記下了：", id, "（等到了跑 kit pending done ", id, "）", tail));
        // (#492 action 326) another question still waiting for jay that asks the same (12/20: #727 key-eodhd-401 and #647
        // money-eodhd-renew, one cause, two questions): said, not stopped
        if new && !fyi {
            for l in like_asks(&text, &id, &rpl, &items) {
                self.say(l);
            }
        }
        // (#492) a question that a decision on its card already settles: the tab that asked it sees them (not stopped)
        let ds = if self.tn.is_empty() { Vec::new() } else { self.card().last_decisions(3) };
        if !ds.is_empty() {
            self.say(bb!("卡 #", self.tn, " 定了的事（掛題前先對照，衝突就別掛）：", ds.iter().map(|d| format!("\n  {d}")).collect::<String>()));
        }
        Ok(())
    }

    /// the card this tab took (tab.tsv's task; a tab on another machine: KIT_TAB_TASK), one that is there; none: empty
    fn tab_card(&self) -> B {
        if self.htab.is_empty() {
            return B::new();
        }
        let t = if far_tab(&self.htab) { env("KIT_TAB_TASK") } else { self.sh.tab_get(&self.htab, b"task") };
        if !digits(&t) || !self.td.join(format!("{}.tsv", s(&t))).metadata().is_ok_and(|m| m.len() > 0) {
            return B::new();
        }
        t
    }

    /// pend_replace OLD NEW : OLD taken back for NEW, the actions waiting ask:OLD wait ask:NEW (a notice each), the tab that asked OLD
    /// told: (how many moved, that tab when told)
    fn pend_replace(&mut self, o: &[u8], nw: &[u8]) -> R<(usize, B)> {
        let items = crate::pending::read_all(&self.pd);
        let Some(x) = items.iter().find(|x| x.id == o) else { return Ok((0, B::new())) };
        let (ot, ow) = (x.tab.clone(), x.what.clone());
        if crate::nf::remove_file(self.pd.join(p(o))).is_err() {
            return Ok((0, B::new()));
        }
        let mut k = 0;
        let files = crate::Kit { conf: self.sh.conf.clone(), now: 0.0 }.task_files();
        for (cn, d) in &files {
            for j in Card::from_bytes(cn, d).waiting(b"ask", o) {
                self.tn = cn.clone();
                self.tf = self.td.join(format!("{}.tsv", s(cn)));
                self.wkind = b"ask".to_vec();
                self.wkey = nw.to_vec();
                self.weta = None;
                self.wnext = false;
                self.task_wait(j as i64)?;
                self.notice(&bb!("行動 #", n(j), " 等的題 ", o, " 換成 ", nw, "，改等 ask:", nw), b"")?;
                k += 1;
            }
        }
        self.event(&[b"ask", o, b"replaced", b"--note", &bb!("換成 ", nw)], &[("KIT_EVENT_PROG", b"1"), ("JSON_OUT", b"")]);
        let who: B = self.who_me();
        if !ot.is_empty() && !cell_same(&ot, &self.htab) && self.sh.hc_path().is_some() && {
            let (m, key) = (bb!("[題目換了] 你掛的 ", o, "（", ow, "）被 ", who, " 換成 ", nw, "，舊的收掉了；等它的行動改等 ", nw), bb!("pend:replaced:", o));
            crate::later::add(self.sh, &ot, &m, &key) || self.sh.tell_tier("digest", &ot, &m, Some(&key), None)
        } {
            return Ok((k, ot));
        }
        Ok((k, B::new()))
    }

    fn pending_notify(&mut self, a: &[B]) -> R<()> {
        let use_ = || die::<()>("usage", "用法：kit pending notify <名字> [--json]".into());
        let mut id: Option<&B> = None;
        for x in a.iter().filter(|x| x.as_slice() != b"--json") {
            if id.is_some() {
                return use_();
            }
            id = Some(x);
        }
        let id = id.cloned().unwrap_or_default();
        if id.is_empty() || id[0] == b'.' || !id.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) {
            return use_();
        }
        let items = crate::pending::read_all(&self.pd);
        let Some(p) = items.iter().find(|p| p.id == id) else { return die("not_found", bb!("沒有 ", id, " 這一項（打 kit pending 看有哪些）")) };
        let sent = self.sh.hc_path().is_some();
        self.here_tab()?;
        let cards = crate::pending::cards_index(&crate::Kit { conf: self.sh.conf.clone(), now: 0.0 }.task_files());
        let tk = crate::pending::task_of(p, &cards).unwrap_or_default();
        self.pend_notice(&items, &id, self.sh.now(), &tk, &p.what, &cards);
        if self.json {
            self.out_json(bb!("{\"id\": ", json_s(&id), ", \"notified\": ", if sent { "true" } else { "false" }, "}"));
        } else if sent {
            self.say(bb!("再提醒一次了：", id));
        } else {
            self.say(bb!("這台沒有 hc，提醒送不出去：", id));
        }
        Ok(())
    }

    /// pend_notice ID SINCE CARD TEXT : (#256) the notice in Herdr the phone and Herdr say 要你做 from: on this core, the cards'
    /// machine's (office.conf tasks=) and the asking tab's (an add forwarded here); 2 or more asked in the last 10 minutes: 有 N 件要你做
    fn pend_notice(&self, items: &[crate::pending::Item], id: &[u8], since: i64, tk: &[u8], text: &[u8], cards: &crate::pending::Cards) {
        if self.sh.hc_path().is_none() {
            return;
        }
        let now = self.sh.now();
        let nn = items.iter().filter(|p| !p.fyi && n10(if p.at.is_empty() { b"0" } else { &p.at }) >= now - 600 && digits(if p.at.is_empty() { b"0" } else { &p.at })).count();
        let title: B = if nn >= 2 { format!("有 {nn} 件要你做").into_bytes() } else { "有一件要你做".into() };
        let j = bb!(
            "{\"id\": ", json_s(&bb!(id, "@", n(since), "000")), ", \"title\": ", json_s(&title), ", \"body\": ", json_s(&ucut(&bb!(crate::pending::prefix(tk, cards), text), 80)),
            ", \"task\": ", if tk.is_empty() { b"null".to_vec() } else { tk.to_vec() }, ", \"ask\": ", json_s(id), "}"
        );
        let far = far_tab(&self.htab).then(|| self.htab[..self.htab.iter().position(|&c| c == b'/').unwrap()].to_vec());
        self.notice_set("notice.kit-ask", &j, far);
    }

    /// hc doc set NAME - (a notice.* document: the phone and Herdr show it) with J: on this core, the cards' machines' (office.conf
    /// tasks=) and MORE's
    pub(crate) fn notice_set(&self, name: &str, j: &[u8], more: Option<B>) {
        let me = self.sh.office_get("machine");
        let mut ms: Vec<B> = vec![B::new()];
        ms.extend(self.sh.office_get("tasks").split(|c| matches!(c, b' ' | b'\t' | b'\n')).filter(|w| !w.is_empty()).map(|w| w.to_vec()));
        ms.extend(more);
        let mut seen: Vec<B> = Vec::new();
        for m in ms {
            if !m.is_empty() && (seen.contains(&m) || m == me) {
                continue;
            }
            seen.push(m.clone());
            let Some(h) = self.sh.hc_path() else { return };
            let mut c = Command::new(h);
            c.args(["doc", "set", name, "-"]);
            if !m.is_empty() {
                c.arg("--on").arg(p(&m));
            }
            if let Ok(mut ch) = c.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                use std::io::Write as _;
                if let Some(mut i) = ch.stdin.take() {
                    let _ = i.write_all(j);
                }
                let _ = ch.wait();
            }
        }
    }

    pub(crate) fn new(sh: &'a Sh, quiet: bool, silent: bool) -> Run<'a> {
        let td = sh.conf.join("notes/tasks");
        let pd = sh.conf.join("notes/pending");
        Run {
            sh,
            td,
            pd,
            json: false,
            quiet,
            silent,
            told: false,
            htab: B::new(),
            hagent: B::new(),
            tn: B::new(),
            tf: PathBuf::new(),
            tt: 0,
            p1: B::new(),
            p2: B::new(),
            p3: B::new(),
            np: 0,
            w1: B::new(),
            dd: false,
            pg: Vec::new(),
            shots: Vec::new(),
            pweak: false,
            shb: Vec::new(),
            to: B::new(),
            kind: b"reply".to_vec(),
            ans: B::new(),
            rvsaid: None,
            said_to: Vec::new(),
            rec: B::new(),
            unv: Vec::new(),
            mine: false,
            open: false,
            aft: Vec::new(),
            wt: B::new(),
            eta: B::new(),
            ntx: B::new(),
            evy: B::new(),
            fresh: false,
            pf: B::new(),
            wy: B::new(),
            ch: B::new(),
            fm: B::new(),
            lvl: B::new(),
            brief: Vec::new(),
            once: B::new(),
            via: B::new(),
            w2: B::new(),
            flags: Vec::new(),
            split: B::new(),
            rvf: B::new(),
            rvp: B::new(),
            wkind: B::new(),
            wkey: B::new(),
            weta: None,
            wnext: false,
            wfar: 0,
            wsay: B::new(),
            wtab: B::new(),
            wok: false,
            wlater: false,
            wheld: B::new(),
            nohold: false,
            tier: "",
            so: ShaOpt::default(),
            sact: None,
            part: B::new(),
            shin: None,
            shn: 0,
            pgin: Vec::new(),
            ton: env("TASK_ON"),
            tfo: B::new(),
            dec: false,
            rpl: B::new(),
            hlt: B::new(),
            cmo: B::new(),
            cac: B::new(),
            nact: 0,
            fcells: B::new(),
        }
    }

    // ---------- out ----------
    pub(crate) fn say(&self, m: B) {
        if !self.quiet {
            put(self.json, &bb!(m, "\n"));
        }
    }
    pub(crate) fn warn(&self, m: B) {
        if !self.silent {
            put(true, &bb!("kit: ", m, "\n"));
        }
    }
    pub(crate) fn out_json(&self, m: B) {
        if !self.silent {
            put(false, &bb!(m, "\n"));
        }
    }

    // ---------- the card ----------
    fn card(&self) -> Card {
        Card::from_bytes(&self.tn, &self.data())
    }
    fn data(&self) -> B {
        self.sh.moved(crate::nf::read(&self.tf).unwrap_or_default())
    }
    /// task_cards tabs : the channel, (tab, agent) of each that has it
    pub(crate) fn tabs(&self) -> (B, Vec<(B, B)>) {
        self.card().tabs().unwrap_or_default()
    }
    fn chan(&self) -> B {
        self.tabs().0
    }
    /// (#385) agent_tab for an action on this card: a role on the approvers' list for more than one tab goes to the one that
    /// may approve this card's channel (the card read only then)
    pub(crate) fn atab(&self, a: &[u8]) -> Option<B> {
        if self.sh.many_tabs(a) {
            self.sh.agent_tab_in(a, &self.chan())
        } else {
            self.sh.agent_tab(a)
        }
    }
    /// (#492 action 139 ③, jay 12/12: an urgent card gets the office's resources first) this card just set 緊急: each cell with an
    /// action not done on another open card told to let it go first where they take the same things (a machine, home-ci, a
    /// reviewer, a file) and to say on this card what it stopped; who was told, on the card
    fn urgent_tell(&mut self) -> R<()> {
        let k = crate::Kit::from_env();
        let c = crate::card::Ctx::new(k.now);
        let mut ppl: Vec<(B, B)> = Vec::new();
        for (nm, d) in k.task_files() {
            if nm == self.tn {
                continue;
            }
            for (_, at, _, _) in Card::from_bytes(&nm, &d).open_acts(&c) {
                if !(at.0.is_empty() && at.1.is_empty()) && !ppl.contains(&at) {
                    ppl.push(at);
                }
            }
        }
        let me = self.card();
        // (review 2355cc9a) a private card's title stays on the card
        let (ch, ti) = (self.chan(), if me.private() { B::new() } else { bb!("（", me.title_done().0, "）") });
        let msg = bb!(self.tag(&ch), " #", self.tn, " 標成緊急", ti, "：你手上的事跟它搶同一批資源的（同一台機器、home-ci 編譯機、CI、審查者、同一個檔）先停或延後，它的 CI、審查、安裝先；停了什麼寫在 #", self.tn, "（kit task say ", self.tn, " \"停了：…，#", self.tn, " 收卡後開回\"）。不搶的照做");
        let (mut told, mut miss): (Vec<B>, Vec<B>) = (Vec::new(), Vec::new());
        for (ag, t) in ppl {
            let mut tab = self.sh.now_tab(&t);
            if tab.is_empty() && !ag.is_empty() {
                tab = self.atab(&ag).unwrap_or_default();
            }
            let who = if ag.is_empty() { t.clone() } else { ag.clone() };
            // not the one setting it, not root's cell (#385: root's gets root's work only)
            if (!tab.is_empty() && tab == self.htab) || self.sh.root_cell(if tab.is_empty() { &who } else { &tab }) {
                continue;
            }
            if tab.is_empty() {
                if !miss.contains(&who) {
                    miss.push(who);
                }
            } else if !told.contains(&tab) {
                if self.hc_here() && self.sh.tell_tier(self.tier, &tab, &msg, Some(&bb!("task:", self.tn, ":urgent")), Some("21600")) {
                    told.push(tab);
                } else {
                    miss.push(who);
                }
            }
        }
        let list = if told.is_empty() { B::new() } else { bb!("（", told.join("、".as_bytes()), "）") };
        let mut nt = bb!("標成緊急：告訴了 ", n(told.len() as i64), " 格先讓", list, "；各格停了什麼寫在這張卡");
        if !miss.is_empty() {
            nt = bb!(nt, "；沒送到：", miss.join("、".as_bytes()));
        }
        self.say(bb!("  ", nt));
        self.notice(&nt, b"")
    }
    /// [#ch #N] or [#N]
    fn tag(&self, ch: &[u8]) -> B {
        if ch.is_empty() {
            bb!("[#", self.tn, "]")
        } else {
            bb!("[#", ch, " #", self.tn, "]")
        }
    }
    /// action K's text X in a wake: its first 20 characters, then where the whole of it is (#377: the tab has read it before)
    fn brief(&self, x: &[u8], k: &[u8]) -> B {
        let c = s(x);
        match c.char_indices().nth(20) {
            Some((i, _)) if c.chars().count() > 40 => bb!(&c.as_bytes()[..i], "…（kit task show ", self.tn, " --act ", k, "）"),
            _ => x.to_vec(),
        }
    }
    /// the text of action K
    /// action K's words, as --text last made them
    fn act_text(&self, k: i64) -> B {
        let d = self.data();
        let (mut c, mut t) = (0, B::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"act" {
                c += 1;
                if c == k {
                    t = f[4].to_vec();
                }
            } else if ok && f[1] == b"retext" && c >= k && k0(fd(&f, 5)) == Some(k) {
                t = f[4].to_vec();
            }
        }
        t
    }
    /// (#492) add an action, its number: where this very line is on the card. Another cell may write one between a count and
    /// this (no lock, a line is one append), and the number counted before was then that one's
    fn add_act(&mut self, text: &[u8], extra: &[u8]) -> R<i64> {
        self.add(b"act", text, extra, None, b"")?;
        let me = bb!(n(self.tt), "\tact\t", self.hagent, "\t", self.htab, "\t", text, "\t", extra);
        let (mut c, mut k) = (0, 0);
        for l in lines(&self.data()) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"act" {
                c += 1;
                if l == me.as_slice() {
                    k = c;
                }
            }
        }
        Ok(if k > 0 { k } else { c })
    }
    fn count_acts(&self) -> i64 {
        lines(&self.data()).filter(|l| {
            let (f, ok) = fields(l);
            ok && f[1] == b"act"
        }).count() as i64
    }
    /// how many actions are not done
    fn open_count(&self) -> usize {
        let d = self.data();
        let mut o: std::collections::BTreeSet<i64> = Default::default();
        let mut k = 0;
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"act" {
                k += 1;
                o.insert(k);
            } else if f[1] == b"actdone" {
                if let Some(j) = k0(fd(&f, 5)) {
                    o.remove(&j);
                }
            }
        }
        o.len()
    }
    fn act_done(&self, k: i64) -> bool {
        lines(&self.data()).any(|l| {
            let (f, ok) = fields(l);
            ok && f[1] == b"actdone" && k0(fd(&f, 5)) == Some(k)
        })
    }
    /// (#693) a sha X (an action's words) names whose newest review said by the cell now speaking is 要改: 「審 K」 is done all the
    /// same, and the action waiting for it read that as passed
    fn said_no(&self, x: &[u8]) -> Option<B> {
        let ev = crate::nf::read(self.td.join("events.tsv")).unwrap_or_default();
        let mut o = None;
        for l in lines(&ev) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let k = fd(&f, 2);
            if fd(&f, 1) == b"review" && k.len() >= 40 && !self.htab.is_empty() && fd(&f, 6) == self.htab.as_slice() && hexes(x).any(|w| k.starts_with(&w.to_ascii_lowercase())) {
                o = (fd(&f, 3) == b"fail").then(|| k.to_vec());
            }
        }
        o
    }
    /// task_open : (k, owner, what it waits for, text) of each action not done
    fn task_open(&self) -> Vec<(i64, B, B, B)> {
        self.acts_of(&mut Vec::new())
    }
    /// task_open's, and in DONE (k, owner, who marked it done: its tab, else its name, text) of each done, a dropped one not
    fn acts_of(&self, done: &mut Vec<(i64, B, B, B)>) -> Vec<(i64, B, B, B)> {
        let d = self.data();
        let (mut o, mut w, mut tx) = (std::collections::HashMap::<i64, B>::new(), std::collections::HashMap::<i64, B>::new(), Vec::<B>::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            let e = fd(&f, 5);
            let j = k0(pbar(e, 1));
            match f[1] {
                b"act" => {
                    tx.push(f[4].to_vec());
                    let x = after_bar(e);
                    o.insert(tx.len() as i64, if !x.is_empty() { x.to_vec() } else if !f[2].is_empty() { f[2].to_vec() } else { f[3].to_vec() });
                }
                b"give" => {
                    // (given on after it was done, a second apart: still done, as act_done and card.rs read it)
                    if let Some(x) = j.and_then(|j| o.get_mut(&j)) {
                        *x = pbar(e, 2).to_vec();
                    }
                }
                b"wait" => {
                    if let Some(j) = j {
                        w.insert(j, f[4].to_vec());
                    }
                }
                b"met" => {
                    if let Some(j) = j {
                        w.remove(&j);
                    }
                }
                b"actdone" => {
                    if let Some(j) = j {
                        if let Some(x) = o.remove(&j).filter(|_| !fd(&f, 6).starts_with("不做：".as_bytes())) {
                            done.push((j, x, if f[3].is_empty() { f[2] } else { f[3] }.to_vec(), tx[j as usize - 1].clone()));
                        }
                        w.remove(&j);
                    }
                }
                _ => {}
            }
        }
        (1..=tx.len() as i64).filter(|i| o.contains_key(i)).map(|i| (i, o[&i].clone(), w.get(&i).cloned().unwrap_or_default(), tx[i as usize - 1].clone())).collect()
    }

    /// task_add KIND TEXT EXTRA [AGENT TAB [PROOF]] : one line at the end of the card; TT its time
    pub(crate) fn add(&mut self, kind: &[u8], text: &[u8], extra: &[u8], who: Option<(&[u8], &[u8])>, proof: &[u8]) -> R<()> {
        self.add_at(None, kind, text, extra, who, proof)
    }
    fn add_at(&mut self, at: Option<i64>, kind: &[u8], text: &[u8], extra: &[u8], who: Option<(&[u8], &[u8])>, proof: &[u8]) -> R<()> {
        use std::io::Write as _;
        let tt_at = env("TT_AT");
        self.tt = match at {
            Some(t) => t,
            None if !tt_at.is_empty() => s(&tt_at).parse().unwrap_or(0),
            None => self.sh.now(),
        };
        let (a, b) = who.unwrap_or((&self.hagent, &self.htab));
        let mut l = bb!(n(self.tt), "\t", kind, "\t", a, "\t", b, "\t", text, "\t", extra);
        if !proof.is_empty() {
            l.extend_from_slice(&bb!("\t", proof));
        }
        l.push(b'\n');
        let ok = crate::nf::OpenOptions::new().append(true).create(true).open(&self.tf).and_then(|mut f| f.write_all(&l)).is_ok();
        if !ok {
            return die("no-write", bb!("寫不進 ", pb(&self.tf)));
        }
        Ok(())
    }
    pub(crate) fn notice(&mut self, text: &[u8], extra: &[u8]) -> R<()> {
        self.add(b"notice", text, extra, None, b"")
    }

    // ---------- checks of what was typed ----------
    /// task_n N : TN TF of that task
    fn task_n(&mut self, v: &[u8]) -> R<()> {
        if !digits(v) {
            return die("usage", bb!("任務編號只能是數字：", v));
        }
        if v.len() > 9 {
            return die("not_found", bb!("沒有任務 #", v, "（打 kit task list 看有哪些）"));
        }
        self.tn = n(n10(v));
        self.tf = self.td.join(format!("{}.tsv", s(&self.tn)));
        if !self.tf.metadata().is_ok_and(|m| m.len() > 0) {
            return die("not_found", bb!("沒有任務 #", self.tn, "（打 kit task list 看有哪些）"));
        }
        Ok(())
    }
    /// task_text TEXT MAX [cut] : (TX, TCUT)
    fn task_text(&self, t: &[u8], m: usize, cut: bool) -> R<(B, B)> {
        let x: B = t.iter().map(|&c| if matches!(c, b'\t' | b'\r' | b'\n') { b' ' } else { c }).collect();
        let st = x.iter().position(|&c| c != b' ').unwrap_or(x.len());
        let en = x.iter().rposition(|&c| c != b' ').map_or(st, |e| e + 1);
        let tx = x[st..en.max(st)].to_vec();
        if tx.is_empty() {
            return usage();
        }
        if tx.len() <= m {
            return Ok((tx, B::new()));
        }
        if !cut {
            return die("too-long", bb!("太長（最多 ", n(m), " bytes）"));
        }
        Ok((bb!(office_cut(&tx, m - 21), "…（全文另存）"), office_cut(&tx, 20000)))
    }
    /// task_who : an agent's name, or a tab on another machine
    fn task_who(x: &[u8]) -> bool {
        valid_name(x) || far_tab(x)
    }
    /// task_reach NAME : a bare tab id hc here does not know: Err(the hint)
    fn task_reach(&self, x: &[u8]) -> Result<(), B> {
        if let Some(sl) = x.iter().position(|&c| c == b'/') {
            // <machine>/<tab id>: refused only when that machine has no such tab and here or another connected one has it (#152 action 63)
            let (m, t) = (&x[..sl], &x[sl + 1..]);
            // (#492 12/20: #684 act 165 to "t10v/t2j", two cells written as one, never woken) a cell's id where the machine goes
            let cell = |y: &[u8]| y.first() == Some(&b't') && y.get(1).is_some_and(u8::is_ascii_digit) && y.iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase());
            if cell(m) && self.sh.hc_path().is_some() && !self.machines().iter().any(|(mm, _)| mm == m) {
                return Err(bb!("：", m, " 是格不是機器；一項派一格，要兩格就各開一項"));
            }
            if !(far_tab(x) && t.first() == Some(&b't') && t.get(1).is_some_and(u8::is_ascii_digit) && t.iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())) {
                return Ok(());
            }
            if self.sh.hc_path().is_none() || self.sh.hc_code(&[b"get", x, b"--json"]) != 3 {
                return Ok(());
            }
            if self.sh.hc(&[b"get", t, b"--json"]).0 {
                return Err(bb!("，是不是 ", t, "？"));
            }
            for (mm, st) in self.machines() {
                if st == b"\"connected\"" && !mm.is_empty() && mm.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && mm != m && self.sh.hc(&[b"get", &bb!(mm, "/", t), b"--json"]).0 {
                    return Err(bb!("，是不是 ", mm, "/", t, "？"));
                }
            }
            return Ok(());
        }
        if x.contains(&b'/') || x.first() != Some(&b't') || x.len() == 1 || !x[1].is_ascii_digit() {
            return Ok(());
        }
        if self.sh.hc_path().is_none() || self.sh.agent_tab(x).is_some() || self.sh.hc(&[b"get", x, b"--json"]).0 {
            return Ok(());
        }
        for (m, st) in &self.machines() {
            if st == b"\"connected\"" && !m.is_empty() && m.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && self.sh.hc(&[b"get", &bb!(m, "/", x), b"--json"]).0 {
                return Err(bb!("，是不是 ", m, "/", x, "？"));
            }
        }
        Err(B::new())
    }
    /// hc machine ls --json: (name, raw state) of each, in its order
    pub(crate) fn machines(&self) -> Vec<(B, B)> {
        let (_, o, _) = self.sh.hc(&[b"machine", b"ls", b"--json"]);
        let mut nm: std::collections::BTreeMap<i64, (B, B)> = Default::default();
        for (p, v) in leaves(&o) {
            if p.len() == 3 && p[0] == b"machines" {
                let i = n10(&p[1]);
                if p[2] == b"name" {
                    nm.entry(i).or_default().0 = v.iter().copied().filter(|&c| c != b'"').collect();
                } else if p[2] == b"state" {
                    nm.entry(i).or_default().1 = v;
                }
            }
        }
        nm.into_values().collect()
    }
    /// (#492 action 30) a cell giving itself an action on a card of a channel it is not in (qt-app's t1d6 taking #nook's qt-auth on
    /// #311, 12/15: jay asked why Nook was in its words): said, not refused; the boss, a channel without a member list, and a cell
    /// someone else already gave work on that card are not. No role or channel is exempt by name (jay: a list is hard-coded, and
    /// each channel has its own reviewer)
    fn other_chan_warn(&self, to: &[u8]) {
        let me = &self.htab;
        let mine = |x: &[u8]| !x.is_empty() && !me.is_empty() && (x == me.as_slice() || x.ends_with(&bb!("/", me)) || me.ends_with(&bb!("/", x)));
        if !(mine(to) || (!self.hagent.is_empty() && to == self.hagent.as_slice())) || self.hagent == self.sh.boss().0 {
            return;
        }
        let ch = self.chan();
        let cc = self.chan_conf();
        let inn = |ags: &[u8]| ags.split(|&c| c == b',').any(|x| mine(x.trim_ascii()));
        let isme = |x: &[u8]| mine(x) || (!self.hagent.is_empty() && x == self.hagent.as_slice());
        // no list of who may; (#1046, #1061) another product's cell: me_far's, each time
        if self.asked_in() {
            return;
        }
        let Some((_, _, ags)) = cc.into_iter().find(|c| c.0 == ch) else { return };
        if ags.is_empty() || inn(&ags) {
            return;
        }
        // (#575) the parent's lead takes a sub-channel's messages: not told it is out of place there (the parent's other members are)
        let k = crate::Kit { conf: self.sh.conf.clone(), now: 0.0 };
        if let Some(p) = crate::office::chan_parents(&k).get(&ch) {
            if crate::office::chan_conf(&k).get(p).is_some_and(|v| isme(v[2].split(|&c| c == b',').next().unwrap_or(b""))) {
                return;
            }
        }
        self.warn(bb!("提醒：任務 #", self.tn, " 是 #", ch, " 的事，你不在 #", ch, "（成員 ", ags, "），該由那個頻道的格做；真的要你接，先在卡上講定（kit task say ", self.tn, "），還是記下了"));
    }
    /// (#1046) TO (a tab, or a role's name) works for another product than this card's: (its channel, this card's members). It is in
    /// a channel with repos of its own (channel.X.repos), not in this card's channel, nor its parent or a sub-channel. None for
    /// those any channel asks in: who may approve or holds root (the approvers' list), a cell of a channel with no repos
    /// (security, infra), one of no channel; and for a card whose channel lists no members
    pub(crate) fn other_product(&self, to: &[u8]) -> Option<(B, B)> {
        if to.is_empty() || self.sh.approver_any(to) || self.sh.root_cell(to) {
            return None;
        }
        let tab = self.sh.addr_here(&self.atab(to).unwrap_or_else(|| to.to_vec()));
        if self.sh.approver_any(&tab) || self.sh.root_cell(&tab) {
            return None;
        }
        let inn = |ags: &[u8]| ags.split(|&c| c == b',').map(|x| x.trim_ascii()).any(|x| !x.is_empty() && (x == to || self.sh.addr_here(x) == tab));
        let (ch, cc) = (self.chan(), self.chan_conf());
        let ags = cc.iter().find(|c| c.0 == ch).map(|c| c.2.clone()).filter(|a| !a.trim_ascii().is_empty())?;
        let up = crate::office::chan_parents(&crate::Kit { conf: self.sh.conf.clone(), now: 0.0 });
        let near = |x: &B| *x == ch || up.get(&ch) == Some(x) || up.get(x) == Some(&ch);
        if cc.iter().any(|c| near(&c.0) && inn(&c.2)) {
            return None;
        }
        cc.into_iter().find(|c| !c.1.trim_ascii().is_empty() && inn(&c.2)).map(|c| (c.0, ags))
    }
    /// (#1046, jay 12/24: one product's phone screen went to another product's cell, and no one said so) a cell giving another product's
    /// cell work on this card says why (--why), or it is refused; what the one given it is told, after the action's words. A
    /// script or the owner (no cell of its own): given, and told. A review asked for: neither. (#1061) a cell giving itself one: the
    /// same (me_far)
    fn far_or_die(&self, to: &[u8], tx: &[u8]) -> R<B> {
        if self.mine_to(to) {
            return self.me_far("還沒記");
        }
        if as_bash() || to.is_empty() {
            return Ok(B::new());
        }
        let topic = self.topic_or_die(to, tx)?;
        if !topic.is_empty() || review_ask(tx) {
            return Ok(topic);
        }
        let Some((of, ags)) = self.other_product(to) else { return Ok(B::new()) };
        let ch = self.chan();
        if blank(&self.wy) && !self.htab.is_empty() {
            return die("usage", bb!(to, " 是 #", of, " 的格，不在 #", ch, "：這件是 #", ch, " 的事，先給它的格（", ags, "）。真的要 ", to, " 做，加 --why \"為什麼找它\"；還沒記"));
        }
        let why = if blank(&self.wy) { B::new() } else { bb!("；找你是因為：", self.wy) };
        Ok(bb!("（你不在 #", ch, "，它的格是 ", ags, why, "。覺得不該你做就在卡上說、退回去）"))
    }
    /// (#1151, jay 12/25: one book's corrections went to the editors of other books, for "someone who has not read it") the words of
    /// an action name what another role answers for (<conf>/topics.tsv, WORD<tab>ROLE a line): refused with whose it is, unless --why.
    /// Only for TO a role that has words of its own there (another role: asked for something else than the book), and not when one of
    /// the words is TO's
    fn topic_or_die(&self, to: &[u8], tx: &[u8]) -> R<B> {
        let d = crate::nf::read(self.sh.conf.join("topics.tsv")).unwrap_or_default();
        if d.is_empty() {
            return Ok(B::new());
        }
        let hit: Vec<(&[u8], &[u8])> = lines(&d)
            .filter_map(|l| {
                let l = l.strip_suffix(b"\r").unwrap_or(l);
                let i = l.iter().position(|&c| c == b'\t')?;
                (i > 0 && i + 1 < l.len()).then_some((&l[..i], &l[i + 1..]))
            })
            .collect();
        let mut roles: Vec<&[u8]> = hit.iter().map(|r| r.1).collect();
        roles.sort_unstable();
        roles.dedup();
        let hit: Vec<_> = hit.into_iter().filter(|r| tx.windows(r.0.len()).any(|w| w == r.0)).collect();
        let Some(&(w, of)) = hit.first() else { return Ok(B::new()) };
        let at = self.sh.addr_here(&self.atab(to).unwrap_or_else(|| to.to_vec()));
        let Some(role) = roles.into_iter().find(|r| to == *r || self.atab(r).is_some_and(|t| self.sh.addr_here(&t) == at)) else { return Ok(B::new()) };
        if hit.iter().any(|r| r.1 == role) || (blank(&self.wy) && self.htab.is_empty()) {
            return Ok(B::new()); // (a script gives what its own list says)
        }
        if blank(&self.wy) {
            return die("usage", bb!("「", w, "」是 ", of, " 管的，不是 ", to, "（", role, "）：改派 --agent ", of, "。要沒看過的人看，由那一格自己開沒看過的子代理，不用換格。真的要 ", to, " 做，加 --why \"為什麼找它\"；還沒記"));
        }
        Ok(bb!("（「", w, "」是 ", of, " 管的；找你是因為：", self.wy, "。覺得不該你做就在卡上說、退回去）"))
    }
    /// (#1061: a cell of one product gave itself two actions on another's cards, only reminded) this cell on a card of another
    /// product: refused with whose card it is (NOT: what was not done), unless --why; what far_note keeps then, else empty. Not
    /// the boss, nor who has no cell (the owner, a script)
    fn me_far(&self, not: &str) -> R<B> {
        if as_bash() || self.htab.is_empty() || self.hagent == self.sh.boss().0 {
            return Ok(B::new());
        }
        let Some((of, ags)) = self.other_product(&self.htab) else { return Ok(B::new()) };
        // (a channel may list it by its role's name)
        if ags.split(|&c| c == b',').any(|x| !self.hagent.is_empty() && x.trim_ascii() == self.hagent.as_slice()) {
            return Ok(B::new());
        }
        let ch = self.chan();
        if blank(&self.wy) {
            return die("usage", bb!("你是 #", of, " 的格，不在 #", ch, "：#", self.tn, " 是 #", ch, " 的事，交給它的格（", ags, "）。真的要你來，加 --why \"為什麼是你\"；", not));
        }
        Ok(ags)
    }
    /// someone else gave this cell an action on this card: it was asked in (how infra and security come to a card)
    fn asked_in(&self) -> bool {
        let me = &self.htab;
        let isme = |x: &[u8]| !x.is_empty() && self.management_match(x, &self.hagent, me).unwrap_or_else(|| {
            !me.is_empty() && (x == me.as_slice() || x.ends_with(&bb!("/", me)) || me.ends_with(&bb!("/", x))) || x == self.hagent.as_slice()
        });
        lines(&self.data()).any(|l| {
            let (f, ok) = fields(l);
            let e = fd(&f, 5);
            ok && match f[1] {
                b"act" => isme(after_bar(e)),
                b"give" => e.iter().position(|&c| c == b'|').is_some_and(|p| isme(&e[p + 1..])),
                _ => false,
            } && !isme(f[2]) && !isme(f[3])
        })
    }
    /// this cell took the card, or was asked in
    fn at_card(&self) -> bool {
        self.takers().iter().any(|(a, t)| {
            let owner = if t.is_empty() { a } else { t };
            self.management_match(owner, &self.hagent, &self.htab).unwrap_or_else(|| if t.is_empty() { *a == self.hagent } else { cell_same(t, &self.htab) })
        }) || self.asked_in()
    }
    /// what far_or_die let through, kept on the card: whose cell it is and why
    fn far_note(&mut self, what: &[u8], to: &[u8], far: &[u8]) -> R<()> {
        if far.is_empty() {
            return Ok(());
        }
        let w = if blank(&self.wy) { "沒寫為什麼".as_bytes().to_vec() } else { bb!("因為：", self.wy) };
        // (#1151: topic_or_die's words begin with the word it goes by)
        self.notice(&bb!(what, if far.starts_with("（「".as_bytes()) { " 給了不是管這個的格 " } else { " 給了別的頻道的格 " }, to, "，", w), b"")
    }
    /// (#1046) a meeting's words name cells of another product: said to who concluded it (「手機由 t8」 on #1032)
    fn far_named(&self, tx: &[u8]) {
        let mut seen: Vec<B> = Vec::new();
        for w in tx.split(|c| !(c.is_ascii_alphanumeric() || matches!(c, b'/' | b'-' | b'_'))) {
            let t = last_part(w);
            if t.len() < 2 || t[0] != b't' || !t[1].is_ascii_digit() || seen.iter().any(|x| x == w) {
                continue;
            }
            seen.push(w.to_vec());
            if let Some((of, ags)) = self.other_product(w) {
                self.warn(bb!("提醒：結論裡的 ", w, " 是 #", of, " 的格，不在 #", self.chan(), "（成員 ", ags, "）：這個頻道的事先給它的格；真的要它做，派給它時加 --why"));
            }
        }
    }
    /// task_owner AGENT : an action given to the owner is refused (#152 action 63: never woken)
    fn owner_or_die(&self, x: &[u8]) -> R<()> {
        if x == b"jay" || x.ends_with(b"/jay") || x == "站長".as_bytes() {
            return die("usage", bb!("行動不能派給站長（", x, "）：要站長做的事掛成題目，kit pending add \"…\" --task ", self.tn));
        }
        Ok(())
    }
    fn reach_or_die(&self, x: &[u8], ask: bool) -> R<()> {
        if let Some(target) = self.sh.management_redirect(x) {
            return die("usage", bb!("指定的 ", x, " 會轉到 ", target, "，管理格尚未確認交接，未寫入。"));
        }
        match self.task_reach(x) {
            Ok(()) => Ok(()),
            Err(h) if ask => die("usage", bb!("叫不到 ask:", x, "：這台的 hc 沒有這一格", h, "（別台的格子寫 ask:機器/格子）")),
            Err(h) => die("usage", bb!("叫不到 ", x, "：這台的 hc 沒有這一格", h, "（別台的格子寫 機器/格子）")),
        }
    }
    /// boss_hop_or_die TO TEXT : the boss giving itself the checking or closing of a card another cell took is the
    /// detour jay said no to (12/14「不要多繞一手 除非找不到人」, #478: boss gave itself 照 verify 收卡 after t6q5's fix):
    /// refused, the taker does it
    fn boss_hop_or_die(&self, to: &[u8], tx: &[u8]) -> R<()> {
        let has = |h: &[u8], n: &str| h.windows(n.len()).any(|w| w == n.as_bytes());
        let mine = !self.htab.is_empty() && self.sh.addr_here(to) == self.htab; // another machine's cell of the same name: not mine
        if self.hagent != b"boss" || !(mine || to == b"boss") || !["驗", "收卡", "結案", "verify"].iter().any(|w| has(tx, w)) {
            return Ok(());
        }
        let other: Vec<B> = self.takers().into_iter().filter(|(a, t)| a != b"boss" && t != &self.htab).map(|(a, t)| if t.is_empty() { a } else { t }).collect(); // takers: (agent, tab)
        if other.is_empty() {
            return Ok(());
        }
        die("usage", bb!("任務 #", self.tn, " 已經有負責的格（", other.join("、".as_bytes()), "）：驗證和收卡由它自己做（站長 12/14：不要多繞一手），不用給自己加這項；它卡住了再找它"))
    }
    fn who_or_die(x: &[u8]) -> R<()> {
        if Self::task_who(x) {
            Ok(())
        } else {
            die("usage", bb!("agent 名稱只能有小寫英文字母、數字、-（別台的格子：機器/格子）：", x))
        }
    }
    /// task_shell NAME : its tab runs only a shell
    fn task_shell(&self, x: &[u8]) -> bool {
        if self.sh.hc_path().is_none() {
            return false;
        }
        let t = if x.contains(&b'/') || (x.first() == Some(&b't') && x.get(1).is_some_and(u8::is_ascii_digit)) {
            x.to_vec()
        } else {
            match self.atab(x) {
                Some(t) => t,
                None => return false,
            }
        };
        let (_, o, _) = self.sh.hc(&[b"get", &t, b"--json"]);
        crate::relaunch::shell(&crate::relaunch::front(&leaves(&o)))
    }
    /// (#385) a root cell gets only what needs root (a setup to install, a release file under ok/ or approved/), or what says
    /// 要 root and why: the rest went to it as a catch-all and its one context took every channel's (#205, #226)
    fn root_or_die(&self, to: &[u8], tx: &[u8]) -> R<()> {
        if as_bash() || !self.sh.root_cell(to) || ["setup", "ok/", "approved/", "要 root"].iter().any(|w| has(tx, w.as_bytes())) {
            return Ok(());
        }
        die("usage", bb!(to, " 是 root 格，只接要 root 的事（裝 setup、放 ok/、approved/ 的放行檔）：這件不用 root 就給頻道裡管它的格；真的要 root，文字裡寫「要 root：為什麼」"))
    }
    /// (#492 12/25: a cell with only the backend's two job tools, given two actions it could not even read, and asked 25 times in a
    /// day why they did not move) an action, not a repeating rule's (those are its job), to a cell whose agent sees no card and
    /// cannot mark one: refused, unless --why. Not a script's
    /// (#693 12/26: 77 of 1072 in a week, three cells of six asked named it first) nor one to a cell with no shell whose words send
    /// it to a PR's page or a file not kept on this card: it asks who gave it for the text, a day later at times
    fn blind_or_die(&self, to: &[u8], tx: &[u8]) -> R<()> {
        if as_bash() || self.nohold || to.is_empty() || self.htab.is_empty() || !blank(&self.wy) {
            return Ok(()); // (NOHOLD: a rule's round, opened by whichever cell's patrol: the rule was let in when it was made)
        }
        let Some(a) = self.one_of(to, &crate::agents::blind_agents()) else {
            let Some(what) = self.out_of_reach(tx) else { return Ok(()) };
            let Some(a) = self.one_of(to, &crate::agents::shell_less()) else { return Ok(()) };
            return die("usage", bb!(to, "（", a, "）沒有終端機，看不到「", what, "」（開不了 PR 頁，也讀不到各台的檔）：先把要它看的內容附到卡上：kit task say ", self.tn, " \"…\" --page <檔>（PR 就附差異檔，存成 .txt），行動寫附檔的檔名，它用 kit-task 的 file 讀得到；或改派給有終端機的格。它不用打開也做得了，加 --why \"為什麼\"；還沒記"));
        };
        die("usage", bb!(to, "（", a, "）只有後端給它的那幾個工具：看不到卡、不能回、也不能標做完。這件改派給做得到的格；真的要它（例如只看它的畫面），加 --why \"為什麼找它\"；還沒記"))
    }
    /// which of the agents L it is that TO (an agent, a cell) names
    fn one_of(&self, to: &[u8], l: &[B]) -> Option<B> {
        let at = self.sh.addr_here(&self.atab(to).unwrap_or_else(|| to.to_vec()));
        l.iter().find(|a| to == a.as_slice() || self.atab(a).is_some_and(|t| self.sh.addr_here(&t) == at)).cloned()
    }
    /// the first thing in an action's words that takes a shell to open: a PR's page (a link to one, 「看 PR」), a file by its whole
    /// path (~/…, /home/…, /Users/…, its name with an ending) not kept on this card under that name
    fn out_of_reach(&self, tx: &[u8]) -> Option<B> {
        let t = String::from_utf8_lossy(tx);
        let kept = self.td.join(format!("{}.pages", s(&self.tn)));
        t.split(|c: char| !(c.is_ascii_graphic() || c.is_alphanumeric()) || "（）「」『』〈〉《》，。；：、()<>\"'`,;".contains(c)).find_map(|w| {
            let (dir, name) = w.rsplit_once('/')?;
            let dir = dir.split_once(':').filter(|(m, d)| !m.contains('/') && !d.starts_with("//")).map_or(dir, |x| x.1); // (box:/home/…)
            let dot = |n: &str| n.rsplit_once('.').is_some_and(|(a, e)| !a.is_empty() && !e.is_empty() && e.len() <= 5 && e.bytes().all(|c| c.is_ascii_alphanumeric()));
            let file = (dir.starts_with('~') || dir.starts_with("/home/") || dir.starts_with("/Users/")) && dot(name) && !kept.join(name).is_file();
            (file || w.contains("://") && dir.ends_with("/pull")).then(|| w.as_bytes().to_vec())
        }).or_else(|| ["看 PR", "審 PR"].iter().find(|w| t.contains(**w)).map(|w| w.as_bytes().to_vec()))
    }
    fn shell_or_die(&self, x: &[u8]) -> R<()> {
        if self.task_shell(x) {
            return die("usage", bb!(x, " 那格沒有 agent 在跑（只有 shell），派了沒人做：改派別格，或先在那格開 agent"));
        }
        Ok(())
    }

    /// (#150 action 31 ②, t10v) say --pass|--fail K --record [MACHINE:]FILE: the review record an install reads (setup-install:
    /// ~/reviewer/*.txt), its first line 「給過 K」 (--fail: 「要改 K」), K whole and not more hex after it; then kept on the card as
    /// a --page. Not that line, or not read: nothing said. Another machine's: read there (hc file read), its path whole (/…, not ~).
    fn record_check(&mut self) -> R<()> {
        let v = self.rec.clone();
        let Some((k, ok)) = self.rvsaid.clone() else {
            return die("usage", "--record 要跟 --pass 或 --fail <完整 sha> 一起用：核紀錄第一行是不是那句".into());
        };
        let here = self.sh.office_get("machine");
        let (m, f) = (before_colon(&v), after_colon(&v));
        // (t1h e55cae3) a machine's name is 2 or more: c:… is a drive, not a machine called c
        let named = f.len() < v.len() && m.len() >= 2 && m.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-');
        let far = named && m != here.as_slice() && (mach_path(&v) || f.starts_with(b"~"));
        // (t10v a2803e5 ①②) another machine's: its path whole from its first colon; a ~ there is not this one's home
        if far && !(f.starts_with(b"/") || f.get(1) == Some(&b':') && f[0].is_ascii_alphabetic()) {
            return die("usage", bb!("審查紀錄 ", v, " 在別台：寫完整路徑（", m, ":/home/…/檔），~ 在那台不知道是誰的家；沒記"));
        }
        let (d, pg) = if far {
            let (o, out, _) = self.sh.hc(&[b"file", b"read", b"--on", m, f]);
            (o.then_some(out), v.clone())
        } else {
            let mut f = if named && m == here.as_slice() { f.to_vec() } else { v.clone() };
            if f.starts_with(b"~/") {
                f = bb!(env("HOME"), "/", &f[2..]);
            }
            (crate::nf::read(p(&f)).ok(), f)
        };
        let Some(d) = d.filter(|d| !d.is_empty()) else {
            return die("not_found", bb!("讀不到審查紀錄：", v, "（這台的檔，或 機器:/完整路徑）；沒記"));
        };
        let first = lines(&d).next().unwrap_or_default();
        let want = bb!(if ok { "給過 " } else { "要改 " }, k);
        // (t10v a2803e5 ③) what setup-install takes: 給過 K then a space, 「（」 or the line's end
        let rest = first.get(want.len()..).unwrap_or_default();
        if !(first.starts_with(&want) && (rest.is_empty() || rest.starts_with(b" ") || rest.starts_with("（".as_bytes()))) {
            let cut = String::from_utf8_lossy(first).chars().take(60).collect::<String>();
            return die("usage", bb!("審查紀錄 ", v, " 的第一行不是「", want, "」開頭（是：", cut, "）：紀錄寫好再說；沒記"));
        }
        self.page_arg(&pg)
    }
    /// page_arg FILE|URL
    fn page_arg(&mut self, v: &[u8]) -> R<()> {
        let mut pth = v.to_vec();
        if v.starts_with(b"http://") || v.starts_with(b"https://") {
            if v.iter().any(|&c| is_space(c)) {
                return die("usage", "--page 的網址不能有空白".into());
            }
            self.pg.push(v.to_vec());
            return Ok(());
        }
        if mach_path(&pth) {
            let m = before_colon(&pth).to_vec();
            if m.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
                if m == self.sh.office_get("machine") {
                    pth = after_colon(&pth).to_vec();
                } else {
                    if env("KIT_SHOT_IN") == b"1" && !env("KIT_TASKS_HERE").is_empty() {
                        // (#371) sent by task_far: its bytes on stdin, after its name and a tab
                        self.stdin_in()?;
                        let k = bb!(pth, "\t");
                        let l = self.shin.as_ref().map(|x| x.1.split(|&c| c == b'\n').find(|l| l.starts_with(&k)).map(|l| l[k.len()..].to_vec())).unwrap_or_default();
                        if let Some(x) = l.and_then(|l| meet::unb64(&l)) {
                            self.pgin.push((pth.clone(), x));
                        }
                    }
                    self.pg.push(pth);
                    return Ok(());
                }
            }
        }
        if !p(&pth).is_absolute() {
            pth = bb!(pwd(), "/", pth);
        }
        if !p(&pth).is_file() {
            return die("not_found", bb!("沒有這個檔：", v, "（--page 給說明頁或設計稿的檔案）"));
        }
        if pth.contains(&b'\t') || pth.contains(&b'\n') {
            return die("usage", "--page 的路徑不能有 tab 或換行".into());
        }
        self.pg.push(pth);
        if self.pg.len() > 4 {
            return die("usage", "--page 最多 4 個".into());
        }
        Ok(())
    }
    /// what task_far sent on stdin (KIT_SHOT_IN=1): a --shot's base64 a line each, then a --page's "<machine>:<path> TAB base64"
    fn stdin_in(&mut self) -> R<()> {
        if self.shin.is_none() {
            use std::io::Read;
            let Some(d) = crate::os::mktemp_d("kit-shot") else { return die("no-write", "寫不進暫存檔".into()) };
            let mut b = B::new();
            let _ = std::io::stdin().read_to_end(&mut b);
            self.shin = Some((d, b));
        }
        Ok(())
    }
    /// (#371) page_keep PAGE : a --page file kept on the cards' machine as <N>.pages/<its name> (the same name: its new version),
    /// the copy's path; a web one, another machine's not sent along, over PAGE_MAX, a name not kept, as_bash: none (said when too big)
    fn page_keep(&mut self, x: &[u8]) -> B {
        if as_bash() {
            return B::new();
        }
        let lp = last_part(x);
        let nm = if cfg!(windows) { lp.rsplit(|&c| c == b'\\').next().unwrap_or(lp) } else { lp };
        // (reviewer's note a on 19c4f53d) a copy stays on the card for anyone who can read it: only pages and pictures are
        // kept; anything else (an .env or a config picked by mistake) only its path
        let lo = nm.to_ascii_lowercase();
        if !PAGE_KINDS.iter().any(|k| lo.ends_with(k)) {
            if !x.starts_with(b"http://") && !x.starts_with(b"https://") {
                self.warn(bb!("--page 只在卡上存 html、md、txt、pdf、svg 和圖，這個只記路徑，別台讀不到（文字檔、裡面沒有金鑰：另存成 .txt 再附一次）：", x));
            }
            return B::new();
        }
        let b = if let Some((_, b)) = self.pgin.iter().find(|y| y.0 == x) {
            b.clone()
        } else if env("KIT_TASKS_HERE").is_empty() && !mach_path(x) && !x.starts_with(b"http://") && !x.starts_with(b"https://") {
            // (reviewer's note b) asked from another machine: only the bytes it sent; a path is that machine's, not one here
            let f = p(x);
            match f.metadata() {
                Ok(m) if m.is_file() && m.len() > PAGE_MAX => {
                    self.warn(bb!("--page 超過 2 MB，沒在卡上存一份，只記路徑：", x));
                    return B::new();
                }
                Ok(m) if m.is_file() => match crate::fence::give(self.sh, &f) {
                    Ok(b) => b,
                    Err(w) => {
                        self.warn(bb!("--page 沒存到卡上：", w));
                        return B::new();
                    }
                },
                _ => return B::new(),
            }
        } else {
            return B::new();
        };
        if b.is_empty() || nm.is_empty() || nm[0] == b'.' || nm.iter().any(|&c| c < 0x20 || c == b'\\' || c == b':') {
            return B::new();
        }
        let d = self.td.join(format!("{}.pages", s(&self.tn)));
        let (dst, tmp) = (d.join(p(nm)), d.join(format!(".page.{}", std::process::id())));
        // (a new name over the old: one who reads it never gets half of it)
        if crate::nf::create_dir_all(&d).is_err() || crate::nf::write(&tmp, &b).is_err() || crate::nf::rename(&tmp, &dst).is_err() {
            let _ = crate::nf::remove_file(&tmp);
            self.warn(bb!("--page 沒存到卡上（寫不進 ", pb(&d), "），只記路徑：", x));
            return B::new();
        }
        pb(&dst)
    }
    /// shot_arg FILE
    fn shot_arg(&mut self, v: &[u8]) -> R<()> {
        let mut pth = v.to_vec();
        if env("KIT_SHOT_IN") == b"1" && !env("KIT_TASKS_HERE").is_empty() {
            // sent by task_far: V is its name, its bytes the next base64 line on stdin
            let nw = || die::<()>("no-write", "寫不進暫存檔".into());
            self.stdin_in()?;
            self.shn += 1;
            let (d, b) = self.shin.as_ref().unwrap();
            let dn = d.join(self.shn.to_string());
            if crate::nf::create_dir_all(&dn).is_err() {
                return nw();
            }
            let f = dn.join(p(&shot_base(v)));
            let l = b.split(|&c| c == b'\n').nth(self.shn - 1).unwrap_or(b"");
            match meet::unb64(l) {
                Some(x) if crate::nf::write(&f, &x).is_ok() => {}
                _ => return die("usage", bb!("--shot 收到的圖壞了：", last_part(v))),
            }
            pth = pb(&f);
        }
        if !p(&pth).is_absolute() {
            pth = bb!(pwd(), "/", pth);
        }
        let f = p(&pth);
        if !f.is_file() || crate::nf::File::open(&f).is_err() {
            return die("not_found", bb!("沒有這個檔（或讀不了）：", v, "（--shot 給截圖檔）"));
        }
        if pth.contains(&b'\t') || pth.contains(&b'\n') {
            return die("usage", "--shot 的路徑不能有 tab 或換行".into());
        }
        let ext = match pth.iter().rposition(|&c| c == b'.') {
            Some(i) => pth[i + 1..].to_ascii_lowercase(),
            None => pth.to_ascii_lowercase(),
        };
        if !matches!(ext.as_slice(), b"png" | b"jpg" | b"jpeg" | b"webp" | b"gif") {
            return die("usage", bb!("--shot 只收 png、jpg、jpeg、webp、gif 圖檔：", v));
        }
        let head: B = {
            use std::io::Read;
            let mut b = vec![0u8; 12];
            let mut k = 0;
            if let Ok(mut fh) = crate::nf::File::open(&f) {
                while k < 12 {
                    match fh.read(&mut b[k..]) {
                        Ok(0) | Err(_) => break,
                        Ok(m) => k += m,
                    }
                }
            }
            b.truncate(k);
            b
        };
        let ok = head.starts_with(&[0x89, 0x50, 0x4e, 0x47]) || head.starts_with(&[0xff, 0xd8, 0xff]) || head.starts_with(&[0x47, 0x49, 0x46, 0x38]) || (head.len() == 12 && head.starts_with(b"RIFF") && head.ends_with(b"WEBP"));
        if !ok {
            return die("usage", bb!("--shot 不是圖檔（內容不是 png、jpg、webp、gif）：", v));
        }
        let sz = f.metadata().map(|m| m.len()).unwrap_or(0);
        if sz < 1 || sz > SHOT_MAX {
            return die("usage", bb!("--shot 的圖最多 5 MB：", v, "（", n(sz), " bytes）"));
        }
        let (base, mut b, mut i) = (shot_base(&pth), shot_base(&pth), 2);
        if self.shots.contains(&pth) {
            return die("usage", bb!("--shot 同一個檔名給了兩次：", base));
        }
        // (#693) another picture of that name (words in Chinese are all _ there): -2 before its ending
        while self.shb.contains(&b) {
            let e = base.iter().rposition(|&c| c == b'.').unwrap_or(base.len());
            b = bb!(&base[..e], "-", n(i), &base[e..]);
            i += 1;
        }
        self.shots.push(pth);
        self.shb.push(b);
        Ok(())
    }
    /// task_shots K|say : each --shot copied to the card (shots_copy), a shot line for it
    fn task_shots(&mut self, k: &[u8]) -> R<()> {
        for (b, e) in self.shots_copy(k)? {
            self.add(b"shot", &b, &e, None, b"")?;
        }
        Ok(())
    }
    /// shots_copy K|say|ask : each --shot copied to <N>.shots/<time>-<K, say or ask>-<its name>: its name there, "<K or none>|<bytes>"
    fn shots_copy(&mut self, k: &[u8]) -> R<Vec<(B, B)>> {
        let mut v = Vec::new();
        if self.shots.is_empty() {
            return Ok(v);
        }
        let d = self.td.join(format!("{}.shots", s(&self.tn)));
        if crate::nf::create_dir_all(&d).is_err() {
            return die("no-write", bb!("寫不進 ", pb(&d)));
        }
        for (sp, base) in std::iter::zip(self.shots.clone(), self.shb.clone()) {
            let mut t = self.sh.now();
            while d.join(s(&bb!(n(t), "-", k, "-", base))).exists() {
                t += 1;
            }
            let b = bb!(n(t), "-", k, "-", base);
            let dst = d.join(p(&b));
            match crate::fence::give(self.sh, &p(&sp)) {
                Err(w) => return die("usage", bb!("--shot ", w)),
                Ok(x) if crate::nf::write(&dst, &x).is_err() => return die("no-write", bb!("寫不進 ", pb(&d), "/", b)),
                Ok(_) => {}
            }
            let sz = dst.metadata().map(|m| m.len()).unwrap_or(0);
            let kk: &[u8] = if digits(k) { k } else { b"" };
            v.push((b, bb!(kk, "|", n(sz))));
        }
        if let Some((d, _)) = self.shin.take() {
            let _ = crate::nf::remove_dir_all(d);
        }
        Ok(v)
    }
    /// task_full TEXT WHAT : the whole of a cut text as a notice, said
    fn task_full(&mut self, t: &[u8], what: &str) -> R<()> {
        let sep = "：".as_bytes();
        let rest = match index_of(t, sep) {
            Some(i) => &t[i + sep.len()..],
            None => t,
        };
        if rest.is_empty() {
            return Ok(());
        }
        self.notice(t, b"")?;
        let w = if what.starts_with("--") { format!("{what} 超過 {PEND_MAX} bytes") } else { format!("超過 {what} bytes") };
        self.warn(bb!(w, "：卡上記前面一段（…（全文另存）），全文另存成卡上一則"));
        Ok(())
    }

    // ---------- hc around a card ----------
    fn hc_here(&self) -> bool {
        self.sh.hc_path().is_some()
    }
    /// task_unqueue KEY... : what is still queued under those keys dropped, in each tab of the card
    fn unqueue(&self, keys: &[B]) {
        if !self.hc_here() || !self.sh.hc_has("unqueue", "") {
            return;
        }
        let mut ts: Vec<B> = self.tabs().1.into_iter().map(|(t, _)| t).collect();
        let d = self.data();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && (f[1] == b"act" || f[1] == b"give") {
                let x = after_bar(fd(&f, 5));
                if !x.is_empty() {
                    if let Some(t) = self.atab(x) {
                        ts.push(t);
                    }
                } else if f[1] == b"act" && !f[3].is_empty() {
                    ts.push(f[3].to_vec());
                }
            }
        }
        self.unqueue_in(ts, keys);
    }
    /// unqueue, of KEYS only those of action K (its own, its event's) can be waiting under: in the tabs it was given to, or the one
    /// that wrote it for itself (or the tab that took over from it). (#1150 action 162) in every tab of the
    /// card, one hc after another: 38 of them on a big card, most on other machines, 40 seconds after the action was already done
    fn unqueue_act(&self, k: i64, keys: &[B]) {
        if !self.hc_here() || !self.sh.hc_has("unqueue", "") {
            return;
        }
        let (mut c, mut ts) = (0, Vec::<B>::new());
        let d = self.data();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok || (f[1] != b"act" && f[1] != b"give") {
                continue;
            }
            let ex = fd(&f, 5);
            let its = if f[1] == b"act" {
                c += 1;
                c == k
            } else {
                crate::awk::num(&ex[..ex.iter().position(|&c| c == b'|').unwrap_or(ex.len())]) as i64 == k
            };
            if !its {
                continue;
            }
            let x = after_bar(ex);
            let who = if x.is_empty() { f[2] } else { x };
            if x.is_empty() && !f[3].is_empty() {
                ts.push(self.sh.now_tab(f[3]));
            } else {
                ts.extend(self.atab(who));
            }
        }
        self.unqueue_in(ts, keys);
    }
    fn unqueue_in(&self, ts: Vec<B>, keys: &[B]) {
        let mut seen = std::collections::HashSet::new();
        for t in ts.into_iter().filter(|t| t.iter().any(|&c| !is_space(c))) {
            if !seen.insert(t.clone()) {
                continue;
            }
            for k in keys {
                self.sh.hc_code(&[b"unqueue", &t, b"--key", k]);
            }
        }
    }
    /// task_evkeys K... ("all": every one) : the hc keys an event woke those actions under
    fn evkeys(&self, ks: &[i64], all: bool) -> Vec<B> {
        let d = self.data();
        let mut w: Vec<(i64, B)> = Vec::new();
        let mut dn = std::collections::HashSet::new();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"wait" {
                let k = fd(&f, 5);
                let k = &k[..k.iter().position(|&c| c == b'|').unwrap_or(k.len())];
                let kk = crate::awk::num(k) as i64;
                match w.iter_mut().find(|(a, _)| *a == kk) {
                    Some(x) => x.1 = f[4].to_vec(),
                    None => w.push((kk, f[4].to_vec())),
                }
            } else if f[1] == b"actdone" {
                dn.insert(crate::awk::num(fd(&f, 5)) as i64);
            }
        }
        let mut m: Vec<B> = Vec::new();
        for (k, x) in &w {
            if (all || ks.contains(k)) && !m.contains(x) {
                m.push(x.clone());
            }
        }
        // the other actions not done: an event one of them waits on too keeps its wake (matched as the event is: a 7, 8 or
        // 40 long sha of one commit, t1h on 58a4547)
        let rest: Vec<&B> = if all { Vec::new() } else { w.iter().filter(|(k, _)| !ks.contains(k) && !dn.contains(k)).map(|(_, x)| x).collect() };
        let ev = self.td.join("events.tsv");
        if m.is_empty() || !ev.is_file() {
            return Vec::new();
        }
        let hit = |x: &[u8], k2: &[u8], k3: &[u8]| {
            let c = x.iter().position(|&c| c == b':').unwrap_or(x.len());
            let (kd, y) = (&x[..c], if c < x.len() { &x[c + 1..] } else { &x[..0] });
            k2 == kd && if matches!(kd, b"ci" | b"scratch" | b"review") { crate::awk::sha_hit(kd, y, k3) } else { k3 == y }
        };
        let e = crate::nf::read(&ev).unwrap_or_default();
        let mut o = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for l in lines(&e) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let (k2, k3) = (fd(&f, 1), fd(&f, 2));
            if m.iter().any(|x| hit(x, k2, k3)) && !rest.iter().any(|x| hit(x, k2, k3)) && seen.insert(bb!(k2, ":", k3)) {
                o.push(bb!("task:", self.tn, ":event:", k2, ":", k3));
            }
        }
        o
    }
    /// task_wake1 AGENT TAB NOTICE MESSAGE KEY : a notice line (empty: none), then the message over hc (6 hours at most); wtab, wok
    fn wake1(&mut self, ag: &[u8], t: &[u8], nt: &[u8], msg: &[u8], key: &[u8]) -> R<()> {
        self.wtab = self.sh.now_tab(t);
        (self.wok, self.wlater, self.wheld) = (false, false, B::new());
        let unbound = crate::card::unbound_management(ag, t);
        if self.wtab.is_empty() && !ag.is_empty() && !unbound {
            self.wtab = self.atab(ag).unwrap_or_default();
        }
        // Events remain recorded on the original action. No delivery, digest
        // or "woken" notice until the management handoff is explicit.
        let blocked = [ag, t, self.wtab.as_slice()].into_iter().find(|x| self.sh.management_redirect(x).is_some());
        if let Some(from) = blocked.or_else(|| unbound.then_some(ag)) {
            let why = bb!(from, " 管理格尚未確認交接，未送出（", key, "）");
            self.warn(why.clone());
            if !nt.is_empty() {
                self.notice(&why, ag)?;
            }
            return Ok(());
        }
        if !nt.is_empty() {
            self.notice(nt, ag)?;
        }
        // (#962) an action a cell gives while a 先停 holds (not security's or root's): on the card only, its cell woken when it is over
        let given = key.strip_prefix(&bb!("task:", self.tn, ":")[..]).is_some_and(|r| r == b"new" || r.strip_prefix(b"act:").is_some_and(digits));
        if given && !self.nohold && !self.wtab.is_empty() && !(self.htab.is_empty() && self.hagent.is_empty()) && !all::always(self.sh, if self.htab.is_empty() { &self.hagent } else { &self.htab }) {
            if let Some(x) = all::stopped(self.sh).filter(|x| x.holds(self.sh, &self.tn, &self.data(), &self.wtab)) {
                x.hold(self.sh, &self.wtab);
                self.wheld = x.no();
                return Ok(());
            }
        }
        if !self.wtab.is_empty() {
            // (#927) one that gives an action (its key says which): its Claude setting on it
            let j = key.strip_prefix(&bb!("task:", self.tn, ":act:")[..]).map(|r| n10(r.split(|&c| c == b':').next().unwrap_or(b""))).filter(|&j| j > 0);
            let msg = &bb!(msg, j.map(|j| self.claude_marks(ag, &self.wtab, &[j])).unwrap_or_default())[..];
            // (#1149) an action dropped is nothing to do: with what else it is told as it works
            let later = self.tier == LATER || key.starts_with(&bb!("task:", self.tn, ":drop:"));
            let tier = if self.tier == LATER { "digest" } else { self.tier };
            self.wlater = self.hc_here() && later && crate::later::add(self.sh, &self.wtab, msg, key);
            if self.wlater || self.hc_here() && self.sh.tell_tier(tier, &self.wtab, msg, Some(key), Some("21600")) {
                self.wok = true;
            } else {
                // (#693: read as lost, 240 times in 14 days: a root cell takes no messages, its timer looks at the cards each minute)
                self.warn(if self.sh.root_cell(&self.wtab) {
                    bb!(self.wtab, " 不收訊息：記在任務 #", self.tn, " 了", if j.is_some() { "，約一分鐘內它會看到這項" } else { "" })
                } else {
                    bb!("沒送到 ", self.wtab, "（已經記在任務 #", self.tn, " 了）")
                });
                self.to_boss(&self.wtab.clone(), msg, key)?;
            }
        }
        Ok(())
    }
    /// (#927) the marks of actions JJ for the cell AG, T: the Claude model and account each is to be done with (none set: none)
    fn claude_marks(&self, ag: &[u8], t: &[u8], jj: &[i64]) -> B {
        let c = self.card();
        let mine = self.sh.tab_get(t, b"agent");
        let who = [t, ag, &mine];
        let own = crate::claude_task::owner_only(self.sh, &who);
        let mut l: Vec<B> = jj.iter().filter(|&&j| !self.act_done(j)).map(|&j| c.claude_act(j, &who, own)).filter(|w| !w.none()).map(|w| crate::claude_task::mark(&w)).collect();
        l.dedup();
        l.concat()
    }
    /// (#927) --model, --account given: KEY's (":who", "#k") setting on this card changed so, WHO: whose it is (a reviewer's,
    /// security's, root's cell: the owner's to set). Its words
    fn claude_set(&mut self, key: &[u8], who: &[u8]) -> R<B> {
        let own = crate::claude_task::owner_only(self.sh, &[who]);
        let was = self.card().claude(key, own);
        let w = was.change(&self.cmo, &self.cac).or_else(|m| die("usage", m.into()))?;
        if w != was {
            self.add(b"set", &w.line(), &bb!("claude", key), None, b"")?;
        }
        Ok(w.say())
    }
    /// claude_set would be refused: said before anything is written
    fn claude_or_die(&self, who: &[u8]) -> R<()> {
        if (self.cmo.is_empty() && self.cac.is_empty()) || (self.hagent.is_empty() && self.htab.is_empty()) || !crate::claude_task::owner_only(self.sh, &[who]) {
            return Ok(());
        }
        die("not_allowed", bb!(who, " 是審查、資安或 root 的格（或現在讀不到核准清單，分不出來）：它用什麼 model、哪個帳號只有站長能設"))
    }
    /// (#386) what TAB did not get: it ended and no tab took over, told to the supervisor to give it to another
    fn to_boss(&mut self, t: &[u8], msg: &[u8], key: &[u8]) -> R<()> {
        let (ob, ok) = self.sh.boss();
        let Some(b) = ok.then(|| self.sh.agent_tab(&ob)).flatten().filter(|b| b != t) else { return Ok(()) };
        if self.hc_here() && self.sh.tab_gone(t) {
            // (#150) the supervisor told already that TAB ended, by the patrol (#437, notes/stuck/cell-moved) or for this card
            // (that notice on it): not told again for each wake
            let told = crate::nf::read(self.sh.conf.join("notes/stuck/cell-moved")).unwrap_or_default();
            if lines(&told).any(|l| l == bb!(self.sh.addr_here(t), "\t-")) || index_of(&crate::nf::read(&self.tf).unwrap_or_default(), &bb!("\t沒送到 ", t, "（那格結束了）")).is_some() {
                return Ok(());
            }
            let m = bb!("沒送到 ", t, "：那格結束了，沒有別格接它的 agent。請改派（kit task act ", self.tn, " <行動> --agent <格>）或轉給人。原文：", msg);
            if self.sh.tell_tier("now", &b, &m, Some(&bb!(key, ":boss")), None) {
                self.notice(&bb!("沒送到 ", t, "（那格結束了），改送主管 ", ob, "（", b, "）"), &ob)?;
            }
        }
        Ok(())
    }
    /// 「（送給 T）」 or 「（沒送到）」 after what was told; a root cell takes no messages (#693)
    fn went(&self, t: &[u8], ok: bool) -> B {
        match ok {
            true => bb!("（送給 ", t, "）"),
            _ if !self.wheld.is_empty() => bb!("（全體通知 #", self.wheld, " 先停中：記在卡上，解除時叫它）"),
            _ if self.sh.root_cell(t) => bb!("（", t, " 不收訊息，記在卡上了）"),
            _ => "（沒送到）".into(),
        }
    }
    /// (#1149) the tabs whose last day's words here asked this cell something (to it by name; to no one by name: a question, with
    /// its mark) after what it said before its last line, the one just written
    /// (12/25, a day's cards: words to no one with 你, 停 or 請 in them were up to 1072 of those, the ones with a ? 33)
    fn asked_me(&self) -> Vec<B> {
        let (d, since) = (self.data(), self.sh.now() - 86400);
        let (mut v, mut was): (Vec<B>, Vec<B>) = (Vec::new(), Vec::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok || !matches!(f[1], b"reply" | b"fyi" | b"hc") || crate::awk::num(f[0]) < since as f64 {
                continue;
            }
            // (hc: from whom in the sixth, to whom in the fourth)
            let (from, to) = if f[1] == b"hc" { (fd(&f, 5), f[3]) } else { (f[3], fd(&f, 5)) };
            if from == self.htab.as_slice() {
                if f[1] != b"hc" {
                    was = std::mem::take(&mut v);
                }
            } else if !from.is_empty()
                && if to.is_empty() { has(f[4], b"?") || has(f[4], "？".as_bytes()) } else { wants(f[4]) && to.split(|&c| c == b',').any(|t| t == self.htab.as_slice() || t == self.hagent.as_slice()) }
            {
                v.push(from.to_vec());
            }
        }
        v.extend(was);
        v
    }
    /// (#297 action 111) TAB is there and hc did not take TX (a root cell): an action for it here, as its stopcheck and timer
    /// read the card; one such open here already: that is enough. (#693) Its own work here is not: nothing would tell it there are
    /// words (「先不要跑」 to a root cell at work on that card). Not the patrol's own question: it asks again (#1265: its 「現在卡在哪？」
    /// was the cell's action #9, then itself asked about)
    fn owed(&mut self, t: &[u8], tx: &[u8]) {
        if tx.starts_with("巡邏：".as_bytes()) && has(tx, "，現在卡在哪？".as_bytes()) && !self.sh.root_cell(t) {
            return;
        }
        if self.task_open().iter().any(|x| cell_same(&x.1, t) && (x.3.starts_with("回 ".as_bytes()) || x.3.starts_with("要 root：看卡上的話".as_bytes()))) {
            return;
        }
        // (root_or_die: an action for root says so)
        let x = bb!(if self.sh.root_cell(t) { "要 root：看卡上的話，回 " } else { "回 " }, self.who_me(), "：", office_cut(tx, 80));
        let mut sub = Run::new(self.sh, true, true);
        sub.told = true;
        if sub.task(&[b"act".to_vec(), self.tn.clone(), x, b"--agent".to_vec(), t.to_vec()]).is_ok() {
            self.warn(bb!("改記成它的行動 #", n(sub.nact), "，它看卡就看得到"));
        }
    }
    /// kit event ARGS as bash runs cmd_event in a subshell (its words not kept; ENVS: the caller's KIT_EVENT_*), here (ev.rs);
    /// what is not done here: unix/kit's kit event. false: it failed
    pub(crate) fn event(&self, args: &[&[u8]], envs: &[(&str, &[u8])]) -> bool {
        self.event_run(args, &ev::opt(envs))
    }
    /// kit ARGS (hooks.rs kit_self), its words not kept
    pub(crate) fn kit(&self, args: &[&[u8]], envs: &[(&str, &[u8])]) -> bool {
        self.kit_io(args, envs, false)
    }
    /// kit(), its stderr this one's when ERR (and not silent)
    fn kit_io(&self, args: &[&[u8]], envs: &[(&str, &[u8])], err: bool) -> bool {
        use crate::os::OsStrExt;
        let mut c = crate::hooks::kit_self();
        for a in args {
            c.arg(std::ffi::OsStr::from_bytes(a));
        }
        for (k, v) in envs {
            c.env(k, std::ffi::OsStr::from_bytes(v));
        }
        c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(if err && !self.silent { Stdio::inherit() } else { Stdio::null() }).status().is_ok_and(|s| s.success())
    }

    // ---------- the words typed (cmd_task's loop) ----------
    fn task(&mut self, a: &[B]) -> R<()> {
        let sub = a.first().cloned().unwrap_or_default();
        let rest = if a.is_empty() { &a[..] } else { &a[1..] };
        let mut pre: Vec<B> = Vec::new();
        let mut on = B::new();
        let mut i = 0;
        while i < rest.len() {
            if rest[i] == b"--" {
                pre.extend_from_slice(&rest[i..]);
                break;
            }
            if rest[i] == b"--on" {
                if i + 1 >= rest.len() {
                    return usage();
                }
                on = rest[i + 1].clone();
                i += 2;
                continue;
            }
            pre.push(rest[i].clone());
            i += 1;
        }
        if on.starts_with(b".") || on.starts_with(b"-") || on.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))) {
            return die("usage", bb!("--on 只能是 hc 的機器名稱：", on));
        }
        // not here: the cards on another machine (kit task there over hc), --shot bytes from there, a tab a parent process has
        let mut task_on = env("TASK_ON");
        if !on.is_empty() && on != self.sh.office_get("machine") {
            task_on = on.clone();
        }
        // the cards on another machine: kit task there (after the words are checked here)
        let far = env("KIT_TASKS_HERE").is_empty() && (!task_on.is_empty() || !self.sh.office_get("tasks").is_empty());
        self.ton = task_on; // (--on: task_far's machine)
        let mut args = pre.clone();
        let su = sub.as_slice();
        if matches!(su, b"say" | b"act" | b"new" | b"take" | b"set" | b"done" | b"mine" | b"page" | b"meet" | b"goal" | b"every") {
            self.here_tab()?; // (the reads: no tab needed)
        }
        for x in &pre {
            if x == b"--" {
                break;
            }
            if x == b"--json" {
                self.json = true;
                crate::sh::json_out(true);
                break;
            }
        }
        let (mut lst, mut lsn, mut find) = (B::new(), B::new(), B::new());
        let (mut og, mut od, mut ow, mut sm, mut cl, mut wi, mut mst, mut mop, mut mrc) = (B::new(), B::new(), B::new(), B::new(), false, B::new(), B::new(), Vec::<B>::new(), B::new());
        let mut w0 = B::new();
        let mut mk = B::new(); // meet --close --meet K (#492): that meeting, not the newest open one
        let mut it = pre.into_iter();
        while let Some(x) = it.next() {
            if !self.dd {
                let arg = |it: &mut std::vec::IntoIter<B>| -> R<B> { it.next().ok_or(()).or_else(|_| usage()) };
                match (su, x.as_slice()) {
                    (b"say" | b"act" | b"new" | b"set" | b"list" | b"show" | b"page" | b"meet" | b"every", b"--json") => continue,
                    (b"meet", b"--close") => {
                        cl = true;
                        continue;
                    }
                    (b"meet", b"--meet") => {
                        mk = arg(&mut it)?;
                        continue;
                    }
                    (b"meet", b"--step" | b"--option" | b"--recommend" | b"--with") | (b"goal", b"--owner" | b"--due" | b"--when") => {
                        let v = arg(&mut it)?;
                        match x.as_slice() {
                            b"--step" => mst = v,
                            b"--recommend" => mrc = v,
                            b"--option" => mop.push(self.task_text(&v, PEND_MAX, false)?.0),
                            b"--with" => wi = self.sh.addr_here(&v),
                            b"--owner" => og = self.sh.addr_here(&v),
                            b"--due" => od = v,
                            _ => ow = v,
                        }
                        continue;
                    }
                    (b"shot", b"--base64" | b"--path") | (b"design", b"--path" | b"--cat") => {
                        sm = x[2..].to_vec();
                        continue;
                    }
                    (b"design", b"--page") => {
                        self.part = arg(&mut it)?;
                        continue;
                    }
                    (b"list" | b"show", b"--all") => {
                        self.flags.push("all");
                        continue;
                    }
                    (b"list", b"--every") => {
                        self.flags.push("every");
                        continue;
                    }
                    (b"list" | b"show", b"--part") => {
                        self.part = arg(&mut it)?;
                        continue;
                    }
                    (b"show", b"--seen") => {
                        self.flags.push("seen");
                        continue;
                    }
                    (b"new", b"--once" | b"--via") => {
                        let v = arg(&mut it)?;
                        match x.as_slice() {
                            b"--once" if v.is_empty() || v.len() > 40 || !v.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') => {
                                return die("usage", bb!("--once 只能是小寫英文字母、數字、-，40 個字以內：", v));
                            }
                            b"--once" => self.once = v,
                            _ => self.via = self.task_text(&v, 60, false)?.0,
                        }
                        continue;
                    }
                    (b"show", b"--act") => {
                        let v = arg(&mut it)?;
                        match std::str::from_utf8(&v).ok().and_then(|x| x.trim_start_matches('#').parse::<usize>().ok()) {
                            Some(k) => self.sact = Some(k),
                            None => return die("usage", bb!("--act 要給行動號碼，例如 kit task show 377 --act 8：", v)),
                        }
                        continue;
                    }
                    (b"list", b"--state" | b"--since" | b"--find") => {
                        let v = arg(&mut it)?;
                        match x.as_slice() {
                            b"--state" if !matches!(v.as_slice(), b"new" | b"doing" | b"review" | b"verify" | b"done") => return die("usage", bb!("--state 只能是 new、doing、review、verify、done：", v)),
                            b"--state" => lst = v,
                            b"--since" => match std::str::from_utf8(&v).ok().and_then(|x| crate::since_arg(self.sh.now() as f64, x)) {
                                Some(t) => lsn = t.into_bytes(),
                                None => return die("usage", bb!("--since 寫成 分鐘m、小時h 或 天d（例如 2h）：", v)),
                            },
                            _ => find = v,
                        }
                        continue;
                    }
                    // (#1508) GPT in a reviewer's cell on another machine: act_done_cmd's rules for it (no other ever asks for less by it)
                    (b"act", b"--by-gpt") => {
                        self.flags.push("by-gpt");
                        continue;
                    }
                    (b"new", b"--private") | (b"new", b"--by-owner") | (b"take", b"--off") | (b"done", b"--all") | (b"done", b"--met") | (b"done", b"--keep-ask") => {
                        self.flags.push(match x.as_slice() { b"--private" => "priv", b"--by-owner" => "bown", b"--off" => "off", b"--all" => "all", b"--keep-ask" => "keep-ask", _ => "met" });
                        continue;
                    }
                    (b"set", b"--from" | b"--file" | b"--read" | b"--how" | b"--machine" | b"--tree") => {
                        let v = arg(&mut it)?;
                        let bad_m = v.is_empty() || v[0] == b'.' || v[0] == b'-' || v.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c)));
                        match x.as_slice() {
                            b"--from" => self.so.fr = v,
                            b"--file" => self.so.ff = v,
                            b"--read" => self.so.rd = v,
                            b"--how" if v != b"read" => return die("usage", "--how 只能是 read".into()),
                            b"--how" => self.so.hw = v,
                            b"--machine" if bad_m => return die("usage", bb!("--machine 只能是機器名稱：", v)),
                            b"--machine" => self.so.mc = v,
                            _ if v.is_empty() || v.iter().any(|&c| !(c.is_ascii_digit() || (b'a'..=b'f').contains(&c))) => return die("usage", bb!("tree 只能是十六進位：", v)),
                            _ => self.so.tre = v,
                        }
                        continue;
                    }
                    (b"new", b"--goal" | b"--bounds" | b"--verify") => {
                        let k = match x.as_slice() { b"--goal" => "goal", b"--bounds" => "bounds", _ => "verify" };
                        let v = arg(&mut it)?;
                        self.brief.retain(|b| b.0 != k);
                        self.brief.push((k, v));
                        continue;
                    }
                    (b"new", b"--channel" | b"--from-msg" | b"--to" | b"--level") => {
                        let v = arg(&mut it)?;
                        match x.as_slice() {
                            b"--channel" => self.ch = v,
                            b"--level" => self.lvl = v,
                            b"--from-msg" => self.fm = v,
                            _ => {
                                if !self.to.is_empty() {
                                    return die("usage", bb!(x, " 只能給一次（給了兩次，只會送給最後一格）：要告訴幾格就分開跑"));
                                }
                                self.to = self.sh.addr_here(&v);
                            }
                        }
                        continue;
                    }
                    (b"set" | b"act" | b"new", b"--model" | b"--account") => {
                        let v = arg(&mut it)?;
                        let r = if x == b"--model" { Want::default().change(&v, b"") } else { Want::default().change(b"", &v) };
                        if let Err(m) = r.and(if v.is_empty() { Err("--model、--account 後面要給值") } else { Ok(Want::default()) }) {
                            return die("usage", bb!(m, "：", v));
                        }
                        if x == b"--model" {
                            self.cmo = v;
                        } else {
                            self.cac = v;
                        }
                        continue;
                    }
                    (b"act" | b"done", b"--proof") => {
                        self.pf = crate::sh::one_line(&arg(&mut it)?);
                        continue;
                    }
                    (b"act" | b"every" | b"take", b"--why") => {
                        self.wy = crate::sh::one_line(&arg(&mut it)?);
                        continue;
                    }
                    (b"say", b"--decision") => {
                        self.dec = true;
                        continue;
                    }
                    (b"say", b"--if-mine") => {
                        self.mine = true;
                        continue;
                    }
                    (b"say", b"--if-open") => {
                        self.open = true;
                        continue;
                    }
                    (b"say", b"--update") => {
                        if self.hlt.is_empty() {
                            self.hlt = b"?".to_vec(); // (its --health: below)
                        }
                        continue;
                    }
                    (b"say", b"--replaces") => {
                        let v = arg(&mut it)?;
                        let k = v.strip_prefix(b"#").unwrap_or(&v);
                        if !digits(k) || k.len() > 6 || n10(k) < 1 {
                            return die("usage", bb!("--replaces 要給卡上決定的編號（kit task show 的「決定 #K」）：", v));
                        }
                        self.dec = true;
                        self.rpl = n(n10(k));
                        continue;
                    }
                    (b"say", b"--health" | b"--on-track" | b"--at-risk" | b"--off-track") => {
                        let v = if x == b"--health" { arg(&mut it)? } else { x[2..].to_vec() };
                        let h: &[u8] = match v.as_slice() {
                            b"on-track" | b"green" => b"on-track",
                            b"at-risk" | b"yellow" => b"at-risk",
                            b"off-track" | b"red" => b"off-track",
                            x if x == "正常".as_bytes() => b"on-track",
                            x if x == "有風險".as_bytes() => b"at-risk",
                            x if x == "偏離".as_bytes() => b"off-track",
                            _ => return die("usage", bb!("--health 只能是 on-track、at-risk、off-track（正常、有風險、偏離）：", v)),
                        };
                        self.hlt = h.to_vec();
                        continue;
                    }
                    (b"say", b"--pass" | b"--fail") => {
                        let v = arg(&mut it)?.to_ascii_lowercase();
                        // (t10v, t1h 12/14) the whole sha only: 8 of 40 are found for another commit in minutes
                        if self.rvsaid.is_some() || !(v.len() == 40 || v.len() == 64) || !v.iter().all(u8::is_ascii_hexdigit) {
                            return die("usage", bb!(x, " 只給一次，接完整的 sha（commit 40 碼、檔案 sha256 64 碼）：", v));
                        }
                        // (#1508) GPT in a reviewer's cell: a file's 給過 is a Claude's (it may be a setup, which root runs)
                        if x == b"--pass" && v.len() == 64 && crate::gpt_review::judging(self.sh) {
                            return die("usage", crate::gpt_review::not_now("--pass 只收 commit（40 碼），檔案（64 碼）的給過要 Claude 審"));
                        }
                        self.rvsaid = Some((v, x == b"--pass"));
                        continue;
                    }
                    (b"say", b"--record") => {
                        let v = arg(&mut it)?;
                        if !self.rec.is_empty() || v.is_empty() {
                            return die("usage", bb!("--record 只給一次，接審查紀錄的檔（別台的寫 機器:/路徑）：", v));
                        }
                        self.rec = v;
                        continue;
                    }
                    (b"say", b"--unverified") => {
                        let v = norm(&arg(&mut it)?);
                        if v.iter().all(|&c| is_space(c)) || v.len() > 300 || self.unv.len() >= 8 {
                            return die("usage", "--unverified 接一句沒驗的是什麼（最多 300 bytes、8 項）".into());
                        }
                        self.unv.push(v);
                        continue;
                    }
                    (b"say", b"--page") => {
                        let v = arg(&mut it)?;
                        self.page_arg(&v)?;
                        continue;
                    }
                    (b"act", b"--fresh") => {
                        self.fresh = true;
                        continue;
                    }
                    (b"say" | b"act", b"--shot") => {
                        let v = arg(&mut it)?;
                        self.shot_arg(&v)?;
                        continue;
                    }
                    (b"say", b"--to" | b"--kind" | b"--answers") | (b"act", b"--agent" | b"--after" | b"--wait" | b"--eta" | b"--text" | b"--every") => {
                        let v = arg(&mut it)?;
                        match x.as_slice() {
                            b"--answers" => {
                                if v.is_empty() || v.starts_with(b",") || v.ends_with(b",") || has(&v, b",,") || v.iter().any(|c| !(c.is_ascii_digit() || *c == b',')) {
                                    return die("usage", bb!("--answers 只能是行動編號（幾個用 , 隔開）：", v));
                                }
                                self.ans = v;
                            }
                            b"--wait" => self.wt = v,
                            b"--eta" => self.eta = v,
                            b"--text" => self.ntx = v,
                            b"--every" => self.evy = v,
                            b"--kind" => self.kind = v,
                            b"--to" => {
                                let a = self.sh.addr_here(&v);
                                self.to = if self.to.is_empty() { a } else { bb!(self.to, ",", a) };
                            }
                            b"--agent" => {
                                if !self.to.is_empty() {
                                    return die("usage", bb!(x, " 只能給一次（給了兩次，只會送給最後一格）：要告訴幾格就分開跑"));
                                }
                                self.to = self.sh.addr_here(&v);
                            }
                            _ => {
                                if !digits(&v) {
                                    return die("usage", bb!("行動編號只能是數字：", v));
                                }
                                self.aft.push(v);
                            }
                        }
                        continue;
                    }
                    (_, b"--") => {
                        self.dd = true;
                        continue;
                    }
                    // (#693) act N K --done, as said in words: act N K done
                    (b"act", b"--done") if self.np == 2 && digits(&self.p2) => {
                        self.p3 = b"done".to_vec();
                        self.w2 = b"done".to_vec();
                        self.np = 3;
                        continue;
                    }
                    (_, x) if x.starts_with(b"-") => return usage(),
                    _ => {}
                }
            }
            match self.np {
                0 => self.p1 = x.clone(),
                1 => self.p2 = x.clone(),
                2 => self.p3 = x.clone(),
                _ => {}
            }
            w0 = if w0.is_empty() { x.clone() } else { bb!(w0, " ", x) };
            if self.np >= 1 {
                self.w1 = if self.w1.is_empty() { x.clone() } else { bb!(self.w1, " ", x) };
            }
            if self.np >= 2 {
                self.w2 = if self.w2.is_empty() { x.clone() } else { bb!(self.w2, " ", x) };
            }
            self.np += 1;
        }
        let (np, p3) = (self.np, self.p3.clone());
        // (#1278, security: the card says the owner pressed) asked on both ends: a cell where it runs, here one another machine sends.
        // What has no cell comes from there with its user's name (home/bob), or with none (desk=)
        if !(self.once.is_empty() && self.via.is_empty()) && in_cell(self.sh) {
            return die("not_allowed", "--once、--via 只有站長在畫面上按「要做」時才用：格子開任務不用帶".into());
        }
        if !self.pf.is_empty() && su != b"done" && !(np == 3 && p3 == b"done") {
            return usage();
        }
        // (#1508) GPT in a reviewer's cell: what waits for a review looks at the card too (an action done, 審查 OK, the card closed), so
        // none of these, here or sent to the cards' machine. An action there is not changed: given on or reworded, it waits no more.
        // Done is its to mark, by act_done_cmd's rules for it, on whichever machine the card is (--by-gpt: an older kit there refuses)
        let no = match su {
            b"act" if digits(&self.p2) && !self.dd && np == 3 && p3 == b"done" => {
                if far && !self.flag("by-gpt") && crate::gpt_review::judging(self.sh) {
                    args.insert(0, b"--by-gpt".to_vec());
                }
                None
            }
            b"act" if digits(&self.p2) && !self.dd => Some("不能改已經有的行動（拿掉、改字、改派、改等什麼）"),
            b"done" => Some("不能收任務"),
            b"set" if self.p2 == b"reviewed" => Some("不能記成審查過了"),
            b"set" if self.p2 == b"state" => Some("不能改任務的狀態"),
            _ => None,
        };
        if let Some(m) = no.filter(|_| crate::gpt_review::judging(self.sh)) {
            return die("usage", crate::gpt_review::not_now(m));
        }
        // (#932) put off to a time while this cell's Claude account is nearly used up: said here, where it does it
        if su == b"act" && self.wt.starts_with(b"time:") {
            let (t, _) = self.sh.here_tab();
            if !t.is_empty() && !far_tab(&t) && crate::claude_token::low(self.sh, &t) {
                put(true, "kit：這格的 Claude 帳號快用完了。如果是因為額度才延，不用延：kit 會自己換到有額度的那份、接回原本的對話；都滿了就等重置，有額度時會通知你接著做\n".as_bytes());
            }
        }
        // (#1046) also with --agent: why it goes to a cell of another channel (far_or_die); (#1061) a new action of its own, take
        let new = !digits(&self.p2) || self.dd;
        if !self.wy.is_empty() && !(np == 3 && (p3 == b"drop" || (su == b"every" && p3 == b"stop"))) && !(su == b"act" && (new || !self.to.is_empty()) && self.ntx.is_empty()) && !(su == b"take" && !self.flag("off")) {
            if su == b"act" && !self.wt.is_empty() {
                return die("usage", bb!("--wait 不收 --why（--why 是改派、不做時用的）：拿掉 --why 再下一次；為什麼等，用 kit task say ", self.p1, " \"…\" 寫在卡上").into());
            }
            return usage();
        }
        if !self.shots.is_empty() && su != b"say" && !(su == b"act" && np == 3 && p3 == b"done") {
            return die("usage", "--shot 只給 kit task act N K done 和 kit task say".into());
        }
        if su == b"act" && np == 3 && p3 == b"drop" && !self.dd {
            self.task_why()?;
        }
        // (#693) a recurring rule's round with nothing in it has nothing to point at: a proof that starts 「沒有…」 is enough, or
        // the tool it asked and that it had nothing; one that did something shows it
        let round = (["沒有", "沒事"].iter().any(|w| self.pf.trim_ascii_start().starts_with(w.as_bytes())) || came_empty(&self.pf)) && su == b"act" && digits(&self.p1) && digits(&self.p2) && round_by(&crate::nf::read(self.td.join(format!("{}.tsv", n10(&self.p1)))).unwrap_or_default(), n10(&self.p2)).is_some();
        if !self.pf.is_empty() && (!round || blank(&self.pf)) {
            self.proof_ev()?;
        }
        if su == b"act" {
            if let Some(x) = self.wt.strip_prefix(b"review:") {
                if x.is_empty() || !x.iter().all(u8::is_ascii_hexdigit) {
                    // (#275) a file sent for review: its whole sha256, read here (file_hash)
                    let fh = std::fs::metadata(p(x)).ok().filter(|m| m.is_file()).and_then(|_| crate::nf::File::open(p(x)).ok());
                    let h = match fh {
                        Some(fh) => sha256_of(fh),
                        None => {
                            // (bash: file_hash died in its $(...) only: said, and review: with no key goes on to wait_key's words)
                            let m = bb!("沒有這個檔（或讀不了）：", x);
                            put(true, &bb!("kit: ", m, "\n"));
                            if self.json {
                                put(false, &bb!("{\"error\": {\"code\": \"not_found\", \"message\": ", json_s(&m), "}}\n"));
                            }
                            B::new()
                        }
                    };
                    self.rvf = last_part(x).to_vec();
                    // (#275) where it is, so a 給過 can be checked against the file as it is then (a tab or new line in the
                    // path: not kept, the card is TSV)
                    // (Windows: not canonicalize, its \\?\ in front)
                    let ab = if cfg!(windows) { std::env::current_dir().map(|d| d.join(p(x))) } else { std::fs::canonicalize(p(x)) };
                    let ab = ab.map(|q| q.into_os_string().into_encoded_bytes()).unwrap_or_default();
                    if !h.is_empty() && !ab.is_empty() && !ab.iter().any(|&c| c == b'\t' || c == b'\n' || c == b'\r') {
                        self.rvp = bb!(self.sh.this_machine(), ":", ab);
                    }
                    self.wt = bb!("review:", &h[..h.len().min(64)]);
                    for k in 0..args.len().saturating_sub(1) {
                        if args[k] == b"--wait" {
                            args[k + 1] = self.wt.clone();
                        }
                    }
                }
            }
            if let Some(x) = self.wt.strip_prefix(b"ci:pr/").filter(|x| x.iter().position(|&c| c == b'@').is_some_and(|a| digits(&x[..a]))) {
                // (#274) ci:pr/<n>@<sha>: this folder's GitHub repo, read here and kept in the key (the patrol asks gh with it)
                let r = gh_out(&["repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"]).unwrap_or_default();
                if r.is_empty() || r.contains(&b'@') {
                    return die("usage", bb!("這個資料夾查不到 GitHub 的 repo（gh repo view）：寫完整的 --wait ci:pr/<owner>/<repo>/", x));
                }
                self.wt = bb!("ci:pr/", r, "/", x); // (its sha: wait_key's)
                for k in 0..args.len().saturating_sub(1) {
                    if args[k] == b"--wait" {
                        args[k + 1] = self.wt.clone();
                    }
                }
            }
        }
        if su == b"say" && !self.unv.is_empty() && self.rvsaid.is_none() {
            return die("usage", "--unverified 要跟 --pass 或 --fail <完整 sha> 一起用：審查沒驗的項目，記成送審那格的行動".into());
        }
        if su == b"say" && !self.rec.is_empty() {
            // checked here, on the reviewer's machine where the record is; the cards' machine gets it as a --page (never --record)
            self.record_check()?;
            let x = std::mem::take(&mut args);
            let mut k = 0;
            while k < x.len() {
                if x[k] == b"--" {
                    args.extend_from_slice(&x[k..]);
                    break;
                }
                if x[k] == b"--record" {
                    k += 2;
                    continue;
                }
                args.push(x[k].clone());
                k += 1;
            }
        }
        if far {
            return self.far_task(su, args);
        }
        match su {
            b"say" => self.say_cmd(),
            b"act" => self.act_cmd(),
            b"every" => self.every_cmd(),
            b"new" => self.new_cmd(&w0),
            b"take" => self.take_cmd().map(|()| self.label()),
            b"set" => self.set_cmd(),
            b"done" => self.done_cmd().map(|()| self.label()),
            b"list" => {
                if self.np != 0 {
                    return usage();
                }
                self.put_part(|r| crate::Kit::from_env().task_list(r.json, r.flag("all"), &find, &lst, &lsn, r.flag("every")))
            }
            b"show" => {
                if self.np != 1 {
                    return usage();
                }
                let p1 = self.p1.clone();
                self.task_n(&p1)?;
                if self.flag("seen") {
                    let c = self.card();
                    put(false, &c.seen(talk::said_by(self.sh)));
                    return Ok(());
                }
                if self.json {
                    return self.put_part(|r| crate::Kit::from_env().task_show(&r.tn).unwrap_or_default());
                } else {
                    let k = crate::Kit::from_env();
                    let h = crate::card::Here { mach: self.sh.office_get("machine"), ..Default::default() };
                    put(false, &self.card().text(&k.ctx(), &h, self.flag("all"), self.sact).unwrap_or_default());
                }
                Ok(())
            }
            b"goal" => self.goal_cmd(&og, &od, &ow),
            b"shot" => self.shot_cmd(&sm),
            b"design" => self.design_cmd(&sm),
            b"meet" => {
                // (a meeting's agents: "a,b," as bash reads them, its trailing commas gone)
                let w = wi.iter().rposition(|&c| c != b',').map_or(&wi[..0], |e| &wi[..e + 1]).to_vec();
                let w = if wi.is_empty() { wi.clone() } else { w };
                self.meet_cmd(cl, &w, &mst, &mop, &mrc, &mk)
            }
            b"mine" | b"page" => {
                if su == b"mine" && self.np != 0 {
                    return usage();
                }
                if self.htab.is_empty() {
                    return Ok(());
                }
                let k = crate::Kit::from_env();
                let hhave = if far_tab(&self.htab) { env("KIT_TAB_TASK") } else { self.sh.tab_get(&self.htab, b"task") };
                let h = crate::card::Here { htab: self.htab.clone(), hagent: self.hagent.clone(), hhave, ..Default::default() };
                let mut o = B::new();
                if su == b"mine" {
                    for l in crate::stop::mine(&k, &h) {
                        o.extend(l.iter().map(|&c| if c == 0x1f { b'\t' } else { c }));
                        o.push(b'\n');
                    }
                } else {
                    let c = crate::card::Ctx::new(k.now);
                    for (n, d) in k.task_files() {
                        for l in Card::from_bytes(&n, &d).page(&c, &h) {
                            o.extend_from_slice(&l);
                            o.push(b'\n');
                        }
                    }
                }
                put(self.json, &o); // (page --json: bash's json_mode sent it to stderr)
                Ok(())
            }
            _ => usage(),
        }
    }

    /// here_tab : the tab this runs in (KIT_TAB, else HC_TERMINAL_ID, else a parent's: tab_of_parents) and its agent
    pub(crate) fn here_tab(&mut self) -> R<()> {
        let (t, a) = self.sh.here_tab();
        self.htab = t;
        self.hagent = a;
        Ok(())
    }

    // ---------- proof, why ----------
    /// proof_no M : refused, said; counted in proof-warn.tsv (time, card, tab, what, the proof) to see how many are refused (#79)
    fn proof_no(&self, m: B) -> R<()> {
        // shortcut: kit's own marks (patrol autodone, a goal back under, jay's 驗收, CI green for an action) say what kit saw, not
        // an agent's claim: not refused; an env anyone can set, move it in-process if agents start using it
        // (t1h on 55f90d1) still counted, as autodone: who gets by with it is seen
        let auto = env("KIT_AUTODONE") == b"1";
        let mut tab = env("KIT_TAB");
        if tab.is_empty() {
            tab = env("HC_TERMINAL_ID");
        }
        let tn = if self.tn.is_empty() { self.p1.clone() } else { self.tn.clone() };
        let pl: B = self.pf.iter().map(|&c| if c == b'\t' || c == b'\n' { b' ' } else { c }).collect();
        let l: B = bb!(n(self.sh.now()), "\t", tn, "\t", tab, "\t", if auto { "autodone：" } else { "" }, m, "\t", pl, "\n").into_iter().filter(|&c| c != b'\r').collect();
        use std::io::Write as _;
        let _ = crate::nf::OpenOptions::new().append(true).create(true).open(self.td.join("proof-warn.tsv")).and_then(|mut f| f.write_all(&l));
        if auto {
            return Ok(());
        }
        die("usage", m)
    }
    /// proof_said : 「回覆」「討論串」 in the proof, and its own words are on the card since the action was given: what an action that
    /// asked for an answer only has to show (#693: 3 cells were refused, one got by with the card's own #N)
    fn proof_said(&self) -> bool {
        if !["回覆", "討論串", "回在卡", "回卡"].iter().any(|w| index_of(&self.pf, w.as_bytes()).is_some()) || !digits(&self.p2) {
            return false;
        }
        let me = self.sh.here_tab().0;
        let d = crate::nf::read(self.td.join(format!("{}.tsv", n10(&self.p1)))).unwrap_or_default();
        let ls: Vec<Vec<&[u8]>> = lines(&d).map(|l| l.split(|&c| c == b'\t').collect()).collect();
        let Some(i) = ls.iter().enumerate().filter(|(_, f)| fd(f, 1) == b"act").nth((n10(&self.p2) - 1).max(0) as usize).map(|x| x.0) else { return false };
        !me.is_empty() && ls[i..].iter().any(|f| fd(f, 1) == b"reply" && fd(f, 3) == me.as_slice())
    }
    /// far_machine W : W is another machine kit knows (tabs/.far's, hc machine ls): a path after it is that machine's file (#79)
    fn far_machine(&self, w: &[u8]) -> bool {
        !w.is_empty() && w != self.sh.this_machine() && (self.sh.far().iter().any(|f| f.0.split(|&c| c == b'/').next() == Some(w)) || self.machines().iter().any(|m| m.0 == w))
    }
    fn proof_blank(&self) -> R<()> {
        if blank(&self.pf) {
            return die("usage", bb!("標做完要附驗證：--proof \"跑了什麼、看到什麼\"；", PROOF_HOW));
        }
        Ok(())
    }
    /// proof_ev : the proof points at something someone can check (else said)
    fn proof_ev(&mut self) -> R<()> {
        self.proof_blank()?;
        if far_tab(&env("KIT_TAB")) {
            // the cards here, the proof checked on its machine: nothing found there, then the card's attachments (#79)
            if env("KIT_PROOF_WEAK") == b"1" && !self.proof_att(&self.pf) && !self.proof_said() {
                return self.proof_no(bb!("只寫一句話不算驗證：", PROOF_HOW));
            }
            return Ok(());
        }
        let pw = |c: u8| c.is_ascii_alphanumeric() || b"._-".contains(&c);
        // <machine>：/path, <machine>：~/path (a fullwidth colon) is <machine>:/path: another machine's file, not looked for here (#79)
        let (pf, fc) = (&self.pf, "：".as_bytes());
        let mut nf = B::new();
        let mut i = 0;
        while i < pf.len() {
            if pf[i..].starts_with(fc) && i > 0 && pw(pf[i - 1]) && pf.get(i + fc.len()).is_some_and(|c| b"/~".contains(c)) {
                nf.push(b':');
                i += fc.len();
            } else {
                nf.push(pf[i]);
                i += 1;
            }
        }
        let mut ok = !proof_shas(&nf).is_empty();
        // #[0-9]+ | [A-Za-z0-9._-]:/
        for i in 0..nf.len() {
            if (nf[i] == b'#' && nf.get(i + 1).is_some_and(u8::is_ascii_digit)) || (pw(nf[i]) && nf[i + 1..].starts_with(b":/")) {
                ok = true;
            }
        }
        let mut t = nf.clone();
        for x in ["（", "）", "，", "。", "、", "；", "：", "「", "」"] {
            t = replace_all(&t, x.as_bytes(), b" ");
        }
        // (#79 action 31) a sha, a #N, machine:/path there already: a path not here is another machine's said loosely, not refused
        // (12/14: 43 of the day's 45 "找不到" had one); the paths' own words left out (a pid in /tmp/x.3336833 is no sha)
        let np: B = t.split(|&c| is_space(c) || c == b'(').filter(|w| !w.starts_with(b"/") && !w.starts_with(b"~/")).collect::<Vec<_>>().join(&b' ');
        let strong = !proof_shas(&np).is_empty() || (0..np.len()).any(|i| (np[i] == b'#' && np.get(i + 1).is_some_and(u8::is_ascii_digit)) || (pw(np[i]) && np[i + 1..].starts_with(b":/")));
        let home = env("HOME");
        for (li, line) in t.split(|&c| c == b'\n').enumerate() {
            let line = if li == 0 { bb!(" ", line) } else { line.to_vec() };
            // [[:space:](](~/|/[^/[:space:]]+/)[^[:space:]]*
            let mut i = 0;
            while i < line.len() {
                let c = line[i];
                let mut m = None;
                if is_space(c) || c == b'(' {
                    let j = i + 1;
                    if line[j..].starts_with(b"~/") {
                        m = Some(j + 2);
                    } else if line.get(j) == Some(&b'/') {
                        let mut e = j + 1;
                        while e < line.len() && line[e] != b'/' && !is_space(line[e]) {
                            e += 1;
                        }
                        if e > j + 1 && line.get(e) == Some(&b'/') {
                            m = Some(e + 1);
                        }
                    }
                }
                let Some(mut e) = m else {
                    i += 1;
                    continue;
                };
                while e < line.len() && !is_space(line[e]) {
                    e += 1;
                }
                let mut pp = line[i + 1..e].to_vec();
                if pp.starts_with(b"~/") {
                    pp = bb!(home, "/", &pp[2..]);
                }
                for _ in 0..2 {
                    if p(&pp).exists() {
                        break;
                    }
                    if pp.last().is_some_and(|c| b").,;:".contains(c)) {
                        pp.pop();
                    }
                }
                // home ~/x, home 的 /x: the word before it another machine: its file, not looked for here (#79)
                if !strong && !p(&pp).exists() && !self.far_machine(word_before(&line[..i])) {
                    return self.proof_no(bb!("--proof 裡的檔案找不到：", pp, "（證據要是真的在的檔案；別台的寫 機器:/路徑）"));
                }
                ok = true;
                i = e;
            }
        }
        if !ok && !self.proof_more(&nf, &t) {
            // the cards on another machine: its attachments looked at there (KIT_PROOF_WEAK, task_far)
            if env("KIT_TASKS_HERE").is_empty() && (!self.ton.is_empty() || !self.sh.office_get("tasks").is_empty()) {
                self.pweak = true;
            } else if !self.proof_att(&t) && !self.proof_said() {
                return self.proof_no(bb!("只寫一句話不算驗證：", PROOF_HOW));
            }
        }
        Ok(())
    }
    /// proof_att T : T names a file attached to this card (a --page's file name, a --shot's; with or without its extension, 5 or
    /// more characters; #79)
    fn proof_att(&self, t: &[u8]) -> bool {
        let d = crate::nf::read(self.td.join(format!("{}.tsv", n10(&self.p1)))).unwrap_or_default();
        let hit = lines(&d).any(|l| {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let x = fd(&f, 4);
            let nm = match fd(&f, 1) {
                b"page" if !(x.starts_with(b"http://") || x.starts_with(b"https://")) => x.rsplit(|&c| c == b'/' || c == b'\\').next().unwrap_or(x),
                b"shot" => x.splitn(3, |&c| c == b'-').nth(2).unwrap_or(x), // <time>-<K or say>-<its name>
                _ => return false,
            };
            let stem = &nm[..nm.iter().rposition(|&c| c == b'.').unwrap_or(nm.len())];
            [nm, stem].iter().any(|w| w.len() >= 5 && index_of(t, w).is_some())
        });
        hit
    }
    /// the other evidence proof_ev takes (#79 action 29): a --shot, a GitHub run id (run 48309121273), <machine>:<path>, a version and
    /// 出版/released, a page's file name (agent-page), an answered question's id (decisions.log). T: PF with its fullwidth punctuation spaces
    fn proof_more(&self, pf: &[u8], t: &[u8]) -> bool {
        let dg = |x: &[u8], i: usize| -> usize { x[i.min(x.len())..].iter().take_while(|c| c.is_ascii_digit()).count() };
        let pw = |c: u8| c.is_ascii_alphanumeric() || b"._-".contains(&c);
        if !self.shots.is_empty() {
            return true;
        }
        // (稿|draft|wiki_verify)[ #:]*[0-9]{3,6}: a draft in the wiki's queue, read there by its number (#693: 170 such in 14 days);
        // a drawing in its own (30 of 84 refused in a day), a question tried on a teacher (試問 15108), a PR said without its #
        if numbered(pf, &["稿", "draft", "wiki_verify", "drawing", "drawing_check", "drawing_view", "圖", "試問"], 3..=6)
            // (#693, 12/31: 40 of three days' 149, the library's own words for the same numbers)
            || numbered(pf, &["單號", "新單", "整理單", "重存成", "重存為", "重存", "重送為", "重送", "放行", "退回"], 4..=6) || asked_of(pf) || numbered(pf, &["PR"], 1..=6) {
            return true;
        }
        // (#492) a file by its path from the folder this runs in: pages/684/todo.md
        if t.split(|&c| is_space(c)).any(|w| w.iter().any(|c| b"/\\".contains(c)) && p(w).is_file()) {
            return true;
        }
        for i in 0..pf.len() {
            // [Rr]un[ #:]*[0-9]{8,}
            if pf[i..].starts_with(b"run") || pf[i..].starts_with(b"Run") {
                let j = i + 3 + pf[i + 3..].iter().take_while(|c| b" #:".contains(c)).count();
                if dg(pf, j) >= 8 {
                    return true;
                }
            }
            // [A-Za-z0-9_-]:(~/|[A-Za-z0-9._-]+/)
            if pf[i] == b':' && i > 0 && (pf[i - 1].is_ascii_alphanumeric() || b"_-".contains(&pf[i - 1])) {
                let r = &pf[i + 1..];
                let w = r.iter().take_while(|&&c| pw(c)).count();
                if r.starts_with(b"~/") || (w > 0 && r.get(w) == Some(&b'/')) {
                    return true;
                }
            }
        }
        // ([0-9]+\.[0-9]+\.[0-9]+|v[0-9]+\.[0-9]+) and 出版|發布|發佈|release (any case)
        let ver = (0..pf.len()).any(|i| {
            let a = dg(pf, i);
            if a > 0 && pf.get(i + a) == Some(&b'.') {
                let b = dg(pf, i + a + 1);
                if b > 0 && pf.get(i + a + 1 + b) == Some(&b'.') && dg(pf, i + a + b + 2) > 0 {
                    return true;
                }
            }
            let v = if pf[i] == b'v' { dg(pf, i + 1) } else { 0 };
            v > 0 && pf.get(i + 1 + v) == Some(&b'.') && dg(pf, i + v + 2) > 0
        });
        let lo = pf.to_ascii_lowercase();
        if ver && ["出版", "發布", "發佈", "release"].iter().any(|w| lo.windows(w.len()).any(|x| x == w.as_bytes())) {
            return true;
        }
        // [^[:space:]/()]+\.html? : a page's file name in some tab's folder
        let dir = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/herdr-app/mods/agent-page/.pages");
        let tabs: Vec<PathBuf> = crate::nf::read_dir(&dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|x| x.is_dir()).collect()).unwrap_or_default();
        for run in t.split(|&c| is_space(c) || b"/()".contains(&c)) {
            if let Some(q) = (1..run.len()).rev().find(|&q| run[q..].starts_with(b".htm")) {
                let e = if run.get(q + 4) == Some(&b'l') { q + 5 } else { q + 4 };
                if tabs.iter().any(|d| d.join(p(&run[..e])).is_file()) {
                    return true;
                }
            }
        }
        // [A-Za-z0-9][A-Za-z0-9._-]{2,} : an answered question's id
        let ws: Vec<&[u8]> = pf.split(|&c| !pw(c)).filter_map(|r| r.iter().position(u8::is_ascii_alphanumeric).map(|s| &r[s..])).filter(|w| w.len() >= 3).collect();
        let d = crate::nf::read(self.sh.conf.join("decisions.log")).unwrap_or_default();
        !ws.is_empty() && lines(&d).any(|l| l.split(|&c| c == b'\t').nth(1).is_some_and(|x| ws.contains(&x)))
    }
    /// task_proof : TPF, TPFULL (a commit CI here knows red or running: said)
    fn task_proof(&self) -> R<(B, B)> {
        self.proof_blank()?;
        let e = self.td.join("events.tsv");
        if e.is_file() {
            let ev = crate::nf::read(&e).unwrap_or_default();
            let (mut g, mut b) = (false, B::new());
            for sh in said_green(&self.pf) {
                // its state now, from the newest word on it (ci or scratch): a rerun after red is running; after green, still green
                let mut st: &[u8] = b"";
                for l in lines(&ev) {
                    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                    if matches!(fd(&f, 1), b"ci" | b"scratch") && crate::awk::index(fd(&f, 2), &sh) == 1 {
                        match fd(&f, 3) {
                            b"ok" => st = b"ok",
                            b"fail" => st = b"fail",
                            b"queued" | b"running" if st != b"ok" => st = b"run",
                            _ => {}
                        }
                    }
                }
                let sep: &[u8] = if b.is_empty() { b"" } else { "、".as_bytes() };
                match st {
                    b"ok" => g = true,
                    b"fail" => b = bb!(b, sep, sh, " CI 是紅的"),
                    b"run" => b = bb!(b, sep, sh, " CI 還在跑（等它：--wait ci:", sh, "）"),
                    _ => {}
                }
            }
            if !g && !b.is_empty() {
                self.proof_no(bb!("還不能標做完：", b, "；綠了再標"))?;
            }
        }
        self.task_text(&self.pf, PEND_MAX, true)
    }
    /// task_why : a drop's reason, long and plain enough
    fn task_why(&self) -> R<()> {
        if blank(&self.wy) {
            return die("usage", bb!("收掉要寫原因：kit task act N K drop --why \"為什麼不做\"；", DROP_HOW));
        }
        if why_left(&self.wy).len() < 10 {
            return die("usage", bb!("原因太短或太空泛：「", self.wy, "」。", DROP_HOW));
        }
        Ok(())
    }

    // ---------- kit task say ----------
    fn say_cmd(&mut self) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        let (tx, sf) = self.task_text(&self.w1, TASK_MAX, true)?;
        let kind = self.kind.clone();
        if self.open {
            let mut dn = false;
            for l in lines(&self.data()) {
                let (f, ok) = fields(l);
                if ok && (f[1] == b"done" || (f[1] == b"set" && fd(&f, 5) == b"state")) {
                    dn = f[1] == b"done" || f[4] == b"done";
                }
            }
            if dn {
                put(false, b"done\n");
                return Ok(());
            }
        }
        if self.mine {
            let c = crate::nf::read(&self.tf).unwrap_or_default();
            let on = lines(&c).any(|l| l.split(|&b| b == b'\t').skip(2).take(2).any(|f| !f.is_empty() && (f == &self.hagent[..] || f == &self.htab[..])));
            if !on {
                return die("not_found", bb!("這格不在任務 #", self.tn, " 上"));
            }
        }
        if !matches!(kind.as_slice(), b"reply" | b"fyi" | b"notice" | b"note" | b"hc") {
            return die("usage", bb!("--kind 只能是 reply、fyi、notice、note、hc：", kind));
        }
        // (#150 action 31, t10v on 8d21ec0) --pass／--fail is a reviewing tab's own line: not kit's notice, a note, an hc copy or
        // the patrol's (its key, or its 巡邏： as review_met reads it)
        if self.rvsaid.is_some() && (matches!(kind.as_slice(), b"notice" | b"note" | b"hc") || env("TASK_KEY").ends_with(b":patrol") || tx.starts_with("巡邏：".as_bytes()) || (tx.starts_with(b"[") && has(&tx, "] 巡邏：".as_bytes()))) {
            return die("usage", "--pass／--fail 只用在審查的格自己說的一句（--kind reply 或 fyi），不配 notice、note、hc，也不用在巡邏的話裡".as_bytes().to_vec());
        }
        // (#300) a decision, or a progress update: the mark kept with the message (its 7th field), the card's top lists them
        let (mark, dk) = self.say_mark()?;
        let mut tl: Vec<B> = Vec::new();
        for x in self.to.split(|&c| c == b',') {
            if !x.is_empty() && !tl.iter().any(|y| y == x) {
                tl.push(x.to_vec());
            }
        }
        let mut to = tl.join(&b","[..]);
        for x in &tl {
            Self::who_or_die(x)?;
        }
        let (kx, sys) = (kind.as_slice(), matches!(kind.as_slice(), b"notice" | b"note" | b"hc"));
        // (#927, #1362) Match --answers to the waiting action before resolving --to or a default.
        // A held reply stays on the card, including the page normally sent before the text.
        let mut ask = Vec::new();
        let mut held = false;
        if kx == b"reply" && !self.ans.is_empty() && !as_bash() {
            let card = self.card();
            let ks: Vec<&[u8]> = self.ans.split(|&c| c == b',').collect();
            for (j, ..) in self.task_open() {
                if !ks.contains(&&n(j)[..]) {
                    continue;
                }
                let Some((ag, tab)) = card.act_people(j).into_iter().next() else { continue };
                if crate::card::unbound_management(&ag, &tab) || self.sh.management_redirect(&ag).is_some() || self.sh.management_redirect(&tab).is_some() {
                    held = true;
                    self.warn(bb!("行動 #", n(j), " 管理格尚未確認交接，回覆和附件只留在卡上"));
                    continue;
                }
                let t = if !tab.is_empty() { tab } else { self.atab(&ag).unwrap_or_default() };
                if !t.is_empty() {
                    ask.push(t);
                }
            }
            if held {
                to.clear();
                ask.clear(); // One message and its attachments cannot be split across recipients.
            }
        }
        if !held && kx != b"hc" {
            for x in &tl {
                self.reach_or_die(x, false)?;
            }
        }
        let mut uq = false;
        if !held && self.hagent.is_empty() && self.htab.is_empty() && !sys && !tx.starts_with("巡邏：".as_bytes()) {
            uq = true;
            if to.is_empty() {
                let t2 = self.tabs().1.into_iter().next().unwrap_or_default();
                to = if !t2.1.is_empty() { t2.1 } else { t2.0 };
                if to.is_empty() {
                    to = self.sh.boss().0;
                }
            }
        }
        self.add(kx, &tx, &to, None, &mark)?; // kept first: a send that fails keeps it
        self.task_full(&bb!("上一則的全文：", sf), "1500")?;
        self.task_shots(b"say")?;
        if kx != b"notice" {
            let mut v = self.pg.clone();
            v.extend(self.page_find(&tx));
            let mut o: Vec<B> = Vec::new();
            for x in v {
                if x.iter().any(|&c| !is_space(c)) && !o.contains(&x) {
                    o.push(x);
                }
            }
            o.truncate(4);
            self.pg = o;
        }
        for x in self.pg.clone() {
            if x.starts_with(b"http://") || x.starts_with(b"https://") {
                self.add(b"page", &x, b"", None, b"")?;
            } else if mach_path(&x) {
                let k = self.page_keep(&x);
                self.add(b"page", after_colon(&x), before_colon(&x), None, &k)?;
            } else if !x.is_empty() {
                let k = self.page_keep(&x);
                self.add(b"page", &x, b"", None, &k)?;
            }
        }
        if let Some((d, _)) = self.shin.take() {
            let _ = crate::nf::remove_dir_all(d);
        }
        if kx == b"reply" {
            self.ask_met(&tx, &to, held);
        }
        let key = {
            let tk = env("TASK_KEY");
            if !tk.is_empty() {
                tk
            } else {
                bb!("task:", self.tn, ":", n(self.tt), ":", n(self.data().iter().filter(|&&c| c == b'\n').count()))
            }
        };
        let o0 = self.task_open();
        if kx == b"reply" && !as_bash() && !self.htab.is_empty() {
            self.said_to = to.split(|&c| c == b',').filter(|x| !x.is_empty()).filter_map(|x| self.say_tab(x)).collect();
        }
        let mut rv = if matches!(kx, b"notice" | b"note") || key.ends_with(b":patrol") {
            B::new()
        } else if kx == b"hc" {
            self.review_met(&tx, &to.clone(), &[to.clone()])
        } else {
            let sp = if self.hagent.is_empty() { self.htab.clone() } else { self.hagent.clone() };
            match self.rvsaid.clone() {
                Some((k, ok)) => self.review_said(&k, ok, &tx, &sp, &[self.htab.clone(), self.hagent.clone()]),
                None => self.review_met(&tx, &sp, &[self.htab.clone(), self.hagent.clone()]),
            }
        };
        if let (Some((k, _)), false) = (self.rvsaid.clone(), self.unv.is_empty()) {
            if rv.starts_with("記下審查：".as_bytes()) || rv.starts_with(PASSED_BEFORE.as_bytes()) {
                rv.extend_from_slice(&self.unverified_acts(&k, &o0)?);
            } else {
                rv.extend_from_slice("\n（沒記成審查，--unverified 的項目也沒記成行動）".as_bytes());
            }
        }
        let (mut sent, mut fail, mut tabs, mut fb) = (Vec::<B>::new(), false, Vec::<B>::new(), B::new());
        let mut slow: Vec<B> = Vec::new(); // (#1149) of sent: the ones it is kept for
        if !sys {
            let (ch, took) = self.tabs();
            if !to.is_empty() {
                for x in to.split(|&c| c == b',').filter(|x| !x.is_empty()) {
                    if let Some(t) = self.say_tab(x) {
                        tabs.push(t);
                    } else if !uq && !as_bash() {
                        fail = true;
                        self.warn(bb!("沒送到 ", x, "：找不到它的格子（話已經記在任務 #", self.tn, " 了）"));
                    }
                }
            } else {
                // (#492) not every tab that ever took it: the ones still at it (Card::say_to)
                for (t, a) in self.card().say_to(self.sh.now()) {
                    if !t.is_empty() {
                        tabs.push(t);
                    } else if let Some(t) = self.atab(&a) {
                        tabs.push(t);
                    }
                }
            }
            // (#492) no one took it: the tab that opened it, never the supervisor (60 words in 3 days went to boss that way);
            // the one who spoke is told to take it
            if to.is_empty() && took.is_empty() {
                let d = self.data();
                let first = lines(&d).find_map(|l| {
                    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                    (digits(fd(&f, 0)) && fd(&f, 1) == b"new").then(|| fd(&f, 3).to_vec())
                });
                let t = first.unwrap_or_default();
                if !t.is_empty() && t != self.htab && !self.sh.tab_gone(&t) {
                    tabs = vec![t];
                } else {
                    self.warn(bb!("沒人接任務 #", self.tn, "，這則只記在卡上、沒送給誰；要接就 kit task take ", self.tn, "，要給誰看就加 --to"));
                }
            }
            // (#743 12/20: an action to each of 50 cells; each report went to the one that spoke last, which answered it
            // wasn't theirs, and on down the line) a crowded card: a reply goes to the one who opened it
            // (#1149 12/30: t8 opened #888 for jay on 12/22 and did nothing on it since: 83 of its replies a day started a turn there
            // that did nothing) while it is on it still: opened in the last day, or say_to's reasons (Card::at_it)
            let crowded = self.card().crowded();
            let asked = held || (to.is_empty() && !ask.is_empty());
            if asked {
                tabs = ask;
            }
            if to.is_empty() && kx == b"reply" && crowded && !asked {
                let d = self.data();
                let first = lines(&d).find_map(|l| {
                    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                    (digits(fd(&f, 0)) && fd(&f, 1) == b"new").then(|| (fd(&f, 3).to_vec(), crate::awk::num(fd(&f, 0)) as i64))
                });
                let now = self.sh.now();
                let here = |t: &B| lines(&d).any(|l| {
                    let (f, ok) = fields(l);
                    ok && f[1] != b"notice" && f[3] == t.as_slice() && now - (crate::awk::num(f[0]) as i64) < 86400
                });
                if let Some((t, _)) = first.filter(|(t, at)| !t.is_empty() && *t != self.htab && !self.sh.tab_gone(t) && (now - at < 86400 || here(t) || self.card().at_it(now).iter().any(|x| x.0 == *t))) {
                    tabs.push(t);
                }
            }
            if to.is_empty() && kx == b"reply" && !tx.starts_with("巡邏：".as_bytes()) && !crowded && !asked {
                // the one who said something last on the card (not this tab)
                let d = self.data();
                let (mut w, mut mine, mut wat): (Option<(B, B)>, usize, i64) = (None, 0, 0);
                for l in lines(&d) {
                    let (f, ok) = fields(l);
                    if ok && (f[1] == b"reply" || f[1] == b"fyi") {
                        if (!self.htab.is_empty() && f[3] == self.htab.as_slice()) || (self.htab.is_empty() && !self.hagent.is_empty() && f[2] == self.hagent.as_slice()) {
                            mine += 1;
                        } else {
                            (w, mine, wat) = (Some((f[3].to_vec(), f[2].to_vec())), 0, crate::awk::num(f[0]) as i64);
                        }
                    }
                }
                // (#492) one who spoke more than a day ago is done with it (a reviewer of 12/13 got 12/14's words)
                if wat < self.sh.now() - 86400 {
                    w = None;
                }
                // (#150, 12/14 #276: a reviewer of a setup there hours before got a page meant for the card) one this tab
                // answered already (it spoke after it, before this word) is not told again
                if mine > 1 {
                    w = None;
                }
                let (wt, wa) = w.unwrap_or_default();
                let t = if !wt.is_empty() { Some(wt) } else if !wa.is_empty() { self.atab(&wa) } else { None };
                if let Some(t) = t.filter(|t| !t.is_empty()) {
                    tabs.push(t);
                }
            }
            if to.is_empty() {
                let c = self.card();
                tabs.retain(|t| !c.let_go(t));
            }
            let mut seen = std::collections::HashSet::new();
            // (#492) a tab that ended is not sent to (its words went on to boss); one named with --to still is (then it says it wasn't)
            let named = !to.is_empty();
            tabs = tabs.into_iter().filter(|t| t.iter().any(|&c| !is_space(c)) && *t != self.htab && (named || !self.sh.tab_gone(t)) && seen.insert(t.clone())).collect();
            // (#253 12/16: t4yj wrote 「[#nook #311] 回 t18…」 and t7bb read the tag twice) words headed by the card's tag: sent with it once,
            // 【進度】／【決定】 in front too
            let tg = bb!(self.tag(&ch), " ");
            let tx = tx.strip_prefix(&tg[..]).map(|s| s.to_vec()).unwrap_or_else(|| tx.to_vec());
            // (#1149) said by a cell to no one by name, asking nothing: 7 in 10 of the turns it started did nothing. Not a verdict that
            // woke no one (rv says what came of it), nor to one that asked this cell and had no answer yet
            // (12/26: mcp_task's MARK has 給過 in it, so each word a cell with no terminal said was taken for a verdict; 87 a day)
            let own = tx.strip_prefix(crate::mcp_task::MARK.as_bytes()).unwrap_or(&tx);
            let quiet = to.is_empty() && matches!(kx, b"reply" | b"fyi") && !asked && !took.is_empty() && !self.htab.is_empty() && !key.ends_with(b":patrol") && !wants(own) && (has(&rv, " → 叫醒 ".as_bytes()) || self.rvsaid.is_none() && !verdict(own));
            let owes = if quiet { self.asked_me() } else { Vec::new() };
            // (#1149, 12/26: 30 of the 78 要改 said to a cell at work reached it 5 to 15 minutes later, it went on with what was
            // refused) a review that did not pass, said to the one it is of: now
            let refused = !self.said_to.is_empty() && self.sh.approver_any(&self.htab) && refuses(&tx);
            for t in tabs.clone() {
                let mut soon = refused && self.said_to.contains(&t);
                let mut x = bb!(dk.1, tx);
                if uq {
                    x = if self.dec { bb!("站長決定（決定 #", dk.0, "）：", tx) } else { bb!("站長問：", dk.1, tx, "（回：kit task say ", self.tn, self.task_on(&t), " --kind reply '…'）") };
                }
                // (#1149) the action of it that waited for this verdict, its own wake kept for later (ev.rs told)
                if let Some(p) = rv.strip_prefix("記下審查：".as_bytes()).filter(|_| self.said_to.contains(&t)) {
                    let rk = bb!("review:", p.split(|&c| c == b' ').next().unwrap_or(b""));
                    let at = self.sh.addr_here(&t);
                    let w: Vec<B> = o0.iter().filter(|a| a.2.starts_with(&rk) && self.sh.addr_here(&self.atab(&a.1).unwrap_or_else(|| a.1.clone())) == at).map(|a| bb!("#", n(a.0))).collect();
                    if !w.is_empty() {
                        x = bb!(x, "（你的行動 ", w.join("、".as_bytes()), " 等的就是這個審查）");
                        soon = true; // (it is sent in place of that wake, which is one sent now)
                    }
                }
                if kx == b"fyi" && !(has(&x, "？".as_bytes()) || has(&x, b"?") || has(&x, "不用回".as_bytes())) {
                    x = bb!(x, "（通知，不用回）");
                }
                if !self.pg.is_empty() && far_tab(&t) {
                    for k in self.pg.clone() {
                        if k.is_empty() || k.starts_with(b"http://") || k.starts_with(b"https://") || mach_path(&k) {
                            continue;
                        }
                        let (ok, j, _) = self.sh.hc_put(&t, &k, false);
                        if ok {
                            let pth = str_of(b"path", &j);
                            if !pth.is_empty() {
                                x = bb!(x, "（說明頁 ", last_part(&k), " 在你那台：", pth, "）");
                            }
                        }
                    }
                }
                if quiet && !owes.contains(&t) && crate::later::add(self.sh, &t, &bb!(self.tag(&ch), " ", self.who_me(), "：", x), &key) {
                    slow.push(t.clone());
                    sent.push(t);
                } else if self.hc_here() && self.sh.tell_tier(if uq || soon { "now" } else { tell_tier_env() }, &t, &bb!(self.tag(&ch), " ", x), Some(&key), None) {
                    sent.push(t);
                } else {
                    fail = true;
                    self.warn(bb!(if self.sh.root_cell(&t) { bb!(t, " 不收訊息") } else { bb!("沒送到 ", t) }, "（話已經記在任務 #", self.tn, " 了）"));
                    if !uq {
                        self.to_boss(&t, &bb!(self.tag(&ch), " ", x), &key)?;
                        if !to.is_empty() && kind == b"reply" && !as_bash() && self.hc_here() && !self.sh.tab_gone(&t) {
                            self.owed(&t, &tx);
                        }
                    }
                }
            }
            if uq && sent.is_empty() {
                let (ob, ok) = self.sh.boss();
                if ok && ob != to {
                    if let Some(t) = self.sh.agent_tab(&ob) {
                        if t != self.htab && self.hc_here() {
                            let m = bb!(self.tag(&ch), " 站長問：", tx, "（", to, " 沒收到，請你回或轉給人；回：kit task say ", self.tn, self.task_on(&t), " --kind reply '…'）");
                            if self.sh.tell_tier("now", &t, &m, Some(&bb!(key, ":boss")), None) {
                                self.notice(&bb!("沒送到 ", to, "，改送主管 ", ob, "（", t, "）"), &ob)?;
                                fb = ob;
                            }
                        }
                    }
                }
            }
        }
        let mut aa: Option<(B, i64)> = None;
        // (#1127) not one a cell reading pages wrote (mcp-task's reply): its send refuses reviewers and root, its words asked them here
        // (#693) nor an answer given to a meeting: 「請 X 先看」 there is what it proposes, five such actions in a night were dropped
        if !held && matches!(kx, b"reply" | b"fyi") && !tx.starts_with(crate::mcp_task::MARK.as_bytes()) && !(kx == b"reply" && self.meet_open().is_some()) {
            aa = self.say_act(&tx, &sent);
        }
        if self.json {
            let to_arr = {
                let mut o = b"[".to_vec();
                for (i, t) in sent.iter().enumerate() {
                    if i > 0 {
                        o.extend_from_slice(b", ");
                    }
                    o.extend_from_slice(&json_s(t));
                }
                o.push(b']');
                o
            };
            let aj = match &aa {
                Some((a, k)) => bb!("{\"agent\": ", json_s(a), ", \"k\": ", n(k), "}"),
                None => b"null".to_vec(),
            };
            // (#300) only when marked: decision (its number), health
            let mk = if self.dec { bb!(", \"decision\": ", dk.0) } else if !self.hlt.is_empty() { bb!(", \"health\": ", json_s(&self.hlt)) } else { B::new() };
            self.out_json(bb!("{\"id\": ", self.tn, ", \"kind\": ", json_s(kx), ", \"sent\": ", if !sent.is_empty() && !fail { "true" } else { "false" }, ", \"to\": ", to_arr, ", \"asked\": ", if uq { json_s(&to) } else { b"null".to_vec() }, ", \"auto_act\": ", aj, mk, "}"));
        } else if uq {
            let m = if !sent.is_empty() { bb!("送給 ", to, " 了，等 ", to, " 回") } else { bb!("沒送到 ", to, "（", if !tabs.is_empty() { "hc 沒收" } else { "它沒有格子" }, "）") };
            self.say(bb!("記在任務 #", self.tn, " 了", dk.2, "，", m, if fb.is_empty() { B::new() } else { bb!("，改送主管 ", fb) }));
        } else {
            let m = if sys && kx != b"hc" && !to.is_empty() && !as_bash() {
                bb!("（只記在卡上，沒有送給 ", to, "；要送用 --kind fyi）")
            } else if sent.is_empty() {
                B::new()
            } else {
                let now: Vec<B> = sent.iter().filter(|t| !slow.contains(t)).cloned().collect();
                let a = if now.is_empty() { B::new() } else { bb!("（送給 ", now.join("、".as_bytes()), "）") };
                let b = if slow.is_empty() { B::new() } else { bb!("（", slow.join("、".as_bytes()), " 工作時順便看到，最晚約一小時；要它馬上看就加 --to）") };
                bb!(a, b)
            };
            self.say(bb!("記在任務 #", self.tn, " 了", dk.2, m));
        }
        if !self.json && !rv.is_empty() {
            self.say(rv);
        }
        if !self.json {
            if let Some((a, k)) = aa {
                self.say(bb!("（已補給 ", a, " 的行動 #", n(k), "）"));
            }
        }
        Ok(())
    }
    /// (#300) kit task say's mark: (the 7th field: "decision [K]" or "update <health>", empty: none; (this decision's number,
    /// what the message sent says first, what is said here after 記在任務 #N 了)); --replaces K: a decision on this card that
    /// still holds
    fn say_mark(&self) -> R<(B, (B, B, B))> {
        if self.hlt == b"?" {
            return die("usage", "--update 要給 --health on-track|at-risk|off-track（正常、有風險、偏離）".into());
        }
        if self.dec && !self.hlt.is_empty() {
            return die("usage", "一則話只能是決定（--decision）或進度更新（--update），不能兩個都是".into());
        }
        if !self.hlt.is_empty() {
            let w = crate::card::health(&self.hlt).map_or("", |h| h.2);
            return Ok((bb!("update ", self.hlt), (B::new(), bb!("【進度：", w, "】"), bb!("，是進度更新（", w, "）"))));
        }
        if !self.dec {
            return Ok((B::new(), (B::new(), B::new(), B::new())));
        }
        let c = Card::from_bytes(&self.tn, &self.data());
        let d = c.decisions();
        let k = n(d.len() + 1);
        if self.rpl.is_empty() {
            return Ok((b"decision".to_vec(), (k.clone(), bb!("【決定 #", k, "】"), bb!("，是決定 #", k))));
        }
        let r = n10(&self.rpl) as usize;
        match d.get(r.wrapping_sub(1)) {
            None => die("not_found", bb!("任務 #", self.tn, " 沒有決定 #", self.rpl, "（有 ", n(d.len()), " 則；kit task show ", self.tn, " 看）")),
            Some(x) if x.by > 0 => die("usage", bb!("決定 #", self.rpl, " 已經被 #", n(x.by), " 取代了：要改就 --replaces ", n(x.by))),
            Some(x) if x.undone => die("usage", bb!("決定 #", self.rpl, " 是站長的回答，已經收回了：不用取代")),
            // (#300-7) jay's decision: only jay replaces it (a tab asks again: a question on the card, jay's answer the new one)
            Some(x) if (!self.hagent.is_empty() || !self.htab.is_empty()) && c.dec_owner(x) => die(
                "usage",
                bb!("決定 #", self.rpl, " 是站長定的，只有站長能取代：要改就掛題問他（kit pending add --task ", self.tn, " \"要你決定：…\" --choice …），他答了就是新的決定"),
            ),
            Some(_) => Ok((bb!("decision ", self.rpl), (k.clone(), bb!("【決定 #", k, "，取代 #", self.rpl, "】"), bb!("，是決定 #", k, "（取代 #", self.rpl, "）")))),
        }
    }
    /// task_on TAB : " --on <this machine>" for a tab on another machine
    fn task_on(&self, t: &[u8]) -> B {
        let m = self.sh.office_get("machine");
        if far_tab(t) && !m.is_empty() {
            bb!(" --on ", m)
        } else {
            B::new()
        }
    }
    /// page_find TEXT : the pages its words name (說明頁 <name>), 4 at most
    fn page_find(&self, tx: &[u8]) -> Vec<B> {
        let dir = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/herdr-app/mods/agent-page/.pages");
        if !dir.is_dir() {
            return Vec::new();
        }
        let mk = "說明頁".as_bytes();
        let mut names: Vec<B> = Vec::new();
        let mut st: &[u8] = tx;
        while let Some(pz) = index_of(st, mk) {
            st = &st[pz + mk.len()..];
            let mut t = st;
            loop {
                if t.is_empty() {
                    break;
                }
                if t[0] == b' ' || t[0] == b':' {
                    t = &t[1..];
                } else if ["「", "〈", "：", "　"].iter().any(|x| t.starts_with(x.as_bytes())) {
                    t = &t[3..];
                } else {
                    break;
                }
            }
            let mut o = B::new();
            while !t.is_empty() {
                if b" ),".contains(&t[0]) || ["」", "〉", "）", "，", "、", "。", "「", "　"].iter().any(|x| t.starts_with(x.as_bytes())) {
                    break;
                }
                o.push(t[0]);
                t = &t[1..];
            }
            if o.ends_with(b".html") {
                o.truncate(o.len() - 5);
            } else if o.ends_with(b".htm") {
                o.truncate(o.len() - 4);
            }
            if o.len() >= 4 {
                names.push(o);
            }
        }
        let mut out: Vec<B> = Vec::new();
        let mut subs: Vec<PathBuf> = crate::nf::read_dir(&dir).map(|r| r.filter_map(|e| e.ok()).filter(|e| !e.file_name().as_encoded_bytes().starts_with(b".")).map(|e| e.path()).collect()).unwrap_or_default();
        subs.sort();
        for nm in names {
            let mut hits: Vec<B> = Vec::new();
            for d in &subs {
                let Ok(r) = crate::nf::read_dir(d) else { continue };
                for e in r.filter_map(|e| e.ok()) {
                    let f = e.file_name().into_encoded_bytes();
                    if f.starts_with(b".") {
                        continue;
                    }
                    // *NAME*.htm*
                    if let Some(i) = index_of(&f, &nm) {
                        if index_of(&f[i + nm.len()..], b".htm").is_some() && e.path().is_file() {
                            hits.push(pb(&e.path()));
                        }
                    }
                }
            }
            hits.sort();
            for h in hits {
                if !out.contains(&h) {
                    out.push(h);
                }
            }
        }
        out.truncate(4);
        out
    }
    /// ask_near NAME : the questions, agents and tabs here whose name is near it, the 3 nearest, 、 between
    fn ask_near(&self, k: &[u8]) -> B {
        let mut c: Vec<B> = crate::nf::read_dir(&self.pd)
            .map(|r| r.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).map(|e| e.file_name().into_encoded_bytes()).filter(|f| !f.starts_with(b".") && !f.ends_with(b".tmp")).collect())
            .unwrap_or_default();
        c.extend(self.sh.ask_agents().split(|&c| c == b' ').map(|x| x.to_vec()));
        c.extend(crate::nf::read_dir(self.sh.conf.join("tabs")).map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().into_encoded_bytes()).filter(|f| !f.starts_with(b".")).collect::<Vec<_>>()).unwrap_or_default());
        let mut seen = std::collections::HashSet::new();
        let mut v: Vec<(i64, B)> = Vec::new();
        for x in c {
            if !x.iter().any(|&c| !is_space(c)) || !seen.insert(x.clone()) || x == k {
                continue;
            }
            let mut m = x.iter().zip(k.iter()).take_while(|(a, b)| a == b).count() as i64;
            if x.len() > 2 && (has(&x, k) || has(k, &x)) {
                m += 10;
            }
            if m >= 3 {
                v.push((m, x));
            }
        }
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        v.into_iter().take(3).map(|x| x.1).collect::<Vec<_>>().join("、".as_bytes())
    }
    /// task_ask_met TO : this tab replied: its actions here waiting ask:<it> met (--answers K: those; else --to the one waiting: its
    /// actions), or progress on each (#152 action 64)
    fn ask_met(&self, tx: &[u8], to: &[u8], held: bool) {
        let d = self.data();
        let mut w: std::collections::BTreeMap<i64, B> = Default::default();
        // each action's owner (its --agent, else the tab that wrote it), each open wait's (text, agent, tab)
        let (mut o, mut wa): (Vec<B>, std::collections::BTreeMap<i64, (B, B, B)>) = (vec![B::new()], Default::default());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            let e = fd(&f, 5);
            let jj = k0(pbar(e, 1));
            if f[1] == b"act" {
                let x = after_bar(e);
                o.push(if x.is_empty() { f[3].to_vec() } else { x.to_vec() });
            } else if f[1] == b"give" {
                let j = jj.unwrap_or(0);
                if j >= 0 && (j as usize) < o.len() {
                    o[j as usize] = pbar(e, 2).to_vec();
                }
            }
            let Some(j) = jj else { continue };
            if f[1] == b"wait" {
                w.insert(j, f[4].strip_prefix(b"ask:").map(|x| x.to_vec()).unwrap_or_default());
                wa.insert(j, (f[4].to_vec(), f[2].to_vec(), f[3].to_vec()));
            } else if f[1] == b"met" || f[1] == b"actdone" {
                w.remove(&j);
                wa.remove(&j);
            }
        }
        let tl: Vec<&[u8]> = to.split(|&c| c == b',').collect();
        let tw = |c: &[u8]| tl.iter().any(|t| cell_same(c, t));
        let mut seen: Vec<B> = Vec::new();
        for x in w.into_values() {
            if crate::card::ask_me(&x, &self.hagent, &self.htab, &self.sh.this_machine()) && !seen.contains(&x) {
                seen.push(x);
            }
        }
        for k in seen {
            let note: B = if !held && tx.len() <= 200 { tx.to_vec() } else { "回覆在卡上".into() };
            let mut ws = self.ans.clone();
            if ws.is_empty() && !to.is_empty() {
                // (--to the one waiting: its answer)
                let mut v: Vec<B> = Vec::new();
                for (j, (x, a, b)) in &wa {
                    if *j >= 1 && (*j as usize) < o.len() && *x == bb!("ask:", k) && (tw(a) || tw(b) || tw(&o[*j as usize])) {
                        v.push(n(*j));
                    }
                }
                ws = v.join(&b","[..]);
            }
            if !ws.is_empty() {
                let mut opt = ev::opt(&[("KIT_EVENT_CARD", &self.tn), ("KIT_EVENT_ACTS", &ws)]);
                opt.card_only = held;
                self.event_run(&[b"ask", &k, b"answered", b"--note", &note], &opt);
            } else {
                self.event(&[b"ask", &k, b"progress", b"--note", &note], &[("KIT_EVENT_CARD", &self.tn), ("KIT_EVENT_PROG", b"1")]);
            }
        }
    }
    /// what a say (or an act K done --proof) has to do with a review: a pass taken back is recorded, a 給過 or 要改 only written in
    /// the words is not (#150 action 41: --pass|--fail K is; 570 of 570 in a week were said so): the line that says how
    fn review_met(&self, tx: &[u8], speaker: &[u8], who: &[B]) -> B {
        self.review_read(tx, speaker, who, false).0
    }
    /// review_met's work; DRY: nothing recorded (kit task act K done reads its --proof first). -> (the line to say, refused for
    /// its sha: a 給過 of a file's earlier sent version, or of a file changed since it was sent, #275; a sha nothing here waits
    /// for at all is not refused: the reviewer marking its own 「審 <sha>」 done says it, other reviews waiting on the card)
    fn review_read(&self, tx: &[u8], speaker: &[u8], who: &[B], dry: bool) -> (B, bool) {
        let o: Vec<(i64, B, B, B)> = self.task_open().into_iter().filter(|x| x.2.starts_with(b"review:")).collect();
        let (back, ks) = self.taken_back(tx, speaker, who, &o, b"", dry);
        // (t1h on 60e34c3e) 「<old> 收回，<new> 給過」: the new one's word too
        if !ks.is_empty() && !o.iter().any(|x| x.2.get(7..).is_some_and(|w| !ks.iter().any(|k| k == w) && (explicit_ok(tx, w) || explicit_fail(tx, w)))) {
            return (back, false);
        }
        let (m, bad) = self.review_word(tx, speaker, who, &o);
        (if back.is_empty() || m.is_empty() { bb!(back, m) } else { bb!(back, "\n", m) }, bad)
    }
    /// how a verdict on K is said so that it counts
    fn flag_how(&self, k: &[u8]) -> B {
        let k: B = if k.len() >= 40 { k.to_vec() } else { "<完整 sha>".into() };
        bb!("kit task say ", self.tn, " \"…\" --pass ", k, "（要改用 --fail）")
    }
    /// (#1203) the passes on this card its reviewer's words take back, whether or not an action waits: 「K 要改」, or took_back's; 7
    /// letters of K do (fewer than for a pass: one read wrong only asks for the review again); not in a question or the patrol's words.
    /// One named with 收回 and 給過 and not read as taken back: said so, never silent (t9: 4 of the 5 on #1195 were). BUT: the sha --pass|--fail speaks of, not read here. -> what to say, which
    fn taken_back(&self, tx: &[u8], speaker: &[u8], who: &[B], o: &[(i64, B, B, B)], but: &[u8], dry: bool) -> (B, Vec<B>) {
        let ask = ["嗎", "？", "?"].iter().any(|w| has(tx, w.as_bytes())) || tx.starts_with("巡邏：".as_bytes()) || has(tx, "] 巡邏：".as_bytes());
        let (mut m, mut ks): (Vec<B>, Vec<B>) = (Vec::new(), Vec::new());
        if ask || as_bash() {
            return (B::new(), ks);
        }
        let t = s(&no_quoted(tx)).replace("撤回", "收回");
        let all = s(tx).replace("撤回", "收回");
        for (k, _) in passed(&self.data()) {
            let k39 = &k[..k.len().min(39)];
            if ks.contains(&k) || k.eq_ignore_ascii_case(but) || explicit_ok(tx, k39) {
                continue;
            }
            // (#1150 action 162) the words first: reviewer_ok reads the whole card, and a pass is one of dozens on a big one
            // (8 MB, 2800 actions: 6 to 12 seconds of each kit task say and act K done)
            let back = explicit(tx, k39, "要改") || head_is(tx, k39, "要改") || took_back(&t, &k);
            let unsure = !back && all.contains("收回") && all.contains("給過") && !not_back(&all) && !sha_at(&all, &k).is_empty() && !dry;
            if !(back || unsure) || !self.reviewer_ok(who, &k, o) {
                continue;
            }
            if back {
                m.push(self.review_rec(&k, b"fail", tx, speaker, who, o, dry).0);
                ks.push(k);
            } else {
                m.push(bb!("沒記成收回：", &k[..k.len().min(8)], " 在卡上還是審查 OK；要收回就寫「", &k[..k.len().min(8)], " 收回給過」，或加 --fail ", k, "；不是要收回就不用理"));
            }
        }
        m.retain(|x| !x.is_empty());
        m.dedup();
        (m.join(&b"\n"[..]), ks)
    }
    /// review_read's words on the reviews waited for (O): a reviewer's verdict there is not one (WORD_ONLY), unless its sha is wrong
    /// or its writer no approver, which is said instead. Nothing is recorded here
    fn review_word(&self, tx: &[u8], speaker: &[u8], who: &[B], o: &[(i64, B, B, B)]) -> (B, bool) {
        let none = (B::new(), false);
        let pat = "巡邏：".as_bytes();
        if o.is_empty() || no_verdict(tx) || tx.starts_with(pat) || (tx.starts_with(b"[") && has(tx, &bb!("] ", pat))) {
            return none;
        }
        let ws: Vec<&[u8]> = o.iter().flat_map(|x| x.2.get(7..).unwrap_or(b"").split(|&c| is_space(c))).filter(|w| !w.is_empty()).collect();
        let mut kk: Vec<&[u8]> = Vec::new();
        for w in tx.split(|c| !c.is_ascii_alphanumeric()) {
            let w = w.to_ascii_lowercase();
            if (7..=64).contains(&w.len()) && w.iter().all(u8::is_ascii_hexdigit) {
                for x in &ws {
                    if sha_hit(x, &w) && !kk.contains(x) {
                        kk.push(x);
                    }
                }
            }
        }
        for k in &kk {
            let ok = explicit_ok(tx, k) || head_is(tx, k, "給過");
            if ok || explicit_fail(tx, k) || head_is(tx, k, "要改") {
                return self.review_bar(k, ok, speaker, who, o).unwrap_or_else(|| (bb!(WORD_ONLY, self.flag_how(k)), false));
            }
        }
        // (#275) 「<sha> 給過」 of a sha no action here waits for (a sha has a digit): which is which said
        if let Some(g) = ok_shas(tx).into_iter().find(|g| g.iter().any(u8::is_ascii_digit) && !ws.iter().any(|x| sha_hit(x, g))) {
            return if self.reviewer_ok(who, ws[0], o) { self.sha_wrong(&g, o) } else { none };
        }
        // (#377) a reviewer's 「K 看過了，可以合」, 「給過」 of no sha: told too, the one who waits is not woken by it
        let k = kk.first().copied().unwrap_or(ws[0]);
        let said = ["給過", "通過", "可以", "要改", "沒過"].iter().any(|f| has(tx, f.as_bytes())) || tx.windows(4).any(|w| w.eq_ignore_ascii_case(b"lgtm"));
        if said && self.reviewer_ok(who, k, o) {
            return (bb!(WORD_ONLY, self.flag_how(if kk.len() == 1 { k } else { b"" })), false);
        }
        none
    }
    /// (#150-29) say --pass|--fail K (a whole sha): the review of an open action's review:<K>, the same whole sha, recorded as said
    fn review_said(&self, k: &[u8], ok: bool, tx: &[u8], speaker: &[u8], who: &[B]) -> B {
        // (#150 action 41) 「<old> 收回給過，這版可以」 --pass <new>: the old one taken back too
        let o: Vec<(i64, B, B, B)> = self.task_open().into_iter().filter(|x| x.2.starts_with(b"review:")).collect();
        let (back, _) = self.taken_back(tx, speaker, who, &o, k, false);
        let m = self.review_flag(k, ok, tx, speaker, who);
        if back.is_empty() || m.is_empty() { bb!(back, m) } else { bb!(back, "\n", m) }
    }
    fn review_flag(&self, k: &[u8], ok: bool, tx: &[u8], speaker: &[u8], who: &[B]) -> B {
        let o: Vec<(i64, B, B, B)> = self.task_open().into_iter().filter(|x| x.2.starts_with(b"review:")).collect();
        let ws: Vec<&[u8]> = o.iter().flat_map(|x| x.2.get(7..).unwrap_or(b"").split(|&c| is_space(c))).filter(|w| !w.is_empty()).collect();
        // (#1203) or a pass on this card taken back
        if ws.iter().any(|w| w.eq_ignore_ascii_case(k)) || (!ok && passed(&self.data()).iter().any(|x| x.0.eq_ignore_ascii_case(k))) {
            return self.review_rec(k, if ok { b"ok" } else { b"fail" }, tx, speaker, who, &o, false).0;
        }
        if let Some(w) = ws.iter().find(|w| k.starts_with(&w.to_ascii_lowercase())) {
            return bb!("沒記成審查：卡上等的是短的 review:", w, "，--pass／--fail 只對完整 sha：送審的格改等 kit task act ", self.tn, " <行動> --wait review:", k);
        }
        // (#693, six reviewer cells 12/19: 「不是卡上在等審的 sha（在等的：沒有）」 most times, the sender had not waited) an open
        // action given to the speaker that names K (「審 <K>…」): recorded all the same, by review_rec's reviewer and approver checks;
        // a wait the sender sets later is met from events.tsv (task_wait)
        let kl = k.to_ascii_lowercase();
        let mine = |a: &[u8]| {
            !a.is_empty() && who.iter().any(|w| !w.is_empty() && (w.as_slice() == a || self.sh.addr_here(w) == self.sh.addr_here(a) || self.atab(a).is_some_and(|t| self.sh.addr_here(&t) == self.sh.addr_here(w))))
        };
        let names = |x: &[u8]| hexes(x).any(|w| kl.starts_with(&w.to_ascii_lowercase()));
        // (t1h on 32778a21) with no wait, reviewer_ok's 「not the one waiting for it」 sees nothing: the 審 action written by the
        // speaker itself (an author on the approvers' list giving itself 審 <K>) is not one
        let d = self.data();
        let by: Vec<(B, B)> = lines(&d).filter_map(|l| {
            let (f, ok) = fields(l);
            (ok && f[1] == b"act").then(|| (f[2].to_vec(), f[3].to_vec()))
        }).collect();
        // (t10v on 018690fb) a line that names no writer (both empty: kit run outside a tab) is not another cell's
        let others = |j: i64| by.get((j - 1) as usize).is_some_and(|(a, t)| !(a.is_empty() && t.is_empty()) && !mine(a) && !mine(t));
        // (#693: 24 of the 41 not recorded in four days were marked done first, the pass said in the same minute) or done by the
        // speaker itself: one of its own to review (「審…」, given to it when done), who wrote it looked at all the same
        let mut did = Vec::new();
        let open = self.acts_of(&mut did);
        if did.iter().any(|x| mine(&x.1) && mine(&x.2) && others(x.0) && review_ask(&x.3) && names(&x.3)) || open.iter().any(|x| !x.1.is_empty() && mine(&x.1) && others(x.0) && names(&x.3)) {
            return self.review_rec(k, if ok { b"ok" } else { b"fail" }, tx, speaker, who, &o, false).0;
        }
        let all: Vec<&[u8]> = ws.iter().map(|w| &w[..w.len().min(8)]).collect();
        bb!(
            "沒記成審查：", &k[..8], "… 不是卡上在等審的 sha（在等的：", if all.is_empty() { "沒有".as_bytes().to_vec() } else { all.join("、".as_bytes()) }, "）",
            "。話照樣記在卡上、送出去了；要算審查：卡上要有派給你、寫了這個 sha 的「審 …」行動，或送審的格掛 --wait review:<完整 sha>"
        )
    }
    /// the tab of X, a name in kit task say --to: that agent's on this card, else its own
    fn say_tab(&self, x: &[u8]) -> Option<B> {
        self.tabs().1.into_iter().find(|(t, a)| a == x && !t.is_empty()).map(|(t, _)| t).or_else(|| self.atab(x)).filter(|t| !t.is_empty())
    }
    /// why SPEAKER's verdict on K (OK: a pass) does not count here: relayed, no reviewer, no approver of it, the file changed since; none: it does
    fn review_bar(&self, k: &[u8], ok: bool, speaker: &[u8], who: &[B], o: &[(i64, B, B, B)]) -> Option<(B, bool)> {
        if let Some(p) = std::env::var_os("KIT_PEER_RELAY") {
            return Some((bb!("沒記成審查：經 ", p.as_encoded_bytes(), " 代傳的格（", who.first().map_or(&b""[..], |w| w.as_slice()), "）說的不算審查（核准者要在自己那台或放卡那台說）"), false));
        }
        if !self.reviewer_ok(who, &k, &o) {
            // (#492) a tab the list names for something else: which (as not_approver says it)
            let no = self.not_approver(who, &k, &o);
            if !no.is_empty() {
                return Some((bb!("沒記成審查：", no), false));
            }
            // (#385) which tab said it (a cell on another machine: its address, not only its agent's name), and which of the two
            let tab = who.first().filter(|w| !w.is_empty() && w.as_slice() != speaker);
            let sp = match tab { Some(t) => bb!(t, "（", speaker, "）"), None => speaker.to_vec() };
            let rk = bb!("review:", k);
            let waits = o.iter().any(|x| x.2 == rk && who.iter().any(|w| !w.is_empty() && self.sh.addr_here(w) == self.sh.addr_here(&x.1)));
            return Some((if waits {
                bb!("沒記成審查：", sp, " 自己的行動在等這個審查（--wait review: 要掛在送審那格的行動上，不是派給審查格的「審…」）")
            } else {
                bb!("沒記成審查：", sp, " 不是審查的格（office.conf 的 reviewer=、reviewer.backup=，或核准名單上這個頻道的格；派到「審…」、綁成 reviewer 都不算）")
            }, false));
        }
        if ok {
            let no = self.not_approver(who, &k, &o);
            if !no.is_empty() {
                return Some((bb!("沒記成審查：", no), false));
            }
            if let Some(m) = self.file_moved(&k, &o) {
                return Some((m, true));
            }
        }
        None
    }
    /// K, a sha an open action waits review: for, said RES (ok|fail): review_bar's checks, then kit event review
    #[allow(clippy::too_many_arguments)]
    fn review_rec(&self, k: &[u8], res: &[u8], tx: &[u8], speaker: &[u8], who: &[B], o: &[(i64, B, B, B)], dry: bool) -> (B, bool) {
        let back = passed(&self.data()).iter().any(|(s1, _)| crate::awk::index(s1, &k) == 1 || crate::awk::index(&k, s1) == 1);
        if back && (res == b"ok" || as_bash()) {
            // (#693 action 306) a second reviewer of the same version: what it did not look at is its own, no less to be done
            if !as_bash() && !dry && !self.unv.is_empty() {
                return self.review_bar(k, true, speaker, who, o).unwrap_or_else(|| (PASSED_BEFORE.into(), false));
            }
            return (B::new(), false);
        }
        if let Some(x) = self.review_bar(k, res == b"ok", speaker, who, o) {
            return x;
        }
        let was = if dry { Vec::new() } else { self.review_elsewhere(k) };
        // (who said it, not who writes it down: hc's words, one name, a tab or an agent)
        let by = match who {
            [t, a, ..] => (t.clone(), a.clone()),
            [x] => self.atab(x).map_or((x.clone(), B::new()), |t| (t, x.clone())),
            [] => Default::default(),
        };
        let eo = ev::opt(&[("QUIET", b"1"), ("KIT_EVENT_CARD", &self.tn), ("KIT_EVENT_FROM", speaker)]).said_by(by).told(self.said_to.clone());
        if dry || !self.event_run(&[b"review", &k, res, b"--note", &bb!(if back { TAKEN_BACK } else { "" }, office_cut(tx, 200))], &eo) {
            return (B::new(), false);
        }
        let rk = bb!("review:", k);
        let mut w: Vec<B> = o.iter().filter(|x| x.2 == rk).map(|x| bb!(if x.1.is_empty() { "你".as_bytes().to_vec() } else { x.1.clone() }, "（行動 ", n(x.0), "）")).collect();
        let now = if was.is_empty() { Vec::new() } else { self.review_elsewhere(k) };
        let still: Vec<B> = was.iter().filter(|x| now.contains(x)).cloned().collect();
        w.extend(was.into_iter().filter(|x| !now.contains(x)));
        let wake = if w.is_empty() && !still.is_empty() {
            bb!("（在等它的 ", still.join("、".as_bytes()), " 沒算到：說的格不能核准那張卡、或那邊送審的檔改過了）")
        } else if w.is_empty() { bb!("（卡上還沒有行動在等它：送審的格之後掛 --wait review:", k, " 會直接算到）") } else { bb!(" → 叫醒 ", w.join("、".as_bytes())) };
        if back {
            return (bb!("記下審查：", &k[..k.len().min(8)], " 收回給過，改成要改：卡上的審查 OK 不算了", if w.is_empty() { B::new() } else { wake }, "（要再審：開一項「審 ", &k[..k.len().min(8)], "」給審查的格，自己那項重新 --wait review:", k, "，等的是下一次結果）"), false);
        }
        let mut m = bb!("記下審查：", &k[..k.len().min(8)], " ", if res == b"ok" { "給過" } else { "要改" }, wake);
        if res != b"ok" {
            // (#305) a 要改 read wrong: what puts it right
            m.extend_from_slice(&bb!("\n（讀錯了、其實給過：被叫醒的格重新 kit task act ", self.tn, " <行動> --wait review:", if k.len() >= 40 { k.to_vec() } else { bb!("<", k, " 的完整 sha>") }, "，審查的格再說一次 ", self.flag_how(k), "）"));
        }
        // (t10v on b88faa6b) a file's sha256 passed by a channel's reviewer: kit cannot tell a ~/ci/bin script from a setup; the woken one should not read it as installable
        let su = self.sh.approvers_of(b"setup");
        if res == b"ok" && k.len() == 64 && !su.is_empty() && !su.iter().any(|x| who.iter().any(|w| !w.is_empty() && self.sh.addr_here(w) == self.sh.addr_here(x))) {
            m.extend_from_slice("\n（若這是 setup：還要 setup 的審查格在 ~/reviewer 給過，setup-install 才裝）".as_bytes());
        }
        (m, false)
    }
    /// (#703 M2, t1h 12/19: 「沒驗的項目沒人接」) a recorded review's --unverified items: an action each for the one who sent K
    /// (the owner of the action waiting review:K, else the writer of the 審 action naming it); the card is not closed with them open
    fn unverified_acts(&mut self, k: &[u8], o: &[(i64, B, B, B)]) -> R<B> {
        let rk = bb!("review:", k);
        let kl = k.to_ascii_lowercase();
        let names = |x: &[u8]| hexes(x).any(|w| kl.starts_with(&w.to_ascii_lowercase()));
        let d = self.data();
        let by: Vec<(B, B)> = lines(&d).filter_map(|l| {
            let (f, ok) = fields(l);
            (ok && f[1] == b"act").then(|| (f[2].to_vec(), f[3].to_vec()))
        }).collect();
        // (#282) who waits, or did until its run (or the first of two reviews) came in, for this commit sent it
        let ran: Vec<i64> = lines(&d).filter_map(|l| {
            let (f, ok) = fields(l);
            (ok && f[1] == b"wait" && f[4].strip_prefix(b"scratch:").or(f[4].strip_prefix(b"review:")).is_some_and(|x| x.eq_ignore_ascii_case(k))).then(|| k0(pbar(fd(&f, 5), 1))).flatten()
        }).collect();
        let sub = o.iter().find(|x| x.2 == rk && !x.1.is_empty()).or_else(|| o.iter().find(|x| ran.contains(&x.0) && !x.1.is_empty())).map(|x| x.1.clone()).or_else(|| {
            // (#1467) no role and not one of the card's: a program wrote it (the CI, as home/<user>), and no cell is there to do
            // these: the card's first tab still there does (#282: its first had ended weeks before)
            let ours = self.tabs().1;
            let first = || ours.iter().find(|c| c.0.is_empty() || !self.sh.ended(&c.0)).or(ours.first());
            o.iter().filter(|x| review_ask(&x.3) && names(&x.3)).find_map(|x| by.get((x.0 - 1) as usize).map(|(a, t)| match first() {
                Some(c) if a.is_empty() && !ours.iter().any(|y| y.0 == *t) => if c.0.is_empty() { c.1.clone() } else { c.0.clone() },
                _ if t.is_empty() => a.clone(),
                _ => t.clone(),
            }))
        }).unwrap_or_default();
        // (#693: 40 in 14 days word for word one of the same card's still open, the next sha's review saying it again) that one
        // stands, of this version now (t1h on a04343c9: done by what was seen of the old one, no one looks at the new)
        let (mut ks, mut had): (Vec<i64>, Vec<i64>) = Default::default();
        for u in self.unv.clone() {
            let open = self.task_open().into_iter().find(|x| x.1 == sub && unverified_of(&x.3).len() < x.3.len() && nw(unverified_of(&x.3)) == nw(&u));
            if let Some(x) = open {
                let tx = bb!("沒驗（審 ", &k[..8], " 時說）：", u);
                if x.3 != tx {
                    self.add(b"retext", &tx, &n(x.0), None, b"")?;
                }
                had.push(x.0);
                continue;
            }
            ks.push(self.add_act(&bb!("沒驗（審 ", &k[..8], " 時說）：", u), &bb!("|", sub))?);
        }
        let list = |v: &[i64]| v.iter().map(|k| bb!("#", n(*k))).collect::<Vec<_>>().join("、".as_bytes());
        let was = if had.is_empty() { B::new() } else { bb!("\n沒驗的 ", n(had.len() as i64), " 項卡上已經有、還沒做完，不另開，改成驗這一版：行動 ", list(&had)) };
        if ks.is_empty() {
            return Ok(was);
        }
        let (a, z) = (ks.first().copied().unwrap_or(0), ks.last().copied().unwrap_or(0));
        let r = if a == z {
            bb!("#", n(a))
        } else if z - a + 1 == ks.len() as i64 {
            bb!("#", n(a), "–#", n(z))
        } else {
            // (another cell's landed in between: not theirs too)
            list(&ks)
        };
        // (t1h on f0e03527 ②) no one waits for it and no 審 action names it: said, so they are given to someone
        let to = if sub.is_empty() { bb!("，還沒派給誰（卡上沒有行動在等這個審查）：kit task act ", self.tn, " <行動> --agent <送審的格>") } else { bb!("，派給 ", sub) };
        Ok(bb!("\n沒驗的 ", n(ks.len() as i64), " 項記成行動 ", r, to, "：做完（或說明為什麼不用）才收得了卡", was))
    }
    /// (#275) the file sent for review K (its sent line's <machine>:<path>, this machine's) is not K now: why its 給過 is refused;
    /// none: the same, not kept, another machine's, or gone (nothing to read it by: K itself stands)
    fn file_moved(&self, k: &[u8], o: &[(i64, B, B, B)]) -> Option<B> {
        let d = self.data();
        let loc = lines(&d).filter_map(|l| {
            let (f, ok) = fields(l);
            (ok && f[1] == b"set" && fd(&f, 5) == b"sent" && crate::awk::words(f[4]).first().is_some_and(|x| *x == k) && !fd(&f, 6).is_empty()).then(|| fd(&f, 6).to_vec())
        }).last()?;
        let i = loc.iter().position(|&c| c == b':')?;
        let (m, path) = (&loc[..i], &loc[i + 1..]);
        if self.sh.addr_here(&bb!(m, "/x")) != b"x" {
            return None;
        }
        let fh = std::fs::metadata(p(path)).ok().filter(|m| m.is_file()).and_then(|_| crate::nf::File::open(p(path)).ok())?;
        let h = sha256_of(fh);
        let now = &h[..h.len().min(64)];
        if now.len() != 64 || now == k {
            return None;
        }
        let j = o.iter().find(|x| x.2.get(7..) == Some(k)).map(|x| n(x.0)).unwrap_or_else(|| "<行動>".as_bytes().to_vec());
        Some(bb!("沒記成審查：", last_part(path), " 送審後改過了：送審時 sha256 ", &k[..8], "…，現在 ", &now[..8], "…。給過的是送審時那版，不是現在這版；送審的格重送（kit task act ", self.tn, " ", j, " --wait review:", path, "），審查的格看過新版再說 ", self.flag_how(now)))
    }
    /// (#275) G, a sha said 給過, is none an open action waits review: for: which waits for which, and when G was sent before
    /// (a version the file had then), that it changed since; how to put it right. -> (that, G an earlier sent version of a file:
    /// a 給過 of what is no longer there, refused in act K done --proof too)
    fn sha_wrong(&self, g: &[u8], o: &[(i64, B, B, B)]) -> (B, bool) {
        let d = self.data();
        let g8 = &g[..g.len().min(8)];
        // each review key an action of O waited for before, or a file O waits for was sent with: G an old one of them. One another
        // action waited for is not (#954: the card had two files in review, and the one 給過 was read as the other's old version)
        let (mut old, mut name): (Vec<B>, Vec<(B, B)>) = (Vec::new(), Vec::new());
        let mut sent: Vec<(B, B)> = Vec::new(); // (key, <machine>:<path>)
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"wait" {
                let j = fd(&f, 5).split(|&c| c == b'|').next().unwrap_or(b"");
                if let Some(x) = f[4].strip_prefix(b"review:").filter(|_| o.iter().any(|y| n(y.0) == j)) {
                    old.push(x.to_vec());
                }
            } else if f[1] == b"set" && fd(&f, 5) == b"sent" {
                let x = crate::awk::words(f[4]).first().map(|x| x.to_vec()).unwrap_or_default();
                if let Some(i) = fd(&f, 6).iter().position(|&c| c == b':') {
                    name.push((x.clone(), last_part(&fd(&f, 6)[i + 1..]).to_vec()));
                    sent.push((x, fd(&f, 6).to_vec()));
                }
            }
        }
        let now = |p: &[u8]| sent.iter().any(|y| y.1 == p && o.iter().any(|x| x.2.get(7..) == Some(&y.0)));
        old.extend(sent.iter().filter(|y| now(&y.1)).map(|y| y.0.clone()));
        let mut w: Vec<B> = Vec::new();
        for x in o {
            let k = x.2.get(7..).unwrap_or(b"");
            let nm = name.iter().rev().find(|y| y.0 == k).map(|y| bb!("，", y.1, " 送審時的 sha256")).unwrap_or_default();
            w.push(bb!("行動 #", n(x.0), " 等 ", &k[..k.len().min(8)], nm));
        }
        // (#275-8, t1h; #150-38) 8 to 15 of a waited full sha (file sha256 or commit): it is that one, too short to count; say so, not "nothing waits"
        if g.len() < 16 {
            if let Some(x) = o.iter().find(|x| x.2.get(7..).is_some_and(|k| k.len() >= 40 && k.starts_with(g))) {
                let k = x.2.get(7..).unwrap_or(b"");
                let what: &[u8] = if k.len() == 64 { "檔的 sha256 開頭，但檔案 sha".as_bytes() } else { "commit sha 開頭，但完整 sha".as_bytes() };
                return (bb!("沒記成審查：", g, " 是行動 #", n(x.0), " 等審的", what, " 要整串：", self.flag_how(k)), false);
            }
        }
        let k0 = o[0].2.get(7..).unwrap_or(b"");
        let k8 = &k0[..k0.len().min(8)];
        let was = old.iter().filter(|x| x.as_slice() != k0 && sha_hit(x, g)).map(|x| x.len() == 64).max();
        let j = n(o[0].0);
        let m = bb!(
            "沒記成審查：給過的 ", g8, " 對不上卡上在等審的 sha（", w.join("；".as_bytes()), "）。",
            if was.is_some() { bb!(g8, " 是之前送審的那版，之後改了、重送成 ", k8, "。") } else { B::new() },
            if k0.len() == 64 {
                bb!("審的是現在這版：看過再說 ", self.flag_how(k0), "；給過的那版才對：送審的格把檔案弄回那版重送（kit task act ", self.tn, " ", j, " --wait review:<檔>）")
            } else {
                bb!("審的是 ", k8, "：看過再說 ", self.flag_how(k0), "；要審的其實是 ", g8, "：送審的格重送（kit task act ", self.tn, " ", j, " --wait review:", if g.len() == 40 { g.to_vec() } else { bb!("<", g8, " 的完整 sha>") }, "）")
            }
        );
        (m, was == Some(true))
    }
    /// (#585 action 48) K is a setup's file sha256: a whole sha256 an action on the card (act, give) names with 「setup NNN」
    fn setup_sha(&self, k: &[u8]) -> bool {
        k.len() == 64 && lines(&self.data()).any(|l| {
            let (f, ok) = fields(l);
            ok && (f[1] == b"act" || f[1] == b"give") && has(fd(&f, 4), k) && names_setup(fd(&f, 4))
        })
    }
    /// (#152) who may say on the card that review K passed or not, once office.conf names a reviewer: it, reviewer.backup=, or
    /// a tab the approvers' list names for the card's channel (setup for a file's sha256); never the one whose open action
    /// waits for that review (its author, or one passing on another's word). No reviewer= set: anyone, as before.
    fn reviewer_ok(&self, who: &[B], k: &[u8], o: &[(i64, B, B, B)]) -> bool {
        // (#297 action 289, t10v) a tab another machine carried (peer.rs): no review of its counts
        std::env::var_os("KIT_PEER_RELAY").is_none() && self.reviewer_is(who, k, o)
    }
    /// reviewer_ok of a review said before, not by who runs this
    fn reviewer_is(&self, who: &[B], k: &[u8], o: &[(i64, B, B, B)]) -> bool {
        let rv = self.sh.office_get("reviewer");
        if rv.is_empty() {
            return true;
        }
        // (#385, t10v) the whole address, as here (home/t1y is not a t1y of this machine): not cell_same's name after the /
        let same = |x: &[u8]| !x.is_empty() && who.iter().any(|w| !w.is_empty() && self.sh.addr_here(w) == self.sh.addr_here(x));
        let rk = bb!("review:", k);
        if o.iter().any(|x| x.2 == rk && same(&x.1)) {
            return false;
        }
        // (#585 action 48) a setup's sha256 (the card names it with 「setup NNN」): only who setup-install takes, the list's setup
        // tabs (833: the #nook reviewer's line handing it on was read as 要改, and setup's reviewer's 給過 then found no wait)
        let su = self.sh.approvers_of(b"setup");
        if !su.is_empty() && self.setup_sha(k) {
            return su.iter().any(|x| same(x));
        }
        let mut ok = vec![rv, self.sh.office_get("reviewer.backup")];
        let tabs: Vec<B> = ok.iter().filter_map(|x| self.atab(x)).collect();
        ok.extend(tabs);
        // (#385, #492 part 0, t1h/t10v) and the tabs the approvers' list names for this card's channel (a file's sha256: setup too, #492
        // action 68: ~/ci/bin's scripts are the channel's reviewer's, ci-first; setup-install and install-hold are the gates), any
        // role but server-root; never who a 「審…」 action is given to: a role (kit tab bind takes any name) is for sending, not approving
        ok.extend(self.sh.approvers_of(&self.chan()));
        if k.len() == 64 {
            ok.extend(self.sh.approvers_of(b"setup"));
        }
        ok.iter().any(|x| same(x))
    }
    /// (#1150 action 35) why the review RES (ok|fail) of K that TAB (its agent AG) said before, on whatever card, or with kit event
    /// review, is none for this card: the checks of review_rec, with this card's channel; "": it counts
    fn review_not_here(&self, tab: &[u8], ag: &[u8], res: &[u8], k: &[u8], o: &[(i64, B, B, B)]) -> B {
        let who = [tab.to_vec(), ag.to_vec()];
        let is = self.reviewer_is(&who, k, o);
        let no = if is && res != b"ok" { B::new() } else { self.not_approver(&who, k, o) };
        // (no tab: with a list or a reviewer named, no one's; its agent's name alone could be any cell's)
        if is && no.is_empty() && (!tab.is_empty() || ag.is_empty()) {
            no
        } else if tab.is_empty() {
            "不知道是哪一格說的".into()
        } else if no.is_empty() {
            bb!(tab, " 不是這張卡的審查格")
        } else {
            no
        }
    }
    /// (#1150 action 37) why this cell's own word that K passed or not (kit event review, kit task set reviewed) is no review here
    fn review_no(&self, res: &[u8], k: &[u8]) -> B {
        if let Some(p) = std::env::var_os("KIT_PEER_RELAY") {
            return bb!("經 ", p.as_encoded_bytes(), " 代傳的格說的不算");
        }
        let o: Vec<(i64, B, B, B)> = self.task_open().into_iter().filter(|x| x.2.starts_with(b"review:")).collect();
        // (a sha cut short: as each whole one waited for that begins with it, else one's own is not seen as one's own)
        let mut ks: Vec<&[u8]> = o.iter().map(|x| &x.2[7..]).filter(|w| w.starts_with(k)).collect();
        if ks.is_empty() {
            ks.push(k);
        }
        ks.iter().map(|k| self.review_not_here(&self.htab, &self.hagent, res, k, &o)).find(|w| !w.is_empty()).unwrap_or_default()
    }
    /// (#385) why WHO's pass of K does not count by the list of who may approve what, office.conf approvers=[MACHINE:]FILE, each line
    /// 「<machine>/<tab> <role> <what>,<what>」: what = a card's channel, or setup (a file's whole sha256). Not set, or nobody listed
    /// for what this is: "", as before. Keeps a wrong cell out by mistake, not one that lies about its name (a cell names itself).
    fn not_approver(&self, who: &[B], k: &[u8], o: &[(i64, B, B, B)]) -> B {
        let at = self.sh.office_get("approvers");
        if at.is_empty() {
            return B::new();
        }
        let copy = self.sh.conf.join("cache/approvers");
        let (m, f) = match at.iter().position(|&c| c == b':') {
            Some(p) => (&at[..p], &at[p + 1..]),
            None => (&b""[..], &at[..]),
        };
        let mine = self.sh.this_machine();
        let d = if m.is_empty() || m == mine.as_slice() {
            crate::nf::read(std::path::Path::new(&*s(f))).ok()
        } else {
            let (ok, out, _) = self.sh.hc(&[b"file", b"read", b"--on", m, f]);
            if ok && !out.is_empty() {
                self.sh.keep_approvers(&out);
                Some(out)
            } else {
                crate::nf::read(&copy).ok()
            }
        };
        let Some(d) = d else {
            return bb!("讀不到核准清單 ", at, "，也沒有上次的副本：等讀得到再說一次 ", self.flag_how(k));
        };
        // server-root's third column is which channels' installs it takes (sh.rs routes by it), never what it may approve (#385)
        let rows: Vec<Vec<&[u8]>> = lines(&d).map(crate::awk::words).filter(|w| w.len() >= 3 && !w[0].starts_with(b"#") && w[1] != b"server-root").collect();
        // old channel names (channel.X.to=) read as the new one on both sides, as the routing does (t10v on 596a2b7)
        let mv = crate::sh::chan_moves(&self.sh.conf);
        let now = |c: &[u8]| crate::sh::chan_now(&mv, c);
        // a file's sha256: setup, or (#492 action 68) a ~/ci/bin script the card's channel's reviewer approves
        let what: Vec<B> = if self.setup_sha(k) {
            vec![b"setup".to_vec()]
        } else {
            [now(&self.chan()), if k.len() == 64 { b"setup".to_vec() } else { B::new() }].into_iter().filter(|x| !x.is_empty()).collect()
        };
        let may = |w: &[&[u8]]| w[2].split(|&c| c == b',').any(|x| what.contains(&now(x)));
        if what.is_empty() || !rows.iter().any(|w| may(w)) {
            return B::new();
        }
        // the whole 「machine/tab」, never the name or a part of it
        let full = |x: &B| if x.is_empty() || far_tab(x) { x.clone() } else { bb!(mine, "/", what.iter().find_map(|w| self.sh.agent_tab_in(x, w)).unwrap_or_else(|| x.clone())) };
        let me = who.iter().find(|x| !x.is_empty()).map(full).unwrap_or_default();
        let Some(r) = rows.iter().find(|w| w[0] == me.as_slice()) else {
            return bb!(me, " 不在核准清單（", at, "）上");
        };
        if !may(r) {
            return bb!(me, " 在核准清單上只能核准 ", r[2], "，這件是 ", what.join(" 或 ".as_bytes()));
        }
        let rk = bb!("review:", k);
        let d = self.data();
        for x in o.iter().filter(|x| x.2 == rk) {
            let by = full(&x.1);
            if rows.iter().any(|w| w[0] == by.as_slice() && w[1] == r[1]) {
                return bb!("送審的 ", by, " 跟 ", me, " 是同一個角色（", r[1], "），要別的角色審");
            }
            // a listed cell's 要改 on this action stands until that cell passes it
            let last = lines(&d).map(|l| fields(l).0).filter(|f| fd(f, 1) == b"met" && fd(f, 5).split(|&c| c == b'|').next() == Some(&n(x.0)[..])).last();
            if let Some(f) = last.filter(|f| fd(f, 5).ends_with(b"|fail")) {
                let by = full(&fd(&f, 3).to_vec());
                if by != me && rows.iter().any(|w| w[0] == by.as_slice()) {
                    return bb!(by, " 在行動 ", n(x.0), " 說過要改，還沒收掉：要它自己說給過");
                }
            }
        }
        B::new()
    }
    /// task_say_act : what was said waits for or asks a cell (等 <它> 審|回、請 <它>、給 <它> 審) with no open action here: an action for it
    fn say_act(&self, tx: &[u8], sent: &[B]) -> Option<(B, i64)> {
        for a in said_names(&no_quoted(tx)) {
            let Some(a) = self.said_cell(a) else { continue };
            if cell_same(&a, &self.htab) || (!self.hagent.is_empty() && a == self.hagent) {
                continue;
            }
            let known = far_tab(&a)
                || self.atab(&a).is_some()
                || has(&bb!(" ", self.sh.ask_agents()), &bb!(" ", a, " "))
                || (a.starts_with(b"t") && a.get(1).is_some_and(u8::is_ascii_digit) && self.hc_here() && self.sh.hc(&[b"get", &a, b"--json"]).0);
            if !known {
                continue;
            }
            // (task_open read by bash's `IFS=TAB read -r k o w t`: empty fields fold, so o is the second one there)
            if self.task_open().iter().any(|(k, o, w, t)| {
                let kb = n(k);
                let parts: Vec<&[u8]> = [kb.as_slice(), o, w, t].into_iter().filter(|x| !x.is_empty()).collect();
                cell_same(parts.get(1).copied().unwrap_or(b""), &a)
            }) {
                continue;
            }
            let mut sub = Run::new(self.sh, true, true);
            sub.told = self.atab(&a).is_some_and(|t| sent.contains(&t));
            let args = vec![b"act".to_vec(), self.tn.clone(), office_cut(tx, 300), b"--agent".to_vec(), a.clone()];
            if sub.task(&args).is_err() {
                continue;
            }
            return Some((a, sub.nact));
        }
        None
    }

    /// (#693, 3 in the week to 12/25: given to a cell here long ended, then to the boss) a tab said without its machine, 「請 t2 看」, that is no
    /// cell here: the one cell of another machine by that name on this card, if there is just one; else (12/26 #1216: the card had
    /// none, a cell of far meant far's own) the one on the machine it was said from. Neither: None, and who said it is told now
    fn said_cell(&self, a: B) -> Option<B> {
        if as_bash() || a.first() != Some(&b't') || !a.get(1).is_some_and(u8::is_ascii_digit) || !self.hc_here() || self.sh.now_tab(&a) != a || !self.sh.ended(&a) {
            return Some(a);
        }
        let d = self.data();
        let end = bb!("/", a);
        let mut o: Vec<&[u8]> = lines(&d).flat_map(|l| { let f = fields(l).0; [fd(&f, 3), after_bar(fd(&f, 5))] }).filter(|x| x.len() > end.len() && x.ends_with(&end) && !x[..x.len() - end.len()].iter().any(|c| b"/,".contains(c))).collect();
        o.sort_unstable();
        o.dedup();
        if let [x] = o[..] {
            return Some(x.to_vec());
        }
        if far_tab(&self.htab) {
            let x = bb!(self.htab.split(|&c| c == b'/').next().unwrap_or_default(), end);
            if self.sh.hc(&[b"get", &x, b"--json"]).0 && !self.sh.ended(&x) {
                return Some(x);
            }
        }
        self.warn(bb!("話裡的 ", a, " 這台沒有（早結束了），沒幫你開行動：要派給別台的格就寫是哪台，kit task act ", self.tn, " \"要做什麼\" --agent <機器>/", a));
        None
    }

    /// Who did it, in a notice to another cell: the cell (home/t1d), not the agent's name (qt-app is a channel and a
    /// sidebar name too: #152 action 73, read as another cell). KIT_RS_AS_BASH: bash's (the agent first)
    fn who_me(&self) -> B {
        let bash = as_bash();
        let (a, b) = if bash { (&self.hagent, &self.htab) } else { (&self.htab, &self.hagent) };
        if !a.is_empty() { a.clone() } else if !b.is_empty() { b.clone() } else { "有人".into() }
    }

    // ---------- kit task act ----------
    fn act_cmd(&mut self) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        let nk = self.count_acts();
        // A management assignment must not follow a future registry change.
        // Resolve once for act, give and every before checking the actual recipient.
        if self.to == b"server-root" {
            let Some(tab) = self.sh.listed_in(&self.to, &self.chan()).filter(|t| crate::card::is_tab(t)) else {
                return die("usage", "核准名單無法確認唯一的 server-root 管理格，未更改派工或定期規則".into());
            };
            self.to = tab;
        }
        if !self.evy.is_empty() {
            return self.every_new();
        }
        if self.fresh {
            return die("usage", "--fresh 只跟 --every 一起用：定期的每一輪開始前先清那格的脈絡".into());
        }
        if !self.eta.is_empty() && self.wt.is_empty() {
            return usage();
        }
        if !self.wt.is_empty() {
            self.wait_spec()?;
            if self.wkind == b"act" {
                // act:#K: this card; the card and its action there
                if self.wkey.starts_with(b"#") {
                    self.wkey = bb!(self.tn, self.wkey);
                }
                let h = self.wkey.iter().position(|&c| c == b'#').unwrap_or(0);
                let (x, y) = (self.wkey[..h].to_vec(), self.wkey[h + 1..].to_vec());
                let f = self.td.join(format!("{}.tsv", s(&x)));
                let c = lines(&crate::nf::read(&f).unwrap_or_default()).filter(|l| {
                    let (f, ok) = fields(l);
                    ok && f[1] == b"act"
                }).count() as i64;
                if !f.is_file() || c < n10(&y) {
                    return die("not_found", bb!("等不到 act:", self.wkey, "：任務 #", x, " 沒有行動 #", y));
                }
                self.wait_far();
            }
            if self.wkind == b"ask" {
                let k = self.wkey.clone();
                if k.first() == Some(&b't') && k.get(1).is_some_and(u8::is_ascii_digit) && k.iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()) && !self.pd.join(p(&k)).exists() {
                    self.reach_or_die(&k, true)?;
                }
                let known = self.pd.join(p(&k)).exists()
                    || self.atab(&k).is_some()
                    || has(&bb!(" ", self.sh.ask_agents()), &bb!(" ", k, " "))
                    || (self.hc_here() && self.sh.hc(&[b"get", &k, b"--json"]).0);
                if !known {
                    let x = self.ask_near(&k);
                    let x = if x.is_empty() { x } else { bb!("是不是 ", x, "？") };
                    return die("usage", bb!("ask:", k, " 不是待答的題（kit pending），也不是叫得到的格或 agent：等不到。", x, "等站長答題先 kit pending add --id ", k, " 掛題；等別台的格寫 ask:機器/格子"));
                }
            }
        }
        let (np, p2, p3, dd) = (self.np, self.p2.clone(), self.p3.clone(), self.dd);
        let p2d = digits(&p2);
        let in_range = |v: &[u8]| v.len() <= 9 && n10(v) >= 1 && n10(v) <= nk;
        // (#927) --model, --account: with a new action, or one given (K --agent X); one there as it is: kit task set N claude #K
        if !(self.cmo.is_empty() && self.cac.is_empty()) && !dd && (np == 3 && (p3 == b"done" || p3 == b"drop") || !self.ntx.is_empty() || np == 2 && p2d && self.to.is_empty()) {
            return die("usage", bb!("要改一項已經有的行動用什麼 model、帳號：kit task set ", self.tn, " claude '#<行動>' --model … --account …"));
        }
        // (#693, t11: the action went to the other, its new words dropped and nothing said)
        if np == 2 && p2d && !dd && !self.ntx.is_empty() && !(self.to.is_empty() && self.aft.is_empty()) && !as_bash() {
            return die("usage", bb!("--text 不能跟 --agent、--after 一起，都沒有改：先 kit task act ", self.tn, " ", p2, " --text \"…\"，再下另一次"));
        }
        if np == 2 && !self.wt.is_empty() && !dd && p2d {
            // K --wait: on an action there
            if !self.aft.is_empty() || !self.to.is_empty() {
                return usage();
            }
            if !in_range(&p2) {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", p2));
            }
            let k = n10(&p2);
            if self.act_done(k) {
                return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
            }
            // (#583) a reviewer's action (as given now) waiting for review:: its own verdict, never its turn
            let to = self.task_open().into_iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or_default();
            if !as_bash() && self.wkind == b"review" && !to.is_empty() && (self.sh.is_reviewer(&to) || review_ask(&self.act_text(k)) && !self.mine_to(&to)) {
                return die("usage", bb!("行動 #", n(k), " 是請 ", to, " 審，不用等 review:（那是它自己要給的結果），沒有記等待；要等結果的是你自己那項。審查格自己要等別的審查，用 --wait act:<卡>#<行動>"));
            }
            self.wait_own(k)?;
            // (#693) --text with it: words that cannot be, before anything is changed; the words last (one that waits is not woken now)
            if !self.ntx.is_empty() {
                self.retext_ok(k)?;
            }
            self.task_wait(k)?;
            self.askwho(k)?;
            self.onwho();
            self.autotake(k)?;
            if !self.json {
                self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 等 ", self.wait_show(&bb!(self.wkind, ":", self.wkey)), self.wsay));
            }
            if !self.ntx.is_empty() {
                self.act_retext(k)?;
            } else if self.json {
                self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(k), "}"));
            }
        } else if np == 3 && (p3 == b"done" || p3 == b"drop") && !dd {
            self.act_done_cmd(nk)?;
        } else if np == 2 && !self.aft.is_empty() && self.wt.is_empty() && !dd && self.to.is_empty() && p2d {
            self.act_after(nk, &p2)?;
        } else if np == 2 && !self.to.is_empty() && self.wt.is_empty() && !dd && self.aft.is_empty() && p2d {
            // K --agent X: action K given to X
            if !in_range(&p2) {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", p2));
            }
            let k = n10(&p2);
            if self.act_done(k) {
                return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
            }
            let to = self.to.clone();
            self.owner_or_die(&to)?;
            Self::who_or_die(&to)?;
            self.reach_or_die(&to, false)?;
            self.shell_or_die(&to)?;
            let tx = self.act_text(k);
            // (#492) An ordinary successor keeps its actions. A different management
            // address always goes through the original assignment checks (#1362).
            let had = self.task_open().into_iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or_default();
            let moved_on = !had.is_empty() && self.sh.addr_here(&had) == self.sh.addr_here(&to);
            if !moved_on {
                self.blind_or_die(&to, &tx)?;
                self.root_or_die(&to, &tx)?;
            }
            self.boss_hop_or_die(&to, &tx)?;
            let far = if moved_on && blank(&self.wy) { B::new() } else { self.far_or_die(&to, &tx)? }; // (#1061: --why for the one that has it: kept)
            self.claude_or_die(&to)?;
            self.unqueue_act(k, &[bb!("task:", self.tn, ":act:", n(k))]);
            self.add(b"give", &tx, &bb!(n(k), "|", to), None, b"")?;
            self.far_note(&bb!("行動 #", n(k)), &to, &far)?;
            self.claude_set(&bb!("#", n(k)), &to)?;
            self.load_warn(&to);
            let ch = self.chan();
            let tag = self.tag(&ch);
            // (#693) why it is given on, when far_note has not said it: on the card, and to the one it is given to
            let why = if far.is_empty() && !blank(&self.wy) { bb!("（因為：", self.wy, "）") } else { B::new() };
            self.wake1(&to, b"", &bb!("行動 #", n(k), " 改給 ", to, why), &bb!(tag, " 行動 #", n(k), " 改給你了：", tx, far, why), &bb!("task:", self.tn, ":act:", n(k)))?;
            // (#693) the one that had it: not to go on with it (two cells did the same work), when it looks next
            let ht = if had.is_empty() || moved_on { B::new() } else { self.sh.agent_tab_in(&had, &ch).unwrap_or_else(|| self.sh.now_tab(&had)) };
            if !ht.is_empty() && !cell_same(&ht, &self.htab) && ht != self.wtab && !self.sh.root_cell(&ht) {
                self.sh.tell_tier("digest", &ht, &bb!(tag, " 行動 #", n(k), " 改給 ", to, " 了，你不用再做：", tx, why), Some(&bb!("task:", self.tn, ":gone:", n(k))), None);
            }
            if self.json {
                self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(k), ", \"agent\": ", json_s(&to), ", \"sent\": ", if self.wok { "true" } else { "false" }, "}"));
            } else {
                self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 改給 ", to, "：", tx, self.went(&self.wtab, self.wok)));
            }
        } else if !self.ntx.is_empty() {
            if !(np == 2 && !dd && p2d && self.wt.is_empty() && self.to.is_empty() && self.aft.is_empty()) {
                return usage();
            }
            if !in_range(&p2) {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", p2));
            }
            self.act_retext(n10(&p2))?;
        } else {
            self.act_new(nk)?;
        }
        Ok(())
    }

    /// (#300 action 4) TO given an action: the actions it has not done on every card not done, over 20 said (still given); none
    /// to oneself (who gives does not see how busy the other is)
    fn load_warn(&self, to: &[u8]) {
        if as_bash() || to.is_empty() || cell_same(to, &self.htab) || to == self.hagent.as_slice() {
            return;
        }
        // (#648) 暫停派工: a tab the patrol found at its usage limit (notes/stuck/limit-cards, only the patrol writes it)
        if let Some(c) = lines(&crate::nf::read(self.sh.conf.join("notes/stuck/limit-cards")).unwrap_or_default()).find_map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>().split_first().filter(|(t, _)| t.to_vec() == self.sh.addr_here(to)).map(|(_, c)| c.first().map(|c| c.to_vec()).unwrap_or_default())) {
            self.warn(bb!("提醒：", to, " 停在 Claude 用量上限（任務 #", c, "，暫停派工）：記下了，但它換帳號或額度回來前不會動；急的改派給別格"));
        }
        let no = crate::Kit::from_env().open_acts().iter().filter(|x| cell_same(if x.2 .0.is_empty() { &x.2 .1 } else { &x.2 .0 }, to)).count();
        if no > 20 {
            self.warn(bb!("提醒：", to, " 手上還有 ", n(no), " 件沒做完的行動；急的先 kit task set ", self.tn, " level 優先，或改派給別格"));
        }
    }
    /// --text's words, and action K's own: refused when they are the same, or only digits
    fn retext_ok(&mut self, k: i64) -> R<(B, B)> {
        let (tx, _) = self.task_text(&self.ntx.clone(), TASK_MAX, false)?;
        let old = self.act_text(k);
        if digits(&tx) || tx == old {
            return die("usage", bb!("行動 #", n(k), " 要改成的文字", if tx == old { "跟現在一樣" } else { "只有數字" }, "：", tx));
        }
        Ok((tx, old))
    }
    /// K --text TEXT: the words of action K are TEXT now (#377: a review's new sha took a drop and a new one); whose it is, told
    fn act_retext(&mut self, k: i64) -> R<()> {
        if self.act_done(k) {
            return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
        }
        let (tx, old) = self.retext_ok(k)?;
        let who = self.task_open().into_iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or_default();
        self.boss_hop_or_die(&who, &tx)?;
        self.add(b"retext", &tx, &n(k), None, b"")?;
        let nt = bb!("行動 #", n(k), " 改了文字，原本是：", old);
        self.wok = false;
        let (ag, w) = self.task_open().into_iter().find(|x| x.0 == k).map(|x| (x.1, x.2)).unwrap_or_default();
        if ag.is_empty() || ag == self.hagent || ag == self.htab {
            self.notice(&nt, b"")?;
        } else {
            let ch = self.chan();
            let m = bb!(self.tag(&ch), " 行動 #", n(k), " 改了文字，照新的做：", tx);
            // (#693, 12/25: a review of the old sha went on to its end, the new one queued behind it) one it may be at: now
            self.tier = if w.is_empty() { "now" } else { "" };
            let r = self.wake1(&ag, b"", &nt, &m, &bb!("task:", self.tn, ":act:", n(k)));
            self.tier = "";
            r?;
        }
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(k), ", \"sent\": ", if self.wok { "true" } else { "false" }, "}"));
        } else {
            self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 改成：", tx, if self.wok { bb!("（告訴 ", self.wtab, " 了）") } else { B::new() }));
        }
        Ok(())
    }
    /// K --after J: action K waits for J now (one it waited for dropped, #152 action 59)
    fn act_after(&mut self, nk: i64, p2: &[u8]) -> R<()> {
        if !(p2.len() <= 9 && n10(p2) >= 1 && n10(p2) <= nk) {
            return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", p2));
        }
        let k = n10(p2);
        if self.act_done(k) {
            return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
        }
        let mut j: Vec<i64> = Vec::new();
        for x in self.aft.clone() {
            if x.len() > 9 {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", x));
            }
            let v = n10(&x);
            if v == k {
                return die("usage", bb!("行動不能等自己（它是 #", n(v), "）"));
            }
            if v < 1 || v > nk {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", n(v)));
            }
            if !j.contains(&v) {
                j.push(v);
            }
        }
        let tx = self.act_text(k);
        let js = |sep: &str| j.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(sep);
        self.add(b"after", &tx, &bb!(n(k), "|", js(",")), None, b"")?;
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(k), "}"));
        } else {
            self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 改等 #", js("、#"), " 做完：", tx));
        }
        Ok(())
    }
    /// the actions not done that wait --after K (an after line applied)
    fn after_waiters(&self, k: i64) -> Vec<i64> {
        let d = self.data();
        let (mut a, mut dn): (Vec<B>, std::collections::HashSet<i64>) = (Vec::new(), Default::default());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            let e = fd(&f, 5);
            match f[1] {
                b"act" => a.push(pbar(e, 1).to_vec()),
                b"after" => {
                    if let Some(x) = k0(pbar(e, 1)).filter(|x| *x >= 1 && *x <= a.len() as i64) {
                        a[x as usize - 1] = pbar(e, 2).to_vec();
                    }
                }
                b"actdone" => {
                    if let Some(x) = k0(e) {
                        dn.insert(x);
                    }
                }
                _ => {}
            }
        }
        let kk = bb!(",", n(k), ",");
        (1..=a.len() as i64).filter(|j| !dn.contains(j) && has(&bb!(",", a[*j as usize - 1], ","), &kk)).collect()
    }
    /// (#152 action 71) the action kit added for TO from what this tab said in the last hour (say_act: an act line right after
    /// its reply, within seconds, its words), still open, waiting for nothing: this tab giving TO one itself (K) makes it a duplicate
    fn said_dup(&self, to: &[u8], k: i64) -> Option<i64> {
        let d = self.data();
        let now = self.sh.now();
        let (mut c, mut prev, mut auto) = (0i64, None::<(B, B, B, B)>, Vec::<i64>::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"act" {
                c += 1;
                let t = f[4];
                let said = prev.as_ref().is_some_and(|(ts, kd, tb, x)| {
                    (0..=5).contains(&(crate::awk::num(f[0]) as i64 - crate::awk::num(ts) as i64)) && matches!(kd.as_slice(), b"reply" | b"fyi") && tb.as_slice() == f[3] && !t.is_empty() && x.starts_with(&t[..t.len().min(60)])
                });
                if said && f[3] == self.htab.as_slice() && now - (crate::awk::num(f[0]) as i64) < 3600 {
                    auto.push(c);
                }
            }
            prev = Some((f[0].to_vec(), f[1].to_vec(), f[3].to_vec(), f[4].to_vec()));
        }
        self.task_open().into_iter().find(|(j, o, w, _)| *j != k && auto.contains(j) && w.is_empty() && cell_same(o, to)).map(|x| x.0)
    }
    /// (#385) the same review of the same cell asked twice (the first sha TX names): given 給過 already, or still open: refused,
    /// which one said (#297, #329: the second read it all again)
    fn review_twice(&self, tx: &[u8], to: &[u8]) -> R<()> {
        let sha = |x: &[u8]| -> Option<B> {
            let at = |w: &[u8]| w.as_ptr() as usize - x.as_ptr() as usize;
            let mut it = x.split(|c| !c.is_ascii_alphanumeric()).filter(|w| (7..=64).contains(&w.len()) && w.iter().all(u8::is_ascii_hexdigit) && w.iter().any(u8::is_ascii_digit));
            let w = it.next()?;
            // 「A..B」「A...B」: what is to be reviewed is the range's end (t1h)
            let e = at(w) + w.len();
            let w = match it.next() {
                Some(v) if x[e..].starts_with(b"..") && (at(v) == e + 2 || (at(v) == e + 3 && x[e..].starts_with(b"..."))) => v,
                _ => w,
            };
            Some(w.to_ascii_lowercase())
        };
        let Some(k) = sha(tx) else { return Ok(()) };
        let same = |x: &[u8]| x.starts_with(&k) || (x.len() >= 7 && k.starts_with(x));
        let to_tab = self.atab(to).unwrap_or_else(|| to.to_vec());
        let d = self.data();
        let k8 = &k[..k.len().min(8)];
        if passed(&d).iter().any(|(x, t)| same(x) && cell_same(t, &to_tab)) {
            return die("usage", bb!(to, " 已經給過 ", k8, " 了，不用再審（沒有開新的行動）。改過內容就寫新的 sha；要它另外看別的，行動不要用「審」開頭"));
        }
        if let Some(x) = self.task_open().into_iter().find(|x| review_ask(&x.3) && (cell_same(&x.1, &to_tab) || x.1 == to) && sha(&x.3).is_some_and(|y| same(&y))) {
            return die("usage", bb!("行動 #", n(x.0), " 已經請 ", to, " 審 ", k8, " 了（沒有開新的）；要補充就 kit task say ", self.tn, " \"…\" --to ", to));
        }
        Ok(())
    }
    fn act_new(&mut self, nk: i64) -> R<()> {
        let (np, p2, dd) = (self.np, self.p2.clone(), self.dd);
        if np >= 3 && !dd && digits(&p2) && !(p2.len() > 9 || n10(&p2) < 1 || n10(&p2) > nk) {
            let v = n(n10(&p2));
            return die("usage", bb!("行動 #", v, " 已經有了：kit task act ", self.tn, " ", v, " 後面只能接 done --proof \"跑了什麼、看到什麼\"、--wait 種類:鍵、--agent 格、--text \"新的文字\"；要開新行動，整句加引號"));
        }
        let (tx, _) = self.task_text(&self.w1, TASK_MAX, false)?;
        if digits(&tx) {
            if tx.len() <= 9 && n10(&tx) >= 1 && n10(&tx) <= nk {
                let v = n(n10(&tx));
                return die("usage", bb!("行動 #", v, " 已經有了：要標做完用 kit task act ", self.tn, " ", v, " done --proof \"跑了什麼、看到什麼\"；要等什麼用 --wait；真的要開內容是數字的行動，加引號以外的字"));
            }
            return die("usage", bb!("行動的內容只有數字（", tx, "）：任務 #", self.tn, " 沒有行動 #", tx, "；要開新行動，寫要做什麼"));
        }
        let to = self.to.clone();
        // (#492 行動 126, #693) a review sent by address to a reviewer that doesn't approve this card's channel (a setup's sha256:
        // that doesn't approve setups, #585 action 48): not sent, who does is said. Not moved by kit: of 5 days' 101 such, half
        // were meant so (its reading only, a part it knows); those say 意見 or --why. A program's (no tab): as given
        if !self.htab.is_empty() && self.wy.is_empty() && !has(&tx, "意見".as_bytes()) && (tx.starts_with("審".as_bytes()) || tx.starts_with("重審".as_bytes())) {
            // (~/ci/bin's scripts have a sha256 too, no setup's)
            let setup = names_setup(&tx) && !has(&tx, b"ci/bin/") && tx.split(|c| !c.is_ascii_alphanumeric()).any(|w| w.len() == 64 && w.iter().all(u8::is_ascii_hexdigit));
            let ch = if setup { b"setup".to_vec() } else { self.chan() };
            if let Some(t) = self.sh.reviewer_for(&to, &ch) {
                let what = if setup { "setup".into() } else { bb!("#", ch, " 的卡") };
                return die("usage", bb!(to, " 不核准 ", what, "（核准清單），它說給過也不算，沒有派。要核准：--agent ", t, "。就是要 ", to, " 看：加 --why \"為什麼找它\""));
            }
        }
        let far;
        if !to.is_empty() {
            self.owner_or_die(&to)?;
            self.boss_hop_or_die(&to, &tx)?;
            Self::who_or_die(&to)?;
            self.reach_or_die(&to, false)?;
            self.shell_or_die(&to)?;
            self.blind_or_die(&to, &tx)?;
            self.root_or_die(&to, &tx)?;
            far = self.far_or_die(&to, &tx)?;
        } else {
            far = self.me_far("還沒記")?; // (#1061) no --agent: its own
        }
        self.claude_or_die(if !to.is_empty() { &to } else if !self.hagent.is_empty() { &self.hagent } else { &self.htab })?;
        if !as_bash() && !to.is_empty() && !review_ask(&tx) && far.is_empty() {
            self.other_chan_warn(&to);
        }
        if !as_bash() && !to.is_empty() && review_ask(&tx) {
            self.review_twice(&tx, &to)?;
        }
        // (#583: "看 PR … <sha>" to a reviewer waited for review:<sha> too, the text not 審…)
        if !as_bash() && !to.is_empty() && (review_ask(&tx) && !self.mine_to(&to) || self.sh.is_reviewer(&to)) {
            if self.wt.starts_with(b"review:") {
                // (#314: it waited for its own verdict, so its cell never saw it as its turn)
                self.warn(bb!("這項是請 ", to, " 審，不用等 review:（那是它自己要給的結果），沒有記等待；要等結果的是你自己那項"));
                self.wt = B::new();
            }
        }
        let nk = self.count_acts(); // (again: the checks above ask hc, and take seconds)
        let mut k: Vec<i64> = Vec::new();
        for x in self.aft.clone() {
            if x.len() > 9 {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", x));
            }
            let v = n10(&x);
            if v == nk + 1 {
                return die("usage", bb!("行動不能等自己（它是 #", n(v), "）"));
            }
            if v < 1 || v > nk {
                return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", n(v)));
            }
            if !k.contains(&v) {
                k.push(v);
            }
        }
        let ks: B = k.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",").into_bytes();
        // said once it is written, with the number it got (another cell may add one in between): what comes before it, after it
        let mut late: Vec<(B, B)> = Vec::new();
        let t = nw(&tx);
        if !t.is_empty() {
            if let Some((j, o, _, _)) = self.task_open().into_iter().find(|x| nw(&x.3) == t) {
                self.warn(bb!("提醒：任務 #", self.tn, " 的行動 #", n(j), " 已經有了（", if o.is_empty() { "沒指定給誰".as_bytes().to_vec() } else { o }, " 的），一樣的事不用再開；還是記下了"));
            } else {
                // (#377 A: wording alike, not the same: the open ones listed, the most alike first)
                let mut l: Vec<(f64, i64, B)> = self.task_open().into_iter().map(|x| (like(&t, &nw(&x.3)), x.0, x.3)).filter(|x| x.0 >= 0.6).collect();
                l.sort_by(|a, b| b.0.total_cmp(&a.0));
                if !l.is_empty() {
                    let ls: Vec<B> = l.iter().take(3).map(|(_, j, x)| bb!("#", n(*j), "「", x, "」")).collect();
                    late.push((bb!("提醒：任務 #", self.tn, " 有字面相像、還沒做完的行動：", ls.join("、".as_bytes()), "；是同一件事就收掉新的這項（kit task act ", self.tn, " "), bb!(" drop --why \"跟 #", n(l[0].1), " 重複\"）；還是記下了")));
                }
            }
        }
        // (#385) a role more than one tab has (server-root: t2, root-herdr, root-qt-app): the card names the one picked for its
        // channel, else every tab bound to the role takes the action as its own
        let to = if self.sh.many_tabs(&to) { self.atab(&to).unwrap_or(to) } else { to };
        let nk = self.add_act(&tx, &bb!(ks, "|", to))? - 1;
        self.nact = nk + 1;
        let who = if to.is_empty() { self.htab.clone() } else { to.clone() };
        self.far_note(&bb!("行動 #", n(nk + 1)), &who, &far)?;
        for (a, z) in late {
            self.warn(bb!(a, n(nk + 1), z));
        }
        let cw = if self.cmo.is_empty() && self.cac.is_empty() { B::new() } else { bb!("（用 ", self.claude_set(&bb!("#", n(nk + 1)), &to)?, "）") };
        let dup = if to.is_empty() { None } else { self.said_dup(&to, nk + 1) };
        if let Some(j) = dup {
            self.add(b"actdone", &self.act_text(j), &n(j), None, &bb!("不做：跟行動 #", n(nk + 1), " 重複（kit 從說的話自動補的）"))?;
            self.unqueue_act(j, &[bb!("task:", self.tn, ":act:", n(j))]);
        }
        let d = self.data();
        let mut dn = false;
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && (f[1] == b"done" || (f[1] == b"set" && fd(&f, 5) == b"state")) {
                dn = f[1] == b"done" || f[4] == b"done";
            }
        }
        if dn {
            self.add(b"set", b"doing", b"state", None, b"")?;
            self.notice("卡已經做完了又加了行動，改回 doing".as_bytes(), b"")?;
            self.warn(bb!("任務 #", self.tn, " 本來做完了：加了新行動，改回 doing"));
        }
        let no = self.open_count();
        let many: usize = s(&env("TASK_ACTMANY")).parse().unwrap_or(8);
        // said when it goes past MANY, not with every one after; a long card going up and down past it (one done, one added)
        // said once a day (<N>.many: the day it was said; #377)
        let mk = self.td.join(format!("{}.many", s(&self.tn)));
        let said_today = || {
            let d = crate::sh::date(&["+%Y-%m-%d"]).map(|x| x.trim_end().as_bytes().to_vec()).unwrap_or_default();
            let was = crate::nf::read(&mk).unwrap_or_default();
            if !d.is_empty() && was.trim_ascii() == d.as_slice() {
                return true;
            }
            let _ = crate::nf::write(&mk, cat(&[&d, b"\n"]));
            false
        };
        if as_bash() && no > many || !as_bash() && no == many + 1 && !said_today() {
            self.warn(bb!("提醒：任務 #", self.tn, " 已有 ", n(no), " 個沒做完的行動；跟這張卡不同的事，請 kit task new 另開一張（一件事一張卡，#90）"));
        }
        self.load_warn(&to);
        // the taker hands a piece out: its open split-work meeting (task_split) is settled
        let mut sm = None;
        if !to.is_empty() && !self.htab.is_empty() {
            let d = self.data();
            let (mut mn, mut open) = (0i64, std::collections::BTreeSet::<i64>::new());
            for l in lines(&d) {
                let (f, ok) = fields(l);
                if ok && f[1] == b"meet" {
                    mn += 1;
                    if f[4] == "分工".as_bytes() && f[3] == self.htab.as_slice() {
                        open.insert(mn);
                    }
                } else if ok && f[1] == b"meetend" {
                    open.remove(&n10(fd(&f, 5)));
                }
            }
            sm = open.into_iter().next();
        }
        if let Some(m) = sm {
            self.add(b"meetend", &bb!(tx, "（", to, "）"), &n(m), None, b"")?;
            self.meet_unqueue(m);
            let (ch, tn) = (self.chan(), self.tn.clone());
            self.split_chan(&ch, &tn, &bb!("分工：", tx, "（", to, "）"));
        }
        self.wsay = B::new();
        if !self.wt.is_empty() {
            self.task_wait(nk + 1)?;
            self.askwho(nk + 1)?;
            self.onwho();
        }
        // (#363, not KIT_RS_AS_BASH) another cell's, waiting for nothing: told now (it was only on the card, seen when that cell
        // looked); no line of its own: the act line says whose
        let mut tell = B::new();
        if !as_bash() && !to.is_empty() && !self.told && self.wt.is_empty() && !cell_same(&to, &self.htab) && to != self.hagent && k.iter().all(|v| self.act_done(*v)) {
            let ch = self.chan();
            self.wake1(&to, b"", b"", &bb!(self.tag(&ch), " 行動 #", n(nk + 1), " 派給你了：", tx, far), &bb!("task:", self.tn, ":act:", n(nk + 1)))?;
            tell = self.went(&self.wtab, self.wok);
        }
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(nk + 1), "}"));
        } else {
            let a = if ks.is_empty() { B::new() } else { bb!("（等 #", replace_all(&ks, b",", "、#".as_bytes()), " 做完）") };
            let w = if self.wt.is_empty() { B::new() } else { bb!("（等 ", self.wait_show(&bb!(self.wkind, ":", self.wkey)), self.wsay, "）") };
            self.say(bb!("任務 #", self.tn, " 記下行動 #", n(nk + 1), "：", self.brief(&tx, &n(nk + 1)), cw, a, w, tell));
            if let Some(j) = dup {
                self.say(bb!("（行動 #", n(j), " 是 kit 從你剛說的話補給 ", to, " 的，跟這項重複：收掉了）"));
            }
            if sm.is_some() {
                self.say(bb!("分工會議收了：", tx, "（", to, "）"));
            }
        }
        Ok(())
    }

    /// (#693, t7bb 12/19: its own 「審查小記修正」 action could not wait for review:) TO is the cell writing this: its own action, a
    /// 審… in its words is what it does, not a review it was asked for
    fn mine_to(&self, to: &[u8]) -> bool {
        self.management_match(to, &self.hagent, &self.htab).unwrap_or_else(|| cell_same(to, &self.htab) || crate::card::assigned_to(to, &self.hagent, &self.htab))
    }

    // Either side may be a management address. Compare on the task host, never by tab number alone.
    fn management_match(&self, owner: &[u8], agent: &[u8], tab: &[u8]) -> Option<bool> {
        if crate::card::unbound_management(owner, b"") {
            return Some(false);
        }
        let managed = |x: &[u8]| x.starts_with(b"root/") || self.sh.root_cell(x) || self.sh.management_redirect(x).is_some();
        (agent == b"server-root" || managed(owner) || managed(tab)).then(|| !tab.is_empty() && self.sh.addr_here(owner) == self.sh.addr_here(tab))
    }

    fn action_owner(&self, owner: &[u8], agent: &[u8], tab: &[u8]) -> bool {
        !owner.is_empty() && self.management_match(owner, agent, tab).unwrap_or_else(|| owner == tab || owner == last_part(tab) || owner == agent)
    }

    fn act_done_cmd(&mut self, nk: i64) -> R<()> {
        if !self.aft.is_empty() || !self.to.is_empty() || !self.wt.is_empty() {
            return usage();
        }
        let drop = self.p3 == b"drop";
        if drop {
            self.pf = bb!("不做：", self.wy);
        }
        let p2 = self.p2.clone();
        if !digits(&p2) {
            return die("usage", bb!("行動編號只能是數字：", p2));
        }
        if !(p2.len() <= 9 && n10(&p2) >= 1 && n10(&p2) <= nk) {
            return die("not_found", bb!("任務 #", self.tn, " 沒有行動 #", p2));
        }
        let k = n10(&p2);
        if self.act_done(k) {
            return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
        }
        let (tpf, tpfull) = if drop { self.task_text(&self.pf, PEND_MAX, true)? } else { self.task_proof()? };
        // (#1508) GPT in a reviewer's cell, here or there: only one given to it now, whose words now and as opened name no setup
        let gpt = self.flag("by-gpt") || crate::gpt_review::judging(self.sh);
        if gpt || far_tab(&self.htab) {
            // another machine's tab: only an action given to it, or one it wrote (#583: home/t1d closes those of the web
            // template tabs it opened, which have no kit of their own)
            let d = self.data();
            let (mut c, mut o, mut by, mut noag) = (0, B::new(), B::new(), false);
            for l in lines(&d) {
                let (f, ok) = fields(l);
                if !ok {
                    continue;
                }
                let e = fd(&f, 5);
                if f[1] == b"act" {
                    c += 1;
                    if c == k {
                        by = f[3].to_vec();
                        o = after_bar(e).to_vec();
                        noag = o.is_empty();
                        if o.is_empty() {
                            o = f[3].to_vec();
                        }
                    }
                } else if f[1] == b"give" {
                    if let Some(pz) = e.iter().position(|&c| c == b'|') {
                        if pz > 0 && crate::awk::num(&e[..pz]) == k as f64 {
                            o = e[pz + 1..].to_vec();
                        }
                    }
                }
            }
            let me = |x: &[u8]| self.action_owner(x, &self.hagent, &self.htab);
            // (t10v on b21eed5) not a review it opened: one given to a reviewer (office.conf reviewer=, reviewer.backup=, the approvers'
            // list, a role's name) or with 審 in it; marking it done wakes what waits on act:#N as if the reviewer had
            // its words as opened: data() has --text's in place of them
            let raw = crate::nf::read(&self.tf).unwrap_or_default();
            let t0 = lines(&raw).filter(|l| { let (f, ok) = fields(l); ok && f[1] == b"act" }).nth(k as usize - 1).map(|l| fields(l).0[4].to_vec()).unwrap_or_default();
            // 送審／等審／審過後 are the writer's own steps, not a review (t10v on d2a5448; #918)
            let ask = |t: &[u8]| s(t).replace("送審", "").replace("等審", "").replace("審過後", "").contains("審");
            let rvw = || {
                let x = self.atab(&o).unwrap_or_else(|| o.clone());
                let mut l = vec![self.sh.office_get("reviewer"), self.sh.office_get("reviewer.backup")];
                let t: Vec<B> = l.iter().filter_map(|x| self.atab(x)).collect();
                l.extend(t);
                // (t25, t10v on 7fa1fdc) 審 anywhere in its words, as opened or as --text made them; a role's name; any channel's approver
                ask(&t0) || ask(&self.act_text(k)) || self.sh.is_reviewer(&o) || self.sh.approver_any(&o) || self.sh.approver_any(&x)
                    || l.iter().any(|y| !y.is_empty() && [&o, &x].iter().any(|z| self.sh.addr_here(y) == self.sh.addr_here(z)))
            };
            // a review it wrote with no --agent is its own by default: still not its to mark. Its words say so, not its role: what a
            // reviewer opens for itself, and the 「沒驗（審 abcd1234 時說）：…」 kit wrote in its name, are its own (#337)
            let own = noag && o == by && (ask(unverified_of(&t0)) || ask(unverified_of(&self.act_text(k))));
            if own {
                return die("usage", bb!("行動 #", n(k), " 的字裡有「審」，又沒寫給誰，算請人審的：寫它的那格不能自己標（自己的步驟寫成送審、等審、審過後）"));
            }
            // (its whole address: j1 of another machine is not j1 here, whatever a name alone may be taken for elsewhere)
            let at = |x: &[u8]| self.sh.addr_here(&self.atab(x).unwrap_or_else(|| x.to_vec()));
            if gpt && (o.is_empty() || self.htab.is_empty() || at(&o) != self.sh.addr_here(&self.htab)) {
                return die("usage", crate::gpt_review::not_now(&format!("只能標派給自己的行動（行動 #{k} 不是）")));
            }
            if gpt && (crate::gpt_review::of_setup(&t0) || crate::gpt_review::of_setup(&self.act_text(k))) {
                return die("usage", crate::gpt_review::not_now(&format!("安裝檔（setup）的行動不能標做完（行動 #{k}）")));
            }
            if !me(&o) && (!me(&by) || rvw()) {
                return die("usage", bb!("別台的格只能標派給自己、或自己開的行動：行動 #", n(k), " 是 ", if o.is_empty() { "沒指定給誰".as_bytes().to_vec() } else { o }, " 的"));
            }
        }
        // (#275) a reviewer's 「<sha> 給過」 in --proof: not a review (review_met's hint); a file's earlier sent version,
        // or a file changed since it was sent: refused, the action not done. A sha no action waits for (its own 「審 abc1234」
        // on a card where others wait review:<file>): done as usual, a line that it was not taken as a review
        let rwho = [self.htab.clone(), self.hagent.clone()];
        let rsp = if self.hagent.is_empty() { self.htab.clone() } else { self.hagent.clone() };
        let (mut rnot, mut rshort) = (false, None::<B>);
        if !drop {
            let (m, bad) = self.review_read(&self.pf, &rsp, &rwho, true);
            if bad {
                return die("usage", bb!(m, "（行動 #", n(k), " 沒標做完）"));
            }
            rnot = m.starts_with("沒記成審查：給過的 ".as_bytes());
            rshort = (m.starts_with(WORD_ONLY.as_bytes()) || has(&m, " 要整串：".as_bytes())).then_some(m); // (8 of a file's sha256 or a commit sha, #150-38)
        }
        let tx = self.act_text(k);
        let (ha, ht) = (self.hagent.clone(), self.htab.clone());
        self.add(b"actdone", &tx, &n(k), Some((&ha, &ht)), &tpf)?;
        let rmet = if drop { B::new() } else { self.review_met(&self.pf.clone(), &rsp, &rwho) };
        self.task_full(&bb!("行動 #", n(k), if drop { " 收掉的理由全文：" } else { " 的驗證全文：" }, tpfull), if drop { "--why" } else { "--proof" })?;
        self.task_shots(&n(k))?;
        self.autotake(k)?;
        let mut keys = vec![bb!("task:", self.tn, ":act:", n(k))];
        keys.extend(self.evkeys(&[k], false));
        self.unqueue_act(k, &keys);
        // what came of it, in each message of it: who is told need not look the card up (#693)
        let came = if tpf.is_empty() { B::new() } else { bb!("；結果：", tpf) };
        // an action on a card waiting act:<this>: met (kit event act, not by a reply)
        let x = bb!(self.tn, "#", n(k));
        let cards: Vec<Card> = crate::Kit::from_env().task_files().iter().map(|(id, d)| Card::from_bytes(id, d)).filter(|c| c.waits_on(b"act", &x)).collect();
        // (the cells this wakes, here and by an --after below)
        let mut woken: Vec<B> = cards.iter().flat_map(|c| c.event_acts(b"act", &x)).filter(|h| h.4).map(|h| h.2).collect();
        if !cards.is_empty() {
            let p3 = self.p3.clone();
            let bad = if drop { None } else { self.said_no(&tx) };
            let bad = bad.map(|h| bb!(SAID_NO, "（", &h[..8], "），不是給過。")).unwrap_or_default();
            self.event(&[b"act", &x, &p3, b"--note", &bb!(bad, "#", self.tn, " 行動 #", n(k), "「", office_cut(&tx, 60), "」", came)], &[("QUIET", b"1")]);
        }
        // (#633) an event card whose PR merged or CI went green while this was still open: closed now, not at the next patrol
        if let Some(ecp) = self.event_close()? {
            self.say(bb!("任務 #", self.tn, " 自動收了：", ecp));
        }
        let (ch, woke) = self.card().wake(&n(k)).unwrap_or_default();
        woken.extend(woke.iter().map(|h| h.2.clone()));
        // another tab wrote it and was on this card minutes ago: told, unless it is woken by this (#492: 65 of 701 in a day told twice)
        let d = self.data();
        let (mut c, mut w, mut tt) = (0, B::new(), std::collections::HashMap::<B, B>::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"act" {
                c += 1;
                if c == k {
                    w = f[3].to_vec();
                }
            }
            if !f[3].is_empty() {
                tt.insert(f[3].to_vec(), f[0].to_vec());
            }
        }
        if let Some((_, t)) = round_by(&d, k) {
            w = t;
        }
        let (cw, cl): (B, Option<i64>) = if !w.is_empty() && w != self.htab { (w.clone(), Some(crate::awk::num(tt.get(&w).map(|v| v.as_slice()).unwrap_or(b"")) as i64)) } else { (B::new(), None) };
        let who = self.who_me();
        if drop {
            let mut seen: Vec<B> = Vec::new();
            for (ag, t) in if self.told { Vec::new() } else { self.drop_told(k) } {
                if ag.is_empty() && t.is_empty() {
                    continue;
                }
                if (!t.is_empty() && t == self.htab) || (!ag.is_empty() && ag == self.hagent) {
                    continue;
                }
                let x = if t.is_empty() { ag.clone() } else { t.clone() };
                if seen.contains(&x) {
                    continue;
                }
                seen.push(x);
                let x = if ag.is_empty() { t.clone() } else { ag.clone() };
                self.wake1(&ag, &t, &bb!("告訴 ", x, "：行動 #", n(k), " 收掉了"), &bb!("[#", self.tn, "] ", who, " 把行動 #", n(k), " 收掉不做：", tx, "。原因：", self.wy, "。不同意就在卡上說（kit task say ", self.tn, " …），要做就再開一項"), &bb!("task:", self.tn, ":drop:", n(k)))?;
                if !self.json {
                    self.say(bb!("  告訴 ", x, self.went(&self.wtab, self.wok)));
                }
            }
        } else if let Some(cl) = cl {
            let now = self.sh.now();
            if now - cl < 300 && !woken.contains(&cw) && self.hc_here() {
                let (m, key) = (bb!("[#", self.tn, "] ", who, " 把你寫的行動 #", n(k), " 標成做完了：", self.brief(&tx, &n(k)), came, "（不對就說一聲、再開一項）"), bb!("task:", self.tn, ":closed:", n(k)));
                if !crate::later::add(self.sh, &cw, &m, &key) {
                    self.sh.tell_tier("digest", &cw, &m, Some(&key), None);
                }
            }
        }
        let tag = self.tag(&ch);
        if !self.json {
            if drop {
                self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 收掉了（", tpf, "）：", self.brief(&tx, &n(k))));
                // (#377 C: what it said goes somewhere, or is said to need no one)
                if !self.wy.windows(2).any(|w| w[0] == b'#' && w[1].is_ascii_digit()) {
                    self.say(bb!("  這項寫的事移到哪了？還要有人做：開一項給接手的格（kit task act ", self.tn, " \"…\" --agent <格>）；已經在別項：卡上說一句（kit task say ", self.tn, " \"移到 #M\"）；真的沒人要做就不用管"));
                }
                for j in self.after_waiters(k) {
                    self.say(bb!("  行動 #", n(j), " 在等 #", n(k), "，#", n(k), " 收掉了不會叫醒它：改接別的行動用 kit task act ", self.tn, " ", n(j), " --after <行動>"));
                }
            } else {
                self.say(bb!("任務 #", self.tn, " 的行動 #", n(k), " 做完了：", self.brief(&tx, &n(k))));
                // (only a review it recorded: the rest is for words said on the card)
                if rmet.starts_with("記下審查".as_bytes()) {
                    self.say(rmet);
                } else if let Some(m) = rshort {
                    self.say(bb!("  （", m, "）"));
                } else if rnot {
                    self.say("  （--proof 的 sha 卡上沒有行動在等審它：只標做完，沒記成審查）".as_bytes().to_vec());
                }
            }
        }
        let mut a = B::new();
        for (j, ag, t, x, got) in woke {
            let who = if !ag.is_empty() { ag.clone() } else if !t.is_empty() { t.clone() } else { "你".into() };
            self.wake1(&ag, &t, &bb!("叫醒 ", who, " 做行動 #", n(j), "：", x), &bb!(tag, " 輪到你了：", x, "（等的 #", n(k), " 做完了", came, got, "）"), &bb!("task:", self.tn, ":act:", n(j)))?;
            let (t, ok) = (self.wtab.clone(), self.wok);
            if !a.is_empty() {
                a.extend_from_slice(b", ");
            }
            a.extend_from_slice(&bb!("{\"k\": ", n(j), ", \"agent\": ", json_or_null(&ag), ", \"tab\": ", json_or_null(&t), ", \"sent\": ", if ok { "true" } else { "false" }, "}"));
            if !self.json {
                let who = if !ag.is_empty() { ag.clone() } else if !t.is_empty() { t.clone() } else { "你".into() };
                self.say(bb!("  輪到行動 #", n(j), "（", who, "）：", x, if got.is_empty() { B::new() } else { bb!("（", &got["；".len()..], "）") }, self.went(&t, ok)));
            }
        }
        // (#693) a card with a rule still going is not closed: no one told to close it after each round
        if self.open_count() == 0 && every::live(&self.data()).is_empty() {
            for (ag, t) in self.takers() {
                if ag.is_empty() && t.is_empty() {
                    continue;
                }
                if (!t.is_empty() && t == self.htab) || (!ag.is_empty() && ag == self.hagent) {
                    if !self.json {
                        self.say(bb!("  行動都做完了：照卡上的驗證驗過就 kit task done ", self.tn, " \"下次怎麼改\" --proof \"…\"，還有事就加下一項"));
                    }
                    continue;
                }
                let x = if ag.is_empty() { t.clone() } else { ag.clone() };
                self.wake1(&ag, &t, &bb!("行動都做完了，告訴接卡的 ", x, " 收卡"), &bb!(tag, " 行動都做完了（最後一項 #", n(k), "：", tx, "）：照卡上的驗證驗過就 kit task done ", self.tn, " \"下次怎麼改\" --proof \"…\"，還有事就加下一項"), &bb!("task:", self.tn, ":alldone"))?;
                if !self.json {
                    self.say(bb!("  行動都做完了：告訴接卡的 ", x, self.went(&self.wtab, self.wok)));
                }
            }
        }
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"k\": ", n(k), ", \"woken\": [", a, "]}"));
        }
        Ok(())
    }
    /// who a drop tells: the one who wrote action K (or set the rule that opened it), then each that has the card (agent, tab)
    fn drop_told(&self, k: i64) -> Vec<(B, B)> {
        let d = self.data();
        let (mut c, mut o) = (0, Vec::new());
        let mut on: Vec<(B, (B, B))> = Vec::new();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            match f[1] {
                b"act" => {
                    c += 1;
                    if c == k {
                        o.push((B::new(), round_by(&d, k).map_or_else(|| f[3].to_vec(), |x| x.1)));
                    }
                }
                b"take" | b"from" | b"off" => {
                    let w = if !f[2].is_empty() { f[2].to_vec() } else { bb!("@", f[3]) };
                    if f[1] == b"off" {
                        on.retain(|x| x.0 != w);
                    } else if let Some(x) = on.iter_mut().find(|x| x.0 == w) {
                        x.1 = (f[2].to_vec(), f[3].to_vec());
                    } else {
                        // shortcut: awk's for (w in on) order is its own; kept here in the order they took it
                        on.push((w, (f[2].to_vec(), f[3].to_vec())));
                    }
                }
                _ => {}
            }
        }
        o.extend(on.into_iter().map(|x| x.1));
        o
    }
    /// the ones that have the card (agent, tab), in the order they first took it
    fn takers(&self) -> Vec<(B, B)> {
        let d = self.data();
        let mut ord: Vec<B> = Vec::new();
        let mut on: std::collections::HashMap<B, (B, B)> = Default::default();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok || !matches!(f[1], b"take" | b"off" | b"from") {
                continue;
            }
            let w = if !f[2].is_empty() { f[2].to_vec() } else { bb!("@", f[3]) };
            if f[1] == b"off" {
                on.remove(&w);
            } else {
                if !ord.contains(&w) {
                    ord.push(w.clone());
                }
                on.insert(w, (f[2].to_vec(), f[3].to_vec()));
            }
        }
        ord.into_iter().filter_map(|w| on.get(&w).cloned()).collect()
    }
    /// task_autotake K : the card no one has taken and K given to this tab, now done or waiting: a take line. (#693) The cell that
    /// opened it, with an action of its own there, has it: not the one it asked for a review
    fn autotake(&mut self, k: i64) -> R<()> {
        let d = self.data();
        let (mut os, mut by) = (Vec::<B>::new(), (B::new(), B::new())); // (whose each action is; who opened the card)
        let mut on: std::collections::HashSet<B> = Default::default();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            let e = fd(&f, 5);
            match f[1] {
                b"new" => by = (f[2].to_vec(), f[3].to_vec()),
                b"act" => {
                    let o = after_bar(e);
                    os.push(if o.is_empty() { f[3] } else { o }.to_vec());
                }
                b"give" => {
                    if let Some(pz) = e.iter().position(|&c| c == b'|') {
                        if let Some(o) = os.get_mut((crate::awk::num(&e[..pz]) as usize).wrapping_sub(1)) {
                            *o = e[pz + 1..].to_vec();
                        }
                    }
                }
                b"take" | b"from" => {
                    on.insert(if !f[2].is_empty() { f[2].to_vec() } else { bb!("@", f[3]) });
                }
                b"off" => {
                    on.remove(&if !f[2].is_empty() { f[2].to_vec() } else { bb!("@", f[3]) });
                }
                _ => {}
            }
        }
        if !on.is_empty() {
            return Ok(());
        }
        let is = |o: &[u8], ag: &[u8], t: &[u8]| self.action_owner(o, ag, t);
        if !os.get((k - 1) as usize).is_some_and(|o| is(o, &self.hagent, &self.htab)) {
            return Ok(());
        }
        if !by.1.is_empty() && by.1 != self.htab && os.iter().any(|o| is(o, &by.0, &by.1)) {
            self.add(b"take", b"", b"", Some((&by.0, &by.1)), b"")?;
            if !self.json {
                self.say(bb!("  這張卡還沒人接：記成開卡的 ", if by.0.is_empty() { &by.1 } else { &by.0 }, " 接"));
            }
            return Ok(());
        }
        self.add(b"take", b"", b"", None, b"")?;
        if !self.json {
            let w = if self.hagent.is_empty() { self.htab.clone() } else { self.hagent.clone() };
            self.say(bb!("  這張卡還沒人接：記成 ", w, " 接（做它的行動）"));
        }
        Ok(())
    }

    /// a card's level (#300, #355): one of 緊急 優先 一般 不急; 緊急 and 優先 only the owner's (no tab) or the supervisor's; 優先 three
    /// cards at most (not done; CARD itself not counted), the three named when one more is refused
    fn level_ok(&self, v: &[u8], card: Option<&[u8]>) -> R<()> {
        if crate::card::LEVELS.iter().all(|x| x.as_bytes() != v) {
            return die("usage", bb!("等級只能是 緊急、優先、一般、不急：", v));
        }
        if crate::card::level_rank(v) >= 2 {
            return Ok(());
        }
        let owner = self.hagent.is_empty() && self.htab.is_empty();
        let (ob, ok) = self.sh.boss();
        if !owner && !(ok && self.hagent == ob) {
            let who = if self.hagent.is_empty() { self.htab.clone() } else { self.hagent.clone() };
            return die("not_allowed", bb!("只有站長和主管（", ob, "）能設 ", v, "：", who, " 不行；要升級請主管設"));
        }
        if v == "優先".as_bytes() {
            let k = crate::Kit::from_env();
            let on: Vec<B> = k
                .task_files()
                .iter()
                .filter(|(n, _)| card.is_none_or(|c| c != n.as_slice()))
                .filter_map(|(n, d)| {
                    let c = crate::card::Card::from_bytes(n, d);
                    let (ti, done) = c.title_done();
                    (!done && c.level() == "優先".as_bytes()).then(|| bb!("#", n, " ", ti))
                })
                .collect();
            if on.len() >= 3 {
                return die("too_many", bb!("優先同時最多 3 張，現在已經有：", on.join("；".as_bytes()), "。先把其中一張改成一般（kit task set N level 一般）"));
            }
        }
        Ok(())
    }

    // ---------- kit task new, take, set, done ----------
    fn flag(&self, f: &str) -> bool {
        self.flags.contains(&f)
    }
    /// (#1262) this office wants a card's goal, bounds and verify, and a cell runs this (not the owner, not kit itself)
    fn brief_on(&self) -> bool {
        self.sh.brief_must() && crate::card::is_tab(&self.htab) && env("KIT_AUTODONE").is_empty()
    }
    fn brief_ok(&self, k: &str, ti: &[u8], rest: &[&[u8]], v: &[u8]) -> R<()> {
        match crate::card::brief_bad(ti, rest, v) {
            Some(m) => die("usage", bb!(crate::card::brief_names(&[k]), m, "：", v)),
            None => Ok(()),
        }
    }
    /// (#1262, the owner 12/27「如果中途 這幾個 有不足的 大家過程中可以review」) goal, bounds or verify K was rewritten: those still at the
    /// card work to it, so they hear it at their turn's end, with what it was (a newer one of K replaces it)
    fn brief_tell(&self, k: &str, old: &[u8], v: &[u8]) {
        if !self.sh.brief_must() {
            return;
        }
        let who = if self.htab.is_empty() { "站長".as_bytes().to_vec() } else { self.htab.clone() };
        let m = bb!(self.tag(&self.chan()), " ", who, " 改了這個任務的", crate::card::brief_names(&[k]), "，照新的做：", v, "（原本：", old, "）。覺得還不夠清楚：kit task set ", self.tn, " ", k, " \"…\"，或在任務上說");
        for (t, a) in self.card().say_to(self.sh.now()) {
            let t = if t.is_empty() { self.atab(&a).unwrap_or_default() } else { t };
            if !t.is_empty() && t != self.htab {
                self.sh.tell_tier("digest", &t, &m, Some(&bb!("task:", self.tn, ":brief:", k)), None);
            }
        }
    }
    /// what card C (N) does not say yet, and how to write it; empty: it says all, or this office does not ask
    fn brief_lacks(&self, tn: &[u8], c: &Card) -> B {
        let x = if self.brief_on() { c.no_brief() } else { Vec::new() };
        if x.is_empty() {
            return B::new();
        }
        bb!("任務 #", tn, " 還沒寫", crate::card::brief_names(&x), "：", x.iter().map(|k| bb!("kit task set ", tn, " ", *k, " \"…\"")).collect::<Vec<_>>().join("；".as_bytes()))
    }
    fn new_cmd(&mut self, w0: &[u8]) -> R<()> {
        let (tx, _) = self.task_text(w0, PEND_MAX, false)?;
        let (mut ch, mut to, fm) = (self.ch.clone(), self.to.clone(), self.fm.clone());
        if !ch.is_empty() && !valid_name(&ch) {
            return die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", ch));
        }
        // (--from-msg: the number of a message in the old one's log)
        let log = ch.clone();
        // (#1278) one thought over with the assistant, given to nobody: the supervisor's; the channel: whose it is
        if !self.via.is_empty() && to.is_empty() {
            let (b, ok) = self.sh.boss();
            if ok && self.atab(&b).is_some() {
                to = b;
            }
        }
        if !self.via.is_empty() && ch.is_empty() {
            ch = talk::chan_for(self.sh, &to);
        }
        ch = self.chan_now(ch);
        if !to.is_empty() {
            Self::who_or_die(&to)?;
            self.reach_or_die(&to, false)?;
        }
        // --from-msg: a channel's question made a card (checked before anything is written)
        let cm = if fm.is_empty() {
            None
        } else if ch.is_empty() {
            return die("usage", "--from-msg 要跟 --channel 一起給（哪個頻道的訊息）".into());
        } else {
            Some(self.chan_msg(&log, &fm)?)
        };
        let lvl = self.lvl.clone();
        if !lvl.is_empty() {
            self.level_ok(&lvl, None)?;
        }
        // (#927) --model, --account: for whom the card is (--to), else the cell that opens it
        let cw = if !to.is_empty() { to.clone() } else if !self.htab.is_empty() { self.htab.clone() } else { self.hagent.clone() };
        if !(self.cmo.is_empty() && self.cac.is_empty()) {
            if cw.is_empty() {
                return die("usage", "--model、--account 要跟 --to 一起給（那是哪一格用的）；開好再設：kit task set N claude <格> --model …".into());
            }
            self.claude_or_die(&cw)?;
        }
        for i in 0..self.brief.len() {
            let v = self.task_text(&self.brief[i].1.clone(), TASK_MAX, false)?.0;
            self.brief[i].1 = v;
        }
        if self.brief_on() {
            let no: Vec<&str> = ["goal", "bounds", "verify"].into_iter().filter(|k| !self.brief.iter().any(|b| b.0 == *k)).collect();
            if !no.is_empty() {
                return die("usage", bb!("開任務要寫清楚要做到什麼，還少", crate::card::brief_names(&no), "：kit task new \"…\" --goal \"要做到什麼、站長看得到什麼\" --bounds \"不做什麼、哪些不能動\" --verify \"怎麼驗才算做好\"（沒有開）"));
            }
            for (k, v) in &self.brief {
                let rest: Vec<&[u8]> = self.brief.iter().filter(|b| b.0 != *k).map(|b| &b.1[..]).collect();
                self.brief_ok(k, &tx, &rest, v)?;
            }
        }
        let tc = if !ch.is_empty() { ch.clone() } else { self.task_chan() };
        let _one = if self.once.is_empty() {
            None
        } else {
            let l = self.once_lock()?;
            if let Some(c) = self.once_card() {
                return self.once_again(&c, &tx, &to);
            }
            Some(l) // (held until the card is all there: the next one with this id reads a whole one)
        };
        self.task_make(&tx, &tc)?;
        if !self.once.is_empty() {
            self.add(b"set", &self.once.clone(), b"once", None, b"")?;
        }
        if !self.via.is_empty() {
            // (security on #1278: what its presser did, and what that is not)
            // (NAME@PLACE: not on the screen here)
            let (who, at) = self.via.iter().position(|&c| c == b'@').map_or((&self.via[..], "畫面上".as_bytes()), |i| (&self.via[..i], &self.via[i + 1..]));
            self.notice(&bb!(who, " 整理，站長在", if at.is_ascii() { bb!(" ", at, " ") } else { at.to_vec() }, "按了「要做」。這不算站長的原話，也不算他同意放寬資安、花錢、刪資料或動金鑰：那些照舊另外問他"), b"")?;
        }
        for (k, v) in std::mem::take(&mut self.brief) {
            self.add(b"set", &v, k.as_bytes(), None, b"")?;
        }
        if !(self.cmo.is_empty() && self.cac.is_empty()) {
            self.claude_set(&bb!(":", cw), &cw)?;
        }
        if !lvl.is_empty() && lvl != "一般".as_bytes() {
            self.add(b"set", &lvl, b"level", None, b"")?;
        }
        if let Some(m) = &cm {
            let who = if !m.1.is_empty() { m.1.clone() } else if !m.2.is_empty() { m.2.clone() } else { "使用者".as_bytes().to_vec() };
            let id = n(n10(&fm));
            self.add(b"reply", &bb!("「", m.3, "」（#", ch, " 的訊息 #", id, "，", who, " 說的）"), b"", None, b"")?;
            let tf = self.tf.clone();
            self.chan_reply(&ch, &id, &bb!("開成任務 #", self.tn), m)?;
            self.tf = tf;
        }
        if self.flag("priv") {
            self.add(b"set", b"1", b"private", None, b"")?;
        }
        // (after private is set: a private card's title not told)
        if lvl == "緊急".as_bytes() {
            self.urgent_tell()?;
        }
        if self.flag("bown") {
            self.add(b"set", b"1", b"byowner", None, b"")?;
        }
        if !to.is_empty() {
            let t = self.atab(&to).unwrap_or_default();
            // (#492 12/26) a cell here given by its address: its role is who took it, as kit task take there writes; the address as the
            // role, an action for that role found no cell on the card, and the one cell counted as two (no_design)
            let ag = if t.is_empty() || far_tab(&t) || self.sh.addr_here(&to) != t { B::new() } else { self.sh.tab_get(&t, b"agent") };
            self.add(b"take", b"", b"", Some((if ag.is_empty() { &to } else { &ag }, &t)), b"")?;
            if !t.is_empty() {
                self.take_tab(&t, &self.tn.clone());
                // (#809 action 48) whom it is for hears of it: the cards the patrol opens for an agent were taken, nobody told
                if t != self.htab {
                    let x: &[u8] = if self.flag("priv") { "（私人卡，內容看卡）".as_bytes() } else { &tx };
                    self.wake1(&to, &t, b"", &bb!(self.tag(&tc), " 開了任務給你：", x, "（kit task show ", self.tn, "）"), &bb!("task:", self.tn, ":new"))?;
                }
            }
        } else if cm.is_none() {
            self.task_split()?;
        }
        // (#1257) on the card too: who works on it is often not the cell that opened it, and the cards CI opens are --json
        let like = if self.flag("priv") { Vec::new() } else { self.like_lessons(&tx) };
        if !like.is_empty() {
            self.notice(&bb!("改之前先看當時怎麼修、為什麼又發生：", like.join("；".as_bytes())), b"")?;
        }
        if self.json {
            let k = crate::Kit::from_env();
            put(false, &k.task_show(&self.tn).unwrap_or_default());
        } else {
            self.say(bb!("開了任務 #", self.tn, "：", tx));
            if !self.split.is_empty() {
                self.say(self.split.clone());
            }
            for l in like {
                self.say(bb!("  ", l));
            }
        }
        Ok(())
    }
    /// (#1278) kit task new --once ID: one card an ID, whoever asks and however often (a press said again after its answer was
    /// lost). The lock is a file made at its first use; the system lets it go when this kit ends
    fn once_lock(&self) -> R<std::fs::File> {
        let nd = || die("no-write", bb!("寫不進 ", pb(&self.td)));
        if crate::nf::create_dir_all(&self.td).is_err() {
            return nd();
        }
        match lock_file(&self.td.join(".once.lock")) {
            Some(f) => Ok(f),
            None => die("busy", "另一個 kit 正在開任務，等了 10 秒還沒好：再試一次（沒有開）".into()),
        }
    }
    /// the card opened with this --once before
    fn once_card(&self) -> Option<Card> {
        let w = bb!("\t", self.once, "\tonce");
        let ks = crate::Kit::from_env().task_files();
        ks.iter().filter(|(_, d)| index_of(d, &w).is_some()).map(|(id, d)| Card::from_bytes(id, d)).find(|c| c.lines.iter().any(|l| l.k == b"set" && l.e == b"once" && l.x == self.once))
    }
    /// C is this --once's: said as if just opened, unless it was opened with other words (the draft was changed after a press
    /// whose answer was lost: what is on the screen now is not what was opened), or went to another than TO
    fn once_again(&mut self, c: &Card, tx: &[u8], to: &[u8]) -> R<()> {
        let first = |k: &[u8]| c.lines.iter().find(|l| l.k == b"set" && l.e == k).map(|l| l.x.clone()).unwrap_or_default();
        let same = c.lines.iter().find(|l| l.k == b"new").is_some_and(|l| l.x == tx) && self.brief.iter().all(|(k, v)| first(k.as_bytes()) == *v);
        let t = self.atab(to).unwrap_or_default();
        let same = same && c.lines.iter().find(|l| l.k == b"take").map_or(to.is_empty(), |l| if t.is_empty() { l.a == to } else { l.b == t });
        if !same {
            return die("opened", bb!("這張草稿改之前已經開成任務 #", c.id, " 了：要照新的做，改那張任務"));
        }
        self.tn = c.id.clone();
        if self.json {
            put(false, &crate::Kit::from_env().task_show(&self.tn).unwrap_or_default());
        } else {
            self.say(bb!("已經開過了：任務 #", self.tn, "：", tx));
        }
        Ok(())
    }
    /// Done cards whose title is like TITLE, and what they said to do next time (#492 action 314: #720 was "it happened
    /// before" and looked for from scratch): at most 3. Alike: 3 of TITLE's words (CJK pairs, latin words; not in round
    /// brackets) in theirs, and 22% of their weight, a word on few cards weighing more (#1257: with half of the words, none
    /// was found for a bug fixed four times). A sign-off said on 3 cards or more (站長驗收通過, 內部卡做完自動收) is no lesson.
    fn like_lessons(&self, tx: &[u8]) -> Vec<B> {
        let g = title_words(tx);
        if g.len() < 3 {
            return Vec::new();
        }
        let cards: Vec<Card> = crate::Kit::from_env().task_files().iter().map(|(id, d)| Card::from_bytes(id, d)).filter(|c| !c.private()).collect();
        let words: Vec<_> = cards.iter().map(|c| title_words(c.title_done().0)).collect();
        let mut said: std::collections::HashMap<&[u8], usize> = std::collections::HashMap::new();
        for c in &cards {
            *said.entry(c.lesson()).or_default() += 1;
        }
        let weight: std::collections::HashMap<&String, f64> =
            g.iter().map(|w| (w, 1.0 + ((cards.len() + 1) as f64 / (words.iter().filter(|x| x.contains(w)).count() as f64 + 0.5)).ln())).collect();
        let all: f64 = weight.values().sum();
        let mut v: Vec<(i64, i64, B)> = Vec::new();
        for (c, ws) in cards.iter().zip(&words) {
            let (ti, done) = c.title_done();
            if !done || c.id == self.tn {
                continue;
            }
            let both: Vec<f64> = weight.iter().filter(|(w, _)| ws.contains(**w)).map(|(_, x)| *x).collect();
            let s = (both.iter().sum::<f64>() / all * 1000.0).round() as i64;
            if both.len() >= 3 && s >= 220 {
                let ls = c.lesson();
                let has = String::from_utf8_lossy(ls).chars().count() >= 6 && said[ls] < 3;
                let l = if has { bb!("下次怎麼改：", ls) } else { "沒寫下次怎麼改".into() };
                // (one that says what to do next time before a closer one that does not)
                v.push((if has { s } else { s * 7 / 10 }, n10(&c.id), bb!("以前類似的卡 #", c.id, "（", like_title(ti), "）", l)));
            }
        }
        v.sort_by_key(|x| std::cmp::Reverse((x.0, x.1)));
        v.into_iter().take(3).map(|x| x.2).collect()
    }
    /// task_make TITLE CHANNEL : TN TF, a new card and its new line (the next number, taken with O_EXCL as set -C does, the next
    /// one when another took it)
    fn task_make(&mut self, tx: &[u8], tc: &[u8]) -> R<()> {
        self.task_make_as(tx, tc, None)
    }
    /// task_make TITLE CHANNEL AGENT TAB : the new line as theirs (WHO), CHANNEL as it is
    pub(crate) fn task_make_as(&mut self, tx: &[u8], tc: &[u8], who: Option<(&[u8], &[u8])>) -> R<()> {
        let nd = || die::<()>("no-write", bb!("寫不進 ", pb(&self.td)));
        if crate::nf::create_dir_all(&self.td).is_err() {
            return nd();
        }
        let mut n0: i64 = crate::nf::read_dir(&self.td)
            .map(|r| {
                r.filter_map(|e| e.ok())
                    .filter_map(|e| {
                        let f = e.file_name().into_encoded_bytes();
                        let s = f.strip_suffix(b".tsv")?.to_vec();
                        (digits(&s) && s[0] != b'0' && s.len() <= 18).then(|| n10(&s))
                    })
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0)
            + 1;
        let mut tries = 0;
        loop {
            let f = self.td.join(format!("{n0}.tsv"));
            if crate::nf::OpenOptions::new().write(true).create_new(true).open(&f).is_ok() {
                break;
            }
            tries += 1;
            if tries >= 100 {
                return nd();
            }
            n0 += 1;
        }
        self.tn = n(n0);
        self.tf = self.td.join(format!("{n0}.tsv"));
        self.add(b"new", tx, tc, who, b"")
    }
    pub(crate) fn take_tab_pub(&self, tab: &[u8], v: &[u8]) {
        self.take_tab(tab, v)
    }
    /// task_chan : this folder's channel (the first whose repos= has its git repo), else the repo's name
    pub(crate) fn task_chan(&self) -> B {
        let mut r = env("KIT_REPO");
        if !valid_name(&r) {
            let Some(top) = cmd_out("git", &["rev-parse", "--show-toplevel"]) else { return B::new() };
            let b = last_part(&top).to_ascii_lowercase();
            let mut o = B::new();
            for c in b {
                let c = if c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' { c } else { b'-' };
                if !(c == b'-' && o.last() == Some(&b'-')) {
                    o.push(c);
                }
            }
            let st = o.iter().position(|&c| c != b'-').unwrap_or(o.len());
            let en = o.iter().rposition(|&c| c != b'-').map_or(st, |e| e + 1);
            r = o[st..en.max(st)].to_vec();
        }
        let mut chans = self.chan_conf();
        chans.sort();
        for (name, repos, _) in chans {
            if has(&bb!(",", repos, ","), &bb!(",", r, ",")) {
                return name;
            }
        }
        r
    }
    /// a channel a person or an agent names: the one it went into (said once), else itself (#385)
    pub(crate) fn chan_now(&self, nm: B) -> B {
        match crate::sh::chan_moves(&self.sh.conf).remove(&nm) {
            Some(to) => {
                self.warn(bb!("#", nm, " 併進 #", to, " 了：算在 #", to));
                to
            }
            None => nm,
        }
    }
    /// chan_conf : (name, repos, agents) of each channel office.conf names (a key twice: the first)
    fn chan_conf(&self) -> Vec<(B, B, B)> {
        let d = crate::nf::read(self.sh.conf.join("office.conf")).unwrap_or_default();
        let mut v: Vec<(B, B, B, [bool; 2])> = Vec::new();
        for l in lines(&d) {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            let Some(r) = l.strip_prefix(b"channel.") else { continue };
            let Some(dot) = r.iter().position(|&c| c == b'.') else { continue };
            let nm = &r[..dot];
            if nm.is_empty() || !(nm[0].is_ascii_lowercase() || nm[0].is_ascii_digit()) || !nm.iter().all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') {
                continue;
            }
            let rest = &r[dot + 1..];
            let (fi, val) = if let Some(x) = rest.strip_prefix(b"repos=") {
                (0, x)
            } else if let Some(x) = rest.strip_prefix(b"agents=") {
                (1, x)
            } else if rest.starts_with(b"lead=") {
                (2, &b""[..])
            } else {
                continue;
            };
            let i = match v.iter().position(|x| x.0 == nm) {
                Some(i) => i,
                None => {
                    v.push((nm.to_vec(), B::new(), B::new(), [false; 2]));
                    v.len() - 1
                }
            };
            if fi < 2 && !v[i].3[fi] {
                v[i].3[fi] = true;
                if fi == 0 {
                    v[i].1 = val.to_vec();
                } else {
                    v[i].2 = val.to_vec();
                }
            }
        }
        v.into_iter().map(|x| (x.0, x.1, x.2)).collect()
    }
    /// task_split : this tab started the card in a channel with other members: a split-work meeting is due (a splitdue line)
    fn task_split(&mut self) -> R<()> {
        self.split = B::new();
        // (#492 12/17: Natasha's questions, opened by a script with no agent, got four #nook tabs to a split meeting each, all
        // answering 不是我的) a card no agent opened: no split meeting, it waits on its question
        if self.htab.is_empty() || self.hagent.is_empty() {
            return Ok(());
        }
        let ch = self.chan();
        if ch.is_empty() {
            return Ok(());
        }
        let a = self.split_members(&ch, &self.hagent);
        if a.is_empty() {
            return Ok(());
        }
        let d = self.data();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            let e = fd(&f, 5);
            if ok && ((f[1] == b"meet" && f[4] == "分工".as_bytes()) || (f[1] == b"act" && e.iter().position(|&c| c == b'|').is_some_and(|p| p + 1 < e.len())) || (f[1] == b"set" && e == b"event") || f[1] == b"splitdue") {
                return Ok(());
            }
        }
        self.add(b"splitdue", b"", b"", None, b"")?;
        self.split = bb!("這一輪停下來時還沒派人，就在 #", ch, " 開分工會議（問 ", a.join("、".as_bytes()), "）；先派好（kit task act ", self.tn, " \"…\" --agent …）就不開會，只在 #", ch, " 說誰做什麼");
        Ok(())
    }
    /// task_take_tab TABID N : the tab's tab.tsv says task N (N empty: none; a tab on another machine: its kit does that)
    fn take_tab(&self, tab: &[u8], v: &[u8]) {
        if far_tab(tab) {
            return;
        }
        let d = self.sh.tab_dir(tab);
        let f = d.join("tab.tsv");
        let ok = if self.sh.gpt_task(tab).is_some() { self.sh.tab_set(tab, b"task", v) } else { crate::nf::create_dir_all(&d).is_ok() && (f.is_file() || crate::nf::write(&f, bb!("agent\t\nmade\t", n(self.sh.now()), "\n")).is_ok()) && {
            match crate::nf::read(&f) {
                Ok(x) => {
                    let mut o = B::new();
                    let mut done = false;
                    for l in lines(&x) {
                        if l.split(|&c| c == b'\t').next() == Some(b"task") {
                            if !done {
                                o.extend_from_slice(&bb!("task\t", v, "\n"));
                            }
                            done = true;
                        } else {
                            o.extend_from_slice(&bb!(l, "\n"));
                        }
                    }
                    if !done {
                        o.extend_from_slice(&bb!("task\t", v, "\n"));
                    }
                    let tmp = d.join(format!("tab.tsv.{}", std::process::id()));
                    crate::nf::write(&tmp, &o).is_ok() && crate::nf::rename(&tmp, &f).is_ok()
                }
                Err(_) => false,
            }
        } };
        if !ok {
            self.warn(bb!("寫不進 ", pb(&d), "/tab.tsv"));
        }
    }
    /// task_label (#305, an hc with label): after take, take --off, done, the cards this tab is on, not done, as its Herdr label
    /// task=<N,N> (none: task=, cleared): hc types a message whose [#ch #N] names one of them now, even while it works
    fn label(&self) {
        if self.htab.is_empty() || far_tab(&self.htab) || !self.hc_here() || !self.sh.hc_has("label", "K=V") {
            return;
        }
        let h = crate::card::Here { htab: self.htab.clone(), hagent: self.hagent.clone(), hhave: self.sh.tab_get(&self.htab, b"task"), ..Default::default() };
        let mine = crate::stop::mine(&crate::Kit::from_env(), &h);
        let ns: Vec<&[u8]> = mine.iter().map(|l| l.split(|&c| c == 0x1f).next().unwrap_or_default()).collect();
        self.sh.hc_code(&[b"label", &self.htab, &bb!("task=", ns.join(&b","[..]))]);
    }
    /// the tabs of this tab's agent that have the card and that hc says are closed (a machine that does not answer: kept)
    fn closed_takers(&self) -> Vec<B> {
        let mut on: Vec<B> = Vec::new();
        if self.hagent.is_empty() || !self.hc_here() {
            return on;
        }
        for l in lines(&self.data()) {
            let (f, ok) = fields(l);
            if !ok || f[2] != &self.hagent[..] || f[3].is_empty() || cell_same(f[3], &self.htab) {
                continue;
            }
            match f[1] {
                b"take" | b"from" if !on.iter().any(|x| x == f[3]) => on.push(f[3].to_vec()),
                b"off" => on.retain(|x| x != f[3]),
                _ => {}
            }
        }
        on.retain(|t| self.sh.ended(t));
        on
    }
    fn take_cmd(&mut self) -> R<()> {
        if self.np != 1 {
            return usage();
        }
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        if self.htab.is_empty() {
            return die("no_tab", "不知道是哪一格：kit task take 要在 Herdr 的格子裡跑".into());
        }
        let ht = self.htab.clone();
        let tn = self.tn.clone();
        if self.flag("off") {
            self.add(b"off", b"", b"", None, b"")?;
            if self.sh.tab_get(&ht, b"task") == tn {
                self.take_tab(&ht, b"");
            }
            self.say(bb!("放下任務 #", tn));
        } else {
            // (#1061) as an action it gives itself; not one already on the card, or given work there by someone else
            let far = if self.at_card() { B::new() } else { self.me_far("還沒接")? };
            // #693: legacy cards used the retired address as both role and tab.
            // Only its actual successor can release that alias, before taking the card.
            let raw = crate::nf::read(&self.tf).unwrap_or_default();
            if let Some((_, seats)) = Card::from_bytes(&tn, &raw).tabs() {
                for (old, name) in seats {
                    if old == name && far_tab(&old) && self.sh.addr_here(&old) != ht && self.sh.now_tab(&old) == ht {
                        self.add(b"off", b"", b"", Some((&name, &old)), b"")?;
                    }
                }
            }
            // (#492) the same agent's tabs that had it and are closed: off (before the take: takers counts by agent)
            for t in self.closed_takers() {
                let ag = self.hagent.clone();
                self.add(b"off", b"", b"", Some((&ag, &t)), b"")?;
                self.say(bb!("原本接的 ", t, " 已經關了：一起放下"));
            }
            self.add(b"take", b"", b"", None, b"")?;
            if !far.is_empty() {
                self.notice(&bb!("別的頻道的格 ", ht, " 接了這張卡，因為：", self.wy), b"")?;
            }
            self.take_tab(&ht, &tn);
            self.task_split()?;
            self.say(bb!("接下任務 #", tn, "（這格的 task 是 ", tn, "）"));
            if !self.split.is_empty() {
                self.say(self.split.clone());
            }
            let c = self.card();
            if self.brief_on() {
                for (k, v) in c.brief() {
                    self.say(bb!("  ", crate::card::brief_names(&[k]), "：", if v.is_empty() { "還沒寫".as_bytes() } else { v }));
                }
                self.say(bb!("  做之前先看這三欄夠不夠清楚；做到一半發現不夠也一樣，誰都可以改：kit task set ", tn, " goal|bounds|verify \"…\"（改了會告訴還在做的格）"));
            }
            if !c.private() {
                for l in self.like_lessons(c.title_done().0) {
                    self.say(bb!("  ", l));
                }
            }
        }
        Ok(())
    }
    /// (#927) kit task set N claude WHO|#K [--model M] [--account A]
    fn claude_cmd(&mut self) -> R<()> {
        let x = self.p3.clone();
        if self.np != 3 || (self.cmo.is_empty() && self.cac.is_empty()) {
            return usage();
        }
        let (key, who) = match x.strip_prefix(b"#") {
            Some(k) => {
                if !digits(k) || k.len() > 9 || n10(k) < 1 || n10(k) > self.count_acts() {
                    return die("not_found", bb!("任務 #", self.tn, " 沒有行動 ", x));
                }
                let k = n10(k);
                if self.act_done(k) {
                    return die("exists", bb!("任務 #", self.tn, " 的行動 #", n(k), " 已經做完了"));
                }
                (bb!("#", n(k)), self.task_open().into_iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or_default())
            }
            None => {
                let to = self.sh.addr_here(&x);
                Self::who_or_die(&to)?;
                self.reach_or_die(&to, false)?;
                (bb!(":", to), to)
            }
        };
        self.claude_or_die(&who)?;
        let w = self.claude_set(&key, &who)?;
        if self.json {
            self.out_json(bb!("{\"id\": ", self.tn, ", \"who\": ", json_s(&x), ", ", self.card().claude(&key, false).json(), "}"));
        } else {
            self.say(bb!("任務 #", self.tn, " 的 ", if key[0] == b'#' { bb!("行動 ", key) } else { who }, " 用：", w));
        }
        Ok(())
    }
    /// (#927) kit task set N claude-cant K [WHY]: claude_task.rs says once that the cell of action K cannot be on its setting (no WHY: it can now)
    fn claude_cant(&mut self) -> R<()> {
        let k = if digits(&self.p3) && self.p3.len() < 10 { n10(&self.p3) } else { 0 };
        if k < 1 || k > self.count_acts() || self.act_done(k) {
            return usage();
        }
        let w = self.card().claude_line(k);
        if self.np == 3 {
            return self.add(b"set", &w, &bb!("claude-cant#", n(k)), None, b"");
        }
        let w2 = self.w2[self.p3.len() + 1..].to_vec();
        let why = self.task_text(&w2, PEND_MAX, false)?.0;
        self.add(b"set", &bb!(w, " ", why), &bb!("claude-cant#", n(k)), None, b"")?;
        let to = self.task_open().into_iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or_default();
        self.notice(&bb!("行動 #", n(k), " 指定用 ", Want::parse(&w).say(), "，", to, " 換不了：", why, "。它照現在的樣子做"), b"")
    }
    fn set_cmd(&mut self) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        if !(self.cmo.is_empty() && self.cac.is_empty()) && self.p2 != b"claude" {
            return usage();
        }
        let (p2, w2) = (self.p2.clone(), self.w2.clone());
        let tx = match p2.as_slice() {
            b"state" => {
                if !matches!(w2.as_slice(), b"new" | b"doing" | b"review" | b"verify" | b"done") {
                    return die("usage", bb!("狀態只能是 new、doing、review、verify、done：", w2));
                }
                let ev = every::live(&self.data());
                if w2 == b"done" && !ev.is_empty() {
                    return die("usage", self.recurs(&ev));
                }
                let l = if w2 == b"done" { self.brief_lacks(&self.tn, &self.card()) } else { B::new() };
                if !l.is_empty() {
                    return die("usage", bb!(l, "。寫好、照驗收方式驗過再收"));
                }
                w2
            }
            b"channel" => {
                if !valid_name(&w2) {
                    return die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", w2));
                }
                self.chan_now(w2)
            }
            b"claude" => return self.claude_cmd(),
            b"claude-cant" => return self.claude_cant(),
            b"title" => self.task_text(&w2, PEND_MAX, false)?.0,
            b"why" => self.task_text(&w2, TASK_MAX, false)?.0,
            b"goal" | b"verify" | b"bounds" => {
                let v = self.task_text(&w2, TASK_MAX, false)?.0;
                let c = self.card();
                let k = std::str::from_utf8(&p2).unwrap_or_default();
                let has = c.brief();
                if self.brief_on() {
                    let rest: Vec<&[u8]> = has.iter().filter(|x| x.0 != k).map(|x| x.1).collect();
                    self.brief_ok(k, c.title_done().0, &rest, &v)?;
                }
                let old = has.iter().find(|x| x.0 == k).map(|x| x.1.to_vec()).unwrap_or_default();
                self.add(b"set", &v, &p2, None, b"")?;
                self.say(bb!("任務 #", self.tn, " 的 ", p2, " 改成：", v));
                if !old.is_empty() && old != v {
                    self.brief_tell(k, &old, &v);
                }
                return Ok(());
            }
            b"level" => {
                let tn = self.tn.clone();
                self.level_ok(&w2, Some(&tn))?;
                if w2 == "緊急".as_bytes() && self.card().level() != w2.as_slice() {
                    self.add(b"set", &w2, &p2, None, b"")?;
                    self.say(bb!("任務 #", self.tn, " 的 ", p2, " 改成：", w2));
                    return self.urgent_tell();
                }
                w2
            }
            b"sent" | b"reviewed" | b"live" => {
                if self.np > 3 {
                    return usage();
                }
                let (s1, t1, f1, ft1, how) = self.task_shas(&p2)?;
                if p2 == b"reviewed" && !as_bash() {
                    let why = self.review_no(b"ok", &s1);
                    if !why.is_empty() {
                        return die("not-approver", bb!("沒記成審查：", why, "。審過的格自己說：kit task say ", self.tn, " \"…\" --pass <完整 sha>"));
                    }
                }
                let mut tx = s1.clone();
                if !t1.is_empty() || !f1.is_empty() || !how.is_empty() {
                    tx = bb!(tx, " ", if t1.is_empty() { b"-".to_vec() } else { t1 });
                }
                if !f1.is_empty() || !how.is_empty() {
                    tx = bb!(tx, " ", if f1.is_empty() { b"-".to_vec() } else { f1 }, " ", if ft1.is_empty() { b"-".to_vec() } else { ft1 });
                }
                if !how.is_empty() {
                    tx = bb!(tx, " ", how);
                }
                if p2 == b"live" {
                    let mc = self.so.mc.clone();
                    self.add(b"set", &tx, &bb!("live:", mc), None, b"")?;
                    self.say(bb!("任務 #", self.tn, " 的 live（", mc, "）改成：", s1));
                } else {
                    self.add(b"set", &tx, &p2, None, b"")?;
                    self.say(bb!("任務 #", self.tn, " 的 ", p2, " 改成：", s1));
                }
                return Ok(());
            }
            _ => return usage(),
        };
        self.add(b"set", &tx, &p2, None, b"")?;
        self.say(bb!("任務 #", self.tn, " 的 ", p2, " 改成：", tx));
        Ok(())
    }
    /// task_sha [SHA] : (TSHA, TTREE): a commit (7 to 40 hex; none: this folder's git HEAD), the whole sha when git here knows it
    /// (SHA:TREE: that tree); file:<hex>: a file's sha256, file:<its first 8>, no tree
    fn task_sha(v: &[u8]) -> R<(B, B)> {
        if let Some(h) = v.strip_prefix(b"file:") {
            if h.is_empty() || !h.iter().all(u8::is_ascii_hexdigit) {
                return die("usage", bb!("file: 後面只能是十六進位：", h));
            }
            if h.len() < 8 {
                return die("usage", bb!("file: 後面至少 8 位：", h));
            }
            return Ok((bb!("file:", h[..8].to_ascii_lowercase()), B::new()));
        }
        let (mut v, t) = match v.iter().position(|&c| c == b':') {
            Some(i) => {
                let t = v[i + 1..].to_vec();
                if t.is_empty() || t.iter().any(|&c| !(c.is_ascii_digit() || (b'a'..=b'f').contains(&c))) {
                    return die("usage", bb!("tree 只能是十六進位：", t));
                }
                (v[..i].to_vec(), t)
            }
            None => (v.to_vec(), B::new()),
        };
        if v.is_empty() {
            v = git(None, &[b"rev-parse", b"HEAD"]).ok_or(()).or_else(|_| die("no-git", "這個資料夾不在 git repo 裡：給 sha（kit task set N sent <sha>）".into()))?;
        }
        if !v.iter().all(u8::is_ascii_hexdigit) || v.len() < 7 || v.len() > 40 {
            return die("usage", bb!("sha 只能是 7 到 40 位的十六進位：", v));
        }
        let f = git(None, &[b"rev-parse", b"--verify", b"--quiet", &bb!(v, "^{commit}")]).unwrap_or_default();
        let sha = if f.is_empty() { v } else { f }.to_ascii_lowercase();
        let tree = if t.is_empty() { git(None, &[b"rev-parse", b"--verify", b"--quiet", &bb!(sha, "^{tree}")]).unwrap_or_default() } else { t };
        Ok((sha, tree))
    }
    /// task_shas sent|reviewed|live : (S1, T1, F1, FT1, HOW), so.mc this machine for live when none
    fn task_shas(&mut self, what: &[u8]) -> R<(B, B, B, B, B)> {
        let so = &mut self.so;
        if !(so.mc.is_empty() && so.fr.is_empty() && so.rd.is_empty()) && what != b"live" {
            return die("usage", "--machine、--from、--read 只給 live".into());
        }
        let mut how = so.hw.clone();
        let mut p3 = self.p3.clone();
        if !so.rd.is_empty() {
            if !p3.is_empty() {
                return die("usage", "給了 --read 就不給 sha".into());
            }
            if !so.ff.is_empty() {
                return die("usage", "--read 不能跟 --file 一起".into());
            }
            how = b"read".to_vec();
            if std::fs::metadata(p(&so.rd)).is_ok_and(|m| m.is_dir()) {
                let h = git(Some(&so.rd), &[b"rev-parse", b"--verify", b"--quiet", b"HEAD"]).filter(|h| !h.is_empty());
                let Some(h) = h else { return die("no-git", bb!("不是 git repo（或還沒有 commit）：", so.rd)) };
                p3 = bb!(h, ":", git(Some(&so.rd), &[b"rev-parse", b"HEAD^{tree}"]).unwrap_or_default());
            } else {
                so.ff = so.rd.clone();
            }
        }
        if !so.ff.is_empty() {
            if !p3.is_empty() {
                return die("usage", "給了 --file 就不給 sha".into());
            }
            if !so.fr.is_empty() {
                return die("usage", "--file 不能跟 --from 一起".into());
            }
            let fh = std::fs::metadata(p(&so.ff)).ok().filter(|m| m.is_file()).and_then(|_| crate::nf::File::open(p(&so.ff)).ok());
            let Some(fh) = fh else { return die("not_found", bb!("沒有這個檔（或讀不了）：", so.ff)) };
            let h = sha256_of(fh);
            p3 = bb!("file:", &h[..h.len().min(8)]);
        }
        let (s1, tt) = Self::task_sha(&p3)?;
        let t1 = if so.tre.is_empty() { tt } else { so.tre.clone() };
        let (mut f1, mut ft1) = (B::new(), B::new());
        if !so.fr.is_empty() {
            (f1, ft1) = Self::task_sha(&so.fr)?;
            if f1.starts_with(b"file:") {
                return die("usage", bb!("--from 只能是 commit：", so.fr));
            }
        }
        if what == b"live" && so.mc.is_empty() {
            so.mc = self.sh.this_machine();
        }
        Ok((s1, t1, f1, ft1, how))
    }
    /// why a card with rules EV still on is not closed
    fn recurs(&self, ev: &[every::Rule]) -> B {
        bb!("任務 #", self.tn, " 還有沒停的", every::names(ev), "：收了就不會再開。還要定期做就不用收，卡留在 doing；不再做了先停（kit task every ", self.tn, " ", n(ev[0].r), " stop --why \"…\"）再收，或 kit task done 加 --all 整張一起停")
    }
    fn done_cmd(&mut self) -> R<()> {
        let p1 = self.p1.clone();
        self.task_n(&p1)?;
        // (#693) another number typed by mistake: a card closed already, by a cell that is not this one, keeps what it says
        if !self.htab.is_empty() && self.card().title_done().1 && !self.takers().iter().any(|(a, t)| *t == self.htab || (!a.is_empty() && *a == self.hagent)) {
            let d = self.data();
            let who = lines(&d).filter_map(|l| Some(fields(l)).filter(|(f, ok)| *ok && f[1] == b"done").map(|(f, _)| (f[2].to_vec(), f[3].to_vec()))).last().unwrap_or_default();
            if who.1 != self.htab {
                return die("usage", bb!("任務 #", self.tn, " 早就收了，也不是這一格接的（", self.card().title_done().0, "）：沒有改。號碼打錯了就換對的；真的要改它的「下次怎麼改」，請收它的", if who.0.is_empty() { B::new() } else { bb!(" ", who.0, " ") }, "改"));
            }
        }
        let (tpf, tpfull) = self.task_proof()?;
        let (tx, _) = self.task_text(&self.w1, TASK_MAX, false)?;
        let all = self.flag("all");
        let mut x = B::new();
        for (k, o, w, t) in self.task_open() {
            x.extend_from_slice(&bb!("#", n(k), " ", t, "（", if o.is_empty() { "沒指定給誰".as_bytes().to_vec() } else { o }, if w.is_empty() { B::new() } else { bb!("，等 ", w) }, "）、"));
        }
        let xs = x.strip_suffix("、".as_bytes()).unwrap_or(&x).to_vec();
        if !x.is_empty() && !all {
            return die("usage", bb!("任務 #", self.tn, " 還有沒做完的行動：", xs, "。先標做完（kit task act ", self.tn, " K done --proof …），別格的請它標或改派（kit task act ", self.tn, " K --agent …）；真的整張不做了，加 --all 一起關"));
        }
        let d = self.data();
        let ev = every::live(&d);
        if !ev.is_empty() && !all {
            return die("usage", self.recurs(&ev));
        }
        // (#1262) nothing says what it was to do, or how to tell it is done; given up with work left (--all): not asked
        let l = if all && !(x.is_empty() && ev.is_empty()) { B::new() } else { self.brief_lacks(&self.tn, &self.card()) };
        if !l.is_empty() {
            return die("usage", bb!(l, "。寫好、照驗收方式驗過再收"));
        }
        let mut y = B::new();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && (f[1] == b"reply" || f[1] == b"fyi") && f[2].is_empty() && f[3].is_empty() && !f[4].starts_with("事件：".as_bytes()) && !f[4].starts_with("巡邏：".as_bytes()) && ["也要", "一定要", "還要", "記得要", "務必", "必須"].iter().any(|w| has(f[4], w.as_bytes())) {
                y.extend_from_slice(&bb!("「", crate::sh::office_cut(f[4], 120), "」"));
            }
        }
        if !y.is_empty() && !self.flag("met") && !all {
            return die("usage", bb!("任務 #", self.tn, " 站長在卡上要求過：", y, "。每一項都做到了再收（--proof 寫怎麼驗的），再加 --met；還沒做到就加成行動（kit task act ", self.tn, " \"…\"）"));
        }
        // (#365 action 10) jay's 驗收 not answered yet: the card waits for it (closed before, the question stayed on his list for nothing)
        if !all && !self.flag("keep-ask") && env("KIT_RS_AS_BASH").is_empty() {
            let v: Vec<B> = lines(&d)
                .map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>())
                .filter(|f| digits(fd(f, 0)) && fd(f, 1) == b"ask" && fd(f, 4).starts_with("驗收".as_bytes()))
                .map(|f| fd(&f, 5).to_vec())
                .filter(|k| !k.is_empty() && k.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && self.pd.join(p(k)).is_file())
                .collect();
            if !v.is_empty() {
                return die("usage", bb!("任務 #", self.tn, " 的驗收題站長還沒答：", v.join("、".as_bytes()), "。他答通過（或時間到照預設）就自動收卡，現在不用收；不用他驗了，先收回那題（kit pending done ", v[0], "）再收；收了卡還要留著那題，加 --keep-ask"));
            }
        }
        for x in &ev {
            self.add(b"everystop", "整張卡收了".as_bytes(), &n(x.r), None, b"")?;
        }
        let (ha, ht) = (self.hagent.clone(), self.htab.clone());
        self.add(b"done", &tx, b"", Some((&ha, &ht)), &tpf)?;
        self.task_full(&bb!("驗證全文：", tpfull), "--proof")?;
        // its questions to jay still open go with it (not its 驗收)
        let d = self.data();
        let mut asks: Vec<B> = Vec::new();
        for l in lines(&d) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if digits(fd(&f, 0)) && fd(&f, 1) == b"ask" && !fd(&f, 5).is_empty() && !fd(&f, 4).starts_with("驗收".as_bytes()) {
                asks.push(fd(&f, 5).to_vec());
            }
        }
        asks.sort();
        asks.dedup();
        let mut yq: Vec<B> = Vec::new();
        // (#377 action 49) a question another open card's action still waits for stays (#152's close took allow-agentkit-library from #377)
        let waited: Vec<(B, B)> = if env("KIT_RS_AS_BASH").is_empty() {
            let mut v = Vec::new();
            for (id, data) in (crate::Kit { conf: self.sh.conf.clone(), now: 0.0 }).task_files() {
                if id == self.tn || lines(&data).any(|l| l.split(|&c| c == b'\t').nth(1) == Some(b"done")) {
                    continue;
                }
                let mut last: Vec<(B, B)> = Vec::new(); // action → its latest wait
                for l in lines(&data) {
                    let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                    if fd(&f, 1) == b"wait" {
                        let a = fd(&f, 5).split(|&c| c == b'|').next().unwrap_or_default().to_vec();
                        last.retain(|(x, _)| *x != a);
                        last.push((a, fd(&f, 4).to_vec()));
                    } else if fd(&f, 1) == b"actdone" {
                        last.retain(|(x, _)| x != fd(&f, 5));
                    }
                }
                v.extend(last.into_iter().filter_map(|(_, w)| w.strip_prefix(b"ask:").map(|k| (k.to_vec(), id.clone()))));
            }
            v
        } else {
            Vec::new()
        };
        let mut kept: Vec<B> = Vec::new();
        for k in asks {
            if k.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))) || !self.pd.join(p(&k)).is_file() {
                continue;
            }
            if let Some((_, t)) = waited.iter().find(|(w, _)| *w == k) {
                kept.push(bb!(k, "（#", t, " 在等）"));
                continue;
            }
            if Run::new(self.sh, true, true).pending_done(std::slice::from_ref(&k)).is_ok() {
                yq.push(k); // (as bash's ( QUIET=1 cmd_pending done K ) >/dev/null 2>&1)
            }
        }
        let mut keys = vec![bb!("task:", self.tn, ":patrol")];
        let (mut c, mut ws) = (0, Vec::<B>::new());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"act" {
                c += 1;
                keys.push(bb!("task:", self.tn, ":act:", n(c)));
            } else if f[1] == b"wait" && !ws.contains(&f[4].to_vec()) {
                ws.push(f[4].to_vec());
                keys.push(bb!("task:", self.tn, ":event:", f[4]));
            }
        }
        let more: Vec<B> = self.evkeys(&[], true).into_iter().filter(|k| !keys.contains(k)).collect();
        keys.extend(more);
        self.unqueue(&keys);
        for (t, _) in self.tabs().1 {
            if !t.is_empty() && self.sh.tab_get(&t, b"task") == self.tn {
                self.take_tab(&t, b"");
            }
        }
        self.say(bb!("任務 #", self.tn, " 做完了，記下了下次怎麼改"));
        for x in &ev {
            self.say(bb!("定期 #", n(x.r), " 跟著停了（整張收了不再開）：", x.text));
        }
        if !x.is_empty() {
            self.say(bb!("沒做完的行動跟著關了（不會再叫醒、不會再列）：", xs));
        }
        if !yq.is_empty() {
            self.say(bb!("卡上還沒回的題跟著收了：", yq.join("、".as_bytes())));
        }
        if !kept.is_empty() {
            self.say(bb!("別張卡還在等的題留著：", kept.join("、".as_bytes())));
        }
        Ok(())
    }

    // ---------- waits ----------
    /// (#1467) from action KEY (card#k) on, each action the one before waits for (act:, not met): the last waits for no action, is
    /// done, or was there already (a circle; it is then the last twice)
    fn wait_chain(&self, key: &[u8]) -> Vec<B> {
        let mut o = vec![key.to_vec()];
        while o.len() < 50 {
            let at = &o[o.len() - 1];
            let h = at.iter().position(|&c| c == b'#').unwrap_or(0);
            let c = Card::from_bytes(&at[..h], &crate::nf::read(self.td.join(format!("{}.tsv", s(&at[..h])))).unwrap_or_default());
            let Some(x) = c.act_wait(n10(at.get(h + 1..).unwrap_or_default())) else { break };
            let there = o.contains(&x);
            o.push(x);
            if there {
                break;
            }
        }
        o
    }
    /// (#1467, #1150 12/30: put off action by action, a card's upkeep came to wait for a key on a card it had nothing to do with) it
    /// waits for an action that itself waits for one, the last on another card: all of it said (asked for, not refused)
    fn wait_far(&self) {
        let v = self.wait_chain(&self.wkey);
        let me = bb!(self.tn, "#");
        if as_bash() || v.len() < 2 || v[v.len() - 1].starts_with(&me) {
            return;
        }
        let v: Vec<B> = v.iter().map(|x| bb!("#", x.strip_prefix(me.as_slice()).unwrap_or(x))).collect();
        self.warn(bb!("提醒：你等的那項自己也在等別的，一路等到別張卡：", v.join(" → ".as_bytes()), "（卡#行動）。跟這件事無關就不要等它：改等時間，--wait \"time:MM/DD HH:MM\""));
    }
    /// (#1467) action K put to wait: not in a circle; a recurring rule's round only for a time or an event of its own
    /// (on: a subagent, a picture; #693, 12/31: five cells put a guessed time instead), not for another's work (while it is open the
    /// rule opens no other: every_held says so)
    fn wait_own(&self, k: i64) -> R<()> {
        if as_bash() {
            return Ok(());
        }
        if self.wkind != b"time" && self.wkind != b"on" {
            if let Some(x) = every::live(&self.data()).into_iter().find(|x| x.k == k) {
                return die("usage", bb!("行動 #", n(k), " 是定期 #", n(x.r), " 開的這一輪，只能等時間或自己的事件（on:）：它沒做完，後面每一輪都不開。改成 --wait \"time:MM/DD HH:MM\"；要等的那件另開一項（kit task act ", self.tn, " \"…\" --wait ", self.wkind, ":", self.wkey, "），這一輪做完就標 done"));
            }
        }
        if self.wkind == b"act" {
            let me = bb!(self.tn, "#", n(k));
            let v = self.wait_chain(&self.wkey);
            if v.contains(&me) {
                let v: Vec<B> = v.iter().take_while(|x| **x != me).map(|x| bb!("#", x)).collect();
                return die("usage", bb!("這樣會繞一圈，誰都等不到：#", me, " → ", v.join(" → ".as_bytes()), if v.is_empty() { "" } else { " → " }, "#", me, "（卡#行動）。先把其中一項改等時間，或先做"));
            }
        }
        Ok(())
    }

    /// wait_spec KIND:KEY [ETA] : wkind wkey weta wnext
    fn wait_spec(&mut self) -> R<()> {
        let mut w = self.wt.clone();
        self.wnext = false;
        if w.starts_with(b"ci:next@") {
            // ci:next@<repo>: the next commit pushed to that repo (not pushed yet: no sha), its result (#152 action 54)
            self.wnext = true;
        } else if (w.starts_with(b"ci:") || w.starts_with(b"scratch:")) && w.ends_with(b"@next") {
            self.wnext = true;
            w.truncate(w.len() - 5);
        }
        let Some(c) = w.iter().position(|&c| c == b':') else {
            return die("usage", bb!("--wait 要寫成 種類:鍵（ci:<sha>、ci:next@<repo>、ci:pr/<號碼>@<sha>、pr:<號碼>、deploy:<PR 號碼>、review:<sha>、ask:<名字>、on:<名字>、act:<卡>#<行動>、time:<HH:MM、明天 HH:MM、12/10 15:30>）：", w));
        };
        self.wkind = w[..c].to_vec();
        let key = w[c + 1..].to_vec();
        self.wait_key(&key)?;
        // (#150 action 31, t10v, t1h) a review waited for by its whole sha (an 8-long prefix is made to collide in minutes); kit
        // event review still takes a short one, for the old short waits on the cards
        if self.wkind == b"review" && self.wkey.len() != 40 && self.wkey.len() != 64 {
            return die("usage", bb!("--wait review: 要完整的 sha（commit 40 位：git rev-parse HEAD；或檔案路徑、檔案的整串 sha256 64 位）：", key));
        }
        let e = self.eta.clone();
        self.weta = if e.is_empty() {
            match self.wkind.as_slice() {
                b"ci" if self.wkey.starts_with(b"next@") => None, // (not pushed yet: no time it is late by)
                b"ci" | b"scratch" => Some(40),
                b"pr" => Some(60),
                b"review" | b"deploy" => Some(180),
                _ => None,
            }
        } else if !digits(&e) {
            return die("usage", bb!("--eta 只能是數字（分鐘）：", e));
        } else if self.wkind == b"time" {
            return die("usage", "time 不用 --eta：時間到了就叫醒".into());
        } else if e.len() <= 5 && n10(&e) >= 1 {
            Some(n10(&e))
        } else {
            return die("usage", bb!("--eta 要 1 到 99999 分鐘：", e));
        };
        Ok(())
    }
    /// wait_key KIND KEY : wkey, the key as kept
    fn wait_key(&mut self, key: &[u8]) -> R<()> {
        let kind = self.wkind.clone();
        let bad = || die::<()>("usage", bb!("不對的鍵：", kind, ":", key, "（ci、scratch：7 到 40 位的 sha；review：完整的 sha，commit 40 位或檔案的整串 sha256 64 位（kit event 還收舊的短等待用的前綴）；ci 還沒推：next@<repo>（英文字母、數字、. _ -）；ci 等 GitHub PR 的 checks：pr/<owner>/<repo>/<號碼>@<sha>（這個資料夾的 repo 可寫 pr/<號碼>@<sha>）；pr、deploy：PR 號碼；ask：kit pending 的名字、agent、格子或 <機器>/<格>；on：小寫英文字母、數字、-，最多 40 個字；act：<卡>#<行動>（同一張卡 #<行動>）；time：HH:MM、+20m、+3h（從現在起）、明天 HH:MM、12/10 15:30、2026-12-10 15:30（只寫日期是那天 09:00）或 Unix 秒）"));
        self.wkey = key.to_vec();
        match kind.as_slice() {
            b"ci" if key.starts_with(b"next@") => {
                let r = &key[5..];
                if r.is_empty() || r.len() > 64 || r[0] == b'.' || r.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))) {
                    return bad();
                }
            }
            b"ci" if key.starts_with(b"pr/") => {
                // (#274) that PR's checks on GitHub all green on that head (kit office patrol asks gh)
                let Some((_, _, sha)) = pr_key(key) else { return bad() };
                self.wkey = bb!(&key[..key.len() - sha.len()], sha.to_ascii_lowercase());
            }
            b"ci" | b"scratch" | b"review" => {
                if key.is_empty() || !key.iter().all(u8::is_ascii_hexdigit) || key.len() < 7 || (key.len() > 40 && !(kind.as_slice() == b"review" && key.len() == 64)) {
                    return bad();
                }
                self.wkey = key.iter().map(|&c| if (b'A'..=b'F').contains(&c) { c + 32 } else { c }).collect();
            }
            b"pr" | b"deploy" => {
                if !digits(key) || key[0] == b'0' || key.len() > 9 {
                    return bad();
                }
            }
            b"ask" => {
                self.wkey = self.sh.addr_here(key);
                if !far_tab(key) && (key.is_empty() || key[0] == b'.' || key.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c)))) {
                    return bad();
                }
                if key.len() > 64 {
                    return bad();
                }
            }
            b"on" => {
                // (a subagent's id as it is given, a longer one cut as its hook cuts it: hooks.rs subagent_main)
                let sub = key.starts_with(b"subagent-");
                if key.is_empty() || key.iter().any(|&c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')) || key.len() > if sub { 64 } else { 40 } {
                    return bad();
                }
                if key.len() > 40 {
                    self.wkey = key[..40].to_vec();
                }
            }
            b"act" => {
                // <card>#<action>, done or dropped; #<action>: this card (act_cmd adds it)
                // (act:40: this card's too, #693)
                let (x, nn) = key.iter().position(|&c| c == b'#').map_or((&key[..0], key), |h| (&key[..h], &key[h + 1..]));
                if x.iter().chain(nn).any(|c| !c.is_ascii_digit()) || nn.is_empty() || x.len() > 9 || nn.len() > 9 || n10(nn) < 1 || (!x.is_empty() && n10(x) < 1) {
                    return bad();
                }
                self.wkey = bb!(if x.is_empty() { B::new() } else { n(n10(x)) }, "#", n(n10(nn)));
            }
            b"time" => {
                let mut x = key;
                let (mt, jt) = ("明天".as_bytes(), "今天".as_bytes());
                let d = if x.starts_with(mt) { Some(86400) } else if x.starts_with(jt) { Some(0) } else { None };
                if d.is_some() {
                    x = x.strip_prefix(mt).unwrap_or(x);
                    x = x.strip_prefix(jt).unwrap_or(x);
                    x = x.strip_prefix(b" ").unwrap_or(x);
                }
                // (#693) +20m, +3h: from now (made with date on a machine in UTC, HH:MM was put off to the next day)
                let after = x.strip_prefix(b"+").and_then(|r| r.split_last()).filter(|(u, r)| matches!(u, b'm' | b'h') && digits(r) && r.len() <= 4);
                if let (None, Some((u, r))) = (d, after) {
                    self.wkey = n(self.sh.now() + n10(r) * if *u == b'h' { 3600 } else { 60 });
                } else if d.is_none() && x.len() >= 9 && x.len() <= 11 && digits(x) {
                    self.wkey = n(n10(x));
                } else if let Some((h, m)) = hhmm(x) {
                    let v = date(&["+%s %H %M %S"]).unwrap_or_default();
                    let f: Vec<i64> = v.split_whitespace().map(|w| n10(w.as_bytes())).collect();
                    let (s0, hh, mm, ss) = (f.first().copied().unwrap_or(0), f.get(1).copied().unwrap_or(0), f.get(2).copied().unwrap_or(0), f.get(3).copied().unwrap_or(0));
                    let mut k = s0 - hh * 3600 - mm * 60 - ss + h * 3600 + m * 60;
                    match d {
                        Some(d) => k += d,
                        None if k <= s0 => k += 86400,
                        None => {}
                    }
                    if d.is_none() && k - s0 > 12 * 3600 {
                        self.wfar = (k - s0) / 3600;
                    }
                    if d.is_some() {
                        self.still_to_come(k)?;
                    }
                    self.wkey = n(k);
                } else if let (None, Some((y, mo, da, h, mi))) = (d, Self::ymd(x)) {
                    let y = if y < 0 {
                        let v = date(&["+%Y %m"]).unwrap_or_default();
                        let (y0, m0) = v.split_once(' ').unwrap_or((&v, "1"));
                        near_year(n10(y0.as_bytes()), n10(m0.as_bytes()), mo)
                    } else {
                        y
                    };
                    let xs = format!("{y:04}-{mo:02}-{da:02} {h:02}:{mi:02}");
                    let w = date(&["-j", "-f", "%Y-%m-%d %H:%M:%S", &format!("{xs}:00"), "+%s"]).or_else(|| date(&["-d", &xs, "+%s"])).unwrap_or_default();
                    let back = if w.is_empty() { None } else { date(&["-r", &w, "+%Y-%m-%d %H:%M"]).or_else(|| date(&["-d", &format!("@{w}"), "+%Y-%m-%d %H:%M"])) };
                    if w.is_empty() || back.as_deref() != Some(xs.as_str()) {
                        return bad();
                    }
                    self.still_to_come(n10(w.as_bytes()))?;
                    self.wkey = w.into_bytes();
                } else {
                    return bad();
                }
            }
            _ => return die("usage", bb!("等的種類只能是 ci、scratch、pr、deploy、review、ask、on、act、time：", kind)),
        }
        Ok(())
    }
    /// (#1150) a day and time someone wrote (AT), over a minute gone: it was taken for tonight's and its cell woken at once, for
    /// nothing (41 of one card's 938). Seconds and what programs give are not asked
    fn still_to_come(&self, at: i64) -> R<()> {
        if at + 60 > self.sh.now() {
            return Ok(());
        }
        let now = n(self.sh.now());
        die("usage", bb!(self.wait_show(&bb!("time:", n(at))).strip_prefix(b"time:").unwrap_or_default(), " 已經過了，現在是 ", self.wait_show(&bb!("time:", now)).strip_prefix(b"time:").unwrap_or_default(), "：要等的是明天就寫明天的日期，或從現在算起 time:+30m、time:+3h"))
    }
    /// re3 YYYY[-/]M[-/]D[ T]+H:MM, re4 M/D +H:MM (year -1: none given, near_year); a day alone: DAY_AT
    fn ymd(x: &[u8]) -> Option<(i64, i64, i64, i64, i64)> {
        let s = s(x);
        let num = |t: &str, a: usize, b: usize| t.len() >= a && t.len() <= b && t.bytes().all(|c| c.is_ascii_digit());
        // re3
        if s.len() > 4 && s.as_bytes()[..4].iter().all(u8::is_ascii_digit) {
            let y = &s[..4];
            let r = &s[4..];
            if let Some(sep) = r.chars().next().filter(|c| *c == '-' || *c == '/') {
                let r = &r[1..];
                if let Some(i) = r.find(['-', '/']) {
                    let _ = sep;
                    let (mo, r) = (&r[..i], &r[i + 1..]);
                    let (da, r) = r.split_at(r.find([' ', 'T']).unwrap_or(r.len()));
                    let r = r.trim_start_matches([' ', 'T']);
                    if num(mo, 1, 2) && num(da, 1, 2) {
                        if let Some((h, m)) = hhmm(if r.is_empty() { DAY_AT } else { r.as_bytes() }) {
                            return Some((n10(y.as_bytes()), n10(mo.as_bytes()), n10(da.as_bytes()), h, m));
                        }
                    }
                }
            }
        }
        // re4
        let i = s.find('/')?;
        let (mo, r) = (&s[..i], &s[i + 1..]);
        let (da, r) = r.split_at(r.find(' ').unwrap_or(r.len()));
        let r = r.trim_start_matches(' ');
        if num(mo, 1, 2) && num(da, 1, 2) {
            let (h, m) = hhmm(if r.is_empty() { DAY_AT } else { r.as_bytes() })?;
            return Some((-1, n10(mo.as_bytes()), n10(da.as_bytes()), h, m));
        }
        None
    }
    /// wait_show KIND:KEY : for people
    fn wait_show(&self, w: &[u8]) -> B {
        if let Some(k) = w.strip_prefix(b"time:") {
            let x = s(k);
            let Some(v) = date(&["-d", &format!("@{x}"), "+%m/%d %H:%M"]).or_else(|| date(&["-r", &x, "+%m/%d %H:%M"])) else { return w.to_vec() };
            let v = v.strip_prefix('0').unwrap_or(&v).to_string();
            let v = v.replacen("/0", "/", 1);
            return bb!("time:", v);
        }
        if let Some(k) = w.strip_prefix(b"ask:") {
            if k.first() == Some(&b't') && k.get(1).is_some_and(u8::is_ascii_digit) {
                let m = if k.iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()) { self.sh.office_get("machine") } else { B::new() };
                return bb!("ask:", if m.is_empty() { B::new() } else { bb!(m, "/") }, k);
            }
        }
        if let Some(k) = w.strip_prefix(b"act:") {
            if let Some(h) = k.iter().position(|&c| c == b'#') {
                return bb!("#", &k[..h], " 行動 ", &k[h + 1..], " 做完");
            }
        }
        w.to_vec()
    }
    /// task_wait K : a wait line for action K (its eta), what came before it said; wsay
    fn task_wait(&mut self, k: i64) -> R<()> {
        let now = self.sh.now();
        let dl: B = if self.wkind == b"time" {
            self.wsay = "，到了就叫醒".into();
            if self.wfar > 0 {
                self.wsay = bb!(self.wsay, "；那是 ", n(self.wfar), " 小時後：時間若是照 UTC 看的（GitHub 的 log），台灣要 +8");
            }
            self.wkey.clone()
        } else if let Some(e) = self.weta {
            self.wsay = bb!("，預計 ", n(e), " 分鐘內");
            n(now + e * 60)
        } else {
            self.wsay = B::new();
            B::new()
        };
        let mut keys = vec![bb!("task:", self.tn, ":act:", n(k))];
        keys.extend(self.evkeys(&[k], false));
        self.unqueue_act(k, &keys);
        // om: the wait it had, met (awk: P from the last line it took, the kinds of every line)
        let d = self.data();
        let (mut pp, mut w, mut m) = (B::new(), B::new(), false);
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok {
                pp = pbar(fd(&f, 5), 1).to_vec();
            }
            let pk = crate::awk::num(&pp) == k as f64;
            if fd(&f, 1) == b"wait" && pk {
                w = fd(&f, 4).to_vec();
                m = false;
            }
            if fd(&f, 1) == b"met" && pk {
                m = true;
            }
        }
        let rv0 = w.strip_prefix(b"review:").map(|x| x.to_vec()).unwrap_or_default();
        let om = if m && !w.is_empty() { w } else { B::new() };
        let wk = bb!(self.wkind, ":", self.wkey);
        self.add_at(Some(now), b"wait", &wk, &bb!(n(k), "|", dl), None, b"")?;
        if self.wkind == b"time" {
            patrol::due_at(&self.sh, n10(&dl)); // (#633) woken when it comes, not at the next patrol
        }
        if !om.is_empty() {
            self.notice(&bb!("行動 #", n(k), " 等的 ", self.wait_show(&om), " 到了，改等 ", self.wait_show(&wk)), b"")?;
        }
        if self.wkind == b"ask" && om == wk {
            // (#152 action 65: its answer came; the same ask again waits for nothing new)
            self.wsay.extend_from_slice("；它剛回過，要等的是哪件？改用 --wait act:#k 或 time:".as_bytes());
        }
        let tree = tree_sp;
        if self.wkind == b"review" {
            let wk2 = self.wkey.clone();
            // (#275) a file's: where it is, after the sha (card.rs reads a set line's first fields only)
            let loc = if wk2.len() == 64 { self.rvp.clone() } else { B::new() };
            self.add(b"set", &bb!(wk2, tree(&wk2)), b"sent", None, &loc)?;
            if !self.rvf.is_empty() {
                self.notice(&bb!("送審的檔 ", self.rvf, " 的 sha256 是 ", wk2, "：審的格說 ", self.flag_how(&wk2), " 才算過；給過的是別的 sha、或給過前檔案又改了，kit 會擋下（#275）"), b"")?;
            }
            if let Some((a, j)) = self.review_again(k, &rv0, &wk2) {
                self.wsay = bb!(self.wsay, "；", a, " 的審查也換成這個 sha 了（行動 #", n(j), "）");
            }
        }
        if self.wkind == b"act" {
            // that action done before this wait: met now (its drop: drop)
            let h = self.wkey.iter().position(|&c| c == b'#').unwrap_or(0);
            let (c, kk) = (self.wkey[..h].to_vec(), crate::awk::num(&self.wkey[h + 1..]));
            let d = crate::nf::read(self.td.join(format!("{}.tsv", s(&c)))).unwrap_or_default();
            let r = lines(&d).find_map(|l| {
                let (f, ok) = fields(l);
                (ok && f[1] == b"actdone" && crate::awk::num(fd(&f, 5)) == kk).then(|| (if fd(&f, 6).starts_with("不做：".as_bytes()) { "drop" } else { "done" }, f[0].to_vec()))
            });
            if let Some((r, at)) = r {
                let wk2 = bb!("act:", self.wkey);
                self.add(b"met", &bb!("設等待前就做完了：", self.wait_show(&wk2)), &bb!(n(k), "|", r), None, b"")?;
                self.wsay = bb!("；已經", if r == "drop" { "收掉" } else { "做完" }, "了（", wait_hm(&at), "），不用等，現在就做");
            }
            return Ok(());
        }
        if self.wnext {
            self.wsay = bb!(self.wsay, "，等下一次結果（之前的不算）");
            return Ok(());
        }
        let ev = self.td.join("events.tsv");
        // (#274, t1h) ci:pr/: not from events.tsv (a red one rerun on GitHub, same sha, is red there still); the patrol
        // judges it from GitHub as it is now, within a round
        if !matches!(self.wkind.as_slice(), b"ci" | b"scratch" | b"review") || self.wkey.starts_with(b"pr/") || !ev.is_file() {
            return Ok(());
        }
        let e = crate::nf::read(&ev).unwrap_or_default();
        let (mut r, mut t, mut old) = (B::new(), B::new(), false);
        // (#1150 action 35) a review said on another card was checked for that card's channel: checked for this one's too
        let o: Vec<(i64, B, B, B)> = if self.wkind == b"review" { self.task_open().into_iter().filter(|x| x.2.starts_with(b"review:")).collect() } else { Vec::new() };
        let (mut seen, mut no): (Vec<(B, B, B)>, B) = (Vec::new(), B::new());
        for l in lines(&e) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if fd(&f, 1) == self.wkind.as_slice() && crate::awk::sha_hit(&self.wkind, &self.wkey, fd(&f, 2)) {
                if self.wkind == b"review" {
                    let (tab, rs) = (fd(&f, 6), fd(&f, 3));
                    let why = match seen.iter().find(|x| x.0 == tab && x.1 == rs) {
                        Some(x) => x.2.clone(),
                        None => {
                            let w = self.review_not_here(tab, fd(&f, 5), rs, &self.wkey, &o);
                            seen.push((tab.to_vec(), rs.to_vec(), w.clone()));
                            w
                        }
                    };
                    if !why.is_empty() {
                        no = bb!("；之前有一次「", event_word(rs), "」（", wait_hm(fd(&f, 0)), "）不算這張卡的審查：", why, "。照舊等");
                        continue;
                    }
                }
                r = fd(&f, 3).to_vec();
                t = fd(&f, 0).to_vec();
                old = self.wkind == b"review" && r == b"fail" && (om == wk || fd(&f, 4).starts_with(TAKEN_BACK.as_bytes()));
            }
        }
        // (#1203, t9 on 60e34c3e) waited for again after its pass was taken back, or after the 要改 this action was woken for: the next one
        if old {
            self.wsay = bb!(self.wsay, "，等下一次結果（", wait_hm(&t), " 那次要改不算）");
            return Ok(());
        }
        if r != b"ok" && r != b"fail" {
            self.wsay.extend_from_slice(&no);
            return Ok(());
        }
        let k7 = self.wkey[..self.wkey.len().min(7)].to_vec();
        self.add(b"met", &bb!("設等待前就到了：", self.wkind, " ", k7, " ", event_word(&r), "（", wait_hm(&t), "）"), &bb!(n(k), "|", r), None, b"")?;
        if self.wkind == b"review" && r == b"ok" {
            let wk2 = self.wkey.clone();
            self.add(b"set", &bb!(wk2, tree(&wk2)), b"reviewed", None, b"")?;
        }
        self.wsay = bb!("；已經", event_word(&r), "了（", wait_hm(&t), "），不用等，現在就做");
        if r == b"fail" && matches!(self.wkind.as_slice(), b"ci" | b"scratch") {
            self.wsay = bb!(self.wsay, "（重跑同一個 sha：--wait ", self.wkind, ":", k7, "@next 等下一次結果）");
        }
        Ok(())
    }
    /// (#377 action 6) action K waited for review OLD, now NEW (a second version): the review another cell was given for OLD is
    /// for NEW, its words changed, or when it is done (要改) a new one to the same cell. None: nothing names OLD, OLD was given
    /// 給過 (NEW is something else), or NEW is named already (given by hand). -> (whose, its number)
    fn review_again(&self, k: i64, old: &[u8], new: &[u8]) -> Option<(B, i64)> {
        if old.len() < 7 || new.len() < 7 || old[..7] == new[..7] {
            return None;
        }
        let d = self.data();
        if passed(&d).iter().any(|x| x.0.starts_with(&old[..7])) {
            return None;
        }
        let mut acts: Vec<(B, B)> = Vec::new(); // (whose, its words)
        for l in lines(&d) {
            let (f, ok) = fields(l);
            let e = fd(&f, 5);
            if ok && f[1] == b"act" {
                let x = after_bar(e);
                acts.push((if x.is_empty() { B::new() } else { x.to_vec() }, f[4].to_vec()));
            } else if ok && f[1] == b"give" {
                if let Some(a) = k0(pbar(e, 1)).and_then(|j| acts.get_mut((j as usize).wrapping_sub(1))) {
                    a.0 = pbar(e, 2).to_vec();
                }
            }
        }
        if acts.iter().enumerate().any(|(i, a)| i as i64 + 1 != k && has(&a.1, &new[..7])) {
            return None;
        }
        let mine = acts.get(k as usize - 1).map(|a| a.0.clone()).unwrap_or_default();
        let me = |a: &[u8]| a.is_empty() || a == mine || a == self.hagent || a == self.htab;
        let (i, (a, x)) = acts.iter().enumerate().rev().find(|(i, a)| *i as i64 + 1 != k && !me(&a.0) && has(&a.1, &old[..7]))?;
        let t = resha(x, old, new);
        let j = i as i64 + 1;
        let (j, args) = if self.act_done(j) {
            (acts.len() as i64 + 1, vec![b"act".to_vec(), self.tn.clone(), t, b"--agent".to_vec(), a.clone()])
        } else {
            (j, vec![b"act".to_vec(), self.tn.clone(), n(j), b"--text".to_vec(), t])
        };
        Run::new(self.sh, true, true).task(&args).ok().map(|()| (a.clone(), j))
    }
    /// task_askwho K : action K waits ask:<a tab or agent>: that one told who waits for its reply
    /// #377 B: on:<key> that no open action names: nobody will send it
    fn onwho(&self) {
        // (#693) subagent-<id>: kit's SubagentStop hook sends it
        if self.wkind != b"on" || self.wkey.starts_with(b"subagent-") || crate::Kit::from_env().on_nobody(Some(&self.wkey)).is_empty() {
            return;
        }
        let k = &self.wkey;
        self.warn(bb!("提醒：沒有哪項沒做完的行動提到 ", k, "，等於沒人會發 on:", k, "；給會做完那件事的格加一項：kit task act ", self.tn, " \"做完跑 kit event on ", k, " done\" --agent <格>，不然這項會一直等；你自己的背景指令做完會發的，不用理這句"));
    }
    fn askwho(&mut self, k: i64) -> R<()> {
        if self.wkind != b"ask" || self.pd.join(p(&self.wkey)).exists() {
            return Ok(());
        }
        let wk = self.wkey.clone();
        // (#377) an open action here given to the one asked: its being done is not an answer; waiting for it is act:#K
        let d = self.data();
        let mut c = 0;
        let mut g: Vec<i64> = Vec::new();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"act" {
                c += 1;
                if c != k && cell_same(after_bar(fd(&f, 5)), &wk) && !self.act_done(c) {
                    g.push(c);
                }
            }
        }
        if let Some(&j) = g.first() {
            self.warn(bb!("提醒：行動 #", n(j), " 是給 ", wk, " 的，它標完成不算回答；要等它做完那項，改成 kit task act ", self.tn, " ", n(k), " --wait act:#", n(j)));
        }
        let t = match self.atab(&wk) {
            Some(t) => t,
            None => {
                if wk.first() == Some(&b't') && wk.get(1).is_some_and(u8::is_ascii_digit) {
                    if wk.iter().any(|c| !(c.is_ascii_digit() || c.is_ascii_lowercase())) {
                        return Ok(());
                    }
                    wk.clone()
                } else {
                    return Ok(());
                }
            }
        };
        if t == self.htab {
            return Ok(());
        }
        // (the same wait set again within the hour: told then, not again; #152 action 65)
        let (w, lim, d) = (bb!("ask:", wk), self.sh.now() - 3600, self.data());
        let (mut c, mut pt, mut y) = (false, 0i64, false);
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if ok && f[1] == b"wait" && crate::awk::num(pbar(fd(&f, 5), 1)) == k as f64 && f[4] == w.as_slice() {
                if c && pt >= lim {
                    y = true;
                }
                c = true;
                pt = crate::awk::num(f[0]) as i64;
            }
        }
        if y {
            return Ok(());
        }
        let x = self.act_text(k);
        let ch = self.chan();
        let who = self.who_me();
        let tag = self.tag(&ch);
        self.wake1(b"", &t, &bb!("告訴 ", wk, "：行動 #", n(k), " 在等它回"), &bb!(tag, " ", who, " 在等你回（行動 #", n(k), "）：", x, "（回答時：kit task say ", self.tn, " --kind reply --answers ", n(k), " \"…\"；只回進度不加 --answers）"), &bb!("task:", self.tn, ":ask:", n(k)))
    }
}

/// " <tree>" of SHA (sha_tree, git here), else nothing: a reviewed or sent line's text after the sha
fn tree_sp(k: &[u8]) -> B {
    let t = cmd_out("git", &["rev-parse", "--verify", "--quiet", &format!("{}^{{tree}}", s(k))]).unwrap_or_default();
    if t.is_empty() {
        B::new()
    } else {
        bb!(" ", t)
    }
}

/// sha256sum < FILE (else shasum -a 256): its hex, as bash's file_hash reads it
fn sha256_of(f: std::fs::File) -> B {
    let (c, a): (&str, &[&str]) = if in_path("sha256sum").is_some() { ("sha256sum", &[]) } else { ("shasum", &["-a", "256"]) };
    let o = Command::new(c).args(a).stdin(f).stderr(Stdio::inherit()).output().map(|o| o.stdout).unwrap_or_default();
    o.split(|&c| c == b'\n').next().unwrap_or(b"").to_vec()
}

/// str_of KEY JSON : the first "KEY": "value" string's value
pub(crate) fn str_of(k: &[u8], j: &[u8]) -> B {
    let pat = bb!("\"", k, "\"");
    let mut i = 0;
    while let Some(pz) = index_of(&j[i..], &pat) {
        let mut q = i + pz + pat.len();
        while q < j.len() && is_space(j[q]) {
            q += 1;
        }
        if j.get(q) == Some(&b':') {
            q += 1;
            while q < j.len() && is_space(j[q]) {
                q += 1;
            }
            if j.get(q) == Some(&b'"') {
                if let Some(e) = j[q + 1..].iter().position(|&c| c == b'"') {
                    return j[q + 1..q + 1 + e].to_vec();
                }
            }
        }
        i = i + pz + 1;
    }
    B::new()
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn small() {
        assert_eq!(said_names("好了，等 home/t2 審，請 t3 看，給 qa 審".as_bytes()), vec![b"home/t2".to_vec(), b"t3".to_vec(), b"qa".to_vec()]);
        assert_eq!(said_names("t1d6 請 12/14（一）09:02 掛單，請 7 位看，等 home/t2 回".as_bytes()), vec![b"home/t2".to_vec()]);
        assert_eq!(said_names("等 t2 看".as_bytes()), Vec::<B>::new());
        // (#693) an example in quotes asks no one
        assert_eq!(said_names(&no_quoted("回話裡寫「請 t3 看」會被當派工，等 home/t2 審".as_bytes())), vec![b"home/t2".to_vec()]);
        assert_eq!(no_quoted("只有「開頭".as_bytes()), "只有「開頭".as_bytes());
        // (#1149) a draft's verdict wakes no one it does not name; code's, and one that says no draft's number, do
        for x in ["稿 3532 退回，錯一處", "稿 3532 退回，prompt 那段引錯", "草稿 #3697 核過：給過", "稿：41 要改兩句"] {
            assert!(!verdict(x.as_bytes()), "{x}");
        }
        for x in ["稿八退回，錯一處", "稿 3532 退回，commit 1a2b3c4d", "稿 3532 的 PR 975 要改", "1a2b3c4d 給過（稿 3532 用的）", "setup 1041 退回，稿 3532 先放", "commit 還沒推，要改（稿 3532）", "Setup 1041 退回，稿 3532 先放", "稿 3532 的 pr975 要改", "稿 1234567 退回", "要改"] {
            assert!(verdict(x.as_bytes()), "{x}");
        }
        // (#693) a number that can be looked up, not a size or a count
        let nb = |x: &str| numbered(x.as_bytes(), &["圖", "PR", "drawing_check"], 3..=6);
        for x in ["PR 975 已併", "PR：975", "圖 1240 退回", "drawing_check 240 退回"] {
            assert!(nb(x), "{x}");
        }
        for x in ["截圖 1200x800", "截圖 1200×800", "圖 300 張都看過", "圖 12", "圖 1234567", "XPR 975", "PR 已併 975"] {
            assert!(!nb(x), "{x}");
        }
        for x in ["library_open_classify limit=10 回空清單", "tutor_next_job：id=null", "wiki_queue_status waiting 0", "wiki_queue_status \"pending_total\": 0"] {
            assert!(came_empty(x.as_bytes()), "{x}");
        }
        for x in ["回空清單", "都看過了，waiting 0", "wiki_queue_status waiting 03", "wiki_queue_status waiting 0.5", "library_open_classify 分好 10 本"] {
            assert!(!came_empty(x.as_bytes()), "{x}");
        }
        assert!(why_left("不做了了".as_bytes()).is_empty());
        assert_eq!(why_left("跟 #3 重複，那邊做了".as_bytes()), "跟#3重複那邊做了".as_bytes());
        assert!(mach_path(b"mac:/a/b") && mach_path(b"ab:C:x") && !mach_path(b"m:/a") && !mach_path(b"/a:/b"));
        for (s, w) in [(" 裝好 home", "home"), ("放上 home  的 ", "home"), ("(win-build ", "win-build"), ("截圖 ", ""), ("首頁的", "")] {
            assert_eq!(word_before(s.as_bytes()), w.as_bytes(), "{s}");
        }
        // (#79) a sha: 7 or more hex with a digit (sha256, all digits too); green: only the ones its clause says are
        let sha256 = "d379fe51bbfb80b6560db99a59e84c650482062a96ea3001ea19ac79df21c324";
        assert_eq!(proof_shas(format!("Kit 1.106（8560169）、{sha256}、defaced、abc123、run 2026").as_bytes()), vec![b"8560169".to_vec(), sha256.as_bytes().to_vec()]);
        assert_eq!(said_green("t1h 給過 abc1234；ci 5e51a0f 全綠、讀 c369fa1d，def5678 CI green，5e51a0f 綠".as_bytes()), vec![b"5e51a0f".to_vec(), b"def5678".to_vec()]);
        assert_eq!(said_green("ABC1234F CI 過了；t1h 審過了 9a8b7c6；c0ffee12 ci過".as_bytes()), vec![b"abc1234f".to_vec(), b"c0ffee12".to_vec()]);
        // (#377 A) alike, other digits, unrelated
        let l = |a: &str, b: &str| like(&nw(a.as_bytes()), &nw(b.as_bytes()));
        assert!(l("kit task show 摺疊做完的行動", "kit task show 要摺疊做完的行動") >= 0.6);
        assert_eq!(l("修 parser 加測試", "修 parser 加測試 2"), 0.0);
        assert!(l("審 setup 662", "推 herdr-core 到 jay/main") < 0.6);
        assert_eq!(hhmm(b"9:05"), Some((9, 5)));
        assert_eq!(hhmm(b"24:00"), None);
        assert_eq!(Run::ymd(b"2026-12-10 15:30"), Some((2026, 12, 10, 15, 30)));
        assert_eq!(Run::ymd(b"12/10 15:30"), Some((-1, 12, 10, 15, 30)));
        // (#693) a day alone: 09:00; words after it, half a day: none
        assert_eq!([&b"12/26"[..], b"2026-12-26", b"2026/1/5"].map(Run::ymd), [Some((-1, 12, 26, 9, 0)), Some((2026, 12, 26, 9, 0)), Some((2026, 1, 5, 9, 0))]);
        assert_eq!([&b"12/26 x"[..], b"12/", b"2026-12", b"2026-12-", b"12/26 9"].map(Run::ymd), [None; 5]);
        assert_eq!([near_year(2026, 12, 1), near_year(2026, 12, 12), near_year(2026, 12, 11), near_year(2026, 7, 1), near_year(2026, 6, 1)], [2027, 2026, 2026, 2027, 2026]);
        assert_eq!(str_of(b"path", br#"{"ok": true, "path" : "/a/b"}"#), b"/a/b".to_vec());
        assert_eq!(shot_base(b"/x/.a b.png"), b"a_b.png".to_vec());
        let k = b"82571fa4cc";
        assert!(explicit_ok("#5792 新頭 82571fa4 給過（x），對。不過請確認".as_bytes(), k));
        assert!(explicit_ok("給過 82571FA4".as_bytes(), k) && explicit_ok("82571fa給過".as_bytes(), k));
        assert!(!explicit_ok("不給過 82571fa4".as_bytes(), k) && !explicit_ok("82571fa4 退一點，改好我就給過".as_bytes(), k));
        assert!(!explicit_ok("1234567aa 給過".as_bytes(), k));
        for x in ["等 t1h 給過 82571fa4 再合", "請 t1h 給過 82571fa4", "82571fa4 給過前請先 rebase", "不會給過 82571fa4", "82571fa4 給過後再推", "82571fa4 給過的那版有 bug"] {
            assert!(!explicit_ok(x.as_bytes(), k), "{x}");
        }
        for x in ["t1h 給過 82571fa4，可以推了", "home/t2j 已給過 82571fa4", "看了，reviewer 給過 82571fa4"] {
            assert!(!explicit_ok(x.as_bytes(), k), "{x}");
        }
        for x in ["t1h：給過 82571fa4", "PR 6410 給過 82571fa4", "kit 給過 82571fa4", "t1h 說的都改了，82571fa4 給過"] {
            assert!(explicit_ok(x.as_bytes(), k), "{x}");
        }
        // (#880) at the start, names and numbers before the sha; not one later in the line, nor another's sha first
        for x in ["給過 PR 6410 82571fa4：69 個測試過", "[#web #854] 給過 mods 82571fa4（含 1dc23c5）", "@t2h @t10v 給過 82571fa4", "reviewer：給過 PR 6410 82571fa4"] {
            assert!(head_is(x.as_bytes(), k, "給過") && !no_verdict(x.as_bytes()), "{x}");
        }
        for x in ["setup 928（82571fa4）：請 t1h 給過", "給過 PR 6410 1dc23c5a（含 82571fa4）", "給過前先看 82571fa4", "給過的是別版，82571fa4 還沒看", "82571fa4 可以合", "給過 PR 6410 82571fa4 前請先 rebase", "給過 82571fa4 後再推"] {
            assert!(!head_is(x.as_bytes(), k, "給過") && !explicit_ok(x.as_bytes(), k), "{x}");
        }
        for x in ["82571fa4：我只給意見，不算核准", "這不是核准：82571fa4 給過要 t1h 說", "自己提的不能自己給過 82571fa4", "82571fa4 不能給過"] {
            assert!(no_verdict(x.as_bytes()), "{x}");
        }
        // (#1086) a 要改 only as written for K
        for x in ["82571fa4 要改：少測試", "82571fa4：要改", "要改 82571fa4", "要改 PR 6410 82571fa4：少測試"] {
            assert!(explicit_fail(x.as_bytes(), k) || head_is(x.as_bytes(), k, "要改"), "{x}");
        }
        for x in ["舊的要改（56df9370）我不改口，行動 #12 現在等的是 review:82571fa4", "82571fa4 要改的都改了", "82571fa4 要改嗎", "82571fa4 不要改", "要改 56df9370，82571fa4 還沒看"] {
            assert!(!explicit_fail(x.as_bytes(), k) && !head_is(x.as_bytes(), k, "要改"), "{x}");
        }
    }
    #[test]
    fn review_sha_said() {
        // (#275) a file's sha256 by 16 or more of its start (8 is a 32-bit prefix a sender can grind a new file to), never 15
        // or one that goes on; a commit's by a prefix either way
        let f = b"2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881";
        assert!(sha_hit(f, b"2d711642b726b044") && sha_hit(f, b"2d711642b726b04401627c") && sha_hit(f, f));
        assert!(!sha_hit(f, b"2d711642b726b04") && !sha_hit(f, b"2d711642") && !sha_hit(f, b"2d711642b726b045") && !sha_hit(f, &[&f[..], b"0"].concat()));
        assert!(sha_hit(b"3328e69", b"3328e69aa0") && sha_hit(b"3328e69aa0", b"3328e69") && !sha_hit(b"3328e69", b"3328e6a"));
        // (#150 action 38) a whole commit sha the same: 16 of its start or more, 8 not (a commit's 8 are ground in minutes)
        let c = b"c78a13de17e04aa2b8a4381852950ba2c3dabd60";
        assert!(sha_hit(c, b"c78a13de17e04aa2") && sha_hit(c, c) && !sha_hit(c, b"c78a13de") && !sha_hit(c, b"c78a13de17e04aa"));
        assert!(explicit_ok("c78a13de17e04aa2 給過".as_bytes(), c) && !explicit_ok("c78a13de 給過".as_bytes(), c));
        // the shas said 給過 of, lower case: 「<sha> 給過」「給過 <sha>」, not one only near it, not one waited for or asked
        assert_eq!(ok_shas("t3：2D711642 給過，ci 5e51a0f 全綠".as_bytes()), vec![b"2d711642".to_vec()]);
        assert_eq!(ok_shas("給過 aaaa1111bbbb，再看 cccc2222dd".as_bytes()), vec![b"aaaa1111bbbb".to_vec()]);
        assert!(ok_shas("等 t3 給過 82571fa4 再合".as_bytes()).is_empty() && ok_shas("給過".as_bytes()).is_empty());
    }
}

/// (#305) the clause that ends at byte P of TX (from the last ， 。 ； , ; ！ ! or line start)
fn clause_before(tx: &[u8], p: usize) -> &[u8] {
    let h = &tx[..p];
    let mut s = 0;
    for sep in ["，", "。", "；", "！", ",", ";", "!", "\n"] {
        let sb = sep.as_bytes();
        if let Some(i) = h.windows(sb.len()).rposition(|w| w == sb) {
            s = s.max(i + sb.len());
        }
    }
    &h[s..]
}
/// (#305) word W at byte P of TX is said, not waited for or asked: nothing of 等 請 待 要 才 會 能 先 不 沒 未 in its clause before it,
/// none of 前 後 嗎 再 才 的 right after it (spaces and 了 skipped)
fn clean_at(tx: &[u8], p: usize, w: usize) -> bool {
    let c = clause_before(tx, p);
    if ["等", "請", "待", "要", "才", "會", "能", "先", "不", "沒", "未"].iter().any(|b| has(c, b.as_bytes())) {
        return false;
    }
    let mut a = &tx[p + w..];
    loop {
        if let Some(x) = a.strip_prefix(b" ") {
            a = x;
        } else if let Some(x) = a.strip_prefix("了".as_bytes()) {
            a = x;
        } else {
            break;
        }
    }
    !["前", "後", "嗎", "再", "才", "的"].iter().any(|b| a.starts_with(b.as_bytes()))
}
/// (#275, #150-38) W, a sha someone wrote, names X, one an action waits review:<it> for: a whole one (a file's sha256, 64; a
/// commit's, 40) by its first 16 or more; an old short wait (under 40) by a prefix either way (7 or more)
fn sha_hit(x: &[u8], w: &[u8]) -> bool {
    // (#150 action 38, t1h, t10v on c78a13de) a whole commit sha too: 8 of 40 are made to collide in minutes
    if x.len() >= 40 {
        w.len() >= 16 && x.starts_with(w)
    } else {
        x.starts_with(w) || w.starts_with(x)
    }
}
/// like_lessons' title of an old card: up to its first bracket (dates, quotes), 60 bytes at most, … when cut
fn like_title(ti: &[u8]) -> B {
    let s = String::from_utf8_lossy(ti);
    // (t1h on 5b202a3) one that starts with a bracket (「（夜裡）home-ci …」): from after it, not 「（）」
    let mut t = s.trim_start();
    while let Some(i) = t.strip_prefix('（').and_then(|r| r.find('）').map(|i| i + '（'.len_utf8() + '）'.len_utf8())).or_else(|| t.strip_prefix('(').and_then(|r| r.find(')').map(|i| i + 2))) {
        t = t[i..].trim_start();
    }
    let head = t.split(['（', '(']).next().unwrap_or("").trim_end();
    let c = office_cut(head.as_bytes(), 60);
    if c.len() < head.len() { bb!(c, "…") } else { c }
}
/// like_lessons' words of a title: each pair of CJK characters side by side, and each latin word (2 letters or more,
/// lowercase); nothing in round brackets (dates, who said it); what is in 「」 counts, it is the name of the thing (#1257)
fn title_words(t: &[u8]) -> std::collections::HashSet<String> {
    words_of(t, true)
}
/// (#492 action 326) words_of TEXT SKIP: title_words' words, those in brackets too unless SKIP
fn words_of(t: &[u8], skip: bool) -> std::collections::HashSet<String> {
    let mut o = std::collections::HashSet::new();
    let (mut run, mut word, mut deep) = (Vec::<char>::new(), String::new(), 0u32);
    for c in String::from_utf8_lossy(t).chars().chain([' ']) {
        match c {
            '（' | '(' => deep += 1,
            '）' | ')' => deep = deep.saturating_sub(1),
            _ => {}
        }
        let han = (deep == 0 || !skip) && ('\u{4e00}'..='\u{9fff}').contains(&c);
        let latin = (deep == 0 || !skip) && (c.is_ascii_alphanumeric() || (!word.is_empty() && "_.-".contains(c)));
        if !han {
            o.extend(run.windows(2).map(|w| w.iter().collect::<String>()));
            run.clear();
        }
        if !latin {
            if word.chars().count() >= 2 {
                o.insert(word.to_lowercase());
            }
            word.clear();
        }
        if han {
            run.push(c);
        } else if latin {
            word.push(c);
        }
    }
    o
}
/// (#492 action 326) like_asks TEXT ID REPLACED ITEMS : the questions in ITEMS (not ID, the one it replaces, nor a notice)
/// asking what TEXT asks, at most 2 lines: past its label (「要你同意：」), half of TEXT's words in theirs, 3 at least
/// (like_lessons, brackets counted: 「（訂閱到期，…）」 is what it asks); numbers under 3 digits (dates, times) no word
fn like_asks(text: &[u8], id: &[u8], rpl: &[u8], items: &[crate::pending::Item]) -> Vec<B> {
    // (a label with no ：, 「要你決定 Y」: its first 4 characters; 「要你決定 X」 and 「要你決定 Y」 are not alike)
    let body = |t: &[u8]| -> B {
        match index_of(t, "：".as_bytes()) {
            Some(i) => t[i + "：".len()..].to_vec(),
            None if t.starts_with("要你".as_bytes()) => String::from_utf8_lossy(t).chars().skip(4).collect::<String>().into_bytes(),
            None => t.to_vec(),
        }
    };
    let ws = |t: &[u8]| -> std::collections::HashSet<String> { words_of(&body(t), false).into_iter().filter(|w| w.len() >= 3 || !w.bytes().all(|c| c.is_ascii_digit())).collect() };
    let g = ws(text);
    if g.len() < 3 {
        return Vec::new();
    }
    let mut v: Vec<(usize, B)> = Vec::new();
    for x in items.iter().filter(|x| x.id != id && x.id != rpl && !x.fyi) {
        let s = ws(&x.what).intersection(&g).count();
        if s >= 3 && s * 2 >= g.len() {
            v.push((s, bb!("  站長還沒答的 ", x.id, "（", like_title(&body(&x.what)), "）像在問同一件事：是同一件就 kit pending done ", id, "，改等 --wait ask:", x.id)));
        }
    }
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().take(2).map(|x| x.1).collect()
}
/// (#305) TX says 「<sha> 給過」 or 「給過 <sha>」 (spaces between allowed), that 給過 clean_at, of a sha that is K or a prefix either way
/// (#585 action 48) TX names a setup by number: 「setup 833」 (setup-install, ~/setup/ are not), or by its file: 833-qt-disk.sh
/// (#1485: 「審（setup）1095-mac-backup.sh」 went to the channel's reviewer, whose word on it does not count)
fn names_setup(t: &[u8]) -> bool {
    let file = |w: &[u8]| {
        let d = w.iter().take_while(|c| c.is_ascii_digit()).count();
        (3..=5).contains(&d) && w.get(d) == Some(&b'-') && w.get(d + 1).is_some_and(u8::is_ascii_alphabetic) && w.ends_with(b".sh")
    };
    t.windows(5).enumerate().any(|(i, w)| w.eq_ignore_ascii_case(b"setup") && t[i + 5..].iter().find(|&&c| c != b' ').is_some_and(u8::is_ascii_digit))
        || t.split(|&c| !(c.is_ascii_alphanumeric() || b"-_.".contains(&c))).any(|w| file(w.strip_suffix(b".").unwrap_or(w)))
}
fn explicit_ok(tx: &[u8], k: &[u8]) -> bool {
    ok_shas(tx).iter().any(|w| sha_hit(k, w))
}
/// (#880) TX says itself that it is no pass: 「不算核准」「只給意見」「不能（自己）給過」
fn no_verdict(tx: &[u8]) -> bool {
    ["不算核准", "不是核准", "不算給過", "不是給過", "不算審查", "只給意見", "不能給過", "不能自己給過", "不能算給過"].iter().any(|w| has(tx, w.as_bytes()))
}
/// (#880) TX starts with V, 給過 or 要改 (after its [#x #N], @who, who：), then only names and numbers up to its first sha, K's: 「給過 PR 6410 <sha>：…」
fn head_is(tx: &[u8], k: &[u8], v: &str) -> bool {
    let mut a = tx.trim_ascii_start();
    if let Some(i) = a.starts_with(b"[").then(|| a.iter().position(|&c| c == b']')).flatten() {
        a = a[i + 1..].trim_ascii_start();
    }
    while a.starts_with(b"@") {
        a = a[a.iter().position(|&c| c == b' ').unwrap_or(a.len())..].trim_ascii_start();
    }
    let w = a.iter().position(|&c| !(c.is_ascii_alphanumeric() || b"-_/".contains(&c))).unwrap_or(a.len());
    a = a[w..].strip_prefix("：".as_bytes()).unwrap_or(a).trim_ascii_start();
    let Some(a) = a.strip_prefix(v.as_bytes()) else { return false };
    let e = a.iter().position(|&c| !(c.is_ascii_alphanumeric() || b" #-_./".contains(&c))).unwrap_or(a.len());
    let mut i = 0;
    for w in a[..e].split(|&c| c == b' ') {
        i += w.len();
        if (7..=64).contains(&w.len()) && w.iter().all(u8::is_ascii_hexdigit) && w.iter().any(u8::is_ascii_digit) {
            return sha_hit(k, &w.to_ascii_lowercase()) && !goes_on(&a[i..]) && !(v == "給過" && takes_back(a, i - w.len(), i));
        }
        i += 1;
    }
    false
}
/// (#880) what follows 「給過 <sha>」 makes it a time, not a pass: 「給過 <sha> 前請先 rebase」「… 後再推」
fn goes_on(a: &[u8]) -> bool {
    ["前", "後", "之前", "之後", "以前", "以後", "才", "再", "嗎"].iter().any(|w| a.trim_ascii_start().starts_with(w.as_bytes()))
}
/// 「K 要改」「K：要改」: a sha of K right before 要改 (not 「K 要改的都改了」「K 要改嗎」)
fn explicit_fail(tx: &[u8], k: &[u8]) -> bool {
    explicit(tx, k, "要改")
}
/// where in T the sha K is written (7 letters of it or more): from, to
fn sha_at(t: &str, k: &[u8]) -> Vec<(usize, usize)> {
    let mut o = Vec::new();
    let mut i = 0;
    for w in t.split(|c: char| !c.is_ascii_alphanumeric()) {
        let l = w.to_ascii_lowercase();
        if (7..=64).contains(&w.len()) && w.bytes().all(|c| c.is_ascii_hexdigit()) && (k.starts_with(l.as_bytes()) || l.as_bytes().starts_with(k)) {
            o.push((i, i + w.len()));
        }
        i += w.len() + t[i + w.len()..].chars().next().map_or(0, char::len_utf8);
    }
    o
}
/// 「不收回」「還沒收回」
fn not_back(t: &str) -> bool {
    ["不收回", "不用收回", "不要收回", "不會收回", "沒收回", "沒有收回", "未收回"].iter().any(|w| t.contains(w))
}
/// T without the shas and what joins them at its start: 「K1、K2（PR #3）…」
fn past_shas(mut t: &str) -> &str {
    loop {
        let n = [" ", "、", "和", "跟", "…", "~", "）", ")"].iter().find_map(|w| t.strip_prefix(w));
        // (（… not closed: the clause ended in it)
        let n = n.or_else(|| t.strip_prefix(['（', '(']).map(|x| x.split_once(['）', ')']).map_or("", |x| x.1)));
        let w = t.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(t.len());
        let Some(n) = n.or_else(|| (w >= 4 && t[..w].bytes().all(|c| c.is_ascii_hexdigit())).then(|| &t[w..])) else { return t };
        t = n;
    }
}
/// (#1203) T takes the pass of K back, as reviewers wrote it (12/10-12/25), in one clause: 「收回 app-ci K」, 「收回給過：K」, 「收回我對 app-ci K
/// 的給過」, 「收回我對 PR #3 的給過（K1、K）」; or K, then 收回 with only 我 要 也 的給過 or （…） between. Else 收回 is told of (t1h on
/// 0c8c64e7: 「這版補收回路徑（父 K）」, 「收回功能已隨 K 上線」)
fn took_back(t: &str, k: &[u8]) -> bool {
    // what follows 收回 or 收回給過 when it is done, not told of (「收回給過的缺口」, 「收回給過那段沒問題」, 「收回截圖」)
    let ends = |x: &str| x.trim_start().chars().next().is_none_or(|c| "了（(：:、改".contains(c));
    t.split(['，', '。', '；', '！', ';', ',', '\n']).filter(|c| c.contains("收回") && !not_back(c)).any(|c| {
        sha_at(c, k).into_iter().any(|(a, z)| {
            let mut r = &c[z..];
            if let Some((_, m)) = c[..a].split_once("收回") {
                let r = past_shas(r);
                // 收回, then at most what K is of: 「收回 app-ci K」, 「收回：K1 和 K」
                let bare = m.strip_prefix("給過").unwrap_or(m).chars().all(|c| c.is_ascii() || "：（）、和跟…".contains(c));
                let of = m.rfind("的給過（").is_some_and(|i| past_shas(&m[i + "的給過（".len()..]).is_empty());
                if !m.starts_with('的') && (r.starts_with("的給過") || r.starts_with("的「給過」") || of || bare && (r.is_empty() || ["給過", "也要改", "都要改"].iter().any(|w| r.starts_with(w)))) {
                    return true;
                }
            }
            // 「K 給過：收回給過的…都對」 is a pass
            if ["給過：", "給過:"].iter().any(|w| r.trim_start().starts_with(w)) {
                return false;
            }
            loop {
                let n = [" ", "）", ")", "：", ":", "我", "要", "也", "已經", "已", "先", "的", "「給過」", "給過"].iter().find_map(|w| r.strip_prefix(w));
                let n = n.or_else(|| r.strip_prefix('（').and_then(|x| x.split_once('）')).map(|x| x.1)).or_else(|| r.strip_prefix('(').and_then(|x| x.split_once(')')).map(|x| x.1));
                let Some(n) = n else { break };
                r = n;
            }
            r.strip_prefix("收回").is_some_and(|x| ends(x.strip_prefix("給過").unwrap_or(x)))
        })
    })
}
/// 「K V」: a word of TX that is K's sha (7 letters or more), then V
fn explicit(tx: &[u8], k: &[u8], v: &str) -> bool {
    let f = v.as_bytes();
    let mut i = 0;
    while i < tx.len() {
        let s = i;
        while i < tx.len() && tx[i].is_ascii_alphanumeric() {
            i += 1;
        }
        if i == s {
            i += 1;
            continue;
        }
        let w = tx[s..i].to_ascii_lowercase();
        let mut a = &tx[i..];
        while let Some(r) = a.strip_prefix(b" ").or_else(|| a.strip_prefix(b":")).or_else(|| a.strip_prefix("：".as_bytes())) {
            a = r;
        }
        if (7..=64).contains(&w.len()) && w.iter().all(u8::is_ascii_hexdigit) && sha_hit(k, &w) && a.strip_prefix(f).is_some_and(|z| !["的", "嗎"].iter().any(|x| z.starts_with(x.as_bytes()))) {
            return true;
        }
    }
    false
}
/// (#880, t2j 12/22) A, what comes before 「給過 <sha>」, ends in a cell's name (t1h, home/t2j, reviewer): that one's pass told on, not
/// the speaker's. 「t1h：給過 <sha>」 is not (a name and ： only say who speaks)
fn of_other(a: &[u8]) -> bool {
    let mut a = a.trim_ascii_end();
    for w in ["已經", "已", "也", "都"] {
        a = a.strip_suffix(w.as_bytes()).unwrap_or(a).trim_ascii_end();
    }
    let s = a.iter().rposition(|&c| !(c.is_ascii_alphanumeric() || b"/-_".contains(&c))).map_or(0, |i| i + 1);
    let w = &a[s..];
    let t = w.rsplit(|&c| c == b'/').next().unwrap_or(w);
    w == b"reviewer" || w == b"security" || (2..=5).contains(&t.len()) && t[0] == b't' && t[1..].iter().all(u8::is_ascii_alphanumeric) && t.iter().any(u8::is_ascii_digit)
}
/// (#275) the shas TX says 給過 of (explicit_ok's 「<sha> 給過」 or 「給過 <sha>」), lower case, as they come
fn ok_shas(tx: &[u8]) -> Vec<B> {
    pass_shas(tx).into_iter().filter(|x| !x.1).map(|x| x.0).collect()
}
/// (#1203, t9 on c9c2141d) the clause of TX its sha at A..Z is in says 收回 or 撤回: no pass, whatever the order (「K 給過要收回」, 「收回我的給過 K」);
/// ： and （ end it (「K 給過（收回上一則要改）」 is one), but not the ： right after 收回 (「收回：K 給過」)
fn takes_back(tx: &[u8], a: usize, z: usize) -> bool {
    let (p, n) = (s(&tx[..a]), s(&tx[z..]));
    let cut = |c: char| "，。；！;,\n：:（(）)".contains(c);
    let mut p = &p[..];
    let mut c = String::new();
    loop {
        let (r, l) = p.rfind(cut).map_or(("", p), |i| (&p[..i], &p[i..]));
        c.insert_str(0, l);
        if !l.starts_with(['：', ':']) || !["收回", "撤回", "收回給過", "撤回給過"].iter().any(|w| r.ends_with(w)) {
            break;
        }
        p = r;
    }
    c.push_str(n.split(cut).next().unwrap_or_default());
    let c = c.replace("撤回", "收回");
    c.contains("收回") && !not_back(&c)
}
/// ok_shas, and those told of another cell's pass (of_other: true)
fn pass_shas(tx: &[u8]) -> Vec<(B, bool)> {
    let mut o = Vec::new();
    let g = "給過".as_bytes();
    let mut i = 0;
    while i < tx.len() {
        if !tx[i].is_ascii_alphanumeric() {
            i += 1;
            continue;
        }
        let s = i;
        while i < tx.len() && tx[i].is_ascii_alphanumeric() {
            i += 1;
        }
        let w: B = tx[s..i].iter().map(|c| c.to_ascii_lowercase()).collect();
        if w.len() < 7 || w.len() > 64 || !w.iter().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let mut a = i;
        while a < tx.len() && tx[a] == b' ' {
            a += 1;
        }
        let mut b = s;
        while b > 0 && tx[b - 1] == b' ' {
            b -= 1;
        }
        if takes_back(tx, s, i) {
            continue;
        }
        if tx[a..].starts_with(g) && clean_at(tx, a, g.len()) {
            o.push((w, false));
        } else if tx[..b].ends_with(g) && clean_at(tx, b - g.len(), g.len()) && !goes_on(&tx[i..]) {
            o.push((w, of_other(&tx[..b - g.len()])));
        }
    }
    o
}

/// the year of a month MO given without one, in month M0 of year Y0: half a year or more back is next year's (2026-12: 「01/05」
/// was 2026-01-05, its wait over at once; five waits of 12/22 to 12/25)
fn near_year(y0: i64, m0: i64, mo: i64) -> i64 {
    y0 + i64::from(m0 - mo >= 6)
}
/// times T : the N of 「按 N 次」 in a step text (三次, 3 次, 3次), the biggest one, at least 1 (#433)
fn times(t: &[u8]) -> usize {
    let c: Vec<char> = String::from_utf8_lossy(t).chars().collect();
    let mut n = 1;
    for (i, &k) in c.iter().enumerate() {
        if k != '次' {
            continue;
        }
        let mut j = i;
        while j > 0 && c[j - 1] == ' ' {
            j -= 1;
        }
        let e = j;
        while j > 0 && (c[j - 1].is_ascii_digit() || "一二兩三四五六七八九十".contains(c[j - 1])) {
            j -= 1;
        }
        let w: String = c[j..e].iter().collect();
        let v = w.parse::<usize>().ok().or_else(|| match w.as_str() {
            "一" => Some(1), "二" | "兩" => Some(2), "三" => Some(3), "四" => Some(4), "五" => Some(5),
            "六" => Some(6), "七" => Some(7), "八" => Some(8), "九" => Some(9), "十" => Some(10),
            _ => None,
        });
        n = n.max(v.unwrap_or(1));
    }
    n
}
