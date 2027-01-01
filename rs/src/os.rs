//! What std has on Unix only, and what Windows does instead (#291: kit-rs built for Windows too). On Unix: std's own,
//! nothing changed. On Windows: stand-ins, enough for what kit-rs does there (the rest says 3: kit.ps1 does it).
#[cfg(unix)]
pub use std::os::unix::{
    ffi::OsStrExt,
    fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    process::{parent_id, ExitStatusExt},
};

// O_NOFOLLOW | O_NONBLOCK. Linux ARM uses a different ABI than x86.
#[cfg(target_os = "macos")]
pub(crate) const NOFOLLOW_NONBLOCK: i32 = 0x0100 | 4;
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) const NOFOLLOW_NONBLOCK: i32 = if cfg!(any(target_arch = "arm", target_arch = "aarch64")) {
    0x8000 | 0x800
} else {
    0x20000 | 0x800
};
/// O_NONBLOCK alone (open: a pipe is not waited for; a file reads the same)
#[cfg(unix)]
pub(crate) const NONBLOCK: i32 = NOFOLLOW_NONBLOCK & 0x804;

/// chmod MODE PATH (Windows: no modes, nothing done)
#[cfg(unix)]
pub fn chmod(f: &std::path::Path, mode: u32) -> bool {
    crate::nf::set_permissions(f, std::fs::Permissions::from_mode(mode)).is_ok()
}
#[cfg(windows)]
pub fn chmod(_: &std::path::Path, _: u32) -> bool {
    true
}
/// ln -s TO LINK (Windows: kit.ps1 makes its links; kit-rs's kit sync parts are Unix's)
#[cfg(unix)]
pub fn symlink(to: &std::path::Path, l: &std::path::Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, l)
}
#[cfg(windows)]
pub fn symlink(_: &std::path::Path, _: &std::path::Path) -> std::io::Result<()> {
    Err(std::io::Error::from(std::io::ErrorKind::Unsupported))
}

/// ${TMPDIR:-/tmp} (Windows: TMPDIR, else the account's own %TEMP%: there is no /tmp there)
pub fn tmp() -> std::path::PathBuf {
    let d = if cfg!(windows) { std::env::temp_dir() } else { "/tmp".into() };
    std::env::var_os("TMPDIR").filter(|v| !v.is_empty()).map_or(d, Into::into)
}
/// mktemp -d "${TMPDIR:-/tmp}/PRE.XXXXXX"
pub fn mktemp_d(pre: &str) -> Option<std::path::PathBuf> {
    mktemp_in(&tmp(), pre)
}
/// mktemp -d "BASE/PRE.XXXXXX": a folder that was not there, 0700 (none: it could not). What keeps it ours is that create
/// fails on a name already there, a link too; the name only has to be free
pub fn mktemp_in(base: &std::path::Path, pre: &str) -> Option<std::path::PathBuf> {
    mktemp_err(base, pre).ok()
}
/// mktemp_in, with why not
pub fn mktemp_err(base: &std::path::Path, pre: &str) -> std::io::Result<std::path::PathBuf> {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos()) as u64 ^ ((std::process::id() as u64) << 20);
    const AL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut no = std::io::Error::other("no free name");
    for n in 0..100u64 {
        let mut x = seed.wrapping_add(n.wrapping_mul(0x9e3779b97f4a7c15)).wrapping_mul(6364136223846793005);
        // (Windows: Join-Path's \, as kit.ps1 names its temporary folders; elsewhere mktemp's TMPDIR/PRE as it is)
        let mut d = if cfg!(windows) { base.join(format!("{pre}.")).into_os_string() } else { base.as_os_str().to_owned() };
        if !cfg!(windows) {
            d.push(format!("/{pre}."));
        }
        for _ in 0..6 {
            d.push((AL[(x % AL.len() as u64) as usize] as char).to_string());
            x /= AL.len() as u64;
        }
        match std::fs::DirBuilder::new().mode(0o700).create(&d) {
            Ok(()) => return Ok(d.into()),
            Err(e) => no = e,
        }
    }
    Err(no)
}

/// stderr as a child's stdout (json_mode's fd 1)
#[cfg(unix)]
pub fn stderr_stdio() -> std::io::Result<std::process::Stdio> {
    use std::os::fd::AsFd;
    Ok(std::io::stderr().as_fd().try_clone_to_owned()?.into())
}
#[cfg(windows)]
pub fn stderr_stdio() -> std::io::Result<std::process::Stdio> {
    use std::os::windows::io::AsHandle;
    Ok(std::io::stderr().as_handle().try_clone_to_owned()?.into())
}

/// chmod 600 FILE
#[cfg(unix)]
pub fn private(f: &std::path::Path) -> bool {
    crate::nf::set_permissions(f, std::fs::Permissions::from_mode(0o600)).is_ok()
}

#[cfg(windows)]
pub use win::*;
#[cfg(windows)]
mod win {
    use std::ffi::OsStr;
    use std::time::UNIX_EPOCH;

    pub trait OsStrExt {
        fn from_bytes(b: &[u8]) -> &Self;
        fn as_bytes(&self) -> &[u8];
    }
    impl OsStrExt for OsStr {
        // shortcut: bytes that are not UTF-8 name no file (kit's names and files are UTF-8); a real WTF-8 path if one ever is not
        fn from_bytes(b: &[u8]) -> &OsStr {
            OsStr::new(std::str::from_utf8(b).unwrap_or("\u{fffd}"))
        }
        fn as_bytes(&self) -> &[u8] {
            self.as_encoded_bytes()
        }
    }

    pub trait MetadataExt {
        fn mtime(&self) -> i64;
        fn mtime_nsec(&self) -> i64;
        /// no root on Windows: never 0
        fn uid(&self) -> u32;
    }
    impl MetadataExt for std::fs::Metadata {
        fn mtime(&self) -> i64 {
            self.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
        }
        fn mtime_nsec(&self) -> i64 {
            self.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.subsec_nanos() as i64)
        }
        fn uid(&self) -> u32 {
            u32::MAX
        }
    }

    /// No x bit on Windows: a file is as runnable as its name says (in_path looks for NAME.exe there).
    pub trait PermissionsExt {
        fn mode(&self) -> u32;
    }
    impl PermissionsExt for std::fs::Permissions {
        fn mode(&self) -> u32 {
            if self.readonly() { 0o555 } else { 0o755 }
        }
    }
    pub trait DirBuilderExt {
        fn mode(&mut self, m: u32) -> &mut Self;
    }
    impl DirBuilderExt for std::fs::DirBuilder {
        fn mode(&mut self, _: u32) -> &mut Self {
            self
        }
    }
    pub trait OpenOptionsExt {
        fn mode(&mut self, m: u32) -> &mut Self;
    }
    impl OpenOptionsExt for std::fs::OpenOptions {
        fn mode(&mut self, _: u32) -> &mut Self {
            self
        }
    }
    pub trait ExitStatusExt {
        fn signal(&self) -> Option<i32>;
    }
    impl ExitStatusExt for std::process::ExitStatus {
        fn signal(&self) -> Option<i32> {
            None
        }
    }
    /// chmod 600 FILE: the user's own folder already keeps it to the user
    pub fn private(_: &std::path::Path) -> bool {
        true
    }

    #[repr(C)]
    struct Entry {
        size: u32,
        usage: u32,
        pid: u32,
        heap: usize,
        module: u32,
        threads: u32,
        ppid: u32,
        base: i32,
        flags: u32,
        exe: [u16; 260],
    }
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn GetExitCodeProcess(h: isize, code: *mut u32) -> i32;
        fn GetProcessTimes(h: isize, created: *mut u64, exited: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        fn GetLastError() -> u32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
        fn Process32FirstW(h: isize, e: *mut Entry) -> i32;
        fn Process32NextW(h: isize, e: *mut Entry) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    /// The process that started this one (0: not found).
    pub fn parent_id() -> u32 {
        ppid_raw(std::process::id())
    }
    /// kit.ps1's Proc-Parent: P's parent, 0 when none or when it started after P (a newer process with that pid)
    pub fn ppid_of(p: u32) -> u32 {
        let q = ppid_raw(p);
        let t = |x: u32| unsafe {
            let h = OpenProcess(0x1000, 0, x);
            if h == 0 {
                return None;
            }
            let (mut c, mut e, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0;
            CloseHandle(h);
            ok.then_some(c)
        };
        match (t(q), t(p)) {
            (Some(a), Some(b)) if q != 0 && a <= b => q,
            _ => 0,
        }
    }
    fn ppid_raw(me: u32) -> u32 {
        unsafe {
            let h = CreateToolhelp32Snapshot(2, 0); // TH32CS_SNAPPROCESS
            if h == -1 {
                return 0;
            }
            let mut e: Entry = std::mem::zeroed();
            e.size = std::mem::size_of::<Entry>() as u32;
            let mut ok = Process32FirstW(h, &mut e);
            let mut p = 0;
            while ok != 0 {
                if e.pid == me {
                    p = e.ppid;
                    break;
                }
                ok = Process32NextW(h, &mut e);
            }
            CloseHandle(h);
            p
        }
    }

    /// Every process: (pid, its parent, its program's file name in lower case), one Toolhelp snapshot (kit.ps1: Win32_Process)
    pub fn procs() -> Vec<(u32, u32, String)> {
        let mut v = Vec::new();
        unsafe {
            let h = CreateToolhelp32Snapshot(2, 0);
            if h == -1 {
                return v;
            }
            let mut e: Entry = std::mem::zeroed();
            e.size = std::mem::size_of::<Entry>() as u32;
            let mut ok = Process32FirstW(h, &mut e);
            while ok != 0 {
                let n = e.exe.iter().position(|&c| c == 0).unwrap_or(e.exe.len());
                v.push((e.pid, e.ppid, String::from_utf16_lossy(&e.exe[..n]).to_lowercase()));
                ok = Process32NextW(h, &mut e);
            }
            CloseHandle(h);
        }
        v
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn NtQueryInformationProcess(h: isize, class: u32, buf: *mut u64, len: u32, got: *mut u32) -> i32;
    }
    /// P's command line (ProcessCommandLineInformation, Windows 8.1 on); None: gone, or not let in
    pub fn cmdline(p: u32) -> Option<String> {
        unsafe {
            let h = OpenProcess(0x1000, 0, p);
            if h == 0 {
                return None;
            }
            let mut buf = vec![0u64; 512];
            let mut got = 0u32;
            let mut st = NtQueryInformationProcess(h, 60, buf.as_mut_ptr(), (buf.len() * 8) as u32, &mut got);
            if st < 0 && got as usize > buf.len() * 8 {
                buf = vec![0u64; (got as usize).div_ceil(8)];
                st = NtQueryInformationProcess(h, 60, buf.as_mut_ptr(), (buf.len() * 8) as u32, &mut got);
            }
            CloseHandle(h);
            if st < 0 {
                return None;
            }
            // a UNICODE_STRING (Length in bytes, MaximumLength, Buffer) and the text after it, in BUF
            let n = (buf[0] & 0xffff) as usize / 2;
            let at = buf[1] as *const u16;
            let (lo, hi) = (buf.as_ptr() as usize, buf.as_ptr() as usize + buf.len() * 8);
            if n == 0 || (at as usize) < lo || at as usize + n * 2 > hi {
                return None;
            }
            Some(String::from_utf16_lossy(std::slice::from_raw_parts(at, n)))
        }
    }

    extern "system" {
        fn ReadProcessMemory(h: isize, at: usize, buf: *mut u8, n: usize, got: *mut usize) -> i32;
    }
    /// kit.ps1's Win-Peb P $true: P's start environment, VAR=value a line (its PEB's ProcessParameters, the 64-bit offsets); None: not read
    pub fn proc_env(p: u32) -> Option<Vec<u8>> {
        unsafe {
            let h = OpenProcess(0x1010, 0, p); // PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ
            if h == 0 {
                return None;
            }
            let read = |at: usize, n: usize| -> Option<Vec<u8>> {
                let mut b = vec![0u8; n];
                let mut got = 0usize;
                (ReadProcessMemory(h, at, b.as_mut_ptr(), n, &mut got) != 0 && got == n).then_some(b)
            };
            let u64_at = |at: usize| read(at, 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize);
            let mut pbi = [0u64; 6]; // PROCESS_BASIC_INFORMATION: PebBaseAddress at 8
            let r = (|| {
                if NtQueryInformationProcess(h, 0, pbi.as_mut_ptr(), 48, std::ptr::null_mut()) != 0 {
                    return None;
                }
                let pp = u64_at(pbi[1] as usize + 0x20)?; // PEB.ProcessParameters
                let (ea, n) = (u64_at(pp + 0x80)?, u64_at(pp + 0x3f0)?); // .Environment, .EnvironmentSize
                if n == 0 || n > 4 << 20 {
                    return None;
                }
                let b = read(ea, n)?;
                let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let mut o = Vec::new();
                for l in w.split(|&c| c == 0) {
                    if l.is_empty() {
                        break;
                    }
                    o.extend_from_slice(String::from_utf16_lossy(l).as_bytes());
                    o.push(b'\n');
                }
                Some(o)
            })();
            CloseHandle(h);
            r
        }
    }

    /// kit.ps1's Proc-Alive (Get-Process -Id P): there, and running (another account's, not let in: there too)
    pub fn proc_alive(pid: u32) -> bool {
        unsafe {
            let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
            if h == 0 {
                return GetLastError() == 5; // ERROR_ACCESS_DENIED
            }
            let mut c = 0;
            let ok = GetExitCodeProcess(h, &mut c) != 0 && c == 259; // STILL_ACTIVE
            CloseHandle(h);
            ok
        }
    }
    /// kit.ps1's Proc-Start on Windows: when it started, UTC, yyyy-MM-ddTHH:mm:ss.fffZ (none: not known)
    pub fn proc_start(pid: u32) -> Option<String> {
        let ft = unsafe {
            let h = OpenProcess(0x1000, 0, pid);
            if h == 0 {
                return None;
            }
            let (mut c, mut e, mut k, mut u) = (0u64, 0u64, 0u64, 0u64);
            let ok = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) != 0;
            CloseHandle(h);
            if !ok || c == 0 {
                return None;
            }
            c
        };
        let ms = (ft / 10_000) as i64 - 11_644_473_600_000; // (100 ns since 1601 → ms since 1970)
        let (day, t) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
        // days since 1970 → year, month, day (civil_from_days)
        let z = day + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        Some(format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", t / 3_600_000, t / 60_000 % 60, t / 1000 % 60, t % 1000))
    }

    pub const HKCU: isize = 0x8000_0001u32 as i32 as isize;
    pub const HKLM: isize = 0x8000_0002u32 as i32 as isize;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(k: isize, sub: *const u16, val: *const u16, flags: u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
        fn RegSetKeyValueW(k: isize, sub: *const u16, val: *const u16, ty: u32, data: *const u8, len: u32) -> i32;
    }
    #[link(name = "user32")]
    extern "system" {
        fn SendMessageTimeoutW(w: isize, msg: u32, wp: usize, lp: *const u16, flags: u32, ms: u32, res: *mut usize) -> isize;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    /// a registry text value (REG_SZ, REG_EXPAND_SZ); EXPAND: %VAR% filled in, else as written. None: not there
    pub fn reg_get(root: isize, sub: &str, name: &str, expand: bool) -> Option<String> {
        let flags = if expand { 0x2 } else { 0x2 | 0x4 | 0x1000_0000 }; // RRF_RT_REG_SZ (| RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND)
        let (s, n) = (wide(sub), wide(name));
        let mut len = 0u32;
        unsafe {
            if RegGetValueW(root, s.as_ptr(), n.as_ptr(), flags, std::ptr::null_mut(), std::ptr::null_mut(), &mut len) != 0 {
                return None;
            }
            let mut b = vec![0u16; len as usize / 2 + 1];
            len = (b.len() * 2) as u32;
            if RegGetValueW(root, s.as_ptr(), n.as_ptr(), flags, std::ptr::null_mut(), b.as_mut_ptr() as *mut u8, &mut len) != 0 {
                return None;
            }
            let e = b.iter().position(|&c| c == 0).unwrap_or(b.len());
            Some(String::from_utf16_lossy(&b[..e]))
        }
    }
    /// HKCU\SUB NAME = V as REG_EXPAND_SZ, then every window told the environment changed (new terminals see it)
    pub fn reg_set_expand(sub: &str, name: &str, v: &str) -> bool {
        let (s, n, d) = (wide(sub), wide(name), wide(v));
        let ok = unsafe { RegSetKeyValueW(HKCU, s.as_ptr(), n.as_ptr(), 2, d.as_ptr() as *const u8, (d.len() * 2) as u32) == 0 };
        let env = wide("Environment");
        let mut r = 0usize;
        unsafe { SendMessageTimeoutW(0xffff, 0x001A, 0, env.as_ptr(), 2, 5000, &mut r) }; // HWND_BROADCAST, WM_SETTINGCHANGE, SMTO_ABORTIFHUNG
        ok
    }

    #[repr(C)]
    struct StartupInfo {
        cb: u32,
        reserved: [usize; 3],
        pos: [u32; 7],
        flags: u32,
        show: u16,
        cb2: u16,
        r2: usize,
        std: [isize; 3],
    }
    extern "system" {
        fn CreateProcessW(app: *const u16, cmd: *mut u16, pa: usize, ta: usize, inherit: i32, flags: u32, env: usize, dir: usize, si: *mut StartupInfo, pi: *mut [usize; 3]) -> i32;
    }
    /// EXE ARGS started with no window and no handle of this one (kit.ps1's Start-Process -WindowStyle Hidden: Rust's Command
    /// hands every inheritable handle on, and a pipe a caller waits on stays open while it runs); not waited for
    pub fn spawn_detached(exe: &std::path::Path, args: &str) -> bool {
        let mut cmd: Vec<u16> = format!("\"{}\" {args}", exe.display()).encode_utf16().chain(std::iter::once(0)).collect();
        let mut si: StartupInfo = unsafe { std::mem::zeroed() };
        si.cb = std::mem::size_of::<StartupInfo>() as u32;
        let mut pi = [0usize; 3];
        unsafe {
            if CreateProcessW(std::ptr::null(), cmd.as_mut_ptr(), 0, 0, 0, 0x0800_0000, 0, 0, &mut si, &mut pi) == 0 {
                return false;
            }
            CloseHandle(pi[0] as isize);
            CloseHandle(pi[1] as isize);
        }
        true
    }
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptOpenAlgorithmProvider(alg: *mut isize, id: *const u16, imp: *const u16, flags: u32) -> i32;
        fn BCryptImportKeyPair(alg: isize, imp: isize, kind: *const u16, key: *mut isize, input: *const u8, n: u32, flags: u32) -> i32;
        fn BCryptVerifySignature(key: isize, pad: *const u8, hash: *const u8, hn: u32, sig: *const u8, sn: u32, flags: u32) -> i32;
        fn BCryptDestroyKey(key: isize) -> i32;
        fn BCryptCloseAlgorithmProvider(alg: isize, flags: u32) -> i32;
    }
    /// ECDSA P-256 (Windows' CNG, as kit.ps1's .NET ECDsa): the 32-byte HASH signed with R||S (64 bytes) by the X9.63 point Q
    /// (65 bytes, 04 first). None: CNG would not take the key (kit.ps1: ECDsa.Create failed, its 2)
    pub fn p256_verify(q: &[u8], hash: &[u8; 32], rs: &[u8; 64]) -> Option<bool> {
        let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        if q.len() != 65 || q[0] != 4 {
            return None;
        }
        let mut blob = Vec::with_capacity(72);
        blob.extend_from_slice(&0x3153_4345u32.to_le_bytes()); // BCRYPT_ECDSA_PUBLIC_P256_MAGIC (ECS1)
        blob.extend_from_slice(&32u32.to_le_bytes());
        blob.extend_from_slice(&q[1..]);
        unsafe {
            let (mut alg, mut key) = (0isize, 0isize);
            if BCryptOpenAlgorithmProvider(&mut alg, w("ECDSA_P256").as_ptr(), std::ptr::null(), 0) != 0 {
                return None;
            }
            let r = if BCryptImportKeyPair(alg, 0, w("ECCPUBLICBLOB").as_ptr(), &mut key, blob.as_ptr(), blob.len() as u32, 0) != 0 {
                None
            } else {
                let ok = BCryptVerifySignature(key, std::ptr::null(), hash.as_ptr(), 32, rs.as_ptr(), 64, 0) == 0;
                BCryptDestroyKey(key);
                Some(ok)
            };
            BCryptCloseAlgorithmProvider(alg, 0);
            r
        }
    }

    #[repr(C)]
    struct Tm([i32; 9]);
    extern "C" {
        fn _time64(t: *mut i64) -> i64;
        fn _localtime64_s(tm: *mut Tm, t: *const i64) -> i32;
        fn _mkgmtime64(tm: *mut Tm) -> i64;
        fn _mktime64(tm: *mut Tm) -> i64;
    }
    /// the seconds of a local time [year, month, day, hour, minute]
    pub fn local_time([y, mo, d, h, mi]: [i32; 5]) -> Option<i64> {
        let mut tm = Tm([0, mi, h, d, mo.checked_sub(1)?, y.checked_sub(1900)?, 0, 0, -1]); // (-1: summer time or not, as that day is)
        Some(unsafe { _mktime64(&mut tm) }).filter(|&t| t >= 0)
    }
    /// date +%z in seconds: local time now minus UTC
    pub fn utc_offset() -> i64 {
        unsafe {
            let t = _time64(std::ptr::null_mut());
            let mut tm = Tm([0; 9]);
            if _localtime64_s(&mut tm, &t) != 0 {
                return 0;
            }
            _mkgmtime64(&mut tm) - t
        }
    }

    /// date +F at T, local time: %Y %m %d %H %M %S %u %F %s %z %% (others: none, as a date that fails)
    pub fn strftime(t: i64, f: &str) -> Option<String> {
        let mut tm = Tm([0; 9]);
        let off = unsafe {
            if _localtime64_s(&mut tm, &t) != 0 {
                return None;
            }
            let mut g = Tm(tm.0);
            _mkgmtime64(&mut g) - t
        };
        let [sec, min, hour, mday, mon, year, wday, ..] = tm.0;
        let mut o = String::new();
        let mut it = f.chars();
        while let Some(c) = it.next() {
            if c != '%' {
                o.push(c);
                continue;
            }
            match it.next()? {
                'Y' => o += &(year + 1900).to_string(),
                'm' => o += &format!("{:02}", mon + 1),
                'd' => o += &format!("{mday:02}"),
                'H' => o += &format!("{hour:02}"),
                'M' => o += &format!("{min:02}"),
                'S' => o += &format!("{sec:02}"),
                'u' => o += &(if wday == 0 { 7 } else { wday }).to_string(),
                'F' => o += &format!("{}-{:02}-{mday:02}", year + 1900, mon + 1),
                's' => o += &t.to_string(),
                'z' => o += &format!("{}{:02}{:02}", if off < 0 { '-' } else { '+' }, off.abs() / 3600, off.abs() / 60 % 60),
                '%' => o.push('%'),
                _ => return None,
            }
        }
        Some(o)
    }
}

/// kit office patrol --json: stdout onto stderr from here on (its words not in the JSON); the stdout it had, to write the JSON
/// to at the end (Saved::put)
pub fn out_to_err() -> Saved {
    use std::io::Write;
    let _ = std::io::stdout().lock().flush();
    #[cfg(unix)]
    unsafe {
        use std::os::fd::FromRawFd;
        let s = dup(1);
        dup2(2, 1);
        Saved(std::fs::File::from_raw_fd(s))
    }
    #[cfg(windows)]
    unsafe {
        let s = GetStdHandle(STD_OUT);
        SetStdHandle(STD_OUT, GetStdHandle(STD_ERR));
        Saved(s)
    }
}
#[cfg(unix)]
pub struct Saved(std::fs::File);
#[cfg(windows)]
pub struct Saved(isize);
impl Saved {
    /// B written to the stdout out_to_err kept (Windows: through Rust's stdout, a console's too, then stdout back on stderr)
    pub fn put(self, b: &[u8]) {
        use std::io::Write;
        #[cfg(unix)]
        {
            let mut f = self.0;
            let _ = f.write_all(b);
        }
        #[cfg(windows)]
        unsafe {
            let was = GetStdHandle(STD_OUT);
            SetStdHandle(STD_OUT, self.0);
            let mut o = std::io::stdout().lock();
            let _ = o.write_all(b).and_then(|_| o.flush());
            drop(o);
            SetStdHandle(STD_OUT, was);
        }
    }
}
/// F with its stdout and stderr nowhere (>/dev/null 2>&1, the processes it starts too)
pub fn hushed(f: impl FnOnce()) {
    use std::io::Write;
    let fl = || {
        let _ = std::io::stdout().lock().flush();
        let _ = std::io::stderr().lock().flush();
    };
    fl();
    let Ok(nul) = crate::nf::OpenOptions::new().write(true).open(if cfg!(windows) { "NUL" } else { "/dev/null" }) else { return f() };
    #[cfg(unix)]
    unsafe {
        use std::os::fd::AsRawFd;
        let (o, e) = (dup(1), dup(2));
        dup2(nul.as_raw_fd(), 1);
        dup2(nul.as_raw_fd(), 2);
        f();
        fl();
        dup2(o, 1);
        dup2(e, 2);
        close(o);
        close(e);
    }
    #[cfg(windows)]
    unsafe {
        use std::os::windows::io::AsRawHandle;
        let (o, e) = (GetStdHandle(STD_OUT), GetStdHandle(STD_ERR));
        SetStdHandle(STD_OUT, nul.as_raw_handle() as _);
        SetStdHandle(STD_ERR, nul.as_raw_handle() as _);
        f();
        fl();
        SetStdHandle(STD_OUT, o);
        SetStdHandle(STD_ERR, e);
    }
}
#[cfg(unix)]
extern "C" {
    fn dup(fd: i32) -> i32;
    fn dup2(a: i32, b: i32) -> i32;
    fn close(fd: i32) -> i32;
}
#[cfg(windows)]
const STD_OUT: u32 = -11i32 as u32;
#[cfg(windows)]
const STD_ERR: u32 = -12i32 as u32;
#[cfg(windows)]
extern "system" {
    fn GetStdHandle(n: u32) -> isize;
    fn SetStdHandle(n: u32, h: isize) -> i32;
    fn SetHandleInformation(h: isize, mask: u32, flags: u32) -> i32;
}
/// (#1034) this kit's own stdin, stdout and stderr not handed on by themselves: Windows gives a program started every handle
/// that can be, whatever its three are said to be, and a caller reading kit's output through a pipe waited until the kit left
/// running behind (a wait for a time: hours) ended. What a program is given as its own (Stdio::inherit) is a copy: as before
#[cfg(windows)]
pub fn keep_std() {
    for n in [-10i32 as u32, STD_OUT, STD_ERR] {
        unsafe { SetHandleInformation(GetStdHandle(n), 1, 0) }; // (HANDLE_FLAG_INHERIT; none, or a console's: nothing done)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn temp_folders_are_new_and_private() {
        let (a, b) = (super::mktemp_d("kit-ostest").unwrap(), super::mktemp_d("kit-ostest").unwrap());
        assert!(a != b && a.starts_with(super::tmp()) && crate::nf::read_dir(&a).unwrap().next().is_none());
        #[cfg(unix)]
        assert_eq!(super::PermissionsExt::mode(&std::fs::metadata(&a).unwrap().permissions()) & 0o777, 0o700);
        for d in [a, b] {
            crate::nf::remove_dir(d).unwrap();
        }
    }
    /// (#601) the StopFailure hook's kit claude-token hit: started with no window, on its own (a missing program: false)
    #[cfg(windows)]
    #[test]
    fn detached_runs() {
        let d = super::mktemp_d("kit-ostest").unwrap();
        let f = d.join("ran");
        let cmd = std::path::PathBuf::from(std::env::var_os("ComSpec").unwrap_or_else(|| "C:\\Windows\\System32\\cmd.exe".into()));
        assert!(super::spawn_detached(&cmd, &format!("/c echo x> \"{}\"", f.display())));
        assert!((0..100).any(|_| f.is_file() || { std::thread::sleep(std::time::Duration::from_millis(100)); false }));
        assert!(!super::spawn_detached(&d.join("none.exe"), ""));
        let _ = crate::nf::remove_dir_all(d);
    }
}

// ---------- the shell's tools kit sync uses: on Unix the tools themselves (their own words, as bash's), on Windows the same
// done here (there is no cp, find, chmod or mv there; kit.ps1's Copy-Item, Drop-Caches, Move-Item) ----------
fn ran(c: &mut std::process::Command) -> bool {
    c.stdin(std::process::Stdio::null()).status().is_ok_and(|s| s.success())
}
/// cp -R FROM TO (TO not there: made as a copy of FROM; Windows: Copy-Item -Recurse, a link's target copied)
pub fn cp_r(from: &std::path::Path, to: &std::path::Path) -> bool {
    if cfg!(unix) {
        return ran(std::process::Command::new("cp").arg("-R").arg(from).arg(to));
    }
    fn walk(a: &std::path::Path, b: &std::path::Path) -> std::io::Result<()> {
        if std::fs::metadata(a)?.is_dir() {
            crate::nf::create_dir(b)?;
            for e in crate::nf::read_dir(a)? {
                let e = e?;
                walk(&e.path(), &b.join(e.file_name()))?;
            }
            Ok(())
        } else {
            crate::nf::copy(a, b).map(|_| ())
        }
    }
    walk(from, to).is_ok()
}
/// a Python cache: __pycache__, *.pyc, *.pyo (kit.ps1's Is-Cache, find's -name)
pub fn is_cache(n: &[u8]) -> bool {
    n == b"__pycache__" || n.ends_with(b".pyc") || n.ends_with(b".pyo")
}
/// find D ( -name __pycache__ -o -name '*.py[co]' ) -prune -exec rm -rf {} +; chmod -R go-w D (Windows: Drop-Caches, no modes)
pub fn drop_caches(d: &std::path::Path) {
    if cfg!(unix) {
        let _ = ran(std::process::Command::new("find").arg(d).args(["(", "-name", "__pycache__", "-o", "-name", "*.py[co]", ")", "-prune", "-exec", "rm", "-rf", "{}", "+"]));
        let _ = std::process::Command::new("chmod").args(["-R", "go-w"]).arg(d).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
        return;
    }
    let Ok(rd) = crate::nf::read_dir(d) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
        if is_cache(e.file_name().as_encoded_bytes()) {
            let _ = if m.is_dir() && !m.file_type().is_symlink() { crate::nf::remove_dir_all(&p) } else { crate::nf::remove_file(&p).or_else(|_| crate::nf::remove_dir(&p)) };
        } else if m.is_dir() && !m.file_type().is_symlink() {
            drop_caches(&p);
        }
    }
}
/// rm -rf PATH (a link: the link; Windows' link to a folder, a junction too, goes by remove_dir)
pub fn rm_rf(x: &std::path::Path) {
    match std::fs::symlink_metadata(x) {
        Ok(m) if m.is_dir() => {
            let _ = crate::nf::remove_dir_all(x);
        }
        Ok(_) => {
            let _ = crate::nf::remove_file(x).or_else(|_| crate::nf::remove_dir(x));
        }
        Err(_) => {}
    }
}
/// mv A B (Windows: a rename, Move-Item's)
pub fn mv(a: &std::path::Path, b: &std::path::Path) -> bool {
    if cfg!(unix) {
        return ran(std::process::Command::new("mv").arg(a).arg(b));
    }
    crate::nf::rename(a, b).is_ok()
}
/// mkdir -p D (its own words on Unix)
pub fn mkdir_p(d: &std::path::Path) -> bool {
    if cfg!(unix) {
        return ran(std::process::Command::new("mkdir").arg("-p").arg(d));
    }
    crate::nf::create_dir_all(d).is_ok()
}
/// "$@" 2>&1 (DIR: run there; no stdin): did it end 0, and both streams in one (Unix: sh's, as they come; Windows: the program
/// PATH and PATHEXT find, a .cmd too, its stdout then its stderr)
pub fn run_both(a: &[&[u8]], dir: Option<&std::path::Path>) -> std::io::Result<(bool, Vec<u8>)> {
    let os = |b: &[u8]| unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(b) }.to_os_string();
    let mut c = if cfg!(windows) {
        let p = std::str::from_utf8(a.first().copied().unwrap_or(b"")).ok().and_then(crate::sh::in_path).ok_or(std::io::ErrorKind::NotFound)?;
        let mut c = std::process::Command::new(p);
        c.args(a[1..].iter().map(|x| os(x))).stderr(std::process::Stdio::piped());
        c
    } else {
        let mut c = std::process::Command::new("sh");
        c.arg("-c").arg("exec \"$@\" 2>&1").arg("sh").args(a.iter().map(|x| os(x))).stderr(std::process::Stdio::null());
        c
    };
    if let Some(d) = dir {
        c.current_dir(d);
    }
    let o = c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).output()?;
    Ok((o.status.success(), [o.stdout, o.stderr].concat()))
}
