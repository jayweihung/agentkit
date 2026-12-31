//! (#1303) kit talk pull: the drafts pressed on the site made tasks on the cards' machine, once each, and what became of them
//! told back. What the site must not get out of it: a task nobody pressed for, one of another account's, an old one, one for a
//! root cell, more than ten an hour; its link's token printed; a card's paths, cells or secrets; a link asked again after no.
use crate::ctx::{Ctx, Out, Val};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};

/// the site: the item it gives until it is told how it went, how it misbehaves, what it was asked
#[derive(Default)]
struct Site {
    item: String,
    how: &'static str, // "401" once (then the token a2 does), "403", "302", "deaf" (a report gets a 500), "same" (told, and still gives it)
    refresh: &'static str,
    pic: bool,
    log: Vec<String>,
}
const JPG: [u8; 29] = [0xff, 0xd8, 0xff, 0xc0, 0, 11, 8, 0, 1, 0, 1, 1, 1, 0x11, 0, 0xff, 0xda, 0, 8, 1, 1, 0, 0, 63, 0, 1, 2, 0xff, 0xd9];

fn site(st: Arc<Mutex<Site>>) -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut r = BufReader::new(&s);
            let (mut first, mut n, mut auth) = (String::new(), 0, String::new());
            let _ = r.read_line(&mut first);
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap_or(0) <= 2 {
                    break;
                }
                let (k, v) = h.split_once(':').unwrap_or_default();
                match k.to_ascii_lowercase().as_str() {
                    "content-length" => n = v.trim().parse().unwrap_or(0),
                    "authorization" => auth = v.trim().into(),
                    _ => {}
                }
            }
            let mut body = vec![0u8; n];
            let _ = r.read_exact(&mut body);
            let body = String::from_utf8_lossy(&body).into_owned();
            let w: Vec<&str> = first.split(' ').collect();
            let (m, p) = (w[0], w.get(1).copied().unwrap_or(""));
            let mut st = st.lock().unwrap();
            let p1 = p.strip_prefix("/knowledge/handoff/").unwrap_or(p).split('?').next().unwrap_or("").to_string();
            st.log.push(format!("{m} {p1} {auth} {body}").replace("  ", " ").trim().to_string());
            let hand = p.starts_with("/knowledge/handoff/");
            let mut out = b"{\"ok\":true}".to_vec();
            let code = if hand && st.how == "302" {
                "302 Found\r\nLocation: /elsewhere"
            } else if hand && st.how == "403" {
                "403 Forbidden"
            } else if hand && st.how == "401" && auth != "Bearer a2" {
                "401 Unauthorized"
            } else if p1.ends_with("/report") && st.how == "deaf" {
                "500 Internal Server Error"
            } else if p1 == "to" {
                if st.how == "old" && body.contains("\"what\"") { "422 Unprocessable Entity" } else { "200 OK" }
            } else if p1 == "next" {
                out = format!("{{\"item\": {}}}", if st.item.is_empty() { "null" } else { &st.item }).into_bytes();
                "200 OK"
            } else if p1.contains("/images/") {
                out = JPG.to_vec();
                if st.pic { "200 OK" } else { "404 Not Found" }
            } else if p1.ends_with("/report") {
                if st.how != "same" && (body.contains("\"opened\"") || body.contains("\"failed\"")) {
                    st.item.clear();
                }
                "200 OK"
            } else if p1.ends_with("/links/refresh") {
                out = st.refresh.as_bytes().to_vec();
                "200 OK"
            } else {
                "400 Bad Request"
            };
            let _ = write!(s, "HTTP/1.0 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len()).and_then(|()| s.write_all(&out));
        }
    });
    port
}
/// an item as the site keeps it (its keys in order), and its sum
fn item(id: &str, user: &str, at: &str, to: &str, title: &str, attach: &str) -> String {
    let x = format!("{{\"attach\":[{attach}],\"bounds\":\"只改畫面，不動資料\",\"check\":\"窄視窗截圖看得到全部欄位\",\"goal\":\"報表的欄位不會被切掉\",\"id\":\"{id}\",\"pressed_at\":\"{at}\",\"rev\":2,\"title\":\"{title}\",\"to\":\"{to}\",\"user_id\":{user}}}");
    let sum: String = kit_rs::sha::sha256(x.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    format!("{},\"sha256\":\"{sum}\"}}", x.strip_suffix('}').unwrap())
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("the machine that has the cards is no Windows one");
    }
    t.task_setup();
    let (d, c) = (t.task_dir(), t.task_dir().join("conf"));
    let src = d.join("src");
    t.w(&c.join("machine.yaml"), format!("name: here\nsources:\n  - {}\n", src.to_string_lossy()));
    t.w(&src.join("kit.yaml"), "name: src\n");
    for (a, ti) in [("dev", "報表工程"), ("security", "資安")] {
        t.w(&src.join(format!("agents/{a}.md")), format!("---\nname: {a}\ntitle: {ti}\ndescription: {ti}的事，都在 here；看 /Users/bob/x\nchannels: [reports]\n---\nx\n"));
    }
    let one = |a: &str| format!("{{\"address\":\"{a}\",\"agent\":\"claude-code\",\"state\":\"live\"}}");
    t.w(&d.join("fakehc/ls.json"), format!("{{\"machines\":[],\"terminals\":[{}]}}", [one("t7"), one("t10"), one("root/t1")].join(",")));
    for (a, l) in [("t7", "\"kit.role\":\"dev\""), ("t10", "\"kit.role\":\"dev\",\"kit.root\":\"root/t1\"")] {
        t.w(&d.join(format!("fakehc/get/{a}.json")), format!("{{\"address\":\"{a}\",\"foreground\":{{\"argv\":[\"claude\"],\"name\":\"claude\",\"pid\":7}},\"labels\":{{{l}}}}}\n"));
    }
    t.hc_on();
    let st = Arc::new(Mutex::new(Site::default()));
    let port = site(st.clone());
    t.env("KIT_HAND_SECS", "0");
    let conf = format!("machine=here\nboss=dev\ntalk.site=http://127.0.0.1:{port}\ntalk.user=1\ntalk.card=1\ntalk.from=小幫手\ntalk.place=Site\ntalk.nobook=757,758\nchannel.reports.lead=dev\n");
    let by7 = |t: &mut Ctx, a: &[&str]| {
        t.env("KIT_TAB", "t7");
        let o = t.kit(a);
        t.unenv("KIT_TAB");
        o
    };
    let log = || std::mem::take(&mut st.lock().unwrap().log);
    let set = |i: String, how: &'static str| {
        let mut s = st.lock().unwrap();
        (s.item, s.how) = (i, how);
    };
    let iso = |ago: i64| {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 - ago;
        let o = std::process::Command::new("date").args(if cfg!(target_os = "macos") { vec!["-u".into(), "-r".into(), n.to_string()] } else { vec!["-u".into(), "-d".into(), format!("@{n}")] }).arg("+%Y-%m-%dT%H:%M:%S+00:00").output().unwrap();
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    };
    let cards = |c: &std::path::Path| std::fs::read_dir(c.join("notes/tasks")).map_or(0, |r| r.flatten().filter(|e| e.file_name().to_string_lossy().strip_suffix(".tsv").is_some_and(|x| x.bytes().all(|b| b.is_ascii_digit()))).count());
    let ld = c.join("secret/link");
    let pair = |t: &Ctx| t.w(&ld.join("handoff.json"), "{\"access_token\":\"a1\",\"refresh_token\":\"r1\",\"expires_at\":9999999999}\n");
    by7(t, &["task", "new", "交給格子的那條路", "--channel", "reports", "--goal", "按過的草稿都開成任務", "--bounds", "不動別的任務", "--verify", "按一張看到任務開好"]);

    // ---------- who, and where ----------
    t.w(&c.join("office.conf"), "machine=here\nboss=dev\n");
    let x0 = t.kit(&["talk", "pull"]);
    t.w(&c.join("office.conf"), &conf);
    pair(t); // (linked: only who asks, and where, is in the way)
    let x1 = by7(t, &["talk", "pull"]);
    t.env("HC_PEER", "far");
    let x2 = t.kit(&["talk", "pull"]);
    t.unenv("HC_PEER");
    t.w(&c.join("office.conf"), format!("{conf}tasks=far\n"));
    let x3 = t.kit(&["talk", "pull"]);
    t.w(&c.join("office.conf"), &conf);
    std::fs::remove_file(ld.join("handoff.json")).unwrap();
    let x4 = t.kit(&["talk", "pull"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let l = log();
    t.check(
        "talk pull: not without its settings, not from a cell, another machine, or where the cards are not; never linked: it asks the site nothing",
        [&x0, &x1, &x2, &x3, &x4].iter().all(|x| x.rc != 0) && x4.has("kit link handoff") && l.is_empty(),
        &[&x0, &x1, &x2, &x3, &x4, &l.join("\n")],
    );
    pair(t);
    let h = [t.kit(&["link", "header", "handoff"]), t.kit(&["link", "header", "HANDOFF"]), t.kit(&["link", "Handoff"])];
    // (by another spelling no such link at all, on a disk that tells them apart too)
    t.check("link header handoff, however it is spelled: refused, its token not printed", h.iter().all(|h| h.rc != 0 && !h.has("a1") && !h.has("Bearer")) && h[1].rc == 2 && h[2].rc == 2, &[&h[0], &h[1], &h[2]]);

    // ---------- a press made a task, once ----------
    let doc = "{\"id\":\"doc\",\"kind\":\"doc\",\"size\":4,\"text\":\"第三欄先做\",\"title\":\"談好的\"}";
    let pic = "{\"id\":\"i1\",\"image\":55,\"kind\":\"image\",\"size\":1,\"title\":\"手寫板\"}";
    st.lock().unwrap().pic = true;
    set(item("d11", "1", &iso(5), "here/t7", "報表 / 欄位\\t\\\"切掉\\\"", &format!("{doc},{pic}")), "same");
    let a = t.kit(&["talk", "pull"]);
    let l1 = log();
    let n1 = cards(&c);
    let a2 = t.kit(&["talk", "pull"]);
    let l2 = log();
    let show = t.kit(&["task", "show", "2", "--json"]);
    let pages: Vec<String> = std::fs::read_dir(c.join("notes/tasks/2.pages")).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    t.check(
        "talk pull: whom a task can go to is told (no window onto root's), the press is one task however often it is given, with what goes with it; the card says who wrote it and where it was pressed",
        l1.first().is_some_and(|x| x == "PUT to Bearer a1 {\"to\":[{\"at\":\"here/t7\",\"name\":\"報表工程\",\"what\":\"報表工程的事，都在 主機\",\"lead\":true}]}")
            && l1.iter().any(|x| x == "POST d11/report Bearer a1 {\"state\":\"opened\",\"task\":2,\"line\":\"\"}")
            && l2.iter().any(|x| x.contains("d11/report") && x.contains("\"task\":2"))
            && (n1, cards(&c)) == (2, 2)
            && show.has("小幫手 整理，站長在 Site 按了「要做」。這不算站長的原話")
            && show.has("報表的欄位不會被切掉")
            && pages.iter().filter(|x| x.contains("talk-d11-")).count() == 2,
        &[&a, &a2, &l1.join("\n"), &l2.join("\n"), &show, &pages.join(" ")],
    );
    // (its answer lost: the next round gives the same number)
    set(item("d12", "1", &iso(5), "here/t7", "第二件", ""), "deaf");
    let b = t.kit(&["talk", "pull"]);
    st.lock().unwrap().how = "";
    log();
    let b2 = t.kit(&["talk", "pull"]);
    let l = log();
    t.check("talk pull: a report the site did not take is told again, no second task", b.rc != 0 && b2.rc == 0 && cards(&c) == 3 && l.iter().any(|x| x.contains("d12/report") && x.contains("\"opened\",\"task\":3")), &[&b, &b2, &l.join("\n")]);

    // (pressed again for another cell, one that is gone too, or with other words: the task it was, on its first cell)
    let mut again = vec![];
    for (to, ti) in [("here/t8", "第二件"), ("here/t7", "第二件，改過")] {
        set(item("d12", "1", &iso(5), to, ti, ""), "");
        let o = t.kit(&["talk", "pull"]);
        again.push((o.rc == 0 && log().iter().any(|x| x.contains("d12/report") && x.contains("\"opened\",\"task\":3")), o));
    }
    let f3 = t.read(&c.join("notes/tasks/3.tsv"));
    t.check("talk pull: a draft made a task before is that task, whoever it is pressed for now, and stays with its first cell", again.iter().all(|x| x.0) && cards(&c) == 3 && f3.contains("第二件") && !f3.contains("改過") && !f3.contains("t8"), &[&again[0].1, &again[1].1, &f3]);
    // (what the site said to the list is on file: when, code, code without what and lead, cells, with what, leads)
    let names = || t.read(&c.join("notes/talk/_hand.names")).split_once('\t').map(|x| x.1.trim_end().to_string()).unwrap_or_default();
    let took = names();
    // (a site from before what and lead: the whole list refused, sent again without them)
    set(String::new(), "old");
    let o = t.kit(&["talk", "pull"]);
    let l = log();
    t.check("talk pull: a site that does not take what each is for gets the list without", o.rc == 0 && l.iter().filter(|x| x.starts_with("PUT to ")).count() == 2 && l.iter().any(|x| x == "PUT to Bearer a1 {\"to\":[{\"at\":\"here/t7\",\"name\":\"報表工程\"}]}"), &[&o, &l.join("\n")]);

    let old = names();
    t.check("talk pull: what the site said to the list is kept, numbers only", took.starts_with("200\t200\t") && old.starts_with("422\t200\t") && took.split('\t').count() == 5 && took.bytes().all(|b| b.is_ascii_digit() || b == b'\t'), &[&took, &old]);

    // (lead= as a cell, bare or whole, is that cell; another's is not)
    let mut leads = vec![];
    for (w, n) in [("t7", "1"), ("here/t7", "1"), ("t8", "0")] {
        t.w(&c.join("office.conf"), conf.replace("channel.reports.lead=dev", &format!("channel.reports.lead={w}")));
        set(String::new(), "");
        let o = t.kit(&["talk", "pull"]);
        log();
        leads.push((names().ends_with(&format!("\t1\t1\t{n}")), format!("{w}: {} {}", names(), o.text())));
    }
    t.w(&c.join("office.conf"), &conf);
    t.check("talk pull: a channel's lead= that names a cell, not a role, marks that cell in the list", leads.iter().all(|x| x.0), &[&format!("{leads:#?}")]);

    // ---------- what is not opened ----------
    let long = format!("{{\"id\":\"doc\",\"kind\":\"doc\",\"text\":\"{}\",\"title\":\"長\"}}", "字".repeat(20001));
    let bad = [
        ("its sum", item("d21", "1", &iso(5), "here/t7", "改過的", "").replace("改過的", "再改過")),
        ("another account", item("d22", "2", &iso(5), "here/t7", "別人的", "")),
        ("a day old", item("d23", "1", &iso(86500), "here/t7", "很久以前", "")),
        ("not yet pressed", item("d24", "1", &iso(-900), "here/t7", "還沒到", "")),
        ("root", item("d25", "1", &iso(5), "root/t1", "給主機", "")),
        ("a window onto root", item("d26", "1", &iso(5), "here/t10", "給主機", "")),
        ("nobody", item("d27", "1", &iso(5), "", "沒給誰", "")),
        ("turned around", item("d28", "1", &iso(5), "here/t7", "倒\u{202e}過來", "")),
        ("too long", item("d29", "1", &iso(5), "here/t7", "太長", &long)),
        ("a book not to be read", item("d30", "1", &iso(5), "here/t7", "一本書", "{\"id\":\"s1\",\"kind\":\"book\",\"ref\":{\"id\":758},\"title\":\"書\"}")),
        ("one thing more", item("d31", "1", &iso(5), "here/t7", "多一欄", "{\"id\":\"s1\",\"kind\":\"doc\",\"run\":\"x\",\"text\":\"字\",\"title\":\"書\"}")),
    ];
    let mut opened = vec![];
    for (w, i) in bad {
        set(i, "");
        let o = t.kit(&["talk", "pull"]);
        let l = log();
        if cards(&c) != 3 || !l.iter().any(|x| x.contains("/report") && x.contains("\"state\":\"failed\"")) || l.iter().any(|x| x.contains("\"opened\"")) {
            opened.push(format!("{w}: {} {}", o.text(), l.join(" | ")));
        }
    }
    st.lock().unwrap().pic = false;
    set(item("d32", "1", &iso(5), "here/t7", "圖不見了", pic), "");
    t.kit(&["talk", "pull"]);
    let l = log();
    t.check("talk pull: not opened and said so: its sum wrong, another account's, a day old, not yet, a root cell, a window onto one, nobody, a character that turns it around, too long, a book no cell may read, a field it should not have, a picture gone", opened.is_empty() && cards(&c) == 3 && l.iter().any(|x| x.contains("d32/report") && x.contains("圖已經不在")), &[&opened.join("\n"), &l.join("\n")]);

    let mut l = vec![];
    for id in ["d1/../to", "x1", ""] {
        set(item(id, "1", &iso(5), "here/t7", "編號怪", ""), "");
        t.kit(&["talk", "pull"]);
        l.extend(log());
    }
    t.check("talk pull: a draft whose number is no number opens nothing, and no address is made of it", cards(&c) == 3 && l.len() == 6 && l.iter().all(|x| x.starts_with("PUT to ") || x.starts_with("GET next ")), &[&l.join("\n")]);

    // ---------- what became of them ----------
    by7(t, &["task", "take", "2"]);
    by7(t, &["task", "done", "2", "欄寬在 /Users/bob/a.css，先看 box/t8 的紀錄", "--proof", "#1"]);
    by7(t, &["task", "take", "3"]);
    let off = by7(t, &["task", "take", "3", "--off"]);
    let r = t.kit(&["talk", "pull"]);
    let l = log();
    let r2 = t.kit(&["talk", "pull"]);
    let l2 = log();
    t.check(
        "talk pull: done, with its one line without paths or cells; given back; told once each",
        l.iter().any(|x| x == "POST d11/report Bearer a1 {\"state\":\"done\",\"task\":2,\"line\":\"欄寬在 〔路徑〕，先看 〔格〕 的紀錄\"}")
            && l.iter().any(|x| x == "POST d12/report Bearer a1 {\"state\":\"returned\",\"task\":3,\"line\":\"\"}")
            && !l2.iter().any(|x| x.contains("/report")),
        &[&r, &r2, &l.join("\n"), &l2.join("\n"), &off, &t.read(&c.join("notes/tasks/3.tsv"))],
    );
    let w = |t: &Ctx, n: &str| t.w(&c.join("notes/talk/out").join(n), "收到，下午做\n");
    w(t, "d40-1.txt");
    w(t, "x9-1.txt");
    t.kit(&["talk", "pull"]);
    let l = log();
    let left = std::fs::read_dir(c.join("notes/talk/out")).unwrap().count();
    t.check("talk pull: a cell's word back goes to its draft; one for no draft of the site's goes nowhere", left == 0 && l.iter().filter(|x| x.contains("reply")).collect::<Vec<_>>() == ["POST d40/report Bearer a1 {\"state\":\"reply\",\"n\":1,\"line\":\"收到，下午做\"}"], &[&l.join("\n")]);

    // ---------- the brake ----------
    let f = c.join("notes/talk/_hand.tsv");
    let kept = t.read(&f);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    t.w(&f, format!("{kept}{}", (0..10).map(|i| format!("{}\tbegin\td9{i}\t1\n", now - 60)).collect::<String>()));
    set(item("d50", "1", &iso(5), "here/t7", "第十一件", ""), "");
    let o = t.kit(&["talk", "pull"]);
    log();
    let o2 = t.kit(&["talk", "pull"]);
    let l = log();
    let show = t.kit(&["task", "show", "1", "--json"]);
    t.check("talk pull: an eleventh in an hour is not opened; it stops, asks security once, and neither fetches nor says whom a task can go to", cards(&c) == 3 && l.is_empty() && show.text().matches("一小時超過 10 張").count() >= 1 && show.has("\"agent\": \"security\""), &[&o, &o2, &l.join("\n"), &show]);
    t.w(&f, kept);
    std::fs::remove_file(c.join("notes/talk/_hand.stop")).unwrap();
    let o = t.kit(&["talk", "pull"]);
    t.check("talk pull: looked at (the mark gone), it goes on", cards(&c) == 4, &[&o]);
    let words = t.read(&f);
    t.check("talk pull: its record has no words of a draft", !words.contains("第十一件") && !words.contains("a1") && words.contains("\tbegin\td50\t2\n"), &[&words]);

    // ---------- the link ----------
    log();
    set(String::new(), "302");
    let o = t.kit(&["talk", "pull"]);
    let l = log();
    t.check("talk pull: sent on to another address it does not go there", o.rc != 0 && !l.iter().any(|x| x.contains("elsewhere")), &[&o, &l.join("\n")]);
    // (this machine as the site knows it: what refreshes a pair)
    t.w(&ld.join(format!("127.0.0.1:{port}.id")), "m1\n");
    t.w(&ld.join(format!("127.0.0.1_{port}.id")), "m1\n");
    st.lock().unwrap().refresh = "{\"access_token\":\"a2\",\"refresh_token\":\"r2\",\"expires_in\":3600}";
    set(item("d60", "1", &iso(5), "here/t7", "換過登入", ""), "401");
    let o = t.kit(&["talk", "pull"]);
    let l = log();
    t.check("talk pull: a token the site no longer takes is refreshed once, and it goes on", o.rc == 0 && cards(&c) == 5 && l.iter().filter(|x| x.contains("links/refresh")).count() == 1, &[&o, &l.join("\n")]);
    // his stop: the refresh says revoked
    t.w(&ld.join("handoff.json"), "{\"access_token\":\"a1\",\"refresh_token\":\"r1\",\"expires_at\":1}\n");
    st.lock().unwrap().refresh = "{\"detail\":{\"error\":\"revoked\"}}";
    t.w(&ld.join("handoff.asked"), "1\n");
    let o = t.kit(&["talk", "pull"]);
    log();
    let o2 = t.kit(&["talk", "pull"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let l = log();
    let show = t.kit(&["task", "show", "1", "--json"]);
    let acts = |o: &Out| o.text().matches("\"text\": \"交給格子的連結停了").count();
    let n = acts(&show);
    t.check("talk pull: he stopped the link: nothing is asked of the site again, not even a link; one action says so", o.rc != 0 && o2.has("kit link handoff") && l.is_empty() && n >= 1 && show.text().matches("交給格子的連結停了").count() == by_count(&show), &[&o, &o2, &l.join("\n"), &show as &dyn Val]);
    // 403: the same
    std::fs::remove_file(ld.join("handoff.stopped")).unwrap();
    pair(t);
    set(String::new(), "403");
    t.kit(&["talk", "pull"]);
    log();
    let o = t.kit(&["talk", "pull"]);
    let l = log();
    t.check("talk pull: a link that may not do this (403) is stopped too", o.rc != 0 && l.is_empty() && ld.join("handoff.stopped").is_file(), &[&o, &l.join("\n")]);
    // its 30 days up: asked once a day
    std::fs::remove_file(ld.join("handoff.stopped")).unwrap();
    set(String::new(), "");
    let mut asked = vec![];
    for at in [now.to_string(), "1".into()] {
        let _ = std::fs::remove_file(ld.join("handoff.json"));
        t.w(&ld.join("handoff.asked"), format!("{at}\n"));
        t.kit(&["talk", "pull"]);
        let mut l = log();
        for _ in 0..if at == "1" { 100 } else { 10 } {
            std::thread::sleep(std::time::Duration::from_millis(100));
            l.extend(log());
            if !l.is_empty() {
                break;
            }
        }
        asked.push(l.iter().filter(|x| x.contains("/api/v1/auth/links") && x.contains("[\"handoff\"]")).count());
    }
    t.check("talk pull: the link's days up: asked of him again, not twice a day", asked == [0, 1], &[&format!("{asked:?}")]);
}
/// how often a card says it, once an action: the same words in its thread and among its actions
fn by_count(o: &Out) -> usize {
    o.text().matches("交給格子的連結停了").count().min(3)
}
