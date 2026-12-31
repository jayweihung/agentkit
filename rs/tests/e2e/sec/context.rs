//! How full an agent's context is (kit context, kit statusline), its plan's usage (kit usage), the handoff hook, kit's
//! statusLine in settings.json (tests/sh/context.sh, tests/ps/context.ps1). Each OS its own data, as the old two had: Linux and
//! Mac the sh steps, Windows the ps ones (kit.ps1's comparisons of the sh one not moved: kit.ps1 is gone).
use crate::ctx::{json, Ctx};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

/// TEXT with {zN} as N zeros (printf '%0Nd' 0) and each (KEY, VALUE) put in
fn x(s: &str, kv: &[(&str, &str)]) -> String {
    let mut o = String::new();
    let mut r = s;
    while let Some(i) = r.find("{z") {
        let n: String = r[i + 2..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if n.is_empty() || !r[i + 2 + n.len()..].starts_with('}') {
            o.push_str(&r[..i + 2]);
            r = &r[i + 2..];
            continue;
        }
        o.push_str(&r[..i]);
        o.push_str(&"0".repeat(n.parse().unwrap()));
        r = &r[i + 3 + n.len()..];
    }
    o.push_str(r);
    kv.iter().fold(o, |a, &(k, v)| a.replace(k, v))
}
fn ps(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
/// a path inside JSON text (Windows' \ doubled)
fn js(p: &Path) -> String {
    ps(p).replace('\\', "\\\\")
}
/// Claude's folder for a project: each character not a letter or digit a -
fn pname(p: &Path) -> String {
    ps(p).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}
fn app(p: &Path, s: &str) {
    use std::io::Write;
    let _ = std::fs::OpenOptions::new().append(true).create(true).open(p).and_then(|mut f| f.write_all(s.as_bytes()));
}
fn touch(p: &Path, t: SystemTime) {
    let _ = std::fs::File::open(p).and_then(|f| f.set_modified(t));
}
fn mkdir(p: &Path) {
    let _ = std::fs::create_dir_all(p);
}
fn rm(p: &Path) {
    let _ = std::fs::remove_file(p);
}
fn cp(a: &Path, b: &Path) {
    let _ = std::fs::copy(a, b);
}
fn nlines(p: &Path) -> usize {
    std::fs::read_to_string(p).map(|s| s.lines().count()).unwrap_or(0)
}
/// a script (#!/bin/sh) that runs
fn script(t: &Ctx, p: &Path, body: &str) {
    t.w(p, body);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
    }
}
/// kit context ARGS (2>&1)
fn cx(t: &Ctx, a: &[&str]) -> String {
    t.kit(&[&["context"][..], a].concat()).text().to_string()
}
/// "at": N as "at": 0 (sed 's/"at": [0-9]*/"at": 0/')
fn at0(s: &str) -> String {
    let mut o = String::new();
    let mut r = s;
    while let Some(i) = r.find("\"at\": ") {
        o.push_str(&r[..i + 6]);
        r = &r[i + 6..];
        let n = r.bytes().take_while(u8::is_ascii_digit).count();
        if n > 0 {
            o.push('0');
            r = &r[n..];
        }
    }
    o + r
}
/// the number after PRE in S
fn num_after(s: &str, pre: &str) -> Option<i64> {
    let r = &s[s.find(pre)? + pre.len()..];
    r[..r.bytes().take_while(u8::is_ascii_digit).count()].parse().ok()
}
/// the tool_results items of a --detail answer ("" when none)
fn tool_results(s: &str) -> String {
    let Some(i) = s.find("\"id\": \"tool_results\", \"name\": \"") else { return String::new() };
    let r = &s[i..];
    let Some(j) = r.find(", \"est\": true, \"items\": [") else { return String::new() };
    let r = &r[j + 25..];
    r[..r.find(']').unwrap_or(r.len())].to_string()
}
/// the "used" categories' tokens added up (between "categories": [ and ], "groups"; LAST: the last categories, as sed's .*)
fn used_sum(s: &str, last: bool) -> i64 {
    let i = if last { s.rfind("\"categories\": [") } else { s.find("\"categories\": [") };
    let (Some(i), Some(j)) = (i, s.find("], \"groups\"")) else { return -1 };
    if j < i {
        return -1;
    }
    let mut c = &s[i..j];
    let mut n = 0;
    while let Some(k) = c.find("\"tokens\": ") {
        c = &c[k + 10..];
        let d = c.bytes().take_while(u8::is_ascii_digit).count();
        if d > 0 && c[d..].starts_with(", \"kind\": \"used\"") {
            n += c[..d].parse::<i64>().unwrap_or(0);
        }
    }
    n
}
fn valid_json(s: &str) -> bool {
    kit_rs::json::Doc::parse(s.as_bytes()).is_ok()
}
/// jget FILE PATH: there at all
fn jhas(p: &Path, path: &str) -> bool {
    std::fs::read(p).ok().and_then(|d| kit_rs::json::Doc::parse(&d).ok()).and_then(|d| d.get(path.as_bytes(), b"")).is_some()
}
fn jget(p: &Path, path: &str) -> String {
    json(&std::fs::read_to_string(p).unwrap_or_default(), path)
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        win(t)
    } else {
        unix(t)
    }
}

// ---------- Linux, Mac: tests/sh/context.sh ----------
fn unix(t: &mut Ctx) {
    t.set_home("home7");
    let (d, h7) = (t.dir(), t.home());
    let me = std::process::id().to_string(); // (the old section's $$: a process that is there, not a Claude)
    let krs = ps(&t.kit_rs());
    let p7 = d.join("ctxproj");
    let p7s = ps(&p7);
    let cxs = h7.join(".codex/sessions/2026/11/12");
    let pd7 = h7.join(".claude/projects").join(pname(&p7));
    for f in [&p7, &cxs, &h7.join(".omp/agent/sessions/x"), &pd7] {
        mkdir(f);
    }
    let ro = cxs.join("rollout-2026-11-12T01-00-00-abc.jsonl");
    let mut s = x(r#"{"timestamp":"t","type":"session_meta","payload":{"id":"abc","cwd":"{P7}","originator":"codex-tui"}}
{"type":"turn_context","payload":{"cwd":"{P7}","model":"gpt-6-luna"}}
"#, &[("{P7}", p7s.as_str())]);
    for u in ["13878", "48813"] {
        s += &x(r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":1,"total_tokens":412129},"last_token_usage":{"input_tokens":48732,"cached_input_tokens":48512,"output_tokens":81,"total_tokens":{U}},"model_context_window":258400}}}
"#, &[("{U}", u)]);
    }
    t.w(&ro, &s);
    t.w(&cxs.join("rollout-2026-11-12T02-00-00-zzz.jsonl"), "{\"type\":\"session_meta\",\"payload\":{\"id\":\"zzz\",\"cwd\":\"/elsewhere\"}}\n");
    let out = cx(t, &["--pid", "1", "--tool", "codex", "--dir", &p7s]);
    t.check("context (codex): the folder's newest rollout, its last turn; % the way Codex counts it (85% left)", out == r#"{"tool": "codex", "used": 48813, "window": 258400, "pct": 15, "source": "rollout", "model": "gpt-6-luna"}"#, &[&out]);
    // a Codex run with --no-daemon keeps its rollout open: that one, though the folder has a newer one
    let ro2 = cxs.join("rollout-2026-11-12T00-30-00-old.jsonl");
    t.w(&ro2, x(r#"{"type":"session_meta","payload":{"id":"old","cwd":"{P7}"}}
{"type":"turn_context","payload":{"cwd":"{P7}","model":"gpt-6-old"}}
{"type":"event_msg","payload":{"type":"token_count","info":{"last_token_usage":{"total_tokens":120000},"model_context_window":258400}}}
"#, &[("{P7}", p7s.as_str())]));
    touch(&ro2, SystemTime::UNIX_EPOCH + Duration::from_secs(1794443400));
    let mut hp = Command::new("sh").arg("-c").arg(r#"exec 7<"$1"; exec sleep 600"#).arg("sh").arg(&ro2).stdin(Stdio::null()).spawn().expect("sh");
    std::thread::sleep(Duration::from_millis(300));
    let out = cx(t, &["--pid", &hp.id().to_string(), "--tool", "codex", "--dir", &p7s]);
    t.check("context (codex): the rollout that Codex process has open, not the folder's newest", out.contains("\"used\": 120000, \"window\": 258400") && out.contains("gpt-6-old"), &[&out]);
    let _ = hp.kill();
    let _ = hp.wait();
    let out = cx(t, &["--pid", "1", "--tool", "codex", "--dir", &p7s]);
    t.check("context (codex): nothing open -> the folder's newest again", out.contains("\"used\": 48813"), &[&out]);
    // omp with no terminal to go by (Windows under Herdr): the session the process started, not the folder's newest
    let p7o = d.join("ctxomp");
    let oy = h7.join(".omp/agent/sessions/y");
    mkdir(&p7o);
    mkdir(&oy);
    let mut hp = Command::new("sleep").arg("60").stdin(Stdio::null()).spawn().expect("sleep");
    let now = Command::new("date").args(["-u", "+%Y-%m-%dT%H-%M-%S"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let (oa, ob) = (oy.join(format!("{now}-000Z_sa.jsonl")), oy.join("2026-11-01T01-00-00-000Z_sb.jsonl"));
    for (f, n) in [(&oa, "5000"), (&ob, "7000")] {
        t.w(f, x(r#"{"type":"session","version":3,"id":"s","cwd":"{P}"}
{"type":"model_change","model":"anthropic/claude-opus-5-5"}
{"type":"message","message":{"role":"assistant","provider":"anthropic","model":"claude-opus-5-5","usage":{"input":4},"contextSnapshot":{"promptTokens":{N},"compactionEpoch":0},"stopReason":"stop"}}
"#, &[("{P}", ps(&p7o).as_str()), ("{N}", n)]));
    }
    std::thread::sleep(Duration::from_secs(1));
    touch(&ob, SystemTime::now());
    let out = cx(t, &["--pid", &hp.id().to_string(), "--tool", "omp", "--dir", &ps(&p7o)]);
    t.check("context (omp, no terminal): the session that process started, not the folder's newest", out.contains("\"used\": 5000,"), &[&out]);
    let _ = hp.kill();
    let _ = hp.wait();
    let out = cx(t, &["--pid", "1", "--tool", "omp", "--dir", &ps(&p7o)]);
    t.check("context (omp, no terminal): a process that started none of them -> the folder's newest", out.contains("\"used\": 7000,"), &[&out]);
    let os = h7.join(".omp/agent/sessions/x/2026-11-12T01-00-00-000Z_s1.jsonl");
    t.w(&os, x(r#"{"type":"title","title":"secret words"}
{"type":"session","version":3,"id":"s1","cwd":"{P7}"}
{"type":"model_change","model":"anthropic/claude-opus-5-5"}
{"type":"message","message":{"role":"assistant","provider":"anthropic","model":"claude-opus-5-5","usage":{"input":4,"output":12,"cacheRead":149319,"cacheWrite":222},"contextSnapshot":{"promptTokens":149545,"compactionEpoch":0},"stopReason":"stop"}}
{"type":"message","message":{"role":"toolResult","content":[{"type":"text","text":"0123456789abcdef\"23"},{"type":"image","data":"{z600}","mimeType":"image/png"}],"details":{"text":"{z900}"}}}
{"type":"message","message":{"role":"assistant","usage":{"input":9,"cacheRead":900000},"stopReason":"aborted"}}
"#, &[("{P7}", p7s.as_str())]));
    let out = cx(t, &["--pid", "1", "--tool", "omp", "--dir", &p7s]);
    t.check("context (omp): its last finished reply (not an aborted one), plus what came after it like omp's footer (text / 4, an image 1600)", out == format!(r#"{{"tool": "omp", "used": {}, "window": 1000000, "pct": 15, "source": "session", "model": "anthropic/claude-opus-5-5"}}"#, 149545 + 20 / 4 + 1600), &[&out]);
    app(&os, "{\"type\":\"compaction\",\"summary\":\"x\",\"tokensBefore\":150000,\"tokensAfter\":20000}\n");
    let out = cx(t, &["--pid", "1", "--tool", "omp", "--dir", &p7s]);
    t.check("context (omp): compacted since -> the size after it", out.contains("\"used\": 20000, \"window\": 1000000, \"pct\": 2"), &[&out]);
    let ct = pd7.join("t1.jsonl");
    t.w(&ct, r#"{"type":"user","message":{"content":"hello"}}
{"type":"assistant","message":{"model":"claude-opus-5-5","usage":{"input_tokens":2,"cache_creation_input_tokens":1146,"cache_read_input_tokens":241932,"output_tokens":484}}}
{"type":"assistant","message":{"model":"<synthetic>","usage":{"input_tokens":0,"output_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0}}}
"#);
    t.w(&h7.join(".claude/settings.json"), "{\n  \"modelSettings\": {\n    \"claude-opus-5-5\": {\n      \"autoCompactWindow\": 400000\n    }\n  }\n}\n");
    let out = cx(t, &["--pid", "1", "--tool", "claude-code", "--dir", &p7s]);
    t.check("context (claude, no status line): the transcript (not a <synthetic> reply), the window from autoCompactWindow", out == r#"{"tool": "claude", "used": 243080, "window": 400000, "pct": 61, "source": "transcript", "model": "claude-opus-5-5"}"#, &[&out]);
    app(&ct, "{\"type\":\"system\",\"subtype\":\"compact_boundary\",\"compactMetadata\":{\"trigger\":\"auto\",\"preTokens\":390000,\"postTokens\":19421}}\n");
    let out = cx(t, &["--pid", "1", "--tool", "claude", "--dir", &p7s]);
    t.check("context (claude): compacted since -> the size after it", out.contains("\"used\": 19421, \"window\": 400000, \"pct\": 5"), &[&out]);
    // another Claude in the same folder wrote last: each reads its own transcript (~/.claude/sessions/<pid>.json), only
    // one kit can't place falls back to the newest
    let sess = h7.join(".claude/sessions");
    t.w(&sess.join("4242.json"), format!("{{\"pid\":4242,\"sessionId\":\"t1\",\"cwd\":\"{p7s}\"}}\n"));
    let ot = pd7.join("other.jsonl");
    std::thread::sleep(Duration::from_secs(1));
    t.w(&ot, "{\"type\":\"assistant\",\"message\":{\"model\":\"claude-haiku-5-5\",\"usage\":{\"input_tokens\":2,\"cache_read_input_tokens\":48555}}}\n");
    let out = cx(t, &["--pid", "4242", "--tool", "claude", "--dir", &p7s]);
    t.check("context (claude, no status line): its own session's transcript, not another Claude's newer one in the folder", out.contains("\"used\": 19421, \"window\": 400000, \"pct\": 5"), &[&out]);
    let out = cx(t, &["--pid", "1", "--tool", "claude", "--dir", &p7s]);
    t.check("context (claude): a process kit can't place: the newest of the folder, as before", out.contains("\"model\": \"claude-haiku-5-5\""), &[&out]);
    rm(&ot);
    rm(&sess.join("4242.json"));
    // kit statusline under a "claude" process keeps the numbers for that process; kit context prefers them
    let kctx = h7.join(".config/agentkit/ctx");
    t.w(&d.join("sl.json"), r#"{"session_id":"abc","model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"context_window":{"total_input_tokens":5,"context_window_size":400000,"current_usage":{"input_tokens":2,"output_tokens":9,"cache_creation_input_tokens":1146,"cache_read_input_tokens":138452},"used_percentage":34.9}}"#);
    let ds = ps(&d);
    let fb7 = d.join("fb7/claude");
    script(t, &fb7, &x("#!/bin/sh\necho $$ > \"{T}/cpid\"\nsh -c '\"{K}\" statusline; :' < \"{T}/sl.json\"\n", &[("{T}", ds.as_str()), ("{K}", krs.as_str())]));
    let o = t.run(&ps(&fb7), &[]);
    let out = o.text().to_string();
    let cpid = t.read(&d.join("cpid")).trim().to_string();
    t.check("statusline: a short line for Claude", out == "Opus 5.5 · context 35%（139k / 400k）", &[&out]);
    t.check("statusline: the numbers kept for that Claude process", kctx.join(format!("claude-{cpid}.json")).is_file(), &[&cpid]);
    let out = cx(t, &["--pid", &cpid, "--tool", "claude", "--dir", &p7s]);
    t.check("context (claude): what the status line kept wins", out == r#"{"tool": "claude", "used": 139600, "window": 400000, "pct": 35, "source": "statusline", "model": "claude-opus-5-5"}"#, &[&out]);
    // the window: what settings.json tells Claude Code (autoCompactWindow), as Claude's own /context shows, not the status line's
    let sid = "0a1b2c3d-1111-2222-3333-444455556666";
    let ts7 = pd7.join(format!("{sid}.jsonl"));
    let ts7s = ps(&ts7);
    let kvm: [(&str, &str); 5] = [("{ME}", me.as_str()), ("{SID}", sid), ("{TS7}", ts7s.as_str()), ("{P7}", p7s.as_str()), ("{T}", ds.as_str())];
    let ctx_me = kctx.join(format!("claude-{me}.json"));
    let ctx7 = x("{\"pid\": {ME}, \"session\": \"{SID}\", \"used\": 130000, \"window\": 1000000, \"pct\": 13, \"model\": \"claude-opus-5-5\", \"transcript\": \"{TS7}\", \"cwd\": \"{P7}\"}\n", &kvm);
    t.w(&ctx_me, &ctx7);
    let w130 = r#"{"tool": "claude", "used": 130000, "window": 400000, "pct": 33, "source": "statusline", "model": "claude-opus-5-5"}"#;
    let out = cx(t, &["--pid", &me, "--tool", "claude", "--dir", &p7s]);
    t.check("context (claude): the window set in settings.json (autoCompactWindow) wins over the status line's", out == w130, &[&out]);
    // a front end attached to a background job (claude --bg): its sessions file has parkedJobId and its own numbers stop;
    // the job's worker (same jobId, running) has the conversation
    t.w(&sess.join("4243.json"), "{\"pid\":4243,\"sessionId\":\"front\",\"parkedJobId\":\"c0cb6e97\"}\n");
    t.w(&kctx.join("claude-4243.json"), "{\"pid\": 4243, \"used\": 0, \"window\": 1000000, \"pct\": 0, \"model\": \"claude-opus-5-5\"}\n");
    let sess_me = sess.join(format!("{me}.json"));
    t.w(&sess_me, x("{\"pid\":{ME},\"sessionId\":\"{SID}\",\"jobId\":\"c0cb6e97\",\"kind\":\"bg\"}\n", &kvm));
    let out = cx(t, &["--pid", "4243", "--tool", "claude", "--dir", &p7s]);
    t.check("context (claude): a front end parked on a background job -> that job's worker's numbers", out == w130, &[&out]);
    rm(&sess_me);
    let out = cx(t, &["--pid", "4243", "--tool", "claude", "--dir", &p7s]);
    t.check("context (claude): its job's worker gone -> its own numbers, as before", out.contains("\"used\": 0,"), &[&out]);
    rm(&sess.join("4243.json"));
    rm(&kctx.join("claude-4243.json"));
    // compacted since the status line's numbers (they change only with Claude's next reply): what is left after it
    let cut = d.join("cut.jsonl");
    t.w(&cut, "{\"type\":\"assistant\",\"message\":{\"model\":\"claude-opus-5-5\",\"usage\":{\"input_tokens\":1,\"cache_read_input_tokens\":360000}}}\n{\"type\":\"system\",\"subtype\":\"compact_boundary\",\"compactMetadata\":{\"preTokens\":366588,\"postTokens\":63134}}\n");
    t.w(&kctx.join("claude-4242.json"), format!("{{\"pid\": 4242, \"used\": 364000, \"window\": 400000, \"pct\": 91, \"model\": \"claude-opus-5-5\", \"transcript\": \"{}\"}}\n", ps(&cut)));
    let out = cx(t, &["--pid", "4242", "--tool", "claude", "--dir", &p7s]);
    t.check("context (claude): compacted after the status line's numbers -> what is left after it", out == r#"{"tool": "claude", "used": 63134, "window": 400000, "pct": 16, "source": "compacted", "model": "claude-opus-5-5"}"#, &[&out]);
    app(&cut, "{\"type\":\"assistant\",\"message\":{\"model\":\"claude-opus-5-5\",\"usage\":{\"input_tokens\":1,\"cache_read_input_tokens\":60000}}}\n");
    let out = cx(t, &["--pid", "4242", "--tool", "claude", "--dir", &p7s]);
    t.check("context (claude): a reply after the compaction -> the status line's numbers again", out == r#"{"tool": "claude", "used": 364000, "window": 400000, "pct": 91, "source": "statusline", "model": "claude-opus-5-5"}"#, &[&out]);
    rm(&kctx.join("claude-4242.json"));
    t.w(&d.join("sl2.json"), x(r#"{"session_id":"{SID}","transcript_path":"{TS7}","cwd":"/x","workspace":{"current_dir":"/x/sub","project_dir":"{P7}"},"model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"context_window":{"context_window_size":1000000,"current_usage":{"input_tokens":2,"cache_creation_input_tokens":1146,"cache_read_input_tokens":138452},"used_percentage":14}}"#, &kvm));
    let fb9 = d.join("fb9/claude");
    script(t, &fb9, &x("#!/bin/sh\necho $$ > \"{T}/cpid9\"\nsh -c '\"{K}\" statusline; :' < \"{T}/sl2.json\"\n", &[("{T}", ds.as_str()), ("{K}", krs.as_str())]));
    let out = t.run(&ps(&fb9), &[]).text().to_string();
    let cp9 = t.read(&d.join("cpid9")).trim().to_string();
    let c9 = t.read(&kctx.join(format!("claude-{cp9}.json")));
    t.check(
        "statusline: the session, its transcript and folder kept too; the line uses the window from settings.json",
        out == "Opus 5.5 · context 35%（139k / 400k）" && c9.contains(&format!("\"session\": \"{sid}\"")) && c9.contains(&format!("\"transcript\": \"{ts7s}\", \"cwd\": \"{p7s}\"}}")),
        &[&out, &c9],
    );
    // kit context --detail (Claude): a fake claude answers Claude Code's control requests
    let fc = d.join("fakeclaude");
    script(t, &fc.join("claude"), &x(r#"#!/bin/sh
printf '%s\n' "$*" >> "{T}/claude-args"; pwd -P >> "{T}/claude-cwd"
[ -z "${FAKE_SLEEP:-}" ] || sleep "$FAKE_SLEEP"
while IFS= read -r l; do
    case $l in
        *'"request_id":"i1"'*) printf '%s\n' '{"type":"control_response","response":{"subtype":"success","request_id":"i1","response":{"account":{"email":"secret@example.com"}}}}';;
        *'"request_id":"c1"'*) cat "{T}/c1.json";;
    esac
done
"#, &[("{T}", ds.as_str())]));
    t.w(&d.join("c1.json"), x(r#"{"type":"control_response","response":{"subtype":"success","request_id":"c1","response":{"categories":[{"id":"system_prompt","name":"System prompt","tokens":4000,"color":"promptBorder","kind":"used"},{"id":"system_tools","name":"System tools","tokens":6000,"color":"inactive","kind":"used"},{"id":"system_tools_deferred","name":"System tools (deferred)","tokens":13000,"color":"inactive","isDeferred":true,"kind":"deferred"},{"id":"mcp_tools","name":"MCP tools","tokens":3000,"color":"cyan","kind":"used"},{"id":"memory_files","name":"Memory files","tokens":1200,"color":"claude","kind":"used"},{"id":"skills","name":"Skills","tokens":800,"color":"warning","kind":"used"},{"id":"messages","name":"Messages","tokens":100000,"color":"purple","kind":"used"},{"id":"autocompact_buffer","name":"Autocompact buffer","tokens":33000,"color":"inactive","kind":"buffer"},{"id":"free_space","name":"Free space","tokens":252000,"color":"promptBorder","kind":"free"}],"totalTokens":115000,"maxTokens":400000,"rawMaxTokens":400000,"autocompactSource":"settings","percentage":29,"gridRows":[[{"color":"x","isFilled":true}]],"model":"claude-opus-5-5","memoryFiles":[{"path":"{H7}/.claude/CLAUDE.md","type":"User","tokens":200},{"path":"{P7}/CLAUDE.md","type":"Project","tokens":1000}],"mcpTools":[{"name":"mcp__gerrit__a","serverName":"gerrit","tokens":1000,"isLoaded":true},{"name":"mcp__gerrit__b","serverName":"gerrit","tokens":1500,"isLoaded":false},{"name":"mcp__kitping__ping","serverName":"kitping","tokens":500,"isLoaded":true}],"mcpInstructions":[],"agents":[{"agentType":"gerrit","source":"userSettings","tokens":120}],"slashCommands":{"totalCommands":5,"includedCommands":5,"tokens":300},"skills":{"totalSkills":2,"includedSkills":2,"tokens":800,"skillFrontmatter":[{"name":"tiny","source":"projectSettings","path":"{P7}/.claude/skills/tiny/SKILL.md","tokens":300},{"name":"gerrit-review","source":"userSettings","path":"{H7}/.claude/skills/gerrit-review/SKILL.md","tokens":500}]},"autoCompactThreshold":367000,"isAutoCompactEnabled":true,"messageBreakdown":{"toolCallTokens":1,"toolResultTokens":2,"toolCallsByType":[{"name":"Bash","callTokens":1,"resultTokens":2}],"attachmentsByType":[]},"apiUsage":{"input_tokens":2,"output_tokens":3,"cache_creation_input_tokens":4,"cache_read_input_tokens":5}}}}
"#, &[("{H7}", ps(&h7).as_str()), ("{P7}", p7s.as_str())]));
    // its transcript: what came before the compaction does not count; an image is about 1600, not its bytes
    t.w(&ts7, x(r#"{"parentUuid":null,"isSidechain":false,"type":"assistant","message":{"model":"claude-opus-5-5","content":[{"type":"tool_use","id":"toolu_old","name":"Bash","input":{"command":"{z800}"}}],"stop_reason":"tool_use","usage":{"input_tokens":5}},"uuid":"u1"}
{"parentUuid":"u1","isSidechain":false,"type":"system","subtype":"compact_boundary","compactMetadata":{"trigger":"manual","preTokens":300000,"postTokens":9000},"uuid":"u2"}
{"parentUuid":"u2","isSidechain":false,"type":"user","message":{"role":"user","content":"{z400}"},"isCompactSummary":true,"uuid":"u3"}
{"parentUuid":"u3","isSidechain":false,"type":"user","message":{"role":"user","content":"look at this"},"uuid":"u4","timestamp":"t"}
{"parentUuid":"u4","isSidechain":false,"type":"attachment","attachment":{"type":"skill_listing","content":"{z400}"},"rendered":[{"content":"{z400}"}],"renderedRole":"system","uuid":"u5"}
{"parentUuid":"u5","isSidechain":false,"type":"attachment","attachment":{"type":"file","filename":"x"},"rendered":[{"content":"{z200}"}],"renderedRole":"user","uuid":"u6"}
{"parentUuid":"u6","isSidechain":false,"type":"assistant","message":{"model":"claude-opus-5-5","content":[{"type":"thinking","thinking":"{z900}","signature":"sig"},{"type":"text","text":"reading it"},{"type":"tool_use","id":"toolu_r1","name":"Read","input":{"file_path":"/x/a.png"}}],"stop_reason":"tool_use","usage":{"input_tokens":5}},"uuid":"u7"}
{"parentUuid":"u7","isSidechain":false,"type":"user","message":{"role":"user","content":[{"tool_use_id":"toolu_r1","type":"tool_result","content":[{"type":"image","source":{"type":"base64","media_type":"image/png","data":"{z9000}"}}]}]},"uuid":"u8","toolUseResult":{"file":"{z9000}"}}
"#, &[]));
    let (cargs, ccwd) = (d.join("claude-args"), d.join("claude-cwd"));
    rm(&cargs);
    rm(&ccwd);
    let det = ["--pid", me.as_str(), "--tool", "claude", "--dir", p7s.as_str(), "--detail"];
    let fresh = [&det[..], &["--fresh"][..]].concat();
    t.path_first(&[&fc]);
    let out = cx(t, &det);
    let ca = t.read(&cargs);
    let cw = t.read(&ccwd);
    t.check(
        "context --detail (claude): Claude Code asked with every hook off, nothing kept, its session, in its folder",
        ca.contains(&format!("--resume {sid} --no-session-persistence --settings {{\"disableAllHooks\":true}}")) && cw.trim_end_matches('\n') == p7s && !out.contains("secret@"),
        &[&ca, &cw, &out],
    );
    t.check(
        "context --detail (claude): its numbers, the live total wins (the rest is its own row), the window from settings.json",
        out.contains(r#"{"tool": "claude", "used": 130000, "window": 400000, "pct": 33, "source": "get_context_usage", "model": "claude-opus-5-5", "at": "#)
            && out.contains(&format!(r#""exact": true, "session": "{sid}", "compact_at": 367000, "commands": {{"compact": "/compact", "with_text": true, "clear": "/clear"}}"#))
            && out.contains("\"error\": null"),
        &[&out],
    );
    t.check(
        "context --detail (claude): the categories in Chinese, deferred kept apart, free space what is left",
        out.contains(r#""categories": [{"id": "system_prompt", "name": "系統提示", "tokens": 4000, "kind": "used", "est": false}, {"id": "system_tools", "name": "系統工具", "tokens": 6000, "kind": "used", "est": false}, {"id": "system_tools_deferred", "name": "系統工具（延後載入）", "tokens": 13000, "kind": "deferred", "est": false}, {"id": "mcp_tools", "name": "MCP 工具", "tokens": 3000, "kind": "used", "est": false}, {"id": "memory_files", "name": "記憶檔", "tokens": 1200, "kind": "used", "est": false}, {"id": "skills", "name": "Skills", "tokens": 800, "kind": "used", "est": false}, {"id": "messages", "name": "對話訊息", "tokens": 100000, "kind": "used", "est": false}, {"id": "other", "name": "其他／自上次更新以來", "tokens": 15000, "kind": "used", "est": false}, {"id": "autocompact_buffer", "name": "自動壓縮保留區", "tokens": 33000, "kind": "buffer", "est": false}, {"id": "free_space", "name": "可用空間", "tokens": 237000, "kind": "free", "est": false}]"#),
        &[&out],
    );
    t.check(
        "context --detail (claude): memory files, skills, MCP by server (its tools inside), agents, commands; most first",
        out.contains(&x(r#"{"id": "memory", "name": "記憶檔", "tokens": 1200, "est": false, "items": [{"name": "{P7}/CLAUDE.md", "tokens": 1000, "note": "Project", "path": "{P7}/CLAUDE.md"}, {"name": "~/.claude/CLAUDE.md", "tokens": 200, "note": "User", "path": "{H7}/.claude/CLAUDE.md"}]}"#, &[("{P7}", p7s.as_str()), ("{H7}", ps(&h7).as_str())]))
            && out.contains(r#"{"id": "skills", "name": "Skills", "tokens": 800, "est": false, "items": [{"name": "gerrit-review", "tokens": 500,"#)
            && out.contains(r#"{"id": "mcp", "name": "MCP（依伺服器）", "tokens": 3000, "est": false, "items": [{"name": "gerrit", "tokens": 2500, "note": "2 個工具", "path": "", "items": [{"name": "mcp__gerrit__b", "tokens": 1500, "note": "延後載入", "path": ""}, {"name": "mcp__gerrit__a", "tokens": 1000, "note": "已載入", "path": ""}]}, {"name": "kitping", "tokens": 500,"#)
            && out.contains(r#"{"id": "agents", "name": "自訂 agents", "tokens": 120,"#)
            && out.contains(r#"{"name": "5 個指令", "tokens": 300,"#),
        &[&out],
    );
    let tr = tool_results(&out);
    let msg_total = num_after(&out, "\"id\": \"msgs\", \"name\": \"對話內容（依種類）\", \"tokens\": ");
    t.check(
        "context --detail (claude): what was said, estimated after the last compaction and scaled to Claude's own number (thinking and listings not counted)",
        msg_total.is_some_and(|m| (m - 100000).abs() <= 5) && tr.contains("\"name\": \"Read\"") && !tr.contains("Bash") && out.contains("\"name\": \"壓縮後的摘要\"") && out.contains("{\"id\": \"attachments\", \"name\": \"附加內容（依種類）\", \"tokens\": ") && !out.contains("skill_listing"),
        &[&out],
    );
    // the image: about 1600 (not its 9000 bytes); the Read result is about 1600 + its bytes / 4, scaled like the rest
    let n1 = nlines(&cargs);
    let out2 = cx(t, &det);
    t.check("context --detail: kept a minute (Claude not asked again)", nlines(&cargs) == n1 && out2 == out, &[&out2, &out]);
    cx(t, &fresh);
    t.check("context --detail --fresh: asked again", nlines(&cargs) > n1, &[&n1]);
    // a gateway that sends the keys in another order ("id" before "type"): the tools still found by name
    let keep = d.join("ts7.keep");
    cp(&ts7, &keep);
    app(&ts7, &x(r#"{"parentUuid":"u6","isSidechain":false,"type":"assistant","message":{"content":[{"signature":"sig","thinking":"x","type":"thinking"},{"text":"reading it","type":"text"},{"id":"toolu_s1","input":{"file_path":"/x/b.txt","name":"inner","type":"x"},"name":"Read","type":"tool_use"}],"id":"m1","model":"claude-opus-5-5","role":"assistant","stop_reason":"tool_use","type":"message","usage":{"input_tokens":5}},"uuid":"u9"}
{"parentUuid":"u9","isSidechain":false,"type":"user","message":{"role":"user","content":[{"content":"a \"quoted\" {brace} \\ {z900}","is_error":false,"tool_use_id":"toolu_s1","type":"tool_result"}]},"uuid":"u10"}
"#, &[]));
    let out = cx(t, &fresh);
    let tr = tool_results(&out);
    t.check(
        "context --detail (claude): keys in another order (a gateway): the tool is still named, not \"?\"",
        tr.contains("\"name\": \"Read\", \"tokens\": ") && tr.contains("\"note\": \"2 次\"") && !tr.contains("\"name\": \"?\"") && !tr.contains("inner"),
        &[&tr, &out],
    );
    let _ = std::fs::rename(&keep, &ts7);
    // a long log: read from its last compaction, not its whole tail (a quote of that line, escaped, doesn't count); the
    // same answer as reading all of it; Claude Code asked while the log is read
    cp(&ts7, &keep);
    let mut s: String = (0..200).map(|i| x(&format!("{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"tool_use\",\"id\":\"o{i}\",\"name\":\"Bash\",\"input\":{{\"command\":\"{{z1000}}\"}}}}]}},\"uuid\":\"o\"}}\n"), &[])).collect();
    s += &t.read(&keep);
    s += "{\"parentUuid\":\"u8\",\"isSidechain\":false,\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"it wrote \\\"subtype\\\":\\\"compact_boundary\\\" once\"},\"uuid\":\"u11\"}\n";
    t.w(&ts7, &s);
    t.env("KIT_CTX_DETAIL_TAIL", "100000");
    let la = at0(&cx(t, &fresh));
    t.env("KIT_CTX_DETAIL_TAIL", "99999999");
    let lb = at0(&cx(t, &fresh));
    t.check(
        "context --detail (claude): a long log read from its last compaction: the same as reading all of it, nothing before it",
        !la.is_empty() && la == lb && la.contains("\"exact\": true") && !la.contains("\"name\": \"Bash\"") && la.contains("\"name\": \"壓縮後的摘要\""),
        &[&la, &lb],
    );
    t.env("KIT_CTX_DETAIL_TAIL", "100000");
    t.env("FAKE_SLEEP", "2");
    let lc = at0(&cx(t, &fresh));
    t.unenv("KIT_CTX_DETAIL_TAIL");
    t.check("context --detail (claude): a slow Claude Code (2 s) still answers, the same", lc == la, &[&lc, &la]); // (no time limit: a busy machine is slow)
    let _ = std::fs::rename(&keep, &ts7);
    // (no time limit here: a busy machine is slow; the fake answers after 20 s, so the error itself shows it was stopped)
    t.env("FAKE_SLEEP", "20");
    t.env("KIT_CTX_PROBE_TIMEOUT", "2");
    let out = cx(t, &fresh);
    t.unenv("FAKE_SLEEP");
    t.unenv("KIT_CTX_PROBE_TIMEOUT");
    t.check(
        "context --detail: Claude Code that does not answer is stopped (timeout), the answer says so, still JSON, estimated",
        out.contains("\"error\": \"Claude Code 沒有回答") && out.contains("\"exact\": false") && out.contains("\"used\": 130000, \"window\": 400000") && out.contains("\"id\": \"msgs\""),
        &[&out],
    );
    t.w(&ctx_me, x("{\"pid\": {ME}, \"session\": \"x;rm -rf y\", \"used\": 1, \"window\": 2, \"pct\": 50, \"model\": \"m\"}\n", &kvm));
    let n1 = nlines(&cargs);
    let out = cx(t, &fresh);
    t.check("context --detail: a session id with other characters is not used (Claude not run)", nlines(&cargs) == n1 && out.contains("\"error\": \"找不到這個 Claude 的 session\""), &[&out]);
    rm(&ctx_me);
    // no status line: ~/.claude/sessions/<pid>.json (older Claude Code), then the daemon roster (only pid / replPid / sessionId / cwd)
    let roster = h7.join(".claude/daemon/roster.json");
    t.w(&roster, x("{\"workers\":{\"w1\":{\"pid\":1,\"replPid\":{ME},\"sessionId\":\"{SID}\",\"cwd\":\"{P7}\",\"token\":\"sk-secret-1\"}}}\n", &kvm));
    let out = cx(t, &fresh);
    t.check("context --detail: the session from the daemon roster (its replPid); its token never shown", out.contains(&format!("\"session\": \"{sid}\"")) && out.contains("\"exact\": true") && !out.contains("sk-secret"), &[&out]);
    rm(&roster);
    t.w(&sess_me, x("{\"pid\":{ME},\"sessionId\":\"{SID}\",\"cwd\":\"{P7}\",\"startedAt\":1}\n", &kvm));
    let out = cx(t, &fresh);
    t.check("context --detail: the session from ~/.claude/sessions/<pid>.json", out.contains(&format!("\"session\": \"{sid}\"")) && out.contains("\"exact\": true"), &[&out]);
    rm(&sess_me);
    t.path_reset();
    // Codex: its rollout, split by what it holds, scaled to its own total
    let p9 = d.join("cxproj");
    mkdir(&p9.join(".git"));
    mkdir(&p9.join("sub"));
    let p9s = ps(&p9);
    let sub9 = format!("{p9s}/sub");
    let ro9 = cxs.join("rollout-2026-11-12T03-00-00-c9.jsonl");
    t.w(&p9.join("AGENTS.md"), "team rules for the repo\n");
    t.w(&p9.join("sub/AGENTS.md"), "only here\n");
    t.w(&h7.join(".codex/AGENTS.md"), "mine\n");
    t.w(&h7.join(".codex/config.toml"), "[mcp_servers.kitping]\ncommand = \"x\"\n[mcp_servers.kitping.env]\nA = \"1\"\n[mcp_servers.\"unused\"]\ncommand = \"y\"\n");
    t.w(&ro9, x(r##"{"timestamp":"t","type":"session_meta","payload":{"id":"c9","cwd":"{P9}/sub","base_instructions":{"text":"You are Codex, {z400}"}}}
{"timestamp":"t","type":"response_item","payload":{"type":"additional_tools","tools":[{"type":"namespace","name":"functions","description":"core","tools":[{"type":"custom","name":"exec","description":"{z800}"},{"type":"function","name":"wait","description":"w"}]},{"type":"namespace","name":"mcp__kitping","description":"ping","tools":[{"type":"function","name":"ping","description":"{z200}"}]}]}}
{"timestamp":"t","type":"response_item","payload":{"type":"message","role":"developer","content":[{"type":"input_text","text":"You are Codex, {z400}"},{"type":"input_text","text":"<skills_instructions>\n## Skills\n### Skill roots\n- `r0` = `{H7}/.agents/skills`\n### Available skills\n- alpha: does a {z100} (file: r0/alpha/SKILL.md)\n- plug:beta: does b (file: r0/beta/SKILL.md)\n</skills_instructions>"},{"type":"input_text","text":"<tools>\nDeferred tool namespaces:\n- mcp__apps__docs: docs {z40}\n</tools>"}]}}
{"timestamp":"t","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions\n{z200}"},{"type":"input_text","text":"<environment_context>x</environment_context>"}]}}
{"timestamp":"t","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"fix it"}]}}
{"timestamp":"t","type":"response_item","payload":{"type":"reasoning","summary":[],"encrypted_content":"{z2000}"}}
{"timestamp":"t","type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"{\"cmd\":\"ls\"}","call_id":"c1"}}
{"timestamp":"t","type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"{z1200}"}}
{"timestamp":"t","type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"{z300}","call_id":"c2"}}
{"timestamp":"t","type":"response_item","payload":{"type":"custom_tool_call_output","call_id":"c2","output":"ok"}}
{"timestamp":"t","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"done {z100}"}]}}
{"timestamp":"t","type":"turn_context","payload":{"cwd":"{P9}/sub","model":"gpt-6-luna"}}
{"timestamp":"t","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":99999},"last_token_usage":{"input_tokens":20000,"cached_input_tokens":18000,"output_tokens":500,"reasoning_output_tokens":100,"total_tokens":20500},"model_context_window":258400}}}
"##, &[("{P9}", p9s.as_str()), ("{H7}", ps(&h7).as_str())]));
    let out = cx(t, &["--pid", "1", "--tool", "codex", "--dir", &sub9, "--detail"]);
    let sum = used_sum(&out, true);
    t.check(
        "context --detail (codex): Codex's own total and %, its commands (/compact takes no text here, /new)",
        out.contains(r#"{"tool": "codex", "used": 20500, "window": 258400, "pct": 3, "source": "rollout", "model": "gpt-6-luna", "at": "#) && out.contains("\"exact\": false") && out.contains(r#""commands": {"compact": "/compact", "with_text": false, "clear": "/new"}"#),
        &[&out],
    );
    t.check("context --detail (codex): the parts add up to its total exactly", sum == 20500 && out.contains(r#"{"id": "free_space", "name": "可用空間", "tokens": 237900, "kind": "free", "est": false}"#), &[&out]);
    t.check(
        "context --detail (codex): AGENTS.md files from the git root down (and Codex's own), skills with their folder, tools by namespace, MCP (seen, deferred, configured)",
        out.contains(&format!("\"path\": \"{p9s}/AGENTS.md\""))
            && out.contains(&format!("\"path\": \"{p9s}/sub/AGENTS.md\""))
            && out.contains("{\"name\": \"~/.codex/AGENTS.md\"")
            && out.contains("{\"name\": \"alpha\", \"tokens\": ")
            && out.contains(&format!("\"note\": \"~/.agents/skills\", \"path\": \"{}/.agents/skills/alpha/SKILL.md\"", ps(&h7)))
            && out.contains("{\"name\": \"plug:beta\"")
            && out.contains("{\"name\": \"functions\", \"tokens\": ")
            && out.contains("\"note\": \"2 個工具\"")
            && out.contains("{\"name\": \"mcp__kitping\", \"tokens\": ")
            && out.contains("{\"name\": \"mcp__apps__docs\", \"tokens\": ")
            && out.contains("{\"name\": \"unused\", \"tokens\": null, \"note\": \"設定裡有，這次對話沒看到它的工具\""),
        &[&out],
    );
    t.check("context --detail (codex): calls and results by tool (reasoning not counted)", out.contains("{\"name\": \"shell\", \"tokens\": ") && out.contains("{\"name\": \"apply_patch\", \"tokens\": ") && out.contains("\"note\": \"1 次\""), &[&out]);
    app(&ro9, &x("{\"timestamp\":\"t\",\"type\":\"compacted\",\"payload\":{\"message\":\"{z400}\",\"replacement_history\":[]}}\n{\"timestamp\":\"t\",\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"last_token_usage\":{\"total_tokens\":4000},\"model_context_window\":258400}}}\n", &[]));
    let out = cx(t, &["--pid", "1", "--tool", "codex", "--dir", &sub9, "--detail", "--fresh"]);
    t.check("context --detail (codex): compacted -> what came before is gone, the summary counts", out.contains("\"used\": 4000,") && out.contains("{\"id\": \"compaction\", \"name\": \"壓縮後的摘要\"") && !out.contains("{\"name\": \"shell\""), &[&out]);
    // omp: its own numbers (the conversation, the tools), the rest estimated and scaled
    let p10 = d.join("ompproj");
    let p10s = ps(&p10);
    t.w(&p10.join(".agents/skills/sk1/SKILL.md"), x("---\nname: sk1\ndescription: {z200}\n---\nbody\n", &[]));
    t.w(&h7.join(".omp/agent/AGENTS.md"), "omp rules\n");
    t.w(&p10.join("AGENTS.md"), "repo rules\n");
    t.w(&h7.join(".omp/agent/mcp.json"), "{\"mcpServers\":{\"gerrit\":{\"command\":\"x\"}}}\n");
    t.w(&oy.join("s10.jsonl"), x(r#"{"type":"session","version":3,"id":"s10","cwd":"{P10}"}
{"type":"model_change","id":"m0","model":"anthropic/claude-opus-5-5"}
{"type":"message","id":"e1","message":{"role":"user","content":[{"type":"text","text":"old question {z800}"}]}}
{"type":"message","id":"e2","message":{"role":"user","content":[{"type":"text","text":"kept question"}]}}
{"type":"message","id":"e3","message":{"role":"assistant","content":[{"type":"thinking","thinking":"{z500}"},{"type":"text","text":"ok"},{"type":"toolCall","id":"tc1","name":"read","arguments":{"path":"/x"}}],"usage":{"input":1},"contextSnapshot":{"promptTokens":50000,"nonMessageTokens":12000,"toolSchemaTokens":8000,"compactionEpoch":0},"stopReason":"toolUse"}}
{"type":"message","id":"e4","message":{"role":"toolResult","toolCallId":"tc1","toolName":"read","content":[{"type":"text","text":"{z2000}"}],"details":{"x":"{z9000}"}}}
{"type":"compaction","id":"k1","summary":"{z400}","firstKeptEntryId":"e2","tokensBefore":60000,"tokensAfter":30000}
{"type":"custom_message","id":"x1","customType":"todo-nudge","content":"remember {z100}","display":false}
"#, &[("{P10}", p10s.as_str())]));
    let out = cx(t, &["--pid", "1", "--tool", "omp", "--dir", &p10s, "--detail"]);
    let sum = used_sum(&out, true);
    t.check(
        "context --detail (omp): omp's total (after the compaction), its tools exactly, /compact with text, /new",
        out.contains("{\"tool\": \"omp\", \"used\": 30000, \"window\": ") && out.contains("\"source\": \"session\", \"model\": \"anthropic/claude-opus-5-5\"") && out.contains(r#"{"id": "system_tools", "name": "系統工具", "tokens": 8000, "kind": "used", "est": false}"#) && out.contains(r#""commands": {"compact": "/compact", "with_text": true, "clear": "/new"}"#),
        &[&out],
    );
    t.check(
        "context --detail (omp): the parts add up to its total; instruction files, skills, MCP from its settings, tools by name, what omp adds",
        sum == 30000
            && out.contains("{\"name\": \"~/.omp/agent/AGENTS.md\"")
            && out.contains(&format!("\"path\": \"{p10s}/AGENTS.md\""))
            && out.contains("{\"name\": \"sk1\", \"tokens\": ")
            && out.contains("{\"name\": \"gerrit\", \"tokens\": null, \"note\": \"設定的 MCP")
            && out.contains("{\"name\": \"read\", \"tokens\": ")
            && out.contains("{\"name\": \"todo-nudge\", \"tokens\": ")
            && out.contains("{\"id\": \"compaction\", \"name\": \"壓縮後的摘要\""),
        &[&out],
    );
    let big = "0".repeat(400);
    app(&ct, &format!("{{\"type\":\"user\",\"message\":{{\"content\":\"{big}\"}}}}\n"));
    app(&ro, &format!("{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"agent_message\",\"message\":\"{big}\"}}}}\n"));
    app(&os, &format!("{{\"type\":\"note\",\"text\":\"{big}\"}}\n"));
    let mut diff = Vec::new();
    for tool in ["codex", "omp", "claude"] {
        let a = ["--pid", "1", "--tool", tool, "--dir", p7s.as_str()];
        t.env("KIT_CTX_TAIL", "100");
        let x1 = cx(t, &a);
        t.unenv("KIT_CTX_TAIL");
        if x1 != cx(t, &a) {
            diff.push(tool.to_string());
        }
    }
    let diff = diff.join(" ");
    t.check("context: a long log is read from its end; nothing there -> all of it, the same answer", diff.is_empty(), &[&diff]);
    let p8 = d.join("ctxfull");
    let c8 = h7.join(".claude/projects").join(pname(&p8));
    mkdir(&p8);
    let p8s = ps(&p8);
    t.w(&c8.join("t.jsonl"), "{\"type\":\"assistant\",\"message\":{\"model\":\"claude-sonnet-4-5\",\"usage\":{\"input_tokens\":250000}}}\n");
    let full = r#"{"tool": "claude", "used": 250000, "window": 200000, "pct": 100, "source": "transcript", "model": "claude-sonnet-4-5"}"#;
    let out = cx(t, &["--pid", "1", "--tool", "claude", "--dir", &p8s]);
    t.check("context: past the window -> 100 %", out == full, &[&out]);
    let o = t.run_capped(10, &ps(&t.kit_sh()), &["context", "--pid"]);
    t.check("context: --pid with nothing after it -> how to use it (not a hang)", o.rc == 1 && o.has("用法：kit context"), &[&o]);
    let gone = kctx.join("claude-999999.json");
    t.w(&gone, "{}\n");
    cx(t, &["--pid", "1", "--tool", "claude", "--dir", &p7s]);
    t.check("context: numbers of a Claude process that is gone are thrown away", !gone.exists(), &[]);
    let out = cx(t, &["--pid", "1"]);
    t.check("context: not an agent -> nothing", out == r#"{"tool": "", "used": null, "window": null, "pct": null, "source": "", "model": ""}"#, &[&out]);
    // the plan's usage limits: kit statusline keeps what Claude hands over (rate_limits) for kit usage; Codex's from its
    // newest rollout; a Claude stopped at its limit says until when (kit context's "limit"), until it goes on
    script(t, &t.bin().join("omp"), &x("#!/bin/sh\n[ \"$1 $2\" = \"usage --json\" ] && [ -f \"{T}/omp-usage.json\" ] || exit 1\ncat \"{T}/omp-usage.json\"\n", &[("{T}", ds.as_str())]));
    t.set_home("nousage");
    let out = t.kit_out(&["usage"]).text().to_string();
    t.set_home("home7");
    t.check("usage: nothing seen yet -> null for each", out == r#"{"claude": null, "codex": null, "omp": null}"#, &[&out]);
    t.w(&d.join("sl3.json"), r#"{"session_id":"abc","model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"context_window":{"context_window_size":400000,"current_usage":{"input_tokens":2,"cache_read_input_tokens":1000},"used_percentage":1},"rate_limits":{"five_hour":{"used_percentage":40.6,"resets_at":1794700000},"seven_day":{"used_percentage":100,"resets_at":1795000000}}}"#);
    let fb11 = d.join("fb11/claude");
    script(t, &fb11, &x("#!/bin/sh\nsh -c '\"{K}\" statusline; :' < \"{T}/sl3.json\"\n", &[("{T}", ds.as_str()), ("{K}", krs.as_str())]));
    t.run(&ps(&fb11), &[]);
    let rl = cxs.join("rollout-2026-11-12T03-00-00-rl.jsonl");
    let mut s = String::from("{\"type\":\"session_meta\",\"payload\":{\"id\":\"rl\",\"cwd\":\"/elsewhere\"}}\n");
    for p in ["1.0", "3.4"] {
        s += &format!("{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":null,\"rate_limits\":{{\"limit_id\":\"codex\",\"primary\":{{\"used_percent\":{p},\"window_minutes\":300,\"resets_at\":1794690000}},\"secondary\":{{\"used_percent\":61.5,\"window_minutes\":10080,\"resets_at\":1795100000}},\"credits\":{{\"has_credits\":false}}}}}}}}\n");
    }
    s += "{\"type\":\"event_msg\",\"payload\":{\"type\":\"agent_message\",\"message\":\"done\"}}\n";
    t.w(&rl, &s);
    let usage_want = r#"{"claude": {"at": 0, "windows": [{"id": "five_hour", "pct": 41, "minutes": 300, "resets_at": 1794700000000}, {"id": "seven_day", "pct": 100, "minutes": 10080, "resets_at": 1795000000000}]}, "codex": {"at": null, "windows": [{"id": "primary", "pct": 3, "minutes": 300, "resets_at": 1794690000000}, {"id": "secondary", "pct": 62, "minutes": 10080, "resets_at": 1795100000000}]}, "omp": null}"#;
    let out = at0(t.kit_out(&["usage"]).text());
    t.check("usage: Claude's 5-hour and weekly use as the status line last saw it; Codex's last rate_limits (the newest rollout, its last one)", out == usage_want, &[&out]);
    let t8 = c8.join("t.jsonl");
    app(&t8, "{\"type\":\"assistant\",\"apiError\":\"usage_limit_reached\",\"apiErrorParams\":{\"rate_limit_info\":{\"status\":\"rejected\",\"resetsAt\":1794016800,\"rateLimitType\":\"five_hour\"}},\"message\":{\"model\":\"<synthetic>\",\"usage\":{\"input_tokens\":0},\"content\":[{\"type\":\"text\",\"text\":\"You hit your limit\"}]},\"isApiErrorMessage\":true}\n{\"type\":\"system\",\"subtype\":\"stop_hook_summary\"}\n{\"type\":\"user\",\"isMeta\":true,\"message\":{\"content\":\"x\"}}\n");
    let out = cx(t, &["--pid", "1", "--tool", "claude", "--dir", &p8s]);
    t.check(
        "context (claude): stopped at the usage limit -> until when and which limit (a system line or a meta line after it doesn't count)",
        out == r#"{"tool": "claude", "used": 250000, "window": 200000, "pct": 100, "source": "transcript", "model": "claude-sonnet-4-5", "limit": {"until": 1794016800000, "kind": "five_hour"}}"#,
        &[&out],
    );
    app(&t8, "{\"type\":\"user\",\"message\":{\"content\":\"go on\"}}\n");
    let out = cx(t, &["--pid", "1", "--tool", "claude", "--dir", &p8s]);
    t.check("context (claude): told to go on after the limit -> no limit any more", out == full, &[&out]);
    // a Codex stopped at its limit: its last rate_limits says rate_limit_reached; until the reset of its fullest window
    let pl = d.join("cxlim");
    mkdir(&pl);
    let pls = ps(&pl);
    let rll = cxs.join("rollout-2026-11-12T04-00-00-lim.jsonl");
    t.w(&rll, x("{\"type\":\"session_meta\",\"payload\":{\"id\":\"lim\",\"cwd\":\"{P}\"}}\n{\"type\":\"turn_context\",\"payload\":{\"cwd\":\"{P}\",\"model\":\"gpt-6-luna\"}}\n", &[("{P}", pls.as_str())]));
    let cxrl = |a: &str, b: &str, r: &str| {
        format!("{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"last_token_usage\":{{\"total_tokens\":20000}},\"model_context_window\":258400}},\"rate_limits\":{{\"limit_id\":\"codex\",\"primary\":{{\"used_percent\":{a},\"window_minutes\":300,\"resets_at\":1794690000}},\"secondary\":{{\"used_percent\":{b},\"window_minutes\":10080,\"resets_at\":1795100000}},\"credits\":null,\"plan_type\":\"plus\",\"rate_limit_reached_type\":{r}}}}}}}\n")
    };
    app(&rll, &cxrl("40.0", "61.5", "null"));
    let lim = ["--pid", "1", "--tool", "codex", "--dir", pls.as_str()];
    let out = cx(t, &lim);
    t.check("context (codex): under its limits -> no limit", out == r#"{"tool": "codex", "used": 20000, "window": 258400, "pct": 3, "source": "rollout", "model": "gpt-6-luna"}"#, &[&out]);
    app(&rll, "{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_started\"}}\n");
    app(&rll, &cxrl("100.0", "70.0", "\"rate_limit_reached\""));
    app(&rll, "{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_complete\"}}\n");
    let out = cx(t, &lim);
    t.check("context (codex): stopped at the 5-hour limit -> until its reset", out.contains(r#""model": "gpt-6-luna", "limit": {"until": 1794690000000, "kind": "five_hour"}}"#), &[&out]);
    app(&rll, &cxrl("100.0", "100.0", "\"workspace_member_usage_limit_reached\""));
    let out = cx(t, &lim);
    t.check("context (codex): both windows full -> the later reset (weekly); the workspace's limit counts too", out.contains(r#""limit": {"until": 1795100000000, "kind": "seven_day"}}"#), &[&out]);
    app(&rll, &cxrl("0", "0", "\"workspace_member_credits_depleted\""));
    let out = cx(t, &lim);
    t.check("context (codex): credits run out has no reset -> no limit", !out.contains("\"limit\""), &[&out]);
    app(&rll, &cxrl("100.0", "70.0", "\"rate_limit_reached\""));
    app(&rll, "{\"type\":\"event_msg\",\"payload\":{\"type\":\"user_message\",\"message\":\"繼續\"}}\n");
    let out = cx(t, &lim);
    t.check("context (codex): told to go on after the limit -> no limit any more", !out.contains("\"limit\""), &[&out]);
    // omp: what `omp usage --json` says, only the numbers, asked in the background (kit prints what it kept)
    t.w(&d.join("omp-usage.json"), "{\"generatedAt\": 1, \"reports\": [{\"provider\": \"anthropic\", \"fetchedAt\": 1794682355724, \"limits\": [{\"id\": \"anthropic:5h\", \"label\": \"x\", \"scope\": {\"provider\": \"anthropic\", \"windowId\": \"5h\"}, \"window\": {\"id\": \"5h\", \"durationMs\": 18000000, \"resetsAt\": 1794682799776}, \"amount\": {\"used\": 56, \"limit\": 100, \"usedFraction\": 0.56, \"unit\": \"percent\"}, \"status\": \"ok\"}, {\"id\": \"anthropic:7d:fable\", \"window\": {\"id\": \"7d\", \"durationMs\": 604800000, \"resetsAt\": 1794981600000}, \"amount\": {\"usedFraction\": 0.43999999999999995}}], \"metadata\": {\"email\": \"someone@example.com\", \"accountId\": \"a-1\"}}, {\"provider\": \"openai-codex\", \"fetchedAt\": 1794682355392, \"limits\": [{\"id\": \"openai-codex:primary\", \"window\": {\"id\": \"30d\", \"durationMs\": 2592000000, \"resetsAt\": 1796913312000}, \"amount\": {\"usedFraction\": 0.03}}]}, {\"provider\": \"nothing\", \"limits\": []}]}\n");
    let ou = kctx.join("omp-usage.json");
    let omp_want = r#""omp": {"anthropic": {"at": 1794682355724, "windows": [{"id": "5h", "pct": 56, "minutes": 300, "resets_at": 1794682799776}, {"id": "7d:fable", "pct": 44, "minutes": 10080, "resets_at": 1794981600000}]}, "openai-codex": {"at": 1794682355392, "windows": [{"id": "primary", "pct": 3, "minutes": 43200, "resets_at": 1796913312000}]}}}"#;
    let filled = |p: &Path| std::fs::metadata(p).is_ok_and(|m| m.len() > 0);
    let wait_ou = || {
        for _ in 0..20 {
            if filled(&ou) {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    };
    rm(&ou);
    t.kit_out(&["usage"]);
    wait_ou();
    let out = t.kit_out(&["usage"]).text().to_string();
    let ouc = t.read(&ou);
    t.check("usage (omp): each provider's windows from omp usage, numbers only (no e-mail or account)", out.ends_with(omp_want) && !ouc.contains("example.com") && !ouc.contains("a-1"), &[&out, &ouc]);
    // a refresh killed mid-run leaves its lock with raw.json inside: once old, it goes and omp is asked again
    let lock = kctx.join("omp-usage.lock");
    rm(&ou);
    t.w(&lock.join("raw.json"), "");
    touch(&lock, SystemTime::UNIX_EPOCH + Duration::from_secs(1577836800));
    t.kit_out(&["usage"]);
    wait_ou();
    t.check("usage (omp): an old lock left with raw.json inside goes, omp asked again", filled(&ou) && !lock.is_dir(), &[]);
    let o = t.kit(&["usage", "x"]);
    t.check("usage: anything after it -> how to use it", o.rc == 1 && o.has("用法：kit usage"), &[&o]);
    // the statusLine in settings.json: kit's when there is none, never over your own, gone again on uninstall
    let sj = h7.join(".claude/settings.json");
    let s7orig = d.join("s7.orig");
    cp(&sj, &s7orig);
    let src7 = d.join("src7");
    t.w(&src7.join("skills/a/SKILL.md"), "---\nname: a\ndescription: a\n---\nx\n");
    t.kit(&["init", &ps(&src7)]);
    let (a, b) = (jget(&sj, "statusLine.command"), jget(&sj, "modelSettings.claude-opus-5-5.autoCompactWindow"));
    t.check("sync: kit's statusLine in settings.json", a.contains("statusline") && b.contains("400000"), &[&a, &b]);
    // the context nearly full: kit's UserPromptSubmit hook tells Claude (once at 80 %, once at 90 %) to write HANDOFF.md first
    let hk: Vec<String> = ["UserPromptSubmit", "Stop", "SubagentStop", "SessionStart", "PreCompact"].iter().map(|k| jget(&sj, &format!("hooks.{k}"))).collect();
    t.check(
        "sync: kit's UserPromptSubmit hook (handoff-hook), Stop hook (task stopcheck --hook) SubagentStop hook (subagent-hook) and PreCompact hook (compact-hook) in settings.json, next to SessionStart's",
        hk[0].contains("handoff-hook") && hk[1].contains("task stopcheck --hook") && hk[2].contains("subagent-hook") && hk[3].contains("sync --hook") && hk[4].contains("compact-hook"),
        &[&hk.join("\n")],
    );
    // (#1432) Claude about to compact: how to write the summary; what stays true is in the tab's own file, once there is one
    let tz = h7.join(".config/agentkit/tabs/tz");
    let sf = tz.join("memory/standing.md");
    let ch = |t: &Ctx| t.kit_in(r#"{"session_id":"s","hook_event_name":"PreCompact","trigger":"auto"}"#, &["compact-hook"]).text().to_string();
    const LIMITS: &str = "- 不能做的事、要先問的事、別人給的條件：一條都不能少，照原文留在摘要裡，別的檔裡有寫也一樣";
    let none = ch(t);
    t.env("HC_TERMINAL_ID", "tz");
    let bare = ch(t);
    t.w(&sf, "# tz\n\n## 習慣\n- 先給圖\n\n## 限制\n- x\n");
    let kept = ch(t);
    rm(&sf);
    t.unenv("HC_TERMINAL_ID");
    t.check(
        "compact-hook (PreCompact): the summary not longer than the last, the limits kept word for word, a standing.md or not; that file: its headings, not to be copied; no tab: nothing",
        none.is_empty()
            && bare.contains("這份摘要不要比上一份長") && bare.contains(LIMITS) && bare.contains("他同意過什麼、限到哪裡，還有效的照原文留") && !bare.contains("standing.md")
            && kept.contains(LIMITS) && kept.contains("standing.md（習慣、限制）裡有的不要再抄") && kept.contains("；標題是限制、安全、條件的不算，照上一行原文留在摘要") && !kept.contains("先給圖"),
        &[&none, &bare, &kept],
    );
    let fbh = d.join("fbh/claude");
    script(t, &fbh, &x(r#"#!/bin/sh
echo "{\"pid\": $$, \"session\": \"s-7\", \"used\": $USED, \"window\": 1000000, \"model\": \"claude-opus-5-5\"}" > "$HOME/.config/agentkit/ctx/claude-$$.json"
echo '{"session_id":"s-7","prompt":"hi"}' | sh -c "'{K}' handoff-hook; exit \$?"
"#, &[("{K}", krs.as_str())]));
    let ho = |t: &mut Ctx, used: &str| {
        t.env("USED", used);
        let o = t.run(&ps(&fbh), &[]).text().to_string();
        t.unenv("USED");
        o
    };
    let (o1, o2, o3, o4, o5, o6) = (ho(t, "300000"), ho(t, "330000"), ho(t, "340000"), ho(t, "370000"), ho(t, "100000"), ho(t, "330000"));
    t.check("handoff-hook: nothing below 80 % (the window from settings.json, 400k)", o1.is_empty(), &[&o1]);
    t.check(
        "handoff-hook: at 80 % tells Claude to write HANDOFF.md and its kit note (valid JSON), once",
        o2.contains("context is 83% full (330k of 400k tokens)") && o2.contains("HANDOFF.md") && valid_json(&o2) && json(&o2, "hookSpecificOutput.hookEventName") == "UserPromptSubmit" && o3.is_empty(),
        &[&o2, &o3],
    );
    t.check("handoff-hook: again at 90 %; fallen below 80 % (a /compact) and full again: told again", o4.contains("93% full") && o5.is_empty() && o6.contains("83% full"), &[&o4, &o5, &o6]);
    // Codex runs the same hook (its hooks.json): its rollout (transcript_path), Codex's own way of counting
    let roh = cxs.join("rollout-2026-11-12T05-00-00-ho.jsonl");
    t.w(&roh, "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"last_token_usage\":{\"total_tokens\":220000},\"model_context_window\":258400}}}\n");
    let cin = format!("{{\"session_id\":\"cx-1\",\"transcript_path\":\"{}\",\"hook_event_name\":\"UserPromptSubmit\",\"prompt\":\"hi\"}}", ps(&roh));
    let (c1, c2) = (t.kit_in(&cin, &["handoff-hook"]).text().to_string(), t.kit_in(&cin, &["handoff-hook"]).text().to_string());
    t.check("handoff-hook (Codex): its rollout's numbers (84% the way Codex counts), once", c1.contains("context is 84% full (220k of 258k tokens)") && c2.is_empty(), &[&c1, &c2]);
    // the user's own words in a kit tab: a new thing gets its own card (#90); once an hour; not an hc message, a notice, a command
    t.w(&h7.join(".config/agentkit/tabs/tz/tab.tsv"), "agent\tdev\n");
    t.env("HC_TERMINAL_ID", "tz");
    let nh = |t: &Ctx, p: &str| t.kit_in(&format!("{{\"session_id\":\"nd-1\",\"prompt\":\"{p}\"}}"), &["handoff-hook"]).text().to_string();
    let (n0, n1, n2) = (nh(t, r#"<hc from=\"t3\">做這個</hc>"#), nh(t, "手機那頁很擠"), nh(t, "還有這個"));
    t.unenv("HC_TERMINAL_ID");
    t.check(
        "handoff-hook: the user's own words in a kit tab: open a card for a new thing (valid JSON), once an hour; an hc message: nothing",
        n0.is_empty() && n1.contains("one card for one thing") && valid_json(&n1) && n2.is_empty(),
        &[&n0, &n1, &n2],
    );
    // omp: kit's hook module runs the same hook before each prompt with its session (transcript_path)
    let osh = h7.join(".omp/agent/sessions/z/2026-11-12T06-00-00-000Z_ho.jsonl");
    t.w(&osh, "{\"type\":\"session\",\"version\":3,\"id\":\"ho\",\"cwd\":\"/x\"}\n{\"type\":\"model_change\",\"model\":\"anthropic/claude-opus-5-5\"}\n{\"type\":\"message\",\"message\":{\"role\":\"assistant\",\"provider\":\"anthropic\",\"model\":\"claude-opus-5-5\",\"usage\":{\"input\":4},\"contextSnapshot\":{\"promptTokens\":850000,\"compactionEpoch\":0},\"stopReason\":\"stop\"}}\n");
    let oin = format!("{{\"session_id\":\"om-1\",\"transcript_path\":\"{}\"}}", ps(&osh));
    let (d1, d2) = (t.kit_in(&oin, &["handoff-hook"]).text().to_string(), t.kit_in(&oin, &["handoff-hook"]).text().to_string());
    t.check("handoff-hook (omp): its session's numbers, once", d1.contains("context is 85% full (850k of 1000k tokens)") && d2.is_empty(), &[&d1, &d2]);
    let kjs = h7.join(".omp/agent/hooks/pre/kit.js");
    if Command::new("node").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) && kjs.is_file() {
        for e in std::fs::read_dir(&kctx).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().starts_with("handoff-") {
                rm(&e.path());
            }
        }
        // (its kit: the library's kit-rs, here repo/unix's, which tests have not: the test's own kit instead)
        let kj = std::fs::read_to_string(&kjs).unwrap_or_default().replace(&format!("{}/unix/kit-rs", t.repo().display()), &t.kit_sh().display().to_string());
        t.w(&d.join("ompacct.mjs"), &kj);
        t.w(&d.join("ompho.mjs"), "const m = await import(process.argv[2]); const h = {}; m.default({ on: (e, f) => { h[e] = f; } });\nconst r = await h.before_agent_start({}, { sessionManager: { getSessionFile: () => process.argv[3] } });\nconsole.log(r?.message?.customType + \" \" + String(r?.message?.content ?? \"\").includes(\"85% full\"));\n");
        let out = t.run("node", &[&ps(&d.join("ompho.mjs")), &ps(&d.join("ompacct.mjs")), &ps(&osh)]).text().to_string();
        t.check("omp module: before each prompt it runs handoff-hook and tells the model", out == "kit-handoff true", &[&out]);
    }
    // you take kit's statusLine out: it stays out (kit says so once); kit sync --force puts it back
    if let Ok(mut doc) = kit_rs::json::Doc::parse(&std::fs::read(&sj).unwrap_or_default()) {
        if doc.apply_ops(b"del\tstatusLine\n", b"").is_ok() {
            t.w(&sj, doc.to_bytes());
        }
    }
    let out = t.kit(&["sync"]).text().to_string();
    let again = t.kit(&["sync"]).text().to_string();
    t.check(
        "statusLine taken out by you: not put back, kit says so (once) and how to get it back",
        !jhas(&sj, "statusLine") && out.contains("kit sync --force") && !again.contains("statusLine") && !jhas(&sj, "statusLine"),
        &[&out, &again],
    );
    t.kit(&["sync", "--force"]);
    let a = jget(&sj, "statusLine.command");
    t.check("kit sync --force: kit's statusLine back", a.contains("statusline"), &[&a]);
    t.kit(&["uninstall"]);
    let (now, was) = (t.read(&sj), t.read(&s7orig));
    t.check("uninstall: settings.json exactly as before, kit's numbers gone", now == was && !kctx.exists(), &[&now, &was]);
    let own = "{\n  \"statusLine\": {\n    \"type\": \"command\",\n    \"command\": \"my-line\"\n  }\n}\n";
    t.w(&sj, own);
    let out = t.kit(&["init", &ps(&src7)]).text().to_string();
    let again = t.kit(&["sync"]).text().to_string();
    t.check("sync: your own statusLine stays, kit says so once", jget(&sj, "statusLine.command") == "my-line" && out.contains("statusLine") && !again.contains("statusLine"), &[&out, &again]);
    t.kit(&["uninstall"]);
    let now = t.read(&sj);
    t.check("uninstall: your own statusLine stays", now == own, &[&now]);
}

// ---------- Windows: tests/ps/context.ps1 ----------
fn win(t: &mut Ctx) {
    t.team_later();
    t.set_home("home7");
    let (d, h) = (t.dir(), t.home());
    let me = std::process::id().to_string(); // (lib.ps1's $PID: a process that is there, not a Claude)
    let p7 = d.join("ctxproj");
    mkdir(&p7);
    let p7s = ps(&p7);
    let ro = h.join(".codex/sessions/2026/11/12/rollout-2026-11-12T01-00-00-abc.jsonl");
    t.w(&ro, x(r#"{"type":"session_meta","payload":{"id":"abc","cwd":"{P7}"}}
{"type":"turn_context","payload":{"model":"gpt-6-luna"}}
{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":412129},"last_token_usage":{"input_tokens":48732,"output_tokens":81,"total_tokens":48813},"model_context_window":258400}}}
"#, &[("{P7}", js(&p7).as_str())]));
    let out = cx(t, &["--pid", "1", "--tool", "codex", "--dir", &p7s]);
    t.check("context (codex): the folder's rollout, % the way Codex counts it", out.trim() == r#"{"tool": "codex", "used": 48813, "window": 258400, "pct": 15, "source": "rollout", "model": "gpt-6-luna"}"#, &[&out]);
    let s1 = h.join(".omp/agent/sessions/x/s1.jsonl");
    t.w(&s1, x(r#"{"type":"session","version":3,"id":"s1","cwd":"{P7}"}
{"type":"model_change","model":"anthropic/claude-opus-5-5"}
{"type":"message","message":{"role":"assistant","usage":{"input":4,"cacheRead":149319,"cacheWrite":222},"contextSnapshot":{"promptTokens":149545},"stopReason":"stop"}}
"#, &[("{P7}", js(&p7).as_str())]));
    let out = cx(t, &["--pid", "1", "--tool", "omp", "--dir", &p7s]);
    let ok = ["1000000", "200000"].iter().any(|w| ["15", "75"].iter().any(|p| out.contains(&format!("\"used\": 149545, \"window\": {w}, \"pct\": {p}, \"source\": \"session\", \"model\": \"anthropic/claude-opus-5-5\""))));
    t.check("context (omp): the folder's session, its last reply", ok, &[&out]);
    // what came after that reply, like omp's footer: its text at 4 bytes a token, an image 1600; omp's "details" not
    app(&s1, &x(r#"{"type":"message","message":{"role":"toolResult","content":[{"type":"text","text":"0123456789abcdef\"23"},{"type":"image","data":"{z600}","mimeType":"image/png"}],"details":{"text":"{z900}"}}}
"#, &[]));
    let out = cx(t, &["--pid", "1", "--tool", "omp", "--dir", &p7s]);
    t.check("context (omp): plus what came after the reply (text / 4, an image 1600, not \"details\")", out.contains("\"used\": 151150, "), &[&out]);
    let kctx = h.join(".config/agentkit/ctx");
    let ctx_me = kctx.join(format!("claude-{me}.json"));
    t.w(&ctx_me, format!("{{\"pid\": {me}, \"session\": \"abc\", \"used\": 139600, \"window\": 400000, \"pct\": 35, \"model\": \"claude-opus-5-5\"}}\n"));
    let out = cx(t, &["--pid", &me, "--tool", "claude-code", "--dir", &p7s]);
    t.check("context (claude): what the status line kept", out.trim() == r#"{"tool": "claude", "used": 139600, "window": 400000, "pct": 35, "source": "statusline", "model": "claude-opus-5-5"}"#, &[&out]);
    let sl = r#"{"model":{"id":"claude-opus-5-5","display_name":"Opus 5.5"},"context_window":{"context_window_size":400000,"current_usage":{"input_tokens":2,"cache_creation_input_tokens":1146,"cache_read_input_tokens":138452},"used_percentage":34.9}}"#;
    let out = t.kit_in(sl, &["statusline"]).text().to_string();
    t.check("statusline: a short line for Claude", out.trim() == "Opus 5.5 · context 35%（139k / 400k）", &[&out]);
    under_claude_exe(t, sl);
    // Claude: a reply Claude Code made itself ("<synthetic>") does not count; past the window -> 100 %
    let pc = d.join("ctxclaude");
    mkdir(&pc);
    let pcs = ps(&pc);
    let cd = h.join(".claude/projects").join(pname(&pc));
    t.w(&cd.join("t.jsonl"), "{\"type\":\"assistant\",\"message\":{\"model\":\"claude-sonnet-4-5\",\"usage\":{\"input_tokens\":250000}}}\n{\"type\":\"assistant\",\"message\":{\"model\":\"<synthetic>\",\"usage\":{\"input_tokens\":0,\"output_tokens\":0}}}\n");
    let full = r#"{"tool": "claude", "used": 250000, "window": 200000, "pct": 100, "source": "transcript", "model": "claude-sonnet-4-5"}"#;
    let out = cx(t, &["--pid", "1", "--tool", "claude", "--dir", &pcs]);
    t.check("context (claude): not a <synthetic> reply; past the window -> 100 %", out.trim() == full, &[&out]);
    // another Claude in the same folder wrote last: each reads its own transcript (~/.claude/sessions/<pid>.json), only
    // one kit can't place falls back to the newest
    let s4242 = h.join(".claude/sessions/4242.json");
    t.w(&s4242, format!("{{\"pid\":4242,\"sessionId\":\"t\",\"cwd\":\"{}\"}}", js(&pc)));
    std::thread::sleep(Duration::from_secs(1));
    let other = cd.join("other.jsonl");
    t.w(&other, "{\"type\":\"assistant\",\"message\":{\"model\":\"claude-haiku-5-5\",\"usage\":{\"input_tokens\":2,\"cache_read_input_tokens\":48555}}}\n");
    let out = cx(t, &["--pid", "4242", "--tool", "claude", "--dir", &pcs]);
    t.check("context (claude, no status line): its own session's transcript, not another Claude's newer one in the folder", out.trim() == full, &[&out]);
    let out = cx(t, &["--pid", "1", "--tool", "claude", "--dir", &pcs]);
    t.check("context (claude): a process kit can't place: the newest of the folder, as before", out.contains("\"model\": \"claude-haiku-5-5\""), &[&out]);
    rm(&other);
    rm(&s4242);
    // a long log is read from its end; nothing there -> all of it, the same answer
    let z = "0".repeat(400);
    app(&cd.join("t.jsonl"), &format!("{{\"type\":\"user\",\"message\":{{\"content\":\"{z}\"}}}}\n"));
    app(&ro, &format!("{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"agent_message\",\"message\":\"{z}\"}}}}\n"));
    app(&s1, &format!("{{\"type\":\"note\",\"text\":\"{z}\"}}\n"));
    let mut diff = Vec::new();
    for (tool, dir) in [("claude", &pcs), ("codex", &p7s), ("omp", &p7s)] {
        let a = ["--pid", "1", "--tool", tool, "--dir", dir.as_str()];
        let whole = cx(t, &a);
        t.env("KIT_CTX_TAIL", "100");
        let tail = cx(t, &a);
        t.unenv("KIT_CTX_TAIL");
        if tail != whole || num_after(&whole, "\"used\": ").is_none() {
            diff.push(format!("{tool}: {whole} / {tail}"));
        }
    }
    let diff = diff.join("\n");
    t.check("context: a long log is read from its end; nothing there -> all of it, the same answer", diff.is_empty(), &[&diff]);
    let o = t.kit(&["context", "--pid"]);
    t.check("context: --pid with nothing after it -> how to use it", o.rc == 1 && o.has("用法：kit context"), &[&o]);
    // kit context --detail: a fake claude answers Claude Code's control requests (Claude), the logs split (Codex, omp)
    let fc = d.join("fakeclaude");
    let sid = "0a1b2c3d-1111-2222-3333-444455556666";
    let ts7 = h.join(".claude/projects").join(pname(&p7)).join(format!("{sid}.jsonl"));
    let ds = ps(&d);
    t.w(&fc.join("fake.ps1"), x(r#"$a = ($args | ForEach-Object { "$_" }) -join ' '
[IO.File]::AppendAllText('{T}/claude-args', "$a`n"); [IO.File]::AppendAllText('{T}/claude-cwd', (Get-Location).ProviderPath + "`n")
if ($env:FAKE_SLEEP) { Start-Sleep -Seconds ([int]$env:FAKE_SLEEP) }
while ($null -ne ($l = [Console]::In.ReadLine())) {
    if ($l.Contains('"request_id":"i1"')) { [Console]::Out.WriteLine('{"type":"control_response","response":{"subtype":"success","request_id":"i1","response":{"account":{"email":"secret@example.com"}}}}') }
    elseif ($l.Contains('"request_id":"c1"')) { [Console]::Out.WriteLine([IO.File]::ReadAllText('{T}/c1.json').Trim()) }
    [Console]::Out.Flush()
}
"#, &[("{T}", ds.as_str())]));
    let pwsh = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
    t.w(&fc.join("claude.cmd"), format!("@\"{}\" -NoProfile -ExecutionPolicy Bypass -File \"{}\" %*\r\n", ps(&pwsh), ps(&fc.join("fake.ps1"))));
    t.w(&d.join("c1.json"), x(r#"{"type":"control_response","response":{"subtype":"success","request_id":"c1","response":{"categories":[{"id":"system_prompt","name":"System prompt","tokens":4000,"kind":"used"},{"id":"system_tools","name":"System tools","tokens":6000,"kind":"used"},{"id":"system_tools_deferred","name":"System tools (deferred)","tokens":13000,"isDeferred":true,"kind":"deferred"},{"id":"mcp_tools","name":"MCP tools","tokens":3000,"kind":"used"},{"id":"memory_files","name":"Memory files","tokens":1200,"kind":"used"},{"id":"skills","name":"Skills","tokens":800,"kind":"used"},{"id":"messages","name":"Messages","tokens":100000,"kind":"used"},{"id":"autocompact_buffer","name":"Autocompact buffer","tokens":33000,"kind":"buffer"},{"id":"free_space","name":"Free space","tokens":252000,"kind":"free"}],"totalTokens":115000,"maxTokens":400000,"rawMaxTokens":400000,"percentage":29,"model":"claude-opus-5-5","memoryFiles":[{"path":"{P7C}","type":"Project","tokens":1000}],"mcpTools":[{"name":"mcp__gerrit__a","serverName":"gerrit","tokens":1000,"isLoaded":true},{"name":"mcp__kitping__ping","serverName":"kitping","tokens":500,"isLoaded":true}],"mcpInstructions":[],"agents":[],"slashCommands":{"totalCommands":5,"includedCommands":5,"tokens":300},"skills":{"totalSkills":0,"includedSkills":0,"tokens":800,"skillFrontmatter":[]},"autoCompactThreshold":367000,"isAutoCompactEnabled":true,"messageBreakdown":{"toolCallsByType":[],"attachmentsByType":[]}}}}
"#, &[("{P7C}", js(&p7.join("CLAUDE.md")).as_str())]));
    let ts7_0 = x(r#"{"parentUuid":null,"type":"user","message":{"role":"user","content":"look at this"},"uuid":"u1"}
{"parentUuid":"u1","type":"assistant","message":{"model":"claude-opus-5-5","content":[{"type":"text","text":"ok"},{"type":"tool_use","id":"toolu_r1","name":"Read","input":{"file_path":"/x/a"}}],"usage":{"input_tokens":5}},"uuid":"u2"}
{"parentUuid":"u2","type":"user","message":{"role":"user","content":[{"tool_use_id":"toolu_r1","type":"tool_result","content":"{z2000}"}]},"uuid":"u3"}
"#, &[]);
    t.w(&ts7, &ts7_0);
    t.w(&ctx_me, format!("{{\"pid\": {me}, \"session\": \"{sid}\", \"used\": 130000, \"window\": 400000, \"pct\": 33, \"model\": \"claude-opus-5-5\", \"transcript\": \"{}\", \"cwd\": \"{}\"}}\n", js(&ts7), js(&p7)));
    t.path_first(&[&fc]);
    let cargs = d.join("claude-args");
    let det = ["--pid", me.as_str(), "--tool", "claude", "--dir", p7s.as_str(), "--detail"];
    let fresh = [&det[..], &["--fresh"][..]].concat();
    let d1 = cx(t, &det);
    let (ca, cw) = (t.read(&cargs), t.read(&d.join("claude-cwd")));
    let cwt = cw.trim();
    t.check(
        "context --detail (claude): Claude Code asked with every hook off, nothing kept, its session, in its folder",
        ca.contains(&format!("--resume {sid} --no-session-persistence --settings ")) && (cwt == p7s || cwt == format!("/private{p7s}")) && !d1.contains("secret@"),
        &[&ca, &cw, &d1],
    );
    t.check(
        "context --detail (claude): its numbers, the window, its commands, no error",
        d1.contains(r#"{"tool": "claude", "used": 130000, "window": 400000, "pct": 33, "source": "get_context_usage", "model": "claude-opus-5-5", "at": "#)
            && d1.contains(&format!(r#""exact": true, "session": "{sid}", "compact_at": 367000, "commands": {{"compact": "/compact", "with_text": true, "clear": "/clear"}}"#))
            && d1.contains("\"error\": null"),
        &[&d1],
    );
    t.check(
        "context --detail (claude): the categories in Chinese, deferred kept apart, MCP by server",
        d1.contains(r#"{"id": "system_prompt", "name": "系統提示", "tokens": 4000, "kind": "used", "est": false}"#)
            && d1.contains(r#"{"id": "system_tools_deferred", "name": "系統工具（延後載入）", "tokens": 13000, "kind": "deferred", "est": false}"#)
            && d1.contains(r#"{"id": "mcp", "name": "MCP（依伺服器）", "tokens": 1500, "est": false, "items": [{"name": "gerrit", "tokens": 1000,"#)
            && d1.contains("\"name\": \"Read\""),
        &[&d1],
    );
    let n1 = nlines(&cargs);
    let out = cx(t, &det);
    t.check("context --detail: kept a minute (Claude not asked again)", nlines(&cargs) == n1 && out == d1, &[&out, &d1]);
    cx(t, &fresh);
    t.check("context --detail --fresh: asked again", nlines(&cargs) > n1, &[&n1]);
    // a gateway that sends the keys in another order ("id" before "type"): the tools still found by name
    t.w(&ts7, ts7_0.clone() + &x(r#"{"parentUuid":"u3","type":"assistant","message":{"content":[{"signature":"sig","thinking":"x","type":"thinking"},{"text":"reading it","type":"text"},{"id":"toolu_s1","input":{"file_path":"/x/b.txt","name":"inner","type":"x"},"name":"Read","type":"tool_use"}],"id":"m1","model":"claude-opus-5-5","role":"assistant","stop_reason":"tool_use","type":"message","usage":{"input_tokens":5}},"uuid":"u4"}
{"parentUuid":"u4","type":"user","message":{"role":"user","content":[{"content":"a \"quoted\" {brace} \\ {z900}","is_error":false,"tool_use_id":"toolu_s1","type":"tool_result"}]},"uuid":"u5"}
"#, &[]));
    let out = cx(t, &fresh);
    let tr = tool_results(&out);
    t.check(
        "context --detail (claude): keys in another order (a gateway): the tool is still named, not \"?\"",
        tr.contains("\"name\": \"Read\", \"tokens\": ") && tr.contains("\"note\": \"2 次\"") && !tr.contains("\"name\": \"?\"") && !tr.contains("inner") && out.contains("\"id\": \"tool_results\""),
        &[&tr, &out],
    );
    t.w(&ts7, &ts7_0);
    // (no time limit here: a busy machine is slow; the fake answers after 20 s, so the error itself shows it was stopped)
    t.env("FAKE_SLEEP", "20");
    t.env("KIT_CTX_PROBE_TIMEOUT", "2");
    let out = cx(t, &fresh);
    t.unenv("FAKE_SLEEP");
    t.unenv("KIT_CTX_PROBE_TIMEOUT");
    t.check(
        "context --detail: Claude Code that does not answer is stopped (timeout), the answer says so, still JSON, estimated",
        out.contains("\"error\": \"Claude Code 沒有回答") && out.contains("\"exact\": false") && out.contains("\"used\": 130000, \"window\": 400000"),
        &[&out],
    );
    t.w(&ctx_me, format!("{{\"pid\": {me}, \"session\": \"x;rm -rf y\", \"used\": 1, \"window\": 2, \"pct\": 50, \"model\": \"m\"}}\n"));
    let n1 = nlines(&cargs);
    let out = cx(t, &fresh);
    t.check("context --detail: a session id with other characters is not used (Claude not run)", nlines(&cargs) == n1 && out.contains("\"error\": \"找不到這個 Claude 的 session\""), &[&out]);
    rm(&ctx_me);
    let sme = h.join(format!(".claude/sessions/{me}.json"));
    t.w(&sme, format!("{{\"pid\":{me},\"sessionId\":\"{sid}\",\"cwd\":\"{}\",\"startedAt\":1}}\n", js(&p7)));
    let out = cx(t, &fresh);
    t.check("context --detail: the session from ~/.claude/sessions/<pid>.json", out.contains(&format!("\"session\": \"{sid}\"")) && out.contains("\"exact\": true"), &[&out]);
    rm(&sme);
    t.path_reset();
    // Codex and omp: the parts add up to their own total, their commands
    let p8 = d.join("ctxcodex");
    mkdir(&p8);
    let p8s = ps(&p8);
    let ro0 = t.read(&ro);
    let ins = x(r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"fix it"}]}}
{"type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"{\"cmd\":\"ls\"}","call_id":"c1"}}
{"type":"response_item","payload":{"type":"function_call_output","call_id":"c1","output":"{z1200}"}}
{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"done"}]}}
{"type":"turn_context""#, &[]);
    t.w(&h.join(".codex/sessions/2026/11/12/rollout-2026-11-12T02-00-00-def.jsonl"), ro0.replace(&format!("\"cwd\":\"{}\"", js(&p7)), &format!("\"cwd\":\"{}\"", js(&p8))).replace("{\"type\":\"turn_context\"", &ins));
    let out = cx(t, &["--pid", "1", "--tool", "codex", "--dir", &p8s, "--detail"]);
    t.check(
        "context --detail (codex): its total, /compact without text, /new; the parts add up to it",
        out.contains(r#"{"tool": "codex", "used": 48813, "window": 258400, "#) && out.contains(r#""commands": {"compact": "/compact", "with_text": false, "clear": "/new"}"#) && used_sum(&out, false) == 48813,
        &[&out],
    );
    let out = cx(t, &["--pid", "1", "--tool", "omp", "--dir", &p7s, "--detail"]);
    let ou = num_after(&out, "\"tool\": \"omp\", \"used\": ").unwrap_or(-2);
    t.check(
        "context --detail (omp): /compact with text, /new; the parts add up to its total",
        out.contains(r#""commands": {"compact": "/compact", "with_text": true, "clear": "/new"}"#) && ou > 0 && used_sum(&out, false) == ou,
        &[&out],
    );
    let o = t.kit(&["context", "--pid", "1", "--tool", "codex", "--dir", &pcs, "--detail"]);
    t.check("context --detail: nothing found -> still one JSON answer", o.rc == 0 && o.text().trim_start().starts_with("{\"tool\": \"codex\""), &[&o]);
    // Claude's statusLine: kit's when there is none; taken out by you, it stays out (said once); kit sync --force puts it back
    t.set_home("home7b");
    let sj = t.home().join(".claude/settings.json");
    t.kit(&["init", &t.team()]);
    let a = jget(&sj, "statusLine.command");
    t.check("sync: kit's statusLine in settings.json", a.contains("statusline"), &[&a]);
    let s = t.read(&sj);
    t.w(&sj, drop_status_line(&s));
    let o = t.kit(&["sync"]);
    t.check("statusLine taken out by you: not put back, kit says so and how to get it back", !jhas(&sj, "statusLine") && o.has("kit sync --force"), &[&o]);
    let o = t.kit(&["sync"]);
    t.check("statusLine taken out by you: said once, still out", !o.has("statusLine") && !jhas(&sj, "statusLine"), &[&o]);
    t.kit(&["sync", "--force"]);
    let a = jget(&sj, "statusLine.command");
    t.check("kit sync --force: kit's statusLine back", a.contains("statusline"), &[&a]);
    t.kit(&["uninstall"]);
    // ---------- kit usage: the same JSON as on Linux (USAGE_WANT) ----------
    // Claude's: the first line of ctx/claude-usage.json (what kit statusline kept), when it is a JSON object; Codex's: the newest rollout's last rate_limits; omp: none here
    t.set_home("home7u");
    let h = t.home();
    let o = t.kit_out(&["usage"]);
    t.check("usage: nothing seen yet -> null for each, exit 0", o.rc == 0 && o.text() == r#"{"claude": null, "codex": null, "omp": null}"#, &[&o]);
    let cu = r#"{"at": 1794690000000, "windows": [{"id": "five_hour", "pct": 41, "minutes": 300, "resets_at": 1794700000000}, {"id": "seven_day", "pct": 100, "minutes": 10080, "resets_at": 1795000000000}]}"#;
    let cuf = h.join(".config/agentkit/ctx/claude-usage.json");
    t.w(&cuf, format!("{cu}\n"));
    let rl = r#"{"type":"event_msg","payload":{"type":"token_count","info":null,"rate_limits":{"limit_id":"codex","primary":{"used_percent":PCT,"window_minutes":300,"resets_at":1794690000},"secondary":{"used_percent":61.5,"window_minutes":10080,"resets_at":1795100000},"credits":{"has_credits":false}}}}"#;
    t.w(
        &h.join(".codex/sessions/2026/11/12/rollout-2026-11-12T03-00-00-rl.jsonl"),
        format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"rl\",\"cwd\":\"/elsewhere\"}}}}\n{}\n{}\n{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"agent_message\",\"message\":\"done\"}}}}\n", rl.replace("PCT", "1.0"), rl.replace("PCT", "3.4")),
    );
    let uw = format!(r#"{{"claude": {cu}, "codex": {{"at": null, "windows": [{{"id": "primary", "pct": 3, "minutes": 300, "resets_at": 1794690000000}}, {{"id": "secondary", "pct": 62, "minutes": 10080, "resets_at": 1795100000000}}]}}, "omp": null}}"#);
    let u1 = t.kit_out(&["usage"]);
    let o = t.kit_out(&["usage", "--json"]);
    t.check(
        "usage: Claude's line as kept; Codex's last rate_limits (pct rounded, minutes, resets_at in ms); --json the same",
        u1.rc == 0 && u1.text() == uw && o.rc == 0 && o.text() == uw,
        &[&u1, &o],
    );
    t.w(&cuf, format!("not json\n{cu}\n"));
    let o = t.kit_out(&["usage"]);
    t.check("usage: a first line that is not a JSON object -> claude null", o.text() == uw.replace(cu, "null"), &[&o]);
    let o = t.kit(&["usage", "x"]);
    t.check("usage: anything after it -> how to use it, exit 1", o.rc == 1 && o.has("用法：kit usage"), &[&o]);
}

/// settings.json with "statusLine": {…} taken out (and the comma and blanks before it), as lib.ps1's regex did
fn drop_status_line(s: &str) -> String {
    let Some(i) = s.find("\"statusLine\": {") else { return s.to_string() };
    let Some(j) = s[i..].find('}') else { return s.to_string() };
    let head = s[..i].trim_end();
    let head = head.strip_suffix(',').unwrap_or(head);
    format!("{head}{}", &s[i + j + 1..])
}

/// kit-rs.exe (#291) under a claude.exe (cmd.exe copied), through a cmd as Claude runs kit.cmd: the claude found in one look
/// at every process (no WMI), its numbers kept; kit note there keeps that claude's note
#[cfg(windows)]
fn under_claude_exe(t: &mut Ctx, sl: &str) {
    use std::os::windows::process::CommandExt;
    let (d, h) = (t.dir(), t.home());
    t.w(&d.join("sl7.json"), sl);
    let fb8 = d.join("fakebin8");
    mkdir(&fb8);
    let sys = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()));
    cp(&sys.join("System32\\cmd.exe"), &fb8.join("claude.exe"));
    let rs = ps(&t.kit_rs());
    // (the env kit.cmd gives kit-rs.exe: HOME is USERPROFILE, AGENTKIT_CONFIG under it)
    let start = |line: String| -> u32 {
        let mut c = Command::new(fb8.join("claude.exe"));
        c.raw_arg(line).env_clear().env("HOME", &h).env("USERPROFILE", &h).env("AGENTKIT_CONFIG", h.join(".config/agentkit")).env("KIT_PROC_TOP", std::process::id().to_string());
        c.env("APPDATA", h.join("AppData\\Roaming")).env("LOCALAPPDATA", h.join("AppData\\Local")).env("KIT_TAB_PARENTS", "0").env("KIT_TRANSCRIPT_CHECK", "0").env("KIT_PUSH_AUTO", "0");
        for k in ["SystemRoot", "SystemDrive", "windir", "ComSpec", "PATHEXT", "TEMP", "TMP", "PATH"] {
            if let Some(v) = std::env::var_os(k) {
                c.env(k, v);
            }
        }
        match c.stdin(Stdio::null()).spawn() {
            Ok(mut ch) => {
                let id = ch.id();
                let _ = ch.wait();
                id
            }
            Err(_) => 0,
        }
    };
    let ds = ps(&d);
    let p7 = start(format!("/d /c cmd /d /c \"\"{rs}\" statusline < \"{ds}\\sl7.json\" > \"{ds}\\sl7.out\"\""));
    let out = t.read(&d.join("sl7.out"));
    t.check(
        "statusline (kit-rs.exe): under claude.exe, the numbers kept for that process",
        out.trim() == "Opus 5.5 · context 35%（139k / 400k）" && h.join(format!(".config/agentkit/ctx/claude-{p7}.json")).exists(),
        &[&out],
    );
    let p8 = start(format!("/d /c cmd /d /c \"\"{rs}\" note 改好了 > \"{ds}\\n8.out\"\""));
    let (out, n) = (t.read(&d.join("n8.out")), t.read(&h.join(format!(".config/agentkit/notes/{p8}"))));
    t.check("note (kit-rs.exe): under claude.exe, that claude's note, its tool claude", out.trim() == "進度記下了" && n.contains("\nclaude\t"), &[&out, &n]);
}
#[cfg(not(windows))]
fn under_claude_exe(_: &mut Ctx, _: &str) {}
