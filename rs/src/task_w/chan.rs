//! kit channel reply NAME ID "話" (#291): a reply line on the channel's log, its asker told over hc; the same lines, hc
//! message and words as unix/kit's cmd_channel reply (chan_msg, chan_reply).

use super::*;

/// kit channel reply ARGS (the words after reply): its exit code; 3: not done here (nothing written)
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
    // the words: --json anywhere before --, after -- words; another -word: usage (bash says it)
    let (mut dd, mut w): (bool, Vec<&[u8]>) = (false, Vec::new());
    for a in args {
        if !dd {
            match a.as_slice() {
                b"--json" => continue,
                b"--" => {
                    dd = true;
                    continue;
                }
                x if x.starts_with(b"-") => return fallback("office-usage"),
                _ => {}
            }
        }
        w.push(a);
    }
    if w.len() < 3 || !valid_name(w[0]) {
        return fallback("office-usage");
    }
    let w3 = w[2..].join(&b' ');
    if w3.iter().all(|&c| matches!(c, b' ' | b'\t' | b'\r' | b'\n')) {
        return fallback("office-usage");
    }
    let mut r = Run::new(&sh, !env("QUIET").is_empty(), false);
    r.json = json;
    crate::sh::json_out(json);
    match reply(&mut r, w[0], w[1], &w3) {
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

fn reply(r: &mut Run, nm: &[u8], p2: &[u8], w3: &[u8]) -> R<()> {
    let (tx, _) = r.task_text(w3, TASK_MAX, false)?;
    let msg = r.chan_msg(nm, p2)?;
    let id = n(n10(p2));
    r.here_tab()?;
    r.chan_add(nm, b"reply", &tx, &id)?;
    let cr = n(r.chan_msgs(nm).len());
    let mut t = msg.2.clone();
    if t.is_empty() {
        t = r.sh.agent_tab(&msg.1).unwrap_or_default();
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
