const STEP = 1024;
const UNITS: readonly string[] = ['bytes', 'KB', 'MB', 'GB', 'TB'];

/** How many bytes a person reads, such as "1.2 MB". */
export function bytesText(bytes: number): string {
  if (bytes < STEP) {
    return `${bytes} ${bytes === 1 ? 'byte' : 'bytes'}`;
  }
  let value = bytes;
  let unit = 0;
  while (value >= STEP && unit < UNITS.length - 1) {
    value /= STEP;
    unit += 1;
  }
  return `${value.toFixed(1)} ${UNITS[unit] ?? 'bytes'}`;
}
