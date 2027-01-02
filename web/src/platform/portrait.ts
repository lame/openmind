/** As large as the desk ever shows a face, twice as sharp. The server takes no larger one than 640. */
const SIDE = 480;
/** A page of paper stays sharp enough to read. */
const MOST_PAGE = 2_000;
/** A small copy for a list. */
const MOST_SKETCH = 240;

/** The middle of a picture, as a square. */
export function middleOf(width: number, height: number): { x: number; y: number; side: number } {
  const side = Math.min(width, height);
  return { x: Math.floor((width - side) / 2), y: Math.floor((height - side) / 2), side };
}

/** A whole picture, small enough to fit a longer side of `most`, and never enlarged. */
export function wholeSize(
  width: number,
  height: number,
  most: number,
): { width: number; height: number } {
  const scale = Math.min(1, most / Math.max(width, height));
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  };
}

interface Cut {
  readonly from: { x: number; y: number; width: number; height: number };
  readonly into: { width: number; height: number };
}

const middle = (width: number, height: number): Cut => {
  const { x, y, side } = middleOf(width, height);
  return {
    from: { x, y, width: side, height: side },
    into: { width: SIDE, height: SIDE },
  };
};

const whole = (width: number, height: number): Cut => ({
  from: { x: 0, y: 0, width, height },
  into: wholeSize(width, height, MOST_PAGE),
});

async function painted(
  from: Blob | HTMLVideoElement,
  choose: (width: number, height: number) => Cut,
  quality: number,
): Promise<Blob | null> {
  try {
    // It comes out the way up that it is shown.
    const picture = await createImageBitmap(from);
    const { from: at, into } = choose(picture.width, picture.height);
    const canvas = new OffscreenCanvas(into.width, into.height);
    const pen = canvas.getContext('2d');
    if (pen === null) {
      picture.close();
      return null;
    }
    pen.imageSmoothingQuality = 'high';
    // A JPEG has no see-through parts, and would make them black.
    pen.fillStyle = 'white';
    pen.fillRect(0, 0, into.width, into.height);
    pen.drawImage(picture, at.x, at.y, at.width, at.height, 0, 0, into.width, into.height);
    picture.close();
    return await canvas.convertToBlob({ type: 'image/jpeg', quality });
  } catch {
    return null;
  }
}

/** `null` when this browser can't read the picture, or the camera shows nothing yet. */
export async function portrait(from: Blob | HTMLVideoElement): Promise<Blob | null> {
  return painted(from, middle, 0.85);
}

/** The whole picture, never cut. `null` when this browser can't read it. */
export async function page(from: Blob | HTMLVideoElement): Promise<Blob | null> {
  return painted(from, whole, 0.8);
}

/** Draws a small copy of the whole picture into the canvas. Leaves it as it was if it can't. */
export async function sketch(place: HTMLCanvasElement, picture: Blob): Promise<void> {
  try {
    const wholePicture = await createImageBitmap(picture);
    const { width, height } = wholeSize(wholePicture.width, wholePicture.height, MOST_SKETCH);
    const pen = place.getContext('2d');
    if (pen === null) {
      wholePicture.close();
      return;
    }
    place.width = width;
    place.height = height;
    pen.imageSmoothingQuality = 'high';
    pen.fillStyle = 'white';
    pen.fillRect(0, 0, width, height);
    pen.drawImage(wholePicture, 0, 0, width, height);
    wholePicture.close();
  } catch {
    // A page that can't be drawn stays in the list, just without a small copy.
  }
}

const stop = (stream: MediaStream): void => {
  for (const track of stream.getTracks()) {
    track.stop();
  }
};

const idealOf = (size: 'photo' | 'paper') =>
  size === 'photo'
    ? { width: { ideal: 1280 }, height: { ideal: 720 } }
    : { width: { ideal: 2560 }, height: { ideal: 1440 } };

/**
 * Shows what the camera sees. Answers how to turn it off, or `null` if there is none or the person
 * said no.
 */
export async function camera(
  place: HTMLVideoElement,
  facing: 'user' | 'environment',
  size: 'photo' | 'paper',
): Promise<(() => void) | null> {
  let stream: MediaStream | undefined;
  try {
    stream = await navigator.mediaDevices.getUserMedia({
      audio: false,
      video: { facingMode: facing, ...idealOf(size) },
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
