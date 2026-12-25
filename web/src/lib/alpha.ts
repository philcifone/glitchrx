// A picture's pixels as numbers: how the page reads what the server says about
// each of them.
import type { Light } from 'rx-ui/maskdraw';
import { Picture } from 'rx-ui/maskcolor';

async function pixels(picture: Blob): Promise<ImageData> {
  const bitmap = await createImageBitmap(picture, { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
  const { width: w, height: h } = bitmap;
  const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h });
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.drawImage(bitmap, 0, 0);
  bitmap.close();
  return ctx.getImageData(0, 0, w, h);
}

/** A PNG's transparency: a mask. */
export async function readAlpha(png: Blob): Promise<Light> {
  const { width: w, height: h, data } = await pixels(png);
  const v = new Uint8Array(w * h);
  for (let i = 0; i < v.length; i++) v[i] = data[i * 4 + 3];
  return { w, h, v };
}

/** A picture, for the mask parts that read one. */
export async function readPicture(jpeg: Blob): Promise<Picture> {
  const { width, height, data } = await pixels(jpeg);
  return new Picture(width, height, data);
}
