import { loadTexts } from '../i18n/messages.ts';

// A test reads the screen at once. That a page waits for its texts is tested in i18n/late.test.tsx.
await Promise.all(
  (['en', 'es'] as const).flatMap((language) => [
    loadTexts(language),
    loadTexts(language, 'staff'),
  ]),
);
