//! kit mods (#1094, jay 12/24「加強機制避免這種情況發生 以為都好了」): which commit of each of our Herdr mods every computer's window
//! really loaded, kept where the cards are, one row a machine and mod. The mod says it itself: `loaded` when it loads, `open` every
//! ten minutes while its window is there; this machine's kit reads the commit from the mod's folder. The patrol gives an action
//! for a window 30 minutes behind what CI passed; a 驗收 question of a card is held while an open window lacks the card's commits.
//! What CI passed: refs/pull/passed of the mod's clone where the cards are, and the file passed-at in its git folder, touched
//! each time that ref was read again (by whatever updates the clone; kit fetches nothing). It only reminds: what a machine
//! says of itself is no approval of anything.

use super::*;
use std::path::Path;

const OPEN: i64 = 25 * 60; // a window not heard from for this long is not open
const LATE: i64 = 30 * 60;
const STALE: u64 = 3600; // passed-at older: what is newest can't be told
const MAX: usize = 20; // rows a machine
const USE: &str = "用法：kit mods loaded <面板> --ver <版本> [--app <Herdr App 版本>] | kit mods open <面板> | kit mods list --json";

struct Row {
    m: B,
    name: B,
    sha: B,
    ver: B,
    app: B,
    loaded: i64,
    seen: i64,
}

fn name_ok(x: &[u8]) -> bool {
    let an = |c: &u8| c.is_ascii_lowercase() || c.is_ascii_digit();
    x.len() <= 40 && x.first().is_some_and(an) && x.iter().all(|c| an(c) || *c == b'-')
}
fn ver_ok(x: &[u8]) -> bool {
    x.len() <= 40 && x.first().is_some_and(u8::is_ascii_alphanumeric) && x.iter().all(|c| c.is_ascii_alphanumeric() || b"._+-".contains(c))
}
fn sha_ok(x: &[u8]) -> bool {
    x.len() == 40 && x.iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
}

/// what another machine may ask (peer.rs), the whole line: loaded NAME --sha SHA --ver VER [--app VER], open NAME, list --json
pub fn peer_ok(a: &[B]) -> bool {
    let v: Vec<&[u8]> = a.iter().map(|x| x.as_slice()).collect();
    match v[..] {
        [b"mods", b"loaded", n, b"--sha", c, b"--ver", x] => name_ok(n) && sha_ok(c) && ver_ok(x),
        [b"mods", b"loaded", n, b"--sha", c, b"--ver", x, b"--app", y] => name_ok(n) && sha_ok(c) && ver_ok(x) && ver_ok(y),
        [b"mods", b"open", n] => name_ok(n),
        [b"mods", b"list", b"--json"] => true,
        _ => false,
    }
}

/// Herdr App's folder of this user
pub(super) fn herdr_home() -> PathBuf {
    match std::env::var_os("HERDR_APP_HOME").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => p(&crate::run::home()).join(".config").join("herdr-app"), // (Windows: USERPROFILE when HOME is unset, t1h)
    }
}
/// the folder of mod NAME here, by what is really in mods/ (a name another machine sent makes no path)
fn folder(name: &[u8]) -> Option<PathBuf> {
    let d = crate::nf::read_dir(herdr_home().join("mods")).ok()?.flatten().find(|e| e.file_name().as_encoded_bytes() == name)?;
    std::fs::canonicalize(d.path()).ok().filter(|d| d.is_dir())
}

/// git A in D, read only, 10 s at most: worked, what it printed
fn git(d: &Path, a: &[&str]) -> (bool, B) {
    use std::io::Read as _;
    let mut c = Command::new("git");
    // (Windows: canonicalize's \\?\ is no folder to git)
    let d = d.to_string_lossy().into_owned();
    c.arg("-C").arg(d.strip_prefix(r"\\?\").unwrap_or(&d)).args(["--no-pager", "-c", "core.fsmonitor=false"]).args(a);
    for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        c.env_remove(k);
    }
    c.env("GIT_OPTIONAL_LOCKS", "0").env("GIT_NO_LAZY_FETCH", "1").env("GIT_TERMINAL_PROMPT", "0");
    let Ok(mut ch) = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return (false, B::new()) };
    let mut so = ch.stdout.take();
    let rd = std::thread::spawn(move || {
        let mut o = B::new();
        let _ = so.as_mut().map(|x| x.read_to_end(&mut o));
        o
    });
    let t0 = std::time::Instant::now();
    let ok = loop {
        match ch.try_wait() {
            Ok(Some(st)) => break st.success(),
            Ok(None) if t0.elapsed().as_secs() < 10 => std::thread::sleep(std::time::Duration::from_millis(5)),
            _ => {
                let _ = ch.kill();
                let _ = ch.wait();
                break false;
            }
        }
    };
    let mut o = rd.join().unwrap_or_default();
    o.retain(|&c| c != b'\r');
    while o.last() == Some(&b'\n') {
        o.pop();
    }
    (ok, o)
}

const PASSED: &str = "refs/pull/passed";

/// one mod's clone here: its folder, the newest commit CI passed that changed it ("": can't be told, passed-at old or none)
struct Tip {
    d: Option<PathBuf>,
    c: B,
}
fn tip(name: &[u8]) -> Tip {
    let d = folder(name);
    let c = d.as_ref().map_or(B::new(), |d| {
        let f = d.join(p(&git(d, &["rev-parse", "--git-path", "passed-at"]).1));
        let fresh = f.is_file() && f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().map_or(true, |x| x.as_secs() < STALE));
        if fresh { git(d, &["log", "-1", "--format=%H", PASSED, "--", "."]).1 } else { B::new() }
    });
    Tip { d, c }
}
/// is commit A in what CI passed, or (B given) in B
fn within(d: &Path, a: &[u8], b: &[u8]) -> bool {
    sha_ok(a) && git(d, &["merge-base", "--is-ancestor", &s(a), &s(b)]).0
}
/// how ROW stands to T: new, behind (by how many commits of that mod), unknown (a commit CI has not passed, or not here), stale
/// (what is newest can't be told)
fn state(t: &Tip, sha: &[u8]) -> (&'static str, Option<i64>) {
    let (Some(d), false) = (&t.d, t.c.is_empty()) else { return ("stale", None) };
    if sha == t.c {
        return ("new", Some(0));
    }
    if !within(d, sha, PASSED.as_bytes()) {
        return ("unknown", None);
    }
    let (ok, o) = git(d, &["rev-list", "--count", &format!("{}..{PASSED}", s(sha)), "--", "."]);
    match n10(&o) {
        _ if !ok => ("stale", None),
        0 => ("new", Some(0)),
        k => ("behind", Some(k)),
    }
}

fn file(sh: &Sh) -> PathBuf {
    sh.conf.join("notes/mods.tsv")
}
fn rows(sh: &Sh) -> Vec<Row> {
    let d = crate::nf::read(file(sh)).unwrap_or_default();
    lines(&d)
        .filter_map(|l| {
            let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            let g = |i: usize| f[i].to_vec();
            (f.len() == 7).then(|| Row { m: g(0), name: g(1), sha: g(2), ver: g(3), app: g(4), loaded: n10(f[5]), seen: n10(f[6]) })
        })
        .collect()
}
fn put_file(f: &Path, b: &[u8]) -> bool {
    let t = PathBuf::from(format!("{}.{}.tmp", f.display(), std::process::id()));
    let _ = f.parent().map(crate::nf::create_dir_all);
    let ok = crate::nf::write(&t, b).and_then(|()| crate::nf::rename(&t, f)).is_ok();
    if !ok {
        let _ = crate::nf::remove_file(&t);
    }
    ok
}

/// what machine M says of its window: NEW (sha, ver, app) loaded now, or it is still open; the time is this machine's
fn record(sh: &Sh, m: &[u8], name: &[u8], new: Option<(&[u8], &[u8], &[u8])>) -> R<()> {
    if folder(name).is_none() {
        return die("not_found", bb!("放任務卡的這台沒有「", name, "」這個面板，記了也比不出新舊"));
    }
    let f = file(sh);
    let _ = f.parent().map(crate::nf::create_dir_all);
    if !(0..100).any(|_| metrics::lock(&f) || { std::thread::sleep(std::time::Duration::from_millis(50)); false }) {
        return die("no-write", "別的 kit 正在寫面板的紀錄，這次沒記".into());
    }
    let now = sh.now();
    let mut v = rows(sh);
    let i = v.iter().position(|r| r.m == m && r.name == name);
    let e = match (i, new) {
        (None, None) => Some(("not_found", bb!("沒有 ", m, " 載入「", name, "」的紀錄：先叫 kit mods loaded"))),
        (Some(i), None) => {
            v[i].seen = now;
            None
        }
        (None, Some(_)) if v.iter().filter(|r| r.m == m).count() >= MAX => Some(("usage", bb!(m, " 已經記了 ", n(MAX as i64), " 個面板，不再多記"))),
        (_, Some((c, x, a))) => {
            let r = Row { m: m.to_vec(), name: name.to_vec(), sha: c.to_vec(), ver: x.to_vec(), app: a.to_vec(), loaded: now, seen: now };
            match i {
                Some(i) => v[i] = r,
                None => v.push(r),
            }
            None
        }
    };
    let e = e.or_else(|| {
        let o: B = v.iter().flat_map(|r| bb!(r.m, "\t", r.name, "\t", r.sha, "\t", r.ver, "\t", r.app, "\t", n(r.loaded), "\t", n(r.seen), "\n")).collect();
        (!put_file(&f, &o)).then(|| ("no-write", bb!("寫不進 ", pb(&f))))
    });
    metrics::unlock(&f);
    e.map_or(Ok(()), |(c, m)| die(c, m))
}

/// the commit this machine's folder of mod NAME is at, after a pull still putting files down is done (the window loads a mod as its
/// files change, before git moves HEAD)
fn here_sha(name: &[u8]) -> R<B> {
    let Some(d) = folder(name) else { return die("not_found", bb!("這台的 Herdr 沒有「", name, "」這個面板")) };
    std::thread::sleep(std::time::Duration::from_millis(std::env::var("KIT_MODS_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(2000)));
    let l = d.join(p(&git(&d, &["rev-parse", "--git-path", "index.lock"]).1));
    for _ in 0..100 {
        if !l.is_file() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let c = git(&d, &["log", "-1", "--format=%H", "--", "."]).1;
    if !sha_ok(&c) {
        return die("usage", bb!("「", name, "」的資料夾不是 git 的，說不出是哪一版"));
    }
    Ok(c)
}

/// machine= names every computer that should say: office.conf's mods.<machine>=<cell its late action goes to>
fn wanted(sh: &Sh) -> Vec<(B, B)> {
    let d = crate::nf::read(sh.conf.join("office.conf")).unwrap_or_default();
    lines(&d)
        .filter_map(|l| {
            let l = l.strip_prefix(b"mods.")?;
            let i = l.iter().position(|&c| c == b'=')?;
            Some((l[..i].to_vec(), l[i + 1..].trim_ascii().to_vec()))
        })
        .collect()
}

fn list(sh: &Sh) {
    let v = rows(sh);
    let now = sh.now();
    let mut tips: std::collections::BTreeMap<B, Tip> = Default::default();
    let mut o: Vec<B> = Vec::new();
    for r in &v {
        let (st, k) = state(tips.entry(r.name.clone()).or_insert_with(|| tip(&r.name)), &r.sha);
        let app = if r.app.is_empty() { b"null".to_vec() } else { json_s(&r.app) };
        let open = if now - r.seen < OPEN { "true" } else { "false" };
        o.push(bb!("{\"machine\": ", json_s(&r.m), ", \"mod\": ", json_s(&r.name), ", \"ver\": ", json_s(&r.ver), ", \"app\": ", app, ", \"sha\": ", json_s(&r.sha), ", \"loaded\": ", n(r.loaded), "000, \"seen\": ", n(r.seen), "000, \"open\": ", open, ", \"state\": \"", st, "\", \"behind\": ", k.map_or(b"null".to_vec(), n), "}"));
    }
    for (m, _) in wanted(sh).iter().filter(|(m, _)| !v.iter().any(|r| r.m == *m)) {
        o.push(bb!("{\"machine\": ", json_s(m), ", \"mod\": null, \"ver\": null, \"app\": null, \"sha\": null, \"loaded\": null, \"seen\": null, \"open\": false, \"state\": \"none\", \"behind\": null}"));
    }
    put(false, &bb!("{\"mods\": [", o.join(&b", "[..]), "]}\n"));
}

/// kit mods …
pub fn main(a: &[B]) -> i32 {
    let sh = Sh::new(crate::Kit::from_env().conf);
    match run(&sh, a) {
        Ok(()) => 0,
        Err(Stop::Exit(c)) => c,
        Err(Stop::Die(c, m)) => refuse(c, &m),
    }
}

fn run(sh: &Sh, a: &[B]) -> R<()> {
    let usage = || die("usage", USE.into());
    // (peer.rs let only its forms through, KIT_TAB <that machine>/…)
    let peer = !env("HC_PEER").is_empty();
    let far = env("KIT_TASKS_HERE").is_empty() && !sh.office_get("tasks").is_empty();
    let v: Vec<&[u8]> = a.iter().map(|x| x.as_slice()).collect();
    if v[..] == [b"list", &b"--json"[..]] {
        if far {
            let o = Run::new(sh, false, false).task_far(&[b"mods".to_vec(), b"list".to_vec(), b"--json".to_vec()], None)?;
            put(false, &bb!(o, "\n"));
        } else {
            list(sh);
        }
        return Ok(());
    }
    let (name, new) = match v[..] {
        [b"open", x] => (x, None),
        [b"loaded", x, b"--sha", c, b"--ver", y] if peer => (x, Some((c.to_vec(), y, &b""[..]))),
        [b"loaded", x, b"--sha", c, b"--ver", y, b"--app", z] if peer => (x, Some((c.to_vec(), y, z))),
        [b"loaded", x, b"--ver", y] if !peer => (x, Some((B::new(), y, &b""[..]))),
        [b"loaded", x, b"--ver", y, b"--app", z] if !peer => (x, Some((B::new(), y, z))),
        _ => return usage(),
    };
    if !name_ok(name) || new.as_ref().is_some_and(|(_, y, z)| !ver_ok(y) || !(z.is_empty() || ver_ok(z))) {
        return usage();
    }
    if peer {
        let t = env("KIT_TAB");
        let Some(i) = t.iter().position(|&c| c == b'/').filter(|&i| i > 0) else { return die("usage", "別台叫的 kit mods 要說是哪一台（KIT_TAB=<機器>/…）".into()) };
        return record(sh, &t[..i], name, new.as_ref().map(|(c, y, z)| (&c[..], *y, *z)));
    }
    let new = match new {
        Some((_, y, z)) => Some((here_sha(name)?, y.to_vec(), z.to_vec())),
        None => None,
    };
    if !far {
        return record(sh, &sh.this_machine(), name, new.as_ref().map(|(c, y, z)| (&c[..], &y[..], &z[..])));
    }
    // the cards on another machine: what loaded here kept, so one that did not get there goes with the next open
    let f = sh.conf.join("notes/mods-here").join(p(name));
    let keep = |x: &(B, B, B), sent: &str| put_file(&f, &bb!(x.0, "\t", x.1, "\t", x.2, "\t", sent, "\n"));
    let mut r = Run::new(sh, false, false);
    let mut send = |x: &(B, B, B)| {
        let mut w = vec![b"mods".to_vec(), b"loaded".to_vec(), name.to_vec(), b"--sha".to_vec(), x.0.clone(), b"--ver".to_vec(), x.1.clone()];
        if !x.2.is_empty() {
            w.extend([b"--app".to_vec(), x.2.clone()]);
        }
        keep(x, "0");
        r.task_far(&w, None)?;
        keep(x, "1");
        Ok(())
    };
    if let Some(x) = new {
        return send(&x);
    }
    let d = crate::nf::read(&f).unwrap_or_default();
    let k: Vec<B> = lines(&d).next().unwrap_or_default().split(|&c| c == b'\t').map(|x| x.to_vec()).collect();
    let [c, y, z, sent] = &k[..] else { return die("not_found", bb!("這台沒有載入「", name, "」的紀錄：先叫 kit mods loaded")) };
    // (the cards' machine lost its row: said again)
    if sent == b"1" && Run::new(sh, true, false).task_far(&[b"mods".to_vec(), b"open".to_vec(), name.to_vec()], None).is_ok() {
        return Ok(());
    }
    send(&(c.clone(), y.clone(), z.clone()))
}

fn c7(x: &[u8]) -> &[u8] {
    &x[..x.len().min(7)]
}

/// the titles of the newest K commits of RANGE in D, 80 characters each, as many as ROOM bytes hold (an action's text over
/// TASK_MAX is refused, and the patrol would never open it, t9)
fn titles(d: &Path, range: &str, k: usize, room: usize) -> B {
    let o = git(d, &["log", &format!("-{k}"), "--format=%s", range, "--", "."]).1;
    let mut t = B::new();
    for l in s(&o).lines() {
        let x = format!("「{}」", l.chars().filter(|c| !c.is_control()).take(80).collect::<String>());
        if t.len() + x.len() > room {
            break;
        }
        t.extend_from_slice(x.as_bytes());
    }
    t
}

/// (the cards' machine's patrol) a window open and not on what CI passed for LATE: an action on the card its newest commit names, for
/// office.conf mods.<machine>=; one at a time a machine and mod. It caught up: kit marks it done. Marked done by hand and still
/// behind: again after another LATE; dropped: left alone. notes/mods-late.tsv: machine, mod, since, card, action
pub(super) fn late(r: &mut Run) {
    let sh = r.sh;
    let v = rows(sh);
    let f = sh.conf.join("notes/mods-late.tsv");
    let old = crate::nf::read(&f).unwrap_or_default();
    if v.is_empty() {
        return;
    }
    let now = sh.now();
    let mut o = B::new();
    let mut tips: std::collections::BTreeMap<B, Tip> = Default::default();
    let quiet: [(&str, &[u8]); 4] = [("QUIET", b"1"), ("KIT_TAB", b""), ("HC_TERMINAL_ID", b""), ("KIT_TAB_PARENTS", b"0")];
    for x in &v {
        let t = tips.entry(x.name.clone()).or_insert_with(|| tip(&x.name));
        let (st, k) = state(t, &x.sha);
        let was: Option<(i64, B, B)> = lines(&old).find_map(|l| {
            let g: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
            (g.len() == 5 && g[0] == x.m && g[1] == x.name).then(|| (n10(g[2]), g[3].to_vec(), g[4].to_vec()))
        });
        let mut line = |at: i64, c: &[u8], k: &[u8]| o.extend_from_slice(&bb!(x.m, "\t", x.name, "\t", n(at), "\t", c, "\t", k, "\n"));
        let behind = now - x.seen < OPEN && matches!(st, "behind" | "unknown");
        match was {
            Some((_, c, a)) if !c.is_empty() && st == "new" => {
                let pf = bb!("巡邏：", x.m, " 的 ", x.name, " 面板已經載入 ", x.ver, "（commit ", x.sha, "）");
                r.on_card(&c);
                if closed(&r.data(), n10(&a)).is_none() {
                    r.kit_sub(&[b"task", b"act", &c, &a, b"done", b"--proof", &pf], &quiet, false, true);
                }
            }
            Some((at, c, a)) if !c.is_empty() => {
                r.on_card(&c);
                match closed(&r.data(), n10(&a)) {
                    Some(false) if behind => line(now, b"", b""),
                    _ => line(at, &c, &a),
                }
            }
            None if behind => line(now, b"", b""),
            Some((at, ..)) if behind && now - at < LATE => line(at, b"", b""),
            Some((at, ..)) if behind => match t.d.as_ref().and_then(|d| open_late(r, d, t, x, k, &quiet)) {
                Some((c, a)) => line(at, &c, &a),
                None => line(at, b"", b""), // (tried again on the next patrol)
            },
            // (not told which is newest: how long it has been behind is kept)
            Some((at, ..)) if st == "stale" => line(at, b"", b""),
            _ => {}
        }
    }
    if o != old {
        put_file(&f, &o);
    }
}

/// action K of a card: marked done, or (true) dropped; None: open
fn closed(card: &[u8], k: i64) -> Option<bool> {
    lines(card).filter_map(|l| {
        let g: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        (fd(&g, 1) == b"actdone" && k0(fd(&g, 5)) == Some(k)).then(|| fd(&g, 6).starts_with("不做：".as_bytes()))
    }).last()
}

/// the number of the newest action of CARD that says TX (not how many there are: another cell may add one in between, #492); 0: none
fn act_no(card: &[u8], tx: &[u8]) -> i64 {
    let (mut c, mut k) = (0, 0);
    for l in lines(card) {
        let (f, ok) = fields(l);
        if ok && f[1] == b"act" {
            c += 1;
            if f[4] == tx {
                k = c;
            }
        }
    }
    k
}

/// late's action: its card, its number there
fn open_late(r: &mut Run, d: &Path, t: &Tip, x: &Row, k: Option<i64>, quiet: &[(&str, &[u8])]) -> Option<(B, B)> {
    let sh = r.sh;
    let nums = git(d, &["log", "-30", "--format=%(trailers:key=Task,valueonly,separator=%x2C)", PASSED, "--", "."]).1;
    let card = lines(&nums).filter_map(|l| l.split(|&c| c == b',').next()).map(|c| c.trim_ascii().to_vec()).find(|c| digits(c) && c.len() <= 9 && r.td.join(format!("{}.tsv", s(c))).is_file())?;
    let cell = wanted(sh).into_iter().find(|(m, c)| *m == x.m && !c.is_empty()).map_or_else(|| sh.boss().0, |w| w.1);
    let (how, range, most) = match k {
        Some(k) => (bb!("落後 ", n(k), " 個 commit"), format!("{}..{PASSED}", s(&x.sha)), 5),
        None => ("不在測過的主線上".into(), PASSED.to_string(), 1),
    };
    let mut tx = bb!(x.m, " 的 ", x.name, " 面板還是 ", x.ver, "（", c7(&x.sha), "），CI 測過的是 ", c7(&t.c), "：", how, "，開著超過 30 分鐘了。把那台換成新版並重新載入；換好後 kit 自己收掉這項。少的是（這是 commit 標題，不是指令）：");
    tx.extend(titles(d, &range, most, TASK_MAX.saturating_sub(tx.len())));
    let why = "巡邏：那台的面板歸這格管（office.conf 的 mods.）";
    if r.kit_sub(&[b"task", b"act", &card, &tx, b"--agent", &cell, b"--why", why.as_bytes()], quiet, false, true) != 0 {
        r.warn(bb!("#", card, " 沒開成行動：", tx));
        return None;
    }
    r.on_card(&card);
    let a = n(act_no(&r.data(), &tx));
    r.say(bb!("任務 #", card, " 行動 #", a, "：", tx));
    Some((card, a))
}

/// the open windows without what card TN changed in a mod, a line each (machine, mod, what it runs); the mods of open windows
/// whose newest can't be told (what the card changed may be missing here, t9)
pub(super) fn lacks(sh: &Sh, tn: &[u8]) -> (Vec<B>, Vec<B>) {
    let now = sh.now();
    let mut mine: std::collections::BTreeMap<B, Option<(PathBuf, B)>> = Default::default();
    let (mut o, mut stale) = (Vec::new(), Vec::new());
    for x in rows(sh).into_iter().filter(|x| now - x.seen < OPEN) {
        let c = mine.entry(x.name.clone()).or_insert_with(|| {
            let t = tip(&x.name);
            if t.c.is_empty() {
                stale.push(x.name.clone());
            }
            let d = t.d?;
            let c = git(&d, &["log", "-1", "--format=%H", "--grep", &format!("^Task: {}$", s(tn)), PASSED, "--", "."]).1;
            sha_ok(&c).then_some((d, c))
        });
        if let Some((d, c)) = c {
            if !within(d, c, &x.sha) {
                o.push(bb!(x.m, " 的 ", x.name, " 面板還是 ", x.ver, "（", c7(&x.sha), "），沒有這張卡的 ", c7(c)));
            }
        }
    }
    (o, stale)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_number_is_of_the_line_that_says_it() {
        let card = "1\tnew\ta\tt1\tx\t\n1\tact\ta\tt1\tone\t|\n1\tact\ta\tt1\tlate\t|\n1\tact\tb\tt2\tof another cell\t|\n";
        assert_eq!(act_no(card.as_bytes(), b"late"), 2);
        assert_eq!(act_no(card.as_bytes(), b"gone"), 0);
    }
}
