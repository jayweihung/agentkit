//! (#1508) GPT in a reviewer's cell: its review of a commit counts as a Claude's does; of a file (64 letters: what root installs) never.
//! It writes in one folder of its own (BOX), read only everywhere else; kit, outside the sandbox, puts that in ~/reviewer with every
//! line marked, so no gate finds a verdict of its at the start of a line but the one kit writes itself, from the sha alone:
//! 「給過 <commit>」 or 「要改 <sha>」, with the model that said it under it.
//! Which records are GPT's is kit's own list (ctx/gpt-swap/.review/NAME: CELL, the source's sha256, the record's, its verdict: the
//! sha it stops, PASS and the one it passes, - or void), not what a file says: GPT cannot write there.
use crate::llm::Llm;
use crate::sh::{lines, p, s, Sh, B};
use crate::swap::Mark;
use std::path::{Path, PathBuf};

/// the one folder in the cell's own that GPT writes in there
pub(crate) const BOX: &str = "審查";
/// what the Claude that is back is told, whatever GPT said
pub(crate) const NOT_ONE: &str = "上一段是 GPT 審的。下面的紀錄寫了「給過」的 commit 算正式核准；安裝檔和沒寫給過的不算，你要寫給過就自己從頭看過。";
const MOST: u64 = 256 * 1024;

pub(crate) fn hold() -> PathBuf {
    p(&crate::run::home()).join("reviewer")
}
/// where reviews are kept, those of them this machine has: no GPT of any role writes there
pub(crate) fn kept() -> Vec<PathBuf> {
    vec![hold(), "/var/lib/qt-review".into()].into_iter().filter(|d| d.symlink_metadata().is_ok()).collect()
}
/// a role whose word is an approval: by hand only, never by itself
pub(crate) fn ours(role: &[u8]) -> bool {
    crate::agents::locked_roles().iter().any(|r| r == role)
}
/// the cell this runs in is such a role's and GPT is in it now: on a card it gives a verdict on a commit and marks its review done; no
/// other thing that waits for a review goes on by it (a file's verdict, what names a setup, a card closed). Coming in counts as in. Its name alone is asked: no wall against one that lies
pub(crate) fn judging(sh: &Sh) -> bool {
    let a = sh.addr_here(&sh.here_tab().0);
    if a.is_empty() || a.contains(&b'/') {
        return false;
    }
    match crate::swap::mark(&sh.tab_dir(&a)) {
        Some(m) => !matches!(m.step.as_str(), "back" | "undo") && ours(m.role.as_bytes()),
        None => Llm::of(&sh.tab_get(&a, b"tool")).is_some_and(|l| l != Llm::DEFAULT) && ours(&sh.tab_get(&a, b"agent")),
    }
}
/// what is said to it then, WHAT: what it asked for
pub(crate) fn not_now(what: &str) -> Vec<u8> {
    format!("這格現在是 GPT，{what}：看法用 kit task say 說，紀錄寫在 {BOX}/；留給換回來的 Claude").into_bytes()
}
/// the words of an action are of a setup, which root runs: its review is a Claude's. As setup-approved reads them, and wider
pub(crate) fn of_setup(x: &[u8]) -> bool {
    let x = s(x).to_ascii_lowercase();
    x.contains("setup") || x.contains("root-home-run") || x.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w.len() == 64 && w.bytes().all(|c| c.is_ascii_hexdigit()))
}
/// of those, one that may be GPT's: what it does is write records. server-root acts as root: never
fn writes(role: &[u8]) -> bool {
    role == b"reviewer" || role == b"security"
}
/// cell A of such a role may be GPT's: a reviewer or security, one office.conf's swap.review names, on a machine that keeps reviews
pub(crate) fn may(sh: &Sh, a: &[u8], role: &[u8]) -> Result<(), String> {
    if !writes(role) {
        return Err(format!("{} 的紀錄沒有辦法標成 GPT 寫的，不能換", s(role)));
    }
    if !crate::fence::list(sh, "swap.review").iter().any(|x| x == a) {
        return Err("審查和資安的格一格一格開放換 GPT，這格還沒開（office.conf 的 swap.review）".into());
    }
    if !hold().symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err("這台沒有放審查紀錄的資料夾（~/reviewer），先不能換".into());
    }
    Ok(())
}
/// none of what GPT writes in (V) is where reviews are kept, in it, or above it
pub(crate) fn apart(v: &[PathBuf]) -> Result<(), String> {
    let real = |x: &Path| std::fs::canonicalize(x).unwrap_or_else(|_| x.to_path_buf());
    for k in kept().iter().map(|k| real(k)) {
        if let Some(x) = v.iter().find(|x| real(x).starts_with(&k) || k.starts_with(real(x))) {
            return Err(format!("{} 跟放審查紀錄的資料夾 {} 重疊，換成 GPT 就改得到別人的紀錄，不換", x.display(), k.display()));
        }
    }
    Ok(())
}
/// that folder in DIR, made if it is not there. Err: it is a link or no folder
pub(crate) fn made(dir: &Path) -> Result<PathBuf, String> {
    let d = dir.join(BOX);
    match d.symlink_metadata() {
        Ok(m) if m.is_dir() => Ok(d),
        Ok(_) => Err(format!("{} 不是資料夾（或是連結），不換", d.display())),
        Err(_) => crate::nf::create_dir(&d).map(|()| d.clone()).map_err(|e| format!("{}：{e}，不換", d.display())),
    }
}

struct Rec {
    cell: String,
    src: String,
    out: String,
    /// the sha it says 要改 of, PASS and the one it says 給過 of, - for none, VOID
    no: String,
}
const VOID: &str = "void";
const PASS: &str = "給過 ";
const BEFORE: &str = "before.list";
fn list(sh: &Sh) -> PathBuf {
    sh.conf.join("ctx/gpt-swap/.review")
}
/// the names there were when a GPT's 給過 began to count, in kit's list and in the folders GPT was writing in: none of these ever
/// does, whatever is added to it. The patrol's, once, before it takes any. One of those not read (not there is read): not written,
/// asked again the next time; till it is, no 給過 is taken
pub(crate) fn since(sh: &Sh) {
    let f = list(sh).join(BEFORE);
    if f.symlink_metadata().is_ok() {
        return;
    }
    if let Ok(v) = names_now(sh) {
        if crate::nf::create_dir_all(list(sh)).is_ok() {
            crate::provider::write_record(&list(sh), BEFORE, v.iter().filter(|n| n.ends_with(".txt") && !n.contains('\n')).map(|n| format!("{n}\n")).collect::<String>().as_bytes());
        }
    }
}
fn names_now(sh: &Sh) -> std::io::Result<Vec<String>> {
    use std::io::{Error, ErrorKind::NotFound};
    let names = |d: &Path| match crate::nf::read_dir(d) {
        Ok(r) => r.map(|e| e.map(|e| e.file_name().to_string_lossy().into_owned())).collect(),
        Err(e) if e.kind() == NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    };
    let mut v: Vec<String> = names(&list(sh))?;
    // (beside the cells' marks: kit's own, with a dot, and models.json)
    for a in names(&sh.conf.join("ctx/gpt-swap"))?.iter().filter(|a| !a.starts_with('.') && !a.ends_with(".json")) {
        let m = crate::swap::mark(&sh.tab_dir(a.as_bytes())).ok_or_else(|| Error::other("a mark not read"))?;
        if ours(m.role.as_bytes()) {
            match std::fs::canonicalize(&m.dir) {
                Ok(d) => v.extend(names(&d.join(BOX))?),
                Err(e) if e.kind() == NotFound => {}
                Err(e) => return Err(e),
            }
        }
    }
    Ok(v)
}
fn rec(sh: &Sh, name: &str) -> Option<Rec> {
    let d = crate::nf::read_to_string(list(sh).join(name)).ok()?;
    let [cell, src, out, no] = d.trim_end().split('\t').collect::<Vec<_>>()[..] else { return None };
    Some(Rec { cell: cell.into(), src: src.into(), out: out.into(), no: no.into() })
}
fn put(sh: &Sh, name: &str, r: &Rec) -> bool {
    crate::nf::create_dir_all(list(sh)).is_ok() && crate::provider::write_record(&list(sh), name, format!("{}\t{}\t{}\t{}\n", r.cell, r.src, r.out, r.no).as_bytes())
}
fn sum(b: &[u8]) -> String {
    crate::rootd::hex(&crate::sha::sha256(b))
}
fn at(sh: &Sh) -> String {
    crate::sh::date_at(sh.now(), "+%Y-%m-%d %H:%M").unwrap_or_default()
}
fn me(sh: &Sh, id: &[u8]) -> String {
    format!("{}/{}", s(&sh.office_get("machine")), s(id))
}
/// NAME is <small letters, digits, ->-ID.txt
fn named(name: &str, id: &str) -> bool {
    name.len() <= 120 && !name.starts_with('-') && name.strip_suffix(".txt").and_then(|n| n.strip_suffix(id)).is_some_and(|n| n.len() > 1 && n.ends_with('-')) && name.trim_end_matches(".txt").bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
/// the verdict of the first line, as Rec's no. Err: one that could be taken for another. A 給過 of a file is none
fn says(text: &str) -> Result<Option<String>, String> {
    let l = text.lines().next().unwrap_or("").trim();
    let Some(x) = l.strip_prefix("給過") else { return stops(l).map(|k| k.map(str::to_string)) };
    let k = x.trim_start_matches([' ', '：', ':']);
    if !matches!(k.len(), 40 | 64) || !k.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')) {
        return Err("第一行寫了給過，只能是「給過 <完整 sha>」，說明寫在下一行".into());
    }
    if text.lines().skip(1).any(|l| ["要改", "收回", "先不放行"].iter().any(|w| l.trim_start().starts_with(w)) && l.contains(k)) {
        return Err("第一行寫給過，後面又對同一個 sha 寫要改或收回".into());
    }
    Ok((k.len() == 40).then(|| format!("{PASS}{k}")))
}
/// A first-line withdrawal blocks the same revision as a rejection.
fn stops(text: &str) -> Result<Option<&str>, String> {
    let l = text.lines().next().unwrap_or("").trim_start();
    let Some(x) = l.strip_prefix("要改").or_else(|| l.strip_prefix("收回")) else { return Ok(None) };
    let x = x.trim_start_matches([' ', '：', ':']);
    let k = &x[..x.bytes().take_while(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')).count()];
    let end = x[k.len()..].chars().next().is_none_or(|c| matches!(c, ' ' | '（' | '，' | '。' | '：'));
    if matches!(k.len(), 40 | 64) && end { Ok(Some(k)) } else { Err("第一行寫了要改或收回，後面不是完整的 sha（40 或 64 碼）".into()) }
}
/// the record of TEXT, NO its verdict: every line of it marked, so that none begins with a word a gate looks for
fn record(text: &str, no: Option<&str>, model: &str, who: &str, at: &str) -> String {
    let head = no.map(|k| if k.starts_with(PASS) { format!("{k}\n") } else { format!("要改 {k}\n") }).unwrap_or_default();
    let none = if no.is_some() { "" } else { "（這份不算核准；安裝檔要 Claude 審）" };
    format!("{head}GPT 審{none}：{model}，{who}，{at}\n{}", text.lines().map(|l| format!("GPT｜{l}\n")).collect::<String>())
}
/// NAME in FROM read once, by what was opened and not by its name: GPT can put a link, a pipe or another folder in its place
fn read(from: &Path, name: &str) -> Result<String, String> {
    use std::io::Read;
    let h = crate::nf::open_now(&from.join(name)).map_err(|e| format!("打不開：{e}"))?;
    let m = h.metadata().map_err(|e| format!("讀不到：{e}"))?;
    if !m.is_file() || crate::fence::twice(&h) {
        return Err("不是一般的檔案，或還有別的名字（硬連結）".into());
    }
    if crate::nf::real(&h).is_none_or(|x| x != from.join(name)) {
        return Err("真正的位置不在這格的審查資料夾裡（途中有連結）".into());
    }
    let mut b = B::new();
    if h.take(MOST + 1).read_to_end(&mut b).is_err() || b.len() as u64 > MOST {
        return Err("讀不到，或超過 256 KB".into());
    }
    let t = String::from_utf8(b).map_err(|_| "不是 UTF-8 的文字")?;
    // (what some reader takes for the end of a line would begin one with no mark)
    if t.chars().any(|c| (c.is_control() && c != '\n' && c != '\t') || matches!(c, '\u{2028}' | '\u{2029}')) {
        return Err("裡面有控制字元（\\r 也算）".into());
    }
    if t.trim().is_empty() { Err("是空的".into()) } else { Ok(t) }
}
/// NAME made in D, whole or not at all: kit's first line with no 「GPT 審」 under it would be read as a Claude's. One put there
/// meanwhile is not written over
fn new(d: &Path, name: &str, b: &[u8]) -> bool {
    let n = format!("{name}.new"); // (no gate reads a name like it)
    let ok = crate::provider::write_record(d, &n, b) && crate::nf::hard_link(d.join(&n), d.join(name)).is_ok();
    let _ = crate::nf::remove_file(d.join(&n));
    ok
}
/// NAME, written by the GPT of cell ID, to where the reviews are. True: written now
fn take(sh: &Sh, id: &[u8], from: &Path, name: &str, model: &str) -> Result<bool, String> {
    if !named(name, &s(id)) {
        return Err(format!("檔名要像 kit-1a2b3c4-{}.txt（小寫英文、數字、-，最後是這格的名字）", s(id)));
    }
    let text = read(from, name)?;
    let (src, dest, old) = (sum(text.as_bytes()), hold().join(name), rec(sh, name));
    let there = dest.symlink_metadata().is_ok();
    if there && old.as_ref().is_some_and(|r| r.src == src && r.cell == s(id)) {
        return Ok(false);
    }
    let no = says(&text)?;
    let no = no.as_deref();
    if no.is_some_and(|n| n.starts_with(PASS)) {
        let b = crate::nf::read_to_string(list(sh).join(BEFORE)).map_err(|_| "更新前有哪些舊紀錄還沒記好，給過先不收，下次巡邏再試")?;
        if b.lines().any(|x| x == name) {
            return Err("這個檔名是 GPT 的給過還不算核准時寫的，不會變成核准：同一個 sha 自己再核一次，換一個檔名寫".into());
        }
    }
    // (kit's list says so whether or not the record is still there)
    match &old {
        Some(r) if r.no == VOID => return Err("這份已經作廢，不再更新：換一個檔名".into()),
        Some(r) if r.no != "-" && !r.no.starts_with(PASS) && Some(r.no.as_str()) != no => return Err("上一版寫了要改，GPT 不能自己收掉：請同角色的 Claude 看過後作廢，新的結論換一個檔名".into()),
        _ => {}
    }
    if there && !old.as_ref().is_some_and(|r| r.cell == s(id) && crate::nf::read(&dest).is_ok_and(|b| sum(&b) == r.out)) {
        return Err("審查夾已經有同名的紀錄，不是這格的 GPT 寫的，不蓋：換一個檔名".into());
    }
    let out = record(&text, no, model, &me(sh, id), &at(sh));
    let r = Rec { cell: s(id), src, out: sum(out.as_bytes()), no: no.unwrap_or("-").into() };
    let ok = if there {
        put(sh, name, &r) && crate::provider::write_record(&hold(), name, out.as_bytes())
    } else {
        put(sh, name, &r) && new(&hold(), name, out.as_bytes())
    };
    if ok { Ok(true) } else { Err("寫不進審查夾".into()) }
}
/// what the GPT of cell ID, there as M says, left to be put with the reviews. ALL: it is gone, else not one it may be writing.
/// One that is not taken: said on its card, once
pub(crate) fn collect(sh: &Sh, id: &[u8], m: &Mark, all: bool) {
    if Llm::of(m.to.as_bytes()).is_none_or(|l| l == Llm::DEFAULT) || !ours(m.role.as_bytes()) {
        return;
    }
    let Ok(from) = std::fs::canonicalize(&m.dir).map(|d| d.join(BOX)) else { return };
    let old = |f: &Path| f.symlink_metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() >= 20);
    let mut v: Vec<String> = crate::nf::read_dir(&from).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| n.ends_with(".txt")).collect();
    v.sort();
    let model = crate::swap::running(sh, id);
    let no = list(sh).join(".no").join(p(id));
    let (was, mut now) = (crate::nf::read_to_string(&no).unwrap_or_default(), String::new());
    for n in v.iter().take(200).filter(|n| all || old(&from.join(n))) {
        match take(sh, id, &from, n, &model) {
            Ok(true) => crate::swap::log(sh, id, &format!("GPT 的審查紀錄放到 ~/reviewer/{n}")),
            Ok(false) => {}
            Err(e) => {
                let l = format!("{}：{e}", n.chars().filter(|c| !c.is_control()).take(80).collect::<String>());
                if !was.lines().any(|x| x == l) && now.lines().count() < 5 {
                    crate::swap::log(sh, id, &format!("GPT 的審查紀錄沒收：{l}"));
                    crate::relaunch::office_say(id, format!("審查紀錄沒收進審查夾：{l}").as_bytes());
                }
                now.push_str(&format!("{l}\n"));
            }
        }
    }
    if was != now {
        let _ = crate::nf::create_dir_all(no.parent().unwrap_or(&no)).and_then(|_| crate::nf::write(&no, now));
    }
}
/// GPT is gone from cell ID and its reviews are taken: the folder it wrote in is moved out of the cell's own, as it is, to where
/// neither works: a CLAUDE.md in it would be followed by a Claude that reads anything there. Err: it is still there
pub(crate) fn aside(sh: &Sh, id: &[u8], m: &Mark) -> Result<(), String> {
    let d = Path::new(&m.dir).join(BOX);
    if !ours(m.role.as_bytes()) || d.symlink_metadata().is_err() || crate::nf::remove_dir(&d).is_ok() {
        return Ok(());
    }
    let to = sh.conf.join("ctx/gpt-swap/.review-box");
    let to = (0..).map(|n| to.join(format!("{}-{}-{n}", s(id), sh.now()))).find(|x| x.symlink_metadata().is_err()).unwrap_or(to);
    crate::nf::create_dir_all(to.parent().unwrap_or(&to)).and_then(|()| crate::nf::rename(&d, &to)).map_err(|e| format!("GPT 寫審查紀錄的資料夾搬不走（{}）：{e}", d.display()))?;
    crate::swap::log(sh, id, &format!("GPT 寫審查紀錄的資料夾搬到 {}", to.display()));
    Ok(())
}
/// what the Claude that is back is told of what GPT did there: the records' names and the verdict of each, no word of GPT's
pub(crate) fn told(sh: &Sh, id: &[u8]) -> String {
    let mut v: Vec<(std::time::SystemTime, String)> = crate::nf::read_dir(list(sh)).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().into_string().ok().filter(|n| named(n, &s(id)))?;
        let r = rec(sh, &n).filter(|r| r.cell == s(id))?;
        let what = if r.no == VOID { "（作廢了）".into() } else if r.no == "-" { String::new() } else if r.no.starts_with(PASS) { format!("：{}", r.no) } else { format!("：要改 {}", r.no) };
        Some((e.metadata().ok()?.modified().ok()?, format!("- ~/reviewer/{n}{what}\n")))
    }).collect();
    v.sort_by(|a, b| b.cmp(a));
    let l: String = v.into_iter().take(20).map(|x| x.1).collect();
    format!("\n## 這格的 GPT 寫過的審查紀錄（新的在前，最多 20 份）\n{}\n看過不同意其中的給過或要改：`kit office review-void <檔名> \"為什麼\"`。GPT 說過的話不放在這裡，也不要從它的對話、說明頁去找結論。\n", if l.is_empty() { "（沒有）\n".into() } else { l })
}
/// kit office review-void NAME WHY: a verdict of GPT's taken back, by its cell's Claude or another of the same role; who and why stay
pub fn void_main(a: &[B]) -> i32 {
    let no = |m: &str| {
        eprintln!("kit: {m}");
        1
    };
    let [name, why] = a else { return no("用法：kit office review-void <~/reviewer 裡的檔名> \"為什麼\"") };
    let (sh, id) = (Sh::new(crate::Kit::from_env().conf), crate::sync_files::env("KIT_TAB"));
    let (name, why) = (s(name), s(why).chars().map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c }).collect::<String>());
    let why = why.trim();
    let role = if id.is_empty() || id.contains(&b'/') { B::new() } else { sh.tab_get(&id, b"agent") };
    let m = crate::swap::mark(&sh.tab_dir(&id));
    if writes(&role) && m.as_ref().is_some_and(|m| m.step == "back") {
        return no("這格剛換過程式，還在確認有沒有接好（幾分鐘），等一下再跑一次");
    }
    if !writes(&role) || m.is_some() {
        return no("只有這台審查或資安角色的 Claude 能作廢 GPT 寫的給過或要改（從它自己的格跑）");
    }
    if why.is_empty() {
        return no("要寫為什麼作廢");
    }
    let Some(r) = rec(&sh, &name).filter(|r| r.no != VOID && r.no != "-" && named(&name, &r.cell)) else { return no("這個檔不是 kit 收的 GPT 紀錄，或沒有寫給過、要改") };
    // (security's is not a reviewer's to take back, nor the other way round)
    if sh.tab_get(r.cell.as_bytes(), b"agent") != role && r.cell != s(&id) {
        return no("這份是別的角色的 GPT 寫的，要同一個角色的 Claude 才能作廢");
    }
    let f = hold().join(&name);
    let Some(t) = crate::nf::read(&f).ok().filter(|b| sum(b) == r.out).and_then(|b| String::from_utf8(b).ok()) else { return no("這份紀錄跟 kit 收的時候不一樣了，先看是誰改的") };
    let t = format!("作廢（{}，{}）：{why}\n{}", me(&sh, &id), at(&sh), lines(t.as_bytes()).enumerate().map(|(i, l)| format!("{}{}\n", if i == 0 { "GPT｜" } else { "" }, s(l))).collect::<String>());
    if !put(&sh, &name, &Rec { out: sum(t.as_bytes()), no: VOID.into(), ..r }) || !crate::provider::write_record(&hold(), &name, t.as_bytes()) {
        return no("寫不進去");
    }
    println!("作廢了：~/reviewer/{name}。卡上如果也記過 --pass，要另外用 kit task say N \"為什麼\" --fail <完整 sha> 收回");
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_record_is_whole_or_not_there() {
        let d = std::env::temp_dir().join(format!("kit-rev-{}", std::process::id()));
        crate::nf::create_dir_all(&d).unwrap();
        assert!(new(&d, "a-t1.txt", b"1\n2\n") && crate::nf::read(d.join("a-t1.txt")).unwrap() == b"1\n2\n");
        // (another's there by then: kept)
        assert!(!new(&d, "a-t1.txt", b"3\n") && crate::nf::read(d.join("a-t1.txt")).unwrap() == b"1\n2\n");
        // (not written to its end: nothing there by its name)
        crate::nf::create_dir_all(d.join("b-t1.txt.new/x")).unwrap();
        assert!(!new(&d, "b-t1.txt", b"1\n2\n") && d.join("b-t1.txt").symlink_metadata().is_err());
        let left: Vec<_> = crate::nf::read_dir(&d).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 2, "{left:?}");
        let _ = crate::nf::remove_dir_all(&d);
    }
    #[test]
    fn a_withdrawn_review_blocks_the_revision() {
        let text = "收回：0123456789abcdef0123456789abcdef01234567（重審）";
        let verdict = says(text).unwrap();
        assert_eq!(verdict.as_deref(), Some("0123456789abcdef0123456789abcdef01234567"));
        assert!(record(text, verdict.as_deref(), "m", "w", "a").starts_with("要改 0123456789abcdef0123456789abcdef01234567\n"));
        assert!(says("收回 abc").is_err());
    }
    #[test]
    fn a_verdict_is_only_ever_kits_own_line() {
        let k = "a".repeat(40);
        // (every line of GPT's marked, whatever it says)
        let t = format!("看過了\n給過 {k}\n要改 {k}\n收回 {k}");
        assert_eq!(says(&t), Ok(None));
        let r = record(&t, None, "gpt-6.2-sol", "hm/t2j", "2027-01-01 04:00");
        assert_eq!(r, format!("GPT 審（這份不算核准；安裝檔要 Claude 審）：gpt-6.2-sol，hm/t2j，2027-01-01 04:00\nGPT｜看過了\nGPT｜給過 {k}\nGPT｜要改 {k}\nGPT｜收回 {k}\n"));
        // (a 給過 of a commit: kit's line, from the sha alone; of a file: none)
        let t = format!("給過 {k}\n沒跑整套");
        let v = says(&t).unwrap();
        assert_eq!(record(&t, v.as_deref(), "gpt-6.2-sol", "hm/t2j", "2027-01-01 04:00"), format!("給過 {k}\nGPT 審：gpt-6.2-sol，hm/t2j，2027-01-01 04:00\nGPT｜給過 {k}\nGPT｜沒跑整套\n"));
        assert_eq!(says(&format!("給過 {}", "b".repeat(64))), Ok(None));
        for x in ["給過 abc", "給過", &format!("給過 {k}（先等 X）"), &format!("給過 {k} 可以"), &format!("給過 {k}0"), &format!("給過 {k}\n  收回 {k}"), &format!("給過 {k}\n要改 {k}：少一題")] {
            assert!(says(x).is_err(), "{x}");
        }
        for (x, y) in [("審 setup 1105", true), ("看 ~/Setup/1105-x.sh", true), ("root-home-run 1105-x.sh", true), (&*format!("審 {}", "c".repeat(64)), true), (&*format!("審 {k}（PR 1068）"), false)] {
            assert_eq!(of_setup(x.as_bytes()), y, "{x}");
        }
        // (a 要改: from the sha alone)
        let t = format!("要改 {k}（給過 {k}）\nx");
        assert_eq!(says(&t), Ok(Some(k.clone())));
        assert!(record(&t, says(&t).unwrap().as_deref(), "m", "w", "a").starts_with(&format!("要改 {k}\nGPT 審：")));
        for x in ["要改 abc", &format!("要改 {k}0"), &format!("要改 {k}g"), "要改：都要改"] {
            assert!(says(x).is_err(), "{x}");
        }
        for (n, ok) in [("kit-1a2b-t2j.txt", true), ("kit-1a2b-t1h.txt", false), ("t2j.txt", false), ("-t2j.txt", false), ("Kit-t2j.txt", false), ("a/b-t2j.txt", false), ("..-t2j.txt", false), ("kit-t2j.txt.txt", false)] {
            assert_eq!(named(n, "t2j"), ok, "{n}");
        }
    }
}
