//! kit api, the errors programs read, help; kit-rs alone (no unix/kit's environment: what kit.cmd hands kit-rs.exe) as
//! kit (tests/sh/api.sh; Linux and Mac only, as before)
use crate::ctx::{Ctx, Out};
#[path = "../kit_sh.rs"]
mod kit_sh;
use kit_sh::{kit_sh, kit_sh_out};

const LAUNCHER: [&str; 3] = ["KIT_RS_SH", "KIT_RS_LIB", "KIT_LIB"];
/// F run with kit-rs alone ("$KIT_RS" ARGS in the sh section: unix/kit's KIT_RS_SH, KIT_RS_LIB, KIT_LIB not there), KIT_RS_SH SH if given
fn bare(t: &mut Ctx, sh: Option<&std::path::Path>, f: impl Fn(&Ctx) -> Out) -> Out {
    let u = t.repo().join("unix");
    for k in LAUNCHER {
        t.unenv(k);
    }
    if let Some(s) = sh {
        t.env("KIT_RS_SH", s);
    }
    let o = f(&*t);
    t.env("KIT_RS_SH", u.join("kit"));
    t.env("KIT_RS_LIB", &u);
    t.env("KIT_LIB", &u);
    o
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        return t.skip("tests/sh only (Linux, Mac)");
    }
    // ---------- api: the output format programs read ----------
    let o = t.kit(&["api"]);
    t.check("api: one line, major.minor (1.69)", o.rc == 0 && o.text() == "1.69", &[&o]);
    // errors of the commands programs read: JSON on stdout, the words on stderr, exit not 0
    t.env("AGENTKIT_CONFIG", t.dir().join("noconf"));
    // (kit list --json: through unix/kit, as before: kit-rs gives these back to bash, tests/rs-todo.txt [list-json])
    let (o, all) = (kit_sh_out(t, &["list", "--json"]), kit_sh(t, &["list", "--json"]));
    let o2 = t.kit_out(&["agents", "--json"]);
    t.unenv("AGENTKIT_CONFIG");
    t.check(
        "list --json before kit init: error not_init on stdout, the words on stderr",
        o.rc != 0 && o.text() == "{\"error\": {\"code\": \"not_init\", \"message\": \"還沒設定：先打  kit init <網址或資料夾>\"}}" && all.has("還沒設定"),
        &[&o, &all],
    );
    let o3 = kit_sh_out(t, &["list", "--json", "--bad"]);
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
    // (a kit installed as unix/kit was: its folder's VERSION and .rev; the sh section compared with that unix/kit's bash too, gone)
    let lib = t.dir().join("lib");
    t.w(&lib.join("kit"), "#!/bin/sh\n");
    t.w(&lib.join("VERSION"), t.read(&t.repo().join("VERSION")));
    t.w(&lib.join(".rev"), "deadbeefcafe0123\n");
    let o = bare(t, Some(&lib.join("kit")), |t| t.kit(&["version"]));
    let o2 = bare(t, Some(&lib.join("kit")), |t| t.kit(&["--version"]));
    let want = format!("kit {} (deadbee)", t.read(&t.repo().join("VERSION")).lines().next().unwrap_or(""));
    t.check("kit-rs version, --version: as unix/kit's, the commit's first 7", o.rc == 0 && o.text() == want && o2.text() == o.text(), &[&o, &o2]);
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
