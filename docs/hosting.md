# Hosting glitchRx for other people

How to put the web GUI where other people can use it: first a close
circle, later perhaps the general public. Written 2026-11-23 against the
code as it is on `main`; the "must build first" lists are work that has not
been done yet.

For running it for yourself, in a container of your own with your photo
library mounted, see [section 8](#8-personal-use-your-own-container-from-github).
For the docs and showcase site, see [section 9](#9-the-docs-site-its-own-container).
For one beta tester in a container of their own, step by step on
Proxmox, see [section 10](#10-a-beta-testers-container-step-by-step).

## 1. Where it stands today

`glitchrx serve` is built for one trusted person on their own network:

- **One shared token.** `--token` is a single password for everyone; there
  are no accounts and no per-person sessions.
- **It can reach the server's disk.** Several endpoints read or write
  files on the machine it runs on, by design, for Phil's own library:
  - read: `/api/browse`, `/api/thumb`, `/api/folders`, `/api/docs/open`,
    `/api/recipes`, `/api/recipe`, `/api/settings`
  - write: `/api/settings` (PUT, which also chooses the library folder,
    so a visitor could point it anywhere the process can read),
    `/api/docs/{id}/save`, `save-to`, `save-as`, `/api/presets` (PUT,
    DELETE)
  - the desktop dialogs (`/api/desktop/open`, `save-as`) only exist in
    the desktop app.
- **Open photos are shared.** The server keeps the 4 most recently used
  photos for everyone together. With several visitors they would push
  each other's photos out. Photo ids are 128-bit random, so nobody can
  guess someone else's, but nothing ties a photo to the person who
  uploaded it either.
- **Limits that exist:** uploads up to 1.5 GB (a project's original up to 1 GB); live previews give up after
  3 seconds; preview images at most 4096 px a side.
- **Limits that do not exist yet:** no cap on a picture's pixel count (a
  small file can claim 60,000 x 60,000 pixels and make the server try to
  allocate 10 GB: a "decompression bomb"); no limit on renders running at
  once or per visitor; no time limit on exports.

Good news for privacy, already true:

- Uploaded photos live only in memory. Nothing is written to disk unless
  someone uses the save endpoints above, and they are switched off in the
  public mode described below.
- Exports keep the color profile but drop EXIF, so no GPS position,
  camera serial or date leaves with the picture.
- No network calls at runtime, no analytics, no external fonts or scripts.

## 2. Stage 1: a close circle (soon, small changes)

For a handful of friends who you trust not to poke at it:

1. **A dedicated container or VM.** An unprivileged LXC container (or a
   small VM) on your server that holds nothing personal: no bind mounts
   of your photo library, no shared home folder. If someone did reach the
   disk endpoints, all they would find is an empty container.
2. **Run it as an unprivileged service,** bound to localhost only, so the
   tunnel is the only way in:

       glitchrx serve --host 127.0.0.1 --port 2323 --root /srv/glitch-empty

   `--root` on an empty folder fixes the library there; Settings cannot
   move it.
3. **Cloudflare Tunnel** (`cloudflared`) inside the container, pointing a
   hostname at `http://127.0.0.1:2323`. See section 4.
4. **Cloudflare Access in front** (Zero Trust, free for up to 50 users): a
   policy that lets in only your friends' email addresses, who sign in
   with a one-time code sent by email. Nobody else ever reaches the app,
   so the open endpoints above are not exposed to the internet at large.
5. **Firewall the container off from your LAN.** It needs outbound
   internet (for the tunnel) and nothing else: no route to your NAS,
   router admin page or other machines.
6. Tell your friends the 4-photos-at-once limit: if several use it at the
   same moment, an idle photo may need opening again.

## 3. Stage 2: the general public (needs building first)

### Must build first: a public mode

A `--public` switch (or a separate small binary) that:

- **Removes every disk endpoint** listed in section 1, and saving
  setlists; built-in setlists could stay, read-only and compiled in.
- **Gives each visitor their own session:** a random, HTTP-only, SameSite
  cookie; photos belong to the session that uploaded them, and requests for
  another session's photo get 404.
- **Caps memory:** at most 1 or 2 open photos per session, a server-wide
  memory budget (for example 2 GB) with the least recently used photos
  closed first, and a "server is busy" message instead of running out.
- **Deletes idle photos:** after 15 to 30 minutes without a request, and
  when the visitor leaves (a `navigator.sendBeacon` on page close). The
  memory is simply dropped; nothing was ever on disk.
- **Caps picture size:** done for every mode in 0.4.0 (D-90): anything
  over 200 megapixels is refused from its header, before decoding. Public
  mode may want a lower budget (say 50).
- **Limits work:** renders at once no more than the CPU cores, at most one
  running per session, and a time limit on exports (under the tunnel's
  100 seconds, see section 4).
- **Logs nothing personal:** no file names, no IP addresses in the app's
  own logs (Cloudflare has its own).
- **Sends security headers:** a strict Content Security Policy (the GUI
  already loads nothing from other sites), `frame-ancestors 'none'`,
  `Referrer-Policy: no-referrer`. `nosniff` is already sent.
- **Has a short privacy note** in the GUI: photos stay in memory, are
  deleted after N minutes, are never stored or looked at.

Effort: roughly a phase of its own (about the size of Phase 5e plus
tests), mostly in `glitchrx-serve`.

### Also worth doing

- **Rate limits at the edge.** A Cloudflare rate-limiting rule on
  `POST /api/docs` (uploads), for example 10 a minute per IP.
- **Bot protection.** Cloudflare Turnstile on the first upload, if the
  site gets found by scrapers.
- **A terms and privacy page,** even a short one, once strangers use it.
- **Updates.** Rebuild and restart when dependencies get security fixes
  (`cargo audit` in the gate would flag them).

## 4. Cloudflare Tunnel: yes, with three limits to know

A tunnel suits this well. `cloudflared` makes an outbound connection to
Cloudflare, so no port is opened on your router, your home IP is not
published, and Cloudflare absorbs attacks before they reach you.

Limits that matter for this app:

1. **Upload size: 100 MB per request** on the Free and Pro plans. Camera
   JPEGs (10 to 40 MB) are fine; a large uncompressed TIFF may be refused
   with error 413. Either cap uploads at 100 MB in public mode with a clear
   message, or tell people to use JPEG.
2. **Response time: 100 seconds.** A request that takes longer ends in
   error 524. Previews are far faster; a heavy export of a very large
   photo is the only risk, which the export time limit above covers.
3. **Terms of service.** Cloudflare's terms restrict using its network
   mainly to serve large amounts of video or other big media. A small
   image tool should be fine; read the current terms before a public
   launch, and keep in mind that images here are generated on request,
   not cached.

Setup, inside the container:

    # Install cloudflared (Debian/Ubuntu package from Cloudflare's repo),
    # then, logged into your Cloudflare account:
    cloudflared tunnel login
    cloudflared tunnel create glitch
    cloudflared tunnel route dns glitch glitch.example.com
    # /etc/cloudflared/config.yml:
    #   tunnel: glitch
    #   credentials-file: /etc/cloudflared/<id>.json
    #   ingress:
    #     - hostname: glitch.example.com
    #       service: http://127.0.0.1:2323
    #     - service: http_status:404
    cloudflared service install

Alternatively, create the tunnel from the Zero Trust dashboard and paste
its one-line install command; that also makes adding Access (stage 1)
point-and-click.

## 5. Hardware

Measured on a 12-megapixel (4000 x 3000) test picture, release build, on
a 16-thread desktop:

| | Time | Memory |
|---|---|---|
| Server at rest | | about 120 MB |
| One open photo, previews and an exact render | | about 100 MB more |
| Live preview of 3 jams (phone screen size) | 5 to 60 ms | |
| Exact full-size render of the same | 20 to 400 ms (first one slowest) | |
| JPEG export | about 50 ms after a render | |

Memory grows with the photo: roughly 8 to 9 bytes per pixel while open
(the original, the working canvas, cached jams and renders), so a
24-megapixel photo takes about 200 MB and a 50-megapixel one about 450 MB.
Since 0.4.2 a photo also keeps the renders of its last three work sizes,
and the server keeps drawn masks (up to 384 MB in all), so allow up to
twice that for a photo being worked on with masks. (Estimates from the
cache sizes; to be measured.)

Since 0.4.2 a render uses every core the container has for most of its
work (adjustments, pixel sort, masks, pull, RGB and stereo channels); a
mono audio effect still runs on one. Several people share the cores
rather than each taking them all. More cores help most with masks, pixel
work and RGB setlists; a faster core helps everything. The speed report,
`docs/speed/report.md`, has the numbers from an 8-core desktop and what
to expect from smaller machines. Rough guide for a 24 MP photo and a
long setlist: 3 cores make a full-size render a few seconds; 1 core makes
it several times that, though previews stay usable.

Suggested sizes:

- **Close circle (a few people, now and then):** 2 vCPU, 2 GB RAM,
  a few GB of disk for the system. A spare corner of a home server is
  plenty.
- **Small public site (tens of people at once):** 4 vCPU, 4 to 8 GB RAM,
  with the public mode's memory budget set to about half the RAM.
- **Busier:** CPU becomes the limit before memory does. Scale up the
  container's cores, or run several containers behind one tunnel
  (Cloudflare balances them), each with its own sessions.

Disk is never the issue: nothing is stored.

## 6. Locking down the container

For the public or friends container of sections 3 and 4, which holds no
personal files. For your own container with your photos, use the unit in
section 8.4 instead: this one cannot see any home folder.

- **Unprivileged LXC** (or a VM if you want a stronger wall), with only
  the binary and `cloudflared` installed.
- **A systemd unit with hardening** for glitchrx:

      [Service]
      ExecStart=/usr/local/bin/glitchrx serve --host 127.0.0.1 --port 2323 --root /srv/glitch-empty
      DynamicUser=yes
      ProtectSystem=strict
      ProtectHome=yes
      PrivateTmp=yes
      PrivateDevices=yes
      NoNewPrivileges=yes
      RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
      MemoryMax=3G
      CPUQuota=300%
      Restart=on-failure

  `MemoryMax` makes the kernel stop the app, not the host, if a bug or an
  attack ever eats memory; systemd restarts it.
- **No inbound ports** on the container; the tunnel is outbound.
- **Outbound firewall:** allow only what `cloudflared` needs (Cloudflare's
  network on port 7844, and 443) and DNS; block the LAN ranges.
- **Automatic security updates** for the container's OS
  (`unattended-upgrades` on Debian).

## 7. Checklist

Stage 1 (close circle):

- [ ] Empty unprivileged container, LAN blocked
- [ ] glitchrx as a hardened systemd service on 127.0.0.1, `--root` on an
      empty folder
- [ ] Cloudflare Tunnel to a hostname
- [ ] Cloudflare Access policy with your friends' emails
- [ ] Try it from a phone off your network

Stage 2 (public), after building public mode:

- [ ] Public mode: no disk endpoints, sessions, memory budget, idle
      deletion, pixel cap, render limits, headers, privacy note
- [ ] Upload cap matched to the tunnel's 100 MB
- [ ] Rate-limiting rule on uploads
- [ ] Access policy removed (or kept for a beta)
- [ ] Terms and privacy page
- [ ] Load test: several phones at once, a 50-megapixel photo, a
      decompression bomb (refused)

## 8. Personal use: your own container, from GitHub

Phil's setup (2026-11-24): an Arch Linux LXC container that clones the
code from GitHub, builds it, and runs it as a service for himself over the
LAN and WireGuard, with his photography dataset and a glitch dataset
bind-mounted from ZFS. Unlike section 2, this container holds personal
files on purpose; that is fine because only you reach it. Never put it
behind a tunnel or a forwarded port as it is.

### 8.1 GitHub

Everything so far is committed locally only. Pushing `main` sends its whole
history (every branch was merged into it); the old branch names can stay
local.

1. On GitHub, create an **empty** repository: no README, licence or
   `.gitignore` (the project has its own).
2. On the development machine:

       git remote add origin git@github.com:USER/glitchrx.git
       git push -u origin main
       git push origin archive/jpeg-bytes     # the README points old setlists here

3. In the container, clone it:
   - public repository: `git clone https://github.com/USER/glitchrx.git`
   - private repository: make an SSH key in the container
     (`ssh-keygen -t ed25519`), add the public half to the repository as a
     **read-only deploy key** (Settings, Deploy keys), and clone with the
     `git@github.com:` address.

`samples/` (personal photos) is in `.gitignore` and has never been
committed; nothing in the history needs removing before a push.

### 8.2 Packages (Arch)

    sudo pacman -S --needed base-devel git rust nodejs npm libjpeg-turbo just

Arch's `rust` package is current and updates with `pacman -Syu`, which is
all a server needs. `rust` and `rustup` conflict; if `rust` is already
installed (paru pulls it in), keep it. rustup is only worth it for
switching toolchains or cross-compiling.

Building needs about 2 GB of memory and a few minutes on four cores;
running needs only `libjpeg-turbo`. Give the container 4 GB of RAM and a
few cores.

### 8.3 Folders

The folder pickers in Settings and Save As reach folders **inside the home
folder of the user running the server**, plus any listed as `browse` in
`~/.config/glitchrx/config.toml` (after 0.7.1), and refuse symlinks that
lead out of them:

    browse = ["/mnt/photography", "/mnt/glitch"]

Only whoever runs the server can change that list (or the desktop app's
own window, under Settings, Other devices); a page with the token cannot.
Folders listed there appear as a choice above the picker's folders. The
older way still works too: mount both datasets inside that home, under one
parent:

    /home/phil/media/photography    bind mount, read-only
    /home/phil/media/glitch         bind mount, read-write

Then start the server with `--root /home/phil/media` (Open browses both)
and set the export folder in Settings to `~/media/glitch`. Mounting the
photography dataset read-only is a second guard on top of glitchRx never
writing a photo; the cost is that "Save next to original" cannot write
beside those photos, so save into the glitch folder (Save As, or the
export folder).

On the host, plain LXC (`/var/lib/lxc/NAME/config`):

    lxc.mount.entry = /tank/photography home/phil/media/photography none bind,ro,create=dir 0 0
    lxc.mount.entry = /tank/glitch home/phil/media/glitch none bind,create=dir 0 0

Proxmox:

    pct set ID -mp0 /tank/photography,mp=/home/phil/media/photography,ro=1
    pct set ID -mp1 /tank/glitch,mp=/home/phil/media/glitch

(`/tank/...` stands for your dataset's mountpoint.)

**User ids in an unprivileged container.** The container's uid 1000 is
uid 101000 on the host, so files your host user (uid 1000) owns look like
`nobody` inside, and the container cannot write to the glitch dataset. Two
ways out:

- Simple: on the host, `chown -R 101000:101000 /tank/glitch`. The host user
  then needs group or ACL access to read the results.
- Cleaner: map uid and gid 1000 straight through. In the container's config:

      lxc.idmap = u 0 100000 1000
      lxc.idmap = g 0 100000 1000
      lxc.idmap = u 1000 1000 1
      lxc.idmap = g 1000 1000 1
      lxc.idmap = u 1001 101001 64535
      lxc.idmap = g 1001 101001 64535

  and add `root:1000:1` to both `/etc/subuid` and `/etc/subgid` on the
  host. The container's user `phil` must have uid 1000.

  **Then re-own the home folder,** or you are locked out of it: what the
  container made before (the home folder, the clone) belongs to host uid
  101000, which nothing inside maps to any more, so it shows as `nobody`
  and login says "Could not chdir to home directory". On the host, with
  the container stopped:

      pct stop 120
      zfs get -H -o value mountpoint rpool/data/subvol-120-disk-0
      chown -R 1000:1000 /rpool/data/subvol-120-disk-0/home/phil
      pct start 120

  (Use the mountpoint `zfs get` prints; `120` is the container's id.)

### 8.4 Build and run as a service

    cd ~/glitchrx
    just build-all

A token keeps anyone else on the network out. Keep it in an env file
readable only by you; the server reads `GLITCHRX_TOKEN` from its
environment. Not on the command line (`--token=...`): every user on the
machine can read a process's arguments with `ps`.

    mkdir -p ~/.config/glitchrx
    printf 'GLITCHRX_TOKEN=%s\n' "$(openssl rand -hex 16)" > ~/.config/glitchrx/env
    chmod 600 ~/.config/glitchrx/env

`/etc/systemd/system/glitchrx.service`:

    [Unit]
    Description=glitchRx
    After=network-online.target
    Wants=network-online.target

    [Service]
    User=phil
    EnvironmentFile=/home/phil/.config/glitchrx/env
    ExecStart=/home/phil/glitchrx/target/release/glitchrx serve --host 0.0.0.0 --port 2323 --root /home/phil/media
    Restart=on-failure
    NoNewPrivileges=yes
    PrivateTmp=yes
    PrivateDevices=yes
    ProtectSystem=full
    MemoryMax=3G

    [Install]
    WantedBy=multi-user.target

This is the unit for a personal container. Section 6's is stricter
(`DynamicUser`, `ProtectHome`) because a public container must not see
personal files; here the service runs as you and needs your home folder.
`MemoryMax` makes systemd stop and restart the service, rather than the
container running out of memory. If you cloned somewhere other than
`~/glitchrx`, change the path in `ExecStart` (and in 8.5).

Then `sudo systemctl daemon-reload && sudo systemctl enable --now glitchrx`.
`journalctl -u glitchrx` shows the URLs it printed, with the token masked as
`?token=...` so it never lands in the journal; the token is the one in the
env file (`cat ~/.config/glitchrx/env`). Open
`http://CONTAINER-IP:2323/?token=YOUR-TOKEN` once on each device (and once
in the home-screen app); a cookie remembers it.

To change the token, write a new env file (the `printf` line above) and
`sudo systemctl restart glitchrx`; then open the new URL once on each
device. `--token-file FILE` (the token alone on the first line) works too,
if you'd rather not use an env file.

Reach it on the LAN or over WireGuard only: no port forwarding, no tunnel.

### 8.5 Updating

`git pull` alone does not update the running program: the GUI is built into
the binary. After a pull, build and restart:

    cd ~/glitchrx && git pull --ff-only && just build-all && sudo systemctl restart glitchrx

Setlists and projects from older versions always open in newer ones.

**Coming to 0.7.0 (raw photos):** the build fetches photoRx's `rx-raw`
from GitHub (`github.com/philcifone/photorx`, at a fixed tag) and
compiles rawler and about 100 more crates, so the first build after the
pull takes several minutes longer. Opening a raw needs up to about 1 GB of
memory for a moment, one raw at a time, which fits in `MemoryMax=3G`.

**Coming from 0.3.0 or earlier:** the unit used to pass
`--token=${GLITCHRX_TOKEN}`. That still works, but drop it once the new
build is running (`sudo systemctl edit --full glitchrx`, then
`sudo systemctl daemon-reload && sudo systemctl restart glitchrx`), and
change the token once, since the old one was printed in the journal. If a
build fails, the old binary keeps running until the restart, so nothing is
lost; fix the build (usually a newer Rust: `sudo pacman -Syu`) and run the
line again.

### 8.6 Backups

- The glitch dataset: ZFS snapshots on the host, as for any dataset.
- Saved setlists and settings live in the container, in
  `~/.config/glitchrx` (`setlists/` and `config.toml`; `setlists/` was
  `presets/` before 0.4.0 and is renamed on first start). Include the
  container's root in snapshots or backups, or move setlists onto the
  glitch dataset with `--setlists /home/phil/media/glitch/setlists`.
- The setlists' pictures (0.10.0) live in `~/.local/share/glitchrx/pictures`
  (`$XDG_DATA_HOME` moves it), one file per picture, named by its
  fingerprint. Back it up with the setlists: a setlist without its
  pictures opens with those jams marked "Picture missing".

Checklist:

- [ ] Empty repository on GitHub; `main` and the `archive/jpeg-bytes` tag pushed
- [ ] Clone in the container (deploy key if private)
- [ ] Packages, `just build-all`
- [ ] Datasets mounted inside `/home/phil/media`, photography read-only
- [ ] Glitch dataset writable from the container (chown or idmap; with idmap, home re-owned)
- [ ] Token file, service enabled, URL opened once per device
- [ ] Export folder set to `~/media/glitch` in Settings
- [ ] Snapshots for the glitch dataset and the container

## 9. The docs site: its own container

The site (`site/`) is plain static files: no program runs to serve it but
nginx. It gets a container of its own, separate from the glitchRx one in
section 8. That container holds the photo library, a writable glitch
folder and the app's token, and must never sit behind a tunnel; this one
holds nothing but the built site, so a break-in there reaches nothing
personal. Private things in one container, public things in the other; any
future public site can join this one.

The site is always built on the dev machine, where the gallery's `.glrx`
projects are (they are not in git), and only `site/dist` is copied over.

### 9.1 The container

- **Arch LXC, unprivileged:** 1 core, 256 MB of RAM, 4 GB of disk. No
  mounts from the host: it needs none.
- Packages, and a user that owns the site and nothing else:

  ```sh
  pacman -Syu nginx cloudflared rsync openssh
  useradd -m deploy
  install -d -o deploy -g deploy /srv/glitchrx-site
  install -d -m 700 -o deploy -g deploy /home/deploy/.ssh
  # Paste the dev machine's public key, for rsync:
  vim /home/deploy/.ssh/authorized_keys
  chown deploy:deploy /home/deploy/.ssh/authorized_keys
  systemctl enable --now sshd
  ```

- In `/etc/ssh/sshd_config`: `PasswordAuthentication no` and
  `PermitRootLogin no`, then `systemctl restart sshd`.

### 9.2 nginx

Replace the `server { ... }` block inside `http { }` in
`/etc/nginx/nginx.conf` with:

```nginx
server {
    # Only the tunnel (on this container) talks to nginx.
    listen 127.0.0.1:8080;
    server_name _;
    root /srv/glitchrx-site;
    # /docs/install redirects to /docs/install/; keep that redirect relative,
    # or nginx would point browsers at its own port 8080 behind the tunnel.
    absolute_redirect off;

    # Astro writes /docs/install/index.html; a missing page gets the site's 404.
    location / {
        try_files $uri $uri/ =404;
    }
    error_page 404 /404.html;

    # Pictures, fonts, CSS and JS have their content's hash in the name:
    # a new build gives new names, so browsers may keep them for good.
    location /_astro/ {
        expires max;
        add_header Cache-Control "public, max-age=31536000, immutable";
    }

    gzip on;
    gzip_types text/css application/javascript image/svg+xml;

    add_header X-Content-Type-Options nosniff always;
    add_header Referrer-Policy strict-origin-when-cross-origin always;
    server_tokens off;
}
```

```sh
nginx -t && systemctl enable --now nginx
```

**If cloudflared runs on the host** (or another machine) rather than in this
container, the tunnel cannot reach the container's `127.0.0.1`: use
`listen 8080;` instead, and point the tunnel at the container's address
(`http://CONTAINER-IP:8080`) in 9.3. The LAN can then reach the site too,
which is harmless: it is the same public site.

### 9.3 Cloudflare Tunnel

In the Cloudflare dashboard: Zero Trust, Networks, Tunnels, **Create a
tunnel** (Cloudflared). Name it, copy the install command it shows and
run it in the container:

```sh
cloudflared service install TOKEN-FROM-THE-DASHBOARD
```

Then, in the tunnel's **Public hostname** tab, add the site's hostname
(for example `glitchrx.example.com`) with service `http://localhost:8080`.
Cloudflare provides HTTPS; the container opens no port to the internet.

On a VPS instead, the same nginx block works behind the same tunnel; or
drop the tunnel and serve it directly with Caddy, which handles HTTPS by
itself.

### 9.4 Publishing

On the dev machine, an entry in `~/.ssh/config`:

```
Host glitchrx-site
    HostName CONTAINER-IP
    User deploy
```

Connect once by hand (`ssh glitchrx-site`) to check and accept its host
key. Then, once, in `~/.bashrc`:

```sh
export SITE_DEST=glitchrx-site:/srv/glitchrx-site/
```

Then, for every update:

```sh
just site-deploy      # builds the site, then rsyncs site/dist across
```

Without `just` (`pacman -S just` installs it), the same by hand:

```sh
cd site && npm run build && rsync -a --delete dist/ "$SITE_DEST"
```

`--delete` removes files the new build no longer has, so the container
always matches the build exactly. Nothing needs restarting.

Checklist:

- [ ] Container created, packages installed, `deploy` user with the dev machine's key
- [ ] Password and root logins off in sshd
- [ ] nginx on 127.0.0.1:8080 (or `listen 8080;` with cloudflared on the host), `nginx -t` clean
- [ ] Tunnel installed, public hostname pointing at `http://localhost:8080`
- [ ] `SITE_DEST` set; `just site-deploy` run once; the site opens at its hostname
- [ ] Container in the host's snapshots (cheap: it can be rebuilt from the repo)

## 10. A beta tester's container, step by step

Written 2026-12-02 for the first tester, while setting it up; what turned
out missing or wrong gets fixed here. This is section 2's close circle for
one person, built like section 8: their own unprivileged container, their
own ZFS dataset under a quota, nothing of yours mounted, reached only
through Cloudflare Tunnel with Access in front. No code changes are
needed for it (0.4.2 or later).

Known gaps, acceptable for one trusted person: no cap on a picture's pixel
count (a crafted file can use up memory; `MemoryMax` restarts the
service), the session cookie lacks the Secure flag (turn on Always Use
HTTPS in Cloudflare), and uploads stop at the tunnel's 100 MB.

In the order it was first done. The names are examples: the dataset
`tank/beta-glitchrx`, the container `beta-glitchrx` with id `ID`, and the
user `glitch`, who runs the service inside it.

### 10.1 The dataset and the container (host)

1. **The dataset, capped.** `refquota` rather than `quota`: `quota` also
   counts the host's snapshots of the dataset, so backups would eat into
   the tester's space.

       sudo zfs create -o refquota=50G tank/beta-glitchrx
       zfs get -H -o value mountpoint tank/beta-glitchrx

2. **The Arch template and a free id:**

       pveam update
       pveam available --section system | grep archlinux
       pveam download local archlinux-base_20260420-1_amd64.tar.zst
       pvesh get /cluster/nextid

   (The template's date changes; use the one `pveam available` lists.)

3. **The container,** as root:

       pct create ID local:vztmpl/archlinux-base_20260420-1_amd64.tar.zst \
         --hostname beta-glitchrx \
         --ostype archlinux \
         --unprivileged 1 \
         --features nesting=1 \
         --cores 3 \
         --memory 4096 \
         --swap 512 \
         --rootfs local-zfs:20 \
         --net0 name=eth0,bridge=vmbr0,ip=dhcp,firewall=1 \
         --mp0 /tank/beta-glitchrx,mp=/home/glitch/media/glitch \
         --onboot 1 \
         --password

   - **`--cores 3`** matters since 0.4.2: a render uses every core it can
     see, and without this the container sees all of the host's. Three
     fits a color picture's three channels; two is gentler on a small
     host. (`--cpulimit` caps time but still shows every core; use
     `--cores`.)
   - **`nesting=1`** lets systemd run properly in an unprivileged Arch
     container.
   - **`local-zfs`** is the usual storage for container disks on a ZFS
     install; `pvesm status` lists yours. The mount path is the one
     `zfs get` printed.
   - **`firewall=1`** only turns the firewall on for this network card;
     the rules come in 10.4.
   - **`--password`** asks for root's password rather than taking it on
     the command line.

   `pct create` writes all of this into `/etc/pve/lxc/ID.conf`; nothing
   needs adding by hand (`pct config ID` shows it).

4. **Let the container write the dataset.** The container's uid 1000 is
   uid 101000 on the host:

       sudo chown -R 101000:101000 /tank/beta-glitchrx

5. **Start it and go in.** `pct create` does not start the container:

       pct start ID
       pct enter ID

### 10.2 Inside: the user, the address, the packages

Everything here as root, in the container.

6. **The user.** Proxmox has already made `/home/glitch`, for the mount
   inside it, so `useradd` warns:

       useradd -m -u 1000 glitch
       # useradd: warning: the home directory /home/glitch already exists.
       # useradd: Not copying any file from skel directory into it.

   The user is fine; the folder is root's and empty. Copy the defaults
   and hand it over. Not `chown -R`: that would walk the whole dataset.

       cp -a /etc/skel/. /home/glitch/
       chown glitch:glitch /home/glitch /home/glitch/media /home/glitch/.bash*
       ls -ln /home/glitch /home/glitch/media    # all 1000; 65534 means step 4 missed

7. **Its address.** `ip a` shows the address DHCP gave it (on `eth0`).
   The tunnel will point at it, so make it fixed: a reservation in the
   router's DHCP, or a static address on the host
   (`pct set ID -net0 name=eth0,bridge=vmbr0,ip=192.168.1.X/24,gw=GATEWAY,firewall=1`).

8. **pacman's sandbox off.** pacman downloads and checks packages inside
   a sandbox, which an unprivileged container's kernel does not allow, so
   it fails before installing anything. In `/etc/pacman.conf`, under
   `[options]`, uncomment both lines:

       DisableSandboxFilesystem
       DisableSandboxSyscalls

9. **Keys first, then everything.** The template's keyring is older than
   the packages, so `pacman -Syu` on its own fails on signatures. Set up
   the keys, update the keyring alone, then update the rest (with a few
   tools for looking after the container):

       pacman-key --init
       pacman-key --populate archlinux
       pacman -Sy archlinux-keyring
       pacman -Syu vim htop curl wget sudo rsync

10. **What glitchRx needs** to build and run:

        pacman -S --needed base-devel git rust nodejs npm libjpeg-turbo just openssl

    `base-devel` brings the C compiler and `pkgconf` (WebP is compiled
    from source; libjpeg-turbo is found through `pkgconf`). Not needed:
    `cmake` and `nasm` (only for building libjpeg-turbo from source),
    `rustup`, or `dav1d` (glitchRx writes AVIF with an encoder built into
    it). `cloudflared` too, if the tunnel runs in here rather than on the
    host.

### 10.3 glitchRx

11. **Code and build,** as `glitch`. The tester runs releases, not
    `main`, so check out the latest tag:

        su - glitch
        git clone https://github.com/philcifone/glitchrx.git
        cd glitchrx && git checkout v0.4.2
        just build-all

12. **The token,** as in section 8.4:

        mkdir -p ~/.config/glitchrx
        printf 'GLITCHRX_TOKEN=%s\n' "$(openssl rand -hex 16)" > ~/.config/glitchrx/env
        chmod 600 ~/.config/glitchrx/env

    `GLITCHRX_TIMINGS=1` in the same file logs each render's jams and
    times (effect names, sizes and milliseconds; no file names), useful
    for seeing how a small container copes. Tell the tester if it is on.

13. **The service,** `/etc/systemd/system/glitchrx.service` (as root):

        [Unit]
        Description=glitchRx
        After=network-online.target
        Wants=network-online.target

        [Service]
        User=glitch
        EnvironmentFile=/home/glitch/.config/glitchrx/env
        ExecStart=/home/glitch/glitchrx/target/release/glitchrx serve --host 0.0.0.0 --port 2323 --root /home/glitch/media
        Restart=on-failure
        NoNewPrivileges=yes
        PrivateTmp=yes
        PrivateDevices=yes
        ProtectSystem=full
        MemoryMax=3G

        [Install]
        WantedBy=multi-user.target

    `--host 0.0.0.0` when `cloudflared` runs on the host (the firewall
    lets only the host in); `--host 127.0.0.1` when it runs in this
    container. No `--token` on the command line: it would show in `ps`.

        systemctl daemon-reload && systemctl enable --now glitchrx
        journalctl -u glitchrx -n 20

### 10.4 Firewall: no way into the LAN (host)

14. `/etc/pve/firewall/ID.fw`, with your own addresses (`DNS_IP` is
    whatever the container uses for DNS, often the router; the first rule
    only if `cloudflared` runs on the host):

        [OPTIONS]
        enable: 1
        dhcp: 1
        policy_in: DROP
        policy_out: ACCEPT

        [RULES]
        IN ACCEPT -source HOST_IP -p tcp -dport 2323
        OUT ACCEPT -dest DNS_IP -p udp -dport 53
        OUT ACCEPT -dest DNS_IP -p tcp -dport 53
        OUT DROP -dest 10.0.0.0/8
        OUT DROP -dest 172.16.0.0/12
        OUT DROP -dest 192.168.0.0/16

    The first matching rule wins, so DNS gets through before the LAN is
    dropped; everything else (the internet) is allowed out. A container's
    rules only apply once the firewall is on for the datacenter as well
    (Datacenter, Firewall, Options). Proxmox keeps its web interface and
    SSH open from the local network when you do, but keep a second
    session open the first time.

### 10.5 Cloudflare

1. **Tunnel:** a public hostname for the tester pointing at
   `http://CONTAINER_IP:2323` (cloudflared on the host, as for the site in
   section 9.3) or `http://127.0.0.1:2323` (cloudflared in the container,
   section 4).
2. **Access:** an application on that hostname with a policy allowing
   only the tester's email, signing in with a one-time code (section 2).
3. **Always Use HTTPS** on (SSL/TLS, Edge Certificates).

### 10.6 Check before handing it over

From a phone on mobile data, not your Wi-Fi:

- The Access code arrives; then the link with the token opens the app.
- Open a photo, export it, save it. In Settings, set the export folder
  to `~/media/glitch`.

From the host and the container:

- `zfs get refquota,used tank/beta-glitchrx` shows the save.
- Inside the container, `curl -m 5 http://ROUTER_IP` fails, and
  `curl -sI https://github.com` works.

### 10.7 What to tell the tester

- The link with the token, sent privately. It works on each device once,
  then a cookie remembers it.
- Where to report problems: beta@glitchrx.app.
- Uploads stop at 100 MB (the tunnel's limit); camera JPEGs are fine.
- Photos they open but do not save live only in memory; what they save
  goes to their own folder, which the server's admin can see.

### 10.8 Updating

On each release, as `glitch`:

    cd ~/glitchrx && git fetch --tags && git checkout vX.Y.Z && just build-all

then, as root, `systemctl restart glitchrx`, and ask the tester to reload
the page. If a release misbehaves, check out the previous tag the same
way.

Checklist:

- [ ] Dataset with `refquota`; container created with `--cores`
- [ ] Dataset handed to the container (host `chown`); container started
- [ ] `glitch` user, home folder owned by it; fixed address
- [ ] Keyring first, then the packages
- [ ] Clone at the latest tag, `just build-all`
- [ ] Token file; service enabled; no `--token` in the unit
- [ ] Firewall: LAN dropped, DNS allowed, datacenter firewall on
- [ ] Tunnel hostname, Access policy with the tester's email, Always Use HTTPS
- [ ] Tried from a phone off the network; LAN unreachable from the container
- [ ] Tester told the link, where to report, the limits
