//! What awk does to strings and numbers (LC_ALL=C: bytes), so the output is byte for byte TASK_AWK's.

/// awk's string to number: leading blanks, a sign, digits, a fraction, an exponent; the rest ignored (none: 0).
/// shortcut: no hex, inf or nan (onetrue awk's atof takes them, gawk does not); kit's files never have them.
pub fn num(s: &[u8]) -> f64 {
    let mut i = 0;
    while i < s.len() && matches!(s[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }
    let st = i;
    if i < s.len() && (s[i] == b'+' || s[i] == b'-') {
        i += 1;
    }
    let d0 = i;
    while i < s.len() && s[i].is_ascii_digit() {
        i += 1;
    }
    let mut nd = i - d0;
    if i < s.len() && s[i] == b'.' {
        let f0 = i + 1;
        let mut j = f0;
        while j < s.len() && s[j].is_ascii_digit() {
            j += 1;
        }
        nd += j - f0;
        if nd > 0 {
            i = j;
        }
    }
    if nd == 0 {
        return 0.0;
    }
    if i < s.len() && (s[i] == b'e' || s[i] == b'E') {
        let mut j = i + 1;
        if j < s.len() && (s[j] == b'+' || s[j] == b'-') {
            j += 1;
        }
        let e0 = j;
        while j < s.len() && s[j].is_ascii_digit() {
            j += 1;
        }
        if j > e0 {
            i = j;
        }
    }
    std::str::from_utf8(&s[st..i]).ok().and_then(|t| t.parse::<f64>().ok()).unwrap_or(0.0)
}

/// awk's number to string: an integer as one, else CONVFMT (%.6g).
pub fn fmt(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e18 {
        return format!("{}", v as i64);
    }
    g6(v)
}

fn g6(v: f64) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v < 0.0 { "-inf".into() } else { "inf".into() };
    }
    let e = format!("{:.5e}", v); // d.ddddde<exp>, rounded as %g rounds
    let (m, x) = e.split_once('e').unwrap();
    let x: i32 = x.parse().unwrap();
    if x < -4 || x >= 6 {
        let m = trim0(m);
        format!("{}e{}{:02}", m, if x < 0 { '-' } else { '+' }, x.abs())
    } else {
        trim0(&format!("{:.*}", (5 - x) as usize, v)).to_string()
    }
}

fn trim0(s: &str) -> &str {
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s
    }
}

/// awk's int(): toward zero.
pub fn int(v: f64) -> f64 {
    v.trunc()
}

/// An array subscript made from a number (awk: the number's string): integers only, the ones kit looks up.
pub fn key(s: &[u8]) -> Option<i64> {
    let v = num(s);
    if v == v.trunc() && v.abs() < 1e15 {
        Some(v as i64)
    } else {
        None
    }
}

/// index(s, t): 1-based, 0 when not there.
pub fn index(s: &[u8], t: &[u8]) -> usize {
    if t.is_empty() {
        return 0;
    }
    s.windows(t.len()).position(|w| w == t).map_or(0, |p| p + 1)
}

/// A ci, scratch or review wait W met by an event's sha E: ci and scratch either a prefix of the other; review the whole sha
/// equal (#150 action 31, t10v: an 8-long prefix is made to collide in minutes), an old short wait the event that starts with it.
pub fn sha_hit(kd: &[u8], w: &[u8], e: &[u8]) -> bool {
    if kd == b"review" {
        w == e || (w.len() < 40 && index(e, w) == 1)
    } else {
        index(w, e) == 1 || index(e, w) == 1
    }
}

pub fn starts(s: &[u8], t: &[u8]) -> bool {
    s.starts_with(t)
}

/// substr(s, m, n) for whole m, n (POSIX: the characters m .. m+n-1 that are there).
pub fn substr(s: &[u8], m: i64, n: Option<i64>) -> &[u8] {
    let len = s.len() as i64;
    let mut a = m;
    let mut b = match n {
        Some(n) => m.saturating_add(n),
        None => len + 1,
    };
    if a < 1 {
        a = 1;
    }
    if b > len + 1 {
        b = len + 1;
    }
    if b <= a {
        return &[];
    }
    &s[(a - 1) as usize..(b - 1) as usize]
}

/// split(s, A, " "): the blank-separated words.
pub fn words(s: &[u8]) -> Vec<&[u8]> {
    s.split(|c| matches!(c, b' ' | b'\t' | b'\n')).filter(|w| !w.is_empty()).collect()
}

/// split(s, A, ","): a one-character separator; "" has no fields.
pub fn split1(s: &[u8], c: u8) -> Vec<&[u8]> {
    if s.is_empty() {
        Vec::new()
    } else {
        s.split(|&b| b == c).collect()
    }
}

/// TASK_AWK's q(): a JSON string; \037 (a new line kit kept in a field) as \n, other control bytes dropped.
pub fn q(o: &mut Vec<u8>, s: &[u8]) {
    o.push(b'"');
    // (bytes that are no UTF-8, a character cut in two by an older kit: U+FFFD, the JSON stays valid)
    for ch in s.utf8_chunks() {
        for &c in ch.valid().as_bytes() {
            match c {
                b'\\' => o.extend_from_slice(b"\\\\"),
                b'"' => o.extend_from_slice(b"\\\""),
                0x1f => o.extend_from_slice(b"\\n"),
                1..=0x1e => {}
                _ => o.push(c),
            }
        }
        if !ch.invalid().is_empty() {
            o.extend_from_slice("\u{fffd}".as_bytes());
        }
    }
    o.push(b'"');
}

pub fn qn(o: &mut Vec<u8>, s: &[u8]) {
    if s.is_empty() {
        o.extend_from_slice(b"null");
    } else {
        q(o, s);
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test]
    fn numbers() {
        assert_eq!(num(b" 12abc"), 12.0);
        assert_eq!(num(b"1.5"), 1.5);
        assert_eq!(num(b"1e3x"), 1000.0);
        assert_eq!(num(b"1e"), 1.0);
        assert_eq!(num(b"."), 0.0);
        assert_eq!(num(b"-3"), -3.0);
        assert_eq!(fmt(1.5), "1.5");
        assert_eq!(fmt(1700000000.0), "1700000000");
        assert_eq!(fmt(0.1 + 0.2), "0.3");
        assert_eq!(fmt(1e20), "1e+20");
        assert_eq!(fmt(1234567.5), "1.23457e+06");
        assert_eq!(fmt(0.0001), "0.0001");
        assert_eq!(substr(b"abc", 1, Some(-1)), b"");
        assert_eq!(substr(b"abc", 2, None), b"bc");
        assert_eq!(substr(b"abc", 0, Some(2)), b"a");
        let mut o = Vec::new();
        q(&mut o, b"home-ci \xe4\xb8");
        assert_eq!(o, "\"home-ci \u{fffd}\"".as_bytes());
        assert_eq!(crate::sh::json_s(b"a\xe4\xb8\n"), "\"a\u{fffd}\\n\"".as_bytes());
        assert_eq!(index(b"abc", b"c"), 3);
    }
}
