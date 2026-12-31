import { parseJson, type Json } from '../json.ts';

function copyString(
  text: string,
  start: number,
): { readonly next: number; readonly copied: string } {
  let at = start + 1;
  let copied = '"';
  while (at < text.length) {
    const char = text.charAt(at);
    copied += char;
    at += 1;
    if (char === '\\' && at < text.length) {
      copied += text.charAt(at);
      at += 1;
    } else if (char === '"') {
      return { next: at, copied };
    }
  }
  return { next: at, copied };
}

function skipLineComment(text: string, start: number): number {
  let at = start;
  while (at < text.length && text.charAt(at) !== '\n') {
    at += 1;
  }
  return at;
}

function skipBlockComment(text: string, start: number): number {
  let at = start + 2;
  while (at < text.length && !(text.charAt(at) === '*' && text.charAt(at + 1) === '/')) {
    at += 1;
  }
  return at + 2;
}

function stripComments(text: string): string {
  let out = '';
  let at = 0;
  while (at < text.length) {
    const char = text.charAt(at);
    const next = text.charAt(at + 1);
    if (char === '"') {
      const copied = copyString(text, at);
      out += copied.copied;
      at = copied.next;
    } else if (char === '/' && next === '/') {
      at = skipLineComment(text, at);
    } else if (char === '/' && next === '*') {
      at = skipBlockComment(text, at);
    } else {
      out += char;
      at += 1;
    }
  }
  return out;
}

function stripTrailingCommas(text: string): string {
  let out = '';
  let at = 0;
  while (at < text.length) {
    const char = text.charAt(at);
    if (char === '"') {
      const copied = copyString(text, at);
      out += copied.copied;
      at = copied.next;
    } else if (char === ',') {
      let look = at + 1;
      while (look < text.length && /\s/u.test(text.charAt(look))) {
        look += 1;
      }
      const after = text.charAt(look);
      if (after !== '}' && after !== ']') {
        out += char;
      }
      at += 1;
    } else {
      out += char;
      at += 1;
    }
  }
  return out;
}

/** Reads JSON with comments and trailing commas, as wrangler.jsonc may hold. */
export function parseJsonc(text: string): Json | undefined {
  return parseJson(stripTrailingCommas(stripComments(text)));
}
