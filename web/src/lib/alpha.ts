// RX-UI: reading a mask's brightness, the same in photoRx.
// A PNG's transparency as numbers: how the page reads what the server says
// about each pixel (the picture's brightness, for a mask).
import type { Light } from 'rx-ui/maskdraw';

export async function readAlpha(png: Blob): Promise<Light> {
  const bitmap = await createImageBitmap(png, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
  const { width: w, height: h } = bitmap;
  const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h });
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.drawImage(bitmap, 0, 0);
  bitmap.close();
  const px = ctx.getImageData(0, 0, w, h).data;
  const v = new Uint8Array(w * h);
  for (let i = 0; i < v.length; i++) v[i] = px[i * 4 + 3];
  return { w, h, v };
}
