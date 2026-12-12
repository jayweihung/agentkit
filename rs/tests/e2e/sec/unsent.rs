//! kit list --json: since when a source has changes kit push would send, and a reminder in Herdr (kit 0.15.0, kit api 1.20)
//! (tests/sh/unsent.sh, tests/ps/unsent.ps1). A fake hc: hc doc set (the notice, on stdin) kept in a file; as an older hc it
//! doesn't know doc.
use crate::ctx::Ctx;
use std::collections::BTreeMap;
use std::path::Path;

#[cfg(unix)]
fn chmod_x(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
}
#[cfg(not(unix))]
fn chmod_x(_: &Path) {}
fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}
/// JSON TEXT's leaves (path TAB-joined -> its JSON text)
fn leaves(s: &str) -> BTreeMap<String, String> {
    let Ok(d) = kit_rs::json::Doc::parse(s.as_bytes()) else { return BTreeMap::new() };
    String::from_utf8_lossy(&d.leaves()).lines().filter_map(|l| l.rsplit_once('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
/// the dirty_since of source src-u in kit list --json (JSON text: null or a number; "" when not there)
fn src(s: &str) -> String {
    let l = leaves(s);
    let i = l.iter().find_map(|(k, v)| (v == "\"src-u\"").then(|| k.strip_prefix("sources\t")?.strip_suffix("\tname")).flatten());
    i.and_then(|i| l.get(&format!("sources\t{i}\tdirty_since")).cloned()).unwrap_or_default()
}
fn doc(old: i64) -> BTreeMap<String, String> {
    [("id", format!("\"src-u:{old}\"")), ("title", "\"Kit 來源還沒送出\"".into()), ("body", "\"src-u 有改動 31 分鐘還沒送出：其他機器拿不到（kit push --to src-u）\"".into())]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
}

pub fn run(t: &mut Ctx) {
    let td = t.dir();
    let (fh, s) = (td.join("fakehc"), td.join("src-u"));
    let un = t.home().join(".config/agentkit/unsent.tsv");
    t.env("FH", &fh);
    std::fs::create_dir_all(&fh).unwrap();
    let ss = s.to_string_lossy().into_owned();
    t.w(&s.join("rules/ur.md"), "Rule.\n");
    t.git(&s, &["init", "-q"]);
    t.git_commit(&s, "v1");
    if t.win() {
        // (only its first word, as the ps section's hc.cmd)
        let _ = std::fs::remove_file(t.bin().join("hc.cmd"));
        t.w(&t.bin().join("hc.cmd"), "@if not \"%~1\"==\"doc\" exit /b 1\r\n@findstr \"^\" > \"%FH%\\doc\"\r\n@exit /b 0\r\n");
        t.kit(&["init", &ss]);
        t.w(&s.join("rules/ur.md"), "Rule 2.\n");
        let t0 = now_ms() - 1000;
        let o = t.kit_out(&["list", "--json"]);
        let ds: i64 = src(o.text()).parse().unwrap_or(0);
        let u = t.read(&un);
        t.check("unsent: a source with changes to send: dirty_since (ms), kept in unsent.tsv", ds >= t0 && u.starts_with(&format!("src-u\t{ds}\t0")), &[&o, &u]);
        let old = ds - 31 * 60000;
        t.w(&un, format!("src-u\t{old}\t0\n"));
        t.kit_out(&["list", "--json"]);
        let d = t.read(&fh.join("doc"));
        let u = t.read(&un);
        let n: i64 = u.trim().split('\t').nth(2).and_then(|x| x.parse().ok()).unwrap_or(0);
        t.check("unsent: 30 minutes and more: hc doc set notice.kit-unsent, as the Kit panel words it", leaves(&d) == doc(old) && n > old, &[&d, &u]);
        return;
    }
    let hc = t.bin().join("hc");
    let _ = std::fs::remove_file(&hc);
    t.w(& &hc,
        "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$FH/log\"\n[ \"$1\" = doc ] || exit 1\n[ -f \"$FH/old\" ] && { echo '{\"error\":{\"kind\":\"usage\",\"message\":\"unrecognized subcommand '\"'\"'doc'\"'\"'\"}}'; exit 2; }\ncat >> \"$FH/doc\"; echo >> \"$FH/doc\"\n",
    );
    chmod_x(&hc);
    let log = fh.join("log");
    let log_empty = |t: &Ctx| t.read(&log).is_empty(); // ([ ! -s ]: none or empty)
    t.kit(&["init", &ss]);
    let o = t.kit_out(&["list", "--json"]);
    let s0 = src(o.text());
    t.check("unsent: a source with nothing to send: dirty_since null, nothing kept, hc not asked", s0 == "null" && !un.exists() && log_empty(&*t), &[&o]);
    t.w(&s.join("rules/ur.md"), "Rule 2.\n");
    let t0 = now_ms() / 1000 * 1000; // ($(date +%s) * 1000)
    let o1 = t.kit_out(&["list", "--json"]);
    let t1 = now_ms() / 1000 * 1000 + 1000;
    let s1 = src(o1.text());
    let o2 = t.kit_out(&["list", "--json"]);
    let n1: i64 = s1.parse().unwrap_or(-1);
    let u = t.read(&un);
    t.check(
        "unsent: changed: dirty_since is when kit first saw it (ms), the same next time (kept in unsent.tsv)",
        n1 >= t0 && n1 <= t1 && src(o2.text()) == s1 && u.lines().any(|l| l == format!("src-u\t{s1}\t0")) && log_empty(&*t),
        &[&o1, &o2, &u],
    );
    let old = n1 - 31 * 60000;
    t.w(&un, format!("src-u\t{old}\t0\n"));
    let n0 = now_ms() / 1000 * 1000;
    t.kit_out(&["list", "--json"]);
    let now = now_ms() / 1000 * 1000 + 1000;
    let (l, d, u) = (t.read(&log), t.read(&fh.join("doc")), t.read(&un));
    let until: i64 = u.lines().next().and_then(|x| x.split('\t').nth(2)).and_then(|x| x.parse().ok()).unwrap_or(0);
    t.check(
        "unsent: 30 minutes and more: a notice in Herdr (hc doc set notice.kit-unsent, on stdin), reminded again in 2 hours",
        l.lines().any(|x| x == "doc set notice.kit-unsent -") && leaves(&d) == doc(old) && until >= n0 + 7_200_000 && until <= now + 7_200_000,
        &[&l, &d, &u],
    );
    t.w(&log, "");
    t.kit_out(&["list", "--json"]);
    let l = t.read(&log);
    t.check("unsent: within the 2 hours: not again", l.is_empty(), &[&l]);
    t.w(&un, format!("src-u\t{old}\t0\n"));
    t.w(&fh.join("old"), "");
    t.w(&log, "");
    let o4 = t.kit_out(&["list", "--json"]);
    let (l, u) = (t.read(&log), t.read(&un));
    t.check(
        "unsent: an hc without doc: nothing said, asked again next time (until stays 0)",
        o4.rc == 0 && l.lines().any(|x| x.starts_with("doc set")) && u.lines().any(|x| x == format!("src-u\t{old}\t0")) && src(o4.text()) == old.to_string(),
        &[&o4, &l, &u],
    );
    t.git(&s, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qam", "v2"]);
    let o5 = t.kit_out(&["list", "--json"]);
    t.check("unsent: nothing left for kit push to send (committed): dirty_since null again, forgotten", src(o5.text()) == "null" && !un.exists(), &[&o5]);
}
