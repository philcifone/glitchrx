//! Keep running (D-106, from photoRx 0.15.0's D-83): glitchRx's server as
//! a systemd user service, so it serves with the window closed and from
//! login, and the window joins it when opened. photoRx's, with the name
//! changed.
//!
//! The AUR package ships the unit (`/usr/lib/systemd/user/glitchrx.service`,
//! from `packaging/systemd`). Installed otherwise (`just install-desktop`),
//! the app writes the same unit into `~/.config/systemd/user`, naming the
//! `glitchrx` it runs. Either way the unit runs `glitchrx serve --desktop` on
//! the default settings and port, which is why Keep running is offered
//! only to a window on that port.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The unit's name, as the package installs it.
pub const UNIT: &str = "glitchrx.service";

/// Where the package puts the unit.
const PACKAGED: &str = "/usr/lib/systemd/user/glitchrx.service";

/// `systemctl --user ARGS`, quietly; whether it succeeded.
fn quiet(args: &[&str]) -> bool {
    Command::new("systemctl")
        .arg("--user")
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// `systemctl --user ARGS`, or what it said when it failed.
fn run(args: &[&str]) -> Result<(), String> {
    let out = Command::new("systemctl")
        .arg("--user")
        .args(args)
        .output()
        .map_err(|e| format!("cannot run systemctl: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "systemctl --user {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Is there a systemd user manager to ask? (Not on every Linux, and not
/// on a Mac.)
pub fn available() -> bool {
    quiet(&["show-environment"])
}

/// Is Keep running on: the unit enabled to start at login?
pub fn enabled() -> bool {
    quiet(&["is-enabled", "--quiet", UNIT])
}

/// Start the unit if it is not running (an enabled unit the window joins).
pub fn start() -> Result<(), String> {
    run(&["start", UNIT])
}

/// The unit text for a `glitchrx` at `bin`: the packaged unit's, with its
/// path.
pub fn unit_text(bin: &Path) -> String {
    include_str!("../../../packaging/systemd/glitchrx.service")
        .replace("/usr/bin/glitchrx", &bin.to_string_lossy())
}

/// The user's own unit file, `~/.config/systemd/user/glitchrx.service`.
fn user_unit() -> Option<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|x| !x.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(config.join("systemd/user").join(UNIT))
}

/// Make sure a unit exists: the package's, or one written for `bin`.
fn ensure_unit(bin: &Path) -> Result<(), String> {
    if Path::new(PACKAGED).is_file() {
        return Ok(());
    }
    let path = user_unit().ok_or("no home folder for the service file")?;
    let text = unit_text(bin);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        run(&["daemon-reload"])?;
    }
    Ok(())
}

/// Keep running on: enable the unit and start it now. `bin` is made a full
/// path first: systemd takes no relative one (`GLITCHRX_BIN=target/debug/
/// glitchrx` in development wrote one, and the unit would not load). A bare
/// name stays as it is; systemd looks it up on its own `PATH`.
pub fn enable(bin: &Path) -> Result<(), String> {
    let full;
    let bin = if bin.components().count() > 1 {
        full = bin
            .canonicalize()
            .map_err(|e| format!("{}: {e}", bin.display()))?;
        full.as_path()
    } else {
        bin
    };
    ensure_unit(bin)?;
    run(&["enable", "--now", UNIT])
}

/// Keep running off: stop the unit and no longer start it at login.
pub fn disable() -> Result<(), String> {
    run(&["disable", "--now", UNIT])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_written_unit_names_this_glitchrx() {
        let text = unit_text(Path::new("/home/someone/.local/bin/glitchrx"));
        assert!(text.contains("ExecStart=/home/someone/.local/bin/glitchrx serve --desktop"));
        assert!(!text.contains("/usr/bin/glitchrx"));
        assert!(text.contains("WantedBy=default.target"));
    }
}
