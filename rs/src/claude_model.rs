//! (#878) Claude's newest model in every tab, no tab looked after by hand. Claude resumes a conversation on the model it had
//! (12/22: 50 tabs restarted for Opus 5.6 came back on 5.5, settings.json's model not looked at), so:
//! resume_args: kit open --resume gives that conversation's family (--model opus: the newest Claude Code knows);
//! follow: once one tab of this machine runs a newer one of a family, the tabs on an older one are queued to restart, once each;
//! list: kit tab claude (no tab): each tab's model, and why one has not moved
use crate::llm::{does, Llm};
use crate::sh::{cat, index_of, put, Sh, B};
use std::path::Path;

/// claude-FAMILY-VERSION: the family (--model's name for its newest) and the version's numbers; None: not one of these
fn fam(m: &[u8]) -> Option<(&'static str, Vec<u32>)> {
    let r = std::str::from_utf8(m).ok()?.strip_prefix("claude-")?;
    let (f, v) = r.split_once('-')?;
    let f = ["opus", "sonnet", "haiku", "fable"].into_iter().find(|x| *x == f)?;
    // (its [1m] and a date at its end are no version)
    let v: Vec<u32> = v.split('[').next()?.split('-').take_while(|x| x.len() < 8).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    (!v.is_empty()).then_some((f, v))
}

/// the model the Claude of PID runs on, as its status line last said; empty: not said yet
fn live(conf: &Path, pid: &[u8]) -> B {
    crate::hooks::str_of(b"model", &crate::hooks::claude_record_in(conf, pid).and_then(|f| crate::nf::read(f).ok()).unwrap_or_default())
}

/// the family the Claude of PID runs on; None: not said yet
pub(crate) fn family(sh: &Sh, pid: &[u8]) -> Option<&'static str> {
    fam(&live(&sh.conf, pid)).map(|x| x.0)
}

/// WHAT is follow's own row for a newer model, and the Claude of PID runs on that one (or a newer) already: changed by hand
/// (/model) since it was queued, nothing to restart for
pub(crate) fn there(sh: &Sh, pid: &[u8], what: &[u8]) -> bool {
    let Some(to) = what.strip_prefix(MOVE.as_bytes()).and_then(fam) else { return false };
    fam(&live(&sh.conf, pid)).is_some_and(|m| m.0 == to.0 && m.1 >= to.1)
}
/// how follow's rows of relaunch.tsv start
const MOVE: &str = "換成 ";

/// the model of the last answer in transcript lines D (not a sub-agent's, nor Claude Code's own <synthetic> ones)
fn last_model(d: &[u8]) -> Option<B> {
    d.rsplit(|&c| c == b'\n')
        .filter(|l| index_of(l, b"\"type\":\"assistant\"").is_some() && index_of(l, b"\"isSidechain\":true").is_none())
        .map(|l| crate::hooks::str_of(b"model", l))
        .find(|m| fam(m).is_some())
}

/// kit open claude's words when REST resumes a conversation by its id and names no model: --model FAMILY. A conversation
/// with no answer in it (only Claude Code's own <synthetic> lines: it was opened at the usage limit) says none: OWN, the
/// family this tab last ran on (tab.tsv claude.fam). (#1430) without it the machine's default took over, which one /model in
/// any tab sets for all: two tabs came back as haiku
pub(crate) fn resume_args(rest: &[B], own: &[u8]) -> Vec<B> {
    if rest.iter().any(|x| x == b"--model" || x.starts_with(b"--model=")) {
        return vec![];
    }
    let id = rest.iter().enumerate().find_map(|(i, x)| match x.as_slice() {
        b"-r" | b"--resume" => rest.get(i + 1).cloned(),
        x => x.strip_prefix(b"--resume=").map(|x| x.to_vec()),
    });
    let Some(id) = id.filter(|x| !x.is_empty() && x.iter().all(|c| c.is_ascii_hexdigit() || *c == b'-')) else { return vec![] };
    let Some(f) = crate::run::conv_file(&crate::sync_files::Paths::from_env(), &id) else { return vec![] };
    match last_model(&crate::hooks::tail_lines(&f, 4 << 20).0).as_deref().and_then(fam) {
        Some((f, _)) => vec![b"--model".to_vec(), f.as_bytes().to_vec()],
        None if !own.is_empty() && own.iter().all(u8::is_ascii_lowercase) => vec![b"--model".to_vec(), own.to_vec()],
        None => vec![],
    }
}

/// this machine's running Claude tabs: (tab, pid, model it runs on), by name
fn tabs(sh: &Sh) -> Vec<(B, B, B)> {
    let mut v: Vec<(B, B, B)> = crate::nf::read_dir(sh.conf.join("tabs"))
        .map(|r| r.flatten().map(|e| e.file_name().into_encoded_bytes()).filter(|i| !i.starts_with(b".") && crate::agents::tab_bad(i).is_none()).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|i| does(&sh.tab_get(i, b"tool"), Llm::model_by_kit))
        .filter_map(|i| {
            let pid = sh.tab_get(&i, b"pid");
            let m = live(&sh.conf, &pid);
            (!pid.is_empty() && crate::pending::alive(&pid)).then_some((i, pid, m))
        })
        .collect();
    v.sort();
    v
}
/// of V, those on an older model than another tab's of the same family: (tab, pid, the newest one's name)
fn behind(v: &[(B, B, B)]) -> Vec<(B, B, B)> {
    v.iter()
        .filter_map(|(t, pid, m)| {
            let me = fam(m)?;
            let top = v.iter().filter_map(|x| fam(&x.2).map(|f| (f, &x.2))).filter(|x| x.0 .0 == me.0).max_by(|a, b| a.0.cmp(&b.0))?;
            (top.0 .1 > me.1).then(|| (t.clone(), pid.clone(), top.1.clone()))
        })
        .collect()
}

/// the patrol's: the tabs behind, queued to restart (idle, as any other); once a tab for each new model (tab.tsv
/// claude.moved), so one put back on the older by hand, or whose Claude does not know the newer, is not restarted for ever
pub(crate) fn follow(sh: &Sh) {
    let all = tabs(sh);
    for (t, _, m) in &all {
        // (#1430) what resume_args falls back on (a card's for one task is not the tab's own)
        if let Some((f, _)) = fam(m).filter(|x| sh.tab_get(t, b"claude.fam") != x.0.as_bytes() && crate::claude_task::now(sh, t).model.is_empty()) {
            sh.tab_set(t, b"claude.fam", f.as_bytes());
        }
    }
    let v: Vec<_> = behind(&all).into_iter().filter(|(t, _, to)| sh.tab_get(t, b"claude.moved") != *to).collect();
    if v.is_empty() {
        return;
    }
    let rows: B = v.iter().flat_map(|(t, pid, to)| cat(&[t, b"\tclaude\t", MOVE.as_bytes(), to, b"\t", pid, b"\n"])).collect();
    crate::claude_token::queue(sh, rows, v.iter().map(|x| x.0.clone()).collect(), "換成新的 Claude 型號");
    for (t, _, to) in &v {
        sh.tab_set(t, b"claude.moved", to);
    }
}

/// kit tab claude: each running Claude tab here, its model, and the one it is behind (with why it waits)
pub(crate) fn list(sh: &Sh) -> i32 {
    let v = tabs(sh);
    let old = behind(&v);
    let q = crate::nf::read(sh.conf.join("relaunch.tsv")).unwrap_or_default();
    for (t, pid, m) in &v {
        let mut l = cat(&[t, "：".as_bytes(), if m.is_empty() { "還沒說是哪個型號".as_bytes() } else { m }]);
        if let Some((_, _, to)) = old.iter().find(|x| x.0 == *t) {
            let queued = crate::sync_files::records(&q).into_iter().any(|r| {
                let f: Vec<&[u8]> = r.split(|&c| c == b'\t').collect();
                f.len() > 3 && f[0] == t.as_slice() && f[3].trim_ascii() == pid.as_slice()
            });
            let st = crate::relaunch::load(sh, t);
            let why = if !queued {
                "沒有排重開：kit tab relaunch 它".as_bytes().to_vec()
            } else if st.pid == *pid && !st.why.is_empty() {
                cat(&["排著重開：".as_bytes(), &st.why])
            } else {
                "排著重開".as_bytes().to_vec()
            };
            l = cat(&[&l, "，還沒換到 ".as_bytes(), to, "（".as_bytes(), &why, "）".as_bytes()]);
        }
        put(false, &cat(&[&l, b"\n"]));
    }
    if v.is_empty() {
        put(false, "這台沒有開著的 Claude 格\n".as_bytes());
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t(t: &str, m: &str) -> (B, B, B) {
        (t.into(), b"1".to_vec(), m.into())
    }
    /// (#1034) Windows: a tab's pid may be the kit (or cmd.exe) its Claude runs under
    #[cfg(windows)]
    #[test]
    fn under_the_tabs_pid() {
        let d = crate::os::mktemp_d("kit-livetest").unwrap();
        crate::nf::create_dir_all(d.join("ctx")).unwrap();
        let mut ch = std::process::Command::new("ping").args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        crate::nf::write(d.join(format!("ctx/claude-{}.json", ch.id())), r#"{"session": "0123abcd-1", "model": "claude-opus-5-6"}"#).unwrap();
        let me = std::process::id();
        let got = (live(&d, me.to_string().as_bytes()), crate::agents::claude_sid(&d, me as i64, b""));
        let _ = ch.kill();
        let _ = ch.wait();
        let _ = crate::nf::remove_dir_all(&d);
        assert_eq!(got, (b"claude-opus-5-6".to_vec(), Some(b"0123abcd-1".to_vec())));
    }
    #[test]
    fn families() {
        assert_eq!(fam(b"claude-opus-5-6"), Some(("opus", vec![5, 6])));
        assert_eq!(fam(b"claude-sonnet-5"), Some(("sonnet", vec![5])));
        assert_eq!(fam(b"claude-haiku-4-5-20251001"), Some(("haiku", vec![4, 5])));
        assert_eq!(fam(b"claude-opus-4-6[1m]"), Some(("opus", vec![4, 6])));
        assert_eq!(fam(b"<synthetic>"), None);
        assert_eq!(fam(b"gpt-6"), None);
    }
    #[test]
    fn only_the_same_family_moves() {
        let v = [t("t1", "claude-opus-5-9"), t("t2", "claude-opus-5-10"), t("t3", "claude-sonnet-5-5"), t("t4", ""), t("t5", "claude-opus-5-10")];
        assert_eq!(behind(&v), [t("t1", "claude-opus-5-10")]);
    }
    #[test]
    fn last_answer_of_the_conversation_itself() {
        let d = br#"{"type":"assistant","message":{"model":"claude-sonnet-5-5"}}
{"isSidechain":true,"type":"assistant","message":{"model":"claude-haiku-5-5"}}
{"type":"assistant","message":{"model":"<synthetic>"}}
{"type":"user","message":"claude-opus-5-5"}
"#;
        assert_eq!(last_model(d), Some(b"claude-sonnet-5-5".to_vec()));
    }
}
