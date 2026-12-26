/** Sharp in a grid on a phone, and far below what the server takes. */
const SHORT_SIDE = 640;
const LONG_SIDE = 1_600;

/** The size of a small copy, in the same shape. One that is small already keeps its size. */
export function smallSize(width: number, height: number): { width: number; height: number } {
  const [short, long] = [Math.min(width, height), Math.max(width, height)];
  const scale = Math.min(1, SHORT_SIDE / short, LONG_SIDE / long);
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  };
}

/** `null` when this browser can't read the picture. */
export async function shrink(picture: Blob): Promise<Blob | null> {
  try {
    // It comes out the way up that it is shown.
    const whole = await createImageBitmap(picture);
    const { width, height } = smallSize(whole.width, whole.height);
    const canvas = new OffscreenCanvas(width, height);
    const pen = canvas.getContext('2d');
    if (pen === null) {
      return null;
    }
    pen.imageSmoothingQuality = 'high';
    // A JPEG has no see-through parts, and would make them black.
    pen.fillStyle = 'white';
    pen.fillRect(0, 0, width, height);
    pen.drawImage(whole, 0, 0, width, height);
    whole.close();
    return await canvas.convertToBlob({ type: 'image/jpeg', quality: 0.8 });
  } catch {
    return null;
  }
}
