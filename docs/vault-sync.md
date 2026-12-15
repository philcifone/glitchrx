# Syncing the docs with the Obsidian vault

The project docs (STATUS, README, CLAUDE, SPEC, VOCAB, CHANGELOG and
`docs/`) are kept in two places at once: the repository, where agents
read and write them, and the Obsidian vault, where they are read and
edited on any device. Unison copies each edit to the other side within a
minute. The same setup serves glitchRx, photoRx and any project added
later, all from one timer.

None of this lives in the repository: it is a few files in the home
folder. This page is the record of how they fit together.

## How it works

| Piece | Where | Does |
|---|---|---|
| The timer | `~/.config/systemd/user/docs-sync.timer` | starts the service a minute after boot, then every minute |
| The service | `~/.config/systemd/user/docs-sync.service` | runs the script once (`Type=oneshot`) |
| The script | `~/.local/bin/docs-sync` | runs every project's profile, each on its own, and reports problems |
| Shared settings | `~/.unison/docs-common.prf` | how every project syncs: no prompts, conflicts skipped, backups kept |
| One profile per project | `~/.unison/docs-NAME.prf` | the project's two folders and which files to sync |
| Backups | `~/.local/share/unison-backups/NAME/` | the last 10 versions of every file Unison replaced or deleted |
| Problems | `~/.local/state/docs-sync/problems` | the current conflicts, gone once they clear |

Each run, Unison compares both folders with what they looked like at the
last run (its own records in `~/.unison/`, the `ar*` and `fp*` files):

- **Changed on one side:** copied to the other. The old version goes to
  the backups first.
- **Changed on both sides** (a *conflict*): skipped. Both versions stay
  as they are, untouched; nothing is merged and no side is picked. Every
  other file still syncs.
- **A folder that looks wholesale deleted** (a vault folder that vanished,
  a repository that moved): Unison refuses to run that project at all
  (`confirmbigdel`), rather than delete everything on the other side.

The script runs each project's profile separately, so a conflict in one
project never stops another from syncing. Adding a project is adding a
profile; the script finds every `docs-*.prf` but `docs-common.prf`.

## When something needs you

A conflict, or a project Unison stopped, shows three ways:

- **A desktop notification,** "Docs sync: a file needs you", naming the
  project and the file. It comes once, not every minute, and again only
  if the set of problems changes.
- `systemctl --user status docs-sync` reads **failed**, and the journal
  says which profile said what:
  `journalctl --user -u docs-sync -n 20`.
- `cat ~/.local/state/docs-sync/problems` lists them.

Agents check the second at the start of doc work (`CLAUDE.md`, "The
vault sync").

**Fixing a conflict.** Both copies are whole files; the job is to make
them one.

```bash
# The two copies, side by side (here glitchRx's STATUS.md).
R=~/coding/glitcharaxia
V=$(grep '^root = .*claude-docs' ~/.unison/docs-glitchrx.prf | cut -d' ' -f3)
diff $V/STATUS.md $R/STATUS.md

# Merge them into the repository's copy (vim -d shows both).
vim -d $V/STATUS.md $R/STATUS.md

# Make the vault's copy the same: identical files are no conflict.
cp $R/STATUS.md $V/STATUS.md

# Sync that project now, rather than waiting a minute.
docs-sync glitchrx
```

An agent can do the same: ask it to merge the vault's and the repo's
copies of the file, keeping both sides' changes.

## Everyday commands

```bash
docs-sync                               # every project, now
docs-sync glitchrx                      # one project
systemctl --user status docs-sync       # the last run: ok or failed
journalctl --user -u docs-sync -n 20    # what it said
systemctl --user stop docs-sync.timer   # pause syncing (start to resume)
ls ~/.local/share/unison-backups/glitchrx/   # replaced versions
```

## Adding a project

### With an agent

Paste this into an agent session in the new project, with its name and
the vault folder filled in:

```
Set up the vault sync for this project, as glitchRx's docs/vault-sync.md
describes (~/coding/glitcharaxia/docs/vault-sync.md: read it first).
The vault folder is <vault>/tech-docs/projects/<project>/claude-docs.
1. Write ~/.unison/docs-<name>.prf like the existing profiles: include
   docs-common, the repository and the vault folder as the two roots, its
   own backupdir, and a path line for each doc this project has (STATUS,
   README, CLAUDE, SPEC, VOCAB, CHANGELOG, docs/: only those that exist).
2. Create the vault folder if missing. If both sides already hold some of
   the same files and they differ, stop and show me before the first run.
3. Run `docs-sync <name>`, and check both sides match.
4. Add "The vault sync" section to this project's CLAUDE.md, as
   glitchRx's has, and a docs/vault-sync.md of its own.
Nothing else changes: the script and the timer find the new profile.
```

### By hand

1. **The vault folder.** Make it in Obsidian, or
   `mkdir -p <vault>/tech-docs/projects/<project>/claude-docs`.
2. **The profile.** Copy an existing one and change the four marked lines:

   ```bash
   cp ~/.unison/docs-glitchrx.prf ~/.unison/docs-NAME.prf
   vim ~/.unison/docs-NAME.prf
   ```

   ```
   # NAME's docs <-> the vault (see docs-common.prf).
   include docs-common
   # 1. The repository, then 2. the vault folder (absolute paths).
   root = /home/you/coding/PROJECT
   root = /home/you/<vault>/tech-docs/projects/PROJECT/claude-docs
   # 3. Its backups.
   backupdir = /home/you/.local/share/unison-backups/NAME
   # 4. One line per doc that exists in the project.
   path = STATUS.md
   path = README.md
   path = CLAUDE.md
   path = SPEC.md
   path = CHANGELOG.md
   path = docs
   ```

   Unison allows no comment after a value, only on a line of its own. A
   `path` that exists on neither side is harmless.
3. **The first run,** by hand, to see what it does: `docs-sync NAME`.
   With an empty vault folder it copies everything there. If both sides
   already have files that differ, they are conflicts: merge them as
   above.
4. **Done.** The timer runs the new profile from the next minute on.

**Removing a project:** delete its `~/.unison/docs-NAME.prf`. Nothing is
deleted on either side.

## Setting it up on a new machine

Install `unison` and `libnotify` (for `notify-send`), then:

1. `~/.unison/docs-common.prf`:

   ```
   # Shared settings for the repo <-> Obsidian vault doc syncs.
   # Never ask; skip conflicts instead (no "prefer" line on purpose).
   batch = true
   # Refuse to run if one side looks wholesale deleted: no mass deletes.
   confirmbigdel = true
   # Every file Unison overwrites or deletes is kept first, the last 10.
   backup = Name *
   backuplocation = central
   maxbackups = 10
   # Content and times only: permissions differ between a repo and a vault.
   perms = 0
   fastcheck = true
   # Docs only: no code, caches or generated pages.
   ignore = Name {*.py,*.pyc,__pycache__,*.html,.DS_Store,.obsidian,.trash}
   ```

2. A profile per project, as in [By hand](#by-hand).
3. The script, `~/.local/bin/docs-sync` (made executable): from a backup
   of the old machine, or ask an agent to write it from this page. It runs
   each `docs-*.prf` but `docs-common` with `unison NAME -silent`, prints
   Unison's output prefixed with the profile's name, collects the
   projects whose exit code is not 0 (a conflict line reads
   `changed  <-?-> changed    FILE`), writes them to
   `~/.local/state/docs-sync/problems`, sends a notification when that
   list changes, and exits 1 while it is not empty.
4. The unit, `~/.config/systemd/user/docs-sync.service`:

   ```ini
   [Unit]
   Description=Sync the project docs with the Obsidian vault (Unison, two-way)

   [Service]
   Type=oneshot
   ExecStart=%h/.local/bin/docs-sync
   ```

5. The timer, `~/.config/systemd/user/docs-sync.timer`:

   ```ini
   [Unit]
   Description=Sync the project docs with the Obsidian vault every minute

   [Timer]
   OnBootSec=1min
   OnUnitActiveSec=1min
   AccuracySec=10s

   [Install]
   WantedBy=timers.target
   ```

6. `systemctl --user daemon-reload && systemctl --user enable --now docs-sync.timer`
