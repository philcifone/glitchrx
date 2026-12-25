<script lang="ts">
  // Settings (SPEC 4c): how the app looks, what Open browses and where
  // Save As starts (both folders on the server, shared by every device
  // using it), and what opening another photo does with the steps (this
  // device only). These change on Save; X and Escape leave them as they
  // were. What is not a setting acts at once: the theme, the magnifier, the
  // server's switches, the token, and the folders other devices may browse.
  import Folder from '@lucide/svelte/icons/folder';
  import XMark from 'rx-ui/XMark.svelte';
  import * as api from '../lib/api';
  import { shownFolder } from '../lib/folders';
  import { app, type NewPhotoChoice } from '../lib/app.svelte';
  import { setTheme, themeChoice, type ThemeChoice } from '../lib/theme';
  import { keepRunning, setKeepRunning, type KeepRunning } from '../lib/desktop';
  import FolderPicker from './FolderPicker.svelte';

  let dialog: HTMLDialogElement;
  let picker: FolderPicker;
  let theme = $state<ThemeChoice>('system');

  export function show(): void {
    theme = themeChoice();
    void app.loadSettings();
    confirmNewToken = false;
    serverError = '';
    draft = {};
    error = '';
    keepRunning()
      .then((k) => (keep = k))
      .catch(() => (keep = null));
    dialog.showModal();
  }

  const THEMES: { id: ThemeChoice; label: string }[] = [
    { id: 'light', label: 'Light' },
    { id: 'dark', label: 'Dark' },
    { id: 'system', label: 'System' },
  ];

  const NEW_PHOTO: { id: NewPhotoChoice; label: string }[] = [
    { id: 'ask', label: 'Ask' },
    { id: 'keep', label: 'Keep jams' },
    { id: 'fresh', label: 'Start fresh' },
  ];

  function chooseTheme(t: ThemeChoice) {
    theme = t;
    setTheme(t);
  }

  /** Changes not saved yet: Save sends them, X leaves them behind. */
  let draft = $state<{ library?: string; export?: string; downloads?: string | null; newPhoto?: NewPhotoChoice }>({});
  let saving = $state(false);
  let error = $state('');
  /** What opening another photo does, as the window shows it. */
  const newPhoto = $derived(draft.newPhoto ?? app.newPhoto);

  async function change(which: 'library' | 'export') {
    const current = draft[which] ?? app.folderSettings?.[which] ?? null;
    const picked = await picker.pick(which === 'library' ? 'Library folder' : 'Export folder', current);
    if (picked !== null) draft[which] = picked;
  }

  async function save() {
    saving = true;
    error = '';
    try {
      await app.saveSettings($state.snapshot(draft));
      dialog.close();
    } catch (e) {
      error = `Not saved: ${e instanceof Error ? e.message : e}`;
    } finally {
      saving = false;
    }
  }

  const shown = (p: string | null | undefined) => shownFolder(p);

  // The folders beyond home other devices may browse (D-101, from
  // photoRx's D-76): the desktop app's window only, where the system's
  // dialog picks them.
  async function addPlace() {
    const list = app.folderSettings?.browse;
    if (!list) return;
    const f = await api.desktopFolder('A folder other devices may browse', null, app.config?.home ?? null).catch(() => null);
    if (f === null || list.includes(f)) return;
    await app.setPlaces([...list, f]);
  }

  // The desktop app's Downloads folder (D-102, photoRx's D-74).
  async function chooseDownloads() {
    const d = app.folderSettings?.downloads;
    if (!d) return;
    const f = await api.desktopFolder('Downloads folder', draft.downloads ?? d.dir, app.config?.home ?? null).catch(() => null);
    if (f !== null) draft.downloads = f;
  }

  async function removePlace(f: string) {
    const list = app.folderSettings?.browse;
    if (list) await app.setPlaces(list.filter((x) => x !== f));
  }
  const fs = $derived(app.folderSettings);

  // The desktop app's server switches (D-106, photoRx's D-83): Keep running
  // (the systemd service) and Open to other devices, with the address, its
  // QR code and the token below them. Each starts the server again, so
  // the window reloads after and opens its photo again.
  let keep = $state<KeepRunning | null>(null);
  /** What the server is doing while a switch takes effect, if anything. */
  let serverBusy = $state<string | null>(null);
  let serverError = $state('');
  /** The address whose QR code shows (the LAN's, unless another is tapped). */
  let qrAddress = $state<string | null>(null);
  let qrUrl = $state<string | null>(null);
  let tokenCopied = $state(false);
  let confirmNewToken = $state(false);

  // The QR code for the address shown, fetched as the window (it needs the
  // window's key); the old image's object URL let go.
  $effect(() => {
    const serving = fs?.serving;
    const address =
      serving?.open && serving.addresses.length
        ? serving.addresses.includes(qrAddress ?? '')
          ? qrAddress!
          : serving.addresses[0]
        : null;
    let url: string | null = null;
    let gone = false;
    if (address) {
      api
        .addressQr(address)
        .then((u) => {
          if (gone) URL.revokeObjectURL(u);
          else qrUrl = url = u;
        })
        .catch(() => (qrUrl = null));
    } else {
      qrUrl = null;
    }
    return () => {
      gone = true;
      if (url) URL.revokeObjectURL(url);
    };
  });

  async function changeKeepRunning(on: boolean) {
    serverError = '';
    serverBusy = on ? 'Handing glitchRx over to the service...' : 'Bringing glitchRx back into the app...';
    try {
      await setKeepRunning(on);
      location.reload();
      return;
    } catch (e) {
      serverError = String(e);
      keep = await keepRunning().catch(() => keep);
    }
    serverBusy = null;
  }

  async function changeOpen(open: boolean) {
    serverError = '';
    try {
      const r = await api.setOtherDevices(open);
      if (r.restarting) {
        serverBusy = open ? 'Opening to other devices...' : 'Closing to other devices...';
        if (await api.waitForServer()) {
          location.reload();
          return;
        }
        serverError = 'glitchRx did not come back. The change applies at the next start.';
      }
      await app.loadSettings();
    } catch (e) {
      serverError = String(e);
    }
    serverBusy = null;
  }

  async function copyToken() {
    const token = fs?.serving?.token;
    if (!token) return;
    try {
      await navigator.clipboard.writeText(token);
      tokenCopied = true;
      setTimeout(() => (tokenCopied = false), 1500);
    } catch (e) {
      serverError = String(e);
    }
  }

  /** A new token: the server starts again with it, and this window signs
   *  itself back in with it (`?token=` sets the cookie). */
  async function makeNewToken() {
    confirmNewToken = false;
    serverError = '';
    try {
      const { token } = await api.newToken();
      serverBusy = 'Starting again with the new token...';
      if (await api.waitForServer()) {
        location.replace(`/?token=${encodeURIComponent(token)}`);
        return;
      }
      serverError = 'glitchRx did not come back.';
    } catch (e) {
      serverError = String(e);
    }
    serverBusy = null;
  }
</script>

<dialog bind:this={dialog} aria-labelledby="settings-title">
  <div class="window-head lip">
    <button class="icon-btn flat" onclick={() => dialog.close()} title="Cancel" aria-label="Cancel"><XMark /></button>
    <h2 id="settings-title">Settings</h2>
    <button class="button primary" class:busy={saving} onclick={save} disabled={saving}>Save{#if saving}<i class="run"></i>{/if}</button>
  </div>

  <!-- Under the head, in sight wherever the page is scrolled to. -->
  {#if error}<p class="alert small" role="alert">{error}</p>{/if}

  <div class="body scroll-well">
    <h3 class="section-label">Appearance</h3>
    <div class="segmented" role="radiogroup" aria-label="Appearance">
      {#each THEMES as t (t.id)}
        <button role="radio" aria-checked={theme === t.id} class:on={theme === t.id} onclick={() => chooseTheme(t.id)}>{t.label}</button>
      {/each}
    </div>

    {#if app.config?.settings}
      <h3 class="section-label">Folders on the server</h3>
      <section class="group">
        <div class="row">
          <span class="text">
            <span>Library</span>
            <span class="dim small">What Open browses</span>
          </span>
          {#if fs?.fixed_root}
            <span class="dim small fixed" title="Started with --root, which decides what Open browses">{fs.fixed_root} (--root)</span>
          {:else}
            <button class="plain pick" onclick={() => change('library')}>
              <Folder size={16} strokeWidth={1.75} /> <span>{shown(draft.library ?? fs?.library)}</span>
            </button>
          {/if}
        </div>
        <div class="row">
          <span class="text">
            <span>Export</span>
            <span class="dim small">Where Save As starts</span>
          </span>
          <button class="plain pick" onclick={() => change('export')}>
            <Folder size={16} strokeWidth={1.75} /> <span>{shown(draft.export ?? fs?.export)}</span>
          </button>
        </div>
      </section>
      <p class="dim small note">
        {#if app.desktop}Any folder on this computer{:else}Folders the server may open{/if}, kept in ~/.config/glitchrx/config.toml for
        every device.
      </p>

      {#if app.desktop && fs?.downloads}
        {@const d = fs.downloads}
        <h3 class="section-label">Downloads</h3>
        <section class="group">
          <div class="row">
            <span class="text grow">
              <span>Downloads folder</span>
              <code class="dim small path">{draft.downloads === null ? 'The default folder' : shown(draft.downloads ?? d.dir)}</code>
            </span>
            <button class="plain pick" onclick={chooseDownloads}>Change</button>
          </div>
          {#if draft.downloads !== undefined ? draft.downloads !== null : !d.default}
            <div class="row">
              <span class="dim small">The default is your Downloads folder.</span>
              <button class="plain pick" onclick={() => (draft.downloads = null)}>Use default</button>
            </div>
          {/if}
        </section>
        <p class="dim small note">
          Where the desktop app saves setlists and other downloads. A file with the same name already there is kept;
          the new one gets -1.
        </p>
      {/if}

      {#if app.desktop && fs?.browse}
        <h3 class="section-label">Other devices</h3>
        {#if fs.serving}
          {@const serving = fs.serving}
          <section class="group">
            {#if keep?.available}
              <label class="row">
                <span class="text">
                  <span>Keep running</span>
                  <span class="dim small">Serves with the window closed, and from login</span>
                </span>
                <input
                  type="checkbox"
                  class="switch"
                  checked={keep.on}
                  disabled={serverBusy !== null}
                  onchange={(e) => changeKeepRunning(e.currentTarget.checked)}
                />
              </label>
            {/if}
            <label class="row">
              <span class="text">
                <span>Open to other devices</span>
                <span class="dim small">Phones and browsers on this network</span>
              </span>
              <input
                type="checkbox"
                class="switch"
                checked={serving.open}
                disabled={serverBusy !== null}
                onchange={(e) => changeOpen(e.currentTarget.checked)}
              />
            </label>
            {#if serving.open}
              {#each serving.addresses as address, i (address)}
                {@const shownQr = qrAddress === address || (i === 0 && !serving.addresses.includes(qrAddress ?? ''))}
                <button class="row address" onclick={() => (qrAddress = address)} aria-pressed={shownQr}>
                  {#if shownQr}
                    {#if qrUrl}
                      <img class="qr" src={qrUrl} alt={`QR code for http://${address}:${serving.port}`} />
                    {:else}
                      <span class="qr"></span>
                    {/if}
                  {/if}
                  <span class="text">
                    <span class="mono">http://{address}:{serving.port}</span>
                    {#if shownQr}
                      <span class="dim small">Scan, or type it, then the token</span>
                    {/if}
                  </span>
                </button>
              {:else}
                <div class="row">
                  <span class="dim small">No network address on this computer.</span>
                </div>
              {/each}
              {#if serving.token}
                <div class="row">
                  <span class="text">
                    <span>Token</span>
                    <span class="dim small mono">{'\u2022'.repeat(16)}</span>
                  </span>
                  <span class="actions">
                    <button class="plain pick" onclick={copyToken} disabled={serverBusy !== null}
                      >{tokenCopied ? 'Copied' : 'Copy'}</button
                    >
                    <button
                      class="plain pick"
                      onclick={() => (confirmNewToken = true)}
                      disabled={serverBusy !== null || confirmNewToken}>New</button
                    >
                  </span>
                </div>
                {#if confirmNewToken}
                  <div class="row">
                    <span class="dim small">Every other device signs in again with the new token.</span>
                    <span class="actions">
                      <button class="plain pick quiet" onclick={() => (confirmNewToken = false)}>Cancel</button>
                      <button class="plain pick" onclick={makeNewToken}>New token</button>
                    </span>
                  </div>
                {/if}
              {/if}
            {/if}
          </section>
          {#if serverBusy}
            <p class="small note" role="status">{serverBusy}</p>
          {/if}
          {#if serverError}
            <p class="small note error" role="alert">{serverError}</p>
          {/if}
        {/if}
        <section class="group">
          <div class="row">
            <span class="text">
              <span>Home folder</span>
              <span class="dim small">Always</span>
            </span>
          </div>
          {#each fs.browse as f (f)}
            <div class="row">
              <code class="small path">{f}</code>
              <button class="icon-btn flat" onclick={() => removePlace(f)} title="Remove" aria-label={`Remove ${f}`}><XMark size={18} /></button>
            </div>
          {/each}
          <div class="row">
            <button class="plain pick" onclick={addPlace}>Add folder</button>
          </div>
        </section>
        <p class="dim small note">
          The folders a phone or browser can open when choosing a library or an export folder. Here in the app you can
          choose any folder; only this app (or config.toml) changes this list.
        </p>
      {/if}
    {/if}

    <h3 class="section-label">When you open another photo</h3>
    <div class="segmented" role="radiogroup" aria-label="When you open another photo">
      {#each NEW_PHOTO as c (c.id)}
        <button role="radio" aria-checked={newPhoto === c.id} class:on={newPhoto === c.id} onclick={() => (draft.newPhoto = c.id)}>
          {c.label}
        </button>
      {/each}
    </div>
    <p class="dim small note">What happens to the jams already in the stack. Applies to this device.</p>

    <!-- This device's, so it acts at once, as the theme does. -->
    <h3 class="section-label">Masks</h3>
    <section class="group">
      <label class="row">
        <span class="text">
          <span>Magnifier</span>
          <span class="dim small">Shows what your finger covers, for small brushes</span>
        </span>
        <input
          type="checkbox"
          class="switch"
          checked={app.tool.magnify}
          onchange={(e) => app.setTool({ magnify: e.currentTarget.checked })}
        />
      </label>
    </section>
  </div>
</dialog>

<FolderPicker bind:this={picker} />

<style>
  .alert {
    margin: 0;
    padding: 8px var(--pad);
    border-bottom: var(--hairline);
    color: var(--danger);
  }

  .body {
    padding: 8px var(--pad) var(--pad);
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
    max-height: calc(100dvh - 120px);
  }

  .section-label {
    margin: 10px 4px 0;
  }

  .group {
    --under: var(--card);
    background: var(--card);
    box-shadow: var(--raised-low);
    border-radius: 12px;
    padding: 4px 14px;
    display: flex;
    flex-direction: column;
  }

  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    min-height: 52px;
    min-width: 0;
  }

  .row + .row {
    border-top: var(--hairline);
  }

  .text {
    display: flex;
    flex-direction: column;
    line-height: 1.25;
    flex: none;
  }

  .pick {
    min-width: 0;
    gap: 6px;
    color: var(--accent);
  }

  /* A long path shortens; the icon keeps its size. */
  /* A text column that gives way, so a long path shortens. */
  .text.grow {
    flex: 1;
    min-width: 0;
  }

  .pick :global(svg) {
    flex: none;
  }

  .pick span,
  .fixed {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }

  .small {
    font-size: 0.8rem;
  }

  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }

  .note {
    margin: 0 4px;
  }

  .note.error {
    color: var(--danger);
  }

  /* Open to other devices: an address, with its QR code when chosen. */
  .address {
    justify-content: flex-start;
    width: 100%;
    text-align: left;
    color: inherit;
    background: none;
    padding: 8px 0;
    font-weight: 400;
  }

  .qr {
    flex: none;
    width: 96px;
    height: 96px;
    border-radius: 6px;
    background: var(--fill);
  }

  .mono {
    font-family: var(--font-mono);
  }

  .actions {
    flex: none;
    display: flex;
    gap: 16px;
  }

  .quiet {
    color: var(--fg-dim);
  }
</style>
