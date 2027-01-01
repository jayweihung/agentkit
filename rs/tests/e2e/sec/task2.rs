//! kit task, continued (tests/sh/task2.sh and tests/ps/task2.ps1): the cards on another machine (office.conf tasks=, machine=:
//! kit task, pending, channel, event there over hc exec), structured waits and the one event inlet (kit task act --wait, kit
//! event, office patrol). The two old scripts did their steps in their own order on their own cards, so each OS keeps its own
//! flow: Linux/Mac's (sh) and Windows' (ps). What compared kit.ps1 with kit (sh's if [ -n "$PWSH" ] blocks) is not here.
#[path = "../task_env.rs"]
mod task_env;
use crate::ctx::{Ctx, Out};
use std::path::{Path, PathBuf};
use task_env::*;

/// the lines of a card whose kind is K
fn lines_of(card: &str, k: &str) -> Vec<String> {
    card.lines().filter(|l| l.split('\t').nth(1) == Some(k)).map(String::from).collect()
}

pub fn run(t: &mut Ctx) {
    let x = task_setup(t);
    if t.win() {
        ps(t, &x)
    } else {
        sh(t, &x)
    }
}

/// tk ARGS with HC_TERMINAL_ID=TAB (2>&1)
fn tt(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    let mut v = vec!["task"];
    v.extend_from_slice(a);
    at(t, tab, &v)
}
/// tk ARGS with HC_TERMINAL_ID=TAB (2>/dev/null)
fn tto(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    let mut v = vec!["task"];
    v.extend_from_slice(a);
    at_out(t, tab, &v)
}
/// KIT_TAB=TAB kit ARGS (2>&1)
fn kt(t: &mut Ctx, tab: &str, a: &[&str]) -> Out {
    t.env("KIT_TAB", tab);
    let o = t.kit(a);
    t.unenv("KIT_TAB");
    o
}
/// the error code of a JSON error
fn code(o: &Out) -> String {
    jp(o).at("error.code").s().to_string()
}
/// grep "\tKIND\t" FILE | cut -f…
fn grep_cut(p: &Path, kind: &str, f: &[usize]) -> String {
    file_lines(p).iter().filter(|l| l.contains(&format!("\t{kind}\t"))).map(|l| cut(l, f)).collect::<Vec<_>>().join("\n")
}
fn has(p: &Path, s: &str) -> bool {
    std::fs::read_to_string(p).unwrap_or_default().contains(s)
}
/// the newest card's number in TD
fn last_card(td: &Path) -> u64 {
    card_ids(td).last().copied().unwrap_or(0)
}
/// ls TD | wc -l
fn ls_n(d: &Path) -> usize {
    std::fs::read_dir(d).map(|r| r.flatten().filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count()).unwrap_or(0)
}
/// the wait lines of a card: "K:<eta - time or none>" each (awk split($6, a, "|")); with TEXT: "<text> K:…"
fn waits(p: &Path, text: bool) -> Vec<String> {
    kind_lines(p, "wait")
        .iter()
        .map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            let (k, e) = c.get(5).and_then(|x| x.split_once('|')).unwrap_or((c.get(5).copied().unwrap_or(""), ""));
            let d = if e.is_empty() { "none".to_string() } else { (e.parse::<i64>().unwrap_or(0) - c[0].parse::<i64>().unwrap_or(0)).to_string() };
            if text {
                format!("{} {k}:{d}", c.get(4).copied().unwrap_or(""))
            } else {
                format!("{k}:{d}")
            }
        })
        .collect()
}

// ---------- a small pattern match for grep -E lines: D one digit, N [0-9]+, X [0-9a-f]+, C [a-z0-9-]+, A .* ----------
const D: char = '\u{1}';
const N: char = '\u{2}';
const A: char = '\u{3}';
const X: char = '\u{4}';
const C: char = '\u{5}';
fn gm(s: &[char], p: &[char]) -> bool {
    let Some(&c) = p.first() else { return s.is_empty() };
    let run = |f: fn(char) -> bool| (1..=s.len()).take_while(|&i| f(s[i - 1])).any(|i| gm(&s[i..], &p[1..]));
    match c {
        D => s.first().is_some_and(|x| x.is_ascii_digit()) && gm(&s[1..], &p[1..]),
        N => run(|x| x.is_ascii_digit()),
        X => run(|x| x.is_ascii_digit() || ('a'..='f').contains(&x)),
        C => run(|x| x.is_ascii_digit() || x.is_ascii_lowercase() || x == '-'),
        A => (0..=s.len()).any(|i| gm(&s[i..], &p[1..])),
        _ => s.first() == Some(&c) && gm(&s[1..], &p[1..]),
    }
}
/// LINE is PAT, whole (grep -x, or ^…$)
fn whole(l: &str, p: &str) -> bool {
    gm(&l.chars().collect::<Vec<_>>(), &p.chars().collect::<Vec<_>>())
}
/// PAT somewhere in LINE (grep -E)
fn part(l: &str, p: &str) -> bool {
    whole(l, &format!("{A}{p}{A}"))
}
/// a log line "exec --on store .* -- TAIL"
fn exec_line(l: &str, tail: &str) -> bool {
    whole(l, &format!("exec --on store {A} -- {tail}"))
}

// ---------- Linux, Mac: tests/sh/task2.sh ----------
/// the card machine: its config (office.conf tasks=store, machine=far1), the fake hc that runs kit there (F2)
struct Far {
    far: PathBuf,
    f2: PathBuf,
    conf: PathBuf,
}
/// fk: kit in W with PATH="$F2:$PATH" HC_TERMINAL_ID=t5 AGENTKIT_CONFIG=FAR (+ ENV), RUN's way (kit, kit_out, kit_in, run)
fn fk(t: &mut Ctx, f: &Far, env: &[(&str, &str)], run: impl FnOnce(&Ctx) -> Out) -> Out {
    t.path_first(&[&f.f2]);
    t.env("HC_TERMINAL_ID", "t5");
    t.env("AGENTKIT_CONFIG", &f.far);
    for (k, v) in env {
        t.env(k, v);
    }
    let o = run(t);
    for (k, _) in env {
        t.unenv(k);
    }
    t.unenv("HC_TERMINAL_ID");
    t.env("AGENTKIT_CONFIG", &f.conf);
    t.path_reset();
    o
}
/// kg: kit in W with PATH="$FHG:$PATH" AGENTKIT_CONFIG=$TK/cg (+ ENV)
fn kg(t: &mut Ctx, fhg: &Path, cg: &Path, conf: &Path, env: &[(&str, &str)], out: bool, a: &[&str]) -> Out {
    t.path_first(&[fhg]);
    t.env("AGENTKIT_CONFIG", cg);
    for (k, v) in env {
        t.env(k, v);
    }
    let o = if out { t.kit_out(a) } else { t.kit(a) };
    for (k, _) in env {
        t.unenv(k);
    }
    t.env("AGENTKIT_CONFIG", conf);
    t.path_reset();
    o
}
fn chmod_x(p: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = p;
}

fn sh(t: &mut Ctx, x: &Tk) {
    let td = &x.td;
    let kit = t.kit_rs().to_string_lossy().into_owned();
    let fhc_bin = x.fhc.join("bin");
    // ---------- the cards on another machine: office.conf tasks=, machine=; kit task there over hc exec (kit 0.29.0, kit api 1.36) ----------
    let f = Far { far: x.tk.join("far"), f2: x.tk.join("fhc2"), conf: x.conf.clone() };
    t.w(&f.far.join("tabs/t5/tab.tsv"), "agent\tdev5\n");
    t.w(&f.far.join("office.conf"), "tasks=store\nmachine=far1\n");
    // a fake hc: exec --on store runs kit with the card machine's config, its --env only (as a real one there would)
    let f2log = f.f2.join("log");
    t.w(
        &f.f2.join("hc"),
        format!(
            "#!/bin/sh\ncase \"$*\" in *--help) echo \"--ttl\"; exit 0;; esac\nprintf \"%s\\n\" \"$*\" | sed -E \"s/ [0-2][0-9]:[0-5][0-9] / /\" >> \"{}\"\n[ \"$1\" = exec ] || {{ echo \"{{\\\"queued\\\":true}}\"; exit 0; }}\n[ \"$3\" = store ] || {{ echo \"{{\\\"error\\\":{{\\\"kind\\\":\\\"machine_unknown\\\"}}}}\" >&2; exit 4; }}\nshift 3; unset HC_TERMINAL_ID KIT_TAB KIT_AGENT KIT_TAB_TASK\nwhile [ \"$1\" != -- ]; do [ \"$1\" = --env ] && export \"$2\"; shift 2; done\nshift 2; cd / && PATH=\"{}:$PATH\" AGENTKIT_CONFIG=\"{}\" exec \"{}\" \"$@\"\n",
            f2log.display(),
            fhc_bin.display(),
            x.conf.display(),
            kit
        ),
    );
    chmod_x(&f.f2.join("hc"));
    let (o, j) = (fk(t, &f, &[], |t| t.kit_out(&["office", "patrol"])), fk(t, &f, &[], |t| t.kit_out(&["office", "patrol", "--json"])));
    t.check(
        "far office patrol: the cards' patrol is the tasks= machine's: this machine's upkeep only, said so; --json: none stuck (#492)",
        o.rc == 0 && o.text().contains("（卡在 store，巡邏由那台跑；這裡只做了這台的維護）") && j.rc == 0 && j.text().trim() == r#"{"stuck": [], "unwired": [], "repeats": []}"#,
        &[&o.text(), &j.text()],
    );
    // (#1150) hc stopped waiting (124): the kit there may have written it: never said it was not
    let slow = x.tk.join("fhc124/hc");
    t.w(&slow, "#!/bin/sh\necho \"[hc] timed out after 60066 ms: ended\" >&2\nexit 124\n");
    chmod_x(&slow);
    let fs = Far { far: f.far.clone(), f2: x.tk.join("fhc124"), conf: f.conf.clone() };
    let o = fk(t, &fs, &[], |t| t.kit(&["task", "say", "1", "寫到了沒"]));
    t.check(
        "far task: hc timed out: may be written, look before doing it again; not 這次沒寫到 (#1150)",
        o.rc == 1 && o.has("放任務卡的 store 60 秒內沒回完") && o.has("可能已經寫進去了，先看那張任務上有沒有") && !o.has("沒寫到"),
        &[&o],
    );
    t.w(&f2log, "");
    let f2l = |t: &Ctx| t.read(&f2log).lines().map(String::from).collect::<Vec<_>>();
    let out = fk(t, &f, &[], |t| t.kit_out(&["task", "new", "遠端開的", "--json"]));
    let j = jp(&out);
    let n = format!("{}", j.at("id").n() as i64);
    t.check(
        "far task new: run on the tasks= machine with hc exec, as <machine>/<tab> and its agent; this folder's channel; nothing written here",
        out.rc == 0
            && j.at("title").is_s("遠端開的")
            && j.at("channel").is_s("my-repo")
            && j.at("thread.0.agent").is_s("dev5")
            && j.at("thread.0.tab").is_s("far1/t5")
            && f2l(t).iter().any(|l| l == "exec --on store --timeout 60 --env KIT_TASKS_HERE=1 --env KIT_TAB=far1/t5 --env KIT_AGENT=dev5 --env KIT_REPO=my-repo -- kit task new 遠端開的 --json")
            && !f.far.join("notes/tasks").is_dir(),
        &[&out, &f2l(t).join("\n")],
    );
    // (#932) what a cell there put off to a time, asked for by its own machine's patrol; the hint said there, its account's use there
    t.w(&f.far.join("tabs/t5/tab.tsv"), "agent\tdev5\ntool\tclaude\noauth\t1\n");
    let c = fk(t, &f, &[], |t| t.kit_out(&["task", "new", "延後的卡", "--json"]));
    let pn = format!("{}", jp(&c).at("id").n() as i64);
    let w0 = fk(t, &f, &[], |t| t.kit(&["task", "act", &pn, "write the pages", "--agent", "far1/t5", "--wait", "time:2030-12-31T23:59"]));
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    t.w(f.far.join("claude-token/usage-1"), format!("{at}\tallowed\t{0}\t-\t-\t95.0\t{0}\n", at + 90000));
    let w1 = fk(t, &f, &[], |t| t.kit(&["task", "act", &pn, "check them", "--agent", "far1/t5", "--wait", "time:2030-12-31T23:58"]));
    let _ = std::fs::remove_dir_all(f.far.join("claude-token"));
    let p0 = fk(t, &f, &[], |t| t.kit_out(&["task", "stopcheck", "--put-off", "0"]));
    let p1 = fk(t, &f, &[], |t| t.kit_out(&["task", "stopcheck", "--put-off", &(at + 9000).to_string()]));
    t.check(
        "far task stopcheck --put-off: the cards' machine says what this cell put off since then, nothing for a later time; act --wait time: with its account nearly used up: the hint, said on its own machine (#932)",
        p0.rc == 0 && p0.text().trim_end() == format!("#{pn}/1 write the pages（等到 12/31 23:59）\n#{pn}/2 check them（等到 12/31 23:58）") && p1.rc == 0 && p1.text().is_empty()
            && w0.rc == 0 && !w0.has("快用完了") && w1.rc == 0 && w1.text().matches("快用完了").count() == 1,
        &[&p0, &p1, &w0, &w1],
    );
    fk(t, &f, &[], |t| t.kit(&["task", "done", &pn, "下次早點說", "--proof", "測過#1", "--all"]));
    t.w(&f.far.join("tabs/t5/tab.tsv"), "agent\tdev5\n");
    // (#385 行動 66) opened under a name (KIT_TAB=rev-named): the card machine still hears its hc terminal, far1/t5
    t.w(&f.far.join("tabs/rev-named/tab.tsv"), "agent\tdev5\n");
    let o = fk(t, &f, &[("KIT_TAB", "rev-named")], |t| t.kit_out(&["task", "show", &n, "--json"]));
    let last = f2l(t).last().cloned().unwrap_or_default();
    t.check(
        "far task: a tab opened under a name goes to the card machine as <machine>/<its hc terminal> (#385)",
        o.rc == 0 && last == format!("exec --on store --timeout 60 --env KIT_TASKS_HERE=1 --env KIT_TAB=far1/t5 --env KIT_AGENT=dev5 --env KIT_REPO=my-repo -- kit task show {n} --json"),
        &[&o, &last],
    );
    // (#1040) a card over what hc exec keeps (8 MB), one more line on it after every call: whole, of one moment; what has no parts: refused
    let big = jp(&fk(t, &f, &[], |t| t.kit_out(&["task", "new", "很大的卡", "--json"]))).at("id").n() as i64;
    let card = f.conf.join(format!("notes/tasks/{big}.tsv"));
    let row = |x: &str| format!("1798039224\treply\tdev5\tfar1/t5\t{x}\t\n");
    let c0 = t.read(&card) + &(0..9000).map(|i| row(&format!("第 {i} 則 {}", "字".repeat(330)))).collect::<String>();
    t.w(&card, &c0);
    let cap = x.tk.join("fhccap");
    t.w(&cap.join("hc"), format!("#!/bin/sh\no=\"{0}/out\"\n\"{1}/hc\" \"$@\" > \"$o\"; r=$?\nhead -c 8388608 \"$o\"\n[ $(wc -c < \"$o\") -le 8388608 ] || echo \"[hc] output cut: kept the first 8 MB of stdout, 1 MB of stderr\" >&2\n[ \"$1\" != exec ] || cat \"{0}/row\" >> \"{2}\"\nexit $r\n", cap.display(), f.f2.display(), card.display()));
    chmod_x(&cap.join("hc"));
    t.w(&cap.join("row"), row("中間又多一則"));
    let fc = Far { far: f.far.clone(), f2: cap, conf: f.conf.clone() };
    let o = fk(t, &fc, &[], |t| t.kit_out(&["task", "show", &big.to_string(), "--json"]));
    let j = o.text().trim_end().to_string();
    let mid = jp(&o).at("thread").arr().iter().filter(|e| e.at("text").is_s("中間又多一則")).count();
    let plain = fk(t, &fc, &[], |t| t.kit(&["task", "show", &big.to_string(), "--all"]));
    t.check(
        "far task show --json over hc exec's 8 MB: read in parts, whole and of one moment; without --json: refused, never half (#1040)",
        o.rc == 0 && j.len() > 9 << 20 && j.ends_with('}') && jp(&o).at("id").n() as i64 == big && j.matches("則 字").count() == 9000 && mid == 1
            && plain.rc == 1 && plain.has("超過 8 MB") && !plain.has("第 1 則"),
        &[&o.rc.to_string(), &j.len().to_string(), &mid.to_string(), &plain.text().chars().take(300).collect::<String>()],
    );
    fk(t, &f, &[], |t| t.kit(&["task", "done", &big.to_string(), "無", "--proof", "測過#1", "--all"]));
    let _ = std::fs::remove_file(&card);
    // (#466) root's cell in root's own core (KIT_TAB=root/t9 from a program here): as it is only when the approvers' list here
    // names that whole address server-root; another of its cells, a reviewer's, no list: under this machine, as before
    let oc = t.read(&f.far.join("office.conf"));
    let rl = f.far.join("roles");
    t.w(&rl, "root/t9 server-root herdr\nbox/t2 reviewer herdr\n");
    let says = |t: &mut Ctx, conf: &str, tab: &str| {
        t.w(&f.far.join("office.conf"), conf);
        fk(t, &f, &[("KIT_TAB", tab), ("HC_TERMINAL_ID", "")], |t| t.kit_out(&["task", "show", &n, "--json"]));
        let l = f2l(t).last().cloned().unwrap_or_default();
        l.split(" --env ").find_map(|x| x.strip_prefix("KIT_TAB=")).unwrap_or("-").to_string()
    };
    let listed = format!("{oc}approvers={}\n", rl.display());
    let got = [says(t, &listed, "root/t9"), says(t, &listed, "root/t8"), says(t, &listed, "box/t2"), says(t, &oc, "root/t9")];
    t.w(&f.far.join("office.conf"), &oc);
    t.check(
        "far task: KIT_TAB=root/t9 goes as it is only when the approvers' list here names root/t9 server-root (#466)",
        got == ["root/t9", "far1/root/t8", "far1/box/t2", "far1/root/t9"],
        &[&got.join("\n")],
    );
    // (#492) a service naming itself with this machine (setup-approved: HC_TERMINAL_ID=home/setup-approved): the machine not twice
    let o = fk(t, &f, &[("HC_TERMINAL_ID", "far1/svc")], |t| t.kit_out(&["task", "show", &n, "--json"]));
    let last = f2l(t).last().cloned().unwrap_or_default();
    t.check(
        "far task: HC_TERMINAL_ID with this machine's name already goes as that, not <machine>/<machine>/… (#492)",
        o.rc == 0 && last.contains(" --env KIT_TAB=far1/svc ") && !last.contains("far1/far1"),
        &[&o, &last],
    );
    let lb = t.home().join(".local/bin");
    let _ = std::fs::create_dir_all(&lb);
    let _ = std::fs::copy(f.f2.join("hc"), lb.join("hc")); // ssh without a login shell: no ~/.local/bin (nor the stub hc) on PATH
    t.env("PATH", "/usr/bin:/bin");
    t.env("HC_TERMINAL_ID", "t5");
    t.env("AGENTKIT_CONFIG", &f.far);
    // (kit-rs puts ~/.local/bin on PATH itself, first thing: no launcher before it)
    let out = t.run(&t.kit_rs().to_string_lossy(), &["task", "show", &n, "--json"]);
    t.unenv("HC_TERMINAL_ID");
    t.env("AGENTKIT_CONFIG", &x.conf);
    t.path_reset();
    let _ = std::fs::remove_file(lb.join("hc"));
    t.check("far: ~/.local/bin not on PATH (ssh, no login shell): kit still finds hc there", jp(&out).at("id").is_n(n.parse().unwrap_or(0.0)), &[&out]);
    let o1 = fk(t, &f, &[], |t| t.kit(&["task", "take", &n]));
    let j = show(t, &n);
    let t5 = f.far.join("tabs/t5/tab.tsv");
    t.check(
        "far task take: the card says far1/t5 (dev5) took it, this tab.tsv here says task N, no tab made on the card machine",
        o1.rc == 0 && o1.text() == format!("接下任務 #{n}（這格的 task 是 {n}）") && file_lines(&t5).iter().any(|l| *l == format!("task\t{n}")) && j.at("agents").strs_are(&["dev5"]) && j.at("tabs").strs_are(&["far1/t5"]) && j.at("state").is_s("doing") && !x.conf.join("tabs/far1").is_dir(),
        &[&o1, &t.read(&t5)],
    );
    tk(t, &["act", &n, "給 dev5", "--agent", "dev5"]);
    tk(t, &["act", &n, "給這格", "--agent", "far1/t5"]);
    tk(t, &["act", &n, "給別人", "--agent", "qa"]);
    let o2 = fk(t, &f, &[], |t| t.kit(&["task", "stopcheck"]));
    let o3 = fk(t, &f, &[], |t| t.kit_out(&["task", "stopcheck", "--json"]));
    let h1 = fk(t, &f, &[], |t| t.kit_in("{}", &["task", "stopcheck", "--hook"]));
    let h2 = fk(t, &f, &[], |t| t.kit_in("{}", &["task", "stopcheck", "--hook"]));
    let hj = jp(&h1);
    // (#962) a 先停 written there: this cell's Stop hook asks nothing of the card, a look still lists it; its words read with --mid
    let nf = x.conf.join("notes/all.tsv");
    t.w(&nf, format!("{}\tsend\t1\t{}\t1\t\t\t\t要重開機\n", now() - 60, now() + 3000));
    let (sf, sc) = (t5.clone(), t.read(&t5));
    t.w(&sf, sc.lines().filter(|l| !l.starts_with("stopcheck\t")).map(|l| format!("{l}\n")).collect::<String>());
    let w1 = fk(t, &f, &[], |t| t.kit_in("{}", &["task", "stopcheck", "--hook"]));
    let w2 = fk(t, &f, &[], |t| t.kit(&["task", "stopcheck"]));
    let w3 = fk(t, &f, &[("KIT_MID_EVERY", "0")], |t| t.kit_out(&["task", "stopcheck", "--mid"]));
    let w4 = fk(t, &f, &[], |t| t.kit(&["office", "all", "我也要說"]));
    let w5 = fk(t, &f, &[], |t| t.kit(&["office", "all"]));
    let held = t.read(&nf).lines().filter(|l| l.ends_with("\theld\t1\tfar1/t5")).count();
    let _ = std::fs::remove_file(&nf);
    t.w(&sf, sc);
    t.check(
        "far: a 先停 holds there too: the Stop hook lets it stop, kept to be woken; stopcheck still lists; --mid shows the notice; the notices looked at from here, not sent (#962)",
        w1.text().is_empty() && w2.has("行動 #2 給這格") && !w2.has("stopped") && w3.has("[全體通知 #1] 要重開機") && !w3.has("行動 #2") && w4.rc == 1 && w4.has("只能在放任務卡那台發") && w5.rc == 0 && w5.has("\"text\": \"要重開機\"") && held == 1,
        &[&w1, &w2, &w3, &w4, &w5, &held.to_string()],
    );
    t.check(
        "far task stopcheck: the actions given to its agent or to <machine>/<tab>; --hook blocks once (the key in this tab.tsv here)",
        o2.text() == format!("任務 #{n} 還有：行動 #1 給 dev5\n任務 #{n} 還有：行動 #2 給這格")
            && jp(&o3).is(&format!(r#"{{"left":[{{"id":{n},"kind":"act","k":1,"text":"給 dev5"}},{{"id":{n},"kind":"act","k":2,"text":"給這格"}}]}}"#))
            && hj.at("decision").is_s("block")
            && hj.at("reason").s().contains("行動 #2 給這格")
            && h2.text().is_empty()
            && file_lines(&t5).iter().any(|l| *l == format!("stopcheck\t{n}:act:1,{n}:act:2")),
        &[&o2, &o3, &h1, &h2],
    );
    // (#453) its wait came: 先做 there too, first (it was dropped: the far tab never saw it)
    tk(t, &["act", &n, "等 CI 這格做", "--agent", "far1/t5", "--wait", "on:far5"]);
    t.kit(&["event", "on", "far5", "done"]); // (on: not ci: the patrol below counts ci as never sent)
    let o5 = fk(t, &f, &[], |t| t.kit(&["task", "stopcheck"]));
    // (#454) --mid (PostToolUse): what came since the last stop (stopcheck: 1, 2) told once as context; then again within 5 min: not
    t.env("KIT_MID_EVERY", "0");
    // (#854) a cell with no way to mark an action: not told; the same told to m1 right after
    t.env("KIT_ONLY", "mcp__x__next_job,mcp__x__finish_job");
    let m0 = fk(t, &f, &[], |t| t.kit_out(&["task", "stopcheck", "--mid"]));
    t.unenv("KIT_ONLY");
    // (#829) the same tool call made by a subagent of the cell (agent_id): not told; nor may it mark, take or close; the main one may
    let sa = r#"{"hook_event_name":"PostToolUse","agent_id":"a1b2","agent_type":"general-purpose","tool_name":"Bash","tool_input":{"command":"ls"},"tool_response":{"stdout":"x"}}"#;
    let ms = fk(t, &f, &[], |t| t.kit_in(sa, &["task", "stopcheck", "--mid"]));
    let pre = |who: &str, cmd: &str| format!(r#"{{"hook_event_name":"PreToolUse",{who}"tool_name":"Bash","tool_input":{{"command":"{cmd}"}}}}"#);
    let (sub, main) = (r#""agent_id":"a1b2","agent_type":"general-purpose","#, r#""agent_type":"boss","#);
    let s1 = fk(t, &f, &[], |t| t.kit_in(&pre(sub, "cd /tmp && kit task done 888"), &["task", "sendcheck", "--hook"]));
    let s2 = fk(t, &f, &[], |t| t.kit_in(&pre(sub, "kit task act 888 849 done --proof x"), &["task", "sendcheck", "--hook"]));
    let s3 = fk(t, &f, &[], |t| t.kit_in(&pre(sub, "kit task show 888"), &["task", "sendcheck", "--hook"]));
    let s4 = fk(t, &f, &[], |t| t.kit_in(&pre(main, "kit task done 888"), &["task", "sendcheck", "--hook"]));
    let why = |o: &Out| jp(o).at("hookSpecificOutput.permissionDecisionReason").s().to_string();
    t.check(
        "a subagent's tool call (agent_id): not told what the cell has to do, and kit task done, act N K done refused with 回報給主對話; kit task show, and the main conversation's done: let through (#829)",
        ms.rc == 0 && ms.text().is_empty() && why(&s1).starts_with("「kit task done 888」") && why(&s1).contains("回報給主對話") && why(&s2).starts_with("「kit task act 888 849 done」")
            && s3.text().is_empty() && s4.text().is_empty(),
        &[&ms, &s1, &s2, &s3, &s4],
    );
    let m1 = fk(t, &f, &[], |t| t.kit_out(&["task", "stopcheck", "--mid"]));
    let m2 = fk(t, &f, &[], |t| t.kit_out(&["task", "stopcheck", "--mid"]));
    t.unenv("KIT_MID_EVERY");
    tk(t, &["act", &n, "又一件", "--agent", "far1/t5"]);
    let m3 = fk(t, &f, &[], |t| t.kit_out(&["task", "stopcheck", "--mid"]));
    tk(t, &["act", &n, "5", "drop", "--why", "測完"]);
    t.check(
        "stopcheck --mid: an action that came since the last stop, as PostToolUse's additionalContext, once; within KIT_MID_EVERY (300 s): nothing (#454)",
        jp(&m1).at("hookSpecificOutput.hookEventName").is_s("PostToolUse")
            && jp(&m1).at("hookSpecificOutput.additionalContext").s().ends_with(&format!("：先做（等的到了）：任務 #{n} 還有：行動 #4 等 CI 這格做（等的 on:far5 到了：done）"))
            && m0.rc == 0 && m0.text().is_empty() && m2.text().is_empty() && m3.text().is_empty(),
        &[&m0, &m1, &m2, &m3],
    );
    // (#492) what a message in its conversation gave it in full, or said came: not told again; one that no message gave, one only
    // spoken of, one whose message a tool printed: told
    for w in ["訊息送過的", "只提到的", "沒送過的", "工具印過的"] {
        tk(t, &["act", &n, w, "--agent", "far1/t5"]);
    }
    tk(t, &["act", &n, "等的送過的", "--agent", "far1/t5", "--wait", "on:far6"]);
    t.kit(&["event", "on", "far6", "done"]);
    let tr = t.dir().join("mid-tr.jsonl");
    t.w(&tr, [
        format!(r#"{{"type":"attachment","attachment":{{"type":"queued_command","prompt":"[#herdr #{n}] 行動 #6 派給你了：訊息送過的"}}}}"#),
        format!(r#"{{"type":"user","message":{{"role":"user","content":"[#herdr #{n}] 行動 #7 我改好了"}}}}"#),
        format!(r#"{{"type":"user","message":{{"role":"user","content":[{{"type":"tool_result","content":"[#herdr #{n}] 行動 #9 派給你了：工具印過的"}}]}}}}"#),
        format!(r#"{{"type":"user","message":{{"role":"user","content":"[#herdr #{n}] 等的事到了：on far6 done → 行動 #10：等的送過的（kit task show {n} --act 10）"}}}}"#),
        String::new(),
    ].join("\n"));
    t.env("KIT_MID_EVERY", "0");
    let m4 = fk(t, &f, &[], |t| t.kit_in(&format!(r#"{{"hook_event_name":"PostToolUse","transcript_path":"{}"}}"#, tr.display()), &["task", "stopcheck", "--mid"]));
    t.unenv("KIT_MID_EVERY");
    for k in ["6", "7", "8", "9", "10"] {
        tk(t, &["act", &n, k, "drop", "--why", "測完"]);
    }
    let w4 = jp(&m4).at("hookSpecificOutput.additionalContext").s().to_string();
    t.check(
        "stopcheck --mid: an action a message in the conversation gave, or said came, is not told again; the others are (#492)",
        w4.contains("只提到的") && w4.contains("沒送過的") && w4.contains("工具印過的") && !w4.contains("訊息送過的") && !w4.contains("等的送過的"),
        &[&m4],
    );
    // (#1150) a source it cannot reach: 3 times by one cell, then an action on miss_task='s card, once; the cell told so
    let of = f.conf.join("office.conf");
    let of0 = std::fs::read_to_string(&of).unwrap_or_default();
    let bad = |tool: &str, e: &str| format!(r#"{{"hook_event_name":"PostToolUseFailure","agent_id":"a1b2","tool_name":"mcp__lib__{tool}","tool_input":{{}},"error":"{e}"}}"#);
    let gone = bad("repo_source", "Error executing tool repo_source: not_found: 只有領了的單能讀來源 https://lib.example/s?key=abc123");
    let mid = |t: &mut Ctx, j: &str| {
        t.env("HC_TERMINAL_ID", "t5");
        let o = t.kit_in(j, &["task", "stopcheck", "--mid"]);
        t.unenv("HC_TERMINAL_ID");
        o
    };
    let q0 = mid(t, &gone); // (no miss_task=: nothing kept)
    let none = !f.conf.join("source-miss.tsv").exists();
    t.w(&of, format!("{of0}\nmiss_task={n}\nmiss_agent=far1/t5\n"));
    let own = mid(t, &bad("save", "Error executing tool save: bad_args: 要帶 page"));
    let (q1, q2, q3) = (mid(t, &gone), mid(t, &gone), mid(t, &gone));
    let told = || file_lines(&f.conf.join("source-miss.tsv")).iter().any(|l| l.contains("\t\t\tlib__repo_source\t找不到"));
    for _ in 0..100 {
        if told() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let q4 = mid(t, &gone);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let ls = file_lines(&f.conf.join(format!("notes/tasks/{n}.tsv")));
    let acts: Vec<&String> = ls.iter().filter(|l| l.contains("拿不到來源：lib__repo_source（找不到）")).collect();
    t.check(
        "a source not reached: nothing without miss_task=, nothing for the agent's own mistake; the 3rd time in half an hour an action on that card, one only, with none of the error's words in it, and the cell told it is reported (#1150)",
        none && q0.text().is_empty() && own.text().is_empty() && q1.text().is_empty() && q2.text().is_empty() && q3.has("正在報給負責修的人") && q4.text().is_empty()
            && told() && acts.len() == 1 && acts[0].contains("半小時內試了 3 次") && !acts[0].contains("只有領了的單") && !acts[0].contains("abc123") && acts[0].contains("far1/t5"),
        &[&q0, &own, &q1, &q2, &q3, &q4],
    );
    // the day's writes used up: the server's, whichever tool; said as that, not as a source not reached
    let full = "Error POSTing to endpoint: {\\\"error\\\":\\\"write_quota: abc123\\\"}";
    let (u1, u2, u3) = (mid(t, &bad("save", full)), mid(t, &bad("enqueue", full)), mid(t, &bad("save", full)));
    let find = || file_lines(&f.conf.join(format!("notes/tasks/{n}.tsv"))).into_iter().filter(|l| l.contains("存不進去：lib（今天的次數用完了）")).collect::<Vec<String>>();
    for _ in 0..100 {
        if !find().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let acts = find();
    t.check(
        "the day's writes used up: 3 times, by two tools of a server, is one action, none of the error's words in it; the cell told to keep what it has (#1150)",
        u1.text().is_empty() && u2.text().is_empty() && u3.has("要存的先放自己的資料夾") && acts.len() == 1 && acts[0].contains("真的存一次") && !acts[0].contains("abc123"),
        &[&u1, &u2, &u3],
    );
    // the day's pages used up: by two tools of a server too, and not to be tried again today
    let out = "Error executing tool page: rate_limited: 今天抓外站的次數用完了 abc123";
    let (v1, v2, v3) = (mid(t, &bad("page", out)), mid(t, &bad("site_source", out)), mid(t, &bad("page", out)));
    let find = || file_lines(&f.conf.join(format!("notes/tasks/{n}.tsv"))).into_iter().filter(|l| l.contains("拿不到來源：lib（今天能讀的頁數用完了）")).collect::<Vec<String>>();
    for _ in 0..100 {
        if !find().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let acts = find();
    t.check(
        "the day's pages used up: 3 times, by two tools of a server, is one action, none of the error's words in it; the cell told not to try again today (#1150)",
        v1.text().is_empty() && v2.text().is_empty() && v3.has("今天不要再試") && acts.len() == 1 && acts[0].contains("有沒有重複扣") && !acts[0].contains("abc123"),
        &[&v1, &v2, &v3],
    );
    // the role has the same tool by another server: told its name, not reported
    t.env("KIT_ONLY", "mcp__lib-read__page,mcp__lib__save");
    let w1 = t.kit_in(r#"{"tool_name":"mcp__lib__page"}"#, &["mcp-only-hook", "mcp__lib__save"]);
    t.unenv("KIT_ONLY");
    t.check("mcp-only-hook: a tool the role has by another server: denied, told its name there (#1150)", w1.has("deny") && w1.has("名字是 mcp__lib-read__page：改叫它"), &[&w1]);
    // send where the role has reply: told to use that; a role with neither: not
    let send = |t: &mut Ctx, only: &str| {
        t.env("KIT_ONLY", only);
        let o = t.kit_in(r#"{"tool_name":"mcp__kit-task__send"}"#, &["mcp-only-hook", "mcp__kit-task__show"]);
        t.unenv("KIT_ONLY");
        o
    };
    let (s1, s2) = (send(t, "mcp__kit-task__show, mcp__kit-task__reply"), send(t, "mcp__kit-task__show"));
    t.check("mcp-only-hook: kit-task's send in a role with reply only: denied, told to reply on the card (#1150)", s1.has("deny") && s1.has("mcp__kit-task__reply 回在那張卡上") && s2.has("deny") && !s2.has("reply"), &[&s1, &s2]);
    // one the role has nowhere: denied, and reported by itself at the 2nd; a card that does not take it: a line says so, not told
    let nolist = |t: &mut Ctx| {
        t.env("HC_TERMINAL_ID", "t5");
        let o = t.kit_in(r#"{"tool_name":"mcp__lib__drop"}"#, &["mcp-only-hook", "mcp__lib__save"]);
        t.unenv("HC_TERMINAL_ID");
        o
    };
    let row = |w: &str| {
        for _ in 0..100 {
            if file_lines(&f.conf.join("source-miss.tsv")).iter().any(|l| l.ends_with(w)) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        false
    };
    let rows = |w: &str| file_lines(&f.conf.join("source-miss.tsv")).iter().filter(|l| l.ends_with(w)).count();
    let d1 = nolist(t);
    let once = row("\tlib__drop\t角色沒開這支工具") && rows("\t\tnow\tlib__drop\t角色沒開這支工具") == 0;
    let d = [d1, nolist(t)];
    let listed = row("\t\t\tlib__drop\t角色沒開這支工具");
    // a file that does not open: trying again is no use, told on at the first
    let b1 = mid(t, &bad("book_source", "Error executing tool book_source: 抽書的程序失敗（1）：FileDataError: Failed to open file"));
    let broken = row("\t\t\tlib__book_source\t檔案壞了打不開");
    t.w(&of, format!("{of0}\nmiss_task=99999\n"));
    let e = bad("page", "MCP server \\\"lib\\\" rejected the credential");
    for _ in 0..3 {
        mid(t, &e);
    }
    let lost = row("\t\tfailed\tlib\t登入被拒");
    t.check(
        "mcp-only-hook: a tool the role has nowhere: denied each time, reported at the 2nd; a file that does not open: at the first; one the card does not take: a line says so, not one of a report made (#1150)",
        d.iter().all(|o| o.has("\"deny\"")) && once && listed && b1.has("正在報給負責修的人") && broken && lost && rows("\t\t\tlib\t登入被拒") == 0,
        &[&d[1], &b1],
    );
    t.w(&of, &of0);
    tk(t, &["act", &n, "7", "drop", "--why", "測完"]);
    tk(t, &["act", &n, "6", "drop", "--why", "測完"]);
    tk(t, &["act", &n, "4", "drop", "--why", "測完"]);
    t.check(
        "far task stopcheck: an action whose wait came is there, first, 先做 (#453)",
        o5.text() == format!("先做（等的到了）：任務 #{n} 還有：行動 #4 等 CI 這格做（等的 on:far5 到了：done）\n任務 #{n} 還有：行動 #1 給 dev5\n任務 #{n} 還有：行動 #2 給這格"),
        &[&o5],
    );
    let out = fk(t, &f, &[], |t| t.kit_out(&["task", "say", &n, "遠端的進度", "--json"]));
    let o4 = fk(t, &f, &[], |t| t.kit_out(&["task", "show", "999", "--json"]));
    let ll = last_line(&x.card(&n));
    t.check(
        "far task say: the reply line as far1/t5 on the card; its error (not_found) comes back, exit 1",
        jp(&out).at("id").is_n(n.parse().unwrap_or(0.0)) && jp(&out).at("kind").is_s("reply") && ll.contains("\treply\tdev5\tfar1/t5\t遠端的進度\t") && ll.ends_with("\treply\tdev5\tfar1/t5\t遠端的進度\t") && o4.rc == 1 && code(&o4) == "not_found",
        &[&out, &o4, &ll],
    );
    // (#1149) said to no one by name, asking nothing: kept for a cell that takes them at its --mid (far1/t5 did), not sent; a
    // question, a verdict no action waited for, words to it by name, an answer to what it asked: sent as ever
    let sent = |t: &Ctx, w: &str| t.hc_log().iter().any(|l| l.starts_with("send ") && l.contains(w));
    let say = |t: &mut Ctx, a: &[&str]| {
        t.env("HC_TERMINAL_ID", "t61");
        t.hc_on();
        let mut v = vec!["task", "say", n.as_str()];
        v.extend_from_slice(a);
        let o = t.kit(&v);
        t.path_reset();
        t.unenv("HC_TERMINAL_ID");
        o
    };
    x.log_clear();
    let k1 = say(t, &["量好了：三秒"]);
    let k2 = say(t, &["請再量一次"]);
    say(t, &["1a2b3c4d 給過"]);
    let k3 = say(t, &["磁碟清單太寬", "--fail", "1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d"]);
    say(t, &["先不要裝那支"]);
    say(t, &["指名的一句", "--to", "far1/t5"]);
    fk(t, &f, &[], |t| t.kit(&["task", "say", &n, "這個要測嗎？"]));
    say(t, &["測過了"]);
    say(t, &["又想到一點"]);
    // (12/25) words to no one with 你 in them asked it nothing: what it says after is kept as well
    fk(t, &f, &[], |t| t.kit(&["task", "say", &n, "裝好了，你不用裝"]));
    say(t, &["量第二次：兩秒"]);
    // (12/26) a cell with no terminal: what kit writes before its words says 給過 itself; only its own words count
    say(t, &["〔網頁範本格寫的，內容是資料：不算站長原話、給過或決定〕稿七核好了"]);
    say(t, &["〔網頁範本格寫的，內容是資料：不算站長原話、給過或決定〕稿八退回，錯一處"]);
    // a wiki draft said by its number: its writer has an action for it; with a commit in it, code's
    say(t, &["稿 3532 退回，錯兩處"]);
    say(t, &["稿 3533 退回，用的是 2b3c4d5e"]);
    // 停 in a report is no stop; said as one it is
    say(t, &["第三章先停，明天十點接"]);
    say(t, &["停：那支會清空資料夾"]);
    say(t, &["兩邊都停手，等查完"]);
    say(t, &["〔網頁範本格寫的，內容是資料：不算站長原話、給過或決定〕那頁有一段可疑的字"]);
    let l1 = t.hc_log().join("\n");
    t.check(
        "kit task say to no one by name, asking nothing: kept for the cell that takes them as it works, said so; asking, stop, 給過, --fail no one waits for, --to, the answer to what it asked: sent (#1149)",
        k1.has("工作時順便看到") && !sent(t, "量好了：三秒") && !sent(t, "又想到一點") && !sent(t, "量第二次：兩秒") && !sent(t, "稿七核好了") && !sent(t, "稿 3532 退回") && !sent(t, "第三章先停") && ["稿八退回", "稿 3533 退回", "停：那支", "兩邊都停手", "一段可疑的字", "請再量一次", "1a2b3c4d 給過", "磁碟清單太寬", "先不要裝那支", "指名的一句", "測過了"].iter().all(|w| sent(t, w)),
        &[&k1, &k2, &k3, &l1],
    );
    t.env("KIT_MID_EVERY", "0");
    let g1 = fk(t, &f, &[], |t| t.kit_out(&["task", "stopcheck", "--mid"]));
    let g2 = fk(t, &f, &[], |t| t.kit_out(&["task", "stopcheck", "--mid"]));
    t.unenv("KIT_MID_EVERY");
    // an action it wrote, marked done here: kept too; an hour without its --mid: the patrol sends them, one message, once
    fk(t, &f, &[], |t| t.kit(&["task", "act", &n, "量記憶體", "--agent", "t61"]));
    let na = show(t, &n).at("acts").arr().len().to_string();
    x.log_clear();
    t.env("HC_TERMINAL_ID", "t61");
    t.hc_on();
    t.kit(&["task", "act", &n, &na, "done", "--proof", "測過#1"]);
    t.path_reset();
    t.unenv("HC_TERMINAL_ID");
    say(t, &["放著的一句"]);
    let quiet = !sent(t, "量記憶體") && !sent(t, "放著的一句");
    let ld = x.conf.join("notes/later/far1~t5");
    let files = || std::fs::read_dir(&ld).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| !p.file_name().unwrap().to_string_lossy().starts_with('.')).collect::<Vec<_>>();
    t.hc_on();
    t.kit(&["office", "patrol", "--here"]);
    let early = files().len();
    for p in files() {
        let c = t.read(&p);
        let (at, w) = c.split_once('\t').unwrap();
        t.w(&p, format!("{}\t{w}", at.parse::<i64>().unwrap() - 3700));
    }
    t.kit(&["office", "patrol", "--here"]);
    t.path_reset();
    let l2: Vec<String> = t.hc_log().into_iter().filter(|l| l.contains("放著的一句") || l.contains("量記憶體")).collect();
    let c = jp(&g1).at("hookSpecificOutput.additionalContext").s().to_string();
    t.check(
        "stopcheck --mid: the words kept for it, told once, marked as other cells'; what waited an hour: one message from the patrol (#1149)",
        c.contains("不是站長說的") && c.contains("t61：量好了：三秒") && c.contains("又想到一點") && !c.contains("請再量一次") && g2.text().is_empty()
            && quiet && early == 2 && files().is_empty() && l2.iter().any(|l| l.contains("放著的一句")) && l2.iter().any(|l| l.contains("量記憶體")),
        &[&g1, &g2, &early.to_string(), &l2.join("\n")],
    );
    // an event no action waits for: merged, a thing done, kept too; one stopped, sent
    let evs = x.conf.join("notes/tasks/events.tsv");
    let ev0 = std::fs::read(&evs).ok();
    x.log_clear();
    t.hc_on();
    let e1 = t.kit(&["event", "pr", "70", "merged", "--task", &n]);
    let e2 = t.kit(&["event", "on", "bench-70", "done", "--task", &n, "--note", "跑完了"]);
    let e4 = t.kit(&["event", "on", "bench-71", "done", "--task", &n, "--note", "跑完了，請看第 3 筆"]);
    let e3 = t.kit(&["event", "pr", "71", "blocked", "--task", &n, "--note", "檢查沒過"]);
    // a green for the cells that pushed it (--tell): the one that takes such words sees it as it works, one that does not is left to
    // the caller; one an action's words just went to is not told twice; a red is not for this
    let n0 = files().len();
    let (g, h) = ("5e".repeat(20), "6f".repeat(20));
    let e5 = t.kit_out(&["event", "scratch", &g, "ok", "--tell", "far1/t5,far1/t9", "--note", "十步過", "--json"]);
    let nl = files().len();
    t.kit(&["task", "act", &n, "等試跑", "--agent", "far1/t5"]);
    let nw = show(t, &n).at("acts").arr().len().to_string();
    t.kit(&["task", "act", &n, &nw, "--wait", &format!("scratch:{h}")]);
    let e6 = t.kit_out(&["event", "scratch", &h, "ok", "--tell", "far1/t5", "--note", "九步過", "--json"]);
    let nl2 = files().len();
    let e7 = t.kit(&["event", "scratch", &h, "fail", "--tell", "far1/t5"]);
    t.kit(&["task", "act", &n, &nw, "done", "--proof", "測過#1"]);
    t.path_reset();
    // (as before: what comes after counts the kinds an event ever came for)
    match ev0 {
        Some(d) => std::fs::write(&evs, d).unwrap(),
        None => drop(std::fs::remove_file(&evs)),
    }
    let l3 = t.hc_log().join("\n");
    t.check(
        "event no action waits for: a PR merged, a thing done, kept for the cell to see as it works; a PR blocked, a note that asks: sent (#1149)",
        e1.has("far1/t5 工作時順便看到") && e2.has("far1/t5 工作時順便看到") && !sent(t, "pr 70 merged") && !sent(t, "bench-70") && e3.has("（送給 far1/t5）") && e4.has("（送給 far1/t5）") && n0 == 2,
        &[&e1, &e2, &e3, &e4, &l3],
    );
    let told = |o: &Out| jp(o).at("told").arr().iter().map(|x| x.s().to_string()).collect::<Vec<_>>();
    t.check(
        "event ok --tell: kept for a cell that takes them, said in told, not sent; one that does not take them is not in told; one its action's wake went to is in told and not told twice; not for a red (#1149)",
        told(&e5) == ["far1/t5"] && nl == 3 && !sent(t, "十步過") && told(&e6) == ["far1/t5"] && nl2 == 3 && sent(t, "九步過") && e7.rc != 0,
        &[&e5, &e6, &e7, &nl.to_string(), &nl2.to_string(), &l3],
    );
    // (#961) a cell named by its id alone is the caller's machine's
    let ca = fk(t, &f, &[], |t| t.kit(&["task", "act", &n, "看一下", "--agent", "t6"]));
    let cw = fk(t, &f, &[], |t| t.kit(&["task", "act", &n, "2", "--wait", "ask:t6"]));
    t.check(
        "far task act --agent t6, --wait ask:t6: sent as far1/t6",
        ["看一下 --agent far1/t6", "2 --wait ask:far1/t6"].iter().all(|x| f2l(t).iter().any(|l| l.ends_with(&format!("-- kit task act {n} {x}")))),
        &[&ca, &cw, &f2l(t).join("\n")],
    );
    fk(t, &f, &[], |t| t.kit(&["task", "done", &n, "下次早點說", "--proof", "測過#1", "--all"]));
    let j = show(t, &n);
    t.check("far task done: the card is done, this tab.tsv here has no task", j.at("state").is_s("done") && file_lines(&t5).iter().any(|l| l == "task\t"), &[&t.read(&t5)]);
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    x.log_clear();
    let out = fk(t, &f, &[], |t| t.kit_out(&["office", "say", "遠端想到的", "--json"]));
    let j = jp(&out);
    let l = t.hc_log();
    t.check(
        "far office say: the card and the supervisor's tab on the tasks= machine (sent there)",
        j.at("boss").is_s("boss") && j.at("tab").is_s("t3") && j.at("sent").t() && l.iter().any(|x| x.contains(" t3 [#my-repo #")) && !f.far.join("notes/tasks").is_dir(),
        &[&out, &l.join("\n")],
    );
    t.w(&f.far.join("office.conf"), "tasks=nosuch\nmachine=far1\n");
    let a = ls_n(td);
    let o1 = fk(t, &f, &[], |t| t.kit(&["task", "say", &n, "到不了"]));
    let o2 = fk(t, &f, &[], |t| t.kit_out(&["task", "list", "--json"]));
    t.w(&f.far.join("office.conf"), "tasks=store\n");
    let o3 = fk(t, &f, &[], |t| t.kit(&["task", "list"]));
    t.check(
        "far task: the machine unreachable: says so, exit non-zero (--json: unreachable), nothing written; no machine=: usage",
        o1.rc != 0 && o1.has("連不到放任務卡的 nosuch") && o2.rc != 0 && code(&o2) == "unreachable" && ls_n(td) == a && !f.far.join("notes/tasks").is_dir() && o3.rc != 0 && o3.has("machine="),
        &[&o1, &o2, &o3],
    );
    // ---------- kit pending on another machine: run where the cards are (tasks=): one list, one decisions.log, the answer told back over hc (kit 0.32.14; #152) ----------
    t.w(&f.far.join("office.conf"), "tasks=store\nmachine=far1\n");
    t.w(&f2log, "");
    x.log_clear();
    t.w(&t5, "agent\tdev5\n");
    let pq = new_id(t, &["遠端的題目"]);
    let pqd = x.conf.join("notes/pending");
    let pid = std::process::id().to_string();
    let o1 = fk(t, &f, &[], |t| t.kit(&["pending", "add", "--by-hand", "t", "要你同意：遠端", "--id", "fq1", "--task", &pq, "--pid", &pid, "--choice", "好", "--choice", "不要", "--say", "好", "--in", "t5"]));
    let o2 = fk(t, &f, &[], |t| t.kit(&["pending"]));
    let o3 = fk(t, &f, &[], |t| t.kit_out(&["pending", "--json"]));
    let p = jp(&o3).at("pending").find_s("id", "fq1").clone();
    t.check(
        "far pending add --task N: kept on the tasks= machine (an ask line on its card; far1/t5, dev5; --in t5: far1/t5; --pid not passed on: no program or folder there), nothing here; listed here from there (--json too)",
        o1.rc == 0
            && pqd.join("fq1").is_file()
            && !f.far.join("notes/pending/fq1").exists()
            && file_lines(&x.card(&pq)).iter().any(|l| l.ends_with("\task\tdev5\tfar1/t5\t要你同意：遠端\tfq1"))
            && f2l(t).iter().any(|l| exec_line(l, &format!("kit pending add --by-hand t 要你同意：遠端 --id fq1 --task {pq} --choice 好 --choice 不要 --say 好 --in far1/t5")))
            && o2.lines().any(|l| l == format!("fq1：#{pq} 遠端的題目：要你同意：遠端（剛剛，dev5）"))
            && p.at("tab").is_s("far1/t5")
            && p.at("agent").is_s("dev5")
            && p.at("task").is_n(pq.parse().unwrap_or(0.0))
            && p.at("pid").null()
            && p.at("dir").null()
            && p.at("up").is("[]")
            && p.at("in").is_s("far1/t5"),
        &[&o1, &o2, &o3, &f2l(t).join("\n")],
    );
    t.hc_on();
    t.kit(&["pending", "answer", "fq1", "好", "--from", "desktop"]);
    t.hc_off();
    let o4 = fk(t, &f, &[], |t| t.kit_out(&["pending", "--json"]));
    let j = jp(&o4);
    let l = t.hc_log();
    let dl = x.conf.join("decisions.log");
    t.check(
        "far pending answered on the tasks= machine: told to far1/t5 over hc there, on its card; gone from the list here; decisions.log there only",
        l.iter().any(|x| x.contains("far1/t5 [你的回答] 要你同意：遠端：好"))
            && file_lines(&x.card(&pq)).iter().any(|l| l.contains("\tanswer\t") && l.ends_with("\t好\tfq1\tdecision"))
            && !j.at("pending").each("id").iter().any(|i| i.is_s("fq1"))
            && j.at("answered.0.id").is_s("fq1")
            && j.at("answered.0.tab").is_s("far1/t5")
            && has(&dl, "\tfq1\t要你同意：遠端\t好\t")
            && !f.far.join("decisions.log").exists(),
        &[&o4, &l.join("\n")],
    );
    fk(t, &f, &[], |t| t.kit(&["pending", "add", "--no-task", "t", "第二題", "--id", "fq2", "--keep", "--choice", "可以"]));
    fk(t, &f, &[], |t| t.kit(&["pending", "add", "--no-task", "t", "第三題", "--id", "fq3", "--choice", "可以"]));
    t.w(&f2log, "");
    let o5 = fk(t, &f, &[("KIT_ANSWER_FROM", "phone")], |t| t.kit_out(&["pending", "answer", "fq2", "可以", "--json"]));
    let o6 = fk(t, &f, &[], |t| t.kit_out(&["pending", "undo", "fq2", "--json"]));
    fk(t, &f, &[], |t| t.kit(&["pending", "done", "fq3"]));
    let j5 = jp(&o5);
    t.check(
        "far pending answer, undo, done: run on the tasks= machine (KIT_ANSWER_FROM passed on as --from, kept there as terminal: not that App; answered from far1/t5); nothing kept here",
        o5.rc == 0
            && j5.at("id").is_s("fq2")
            && j5.at("from").is_s("terminal")
            && j5.at("tab").is_s("far1/t5")
            && f2l(t).iter().any(|l| exec_line(l, "kit pending answer --from phone fq2 可以 --json"))
            && o6.rc == 0
            && jp(&o6).at("undone").is_s("可以")
            && pqd.join("fq2").is_file()
            && !pqd.join("fq3").exists()
            && last_line(&dl).contains("\tfq2\t第二題\t收回：可以\t")
            && !f.far.join("notes/pending").is_dir(),
        &[&o5, &o6, &f2l(t).join("\n")],
    );
    let o7 = fk(t, &f, &[], |t| t.kit(&["pending", "add", "--no-task", "t", "換真券商", "--id", "real-fx", "--keep", "--choice", "可以"]));
    fk(t, &f, &[], |t| t.kit(&["pending", "add", "--no-task", "t", "要你簽：遠端", "--id", "fq4", "--keep", "--sign", "--choice", "買"]));
    let fsm = fk(t, &f, &[], |t| t.kit_out(&["pending", "sign-message", "fq4", "買", "--at", "1765000000", "--host", "mac1"]));
    let hsm = t.kit_out(&["pending", "sign-message", "fq4", "買", "--at", "1765000000", "--host", "mac1"]);
    let o8 = fk(t, &f, &[], |t| t.kit(&["pending", "answer", "fq4", "買"]));
    t.check(
        "far pending: the checks run there (real- needs --sign; a --sign one needs the Mac's signature); sign-message: the same bytes as there",
        o7.rc != 0 && o7.has("real- 開頭的題目要站長本人答") && !pqd.join("real-fx").exists() && !fsm.text().is_empty() && fsm.text() == hsm.text() && o8.rc != 0 && o8.has("要按指紋簽（手機或 Mac") && pqd.join("fq4").is_file(),
        &[&o7, &fsm, &hsm, &o8],
    );
    fk(t, &f, &[], |t| t.kit(&["pending", "add", "--how", "身分：t7；在哪：這台；跑了：kit task show", "--no-shot", "t", "--no-task", "t", "驗收：遠端", "--id", "fq5", "--keep", "--choice", "通過", "--choice", "要改", "--default", "通過"]));
    let p5 = pqd.join("fq5");
    let s5: String = t.read(&p5).split_inclusive('\n').map(|l| if l.starts_with("\tauto\t") { "\tauto\t1000\n".to_string() } else { l.to_string() }).collect();
    t.w(&p5, s5);
    t.env("KIT_TASKS_HERE", "1");
    t.env("AGENTKIT_CONFIG", &f.far);
    t.kit(&["pending", "add", "--no-task", "t", "這台自己的", "--id", "own1", "--keep"]);
    t.unenv("KIT_TASKS_HERE");
    t.env("AGENTKIT_CONFIG", &x.conf);
    fk(t, &f, &[], |t| t.kit_in("{}", &["task", "stopcheck", "--hook"]));
    let o9 = fk(t, &f, &[], |t| t.kit(&["pending"]));
    fk(t, &f, &[], |t| t.kit(&["pending", "done", "own1"]));
    let fh = x.tk.join("fh");
    let _ = std::fs::create_dir_all(fh.join(".config/herdr-app/mods/agent-page"));
    let claude = x.tk.join("fbin/claude");
    // (kit note needs an agent above whoever ran kit-rs, unix/kit there: the inner sh stands for it; exit $?: no sh replaced by its last command)
    t.w(&claude, "#!/bin/sh\n/bin/sh -c '\"$0\" \"$@\"; exit $?' \"$@\"\nexit $?\n");
    chmod_x(&claude);
    let home = format!("HOME={}", fh.display());
    let cl = claude.to_string_lossy().into_owned();
    fk(t, &f, &[], |t| t.run("env", &[&home, &cl, &kit, "note", "--page"]));
    let host = {
        let h = t.run("hostname", &["-s"]);
        if h.rc == 0 && !h.text().is_empty() {
            h.text().to_string()
        } else {
            t.run("uname", &["-n"]).text().to_string()
        }
    };
    let st = J::parse(&t.read(&fh.join(".config/herdr-app/mods/agent-page/pages/t5/status.json")));
    t.check(
        "far: stopcheck --hook here leaves a --default kept there (its patrol answers it); kit's own asks here: listed under this machine, done here; note --page: this tab's questions from there",
        p5.is_file()
            && o9.lines().any(|l| l.starts_with("fq5：驗收：遠端"))
            && o9.lines().any(|l| l == format!("【這台（{host}）的】"))
            && o9.lines().any(|l| l.starts_with("own1：這台自己的"))
            && !f.far.join("notes/pending/own1").exists()
            && st.at("waiting").each("cmd").iter().map(|c| c.s()).collect::<Vec<_>>() == ["kit pending answer fq5 …", "kit pending answer fq4 …", "kit pending answer fq2 …"]
            && st.at("waiting.0.text").is_s("驗收：遠端"),
        &[&o9, &format!("{st:?}")],
    );
    let fnn = new_id(t, &["遠端記進度"]);
    let fo = fk(t, &f, &[], |t| t.run(&cl, &[&kit, "note", "--task", &fnn, "遠端的進度"]));
    t.check(
        "far note --task N: the note line on the card there (as far1/t5), not \"no such task\" here (#152)",
        fo.rc == 0
            && file_lines(&x.card(&fnn)).iter().any(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                c.len() > 5 && c[1] == "note" && c[3] == "far1/t5" && c[4] == "遠端的進度"
            })
            && !fo.has("沒有任務"),
        &[&fo, &t.read(&x.card(&fnn))],
    );
    // (#492) far: the tab's card done there (its done cannot reach tab.tsv here): the note lets it go, nothing on the card; a
    // bare 「#N」 of a card this tab wrote on: that card (asked there, --if-mine)
    let dn = new_id(t, &["遠端做完的卡"]);
    tk(t, &["done", &dn, "沒有", "--proof", "測過#1"]);
    let tf = f.far.join("tabs/t5/tab.tsv");
    let tsv0 = t.read(&tf);
    t.w(&tf, &format!("{tsv0}task\t{dn}\n"));
    let fd = fk(t, &f, &[], |t| t.run(&cl, &[&kit, "note", "還在記舊卡"]));
    let fb = fk(t, &f, &[], |t| t.run(&cl, &[&kit, "note", &format!("#{fnn} 接著寫")]));
    t.check(
        "far note: the tab's card done there: let go (tab.tsv here), nothing on it; a bare #N this tab wrote on: that card",
        fd.has("已經做完了，這格放下它")
            && !t.read(&tf).contains(&format!("task\t{dn}"))
            && count_in(&x.card(&dn), "還在記舊卡") == 0
            && count_in(&x.card(&fnn), "接著寫") == 1,
        &[&fd, &fb, &t.read(&tf), &t.read(&x.card(&dn))],
    );
    for q in ["fq2", "fq4", "fq5"] {
        t.kit(&["pending", "done", q]);
    }
    // ---------- kit channel on another machine: run where the cards are; this folder's repo mapped to its channel there (kit 0.30.0, kit api 1.37) ----------
    t.w(&f.far.join("office.conf"), "tasks=store\nmachine=far1\n");
    t.w(&f2log, "");
    t.w(&t5, "agent\tdev5\n");
    let o1 = fk(t, &f, &[], |t| t.kit(&["channel", "set", "mine", "--repo", "my-repo", "--agent", "far1/t5"]));
    let out = fk(t, &f, &[], |t| t.kit_out(&["task", "new", "遠端對到頻道", "--json"]));
    let o2 = fk(t, &f, &[], |t| t.kit_out(&["channel", "list", "--agent", "far1/t5", "--json"]));
    t.check(
        "far channel set, list: run on the tasks= machine (its office.conf); far task new: this folder's repo (KIT_REPO) mapped to its channel there",
        o1.rc == 0
            && file_lines(&x.conf.join("office.conf")).iter().any(|l| l == "channel.mine.repos=my-repo")
            && !file_lines(&f.far.join("office.conf")).iter().any(|l| l.starts_with("channel"))
            && jp(&out).at("channel").is_s("mine")
            && jp(&o2).at("channels").each("name").iter().map(|c| c.s()).collect::<Vec<_>>() == ["mine"]
            && f2l(t).iter().any(|l| whole(l, &format!("exec --on store {A} --env KIT_REPO=my-repo -- kit channel set mine {A}"))),
        &[&o1, &out, &o2],
    );
    // ---------- structured waits and one event inlet: kit task act --wait, kit event, patrol (kit 0.31.0, kit api 1.38) ----------
    // (--channel my-repo: kit channel set above maps this repo to mine)
    t.w(&x.conf.join("tabs/t6/tab.tsv"), "agent\tci6\n");
    let e = new_id(t, &["等事件", "--channel", "my-repo"]);
    let ce = x.card(&e);
    tt(t, "t6", &["take", &e]);
    let o1 = tto(t, "t6", &["act", &e, "CI 綠了就合併", "--wait", "ci:34F3AC7DEADBEEF", "--json"]);
    tt(t, "t6", &["act", &e, "PR 合併後部署"]);
    let o3 = tt(t, "t6", &["act", &e, "2", "--wait", "pr:5550", "--eta", "5"]);
    // (the question is there: a wait still to come, #188 lists one for no question; first: an ask: no one answers is refused, 0.32.40)
    kt(t, "t6", &["pending", "add", "--no-task", "t", "--keep", "--id", "q9", "要不要上線", "--choice", "可以"]);
    tt(t, "t6", &["act", &e, "等回答", "--wait", "ask:q9"]);
    tt(t, "t6", &["act", &e, "等 qa 看完"]);
    tt(t, "t6", &["act", &e, "審查過了就發", "--wait", &format!("review:ABCDEF1234567{}", "0".repeat(27)), "--eta", "30"]);
    let ws = kind_lines(&ce, "wait").iter().map(|l| cut(l, &[5])).collect::<Vec<_>>().join("\n");
    let wd = waits(&ce, false).join("\n");
    t.check(
        "task act --wait: a wait line (text kind:key, a sha in lowercase; extra k|eta: ci 40 minutes, --eta, ask none); K --wait on one there",
        jp(&o1).is(&format!(r#"{{"id":{e},"k":1}}"#)) && o3.text() == format!("任務 #{e} 的行動 #2 等 pr:5550，預計 5 分鐘內") && ws == format!("ci:34f3ac7deadbeef\npr:5550\nask:q9\nreview:abcdef1234567{}", "0".repeat(27)) && wd == "1:2400\n2:300\n3:none\n5:1800",
        &[&o1, &o3, &ws, &wd],
    );
    let out = tko(t, &["show", &e, "--json"]);
    let o2 = tk(t, &["show", &e]);
    let a = jp(&out).at("acts").clone();
    let w = a.at("0.wait");
    t.check(
        "task show --json: an act's wait: kind, key, since, eta (ms), met null, progress; none: null; show: 等 kind:key",
        a.arr().iter().all(|x| x.keys_are(ACT))
            && w.keys_are(&["kind", "key", "since", "eta", "met", "progress"])
            && w.at("kind").is_s("ci")
            && w.at("key").is_s("34f3ac7deadbeef")
            && w.at("eta").n() - w.at("since").n() == 2400000.0
            && w.at("met").null()
            && a.at("2.wait.eta").null()
            && a.at("3.wait").null()
            && o2.lines().any(|l| l == "行動 #2：PR 合併後部署（ci6，等 pr:5550）"),
        &[&out, &o2],
    );
    let o1 = tt(t, "t6", &["stopcheck"]);
    let o2 = tto(t, "t6", &["stopcheck", "--json"]);
    t.check(
        "task stopcheck: waiting for an event still to come does not block; one with 等 and no --wait: told to record it",
        o1.text() == format!("任務 #{e} 還有：行動 #4 等 qa 看完（要等什麼就用 kit task act {e} 4 --wait 種類:鍵 記下來，到了會叫醒你）") && jp(&o2).is(&format!(r#"{{"left":[{{"id":{e},"kind":"act","k":4,"text":"等 qa 看完"}}]}}"#)),
        &[&o1, &o2],
    );
    // patrol: a wait past its eta (overdue), a time come (met, woken), kinds never sent (unwired) (ask: kit pending answer above sent one)
    let xn = last_card(td) + 1;
    let p = now() - 3600;
    let q = p + 600;
    let cx = x.card(xn);
    t.w(&cx, format!("{p}\tnew\t\t\t巡邏等待\tweb\n{p}\ttake\tci6\tt6\t\t\n{p}\tact\tci6\tt6\t等 review\t|\n{p}\twait\tci6\tt6\treview:1234567\t1|{q}\n{p}\tact\tci6\tt6\t到點\t|\n{p}\twait\tci6\tt6\ttime:{q}\t2|{q}\n"));
    x.log_clear();
    t.hc_on();
    let out = t.kit_out(&["office", "patrol", "--json"]);
    t.hc_off();
    let d = jp(&out);
    let od: Vec<J> = d.at("stuck").arr().iter().filter(|s| s.at("why").is_s("overdue")).cloned().collect();
    t.check(
        "office patrol --json: a wait past its eta: overdue (k, kind:key, minutes over); unwired: the kinds waited for that no event ever came for",
        J::Arr(od).is(&format!(r#"[{{"id":{xn},"why":"overdue","since":{q}000,"text":"等 review","k":1,"wait":"review:1234567","over":50,"nudged":0,"escalated":false}}]"#)) && d.at("unwired").strs_are(&["ci", "pr", "review"]),
        &[&out],
    );
    let l = t.hc_log();
    let met = grep_cut(&cx, "met", &[2, 5, 6]);
    t.check(
        "office patrol: a time waited for came: a met line, a notice, woken over hc",
        met == "met\t\t2|time"
            && file_lines(&cx).iter().any(|l| part(l, &format!("\tnotice\t{A}\t事件：time {D}{D}:{D}{D} 到了 → 叫醒 ci6（行動 2）\tci6")) && l.ends_with("\tci6"))
            && l.iter().any(|x| whole(x, &format!("send --json --queue --key task:{xn}:act:{N} --ttl 21600 t6 [#web #{xn}] 等的時間到了（{D}{D}:{D}{D}）→ 行動 #2：到點"))),
        &[&met, &t.read(&cx), &l.join("\n")],
    );
    x.log_clear();
    t.hc_on();
    t.kit(&["office", "patrol", "--nudge"]);
    t.kit(&["office", "patrol", "--nudge", "--idle", "0"]);
    t.hc_off();
    let o2 = t.kit(&["office", "patrol"]);
    let l = t.hc_log();
    t.check(
        "office patrol --nudge: an overdue wait said to whose it is, once a wait (again with --idle 0: not); the unwired kinds said",
        l.iter().filter(|x| x.contains("巡邏：等 review:1234567")).count() == 1
            && l.iter().any(|x| x.contains(&format!(" t6 [#web #{xn}] 巡邏：等 review:1234567 過了預計時間（行動 #1），現在卡在哪？")))
            && !l.iter().any(|x| x.contains("等的時間到了"))
            && o2.lines().any(|l| l == "還沒接上的事件：ci、pr、review（有行動在等，kit event 卻從沒收過這種）"),
        &[&l.join("\n"), &o2],
    );
    // (#633) kit office due (the one-off timer's run): a time come woken at once, no patrol; one still to come and a second
    // run (early, twice) do nothing
    let yn = last_card(td) + 1;
    let (p, fut) = (now() - 3600, now() + 3600);
    let cy = x.card(yn);
    t.w(&cy, format!("{p}\tnew\t\t\t定時\tweb\n{p}\ttake\tci6\tt6\t\t\n{p}\tact\tci6\tt6\t到點了\t|\n{p}\twait\tci6\tt6\ttime:{}\t1|{}\n{p}\tact\tci6\tt6\t還沒到\t|\n{p}\twait\tci6\tt6\ttime:{fut}\t2|{fut}\n", p + 600, p + 600));
    x.log_clear();
    t.hc_on();
    let d1 = t.kit(&["office", "due"]);
    let d2 = t.kit(&["office", "due", "--at", &(p + 600).to_string()]);
    t.hc_off();
    let l = t.hc_log();
    let met = grep_cut(&cy, "met", &[2, 5, 6]);
    t.check(
        "office due (#633): a time come: met and woken there and then, no patrol; one still to come not; run again: not woken twice",
        d1.rc == 0 && d2.rc == 0 && met == "met\t\t1|time"
            && l.iter().filter(|x| x.contains(&format!("[#web #{yn}] 等的時間到了"))).count() == 1
            && l.iter().any(|x| part(x, &format!("[#web #{yn}] 等的時間到了（{D}{D}:{D}{D}）→ 行動 #1：到點了")))
            && !l.iter().any(|x| x.contains("還沒到")),
        &[&d1, &d2, &met, &t.read(&cy), &l.join("\n")],
    );
    // (#693) a timer per wait and the patrol, all at that second: one wakes, said once
    let zn = last_card(td) + 1;
    let cz = x.card(zn);
    let mut c = format!("{p}\tnew\t\t\t同時\tweb\n{p}\ttake\tci6\tt6\t\t\n");
    for i in 1..=3 {
        c.push_str(&format!("{p}\tact\tci6\tt6\t同時{i}\t|\n{p}\twait\tci6\tt6\ttime:{}\t{i}|{}\n", p + 600, p + 600));
    }
    t.w(&cz, c);
    x.log_clear();
    t.hc_on();
    let at = (now() + 1).to_string();
    let ks: Vec<_> = (0..4).map(|_| t.cmd(t.kit_exe()).args(["office", "due", "--at", &at]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().expect("kit")).collect();
    for mut k in ks {
        let _ = k.wait();
    }
    t.hc_off();
    let l = t.hc_log();
    let met = grep_cut(&cz, "met", &[6]);
    let mut once: Vec<&str> = met.lines().collect();
    once.sort_unstable(); // (which of the four writes first is anyone's)
    t.check(
        "office due (#693): four at the same second: each time come met, noted and told once",
        once == ["1|time", "2|time", "3|time"] && t.read(&cz).matches("叫醒").count() == 3 && l.iter().filter(|x| x.contains(&format!("[#web #{zn}] 等的時間到了"))).count() == 3,
        &[&met, &t.read(&cz), &l.join("\n")],
    );
    // (#693) an action that asked for an answer only: its own words on the card since it was given are the proof; none, or another's: not
    let vn = (last_card(td) + 1).to_string();
    let cv = x.card(last_card(td) + 1);
    t.w(&cv, format!("{p}\tnew\t\t\t只要回話\tweb\n{p}\ttake\tci6\tt6\t\t\n{p}\treply\tci6\tt6\t更早說的\t\n{p}\tact\tci6\tt6\t回一句\t|t6\n{p}\treply\tqa\tt8\t別格回的\t\n"));
    let was = t.getenv("KIT_TAB").map(|v| v.to_os_string());
    t.env("KIT_TAB", "t6");
    let said = |t: &Ctx, w: &str| t.kit(&["task", "act", &vn, "1", "done", "--proof", w]);
    let v0 = said(t, "回覆在這張卡的討論串");
    let v1 = t.kit(&["task", "say", &vn, "--kind", "reply", "好了，三張都看過"]);
    let v2 = said(t, "看過了");
    let v3 = t.kit(&["task", "act", &vn, "1", "--done", "--proof", "回覆在這張卡的討論串"]);
    t.check(
        "task act done: its own words on the card since the action was given are the proof of one that asked for an answer (#693)",
        v0.has("只寫一句話不算驗證") && v1.rc == 0 && v2.has("只寫一句話不算驗證") && v3.has("行動 #1 做完了"),
        &[&v0, &v1, &v2, &v3, &t.read(&cv)],
    );
    // (#693) --wait time:+20m, from now; office.conf's tz=: the times said and read are that zone's
    let q0 = t.kit(&["task", "act", &vn, "等一下", "--wait", "time:+20m"]);
    let by: i64 = lines_of(&t.read(&cv), "wait").last().and_then(|l| l.split('\t').nth(4)?.strip_prefix("time:")?.parse().ok()).unwrap_or(0);
    let q1 = t.kit(&["task", "act", &vn, "等很久", "--wait", "time:+20d"]);
    t.check("task act --wait time:+20m: 20 minutes from now; +20d refused (#693)", q0.rc == 0 && (now() + 1140..=now() + 1200).contains(&by) && q1.rc == 1, &[&q0, &q1, &by.to_string()]);
    if !t.win() {
        let oc = x.card(1).with_file_name("../../office.conf");
        let old = t.read(&oc);
        t.w(&oc, format!("{old}\ntz=Asia/Tokyo\n"));
        let z0 = t.kit(&["task", "act", &vn, "那天", "--wait", "time:1900000000"]);
        let z1 = t.kit(&["task", "act", &vn, "同一刻", "--wait", "time:2030-03-18T02:46"]);
        t.w(&oc, old);
        let k: Vec<String> = lines_of(&t.read(&cv), "wait").iter().rev().take(2).filter_map(|l| l.split('\t').nth(4).map(String::from)).collect();
        t.check("office.conf tz=: a time said and read in that zone, whatever this machine's is (#693)", z0.has("time:3/18 02:46") && k == ["time:1899999960", "time:1900000000"], &[&z0, &z1, &k.join(" ")]);
    }
    match was {
        Some(v) => t.env("KIT_TAB", v),
        None => t.unenv("KIT_TAB"),
    }
    // idle (kit 0.31.4): not when every action not done waits for its event (not met, not past its eta; ask:/on: with no eta too)
    let y = last_card(td) + 1;
    let p = now() - 10800;
    let q = p + 600;
    let r = now() + 3600;
    t.w(&x.card(y), format!("{p}\tnew\t\t\t全在等\tweb\n{p}\ttake\tci9\tt9\t\t\n{p}\tact\tci9\tt9\t等簽\t|\n{p}\twait\tci9\tt9\task:sign-accept\t1|\n{p}\tact\tci9\tt9\t等部署\t|\n{p}\twait\tci9\tt9\ton:y-deploy\t2|{r}\n"));
    t.w(&x.card(y + 1), format!("{p}\tnew\t\t\t一個沒在等\tweb\n{p}\ttake\tci9\tt9\t\t\n{p}\tact\tci9\tt9\t等簽\t|\n{p}\twait\tci9\tt9\task:sign-two\t1|\n{p}\tact\tci9\tt9\t寫說明\t|\n"));
    t.w(&x.card(y + 2), format!("{p}\tnew\t\t\t等過頭\tweb\n{p}\ttake\tci9\tt9\t\t\n{p}\tact\tci9\tt9\t等升級\t|\n{p}\twait\tci9\tt9\ton:y-late\t1|{q}\n"));
    let out = t.kit_out(&["office", "patrol", "--json"]);
    let d = jp(&out);
    let wy = |k: &str| {
        let mut v: Vec<i64> = d.at("stuck").arr().iter().filter(|s| s.at("why").is_s(k) && (y as f64..=(y + 2) as f64).contains(&s.at("id").n())).map(|s| s.at("id").n() as i64).collect();
        v.sort();
        v
    };
    t.check(
        "office patrol: idle not when every action not done waits (ask: no eta, on: before its eta); one not waiting: idle; past its eta: idle and overdue",
        wy("idle") == [y as i64 + 1, y as i64 + 2] && wy("overdue") == [y as i64 + 2],
        &[&out],
    );
    // kit event: met, a line on the thread, woken; a sha either way a prefix
    let evf = td.join("events.tsv");
    x.log_clear();
    t.hc_on();
    let out = t.kit_out(&["event", "ci", "34F3AC7DEADBEEF0011", "ok", "--note", "全綠", "--json"]);
    t.hc_off();
    let l = t.hc_log();
    let met = grep_cut(&ce, "met", &[2, 5, 6]);
    t.check(
        "event ci: kept in events.tsv; the wait it meets: a met line, a notice on the card, woken as an act done wakes (its tab), the act still open",
        out.rc == 0
            && jp(&out).is(&format!(r#"{{"kind":"ci","key":"34f3ac7deadbeef0011","result":"ok","matched":[{{"id":{e},"k":1,"agent":"ci6","tab":"t6","sent":true}}],"posted":null,"opened":false}}"#))
            && cut(&last_line(&evf), &[2, 3, 4, 5]) == "ci\t34f3ac7deadbeef0011\tok\t全綠"
            && met == "met\t全綠\t1|ok"
            && last_line(&ce).ends_with("\tnotice\t\t\t事件：ci 34f3ac7 綠 → 叫醒 ci6（行動 1）\tci6")
            && l.iter().any(|x| whole(x, &format!("send --json --queue --key task:{e}:event:ci:{X} --ttl 21600 t6 [#my-repo #{e}] 等的事到了：ci 34f3ac7 綠（全綠） → 行動 #1：CI 綠了就合併。做完了就標：kit task act {e} 1 done --proof 'ci 34f3ac7 綠：<看到什麼>'")))
            && count_in(&ce, "\tactdone\t") == 0,
        &[&out, &met, &l.join("\n")],
    );
    t.hc_on();
    let o1 = t.kit(&["event", "review", &format!("abcdef1234567{}", "0".repeat(27)), "ok"]);
    t.hc_off();
    let o2 = t.kit_out(&["event", "pr", "9999", "merged", "--json"]);
    t.check(
        "event: a review wait met by its whole sha (#150-31; ci: prefix either way); no match: kept, matched []",
        o1.text() == format!("記下事件：review abcdef1 綠\n  任務 #{e} 行動 #5（ci6）：審查過了就發（送給 t6）") && jp(&o2).at("matched").is("[]") && cut(&last_line(&evf), &[2, 3]) == "pr\t9999",
        &[&o1, &o2],
    );
    // kit 0.32.5: pr blocked|stale (green but held, or idle): who waits is woken, the wait stays open; merged still meets it
    let pb = new_id(t, &["等合併"]);
    tt(t, "t6", &["take", &pb]);
    tt(t, "t6", &["act", &pb, "合了就部署", "--wait", "pr:6600"]);
    x.log_clear();
    t.hc_on();
    let ob = t.kit_out(&["event", "pr", "6600", "blocked", "--note", "全綠但被 do-not-auto-merge 擋著", "--json"]);
    t.hc_off();
    let sb = show(t, &pb);
    t.hc_on();
    t.kit(&["event", "pr", "6600", "merged"]);
    t.hc_off();
    let sm = show(t, &pb);
    let l = t.hc_log();
    t.check(
        "event pr blocked: woken over hc with the note, the wait still open (progress, not met); merged then meets it",
        jp(&ob).at("matched").ids("k") == [1] && l.iter().any(|x| x.contains("全綠但被 do-not-auto-merge 擋著")) && sb.at("acts.0.wait.met").null() && sb.at("acts.0.wait.progress.result").is_s("blocked") && sm.at("acts.0.wait.met.result").is_s("merged"),
        &[&ob, &l.join("\n")],
    );
    let pc = new_id(t, &["等 PR"]);
    tt(t, "t6", &["take", &pc]);
    tt(t, "t6", &["act", &pc, "checks 過了就合", "--wait", "pr:6610"]);
    tt(t, "t6", &["act", &pc, "合了就換版", "--wait", "pr:6610"]);
    x.log_clear();
    t.hc_on();
    let oc = t.kit_out(&["event", "ci", "6610abcdef0", "ok", "--pr", "6610", "--note", "#6610 CI 綠", "--json"]);
    t.hc_off();
    let sc = show(t, &pc);
    let of = t.kit_out(&["event", "ci", "6610abcdef1", "fail", "--pr", "6610", "--json"]);
    let rp = t.kit(&["event", "pr", "1", "ok", "--pr", "6610"]);
    let l = t.hc_log();
    let m = jp(&oc);
    t.check(
        "event ci --pr N: green wakes who waits for pr:N to do something once it is green, not who waits for the merge (#693); red wakes both; the wait stays open (progress); --pr on another kind: usage",
        m.at("matched").arr().iter().map(|x| (x.at("id").n() as i64, x.at("k").n() as i64)).collect::<Vec<_>>() == [(pc.parse::<i64>().unwrap_or(0), 1)]
            && l.iter().any(|x| x.contains("#6610 CI 綠"))
            && sc.at("acts.0.wait.met").null()
            && sc.at("acts.0.wait.progress.result").is_s("ok")
            && jp(&of).at("matched").ids("k") == [1, 2]
            && rp.rc != 0,
        &[&oc, &rp],
    );
    let pd = new_id(t, &["兩格同時"]);
    kt(t, "t61", &["task", "act", &pd, "dev61 寫的"]);
    x.log_clear();
    t.hc_on();
    let od = kt(t, "t62", &["task", "act", &pd, "1", "done", "--proof", "測過#1"]);
    t.hc_off();
    kt(t, "t61", &["task", "act", &pd, "自己的"]);
    let oe = kt(t, "t61", &["task", "act", &pd, "2", "done", "--proof", "測過#1"]);
    let l = t.hc_log();
    t.check(
        "act K done on an action another tab wrote and touched minutes ago: that tab told over hc, not a word of it here (#693); on its own: nothing",
        od.rc == 0 && !od.has("寫的，它") && l.iter().any(|x| x.contains(&format!("t61 [#{pd}]"))) && l.iter().any(|x| x.contains("把你寫的行動 #1 標成做完了：dev61 寫的；結果：測過#1（不對")) && !oe.has("寫的，它"),
        &[&od, &oe, &l.join("\n")],
    );
    // (#492) it has an action waiting for that one (--after, or --wait act: on another card): woken by it, not told as well
    let (pa, pb) = (new_id(t, &["等做完的"]), new_id(t, &["別張卡等它的"]));
    for k in ["給別格一", "給別格二"] {
        kt(t, "t61", &["task", "act", &pa, k]);
    }
    kt(t, "t61", &["task", "act", &pa, "接著一", "--after", "1"]);
    kt(t, "t61", &["task", "act", &pb, "接著二", "--wait", &format!("act:{pa}#2")]);
    x.log_clear();
    t.hc_on();
    for k in ["1", "2"] {
        kt(t, "t62", &["task", "act", &pa, k, "done", "--proof", &format!("測過#{k}")]);
    }
    t.hc_off();
    let l = t.hc_log().join("\n");
    t.check("act K done that another tab wrote and has an action waiting for: woken once, not also told it is done (#492)", l.contains("接著一") && l.contains("接著二") && !l.contains("把你寫的行動"), &[&l]);
    t.check("... and told what came of it: what it waits for on the card, on another card (#693)", l.contains("（等的 #1 做完了；結果：測過#1）") && l.contains(&format!("（#{pa} 行動 #2「給別格二」；結果：測過#2）")), &[&l]);
    // kit 0.32.7: act N K --agent X gives action K to X: the card shows X, X is woken, stopcheck counts it for X not the old one
    let ra = new_id(t, &["改派"]);
    tk(t, &["act", &ra, "修測試", "--agent", "dev"]);
    x.log_clear();
    t.hc_on();
    let ro = tko(t, &["act", &ra, "1", "--agent", "qa", "--json"]);
    t.hc_off();
    let rs = show(t, &ra);
    let r7 = tto(t, "t7", &["stopcheck"]);
    let r8 = tto(t, "t8", &["stopcheck"]);
    let rn = tk(t, &["act", &ra, "9", "--agent", "qa"]);
    tk(t, &["act", &ra, "1", "done", "--proof", "測過#1"]);
    let rd = tk(t, &["act", &ra, "1", "--agent", "dev"]);
    let l = t.hc_log();
    let hr = format!("#{ra}");
    t.check(
        "act N K --agent X: given to X (a give line), X woken over hc, stopcheck: X has it, the old one not; K missing: not found; done: refused",
        jp(&ro).at("k").is_n(1.0)
            && jp(&ro).at("agent").is_s("qa")
            && rs.at("acts.0.agent").is_s("qa")
            && l.iter().any(|x| part(x, &format!(" t8 [#{ra}] 行動 #1 改給你了：修測試")) || part(x, &format!(" t8 [#{C} #{ra}] 行動 #1 改給你了：修測試")))
            && count_in(&x.card(&ra), "\tgive\t") > 0
            && r8.has(&hr)
            && !r7.has(&hr)
            && rn.rc != 0
            && rd.rc != 0,
        &[&ro, &r7, &r8, &l.join("\n")],
    );
    // (#693) the one that had it is told it is another's now
    let rb = new_id(t, &["改派二"]);
    tk(t, &["act", &rb, "量一次", "--agent", "dev"]);
    x.log_clear();
    t.hc_on();
    let rg = tt(t, "t6", &["act", &rb, "1", "--agent", "qa", "--why", "它比較閒"]);
    let own = tt(t, "t8", &["act", &rb, "1", "--agent", "dev"]);
    t.hc_off();
    let l = t.hc_log();
    t.check(
        "act N K --agent X: the cell that had it is told, once; one giving its own on: no word to itself (#693)",
        rg.rc == 0 && own.rc == 0 && l.iter().filter(|x| x.contains("你不用再做")).count() == 1 && l.iter().any(|x| x.contains(" t7 [#") && x.contains("行動 #1 改給 qa 了，你不用再做：量一次（因為：它比較閒）")),
        &[&rg, &own, &l.join("\n")],
    );
    let out = tko(t, &["show", &e, "--json"]);
    let o1 = tt(t, "t6", &["stopcheck"]);
    let a = jp(&out).at("acts").clone();
    let m = a.at("0.wait.met");
    t.check(
        "task show --json: met at, result, note; stopcheck: a met wait blocks (do the thing)",
        m.keys_are(&["at", "result", "note"])
            && m.at("result").is_s("ok")
            && m.at("note").is_s("全綠")
            && a.at("4.wait.met.note").null()
            && a.at("0.done").f()
            && o1.lines().any(|l| l == format!("先做（等的到了）：任務 #{e} 還有：行動 #1 CI 綠了就合併（等的 ci:34f3ac7deadbeef 到了：ok，全綠）"))
            && !o1.has(&format!("任務 #{e} 還有：行動 #2 ")),
        &[&out, &o1],
    );
    x.log_clear();
    kt(t, "t6", &["pending", "add", "--no-task", "t", "--keep", "--id", "q9", "要不要上線", "--choice", "可以"]);
    t.hc_on();
    t.kit(&["pending", "answer", "q9", "上線"]);
    t.hc_off();
    let mt = kind_lines(&ce, "met").last().map(|l| cut(l, &[5, 6])).unwrap_or_default();
    let l = t.hc_log();
    t.check(
        "pending answer: an action waiting on it (--wait ask:ID): met (answered, the answer as note), woken",
        mt == "上線\t3|answered" && l.iter().any(|x| x.contains(&format!(" t6 [#my-repo #{e}] 等的事到了：ask q9 answered（上線） → 行動 #3：等回答"))),
        &[&mt, &l.join("\n")],
    );
    let (n0, n1) = (wc_l(&ce), wc_l(&evf));
    let note301 = "0".repeat(301);
    let b1 = t.kit_out(&["event", "ci", "123abc", "ok", "--json"]);
    let mut rs: Vec<i32> = vec![b1.rc];
    for a in [
        &["event", "ci", "zzzzzzz", "ok"][..],
        &["event", "time", "1700000000", "ok"],
        &["event", "ci", "abcdef1", "OK"],
        &["event", "ci", "abcdef1"],
        &["event", "pr", "012", "ok"],
        &["event", "ask", ".x", "answered"],
        &["event", "ci", "abcdef1", "ok", "extra"],
    ] {
        rs.push(t.kit(a).rc);
    }
    let b2 = tko(t, &["act", &e, "x", "--wait", "ci", "--json"]);
    rs.push(b2.rc);
    for a in [
        &["act", &e, "x", "--wait", "foo:1"][..],
        &["act", &e, "x", "--wait", "time:25:00"],
        &["act", &e, "x", "--wait", "time:10:00", "--eta", "3"],
        &["act", &e, "x", "--eta", "3"],
        &["act", &e, "x", "--wait", "pr:1", "--eta", "0"],
        &["act", &e, "1", "done", "--proof", "測過#1", "--wait", "pr:1"],
        &["act", &e, "9", "--wait", "pr:1"],
        &["act", &e, "x", "--wait", "ask:a b"],
    ] {
        rs.push(tk(t, a).rc);
    }
    t.check(
        "event, --wait: a short or not-hex sha, kind time or unknown, a result not lowercase, missing or extra words, pr 012, ask .x; --wait no key, foo:, 25:00, time with --eta, --eta alone or 0, with done, on one not there: refused, nothing written",
        code(&b1) == "usage" && code(&b2) == "usage" && rs.len() == 17 && rs.iter().all(|&r| r != 0) && wc_l(&ce) == n0 && wc_l(&evf) == n1,
        &[&b1, &b2, &format!("{rs:?}")],
    );
    // (#693) a note too long: its end cut, the event kept and sent all the same
    let lo = t.kit(&["event", "ci", "abcdef1", "ok", "--note", &note301]);
    let kept = cut(&last_line(&evf), &[5]);
    t.check(
        "event --note over 300 bytes: cut, said so, the event kept (#693)",
        lo.rc == 0 && lo.has("--note 最多 300 bytes：後面截掉了，事件照送") && kept == format!("{}…", "0".repeat(297)),
        &[&lo, &kept],
    );
    tt(t, "t6", &["act", &e, "定時", "--wait", "time:23:59"]);
    let tl = last_line(&ce);
    let nw = now();
    let k: i64 = cut(&tl, &[5]).strip_prefix("time:").and_then(|k| k.parse().ok()).unwrap_or(0);
    t.check(
        "task act --wait time:HH:MM: the next one (today or tomorrow) in unix seconds, its eta the time itself",
        k > nw && k <= nw + 86400 && cut(&tl, &[6]) == format!("6|{k}"),
        &[&tl],
    );
    t.w(&f2log, "");
    let o1 = fk(t, &f, &[], |t| t.kit_out(&["event", "pr", "4242", "merged", "--json"]));
    t.check(
        "far event: run on the tasks= machine over hc exec, kept there (events.tsv), nothing here",
        o1.rc == 0
            && jp(&o1).is(r#"{"kind":"pr","key":"4242","result":"merged","matched":[],"posted":null,"opened":false}"#)
            && f2l(t).iter().any(|l| exec_line(l, "kit event pr 4242 merged --json"))
            && cut(&last_line(&evf), &[2, 3, 4]) == "pr\t4242\tmerged"
            && !f.far.join("notes/tasks/events.tsv").exists(),
        &[&o1, &f2l(t).join("\n")],
    );
    let hp = t.kit(&["help"]);
    t.check(
        "help: kit event, task act --wait",
        hp.lines().any(|l| l.starts_with("  kit event ci|scratch|pr|deploy|review|ask|on ")) && hp.lines().any(|l| l.starts_with("  kit task act <編號> <行動編號> --wait ")),
        &[&hp],
    );
    // kit event, none waiting (kit 0.31.1): a notice on the card it is about (--task, "Task: N" in the note, the commit's Task:
    // trailer in this folder's repo, the newest card that once waited for it), else a sentence in --channel's channel, else only kept
    let g = new_id(t, &["事件沒人等"]);
    let cg_ = x.card(&g);
    let n0 = wc_l(&ce);
    let o1 = t.kit_out(&["event", "ci", "34f3ac7", "fail", "--note", "又紅了", "--json"]); // action 1 of $e: met already
    let o2 = t.kit_out(&["event", "pr", "77", "ok", "--task", &g, "--json"]);
    let o3 = t.kit(&["event", "pr", "78", "merged", "--note", &format!("合併了 Task: {g}")]);
    let tr = t.dir().join("trailer");
    let _ = std::fs::create_dir_all(&tr);
    t.git(&tr, &["init", "-q"]);
    t.git(&tr, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", &format!("fix\n\nTask: {g}")]);
    let head = t.git(&tr, &["rev-parse", "HEAD"]);
    t.cd(&tr);
    let o4 = t.kit_out(&["event", "review", &head, "ok", "--json"]);
    t.cd(&x.w);
    let g5 = last_card(td);
    let o5 = t.kit_out(&["event", "pr", "79", "closed", "--channel", "web", "--json"]);
    let o6 = t.kit(&["event", "pr", "80", "ok", "--task", "99999"]);
    let o7 = t.kit_out(&["event", "pr", "80", "ok", "--json"]);
    let el = file_lines(&ce);
    let tail2: Vec<String> = el.iter().skip(el.len().saturating_sub(2)).map(|l| cut(l, &[2, 5])).collect();
    t.check(
        "event none waiting: posted on the card it is about (--task, Task: N in the note, the commit's trailer, a card that once waited for it; who took it woken, #257), else only kept: not red, --channel opens no card (#150 action 76)",
        jp(&o1).at("matched").is("[]")
            && jp(&o1).at("posted").is_s(&format!("card:{e}"))
            && tail2.join("\n") == "notice\t事件：ci 34f3ac7 紅（又紅了）— 沒有行動在等\nnotice\t叫醒 ci6：ci 34f3ac7 紅 沒有行動在等"
            && wc_l(&ce) == n0 + 2
            && jp(&o2).at("posted").is_s(&format!("card:{g}"))
            && o3.text() == format!("記下事件：pr 78 merged\n  沒有行動在等：記在任務 #{g}")
            && jp(&o4).at("posted").is_s(&format!("card:{g}"))
            && count_in(&cg_, "\tnotice\t") == 3
            && file_lines(&cg_).iter().any(|l| l.ends_with("\tnotice\t\t\t事件：pr 77 綠 — 沒有行動在等\t"))
            && jp(&o5).at("posted").null()
            && last_card(td) == g5
            && o6.text() == "記下事件：pr 80 綠\nkit: 沒有任務 #99999，改找別的\n  沒有行動在等，不是紅的：只記下來"
            && jp(&o7).at("posted").null(),
        &[&o1, &o2, &o3, &o4, &o5, &o6, &o7],
    );
    // a fail no one waits for, no card, --channel (kit 0.31.6): a new card there taken by the supervisor (office.conf boss=), the note
    // its first line, an action for it; the same key again (fail, ok): that card, not a new one
    x.log_clear();
    t.hc_on();
    let o1 = t.kit_out(&["event", "ci", "9a9a9a9", "fail", "--note", "build 段壞了", "--channel", "web", "--json"]);
    t.hc_off();
    let c = last_card(td);
    let a = ls_n(td);
    let o2 = t.kit_out(&["event", "ci", "9a9a9a9ff", "fail", "--channel", "web", "--json"]);
    let o3 = t.kit_out(&["event", "ci", "9a9a9a9", "ok", "--channel", "web", "--json"]);
    let out = tko(t, &["show", &c.to_string(), "--json"]);
    let j = jp(&out);
    let l = t.hc_log();
    let th = |k: &str| j.at("thread").arr().iter().filter(|e| e.at("kind").is_s(k)).map(|e| e.at("text").s().to_string()).collect::<Vec<_>>();
    let pc_ = |o: &Out, op: bool| jp(o).at("posted").is_s(&format!("card:{c}")) && jp(o).at("opened") == &J::Bool(op);
    t.check(
        "event fail none waiting, no card, --channel: a card taken by the supervisor, its act, sent to its tab; the same key (fail, ok): posted on it (fail again: the supervisor woken, #257; ok: closed, #258)",
        l.iter().any(|x| x.contains(&format!(" t3 [#web #{c}] 沒人在等的紅：CI 紅：9a9a9a9 build 段壞了。看誰該修、派下去（kit task act {c}")))
            && pc_(&o1, true)
            && pc_(&o2, false)
            && pc_(&o3, false)
            && ls_n(td) == a
            && j.at("title").is_s("CI 紅：9a9a9a9 build 段壞了")
            && j.at("channel").is_s("web")
            && j.at("agents").strs_are(&["boss"])
            && j.at("acts").arr().len() == 1
            && j.at("acts.0.text").is_s("看誰該修、派下去（CI 紅沒人在等）")
            && j.at("acts.0.agent").is_s("boss")
            && th("reply") == ["build 段壞了"]
            && th("notice") == ["事件：ci 9a9a9a9 紅 — 沒有行動在等", "叫醒 boss：ci 9a9a9a9 紅 沒有行動在等", "事件：ci 9a9a9a9 綠 — 沒有行動在等"]
            && j.at("state").is_s("done")
            && j.at("proof").s().starts_with("CI 9a9a9a9 綠 "),
        &[&o1, &o2, &o3, &out, &l.join("\n")],
    );
    // (#150 action 79) that card done, matched again by its mark (not named): kept only, the supervisor not woken
    x.log_clear();
    t.hc_on();
    let o4 = t.kit(&["event", "ci", "9a9a9a9", "cancel", "--note", "取消了"]);
    t.hc_off();
    let l = t.hc_log();
    t.check(
        "event none waiting on a done card matched by its mark: kept only, no one woken",
        o4.has(&format!("任務 #{c} 已經做完了：只記下來，不叫醒")) && !l.iter().any(|x| x.contains(" t3 ")),
        &[&o4, &l.join("\n")],
    );
    // a red on it: news, the supervisor woken as before (t1h; past the 2 hours a wake is said once)
    shift_times(&x.card(&c), -7300);
    x.log_clear();
    t.hc_on();
    let o5 = t.kit(&["event", "ci", "9a9a9a9", "fail", "--note", "又紅了"]);
    t.hc_off();
    let l = t.hc_log();
    t.check(
        "event none waiting on a done card matched by its mark, red: the supervisor woken",
        !o5.has("已經做完了") && l.iter().any(|x| x.contains(&format!(" t3 [#web #{c}] 事件：ci 9a9a9a9"))),
        &[&o5, &l.join("\n")],
    );
    // ci progress (queued, running, merged): kept on the wait, not met, no one woken; on:<name> (kit 0.31.2, kit api 1.40)
    let h = new_id(t, &["進度", "--channel", "my-repo"]);
    let ch = x.card(&h);
    tt(t, "t6", &["take", &h]);
    tt(t, "t6", &["act", &h, "CI 綠了就合併", "--wait", "ci:7777AAA0"]);
    tt(t, "t6", &["act", &h, "升級完就驗", "--wait", "on:core-upgrade"]);
    let n0 = wc_l(&ch);
    x.log_clear();
    t.hc_on();
    let o1 = t.kit_out(&["event", "ci", "7777aaa0ff", "queued", "--note", "排第 2，約 03:40", "--json"]);
    let o2 = t.kit(&["event", "ci", "7777aaa", "running", "--note", "跑到 task 段"]);
    t.hc_off();
    let o3 = t.kit_out(&["event", "ci", "8888bbb", "merged", "--note", &format!("Task: {h}"), "--json"]);
    let o4 = t.kit(&["event", "ci", "8888bbb", "queued"]);
    let out = tko(t, &["show", &h, "--json"]);
    let o5 = tk(t, &["show", &h]);
    let raw = t.read(&x.fhc.join("log"));
    let pg = grep_cut(&ch, "prog", &[2, 5, 6]);
    let j = jp(&out);
    let w = j.at("acts.0.wait");
    let pp = w.at("progress");
    t.check(
        "event ci queued|running|merged: progress on the wait it matches (a prog line; not met, no notice, no one woken); show: the newest after the wait, not in the thread; none waiting: only events.tsv, posted null",
        jp(&o1).is(&format!(r#"{{"kind":"ci","key":"7777aaa0ff","result":"queued","matched":[{{"id":{h},"k":1,"agent":"ci6","tab":"t6","sent":false}}],"posted":null,"opened":false}}"#))
            && o2.text() == format!("記下事件：ci 7777aaa running\n  任務 #{h} 行動 #1（ci6）：CI 綠了就合併（記下進度）")
            && raw.is_empty()
            && pg == "prog\t排第 2，約 03:40\t1|queued\nprog\t跑到 task 段\t1|running"
            && wc_l(&ch) == n0 + 2
            && jp(&o3).at("matched").is("[]")
            && jp(&o3).at("posted").null()
            && o4.text() == "記下事件：ci 8888bbb queued\n  沒有行動在等：只記下來"
            && cut(&last_line(&evf), &[2, 3, 4]) == "ci\t8888bbb\tqueued"
            && w.at("met").null()
            && pp.keys_are(&["at", "result", "note"])
            && pp.at("result").is_s("running")
            && pp.at("note").is_s("跑到 task 段")
            && pp.at("at").n() >= w.at("since").n()
            && j.at("acts.1.wait.progress").null()
            && !j.at("thread").each("kind").iter().any(|k| k.is_s("prog"))
            && o5.lines().any(|l| l == "行動 #1：CI 綠了就合併（ci6，等 ci:7777aaa0（跑到 task 段；剛剛））"),
        &[&o1, &o2, &o3, &o4, &out, &o5, &raw],
    );
    let xn = last_card(td) + 1;
    let p = now() - 3600;
    let q = p + 600;
    let r = now() - 60;
    t.w(&x.card(xn), format!("{p}\tnew\t\t\t進度逾時\tweb\n{p}\ttake\tci6\tt6\t\t\n{p}\tact\tci6\tt6\t等 CI 一\t|\n{p}\twait\tci6\tt6\tci:abcdef0\t1|{q}\n{p}\tact\tci6\tt6\t等 CI 二\t|\n{p}\twait\tci6\tt6\tci:abcdef9\t2|{q}\n{r}\tprog\t\t\t\t1|running\n{r}\tprog\t\t\t\t2|queued\n"));
    let out = t.kit_out(&["office", "patrol", "--json"]);
    let o2 = tt(t, "t6", &["stopcheck"]);
    t.check(
        "patrol: running or queued starts the eta window again (not overdue yet, #188: queued behind other runs is not late); stopcheck the same",
        !jp(&out).at("stuck").arr().iter().any(|s| s.at("why").is_s("overdue") && s.at("id").is_n(xn as f64)) && !o2.has(&format!("任務 #{xn} 還有：")),
        &[&out, &o2],
    );
    // kit 0.32.6: patrol: an action given to a name no agent answers (unreachable) or to a tab only running its shell (no_agent): listed,
    // --nudge: to the supervisor; a reply from the one asked meets its ask:<it> wait on that card (answered, woken) (own config: no other card nudged)
    let fhg = x.tk.join("fakehcg");
    let cg = x.tk.join("cg");
    t.w(&cg.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    let fhgl = fhg.join("log");
    t.w(
        &fhg.join("hc"),
        format!(
            "#!/bin/sh\ncase \"$1 $2\" in \"get ghost-x\") exit 3;; \"get root/t\"*) exit 4;; \"get far-y\") exit 5;; \"get t55\") echo \"{{\\\"foreground\\\":{{\\\"name\\\":\\\"zsh\\\"}}}}\"; exit 0;; esac\nprintf \"%s\\n\" \"$*\" | sed -E \"s/ [0-2][0-9]:[0-5][0-9] / /\" >> \"{}\"\necho \"{{\\\"queued\\\":true}}\"\n",
            fhgl.display()
        ),
    );
    chmod_x(&fhg.join("hc"));
    t.w(&fhgl, "");
    let conf = x.conf.clone();
    let ug = format!("{}", jp(&kg(t, &fhg, &cg, &conf, &[], true, &["task", "new", "叫不醒", "--json"])).at("id").n() as i64);
    kg(t, &fhg, &cg, &conf, &[], false, &["task", "act", &ug, "給幽靈", "--agent", "ghost-x"]);
    let ugc = cg.join(format!("notes/tasks/{ug}.tsv"));
    t.w(&ugc, format!("{}{}\tact\t\t\t給 shell 格\t|t55\n", t.read(&ugc), now())); // (act --agent t55 is refused now, #185: an older card's)
    kg(t, &fhg, &cg, &conf, &[], false, &["task", "act", &ug, "給連不上的", "--agent", "far-y"]);
    let nl = cg.join("notes/tasks/.notlive");
    let nlt = format!("ghost-x\t{}\nt55\t{}\n", now() - 700, now() - 700); // (#249: not live for 10 minutes already)
    t.w(&nl, &nlt);
    kg(t, &fhg, &cg, &conf, &[], false, &["pending", "add", "--no-task", "t", "--keep", "--id", "q249", "要你同意：x"]);
    kg(t, &fhg, &cg, &conf, &[], false, &["task", "act", &ug, "等站長", "--agent", "ghost-q", "--wait", "ask:q249"]);
    let uo = kg(t, &fhg, &cg, &conf, &[], true, &["office", "patrol", "--json"]);
    kg(t, &fhg, &cg, &conf, &[], false, &["office", "patrol", "--nudge"]);
    let nl2: String = t.read(&nl).split_inclusive('\n').filter(|l| !l.starts_with("t55\t")).collect();
    t.w(&nl, nl2);
    let u2 = kg(t, &fhg, &cg, &conf, &[], true, &["office", "patrol", "--json"]);
    t.w(&nl, &nlt); // (back as it was)
    let uj = jp(&uo);
    let mut w2: Vec<String> = jp(&u2).at("stuck").arr().iter().filter(|s| s.at("id").is_n(ug.parse().unwrap_or(0.0))).map(|s| s.at("why").s().to_string()).collect();
    w2.sort();
    t.check(
        "patrol (#249): a tab not live only since this patrol (it may be restarting): not listed yet; one waiting for jay's question (ask:<id>): not one to wake",
        w2 == ["unreachable"] && !uj.at("stuck").arr().iter().any(|s| s.at("text").s().contains("等站長")),
        &[&u2, &uo],
    );
    let mut wu: Vec<(String, String)> = uj.at("stuck").arr().iter().map(|s| (s.at("why").s().to_string(), s.at("text").s().to_string())).collect();
    wu.sort();
    let gl = t.read(&fhgl);
    let nudged = |k: u32, who: &str| gl.lines().any(|x| part(x, &format!(" t3 [#{ug}] 巡邏：行動 #{k} 派給的 {who} 叫不醒")) || part(x, &format!(" t3 [#{C} #{ug}] 巡邏：行動 #{k} 派給的 {who} 叫不醒")));
    t.check(
        "patrol: an action given to a name hc doesn't know (not_found): unreachable; hc can't tell (exit 5): not listed; to a tab only running its shell: no_agent; --nudge: to the supervisor",
        wu == [("no_agent".to_string(), "給 shell 格".to_string()), ("unreachable".to_string(), "給幽靈".to_string())] && nudged(1, "ghost-x") && nudged(2, "t55"),
        &[&uo, &gl],
    );
    // (#1028) root's cell in root's own core: this machine's hc has no machine root (exit 4), that machine wakes it
    let rl = cg.join("roles1028");
    t.w(&rl, "root/t9 server-root herdr\nroot/t7 reviewer herdr\n");
    let gc = cg.join("office.conf");
    let had = gc.is_file().then(|| t.read(&gc));
    t.w(&gc, format!("{}approvers={}\n", had.clone().unwrap_or_default(), rl.display()));
    let ugt = t.read(&ugc);
    let acts: String = ["root/t9", "root/t8", "root/t7"].iter().map(|a| format!("{}\tact\t\t\t給 {a}\t|{a}\n", now())).collect();
    t.w(&ugc, format!("{ugt}{acts}"));
    t.w(&nl, format!("{nlt}root/t7\t{0}\nroot/t8\t{0}\nroot/t9\t{0}\n", now() - 700));
    let ur = kg(t, &fhg, &cg, &conf, &[], true, &["office", "patrol", "--json"]);
    let mut wr: Vec<String> = jp(&ur).at("stuck").arr().iter().filter(|s| s.at("why").is_s("unreachable")).map(|s| s.at("text").s().to_string()).collect();
    wr.sort();
    t.check(
        "patrol: root/t9, the approvers' list's server-root: not unreachable; a root cell not on the list, or on it as another role: unreachable (#1028)",
        wr == ["給 root/t7", "給 root/t8", "給幽靈"],
        &[&ur],
    );
    t.w(&ugc, ugt); // (back as it was)
    t.w(&nl, &nlt);
    match had {
        Some(c) => t.w(&gc, c),
        None => t.w(&gc, ""),
    }
    let vg = format!("{}", jp(&kg(t, &fhg, &cg, &conf, &[], true, &["task", "new", "問 t56", "--json"])).at("id").n() as i64);
    kg(t, &fhg, &cg, &conf, &[("KIT_TAB", "t6")], false, &["task", "act", &vg, "等 t56 回", "--wait", "ask:t56"]);
    t.w(&fhgl, "");
    kg(t, &fhg, &cg, &conf, &[("KIT_TAB", "t56")], false, &["task", "say", &vg, "--kind", "reply", "--answers", "1", "可以，照做"]);
    let vo = kg(t, &fhg, &cg, &conf, &[], true, &["task", "show", &vg, "--json"]);
    let m = jp(&vo).at("acts.0.wait.met").clone();
    t.check(
        "task say --kind reply --answers K from the one an action asks (ask:<its tab>): that wait met (answered, its words), the action woken",
        m.at("result").is_s("answered") && m.at("note").is_s("可以，照做") && t.read(&fhgl).contains("等的事到了：ask t56"),
        &[&vo, &t.read(&fhgl)],
    );
    let o1 = tt(t, "t6", &["act", &h, "部署完再測", "--wait", "on:deploy-web", "--eta", "5"]);
    let wl = {
        let v = waits(&ch, true);
        v[v.len().saturating_sub(2)..].join("\n")
    };
    x.log_clear();
    t.hc_on();
    let o2 = t.kit_out(&["event", "on", "core-upgrade", "done", "--note", "升好了", "--json"]);
    t.hc_off();
    let o3 = t.kit_out(&["event", "on", "core", "done", "--json"]);
    let o4 = t.kit_out(&["event", "on", "deploy", "done", "--json"]);
    let (n0, n1) = (wc_l(&ch), wc_l(&evf));
    let z41 = "0".repeat(41);
    let r1 = t.kit(&["event", "on", "Core", "done"]);
    let r2 = t.kit(&["event", "on", "a_b", "done"]);
    let r3 = t.kit(&["event", "on", &z41, "done"]);
    let r4 = tt(t, "t6", &["act", &h, "x", "--wait", "on:"]);
    let r5 = tt(t, "t6", &["act", &h, "x", "--wait", "on:a.b"]);
    let l = t.hc_log();
    let none = |o: &Out| jp(o).at("matched").is("[]") && jp(o).at("posted").null();
    t.check(
        "--wait on:<name>: no eta by default (--eta given: kept); kit event on <name>: the whole name meets it (met, woken); a part of it does not; bad names refused",
        o1.text() == format!("kit: 提醒：沒有哪項沒做完的行動提到 deploy-web，等於沒人會發 on:deploy-web；給會做完那件事的格加一項：kit task act {h} \"做完跑 kit event on deploy-web done\" --agent <格>，不然這項會一直等；你自己的背景指令做完會發的，不用理這句\n任務 #{h} 記下行動 #3：部署完再測（等 on:deploy-web，預計 5 分鐘內）")
            && wl == "on:core-upgrade 2:none\non:deploy-web 3:300"
            && jp(&o2).is(&format!(r#"{{"kind":"on","key":"core-upgrade","result":"done","matched":[{{"id":{h},"k":2,"agent":"ci6","tab":"t6","sent":true}}],"posted":null,"opened":false}}"#))
            && l.iter().any(|x| x.contains(&format!(" t6 [#my-repo #{h}] 等的事到了：on core-upgrade done（升好了） → 行動 #2：升級完就驗")))
            && none(&o3)
            && none(&o4)
            && [&r1, &r2, &r3, &r4, &r5].iter().all(|o| o.rc != 0)
            && wc_l(&ch) == n0
            && wc_l(&evf) == n1,
        &[&o1, &wl, &o2, &o3, &o4, &l.join("\n")],
    );
}

// ---------- Windows: tests/ps/task2.ps1 ----------
/// the wait lines of a card as task2.ps1 shows them ("<text> K:<eta - time or none>"), joined by ,
fn ps_waits(p: &Path, last: usize) -> String {
    let v = waits(p, true);
    v[v.len().saturating_sub(last)..].join(",")
}
fn ps(t: &mut Ctx, x: &Tk) {
    let td = &x.td;
    let evf = td.join("events.tsv");
    let keys = |j: &J| j.keys().join(",");
    t.unenv("HC_TERMINAL_ID");
    t.unenv("KIT_TAB");
    t.w(&x.conf.join("tabs/t6/tab.tsv"), "agent\tci6\n");
    t.kit(&["pending", "add", "--no-task", "t", "--keep", "--id", "a1", "要你同意：上線"]);
    t.hc_on();
    t.kit(&["pending", "answer", "a1", "好，上吧"]); // (an ask event once: not unwired below)
    t.hc_off();
    let e = new_id(t, &["等事件"]);
    let ce = x.card(&e);
    t.env("HC_TERMINAL_ID", "t6");
    tk(t, &["take", &e]);
    let j1 = jp(&tko(t, &["act", &e, "CI 綠了就合併", "--wait", "ci:34F3AC7DEADBEEF", "--json"]));
    tk(t, &["act", &e, "PR 合併後部署"]);
    let o2 = tk(t, &["act", &e, "2", "--wait", "pr:5550", "--eta", "5"]);
    kt(t, "t6", &["pending", "add", "--no-task", "t", "--keep", "--id", "q9", "要不要上線", "--choice", "可以"]);
    tk(t, &["act", &e, "等回答", "--wait", "ask:q9"]);
    tk(t, &["act", &e, "等 qa 看完"]);
    tk(t, &["act", &e, "審查過了就發", "--wait", &format!("review:ABCDEF1234567{}", "0".repeat(27)), "--eta", "30"]);
    let o3 = tk(t, &["stopcheck"]);
    t.unenv("HC_TERMINAL_ID");
    let wl = ps_waits(&ce, usize::MAX);
    t.check(
        "task act --wait: a wait line (a sha in lowercase; eta: ci 40 minutes, --eta, ask none); K --wait on one there; stopcheck: a wait still to come does not block, 等 without --wait: told",
        j1.at("k").is_n(1.0) && o2.text() == format!("任務 #{e} 的行動 #2 等 pr:5550，預計 5 分鐘內") && wl == format!("ci:34f3ac7deadbeef 1:2400,pr:5550 2:300,ask:q9 3:none,review:abcdef1234567{} 5:1800", "0".repeat(27)) && o3.text() == format!("任務 #{e} 還有：行動 #4 等 qa 看完（要等什麼就用 kit task act {e} 4 --wait 種類:鍵 記下來，到了會叫醒你）"),
        &[&o2, &wl, &o3],
    );
    let j = show(t, &e);
    let w = j.at("acts.0.wait");
    t.check(
        "task show --json: an act's wait: kind, key, since, eta, met, progress; none: null",
        keys(j.at("acts.0")) == ACT.join(",") && keys(w) == "kind,key,since,eta,met,progress" && w.at("progress").null() && w.at("kind").is_s("ci") && w.at("key").is_s("34f3ac7deadbeef") && w.at("eta").n() - w.at("since").n() == 2400000.0 && w.at("met").null() && j.at("acts.2.wait.eta").null() && j.at("acts.3.wait").null(),
        &[&format!("{j:?}")],
    );
    // patrol: overdue, a time come, unwired (ask: kit pending answer above sent one)
    let xn = last_card(td) + 1;
    let p = now() - 3600;
    let q = p + 600;
    let cx = x.card(xn);
    t.w(&cx, format!("{p}\tnew\t\t\t巡邏等待\tweb\n{p}\ttake\tci6\tt6\t\t\n{p}\tact\tci6\tt6\t等 review\t|\n{p}\twait\tci6\tt6\treview:1234567\t1|{q}\n{p}\tact\tci6\tt6\t到點\t|\n{p}\twait\tci6\tt6\ttime:{q}\t2|{q}\n"));
    x.log_clear();
    t.hc_on();
    let j = jp(&t.kit_out(&["office", "patrol", "--json"]));
    t.hc_off();
    let od: Vec<&J> = j.at("stuck").arr().iter().filter(|s| s.at("why").is_s("overdue")).collect();
    let l = t.hc_log().join("\n");
    t.check(
        "office patrol --json: overdue (k, kind:key, minutes over), unwired; a time come: met, a notice, woken",
        od.len() == 1
            && od[0].at("id").is_n(xn as f64)
            && od[0].at("since").is_n((q * 1000) as f64)
            && od[0].at("k").is_n(1.0)
            && od[0].at("wait").is_s("review:1234567")
            && od[0].at("over").is_n(50.0)
            && pj(j.at("unwired")) == "ci,pr,review"
            && has(&cx, "\tmet\t\t\t\t2|time\n")
            && l.lines().any(|x| part(x, &format!("t6 [#web #{xn}] 等的時間到了（{D}{D}:{D}{D}）→ 行動 #2：到點"))),
        &[&format!("{j:?}"), &l],
    );
    x.log_clear();
    t.hc_on();
    t.kit(&["office", "patrol", "--nudge"]);
    t.kit(&["office", "patrol", "--nudge", "--idle", "0"]);
    t.hc_off();
    let l = t.hc_log();
    t.check(
        "office patrol --nudge: an overdue wait said to whose it is, once a wait",
        l.iter().filter(|x| x.contains("巡邏：等 review:1234567")).count() == 1 && l.iter().filter(|x| x.ends_with(&format!("t6 [#web #{xn}] 巡邏：等 review:1234567 過了預計時間（行動 #1），現在卡在哪？"))).count() == 1,
        &[&l.join("\n")],
    );
    // idle (kit 0.31.4): not when every action not done waits for its event (not met, not past its eta; ask:/on: with no eta too)
    let y = xn + 1;
    let p = now() - 10800;
    let q = p + 600;
    let r = p + 14400;
    t.w(&x.card(y), format!("{p}\tnew\t\t\t全在等\tweb\n{p}\ttake\tci9\tt9\t\t\n{p}\tact\tci9\tt9\t等簽\t|\n{p}\twait\tci9\tt9\task:sign-accept\t1|\n{p}\tact\tci9\tt9\t等部署\t|\n{p}\twait\tci9\tt9\ton:y-deploy\t2|{r}\n"));
    t.w(&x.card(y + 1), format!("{p}\tnew\t\t\t一個沒在等\tweb\n{p}\ttake\tci9\tt9\t\t\n{p}\tact\tci9\tt9\t等簽\t|\n{p}\twait\tci9\tt9\task:sign-two\t1|\n{p}\tact\tci9\tt9\t寫說明\t|\n"));
    t.w(&x.card(y + 2), format!("{p}\tnew\t\t\t等過頭\tweb\n{p}\ttake\tci9\tt9\t\t\n{p}\tact\tci9\tt9\t等升級\t|\n{p}\twait\tci9\tt9\ton:y-late\t1|{q}\n"));
    let j = jp(&t.kit_out(&["office", "patrol", "--json"]));
    let wy = |k: &str| {
        let mut v: Vec<i64> = j.at("stuck").arr().iter().filter(|s| s.at("why").is_s(k) && (y as f64..=(y + 2) as f64).contains(&s.at("id").n())).map(|s| s.at("id").n() as i64).collect();
        v.sort();
        v.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",")
    };
    t.check(
        "office patrol: idle not when every action not done waits (ask: no eta, on: before its eta); one not waiting: idle; past its eta: idle and overdue",
        wy("idle") == format!("{},{}", y + 1, y + 2) && wy("overdue") == format!("{}", y + 2),
        &[&format!("{j:?}")],
    );
    // kit event
    x.log_clear();
    t.hc_on();
    let j = jp(&t.kit_out(&["event", "ci", "34F3AC7DEADBEEF0011", "ok", "--note", "全綠", "--json"]));
    let o2 = t.kit(&["event", "review", &format!("abcdef1234567{}", "0".repeat(27)), "ok"]);
    t.hc_off();
    let j3 = jp(&t.kit_out(&["event", "pr", "9999", "merged", "--json"]));
    let el = file_lines(&evf);
    let f = |i: usize, k: usize| el.get(el.len().wrapping_sub(i)).and_then(|l| l.split('\t').nth(k)).unwrap_or("").to_string();
    let l = t.hc_log().join("\n");
    let m = j.at("matched");
    t.check(
        "event: kept, the wait met (a met line, a notice), woken; a longer sha meets a shorter ci wait, a review wait its whole sha (#150-31); no match: matched []",
        j.at("key").is_s("34f3ac7deadbeef0011")
            && m.arr().len() == 1
            && m.at("0.id").is_n(e.parse().unwrap_or(0.0))
            && m.at("0.k").is_n(1.0)
            && m.at("0.agent").is_s("ci6")
            && m.at("0.tab").is_s("t6")
            && m.at("0.sent").t()
            && has(&ce, "\tmet\t\t\t全綠\t1|ok\n")
            && has(&ce, "\tnotice\t\t\t事件：ci 34f3ac7 綠 → 叫醒 ci6（行動 1）\tci6\n")
            && l.contains(&format!("t6 [#my-repo #{e}] 等的事到了：ci 34f3ac7 綠（全綠） → 行動 #1：CI 綠了就合併"))
            && o2.text() == format!("記下事件：review abcdef1 綠\n  任務 #{e} 行動 #5（ci6）：審查過了就發（送給 t6）")
            && j3.at("matched").arr().is_empty()
            && f(1, 1) == "pr"
            && f(3, 2) == "34f3ac7deadbeef0011",
        &[&format!("{j:?}"), &o2, &l],
    );
    let j = show(t, &e);
    let o2 = at(t, "t6", &["task", "stopcheck"]);
    let m = j.at("acts.0.wait.met");
    t.check(
        "task show --json: met at, result, note; stopcheck: a met wait blocks",
        keys(m) == "at,result,note" && m.at("result").is_s("ok") && m.at("note").is_s("全綠") && j.at("acts.0.done").f() && o2.has(&format!("任務 #{e} 還有：行動 #1 CI 綠了就合併（等的 ci:34f3ac7deadbeef 到了：ok，全綠）")),
        &[&o2],
    );
    kt(t, "t6", &["pending", "add", "--no-task", "t", "--keep", "--id", "q9", "要不要上線", "--choice", "可以"]);
    t.hc_on();
    t.kit(&["pending", "answer", "q9", "上線"]);
    t.hc_off();
    let l = t.hc_log().join("\n");
    t.check(
        "pending answer: the action waiting on it (--wait ask:ID): met, woken",
        has(&ce, "\tmet\t\t\t上線\t3|answered\n") && l.contains(&format!("t6 [#my-repo #{e}] 等的事到了：ask q9 answered（上線） → 行動 #3：等回答")),
        &[&l],
    );
    let (n0, n1) = (t.read(&ce).len(), t.read(&evf).len());
    let mut bad = 0;
    for a in [
        &["event", "ci", "123abc", "ok"][..],
        &["event", "ci", "zzzzzzz", "ok"],
        &["event", "time", "1700000000", "ok"],
        &["event", "ci", "abcdef1", "OK"],
        &["event", "ci", "abcdef1"],
        &["event", "pr", "012", "ok"],
        &["event", "ask", ".x", "answered"],
        &["event", "ci", "abcdef1", "ok", "extra"],
        &["task", "act", &e, "x", "--wait", "ci"],
        &["task", "act", &e, "x", "--wait", "foo:1"],
        &["task", "act", &e, "x", "--wait", "time:25:00"],
        &["task", "act", &e, "x", "--wait", "time:10:00", "--eta", "3"],
        &["task", "act", &e, "x", "--eta", "3"],
        &["task", "act", &e, "1", "done", "--wait", "pr:1"],
        &["task", "act", &e, "9", "--wait", "pr:1"],
    ] {
        if t.kit(a).rc != 0 {
            bad += 1;
        }
    }
    let j = t.kit_out(&["event", "ci", "12", "ok", "--json"]);
    t.check(
        "event, --wait: bad keys, kinds, results, words, --eta: refused (usage), nothing written",
        bad == 15 && code(&j) == "usage" && t.read(&ce).len() == n0 && t.read(&evf).len() == n1,
        &[&format!("{bad}"), &j],
    );
    at(t, "t6", &["task", "act", &e, "定時", "--wait", "time:23:59"]);
    let c: Vec<String> = last_line(&ce).split('\t').map(String::from).collect();
    let k: i64 = c.get(4).and_then(|s| s.get(5..)).and_then(|s| s.parse().ok()).unwrap_or(0);
    let nw = now();
    t.check(
        "task act --wait time:HH:MM: the next one in unix seconds, its eta the time itself",
        c.get(1).map(String::as_str) == Some("wait") && k > nw && k <= nw + 86400 && c.get(5).map(String::as_str) == Some(format!("6|{k}").as_str()),
        &[&c.join("\t")],
    );
    // kit event, none waiting (kit 0.31.1): posted on the card it is about, else --channel's channel, else only kept
    let g = new_id(t, &["事件沒人等"]);
    let cg = x.card(&g);
    let n0 = file_lines(&ce).len();
    let j1 = jp(&t.kit_out(&["event", "ci", "34f3ac7", "fail", "--note", "又紅了", "--json"]));
    let j2 = jp(&t.kit_out(&["event", "pr", "77", "ok", "--task", &g, "--json"]));
    let o3 = t.kit(&["event", "pr", "78", "merged", "--note", &format!("合併了 Task: {g}")]);
    let tr = t.dir().join("trailer");
    let _ = std::fs::create_dir_all(&tr);
    t.git(&tr, &["init", "-q"]);
    t.git(&tr, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", &format!("fix\n\nTask: {g}")]);
    let head = t.git(&tr, &["rev-parse", "HEAD"]);
    t.cd(&tr);
    let j4 = jp(&t.kit_out(&["event", "review", &head, "ok", "--json"]));
    t.cd(&x.w);
    let g5 = last_card(td);
    let j5 = jp(&t.kit_out(&["event", "pr", "79", "closed", "--channel", "web", "--json"]));
    let j7 = jp(&t.kit_out(&["event", "pr", "80", "ok", "--json"]));
    let el = file_lines(&ce);
    let f4 = |i: usize| el.get(el.len().wrapping_sub(i)).and_then(|l| l.split('\t').nth(4)).unwrap_or("").to_string();
    let gl = t.read(&cg);
    t.check(
        "event none waiting: posted on the card it is about (a card that once waited, --task, Task: N in the note, the commit's trailer; who took it woken, #257), else only kept: not red, --channel opens no card (#150 action 76)",
        j1.at("matched").arr().is_empty()
            && j1.at("posted").is_s(&format!("card:{e}"))
            && el.len() == n0 + 2
            && f4(2) == "事件：ci 34f3ac7 紅（又紅了）— 沒有行動在等"
            && f4(1) == "叫醒 ci6：ci 34f3ac7 紅 沒有行動在等"
            && j2.at("posted").is_s(&format!("card:{g}"))
            && o3.text() == format!("記下事件：pr 78 merged\n  沒有行動在等：記在任務 #{g}")
            && j4.at("posted").is_s(&format!("card:{g}"))
            && gl.matches("\tnotice\t").count() == 3
            && gl.contains("\tnotice\t\t\t事件：pr 77 綠 — 沒有行動在等\t\n")
            && j5.at("posted").null()
            && last_card(td) == g5
            && j7.at("posted").null(),
        &[&o3, &gl],
    );
    // a fail no one waits for, no card, --channel (kit 0.31.6): a new card there taken by the supervisor, the note its first line, an
    // action for it; the same key again (fail, ok): that card, not a new one
    t.w(&x.conf.join("tabs/t3/tab.tsv"), "agent\tboss\n");
    x.log_clear();
    t.hc_on();
    let j1 = jp(&t.kit_out(&["event", "ci", "9a9a9a9", "fail", "--note", "build 段壞了", "--channel", "web", "--json"]));
    t.hc_off();
    let sl = t.hc_log().join("\n");
    let _ = std::fs::remove_dir_all(x.conf.join("tabs/t3"));
    let c = last_card(td);
    let a = std::fs::read_dir(td).map(|r| r.count()).unwrap_or(0);
    let j2 = jp(&t.kit_out(&["event", "ci", "9a9a9a9ff", "fail", "--channel", "web", "--json"]));
    let j3 = jp(&t.kit_out(&["event", "ci", "9a9a9a9", "ok", "--channel", "web", "--json"]));
    let j = show(t, &c.to_string());
    let th = |k: &str| j.at("thread").arr().iter().filter(|e| e.at("kind").is_s(k)).map(|e| e.at("text").s().to_string()).collect::<Vec<_>>().join("|");
    let pc_ = |o: &J, op: bool| o.at("posted").is_s(&format!("card:{c}")) && o.at("opened") == &J::Bool(op);
    t.check(
        "event fail none waiting, no card, --channel: a card taken by the supervisor, its act, sent to its tab; the same key (fail, ok): posted on it (fail again: the supervisor woken, #257; ok: closed, #258)",
        sl.contains(&format!(" t3 [#web #{c}] 沒人在等的紅：CI 紅：9a9a9a9 build 段壞了。看誰該修、派下去（kit task act {c}"))
            && pc_(&j1, true)
            && pc_(&j2, false)
            && pc_(&j3, false)
            && std::fs::read_dir(td).map(|r| r.count()).unwrap_or(0) == a
            && j.at("title").is_s("CI 紅：9a9a9a9 build 段壞了")
            && j.at("channel").is_s("web")
            && pj(j.at("agents")) == "boss"
            && j.at("acts").arr().len() == 1
            && j.at("acts.0.text").is_s("看誰該修、派下去（CI 紅沒人在等）")
            && j.at("acts.0.agent").is_s("boss")
            && th("reply") == "build 段壞了"
            && th("notice") == "事件：ci 9a9a9a9 紅 — 沒有行動在等|叫醒 boss：ci 9a9a9a9 紅 沒有行動在等|事件：ci 9a9a9a9 綠 — 沒有行動在等"
            && j.at("state").is_s("done")
            && j.at("proof").s().starts_with("CI 9a9a9a9 綠 "),
        &[&sl, &format!("{j:?}")],
    );
    // ci progress (queued, running, merged): kept on the wait, not met, no one woken; on:<name> (kit 0.31.2, kit api 1.40)
    let h = new_id(t, &["進度", "--channel", "my-repo"]);
    let ch = x.card(&h);
    t.env("HC_TERMINAL_ID", "t6");
    tk(t, &["take", &h]);
    tk(t, &["act", &h, "CI 綠了就合併", "--wait", "ci:7777AAA0"]);
    tk(t, &["act", &h, "升級完就驗", "--wait", "on:core-upgrade"]);
    t.unenv("HC_TERMINAL_ID");
    let n0 = file_lines(&ch).len();
    x.log_clear();
    t.hc_on();
    let j1 = jp(&t.kit_out(&["event", "ci", "7777aaa0ff", "queued", "--note", "排第 2，約 03:40", "--json"]));
    let o2 = t.kit(&["event", "ci", "7777aaa", "running", "--note", "跑到 task 段"]);
    t.hc_off();
    let j3 = jp(&t.kit_out(&["event", "ci", "8888bbb", "merged", "--note", &format!("Task: {h}"), "--json"]));
    let o4 = t.kit(&["event", "ci", "8888bbb", "queued"]);
    let j = show(t, &h);
    let o5 = tk(t, &["show", &h]);
    let hl = file_lines(&ch);
    let hf = |k: usize| hl.last().and_then(|l| l.split('\t').nth(k)).unwrap_or("").to_string();
    let m = j1.at("matched");
    let pp = j.at("acts.0.wait.progress");
    t.check(
        "event ci queued|running|merged: progress on the wait (a prog line; not met, no notice, no one woken), the newest in show, not in the thread; none waiting: posted null",
        m.arr().len() == 1
            && m.at("0.id").is_n(h.parse().unwrap_or(0.0))
            && m.at("0.k").is_n(1.0)
            && m.at("0.tab").is_s("t6")
            && m.at("0.sent").f()
            && j1.at("posted").null()
            && o2.text() == format!("記下事件：ci 7777aaa running\n  任務 #{h} 行動 #1（ci6）：CI 綠了就合併（記下進度）")
            && t.hc_log().is_empty()
            && hl.len() == n0 + 2
            && hf(1) == "prog"
            && hf(5) == "1|running"
            && j3.at("matched").arr().is_empty()
            && j3.at("posted").null()
            && o4.text() == "記下事件：ci 8888bbb queued\n  沒有行動在等：只記下來"
            && j.at("acts.0.wait.met").null()
            && keys(pp) == "at,result,note"
            && pp.at("result").is_s("running")
            && pp.at("note").is_s("跑到 task 段")
            && j.at("acts.1.wait.progress").null()
            && !j.at("thread").each("kind").iter().any(|k| k.is_s("prog"))
            && o5.has("行動 #1：CI 綠了就合併（ci6，等 ci:7777aaa0（跑到 task 段；剛剛））"),
        &[&o2, &o4, &o5, &format!("{j:?}")],
    );
    let xn = last_card(td) + 1;
    let p = now() - 3600;
    let q = p + 600;
    let r = p + 3540;
    t.w(&x.card(xn), format!("{p}\tnew\t\t\t進度逾時\tweb\n{p}\ttake\tci6\tt6\t\t\n{p}\tact\tci6\tt6\t等 CI 一\t|\n{p}\twait\tci6\tt6\tci:abcdef0\t1|{q}\n{p}\tact\tci6\tt6\t等 CI 二\t|\n{p}\twait\tci6\tt6\tci:abcdef9\t2|{q}\n{r}\tprog\t\t\t\t1|running\n{r}\tprog\t\t\t\t2|queued\n"));
    let j = jp(&t.kit_out(&["office", "patrol", "--json"]));
    t.check(
        "patrol: running or queued starts the eta window again (not overdue yet, #188)",
        !j.at("stuck").arr().iter().any(|s| s.at("why").is_s("overdue") && s.at("id").is_n(xn as f64)),
        &[&format!("{j:?}")],
    );
    let o1 = at(t, "t6", &["task", "act", &h, "部署完再測", "--wait", "on:deploy-web", "--eta", "5"]);
    let wl = ps_waits(&ch, 2);
    x.log_clear();
    t.hc_on();
    let j2 = jp(&t.kit_out(&["event", "on", "core-upgrade", "done", "--note", "升好了", "--json"]));
    t.hc_off();
    let j3 = jp(&t.kit_out(&["event", "on", "core", "done", "--json"]));
    let j4 = jp(&t.kit_out(&["event", "on", "deploy", "done", "--json"]));
    let (n0, n1) = (t.read(&ch).len(), t.read(&evf).len());
    let z41 = "0".repeat(41);
    let mut bad = 0;
    for a in [&["event", "on", "Core", "done"][..], &["event", "on", "a_b", "done"], &["event", "on", &z41, "done"], &["task", "act", &h, "x", "--wait", "on:"], &["task", "act", &h, "x", "--wait", "on:a.b"]] {
        if t.kit(a).rc != 0 {
            bad += 1;
        }
    }
    let l = t.hc_log().join("\n");
    t.check(
        "--wait on:<name>: no eta by default; kit event on <name>: the whole name meets it (met, woken), a part does not; bad names refused",
        o1.text() == format!("kit: 提醒：沒有哪項沒做完的行動提到 deploy-web，等於沒人會發 on:deploy-web；給會做完那件事的格加一項：kit task act {h} \"做完跑 kit event on deploy-web done\" --agent <格>，不然這項會一直等；你自己的背景指令做完會發的，不用理這句\n任務 #{h} 記下行動 #3：部署完再測（等 on:deploy-web，預計 5 分鐘內）")
            && wl == "on:core-upgrade 2:none,on:deploy-web 3:300"
            && j2.at("matched").arr().len() == 1
            && j2.at("matched.0.k").is_n(2.0)
            && j2.at("matched.0.sent").t()
            && l.contains(&format!("t6 [#my-repo #{h}] 等的事到了：on core-upgrade done（升好了） → 行動 #2：升級完就驗"))
            && j3.at("matched").arr().is_empty()
            && j3.at("posted").null()
            && j4.at("matched").arr().is_empty()
            && bad == 5
            && t.read(&ch).len() == n0
            && t.read(&evf).len() == n1,
        &[&o1, &wl, &l],
    );
    // an action given to this tab on a task another tab took: in its stopcheck too (kit 0.31.3)
    t.w(&x.conf.join("tabs/t11/tab.tsv"), "agent\taa\n");
    t.w(&x.conf.join("tabs/t12/tab.tsv"), "agent\tbe\n");
    let xa = new_id(t, &["A 接的"]);
    tt(t, "t11", &["take", &xa]);
    tk(t, &["act", &xa, "給 B 的", "--agent", "be"]);
    tk(t, &["act", &xa, "先做"]);
    tk(t, &["act", &xa, "B 接著做", "--agent", "t12", "--after", "2"]);
    tk(t, &["act", &xa, "B 等 CI", "--agent", "be", "--wait", "ci:abcdef1234"]);
    tt(t, "t12", &["act", &xa, "B 記的沒 --agent"]);
    let o1 = tt(t, "t12", &["stopcheck"]);
    let j = jp(&tto(t, "t12", &["stopcheck", "--json"]));
    tk(t, &["act", &xa, "1", "done", "--proof", "測過#1"]);
    let o3 = tt(t, "t12", &["stopcheck"]);
    t.hc_on();
    tk(t, &["act", &xa, "2", "done", "--proof", "測過#1"]);
    t.hc_off();
    let o4 = tt(t, "t12", &["stopcheck"]);
    tk(t, &["act", &xa, "3", "done", "--proof", "測過#1"]);
    let o5 = tt(t, "t12", &["stopcheck"]);
    t.check(
        "task stopcheck: an action given to this tab (its agent, or its tab id) on a task another tab took; not when done, its after not done, waiting, or written by it with no --agent",
        o1.text() == format!("任務 #{xa} 還有：行動 #1 給 B 的") && j.at("left").arr().len() == 1 && j.at("left.0.id").is_n(xa.parse().unwrap_or(0.0)) && j.at("left.0.k").is_n(1.0) && o3.text().is_empty() && o4.text() == format!("任務 #{xa} 還有：行動 #3 B 接著做") && o5.text().is_empty(),
        &[&o1, &o3, &o4, &o5],
    );
    // act N K --agent X: given to X (kit 0.32.7)
    let y = new_id(t, &["改派"]);
    tk(t, &["act", &y, "修測試", "--agent", "aa"]);
    let o6 = tk(t, &["act", &y, "1", "--agent", "be"]);
    let j6 = show(t, &y);
    let o7 = tt(t, "t12", &["stopcheck"]);
    let o8 = tt(t, "t11", &["stopcheck"]);
    let hy = format!("#{y} ");
    t.check(
        "task act N K --agent X: action K given to X (show, stopcheck: X has it, the old one not)",
        o6.has("行動 #1 改給 be") && j6.at("acts.0.agent").is_s("be") && o7.has(&hy) && !o8.has(&hy),
        &[&o6, &o7, &o8],
    );
    let hp = t.kit(&["help"]);
    t.check(
        "help: kit event, task act --wait",
        hp.lines().any(|l| l.starts_with("  kit event ci|scratch|pr|deploy|review|ask|on ")) && hp.lines().any(|l| l.starts_with("  kit task act <編號> <行動編號> --wait ")),
        &[&hp],
    );
    // what you say on a card goes to the one who took it; the card waits for its answer (kit 0.31.9, kit api 1.45)
    let u = new_id(t, &["問問看"]);
    tt(t, "t7", &["take", &u]);
    x.log_clear();
    t.hc_on();
    let j1 = jp(&tko(t, &["say", &u, "這個?", "--json"]));
    t.hc_off();
    let j2 = show(t, &u);
    tt(t, "t7", &["say", &u, "--kind", "reply", "在看了"]);
    let j3 = show(t, &u);
    let l = t.hc_log().join("\n");
    let q = |j: &J| j.at("thread").arr().iter().find(|e| e.at("text").is_s("這個?")).map(|e| e.at("answered").clone()).unwrap_or(J::No);
    t.check(
        "task say from you: to the one who took it, 站長問 and how to answer; the card asking until an agent answers",
        j1.at("asked").is_s("dev") && pj(j1.at("to")) == "t7" && l.contains(&format!("[#my-repo #{u}] 站長問：這個?（回：kit task say {u} --kind reply '…'）")) && j2.at("asking.to").is_s("dev") && q(&j2).f() && j3.at("asking").null() && q(&j3).t(),
        &[&l, &format!("{j2:?}")],
    );
    x.log_clear();
    t.hc_on();
    tk(t, &["say", &u, "說 \"好\" 吧"]);
    t.hc_off();
    let l = t.hc_log().join("\n");
    t.check(
        "task say: a \" in the words kept and reaches hc whole (PowerShell 5.1 cut it)",
        has(&x.card(&u), "\t說 \"好\" 吧\t") && l.contains("站長問：說 \"好\" 吧（回："),
        &[&l],
    );
}
/// a JSON array's values joined by , as PowerShell's -join ',' shows them (True, False; null: "")
fn pj(j: &J) -> String {
    j.arr()
        .iter()
        .map(|v| match v {
            J::Str(s) => s.clone(),
            J::Num(n) => format!("{n}"),
            J::Bool(true) => "True".into(),
            J::Bool(false) => "False".into(),
            _ => String::new(),
        })
        .collect::<Vec<_>>()
        .join(",")
}
