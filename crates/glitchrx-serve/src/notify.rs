//! Telling systemd how the server is doing (`sd_notify`), so that
//! `systemctl --user status glitchrx` shows the running process's own
//! version and library on its `Status:` line, not the installed package's.
//! The unit is `Type=notify` (packaging/systemd/glitchrx.service): systemd
//! counts the service as started once `READY=1` arrives. Copied from
//! photoRx 0.17.0's `notify.rs`.
//!
//! The protocol is one datagram of `KEY=value` lines to the Unix socket
//! named in `$NOTIFY_SOCKET`; a name starting with `@` is in the abstract
//! namespace. Without the variable (a terminal, the desktop app's own
//! server, a Mac) nothing is sent. A failure to send is never an error: the
//! server serves either way.

use std::path::Path;

/// The socket systemd listens on, if it started this process.
const SOCKET_ENV: &str = "NOTIFY_SOCKET";

/// Listening: ready, and what is being served. Sent at every start,
/// including a restart in place (`exec_self` keeps the process and its
/// environment), so the line follows a change of settings.
pub fn ready(library: Option<&Path>) {
    send(&ready_message(library));
}

fn ready_message(library: Option<&Path>) -> String {
    let serving = match library {
        // One line per field: a newline in the path would start a new field.
        Some(l) => format!("serving {}", l.display().to_string().replace('\n', " ")),
        None => "serving, no library folder".to_string(),
    };
    format!(
        "READY=1\nSTATUS=glitchRx {}, {serving}",
        env!("CARGO_PKG_VERSION")
    )
}

fn send(message: &str) {
    if let Some(socket) = std::env::var_os(SOCKET_ENV) {
        let _ = send_to(&socket, message);
    }
}

#[cfg(target_os = "linux")]
fn send_to(socket: &std::ffi::OsStr, message: &str) -> std::io::Result<()> {
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::net::{SocketAddr, UnixDatagram};

    let bytes = socket.as_bytes();
    let addr = match bytes.strip_prefix(b"@") {
        Some(name) => SocketAddr::from_abstract_name(name)?,
        None => SocketAddr::from_pathname(Path::new(socket))?,
    };
    UnixDatagram::unbound()?.send_to_addr(message.as_bytes(), &addr)?;
    Ok(())
}

/// systemd is Linux only.
#[cfg(not(target_os = "linux"))]
fn send_to(_socket: &std::ffi::OsStr, _message: &str) -> std::io::Result<()> {
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::os::unix::net::UnixDatagram;

    #[test]
    fn the_message_names_the_version_and_library() {
        let v = env!("CARGO_PKG_VERSION");
        assert_eq!(
            ready_message(Some(Path::new("/media/a\nb"))),
            format!("READY=1\nSTATUS=glitchRx {v}, serving /media/a b")
        );
        assert_eq!(
            ready_message(None),
            format!("READY=1\nSTATUS=glitchRx {v}, serving, no library folder")
        );
    }

    #[test]
    fn sends_to_a_socket_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notify");
        let listener = UnixDatagram::bind(&path).unwrap();
        send_to(path.as_os_str(), "READY=1").unwrap();
        let mut buf = [0u8; 64];
        let n = listener.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"READY=1");
    }

    #[test]
    fn sends_to_an_abstract_socket() {
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::net::SocketAddr;
        let name = format!("glitchrx-notify-test-{}", std::process::id());
        let addr = SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
        let listener = UnixDatagram::bind_addr(&addr).unwrap();
        send_to(std::ffi::OsStr::new(&format!("@{name}")), "STATUS=x").unwrap();
        let mut buf = [0u8; 64];
        let n = listener.recv(&mut buf).unwrap();
        assert_eq!(&buf[..n], b"STATUS=x");
    }
}
