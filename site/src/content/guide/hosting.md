# Hosting

glitchRx is built for one artist, on their own computer and their own network. This page covers running it on your computer, reaching it from your phone, and running it around the clock as a service.

## On your computer

```sh
glitchrx serve
```

Open `http://127.0.0.1:2323`. Only this computer can reach it.

To browse a folder of photos from the app, choose a library folder in Settings, or fix one with `--root`:

```sh
glitchrx serve --root ~/Pictures
```

## From your phone

```sh
glitchrx serve --host 0.0.0.0 --token --root ~/Pictures
```

- `--host 0.0.0.0` listens on every network connection, and prints an address for each.
- **Always use `--token` when anything but this computer can reach it.** glitchRx has no accounts, so anyone who can reach the port can use it, and through it read and write in your home folder. `--token` adds a secret to the printed address; open that address once on each device and a cookie keeps you signed in.
- **Reach it over your home network, or a VPN** such as WireGuard when you are out. Do not forward the port to the internet.
- **Add it to your home screen** (in Safari: Share, then Add to Home Screen). It opens full screen with its own icon, like an app. It may ask for the token once, since it keeps its own cookies.

To keep the same token across restarts, put it in the `GLITCHRX_TOKEN` environment variable or a file (`--token-file FILE`), rather than on the command line, where other users on the computer can see it.

The server keeps the four photos you used last in memory; give it about 2 GB for large photos.

## As a service on Linux

For glitchRx that is always there, on a home server or in a container. The examples use a user named `artist`; use your own.

**1. Build it** (see [Install](/docs/install/)), for example in `~/glitchrx`.

**2. Put your photos inside your home folder.** The app's folder pickers only reach folders inside the home folder of the user running it, and do not follow symlinks out of it. Mount or copy your photos under one folder there, for example `~/media/photography` and `~/media/glitch`. Mounting your photo library read-only adds a second guard on top of glitchRx never writing a photo; then save your glitches into the other folder.

**3. Make a token,** readable only by you:

```sh
mkdir -p ~/.config/glitchrx
printf 'GLITCHRX_TOKEN=%s\n' "$(openssl rand -hex 16)" > ~/.config/glitchrx/env
chmod 600 ~/.config/glitchrx/env
```

**4. Add a systemd service,** `/etc/systemd/system/glitchrx.service`:

```ini
[Unit]
Description=glitchRx
After=network-online.target
Wants=network-online.target

[Service]
# glitchRx tells systemd when it is listening, and its version and library
# (the Status: line of systemctl status).
Type=notify
User=artist
EnvironmentFile=/home/artist/.config/glitchrx/env
ExecStart=/home/artist/glitchrx/target/release/glitchrx serve --host 0.0.0.0 --port 2323 --root /home/artist/media
Restart=on-failure
NoNewPrivileges=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectSystem=full
MemoryMax=3G

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now glitchrx
journalctl -u glitchrx -n 5      # the addresses it listens on (the token stays out of the log)
```

`MemoryMax` has systemd restart the service rather than let the machine run out of memory.

**5. Open it** at `http://SERVER-ADDRESS:2323/?token=YOUR-TOKEN` once on each device. `cat ~/.config/glitchrx/env` shows the token.

**The log:** `journalctl -u glitchrx` says what the server did, how long it took and why anything failed. It stays on the server, and names the files opened and exported, but never holds the token or a photo's contents. `GLITCHRX_LOG=warn` in `~/.config/glitchrx/env` keeps it to problems, `GLITCHRX_LOG=debug` says more, and `GLITCHRX_LOG=off` turns it off.

**Updating:**

```sh
cd ~/glitchrx && git pull --ff-only && just build-all && sudo systemctl restart glitchrx
```

**Changing the token:** write a new one into `~/.config/glitchrx/env` as in step 3, restart the service, and open the new address on each device.

## Sharing with friends

glitchRx has no accounts yet: everyone with the token is the same user, with the same access to the server's home folder. So share it only with people you would hand the keys to, and never on a server that holds anything private. A version for sharing more widely, with separate sessions and no access to your files, is planned.

If you do share it, put it behind a tunnel or reverse proxy with HTTPS rather than opening a port, and run it on a machine or container that holds nothing else.
