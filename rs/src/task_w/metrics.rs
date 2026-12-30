//! kit office patrol's (and report's, metrics') numbers (#291): metrics_take once a day (yesterday's metric_raw, metric_items,
//! metric_cards into metric_rows, office-metrics.tsv; then metric_mend) and goals_check (the goal numbers office.conf's goals=
//! points at, at most once in 5 minutes; cards opened and closed). The same lines, files, hc calls and words as unix/kit's.

use super::*;
use crate::awk;
use std::collections::{HashMap, HashSet};

const US: u8 = 0x1f;
pub(crate) const METRICS: [&str; 6] = ["commit", "send", "split", "flow", "wait", "ci"];

pub(crate) fn metric_label(m: &str) -> &'static str {
    match m {
        "commit" => "commit 有寫 Task",
        "send" => "hc send 自己標卡",
        "split" => "接卡後有講分工",
        "flow" => "開著的卡沒卡住",
        "wait" => "說在等的行動有 --wait",
        _ => "CI 紅後卡上有討論",
    }
}

/// metric_target of each metric: kit.yaml's targets: METRIC: N (the first source with one; 1 to 100), else 90. A yaml error
/// in machine.yaml or a source's kit.yaml: said each time bash reads it (each metric, each source), on stderr. shortcut: an
/// empty source line ends the list there (bash's cd "": the folder it runs in)
pub(crate) fn metric_targets() -> Vec<i64> {
    let mut ck = crate::check::Ck::from_env();
    let mut v = Vec::new();
    for m in METRICS {
        let ds = ck.src_dirs_pub().unwrap_or_default();
        let mut x: Option<B> = None;
        for d in &ds {
            for l in ck.yget(&bb!(d, "/kit.yaml"), format!("targets.{m}").as_bytes()) {
                if x.is_none() && l.iter().any(|c| !c.is_ascii_whitespace()) {
                    x = Some(l);
                }
            }
        }
        let x = x.unwrap_or_default();
        let ok = matches!(x.len(), 1 | 2) && x[0] != b'0' && digits(&x) || x == b"100";
        v.push(if ok { n10(&x) } else { 90 });
    }
    if !ck.err.is_empty() {
        put(true, &ck.err);
    }
    v
}

/// metric_day : (MDAY yesterday, MB today's midnight) as bash's date gives them
pub(crate) fn metric_day() -> (B, i64) {
    let w: Vec<i64> = date(&["+%s %H %M %S"]).unwrap_or_default().split_whitespace().map(|x| x.parse().unwrap_or(0)).collect();
    let g = |i: usize| w.get(i).copied().unwrap_or(0);
    // shortcut: the day DST changes it is an hour off (as bash's)
    let mb = g(0) - g(1) * 3600 - g(2) * 60 - g(3);
    (yesterday(mb), mb)
}
/// date -v-1d +%Y-%m-%d || date -d yesterday +%Y-%m-%d (Windows: no date there; the day of the second before MB, today's midnight)
pub(crate) fn yesterday(mb: i64) -> B {
    if cfg!(windows) {
        return date(&["-d", &format!("@{}", mb - 1), "+%Y-%m-%d"]).unwrap_or_default().into_bytes();
    }
    date(&["-v-1d", "+%Y-%m-%d"]).or_else(|| date(&["-d", "yesterday", "+%Y-%m-%d"])).unwrap_or_default().into_bytes()
}

/// task_ids : the cards' numbers, newest first
fn task_ids(td: &std::path::Path) -> Vec<B> {
    let mut v: Vec<B> = crate::nf::read_dir(td)
        .map(|it| it.flatten().filter_map(|e| e.file_name().into_encoded_bytes().strip_suffix(b".tsv").map(|x| x.to_vec())).filter(|x| digits(x) && x[0] != b'0').collect())
        .unwrap_or_default();
    v.sort_by(|a, b| awk::num(b).partial_cmp(&awk::num(a)).unwrap_or(std::cmp::Ordering::Equal).then(b.cmp(a)));
    v
}

/// metric_raw on the cards' machine: "commit TAB sha TAB 1|0 TAB tab" each commit yesterday in the channel repos here, "send TAB tab
/// TAB own TAB auto TAB deny" each tab's hc messages yesterday (office-sends.tsv)
fn metric_raw(sh: &Sh, mday: &[u8], mb: i64) -> B {
    let mut all = B::new();
    for (_, d) in commit_repos(sh) {
        let today = date(&["+%Y-%m-%d"]).unwrap_or_default();
        let o = Command::new("git")
            .arg("-C")
            .arg(p(&d))
            .args(["log", "--all", "--no-merges", &format!("--since={} 00:00", s(mday)), &format!("--until={today} 00:00"), "--format=%x01%H%n%B"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        if let Ok(o) = o {
            all.extend_from_slice(&o.stdout);
        }
    }
    let mut o = B::new();
    let mut sh_seen = HashSet::new();
    for rec in all.split(|&c| c == 1) {
        if rec.iter().all(|c| c.is_ascii_whitespace()) {
            continue;
        }
        let l: Vec<&[u8]> = rec.split(|&c| c == b'\n').collect();
        let (mut kk, mut g) = (0, B::new());
        for x in &l[1..] {
            if task_line(x) {
                kk = 1;
            } else if let Some(r) = x.strip_prefix(b"Herdr:") {
                let r = &r[r.iter().take_while(|&&c| c == b' ' || c == b'\t').count()..];
                if !r.is_empty() {
                    let e = r.len() - r.iter().rev().take_while(|&&c| c == b' ' || c == b'\t' || c == b'\r').count();
                    g = r[..e].to_vec();
                }
            }
        }
        if sh_seen.insert(l[0].to_vec()) {
            o.extend_from_slice(&bb!("commit\t", l[0], "\t", n(kk), "\t", g, "\n"));
        }
    }
    // shortcut: a time field that is not a number is left out (awk would compare it as a string)
    let d = crate::nf::read(sh.conf.join("office-sends.tsv")).unwrap_or_default();
    let (a, b) = ((mb - 86400) as f64, mb as f64);
    let mut ord: Vec<B> = Vec::new();
    let mut c: HashMap<(B, B), i64> = HashMap::new();
    for l in lines(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let t = fd(&f, 0);
        if !awk_numeric(t) || awk::num(t) < a || awk::num(t) >= b || fd(&f, 1).is_empty() {
            continue;
        }
        if !ord.iter().any(|x| x == fd(&f, 1)) {
            ord.push(fd(&f, 1).to_vec());
        }
        *c.entry((fd(&f, 1).to_vec(), fd(&f, 2).to_vec())).or_default() += 1;
    }
    for t in ord {
        let g = |k: &str| c.get(&(t.clone(), k.as_bytes().to_vec())).copied().unwrap_or(0);
        o.extend_from_slice(&bb!("send\t", t, "\t", n(g("own")), "\t", n(g("auto")), "\t", n(g("deny")), "\n"));
    }
    o
}
/// a field awk takes for a number (leading, trailing blanks; a sign; digits; one dot; an exponent)
fn awk_numeric(t: &[u8]) -> bool {
    let t = std::str::from_utf8(t).unwrap_or("x").trim_matches(|c| c == ' ' || c == '\t');
    !t.is_empty() && t.parse::<f64>().is_ok() && !t.contains(|c: char| c.is_ascii_alphabetic() && c != 'e' && c != 'E')
}
/// /^Task:[ \t]*#?[0-9]+[ \t\r]*$/
fn task_line(x: &[u8]) -> bool {
    let Some(r) = x.strip_prefix(b"Task:") else { return false };
    let r = &r[r.iter().take_while(|&&c| c == b' ' || c == b'\t').count()..];
    let r = r.strip_prefix(b"#").unwrap_or(r);
    let d = r.iter().take_while(|c| c.is_ascii_digit()).count();
    d > 0 && r[d..].iter().all(|&c| c == b' ' || c == b'\t' || c == b'\r')
}

/// metric_items MACHINE PREFIX : metric_raw's lines (another machine's: checked, not trusted) as metric_rows' items
fn metric_items(raw: &[u8], m: &[u8], pf: &[u8]) -> B {
    let mut o = B::new();
    let ok = |s: &[u8], extra: &[u8]| s.iter().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    for l in lines(raw) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if fd(&f, 0) == b"commit" && f.len() == 4 && matches!(f[1].len(), 40 | 64) && f[1].iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c)) && matches!(f[2], b"0" | b"1") && f[3].len() <= 80 && ok(f[3], b"._/-") {
            o.extend_from_slice(&bb!("commit@", m, "\t", f[2], "\t1\t", f[3], "\ncommit\t", f[2], "\t1\t", f[3], "\t", f[1], "\n"));
        }
        if fd(&f, 0) == b"send" && f.len() == 5 && !f[1].is_empty() && f[1].len() <= 64 && ok(f[1], b"._-") && f[2..].iter().all(|x| digits(x) || x.is_empty()) && f[2..].iter().all(|x| x.len() < 7) {
            let v = |x: &[u8]| awk::num(x) as i64;
            let (y, a) = (v(f[2]), v(f[2]) + v(f[3]) + v(f[4]));
            o.extend_from_slice(&bb!("send@", m, "\t", n(y), "\t", n(a), "\t", pf, f[1], "\nsend\t", n(y), "\t", n(a), "\t", pf, f[1], "\n"));
        }
    }
    o
}

/// metric_cards : "metric TAB yes TAB 1 TAB who" each take/new by a tab yesterday (split), CI red yesterday (ci), open card (flow), open action that waits (wait)
fn metric_cards(k: &crate::Kit, mb: i64) -> B {
    let dw = crate::office::down_win(k);
    let dw = String::from_utf8_lossy(&dw).into_owned();
    let down = dw.split_once('\t').map(|(a, b)| (awk::num(a.as_bytes()), awk::num(b.as_bytes())));
    let pt = crate::card::Patrol { idle: 7200.0, actidle: 1800.0, evs: bb!(",", crate::office::event_kinds(k)), down, stall: crate::office::stall_wins(k), mine: false };
    let mut st = b",".to_vec();
    for l in lines(&k.task_patrol(&pt)) {
        let f: Vec<&[u8]> = l.split(|&c| c == US).collect();
        if !fd(&f, 0).is_empty() && !matches!(fd(&f, 1), b"timeup" | b"unwired" | b"splitx" | b"assigned" | b"repeat" | b"held" | b"jaywait") {
            st.extend_from_slice(&bb!(fd(&f, 0), ","));
        }
    }
    let td = k.task_dir();
    let (a, b) = ((mb - 86400) as f64, mb as f64);
    let mut o = B::new();
    for id in task_ids(&td) {
        let d = crate::nf::read(td.join(format!("{}.tsv", s(&id)))).unwrap_or_default();
        let rows: Vec<Vec<&[u8]>> = lines(&d).map(|l| l.split(|&c| c == b'\t').collect::<Vec<_>>()).filter(|f| f.len() >= 5 && digits(f[0])).collect();
        if rows.is_empty() {
            continue;
        }
        let (kk, aa, bb_, x, e) = (|i: usize| fd(&rows[i], 1), |i: usize| fd(&rows[i], 2), |i: usize| fd(&rows[i], 3), |i: usize| fd(&rows[i], 4), |i: usize| fd(&rows[i], 5));
        let talk = |j: usize| (matches!(kk(j), b"reply" | b"fyi" | b"act") || kk(j) == b"meet" && x(j) != "分工".as_bytes() || kk(j) == b"meetend" && x(j) != "沒人回，照原計畫".as_bytes()) && !(aa(j).is_empty() && bb_(j).is_empty()) && !x(j).starts_with("巡邏：".as_bytes());
        let after = |i: usize| if (i + 1..rows.len()).any(talk) { "1" } else { "0" };
        let (mut dn, mut cs, mut dd, mut ww, mut ss) = (false, Vec::new(), HashSet::new(), HashSet::new(), HashSet::new());
        for i in 0..rows.len() {
            if kk(i) == b"done" {
                dn = true;
            } else if kk(i) == b"set" && e(i) == b"state" {
                dn = x(i) == b"done";
            } else if kk(i) == b"act" {
                cs.push(i);
            } else if kk(i) == b"actdone" {
                dd.insert(awk::num(e(i)) as i64);
            } else if kk(i) == b"wait" {
                if let Some(p) = e(i).iter().position(|&c| c == b'|') {
                    ww.insert(awk::num(&e(i)[..p]) as i64);
                }
            }
            let t = awk::num(fd(&rows[i], 0));
            if t < a || t >= b {
                continue;
            }
            if kk(i) == b"take" && !(aa(i).is_empty() && bb_(i).is_empty()) || kk(i) == b"new" && !bb_(i).is_empty() {
                let w = if bb_(i).is_empty() { aa(i) } else { bb_(i) };
                if ss.insert(w.to_vec()) {
                    o.extend_from_slice(&bb!("split\t", after(i), "\t1\t", w, "\n"));
                }
            } else if kk(i) == b"notice" && x(i).starts_with("事件：ci ".as_bytes()) && index_of(x(i), " 紅".as_bytes()).is_some() || kk(i) == b"set" && e(i) == b"event" && x(i).starts_with(b"ci:") {
                o.extend_from_slice(&bb!("ci\t", after(i), "\t1\t#", id, "\n"));
            }
        }
        if dn {
            continue;
        }
        o.extend_from_slice(&bb!("flow\t", if index_of(&st, &bb!(",", id, ",")).is_some() { "0" } else { "1" }, "\t1\t#", id, "\n"));
        for (j0, &i) in cs.iter().enumerate() {
            let j = j0 as i64 + 1;
            if dd.contains(&j) {
                continue;
            }
            let lw = x(i).to_ascii_lowercase();
            if ww.contains(&j) || index_of(x(i), "等".as_bytes()).is_some() || index_of(&lw, b"wait").is_some() {
                let w = e(i).iter().position(|&c| c == b'|').map(|p| &e(i)[p + 1..]).unwrap_or(b"");
                let w = if !w.is_empty() { w } else if !bb_(i).is_empty() { bb_(i) } else { aa(i) };
                o.extend_from_slice(&bb!("wait\t", if ww.contains(&j) { "1" } else { "0" }, "\t1\t", w, "\n"));
            }
        }
    }
    o
}

/// metric_rows DAY : items "metric TAB yes TAB all TAB who [TAB sha: counted once]" ("metric TAB -": not reached) as the lines of the day
fn metric_rows(y: &[u8], items: &[u8]) -> B {
    let mut ord: Vec<B> = Vec::new();
    let (mut r, mut nn, mut dd, mut ll, mut mm, mut seen): (HashMap<B, bool>, HashMap<B, f64>, HashMap<B, f64>, HashMap<B, Vec<B>>, HashMap<(B, B), f64>, HashSet<(B, B)>) = Default::default();
    for l in lines(items) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        let m = fd(&f, 0).to_vec();
        if !r.contains_key(&m) {
            ord.push(m.clone());
            r.insert(m.clone(), false);
        }
        if fd(&f, 1) == b"-" {
            r.insert(m, true);
            continue;
        }
        if f.len() >= 5 && !f[4].is_empty() && !seen.insert((m.clone(), f[4].to_vec())) {
            continue;
        }
        let (yv, av) = (awk::num(fd(&f, 1)), awk::num(fd(&f, 2)));
        *nn.entry(m.clone()).or_default() += yv;
        *dd.entry(m.clone()).or_default() += av;
        if av > yv && !fd(&f, 3).is_empty() {
            let key = (m.clone(), fd(&f, 3).to_vec());
            if !mm.contains_key(&key) {
                ll.entry(m.clone()).or_default().push(fd(&f, 3).to_vec());
            }
            *mm.entry(key).or_default() += av - yv;
        }
    }
    let mut o = B::new();
    for m in ord {
        if r[&m] {
            o.extend_from_slice(&bb!(y, "\t", m, "\t-\t-\t-\t沒量到\n"));
            continue;
        }
        let mut w = B::new();
        let mut ws: Vec<Option<B>> = ll.get(&m).cloned().unwrap_or_default().into_iter().map(Some).collect();
        let val = |x: &B| mm.get(&(m.clone(), x.clone())).copied().unwrap_or(0.0);
        for _ in 0..5.min(ws.len()) {
            let mut bx: Option<usize> = None;
            for j in 0..ws.len() {
                if let Some(x) = &ws[j] {
                    if bx.is_none_or(|b| val(x) > val(ws[b].as_ref().unwrap())) {
                        bx = Some(j);
                    }
                }
            }
            let Some(b) = bx else { break };
            let x = ws[b].take().unwrap();
            if !w.is_empty() {
                w.push(b',');
            }
            w.extend_from_slice(&bb!(x, "×", awk::fmt(val(&x))));
        }
        let (nv, dv) = (nn.get(&m).copied().unwrap_or(0.0), dd.get(&m).copied().unwrap_or(0.0));
        let pc = if dv != 0.0 { awk::fmt(awk::int(nv * 100.0 / dv)) } else { "-".into() };
        o.extend_from_slice(&bb!(y, "\t", m, "\t", awk::fmt(nv), "\t", awk::fmt(dv), "\t", pc, "\t", w, "\n"));
    }
    o
}

/// a lock folder left by a kit that died (find -mmin +10): taken away; then made, else another kit has it (false)
pub(super) fn lock(f: &std::path::Path) -> bool {
    let l = PathBuf::from(format!("{}.lock", f.display()));
    if l.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 600) {
        let _ = crate::nf::remove_dir(&l);
    }
    crate::nf::create_dir(&l).is_ok()
}
pub(super) fn unlock(f: &std::path::Path) {
    let _ = crate::nf::remove_dir(format!("{}.lock", f.display()));
}

/// metrics_take (the cards' machine, once a day): yesterday's numbers into office-metrics.tsv, then metric_mend
pub(crate) fn metrics_take(r: &mut Run) {
    let sh = r.sh;
    let f = sh.conf.join("office-metrics.tsv");
    if !sh.office_get("tasks").is_empty() || task_ids(&r.td).is_empty() {
        return;
    }
    let (mday, mb) = metric_day();
    if mday.is_empty() {
        return;
    }
    let old = crate::nf::read(&f).unwrap_or_default();
    if lines(&old).any(|l| l.split(|&c| c == b'\t').next() == Some(&mday[..])) {
        return;
    }
    let it = sh.office_get("improve_task");
    let tg = if digits(&it) && it.len() <= 9 { Some(metric_targets()) } else { None };
    if !lock(&f) {
        return;
    }
    let me = sh.this_machine();
    let mut items = B::new();
    for m in METRICS {
        items.extend_from_slice(&bb!(m, "\t0\t0\t\n"));
    }
    items.extend_from_slice(&bb!("commit@", me, "\t0\t0\t\nsend@", me, "\t0\t0\t\n"));
    items.extend_from_slice(&metric_items(&metric_raw(sh, &mday, mb), &me, b""));
    let k = crate::Kit::from_env();
    let mut ms: Vec<B> = Vec::new();
    for (_, [_, ag, _]) in crate::office::chan_conf(&k) {
        for a in ag.split(|&c| c == b',') {
            if let Some(i) = a.iter().position(|&c| c == b'/') {
                if a[..i].iter().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(c)) {
                    ms.push(a[..i].to_vec());
                }
            }
        }
    }
    ms.sort();
    ms.dedup();
    for m in ms {
        if m.is_empty() || m == me {
            continue;
        }
        let o = if sh.hc_path().is_some() { super::patrol::far_kit(sh, &m, b"30", &[b"office", b"metrics", b"--raw"]) } else { (false, B::new(), B::new()) };
        if o.0 {
            let mut x = o.1;
            while x.last() == Some(&b'\n') {
                x.pop();
            }
            x.retain(|&c| c != b'\r');
            items.extend_from_slice(&bb!("commit@", m, "\t0\t0\t\nsend@", m, "\t0\t0\t\n"));
            items.extend_from_slice(&metric_items(&x, &m, &bb!(m, "/")));
        } else {
            items.extend_from_slice(&bb!("commit@", m, "\t-\nsend@", m, "\t-\n"));
        }
    }
    items.extend_from_slice(&metric_cards(&k, mb));
    let rows = metric_rows(&mday, &items);
    use std::io::Write as _;
    if crate::nf::OpenOptions::new().create(true).append(true).open(&f).and_then(|mut o| o.write_all(&rows)).is_err() {
        r.warn(bb!("寫不進 ", pb(&f)));
    }
    unlock(&f);
    if let Some(tg) = tg {
        metric_mend(r, &tg);
    }
}

/// metric_mend : under target the last 2 days measured: an action on improve_task='s card (for improve_agent=), when none for that
/// metric is open there; at target the last 3 days measured (not the one before): a notice 達標 on it
fn metric_mend(r: &mut Run, tg: &[i64]) {
    let sh = r.sh;
    let f = sh.conf.join("office-metrics.tsv");
    let nn = n10(&sh.office_get("improve_task"));
    let cf = r.td.join(format!("{nn}.tsv"));
    if !cf.metadata().is_ok_and(|m| m.len() > 0) {
        r.warn(bb!("office.conf 的 improve_task=", n(nn), "：沒有這張卡，改善的行動沒加"));
        return;
    }
    let ag = sh.office_get("improve_agent");
    let d = crate::nf::read(&f).unwrap_or_default();
    let mut ls: Vec<&[u8]> = lines(&d).collect();
    ls.sort_by(|a, b| a.split(|&c| c == b'\t').next().cmp(&b.split(|&c| c == b'\t').next()));
    for (mi, m) in METRICS.iter().enumerate() {
        let t = tg[mi] as f64;
        let l = metric_label(m);
        let (mut pp, mut ww): (Vec<f64>, Vec<B>) = (Vec::new(), Vec::new());
        for x in &ls {
            let q: Vec<&[u8]> = x.split(|&c| c == b'\t').collect();
            if fd(&q, 1) == m.as_bytes() && digits(fd(&q, 3)) && awk::num(fd(&q, 3)) > 0.0 {
                pp.push(awk::num(fd(&q, 4)));
                ww.push(fd(&q, 5).to_vec());
            }
        }
        let k = pp.len();
        let p = |i: usize| pp[k - 1 - i];
        if k >= 2 && p(0) < t && p(1) < t {
            let pre = bb!(l, " 只有 ");
            let card = crate::nf::read(&cf).unwrap_or_default();
            let (mut ka, mut open) = (0i64, HashSet::new());
            for x in lines(&card) {
                let q: Vec<&[u8]> = x.split(|&c| c == b'\t').collect();
                if fd(&q, 1) == b"act" {
                    ka += 1;
                    if fd(&q, 4).starts_with(&pre) {
                        open.insert(ka);
                    }
                } else if fd(&q, 1) == b"actdone" {
                    open.remove(&(awk::num(fd(&q, 5)) as i64));
                }
            }
            if !open.is_empty() {
                continue;
            }
            let w = ww[k - 1].clone();
            let w: B = if w.is_empty() { "沒分到格".as_bytes().to_vec() } else { replace_all(&w, b",", "、".as_bytes()) };
            let tx = bb!(l, " 只有 ", awk::fmt(p(0)), "%（目標 ", n(tg[mi]), "%），主要是 ", w, "：補機制");
            let nb = n(nn);
            let mut a: Vec<&[u8]> = vec![b"task", b"act", &nb, &tx];
            if !ag.is_empty() {
                a.extend([&b"--agent"[..], &ag]);
            }
            if r.kit_sub_io(&a, &[("QUIET", b"1")], false, true, true) != 0 {
                r.warn(bb!("任務 #", n(nn), " 加不了改善的行動（", l, "）"));
            }
        } else if k >= 3 && p(0) >= t && p(1) >= t && p(2) >= t && (k == 3 || p(3) < t) {
            let mut q = Run::new(sh, r.quiet, r.silent);
            q.tn = n(nn);
            q.tf = cf.clone();
            if q.here_tab().is_ok() {
                let _ = q.notice(&bb!("達標：", l, " 連 3 天到目標（", awk::fmt(p(0)), "%，目標 ", n(tg[mi]), "%）"), b"");
            }
        }
    }
}

/// goal_conf : (key, max, owner, label) of each goal.<key>= line of office.conf (a key twice: the first; no label, a bad max: skipped)
fn goal_conf(sh: &Sh) -> Vec<[B; 4]> {
    let d = crate::nf::read(sh.conf.join("office.conf")).unwrap_or_default();
    let mut v: Vec<[B; 4]> = Vec::new();
    for l in lines(&d) {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let Some(r) = l.strip_prefix(b"goal.") else { continue };
        let kl = r.iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'_').count();
        if kl == 0 || r.get(kl) != Some(&b'=') || v.iter().any(|x| x[0] == r[..kl]) {
            continue;
        }
        let k = r[..kl].to_vec();
        let f: Vec<&[u8]> = r[kl + 1..].split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()).collect();
        if f.len() < 3 || !max_ok(f[0]) {
            v.push([k, B::new(), B::new(), B::new()]); // (seen all the same: awk's s[k] comes before the check)
            continue;
        }
        v.push([k, f[0].to_vec(), f[1].to_vec(), f[2..].join(&b' ')]);
    }
    v.into_iter().filter(|x| !x[1].is_empty()).collect()
}
/// /^(0|[1-9][0-9]*)(\.[0-9]+)?$/
fn max_ok(x: &[u8]) -> bool {
    let (i, fr) = match x.iter().position(|&c| c == b'.') {
        Some(p) => (&x[..p], Some(&x[p + 1..])),
        None => (x, None),
    };
    digits(i) && (i == b"0" || i[0] != b'0') && fr.is_none_or(|f| digits(f))
}

/// goals_read MACHINE:PATH : the goals file's text (this machine or none: read here, PATH from home; else hc file read there: #961, a
/// machine that lets this one read that file only, no program run)
fn goals_read(sh: &Sh, g: &[u8]) -> B {
    let (mut m, mut pt) = match g.iter().position(|&c| c == b':') {
        Some(i) => (g[..i].to_vec(), g[i + 1..].to_vec()),
        None => (B::new(), g.to_vec()),
    };
    if !m.is_empty() && (m[0] == b'.' || m[0] == b'-' || !m.iter().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(c))) {
        return B::new();
    }
    if m == sh.this_machine() {
        m.clear();
    }
    if m.is_empty() {
        if !p(&pt).is_absolute() {
            let home = std::env::var_os("HOME").map(|v| v.into_encoded_bytes()).unwrap_or_default();
            pt = bb!(home, "/", pt);
        }
        crate::nf::read(p(&pt)).unwrap_or_default()
    } else if sh.hc_path().is_some() {
        sh.hc(&[b"file", b"read", b"--on", &m, &pt]).1
    } else {
        B::new()
    }
}

/// "key": NUMBER in the goals file's text, the first
fn num_of(r: &[u8], k: &[u8]) -> B {
    let pat = bb!("\"", k, "\"");
    let mut i = 0;
    while let Some(q) = index_of(&r[i..], &pat) {
        let mut j = i + q + pat.len();
        while matches!(r.get(j), Some(b' ' | b'\t')) {
            j += 1;
        }
        if r.get(j) == Some(&b':') {
            j += 1;
            while matches!(r.get(j), Some(b' ' | b'\t')) {
                j += 1;
            }
            let st = j;
            if r.get(j) == Some(&b'-') {
                j += 1;
            }
            let d = r[j..].iter().take_while(|c| c.is_ascii_digit()).count();
            if d > 0 {
                j += d;
                if r.get(j) == Some(&b'.') {
                    let e = r[j + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
                    if e > 0 {
                        j += 1 + e;
                    }
                }
                return r[st..j].to_vec();
            }
        }
        i += q + 1;
    }
    B::new()
}
/// goal_card : the open card kit opened for this goal (its first line 目標超標：<label> …, and the goal kit set on it: |<label>
/// 連續 2 小時), "" none; a card opened by hand under that title is not one. A goal card closed by kit and opened again by an
/// act added to it (#347: setup 753v2's act, 12/14) is watched again and closed once its number is back
fn goal_card(td: &std::path::Path, lb: &[u8]) -> B {
    let (pre, gw) = (bb!("目標超標：", lb, " "), bb!("|", lb, " 連續 2 小時"));
    task_ids(td)
        .into_iter()
        .find(|c| {
            let d = crate::nf::read(td.join(format!("{}.tsv", s(c)))).unwrap_or_default();
            let f1 = |l: &[u8]| l.split(|&c| c == b'\t').map(|x| x.to_vec()).collect::<Vec<B>>();
            card_open(td, c)
                && lines(&d).next().is_some_and(|l| { let f = f1(l); f.len() > 4 && f[1] == b"new" && f[4].starts_with(&pre) })
                && lines(&d).any(|l| { let f = f1(l); f.len() > 5 && f[1] == b"set" && f[5] == b"goalcard" && index_of(&f[4], &gw).is_some() })
        })
        .unwrap_or_default()
}

/// the card not done (its new line there, no done after it)
fn card_open(td: &std::path::Path, c: &[u8]) -> bool {
    let d = crate::nf::read(td.join(format!("{}.tsv", s(c)))).unwrap_or_default();
    let mut o = false;
    for l in lines(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if fd(&f, 1) == b"new" {
            o = true;
        } else if fd(&f, 1) == b"done" || fd(&f, 1) == b"set" && fd(&f, 5) == b"state" {
            o = !(fd(&f, 1) == b"done" || fd(&f, 4) == b"done");
        }
    }
    o
}

/// goals_check (kit office patrol on the cards' machine): the goal numbers read again, 5 minutes after the last; cards opened, closed
pub(crate) fn goals_check(r: &mut Run) {
    let sh = r.sh;
    let g = sh.office_get("goals");
    if g.is_empty() || !sh.office_get("tasks").is_empty() {
        return;
    }
    let f = sh.conf.join("office-goals.tsv");
    let now = { let k = env("KIT_NOW"); if k.is_empty() { sh.now() } else { n10(&k) } };
    let old = crate::nf::read(&f).unwrap_or_default();
    let at0 = lines(&old).find(|l| l.split(|&c| c == b'\t').next() == Some(b"at")).map(|l| awk::num(l.split(|&c| c == b'\t').nth(1).unwrap_or(b"")) as i64).unwrap_or(0);
    if now - at0 < 300 || !lock(&f) {
        return;
    }
    let raw: B = goals_read(sh, &g).into_iter().filter(|&c| c != b'\r' && c != b'\n').collect();
    let (mut vv, mut ss, mut cc, mut at): (HashMap<B, B>, HashMap<B, B>, HashMap<B, B>, B) = Default::default();
    for l in lines(&old) {
        let q: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if fd(&q, 0) == b"at" {
            at = fd(&q, 2).to_vec();
        } else {
            vv.insert(fd(&q, 0).to_vec(), fd(&q, 1).to_vec());
            ss.insert(fd(&q, 0).to_vec(), fd(&q, 2).to_vec());
            cc.insert(fd(&q, 0).to_vec(), fd(&q, 3).to_vec());
        }
    }
    let mut rows = bb!("at\t", n(now), "\t", if raw.is_empty() { at } else { num_of(&raw, b"at") }, "\t\n");
    let mut ch = sh.office_get("goals_channel");
    if !valid_name(&ch) {
        ch = b"herdr".to_vec();
    }
    // (#150 行動 58) an owner that is a cell gone (no tab of its agent took over): named in the patrol's result and the supervisor
    // told once a day to give it to another (12/14: three goals on a closed tab); one that moved: its agent's tab now
    let far = sh.far();
    let was: Vec<B> = sh.was().into_iter().map(|x| x.0).collect();
    let (ob, _) = sh.boss();
    let day = n(now / 86400);
    let mut lost: Vec<(B, B, (B, B))> = Vec::new();
    for [k, mx, ow, lb] in goal_conf(sh) {
        let a = sh.addr_here(&ow);
        let ow = sh.now_tab(&ow);
        if ow == a && match far.iter().find(|x| x.0 == a) {
            Some(x) => x.2 == b"gone",
            None => (far_tab(&a) || sh.tab_dir(&a).join("tab.tsv").is_file() || was.contains(&a)) && sh.ended(&a),
        } {
            r.say(bb!("目標 ", lb, " 的負責人 ", ow, " 不在了：改 office.conf 的 goal.", k, "="));
            lost.push((bb!(k, ":", ow, ":", day), bb!("goal.", k, "（", lb, "，", ow, "）"), (ob.clone(), B::new())));
        }
        let get = |h: &HashMap<B, B>| h.get(&k).cloned().unwrap_or_default();
        let (mut s0, mut c, mut a) = (get(&ss), get(&cc), "");
        if !c.is_empty() && !card_open(&r.td, &c) {
            c.clear();
        }
        if c.is_empty() {
            c = goal_card(&r.td, &lb);
        }
        let v;
        if raw.is_empty() {
            v = get(&vv);
        } else {
            v = num_of(&raw, &k);
            if !v.is_empty() && awk::num(&v) > awk::num(&mx) {
                s0.clear();
                if c.is_empty() {
                    a = "open";
                }
            } else if !v.is_empty() {
                if s0.is_empty() {
                    s0 = n(now);
                }
                if !c.is_empty() && now as f64 - awk::num(&s0) >= 7200.0 {
                    a = "close";
                }
            }
        }
        if a == "open" {
            let t = bb!("目標超標：", lb, " ", v, "（上限 ", mx, "）");
            let mut q = Run::new(sh, true, false);
            if q.here_tab().is_ok() && q.task_make(&t, &ch).is_ok() {
                c = q.tn.clone();
                // (#305 ③: a goal over its bound 優先, while fewer than three are)
                let k = crate::Kit::from_env();
                let busy = k.task_files().iter().filter(|(n, d)| *n != c && { let x = crate::card::Card::from_bytes(n, d); !x.title_done().1 && x.level() == "優先".as_bytes() }).count();
                if busy < 3 {
                    let _ = q.add(b"set", "優先".as_bytes(), b"level", None, b"");
                }
                let w = bb!(lb, " 連續 2 小時 ≤ ", mx);
                if r.kit_sub_io(&[b"task", b"goal", &c, b"--owner", &ow, b"--due", b"23:59", b"--when", &w], &[("QUIET", b"1"), ("-JSON_OUT", b"")], false, true, false) != 0 {
                    r.warn(bb!("任務 #", c, " 的目標卡沒設好（負責 ", ow, "）"));
                }
                r.say(bb!("目標超標：", lb, " ", v, "（上限 ", mx, "）→ 開了任務 #", c, "，負責 ", ow));
            }
        } else if a == "close" {
            // (#150, t1h on 54c1c7df) actions added to it not done yet: not closed with them (--all), said once on the card
            // which; closed once they are
            let d = crate::nf::read(r.td.join(format!("{}.tsv", s(&c)))).unwrap_or_default();
            let left: Vec<B> = crate::card::Card::from_bytes(&c, &d).open_acts(&crate::card::Ctx::new(now as f64)).into_iter().map(|x| bb!("#", n(x.0 as i64))).collect();
            if !left.is_empty() {
                let w = bb!(lb, " 從 ", wait_hm(&s0), " 起 ≤ ", mx, "：目標達成，等行動 ", left.join("、".as_bytes()), " 做完 kit 就收卡");
                if index_of(&d, &w).is_none() {
                    r.on_card(&c);
                    let _ = r.add(b"notice", &w, b"", Some((b"", b"")), b"");
                }
                rows.extend_from_slice(&bb!(k, "\t", v, "\t", s0, "\t", c, "\n"));
                continue;
            }
            let pf = bb!(lb, " 從 ", wait_hm(&s0), " 起 ≤ ", mx, "（現在 ", v, "；", pb(&f), "）");
            if r.kit_sub_io(&[b"task", b"done", &c, "目標數字回到上限內 2 小時，kit 自動結卡".as_bytes(), b"--proof", &pf, b"--all"], &[("QUIET", b"1"), ("-JSON_OUT", b""), ("KIT_AUTODONE", b"1")], false, true, false) == 0 {
                r.say(bb!(lb, " 從 ", wait_hm(&s0), " 起 ≤ ", mx, "：任務 #", c, " 做完了"));
                c.clear();
            }
        }
        rows.extend_from_slice(&bb!(k, "\t", v, "\t", s0, "\t", c, "\n"));
    }
    super::patrol::tell_once(r, "goal-owner", lost, "巡邏：這些目標的負責格不在了，超標開的卡會派給沒人的格：", "。請在 office.conf 改成現在負責的格（goal.<key>=<上限> <格> <名稱>）；一天提醒一次");
    let tmp = PathBuf::from(format!("{}.{}", f.display(), std::process::id()));
    if crate::nf::write(&tmp, &rows).and_then(|_| crate::nf::rename(&tmp, &f)).is_err() {
        let _ = crate::nf::remove_file(&tmp);
        r.warn(bb!("寫不進 ", pb(&f)));
    }
    unlock(&f);
}

/// commit_repos : (name, folder) of each channel repo (kit channel's repos=) found here (~/NAME, ~/src/NAME, ~/code/NAME, ~/git/NAME,
/// ~/projects/NAME). The cards on another machine (tasks=): its channels, asked once a day ($KIT_CONF/cache/chan-repos, kit
/// channel list --json by kit itself)
pub(crate) fn commit_repos(sh: &Sh) -> Vec<(B, B)> {
    let home = std::env::var_os("HOME").map(|v| v.into_encoded_bytes()).unwrap_or_default();
    let mut ls: Vec<B> = Vec::new();
    if sh.office_get("tasks").is_empty() || !env("KIT_TASKS_HERE").is_empty() {
        let k = crate::Kit { conf: sh.conf.clone(), now: 0.0 };
        for (_, [r, _, _]) in crate::office::chan_conf(&k) {
            ls.extend(r.split(|&c| c == b',').map(|x| x.to_vec()));
        }
    } else {
        let f = sh.conf.join("cache/chan-repos");
        let fresh = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() < 1440 * 60);
        if !fresh {
            let k = crate::hooks::kit_exe();
            let _ = crate::nf::create_dir_all(sh.conf.join("cache"));
            let o = Command::new(&k).args(["channel", "list", "--json"]).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| o.stdout).unwrap_or_default();
            let mut w = B::new();
            let mut i = 0;
            while let Some(j) = index_of(&o[i..], b"\"repos\": [") {
                let st = i + j + 10;
                let Some(e) = o[st..].iter().position(|&c| c == b']') else { break };
                let x = &o[st..st + e];
                let qs: Vec<usize> = x.iter().enumerate().filter(|(_, &c)| c == b'"').map(|(k, _)| k).collect();
                for q in qs.chunks(2).filter(|q| q.len() == 2) {
                    w.extend_from_slice(&x[q[0] + 1..q[1]]);
                    w.push(b'\n');
                }
                i = st + e + 1;
            }
            let tmp = PathBuf::from(format!("{}.{}", f.display(), std::process::id()));
            if crate::nf::write(&tmp, &w).is_ok() {
                let _ = crate::nf::rename(&tmp, &f);
            }
        }
        ls = lines(&crate::nf::read(&f).unwrap_or_default()).map(|l| l.to_vec()).collect();
    }
    let mut seen = HashSet::new();
    let mut v = Vec::new();
    for x in ls {
        if x.iter().all(|c| c.is_ascii_whitespace()) || !seen.insert(x.clone()) {
            continue;
        }
        for r in x.split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()) {
            if !valid_name(r) {
                continue;
            }
            for pre in ["/", "/src/", "/code/", "/git/", "/projects/"] {
                let d = bb!(home, pre, r);
                if p(&bb!(d, "/.git")).exists() {
                    v.push((r.to_vec(), d));
                }
            }
        }
    }
    v
}

/// kit office metrics --raw : this machine's part of yesterday (metric_raw; asked by the cards' machine)
pub(crate) fn metric_raw_here(sh: &Sh) -> B {
    let (mday, mb) = metric_day();
    if mday.is_empty() {
        return B::new();
    }
    metric_raw(sh, &mday, mb)
}

/// awk's FIELD < V, FIELD >= V (a field that looks like a number: as numbers; else as strings)
fn fcmp(f: &[u8], v: f64) -> std::cmp::Ordering {
    if awk_numeric(f) {
        awk::num(f).partial_cmp(&v).unwrap_or(std::cmp::Ordering::Equal)
    } else {
        f.cmp(awk::fmt(v).as_bytes())
    }
}
/// metrics_show's q(): \ and " escaped
fn qm(x: &[u8]) -> B {
    let mut o = b"\"".to_vec();
    for &c in x {
        if c == b'\\' || c == b'"' {
            o.push(b'\\');
        }
        o.push(c);
    }
    o.push(b'"');
    o
}

/// metrics_show text|json|line DAYS : office-metrics.tsv for people, as JSON, or the morning report's line (yesterday's); its
/// new line at the end gone
pub(crate) fn metrics_show(r: &Run, mode: &str, days: i64) -> R<B> {
    let d = crate::nf::read(r.sh.conf.join("office-metrics.tsv")).unwrap_or_default();
    let (yd, _) = metric_day();
    let tg = metric_targets();
    struct Row {
        y: B,
        a: B,
        c: B,
        w: B,
    }
    let mut dl: Vec<B> = Vec::new();
    let mut v: HashMap<(B, B), Row> = HashMap::new();
    let mut mo: HashMap<(B, B), Vec<B>> = HashMap::new();
    let mut ul: HashMap<B, Vec<B>> = HashMap::new();
    for l in lines(&d) {
        let f: Vec<&[u8]> = if l.is_empty() { Vec::new() } else { l.split(|&c| c == b'\t').collect() };
        if f.len() < 5 {
            continue;
        }
        if !dl.iter().any(|x| x == f[0]) {
            dl.push(f[0].to_vec());
        }
        v.insert((f[0].to_vec(), f[1].to_vec()), Row { y: f[2].to_vec(), a: f[3].to_vec(), c: f[4].to_vec(), w: fd(&f, 5).to_vec() });
        if let Some(i) = f[1].iter().position(|&c| c == b'@') {
            let (x, m) = (f[1][i + 1..].to_vec(), f[1][..i].to_vec());
            mo.entry((f[0].to_vec(), m)).or_default().push(x.clone());
            let u = ul.entry(f[0].to_vec()).or_default();
            if f[2] == b"-" && !u.contains(&x) {
                u.push(x);
            }
        }
    }
    dl.sort(); // (a stable insertion sort, as bash's awk)
    let nd = dl.len() as i64;
    let dd: B = dl.last().cloned().unwrap_or_default();
    let f0 = (nd - days + 1).max(1);
    let get = |x: &[u8], m: &[u8]| v.get(&(x.to_vec(), m.to_vec()));
    let dig = |a: &[u8]| digits(a);
    let ok = |x: &[u8], m: &[u8]| get(x, m).is_some_and(|w| dig(&w.a) && awk::num(&w.a) > 0.0);
    let num = |x: &[u8]| n(awk::fmt(awk::num(x)));
    let mut o = B::new();
    if mode == "line" {
        if dd.is_empty() || dd != yd {
            return Ok(o);
        }
        let (mut t, mut h) = (B::new(), false);
        for (i, m) in METRICS.iter().enumerate() {
            if !ok(&dd, m.as_bytes()) {
                continue;
            }
            h = true;
            let c = &get(&dd, m.as_bytes()).unwrap().c;
            if fcmp(c, tg[i] as f64).is_lt() {
                t.extend_from_slice(&bb!(if t.is_empty() { "" } else { "、" }, metric_label(m), " ", c, "%"));
            }
        }
        if h {
            o = if t.is_empty() { "昨天的指標都到目標了".as_bytes().to_vec() } else { bb!("昨天的指標沒到目標：", t, "（kit office metrics 看）") };
        }
        return Ok(o);
    }
    let range = || (f0..=nd).map(|j| dl[j as usize - 1].clone());
    if mode == "json" {
        o.extend_from_slice(&bb!("{\"date\": ", if dd.is_empty() { b"null".to_vec() } else { qm(&dd) }, ", \"days\": ", n(days), ", \"metrics\": ["));
        for (i, m) in METRICS.iter().enumerate() {
            let mb = m.as_bytes();
            let w = get(&dd, mb);
            let k = w.is_some_and(|w| dig(&w.a));
            let pk = ok(&dd, mb);
            let nul = || b"null".to_vec();
            o.extend_from_slice(&bb!(
                if i > 0 { ", " } else { "" },
                "{\"name\": ", qm(mb), ", \"label\": ", qm(metric_label(m).as_bytes()),
                ", \"yes\": ", if k { num(&w.unwrap().y) } else { nul() },
                ", \"all\": ", if k { num(&w.unwrap().a) } else { nul() },
                ", \"pct\": ", if pk { num(&w.unwrap().c) } else { nul() },
                ", \"target\": ", n(tg[i]),
                ", \"ok\": ", if pk { if fcmp(&w.unwrap().c, tg[i] as f64).is_ge() { b"true".to_vec() } else { b"false".to_vec() } } else { nul() },
                ", \"miss\": ["
            ));
            if k && !w.unwrap().w.is_empty() {
                for (j, t) in w.unwrap().w.split(|&c| c == b',').enumerate() {
                    let x = "×".as_bytes();
                    let mut cut = t.len();
                    if let Some(p) = (0..t.len()).rev().find(|&p| t[p..].starts_with(x)) {
                        if p + 2 < t.len() && t[p + 2..].iter().all(|c| c.is_ascii_digit()) {
                            cut = p;
                        }
                    }
                    let rest = &t[cut..];
                    let rest = rest.strip_prefix(x).unwrap_or(rest);
                    o.extend_from_slice(&bb!(if j > 0 { ", " } else { "" }, "{\"who\": ", qm(&t[..cut]), ", \"n\": ", n(awk::num(rest) as i64), "}"));
                }
            }
            o.extend_from_slice(b"], \"machines\": [");
            if !dd.is_empty() {
                for (j, x) in mo.get(&(dd.clone(), mb.to_vec())).into_iter().flatten().enumerate() {
                    let xm = bb!(mb, "@", x);
                    let w = get(&dd, &xm);
                    let k = w.is_some_and(|w| dig(&w.a));
                    o.extend_from_slice(&bb!(
                        if j > 0 { ", " } else { "" },
                        "{\"machine\": ", qm(x),
                        ", \"yes\": ", if k { num(&w.unwrap().y) } else { b"null".to_vec() },
                        ", \"all\": ", if k { num(&w.unwrap().a) } else { b"null".to_vec() },
                        ", \"pct\": ", if ok(&dd, &xm) { num(&w.unwrap().c) } else { b"null".to_vec() },
                        "}"
                    ));
                }
            }
            o.extend_from_slice(b"], \"trend\": [");
            for (j, x) in range().enumerate() {
                o.extend_from_slice(&bb!(if j > 0 { ", " } else { "" }, "{\"date\": ", qm(&x), ", \"pct\": ", if ok(&x, mb) { num(&get(&x, mb).unwrap().c) } else { b"null".to_vec() }, "}"));
            }
            o.extend_from_slice(b"]}");
        }
        o.extend_from_slice(b"], \"unmeasured\": [");
        if !dd.is_empty() {
            for (j, x) in ul.get(&dd).into_iter().flatten().enumerate() {
                o.extend_from_slice(&bb!(if j > 0 { ", " } else { "" }, qm(x)));
            }
        }
        o.extend_from_slice(b"]}");
        return Ok(o);
    }
    if dd.is_empty() {
        return Ok("（還沒有量過：放卡片的那台跑 kit office patrol、report 或 metrics 時，每天量一次前一天的）".as_bytes().to_vec());
    }
    let dot = |x: &[u8]| replace_all(x, b",", "、".as_bytes());
    o.extend_from_slice(&bb!("辦公室指標（", dd, " 的）"));
    for (i, m) in METRICS.iter().enumerate() {
        let mb = m.as_bytes();
        if !ok(&dd, mb) {
            o.extend_from_slice(&bb!("\n", metric_label(m), "：沒有資料（目標 ", n(tg[i]), "%）"));
        } else {
            let w = get(&dd, mb).unwrap();
            let x = dot(&w.w);
            let tail = if fcmp(&w.c, tg[i] as f64).is_ge() { "，到了".as_bytes().to_vec() } else { bb!("，沒到", if x.is_empty() { B::new() } else { bb!("：", x) }) };
            o.extend_from_slice(&bb!("\n", metric_label(m), "：", w.c, "%（", w.y, "/", w.a, "），目標 ", n(tg[i]), "%", tail));
        }
        let mut t = B::new();
        for x in mo.get(&(dd.clone(), mb.to_vec())).into_iter().flatten() {
            let xm = bb!(mb, "@", x);
            let w = get(&dd, &xm);
            let st = if ok(&dd, &xm) {
                let w = w.unwrap();
                bb!(w.c, "%（", w.y, "/", w.a, "）")
            } else if w.is_some_and(|w| w.y == b"-") {
                "沒量到".as_bytes().to_vec()
            } else {
                "沒有資料".as_bytes().to_vec()
            };
            t.extend_from_slice(&bb!(if t.is_empty() { "" } else { "、" }, x, " ", st));
        }
        if !t.is_empty() {
            o.extend_from_slice(&bb!("\n  各台：", t));
        }
        let mut t = B::new();
        for x in range() {
            let pc = if ok(&x, mb) { bb!(get(&x, mb).unwrap().c, "%") } else { b"-".to_vec() };
            t.extend_from_slice(&bb!(if t.is_empty() { "" } else { "、" }, awk::substr(&x, 6, None), " ", pc));
        }
        o.extend_from_slice(&bb!("\n  近 ", n(nd - f0 + 1), " 天：", t));
    }
    if let Some(u) = ul.get(&dd).filter(|u| !u.is_empty()) {
        o.extend_from_slice(&bb!("\n沒量到：", u.join("、".as_bytes()), "（連不到那台，不算 0）"));
    }
    Ok(o)
}

/// goals_show text|json : the goal numbers last read (office-goals.tsv) for office.conf's goal.<key>= lines; text: its lines (each
/// with its new line), JSON: the items
pub(crate) fn goals_show(r: &Run, json: bool) -> B {
    let d = crate::nf::read(r.sh.conf.join("office-goals.tsv")).unwrap_or_default();
    let mut at = B::new();
    let mut vv: HashMap<B, (B, B)> = HashMap::new();
    let mut got = false;
    for l in lines(&d) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f[0] == b"at" {
            if !got {
                at = fd(&f, 2).to_vec();
                got = true;
            }
        } else {
            vv.insert(f[0].to_vec(), (fd(&f, 1).to_vec(), fd(&f, 3).to_vec()));
        }
    }
    let hm = if at.is_empty() { B::new() } else { wait_hm(&at) };
    let mut o = B::new();
    for (i, [k, mx, ow, lb]) in goal_conf(r.sh).iter().enumerate() {
        let (v, c) = vv.get(k).cloned().unwrap_or_default();
        let under = !v.is_empty() && awk::num(&v) <= awk::num(mx);
        if json {
            o.extend_from_slice(&bb!(
                if i > 0 { ", " } else { "" },
                "{\"key\": ", qm(k), ", \"label\": ", qm(lb),
                ", \"value\": ", if v.is_empty() { b"null".to_vec() } else { v.clone() },
                ", \"max\": ", mx,
                ", \"ok\": ", if v.is_empty() { "null" } else if under { "true" } else { "false" },
                ", \"owner\": ", qm(ow),
                ", \"card\": ", if c.is_empty() { b"null".to_vec() } else { c.clone() },
                ", \"at\": ", if at.is_empty() { b"null".to_vec() } else { bb!(at, "000") },
                "}"
            ));
            continue;
        }
        if i == 0 {
            o.extend_from_slice(&bb!("目標數字（", if hm.is_empty() { "還沒量到".as_bytes().to_vec() } else { bb!(hm, " 量") }, "）\n"));
        }
        o.extend_from_slice(&bb!(
            lb, "：", if v.is_empty() { "沒量到".as_bytes().to_vec() } else { v.clone() },
            "，上限 ", mx,
            if v.is_empty() { "" } else if under { "，到了" } else { "，沒到" },
            "，負責 ", ow,
            if c.is_empty() { B::new() } else { bb!("，任務 #", c) },
            "\n"
        ));
    }
    o
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn small() {
        assert_eq!(num_of(br#"{"at": 17, "x":-3.5,"y": 2.}"#, b"x"), b"-3.5".to_vec());
        assert_eq!(num_of(br#"{"at": 17, "y": 2.}"#, b"y"), b"2".to_vec());
        assert_eq!(num_of(br#"{"at": 17}"#, b"y"), b"".to_vec());
        assert!(max_ok(b"0") && max_ok(b"10.5") && !max_ok(b"01") && !max_ok(b"1."));
        assert!(task_line(b"Task: #12 \r") && !task_line(b"Task: x"));
        assert_eq!(metric_rows(b"d", b"commit\t0\t0\t\ncommit\t1\t3\tt1\ncommit\t0\t2\tt2\ncommit\t0\t1\tt1\nsend@m\t-\n"), b"d\tcommit\t1\t6\t16\tt1\xc3\x973,t2\xc3\x972\nd\tsend@m\t-\t-\t-\t\xe6\xb2\x92\xe9\x87\x8f\xe5\x88\xb0\n".to_vec());
    }
}
