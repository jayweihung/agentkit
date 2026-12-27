//! kit note and kit pending (tests/sh/note.sh): an agent's one or two lines, what waits on its owner, the owner's answer
//! (choices, signed, taken back), agent-page's status.json. Linux and Mac only (agents found with ps; openssl's keys).
use crate::ctx::{Ctx, Out};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[allow(dead_code)]
mod jv {
    include!("../jv.rs");
}
use jv::{jf, jp, kin, kin_out, kin_path, kin_path_out, run_in, J};

/// kit-rs from a shell of its own (as a hook's command runs it): kit-rs looks for the agent above whoever ran it
const LAUNCH: &str = "\"$0\" \"$@\"; exit $?";

/// the text of a run (kin_out's, kit_out's: its stdout alone)
fn so(o: &Out) -> &str {
    o.text()
}

/// lines FROM..=TO of a file (sed -n FROM,TOp), joined by new lines
fn sedn(p: &Path, from: usize, to: usize) -> String {
    let s = std::fs::read_to_string(p).unwrap_or_default();
    s.lines().skip(from - 1).take(to + 1 - from).collect::<Vec<_>>().join("\n")
}
/// line N of a file put as V (sed -i Ns/.*/V/)
fn set_line(p: &Path, n: usize, v: &str) {
    let s = std::fs::read_to_string(p).unwrap_or_default();
    let mut l: Vec<String> = s.lines().map(String::from).collect();
    if l.len() >= n {
        l[n - 1] = v.into();
    }
    std::fs::write(p, l.join("\n") + "\n").unwrap();
}
/// grep -A N "^PRE" | grep -qxF WANT: a line starting PRE, or one of the N after it, is WANT
fn after_has(s: &str, pre: &str, n: usize, want: &str) -> bool {
    let l: Vec<&str> = s.lines().collect();
    (0..l.len()).filter(|&i| l[i].starts_with(pre)).any(|i| l[i..(i + n + 1).min(l.len())].iter().any(|x| *x == want))
}
/// a JSON object without keys K
fn without(d: &J, k: &[&str]) -> J {
    match d {
        J::Obj(m) => J::Obj(m.iter().filter(|(x, _)| !k.contains(&x.as_str())).cloned().collect()),
        _ => J::Bad,
    }
}
/// the pending item ID of status --json's or pending --json's list
fn item<'a>(d: &'a J, id: &str) -> &'a J {
    d["pending"].arr().iter().find(|x| x["id"].s() == id).unwrap_or(&J::Bad)
}
/// a folder's files and their bytes, in name order (snap: what status --json must not change)
fn snap(d: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut v = Vec::new();
    let mut st = vec![d.to_path_buf()];
    while let Some(x) = st.pop() {
        for e in std::fs::read_dir(&x).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                st.push(p);
            } else {
                v.push((p.clone(), std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
    v.sort();
    v
}
/// a test tool's output (openssl's keys and signatures), STDIN given
fn tool(prog: &str, a: &[&str], stdin: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let Ok(mut c) = Command::new(prog).args(a).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return Vec::new() };
    let _ = c.stdin.take().unwrap().write_all(stdin);
    c.wait_with_output().map(|o| o.stdout).unwrap_or_default()
}
fn b64(b: &[u8]) -> String {
    String::from_utf8_lossy(&tool("openssl", &["base64", "-A"], b)).trim().to_string()
}
/// a program in the background in folder D (the agents kit finds above it)
fn bg(p: &Path, a: &[&str], d: &Path) -> Child {
    Command::new(p).args(a).current_dir(d).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
}
fn stop(mut c: Child) {
    let _ = Command::new("pkill").args(["-P", &c.id().to_string()]).status();
    let _ = c.kill();
    let _ = c.wait();
}
/// FILE has something in it, waited for 5 s at most
fn wait_for(f: &Path) {
    for _ in 0..20 {
        if std::fs::metadata(f).is_ok_and(|m| m.len() > 0) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()
}
/// the first folder of the runner's PATH with PROG
fn which(prog: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).find(|d| d.join(prog).is_file())
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("Linux and Mac only (no tests/ps/note.ps1)");
    }
    let kr = t.kit_rs().to_string_lossy().into_owned();
    let nt = t.dir().join("note");
    let (w, conf, bin) = (nt.join("w"), nt.join("conf"), nt.join("bin"));
    for (n, s) in [("claude", "#!/bin/sh\n\"$@\"\n"), ("codex", "#!/bin/sh\n\"$@\"\n")] {
        t.w(&bin.join(n), s);
        let _ = Command::new("chmod").args(["+x", &bin.join(n).to_string_lossy()]).status();
    }
    std::fs::create_dir_all(&w).unwrap();
    let (claude, codex) = (bin.join("claude").to_string_lossy().into_owned(), bin.join("codex").to_string_lossy().into_owned());
    t.env("AGENTKIT_CONFIG", &conf);
    // note_sh: in NT/w; ag: kit below the fake claude (with ENV=… before it)
    let k = |t: &mut Ctx, a: &[&str]| kin(t, &w, a);
    let ko = |t: &mut Ctx, a: &[&str]| kin_out(t, &w, a);
    let ag = |t: &mut Ctx, env: &[&str], a: &[&str]| {
        let mut v: Vec<&str> = env.to_vec();
        v.extend([claude.as_str(), "sh", "-c", LAUNCH, kr.as_str()]);
        v.extend(a);
        run_in(t, &w, "env", &v)
    };
    // (... its stdout alone)
    let ago = |t: &mut Ctx, env: &[&str], a: &[&str]| {
        let mut v: Vec<&str> = vec!["-c", "exec \"$@\" 2>/dev/null", "sh", "env"];
        v.extend(env);
        v.extend([claude.as_str(), "sh", "-c", LAUNCH, kr.as_str()]);
        v.extend(a);
        run_in(t, &w, "sh", &v)
    };
    let notes = conf.join("notes");

    // ---------- kit note: an agent's one or two lines about where it is ----------
    let o = ag(t, &[], &["note", "改好 parser；下一步跑測試"]);
    let num = std::fs::read_dir(&notes).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().bytes().all(|c| c.is_ascii_digit()));
    t.check("note: written under the claude above it", o.rc == 0 && o.has("進度記下了") && num, &[&o]);
    let o = run_in(t, &w, "sh", &["-c", "exec \"$@\" 2>/dev/null", "sh", &codex, "sh", "-c", LAUNCH, &kr, "note", "--json", "第一行\n目標：修 #12"]);
    let d = jp(&so(&o));
    t.check(
        "note --json: the codex above, its folder, two lines",
        d["tool"].s() == "codex" && d["text"].s() == "第一行\n目標：修 #12" && d["dir"].s().ends_with("/note/w") && d["at"].n() > 0,
        &[&o],
    );
    let o = run_in(t, &w, &claude, &["sh", "-c", "\"$0\" note \"一\" >/dev/null && \"$0\" note && \"$0\" note --pid $PPID --json", &kr]);
    let s = o.text();
    let d = jp(s.lines().last().unwrap_or(""));
    t.check(
        "note: the agent reads its own back (text and --pid --json)",
        s.lines().any(|l| l == "一") && s.contains("（剛剛）") && d["text"].s() == "一" && d["tool"].s() == "claude",
        &[&o],
    );
    let o = ko(t, &["note", "--pid", "1", "--json"]);
    let d = jp(&so(&o));
    t.check("note --pid --json: none -> text null", d["text"].is_null() && d["pid"].n() == 1, &[&o]);
    let ws = w.to_string_lossy().into_owned();
    let o = ko(t, &["note", "--history", "--json", "--dir", &ws]);
    let n = jp(&so(&o))["notes"].clone();
    t.check(
        "note --history --json: that folder, newest first, gone agents too",
        n.len() == 3 && n[0]["text"].s() == "一" && n[2]["text"].s().starts_with("改好"),
        &[&o],
    );
    let o = k(t, &["note", "--history", "--dir", &ws]);
    t.check("note --history: for people, two lines indented", o.lines().any(|l| l == "  目標：修 #12"), &[&o]);
    let o = k(t, &["note", "--history", "--dir", "/nowhere"]);
    t.check("note --history: nothing there said so", o.has("還沒有人寫過進度"), &[&o]);
    let o = ag(t, &[], &["note", "a\nb\nc"]);
    t.check("note: three lines refused", o.rc != 0 && o.has("最多兩行"), &[&o]);
    let long = "0".repeat(1100);
    let o = ago(t, &[], &["note", "--json", &long]);
    t.check("note: too long refused (code too-long)", o.rc != 0 && jp(&so(&o))["error"]["code"].s() == "too-long", &[&o]);
    // (the parent gone: nothing above)
    let na = nt.join("na");
    run_in(t, &w, "sh", &["-c", "\"$0\" note x --json > \"$1\" 2>/dev/null &", &kr, &na.to_string_lossy()]);
    wait_for(&na);
    let s = t.read(&na);
    t.check("note: no agent above -> no-agent", jp(&s)["error"]["code"].s() == "no-agent", &[&s]);
    let sp = Command::new("sleep").arg("30").spawn().unwrap();
    let spid = sp.id().to_string();
    k(t, &["note", "--pid", &spid, "睡著的"]);
    t.w(&notes.join(&spid), "old start\nclaude\n/x\n1\nold text\n");
    let o = ko(t, &["note", "--pid", &spid, "--json"]);
    t.check("note: a reused pid (other start) is not shown", jp(&so(&o))["text"].is_null(), &[&o]);
    stop(sp);
    ag(t, &[], &["note", "z"]);
    t.check("note: notes of gone processes cleared on the next write", !notes.join(&spid).exists(), &[]);
    // what bash said itself: kit-rs's own now (#357): a pid that is gone, a notes folder that cannot be made (a file there)
    let cf2 = nt.join("cf2");
    t.w(&cf2.join("notes"), "");
    let o1 = k(t, &["note", "--pid", &spid, "x"]);
    t.env("AGENTKIT_CONFIG", &cf2);
    let o2 = ag(t, &[], &["note", "x"]);
    t.env("AGENTKIT_CONFIG", &conf);
    t.check(
        "note: a pid that is gone, a notes folder it cannot write: said by kit-rs, exit 1",
        o1.rc == 1 && o1.has(&format!("沒有這個程序：{spid}")) && o2.rc == 1 && o2.has(&format!("寫不進 {}/notes", cf2.display())),
        &[&o1, &o2],
    );
    // Codex's sandbox: no ps, so the note goes under its thread; found for the Codex's pid through its newest rollout
    let tid = "01a1d92c-3657-7dc0-8a16-10aed8cdcde4";
    let w2 = nt.join("w2");
    std::fs::create_dir_all(&w2).unwrap();
    let cx = nt.join("cx");
    run_in(t, &w2, "sh", &["-c", "CODEX_THREAD_ID=$2 \"$0\" note --json 沙箱裡寫的 > \"$1\" 2>/dev/null &", &kr, &cx.to_string_lossy(), tid]);
    wait_for(&cx);
    let s = t.read(&cx);
    let d = jp(&s);
    t.check(
        "note in Codex's sandbox (no agent found, CODEX_THREAD_ID): kept under its thread",
        d["pid"].is_null() && d["session"].s() == tid && d["tool"].s() == "codex" && d["text"].s() == "沙箱裡寫的" && notes.join(format!("codex-{tid}")).is_file(),
        &[&s],
    );
    let w2s = w2.to_string_lossy().into_owned();
    let ro = t.home().join(format!(".codex/sessions/2026/11/14/rollout-2026-11-14T16-25-03-{tid}.jsonl"));
    t.w(
        &ro,
        &format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{tid}\",\"cwd\":\"{w2s}\"}},\"cwd\":\"{w2s}\"}}\n"),
    );
    let cxp = bg(&bin.join("codex"), &["sleep", "30"], &w2);
    let cxpid = cxp.id().to_string();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let cxo = ko(t, &["note", "--pid", &cxpid, "--json"]);
    let d = jp(&so(&cxo));
    t.check(
        "note --pid of that Codex: its thread's note (newest rollout in its folder)",
        d["pid"].n().to_string() == cxpid && d["session"].s() == tid && d["text"].s() == "沙箱裡寫的",
        &[&cxo],
    );
    let o = ko(t, &["note", "--history", "--json", "--dir", &w2s]);
    let n = jp(&so(&o))["notes"][0].clone();
    t.check("note --history: a Codex thread's note has pid null and its session", n["pid"].is_null() && n["session"].s() == tid, &[&o]);
    stop(cxp);

    // ---------- kit pending: what an agent or a service waits on its owner for (kind owner in status --json) ----------
    let pd = notes.join("pending");
    let cp = bg(&bin.join("claude"), &["sleep", "600"], &w);
    let cpid = cp.id().to_string();
    std::thread::sleep(std::time::Duration::from_millis(500));
    let o = k(t, &["pending", "add", "--no-task", "t", "--pid", &cpid, "--id", "core-0001", "要你同意：裝伺服器的 core 0001"]);
    let f = pd.join("core-0001");
    t.check(
        "pending add --pid: kept under its id, tied to that agent",
        o.rc == 0 && o.has("記下了：core-0001（等到了跑 kit pending done core-0001）") && sedn(&f, 2, 2) == cpid,
        &[&o],
    );
    let l6 = sedn(&f, 6, 6);
    t.check(
        "pending add: the agent's process and the ones above it (for finding its terminal)",
        l6.split(' ').next() == Some(cpid.as_str()) && l6.split_whitespace().count() >= 2,
        &[&l6],
    );
    k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "svc", "服務在等你：換金鑰"]);
    let svc = pd.join("svc");
    t.check(
        "pending add --keep: no agent (until kit pending done)",
        svc.is_file() && sedn(&svc, 2, 2).is_empty() && sedn(&svc, 5, 5) == "服務在等你：換金鑰",
        &[],
    );
    ag(t, &[], &["pending", "add", "--no-task", "t", "--id", "auto", "等一下"]);
    let l2 = sedn(&pd.join("auto"), 2, 2);
    t.check("pending add: tied to the agent above it (the claude that ran it)", !l2.is_empty() && l2.bytes().all(|c| c.is_ascii_digit()), &[&l2]);
    set_line(&svc, 4, "1000");
    k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "svc", "服務在等你：換金鑰（第二次）"]);
    let sn = snap(&conf);
    let o = t.kit_out(&["status", "--json"]);
    let d = jp(&so(&o));
    let p = d["pending"].arr();
    let (a, b) = (&d["pending"][0], &d["pending"][1]);
    t.check(
        "status --json: owner items, the agent's gone one not listed, the same id again waits since the first time",
        o.rc == 0
            && p.iter().map(|x| x["id"].s()).collect::<Vec<_>>() == ["core-0001", "svc"]
            && a["kind"].s() == "owner"
            && a["pid"].n().to_string() == cpid
            && a["what"].s() == "要你同意：裝伺服器的 core 0001"
            && a["dir"].s().ends_with("/note/w")
            && a["since"].n() > 1_000_000_000_000
            && !a["machine"].s().is_empty()
            && b["pid"].is_null()
            && b["since"].n() == 1_000_000
            && b["what"].s().ends_with("（第二次）"),
        &[&o],
    );
    t.check("status --json: still writes nothing (the gone agent's item is left for kit pending)", snap(&conf) == sn, &[]);
    let o = k(t, &["pending"]);
    let s = o.text();
    let core = s.lines().any(|l| {
        l.strip_prefix("core-0001：要你同意：裝伺服器的 core 0001（").is_some_and(|r| {
            let r = r.strip_prefix("剛剛，").or_else(|| {
                let d = r.trim_start_matches(|c: char| c.is_ascii_digit());
                (d.len() < r.len()).then_some(())?;
                d.strip_prefix(" 分鐘前，")
            });
            r.is_some() && l.contains("/note/w）")
        })
    });
    t.check(
        "pending: lists what waits; the gone agent's item removed",
        core && o.has("svc：服務在等你：換金鑰（第二次）") && !pd.join("auto").exists(),
        &[&o],
    );
    let o = k(t, &["pending", "done", "svc"]);
    let o2 = k(t, &["pending", "done", "svc"]);
    t.check(
        "pending done: removed; again: says there is none (not an error)",
        o.has("拿掉了：svc") && !svc.exists() && o2.rc == 0 && o2.has("沒有 svc 這一項"),
        &[&o, &o2],
    );
    let o = k(t, &["pending", "add", "--no-task", "t", "--id", "../x", "y"]);
    let o2 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--pid", "1", "y"]);
    let o3 = k(t, &["pending", "add", "--no-task", "t", "--keep", &"0".repeat(301)]);
    t.check(
        "pending add: a bad id, --keep with --pid, too long: refused",
        o.rc != 0 && o.has("用法") && o2.rc != 0 && o2.has("用法") && o3.rc != 0 && o3.has("太長"),
        &[&o, &o2, &o3],
    );
    stop(cp);
    let o = t.kit_out(&["status", "--json"]);
    t.check("status --json: the agent gone, its item not listed", so(&o).lines().any(|l| l == "  \"pending\": [],"), &[&o]);
    let o = k(t, &["pending"]);
    let empty = std::fs::read_dir(&pd).map(|r| r.flatten().all(|e| e.file_name().to_string_lossy().starts_with('.'))).unwrap_or(true);
    t.check("pending: nothing waits, said so", o.has("沒有在等你的事") && empty, &[&o]);

    // a tab and its agent (kit 0.21.0, kit api 1.26): notes and waits carry them; a wait with an agent outlives the process
    t.w(&conf.join("tabs/t7/tab.tsv"), "agent\tqa\n");
    t.w(&conf.join("tabs/t8/tab.tsv"), "agent\tdev\n");
    let o = ago(t, &["HC_TERMINAL_ID=t7"], &["note", "--json", "角色的進度"]);
    let d = jp(&so(&o));
    t.check("note: Herdr's terminal and its agent, in the note", d["tab"].s() == "t7" && d["agent"].s() == "qa", &[&o]);
    let o = ago(t, &["KIT_TAB=t8", "HC_TERMINAL_ID=t7"], &["note", "--json", "x"]);
    let d = jp(&so(&o));
    t.check("note: kit open's tab first, and that tab's agent", d["tab"].s() == "t8" && d["agent"].s() == "dev", &[&o]);
    let o = ko(t, &["note", "--history", "--agent", "qa", "--json"]);
    let o2 = k(t, &["note", "--history", "--agent", "qa"]);
    let d = jp(&so(&o));
    let n = d["notes"].arr();
    t.check(
        "note --history --agent: what that agent wrote, in any tab or folder",
        d["agent"].s() == "qa" && n.iter().map(|x| x["text"].s()).collect::<Vec<_>>() == ["角色的進度"] && n[0]["tab"].s() == "t7" && o2.has("格子 t7，qa"),
        &[&o, &o2],
    );
    // (#693: after a compact a cell got the notes of others that work in the same folder)
    let o = ko(t, &["note", "--history", "--tab", "t7", "--json"]);
    let o2 = ko(t, &["note", "--history", "--json"]);
    let of = |o: &Out| jp(&so(o))["notes"].arr().iter().map(|x| x["text"].s().to_string()).collect::<Vec<_>>();
    t.check("note --history --tab: what that cell wrote, not another in the same folder", of(&o) == ["角色的進度"] && of(&o2).contains(&"x".to_string()), &[&o, &o2]);
    ag(t, &["HC_TERMINAL_ID=t7"], &["pending", "add", "--no-task", "t", "要你同意：上線", "--id", "r1", "--choice", "可以"]);
    ag(t, &["HC_TERMINAL_ID=t9"], &["pending", "add", "--no-task", "t", "要你同意：別的", "--id", "r2", "--choice", "可以"]);
    let o = k(t, &["pending"]);
    let st = jp(&so(&t.kit_out(&["status", "--json"])));
    let r1 = item(&st, "r1");
    t.check(
        "pending: a wait with an agent stays when its process is gone; one without goes",
        o.lines().any(|l| l.strip_prefix("r1：要你同意：上線（").is_some_and(|r| r.contains("，qa")))
            && !o.lines().any(|l| l.starts_with("r2"))
            && r1["tab"].s() == "t7"
            && r1["agent"].s() == "qa",
        &[&o],
    );

    // choices and the owner's answer (kit 0.22.0, kit api 1.27): kept in decisions.log, told to the tab with hc send, removed
    let fhc = nt.join("fakehc");
    let log = fhc.join("log");
    t.w(
        &fhc.join("hc"),
        &format!("#!/bin/sh\ncase \"$*\" in *--help) echo \"--ttl\"; exit 0;; esac\nprintf \"%s\\n\" \"$*\" | sed -E \"s/ [0-2][0-9]:[0-5][0-9] / /\" >> \"{}\"\n", log.display()),
    );
    let _ = Command::new("chmod").args(["+x", &fhc.join("hc").to_string_lossy()]).status();
    let fh = [fhc.as_path()];
    // (PATH="$FHC:$PATH": kit_path's folders, then the ones kit needs: the runner's PATH)
    let path: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let tb = t.bin();
    let fh_path: Vec<&Path> = fh.iter().copied().chain([tb.as_path()]).chain(path.iter().map(|p| p.as_path())).collect();
    ag(t, &["HC_TERMINAL_ID=t7"], &["pending", "add", "--no-task", "t", "要你同意：上線哪一台", "--id", "q1", "--choice", "正式站", "--choice", " 測試站 "]);
    let o = k(t, &["pending"]);
    let st = jp(&so(&t.kit_out(&["status", "--json"])));
    t.check(
        "pending add --choice: listed, and choices in status --json",
        o.lines().any(|l| l == "  選項：正式站｜測試站") && sedn(&pd.join("q1"), 9, 10) == "正式站\n測試站" && item(&st, "q1")["choices"] == jp(r#"["正式站","測試站"]"#) && item(&st, "r1")["choices"] == jp(r#"["可以"]"#),
        &[&o],
    );
    let o1 = k(t, &["pending", "add", "--no-task", "t", "--keep", "x", "--choice", "1", "--choice", "2", "--choice", "3", "--choice", "4", "--choice", "5", "--choice", "6", "--choice", "7"]);
    let o2 = k(t, &["pending", "add", "--no-task", "t", "--keep", "x", "--choice", &"0".repeat(81)]);
    t.check("pending add --choice: more than 6, or one too long: refused", o1.rc != 0 && o1.has("最多 6 個") && o2.rc != 0 && o2.has("太長"), &[&o1, &o2]);
    // (#467) jay answers in the App, by a button: a tab's question with none refused (--fyi, --by-hand may); a script's (no tab) gets 知道了
    let tk = |t: &mut Ctx, a: &[&str]| {
        let mut v = vec!["KIT_TAB=t7", kr.as_str(), "pending", "add", "--no-task", "t", "--keep"];
        v.extend(a);
        run_in(t, &w, "env", &v)
    };
    let o1 = tk(t, &["--id", "n1", "要你同意：沒選項"]);
    let o2 = tk(t, &["--id", "n2", "看一下就好", "--fyi"]);
    let o3 = tk(t, &["--id", "n4", "要你同意：插卡", "--by-hand", "要他的手"]);
    let o4 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "n3", "CI：要你同意：上線"]);
    // kit far runs another machine's script as KIT_TAB=<machine>/<user>, no KIT_AGENT: a script's still
    let o5 = run_in(t, &w, "env", &["KIT_TAB=m1/ci", kr.as_str(), "pending", "add", "--no-task", "t", "--keep", "--id", "n5", "CI：別台"]);
    // one to sign (a prefix or --sign) with no choice: refused, a script's too (a signed 知道了 reads as a yes)
    let o6 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "key-n6", "CI：換金鑰", "--sign"]);
    let o7 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "n7", "CI：簽一下", "--sign"]);
    let st = jp(&so(&t.kit_out(&["status", "--json"])));
    t.check(
        "pending add (#467): a tab's with no --choice refused, not kept; --fyi, --by-hand: kept, no choices; no tab (a script's): 知道了",
        o1.rc == 1
            && o1.has("站長按不了：加 --choice 可以 --choice 先不要")
            && !pd.join("n1").exists()
            && o2.rc == 0
            && item(&st, "n2")["choices"] == jp("[]")
            && item(&st, "n2")["fyi"] == J::Bool(true)
            && o3.rc == 0
            && item(&st, "n4")["choices"] == jp("[]")
            && o4.rc == 0
            && item(&st, "n3")["choices"] == jp(r#"["知道了"]"#)
            && item(&st, "n3")["tab"].is_null()
            && o5.rc == 0
            && item(&st, "n5")["choices"] == jp(r#"["知道了"]"#)
            && o6.rc == 1
            && o6.has("站長按不了")
            && !pd.join("key-n6").exists()
            && o7.rc == 1
            && !pd.join("n7").exists(),
        &[&o1, &o2, &o3, &o4, &o5, &o6, &o7],
    );
    for x in ["n2", "n3", "n4", "n5"] {
        k(t, &["pending", "done", x]);
    }
    // (#781) --root: the question rootd runs is kit's own words (the script's path, sha256, size, lines, its 用途 line, the
    // review's record), signed, 裝 or 先不要, root-mac-…; one at a time; words of its own, a review of another sha, a
    // root-mac- name without --root: refused
    let h = t.home();
    let (sc, rv) = (h.join("inst.sh"), h.join("rev.txt"));
    t.w(&sc, "#!/bin/bash\n# 用途：裝測試\necho hi\n");
    t.w(&rv, "給過 1555c38b1410bb28617c169730ec49fd6002c8093906e502173081bf338dab6f t1h\n");
    let (scs, rvs) = (sc.display().to_string(), rv.display().to_string());
    // (#1002) the machine named, this one; none or another: refused
    let mc = if cfg!(windows) { std::env::var("COMPUTERNAME").unwrap_or_default() } else { String::from_utf8_lossy(&Command::new("hostname").arg("-s").output().unwrap().stdout).trim().to_string() };
    let m1 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "m1", "--root", &scs, "--review", &rvs]);
    let m2 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "m2", "--root", &scs, "--review", &rvs, "--machine", "host-air"]);
    let r1 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "x1", "--root", &scs, "--review", &rvs, "--machine", &mc]);
    let r2 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "x2", "--root", &scs, "--review", &rvs, "--machine", &mc]);
    let r3 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "x3", "裝這個", "--root", &scs, "--review", &rvs, "--machine", &mc]);
    let r4 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "root-mac-x4", "要你簽：裝", "--sign", "--choice", "裝"]);
    let st = jp(&so(&t.kit_out(&["status", "--json"])));
    k(t, &["pending", "done", "root-mac-x1"]);
    t.w(&sc, "#!/bin/bash\n# 用途：裝測試\necho bye\n");
    let r5 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "x5", "--root", &scs, "--review", &rvs, "--machine", &mc]);
    t.w(&sc, "#!/bin/bash\n# 用途：裝測試\necho \"${L}）\\$L）\"\necho \"停用：$L）\"\n");
    let r6 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "x6", "--root", &scs, "--review", &rvs, "--machine", &mc]);
    let want = format!("要你簽：在 {mc} 用 root 跑 inst.sh（用途，agent 寫的：裝測試）｜root-mac-run v2｜機器:{mc}｜檔:{scs}｜sha256:1555c38b1410bb28617c169730ec49fd6002c8093906e502173081bf338dab6f｜大小:41｜行數:3｜審查:rev.txt sha256:f0c48072f697b7b7（紀錄在 jay 帳號寫得動，只是提醒）｜停用：sudo launchctl bootout system/dev.qt.rootd");
    t.check(
        "pending add --root (#781): kit writes the question rootd reads back (path, sha256, size, lines, 用途, review), signed, 裝｜先不要, root-mac-x1; a second while it waits, words of its own, a root-mac- name without --root, a review of another sha, a $name then full-width (bash 3.2), no --machine or another one (#1002): refused",
        r1.rc == 0
            && m1.rc == 1
            && m1.has("要帶 --machine")
            && m2.rc == 1
            && m2.has("只能在這台跑")
            && item(&st, "root-mac-x1")["what"] == J::Str(want.clone())
            && item(&st, "root-mac-x1")["sign"] == J::Bool(true)
            && item(&st, "root-mac-x1")["choices"] == jp(r#"["裝", "先不要"]"#)
            && r2.rc == 1
            && r2.has("已經有一題 root-mac-x1")
            && r3.rc == 1
            && r3.has("kit 自己寫")
            && r4.rc == 1
            && r4.has("只能由 kit pending add --root")
            && r5.rc == 1
            && r5.has("第一行要是「給過")
            && !pd.join("root-mac-x5").exists()
            && r6.rc == 1
            && r6.has("第 4 行有 $變數 後面緊接中文"),
        &[&r1, &r2, &r3, &r4, &r5, &r6, &m1, &m2],
    );
    // (#961) --root asked from another machine: its script and rootd are there, refused; an answer while the folder takes no
    // writes (the cards moving): 沒有答到, not 已經有人答了, and the question stays
    let far = run_in(t, &w, "env", &["KIT_TAB=far1/t2", kr.as_str(), "pending", "add", "--no-task", "t", "--keep", "--id", "x7", "--root", &scs, "--review", &rvs, "--machine", &mc]);
    k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "w1", "要你同意：試", "--choice", "好"]);
    let _ = Command::new("chmod").args(["555", &pd.to_string_lossy()]).status();
    let shut = k(t, &["pending", "answer", "w1", "--", "好"]);
    let _ = Command::new("chmod").args(["755", &pd.to_string_lossy()]).status();
    t.check(
        "pending (#961): --root from another machine refused; an answer while the folder is read-only says 沒有答到 and keeps the question",
        far.rc == 1 && far.has("far1/t2 掛的 --root 收不了") && !pd.join("root-mac-x7").exists() && (cfg!(windows) || (shut.rc == 1 && shut.has("沒有答到") && pd.join("w1").is_file())),
        &[&far, &shut],
    );
    k(t, &["pending", "done", "w1"]);
    // #459: the phone's own signature names, with or without --sign: refused (the phone refuses to sign them too)
    let r1 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "root-connect", "要你簽：連 root", "--choice", "好", "--sign"]);
    let r2 = k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "root-enroll", "要你同意：登錄", "--choice", "好"]);
    t.check(
        "pending add (#459): ids root-connect, root-enroll refused",
        r1.rc == 1 && r1.has("不能拿來掛題") && !pd.join("root-connect").exists() && r2.rc == 1 && r2.has("不能拿來掛題") && !pd.join("root-enroll").exists(),
        &[&r1, &r2],
    );
    let dl = conf.join("decisions.log");
    let last = |p: &Path| std::fs::read_to_string(p).unwrap_or_default().lines().last().unwrap_or("").to_string();
    let o = kin_path_out(t, &w, &fh_path, &["pending", "answer", "q1", "正式站", "--json"]);
    let d = jp(&so(&o));
    t.check(
        "pending answer: decisions.log, hc send to its tab, the item removed, --json",
        o.rc == 0
            && d["undo"].n() > 1_000_000_000_000
            && d["from"].s() == "terminal"
            && without(&d, &["undo", "from", "host", "tab"]) == jp(r#"{"id":"q1","answer":"正式站","sent":true}"#)
            && t.read(&log).trim_end_matches('\n') == "send t7 [你的回答] 要你同意：上線哪一台：正式站"
            && jv::cut(&last(&dl), &[2, 3, 4, 6, 7]) == "q1\t要你同意：上線哪一台\t正式站\tt7\tqa"
            && !pd.join("q1").exists(),
        &[&o],
    );
    k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "q3", "要你同意：刪掉舊的"]);
    let o = ko(t, &["pending", "answer", "q3", "--json", "--", "-先不要 --json"]);
    let d = jp(&so(&o));
    t.check(
        "pending answer ID -- TEXT (the phone app): the answer may start with -, sent false without a tab",
        o.rc == 0
            && d["undo"].n() > 1_000_000_000_000
            && d["from"].s() == "terminal"
            && without(&d, &["undo", "from", "host", "tab"]) == jp(r#"{"id":"q3","answer":"-先不要 --json","sent":false}"#)
            && jv::cut(&last(&dl), &[2, 3, 4]) == "q3\t要你同意：刪掉舊的\t-先不要 --json"
            && !pd.join("q3").exists(),
        &[&o],
    );
    let o = ko(t, &["pending", "answer", "q1", "again", "--json"]);
    t.check("pending answer: an id not there: not_found", o.rc != 0 && jp(&so(&o))["error"]["code"].s() == "not_found", &[&o]);
    k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "q5", "要你同意：長的"]);
    let o = ko(t, &["pending", "answer", "q5", &"x".repeat(301), "--json"]);
    t.check(
        "pending answer: longer than 300 bytes: too-long, the item kept",
        o.rc != 0 && jp(&so(&o))["error"]["code"].s() == "too-long" && pd.join("q5").exists(),
        &[&o],
    );
    k(t, &["pending", "done", "q5"]);

    // signed decisions (kit 0.28.0, kit api 1.34): pending add --sign, answer --sig, kit decisions verify. A P-256 key made
    // with openssl signs like herdr-sign (DER, base64). NOHS: PATH without herdr-sign (kit then verifies with openssl)
    let nohs: Vec<&Path> = [tb.as_path()].into_iter().chain(path.iter().filter(|d| !d.join("herdr-sign").is_file()).map(|p| p.as_path())).collect();
    let spub = t.home().join(".config/herdr-app/sign/pub.txt");
    let a0 = now();
    let a1 = a0 + 50;
    let a0s = a0.to_string();
    let ossl = which("openssl").is_some();
    t.check("openssl is here (the signature tests need it)", ossl, &[]);
    if ossl {
        let sk = t.dir().join("sk.pem");
        let skp = sk.to_string_lossy().into_owned();
        tool("openssl", &["ecparam", "-name", "prime256v1", "-genkey", "-noout", "-out", &skp], b"");
        let der = |pem: &[u8]| {
            let d = tool("openssl", &["ec", "-pubout", "-outform", "DER"], pem);
            b64(&d[d.len().saturating_sub(65)..])
        };
        let pubk = der(&std::fs::read(&sk).unwrap_or_default());
        let sign = |m: &[u8]| b64(&tool("openssl", &["dgst", "-sha256", "-sign", &skp], m));
        let pinned = Path::new("/etc/herdr/decision-sign.pub").is_file();
        ag(t, &["HC_TERMINAL_ID=t7"], &["pending", "add", "--no-task", "t", "要你同意：買 100 股", "--id", "s1", "--choice", "買", "--choice", "不買", "--sign"]);
        let out = k(t, &["pending"]);
        let st = jp(&so(&t.kit_out(&["status", "--json"])));
        let s1 = item(&st, "s1");
        let ks = s1.keys();
        let tail15 = ["sign", "fyi", "say", "in", "blocking", "default", "auto_at", "pages", "steps", "check", "check_result", "then", "task_title", "task_channel", "no_task"];
        t.check(
            "pending add --sign: a TAB sign line after the choices, sign in status --json (last; false without), said in the list",
            sedn(&pd.join("s1"), 9, 11) == "買\n不買\n\tsign"
                && s1["sign"] == J::Bool(true)
                && s1["choices"] == jp(r#"["買","不買"]"#)
                && ks.len() >= 15
                && ks[ks.len() - 15..] == tail15
                && item(&st, "r1")["sign"] == J::Bool(false)
                && after_has(&out.text(), "s1：", 2, "  要按指紋簽（手機或 Mac）"),
            &[&out],
        );
        let o = kin_path_out(t, &w, &fh_path, &["pending", "answer", "s1", "買", "--json"]);
        let o2 = ko(t, &["pending", "answer", "s1", "買", "--at", &a0s, "--json"]);
        let e = jp(&so(&o));
        t.check(
            "pending answer of a --sign item without --sig: need-sig, the item kept, nothing sent; --at without --sig: usage",
            o.rc != 0
                && e["error"]["code"].s() == "need-sig"
                && e["error"]["message"].s().contains("指紋")
                && pd.join("s1").exists()
                && !t.read(&log).contains("買")
                && o2.rc != 0
                && jp(&so(&o2))["error"]["code"].s() == "usage",
            &[&o, &o2],
        );
        // (#297 H3) a key- question written straight to the folder without its sign line: needs the signature all the same
        let raw = String::from_utf8_lossy(&std::fs::read(pd.join("s1")).unwrap_or_default()).replace("\n\tsign", "");
        std::fs::write(pd.join("key-raw"), &raw).unwrap();
        let o = kin_path_out(t, &w, &fh_path, &["pending", "answer", "key-raw", "買", "--json"]);
        let st = jp(&so(&t.kit_out(&["status", "--json"])));
        t.check(
            "a question named key-… with no sign line in its file (written there by hand): sign true in status --json, answered without --sig: need-sig, kept",
            !raw.contains("\tsign")
                && item(&st, "key-raw")["sign"] == J::Bool(true)
                && o.rc != 0
                && jp(&so(&o))["error"]["code"].s() == "need-sig"
                && pd.join("key-raw").exists(),
            &[&o],
        );
        let _ = std::fs::remove_file(pd.join("key-raw"));
        let r1 = ko(t, &["pending", "sign-message", "s1", "買", "--at", &a0s, "--host", "mac1"]);
        let sm = so(&r1);
        let o = ko(t, &["pending", "sign-message", "s1", " 買 ", "--at", &a0s, "--host", "mac1", "--json"]);
        let want = format!("herdr-decision-v1\ns1\n-\n要你同意：買 100 股\n買\n{a0}\nmac1");
        let d = jp(&so(&o));
        t.check(
            "pending sign-message (kit api 1.35): the exact message to sign (no newline at the end); --json: message, at, host; the item kept",
            r1.rc == 0 && sm == want && o.rc == 0 && d["message"].s() == sm && d["at"].n() == a0 as i64 && d["host"].s() == "mac1" && d.len() == 3 && pd.join("s1").exists(),
            &[&r1, &o],
        );
        let sig = sign(sm.as_bytes()); // (what herdr-sign signs: sign-message's output)
        t.w(&spub, &format!("{pubk}\n")); // the App's pub.txt: not trusted for an answer (an agent can write it, t1h)
        let nl = |t: &Ctx| t.read(&dl).lines().count();
        let n0 = nl(t);
        let o1 = kin_path_out(t, &w, &nohs, &["pending", "answer", "s1", "買", "--sig", &sig, "--at", &a0s, "--host", "mac1", "--json"]);
        let o2 = kin_path_out(t, &w, &nohs, &["pending", "answer", "s1", "買", "--sig", "AAAA", "--at", &a0s, "--host", "mac1", "--json"]);
        t.check(
            "pending answer --sig (#177, t1h): only root's pinned key counts; none here: refused (no-pub), signed right with the App's pub.txt here or made up (AAAA); nothing kept",
            pinned
                || (o1.rc != 0
                    && jp(&so(&o1))["error"]["code"].s() == "no-pub"
                    && o2.rc != 0
                    && jp(&so(&o2))["error"]["code"].s() == "no-pub"
                    && pd.join("s1").exists()
                    && nl(t) == n0),
            &[&o1, &o2],
        );
        let _ = std::fs::remove_file(&spub);
        k(t, &["pending", "done", "s1"]);
        let mut dls = t.read(&dl);
        dls += &format!("{a0}\ts1\t要你同意：買 100 股\t買\tmac1\tt7\t\t-\t{sig}\tterminal\t\n"); // (as kit keeps a signed answer: what verify reads)
        t.w(&dl, &dls);
        let tk2 = jp(&so(&ko(t, &["task", "new", "簽章測試", "--json"])))["id"].n().to_string();
        k(t, &["pending", "add", "--keep", "--id", "s2", "--task", &tk2, "--sign", "要你同意：換金鑰", "--choice", "好"]);
        let st = jp(&so(&t.kit_out(&["status", "--json"])));
        let tn2 = match &item(&st, "s2")["task"] {
            J::Num(n) if *n != 0.0 => (*n as i64).to_string(),
            J::Str(s) if !s.is_empty() => s.clone(),
            _ => "-".into(),
        };
        k(t, &["pending", "done", "s2"]);
        let m = format!("herdr-decision-v1\ns2\n{tn2}\n要你同意：換金鑰\n好\n{a1}\nmac1");
        let mut dls = t.read(&dl);
        dls += &format!("{a1}\ts2\t要你同意：換金鑰\t好\tmac1\t\t\t{tn2}\t{}\tterminal\t\n", sign(m.as_bytes()));
        t.w(&dl, &dls);
        // (#961) a signature with no task beside it: checked too, not passed over
        t.w(&dl, &format!("{dls}{a1}\ts0\t沒寫卡的\t好\tmac1\t\t\t\t{}\tterminal\t\n", sign(b"not this")));
        let nt = kin_path_out(t, &w, &nohs, &["decisions", "verify", "--pub", &pubk, "--json"]);
        let nj = jp(&so(&nt));
        t.check("decisions verify: a bad signature with no task: listed, exit 1", nt.rc != 0 && nj["checked"].n() == 3 && nj["bad"].arr().iter().any(|x| x["id"].s() == "s0"), &[&nt]);
        t.w(&dl, &dls);
        let o = kin_path_out(t, &w, &nohs, &["decisions", "verify", "--pub", &pubk, "--json"]);
        let o2 = kin_path(t, &w, &nohs, &["decisions", "verify", "--pub", &pubk]);
        t.check(
            "decisions verify (openssl): the signed lines only (one asked in a task: its number signed), all good: exit 0",
            tk2 != i64::MIN.to_string() && tn2 == tk2 && o.rc == 0 && jp(&so(&o)) == jp(r#"{"pinned":false,"checked":2,"ok":2,"bad":[]}"#) && o2.rc == 0 && o2.text() == "簽過的決定 2 筆：對 2 筆",
            &[&o, &o2],
        );
        let kp = tool("openssl", &["ecparam", "-name", "prime256v1", "-genkey", "-noout"], b"");
        let other = der(&kp);
        let two = t.dir().join("two.pub");
        t.w(&two, &format!("{other}\r\n\n{pubk}\n")); // two keys (the Mac's, the phone's), one a line: either one
        let m3 = kin_path_out(t, &w, &nohs, &["decisions", "verify", "--pub", &format!("@{}", two.display()), "--json"]);
        let d = jp(&so(&m3));
        t.check(
            "decisions verify --pub @file with two keys, one a line (t1h): each line checked against both, all good",
            m3.rc == 0 && d["checked"].n() == 2 && d["ok"].n() == 2,
            &[&m3],
        );
        let mut dls = t.read(&dl);
        let l: Vec<&str> = dls.lines().collect();
        let changed = l[l.len() - 2].replace("\t買\tmac1", "\t不買\tmac1");
        dls += &format!("{changed}\n1765000100\ts3\t要你同意：下單\t下\tmac1\t\t\t-\t\n");
        t.w(&dl, &dls);
        let o = kin_path_out(t, &w, &nohs, &["decisions", "verify", "--pub", &pubk, "--json"]);
        let o2 = kin_path(t, &w, &nohs, &["decisions", "verify", "--pub", &pubk]);
        let d = jp(&so(&o));
        let bad: Vec<(String, String, String, i64, String)> =
            d["bad"].arr().iter().map(|x| (x["id"].s().into(), x["why"].s().into(), x["answer"].s().into(), x["at"].n(), x["host"].s().into())).collect();
        let want = vec![
            ("s1".into(), "bad".into(), "不買".into(), a0 as i64 * 1000, "mac1".into()),
            ("s3".into(), "missing".into(), "下".into(), 1_765_000_100_000, "mac1".into()),
        ];
        let ls: Vec<&str> = o2.lines().collect();
        t.check(
            "decisions verify: an answer changed: bad; no signature: missing; exit 1, each listed",
            o.rc != 0
                && d["checked"].n() == 4
                && d["ok"].n() == 2
                && bad == want
                && o2.rc != 0
                && ls.iter().any(|l| l.starts_with("簽章不對：s1（") && l.ends_with("，mac1）要你同意：買 100 股 → 不買"))
                && ls.iter().any(|l| l.starts_with("沒有簽章：s3（"))
                && ls.iter().any(|l| *l == "簽過的決定 4 筆：對 2 筆，不對或沒簽 2 筆"),
            &[&o, &o2],
        );
        let o1 = ko(t, &["decisions", "verify", "--json"]);
        let o3 = ko(t, &["decisions", "verify", "--pub", "abc", "--json"]);
        // (no herdr-sign, no openssl on PATH)
        let o4 = kin_path_out(t, &w, &[], &["decisions", "verify", "--pub", &pubk, "--json"]);
        let e4 = jp(&so(&o4));
        t.check(
            "decisions verify: no key (no-pub), a bad key (usage), nothing to verify with (no-verifier): refused",
            (pinned || (o1.rc != 0 && jp(&so(&o1))["error"]["code"].s() == "no-pub"))
                && o3.rc != 0
                && jp(&so(&o3))["error"]["code"].s() == "usage"
                && o4.rc != 0
                && e4["error"]["code"].s() == "no-verifier"
                && e4["error"]["message"].s().contains("這台不能驗"),
            &[&o1, &o3, &o4],
        );
    }

    // ---------- 看就好 (--fyi) and taking an answer back within 10 seconds; note --page: agent-page's status.json from kit (kit 0.32.0, kit api 1.46) ----------
    t.w(&log, "");
    ag(t, &["HC_TERMINAL_ID=t7"], &["pending", "add", "--no-task", "t", "看一下報告", "--id", "f1", "--keep", "--fyi"]);
    let o1 = k(t, &["pending"]);
    let st = jp(&so(&t.kit_out(&["status", "--json"])));
    let o2 = k(t, &["pending", "add", "--no-task", "t", "--keep", "x", "--fyi", "--sign"]);
    t.check(
        "pending add --fyi: a TAB fyi line, fyi true in status --json (false without), no choices ([]), 看就好 in the list; --fyi with --sign refused",
        sedn(&pd.join("f1"), 9, 9) == "\tfyi" && item(&st, "f1")["fyi"] == J::Bool(true) && item(&st, "f1")["choices"] == jp("[]") && item(&st, "r1")["fyi"] == J::Bool(false) && after_has(&o1.text(), "f1：", 1, "  看就好") && o2.rc != 0,
        &[&o1, &o2],
    );
    let o1 = kin_path_out(t, &w, &fh_path, &["pending", "answer", "f1", "看過了", "--json"]);
    let o2 = kin_path_out(t, &w, &fh_path, &["pending", "undo", "f1", "--json"]);
    let o3 = k(t, &["pending", "undo", "f1"]);
    let d2 = jp(&so(&o2));
    let dll: Vec<String> = t.read(&dl).lines().map(String::from).collect();
    let tail2: String = dll[dll.len().saturating_sub(2)..].iter().map(|l| jv::cut(l, &[2, 4]).replace('\t', "|") + ";").collect();
    t.check(
        "pending undo: within 10 s the item back, a 收回 line in decisions.log, the tab told; again: not_found",
        jp(&so(&o1))["undo"].n() > 1_000_000_000_000
            && o2.rc == 0
            && d2["from"].s() == "terminal"
            && (d2["id"].s(), d2["undone"].s(), &d2["sent"]) == ("f1", "看過了", &J::Bool(true))
            && pd.join("f1").is_file()
            && sedn(&pd.join("f1"), 9, 9) == "\tfyi"
            && tail2 == "f1|看過了;f1|收回：看過了;"
            && t.read(&log).lines().last() == Some("send t7 [收回回答] 看一下報告：剛才回的「看過了」不算，題目回到等站長")
            && o3.rc != 0
            && o3.has("沒有剛回答的"),
        &[&o1, &o2, &o3],
    );
    k(t, &["pending", "answer", "f1", "看過了"]);
    set_line(&pd.join(".answered/f1"), 1, "1000");
    let o1 = ko(t, &["pending", "undo", "f1", "--json"]);
    t.check(
        "pending undo: after 10 s too-late, the item stays answered",
        o1.rc != 0 && jp(&so(&o1))["error"]["code"].s() == "too-late" && !pd.join("f1").exists(),
        &[&o1],
    );
    // where an answer came from: --from (else KIT_ANSWER_FROM, else terminal), this machine, the tab it ran in; kit pending --json: answered
    ag(t, &["HC_TERMINAL_ID=t7"], &["pending", "add", "--no-task", "t", "要你同意：換金鑰", "--id", "k1", "--keep", "--choice", "可以"]);
    let o1 = run_in(t, &w, "sh", &["-c", "exec \"$@\" 2>/dev/null", "sh", "env", "HC_TERMINAL_ID=t3", &kr, "pending", "answer", "k1", "你自己決定", "--from", "phone", "--json"]);
    let o2 = k(t, &["pending", "answer", "k1", "x", "--from", "fax"]);
    ag(t, &["HC_TERMINAL_ID=t7"], &["pending", "add", "--no-task", "t", "要你同意：再一題", "--id", "k2", "--keep", "--choice", "可以"]);
    run_in(t, &w, "env", &["KIT_ANSWER_FROM=desktop", &kr, "pending", "answer", "k2", "好"]);
    let o3 = ko(t, &["pending", "--json"]);
    let d1 = jp(&so(&o1));
    let k1 = t.read(&dl).lines().filter(|l| l.contains("\tk1\t")).map(|l| jv::cut(l, &[8, 9, 10, 11])).collect::<Vec<_>>().join("\n");
    let ev = t.read(&notes.join("tasks/events.tsv"));
    let d3 = jp(&so(&o3));
    let a = d3["answered"].arr();
    let firsts: Vec<(String, String, J)> = a.iter().take(2).map(|x| (x["id"].s().into(), x["from"].s().into(), x["by"].clone())).collect();
    t.check(
        "pending answer --from: kept in decisions.log (fields 10, 11; 8, 9 empty), events.tsv (from, host), --json; KIT_ANSWER_FROM; a bad one: usage; pending --json: answered, newest first",
        d1["from"].s() == "phone"
            && d1["tab"].s() == "t3"
            && !d1["host"].s().is_empty()
            && k1 == "\t\tphone\tt3"
            && ev.lines().filter(|l| l.contains("\task\tk1\tanswered\t")).any(|l| jv::cut(l, &[7, 8]) == "t3\tphone")
            && o2.rc != 0
            && o2.has("只能是 desktop")
            && firsts == vec![("k2".into(), "desktop".into(), J::Null), ("k1".into(), "phone".into(), J::Str("t3".into()))]
            && a[1]["question"].s() == "要你同意：換金鑰"
            && a[1]["signed"] == J::Bool(false)
            && d3.has("pending"),
        &[&o1, &o2, &o3],
    );
    // --say/--in: the exact sentence you type and where; --blocking: 卡住上線, listed first (kit 0.32.8, kit api 1.55)
    k(t, &["pending", "add", "--no-task", "t", "--keep", "--id", "a0", "要你看：舊的"]);
    set_line(&pd.join("a0"), 4, "1000");
    k(t, &["pending", "add", "--no-task", "t", "--by-hand", "t", "--keep", "--id", "s1", "要你同意：推 ci", "--say", "允許 kit push", "--in", "home/t2", "--blocking"]);
    k(t, &["pending", "add", "--no-task", "t", "--by-hand", "t", "--keep", "--id", "a2", "要你同意：第二個", "--say", "  好  "]);
    let o1 = k(t, &["pending"]);
    let o3 = ko(t, &["pending", "--json"]);
    let e1 = k(t, &["pending", "add", "--no-task", "t", "--by-hand", "t", "--keep", "x", "--in", "t2"]);
    let e2 = k(t, &["pending", "add", "--no-task", "t", "--by-hand", "t", "--keep", "x", "--say", "a", "--in", "a/b/c"]);
    let e3 = k(t, &["pending", "add", "--no-task", "t", "--by-hand", "t", "--keep", "x", "--say", &"0".repeat(301)]);
    let d = jp(&so(&o3));
    let sib = |id: &str| {
        let p = item(&d, id);
        (p["say"].clone(), p["in"].clone(), p["blocking"].clone())
    };
    let s = |x: &str| J::Str(x.into());
    let order: String = o1
        .text()
        .lines()
        .filter(|l| !l.starts_with("  "))
        .map(|l| l.split('：').next().unwrap_or(""))
        .filter(|l| l.starts_with('【') || ["s1", "a2", "a0"].contains(l))
        .map(|l| format!("{l} "))
        .collect();
    t.check(
        "pending add --say --in --blocking: TAB lines, --json say/in/blocking (null, false without), 卡住上線 first then 不急 newest first, 到 <格> 打：; --in alone, a bad --in, a long --say: refused",
        sedn(&pd.join("s1"), 9, 11) == "\tsay\t允許 kit push\n\tin\thome/t2\n\tblocking"
            && [sib("s1"), sib("a2"), sib("a0")] == [(s("允許 kit push"), s("home/t2"), J::Bool(true)), (s("好"), J::Null, J::Bool(false)), (J::Null, J::Null, J::Bool(false))]
            && order == "【卡住上線】 s1 【不急】 a2 a0 "
            && after_has(&o1.text(), "s1：", 1, "  到 home/t2 打：允許 kit push")
            && after_has(&o1.text(), "a2：", 1, "  打：好")
            && e1.rc != 0
            && e2.rc != 0
            && e2.lines().any(|l| l.starts_with("kit: --in 只能是"))
            && e3.rc != 0
            && e3.has("太長"),
        &[&o1, &o3, &e1, &e2, &e3],
    );
    for x in ["a0", "s1", "a2"] {
        k(t, &["pending", "done", x]);
    }
    let ap = t.home().join(".config/herdr-app/mods/agent-page");
    t.w(&ap.join("main.js"), "");
    ag(t, &["HC_TERMINAL_ID=t7"], &["pending", "add", "--no-task", "t", "要你看：第二題", "--id", "f2", "--keep", "--choice", "看過了"]);
    t.w(&ap.join(".pages/t9/status.json"), "{\"title\": \"手寫的\"}\n");
    ag(t, &["HC_TERMINAL_ID=t9"], &["note", "手寫的不蓋掉"]);
    let o1 = ag(t, &["HC_TERMINAL_ID=t7"], &["note", "做 page；下一步 驗證\n目標：進度一份"]);
    let h9 = t.read(&ap.join(".pages/t9/status.json"));
    let s7 = t.read(&ap.join(".pages/t7/status.json"));
    let d = jp(&s7);
    let up = d["updated"].s().chars().collect::<Vec<_>>();
    t.check(
        "note: in a Herdr tab, agent-page's status.json written from kit (by kit, its pending items, the note in doing, the goal its title); one written by hand: left",
        h9.trim_end_matches('\n') == "{\"title\": \"手寫的\"}"
            && d["by"].s() == "kit"
            && d["title"].s() == "目標：進度一份"
            && d["doing"][0]["text"].s() == "做 page；下一步 驗證"
            && d["waiting"].arr().iter().any(|w| w["cmd"].s() == "kit pending answer f2 …")
            && d["todo"] == jp("[]")
            && d["done"] == jp("[]")
            && up.len() >= 3
            && up[up.len() - 3] == ':',
        &[&o1, &s7, &h9],
    );
    let o1 = ago(t, &["HC_TERMINAL_ID=t9"], &["note", "--page", "--json"]);
    let o2 = k(t, &["note", "--page", "--history"]);
    let d9 = jf(&ap.join(".pages/t9/status.json"));
    t.check(
        "note --page: forced over one written by hand; --page with --history: usage",
        o1.rc == 0 && jp(&so(&o1))["file"].s().ends_with("/.pages/t9/status.json") && d9["by"].s() == "kit" && d9["waiting"] == jp("[]") && o2.rc != 0,
        &[&o1, &o2],
    );
    let o = ago(t, &["KIT_TAB=t8", "HC_TERMINAL_ID=t7"], &["note", "--page", "--json"]);
    t.check(
        "note --page: in a `kit open --tab <name>` cell, the page folder is Herdr's terminal id (what agent-page shows), not KIT_TAB",
        o.rc == 0 && jp(&so(&o))["file"].s().ends_with("/.pages/t7/status.json") && !ap.join(".pages/t8").exists(),
        &[&o],
    );
    // (#743) the page head the progress-note rule no longer spells out: printed whole; with anything else, usage
    let o = k(t, &["note", "--page-head"]);
    let o2 = k(t, &["note", "--page-head", "x"]);
    t.check(
        "note --page-head: the <script> a page puts after its <style> (theme from the #, the zoom); with more words: usage",
        o.rc == 0 && so(&o).starts_with("<script>(function(){var own;") && so(&o).trim_end().ends_with("</script>") && so(&o).contains("herdr-font") && so(&o).contains("img-zoom") && o2.rc != 0,
        &[&o, &o2],
    );
    k(t, &["pending", "done", "f2"]);
    k(t, &["pending", "done", "r1"]);
}
