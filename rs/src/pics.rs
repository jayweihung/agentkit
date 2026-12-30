//! kit tab pics TAB (#1215): the pictures in the conversation of the Claude there, whole. Claude Code draws them in its cell
//! small (some 320 dots wide), and that is all a phone showing the cell gets: it finds here the one that was tapped. Read from
//! Claude's own record of the conversation; nothing is written.
use crate::card::B;
use crate::llm::{does, Llm};
use crate::sh::{index_of, put, s, Sh};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

const USE: &str = "用法：kit tab pics <分頁> [--json]；kit tab pics <分頁> <圖的 id>（印那張圖，base64）";
/// the newest ones listed
const MOST: usize = 40;
/// how much of the record's end is read: first, and when that has fewer than MOST
const TAIL: [u64; 2] = [48 << 20, 256 << 20];

struct Pic {
    /// where its base64 is in the record, how long
    at: u64,
    len: usize,
    mime: String,
    size: (u32, u32),
    name: Option<String>,
}

fn letter(c: u8) -> bool {
    c.is_ascii_alphanumeric() || b"+/=".contains(&c)
}
/// the string after KEY in X, up to its closing quote (not one with escapes: base64, a type, an id)
fn after<'a>(x: &'a [u8], key: &[u8]) -> Option<(usize, &'a [u8])> {
    let i = index_of(x, key)? + key.len();
    Some((i, &x[i..i + x[i..].iter().position(|&c| c == b'"')?]))
}
/// width, height of a png, gif, jpeg or webp from its first bytes
fn size(b: &[u8]) -> Option<(u32, u32)> {
    let be = |i: usize| b.get(i..i + 2).map(|x| (x[0] as u32) << 8 | x[1] as u32);
    let le = |i: usize, n: usize| b.get(i..i + n).map(|x| x.iter().rev().fold(0u32, |a, &c| a << 8 | c as u32));
    if b.starts_with(b"\x89PNG") {
        return Some((be(16)? << 16 | be(18)?, be(20)? << 16 | be(22)?));
    }
    if b.starts_with(b"GIF8") {
        return Some((le(6, 2)?, le(8, 2)?));
    }
    if b.starts_with(b"RIFF") && b.get(8..12)? == b"WEBP" {
        return match b.get(12..16)? {
            b"VP8X" => Some((le(24, 3)? + 1, le(27, 3)? + 1)),
            b"VP8 " => Some((le(26, 2)? & 0x3fff, le(28, 2)? & 0x3fff)),
            b"VP8L" => le(21, 4).map(|v| ((v & 0x3fff) + 1, (v >> 14 & 0x3fff) + 1)),
            _ => None,
        };
    }
    if b.starts_with(b"\xff\xd8") {
        let mut i = 2;
        while *b.get(i)? == 0xff {
            let m = *b.get(i + 1)?;
            // a frame's header (SOF0–15, without the tables DHT, JPG, DAC): height, then width
            if (0xc0..=0xcf).contains(&m) && ![0xc4, 0xc8, 0xcc].contains(&m) {
                return Some((be(i + 7)?, be(i + 5)?));
            }
            i += if m == 0xff { 1 } else { 2 + be(i + 2)? as usize };
        }
    }
    None
}
/// the size of the picture this base64 is; none: no picture (a pdf, other words made of the same letters)
fn pic_size(data: &[u8]) -> Option<(u32, u32)> {
    size(&crate::task_w::meet::unb64(&data[..data.len().min(128 << 10) / 4 * 4])?)
}
/// the file the picture at AT (in the line of X from LINE) was read from; none: not from Read, or not sure
fn read_of(x: &[u8], line: usize, at: usize) -> Option<String> {
    const ID: &[u8] = b"\"tool_use_id\":\"";
    let rfind = |x: &[u8], t: &[u8]| x.windows(t.len()).rposition(|w| w == t);
    // several read at once are one line, each picture in its own answer: the last id before this one, that answer not closed yet
    let l = &x[line..at];
    let (i, id) = after(&l[rfind(l, ID)?..], ID)?;
    if id.is_empty() || index_of(&l[rfind(l, ID)? + i + id.len()..], b"]}").is_some() {
        return None;
    }
    let near = &x[line.saturating_sub(8 << 20)..line];
    let call = [b"\"id\":\"", id, b"\",\"name\":\"Read\",\"input\":{\"file_path\":\""].concat();
    after(&near[rfind(near, &call)?..], &call).map(|y| s(y.1))
}
/// the pictures in X, the part of the record that starts at FROM: the newest first, one shown again only once
fn find(x: &[u8], from: u64) -> Vec<Pic> {
    let mut v: Vec<(usize, &[u8], &[u8], usize)> = vec![];
    let mut start = 0;
    for l in x.split_inclusive(|&c| c == b'\n') {
        let (base, mut i) = (start, 0);
        start += l.len();
        // a picture's source is one flat object; in words quoted from elsewhere the quotes are escaped, so this is none of those
        while let Some(k) = index_of(&l[i..], b"\"type\":\"base64\"") {
            let k = i + k;
            i = k + 1;
            let Some(a) = l[..k].iter().rposition(|&c| c == b'{') else { continue };
            let Some(z) = l[k..].iter().position(|&c| c == b'}') else { break };
            let o = &l[a..k + z];
            i = k + z;
            let (Some((d, data)), Some((_, mime))) = (after(o, b"\"data\":\""), after(o, b"\"media_type\":\"")) else { continue };
            if mime.starts_with(b"image/") && !data.is_empty() && data.iter().all(|&c| letter(c)) {
                v.push((base + a + d, data, mime, base));
            }
        }
    }
    let mut out: Vec<Pic> = vec![];
    let mut had: Vec<&[u8]> = vec![];
    for (at, data, mime, line) in v.into_iter().rev() {
        if had.contains(&data) {
            continue;
        }
        had.push(data);
        let Some(size) = pic_size(data) else { continue };
        let name = read_of(x, line, at).map(|f| f.rsplit(['/', '\\']).next().unwrap_or("").to_string()).filter(|f| !f.is_empty());
        out.push(Pic { at: from + at as u64, len: data.len(), mime: s(mime), size, name });
        if out.len() == MOST {
            break;
        }
    }
    out
}
/// the record of the conversation TAB's Claude is in
fn log_of(sh: &Sh, t: &[u8]) -> Option<PathBuf> {
    let ses = sh.tab_get(t, b"session");
    if !does(&sh.tab_get(t, b"tool"), Llm::session_kept) || ses.is_empty() || !ses.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-') {
        return None;
    }
    let d = crate::sh::p(&crate::ctx_detail::claude_home()).join("projects");
    let f = format!("{}.jsonl", s(&ses));
    crate::nf::read_dir(d).ok()?.flatten().map(|e| e.path().join(&f)).find(|p| p.is_file())
}
fn read(f: &Path, at: u64, n: u64) -> std::io::Result<B> {
    let mut h = crate::nf::File::open(f)?;
    h.seek(SeekFrom::Start(at))?;
    let mut b = B::new();
    h.take(n).read_to_end(&mut b)?;
    Ok(b)
}
fn list(f: &Path) -> std::io::Result<Vec<Pic>> {
    let all = std::fs::metadata(f)?.len();
    let mut v = vec![];
    for n in TAIL {
        let from = all.saturating_sub(n);
        v = find(&read(f, from, n)?, from);
        if v.len() == MOST || from == 0 {
            break;
        }
    }
    Ok(v)
}
/// the base64 at ID (<where>.<how long>), only when a picture's whole data is there: no other words of the conversation
fn one(f: &Path, id: &[u8]) -> Option<B> {
    let (at, n) = std::str::from_utf8(id).ok()?.split_once('.')?;
    let (at, n): (u64, u64) = (at.parse().ok()?, n.parse().ok()?);
    if n > 32 << 20 {
        return None; // (Claude takes no picture near this)
    }
    const KEY: &[u8] = b"\"data\":\"";
    let b = read(f, at.checked_sub(KEY.len() as u64)?, n.checked_add(KEY.len() as u64 + 1)?).ok()?;
    let d = b.strip_prefix(KEY)?.strip_suffix(b"\"")?;
    (d.len() as u64 == n && n > 0 && d.iter().all(|&c| letter(c)) && pic_size(d).is_some()).then(|| d.to_vec())
}

pub fn tab_main(a: &[B]) -> i32 {
    let no = |m: String| {
        put(true, format!("kit: {m}\n").as_bytes());
        1
    };
    let json = a.iter().any(|x| x == b"--json");
    let a: Vec<&B> = a.iter().filter(|x| *x != b"--json").collect();
    let (t, id) = match a[..] {
        [t] => (t, None),
        [t, id] if !json => (t, Some(id)),
        _ => return no(USE.into()),
    };
    if let Some(m) = crate::agents::tab_bad(t) {
        return no(s(&m));
    }
    let sh = Sh::new(crate::Kit::from_env().conf);
    if sh.root_cell(t) {
        return no(format!("{} 是 root 的格，不讀", s(t)));
    }
    let f = log_of(&sh, t);
    if let Some(id) = id {
        let Some(mut b) = f.and_then(|f| one(&f, id)) else { return no(format!("{} 現在的對話裡沒有這張圖：{}", s(t), s(id))) };
        b.push(b'\n');
        put(false, &b);
        return 0;
    }
    let v = match f.map_or(Ok(vec![]), |f| list(&f)) {
        Ok(v) => v,
        Err(e) => return no(format!("讀不到 {} 的對話紀錄：{e}", s(t))),
    };
    let mut o = String::new();
    for p in &v {
        let (w, h) = p.size;
        o += &if json {
            let q = |x: &str| s(&crate::claude::json_str(x.as_bytes()));
            format!("{}{{\"id\": \"{}.{}\", \"width\": {w}, \"height\": {h}, \"bytes\": {}, \"type\": {}, \"name\": {}}}", if o.is_empty() { "" } else { ", " }, p.at, p.len, p.len / 4 * 3, q(&p.mime), p.name.as_deref().map_or("null".into(), q))
        } else {
            format!("{}.{}\t{w}×{h}\t{} KB\t{}\n", p.at, p.len, p.len / 4 * 3 / 1024, p.name.as_deref().unwrap_or(""))
        };
    }
    put(false, if json { format!("{{\"pics\": [{o}]}}\n") } else { o }.as_bytes());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pictures_width_and_height() {
        assert_eq!(size(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\x05\x78\0\0\x03\x85"), Some((1400, 901)));
        assert_eq!(size(b"GIF89a\x40\x01\xf0\0"), Some((320, 240)));
        // a table (4 bytes), then the frame's header
        assert_eq!(size(b"\xff\xd8\xff\xdb\0\x04\0\0\xff\xc2\0\x11\x08\x03\x85\x05\x78"), Some((1400, 901)));
        assert_eq!(size(b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\x77\x05\0\x84\x03\0"), Some((1400, 901)));
        assert_eq!(size(b"\xff\xd8\xff\xdb"), None);
    }

    #[test]
    fn the_records_pictures_and_only_those() {
        let png = "iVBORw0KGgoAAAANSUhEUgAABXgAAAOF"; // 1400 x 901
        let gif = "R0lGODlhQAHwAAAA"; // 320 x 240
        let call = |id: &str, f: &str| format!(r#"{{"type":"assistant","message":{{"content":[{{"type":"tool_use","id":"{id}","name":"Read","input":{{"file_path":"{f}"}}}}]}}}}"#);
        let got = |id: &str, d: &str, m: &str| format!(r#"{{"message":{{"content":[{{"tool_use_id":"{id}","type":"tool_result","content":[{{"type":"image","source":{{"type":"base64","data":"{d}","media_type":"{m}"}}}}]}}]}},"toolUseResult":{{"file":{{"base64":"{d}"}}}}}}"#);
        let log = [
            call("a1", "/x/one.png"),
            got("a1", png, "image/png"),
            // shown twice; one pasted by hand, its keys the other way round; a pdf; words that quote a record
            got("a1", png, "image/png"),
            format!(r#"{{"message":{{"content":[{{"type":"image","source":{{"media_type":"image/gif","type":"base64","data":"{gif}"}}}}]}}}}"#),
            got("a2", "JVBERi0x", "application/pdf"),
            r#"{"data":"SECRETtoken12345"}"#.into(),
            format!(r#"{{"message":{{"content":"{{\"type\":\"base64\",\"data\":\"{gif}x\",\"media_type\":\"image/gif\"}}"}}}}"#),
        ]
        .join("\n");
        let v = find(log.as_bytes(), 0);
        let show: Vec<_> = v.iter().map(|p| (p.size, p.name.as_deref(), p.mime.as_str())).collect();
        assert_eq!(show, [((320, 240), None, "image/gif"), ((1400, 901), Some("one.png"), "image/png")]);

        let f = std::env::temp_dir().join(format!("kit-pics-{}", std::process::id()));
        crate::nf::write(&f, &log).unwrap();
        let ask = |id: String| one(&f, id.as_bytes()).map(|b| s(&b));
        let whole = ask(format!("{}.{}", v[0].at, v[0].len));
        // part of a picture, other words of the record, past its end, not an id
        let none = [format!("{}.{}", v[0].at, v[0].len - 1), format!("{}.{}", v[0].at + 1, v[0].len - 1), "20.5".into(), "0.4".into(), "9999999.4".into(), "1.18446744073709551615".into(), "x".into()].map(ask);
        // a pdf and other words, asked for by the very place they are at
        let not_pics = ["JVBERi0x", "SECRETtoken12345"].map(|w| ask(format!("{}.{}", log.find(&format!("\"data\":\"{w}")).unwrap() + 8, w.len())));
        crate::nf::remove_file(&f).unwrap();
        assert_eq!(not_pics, [None, None]);
        assert_eq!(whole.as_deref(), Some(gif));
        assert_eq!(none, [const { None }; 7]);
    }

    #[test]
    fn each_picture_has_its_own_files_name() {
        let (png, gif, gif2, gif3) = ("iVBORw0KGgoAAAANSUhEUgAABXgAAAOF", "R0lGODlhQAHwAAAA", "R0lGODlhQAHwAAAB", "R0lGODlhQAHwAAAC");
        let pic = |d: &str| format!(r#"{{"type":"image","source":{{"type":"base64","data":"{d}","media_type":"image/png"}}}}"#);
        let got = |id: &str, d: &str| format!(r#"{{"tool_use_id":"{id}","type":"tool_result","content":[{}]}}"#, pic(d));
        // two read at once, a picture another tool made, one pasted: all in one line
        let calls = r#"{"content":[{"type":"tool_use","id":"a1","name":"Read","input":{"file_path":"/x/one.png"}},{"type":"tool_use","id":"b2","name":"mcp__x__shot","input":{}},{"type":"tool_use","id":"c3","name":"Read","input":{"file_path":"C:\\\\x\\\\three.png"}}]}"#;
        let log = format!("{calls}\n{{\"content\":[{},{},{},{}]}}\n", got("a1", png), got("b2", gif), got("c3", gif2), pic(gif3));
        let names: Vec<_> = find(log.as_bytes(), 0).into_iter().map(|p| p.name).collect();
        assert_eq!(names, [None, Some("three.png".into()), None, Some("one.png".into())]);
    }
}
