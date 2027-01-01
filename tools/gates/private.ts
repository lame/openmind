import type { SourceFile } from './files.ts';

const MAX_BYTES = 500_000;

/** Lock files are made by tools and hold no data of ours. */
const GENERATED = new Set(['Cargo.lock', 'package-lock.json']);

/** Grow with every action. The generate check proves that nothing else is in them. */
const MADE_HERE = [
  'generated/',
  'web/src/api/generated.ts',
  'web/src/domain/rules/generated.ts',
  'web/src/domain/rules/kinds/generated.ts',
  'web/src/testing/flag-cases/generated.ts',
  'web/src/testing/typed-cases/generated.ts',
];

const EMAIL = /[\w.+-]+@([a-z\d-]+(?:\.[a-z\d-]+)*\.[a-z]{2,})\b/gi;
const PHONE =
  /(?<![\w.-])(?:\+?1[-. ]?)?\(?([2-9]\d{2})\)?[-. ]?([2-9]\d{2})[-. ]?(\d{4})(?![\w-])/g;

/** Domains set aside for examples (RFC 2606), so no address there is a real person's. */
const MADE_UP_DOMAIN = /(?:^|\.)(?:example(?:\.(?:com|org|net))?|test|invalid)$/i;

/** The largest that fits into 32 bits. It has the form of a phone number, and is in many limits. */
const LARGEST_NUMBER = String(2 ** 32 - 1);

/** Addresses of machines. */
const NOBODY = new Set(['noreply@anthropic.com', 'git@github.com']);

function emails(text: string): string[] {
  return [...text.matchAll(EMAIL)]
    .filter(([address, domain = '']) => !NOBODY.has(address) && !MADE_UP_DOMAIN.test(domain))
    .map(() => 'an email address outside example.com');
}

/** 555-0100 to 555-0199 are never given to anyone. */
function phones(text: string): string[] {
  return [...text.matchAll(PHONE)]
    .filter(([found]) => found !== LARGEST_NUMBER)
    .filter(([, , exchange = '', line = '']) => !(exchange === '555' && line.startsWith('01')))
    .map(() => 'a phone number outside 555-0100 to 555-0199');
}

/** Problems never repeat what was found, so the output holds no private detail either. */
export function privateData(files: readonly SourceFile[]): string[] {
  return files
    .filter((file) => !GENERATED.has(file.path))
    .flatMap((file) => {
      const large =
        file.bytes > MAX_BYTES && !MADE_HERE.some((path) => file.path.startsWith(path))
          ? [`${file.path}: larger than ${MAX_BYTES} bytes`]
          : [];
      const found = file.text
        .split('\n')
        .flatMap((line, index) =>
          [...emails(line), ...phones(line)].map((what) => `${file.path}:${index + 1}: ${what}`),
        );
      return [...large, ...found];
    });
}
