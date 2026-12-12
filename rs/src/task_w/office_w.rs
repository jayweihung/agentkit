//! kit office say, report, metrics (#291): unix/kit's cmd_office for them, the same lines, files, hc messages and words. The
//! cards on another machine (tasks=): kit office there (task_far), as bash forwards it. Not done here (3, nothing written or
//! said): a report's text bash reads in its own way.

use super::*;
use crate::awk;

use crate::office::OUSE;
const REPORT_MAX: usize = 16000;

fn ousage<T>() -> R<T> {
    die("usage", OUSE.as_bytes().to_vec())
}

/// kit office SUB ARGS (say, report, metrics): its exit code; 3: not done here (nothing written or said)
pub fn main(sub: &[u8], args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    let pre = args.iter().take_while(|a| a.as_slice() != b"--");
    let json = pre.clone().any(|a| a == b"--json");
    let raw = sub == b"metrics" && pre.clone().any(|a| a == b"--raw");
    if env("KIT_RS_PID").is_empty() {
        std::env::set_var("KIT_RS_PID", crate::os::parent_id().to_string()); // (unix/kit's $$)
    }
    if sh.here_tab().is_none() {
        use crate::os::OsStrExt;
        std::env::set_var("KIT_RS_TOP", std::ffi::OsStr::from_bytes(&crate::hook::top_of_parents()));
    }
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    r.json = json;
    crate::sh::json_out(json);
    let res = if !raw && env("KIT_TASKS_HERE").is_empty() && !sh.office_get("tasks").is_empty() {
        far(&mut r, sub, args)
    } else {
        local(&mut r, sub, args)
    };
    match res {
        Ok(()) => 0,
        Err(Stop::Bail(c)) => fallback(c),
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

/// the cards (and the supervisor) on another machine: --file read here, --tab t3 as <this machine>/t3 there
fn far(r: &mut Run, sub: &[u8], args: &[B]) -> R<()> {
    let mut fw: Vec<B> = vec![b"office".to_vec(), sub.to_vec()];
    let mut fl: Option<B> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_slice() {
            b"--file" => {
                let Some(f) = args.get(i + 1) else { return ousage() };
                let pt = p(f);
                if std::fs::File::open(&pt).is_err() {
                    return die("not_found", bb!("讀不到 ", f));
                }
                let Ok(mut x) = std::fs::read(&pt) else { return odd_file(f) }; // (a folder: cat's own words)
                if x.contains(&0) && !cfg!(windows) {
                    return Err(Stop::Bail("report-odd"));
                }
                while x.last() == Some(&b'\n') || (cfg!(windows) && x.last() == Some(&b'\r')) {
                    x.pop(); // (Windows: kit.ps1's TrimEnd("`r", "`n"))
                }
                fl = Some(if x.is_empty() { b" ".to_vec() } else { x });
                i += 2;
            }
            b"--tab" => {
                let Some(x) = args.get(i + 1) else { return ousage() };
                let x = if far_tab(x) { x.clone() } else { bb!(r.sh.office_get("machine"), "/", x) };
                fw.push(b"--tab".to_vec());
                fw.push(x);
                i += 2;
            }
            b"--" => {
                fw.extend_from_slice(&args[i..]);
                break;
            }
            _ => {
                fw.push(args[i].clone());
                i += 1;
            }
        }
    }
    if let Some(f) = fl {
        if fw[2..].iter().any(|a| a != b"--json") {
            return ousage(); // (--file and words: usage, as here)
        }
        fw.push(b"--".to_vec());
        fw.push(f);
    }
    let o = r.task_far(&fw, None)?;
    if !o.is_empty() {
        put(false, &bb!(o, "\n"));
    }
    Ok(())
}

fn local(r: &mut Run, sub: &[u8], args: &[B]) -> R<()> {
    let (mut ch, mut tb, mut fl, mut w) = (B::new(), B::new(), None::<B>, B::new());
    let (mut bown, mut days, mut raw) = (false, 7i64, false);
    let mut i = 0;
    let need = |i: usize| if i + 1 < args.len() { Ok(args[i + 1].clone()) } else { ousage() };
    let add = |w: &mut B, a: &[u8]| {
        if !w.is_empty() {
            w.push(b' ');
        }
        w.extend_from_slice(a);
    };
    while i < args.len() {
        let a = args[i].as_slice();
        match (sub, a) {
            (_, b"--json") => {}
            (b"metrics", b"--raw") => raw = true,
            (b"say", b"--by-owner") => bown = true,
            (b"metrics", b"--days") => {
                let v = need(i)?;
                let ok = match v.len() {
                    1 => (b'1'..=b'9').contains(&v[0]),
                    2 => (b'1'..=b'9').contains(&v[0]) && v[1].is_ascii_digit(),
                    3 => digits(&v) && (b'1'..=b'3').contains(&v[0]) && n10(&v) <= 365 && !(v[0] == b'3' && v[1] == b'6' && v[2] > b'5'),
                    _ => false,
                };
                if !ok {
                    return die("usage", bb!("--days 只能是 1 到 365：", v));
                }
                days = n10(&v);
                i += 1;
            }
            (b"say", b"--tab") => {
                tb = need(i)?;
                i += 1;
            }
            (b"report", b"--file") => {
                fl = Some(need(i)?);
                i += 1;
            }
            (b"say", b"--channel") => {
                ch = need(i)?;
                i += 1;
            }
            (b"say" | b"report", b"--") => {
                if i + 1 < args.len() {
                    add(&mut w, &args[i + 1..].join(&b' '));
                }
                break;
            }
            (_, x) if x.starts_with(b"-") => return ousage(),
            (b"say" | b"report", x) => add(&mut w, x),
            _ => return ousage(),
        }
        i += 1;
    }
    match sub {
        b"say" => say(r, &w, &ch, &tb, bown),
        b"report" => report(r, &w, fl),
        _ => metrics(r, days, raw),
    }
}

/// office_dup TITLE TAB : the card opened with the same sentence, not done or done in the last 30 minutes (TAB: said from that tab
/// too), the newest
fn office_dup(r: &Run, ti: &[u8], tb: &[u8]) -> Option<B> {
    let now = r.sh.now();
    let mut best = 0f64;
    for (id, d) in cards(&r.td) {
        let (mut t, mut dn, mut fr) = (false, 0f64, tb.is_empty());
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            match f[1] {
                b"new" => t = f[4] == ti,
                b"from" if f[3] == tb => fr = true,
                _ => {}
            }
            if f[1] == b"done" || (f[1] == b"set" && fd(&f, 5) == b"state" && f[4] == b"done") {
                dn = awk::num(f[0]);
            }
            if f[1] == b"set" && fd(&f, 5) == b"state" && f[4] != b"done" {
                dn = 0.0;
            }
        }
        let x = awk::num(&id);
        if t && fr && (dn == 0.0 || (now as f64) - dn < 1800.0) && x > best {
            best = x;
        }
    }
    (best > 0.0).then(|| n(awk::fmt(best)))
}

/// "$TASK_DIR"/[0-9]*.tsv : (its name without .tsv, its bytes), by name; the empty ones left out (awk sees no line of them)
fn cards(td: &std::path::Path) -> Vec<(B, B)> {
    let mut v: Vec<B> = std::fs::read_dir(td)
        .map(|it| it.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|x| x.first().is_some_and(|c| c.is_ascii_digit()) && x.ends_with(b".tsv")).collect())
        .unwrap_or_default();
    v.sort();
    v.into_iter().filter_map(|f| std::fs::read(td.join(p(&f))).ok().filter(|d| !d.is_empty()).map(|d| (f[..f.len() - 4].to_vec(), d))).collect()
}

fn say(r: &mut Run, w: &[u8], ch: &[u8], tb: &[u8], bown: bool) -> R<()> {
    if w.iter().all(|&c| matches!(c, b' ' | b'\t' | b'\r' | b'\n')) {
        return ousage();
    }
    let (x, _) = r.task_text(w, PEND_MAX, false)?;
    if !ch.is_empty() && !valid_name(ch) {
        return die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", ch));
    }
    let tab_ok = |t: &[u8]| !t.is_empty() && t[0] != b'.' && t[0] != b'-' && t.len() <= 64 && t.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
    if !tb.is_empty() && !far_tab(tb) && !tab_ok(tb) {
        return die("usage", bb!("格子只能是這台的格子編號或 機器/格子：", tb));
    }
    let (ob, ok) = r.sh.boss();
    if !ok {
        return die("usage", bb!("office.conf 的 boss= 只能有小寫英文字母、數字、-：", ob));
    }
    let ti = office_cut(&x, 80);
    if let Some(dn) = office_dup(r, &ti, tb) {
        // the same said again (a relaunch that fails each minute, #94): on that card, no new one, no meeting
        r.tn = dn.clone();
        r.tf = r.td.join(format!("{}.tsv", s(&dn)));
        r.here_tab()?;
        r.add(b"reply", &x, b"", None, b"")?;
        if r.json {
            r.out_json(bb!("{\"id\": ", r.tn, ", \"again\": true, \"from\": ", json_or_null(tb), "}"));
        } else {
            r.say(bb!("記在任務 #", r.tn, "（同一句話，卡還開著或 30 分鐘內才收），沒開新卡"));
        }
        return Ok(());
    }
    let tc = if ch.is_empty() { r.task_chan() } else { ch.to_vec() };
    r.here_tab()?;
    r.task_make(&ti, &tc)?;
    if bown {
        r.add(b"set", b"1", b"byowner", None, b"")?;
    }
    r.add(b"reply", &x, b"", None, b"")?;
    if !tb.is_empty() {
        // 開成任務 from a tab: that tab took it (the card's tabs)
        let ag = if far_tab(tb) { B::new() } else { r.sh.tab_get(tb, b"agent") };
        r.add(b"from", b"", b"", Some((&ag, tb)), b"")?;
    }
    let mut sent = false;
    let t = r.sh.agent_tab(&ob);
    if let Some(t) = &t {
        r.notice(&bb!("交給主管 ", ob, "（", t, "）"), &ob)?;
        let xe: &[u8] = if x.ends_with("。".as_bytes()) || x.ends_with("！".as_bytes()) || x.ends_with("？".as_bytes()) { b"" } else { "。".as_bytes() };
        let tg = if tc.is_empty() { B::new() } else { bb!(tc, " #") };
        let tn = r.tn.clone();
        let msg = bb!("[#", tg, tn, "] 新的一句話：", x, xe, "照辦公室流程：問清楚（kit pending add --task ", tn, " --choice …）、寫目標和怎麼驗（kit task set ", tn, " goal|verify …）、拆行動派工（kit task act ", tn, " … --agent …；kit task say ", tn, " --to …）。");
        let nl = r.data().iter().filter(|&&c| c == b'\n').count();
        let key = bb!("task:", tn, ":", n(r.tt), ":", n(nl));
        // (#305: typed now, even while it works)
        sent = r.hc_here() && r.sh.tell_tier("now", t, &msg, Some(&key), None);
        if !sent {
            r.warn(bb!("沒送到 ", t, "（已經記在任務 #", tn, " 了）"));
        }
    } else {
        r.notice("還沒有主管格（office.conf 的 boss=）".as_bytes(), b"")?;
    }
    if r.json {
        r.out_json(bb!("{\"id\": ", r.tn, ", \"boss\": ", json_s(&ob), ", \"tab\": ", json_or_null(t.as_deref().unwrap_or(b"")), ", \"sent\": ", if sent { "true" } else { "false" }, ", \"from\": ", json_or_null(tb), "}"));
    } else {
        r.say(bb!("開了任務 #", r.tn, "：", ti));
        match &t {
            Some(t) => r.say(bb!("交給主管 ", ob, "（", t, "）", if sent { "，送到了" } else { "，沒送到" })),
            None => r.say("還沒有主管格（office.conf 的 boss=）".as_bytes().to_vec()),
        }
    }
    Ok(())
}

/// sed 's/[[:space:]]*$//' on each line (Some: none of them ends in a space past ASCII, which bash's locale may take)
/// --file a folder: bash's cat says it its way (3); Windows: as kit.ps1's Test-Path -PathType Leaf, not found
fn odd_file<T>(f: &[u8]) -> R<T> {
    if cfg!(windows) {
        die("not_found", bb!("讀不到 ", f))
    } else {
        Err(Stop::Bail("report-odd"))
    }
}
/// Windows (kit.ps1's): each line's end trimmed of white space, Unicode's too (.NET's TrimEnd), the blank lines at the end off
fn trim_win(w: &[u8]) -> B {
    let x = String::from_utf8_lossy(w);
    x.split('\n').map(str::trim_end).collect::<Vec<_>>().join("\n").trim_end_matches('\n').as_bytes().to_vec()
}
fn trim_lines(w: &[u8]) -> Option<B> {
    let mut o = B::new();
    for (k, l) in w.split(|&c| c == b'\n').enumerate() {
        if k > 0 {
            o.push(b'\n');
        }
        let e = l.len() - l.iter().rev().take_while(|c| matches!(c, b' ' | b'\t' | b'\x0b' | b'\x0c' | b'\r')).count();
        if String::from_utf8_lossy(&l[..e]).chars().next_back().is_some_and(|c| !c.is_ascii() && (c.is_whitespace() || c == '\u{a0}' || c == '\u{fffd}')) {
            return None;
        }
        o.extend_from_slice(&l[..e]);
    }
    while o.last() == Some(&b'\n') {
        o.pop();
    }
    Some(o)
}

/// IFS=TAB read -r A B C (tab is IFS white space: runs of it one, at the ends none)
fn read3(l: &[u8]) -> [B; 3] {
    let mut o: [B; 3] = Default::default();
    let mut s = &l[l.iter().take_while(|&&c| c == b'\t').count()..];
    for (k, x) in o.iter_mut().enumerate() {
        if k == 2 {
            let e = s.len() - s.iter().rev().take_while(|&&c| c == b'\t').count();
            *x = s[..e].to_vec();
            break;
        }
        let e = s.iter().position(|&c| c == b'\t').unwrap_or(s.len());
        *x = s[..e].to_vec();
        s = &s[e..];
        s = &s[s.iter().take_while(|&&c| c == b'\t').count()..];
    }
    o
}
/// IFS=TAB read -r N K X Y W (as read3, five)
fn read5(l: &[u8]) -> [B; 5] {
    let mut o: [B; 5] = Default::default();
    let mut s = &l[l.iter().take_while(|&&c| c == b'\t').count()..];
    for (k, x) in o.iter_mut().enumerate() {
        if k == 4 {
            let e = s.len() - s.iter().rev().take_while(|&&c| c == b'\t').count();
            *x = s[..e].to_vec();
            break;
        }
        let e = s.iter().position(|&c| c == b'\t').unwrap_or(s.len());
        *x = s[..e].to_vec();
        s = &s[e..];
        s = &s[s.iter().take_while(|&&c| c == b'\t').count()..];
    }
    o
}

fn report(r: &mut Run, w: &[u8], fl: Option<B>) -> R<()> {
    let f = r.td.join("report.txt");
    if fl.is_some() || !w.is_empty() {
        // write: line 1 "time TAB agent TAB tab", then the text
        if fl.is_some() && !w.is_empty() {
            return ousage();
        }
        let mut w = w.to_vec();
        if let Some(fl) = &fl {
            if std::fs::File::open(p(fl)).is_err() {
                return die("not_found", bb!("讀不到 ", fl));
            }
            let Ok(x) = std::fs::read(p(fl)) else { return odd_file(fl) };
            if x.contains(&0) && !cfg!(windows) {
                return Err(Stop::Bail("report-odd"));
            }
            w = x;
        }
        w.retain(|&c| c != b'\r');
        while w.last() == Some(&b'\n') {
            w.pop();
        }
        let w = if cfg!(windows) { trim_win(&w) } else { trim_lines(&w).ok_or(Stop::Bail("report-odd"))? };
        if w.iter().all(|&c| matches!(c, b' ' | b'\n' | b'\t')) {
            return ousage();
        }
        if w.len() > REPORT_MAX {
            return die("too-long", bb!("早報太長（最多 ", n(REPORT_MAX), " bytes）"));
        }
        let _ = std::fs::create_dir_all(&r.td);
        r.here_tab()?;
        let tmp = r.td.join("report.txt.tmp");
        let ok = std::fs::write(&tmp, bb!(n(r.sh.now()), "\t", r.hagent, "\t", r.htab, "\n", w, "\n")).is_ok() && std::fs::rename(&tmp, &f).is_ok();
        if !ok {
            return die("no-write", bb!("寫不進 ", pb(&f)));
        }
        if !r.json {
            r.say("早報記下了（kit office report 看）".as_bytes().to_vec());
            return Ok(());
        }
    }
    super::metrics::metrics_take(r);
    let k = super::metrics::metrics_show(r, "line", 7)?;
    let x = commit_rate(r);
    let j = split_rate(r);
    let dl = drop_list(r);
    let d = std::fs::read(&f).unwrap_or_default();
    let (a, ag, t) = if d.is_empty() {
        (B::new(), B::new(), B::new())
    } else {
        let [mut a, ag, t] = read3(lines(&d).next().unwrap_or(b""));
        if !digits(&a) {
            a = b"0".to_vec();
        }
        (a, ag, t)
    };
    let rest = || -> B {
        let i = d.iter().position(|&c| c == b'\n').map_or(d.len(), |i| i + 1);
        d[i..].to_vec()
    };
    let x3: Vec<Vec<&[u8]>> = lines(&x).map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>()).filter(|f| f.len() == 3).collect();
    let ai = |v: &[u8]| n(awk::int(awk::num(v)) as i64);
    if r.json {
        let mut cm = B::new();
        for (k, f) in x3.iter().enumerate() {
            cm.extend_from_slice(&bb!(if k > 0 { ", " } else { "" }, "{\"repo\": \"", f[0], "\", \"task\": ", ai(f[1]), ", \"all\": ", ai(f[2]), "}"));
        }
        let sp = match &j {
            Some((y, nn)) => bb!("{\"talked\": ", n(*y), ", \"all\": ", n(*nn), "}"),
            None => b"null".to_vec(),
        };
        let mut dr = B::new();
        for l in lines(&dl) {
            let [nn, kk, x, y, w] = read5(l);
            if nn.is_empty() {
                continue;
            }
            dr.extend_from_slice(&bb!(if dr.is_empty() { "" } else { ", " }, "{\"id\": ", nn, ", \"k\": ", kk, ", \"text\": ", json_s(&x), ", \"why\": ", json_s(&y), ", \"by\": ", json_s(&w), "}"));
        }
        let mut tx = rest();
        while tx.last() == Some(&b'\n') {
            tx.pop();
        }
        r.out_json(bb!(
            "{\"at\": ",
            if a.is_empty() { b"null".to_vec() } else { bb!(a, "000") },
            ", \"agent\": ",
            json_or_null(&ag),
            ", \"tab\": ",
            json_or_null(&t),
            ", \"text\": ",
            if a.is_empty() { b"null".to_vec() } else { json_s(&tx) },
            ", \"commits\": [",
            cm,
            "], \"split\": ",
            sp,
            ", \"metrics\": ",
            json_or_null(&k),
            ", \"dropped\": [",
            dr,
            "]}"
        ));
        return Ok(());
    }
    let mut o = B::new();
    if !a.is_empty() {
        let who = bb!(if ag.is_empty() { B::new() } else { bb!("，", ag) }, if t.is_empty() { B::new() } else { bb!(" ", t) });
        o.extend_from_slice(&bb!("早報（", super::patrol::note_ago(r.sh.now(), &a), who, "）\n", rest()));
    } else {
        o.extend_from_slice("（還沒有早報）\n".as_bytes());
    }
    if !x.is_empty() {
        let mut c = B::new();
        for (k, f) in x3.iter().enumerate() {
            c.extend_from_slice(&bb!(if k > 0 { "、" } else { "" }, f[0], " ", ai(f[1]), "/", ai(f[2])));
        }
        o.extend_from_slice(&bb!("昨天的 commit 有對到任務卡：", c, "\n"));
    }
    if let Some((y, nn)) = j {
        o.extend_from_slice(&bb!("昨天開工的卡有講分工：", n(y), "/", n(nn), "\n"));
    }
    if !dl.is_empty() {
        o.extend_from_slice("昨天收掉沒做的行動（原因合不合理，不合理就重開）：\n".as_bytes());
        for l in lines(&dl) {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            if l.is_empty() || f.len() < 4 {
                continue;
            }
            o.extend_from_slice(&bb!("  #", f[0], " 行動 ", f[1], "：", f[2], "（", fd(&f, 4), " 收的；", f[3], "）\n"));
        }
    }
    if !k.is_empty() {
        o.extend_from_slice(&bb!(k, "\n"));
    }
    put(false, &o);
    Ok(())
}

/// today's midnight here (date '+%s %H %M %S'; shortcut: the day DST changes it is an hour off, as bash's)
fn midnight() -> i64 {
    super::metrics::metric_day().1
}

/// commit_rate : "repo TAB with Task TAB all" of yesterday's commits in each channel repo here, worked out once a day
/// ($TASK_DIR/commits-<day>.tsv)
fn commit_rate(r: &Run) -> B {
    let y = super::metrics::metric_day().0;
    if y.is_empty() {
        return B::new();
    }
    let f = r.td.join(format!("commits-{}.tsv", s(&y)));
    if !f.is_file() {
        let t = date(&["+%Y-%m-%d"]).unwrap_or_default();
        let _ = std::fs::create_dir_all(&r.td);
        let mut o = B::new();
        let mut seen: Vec<B> = Vec::new();
        for (rp, d) in super::metrics::commit_repos(r.sh) {
            let g = Command::new("git")
                .arg("-C")
                .arg(p(&d))
                .args(["log", "--all", "--no-merges", &format!("--since={} 00:00", s(&y)), &format!("--until={t} 00:00"), "--format=%x01%B"])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output()
                .map(|o| o.stdout)
                .unwrap_or_default();
            let (mut a, mut nn, mut sd) = (0, 0, false);
            for l in lines(&g) {
                if l.first() == Some(&1) {
                    a += 1;
                    sd = false;
                }
                if !sd && task_rule(l) {
                    nn += 1;
                    sd = true;
                }
            }
            if !seen.contains(&rp) {
                o.extend_from_slice(&bb!(rp, "\t", n(nn), "\t", n(a), "\n"));
                seen.push(rp);
            }
        }
        let tmp = r.td.join(format!("commits-{}.tsv.{}", s(&y), std::process::id()));
        if std::fs::write(&tmp, &o).is_ok() {
            let _ = std::fs::rename(&tmp, &f);
        }
        for e in std::fs::read_dir(&r.td).into_iter().flatten().flatten() {
            let nm = e.file_name().into_encoded_bytes();
            let old = nm.starts_with(b"commits-") && (8..nm.len()).any(|i| nm[i..].starts_with(b".tsv.") && nm.get(i + 5).is_some_and(|c| c.is_ascii_digit()));
            if old {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let mut d = std::fs::read(&f).unwrap_or_default();
    while d.last() == Some(&b'\n') {
        d.pop();
    }
    d
}
/// /^Task:[ \t]*#?[0-9]+[ \t]*$/
fn task_rule(l: &[u8]) -> bool {
    let Some(x) = l.strip_prefix(b"Task:") else { return false };
    let x = &x[x.iter().take_while(|&&c| c == b' ' || c == b'\t').count()..];
    let x = x.strip_prefix(b"#").unwrap_or(x);
    let k = x.iter().take_while(|c| c.is_ascii_digit()).count();
    k > 0 && x[k..].iter().all(|&c| c == b' ' || c == b'\t')
}

/// split_rate : (talked, all) of yesterday's split-work meetings (none: no such meeting)
fn split_rate(r: &Run) -> Option<(i64, i64)> {
    let t1 = midnight() as f64;
    let (a, b) = (t1 - 86400.0, t1);
    let (mut y, mut nn) = (0i64, 0i64);
    for (_, d) in cards(&r.td) {
        let mut k = 0i64;
        let mut m: Vec<(i64, B)> = Vec::new();
        let mut e: Vec<i64> = Vec::new();
        let mut dn: Vec<i64> = Vec::new();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            let t = awk::num(f[0]);
            match f[1] {
                b"meet" => {
                    k += 1;
                    if f[4] == "分工".as_bytes() && t >= a && t < b {
                        m.push((k, bb!(",", fd(&f, 5), ",")));
                    }
                }
                b"meetend" => {
                    let v = awk::num(fd(&f, 5));
                    if v == v.trunc() {
                        e.push(v as i64);
                    }
                }
                b"reply" | b"act" if !f[4].starts_with("巡邏：".as_bytes()) => {
                    for (j, mj) in &m {
                        let hit = (!f[2].is_empty() && has(mj, &bb!(",", f[2], ","))) || (!f[3].is_empty() && has(mj, &bb!(",", f[3], ",")));
                        if !e.contains(j) && hit && !dn.contains(j) {
                            dn.push(*j);
                        }
                    }
                }
                _ => {}
            }
        }
        nn += m.len() as i64;
        y += dn.len() as i64;
    }
    (nn > 0).then_some((y, nn))
}

/// drop_list : yesterday's dropped actions (at most 10): "N TAB K TAB action TAB reason TAB who"
fn drop_list(r: &Run) -> B {
    let t1 = midnight() as f64;
    let (a, b) = (t1 - 86400.0, t1);
    let mut o = B::new();
    let mut m = 0;
    for (id, d) in cards(&r.td) {
        let mut acts: Vec<B> = Vec::new();
        for l in lines(&d) {
            let (f, ok) = fields(l);
            if !ok {
                continue;
            }
            if f[1] == b"act" {
                acts.push(f[4].to_vec());
                continue;
            }
            let t = awk::num(f[0]);
            if f[1] == b"actdone" && fd(&f, 6).starts_with("不做：".as_bytes()) && t >= a && t < b {
                m += 1;
                if m > 10 {
                    continue;
                }
                let kk = awk::num(fd(&f, 5));
                let ax = if kk >= 1.0 && kk == kk.trunc() { acts.get(kk as usize - 1).cloned().unwrap_or_default() } else { B::new() };
                let by = if f[2].is_empty() { f[3] } else { f[2] };
                o.extend_from_slice(&bb!(id, "\t", fd(&f, 5), "\t", ax, "\t", &fd(&f, 6)[9..], "\t", by, "\n"));
            }
        }
    }
    while o.last() == Some(&b'\n') {
        o.pop();
    }
    o
}

fn metrics(r: &mut Run, days: i64, raw: bool) -> R<()> {
    if raw {
        put(r.json, &super::metrics::metric_raw_here(r.sh)); // (--json: bash's json_mode has its stdout on stderr)
        return Ok(());
    }
    super::metrics::metrics_take(r);
    if r.json {
        let x = super::metrics::metrics_show(r, "json", days)?;
        let x = x.strip_suffix(b"}").unwrap_or(&x);
        r.out_json(bb!(x, ", \"goals\": [", super::metrics::goals_show(r, true), "]}"));
    } else {
        let g = super::metrics::goals_show(r, false);
        let m = super::metrics::metrics_show(r, "text", days)?;
        put(false, &bb!(g, m, "\n"));
    }
    Ok(())
}

#[cfg(test)]
mod t {
    #[test]
    fn trim_win_as_kit_ps1() {
        assert_eq!(super::trim_win("早報 \u{3000}\n第二行\t\u{a0}\n\n".as_bytes()), "早報\n第二行".as_bytes());
    }
}
