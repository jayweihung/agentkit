// Linux process accounting (#1484). Keep only timestamp, inode and byte count across patrols.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn growth_across_rotation() {
        let history = "100 11 7000000000\n400 11 7400000000\n";
        let old = Some((11, 7800000000));
        assert_eq!(window(history, 3700, (12, 200000000), old).0, 1000000000);
        assert_eq!(window(history, 3700, (12, 200000064), old).0, 1000000064);
        assert_eq!(window(history, 3701, (12, 200000064), old).0, 600000064);
        assert_eq!(window(history, 3700, (12, 3000000000), None).0, 0);
        assert_eq!(window(history, 3700, (11, 100), None).0, 0);
        assert_eq!(window(history, 3700, (11, 9000000000), None).0, 2000000000);
    }

    #[test]
    fn only_over_one_gb_and_retry_after_an_hour() {
        assert!(!due(1_000_000_000, 4000, None));
        assert!(due(1_000_000_001, 4000, None));
        assert!(!due(1_000_000_001, 4000, Some(401)));
        assert!(due(1_000_000_001, 4000, Some(400)));
    }

    #[test]
    fn sample_groups_command_and_parent() {
        let mut record = [0u8; 64];
        record[1] = 3;
        record[20..24].copy_from_slice(&34267u32.to_le_bytes());
        record[48..53].copy_from_slice(b"sleep");
        let mut data = record.repeat(3);
        data[20] = 1;
        assert_eq!(frequent(&data), Some(("sleep", 34267, 2)));
        assert_eq!(frequent(&[0; 64]), None);
        data[48] = 10;
        assert_eq!(frequent(&data[..64]), None);
    }
}

type Log = (u64, u64); // inode, length

fn window(history: &str, now: u64, (ino, size): Log, rotated: Option<Log>) -> (u64, String) {
    let mut growth = 0;
    let mut keep = String::new();
    for line in history.lines() {
        let mut fields = line.split_whitespace().map(str::parse::<u64>);
        let (Some(Ok(t)), Some(Ok(id)), Some(Ok(len))) = (fields.next(), fields.next(), fields.next()) else { continue };
        if t >= now || now - t > 3600 {
            continue;
        }
        let delta = if id == ino {
            size.checked_sub(len)
        } else if let Some((_, end)) = rotated.filter(|(i, _)| *i == id) {
            end.checked_sub(len).and_then(|n| n.checked_add(size))
        } else {
            None
        };
        if let Some(n) = delta {
            growth = growth.max(n);
            keep.push_str(&format!("{t} {id} {len}\n"));
        }
    }
    keep.push_str(&format!("{now} {ino} {size}\n"));
    (growth, keep)
}

// Linux uapi/linux/acct.h: acct_v3, ac_ppid and ac_comm only. Never put arbitrary log text on a card.
fn frequent(data: &[u8]) -> Option<(&str, u32, usize)> {
    let mut counts = std::collections::HashMap::new();
    for r in data.chunks_exact(64) {
        let pid = r[20..24].try_into().ok()?;
        let parent = match r[1] {
            3 => u32::from_le_bytes(pid),
            0x83 => u32::from_be_bytes(pid),
            _ => return None,
        };
        let name = r[48..].split(|b| *b == 0).next()?;
        if !name.is_empty() && name.iter().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(b)) {
            *counts.entry((std::str::from_utf8(name).ok()?, parent)).or_insert(0) += 1;
        }
    }
    counts.into_iter().map(|((name, pid), n)| (name, pid, n)).max_by_key(|x| x.2)
}

fn due(growth: u64, now: u64, last: Option<u64>) -> bool {
    growth > 1_000_000_000 && !last.is_some_and(|t| t <= now && now - t < 3600)
}

#[cfg(unix)]
pub(super) fn check(sh: &super::Sh) -> std::io::Result<()> {
    use crate::nf;
    use std::os::unix::fs::{FileExt, MetadataExt};
    use std::process::{Command, Stdio};
    const LOG: &str = "/var/log/account/pacct";
    if !std::path::Path::new(LOG).try_exists()? { return Ok(()); }
    let lock = nf::OpenOptions::new().create(true).append(true).open(sh.conf.join("pacct.lock"))?;
    if lock.try_lock().is_err() { return Ok(()); }
    let meta = match std::fs::metadata(LOG) {
        Ok(m) if m.is_file() => m,
        Ok(_) => return Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let now = sh.now().max(0) as u64;
    let state = sh.conf.join("pacct.sizes");
    let history = match nf::read_to_string(&state) {
        Ok(x) => x,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    let old = std::fs::metadata("/var/log/account/pacct.0").ok().map(|m| (m.ino(), m.len()));
    let (growth, history) = window(&history, now, (meta.ino(), meta.len()), old);
    let tmp = sh.conf.join("pacct.sizes.tmp");
    nf::write(&tmp, history)?;
    nf::rename(tmp, state)?;
    let said = sh.conf.join("pacct.alert");
    let last = nf::read_to_string(&said).ok().and_then(|s| s.parse().ok());
    if !due(growth, now, last) {
        return Ok(());
    }
    // Sample the larger part of a burst that straddles rotation.
    let (path, (ino, len)) = match old {
        Some(log) if growth / 2 > meta.len() => ("/var/log/account/pacct.0", log),
        _ => (LOG, (meta.ino(), meta.len())),
    };
    let end = len / 64 * 64;
    let mut data = vec![0; end.min(4096 * 64) as usize];
    let offset = end - data.len() as u64;
    let sample = nf::open_now(path.as_ref()).ok().filter(|f| f.metadata().is_ok_and(|m| m.ino() == ino))
        .and_then(|f| f.read_exact_at(&mut data, offset).ok())
        .and_then(|_| frequent(&data));
    let detail = match sample {
        Some((name, parent, n)) => format!("{path} 末尾 {} 筆中最多的是 {name}（父 PID {parent}，{n} 筆）", data.len()/64),
        None => "無法從末尾樣本辨認程式".to_string(),
    };
    let msg = format!("pacct 一小時內增加 {} bytes。{detail}。請核對磁碟與殘留程式，樣本只供查核，不可據此停程式或清紀錄。", growth);
    eprintln!("{msg}");
    if Command::new(std::env::current_exe()?).env("KIT_AUTODONE","1").args(["task","new",&msg,"--channel","herdr","--to","herdr-kit-architecture"])
        .stdin(Stdio::null()).stdout(Stdio::null()).status()?.success() {
        nf::write(said, now.to_string())?;
    }
    Ok(())
}
