//! kit channel reply NAME ID "話" (#291): a reply line on the channel's log, its asker told over hc; the same lines, hc
//! message and words as unix/kit's cmd_channel reply (chan_msg, chan_reply).

use super::*;

/// kit channel reply ARGS (the words after reply): its exit code
pub fn reply_main(args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    let json = args.iter().take_while(|a| a.as_slice() != b"--").any(|a| a == b"--json");
    if env("KIT_TASKS_HERE").is_empty() && !sh.office_get("tasks").is_empty() {
        // the channels live with the cards: kit channel there
        let a: Vec<B> = [b"channel".to_vec(), b"reply".to_vec()].into_iter().chain(args.iter().cloned()).collect();
        return far::far_kit(&sh, &a, json);
    }
    // the words: --json anywhere before --, after -- words; another -word: usage
    let mut bad = false;
    let (mut dd, mut w): (bool, Vec<&[u8]>) = (false, Vec::new());
    for a in args {
        if !dd {
            match a.as_slice() {
                b"--json" => continue,
                b"--" => {
                    dd = true;
                    continue;
                }
                x if x.starts_with(b"-") => bad = true,
                _ => {}
            }
        }
        w.push(a);
    }
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    r.json = json;
    crate::sh::json_out(json);
    let res = match w[..] {
        _ if bad || w.len() < 3 => cusage(),
        [nm, ..] if !valid_name(nm) => die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", nm)),
        _ if w[2..].iter().all(|x| blank(x)) => cusage(),
        _ => reply(&mut r, w[0], w[1], &w[2..].join(&b' ')),
    };
    match res {
        Ok(()) => 0,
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

fn reply(r: &mut Run, nm: &[u8], p2: &[u8], w3: &[u8]) -> R<()> {
    let (tx, _) = r.task_text(w3, TASK_MAX, false)?;
    let msg = r.chan_msg(nm, p2)?;
    let id = n(n10(p2));
    r.here_tab()?;
    r.chan_add(nm, b"reply", &tx, &id)?;
    let cr = n(r.chan_msgs(nm).len());
    let mut t = msg.2.clone();
    if t.is_empty() {
        t = r.sh.agent_tab_in(&msg.1, nm).unwrap_or_default();
    }
    if t == r.htab {
        t.clear();
    }
    let mut ok = false;
    if !t.is_empty() {
        let who = if !r.hagent.is_empty() { r.hagent.clone() } else if !r.htab.is_empty() { r.htab.clone() } else { "使用者".as_bytes().to_vec() };
        ok = r.hc_here() && r.sh.tell_tier("now", &t, &bb!("[#", nm, "] ", who, " 回你的 #", id, "：", tx), Some(&bb!("chan:", nm, ":", cr)), None);
        if !ok {
            r.warn(bb!("沒送到 ", t, "（回答已經記在 #", nm, " 了）"));
        }
    }
    if r.json {
        let tj = if t.is_empty() { b"null".to_vec() } else { json_s(&t) };
        r.out_json(bb!("{\"channel\": ", json_s(nm), ", \"id\": ", cr, ", \"reply_to\": ", id, ", \"tab\": ", tj, ", \"sent\": ", if ok { "true" } else { "false" }, "}"));
    } else {
        let tail: B = if t.is_empty() { B::new() } else if ok { bb!("，告訴了 ", t) } else { "，沒送到".as_bytes().to_vec() };
        r.say(bb!("回了 #", nm, " 的 #", id, "（訊息 #", cr, "）", tail));
    }
    Ok(())
}

pub const CUSE: &str = "用法：kit channel list [--agent agent] [--json] | kit channel set <頻道> [--repo repo]... [--agent agent]... [--lead agent] [--parent 上層頻道|-] [--json] | kit channel set <舊頻道> --to <併進的頻道> [--json] | kit channel join|leave <頻道> --agent agent... [--json] | kit channel say <頻道> \"一句話\" [--file 路徑]... [--for 格子] [--json] | kit channel reply <頻道> <訊息編號> \"回答\" [--json] | kit channel show <頻道> [--limit 則數] [--json] | kit channel order <頻道> [--before <頻道>] [--json] | kit channel order <頻道> --member <成員> [--before <成員>] [--json]";
fn cusage<T>() -> R<T> {
    die("usage", CUSE.as_bytes().to_vec())
}

/// chan_add LIST LIST : a,b + b,c = a,b,c (each once, blank ones out)
fn list_add(a: &[u8], b: &[u8]) -> B {
    let mut v: Vec<&[u8]> = Vec::new();
    for x in a.split(|&c| c == b',' || c == b'\n').chain(b.split(|&c| c == b',' || c == b'\n')) {
        if !blank(x) && !v.contains(&x) {
            v.push(x);
        }
    }
    v.join(&b',')
}
/// chan_del LIST LIST : a,b,c - b = a,c
fn list_del(a: &[u8], d: &[u8]) -> B {
    let x = bb!(",", d, ",");
    a.split(|&c| c == b',' || c == b'\n').filter(|y| !blank(y) && !has(&x, &bb!(",", y, ","))).collect::<Vec<_>>().join(&b',')
}

/// kit channel set|join|leave|say ARGS (the words after it): its exit code
pub fn chan_main(sub: &[u8], args: &[B]) -> i32 {
    let conf = match std::env::var_os("AGENTKIT_CONFIG").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/agentkit"),
    };
    let sh = Sh::new(conf);
    let json = args.iter().take_while(|a| a.as_slice() != b"--").any(|a| a == b"--json");
    if env("KIT_TASKS_HERE").is_empty() && !sh.office_get("tasks").is_empty() {
        // the channels live with the cards: kit channel there
        let a: Vec<B> = [b"channel".to_vec(), sub.to_vec()].into_iter().chain(args.iter().cloned()).collect();
        return far::far_kit(&sh, &a, json);
    }
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    r.json = json;
    crate::sh::json_out(json);
    match chan_cmd(&mut r, sub, args) {
        Ok(()) => 0,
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

fn chan_cmd(r: &mut Run, sub: &[u8], args: &[B]) -> R<()> {
    if sub == b"order" {
        return order_cmd(r, args);
    }
    let (mut dd, mut np) = (false, 0);
    let (mut nm, mut w2) = (B::new(), B::new());
    let (mut rp, mut ag, mut ld, mut fl, mut fo) = (B::new(), B::new(), B::new(), B::new(), B::new());
    let (mut ra, mut lg) = (false, false);
    let (mut rgv, mut agv) = (false, false); // (#742) set: --repo, --agent given; the one not given keeps what the channel has
    let (mut to, mut pa): (Option<B>, Option<B>) = (None, None);
    let who_ok = |x: &[u8]| Run::task_who(x);
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_slice();
        i += 1;
        let next = args.get(i).cloned();
        if !dd {
            match (sub, a) {
                (_, b"--json") => continue,
                (b"say", b"--") => {
                    dd = true;
                    continue;
                }
                (b"say", b"--file") => {
                    let f = next.unwrap_or_default();
                    let m = std::fs::metadata(p(&f));
                    if args.get(i).is_none() || !m.is_ok_and(|m| m.is_file()) || crate::nf::File::open(p(&f)).is_err() {
                        return die("not_found", bb!("沒有這個檔（或讀不了）：", f));
                    }
                    if f.iter().any(|&c| c == 0x1f || c == b'\t' || c == b'\n') {
                        return die("usage", bb!("檔名不能有 tab、換行：", f));
                    }
                    // (Windows: [IO.Path]::Combine, as kit.ps1's: a \ joins, a rooted one (\x, C:x too) as it is)
                    let rooted = p(&f).is_absolute() || (cfg!(windows) && (p(&f).has_root() || f.get(1) == Some(&b':')));
                    let x = if rooted { f } else if cfg!(windows) { let w = pwd(); bb!(w, if w.ends_with(b"\\") || w.ends_with(b"/") { &b""[..] } else { &b"\\"[..] }, f) } else { bb!(pwd(), "/", f) };
                    if !fl.is_empty() {
                        fl.push(0x1f);
                    }
                    fl.extend_from_slice(&x);
                    i += 1;
                    continue;
                }
                (b"set", b"--repo") => {
                    let x = next.unwrap_or_default();
                    if args.get(i).is_none() || !valid_name(&x) {
                        return die("usage", bb!("repo 名稱只能有小寫英文字母、數字、-（git repo 資料夾的名字）：", x));
                    }
                    rp = list_add(&rp, &x);
                    ra = true;
                    rgv = true;
                    i += 1;
                    continue;
                }
                (b"say", b"--for") => {
                    let x = next.unwrap_or_default();
                    let tab = !x.is_empty() && x[0] != b'.' && x[0] != b'-' && x.iter().all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c)) && x.len() <= 64;
                    if args.get(i).is_none() || !(who_ok(&x) || tab) {
                        return die("usage", bb!("--for 只能是格子、機器/格子或 agent 名稱：", x));
                    }
                    fo = x;
                    i += 1;
                    continue;
                }
                (b"set", b"--to") => {
                    let x = next.unwrap_or_default();
                    if args.get(i).is_none() || !(valid_name(&x) || x == b"-") {
                        return die("usage", bb!("--to 只能是頻道名稱（- 是取消）：", x));
                    }
                    to = Some(x);
                    i += 1;
                    continue;
                }
                (b"set", b"--parent") => {
                    let x = next.unwrap_or_default();
                    if args.get(i).is_none() || !(valid_name(&x) || x == b"-") {
                        return die("usage", bb!("--parent 只能是頻道名稱（- 是拿掉）：", x));
                    }
                    pa = Some(x);
                    i += 1;
                    continue;
                }
                (b"set", b"--lead") => {
                    let x = next.unwrap_or_default();
                    if args.get(i).is_none() || !who_ok(&x) {
                        return die("usage", bb!("agent 只能是 agent 名稱、格子或 機器/格子：", x));
                    }
                    ld = x;
                    lg = true;
                    i += 1;
                    continue;
                }
                (b"set" | b"join" | b"leave", b"--agent") => {
                    let x = next.unwrap_or_default();
                    if args.get(i).is_none() || !who_ok(&x) {
                        return die("usage", bb!("agent 只能是 agent 名稱、格子或 機器/格子：", x));
                    }
                    ag = list_add(&ag, &x);
                    ra = true;
                    agv = true;
                    i += 1;
                    continue;
                }
                (_, x) if x.starts_with(b"-") => return cusage(),
                _ => {}
            }
        }
        np += 1;
        if np == 1 {
            nm = a.to_vec();
        }
        if np >= 2 {
            if !w2.is_empty() {
                w2.push(b' ');
            }
            w2.extend_from_slice(a);
        }
    }
    if sub != b"say" {
        if np != 1 {
            return cusage();
        }
        if !valid_name(&nm) {
            return die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", nm));
        }
        if sub != b"set" && ag.is_empty() {
            return cusage();
        }
        let k = crate::Kit { conf: r.sh.conf.clone(), now: 0.0 };
        if let Some(to) = to {
            if ra || lg || pa.is_some() {
                return die("usage", "--to 不能跟 --repo、--agent、--lead、--parent 一起給".into());
            }
            return chan_to(r, &k, &nm, &to);
        }
        if sub != b"set" {
            nm = r.chan_now(nm);
        } else if let Some(t) = crate::sh::chan_moves(&k.conf).get(&nm) {
            return die("moved", bb!("#", nm, " 併進 #", t, " 了：設定 #", t, "；要分開用，先 kit channel set ", nm, " --to -"));
        }
        let x = crate::office::chan_conf(&k).get(&nm).cloned();
        if let Some(pp) = &pa {
            parent_ok(&k, &nm, pp, x.is_some() || ra || lg)?;
            if !ra && !lg {
                return parent_put(r, &nm, pp);
            }
        }
        let [xr, xa, xl] = x.clone().unwrap_or_default();
        let mut cur = xa;
        if ld.is_empty() {
            ld = xl;
        }
        match sub {
            b"set" => {
                if !rgv {
                    rp = xr;
                }
                if agv {
                    cur = ag.clone();
                }
            }
            b"join" => {
                rp = xr;
                cur = list_add(&cur, &ag);
            }
            _ => {
                if x.is_none() {
                    return die("not_found", bb!("沒有頻道 #", nm, "（打 kit channel list 看有哪些）"));
                }
                rp = xr;
                cur = list_del(&cur, &ag);
            }
        }
        chan_put(r, &nm, &rp, &cur, &ld)?;
        if let Some(pp) = &pa {
            let j = std::mem::replace(&mut r.json, false);
            let q = r.quiet;
            r.quiet = q || j; // (--json: the channel's line below has its parent)
            let x = parent_put(r, &nm, pp);
            (r.json, r.quiet) = (j, q);
            x?;
        }
        if r.json {
            let pre = bb!("{\"name\": \"", nm, "\",");
            for l in crate::office::chan_list(&k, true, b"") {
                if has(&l, &pre) {
                    r.out_json(l);
                }
            }
            return Ok(());
        }
        let dot = |x: &[u8]| if x.is_empty() { "（沒有）".as_bytes().to_vec() } else { replace_all(x, b",", "、".as_bytes()) };
        r.say(bb!("頻道 #", nm, "：repo ", dot(&rp), "；成員 ", dot(&cur)));
        return Ok(());
    }
    // say: a question in the channel: kept, then to the one who answers
    if np < 2 {
        return cusage();
    }
    if !valid_name(&nm) {
        return die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", nm));
    }
    if blank(&w2) {
        return cusage();
    }
    let (tx, _) = r.task_text(&w2, TASK_MAX, false)?;
    nm = r.chan_now(nm);
    let k = crate::Kit { conf: r.sh.conf.clone(), now: 0.0 };
    let (cl, via) = crate::office::chan_lead_via(&k, r.sh, &nm);
    // (#575) a parent's lead takes a sub-channel's message: said so in what it gets and in what is kept
    let vtx = via.as_ref().map_or(B::new(), |p| bb!("（經 #", p, " 的負責人代收，parent）"));
    // (the names split at blanks)
    let mut names: Vec<B> = Vec::new();
    let mut src = vec![cl.clone()];
    if !fl.is_empty() {
        src.extend(crate::office::chan_conf(&k).get(&nm).map(|v| v[1].split(|&c| c == b',').map(|x| x.to_vec()).collect::<Vec<_>>()).unwrap_or_default());
    }
    let mut seen: Vec<B> = Vec::new();
    for x in src {
        if blank(&x) || seen.contains(&x) {
            continue;
        }
        seen.push(x.clone());
        for w in x.split(|c| b" \t\n".contains(c)).filter(|w| !w.is_empty()) {
            names.push(w.to_vec());
        }
    }
    r.here_tab()?;
    let extra = if fo.is_empty() { fl.clone() } else { bb!(fl, "\t", fo) };
    r.chan_add(&nm, b"say", &tx, &extra)?;
    let id = n(r.chan_msgs(&nm).len());
    let (mut lt, mut x, mut ok) = (B::new(), b"failed".to_vec(), false);
    let me: B = if !r.hagent.is_empty() { r.hagent.clone() } else if !r.htab.is_empty() { r.htab.clone() } else { "使用者".as_bytes().to_vec() };
    let key = bb!("chan:", nm, ":", id);
    for a in &names {
        let Some(t) = r.sh.agent_tab_in(a, &nm) else {
            if *a == cl {
                r.warn(bb!("負責 #", nm, " 的 ", cl, " 沒有格子：記下了，沒送（kit tab bind，或 kit channel set ", nm, " --lead …）"));
            } else {
                r.warn(bb!("#", nm, " 的 ", a, " 沒有格子：沒送"));
            }
            continue;
        };
        if *a == cl {
            lt = t.clone();
        }
        if t == r.htab {
            continue;
        }
        let mut w = B::new();
        for f in fl.split(|&c| c == 0x1f).filter(|f| !f.is_empty()) {
            let pth = if r.hc_here() { put_path(&r.sh.hc_put(&t, f, false).1) } else { B::new() };
            if !pth.is_empty() {
                if !w.is_empty() {
                    w.extend_from_slice("、".as_bytes());
                }
                w.extend_from_slice(&pth);
            } else {
                r.warn(bb!("沒把 ", last_part(f), " 送到 ", t, "（hc put）"));
            }
        }
        let msg = bb!(
            "[#", nm, "] ", vtx, me,
            if fo.is_empty() { B::new() } else { bb!("（代 ", fo, "）") },
            " 問：", tx,
            if w.is_empty() { B::new() } else { bb!("（附檔：", w, "）") },
            "（回：kit channel reply ", nm, " ", id, " '…'）"
        );
        let cs = chan_send(r, &t, &msg, &key, "");
        if cs != b"failed" {
            if *a == cl {
                ok = true;
            }
        } else {
            r.warn(bb!("沒送到 ", t, "（已經記在 #", nm, " 了）"));
        }
        if *a == cl {
            x = cs;
        }
    }
    let (mut ag, mut t) = (cl.clone(), lt.clone());
    chan_add_as(r, &nm, &x, &id, &cl, &lt)?; // where it went (kept: show --json's delivered)
    if let Some(p) = &via {
        r.chan_add(&nm, b"say", &bb!("（通知）訊息 #", id, " 經 #", p, " 的負責人 ", cl, " 代收（parent）"), b"")?;
    }
    let (ob, bok) = r.sh.boss();
    if x == b"failed" && r.hagent.is_empty() && r.htab.is_empty() && bok && ob != cl {
        // yours and the lead did not get it: to the supervisor now, not at the patrol
        ag = ob.clone();
        t = r.sh.agent_tab(&ob).unwrap_or_default();
        x = if !t.is_empty() {
            // (#305: typed now, even while it works)
            chan_send(r, &t, &bb!("[#", nm, "] 站長問：", tx, "（負責的 ", cl, " 沒收到，請你回或轉給人；回：kit channel reply ", nm, " ", id, " '…'）"), &key, "now")
        } else {
            b"failed".to_vec()
        };
        chan_add_as(r, &nm, &x, &id, &ob, &t)?;
    }
    if r.json {
        r.out_json(bb!("{\"channel\": ", json_s(&nm), ", \"id\": ", id, ", \"lead\": ", json_s(&cl), ", \"sent\": ", if ok { "true" } else { "false" }, ", \"delivered\": {\"to\": ", json_s(&ag), ", \"tab\": ", json_or_null(&t), ", \"state\": \"", x, "\"}}"));
    } else {
        let s1 = if ok { bb!("，送到了（", lt, if x == b"queued" { "，對方在忙，排隊中" } else { "" }, "）") } else { "，沒送到".as_bytes().to_vec() };
        let s2 = if ag == cl { B::new() } else if x == b"failed" { bb!("，也沒送到主管 ", ag) } else { bb!("，改送主管 ", ag, "（", t, "）") };
        r.say(bb!("記在 #", nm, "（訊息 #", id, "），負責的是 ", cl, vtx, s1, s2));
    }
    Ok(())
}

/// a deliver line on channel NM's log: STATE, the message's ID, as A and T's (task_add deliver STATE ID A T)
fn chan_add_as(r: &mut Run, nm: &[u8], st: &[u8], id: &[u8], a: &[u8], t: &[u8]) -> R<()> {
    let cf = r.sh.conf.join("notes/channels").join(p(&bb!(nm, ".tsv")));
    let tf = std::mem::replace(&mut r.tf, cf);
    let x = r.add(b"deliver", st, id, Some((a, t)), b"");
    r.tf = tf;
    x
}

/// sed -n 's/.*"path": *"\([^"]*\)".*/\1/p' | head -n 1 : the path hc put says it put the file at
fn put_path(o: &[u8]) -> B {
    for l in o.split(|&c| c == b'\n') {
        let mut best: Option<B> = None;
        let mut i = 0;
        while let Some(j) = index_of(&l[i..], b"\"path\":") {
            let st = i + j + 7;
            let k = st + l[st..].iter().take_while(|&&c| c == b' ').count();
            if l.get(k) == Some(&b'"') {
                if let Some(e) = l[k + 1..].iter().position(|&c| c == b'"') {
                    best = Some(l[k + 1..k + 1 + e].to_vec());
                }
            }
            i = st;
        }
        if let Some(b) = best {
            return b;
        }
    }
    B::new()
}

/// chan_send TAB TEXT KEY TIER : sent (it was idle: typed now), queued (busy: typed when its turn ends), failed (no such tab, hc not
/// there or did not take it)
fn chan_send(r: &Run, t: &[u8], m: &[u8], key: &[u8], tier: &str) -> B {
    if !r.hc_here() {
        return b"failed".to_vec();
    }
    let (_, o, _) = r.sh.hc(&[b"get", t, b"--json"]);
    let (mut pid, mut st) = (B::new(), B::new());
    for (k, v) in crate::sh::leaves(&o) {
        if k.len() == 1 && k[0] == b"pid" {
            pid = v;
        } else if (k.len() == 2 && k[0] == b"status" && k[1] == b"state") || (k.len() == 1 && k[0] == b"status") {
            st = crate::office::unq(&v);
        }
    }
    if pid.is_empty() || !r.sh.tell_tier(tier, t, m, Some(key), None) {
        return b"failed".to_vec();
    }
    if st == b"working" || st == b"busy" {
        b"queued".to_vec()
    } else {
        b"sent".to_vec()
    }
}

/// kit channel set OLD --to NEW : OLD's name is NEW's from now on (its repos, members, lead go: NEW has its own); - : no more.
/// Not while OLD has a card not done (it would stay under a name no screen lists)
fn chan_to(r: &mut Run, k: &crate::Kit, nm: &[u8], to: &[u8]) -> R<()> {
    let mv = crate::sh::chan_moves(&k.conf);
    let off = to == b"-";
    if off && !mv.contains_key(nm) {
        return die("not_found", bb!("#", nm, " 沒有併進別的頻道"));
    }
    if !off {
        if to == nm || mv.contains_key(to) || mv.values().any(|v| v == nm) {
            return die("usage", bb!("不能把 #", nm, " 併進 #", to, "：要併進一個還在用的頻道，自己也不能是別的頻道併進來的地方"));
        }
        if !crate::office::chan_conf(k).contains_key(to) {
            return die("not_found", bb!("沒有頻道 #", to, "（打 kit channel list 看有哪些）"));
        }
        let raw = crate::office::chan_parents_raw(&k.conf);
        if raw.contains_key(to) && raw.values().any(|v| v == nm) {
            return die("usage", bb!("不能把 #", nm, " 併進 #", to, "：#", nm, " 底下有子頻道，#", to, " 自己是子頻道（只准一層）"));
        }
        let open: Vec<B> = k.task_files().into_iter().filter(|(id, d)| crate::card::Card::from_bytes(id, d).chan().is_some_and(|(c, st)| c == nm && st != b"done")).map(|(id, _)| bb!("#", id)).collect();
        if !open.is_empty() {
            return die("open", bb!("#", nm, " 還有沒做完的任務：", open.join("、".as_bytes()), "。先搬過去（kit task set <編號> channel ", to, "）再併"));
        }
    }
    conf_put(r, nm, &if off { B::new() } else { bb!("channel.", nm, ".to=", to, "\n") }, &[b"repos=", b"agents=", b"lead=", b"to="])?;
    if r.json {
        r.out_json(bb!("{\"name\": ", json_s(nm), ", \"to\": ", if off { b"null".to_vec() } else { json_s(to) }, "}"));
    } else {
        r.say(if off { bb!("#", nm, " 不再併進別的頻道") } else { bb!("#", nm, " 併進 #", to, " 了：之後寫 #", nm, " 的都算 #", to) });
    }
    Ok(())
}

/// (#575) kit channel set NM --parent PP: PP a channel office.conf names, not NM, not merged away, with no parent of its own;
/// NM with no sub-channels of its own (one level), a channel (HAS: or being made by the same set); - : NM has a parent now
fn parent_ok(k: &crate::Kit, nm: &[u8], pp: &[u8], has: bool) -> R<()> {
    let raw = crate::office::chan_parents_raw(&k.conf);
    if pp == b"-" {
        return if raw.contains_key(nm) { Ok(()) } else { die("not_found", bb!("#", nm, " 沒有上層頻道")) };
    }
    if !has {
        return die("not_found", bb!("沒有頻道 #", nm, "（打 kit channel list 看有哪些）"));
    }
    if pp == nm {
        return die("usage", bb!("#", nm, " 不能當自己的上層"));
    }
    if let Some(t) = crate::sh::chan_moves(&k.conf).get(pp) {
        return die("moved", bb!("#", pp, " 併進 #", t, " 了：上層用 #", t));
    }
    if !crate::office::chan_conf(k).contains_key(pp) {
        return die("not_found", bb!("沒有頻道 #", pp, "（打 kit channel list 看有哪些）"));
    }
    if let Some(g) = raw.get(pp) {
        return die("usage", bb!("#", pp, " 自己是 #", g, " 的子頻道：只准一層"));
    }
    let kids: Vec<B> = raw.iter().filter(|(c, v)| v.as_slice() == nm && c.as_slice() != nm).map(|(c, _)| bb!("#", c)).collect();
    if !kids.is_empty() {
        return die("usage", bb!("#", nm, " 底下有子頻道（", kids.join("、".as_bytes()), "）：只准一層"));
    }
    Ok(())
}
/// (#575) office.conf's channel.NM.parent= written (- : out), a line in NM's and the parent's logs saying who did it
fn parent_put(r: &mut Run, nm: &[u8], pp: &[u8]) -> R<()> {
    let old = crate::office::chan_parents_raw(&r.sh.conf).remove(nm);
    let off = pp == b"-";
    conf_put(r, nm, &if off { B::new() } else { bb!("channel.", nm, ".parent=", pp, "\n") }, &[b"parent="])?;
    let _ = r.here_tab();
    let me: B = if !r.hagent.is_empty() { r.hagent.clone() } else if !r.htab.is_empty() { r.htab.clone() } else { "使用者".as_bytes().to_vec() };
    let t = match (&old, off) {
        (Some(o), true) => bb!("#", nm, " 不再是 #", o, " 的子頻道"),
        (Some(o), false) if o.as_slice() != pp => bb!("#", nm, " 的上層從 #", o, " 改成 #", pp),
        _ => bb!("#", nm, " 的上層設成 #", pp),
    };
    let w = bb!("（通知）kit channel set：", t, "（", me, " 改的；只管顯示和代收頻道訊息，成員、通知、核准不變）");
    r.chan_add(nm, b"say", &w, b"")?;
    for o in [old.clone(), if off { None } else { Some(pp.to_vec()) }].into_iter().flatten().collect::<std::collections::BTreeSet<B>>() {
        r.chan_add(&o, b"say", &w, b"")?;
    }
    if r.json {
        r.out_json(bb!("{\"name\": ", json_s(nm), ", \"parent\": ", if off { b"null".to_vec() } else { json_s(pp) }, "}"));
    } else {
        r.say(t);
    }
    Ok(())
}

/// (#599) kit channel order CH [--before CH2] : CH moved before CH2 (none or "": last) in the channels' order (the Herdr office's
/// left column, every machine and the phone); kit channel order CH --member WHO [--before WHO2] : the same in CH's members. The whole
/// order now (the listed first, the rest after: channels by name, members as agents= has them) written back as channel.order= /
/// channel.CH.order=: one move a write, so two screens dragging at once do not undo each other's.
fn order_cmd(r: &mut Run, args: &[B]) -> R<()> {
    let (mut ch, mut mb, mut bf): (Option<B>, Option<B>, Option<B>) = (None, None, None);
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_slice();
        i += 1;
        match a {
            b"--json" => {}
            b"--member" | b"--before" => {
                let Some(x) = args.get(i).cloned() else { return cusage() };
                i += 1;
                let slot = if a == b"--member" { &mut mb } else { &mut bf };
                if slot.replace(x).is_some() {
                    return cusage();
                }
            }
            x if x.starts_with(b"-") || ch.is_some() => return cusage(),
            x => ch = Some(x.to_vec()),
        }
    }
    let Some(ch) = ch else { return cusage() };
    let bf = bf.filter(|x| !x.is_empty());
    let mem = mb.is_some();
    let (cs, ms) = if mem { (vec![&ch], [mb.as_ref(), bf.as_ref()]) } else { (vec![Some(&ch), bf.as_ref()].into_iter().flatten().collect(), [None, None]) };
    if let Some(x) = cs.iter().find(|x| !valid_name(x)) {
        return die("usage", bb!("頻道名稱只能有小寫英文字母、數字、-：", x));
    }
    if let Some(x) = ms.into_iter().flatten().find(|x| !Run::task_who(x)) {
        return die("usage", bb!("成員只能是 agent 名稱、格子或 機器/格子：", x));
    }
    let k = crate::Kit { conf: r.sh.conf.clone(), now: 0.0 };
    let (cf, mv) = (crate::office::chan_conf(&k), crate::sh::chan_moves(&k.conf));
    // the channels kit knows (kit channel list's): office.conf's and the cards'
    let mut known: Vec<B> = cf.keys().filter(|c| !mv.contains_key(*c)).cloned().collect();
    for (id, d) in k.task_files() {
        if let Some((c, _)) = crate::card::Card::from_bytes(&id, &d).chan() {
            let c = mv.get(c).cloned().unwrap_or_else(|| c.to_vec());
            if !c.is_empty() && !known.contains(&c) {
                known.push(c);
            }
        }
    }
    known.sort();
    for c in cs {
        if let Some(t) = mv.get(c) {
            return die("moved", bb!("#", c, " 併進 #", t, " 了：排 #", t));
        }
        if !known.contains(c) {
            return die("not_found", bb!("沒有頻道 #", c, "（打 kit channel list 看有哪些）"));
        }
    }
    let (ord, mo) = crate::office::chan_orders(&k.conf);
    let it = if mem { mb.clone().unwrap() } else { ch.clone() };
    if bf.as_ref() == Some(&it) {
        return die("usage", bb!(it, " 不能放在自己前面"));
    }
    // the order now: the listed (still there) first, the rest after
    let mut v: Vec<B> = if mem {
        let ag = cf.get(&ch).map(|x| x[1].clone()).unwrap_or_default();
        let l = list_add(mo.get(&ch).map_or(&b""[..], |x| x), &ag); // (a member from its role file, not on agents=: kept where it was put)
        l.split(|&c| c == b',').filter(|x| !x.is_empty()).map(|x| x.to_vec()).collect()
    } else {
        ord.iter().filter(|c| known.contains(c)).chain(known.iter().filter(|c| !ord.contains(c))).cloned().collect()
    };
    v.retain(|x| x != &it);
    if let Some(b) = &bf {
        if !v.contains(b) {
            v.push(b.clone()); // (a member kit does not list yet: put last, then this one before it)
        }
    }
    let at = bf.as_ref().and_then(|b| v.iter().position(|x| x == b)).unwrap_or(v.len());
    v.insert(at, it);
    let (nm, key) = if mem { (ch.clone(), bb!("channel.", ch, ".order=")) } else { (B::new(), b"channel.order=".to_vec()) };
    conf_put(r, &nm, &bb!(key, v.join(&b','), "\n"), &[b"order="])?;
    if r.json {
        let a = v.iter().map(|x| json_s(x)).collect::<Vec<_>>().join(&b", "[..]);
        r.out_json(if mem { bb!("{\"name\": ", json_s(&ch), ", \"order\": [", a, "]}") } else { bb!("{\"order\": [", a, "]}") });
    } else if mem {
        r.say(bb!("#", ch, " 的成員順序：", v.join("、".as_bytes())));
    } else {
        r.say(bb!("頻道順序：", v.iter().map(|x| bb!("#", x)).collect::<Vec<_>>().join("、".as_bytes())));
    }
    Ok(())
}

/// kit channel set|join|leave : office.conf's channel.NAME lines (the other lines kept as they are; no LEAD: no lead= line)
fn chan_put(r: &Run, nm: &[u8], rp: &[u8], ag: &[u8], ld: &[u8]) -> R<()> {
    let mut o = bb!("channel.", nm, ".repos=", rp, "\nchannel.", nm, ".agents=", ag, "\n");
    if !ld.is_empty() {
        o.extend_from_slice(&bb!("channel.", nm, ".lead=", ld, "\n"));
    }
    conf_put(r, nm, &o, &[b"repos=", b"agents=", b"lead="])
}
/// office.conf with channel NM's KEYS lines out (NM empty: channel.KEY, #599's channel.order=), NEW at its end
fn conf_put(r: &Run, nm: &[u8], new: &[u8], keys: &[&[u8]]) -> R<()> {
    let f = r.sh.conf.join("office.conf");
    let _ = crate::nf::create_dir_all(&r.sh.conf);
    let mut o = B::new();
    if let Ok(d) = crate::nf::read(&f) {
        let pf = if nm.is_empty() { b"channel.".to_vec() } else { bb!("channel.", nm, ".") };
        for l in lines(&d) {
            let x = l.strip_suffix(b"\r").unwrap_or(l);
            if keys.iter().any(|k| x.starts_with(&bb!(pf, k))) {
                continue;
            }
            o.extend_from_slice(&bb!(l, "\n"));
        }
    }
    o.extend_from_slice(new);
    let tmp = PathBuf::from(format!("{}.{}", f.display(), std::process::id()));
    if crate::nf::write(&tmp, &o).and_then(|_| crate::nf::rename(&tmp, &f)).is_err() {
        let _ = crate::nf::remove_file(&tmp);
        return die("no-write", bb!("寫不進 ", pb(&f)));
    }
    Ok(())
}
