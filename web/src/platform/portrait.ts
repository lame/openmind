/** As large as the desk ever shows a face, twice as sharp. The server takes no larger one than 640. */
const SIDE = 480;

/** The middle of a picture, as a square. */
export function middleOf(width: number, height: number): { x: number; y: number; side: number } {
  const side = Math.min(width, height);
  return { x: Math.floor((width - side) / 2), y: Math.floor((height - side) / 2), side };
}

/** `null` when this browser can't read the picture, or the camera shows nothing yet. */
export async function portrait(from: Blob | HTMLVideoElement): Promise<Blob | null> {
  try {
    // It comes out the way up that it is shown.
    const whole = await createImageBitmap(from);
    const { x, y, side } = middleOf(whole.width, whole.height);
    const canvas = new OffscreenCanvas(SIDE, SIDE);
    const pen = canvas.getContext('2d');
    if (pen === null) {
      return null;
    }
    pen.imageSmoothingQuality = 'high';
    // A JPEG has no see-through parts, and would make them black.
    pen.fillStyle = 'white';
    pen.fillRect(0, 0, SIDE, SIDE);
    pen.drawImage(whole, x, y, side, side, 0, 0, SIDE, SIDE);
    whole.close();
    return await canvas.convertToBlob({ type: 'image/jpeg', quality: 0.85 });
  } catch {
    return null;
  }
}

const stop = (stream: MediaStream): void => {
  for (const track of stream.getTracks()) {
    track.stop();
  }
};

/**
 * Shows what the camera sees. Answers how to turn it off, or `null` if there is none or the person
 * said no.
 */
export async function camera(
  place: HTMLVideoElement,
  facing: 'user' | 'environment',
): Promise<(() => void) | null> {
  let stream: MediaStream | undefined;
  try {
    stream = await navigator.mediaDevices.getUserMedia({
      audio: false,
      video: { facingMode: facing, width: { ideal: 1280 }, height: { ideal: 720 } },
    });
    place.srcObject = stream;
    await place.play();
    const opened = stream;
    return () => {
      stop(opened);
      if (place.srcObject === opened) {
        place.srcObject = null;
      }
    };
  } catch {
    if (stream !== undefined) {
      stop(stream);
    }
    return null;
  }
}
