# glitchRx on macOS

Building and running glitchRx on a Mac (Apple Silicon), and the decisions
still open. Kept in step with photoRx's `docs/macos.md`, section by
section (Phil, 2026-12-07: "make sure they're the same"). Not yet built
on a Mac; this comes from photoRx's first Mac build (2026-12-07) and from
reading the code. Nothing in glitchRx is Linux-only but the install
script, Keep running (systemd) and Show in folder's D-Bus call, which on a
Mac asks Finder instead. The system web view is WebKit (WKWebView), which
ships with macOS, so there is no `webkit2gtk`.

The AUR package and `makepkg` are Arch Linux's. On a Mac, glitchRx is
built from source, as below.

## 0. Only the server

`glitchrx serve` needs no window. Built with the steps in sections 1 and
2:

    just build-all
    target/release/glitchrx serve --root ~/Pictures --host 0.0.0.0 --token

and opened from any browser on the network at port 2323 (D-105), with the
URL it prints. Starting it at login is a **launchd** job (a
`~/Library/LaunchAgents/*.plist`), macOS's counterpart of the systemd user
unit the Linux package ships (`packaging/systemd/glitchrx.service`); to be
written when someone runs glitchRx this way.

## 1. One-time setup

1. **Apple's command line tools** (compiler, linker, `iconutil`). Full
   Xcode is not needed:

       xcode-select --install

2. **Homebrew** (https://brew.sh), then the tools:

       brew install node just cmake

   On a Mac, libjpeg-turbo is built from source and linked into glitchRx
   (`crates/glitchrx-core/Cargo.toml`, with `cmake`), as libwebp always
   is, so the app needs nothing from Homebrew to run, on your Mac or
   another. Linux keeps the system's libjpeg-turbo. (photoRx also needs
   `meson` and `ninja`, for dav1d; glitchRx does not use it.)

3. **Rust** via rustup (https://rustup.rs). It reads
   `rust-toolchain.toml` and fetches the Rust version glitchRx is checked
   with; the target is `aarch64-apple-darwin`.

4. **Tauri's CLI**, which turns the binary into a `.app`:

       cargo install tauri-cli --version "^2" --locked

## 2. Check that it builds

    git clone https://github.com/philcifone/glitchrx.git && cd glitchrx
    just web            # builds web/dist, which the server embeds
    just check          # the gate, desktop crate included
    just desktop        # runs a debug build in a window

glitchRx's server runs inside the app, so it stops with it everywhere;
photoRx's runs as a separate program and needs a guard for that on a Mac.

## 3. Icon

macOS wants one `icon.icns` holding every size. Tauri's CLI makes it from
the 512 px tile, then add `icons/icon.icns` to `bundle.icon` in
`crates/glitchrx-desktop/tauri.conf.json`:

    cd crates/glitchrx-desktop
    cargo tauri icon icons/icon.png --output icons

That command also rewrites the PNGs and adds Windows sizes; keep only
`icon.icns` (`git checkout icons/*.png`, delete the rest). Apple's own
icons sit inside a rounded square at about 80 % of the canvas with a soft
shadow; ours is a plain rounded tile, which Phil is happy with
(2026-11-23).

## 4. Build the app

One command, from the repository folder:

    just mac-app

`scripts/mac-app.sh` builds the web GUI, then the app (`cargo tauri build
--bundles app`, bundling switched on for this build only), and stops if
any binary in it loads a library from outside macOS (`otool -L`).

Results, under `target/release/bundle/macos/`:

- `glitchrx.app`: drag it into `/Applications`, replacing an older copy.
- `glitchrx_X.Y.Z_aarch64.zip`: the app zipped (with `ditto`, which
  keeps its signature), to send to someone. They double-click it and drag
  the app to Applications; section 5 covers the first opening.

No `.dmg`: Tauri's disk image has Finder arrange its window by
AppleScript, which timed out on photoRx's first try (`AppleEvent timed
out (-1712)`; it does when Terminal is not allowed to control Finder, or
over SSH). `cargo tauri build --bundles app,dmg` still makes one where
Finder cooperates.

## 5. Opening it: Gatekeeper and signing

Every Apple Silicon binary must carry a signature; the build gives it a
free "ad-hoc" one automatically. That is enough for your own Mac:

- An app you built yourself runs as is.
- A copy that arrived by AirDrop, a download or a USB stick is
  "quarantined", and macOS refuses it ("cannot be opened" or "damaged").
  Clear the flag once:

      xattr -dr com.apple.quarantine /Applications/glitchrx.app

  or try to open it once, then go to System Settings, Privacy and
  Security, and click **Open Anyway** beside the message about glitchrx.
  (Before macOS 15, right-click and Open also worked; Sequoia removed
  that.) `docs/roadmap.md` has the short version for a friend.

Proper signing only matters for giving the app to other people:

1. Join the Apple Developer Program (99 USD a year).
2. Create a "Developer ID Application" certificate in Xcode or on the
   developer site; it lands in the Keychain.
3. Set `bundle.macOS.signingIdentity` in `tauri.conf.json` to its name.
4. For notarization (Apple scans the app so Gatekeeper opens it without
   warnings), set `APPLE_ID`, `APPLE_PASSWORD` (an app-specific password)
   and `APPLE_TEAM_ID` in the environment; `cargo tauri build` then signs,
   submits and staples the result itself.

## 6. Decisions and checks for that session

- **The settings folder** (decided, D-107). glitchRx keeps `config.toml`,
  its setlists and the desktop app's secrets (`token`, `desktop-key`,
  D-106) in `~/.config/glitchrx` on a Mac too, as photoRx keeps its data
  folder in `~/.local/share/photorx`: the same as on Linux, not in
  `~/Library/Application Support`. photoRx's Mac app already works this
  way, so nothing moves, and one set of paths serves every system. The
  folder is hidden in Finder (Cmd+Shift+. shows it).
- **C libraries linked in.** libjpeg-turbo by the `cmake` feature on a Mac
  (`crates/glitchrx-core/Cargo.toml`), libwebp always from its bundled
  source, so the app can be handed to another Mac. Check on the first
  build that the golden hashes still pass (`just check`): the bundled
  libjpeg-turbo may be a different version from Linux's, and the
  accurate IDCT should keep the bytes the same (D-25).
- **Intel Macs.** Only if someone needs it: `rustup target add
  x86_64-apple-darwin` and `--target universal-apple-darwin`, with a
  libjpeg-turbo for both architectures.
- **Keep running and Open to other devices (D-106).** On Linux, Keep
  running is a systemd user unit. On a Mac it would be a launchd
  LaunchAgent the app writes and loads (`launchctl bootstrap gui/$UID`);
  until then the switch is hidden there. Open to other devices works on
  a Mac as it is.
- **Title bar.** The default is a normal macOS title bar above our own top
  bar. Tauri can overlay the traffic-light buttons onto the page
  (`titleBarStyle: "Overlay"`) for a more native look; the name tab
  would then need a left inset for them.
- **Menus and shortcuts.** Tauri gives a Mac app the standard menu bar
  (Quit, Edit with copy and paste). The GUI already takes Cmd as well as
  Ctrl for undo; check that the Edit menu's own Undo does not swallow
  Cmd+Z before the page sees it.
- **Folders.** Dialogs start in `~/Pictures`, which exists on every Mac.
  The first Open may trigger macOS's "allow access to Pictures" prompt.
- **Downloads.** The desktop app saves to `~/Downloads` (D-102), which
  every Mac has; Show in folder asks Finder (`open -R`).
- **Opening projects with a double click.** `tauri.conf.json` already
  declares the `.glrx` file type, which the bundler writes into the app's
  `Info.plist`. But macOS hands the file to a running app as an event
  (`tauri::RunEvent::Opened { urls }`), not as a command-line argument as
  Linux does, so `main.rs` needs to catch that event, put the path where
  the `launch_file` command finds it, and tell a window already open to
  ask.
