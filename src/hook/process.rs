//! PID do processo `claude` que disparou o hook (para saber se a sessão morreu).

#[cfg(target_os = "linux")]
pub fn find_claude_pid() -> Option<u32> {
    let mut pid = std::os::unix::process::parent_id();
    for _ in 0..6 {
        if pid <= 1 {
            return None;
        }
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default();
        let comm = comm.trim();
        let argv0 = std::fs::read(format!("/proc/{pid}/cmdline"))
            .ok()
            .and_then(|b| {
                let first = b.split(|c| *c == 0).next()?.to_vec();
                String::from_utf8(first).ok()
            })
            .unwrap_or_default();
        let argv0_name = std::path::Path::new(&argv0)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if comm == "claude" || argv0_name == "claude" {
            return Some(pid);
        }
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // formato: pid (comm) estado ppid ...; o comm pode ter espaços, então parte do último ')'
        let rest = &stat[stat.rfind(')')? + 2..];
        pid = rest.split_whitespace().nth(1)?.parse().ok()?;
    }
    None
}

#[cfg(not(target_os = "linux"))]
pub fn find_claude_pid() -> Option<u32> {
    None
}
