//! A GPT sandbox may not call kit tab relaunch or kit tab use on its host.
use crate::ctx::Ctx;
use std::path::Path;
use std::process::Stdio;

pub fn run(t: &mut Ctx) {
    if !cfg!(target_os = "macos") {
        return t.skip("macOS sandbox_check is the existing native source; no Linux env substitute");
    }
    let conf = t.dir().join("sandboxed-tabs/config");
    let tab = conf.join("tabs/t1/tab.tsv");
    t.w(&tab, "agent\tfree\ntool\tcodex\n");
    t.w(conf.join("machine.yaml"), "name: hm\n");
    t.w(conf.join("office.conf"), "machine=hm\n");
    let profile = t.dir().join("sandboxed-tabs/deny-config.sb");
    t.w(&profile, format!("(version 1)\n(allow default)\n(deny file-write* (subpath \"{}\"))\n", conf.display()));
    let probe = t.cmd(Path::new("/usr/bin/sandbox-exec")).args(["-f", &profile.to_string_lossy(), "/usr/bin/true"]).output().unwrap();
    if !probe.status.success() && String::from_utf8_lossy(&probe.stderr).contains("sandbox_apply: Operation not permitted") {
        return t.skip("the test runner itself cannot start a nested macOS sandbox; run this section from a Mac terminal");
    }

    let run = |args: &[&str]| {
        let mut c = t.cmd(Path::new("/usr/bin/sandbox-exec"));
        c.args(["-f", &profile.to_string_lossy()]);
        c.arg(t.kit_exe()).args(args).env("AGENTKIT_CONFIG", &conf).env("KIT_TAB", "t1");
        c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).output().unwrap()
    };
    let relaunch = run(&["tab", "relaunch", "t1"]);
    let use_gpt = run(&["tab", "use", "t1", "codex"]);
    let text = |o: &std::process::Output| format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    let relaunch_text = text(&relaunch);
    let use_text = text(&use_gpt);
    t.check(
        "sandboxed kit tab relaunch and kit tab use stop before writing a marker and name the permitted caller",
        relaunch.status.code() == Some(1)
            && use_gpt.status.code() == Some(1)
            && relaunch_text.contains("現在是 GPT")
            && use_text.contains("現在是 GPT")
            && !conf.join("relaunch.tsv").exists()
            && !conf.join("ctx/gpt-swap/.want/t1").exists()
            && !conf.join("relaunch/.now-t1").exists(),
        &[&relaunch_text, &use_text],
    );
}
