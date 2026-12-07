// How a folder on the server reads to a person (D-101): one under its
// home as ~/Pictures, one in another place (config's `browse`, or chosen
// in the desktop app) in full, as the server sends it.

/** A folder as the server sends it, for display; `none` when not chosen. */
export function shownFolder(path: string | null | undefined, none = 'Not chosen'): string {
  if (path === null || path === undefined) return none;
  return path.startsWith('/') ? path : `~/${path}`;
}
