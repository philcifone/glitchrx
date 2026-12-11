// Small helpers for sounds (0.10.0): the Sounds card and the vocoder's
// sound picker share them.

/** The files a sound picker offers: what the server can decode. */
export const SOUND_ACCEPT = 'audio/*,.mp3,.m4a,.aac,.flac,.wav,.ogg,.oga';

/** Seconds as a clock, m:ss (or h:mm:ss past an hour). */
export function clock(seconds: number): string {
  const t = Math.max(0, Math.floor(seconds));
  const h = Math.floor(t / 3600);
  const m = Math.floor((t % 3600) / 60);
  const s = String(t % 60).padStart(2, '0');
  return h ? `${h}:${String(m).padStart(2, '0')}:${s}` : `${m}:${s}`;
}

/**
 * For a jam with a second input (the vocoder's): which settings go with
 * the picture and which with a sound, by name. The rest show with either.
 */
export const BY_INPUT: Record<string, 'picture' | 'sound'> = {
  picture: 'picture',
  fit: 'picture',
  sound: 'sound',
  reach: 'sound',
  start: 'sound',
};
