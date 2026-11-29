# Install

glitchRx runs on your own computer. There are no ready-made downloads yet, so you build it from source. It takes a few minutes and about 2 GB of memory, and gives you a single program that needs nothing else to run but libjpeg-turbo.

That one program is three tools:

- **A web app** (`glitchrx serve`) for a browser on the same computer, or for a phone or tablet over your home network or a VPN. You can add it to a phone's home screen and use it like an app.
- **A desktop app** (Linux today, macOS planned) with the same app in its own window.
- **A command line** (`glitchrx`) for scripts and batches.

All three use the same engine, so a picture comes out the same from each, byte for byte.

## What you need

- **Rust** 1.88 or newer: your system's package if it is new enough, otherwise [rustup](https://rustup.rs).
- **Node.js and npm** (a current LTS), to build the app's screens. Without them you get the command line only.
- **libjpeg-turbo** with its TurboJPEG headers.
- **git**, and optionally [just](https://github.com/casey/just), which runs the build steps by name.

| System | Install |
| --- | --- |
| Arch Linux | `sudo pacman -S --needed base-devel git rust nodejs npm libjpeg-turbo just` |
| Debian, Ubuntu | `sudo apt install build-essential git pkg-config nodejs npm libturbojpeg0-dev`, then rustup |
| Fedora | `sudo dnf install gcc git pkgconf nodejs npm turbojpeg-devel`, then rustup |
| macOS, Windows | rustup and Node.js, then build with `--features glitchrx-core/vendored` (below); this builds libjpeg-turbo too and needs cmake and nasm |

If your system's Node.js is old and the build complains, install a current LTS from nodejs.org or with a version manager.

## Build

```sh
git clone <repository URL> glitchrx
cd glitchrx
just build-all
```

Without `just`:

```sh
cd web && npm ci && npm run build && cd ..
cargo build --release -p glitchrx-cli
```

The program is `target/release/glitchrx`. Copy it anywhere you like, for example `~/.local/bin/` to run it by name. On macOS or Windows without libjpeg-turbo installed, add `--features glitchrx-core/vendored` to the `cargo` command.

## Run it

```sh
glitchrx serve
```

Then open `http://127.0.0.1:7878` in a browser. [Your first jam](/docs/first-jam/) takes it from there. To use it from your phone, see [Hosting](/docs/hosting/).

## The desktop app (Linux)

The desktop app needs `webkit2gtk-4.1` (on Arch: `sudo pacman -S webkit2gtk-4.1`). From the folder you cloned:

```sh
just install-desktop        # or: scripts/install-desktop.sh
```

It installs for your user only, with a launcher entry, and opens `.glrx` projects with a double click. `just uninstall-desktop` removes it.

## Update

The app's screens are built into the program, so pulling new code changes nothing until you build again:

```sh
git pull && just build-all
```

Setlists and projects from older versions always open in newer ones, and give the same picture.
