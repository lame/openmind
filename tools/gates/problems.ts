export interface ProblemFacts {
  readonly code: string;
  readonly status: number;
  readonly next: string;
  readonly means: string | null;
}
export interface Problems {
  readonly next: readonly { readonly next: string; readonly do: string }[];
  readonly codes: readonly ProblemFacts[];
}

const isProblems = (value: unknown): value is Problems =>
  typeof value === 'object' && value !== null && 'next' in value && 'codes' in value;

/** Reads what `openmind-gen` writes to `generated/problems.json`. */
export function readProblems(json: string): Problems {
  const problems: unknown = JSON.parse(json);
  if (!isProblems(problems)) {
    throw new Error('generated/problems.json has another form: run npm run gen');
  }
  return problems;
}

/** The part that the kit for websites carries. What is not in it is given up. */
export function nextTable({ next, codes }: Problems): string {
  const names = next.map((one) => `'${one.next}'`).join(' | ');
  const lines = codes
    .filter((one) => one.next !== 'give_up')
    .map((one) => `  ${one.code}: '${one.next}',\n`);
  return `// Made by \`npm run gen\`. Do not edit.\nexport type Next = ${names};\n\nexport const NEXT: Readonly<Record<string, Next>> = {\n${lines.join('')}};\n`;
}
