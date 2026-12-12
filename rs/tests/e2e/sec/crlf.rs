//! CRLF files from Windows editors (tests/ps/crlf.ps1): kept by kit init, given back as they were by kit uninstall.
use crate::ctx::Ctx;

pub fn run(t: &mut Ctx) {
    t.team_later();
    t.set_home("home-crlf");
    let f = t.home().join(".claude/CLAUDE.md");
    t.w(&f, "# Mine\r\nKeep CRLF.\r\n");
    let team = t.team();
    t.kit(&["init", &team]);
    let s = t.read(&f);
    let lone = s.bytes().enumerate().any(|(i, c)| c == b'\n' && (i == 0 || s.as_bytes()[i - 1] != b'\r'));
    t.check("CRLF file keeps CRLF", s.contains("Keep CRLF.\r\n") && s.contains("<!-- agentkit:end -->\r\n") && !lone, &[&s]);
    t.kit(&["uninstall"]);
    let s = t.read(&f);
    t.check("CRLF file restored", s == "# Mine\r\nKeep CRLF.\r\n", &[&s]);
}
