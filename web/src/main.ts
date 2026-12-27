// Entry point: the fonts, global styles, then the app. All three fonts are
// bundled (and embedded in the binary), as the site has them: Young Serif
// for headings, Outfit (variable weight, latin subset) for the rest, and
// Courier Prime for monospace (Phil, 2026-11-29).
import '@fontsource/young-serif/400.css';
import '@fontsource-variable/outfit/wght.css';
import '@fontsource/courier-prime/400.css';
import './app.css';
import 'rx-ui/depth.css';
import './depth-glitchrx.css';

import { mount } from 'svelte';
import { clearOfKeyboard } from 'rx-ui/keyboard';
import App from './App.svelte';

// iOS shows :active, a key going down, only on a page that listens for touches.
document.addEventListener('touchstart', () => {}, { passive: true });
// Whether someone is moving by Tab, for the flat buttons' focus (depth.css).
addEventListener('keydown', (e) => {
  if (e.key === 'Tab') document.documentElement.dataset.tabbing = '';
});
addEventListener('pointerdown', () => delete document.documentElement.dataset.tabbing, { passive: true });

clearOfKeyboard();
mount(App, { target: document.getElementById('app')! });

// Fade out the launch splash from index.html, then drop it. A frame first,
// so the app has painted underneath.
const splash = document.getElementById('splash');
if (splash) {
  requestAnimationFrame(() => {
    splash.classList.add('gone');
    setTimeout(() => splash.remove(), 400);
  });
}
