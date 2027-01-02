//! kit recommend add|list|take|drop (#615): tools an agent (tool-scout) found for a role, kept in recommend.tsv on the cards'
//! machine; the Agents panel lists them and takes one in or drops it. Taking one in is an action on its card (kit collect, then
//! security looks): nothing is collected or added here.

use crate::sh::*;
use crate::task_w::stop;
use crate::Kit;

macro_rules! bb {
    ($($x:expr),* $(,)?) => {{ let mut v: Vec<u8> = Vec::new(); $( v.extend_from_slice(AsRef::<[u8]>::as_ref(&$x)); )* v }};
}
use crate::collect::env;

const USE: &str = "用法：kit recommend add <https 網址> --saves \"幫它省什麼\" [--role <角色>] [--license <授權>] [--updated <最近更新>] [--task N] | kit recommend list [--json] [--role <角色>] [--all] | kit recommend take|drop <號碼>";
/// id, status (new, take, drop), role, url, saves, license, updated, task, by, time
const COLS: usize = 10;

/// one line of words: control characters (C0, DEL, C1) and direction marks as a space, at most MAX characters (t10v)
fn clean(x: &[u8]) -> B {
    const MAX: usize = 500;
    let s = String::from_utf8_lossy(x);
    s.chars().map(|c| if c.is_control() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}') { ' ' } else { c }).take(MAX).collect::<String>().into_bytes()
}

fn read(f: &std::path::Path) -> Vec<Vec<B>> {
    let d = crate::nf::read(f).unwrap_or_default();
    lines(&d).map(|l| l.split(|&c| c == b'\t').map(|x| x.to_vec()).collect::<Vec<B>>()).filter(|r| r.len() == COLS && !r[0].is_empty() && r[0].iter().all(u8::is_ascii_digit)).collect()
}

fn write(f: &std::path::Path, rows: &[Vec<B>]) -> bool {
    let mut o = B::new();
    for r in rows {
        o.extend_from_slice(&r.join(&b'\t'));
        o.push(b'\n');
    }
    let t = f.with_extension(format!("tsv.{}", std::process::id()));
    crate::nf::write(&t, &o).is_ok() && crate::nf::rename(&t, f).is_ok()
}

pub fn main(args: &[B]) -> i32 {
    let json = args.iter().any(|a| a == b"--json");
    let kit = Kit::from_env();
    let sh = Sh::new(kit.conf.clone());
    // shortcut: kept only where the cards are (tool-scout and the panel run there); a cell on another machine is told where
    if !sh.office_get("tasks").is_empty() && env("KIT_TASKS_HERE").is_empty() {
        return stop(json, "far", &bb!("推薦清單在任務卡那台（", sh.office_get("tasks"), "）：到那台的格跑"));
    }
    let f = kit.conf.join("recommend.tsv");
    let opt = |k: &[u8]| args.windows(2).find(|w| w[0] == k).map(|w| clean(&w[1])).unwrap_or_default();
    let (role, saves, lic, upd, task) = (opt(b"--role"), opt(b"--saves"), opt(b"--license"), opt(b"--updated"), opt(b"--task"));
    let name_ok = |x: &[u8]| x.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    if !name_ok(&role) || !task.iter().all(u8::is_ascii_digit) {
        return stop(json, "usage", USE.as_bytes());
    }
    let mut rows = read(&f);
    match args.first().map(|a| a.as_slice()) {
        Some(b"add") => {
            let url = args.get(1).map(|u| clean(u)).unwrap_or_default();
            if !url.starts_with(b"https://") || url.len() > 300 || !url.iter().all(|&c| c.is_ascii_graphic()) || saves.is_empty() {
                return stop(json, "usage", USE.as_bytes());
            }
            // shortcut: no lock, two adds at the same moment can lose one; a cap on the list, as a page could make tool-scout flood it
            if rows.len() >= 200 && !rows.iter().any(|r| r[3] == url && r[2] == role) {
                return stop(json, "full", "推薦清單滿了（200 筆）：先在 Agents 面板把不要的 drop 掉".as_bytes());
            }
            let by = { let t = env("KIT_TAB"); if t.is_empty() { env("HC_TERMINAL_ID") } else { t } };
            let now = sh.now().to_string().into_bytes();
            let row = |id: B, st: B| vec![id, st, role.clone(), url.clone(), saves.clone(), lic.clone(), upd.clone(), task.clone(), clean(&by), now.clone()];
            // the same tool for the same role again: the newer words, its status kept
            let id = match rows.iter_mut().find(|r| r[3] == url && r[2] == role) {
                Some(r) => {
                    let (id, st) = (r[0].clone(), r[1].clone());
                    *r = row(id.clone(), st);
                    id
                }
                None => {
                    let id = (rows.iter().filter_map(|r| std::str::from_utf8(&r[0]).ok()?.parse::<u64>().ok()).max().unwrap_or(0) + 1).to_string().into_bytes();
                    rows.push(row(id.clone(), b"new".to_vec()));
                    id
                }
            };
            if !write(&f, &rows) {
                return stop(json, "no-write", &bb!("寫不進 ", pb(&f)));
            }
            put(false, &if json { bb!("{\"id\": ", id, "}\n") } else { bb!("kit：記下推薦 #", id, "（Agents 面板看得到）\n") });
            0
        }
        Some(b"list") => {
            let all = args.iter().any(|a| a == b"--all");
            let pick: Vec<&Vec<B>> = rows.iter().filter(|r| (all || r[1] == b"new") && (role.is_empty() || r[2] == role || r[2].is_empty())).collect();
            if json {
                let k = ["id", "status", "role", "url", "saves", "license", "updated", "task", "by", "time"];
                let items: Vec<B> = pick.iter().map(|r| {
                    let f: Vec<B> = k.iter().zip(r.iter()).map(|(k, v)| if *k == "id" { bb!("\"id\": ", v) } else { bb!(json_s(k.as_bytes()), ": ", json_s(v)) }).collect();
                    bb!("{", f.join(&b", "[..]), "}")
                }).collect();
                put(false, &bb!("{\"recommend\": [", items.join(&b", "[..]), "]}\n"));
            } else if pick.is_empty() {
                put(false, "kit：沒有推薦的工具\n".as_bytes());
            } else {
                for r in pick {
                    put(false, &bb!("#", r[0], " [", r[1], "] ", if r[2].is_empty() { &b"(all)"[..] } else { &r[2] }, " ", r[3], "：", r[4], "\n"));
                }
            }
            0
        }
        Some(w @ (b"take" | b"drop")) => {
            let Some(r) = rows.iter_mut().find(|r| args.get(1).is_some_and(|n| *n == r[0])) else {
                return stop(json, "not_found", &bb!("沒有推薦 #", args.get(1).map(|x| clean(x)).unwrap_or_default()));
            };
            r[1] = w.to_vec();
            let r = r.clone();
            if !write(&f, &rows) {
                return stop(json, "no-write", &bb!("寫不進 ", pb(&f)));
            }
            // taking one in: an action on the card that found it, for kit's architect (kit collect, security looks, kit agent add)
            if w == b"take" && !r[7].is_empty() {
                let to = if r[2].is_empty() { "整個帳號".as_bytes().to_vec() } else { r[2].clone() };
                let what = bb!("收推薦 #", r[0], " ", r[3], " 給 ", to, "：kit collect 收進來、reviewer 看過，再 kit agent ", if r[2].is_empty() { "<角色>".as_bytes() } else { &r[2] }, " add …");
                let t = String::from_utf8_lossy(&r[7]).into_owned();
                let w = String::from_utf8_lossy(&what).into_owned();
                let ok = std::process::Command::new(std::env::current_exe().unwrap_or_else(|_| "kit".into())).args(["task", "act", &t, &w, "--agent", "herdr-kit-architecture"]).stdout(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
                if !ok {
                    put(true, &bb!("kit：推薦 #", r[0], " 記成要收，但在卡 #", r[7], " 開行動沒成功：請在那張卡手動開一項\n"));
                }
            }
            put(false, &if json { bb!("{\"id\": ", r[0], ", \"status\": ", json_s(w), "}\n") } else { bb!("kit：推薦 #", r[0], if w == b"take" { " 要收進來".as_bytes() } else { " 不要了".as_bytes() }, "\n") });
            0
        }
        _ => stop(json, "usage", USE.as_bytes()),
    }
}
