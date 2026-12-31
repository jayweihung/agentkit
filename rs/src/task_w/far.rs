//! The cards on another machine (#291): office.conf tasks=<that machine> (or --on, TASK_ON): kit task, kit event and the
//! questions' list run there over hc exec as this tab (unix/kit's task_far, pend_far, cmd_task's far part), what was read or
//! hashed here sent with them (a sha's tree, a page here, a --shot's bytes).

use super::*;

/// a stopcheck line of the cards' machine back to TASK_AWK's left form (bash's sed in cmd_task stopcheck): "id US kind US k US text [US due]"
pub fn far_left(l: &[u8]) -> Option<B> {
    let us = |p: &[&[u8]]| p.join(&0x1f_u8);
    let digs = |x: &[u8]| x.iter().take_while(|c| c.is_ascii_digit()).count();
    let chn = |x: &[u8]| x.iter().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || **c == b'-').count();
    let rfind = |x: &[u8], t: &[u8]| (0..=x.len().saturating_sub(t.len())).rev().find(|&i| x[i..].starts_with(t));
    let u = |s: &'static str| s.as_bytes();
    // (#453) an action whose wait came: its （等的 … 到了…） back as the fifth part, so it is 先做 here too
    if let Some(r) = l.strip_prefix(u("先做（等的到了）：任務 #")) {
        let n = &r[..digs(r)];
        let r = r[n.len()..].strip_prefix(u(" 還有：行動 #"))?;
        let k = &r[..digs(r)];
        let t = r[k.len()..].strip_prefix(b" ")?;
        let tc = u("（等的時間到了）");
        // shortcut: the first （等的  with 到了 after it is the suffix; an action text with （等的 X 到了 in it splits early (still 先做)
        let i = if t.ends_with(tc) { Some(t.len() - tc.len()) } else { (0..t.len()).find(|&i| t[i..].starts_with(u("（等的 ")) && t[i..].windows(u(" 到了").len()).any(|w| w == u(" 到了"))) }?;
        return Some(us(&[n, b"act", k, &t[..i], &t[i..]]));
    }
    if let Some(r) = l.strip_prefix(u("任務 #")) {
        let n = &r[..digs(r)];
        let r = &r[n.len()..];
        if let Some(r) = r.strip_prefix(u(" 還有：行動 #")) {
            let k = &r[..digs(r)];
            if let Some(t) = r[k.len()..].strip_prefix(b" ") {
                return Some(us(&[n, b"act", k, t]));
            }
        }
        if let Some(r) = r.strip_prefix(u(" 會議 #")) {
            let k = &r[..digs(r)];
            if let Some(t) = r[k.len()..].strip_prefix(u(" 等你回覆：")) {
                return Some(us(&[n, b"meet", k, t]));
            }
        }
        if let Some(r) = r.strip_prefix(u(" 先在 #")) {
            let c = &r[..chn(r)];
            if r[c.len()..].starts_with(u(" 講好分工：")) {
                return Some(us(&[n, b"split", b"0", c]));
            }
        }
        if let Some(r) = r.strip_prefix(u(" 還沒寫：")) {
            if let Some(i) = rfind(r, u("（寫：kit task set ")) {
                return Some(us(&[n, b"brief", b"0", &r[..i]]));
            }
        }
        if let Some(r) = r.strip_prefix(u(" 站長問的話還沒回：")) {
            if let Some(i) = rfind(r, u("（回：kit task say ")) {
                return Some(us(&[n, b"user", b"0", &r[..i]]));
            }
        }
        return None;
    }
    if let Some(r) = l.strip_prefix(b"#") {
        let c = &r[..chn(r)];
        if let Some(r) = r[c.len()..].strip_prefix(b" #") {
            let n = &r[..digs(r)];
            if r[n.len()..].starts_with(u(" 在問分工，")) {
                return Some(us(&[n, b"splitq", b"0", c]));
            }
        }
        return None;
    }
    if let Some(r) = l.strip_prefix(u("頻道 #")) {
        let c = &r[..chn(r)];
        if let Some(r) = r[c.len()..].strip_prefix(u(" 站長問的還沒回（訊息 #")) {
            let m = &r[..digs(r)];
            if let Some(r) = r[m.len()..].strip_prefix(u("）：")) {
                if let Some(i) = rfind(r, u("（回：kit channel reply ")) {
                    return Some(us(&[c, b"chan", m, &r[..i]]));
                }
            }
        }
        return None;
    }
    if let Some(r) = l.strip_prefix(u("目標卡 #")) {
        let n = &r[..digs(r)];
        let r = r[n.len()..].strip_prefix(u(" 還沒達成："))?;
        let r = r.strip_suffix(u("）"))?;
        let i = rfind(r, u("（期限 "))?;
        return Some(us(&[n, b"goal", b"0", &r[..i], &r[i + u("（期限 ").len()..]]));
    }
    None
}

/// (#961) ARGS with a cell named only by its id (t3) as <ME>/<it>: a cell here writes its neighbours so, the cards' machine would
/// take it for one of its own or refuse it. Only where kit reads a cell (these flags, --wait ask:t3, task set N claude t3),
/// never a text; roles, <machine>/<cell> and what comes after -- stay
fn far_cells(args: &[B], me: &[u8]) -> Vec<B> {
    // four letters at most: an ask: may name a question too (t2fix)
    let cell = |x: &[u8]| (2..=4).contains(&x.len()) && x[0] == b't' && x[1].is_ascii_digit() && x.iter().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase());
    let full = |v: &[u8]| v.split(|&c| c == b',').map(|x| if cell(x) { bb!(me, "/", x) } else { x.to_vec() }).collect::<Vec<B>>().join(&b","[..]);
    let end = args.iter().position(|a| a == b"--").unwrap_or(args.len());
    let mut v = args.to_vec();
    for i in 2..end {
        let a = &args[i];
        v[i] = match args[i - 1].as_slice() {
            b"--agent" | b"--to" | b"--with" | b"--owner" | b"--lead" | b"--for" => full(a),
            b"--wait" => a.strip_prefix(b"ask:").map_or_else(|| a.clone(), |x| bb!("ask:", full(x))),
            b"claude" if i == 4 && args[0] == b"task" && args[1] == b"set" => full(a),
            _ => continue,
        };
    }
    v
}

/// (#1040) hc exec keeps the first 8 MB of what a program wrote, says so on stderr, and its exit code is the program's
const HC_MAX: usize = 8 << 20;
/// one --part's bytes
const PART: usize = 6 << 20;

impl<'a> Run<'a> {
    /// kit task show|list --json: what MAKE says. --part 0: "ID LENGTH", a new line, its first PART bytes, then a "." (task_far takes
    /// the new lines at the end away); all of it kept in cache/part-ID, so --part K/ID is of the same text however the cards
    /// change in between. Kept ones over ten minutes old go when the next is written
    pub(super) fn put_part(&self, make: impl FnOnce(&Self) -> B) -> R<()> {
        if self.part.is_empty() {
            put(false, &make(self));
            return Ok(());
        }
        let bad = || die("usage", bb!("--part 要給 0，或 <第幾段>/<第 0 段印的代號>：", self.part));
        let num = |x: &[u8]| std::str::from_utf8(x).ok().filter(|_| crate::sh::digits(x)).and_then(|x| x.parse::<usize>().ok());
        let dir = self.sh.conf.join("cache");
        let of = |d: &[u8], k: usize| d.chunks(PART).nth(k).unwrap_or_default().to_vec();
        if self.part != b"0" {
            let mut f = self.part.splitn(2, |&c| c == b'/');
            let (k, id) = (f.next().and_then(num), f.next().unwrap_or_default());
            let (Some(k), true) = (k, !id.is_empty() && id.iter().all(|c| c.is_ascii_digit() || *c == b'-')) else { return bad() };
            let Ok(d) = crate::nf::read(dir.join(format!("part-{}", s(id)))) else { return die("gone", "這份輸出已經清掉了，再讀一次".into()) };
            put(false, &bb!(id, " ", n(d.len() as i64), "\n", of(&d, k), "."));
            return Ok(());
        }
        let d = make(self);
        let id = format!("{}-{}", crate::list::cksum(&d).0, d.len());
        if d.len() > PART {
            use crate::os::OpenOptionsExt as _;
            use std::io::Write as _;
            let _ = crate::nf::create_dir_all(&dir);
            for e in crate::nf::read_dir(&dir).into_iter().flatten().flatten() {
                let old = || e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t.as_secs() > 600);
                if e.file_name().to_string_lossy().starts_with("part-") && old() {
                    let _ = crate::nf::remove_file(e.path());
                }
            }
            // whole under its name at once: another reader may have the same text's
            let t = dir.join(format!("part-{id}.{}", std::process::id()));
            let w = crate::nf::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&t).and_then(|mut f| f.write_all(&d)).and_then(|()| crate::nf::rename(&t, dir.join(format!("part-{id}"))));
            if w.is_err() {
                let _ = crate::nf::remove_file(&t);
                return die("no-write", bb!("寫不進 ", crate::sh::pb(&dir), "：這份太大，要分段送"));
            }
        }
        put(false, &bb!(id, " ", n(d.len() as i64), "\n", of(&d, 0), "."));
        Ok(())
    }

    /// (#1040) kit ARGS (task show|list --json) there, over what hc exec keeps: a part at a time, put together here
    fn task_parts(&mut self, args: &[B]) -> R<B> {
        let (mut o, mut id) = (B::new(), B::new());
        for k in 0.. {
            let mut a = args.to_vec();
            a.extend([b"--part".to_vec(), if k == 0 { b"0".to_vec() } else { bb!(n(k), "/", id) }]);
            let x = self.task_far(&a, None)?;
            let nl = x.iter().position(|&c| c == b'\n').unwrap_or(0);
            let mut h = x[..nl].splitn(2, |&c| c == b' ');
            let (i, len) = (h.next().unwrap_or_default().to_vec(), h.next().and_then(|l| s(l).parse::<usize>().ok()));
            let part = x[nl..].strip_prefix(b"\n").and_then(|x| x.strip_suffix(b"."));
            let (Some(len), Some(part)) = (len, part.filter(|p| !p.is_empty() && (k == 0 || i == id))) else {
                return die("cut", "任務卡那台分段送來的內容不對，這次沒讀到".into());
            };
            id = i;
            o.extend_from_slice(part);
            if o.len() >= len {
                break;
            }
        }
        while o.last() == Some(&b'\n') {
            o.pop();
        }
        self.tfo = o.clone();
        Ok(o)
    }

    /// task_far ARGS : kit ARGS on office.conf's tasks= machine (TASK_ON first) as this tab (KIT_TAB <machine=>/<tab>, KIT_AGENT,
    /// KIT_TAB_TASK its tab.tsv's task; KIT_REPO this folder's git repo; KIT_TASKS_HERE: not forwarded again; TFI: fed to it,
    /// KIT_SHOT_IN=1): what it printed (its new lines at the end gone, but a page's: page_cat), what it said on stderr passed on. Its own error: its output,
    /// exit 1; hc could not run it there: unreachable (nothing written, here either)
    pub(super) fn task_far(&mut self, args: &[B], tfi: Option<&std::path::Path>) -> R<B> {
        use crate::os::OsStrExt;
        let m = if self.ton.is_empty() { self.sh.office_get("tasks") } else { self.ton.clone() };
        let al = self.sh.office_get("tasks-ssh");
        if self.ton.is_empty() && !al.is_empty() {
            return self.task_ssh(&al, args, tfi);
        }
        let me = self.sh.office_get("machine");
        let bad = |x: &[u8]| x.is_empty() || x[0] == b'.' || x[0] == b'-' || x.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c)));
        if bad(&m) && !m.is_empty() {
            return die("usage", bb!("office.conf 的 tasks= 只能是 hc 的機器名稱：", m));
        }
        if me.is_empty() {
            return die("usage", bb!("office.conf 有 tasks=", m, "，還要寫 machine=<", m, " 的 hc 叫這台什麼>"));
        }
        if bad(&me) {
            return die("usage", bb!("office.conf 的 machine= 只能是 hc 的機器名稱：", me));
        }
        let Some(hc) = self.sh.hc_path() else { return die("unreachable", bb!("任務卡在 ", m, "，這台沒有 hc：沒寫到")) };
        self.here_tab()?;
        let tk = if self.htab.is_empty() { B::new() } else { self.sh.tab_get(&self.htab, b"task") };
        let rp = task_repo();
        let mut ft = self.htab.clone();
        // (#385 行動 66) a tab kit opened under a name (KIT_TAB=reviewer-qt-app) is still hc's terminal there: cards and wakes use that
        // not as root: a root cell runs on root's own core, whose terminal numbers are not jay's (home/t1 there is not home/t1 here)
        let ht = if crate::sh::is_root() { B::new() } else { env("HC_TERMINAL_ID") };
        if !ht.is_empty() && ht[0] != b'.' && ht[0] != b'-' && ht.len() <= 64 && ht.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) {
            ft = ht;
        }
        // (#492) a name with this machine already (setup-approved's HC_TERMINAL_ID=home/setup-approved): not twice (home/home/…,
        // refused there as not this machine's)
        if let Some(x) = ft.strip_prefix(&bb!(me, "/")[..]) {
            ft = x.to_vec();
        }
        // (#466) root's cell in root's own core (root/t9), a program here for it with KIT_TAB: said as it is, only the address the
        // approvers' list here names server-root. The cards' machine takes it only with relay.<this machine>= listing root
        let root = ft.contains(&b'/') && self.sh.root_cell(&ft);
        // (#961) nobody's tab, the shells above it looked at too: the owner's window here, said only when desk= here lists this machine
        // (a core that lets listed KIT_* names through only refuses the whole call for one more). Taken as one there only when
        // desk= there lists it too (peer.rs)
        let desk = ft.is_empty() && !crate::sh::is_root() && self.hagent.is_empty() && crate::peer::desk_lists(self.sh, &me);
        // (a cell here only: the Kit panel, in no tab, writes them as the cards' machine does already (its t3 is that one's);
        // root's own core has other cells)
        let args = &if ft.is_empty() || crate::sh::is_root() { args.to_vec() } else { far_cells(args, &me) };
        if ft.is_empty() {
            // no tab here (a root shell, a script): its user on this machine, so the card says who wrote it, not 你
            ft = if cfg!(windows) {
                String::from_utf8_lossy(&env("USERNAME")).chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect::<String>().into_bytes() // (kit.ps1's Task-Far: a character each)
            } else {
                cmd_out("id", &["-un"]).unwrap_or_default().into_iter().map(|c| if c.is_ascii_alphanumeric() || b"._\n-".contains(&c) { c } else { b'_' }).collect()
            };
            if ft.first().is_some_and(|&c| c == b'.' || c == b'-') {
                ft.clear();
            }
        }
        let mut c = Command::new(hc);
        c.args(["exec", "--on"]).arg(std::ffi::OsStr::from_bytes(&m)).args(["--timeout", "60"]);
        if tfi.is_some() {
            c.arg("-i");
        }
        c.args(["--env", "KIT_TASKS_HERE=1"]);
        if tfi.is_some() {
            c.args(["--env", "KIT_SHOT_IN=1"]);
        }
        let mut env_arg = |k: &str, v: &[u8]| {
            if !v.is_empty() {
                c.arg("--env").arg(std::ffi::OsStr::from_bytes(&bb!(k, "=", v)));
            }
        };
        env_arg("KIT_TAB", &if ft.is_empty() || root { ft } else { bb!(me, "/", ft) });
        env_arg("KIT_AGENT", &self.hagent);
        env_arg("KIT_DESK", if desk { &b"1"[..] } else { b"" });
        env_arg("KIT_TAB_TASK", &tk);
        env_arg("KIT_REPO", &rp);
        env_arg("KIT_PROOF_WEAK", if self.pweak { &b"1"[..] } else { b"" });
        env_arg("KIT_EVENT_CELLS", &self.fcells); // (#308: an env, so a kit there that does not know it runs the event still)
        c.args(["--", "kit"]);
        for a in args {
            c.arg(std::ffi::OsStr::from_bytes(a));
        }
        match tfi.and_then(|f| crate::nf::File::open(f).ok()) {
            Some(f) => c.stdin(f),
            None => c.stdin(Stdio::null()),
        };
        let o = c.stdout(Stdio::piped()).stderr(Stdio::piped()).output();
        let (r, mut out, e) = match o {
            Ok(o) => (o.status.code().unwrap_or(128 + 15), o.stdout, o.stderr),
            Err(_) => (127, B::new(), B::new()),
        };
        if r == 0 && out.len() >= HC_MAX && lines(&e).any(|l| l.starts_with(b"[hc] output cut")) {
            // (#1040) never half of it as if it were all
            let read = args.len() > 1 && args[0] == b"task" && matches!(args[1].as_slice(), b"show" | b"list") && args.iter().any(|a| a == b"--json");
            if read && !args.iter().any(|a| a == b"--part") {
                return self.task_parts(args);
            }
            return die("cut", bb!("任務卡在 ", m, "，那台印的超過 8 MB，hc 只留前面：不完整，不拿來用"));
        }
        while !(r == 0 && page_cat(args)) && (out.last() == Some(&b'\n') || (cfg!(windows) && out.last() == Some(&b'\r'))) {
            out.pop();
        }
        self.tfo = out.clone();
        if r == 0 || (r == 1 && lines(&e).any(|l| l.starts_with(b"kit: "))) {
            if !self.silent {
                put(true, &e);
            }
            if r == 0 {
                return Ok(out);
            }
            if !out.is_empty() && !self.silent {
                put(false, &bb!(out, "\n"));
            }
            return Err(Stop::Exit(1));
        }
        // (Windows: a CRLF one space, as kit.ps1's -replace "`r?`n", ' ')
        let e: B = if cfg!(windows) { e.iter().enumerate().filter(|&(i, &c)| !(c == b'\r' && e.get(i + 1) == Some(&b'\n'))).map(|(_, &c)| c).collect() } else { e };
        let x: B = e.iter().take(300).map(|&c| if c == b'\n' { b' ' } else { c }).collect();
        let x = if x.is_empty() { B::new() } else { bb!("：", x) };
        // (#1150 action 162) hc stopped waiting: kit there may have written it, and often had (three done on a busy card, each
        // told it was not)
        if r == 124 {
            return die("unreachable", bb!("放任務卡的 ", m, " 60 秒內沒回完（", x.strip_prefix("：".as_bytes()).unwrap_or(&x), "）：可能已經寫進去了，先看那張任務上有沒有，沒有才再做一次"));
        }
        die("unreachable", bb!("連不到放任務卡的 ", m, "（hc exec 結束碼 ", n(r), x, "）：這次沒寫到，這台也沒記"))
    }

    /// (#492 action 318) task_far over `ssh ALIAS` (office.conf tasks-ssh=): a machine whose only way to the cards is an ssh key
    /// with a forced command (home's kit-relay for svc-gpu's gpu cell, #725). kit ARGS go as the one line it splits (spaces; '…'
    /// or "…" keep theirs; no escapes); who writes is the relay's to say (by the key), so no KIT_* go, nor stdin. What the relay
    /// will not run it says itself (kit-relay: 拒絕：…, exit 2): passed on as kit's own words are
    fn task_ssh(&mut self, al: &[u8], args: &[B], tfi: Option<&std::path::Path>) -> R<B> {
        use crate::os::OsStrExt;
        if al[0] == b'-' || al[0] == b'.' || al.iter().any(|&c| !(c.is_ascii_alphanumeric() || b"._-".contains(&c))) {
            return die("usage", bb!("office.conf 的 tasks-ssh= 只能是 ssh 的別名：", al));
        }
        if tfi.is_some() {
            return die("usage", bb!("任務卡經 ssh ", al, " 轉送（office.conf tasks-ssh=）：不能附圖，圖放說明頁再用 --page"));
        }
        let mut line = b"kit".to_vec();
        for a in args {
            line.push(b' ');
            if !a.is_empty() && !a.iter().any(|&c| c == b' ' || c == b'\'' || c == b'"') {
                line.extend_from_slice(a);
            } else if !a.contains(&b'\'') {
                line.extend_from_slice(&bb!("'", a, "'"));
            } else if !a.contains(&b'"') {
                line.extend_from_slice(&bb!("\"", a, "\""));
            } else {
                return die("usage", bb!("任務卡經 ssh ", al, " 轉送：同一段字不能同時有 ' 和 \"（分不開）"));
            }
        }
        let o = Command::new("ssh")
            .args(["-o", "BatchMode=yes", "-o", "ConnectTimeout=20", "--"])
            .arg(std::ffi::OsStr::from_bytes(al))
            .arg(std::ffi::OsStr::from_bytes(&line))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output();
        let (r, mut out, e) = match o {
            Ok(o) => (o.status.code().unwrap_or(128 + 15), o.stdout, o.stderr),
            Err(_) => (127, B::new(), B::new()),
        };
        while !(r == 0 && page_cat(args)) && (out.last() == Some(&b'\n') || out.last() == Some(&b'\r')) {
            out.pop();
        }
        self.tfo = out.clone();
        if r == 0 || lines(&e).any(|l| l.starts_with(b"kit: ") || l.starts_with(b"kit-relay: ")) {
            if !self.silent {
                put(true, &e);
            }
            if r == 0 {
                return Ok(out);
            }
            if !out.is_empty() && !self.silent {
                put(false, &bb!(out, "\n"));
            }
            return Err(Stop::Exit(if r == 1 { 1 } else { r.clamp(1, 125) }));
        }
        let x: B = e.iter().filter(|&&c| c != b'\r').take(300).map(|&c| if c == b'\n' { b' ' } else { c }).collect();
        let x = if x.is_empty() { B::new() } else { bb!("：", x) };
        die("unreachable", bb!("連不到放任務卡的那台（ssh ", al, " 結束碼 ", n(r), x, "）：這次沒寫到，這台也沒記"))
    }

    /// the --shot pictures here for hc exec's stdin: a file with their bytes (base64, a line each) and MORE after them, their names
    /// as the words there
    pub(super) fn shots_in(&self, more: &[u8]) -> R<(Vec<B>, PathBuf)> {
        use crate::os::OpenOptionsExt as _;
        let t = crate::os::tmp();
        let f = (0..100).map(|i| t.join(format!("kit-shot.{}{}", std::process::id(), i))).find(|f| crate::nf::OpenOptions::new().write(true).create_new(true).mode(0o600).open(f).is_ok());
        let Some(f) = f else { return die("no-write", "寫不進暫存檔".into()) };
        let mut body = B::new();
        let mut pre: Vec<B> = Vec::new();
        for (sp, b) in std::iter::zip(&self.shots, &self.shb) {
            pre.extend([b"--shot".to_vec(), b.clone()]);
            match crate::fence::give(self.sh, &p(sp)) {
                Ok(x) => body.extend_from_slice(&meet::b64(&x)),
                Err(w) => {
                    let _ = crate::nf::remove_file(&f);
                    return die("usage", bb!("--shot ", w));
                }
            }
            body.push(b'\n');
        }
        body.extend_from_slice(more);
        let _ = crate::nf::write(&f, &body);
        Ok((pre, f))
    }

    /// cmd_task's far part: kit task SUB ARGS on the cards' machine (set sent|reviewed|live: the sha, its tree, a file's hash read
    /// here; say --page: a page here as <this machine>:<path>; --shot: its bytes on hc exec's stdin), its output printed; take, done:
    /// this tab's tab.tsv here says its task
    pub(super) fn far_task(&mut self, su: &[u8], mut args: Vec<B>) -> R<()> {
        let p2 = self.p2.clone();
        if su == b"set" && self.np <= 3 && matches!(p2.as_slice(), b"sent" | b"reviewed" | b"live") && (self.so.rd.is_empty() || self.ton.is_empty()) {
            let (s1, t1, f1, ft1, how) = self.task_shas(&p2)?;
            args = vec![self.p1.clone(), p2.clone(), if t1.is_empty() { s1 } else { bb!(s1, ":", t1) }];
            if !f1.is_empty() {
                args.extend([b"--from".to_vec(), if ft1.is_empty() { f1 } else { bb!(f1, ":", ft1) }]);
            }
            if p2 == b"live" {
                args.extend([b"--machine".to_vec(), self.so.mc.clone()]);
            }
            if !how.is_empty() {
                args.extend([b"--how".to_vec(), how]);
            }
        }
        let mut pgl = B::new(); // (#371) the pages' lines on stdin
        if su == b"say" && !self.pg.is_empty() {
            // a page here: this machine's, there
            let x = std::mem::take(&mut args);
            let mut k = 0;
            while k < x.len() {
                if x[k] == b"--page" {
                    k += 2;
                    continue;
                }
                args.push(x[k].clone());
                k += 1;
            }
            let me = self.sh.office_get("machine");
            for t in self.pg.clone() {
                let keep = t.starts_with(b"http://") || t.starts_with(b"https://") || mach_path(&t) || as_bash();
                if !keep {
                    // (#371) its bytes along on stdin, kept on the cards' machine (over 2 MB: only its path, said here)
                    let f = p(&t);
                    match f.metadata() {
                        Ok(m) if m.is_file() && m.len() > PAGE_MAX => self.warn(bb!("--page 超過 2 MB，沒在卡上存一份，只記路徑：", t)),
                        Ok(m) if m.is_file() => match crate::fence::give(self.sh, &f) {
                            Ok(b) => pgl.extend_from_slice(&bb!(me, ":", t, "\t", meet::b64(&b), "\n")),
                            Err(w) => self.warn(bb!("--page 只送了檔名：", w)),
                        },
                        _ => {}
                    }
                }
                args.extend([b"--page".to_vec(), if keep { t } else { bb!(me, ":", t) }]);
            }
        }
        let mut tfi: Option<PathBuf> = None;
        if !self.shots.is_empty() || !pgl.is_empty() {
            // the images here: their bytes on hc exec's stdin (base64, a line each), their names in the words
            let x = std::mem::take(&mut args);
            let mut k = 0;
            while k < x.len() {
                if x[k] == b"--" {
                    args.extend_from_slice(&x[k..]);
                    break;
                }
                if x[k] == b"--shot" {
                    k += 2;
                    continue;
                }
                args.push(x[k].clone());
                k += 1;
            }
            let (mut pre, f) = self.shots_in(&pgl)?;
            pre.extend(args);
            args = pre;
            tfi = Some(f);
        }
        let mut a = vec![b"task".to_vec(), su.to_vec()];
        a.extend(args);
        let r = self.task_far(&a, tfi.as_deref());
        if let Some(f) = tfi {
            let _ = crate::nf::remove_file(f);
        }
        let out = r?;
        if !out.is_empty() {
            put(false, &if page_cat(&a) { out } else { bb!(out, "\n") });
        }
        if (su == b"take" || su == b"done") && !self.htab.is_empty() && !self.p1.is_empty() {
            let k = n(n10(&self.p1));
            let ht = self.htab.clone();
            if su == b"take" && !self.flag("off") {
                self.take_tab(&ht, &k);
            } else if self.sh.tab_get(&ht, b"task") == k {
                self.take_tab(&ht, b"");
            }
        }
        Ok(())
    }
}

/// (#829) kit task design --cat: a file's own bytes, its last line's end as it is (kit mcp-task file says the whole one's sha256)
fn page_cat(args: &[B]) -> bool {
    args.len() > 1 && args[0] == b"task" && args[1] == b"design" && args[2..].iter().any(|a| a == b"--cat")
}

/// task_repo : this folder's git repo's name, as a channel name (none: empty)
fn task_repo() -> B {
    let Some(c) = cmd_out("git", &["rev-parse", "--show-toplevel"]) else { return B::new() };
    let b = last_part(&c).to_ascii_lowercase();
    // tr -cs 'a-z0-9\n-' '-' (a run of other bytes: one -), then the -s at both ends gone
    let mut o = B::new();
    for &ch in &b {
        let x = if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == b'\n' || ch == b'-' { ch } else { b'-' };
        if !(x == b'-' && o.last() == Some(&b'-')) {
            o.push(x);
        }
    }
    let s0 = o.iter().position(|&c| c != b'-').unwrap_or(o.len());
    let e = o.iter().rposition(|&c| c != b'-').map_or(s0, |e| e + 1);
    o[s0..e.max(s0)].to_vec()
}

/// kit task stopcheck's far part: the cards' machine's stopcheck lines for this tab, as TASK_AWK's left lines; Err: the exit code
/// (its words said). Then its actions' Claude settings (#927), when one has any, and, LATER (--mid), the words kept there for it
/// (#1149; a kit there without --later: none)
pub(crate) const LATER: &[u8] = b"later\t";
/// (#962) a card a 先停 holds for the asking cell (stop.rs): the Stop hook and --mid leave it out; last in Left
pub(crate) const HELD: &[u8] = b"stopped\t";
type Left = (Vec<B>, Vec<crate::claude_task::Job>, Vec<B>, Vec<B>);
pub(crate) fn far_stopcheck(sh: &Sh, json: bool, later: bool) -> Result<Left, i32> {
    let mut r = Run::new(sh, !env("QUIET").is_empty(), false);
    r.json = json;
    crate::sh::json_out(json);
    let ask = |r: &mut Run| r.task_far(&[b"task".to_vec(), b"stopcheck".to_vec()], None);
    let res = r.here_tab().and_then(|_| match r.htab.is_empty() {
        true => Ok(B::new()),
        _ if later => {
            let mut q = Run::new(sh, true, true);
            match q.task_far(&[b"task".to_vec(), b"stopcheck".to_vec(), b"--later".to_vec()], None) {
                Err(Stop::Exit(_)) => ask(&mut r), // (an older kit, or a relay that does not take it; not one that cannot be reached)
                o => o,
            }
        }
        _ => ask(&mut r),
    });
    match res {
        Ok(o) => Ok((lines(&o).filter_map(far_left).collect(), lines(&o).filter_map(crate::claude_task::Job::from_text).collect(), lines(&o).filter_map(|l| l.strip_prefix(LATER)).map(<[u8]>::to_vec).collect(), lines(&o).filter_map(|l| l.strip_prefix(HELD)).map(<[u8]>::to_vec).collect())),
        Err(Stop::Exit(c)) => Err(c),
        Err(Stop::Die(c, m)) => {
            put(true, &bb!("kit: ", m, "\n"));
            if json {
                put(false, &bb!("{\"error\": {\"code\": ", json_s(c.as_bytes()), ", \"message\": ", json_s(&m), "}}\n"));
            }
            Err(1)
        }
    }
}

/// (#932) kit task stopcheck --put-off SINCE on the cards' machine: its lines printed, 0; it could not be asked: 1
pub fn far_put_off(sh: &Sh, since: i64) -> i32 {
    let mut r = Run::new(sh, true, true);
    match r.task_far(&[b"task".to_vec(), b"stopcheck".to_vec(), b"--put-off".to_vec(), since.to_string().into_bytes()], None) {
        Ok(o) => {
            put(false, &if o.is_empty() { o } else { bb!(o, "\n") });
            0
        }
        Err(_) => 1,
    }
}

/// (#341) kit task stopcheck --json's asked on the cards' machine (far_stopcheck reads its lines, which have no asked): the items
/// of its "asked" array as it printed them; none, or it failed: empty
pub fn far_asked(sh: &Sh) -> B {
    let mut r = Run::new(sh, true, true);
    let o = r.task_far(&[b"task".to_vec(), b"stopcheck".to_vec(), b"--json".to_vec()], None).unwrap_or_default();
    let k = b", \"asked\": [";
    match (o.windows(k.len()).position(|w| w == k), o.strip_suffix(b"]}")) {
        (Some(i), Some(x)) if i + k.len() <= x.len() => x[i + k.len()..].to_vec(),
        _ => B::new(),
    }
}

/// kit ARGS on the cards' machine (kit office mine, kit channel list|show: cmd_office's, cmd_channel's far part), what it printed
/// here with a new line; the exit code (its words said)
pub fn far_kit(sh: &Sh, args: &[B], json: bool) -> i32 {
    far_out(sh, args.to_vec(), json, true, &[])
}
/// far_kit, NL false: what it printed as it is (sign-message's exact message, no new line at the end); SHOTS: pictures here to send
/// along (pending add --shot)
pub(super) fn far_out(sh: &Sh, mut args: Vec<B>, json: bool, nl: bool, shots: &[B]) -> i32 {
    let mut r = Run::new(sh, !env("QUIET").is_empty(), false);
    r.json = json;
    crate::sh::json_out(json);
    let o = shots.iter().try_for_each(|x| r.shot_arg(x)).and_then(|_| if shots.is_empty() { Ok(None) } else { r.shots_in(b"").map(Some) }).and_then(|x| {
        let f = x.map(|(pre, f)| {
            args.splice(2..2, pre);
            f
        });
        let o = r.task_far(&args, f.as_deref());
        if let Some(f) = f {
            let _ = crate::nf::remove_file(f);
        }
        o
    });
    match o {
        Ok(o) => {
            if !nl {
                put(false, &o);
            } else if !o.is_empty() {
                put(false, &bb!(o, "\n"));
            }
            0
        }
        Err(Stop::Exit(c)) => c,
        Err(Stop::Die(c, m)) => {
            put(true, &bb!("kit: ", m, "\n"));
            if json {
                put(false, &bb!("{\"error\": {\"code\": ", json_s(c.as_bytes()), ", \"message\": ", json_s(&m), "}}\n"));
            }
            1
        }
    }
}

/// pend_far SUB ARGS : kit pending SUB ARGS (add, done, notify, answer, sign-message, undo) on office.conf's tasks= machine when
/// the questions are there (unix/kit's pend_far): its exit code, its words said; none: here (no tasks=, asked from there, a word it
/// would not read: its usage said here, a question kept here; Windows: kit.ps1's Pend-Far, pend_far_ps). add: --pid out (a
/// program here), --in tN this machine's tab there, a --page or --open here as <machine>:<path>
pub fn pend_far(sh: &Sh, sub: &[u8], args: &[B]) -> Option<i32> {
    if cfg!(windows) || !env("KIT_TASKS_HERE").is_empty() || sh.office_get("tasks").is_empty() {
        return None;
    }
    let json = args.iter().take_while(|a| a.as_slice() != b"--").any(|a| a == b"--json");
    let mut fw: Vec<B> = vec![b"pending".to_vec(), sub.to_vec()];
    let mut shots: Vec<B> = Vec::new();
    if sub == b"add" {
        let me = sh.office_get("machine");
        let mut i = 0;
        while i < args.len() {
            let (f, v) = (args[i].as_slice(), args.get(i + 1));
            match f {
                b"--pid" | b"--in" | b"--page" | b"--open" | b"--id" | b"--task" | b"--no-task" | b"--choice" | b"--say" | b"--default" | b"--after" | b"--step" | b"--copy" | b"--note" | b"--check" | b"--check-what" | b"--by-hand" | b"--then" | b"--why" | b"--shot" | b"--no-shot" | b"--behind" => {
                    let v = v?.clone();
                    i += 2;
                    let v = match f {
                        b"--pid" => continue,
                        b"--shot" => {
                            shots.push(v);
                            continue;
                        }
                        b"--in" if v.first() == Some(&b't') && v.get(1).is_some_and(u8::is_ascii_digit) && !v.contains(&b'/') => bb!(me, "/", v),
                        b"--page" | b"--open" if !(v.starts_with(b"http://") || v.starts_with(b"https://")) => bb!(me, ":", if v.starts_with(b"/") { v } else { bb!(pwd(), "/", v) }),
                        _ => v,
                    };
                    fw.extend([f.to_vec(), v]);
                }
                b"--" => {
                    fw.extend(args[i..].iter().cloned());
                    break;
                }
                _ => {
                    fw.push(f.to_vec());
                    i += 1;
                }
            }
        }
    } else {
        // done, notify, answer, sign-message, undo ID: one kept here (undo: answered here) is done here; a word it would not
        // read: its usage here
        let mut i = 0;
        let id = loop {
            match args.get(i)?.as_slice() {
                b"--json" => i += 1,
                b"--sig" | b"--at" | b"--host" | b"--from" | b"--for" => i += 2,
                b"--" => return None,
                x => break x,
            }
        };
        let pd = sh.conf.join("notes/pending");
        if id.is_empty() || id[0] == b'.' || !id.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) || (if sub == b"undo" { pd.join(".answered") } else { pd }).join(p(id)).exists() {
            return None;
        }
        let from = env("KIT_ANSWER_FROM");
        if matches!(sub, b"answer" | b"undo") && !from.is_empty() {
            fw.extend([b"--from".to_vec(), from]); // (its env is not passed on: a --from after it wins, as here)
        }
        fw.extend(args.iter().cloned());
    }
    Some(far_out(sh, fw, json, sub != b"sign-message" || json, &shots))
}

/// kit task say N --kind note -- TEXT on the cards' machine (cmd_note's, its words not said); false: not written there
pub fn far_note(sh: &Sh, tn: &[u8], text: &[u8], flag: &[u8]) -> Option<B> {
    let mut r = Run::new(sh, true, true);
    let mut a = vec![b"task".to_vec(), b"say".to_vec(), tn.to_vec(), b"--kind".to_vec(), b"note".to_vec()];
    // (#492) --if-mine: a bare 「#N」, whether this tab is on N known there; --if-open: the tab's card, 「done」 back when it is done
    // (a kit there without them refuses: as before, not written)
    if !flag.is_empty() {
        a.push(flag.to_vec());
    }
    a.extend([b"--".to_vec(), text.to_vec()]);
    r.task_far(&a, None).ok()
}

/// kit task page on the cards' machine, its lines (note_page's, its words not said); none: it failed
pub fn far_page(sh: &Sh) -> Vec<B> {
    let mut r = Run::new(sh, true, true);
    r.task_far(&[b"task".to_vec(), b"page".to_vec()], None).map(|o| lines(&o).map(|l| l.to_vec()).collect()).unwrap_or_default()
}

/// note_page's waiting on the cards' machine: what TAB (<machine>/<tab>) asked, newest first, as status.json's items
pub fn far_waiting(sh: &Sh, tab: &[u8]) -> B {
    let x = far_pend_json(sh);
    let Ok(d) = crate::json::Doc::parse(&x) else { return B::new() };
    let t = json_s(tab);
    let (mut id, mut q, mut m): (Vec<(B, B)>, Vec<(B, B)>, Vec<B>) = (Vec::new(), Vec::new(), Vec::new());
    for l in lines(&d.leaves()) {
        let f: Vec<&[u8]> = l.splitn(4, |&c| c == b'\t').collect();
        if f.len() < 4 || f[0] != b"pending" {
            continue;
        }
        match f[2] {
            b"id" => id.push((f[1].to_vec(), f[3].iter().copied().filter(|&c| c != b'"').collect())),
            b"what" => q.push((f[1].to_vec(), f[3].to_vec())),
            b"tab" if f[3] == t.as_slice() => m.push(f[1].to_vec()),
            _ => {}
        }
    }
    m.sort_by_key(|i| std::cmp::Reverse(crate::awk::num(i) as i64));
    m.dedup();
    let get = |v: &Vec<(B, B)>, i: &B| v.iter().find(|x| &x.0 == i).map(|x| x.1.clone()).unwrap_or_default();
    let o: Vec<B> = m.iter().map(|i| bb!("{\"text\": ", Some(get(&q, i)).filter(|x| !x.is_empty()).unwrap_or(b"\"\"".to_vec()), ", \"cmd\": \"kit pending answer ", get(&id, i), " …\"}")).collect();
    o.join(&b", "[..])
}

/// kit task mine on the cards' machine, its words not said (as $0 task mine 2>/dev/null); none: it failed
pub fn far_mine(sh: &Sh) -> Option<B> {
    let mut r = Run::new(sh, true, true);
    r.task_far(&[b"task".to_vec(), b"mine".to_vec()], None).ok()
}

/// kit pending --json on the cards' machine, its words not said (said_nudge's TFO); none: it failed
pub fn far_pend_json(sh: &Sh) -> B {
    let mut r = Run::new(sh, true, true);
    r.task_far(&pend_args(None), None).unwrap_or_default()
}

/// kit task show N --json on the cards' machine, as $0 task show N --json 2>/dev/null takes it: its output; Err: what it printed
/// when it failed (its error JSON)
pub fn far_show(sh: &Sh, n: &[u8]) -> Result<B, B> {
    let mut r = Run::new(sh, true, true);
    r.json = true;
    crate::sh::json_out(true);
    match r.task_far(&[b"task".to_vec(), b"show".to_vec(), n.to_vec(), b"--json".to_vec()], None) {
        Ok(o) => Ok(o),
        Err(Stop::Die(c, m)) => Err(bb!("{\"error\": {\"code\": ", json_s(c.as_bytes()), ", \"message\": ", json_s(&m), "}}")),
        Err(_) => Err(std::mem::take(&mut r.tfo)),
    }
}

/// the same, its answers only those to question ID (kit pending --json --id; an older kit there: an error, no list)
pub fn far_pend_one(sh: &Sh, id: &[u8]) -> B {
    let mut r = Run::new(sh, true, true);
    r.task_far(&pend_args(Some(id)), None).unwrap_or_default()
}
fn pend_args(id: Option<&[u8]>) -> Vec<B> {
    let mut a = vec![b"pending".to_vec(), b"--json".to_vec()];
    a.extend(id.into_iter().flat_map(|i| [b"--id".to_vec(), i.to_vec()]));
    a
}

/// pend_far for kit pending [--json [--id ID]] (the questions are with the cards): its list there; the text one: this machine's own
/// after it (【這台（host）的】); Err: the exit code (its words said)
pub fn far_pending(sh: &Sh, json: bool, id: Option<&[u8]>) -> Result<B, i32> {
    let mut r = Run::new(sh, true, false);
    r.json = json;
    crate::sh::json_out(json);
    let a: Vec<B> = if json { pend_args(id) } else { vec![b"pending".to_vec()] };
    match r.task_far(&a, None) {
        Ok(o) => Ok(o),
        Err(Stop::Exit(c)) => Err(c),
        Err(Stop::Die(c, m)) => {
            put(true, &bb!("kit: ", m, "\n"));
            if json {
                put(false, &bb!("{\"error\": {\"code\": ", json_s(c.as_bytes()), ", \"message\": ", json_s(&m), "}}\n"));
            }
            Err(1)
        }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn left() {
        let us = |s: &str| s.replace('|', "\x1f").into_bytes();
        assert_eq!(far_left("任務 #12 還有：行動 #3 做事（等的時間到了）".as_bytes()), Some(us("12|act|3|做事（等的時間到了）")));
        assert_eq!(far_left("任務 #12 會議 #2 等你回覆：題目".as_bytes()), Some(us("12|meet|2|題目")));
        assert_eq!(far_left("任務 #12 先在 #ch-1 講好分工：kit task meet 12 --close \"誰做什麼\"".as_bytes()), Some(us("12|split|0|ch-1")));
        assert_eq!(far_left("#ch #4 在問分工，回一句：…".as_bytes()), Some(us("4|splitq|0|ch")));
        assert_eq!(far_left("任務 #12 還沒寫：目標、驗收方式（寫：kit task set 12 goal|bounds|verify \"…\"；要做到什麼）".as_bytes()), Some(us("12|brief|0|目標、驗收方式")));
        assert_eq!(far_left("任務 #5 站長問的話還沒回：a（回：kit task say x）b（回：kit task say 5 --kind reply '…'）".as_bytes()), Some(us("5|user|0|a（回：kit task say x）b")));
        assert_eq!(far_left("頻道 #c 站長問的還沒回（訊息 #7）：問（回：kit channel reply c 7 '…'）".as_bytes()), Some(us("c|chan|7|問")));
        assert_eq!(far_left("目標卡 #9 還沒達成：做到（期限 2026-12-10 18:00）".as_bytes()), Some(us("9|goal|0|做到|2026-12-10 18:00")));
        // (#453) 先做: the wait's words back as the fifth part (stopcheck puts 先做 on it again)
        assert_eq!(far_left("先做（等的到了）：任務 #1 還有：行動 #1 x".as_bytes()), None);
        assert_eq!(far_left("先做（等的到了）：任務 #385 還有：行動 #58 裝（等的 #385 行動 47 做完 到了：done，#385 行動 #47：開（等的 ci:x 到了）y）".as_bytes()), Some(us("385|act|58|裝|（等的 #385 行動 47 做完 到了：done，#385 行動 #47：開（等的 ci:x 到了）y）")));
        assert_eq!(far_left("先做（等的到了）：任務 #3 還有：行動 #2 等到 9 點（等的時間到了）".as_bytes()), Some(us("3|act|2|等到 9 點|（等的時間到了）")));
    }
}

#[cfg(test)]
mod cell_tests {
    /// a cell's bare id is this machine's where kit reads a cell, and nowhere else
    #[test]
    fn far_cells_names_this_machine() {
        let go = |a: &str| {
            let v: Vec<Vec<u8>> = a.split('|').map(|x| x.as_bytes().to_vec()).collect();
            String::from_utf8(super::far_cells(&v, b"laptop").join(&b'|')).unwrap()
        };
        for (a, want) in [
            ("task|act|7|t3 看一下|--agent|t10v", "task|act|7|t3 看一下|--agent|laptop/t10v"),
            ("task|say|7|--to|t4,box/t2,boss|t3", "task|say|7|--to|laptop/t4,box/t2,boss|t3"),
            ("task|act|7|1|--wait|ask:t4", "task|act|7|1|--wait|ask:laptop/t4"),
            ("task|act|7|1|--wait|ask:t2fix", "task|act|7|1|--wait|ask:t2fix"),
            ("task|act|7|1|--wait|act:#5", "task|act|7|1|--wait|act:#5"),
            ("task|set|7|claude|t4|--model|opus", "task|set|7|claude|laptop/t4|--model|opus"),
            ("task|set|7|why|t4", "task|set|7|why|t4"),
            ("task|meet|7|--with|t4,t5", "task|meet|7|--with|laptop/t4,laptop/t5"),
            ("task|say|7|--|--to|t4", "task|say|7|--|--to|t4"),
        ] {
            assert_eq!(go(a), want);
        }
    }
}
