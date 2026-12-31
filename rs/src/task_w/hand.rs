//! kit talk pull (#1303): the drafts the owner pressed on the site (「要做」), fetched by the machine that has the cards and made
//! tasks, and how each ended told back to the conversation it came from. A schedule runs it every minute; it asks for nearly as
//! long, so a press is a task in seconds. Security's conditions, each with its test in tests/e2e/sec/hand.rs: only this
//! machine calls out, to one site, following it nowhere else; the site is not believed (whose press, how old, its sum, whom it
//! is for, what is in it are all looked at again here, by what kit talk open uses); one draft is one task, however often it is
//! fetched; over ten an hour, and it stops until security has looked; his stop of the link stands. Back goes only a task's
//! number, how it ended and one line without paths, cells or secrets.
//! office.conf: talk.site=, talk.user= (the account whose presses count), talk.card= (where kit says that it stopped), talk.from=
//! (the assistant's name), talk.place= (what the site is called on a card).
//! Kept: notes/talk/_hand.tsv (when, what, a draft's id, its version or state, a card's number; no words), _hand.stop, _hand.off,
//! _hand.names (what the site said to the list of cells: when, code, code without what each is for, cells, with that, leads).

use super::talk::{cells_for, make};
use super::tell::{fields, no, note, outside, No};
use super::*;
use crate::link::{self, HAND};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

const DAY: i64 = 86400;
const AN_HOUR: usize = 10;
const LINE: usize = 200;
const PICS: usize = 8;

/// JSON as the site wrote it, for its sum: a text's characters, a number as it stands
enum J {
    O(Vec<(String, J)>),
    A(Vec<J>),
    S(String),
    R(String),
}
impl J {
    fn parse(d: &str) -> Option<J> {
        let (j, r) = J::one(d.trim_ascii_start(), 0)?;
        r.trim_ascii().is_empty().then_some(j)
    }
    fn one(d: &str, deep: usize) -> Option<(J, &str)> {
        let open = d.as_bytes().first()?;
        if deep > 20 {
            return None;
        }
        match open {
            b'"' => {
                let b = d.as_bytes();
                let mut i = 1;
                while *b.get(i)? != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                Some((J::S(crate::mcp_task::unstr(&b[..=i])?), &d[i + 1..]))
            }
            b'{' | b'[' => {
                let (obj, close) = (*open == b'{', if *open == b'{' { '}' } else { ']' });
                let (mut o, mut a, mut r) = (vec![], vec![], d[1..].trim_ascii_start());
                if let Some(r) = r.strip_prefix(close) {
                    return Some((if obj { J::O(o) } else { J::A(a) }, r));
                }
                loop {
                    if obj {
                        let (J::S(k), x) = J::one(r, deep + 1)? else { return None };
                        let (v, x) = J::one(x.trim_ascii_start().strip_prefix(':')?.trim_ascii_start(), deep + 1)?;
                        o.push((k, v));
                        r = x;
                    } else {
                        let (v, x) = J::one(r, deep + 1)?;
                        a.push(v);
                        r = x;
                    }
                    r = r.trim_ascii_start();
                    if let Some(r) = r.strip_prefix(close) {
                        return Some((if obj { J::O(o) } else { J::A(a) }, r));
                    }
                    r = r.strip_prefix(',')?.trim_ascii_start();
                }
            }
            _ => {
                let i = d.find(|c: char| !(c.is_ascii_alphanumeric() || "+-.".contains(c))).unwrap_or(d.len());
                (i > 0).then(|| (J::R(d[..i].into()), &d[i..]))
            }
        }
    }
    /// as Python's json.dumps(ensure_ascii=False, sort_keys=True, separators=(",", ":")) writes it
    fn write(&self, o: &mut String) {
        let text = |s: &str, o: &mut String| {
            o.push('"');
            for c in s.chars() {
                match c {
                    '"' => o.push_str("\\\""),
                    '\\' => o.push_str("\\\\"),
                    '\n' => o.push_str("\\n"),
                    '\r' => o.push_str("\\r"),
                    '\t' => o.push_str("\\t"),
                    '\u{8}' => o.push_str("\\b"),
                    '\u{c}' => o.push_str("\\f"),
                    c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
                    c => o.push(c),
                }
            }
            o.push('"');
        };
        match self {
            J::R(x) => o.push_str(x),
            J::S(x) => text(x, o),
            J::A(a) => {
                o.push('[');
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        o.push(',');
                    }
                    x.write(o);
                }
                o.push(']');
            }
            J::O(m) => {
                let mut m: Vec<&(String, J)> = m.iter().collect();
                m.sort_by(|a, b| a.0.cmp(&b.0));
                o.push('{');
                for (i, (k, v)) in m.into_iter().enumerate() {
                    if i > 0 {
                        o.push(',');
                    }
                    text(k, o);
                    o.push(':');
                    v.write(o);
                }
                o.push('}');
            }
        }
    }
    fn dumps(&self) -> String {
        let mut o = String::new();
        self.write(&mut o);
        o
    }
    /// K taken out of an object: its text, or its number as it stands
    fn take(&mut self, k: &str) -> Option<String> {
        let J::O(m) = self else { return None };
        match m.remove(m.iter().position(|x| x.0 == k)?).1 {
            J::S(x) | J::R(x) => Some(x),
            _ => None,
        }
    }
}

/// why a round ends early
enum End {
    /// the site did not answer, or asks for less: the next round goes on
    Later(String),
    /// no link, and none is asked now
    None,
    /// the link was stopped, or may not do this
    Off,
}
struct Site {
    t: String,
}
impl Site {
    fn new() -> Result<Site, End> {
        Ok(Site { t: Site::token(None)? })
    }
    fn token(bad: Option<&str>) -> Result<String, End> {
        match link::token(HAND, bad) {
            Ok(Some(t)) => Ok(t),
            Ok(None) => Err(End::None),
            Err(_) if link::is_stopped(HAND) => Err(End::Off),
            Err(e) => Err(End::Later(e)),
        }
    }
    /// METHOD /knowledge/handoff/PATH: its code (429 and 5xx end the round) and body
    fn go(&mut self, method: &str, path: &str, body: Option<&str>, secs: i64) -> Result<(u16, B), End> {
        for again in [false, true] {
            let (c, b) = link::hand(method, &format!("/knowledge/handoff/{path}"), body, &self.t, secs).map_err(End::Later)?;
            match c {
                401 if !again => self.t = Site::token(Some(&self.t))?,
                403 => {
                    link::stop(HAND);
                    return Err(End::Off);
                }
                401 | 429 | 500.. | 0..=199 => return Err(End::Later(format!("HTTP {c}"))),
                _ => return Ok((c, b)),
            }
        }
        Err(End::Later("HTTP 401".into()))
    }
    /// how draft ID ended: true, the site has it now, or will never take it
    fn report(&mut self, id: &str, more: &str, line: &str) -> Result<bool, End> {
        let (c, _) = self.go("POST", &format!("{id}/report"), Some(&format!("{{{more},\"line\":{}}}", js(line))), 20)?;
        Ok(matches!(c, 200..=299 | 404 | 409 | 422))
    }
}
fn js(x: &str) -> String {
    String::from_utf8_lossy(&json_s(x.as_bytes())).into_owned()
}
/// an id the site gives a draft
fn his(id: &str) -> bool {
    id.strip_prefix('d').is_some_and(|x| digits(x.as_bytes()) && x.len() <= 9)
}

/// _hand.tsv: each draft's last state told, when it was last begun
struct Log {
    f: PathBuf,
    told: HashMap<String, String>,
    begun: HashMap<String, i64>,
}
impl Log {
    fn new(f: PathBuf) -> Log {
        let mut l = Log { told: HashMap::new(), begun: HashMap::new(), f };
        for x in lines(&crate::nf::read(&l.f).unwrap_or_default()) {
            let c: Vec<String> = x.split(|&c| c == b'\t').map(s).collect();
            l.has(&c.iter().map(|x| x.as_str()).collect::<Vec<_>>());
        }
        l
    }
    fn has(&mut self, c: &[&str]) {
        match c {
            [_, "told", id, st, ..] => drop(self.told.insert(id.to_string(), st.to_string())),
            [at, "begin", id, ..] => drop(self.begun.insert(id.to_string(), at.parse().unwrap_or(0))),
            _ => {}
        }
    }
    fn add(&mut self, now: i64, c: &[&str]) -> bool {
        let now = now.to_string();
        let c: Vec<&str> = std::iter::once(now.as_str()).chain(c.iter().copied()).collect();
        self.has(&c);
        note(&self.f, c.join("\t").as_bytes())
    }
}

/// a card a press opened: the draft it was, its number, how it stands, its closing words
struct Made {
    id: String,
    n: String,
    st: &'static str,
    line: String,
}
/// every card a press opened, on the site or on Herdr's panel
fn made() -> Vec<Made> {
    let w = b"\ttalk-d";
    crate::Kit::from_env().task_files().iter().filter(|(_, d)| index_of(d, w).is_some()).filter_map(|(n, d)| {
        let c = Card::from_bytes(n, d);
        let id = c.lines.iter().find(|l| l.k == b"set" && l.e == b"once").and_then(|l| s(&l.x).strip_prefix("talk-").map(String::from)).filter(|x| his(x))?;
        let done = c.title_done().1;
        // (given back: whoever had it let it go, and nobody has it now)
        let back = !done && c.lines.iter().any(|l| l.k == b"off") && c.tabs().is_some_and(|t| t.1.is_empty());
        let line = if done && !c.private() { outside(&String::from_utf8_lossy(c.lesson()), LINE) } else { String::new() };
        Some(Made { id, n: s(n), st: if done { "done" } else if back { "returned" } else { "opened" }, line })
    }).collect()
}
/// what became of them, told once each
fn results(site: &mut Site, log: &mut Log, now: i64) -> Result<(), End> {
    for m in made() {
        let had = log.told.get(&m.id).cloned().unwrap_or_default();
        let new = matches!(had.as_str(), "" | "failed");
        // (begun here and not told: the site gives it once more, and what is missing on the card is put there then)
        if had == m.st || !new && m.st == "opened" || new && log.begun.get(&m.id).is_some_and(|t| now - t < DAY) {
            continue;
        }
        for st in [Some("opened").filter(|_| new), Some(m.st).filter(|x| *x != "opened")].into_iter().flatten() {
            if site.report(&m.id, &format!("\"state\":\"{st}\",\"task\":{}", m.n), if st == m.st { &m.line } else { "" })? {
                log.add(now, &["told", &m.id, st, &m.n]);
            }
        }
    }
    Ok(())
}
/// what cells wrote back (kit talk reply), sent on
fn replies(site: &mut Site, d: &std::path::Path) -> Result<(), End> {
    let mut v: Vec<PathBuf> = crate::nf::read_dir(d.join("out")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    v.sort();
    for f in v {
        let name = f.file_name().map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
        let Some((id, k)) = name.strip_suffix(".txt").and_then(|x| x.rsplit_once('-')) else { continue };
        let Ok(x) = crate::nf::read_to_string(&f) else { continue };
        // (no draft of the site's: nowhere to send it)
        if !his(id) || !matches!(k, "1" | "2" | "3") || site.report(id, &format!("\"state\":\"reply\",\"n\":{k}"), x.trim())? {
            let _ = crate::nf::remove_file(&f);
        }
    }
    Ok(())
}

/// the site's item: what it says of itself looked at, then its draft as fields() reads one
fn read(sh: &Sh, it: &mut J, now: i64) -> Result<(HashMap<B, String>, Vec<super::tell::Att>), No> {
    let sum = it.take("sha256").unwrap_or_default();
    let mine: String = crate::sha::sha256(it.dumps().as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    if sum != mine {
        return no("changed", "收到的跟按下那一刻存的對不上");
    }
    if it.take("user_id").unwrap_or_default().as_bytes() != sh.office_get("talk.user") {
        return no("not_allowed", "不是站長的帳號按的");
    }
    let at = crate::open::iso(it.take("pressed_at").unwrap_or_default().as_bytes()) / 1000;
    if now - at > DAY || at - now > 300 {
        return no("too_old", "按了超過一天，不開了：還要做就再按一次");
    }
    match fields(it.dumps().as_bytes(), &["id", "title", "goal", "bounds", "check", "to"], &[], &["rev"]) {
        Some(x) => Ok(x),
        None => no("usage", "草稿看不懂，或有會把字倒過來的符號"),
    }
}
/// draft ID made a task: its number, and what is not on it
fn one(sh: &Sh, site: &mut Site, id: &str, m: &HashMap<B, String>, att: &mut [super::tell::Att]) -> Result<Result<(B, Vec<String>), No>, End> {
    if m.get(&b"to"[..]).is_none_or(|x| x.is_empty()) {
        return Ok(no("usage", "還沒選派給誰"));
    }
    for a in att.iter_mut().filter(|a| a.kind == "image").take(PICS) {
        if a.id.is_empty() || a.id.len() > 20 || !a.id.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Ok(no("attach", "圖的編號看不懂"));
        }
        let (c, b) = site.go("GET", &format!("{id}/images/{}", a.id), None, 30)?;
        if c != 200 {
            return Ok(no("attach", "有一張圖已經不在了：拿掉那張再按一次"));
        }
        a.data = Some(s(&meet::b64(&b)));
    }
    let w = |k: &str, or: &str| Some(s(&sh.office_get(k))).filter(|x| !x.is_empty() && !x.contains('@') && x.chars().count() <= 20).unwrap_or(or.into());
    Ok(make(sh, m, att, &w("talk.from", "助理"), &w("talk.place", "網站")))
}

/// one round, SECS long
fn round(sh: &Sh, d: &std::path::Path, secs: u64) -> Result<(), End> {
    let end = Instant::now() + Duration::from_secs(secs);
    let mut log = Log::new(d.join("_hand.tsv"));
    let mut site = Site::new()?;
    replies(&mut site, d)?;
    results(&mut site, &mut log, sh.now())?;
    let stop = d.join("_hand.stop");
    if stop.is_file() {
        return Ok(()); // (whom a task can go to is not told either: the site says it cannot take a press now)
    }
    let v = cells_for(sh);
    let mut to = |full: bool| {
        let v: Vec<String> = v
            .iter()
            .take(60)
            .map(|(a, n, what, lead)| {
                let more = if full { format!(",\"what\":{},\"lead\":{lead}", js(what)) } else { String::new() };
                format!("{{\"at\":{},\"name\":{}{more}}}", js(&s(a)), js(&n.chars().take(60).collect::<String>()))
            })
            .collect();
        site.go("PUT", "to", Some(&format!("{{\"to\":[{}]}}", v.join(","))), 20)
    };
    // (what each is for, for the assistant to choose by; a site that does not take that yet refuses the whole list: without)
    let full = to(true)?.0;
    let c = if matches!(full, 400 | 422) { to(false)?.0 } else { full };
    // (what the site said to the list, to be seen: the codes with and without what each is for, how many, how many say it)
    let (n, w, l) = v.iter().take(60).fold((0, 0, 0), |(n, w, l), x| (n + 1, w + i32::from(!x.2.is_empty()), l + i32::from(x.3)));
    let _ = crate::nf::write(d.join("_hand.names"), format!("{}\t{full}\t{c}\t{n}\t{w}\t{l}\n", sh.now()));
    if c != 200 {
        return Err(End::Later(format!("名單沒收：HTTP {c}")));
    }
    let mut seen = HashSet::new();
    loop {
        let left = end.saturating_duration_since(Instant::now()).as_secs().min(20);
        let t = Instant::now();
        let (c, b) = site.go("GET", &format!("next?wait={left}"), None, left as i64 + 15)?;
        let now = sh.now();
        let Some(J::O(mut o)) = String::from_utf8(b).ok().filter(|_| c == 200).and_then(|b| J::parse(&b)) else { return Err(End::Later(format!("看不懂網站回的（HTTP {c}）"))) };
        let it = o.iter().position(|x| x.0 == "item").map(|i| o.remove(i).1);
        let Some(mut it) = it.filter(|x| matches!(x, J::O(_))) else {
            if Instant::now() >= end {
                return Ok(());
            }
            std::thread::sleep(Duration::from_secs(1).saturating_sub(t.elapsed()));
            continue;
        };
        let id = match &it {
            J::O(m) => m.iter().find(|x| x.0 == "id").and_then(|x| if let J::S(i) = &x.1 { Some(i.clone()) } else { None }),
            _ => None,
        }.filter(|x| his(x)).unwrap_or_default();
        // (the same again in one round: what was told of it did not count there)
        if id.is_empty() || !seen.insert(id.clone()) {
            return Err(End::Later("網站又給了同一張，或編號看不懂".into()));
        }
        let got = match read(sh, &mut it, now) {
            Ok((m, mut att)) => {
                let hour = log.begun.iter().filter(|(i, t)| **i != id && now - **t < 3600).count();
                if hour >= AN_HOUR {
                    if note(&stop, now.to_string().as_bytes()) {
                        tell(sh, b"security", &format!("要看：網站那邊按「要做」一小時超過 {AN_HOUR} 張，kit 停下來不拿了（交給格做的草稿，#1303）。看過沒事就刪掉放任務那台的 {} ，下一分鐘接著拿", s(&crate::sh::pb(&stop))));
                    }
                    return Ok(());
                }
                if !log.add(now, &["begin", &id, m.get(&b"rev"[..]).map_or("", |x| x)]) {
                    return Err(End::Later("紀錄寫不進去".into()));
                }
                // (opened before, its answer lost, and pressed again for another cell or with other words: that task, no second one)
                one(sh, &mut site, &id, &m, &mut att)?.or_else(|e| made().into_iter().find(|x| x.id == id && e.0 != 2).map(|x| (x.n.into_bytes(), vec![])).ok_or(e))
            }
            Err(e) => Err(e),
        };
        match got {
            Ok((n, miss)) => {
                let w = if miss.is_empty() { String::new() } else { format!("任務開好了，但沒附上：{}", miss.join("、")) };
                if site.report(&id, &format!("\"state\":\"opened\",\"task\":{}", s(&n)), &outside(&w, LINE))? {
                    log.add(now, &["told", &id, "opened", &s(&n)]);
                }
            }
            // (nobody knows whether it was opened: the site gives it again, and the same draft is the same task)
            Err((2, ..)) => return Err(End::Later("不知道有沒有開成，下一輪再查".into())),
            Err((_, _, m)) => {
                if site.report(&id, "\"state\":\"failed\"", &outside(&String::from_utf8_lossy(&m), LINE))? {
                    log.add(now, &["told", &id, "failed"]);
                }
            }
        }
    }
}
/// TX, an action for AG on the card talk.card
fn tell(sh: &Sh, ag: &[u8], tx: &str) -> bool {
    crate::miss::act(sh, &sh.office_get("talk.card"), ag, tx.as_bytes(), b"talk:pull")
}

/// kit talk pull
pub(super) fn pull(sh: &Sh) -> i32 {
    if in_cell(sh) || !env("HC_PEER").is_empty() {
        return refuse("not_allowed", "這是排程跑的：格子和別台不能叫".as_bytes());
    }
    if !sh.office_get("tasks").is_empty() {
        return refuse("not_allowed", "只在放任務的那台跑".as_bytes());
    }
    for k in ["talk.site", "talk.user", "talk.card"] {
        let v = sh.office_get(k);
        if v.is_empty() || k != "talk.site" && !digits(&v) {
            return refuse("usage", &bb!("office.conf 還沒寫 ", k, "="));
        }
    }
    let d = sh.conf.join("notes/talk");
    let lk = crate::nf::create_dir_all(d.join("out")).and_then(|()| crate::nf::OpenOptions::new().create(true).truncate(false).write(true).open(d.join("_hand.lock")));
    let Ok(lk) = lk else { return refuse("no-write", &bb!("寫不進 ", crate::sh::pb(&d))) };
    if lk.try_lock().is_err() {
        return 0; // (the round before is still at it)
    }
    // (KIT_HAND_SECS: the tests' shorter round)
    let secs = std::env::var("KIT_HAND_SECS").ok().and_then(|x| x.parse().ok()).unwrap_or(50).min(50);
    let off = d.join("_hand.off");
    match round(sh, &d, secs) {
        Ok(()) => {
            let _ = crate::nf::remove_file(off);
            0
        }
        Err(End::Later(e)) => refuse("unreachable", e.as_bytes()),
        Err(End::None) => {
            link::again();
            refuse("unreachable", bb!("還沒連結：kit link ", HAND).as_slice())
        }
        Err(End::Off) => {
            if !off.is_file() && tell(sh, &sh.boss().0, "交給格子的連結停了：站長按了中止或拒絕，或網站不准這條。按過「要做」的草稿還在網站上，沒有開成任務；kit 不會自己再要連結。站長要用時，在放任務的那台跑 kit link handoff，請他按一次") {
                note(&off, sh.now().to_string().as_bytes());
            }
            refuse("denied", "交給格子的連結停了：要再連請手動跑 kit link handoff".as_bytes())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_python_writes_it() {
        // json.dumps(x, ensure_ascii=False, sort_keys=True, separators=(",", ":")) of the same object
        let j = J::parse(" { \"b\" : [1, -2.5, null , true, {}, [] ], \"a\":\"一\\u4e8c\\n\\t\\\"\\\\\\u0001\\u001f/\\ud83d\\ude00\\b\\f\", \"B\": {\"z\":1,\"y\":\"\"} } ").unwrap();
        assert_eq!(j.dumps(), "{\"B\":{\"y\":\"\",\"z\":1},\"a\":\"一二\\n\\t\\\"\\\\\\u0001\\u001f/😀\\b\\f\",\"b\":[1,-2.5,null,true,{},[]]}");
        for bad in ["", "{", "{\"a\"}", "{\"a\":1", "[1,]", "\"a", "\"a\\", "{\"a\":1}x", "{1:2}"] {
            assert!(J::parse(bad).is_none(), "{bad}");
        }
        assert!(J::parse(&"[".repeat(5000)).is_none());
    }
    #[test]
    fn ids() {
        assert!(his("d1") && his("d123456789"));
        assert!(!his("d1234567890") && !his("d") && !his("a1") && !his("d1/../x"));
    }
}
