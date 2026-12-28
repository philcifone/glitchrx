// RX-UI: which steps explain their settings, from photoRx, whose list is longer.
// The (i) beside a setting is for the effects, which need one; a photo tool
// everyone knows does not. Its line still shows on hover, in the name's title.

/** Jams whose settings have no (i). */
const PLAIN = new Set(['lighting', 'levels', 'balance', 'hsl', 'channelmixer']);

/** Whether a jam's settings show their (i). */
export const showsHelp = (effect: string | undefined): boolean => !effect || !PLAIN.has(effect);
