import type { SourceFile } from './files.ts';

/** `path | rule` for each exception; the same pair twice is two exceptions. */
type Exception = string;

const RUST =
  /#!?\[(?:cfg_attr\([^[\]]*?,\s*)?(?:expect|allow)\(\s*([^)]*?)\s*(?:,\s*reason\s*=[^)]*)?\)/g;
const SCRIPT =
  /(?:eslint-disable(?:-next-line|-line)?|biome-ignore|@ts-expect-error)[ \t]*([^\n]*?)(?:[ \t]*(?:--|\*\/|:)|$)/gm;
const ROW = /^\| `([^`]+)` \| `([^`]+)` \|/gm;

function rules(listed: string, unnamed: string): string[] {
  const names = listed
    .split(',')
    .map((name) => name.trim())
    .filter((name) => name !== '');
  return names.length === 0 ? [unnamed] : names;
}

function matches(file: SourceFile, pattern: RegExp, unnamed: string): Exception[] {
  return [...file.text.matchAll(pattern)].flatMap(([, listed = '']) =>
    rules(listed, unnamed).map((rule) => `${file.path} | ${rule}`),
  );
}

function inFile(file: SourceFile): Exception[] {
  if (file.path.endsWith('.rs')) {
    return matches(file, RUST, 'every rule');
  }
  return /\.[cm]?[jt]sx?$/.test(file.path) ? matches(file, SCRIPT, 'every rule') : [];
}

/** What is in `from` and not in `without`, counting repeats. */
function missing(from: readonly Exception[], without: readonly Exception[]): Exception[] {
  const left = [...without];
  return from.filter((item) => {
    const at = left.indexOf(item);
    if (at === -1) {
      return true;
    }
    left.splice(at, 1);
    return false;
  });
}

/** Compares the exceptions in the code with the rows of the list. */
export function unlistedExceptions(files: readonly SourceFile[], list: string): string[] {
  const used = files.flatMap(inFile);
  const listed = [...list.matchAll(ROW)].map(([, path = '', rule = '']) => `${path} | ${rule}`);
  return [
    ...missing(used, listed).map((item) => `not in docs/lint-exceptions.md: ${item}`),
    ...missing(listed, used).map((item) => `listed, but no longer in the code: ${item}`),
  ];
}
