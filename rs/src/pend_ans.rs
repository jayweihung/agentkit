//! kit pending answer | undo | sign-message (#291): as unix/kit's cmd_pending answer, undo, sign-message, the same bytes out and
//! written (decisions.log, the card's answer line, .answered/ to take it back, hc, kit event ask ... answered). Not done here (exit
//! 3, before anything is written or said): the tab only a parent process knows, a 驗收 answered 通過 whose card has actions to move
//! (pend_accept's new card), the pinned key file not readable.

use crate::pending::{self, Item};
use crate::sh::*;
use crate::task_w::{as_bash, die, json_or_null, norm, Run, Stop, R};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

macro_rules! bb {
    ($($x:expr),* $(,)?) => {{ let mut v: Vec<u8> = Vec::new(); $( v.extend_from_slice(AsRef::<[u8]>::as_ref(&$x)); )* v }};
}

const PEND_MAX: usize = 300;
const PEND_UNDO: i64 = 10;
const SIGN_PUB_PINNED: &str = "/etc/herdr/decision-sign.pub";
const USE_ANSWER: &str = "用法：kit pending answer <名字> <你的回答> [--from desktop|phone|terminal] [--sig 簽章 [--at 時間] [--host 主機]] [--json]";
const USE_UNDO: &str = "用法：kit pending undo <名字> [--from desktop|phone|terminal] [--json]";
const USE_SIGN: &str = "用法：kit pending sign-message <名字> <你的回答> [--at 時間] [--host 主機] [--json]";

fn env(k: &str) -> B {
    std::env::var_os(k).map(|v| v.into_encoded_bytes()).unwrap_or_default()
}
fn n(x: impl ToString) -> B {
    x.to_string().into_bytes()
}
fn name_ok(x: &[u8]) -> bool {
    !x.is_empty() && x[0] != b'.' && x.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
fn fld<'a>(f: &[&'a [u8]], i: usize) -> &'a [u8] {
    f.get(i).copied().unwrap_or(b"")
}
/// a card line as TASK_AWK takes it ($1 digits, NF >= 5): its fields
fn card_lines(d: &[u8]) -> impl Iterator<Item = Vec<&[u8]>> {
    lines(d).map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>()).filter(|f| f.len() >= 5 && digits(f[0]))
}

/// kit pending SUB ARGS (SUB: answer, undo, sign-message) : its exit code; 3: not done here (unix/kit does it)
pub fn main(sub: &[u8], args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    if let Some(c) = crate::task_w::far::pend_far(&sh, sub, args) {
        return c;
    }
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    r.json = if sub == b"undo" { args.iter().any(|a| a == b"--json") } else { args.iter().take_while(|a| a.as_slice() != b"--").any(|a| a == b"--json") };
    let res = if sub == b"undo" { undo(&mut r, args) } else { answer(&mut r, sub == b"sign-message", args) };
    match res {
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

/// pend_from FROM : where an answer came from (empty: terminal); sent here from another machine (KIT_TASKS_HERE on the cards'
/// machine): terminal, whatever it said; run by another machine's core (HC_PEER): terminal, always. But auto (nobody pressed, its time
/// came) stays auto (#1012): it says less than terminal, not more
fn pend_from(r: &Run, from: &[u8]) -> R<B> {
    if from == b"auto" {
        return Ok(from.to_vec());
    }
    if !env("HC_PEER").is_empty() {
        return Ok(b"terminal".to_vec());
    }
    let f: B = if from.is_empty() { b"terminal".to_vec() } else { from.to_vec() };
    if !matches!(f.as_slice(), b"desktop" | b"phone" | b"terminal" | b"check") {
        return die("usage", bb!("--from 只能是 desktop、phone、terminal、auto、check：", f));
    }
    if !env("KIT_TASKS_HERE").is_empty() && r.sh.office_get("tasks").is_empty() {
        return Ok(b"terminal".to_vec());
    }
    Ok(f)
}

/// pend_task ID SINCE : the card it was asked on (TN, TF), and whether that card is there (-s)
fn card_of(r: &mut Run, p: &Item) -> bool {
    let files = crate::Kit { conf: r.sh.conf.clone(), now: 0.0 }.task_files();
    r.tn = pending::task_of(p, &pending::cards_index(&files)).unwrap_or_default();
    r.tf = r.td.join(format!("{}.tsv", s(&r.tn)));
    !r.tn.is_empty() && r.tf.metadata().is_ok_and(|m| m.len() > 0)
}

/// hc send TAB MSG, --now (#305: 站長's answer, even while it works): (sent, what it said on failure: stdout and stderr, the new lines at the end taken off)
fn hc_send(r: &Run, t: &[u8], m: &[u8], id: &[u8]) -> (bool, B) {
    let (ok, o, e) = r.sh.send_now(t, m, &bb!("answer:", id));
    let mut a = bb!(o, e);
    while a.last() == Some(&b'\n') {
        a.pop();
    }
    (ok, a)
}

/// rm -f
fn rm_f(f: &Path) -> std::io::Result<()> {
    match crate::nf::remove_file(f) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        x => x,
    }
}
fn decisions(r: &Run) -> B {
    bb!(r.sh.conf.as_os_str().as_encoded_bytes(), "/decisions.log")
}
fn append(f: &[u8], l: &[u8]) -> bool {
    use std::io::Write as _;
    crate::nf::OpenOptions::new().append(true).create(true).open(p(f)).and_then(|mut o| o.write_all(l)).is_ok()
}

fn undo(r: &mut Run, a: &[B]) -> R<()> {
    let usage = || die::<()>("usage", USE_UNDO.into());
    let (mut id, mut from) = (B::new(), env("KIT_ANSWER_FROM"));
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--json" => i += 1,
            b"--from" => {
                if i + 1 >= a.len() {
                    return usage();
                }
                from = a[i + 1].clone();
                i += 2;
            }
            x => {
                if !id.is_empty() {
                    return usage();
                }
                id = x.to_vec();
                i += 1;
            }
        }
    }
    if !name_ok(&id) {
        return usage();
    }
    let mut pfrom = pend_from(r, &from)?;
    if pfrom == b"auto" || pfrom == b"check" {
        pfrom = b"terminal".to_vec(); // (#1012) neither the clock nor a check takes an answer back: whoever ran it did
    }
    let f = r.pd.join(".answered").join(p(&id));
    r.here_tab()?;
    if !f.is_file() {
        return die("not_found", bb!("沒有剛回答的 ", id, "（只有回答後 ", n(PEND_UNDO), " 秒內能收回）"));
    }
    let d = crate::nf::read(&f).unwrap_or_default();
    let mut ls = d.split(|&c| c == b'\n');
    let (at, text) = (ls.next().unwrap_or_default().to_vec(), ls.next().unwrap_or_default().to_vec());
    let at = if digits(&at) { n10(&at) } else { 0 };
    if r.sh.now() - at > PEND_UNDO {
        return die("too-late", bb!(id, " 回答超過 ", n(PEND_UNDO), " 秒了，不能收回：要改就請 agent 再問一次"));
    }
    let item = r.pd.join(p(&id));
    if item.exists() {
        return die("exists", bb!(id, " 又在等你了，不用收回"));
    }
    // sed '1,2d' : what follows its first two lines (as sed: a last line without a new line kept so)
    let rest: &[u8] = match d.iter().position(|&c| c == b'\n').and_then(|x| d[x + 1..].iter().position(|&c| c == b'\n').map(|y| x + 1 + y + 1)) {
        Some(k) => &d[k..],
        None => b"",
    };
    let tmp = r.pd.join(p(&bb!(id, ".tmp")));
    if crate::nf::write(&tmp, rest).and_then(|_| crate::nf::rename(&tmp, &item)).and_then(|_| rm_f(&f)).is_err() {
        return die("no-write", bb!("寫不進 ", r.pd.as_os_str().as_encoded_bytes()));
    }
    let _ = rm_f(&r.pd.join(p(&bb!(".tell-", id)))); // (not told yet: not told later)
    let pi = pending::parse(&id, rest); // (its agent gone: back anyway; kit pending prunes it)
    let host = pending::host();
    let on = card_of(r, &pi);
    let l = bb!(n(r.sh.now()), "\t", id, "\t", pi.what, "\t", "收回：", text, "\t", host, "\t", pi.tab, "\t", pi.agent, "\t\t\t", pfrom, "\t", r.htab, "\n");
    if !append(&decisions(r), &l) {
        return die("no-write", bb!("寫不進 ", decisions(r)));
    }
    if on {
        r.add(b"answer", &bb!("收回：", text), &id, None, b"")?;
    }
    let mut sent = false;
    if !pi.tab.is_empty() && r.sh.hc_path().is_some() {
        // the answer may still be queued there (its asker was busy): dropped, or it would be read after it was taken back
        if r.sh.hc_has("unqueue", "") {
            r.sh.hc_code(&[b"unqueue", &pi.tab, b"--key", &bb!("answer:", id)]);
        }
        // never silent: the agent told the answer does not count
        let (ok, o) = hc_send(r, &pi.tab, &bb!("[收回回答] ", pi.what, "：剛才回的「", text, "」不算，題目回到等站長"), &id);
        if ok {
            sent = true;
        } else {
            r.warn(bb!("沒送到 ", pi.tab, "（收回已經記下了）：", o));
        }
    }
    r.say(bb!("收回了 ", id, " 的回答「", text, "」，題目回到等你", if sent { bb!("（已告訴 ", pi.tab, "）") } else { B::new() }));
    if r.json {
        r.out_json(bb!(
            "{\"id\": ", json_s(&id), ", \"undone\": ", json_s(&text), ", \"sent\": ", if sent { "true" } else { "false" }, ", \"from\": ", json_s(&pfrom),
            ", \"host\": ", json_s(&host), ", \"tab\": ", json_or_null(&r.htab), "}"
        ));
    }
    Ok(())
}

fn answer(r: &mut Run, sm: bool, a: &[B]) -> R<()> {
    let usage = || die::<()>("usage", if sm { USE_SIGN } else { USE_ANSWER }.into());
    let (mut id, mut text, mut sig, mut at, mut host, mut from) = (B::new(), B::new(), B::new(), B::new(), B::new(), env("KIT_ANSWER_FROM"));
    let mut i = 0;
    while i < a.len() {
        match a[i].as_slice() {
            b"--json" => i += 1,
            k @ (b"--sig" | b"--at" | b"--host" | b"--from") => {
                if i + 1 >= a.len() {
                    return usage();
                }
                let v = a[i + 1].clone();
                match k {
                    b"--sig" => sig = v,
                    b"--at" => at = v,
                    b"--from" => from = v,
                    _ => host = v,
                }
                i += 2;
            }
            b"--" => {
                let rest = a[i + 1..].join(&b' ');
                text = bb!(text, if text.is_empty() { "" } else { " " }, rest);
                break;
            }
            x => {
                if id.is_empty() {
                    id = x.to_vec();
                } else {
                    text = bb!(text, if text.is_empty() { "" } else { " " }, x);
                }
                i += 1;
            }
        }
    }
    if !name_ok(&id) {
        return usage();
    }
    let mut pfrom = pend_from(r, &from)?;
    if !sig.iter().all(|&c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)) || !at.iter().all(u8::is_ascii_digit) {
        return usage();
    }
    if host.first() == Some(&b'.') || !host.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) {
        return usage();
    }
    if sig.is_empty() && !sm && !(at.is_empty() && host.is_empty()) {
        return usage();
    }
    if sig.len() > 200 || host.len() > 64 {
        return usage();
    }
    let text = norm(&text);
    if text.is_empty() {
        return usage();
    }
    if text.len() > PEND_MAX {
        return die("too-long", bb!("回答太長（最多 ", n(PEND_MAX), " bytes）"));
    }
    let items = pending::read_all(&r.pd);
    let Some(pi) = items.into_iter().find(|x| x.id == id) else { return die("not_found", bb!("沒有 ", id, " 這一項（打 kit pending 看有哪些）")) };
    if pi.sign && sig.is_empty() && !sm {
        return die("need-sig", "這題要按指紋簽（手機或 Mac 的 Herdr），不能直接回答".into());
    }
    // (#1012) auto is only the question's own --default, once its time came (a minute given: the machine whose patrol answers has its
    // own clock); said of anything else: whoever ran it answered
    let due = crate::awk::num(&pi.auto) as i64 <= r.sh.now() + 60;
    if pfrom == b"auto" && (pi.def.is_empty() || !due || text != norm(&pi.def)) {
        pfrom = b"terminal".to_vec();
    }
    // (the same of check: only 做好了 to a question that has one, and the check run again below)
    if pfrom == b"check" && (pi.check.is_empty() || text != "做好了".as_bytes()) {
        pfrom = b"terminal".to_vec();
    }
    let on = card_of(r, &pi); // asked in a task: the answer goes there too
    let at = if at.is_empty() { n(r.sh.now()) } else { at };
    let host = if host.is_empty() { pending::host() } else { host };
    let tn: B = if r.tn.is_empty() { b"-".to_vec() } else { r.tn.clone() };
    let msg = bb!("herdr-decision-v1\n", id, "\n", tn, "\n", pi.what, "\n", text, "\n", at, "\n", host);
    if sm {
        // the answer with --sig --at --host takes the same
        if r.json {
            r.out_json(bb!("{\"message\": ", json_s(&msg), ", \"at\": ", at, ", \"host\": ", json_s(&host), "}"));
        } else {
            put(false, &msg);
        }
        return Ok(());
    }
    r.here_tab()?; // where it was answered from: kept with it
    // (#259) his 通過 on a card's 驗收 closes the card; its open actions not his go to a new card: unix/kit's pend_accept
    let acc = on && text == "通過".as_bytes() && pi.what.starts_with("驗收".as_bytes()) && !card_done(&crate::nf::read(&r.tf).unwrap_or_default());
    if !sig.is_empty() {
        sig_check(r, &msg, &sig, &at)?; // (refused before anything is kept, #177)
    }
    // (a check kit does not run: his own word is what there is, not the clock's)
    if !pi.check.is_empty() && text == "做好了".as_bytes() && (matches!(pfrom.as_slice(), b"check" | b"auto") || (check_known(r, &pi) && !crate::swap::any(r.sh))) {
        // (#198: 做好了 checked first; not passed: the question stays)
        if let Err(why) = pend_check(r, &pi) {
            if pfrom != b"check" {
                recheck_bg(&id);
            }
            return die("check-failed", bb!("還沒好：", why, "（題目留著，好了再按一次）"));
        }
    }
    // (#492) the question taken first, by a rename: two cells' patrols answering its default at once (#295: two decisions, two
    // cards its actions moved to), or a tap and a patrol: only the one that took it goes on
    let Some(mine) = take(&r.pd, &id) else {
        // (#961) still there: nobody answered, this folder takes no writes (the cards being moved to another machine)
        if r.pd.join(p(&id)).is_file() {
            return die("no-write", bb!(id, " 沒有答到：這台現在寫不進（任務卡在搬家，或磁碟滿了）。題目還在，過兩分鐘再按一次"));
        }
        return die("not_found", bb!(id, " 剛剛已經有人答了（打 kit pending 看還有哪些）"));
    };
    if on {
        // (#300) jay's answer: a decision on the card (the default when no one answered in time: so marked; kit's own check
        // that a thing is done: not his)
        let mark: &[u8] = match pfrom.as_slice() {
            _ if as_bash() => b"", // (what only kit-rs does: left out where the two are compared)
            b"check" => b"",
            b"auto" => b"decision auto",
            _ => b"decision",
        };
        // (t1h on d37e76c3) not kept on the card: the question back, not lost in .taking- with its ask: never woken
        if let Err(e) = r.add(b"answer", &text, &id, None, mark) {
            let _ = crate::nf::rename(&mine, r.pd.join(p(&id)));
            return Err(e);
        }
        if pfrom == b"auto" {
            // (the answer is on the card already: a notice not written does not undo it)
            let _ = r.notice(&bb!(id, " 沒人按，時間到照預設答「", text, "」"), b"");
        }
    }
    let _ = crate::nf::create_dir_all(&r.sh.conf);
    let mut l = bb!(at, "\t", id, "\t", pi.what, "\t", text, "\t", host, "\t", pi.tab, "\t", pi.agent);
    l.extend_from_slice(&if sig.is_empty() { b"\t\t".to_vec() } else { bb!("\t", tn, "\t", sig) });
    l.extend_from_slice(&bb!("\t", pfrom, "\t", r.htab, "\n"));
    if !append(&decisions(r), &l) {
        let _ = crate::nf::rename(&mine, r.pd.join(p(&id))); // (not answered: the question back)
        return die("no-write", bb!("寫不進 ", decisions(r)));
    }
    // the words for the one who asked, until sent: this ended half way (#1149: his phone's 30 s): the patrol's tell_left
    let (told, tell) = (r.pd.join(p(&bb!(".tell-", id))), told_as(&pfrom, &pi.what, &text));
    let to_tell = !pi.tab.is_empty() && r.sh.hc_path().is_some();
    if to_tell {
        let _ = crate::nf::write(&told, b"");
    }
    let mut undo_at: Option<i64> = None; // kept PEND_UNDO seconds to take back (a signed one: not)
    let ad = r.pd.join(".answered");
    if sig.is_empty() && crate::nf::create_dir_all(&ad).is_ok() {
        let now = std::time::SystemTime::now();
        for e in crate::nf::read_dir(&ad).into_iter().flatten().flatten() {
            // find -type f -mmin +5 -exec rm -f
            let old = e.metadata().ok().filter(|m| m.is_file()).and_then(|m| m.modified().ok()).and_then(|t| now.duration_since(t).ok()).is_some_and(|d| d.as_secs() > 300);
            if old {
                let _ = crate::nf::remove_file(e.path());
            }
        }
        let d = crate::nf::read(&mine);
        if crate::nf::write(ad.join(p(&id)), bb!(at, "\n", text, "\n", d.as_deref().unwrap_or_default())).is_ok() && d.is_ok() {
            undo_at = Some(n10(&at) + PEND_UNDO);
        }
    }
    if rm_f(&mine).is_err() {
        return die("no-write", bb!("寫不進 ", r.pd.as_os_str().as_encoded_bytes()));
    }
    // an action waiting on it (--wait ask:ID): woken
    r.event(&[b"ask", &id, b"answered", b"--note", &text], &[("KIT_EVENT_FROM", &pfrom), ("JSON_OUT", b"")]);
    let mut sent = false;
    if to_tell {
        let (ok, o) = hc_send(r, &r.sh.now_tab(&pi.tab), &tell, &id); // (#693: its cell moved to another tab since)
        let _ = rm_f(&told);
        if ok {
            sent = true;
        } else {
            r.warn(bb!("沒送到 ", pi.tab, "（回答已經記下了）：", o));
        }
    }
    if on {
        tell_card(r, &pi, &id, &text, &pfrom);
    }
    if acc {
        accept(r, &id, &pfrom)?;
    }
    r.say(bb!("記下了你的回答：", id, if sent { bb!("（已告訴 ", pi.tab, "）") } else { B::new() }));
    if r.json {
        r.out_json(bb!(
            "{\"id\": ", json_s(&id), ", \"answer\": ", json_s(&text), ", \"sent\": ", if sent { "true" } else { "false" },
            ", \"undo\": ", undo_at.map_or(b"null".to_vec(), |f| bb!(n(f), "000")), ", \"from\": ", json_s(&pfrom), ", \"host\": ", json_s(&host),
            ", \"tab\": ", json_or_null(&r.htab), "}"
        ));
    }
    Ok(())
}

/// an answer, as the one who asked hears it
fn told_as(pfrom: &[u8], what: &[u8], text: &[u8]) -> B {
    let tag: &str = match pfrom {
        b"auto" => "[沒人按，時間到照預設]",
        b"check" => "[kit 檢查過了]",
        _ => "[你的回答]",
    };
    bb!(tag, " ", what, "：", text)
}
/// the answers whose sender was ended before the one who asked was told (.tell-ID, over a minute old): sent now, once each. What was
/// answered, and to whom, as decisions.log has it, never as that file does: a GPT in its sandbox writes there, not in the log
pub(crate) fn tell_left(r: &Run) {
    let mut log: Option<B> = None;
    for e in crate::nf::read_dir(&r.pd).into_iter().flatten().flatten() {
        let n = e.file_name().into_encoded_bytes();
        let Some(id) = n.strip_prefix(b".tell-".as_slice()) else { continue };
        let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 60);
        if old && crate::nf::remove_file(e.path()).is_ok() {
            let log = log.get_or_insert_with(|| crate::nf::read(p(&decisions(r))).unwrap_or_default());
            let row = lines(log).map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>()).filter(|f| f.len() > 9 && f[1] == id).last();
            // (within the day: one long done is not said again; one taken back neither)
            // (nor while a question by that name is asked again: the old answer would be taken for its)
            let Some(f) = row.filter(|f| r.pd.join(p(id)).symlink_metadata().is_err() && !f[5].is_empty() && !f[3].starts_with("收回：".as_bytes()) && r.sh.now() - n10(f[0]) < 86400) else { continue };
            let to = &r.sh.now_tab(f[5])[..];
            let ok = r.sh.tell_send(to, &told_as(f[9], f[2], f[3]), Some(&bb!("answer:", id)), None);
            r.say(bb!(id, " 的回答上次沒送到 ", to, if ok { "：補送了" } else { "：補送也沒送到（回答已經記下了）" }));
        }
    }
}

/// pend_tell_card ID TEXT : the card's takers and the owners of its actions not done hear the answer (not the one who asked, not this tab)
fn tell_card(r: &Run, pi: &Item, id: &[u8], text: &[u8], pfrom: &[u8]) {
    let (ch, tabs) = r.tabs();
    // (#1012) who answered: not 站長 when no one pressed, or kit's own check did
    let (who, at): (&str, B) = match pfrom {
        b"auto" => ("沒人按，時間到照預設答 ", B::new()),
        b"check" => ("kit 檢查過了 ", B::new()),
        _ => ("站長答了 ", bb!("在 ", if pfrom.is_empty() { b"terminal".as_slice() } else { pfrom }, " 答的；")),
    };
    let msg = bb!("[#", if ch.is_empty() { B::new() } else { bb!(ch, " #") }, r.tn, "] ", who, id, "：「", text, "」（", at, "題目：", pi.what, "）");
    let mut ts: Vec<B> = tabs.into_iter().map(|(t, _)| t).collect();
    // each open action's owner (act: its extra after the first |; give: its new owner), in awk's order of the numbers (gawk: ascending)
    let mut o: std::collections::BTreeMap<i64, B> = Default::default();
    let mut k = 0i64;
    for f in card_lines(&crate::nf::read(&r.tf).unwrap_or_default()) {
        let x = fld(&f, 5);
        match f[1] {
            b"act" => {
                k += 1;
                o.insert(k, x.iter().position(|&c| c == b'|').map_or(x, |q| &x[q + 1..]).to_vec());
            }
            b"give" => {
                let mut g = x.split(|&c| c == b'|');
                let j = crate::awk::num(g.next().unwrap_or_default()) as i64;
                if let Some(x) = o.get_mut(&j) {
                    *x = g.next().unwrap_or_default().to_vec(); // (done already: stays done)
                }
            }
            b"actdone" => {
                o.remove(&(crate::awk::num(x) as i64));
            }
            _ => {}
        }
    }
    for a in o.into_values().filter(|a| !a.is_empty()) {
        if a.contains(&b'/') {
            ts.push(a);
        } else if let Some(t) = r.sh.agent_tab_in(&a, &ch) {
            ts.push(t);
        }
    }
    // (#693: an answer about one PR to 15 teachers with nothing to do with it) a crowded card: its first tab only, as say_to
    let crowd = ts.iter().collect::<std::collections::HashSet<_>>().len() > crate::card::CROWD;
    let mut seen: Vec<B> = Vec::new();
    for t in ts.into_iter().take(if crowd { 1 } else { usize::MAX }) {
        if !t.iter().any(|&c| c != b' ' && c != b'\t') || seen.contains(&t) {
            continue;
        }
        seen.push(t.clone());
        if t == pi.tab || t == r.sh.now_tab(&pi.tab) || t == r.htab {
            continue;
        }
        // (#693: of 826 told with no action waiting for it, 49% did something on the card in 20 minutes, 37% in any 20 before) the
        // first of the card now; the others at their turn's end. Who waits for it (ask:) is woken by its event
        r.sh.tell_tier(if seen.len() == 1 { "now" } else { "digest" }, &t, &msg, Some(&bb!("task:", r.tn, ":answer:", id)), None);
    }
}

/// the card done (its last done, or set state, line says so)
fn card_done(d: &[u8]) -> bool {
    let mut done = false;
    for f in card_lines(d) {
        if f[1] == b"done" || (f[1] == b"set" && fld(&f, 5) == b"state") {
            done = f[1] == b"done" || f[4] == b"done";
        }
    }
    done
}

/// what pend_accept moves: the open actions not jay's (owner: its --agent, else who wrote it), "k, agent, tab, after (renumbered),
/// extra, wait, eta, owner, text" each; not one that only waits for this 驗收 (pure_wait: done with the card, #152 action 58),
/// those in the second list
fn moves(d: &[u8], id: &[u8]) -> (Vec<[B; 9]>, Vec<i64>) {
    let (mut k, mut a, mut b, mut tx, mut af, mut ex) = (0i64, HashMap::<i64, B>::new(), HashMap::<i64, B>::new(), HashMap::<i64, B>::new(), HashMap::<i64, B>::new(), HashMap::<i64, B>::new());
    let (mut w, mut e, mut w0) = (HashMap::<i64, B>::new(), HashMap::<i64, B>::new(), HashMap::<i64, B>::new());
    let mut open = std::collections::BTreeSet::new();
    for f in card_lines(d) {
        let x = fld(&f, 5);
        let mut pp = x.split(|&c| c == b'|');
        let j = crate::awk::num(pp.next().unwrap_or_default()) as i64;
        let p2 = pp.next().unwrap_or_default().to_vec();
        match f[1] {
            b"act" => {
                k += 1;
                tx.insert(k, f[4].to_vec());
                a.insert(k, f[2].to_vec());
                b.insert(k, f[3].to_vec());
                let q = x.iter().position(|&c| c == b'|');
                af.insert(k, q.map_or(x.to_vec(), |q| x[..q].to_vec()));
                ex.insert(k, q.map_or(B::new(), |q| x[q + 1..].to_vec()));
                open.insert(k);
            }
            b"give" => {
                ex.insert(j, p2);
            }
            b"wait" => {
                w.insert(j, f[4].to_vec());
                w0.insert(j, f[4].to_vec()); // (met or not: what it was waiting for)
                e.insert(j, p2);
            }
            b"met" => {
                w.remove(&j);
            }
            b"actdone" => {
                open.remove(&j);
            }
            _ => {}
        }
    }
    let g = |m: &HashMap<i64, B>, i: i64| m.get(&i).cloned().unwrap_or_default();
    let ow = |i: i64| [g(&ex, i), g(&a, i), g(&b, i)].into_iter().find(|x| !x.is_empty()).unwrap_or_default();
    let acc: Vec<i64> = (1..=k).filter(|i| open.contains(i) && pure_wait(&g(&tx, *i), &g(&w0, *i), id)).collect();
    let mut nw = HashMap::new();
    for i in 1..=k {
        if open.contains(&i) && !acc.contains(&i) && !ow(i).is_empty() && ow(i) != b"jay" {
            let m = nw.len() as i64 + 1;
            nw.insert(i, m);
        }
    }
    let mv = (1..=k)
        .filter(|i| nw.contains_key(i))
        .map(|i| {
            let af2: Vec<B> = g(&af, i).split(|&c| c == b',').filter_map(|x| nw.get(&(crate::awk::num(x) as i64)).map(|v| n(v))).collect();
            let (wt, et) = if w.contains_key(&i) { (g(&w, i), g(&e, i)) } else { (B::new(), B::new()) };
            [n(i), g(&a, i), g(&b, i), af2.join(&b","[..]), g(&ex, i), wt, et, ow(i), g(&tx, i)]
        })
        .collect();
    (mv, acc)
}

/// pure_wait TEXT WAIT ID : an action that only waits for jay's 驗收 ID (t1h's reviews of 0cef8e1, 551d811, c5d8a73): its words
/// start with 等, say nothing to do after it (no 後, no ：/:; no ，；就 再, in brackets or not, nor a thing to do in brackets: 合 推
/// 刪 收回 …; 過了收卡 / 就收卡 is fine; 「…答了就收卡」 waiting ask:ID need not start with 等), and it waits for this question (ask:ID: about jay or 驗收, 等站長…, 等 jay…) or for nothing (then
/// 驗收 in it). 「站長驗收 X 通過後：做 Y」, 「驗收後合 main」, 「等站長驗收，過了就合 main」, 「等站長驗收（過了就合 main）」,
/// 「等站長決定要不要加手機金鑰」: something to do, or not this question, moved
/// words of a thing to do (pure_wait)
const DO: [&str; 14] = ["合", "推", "刪", "收回", "上線", "部署", "發", "改", "寫", "做", "跑", "送", "裝", "開"];
fn pure_wait(t: &[u8], w: &[u8], id: &[u8]) -> bool {
    let ask = w == bb!("ask:", id);
    // (#507) accept() runs on 通過 only: for this question 「…答了：通過就收卡；要改就派 X」's 要改 half is the other answer's
    let mut s = String::from_utf8_lossy(t).into_owned();
    if ask {
        // (#1235) 「驗收題掛出來後改等 ask:ID：通過就收卡」: what hanging it took is behind it. Only that: 「驗收通過後合 main，改等 …」
        // still has a thing to do
        let now = format!("改等 {}", String::from_utf8_lossy(w));
        if let Some(i) = s.find(&now) {
            let front = &s[..i];
            // (the question hung, not 「修掛掉的服務」)
            let hung = front.rfind('掛').is_some_and(|k| {
                let (b, a) = (&front[..k], &front[k + '掛'.len_utf8()..]);
                (b.ends_with('題') || b.ends_with("驗收") || ["驗收", "一題", "題"].iter().any(|x| a.starts_with(x))) && !DO.iter().any(|x| a.contains(x))
            });
            if hung && !["通過", "過了", "答了"].iter().any(|x| front.contains(x)) {
                s.drain(..i + now.len());
            }
        }
        // (#1274) a note for closing the card (「；下次先查：…」) is no next step
        for x in ["；要改", "，要改", "；不通過", "，不通過", "；下次先查", "，下次先查", "；下次先看", "，下次先看", "；下次怎麼改", "，下次怎麼改"] {
            if let Some(i) = s.find(x) {
                s.truncate(i);
            }
        }
        // (#874) nor is the other answer's 「，沒過就修」: that clause only
        for x in ["；沒過", "，沒過"] {
            if let Some(i) = s.find(x) {
                let n = i + x.len();
                let end = s[n..].find(['，', '；', '。']).map_or(s.len(), |k| n + k);
                s.drain(i..end);
            }
        }
        s = s.replace("掛「驗收」", "掛驗收").replace("掛一題「驗收」", "掛一題驗收");
        s = s.replace("：通過就收卡", "就收卡").replace("，通過就收卡", "就收卡").replace("通過就收卡", "就收卡").replace("掛一題驗收", "掛驗收");
        // (#492 action 141) the card's own 驗收 (accept-N, kit's name for it): the action waiting for it is that 驗收, done once
        // 通過, whatever else its words say (「驗收（accept-599）過了就收電腦這段，手機等 t56k 行動 3、5」 was moved to a new card
        // the taker then had to close too); one with something to do after 通過 (…後…, or a thing to do: 合 推 部署 …, as `more`
        // below; review 9e58653: 「等站長驗收，過了就合 main」 kept moved) still moved
        // (#846) 「…有答（或 24h 預設通過）後收卡」: what comes after is only closing the card, as 就收卡
        let mut s2 = s.replace("之後收卡", "就收卡").replace("後收卡", "就收卡");
        // (#874, #1274) it hung this very question, so what it says before that is behind it (「照使用者的動作試過、開等你頁…都過就
        // 掛驗收給站長」 was moved for its 開); not when that speaks of after the 驗收 too (「驗收後推 tag，先掛驗收題」)
        let hung = s2.rfind("掛驗收");
        if let Some(i) = hung.filter(|&i| !["驗收", "通過", "過了", "答了"].iter().any(|x| s2[..i].replace("掛驗收", "").contains(x))) {
            s2.drain(..i);
        }
        if id.starts_with(b"accept-") && !s2.contains('後') && !DO.iter().any(|x| s2.contains(x)) {
            return true;
        }
        // (#423) the action that hung this question (「…掛驗收給站長（--default 通過）」): hung and answered; nothing after it
        if let Some(i) = s.rfind("掛驗收") {
            let mut d = 0;
            let after: String = s[i + "掛驗收".len()..].chars().filter(|&c| match c {
                '（' | '(' => { d += 1; false }
                '）' | ')' if d > 0 => { d -= 1; false }
                _ => d == 0,
            }).collect();
            if !['，', '；', '：', ':', '就', '再', '後'].iter().any(|&c| after.contains(c)) && !after.contains("然") {
                return true;
            }
        }
    }
    let t = s.as_bytes();
    let has = |x: &str| crate::sh::index_of(t, x.as_bytes()).is_some();
    let st = |x: &str| t.starts_with(x.as_bytes());
    // (#456) waiting for this question and saying the card closes then (「站長驗收題答了就收卡」): not starting with 等 is fine
    let close = ask && has("收卡");
    // (the words, 過了收卡 / 就收卡 taken out: one more thing to do if ， ； 就 or 再 is left; in （…） or (…), a thing to do too)
    let u = String::from_utf8_lossy(t).replace("，過了收卡", "").replace("過了收卡", "").replace("就收卡", "");
    let (mut br, mut out, mut d) = (String::new(), String::new(), 0);
    for c in u.chars() {
        match c {
            '（' | '(' => d += 1,
            '）' | ')' if d > 0 => d -= 1,
            _ if d > 0 => br.push(c),
            _ => out.push(c),
        }
    }
    // (#295: 「…回了就收卡（預設通過，24 小時）」 was moved) a ， in brackets is no next step; ； 就 再 there still are
    let more = ['，', '；', '就', '再'].iter().any(|&c| out.contains(c))
        || ['；', '就', '再'].iter().any(|&c| br.contains(c))
        || DO.iter().any(|x| br.contains(x));
    (st("等") || close) && !has("後") && !has("：") && !has(":") && !more && if ask { has("驗收") || has(&String::from_utf8_lossy(id)) || st("等站長") || st("等jay") || st("等 jay") } else { w.is_empty() && has("驗收") }
}

/// pend_accept : (#259) jay answered 通過 to card N's 驗收 question ID: its open actions not his move to a new card 「#N 的後續：
/// <its title, 30 characters>」 (same channel, takers, owner, text, wait), their owners told the new numbers; the card done now
fn accept(r: &mut Run, id: &[u8], pfrom: &[u8]) -> R<()> {
    // (#1012) no one pressed: not said to be his
    let by = if pfrom == b"auto" { "沒人按，照預設通過" } else { "站長驗收通過" };
    let (o, of) = (r.tn.clone(), r.tf.clone());
    let d = crate::nf::read(&of).unwrap_or_default();
    let (mut x, acc) = moves(&d, id);
    // (#956) a rule of the card's still on: it stays open, its actions on it
    let every = !crate::task_w::every::live(&d).is_empty();
    // (#1322; #458, #847, #1274: each a new way to say it, moved to a new card with only 「收卡」 on it) all that is left says it
    // closes the card: it stays, and that cell (woken by what it waits for) closes it, with the reason in its own words
    let own: Vec<B> = if !every && x.iter().all(|y| crate::sh::index_of(&y[8], "收卡".as_bytes()).is_some()) { x.iter().map(|y| bb!("#", y[0])).collect() } else { Vec::new() };
    let stay = every || !own.is_empty();
    if stay {
        x.clear();
    }
    let (ch, tk) = r.tabs();
    let (mut m, mut c, mut w) = (B::new(), 0, Vec::<(B, B)>::new());
    let mut fix: Option<(B, B)> = None;
    if !x.is_empty() {
        let mut ti = B::new();
        for f in card_lines(&d) {
            if f[1] == b"new" || (f[1] == b"set" && fld(&f, 5) == b"title") {
                ti = f[4].to_vec();
            }
        }
        let mut ti = &ti[..];
        // a 後續 card's own 後續: 「#M 的後續：<the first title>」, not 「#M 的後續：#N 的後續：…」
        while let Some(i) = ti.strip_prefix(b"#").and_then(|r| r.iter().position(|c| !c.is_ascii_digit()).filter(|&k| k > 0).and_then(|k| r[k..].strip_prefix(" 的後續：".as_bytes()))) {
            ti = i;
        }
        let ti = uhead(ti, 30);
        let ow = x[0][7].clone();
        let title = bb!("#", o, " 的後續：", ti);
        let tab_like = (ow.first() == Some(&b't') && ow.get(1).is_some_and(u8::is_ascii_digit)) || ow.contains(&b'/');
        if tab_like {
            r.task_make_as(&title, &ch, Some((b"", &ow)))?;
        } else {
            r.task_make_as(&title, &ch, Some((&ow, b"")))?;
        }
        m = r.tn.clone();
        for (t, a) in &tk {
            if !t.is_empty() || !a.is_empty() {
                r.add(b"take", b"", b"", Some((a, t)), b"")?;
            }
        }
        // (#678 12/19) waiting for an action of this card that moves too: for its new number, or it never comes (act:585#34)
        let wo = bb!("act:", o, "#");
        let nk = |k: &[u8]| x.iter().position(|y| y[0] == k).map(|i| bb!("act:", m, "#", n(i + 1)));
        for [k, a, b, af, ex, wt, eta, ow, tx] in &x {
            c += 1;
            r.add(b"act", tx, &bb!(af, "|", ex), Some((a, b)), b"")?;
            if !wt.is_empty() {
                let wt = wt.strip_prefix(&wo[..]).and_then(nk).unwrap_or_else(|| wt.clone());
                r.add(b"wait", &wt, &bb!(n(c), "|", eta), Some((b"", b"")), b"")?;
            }
            w.push((ow.clone(), bb!("#", k, "→#", n(c))));
        }
        // (#1034) the Claude model and account set on them, and on whom the card has (「claude#K」: its new number), by whom it was
        for f in card_lines(&d).filter(|f| f[1] == b"set") {
            let e = fld(&f, 5);
            let to = match e.strip_prefix(b"claude#") {
                Some(k) => x.iter().position(|y| y[0] == k).map(|i| bb!("claude#", n(i + 1))),
                None => e.starts_with(b"claude:").then(|| e.to_vec()),
            };
            if let Some(to) = to {
                r.add(b"set", f[4], &to, Some((f[2], f[3])), b"")?;
            }
        }
        // (#1262) what it is for, its limits and how it is checked come along: the new card had none, and no one it stopped to ask
        for k in [&b"goal"[..], b"bounds", b"verify"] {
            if let Some(f) = card_lines(&d).filter(|f| f[1] == b"set" && fld(f, 5) == k).last().filter(|f| !f[4].is_empty()) {
                r.add(b"set", f[4], k, Some((f[2], f[3])), b"")?;
            }
        }
        r.notice(&bb!("從 #", o, " 搬過來：", by, " ", id, "，那張收了"), b"")?;
        // (#1061) one another product's cell has: its reason comes along (far_note's words on the old card); one with none stays
        // its own, and a cell of this channel gets an action to give it to theirs
        let (mut out, mut to) = (Vec::<B>::new(), B::new());
        for (i, y) in x.iter().enumerate() {
            let Some((of, ags)) = r.other_product(&y[7]) else { continue };
            let nk = n(i + 1);
            let had = bb!("行動 #", y[0], " 給了別的頻道的格 ", y[7], "，因為：");
            if let Some(w) = card_lines(&d).filter(|f| f[1] == b"notice").filter_map(|f| f[4].strip_prefix(&had[..])).last() {
                r.notice(&bb!("行動 #", nk, " 給了別的頻道的格 ", y[7], "，因為：", w), b"")?;
                continue;
            }
            out.push(bb!("#", nk, "（", y[7], "，#", of, " 的格）"));
            // one that was on the old card, else the channel's first
            let a: Vec<&[u8]> = ags.split(|&c| c == b',').map(|x| x.trim_ascii()).filter(|x| !x.is_empty()).collect();
            to = a.iter().find(|x| tk.iter().any(|(t, _)| t == *x)).or(a.first()).map(|x| x.to_vec()).unwrap_or_default();
        }
        if !out.is_empty() {
            let tx = bb!("改派給 #", ch, " 的格：行動 ", out.join("、".as_bytes()), " 搬過來時還在別的頻道的格手上，沒寫為什麼；真的要它做：--agent 還是它，加 --why");
            r.add(b"act", &tx, &bb!("|", to), Some((b"kit", b"")), b"")?;
            fix = Some((to, bb!("行動 #", n(c + 1), " 派給你了：", tx)));
        }
    }
    r.tn = o.clone();
    r.tf = of;
    let pf = bb!(by, "：", id, "（#", o, " 的驗收題）");
    for k in &acc {
        // (#152 action 58: the action that waited for this 驗收 is done now, not moved)
        if !r.kit(&[b"task", b"act", &o, &n(k), b"done", b"--proof", &pf], &[("JSON_OUT", b""), ("QUIET", b"1"), ("KIT_TASKS_HERE", b"1"), ("KIT_AUTODONE", b"1")]) {
            r.warn(bb!("#", o, " 的行動 #", n(k), " 沒標成做完（", by, " ", id, "）"));
        }
    }
    if stay {
        let why = if every {
            "卡上還有定期在跑，卡留著".as_bytes().to_vec()
        } else {
            bb!("行動 ", own.join("、".as_bytes()), " 做完由那一格收卡，卡留著：kit task done ", o, " \"<真的原因；下次先查哪裡>\" --proof \"<證據>\"")
        };
        r.notice(&bb!(by, "；", why), b"")?;
        r.say(bb!("#", o, " ", by, "；", why));
        return Ok(());
    }
    let mv = if m.is_empty() { B::new() } else { bb!("；還沒做完的 ", n(c), " 項搬到 #", m) };
    r.notice(&bb!(by, "，這張收了", mv), b"")?;
    if !r.kit(&[b"task", b"done", &o, by.as_bytes(), b"--proof", &pf, b"--all"], &[("JSON_OUT", b""), ("QUIET", b"1"), ("KIT_TASKS_HERE", b"1"), ("KIT_AUTODONE", b"1")]) {
        r.warn(bb!("#", o, " 沒收成（", by, " ", id, "）"));
        return Ok(());
    }
    r.say(bb!("#", o, " ", by, "，收卡了", mv));
    // (#1322) closed by kit: its 下次怎麼改 says only who passed it. Its taker, at its turn's end, may say the real one
    // (alldone's key: in place of 「行動都做完了…就 kit task done」 of the action just marked, the card closed since)
    if let Some(t) = tk.iter().map(|(t, _)| t).find(|t| !t.is_empty()).filter(|t| **t != r.htab && r.sh.hc_path().is_some()) {
        let chs = if ch.is_empty() { B::new() } else { bb!(ch, " #") };
        r.sh.tell_tier("digest", t, &bb!("[#", chs, o, "] ", by, "，kit 收了。修過問題的補一句給下一個人（沒有就不用）：kit task done ", o, " \"<真的原因；下次先查哪裡>\" --proof \"<證據>\""), Some(&bb!("task:", o, ":alldone")), None);
    }
    if m.is_empty() {
        return Ok(());
    }
    for (t, _) in &tk {
        if !t.is_empty() {
            r.take_tab_pub(t, &m);
        }
    }
    let mut seen: Vec<&B> = Vec::new();
    for (ow, _) in &w {
        if ow.is_empty() || seen.contains(&ow) {
            continue;
        }
        seen.push(ow);
        let t = if ow.contains(&b'/') { Some(ow.clone()) } else { r.atab(ow) };
        let Some(t) = t else { continue };
        if t == r.htab {
            continue;
        }
        let pl: Vec<B> = w.iter().filter(|x| &x.0 == ow).map(|x| x.1.clone()).collect();
        let chs = if ch.is_empty() { B::new() } else { bb!(ch, " #") };
        if r.sh.hc_path().is_some() {
            r.sh.tell_tier("now", &t, &bb!("[#", chs, m, "] ", by, " #", o, "，那張收了；你還沒做完的行動搬到 #", m, "（", pl.join("、".as_bytes()), "），之後用 kit task act ", m, " <新編號> …"), Some(&bb!("task:", m, ":moved")), None);
        }
    }
    if let Some((to, tx)) = fix {
        let t = if to.contains(&b'/') { Some(to) } else { r.atab(&to) };
        if let Some(t) = t.filter(|t| *t != r.htab && r.sh.hc_path().is_some()) {
            r.sh.tell_tier("now", &t, &bb!("[#", ch, " #", m, "] ", tx), Some(&bb!("task:", m, ":act:", n(c + 1))), None);
        }
    }
    Ok(())
}

/// OPEN_AWK's uhead : its first N characters (UTF-8, by the lead byte)
fn uhead(s: &[u8], k: usize) -> B {
    let (mut i, mut c) = (0, 0);
    while i < s.len() && c < k {
        let b = s[i];
        i += if b < 0x80 { 1 } else if b < 0xe0 { 2 } else if b < 0xf0 { 3 } else { 4 };
        c += 1;
    }
    s[..i.min(s.len())].to_vec()
}

/// where kit keeps what question ID's --check was when it was asked: not among the questions, which a GPT in its sandbox writes too
/// (its line there is run out of any sandbox, by a stop hook or the patrol, nobody asked)
fn check_at(sh: &crate::sh::Sh, id: &[u8]) -> PathBuf {
    sh.conf.join("ctx/checks").join(p(id))
}
/// a check: the question it is of, its words, the folder it runs in
fn check_sum(id: &[u8], check: &[u8], dir: &[u8]) -> B {
    let x: B = [id, check, dir].iter().flat_map(|x| bb!(x, "\0")).collect();
    crate::sha::sha256(&x).iter().flat_map(|b| format!("{b:02x}").into_bytes()).collect()
}
/// question ID asked with CHECK (empty: none), run in DIR: kept. false: it could not be, GPT's sandbox among them. Those of questions
/// gone a day (an answer can be taken back) go
pub(crate) fn check_keep(r: &Run, id: &[u8], check: &[u8], dir: &[u8]) -> bool {
    let f = check_at(r.sh, id);
    let d = f.parent().unwrap_or(&f);
    for e in crate::nf::read_dir(d).into_iter().flatten().flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > 86400);
        if old && r.pd.join(e.file_name()).symlink_metadata().is_err() {
            let _ = crate::nf::remove_file(e.path());
        }
    }
    if check.is_empty() {
        return rm_f(&f).is_ok();
    }
    crate::nf::create_dir_all(d).and_then(|_| crate::nf::write(&f, check_sum(id, check, dir))).is_ok()
}
/// PI's --check is the one it was asked with
pub(crate) fn check_known(r: &Run, pi: &Item) -> bool {
    crate::nf::read(check_at(r.sh, &pi.id)).is_ok_and(|x| x == check_sum(&pi.id, &pi.check, &pi.dir))
}
/// (t9 on 90b5387a) a check may run a file of a folder GPT writes: none is run while GPT is in a cell here (whichever: the
/// question's own tab is a word in a file it writes too)
const GPT_IN: &str = "這台有格在用 GPT，檢查先不自動跑（它改得到檢查會跑的檔）；那格換走或關了就照跑";
const UNKNOWN: &str = "這題的檢查不是掛題時記下的那一句（題目檔被改過，或是 kit 更新前掛的），kit 不跑：請出題的格重掛一次";

/// pend_check : the question's --check run (10 s at most, in its folder), its result kept on it (checkres); Err: why not passed. Not
/// the one it was asked with: not run
pub(crate) fn pend_check(r: &Run, pi: &Item) -> Result<(), B> {
    let f = r.pd.join(p(&pi.id));
    let res = |st: &[u8], why: &[u8]| {
        // pend_checkres : its checkres line replaced (the item gone: nothing)
        let Ok(d) = crate::nf::read(&f) else { return };
        let mut o = B::new();
        for l in lines(&d).filter(|l| !l.starts_with(b"\tcheckres\t")) {
            o.extend_from_slice(&bb!(l, "\n"));
        }
        o.extend_from_slice(&bb!("\tcheckres\t", st, "\t", n(r.sh.now()), "000\t", why, "\n"));
        let t = p(&bb!(f.as_os_str().as_encoded_bytes(), ".tmp"));
        if crate::nf::write(&t, &o).and_then(|_| crate::nf::rename(&t, &f)).is_err() {
            let _ = crate::nf::remove_file(&t);
        }
    };
    if crate::swap::any(r.sh) {
        return Err(GPT_IN.into());
    }
    if !check_known(r, pi) {
        // (its asker told once: what is kept on the question says it was)
        if index_of(&pi.chkres, UNKNOWN.as_bytes()).is_none() && !pi.tab.is_empty() {
            r.sh.tell_send(&r.sh.now_tab(&pi.tab), &bb!("題目 ", pi.id, "：", UNKNOWN), Some(&bb!("check:", pi.id)), None);
        }
        res(b"fail", UNKNOWN.as_bytes());
        return Err(UNKNOWN.into());
    }
    res(b"running", b"");
    let tmp = crate::os::tmp();
    let of = tmp.join(format!("kit-check.{}.{}", std::process::id(), r.sh.now()));
    let Ok(out) = crate::nf::OpenOptions::new().write(true).create_new(true).open(&of) else { return Err(B::new()) };
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let dir = if pi.dir.is_empty() { home.clone() } else { p(&pi.dir) };
    let dir = if dir.is_dir() { dir } else { home };
    // (Windows: kit.ps1's Pend-Check, Windows PowerShell -EncodedCommand: the check as UTF-16LE, base64)
    let mut cmd = if cfg!(windows) {
        // (no progress records: with its output redirected, Windows PowerShell writes them as CLIXML on stderr, now and then (a
        // module loaded the first time), and the check's last line, why it failed, was that)
        // (its words in UTF-8, as kit reads them: on a console of its own (CREATE_NO_WINDOW), so no other program's code page
        // changes; cp950's 「還沒裝」 read as UTF-8 was what the owner saw)
        let ck = format!("$ProgressPreference = 'SilentlyContinue'\n[Console]::OutputEncoding = [Text.Encoding]::UTF8\n{}", String::from_utf8_lossy(&pi.check));
        let u: B = ck.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        let mut c = Command::new("powershell");
        c.arg("-NoProfile").arg("-NonInteractive").arg("-EncodedCommand").arg(s(&crate::task_w::meet::b64(&u)));
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
        c
    } else {
        let mut c = Command::new("sh");
        c.arg("-c").arg(p(&pi.check));
        c
    };
    let child = cmd.current_dir(&dir).stdin(Stdio::null()).stdout(out.try_clone().map_or(Stdio::null(), Stdio::from)).stderr(Stdio::from(out)).spawn();
    let mut spawn_err = B::new();
    let rc = match child {
        Ok(mut c) => {
            let t0 = std::time::Instant::now();
            loop {
                if let Ok(Some(st)) = c.try_wait() {
                    break code(st);
                }
                if t0.elapsed().as_secs() >= 10 {
                    term(c.id());
                    if cfg!(windows) {
                        let _ = c.kill(); // (kit.ps1: $pr.Kill())
                        let _ = c.wait();
                        break 143;
                    }
                    break c.wait().map_or(143, code);
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        Err(e) => {
            spawn_err = e.to_string().into_bytes();
            127
        }
    };
    let d: B = crate::nf::read(&of).unwrap_or_default().into_iter().filter(|&c| c != b'\r').collect();
    let _ = crate::nf::remove_file(&of);
    let last = d.split(|&c| c == b'\n').filter(|l| l.iter().any(|&c| c != b' ' && c != b'\t')).last().unwrap_or_default();
    let mut why = cut200(&last.iter().map(|&c| if c == b'\t' { b' ' } else { c }).collect::<B>());
    if rc == 143 {
        why = "檢查超過 10 秒沒跑完".into();
    }
    if cfg!(windows) && !spawn_err.is_empty() {
        why = bb!("檢查跑不起來：", spawn_err);
    }
    if why.is_empty() && rc != 0 {
        why = bb!("檢查沒過（結束碼 ", n(rc), "）");
    }
    if rc == 0 {
        res(b"ok", b"");
        Ok(())
    } else if rc == 10 && !last.is_empty() {
        // #433: exit 10 is part of it done (a question pressed on each machine): its last line the progress, kept as partial
        res(b"partial", &why);
        Err(why)
    } else {
        res(b"fail", &why);
        Err(why)
    }
}
fn code(st: std::process::ExitStatus) -> i32 {
    use crate::os::ExitStatusExt;
    st.code().unwrap_or_else(|| 128 + st.signal().unwrap_or(0))
}
#[cfg(windows)]
fn term(_: u32) {} // (Windows: the caller kills it, kit.ps1's Kill())
#[cfg(unix)]
fn term(pid: u32) {
    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    unsafe {
        kill(pid as i32, 15);
    }
}
/// cut -c1-200 : GNU's counts bytes; macOS's, characters in a UTF-8 locale
fn cut200(l: &[u8]) -> B {
    // shortcut: the locale read from LC_ALL, LC_CTYPE, LANG only (as most shells set it); a locale set otherwise: bytes on macOS too
    let loc = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default().to_ascii_lowercase();
    if !(cfg!(target_os = "macos") && (loc.contains("utf-8") || loc.contains("utf8"))) {
        return crate::sh::office_cut(l, 200); // (bytes, not a character cut in two)
    }
    let (mut i, mut k) = (0, 0);
    while i < l.len() && k < 200 {
        let b = l[i];
        i += if b < 0x80 { 1 } else if b < 0xe0 { 2 } else if b < 0xf0 { 3 } else { 4 };
        k += 1;
    }
    l[..i.min(l.len())].to_vec()
}

/// pend_sig_check MSG SIG AT : the answer's signature checked against root's pinned keys before it is kept (#177), else refused
fn sig_check(r: &Run, msg: &[u8], sig: &[u8], at: &[u8]) -> R<()> {
    use crate::os::MetadataExt;
    let f = Path::new(SIGN_PUB_PINNED);
    let dir = f.parent().unwrap_or(Path::new("/"));
    let root = |x: &Path| std::fs::symlink_metadata(x).is_ok_and(|m| m.uid() == 0);
    // only root's file in root's folder, neither writable here (the App's pub.txt is not: an agent could make a key and sign itself)
    if !(f.is_file() && !pending::writable(f) && root(f) && !pending::writable(dir) && root(dir)) {
        return die("no-pub", bb!("這台沒有 root 釘住的公鑰（", SIGN_PUB_PINNED, "），簽過的回答不收：站長在這台用 sudo 把手機的公鑰釘上去"));
    }
    // $(( now - 10#AT )) as bash counts it (wrapping), ${d#-} -le 600
    let a = at.iter().fold(0i64, |v, &c| v.wrapping_mul(10).wrapping_add((c - b'0') as i64));
    let d = r.sh.now().wrapping_sub(a);
    if d == i64::MIN || d.abs() > 600 {
        return die("stale-sig", "簽章的時間跟現在差超過 10 分鐘，不收（同一個簽章不能再用）：請重新按指紋簽".into());
    }
    // (not readable: none of its keys, as bash's read of it was; why said first)
    let keys = crate::nf::read(f).unwrap_or_else(|e| {
        put(true, &bb!("kit: ", SIGN_PUB_PINNED, ": ", e.to_string(), "\n"));
        B::new()
    });
    let keys: Vec<&[u8]> = keys.split_inclusive(|&c| c == b'\n').filter(|l| l.ends_with(b"\n")).collect(); // (read: a last line with no new line not read)
    for k in keys {
        let k: B = k.iter().copied().filter(|&c| !matches!(c, b' ' | b'\r' | b'\n' | 0)).collect();
        if k.is_empty() {
            continue;
        }
        match dec_check(msg, sig, &k) {
            0 => return Ok(()),
            2 => return die("no-verifier", "這台不能驗簽章（沒有 herdr-sign，也沒有 openssl），簽過的回答不收".into()),
            _ => {}
        }
    }
    die("bad-sig", "簽章不對（簽的訊息要跟 kit 組的一字不差：herdr-decision-v1、id、卡、問題、回答、時間、主機）".into())
}

/// what jay signed for a row of decisions.log (its fields F): as answer --sig checks it
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) fn row_msg(f: &[&[u8]]) -> B {
    let g = |i: usize| f.get(i).copied().unwrap_or(b"");
    bb!("herdr-decision-v1\n", g(1), "\n", g(7), "\n", g(2), "\n", g(3), "\n", g(0), "\n", g(4))
}
/// (#601, t10v ⑦) MSG signed SIG by one of root's pinned keys (the file and its folder root's, neither writable here: as
/// sig_check), for an answer kept in decisions.log read again before kit acts on it; no key here or nothing to check with: false
#[cfg(unix)]
pub(crate) fn pinned_good(msg: &[u8], sig: &[u8]) -> bool {
    use crate::os::MetadataExt;
    let f = Path::new(SIGN_PUB_PINNED);
    let dir = f.parent().unwrap_or(Path::new("/"));
    let root = |x: &Path| std::fs::symlink_metadata(x).is_ok_and(|m| m.uid() == 0);
    if sig.is_empty() || !(f.is_file() && !pending::writable(f) && root(f) && !pending::writable(dir) && root(dir)) {
        return false;
    }
    let keys = crate::nf::read(f).unwrap_or_default();
    keys.split(|&c| c == b'\n').map(|k| k.iter().copied().filter(|&c| !matches!(c, b' ' | b'\r' | 0)).collect::<B>()).filter(|k| !k.is_empty()).any(|k| dec_check(msg, sig, &k) == 0)
}

/// run C ARGS with IN on stdin : (ok, stdout)
fn pipe(c: &Path, args: &[&[u8]], input: &[u8]) -> (bool, B) {
    use std::io::Write as _;
    use crate::os::OsStrExt;
    let mut cmd = Command::new(c);
    for a in args {
        cmd.arg(std::ffi::OsStr::from_bytes(a));
    }
    let Ok(mut ch) = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return (false, B::new()) };
    if let Some(mut i) = ch.stdin.take() {
        let _ = i.write_all(input);
    }
    ch.wait_with_output().map_or((false, B::new()), |o| (o.status.success(), o.stdout))
}

/// dec_check MSG SIG PUB (base64; X9.63, 65 bytes) : 0 the signature is good, 1 it is not, 2 nothing here to check it with
pub(crate) fn dec_check(msg: &[u8], sig: &[u8], key: &[u8]) -> i32 {
    if let Some(h) = in_path("herdr-sign") {
        return if pipe(&h, &[b"verify", b"--pub", key, b"--sig", sig], msg).0 { 0 } else { 1 };
    }
    let Some(o) = in_path("openssl") else { return 2 };
    let tmp = crate::os::tmp();
    let d = tmp.join(format!("kit-sig.{}.{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_nanos())));
    {
        use crate::os::DirBuilderExt;
        if std::fs::DirBuilder::new().mode(0o700).create(&d).is_err() {
            return 2;
        }
    }
    // the public key as openssl reads it: P-256's SubjectPublicKeyInfo header (26 bytes of DER) and the 65-byte point
    let mut der: B = vec![0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00];
    der.extend_from_slice(&pipe(&o, &[b"base64", b"-d", b"-A"], &bb!(key, "\n")).1);
    let pem = bb!("-----BEGIN PUBLIC KEY-----\n", pipe(&o, &[b"base64"], &der).1, "-----END PUBLIC KEY-----\n");
    let sg = pipe(&o, &[b"base64", b"-d", b"-A"], &bb!(sig, "\n")).1;
    let _ = crate::nf::write(d.join("der"), &der);
    let _ = crate::nf::write(d.join("pem"), &pem);
    let _ = crate::nf::write(d.join("sig"), &sg);
    let _ = crate::nf::write(d.join("msg"), msg);
    let ok = Command::new(&o)
        .args(["dgst", "-sha256", "-verify"])
        .arg(d.join("pem"))
        .arg("-signature")
        .arg(d.join("sig"))
        .arg(d.join("msg"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let _ = crate::nf::remove_dir_all(&d);
    if ok {
        0
    } else {
        1
    }
}

/// The question ID taken to answer: renamed to .taking-ID, its time now (a rename keeps the time it was asked: an old
/// question just taken would look left half answered to a patrol, put back and answered twice; t10v on 76653122)
pub(crate) fn take(pd: &std::path::Path, id: &[u8]) -> Option<std::path::PathBuf> {
    let mine = pd.join(p(&bb!(".taking-", id)));
    crate::nf::rename(pd.join(p(id)), &mine).ok()?;
    let _ = crate::nf::File::options().write(true).open(&mine).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    Some(mine)
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn small() {
        let c = b"1\tnew\tdev\tt7\tx\t\n2\tact\tdev\tt7\ta\t|\n3\tact\t\t\tb\t|jay\n4\tact\tdev\tt7\tc\t|\n5\tactdone\tdev\tt7\t\t3\n";
        assert!(!moves(c, b"v1").0.is_empty() && !card_done(c));
        let c2 = b"1\tact\tdev\tt7\ta\t|jay\n2\tact\tjay\t\tb\t|\n3\tgive\t\t\t\t1|jay\n";
        assert!(moves(c2, b"v1").0.is_empty());
        // (#152 action 58, t1h's review) only an action that just waits for this 驗收 is done with the card; one with something
        // to do after it (通過後：…, 驗收後…), one waiting for another question, or one not about jay or 驗收: moved
        let c3 = "1\tact\tdev\tt7\t等站長驗收\t|\n2\twait\t\t\task:v1\t1|\n3\tact\tdev\tt7\t寫說明\t|\n4\tact\tdev\tt7\t等它\t|\n5\twait\t\t\task:v1\t3|\n".as_bytes();
        let (m, a) = moves(c3, b"v1");
        assert_eq!((m.len(), a), (2, vec![1]));
        assert_eq!((m[0][8].as_slice(), m[1][8].as_slice()), ("寫說明".as_bytes(), "等它".as_bytes()));
        for (t, w, done) in [
            ("等站長驗收 v1", "ask:v1", true), ("等站長按", "ask:v1", true), ("等 jay 驗收", "", true), ("等驗收", "ask:v1", true),
            ("站長驗收 v1 通過後：收回權限", "ask:v1", false), ("驗收後合 main", "", false), ("等站長驗收 v1 通過後：做 Y", "ask:v1", false),
            ("等站長驗收", "ask:v2", false), ("等 CI", "ask:v1", false),
            // (t1h's review of 551d811) one more thing after a ， (就, 再, ；); 等站長 with no wait and no 驗收: not this question
            ("等站長驗收，過了就合 main", "", false), ("等站長決定要不要加手機金鑰", "", false), ("等站長按", "", false), ("等站長驗收", "", true),
            ("等站長驗收（過了收卡）", "", true), ("等站長驗收，過了收卡", "ask:v1", true), ("等站長驗收（看完，再說）", "ask:v1", false),
            // (t1h's review of c5d8a73) in brackets too: ，；就 再, or a thing to do
            ("等站長驗收（過了就合 main）", "", false), ("等站長驗收（然後推 tag）", "ask:v1", false), ("等站長驗收（收回權限）", "", false),
            ("等站長驗收（手機上）", "ask:v1", true),
            ("等站長驗收；再發版", "ask:v1", false), ("等站長驗收再合", "", false),
            // (#456) 「…答了就收卡」 waiting for this question: done with the card; with more to do, or not this question: moved
            ("站長驗收題答了就收卡（24h 沒按算通過）", "ask:v1", true), ("站長驗收題答了就收卡，再發版", "ask:v1", false),
            ("站長驗收題答了就收卡", "ask:v2", false), ("站長驗收題答了就收卡（然後推 tag）", "ask:v1", false),
            // (#295) a ， in brackets only
            ("驗收題 v1 回了就收卡（預設通過，24 小時）", "ask:v1", true), ("等站長驗收（看完，再說）", "ask:v1", false),
            // (#507, #146 #416 #423) 通過 answered: the 要改 half moot; the one that hung it done; something after either: moved
            ("v1 答了：通過就收卡；要改就派 t6f", "ask:v1", true), ("v1 答了：通過就收卡；要改就派 t6f", "ask:v2", false),
            ("t56k 做完、CI 截圖附卡後：照 verify 看圖，掛驗收給站長（--default 通過）", "ask:v1", true),
            ("手機那半過了：電腦和手機一起掛一題驗收給站長（身分／在哪／跑了三樣寫清楚）", "ask:v1", true),
            ("掛一題驗收給站長，過了再發版", "ask:v1", false),
            ("掛驗收給站長，過了再發版", "ask:v1", false), ("v1 答了：通過就推 tag；要改就派 t6f", "ask:v1", false),
        ] {
            assert_eq!(pure_wait(t.as_bytes(), w.as_bytes(), b"v1"), done, "{t} {w}");
        }
        // (#492 action 141) waiting for the card's own accept-N: done, unless something comes after 通過
        for (t, w, done) in [
            ("驗收（accept-599，24 小時沒回照預設通過）過了就收電腦這段，手機等 t56k 行動 3、5", "ask:accept-599", true),
            ("驗收通過後：合 main", "ask:accept-599", false), ("等站長驗收，過了就合 main", "ask:accept-599", false),
            ("驗收通過就部署", "ask:accept-599", false), ("等驗收，通過就推 tag", "ask:accept-599", false),
            ("驗收 accept-599 有答（或 24h 預設通過）後收卡", "ask:accept-599", true), ("驗收通過後收卡並合 main", "ask:accept-599", false),
            ("驗收題掛出來後改等 ask:accept-599：通過就收卡，要改就照他說的改", "ask:accept-599", true),
            ("驗收題掛出來後改等 ask:accept-599：通過就收卡並合 main", "ask:accept-599", false),
            // (t1h's review of 86ba2e9) what comes before is a thing to do after 通過, or after hanging it: moved
            ("驗收通過後合 main，改等 ask:accept-599", "ask:accept-599", false), ("掛驗收，過了就部署，改等 ask:accept-599", "ask:accept-599", false),
            ("驗收題掛出來後合 main，改等 ask:accept-599：通過就收卡", "ask:accept-599", false),
            // (#1274, #874) moved to a new card though nothing was left: 落後 read as 後, 開等你頁 and 動作 as things to do
            ("那台確認完就掛驗收題（附兩張圖），通過後收卡；下次先查：停下來是落後還是真的有衝突", "ask:accept-599", true),
            ("照使用者的動作試過再掛驗收：①在測試視窗開等你頁 ②要手機的截圖。都過就掛「驗收」給站長，沒過就修", "ask:accept-599", true),
            ("在測試視窗開一次再掛驗收，通過後部署", "ask:accept-599", false), ("掛驗收給站長，沒過就修，過了合 main", "ask:accept-599", false),
            ("驗收後推 tag，先掛驗收題給站長，通過就收卡", "ask:accept-599", false), ("掛驗收題，通過後收卡並推 tag；下次先查：log", "ask:accept-599", false),
            ("修掛掉的服務，改等 ask:accept-599：通過就收卡", "ask:accept-599", false), ("掛一題驗收後改等 ask:accept-599：通過就收卡", "ask:accept-599", true),
        ] {
            assert_eq!(pure_wait(t.as_bytes(), w.as_bytes(), b"accept-599"), done, "{t} {w}");
        }
        assert!(card_done(b"1\tdone\ta\tb\tc\t\n") && !card_done(b"1\tdone\ta\tb\tc\t\n2\tset\ta\tb\tdoing\tstate\n"));
        assert_eq!(cut200(&[b'a'; 300]).len(), 200);
    }
}

/// recheck_bg ID (#433): his 做好了 not passed yet (the third of three still on its way): kit pending recheck ID --for
/// KIT_RECHECK_SEC (600; 0: not) on its own, every 5 s, so the question goes once it is done, not at the next patrol
pub(crate) fn recheck_bg(id: &[u8]) {
    let sec = std::env::var("KIT_RECHECK_SEC").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(600);
    if sec == 0 {
        return;
    }
    let mut c = std::process::Command::new(crate::hooks::kit_exe());
    c.args(["pending", "recheck"]).arg(String::from_utf8_lossy(id).as_ref()).args(["--for", &sec.to_string()]);
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).env("QUIET", "1");
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000 | 0x0000_0200); // CREATE_NO_WINDOW (why: task_w/patrol.rs detached), CREATE_NEW_PROCESS_GROUP
    let _ = c.spawn();
}
