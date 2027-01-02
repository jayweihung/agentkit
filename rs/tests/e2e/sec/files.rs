//! kit files (what an agent read or changed, from its own log) and kit used (the skills and MCP servers a conversation used)
//! (tests/sh/files.sh, tests/ps/files.ps1). Linux and macOS: files.sh's steps; Windows: files.ps1's. Each log a fixture written
//! as the old section wrote it (@P: the folder, written in place).
#[path = "../jdoc.rs"]
mod jdoc;
use crate::ctx::Ctx;
use jdoc::{kit_err, J};
use std::path::Path;

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
/// Claude's folder for a project: its path with each byte not a letter or digit as - (sed 's|[^A-Za-z0-9]|-|g')
fn cproj(p: &str) -> String {
    p.bytes().map(|c| if c.is_ascii_alphanumeric() { c as char } else { '-' }).collect()
}
/// the lines of a log, @P the folder, each ending in a new line
fn log(lines: &[&str], p: &str) -> String {
    lines.iter().map(|l| l.replace("@P", p) + "\n").collect()
}
/// what is after "turns": in OUT
fn turns(o: &str) -> &str {
    o.split_once("\"turns\": ").map_or("", |x| x.1)
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        win(t)
    } else {
        unix(t)
    }
}

// a Claude transcript's messages (cu: a user's, ca: the assistant's, tu: a tool call on a file of PT)
fn cu(c: &str, ts: &str, x: &str) -> String {
    format!("{{\"parentUuid\":\"p\",\"isSidechain\":false,\"promptId\":\"i\",\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":{c}}},\"uuid\":\"u\",\"timestamp\":\"2026-11-13T{ts}\"{x}}}\n")
}
fn ca(c: &str, ts: &str) -> String {
    format!("{{\"parentUuid\":\"p\",\"isSidechain\":false,\"message\":{{\"content\":[{c}]}},\"type\":\"assistant\",\"uuid\":\"u\",\"timestamp\":\"2026-11-13T{ts}\"}}\n")
}
fn tu(n: &str, pt: &str, f: &str) -> String {
    format!("{{\"type\":\"tool_use\",\"id\":\"x\",\"name\":\"{n}\",\"input\":{{\"file_path\":\"{pt}/{f}\"}}}}")
}
fn fe(pt: &str, f: &str, tag: &str, e: &str) -> String {
    format!("{{\"path\": \"{pt}/{f}\", \"tag\": \"{tag}\", \"exists\": {e}}}")
}
/// the Claude turns' transcript both sections write (JP: the folder as JSON has it)
fn turns_log(jp: &str) -> String {
    let tu = |n: &str, f: &str| tu(n, jp, f);
    // (a shell command's result: the file it changed)
    let sed = format!(r#","toolUseResult":{{"stdout":"SECRET","bashEditDiff":{{"files":[{{"filePath":"{jp}/sed.txt","hunks":[{{"oldStart":1,"lines":["-a \"filePath\":\"no.txt\"","+b"]}}]}}],"moreFiles":0}}}}"#);
    [
        ca(&tu("Read", "old.txt"), "00:30:00.000Z"),
        cu(r#""<system-reminder>\nSECRET\n</system-reminder>\n  第一個  問題\n\n請看 \"q\" 和 \\ 這個""#, "01:00:00.500Z", ""),
        ca(&format!("{},{}", tu("Read", "a.txt"), tu("Edit", "b.txt")), "01:00:05.000Z"),
        cu(r#"[{"tool_use_id":"x","type":"tool_result","content":[{"type":"text","text":"SECRET"}]}]"#, "01:00:06.000Z", &sed),
        cu(r#""SECRET meta""#, "01:20:00.000Z", r#","isMeta":true"#),
        cu(r#""<command-name>/model</command-name>\n<command-message>model</command-message>""#, "01:25:00.000Z", ""),
        cu(r#"[{"type":"text","text":"[Request interrupted by user]"}]"#, "01:26:00.000Z", ""),
        cu(r#""<local-command-stdout>SECRET</local-command-stdout>""#, "01:27:00.000Z", ""),
        ca(&tu("Write", "c.txt"), "01:30:00.000Z"),
        cu(r#"[{"type":"image","source":{"type":"base64","data":"AAAA"}},{"type":"text","text":"<hc from=\"home/t1p\">一二三四五六七八九十一二三四五六七八九十一二三四五六七八九十</hc>"}]"#, "02:00:00.000+08:00", ""),
        ca(&format!("{},{},{}", tu("Edit", "a.txt"), tu("Write", "gone.txt"), tu("Read", "gone2.txt")), "02:00:10.000Z"),
        cu(r#""x""#, "03:00:00.000Z", ""),
        cu(r#"[{"type":"image","source":{"type":"base64","data":"AAAA"}}]"#, "03:30:00.000Z", ""),
        cu(r#""SECRET summary""#, "03:40:00.000Z", r#","isCompactSummary":true"#),
        cu(r#""<task-notification>\n<task-id>1</task-id>SECRET</task-notification>""#, "03:50:00.000Z", ""),
        cu(r#""line1\u0007\n\n\tline2\b   end 第一第二第三第四第五第六第七第八第九第十""#, "04:00:00.000Z", ""),
        ca(&tu("Read", "d.txt"), "04:00:30.000Z"),
    ]
    .concat()
}
/// a sub-agent: its own prompt is not a turn; its reads go to the main turn that started last at or before them
fn turns_sub(jp: &str) -> String {
    let r = |f: &str, ts: &str| format!("{{\"isSidechain\":true,\"agentId\":\"y\",\"message\":{{\"content\":[{}]}},\"type\":\"assistant\",\"timestamp\":\"2026-11-13T{ts}\"}}\n", tu("Read", jp, f));
    format!(
        "{{\"isSidechain\":true,\"agentId\":\"y\",\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":\"sub prompt\"}},\"timestamp\":\"2026-11-13T01:10:00.000Z\"}}\n{}{}{}",
        r("e.txt", "01:10:00.000Z"),
        r("g.txt", "02:30:00.000Z"),
        r("f.txt", "04:00:00.000Z")
    )
}
/// the turns kit says for that transcript (PT: the folder as kit writes it)
fn tts(pt: &str) -> [String; 4] {
    let fe = |f: &str, tag: &str, e: &str| fe(pt, f, tag, e);
    [
        format!("{{\"n\": 4, \"at\": \"2026-11-13T04:00:00Z\", \"text\": \"line1 line2 end 第一第二第三第四第五第六第七…\", \"files\": [{}, {}]}}", fe("d.txt", "read", "true"), fe("f.txt", "read", "true")),
        format!("{{\"n\": 2, \"at\": \"2026-11-12T18:00:00Z\", \"text\": \"hc home/t1p：一二三四五六七八九十一二三四五六七八…\", \"files\": [{}, {}, {}]}}", fe("g.txt", "read", "true"), fe("gone.txt", "write", "false"), fe("a.txt", "edit", "true")),
        format!(
            "{{\"n\": 1, \"at\": \"2026-11-13T01:00:00Z\", \"text\": \"第一個 問題 請看 \\\"q\\\" 和 \\\\ 這個\", \"files\": [{}, {}, {}, {}, {}]}}",
            fe("c.txt", "write", "true"),
            fe("e.txt", "read", "true"),
            fe("sed.txt", "edit", "false"),
            fe("b.txt", "edit", "true"),
            fe("a.txt", "read", "true")
        ),
        format!("{{\"n\": 0, \"at\": \"\", \"text\": \"\", \"files\": [{}]}}", fe("old.txt", "read", "true")),
    ]
}
const CODEX9: [&str; 8] = [
    r#"{"timestamp":"2026-11-13T05:00:00.000Z","type":"session_meta","payload":{"id":"c9","cwd":"@P"}}"#,
    r##"{"timestamp":"2026-11-13T05:00:00.100Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md SECRET"}]}}"##,
    r#"{"timestamp":"2026-11-13T05:00:00.200Z","type":"event_msg","payload":{"type":"user_message","message":"<environment_context>SECRET</environment_context>","kind":"environment_context"}}"#,
    r#"{"timestamp":"2026-11-13T05:00:01.000Z","type":"event_msg","payload":{"type":"user_message","message":"fix it","images":[]}}"#,
    r#"{"timestamp":"2026-11-13T05:00:01.001Z","type":"event_msg","payload":{"type":"item_completed","thread_id":"t","turn_id":"u","item":{"type":"UserMessage","id":"m","content":[{"type":"text","text":"fix it","text_elements":[]}]}}}"#,
    r#"{"timestamp":"2026-11-13T05:00:02.000Z","type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"*** Begin Patch\n*** Update File: a.txt\n+x\n*** End Patch\n","call_id":"c1"}}"#,
    r#"{"timestamp":"2026-11-13T05:10:00.000Z","type":"event_msg","payload":{"type":"item_completed","thread_id":"t","turn_id":"v","item":{"type":"UserMessage","id":"n","content":[{"type":"text","text":"再來\n一個","text_elements":[]}]}}}"#,
    r#"{"timestamp":"2026-11-13T05:10:01.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"FileChange","id":"e","changes":{"@P/g.txt":{"type":"add","content":"SECRET"}},"status":"completed"}}}"#,
];
const OMP11: [&str; 6] = [
    r#"{"type":"session","version":3,"id":"s11","timestamp":"2026-11-13T06:00:00.000Z","cwd":"@P"}"#,
    r#"{"type":"message","id":"1","parentId":null,"timestamp":"2026-11-13T06:00:01.000Z","message":{"role":"user","content":[{"type":"text","text":"看 a"}],"attribution":"user","timestamp":1}}"#,
    r#"{"type":"message","id":"2","parentId":"1","timestamp":"2026-11-13T06:00:02.000Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"1","name":"read","arguments":{"path":"a.txt"}},{"type":"toolCall","id":"2","name":"write","arguments":{"path":"w.txt"}}]}}"#,
    r#"{"type":"message","id":"3","parentId":"2","timestamp":"2026-11-13T06:00:03.000Z","message":{"role":"toolResult","toolName":"read","content":[{"type":"text","text":"SECRET"}]}}"#,
    r#"{"type":"message","id":"4","parentId":"3","timestamp":"2026-11-13T06:05:00.000Z","message":{"role":"user","content":"<hc from=\"pc\">ok</hc>","attribution":"user","timestamp":2}}"#,
    r#"{"type":"message","id":"5","parentId":"4","timestamp":"2026-11-13T06:05:01.000Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"3","name":"edit","arguments":{"path":"w.txt"}}]}}"#,
];
/// omp's log of 36 turns, each a write, then 55 edits (JP: the folder as JSON has it)
fn omp12(jp: &str) -> String {
    let mut x = format!("{{\"type\":\"session\",\"version\":3,\"id\":\"s12\",\"cwd\":\"{jp}\"}}\n");
    for i in 1..=36 {
        x += &format!("{{\"type\":\"message\",\"message\":{{\"role\":\"user\",\"content\":[{{\"type\":\"text\",\"text\":\"m{i}\"}}]}}}}\n{{\"type\":\"message\",\"message\":{{\"role\":\"assistant\",\"content\":[{{\"type\":\"toolCall\",\"id\":\"1\",\"name\":\"write\",\"arguments\":{{\"path\":\"f{i}.txt\"}}}}]}}}}\n");
    }
    for i in 1..=55 {
        x += &format!("{{\"type\":\"message\",\"message\":{{\"role\":\"assistant\",\"content\":[{{\"type\":\"toolCall\",\"id\":\"1\",\"name\":\"edit\",\"arguments\":{{\"path\":\"w{i}.txt\"}}}}]}}}}\n");
    }
    x
}
/// the byte count of the last N lines of FILE (tail -n N | wc -c)
fn tail_bytes(f: &str, n: usize) -> usize {
    let l: Vec<&str> = f.split_inclusive('\n').collect();
    l[l.len().saturating_sub(n)..].iter().map(|x| x.len()).sum()
}

/// kit files ARGS 2>/dev/null, kit used ARGS 2>/dev/null
fn kf(t: &Ctx, a: &[&str]) -> crate::ctx::Out {
    t.kit_out(&[&["files"], a].concat())
}
fn ku(t: &Ctx, a: &[&str]) -> crate::ctx::Out {
    t.kit_out(&[&["used"], a].concat())
}

fn unix(t: &mut Ctx) {
    let d = t.dir();
    t.set_home("home8");
    let h8 = t.home();
    let pf = d.join("filesproj");
    std::fs::create_dir_all(pf.join("sub")).unwrap();
    let p = s(&pf);
    for f in ["a.txt", "b.txt", "sub/c.txt", "nb.ipynb", "api.txt", "r1.txt", "d.txt"] {
        t.w(&pf.join(f), "x\n");
    }
    let me = std::process::id().to_string();
    let sid8 = "0a1b2c3d-8888-4444-3333-444455556666";
    let pd8 = h8.join(".claude/projects").join(cproj(&p));
    let ts8 = s(&pd8.join(format!("{sid8}.jsonl")));
    t.w(&h8.join(format!(".claude/sessions/{me}.json")), format!("{{\"pid\":{me},\"sessionId\":\"{sid8}\",\"cwd\":\"{p}\"}}\n"));
    t.w(
        Path::new(&ts8),
        log(
            &[
                r#"{"parentUuid":null,"isSidechain":false,"type":"assistant","message":{"content":[{"type":"text","text":"look"},{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"@P/a.txt"}},{"type":"tool_use","id":"t2","name":"Edit","input":{"replace_all":false,"file_path":"@P/b.txt","old_string":"\"file_path\":\"/evil\"","new_string":"SECRET"}},{"type":"tool_use","id":"t3","name":"NotebookEdit","input":{"notebook_path":"@P/nb.ipynb","new_source":"x"}}]},"uuid":"u1","timestamp":"2026-11-13T01:00:00.000Z"}"#,
                r#"{"type":"api-request","messages":[{"type":"assistant","content":[{"type":"tool_use","id":"t1","name":"Write","input":{"file_path":"@P/api.txt"}}]}]}"#,
                r#"{"parentUuid":"u1","type":"user","message":{"content":[{"tool_use_id":"t1","type":"tool_result","content":"SECRET"}]},"timestamp":"2026-11-13T01:00:01.000Z"}"#,
                r#"{"parentUuid":"u1","isSidechain":false,"type":"assistant","message":{"content":[{"type":"tool_use","id":"t4","name":"Write","input":{"file_path":"sub/c.txt","content":"SECRET"}},{"type":"tool_use","id":"t5","name":"Read","input":{"file_path":"@P/gone.txt"}},{"type":"tool_use","id":"t6","name":"Write","input":{"file_path":"@P/made.txt","content":"x"}},{"type":"tool_use","id":"t7","name":"Bash","input":{"command":"cat @P/d.txt"}}]},"uuid":"u2","timestamp":"2026-11-13T03:00:00.000Z"}"#,
            ],
            &p,
        ),
    );
    // a sub-agent read b.txt at 02:00: after the edit at 01:00, before the writes at 03:00 (its keys in another order, as a gateway may send them)
    t.w(
        &pd8.join(sid8).join("subagents/agent-x.jsonl"),
        log(&[r#"{"parentUuid":null,"isSidechain":true,"agentId":"x","message":{"content":[{"id":"s1","input":{"file_path":"@P/b.txt"},"name":"Read","type":"tool_use"}]},"type":"assistant","uuid":"s1","timestamp":"2026-11-13T02:00:00.000Z"}"#], &p),
    );
    let fl = format!("{}, {}, {}, {}, {}", fe(&p, "made.txt", "write", "false"), fe(&p, "sub/c.txt", "write", "true"), fe(&p, "b.txt", "edit", "true"), fe(&p, "nb.ipynb", "edit", "true"), fe(&p, "a.txt", "read", "true"));
    let t0 = format!("\"turns\": [{{\"n\": 0, \"at\": \"\", \"text\": \"\", \"files\": [{fl}]}}]");
    let o = kf(t, &["--pid", &me, "--tool", "claude", "--dir", &p, "--json"]);
    t.check(
        "files (claude): newest first, one per path, a sub-agent's later read keeps the edit tag; a relative path under the folder; Read/Edit/NotebookEdit/Write",
        o.rc == 0 && o.text() == format!("{{\"tool\": \"claude\", \"log\": \"{ts8}\", \"dir\": \"{p}\", \"files\": [{fl}], {t0}}}"),
        &[&o],
    );
    t.check(
        "files (claude): api-request records skipped, a read that is gone dropped, a write that is gone kept, no content shown",
        !["api.txt", "gone.txt", "SECRET", "evil"].iter().any(|x| o.has(x)),
        &[&o],
    );
    let o = t.kit(&["files", "--pid", &me, "--tool", "claude", "--dir", &p]);
    t.check(
        "files: without --json a plain list (path, tag)",
        o.lines().next() == Some(&format!("{p}/made.txt  write（已經不在）")) && o.lines().nth(4) == Some(&format!("{p}/a.txt  read")),
        &[&o],
    );
    // --git: what git status shows too (after the log's, not already listed, only files that are there; a rename: its new name)
    t.git(&pf, &["init", "-q"]);
    t.git(&pf, &["add", "-A"]);
    t.git(&pf, &["-c", "user.name=a", "-c", "user.email=a@a", "commit", "-qm", "x"]);
    t.git(&pf, &["mv", "r1.txt", "r2.txt"]);
    std::fs::remove_file(pf.join("d.txt")).unwrap();
    t.w(&pf.join("b.txt"), "x\ny\n");
    t.w(&pf.join("g.txt"), "n\n");
    let o = kf(t, &["--pid", "1", "--tool", "codex", "--dir", &format!("{p}/sub"), "--git", "--json"]);
    t.check(
        "files --git: git status's files (paths from the repo's top, not the folder), a rename's new name, nothing gone; no log: a note",
        o.text() == format!("{{\"tool\": \"codex\", \"log\": \"\", \"dir\": \"{p}/sub\", \"files\": [{}, {}, {}], \"turns\": [], \"note\": \"找不到這個資料夾的 Codex 對話紀錄（~/.codex/sessions）\"}}", fe(&p, "b.txt", "git", "true"), fe(&p, "r2.txt", "git", "true"), fe(&p, "g.txt", "git", "true")),
        &[&o],
    );
    let o = kf(t, &["--pid", &me, "--tool", "claude", "--dir", &p, "--git", "--json"]);
    t.check(
        "files --git: listed by the log first",
        o.text() == format!("{{\"tool\": \"claude\", \"log\": \"{ts8}\", \"dir\": \"{p}\", \"files\": [{fl}, {}, {}], {t0}}}", fe(&p, "r2.txt", "git", "true"), fe(&p, "g.txt", "git", "true")),
        &[&o],
    );
    let ds = s(&d);
    let o = kf(t, &["--pid", "1", "--tool", "claude", "--dir", &ds, "--git", "--json"]);
    t.check(
        "files --git: not a git repo -> nothing added; no log -> [] and a note (not an error)",
        o.text() == format!("{{\"tool\": \"claude\", \"log\": \"\", \"dir\": \"{ds}\", \"files\": [], \"turns\": [], \"note\": \"找不到這個 Claude 的對話紀錄（~/.claude/projects）\"}}"),
        &[&o],
    );
    let (o, o2) = (kf(t, &["--pid", "1", "--tool", "vim", "--dir", &p, "--json"]), kf(t, &["--pid", "1", "--dir", &p, "--json"]));
    t.check(
        "files: an agent kit does not know -> a note",
        o.text() == format!("{{\"tool\": \"vim\", \"log\": \"\", \"dir\": \"{p}\", \"files\": [], \"turns\": [], \"note\": \"不認得這種 agent：vim（只認得 claude、codex、omp）\"}}") && o2.has("\"files\": [], \"turns\": [], \"note\": \"看不出是哪種 agent"),
        &[&o, &o2],
    );
    let (o, err) = kit_err(t, &["files", "--json"]);
    let (o2, o3) = (t.kit_out(&["files", "--pid"]), t.kit_out(&["files", "--pid", "1", "--what", "--json"]));
    t.check(
        "files: wrong arguments -> exit 1, error usage on stdout with --json, the words on stderr",
        o.rc == 1
            && o.text() == "{\"error\": {\"code\": \"usage\", \"message\": \"用法：kit files --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--git] [--json]\"}}"
            && err.contains("用法：kit files")
            && o2.rc == 1
            && o2.text().is_empty()
            && o3.rc == 1
            && o3.has("\"code\": \"usage\""),
        &[&o, &err, &o2, &o3],
    );
    // Codex: what its patches changed (FileChange items, patch_apply events, apply_patch text in its tool calls)
    let ro8 = s(&h8.join(".codex/sessions/2026/11/13/rollout-2026-11-13T01-00-00-c8.jsonl"));
    t.w(
        Path::new(&ro8),
        log(
            &[
                r#"{"timestamp":"t","type":"session_meta","payload":{"id":"c8","cwd":"@P"}}"#,
                r#"{"type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"*** Begin Patch\n*** Update File: a.txt\n@@\n-x\n+SECRET\n*** End Patch\n","call_id":"c1"}}"#,
                r#"{"type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"{\"command\":[\"apply_patch\",\"*** Begin Patch\\n*** Add File: @P/new.txt\\n+x\\n*** Update File: sub/c.txt\\n*** Move to: sub/c2.txt\\n*** End Patch\\n\"]}","call_id":"c2"}}"#,
                r#"{"type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"{\"cmd\":\"cat @P/b.txt\"}","call_id":"c3"}}"#,
                r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"FileChange","id":"e1","changes":{"@P/nb.ipynb":{"type":"update","unified_diff":"\"x\":{\"type\":\"add\"} SECRET","move_path":null},"@P/g.txt":{"type":"add","content":"SECRET"}},"status":"completed"}}}"#,
                r#"{"type":"event_msg","payload":{"type":"patch_apply_end","call_id":"c4","changes":{"@P/d.txt":{"delete":{"content":"SECRET"}}}}}"#,
            ],
            &p,
        ),
    );
    let cxf = [
        fe(&p, "d.txt", "edit", "false"),
        fe(&p, "g.txt", "write", "true"),
        fe(&p, "nb.ipynb", "edit", "true"),
        fe(&p, "sub/c2.txt", "edit", "false"),
        fe(&p, "sub/c.txt", "edit", "true"),
        fe(&p, "new.txt", "write", "false"),
        fe(&p, "a.txt", "edit", "true"),
    ]
    .join(", ");
    let o = kf(t, &["--pid", "1", "--tool", "codex", "--dir", &p, "--json"]);
    t.check(
        "files (codex): what its patches changed (added: write), relative paths under the folder, renamed, deleted; no reads, no content",
        o.text() == format!("{{\"tool\": \"codex\", \"log\": \"{ro8}\", \"dir\": \"{p}\", \"files\": [{cxf}], \"turns\": [{{\"n\": 0, \"at\": \"\", \"text\": \"\", \"files\": [{cxf}]}}]}}"),
        &[&o],
    );
    let n = tail_bytes(&t.read(Path::new(&ro8)), 1);
    t.env("KIT_CTX_TAIL", (n + 5).to_string());
    let o = kf(t, &["--pid", "1", "--tool", "codex", "--dir", &p, "--json"]);
    t.unenv("KIT_CTX_TAIL");
    let dd = fe(&p, "d.txt", "edit", "false");
    t.check(
        "files: only the end of a long log (KIT_CTX_TAIL), its first cut line skipped",
        o.text() == format!("{{\"tool\": \"codex\", \"log\": \"{ro8}\", \"dir\": \"{p}\", \"files\": [{dd}], \"turns\": [{{\"n\": 0, \"at\": \"\", \"text\": \"\", \"files\": [{dd}]}}]}}"),
        &[&o],
    );
    // omp: its read / edit / write calls (a read's :LINES off; skill:// is not a file; hashline edits name the file in the input)
    let oz = h8.join(".omp/agent/sessions/z");
    let os8 = s(&oz.join("s8.jsonl"));
    t.w(
        Path::new(&os8),
        log(
            &[
                r#"{"type":"session","version":3,"id":"s8","cwd":"@P"}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"toolCall","id":"1","name":"read","arguments":{"path":"@P/a.txt:10-20,30-","i":"r"}},{"type":"toolCall","id":"2","name":"read","arguments":{"path":"skill://x"}},{"type":"toolCall","id":"3","name":"write","arguments":{"i":"w","path":"sub/w.txt","content":"SECRET"}},{"type":"toolCall","id":"4","name":"bash","arguments":{"command":"cat @P/d.txt"}}]}}"#,
                r##"{"type":"message","message":{"role":"toolResult","toolName":"read","content":[{"type":"text","text":"[@P/r2.txt#AAAA]\nSECRET"}]}}"##,
                r##"{"type":"message","message":{"role":"assistant","content":[{"type":"toolCall","id":"5","name":"edit","arguments":{"i":"e","input":"[@P/b.txt#F86E]\nPUT >1:\n+SECRET\n"}},{"type":"toolCall","id":"6","name":"edit","arguments":{"path":"sub/c.txt","oldText":"a","newText":"SECRET"}}]}}"##,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"toolCall","id":"7","name":"write","arguments":{"path":"C:\\Work\\X.txt","content":"x"}},{"type":"toolCall","id":"8","name":"edit","arguments":{"path":"c:/work/x.txt"}}]}}"#,
            ],
            &p,
        ),
    );
    let omf = [
        "{\"path\": \"c:/work/x.txt\", \"tag\": \"edit\", \"exists\": false}".to_string(),
        fe(&p, "sub/c.txt", "edit", "true"),
        fe(&p, "b.txt", "edit", "true"),
        fe(&p, "sub/w.txt", "write", "false"),
        fe(&p, "a.txt", "read", "true"),
    ]
    .join(", ");
    let o = kf(t, &["--pid", "1", "--tool", "pi", "--dir", &p, "--json"]);
    t.check(
        "files (omp): its read/edit/write calls; a drive-letter path with / and compared ignoring case",
        o.text() == format!("{{\"tool\": \"omp\", \"log\": \"{os8}\", \"dir\": \"{p}\", \"files\": [{omf}], \"turns\": [{{\"n\": 0, \"at\": \"\", \"text\": \"\", \"files\": [{omf}]}}]}}"),
        &[&o],
    );
    std::fs::create_dir_all(pf.join("many")).unwrap();
    let mut x = format!("{{\"type\":\"session\",\"version\":3,\"id\":\"s9\",\"cwd\":\"{p}/many\"}}\n");
    for i in 1..=250 {
        x += &format!("{{\"type\":\"message\",\"message\":{{\"role\":\"assistant\",\"content\":[{{\"type\":\"toolCall\",\"id\":\"{i}\",\"name\":\"write\",\"arguments\":{{\"path\":\"f{i}.txt\"}}}}]}}}}\n");
    }
    t.w(&oz.join("s9.jsonl"), x);
    let o = kf(t, &["--pid", "1", "--tool", "omp", "--dir", &format!("{p}/many"), "--json"]);
    let head = o.text().split(", \"turns\"").next().unwrap_or("");
    t.check(
        "files: at most 200, the newest",
        head.matches("\"tag\"").count() == 200 && o.has(&format!("\"files\": [{{\"path\": \"{p}/many/f250.txt\"")) && o.has("f51.txt") && !o.has("/f50.txt"),
        &[&o],
    );
    t.w(&pf.join("odd/q\"u\\o é.txt"), "x");
    t.w(&oz.join("s10.jsonl"), format!("{{\"type\":\"session\",\"version\":3,\"id\":\"s10\",\"cwd\":\"{p}/odd\"}}\n{}\n", r#"{"type":"message","message":{"role":"assistant","content":[{"type":"toolCall","id":"1","name":"edit","arguments":{"path":"q\"u\\o é.txt"}}]}}"#));
    let o = kf(t, &["--pid", "1", "--tool", "omp", "--dir", &format!("{p}/odd"), "--json"]);
    let f0 = J::parse(o.text()).and_then(|j| j.at(&["files", "0", "path"]).and_then(J::str).map(String::from));
    t.check("files: a path with a quote, a backslash, not ASCII: valid JSON, the path as it is", f0.as_deref() == Some(&format!("{p}/odd/q\"u\\o é.txt")), &[&o]);
    // turns: what was touched after each message the person sent (Claude: the main transcript's; its sub-agents' by time)
    let ptd = pf.join("turns");
    for f in ["a", "b", "c", "d", "e", "f", "g", "old"] {
        t.w(&ptd.join(format!("{f}.txt")), "x\n");
    }
    let pt = s(&ptd);
    let sid9 = "0a1b2c3d-9999-4444-3333-444455556666";
    let pd9 = h8.join(".claude/projects").join(cproj(&pt));
    let ts9 = pd9.join(format!("{sid9}.jsonl"));
    t.w(&h8.join(".claude/sessions/4242.json"), format!("{{\"pid\":4242,\"sessionId\":\"{sid9}\",\"cwd\":\"{pt}\"}}\n"));
    t.w(&ts9, turns_log(&pt));
    t.w(&pd9.join(sid9).join("subagents/agent-y.jsonl"), turns_sub(&pt));
    let [tt4, tt2, tt1, tt0] = tts(&pt);
    let o = kf(t, &["--pid", "4242", "--tool", "claude", "--dir", &pt, "--json"]);
    t.check(
        "files turns (claude): newest first, n 0 (before the first message read) last; a file in two turns in both; a turn without files left out",
        turns(o.text()) == format!("[{tt4}, {tt2}, {tt1}, {tt0}]}}"),
        &[&o],
    );
    t.check(
        "files turns (claude): tool results, isMeta, isCompactSummary, commands, interrupts, task notifications, images alone, a sub-agent's prompt: not turns",
        !["SECRET", "\"n\": 5", "sub prompt", "model", "Request"].iter().any(|x| o.has(x)),
        &[&o],
    );
    let texts = J::parse(o.text()).map(|j| j.get("turns").map(|t| t.arr().iter().map(|x| x.get("text").and_then(J::str).unwrap_or("").to_string()).collect::<Vec<_>>().join("|")).unwrap_or_default());
    t.check(
        "files turns: text: system-reminder skipped, white space one space, control characters out, <hc from> -> hc X：, 30 characters (+ …), valid JSON",
        texts.as_deref() == Some("line1 line2 end 第一第二第三第四第五第六第七…|hc home/t1p：一二三四五六七八九十一二三四五六七八…|第一個 問題 請看 \"q\" 和 \\ 這個|"),
        &[&o],
    );
    let n9 = tail_bytes(&t.read(&ts9), 7);
    t.env("KIT_CTX_TAIL", (n9 + 5).to_string());
    let o = kf(t, &["--pid", "4242", "--tool", "claude", "--dir", &pt, "--json"]);
    t.unenv("KIT_CTX_TAIL");
    let fe9 = |f: &str, tag: &str, e: &str| fe(&pt, f, tag, e);
    t.check(
        "files turns: only the end of the log read: n counted from the first message read, what came before it n 0",
        turns(o.text())
            == format!(
                "[{}, {{\"n\": 0, \"at\": \"\", \"text\": \"\", \"files\": [{}, {}, {}, {}]}}]}}",
                tt4.replace("\"n\": 4", "\"n\": 2"),
                fe9("g.txt", "read", "true"),
                fe9("gone.txt", "write", "false"),
                fe9("a.txt", "edit", "true"),
                fe9("e.txt", "read", "true")
            ),
        &[&o],
    );
    // Codex: user_message events and UserMessage items (one turn when a version writes both); omp: its user messages
    let cx = format!("{p}/cx");
    std::fs::create_dir_all(&cx).unwrap();
    t.w(&h8.join(".codex/sessions/2026/11/13/rollout-2026-11-13T05-00-00-c9.jsonl"), log(&CODEX9, &cx));
    let o = kf(t, &["--pid", "1", "--tool", "codex", "--dir", &cx, "--json"]);
    t.check(
        "files turns (codex): user_message events and UserMessage items, the same message written both ways one turn; not its instructions or environment",
        turns(o.text()) == format!("[{{\"n\": 2, \"at\": \"2026-11-13T05:10:00Z\", \"text\": \"再來 一個\", \"files\": [{{\"path\": \"{cx}/g.txt\", \"tag\": \"write\", \"exists\": false}}]}}, {{\"n\": 1, \"at\": \"2026-11-13T05:00:01Z\", \"text\": \"fix it\", \"files\": [{{\"path\": \"{cx}/a.txt\", \"tag\": \"edit\", \"exists\": false}}]}}]}}"),
        &[&o],
    );
    let om = format!("{p}/om");
    std::fs::create_dir_all(&om).unwrap();
    t.w(&oz.join("s11.jsonl"), log(&OMP11, &om));
    let o = kf(t, &["--pid", "1", "--tool", "omp", "--dir", &om, "--json"]);
    t.check(
        "files turns (omp): its user messages (text items or a string)",
        turns(o.text()) == format!("[{{\"n\": 2, \"at\": \"2026-11-13T06:05:00Z\", \"text\": \"hc pc：ok\", \"files\": [{{\"path\": \"{om}/w.txt\", \"tag\": \"edit\", \"exists\": false}}]}}, {{\"n\": 1, \"at\": \"2026-11-13T06:00:01Z\", \"text\": \"看 a\", \"files\": [{{\"path\": \"{om}/w.txt\", \"tag\": \"write\", \"exists\": false}}]}}]}}"),
        &[&o],
    );
    let mt = format!("{p}/mt");
    std::fs::create_dir_all(&mt).unwrap();
    t.w(&oz.join("s12.jsonl"), omp12(&mt));
    let o = kf(t, &["--pid", "1", "--tool", "omp", "--dir", &mt, "--json"]);
    let got = J::parse(o.text()).and_then(|j| {
        let tt = j.get("turns")?.arr();
        let (a, z) = (tt.first()?, tt.last()?);
        let fs = a.get("files")?.arr();
        let base = |f: &J| f.get("path").and_then(J::str).and_then(|p| p.rsplit_once('/')).map(|x| x.1.to_string()).unwrap_or_default();
        let num = |x: &J| x.get("n").map(J::compact).unwrap_or_default();
        Some(format!(
            "{} {} {} {} {} {} {} {}",
            tt.len(),
            num(a),
            num(z),
            fs.len(),
            base(fs.first()?),
            base(fs.last()?),
            if a.get("at").and_then(J::str) == Some("") { "True" } else { "False" },
            tt.get(1)?.get("text").and_then(J::str)?
        ))
    });
    t.check("files turns: at most 30 turns (the newest), 50 files each (the newest); no time in the log: at \"\"", got.as_deref() == Some("30 36 7 50 w55.txt w6.txt True m35"), &[&o]);

    // ---------- kit used: the skills and MCP servers a conversation used (how many times, the last turn) ----------
    let pu = format!("{p}/used");
    std::fs::create_dir_all(&pu).unwrap();
    let sidu = "0a1b2c3d-7777-4444-3333-444455556666";
    let pdu = h8.join(".claude/projects").join(cproj(&pu));
    let tsu = s(&pdu.join(format!("{sidu}.jsonl")));
    t.w(&h8.join(".claude/sessions/5151.json"), format!("{{\"pid\":5151,\"sessionId\":\"{sidu}\",\"cwd\":\"{pu}\"}}\n"));
    let mu = |n: &str| format!("{{\"type\":\"tool_use\",\"id\":\"x\",\"name\":\"mcp__{n}\",\"input\":{{}}}}");
    t.w(
        Path::new(&tsu),
        [
            cu(r#""幫我看""#, "01:00:00.000Z", ""),
            cu(r#"[{"type":"text","text":"Base directory for this skill: /h/.claude/skills/brainstorming\n\n# B\nSECRET"}]"#, "01:00:01.000Z", r#","isMeta":true,"sourceToolUseID":"t""#),
            ca(&format!("{},{}", mu("kit-ping__ping"), mu("plugin_x_srv__go")), "01:00:02.000Z"),
            cu(r#""說明裡寫 Base directory for this skill: /evil/skills/fake 和 \"name\":\"mcp__evil__x\"""#, "02:00:00.000Z", ""),
            format!("{{\"type\":\"api-request\",\"messages\":[{{\"type\":\"assistant\",\"content\":[{}]}}]}}\n", mu("api__x")),
            r#"{"type":"attachment","attachment":{"tools":[{"name":"mcp__listed__x"}]},"timestamp":"2026-11-13T02:00:01.000Z"}"#.to_string() + "\n",
            ca(&mu("kit-ping__ping"), "02:00:02.000Z"),
        ]
        .concat(),
    );
    t.w(
        &pdu.join(sidu).join("subagents/agent-z.jsonl"),
        r#"{"isSidechain":true,"agentId":"z","type":"user","message":{"role":"user","content":[{"type":"text","text":"Base directory for this skill: /h/.claude/plugins/cache/kit/pt/1.0/skills/pt-review\n\nx"}]},"isMeta":true,"timestamp":"2026-11-13T01:30:00.000Z"}"#.to_string() + "\n",
    );
    let srcu = d.join("srcu");
    t.w(&srcu.join("plugins/pt/.claude-plugin/plugin.json"), "{\"name\":\"pt\"}\n");
    t.w(&srcu.join("plugins/pt/skills/pt-review/SKILL.md"), "---\nname: pt-review\ndescription: r\n---\nx\n");
    t.kit(&["init", &s(&srcu)]);
    let o = ku(t, &["--pid", "5151", "--tool", "claude", "--dir", &pu, "--json"]);
    t.check(
        "used (claude): skills it loaded (also a sub-agent's: the turn it ran in), a plugin's skill names its plugin; MCP servers by their calls; the last turn; newest first",
        o.rc == 0 && o.text() == format!("{{\"tool\": \"claude\", \"log\": \"{tsu}\", \"dir\": \"{pu}\", \"turn\": 2, \"skills\": [{{\"name\": \"pt-review\", \"plugin\": \"pt\", \"count\": 1, \"turn\": 1}}, {{\"name\": \"brainstorming\", \"count\": 1, \"turn\": 1}}], \"mcp\": [{{\"name\": \"kit-ping\", \"count\": 2, \"turn\": 2}}, {{\"name\": \"plugin_x_srv\", \"count\": 1, \"turn\": 1}}]}}"),
        &[&o],
    );
    t.check("used (claude): a message that only quotes them, api-request records, a tool list: not uses", !["fake", "evil", "api", "listed", "SECRET"].iter().any(|x| o.has(x)), &[&o]);
    let o = t.kit(&["used", "--pid", "5151", "--tool", "claude", "--dir", &pu]);
    t.check(
        "used: without --json a plain list, the last used first",
        o.lines().next() == Some("MCP kit-ping  2 次，第 2 輪") && o.lines().nth(1) == Some("skill pt-review（外掛 pt）  1 次，第 1 輪"),
        &[&o],
    );
    let cu_ = format!("{p}/cu");
    std::fs::create_dir_all(&cu_).unwrap();
    let rou = s(&h8.join(".codex/sessions/2026/11/13/rollout-2026-11-13T07-00-00-cu.jsonl"));
    t.w(
        Path::new(&rou),
        log(
            &[
                r#"{"timestamp":"2026-11-13T07:00:00.000Z","type":"session_meta","payload":{"id":"cu","cwd":"@P"}}"#,
                r#"{"timestamp":"2026-11-13T07:00:01.000Z","type":"event_msg","payload":{"type":"user_message","message":"看一下","images":[]}}"#,
                r#"{"type":"response_item","payload":{"type":"custom_tool_call","name":"exec","input":"const r = await tools.exec_command({cmd:\"cat /h/.codex/plugins/cache/kit/pt/1.0/skills/pt-review/SKILL.md; wc -l /h/.codex/plugins/cache/kit/pt/1.0/skills/pt-review/SKILL.md\"});","call_id":"c1"}}"#,
                r#"{"type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"{\"cmd\":\"sed -n 1,80p /h/.agents/skills/foo/SKILL.md\"}","call_id":"c2"}}"#,
                r#"{"type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"*** Begin Patch\n*** Update File: /h/.agents/skills/bar/SKILL.md\n+x\n*** End Patch\n","call_id":"c3"}}"#,
                r#"{"type":"event_msg","payload":{"type":"item_started","item":{"type":"McpToolCall","id":"m0","server":"kit-ping","tool":"ping","arguments":{}}}}"#,
                r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"McpToolCall","id":"m1","server":"kit-ping","tool":"ping","arguments":{},"status":"completed"}}}"#,
                r#"{"type":"event_msg","payload":{"type":"mcp_tool_call_end","call_id":"m2","invocation":{"server":"old-srv","tool":"t","arguments":{}},"result":{}}}"#,
                r#"{"timestamp":"2026-11-13T07:10:00.000Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","id":"n","content":[{"type":"text","text":"再一次","text_elements":[]}]}}}"#,
                r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"McpToolCall","id":"m3","server":"kit-ping","tool":"ping","arguments":{},"status":"failed"}}}"#,
            ],
            &cu_,
        ),
    );
    let o = ku(t, &["--pid", "1", "--tool", "codex", "--dir", &cu_, "--json"]);
    t.check(
        "used (codex): .../skills/<name>/SKILL.md in its tool calls (once a call; a patch is not a use), McpToolCall items and mcp_tool_call_end events",
        o.text() == format!("{{\"tool\": \"codex\", \"log\": \"{rou}\", \"dir\": \"{cu_}\", \"turn\": 2, \"skills\": [{{\"name\": \"foo\", \"count\": 1, \"turn\": 1}}, {{\"name\": \"pt-review\", \"plugin\": \"pt\", \"count\": 1, \"turn\": 1}}], \"mcp\": [{{\"name\": \"kit-ping\", \"count\": 2, \"turn\": 2}}, {{\"name\": \"old-srv\", \"count\": 1, \"turn\": 1}}]}}"),
        &[&o],
    );
    let ou = format!("{p}/ou");
    t.w(&Path::new(&ou).join(".mcp.json"), "{\"mcpServers\":{\"kit-ping\":{\"command\":\"x\"},\"my.srv\":{\"command\":\"y\"}}}\n");
    let osu = s(&oz.join("s13.jsonl"));
    t.w(
        Path::new(&osu),
        log(
            &[
                r#"{"type":"session","version":3,"id":"s13","cwd":"@P"}"#,
                r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"一"}]}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"toolCall","id":"1","name":"read","arguments":{"path":"skill://foo"}},{"type":"toolCall","id":"2","name":"read","arguments":{"path":"skill://foo/ref.md"}},{"type":"toolCall","id":"3","name":"read","arguments":{"path":"/h/.agents/skills/bar/SKILL.md:1-5"}}]}}"#,
                r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"二"}]}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"toolCall","id":"4","name":"read","arguments":{"path":"xd://mcp__kit_ping_ping"}},{"type":"toolCall","id":"5","name":"write","arguments":{"path":"xd://mcp__kit_ping_ping","content":"{}"}},{"type":"toolCall","id":"6","name":"mcp__my_srv_do_it","arguments":{}},{"type":"toolCall","id":"7","name":"mcp__other_tool","arguments":{}}]}}"#,
            ],
            &ou,
        ),
    );
    let o = ku(t, &["--pid", "1", "--tool", "omp", "--dir", &ou, "--json"]);
    t.check(
        "used (omp): reads of skill://<name> and .../skills/<name>/SKILL.md; mcp__ calls (by name or written to xd://) matched to its MCP servers",
        o.text() == format!("{{\"tool\": \"omp\", \"log\": \"{osu}\", \"dir\": \"{ou}\", \"turn\": 2, \"skills\": [{{\"name\": \"bar\", \"count\": 1, \"turn\": 1}}, {{\"name\": \"foo\", \"count\": 2, \"turn\": 1}}], \"mcp\": [{{\"name\": \"other\", \"count\": 1, \"turn\": 2}}, {{\"name\": \"my.srv\", \"count\": 1, \"turn\": 2}}, {{\"name\": \"kit-ping\", \"count\": 1, \"turn\": 2}}]}}"),
        &[&o],
    );
    let (o, o2) = (ku(t, &["--pid", "1", "--tool", "claude", "--dir", &ds, "--json"]), t.kit(&["used", "--pid", "1", "--tool", "omp", "--dir", &mt]));
    t.check(
        "used: no log -> a note; nothing used -> says so",
        o.text() == format!("{{\"tool\": \"claude\", \"log\": \"\", \"dir\": \"{ds}\", \"turn\": 0, \"skills\": [], \"mcp\": [], \"note\": \"找不到這個 Claude 的對話紀錄（~/.claude/projects）\"}}") && o2.text() == "kit: 這次對話還沒用到 skill 或 MCP",
        &[&o, &o2],
    );
    let o = t.kit_out(&["used", "--json"]);
    t.check(
        "used: wrong arguments -> exit 1, error usage",
        o.rc == 1 && o.text() == "{\"error\": {\"code\": \"usage\", \"message\": \"用法：kit used --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--json]\"}}",
        &[&o],
    );
    // ---------- kit show mcp: how a server is reached (names only of what may be secret), the tools this conversation has of it ----------
    t.w(&srcu.join("mcp/kit-ping.yaml"), "description: a ping\ncommand: python3\nargs: [\"${HOME}/p.py\"]\nenv:\n  PING_TOKEN: ${PING_TOKEN}\n  PLAIN: v4lue\n");
    let sids = "0a1b2c3d-6666-4444-3333-444455556666";
    t.w(&h8.join(".claude/sessions/5152.json"), format!("{{\"pid\":5152,\"sessionId\":\"{sids}\",\"cwd\":\"{pu}\"}}\n"));
    t.w(
        &pdu.join(format!("{sids}.jsonl")),
        [
            r#"{"type":"attachment","attachment":{"type":"deferred_tools_delta","addedNames":["mcp__kit-ping__before"],"removedNames":[]}}"#,
            r#"{"type":"system","subtype":"compact_boundary","content":"Conversation compacted"}"#,
            r#"{"type":"attachment","attachment":{"type":"deferred_tools_delta","addedNames":["WebSearch","mcp__kit-ping__ping","mcp__plugin_kit-mcp-ab12_kit-ping__pong","mcp__other__x"],"removedNames":[]}}"#,
            r#"{"type":"attachment","attachment":{"type":"deferred_tools_record","entries":[{"name":"mcp__kit-ping__ping","description":"says \"pong\"\nback"}]}}"#,
            "",
        ]
        .join("\n"),
    );
    let (o, o2, o3) = (t.kit_out(&["show", "mcp", "kit-ping", "--pid", "5152", "--tool", "claude", "--json"]), t.kit_out(&["show", "mcp", "../mcp/kit-ping"]), t.kit_out(&["show", "rule", "x"]));
    t.check(
        "show mcp: its command, variables by name only, the tools since the last summary with what is known of them; not the kit's -> says so; another kind -> usage",
        o.text() == "{\"name\": \"kit-ping\", \"in_kit\": true, \"description\": \"a ping\", \"command\": \"python3\", \"url\": \"\", \"args\": [\"${HOME}/p.py\"], \"env\": [\"PING_TOKEN\", \"PLAIN\"], \"headers\": [], \"tools\": [{\"name\": \"ping\", \"description\": \"says \\\"pong\\\" back\"}, {\"name\": \"pong\", \"description\": \"\"}], \"note\": \"\"}"
            && o2.text() == "{\"name\": \"../mcp/kit-ping\", \"in_kit\": false, \"tools\": null, \"note\": \"\"}"
            && o3.rc == 1
            && o3.has("\"usage\""),
        &[&o, &o2, &o3],
    );
}

fn win(t: &mut Ctx) {
    let js = |x: &str| x.replace('\\', "\\\\");
    t.set_home("home8");
    let h = t.home();
    let pf = t.dir().join("filesproj");
    std::fs::create_dir_all(pf.join("sub")).unwrap();
    let p = s(&pf);
    let (pfs, jpf) = (p.replace('\\', "/"), js(&p)); // kit files writes a path with a drive letter with /
    for f in ["a.txt", "b.txt", "sub/c.txt", "nb.ipynb", "api.txt", "r1.txt", "d.txt"] {
        t.w(&pf.join(f), "x\n");
    }
    let me = std::process::id().to_string();
    let sid8 = "0a1b2c3d-8888-4444-3333-444455556666";
    let pd8 = h.join(".claude/projects").join(cproj(&p));
    t.w(&h.join(format!(".claude/sessions/{me}.json")), format!("{{\"pid\":{me},\"sessionId\":\"{sid8}\",\"cwd\":\"{jpf}\"}}\n"));
    t.w(
        &pd8.join(format!("{sid8}.jsonl")),
        log(
            &[
                r#"{"parentUuid":null,"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"@P/a.txt"}},{"type":"tool_use","id":"t2","name":"Edit","input":{"replace_all":false,"file_path":"@P/b.txt","old_string":"\"file_path\":\"/evil\"","new_string":"SECRET"}},{"type":"tool_use","id":"t3","name":"NotebookEdit","input":{"notebook_path":"@P/nb.ipynb"}}]},"uuid":"u1","timestamp":"2026-11-13T01:00:00.000Z"}"#,
                r#"{"type":"api-request","messages":[{"type":"assistant","content":[{"type":"tool_use","id":"t1","name":"Write","input":{"file_path":"@P/api.txt"}}]}]}"#,
                r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t4","name":"Write","input":{"file_path":"sub/c.txt","content":"SECRET"}},{"type":"tool_use","id":"t5","name":"Read","input":{"file_path":"@P/gone.txt"}},{"type":"tool_use","id":"t6","name":"Write","input":{"file_path":"@P/made.txt","content":"x"}}]},"uuid":"u2","timestamp":"2026-11-13T03:00:00.000Z"}"#,
            ],
            &jpf,
        ),
    );
    // (keys in another order, as a gateway may send them)
    t.w(
        &pd8.join(sid8).join("subagents/agent-x.jsonl"),
        log(&[r#"{"isSidechain":true,"message":{"content":[{"id":"s1","input":{"file_path":"@P/b.txt"},"name":"Read","type":"tool_use"}]},"type":"assistant","timestamp":"2026-11-13T02:00:00.000Z"}"#], &jpf),
    );
    let fl = format!("{}, {}, {}, {}, {}", fe(&pfs, "made.txt", "write", "false"), fe(&pfs, "sub/c.txt", "write", "true"), fe(&pfs, "b.txt", "edit", "true"), fe(&pfs, "nb.ipynb", "edit", "true"), fe(&pfs, "a.txt", "read", "true"));
    let t0 = |l: &str| format!("\"turns\": [{{\"n\": 0, \"at\": \"\", \"text\": \"\", \"files\": [{l}]}}]"); // (no message in the log: all in turn 0)
    let o = t.kit_out(&["files", "--pid", &me, "--tool", "claude", "--dir", &p, "--json"]);
    t.check(
        "files (claude): newest first, one per path, a sub-agent's later read keeps the edit tag, a relative path under the folder; no api-request, no content",
        o.rc == 0
            && o.text().starts_with("{\"tool\": \"claude\", \"log\": \"")
            && o.text().ends_with(&format!("{sid8}.jsonl\", \"dir\": \"{jpf}\", \"files\": [{fl}], {}}}", t0(&fl)))
            && !["api.txt", "gone.txt", "SECRET", "evil"].iter().any(|x| o.has(x)),
        &[&o],
    );
    let o = t.kit(&["files", "--pid", &me, "--tool", "claude", "--dir", &p]);
    t.check("files: without --json a plain list (path, tag)", o.text().split('\n').next().map(str::trim) == Some(&format!("{pfs}/made.txt  write（已經不在）")), &[&o]);
    // --git: what git status shows too (paths from the repo's top, a rename's new name, nothing gone or twice)
    t.git(&pf, &["init", "-q"]);
    t.git(&pf, &["add", "-A"]);
    t.git(&pf, &["-c", "user.name=a", "-c", "user.email=a@a", "-c", "core.autocrlf=false", "commit", "-qm", "x"]);
    t.git(&pf, &["mv", "r1.txt", "r2.txt"]);
    std::fs::remove_file(pf.join("d.txt")).unwrap();
    t.w(&pf.join("b.txt"), "x\ny\r\n"); // (Add-Content: a line ended as Windows ends it)
    t.w(&pf.join("g.txt"), "n\n");
    let top = t.git(&pf, &["rev-parse", "--show-toplevel"]);
    let o = t.kit_out(&["files", "--pid", "1", "--tool", "codex", "--dir", &s(&pf.join("sub")), "--git", "--json"]);
    t.check(
        "files --git: git status's files, a rename's new name, nothing gone; no log: a note",
        o.text()
            == format!(
                "{{\"tool\": \"codex\", \"log\": \"\", \"dir\": \"{}\", \"files\": [{}, {}, {}], \"turns\": [], \"note\": \"找不到這個資料夾的 Codex 對話紀錄（~/.codex/sessions）\"}}",
                js(&s(&pf.join("sub"))),
                fe(&top, "b.txt", "git", "true"),
                fe(&top, "r2.txt", "git", "true"),
                fe(&top, "g.txt", "git", "true")
            ),
        &[&o],
    );
    let o = t.kit_out(&["files", "--pid", &me, "--tool", "claude", "--dir", &p, "--git", "--json"]);
    t.check(
        "files --git: after the log's files",
        o.text().ends_with(&format!("[{fl}, {}, {}], {}}}", fe(&top, "r2.txt", "git", "true"), fe(&top, "g.txt", "git", "true"), t0(&fl))),
        &[&o],
    );
    let o = t.kit_out(&["files", "--pid", "1", "--tool", "vim", "--dir", &p, "--json"]);
    t.check(
        "files: an agent kit does not know -> a note, not an error",
        o.rc == 0 && o.text() == format!("{{\"tool\": \"vim\", \"log\": \"\", \"dir\": \"{jpf}\", \"files\": [], \"turns\": [], \"note\": \"不認得這種 agent：vim（只認得 claude、codex、omp）\"}}"),
        &[&o],
    );
    let o = t.kit_out(&["files", "--json"]);
    t.check(
        "files: no --pid -> exit 1, error usage on stdout",
        o.rc == 1 && o.text() == "{\"error\": {\"code\": \"usage\", \"message\": \"用法：kit files --pid <pid> [--tool claude|codex|omp] [--dir 資料夾] [--git] [--json]\"}}",
        &[&o],
    );
    // Codex: what its patches changed; omp: its read / edit / write calls
    t.w(
        &h.join(".codex/sessions/2026/11/13/rollout-2026-11-13T01-00-00-c8.jsonl"),
        log(
            &[
                r#"{"timestamp":"t","type":"session_meta","payload":{"id":"c8","cwd":"@P"}}"#,
                r#"{"type":"response_item","payload":{"type":"custom_tool_call","name":"apply_patch","input":"*** Begin Patch\n*** Update File: a.txt\n+SECRET\n*** End Patch\n","call_id":"c1"}}"#,
                r#"{"type":"response_item","payload":{"type":"function_call","name":"shell","arguments":"{\"command\":[\"apply_patch\",\"*** Begin Patch\\n*** Add File: new.txt\\n+x\\n*** Update File: sub/c.txt\\n*** Move to: sub/c2.txt\\n\"]}","call_id":"c2"}}"#,
                r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"FileChange","changes":{"@P/nb.ipynb":{"type":"update","unified_diff":"\"x\":{\"type\":\"add\"}","move_path":null},"@P/g.txt":{"type":"add","content":"SECRET"}},"status":"completed"}}}"#,
            ],
            &jpf,
        ),
    );
    let cxf = [fe(&pfs, "g.txt", "write", "true"), fe(&pfs, "nb.ipynb", "edit", "true"), fe(&pfs, "sub/c2.txt", "edit", "false"), fe(&pfs, "sub/c.txt", "edit", "true"), fe(&pfs, "new.txt", "write", "false"), fe(&pfs, "a.txt", "edit", "true")].join(", ");
    let o = t.kit_out(&["files", "--pid", "1", "--tool", "codex", "--dir", &p, "--json"]);
    t.check(
        "files (codex): what its patches changed (added: write), relative paths under the folder, renamed; no content",
        o.text().ends_with(&format!("\"files\": [{cxf}], {}}}", t0(&cxf))),
        &[&o],
    );
    t.w(
        &h.join(".omp/agent/sessions/z/s8.jsonl"),
        log(
            &[
                r#"{"type":"session","version":3,"id":"s8","cwd":"@P"}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"toolCall","id":"1","name":"read","arguments":{"path":"@P/a.txt:10-20"}},{"type":"toolCall","id":"2","name":"read","arguments":{"path":"skill://x"}},{"type":"toolCall","id":"3","name":"write","arguments":{"path":"sub/w.txt","content":"SECRET"}}]}}"#,
                r##"{"type":"message","message":{"role":"assistant","content":[{"type":"toolCall","id":"5","name":"edit","arguments":{"i":"e","input":"[@P/b.txt#F86E]\nPUT >1:\n+SECRET\n"}},{"type":"toolCall","id":"7","name":"write","arguments":{"path":"Q:\\Work\\X.txt"}},{"type":"toolCall","id":"8","name":"edit","arguments":{"path":"q:/work/x.txt"}}]}}"##,
            ],
            &jpf,
        ),
    );
    let omf = ["{\"path\": \"q:/work/x.txt\", \"tag\": \"edit\", \"exists\": false}".to_string(), fe(&pfs, "b.txt", "edit", "true"), fe(&pfs, "sub/w.txt", "write", "false"), fe(&pfs, "a.txt", "read", "true")].join(", ");
    let o = t.kit_out(&["files", "--pid", "1", "--tool", "pi", "--dir", &p, "--json"]);
    t.check("files (omp): its read/edit/write calls; a drive-letter path with / and compared ignoring case", o.text().ends_with(&format!("\"files\": [{omf}], {}}}", t0(&omf))), &[&o]);
    // turns: what was touched after each message the person sent (Claude: the main transcript's; its sub-agents' by time)
    let ptd = pf.join("turns");
    for f in ["a", "b", "c", "d", "e", "f", "g", "old"] {
        t.w(&ptd.join(format!("{f}.txt")), "x\n");
    }
    let pt = s(&ptd);
    let (jpt, pts) = (js(&pt), pt.replace('\\', "/"));
    let sid9 = "0a1b2c3d-9999-4444-3333-444455556666";
    let pd9 = h.join(".claude/projects").join(cproj(&pt));
    let ts9 = pd9.join(format!("{sid9}.jsonl"));
    t.w(&h.join(".claude/sessions/4242.json"), format!("{{\"pid\":4242,\"sessionId\":\"{sid9}\",\"cwd\":\"{jpt}\"}}\n"));
    t.w(&ts9, turns_log(&jpt));
    t.w(&pd9.join(sid9).join("subagents/agent-y.jsonl"), turns_sub(&jpt));
    let [tt4, tt2, tt1, tt0] = tts(&pts);
    let o = t.kit_out(&["files", "--pid", "4242", "--tool", "claude", "--dir", &pt, "--json"]);
    t.check(
        "files turns (claude): newest first, n 0 last; a file in two turns in both; a turn without files left out; text: reminder skipped, white space, control characters, hc, 30 characters",
        o.text().ends_with(&format!(", \"turns\": [{tt4}, {tt2}, {tt1}, {tt0}]}}")),
        &[&o],
    );
    t.check(
        "files turns (claude): tool results, isMeta, isCompactSummary, commands, interrupts, task notifications, images alone, a sub-agent's prompt: not turns",
        !["SECRET", "\"n\": 5", "sub prompt", "model", "Request"].iter().any(|x| o.has(x)),
        &[&o],
    );
    let n9 = tail_bytes(&t.read(&ts9), 7);
    t.env("KIT_CTX_TAIL", (n9 + 5).to_string());
    let o = t.kit_out(&["files", "--pid", "4242", "--tool", "claude", "--dir", &pt, "--json"]);
    t.unenv("KIT_CTX_TAIL");
    let fe9 = |f: &str, tag: &str, e: &str| fe(&pts, f, tag, e);
    t.check(
        "files turns: only the end of the log read: n counted from the first message read, what came before it n 0",
        o.text().ends_with(&format!(
            ", \"turns\": [{}, {{\"n\": 0, \"at\": \"\", \"text\": \"\", \"files\": [{}, {}, {}, {}]}}]}}",
            tt4.replace("\"n\": 4", "\"n\": 2"),
            fe9("g.txt", "read", "true"),
            fe9("gone.txt", "write", "false"),
            fe9("a.txt", "edit", "true"),
            fe9("e.txt", "read", "true")
        )),
        &[&o],
    );
    // Codex: user_message events and UserMessage items (one turn when a version writes both); omp: its user messages
    let cx = pf.join("cx");
    std::fs::create_dir_all(&cx).unwrap();
    let cxs = s(&cx).replace('\\', "/");
    t.w(&h.join(".codex/sessions/2026/11/13/rollout-2026-11-13T05-00-00-c9.jsonl"), log(&CODEX9, &js(&s(&cx))));
    let o = t.kit_out(&["files", "--pid", "1", "--tool", "codex", "--dir", &s(&cx), "--json"]);
    t.check(
        "files turns (codex): user_message events and UserMessage items, the same message written both ways one turn; not its instructions or environment",
        o.text().ends_with(&format!(", \"turns\": [{{\"n\": 2, \"at\": \"2026-11-13T05:10:00Z\", \"text\": \"再來 一個\", \"files\": [{{\"path\": \"{cxs}/g.txt\", \"tag\": \"write\", \"exists\": false}}]}}, {{\"n\": 1, \"at\": \"2026-11-13T05:00:01Z\", \"text\": \"fix it\", \"files\": [{{\"path\": \"{cxs}/a.txt\", \"tag\": \"edit\", \"exists\": false}}]}}]}}")),
        &[&o],
    );
    let om = pf.join("om");
    std::fs::create_dir_all(&om).unwrap();
    let oms = s(&om).replace('\\', "/");
    t.w(&h.join(".omp/agent/sessions/z/s11.jsonl"), log(&OMP11, &js(&s(&om))));
    let o = t.kit_out(&["files", "--pid", "1", "--tool", "omp", "--dir", &s(&om), "--json"]);
    t.check(
        "files turns (omp): its user messages (text items or a string)",
        o.text().ends_with(&format!(", \"turns\": [{{\"n\": 2, \"at\": \"2026-11-13T06:05:00Z\", \"text\": \"hc pc：ok\", \"files\": [{{\"path\": \"{oms}/w.txt\", \"tag\": \"edit\", \"exists\": false}}]}}, {{\"n\": 1, \"at\": \"2026-11-13T06:00:01Z\", \"text\": \"看 a\", \"files\": [{{\"path\": \"{oms}/w.txt\", \"tag\": \"write\", \"exists\": false}}]}}]}}")),
        &[&o],
    );
    let mt = pf.join("mt");
    std::fs::create_dir_all(&mt).unwrap();
    t.w(&h.join(".omp/agent/sessions/z/s12.jsonl"), omp12(&js(&s(&mt))));
    let o = t.kit_out(&["files", "--pid", "1", "--tool", "omp", "--dir", &s(&mt), "--json"]);
    let tj = o.text().find(", \"turns\": ").map_or("", |i| &o.text()[i..]);
    let mts = s(&mt).replace('\\', "/");
    t.check(
        "files turns: at most 30 turns (the newest), 50 files each (the newest); no time in the log: at \"\"",
        tj.matches("\"n\": ").count() == 30
            && tj.starts_with(&format!(", \"turns\": [{{\"n\": 36, \"at\": \"\", \"text\": \"m36\", \"files\": [{{\"path\": \"{mts}/w55.txt\""))
            && tj.contains("/w6.txt\"")
            && !tj.contains("/w5.txt\"")
            && tj.contains("\"n\": 7,")
            && !tj.contains("\"n\": 6,")
            && tj.matches("\"tag\"").count() == 50 + 29,
        &[&o],
    );
}
