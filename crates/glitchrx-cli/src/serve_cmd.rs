//! `glitchrx serve`: start the web GUI.
//!
//! Dispatched before the normal argument parsing when the first argument is
//! the word `serve`. (A photo literally named `serve` can still be glitched
//! as `./serve`.)

use std::ffi::OsString;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use glitchrx_serve::{Config, DEFAULT_PORT, Desktop, docs::random_hex, serve};

/// Start the glitchrx web GUI.
#[derive(Debug, Parser)]
#[command(
    name = "glitchrx serve",
    version,
    about = "Start the glitchrx web GUI. Photos stay on this machine: the browser sends them \
             to this server and nowhere else.",
    after_help = "Examples:\n  glitchrx serve\n  glitchrx serve --root ~/Pictures\n  \
                  glitchrx serve --host 0.0.0.0 --token --root ~/Pictures\n  \
                  GLITCHRX_TOKEN=SECRET glitchrx serve --host 0.0.0.0\n  \
                  glitchrx serve --desktop   (as the desktop app's Keep running)\n\n\
                  Environment:\n  GLITCHRX_TOKEN  the access token, kept out of `ps` and the \
                  startup lines (a systemd EnvironmentFile is the usual place)"
)]
struct ServeCli {
    /// Address to listen on. Default: this machine only (127.0.0.1), or with
    /// --desktop, as Settings' Open to other devices says. Use 0.0.0.0 (or
    /// a LAN or WireGuard address) to reach it from a phone.
    #[arg(long)]
    host: Option<IpAddr>,

    /// Port to listen on (0 picks a free one).
    #[arg(long, default_value_t = DEFAULT_PORT)]
    port: u16,

    /// Directory the GUI may browse, open from and save into.
    #[arg(long, value_name = "DIR")]
    root: Option<PathBuf>,

    /// Require a shared access token. Without a value, it comes from
    /// --token-file or GLITCHRX_TOKEN, or else one is generated and printed
    /// as part of the URL. A value given here is visible to every user on
    /// the machine (in `ps`); prefer GLITCHRX_TOKEN or --token-file.
    #[arg(long, value_name = "SECRET", num_args = 0..=1, require_equals = true)]
    token: Option<Option<String>>,

    /// Read the access token from a file (its first line). Keep the file
    /// readable by its owner only (chmod 600).
    #[arg(long, value_name = "FILE")]
    token_file: Option<PathBuf>,

    /// Directory for saved setlists (shared by every device using this
    /// server). Default: ~/.config/glitchrx/setlists. (`--presets` before
    /// 0.4.0 still works.)
    #[arg(long = "setlists", alias = "presets", value_name = "DIR")]
    presets: Option<PathBuf>,

    /// Settings file: the library and export folders chosen in the GUI.
    /// Default: ~/.config/glitchrx/config.toml. --root overrides its library.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// Serve for the desktop app (D-106), as Keep running's service does:
    /// the token and the app's key from files beside config.toml (made the
    /// first time, readable by you alone), the address from Settings' Open
    /// to other devices, and the app's own features for its window.
    #[arg(long)]
    desktop: bool,
}

/// The environment variable that carries the token (see [`resolve_token`]).
const TOKEN_ENV: &str = "GLITCHRX_TOKEN";

pub fn main(args: Vec<OsString>) -> ExitCode {
    let cli = ServeCli::parse_from(std::iter::once(OsString::from("glitchrx serve")).chain(args));
    // After the arguments, so --help and mistakes in them stay plain text.
    glitchrx_serve::logs::init(false);
    let from_file = match cli.token_file.as_deref().map(read_token_file).transpose() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("glitchrx serve: {e}");
            return ExitCode::from(2);
        }
    };
    // The desktop app's server keeps its token and the app's key in files
    // (D-106); otherwise the token is as given.
    let desktop = match cli.desktop.then(desktop_secrets).transpose() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("glitchrx serve: {e}");
            return ExitCode::from(1);
        }
    };
    let env = std::env::var(TOKEN_ENV).ok();
    let token = match (&desktop, &cli.token, &from_file) {
        (Some((_, token)), None, None) => Ok(Some(Token {
            secret: token.clone(),
            source: Source::File,
        })),
        _ => resolve_token(cli.token, from_file, env),
    };
    let token = match token {
        Ok(t) => t,
        Err(e) => {
            eprintln!("glitchrx serve: {e}");
            return ExitCode::from(2);
        }
    };
    let config = Config {
        host: cli.host,
        port: cli.port,
        root: cli.root,
        // Only a token made just now is printed in full: there is no other
        // way to learn it. One the operator supplied stays out of the
        // journal, which keeps every startup line.
        reveal_token: token
            .as_ref()
            .is_some_and(|t| t.source == Source::Generated),
        token: token.map(|t| t.secret),
        presets: cli.presets.or_else(glitchrx_serve::presets::default_dir),
        pictures: glitchrx_serve::pictures::default_dir(),
        thumbs: glitchrx_serve::thumbs::default_dir(),
        settings: cli.config.or_else(glitchrx_serve::settings::default_file),
        desktop: desktop.map(|(d, _)| d),
    };
    match serve(config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("glitchrx serve: {e}");
            ExitCode::from(1)
        }
    }
}

/// `--desktop`'s secrets (D-106): the app's key and the token, from their
/// files in `~/.config/glitchrx`, made there the first time.
fn desktop_secrets() -> Result<(Desktop, String), String> {
    use glitchrx_serve::serving;
    let dir = serving::dir().ok_or("no home folder for the desktop app's secrets")?;
    let token_file = dir.join(serving::TOKEN_FILE);
    let token = serving::secret_file(&token_file).map_err(|e| e.to_string())?;
    let key =
        serving::secret_file(&dir.join(serving::DESKTOP_KEY_FILE)).map_err(|e| e.to_string())?;
    Ok((Desktop { key, token_file }, token))
}

/// Where the token came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Flag,
    File,
    Env,
    Generated,
}

#[derive(Debug, PartialEq, Eq)]
struct Token {
    secret: String,
    source: Source,
}

/// Pick the access token. The first that is set wins: `--token=SECRET`,
/// then `--token-file`, then `GLITCHRX_TOKEN`; a bare `--token` with none
/// of those generates one. No token at all only when none is asked for.
/// An empty environment variable counts as unset (systemd writes
/// `GLITCHRX_TOKEN=` for a blank line).
fn resolve_token(
    flag: Option<Option<String>>,
    file: Option<String>,
    env: Option<String>,
) -> Result<Option<Token>, String> {
    let given = |secret: String, source: Source| -> Result<Option<Token>, String> {
        check_token(&secret, source)?;
        Ok(Some(Token { secret, source }))
    };
    if let Some(Some(t)) = &flag
        && !t.is_empty()
    {
        return given(t.clone(), Source::Flag);
    }
    if let Some(t) = file {
        return given(t, Source::File);
    }
    if let Some(t) = env.filter(|t| !t.is_empty()) {
        return given(t, Source::Env);
    }
    Ok(flag.map(|_| Token {
        secret: random_hex(16),
        source: Source::Generated,
    }))
}

/// A token travels in a URL and a cookie, so it is limited to the
/// characters that need no escaping in either.
fn check_token(t: &str, source: Source) -> Result<(), String> {
    let name = match source {
        Source::Flag => "--token",
        Source::File => "the --token-file",
        Source::Env => TOKEN_ENV,
        Source::Generated => return Ok(()),
    };
    if t.is_empty() {
        return Err(format!("{name} is empty"));
    }
    if !t
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_.~".contains(c))
    {
        return Err(format!("{name} may only use letters, digits and -_.~"));
    }
    Ok(())
}

/// The first line of a token file, trimmed. Warns (but goes on) when other
/// users can read it.
fn read_token_file(path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("--token-file {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path)
            && meta.permissions().mode() & 0o077 != 0
        {
            eprintln!(
                "glitchrx serve: warning: {} can be read by other users (chmod 600 it)",
                path.display()
            );
        }
    }
    Ok(text.lines().next().unwrap_or("").trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Option<String> {
        Some(v.to_string())
    }

    fn pick(
        flag: Option<Option<String>>,
        file: Option<String>,
        env: Option<String>,
    ) -> Option<(String, Source)> {
        resolve_token(flag, file, env)
            .unwrap()
            .map(|t| (t.secret, t.source))
    }

    #[test]
    fn no_token_unless_one_is_asked_for() {
        assert_eq!(pick(None, None, None), None);
    }

    #[test]
    fn the_environment_alone_turns_the_token_on() {
        // The systemd unit sets GLITCHRX_TOKEN and passes no --token.
        assert_eq!(
            pick(None, None, s("abc")),
            Some(("abc".into(), Source::Env))
        );
    }

    #[test]
    fn an_empty_variable_counts_as_unset() {
        assert_eq!(pick(None, None, s("")), None);
        let (t, src) = pick(Some(None), None, s("")).unwrap();
        assert_eq!((t.len(), src), (32, Source::Generated));
    }

    #[test]
    fn flag_then_file_then_environment() {
        assert_eq!(
            pick(Some(s("f")), s("file"), s("env")),
            Some(("f".into(), Source::Flag))
        );
        assert_eq!(
            pick(None, s("file"), s("env")),
            Some(("file".into(), Source::File))
        );
        // A bare --token takes a supplied token instead of making one.
        assert_eq!(
            pick(Some(None), None, s("env")),
            Some(("env".into(), Source::Env))
        );
    }

    #[test]
    fn a_bare_token_flag_generates_one() {
        let (t, src) = pick(Some(None), None, None).unwrap();
        assert_eq!(src, Source::Generated);
        assert_eq!(t.len(), 32);
    }

    #[test]
    fn bad_characters_are_refused_from_every_source() {
        assert!(resolve_token(Some(s("a b")), None, None).is_err());
        assert!(resolve_token(None, s("a/b"), None).is_err());
        assert!(resolve_token(None, None, s("a&b")).is_err());
    }

    #[test]
    fn an_empty_token_file_is_refused() {
        let e = resolve_token(None, s(""), s("env")).unwrap_err();
        assert!(e.contains("--token-file"), "{e}");
    }

    #[test]
    fn a_token_file_gives_its_first_line_trimmed() {
        let dir = std::env::temp_dir().join(format!("glitchrx-token-{}", random_hex(4)));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("token");
        std::fs::write(&f, "  s3cret \nignored\n").unwrap();
        assert_eq!(read_token_file(&f).unwrap(), "s3cret");
        assert!(read_token_file(&dir.join("missing")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
