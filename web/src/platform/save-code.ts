/** Sharp on a poster: at 300 dots an inch it prints as large as a hand. */
const WIDTH = 2_000;
/** Until every browser has begun to save it. */
const KEPT_MS = 60_000;

/** How wide one dot is. Whole pixels, because a camera needs sharp edges. */
export const dotWidth = (dots: number): number => Math.max(1, Math.floor(WIDTH / dots));

/** Saves a QR code as a PNG. Answers whether that worked. */
export async function saveCode(
  rows: readonly (readonly boolean[])[],
  name: string,
): Promise<boolean> {
  try {
    const picture = await draw(rows);
    if (picture === null) {
      return false;
    }
    const address = URL.createObjectURL(picture);
    const link = document.createElement('a');
    link.href = address;
    link.download = name;
    link.click();
    setTimeout(() => {
      URL.revokeObjectURL(address);
    }, KEPT_MS);
    return true;
  } catch {
    return false;
  }
}

async function draw(rows: readonly (readonly boolean[])[]): Promise<Blob | null> {
  const dot = dotWidth(rows.length);
  const canvas = new OffscreenCanvas(dot * rows.length, dot * rows.length);
  const pen = canvas.getContext('2d');
  if (pen === null) {
    return null;
  }
  pen.fillStyle = 'white';
  pen.fillRect(0, 0, canvas.width, canvas.height);
  pen.fillStyle = 'black';
  for (const [y, row] of rows.entries()) {
    for (const [x, isDark] of row.entries()) {
      if (isDark) {
        pen.fillRect(x * dot, y * dot, dot, dot);
      }
    }
  }
  return canvas.convertToBlob({ type: 'image/png' });
}
