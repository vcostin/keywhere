//! Single instance + `keywhere --show` for desktop shortcuts.
//!
//! The first instance listens for commands; a second start (a shortcut
//! running `keywhere --show`, or a vault opened from the file manager) sends
//! one command and exits. Only the fixed commands `show`, `open`, `lock`,
//! `hide` and `quit` are understood, one line per connection.
//!
//! The transport is a Unix socket ([`unix`]) or a Windows named pipe
//! ([`windows`]); both accept only the same user.

use std::path::{Path, PathBuf};

use super::{EventTx, SysEvent};

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::{cleanup, forward_to_running, is_running, listen};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{cleanup, forward_to_running, is_running, listen};

fn valid_token(t: &str) -> bool {
    (1..=256).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_graphic())
}

/// `show` plus the launcher's activation token (KDE/GNOME set
/// `XDG_ACTIVATION_TOKEN` when running a shortcut command).
pub fn show_command() -> String {
    match std::env::var("XDG_ACTIVATION_TOKEN") {
        Ok(t) if valid_token(&t) => format!("show {t}"),
        _ => "show".into(),
    }
}

/// `open` a vault file in the running instance (file manager, `keywhere
/// file.psafe3`). Tab-separated so paths may contain spaces; `None` if the
/// path can't be sent (not absolute, not UTF-8, contains a tab or newline).
pub fn open_command(path: &Path) -> Option<String> {
    let p = path.to_str()?;
    if !path.is_absolute() || p.contains(['\t', '\n', '\r']) || p.len() > MAX_PATH {
        return None;
    }
    let token = match std::env::var("XDG_ACTIVATION_TOKEN") {
        Ok(t) if valid_token(&t) => t,
        _ => "-".into(),
    };
    Some(format!("open\t{token}\t{p}"))
}

pub(super) const MAX_PATH: usize = 4096;

/// Parse an `open` line; the path must be absolute.
fn parse_open(line: &str) -> Option<SysEvent> {
    let mut parts = line.splitn(3, '\t');
    if parts.next()? != "open" {
        return None;
    }
    let token = parts.next()?;
    let path = PathBuf::from(parts.next()?);
    if !path.is_absolute() {
        return None;
    }
    let token = (token != "-" && valid_token(token)).then(|| token.to_string());
    Some(SysEvent::Open(path, token))
}

static DEV: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Dev/test instances (pre-unlocked screenshot harness) use their own socket
/// so they can never talk to — or be driven instead of — the real app.
pub fn use_dev_socket() {
    DEV.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Base name of the socket (Unix) or pipe (Windows).
fn socket_name() -> &'static str {
    if DEV.load(std::sync::atomic::Ordering::Relaxed) {
        "keywhere-dev"
    } else {
        "keywhere"
    }
}

/// One command line from a second instance, or `None` if it isn't one.
fn parse_line(line: &str) -> Option<SysEvent> {
    let line = line.trim_end_matches(['\n', '\r']);
    if let Some(ev) = parse_open(line) {
        return Some(ev);
    }
    let mut parts = line.trim().splitn(2, ' ');
    match (parts.next(), parts.next()) {
        (Some("show"), token) => Some(SysEvent::Show(
            token.filter(|t| valid_token(t)).map(str::to_string),
        )),
        (Some("lock"), None) => Some(SysEvent::Lock),
        (Some("hide"), None) => Some(SysEvent::Hide),
        (Some("quit"), None) => Some(SysEvent::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An absolute path on this OS ("/a/b" → "C:\a\b" on Windows).
    fn abs(p: &str) -> String {
        if cfg!(windows) {
            format!("C:{}", p.replace('/', "\\"))
        } else {
            p.to_string()
        }
    }

    fn opened(line: &str) -> Option<(PathBuf, Option<String>)> {
        match parse_open(line)? {
            SysEvent::Open(p, t) => Some((p, t)),
            _ => None,
        }
    }

    #[test]
    fn open_command_round_trips() {
        let p = PathBuf::from(abs("/home/u/Vaults/my vault.psafe3"));
        let line = open_command(&p).unwrap();
        assert!(line.starts_with("open\t"));
        assert_eq!(opened(&line).unwrap().0, p);
    }

    #[test]
    fn open_command_refuses_unsendable_paths() {
        assert!(open_command(Path::new("relative.psafe3")).is_none());
        assert!(open_command(Path::new(&abs("/tmp/a\tb.psafe3"))).is_none());
        assert!(open_command(Path::new(&abs("/tmp/a\nb.psafe3"))).is_none());
        let long = abs(&format!("/{}", "a".repeat(MAX_PATH)));
        assert!(open_command(Path::new(&long)).is_none());
    }

    #[test]
    fn parse_open_checks_its_input() {
        let v = abs("/v.psafe3");
        assert_eq!(
            opened(&format!("open\ttok-1\t{}", abs("/a b/c.psafe3"))),
            Some((PathBuf::from(abs("/a b/c.psafe3")), Some("tok-1".into())))
        );
        // "-" means no activation token; a bad token is dropped, not trusted.
        assert_eq!(opened(&format!("open\t-\t{v}")).unwrap().1, None);
        assert_eq!(opened(&format!("open\tbad token\t{v}")).unwrap().1, None);
        assert!(opened("open\t-\trelative.psafe3").is_none());
        assert!(opened("open\t-").is_none());
        assert!(opened(&format!("show\t-\t{v}")).is_none());
        assert!(opened(&format!("opened\t-\t{v}")).is_none());
    }

    #[test]
    fn parse_line_knows_only_fixed_commands() {
        assert_eq!(parse_line("show\n"), Some(SysEvent::Show(None)));
        assert_eq!(
            parse_line("show tok-1"),
            Some(SysEvent::Show(Some("tok-1".into())))
        );
        assert_eq!(parse_line("lock"), Some(SysEvent::Lock));
        assert_eq!(parse_line("hide"), Some(SysEvent::Hide));
        assert_eq!(parse_line("quit\r\n"), Some(SysEvent::Quit));
        assert_eq!(parse_line("lock now"), None);
        assert_eq!(parse_line(""), None);
        assert_eq!(parse_line("rm -rf /"), None);
    }
}
