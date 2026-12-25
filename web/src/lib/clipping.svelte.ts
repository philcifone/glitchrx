// RX-UI: which clipped ends show, the same in photoRx.
// Which clipped ends show on the photo: the histogram's two lights turn them
// on, the stage draws them. Off again when the histogram is put away.
export const clipping = $state({ low: false, high: false });
export const noClipping = () => void Object.assign(clipping, { low: false, high: false });
