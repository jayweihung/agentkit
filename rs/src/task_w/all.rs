//! (#962) kit office all: one sentence to every cell, with 先停 (--stop) or not. conf/notes/all.tsv on the cards' machine, lines
//! only added: send ID UNTIL STOP EXCEPT TAB AGENT TEXT, end ID BY, seen ID CELL, held ID CELL, woke ID (each after its time).
//! A cell at work is told at once; an idle one is not woken, it reads the notice with its next tool call (stop.rs --mid). While
//! a 先停 holds: no timed round opens, an action another cell gives is only on the card, the Stop hook and the patrol ask for
//! nothing; not for the cards of --except, #security, 緊急, nor what security or root's cells do (t9's conditions). What
//! refuses a command never reads this file. Over by the clock when read: a patrol that is down keeps nothing stopped, and a
//! line that does not parse stops nothing.
//! ponytail: one account can say it is the supervisor's cell; the notice shows the cell and is no one's consent

use super::*;

const USE: &str = "用法：kit office all [--json]（現在有哪幾則、誰看到了）| kit office all \"一句話\" [--stop [--except 卡號,卡號]] [--until HH:MM] | kit office all --end 編號";
const DAY: i64 = 86400;
const MOST: usize = 300;
/// what each one begins with (stop.rs shows these before the others' words)
pub(crate) const MARK: &[u8] = "[全體通知 #".as_bytes();
const TAIL: &str = "（kit 全體通知，只是告知，不算站長同意；要他同意的事照舊掛題）";

#[derive(Default)]
pub(crate) struct Note {
    id: i64,
    at: i64,
    until: i64,
    stop: bool,
    except: Vec<B>,
    tab: B,
    agent: B,
    text: B,
    end: Option<i64>,
    seen: Vec<B>,
    held: Vec<B>,
    woke: bool,
}
impl Note {
    fn over(&self) -> i64 {
        self.end.unwrap_or(self.until).min(self.until)
    }
    /// 「boss 發的，t6」; no cell: said at the owner's computer, unsigned (any program here can say so)
    fn by(&self) -> B {
        if self.tab.is_empty() { "從桌面發的，沒有簽章".into() } else { bb!(self.agent, " 發的，", self.tab) }
    }
    fn words(&self) -> B {
        let st = if self.stop {
            let ex = if self.except.is_empty() { B::new() } else { bb!("#", self.except.join("、#".as_bytes()), " 照常；") };
            bb!("。先停：手上這一步做完、存好就停；", ex, "資安、出事和站長說的照常，解除會叫你")
        } else {
            B::new()
        };
        bb!(MARK, n(self.id), "] ", self.text, st, "（", self.by(), "，", when(self.at), "，到 ", when(self.until), "）", TAIL)
    }
}
fn when(t: i64) -> B {
    date_at(t, "+%m/%d %H:%M").unwrap_or_default().trim().as_bytes().to_vec()
}
fn file(sh: &Sh) -> PathBuf {
    sh.conf.join("notes/all.tsv")
}
fn write(sh: &Sh, f: &[&[u8]]) -> bool {
    use std::io::Write as _;
    let l = bb!(n(sh.now()), "\t", f.join(&b'\t'), "\n");
    let _ = std::fs::create_dir_all(sh.conf.join("notes"));
    std::fs::OpenOptions::new().create(true).append(true).open(file(sh)).and_then(|mut o| o.write_all(&l)).is_ok()
}

/// every notice sent, the oldest first; a line not whole, or one to last over a day: left out
fn read(sh: &Sh) -> Vec<Note> {
    let mut v: Vec<Note> = Vec::new();
    for l in lines(&std::fs::read(file(sh)).unwrap_or_default()) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let num = |i: usize| Some(fd(&f, i)).filter(|x| digits(x) && x.len() < 12).map(n10);
        let (Some(at), Some(id)) = (num(0), num(2)) else { continue };
        if fd(&f, 1) == b"send" {
            let Some(until) = num(3).filter(|&u| u > at && u <= at + DAY) else { continue };
            if f.len() == 9 && id > v.last().map_or(0, |x| x.id) {
                let except = f[5].split(|&c| c == b',').filter(|x| !x.is_empty()).map(<[u8]>::to_vec).collect();
                v.push(Note { id, at, until, stop: f[4] == b"1", except, tab: f[6].to_vec(), agent: f[7].to_vec(), text: f[8].to_vec(), ..Default::default() });
            }
            continue;
        }
        let Some(x) = v.iter_mut().find(|x| x.id == id) else { continue };
        match fd(&f, 1) {
            b"end" => x.end = x.end.or(Some(at)),
            b"seen" => x.seen.push(fd(&f, 3).to_vec()),
            b"held" => x.held.push(fd(&f, 3).to_vec()),
            b"woke" => x.woke = true,
            _ => {}
        }
    }
    v
}
fn on(sh: &Sh) -> Vec<Note> {
    let now = sh.now();
    read(sh).into_iter().filter(|x| x.at <= now + 60 && now < x.over()).collect()
}
/// the 先停 that holds now
pub(crate) fn stopped(sh: &Sh) -> Option<Note> {
    on(sh).into_iter().find(|x| x.stop)
}
/// a 先停 ended in the last hour: the rounds that came due meanwhile open a few a patrol
pub(crate) fn just_over(sh: &Sh) -> bool {
    let now = sh.now();
    read(sh).iter().any(|x| x.stop && (now - 3600..=now).contains(&x.over()))
}

/// the cell or agent A is security's or root's: never held
pub(crate) fn always(sh: &Sh, a: &[u8]) -> bool {
    let a = sh.addr_here(&sh.now_tab(a));
    a == b"security" || sh.root_cell(&a) || (!far_tab(&a) && sh.tab_get(&a, b"agent") == b"security") || sh.approvers_of(b"security").iter().any(|t| *t == a)
}
/// #security's or 緊急: never held
fn urgent(c: &Card) -> bool {
    c.chan().is_some_and(|x| x.0 == b"security") || c.level() == "緊急".as_bytes()
}
/// what the cell or agent TO is to do on card N, its bytes D, no 先停 holds
pub(crate) fn never(sh: &Sh, id: &[u8], d: &[u8], to: &[u8]) -> bool {
    urgent(&Card::from_bytes(id, d)) || always(sh, to)
}
impl Note {
    /// it holds what the cell or agent TO is to do on card N, its bytes D
    pub(crate) fn holds(&self, sh: &Sh, id: &[u8], d: &[u8], to: &[u8]) -> bool {
        self.holds_card(&Card::from_bytes(id, d)) && !always(sh, to)
    }
    pub(crate) fn holds_card(&self, c: &Card) -> bool {
        !self.except.contains(&c.id) && !urgent(c)
    }
    /// CELL has something held: told when it is over
    pub(crate) fn hold(&self, sh: &Sh, cell: &[u8]) {
        let c = sh.addr_here(&sh.now_tab(cell));
        if !c.is_empty() && !self.held.contains(&c) {
            write(sh, &[b"held", &n(self.id), &c]);
        }
    }
    pub(crate) fn no(&self) -> B {
        n(self.id)
    }
}

/// the notices TAB has not seen, marked seen: it is at work and reads them now
pub(crate) fn news(sh: &Sh, tab: &[u8]) -> Vec<B> {
    let t = sh.addr_here(tab);
    on(sh).iter().filter(|x| !x.seen.contains(&t) && write(sh, &[b"seen", &n(x.id), &t])).map(Note::words).collect()
}

/// the live agent cells hc knows, root's left out: (address, at work)
fn cells(sh: &Sh) -> Vec<(B, bool)> {
    let mut v: Vec<(B, bool)> = Vec::new();
    for l in lines(&crate::office::hc_ls()) {
        let f: Vec<&[u8]> = l.split(|&c| c == 0x1f).collect();
        let a = sh.addr_here(f[0]);
        if matches!(fd(&f, 1), b"claude-code" | b"claude" | b"codex" | b"omp") && fd(&f, 2) == b"live" && !sh.root_cell(&a) && !v.iter().any(|x| x.0 == a) {
            v.push((a, fd(&f, 3) == b"working"));
        }
    }
    v
}
/// each notice to the cells at work that have not seen it: how many were told
fn tell(sh: &Sh) -> usize {
    let v = on(sh);
    let mut k = 0;
    for (a, busy) in if v.is_empty() { Vec::new() } else { cells(sh) } {
        for x in v.iter().filter(|x| busy && !x.seen.contains(&a)) {
            if sh.tell_tier("now", &a, &x.words(), Some(&bb!("all:", n(x.id))), None) && write(sh, &[b"seen", &n(x.id), &a]) {
                k += 1;
            }
        }
    }
    k
}
/// a 先停 over, not said yet: the cells with something held are woken, the ones at work that had read it are told
fn release(sh: &Sh) {
    let now = sh.now();
    for x in read(sh).iter().filter(|x| x.stop && !x.woke && x.over() <= now && now - x.over() < DAY) {
        if !write(sh, &[b"woke", &n(x.id)]) {
            return;
        }
        let mut to = x.held.clone();
        to.extend(cells(sh).into_iter().filter(|c| c.1 && x.seen.contains(&c.0)).map(|c| c.0));
        to.sort();
        to.dedup();
        let m = bb!(MARK, n(x.id), "] 先停解除了：接著做手上的事（kit task stopcheck 看輪到你的）", TAIL);
        for t in to {
            sh.tell_tier("", &t, &m, Some(&bb!("all:", n(x.id), ":over")), Some("21600"));
        }
    }
}
/// the patrol's
pub(crate) fn patrol(sh: &Sh) {
    if file(sh).is_file() {
        tell(sh);
        release(sh);
    }
}

/// kit office all ARGS: its exit code
pub fn main(args: &[B]) -> i32 {
    let sh = Sh::new(crate::Kit::from_env().conf);
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    r.json = args.iter().take_while(|a| a.as_slice() != b"--").any(|a| a == b"--json");
    crate::sh::json_out(r.json);
    match all(&mut r, args) {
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
fn all(r: &mut Run, args: &[B]) -> R<()> {
    let use_ = || die("usage", USE.into());
    let (mut w, mut stop, mut ex, mut until, mut end) = (Vec::<B>::new(), false, None::<B>, None::<B>, None::<B>);
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_slice();
        let mut val = |to: &mut Option<B>| {
            i += 1;
            *to = args.get(i).cloned();
            to.is_some()
        };
        let ok = match a {
            b"--json" => true,
            b"--stop" => {
                stop = true;
                true
            }
            b"--except" => val(&mut ex),
            b"--until" => val(&mut until),
            b"--end" => val(&mut end),
            b"--" => {
                w.extend_from_slice(&args[i + 1..]);
                break;
            }
            x if x.starts_with(b"-") => false,
            x => {
                w.push(x.to_vec());
                true
            }
        };
        if !ok {
            return use_();
        }
        i += 1;
    }
    let set = stop || ex.is_some() || until.is_some();
    let look = w.is_empty() && !set;
    if (!look && end.is_some()) || (w.is_empty() && set) || (ex.is_some() && !stop) {
        return use_();
    }
    if env("KIT_TASKS_HERE").is_empty() && !r.sh.office_get("tasks").is_empty() {
        if !look {
            return die("not_allowed", "全體通知只能在放任務卡那台發；別台只能看（kit office all）和解除（--end）".into());
        }
        let mut a: Vec<B> = vec![b"office".to_vec(), b"all".to_vec()];
        let look = end.is_none();
        a.extend(end.into_iter().flat_map(|k| [b"--end".to_vec(), k]));
        if look || r.json {
            a.push(b"--json".to_vec());
        }
        let o = r.task_far(&a, None)?;
        put(false, &bb!(o, "\n"));
        return Ok(());
    }
    (r.htab, r.hagent) = r.sh.here_tab();
    let (ob, ok) = r.sh.boss();
    // (the supervisor by what this machine wrote of the cell, not by KIT_AGENT; a cell of another machine is not one)
    let boss = ok && !far_tab(&r.htab) && !r.htab.is_empty() && r.sh.tab_get(&r.htab, b"agent") == ob;
    // (an agent with no cell of its own is not the owner)
    let owner = r.htab.is_empty() && r.hagent.is_empty() && env("KIT_AGENT").is_empty();
    if let Some(k) = end {
        if !(owner || boss) {
            return die("not_allowed", bb!("只有站長和主管（", ob, "）能解除全體通知"));
        }
        if !on(r.sh).iter().any(|x| n(x.id) == k) {
            return die("not_found", bb!("沒有還有效的全體通知 #", k, "（kit office all 看現在有哪幾則）"));
        }
        let peer = env("HC_PEER");
        let by = if boss { r.htab.clone() } else if peer.is_empty() { "桌面".into() } else { bb!("別台：", peer) };
        if !write(r.sh, &[b"end", &k, &by]) {
            return die("error", "寫不進 notes/all.tsv，沒有解除".into());
        }
        release(r.sh);
        return said(r, bb!("{\"id\": ", k, ", \"ended\": true}"), bb!("全體通知 #", k, " 解除了"));
    }
    if look {
        return show(r);
    }
    if !(owner || boss) || !env("HC_PEER").is_empty() {
        return die("not_allowed", bb!("只有站長和主管（", ob, "）能發全體通知，而且要在放任務卡那台；要說的先給主管"));
    }
    let tx = text(&w.join(&b' '))?;
    let ex = ex.unwrap_or_default();
    let ids: Vec<&[u8]> = ex.split(|&c| c == b',').filter(|x| !x.is_empty()).collect();
    if let Some(x) = ids.iter().find(|x| !digits(x) || !r.td.join(format!("{}.tsv", s(x))).is_file()) {
        return die("usage", bb!("--except 只收有的卡號，用逗號分開：", esc(x)));
    }
    let now = r.sh.now();
    let to = match &until {
        None => now + if stop { 4 * 3600 } else { DAY },
        // (a day at most by itself: the next time the clock says so)
        Some(u) => match hhmm(u).and_then(|_| every::next(u, now)) {
            Some(t) => t.min(now + DAY),
            None => return die("usage", bb!("--until 寫 HH:MM（24 小時內）：", esc(u))),
        },
    };
    let v = on(r.sh);
    if stop && v.iter().any(|x| x.stop) {
        return die("exists", "已經有一則先停：先解除那則（kit office all --end 編號）再發".into());
    }
    if v.len() >= 3 {
        return die("too_many", "還有效的全體通知最多 3 則：先收掉一則（kit office all --end 編號）".into());
    }
    // one 先停 after another (within an hour) is one: a day in all, longer only at the owner's own computer
    if stop && !owner {
        let mut from = now;
        for x in read(r.sh).iter().rev().filter(|x| x.stop) {
            if x.over() + 3600 < from {
                break;
            }
            from = x.at;
        }
        if to - from > DAY {
            return die("not_allowed", bb!("先停連著算會超過 24 小時（從 ", when(from), " 起）：要更久請站長自己發"));
        }
    }
    let id = n(read(r.sh).last().map_or(0, |x| x.id) + 1);
    let me = r.sh.addr_here(&r.htab);
    let f: [&[u8]; 9] = [b"send", &id, &n(to), if stop { b"1" } else { b"0" }, &ids.join(&b','), &me, &if boss { ob } else { B::new() }, &tx, b""];
    if !write(r.sh, &f[..8]) {
        return die("error", "寫不進 notes/all.tsv，沒有發".into());
    }
    // (two sent at once take one number, and only the first line of it counts)
    if !read(r.sh).iter().any(|x| n(x.id) == id && x.tab == me && x.text == tx) {
        return die("exists", "同時有人也發了一則，這則沒有發：先看那則（kit office all），還要發就再發一次".into());
    }
    if !me.is_empty() {
        write(r.sh, &[b"seen", &id, &me]);
    }
    let k = tell(r.sh) as i64;
    said(r, bb!("{\"id\": ", id, ", \"until\": ", n(to), "000, \"told\": ", n(k), "}"), bb!("全體通知 #", id, if stop { "（先停）" } else { "" }, " 發了，到 ", when(to), "：正在忙的 ", n(k), " 格收到了，閒著的下次動手先看到（kit office all 看誰看到了）"))
}
fn said(r: &mut Run, js: B, w: B) -> R<()> {
    if r.json { r.out_json(js) } else { r.say(w) }
    Ok(())
}
/// one line, no character that hides or turns the words; a <hc made one no reader takes for a message's start
fn text(w: &[u8]) -> R<B> {
    let Ok(t) = std::str::from_utf8(w) else { return die("usage", "全體通知的字不是 UTF-8".into()) };
    let t = t.trim();
    if t.is_empty() || t.len() > MOST {
        return die("usage", bb!("全體通知要一句話，最長 ", n(MOST as i64), " bytes"));
    }
    let bad = |c: char| c.is_control() || matches!(c, '\u{ad}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0e}' | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}' | '\u{e0100}'..='\u{e01ef}');
    if t.contains(bad) {
        return die("usage", "全體通知只收一行，不收換行、控制字元、看不見或會換方向的字".into());
    }
    Ok(t.replace("<hc", "＜hc").replace("</hc", "＜/hc").into_bytes())
}
fn show(r: &mut Run) -> R<()> {
    let v = on(r.sh);
    let cs = if v.is_empty() { Vec::new() } else { cells(r.sh) };
    let q = |v: &[B]| v.iter().map(|x| json_s(x)).collect::<Vec<_>>().join(&b", "[..]);
    let (mut js, mut tx) = (Vec::new(), Vec::new());
    for x in &v {
        let not: Vec<B> = cs.iter().filter(|c| !x.seen.contains(&c.0)).map(|c| c.0.clone()).collect();
        js.push(bb!(
            "{\"id\": ", n(x.id), ", \"text\": ", json_s(&x.text), ", \"from\": ", json_s(&x.by()), ", \"tab\": ", json_s(&x.tab), ", \"at\": ", n(x.at), "000, \"until\": ", n(x.until), "000, \"stop\": ", if x.stop { "true" } else { "false" },
            ", \"except\": [", x.except.join(&b", "[..]), "], \"seen\": [", q(&x.seen), "], \"not_seen\": [", q(&not), "]}"
        ));
        let ex = if x.except.is_empty() { B::new() } else { bb!("，#", x.except.join("、#".as_bytes()), " 照常") };
        tx.push(bb!("#", n(x.id), if x.stop { " 先停" } else { "" }, "：", x.text, "（", x.by(), "，", when(x.at), "，到 ", when(x.until), ex, "）"));
        tx.push(bb!("  ", n(x.seen.len() as i64), " 格看到了，", n(not.len() as i64), " 格還沒", if not.is_empty() { B::new() } else { bb!("：", not.join("、".as_bytes())) }));
    }
    let none: B = "現在沒有全體通知".into();
    said(r, bb!("{\"now\": [", js.join(&b", "[..]), "]}"), if tx.is_empty() { none } else { tx.join(&b'\n') })
}
