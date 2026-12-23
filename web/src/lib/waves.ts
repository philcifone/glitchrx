// RX-UI: wave shapes, the same in photoRx.
// Drawings for choices that read better as pictures than as words: the
// oscillators' wave shapes (Phil, 2026-12-03), shown in the tabs in place
// of "sine", "triangle", "saw", "inverse-saw" and "square". Each is one
// cycle on a 24 x 24 box, like a Lucide icon, drawn with the same stroke,
// starting where the core's wave starts (`Wave::at` in dsp.rs): all but the
// square begin at the middle; saw rises, inverse-saw falls.

/** SVG path data for each drawn choice, on a 24 x 24 box. */
export const DRAWINGS: Record<string, string> = {
  // Two half-sines as cubic curves: controls a third of the way along,
  // 4/3 of the height out, which is close to a true sine.
  sine: 'M2 12 C5.3 4 8.7 4 12 12 C15.3 20 18.7 20 22 12',
  triangle: 'M2 12 L7 6 L17 18 L22 12',
  saw: 'M2 12 L12 6 L12 18 L22 12',
  'inverse-saw': 'M2 12 L12 18 L12 6 L22 12',
  square: 'M2 12 V6 H12 V18 H22 V12',
};

/** Whether every choice has a drawing, so the tabs show pictures. */
export const drawn = (choices: string[]): boolean => choices.length > 0 && choices.every((c) => c in DRAWINGS);
