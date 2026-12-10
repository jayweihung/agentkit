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

/// metric_target of each metric: kit.yaml's targets: METRIC: N (the first source with one; 1 to 100), else 90. None: a source
/// or kit.yaml bash reads in its own way (its errors said each time it reads)
pub(crate) fn metric_targets() -> Option<Vec<i64>> {
    let mut ck = crate::check::Ck::from_env();
    let ds = ck.src_dirs_pub().ok()?;
    let mut v = Vec::new();
    for m in METRICS {
        let mut x = B::new();
        'd: for d in &ds {
            for l in ck.yget(&bb!(d, "/kit.yaml"), format!("targets.{m}").as_bytes()) {
                if l.iter().any(|c| !c.is_ascii_whitespace()) {
                    x = l;
                    break 'd;
                }
            }
        }
        let ok = matches!(x.len(), 1 | 2) && x[0] != b'0' && digits(&x) || x == b"100";
        v.push(if ok { n10(&x) } else { 90 });
    }
    ck.err.is_empty().then_some(v)
}

/// metric_day : (MDAY yesterday, MB today's midnight) as bash's date gives them
pub(crate) fn metric_day() -> (B, i64) {
    let w: Vec<i64> = date(&["+%s %H %M %S"]).unwrap_or_default().split_whitespace().map(|x| x.parse().unwrap_or(0)).collect();
    let g = |i: usize| w.get(i).copied().unwrap_or(0);
    // shortcut: the day DST changes it is an hour off (as bash's)
    let mb = g(0) - g(1) * 3600 - g(2) * 60 - g(3);
    let y = cmd_out("date", &["-v-1d", "+%Y-%m-%d"]).or_else(|| cmd_out("date", &["-d", "yesterday", "+%Y-%m-%d"])).unwrap_or_default();
    (y, mb)
}

/// task_ids : the cards' numbers, newest first
fn task_ids(td: &std::path::Path) -> Vec<B> {
    let mut v: Vec<B> = std::fs::read_dir(td)
        .map(|it| it.flatten().filter_map(|e| e.file_name().into_encoded_bytes().strip_suffix(b".tsv").map(|x| x.to_vec())).filter(|x| digits(x) && x[0] != b'0').collect())
        .unwrap_or_default();
    v.sort_by(|a, b| awk::num(b).partial_cmp(&awk::num(a)).unwrap_or(std::cmp::Ordering::Equal).then(b.cmp(a)));
    v
}

/// metric_raw on the cards' machine: "commit TAB sha TAB 1|0 TAB tab" each commit yesterday in the channel repos here, "send TAB tab
/// TAB own TAB auto TAB deny" each tab's hc messages yesterday (office-sends.tsv)
fn metric_raw(sh: &Sh, mday: &[u8], mb: i64) -> B {
    let k = crate::Kit { conf: sh.conf.clone(), now: 0.0 };
    let home = std::env::var_os("HOME").map(|v| v.into_encoded_bytes()).unwrap_or_default();
    let mut seen = HashSet::new();
    let mut repos = Vec::new();
    for (_, [r, _, _]) in crate::office::chan_conf(&k) {
        for x in r.split(|&c| c == b',') {
            if !x.iter().all(|c| c.is_ascii_whitespace()) && seen.insert(x.to_vec()) {
                repos.extend(x.split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()).map(|w| w.to_vec()));
            }
        }
    }
    let mut all = B::new();
    for r in repos {
        if !valid_name(&r) {
            continue;
        }
        for pre in ["/", "/src/", "/code/", "/git/", "/projects/"] {
            let d = bb!(home, pre, r);
            if !p(&bb!(d, "/.git")).exists() {
                continue;
            }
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
    let d = std::fs::read(sh.conf.join("office-sends.tsv")).unwrap_or_default();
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
    let pt = crate::card::Patrol { idle: 7200.0, actidle: 1800.0, evs: bb!(",", crate::office::event_kinds(k)), down, mine: false };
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
        let d = std::fs::read(td.join(format!("{}.tsv", s(&id)))).unwrap_or_default();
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
fn lock(f: &std::path::Path) -> bool {
    let l = PathBuf::from(format!("{}.lock", f.display()));
    if l.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 600) {
        let _ = std::fs::remove_dir(&l);
    }
    std::fs::create_dir(&l).is_ok()
}
fn unlock(f: &std::path::Path) {
    let _ = std::fs::remove_dir(format!("{}.lock", f.display()));
}

/// metrics_take (the cards' machine, once a day): yesterday's numbers into office-metrics.tsv, then metric_mend. Err: a code to
/// fall back on, nothing written yet
pub(crate) fn metrics_take(r: &mut Run) -> Result<(), &'static str> {
    let sh = r.sh;
    let f = sh.conf.join("office-metrics.tsv");
    if !sh.office_get("tasks").is_empty() || task_ids(&r.td).is_empty() {
        return Ok(());
    }
    let (mday, mb) = metric_day();
    if mday.is_empty() {
        return Ok(());
    }
    let old = std::fs::read(&f).unwrap_or_default();
    if lines(&old).any(|l| l.split(|&c| c == b'\t').next() == Some(&mday[..])) {
        return Ok(());
    }
    let it = sh.office_get("improve_task");
    let tg = if digits(&it) && it.len() <= 9 { Some(metric_targets().ok_or("metrics-odd")?) } else { None };
    if !lock(&f) {
        return Ok(());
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
        let o = if sh.hc_path().is_some() { sh.hc(&[b"exec", b"--on", &m, b"--timeout", b"30", b"--", b"kit", b"office", b"metrics", b"--raw"]) } else { (false, B::new(), B::new()) };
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
    if std::fs::OpenOptions::new().create(true).append(true).open(&f).and_then(|mut o| o.write_all(&rows)).is_err() {
        r.warn(bb!("寫不進 ", pb(&f)));
    }
    unlock(&f);
    if let Some(tg) = tg {
        metric_mend(r, &tg);
    }
    Ok(())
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
    let d = std::fs::read(&f).unwrap_or_default();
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
            let card = std::fs::read(&cf).unwrap_or_default();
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
    let d = std::fs::read(sh.conf.join("office.conf")).unwrap_or_default();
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

/// goals_read MACHINE:PATH : the goals file's text (this machine or none: read here, PATH from home; else hc exec cat there)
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
        if !pt.starts_with(b"/") {
            let home = std::env::var_os("HOME").map(|v| v.into_encoded_bytes()).unwrap_or_default();
            pt = bb!(home, "/", pt);
        }
        std::fs::read(p(&pt)).unwrap_or_default()
    } else if sh.hc_path().is_some() {
        sh.hc(&[b"exec", b"--on", &m, b"--timeout", b"20", b"--", b"cat", &pt]).1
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
/// the card not done (its new line there, no done after it)
fn card_open(td: &std::path::Path, c: &[u8]) -> bool {
    let d = std::fs::read(td.join(format!("{}.tsv", s(c)))).unwrap_or_default();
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
    let old = std::fs::read(&f).unwrap_or_default();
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
    for [k, mx, ow, lb] in goal_conf(sh) {
        let get = |h: &HashMap<B, B>| h.get(&k).cloned().unwrap_or_default();
        let (mut s0, mut c, mut a) = (get(&ss), get(&cc), "");
        if !c.is_empty() && !card_open(&r.td, &c) {
            c.clear();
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
                let w = bb!(lb, " 連續 2 小時 ≤ ", mx);
                if r.kit_sub_io(&[b"task", b"goal", &c, b"--owner", &ow, b"--due", b"23:59", b"--when", &w], &[("QUIET", b"1"), ("-JSON_OUT", b"")], false, true, false) != 0 {
                    r.warn(bb!("任務 #", c, " 的目標卡沒設好（負責 ", ow, "）"));
                }
                r.say(bb!("目標超標：", lb, " ", v, "（上限 ", mx, "）→ 開了任務 #", c, "，負責 ", ow));
            }
        } else if a == "close" {
            let pf = bb!(lb, " 從 ", wait_hm(&s0), " 起 ≤ ", mx, "（現在 ", v, "；", pb(&f), "）");
            if r.kit_sub_io(&[b"task", b"done", &c, "目標數字回到上限內 2 小時，kit 自動結卡".as_bytes(), b"--proof", &pf, b"--all"], &[("QUIET", b"1"), ("-JSON_OUT", b"")], false, true, false) == 0 {
                r.say(bb!(lb, " 從 ", wait_hm(&s0), " 起 ≤ ", mx, "：任務 #", c, " 做完了"));
                c.clear();
            }
        }
        rows.extend_from_slice(&bb!(k, "\t", v, "\t", s0, "\t", c, "\n"));
    }
    let tmp = PathBuf::from(format!("{}.{}", f.display(), std::process::id()));
    if std::fs::write(&tmp, &rows).and_then(|_| std::fs::rename(&tmp, &f)).is_err() {
        let _ = std::fs::remove_file(&tmp);
        r.warn(bb!("寫不進 ", pb(&f)));
    }
    unlock(&f);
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
