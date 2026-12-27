// RX-UI: the saved-file notice's state, also in photoRx, drifted.
// What happens when a file is ready to download, in the desktop app, and
// the notice that says where it went (D-102, from photoRx 0.14.0's D-74).
//
// In a browser, the browser saves it and the export pill says so, as
// before. The desktop app's web view has no download bar, so glitchRx
// saves the file itself, into the Downloads folder setting, and a notice
// names the file and its folder and offers Show in folder.

import * as api from './api';
import type { DownloadLink } from './api';

export interface Notice {
  /** Bumped for each notice, so a new one restarts the timer. */
  n: number;
  kind: 'saved' | 'failed';
  name: string;
  /** Where it went, or the error. */
  detail: string;
  /** The saved file, for Show in folder. */
  path: string | null;
}

class Delivery {
  notice = $state<Notice | null>(null);
  private n = 0;

  private show(kind: Notice['kind'], name: string, detail: string, path: string | null = null) {
    this.notice = { n: ++this.n, kind, name, detail, path };
  }

  dismiss() {
    this.notice = null;
  }

  /** Save the file behind a download link (the desktop app); whether it was. */
  async save(link: DownloadLink): Promise<boolean> {
    try {
      const f = await api.saveDownload(link);
      this.show('saved', f.name, f.dir, f.path);
      return true;
    } catch (e) {
      this.show('failed', link.name, e instanceof Error ? e.message : String(e));
      return false;
    }
  }

  async showInFolder(path: string) {
    try {
      await api.reveal(path);
    } catch (e) {
      this.show('failed', '', e instanceof Error ? e.message : String(e));
    }
  }
}

export const delivery = new Delivery();
