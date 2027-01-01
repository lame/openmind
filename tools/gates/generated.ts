/** Reads what `openmind-gen` prints: one object of path and text. */
export function readFiles(json: string): Map<string, string> {
  const files: unknown = JSON.parse(json);
  if (typeof files !== "object" || files === null) {
    throw new Error("openmind-gen printed something else than an object");
  }
  return new Map(
    Object.entries(files).map(([path, text]: [string, unknown]) => {
      if (typeof text !== "string") {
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

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === "object" && value !== null;

const inside = (value: unknown, path: readonly string[]): unknown =>
  path.reduce<unknown>((part, step) => (isRecord(part) ? part[step] : undefined), value);

/** What the API description says about each problem, for the command line tool. */
export function problemTexts(description: string): string {
  const codes = inside(JSON.parse(description), [
    "components",
    "schemas",
    "ProblemCode",
    "oneOf",
  ]);
  const lines = (Array.isArray(codes) ? codes : [])
    .filter(isRecord)
    .flatMap((one) => {
      const { const: code, description: text } = one;
      return typeof code === "string" && typeof text === "string"
        ? [`  ${code}: ${JSON.stringify(text.replaceAll("\n", " "))},`]
        : [];
    });
  if (lines.length === 0) {
    throw new Error("the API description names no problems");
  }
  return [
    "// Made by `npm run gen`. Do not edit.",
    "export const PROBLEMS: Readonly<Record<string, string>> = {",
    ...lines,
    "};",
    "",
  ].join("\n");
}
