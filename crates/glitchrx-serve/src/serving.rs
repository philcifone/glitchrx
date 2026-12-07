//! How the desktop app's server is reached (D-106, from photoRx's D-83):
//! its secrets, kept in files so a phone stays signed in from one start to
//! the next, and this computer's addresses, for Settings' Open to other
//! devices and its QR code.
//!
//! The secrets live beside `config.toml` in `~/.config/glitchrx`, glitchRx's
//! one folder (photoRx keeps them in its data folder):
//!
//! - `token`: the access token, which phones and browsers sign in with;
//! - `desktop-key`: the app's own key (D-101), which only its window holds.
//!
//! Each is one line of 32 hex digits, readable by its owner alone, made by
//! whichever of the app and `glitchrx serve --desktop` starts first.

use std::io::{self, Write};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};

use crate::docs::random_hex;

/// The token's file, in [`dir`].
pub const TOKEN_FILE: &str = "token";
/// The desktop key's file, in [`dir`].
pub const DESKTOP_KEY_FILE: &str = "desktop-key";

/// `~/.config/glitchrx` (or under `$XDG_CONFIG_HOME`), where the secrets
/// and `config.toml` live.
pub fn dir() -> Option<PathBuf> {
    crate::presets::default_dir().and_then(|d| d.parent().map(Path::to_path_buf))
}

/// A secret kept in `path`: its first line, or, if the file is missing or
/// holds too short a line, a new one written there.
pub fn secret_file(path: &Path) -> io::Result<String> {
    if let Ok(text) = std::fs::read_to_string(path) {
        let line = text.lines().next().unwrap_or("").trim();
        if line.len() >= 32 {
            return Ok(line.to_string());
        }
    }
    write_secret(path)
}

/// A new secret into `path`, replacing any there. Written whole to a side
/// file (mode 600 from the start, so it is never readable by others) and
/// renamed into place, so a reader never sees half of one.
pub fn write_secret(path: &Path) -> io::Result<String> {
    let secret = random_hex(16);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = path.with_extension("part");
    let _ = std::fs::remove_file(&part);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = (|| {
        let mut f = options.open(&part)?;
        f.write_all(format!("{secret}\n").as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&part, path)
    })();
    written.map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    Ok(secret)
}

/// Interfaces other devices cannot reach this computer through: the
/// bridges containers and virtual machines make for themselves.
const INNER_INTERFACES: &[&str] = &[
    "docker", "br-", "veth", "virbr", "lxcbr", "lxdbr", "podman", "cni",
];

/// This computer's IPv4 addresses another device might use: no loopback,
/// no link-local, no container bridges; the default route's (usually the
/// LAN) before the rest (VPNs).
pub fn reachable_addresses() -> Vec<String> {
    let first = default_route_interface();
    let mut ips: Vec<(bool, Ipv4Addr)> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !INNER_INTERFACES.iter().any(|p| i.name.starts_with(p)))
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_link_local() => {
                Some((i.name != first, v4))
            }
            _ => None,
        })
        .collect();
    ips.sort();
    ips.dedup();
    ips.into_iter().map(|(_, ip)| ip.to_string()).collect()
}

/// The interface of the default route (`/proc/net/route`'s line whose
/// destination is 0), or "" if there is none (or no such file: a Mac).
fn default_route_interface() -> String {
    std::fs::read_to_string("/proc/net/route")
        .ok()
        .and_then(|t| {
            t.lines()
                .skip(1)
                .map(|l| l.split_whitespace().collect::<Vec<_>>())
                .find(|f| f.get(1) == Some(&"00000000"))
                .and_then(|f| f.first().map(|n| n.to_string()))
        })
        .unwrap_or_default()
}

/// A QR code of `url` as SVG, in the app's colors.
pub fn qr_svg(url: &str) -> Result<String, String> {
    use qrcode::render::svg::Color;
    let code = qrcode::QrCode::new(url.as_bytes()).map_err(|e| e.to_string())?;
    Ok(code
        .render::<Color>()
        .min_dimensions(160, 160)
        .quiet_zone(true)
        .dark_color(Color("#1d2021"))
        .light_color(Color("#ebdbb2"))
        .build())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_file_is_made_once_and_kept_private() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub/token");
        let first = secret_file(&path).unwrap();
        assert_eq!(first.len(), 32);
        assert_eq!(secret_file(&path).unwrap(), first, "read back, not remade");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // A new one replaces it.
        assert_ne!(write_secret(&path).unwrap(), first);
        // A damaged file is replaced rather than trusted.
        std::fs::write(&path, "short\n").unwrap();
        assert_eq!(secret_file(&path).unwrap().len(), 32);
    }

    #[test]
    fn a_qr_code_is_svg() {
        let svg = qr_svg("http://192.168.1.2:2323/?token=abc").unwrap();
        assert!(
            svg.starts_with("<?xml") || svg.starts_with("<svg"),
            "{svg:.40}"
        );
        assert!(svg.contains("#1d2021"));
    }
}
