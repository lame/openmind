/** Reads what `openmind-gen` prints: one object of path and text. */
export function readFiles(json: string): Map<string, string> {
  const files: unknown = JSON.parse(json);
  if (typeof files !== 'object' || files === null) {
    throw new Error('openmind-gen printed something else than an object');
  }
  return new Map(
    Object.entries(files).map(([path, text]: [string, unknown]) => {
      if (typeof text !== 'string') {
        throw new Error(`openmind-gen printed no text for ${path}`);
      }
      return [path, text];
    }),
  );
}

/** The files that are not what they would be if they were made now. */
export function staleFiles(
  files: ReadonlyMap<string, string>,
  read: (path: string) => string | null,
): string[] {
  return [...files]
    .filter(([path, text]) => read(path) !== text)
    .map(([path]) => `${path} is out of date: run npm run gen`);
}
