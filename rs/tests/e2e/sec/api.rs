//! kit api, the errors programs read, help; kit-rs alone (kit's folder its own, no KIT_RS_LIB: what kit.cmd hands kit-rs.exe)
//! as kit (tests/sh/api.sh; Linux and Mac only, as before)
use crate::ctx::{json_keys, Ctx, Out};

const LIB: [&str; 2] = ["KIT_RS_LIB", "KIT_LIB"];
/// F run with kit-rs alone (no KIT_RS_LIB, KIT_LIB: kit's folder the one kit-rs is in), kit's folder LIB if given
fn bare(t: &mut Ctx, lib: Option<&std::path::Path>, f: impl Fn(&Ctx) -> Out) -> Out {
    let u = t.repo().join("unix");
    for k in LIB {
        t.unenv(k);
    }
    if let Some(l) = lib {
        t.env("KIT_RS_LIB", l);
    }
    let o = f(&*t);
    t.env("KIT_RS_LIB", &u);
    t.env("KIT_LIB", &u);
    o
}

/// (win-same-a runs it on Windows)
pub fn packed(t: &mut Ctx) {
    // (#1451) --gzip: gzip's own bytes (Windows: no \n of them made \r\n), read back whole; no gzip here: the JSON as it is
    let z = t.kit_bytes(&["status", "--json", "--lite", "--gzip"]);
    let zf = t.dir().join("status.gz");
    t.w(&zf, &z);
    let back = std::process::Command::new("gzip").arg("-dc").stdin(std::fs::File::open(&zf).unwrap()).output();
    let v = back.map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    let (packed, whole) = match &v {
        Ok(v) => (z.starts_with(&[0x1f, 0x8b]), v.clone()),
        Err(_) => (z.starts_with(b"{"), String::from_utf8_lossy(&z).into_owned()),
    };
    t.check("status --json --gzip: gzip's bytes as they are, the whole JSON in them (no gzip here: the JSON)", packed && json_keys(&whole, "").contains(&"tasks".to_string()), &[&whole]);
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only (Linux, Mac)");
    }
    // ---------- api: the output format programs read ----------
    let o = t.kit(&["api"]);
    t.check("api: one line, major.minor (1.77)", o.rc == 0 && o.text() == "1.77", &[&o]);
    packed(t);
    // errors of the commands programs read: JSON on stdout, the words on stderr, exit not 0
    t.env("AGENTKIT_CONFIG", t.dir().join("noconf"));
    let (o, all) = (t.kit_out(&["list", "--json"]), t.kit(&["list", "--json"]));
    let o2 = t.kit_out(&["agents", "--json"]);
    t.unenv("AGENTKIT_CONFIG");
    t.check(
        "list --json before kit init: error not_init on stdout, the words on stderr",
        o.rc != 0 && o.text() == "{\"error\": {\"code\": \"not_init\", \"message\": \"還沒設定：先打  kit init <網址或資料夾>\"}}" && all.has("還沒設定"),
        &[&o, &all],
    );
    let o3 = t.kit_out(&["list", "--json", "--bad"]);
    t.check(
        "agents --json before kit init: not_init; a wrong option: usage",
        o2.text() == o.text() && o3.lines().any(|l| l.starts_with("{\"error\": {\"code\": \"usage\", ")),
        &[&o2, &o3],
    );
    // ---------- help ----------
    let o = t.kit(&["help"]);
    t.check("help: kit api is there", o.lines().any(|l| l.starts_with("  kit api  ")), &[&o]);
    // (grep -A1 "^  kit list": that line and the next)
    let a1 = |p: &str| {
        let l: Vec<&str> = o.lines().collect();
        (0..l.len()).filter(|&i| l[i].starts_with(p)).any(|i| l[i..(i + 2).min(l.len())].iter().any(|x| x.contains("--json --dir")))
    };
    t.check("help: --json --dir is under kit list", a1("  kit list") && !a1("  kit agent "), &[&o]);

    // ---------- kit-rs's own (#291 Windows D2: kit.cmd hands these to kit-rs.exe, no kit.ps1 behind it): what kit says ----------
    let o = bare(t, None, |t| t.kit(&["api"]));
    let k = t.kit(&["api"]);
    t.check("kit-rs api: as unix/kit's", o.rc == 0 && o.text() == k.text(), &[&o, &k]);
    for w in ["help", "-h", "--help", ""] {
        let a: Vec<&str> = [w].into_iter().filter(|x| !x.is_empty()).collect();
        let o = bare(t, None, |t| t.kit(&a));
        let k = t.kit(&a);
        let n = if w.is_empty() { "(no word)" } else { w };
        t.check(&format!("kit-rs {n}: unix/kit's usage, the same bytes"), o.rc == 0 && o.text() == k.text(), &[&o, &k]);
    }
    // (an installed kit: its folder's VERSION and .rev)
    let lib = t.dir().join("lib");
    t.w(&lib.join("VERSION"), t.read(&t.repo().join("VERSION")));
    t.w(&lib.join(".rev"), "deadbeefcafe0123\n");
    let o = bare(t, Some(&lib), |t| t.kit(&["version"]));
    let o2 = bare(t, Some(&lib), |t| t.kit(&["--version"]));
    // (then the running kit-rs's own commit, #422; not the commit installed: said)
    let k = env!("KIT_COMMIT");
    let k7 = &k[..k.len().min(7)];
    let note = if k.len() >= 7 && k != "unknown" && k7 != "deadbee" { "（kit-rs 不是裝的這一版：跑 kit self-update）" } else { "" };
    let want = format!("kit {} (deadbee) kit-rs {k7}{note}", t.read(&t.repo().join("VERSION")).lines().next().unwrap_or(""));
    t.check("kit-rs version, --version: VERSION in kit's folder, the commit's first 7, the running kit-rs's own", o.rc == 0 && o.text() == want && o2.text() == o.text(), &[&o, &o2]);
    let o = bare(t, None, |t| t.kit(&["nosuchcmd"]));
    let k = t.kit(&["nosuchcmd"]);
    t.check(
        "kit-rs nosuchcmd: 沒有這個指令, as unix/kit says it, exit 1",
        o.rc == 1 && o.text() == k.text() && o.text() == "kit: 沒有這個指令：nosuchcmd（打 kit help）",
        &[&o, &k],
    );
    let o = bare(t, None, |t| t.kit(&["office"]));
    let o2 = bare(t, None, |t| t.kit_out(&["office", "bogus", "--json"]));
    let (k, k2) = (t.kit(&["office"]), t.kit_out(&["office", "bogus", "--json"]));
    t.check(
        "kit-rs office, office bogus --json: its usage, as unix/kit's (JSON on stdout too)",
        o.rc == 1 && o.text() == k.text() && o2.rc == 1 && o2.text() == k2.text(),
        &[&o, &k, &o2, &k2],
    );
}
