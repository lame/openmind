import type { Plugin } from 'vite';

const ONLY = /[?&]only=(en|es)\b/;
const TEXTS = /\/i18n\/texts\/[\w-]+\.ts\?only=/;

interface Node {
  readonly type: string;
  readonly start: number;
  readonly end: number;
}
interface Call extends Node {
  readonly callee: Node & { readonly name?: string };
  readonly arguments: readonly Node[];
}

const isNode = (value: unknown): value is Node =>
  typeof value === 'object' && value !== null && 'type' in value && 'start' in value;
const isBoth = (node: Node): node is Call =>
  node.type === 'CallExpression' &&
  'callee' in node &&
  isNode(node.callee) &&
  'name' in node.callee &&
  node.callee.name === 'both';

/** Every `both(en, es)` in it. */
function callsIn(node: unknown): Call[] {
  if (Array.isArray(node)) {
    return node.flatMap(callsIn);
  }
  if (!isNode(node)) {
    return [];
  }
  return isBoth(node) ? [node] : Object.values(node).flatMap(callsIn);
}

/**
 * Splits the texts by language. `import('./client.ts?only=es')` gives the same file, and all texts
 * under it, without the English ones. Without this plugin, as in the tests, both are there and
 * everything works the same.
 */
export function oneLanguage(): Plugin {
  return {
    name: 'one-language',
    // Vite finds files by itself after this.
    enforce: 'pre',
    async resolveId(source, importer) {
      const only = importer === undefined ? null : ONLY.exec(importer);
      if (only === null || source.includes('?')) {
        return null;
      }
      const found = await this.resolve(source, importer, { skipSelf: true });
      return found?.id.includes('/i18n/') === true ? `${found.id}?only=${only[1] ?? ''}` : null;
    },
    transform(code, id) {
      const only = ONLY.exec(id)?.[1];
      if (only === undefined || !TEXTS.test(id)) {
        return null;
      }
      const calls = callsIn(this.parse(code, { lang: 'ts' }).body).sort(
        (a, b) => b.start - a.start,
      );
      const left = calls.reduce((text, { arguments: [en, es] }) => {
        const out = only === 'en' ? es : en;
        return out === undefined ? text : `${text.slice(0, out.start)}null${text.slice(out.end)}`;
      }, code);
      return { code: left, map: null };
    },
  };
}
