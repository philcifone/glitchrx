// RX-UI: the desktop app's requests, also in photoRx and ScanRx, drifted.
// What the page asks of the desktop app itself (D-106, after photoRx's
// D-76 and D-83). In the app's window, pages from its server get Tauri's
// IPC (`window.__TAURI_INTERNALS__`), allowed to call five things: the
// system's Open, Save and folder dialogs (the dialog plugin's `open` and
// `save`), and the app's own commands for Keep running and the file the
// app was started with. The page sends the server what was chosen; the
// server takes a path only from this window (its key, a cookie, D-101).
//
// So the window works the same whether its server runs inside the app or
// is Keep running's service, which has no window of its own. In a browser
// there is no IPC, and the server never says `desktop`.

interface TauriInternals {
  invoke(cmd: string, args?: Record<string, unknown>): Promise<unknown>;
}

declare global {
  interface Window {
    __TAURI_INTERNALS__?: TauriInternals;
  }
}

function invoke(cmd: string, args?: Record<string, unknown>): Promise<unknown> {
  const ipc = typeof window === 'undefined' ? undefined : window.__TAURI_INTERNALS__;
  if (!ipc) return Promise.reject(new Error('only in the glitchRx app'));
  return ipc.invoke(cmd, args);
}

/** Is the app's IPC here (its window, not a browser)? */
export function inApp(): boolean {
  return typeof window !== 'undefined' && typeof window.__TAURI_INTERNALS__?.invoke === 'function';
}

/** File types the Open dialog offers: the decoders' formats, and projects. */
const PHOTO_EXTENSIONS = ['jpg', 'jpeg', 'png', 'tif', 'tiff', 'bmp', 'raf', 'cr2', 'dng', 'glrx', 'snrx'];

/** A full path, or null when the dialog was cancelled. */
const asPath = (chosen: unknown): string | null => (typeof chosen === 'string' ? chosen : null);

/** The system's Open dialog, for a photo or project. */
export async function pickPhoto(start: string | null): Promise<string | null> {
  return asPath(
    await invoke('plugin:dialog|open', {
      options: {
        title: 'Open a photo or project',
        multiple: false,
        directory: false,
        filters: [{ name: 'Photos and projects', extensions: PHOTO_EXTENSIONS }],
        ...(start ? { defaultPath: start } : {}),
      },
    }),
  );
}

/**
 * The system's Save dialog, starting at `dir` with `name` suggested. It
 * asks before replacing a file, which is what lets the server replace it.
 */
export async function pickSaveTarget(dir: string | null, name: string): Promise<string | null> {
  return asPath(
    await invoke('plugin:dialog|save', {
      options: {
        title: 'Save the bent photo',
        defaultPath: dir ? `${dir.replace(/\/$/, '')}/${name}` : name,
      },
    }),
  );
}

/** The system's folder dialog, starting at `start` (a full path). */
export async function pickFolder(title: string, start: string | null): Promise<string | null> {
  return asPath(
    await invoke('plugin:dialog|open', {
      options: {
        title,
        directory: true,
        multiple: false,
        canCreateDirectories: true,
        ...(start ? { defaultPath: start } : {}),
      },
    }),
  );
}

/** The file the app was started with (a double-clicked project), once. */
export async function launchFile(): Promise<string | null> {
  return asPath(await invoke('launch_file'));
}

/** Keep running (D-106): whether this app offers it, and whether it is on. */
export interface KeepRunning {
  available: boolean;
  on: boolean;
}

/** Keep running's state, or null outside the app. */
export async function keepRunning(): Promise<KeepRunning | null> {
  if (!inApp()) return null;
  return (await invoke('keep_running')) as KeepRunning;
}

/**
 * Turn Keep running on or off. The app hands the server over to the
 * systemd service, or back to itself; it resolves once the new one answers.
 */
export async function setKeepRunning(on: boolean): Promise<void> {
  await invoke('set_keep_running', { on });
}
