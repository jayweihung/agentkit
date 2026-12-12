//! kit-rs.exe's own (tests/sh/rs-win.sh; #291 Windows D1), checked where the whole repo is: kit new mcp --config without awk
//! (kit-rs mcp-paste, mcp.rs's paste) gives unix/mcp.awk's lines. Made-up pastes (json: kit-rs json-awk's leaves; cmd; toml),
//! names and pins, half of them well formed; each against awk. (The old section's KIT_API step compared kit.ps1's: not here.)
use crate::ctx::Ctx;
#[path = "../g4_util.rs"]
mod util;
use util::*;

/// a fixed sequence of numbers 0..32767 (bash's RANDOM's range; the old section's own came from bash, partly reseeded)
struct Rnd(u64);
impl Rnd {
    fn next(&mut self) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) & 0x7fff) as usize
    }
    fn pk<'a>(&mut self, a: &[&'a str]) -> &'a str {
        a[self.next() % a.len()]
    }
}

const PJF: &[&str] = &[
    r#""command": "npx""#,
    r#""command": "uvx""#,
    r#""command": ["npx", "-y", "x@^1"]"#,
    r#""args": ["-y", "@scope/srv@^1.2", "--api-key", "AbC123xyzQwErTy12345XX"]"#,
    r#""args": ["--from", "srv[x]==1.0", "srv"]"#,
    r#""args": []"#,
    r#""args": [null, 5, true, {"a": 1}]"#,
    r#""env": {"API_KEY": "sk-abcdefgh12345", "bad key": "1", "B": "${X:-ghp_abcdefgh12345678}"}"#,
    r#""headers": {"Authorization": "Bearer abc", "Cookie": "c=1", "X-Token": "zz"}"#,
    r#""type": "http""#,
    r#""type": "bogus""#,
    r#""transport": "streamable-http""#,
    r#""url": "https://u:pw@h.io/a?token=AbC123xyzQwErTy12345&b=1#f""#,
    r#""serverUrl": "https://h/x""#,
    r#""disabled": true"#,
    r#""description": "it's \"q\" \\ x""#,
    r#""timeout": 5"#,
    r#""x": {"a": 1}"#,
    r#""env": {"N": "a\nb"}"#,
    r#""description": "\u00e9\ud83d\ude00""#,
    r#""command": "C:\\bin\\NPX.CMD""#,
    r#""env": {}"#,
];
const PT: &[&str] = &[
    "claude", "claude", "codex", "mcp", "mcp", "add", "add", "add-json", "--", "-e", "--env", "FOO=bar", "API_KEY=sk-abcdefgh12345", "-H", "--header", r#""Authorization: Bearer abc""#,
    r#""X-Api-Key: zzz""#, "-t", "--transport", "http", "sse", "stdio", "weird", "-s", "user", "--scope=project", "--client-id", "cid", "--client-secret", "--url",
    "https://h.io/mcp?token=AbC123xyzQwErTy12345", "--bearer-token-env-var", "TOK", "npx", "-y", "@scope/pkg@^1.2", "pkg@latest", "uvx", "--from", "srv[cli]==1.0", "srv@2", "node", "x.js",
    "'quoted arg'", r#""dq $HOME x""#, "$env:PATH", "%APPDATA%", "${X:-y}", "$(rm)", "a;b", "`x`", "\\ ", "my-srv", "My_Srv", "https://u:pw@h.io/x", "--api-key", "AbC123xyzQwErTy12345XX",
    r"C:\bin\claude.exe", "/usr/bin/codex", "$", ">", "--weird", "--env=A=1", r#""--header=X: y""#, "--transport=sse", "-p", "--package=@a/b@1.2.3", r#""unclosed"#, "'unclosed", r#""a\"b""#, "x$", "$9",
];
const PTL: &[&str] = &[
    "[mcp_servers.x]",
    r#"[mcp_servers."y z"]"#,
    r#"command = "npx""#,
    r#"args = ["-y", "pkg@1.0.0", 'x']"#,
    r#"args = ["--api-key", "AbC123xyzQwErTy12345XX"]"#,
    r#"env = { API_KEY = "sk-abcdefgh12345", B = "1" }"#,
    r#"url = "https://h/x""#,
    r#"env_vars = ["A", "B"]"#,
    r#"http_headers = { Authorization = "Bearer x" }"#,
    r#"env_http_headers = { X = "Y" }"#,
    r#"bearer_token_env_var = "T""#,
    "enabled = false",
    "startup_timeout_sec = 10",
    r#"mcp_servers.z.command = "uvx""#,
    r#"mcp_servers.z.args = ["srv==1.0"]"#,
    "[[x]]",
    r#"a = """"#,
    r#"s = "unterminated"#,
    "k = @",
    "[mcp_servers.x.env]",
    r#"API_TOKEN = "ghp_abcdefgh12345678""#,
    "# c",
    r"x.y = 'lit\n'",
    r#"q = "\u00e9\t""#,
    "arr = [1, 2,",
    "t = { a = 1",
    "",
    "[mcp_servers.w]",
    "command = 'docker'",
    r#"type = "http""#,
    "[other]",
    "[mcp_servers.x",
    "= 1",
    r#"url = "https://a:b@h/p""#,
];
const PKGS: &[&str] = &[
    "npx -y @scope/pkg@^1.2",
    "npx pkg@latest --api-key AbC123xyzQwErTy12345XX",
    "uvx srv@2",
    "uvx --from srv[cli]==1.0 srv",
    "node x.js",
    "npx --package=@a/b next-bin",
    "https://h.io/mcp?token=AbC123xyzQwErTy12345",
];

pub fn run(c: &mut Ctx) {
    if c.win() {
        return c.skip("unix/mcp.awk's lines against kit-rs: where awk is");
    }
    let ma = s(&c.repo().join("unix/mcp.awk"));
    let rs = s(&c.kit_rs());
    let mp = c.dir().join("paste");
    let _ = std::fs::create_dir_all(&mp);
    let (inp, inj, oa, ob, e) = (mp.join("in"), mp.join("in.json"), mp.join("a"), mp.join("b"), mp.join("e"));
    let (sin, sinj) = (s(&inp), s(&inj));
    let mut r = Rnd(4242);
    let (mut pn, mut pd, mut py, mut px, mut pw) = (0, 0, 0, 0, 0);
    let mut shown = String::new();
    for i in 1..=900 {
        let good = r.next() % 2 == 1;
        let form;
        match i % 3 {
            0 => {
                form = "json";
                let j = if good {
                    let cm = r.pk(&["npx", "uvx", "node"]);
                    let a = r.pk(&[r#""-y", "pkg@^1.2", "--token", "AbC123xyzQwErTy12345XX""#, r#""--from", "srv==1.0", "srv""#, r#""@s/p@next""#, r#""x.js""#]);
                    format!(r#"{{"mcpServers": {{"x": {{"command": "{cm}", "args": [{a}], "env": {{"API_KEY": "sk-abcdefgh12345", "B": "${{X:-ghp_abcdefgh12345678}}"}}}}}}}}"#)
                } else {
                    let mut sv = vec![];
                    for _ in 0..2 {
                        let n = 1 + r.next() % 5;
                        let o: Vec<&str> = (0..n).map(|_| r.pk(PJF)).collect();
                        sv.push(format!("{{{}}}", o.join(", ")));
                    }
                    let n1 = r.pk(&["x", "my-srv", "My Srv", "y_z"]);
                    let n2 = r.pk(&["web", "x2"]);
                    match r.next() % 3 {
                        0 => sv[0].clone(),
                        1 => format!(r#"{{"mcpServers": {{"{n1}": {}, "{n2}": {}}}}}"#, sv[0], sv[1]),
                        _ => format!(r#"{{"{n1}": {}}}"#, sv[0]),
                    }
                };
                c.w(&inj, format!("{j}\n"));
                if run_in(c, &mp, &[], &[rs.clone(), "json-awk".into(), "leaves".into(), sinj.clone()], None, &inp, &e) != 0 {
                    continue;
                }
            }
            1 => {
                form = "cmd";
                let mut t = String::new();
                for _ in 0..1 + r.next() % 3 {
                    let l = if good {
                        let p1 = r.pk(PKGS);
                        let o1 = r.pk(&["-e API_KEY=sk-abcdefgh12345", "-e A=1 B=2", "-H \"Authorization: Bearer abc\"", "-t sse", "-s user", "--client-id cid", ""]);
                        let ls = [format!("codex mcp add my-srv --env API_KEY=sk-abcdefgh12345 -- {p1}"), format!("claude mcp add My_Srv {o1} -- {p1}"), format!("claude mcp add My_Srv {o1} -- {p1}")];
                        ls[r.next() % 3].clone()
                    } else {
                        let mut l = r.pk(&["claude mcp add", "codex mcp add", ""]).to_string();
                        for _ in 0..r.next() % 9 {
                            l += " ";
                            l += r.pk(PT);
                        }
                        l
                    };
                    t += &l;
                    t += r.pk(&["\n", " \\\n", "^\n", "\r\n", "`\n"]);
                }
                c.w(&inp, t);
            }
            _ => {
                form = "toml";
                let t = if good {
                    let cm = r.pk(&["npx", "uvx", "node"]);
                    let g = r.pk(&[r#"["-y", "pkg@^1"]"#, "['srv@2']", r#"["--api-key", "AbC123xyzQwErTy12345XX"]"#]);
                    let x = r.pk(PTL);
                    format!("[mcp_servers.x]\ncommand = \"{cm}\"\nargs = {g}\nenv = {{ API_KEY = \"sk-abcdefgh12345\" }}\n{x}\n")
                } else {
                    (0..1 + r.next() % 8).map(|_| format!("{}\n", r.pk(PTL))).collect()
                };
                c.w(&inp, t);
            }
        }
        let name = r.pk(&["", "", "x", "my-srv", "y-z", "Bad_N", "9a"]);
        let pin = r.pk(&["", "", "1.2.3"]);
        run_in(c, &mp, &["LC_ALL=C".into()], &["awk".into(), "-f".into(), ma.clone(), "-v".into(), format!("mode={form}"), "-v".into(), format!("name={name}"), "-v".into(), format!("pin={pin}"), sin.clone()], None, &oa, &e);
        run_in(c, &mp, &[], &[rs.clone(), "mcp-paste".into(), form.into(), name.into(), pin.into(), sin.clone()], None, &ob, &e);
        let (a, b) = (c.read(&oa), c.read(&ob));
        pn += 1;
        if a != b {
            pd += 1;
            if pd <= 3 {
                shown += &format!("  paste {form}, name '{name}', pin '{pin}':\n{}\n{}", c.read(&inp), first_diff(a.as_bytes(), b.as_bytes()));
            }
        }
        let a = format!("\n{a}");
        py += a.contains("\nY\t") as i32;
        px += a.contains("\nX\t") as i32;
        pw += a.contains("\nW\t套件") as i32;
    }
    c.check(
        &format!("kit-rs mcp-paste (kit new mcp --config on Windows) gives mcp.awk's lines: {pn} pastes, {pd} differ ({py} with a yaml, {px} a secret, {pw} pinned)"),
        pd == 0 && py >= 150 && px >= 100 && pw >= 5,
        &[&shown],
    );
}
