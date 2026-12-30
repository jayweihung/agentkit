//! kit context (#291), what kit.ps1's Cmd-Context did on Windows (unix/kit's bash, its own the same): a Claude with no status line numbers (its own
//! session's transcript, else the folder's newest: Claude-Ctx) and --detail (Ctx-Detail: Claude Code asked for its
//! get_context_usage while the transcript is read, Codex's rollout and omp's session split by kind), the same JSON as
//! kit.ps1's. Sizes are UTF-8 bytes of the text as it is in the file (still JSON-escaped), worked out in kit.ps1's order,
//! so the answer is the same to the token.

use crate::hooks::{chomp, claude_from_transcript, claude_record, claude_status, claude_where, codex_ctx, codex_rollout, env, num_after, num_of, omp_ctx_json, setting_window, str_of};
use crate::llm::Llm;
use crate::sh::{cat, in_path, index_of, lines, p, pb, put, s, B};
use crate::Kit;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

const WIN: bool = cfg!(windows);

// ---------- folders and paths (kit.ps1's $UserHome, Ctx-Join, Ctx-SamePath, Ctx-Under, Ctx-Parent, Ctx-Up) ----------
fn uhome() -> B {
    let u = env("USERPROFILE");
    if WIN && !u.is_empty() {
        return u;
    }
    env("HOME")
}
fn env_or(k: &str, d: B) -> B {
    let v = env(k);
    if v.is_empty() {
        d
    } else {
        v
    }
}
pub(crate) fn claude_home() -> B {
    env_or("CLAUDE_CONFIG_DIR", join(&uhome(), b".claude"))
}
fn codex_home() -> B {
    env_or("CODEX_HOME", join(&uhome(), b".codex"))
}
pub(crate) fn omp_home() -> B {
    env_or("PI_CODING_AGENT_DIR", join(&join(&uhome(), b".omp"), b"agent"))
}
fn ctx_dir() -> PathBuf {
    Kit::from_env().conf.join("ctx")
}
pub(crate) fn join(a: &[u8], n: &[u8]) -> B {
    if WIN && (a.ends_with(b"\\") || a.ends_with(b"/")) {
        return cat(&[a, n]);
    }
    cat(&[a, if WIN { b"\\" } else { b"/" }, n])
}
fn winpath(a: &[u8]) -> B {
    a.iter().map(|&c| if c == b'/' { b'\\' } else { c }).collect()
}
fn trim_end(mut a: &[u8], c: u8) -> &[u8] {
    while a.last() == Some(&c) {
        a = &a[..a.len() - 1];
    }
    a
}
fn same_path(a: &[u8], b: &[u8]) -> bool {
    if WIN {
        let (x, y) = (winpath(a), winpath(b));
        return trim_end(&x, b'\\').eq_ignore_ascii_case(trim_end(&y, b'\\'));
    }
    a == b
}
pub(crate) fn under(x: &[u8], d: &[u8]) -> bool {
    if x.is_empty() {
        return false;
    }
    if WIN {
        let (x, d) = (winpath(x), winpath(d));
        let pre = cat(&[trim_end(&d, b'\\'), b"\\"]);
        return x.len() >= pre.len() && x[..pre.len()].eq_ignore_ascii_case(&pre);
    }
    x.starts_with(&cat(&[d, b"/"]))
}
/// like dirname (Windows: Path.GetDirectoryName; "" at a root)
fn parent(a: &[u8]) -> B {
    if WIN {
        let a = winpath(a);
        let root = if a.len() >= 3 && a[1] == b':' && a[2] == b'\\' { 3 } else { usize::from(a.first() == Some(&b'\\')) };
        if a.len() <= root {
            return B::new();
        }
        return match a.iter().rposition(|&c| c == b'\\') {
            None => B::new(),
            Some(i) if i < root => a[..root].to_vec(),
            Some(i) => a[..i].to_vec(),
        };
    }
    let t = trim_end(a, b'/');
    if t.is_empty() {
        return b"/".to_vec();
    }
    match t.iter().rposition(|&c| c == b'/') {
        None => b".".to_vec(),
        Some(i) => {
            let u = trim_end(&t[..i], b'/');
            if u.is_empty() {
                b"/".to_vec()
            } else {
                u.to_vec()
            }
        }
    }
}
fn exists(a: &[u8]) -> bool {
    !a.is_empty() && p(a).exists()
}
fn is_dir(a: &[u8]) -> bool {
    !a.is_empty() && p(a).is_dir()
}
/// Ctx-Up: DIR and the folders above it up to its git root (or only DIR when it is in none), root first
fn up_to_git(d: &[u8]) -> Vec<B> {
    let (mut list, mut a, home) = (Vec::new(), d.to_vec(), uhome());
    loop {
        list.insert(0, a.clone());
        if exists(&join(&a, b".git")) {
            return list;
        }
        if a == b"/" || same_path(&a, &home) {
            break;
        }
        let u = parent(&a);
        if u.is_empty() || u == a {
            break;
        }
        a = u;
    }
    vec![d.to_vec()]
}
/// the size of a file (through a link), -1 when it is not one
fn size(f: &[u8]) -> i64 {
    std::fs::metadata(p(f)).ok().filter(|m| m.is_file()).map_or(-1, |m| m.len() as i64)
}
/// Ctx-Files: "path TAB bytes TAB note" for each file that is there and not empty
fn files_of(note: &[u8], fs: &[B], out: &mut Vec<B>) {
    for f in fs {
        let n = size(f);
        if n > 0 {
            out.push(cat(&[f, b"\t", n.to_string().as_bytes(), b"\t", note]));
        }
    }
}
/// a path with ~ for the home folder
fn short(x: &[u8]) -> B {
    let h = uhome();
    if !h.is_empty() && x.starts_with(&h) && (x.len() == h.len() || x[h.len()] == b'/' || x[h.len()] == b'\\') {
        return cat(&[b"~", &x[h.len()..]]);
    }
    x.to_vec()
}

// ---------- text (kit.ps1's Ctx-Strv, Ctx-Unesc, Ctx-Num, Ctx-Val, Ctx-Wt, Ctx-Parts, Ctx-Blocks) ----------
/// "K":"..." (its text still escaped) at or after FROM: (where it starts, where its text starts, where it ends)
fn strv_at(x: &[u8], k: &[u8], from: usize) -> Option<(usize, usize, usize)> {
    let pat = cat(&[b"\"", k, b"\":\""]);
    let mut q = from;
    while q <= x.len() {
        let i = q + index_of(&x[q..], &pat)?;
        let b = i + pat.len();
        let mut j = b;
        while j < x.len() && x[j] != b'"' {
            j += if x[j] == b'\\' && j + 1 < x.len() && x[j + 1] != b'\n' { 2 } else if x[j] == b'\\' { x.len() } else { 1 };
        }
        if j < x.len() {
            return Some((i, b, j));
        }
        q = i + 1;
    }
    None
}
fn strv<'a>(x: &'a [u8], k: &[u8]) -> &'a [u8] {
    strv_at(x, k, 0).map_or(b"", |(_, b, e)| &x[b..e])
}
/// JSON escapes undone (\n \r \t \b \f and a control character: a space)
fn unesc(x: &[u8]) -> B {
    let mut o = B::with_capacity(x.len());
    let mut i = 0;
    while i < x.len() {
        let c = x[i];
        if c == b'\\' && i + 1 < x.len() {
            match x[i + 1] {
                b'\\' => o.push(b'\\'),
                b'"' => o.push(b'"'),
                b'/' => o.push(b'/'),
                b'n' | b'r' | b't' | b'b' | b'f' => o.push(b' '),
                _ => {
                    o.push(b'\\');
                    i += 1;
                    continue;
                }
            }
            i += 2;
            continue;
        }
        o.push(if (1..=0x1f).contains(&c) { b' ' } else { c });
        i += 1;
    }
    o
}
fn rnd(x: f64) -> f64 {
    (x + 0.5).trunc()
}
fn num(x: f64) -> B {
    crate::awk::fmt(x).into_bytes()
}
fn val(x: &[u8]) -> f64 {
    crate::awk::num(x)
}
/// how many images ("image" ones first, then "input_image" ones after the last)
fn imgs(x: &[u8]) -> f64 {
    let (mut n, mut q) = (0.0, 0);
    loop {
        let i = index_of(&x[q.min(x.len())..], b"\"type\":\"image\"").or_else(|| index_of(&x[q.min(x.len())..], b"\"type\":\"input_image\""));
        let Some(i) = i else { return n };
        n += 1.0;
        q += i + 12;
    }
}
/// a piece's tokens: its bytes / 4 (not an image's data), and 1600 an image
fn wt(x: &[u8]) -> f64 {
    let mut d = 0;
    let mut i = 0;
    while i < x.len() {
        let k = if x[i..].starts_with(b"\"data\":\"") { 8 } else if x[i..].starts_with(b"\"image_url\":\"") { 13 } else { 0 };
        if k > 0 {
            if let Some(e) = x[i + k..].iter().position(|&c| c == b'"') {
                d += k + e + 1;
                i += k + e + 1;
                continue;
            }
        }
        i += 1;
    }
    (x.len() - d) as f64 / 4.0 + imgs(x) * 1600.0
}
fn bytes4(x: &[u8]) -> f64 {
    x.len() as f64 / 4.0
}
/// the whole characters in the first N bytes
fn head(x: &[u8], n: usize) -> &[u8] {
    if x.len() <= n {
        return x;
    }
    let mut e = n;
    while e > 0 && (x[e] & 0xC0) == 0x80 {
        e -= 1;
    }
    &x[..e]
}
/// X cut right before each place AT says a piece starts (its length there; what comes before the first one dropped)
fn parts<'a>(x: &'a [u8], at: impl Fn(&[u8]) -> Option<usize>) -> Vec<&'a [u8]> {
    let mut st = Vec::new();
    let mut i = 0;
    while i < x.len() {
        match at(&x[i..]) {
            Some(n) => {
                st.push(i);
                i += n.max(1);
            }
            None => i += 1,
        }
    }
    (0..st.len()).map(|k| &x[st[k]..*st.get(k + 1).unwrap_or(&x.len())]).collect()
}
fn lower_run(x: &[u8]) -> usize {
    x.iter().take_while(|c| c.is_ascii_lowercase() || **c == b'_').count()
}
/// \{"type":"[a-z_]+","name":"
fn ns_at(x: &[u8]) -> Option<usize> {
    let r = x.strip_prefix(b"{\"type\":\"")?;
    let n = lower_run(r);
    (n > 0 && r[n..].starts_with(b"\",\"name\":\"")).then_some(9 + n + 10)
}
/// \{"type":"(text|thinking|toolCall|redactedThinking)"
fn omp_part_at(x: &[u8]) -> Option<usize> {
    let r = x.strip_prefix(b"{\"type\":\"")?;
    [&b"text\""[..], b"thinking\"", b"toolCall\"", b"redactedThinking\""].iter().find(|k| r.starts_with(k)).map(|k| 9 + k.len())
}
/// the first "type":"[a-z_]+": what is in it
fn type_of(x: &[u8]) -> &[u8] {
    let mut q = 0;
    while let Some(i) = index_of(&x[q..], b"\"type\":\"") {
        let b = q + i + 8;
        let n = lower_run(&x[b..]);
        if n > 0 && x.get(b + n) == Some(&b'"') {
            return &x[b..b + n];
        }
        q += i + 1;
    }
    b""
}
/// split at each literal \n- (Regex.Split)
fn item_split(x: &[u8]) -> Vec<&[u8]> {
    let mut o = Vec::new();
    let mut st = 0;
    let mut q = 0;
    while let Some(i) = index_of(&x[q..], b"\\n- ") {
        o.push(&x[st..q + i]);
        st = q + i + 4;
        q = st;
    }
    o.push(&x[st..]);
    o
}
/// an ordered sum by name (a .NET Dictionary as kit.ps1 fills it: in the order first seen)
#[derive(Default)]
struct Od(Vec<(B, f64)>);
impl Od {
    fn add(&mut self, k: &[u8], x: f64) {
        match self.0.iter_mut().find(|e| e.0 == k) {
            Some(e) => e.1 += x,
            None => self.0.push((k.to_vec(), x)),
        }
    }
    fn get(&self, k: &[u8]) -> f64 {
        self.0.iter().find(|e| e.0 == k).map_or(0.0, |e| e.1)
    }
    fn has(&self, k: &[u8]) -> bool {
        self.0.iter().any(|e| e.0 == k)
    }
    fn sum(&self) -> f64 {
        self.0.iter().map(|e| e.1).sum()
    }
    /// Dict-Keys: these keys, then those of B that this does not have
    fn keys_with(&self, b: &Od) -> Vec<B> {
        let mut o: Vec<B> = self.0.iter().map(|e| e.0.clone()).collect();
        o.extend(b.0.iter().filter(|e| !self.has(&e.0)).map(|e| e.0.clone()));
        o
    }
}
/// an object right inside a JSON array: its text, its own string fields (still escaped)
struct Blk {
    t: B,
    f: Vec<(B, B)>,
}
impl Blk {
    fn get(&self, k: &[u8]) -> &[u8] {
        self.f.iter().find(|e| e.0 == k).map_or(b"", |e| &e.1)
    }
}
/// Ctx-Blocks: the objects right inside the JSON array at AT in X, whatever order their keys come in
fn blocks(x: &[u8], at: usize) -> Vec<Blk> {
    let (mut o, mut d, mut i, n) = (Vec::new(), 0i32, at, x.len());
    let (mut key, mut cur, mut b0): (B, Option<Blk>, usize) = (B::new(), None, 0);
    while i < n {
        let Some(k) = x[i..].iter().position(|c| b"\"{}[]".contains(c)) else { break };
        i += k;
        let c = x[i];
        if c == b'"' {
            let mut j = i + 1;
            loop {
                if j >= n {
                    return o;
                }
                let Some(k) = x[j..].iter().position(|&c| c == b'"' || c == b'\\') else { return o };
                j += k;
                if x[j] == b'\\' {
                    j += 2;
                } else {
                    break;
                }
            }
            if d == 2 {
                if let Some(b) = cur.as_mut() {
                    let v = x[i + 1..j].to_vec();
                    let mut k = j + 1;
                    while k < n && x[k].is_ascii_whitespace() {
                        k += 1;
                    }
                    if x.get(k) == Some(&b':') {
                        key = v;
                    } else if !key.is_empty() {
                        b.f.retain(|e| e.0 != key);
                        b.f.push((std::mem::take(&mut key), v));
                    }
                }
            }
            i = j + 1;
            continue;
        }
        if c == b'{' || c == b'[' {
            d += 1;
            key.clear();
            if d == 2 && c == b'{' {
                cur = Some(Blk { t: B::new(), f: Vec::new() });
                b0 = i;
            }
        } else {
            if d == 2 && c == b'}' {
                if let Some(mut b) = cur.take() {
                    b.t = x[b0..=i].to_vec();
                    o.push(b);
                }
            }
            d -= 1;
            if d <= 0 {
                break;
            }
        }
        i += 1;
    }
    o
}

/// Ctx-Stream: a log for a detail look, (its first line, the lines after it): all of it, or its first line and the whole
/// lines in its last KIT_CTX_DETAIL_TAIL bytes; from its last compaction (the line with "subtype":"compact_boundary" as it
/// is) when that is in those bytes: before it nothing counts. None: not readable
fn stream(f: &[u8]) -> Option<Vec<B>> {
    use std::io::{Read, Seek, SeekFrom};
    let tail: u64 = s(&env("KIT_CTX_DETAIL_TAIL")).parse().ok().filter(|_| crate::sh::digits(&env("KIT_CTX_DETAIL_TAIL"))).unwrap_or(33554432);
    let mut h = crate::nf::File::open(p(f)).ok()?;
    let len = h.metadata().ok()?.len();
    let start = len.saturating_sub(tail);
    h.seek(SeekFrom::Start(start)).ok()?;
    let mut b = B::new();
    h.read_to_end(&mut b).ok()?;
    let pat = b"\"subtype\":\"compact_boundary\"";
    let last = (0..b.len().saturating_sub(pat.len() - 1)).rev().find(|&i| b[i..].starts_with(pat));
    let split = |x: &[u8]| -> Vec<B> { lines(x).map(|l| l.strip_suffix(b"\r").unwrap_or(l).to_vec()).collect() };
    if let Some(i) = last {
        let j = b[..i].iter().rposition(|&c| c == b'\n').map_or(0, |j| j + 1);
        return Some(split(&b[j..]));
    }
    if len <= tail {
        return Some(split(&b));
    }
    let mut first = B::new();
    h.seek(SeekFrom::Start(0)).ok()?;
    let mut r = std::io::BufReader::new(h);
    std::io::BufRead::read_until(&mut r, b'\n', &mut first).ok()?;
    let first = chomp(first);
    let mut v = vec![first.strip_suffix(b"\r").unwrap_or(&first).to_vec()];
    if let Some(k) = b.iter().position(|&c| c == b'\n') {
        v.extend(split(&b[k + 1..]));
    }
    Some(v)
}

// ---------- the rows (a TAB between fields): H key value | C id name tokens kind est | G id name est | I group name tokens note path parent ----------
fn q(x: &[u8]) -> B {
    let mut o = vec![b'"'];
    for &c in x {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            1..=0x1f => {}
            _ => o.push(c),
        }
    }
    o.push(b'"');
    o
}
fn tf(v: &[u8]) -> &'static [u8] {
    if v == b"1" {
        b"true"
    } else {
        b"false"
    }
}
fn nul(v: &[u8]) -> B {
    if v.is_empty() {
        b"null".to_vec()
    } else {
        v.to_vec()
    }
}
fn ctx_name(id: &[u8], x: &[u8]) -> B {
    if let Some(r) = x.strip_prefix(b"=") {
        return r.to_vec();
    }
    const NM: &[(&str, &str)] = &[
        ("system_prompt", "系統提示"),
        ("system_tools", "系統工具"),
        ("system_tools_deferred", "系統工具（延後載入）"),
        ("mcp_tools", "MCP 工具"),
        ("mcp_tools_deferred", "MCP 工具（延後載入）"),
        ("mcp_instructions", "MCP 伺服器說明"),
        ("custom_agents", "自訂 agents"),
        ("memory_files", "記憶檔"),
        ("skills", "Skills"),
        ("messages", "對話訊息"),
        ("slash_commands", "斜線指令"),
        ("other", "其他／自上次更新以來"),
        ("autocompact_buffer", "自動壓縮保留區"),
        ("free_space", "可用空間"),
        ("instructions", "指示檔"),
        ("compaction", "壓縮後的摘要"),
        ("memory", "記憶檔"),
        ("mcp", "MCP（依伺服器）"),
        ("tools", "工具（依類別）"),
        ("agents", "自訂 agents"),
        ("commands", "斜線指令"),
        ("tool_results", "工具（呼叫＋結果，依工具）"),
        ("attachments", "附加內容（依種類）"),
        ("msgs", "對話內容（依種類）"),
    ];
    if let Some((_, v)) = NM.iter().find(|(k, _)| k.as_bytes() == id) {
        return v.as_bytes().to_vec();
    }
    if x.is_empty() {
        id.to_vec()
    } else {
        x.to_vec()
    }
}
/// ^[ \t\n]*[-+]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][-+]?[0-9]+)?[ \t\n]*$
fn strnum(x: &[u8]) -> bool {
    let ws = |c: &u8| matches!(c, b' ' | b'\t' | b'\n');
    let mut i = x.iter().take_while(|c| ws(c)).count();
    if i < x.len() && (x[i] == b'-' || x[i] == b'+') {
        i += 1;
    }
    let d = x[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    i += d;
    let mut f = 0;
    if x.get(i) == Some(&b'.') {
        f = x[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
        if d == 0 && f == 0 {
            return false;
        }
        i += 1 + f;
    }
    if d == 0 && f == 0 {
        return false;
    }
    if matches!(x.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(x.get(j), Some(b'-' | b'+')) {
            j += 1;
        }
        let e = x[j..].iter().take_while(|c| c.is_ascii_digit()).count();
        if e > 0 {
            i = j + e;
        }
    }
    x[i..].iter().all(ws)
}
/// a < b the way awk compares two fields: as numbers when both are, else by bytes
fn less(a: &[u8], b: &[u8]) -> bool {
    if strnum(a) && strnum(b) {
        return val(a) < val(b);
    }
    a < b
}
struct Items {
    ig: Vec<B>,
    inm: Vec<B>,
    itk: Vec<B>,
    inote: Vec<B>,
    ipath: Vec<B>,
    ipar: Vec<B>,
    gsum: Od,
    gknown: HashSet<B>,
}
impl Items {
    /// item X before item Y: more tokens first (none last), then by name, then as listed
    fn before(&self, x: usize, y: usize) -> bool {
        let (ta, tc) = (&self.itk[x], &self.itk[y]);
        if ta.is_empty() && !tc.is_empty() {
            return false;
        }
        if tc.is_empty() && !ta.is_empty() {
            return true;
        }
        if !ta.is_empty() {
            let (na, nc) = (val(ta), val(tc));
            if na != nc {
                return na > nc;
            }
        }
        less(&self.inm[x], &self.inm[y])
    }
    /// the items of group G under PAR, as JSON
    fn json(&mut self, g: &[u8], par: &[u8]) -> B {
        let mut list: Vec<usize> = Vec::new();
        for i in 0..self.inm.len() {
            if self.ig[i] != g || self.ipar[i] != par {
                continue;
            }
            let mut k = list.len();
            list.push(i);
            while k > 0 && self.before(i, list[k - 1]) {
                list[k] = list[k - 1];
                k -= 1;
            }
            list[k] = i;
        }
        let mut o: Vec<B> = Vec::new();
        for i in list {
            let mut t = cat(&[b"{\"name\": ", &q(&self.inm[i]), b", \"tokens\": ", &nul(&self.itk[i]), b", \"note\": ", &q(&self.inote[i]), b", \"path\": ", &q(&self.ipath[i])]);
            if par.is_empty() && !self.inm[i].is_empty() {
                let nm = self.inm[i].clone();
                let kids = self.json(g, &nm);
                if !kids.is_empty() {
                    t = cat(&[&t, b", \"items\": [", &kids, b"]"]);
                }
            }
            t.push(b'}');
            o.push(t);
            if par.is_empty() && !self.itk[i].is_empty() {
                self.gsum.add(g, val(&self.itk[i]));
                self.gknown.insert(g.to_vec());
            }
        }
        o.join(&b", "[..])
    }
}
/// Ctx-Assemble: the rows -> the JSON line
fn assemble(rows: &[B], now: i64) -> B {
    let mut h: Vec<(B, B)> = Vec::new();
    let (mut cats, mut gid, mut gnm, mut ges): (Vec<B>, Vec<B>, Vec<B>, Vec<B>) = Default::default();
    let mut a = Items { ig: vec![], inm: vec![], itk: vec![], inote: vec![], ipath: vec![], ipar: vec![], gsum: Od::default(), gknown: HashSet::new() };
    for r in rows {
        let mut f: Vec<&[u8]> = r.split(|&c| c == b'\t').collect();
        f.extend([&b""[..]; 7]);
        match f[0] {
            b"H" => {
                h.retain(|e| e.0 != f[1]);
                h.push((f[1].to_vec(), f[2].to_vec()));
            }
            b"C" => {
                if (f[3].is_empty() || val(f[3]) == 0.0) && f[4] != b"free" {
                    continue;
                }
                cats.push(cat(&[b"{\"id\": ", &q(f[1]), b", \"name\": ", &q(&ctx_name(f[1], f[2])), b", \"tokens\": ", &num(val(f[3])), b", \"kind\": ", &q(f[4]), b", \"est\": ", tf(f[5]), b"}"]));
            }
            b"G" => {
                gid.push(f[1].to_vec());
                gnm.push(ctx_name(f[1], f[2]));
                ges.push(f[3].to_vec());
            }
            b"I" => {
                a.ig.push(f[1].to_vec());
                a.inm.push(f[2].to_vec());
                a.itk.push(f[3].to_vec());
                a.inote.push(f[4].to_vec());
                a.ipath.push(f[5].to_vec());
                a.ipar.push(f[6].to_vec());
            }
            _ => {}
        }
    }
    let hg = |k: &[u8]| h.iter().find(|e| e.0 == k).map_or(B::new(), |e| e.1.clone());
    let (u, w, mut pc) = (hg(b"used"), hg(b"window"), hg(b"pct"));
    if pc.is_empty() && !u.is_empty() && val(&w) > 0.0 {
        let wv = val(&w);
        pc = num(((val(&u) * 100.0 + (wv / 2.0).trunc()) / wv).trunc());
    }
    if !pc.is_empty() && val(&pc) > 100.0 {
        pc = b"100".to_vec();
    }
    let e = hg(b"error");
    let mut o = cat(&[b"{\"tool\": ", &q(&hg(b"tool")), b", \"used\": ", &nul(&u), b", \"window\": ", &nul(&w), b", \"pct\": ", &nul(&pc), b", \"source\": ", &q(&hg(b"source")), b", \"model\": ", &q(&hg(b"model"))]);
    o = cat(&[&o, b", \"at\": ", now.to_string().as_bytes(), b", \"exact\": ", tf(&hg(b"exact")), b", \"session\": ", &q(&hg(b"session")), b", \"compact_at\": ", &nul(&hg(b"compact_at"))]);
    o = cat(&[&o, b", \"commands\": {\"compact\": ", &q(&hg(b"compact")), b", \"with_text\": ", tf(&hg(b"with_text")), b", \"clear\": ", &q(&hg(b"clear")), b"}"]);
    let err = if e.is_empty() { b"null".to_vec() } else { q(&e) };
    o = cat(&[&o, b", \"note\": ", &q(&hg(b"note")), b", \"error\": ", &err, b", \"categories\": [", &cats.join(&b", "[..]), b"], \"groups\": ["]);
    let mut gs: Vec<B> = Vec::new();
    for i in 0..gid.len() {
        let t = a.json(&gid[i], b"");
        if t.is_empty() {
            continue;
        }
        let tk = if a.gknown.contains(&gid[i]) { num(a.gsum.get(&gid[i])) } else { b"null".to_vec() };
        gs.push(cat(&[b"{\"id\": ", &q(&gid[i]), b", \"name\": ", &q(&gnm[i]), b", \"tokens\": ", &tk, b", \"est\": ", tf(&ges[i]), b", \"items\": [", &t, b"]}"]));
    }
    cat(&[&o, &gs.join(&b", "[..]), b"]}"])
}
fn row_h(rows: &[B], k: &[u8]) -> B {
    let pre = cat(&[b"H\t", k, b"\t"]);
    rows.iter().find(|r| r.starts_with(&pre)).map_or(B::new(), |r| r[pre.len()..].to_vec())
}
macro_rules! row {
    ($r:expr, $($x:expr),+) => { $r.push(cat(&[$(AsRef::<[u8]>::as_ref(&$x)),+])) };
}

// ---------- Claude ----------
/// kit.ps1's Claude-Ctx: what the status line kept, else its own transcript (Claude-Where), else the folder's newest
pub(crate) fn claude_ctx(pid: &[u8], cwd: &[u8]) -> B {
    if let Some(f) = claude_record(pid) {
        return claude_status(&chomp(crate::nf::read(f).unwrap_or_default()));
    }
    match crate::hooks::claude_transcript_of(pid, cwd) {
        Some(t) => claude_from_transcript(&t),
        None => crate::hooks::ctx_json(b"claude", b"", b"", b"", b"", None),
    }
}

/// Ctx-Arg: one argument on a command line (Windows rules)
#[cfg(any(windows, test))]
fn ctx_arg(a: &[u8]) -> B {
    if !a.is_empty() && !a.iter().any(|c| c.is_ascii_whitespace() || *c == b'"') {
        return a.to_vec();
    }
    let mut o = vec![b'"'];
    let mut bs = 0;
    for &c in a {
        if c == b'\\' {
            bs += 1;
            continue;
        }
        o.extend(std::iter::repeat_n(b'\\', if c == b'"' { bs * 2 + 1 } else { bs }));
        bs = 0;
        o.push(c);
    }
    o.extend(std::iter::repeat_n(b'\\', bs * 2));
    o.push(b'"');
    o
}
struct Probe {
    c: std::process::Child,
    end: std::time::Instant,
    rx: std::sync::mpsc::Receiver<B>,
}
/// Claude-ProbeStart: Claude Code started for that session with every hook off and nothing kept, asked get_context_usage,
/// its answer read in the background (probe_end takes it); none when it can't be asked
fn probe_start(sid: &[u8], cwd: &[u8]) -> Option<Probe> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    // (Claude-Bin: on PATH, else ~/.local/bin; shortcut: a claude.ps1 alone is not looked for, kit.ps1 took one)
    let also = join(&join(&join(&uhome(), b".local"), b"bin"), if WIN { b"claude.exe" } else { b"claude" });
    let bin = in_path("claude").map(|x| pb(&x)).or_else(|| p(&also).is_file().then_some(also))?;
    if cwd.is_empty() || !p(cwd).is_dir() {
        return None;
    }
    let tv = env("KIT_CTX_PROBE_TIMEOUT");
    let t: u64 = if crate::sh::digits(&tv) { s(&tv).parse().unwrap_or(30) } else { 30 };
    let t = if t == 0 { 86400 } else { t };
    const NO_HOOKS: &str = "{\"disableAllHooks\":true}";
    const ASK: &[&str] = &["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--resume"];
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        // (cmd.exe would mangle the quotes of a JSON argument: a file)
        let d = ctx_dir();
        let sf = d.join("probe-settings.json");
        if crate::nf::create_dir_all(&d).and_then(|_| crate::nf::write(&sf, format!("{NO_HOOKS}\n"))).is_err() {
            return None;
        }
        let a = cat(&[ASK.join(" ").as_bytes(), b" ", sid, b" --no-session-persistence --settings ", &ctx_arg(&pb(&sf))]);
        let ext = std::path::Path::new(&s(&bin)).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut c;
        if ext == "cmd" || ext == "bat" {
            let cs = env("ComSpec");
            c = Command::new(if cs.is_empty() { "cmd.exe".to_string() } else { s(&cs) });
            c.raw_arg(s(&cat(&[b"/d /s /c \"", &ctx_arg(&bin), b" ", &a, b"\""])));
        } else {
            c = Command::new(s(&bin));
            c.raw_arg(s(&a));
        }
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        c
    };
    #[cfg(unix)]
    let mut cmd = {
        let mut c = Command::new(p(&bin));
        c.args(ASK).arg(s(sid)).args(["--no-session-persistence", "--settings", NO_HOOKS]);
        std::os::unix::process::CommandExt::process_group(&mut c, 0); // (kill_tree: it and what it started)
        c
    };
    cmd.current_dir(p(cwd)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let end = std::time::Instant::now() + std::time::Duration::from_secs(t);
    let mut c = cmd.spawn().ok()?;
    if let Some(mut i) = c.stdin.take() {
        let _ = i.write_all(b"{\"type\":\"control_request\",\"request_id\":\"i1\",\"request\":{\"subtype\":\"initialize\"}}\n{\"type\":\"control_request\",\"request_id\":\"c1\",\"request\":{\"subtype\":\"get_context_usage\"}}\n");
    } // (closed: it ends by itself once it answered)
    let Some(out) = c.stdout.take() else {
        kill_tree(&mut c);
        return None;
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let l = std::io::BufRead::split(std::io::BufReader::new(out), b'\n').map_while(Result::ok).find(|l| index_of(l, b"\"request_id\":\"c1\"").is_some());
        let _ = tx.send(l.unwrap_or_default());
    });
    Some(Probe { c, end, rx })
}
/// Claude-ProbeEnd: the c1 line (the initialize answer, which names the account, is never kept), else empty (stopped at
/// its time)
fn probe_end(h: Option<Probe>) -> B {
    let Some(mut h) = h else { return B::new() };
    let left = h.end.saturating_duration_since(std::time::Instant::now());
    let mut line = h.rx.recv_timeout(left).unwrap_or_default();
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    kill_tree(&mut h.c);
    line
}
/// Ctx-Kill: the process and what it started (Windows: not taskkill /T, which asks WMI; each process's parent, one started
/// before its "parent" is not its child: a reused pid)
fn kill_tree(c: &mut std::process::Child) {
    if matches!(c.try_wait(), Ok(Some(_))) {
        return;
    }
    #[cfg(windows)]
    {
        let t = crate::os::procs();
        let mut tree = vec![c.id()];
        let mut i = 0;
        while i < tree.len() {
            let (q, qs) = (tree[i], win::started(tree[i]));
            for &(k, pp, _) in &t {
                if pp == q && !tree.contains(&k) && matches!((win::started(k), qs), (Some(a), Some(b)) if a >= b) {
                    tree.push(k);
                }
            }
            i += 1;
        }
        for k in tree.into_iter().skip(1) {
            win::terminate(k);
        }
    }
    #[cfg(unix)]
    {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        let g = -(c.id() as i32);
        unsafe { kill(g, 15) };
        for _ in 0..20 {
            if matches!(c.try_wait(), Ok(Some(_))) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        unsafe { kill(g, 9) };
    }
    let _ = c.kill();
    let _ = c.wait();
}
#[cfg(windows)]
mod win {
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn GetProcessTimes(h: isize, created: *mut u64, exited: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        fn TerminateProcess(h: isize, code: u32) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    /// when P started (100 ns since 1601)
    pub fn started(p: u32) -> Option<u64> {
        unsafe {
            let h = OpenProcess(0x1000, 0, p);
            if h == 0 {
                return None;
            }
            let (mut c, mut e, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0;
            CloseHandle(h);
            (ok && c != 0).then_some(c)
        }
    }
    pub fn terminate(p: u32) {
        unsafe {
            let h = OpenProcess(0x0001, 0, p); // PROCESS_TERMINATE
            if h != 0 {
                TerminateProcess(h, 1);
                CloseHandle(h);
            }
        }
    }
}
/// when that process started, seconds since 1970 (Get-Process's StartTime; unix: ps's etime)
pub(crate) fn proc_started(pid: &[u8]) -> Option<f64> {
    #[cfg(windows)]
    {
        let t = win::started(s(pid).parse().ok()?)?;
        Some(t as f64 / 1e7 - 11_644_473_600.0)
    }
    #[cfg(unix)]
    {
        Some((crate::Kit::from_env().now as i64 - crate::open::etime(pid)?) as f64)
    }
}
/// a leaf's value (Ctx-V): a string's text, null nothing
fn leaf_v(x: &[u8]) -> B {
    if x.len() >= 2 && x[0] == b'"' {
        return unesc(&x[1..x.len() - 1]);
    }
    if x == b"null" {
        B::new()
    } else {
        x.to_vec()
    }
}
/// Claude-ProbeRows: what Claude Code said (the c1 line) -> rows, and H probe_total / probe_max / probe_model / msgs /
/// buffer / threshold (or H probe_error)
fn probe_rows(line: &[u8], r: &mut Vec<B>) {
    let lv = crate::sh::leaves(line);
    let (mut t, mut v): (HashMap<B, B>, HashMap<B, B>) = Default::default();
    let mut n: HashMap<B, f64> = HashMap::new();
    let mut err = B::new();
    let top = |n: &mut HashMap<B, f64>, k: &[u8], i: &[u8]| {
        let x = val(i);
        if x > *n.get(k).unwrap_or(&0.0) {
            n.insert(k.to_vec(), x);
        }
    };
    let tab = |x: &[&[u8]]| x.join(&b'\t');
    for (k, raw) in &lv {
        let nf = k.len() + 1;
        if nf == 3 && k[0] == b"response" && k[1] == b"error" {
            err = leaf_v(raw);
        }
        if nf < 2 || k[0] != b"response" || k.get(1).map(|x| x.as_slice()) != Some(b"response") {
            continue;
        }
        let kk: &[u8] = k.get(2).map_or(b"", |x| x);
        let x = leaf_v(raw);
        if nf == 4 {
            t.insert(kk.to_vec(), x);
            continue;
        }
        if nf == 6 && matches!(kk, b"categories" | b"memoryFiles" | b"mcpTools" | b"agents") {
            top(&mut n, kk, &k[3]);
            v.insert(tab(&[kk, &k[3], &k[4]]), x);
            continue;
        }
        if nf == 5 && kk == b"slashCommands" {
            v.insert(tab(&[b"sc", &k[3]]), x);
            continue;
        }
        if nf == 7 && kk == b"skills" && k[3] == b"skillFrontmatter" {
            top(&mut n, b"sk", &k[4]);
            v.insert(tab(&[b"sk", &k[4], &k[5]]), x);
        }
    }
    let tg = |k: &[u8]| t.get(k).cloned().unwrap_or_default();
    let vg = |a: &[u8], i: usize, f: &[u8]| v.get(&tab(&[a, i.to_string().as_bytes(), f])).cloned().unwrap_or_default();
    let cnt = |k: &[u8]| n.get(k).copied().unwrap_or(0.0);
    let tot = tg(b"totalTokens");
    if !err.is_empty() || tot.is_empty() {
        row!(r, "H\tprobe_error\t", if !err.is_empty() { err } else { "Claude Code 沒有給 context 的細項".as_bytes().to_vec() });
        return;
    }
    row!(r, "H\tprobe_total\t", tot);
    row!(r, "H\tprobe_max\t", tg(b"maxTokens"));
    row!(r, "H\tprobe_model\t", tg(b"model"));
    if tg(b"isAutoCompactEnabled") == b"true" {
        row!(r, "H\tthreshold\t", tg(b"autoCompactThreshold"));
    }
    let upto = |x: f64| 1..=(x.max(0.0) as usize);
    for i in upto(cnt(b"categories")) {
        let (id, tk) = (vg(b"categories", i, b"id"), vg(b"categories", i, b"tokens"));
        let mut kind = vg(b"categories", i, b"kind");
        if kind.is_empty() {
            kind = if vg(b"categories", i, b"isDeferred") == b"true" { b"deferred".to_vec() } else { b"used".to_vec() };
        }
        if kind == b"free" {
            continue;
        }
        if id == b"messages" {
            row!(r, "H\tmsgs\t", tk);
        }
        if kind == b"buffer" {
            row!(r, "H\tbuffer\t", tk);
        } else {
            row!(r, "C\t", id, "\t", vg(b"categories", i, b"name"), "\t", tk, "\t", kind, "\t0");
        }
    }
    row!(r, "G\tmemory\t\t0");
    for i in upto(cnt(b"memoryFiles")) {
        let pth = vg(b"memoryFiles", i, b"path");
        row!(r, "I\tmemory\t", short(&pth), "\t", vg(b"memoryFiles", i, b"tokens"), "\t", vg(b"memoryFiles", i, b"type"), "\t", pth, "\t");
    }
    row!(r, "G\tskills\t\t0");
    for i in upto(cnt(b"sk")) {
        row!(r, "I\tskills\t", vg(b"sk", i, b"name"), "\t", vg(b"sk", i, b"tokens"), "\t", vg(b"sk", i, b"source"), "\t", vg(b"sk", i, b"path"), "\t");
    }
    row!(r, "G\tmcp\t\t0");
    let nt = cnt(b"mcpTools");
    let (mut st, mut sn) = (Od::default(), Od::default());
    for i in upto(nt) {
        let sv = vg(b"mcpTools", i, b"serverName");
        st.add(&sv, val(&vg(b"mcpTools", i, b"tokens")));
        sn.add(&sv, 1.0);
    }
    for (sv, x) in &st.0 {
        row!(r, "I\tmcp\t", sv, "\t", num(*x), "\t", num(sn.get(sv)), " 個工具\t\t");
    }
    for i in upto(nt) {
        let ld: &str = if vg(b"mcpTools", i, b"isLoaded") == b"true" { "已載入" } else { "延後載入" };
        row!(r, "I\tmcp\t", vg(b"mcpTools", i, b"name"), "\t", vg(b"mcpTools", i, b"tokens"), "\t", ld, "\t\t", vg(b"mcpTools", i, b"serverName"));
    }
    row!(r, "G\tagents\t\t0");
    for i in upto(cnt(b"agents")) {
        let mut an = vg(b"agents", i, b"agentType");
        if an.is_empty() {
            an = vg(b"agents", i, b"name");
        }
        row!(r, "I\tagents\t", an, "\t", vg(b"agents", i, b"tokens"), "\t", vg(b"agents", i, b"source"), "\t\t");
    }
    let sc = |f: &[u8]| v.get(&tab(&[b"sc", f])).cloned().unwrap_or_default();
    if val(&sc(b"tokens")) > 0.0 {
        row!(r, "G\tcommands\t\t0");
        row!(r, "I\tcommands\t", sc(b"includedCommands"), " 個指令\t", sc(b"tokens"), "\t\t\t");
    }
}
#[derive(Default)]
struct Said {
    user: f64,
    meta: f64,
    reply: f64,
    summ: f64,
    tc: Od,
    tr: Od,
    tn: Od,
    at: Od,
}
const CLAUDE_SKIP_AT: &[&[u8]] = &[b"skill_listing", b"instructions", b"deferred_tools_delta", b"deferred_tools_record", b"mcp_instructions_delta", b"agent_listing_delta", b"prompt_snapshot", b"thinking_drop", b"credential_org"];
/// Claude-Content: a user line from its "content" on (up to its "uuid")
fn claude_content(l: &[u8]) -> &[u8] {
    let x = index_of(l, b"\"content\":").map_or(l, |i| &l[i..]);
    index_of(x, b"},\"uuid\":\"").map_or(x, |j| &x[..j + 1])
}
/// Claude-MsgScan: what was said since the last compaction (the transcript), by kind and by tool (thinking from earlier
/// turns is not counted: the API drops it; attachments Claude Code counts elsewhere neither)
fn claude_scan(f: &[u8]) -> Said {
    let mut a = Said::default();
    let mut idn: HashMap<B, B> = HashMap::new();
    let Some(ls) = stream(f) else { return a };
    let has = |l: &[u8], k: &[u8]| index_of(l, k).is_some();
    for l in &ls {
        let l = l.as_slice();
        if has(l, b"\"isSidechain\":true") {
            continue;
        }
        if has(l, b"\"type\":\"system\"") && has(l, b"\"compact_boundary\"") {
            a = Said::default();
            continue;
        }
        if has(l, b"\"type\":\"attachment\"") {
            let Some(i) = index_of(l, b"\"rendered\":[") else { continue };
            let k = strv(index_of(l, b"\"attachment\":{").map_or(l, |j| &l[j..]), b"type").to_vec();
            if k.is_empty() || CLAUDE_SKIP_AT.contains(&k.as_slice()) {
                continue;
            }
            let x = &l[i..];
            let x = index_of(x, b",\"renderedRole\"").map_or(x, |j| &x[..j + 1]);
            a.at.add(&k, wt(x));
            continue;
        }
        if has(l, b"\"type\":\"assistant\"") {
            let Some(j) = index_of(l, b"\"content\":[") else { continue };
            for b in blocks(l, j + 10) {
                // (some gateways send the keys in a different order: "id" before "type")
                let ty = b.get(b"type");
                if ty == b"text" {
                    a.reply += bytes4(b.get(b"text"));
                } else if ty == b"tool_use" || ty == b"server_tool_use" {
                    let nm = unesc(b.get(b"name"));
                    idn.insert(b.get(b"id").to_vec(), nm.clone());
                    a.tc.add(&nm, wt(&b.t));
                    a.tn.add(&nm, 1.0);
                }
            }
            continue;
        }
        if has(l, b"\"type\":\"user\"") {
            let x = claude_content(l);
            if has(l, b"\"isCompactSummary\":true") {
                a.summ += wt(x);
                continue;
            }
            if has(x, b"\"tool_use_id\":\"") {
                if let Some(j) = index_of(x, b"\"content\":[") {
                    let mut hit = false;
                    for b in blocks(x, j + 10) {
                        if b.get(b"type") != b"tool_result" {
                            continue;
                        }
                        let nm = idn.get(b.get(b"tool_use_id")).cloned().unwrap_or_else(|| b"?".to_vec());
                        a.tr.add(&nm, wt(&b.t));
                        hit = true;
                    }
                    if hit {
                        continue;
                    }
                }
            }
            if has(l, b"\"isMeta\":true") {
                a.meta += wt(x);
            } else {
                a.user += wt(x);
            }
        }
    }
    a
}
/// Claude-MsgRows: the rows of what was said, scaled to TARGET -> its own total
fn claude_msg_rows(a: &Said, target: &[u8], r: &mut Vec<B>) -> f64 {
    let (tcs, trs, ats) = (a.tc.sum(), a.tr.sum(), a.at.sum());
    let all = a.user + a.meta + a.reply + a.summ + tcs + trs + ats;
    let f = if !target.is_empty() && val(target) > 0.0 && all > 0.0 { val(target) / all } else { 1.0 };
    row!(r, "G\tmsgs\t\t1");
    for (k, x) in [("你的訊息", a.user), ("系統附加的提示", a.meta), ("回覆", a.reply), ("工具呼叫", tcs), ("工具結果", trs), ("附加內容", ats)] {
        row!(r, "I\tmsgs\t", k, "\t", num(rnd(x * f)), "\t\t\t");
    }
    if a.summ > 0.0 {
        row!(r, "I\tmsgs\t壓縮後的摘要\t", num(rnd(a.summ * f)), "\t\t\t");
    }
    row!(r, "G\ttool_results\t\t1");
    for k in a.tc.keys_with(&a.tr) {
        row!(r, "I\ttool_results\t", k, "\t", num(rnd((a.tc.get(&k) + a.tr.get(&k)) * f)), "\t", num(a.tn.get(&k)), " 次\t\t");
    }
    row!(r, "G\tattachments\t\t1");
    for (k, x) in &a.at.0 {
        row!(r, "I\tattachments\t", k, "\t", num(rnd(x * f)), "\t\t\t");
    }
    rnd(all)
}
fn int_of(x: &[u8]) -> i64 {
    let d = x.strip_prefix(b"-").unwrap_or(x);
    if !d.is_empty() && d.iter().all(u8::is_ascii_digit) {
        s(x).parse().unwrap_or(0)
    } else {
        0
    }
}
/// Claude-Detail: the rows for a Claude Code
fn claude_detail(pid: &[u8], dir: &[u8], r: &mut Vec<B>) {
    let live = claude_ctx(pid, dir);
    let (lu, lw, lm) = (num_of(b"used", &live), num_of(b"window", &live), str_of(b"model", &live));
    for x in ["H\ttool\tclaude", "H\tcompact\t/compact", "H\twith_text\t1", "H\tclear\t/clear"] {
        r.push(x.as_bytes().to_vec());
    }
    let (sid, mut cwd, tp) = claude_where(pid, dir).unwrap_or_default();
    if cwd.is_empty() {
        cwd = dir.to_vec();
    }
    row!(r, "H\tsession\t", sid);
    let why;
    let mut pr: Vec<B> = Vec::new();
    let mut acc: Option<Said> = None;
    if sid.is_empty() {
        why = "找不到這個 Claude 的 session".as_bytes().to_vec();
    } else if env("KIT_CTX_PROBE") == b"0" {
        why = "沒有問 Claude Code（KIT_CTX_PROBE=0）".as_bytes().to_vec();
    } else {
        // Claude Code is asked while the transcript is read (each takes a second or two on a long conversation)
        let ph = probe_start(&sid, &cwd);
        if !tp.is_empty() {
            acc = Some(claude_scan(&tp));
        }
        let probe = probe_end(ph);
        if probe.is_empty() {
            let t = env("KIT_CTX_PROBE_TIMEOUT");
            why = cat(&["Claude Code 沒有回答（太舊、沒裝在 PATH 上，或超過 ".as_bytes(), if t.is_empty() { b"30" } else { &t }, " 秒）".as_bytes()]);
        } else {
            probe_rows(&probe, &mut pr);
            why = row_h(&pr, b"probe_error");
        }
    }
    if acc.is_none() && !tp.is_empty() {
        acc = Some(claude_scan(&tp));
    }
    if !why.is_empty() {
        // Claude Code's own split is not there: the live total, and what was said estimated from the transcript
        row!(r, "H\terror\t", why);
        row!(r, "H\tsource\t", str_of(b"source", &live));
        row!(r, "H\tmodel\t", lm);
        row!(r, "H\texact\t0");
        let mut msgs = acc.as_ref().map_or(0.0, |a| claude_msg_rows(a, b"", &mut Vec::new()));
        if !lu.is_empty() && msgs > val(&lu) {
            msgs = val(&lu);
        }
        if let Some(a) = &acc {
            claude_msg_rows(a, &num(msgs), r);
        }
        row!(r, "H\tused\t", lu);
        row!(r, "H\twindow\t", lw);
        if !lu.is_empty() {
            row!(r, "C\tsystem_prompt\t=系統提示、工具、記憶檔、Skills（估算）\t", num(val(&lu) - msgs), "\tused\t1");
            row!(r, "C\tmessages\t\t", num(msgs), "\tused\t1");
            if !lw.is_empty() && int_of(&lw) > int_of(&lu) {
                row!(r, "C\tfree_space\t\t", (int_of(&lw) - int_of(&lu)).to_string(), "\tfree\t0");
            }
        }
        row!(r, "H\tnote\t細項是從對話紀錄估的（大小 ÷ 4），只看得出對話裡各種內容大概佔多少。");
        return;
    }
    let (tot, max, mut mdl, msgs, buf, thr) = (row_h(&pr, b"probe_total"), row_h(&pr, b"probe_max"), row_h(&pr, b"probe_model"), row_h(&pr, b"msgs"), row_h(&pr, b"buffer"), row_h(&pr, b"threshold"));
    if mdl.is_empty() {
        mdl = lm;
    }
    let mut w = setting_window(&mdl);
    if w.is_empty() {
        w = max;
    }
    if w.is_empty() {
        w = lw;
    }
    // the live number (status line / transcript) is what the agent really has; a fresh process may not see all of it (MCP
    // servers it did not start, what came since): the difference is its own row
    let (mut used, mut other) = (tot.clone(), 0i64);
    if !lu.is_empty() && crate::sh::digits(&tot) && int_of(&lu) > int_of(&tot) {
        used = lu.clone();
        other = int_of(&lu) - int_of(&tot);
    }
    row!(r, "H\tsource\tget_context_usage");
    row!(r, "H\tmodel\t", mdl);
    row!(r, "H\texact\t1");
    row!(r, "H\tused\t", used);
    row!(r, "H\twindow\t", w);
    if !thr.is_empty() {
        row!(r, "H\tcompact_at\t", thr);
    }
    r.extend(pr.iter().filter(|x| !x.starts_with(b"H\t")).cloned());
    if other > 0 {
        row!(r, "C\tother\t\t", other.to_string(), "\tused\t0");
    }
    if !buf.is_empty() {
        row!(r, "C\tautocompact_buffer\t\t", buf, "\tbuffer\t0");
    }
    let free = (int_of(&w) - int_of(&used) - int_of(&buf)).max(0);
    row!(r, "C\tfree_space\t\t", free.to_string(), "\tfree\t0");
    if let Some(a) = &acc {
        claude_msg_rows(a, if msgs.is_empty() { b"0" } else { &msgs }, r);
    }
    row!(r, "H\tnote\t分類是 Claude Code 自己算的；「對話內容」「工具」「附加內容」的細項是從對話紀錄估的（大小 ÷ 4，一張圖約 1600），照比例對到 Claude 算的總數。");
}

// ---------- Codex ----------
/// Codex-InstrFiles: the AGENTS.md files Codex reads for DIR: its own (~/.codex), then each folder from the git root down
fn codex_instr_files(dir: &[u8]) -> Vec<B> {
    let mut o = Vec::new();
    let pick = |d: &[u8], note: &str, o: &mut Vec<B>| {
        let x = join(d, b"AGENTS.override.md");
        let f = if size(&x) > 0 { x } else { join(d, b"AGENTS.md") };
        files_of(note.as_bytes(), &[f], o);
    };
    pick(&codex_home(), "Codex 帳號", &mut o);
    if !dir.is_empty() {
        for d in up_to_git(dir) {
            if !d.is_empty() {
                pick(&d, "資料夾", &mut o);
            }
        }
    }
    o
}
#[derive(Default)]
struct CodexS {
    sysd: f64,
    instr: f64,
    skills: f64,
    mcpl: f64,
    user: f64,
    reply: f64,
    other: f64,
    comp: f64,
    tc: Od,
    tr: Od,
    tn: Od,
    sk: Vec<(B, f64, B, B)>,
    dl: Vec<(B, f64)>,
}
#[derive(Default)]
struct CodexT {
    nsw: Od,
    nso: Vec<B>,
    tw: Od,
    tlo: Vec<(B, Vec<B>)>,
    ns: B,
}
impl CodexT {
    fn list(&self, ns: &[u8]) -> &[B] {
        self.tlo.iter().find(|e| e.0 == ns).map_or(&[], |e| &e.1)
    }
}
/// Codex-Tools: the tools Codex lists (the last list counts), by namespace
fn codex_tools(t: &mut CodexT, x: &[u8]) {
    *t = CodexT::default();
    let x = index_of(x, b"\"tools\":[").map_or(x, |i| &x[i..]);
    for pc in parts(x, ns_at) {
        let (ty, nm, w) = (strv(pc, b"type"), unesc(strv(pc, b"name")), bytes4(pc));
        if ty == b"namespace" {
            t.ns = nm.clone();
            if !t.nsw.has(&nm) {
                t.nso.push(nm.clone());
            }
            t.nsw.add(&nm, w);
        } else if !t.ns.is_empty() {
            let key = cat(&[&t.ns, b"\t", &nm]);
            if !t.tw.has(&key) {
                match t.tlo.iter_mut().find(|e| e.0 == t.ns) {
                    Some(e) => e.1.push(nm.clone()),
                    None => t.tlo.push((t.ns.clone(), vec![nm.clone()])),
                }
            }
            t.tw.add(&key, w);
        } else {
            if !t.nsw.has(&nm) {
                t.nso.push(nm.clone());
            }
            t.nsw.add(&nm, w);
        }
    }
}
/// Codex-Skills: the skills Codex lists, with the folder each is in
fn codex_skills(st: &mut CodexS, root: &mut Vec<(B, B)>, v: &[u8]) {
    // - `r[0-9]+` = `[^`]*`
    let mut q = 0;
    while let Some(i) = index_of(&v[q..], b"- `r") {
        let b = q + i + 4;
        let d = v[b..].iter().take_while(|c| c.is_ascii_digit()).count();
        if d > 0 && v[b + d..].starts_with(b"` = `") {
            let vs = b + d + 5;
            if let Some(e) = v[vs..].iter().position(|&c| c == b'`') {
                let k = v[b - 1..b + d].to_vec();
                root.retain(|x| x.0 != k);
                root.push((k, v[vs..vs + e].to_vec()));
                q = vs + e + 1;
                continue;
            }
        }
        q += i + 1;
    }
    let Some(i) = index_of(v, b"### Available skills") else { return };
    for e in item_split(&v[i..]).into_iter().skip(1) {
        let e = index_of(e, b"\\n</skills_instructions>").map_or(e, |k| &e[..k]);
        let nm = index_of(e, b": ").map_or(&b""[..], |q| &e[..q]);
        let mut rel = B::new();
        if let Some(a) = index_of(e, b"(file: ") {
            if let Some(z) = e[a + 7..].iter().position(|&c| c == b')') {
                rel = e[a + 7..a + 7 + z].to_vec();
            }
        }
        let q = rel.iter().position(|&c| c == b'/');
        let k = q.map_or(B::new(), |q| rel[..q].to_vec());
        let rt = root.iter().find(|x| x.0 == k).map(|x| x.1.clone());
        if let (Some(r), Some(q)) = (&rt, q) {
            rel = cat(&[r, &rel[q..]]);
        }
        st.sk.push((unesc(nm), bytes4(e), unesc(&rel), rt.map_or(B::new(), |r| short(&unesc(&r)))));
    }
}
/// Codex-Scan: the rollout -> rows
fn codex_scan(f: &[u8], total: &[u8], window: &[u8], files: &[B], mcp: &[B], r: &mut Vec<B>) {
    let mut st = CodexS::default();
    let mut t = CodexT::default();
    let (mut base, mut bstart, mut dup) = (0.0, B::new(), false);
    let mut cn: HashMap<B, B> = HashMap::new();
    let mut root: Vec<(B, B)> = Vec::new();
    let mut conf: Vec<B> = Vec::new();
    for x in mcp {
        if !x.is_empty() && !conf.contains(x) {
            conf.push(x.clone());
        }
    }
    let reset = |st: &mut CodexS| *st = CodexS::default();
    for l in stream(f).unwrap_or_default() {
        let l = l.as_slice();
        let tt = type_of(l);
        let pt: &[u8] = index_of(l, b"\"payload\":{\"type\":\"").map_or(b"", |i| {
            let x = &l[i + 19..];
            x.iter().position(|&c| c == b'"').map_or(b"", |q| &x[..q])
        });
        if tt == b"session_meta" {
            if let Some(i) = index_of(l, b"\"base_instructions\":") {
                let b = &l[i..];
                let bt = if b.starts_with(b"\"base_instructions\":{") { strv(b, b"text") } else { strv(b, b"base_instructions") };
                base = bytes4(bt);
                bstart = bt[..bt.len().min(80)].to_vec();
            }
            continue;
        }
        if tt == b"compacted" {
            reset(&mut st);
            st.comp = bytes4(l);
            continue;
        }
        if tt != b"response_item" {
            continue;
        }
        match pt {
            b"message" => {
                let role = strv(l, b"role");
                if role == b"user" {
                    st.user += imgs(l) * 1600.0;
                }
                let mut q = 0;
                while let Some((_, b, e)) = strv_at(l, b"text", q) {
                    q = e + 1;
                    let v = &l[b..e];
                    let n = bytes4(v);
                    match role {
                        b"developer" => {
                            if !bstart.is_empty() && v[..v.len().min(80)] == bstart[..] {
                                st.sysd += n;
                                dup = true;
                            } else if v.starts_with(b"<skills_instructions>") {
                                st.skills += n;
                                codex_skills(&mut st, &mut root, v);
                            } else if v.starts_with(b"<tools>") {
                                st.mcpl += n;
                                for e in item_split(v).into_iter().skip(1) {
                                    let nm = e.iter().position(|&c| c == b':').map_or(&b""[..], |q| &e[..q]);
                                    st.dl.push((unesc(nm), bytes4(e)));
                                }
                            } else {
                                st.sysd += n;
                            }
                        }
                        b"user" => {
                            if v.starts_with(b"# AGENTS.md instructions") || v.starts_with(b"<user_instructions>") {
                                st.instr += n;
                            } else if v.starts_with(b"<environment_context>") {
                                st.sysd += n;
                            } else {
                                st.user += n;
                            }
                        }
                        b"assistant" => st.reply += n,
                        _ => st.other += n,
                    }
                }
            }
            b"reasoning" => {}
            b"function_call" | b"custom_tool_call" => {
                let nm = unesc(strv(l, b"name"));
                cn.insert(strv(l, b"call_id").to_vec(), nm.clone());
                st.tc.add(&nm, bytes4(strv(l, if pt == b"function_call" { b"arguments" } else { b"input" })));
                st.tn.add(&nm, 1.0);
            }
            b"function_call_output" | b"custom_tool_call_output" => {
                let nm = cn.get(strv(l, b"call_id")).cloned().unwrap_or_else(|| b"?".to_vec());
                st.tr.add(&nm, wt(index_of(l, b"\"output\":").map_or(l, |i| &l[i..])));
            }
            b"local_shell_call" | b"web_search_call" | b"tool_search_call" => {
                let nm = &pt[..pt.len() - 5];
                st.tc.add(nm, bytes4(l));
                st.tn.add(nm, 1.0);
            }
            b"additional_tools" => codex_tools(&mut t, l),
            b"compaction" | b"compaction_summary" => {
                reset(&mut st);
                st.comp = bytes4(l);
            }
            _ => st.other += bytes4(l),
        }
    }
    let (tcs, trs) = (st.tc.sum(), st.tr.sum());
    let (mut stl, mut mcpt) = (0.0, 0.0);
    let mut nst = Od::default();
    let mut ism: HashMap<B, bool> = HashMap::new();
    for ns in &t.nso {
        let mut nw = t.nsw.get(ns);
        for nm in t.list(ns) {
            nw += t.tw.get(&cat(&[ns, b"\t", nm]));
        }
        nst.add(ns, nw);
        let m = ns.starts_with(b"mcp__") || conf.contains(ns);
        ism.insert(ns.clone(), m);
        if m {
            mcpt += nw;
        } else {
            stl += nw;
        }
    }
    mcpt += st.mcpl;
    let order: [&[u8]; 7] = [b"system_prompt", b"instructions", b"skills", b"system_tools", b"mcp_tools", b"messages", b"compaction"];
    let raw = [if dup { 0.0 } else { base } + st.sysd, st.instr, st.skills, stl, mcpt, st.user + st.reply + tcs + trs + st.other, st.comp];
    let all: f64 = raw.iter().sum();
    let tv = val(total);
    let has = !total.is_empty() && tv > 0.0 && all > 0.0;
    let f = if has { tv / all } else { 1.0 };
    let mut sc = [0.0f64; 7];
    let (mut big, mut sum) = (usize::MAX, 0.0);
    for k in 0..7 {
        sc[k] = rnd(raw[k] * f);
        sum += sc[k];
        if big == usize::MAX || sc[k] > sc[big] {
            big = k;
        }
    }
    if has {
        sc[big] += tv - sum;
    }
    if total.is_empty() {
        row!(r, "H\tused\t", num(rnd(all)));
    }
    for k in 0..7 {
        row!(r, "C\t", order[k], "\t\t", num(sc[k]), "\tused\t1");
    }
    if !window.is_empty() && val(window) > 0.0 {
        let fr = val(window) - if !total.is_empty() && tv > 0.0 { tv } else { rnd(all) };
        row!(r, "C\tfree_space\t\t", num(if fr > 0.0 { fr } else { 0.0 }), "\tfree\t0");
    }
    // the AGENTS.md files: their sizes, scaled to what the instructions came to
    let fsum: f64 = files.iter().map(|x| x.split(|&c| c == b'\t').collect::<Vec<_>>()).filter(|y| y.len() >= 3).map(|y| val(y[1]) / 4.0).sum();
    row!(r, "G\tinstructions\t\t1");
    for x in files {
        let y: Vec<&[u8]> = x.split(|&c| c == b'\t').collect();
        if y.len() < 3 {
            continue;
        }
        let tk = if st.instr > 0.0 && fsum > 0.0 { num(rnd(val(y[1]) / 4.0 * sc[1] / fsum)) } else { B::new() };
        let note: &[u8] = if st.instr > 0.0 { y[2] } else { "這次對話沒讀到".as_bytes() };
        row!(r, "I\tinstructions\t", short(y[0]), "\t", tk, "\t", note, "\t", y[0], "\t");
    }
    row!(r, "G\tskills\t\t1");
    for e in &st.sk {
        let tk = if st.skills > 0.0 { num(rnd(e.1 * sc[2] / st.skills)) } else { B::new() };
        row!(r, "I\tskills\t", e.0, "\t", tk, "\t", e.3, "\t", e.2, "\t");
    }
    row!(r, "G\ttools\t\t1");
    row!(r, "G\tmcp\t\t1");
    let mut seen: HashSet<B> = HashSet::new();
    for ns in &t.nso {
        let g: &str = if ism[ns] { "mcp" } else { "tools" };
        let lst = t.list(ns);
        row!(r, "I\t", g, "\t", ns, "\t", num(rnd(nst.get(ns) * f)), "\t", lst.len().to_string(), " 個工具\t\t");
        for nm in lst {
            row!(r, "I\t", g, "\t", nm, "\t", num(rnd(t.tw.get(&cat(&[ns, b"\t", nm])) * f)), "\t\t\t", ns);
        }
        seen.insert(ns.clone());
    }
    for e in &st.dl {
        row!(r, "I\tmcp\t", e.0, "\t", num(rnd(e.1 * f)), "\t延後載入（只放名字和說明）\t\t");
        seen.insert(e.0.clone());
    }
    for k in &conf {
        if !seen.contains(k) && !seen.contains(&cat(&[b"mcp__", k])) {
            row!(r, "I\tmcp\t", k, "\t\t設定裡有，這次對話沒看到它的工具\t\t");
        }
    }
    row!(r, "G\tmsgs\t\t1");
    for (k, x) in [("你的訊息", st.user), ("回覆", st.reply), ("工具呼叫", tcs), ("工具結果", trs), ("其他", st.other)] {
        row!(r, "I\tmsgs\t", k, "\t", num(rnd(x * f)), "\t\t\t");
    }
    row!(r, "G\ttool_results\t\t1");
    for k in st.tc.keys_with(&st.tr) {
        row!(r, "I\ttool_results\t", k, "\t", num(rnd((st.tc.get(&k) + st.tr.get(&k)) * f)), "\t", num(st.tn.get(&k)), " 次\t\t");
    }
}
/// ^[ \t\r\n\f\v]*\[mcp_servers\.([^\].]*)\][ \t\r\n\f\v]*$ : the name ("s taken out)
fn toml_mcp(l: &[u8]) -> Option<B> {
    let ws = |c: &u8| matches!(c, b' ' | b'\t' | b'\r' | b'\n' | 0x0b | 0x0c);
    let a = l.iter().take_while(|c| ws(c)).count();
    let e = l.len() - l[a..].iter().rev().take_while(|c| ws(c)).count();
    let m = l[a..e].strip_prefix(b"[mcp_servers.")?.strip_suffix(b"]")?;
    (!m.iter().any(|&c| c == b']' || c == b'.')).then(|| m.iter().copied().filter(|&c| c != b'"').collect())
}
/// Codex-Detail: the rows for a Codex
fn codex_detail(dir: &[u8], r: &mut Vec<B>, pid: &[u8]) {
    for x in ["H\ttool\tcodex", "H\tcompact\t/compact", "H\twith_text\t0", "H\tclear\t/new", "H\tsource\trollout", "H\texact\t0"] {
        r.push(x.as_bytes().to_vec());
    }
    let Some(f) = codex_rollout(dir, pid) else {
        row!(r, "H\terror\t找不到這個資料夾的 Codex 對話紀錄（~/.codex/sessions）");
        return;
    };
    let f = pb(&f);
    let c = codex_ctx(dir, pid);
    let (u, w) = (num_of(b"used", &c), num_of(b"window", &c));
    row!(r, "H\tmodel\t", str_of(b"model", &c));
    row!(r, "H\tused\t", u);
    row!(r, "H\twindow\t", w);
    row!(r, "H\tpct\t", num_of(b"pct", &c));
    let tail: i64 = s(&env("KIT_CTX_DETAIL_TAIL")).parse().ok().filter(|_| crate::sh::digits(&env("KIT_CTX_DETAIL_TAIL"))).unwrap_or(33554432);
    if size(&f) > tail {
        row!(r, "H\tbig\t1");
    }
    let cf = join(&codex_home(), b"config.toml");
    let mcp: Vec<B> = crate::nf::read(p(&cf)).map(|t| t.split(|&c| c == b'\n').filter_map(toml_mcp).collect()).unwrap_or_default();
    codex_scan(&f, &u, &w, &codex_instr_files(dir), &mcp, r);
    row!(r, "H\tnote\t總數是 Codex 自己記的（最後一次 token_count）；分到各類是從對話紀錄估的（大小 ÷ 4），照比例對到總數。Codex 自己顯示的 % 會先扣掉 12000（它的基本用量）。");
}

// ---------- omp ----------
/// Omp-Levels: the folders omp looks in for a folder's AGENTS.md / CLAUDE.md, DIR first
fn omp_levels(d: &[u8]) -> Vec<B> {
    let (mut list, mut a, mut git, home) = (Vec::new(), d.to_vec(), false, uhome());
    let und = same_path(d, &home) || under(d, &home);
    while !a.is_empty() {
        if und && same_path(&a, &home) {
            if !git {
                list.push(a.clone());
            }
            break;
        }
        list.push(a.clone());
        if exists(&join(&a, b".git")) {
            git = true;
            if !und {
                break;
            }
        }
        let u = parent(&a);
        if u.is_empty() || u == a {
            break;
        }
        a = u;
    }
    list
}
/// Omp-Nat: the nearest folder (from DIR up) whose .omp has something in it
fn omp_nat(d: &[u8]) -> B {
    let mine = join(&uhome(), b".omp");
    for x in omp_levels(d) {
        let o = join(&x, b".omp");
        if same_path(&o, &mine) || !is_dir(&o) {
            continue;
        }
        if crate::nf::read_dir(p(&o)).is_ok_and(|mut r| r.next().is_some()) {
            return x;
        }
    }
    B::new()
}
/// Omp-Pick: the one file omp reads at A's level
fn omp_pick(a: &[u8], d: &[u8], nat: &[u8]) -> B {
    let mut c = Vec::new();
    if !nat.is_empty() && same_path(a, nat) {
        c.push(join(&join(a, b".omp"), b"AGENTS.md"));
    }
    if same_path(a, d) {
        c.push(join(&join(a, b".claude"), b"CLAUDE.md"));
    }
    c.extend([join(&join(a, b".agents"), b"AGENTS.md"), join(a, b"AGENTS.md"), join(a, b"CLAUDE.md")]);
    c.into_iter().find(|f| size(f) > 0).unwrap_or_default()
}
/// Omp-InstrFiles: the instruction files omp reads for DIR
fn omp_instr_files(dir: &[u8]) -> Vec<B> {
    let mut o = Vec::new();
    let h = uhome();
    let om = omp_home();
    if let Some(f) = [join(&om, b"AGENTS.md"), join(&join(&h, b".agent"), b"AGENTS.md"), join(&join(&h, b".agents"), b"AGENTS.md")].into_iter().find(|f| size(f) > 0) {
        files_of("omp 帳號".as_bytes(), &[f], &mut o);
    }
    files_of("omp 帳號".as_bytes(), &[join(&om, b"RULES.md")], &mut o);
    if !dir.is_empty() {
        let nat = omp_nat(dir);
        let mut lev = omp_levels(dir);
        lev.reverse();
        for d in lev {
            let f = omp_pick(&d, dir, &nat);
            if !f.is_empty() {
                files_of("資料夾".as_bytes(), &[f], &mut o);
            }
        }
        if !nat.is_empty() {
            files_of("資料夾".as_bytes(), &[join(&join(&nat, b".omp"), b"RULES.md")], &mut o);
        }
    }
    o
}
/// Omp-SkillFiles: "name TAB bytes TAB path TAB where" for the skills omp may list (their name and description; where: the
/// skill's folder name)
fn omp_skill_files(dir: &[u8]) -> Vec<B> {
    let (mut o, mut seen) = (Vec::new(), HashSet::new());
    let h = uhome();
    let agents = join(&join(&h, b".agents"), b"skills");
    let mut ds = vec![join(&omp_home(), b"skills"), agents.clone()];
    if !dir.is_empty() {
        let nat = omp_nat(dir);
        if !nat.is_empty() {
            ds.push(join(&join(&nat, b".omp"), b"skills"));
        }
        for d in omp_levels(dir) {
            let x = join(&join(&d, b".agents"), b"skills");
            if !same_path(&x, &agents) {
                ds.push(x);
            }
            let x = join(&d, b".claude");
            if !same_path(&x, &claude_home()) {
                ds.push(join(&x, b"skills"));
            }
        }
    }
    for d in ds {
        if !is_dir(&d) {
            continue;
        }
        let mut subs: Vec<B> = crate::nf::read_dir(p(&d)).map(|r| r.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().into_encoded_bytes()).filter(|n| !n.starts_with(b".")).collect()).unwrap_or_default();
        subs.sort();
        for n in subs {
            let f = join(&join(&d, &n), b"SKILL.md");
            let Ok(text) = crate::nf::read(p(&f)) else { continue };
            let text = text.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&text);
            let (mut nn, mut de, mut c) = (B::new(), B::new(), 0);
            for l in text.split(|&c| c == b'\n') {
                if l == b"---" {
                    c += 1;
                    if c == 2 {
                        break;
                    }
                    continue;
                }
                let skip = |x: &[u8]| x.iter().skip_while(|c| **c == b' ' || **c == b'\t').copied().collect::<B>();
                if c == 1 {
                    if let Some(x) = l.strip_prefix(b"name:") {
                        nn = skip(x);
                    }
                    if let Some(x) = l.strip_prefix(b"description:") {
                        de = skip(x);
                    }
                }
            }
            let nm = if nn.is_empty() { n.clone() } else { nn };
            if !seen.insert(nm.clone()) {
                continue;
            }
            o.push(cat(&[&nm, b"\t", (nm.len() + de.len() + 20).to_string().as_bytes(), b"\t", &f, b"\t", &short(&n)]));
        }
    }
    o
}
/// Omp-McpNames: the MCP servers omp has there (its own, the folder's, the folder's Codex ones)
pub(crate) fn omp_mcp_names(dir: &[u8]) -> Vec<B> {
    let mut mcp = Vec::new();
    let mut mf = vec![join(&omp_home(), b"mcp.json")];
    if !dir.is_empty() {
        mf.extend([join(&join(dir, b".omp"), b"mcp.json"), join(dir, b".mcp.json"), join(dir, b"mcp.json"), join(&join(dir, b".claude"), b"mcp.json"), join(&join(dir, b".claude"), b".mcp.json")]);
    }
    for x in mf {
        let Ok(d) = crate::nf::read(p(&x)) else { continue };
        if let Some(k) = crate::json::Doc::parse(&d).ok().and_then(|j| j.keys(b"mcpServers", b".")) {
            mcp.extend(lines(&k).map(|l| l.to_vec()));
        }
    }
    if !dir.is_empty() {
        let cd = join(dir, b".codex");
        let x = join(&cd, b"config.toml");
        if p(&x).is_file() && !same_path(&cd, &codex_home()) {
            for l in crate::nf::read(p(&x)).unwrap_or_default().split(|&c| c == b'\n') {
                let l = l.strip_suffix(b"\r").unwrap_or(l);
                // ^[ \t]*\[mcp_servers\.([^\].]*)\][ \t]*$
                let t: &[u8] = &l[l.iter().take_while(|c| matches!(c, b' ' | b'\t')).count()..];
                let t = &t[..t.len() - t.iter().rev().take_while(|c| matches!(c, b' ' | b'\t')).count()];
                if let Some(m) = t.strip_prefix(b"[mcp_servers.").and_then(|m| m.strip_suffix(b"]")).filter(|m| !m.iter().any(|&c| c == b']' || c == b'.')) {
                    mcp.push(m.iter().copied().filter(|&c| c != b'"').collect());
                }
            }
        }
    }
    mcp
}
/// what is sent (not "details")
fn omp_msg_text(x: &[u8]) -> &[u8] {
    index_of(x, b",\"details\":").map_or(x, |i| &x[..i])
}
/// Omp-DetailScan: the session -> rows
fn omp_scan(f: &[u8], total: &[u8], window: &[u8], files: &[B], skills: &[B], mcp: &[B], r: &mut Vec<B>) {
    let mut ev: Vec<(&'static str, B, f64, i64)> = Vec::new();
    let mut lid: HashMap<B, i64> = HashMap::new();
    let (mut cl, mut keep, mut summ, mut rb, mut nmt, mut tst, mut nr) = (0i64, B::new(), 0.0, false, B::new(), B::new(), 0i64);
    for l in stream(f).unwrap_or_default() {
        let l = l.as_slice();
        nr += 1;
        let id = strv(head(l, 200), b"id");
        if !id.is_empty() {
            lid.insert(id.to_vec(), nr);
        }
        if l.starts_with(b"{\"type\":\"compaction\"") {
            cl = nr;
            keep = strv(l, b"firstKeptEntryId").to_vec();
            summ = bytes4(strv(l, b"summary"));
            rb = false;
            continue;
        }
        if l.starts_with(b"{\"type\":\"reset_boundary\"") {
            cl = nr;
            keep.clear();
            summ = 0.0;
            rb = true;
            continue;
        }
        if l.starts_with(b"{\"type\":\"custom_message\"") {
            ev.push(("at", strv(l, b"customType").to_vec(), wt(omp_msg_text(l)), nr));
            continue;
        }
        if !l.starts_with(b"{\"type\":\"message\"") {
            continue;
        }
        let role = strv(l, b"role");
        let x = omp_msg_text(l);
        match role {
            b"assistant" => {
                if index_of(l, b"\"stopReason\":\"aborted\"").is_some() || index_of(l, b"\"stopReason\":\"error\"").is_some() {
                    continue;
                }
                if let Some(i) = index_of(l, b"\"contextSnapshot\":{") {
                    let cs = &l[i..];
                    nmt = num_after(cs, b"nonMessageTokens", false).unwrap_or_default();
                    tst = num_after(cs, b"toolSchemaTokens", false).unwrap_or_default();
                }
                for pc in parts(x, omp_part_at) {
                    if pc.starts_with(b"{\"type\":\"text\"") {
                        ev.push(("reply", B::new(), bytes4(strv(pc, b"text")), nr));
                    } else if pc.starts_with(b"{\"type\":\"toolCall\"") {
                        ev.push(("tc", unesc(strv(pc, b"name")), wt(pc), nr));
                    }
                }
            }
            b"toolResult" => {
                let mut nm = unesc(strv(l, b"toolName"));
                if nm.is_empty() {
                    nm = b"?".to_vec();
                }
                ev.push(("tr", nm, wt(x), nr));
            }
            b"user" => ev.push(("user", B::new(), wt(x), nr)),
            _ => ev.push(("other", role.to_vec(), wt(x), nr)),
        }
    }
    let mut start = 1;
    if cl != 0 {
        start = cl + 1;
        if let Some(&k) = lid.get(&keep).filter(|_| !keep.is_empty()) {
            if k < cl {
                start = k;
            }
        }
    }
    let (mut tc, mut tr, mut tn, mut at, mut raw) = (Od::default(), Od::default(), Od::default(), Od::default(), Od::default());
    let (mut tcs, mut trs, mut ats) = (0.0, 0.0, 0.0);
    for (k, nm, w, ln) in &ev {
        if *ln < start || *ln == cl {
            continue;
        }
        match *k {
            "tc" => {
                tc.add(nm, *w);
                tn.add(nm, 1.0);
                tcs += w;
            }
            "tr" => {
                tr.add(nm, *w);
                trs += w;
            }
            "at" => {
                at.add(nm, *w);
                ats += w;
            }
            _ => raw.add(k.as_bytes(), *w),
        }
    }
    let (ru, rr, ro) = (raw.get(b"user"), raw.get(b"reply"), raw.get(b"other"));
    let rs = if cl != 0 && !rb { summ } else { 0.0 };
    let all = ru + rr + tcs + trs + ats + ro + rs;
    let fld = |x: &B| x.split(|&c| c == b'\t').map(|y| y.to_vec()).collect::<Vec<B>>();
    let fsz: f64 = files.iter().map(fld).filter(|y| y.len() >= 3).map(|y| val(&y[1]) / 4.0).sum();
    let ssz: f64 = skills.iter().map(fld).filter(|y| y.len() >= 4).map(|y| val(&y[1]) / 4.0).sum();
    let tv = val(total);
    let (mt, fi, sk);
    if !nmt.is_empty() && !total.is_empty() {
        // the numbers omp keeps: what is not the conversation, and of that the tools
        let tools = val(&tst);
        let rest = (val(&nmt) - tools).max(0.0);
        let (mut a, mut b) = (fsz, ssz);
        if a + b > rest && a + b > 0.0 {
            a = rnd(fsz * rest / (fsz + ssz));
            b = rest - a;
        }
        fi = rnd(a);
        sk = rnd(b);
        let sp = rest - fi - sk;
        mt = (tv - val(&nmt)).max(0.0);
        row!(r, "C\tsystem_prompt\t\t", num(sp), "\tused\t1");
        row!(r, "C\tsystem_tools\t\t", num(tools), "\tused\t0");
        row!(r, "C\tinstructions\t\t", num(fi), "\tused\t1");
        row!(r, "C\tskills\t\t", num(sk), "\tused\t1");
    } else {
        let ar = rnd(all);
        let whole = if total.is_empty() { ar } else { tv };
        mt = whole.min(ar);
        let sp = whole - mt;
        fi = 0.0;
        sk = 0.0;
        row!(r, "C\tsystem_prompt\t=系統提示、工具、指示檔、Skills（估算）\t", num(sp), "\tused\t1");
    }
    let f = if all > 0.0 { mt / all } else { 1.0 };
    let cm = rnd(rs * f);
    row!(r, "C\tmessages\t\t", num(mt - cm), "\tused\t1");
    row!(r, "C\tcompaction\t\t", num(cm), "\tused\t1");
    if !window.is_empty() && val(window) > 0.0 && !total.is_empty() {
        let fr = val(window) - tv;
        row!(r, "C\tfree_space\t\t", num(if fr > 0.0 { fr } else { 0.0 }), "\tfree\t0");
    }
    row!(r, "G\tinstructions\t\t1");
    for y in files.iter().map(fld).filter(|y| y.len() >= 3) {
        let tk = if fsz > 0.0 && fi > 0.0 { num(rnd(val(&y[1]) / 4.0 * fi / fsz)) } else { B::new() };
        row!(r, "I\tinstructions\t", short(&y[0]), "\t", tk, "\t", y[2], "\t", y[0], "\t");
    }
    row!(r, "G\tskills\t\t1");
    for y in skills.iter().map(fld).filter(|y| y.len() >= 4) {
        let tk = if ssz > 0.0 && sk > 0.0 { num(rnd(val(&y[1]) / 4.0 * sk / ssz)) } else { B::new() };
        row!(r, "I\tskills\t", y[0], "\t", tk, "\t", y[3], "\t", y[2], "\t");
    }
    row!(r, "G\tmcp\t\t1");
    let mut seen = HashSet::new();
    for x in mcp {
        if !x.is_empty() && seen.insert(x.clone()) {
            row!(r, "I\tmcp\t", x, "\t\t設定的 MCP（它的工具算在「系統工具」）\t\t");
        }
    }
    row!(r, "G\tmsgs\t\t1");
    for (k, x) in [("你的訊息", ru), ("回覆", rr), ("工具呼叫", tcs), ("工具結果", trs), ("附加內容", ats), ("其他", ro)] {
        row!(r, "I\tmsgs\t", k, "\t", num(rnd(x * f)), "\t\t\t");
    }
    if cm > 0.0 {
        row!(r, "I\tmsgs\t壓縮後的摘要\t", num(cm), "\t\t\t");
    }
    row!(r, "G\ttool_results\t\t1");
    for k in tc.keys_with(&tr) {
        row!(r, "I\ttool_results\t", k, "\t", num(rnd((tc.get(&k) + tr.get(&k)) * f)), "\t", num(tn.get(&k)), " 次\t\t");
    }
    row!(r, "G\tattachments\t\t1");
    for (k, x) in &at.0 {
        row!(r, "I\tattachments\t", k, "\t", num(rnd(x * f)), "\t\t\t");
    }
}
/// Omp-Detail: the rows for an omp
fn omp_detail(pid: &[u8], dir: &[u8], r: &mut Vec<B>, now: i64) {
    for x in ["H\ttool\tomp", "H\tcompact\t/compact", "H\twith_text\t1", "H\tclear\t/new", "H\tsource\tsession", "H\texact\t0"] {
        r.push(x.as_bytes().to_vec());
    }
    let Some(f) = crate::open::omp_session(&p(&omp_home()), pid, dir, now).filter(|f| f.is_file()) else {
        row!(r, "H\terror\t找不到這個 omp 的 session（~/.omp/agent/sessions）");
        return;
    };
    let c = omp_ctx_json(&f);
    let (u, w) = (num_of(b"used", &c), num_of(b"window", &c));
    row!(r, "H\tmodel\t", str_of(b"model", &c));
    row!(r, "H\tused\t", u);
    row!(r, "H\twindow\t", w);
    omp_scan(&pb(&f), &u, &w, &omp_instr_files(dir), &omp_skill_files(dir), &omp_mcp_names(dir), r);
    row!(r, "H\tnote\t總數和「系統工具」是 omp 自己記的（最後一次回覆的 context 快照）；其他分類和細項是從檔案和對話紀錄估的（大小 ÷ 4），照比例對到 omp 的數字。指示檔和 skills 是照現在的檔案估的。");
}

/// Ctx-Detail: kit context --detail, the JSON kept a minute (KIT_CTX_DETAIL_TTL) in ctx/detail-<pid>.json
pub(crate) fn detail(pid: &[u8], tool: &[u8], dir: &[u8], fresh: bool) -> i32 {
    let d = ctx_dir();
    let f = d.join(format!("detail-{}.json", s(pid)));
    let now = crate::Kit::from_env().now as i64;
    let ttl = env("KIT_CTX_DETAIL_TTL");
    let ttl = if ttl.is_empty() { b"60".to_vec() } else { ttl };
    if !fresh && f.is_file() {
        let j = chomp(crate::nf::read(&f).unwrap_or_default());
        let at = num_of(b"at", &j);
        let tt = ttl.strip_prefix(b"-").unwrap_or(&ttl);
        if let (Ok(a), true) = (s(&at).parse::<i64>(), !tt.is_empty() && tt.iter().all(u8::is_ascii_digit)) {
            let t: i64 = s(&ttl).parse().unwrap_or(0);
            if now - a < t && now - a >= 0 && str_of(b"tool", &j) == tool {
                put(false, &cat(&[&j, b"\n"]));
                return 0;
            }
        }
    }
    let mut r: Vec<B> = Vec::new();
    match Llm::of(tool) {
        Some(Llm::Claude) => claude_detail(pid, dir, &mut r),
        Some(Llm::Codex) => codex_detail(dir, &mut r, pid),
        Some(Llm::Omp) => omp_detail(pid, dir, &mut r, now),
        None => row!(r, "H\terror\t不是 Claude Code、Codex 或 omp"),
    }
    let j = assemble(&r, now);
    let tmp = d.join(format!("detail-{}.json.{}", s(pid), std::process::id()));
    if crate::nf::create_dir_all(&d).and_then(|_| crate::nf::write(&tmp, cat(&[&j, b"\n"]))).is_ok() && crate::nf::rename(&tmp, &f).is_err() {
        let _ = crate::nf::remove_file(&tmp);
    }
    put(false, &cat(&[&j, b"\n"]));
    0
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn blocks_any_key_order() {
        let l = br#"{"content":[{"text":"x","type":"text"},{"id":"t1","input":{"name":"inner","type":"x"},"name":"Read","type":"tool_use"}]}"#;
        let b = blocks(l, 11);
        assert_eq!(b.len(), 2);
        assert_eq!(b[1].get(b"name"), b"Read");
        assert_eq!(b[1].get(b"type"), b"tool_use");
        assert_eq!(b[0].get(b"text"), b"x");
    }
    #[test]
    fn strv_unesc_wt() {
        assert_eq!(strv(br#"{"a":"x\"y","text":"q\\n"}"#, b"text"), br"q\\n");
        assert_eq!(unesc(br#"a\"b\\c\nd"#), b"a\"b\\c d");
        assert_eq!(wt(br#"{"type":"image","data":"AAAA"}"#), (30.0 - 13.0) / 4.0 + 1600.0);
        assert_eq!(ctx_arg(b"C:\\a b\\"), b"\"C:\\a b\\\\\"".to_vec());
    }
    #[test]
    fn assemble_sorts_and_sums() {
        let rows: Vec<B> = ["H\ttool\tclaude", "H\tused\t50", "H\twindow\t200", "C\tmessages\t\t50\tused\t1", "C\tskills\t\t0\tused\t1", "G\tmcp\t\t0", "I\tmcp\tb\t10\t\t\t", "I\tmcp\ta\t30\t\t\t", "I\tmcp\tt1\t5\t\t\ta"]
            .iter()
            .map(|x| x.as_bytes().to_vec())
            .collect();
        let j = s(&assemble(&rows, 7));
        assert!(j.starts_with(r#"{"tool": "claude", "used": 50, "window": 200, "pct": 25, "source": "", "model": "", "at": 7, "exact": false"#), "{j}");
        assert!(j.contains(r#""categories": [{"id": "messages", "name": "對話訊息", "tokens": 50, "kind": "used", "est": true}]"#), "{j}");
        assert!(j.contains(r#"{"id": "mcp", "name": "MCP（依伺服器）", "tokens": 40, "est": false, "items": [{"name": "a", "tokens": 30, "note": "", "path": "", "items": [{"name": "t1""#), "{j}");
    }
}
