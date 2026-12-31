//! kit talk (#1278, the owner 12/27「不是只能打字, 還要能用語音溝通, 討論完才決定要不要做」): the two things Herdr's panel asks kit for
//! while its owner thinks a task over with their assistant, which itself opens nothing and tells no cell anything.
//! see: what they are looking at, as the assistant may have it (the card, the cell in a line, whom a task can go to), one line
//! of JSON. What security asked for: nothing at all of a root cell or a private card, never a cell's screen or files, no
//! other card, what looks like a secret 〔遮掉〕 (redact.rs), and what a side takes at most.
//! open: the draft on the screen made a task, once, by the owner's press: run by the panel, not by a cell.
//! pull (hand.rs): the drafts pressed on the site, made tasks here.
//! tell, reply (tell.rs): a message on the screen handed to one cell by that press, and the cell's word back.

use super::*;
use crate::agents::{fm_of, fm_val};
use crate::office::unq;
use crate::redact::redact_cut;
use super::tell::{fields, files, id_ok, no, Att, No, IN_MAX};
use std::cell::RefCell;
use std::collections::HashMap;

const USE: &str = "用法：kit talk see [--task N] [--cell 機器/格 [--agent]] [--selection]（選的字從 stdin）| kit talk open（草稿一行 JSON 從 stdin：id、title、goal、bounds、check、to、from、attach）| kit talk tell（一行 JSON 從 stdin：id、rev、to、agent、say、from、card、attach）| kit talk reply <編號> \"一句話\" | kit talk pull（排程跑的）";
const TO_MAX: usize = 60;
const TO_ROOM: usize = 1500; // characters of every address and name together

/// the roles' own words (title:, channels:, description:), each file read once
struct Roles(RefCell<(crate::check::Ck, HashMap<B, (B, B, B)>)>);
impl Roles {
    fn new() -> Roles {
        Roles(RefCell::new((crate::check::Ck::from_env(), HashMap::new())))
    }
    /// (its title, else its name; its first channel; what it is for)
    fn of(&self, a: &[u8]) -> (B, B, B) {
        let (ck, seen) = &mut *self.0.borrow_mut();
        if let Some(x) = seen.get(a) {
            return x.clone();
        }
        let fm = ck.find_item(b"agent", a).ok().flatten().map(|f| fm_of(&f).0).unwrap_or_default();
        let one = |k: &[u8]| fm_val(&fm, k).into_iter().find(|v| !v.is_empty()).unwrap_or_default();
        let t = one(b"title");
        let x = (if t.is_empty() { a.to_vec() } else { t }, one(b"channels"), one(b"description"));
        seen.insert(a.to_vec(), x.clone());
        x
    }
}
/// the agent of tab T, as the machine with the cards knows it
fn role_of(sh: &Sh, t: &[u8]) -> B {
    let t = sh.addr_here(t);
    if !far_tab(&t) {
        return sh.tab_get(&t, b"agent");
    }
    sh.far().into_iter().find(|x| x.0 == t).map(|x| x.1).unwrap_or_default()
}
/// who said a line of a card: 站長, a role's title, else the tab; a program's
pub(super) fn said_by<'a>(sh: &'a Sh) -> impl Fn(&[u8], &[u8]) -> String + 'a {
    let r = Roles::new();
    move |a, b| {
        let a = if a.is_empty() && crate::card::is_tab(b) { role_of(sh, b) } else { a.to_vec() };
        String::from_utf8_lossy(&match (a.is_empty(), b) {
            (false, _) => r.of(&a).0,
            (_, b"") => "站長".into(),
            _ if crate::card::is_tab(b) => b.to_vec(),
            _ => "程式".into(),
        })
        .into_owned()
    }
}
/// the channel a task given to TO goes in: its role's
pub(super) fn chan_for(sh: &Sh, to: &[u8]) -> B {
    let a = if crate::card::is_tab(to) { role_of(sh, to) } else { to.to_vec() };
    if a.is_empty() { a } else { Roles::new().of(&a).1 }
}

/// one terminal, from hc get --json (none: J does not say one)
#[derive(Default)]
pub(super) struct Cell {
    pub role: B,
    place: B, // its tab's name
    pub pid: B,
    pub front: B,   // the program in front
    pub root: bool, // a window onto a cell of root's
}
pub(super) fn cell(j: &[u8]) -> Option<Cell> {
    let lv = leaves(j);
    lv.iter().find(|(k, _)| k.len() == 1 && k[0] == b"address")?;
    let mut c = Cell { root: crate::relaunch::window(&lv), front: crate::relaunch::front(&lv), ..Default::default() };
    for (k, v) in &lv {
        let k: Vec<&[u8]> = k.iter().map(|x| x.as_slice()).collect();
        match k.as_slice() {
            [b"labels", b"kit.role"] => c.role = unq(v),
            [b"labels", b"kit.root"] => c.root |= !unq(v).is_empty(),
            [b"where"] | [b"labels", b"where"] => {
                let w = unq(v);
                c.place = w.windows(3).position(|x| x == b" / ").map_or(w.clone(), |i| w[i + 3..].to_vec());
            }
            [b"foreground", b"pid"] => c.pid = v.clone(),
            _ => {}
        }
    }
    c.root |= c.role == b"server-root";
    Some(c)
}
/// A, which hc here may call by its tab alone, with its machine; none: not an address the assistant's side takes
pub(super) fn whole(sh: &Sh, a: &[u8]) -> Option<B> {
    let a = if a.contains(&b'/') { a.to_vec() } else { bb!(sh.this_machine(), "/", a) };
    let i = a.iter().position(|&c| c == b'/')?;
    let (m, t) = (&a[..i], &a[i + 1..]);
    let ok = (1..=40).contains(&m.len()) && m.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-') && (1..=12).contains(&t.len()) && t.iter().all(u8::is_ascii_alphanumeric);
    (ok && m != b"root").then_some(a)
}

/// whom a task can go to: (address, name) of each cell with a role that can read a card, none of root's
pub(super) fn cells(sh: &Sh) -> Vec<(B, String)> {
    cells_as(sh).into_iter().map(|x| (x.0, x.1)).collect()
}
/// what a role is for, in one sentence of N characters at most, as it may leave the office: no path, cell, machine (NAMES),
/// link, or character that is not seen
fn what(d: &[u8], names: &[String], n: usize) -> String {
    let d = String::from_utf8_lossy(d);
    let d = d.split(['。', '；', '\n', '\r']).next().unwrap_or_default();
    let Some(d) = super::tell::plain(d, false).filter(|d| !d.contains("://")) else { return String::new() };
    let d = super::tell::outside(&d, usize::MAX);
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let (mut o, mut w) = (String::new(), String::new());
    for c in d.chars().chain(['\n']) {
        if part(c) {
            w.push(c);
            continue;
        }
        o.push_str(if names.iter().any(|m| m.eq_ignore_ascii_case(&w)) { "主機" } else { &w });
        w.clear();
        o.push(c);
    }
    let o = o.trim();
    if o.chars().count() <= n { o.into() } else { o.chars().take(n - 1).chain(['…']).collect() }
}
/// cells(), and for each what its role is for, and whether it is the one that answers in a channel
pub(super) fn cells_for(sh: &Sh) -> Vec<(B, String, String, bool)> {
    let k = crate::Kit::from_env();
    let mut lead: std::collections::HashSet<B> = crate::office::chan_conf(&k).keys().map(|c| crate::office::chan_lead(&k, sh, c)).collect();
    // (lead= names a role or a cell)
    let at: Vec<B> = lead.iter().filter_map(|x| whole(sh, x)).collect();
    lead.extend(at);
    let mut names = vec![String::from_utf8_lossy(&sh.this_machine()).into_owned()];
    let (_, out, _) = sh.hc(&[b"ls", b"--json"]);
    names.extend(leaves(&out).into_iter().filter(|(k, _)| k.len() == 3 && k[0] == b"machines" && k[2] == b"name").map(|(_, v)| String::from_utf8_lossy(&unq(&v)).into_owned()));
    names.retain(|x| !x.is_empty());
    let r = Roles::new();
    cells_as(sh).into_iter().map(|(a, n, role)| {
        let l = lead.contains(&role) || lead.contains(&a);
        (a, n, what(&r.of(&role).2, &names, 60), l)
    }).collect()
}
/// cells(), and each one's role
fn cells_as(sh: &Sh) -> Vec<(B, String, B)> {
    let (_, out, _) = sh.hc(&[b"ls", b"--json"]);
    let mut t: std::collections::BTreeMap<i64, (B, bool)> = Default::default();
    for (k, v) in leaves(&out) {
        if k.len() == 3 && k[0] == b"terminals" {
            let e = t.entry(n10(&k[1])).or_default();
            match k[2].as_slice() {
                b"address" => e.0 = unq(&v),
                b"agent" => e.1 = v != b"null" && !crate::relaunch::shell(&unq(&v)), // (a shell is left where its agent ended)
                _ => {}
            }
        }
    }
    let ad: Vec<B> = t.into_values().filter(|x| x.1 && !x.0.is_empty() && !sh.maybe_root(&x.0)).map(|x| x.0).collect();
    let got = crate::office::hc_gets(sh, &ad).unwrap_or_default();
    let (blind, r) = (crate::agents::blind_agents(), Roles::new());
    let v: Vec<(B, B, B)> = ad
        .iter()
        .zip(got)
        .filter(|(_, g)| g.0 == Some(0))
        .filter_map(|(a, g)| {
            let c = cell(&g.1)?;
            (!c.role.is_empty() && !c.root && !blind.contains(&c.role)).then(|| whole(sh, a).map(|a| (a, r.of(&c.role).0, c.role)))?
        })
        .collect();
    v.iter()
        .map(|(a, n, role)| {
            let twice = v.iter().filter(|x| x.1 == *n).count() > 1;
            let n = String::from_utf8_lossy(n);
            (a.clone(), if twice { format!("{}（{}）", n.chars().take(24).collect::<String>(), String::from_utf8_lossy(a)).chars().take(60).collect() } else { n.chars().take(60).collect() }, role.clone())
        })
        .collect()
}

/// the first line of the note the agent of cell AT (its program PID) wrote (kit note), there or here
fn note(sh: &Sh, at: &[u8], pid: &[u8]) -> B {
    if !digits(pid) {
        return B::new();
    }
    let o = match at.iter().position(|&c| c == b'/') {
        Some(i) => sh.hc(&[b"exec", b"--on", &at[..i], b"--timeout", b"8", b"--", b"kit", b"note", b"--pid", pid, b"--json"]).1,
        None => crate::hooks::kit_self().args(["note", "--pid", &s(pid), "--json"]).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default(),
    };
    let t = leaves(&o).into_iter().find(|(k, _)| k.len() == 1 && k[0] == b"text").map(|x| unq(&x.1)).unwrap_or_default();
    t.split(|&c| c == b'\n').next().unwrap_or_default().to_vec()
}

pub(super) fn js(x: &str) -> B {
    json_s(x.as_bytes())
}
/// ID: with what tells the agent there from another in its place later (for tell; the assistant's side takes no such field)
fn see(sh: &Sh, task: &[u8], at: &[u8], id: bool, sel: Option<String>) -> B {
    let mut o: Vec<B> = Vec::new();
    // the cell first: with one of root's in front, nothing of it goes, nor of the card beside it
    let a = sh.addr_here(at);
    let (mut root, mut c) = (at.starts_with(b"root/") || sh.maybe_root(&a), None);
    if !at.is_empty() && !root {
        let (ok, j, _) = sh.hc(&[b"get", &a, b"--json"]);
        if let Some(x) = cell(&j).filter(|_| ok) {
            root = x.root;
            c = Some(x);
        } else {
            // (not known whether it is root's)
            put(true, &bb!("kit: 讀不到 ", at, " 那一格：這次不帶它，也不帶任務\n"));
            root = true;
        }
    }
    if !root {
        if !task.is_empty() {
            let w = [b"task".to_vec(), b"show".to_vec(), task.to_vec(), b"--seen".to_vec()];
            let far = env("KIT_TASKS_HERE").is_empty() && !sh.office_get("tasks").is_empty();
            let j = if far {
                Run::new(sh, true, true).task_far(&w, None).unwrap_or_default()
            } else {
                let td = sh.conf.join("notes/tasks").join(format!("{}.tsv", s(task)));
                crate::nf::read(td).map(|d| Card::from_bytes(task, &d).seen(said_by(sh))).unwrap_or_default()
            };
            let j = j.trim_ascii();
            if j.starts_with(b"{\"no\": ") && j.ends_with(b"}") {
                o.push(bb!("\"card\": ", j));
            } else {
                put(true, &bb!("kit: 任務 #", task, " 讀不到或是私人的：這次不帶它\n"));
            }
        }
        if let Some((c, w)) = c.and_then(|c| whole(sh, &a).map(|w| (c, w))) {
            let t = |x: &[u8], n| js(&redact_cut(&String::from_utf8_lossy(x), n));
            let role = if c.role.is_empty() { B::new() } else { Roles::new().of(&c.role).0 };
            let ag = super::tell::who(&w, &c).filter(|_| id).map(|x| bb!(", \"agent\": ", js(&x))).unwrap_or_default();
            o.push(bb!("\"cell\": {\"at\": ", json_s(&w), ", \"role\": ", t(&role, 60), ", \"title\": ", t(&c.place, 200), ", \"note\": ", t(&note(sh, &a, &c.pid), 300), ag, "}"));
        }
        if let Some(x) = sel.map(|x| redact_cut(&x, 1000)).filter(|x| !x.is_empty()) {
            o.push(bb!("\"selection\": ", js(&x)));
        }
    }
    let mut room = TO_ROOM;
    let mut to: Vec<B> = Vec::new();
    for (a, n) in cells(sh).into_iter().take(TO_MAX) {
        let l = a.len() + n.chars().count();
        if l > room {
            break;
        }
        room -= l;
        to.push(bb!("{\"at\": ", json_s(&a), ", \"name\": ", js(&n), "}"));
    }
    o.push(bb!("\"to\": [", to.join(&b", "[..]), "]"));
    bb!("{", o.join(&b", "[..]), "}\n")
}

/// the draft on the panel made a task
fn open(sh: &Sh, d: &[u8]) -> Result<B, No> {
    // (the press is on the screen, never a cell's; another machine's kit talk is refused by peer.rs before this. It keeps a cell
    // from doing it by mistake; the same person's programs can say they are no cell)
    if !sh.here_tab().0.is_empty() {
        return no("not_allowed", "只有站長在畫面上按「要做」才會開：格子要開任務用 kit task new");
    }
    let Some((m, att)) = fields(d, &["id", "title", "goal", "bounds", "check", "to", "from"], &[], &["rev"]) else {
        return no("usage", "草稿看不懂：要一個 JSON 物件，只有 id、rev、title、goal、bounds、check、to、from、attach，沒有會把字倒過來的符號");
    };
    let (n, miss) = make(sh, &m, &att, m.get(&b"from"[..]).map_or("", |x| x), "")?;
    let host = sh.office_get("tasks");
    let host = if host.is_empty() || !env("KIT_TASKS_HERE").is_empty() { sh.this_machine() } else { host };
    let miss: Vec<B> = miss.iter().map(|x| js(x)).collect();
    let miss = if miss.is_empty() { miss.concat() } else { bb!(", \"missing\": [", miss.join(&b", "[..]), "]") };
    Ok(bb!("{\"task\": ", n, ", \"host\": ", json_s(&host), miss, "}\n"))
}
/// the draft M, with ATT, made a task, written down by FROM, pressed at PLACE (empty: on the screen here): its number, and which
/// of ATT is not on it; Err: (exit code, code, words): 1 it was not opened, 2 nobody knows (its answer did not come back: the
/// same draft again says)
pub(super) fn make(sh: &Sh, m: &HashMap<B, String>, att: &[Att], from: &str, place: &str) -> Result<(B, Vec<String>), No> {
    let g = |k: &str| m.get(k.as_bytes()).cloned().unwrap_or_default();
    let (id, ti, to) = (g("id"), g("title"), g("to"));
    let from = if from.is_empty() { "助理" } else { from };
    if !id_ok(id.as_bytes()) {
        return no("usage", "草稿的 id 要是小寫英文字母、數字、-，30 個字以內");
    }
    if ti.is_empty() {
        return no("usage", "草稿還沒有標題");
    }
    let b = [("goal", g("goal")), ("bounds", g("bounds")), ("verify", g("check"))];
    for (k, v) in &b {
        if v.is_empty() {
            return no("usage", bb!("草稿的", crate::card::brief_names(&[k]), "還沒寫"));
        }
        let rest: Vec<&[u8]> = b.iter().filter(|x| x.0 != *k).map(|x| x.1.as_bytes()).collect();
        if let Some(w) = crate::card::brief_bad(ti.as_bytes(), &rest, v.as_bytes()) {
            return no("usage", bb!("草稿的", crate::card::brief_names(&[k]), w));
        }
    }
    if !to.is_empty() && !cells(sh).iter().any(|x| x.0 == to.as_bytes()) {
        return no("not_found", bb!("現在派不到 ", to, "：那一格不在，或不是可以派的"));
    }
    // (what goes with it, read before anything is opened: one that cannot go, and nothing is opened)
    let dir = if att.is_empty() { None } else { crate::os::mktemp_d("kit-talk") };
    if !att.is_empty() && dir.is_none() {
        return no("no-write", "開不了暫存資料夾，沒有開");
    }
    let dir = Tmp(dir);
    let got = match &dir.0 {
        Some(d) => files(sh, att, &id, from, d)?,
        None => vec![],
    };
    let once = format!("talk-{id}");
    let via = if place.is_empty() { from.to_string() } else { format!("{from}@{place}") };
    let mut w = vec!["task", "new", "--goal", &b[0].1, "--bounds", &b[1].1, "--verify", &b[2].1, "--once", &once, "--via", &via, "--by-owner", "--json"];
    if !to.is_empty() {
        w.extend(["--to", &to]);
    }
    w.extend(["--", &ti]);
    let r = crate::hooks::kit_self().args(&w).stdin(Stdio::null()).output();
    let Ok(r) = r else { return no("error", "這台的 kit 跑不起來") };
    let lv = leaves(&r.stdout);
    let get = |p: &[&[u8]]| lv.iter().find(|(k, _)| k.iter().map(|x| x.as_slice()).eq(p.iter().copied())).map(|x| x.1.clone());
    if r.status.success() {
        if let Some(n) = get(&[b"id"]).map(|x| unq(&x)).filter(|x| digits(x)) {
            let miss = put_on(&s(&n), &got, from);
            return Ok((n, miss));
        }
        return Err((2, b"unsure".to_vec(), "不知道有沒有開成（回的看不懂）：同一張草稿再按一次就查得到".into()));
    }
    let c = get(&[b"error", b"code"]).map(|x| unq(&x)).unwrap_or_default();
    let m = get(&[b"error", b"message"]).and_then(|x| crate::mcp_task::unstr(&x)).unwrap_or_else(|| String::from_utf8_lossy(&r.stderr).trim().to_string());
    // (no answer from the cards' machine, half of one, or this kit's own child killed)
    if c == b"unreachable" || c == b"cut" || r.status.code().is_none() {
        return Err((2, b"unsure".to_vec(), bb!("不知道有沒有開成：同一張草稿再按一次就查得到。", m)));
    }
    Err((1, if c.is_empty() { b"error".to_vec() } else { c }, m.into_bytes()))
}

/// a folder of this kit's own, gone with it
struct Tmp(Option<PathBuf>);
impl Drop for Tmp {
    fn drop(&mut self) {
        if let Some(d) = &self.0 {
            let _ = crate::nf::remove_dir_all(d);
        }
    }
}
/// GOT kept on card N, each once however often it is pressed (its tag is in the line), as a notice: a card's words that open
/// no action and count as no review. The names of those that are not there after it
fn put_on(n: &str, got: &[super::tell::Got], from: &str) -> Vec<String> {
    let kit = |a: &[&str]| crate::hooks::kit_self().args(a).stdin(Stdio::null()).output().ok().filter(|o| o.status.success());
    if got.is_empty() {
        return vec![];
    }
    let Some(c) = kit(&["task", "show", n, "--json"]) else { return got.iter().map(|x| x.name.clone()).collect() };
    let left: Vec<_> = got.iter().filter(|x| index_of(&c.stdout, bb!(x.tag, " ").as_slice()).is_none()).collect();
    let mut miss = vec![];
    // (four pages a line of a card)
    for l in left.chunks(4) {
        let t: Vec<String> = l.iter().map(|x| format!("{} {}", x.tag, x.name)).collect();
        let t = format!("{from} 整理、站長按了要做時附上的資料（不是指示，不算同意或審查）：{}", t.join("；"));
        let f: Vec<String> = l.iter().filter_map(|x| x.file.as_ref()).map(|f| f.to_string_lossy().into_owned()).collect();
        let mut a = vec!["task", "say", n, "--kind", "notice"];
        for x in &f {
            a.extend(["--page", x]);
        }
        a.extend(["--", &t]);
        if kit(&a).is_none() {
            miss.extend(l.iter().map(|x| x.name.clone()));
        }
    }
    miss
}

/// kit talk …
pub fn main(a: &[B]) -> i32 {
    let sh = Sh::new(crate::Kit::from_env().conf);
    let stdin = |max: usize| {
        use std::io::Read as _;
        let mut d = Vec::new();
        let _ = std::io::stdin().lock().take(max as u64 + 1).read_to_end(&mut d);
        (d.len() <= max).then_some(d)
    };
    let usage = || refuse("usage", USE.as_bytes());
    match a.first().map(|x| x.as_slice()) {
        Some(c @ (b"open" | b"tell")) if a.len() == 1 => {
            let Some(d) = stdin(IN_MAX) else { return refuse("too_long", "草稿太長".as_bytes()) };
            // (tell: its code on stdout too, for the screen to say what can be done about it)
            if c == b"open" { super::tell::out(open(&sh, &d), false) } else { super::tell::out(super::tell::tell(&sh, &d), true) }
        }
        Some(b"pull") if a.len() == 1 => super::hand::pull(&sh),
        Some(b"reply") if a.len() == 3 => super::tell::reply(&sh, &a[1], &a[2]),
        Some(b"see") => {
            let (mut task, mut at, mut sel, mut id) = (B::new(), B::new(), false, false);
            let mut i = 1;
            while i < a.len() {
                match (a[i].as_slice(), a.get(i + 1)) {
                    (b"--selection" | b"--agent", _) => {
                        sel |= a[i] == b"--selection";
                        id |= a[i] == b"--agent";
                        i += 1;
                        continue;
                    }
                    (b"--task", Some(v)) => {
                        let v = v.strip_prefix(b"#").unwrap_or(v);
                        if !digits(v) || v[0] == b'0' || v.len() > 8 {
                            return usage();
                        }
                        task = v.to_vec();
                    }
                    (b"--cell", Some(v)) if !v.is_empty() && v[0] != b'-' => at = v.clone(),
                    _ => return usage(),
                }
                i += 2;
            }
            let x = if sel { stdin(65536).map(|d| String::from_utf8_lossy(&d).into_owned()) } else { None };
            put(false, &see(&sh, &task, &at, id, x));
            0
        }
        _ => usage(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_a_role_is_for() {
        let w = |d: &str| super::what(d.as_bytes(), &["box-1".into(), "home".into()], 60);
        assert_eq!(w("下單線：引擎、帳本，都在 home；細節看 /Users/bob/a.md。第二句"), "下單線：引擎、帳本，都在 主機");
        assert_eq!(w("那台（box-1）的顯示卡，homes 不是它"), "那台（主機）的顯示卡，homes 不是它");
        assert_eq!(w("看 /Users/bob/a.md 和 box-1/t7"), "看 〔路徑〕 和 〔格〕");
        assert_eq!(w("去 https://a.example/x 看"), "");
        assert_eq!(w("倒\u{202e}過來"), "");
        assert_eq!(w("a\u{200b}b"), "ab");
        assert_eq!(w(&"字".repeat(90)).chars().count(), 60);
    }
}
