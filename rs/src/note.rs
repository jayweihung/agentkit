//! kit note in Rust (#291): each agent writes its one-line progress every step; the Kit panel reads it (--pid N --json).
//! The same bytes and files as unix/kit's cmd_note, note_page (the tab's agent-page status.json) and the card's note line.

use crate::card::{Card, Ctx, Here};
use crate::hooks::{chomp, env, guess_tool, kit_pid};
use crate::llm::{does, Llm};
use crate::sh::*;
use crate::Kit;
use std::path::{Path, PathBuf};

const US: u8 = 0x1f;
const NOTE_MAX: usize = 1000;
const NOTE_KEEP: usize = 500;

fn tab_ok(t: &[u8]) -> bool {
    !t.is_empty() && t[0] != b'.' && t[0] != b'-' && t.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
fn tab_null(x: &[u8]) -> B {
    if x.is_empty() {
        b"null".to_vec()
    } else {
        json_s(x)
    }
}
fn json_uint(n: &[u8]) -> B {
    if !digits(n) {
        return b"null".to_vec();
    }
    let t: B = n.iter().skip_while(|&&c| c == b'0').copied().collect();
    if t.is_empty() {
        b"0".to_vec()
    } else {
        t
    }
}
/// IFS=TAB read -r A B ...: tabs at the ends off, a run of them one break, the last takes the rest (N fields)
fn read_tabs(l: &[u8], n: usize) -> Vec<B> {
    let mut s = l;
    while s.first() == Some(&b'\t') {
        s = &s[1..];
    }
    let mut f = Vec::new();
    for k in 0..n {
        if k == n - 1 {
            let mut e = s.len();
            while e > 0 && s[e - 1] == b'\t' {
                e -= 1;
            }
            f.push(s[..e].to_vec());
            break;
        }
        let i = s.iter().position(|&c| c == b'\t').unwrap_or(s.len());
        f.push(s[..i].to_vec());
        s = &s[i..];
        while s.first() == Some(&b'\t') {
            s = &s[1..];
        }
    }
    f
}
/// note_ago EPOCH
fn ago(now: i64, at: &[u8]) -> String {
    let d = now - s(at).parse::<i64>().unwrap_or(0);
    if d < 60 {
        "剛剛".into()
    } else if d < 3600 {
        format!("{} 分鐘前", d / 60)
    } else if d < 86400 {
        format!("{} 小時前", d / 3600)
    } else {
        format!("{} 天前", d / 86400)
    }
}
/// pid_alive: every process ps lists (another user's too)
fn live_pids() -> Vec<B> {
    #[cfg(windows)]
    return crate::os::procs().into_iter().map(|x| x.0.to_string().into_bytes()).collect(); // (no ps there: kit.ps1's Proc-Alive, every account's)
    #[cfg(unix)]
    cmd_out("ps", &["-A", "-o", "pid="]).unwrap_or_default().split(|&c| c == b'\n').map(|l| crate::awk::words(l).concat()).filter(|x| !x.is_empty()).collect()
}
fn num_key(p: &[u8]) -> B {
    let t: B = p.iter().skip_while(|&&c| c == b'0').copied().collect();
    if t.is_empty() {
        b"0".to_vec()
    } else {
        t
    }
}

/// a note file's fields: tool, tab, agent, dir, at, text (note_read: none, or the pid reused)
fn note_read(nd: &Path, key: &[u8]) -> Option<[B; 6]> {
    let f = nd.join(s(key));
    if !f.is_file() {
        return None;
    }
    let d = crate::nf::read(&f).ok()?;
    let ls: Vec<&[u8]> = lines(&d).collect();
    if digits(key) {
        let st = proc_start(key);
        if !st.is_empty() && !same_start(ls.first().copied().unwrap_or(b""), &st) {
            return None;
        }
    }
    let l2: Vec<&[u8]> = ls.get(1).copied().unwrap_or(b"").split(|&c| c == b'\t').collect();
    let g = |i: usize| if l2.len() > 1 { l2.get(i).copied().unwrap_or(b"").to_vec() } else { B::new() };
    let text = chomp(ls.iter().skip(4).map(|l| cat(&[l, b"\n"])).collect::<Vec<B>>().concat());
    if text.is_empty() {
        return None;
    }
    Some([l2[0].to_vec(), g(1), g(2), ls.get(2).copied().unwrap_or(b"").to_vec(), ls.get(3).copied().unwrap_or(b"").to_vec(), text])
}

/// note_find PID : that process's note, else (Windows) that of the agent under it, else (a Codex in its sandbox) its
/// thread's; with its session (empty: none)
fn note_find(nd: &Path, pid: &[u8]) -> Option<([B; 6], B)> {
    if let Some(v) = note_read(nd, pid) {
        return Some((v, B::new()));
    }
    // (#822: Herdr's header asks for the pane's process, there the cmd.exe of kit.cmd, two above the claude that wrote it)
    #[cfg(windows)]
    if let Some(v) = digits(pid).then(|| crate::hooks::under_3(pid, |k| note_read(nd, k.to_string().as_bytes()))).flatten() {
        return Some((v, B::new()));
    }
    let t = codex_thread_of(pid)?;
    note_read(nd, &cat(&[b"codex-", &t])).map(|v| (v, t))
}
/// codex_thread_of PID : the thread id of the Codex in PID (the rollout it has open, else its folder's newest)
fn codex_thread_of(pid: &[u8]) -> Option<B> {
    if !digits(pid) || !does(&guess_tool(pid), Llm::notes_by_thread) {
        return None;
    }
    let f = crate::hooks::codex_rollout(&proc_cwd(pid), pid)?;
    let n = f.file_name()?.as_encoded_bytes().strip_suffix(b".jsonl")?.to_vec();
    let t = n[n.len().saturating_sub(36)..].to_vec();
    (!t.is_empty() && t.iter().all(|&c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c) || c == b'-')).then_some(t)
}
struct N {
    kit: Kit,
    sh: Sh,
    nd: PathBuf,
    now: i64,
    htab: B,
    hagent: B,
}

impl N {
    /// here_tab [PID]
    fn here_tab(&mut self, pid: Option<&[u8]>) {
        let mut a = B::new();
        let mut t = match pid {
            Some(p) => {
                let e = proc_env(p);
                let get = |k: &[u8]| e.split(|&c| c == b'\n').find_map(|l| l.strip_prefix(k).map(|v| v.to_vec())).unwrap_or_default();
                let t = get(b"KIT_TAB=");
                if t.is_empty() {
                    get(b"HC_TERMINAL_ID=")
                } else {
                    t
                }
            }
            None => {
                let mut t = env("KIT_TAB");
                if t.is_empty() {
                    t = env("HC_TERMINAL_ID");
                }
                if t.is_empty() {
                    t = tab_of_parents();
                }
                if far_tab(&t) {
                    let k = env("KIT_AGENT");
                    self.htab = t;
                    self.hagent = if valid_name(&k) { k } else { B::new() };
                    return;
                }
                t
            }
        };
        if tab_ok(&t) {
            a = self.sh.tab_get(&t, b"agent");
        } else {
            t.clear();
        }
        self.htab = t;
        self.hagent = a;
    }

    /// note_json PID [SESSION [TASK]] (PID empty: null)
    fn json(&self, pid: &[u8], sess: Option<&[u8]>, tk: Option<&[u8]>) -> B {
        let got = match sess {
            Some(x) => note_read(&self.nd, &cat(&[b"codex-", x])).map(|v| (v, x.to_vec())),
            None => note_find(&self.nd, pid),
        };
        let pid: &[u8] = if pid.is_empty() { b"null" } else { pid };
        match got {
            Some((v, ss)) => {
                let t = match tk {
                    Some(t) => t.to_vec(),
                    None if v[1].is_empty() => B::new(),
                    None => self.sh.tab_get(&v[1], b"task"),
                };
                let at: &[u8] = if v[4].is_empty() { b"null" } else { &v[4] };
                let ss = if ss.is_empty() { b"null".to_vec() } else { json_s(&ss) };
                cat(&[b"{\"pid\": ", pid, b", \"session\": ", &ss, b", \"tool\": ", &json_s(&v[0]), b", \"dir\": ", &json_s(&v[3]), b", \"at\": ", at, b", \"text\": ", &json_s(&v[5]), b", \"tab\": ", &tab_null(&v[1]), b", \"agent\": ", &tab_null(&v[2]), b", \"task\": ", &json_uint(&t), b"}"])
            }
            None => cat(&[b"{\"pid\": ", pid, b", \"session\": null, \"tool\": null, \"dir\": null, \"at\": null, \"text\": null, \"tab\": null, \"agent\": null, \"task\": null}"]),
        }
    }

    /// note_page FORCE TEXT DIR : this tab's agent-page status.json; its path, else none
    fn page(&self, force: bool, text: &[u8], dir: &[u8], ptab: &[u8]) -> Option<PathBuf> {
        let b = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/herdr-app/mods/agent-page");
        if self.htab.is_empty() || far_tab(&self.htab) || !b.is_dir() {
            return None;
        }
        // the folder is Herdr's terminal id, as agent-page and the reply hook look for it (a `kit open --tab <name>` cell's KIT_TAB is not)
        let hid = env("HC_TERMINAL_ID");
        let d = b.join(if b.join("main.js").is_file() { ".pages" } else { "pages" }).join(s(if tab_ok(&hid) { &hid } else { &self.htab }));
        let np = d.join("status.json");
        if !force && np.is_file() && index_of(&crate::nf::read(&np).unwrap_or_default(), b"\"by\": \"kit\"").is_none() {
            return None;
        }
        // waiting: what this tab asked you, newest first
        let fp = env("KIT_TASKS_HERE").is_empty() && !self.sh.office_get("tasks").is_empty();
        let mut w = if fp { crate::task_w::far::far_waiting(&self.sh, &cat(&[&self.sh.office_get("machine"), b"/", &self.htab])) } else { B::new() };
        for p in crate::pending::read_all(&self.kit.pend_dir()).into_iter().filter(|_| !fp) {
            if p.tab != self.htab {
                continue;
            }
            let x = cat(&[b"{\"text\": ", &json_s(&p.what), b", \"cmd\": ", &json_s(&cat(&[b"kit pending answer ", &p.id, " …".as_bytes()])), b"}"]);
            w = if w.is_empty() { x } else { cat(&[&x, b", ", &w]) };
        }
        // the card actions it has (kit task page: the tab this runs in)
        let (mut dg, mut td, mut pj) = (B::new(), B::new(), B::new());
        let mut dn: Vec<(f64, B)> = Vec::new();
        for l in if fp { crate::task_w::far::far_page(&self.sh) } else { self.page_lines(ptab) } {
            let f: Vec<&[u8]> = l.splitn(7, |&c| c == US).collect();
            let g = |i: usize| f.get(i).copied().unwrap_or(b"");
            let (id, k, st, x, ch, t, wk) = (g(0), g(1), g(2), g(3), g(4), g(5), g(6));
            if id.is_empty() {
                continue;
            }
            let x = cat(&[b"#", id, " 行動 ".as_bytes(), k, "：".as_bytes(), x]);
            let ch: B = if ch.is_empty() { B::new() } else { cat(&[b"#", ch]) };
            let proj = if ch.is_empty() { cat(&["任務 #".as_bytes(), id]) } else { ch.clone() };
            match st {
                b"done" => {
                    let day = if t.is_empty() { String::new() } else { date_at(n(t), "+%F").unwrap_or_default() };
                    dn.push((crate::awk::num(t), cat(&[t, &[US], b"{\"text\": ", &json_s(&x), b", \"project\": ", &json_s(&proj), b", \"date\": ", &json_s(day.as_bytes()), b"}"])));
                }
                b"todo" => {
                    if !td.is_empty() {
                        td.extend_from_slice(b", ");
                    }
                    td.extend_from_slice(&cat(&[b"{\"text\": ", &json_s(&x), b", \"project\": ", &json_s(&proj), b"}"]));
                }
                _ => {
                    let x = if wk.is_empty() { x } else { cat(&[&x, "（等 ".as_bytes(), wk, "）".as_bytes()]) };
                    if !dg.is_empty() {
                        dg.extend_from_slice(b", ");
                    }
                    dg.extend_from_slice(&cat(&[b"{\"text\": ", &json_s(&x), b", \"project\": ", &json_s(&proj), b"}"]));
                }
            }
            if st != b"done" && pj.is_empty() {
                pj = proj;
            }
        }
        if !text.is_empty() {
            let first = &text[..text.iter().position(|&c| c == b'\n').unwrap_or(text.len())];
            let p = if pj.is_empty() { dir[dir.iter().rposition(|&c| c == b'/').map_or(0, |i| i + 1)..].to_vec() } else { pj };
            let x = cat(&[b"{\"text\": ", &json_s(first), b", \"project\": ", &json_s(&p), b"}"]);
            dg = if dg.is_empty() { x } else { cat(&[&x, b", ", &dg]) };
        }
        // done: newest 20 (sort -t US -k1,1nr: the same time, the whole line backwards)
        dn.reverse(); // (they were put first one by one: the page's order backwards)
        dn.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then_with(|| b.1.cmp(&a.1)));
        let dn: Vec<B> = dn.into_iter().take(20).map(|(_, l)| l[l.iter().position(|&c| c == US).unwrap() + 1..].to_vec()).collect();
        let dn = dn.join(&b", "[..]);
        let mut ti = text.split(|&c| c == b'\n').nth(1).unwrap_or(b"").to_vec();
        if ti.is_empty() {
            ti = if self.hagent.is_empty() { self.htab.clone() } else { self.hagent.clone() };
        }
        crate::nf::create_dir_all(&d).ok()?;
        let mut up = date(&["+%Y-%m-%dT%H:%M:%S%z"]).unwrap_or_default();
        if up.len() >= 2 {
            up.insert(up.len() - 2, ':');
        }
        let o = cat(&[b"{\"title\": ", &json_s(&ti), b", \"updated\": ", &json_s(up.as_bytes()), b", \"by\": \"kit\", \"waiting\": [", &w, b"], \"doing\": [", &dg, b"], \"todo\": [", &td, b"], \"done\": [", &dn, b"]}\n"]);
        let tmp = d.join("status.json.tmp");
        (crate::nf::write(&tmp, &o).is_ok() && crate::nf::rename(&tmp, &np).is_ok()).then_some(np)
    }

    /// kit task page's lines (the tab this runs in: KIT_TAB, HC_TERMINAL_ID, a parent's)
    fn page_lines(&self, ptab: &[u8]) -> Vec<B> {
        let t = ptab.to_vec();
        let (t, a) = if far_tab(&t) {
            let k = env("KIT_AGENT");
            (t, if valid_name(&k) { k } else { B::new() })
        } else if tab_ok(&t) {
            let a = self.sh.tab_get(&t, b"agent");
            (t, a)
        } else {
            return Vec::new();
        };
        let hhave = if far_tab(&t) { env("KIT_TAB_TASK") } else { self.sh.tab_get(&t, b"task") };
        let h = Here { htab: t, hagent: a, hhave, ..Default::default() };
        let c = Ctx::new(self.kit.now);
        let mut o = Vec::new();
        for (n, d) in self.kit.task_files() {
            o.extend(Card::from_bytes(&n, &d).page(&c, &h));
        }
        o
    }
}
fn n(b: &[u8]) -> i64 {
    crate::awk::num(b) as i64
}

/// ( ... ) </dev/null >/dev/null 2>&1 & : true in the background copy (its own output nowhere: who reads this kit's does not
/// wait for it), false here; Windows: none, false
fn bg() -> bool {
    #[cfg(unix)]
    {
        extern "C" {
            fn fork() -> i32;
            fn dup2(a: i32, b: i32) -> i32;
        }
        use std::os::fd::AsRawFd;
        let Ok(nul) = crate::nf::OpenOptions::new().read(true).write(true).open("/dev/null") else { return false };
        // (a single thread here: fork is safe; put flushed what this kit said)
        if unsafe { fork() } == 0 {
            for fd in 0..3 {
                unsafe { dup2(nul.as_raw_fd(), fd) };
            }
            return true;
        }
    }
    false
}

const NUSE: &str = "用法：kit note [\"做了什麼；下一步\"] [--task 編號] [--page] [--tab 格子] | kit note --page [--json] | kit note --page-head | kit note --clear | kit note --pid <pid> [--json] | kit note --history [--dir 資料夾 | --agent 名字 | --tab 格子] [--json]";
/// die_c CODE MSG : kit: MSG on stderr, and (JSON: json_mode on, after the words were read) the error as JSON on stdout; 1
fn die(json: bool, code: &str, m: &[u8]) -> i32 {
    put(true, &cat(&[b"kit: ", m, b"\n"]));
    if json {
        put(false, &cat(&[b"{\"error\": {\"code\": ", &json_s(code.as_bytes()), b", \"message\": ", &json_s(m), b"}}\n"]));
    }
    1
}

/// (#743) what a cell's page (agent-page) puts after its <style>: Herdr's theme and fonts from the URL's #, pictures zoom on a
/// click. Printed by kit note --page-head, not written out in the progress-note rule every cell loads each time (2 KB)
const PAGE_HEAD: &str = r#"<script>(function(){var own;function a(){var p=new URLSearchParams(location.hash.slice(1)),r=document.documentElement,m=p.get("mode");if(m!=="light"&&m!=="dark")return;if(own===undefined)own=!!getComputedStyle(r).getPropertyValue("--bg").trim();r.dataset.theme=m;r.style.colorScheme=m;["bg","panel","fg","muted","line","accent"].forEach(function(k){var v=p.get(k);if(/^#[0-9a-f]{3,8}$/i.test(v||""))r.style.setProperty("--"+k,v)});var c=function(k){return(p.get(k)||"").replace(/[^\p{L}\p{N} ._-]/gu,"")},f=c("font"),o=c("mono"),s=document.getElementById("herdr-font")||document.head.appendChild(Object.assign(document.createElement("style"),{id:"herdr-font"}));s.textContent=(own?"":"html,body{background:var(--bg)!important;color:var(--fg)!important}a{color:var(--accent)}")+(f?'body{font-family:"'+f+'",system-ui,sans-serif!important}':"")+(o?'code,pre,kbd,samp{font-family:"'+o+'",ui-monospace,monospace!important}':"")}a();addEventListener("hashchange",a)})();(function(){var c=document.createElement("style");c.textContent="img{cursor:zoom-in}.img-zoom{position:fixed;inset:0;z-index:999;background:rgba(0,0,0,.88);display:flex;align-items:center;justify-content:center;overflow:auto;cursor:zoom-out}.img-zoom img{width:auto!important;height:auto!important;margin:0!important;max-width:96vw!important;max-height:96vh!important;object-fit:contain}.img-zoom.full{display:block}.img-zoom.full img{max-width:none!important;max-height:none!important}";document.head.appendChild(c);addEventListener("click",function(e){var t=e.target,z=document.querySelector(".img-zoom");if(z){if(t.tagName==="IMG"&&!z.classList.contains("full")&&(t.naturalWidth>innerWidth||t.naturalHeight>innerHeight))z.classList.add("full");else z.remove();return}if(t.tagName==="IMG"&&!t.closest("a")){z=document.createElement("div");z.className="img-zoom";var i=new Image();i.src=t.src;i.alt=t.alt;z.appendChild(i);document.body.appendChild(z)}});addEventListener("keydown",function(e){var z=document.querySelector(".img-zoom");if(e.key==="Escape"&&z)z.remove()})})();</script>
"#;

/// kit note ARGS (the words after note): its exit code
pub fn main(args: &[B]) -> i32 {
    if args.len() == 1 && args[0] == b"--page-head" {
        put(false, PAGE_HEAD.as_bytes());
        return 0;
    }
    let (mut ag, mut pid, mut dir, mut tk, mut text) = (None::<B>, B::new(), B::new(), None::<B>, B::new());
    let (mut json, mut clear, mut hist, mut pg, mut ntab) = (false, false, false, false, None::<B>);
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_slice();
        match a {
            b"--pid" | b"--dir" | b"--agent" | b"--task" | b"--tab" if i + 1 < args.len() => {
                let v = args[i + 1].clone();
                match a {
                    b"--pid" => pid = v,
                    b"--dir" => dir = v,
                    b"--task" => tk = Some(v),
                    b"--agent" => ag = Some(v),
                    _ => {
                        if v.is_empty() || v[0] == b'.' || v[0] == b'-' || !v.iter().all(|&c| c.is_ascii_alphanumeric() || b"._/-".contains(&c)) {
                            return die(false, "usage", &cat(&["--tab 只能是格子（t2、home/t2）：".as_bytes(), &v]));
                        }
                        ntab = Some(v);
                    }
                }
                i += 2;
                continue;
            }
            b"--json" => json = true,
            b"--clear" => clear = true,
            b"--history" => hist = true,
            b"--page" => pg = true,
            b"--" => {
                for x in &args[i + 1..] {
                    if !text.is_empty() {
                        text.push(b' ');
                    }
                    text.extend_from_slice(x);
                }
                break;
            }
            _ if a.starts_with(b"-") => return die(false, "usage", NUSE.as_bytes()),
            _ => {
                if !text.is_empty() {
                    text.push(b' ');
                }
                text.extend_from_slice(a);
            }
        }
        i += 1;
    }
    if !pid.is_empty() && !digits(&pid) {
        return die(json, "usage", NUSE.as_bytes());
    }
    let ag = ag.unwrap_or_default();
    if !ag.is_empty() && !(hist && dir.is_empty()) {
        return die(json, "usage", NUSE.as_bytes());
    }
    let kit = Kit::from_env();
    let sh = Sh::new(kit.conf.clone());
    let far = env("KIT_TASKS_HERE").is_empty() && !sh.office_get("tasks").is_empty();
    if let Some(t) = &tk {
        // --task: only when writing; a card that is there (task_n; the cards on another machine: digits, its own checks there)
        if text.is_empty() || hist || clear {
            return die(json, "usage", NUSE.as_bytes());
        }
        if !digits(t) {
            return die(json, "usage", &cat(&["任務編號只能是數字：".as_bytes(), t]));
        }
        if far {
            // (the cards' machine checks it)
        } else if t.len() > 9 {
            return die(json, "not_found", &cat(&["沒有任務 #".as_bytes(), t, "（打 kit task list 看有哪些）".as_bytes()]));
        } else {
            let k = num_key(t);
            if std::fs::metadata(kit.task_dir().join(format!("{}.tsv", s(&k)))).map_or(true, |m| m.len() == 0) {
                return die(json, "not_found", &cat(&["沒有任務 #".as_bytes(), &k, "（打 kit task list 看有哪些）".as_bytes()]));
            }
        }
    }
    if pg && (hist || clear || !ag.is_empty() || !dir.is_empty()) {
        return die(json, "usage", NUSE.as_bytes());
    }
    if let Some(t) = &ntab {
        std::env::set_var("KIT_TAB", s(t)); // (--tab: this tab, whatever the process says; kit task page reads it too)
    }
    let nd = kit.conf.join("notes");
    let now = Sh::new(kit.conf.clone()).now();
    let mut st = N { kit, sh, nd, now, htab: B::new(), hagent: B::new() };
    let mut tool = B::new();
    let mut found = false; // (the agent above: here_tab of this one, else of the pid's start environment)
    let mut sess: Option<B> = None; // (a Codex in its sandbox: no ps there, its thread instead)
    if pid.is_empty() && dir.is_empty() && ag.is_empty() {
        // (--page --tab with a thread named: page_late's (swap.rs), whatever the patrol itself was run under)
        let named = pg && ntab.is_some() && text.is_empty() && !env("CODEX_THREAD_ID").is_empty();
        match agent_pid(kit_pid()).filter(|_| !named) {
            Some((p, t)) => {
                pid = p.to_string().into_bytes();
                tool = t.as_bytes().to_vec();
                found = true;
            }
            None if !env("CODEX_THREAD_ID").is_empty() => {
                let sess_id = env("CODEX_THREAD_ID");
                if !sess_id.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-') {
                    return die(json, "no-agent", &cat(&["CODEX_THREAD_ID 不對：".as_bytes(), &sess_id]));
                }
                sess = Some(sess_id);
                tool = b"codex".to_vec();
            }
            None if !hist => return die(json, "no-agent", "找不到上面的 agent（claude、codex、omp）：kit note 要在 agent 自己的 shell 裡跑，或用 --pid 指定".as_bytes()),
            None => {}
        }
    }
    if hist {
        let mut d = dir.clone();
        if ag.is_empty() {
            if d.is_empty() && !pid.is_empty() {
                d = proc_cwd(&pid);
            }
            if d.is_empty() {
                d = pwd();
            }
        }
        let h = crate::nf::read(st.nd.join("history.tsv")).unwrap_or_default();
        let mut ls: Vec<&[u8]> = lines(&h)
            .filter(|l| {
                let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
                let g = |i: usize| f.get(i).copied().unwrap_or(b"");
                if let Some(t) = &ntab {
                    g(5) == t.as_slice() // (--tab: what that cell wrote, in any folder)
                } else if ag.is_empty() {
                    g(3) == d.as_slice()
                } else {
                    g(6) == ag.as_slice()
                }
            })
            .collect();
        let k = ls.len().saturating_sub(20);
        ls.drain(..k);
        ls.reverse();
        let mut o = B::new();
        if json {
            o = if ag.is_empty() { cat(&[b"{\"dir\": ", &json_s(&d), b", \"notes\": ["]) } else { cat(&[b"{\"agent\": ", &json_s(&ag), b", \"notes\": ["]) };
            for (j, l) in ls.iter().enumerate() {
                let f = read_tabs(l, 7);
                if j > 0 {
                    o.extend_from_slice(b", ");
                }
                let a = match f[1].strip_prefix(b"codex-") {
                    Some(x) => cat(&[b"null, \"session\": ", &json_s(x)]),
                    None => cat(&[&f[1], b", \"session\": null"]),
                };
                let x = chomp(f[4].iter().map(|&c| if c == US { b'\n' } else { c }).collect());
                o.extend_from_slice(&cat(&[b"{\"pid\": ", &a, b", \"tool\": ", &json_s(&f[2]), b", \"dir\": ", &json_s(&f[3]), b", \"at\": ", &f[0], b", \"text\": ", &json_s(&x), b", \"tab\": ", &tab_null(&f[5]), b", \"agent\": ", &tab_null(&f[6]), b"}"]));
            }
            o.extend_from_slice(b"]}\n");
        } else if ls.is_empty() {
            o = cat(&["（".as_bytes(), if ag.is_empty() { &d } else { &ag }, " 還沒有人寫過進度）\n".as_bytes()]);
        } else {
            for l in &ls {
                let f = read_tabs(l, 7);
                let p = f[1].strip_prefix(b"codex-").unwrap_or(&f[1]);
                let tb = if f[5].is_empty() { B::new() } else { cat(&["，格子 ".as_bytes(), &f[5]]) };
                let rl = if f[6].is_empty() { B::new() } else { cat(&["，".as_bytes(), &f[6]]) };
                o.extend_from_slice(&cat(&[ago(st.now, &f[0]).as_bytes(), "（".as_bytes(), &f[2], b" ", p, &tb, &rl, "）\n".as_bytes()]));
                let x: B = f[4].iter().map(|&c| if c == US { b'\n' } else { c }).collect();
                for t in lines(&cat(&[&x, b"\n"])) {
                    o.extend_from_slice(&cat(&[b"  ", t, b"\n"]));
                }
            }
        }
        put(false, &o);
        return 0;
    }
    if pid.is_empty() && sess.is_none() {
        return die(json, "usage", NUSE.as_bytes()); // (--dir goes with --history)
    }
    let key = match &sess {
        Some(x) => cat(&[b"codex-", x]),
        None => pid.clone(),
    };
    let up = found || sess.is_some(); // (here_tab of this one, else of the pid's start environment)
    let say = |b: &[u8]| put(json, &cat(&[b, b"\n"])); // (--json: the words on stderr)
    if clear {
        let _ = crate::nf::remove_file(st.nd.join(s(&key)));
        say("進度清掉了".as_bytes());
        return 0;
    }
    let ptab = || -> B {
        let mut t = env("KIT_TAB");
        if t.is_empty() {
            t = env("HC_TERMINAL_ID");
        }
        if t.is_empty() {
            t = tab_of_parents();
        }
        t
    };
    if text.is_empty() && pg {
        let got = match &sess {
            Some(_) => note_read(&st.nd, &key),
            None => note_find(&st.nd, &pid).map(|x| x.0),
        };
        st.here_tab(if up { None } else { Some(&pid) });
        let (t, d) = got.map_or((B::new(), pwd()), |v| (v[5].clone(), if v[3].is_empty() { pwd() } else { v[3].clone() }));
        match st.page(true, &t, &d, &ptab()) {
            Some(np) => {
                if json {
                    put(false, &cat(&[b"{\"file\": ", &json_s(&pb(&np)), b"}\n"]));
                } else {
                    say(&cat(&["說明頁進度寫好了：".as_bytes(), &pb(&np)]));
                }
                0
            }
            None => die(json, "no-page", "寫不了說明頁的 status.json（要在 Herdr 的格子裡跑，這台要有 ~/.config/herdr-app/mods/agent-page）".as_bytes()),
        }
    } else if text.is_empty() {
        if json {
            put(false, &cat(&[&st.json(&pid, sess.as_deref(), None), b"\n"]));
        } else {
            let got = match &sess {
                Some(_) => note_read(&st.nd, &key),
                None => note_find(&st.nd, &pid).map(|x| x.0),
            };
            match got {
                Some(v) => put(false, &cat(&[&v[5], "\n（".as_bytes(), ago(st.now, &v[4]).as_bytes(), "）\n".as_bytes()])),
                None => put(false, "（還沒寫過進度）\n".as_bytes()),
            }
        }
        0
    } else {
        // write: one or two lines, each trimmed, a TAB made a space
        let t: B = text.iter().map(|&c| if c == b'\t' || c == b'\r' { b' ' } else { c }).collect();
        let ls: Vec<B> = t
            .split(|&c| c == b'\n')
            .map(|l| {
                let a = l.iter().take_while(|&&c| c == b' ').count();
                let e = l.len() - l[a..].iter().rev().take_while(|&&c| c == b' ').count();
                l[a..e].to_vec()
            })
            .filter(|l| !l.is_empty())
            .collect();
        let text = ls.join(&b'\n');
        if text.is_empty() {
            return die(json, "usage", NUSE.as_bytes());
        }
        if ls.len() > 2 {
            return die(json, "too-long", "進度最多兩行：第一行寫剛做了什麼、下一步，第二行（選用）寫目標".as_bytes());
        }
        if text.len() > NOTE_MAX {
            return die(json, "too-long", format!("進度太長（最多 {NOTE_MAX} bytes）：寫一兩句就好").as_bytes());
        }
        let live = if sess.is_none() { live_pids() } else { Vec::new() };
        if sess.is_none() && !live.contains(&num_key(&pid)) {
            return die(json, "no-agent", &cat(&["沒有這個程序：".as_bytes(), &pid]));
        }
        if tool.is_empty() {
            tool = guess_tool(&pid);
        }
        let mut d = if sess.is_none() { proc_cwd(&pid) } else { B::new() };
        if d.is_empty() {
            d = pwd();
        }
        // a task to put it on, checked before anything is written (task_n)
        let tn_given = tk.as_ref().map(|t| num_key(t));
        if let Some(t) = tn_given.as_ref().filter(|_| !far) {
            if std::fs::metadata(st.kit.task_dir().join(format!("{}.tsv", s(t)))).map_or(true, |m| !m.is_file() || m.len() == 0) {
                return die(json, "not_found", &cat(&["沒有任務 #".as_bytes(), t, "（打 kit task list 看有哪些）".as_bytes()]));
            }
        }
        st.here_tab(if up { None } else { Some(&pid) });
        if let Some(t) = &ntab {
            st.htab = t.clone();
            if !far_tab(t) {
                st.hagent = st.sh.tab_get(t, b"agent");
            }
        }
        let _ = crate::nf::create_dir_all(&st.nd);
        let wr = st.nd.is_dir() && crate::sync_skills::writable(&pb(&st.nd)); // ([ -w ]; Windows: a file made there, the read-only attribute is not what stops it)
        let nw = || cat(&["寫不進 ".as_bytes(), &pb(&st.nd)]);
        if !wr {
            return die(json, "no-write", &cat(&[&nw(), "（Codex 的沙箱：kit sync 會把它加到 config.toml 的 writable_roots，Codex 要重開）".as_bytes()]));
        }
        // notes of processes that are gone (history keeps them); Codex threads: a week
        if let Ok(r) = crate::nf::read_dir(&st.nd) {
            let mut fs: Vec<(B, PathBuf)> = r.flatten().map(|e| (e.file_name().into_encoded_bytes(), e.path())).collect();
            fs.sort();
            for (nm, p) in fs {
                if sess.is_none() && digits(&nm) && !live.contains(&num_key(&nm)) {
                    let _ = crate::nf::remove_file(&p);
                } else if nm.starts_with(b"codex-") && p.is_file() {
                    let age = std::fs::metadata(&p).ok().and_then(|m| m.modified().ok()).and_then(|t| std::time::SystemTime::now().duration_since(t).ok()).map_or(0, |a| a.as_secs() / 86400);
                    if age > 7 {
                        let _ = crate::nf::remove_file(&p);
                    }
                }
            }
        }
        let a = st.now.to_string().into_bytes();
        let ps = if sess.is_none() { proc_start(&pid) } else { B::new() };
        let body = cat(&[&ps, b"\n", &tool, b"\t", &st.htab, b"\t", &st.hagent, b"\n", &d, b"\n", &a, b"\n", &text, b"\n"]);
        let f = st.nd.join(s(&key));
        let tmp = st.nd.join(format!("{}.tmp", s(&key)));
        if crate::nf::write(&tmp, &body).is_err() || crate::nf::rename(&tmp, &f).is_err() {
            return die(json, "no-write", &nw());
        }
        let tu: B = text.iter().map(|&c| if c == b'\n' { US } else { c }).collect();
        let hf = st.nd.join("history.tsv");
        {
            use std::io::Write;
            if let Ok(mut h) = crate::nf::OpenOptions::new().create(true).append(true).open(&hf) {
                let _ = h.write_all(&cat(&[&a, b"\t", &key, b"\t", &tool, b"\t", &d, b"\t", &tu, b"\t", &st.htab, b"\t", &st.hagent, b"\n"]));
            }
        }
        let hd = crate::nf::read(&hf).unwrap_or_default();
        let nl = hd.iter().filter(|&&c| c == b'\n').count();
        if nl > NOTE_KEEP + 100 {
            let ls: Vec<&[u8]> = lines(&hd).collect();
            let keep = ls[ls.len().saturating_sub(NOTE_KEEP)..].iter().map(|l| cat(&[l, b"\n"])).collect::<Vec<B>>().concat();
            let t = st.nd.join("history.tmp");
            if crate::nf::write(&t, &keep).is_ok() {
                let _ = crate::nf::rename(&t, &hf);
            }
        }
        // the task (--task, else the tab's) gets it too
        // (#492) a note that starts 「#N」 or 「[#chan #N]」 is about card N, not the card the tab took last (home/t1d's #430 and
        // #480 notes all went to #537); a number with no card here (a PR's): the tab's, as before
        // a bare 「#N」 may be a PR's number that is also some card's (#71 合了): only a card this tab or agent is already on
        let (lead, chan) = lead_card(&text);
        let mine = |c: &[u8]| lines(c).any(|l| l.split(|&b| b == b'\t').skip(2).take(2).any(|f| !f.is_empty() && (f == &st.hagent[..] || f == &st.htab[..])));
        // far: whether card N is there, and the tab on it, is known there (far_note, --if-mine for a bare one)
        let lead_ok = !lead.is_empty()
            && if far { true } else { crate::nf::read(st.kit.task_dir().join(format!("{}.tsv", s(&lead)))).is_ok_and(|c| !c.is_empty() && (chan || mine(&c))) };
        let given = tn_given.is_some();
        let mut tn: B = match tn_given {
            Some(t) => t,
            None if lead_ok && !far => lead.clone(),
            None if st.htab.is_empty() => B::new(),
            None => {
                let t = if far_tab(&st.htab) { env("KIT_TAB_TASK") } else { st.sh.tab_get(&st.htab, b"task") };
                let ok = digits(&t) && (far || std::fs::metadata(st.kit.task_dir().join(format!("{}.tsv", s(&t)))).is_ok_and(|m| m.len() > 0));
                if ok {
                    t
                } else {
                    B::new()
                }
            }
        };
        if far {
            // the cards on another machine: the note goes there (#152), its own checks there
            let x: B = text.iter().map(|&c| if c == b'\n' { b' ' } else { c }).collect();
            // (#492) far: whether card N is there is known only there; not there, the tab's
            if lead_ok && !given && crate::task_w::far::far_note(&st.sh, &lead, &x, if chan { b"" } else { b"--if-mine" }).is_some() {
                tn = lead.clone();
            } else if !tn.is_empty() {
                // (#492) the tab's card done there: its done could not reach this tab's tab.tsv here (home/t2j's notes went on
                // done #311 a day): let it go now
                let tab = !given && !far_tab(&st.htab) && !st.htab.is_empty();
                match crate::task_w::far::far_note(&st.sh, &tn, &x, if tab { b"--if-open" } else { b"" }) {
                    Some(o) if tab && o == b"done" => {
                        st.sh.tab_set(&st.htab, b"task", b"");
                        put(true, &cat(&["kit: 任務 #".as_bytes(), &tn, " 已經做完了，這格放下它（進度沒記到卡上）\n".as_bytes()]));
                        tn.clear();
                    }
                    Some(_) => {}
                    None => put(true, &cat(&["kit: 進度沒記到任務 #".as_bytes(), &tn, " 上（放卡片那台）\n".as_bytes()])),
                }
            }
        } else if !tn.is_empty() {
            use std::io::Write;
            if let Ok(mut c) = crate::nf::OpenOptions::new().append(true).open(st.kit.task_dir().join(format!("{}.tsv", s(&tn)))) {
                let _ = c.write_all(&cat(&[&a, b"\tnote\t", &st.hagent, b"\t", &st.htab, b"\t", &tu, b"\t\n"]));
            }
        }
        if !pg && !st.sh.office_get("tasks").is_empty() {
            // (the cards on another machine: not waited for, the page made in the background)
            let pt = ptab(); // (here: the copy's parent is gone soon)
            if bg() {
                let _ = st.page(false, &text, &d, &pt);
                std::process::exit(0);
            }
        } else if st.page(pg, &text, &d, &ptab()).is_none() && pg && sess.is_none() {
            // (in a sandbox the patrol writes the page from this note: nothing to do about it, so nothing said)
            put(true, "kit: 寫不了說明頁的 status.json（要在 Herdr 的格子裡跑）\n".as_bytes());
        }
        if json {
            put(false, &cat(&[&st.json(&pid, sess.as_deref(), Some(&tn)), b"\n"]));
        } else {
            say("進度記下了".as_bytes());
            let kb = crate::stop::kit_behind(&st.kit); // (the newest signed kit newer than this one)
            if !kb.is_empty() {
                say(&kb);
            }
        }
        0
    }
}

/// (#492) the card a note starts with: 「#N…」 or 「[#chan #N] …」 (N 1–5 digits), else ""; and whether it was the [#chan #N] kind
fn lead_card(t: &[u8]) -> (B, bool) {
    let t = t.trim_ascii_start();
    let head = if t.starts_with(b"[") { t.iter().position(|&c| c == b']').map_or(&b""[..], |e| &t[..e]) } else { t };
    let h = if t.starts_with(b"[") { head.iter().rposition(|&c| c == b'#') } else { head.first().filter(|&&c| c == b'#').map(|_| 0) };
    let Some(h) = h else { return (B::new(), false) };
    let d: B = head[h + 1..].iter().take_while(|c| c.is_ascii_digit()).copied().collect();
    if (1..=5).contains(&d.len()) { (d, t.starts_with(b"[")) } else { (B::new(), false) }
}
